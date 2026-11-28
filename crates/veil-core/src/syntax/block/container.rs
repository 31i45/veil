use crate::buffer::Buffer;
use crate::syntax::model::{BlockContainer, BlockKind};

use super::frontmatter::math_marker;
use super::html::{details_open_tag, summary_on_line};
use super::list::list_mark;
use super::scan::{
    atx_level, fence_close, fence_open, indent_info, indent_le3, interrupts_paragraph, is_fence,
    is_thematic_break, line_text, marker_interrupts_paragraph, scan_blocks_raw,
};
use super::table::{
    has_unescaped_pipe, parse_delim_row, row_interrupts_table, split_row, table_len_contents,
};
use super::ScannedBlock;

/// 引用行首 `>` 的位置；非引用行返回 None。块起始/懒续行的 `>` 均要求缩进 ≤3
/// （Example 231：4 空格缩进属缩进代码领地；\t 按 v0 保守判负）。
pub(crate) fn quote_marker_pos(line: &str) -> Option<usize> {
    let spaces = line.bytes().take_while(|&c| c == b' ').count();
    if spaces > 3 || line.as_bytes().get(spaces) == Some(&b'\t') {
        return None;
    }
    (line.as_bytes().get(spaces) == Some(&b'>')).then_some(spaces)
}

/// 引用块行数（0c P0-3）：连续 `>` 行 + 段落懒续行，空行终止。
/// 懒续行仅当引用内部当前块为段落（剥除全部容器标记后判定），且本行不可打断段落
/// （`---` 归分隔线可打断——Ex 94/101；`===` 可懒续为 setext——Ex 93）。
pub(super) fn quote_lines(buf: &Buffer, line: usize, total: usize) -> usize {
    let mut n = 1;
    let mut para = quote_inner_para(&line_text(buf, line));
    while line + n < total {
        let l = line_text(buf, line + n);
        if l.trim().is_empty() {
            break;
        }
        if quote_marker_pos(&l).is_some() {
            para = quote_inner_para(&l);
            n += 1;
            continue;
        }
        if para && !interrupts_paragraph(&l) {
            n += 1; // 懒续行：仍为段落文本
            continue;
        }
        break;
    }
    n
}

/// 引用行内部（剥除全部容器标记后）是否为段落。
fn quote_inner_para(line: &str) -> bool {
    let inner = strip_containers(line);
    let t = inner.trim_start();
    if t.trim().is_empty() {
        return false;
    }
    // 内部缩进 ≥4 列为缩进代码块（Example 236），非段落，懒续行不适用。
    if indent_info(inner).0 >= 4 {
        return false;
    }
    !(is_fence(t)
        || atx_level(t).is_some()
        || math_marker(inner.trim()).is_some()
        || (indent_le3(inner) && is_thematic_break(t))
        || list_mark(inner).is_some_and(|m| marker_interrupts_paragraph(&m)))
}

/// 反复剥除行首容器标记（`>` 与列表标记），返回内部内容（Ex 292：引用套列表套引用）。
pub(super) fn strip_containers(mut s: &str) -> &str {
    loop {
        if let Some(p) = quote_marker_pos(s) {
            let mut e = p + 1;
            if matches!(s.as_bytes().get(e), Some(b' ') | Some(b'\t')) {
                e += 1;
            }
            s = &s[e..];
            continue;
        }
        if let Some(m) = list_mark(s) {
            s = &s[m.content_start..];
            continue;
        }
        return s;
    }
}

// ===== 容器内 GFM 表格（B2）+ details 真子块（B3） =====
//
// 引用/列表项/块级 details 原本整块吞掉内部行，表格无法成为独立块。这里在
// 扫描单元产出后做一次容器展开：把容器内的表格行切成 `BlockKind::Table` 兄弟块，
// 并携带 `BlockContainer`（渲染缩进/引用条、导出容器包裹）与容器块本身相邻。
// B3 起块级 details 进一步拆为「summary 头块 + 内部子块序列」：头块区间只含
// 开标签与 summary 行，内部行按常规块规则重新扫描，逐块写入 `details_depth`
// 归属；闭标签行不进入任何块（与空行一样不占排版高度）。

