use crate::buffer::Buffer;
use crate::syntax::model::{AdmonitionType, BlockKind};

use super::container::{
    expand_container_tables, quote_callout_marker_line, quote_lines, quote_marker_pos,
    split_list_container, split_quote_container,
};
use super::frontmatter::{
    frontmatter_close, frontmatter_open, looks_like_json_frontmatter, looks_like_toml_frontmatter,
    looks_like_yaml_frontmatter, math_marker,
};
use super::html::{
    html_block_interrupts_paragraph, html_block_lines, html_block_start, is_single_img_line,
    try_details_block, HtmlStart,
};
use super::list::{list_mark, scan_list_region, ListMark};
use super::refs::{footnote_def, link_ref_def};
use super::table::{has_unescaped_pipe, parse_delim_row, split_row, table_rows};
use super::ScannedBlock;

/// 扫描 `[from_line, total)` 内的全部块（跳过空行），返回未做容器展开的原始
/// 扫描单元。容器内表格切段（B2）与 details 子块切分（B3）由
/// [`scan_blocks_meta`] 负责——该函数是建块唯一入口；本函数保留给需要
/// 「整块」形态的调用方（引用内定义扫描、解析单测）。
pub(super) fn scan_blocks(
    buf: &Buffer,
    from_line: usize,
    total: usize,
) -> Vec<(BlockKind, usize, usize)> {
    // 容器内表格切段（B2）保留；details 子块切分（B3）只在建块入口
    // `scan_blocks_meta` 生效——本函数的调用方（引用内定义扫描、解析单测）
    // 依赖「details 一个块」的整块形态。
    let mut out = Vec::new();
    for (kind, s, e) in scan_blocks_raw(buf, from_line, total) {
        match kind {
            BlockKind::BlockQuote => {
                let mut scanned = Vec::new();
                // 带 `[!TYPE]` 首行的引用块是 Admonition / Callout 变体：只切
                // Mermaid，不切表格（保持表格留在提示框内的既有行为）。
                let split_tables = !quote_callout_marker_line(&line_text(buf, s));
                split_quote_container(
                    buf,
                    s,
                    e,
                    BlockKind::BlockQuote,
                    split_tables,
                    None,
                    &mut scanned,
                );
                out.extend(scanned.into_iter().map(|b| (b.kind, b.start, b.end)));
            }
            // GFM Admonition 是引用块首行变体：只切 Mermaid，不切表格。
            BlockKind::Admonition(_) => {
                let mut scanned = Vec::new();
                split_quote_container(buf, s, e, kind, false, None, &mut scanned);
                out.extend(scanned.into_iter().map(|b| (b.kind, b.start, b.end)));
            }
            BlockKind::ListItem { .. } => {
                let mut scanned = Vec::new();
                split_list_container(buf, s, e, kind, None, &mut scanned);
                out.extend(scanned.into_iter().map(|b| (b.kind, b.start, b.end)));
            }
            other => out.push((other, s, e)),
        }
    }
    out
}

/// 同 [`scan_blocks`]，另携带容器上下文（Session 建块用）。
pub(crate) fn scan_blocks_meta(buf: &Buffer, from_line: usize, total: usize) -> Vec<ScannedBlock> {
    expand_container_tables(buf, scan_blocks_raw(buf, from_line, total))
}

pub(super) fn scan_blocks_raw(
    buf: &Buffer,
    from_line: usize,
    total: usize,
) -> Vec<(BlockKind, usize, usize)> {
    let mut out = Vec::new();
    let mut line = from_line;
    // Front Matter：仅文档首行（line == 0）可能命中；增量重扫时 from_line > 0 跳过
    if line == 0 && line < total {
        let text = line_text(buf, line);
        if let Some((ch, flen)) = frontmatter_open(&text) {
            let start_line = line;
            let body_start = line + 1;
            let mut consumed = 1usize;
            let mut closed = false;
            // 扫描闭围栏
            while line + consumed < total {
                if frontmatter_close(&line_text(buf, line + consumed), ch, flen) {
                    consumed += 1;
                    closed = true;
                    break;
                }
                consumed += 1;
            }
            // Front Matter 必须有 body 内容，且 body 须与围栏语法匹配
            // （`---` → YAML，`+++` → TOML）。未闭合时 body 包含至 EOF 的全部行，
            // 不得把最后一行当作闭围栏排除掉。
            if consumed > 1 {
                let body_end = if closed {
                    line + consumed - 1
                } else {
                    line + consumed
                };
                let body_lines: Vec<String> = (line + body_start..body_end)
                    .map(|l| line_text(buf, l))
                    .collect();
                let body_trimmed: Vec<&str> = body_lines.iter().map(|s| s.trim()).collect();
                let looks_like = if ch == b'+' {
                    looks_like_toml_frontmatter(&body_trimmed)
                } else if ch == b';' {
                    looks_like_json_frontmatter(&body_trimmed)
                } else {
                    looks_like_yaml_frontmatter(&body_trimmed)
                };
                if looks_like {
                    let body = body_lines.join("\n");
                    out.push((
                        BlockKind::FrontMatter(body),
                        start_line,
                        start_line + consumed,
                    ));
                    line += consumed;
                }
            }
        }
    }
    while line < total {
        if line_text(buf, line).trim().is_empty() {
            line += 1;
            continue;
        }
        let (mut v, consumed) = scan_next_raw(buf, line, total);
        out.append(&mut v);
        line += consumed;
    }
    out
}

