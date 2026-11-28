//! 交互策略：按键到意图的翻译、编辑后的几何刷新编排、光标移动/命中/点选/
//! 拖选、剪贴板、菜单动作。只发意图与调几何，不做像素绘制。
//!
//! 按职责拆分：`keys` 按键翻译/分发与光标移动，`mouse` 命中与点选/拖选，
//! `wheel` 滚轮/平移与缩放，`table` 表格列宽拖动，`ime` 输入法，
//! `clipboard` 剪贴板与图片插入，`panels` 浮层与设置，`geometry` 几何编排。

mod clipboard;
mod geometry;
mod ime;
mod keys;
mod mouse;
mod panels;
mod table;
mod wheel;

#[allow(unused_imports)] // 保持 `crate::interaction::map_key*` 路径不变（测试与事件层共用）
pub(crate) use keys::{ctrl_punctuation, map_key, map_key_parts};
pub(crate) use wheel::ZOOM_WHEEL_PX;

use crate::app::App;
use crate::editor::Intent;
use crate::error::UiError;
use crate::i18n::{clip_error, t, tf, Key as I18nKey};
use crate::input::Action;
use std::time::Instant;
use veil_core::BlockId;

/// mermaid.live 打开结果的用户可见反馈；源码已在调用前复制，失败时给出手动恢复路径。
pub(crate) fn mermaid_live_open_notice(result: Result<(), UiError>) -> Option<String> {
    result.err().map(|e| {
        tf(
            I18nKey::NoticeMermaidLiveOpenFailed,
            &[&clip_error(&e.to_string())],
        )
    })
}

/// 空 mermaid 块判定：body trim 后为空，或所有非空行都以 `%%` 开头（纯注释块）。
/// 与 `view/layout.rs::fenced_subs` 的提示行判定保持同口径。
pub(crate) fn mermaid_body_is_empty(body: &str) -> bool {
    !body
        .lines()
        .map(str::trim)
        .any(|l| !l.is_empty() && !l.starts_with("%%"))
}

/// 解析脚注定义块首行 `[^id]: ` 的 id。
/// 为什么在这里重写一遍：`layout::footnote_def_prefix` 是排版私有实现，
/// 交互层只借它定位命中，不应把排版模块的内部约定变成公共 API。
/// 规则与 core `parse_footnote_def` 同口径（缩进 ≤3、字母数字/-/_、`]:`）。
pub(crate) fn footnote_def_id(text: &str) -> Option<&str> {
    let indent = text.len() - text.trim_start_matches([' ', '\t']).len();
    let bytes = text.as_bytes();
    if indent > 3 || bytes.get(indent) != Some(&b'[') || bytes.get(indent + 1) != Some(&b'^') {
        return None;
    }
    let start = indent + 2;
    let mut i = start;
    loop {
        let ch = text.get(i..)?.chars().next()?;
        if ch == ']' {
            break;
        }
        if !(ch.is_alphanumeric() || ch == '-' || ch == '_') {
            return None;
        }
        i += ch.len_utf8();
    }
    if i == start || bytes.get(i + 1) != Some(&b':') {
        return None;
    }
    Some(&text[start..i])
}

