use crate::buffer::Buffer;
use crate::range::Range;
use crate::syntax::model::BlockKind;

use super::container::strip_containers;
use super::scan::{indent_info, indented_code_lines, line_text, scan_blocks};

// ===== 链接引用定义（0c P0-1） =====
//
// CommonMark 0.31.2：`[label]: dest "title"`。逐条取舍（钉在测试上）：
// - 缩进 ≤3 空格；label 1–999 字节、无未转义 `[`/`]`、至少一个非空白字符、不跨行。
// - `:` 与 dest、dest 与 title 间允许空白 + 至多一个换行；dest 为 `<…>`（内无 `<`/换行）
//   或裸串（无空白/控制字符/`<`，未转义括号须平衡；空 dest 仅 `<>` 合法）。
// - title 可选：`"…"`/`'…'`/`(…)`，不跨行；换行后若以引号/`(` 开头则必须是纯 title 行，
//   否则整个定义非法（Example 193）；定义尾部只允许空白至行尾（Example 190）。
// - 定义只识别于块起始，不打断进行中的段落；引用块内定义 v0 不支持（已知分歧）。
// - label 匹配规范化：trim + 内部空白折叠 + Unicode lowercase；label 内反斜杠转义
//   不解析（v0 简化）。同 label 重复定义 first wins。
// - 定义行产出独立块 LinkRefDef（编辑器可见、不背叛源码），注册进文档引用表；
//   HTML 导出为空输出，inline 为空。

/// 引用表：规范化 label → (dest 区间, title 区间)，文档绝对字节偏移。
pub(crate) type RefMap = std::collections::HashMap<String, (Range, Option<Range>)>;

/// 规范化 label：折叠内部空白为单空格 + Unicode case folding（不解反斜杠转义，v0 简化）。
/// `to_lowercase` 不处理 `ß`/`ẞ` → `ss`（CommonMark 要求），此处补上。
pub(crate) fn normalize_label(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
        .replace(['\u{00DF}', '\u{1E9E}'], "ss") // ß/ẞ → ss（to_lowercase 已转 ß，双保险）
}

/// 定义解析结果；区间为 `base` 基准的绝对偏移。
pub(crate) struct RefDefAst {
    pub label: Range,
    pub dest: Range,
    pub title: Option<Range>,
    /// 定义终点（dest/title 末尾字节的相对偏移）；其后至行尾已保证纯空白。
    pub len: usize,
}

/// 跳过行内空白（空格/制表符，不含 `\r`——其仅出现于行尾，与 `\n` 一并处理）。
fn skip_inline_ws(b: &[u8], i: &mut usize) {
    while matches!(b.get(*i), Some(b' ') | Some(b'\t') | Some(b'\r')) {
        *i += 1;
    }
}

/// 跳过空白 + 至多一个换行（`:` 与 dest、dest 与 title 间的合法间隔）。
fn skip_ws_one_newline(b: &[u8], i: &mut usize) {
    skip_inline_ws(b, i);
    if b.get(*i) == Some(&b'\n') {
        *i += 1;
        skip_inline_ws(b, i);
    }
}

