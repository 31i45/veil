use super::*;

impl App {
    /// 打开/另存为成功时登记最近文件并持久化（0b）。写失败不阻断主流程。
    pub(crate) fn note_opened(&mut self, path: PathBuf) {
        // 先合并磁盘最新顺序，再追加本窗口独有条目，最后提升本次路径。
        if let Ok(text) = self.ports.session.load() {
            let mut merged = session::parse_session(&text);
            for old in &self.persist_state.recent {
                if !merged.contains(old) {
                    merged.push(old.clone());
                }
            }
            self.persist_state.recent = merged;
        }
        session::touch_recent(&mut self.persist_state.recent, path);
        let text = session::encode_session(&self.persist_state.recent);
        if let Err(e) = self.ports.session.save(&text) {
            eprintln!("最近文件记录失败: {e}");
        }
    }
    /// Ctrl+Shift+S：另存为。写入成功才切换关联路径/基线并清脏；失败保留旧路径与脏标。
    /// 新路径改变图片相对基准：图片代次递增，图片/布局/表格按因果键失配重取。
    pub(crate) fn save_as(&mut self) {
        // 传完整路径：对话框直接定位到文档所在目录（只传裸名会落到系统记忆的任意目录）。
        let suggested = match self.doc.path.as_ref() {
            Some(p) => p.to_string_lossy().into_owned(),
            None => t(Key::ExportUntitledMarkdown).to_string(),
        };
        let Some(path) = self.ports.dialogs.save_markdown(&suggested) else {
            self.ui_state.chrome.notice = t(Key::NoticeSaveAsCancelled).into();
            self.request_redraw();
            return;
        };
        self.save_as_path(path);
        self.request_redraw();
    }

