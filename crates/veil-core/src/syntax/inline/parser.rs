use crate::range::Range;
use crate::syntax::block::{normalize_label, RefMap};
use crate::syntax::model::{HtmlTag, InlineKind, InlineNode};

use super::bare_links::link_bare_urls;
use super::delim::{is_unicode_punctuation, resolve_emphasis, Delim, Tok};
use super::escape::{find_unescaped_dollar, is_escapable};
use super::html::{cross_tag_tail, find_matching_close, html_tag_end, parse_open_tag};
use super::link_dest::{parse_image_dest_spaces, parse_link_dest, FW_OPEN};

/// inline 解析递归深度硬上限。超限后开标记按纯文本处理；
/// 16 层远超正常写作嵌套，仅作恶意语料保险丝。
const MAX_INLINE_DEPTH: usize = 16;

/// 解析一段文本的 inline 节点，偏移以 `base` 为基准（文档字节偏移）。
pub(crate) fn parse_inlines(text: &str, base: usize, refs: &RefMap) -> Vec<InlineNode> {
    let nodes = InlineParser {
        s: text,
        base,
        refs,
        pos: 0,
        bracket_pairs: Vec::new(),
        resolved_prefix: Vec::new(),
        backtick_runs: Vec::new(),
        adjacent_highlight_open: None,
    }
    .parse_until(None, true, 0);
    link_bare_urls(text, base, nodes)
}

/// URI 自动链接（`<scheme:...>`）：scheme = `[A-Za-z][A-Za-z0-9+.-]{1,31}` + `:`。
/// 例：`<https://../>` / `<made-up-scheme://foo,bar>` 合法，`<m:abc>`（scheme 1 字符）非法。
fn is_uri_autolink(body: &str) -> bool {
    let b = body.as_bytes();
    let Some(colon) = b.iter().position(|&c| c == b':') else {
        return false;
    };
    let scheme = &b[..colon];
    if !(2..=32).contains(&scheme.len()) || !scheme[0].is_ascii_alphabetic() {
        return false;
    }
    scheme[1..]
        .iter()
        .all(|&c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'.' | b'-'))
}

/// 邮箱自动链接（`<local@domain>`）：local 允许 `[A-Za-z0-9.!#$%&'*+/=?^_`{|}~-]`，
/// domain 为 ≥2 个点分 label（alnum 起止，内部可含 `-`，长度 ≤63）。
fn is_email_autolink(body: &str) -> bool {
    let Some(at) = body.find('@') else {
        return false;
    };
    let (local, domain) = (&body[..at], &body[at + 1..]);
    if local.is_empty()
        || !local
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&c))
    {
        return false;
    }
    let labels: Vec<&str> = domain.split('.').collect();
    labels.len() >= 2
        && labels.iter().all(|l| {
            let b = l.as_bytes();
            !b.is_empty()
                && b.len() <= 63
                && b[0].is_ascii_alphanumeric()
                && b[b.len() - 1].is_ascii_alphanumeric()
                && b.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
        })
}

/// 代码段闭 run：从 `open`（开 run 起点，长 `len`）之后寻找等长反引号 run，
/// 返回其结束位置；空内容（闭 run 紧贴开 run）与无等长 run 均返回 None。
/// 供链接括号配对扫描跳过代码段（段内方括号不参与配对）。
fn code_span_close(s: &str, open: usize, len: usize) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = open + len;
    while i < b.len() {
        if b[i] == b'`' {
            let run = s[i..].bytes().take_while(|&c| c == b'`').count();
            if run == len {
                // 与 try_code_span 一致：空内容不成代码段，且不再向后找
                return (i > open + len).then_some(i + run);
            }
            i += run;
        } else {
            i += 1;
        }
    }
    None
}

struct InlineParser<'a> {
    s: &'a str,
    base: usize,
    refs: &'a RefMap,
    pos: usize,
    /// 一次性括号配对索引（parse_until 入口处建）。未配对位置存 None。
    bracket_pairs: Vec<Option<usize>>,
    /// 位置 i 之前（不含 i）「能成链且非图片开括号」的 `[` 累计数。
    /// O(1) 查询区间 (lo, hi) 内是否有内层成链：prefix[hi] - prefix[lo+1] > 0
    resolved_prefix: Vec<usize>,
    /// 反引号 run 索引（位置, 长度），按位置递增。后续批次 2-2 扩展使用。
    /// **不可按本层 stop 裁剪**：代码段优先级高于删除线（`` ~~a `b~~` c~~ `` 的首个
    /// `~~` 属于代码段内容），裁剪后闭 run 找不到，会误判删除线闭标记。
    backtick_runs: Vec<(usize, usize)>,
    /// 两个相邻高亮的 4 连等号边界：高亮以 4 连 `=` 的前两个闭合并前进后，
    /// 记录剩余的 `==` 起点，允许该位置无视「前导 `=`」豁免开标记判定。
    /// 仅此一处使用；位置单调递增，过期值（< 当前 pos）不会再次命中。
    adjacent_highlight_open: Option<usize>,
}

