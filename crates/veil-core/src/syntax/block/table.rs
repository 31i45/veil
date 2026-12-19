use crate::buffer::Buffer;
use crate::range::Range;
use crate::syntax::inline::parse_inlines;
use crate::syntax::model::{CellAlign, InlineKind, InlineNode, TableCell};

use super::container::quote_marker_pos;
use super::frontmatter::math_marker;
use super::html::html_block_interrupts_paragraph;
use super::img_alt_fallback_str;
use super::list::list_mark;
use super::refs::RefMap;
use super::scan::{atx_level, indent_info, indent_le3, is_fence, is_thematic_break, line_text};

// ===== GFM 表格（切片 9） =====
//
// v0 取舍（逐条钉在测试上）：
// - 只在块起始识别（不打断段落，与 GFM 一致）；表头/分隔行均须含未转义 `|`，
//   列数一致，分隔格为 `:?-+:?`（至少一个连字符）。
// - 表体行：非空且含未转义 `|`，遇空行/无竖线行/围栏/ATX/数学标记即止（GFM 的
//   「另一个块级结构打断表格」v0 仅覆盖本内核已识别的块种类）。
// - 行切分尊重 `\|` 转义；单元格 trim 后取内容区间；表体缺格补空、多格截断。
// - 单元格可见文本剥除 inline 标记（`**b**` → `b`），只读渲染用；样式暂不下发。

/// 扫描表格块消耗行数（表头 + 分隔 + 表体），非表格返回 None。
pub(super) fn table_rows(buf: &Buffer, line: usize, total: usize) -> Option<usize> {
    if line + 1 >= total {
        return None;
    }
    let head = line_text(buf, line);
    if !has_unescaped_pipe(&head) {
        return None;
    }
    let ncols = parse_delim_row(&line_text(buf, line + 1))?.len();
    if split_row(&head).len() != ncols {
        return None;
    }
    let mut n = 2;
    while line + n < total {
        let l = line_text(buf, line + n);
        let lt = l.trim_start();
        // GFM：表体行不要求含竖线（`bar` 也是单格行，缺格补空）；表格在首个空行或
        // 另一块级结构起始处结束——与段落打断集合一致，另补缩进代码（≥4 列）。
        let interrupted = indent_info(&l).0 >= 4
            || is_fence(lt)
            || atx_level(lt).is_some()
            || math_marker(l.trim()).is_some()
            || (indent_le3(&l) && is_thematic_break(lt))
            || quote_marker_pos(&l).is_some()
            || list_mark(&l).is_some_and(|m| m.indent_cols <= 3)
            || html_block_interrupts_paragraph(&l);
        if lt.trim().is_empty() || interrupted {
            break;
        }
        n += 1;
    }
    Some(n)
}

/// 行内容序列 → 表格消耗行数（表头 + 分隔 + 表体）。用于容器内剥离前缀后的行。
pub(super) fn table_len_contents(rows: &[String]) -> Option<usize> {
    if rows.len() < 2 {
        return None;
    }
    let head = rows[0].trim_end_matches(['\r', '\n']);
    if !has_unescaped_pipe(head) {
        return None;
    }
    let delim = rows[1].trim_end_matches(['\r', '\n']);
    let ncols = parse_delim_row(delim)?.len();
    if split_row(head).len() != ncols {
        return None;
    }
    let mut n = 2usize;
    while n < rows.len() {
        let line = rows[n].trim_end_matches(['\r', '\n']);
        if line.trim().is_empty() || row_interrupts_table(line) {
            break;
        }
        n += 1;
    }
    Some(n)
}

/// 表体行打断判定（与 `table_rows` 同口径；行内容已剥容器前缀）。
pub(super) fn row_interrupts_table(line: &str) -> bool {
    let lt = line.trim_start();
    indent_info(line).0 >= 4
        || is_fence(lt)
        || atx_level(lt).is_some()
        || math_marker(line.trim()).is_some()
        || (indent_le3(line) && is_thematic_break(lt))
        || quote_marker_pos(line).is_some()
        || list_mark(line).is_some_and(|m| m.indent_cols <= 3)
        || html_block_interrupts_paragraph(line)
}