/// 容器展开入口：逐个扫描单元产物按块型分流。
pub(super) fn expand_container_tables(
    buf: &Buffer,
    blocks: Vec<(BlockKind, usize, usize)>,
) -> Vec<ScannedBlock> {
    expand_scan_level(buf, blocks, 0)
}

/// 按 details 嵌套层级展开：`depth` = 本层块所处的 details 层级
/// （0 = 块外；1 = 顶层 details 的直接子块）。
fn expand_scan_level(
    buf: &Buffer,
    blocks: Vec<(BlockKind, usize, usize)>,
    depth: u8,
) -> Vec<ScannedBlock> {
    let mut out = Vec::with_capacity(blocks.len());
    for (kind, s, e) in blocks {
        match kind {
            BlockKind::Details {
                summary,
                open_default,
            } => {
                let (header_end, close_line) = details_spans(buf, s, e);
                out.push(ScannedBlock {
                    kind: BlockKind::Details {
                        summary,
                        open_default,
                    },
                    start: s,
                    end: header_end,
                    container: depth_container(depth),
                    table_lines: None,
                });
                if header_end < close_line {
                    let inner = scan_blocks_raw(buf, header_end, close_line);
                    let mut children = expand_scan_level(buf, inner, depth.saturating_add(1));
                    // 兼容 B2 行为：details 内末尾为表格时，闭标签行并入该表格块，
                    // 由 `table_lines` 限定真实表格行（渲染/导出不显示闭标签）；
                    // 其余子块不吞闭标签行（该行不进入任何块）。
                    if let Some(last) = children.last_mut() {
                        if last.kind == BlockKind::Table && last.end == close_line && close_line < e
                        {
                            last.table_lines = Some(close_line - last.start);
                            last.end = e;
                        }
                    }
                    out.extend(children);
                }
            }
            BlockKind::BlockQuote => {
                let mark = out.len();
                // 表格仍留在提示框容器内（B2 既有口径）；details 与普通引用同规则提升。
                let split_tables = !quote_callout_marker_line(&line_text(buf, s));
                split_quote_container(
                    buf,
                    s,
                    e,
                    BlockKind::BlockQuote,
                    split_tables,
                    Some(depth),
                    &mut out,
                );
                tag_details_depth(&mut out[mark..], depth);
            }
            BlockKind::Admonition(_) => {
                let mark = out.len();
                split_quote_container(buf, s, e, kind, false, Some(depth), &mut out);
                tag_details_depth(&mut out[mark..], depth);
            }
            BlockKind::ListItem { .. } => {
                let mark = out.len();
                split_list_container(buf, s, e, kind, Some(depth), &mut out);
                tag_details_depth(&mut out[mark..], depth);
            }
            other => out.push(ScannedBlock {
                kind: other,
                start: s,
                end: e,
                container: depth_container(depth),
                table_lines: None,
            }),
        }
    }
    out
}

/// 容器默认值：仅携带 details 归属层级。
fn depth_container(depth: u8) -> BlockContainer {
    BlockContainer {
        details: depth > 0,
        details_depth: depth,
        ..Default::default()
    }
}

/// 给本层产出的块写入 details 归属（保留引用/列表容器字段）。
/// 已经带有更深层级（容器内 details 的子块）的块不被外层覆盖。
fn tag_details_depth(blocks: &mut [ScannedBlock], depth: u8) {
    for b in blocks {
        if b.container.details_depth > depth {
            continue;
        }
        b.container.details_depth = depth;
        b.container.details = depth > 0;
    }
}

