use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn table(
        &mut self,
        s: &Session,
        id: BlockId,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let Some(t) = s.table(id) else { return };
        // B2：容器内表格按容器缩进（引用层/列表内容列），可用宽同步扣减。
        let container = s.block_container(id);
        let indent =
            f32::from(container.quote_depth) * 14.0 + f32::from(container.list_indent) * 6.0;
        let x0 = self.geom.margin_x + indent;
        let max_w = (self.max_w() - indent).max(40.0);
        let ncols = t.aligns.len().max(1);
        let line_h = self.metrics.line_height(TABLE_SIZE);

        // 自然列宽
        let mut nat = vec![48.0f32; ncols];
        for (ci, c) in t.header.iter().enumerate().take(ncols) {
            nat[ci] = nat[ci].max(self.metrics.text_width(&c.text, TABLE_SIZE));
        }
        for row in &t.rows {
            for (ci, c) in row.iter().enumerate().take(ncols) {
                nat[ci] = nat[ci].max(self.metrics.text_width(&c.text, TABLE_SIZE));
            }
        }
        for w in nat.iter_mut() {
            *w += TABLE_PAD * 2.0;
        }
        let total: f32 = nat.iter().sum();
        let k = if total > max_w { max_w / total } else { 1.0 };
        let widths: Vec<f32> = nat.iter().map(|w| (w * k).max(26.0)).collect();

        let mut rows: Vec<&Vec<veil_core::TableCell>> = Vec::new();
        rows.push(&t.header);
        for r in &t.rows {
            rows.push(r);
        }

        // 表头只排版一次：首页正常绘制，续页重绘时复用同一批 LItem（R2）。
        let (header_cells, header_max_lines) =
            self.layout_table_row(s, &t.header, &widths, true, media);

        for (ri, row) in rows.iter().enumerate() {
            // 单元格按 inlines 排版（粗体/斜体/行内代码/链接与正文同源），
            // 不再截断到 6 行：内容按页拆分完整输出（行可跨页，续页继续）。
            let owned;
            let (cell_lines, max_lines): (&[Vec<Vec<LItem>>], usize) = if ri == 0 {
                (header_cells.as_slice(), header_max_lines)
            } else {
                owned = self.layout_table_row(s, row, &widths, false, media);
                (owned.0.as_slice(), owned.1)
            };

            let full_h = line_h * max_lines as f32 + TABLE_PAD * 1.4;
            // R1：整行能放进一页时绝不拆行。
            // 本页页首若在表格内部，可用高度还要扣掉重复表头高（R2）；
            // 只有单行自身超过「整页可用高度」时才允许行内硬切（R1 的例外）。
            let mut header_fresh = false;
            if full_h <= self.geom.content_h()
                && self.y + full_h > self.geom.bottom()
                && self.y > self.geom.top() + 1.0
            {
                self.new_page();
                if ri > 0 {
                    self.repeat_table_header(
                        x0,
                        &widths,
                        &t.aligns,
                        &header_cells,
                        header_max_lines,
                    );
                    header_fresh = true;
                }
            }
            let mut drawn = 0usize;
            let mut first_chunk = true;
            let mut cell_links: Vec<Option<(u32, f32)>> = vec![None; ncols];
            while drawn < max_lines {
                // 页底放不下下一视觉行就换页；续页先重绘表头再继续。
                // `header_fresh` 防止「表头 + 一行」本身超过一页时反复换页死循环。
                if !header_fresh
                    && self.y + line_h + TABLE_PAD * 1.4 > self.geom.bottom()
                    && self.y > self.geom.top() + 1.0
                {
                    self.new_page();
                    if ri > 0 {
                        self.repeat_table_header(
                            x0,
                            &widths,
                            &t.aligns,
                            &header_cells,
                            header_max_lines,
                        );
                    }
                }
                let avail = (self.geom.bottom() - self.y - TABLE_PAD * 1.4).max(0.0);
                let fit = ((avail / line_h).floor() as usize)
                    .max(1)
                    .min(max_lines - drawn);
                let top = self.y;
                let row_h = self.draw_table_chunk(
                    x0,
                    &widths,
                    &t.aligns,
                    cell_lines,
                    drawn,
                    fit,
                    top,
                    ri == 0 && first_chunk,
                    &mut cell_links,
                );
                self.y += row_h;
                drawn += fit;
                first_chunk = false;
                header_fresh = false;
                if drawn < max_lines {
                    self.new_page();
                    if ri > 0 {
                        self.repeat_table_header(
                            x0,
                            &widths,
                            &t.aligns,
                            &header_cells,
                            header_max_lines,
                        );
                        header_fresh = true;
                    }
                }
            }
        }
        self.y += 8.0;
    }

    /// 排版表格一行：每个单元格按列宽贪心折行，返回 (每列视觉行, 最大视觉行数)。
    fn layout_table_row(
        &mut self,
        s: &Session,
        row: &[veil_core::TableCell],
        widths: &[f32],
        header: bool,
        media: &mut Option<&mut dyn MediaProvider>,
    ) -> (Vec<Vec<Vec<LItem>>>, usize) {
        let base_style = Style {
            size: TABLE_SIZE,
            bold: header,
            ..Style::body()
        };
        let mut cell_lines: Vec<Vec<Vec<LItem>>> = Vec::new();
        let mut max_lines = 1usize;
        for (ci, &cw) in widths.iter().enumerate() {
            let inner_w = (cw - 2.0 * TABLE_PAD).max(12.0);
            let mut items: Vec<LItem> = Vec::new();
            if let Some(cell) = row.get(ci) {
                let raw = s.text_slice(cell.range).unwrap_or_default();
                // 单元格源码是文档切片，base = cell.range.start：
                // `emit_inlines` 的节点区间是文档绝对偏移，两者口径一致。
                self.emit_inlines(
                    &raw,
                    cell.range.start,
                    cell.range.start,
                    cell.range.end,
                    &cell.inlines,
                    base_style,
                    &mut items,
                    media,
                );
            }
            let mut lines = fill_lines(items, inner_w, self.metrics);
            if lines.is_empty() {
                lines.push(Vec::new());
            }
            max_lines = max_lines.max(lines.len());
            cell_lines.push(lines);
        }
        (cell_lines, max_lines)
    }

    /// 画一行表格的 `[drawn, drawn + fit)` 视觉行，返回本 chunk 高度（不推进 `y`）。
    /// `header_bg` 为真时先铺表头底色；网格线每 chunk 重画。
    #[allow(clippy::too_many_arguments)]
    fn draw_table_chunk(
        &mut self,
        x0: f32,
        widths: &[f32],
        aligns: &[CellAlign],
        cell_lines: &[Vec<Vec<LItem>>],
        drawn: usize,
        fit: usize,
        top: f32,
        header_bg: bool,
        cell_links: &mut [Option<(u32, f32)>],
    ) -> f32 {
        let line_h = self.metrics.line_height(TABLE_SIZE);
        let row_h = line_h * fit as f32 + TABLE_PAD * 1.4;
        let total_w: f32 = widths.iter().sum();
        if header_bg {
            self.pages[self.page].push(DrawOp::Rect {
                x: x0,
                y: top,
                w: total_w,
                h: row_h,
                color: COL_HEAD_BG,
            });
        }

        // 单元格文本（保留样式与链接矩形）
        let mut x = x0;
        for (ci, &cw) in widths.iter().enumerate() {
            let align = aligns.get(ci).copied().unwrap_or_default();
            let inner = cw - 2.0 * TABLE_PAD;
            let mut cy = top + TABLE_PAD * 0.7;
            for k in 0..fit {
                let line: &[LItem] = cell_lines
                    .get(ci)
                    .and_then(|c| c.get(drawn + k))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]);
                self.emit_cell_line(
                    line,
                    x + TABLE_PAD,
                    inner,
                    cy,
                    line_h,
                    align,
                    &mut cell_links[ci],
                );
                cy += line_h;
            }
            x += cw;
        }

        // 横线
        for yy in [top, top + row_h] {
            self.pages[self.page].push(DrawOp::Line {
                x1: x0,
                y1: yy,
                x2: x0 + total_w,
                y2: yy,
                width: HAIRLINE_PT,
                color: COL_RULE,
            });
        }
        // 竖线
        let mut xs = Vec::with_capacity(widths.len() + 1);
        let mut vx = x0;
        xs.push(vx);
        for &cw in widths {
            vx += cw;
            xs.push(vx);
        }
        for vx in xs {
            self.pages[self.page].push(DrawOp::Line {
                x1: vx,
                y1: top,
                x2: vx,
                y2: top + row_h,
                width: HAIRLINE_PT,
                color: COL_RULE,
            });
        }
        row_h
    }

    /// R2：续页顶部重绘表头行（底色 + 单元格文本 + 上下横线 + 竖线）。
    /// 仅在当前页页首开始（`y` 位于正文顶）时调用；表头自身高于一页时跳过
    /// （此时只能继续拆表头，见 `table` 中的 R1 例外）。
    fn repeat_table_header(
        &mut self,
        x0: f32,
        widths: &[f32],
        aligns: &[CellAlign],
        header_cells: &[Vec<Vec<LItem>>],
        header_max_lines: usize,
    ) {
        let line_h = self.metrics.line_height(TABLE_SIZE);
        let row_h = line_h * header_max_lines as f32 + TABLE_PAD * 1.4;
        if row_h > self.geom.content_h() {
            return;
        }
        let top = self.y;
        let mut cell_links: Vec<Option<(u32, f32)>> = vec![None; widths.len()];
        self.draw_table_chunk(
            x0,
            widths,
            aligns,
            header_cells,
            0,
            header_max_lines,
            top,
            true,
            &mut cell_links,
        );
        self.y = top + row_h;
    }

    /// 在表格单元格内画一行（不推进全局 `y`）。
    ///
    /// 与 [`Ctx::emit_line`] 共用样式 run / 链接矩形语义，但位置由单元格几何
    /// （`x` / `top`）给定；行内在 `LItem` 里携带的粗体、斜体、行内代码底色、
    /// 链接颜色与下划线因此都能落到 PDF。
    #[allow(clippy::too_many_arguments)]
    fn emit_cell_line(
        &mut self,
        line: &[LItem],
        x: f32,
        avail_w: f32,
        top: f32,
        line_h: f32,
        align: CellAlign,
        open: &mut Option<(u32, f32)>,
    ) {
        let wid: f32 = line.iter().map(|i| item_width(i, self.metrics)).sum();
        let slack = (avail_w - wid).max(0.0);
        let mut cx = x + match align {
            CellAlign::Center => slack / 2.0,
            CellAlign::Right => slack,
            _ => 0.0,
        };
        let baseline = top + self.metrics.ascent(TABLE_SIZE);
        let mut buf = String::new();
        let mut style: Option<Style> = None;
        // 跨行链接：本行从行首重新起算，行尾再闭合（每行一个可点击矩形）。
        if let Some((idx, _)) = *open {
            *open = Some((idx, cx));
        }
        for it in line {
            match it {
                LItem::LinkOpen(idx) => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut cx,
                        self.metrics,
                        baseline,
                    );
                    *open = Some((*idx, cx));
                }
                LItem::LinkClose => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut cx,
                        self.metrics,
                        baseline,
                    );
                    if let Some((idx, sx)) = open.take() {
                        self.push_link(idx, sx, cx, top, line_h);
                    }
                }
                LItem::Ch(c, st) => {
                    if style != Some(*st) {
                        flush_run(
                            &mut self.pages,
                            self.page,
                            &mut buf,
                            &mut style,
                            &mut cx,
                            self.metrics,
                            baseline,
                        );
                        style = Some(*st);
                    }
                    buf.push(*c);
                }
                LItem::Box(b) => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut cx,
                        self.metrics,
                        baseline,
                    );
                    self.pages[self.page].push(DrawOp::Image {
                        x: cx,
                        y: baseline - b.baseline,
                        w: b.w,
                        h: b.h,
                        id: b.id,
                    });
                    cx += b.w;
                }
            }
        }
        flush_run(
            &mut self.pages,
            self.page,
            &mut buf,
            &mut style,
            &mut cx,
            self.metrics,
            baseline,
        );
        if let Some((idx, sx)) = *open {
            self.push_link(idx, sx, cx, top, line_h);
        }
    }
}
