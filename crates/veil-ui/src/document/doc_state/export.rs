use super::*;

impl App {
    /// 导出/打印前置：把缓存缺失的 Mermaid 块同步渲染补齐（有预算上限）。
    /// 后台请求可能还在飞、caret 在块内被跳过、长文档未轮到——这些块在导出时
    /// 会退化成源码围栏，与「三端同源」不符，故在入口处补一次阻塞渲染。
    /// 失败静默：导出继续走已有的源码围栏降级（不打断用户）。
    pub(crate) fn ensure_mermaid_for_export(&mut self) {
        // 先收集缺失块，避免持有 session 借用时改 cache
        let missing: Vec<(veil_core::BlockId, String)> = {
            let session = self.editor.session();
            let mut out = Vec::new();
            for (id, kind, _range) in session.blocks() {
                if kind != veil_core::BlockKind::Mermaid {
                    continue;
                }
                if self.cache.mermaid_imgs.contains_key(&id) {
                    continue;
                }
                // 围栏内容（不含 ``` 行），与自动预览取源一致
                let body = session
                    .fenced_code_source(id)
                    .map(|(_, body)| body)
                    .unwrap_or_default();
                out.push((id, body));
            }
            out
        };
        if missing.is_empty() {
            return;
        }
        let dark = self.input_state.theme.dark;
        let started = std::time::Instant::now();
        // 预算上限：最多 16 次实际渲染 / 总耗时 10s，避免病态文档卡死导出。
        // 超限跳过的块不计数，避免大源码块把后续小块饿死。
        let mut rendered = 0usize;
        // 先收集本次导出补渲的结果，再整体插入：插入时把这一批全部 pin 住，
        // 避免聚合预算在循环中途逐出刚渲染的图（导出要保证三端同源）。
        let mut fresh: Vec<(veil_core::BlockId, MermaidImage)> = Vec::new();
        for (id, source) in missing {
            if rendered >= 16 || started.elapsed() > std::time::Duration::from_secs(10) {
                break;
            }
            // 与 trigger_mermaid_auto 相同上限：> 128 KiB 跳过
            if source.len() > 128 * 1024 {
                continue;
            }
            rendered += 1;
            let label = format!(
                "mermaid-export:{:016x}",
                crate::app::content_hash(format!("{source}\0{dark}").as_bytes())
            );
            if let Ok(img) = self.ports.mermaid.render_blocking(label, source, dark) {
                fresh.push((id, img));
            }
        }
        let exported_ids: std::collections::HashSet<veil_core::BlockId> =
            fresh.iter().map(|(id, _)| *id).collect();
        for (id, img) in fresh {
            self.cache.insert_mermaid(id, img, &exported_ids);
        }
    }

    /// PDF/统一打印前置：填充本次会话独立的 light Mermaid map。
    /// 屏幕为 dark 时忽略 dark 屏幕缓存并强制离线 light 重渲；屏幕为 light 时复用已有图。
    /// 无论哪种主题都不写屏幕/HTML cache，失败保持缺失以沿用源码围栏降级。
    pub(crate) fn ensure_mermaid_for_print(
        &mut self,
        print_imgs: &mut HashMap<veil_core::BlockId, MermaidImage>,
    ) {
        let blocks: Vec<(veil_core::BlockId, String)> = {
            let session = self.editor.session();
            session
                .blocks()
                .into_iter()
                .filter_map(|(id, kind, _range)| {
                    if kind != veil_core::BlockKind::Mermaid {
                        return None;
                    }
                    let body = session
                        .fenced_code_source(id)
                        .map(|(_, body)| body)
                        .unwrap_or_default();
                    Some((id, body))
                })
                .collect()
        };
        ensure_mermaid_for_print_blocks(
            blocks,
            self.input_state.theme.dark,
            &self.cache.mermaid_imgs,
            print_imgs,
            &mut *self.ports.mermaid,
        );
    }