/// details 头块结束行与闭标签行（B3）：返回 `(header_end, close_line)`。
/// - `header_end`：开标签行 + 紧随其后的 summary 行（中间允许空行）。
/// - `close_line`：首个含 `</details` 的行；未闭合时为块尾（= 扫描终点）。
fn details_spans(buf: &Buffer, start: usize, end: usize) -> (usize, usize) {
    let close = details_close_line(buf, start, end);
    let mut header_end = (start + 1).min(close);
    for i in start + 1..close {
        let line = line_text(buf, i);
        if line.trim().is_empty() {
            continue;
        }
        if summary_on_line(&line).is_some() {
            header_end = i + 1;
        }
        break;
    }
    (header_end, close)
}

/// 与开标签配对的闭标签行（按嵌套深度计数）；未闭合时为 `end`。
fn details_close_line(buf: &Buffer, start: usize, end: usize) -> usize {
    let mut depth = 1usize;
    for i in start + 1..end {
        let lt = line_text(buf, i).to_ascii_lowercase();
        depth += lt.matches("<details").count();
        let closes = lt.matches("</details").count();
        if closes > 0 {
            depth = depth.saturating_sub(closes);
            if depth == 0 {
                return i;
            }
        }
    }
    end
}

fn plain_block(kind: BlockKind, start: usize, end: usize) -> ScannedBlock {
    ScannedBlock {
        kind,
        start,
        end,
        container: BlockContainer::default(),
        table_lines: None,
    }
}

fn table_block(start: usize, end: usize, container: BlockContainer) -> ScannedBlock {
    ScannedBlock {
        kind: BlockKind::Table,
        start,
        end,
        container,
        table_lines: None,
    }
}

/// 单行剥离全部 `>` 前缀：返回 (层数, 内容字节偏移, 剩余内容)。
fn strip_quote_prefix(line: &str) -> Option<(u8, usize, &str)> {
    let mut rest = line;
    let mut off = 0usize;
    let mut depth = 0u8;
    while let Some(p) = quote_marker_pos(rest) {
        let mut e = p + 1;
        if matches!(rest.as_bytes().get(e), Some(b' ') | Some(b'\t')) {
            e += 1;
        }
        rest = &rest[e..];
        off += e;
        depth = depth.saturating_add(1);
    }
    (depth > 0).then_some((depth, off, rest))
}

/// 引用内表格识别：只在连续同层 `>` 行上判定，非 `>` 行（懒续行）不得计入表体。
fn quote_table_len_at(rows: &[Option<(u8, String)>], i: usize) -> Option<(usize, u8)> {
    let (depth, head) = rows.get(i)?.as_ref()?;
    let (d2, delim) = rows.get(i + 1)?.as_ref()?;
    if depth != d2 || !has_unescaped_pipe(head) {
        return None;
    }
    let ncols = parse_delim_row(delim)?.len();
    if split_row(head).len() != ncols {
        return None;
    }
    let mut n = 2usize;
    while i + n < rows.len() {
        let Some((dn, line)) = rows[i + n].as_ref() else {
            break;
        };
        if dn != depth || line.trim().is_empty() || row_interrupts_table(line) {
            break;
        }
        n += 1;
    }
    Some((n, *depth))
}

/// 剥除最多 `max_cols` 列的前导缩进（tab 按 4 列制表位展开；跨越列宽的 tab 整块保留）。
/// 容器展开与 `fenced_code_source` 共用同一口径：列表续行只剥容器自身的缩进，
/// 更深缩进（图源码的相对缩进）留给正文。
pub(super) fn strip_indent_columns(s: &str, max_cols: usize) -> &str {
    let mut col = 0usize;
    let mut idx = 0usize;
    for (i, ch) in s.char_indices() {
        if col >= max_cols {
            break;
        }
        match ch {
            ' ' => {
                col += 1;
                idx = i + 1;
            }
            '\t' => {
                let adv = 4 - col % 4;
                if col + adv > max_cols {
                    break;
                }
                col += adv;
                idx = i + 1;
            }
            _ => break,
        }
    }
    &s[idx..]
}

