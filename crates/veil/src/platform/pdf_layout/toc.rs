use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn insert_toc(&mut self) -> usize {
        let row_h = 19.0;
        let cap = (((self.geom.content_h() - 60.0) / row_h).floor() as usize).max(1);
        let chunks: Vec<Vec<Head>> = self
            .heads
            .chunks(cap)
            .map(|c| {
                c.iter()
                    .map(|h| Head {
                        level: h.level,
                        text: h.text.clone(),
                        page: h.page,
                        top_y: h.top_y,
                    })
                    .collect()
            })
            .collect();
        let toc_n = chunks.len();
        let mut pages: Vec<Vec<DrawOp>> = Vec::new();
        let mut toc_links: Vec<LinkAnnot> = Vec::new();
        for (pi, chunk) in chunks.iter().enumerate() {
            let mut ops: Vec<DrawOp> = Vec::new();
            let mut y = self.geom.top();
            ops.push(DrawOp::Text(TextRun {
                x: self.geom.margin_x,
                y: y + self.metrics.ascent(18.0),
                size: 18.0,
                text: t(Key::PrintTocTitle).into(),
                bold: true,
                italic: false,
                monospace: false,
                underline: false,
                strike: false,
                highlight: None,
                color: COL_TEXT,
            }));
            y += 34.0;
            for h in chunk.iter() {
                let indent = f32::from(h.level.saturating_sub(1)) * 12.0;
                let num = format!("{}", h.page + toc_n + 1);
                let size = if h.level <= 1 { 11.0 } else { 10.0 };
                let num_w = self.metrics.text_width(&num, size);
                let right = self.geom.width - self.geom.margin_x;
                let avail = self.max_w() - indent - num_w - 10.0;
                let mut title = h.text.clone();
                while self.metrics.text_width(&title, size) > avail && !title.is_empty() {
                    title.pop();
                }
                // 整行可点：目录页自身页码 + 最终页序中的标题位置。
                toc_links.push(LinkAnnot {
                    page: pi,
                    x: self.geom.margin_x,
                    y,
                    w: self.geom.content_w(),
                    h: row_h,
                    target: LinkTarget::Internal {
                        page: h.page + toc_n,
                        x: self.geom.margin_x + indent,
                        y: h.top_y,
                    },
                });
                ops.push(DrawOp::Text(TextRun {
                    x: self.geom.margin_x + indent,
                    y: y + self.metrics.ascent(size),
                    size,
                    text: title,
                    bold: h.level <= 1,
                    italic: false,
                    monospace: false,
                    underline: false,
                    strike: false,
                    highlight: None,
                    color: COL_TEXT,
                }));
                ops.push(DrawOp::Text(TextRun {
                    x: right - num_w,
                    y: y + self.metrics.ascent(size),
                    size,
                    text: num,
                    bold: false,
                    italic: false,
                    monospace: false,
                    underline: false,
                    strike: false,
                    highlight: None,
                    color: COL_MUTED,
                }));
                y += row_h;
            }
            pages.push(ops);
        }
        let n = pages.len();
        for (i, p) in pages.into_iter().enumerate() {
            self.pages.insert(i, p);
        }
        // 目录插页后：正文链接与页内锚点的页下标整体后移；
        // 目录行自身的注释已按最终页序生成，直接并入。
        for l in &mut self.links {
            l.page += n;
        }
        for (p, _) in self.anchors.values_mut() {
            *p += n;
        }
        self.links.extend(toc_links);
        n
    }

    pub(super) fn append_footers(&mut self, enabled: bool) {
        if !enabled {
            return;
        }
        let total = self.pages.len();
        let footer_y = (self.geom.height - self.geom.margin_y * 0.5).min(self.geom.height - 18.0);
        let (margin_x, max_w) = (self.geom.margin_x, self.max_w());
        for (i, page) in self.pages.iter_mut().enumerate() {
            let text = format!("{} / {}", i + 1, total);
            let size = 9.0;
            let w = self.metrics.text_width(&text, size);
            page.push(DrawOp::Text(TextRun {
                x: margin_x + (max_w - w).max(0.0) / 2.0,
                y: footer_y,
                size,
                text,
                bold: false,
                italic: false,
                monospace: false,
                underline: false,
                strike: false,
                highlight: None,
                color: COL_MUTED,
            }));
        }
    }
}
