//! 块级扫描：ATX 标题 / 围栏代码块 / 数学块 / GFM 表格 / 列表项 / 引用块 /
//! 分隔线 / 段落（GFM 其余块留待后续增量）。

mod container;
mod frontmatter;
mod html;
mod list;
mod refs;
mod scan;
mod table;

#[cfg(test)]
mod tests_blocks;
#[cfg(test)]
mod tests_containers;

use crate::syntax::model::{BlockContainer, BlockKind};

pub use list::{list_signature, task_span};
pub use table::split_row;

pub(super) use container::{quote_marker_pos, strip_container_line};
pub(super) use list::list_mark;
pub(super) use refs::{
    normalize_label, parse_footnote_def, parse_link_ref_def, quote_def_lines, quote_link_ref_defs,
    RefMap,
};
pub(super) use scan::{
    fence_close, fence_open, heading_content_span, indent_info, is_thematic_break, line_text,
    scan_blocks_meta, scan_next_meta,
};
pub(super) use table::{parse_delim_row, parse_table_cells, visible_text};

// ---- 全局：<img> 无 alt 时的可见文本占位 ----
//
// veil-core 是纯策略层，不知道上层 UI 当前语言；默认占位为中文 `[图片]`
// 以保持既有行为。上层（veil-ui）在启动时调用 [`set_image_alt_fallback`]
// 传入 UI 语言对应的占位字符串（如 `[Image]`），OnceLock 保证只设一次。

static IMG_ALT_FALLBACK: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// 设置 `<img alt="">` 无值时的降级占位文本。只生效一次，后续调用忽略。
pub fn set_image_alt_fallback(s: String) {
    IMG_ALT_FALLBACK.set(s).ok();
}

fn img_alt_fallback_str() -> &'static str {
    IMG_ALT_FALLBACK
        .get()
        .map(String::as_str)
        .unwrap_or("[图片]")
}

/// 扫描产物：块种类 + 行区间 + 容器上下文（仅容器内表格非默认）。
#[derive(Debug)]
pub(super) struct ScannedBlock {
    pub kind: BlockKind,
    pub start: usize,
    pub end: usize,
    pub container: BlockContainer,
    /// 表格实际行数（Details 内表格的块区间可吞入尾部 `</details>` 行）。
    pub table_lines: Option<usize>,
}