/// 按块的容器归属剥离单行前缀：先逐层剥 `>`（各自后随一个可选空白），
/// 首行再剥列表标记；列表续行只剥至多 `list_indent` 列缩进。
/// 顶层块（无容器）原样返回，保证既有围栏代码块行为不变。
pub(crate) fn strip_container_line(line: &str, container: BlockContainer, is_first: bool) -> &str {
    let mut rest = line;
    for _ in 0..container.quote_depth {
        let Some(p) = quote_marker_pos(rest) else {
            break;
        };
        let mut e = p + 1;
        if matches!(rest.as_bytes().get(e), Some(b' ') | Some(b'\t')) {
            e += 1;
        }
        rest = &rest[e..];
    }
    if container.list_indent > 0 {
        if is_first {
            if let Some(m) = list_mark(rest) {
                rest = &rest[m.content_start..];
            }
        }
        rest = strip_indent_columns(rest, usize::from(container.list_indent));
    }
    rest
}

/// 引用行内容（已剥全部 `>`）以 Mermaid 围栏开启时返回 (层数, 围栏字符, 长度)。
fn quote_mermaid_start(rows: &[Option<(u8, String)>], i: usize) -> Option<(u8, u8, usize)> {
    let (depth, content) = rows.get(i)?.as_ref()?;
    let (ch, len, lang) = fence_open(content)?;
    lang.as_deref()
        .is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
        .then_some((*depth, ch, len))
}

/// 引用内围栏消耗行数：只在同层 `>` 行上闭合；未闭合时吞到容器末尾。
fn quote_fence_span(
    rows: &[Option<(u8, String)>],
    i: usize,
    depth: u8,
    ch: u8,
    len: usize,
) -> usize {
    let mut n = 1usize;
    while i + n < rows.len() {
        if let Some((d, content)) = rows[i + n].as_ref() {
            if *d == depth && fence_close(content, ch, len) {
                return n + 1;
            }
        }
        n += 1;
    }
    n
}

/// 引用段落内最后一个列表标记的内容列（嵌套「引用套列表」时作为 Mermaid 的
/// `list_indent`）；无列表标记时为 0。
fn quote_inner_list_indent(rows: &[Option<(u8, String)>], from: usize, to: usize) -> u8 {
    let mut indent = 0u8;
    for (_, content) in rows[from..to.min(rows.len())].iter().flatten() {
        if let Some(m) = list_mark(content) {
            if m.indent_cols <= 3 {
                indent = m.content_col.min(255) as u8;
            }
        }
    }
    indent
}

/// 引用段切分：首段沿用容器块型（引用块 / Admonition），Mermaid 之后的续段
/// 回落为普通引用块（Admonition 标题只出现一次）。
fn push_quote_segment(
    kind: &BlockKind,
    base: usize,
    seg_start: usize,
    seg_end: usize,
    out: &mut Vec<ScannedBlock>,
) {
    if seg_start >= seg_end {
        return;
    }
    let k = if seg_start == 0 && matches!(kind, BlockKind::Admonition(_) | BlockKind::Callout(_)) {
        kind.clone()
    } else {
        BlockKind::BlockQuote
    };
    out.push(plain_block(k, base + seg_start, base + seg_end));
}

/// 引用块首行是否为 `[!TYPE]` 形式（Admonition / Callout 变体）。
/// 此类块只提升 Mermaid，不切表格：表格须留在提示框容器内。
pub(super) fn quote_callout_marker_line(line: &str) -> bool {
    let Some((_, _, content)) = strip_quote_prefix(line) else {
        return false;
    };
    let content = content.trim_start();
    let Some(inner) = content.strip_prefix("[!") else {
        return false;
    };
    inner.find(']').is_some()
}

/// 容器内容行上识别到的 `<details>` 块（相对起始行）。
struct RowDetails {
    /// 块占行数（含开标签行与闭标签行）。
    span: usize,
    /// 闭标签行是否配对成功。
    closed: bool,
    /// 开标签是否含无值 `open` 属性。
    open_default: bool,
    /// summary 可见文本（无则空串）。
    summary: String,
}

