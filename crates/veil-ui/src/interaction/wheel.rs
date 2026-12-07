//! 滚轮/捏合：正文滚动、Shift 横向平移表格、缩放累积与步进。

use crate::app::App;
use crate::chrome;
use crate::geometry::Rect;
use crate::i18n::{tf, Key as I18nKey};
use crate::view::{history, outline, quick_open};

/// 用户缩放一档对应的滚轮/捏合像素量（3c-2）：LineDelta 一格折算此值，
/// 高精度触控板（PixelDelta，Windows 捏合手势）按累积量满一档触发一次步进。
pub(crate) const ZOOM_WHEEL_PX: f32 = 50.0;
/// 用户缩放步进与量化的最小单位：加减法保证 ±档可精确往返 1.0。
const ZOOM_STEP: f32 = 0.1;
const ZOOM_MIN: f32 = 0.5;
const ZOOM_MAX: f32 = 3.0;

impl App {
    // ── 用户缩放（3c-2）：effective scale = DPI × user_zoom ──────────────────

    /// 滚轮/捏合增量入口（像素）：累积满一档阈值触发一次步进，余量保留
    /// （高精度触控板一次捏合是数十个小增量事件，逐事件步进会过度敏感）。
    pub(crate) fn zoom_by(&mut self, px: f32) {
        self.input_state.zoom_accum += px;
        while self.input_state.zoom_accum >= ZOOM_WHEEL_PX {
            self.input_state.zoom_accum -= ZOOM_WHEEL_PX;
            self.zoom_step(1);
        }
        while self.input_state.zoom_accum <= -ZOOM_WHEEL_PX {
            self.input_state.zoom_accum += ZOOM_WHEEL_PX;
            self.zoom_step(-1);
        }
    }

    /// 缩放一档（+1 放大 / -1 缩小）。
    pub(crate) fn zoom_step(&mut self, dir: i32) {
        let z = self.input_state.user_zoom + ZOOM_STEP * dir as f32;
        self.set_user_zoom(z);
    }

    /// 还原 100%（Ctrl+0 / 视图菜单）。
    pub(crate) fn zoom_reset(&mut self) {
        self.set_user_zoom(1.0);
    }

