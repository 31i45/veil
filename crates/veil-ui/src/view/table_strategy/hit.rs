//! 命中与活动格模型：活动格源码字形档位、网格坐标 → 文档偏移。

use super::*;

/// 活动单元格源码的字形档位（相对内容原点，升序）。
/// 只对活动格建立：它显示的是含标记的源码纯文本，字形与文档偏移一一对应，
/// 因此可以精确落点、精确画光标；非活动格显示富文本，偏移不可直接映射。
pub(crate) struct CellCaretMap {
    runes: Vec<CellRune>,
    /// 源码字节长度（光标偏移上限）。
    pub len: usize,
    /// 空行/空格的兜底行高。
    line_h: f32,
}

struct CellRune {
    start: usize,
    end: usize,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

impl CellCaretMap {
    pub(super) fn from_buffer(buffer: &cosmic_text::Buffer, line_h: f32) -> Self {
        let mut runes = Vec::new();
        let mut len = 0usize;
        for run in buffer.layout_runs() {
            for g in run.glyphs {
                runes.push(CellRune {
                    start: g.start,
                    end: g.end,
                    x: g.x,
                    y: run.line_top,
                    w: g.w,
                    h: run.line_height,
                });
                len = len.max(g.end);
            }
        }
        runes.sort_by(|a, b| a.y.total_cmp(&b.y).then(a.x.total_cmp(&b.x)));
        Self { runes, len, line_h }
    }

    /// 内容坐标 → 字节偏移：同视觉行内按字形中点就近取插入点。
    pub(crate) fn offset_at(&self, x: f32, y: f32) -> Option<usize> {
        let first = self.runes.first()?;
        // y 落在哪一视觉行（越界钳到首/末行）
        let line_y = self
            .runes
            .iter()
            .filter(|r| r.y <= y && y < r.y + r.h)
            .map(|r| r.y)
            .next()
            .unwrap_or_else(|| {
                if y < first.y {
                    first.y
                } else {
                    self.runes.last().map(|r| r.y).unwrap_or(first.y)
                }
            });
        let mut best = None;
        for r in self.runes.iter().filter(|r| r.y == line_y) {
            if x < r.x + r.w * 0.5 {
                return Some(r.start);
            }
            best = Some(r.end);
        }
        best
    }

    /// 字节偏移 → 内容坐标 (x, y, h)。偏移在字形内按比例插值（CJK/拉丁同一口径）。
    pub(crate) fn caret_at(&self, offset: usize) -> Option<(f32, f32, f32)> {
        let first = self.runes.first()?;
        if offset <= first.start {
            return Some((first.x, first.y, first.h));
        }
        let mut prev = None;
        for r in &self.runes {
            if offset <= r.start {
                return Some((r.x, r.y, r.h));
            }
            if offset <= r.end {
                let ratio = (offset - r.start) as f32 / (r.end - r.start).max(1) as f32;
                return Some((r.x + r.w * ratio, r.y, r.h));
            }
            prev = Some(r);
        }
        prev.map(|r| (r.x + r.w, r.y, r.h))
    }

    /// 光标矩形的行高（空单元格兜底）。
    pub(crate) fn line_height(&self) -> f32 {
        self.runes.first().map_or(self.line_h, |r| r.h)
    }
}

impl TableLayout {
    /// 网格内物理坐标 → 文档绝对偏移。活动格按源码字形精确落点；
    /// 其余格（富文本）落到单元格内容起点。越界钳到首/末行、首/末列。
    pub fn hit(&self, x: f32, y: f32) -> usize {
        if self.cells.is_empty() || self.cols.is_empty() {
            return 0;
        }
        // 容器内表格整体右移 + 可读宽表左移：命中先把坐标换回网格原点。
        let x = (x + self.pan - self.x).max(0.0);
        let row = self
            .rows
            .iter()
            .position(|r| y < r.top + r.height)
            .unwrap_or(self.rows.len() - 1);
        let mut col = self.cols.len() - 1;
        let mut acc = 0.0;
        for (i, w) in self.cols.iter().enumerate() {
            if x < acc + w {
                col = i;
                break;
            }
            acc += w;
        }
        let Some(cell) = self.cells.get(row * self.cols.len() + col) else {
            return 0;
        };
        if let Some(map) = cell.caret_map.as_ref() {
            if let Some(rel) = map.offset_at(x - cell.x, y - cell.y) {
                return cell.doc_start + rel.min(map.len);
            }
        }
        cell.doc_start
    }
}
