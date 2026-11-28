//! 表格策略层（切片 9）：GFM 表格 → 列宽 / 行高 / 命中与活动单元格模型。
//!
//! 取舍：
//! - 非活动单元格按 Markdown 行内语义渲染（粗体/斜体/行内代码/删除线/链接色）；
//!   活动单元格（caret 落在 `cell.range` 内）显示含标记的源码，离开即恢复富文本。
//! - 非活动单元格内的行内公式 `$x^2$`：可见文本替换为 NBSP 占位（宽≈公式图宽），
//!   排版后按占位首字形定位，绘制期由视图层取图 blit（与正文行内公式同一缓存）。
//! - 表宽超出版心时按比例收缩列宽（下限 `MIN_COL_WIDTH`），单元格内按字形折行；
//!   极窄窗口 + 多列再压一次（绝对下限 `0.4×MIN_COL_WIDTH`），默认保证不横向溢出。
//! - 「可读宽表」模式（`wide`）：不压缩列宽（每列仍不低于 `MIN_COL_WIDTH`），
//!   表宽可超出版心；由视图层用 `pan` 横向平移，绘制/命中/光标共用同一坐标口径。
//! - 网格点击落点 = 所在单元格内容起点（进入源码态，随后由既有块排版显示源码）。
//! - 已知简化（同数学块）：跨渲染态表格的选区无高亮。
//! - 已知简化（公式单元格 v0）：含公式的单元格降级为纯文本样式（不做粗体/斜体等
//!   富文本叠加）；公式图不按行高缩放，而是把行高扩到图底（图顶贴所在视觉行行顶）。
//!
//! 边界：本模块只产出几何与随块缓存的数据模型（列宽 / 行高 / 命中 / 活动格），
//! 不写 Frame。单元格文本的 shaping、禁则折行与样式段映射在 `table_view`，
//! 网格线/底色/位图落帧也在 `table_view`。

use cosmic_text::Metrics;
use std::borrow::Cow;
use std::collections::HashMap;
use veil_core::{CellAlign, Range, Table, TableCell};

use super::layout::{LayoutEngine, OverKind, UnderKind};
use super::style::Style;
use hit::CellCaretMap;

const CELL_PAD_X: f32 = crate::tokens::doc::TABLE_PAD_X;
const CELL_PAD_Y: f32 = crate::tokens::doc::TABLE_PAD_Y;

/// 单元格内联公式（输入）：`range` 为剥标记后可见文本的字节区间（`$x^2$` → `x^2`），
/// `w/h` 为渲染图尺寸（占位宽与行高据此计算）。
#[derive(Clone)]
pub(crate) struct CellMath {
    pub range: Range,
    pub tex: String,
    pub w: u32,
    pub h: u32,
}

/// 单元格内联公式（输出）：相对单元格内容原点的绘制位置与图尺寸。
pub struct TableCellMath {
    pub x: f32,
    pub y: f32,
    pub w: u32,
    pub h: u32,
    pub tex: String,
}

/// 占位后的公式段（占位文本坐标），排版后映射为 `TableCellMath`。
struct PendingMath {
    range: Range,
    w: u32,
    h: u32,
    tex: String,
}

/// 占位后的图片段（占位文本坐标），排版后映射为 `TableCellImg`。
struct PendingImg {
    range: Range,
    asset: usize,
    w: u32,
    h: u32,
}

/// 表格单元格内联图片（输入）：已加载的位图 + 自然尺寸（无 URL，失败已在上层过滤）。
/// `alt` 为该图 alt 在单元格可见文本中的区间：图片已加载时替换为无字形占位，
/// 避免 alt 与缩略图重复显示并保留原 inline 位置；`None` 表示无法定位/无 alt。
pub(crate) struct CellImgAsset {
    pub w: u32,
    pub h: u32,
    pub pixels: Vec<u8>,
    pub alt: Option<Range>,
}

/// 单元格内联图片（输出）：相对单元格内容原点的绘制位置与显示尺寸。
/// `pixel_w/pixel_h` 为位图自然尺寸（绘制时按显示尺寸最近邻缩放）。
pub(crate) struct TableCellImg {
    pub x: f32,
    pub y: f32,
    pub w: u32,
    pub h: u32,
    pub pixel_w: u32,
    pub pixel_h: u32,
    pub pixels: Vec<u8>,
}

/// 表格行几何（网格坐标，原点为表格左上角）。
pub struct TableRow {
    pub top: f32,
    pub height: f32,
}