impl<'a> InlineParser<'a> {
    /// 一次性预扫 self.s：建括号配对索引 + 内层淘汰判定前缀和 + 反引号 run 索引。
    /// O(n)：栈扫描，跳过转义/代码段/HTML（和 link_close 原跳过逻辑完全同源）。
    /// `limit` 为本层上界（`layer_limit` 求得的 stop 起点）：只为 `pos < limit` 的
    /// 位置建配对，越界的开/闭括号一律无配对，使 `try_link` 不会造出横跨 stop 的链接。
    fn scan_bracket_pairs(&mut self, limit: usize) {
        let b = self.s.as_bytes();
        let n = b.len();

        // 第一遍：简单登记所有反引号 run（不跳过任何内容）
        let mut backticks: Vec<(usize, usize)> = Vec::new();
        {
            let mut pos = 0;
            while pos < n {
                if b[pos] == b'`' {
                    let run = b[pos..].iter().take_while(|&&x| x == b'`').count();
                    backticks.push((pos, run));
                    pos += run;
                } else {
                    pos += 1;
                }
            }
        }

        // 第二遍：括号配对栈扫描（正确跳过代码段/HTML/转义内部的方括号）
        let mut pairs: Vec<Option<usize>> = vec![None; n];
        let mut open_stack: Vec<usize> = Vec::new();
        let mut pos = 0;

        while pos < limit {
            match b[pos] {
                b'\\' if pos + 1 < n => {
                    pos += 2;
                }
                b'[' => {
                    open_stack.push(pos);
                    pos += 1;
                }
                b']' => {
                    if let Some(o) = open_stack.pop() {
                        pairs[o] = Some(pos);
                        pairs[pos] = Some(o);
                    }
                    pos += 1;
                }
                b'`' => {
                    let run = b[pos..].iter().take_while(|&&x| x == b'`').count();
                    // 跳过完整代码段（包括内部的方括号和反引号）
                    pos = code_span_close(self.s, pos, run).unwrap_or(pos + run);
                }
                b'<' => {
                    pos = html_tag_end(self.s, pos).unwrap_or(pos + 1);
                }
                _ => {
                    pos += 1;
                }
            }
        }

        // 前缀和：只统计「能成链 + 前邻无 !（非图片开括号）」的 [
        let mut prefix: Vec<usize> = vec![0; n + 1];
        for i in 0..n {
            prefix[i + 1] = prefix[i];
            if b[i] == b'[' {
                if let Some(close_pos) = pairs[i] {
                    let prev_is_bang = i >= 1 && b[i - 1] == b'!' && (i < 2 || b[i - 2] != b'\\');
                    if !prev_is_bang && self.pair_resolves(i, close_pos) {
                        prefix[i + 1] += 1;
                    }
                }
            }
        }

        self.bracket_pairs = pairs;
        self.resolved_prefix = prefix;
        self.backtick_runs = backticks;
    }

    /// 本层可控的 `stop` 起点（绝对索引）：从 `self.pos` 起按 parse_until 主循环同一套
    /// 跳过规则（转义跳 2、代码段、行内 HTML）找第一个 loop 级 `~~`；无 stop 或找不到
    /// 则为 `self.s.len()`。括号配对不得越过此界，否则 `[` 会与 stop 之后的 `]` 配对，
    /// 造出横跨删除线闭标记的 Link。
    fn layer_limit(&self, stop: Option<&'static str>) -> usize {
        let Some(st) = stop else {
            return self.s.len();
        };
        let n = self.s.len();
        let mut pos = self.pos;
        while pos < n {
            if self.s[pos..].starts_with(st) {
                return pos;
            }
            match self.s.as_bytes()[pos] {
                b'\\' => {
                    let adv = match self.s[pos + 1..].chars().next() {
                        Some(c) if is_escapable(c) => 1 + c.len_utf8(),
                        _ => 1,
                    };
                    pos += adv;
                }
                b'`' => {
                    let run = self.s[pos..].bytes().take_while(|&x| x == b'`').count();
                    // 与主循环 try_code_span 同源：完整代码段整段跳过，闭 run 不存在则跳过 run
                    pos = code_span_close(self.s, pos, run).unwrap_or(pos + run);
                }
                b'<' => {
                    pos = html_tag_end(self.s, pos).unwrap_or(pos + 1);
                }
                _ => {
                    pos += self.s[pos..].chars().next().map_or(1, char::len_utf8);
                }
            }
        }
        n
    }

