//! IME 组合串提交/取消与落点分流。

use crate::app::App;
use crate::input::Key;
use crate::mode::{Mode, TextSink};

impl App {
    /// IME 组合串：唯一存储在 `Editor`，落点由 `TextSink` 决定绘制位置
    /// （文档行内 / 查找栏）。组合期按键由 `route` 让给 IME。
    pub(crate) fn ime_preedit(&mut self, text: String, cursor: Option<(usize, usize)>) {
        if self.ui_state.modal.is_some()
            || self.ui_state.settings.is_some()
            || self.ui_state.image_preview.is_some()
            || matches!(self.mode(), Mode::Menu | Mode::History)
        {
            // 模态/设置/图片预览独占输入；菜单/只读预览不挂组合串（避免切走后残留下划线）。
            self.editor.clear_preedit();
            return;
        }
        self.editor.set_preedit(text, cursor);
        self.request_redraw();
    }
    /// IME 提交：按落点分流——模态转键盘助记符，菜单吞掉，查找栏进查询串，否则进文档。
    pub(crate) fn ime_commit(&mut self, text: String) {
        // 图片预览不接收文本：吞掉上屏，避免写到预览背后的正文。
        if self.ui_state.image_preview.is_some() {
            self.editor.clear_preedit();
            return;
        }
        // Windows 下普通字母也可能经 IME Commit 到达（例如中文输入法处于英文模式）。
        // 模态/设置独占输入：必须复用它们自己的键盘路由，不能绕过直接写正文。
        if self.ui_state.modal.is_some() || self.ui_state.settings.is_some() {
            self.editor.clear_preedit();
            if !text.is_empty() {
                self.route_key(Key::Text(text));
            }
            return;
        }
        match self.text_sink() {
            TextSink::Quick => {
                self.editor.clear_preedit();
                self.quick_input(&text);
            }
            TextSink::Query => {
                self.editor.clear_preedit();
                self.search_input(&text);
            }
            TextSink::Doc => {
                if matches!(self.mode(), Mode::Menu | Mode::History) {
                    // 菜单/版本历史：吞掉输入，预览保持只读；组合态一并收掉。
                    self.editor.clear_preedit();
                    return;
                }
                // IME 提交同样属于输入活跃：候选框落字后光标不应继续藏着。
                self.note_caret_activity();
                let dirty = self.editor.commit_ime(text);
                self.after_edit(dirty);
                self.set_ime_area();
            }
        }
    }
    pub(crate) fn ime_disabled(&mut self) {
        self.editor.clear_preedit();
    }
}
