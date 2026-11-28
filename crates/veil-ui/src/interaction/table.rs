//! 表格交互：列宽拖动会话（纯视图态，不改文档）。

use crate::app::App;
use veil_core::BlockKind;

impl App {
    /// 表格列宽拖动（B2）：在表格内部列分隔线 ±4px 内按下 → 进入拖动会话。
    /// 纯视图态：不修改文档字节、不进入撤销栈；覆盖按块 id 保存。
    pub(crate) fn try_start_col_drag(&mut self) -> bool {
        let vp = self.viewport();
        let scale = self.input_state.scale;
        let x = self.input_state.mouse.x as f32 - self.content_x();
        let y = self.input_state.mouse.y as f32 - vp.y + self.window_state.scroll_y;
        if x < 0.0 || y < 0.0 {
            return false;
        }
        let (id, kind, top) = {
            let Some(g) = self.index.blocks.iter().rev().find(|g| g.top <= y) else {
                return false;
            };
            (g.id, g.kind.clone(), g.top)
        };
        if !matches!(kind, BlockKind::Table) {
            return false;
        }
        self.ensure_block(id);
        let Some(t) = self.cache.tables.get(&id) else {
            return false;
        };
        // 容器内表格：列边界相对网格原点，命中前扣除缩进；宽表再抵消平移量。
        let lx = x + t.pan - t.x;
        let ly = y - top;
        if ly > t.height || t.cols.len() < 2 {
            return false;
        }
        let tol = 4.0 * scale;
        let mut acc = 0.0f32;
        let mut hit = None;
        for (i, cw) in t.cols.iter().enumerate() {
            acc += *cw;
            // 仅内部边界可拖（最右边界是表宽，等价于整体缩放，不在本项范围）
            if i + 1 < t.cols.len() && (lx - acc).abs() <= tol {
                hit = Some((i, *cw));
                break;
            }
        }
        let Some((col, base_w)) = hit else {
            return false;
        };
        let cols = t.cols.clone();
        self.ui_state.tables.widths.entry(id).or_insert(cols);
        self.ui_state.tables.drag = Some((id, col, lx, base_w));
        true
    }
    /// 拖动中：按鼠标位移更新目标列宽（下限 40 逻辑 px），并请求重绘。
    pub(crate) fn drag_col_to(&mut self) {
        let Some((id, col, x0, base_w)) = self.ui_state.tables.drag else {
            return;
        };
        let x = self.input_state.mouse.x as f32 - self.content_x();
        let min = crate::view::table::MIN_COL_WIDTH * self.input_state.scale;
        // 网格坐标 = 视口 x - 缩进 + 可读宽表平移量（与绘制/命中同口径）。
        let (indent, pan) = self
            .cache
            .tables
            .get(&id)
            .map_or((0.0, 0.0), |m| (m.value.x, m.value.pan));
        let x = x - indent + pan;
        let w = (base_w + (x - x0)).max(min);
        if let Some(ws) = self.ui_state.tables.widths.get_mut(&id) {
            if let Some(slot) = ws.get_mut(col) {
                *slot = w;
            }
        }
        self.request_redraw();
    }
    /// 松开左键：结束列宽拖动会话（覆盖保留）。
    pub(crate) fn end_col_drag(&mut self) -> bool {
        self.ui_state.tables.drag.take().is_some()
    }
}