/// 在已剥容器前缀的内容行上识别 `<details>` 块；`i` 为相对行下标。
/// 起始行允许仍带本行列表标记（`- <details>`，嵌套列表项）。
fn details_span_rows(rows: &[String], i: usize) -> Option<RowDetails> {
    let first = rows.get(i)?;
    let open_default = details_open_tag(first).or_else(|| {
        let m = list_mark(first)?;
        (m.indent_cols <= 3)
            .then(|| details_open_tag(&first[m.content_start.min(first.len())..]))?
    })?;
    let mut depth = 1usize;
    let mut n = 1usize;
    let mut summary = String::new();
    let mut summary_seen = false;
    let mut closed = false;
    while i + n < rows.len() {
        let line = &rows[i + n];
        let lower = line.to_ascii_lowercase();
        depth += lower.matches("<details").count();
        let closes = lower.matches("</details").count();
        if closes > 0 {
            depth = depth.saturating_sub(closes);
            if depth == 0 {
                n += 1;
                closed = true;
                break;
            }
        }
        if !summary_seen {
            if let Some(s) = summary_on_line(line) {
                if !s.is_empty() {
                    summary = s;
                }
                summary_seen = true;
            }
        }
        n += 1;
    }
    Some(RowDetails {
        span: n,
        closed,
        open_default,
        summary,
    })
}

/// 容器内容行 → 临时 Buffer（行号与容器区间一一对应），供内部子块按常规规则扫描。
fn rows_buffer(rows: &[String]) -> Buffer {
    let mut text = String::new();
    for (k, line) in rows.iter().enumerate() {
        text.push_str(line);
        if !line.ends_with('\n') && k + 1 < rows.len() {
            text.push('\n');
        }
    }
    Buffer::new(&text)
}

/// 引用段内最后一个列表标记的内容列（含 `to` 行本身）；无列表标记时为 0。
fn content_list_indent(content: &[String], from: usize, to: usize) -> u8 {
    let mut indent = 0u8;
    for line in &content[from..to.min(content.len())] {
        if let Some(m) = list_mark(line) {
            if m.indent_cols <= 3 {
                indent = m.content_col.min(255) as u8;
            }
        }
    }
    indent
}

/// 容器（引用 / 列表项）内 details 展开（Task 2）：在已剥容器前缀的内容行上把
/// `<details>…</details>` 识别为 Details 块，并沿用 B3 规则拆出「summary 头块 +
/// 内部子块序列」。子块在临时 Buffer 上按常规规则扫描后，行号加 `base` 平移回
/// 真实文档，并继承 `outer` 的引用 / 列表归属；`depth` 为 details 外层所处层级。
/// 返回 details 占用的行数（未命中返回 None）。
fn push_container_details(
    content: &[String],
    base: usize,
    i: usize,
    outer: BlockContainer,
    depth: u8,
    out: &mut Vec<ScannedBlock>,
) -> Option<usize> {
    let d = details_span_rows(content, i)?;
    let close_rel = if d.closed { i + d.span - 1 } else { i + d.span };
    let mut header_end = (i + 1).min(close_rel);
    for (k, line) in content.iter().enumerate().take(close_rel).skip(i + 1) {
        if line.trim().is_empty() {
            continue;
        }
        if summary_on_line(line).is_some() {
            header_end = k + 1;
        }
        break;
    }
    out.push(ScannedBlock {
        kind: BlockKind::Details {
            summary: d.summary,
            open_default: d.open_default,
        },
        start: base + i,
        end: base + header_end,
        container: outer,
        table_lines: None,
    });
    if header_end < close_rel {
        let vbuf = rows_buffer(content);
        let inner = scan_blocks_raw(&vbuf, header_end, close_rel);
        let mut children = expand_scan_level(&vbuf, inner, depth.saturating_add(1));
        for child in &mut children {
            child.start += base;
            child.end += base;
            child.container.quote_depth = child
                .container
                .quote_depth
                .saturating_add(outer.quote_depth);
            child.container.list_indent = child
                .container
                .list_indent
                .saturating_add(outer.list_indent);
        }
        out.extend(children);
    }
    Some(d.span)
}