/// 扫描以 `line` 起始的一个扫描单元：普通块为单块；列表标记行触发区域扫描，
/// 整片列表（嵌套项/续块，0c P0-3）一次产出。返回 (块序列, 消耗行数)。
/// 同 [`scan_next`]，另携带容器上下文。
pub(crate) fn scan_next_meta(
    buf: &Buffer,
    line: usize,
    total: usize,
) -> (Vec<ScannedBlock>, usize) {
    let (v, n) = scan_next_raw(buf, line, total);
    (expand_container_tables(buf, v), n)
}

fn scan_next_raw(
    buf: &Buffer,
    line: usize,
    total: usize,
) -> (Vec<(BlockKind, usize, usize)>, usize) {
    let text = line_text(buf, line);
    // 缩进 ≥4 列（tab 展开后）属缩进代码领地：先于一切标记判定
    if indent_info(&text).0 >= 4 {
        let (kind, n) = scan_one(buf, line, total);
        return (vec![(kind, line, line + n)], n);
    }
    let t = text.trim_start();
    // 判定序与 scan_one 一致：ATX/围栏/数学/分隔线/引用 优先于列表
    let earlier = atx_level(t).is_some()
        || is_fence(&text)
        || math_marker(text.trim()).is_some()
        || is_thematic_break(t)
        || quote_marker_pos(&text).is_some();
    if !earlier && list_mark(&text).is_some_and(|m| m.indent_cols <= 3) {
        return scan_list_region(buf, line, total);
    }
    let (kind, n) = scan_one(buf, line, total);
    (vec![(kind, line, line + n)], n)
}

