use super::*;

impl App {
    /// 窗口标题：路径派生，用文件名而非完整路径（所有专业编辑器惯例）。
    /// 脏标 `*` 前置与冲突提示后缀是 chrome UI 落地前的最小可见载体。
    /// 脏标必须前置：标题栏从右侧截断时末尾标记会被吃掉。
    pub(crate) fn title_text(&self) -> String {
        let base = match &self.doc.path {
            Some(p) => tf(
                Key::WindowTitle,
                &[p.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(t(Key::UntitledDraft))],
            ),
            None => t(Key::AppTitle).to_string(),
        };
        let mut title = base;
        if self.editor.is_dirty() {
            title.insert_str(0, t(Key::TitleDirtyPrefix));
        }
        match self.external_state() {
            ExternalState::None => {}
            ExternalState::Changed => title.push_str(t(Key::TitleExternalChanged)),
            ExternalState::BackedUp => title.push_str(t(Key::TitleExternalBackedUp)),
            ExternalState::Missing => title.push_str(t(Key::TitleExternalMissing)),
        }
        title
    }

    pub(crate) fn update_title(&mut self) {
        let title = self.title_text();
        if self.window_state.last_title.as_deref() == Some(title.as_str()) {
            return; // 逐键 SetWindowText 会引入同步窗口消息开销，标题未变则跳过
        }
        if let Some(w) = &self.window_state.window {
            w.set_title(&title);
        }
        self.window_state.last_title = Some(title);
    }
}