    /// 解析直到 `stop` 分隔符（留在原位不消费）或 EOF。
    /// 段内产出 token 流（原子节点 + 强调分隔符 run），收尾经阶段二匹配为节点。
    fn parse_until(
        &mut self,
        stop: Option<&'static str>,
        allow_link: bool,
        depth: usize,
    ) -> Vec<InlineNode> {
        let limit = self.layer_limit(stop);
        self.scan_bracket_pairs(limit);
        let mut toks: Vec<Tok> = Vec::new();
        while self.pos < self.s.len() {
            let rest = &self.s[self.pos..];
            if stop.is_some_and(|st| rest.starts_with(st)) {
                break;
            }
            if let Some(after) = rest.strip_prefix('\\') {
                // TeX 公式定界符 `\(…\)` / `\[…\]`：此处的反斜杠不是转义符，
                // 须先于通用转义分支判定。`\\` 会被上一轮转义分支成对消费，
                // 因此走到这里时前导反斜杠必为奇数个，无需再做奇偶判定。
                if depth < MAX_INLINE_DEPTH {
                    if let Some(node) = self.try_math_alias() {
                        toks.push(Tok::Node(node, 0));
                        continue;
                    }
                }
                // 转义 ASCII 标点则两字符皆为纯文本；否则 `\` 自身为普通字符
                match after.chars().next() {
                    Some(c) if is_escapable(c) => self.pos += 1 + c.len_utf8(),
                    _ => self.pos += 1,
                }
                continue;
            }
            if depth < MAX_INLINE_DEPTH {
                if let Some(node) = self
                    .try_html(depth)
                    .or_else(|| self.try_autolink())
                    .or_else(|| self.try_code_span())
                    .or_else(|| self.try_math())
                    .or_else(|| self.try_strikethrough(depth))
                    .or_else(|| self.try_highlight(depth))
                    .or_else(|| self.try_ins_del(depth))
                    .or_else(|| self.try_sup_sub(depth))
                    .or_else(|| self.try_footnote_ref())
                    .or_else(|| self.try_emoji())
                    .or_else(|| self.try_image())
                    .or_else(|| {
                        if allow_link {
                            self.try_link(depth)
                        } else {
                            None
                        }
                    })
                {
                    // 原子子树内的强调深度已由其内层 resolve 各自钳制（≤ MAX×EMPH 总深）
                    toks.push(Tok::Node(node, 0));
                    continue;
                }
                if let Some(d) = self.scan_delim_run() {
                    toks.push(d);
                    continue;
                }
            }
            // 普通字符：按 UTF-8 字符边界前进，保证不慢于线性、不切碎多字节字符。
            // 注意须按当前 pos 重新切片：scan_delim_run 对不可开闭的 run 已整段消费
            // （落为纯文本），循环顶部的 rest 已过期；run 在段尾时 pos 已至 EOF。
            // 反引号 run 同样整段消费：开 run 匹配失败时，run 内部任一位置都不能再
            // 作为开标记（CommonMark 的 run 是极大连续段，Example 347）。
            if self.pos < self.s.len() {
                let c = self.s[self.pos..].chars().next().unwrap();
                let adv = if c == '`' {
                    self.s[self.pos..]
                        .bytes()
                        .take_while(|&b| b == b'`')
                        .count()
                } else if c == '<' {
                    // 行内 HTML/自动链接形态整段跳过：标签内的 `[`/`]`/`*` 等不参与
                    // 行内解析（#0536：标签属性里的 `[ref]` 不成链）
                    match html_tag_end(self.s, self.pos) {
                        Some(end) => end - self.pos,
                        None => 1,
                    }
                } else {
                    c.len_utf8()
                };
                self.pos += adv;
            }
        }
        resolve_emphasis(toks, self.base)
    }

    /// `*`/`_` 分隔符 run：按 flanking 规则判定开/闭资格，整 run 记录为一个 token，
    /// 匹配时拆分消费。两侧皆不可开闭的 run 不落 token（直接是纯文本）。
    fn scan_delim_run(&mut self) -> Option<Tok> {
        let rest = &self.s[self.pos..];
        let chr = rest.as_bytes()[0];
        if chr != b'*' && chr != b'_' {
            return None;
        }
        let len = rest.bytes().take_while(|&b| b == chr).count();
        let start = self.pos;
        // flanking 取源文本原始相邻字符（转义消费不影响判定）；段首/段尾视为空白
        let prev = self.s[..start].chars().next_back();
        let next = rest[len..].chars().next();
        let prev_ws = prev.is_none_or(|c| c.is_whitespace());
        let prev_punct = prev.is_some_and(is_unicode_punctuation);
        let next_ws = next.is_none_or(|c| c.is_whitespace());
        let next_punct = next.is_some_and(is_unicode_punctuation);
        let left = !next_ws && (!next_punct || prev_ws || prev_punct);
        let right = !prev_ws && (!prev_punct || next_ws || next_punct);
        // `_` 追加 intraword 限制：词内（两侧非空白非标点）不可开、不可闭
        let (can_open, can_close) = if chr == b'_' {
            (
                left && (!right || prev_punct),
                right && (!left || next_punct),
            )
        } else {
            (left, right)
        };
        self.pos += len;
        (can_open || can_close).then_some(Tok::Delim(Delim {
            chr,
            start,
            len,
            can_open,
            can_close,
        }))
    }

    fn node(
        &self,
        kind: InlineKind,
        start: usize,
        content_start: usize,
        content_end: usize,
        url: Option<(usize, usize)>,
        children: Vec<InlineNode>,
    ) -> InlineNode {
        InlineNode {
            kind,
            range: Range::new(self.base + start, self.base + self.pos),
            content: Range::new(self.base + content_start, self.base + content_end),
            url: url.map(|(s, e)| Range::new(self.base + s, self.base + e)),
            title: None,
            children,
        }
    }