impl App {
    /// 编辑后统一入口：重建索引、视口跟随光标、请求重绘。
    /// 仅内容编辑重启自动保存静默期；纯光标移动不推迟落盘。
    pub(crate) fn after_edit(&mut self, dirty: Vec<BlockId>) {
        if !dirty.is_empty() {
            self.persist_state.persist.note_activity(Instant::now());
        }
        // 脏块重解析时 BlockId 新鲜分配，派生缓存按 id 即自动失配；
        // 旧 id 条目在 refresh_index 的 prune 中随块真值回收
        // 先按新块结构重建索引，ensure_* 才能只遍历索引（不再各自全量枚举）
        // 单脏块原位编辑走增量索引（只换该块 + 平移后缀区间），
        // 几何在下面 ensure 之后统一重算一次；其余编辑回退全量重建。
        self.refresh_index_for_edit(&dirty);
        if self.ui_state.outline.open {
            self.refresh_outline();
        }
        // 视口驱动：只排可见块；光标所在块可能已滚出视口，单独补齐
        self.ensure_layouts_visible();
        let caret_id = self.caret_block_index().map(|i| self.index.blocks[i].id);
        if let Some(id) = caret_id {
            self.ensure_block(id);
        }
        self.ensure_tables_visible();
        // 布局/表格已就绪：高度来源稳定后才累计 top；单块原位编辑只更新邻域。
        self.recompute_geometry_after_edit();
        self.scroll_to_caret();
        self.update_title(); // 脏标随编辑翻转

        // P0 探针：仅在确有脏块（真实编辑）时记录一次快照；关闭时零开销。
        if !dirty.is_empty() {
            let session = self.editor.session();
            crate::perf::edit(crate::perf::EditSnapshot {
                dirty_blocks: dirty.len(),
                total_blocks: session.block_count(),
                rescan_lines: session.last_rescan_lines(),
                undo_depth: session.undo_depth(),
            });
        }
        self.request_redraw();
    }
    /// 文档级动作执行：文档意图、视图移动、剪贴板、文件与菜单动作的唯一分支点。
    /// 入口统一关闭 chrome 菜单与右键菜单——任何 app 级动作都不应在模态覆盖层下执行。
    /// （点击路径先于 perform_action 手动 close，这里是兜底幂等，不冲突）
    pub(crate) fn perform_action(&mut self, action: Action) {
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        match action {
            Action::Doc(intent) => {
                self.window_state.goal_x = None; // 非垂直移动：重置目标列
                                                 // 行移动只置换行内容：块的行区间与块 id 均不变，而布局键不含内容指纹，
                                                 // 不换会话代次会命中旧布局（画面滞后到下一次编辑才刷新）。
                let line_move = matches!(intent, Intent::MoveLineUp | Intent::MoveLineDown);
                if let Some(dirty) = self.editor.apply(intent) {
                    if line_move {
                        self.input_state.revs.session += 1;
                    }
                    self.after_edit(dirty);
                }
            }
            // 垂直移动/扩选：保留 goal_x（连续上下不漂移）
            Action::MoveVertical(delta) => self.move_vertical(delta, false),
            Action::Page(dir) => self.page_vertical(dir),
            Action::SelectVertical(delta) => self.move_vertical(delta, true),
            Action::MoveLineStart => self.move_line_edge(true, false),
            Action::MoveLineEnd => self.move_line_edge(false, false),
            Action::SelectLineStart => self.move_line_edge(true, true),
            Action::SelectLineEnd => self.move_line_edge(false, true),
            Action::Copy => self.copy_selection(),
            Action::CopyCodeBlock => self.copy_code_block_at_caret(),
            Action::Cut => self.cut_selection(),
            Action::Paste => self.paste_clipboard(),
            Action::Save => self.save_now(),
            Action::SaveAs => self.save_as(),
            Action::Open => self.open_via_dialog(),
            Action::New => self.new_draft(),
            Action::NewWindow => self.window_state.new_window_requested = true,
            Action::QuickOpen => self.toggle_quick(),
            Action::CommandPalette => self.toggle_command_palette(),
            Action::CloseMenu => self.close_top_panel(),
            Action::OpenOutline => self.toggle_outline(),
            Action::OpenSourceMode => self.toggle_source_mode(),
            Action::Export => self.export_now(),
            Action::ExportPdf => self.export_pdf(),
            Action::Print => self.print_document(),
            Action::VersionHistory => self.toggle_history(),
            Action::Find => self.toggle_search(),
            Action::Replace => self.toggle_replace(),
            Action::InsertImage => self.insert_image_via_dialog(),
            Action::ZoomIn => self.zoom_step(1),
            Action::ZoomOut => self.zoom_step(-1),
            Action::ZoomReset => self.zoom_reset(),
            Action::ToggleFullscreen => self.toggle_fullscreen(),
            Action::OpenSettings => self.open_settings(),
        }
    }
    /// 全屏切换（3c-3）：F11 / 视图菜单；无边框全屏（Borderless，保留任务栏快速切出）。
    /// Esc 不退出全屏（Esc 只关菜单——避免与「关掉手上面板」的肌肉记忆冲突）。
    /// 窗口尺寸随系统 Resized 事件变化，重排/滚动钳位走既有路径，此处只翻转状态。
    pub(crate) fn toggle_fullscreen(&mut self) {
        let Some(w) = &self.window_state.window else {
            return; // headless / 窗口未创建：无操作
        };
        let on = !self.window_state.fullscreen;
        w.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
        self.window_state.fullscreen = on;
        self.ui_state.chrome.notice = if on {
            t(I18nKey::NoticeFullscreenOn)
        } else {
            t(I18nKey::NoticeFullscreenOff)
        }
        .into();
        self.request_redraw();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mermaid_live_open_success_has_no_error_notice() {
        assert_eq!(mermaid_live_open_notice(Ok(())), None);
    }

    #[test]
    fn mermaid_live_open_failure_explains_manual_recovery() {
        let notice = mermaid_live_open_notice(Err(UiError::stub("浏览器不可用\n详细堆栈")))
            .expect("打开失败必须产生用户可见提示");
        assert!(notice.contains("无法打开 mermaid.live：浏览器不可用"));
        assert!(notice.contains("Mermaid 源码已复制"));
        assert!(notice.contains("手动打开 https://mermaid.live/ 并粘贴源码"));
        assert!(!notice.contains("详细堆栈"), "状态栏只显示首行错误");
    }
}