/// 扫描单个非列表块，返回 (种类, 消耗行数)。列表项由 `scan_next` 的区域扫描接管。
pub(super) fn scan_one(buf: &Buffer, line: usize, total: usize) -> (BlockKind, usize) {
    let text = line_text(buf, line);
    // 缩进代码块（0c P1）：前导缩进 ≥4 列优先于一切块标记（`    # foo` 是代码）。
    // 空行暂存、非空行须 ≥4 列续块；末尾空行不计入块区间。
    if indent_info(&text).0 >= 4 {
        return (
            BlockKind::IndentedCode,
            indented_code_lines(buf, line, total),
        );
    }
    let t = text.trim_start();
    if let Some(level) = atx_level(t) {
        return (BlockKind::AtxHeading(level), 1);
    }
    if let Some((ch, len, lang)) = fence_open(&text) {
        let kind = if lang
            .as_deref()
            .is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
        {
            BlockKind::Mermaid
        } else {
            BlockKind::FencedCode(lang)
        };
        let mut n = 1;
        while line + n < total {
            if fence_close(&line_text(buf, line + n), ch, len) {
                return (kind, n + 1);
            }
            n += 1;
        }
        return (kind, n); // 未闭合围栏吞咽至 EOF（GFM 行为）
    }
    match math_marker(text.trim()) {
        Some(true) => return (BlockKind::Math, 1), // 单行 `$$x$$`
        Some(false) => {
            let mut n = 1;
            while line + n < total {
                if line_text(buf, line + n).trim() == "$$" {
                    return (BlockKind::Math, n + 1);
                }
                n += 1;
            }
            return (BlockKind::Math, n); // 未闭合吞咽至 EOF（与围栏一致）
        }
        None => {}
    }
    // 分隔线先于列表项判定：`---` 不是列表项（列表标记后须为空白或行尾）。
    if is_thematic_break(t) {
        return (BlockKind::ThematicBreak, 1);
    }
    // 独立一行的 `<hr>` / `<hr/>` 等价分隔线（REN-SWEEP-005）：先于 HTML 块判定，
    // 否则会落进类型 6 的 HtmlBlock 代码卡，与 `<script>` 同外观。
    if is_html_hr_line(t) {
        return (BlockKind::ThematicBreak, 1);
    }
    if quote_marker_pos(&text).is_some() {
        let n = quote_lines(buf, line, total);
        // GFM Admonition：引用块首行 `> [!TYPE]` 变体
        let first_content = text.trim_start_matches('>').trim_start();
        if let Some(inner) = first_content.strip_prefix("[!") {
            if let Some(close) = inner.find(']') {
                if let Some(ty) = AdmonitionType::parse(&inner[..close]) {
                    return (BlockKind::Admonition(ty), n);
                }
            }
        }
        return (BlockKind::BlockQuote, n);
    }
    // 列表项由 scan_next 的区域扫描接管，此处不再处理
    if let Some(n) = table_rows(buf, line, total) {
        return (BlockKind::Table, n);
    }
    // 脚注定义先于链接引用定义：`[^1]: …` 的 label 以 `^` 开头，若先走链接判定
    // 会被注册成一条名为 `^1` 的链接引用（GFM 中它是脚注，语义完全不同）。
    if let Some(n) = footnote_def(buf, line, total) {
        return (BlockKind::FootnoteDef, n);
    }
    // 链接引用定义：块起始识别（不打断进行中段落，段落循环不检查此项）
    if let Some(n) = link_ref_def(buf, line, total) {
        return (BlockKind::LinkRefDef, n);
    }
    // 原始 HTML 块（CommonMark §4.6，类型 1–7）：块起始识别；类型 6 可打断段落（见
    // interrupts_paragraph），类型 7 不可。块内不解析 inline，源码原样渲染。
    // 白名单优先：类型 6 的 `<details>` 开标签走 BlockKind::Details 分支，允许嵌套
    // 块级内容（标题/列表/段落等）；其余类型 6/7 仍进 HtmlBlock 代码卡。
    if let Some(start) = html_block_start(&text) {
        if let HtmlStart::BlankLine { type6: true } = start {
            if let Some(details) = try_details_block(buf, line, total, &text) {
                return details;
            }
        }
        // 单独成行的 `<img ...>` 按段落处理：交给行内 HTML img 占位/缩略图路径，
        // 而不是退化成 HtmlBlock 源码卡（类型 7 的 `<img>` 行本身没有块级语义）。
        if !is_single_img_line(&text) {
            return (
                BlockKind::HtmlBlock,
                html_block_lines(buf, line, total, start),
            );
        }
    }
    // 段落：直到空行 / 可打断段落的块起始（打断规则集中于 `interrupts_paragraph`）。
    // Setext 下划线（0c P0-2）优先于全部打断判定：`Foo\n---` 整体成 2 级标题。
    let mut n = 1;
    while line + n < total {
        let l = line_text(buf, line + n);
        if l.trim().is_empty() {
            break;
        }
        if let Some(level) = setext_underline(&l) {
            return (BlockKind::SetextHeading(level), n + 1);
        }
        // GFM 表格（cmark-gfm/pulldown 同规则）：分隔行可把进行中段落的最后一行
        // 提升为表头——上一行须含未转义竖线且列数与分隔行一致；分隔行之前的段落
        // 行保留为独立段落，表头行由外层重新扫描为 `Table`。表格不「打断」段落，
        // 而是从段落尾部接管，故此处先于 `interrupts_paragraph` 判定。
        if let Some(aligns) = parse_delim_row(&l) {
            let prev = line_text(buf, line + n - 1);
            if has_unescaped_pipe(&prev) && split_row(&prev).len() == aligns.len() {
                if n == 1 {
                    // 表头即块首行：块起始的 `table_rows` 已负责，这里兜底。
                    return (BlockKind::Table, table_rows(buf, line, total).unwrap_or(2));
                }
                return (BlockKind::Paragraph, n - 1);
            }
        }
        if interrupts_paragraph(&l) {
            break;
        }
        n += 1;
    }
    (BlockKind::Paragraph, n)
}