/// 单元格几何 + 已光栅化的文本（行优先存放）。
pub struct TableCellLayout {
    /// 文本绘制左缘（已含水平内边距）。
    pub x: f32,
    /// 文本绘制上缘（已含垂直内边距）。
    pub y: f32,
    /// 单元格内容宽（= 列宽 - 2×内边距）。
    pub w: f32,
    /// 单元格内容高。
    pub h: f32,
    /// 内容起点（文档绝对偏移）：网格点击落点。
    pub doc_start: usize,
    /// 活动单元格源码字形档位：网格内可按点击坐标落点、按光标偏移画光标。
    /// 非活动格为 None（富文本字形与文档偏移不是一一对应）。
    pub(crate) caret_map: Option<CellCaretMap>,
    pub pixels: Vec<u8>,
    pub pixel_w: u32,
    pub pixel_h: u32,
    /// 非活动格内联公式（相对内容原点）；空 = 无公式或活动格（源码态）。
    pub maths: Vec<TableCellMath>,
    /// 非活动格内联图片（相对内容原点的原 inline 占位位置）；空 = 无图或活动格。
    pub(crate) images: Vec<TableCellImg>,
    /// 非活动格行内前置装饰（相对内容原点的物理矩形；与正文同语义）。
    pub(crate) under: Vec<(f32, f32, f32, f32, UnderKind)>,
    /// 非活动格行内后置装饰（abbr 虚线下划线）。
    pub(crate) over: Vec<(f32, f32, f32, f32, OverKind)>,
}
/// 表格网格排版结果（随块缓存；宽度/DPI/内容/活动格变化时重建）。
pub struct TableLayout {
    pub cols: Vec<f32>,
    pub rows: Vec<TableRow>,
    /// 行优先，长度 = rows.len() × cols.len()。
    pub cells: Vec<TableCellLayout>,
    pub width: f32,
    pub height: f32,
    /// 容器（引用条/列表项/details）内的水平缩进（物理像素，相对版心原点）。
    pub x: f32,
    /// 「可读宽表」横向平移量（物理像素，网格坐标，0 = 左缘对齐）。
    /// 仅当 `width > 版心可用宽` 时非零；绘制、命中、光标都必须使用同一值。
    pub pan: f32,
    /// 活动单元格 flat 索引（源码态文本）；None = 全部富文本。
    pub active: Option<usize>,
}

/// 单元格排版输入：源码态文本或剥标记文本 + 展示坐标样式段。
struct CellInput<'a> {
    text: Cow<'a, str>,
    styles: Option<Vec<(usize, usize, Style)>>,
    doc_start: usize,
    /// 源码区间字节数：展示文本与之相等（且无样式/公式/图片）时，
    /// 字形偏移即文档偏移，可建精确落点档位。
    src_len: usize,
    /// 公式 NBSP 占位段（占位后文本坐标）；空 = 无公式。
    maths: Vec<PendingMath>,
    /// 图片 NBSP 占位段（占位后文本坐标）；空 = 无可定位图片。
    images: Vec<PendingImg>,
}

mod hit;
mod measure;
mod width;
mod wrap;

pub(crate) use width::MIN_COL_WIDTH;
#[cfg(test)]
use wrap::image_placeholders;
impl LayoutEngine {
    /// 表格排版 + 单元格光栅化。`width` 为版心可用宽（物理像素），`color` 为正文色。
    /// `active` = 活动单元格 flat 索引及其源码文本（显示标记，列宽按源码测量）。
    /// 两遍法：先按不折行求各列内在宽，再按最终列宽折行并求行高。
    pub fn layout_table(
        &mut self,
        table: &Table,
        width: f32,
        color: [u8; 3],
        active: Option<(usize, &str)>,
    ) -> TableLayout {
        self.layout_table_opts(table, width, color, active, None, None, None, None)
    }