/// 在 `text` 开头解析一个链接引用定义（`base` 为 text 起点的文档绝对偏移）。
/// text 可含后续行（dest/title 允许换行）；失败返回 None（调用方按段落处理）。
pub(crate) fn parse_link_ref_def(text: &str, base: usize) -> Option<RefDefAst> {
    let b = text.as_bytes();
    let mut i = 0;
    while b.get(i) == Some(&b' ') {
        i += 1;
    }
    if i > 3 {
        return None; // 缩进超限：属缩进代码块领地
    }
    // label：`[...]`，无未转义方括号，可跨行（CommonMark），至少一个非空白
    if b.get(i) != Some(&b'[') {
        return None;
    }
    let ls = i + 1;
    // `[^id]: …` 属脚注定义（GFM），显式排除，避免被当作 label 为 `^id` 的链接
    // 引用（块级判定已优先走 footnote_def，此处是第二道保险）。
    if b.get(ls) == Some(&b'^') {
        return None;
    }
    let mut j = ls;
    let mut has_non_ws = false;
    let le = loop {
        match b.get(j) {
            None => return None,
            Some(b'\\') => j += 2,
            Some(b'[') => return None,
            Some(b']') => break j,
            Some(b'\n') => {
                // label 可跨行，但空行终止 label
                let mut k = j + 1;
                while matches!(b.get(k), Some(b' ') | Some(b'\t')) {
                    k += 1;
                }
                if matches!(b.get(k), Some(b'\n') | None) {
                    return None;
                }
                j += 1;
            }
            Some(&c) => {
                if !c.is_ascii_whitespace() {
                    has_non_ws = true;
                }
                j += 1;
            }
        }
    };
    if le - ls > 999 || !has_non_ws {
        return None;
    }
    j = le + 1;
    if b.get(j) != Some(&b':') {
        return None;
    }
    j += 1;
    skip_ws_one_newline(b, &mut j);
    // dest：`<…>` 或裸串
    let (ds, de, after) = match b.get(j) {
        Some(b'<') => {
            let s = j + 1;
            let mut k = s;
            loop {
                match b.get(k) {
                    None | Some(b'\n') | Some(b'<') => return None,
                    // 反斜杠只转义 ASCII 标点：`\>` 不是闭合尖括号，
                    // 因此 `<x\>` 应判为缺少合法 dest（与 CommonMark 一致）。
                    Some(b'\\') => match b.get(k + 1) {
                        Some(&n) if n.is_ascii_punctuation() => k += 2,
                        _ => k += 1,
                    },
                    Some(b'>') => break (s, k, k + 1),
                    _ => k += 1,
                }
            }
        }
        Some(&c) if !c.is_ascii_whitespace() => {
            let s = j;
            let mut k = j;
            let mut depth = 0i32;
            loop {
                match b.get(k) {
                    // 反斜杠只转义 ASCII 标点。行尾孤立反斜杠（`\` 后是换行/EOF/空白）
                    // 按字面处理：不能把换行当作被转义字符而继续扫描，否则 dest 会跨行
                    // 吞掉下一行正文；也不能越过 `text` 末尾破坏行内 IR 不变量。
                    Some(b'\\') => match b.get(k + 1) {
                        Some(&n) if n.is_ascii_punctuation() => k += 2,
                        _ => k += 1,
                    },
                    Some(b'(') => {
                        depth += 1;
                        k += 1;
                    }
                    Some(b')') => {
                        if depth == 0 {
                            break;
                        }
                        depth -= 1;
                        k += 1;
                    }
                    Some(&c2) if c2.is_ascii_whitespace() || c2 == b'<' || c2 < 0x20 => break,
                    None => break,
                    Some(_) => k += 1,
                }
            }
            if k == s || depth != 0 {
                return None;
            }
            (s, k, k)
        }
        _ => return None, // 缺 dest（裸 `[foo]:` 非法）
    };
    j = after;
    // 终点默认为 dest 尾；其后行内空白跳过，再判 title / 行尾
    let mut end = de;
    let ws_start = j;
    skip_inline_ws(b, &mut j);
    // title 起点候选：同行剩余非空白，或（换行后）下一行行首
    let mut t = j;
    let crossed_newline = if b.get(t) == Some(&b'\n') {
        t += 1;
        skip_inline_ws(b, &mut t);
        true
    } else {
        false
    };
    // title 与 dest 间必须至少一个空白/换行：`<bar>(baz)` 中 title 紧贴 dest 整体非法
    // （Example 201）；换行本身即合法间隔，不受此限。
    if !crossed_newline
        && j == ws_start
        && matches!(b.get(t), Some(b'"') | Some(b'\'') | Some(b'('))
    {
        return None;
    }
    match b.get(t).copied() {
        // 行尾/EOF：无 title，定义结束于 dest
        None | Some(b'\n') => {}
        Some(o @ (b'"' | b'\'' | b'(')) => {
            let closer = match o {
                b'"' => b'"',
                b'\'' => b'\'',
                _ => b')',
            };
            let ts = t + 1;
            let mut m = ts;
            let te = loop {
                match b.get(m) {
                    Some(b'\\') => m += 2,
                    Some(&c) if c == closer => break m,
                    // `(…)` 内不允许未转义 `(`；`(…)` title 不跨行
                    Some(b'(') if closer == b')' => return None,
                    Some(b'\n') if closer == b')' => return None,
                    // `"…"` / `'…'` title 可跨行（CommonMark），但空行终止 title。
                    Some(b'\n') => {
                        // 检查下一行是否为空行（仅空白至下一个 \n）
                        let mut k = m + 1;
                        while matches!(b.get(k), Some(b' ') | Some(b'\t')) {
                            k += 1;
                        }
                        if matches!(b.get(k), Some(b'\n') | None) {
                            return None; // 空行 → title 非法
                        }
                        m += 1;
                    }
                    None => return None,
                    Some(_) => m += 1,
                }
            };
            // title 尾部：至行尾/EOF 只允许空白
            let mut k = te + 1;
            skip_inline_ws(b, &mut k);
            if b.get(k).is_some_and(|&c| c != b'\n') {
                // 同行 title 后跟正文 → 整体非法（Example 190/193）；换行后的 title
                // 无效时，定义本身仍以 dest 结束，title 行留给后续段落（Example 210）。
                if crossed_newline {
                    return Some(RefDefAst {
                        label: Range::new(base + ls, base + le),
                        dest: Range::new(base + ds, base + de),
                        title: None,
                        len: de,
                    });
                }
                return None;
            }
            let _ = crossed_newline;
            end = te;
            return Some(RefDefAst {
                label: Range::new(base + ls, base + le),
                dest: Range::new(base + ds, base + de),
                title: Some(Range::new(base + ts, base + te)),
                len: end + 1, // 含闭引号
            });
        }
        Some(_) => {
            // dest 后同行有非空白且非 title → 非法；换行后非引号开头 → 无 title 定义
            if !crossed_newline {
                return None;
            }
        }
    }
    Some(RefDefAst {
        label: Range::new(base + ls, base + le),
        dest: Range::new(base + ds, base + de),
        title: None,
        len: end,
    })
}

