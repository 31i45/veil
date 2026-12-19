//! 界面文案 key 枚举与生成宏。

/// 界面文案 key。新增文案：在下方 `keys!` 中加一行（变体, 稳定 id），
/// 并在 `zh_cn.rs` / `en_us.rs` 同步词条（缺词条由测试守护）。
macro_rules! keys {
    ($($variant:ident => $id:literal;)*) => {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub enum Key {
            $($variant,)*
        }

        impl Key {
            /// 全部 key（与枚举定义同源，供穷举测试使用）。
            pub const ALL: &'static [Key] = &[$(Key::$variant,)*];

            /// 稳定 id：缺失词条时的回退显示，也用于日志/测试定位。
            pub const fn id(self) -> &'static str {
                match self {
                    $(Key::$variant => $id,)*
                }
            }
        }
    };
}

keys! {
    // ---- 通用 ----
    Empty => "common.empty";
    UntitledDraft => "common.untitled_draft";
    MenuCurrent => "common.current";

    // ---- 菜单 ----
    MenuFile => "menu.file";
    MenuEdit => "menu.edit";
    MenuView => "menu.view";
    MenuFileNew => "menu.file.new";
    MenuFileNewWindow => "menu.file.new_window";
    MenuFileOpen => "menu.file.open";
    MenuFileQuickOpen => "menu.file.quick_open";
    MenuFileSave => "menu.file.save";
    MenuFileSaveAs => "menu.file.save_as";
    MenuFileExportHtml => "menu.file.export_html";
    MenuFileExportPdf => "menu.file.export_pdf";
    MenuFilePrint => "menu.file.print";
    MenuFileVersionHistory => "menu.file.version_history";
    MenuFileQuit => "menu.file.quit";
    MenuEditUndo => "menu.edit.undo";
    MenuEditRedo => "menu.edit.redo";
    MenuEditCut => "menu.edit.cut";
    MenuEditCopy => "menu.edit.copy";
    MenuEditPaste => "menu.edit.paste";
    MenuEditSelectAll => "menu.edit.select_all";
    MenuEditBold => "menu.edit.bold";
    MenuEditItalic => "menu.edit.italic";
    MenuEditLink => "menu.edit.link";
    MenuEditCopyCode => "menu.edit.copy_code";
    MenuEditFind => "menu.edit.find";
    MenuEditReplace => "menu.edit.replace";
    MenuEditInsertImage => "menu.edit.insert_image";
    MenuViewOutline => "menu.view.outline";
    MenuViewZoomIn => "menu.view.zoom_in";
    MenuViewZoomOut => "menu.view.zoom_out";
    MenuViewZoomReset => "menu.view.zoom_reset";
    MenuViewFullscreen => "menu.view.fullscreen";
    MenuViewThemeSystem => "menu.view.theme_system";
    MenuViewThemeLight => "menu.view.theme_light";
    MenuViewThemeDark => "menu.view.theme_dark";
    MenuViewSourceMode => "menu.view.source_mode";
    MenuViewFocusMode => "menu.view.focus_mode";
    MenuViewTypewriter => "menu.view.typewriter";
    MenuViewAllowRemoteImages => "menu.view.allow_remote_images";
    MenuViewDocumentStats => "menu.view.document_stats";
    MenuViewSettings => "menu.view.settings";
    MenuHelp => "menu.help";
    MenuHelpAbout => "menu.help.about";
    MenuHelpExportDiagnostics => "menu.help.export_diagnostics";
    MenuHelpCheckUpdate => "menu.help.check_update";

    // ---- 快捷键提示（菜单右侧列） ----
    ShortcutNew => "shortcut.new";
    ShortcutNewWindow => "shortcut.new_window";
    ShortcutOpen => "shortcut.open";
    ShortcutQuickOpen => "shortcut.quick_open";
    ShortcutSave => "shortcut.save";
    ShortcutSaveAs => "shortcut.save_as";
    ShortcutExportHtml => "shortcut.export_html";
    ShortcutExportPdf => "shortcut.export_pdf";
    ShortcutPrint => "shortcut.print";
    ShortcutVersionHistory => "shortcut.version_history";
    ShortcutUndo => "shortcut.undo";
    ShortcutRedo => "shortcut.redo";
    ShortcutCut => "shortcut.cut";
    ShortcutCopy => "shortcut.copy";
    ShortcutCopyCode => "shortcut.copy_code";
    ShortcutPaste => "shortcut.paste";
    ShortcutSelectAll => "shortcut.select_all";
    ShortcutBold => "shortcut.bold";
    ShortcutItalic => "shortcut.italic";
    ShortcutLink => "shortcut.link";
    ShortcutFind => "shortcut.find";
    ShortcutReplace => "shortcut.replace";
    ShortcutInsertImage => "shortcut.insert_image";
    ShortcutOutline => "shortcut.outline";
    ShortcutZoomIn => "shortcut.zoom_in";
    ShortcutZoomOut => "shortcut.zoom_out";
    ShortcutZoomReset => "shortcut.zoom_reset";
    ShortcutFullscreen => "shortcut.fullscreen";
    ShortcutSourceMode => "shortcut.source_mode";
    ShortcutSettings => "shortcut.settings";

    // ---- 菜单禁用原因（禁用项右侧 muted 说明，避免静默变灰） ----
    DisabledNoChanges => "disabled.no_changes";
    DisabledEmptyDocument => "disabled.empty_document";
    DisabledNothingToUndo => "disabled.nothing_to_undo";
    DisabledNothingToRedo => "disabled.nothing_to_redo";
    DisabledNoCodeBlock => "disabled.no_code_block";

    // ---- 窗口标题 / 状态栏 ----
    WindowTitle => "title.window";
    AppTitle => "title.app";
    TitleDirtyPrefix => "title.dirty_prefix";
    TitleExternalChanged => "title.external_changed";
    TitleExternalBackedUp => "title.external_backed_up";
    TitleExternalMissing => "title.external_missing";
    StatusExternalChanged => "status.external_changed";
    StatusExternalBackedUp => "status.external_backed_up";
    StatusExternalMissing => "status.external_missing";
    StatusSourceMode => "status.source_mode";
    StatusUnsaved => "status.unsaved";
    StatusSaved => "status.saved";
    StatusStats => "status.stats";
    StatusWords => "status.words";

    // ---- 快速打开 ----
    QuickOpenPlaceholder => "quick_open.placeholder";
    QuickOpenEmptyNoCandidates => "quick_open.empty.no_candidates";
    QuickOpenEmptyNoMatch => "quick_open.empty.no_match";
    QuickOpenReadFailed => "quick_open.read_failed";
    QuickOpenRecent => "quick_open.recent";

    // ---- 命令面板（Ctrl+Shift+P）：与快速打开共用浮层 ----
    CommandPalettePlaceholder => "command_palette.placeholder";
    CommandPaletteEmpty => "command_palette.empty";

    // ---- 查找替换 ----
    SearchPlaceholder => "search.placeholder";
    SearchReplacePlaceholder => "search.replace_placeholder";
    SearchReplace => "search.replace";
    SearchReplaceAll => "search.replace_all";
    SearchCaseSensitive => "search.case_sensitive";
    SearchRegex => "search.regex";
    SearchRegexError => "search.regex_error";
    SearchCount => "search.count";

    // ---- 版本历史 ----
    HistoryTitle => "history.title";
    HistoryRestore => "history.action.restore";
    HistoryDelete => "history.action.delete";
    HistoryClear => "history.action.clear";
    HistoryClose => "history.action.close";
    HistoryEmpty => "history.empty";
    HistoryEmptyHint => "history.empty_hint";
    HistoryCurrentSuffix => "history.current_suffix";
    HistoryUndoHint => "history.undo_hint";
    HistoryErrorHeadline => "history.error.headline";
    HistoryErrorHint => "history.error.hint";

    // ---- 大纲 ----
    OutlineTitle => "outline.title";
    OutlineEmpty => "outline.empty";

    // ---- 右键菜单 ----
    CtxCut => "ctx.cut";
    CtxCopy => "ctx.copy";
    CtxPaste => "ctx.paste";
    CtxSelectAll => "ctx.select_all";
    CtxOpenInBrowser => "ctx.open_in_browser";
    CtxCopyLink => "ctx.copy_link";
    CtxInsertImage => "ctx.insert_image";
    CtxCopyImagePath => "ctx.copy_image_path";
    CtxCopyCode => "ctx.copy_code";
    CtxReloadImage => "ctx.reload_image";
    CtxAllowRemoteImages => "ctx.allow_remote_images";
    CtxImageMissing => "ctx.image_missing";
    CtxMermaidPreview => "ctx.mermaid.preview";
    CtxMermaidPreviewImage => "ctx.mermaid.preview_image";
    CtxMermaidInsertImage => "ctx.mermaid.insert_image";
    CtxMermaidCopySource => "ctx.mermaid.copy_source";
    CtxMermaidInsertFlowchart => "ctx.mermaid.insert_flowchart";
    CtxMermaidInsertSequence => "ctx.mermaid.insert_sequence";
    CtxMermaidInsertClass => "ctx.mermaid.insert_class";
    CtxFold => "ctx.fold";
    CtxUnfold => "ctx.unfold";
    CtxTableInsertRowAbove => "ctx.table.insert_row_above";
    CtxTableInsertRowBelow => "ctx.table.insert_row_below";
    CtxTableDeleteRow => "ctx.table.delete_row";
    CtxTableInsertColumnLeft => "ctx.table.insert_column_left";
    CtxTableInsertColumnRight => "ctx.table.insert_column_right";
    CtxTableDeleteColumn => "ctx.table.delete_column";
    CtxTableAlignLeft => "ctx.table.align_left";
    CtxTableAlignCenter => "ctx.table.align_center";
    CtxTableAlignRight => "ctx.table.align_right";

    // ---- Callout（内置五类，显示值保持既有英文标签） ----
    CalloutNote => "callout.note";
    CalloutTip => "callout.tip";
    CalloutImportant => "callout.important";
    CalloutWarning => "callout.warning";
    CalloutCaution => "callout.caution";

    // ---- Mermaid 卡片 ----
    MermaidFlowchart => "mermaid.flowchart";
    MermaidSequence => "mermaid.sequence";
    MermaidClass => "mermaid.class";
    MermaidState => "mermaid.state";
    MermaidEr => "mermaid.er";
    MermaidGantt => "mermaid.gantt";
    MermaidPie => "mermaid.pie";
    MermaidUnknown => "mermaid.unknown";
    MermaidBadge => "mermaid.badge";
    MermaidEmptyHint => "mermaid.empty_hint";
    MermaidLoading => "mermaid.loading";

    // ---- 正文降级提示 ----
    BlockOversizeNotice => "doc.block_oversize";
    ImageAltFallback => "doc.image_alt_fallback";

    // ---- 通用按钮 ----
    BtnSave => "button.save";
    BtnDontSave => "button.dont_save";
    BtnCancel => "button.cancel";
    BtnRetry => "button.retry";
    BtnOpenOther => "button.open_other";
    BtnClose => "button.close";
    BtnSaveAs => "button.save_as";
    BtnChangeLocation => "button.change_location";
    BtnReselect => "button.reselect";
    BtnDelete => "button.delete";
    BtnClear => "button.clear";
    BtnConfirm => "button.confirm";
    BtnReload => "button.reload";
    BtnKeepCurrent => "button.keep_current";
    BtnRestoreDefaults => "button.restore_defaults";

    // ---- 保存 / 打开 / 导出 失败与提示 ----
    NoticeWatchUnavailable => "notice.watch_unavailable";
    NoticeConflictNameExhausted => "notice.conflict_name_exhausted";
    NoticeExternalBackupFailed => "notice.external_backup_failed";
    NoticeSaved => "notice.saved";
    NoticeSaveFailed => "notice.save_failed";
    ModalSaveFailedTitle => "modal.save_failed.title";
    ModalSaveFailedBody => "modal.save_failed.body";
    ModalExternalBackupFailBody => "modal.external_backup_fail.body";
    NoticeRecoveryWriteFailed => "notice.recovery_write_failed";
    NoticeFileRestored => "notice.file_restored";
    NoticeExternalChanged => "notice.external_changed";
    NoticeExternalDeleted => "notice.external_deleted";
    NoticeExternalUnreadable => "notice.external_unreadable";
    ModalExternalChangedTitle => "modal.external_changed.title";
    ModalExternalChangedBody => "modal.external_changed.body";
    NoticeExternalReloaded => "notice.external_reloaded";
    NoticeExternalKept => "notice.external_kept";
    NoticeExternalDismissed => "notice.external_dismissed";
    NoticeExportCancelled => "notice.export_cancelled";
    NoticeOutputEmptyDocument => "notice.output_empty_document";
    NoticeExportedHtml => "notice.exported_html";
    NoticeExportFailed => "notice.export_failed";
    NoticeErrorWhileModalOpen => "notice.error_while_modal_open";
    ModalExportFailedTitle => "modal.export_failed.title";
    ModalExportFailedBody => "modal.export_failed.body";
    NoticeSaveAsCancelled => "notice.save_as_cancelled";
    NoticeSavedAs => "notice.saved_as";
    NoticeHistoryMigrationFailed => "notice.history_migration_failed";
    NoticeSnapshotFailed => "notice.snapshot_failed";
    NoticeAssetsMigrationIncomplete => "notice.assets_migration_incomplete";
    NoticeSaveAsFailed => "notice.save_as_failed";
    ModalSaveAsFailedTitle => "modal.save_as_failed.title";
    ModalSaveAsFailedBody => "modal.save_as_failed.body";
    ModalOpenFailedTitle => "modal.open_failed.title";
    ModalOpenFailedBody => "modal.open_failed.body";
    ModalUnsavedTitle => "modal.unsaved.title";
    ModalUnsavedBody => "modal.unsaved.body";
    NoticeCancelled => "notice.cancelled";
    NoticeCancelledWhat => "notice.cancelled_what";
    ActionOpen => "action.open";
    ActionExportHtml => "action.export_html";
    ActionExportPdf => "action.export_pdf";
    ActionPrint => "action.print";
    NoticeSaveIncomplete => "notice.save_incomplete";
    NoticeCancelDirty => "notice.cancel_dirty";
    NoticeOpenFailed => "notice.open_failed";
    NoticeOpened => "notice.opened";
    NoticeNewDraft => "notice.new_draft";

    // ---- 快照 ----
    NoticeSnapshotReadFailed => "notice.snapshot_read_failed";
    NoticeSelectVersion => "notice.select_version";
    NoticeRestoredVersion => "notice.restored_version";
    NoticeSelectVersionToDelete => "notice.select_version_to_delete";
    ModalDeleteSnapshotTitle => "modal.delete_snapshot.title";
    ModalDeleteSnapshotBody => "modal.delete_snapshot.body";
    NoticeDeletedSnapshot => "notice.deleted_snapshot";
    NoticeDeleteSnapshotFailed => "notice.delete_snapshot_failed";
    NoticeNoHistory => "notice.no_history";
    ModalClearHistoryTitle => "modal.clear_history.title";
    ModalClearHistoryBody => "modal.clear_history.body";
    NoticeHistoryCleared => "notice.history_cleared";
    NoticeClearHistoryFailed => "notice.clear_history_failed";

    // ---- 启动 / 配置 ----
    NoticeConfigIgnored => "notice.config_ignored";
    NoticeDiagnosticsSaved => "notice.diagnostics_saved";
    NoticeDiagnosticsFailed => "notice.diagnostics_failed";
    NoticeUpdateOpenFailed => "notice.update_open_failed";
    NoticeConfigInvalid => "notice.config_invalid";
    NoticeRecovered => "notice.recovered";
    RecoveredSaveToDir => "notice.recovered.save_to_dir";
    RecoveredSaveToFile => "notice.recovered.save_to_file";
    RecoveredSaveChooseLocation => "notice.recovered.save_choose_location";
    NoticeTheme => "notice.theme";
    NoticeConfigNotSaved => "notice.config_not_saved";
    ErrEventLoopCreate => "error.event_loop_create";
    ErrEventLoopRun => "error.event_loop_run";
    FatalWindowCreate => "error.window_create";
    FatalWindowCreateDetail => "error.window_create_detail";
    FatalWindowRenderDetail => "error.window_render_detail";
    FatalWindowBusyNext => "error.window_busy_next";
    CliUsage => "cli.usage";
    CliUnknownOption => "cli.unknown_option";
    CliInvalidPath => "cli.invalid_path";
    CliCurrentDir => "cli.current_dir";
    CliPathOutOfBounds => "cli.path_out_of_bounds";

    // ---- 编辑交互提示 ----
    NoticeFullscreenOn => "notice.fullscreen_on";
    NoticeFullscreenOff => "notice.fullscreen_off";
    NoticeZoom => "notice.zoom";
    NoticeImagePasteNeedsFile => "notice.image_paste_needs_file";
    NoticeImageSaveFailed => "notice.image_save_failed";
    NoticeMermaidSnapshotNeedsFile => "notice.mermaid_snapshot_needs_file";
    NoticeMermaidSnapshotSaveFailed => "notice.mermaid_snapshot_save_failed";
    NoticeMermaidSnapshotStale => "notice.mermaid_snapshot_stale";
    NoticeImageReadFailed => "notice.image_read_failed";
    NoticeInsertImageNeedsFile => "notice.insert_image_needs_file";
    NoticeUnsupportedImage => "notice.unsupported_image";
    NoticeFootnoteDefMissing => "notice.footnote_def_missing";
    NoticeFootnoteRefMissing => "notice.footnote_ref_missing";
    NoticeAnchorMissing => "notice.anchor_missing";
    NoticeLinkUnsupported => "notice.link_unsupported";
    NoticeLinkFailed => "notice.link_failed";
    NoticeMermaidLiveOpenFailed => "notice.mermaid_live_open_failed";
    NoticeImageMissing => "notice.image_missing";
    NoticeCodeCopied => "notice.code_copied";
    NoticeCodeBlockRequired => "notice.code_block_required";
    CodeCopyButton => "code.copy_button";
    CodeCopiedButton => "code.copied_button";
    FrontMatterCollapsed => "doc.frontmatter_collapsed";
    NoticeFocusMode => "notice.focus_mode";
    NoticeTypewriterMode => "notice.typewriter_mode";
    NoticeRemoteImageFailed => "notice.remote_image_failed";
    NoticeMermaidRenderFailed => "notice.mermaid_render_failed";
    NoticeMermaidImageInserted => "notice.mermaid_image_inserted";
    NoticeRemoteImagesBlocked => "notice.remote_images_blocked";
    NoticeRemoteImageBlockedRetry => "notice.remote_image_blocked_retry";
    NoticeRemoteImagesAllowed => "notice.remote_images_allowed";
    ConfirmAllowRemoteImagesTitle => "confirm.allow_remote_images.title";
    ConfirmAllowRemoteImagesBody => "confirm.allow_remote_images.body";
    NoticeMermaidSourceTooLarge => "notice.mermaid_source_too_large";
    ToggleOn => "toggle.on";
    ToggleOff => "toggle.off";

    // ---- 拖放 ----
    DropImageNeedsDir => "drop.image_needs_dir";
    DropInsertImage => "drop.insert_image";
    DropOpenDocument => "drop.open_document";

    // ---- 打印 / 导出 ----
    PrintUnsupportedPdf => "print.unsupported_pdf";
    PrintUnsupportedPrint => "print.unsupported_print";
    ImagePreviewTitle => "image.preview_title";
    ImagePreviewHint => "image.preview_hint";
    ImagePreviewUnavailable => "image.preview_unavailable";
    PrintTocTitle => "print.toc_title";
    ExportUntitledPdf => "export.untitled_pdf";
    ExportUntitledHtml => "export.untitled_html";
    ExportUntitledMarkdown => "export.untitled_markdown";
    NoticePrintFailed => "notice.print_failed";
    ModalPrintFailedTitle => "modal.print_failed.title";
    ModalPrintFailedBody => "modal.print_failed.body";
    NoticeExportPdfFailed => "notice.export_pdf_failed";
    ModalExportPdfFailedTitle => "modal.export_pdf_failed.title";
    ModalExportPdfFailedBody => "modal.export_pdf_failed.body";

    // ---- 平台层（打印 / PDF） ----
    PrintNoPrinterContext => "print.no_printer_context";
    PrintSentPagesUnified => "print.sent_pages_unified";
    PrintUnifiedFallback => "print.unified_fallback";
    PrintSentPagesScreen => "print.sent_pages_screen";
    PrintExportCancelled => "print.export_cancelled";
    PrintErrStartJob => "print.err.start_job";
    PrintErrCupsUnavailable => "print.err.cups_unavailable";
    PrintErrCupsSpawn => "print.err.cups_spawn";
    PrintErrCupsRejected => "print.err.cups_rejected";
    PrintErrInterruptedPartial => "print.err.interrupted_partial";
    PrintErrInterruptedNewPage => "print.err.interrupted_new_page";
    PrintErrInterruptedEnd => "print.err.interrupted_end";
    PrintErrBackupOld => "print.err.backup_old";
    PrintErrWriteTarget => "print.err.write_target";
    PrintErrNoCjkFont => "print.err.no_cjk_font";
    PrintErrDocEmpty => "print.err.doc_empty";
    PrintErrNoPrintablePages => "print.err.no_printable_pages";
    PrintErrNoExportPages => "print.err.no_export_pages";
    PrintErrPdfTooLarge => "print.err.pdf_too_large";
    PrintErrWriteTemp => "print.err.write_temp";
    PrintErrReplaceTarget => "print.err.replace_target";
    PrintExportedPdf => "print.exported_pdf";
    PrintDocumentName => "print.document_name";

    // ---- 文件关联 / 启动对话框 ----
    AssocTitle => "assoc.title";
    AssocFailedTitle => "assoc.failed_title";
    MainOpenFailedTitle => "main.open_failed_title";
    AssocLocateExe => "assoc.err.locate_exe";
    AssocExeNotUtf8 => "assoc.err.exe_not_utf8";
    AssocUnsupported => "assoc.err.unsupported";
    AssocErrWithCode => "assoc.err.with_code";
    AssocOpenKeyFailed => "assoc.err.open_key";
    AssocCreateKeyFailed => "assoc.err.create_key";
    AssocWriteValueFailed => "assoc.err.write_value";
    AssocReadValueFailed => "assoc.err.read_value";
    AssocDeleteValueFailed => "assoc.err.delete_value";
    AssocDeleteKeyFailed => "assoc.err.delete_key";
    AssocMarkdownDescription => "assoc.description";
    AssocDefaultSet => "assoc.note.default_set";
    AssocDefaultOther => "assoc.note.default_other";
    AssocIconKept => "assoc.note.icon_kept";
    AssocRegisterKept => "assoc.note.register_kept";
    AssocUnregisterKept => "assoc.note.unregister_kept";
    AssocProgIdDescription => "assoc.item.prog_id_description";
    AssocOpenCommand => "assoc.item.open_command";
    AssocAppIcon => "assoc.item.app_icon";
    AssocOpenWithEntry => "assoc.item.open_with_entry";
    AssocMarkdownDefault => "assoc.item.markdown_default";
    AssocManualDefault => "assoc.note.manual_default";
    AssocRegisteredBody => "assoc.registered_body";
    AssocUnregisteredBody => "assoc.unregistered_body";

    // ---- 系统对话框 ----
    DialogFilterMarkdown => "dialog.filter.markdown";
    DialogFilterImage => "dialog.filter.image";
    DialogOpenMarkdown => "dialog.title.open_markdown";
    DialogSaveMarkdown => "dialog.title.save_markdown";
    DialogInsertImage => "dialog.title.insert_image";
    DialogExportPdf => "dialog.title.export_pdf";
    DialogExportHtml => "dialog.title.export_html";
    DialogFilterPdf => "dialog.filter.pdf";
    DialogFilterHtml => "dialog.filter.html";
    DialogFilterAllFiles => "dialog.filter.all_files";
    DialogFilterMarkdownLabel => "dialog.filter.markdown_label";
    DialogFilterMarkdownPattern => "dialog.filter.markdown_pattern";
    DialogFilterPdfPattern => "dialog.filter.pdf_pattern";
    DialogFilterHtmlPattern => "dialog.filter.html_pattern";
    DialogExportDiagnostics => "dialog.title.export_diagnostics";
    DialogFilterText => "dialog.filter.text";
    DialogFilterTextPattern => "dialog.filter.text_pattern";

    // ---- 关于 ----
    AboutTitle => "about.title";
    AboutOpenHomepage => "about.open_homepage";

    // ---- 打开失败说明 ----
    OpenFailNotUtf8 => "open_failure.not_utf8";
    OpenFailNotUtf8Next => "open_failure.not_utf8_next";
    OpenFailNotFound => "open_failure.not_found";
    OpenFailNotFoundNext => "open_failure.not_found_next";
    OpenFailDenied => "open_failure.denied";
    OpenFailDeniedNext => "open_failure.denied_next";
    OpenFailOther => "open_failure.other";
    OpenFailOtherNext => "open_failure.other_next";
    OpenFailBody => "open_failure.body";
    ErrBitmapSizeMismatch => "error.bitmap_size_mismatch";
    ErrMathFontUnavailable => "error.math_font_unavailable";
    ErrPngOutputOverflow => "error.png_output_overflow";
    ErrPngBitDepth => "error.png_bit_depth";
    ErrIndexedPng => "error.indexed_png";
    ErrIoCreateDir => "error.io_create_dir";
    ErrIoWriteFile => "error.io_write_file";
    ErrNoConfigDir => "error.no_config_dir";
    ErrConfigNotUtf8 => "error.config_not_utf8";
    ErrNotUtf8 => "error.not_utf8";
    ErrNoDataDir => "error.no_data_dir";
    ErrUnsupportedImage => "error.unsupported_image";
    ErrUrlUnsupported => "error.url_unsupported";
    ErrSnapshotDirCreate => "error.snapshot_dir_create";
    ErrSnapshotWrite => "error.snapshot_write";
    ErrSnapshotRead => "error.snapshot_read";
    ErrSnapshotMeta => "error.snapshot_meta";
    ErrSnapshotUtf8 => "error.snapshot_utf8";
    ErrSnapshotDelete => "error.snapshot_delete";
    ErrHistoryClear => "error.history_clear";
    ErrSnapshotMigrate => "error.snapshot_migrate";
    ErrFontRead => "error.font_read";
    ErrFontParse => "error.font_parse";
    ErrExportDraftNoPath => "error.export_draft_no_path";
    ErrFontSubset => "error.font_subset";
    ErrShellProtocol => "error.shell_protocol";
    ErrShellExecute => "error.shell_execute";
    ErrWatchInit => "error.watch_init";
    ErrWatchPath => "error.watch_path";
    ErrHresult => "error.hresult";
    ErrImageSizeInvalid => "error.image_size_invalid";
    ErrImageTooLarge => "error.image_too_large";
    ErrPdfNoDocPath => "error.pdf_no_doc_path";
    ErrPdfImageEmpty => "error.pdf_image_empty";
    ErrMathRendererUnavailable => "error.math_renderer_unavailable";
    ErrMathRendererInternal => "error.math_renderer_internal";
    ErrMathRenderEmpty => "error.math_render_empty";
    MathRenderFailedHint => "math.render_failed_hint";
    WicCreateFactory => "wic.create_factory";
    WicComInit => "wic.com_init";
    WicFactoryNull => "wic.factory_null";
    WicDecoderNull => "wic.decoder_null";
    WicOpenDecoder => "wic.open_decoder";
    WicReadFrame => "wic.read_frame";
    WicFrameNull => "wic.frame_null";
    WicCreateConverter => "wic.create_converter";
    WicConverterNull => "wic.converter_null";
    WicConvertPixels => "wic.convert_pixels";
    WicReadSize => "wic.read_size";
    WicReadPixels => "wic.read_pixels";

    // ---- 平台层（启动 / IPC / HTTP） ----
    IpcPathAbsolute => "ipc.path_absolute";
    IpcPathUtf8 => "ipc.path_utf8";
    IpcPathInvalid => "ipc.path_invalid";
    IpcPathTooLong => "ipc.path_too_long";
    IpcConnectPrimary => "ipc.connect_primary";
    IpcUnknown => "ipc.unknown";
    IpcUnsupported => "ipc.unsupported";
    HttpUrlEmpty => "http.url_empty";
    HttpUrlTooLong => "http.url_too_long";
    HttpUrlControl => "http.url_control";
    HttpUrlMissingScheme => "http.url_missing_scheme";
    HttpUnsupportedScheme => "http.unsupported_scheme";
    HttpUrlMissingHost => "http.url_missing_host";
    HttpUrlUserInfo => "http.url_user_info";
    HttpIpv6MissingBracket => "http.ipv6_missing_bracket";
    HttpHostTrailingChars => "http.host_trailing_chars";
    HttpIpv6NeedsBrackets => "http.ipv6_needs_brackets";
    HttpPortEmpty => "http.port_empty";
    HttpPortInvalid => "http.port_invalid";
    HttpPortOutOfRange => "http.port_out_of_range";
    HttpHostInvalidChars => "http.host_invalid_chars";
    HttpIpv6Invalid => "http.ipv6_invalid";
    HttpLocalhostBlocked => "http.localhost_blocked";
    HttpPrivateAddressBlocked => "http.private_address_blocked";
    HttpNumericHostBlocked => "http.numeric_host_blocked";
    HttpHostInvalid => "http.host_invalid";
    HttpRedirectEmpty => "http.redirect_empty";
    HttpRedirectTooMany => "http.redirect_too_many";
    HttpRedirectMissingLocation => "http.redirect_missing_location";
    HttpRedirectDowngrade => "http.redirect_downgrade";
    HttpErrWithCode => "http.err_with_code";
    HttpOpOpenSession => "http.op.open_session";
    HttpOpConnect => "http.op.connect";
    HttpOpCreateRequest => "http.op.create_request";
    HttpOpSetTimeouts => "http.op.set_timeouts";
    HttpOpConfigureRequest => "http.op.configure_request";
    HttpOpSendRequest => "http.op.send_request";
    HttpOpReceiveResponse => "http.op.receive_response";
    HttpOpReadStatus => "http.op.read_status";
    HttpOpReadBody => "http.op.read_body";
    HttpResponseTooLarge => "http.response_too_large";
    HttpResponseEmpty => "http.response_empty";
    HttpTimeout => "http.total_timeout";
    HttpTempWriteFailed => "http.temp_write_failed";

    // ---- 设置模态 ----
    ModalSettingsTitle => "modal.settings.title";
    SettingsThemeMode => "settings.theme_mode";
    SettingsFollowSystem => "settings.follow_system";
    SettingsLight => "settings.light";
    SettingsDark => "settings.dark";
    SettingsUiLanguage => "settings.ui_language";
    SettingsLangAuto => "settings.lang_auto";
    SettingsLangZhCn => "settings.lang_zh_cn";
    SettingsLangEnUs => "settings.lang_en_us";
    SettingsDocFontSize => "settings.doc_font_size";
    SettingsDocLineHeight => "settings.doc_line_height";
    SettingsDocFontFamily => "settings.doc_font_family";
    SettingsDocMargin => "settings.doc_margin";
    SettingsMarginCompact => "settings.margin_compact";
    SettingsMarginStandard => "settings.margin_standard";
    SettingsMarginRelaxed => "settings.margin_relaxed";
    SettingsMarginFull => "settings.margin_full";
    SettingsMarginCustom => "settings.margin_custom";
    SettingsDocMarginPx => "settings.doc_margin_px";
    SettingsFontSystem => "settings.font_system";
    SettingsFontSans => "settings.font_sans";
    SettingsFontSerif => "settings.font_serif";
    SettingsFontMono => "settings.font_mono";
    SettingsFontSearch => "settings.font_search";
    SettingsFontNoMatch => "settings.font_no_match";
    SettingsFontMissingCjk => "settings.font_missing_cjk";
    SettingsAllowRemoteImages => "settings.allow_remote_images";
    SettingsWindowGeom => "settings.window_geom";
    SettingsWindowGeomNone => "settings.window_geom_none";
    SettingsResetWindowGeom => "settings.reset_window_geom";
    SettingsExportPageNumbers => "settings.export_page_numbers";
    SettingsExportToc => "settings.export_toc";
    SettingsExportMarginMm => "settings.export_margin_mm";
    SettingsTabWidth => "settings.tab_width";
    SettingsSourcePlainLines => "settings.source_plain_lines";
    SettingsFocusDim => "settings.focus_dim";
    NoticeSettingsSaved => "notice.settings_saved";
    NoticeUiLanguageRestart => "notice.ui_language_restart";
    NoticeSettingsSaveFailed => "notice.settings_save_failed";

    // ---- 首跑欢迎文档 ----
    DocEmptyHint => "doc.empty_hint";
    SampleWelcome => "doc.sample_welcome";

    // ---- 关于 ----
    AboutBody => "about.body";
    AboutUnavailable => "about.unavailable";

    // ---- 配置文件 ----
    ConfigHeader => "config.header";

    // ---- 导出兜底 ----
    ExportMermaidUnavailable => "export.mermaid_unavailable";

    // ---- 致命启动错误 ----
    FatalErrorBody => "error.fatal_body";

    // ---- 文件关联列表分隔符 ----
    AssocListSeparator => "assoc.list_separator";
}
