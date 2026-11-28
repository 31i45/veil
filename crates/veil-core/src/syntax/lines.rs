//! 行级原语：行区间 → 字节区间换算、容器内表格行内容切片。

use crate::buffer::Buffer;
use crate::range::Range;

use super::block::{indent_info, list_mark, quote_marker_pos};
use super::BlockContainer;
/// 行区间 → 字节区间：`start` 为 `start_line` 首字节，`end` 为 `end_line` 行首；
/// `end_line` 越过末行时取文档长度。仅在新建/重扫块时调用。
pub(super) fn block_byte_range(buf: &Buffer, start_line: usize, end_line: usize) -> Range {
    let end = if end_line >= buf.line_count() {
        buf.len()
    } else {
        buf.offset_of_line(end_line)
    };
    Range::new(buf.offset_of_line(start_line), end)
}

/// 容器内表格行的内容切片：剥除 `>` 前缀（按容器层数）与列表标记/续行缩进，
/// 返回 (内容字节偏移, 内容)。顶层表格原样返回。单元格解析与列对齐必须基于
/// 剥前缀后的内容，否则 `> | a |` 的首格会混入 `>`、`- | a |` 会混入标记。
pub(super) fn table_line_content(line: &str, container: BlockContainer) -> (usize, &str) {
    let mut rest = line;
    let mut off = 0usize;
    for _ in 0..container.quote_depth {
        let Some(p) = quote_marker_pos(rest) else {
            break;
        };
        let mut e = p + 1;
        if matches!(rest.as_bytes().get(e), Some(b' ') | Some(b'\t')) {
            e += 1;
        }
        rest = &rest[e..];
        off += e;
    }
    if container.list_indent > 0 {
        if let Some(m) = list_mark(rest) {
            off += m.content_start;
            rest = &rest[m.content_start..];
        } else {
            let (_, start) = indent_info(rest);
            off += start;
            rest = &rest[start..];
        }
    }
    (off, rest)
}
