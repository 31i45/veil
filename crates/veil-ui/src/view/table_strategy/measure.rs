//! 单元格测量与行高：按最终列宽折行、定行高、定位公式/图片、光栅化。
//! 对应两遍法的第二遍，几何口径与绘制/命中同源。

use super::*;

use crate::view::table_view::glyph_anchor;

/// 第二遍：按列宽折行、定行高、光栅化单元格。返回 (行几何, 单元格, 总高)。
#[allow(clippy::too_many_arguments)]
pub(super) fn layout_rows(
    engine: &mut LayoutEngine,
    inputs: &[(Vec<CellInput<'_>>, bool)],
    cols: &[f32],
    aligns: &[CellAlign],
    active: Option<(usize, &str)>,
    images: Option<&HashMap<usize, Vec<CellImgAsset>>>,
    color: [u8; 3],
    metrics: Metrics,
    pad_x: f32,
    pad_y: f32,
    link_color: [u8; 3],
) -> (Vec<TableRow>, Vec<TableCellLayout>, f32) {
    // 第二遍：按列宽折行、定行高、光栅化。
    let mut rows = Vec::with_capacity(inputs.len());
    let mut cells = Vec::with_capacity(inputs.len() * cols.len());
    let mut y = 0.0;
    let mut flat = 0usize;
    for (row, bold) in inputs {
        let mut shaped = Vec::with_capacity(cols.len());
        let mut row_h = metrics.line_height;
        for (c, col_w) in cols.iter().enumerate() {
            let cell = &row[c];
            let wrap_w = (*col_w - 2.0 * pad_x).max(1.0);
            let probes: Vec<usize> = cell
                .maths
                .iter()
                .map(|m| m.range.start)
                .chain(cell.images.iter().map(|i| i.range.start))
                .collect();
            let (buffer, _, h, anchors, decor) = engine.shape_cell_probed(
                metrics,
                cell.text.as_ref(),
                cell.styles.as_deref(),
                *bold,
                Some(wrap_w),
                aligns[c],
                link_color,
                &probes,
            );
            // 活动格是源码纯文本；纯文本格（剥标记后与源码逐字节等长）同样可精确落点。
            // 富文本格的字形偏移与文档偏移不一一对应，保持落格首。
            // 剥标记只会让可见文本变短（标记/转义/`<br>` 都是收缩），
            // 因此「等长 + 无公式/图片占位」即等价于可见文本 == 源码文本，
            // 字形偏移与文档偏移一一对应，可建精确落点档位。
            let plain = cell.maths.is_empty()
                && cell.images.is_empty()
                && cell.text.len() == cell.src_len
                && cell.src_len > 0;
            let caret_map = if plain || matches!(active, Some((idx, _)) if idx == flat) {
                Some(CellCaretMap::from_buffer(&buffer, metrics.line_height))
            } else {
                None
            };
            // 公式图顶贴所在视觉行行顶；行高扩到图底，公式不溢出行（不缩图，
            // v0 简化：宁可把行拉高，也不做缩放副本）。
            let mut content_h = h;
            let (math_anchors, img_anchors) = anchors.split_at(cell.maths.len());
            let mut placed = Vec::with_capacity(cell.maths.len());
            for (m, &(line_i, index)) in cell.maths.iter().zip(math_anchors) {
                if let Some((mx, my)) = glyph_anchor(&buffer, line_i, index) {
                    content_h = content_h.max(my + m.h as f32);
                    placed.push(TableCellMath {
                        x: mx,
                        y: my,
                        w: m.w,
                        h: m.h,
                        tex: m.tex.clone(),
                    });
                }
            }
            let img_list = images.and_then(|m| m.get(&flat));
            let mut placed_imgs = Vec::with_capacity(cell.images.len());
            if let Some(list) = img_list {
                // Markdown 图片：按原 alt 占位所在视觉行和字形位置绘制。
                for (pending, &(line_i, index)) in cell.images.iter().zip(img_anchors) {
                    if let Some((ix, iy)) = glyph_anchor(&buffer, line_i, index) {
                        let img = &list[pending.asset];
                        content_h = content_h.max(iy + pending.h as f32);
                        placed_imgs.push(TableCellImg {
                            x: ix,
                            y: iy,
                            w: pending.w,
                            h: pending.h,
                            pixel_w: img.w,
                            pixel_h: img.h,
                            pixels: img.pixels.clone(),
                        });
                    }
                }

                // HTML img 等没有可见文本坐标的资产保留原尾部降级，不删除其派生文本。
                let mut max_text_w = 0.0f32;
                for run in buffer.layout_runs() {
                    for g in run.glyphs {
                        max_text_w = max_text_w.max(g.x + g.w);
                    }
                }
                let mut px = if max_text_w > 0.0 {
                    max_text_w + 2.0
                } else {
                    0.0
                };
                for (i, img) in list.iter().enumerate() {
                    if cell.images.iter().any(|p| p.asset == i) {
                        continue;
                    }
                    let avail_w = (wrap_w - px).max(1.0);
                    let (dw, dh) = crate::view::layout::fit_size_box(
                        img.w,
                        img.h,
                        avail_w,
                        crate::tokens::doc::IMG_TABLE_LINES * metrics.line_height,
                    );
                    content_h = content_h.max(dh as f32);
                    placed_imgs.push(TableCellImg {
                        x: px,
                        y: 0.0,
                        w: dw,
                        h: dh,
                        pixel_w: img.w,
                        pixel_h: img.h,
                        pixels: img.pixels.clone(),
                    });
                    px += dw as f32 + 2.0;
                }
            }
            row_h = row_h.max(content_h);
            shaped.push((
                buffer,
                h,
                content_h,
                cell.doc_start,
                placed,
                placed_imgs,
                decor,
                caret_map,
            ));
            flat += 1;
        }
        rows.push(TableRow {
            top: y,
            height: row_h + 2.0 * pad_y,
        });
        let mut x = 0.0;
        for (c, (buffer, text_h, h, doc_start, maths, imgs, decor, caret_map)) in
            shaped.into_iter().enumerate()
        {
            // 与正文同一光栅化入口：sub/sup 按字形起点施加基线偏移。
            let (pixels, pixel_w, pixel_h) =
                engine.rasterize_buffer_scripts(&buffer, text_h, color, &decor.scripts);
            let col_w = cols[c];
            cells.push(TableCellLayout {
                x: x + pad_x,
                y: y + pad_y,
                w: (col_w - 2.0 * pad_x).max(1.0),
                h,
                doc_start,
                caret_map,
                pixels,
                pixel_w,
                pixel_h,
                maths,
                images: imgs,
                under: decor.under,
                over: decor.over,
            });
            x += col_w;
        }
        y += rows.last().map(|r| r.height).unwrap_or(0.0);
    }
    (rows, cells, y)
}
