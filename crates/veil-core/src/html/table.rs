//! 表格渲染（产品档/一致性档两套序列化）与对齐属性。

use crate::syntax::CellAlign;
use crate::{BlockId, Range};

impl super::Renderer<'_> {
    pub(super) fn render_table(&mut self, id: BlockId, range: Range, wrap_list: bool) {
        let _ = range;
        let Some(table) = self.s.table(id) else {
            return;
        };
        let container = self.s.block_container(id);
        // 产品档沿用既有导出的 pulldown 序列化，并补回容器包裹（引用/列表项内表格
        // 在解析层是独立 Table 块，不能丢失容器语义）。
        let product = self.enrich();
        let quote_depth = if product { container.quote_depth } else { 0 };
        self.ensure_line_start();
        if wrap_list {
            self.write("<ul>\n<li>");
        }
        for _ in 0..quote_depth {
            self.write("<blockquote>\n");
        }
        if product {
            self.write("<table><thead><tr>");
            for (idx, cell) in table.header.iter().enumerate() {
                let attr = product_align_attr(&table.aligns, idx);
                let open = format!("<th{attr}>");
                self.write(&open);
                let html = self.render_table_cell(cell);
                self.write(&html);
                self.write("</th>");
            }
            self.write("</tr></thead><tbody>\n");
            for row in &table.rows {
                self.write("<tr>");
                for (idx, cell) in row.iter().enumerate() {
                    let attr = product_align_attr(&table.aligns, idx);
                    let open = format!("<td{attr}>");
                    self.write(&open);
                    let html = self.render_table_cell(cell);
                    self.write(&html);
                    self.write("</td>");
                }
                self.write("</tr>\n");
            }
            self.write("</tbody></table>\n");
        } else {
            self.write("<table>\n<thead>\n<tr>\n");
            for (idx, cell) in table.header.iter().enumerate() {
                let attr = align_attr(&table.aligns, idx);
                let open = format!("<th{attr}>");
                self.write(&open);
                let html = self.render_table_cell(cell);
                self.write(&html);
                self.write("</th>\n");
            }
            self.write("</tr>\n</thead>\n<tbody>\n");
            for row in &table.rows {
                self.write("<tr>\n");
                for (idx, cell) in row.iter().enumerate() {
                    let attr = align_attr(&table.aligns, idx);
                    let open = format!("<td{attr}>");
                    self.write(&open);
                    let html = self.render_table_cell(cell);
                    self.write(&html);
                    self.write("</td>\n");
                }
                self.write("</tr>\n");
            }
            self.write("</tbody>\n</table>\n");
        }
        for _ in 0..quote_depth {
            self.write("</blockquote>\n");
        }
        if wrap_list {
            self.write("</li>\n</ul>\n");
        }
    }

    fn render_table_cell(&mut self, cell: &crate::syntax::TableCell) -> String {
        let Some(text) = self.s.text_slice(cell.range) else {
            return String::new();
        };
        let prev = self.in_table_cell;
        self.in_table_cell = true;
        let html = self.render_region(&text, cell.range.start, &cell.inlines, true);
        self.in_table_cell = prev;
        html
    }
}

/// 产品档表格对齐：沿用既有导出的 `style="text-align: …"`（含 left）。
fn product_align_attr(aligns: &[CellAlign], idx: usize) -> String {
    match aligns.get(idx) {
        Some(CellAlign::Left) => " style=\"text-align: left\"".to_string(),
        Some(CellAlign::Center) => " style=\"text-align: center\"".to_string(),
        Some(CellAlign::Right) => " style=\"text-align: right\"".to_string(),
        _ => String::new(),
    }
}

fn align_attr(aligns: &[CellAlign], idx: usize) -> String {
    match aligns.get(idx) {
        Some(CellAlign::Center) => " align=\"center\"".to_string(),
        Some(CellAlign::Right) => " align=\"right\"".to_string(),
        _ => String::new(),
    }
}