    /// Ctrl+E：经注入的 Exporter 导出 HTML。导出是显式副作用：无论文档是否有关联路径，
    /// 都先弹保存对话框确认输出位置（建议路径 = 同目录同名 `.html`，草稿为裸名，
    /// 由平台层补「文档」目录）。取消即中止，不产生文件；失败走 notice 不崩溃。
    /// 导出不清脏标（源文件未变）。
    pub(crate) fn export_now(&mut self) {
        if !self.output_allowed() {
            return;
        }
        let suggested = match self.doc.path.as_ref() {
            Some(p) => p.with_extension("html").to_string_lossy().into_owned(),
            None => t(Key::ExportUntitledHtml).to_string(),
        };
        let Some(target) = self.ports.dialogs.save_export(&suggested, "html") else {
            self.ui_state.chrome.notice = t(Key::NoticeExportCancelled).into();
            self.request_redraw();
            return;
        };
        self.ensure_mermaid_for_export();
        // 克隆 mermaid 渲染结果（导出低频，克隆可接受）。
        let mermaids: std::collections::HashMap<_, _> = self
            .cache
            .mermaid_imgs
            .iter()
            .map(|(k, v)| (*k, v.clone()))
            .collect();
        let mermaid_ref = if mermaids.is_empty() {
            None
        } else {
            Some(&mermaids)
        };
        match self.ports.exporter.export_html(
            self.editor.session(),
            self.doc.export_style,
            self.doc.path.as_deref(),
            Some(&target),
            mermaid_ref,
        ) {
            Ok(p) => {
                crate::app::record_diag("doc", "export ext=html");
                self.ui_state.chrome.notice = tf(Key::NoticeExportedHtml, &[&path_label(Some(&p))]);
                eprintln!("已导出 {}", p.display());
            }
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeExportFailed, &[&e.to_string()]));
                eprintln!("导出失败: {e}");
                self.show_error_modal(
                    t(Key::ModalExportFailedTitle),
                    tf(
                        Key::ModalExportFailedBody,
                        &[&path_label(Some(&target)), &e.to_string()],
                    ),
                    ErrorPurpose::ExportHtml,
                    super::save::retry_cancel_buttons(),
                );
            }
        }
        self.trim_mermaid_cache();
        self.request_redraw();
    }
    /// 「导出诊断信息…」：显式保存对话框 → 白名单字段文本 → 原子写。
    /// 取消无副作用；成功/失败都写状态栏通知，任何失败只通知不 panic。
    pub(crate) fn export_diagnostics(&mut self) {
        let suggested = format!("veil-diagnostics-{}.txt", crate::diag::APP_VERSION);
        let Some(path) = self.ports.dialogs.save_text(&suggested, "txt") else {
            return; // 用户取消：不落盘、不改文档状态
        };
        let extra = self.diagnostics_extra();
        let text =
            crate::diag::render_diagnostics(std::env::consts::OS, std::env::consts::ARCH, &extra);
        match self.ports.store.save(&path, text.as_bytes()) {
            Ok(()) => {
                // 不再写入「导出成功」事件：否则连续两次导出会因多出这条事件而不一致。
                self.ui_state.chrome.notify(
                    tf(
                        Key::NoticeDiagnosticsSaved,
                        &[&path_label(Some(path.as_path()))],
                    ),
                    crate::chrome::NoticeKind::Success,
                );
            }
            Err(e) => {
                crate::app::record_diag("diag", "export err");
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeDiagnosticsFailed, &[&e.to_string()]));
            }
        }
        self.request_redraw();
    }

    /// 诊断补充信息白名单：只允许开关/计数/枚举，不含完整路径、文件名或正文。
    fn diagnostics_extra(&self) -> Vec<(&'static str, String)> {
        let yes_no = |v: bool| if v { "yes" } else { "no" }.to_string();
        let config_exists = crate::theme::config_path().is_some_and(|p| p.exists());
        let chars = self.editor.session().serialize().chars().count();
        vec![
            ("配置存在", yes_no(config_exists)),
            ("文档已关联", yes_no(self.doc.path.is_some())),
            ("未保存修改", yes_no(self.editor.is_dirty())),
            ("文档字符数", chars.to_string()),
            ("主题", self.input_state.theme.mode.as_str().to_string()),
            ("允许远程图片", yes_no(self.config.allow_remote_images)),
            (
                "界面缩放",
                format!("{:.0}%", self.input_state.scale * 100.0),
            ),
            ("崩溃报告数", count_crash_reports().to_string()),
            ("崩溃报告目录", crash_report_dir_label().to_string()),
            ("最近崩溃报告", recent_crash_reports()),
        ]
    }
}
/// 同步填充打印专用 light map；屏幕缓存只读，渲染失败静默留给上层降级。
fn ensure_mermaid_for_print_blocks(
    blocks: Vec<(veil_core::BlockId, String)>,
    screen_dark: bool,
    screen_imgs: &HashMap<veil_core::BlockId, MermaidImage>,
    print_imgs: &mut HashMap<veil_core::BlockId, MermaidImage>,
    renderer: &mut dyn MermaidRenderer,
) {
    // 主题切换会清空屏幕 Mermaid cache，故 light 主题下按 BlockId 命中即为 light 图。
    if !screen_dark {
        for (id, _) in &blocks {
            if let Some(img) = screen_imgs.get(id) {
                print_imgs.entry(*id).or_insert_with(|| img.clone());
            }
        }
    }

    let started = Instant::now();
    let mut rendered = 0usize;
    for (id, source) in blocks {
        // dark 屏幕缓存存在也不复用；但本会话已生成的 light 图可直接命中。
        if print_imgs.contains_key(&id) {
            continue;
        }
        // 与 HTML 导出同一预算及源码上限，保持同步导出语义。
        if rendered >= 16 || started.elapsed() > Duration::from_secs(10) {
            break;
        }
        if source.len() > 128 * 1024 {
            continue;
        }
        rendered += 1;
        let label = format!(
            "mermaid-print:{:016x}",
            crate::app::content_hash(format!("{source}\0false").as_bytes())
        );
        if let Ok(img) = renderer.render_blocking(label, source, false) {
            print_imgs.insert(id, img);
        }
    }
}

