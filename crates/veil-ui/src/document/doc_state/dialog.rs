use super::*;

impl App {
    /// 已有模态未决时错误不叠加，但也绝不静默丢弃：把标题、原因与恢复提示写进状态栏，
    /// 用户处理完当前弹窗后仍知道刚才的操作失败了。
    fn note_error_while_modal_open(&mut self, title: &str, message: &str) {
        let reason = message
            .lines()
            .find_map(|line| {
                let line = line.trim();
                line.strip_prefix("原因：")
                    .or_else(|| line.strip_prefix("原因:"))
                    .or_else(|| line.strip_prefix("Reason:"))
            })
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| message.lines().next().unwrap_or("").trim());
        self.ui_state.chrome.notify_error(tf(
            Key::NoticeErrorWhileModalOpen,
            &[title, &clip_error(reason)],
        ));
        self.request_redraw();
    }

    /// 关于弹窗：复用应用内模态。任何按钮都只关闭弹窗；主按钮（id=1）
    /// 额外经注入的 UrlOpener 打开官方 Release 页，失败只写通知。
    pub(crate) fn show_about_modal(&mut self) {
        if self.ui_state.modal.is_some() {
            return; // 已有模态未决：不叠加
        }
        self.close_lite_overlays();
        let config_dir = crate::theme::config_path()
            .map(|p| p.display().to_string())
            .unwrap_or_else(|| t(Key::AboutUnavailable).to_string());
        let log_dir = crate::theme::data_dir()
            .map(|d| d.join("logs").display().to_string())
            .unwrap_or_else(|| t(Key::AboutUnavailable).to_string());
        let message = tf(
            Key::AboutBody,
            &[
                crate::diag::APP_VERSION,
                crate::diag::BUILD_COMMIT,
                &config_dir,
                &log_dir,
                crate::app::RELEASES_URL,
            ],
        );
        let spec = modal::ModalSpec::new(
            t(Key::AboutTitle),
            message,
            vec![
                modal::ModalButton::new(1, t(Key::AboutOpenHomepage), modal::ButtonRole::Primary),
                modal::ModalButton::new(2, t(Key::BtnClose), modal::ButtonRole::Secondary),
            ],
        );
        let state = modal::ModalState::new(&spec);
        self.ui_state.modal = Some(ActiveModal {
            spec,
            state,
            intent: None,
            purpose: ModalPurpose::About,
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }

    /// 关于弹窗结论：任何按钮都关闭（模态已被取出），id=1 额外打开官方主页。
    fn resolve_about(&mut self, id: u16) {
        if id == 1 {
            if let Err(e) = self.ports.url_opener.open_url(crate::app::RELEASES_URL) {
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeLinkFailed, &[&e.to_string()]));
            }
        }
        self.request_redraw();
    }

    /// 「检查更新」：仅用默认浏览器打开官方 Release 页；不产生进程内网络请求。
    pub(crate) fn check_update(&mut self) {
        if let Err(e) = self.ports.url_opener.open_url(crate::app::RELEASES_URL) {
            self.ui_state
                .chrome
                .notify_error(tf(Key::NoticeUpdateOpenFailed, &[&e.to_string()]));
        }
        self.request_redraw();
    }
    /// 错误弹窗的唯一装配点：与确认弹窗共用卡片/按钮/间距令牌，只在语义上标记危险。
    /// 已有模态未决时不叠加（避免覆盖未保存确认而丢失用户意图），改为写入状态栏提示。
    pub(crate) fn show_error_modal(
        &mut self,
        title: &str,
        message: String,
        purpose: ErrorPurpose,
        buttons: Vec<modal::ModalButton>,
    ) {
        if self.ui_state.modal.is_some() {
            self.note_error_while_modal_open(title, &message);
            return;
        }
        self.close_lite_overlays();
        let spec = modal::ModalSpec::error(title, message, buttons);
        let state = modal::ModalState::new(&spec);
        self.ui_state.modal = Some(ActiveModal {
            spec,
            state,
            intent: None,
            purpose: ModalPurpose::Error(purpose),
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }

    /// 启动即失败（CLI/IPC 打开失败）：首帧弹出与应用内其它错误弹窗同源的模态，
    /// 出口为「重试 / 打开其他文件 / 关闭」；关闭（含 Esc）即退出本窗口。
    pub(crate) fn show_startup_error(&mut self, err: StartupError) {
        if self.ui_state.modal.is_some() {
            self.note_error_while_modal_open(&err.title, &err.message);
            return;
        }
        self.close_lite_overlays();
        let path = err.path;
        let spec = modal::ModalSpec::error(
            err.title,
            err.message,
            vec![
                modal::ModalButton::new(1, t(Key::BtnRetry), modal::ButtonRole::Primary)
                    .with_mnemonic('r'),
                modal::ModalButton::new(2, t(Key::BtnOpenOther), modal::ButtonRole::Secondary)
                    .with_mnemonic('o'),
                modal::ModalButton::new(3, t(Key::BtnClose), modal::ButtonRole::Secondary),
            ],
        );
        let state = modal::ModalState::new(&spec);
        self.ui_state.modal = Some(ActiveModal {
            spec,
            state,
            intent: None,
            purpose: ModalPurpose::Error(ErrorPurpose::Startup(path)),
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }

    /// 未保存确认的挂起入口：干净立即执行意图并返回 true；
    /// 脏则登记模态（不阻塞）并返回 false，结论由 `resolve_modal` 驱动。
    pub(crate) fn begin_unsaved(&mut self, intent: PendingIntent) -> bool {
        if self.ui_state.modal.is_some() {
            return false; // 已有模态未决：不叠加
        }
        if !self.editor.is_dirty() {
            self.execute_intent(intent);
            return true;
        }
        self.close_lite_overlays();
        let name = self
            .doc
            .path
            .as_ref()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or(t(Key::UntitledDraft));
        let spec = modal::ModalSpec::new(
            tf(Key::ModalUnsavedTitle, &[name]),
            t(Key::ModalUnsavedBody),
            vec![
                modal::ModalButton::new(1, t(Key::BtnSave), modal::ButtonRole::Primary)
                    .with_mnemonic('s'),
                modal::ModalButton::new(2, t(Key::BtnDontSave), modal::ButtonRole::Danger)
                    .with_mnemonic('c'),
                modal::ModalButton::new(3, t(Key::BtnCancel), modal::ButtonRole::Secondary),
            ],
        );
        let state = modal::ModalState::new(&spec);
        self.ui_state.modal = Some(ActiveModal {
            spec,
            state,
            intent: Some(intent),
            purpose: ModalPurpose::Unsaved,
        });
        self.sync_ime_for_modal();
        self.request_redraw();
        false
    }

    /// 执行被挂起的意图（不再二次确认）。
    pub(crate) fn execute_intent(&mut self, intent: PendingIntent) {
        match intent {
            PendingIntent::Close => {
                self.clear_recovery();
                self.window_state.exit_requested = true;
            }
            PendingIntent::New => self.new_draft_now(),
            PendingIntent::Open => self.open_via_dialog_now(),
            PendingIntent::OpenRecent(p) => self.open_path_now(p),
            PendingIntent::RestoreSnapshot(text) => self.history_apply_restore(text),
        }
    }

    /// 模态结论落地：未保存确认为 1=保存、2=不保存、3=取消；
    /// 错误弹窗为 1=重试、2=次要出口（另存/换位置/重新选择）、3=取消。
    pub(crate) fn resolve_modal(&mut self, id: u16) {
        let Some(active) = self.ui_state.modal.take() else {
            return;
        };
        self.sync_ime_for_modal();
        let known = active.spec.find(id).is_some();
        match active.purpose {
            ModalPurpose::Unsaved => self.resolve_unsaved(id, active.intent),
            ModalPurpose::External => self.resolve_external(id),
            ModalPurpose::About => self.resolve_about(id),
            ModalPurpose::RemoteImages => self.resolve_allow_remote_images(id),
            ModalPurpose::Error(purpose) => {
                if !known {
                    self.ui_state.chrome.notice = t(Key::NoticeCancelled).into();
                } else {
                    match (purpose, id) {
                        // 保存失败：重试写同一路径
                        (ErrorPurpose::Save, 1) => self.save_now(),
                        // 保存失败：另存为（第二出口）
                        (ErrorPurpose::Save, 2) => self.save_as(),
                        // 另存为失败：重试写同一目标（不静默换目标）
                        (ErrorPurpose::SaveAs(path), 1) => self.save_as_path(path),
                        (ErrorPurpose::SaveAs(_), 2) => self.save_as(),
                        // 打开失败：重试读同一路径
                        (ErrorPurpose::Open(path), 1) => self.open_path_now(path),
                        // 打开失败：重新选择文件
                        (ErrorPurpose::Open(_), 2) => self.open_via_dialog_now(),
                        // 启动即失败：重试读同一路径；换文件；其余（含 Esc/「关闭」）退出本窗口
                        (ErrorPurpose::Startup(path), 1) => self.open_path_now(path),
                        (ErrorPurpose::Startup(_), 2) => self.open_via_dialog_now(),
                        (ErrorPurpose::Startup(_), _) => self.window_state.exit_requested = true,
                        // 导出失败：重走动作为用户重新确认输出位置
                        (ErrorPurpose::ExportHtml, 1) => self.export_now(),
                        (ErrorPurpose::ExportPdf, 1) => self.export_pdf(),
                        (ErrorPurpose::Print, 1) => self.print_document(),
                        // 版本历史危险确认：1 = 删除/清空
                        (ErrorPurpose::HistoryDelete(ts), 1) => self.history_delete(ts),
                        (ErrorPurpose::HistoryClear, 1) => self.history_clear_all(),
                        (purpose, _) => {
                            // 3 = 取消 / 未知 id：明确告知操作已放弃
                            let what = match purpose {
                                ErrorPurpose::Save => t(Key::BtnSave),
                                ErrorPurpose::SaveAs(_) => t(Key::BtnSaveAs),
                                ErrorPurpose::Open(_) => t(Key::ActionOpen),
                                ErrorPurpose::Startup(_) => t(Key::MainOpenFailedTitle),
                                ErrorPurpose::ExportHtml => t(Key::ActionExportHtml),
                                ErrorPurpose::ExportPdf => t(Key::ActionExportPdf),
                                ErrorPurpose::Print => t(Key::ActionPrint),
                                ErrorPurpose::HistoryDelete(_) => t(Key::HistoryDelete),
                                ErrorPurpose::HistoryClear => t(Key::HistoryClear),
                            };
                            self.ui_state.chrome.notice = tf(Key::NoticeCancelledWhat, &[what]);
                        }
                    }
                }
            }
        }
        self.request_redraw();
    }

    /// 就地「允许远程图片（全局）」结论：1=确认放开（落盘 + 立即重排重试），
    /// 其余/Esc=取消。清空远程失败记忆，保证此前失败过的图在本轮也能重试。
    fn resolve_allow_remote_images(&mut self, id: u16) {
        if id != 1 {
            self.ui_state.chrome.notice = t(Key::NoticeCancelled).into();
            self.request_redraw();
            return;
        }
        if !self.config.allow_remote_images {
            self.cache.remote_failed.clear();
            // 右键把光标落进了图片源码区间（图片按源码显示）；允许后要立刻看到图，
            // 先把光标移出该 inline 节点（node_active 为闭区间，需跨过 end）。
            self.step_caret_out_of_active_image();
            self.toggle_remote_images();
        }
        self.request_redraw();
    }

    /// 光标落在 inline 图片节点（闭区间）时移到节点之后一位，使图片退出源码态。
    fn step_caret_out_of_active_image(&mut self) {
        let caret = self.editor.caret();
        let len = self.editor.session().text_len();
        let Some(nodes) = self.inlines_at_offset(caret) else {
            return;
        };
        fn image_end(nodes: &[veil_core::InlineNode], off: usize, len: usize) -> Option<usize> {
            for n in nodes {
                let is_image = matches!(n.kind, veil_core::InlineKind::Image)
                    || matches!(
                        n.kind,
                        veil_core::InlineKind::HtmlSelfClosed {
                            tag: veil_core::HtmlTag::Img,
                            ..
                        }
                    );
                if is_image && n.range.start <= off && off <= n.range.end {
                    return Some(n.range.end.saturating_add(1).min(len));
                }
                if let Some(end) = image_end(&n.children, off, len) {
                    return Some(end);
                }
            }
            None
        }
        if let Some(target) = image_end(&nodes, caret, len) {
            if target != caret {
                self.editor.set_caret(target);
                self.window_state.goal_x = None;
            }
        }
    }
    /// 未保存确认结论（原有 1/2/3 语义不变）。
    fn resolve_unsaved(&mut self, id: u16, intent: Option<PendingIntent>) {
        let Some(intent) = intent else {
            return;
        };
        match id {
            1 => {
                if self.doc.path.is_some() {
                    self.save_now();
                } else {
                    self.save_as(); // 无路径草稿：保存的唯一出路
                }
                if !self.editor.is_dirty() {
                    self.execute_intent(intent);
                } else {
                    self.ui_state
                        .chrome
                        .notify_error(t(Key::NoticeSaveIncomplete));
                }
            }
            2 => {
                // 明确放弃：先作废恢复快照，避免下次启动复活已放弃内容
                self.clear_recovery();
                self.execute_intent(intent);
            }
            _ => {
                self.ui_state.chrome.notice = t(Key::NoticeCancelDirty).into();
            }
        }
    }

    /// 关窗/退出：脏文档先挂起应用内模态；干净文档直接获准退出（清恢复快照）。
    pub(crate) fn confirm_close(&mut self) {
        let _ = self.begin_unsaved(PendingIntent::Close);
    }
}