    /// 行内白名单 HTML 解析：`<kbd>Ctrl</kbd>` / `<br>` / `<img src="...">` 等。
    /// 分派位置在 try_autolink 之前（`<kbd>` 不是自动链接）。
    /// - 白名单 void 自闭合 → HtmlSelfClosed
    /// - 白名单 pair 配对成功 → Html + 子节点递归
    /// - 白名单 pair 配对失败 → HtmlLiteral（整段源码原样，吞至 EOF）
    /// - 白名单外 / 非合法开标签 → 返回 None（后续逻辑继续）
    fn try_html(&mut self, depth: usize) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        if !rest.starts_with('<') {
            return None;
        }
        let start = self.pos;
        let end_tag = html_tag_end(self.s, start)?;
        let open_src = &self.s[start + 1..end_tag - 1];
        // 自动链接先行：`<scheme:...>` / `<local@domain>` 不含空白、不含 `<`、标签名后
        // 直接接 `:` 或 `@`。这些形态不是合法 HTML 属性语法（属性名须以字母/`_` 开头、
        // 前须有空白）。open_src 不含空白 → 大概率是 autolink，放给 try_autolink。
        if !open_src
            .as_bytes()
            .iter()
            .any(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | b'>'))
            && open_src.find([':', '@']).is_some()
        {
            return None;
        }
        let (tag_name, self_closed, attrs) = parse_open_tag(open_src)?;
        let tag = HtmlTag::from_str(&tag_name)?; // 白名单外 → None，后续处理
                                                 // void 标签（<br> / <img>）：HTML5 允许省略 `/`，只要标签名合法就算自闭合
        if tag.is_void() {
            self.pos = end_tag;
            return Some(self.node(
                InlineKind::HtmlSelfClosed { tag, attrs },
                start,
                end_tag,
                end_tag,
                None,
                Vec::new(),
            ));
        }
        // pair 标签——自闭合写法非法（如 `<a />`）
        if self_closed {
            return None;
        }
        let close_lt = find_matching_close(self.s, end_tag, &tag_name);
        let Some(close_lt) = close_lt else {
            // 未闭合 → 整段 HtmlLiteral 吞到 EOF
            self.pos = self.s.len();
            let literal_end = self.s.len();
            let lit_kind = InlineKind::HtmlLiteral;
            return Some(self.node(lit_kind, start, start, literal_end, None, Vec::new()));
        };
        // 找闭标签的 `>` 位置
        let close_gt = html_tag_end(self.s, close_lt)?;
        // 交叉标签（`<kbd><mark>x</kbd></mark>`）：外层闭标签之后紧跟着内层未闭合
        // 标签的闭标签。整段源码按字面（HtmlLiteral）处理并吞掉两段闭标签，
        // 否则内层开标签已被降级为字面、外层闭标签后却漏出孤立的 `</mark>`，
        // 导出件会产出半开半闭的畸形 HTML。
        if let Some(end) = cross_tag_tail(self.s, start, close_gt) {
            self.pos = end;
            return Some(self.node(InlineKind::HtmlLiteral, start, start, end, None, Vec::new()));
        }
        // 递归解析内部
        let inner_start = end_tag;
        let inner_end = close_lt;
        let mut sub = InlineParser {
            s: &self.s[inner_start..inner_end],
            base: self.base + inner_start,
            refs: self.refs,
            pos: 0,
            bracket_pairs: Vec::new(),
            resolved_prefix: Vec::new(),
            backtick_runs: Vec::new(),
            adjacent_highlight_open: None,
        };
        let children = sub.parse_until(None, true, depth + 1);
        self.pos = close_gt;
        Some(self.node(
            InlineKind::Html { tag, attrs },
            start,
            inner_start,
            inner_end,
            None,
            children,
        ))
    }

    /// 自动链接（CommonMark §6.5）：`<scheme:...>` 或 `<local@domain>`。
    /// 内容不含空白/控制字符/`<`/`>`；URI 不做反斜杠转义（Example 603 的 `\[\` 原样）。
    fn try_autolink(&mut self) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        let inner = rest.strip_prefix('<')?;
        let rel = inner
            .bytes()
            .position(|c| c == b'>' || c == b'<' || c <= b' ' || c == 0x7f)?;
        if inner.as_bytes()[rel] != b'>' {
            return None;
        }
        let body = &inner[..rel];
        if !is_uri_autolink(body) && !is_email_autolink(body) {
            return None;
        }
        let start = self.pos;
        let content_end = start + 1 + rel;
        self.pos = content_end + 1;
        Some(self.node(
            InlineKind::Link,
            start,
            start + 1,
            content_end,
            Some((start + 1, content_end)),
            Vec::new(),
        ))
    }

    /// `` `code` ``：开/闭反引号 run 长度必须相等（CommonMark §6.1）；内容非空、原样
    /// （不嵌套）。`` ```foo`` `` 的闭 run 只有 2 个反引号 → 不成代码段（Example 347）。
    /// 用 parse_until 入口预扫的 backtick_runs 索引，O(runs) 直接找同长度闭 run。
    fn try_code_span(&mut self) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        let open = rest.bytes().take_while(|&b| b == b'`').count();
        if open == 0 {
            return None;
        }
        let search_start = self.pos + open;
        // 从预扫索引中找 search_start 之后、长度 == open 的第一个 run
        let close_pos = self
            .backtick_runs
            .iter()
            .find(|&&(rp, rl)| rp >= search_start && rl == open)
            .map(|&(rp, _)| rp)?;
        if close_pos == search_start {
            return None; // 空内容（` `` `）不成节点
        }
        let start = self.pos;
        let content_end = close_pos;
        self.pos = close_pos + open;
        Some(self.node(
            InlineKind::Code,
            start,
            start + open,
            content_end,
            None,
            Vec::new(),
        ))
    }

    /// TeX 分隔符别名 `\(…\)`：与 `$…$` 等价的行内公式（pandoc/KaTeX 生态常见写法），
    /// 内容为内部 TeX 源码，产出同一种 `InlineKind::Math`，三个渲染通道无需分叉。
    /// 括号内的 `\)` 若被反斜杠转义（`\\)`）不算闭合。
    ///
    /// 只认圆括号形式：`\[…\]` 在 CommonMark 里是转义方括号，块级/行内接管都会把作者
    /// 写的字面括号变成公式（`CASE-INL-022` 回归），故不做。
    fn try_math_alias(&mut self) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        if !rest.starts_with("\\(") {
            return None;
        }
        let close = b')';
        let start = self.pos;
        let bytes = rest.as_bytes();
        let mut i = 2usize;
        let rel = loop {
            let c = *bytes.get(i)?;
            if c == b'\\' {
                if bytes.get(i + 1) == Some(&close) {
                    break i;
                }
                i += 2; // 转义字符连同其后的字节整体跳过
                continue;
            }
            i += 1;
        };
        if rel == 2 {
            return None; // 空公式不开节点
        }
        let content_start = start + 2;
        let content_end = content_start + (rel - 2);
        self.pos = content_end + 2;
        Some(self.node(
            InlineKind::Math,
            start,
            content_start,
            content_end,
            None,
            Vec::new(),
        ))
    }

    /// `$math$`：内容非空、首尾非空格、闭 `$` 后不随数字（pandoc 规则）。
    /// 反斜杠转义的 `\$` 不是闭定界符（`$6 \$` 保持纯文本）。
    fn try_math(&mut self) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        if !rest.starts_with('$') {
            return None;
        }
        let inner = &rest[1..];
        let rel = find_unescaped_dollar(inner)?;
        let content = &inner[..rel];
        let ok = !content.is_empty()
            && !content.starts_with(char::is_whitespace)
            && !content.ends_with(char::is_whitespace)
            && !inner[rel + 1..]
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_digit());
        if !ok {
            return None;
        }
        let start = self.pos;
        let content_end = start + 1 + rel;
        self.pos = content_end + 1;
        Some(self.node(
            InlineKind::Math,
            start,
            start + 1,
            content_end,
            None,
            Vec::new(),
        ))
    }

    /// `~~del~~`（GFM 删除线）：最近闭标记成节点，内容非空，子节点递归。
    /// 单个 `~` 归下标（`try_sup_sub`），双连 `~~` 归本分支。
    fn try_strikethrough(&mut self, depth: usize) -> Option<InlineNode> {
        if !self.s[self.pos..].starts_with("~~") {
            return None;
        }
        let start = self.pos;
        self.pos = start + 2;
        // 内层 parse_until 会在本实例上重建（更小 limit 的）括号索引；先移出外层索引，
        // 返回后恢复，否则本层 stop 之后的 `[...]` 会查不到配对而丢失链接。
        let saved_pairs = std::mem::take(&mut self.bracket_pairs);
        let saved_prefix = std::mem::take(&mut self.resolved_prefix);
        let saved_runs = std::mem::take(&mut self.backtick_runs);
        let children = self.parse_until(Some("~~"), true, depth + 1);
        self.bracket_pairs = saved_pairs;
        self.resolved_prefix = saved_prefix;
        self.backtick_runs = saved_runs;
        let content_end = self.pos;
        if !self.s[content_end..].starts_with("~~") || content_end == start + 2 {
            self.pos = start; // 未闭合或空内容：还原，开标记按纯文本
            return None;
        }
        self.pos = content_end + 2;
        Some(self.node(
            InlineKind::Strikethrough,
            start,
            start + 2,
            content_end,
            None,
            children,
        ))
    }

    /// `==text==`（高亮，等价 `<mark>`）：最近闭标记成节点，内容非空，子节点递归。
    /// `===` 不作为开标记；闭标记若属于更长的 `=` run（`===`）同样不承认，
    /// 避免把 `===x===` 的边界错切。转义 `\==` 由通用转义扫描消费。
    ///
    /// 唯一例外是「两个相邻高亮的 4 连等号边界」：`==甲====乙==` 中间 `=` run
    /// 恰为 4 时，前两个作前一个高亮的闭标记、后两个作后一个高亮的开标记，
    /// 得到 `Highlight(甲)` + `Highlight(乙)`。该豁免只认长度恰为 4 的 run，
    /// 长度 3 或 ≥5 的 run 仍不可开/不可闭（`===x===` 整体保持字面文本）。
    fn try_highlight(&mut self, depth: usize) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        if !rest.starts_with("==") {
            return None;
        }
        // 开标记必须是长度恰为 2 的 `=` run（`===` 的任一位置都不开）；唯一放行
        // 的是上一高亮以 4 连 run 的前两个 `=` 闭合后、剩余 `==` 所在的位置。
        let prev_eq = self.pos > 0 && self.s.as_bytes()[self.pos - 1] == b'=';
        let after_adjacent_close = self.adjacent_highlight_open == Some(self.pos);
        if (prev_eq && !after_adjacent_close) || rest.as_bytes().get(2) == Some(&b'=') {
            return None;
        }
        let start = self.pos;
        self.pos = start + 2;
        let saved_pairs = std::mem::take(&mut self.bracket_pairs);
        let saved_prefix = std::mem::take(&mut self.resolved_prefix);
        let saved_runs = std::mem::take(&mut self.backtick_runs);
        let children = self.parse_until(Some("=="), true, depth + 1);
        self.bracket_pairs = saved_pairs;
        self.resolved_prefix = saved_prefix;
        self.backtick_runs = saved_runs;
        let content_end = self.pos;
        let content = &self.s[start + 2..content_end];
        // 闭标记须为长度恰为 2 的 run；跨行（含 `\n`）不识别。4 连 run 特例：
        // 前两个闭合并，后两个留给下一个高亮开启（见函数注释）。
        let close_prev_eq = content_end > 0 && self.s.as_bytes()[content_end - 1] == b'=';
        let run = self.s[content_end..]
            .bytes()
            .take_while(|&b| b == b'=')
            .count();
        let four_run = run == 4;
        let closed = !close_prev_eq
            && (run == 2 || four_run)
            && content_end > start + 2
            && !content.contains('\n');
        if !closed {
            self.pos = start; // 未闭合/空内容/跨行/`===` 边界：开标记按纯文本
            return None;
        }
        self.pos = content_end + 2;
        if four_run {
            // 剩余两个 `=` 成为下一个高亮的开标记（位置豁免「前导 `=`」约束）。
            self.adjacent_highlight_open = Some(self.pos);
        }
        Some(self.node(
            InlineKind::Highlight,
            start,
            start + 2,
            content_end,
            None,
            children,
        ))
    }

    /// `{++新增++}` / `{--删除--}`（CriticMarkup 修订子集）：Typora 与 MarkText 都不
    /// 识别这两种标记，本产品作为差异能力提供。
    ///
    /// 产出与作者手写 `<ins>` / `<del>` 同一种 `InlineKind::Html`，视图（下划线/删除线）、
    /// HTML 导出（`<ins>`/`<del>`）与 PDF 沿用既有分支，不为简写另开渲染路径。
    /// 边界：内容非空、不跨行；闭标记与开标记同类（`{++` 只由 `++}` 闭合）；
    /// 开标记的 `{` 被转义（`\{++x++}`）时由主循环转义分支消费，保持字面。
    fn try_ins_del(&mut self, depth: usize) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        let (tag, close) = if rest.starts_with("{++") {
            (HtmlTag::Ins, "++}")
        } else if rest.starts_with("{--") {
            (HtmlTag::Del, "--}")
        } else {
            return None;
        };
        let start = self.pos;
        self.pos = start + 3;
        // 与删除线/高亮同源：内层 parse_until 会重建括号索引，返回后须还原。
        let saved_pairs = std::mem::take(&mut self.bracket_pairs);
        let saved_prefix = std::mem::take(&mut self.resolved_prefix);
        let saved_runs = std::mem::take(&mut self.backtick_runs);
        let children = self.parse_until(Some(close), true, depth + 1);
        self.bracket_pairs = saved_pairs;
        self.resolved_prefix = saved_prefix;
        self.backtick_runs = saved_runs;
        let content_start = start + 3;
        let content_end = self.pos;
        let closed = content_end > content_start
            && self.s[content_end..].starts_with(close)
            && !self.s[content_start..content_end].contains('\n');
        if !closed {
            self.pos = start; // 未闭合/空内容/跨行：开标记按纯文本
            return None;
        }
        self.pos = content_end + 3;
        Some(self.node(
            InlineKind::Html {
                tag,
                attrs: Default::default(),
            },
            start,
            content_start,
            content_end,
            None,
            children,
        ))
    }

    /// `^上^` 上标 / `~下~` 下标（Typora 简写语法）：内容非空、不含空白、不跨行；
    /// 闭标记是任意一个未转义的同类定界符（`~~` 在开标记位置归删除线，故下标只在
    /// 单 `~` 处开启）。
    ///
    /// 产出 `InlineKind::Html { tag: Sup/Sub }`：与作者手写 `<sup>`/`<sub>` 共用同一条
    /// 渲染路径（视图缩字号+抬/降基线、HTML 导出 `<sup>`、PDF 缩放已在既有代码里就绪），
    /// 不为简写另开一套渲染分支，避免三个通道各写一遍导致画面分叉。
    /// 转义 `\^` / `\~` 由主循环转义分支消费，不会进本函数。
    ///
    /// 闭标记取「遇到的第一个同类字符」，因此 `^甲^^乙^` 解析为两个上标、
    /// `~甲~~~乙~~` 解析为下标 + 删除线（与 GFM 删除线的连号优先级一致）。
    fn try_sup_sub(&mut self, depth: usize) -> Option<InlineNode> {
        let ch = *self.s.as_bytes().get(self.pos)?;
        if ch != b'^' && ch != b'~' {
            return None;
        }
        // `~~` 是删除线开标记：本函数不抢（删除线分支在前，未闭合时才落到这里）。
        if ch == b'~' && self.s[self.pos..].starts_with("~~") {
            return None;
        }
        let b = self.s.as_bytes();
        let start = self.pos;
        let mut i = start + 1;
        let close = loop {
            let c = *b.get(i)?;
            // 空白/换行出现在内容里：不构成上下标（保持一致的可预期边界）
            if c == b' ' || c == b'\t' || c == b'\n' || c == b'\r' {
                return None;
            }
            if c == b'\\' {
                // 转义字符连同其后一字节整体跳过：`~a\~b~` 里的 `\~` 不作闭标记
                i += 2;
                continue;
            }
            if c == ch {
                break i;
            }
            i += 1;
        };
        if close == start + 1 {
            return None; // 空内容（`^^` / `~~`）不开节点
        }
        let content_start = start + 1;
        let mut sub = InlineParser {
            s: &self.s[content_start..close],
            base: self.base + content_start,
            refs: self.refs,
            pos: 0,
            bracket_pairs: Vec::new(),
            resolved_prefix: Vec::new(),
            backtick_runs: Vec::new(),
            adjacent_highlight_open: None,
        };
        let children = sub.parse_until(None, true, depth + 1);
        self.pos = close + 1;
        let tag = if ch == b'^' {
            HtmlTag::Sup
        } else {
            HtmlTag::Sub
        };
        Some(self.node(
            InlineKind::Html {
                tag,
                attrs: Default::default(),
            },
            start,
            content_start,
            close,
            None,
            children,
        ))
    }

    /// `:smile:`（GitHub 风格 emoji 短代码）：短代码必须命中码表（[`crate::emoji_glyph`]），
    /// 未知短代码不产出节点、按字面文本回退——`12:30:` / `http://a:80` 这类文本因此不受影响。
    ///
    /// 边界：短代码字符集 `[a-z0-9_+-]`、长度 2..=50；前后不得紧邻 ASCII 字母/数字/`_`/`:`
    /// （避免切开标识符与端口写法），中文可直接相邻（`甲:smile:乙` 仍成节点）。
    /// 代码段与自动链接在本分支之前消费，反引号内与 URL 内的 `:` 不受影响。
    fn try_emoji(&mut self) -> Option<InlineNode> {
        let b = self.s.as_bytes();
        if b.get(self.pos) != Some(&b':') {
            return None;
        }
        if self.pos > 0 {
            let prev = b[self.pos - 1];
            if prev.is_ascii_alphanumeric() || prev == b'_' || prev == b':' {
                return None;
            }
        }
        let rest = &self.s[self.pos + 1..];
        let mut len = 0usize;
        for (off, c) in rest.char_indices() {
            if c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || c == '+' || c == '-' {
                len = off + 1;
            } else {
                break;
            }
        }
        if !(2..=50).contains(&len) || rest.as_bytes().get(len) != Some(&b':') {
            return None;
        }
        crate::emoji_glyph(&rest[..len])?;
        if b.get(self.pos + 1 + len + 1)
            .is_some_and(|&c| c.is_ascii_alphanumeric() || c == b'_' || c == b':')
        {
            return None;
        }
        let start = self.pos;
        let content_start = start + 1;
        let content_end = content_start + len;
        self.pos = content_end + 1;
        Some(self.node(
            InlineKind::Emoji,
            start,
            content_start,
            content_end,
            None,
            Vec::new(),
        ))
    }

    /// `[^id]`（GFM 脚注引用）：节点 `content` 为 id 文本区间，不查定义——缺失定义
    /// 仍产出节点，由视图按编号表降级。id 字符集与块级 `parse_footnote_def` 同源
    /// （字母/数字/`-`/`_`/中文），故两处不会对同一个 `[^…]` 给出不同边界。
    /// `![^id]` 是图片语法：紧邻的未转义 `!` 使本分支让位，避免把图片 alt 拆成
    /// 一个 `!` 文本 + 脚注引用。
    fn try_footnote_ref(&mut self) -> Option<InlineNode> {
        let rest = &self.s[self.pos..];
        let inner = rest.strip_prefix("[^")?;
        if self.pos > 0 && self.s.as_bytes()[self.pos - 1] == b'!' && !self.is_escaped(self.pos - 1)
        {
            return None;
        }
        let mut id_len = 0usize;
        for (off, c) in inner.char_indices() {
            if c.is_alphanumeric() || c == '-' || c == '_' {
                id_len = off + c.len_utf8();
            } else {
                break;
            }
        }
        if id_len == 0 || inner.as_bytes().get(id_len) != Some(&b']') {
            return None;
        }
        let start = self.pos;
        let content_start = start + 2;
        let content_end = content_start + id_len;
        self.pos = content_end + 1;
        Some(self.node(
            InlineKind::FootnoteRef,
            start,
            content_start,
            content_end,
            None,
            Vec::new(),
        ))
    }

    /// 位置 `i` 的字符是否被反斜杠转义（前导连续反斜杠数为奇数）。
    fn is_escaped(&self, i: usize) -> bool {
        let mut n = 0;
        let mut k = i;
        while k > 0 && self.s.as_bytes()[k - 1] == b'\\' {
            n += 1;
            k -= 1;
        }
        n % 2 == 1
    }

    /// `[text](url)` / `[text][label]` / `[text][]` / `[text]`（shortcut）。
    /// 闭合 `]` 由括号栈配对定位（cmark 语义）：文本可含成对嵌套方括号（#0512）；
    /// 内层 `[...]` 先配对，内层成链则本开括号失效——链接不可嵌套链接（#0519/#0533）。
    /// 文本可嵌套除 Link 外的任意 inline。引用式查文档引用表，url 指向定义处 dest
    /// 绝对区间；查无定义按纯文本。
    fn try_link(&mut self, depth: usize) -> Option<InlineNode> {
        if !self.s[self.pos..].starts_with('[') {
            return None;
        }
        let start = self.pos;
        let text_end = self.bracket_pairs.get(start).cloned().flatten()?;
        // 内层淘汰：(start+1, text_end) 区间内有成链且非图片开括号的内层 [ → 淘汰本链接开括号
        let inner_resolved = self.resolved_prefix[text_end] - self.resolved_prefix[start + 1];
        if inner_resolved > 0 {
            return None;
        }
        // 分支 1：`](` inline 链接（优先于引用式）
        if self.s[text_end..].starts_with("](") {
            let after_open = text_end + 2;
            if let Some((url_s, url_e, title, end)) = parse_link_dest(self.s, after_open, false) {
                let children = self.link_children(start, text_end, depth);
                self.pos = end;
                let mut n = self.node(
                    InlineKind::Link,
                    start,
                    start + 1,
                    text_end,
                    Some((url_s, url_e)),
                    children,
                );
                n.title = title.map(|(s, e)| Range::new(self.base + s, self.base + e));
                return Some(n);
            }
            // 目标/title 不合法：回退到 shortcut 引用（#0568）
        }
        // 分支 2：`][label]` full / `][]` collapsed（查无定义即纯文本，不再试 shortcut）
        if self.s[text_end..].starts_with("][") {
            let ls = text_end + 2;
            let rel = scan_ref_label(&self.s[ls..])?;
            let le = ls + rel;
            // label 不含未转义 `[`（`\[` 合法）、长度 ≤999；空 label 取链接文本
            if le - ls > 999 {
                return None;
            }
            let label_src = if le == ls {
                &self.s[start + 1..text_end]
            } else {
                &self.s[ls..le]
            };
            let &(dest, title) = self.refs.get(&normalize_label(label_src))?;
            let children = self.link_children(start, text_end, depth);
            self.pos = le + 1;
            let mut n = self.node(InlineKind::Link, start, start + 1, text_end, None, children);
            n.url = Some(dest); // 绝对区间：定义处 dest
            n.title = title; // 绝对区间：定义处 title
            return Some(n);
        }
        // 分支 3：shortcut——以链接文本为 label 查表
        let &(dest, title) = self
            .refs
            .get(&normalize_label(&self.s[start + 1..text_end]))?;
        let children = self.link_children(start, text_end, depth);
        self.pos = text_end + 1;
        let mut n = self.node(InlineKind::Link, start, start + 1, text_end, None, children);
        n.url = Some(dest);
        n.title = title;
        Some(n)
    }

    /// 链接文本子节点：文本区间已知为 (start, text_end)，子解析不再被 `]` 截断
    /// （嵌套方括号已由 link_close 平衡）；文本内不允许 Link（allow_link=false）。
    fn link_children(&self, start: usize, text_end: usize, depth: usize) -> Vec<InlineNode> {
        let mut sub = InlineParser {
            s: &self.s[start + 1..text_end],
            base: self.base + start + 1,
            refs: self.refs,
            pos: 0,
            bracket_pairs: Vec::new(),
            resolved_prefix: Vec::new(),
            backtick_runs: Vec::new(),
            adjacent_highlight_open: None,
        };
        sub.parse_until(None, false, depth + 1)
    }

    /// 配对 (o, p) 能否成链/成图：`](`+合法目标、`][label]`/`][]`+定义、shortcut+定义。
    /// 只服务链接开括号的淘汰判定（`!` 前的图片开括号已排除），故目标严格半角。
    fn pair_resolves(&self, o: usize, p: usize) -> bool {
        let after = &self.s[p + 1..];
        if after.starts_with('(') && parse_link_dest(self.s, p + 2, false).is_some() {
            return true;
        }
        if after.starts_with('[') {
            let ls = p + 2;
            let Some(rel) = scan_ref_label(&self.s[ls..]) else {
                return false;
            };
            let le = ls + rel;
            if le - ls > 999 {
                return false;
            }
            let src = if le == ls {
                &self.s[o + 1..p]
            } else {
                &self.s[ls..le]
            };
            return self.refs.contains_key(&normalize_label(src));
        }
        self.refs.contains_key(&normalize_label(&self.s[o + 1..p]))
    }

    /// `![alt](url)` / `![alt][label]` / `![alt][]` / `![alt]`：alt 可空、为纯文本
    /// （不产生子节点）；闭合 `]` 与链接同一套括号配对。未闭合或查无定义按纯文本。
    /// 目标定界符同时接受半角 `(` `)` 与全角 `（` `）`（允许混用），但只在
    /// `![alt]` 之后**紧跟**定界符时生效，且必须找到配对闭合符。
    fn try_image(&mut self) -> Option<InlineNode> {
        if !self.s[self.pos..].starts_with("![") {
            return None;
        }
        let start = self.pos;
        let alt_end = self.bracket_pairs.get(start + 1).cloned().flatten()?;
        // 图片开括号 ours_is_image=true，内层成链不淘汰（inner_pair_kills_opener 恒 false）
        // 分支 1：`](` / `]（` inline 图片
        let open_len = if self.s[alt_end..].starts_with("](") {
            2
        } else if self.s[alt_end..].starts_with("]（") {
            1 + FW_OPEN.len()
        } else {
            0
        };
        if open_len > 0 {
            let after_open = alt_end + open_len;
            let dest = parse_link_dest(self.s, after_open, true).or_else(|| {
                // 全角定界符容错：目标含空格时标准解析在空白处即止，无法闭合成图。
                // 仅当定界符确实用了全角（开标记全角，或同一行内出现全角闭括号）才放宽，
                // 纯 ASCII 图片（`![a](x y)`）保持 CommonMark 语义按纯文本。
                let used_fullwidth = open_len > 2
                    || self.s[after_open..]
                        .split(['\n', '\r'])
                        .next()
                        .is_some_and(|line| line.contains('（') || line.contains('）'));
                if used_fullwidth {
                    parse_image_dest_spaces(self.s, after_open)
                } else {
                    None
                }
            });
            if let Some((url_s, url_e, title, end)) = dest {
                self.pos = end;
                let mut n = self.node(
                    InlineKind::Image,
                    start,
                    start + 2,
                    alt_end,
                    Some((url_s, url_e)),
                    Vec::new(),
                );
                n.title = title.map(|(s, e)| Range::new(self.base + s, self.base + e));
                return Some(n);
            }
            // 目标/title 不合法：回退到 shortcut 引用
        }
        // 分支 2：`][label]` / `][]`
        if self.s[alt_end..].starts_with("][") {
            let ls = alt_end + 2;
            let rel = scan_ref_label(&self.s[ls..])?;
            let le = ls + rel;
            if le - ls > 999 {
                return None;
            }
            let label_src = if le == ls {
                &self.s[start + 2..alt_end]
            } else {
                &self.s[ls..le]
            };
            let &(dest, title) = self.refs.get(&normalize_label(label_src))?;
            self.pos = le + 1;
            let mut n = self.node(
                InlineKind::Image,
                start,
                start + 2,
                alt_end,
                None,
                Vec::new(),
            );
            n.url = Some(dest);
            n.title = title;
            return Some(n);
        }
        // 分支 3：shortcut 图片
        let &(dest, title) = self
            .refs
            .get(&normalize_label(&self.s[start + 2..alt_end]))?;
        self.pos = alt_end + 1;
        let mut n = self.node(
            InlineKind::Image,
            start,
            start + 2,
            alt_end,
            None,
            Vec::new(),
        );
        n.url = Some(dest);
        n.title = title;
        Some(n)
    }
}

/// 扫描引用标签 `s`（`[` 之后的内容）：返回结束 `]` 的相对字节偏移。
///
/// 反斜杠转义的 ASCII 标点（如 `\[` / `\]`）不计入括号语义，因此标签里允许出现
/// 转义方括号（Example 549：`[ref\[]: /uri`）；未转义 `[` 终止判定（非法标签）。
fn scan_ref_label(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'\\' if i + 1 < b.len() && b[i + 1].is_ascii_punctuation() => i += 2,
            b'[' => return None,
            b']' => return Some(i),
            _ => i += 1,
        }
    }
    None
}