/// 引用块 / Admonition 展开：内层 ```` ```mermaid ```` 围栏切成独立块；
/// `split_tables` 为真时（仅普通 BlockQuote）内层表格也切成独立块。
/// `details_depth` 为 Some 时（建块入口）内层 `<details>` 提升为 Details 块。
/// Mermaid 携带 `quote_depth`（及嵌套列表的 `list_indent`）。
pub(super) fn split_quote_container(
    buf: &Buffer,
    start: usize,
    end: usize,
    kind: BlockKind,
    split_tables: bool,
    details_depth: Option<u8>,
    out: &mut Vec<ScannedBlock>,
) {
    let rows: Vec<Option<(u8, String)>> = (start..end)
        .map(|i| {
            let line = line_text(buf, i);
            strip_quote_prefix(&line).map(|(d, _, content)| (d, content.to_string()))
        })
        .collect();
    // 逐行剥 `>` 后的正文（懒续行原样保留），供 details 头块与内部子块扫描。
    let content: Vec<String> = rows
        .iter()
        .enumerate()
        .map(|(k, row)| match row {
            Some((_, c)) => c.clone(),
            None => line_text(buf, start + k),
        })
        .collect();
    let mut seg_start = 0usize;
    let mut i = 0usize;
    while i < rows.len() {
        let mut advanced = false;
        if let Some(outer_depth) = details_depth {
            if let Some((depth, _)) = rows[i].as_ref() {
                if details_span_rows(&content, i).is_some() {
                    push_quote_segment(&kind, start, seg_start, i, out);
                    let outer = BlockContainer {
                        quote_depth: *depth,
                        list_indent: content_list_indent(&content, seg_start, i + 1),
                        ..Default::default()
                    };
                    let n = push_container_details(&content, start, i, outer, outer_depth, out)
                        .unwrap_or(1);
                    i += n;
                    seg_start = i;
                    advanced = true;
                }
            }
        }
        if !advanced && split_tables {
            if let Some((n, depth)) = quote_table_len_at(&rows, i) {
                push_quote_segment(&kind, start, seg_start, i, out);
                out.push(table_block(
                    start + i,
                    start + i + n,
                    BlockContainer {
                        quote_depth: depth,
                        ..Default::default()
                    },
                ));
                i += n;
                seg_start = i;
                advanced = true;
            }
        }
        if !advanced {
            if let Some((depth, ch, len)) = quote_mermaid_start(&rows, i) {
                let n = quote_fence_span(&rows, i, depth, ch, len);
                let list_indent = quote_inner_list_indent(&rows, seg_start, i);
                push_quote_segment(&kind, start, seg_start, i, out);
                out.push(ScannedBlock {
                    kind: BlockKind::Mermaid,
                    start: start + i,
                    end: start + i + n,
                    container: BlockContainer {
                        quote_depth: depth,
                        list_indent,
                        ..Default::default()
                    },
                    table_lines: None,
                });
                i += n;
                seg_start = i;
                advanced = true;
            }
        }
        if !advanced {
            i += 1;
        }
    }
    if seg_start < rows.len() {
        push_quote_segment(&kind, start, seg_start, rows.len(), out);
    }
}

/// 已剥列表容器缩进的行以 Mermaid 围栏开启时返回 (围栏字符, 长度)。
fn list_mermaid_start(line: &str) -> Option<(u8, usize)> {
    let (ch, len, lang) = fence_open(line)?;
    lang.as_deref()
        .is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
        .then_some((ch, len))
}

/// 列表项内围栏消耗行数：闭合须同字符且长度 ≥ 开围栏；未闭合时吞到项末尾。
fn list_fence_span(rows: &[String], i: usize, ch: u8, len: usize) -> usize {
    let mut n = 1usize;
    while i + n < rows.len() {
        if fence_close(&rows[i + n], ch, len) {
            return n + 1;
        }
        n += 1;
    }
    n
}