/// 块起始处识别链接引用定义，返回消耗行数（1–N）。非定义返回 None。
pub(super) fn link_ref_def(buf: &Buffer, line: usize, total: usize) -> Option<usize> {
    let mut text = line_text(buf, line);
    let mut starts = vec![0usize];
    // label/title 均可跨行（CommonMark），多读几行以覆盖（上限 10 行）。
    for k in 1..10usize {
        if line + k >= total {
            break;
        }
        starts.push(text.len());
        text.push_str(&line_text(buf, line + k));
    }
    let ast = parse_link_ref_def(&text, 0)?;
    // 消耗行数 = 终点覆盖到的行数（行起点 ≤ 终点位置）
    Some(starts.iter().filter(|&&s| s <= ast.len).count().max(1))
}

// ===== 脚注定义（GFM `[^id]: 内容`） =====
//
// 与 LinkRefDef 同构（块起始识别、不打断进行中段落、独立块、源码渲染、无 inline），
// 取舍如下：
// - id 限定为字母/数字/`-`/`_`/中文（Unicode alphanumeric 已覆盖中文），不含空白
//   与 `]`。比 GFM「任意非空白字符」保守：`[^…]` 与图片/链接语法相邻时不会产生
//   歧义解析，也避免 id 里混入 `^` 等标记字符。
// - 续行须缩进 ≥4 列（tab 按 4 列制表位展开，与缩进代码块同一口径）；空行夹在
//   续行之间可保留，末尾空行不计入块区间。GFM 的续行规则正是 4 空格缩进，故直接
//   复用 `indented_code_lines` 的行吞噬逻辑，保证与既有缩进语义完全一致。
// - 引用块内的定义走 `scan_quote_defs` 同一容器剥离路径（见下方 `def_lines`）：
//   这些行被排除出 inline，否则定义行自身会被解析成引用；脚注定义不注册进链接
//   引用表，`quote_link_ref_defs` 遇到它们会因 `^` 前缀被显式跳过。

/// 解析脚注定义首行，返回 (id 区间, 首行内容区间)，均为 `base` 基准绝对偏移。
/// 内容区间自 `:` 之后至行尾（不含换行）；非法定义返回 None。
pub(crate) fn parse_footnote_def(line: &str, base: usize) -> Option<(Range, Range)> {
    let (indent, start) = indent_info(line);
    if indent > 3 {
        return None;
    }
    let b = line.as_bytes();
    if b.get(start) != Some(&b'[') || b.get(start + 1) != Some(&b'^') {
        return None;
    }
    let id_start = start + 2;
    let mut i = id_start;
    loop {
        let Some(&c) = b.get(i) else {
            return None; // 未闭合 `]`：不是定义
        };
        if c == b']' {
            break;
        }
        let ch = line[i..].chars().next()?;
        if !(ch.is_alphanumeric() || ch == '-' || ch == '_') {
            return None;
        }
        i += ch.len_utf8();
    }
    let id_end = i;
    if id_end == id_start || b.get(id_end + 1) != Some(&b':') {
        return None;
    }
    let content_start = id_end + 2;
    let line_end = line.trim_end_matches(['\r', '\n']).len();
    Some((
        Range::new(base + id_start, base + id_end),
        Range::new(base + content_start.min(line_end), base + line_end),
    ))
}