/// 段落打断判定（CommonMark §5.2/§5.3 的「可打断段落」集合）：围栏 / ATX / 数学标记 /
/// 分隔线（缩进 ≤3，4+ 属缩进代码领地——Example 87）/ 引用标记（≤3）/ 列表标记
/// （空内容标记与起始号非 1 的有序标记不打断——Example 285/304）。
pub(super) fn interrupts_paragraph(l: &str) -> bool {
    // 缩进 ≥4 列（tab 展开后）是缩进代码块，而缩进代码块不能打断段落
    // （Example 70：`foo\n    # bar` 是同一段落）。
    if indent_info(l).0 >= 4 {
        return false;
    }
    let lt = l.trim_start();
    is_fence(l)
        || atx_level(lt).is_some()
        || math_marker(l.trim()).is_some()
        || (indent_le3(l) && is_thematic_break(lt))
        || quote_marker_pos(l).is_some()
        || list_mark(l).is_some_and(|m| marker_interrupts_paragraph(&m))
        // HTML 块类型 1–6 可打断段落；类型 7（完整标签行）不可。
        || html_block_interrupts_paragraph(l)
}

/// 列表标记打断段落的附加规则：缩进 ≤3 列、内容非空、有序起始号为 1。
pub(super) fn marker_interrupts_paragraph(m: &ListMark) -> bool {
    m.indent_cols <= 3 && !m.blank_content && (!m.ordered || m.start == 1)
}

/// Setext 下划线（0c P0-2）：`=+` → 1 级、`-+` → 2 级；前导 ≤3 空格（\t 不合法，
/// 制表位列宽语义属 Tabs 增量），字符间不允许空白（区别于分隔线：`--- -` 归后者），
/// 尾随空白随意。仅在段落续行位置调用；块起始的 `---`/`===` 永不进入本函数。
fn setext_underline(line: &str) -> Option<u8> {
    let t = line.trim_end_matches(['\r', '\n']);
    let b = t.as_bytes();
    let mut i = 0;
    while b.get(i) == Some(&b' ') {
        i += 1;
    }
    if i > 3 {
        return None;
    }
    let marker = *b.get(i)?;
    let level = match marker {
        b'=' => 1u8,
        b'-' => 2u8,
        _ => return None,
    };
    let mut j = i;
    while b.get(j) == Some(&marker) {
        j += 1;
    }
    if t[j..].bytes().all(|c| matches!(c, b' ' | b'\t')) {
        Some(level)
    } else {
        None
    }
}

/// 前导缩进 ≤3 空格（遇 \t 直接判负：v0 不展开制表位，保守处理）。
pub(super) fn indent_le3(line: &str) -> bool {
    let spaces = line.bytes().take_while(|&c| c == b' ').count();
    spaces <= 3 && line.as_bytes().get(spaces) != Some(&b'\t')
}

pub(crate) fn line_text(buf: &Buffer, line: usize) -> String {
    let start = buf.offset_of_line(line);
    let end = if line + 1 < buf.line_count() {
        buf.offset_of_line(line + 1)
    } else {
        buf.len()
    };
    buf.slice(start, end)
}

/// ATX 标题内容区间（块相对字节）：剥除前导缩进/`#` 标记与可选闭合 `#` 序列。
/// 闭合序列须由空白引出（CommonMark：`# Title ###` → `Title`，`# Title#` → `Title#`）；
/// 内容为空时返回 `(cs, cs)`。
pub(crate) fn heading_content_span(line: &str) -> Option<(usize, usize)> {
    let t = line.trim_start();
    let indent = line.len() - t.len();
    let hashes = t.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let mut cs = indent + hashes;
    if matches!(line.as_bytes().get(cs), Some(b' ') | Some(b'\t')) {
        cs += 1;
    }
    let mut ce = line.trim_end().len();
    let hashed_end = line[..ce].trim_end_matches('#').len();
    if hashed_end < ce
        && (hashed_end == cs
            || (hashed_end > 0
                && matches!(
                    line.as_bytes().get(hashed_end - 1),
                    Some(b' ') | Some(b'\t')
                )))
    {
        ce = line[..hashed_end].trim_end().len();
    }
    Some((cs, ce.max(cs)))
}