/// 列表项展开：内层表格与 ```` ```mermaid ```` 围栏切成独立块；
/// `details_depth` 为 Some 时（建块入口）内层 `<details>` 也提升为 Details 块。
/// Mermaid 携带列表内容列 `list_indent`；普通围栏代码仍留在列表项内。
pub(super) fn split_list_container(
    buf: &Buffer,
    start: usize,
    end: usize,
    kind: BlockKind,
    details_depth: Option<u8>,
    out: &mut Vec<ScannedBlock>,
) {
    let first = line_text(buf, start);
    let mark = list_mark(&first);
    let list_indent = mark
        .as_ref()
        .map_or_else(|| indent_info(&first).0, |m| m.content_col)
        .min(255) as u8;
    let raw: Vec<String> = (start..end).map(|i| line_text(buf, i)).collect();
    // 表格沿用既有口径：逐行 trim 后识别（首行先剥列表标记）。
    let trimmed: Vec<String> = raw
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            if idx == 0 {
                match &mark {
                    Some(m) => line[m.content_start.min(line.len())..]
                        .trim_start()
                        .to_string(),
                    None => line.trim_start().to_string(),
                }
            } else {
                line.trim_start().to_string()
            }
        })
        .collect();
    // 围栏识别需保留项内相对缩进：首行剥列表标记，续行剥至多 list_indent 列。
    let rel: Vec<String> = raw
        .iter()
        .enumerate()
        .map(|(idx, line)| {
            if idx == 0 {
                match &mark {
                    Some(m) => line[m.content_start.min(line.len())..].to_string(),
                    None => line.trim_start().to_string(),
                }
            } else {
                strip_indent_columns(line, usize::from(list_indent)).to_string()
            }
        })
        .collect();
    let mut seg_start = 0usize;
    let mut i = 0usize;
    // details 视图：`rel` 已剥容器缩进，本行嵌套列表标记在识别时再剥；
    // 内容列 = 容器缩进 + 本行相对内容列（用于 Details 头的 `list_indent`）。
    let cols: Vec<u8> = rel
        .iter()
        .map(|line| {
            let rel_col = match list_mark(line) {
                Some(m) if m.indent_cols <= 3 => m.content_col,
                _ => indent_info(line).0,
            };
            (usize::from(list_indent) + rel_col).min(255) as u8
        })
        .collect();
    while i < rel.len() {
        let mut advanced = false;
        if let Some(outer_depth) = details_depth {
            if details_span_rows(&rel, i).is_some() {
                if i > seg_start {
                    out.push(plain_block(kind.clone(), start + seg_start, start + i));
                }
                let outer = BlockContainer {
                    list_indent: cols[i],
                    ..Default::default()
                };
                let n =
                    push_container_details(&rel, start, i, outer, outer_depth, out).unwrap_or(1);
                i += n;
                seg_start = i;
                advanced = true;
            }
        }
        if !advanced {
            if let Some(n) = table_len_contents(&trimmed[i..]) {
                if i > seg_start {
                    out.push(plain_block(kind.clone(), start + seg_start, start + i));
                }
                out.push(table_block(
                    start + i,
                    start + i + n,
                    BlockContainer {
                        list_indent,
                        ..Default::default()
                    },
                ));
                i += n;
                seg_start = i;
                advanced = true;
            }
        }
        if !advanced {
            if let Some((ch, len)) = list_mermaid_start(&rel[i]) {
                let n = list_fence_span(&rel, i, ch, len);
                if i > seg_start {
                    out.push(plain_block(kind.clone(), start + seg_start, start + i));
                }
                out.push(ScannedBlock {
                    kind: BlockKind::Mermaid,
                    start: start + i,
                    end: start + i + n,
                    container: BlockContainer {
                        list_indent,
                        ..Default::default()
                    },
                    table_lines: None,
                });
                i += n;
                seg_start = i;
                advanced = true;
            }
        }
        if !advanced {
            i += 1;
        }
    }
    if seg_start < rel.len() {
        out.push(plain_block(kind, start + seg_start, end));
    }
}