/// 崩溃报告数：`data_dir()/logs` 下 `veil-crash-*.txt` 的数量。
/// 只计数，不读取内容；目录不可访问时按 0 处理。
fn count_crash_reports() -> usize {
    let Some(dir) = crate::theme::data_dir().map(|d| d.join("logs")) else {
        return 0;
    };
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return 0;
    };
    read_dir.flatten().filter(is_crash_report).count()
}

/// 崩溃报告目录的环境变量形式（绝不输出展开后的用户绝对路径）。
fn crash_report_dir_label() -> &'static str {
    if std::env::var_os("VEIL_HOME")
        .filter(|s| !s.is_empty())
        .is_some()
    {
        r"%VEIL_HOME%\logs"
    } else {
        r"%APPDATA%\Veil\logs"
    }
}

/// 最近崩溃报告的文件名（最多 3 个，逗号分隔；无则 `none`）。
/// 只取文件名，绝不输出目录或绝对路径；文件名只含时间戳与 pid。
fn recent_crash_reports() -> String {
    let Some(dir) = crate::theme::data_dir().map(|d| d.join("logs")) else {
        return "none".to_string();
    };
    let Ok(read_dir) = std::fs::read_dir(dir) else {
        return "none".to_string();
    };
    let mut names: Vec<String> = read_dir
        .flatten()
        .filter(is_crash_report)
        .filter_map(|entry| entry.file_name().to_str().map(str::to_string))
        .collect();
    names.sort();
    let start = names.len().saturating_sub(3);
    names.drain(..start);
    if names.is_empty() {
        "none".to_string()
    } else {
        names.join(",")
    }
}

fn is_crash_report(entry: &std::fs::DirEntry) -> bool {
    let name = entry.file_name();
    let name = name.to_string_lossy();
    name.starts_with("veil-crash-") && name.ends_with(".txt") && entry.path().is_file()
}
#[cfg(test)]
mod print_mermaid_tests {
    use super::ensure_mermaid_for_print_blocks;
    use crate::error::UiError;
    use crate::mermaid_renderer::{MermaidImage, MermaidRenderer};
    use std::collections::{HashMap, VecDeque};
    use veil_core::BlockId;

    struct RecordingMermaid {
        calls: Vec<(String, String, bool)>,
        results: VecDeque<Result<MermaidImage, UiError>>,
    }

    impl RecordingMermaid {
        fn new(results: Vec<Result<MermaidImage, UiError>>) -> Self {
            Self {
                calls: Vec::new(),
                results: results.into(),
            }
        }
    }

    impl MermaidRenderer for RecordingMermaid {
        fn request(&mut self, _label: String, _source: String, _dark: bool) {}

        fn poll(&mut self) -> Vec<(String, Result<MermaidImage, UiError>)> {
            Vec::new()
        }

        fn set_dpi_scale(&mut self, _scale: f32) {}

        fn render_blocking(
            &mut self,
            label: String,
            source: String,
            dark: bool,
        ) -> Result<MermaidImage, UiError> {
            self.calls.push((label, source, dark));
            self.results.pop_front().unwrap_or_else(|| {
                Err(UiError::mermaid(
                    crate::error::MermaidStage::Unsupported,
                    "unexpected blocking render",
                ))
            })
        }
    }

