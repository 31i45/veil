use super::*;

impl App {
    /// 把监听目标切换到当前路径（草稿则停止监听）。失败仅提示，不影响编辑。
    pub(crate) fn watch_current(&mut self) {
        let Some(path) = self.doc.path.clone() else {
            self.ports.watcher.unwatch();
            return;
        };
        if let Err(e) = self.ports.watcher.watch(&path) {
            self.ui_state
                .chrome
                .notify_error(tf(Key::NoticeWatchUnavailable, &[&e.to_string()]));
            eprintln!("文件监听不可用 {}: {e}", path.display());
        }
    }

    /// 外部变更对外呈现的单一状态（状态栏/标题共用）。
    /// 待备份的新版本优先于「已备份」：备份登记只说明旧版本有副本，不能掩盖新版本。
    pub(crate) fn external_state(&self) -> ExternalState {
        self.persist_state.persist.status()
    }
    /// 外部变更轮询（空闲回调调用）：只置状态与提示，绝不自动改文档内容或落盘。
    ///
    /// 检测：监听事件 → 读磁盘 → 与基线/已备份版本比较。备份仍只在保存覆盖前执行，
    /// 避免外部程序每保存一次就在文档旁积一份副本；同一版本/已备份版本不重复提示。
    /// 脏文档弹四出口选择框；干净文档静默重载（磁盘已是用户可见内容，无未保存损失）。
    pub(crate) fn poll_external(&mut self) {
        let events = self.ports.watcher.poll();
        if events.is_empty() {
            return;
        }
        let Some(path) = self.doc.path.clone() else {
            return;
        };
        let removed = events.contains(&FileEvent::Removed);
        match self.ports.store.load(&path) {
            Ok(disk) => {
                let recovered = self.persist_state.persist.missing();
                self.persist_state.persist.set_missing(false);
                if disk == self.doc.baseline {
                    // 外部内容回到基线：撤销「待备份」状态（已备份提示保留至下次保存）
                    let had_pending = self.persist_state.persist.clear_pending();
                    if had_pending && !self.persist_state.persist.backed_up() {
                        self.persist_state.persist.set_hold(false);
                    }
                    if recovered {
                        self.ui_state.chrome.notice = tf(
                            Key::NoticeFileRestored,
                            &[&path_label(Some(path.as_path()))],
                        );
                        self.update_title();
                        self.request_redraw();
                    }
                    return;
                }
                if self.persist_state.persist.registry() == Some(disk.as_slice())
                    || self.persist_state.persist.pending() == Some(disk.as_slice())
                {
                    return; // 已备份 / 同一外部版本：不重复提示
                }
                if !self.editor.is_dirty() {
                    // 干净文档无未保存损失：静默重载，避免无意义的模态打断
                    self.reload_external(disk, &path);
                    return;
                }
                self.persist_state.persist.begin_external(disk); // 脏文档绝不静默覆盖外部版本
                self.ui_state.chrome.notice = t(Key::NoticeExternalChanged).into();
                self.update_title();
                self.request_redraw();
                self.show_external_modal(&path);
            }
            Err(_) => {
                if self.persist_state.persist.missing() {
                    return;
                }
                self.persist_state.persist.set_missing(true);
                self.persist_state.persist.clear_pending();
                if !self.persist_state.persist.backed_up() {
                    self.persist_state.persist.set_hold(false); // 重建文件不构成覆盖，允许自动保存
                }
                self.ui_state.chrome.notice = if removed {
                    t(Key::NoticeExternalDeleted).into()
                } else {
                    t(Key::NoticeExternalUnreadable).into()
                };
                self.update_title();
                self.request_redraw();
            }
        }
    }

