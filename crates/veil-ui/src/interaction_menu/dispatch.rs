//! 菜单/右键动作分发。

use crate::app::{App, ImagePreview};
use crate::chrome::{self, MenuAction};
use crate::editor::Intent;
use crate::i18n::{clip_error, t, tf, Key as I18nKey};
use crate::input::Action;
use crate::interaction::mermaid_live_open_notice;
use crate::paint::{
    table_cell_start, table_delete_column, table_delete_row, table_insert_column, table_insert_row,
    table_set_align,
};
use crate::theme::ThemeMode;
use crate::view::ctx_menu::{self, CtxAction};
use veil_core::{BlockKind, CellAlign, Range};

impl App {
    /// 打开最近文件（0b）：复用 open_path（脏文档拒绝；下标越界静默忽略）。
    pub(crate) fn open_recent(&mut self, i: usize) {
        let Some(path) = self.persist_state.recent.get(i).cloned() else {
            return;
        };
        self.open_path(path);
    }
    /// 菜单键盘导航（C1）：移动选中项。右键菜单优先；无选中时 ↓ 选首项、↑ 选末项，
    /// 有选中时钳位在 `[0, n-1]`。高亮复用绘制既有的 `ctx.hover` / `chrome.hover_item`。
    pub(crate) fn menu_move(&mut self, d: i32) {
        if self.ui_state.ctx.open {
            // 可停靠项：跳过分隔线与只读提示
            let nav: Vec<usize> = self
                .ui_state
                .ctx
                .items()
                .iter()
                .enumerate()
                .filter(|(_, (_, a))| ctx_menu::action_enabled(*a))
                .map(|(i, _)| i)
                .collect();
            if nav.is_empty() {
                return;
            }
            let i = match self
                .ui_state
                .ctx
                .hover
                .and_then(|h| nav.iter().position(|&r| r == h))
            {
                Some(p) => (p as i32 + d).clamp(0, nav.len() as i32 - 1) as usize,
                None if d < 0 => nav.len() - 1,
                None => 0,
            };
            self.ui_state.ctx.hover = Some(nav[i]);
            self.request_redraw();
            return;
        }
        let Some(open) = self.ui_state.chrome.open else {
            return;
        };
        let recent = self.recent_labels();
        let rows = chrome::menu_rows(open, &recent);
        let (win_w, win_h) = self.win_size();
        let popup = chrome::popup_layout_bounded(
            open,
            self.input_state.scale,
            &recent,
            win_w as f32,
            win_h as f32,
            self.ui_state.chrome.popup_scroll,
        );
        // 可停靠项：跳过分隔线与禁用项（二者无命中反馈、不可执行）；
        // 屏幕外但可滚动到的项仍参与导航。
        let flags = self.menu_flags();
        let nav: Vec<usize> = popup
            .items
            .iter()
            .map(|(i, _, _, _, _)| *i)
            .filter(|&i| {
                rows.get(i)
                    .map(|(_, _, a)| chrome::action_enabled(*a, flags))
                    .unwrap_or(false)
            })
            .collect();
        if nav.is_empty() {
            return;
        }
        // 只认当前菜单的选中项：切换菜单后残留的旧下标不得参与移动
        let current = self
            .ui_state
            .chrome
            .hover_item
            .filter(|(m, _)| *m == open)
            .and_then(|(_, i)| nav.iter().position(|&r| r == i));
        let i = match current {
            Some(p) => (p as i32 + d).clamp(0, nav.len() as i32 - 1) as usize,
            None if d < 0 => nav.len() - 1,
            None => 0,
        };
        let chosen = nav[i];
        // 键盘可达：选中项滚出卡片时同步滚动，保证上/下键永远能看到当前项。
        if let Some((_, _, iy, _, ih)) = popup.items.iter().find(|(idx, _, _, _, _)| *idx == chosen)
        {
            let mut s = popup.scroll;
            if *iy < popup.y {
                s -= popup.y - *iy;
            } else if *iy + *ih > popup.y + popup.h {
                s += (*iy + *ih) - (popup.y + popup.h);
            }
            self.ui_state.chrome.popup_scroll = s.clamp(0.0, popup.max_scroll);
        }
        self.ui_state.chrome.hover_item = Some((open, chosen));
        self.request_redraw();
    }
    /// 主菜单左右切换（Left/Right）：右键菜单打开时不切换主菜单。
    /// 循环取模，切换后清空旧菜单的选中项，只保留悬停高亮。
    pub(crate) fn menu_switch(&mut self, d: i32) {
        if self.ui_state.ctx.open {
            return;
        }
        let Some(open) = self.ui_state.chrome.open else {
            return;
        };
        let next = (open as i32 + d).rem_euclid(chrome::MENUS.len() as i32) as usize;
        self.ui_state.chrome.open = Some(next);
        self.ui_state.chrome.hover_item = None;
        self.ui_state.chrome.hover_menu = Some(next);
        self.ui_state.chrome.popup_scroll = 0.0;
        self.request_redraw();
    }
    /// 菜单键盘执行（C1）：只执行有选中项的动作；无选中时不做任何事（不误编辑文档）。
    pub(crate) fn menu_accept(&mut self) {
        if self.ui_state.ctx.open {
            let Some(i) = self.ui_state.ctx.hover else {
                return;
            };
            if let Some(action) = self.ui_state.ctx.action(i) {
                if ctx_menu::action_enabled(action) {
                    self.ctx_exec(action);
                }
            }
            self.ui_state.ctx.close();
            self.request_redraw();
            return;
        }
        let Some(open) = self.ui_state.chrome.open else {
            return;
        };
        let Some((menu, item)) = self.ui_state.chrome.hover_item else {
            return;
        };
        if menu != open {
            return;
        }
        let recent = self.recent_labels();
        let Some(action) = chrome::action_at(open, item, &recent) else {
            return;
        };
        if !chrome::action_enabled(action, self.menu_flags()) {
            return; // 禁用项：回车无效果，菜单保持打开
        }
        self.ui_state.chrome.close();
        self.request_redraw();
        self.perform_menu(action);
    }
    /// 执行菜单动作。返回 true = 退出应用（现由模态结论写 exit_requested，恒为 false）。
    pub(crate) fn perform_menu(&mut self, action: MenuAction) -> bool {
        match action {
            MenuAction::New => self.new_draft(),
            MenuAction::NewWindow => self.window_state.new_window_requested = true,
            MenuAction::Open => self.open_via_dialog(),
            MenuAction::Save => self.save_now(),
            MenuAction::SaveAs => self.save_as(),
            MenuAction::Export => self.export_now(),
            MenuAction::ExportPdf => self.export_pdf(),
            MenuAction::Print => self.print_document(),
            MenuAction::VersionHistory => self.toggle_history(),
            MenuAction::Undo => {
                if let Some(dirty) = self.editor.apply(Intent::Undo) {
                    self.window_state.goal_x = None;
                    self.after_edit(dirty);
                }
            }
            MenuAction::Redo => {
                if let Some(dirty) = self.editor.apply(Intent::Redo) {
                    self.window_state.goal_x = None;
                    self.after_edit(dirty);
                }
            }
            MenuAction::Cut => self.cut_selection(),
            MenuAction::Copy => self.copy_selection(),
            MenuAction::Paste => self.paste_clipboard(),
            MenuAction::SelectAll => self.perform_action(Action::Doc(Intent::SelectAll)),
            MenuAction::ThemeSystem => self.set_theme_mode(ThemeMode::System),
            MenuAction::ThemeLight => self.set_theme_mode(ThemeMode::Light),
            MenuAction::ThemeDark => self.set_theme_mode(ThemeMode::Dark),
            MenuAction::ToggleFocus => self.toggle_focus(),
            MenuAction::ToggleTypewriter => self.toggle_typewriter(),
            MenuAction::ToggleSourceMode => self.toggle_source_mode(),
            MenuAction::ToggleRemoteImages => self.toggle_remote_images(),
            MenuAction::DocumentStats => {
                // 契约 §十一 第 7 条：退场态下统计必须能从菜单取得。
                let caret = self.editor.caret();
                let (line, col) = self.editor.session().line_col(caret).unwrap_or((1, 1));
                let text = crate::chrome::status_stats(self.ui_state.writing.words, line, col);
                self.ui_state
                    .chrome
                    .notify(text, crate::chrome::NoticeKind::Info);
            }
            MenuAction::ZoomIn => self.zoom_step(1),
            MenuAction::ZoomOut => self.zoom_step(-1),
            MenuAction::ZoomReset => self.zoom_reset(),
            MenuAction::ToggleFullscreen => self.toggle_fullscreen(),
            MenuAction::ToggleOutline => self.toggle_outline(),
            MenuAction::Find => self.toggle_search(),
            MenuAction::Replace => self.toggle_replace(),
            MenuAction::InsertImage => self.insert_image_via_dialog(),
            MenuAction::ToggleBold => self.perform_action(Action::Doc(Intent::ToggleWrap("**"))),
            MenuAction::ToggleItalic => self.perform_action(Action::Doc(Intent::ToggleWrap("*"))),
            MenuAction::InsertLink => self.perform_action(Action::Doc(Intent::InsertLink)),
            MenuAction::CopyCodeBlock => self.copy_code_block_at_caret(),
            MenuAction::OpenRecent(i) => self.open_recent(i),
            MenuAction::QuickOpen => self.toggle_quick(),
            MenuAction::Separator => {}
            MenuAction::Quit => self.confirm_close(),
            MenuAction::Settings => self.open_settings(),
            MenuAction::About => self.show_about_modal(),
            MenuAction::ExportDiagnostics => self.export_diagnostics(),
            MenuAction::CheckUpdate => self.check_update(),
        }
        self.request_redraw();
        false
    }
    /// 执行右键菜单动作（菜单随后由调用方关闭；CopyLink 载荷读自 ctx.link）。
    pub(crate) fn ctx_exec(&mut self, action: CtxAction) {
        match action {
            CtxAction::Separator => {}
            CtxAction::Cut => self.cut_selection(),
            CtxAction::Copy => self.copy_selection(),
            CtxAction::CopyCodeBlock => {
                if let Some(id) = self.ui_state.ctx.code_id {
                    self.copy_code_block(id);
                }
            }
            CtxAction::Paste => self.paste_clipboard(),
            CtxAction::SelectAll => self.perform_action(Action::Doc(Intent::SelectAll)),
            // 与主菜单「加粗/斜体/链接」同一 Intent，不重复实现格式化逻辑。
            CtxAction::ToggleBold => self.perform_action(Action::Doc(Intent::ToggleWrap("**"))),
            CtxAction::ToggleItalic => self.perform_action(Action::Doc(Intent::ToggleWrap("*"))),
            CtxAction::InsertLink => self.perform_action(Action::Doc(Intent::InsertLink)),
            CtxAction::CopyLink => {
                if let Some(u) = self.ui_state.ctx.link.clone() {
                    // 复制出去的是可直接使用的目标：`www.` 补全协议；
                    // 非白名单 scheme 与打开同口径拒绝，不把危险地址带出程序。
                    let target = crate::normalize_link_url(&u);
                    if veil_core::link_url_is_safe(&target) {
                        self.ports.clipboard.set(&target);
                    } else {
                        self.ui_state
                            .chrome
                            .notify_error(tf(I18nKey::NoticeLinkUnsupported, &[&target]));
                        self.request_redraw();
                    }
                }
            }
            CtxAction::OpenLink => {
                if let Some(u) = self.ui_state.ctx.link.clone() {
                    self.open_link(&u);
                }
            }
            CtxAction::InsertImage => self.insert_image_via_dialog(),
            CtxAction::TableInsertRowAbove
            | CtxAction::TableInsertRowBelow
            | CtxAction::TableDeleteRow
            | CtxAction::TableInsertColumnLeft
            | CtxAction::TableInsertColumnRight
            | CtxAction::TableDeleteColumn
            | CtxAction::TableAlignLeft
            | CtxAction::TableAlignCenter
            | CtxAction::TableAlignRight => self.apply_table_action(action),
            // Mermaid：预览 / 复制源码（读 ctx.mermaid_body）
            CtxAction::MermaidPreview | CtxAction::MermaidCopySource => {
                let Some(body) = self.ui_state.ctx.mermaid_body.clone() else {
                    return;
                };
                // 「在 mermaid.live 打开」是显式外部动作：只复制源码并交系统浏览器
                // 打开站点首页，URL 不携带源码；产品自身不上传、不抓取。
                self.ports.clipboard.set(&body);
                if action == CtxAction::MermaidPreview {
                    let result = self.ports.url_opener.open_url("https://mermaid.live/");
                    if let Some(notice) = mermaid_live_open_notice(result) {
                        self.ui_state.chrome.notify_error(notice);
                        self.request_redraw();
                    }
                }
            }
            // Mermaid 手动预览/快照只走进程内本地渲染，不改写活源码。
            CtxAction::MermaidPreviewImage | CtxAction::MermaidInsertImage => {
                let Some(body) = self.ui_state.ctx.mermaid_body.clone() else {
                    return;
                };
                let insert = matches!(action, CtxAction::MermaidInsertImage);
                let dark = self.input_state.theme.dark;
                let title = veil_core::detect_type(&body)
                    .unwrap_or("mermaid")
                    .to_string();
                let source_hash = crate::app::content_hash(body.as_bytes());
                let occurrence = self.ui_state.ctx.mermaid_occurrence;

                let label = format!(
                    "mermaid-manual:{:016x}",
                    crate::app::content_hash(format!("{body}\0{dark}").as_bytes())
                );
                match self
                    .ports
                    .mermaid
                    .render_blocking(label.clone(), body, dark)
                {
                    Ok(rendered) => {
                        let img = crate::image::ImageData {
                            pixels: rendered.data,
                            width: rendered.width,
                            height: rendered.height,
                        };
                        if insert {
                            self.insert_mermaid_snapshot(&img, source_hash, occurrence);
                        } else {
                            self.cache.remote_failed.remove(&label);
                            self.cache.insert_remote_image(label.clone(), img);
                            self.input_state.revs.remote_images += 1;
                            self.ui_state.image_preview = Some(ImagePreview {
                                key: label,
                                title,
                                zoom: 1.0,
                                pan: (0.0, 0.0),
                            });
                            self.request_redraw();
                        }
                    }
                    Err(e) => {
                        if !insert {
                            self.cache.remote_failed.insert(label);
                        }
                        self.ui_state.chrome.notify_error(tf(
                            I18nKey::NoticeMermaidRenderFailed,
                            &[&clip_error(&e.to_string())],
                        ));
                        self.request_redraw();
                    }
                }
            }
            // Mermaid v0：插入预设模板到当前光标位置（空块时为 body 起点）
            CtxAction::MermaidInsertFlowchart => {
                self.insert_mermaid_template(veil_core::FLOWCHART_TEMPLATE);
            }
            CtxAction::MermaidInsertSequence => {
                self.insert_mermaid_template(veil_core::SEQUENCE_TEMPLATE);
            }
            CtxAction::MermaidInsertClass => {
                self.insert_mermaid_template(veil_core::CLASS_TEMPLATE);
            }
            // Details 块折叠 / 展开：从 ctx.details_id 拿目标块 id（打开时由 CtxKind 注入）。
            CtxAction::FoldDetails => {
                if let Some(id) = self.ui_state.ctx.details_id {
                    if self.ui_state.expanded_details.contains(&id) {
                        self.toggle_details(id);
                    }
                }
            }
            CtxAction::UnfoldDetails => {
                if let Some(id) = self.ui_state.ctx.details_id {
                    if !self.ui_state.expanded_details.contains(&id) {
                        self.toggle_details(id);
                    }
                }
            }
            // 图片专用动作（DEF-T67-E1-005）：复制源路径；重新加载清除失败缓存后重绘。
            CtxAction::CopyImagePath => {
                if let Some(path) = self.ui_state.ctx.image_path.clone() {
                    self.ports.clipboard.set(&path);
                    self.ui_state.chrome.notice =
                        crate::i18n::t(crate::i18n::Key::CtxCopyImagePath).to_string();
                }
            }
            CtxAction::ReloadImage => {
                let Some(src) = self.ui_state.ctx.image_path.clone() else {
                    return;
                };
                // 远程图片被阻止时，「重新加载」无法生效：明确提示可操作入口，
                // 避免用户反复点击却看不到任何变化。
                if crate::paint::is_remote_image_url(&src) && !self.config.allow_remote_images {
                    self.ui_state.chrome.notify_error(
                        crate::i18n::t(crate::i18n::Key::NoticeRemoteImageBlockedRetry).to_string(),
                    );
                    self.request_redraw();
                    return;
                }
                let key = match crate::paint::local_image_path(&src, self.doc.path.as_deref()) {
                    Some(path) => path.to_string_lossy().into_owned(),
                    None => src,
                };
                self.cache.invalidate_image(&key);
                // 图片文件可能已被替换：内容代次递增使引用该图的块布局键失配，
                // 重排后块高/占位按新自然尺寸刷新（仅清位图缓存不够）。
                self.input_state.revs.image_content += 1;
                self.ensure_layouts_visible();
                self.recompute_geometry();
                self.request_redraw();
            }
            CtxAction::AllowRemoteImages => self.confirm_allow_remote_images(),
            // 提示项无动作：文案已在菜单中可见。
            CtxAction::ImageMissingHint => {}
        }
        self.request_redraw();
    }
    /// 就地允许远程图片（全局）：先弹一次确认（安全模型是全局开关），
    /// 结论由 `resolve_modal` 落到 `resolve_allow_remote_images`。
    fn confirm_allow_remote_images(&mut self) {
        if self.config.allow_remote_images {
            // 已经允许：本项理论上不再出现；直接按当前配置重排重试即可。
            self.input_state.revs.remote_images += 1;
            self.ensure_layouts_visible();
            self.recompute_geometry();
            self.request_redraw();
            return;
        }
        if self.ui_state.modal.is_some() {
            return; // 已有模态未决：不叠加
        }
        self.close_lite_overlays();
        let spec = crate::view::modal::ModalSpec::new(
            t(I18nKey::ConfirmAllowRemoteImagesTitle),
            t(I18nKey::ConfirmAllowRemoteImagesBody),
            vec![
                crate::view::modal::ModalButton::new(
                    1,
                    t(I18nKey::BtnConfirm),
                    crate::view::modal::ButtonRole::Primary,
                ),
                crate::view::modal::ModalButton::new(
                    2,
                    t(I18nKey::BtnCancel),
                    crate::view::modal::ButtonRole::Secondary,
                ),
            ],
        );
        let state = crate::view::modal::ModalState::new(&spec);
        self.ui_state.modal = Some(crate::app::ActiveModal {
            spec,
            state,
            intent: None,
            purpose: crate::app::ModalPurpose::RemoteImages,
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }
    /// 插入 mermaid 模板：非空块沿用「在光标处插入」；空块插入 body 起点，
    /// 若插入点后紧跟闭合围栏/注释（非换行）则补一个换行，避免模板末行与
    /// 围栏粘连。光标最终停在模板正文末尾，整次插入为单个撤销步。
    fn insert_mermaid_template(&mut self, template: &str) {
        let Some(start) = self.ui_state.ctx.mermaid_insert_start else {
            self.perform_action(Action::Doc(Intent::InsertText(template.into())));
            return;
        };
        let len = self.editor.session().text_len();
        let next = if start < len {
            self.editor
                .session()
                .text_slice(Range::new(start, start + 1))
        } else {
            None
        };
        let needs_nl = start < len && !matches!(next.as_deref(), Some("\n") | Some("\r"));
        let mut text = String::from(template);
        if needs_nl {
            text.push('\n');
        }
        self.perform_action(Action::Doc(Intent::InsertText(text)));
        self.editor.set_caret(start + template.len());
    }
    /// 表格结构操作（B2）：按打开菜单时的行列上下文生成新源码，经唯一门面
    /// `replace_table_block` 整块替换（一次 undo 步），并落到目标单元格内容起点。
    fn apply_table_action(&mut self, action: CtxAction) {
        let Some(tc) = self.ui_state.ctx.table else {
            return;
        };
        let caret = self.editor.caret();
        let Some(block) = self
            .index
            .blocks
            .iter()
            .find(|g| g.kind == BlockKind::Table && g.range.start <= caret && caret <= g.range.end)
            .map(|g| g.range)
        else {
            return;
        };
        let src = self.editor.session().text_slice(block).unwrap_or_default();
        // 对齐只改分隔行该列标记：等长替换，光标停留在原偏移（相对块起点不变）。
        let align = match action {
            CtxAction::TableAlignLeft => Some(CellAlign::Left),
            CtxAction::TableAlignCenter => Some(CellAlign::Center),
            CtxAction::TableAlignRight => Some(CellAlign::Right),
            _ => None,
        };
        if let Some(align) = align {
            let Some(new_src) = table_set_align(&src, tc.col, align) else {
                return;
            };
            if new_src == src {
                return;
            }
            let caret_in_block = caret.saturating_sub(block.start).min(new_src.len());
            if let Some(dirty) = self
                .editor
                .replace_table_block(block, new_src, caret_in_block)
            {
                self.after_edit(dirty);
            }
            return;
        }
        let row = tc.body_row.unwrap_or(0);
        let new_src = match action {
            CtxAction::TableInsertRowAbove => table_insert_row(&src, row, true),
            CtxAction::TableInsertRowBelow => table_insert_row(&src, row, false),
            CtxAction::TableDeleteRow => table_delete_row(&src, row),
            CtxAction::TableInsertColumnLeft => table_insert_column(&src, tc.col),
            CtxAction::TableInsertColumnRight => table_insert_column(&src, tc.col + 1),
            CtxAction::TableDeleteColumn => {
                if tc.ncols <= 1 {
                    return;
                }
                table_delete_column(&src, tc.col)
            }
            _ => return,
        };
        if new_src == src {
            return;
        }
        let last_line = new_src.trim_end_matches(['\n', '\r']).matches('\n').count();
        let (line, col) = match action {
            // 插入行 → 新行同列内容起点
            CtxAction::TableInsertRowAbove => ((2 + row).min(last_line), tc.col),
            CtxAction::TableInsertRowBelow => ((3 + row).min(last_line), tc.col),
            // 删除行 → 同列上一行；无上一行则下一个 body 行；再无可落到表头同列
            CtxAction::TableDeleteRow => {
                let line = if row > 0 {
                    2 + row - 1
                } else if last_line >= 2 {
                    2
                } else {
                    0
                };
                (line.min(last_line), tc.col)
            }
            // 列操作 → 当前行（表头命中则表头）的新列内容起点
            CtxAction::TableInsertColumnLeft => (tc.body_row.map_or(0, |r| 2 + r), tc.col),
            CtxAction::TableInsertColumnRight => (tc.body_row.map_or(0, |r| 2 + r), tc.col + 1),
            // 删除列 → 当前行删除后的同序（末列时取新的末列）
            CtxAction::TableDeleteColumn => {
                (tc.body_row.map_or(0, |r| 2 + r), tc.col.min(tc.ncols - 2))
            }
            _ => return,
        };
        let caret_in_block = table_cell_start(&new_src, line, col);
        if let Some(dirty) = self
            .editor
            .replace_table_block(block, new_src, caret_in_block)
        {
            self.after_edit(dirty);
        }
    }
}
