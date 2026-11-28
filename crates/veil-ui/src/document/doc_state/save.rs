use super::*;

impl App {
    /// Ctrl+S：显式保存（允许在备份外部版本后覆盖）。
    pub(crate) fn save_now(&mut self) {
        self.save(SaveKind::Manual);
    }

    /// 序列化 → 编解码 → 冲突检测 → 经 FileStore 原子落盘。
    ///
    /// 冲突检测：磁盘现有字节 != 基线即视为被外部修改（设计文档 §B5「内容哈希对比」的
    /// 字节等价物）。此时先把磁盘版本写成同目录 `<stem>.conflict-<n><ext>` 备份，再分流：
    /// - 手工保存：显式意图，备份后覆盖本文件（外部版本不丢，标题提示）；
    /// - 自动保存：绝不覆盖，挂起自动保存并保持脏态，等用户显式保存；
    /// - 备份失败：取消保存（不允许无备份覆盖）；磁盘读不到（新建/被删）不算冲突。
    ///
    /// 成功清脏并更新基线；失败保持脏态（可读错误同时写状态栏 notice）。
    pub(crate) fn save(&mut self, kind: SaveKind) {
        let Some(path) = self.doc.path.clone() else {
            if kind == SaveKind::Manual {
                // 草稿无关联文件：与系统编辑器一致，保存即转「另存为」选位置
                self.save_as();
            }
            return;
        };
        let data = encode(&self.editor.session().serialize(), self.doc.bom);
        let external = match self.ports.store.load(&path) {
            Ok(disk) if disk != self.doc.baseline => Some(disk),
            _ => None,
        };
        if let Some(disk) = &external {
            // 同一外部版本只备份一次（自动冲突已写副本 → 手工保存不再重复）
            if self.persist_state.persist.registry() != Some(disk.as_slice()) {
                match self.write_conflict_copy(&path, disk) {
                    Ok(bp) => {
                        self.persist_state.persist.mark_backed_up(disk.clone());
                        eprintln!("检测到外部修改，原文件已备份到 {}", bp.display());
                    }
                    Err(e) => {
                        self.ui_state
                            .chrome
                            .notify_error(tf(Key::NoticeExternalBackupFailed, &[&e.to_string()]));
                        eprintln!("外部修改备份失败，取消保存（不覆盖原文件）: {e}");
                        if kind == SaveKind::Manual {
                            self.show_error_modal(
                                t(Key::ModalSaveFailedTitle),
                                tf(
                                    Key::ModalExternalBackupFailBody,
                                    &[&path_label(Some(path.as_path())), &e.to_string()],
                                ),
                                ErrorPurpose::Save,
                                save_error_buttons(),
                            );
                        }
                        self.update_title();
                        self.request_redraw();
                        return;
                    }
                }
            }
            // 否则登记已等于磁盘版本：提示态本就为「已备份」，无需再写副本
            if kind == SaveKind::Auto {
                self.persist_state.persist.set_hold(true);
                eprintln!("自动保存已暂停：{} 被外部修改", path.display());
                self.update_title();
                return;
            }
        }
        // 覆盖旧版本前留档（N1/B8a）：把即将被覆盖的磁盘版本写入稳定身份目录。
        // 同内容由存储层去重；基线为空（新文档）无旧版本可留。
        let archive_notice = if data != self.doc.baseline {
            self.archive_baseline()
        } else {
            None
        };
        match self.ports.store.save(&path, &data) {
            Ok(()) => {
                self.editor.mark_saved();
                self.doc.baseline = data;
                crate::app::record_diag("doc", "save ok");
                // 本会话最近一次成功保存的时刻（自动/手工同源）：状态栏「已保存 HH:MM」
                let hhmm = self.ports.clock.local_hhmm();
                self.persist_state.last_saved_hhmm = Some(hhmm);
                self.persist_state.persist.keep_notice_only(); // 备份登记作废，「已备份」提示保留
                self.persist_state.persist.clear_pending(); // 磁盘已是本版内容：待备份提示作废
                self.persist_state.persist.set_missing(false); // 删除/不可读状态由本次写入恢复
                if external.is_none() {
                    self.persist_state.persist.clear_backup(); // 本次无冲突（含手工覆盖后）→ 清提示
                }
                if kind == SaveKind::Manual {
                    self.persist_state.persist.set_hold(false);
                    self.ui_state.chrome.notice =
                        tf(Key::NoticeSaved, &[&path_label(Some(path.as_path()))]);
                } else if self.ui_state.chrome.notice == t(Key::NoticeCancelDirty) {
                    // 取消关窗的提示描述的是「仍有未保存修改」，随后成功的自动保存已让磁盘与
                    // 编辑器一致；此时保留该提示会自相矛盾，故仅清这一条，其他提示不动。
                    self.ui_state.chrome.notice.clear();
                }
                self.persist_state.persist.clear_activity(); // 已干净：取消自动保存调度
                                                             // 当前版本也入历史：列表可标「当前」，且恢复面板始终能看到刚保存的版本
                self.record_current_snapshot();
                // 留档失败在成功提示之后落地：正文/磁盘已保存，但历史不可静默缺失。
                if let Some(n) = archive_notice {
                    self.ui_state.chrome.notify_error(n);
                }
                self.clear_recovery(); // 磁盘已是最新：恢复副本作废（0b）
                self.update_title();
            }
            Err(e) => {
                // 失败不沉默：保持 dirty、不动 last_saved_hhmm，并给出可行动的下一步
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeSaveFailed, &[&e.to_string()]));
                eprintln!("保存失败 {}: {e}", path.display());
                // 仅手工保存弹错误弹窗；自动保存失败留在状态栏，避免打断正在输入的用户。
                if kind == SaveKind::Manual {
                    self.show_error_modal(
                        t(Key::ModalSaveFailedTitle),
                        tf(
                            Key::ModalSaveFailedBody,
                            &[&path_label(Some(path.as_path())), &e.to_string()],
                        ),
                        ErrorPurpose::Save,
                        save_error_buttons(),
                    );
                }
            }
        }
        self.request_redraw();
    }

    /// 保存成功后把当前内容也写入历史（同内容由存储层去重）。
    /// 失败不沉默（release 无控制台）：状态栏可见提示，正文与磁盘均不受影响。
    pub(super) fn record_current_snapshot(&mut self) {
        let text = self.editor.session().serialize();
        if text.is_empty() {
            return;
        }
        let key = self.doc.history_key;
        if let Err(e) = self.ports.snapshot.save_snapshot(key, &text) {
            eprintln!("版本快照写入失败（key={key:016x}）: {e}");
            self.ui_state
                .chrome
                .notify_error(tf(Key::NoticeSnapshotFailed, &[&e.to_string()]));
        }
    }

    /// 保存前留档：把当前基线（即将被覆盖的磁盘版本）写入文档稳定身份目录。
    /// 解码失败（非 UTF-8）或空内容不写入——快照是文本版本，不承担二进制备份。
    /// 返回失败提示文案（调用方在成功提示之后落地，避免被「已保存」覆盖）。
    pub(crate) fn archive_baseline(&mut self) -> Option<String> {
        if self.doc.baseline.is_empty() {
            return None;
        }
        if let Ok((text, _)) = decode(&self.doc.baseline) {
            if !text.is_empty() {
                let key = self.doc.history_key;
                if let Err(e) = self.ports.snapshot.save_snapshot(key, &text) {
                    eprintln!("版本快照写入失败（key={key:016x}）: {e}");
                    return Some(tf(Key::NoticeSnapshotFailed, &[&e.to_string()]));
                }
            }
        }
        None
    }

    /// 打开/另存为到已存在目标时，覆盖前留档目标文件现有内容。
    /// 与 `archive_baseline` 同一策略：失败留痕（返回提示文案），不静默丢弃。
    pub(super) fn archive_existing_target(&mut self, key: u64, bytes: &[u8]) -> Option<String> {
        if let Ok((text, _)) = decode(bytes) {
            if !text.is_empty() {
                if let Err(e) = self.ports.snapshot.save_snapshot(key, &text) {
                    eprintln!("版本快照写入失败（key={key:016x}）: {e}");
                    return Some(tf(Key::NoticeSnapshotFailed, &[&e.to_string()]));
                }
            }
        }
        None
    }

    /// 把磁盘现存版本写到同目录冲突副本（首个未占用序号，经 FileStore 原子写）。
    pub(crate) fn write_conflict_copy(
        &mut self,
        path: &Path,
        disk: &[u8],
    ) -> Result<PathBuf, UiError> {
        let bp = conflict_copy_path(&mut *self.ports.store, path)
            .ok_or_else(UiError::conflict_name_exhausted)?;
        self.ports.store.save(&bp, disk)?;
        Ok(bp)
    }
    /// 保存/另存为成功后清除恢复副本（0b）。清除失败仅记录：残留文件在下次启动时
    /// 经「恢复内容 == 磁盘内容」判定自清，不会造成错误恢复。
    /// 多窗口共用一个最后写入者槽：清槽前核对指纹，避免删掉其他窗口较新的快照。
    pub(crate) fn clear_recovery(&mut self) {
        let Some(own_hash) = self.persist_state.recovery_hash else {
            return; // 本会话未写过恢复文件，磁盘上不会有属于本内容的副本
        };
        let owns_slot = self
            .ports
            .recovery
            .load()
            .is_ok_and(|data| recovery::fnv64(&data) == own_hash);
        if owns_slot {
            if let Err(e) = self.ports.recovery.clear() {
                eprintln!("恢复副本清理失败（下次启动将自清）: {e}");
            }
        }
        self.persist_state.recovery_hash = None;
        self.persist_state.recovery_failed_at = None;
        self.persist_state.persist.clear_recovery_activity();
        self.persist_state.snapshot_deadline = None;
    }
}
/// 保存失败的标准出口：重试（主）/ 另存为（次）/ 取消（次）。
pub(super) fn save_error_buttons() -> Vec<modal::ModalButton> {
    vec![
        modal::ModalButton::new(1, t(Key::BtnRetry), modal::ButtonRole::Primary).with_mnemonic('r'),
        modal::ModalButton::new(2, t(Key::BtnSaveAs), modal::ButtonRole::Secondary),
        modal::ModalButton::new(3, t(Key::BtnCancel), modal::ButtonRole::Secondary),
    ]
}

/// 导出/其它单出口失败：重试（主）/ 取消（次）。
pub(super) fn retry_cancel_buttons() -> Vec<modal::ModalButton> {
    vec![
        modal::ModalButton::new(1, t(Key::BtnRetry), modal::ButtonRole::Primary).with_mnemonic('r'),
        modal::ModalButton::new(3, t(Key::BtnCancel), modal::ButtonRole::Secondary),
    ]
}
/// 冲突副本路径：`<stem>.conflict-<n><ext>`，n 从 1 起取首个不存在者（不覆盖既有副本）。
fn conflict_copy_path(store: &mut dyn FileStore, path: &Path) -> Option<PathBuf> {
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension().and_then(|e| e.to_str());
    (1..=9999u32).find_map(|n| {
        let name = match ext {
            Some(e) => format!("{stem}.conflict-{n}.{e}"),
            None => format!("{stem}.conflict-{n}"),
        };
        let cand = path.with_file_name(name);
        store.load(&cand).is_err().then_some(cand)
    })
}