pub(super) fn atx_level(t: &str) -> Option<u8> {
    let hashes = t.bytes().take_while(|&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    match t.as_bytes().get(hashes) {
        None | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') => Some(hashes as u8),
        _ => None,
    }
}

// ===== 制表位 / 缩进（0c P1） =====
//
// CommonMark 以 4 列为一个制表位：`\t` 推进到下一个 4 的倍数。块级缩进判定必须
// 按列而非字节（`\tfoo` 与 `    foo` 等价），内容切片再由列映射回字节。

/// 前导空白列宽（tab 展开到 4 列制表位）+ 首个非空白字节偏移。
pub(crate) fn indent_info(line: &str) -> (usize, usize) {
    let mut col = 0usize;
    for (idx, ch) in line.char_indices() {
        match ch {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => return (col, idx),
        }
    }
    (col, line.len())
}

/// 列位置 → 字节偏移（跨越制表位的列取该 tab 之后的字节）。
pub(super) fn col_to_byte(line: &str, target: usize) -> usize {
    let mut col = 0usize;
    for (idx, ch) in line.char_indices() {
        if col >= target {
            return idx;
        }
        match ch {
            ' ' => col += 1,
            '\t' => col += 4 - col % 4,
            _ => return idx,
        }
    }
    line.len()
}

/// 缩进代码块消耗行数：空行暂存（可含尾随空白），非空行须缩进 ≥4 列才续块；
/// 末尾空行不计入块区间（块在最后一个非空行结束）。
pub(super) fn indented_code_lines(buf: &Buffer, line: usize, total: usize) -> usize {
    let mut n = 1usize;
    let mut last_nonblank = 1usize;
    while line + n < total {
        let l = line_text(buf, line + n);
        if l.trim().is_empty() {
            n += 1;
            continue;
        }
        if indent_info(&l).0 >= 4 {
            n += 1;
            last_nonblank = n;
            continue;
        }
        break;
    }
    last_nonblank
}

/// 开围栏判定：缩进 ≤3 列，≥3 个连续 ``` 或 ~~~；反引号围栏的 info string
/// 不得含反引号（Example 138/145：```` ``` ```` 是段落而非围栏）。
/// 返回 (围栏字符, 长度, info 首词)。
pub(crate) fn fence_open(line: &str) -> Option<(u8, usize, Option<String>)> {
    let (indent, start) = indent_info(line);
    if indent > 3 {
        return None;
    }
    let b = line.as_bytes();
    let ch = *b.get(start)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let mut n = 0usize;
    while b.get(start + n) == Some(&ch) {
        n += 1;
    }
    if n < 3 {
        return None;
    }
    let info = line[start + n..].trim_end_matches(['\r', '\n']);
    if ch == b'`' && info.contains('`') {
        return None;
    }
    let lang = info.split_whitespace().next().map(str::to_string);
    Some((ch, n, lang))
}

/// 闭围栏判定：同字符、长度 ≥ 开围栏长度，标记后只允许空白；缩进 ≤3 列
/// （Example 137：4 空格缩进的 ``` 只是内容）。
pub(crate) fn fence_close(line: &str, ch: u8, len: usize) -> bool {
    let (indent, start) = indent_info(line);
    if indent > 3 {
        return false;
    }
    let b = line.as_bytes();
    let mut n = 0usize;
    while b.get(start + n) == Some(&ch) {
        n += 1;
    }
    n >= len
        && line[start + n..]
            .trim_end_matches(['\r', '\n'])
            .bytes()
            .all(|c| c == b' ' || c == b'\t')
}

/// 是否为围栏开标记行（含 `~~~`）。
pub(super) fn is_fence(line: &str) -> bool {
    fence_open(line).is_some()
}

/// 分隔线：同字符 `-` / `*` / `_` ≥ 3，其间只允许空白。
pub(crate) fn is_thematic_break(t: &str) -> bool {
    let s = t.trim_end();
    let mut chars = s.chars();
    let Some(marker) = chars.next() else {
        return false;
    };
    if !matches!(marker, '-' | '*' | '_') {
        return false;
    }
    let mut count = 1;
    for c in chars {
        if c == marker {
            count += 1;
        } else if c != ' ' && c != '\t' {
            return false;
        }
    }
    count >= 3
}

/// 独立一行的 HTML 水平分隔线：`<hr>` / `<hr/>` / `<hr />`（大小写不敏感）。
/// 仅整行只有一个 `<hr>` 标签时成立（其后只允许空白）；带其他内容的行仍走 HTML 块。
/// 白名单不放宽：本判定只把该行映射为 ThematicBreak，`hr` 不进行内 HTML 白名单。
fn is_html_hr_line(t: &str) -> bool {
    let t = t.trim_end_matches(['\r', '\n']).trim();
    let lower = t.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("<hr") else {
        return false;
    };
    let Some(rest) = rest.trim().strip_suffix('>') else {
        return false;
    };
    let rest = rest.trim();
    rest.strip_suffix('/').unwrap_or(rest).trim().is_empty()
}
