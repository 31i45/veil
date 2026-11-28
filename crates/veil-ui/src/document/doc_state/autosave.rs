use super::*;

impl App {
    /// 自动保存判定：距上次内容编辑/自动保存尝试达静默期，且无路径/IME/冲突挂起阻碍。
    pub(crate) fn autosave_due(&self, now: Instant) -> bool {
        // 模态未决时不后台保存：用户正在阅读失败原因，不能悄悄清脏或再次失败。
        if self.ui_state.modal.is_some() {
            return false;
        }
        let Some(last) = self.persist_state.persist.activity() else {
            return false;
        };
        self.persist_state.autosave.due(
            self.editor.is_dirty(),
            self.doc.path.is_some(),
            self.editor.preedit().is_some(),
            self.persist_state.persist.hold(),
            now.saturating_duration_since(last),
        )
    }

    /// 尝试自动保存（事件循环空闲回调调用）。无论成败都推进计时起点，避免忙轮询。
    pub(crate) fn maybe_autosave(&mut self, now: Instant) {
        if !self.autosave_due(now) {
            return;
        }
        self.persist_state.persist.note_autosave_attempt(now);
        self.save(SaveKind::Auto);
        self.request_redraw();
    }

    /// 恢复写盘判定（0b）：脏且非 IME 组合期即候选（无路径草稿/冲突挂起也覆盖）；
    /// 正常路径按静默期（复用自动保存的 2s），上次失败后按退避节奏重试。
    /// 起点是「最后一次真实编辑」，自动保存尝试不得刷新它（DEF-T08-E1-001）。
    pub(crate) fn recovery_write_due(&self, now: Instant) -> bool {
        if !self.editor.is_dirty() || self.editor.preedit().is_some() {
            return false;
        }
        if let Some(t) = self.persist_state.recovery_failed_at {
            return now.saturating_duration_since(t) >= RECOVERY_RETRY;
        }
        self.persist_state
            .autosave
            .deadline(self.persist_state.persist.recovery_activity())
            .is_some_and(|at| now >= at)
    }

    /// 崩溃恢复写盘（0b）：把当前完整内容原子写入恢复槽。内容未变（哈希相同）不重写；
    /// 失败给 notice 并记录失败时刻（退避重试），绝不 panic——恢复是最后防线，不是新风险。
    pub(crate) fn maybe_recovery_write(&mut self, now: Instant) {
        if !self.recovery_write_due(now) {
            return;
        }
        let text = self.editor.session().serialize();
        let data = recovery::encode_recovery(self.doc.path.as_deref(), self.doc.bom, &text);
        let hash = recovery::fnv64(&data);
        if self.persist_state.recovery_hash == Some(hash) {
            self.persist_state.recovery_failed_at = None;
            self.persist_state.persist.clear_recovery_activity();
            return; // 磁盘已是当前内容快照
        }
        match self.ports.recovery.save(&data) {
            Ok(()) => {
                self.persist_state.recovery_hash = Some(hash);
                self.persist_state.recovery_failed_at = None;
                // 已写入当前内容：下一次真实编辑再重新计时，避免无内容变化时反复唤醒。
                self.persist_state.persist.clear_recovery_activity();
            }
            Err(e) => {
                self.persist_state.recovery_failed_at = Some(now);
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeRecoveryWriteFailed, &[&e.to_string()]));
                eprintln!("崩溃恢复写入失败: {e}");
            }
        }
    }
}
