//! 剪贴板与代码块复制。

use crate::app::App;
use crate::i18n::{t, Key as I18nKey};
use veil_core::{BlockId, BlockKind};

impl App {
    pub(crate) fn copy_selection(&mut self) {
        if let Some(t) = self.editor.copy() {
            self.ports.clipboard.set(&t);
        }
    }
    /// 复制某围栏代码块的源码（不含围栏行与语言标记）。
    /// 纯剪贴板/视图动作：不写文档、不开撤销步、不置脏。
    pub(crate) fn copy_code_block(&mut self, id: BlockId) {
        let Some((_, body)) = self.editor.session().fenced_code_source(id) else {
            return;
        };
        self.ports.clipboard.set(&body);
        // 就地成功反馈：该块按钮暂时显示「已复制」（鼠标移开或提示消退后复原）。
        self.window_state.code_copied = Some(id);
        self.ui_state.chrome.notice = t(I18nKey::NoticeCodeCopied).into();
        self.request_redraw();
    }
    /// 光标所在的围栏代码块（含 Mermaid）：键盘复制、菜单可用性与执行共用同一判据，
    /// 保证「菜单可点」等价于「复制会成功」，不出现置灰与静默失败各说各话。
    pub(crate) fn code_block_at_caret(&self) -> Option<BlockId> {
        let off = self.editor.caret();
        self.index
            .blocks
            .iter()
            .find(|g| {
                g.range.start <= off
                    && off <= g.range.end
                    && matches!(&g.kind, BlockKind::FencedCode(_))
            })
            .map(|g| g.id)
    }
    /// 键盘路径（Ctrl+Shift+C）：复制光标所在围栏代码块；不在代码块内时给出提示。
    pub(crate) fn copy_code_block_at_caret(&mut self) {
        match self.code_block_at_caret() {
            Some(id) => self.copy_code_block(id),
            None => {
                self.ui_state
                    .chrome
                    .notify_error(t(I18nKey::NoticeCodeBlockRequired));
                self.request_redraw();
            }
        }
    }
    /// 左键命中代码块复制按钮：返回块 id（先按 y 粗筛，避免对全部块求几何）。
    pub(crate) fn code_copy_hit(&self) -> Option<BlockId> {
        let (mx, my) = (
            self.input_state.mouse.x as f32,
            self.input_state.mouse.y as f32,
        );
        let vp = self.viewport();
        self.index.blocks.iter().find_map(|g| {
            if !matches!(&g.kind, BlockKind::FencedCode(_)) {
                return None;
            }
            let line_h = self.engine.doc_line_height() * self.input_state.scale;
            let top = vp.y + g.top - self.window_state.scroll_y;
            if my < top || my >= top + line_h {
                return None;
            }
            let h = self.code_header_layout(g)?;
            h.button.contains(mx, my).then_some(g.id)
        })
    }
    /// 代码块复制按钮点击：消费点击，避免落到光标/选区路径。
    pub(crate) fn try_copy_code_block(&mut self) -> bool {
        let Some(id) = self.code_copy_hit() else {
            return false;
        };
        self.copy_code_block(id);
        true
    }
    /// 右键命中的普通围栏代码块（mermaid 有专用菜单，不归此路径）。
    pub(super) fn plain_code_block_at(&self, off: usize) -> Option<BlockId> {
        self.index
            .blocks
            .iter()
            .find(|g| {
                g.range.start <= off
                    && off <= g.range.end
                    && matches!(
                        &g.kind,
                        BlockKind::FencedCode(l)
                            if !l.as_deref().is_some_and(|l| l.eq_ignore_ascii_case("mermaid"))
                    )
            })
            .map(|g| g.id)
    }
    pub(crate) fn cut_selection(&mut self) {
        if let Some((t, dirty)) = self.editor.cut() {
            self.ports.clipboard.set(&t);
            self.window_state.goal_x = None;
            self.after_edit(dirty);
        }
    }
}
