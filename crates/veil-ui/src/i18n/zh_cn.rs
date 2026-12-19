//! zh-CN 默认词条表（顺序与 `Key` 枚举一致）。

use super::key::Key;

/// zh-CN 默认词条表（顺序与枚举一致）。
macro_rules! zh_entries {
    ($($variant:ident => $zh:literal;)*) => {
        pub const ZH_CN: &[(Key, &'static str)] = &[
            $((Key::$variant, $zh),)*
        ];
    };
}

zh_entries! {
    // ---- 通用 ----
    Empty => "";
    UntitledDraft => "未命名草稿";
    MenuCurrent => "当前";

    // ---- 菜单 ----
    MenuFile => "文件";
    MenuEdit => "编辑";
    MenuView => "视图";
    MenuFileNew => "新建";
    MenuFileNewWindow => "新建窗口";
    MenuFileOpen => "打开…";
    MenuFileQuickOpen => "快速打开";
    MenuFileSave => "保存";
    MenuFileSaveAs => "另存为…";
    MenuFileExportHtml => "导出 HTML…";
    MenuFileExportPdf => "导出 PDF…";
    MenuFilePrint => "打印…";
    MenuFileVersionHistory => "版本历史";
    MenuFileQuit => "关闭窗口";
    MenuEditUndo => "撤销";
    MenuEditRedo => "重做";
    MenuEditCut => "剪切";
    MenuEditCopy => "复制";
    MenuEditPaste => "粘贴";
    MenuEditSelectAll => "全选";
    MenuEditBold => "加粗";
    MenuEditItalic => "斜体";
    MenuEditLink => "链接";
    MenuEditCopyCode => "复制代码块";
    MenuEditFind => "查找";
    MenuEditReplace => "替换";
    MenuEditInsertImage => "插入图片…";
    MenuViewOutline => "大纲";
    MenuViewZoomIn => "放大";
    MenuViewZoomOut => "缩小";
    MenuViewZoomReset => "还原缩放";
    MenuViewFullscreen => "全屏";
    MenuViewThemeSystem => "跟随系统";
    MenuViewThemeLight => "浅色";
    MenuViewThemeDark => "深色";
    MenuViewSourceMode => "源码模式";
    MenuViewFocusMode => "专注模式";
    MenuViewTypewriter => "打字机模式";
    MenuViewAllowRemoteImages => "允许远程图片";
    MenuViewDocumentStats => "文档统计（字数/行列）";
    MenuViewSettings => "设置…";
    MenuHelp => "帮助";
    MenuHelpAbout => "关于 Veil";
    MenuHelpExportDiagnostics => "导出诊断信息…";
    MenuHelpCheckUpdate => "检查更新";

    // ---- 快捷键提示（菜单右侧列） ----
    ShortcutNew => "Ctrl+N";
    ShortcutNewWindow => "Ctrl+Shift+N";
    ShortcutOpen => "Ctrl+O";
    ShortcutQuickOpen => "Ctrl+P";
    ShortcutSave => "Ctrl+S";
    ShortcutSaveAs => "Ctrl+Shift+S";
    ShortcutExportHtml => "Ctrl+E";
    ShortcutExportPdf => "Ctrl+Shift+E";
    ShortcutPrint => "Ctrl+Alt+P";
    ShortcutVersionHistory => "Ctrl+Shift+H";
    ShortcutUndo => "Ctrl+Z";
    ShortcutRedo => "Ctrl+Shift+Z";
    ShortcutCut => "Ctrl+X";
    ShortcutCopy => "Ctrl+C";
    ShortcutCopyCode => "Ctrl+Shift+C";
    ShortcutPaste => "Ctrl+V";
    ShortcutSelectAll => "Ctrl+A";
    ShortcutBold => "Ctrl+B";
    ShortcutItalic => "Ctrl+I";
    ShortcutLink => "Ctrl+K";
    ShortcutFind => "Ctrl+F";
    ShortcutReplace => "Ctrl+H";
    ShortcutInsertImage => "Ctrl+Shift+I";
    ShortcutOutline => "Ctrl+Shift+O";
    ShortcutZoomIn => "Ctrl+=";
    ShortcutZoomOut => "Ctrl+-";
    ShortcutZoomReset => "Ctrl+0";
    ShortcutFullscreen => "F11";
    ShortcutSourceMode => "Ctrl+/";
    ShortcutSettings => "Ctrl+,";

    // ---- 菜单禁用原因（禁用项右侧 muted 说明，避免静默变灰） ----
    DisabledNoChanges => "没有需要保存的更改";
    DisabledEmptyDocument => "空文档没有可导出的内容";
    DisabledNothingToUndo => "没有可撤销的操作";
    DisabledNothingToRedo => "没有可重做的操作";
    DisabledNoCodeBlock => "光标不在代码块内";

    // ---- 窗口标题 / 状态栏 ----
    WindowTitle => "veil — {}";
    AppTitle => "veil";
    TitleDirtyPrefix => "* ";
    TitleExternalChanged => " (外部修改)";
    TitleExternalBackedUp => " (外部修改已备份)";
    TitleExternalMissing => " (文件缺失)";
    StatusExternalChanged => "（外部修改）";
    StatusExternalBackedUp => "（外部修改已备份）";
    StatusExternalMissing => "（文件缺失）";
    StatusSourceMode => "（源码模式）";
    StatusUnsaved => " · 未保存";
    StatusSaved => " · 已保存 {}";
    StatusStats => "{} 字 · 行 {}，列 {}";
    StatusWords => "{} 字";

    // ---- 快速打开 ----
    QuickOpenPlaceholder => "快速打开：输入文件名，回车打开";
    QuickOpenEmptyNoCandidates => "暂无最近文件或同目录 Markdown";
    QuickOpenEmptyNoMatch => "无匹配文件";
    QuickOpenReadFailed => "无法读取目录；按 Esc 关闭后重试";
    QuickOpenRecent => "最近";

    // ---- 命令面板（Ctrl+Shift+P）：与快速打开共用浮层 ----
    CommandPalettePlaceholder => "命令面板：输入命令，回车执行";
    CommandPaletteEmpty => "无匹配命令";

    // ---- 查找替换 ----
    SearchPlaceholder => "查找";
    SearchReplacePlaceholder => "替换为";
    SearchReplace => "替换";
    SearchReplaceAll => "全部";
    SearchCaseSensitive => "Aa";
    SearchRegex => ".*";
    SearchRegexError => "正则错误";
    SearchCount => "{}/{}";

    // ---- 版本历史 ----
    HistoryTitle => "版本历史";
    HistoryRestore => "恢复此版本";
    HistoryDelete => "删除快照";
    HistoryClear => "清空历史";
    HistoryClose => "关闭";
    HistoryEmpty => "暂无版本历史";
    HistoryEmptyHint => "保存前会自动留档旧版本";
    HistoryCurrentSuffix => " · 当前";
    HistoryUndoHint => "恢复后可 Ctrl+Z 撤销";
    HistoryErrorHeadline => "读取历史失败：{}";
    HistoryErrorHint => "可关闭面板后重试";

    // ---- 大纲 ----
    OutlineTitle => "大纲";
    OutlineEmpty => "无标题";

    // ---- 右键菜单 ----
    CtxCut => "剪切";
    CtxCopy => "复制";
    CtxPaste => "粘贴";
    CtxSelectAll => "全选";
    CtxOpenInBrowser => "在浏览器中打开";
    CtxCopyLink => "复制链接地址";
    CtxInsertImage => "插入图片…";
    CtxCopyImagePath => "复制图片路径";
    CtxCopyCode => "复制代码块";
    CtxReloadImage => "重新加载图片";
    CtxAllowRemoteImages => "允许远程图片（全局）…";
    CtxImageMissing => "图片文件缺失（当前显示替代文本）";
    CtxMermaidPreview => "在 mermaid.live 打开（复制源码）";
    CtxMermaidPreviewImage => "预览当前源码图";
    CtxMermaidInsertImage => "插入本地图片快照（保留源码）";
    CtxMermaidCopySource => "复制源码";
    CtxMermaidInsertFlowchart => "插入流程图模板";
    CtxMermaidInsertSequence => "插入时序图模板";
    CtxMermaidInsertClass => "插入类图模板";
    CtxFold => "折叠";
    CtxUnfold => "展开";
    CtxTableInsertRowAbove => "上方插入行";
    CtxTableInsertRowBelow => "下方插入行";
    CtxTableDeleteRow => "删除行";
    CtxTableInsertColumnLeft => "左侧插入列";
    CtxTableInsertColumnRight => "右侧插入列";
    CtxTableDeleteColumn => "删除列";
    CtxTableAlignLeft => "左对齐";
    CtxTableAlignCenter => "居中";
    CtxTableAlignRight => "右对齐";

    // ---- Callout（内置五类，显示值保持既有英文标签） ----
    CalloutNote => "Note";
    CalloutTip => "Tip";
    CalloutImportant => "Important";
    CalloutWarning => "Warning";
    CalloutCaution => "Caution";

    // ---- Mermaid 卡片 ----
    MermaidFlowchart => "流程图";
    MermaidSequence => "时序图";
    MermaidClass => "类图";
    MermaidState => "状态图";
    MermaidEr => "ER图";
    MermaidGantt => "甘特图";
    MermaidPie => "饼图";
    MermaidUnknown => "mermaid";
    MermaidBadge => "◈ {}";
    MermaidEmptyHint => "空 Mermaid 块 — 点击插入模板";
    MermaidLoading => "渲染中…";

    // ---- 正文降级提示 ----
    BlockOversizeNotice => "该块约 {} MB，超出单块渲染上限，后续内容未渲染；源码完整保留";
    ImageAltFallback => "[图片]";

    // ---- 通用按钮 ----
    BtnSave => "保存";
    BtnDontSave => "不保存";
    BtnCancel => "取消";
    BtnRetry => "重试";
    BtnOpenOther => "打开其他文件";
    BtnClose => "关闭";
    BtnSaveAs => "另存为";
    BtnChangeLocation => "换一个位置";
    BtnReselect => "重新选择";
    BtnDelete => "删除";
    BtnClear => "清空";
    BtnConfirm => "确定";
    BtnReload => "重新加载";
    BtnKeepCurrent => "保留当前";
    BtnRestoreDefaults => "恢复默认";

    // ---- 保存 / 打开 / 导出 失败与提示 ----
    NoticeWatchUnavailable => "文件监听不可用: {}；下一步：重新打开该文件即可再次尝试";
    NoticeConflictNameExhausted => "冲突副本名已耗尽；下一步：清理同目录下的冲突副本，或另存到其他位置";
    NoticeExternalBackupFailed => "外部版本备份失败：取消保存 {}；下一步：可检查磁盘空间或权限后重试保存，或另存为";
    NoticeSaved => "已保存：{}";
    NoticeSaveFailed => "保存失败：{}；下一步：可 Ctrl+S 重试，或 Ctrl+Shift+S 另存为";
    ModalSaveFailedTitle => "保存失败";
    ModalSaveFailedBody => "{}\n\n原因：{}\n\n下一步：可重试本次保存，或用「另存为」写入其他位置；当前修改仍保留在编辑器中。";
    ModalExternalBackupFailBody => "{}\n\n原因：外部版本备份失败（{}）。\n\n下一步：为避免覆盖外部修改，本次保存已取消；可重试或「另存为」写入其他位置。";
    NoticeRecoveryWriteFailed => "崩溃恢复写入失败：{}；下一步：可检查磁盘空间或权限后重试";
    NoticeFileRestored => "文件已恢复：{}";
    NoticeExternalChanged => "检测到外部修改：保存时将先备份磁盘版本";
    NoticeExternalDeleted => "文件已被外部删除；编辑器中内容仍在，下一步：可继续编辑，或用「另存为」保存到新位置";
    NoticeExternalUnreadable => "文件暂不可读（可能被外部程序占用）；编辑器中内容仍在，下一步：可继续编辑或另存为";
    ModalExternalChangedTitle => "「{}」已被外部修改";
    ModalExternalChangedBody => "磁盘文件已被其他程序修改。重新加载将丢弃未保存的修改；保留当前可继续编辑，保存时会先备份磁盘版本。";
    NoticeExternalReloaded => "已重新加载外部修改：{}";
    NoticeExternalKept => "已保留当前内容；保存时将先备份磁盘版本";
    NoticeExternalDismissed => "已取消：外部修改仍待处理";
    NoticeExportCancelled => "导出已取消";
    NoticeOutputEmptyDocument => "空文档没有可导出或打印的内容";
    NoticeExportedHtml => "已导出 HTML：{}";
    NoticeExportFailed => "导出失败：{}；下一步：可重试导出，或检查目标目录是否可写后换一个位置";
    NoticeErrorWhileModalOpen => "{}：{}；下一步：请先关闭当前弹窗，再重试";
    ModalExportFailedTitle => "导出失败";
    ModalExportFailedBody => "{}\n\n原因：{}\n\n下一步：可重试导出，或取消后检查目标目录是否可写。";
    NoticeSaveAsCancelled => "另存为已取消";
    NoticeSavedAs => "已另存为：{}";
    NoticeHistoryMigrationFailed => "文档已保存到：{}；但版本历史迁移失败（{}），旧历史仍保留在临时会话目录；下一步：可检查磁盘空间或权限后重试保存";
    NoticeSnapshotFailed => "版本历史写入失败：{}（正文已保留）；下一步：可检查磁盘空间或写入权限后重试保存";
    NoticeAssetsMigrationIncomplete => "已另存为：{}；有 {} 个相对图片资产未能迁移（源缺失或复制失败），新位置可能显示断图；下一步：请检查源图片是否仍存在，并把缺失图片复制到新位置";
    NoticeSaveAsFailed => "另存为失败：{}；下一步：可 Ctrl+Shift+S 重试或换一个位置";
    ModalSaveAsFailedTitle => "另存为失败";
    ModalSaveAsFailedBody => "{}\n\n原因：{}\n\n下一步：可重试写入同一位置，或换一个目录另存；当前修改仍保留在编辑器中。";
    ModalOpenFailedTitle => "打开失败";
    ModalOpenFailedBody => "{}\n\n原因：{}\n\n下一步：可重试读取同一文件，或重新选择其他文件；当前文档内容未被改动。";
    ModalUnsavedTitle => "是否保存对「{}」的更改？";
    ModalUnsavedBody => "「保存」：把本次修改写回原文件。\n「不保存」：丢弃本次修改，关闭后无法恢复。\n「取消」：返回文档继续编辑。";
    NoticeCancelled => "已取消操作";
    NoticeCancelledWhat => "已取消{}";
    ActionOpen => "打开";
    ActionExportHtml => "导出 HTML";
    ActionExportPdf => "导出 PDF";
    ActionPrint => "打印";
    NoticeSaveIncomplete => "保存未完成（失败或取消），操作已取消；下一步：可重试保存，或检查失败原因后重试";
    NoticeCancelDirty => "已取消：当前文档仍有未保存的修改";
    NoticeOpenFailed => "打开失败：{}；下一步：可确认文件存在且有读取权限后重试，或重新选择文件";
    NoticeOpened => "已打开：{}";
    NoticeNewDraft => "已新建空白文档";

    // ---- 快照 ----
    NoticeSnapshotReadFailed => "读取快照失败：{}；下一步：可关闭版本历史后重试，或检查快照文件是否被占用";
    NoticeSelectVersion => "请先选择一个版本";
    NoticeRestoredVersion => "已恢复该版本（Ctrl+Z 可撤销）";
    NoticeSelectVersionToDelete => "请先选择要删除的版本";
    ModalDeleteSnapshotTitle => "删除版本快照";
    ModalDeleteSnapshotBody => "{}（{}）\n\n将永久删除该版本，此操作不可撤销。\n\n下一步：确认删除，或取消保留。";
    NoticeDeletedSnapshot => "已删除该版本快照";
    NoticeDeleteSnapshotFailed => "删除快照失败：{}；下一步：可检查磁盘空间或文件是否被占用后重试";
    NoticeNoHistory => "暂无版本历史可清空";
    ModalClearHistoryTitle => "清空版本历史";
    ModalClearHistoryBody => "将永久删除本文档的全部 {} 份历史快照。\n\n此操作不可撤销；当前文档内容不受影响。\n\n下一步：确认清空，或取消保留。";
    NoticeHistoryCleared => "已清空版本历史（{} 份）";
    NoticeClearHistoryFailed => "清空历史失败：{}；下一步：可检查磁盘空间或文件是否被占用后重试";

    // ---- 启动 / 配置 ----
    NoticeConfigIgnored => "配置有 {} 处无法识别，已忽略";
    NoticeDiagnosticsSaved => "已导出诊断信息：{}";
    NoticeDiagnosticsFailed => "导出诊断信息失败：{}";
    NoticeUpdateOpenFailed => "无法打开更新页面：{}";
    NoticeConfigInvalid => "配置文件无效，已用默认主题: {}；下一步：修正配置文件后重启应用，或删除配置文件以恢复默认设置";
    NoticeRecovered => "已从崩溃恢复「{}」的未保存内容；恢复时间 {}。当前内容尚未保存，按 Ctrl+S 保存（{}）";
    RecoveredSaveToDir => "写回原文件所在目录「{}」";
    RecoveredSaveToFile => "写回原文件";
    RecoveredSaveChooseLocation => "选择新的保存位置";
    NoticeTheme => "主题：{}";
    NoticeConfigNotSaved => "配置未保存：{}；下一步：可检查配置目录的写入权限或磁盘空间后重试";
    ErrEventLoopCreate => "创建事件循环失败: {}；请重启应用；若仍失败，检查图形环境或重新安装";
    ErrEventLoopRun => "事件循环错误: {}；请重启应用；若仍失败，检查图形环境或重新安装";
    FatalWindowCreate => "无法创建窗口：图形环境不可用；请重启应用；若仍失败，检查图形环境或重新安装";
    FatalWindowCreateDetail => "创建窗口失败：{}";
    FatalWindowRenderDetail => "创建呈现上下文失败：{}";
    FatalWindowBusyNext => "请关闭一个窗口后重试；现有文档不会被关闭。";
    CliUsage => "用法: veil [--new-window] [路径]";
    CliUnknownOption => "未知参数：{}；{}；下一步：请检查参数拼写，或按上面的用法重新运行";
    CliInvalidPath => "文档路径无效；下一步：请检查路径是否存在、是否为空，修正后重新运行";
    CliCurrentDir => "无法确定当前目录: {}；下一步：请改用绝对路径重新运行";
    CliPathOutOfBounds => "文档路径越界；下一步：请检查路径中的「..」并使用绝对路径重新运行";

    // ---- 编辑交互提示 ----
    NoticeFullscreenOn => "全屏（F11 退出）";
    NoticeFullscreenOff => "已退出全屏";
    NoticeZoom => "缩放 {}%";
    NoticeImagePasteNeedsFile => "插入图片需要先保存文档";
    NoticeImageSaveFailed => "图片保存失败：{}；下一步：检查目标目录是否可写，或另存文档后重试";
    NoticeMermaidSnapshotNeedsFile => "Mermaid 快照未插入：请先保存文档，再写入本地图片";
    NoticeMermaidSnapshotSaveFailed => "Mermaid 快照保存失败，未修改原文：{}；下一步：可检查目标目录是否可写后重新插入快照";
    NoticeMermaidSnapshotStale => "Mermaid 源码已变化或文档已切换，快照未插入（正文未修改）；下一步：请重新预览图表并再次插入快照";
    NoticeImageReadFailed => "图片读取失败：{}；下一步：检查文件是否存在、是否有读取权限，然后重新加载图片";
    NoticeInsertImageNeedsFile => "插入图片需要先保存文档";
    NoticeUnsupportedImage => "所选文件不是支持的图片格式；下一步：改用 PNG/JPEG/WebP 等支持的格式";
    NoticeFootnoteDefMissing => "未找到脚注定义；下一步：检查脚注名称是否与引用一致";
    NoticeFootnoteRefMissing => "未找到脚注引用；下一步：检查脚注名称是否与定义一致";
    NoticeAnchorMissing => "未找到锚点；下一步：检查锚点名称是否与标题一致";
    NoticeLinkUnsupported => "无法打开链接：不支持的链接地址 {}；下一步：改用 http/https 链接，或复制到浏览器打开";
    NoticeLinkFailed => "无法打开链接：{}；下一步：检查系统默认浏览器，或复制链接手动打开";
    NoticeMermaidLiveOpenFailed => "无法打开 mermaid.live：{}。Mermaid 源码已复制；下一步：请手动打开 https://mermaid.live/ 并粘贴源码";
    NoticeImageMissing => "图片文件缺失，已显示替代文本：{}；下一步：右键可重新加载图片或复制图片路径";
    NoticeCodeCopied => "已复制代码块";
    NoticeCodeBlockRequired => "光标不在代码块内";
    CodeCopyButton => "复制";
    CodeCopiedButton => "已复制";
    FrontMatterCollapsed => "Front Matter";
    NoticeFocusMode => "专注模式：{}";
    NoticeTypewriterMode => "打字机模式：{}";
    NoticeRemoteImageFailed => "部分远程图片加载失败，已显示替代文本；下一步：检查链接是否有效，或右键重新加载图片";
    NoticeMermaidRenderFailed => "图表渲染失败：{}；下一步：请检查 Mermaid 语法后重新预览";
    NoticeMermaidImageInserted => "已插入本地图片快照；上方 Mermaid 源码块仍是活预览，快照不会随源码更新：{}";
    NoticeRemoteImagesBlocked => "已阻止远程图片";
    NoticeRemoteImageBlockedRetry => "已阻止远程图片；下一步：在「视图 → 允许远程图片」（或设置）中开启后重试";
    NoticeRemoteImagesAllowed => "已允许远程图片";
    ConfirmAllowRemoteImagesTitle => "允许远程图片（全局）";
    ConfirmAllowRemoteImagesBody => "允许后，文档中的远程图片会向外部服务器发起请求（可能暴露你的网络地址与访问时间）。\n\n这是一次全局设置；确定允许吗？";
    NoticeMermaidSourceTooLarge => "Mermaid 源码超过 128 KiB，已跳过渲染";
    ToggleOn => "开";
    ToggleOff => "关";

    // ---- 拖放 ----
    DropImageNeedsDir => "「{}」无法插入：请先保存文档";
    DropInsertImage => "松开以插入图片：{}";
    DropOpenDocument => "松开以打开文档：{}";

    // ---- 打印 / 导出 ----
    PrintUnsupportedPdf => "当前平台暂不支持导出 PDF；可改用「导出 HTML」，或改在支持打印的平台上重试";
    PrintUnsupportedPrint => "当前平台暂不支持打印；可改用「导出 PDF」，保存后从阅读器打印";
    ImagePreviewTitle => "图片预览 · {} · {}";
    ImagePreviewHint => "滚轮/方向键平移 · Ctrl+滚轮或 +/- 缩放 · 0 适应窗口 · Esc 或点击遮罩关闭";
    ImagePreviewUnavailable => "图片无法显示";
    PrintTocTitle => "目录";
    ExportUntitledPdf => "未命名.pdf";
    ExportUntitledHtml => "未命名.html";
    ExportUntitledMarkdown => "未命名.md";
    NoticePrintFailed => "打印失败：{}；下一步：可重试打印，或检查打印机是否联机、驱动是否正常后重试";
    ModalPrintFailedTitle => "打印失败";
    ModalPrintFailedBody => "原因：{}\n\n下一步：可重试重新打开打印对话框，或检查打印机是否联机、驱动是否正常。";
    NoticeExportPdfFailed => "导出 PDF 失败：{}；下一步：可重试导出，或检查目标目录是否可写、文件是否被占用后重试";
    ModalExportPdfFailedTitle => "导出 PDF 失败";
    ModalExportPdfFailedBody => "原因：{}\n\n下一步：可重试导出，或取消后检查系统是否安装可用的中文字体、目标目录是否可写、文件是否被占用；既有 PDF 不会被修改。";

    // ---- 平台层（打印 / PDF） ----
    PrintNoPrinterContext => "打印失败：无法获取打印机上下文；请检查打印机连接后重试，或改用导出 PDF";
    PrintSentPagesUnified => "已发送 {} 页到打印机（与 PDF 同一版面）";
    PrintUnifiedFallback => "统一版面不可用，回退屏幕渲染打印：{}";
    PrintSentPagesScreen => "已发送 {} 页到打印机（屏幕渲染）";
    PrintExportCancelled => "导出已取消";
    PrintErrStartJob => "打印失败：无法开始打印作业";
    PrintErrCupsUnavailable => "打印失败：未找到 CUPS 打印命令 lp（请安装 cups-client）";
    PrintErrCupsSpawn => "打印失败：无法启动 CUPS 打印命令 lp（{}）";
    PrintErrCupsRejected => "打印失败：CUPS 拒绝打印作业（lp 退出码 {}）";
    PrintErrInterruptedPartial => "打印中断：部分页面未输出";
    PrintErrInterruptedNewPage => "打印中断：无法开始新页";
    PrintErrInterruptedEnd => "打印中断：无法结束打印作业";
    PrintErrBackupOld => "无法备份旧文件: {}";
    PrintErrWriteTarget => "无法写入目标文件：{}";
    PrintErrNoCjkFont => "系统无可用 CJK 字体";
    PrintErrDocEmpty => "文档为空";
    PrintErrNoPrintablePages => "没有可打印的页面";
    PrintErrNoExportPages => "没有可导出的页面";
    PrintErrPdfTooLarge => "PDF 过大：{} MB";
    PrintErrWriteTemp => "写临时文件失败: {}";
    PrintErrReplaceTarget => "替换目标文件失败: {}";
    PrintExportedPdf => "已导出 PDF：{}（{} 字节，{} 页，{} 条书签，{} 张图片）";
    PrintDocumentName => "Veil 文档";

    // ---- 文件关联 / 启动对话框 ----
    AssocTitle => "Veil 文件关联";
    AssocFailedTitle => "Veil 文件关联失败";
    MainOpenFailedTitle => "Veil 无法打开文件";
    AssocLocateExe => "无法定位当前程序路径：{}";
    AssocExeNotUtf8 => "程序路径不是有效的 UTF-8";
    AssocUnsupported => "当前平台不支持文件关联（仅 Windows）";
    AssocErrWithCode => "{}：{}（错误码 {}）";
    AssocOpenKeyFailed => "打开注册表键失败";
    AssocCreateKeyFailed => "创建注册表键失败";
    AssocWriteValueFailed => "写入注册表值失败";
    AssocReadValueFailed => "读取注册表值失败";
    AssocDeleteValueFailed => "删除注册表值失败";
    AssocDeleteKeyFailed => "删除注册表键失败";
    AssocMarkdownDescription => "Markdown 文档";
    AssocDefaultSet => "已把 .md 的默认打开方式指向 Veil";
    AssocDefaultOther => ".md 已有其他关联，未改写；如需 Veil 打开，请在「设置 → 应用 → 默认应用」中选择";
    AssocIconKept => "已存在自定义文件图标，未改写";
    AssocRegisterKept => "以下 ProgID 值由其他程序写入，已保留未覆盖：{}";
    AssocUnregisterKept => "以下关联项不是本程序写入或已被改写，已保留：{}";
    AssocProgIdDescription => "ProgID 描述";
    AssocOpenCommand => "打开命令";
    AssocAppIcon => "veil.exe 图标";
    AssocOpenWithEntry => "「打开方式」项";
    AssocMarkdownDefault => ".md 默认值";
    AssocManualDefault => "\n\n要让 .md 双击默认由 Veil 打开，请在「设置 → 应用 → 默认应用」中选择 Veil：Windows 不允许程序自行修改默认应用。";
    AssocRegisteredBody => "已注册 Markdown 文件关联（仅当前用户）。\n\n- 文档图标已内嵌：设为 .md 默认应用后即显示\n- 右键 .md →「打开方式」中可选择 Veil";
    AssocUnregisteredBody => "已撤销 Veil 的 Markdown 文件关联（仅当前用户）。\n\n若资源管理器仍显示旧图标，注销并重新登录后即可刷新。";

    // ---- 系统对话框 ----
    DialogFilterMarkdown => "Markdown (*.md;*.markdown)\0*.md;*.markdown\0所有文件 (*.*)\0*.*\0\0";
    DialogFilterImage => "图片 (*.png;*.jpg;*.jpeg;*.jfif;*.bmp;*.gif;*.webp;*.tif;*.tiff;*.ico)\0*.png;*.jpg;*.jpeg;*.jfif;*.bmp;*.gif;*.webp;*.tif;*.tiff;*.ico\0所有文件 (*.*)\0*.*\0\0";
    DialogOpenMarkdown => "打开 Markdown";
    DialogSaveMarkdown => "另存为 Markdown";
    DialogInsertImage => "插入图片";
    DialogExportPdf => "导出 PDF";
    DialogExportHtml => "导出 HTML";
    DialogFilterPdf => "PDF (*.pdf)";
    DialogFilterHtml => "HTML (*.html)";
    DialogFilterAllFiles => "所有文件 (*.*)";
    DialogFilterMarkdownLabel => "Markdown (*.md;*.markdown)";
    DialogFilterMarkdownPattern => "*.md;*.markdown";
    DialogFilterPdfPattern => "*.pdf";
    DialogFilterHtmlPattern => "*.html";
    DialogExportDiagnostics => "导出诊断信息";
    DialogFilterText => "文本文件 (*.txt)";
    DialogFilterTextPattern => "*.txt";

    // ---- 关于 ----
    AboutTitle => "关于 Veil";
    AboutOpenHomepage => "打开项目主页";

    // ---- 打开失败说明 ----
    OpenFailNotUtf8 => "文件不是有效的 UTF-8 编码（{}）";
    OpenFailNotUtf8Next => "请将文件另存为 UTF-8 后重试。";
    OpenFailNotFound => "文件不存在或已被移动（{}）";
    OpenFailNotFoundNext => "请确认路径后重试，或从「文件 → 打开」重新选择。";
    OpenFailDenied => "没有读取该文件的权限（{}）";
    OpenFailDeniedNext => "请确认文件未被只读锁定或被安全软件拦截，取得权限后重试。";
    OpenFailOther => "读取失败（{}）";
    OpenFailOtherNext => "请确认文件可访问后重试。";
    OpenFailBody => "无法打开：{}\n\n原因：{}\n\n下一步：{}";
    ErrBitmapSizeMismatch => "位图尺寸不匹配: {} 字节 ≠ {}×{}×4";
    ErrMathFontUnavailable => "数学字体不可用";
    ErrPngOutputOverflow => "PNG 输出尺寸溢出";
    ErrPngBitDepth => "非预期 PNG 位深: {}";
    ErrIndexedPng => "索引色 PNG 未展开";
    ErrIoCreateDir => "{}（创建 {}）";
    ErrIoWriteFile => "{}（写入 {}）";
    ErrNoConfigDir => "无法定位配置目录";
    ErrConfigNotUtf8 => "配置文件不是合法 UTF-8";
    ErrNotUtf8 => "文件不是有效的 UTF-8 编码";
    ErrNoDataDir => "无法定位数据目录";
    ErrUnsupportedImage => "当前平台仅支持 PNG 图片";
    ErrUrlUnsupported => "当前平台不支持打开链接";
    ErrSnapshotDirCreate => "创建快照目录失败: {}";
    ErrSnapshotWrite => "写快照失败: {}";
    ErrSnapshotRead => "快照不存在或不可读（{}）: {}";
    ErrSnapshotMeta => "快照元数据校验失败（文件已损坏）";
    ErrSnapshotUtf8 => "快照不是有效 UTF-8: {}";
    ErrSnapshotDelete => "删除快照失败（{}）: {}";
    ErrHistoryClear => "清空历史失败: {}";
    ErrSnapshotMigrate => "迁移快照失败: {}";
    ErrFontRead => "字体读取失败 {}: {}";
    ErrFontParse => "字体解析失败: {}";
    ErrExportDraftNoPath => "文档还没有保存位置，无法导出";
    ErrFontSubset => "字体子集化失败: {}";
    ErrShellProtocol => "不支持的链接协议: {}";
    ErrShellExecute => "ShellExecuteW 返回 {}";
    ErrWatchInit => "文件监听初始化失败";
    ErrWatchPath => "{}（监听 {}）";
    ErrHresult => "{}失败（HRESULT 0x{}）";
    ErrImageSizeInvalid => "图片尺寸无效: {}×{}";
    ErrImageTooLarge => "图片过大: {}×{}（上限 1 亿像素）";
    ErrPdfNoDocPath => "文档未保存，无法解析相对图片路径";
    ErrPdfImageEmpty => "图片尺寸为空";
    ErrMathRendererUnavailable => "公式渲染器不可用";
    ErrMathRendererInternal => "公式渲染器内部错误";
    ErrMathRenderEmpty => "公式渲染为空";
    MathRenderFailedHint => "公式渲染失败，已显示源码";
    WicCreateFactory => "创建 WIC 工厂";
    WicComInit => "COM 初始化";
    WicFactoryNull => "创建 WIC 工厂返回空指针";
    WicDecoderNull => "图片解码器返回空指针";
    WicOpenDecoder => "打开图片解码器";
    WicReadFrame => "读取图片帧";
    WicFrameNull => "图片帧返回空指针";
    WicCreateConverter => "创建格式转换器";
    WicConverterNull => "格式转换器返回空指针";
    WicConvertPixels => "转换像素格式";
    WicReadSize => "读取图片尺寸";
    WicReadPixels => "读取图片像素";

    // ---- 平台层（启动 / IPC / HTTP） ----
    IpcPathAbsolute => "IPC 文档路径必须是绝对路径";
    IpcPathUtf8 => "IPC 文档路径不是有效 UTF-8";
    IpcPathInvalid => "IPC 文档路径无效";
    IpcPathTooLong => "IPC 文档路径过长";
    IpcConnectPrimary => "无法连接 Veil 主进程: {}";
    IpcUnknown => "未知错误";
    IpcUnsupported => "当前平台不支持单实例 IPC；将使用独立进程";
    HttpUrlEmpty => "URL 为空";
    HttpUrlTooLong => "URL 过长（上限 {} 字符）";
    HttpUrlControl => "URL 含控制字符";
    HttpUrlMissingScheme => "URL 缺少协议头（仅支持 http/https）";
    HttpUnsupportedScheme => "不支持的协议：{}";
    HttpUrlMissingHost => "URL 缺少主机名";
    HttpUrlUserInfo => "URL 不允许包含用户信息";
    HttpIpv6MissingBracket => "IPv6 主机缺少右括号";
    HttpHostTrailingChars => "主机名后存在非法字符";
    HttpIpv6NeedsBrackets => "IPv6 主机必须用方括号包裹";
    HttpPortEmpty => "端口为空";
    HttpPortInvalid => "端口非法：{}";
    HttpPortOutOfRange => "端口超出范围：{}";
    HttpHostInvalidChars => "主机名含非法字符";
    HttpIpv6Invalid => "IPv6 地址非法：{}";
    HttpLocalhostBlocked => "不允许访问本机地址";
    HttpPrivateAddressBlocked => "不允许访问内网/保留地址：{}";
    HttpNumericHostBlocked => "不允许数字/十六进制主机名：{}";
    HttpHostInvalid => "主机名非法：{}";
    HttpRedirectEmpty => "重定向地址为空";
    HttpRedirectTooMany => "重定向次数超过 {} 次";
    HttpRedirectMissingLocation => "重定向响应缺少 Location";
    HttpRedirectDowngrade => "拒绝从 https 跳转到 http";
    HttpErrWithCode => "{}失败（错误码 {}）";
    HttpOpOpenSession => "打开 WinHTTP 会话";
    HttpOpConnect => "连接远程主机";
    HttpOpCreateRequest => "创建 HTTP 请求";
    HttpOpSetTimeouts => "设置 WinHTTP 超时";
    HttpOpConfigureRequest => "配置 HTTP 请求";
    HttpOpSendRequest => "发送请求";
    HttpOpReceiveResponse => "接收响应";
    HttpOpReadStatus => "读取响应状态";
    HttpOpReadBody => "读取响应数据";
    HttpResponseTooLarge => "远程图片超过 {} MiB 上限（{} 字节）";
    HttpResponseEmpty => "远程图片响应为空";
    HttpTimeout => "远程图片下载超过 {} 秒总时限";
    HttpTempWriteFailed => "写入远程图片临时文件失败：{}";

    // ---- 设置模态 ----
    ModalSettingsTitle => "设置";
    SettingsThemeMode => "主题模式";
    SettingsFollowSystem => "跟随系统";
    SettingsLight => "浅色";
    SettingsDark => "深色";
    SettingsUiLanguage => "界面语言（重启生效）";
    SettingsLangAuto => "自动（跟随系统）";
    SettingsLangZhCn => "中文";
    SettingsLangEnUs => "English";
    SettingsDocFontSize => "正文字号（10–32）";
    SettingsDocLineHeight => "正文行高（字号–3×字号）";
    SettingsDocFontFamily => "正文字体族";
    SettingsDocMargin => "版心";
    SettingsMarginCompact => "紧凑";
    SettingsMarginStandard => "标准";
    SettingsMarginRelaxed => "宽松";
    SettingsMarginFull => "全宽";
    SettingsMarginCustom => "自定义";
    SettingsDocMarginPx => "自定义版心边距（4–200，仅自定义生效）";
    SettingsFontSystem => "系统默认";
    SettingsFontSans => "无衬线";
    SettingsFontSerif => "衬线";
    SettingsFontMono => "等宽";
    SettingsFontSearch => "搜索字体（输入筛选，↑↓ 选择，Enter 确认）";
    SettingsFontNoMatch => "无匹配字体";
    SettingsFontMissingCjk => "该字族缺少中文字形，正文将回退到系统字体";
    SettingsAllowRemoteImages => "允许远程图片";
    SettingsWindowGeom => "上次窗口几何";
    SettingsWindowGeomNone => "（未记录）";
    SettingsResetWindowGeom => "清除（下次启动重置）";
    SettingsExportPageNumbers => "导出 PDF 时显示页码";
    SettingsExportToc => "导出 PDF 时包含目录页";
    SettingsExportMarginMm => "导出 PDF 页边距（毫米，5–50）";
    SettingsTabWidth => "制表符宽度（2 或 4）";
    SettingsSourcePlainLines => "源码模式：纯文本行视图";
    SettingsFocusDim => "专注模式：压暗强度（28% / 40% / 48%）";
    NoticeSettingsSaved => "设置已保存";
    NoticeUiLanguageRestart => "界面语言已更改，重启后生效";
    NoticeSettingsSaveFailed => "设置保存失败：{}；下一步：可检查配置目录的写入权限或磁盘空间后重试";

    // ---- 首跑欢迎文档 ----
    DocEmptyHint => "从这里开始写，或按 Ctrl+O 打开已有的 Markdown 文件";
    SampleWelcome => r#"# 欢迎使用 Veil

Veil：专注写作的 Markdown 编辑器，边写边排版。

这是你的第一页。Markdown 源码始终是唯一的内容。

## 现在可以做的三件事

- 打开文件：按 Ctrl+O，选择电脑里已有的 Markdown 文档。
- 直接开始写：把这段文字替换掉，或者接着往下写。
- 导出：按 Ctrl+E 导出 HTML，按 Ctrl+Shift+E 导出 PDF。

## 正文里的样式

**加粗**、*斜体* 和 `行内代码` 都可以直接输入，链接写成 [站点名称](https://example.com)，图片写成 `![说明](图片路径.png)`。

公式也可以写在句子里，例如 $x^2 + y^2 = z^2$；需要独立成行时：

$$
\frac{a + b}{\sqrt{c^2 + 1}} = \sum_{k=0}^{n} k^2
$$

```rust
fn main() {
    println!("Hello, Veil");
}
```
"#;

    // ---- 关于 ----
    AboutBody => "Veil {}（构建 {}）\n许可证：MIT\n\
         隐私：无遥测、无后台更新检查、无后台网络请求；远程图片默认关闭。\n\
         配置目录：{}\n诊断目录：{}\n官方来源：{}\n\
         第三方组件：Mermaid（MIT）、QuickJS（MIT）、linkedom（MIT）以及全部 Rust 依赖；完整许可见随包 THIRD-PARTY-LICENSES.md。";
    AboutUnavailable => "不可用";

    // ---- 配置文件 ----
    ConfigHeader => "# Veil 配置（自动生成）\n# mode: system（跟随系统）| light | dark";

    // ---- 导出兜底 ----
    ExportMermaidUnavailable => "<!-- Mermaid 渲染数据不可用：导出时未预览过该块。可在浏览器中打开 https://mermaid.live 查看源码。 -->\n<pre><code class=\"language-mermaid\">{}</code></pre>\n";

    // ---- 致命启动错误 ----
    FatalErrorBody => "{}\n\n请检查图形环境后重试；文档内容未被修改。";

    // ---- 文件关联列表分隔符 ----
    AssocListSeparator => "、";
}
