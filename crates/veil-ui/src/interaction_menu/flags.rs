//! 菜单可用性标志与最近文件标签。

use crate::app::App;
use crate::chrome;
use crate::i18n::{t, Key as I18nKey};

impl App {
    /// 最近文件菜单标签（0b）：文件名优先，无文件名回退全路径。
    /// 布局/命中/分发共用（chrome::menu_rows 的 recent 入参），保证三者一致。
    pub(crate) fn recent_labels(&self) -> Vec<String> {
        self.persist_state
            .recent
            .iter()
            // 与状态栏/标题/notice 同一套 `文件名 · 父目录` 标签：
            // 不同目录下的同名文件中可区分，也避免完整路径挤爆菜单宽度。
            .map(|p| crate::chrome::path_label(Some(p.as_path())))
            .collect()
    }
    /// 菜单开关项与可用性标志的唯一构造点：绘制与命中/执行共用，避免两处漂移。
    pub(crate) fn menu_flags(&self) -> chrome::MenuFlags {
        chrome::MenuFlags {
            fullscreen: self.window_state.fullscreen,
            focus: self.ui_state.writing.focus,
            typewriter: self.ui_state.writing.typewriter,
            source: self.source_mode(),
            allow_remote_images: self.config.allow_remote_images,
            can_save: self.editor.is_dirty() || self.doc.path.is_none(),
            can_export: self.editor.session().text_len() > 0,
            can_undo: self.editor.session().undo_depth() > 0,
            can_redo: self.editor.session().redo_depth() > 0,
            can_copy_code: self.code_block_at_caret().is_some(),
        }
    }
    /// 导出/打印的统一入口守卫：菜单、快捷键、模态重试与任何命令分发都必须
    /// 先经过这里，空文档时与菜单禁用态一致地 no-op 并给出提示。
    pub(crate) fn output_allowed(&mut self) -> bool {
        if self.menu_flags().can_export {
            return true;
        }
        self.ui_state
            .chrome
            .notify_error(t(I18nKey::NoticeOutputEmptyDocument));
        self.request_redraw();
        false
    }
}