/// 块起始处识别脚注定义，返回消耗行数。首行前缀合法后，续行口径与缩进代码块
/// 完全一致（空行暂存、非空行须缩进 ≥4 列、末尾空行不计入）。
pub(super) fn footnote_def(buf: &Buffer, line: usize, total: usize) -> Option<usize> {
    parse_footnote_def(&line_text(buf, line), 0)?;
    Some(indented_code_lines(buf, line, total))
}

/// 引用块的容器剥离视图 + 其中定义块（LinkRefDef / FootnoteDef）的行区间
/// （剥离视图与原文行 1:1 对应）。
struct QuoteDefScan {
    /// 剥离容器标记后的文本（临时 Buffer，行号与原文一致）。
    buf: Buffer,
    /// (剥离行起点, 该行内容文档绝对起点)
    line_map: Vec<(usize, usize)>,
    /// 定义块覆盖的行区间 [start, end)，两类定义同走此路径。
    def_lines: Vec<(usize, usize)>,
}

/// 剥除引用块各行容器标记并扫描其中的 LinkRefDef 块；无 `]:` 快路径返回 None
/// （热路径上不为普通引用块分配临时 Buffer）。
fn scan_quote_defs(text: &str, base: usize) -> Option<QuoteDefScan> {
    if !text.contains("]:") {
        return None;
    }
    let mut stripped = String::with_capacity(text.len());
    let mut line_map: Vec<(usize, usize)> = Vec::new();
    let mut off = 0usize;
    for line in text.split_inclusive('\n') {
        let content = strip_containers(line);
        line_map.push((stripped.len(), base + off + (line.len() - content.len())));
        stripped.push_str(content);
        off += line.len();
    }
    if line_map.is_empty() {
        return None;
    }
    let buf = Buffer::new(&stripped);
    // 剥离文本走同一套块扫描：保证「定义不能打断进行中段落」等规则与顶层一致。
    // 脚注定义与链接引用定义共用容器剥离路径，两类行都必须从 inline 中剔除。
    let def_lines = scan_blocks(&buf, 0, buf.line_count())
        .into_iter()
        .filter(|(k, _, _)| matches!(k, BlockKind::LinkRefDef | BlockKind::FootnoteDef))
        .map(|(_, s, e)| (s, e))
        .collect();
    Some(QuoteDefScan {
        buf,
        line_map,
        def_lines,
    })
}

/// 引用块内属于定义块（链接引用定义 / 脚注定义）的行区间（行号为块内相对行）。
/// 这些行不产生 inline（Example 218：定义被消耗后引用块为空）。
pub(crate) fn quote_def_lines(text: &str) -> Vec<(usize, usize)> {
    scan_quote_defs(text, 0)
        .map(|s| s.def_lines)
        .unwrap_or_default()
}

/// 引用块内的链接引用定义（CommonMark：容器内定义对全文档可见，Example 218）。
/// 返回 (规范化 label, dest 区间, title 区间)，区间为文档绝对偏移。
pub(crate) fn quote_link_ref_defs(text: &str, base: usize) -> Vec<(String, Range, Option<Range>)> {
    let Some(scan) = scan_quote_defs(text, base) else {
        return Vec::new();
    };
    // 剥离偏移 → 文档绝对偏移（行内内容 1:1 连续）
    let map = |p: usize| -> usize {
        let idx = scan.line_map.partition_point(|&(ls, _)| ls <= p) - 1;
        scan.line_map[idx].1 + (p - scan.line_map[idx].0)
    };
    let mut out = Vec::new();
    for &(s, e) in &scan.def_lines {
        let bs = scan.buf.offset_of_line(s);
        let be = if e < scan.buf.line_count() {
            scan.buf.offset_of_line(e)
        } else {
            scan.buf.len()
        };
        let seg = scan.buf.slice(bs, be);
        let Some(ast) = parse_link_ref_def(&seg, 0) else {
            continue;
        };
        // label 从剥离文本规范化（跨行 label 才不会带进 `>` 标记）
        let label = normalize_label(&seg[ast.label.start..ast.label.end]);
        let dest = Range::new(map(bs + ast.dest.start), map(bs + ast.dest.end));
        let title = ast
            .title
            .map(|t| Range::new(map(bs + t.start), map(bs + t.end)));
        out.push((label, dest, title));
    }
    out
}