    /// 设置用户缩放因子：0.1 量化 + [0.5, 3.0] 钳位；有效缩放 = DPI × 用户因子。
    /// base_key 含 scale 量化值 → 布局/光栅/表格整体失配自然重排；
    /// chrome 标签按旧 scale 光栅化，与 ScaleFactorChanged 同路显式作废。
    pub(crate) fn set_user_zoom(&mut self, zoom: f32) {
        if self.window_state.print.is_some() {
            return; // 打印页帧语义独占 scale（模态同步流程，防御性拒绝）
        }
        let zoom = ((zoom * 10.0).round() / 10.0).clamp(ZOOM_MIN, ZOOM_MAX);
        if zoom == self.input_state.user_zoom {
            return;
        }
        self.input_state.user_zoom = zoom;
        self.input_state.scale = self.input_state.dpi_scale * zoom;
        self.ui_state.chrome.clear_label_cache();
        self.refresh_index();
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        // 文档高度随缩放变化：滚动位置可能越出新的最大滚动量，钳位
        let max = chrome::max_scroll(self.viewport(), self.doc_height());
        self.window_state.goal_y = self.window_state.goal_y.clamp(0.0, max);
        self.window_state.scroll_y = self.window_state.goal_y;
        self.set_ime_area();
        self.ui_state.chrome.notice = tf(
            I18nKey::NoticeZoom,
            &[&((zoom * 100.0).round() as u32).to_string()],
        );
        crate::app::record_diag("zoom", format!("{}%", (zoom * 100.0).round() as u32));
        self.request_redraw();
    }
    /// 滚轮：右键菜单打开时吞掉（瞬态菜单不滚动正文）；快速打开浮层内滚动候选，
    /// 指针在大纲面板内时滚动面板，否则滚动正文。
    pub(crate) fn on_wheel(&mut self, d: f32) {
        // 设置模态滚动的是字段区，不是背景正文（DEF-T07-E1-001）。
        if self.ui_state.settings.is_some() {
            let layout = self.settings_layout();
            if let Some(s) = self.ui_state.settings.as_mut() {
                let step = if d > 0.0 { -1 } else { 1 };
                if s.form.font_picker.is_some() {
                    // 字体弹层打开时滚轮滚候选列表，不滚字段区。
                    let rows = crate::view::settings::font_picker_geom(&layout, &s.form)
                        .map_or(6, |g| g.rows);
                    s.form.font_picker_scroll(step, rows);
                } else {
                    s.state.scroll(step, layout.max_scroll);
                }
            }
            self.request_redraw();
            return;
        }
        if self.ui_state.modal.is_some() {
            return; // 模态优先：遮罩下不滚动正文
        }
        if self.ui_state.ctx.open {
            return;
        }
        // 主菜单打开：滚轮只滚菜单（高 DPI/矮窗口下可滚动），不滚背后的正文。
        if let Some(open) = self.ui_state.chrome.open {
            let recent = self.recent_labels();
            let (win_w, win_h) = self.win_size();
            let max = chrome::popup_max_scroll(
                open,
                self.input_state.scale,
                &recent,
                win_w as f32,
                win_h as f32,
            );
            if max > 0.0 {
                let step = d * crate::theme::surface::row_height(self.input_state.scale) * 3.0;
                self.ui_state.chrome.popup_scroll =
                    (self.ui_state.chrome.popup_scroll - step).clamp(0.0, max);
            }
            self.request_redraw();
            return;
        }
        if self.ui_state.quick.open {
            let n = self.ui_state.quick.filtered.len();
            let max = n.saturating_sub(quick_open::MAX_VISIBLE);
            let step = if d > 0.0 { -3 } else { 3 };
            let top = (self.ui_state.quick.top as i32 + step).clamp(0, max as i32) as usize;
            if top != self.ui_state.quick.top {
                self.ui_state.quick.top = top;
                self.request_redraw();
            }
            return;
        }
        if let Some(panel) = self.outline_rect() {
            let (x, y) = (
                self.input_state.mouse.x as f32,
                self.input_state.mouse.y as f32,
            );
            if x >= panel.x && x < panel.x + panel.w && y >= panel.y && y < panel.y + panel.h {
                let max = outline::max_scroll(
                    panel,
                    self.ui_state.outline.entries.len(),
                    self.input_state.scale,
                );
                self.ui_state.outline.scroll = (self.ui_state.outline.scroll - d).clamp(0.0, max);
                self.request_redraw();
                return;
            }
        }
        if self.ui_state.history.open {
            let panel = history::panel_rect(
                Rect {
                    x: self.viewport().x,
                    y: self.viewport().y,
                    w: self.viewport().w,
                    h: self.viewport().h,
                },
                self.input_state.scale,
            );
            let (x, y) = (
                self.input_state.mouse.x as f32,
                self.input_state.mouse.y as f32,
            );
            if x >= panel.x && x < panel.x + panel.w && y >= panel.y && y < panel.y + panel.h {
                let max = history::max_scroll(
                    panel,
                    self.ui_state.history.entries.len(),
                    self.input_state.scale,
                );
                self.ui_state.history.scroll = (self.ui_state.history.scroll - d).clamp(0.0, max);
                self.request_redraw();
                return;
            }
        }
        // Shift+滚轮：指针位于溢出表格上时横向平移该表（不改光标、不滚正文）。
        // 表格不需要平移时交回正文滚动（返回 false）。
        if self.input_state.mods.shift && self.try_pan_table(-d) {
            self.set_ime_area();
            return;
        }
        let vp = self.viewport();
        // 正文滚动：光标位置不变，但用户已开始操作文档，隐藏半周期应被打断。
        self.note_caret_activity();
        let max = chrome::max_scroll(vp, self.doc_height());
        // 瞬时滚动：写入目标后立即同步，无需动画插值。
        self.window_state.goal_y = (self.window_state.goal_y - d).clamp(0.0, max);
        self.window_state.scroll_y = self.window_state.goal_y;
        self.set_ime_area();
        self.request_redraw();
    }
}