    fn image(marker: &str) -> MermaidImage {
        MermaidImage {
            data: marker.as_bytes().to_vec(),
            width: 1,
            height: 1,
            svg_text: Some(format!("<svg>{marker}</svg>")),
            px_to_pt: 0.375,
        }
    }

    fn block(id: BlockId) -> Vec<(BlockId, String)> {
        vec![(id, "graph TD\nA-->B".into())]
    }

    fn assert_image(img: &MermaidImage, marker: &str) {
        assert_eq!(img.data, marker.as_bytes());
        assert_eq!(
            img.svg_text.as_deref(),
            Some(format!("<svg>{marker}</svg>").as_str())
        );
    }

    #[test]
    fn pdf_dark_ui_renders_light_even_with_dark_screen_cache() {
        let id = BlockId(7);
        let screen = HashMap::from([(id, image("dark-screen"))]);
        let mut print = HashMap::new();
        let mut renderer = RecordingMermaid::new(vec![Ok(image("light-pdf"))]);

        ensure_mermaid_for_print_blocks(block(id), true, &screen, &mut print, &mut renderer);

        assert_eq!(renderer.calls.len(), 1);
        let (label, source, dark) = &renderer.calls[0];
        assert!(label.starts_with("mermaid-print:"));
        assert_eq!(source, "graph TD\nA-->B");
        assert!(!dark, "PDF 在 dark UI 下也必须请求 light 渲染");
        assert_image(print.get(&id).expect("PDF light 图"), "light-pdf");

        ensure_mermaid_for_print_blocks(block(id), true, &screen, &mut print, &mut renderer);
        assert_eq!(renderer.calls.len(), 1, "打印会话 light map 命中后不重渲");
    }

    #[test]
    fn pdf_dark_ui_preserves_screen_bitmap_and_svg() {
        let id = BlockId(11);
        let dark = image("dark-original");
        let expected_data = dark.data.clone();
        let expected_svg = dark.svg_text.clone();
        let screen = HashMap::from([(id, dark)]);
        let mut print = HashMap::new();
        let mut renderer = RecordingMermaid::new(vec![Ok(image("light-pdf"))]);

        ensure_mermaid_for_print_blocks(block(id), true, &screen, &mut print, &mut renderer);

        let cached = screen.get(&id).expect("dark 屏幕缓存仍应存在");
        assert_eq!(cached.data, expected_data, "屏幕位图字节不得改变");
        assert_eq!(cached.svg_text, expected_svg, "屏幕 SVG 不得改变");
        assert_image(print.get(&id).expect("独立 PDF 图"), "light-pdf");
    }

    #[test]
    fn pdf_light_ui_reuses_light_screen_cache_without_rendering() {
        let id = BlockId(13);
        let screen = HashMap::from([(id, image("light-screen"))]);
        let mut print = HashMap::new();
        let mut renderer = RecordingMermaid::new(Vec::new());

        ensure_mermaid_for_print_blocks(block(id), false, &screen, &mut print, &mut renderer);

        assert!(renderer.calls.is_empty(), "已有 light 图不应重复渲染");
        assert_image(print.get(&id).expect("复用的 light 图"), "light-screen");
    }

    #[test]
    fn pdf_mermaid_failure_keeps_source_fallback_and_can_retry() {
        let id = BlockId(17);
        let screen = HashMap::from([(id, image("dark-screen"))]);
        let mut print = HashMap::new();
        let mut renderer = RecordingMermaid::new(vec![
            Err(UiError::stub("injected offline render failure")),
            Ok(image("light-retry")),
        ]);

        ensure_mermaid_for_print_blocks(block(id), true, &screen, &mut print, &mut renderer);

        assert!(!print.contains_key(&id), "失败时应留空以走源码围栏降级");
        assert_eq!(renderer.calls.len(), 1);
        assert!(!renderer.calls[0].2);

        ensure_mermaid_for_print_blocks(block(id), true, &screen, &mut print, &mut renderer);

        assert_eq!(renderer.calls.len(), 2, "失败不应让后续重试失效");
        assert!(!renderer.calls[1].2);
        assert_image(print.get(&id).expect("重试成功的 light 图"), "light-retry");
        assert_image(screen.get(&id).expect("屏幕缓存"), "dark-screen");
    }
}