/// 分隔行 → 列对齐；非法（无竖线、空格内容、列数为零）返回 None。
pub(crate) fn parse_delim_row(line: &str) -> Option<Vec<CellAlign>> {
    if !has_unescaped_pipe(line) {
        return None;
    }
    let segs = split_row(line);
    let mut out = Vec::with_capacity(segs.len());
    for (s, e) in segs {
        out.push(delim_align(&line[s..e])?);
    }
    (!out.is_empty()).then_some(out)
}

/// 单个分隔格：`:?-+:?`。无连字符（含单个 `:`）非法。
fn delim_align(raw: &str) -> Option<CellAlign> {
    let t = raw.trim();
    let (left, right) = (t.starts_with(':'), t.ends_with(':'));
    let body = t.trim_start_matches(':').trim_end_matches(':');
    if body.is_empty() || !body.bytes().all(|b| b == b'-') {
        return None;
    }
    Some(match (left, right) {
        (true, true) => CellAlign::Center,
        (true, false) => CellAlign::Left,
        (false, true) => CellAlign::Right,
        (false, false) => CellAlign::None,
    })
}

/// 按未转义且不在 code span 内的 `|` 切分表格行；剥除首尾空白与可选外层竖线。
/// 返回行内字节区间（含单元格两侧空白；trim 由调用方完成）。
/// 以 `veil_core::split_table_row` 对外暴露，供写路径（UI 表格编辑）共用同一口径。
pub fn split_row(line: &str) -> Vec<(usize, usize)> {
    let b = line.as_bytes();
    let (mut s, mut e) = (0, b.len());
    while s < e && b[s].is_ascii_whitespace() {
        s += 1;
    }
    while e > s && b[e - 1].is_ascii_whitespace() {
        e -= 1;
    }
    if s < e && b[s] == b'|' {
        s += 1;
    }
    if e > s && b[e - 1] == b'|' && b[e - 2] != b'\\' {
        e -= 1;
    }
    let mut cells = Vec::new();
    let mut start = s;
    let mut i = s;
    // code span 内的 `|` 是代码内容，不参与切列（GFM：`` `x|y` `` 是一格）。
    let mut code_run = 0usize;
    while i < e {
        if code_run == 0 {
            match b[i] {
                b'\\' => i += 2, // 转义字符不参与切分（`\|` 留在格内）
                b'`' => {
                    code_run = count_backtick_run(b, i, e);
                    i += code_run;
                }
                b'|' => {
                    cells.push((start, i));
                    start = i + 1;
                    i += 1;
                }
                _ => i += 1,
            }
        } else if b[i] == b'`' {
            let run = count_backtick_run(b, i, e);
            if run == code_run {
                code_run = 0;
            }
            i += run;
        } else {
            i += 1;
        }
    }
    cells.push((start, e));
    cells
}

/// `i` 处反引号 run 的长度（最多扫到 `end`）。
fn count_backtick_run(b: &[u8], i: usize, end: usize) -> usize {
    let mut n = 0usize;
    while i + n < end && b[i + n] == b'`' {
        n += 1;
    }
    n
}

/// 行内是否有未转义竖线（UTF-8 下 `|` 只会以单字节出现，区间恒为字符边界）。
pub(super) fn has_unescaped_pipe(line: &str) -> bool {
    let b = line.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => i += 2,
            b'|' => return true,
            _ => i += 1,
        }
    }
    false
}