    /// 带纯文本覆盖与公式占位的表格排版。`raw_cells`：flat 索引 → 源码原文，
    /// 用于含脚注引用（`[^id]`）的单元格——core 的 `cell.text` 已剥标记，
    /// 渲染态要求保留原文，且不编号、不着色（纯文本降级）。
    /// `maths`：flat 索引 → 该格内联公式（仅非活动格），可见文本区间在排版前
    /// 替换为 NBSP 占位（宽≈图宽），排版后按占位首字形定位供视图层 blit。
    /// `images`：flat 索引 → 该格内联图片（仅非活动格，已加载自然尺寸位图）。
    /// 可定位的 Markdown 图片按原 alt 位置生成 NBSP 占位，排版后在占位处 blit。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn layout_table_opts(
        &mut self,
        table: &Table,
        width: f32,
        color: [u8; 3],
        active: Option<(usize, &str)>,
        raw_cells: Option<&HashMap<usize, String>>,
        maths: Option<&HashMap<usize, Vec<CellMath>>>,
        widths: Option<&[f32]>,
        images: Option<&HashMap<usize, Vec<CellImgAsset>>>,
    ) -> TableLayout {
        self.layout_table_opts_wide(
            table, width, color, active, raw_cells, maths, widths, images, false,
        )
    }

    /// `layout_table_opts` + 可读宽表开关（`wide` = 不压缩列宽，允许超出可用宽）。
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn layout_table_opts_wide(
        &mut self,
        table: &Table,
        width: f32,
        color: [u8; 3],
        active: Option<(usize, &str)>,
        raw_cells: Option<&HashMap<usize, String>>,
        maths: Option<&HashMap<usize, Vec<CellMath>>>,
        widths: Option<&[f32]>,
        images: Option<&HashMap<usize, Vec<CellImgAsset>>>,
        wide: bool,
    ) -> TableLayout {
        let scale = self.scale_factor();
        let metrics = Metrics::new(self.doc_font_size() * scale, self.doc_line_height() * scale);
        let pad_x = CELL_PAD_X * scale;
        let pad_y = CELL_PAD_Y * scale;
        let ncols = table.aligns.len();
        let link_color = self.link_color();
        let nbsp_w = if maths.is_some() || images.is_some() {
            self.measure_nbsp(metrics)
        } else {
            1.0
        };

        let inputs = wrap::build_inputs(
            table, ncols, active, raw_cells, maths, images, link_color, nbsp_w, width, metrics,
        );
        let cols = width::column_widths(
            self, &inputs, ncols, images, metrics, pad_x, link_color, width, wide, widths,
        );
        let table_w: f32 = cols.iter().sum();
        let (rows, cells, height) = measure::layout_rows(
            self,
            &inputs,
            &cols,
            &table.aligns,
            active,
            images,
            color,
            metrics,
            pad_x,
            pad_y,
            link_color,
        );
        TableLayout {
            cols,
            rows,
            cells,
            width: table_w,
            height,
            x: 0.0,
            pan: 0.0,
            active: active.map(|(idx, _)| idx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veil_core::Session;

    fn layout(doc: &str, width: f32) -> TableLayout {
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        LayoutEngine::new().layout_table(&table, width, [0, 0, 0], None)
    }

    fn loaded_assets(alts: &[Range]) -> Vec<CellImgAsset> {
        alts.iter()
            .map(|&alt| CellImgAsset {
                w: 8,
                h: 8,
                pixels: vec![0; 8 * 8 * 4],
                alt: Some(alt),
            })
            .collect()
    }

    fn has_ink_between(cell: &TableCellLayout, start: f32, end: f32) -> bool {
        let x0 = start.floor().max(0.0) as u32;
        let x1 = end.ceil().max(0.0) as u32;
        if x0 >= x1.min(cell.pixel_w) {
            return false;
        }
        (x0..x1.min(cell.pixel_w)).any(|x| {
            (0..cell.pixel_h).any(|y| {
                let i = ((y * cell.pixel_w + x) * 4 + 3) as usize;
                cell.pixels[i] != 0
            })
        })
    }

    #[test]
    fn column_widths_override_honored() {
        // B2：用户拖动后的列宽覆盖优先于内在宽（总宽不超版心时原样采纳）
        let s = Session::open("| a | wide-content |\n| --- | --- |\n| c | d |\n");
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let natural = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        let ov = [120.0f32, 260.0f32];
        let l = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            Some(&ov),
            None,
        );
        assert_ne!(natural.cols, l.cols, "覆盖必须改变列宽");
        assert!((l.cols[0] - 120.0).abs() < 0.5 && (l.cols[1] - 260.0).abs() < 0.5);
        assert!(
            (l.width - 380.0).abs() < 1.0,
            "表宽 = 列宽之和: {}",
            l.width
        );
    }

    #[test]
    fn column_widths_override_clamps_and_len_mismatch_ignored() {
        let s = Session::open("| a | b |\n| --- | --- |\n| c | d |\n");
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        // 长度不匹配：忽略覆盖，退回内在宽
        let ignored = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            Some(&[100.0]),
            None,
        );
        let natural = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        assert_eq!(ignored.cols, natural.cols);
        // 超窄覆盖被下限托住，且总宽不超版心
        let tiny = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            Some(&[1.0, 1.0]),
            None,
        );
        assert!(
            tiny.cols.iter().all(|w| *w >= MIN_COL_WIDTH - 0.5),
            "{:?}",
            tiny.cols
        );
        assert!(tiny.width <= 600.0 + 1.0);
    }

    #[test]
    fn columns_follow_content_width() {
        let l = layout("| a | wide-content |\n| --- | --- |\n| c | d |\n", 600.0);
        assert_eq!(l.cols.len(), 2);
        assert_eq!(l.rows.len(), 2);
        assert_eq!(l.cells.len(), 4);
        assert!(l.cols[1] > l.cols[0], "宽内容列应更宽: {:?}", l.cols);
        assert!(l.width > 0.0 && l.height > 0.0);
    }

    #[test]
    fn narrow_width_wraps_and_grows_table() {
        let doc = "| head | note |\n| --- | --- |\n| x | 这是一段很长很长的说明文字 |\n";
        let wide = layout(doc, 800.0);
        let narrow = layout(doc, 120.0);
        assert!(
            narrow.height > wide.height,
            "窄版心须折行增高: {} vs {}",
            narrow.height,
            wide.height
        );
    }

    #[test]
    fn shrink_preserves_short_inline_code_without_widening_table() {
        let doc = "| 名称 | 格式 | 说明 |\n| --- | --- | --- |\n| Gamma | `code` | 较长的中文单元格用于检查换行 |\n";
        let wide = layout(doc, 800.0);
        let narrow = layout(doc, 360.0);
        assert!(
            narrow.cells[4].h <= wide.cells[4].h + 0.01,
            "缩列后 code 必须保持单行完整: wide={}, narrow={}",
            wide.cells[4].h,
            narrow.cells[4].h
        );
        assert!(
            narrow.width <= 360.0 + 0.01,
            "保护短 token 不得让表格横向溢出: {}",
            narrow.width
        );
    }

    #[test]
    fn hit_maps_to_cell_content_start() {
        let doc = "| a | b |\n| --- | --- |\n| c | d |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let l = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        for row in 0..2 {
            for col in 0..2 {
                let cell = &l.cells[row * 2 + col];
                let want = if row == 0 {
                    table.header[col].range.start
                } else {
                    table.rows[0][col].range.start
                };
                assert_eq!(cell.doc_start, want);
                let cx = cell.x + 0.5; // 内容左缘：落格首
                let cy = l.rows[row].top + l.rows[row].height / 2.0;
                assert_eq!(l.hit(cx, cy), want, "row={row} col={col}");
            }
        }
        // 越界钳位：右下角外落末行末列的字形末尾
        assert_eq!(l.hit(9999.0, 9999.0), l.cells[3].doc_start + 1);
    }

    #[test]
    fn alignment_offsets_glyphs_within_cell() {
        // 两列同宽（表头同文本）：右对齐的 "x" 光栅含左侧留白，宽于左对齐同行
        let l = layout("| wide | wide |\n| --: | :-- |\n| x | x |\n", 600.0);
        assert_eq!(l.cols[0], l.cols[1]);
        assert!(
            l.cells[2].pixel_w > l.cells[3].pixel_w,
            "右对齐应产生左侧留白"
        );
    }

    #[test]
    fn header_only_table_has_geometry() {
        let l = layout("| a | b |\n| --- | --- |\n", 600.0);
        assert_eq!(l.rows.len(), 1);
        assert_eq!(l.cells.len(), 2);
        assert!(l.height > 0.0);
    }

    #[test]
    fn empty_cell_keeps_row_height() {
        let l = layout("| a | b |\n| --- | --- |\n|  |  |\n", 600.0);
        assert_eq!(l.rows.len(), 2);
        assert!(l.rows[1].height > 0.0);
        assert_eq!(
            l.cells[2].pixels.len() as u32,
            l.cells[2].pixel_w * l.cells[2].pixel_h * 4
        );
    }

    #[test]
    fn narrow_cell_wrapping_keeps_source_bytes() {
        let doc = "| 列一 | 列二 | 列三 |\n| --- | --- | --- |\n| 中文中文中文中文中文中文中文中文》后文 | 中文中文中文中文中文中文中文中文》后文 | 中文中文中文中文中文中文中文中文》后文 |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        LayoutEngine::new().layout_table(&table, 180.0, [0, 0, 0], None);
        assert_eq!(s.serialize(), doc, "展示层折行不得改写 Markdown 源码");
    }

    // ---- 富文本映射与样式（B3） ----

    #[test]
    fn rich_cells_render_styles_distinctly() {
        let doc = "| h | h | h | h | h |\n| --- | --- | --- | --- | --- |\n\
                   | **MMMM** | MMMM | `MMMM` | *MMMM* | [MMMM](http://a) |\n";
        let l = layout(doc, 1200.0);
        // flat：header 0..4，正文 bold=5 plain=6 mono=7 italic=8 link=9
        let (bold, plain, mono, italic, link) = (5, 6, 7, 8, 9);
        assert!(
            l.cells[bold].pixel_w > l.cells[plain].pixel_w,
            "粗体应宽于同文本普通格: {} vs {}",
            l.cells[bold].pixel_w,
            l.cells[plain].pixel_w
        );
        assert_ne!(
            l.cells[mono].pixel_w, l.cells[plain].pixel_w,
            "等宽字体宽度应不同"
        );
        assert_ne!(
            l.cells[italic].pixels, l.cells[plain].pixels,
            "斜体光栅应不同"
        );
        let lc = crate::theme::Theme::light().link;
        let has_link = |c: &TableCellLayout| {
            c.pixels
                .chunks_exact(4)
                .any(|p| p[3] == 255 && p[0] == lc[0] && p[1] == lc[1] && p[2] == lc[2])
        };
        assert!(has_link(&l.cells[link]), "链接格应出现主题链接色像素");
        assert!(!has_link(&l.cells[plain]), "普通格不得出现链接色");
    }

    #[test]
    fn active_cell_hit_and_caret_round_trip() {
        // 活动格显示源码纯文本：点击落点必须精确到字形，光标也要能逐字移动。
        let doc = "| h |\n| --- |\n| **MMMM** |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let src = s.text_slice(table.rows[0][0].range).unwrap();
        let start = table.rows[0][0].range.start;
        let l = LayoutEngine::new().layout_table(&table, 800.0, [0, 0, 0], Some((1, src.as_str())));
        let cell = &l.cells[1];
        let map = cell.caret_map.as_ref().expect("活动格应有字形档位");
        assert_eq!(map.len, src.len());
        assert_eq!(l.hit(cell.x - 4.0, cell.y + 1.0), start, "左侧内边距落格首");
        assert_eq!(
            l.hit(cell.x + cell.w + 40.0, cell.y + 1.0),
            start + src.len(),
            "右侧空白落格尾"
        );
        let mut last_x = -1.0f32;
        for off in 0..=src.len() {
            let (dx, dy, h) = map.caret_at(off).expect("档位应覆盖 [0, len]");
            assert!(h > 0.0);
            assert!(dx >= last_x, "光标 x 应随偏移单调不减：off={off}");
            last_x = dx;
            let got = l.hit(cell.x + dx + 0.25, cell.y + dy + h * 0.5);
            assert_eq!(got, start + off, "偏移 {off} 的落点应回到自身");
        }
    }

    #[test]
    fn active_cell_shows_source_markup() {
        let doc = "| h |\n| --- |\n| **MMMM** |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let src = s.text_slice(table.rows[0][0].range).unwrap();
        assert_eq!(src, "**MMMM**");
        let plain = LayoutEngine::new().layout_table(&table, 800.0, [0, 0, 0], None);
        assert_eq!(plain.active, None);
        let active =
            LayoutEngine::new().layout_table(&table, 800.0, [0, 0, 0], Some((1, src.as_str())));
        assert_eq!(active.active, Some(1));
        assert!(
            active.cells[1].pixel_w > plain.cells[1].pixel_w + 8,
            "活动格应显示含标记源码: active={} plain={}",
            active.cells[1].pixel_w,
            plain.cells[1].pixel_w
        );
    }

    #[test]
    fn footnote_ref_cell_degrades_to_raw_text() {
        // 单元格内 `[^id]`：按纯文本降级（保留原文、不编号、不着色），
        // 且不得阻塞折行/光栅（含禁则 probe）。
        let doc = "| a [^n] b | c |\n| --- | --- |\n\n[^n]: x\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let raw = s.text_slice(table.header[0].range).unwrap();
        assert_eq!(raw, "a [^n] b", "源码区间应保留脚注标记");
        let mut raw_cells = HashMap::new();
        raw_cells.insert(0usize, raw);
        let narrow = LayoutEngine::new().layout_table_opts(
            &table,
            90.0,
            [0, 0, 0],
            None,
            Some(&raw_cells),
            None,
            None,
            None,
        );
        assert_eq!(narrow.cells.len(), 2);
        assert!(narrow.height > 0.0);
        assert!(!narrow.cells[0].pixels.is_empty(), "降级格仍须正常光栅");
        // 无覆盖时不 panic：富文本降级路径（core 已剥标记）保持可排版。
        let plain = LayoutEngine::new().layout_table(&table, 90.0, [0, 0, 0], None);
        assert_eq!(plain.cells.len(), 2);
    }

    // ---- 单元格行内公式 / 图片 alt（D10 收尾） ----

    /// 取某格 Math 的可见文本区间与 TeX，构造排版输入。
    fn cell_maths(
        s: &Session,
        table: &Table,
        flat: usize,
    ) -> (Vec<(usize, usize, veil_core::Range)>, Vec<CellMath>) {
        let cell = if flat < table.header.len() {
            &table.header[flat]
        } else {
            &table.rows[0][flat - table.header.len()]
        };
        let spans =
            crate::view::layout::cell_math_spans(cell.range, cell.text.len(), &cell.inlines)
                .expect("公式格应可映射");
        let items = spans
            .iter()
            .map(|&(vs, ve, content)| CellMath {
                range: Range::new(vs, ve),
                tex: s.text_slice(content).unwrap(),
                w: 40,
                h: 18,
            })
            .collect();
        (spans, items)
    }

    #[test]
    fn math_cell_places_bitmap_and_active_shows_source() {
        let doc = "| $x^2$ |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        assert_eq!(table.header[0].text, "x^2", "可见文本应剥掉 $ 标记");
        let (spans, items) = cell_maths(&s, &table, 0);
        assert_eq!(spans.len(), 1);
        assert_eq!(&table.header[0].text[spans[0].0..spans[0].1], "x^2");
        assert_eq!(items[0].tex, "x^2", "TeX 内容不含 $ 标记");
        // 放大图宽，确保占位对列宽的影响远大于文本宽度的测量噪声（NBSP 量化）。
        let mut items = items;
        items[0].w = 120;

        let mut maths = HashMap::new();
        maths.insert(0usize, items);
        let with_math = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            Some(&maths),
            None,
            None,
        );
        let plain = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        assert!(plain.cells[0].maths.is_empty(), "无公式输入时不得画图");
        assert_eq!(with_math.cells[0].maths.len(), 1);
        let m = &with_math.cells[0].maths[0];
        assert_eq!((m.w, m.h, m.tex.as_str()), (120, 18, "x^2"));
        assert!(
            m.x.abs() < 1.0 && m.y >= 0.0,
            "占位应贴内容左缘: ({}, {})",
            m.x,
            m.y
        );
        // 占位宽计入列宽：120px 图明显宽于 "x^2" 文本
        assert!(
            with_math.cols[0] > plain.cols[0] + 40.0,
            "公式占位应计入列宽: {} vs {}",
            with_math.cols[0],
            plain.cols[0]
        );
        assert!(
            with_math.rows[0].height >= m.h as f32,
            "行高须容下公式图: {} < {}",
            with_math.rows[0].height,
            m.h
        );

        // 活动格：完整源码（含 $ 与 ^），不画公式图
        let src = s.text_slice(table.header[0].range).unwrap();
        let active =
            LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], Some((0, src.as_str())));
        assert!(active.cells[0].maths.is_empty(), "活动格不得画公式图");
        assert!(
            active.cells[0].pixel_w > plain.cells[0].pixel_w,
            "活动格应包含 $/^ 标记宽度: active={} plain={}",
            active.cells[0].pixel_w,
            plain.cells[0].pixel_w
        );
    }

    #[test]
    fn math_cell_wraps_in_narrow_columns() {
        let doc = "| 中文中文中文中文中文中文 $x^2$ |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let (_, items) = cell_maths(&s, &table, 0);
        let mut maths = HashMap::new();
        maths.insert(0usize, items);
        let wide = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            Some(&maths),
            None,
            None,
        );
        let narrow = LayoutEngine::new().layout_table_opts(
            &table,
            120.0,
            [0, 0, 0],
            None,
            None,
            Some(&maths),
            None,
            None,
        );
        assert_eq!(narrow.cells[0].maths.len(), 1, "折行后公式仍须定位");
        assert!(narrow.height > wide.height, "窄版心须折行增高");
        assert!(
            narrow.cells[0].maths[0].y > 0.0,
            "折到第二行的公式应落在行顶 > 0: {}",
            narrow.cells[0].maths[0].y
        );
        assert_eq!(wide.cells[0].maths[0].y, 0.0, "宽版心公式在第一行");
        // 占位是 NBSP，折行不得改写 Markdown 源码
        assert_eq!(s.serialize(), doc);
    }

    #[test]
    fn loaded_cell_image_preserves_prefix_suffix_order() {
        let doc = "| 前缀 ![DUPLICATE_ALT](a.png) 后缀 |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines)
                .expect("alt 区间应可映射");
        assert_eq!(&cell.text[alts[0].start..alts[0].end], "DUPLICATE_ALT");
        let mut images = HashMap::new();
        images.insert(
            0,
            vec![CellImgAsset {
                w: 12,
                h: 8,
                pixels: vec![0; 12 * 8 * 4],
                alt: Some(alts[0]),
            }],
        );
        let laid = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            None,
            Some(&images),
        );
        let cell = &laid.cells[0];
        let img = &cell.images[0];
        assert!(
            has_ink_between(cell, 0.0, img.x),
            "前缀必须排在图片左侧: x={}",
            img.x
        );
        assert!(
            !has_ink_between(cell, img.x, img.x + img.w as f32),
            "原 alt 位置只能保留无字形的图片占位"
        );
        assert!(
            has_ink_between(cell, img.x + img.w as f32, cell.pixel_w as f32),
            "后缀必须排在图片右侧: img={}..{}, text_w={}",
            img.x,
            img.x + img.w as f32,
            cell.pixel_w
        );
    }

    #[test]
    fn loaded_cell_images_preserve_multiple_inline_positions() {
        let doc = "| 前 ![一](a.png) 中 ![二](b.png) 后 |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines)
                .expect("多图 alt 区间应可映射");
        assert_eq!(alts.len(), 2);
        let mut images = HashMap::new();
        images.insert(
            0,
            vec![
                CellImgAsset {
                    w: 8,
                    h: 8,
                    pixels: vec![0; 8 * 8 * 4],
                    alt: Some(alts[0]),
                },
                CellImgAsset {
                    w: 10,
                    h: 8,
                    pixels: vec![0; 10 * 8 * 4],
                    alt: Some(alts[1]),
                },
            ],
        );
        let laid = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            None,
            Some(&images),
        );
        let cell = &laid.cells[0];
        assert_eq!(cell.images.len(), 2);
        let first = &cell.images[0];
        let second = &cell.images[1];
        assert!(second.x >= first.x + first.w as f32);
        assert!(has_ink_between(cell, 0.0, first.x), "首图前须有前缀");
        assert!(
            has_ink_between(cell, first.x + first.w as f32, second.x),
            "两图之间必须保留中间文本: first={}..{}, second.x={}",
            first.x,
            first.x + first.w as f32,
            second.x
        );
        assert!(
            has_ink_between(cell, second.x + second.w as f32, cell.pixel_w as f32),
            "第二图后须有后缀"
        );
    }

    #[test]
    fn loaded_cell_image_hides_duplicate_alt_text() {
        // REN-SWEEP-008：图片加载成功后只显示缩略图；alt 不得再以文本重复出现。
        let doc = "| ![小图](a.png) | x |\n| --- | --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        assert_eq!(cell.text, "小图", "core 可见文本即 alt");
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines)
                .expect("alt 区间应可映射");
        assert_eq!(alts, vec![Range::new(0, "小图".len())]);
        let mut images: HashMap<usize, Vec<CellImgAsset>> = HashMap::new();
        images.insert(
            0,
            vec![CellImgAsset {
                w: 8,
                h: 8,
                pixels: vec![0; 8 * 8 * 4],
                alt: Some(alts[0]),
            }],
        );
        let l = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            None,
            Some(&images),
        );
        assert_eq!(
            l.cells[0].images[0].x, 0.0,
            "alt 已剔除，缩略图应贴单元格内容左缘"
        );
        // 未加载（无 asset）时仍显示 alt 文本：缩略图不存在，文本保留。
        let plain = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        assert!(plain.cells[0].images.is_empty());
        assert!(
            plain.cells[0].pixel_w > l.cells[0].pixel_w,
            "失败回退必须保留 alt 字形"
        );
        assert_eq!(s.serialize(), doc, "显示层去重不得改写文档");
    }

    #[test]
    fn loaded_cell_images_remap_math_nested_multiple_and_empty_alts() {
        // 嵌套 inline 的 alt、多图与空 alt 必须按 visible-text 坐标逐张映射。
        let doc = "| 前 **![嵌](a.png)** 中 ![二](b.png) 后 ![](c.png) 尾 |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        assert_eq!(cell.text, "前 嵌 中 二 后  尾");
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines)
                .expect("嵌套图片 alt 应可映射");
        assert_eq!(alts.len(), 3);
        assert_eq!(&cell.text[alts[0].start..alts[0].end], "嵌");
        assert_eq!(&cell.text[alts[1].start..alts[1].end], "二");
        assert_eq!(alts[2].start, alts[2].end, "空 alt 是零宽区间");
        let (placed, _, _, pending) = image_placeholders(
            &cell.text,
            None,
            &loaded_assets(&alts),
            &[],
            4.0,
            600.0,
            36.0,
        )
        .expect("三张成功加载的图片都应原位占位");
        assert_eq!(placed.replace('\u{A0}', ""), "前  中  后  尾");
        assert_eq!(pending.len(), 3);
        assert!(pending[0].range.start < pending[1].range.start);
        assert!(pending[1].range.start < pending[2].range.start);
        let (partial, _, _, pending) = image_placeholders(
            &cell.text,
            None,
            &loaded_assets(&alts[..1]),
            &[],
            4.0,
            600.0,
            36.0,
        )
        .expect("只对成功加载的第一张生成占位");
        assert_eq!(pending.len(), 1);
        assert_eq!(
            partial.replace('\u{A0}', ""),
            "前  中 二 后  尾",
            "未加载第二张的 alt 必须保留"
        );

        // 同格数学不能成为保留重复 alt 的例外：图片原位占位并同步重映射数学。
        let doc = "| 前 $x^2$ 中 ![图](a.png) 后 |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        let (_, maths) = cell_maths(&s, &table, 0);
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines)
                .unwrap();
        let (placed, _, remapped, pending) = image_placeholders(
            &cell.text,
            None,
            &loaded_assets(&alts),
            &maths,
            4.0,
            600.0,
            36.0,
        )
        .expect("同格数学的图片 alt 也应原位占位");
        assert_eq!(placed.replace('\u{A0}', ""), "前 x^2 中  后");
        assert_eq!(pending.len(), 1);
        assert!(remapped[0].range.end <= pending[0].range.start);
        assert_eq!(remapped.len(), 1);
        assert_eq!(
            &placed[remapped[0].range.start..remapped[0].range.end],
            "x^2"
        );

        let mut math_map = HashMap::new();
        math_map.insert(0, maths);
        let mut image_map = HashMap::new();
        image_map.insert(
            0,
            vec![CellImgAsset {
                w: 8,
                h: 8,
                pixels: vec![0; 8 * 8 * 4],
                alt: Some(alts[0]),
            }],
        );
        let laid = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            Some(&math_map),
            None,
            Some(&image_map),
        );
        assert_eq!(laid.cells[0].maths.len(), 1, "删 alt 后公式仍须定位");
        assert_eq!(laid.cells[0].images.len(), 1);
        let math = &laid.cells[0].maths[0];
        let image = &laid.cells[0].images[0];
        assert!(
            math.x + math.w as f32 <= image.x,
            "数学在图片前时，二次占位仍须保持相对顺序"
        );
        assert_eq!(s.serialize(), doc);
    }

    #[test]
    fn html_cell_image_does_not_strip_visible_text() {
        let doc = "| 左 <img src=\"a.png\" alt=\"HTMLalt\"> 右 |\n| --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let cell = &table.header[0];
        assert_eq!(cell.text, "左 HTMLalt 右");
        let alts =
            crate::view::layout::cell_image_alt_spans(cell.range, cell.text.len(), &cell.inlines);
        assert!(
            alts.is_none(),
            "HTML alt 是派生文本，映射不可用时必须安全保留"
        );
        assert!(image_placeholders(&cell.text, None, &[], &[], 4.0, 600.0, 36.0).is_none());
        let plain = LayoutEngine::new().layout_table(&table, 600.0, [0, 0, 0], None);
        let mut images = HashMap::new();
        images.insert(
            0,
            vec![CellImgAsset {
                w: 8,
                h: 8,
                pixels: vec![0; 8 * 8 * 4],
                alt: None,
            }],
        );
        let loaded = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            None,
            Some(&images),
        );
        assert_eq!(loaded.cells[0].images.len(), 1);
        assert_eq!(
            loaded.cells[0].pixel_w, plain.cells[0].pixel_w,
            "HTML img 成功加载后也不得删 visible alt 文本"
        );
    }

    #[test]
    fn image_cell_renders_alt_without_markers() {
        // core 的 cell.text 对 Image 已是 alt（切片 13）；网格只画 alt，不加载外部资源。
        let doc = "| ![图](a.png) | 图 |\n| --- | --- |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        assert_eq!(table.header[0].text, "图");
        assert!(
            !table.header[0].text.contains("![") && !table.header[0].text.contains("]("),
            "可见文本不得露出 Markdown 图片标记: {:?}",
            table.header[0].text
        );
        let l = LayoutEngine::new().layout_table(&table, 800.0, [0, 0, 0], None);
        assert_eq!(
            l.cells[0].pixel_w, l.cells[1].pixel_w,
            "图片格与纯 alt 文本格的光栅宽度应一致"
        );
        assert!(l.cells[0].maths.is_empty());
    }

    #[test]
    fn table_image_height_capped_to_one_and_half_lines() {
        // B4：单元格图片限高 1.5×行高，等比缩放；位图缓存保持自然尺寸。
        use std::collections::HashMap;
        let doc = "| a | b |\n| --- | --- |\n| c | d |\n";
        let s = Session::open(doc);
        let (id, _, _) = s.blocks()[0];
        let table = s.table(id).unwrap();
        let mut images: HashMap<usize, Vec<CellImgAsset>> = HashMap::new();
        images.insert(
            0,
            vec![CellImgAsset {
                w: 100,
                h: 200,
                pixels: vec![0; 100 * 200 * 4],
                alt: None,
            }],
        );
        let l = LayoutEngine::new().layout_table_opts(
            &table,
            600.0,
            [0, 0, 0],
            None,
            None,
            None,
            None,
            Some(&images),
        );
        let img = &l.cells[0].images[0];
        let cap = crate::tokens::doc::IMG_TABLE_LINES * crate::geometry::BASE_LINE_HEIGHT;
        assert!(
            (img.h as f32) <= cap + 0.5,
            "单元格图片高度须 ≤ 1.5 行: {} > {cap}",
            img.h
        );
        assert_eq!((img.pixel_w, img.pixel_h), (100, 200), "位图保持自然尺寸");
        assert!(l.cells[0].h >= img.h as f32, "行高须容纳图片");
    }
}
