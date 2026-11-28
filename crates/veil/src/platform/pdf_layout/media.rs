use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn insert_image(
        &mut self,
        url: &str,
        media: &mut Option<&mut dyn MediaProvider>,
    ) -> Option<usize> {
        if url.is_empty() || url.starts_with("http://") || url.starts_with("https://") {
            return None;
        }
        let m = media.as_deref_mut()?;
        let data = m.image(Path::new(url)).ok()?;
        Some(self.push_image(data))
    }

    pub(super) fn insert_math(
        &mut self,
        tex: &str,
        display: bool,
        media: &mut Option<&mut dyn MediaProvider>,
    ) -> Option<usize> {
        if tex.trim().is_empty() {
            return None;
        }
        let m = media.as_deref_mut()?;
        let data = m.math(tex, display).ok()?;
        // 显示公式与 Mermaid 同一限高规则；行内公式仍按行内图片上限。
        if display {
            Some(self.push_math_image(data))
        } else {
            Some(self.push_image(data))
        }
    }

    /// 块级显示公式：宽度收纳到版心，高度等比压到一页内容高内。
    /// R4：打印路径对应规则见 `veil-ui::interaction::App::math_print_scale`——
    /// 打印可用高 = 页帧高 × 80%（页帧含页边距，打印视口即页帧）；PDF 的
    /// `content_h` 已扣除上下页边距，故只需再减 12pt 预留块前后间距。
    fn push_math_image(&mut self, mut data: ImageData) -> usize {
        let max_w = self.max_w();
        let w = data.pt_w();
        if w > max_w && w > 0.0 {
            data.px_to_pt *= max_w / w;
        }
        let h = data.pt_h();
        let max_h = (self.geom.content_h() - 12.0).max(1.0);
        if h > max_h && h > 0.0 {
            data.px_to_pt *= max_h / h;
        }
        self.images.push(data);
        self.images.len() - 1
    }

    fn push_image(&mut self, mut data: ImageData) -> usize {
        // 版心宽度约束（等比）
        let max_w = self.max_w();
        let w = data.pt_w();
        if w > max_w && w > 0.0 {
            let k = max_w / w;
            data.px_to_pt *= k;
        }
        let h = data.pt_h();
        // B4：限高与编辑视图一致（行高倍数），同时保留整页安全上限。
        let max_h = (self.img_max_lines * self.metrics.line_height(BODY_SIZE))
            .min(self.geom.content_h() * 0.8);
        if h > max_h && h > 0.0 {
            data.px_to_pt *= max_h / h;
        }
        self.images.push(data);
        self.images.len() - 1
    }

    fn push_mermaid_image(&mut self, mut data: ImageData) -> usize {
        let max_w = self.max_w();
        let w = data.pt_w();
        if w > max_w && w > 0.0 {
            data.px_to_pt *= max_w / w;
        }
        let h = data.pt_h();
        // 块前 4pt、块后 8pt 也必须留在同一页内；不套用行内图片的两行限高。
        // R4：打印路径用同一思路（`App::math_print_scale` 等），把超高图片/
        // Mermaid/显示公式缩到页帧高 × 80%；这条路径按 content_h - 12pt 压到一页内。
        let max_h = (self.geom.content_h() - 12.0).max(1.0);
        if h > max_h && h > 0.0 {
            data.px_to_pt *= max_h / h;
        }
        self.images.push(data);
        self.images.len() - 1
    }

    pub(super) fn block_math(
        &mut self,
        s: &Session,
        id: BlockId,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let tex = s.math_source(id).unwrap_or_default();
        self.y += 4.0;
        if let Some(idx) = self.insert_math(&tex, true, media) {
            let im = &self.images[idx];
            let (w, h) = (im.pt_w(), im.pt_h());
            self.ensure(h + 8.0);
            let x = self.geom.margin_x + (self.max_w() - w).max(0.0) / 2.0;
            let top = self.y;
            self.pages[self.page].push(DrawOp::Image {
                x,
                y: top,
                w,
                h,
                id: idx,
            });
            self.y += h;
        } else {
            let st = Style {
                size: BODY_SIZE,
                color: COL_MUTED,
                ..Style::body()
            };
            for line in tex.lines() {
                let items: Vec<LItem> = line.chars().map(|c| LItem::Ch(c, st)).collect();
                for l in fill_lines(items, self.max_w(), self.metrics) {
                    self.emit_line(l, 0.0, BODY_SIZE, CellAlign::Center, self.max_w());
                }
            }
        }
        self.y += 8.0;
    }

    /// Mermaid 图表块：优先用缓存位图（若 SVG 可用则重新高 DPI 光栅化），
    /// 嵌入 DrawOp::Image；无数据时降级为源码代码块。
    pub(super) fn mermaid_block(&mut self, s: &Session, id: BlockId, start: usize, end: usize) {
        self.y += 4.0;
        // 优先用 SVG 重新按 300dpi 光栅化（PDF 高 DPI 清晰）；否则用缓存位图。
        let bitmap = if let Some(m) = self.mermaids.get(&id) {
            if let Some(svg) = &m.svg_text {
                crate::platform::mermaid::svg_to_bitmap(svg, 300.0 / 96.0 * 2.0).ok()
            } else {
                None
            }
            .or_else(|| {
                Some(crate::platform::mermaid::MermaidBitmap {
                    data: m.data.clone(),
                    width: m.width,
                    height: m.height,
                    px_to_pt: m.px_to_pt,
                })
            })
        } else {
            None
        };
        if let Some(bm) = bitmap {
            let rgb = premultiplied_rgba_to_rgb_on_white(&bm.data);
            // px_to_pt：从 MermaidBitmap 字段取（resvg 光栅化时已按实际 scale 算好）
            let px_to_pt = bm.px_to_pt;
            let data = ImageData {
                w: bm.width,
                h: bm.height,
                rgb,
                baseline_px: 0.0,
                px_to_pt,
            };
            let idx = self.push_mermaid_image(data);
            let im = &self.images[idx];
            let (w, h) = (im.pt_w(), im.pt_h());
            self.ensure(h + 8.0);
            let x = self.geom.margin_x + (self.max_w() - w).max(0.0) / 2.0;
            let top = self.y;
            self.pages[self.page].push(DrawOp::Image {
                x,
                y: top,
                w,
                h,
                id: idx,
            });
            self.y += h + 8.0;
        } else {
            // 无 Mermaid 数据：降级为源码代码块
            self.code(s, id, start, end, true);
        }
    }
}