    /// 脏文档外部修改的唯一弹窗装配点：选择前不改内容/磁盘，仅保留已置的 pending+hold。
    /// 已有模态未决时不叠加（避免覆盖用户的未保存决定），只保留状态栏提示与挂起。
    fn show_external_modal(&mut self, path: &Path) {
        if self.ui_state.modal.is_some() {
            return;
        }
        self.close_lite_overlays();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(t(Key::UntitledDraft));
        let spec = modal::ModalSpec::new(
            tf(Key::ModalExternalChangedTitle, &[name]),
            t(Key::ModalExternalChangedBody),
            vec![
                modal::ModalButton::new(1, t(Key::BtnReload), modal::ButtonRole::Danger)
                    .with_mnemonic('r'),
                modal::ModalButton::new(2, t(Key::BtnKeepCurrent), modal::ButtonRole::Primary)
                    .with_mnemonic('k'),
                modal::ModalButton::new(3, t(Key::BtnSaveAs), modal::ButtonRole::Secondary)
                    .with_mnemonic('a'),
                modal::ModalButton::new(4, t(Key::BtnCancel), modal::ButtonRole::Secondary),
            ],
        );
        let state = modal::ModalState::new(&spec);
        self.ui_state.modal = Some(ActiveModal {
            spec,
            state,
            intent: None,
            purpose: ModalPurpose::External,
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }

    /// 用磁盘字节整体替换编辑器（干净文档静默重载与「重新加载」共用）。
    /// 解码失败绝不改内容：提示不可读并保留既有 pending/hold；返回是否重载成功。
    fn reload_external(&mut self, disk: Vec<u8>, path: &Path) -> bool {
        let (text, bom) = match decode(&disk) {
            Ok(x) => x,
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(t(Key::NoticeExternalUnreadable));
                eprintln!("外部版本解码失败 {}: {e}", path.display());
                return false;
            }
        };
        self.editor = Editor::new_with_callouts(&text, &self.callouts);
        self.doc.baseline = disk;
        self.doc.bom = bom;
        self.persist_state.persist.reset(); // 清 pending/hold/missing/backup/activity
        self.clear_recovery();
        self.input_state.revs.session += 1;
        self.input_state.revs.image_base += 1;
        // 整篇替换：远程图片位图/失败记忆/pending 属文档会话，全部清空避免串档。
        self.cache.clear_remote();
        // 整篇替换后 BlockId 复用：Mermaid 位图/在途/去重一并清理（G3-04）。
        self.clear_mermaid_session();
        self.ui_state.hover_link = None;
        // 表格列宽覆盖按块 id 生效：整篇替换即整体失效（纯视图态，无副作用）
        self.ui_state.tables.widths.clear();
        self.ui_state.tables.drag = None;
        self.ui_state.tables.pan.clear();
        self.refresh_index();
        if self.ui_state.outline.open {
            self.refresh_outline();
        }
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        self.ui_state.chrome.notice = tf(Key::NoticeExternalReloaded, &[&path_label(Some(path))]);
        self.update_title();
        self.set_ime_area();
        self.request_redraw();
        true
    }
    /// 外部变更选择结论：1=重新加载、2=保留当前、3=另存为、4/未知=取消。
    /// 取消不改 pending/hold：弹窗关闭后仍可继续编辑，下次新外部版本才会再提示。
    pub(super) fn resolve_external(&mut self, id: u16) {
        match id {
            1 => {
                let disk = self.persist_state.persist.pending().map(<[u8]>::to_vec);
                if let (Some(disk), Some(path)) = (disk, self.doc.path.clone()) {
                    // 解码失败时 reload_external 保留 pending/hold，不清用户内容
                    self.reload_external(disk, &path);
                }
            }
            2 => {
                // 保留当前内容：解除自动保存挂起，pending 仍在（标题继续提示外部修改）；
                // 后续自动保存走 save() 冲突分支，先备份再挂起，绝不静默覆盖磁盘。
                self.persist_state.persist.set_hold(false);
                self.ui_state.chrome.notice = t(Key::NoticeExternalKept).into();
            }
            3 => self.save_as(),
            _ => {
                self.ui_state.chrome.notice = t(Key::NoticeExternalDismissed).into();
            }
        }
        self.update_title();
        self.request_redraw();
    }
}