/// 一行 → 恰好 `ncols` 个单元格（缺格补空、多格截断），`line_off` 为该行绝对起点。
pub(crate) fn parse_table_cells(
    line: &str,
    line_off: usize,
    ncols: usize,
    refs: &RefMap,
) -> Vec<TableCell> {
    let segs = split_row(line);
    let line_end = line.trim_end().len();
    let mut out = Vec::with_capacity(ncols);
    for i in 0..ncols {
        let (s, e) = segs.get(i).copied().unwrap_or((line_end, line_end));
        let raw = &line[s..e];
        let lead = raw.len() - raw.trim_start().len();
        let cs = s + lead;
        let ce = cs + raw.trim().len();
        let content = &line[cs..ce];
        let nodes = parse_inlines(content, line_off + cs, refs);
        let text = unescape_cell_pipes(&visible_text(content, &nodes, line_off + cs));
        out.push(TableCell {
            text,
            inlines: nodes,
            range: Range::new(line_off + cs, line_off + ce),
        });
    }
    out
}

/// inline 节点 → 可见文本：保留内容、剥除标记；Code/Math 内容原样。
pub(crate) fn visible_text(src: &str, nodes: &[InlineNode], base: usize) -> String {
    let mut out = String::with_capacity(src.len());
    push_visible(src, nodes, base, 0, src.len(), &mut out);
    out
}

fn push_visible(
    src: &str,
    nodes: &[InlineNode],
    base: usize,
    start: usize,
    end: usize,
    out: &mut String,
) {
    let mut p = start;
    for n in nodes {
        let ns = n.range.start.saturating_sub(base);
        let ne = n.range.end.saturating_sub(base);
        if ns < p || ne > end {
            continue; // 防御：节点须完整落在当前区间内
        }
        out.push_str(&src[p..ns]);
        let cs = n.content.start.saturating_sub(base);
        let ce = n.content.end.saturating_sub(base);
        match n.kind {
            InlineKind::Code | InlineKind::Math => out.push_str(&src[cs..ce]),
            // 脚注引用的可见文本暂取 id（视图层有编号表时按编号渲染）
            InlineKind::FootnoteRef => out.push_str(&src[cs..ce]),
            // 单元格可见文本取 emoji 字形（与预览/导出同一口径）。
            InlineKind::Emoji => {
                out.push_str(crate::emoji_glyph(&src[cs..ce]).unwrap_or(&src[cs..ce]));
            }
            InlineKind::Html { tag, .. } => {
                // `<q>` 的可见文本带双引号（与预览/PDF 的引号语义一致）。
                if tag == crate::syntax::model::HtmlTag::Q {
                    out.push('“');
                }
                push_visible(src, &n.children, base, cs, ce, out);
                if tag == crate::syntax::model::HtmlTag::Q {
                    out.push('”');
                }
            }
            // `<br>` 的可见文本是硬换行（表格单元格据此换行）；
            // `<img>` 在图片不可用（远程/缺失）时降级为 alt 文本占位。
            InlineKind::HtmlSelfClosed { tag, ref attrs } => match tag {
                crate::syntax::model::HtmlTag::Br => out.push('\n'),
                crate::syntax::model::HtmlTag::Img => {
                    out.push_str(
                        attrs
                            .alt
                            .as_deref()
                            .filter(|a| !a.is_empty())
                            .unwrap_or(img_alt_fallback_str()),
                    );
                }
                _ => {}
            },
            InlineKind::HtmlLiteral => {}
            InlineKind::Strong
            | InlineKind::Emph
            | InlineKind::Strikethrough
            | InlineKind::Highlight
            | InlineKind::Link
            | InlineKind::Image => {
                push_visible(src, &n.children, base, cs, ce, out);
            }
        }
        p = ne;
    }
    out.push_str(&src[p..end]);
}

/// GFM：表格单元格内 `\|` 表示字面竖线。仅解转义竖线（其余转义保留以兼容 inline 语义）。
fn unescape_cell_pipes(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' && chars.peek() == Some(&'|') {
            chars.next();
            out.push('|');
        } else {
            out.push(c);
        }
    }
    out
}