    /// 另存为的落盘部分（已确定目标路径）：供对话框入口与错误弹窗「重试」共用。
    /// 成功才切换关联路径/基线并清脏；失败保留旧路径与脏标。
    pub(super) fn save_as_path(&mut self, path: PathBuf) {
        let data = encode(&self.editor.session().serialize(), self.doc.bom);
        let was_unnamed = self.doc.path.is_none();
        let old_key = self.doc.history_key;
        let new_key = super::history::doc_key(&path);
        // 目标文件已存在：覆盖前把现有内容留档到目标路径键目录（失败留痕）
        let archive_notice = if let Ok(existing) = self.ports.store.load(&path) {
            if existing != data {
                self.archive_existing_target(new_key, &existing)
            } else {
                None
            }
        } else {
            None
        };
        match self.ports.store.save(&path, &data) {
            Ok(()) => {
                self.editor.mark_saved();
                let old_path = self.doc.path.clone();
                self.doc.path = Some(path.clone());
                self.doc.baseline = data;
                crate::app::record_diag("doc", "save ok");
                // 未命名草稿首次保存：临时会话键的历史迁移到路径键。
                // 迁移失败不得静默：旧历史保留在旧键（仍可在版本历史面板访问），
                // 且明确告知用户「历史未迁移」，不能只报「已另存为」（DEF-T08-001）。
                let mut history_notice = None;
                if was_unnamed && old_key != new_key {
                    match self.ports.snapshot.migrate_key(old_key, new_key) {
                        Ok(_) => self.doc.history_key = new_key,
                        Err(e) => {
                            self.doc.history_key = old_key;
                            eprintln!("版本历史迁移失败（旧历史保留，key={old_key:016x}）: {e}");
                            history_notice = Some(tf(
                                Key::NoticeHistoryMigrationFailed,
                                &[&path_label(Some(path.as_path())), &e.to_string()],
                            ));
                        }
                    }
                } else {
                    self.doc.history_key = new_key;
                }
                self.record_current_snapshot();
                let hhmm = self.ports.clock.local_hhmm();
                self.persist_state.last_saved_hhmm = Some(hhmm);
                self.persist_state.persist.reset();
                self.input_state.revs.image_base += 1; // 图片相对基准变化：相关派生缓存键失配
                self.clear_recovery(); // 旧路径的恢复副本已随另存失效（0b）
                self.note_opened(path.clone()); // 登记最近文件（0b）
                self.ui_state.chrome.notice = tf(Key::NoticeSavedAs, &[&path_label(Some(&path))]);
                // 监听目标随关联路径切换；失败提示覆盖成功提示
                self.watch_current();
                // 跨目录另存：迁移相对图片资产，避免新位置断图（DEF-T08-002）。
                // 资产缺失/复制失败时给可见降级，不静默断链。
                let asset_notice = match old_path.as_deref() {
                    Some(old) => self.migrate_assets_for_save_as(old, &path),
                    None => None,
                };
                if let Some(n) = asset_notice.or(history_notice).or(archive_notice) {
                    self.ui_state.chrome.notify_error(n);
                }
                self.update_title();
            }
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeSaveAsFailed, &[&e.to_string()]));
                eprintln!("另存为失败 {}: {e}", path.display());
                self.show_error_modal(
                    t(Key::ModalSaveAsFailedTitle),
                    tf(
                        Key::ModalSaveAsFailedBody,
                        &[&path_label(Some(path.as_path())), &e.to_string()],
                    ),
                    ErrorPurpose::SaveAs(path),
                    vec![
                        modal::ModalButton::new(1, t(Key::BtnRetry), modal::ButtonRole::Primary)
                            .with_mnemonic('r'),
                        modal::ModalButton::new(
                            2,
                            t(Key::BtnChangeLocation),
                            modal::ButtonRole::Secondary,
                        ),
                        modal::ModalButton::new(3, t(Key::BtnCancel), modal::ButtonRole::Secondary),
                    ],
                );
            }
        }
    }

    /// 跨目录另存后的相对图片资产迁移（DEF-T08-002）：同目录无需处理；
    /// 新目录不同则把文档引用的相对图片复制到新目录的同一相对位置。
    /// 返回可见降级提示（有资产缺失/复制失败时），成功返回 None。
    fn migrate_assets_for_save_as(&mut self, old: &Path, new: &Path) -> Option<String> {
        let (Some(old_dir), Some(new_dir)) = (old.parent(), new.parent()) else {
            return None;
        };
        if super::history::normalize_doc_path(old_dir)
            == super::history::normalize_doc_path(new_dir)
        {
            return None;
        }
        let urls = self.relative_image_urls();
        if urls.is_empty() {
            return None;
        }
        let report = self.ports.assets.migrate_relative_assets(old, new, &urls);
        if report.incomplete() == 0 {
            return None;
        }
        eprintln!(
            "另存为后图片资产未全部迁移（{} 个）：缺失 {}，失败 {}",
            report.incomplete(),
            report.missing,
            report.failed.len()
        );
        Some(tf(
            Key::NoticeAssetsMigrationIncomplete,
            &[&path_label(Some(new)), &report.incomplete().to_string()],
        ))
    }

    /// 文档内全部「相对路径」图片 URL（Markdown 图片 + 行内 `<img src>`）。
    /// 绝对路径/远程 URL/带 scheme 的地址不参与迁移（位置与文档目录无关）。
    fn relative_image_urls(&self) -> Vec<String> {
        let session = self.editor.session();
        let mut out = Vec::new();
        for (id, _, _) in session.blocks() {
            if let Some(nodes) = session.block_inlines(id) {
                collect_image_urls(&nodes, session, &mut out);
            }
        }
        out.sort();
        out.dedup();
        out
    }

    /// 打开失败：完整路径 + 原因 + 可操作出口（重试 / 重新选择 / 取消）。
    fn show_open_error(&mut self, path: &Path, reason: &str) {
        self.show_error_modal(
            t(Key::ModalOpenFailedTitle),
            tf(Key::ModalOpenFailedBody, &[&path_label(Some(path)), reason]),
            ErrorPurpose::Open(path.to_path_buf()),
            vec![
                modal::ModalButton::new(1, t(Key::BtnRetry), modal::ButtonRole::Primary)
                    .with_mnemonic('r'),
                modal::ModalButton::new(2, t(Key::BtnReselect), modal::ButtonRole::Secondary),
                modal::ModalButton::new(3, t(Key::BtnCancel), modal::ButtonRole::Secondary),
            ],
        );
    }
    /// Ctrl+O / 菜单打开：先登记未保存意图，结论出来后再弹文件对话框。
    /// 选择「保存」后才选文件：避免选完文件才发现保存失败。
    pub(crate) fn open_via_dialog(&mut self) {
        let _ = self.begin_unsaved(PendingIntent::Open);
    }

    /// 拖放/最近文件/快速打开：先登记未保存意图，结论出来后再整体替换编辑器。
    pub(crate) fn open_path(&mut self, path: PathBuf) {
        let _ = self.begin_unsaved(PendingIntent::OpenRecent(path));
    }

    /// 未保存处置已完成后的打开对话框（不再确认）。
    pub(super) fn open_via_dialog_now(&mut self) {
        if let Some(path) = self.ports.dialogs.open_markdown() {
            self.open_path_now(path);
        }
    }

    /// 已完成未保存处置后的打开（不再确认）：加载失败保留当前文档与编辑内容。
    pub(super) fn open_path_now(&mut self, path: PathBuf) {
        let bytes = match self.ports.store.load(&path) {
            Ok(b) => b,
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeOpenFailed, &[&e.to_string()]));
                eprintln!("打开失败 {}: {e}", path.display());
                self.show_open_error(&path, &e.to_string());
                self.request_redraw();
                return;
            }
        };
        let (text, bom) = match decode(&bytes) {
            Ok(x) => x,
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeOpenFailed, &[&e.to_string()]));
                eprintln!("打开失败 {}: {e}", path.display());
                self.show_open_error(&path, &e.to_string());
                self.request_redraw();
                return;
            }
        };
        self.editor = Editor::new_with_callouts(&text, &self.callouts);
        self.doc.path = Some(path.clone());
        self.doc.history_key = super::history::doc_key(&path);
        self.doc.bom = bom;
        self.doc.baseline = bytes; // 新文件：磁盘内容即基线
        self.persist_state.persist.reset();
        self.persist_state.last_saved_hhmm = None; // 时间属于上一份文档：打开即作废
        self.note_opened(path.clone()); // 登记最近文件（0b）
        self.clear_recovery(); // 旧文档的恢复快照已随打开失效（0b / 3e 修 B）
                               // 新文档：会话与图片基准代次递增，块相关缓存按因果键失配；
                               // 行内公式按 tex 内容寻址，跨文档保留
        self.input_state.revs.session += 1;
        self.input_state.revs.image_base += 1;
        // 换文档：远程图片状态属文档会话，清空以免旧请求/结果串到新文档。
        self.cache.clear_remote();
        // Mermaid 位图按 BlockId 寻址：换文档后 id 会复用，必须清理位图/在途/去重，
        // 否则新文档可能显示旧图且不再发起请求（G3-04）。
        self.clear_mermaid_session();
        // 链接提示属旧文档的命中：换文档立即清除，避免悬停浮层残留旧 URL。
        self.ui_state.hover_link = None;
        self.window_state.scroll_y = 0.0;
        self.window_state.goal_y = 0.0;
        self.window_state.goal_x = None;
        // 表格列宽覆盖按块 id 生效：换文档即整体失效（纯视图态，无副作用）
        self.ui_state.tables.widths.clear();
        self.ui_state.tables.drag = None;
        self.ui_state.tables.pan.clear();
        self.ui_state.outline.scroll = 0.0;
        self.ui_state.outline.hover = None;
        // 新文档：旧查询的命中偏移全部失效（栏保持打开，查询清空）
        self.ui_state.search.clear();
        // 新文档块结构替换：索引必须与编辑器同源重建，后续读取才有效
        self.refresh_index();
        if self.ui_state.outline.open {
            self.refresh_outline();
        }
        // 视口驱动：只准备当前可见块，其余留待滚动/光标路径按需排版
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        // 诊断事件：只记录扩展名与结果，不含完整路径/文件名/正文。
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("none");
        crate::app::record_diag("doc", format!("open ext={ext}"));
        self.ui_state.chrome.notice = tf(Key::NoticeOpened, &[&path_label(Some(path.as_path()))]);
        self.watch_current(); // 失败提示覆盖「已打开」，避免隐藏降级原因
        self.update_title();
        self.set_ime_area();
        self.request_redraw();
    }

    /// Ctrl+N / 菜单新建：先登记未保存意图，结论出来后再以空白草稿替换当前文档。
    pub(crate) fn new_draft(&mut self) {
        let _ = self.begin_unsaved(PendingIntent::New);
    }

    /// 新建的落地点（不再确认）：成功即换新编辑器（新撤销栈、脏标清除）、
    /// 文件监听解除、派生缓存按会话代次失效。
    pub(super) fn new_draft_now(&mut self) {
        self.editor = Editor::new_with_callouts("", &self.callouts);
        self.doc.path = None;
        self.doc.history_key = super::history::session_key();
        self.doc.bom = false;
        self.doc.baseline = encode("", false); // 空白草稿：基线为空字节
        self.persist_state.persist.reset();
        self.persist_state.last_saved_hhmm = None; // 新草稿未保存过
        self.clear_recovery(); // 旧文档的恢复快照已随新建失效（0b / 3e 修 B）
                               // 新文档：会话与图片基准代次递增，块相关缓存按因果键失配；
                               // 行内公式按 tex 内容寻址，跨文档保留
        self.input_state.revs.session += 1;
        self.input_state.revs.image_base += 1;
        // 新建草稿：远程图片状态属旧文档会话，清空。
        self.cache.clear_remote();
        // 新建草稿同样整体替换块结构：Mermaid 会话态一并清理（G3-04）。
        self.clear_mermaid_session();
        self.ui_state.hover_link = None;
        self.window_state.scroll_y = 0.0;
        self.window_state.goal_y = 0.0;
        self.window_state.goal_x = None;
        // 表格列宽覆盖按块 id 生效：换文档即整体失效（纯视图态，无副作用）
        self.ui_state.tables.widths.clear();
        self.ui_state.tables.drag = None;
        self.ui_state.tables.pan.clear();
        self.ui_state.outline.scroll = 0.0;
        self.ui_state.outline.hover = None;
        // 新文档：旧查询的命中偏移全部失效（栏保持打开，查询清空）
        self.ui_state.search.clear();
        self.refresh_index();
        if self.ui_state.outline.open {
            self.refresh_outline();
        }
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        self.ui_state.chrome.notice = t(Key::NoticeNewDraft).into();
        self.watch_current(); // 旧路径解绑：无路径时 watcher.unwatch
        self.update_title();
        self.set_ime_area();
        self.request_redraw();
    }
}
/// 递归收集图片 URL：Markdown `![]()` 与行内 `<img src>` 同一口径。
fn collect_image_urls(nodes: &[InlineNode], session: &veil_core::Session, out: &mut Vec<String>) {
    for n in nodes {
        let url = match &n.kind {
            InlineKind::Image => n.url.and_then(|r| session.text_slice(r)),
            InlineKind::HtmlSelfClosed {
                tag: HtmlTag::Img,
                attrs,
            } => attrs.src.clone(),
            _ => None,
        };
        if let Some(u) = url {
            if is_relative_asset_url(&u) {
                out.push(u);
            }
        }
        collect_image_urls(&n.children, session, out);
    }
}

/// 相对图片 URL：非空、非绝对路径、无 scheme（远程/`data:`/`file:` 不迁移）。
fn is_relative_asset_url(url: &str) -> bool {
    let u = url.trim();
    if u.is_empty() || u.starts_with('/') || u.starts_with('\\') {
        return false;
    }
    if Path::new(u).is_absolute() {
        return false;
    }
    veil_core::link_scheme(u).is_none()
}
