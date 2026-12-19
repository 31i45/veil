//! 编排层 (Orchestration)：顶层 run()，依赖策略 + 机制，协调编辑循环与多能力管线。
//! veil 产品层入口（切片 6 公式渲染 latex-rust 位图，ADR-002；切片 7 HTML 导出 pulldown-cmark + 内嵌 SVG）。
//! 发布构建不带控制台窗口（GUI 子系统）；debug 构建保留控制台以便读诊断输出。
#![allow(clippy::chunks_exact_to_as_chunks)] // 通道展开用 chunks_exact(4/3/2) 更直观

mod cli;
mod error;
mod export;
mod platform;
// T5 语料 harness 专用只读门面（HTML/PDF 导出入口）；不参与产品路径。
#[cfg(windows)]
#[doc(hidden)]
pub mod qa;

// —— 机制层公开入口：供集成测试直接访问 ——
// SVG 光栅化实现不外暴露：编排层只能经 `MermaidRenderer` trait 使用 Mermaid，
// 避免绕过 trait 直连光栅化实现。
pub use platform::diag;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use veil_ui::i18n::{t, tf, Key};
use veil_ui::{
    decode, Doc, FileStore, ImageData, ImageStage, MathImage, MathStage, StartupError, UiError,
};

/// 无 CLI 参数时的首跑欢迎文档：安静、可读、可直接改写。
/// 只给三条可发现性提示（打开文件 / 直接开始写 / 导出），不出现内部术语或迭代编号。
/// 图片只以源码写法示例出现，避免首跑自动联网加载远程图片。
fn sample_document() -> &'static str {
    t(Key::SampleWelcome)
}

/// 读取并解码文档：IO 失败按种类归因（不存在/无权限/其他），解码失败归因非 UTF-8。
fn load_document(path: &Path) -> Result<(String, bool), platform::OpenFailure> {
    let bytes = std::fs::read(path).map_err(|e| platform::OpenFailure::from_io(&e))?;
    decode(&bytes).map_err(|e| platform::OpenFailure::NotUtf8(e.to_string()))
}

pub fn run() {
    // 性能埋点计时原点：必须是进程入口最早期语句（仅 VEIL_PERF_TRACE=1 时读一次时钟）。
    veil_ui::diag::perf_mark_start();
    // 便携模式必须早于任何配置/数据/日志路径读取；此时进程仍是单线程。
    apply_portable_home();
    // 诊断内核必须最早初始化：早于 /register、CLI 解析与 UI 初始化。
    // release 下 panic = "abort"，但 hook 仍先执行，任何早期崩溃都能取证。
    diag::install();
    // 语法正则预热：进程入口即起后台线程（幂等），抢在窗口创建与首帧之前编译
    // 常见围栏语言的正则——Rust 语法首次 parse 约 40 ms，原本落在首帧代码块布局上。
    // 只影响编译时机，不改变首帧内容与配色；测试构建跳过。
    #[cfg(not(test))]
    veil_ui::prewarm_syntax_async();
    veil_ui::diag::record("app", "run start");
    // 运行时语言必须早于任何 t() 取词（/register 提示、CLI 错误对话框都用 t()）：
    // 优先级为 配置手动选择 > VEIL_UI_LANG（仅 QA） > 系统 UI 语言。
    // UI 层稍后才会加载配置，这里提前只读 `ui_language` 一个键，避免语言决策被推迟。
    let config_bytes = veil_ui::config_path().and_then(|path| std::fs::read(path).ok());
    let lang = platform::locale::resolve_startup_language(
        config_bytes
            .as_deref()
            .and_then(veil_ui::ui_language_from_config_bytes),
        std::env::var("VEIL_UI_LANG").ok().as_deref(),
        platform::locale::system_langid(),
    );
    veil_ui::i18n::init_locale(lang);
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    // `/register`、`/unregister`（C2/D7②）：只有显式开关才碰注册表。
    if let Some(cmd) = raw_args
        .first()
        .map(String::as_str)
        .and_then(platform::parse_command)
    {
        let quiet = raw_args
            .get(1)
            .is_some_and(|arg| arg.trim().eq_ignore_ascii_case("/quiet"));
        match platform::run_assoc(cmd) {
            Ok(text) => {
                if !quiet {
                    platform::show_info(t(Key::AssocTitle), &text);
                }
            }
            Err(e) => {
                let message = error::AppError::from(e).to_string();
                if quiet {
                    eprintln!("veil: {message}");
                } else {
                    platform::show_error(t(Key::AssocFailedTitle), &message);
                }
                std::process::exit(1);
            }
        }
        return;
    }
    let launch = match cli::parse(raw_args) {
        Ok(launch) => launch,
        Err(e) => {
            // GUI 构建没有控制台，但参数错误仍须写入 stderr 供脚本/托管方诊断
            // （DEF-T10-002）；可见错误对话框保留。
            let message = error::AppError::from(e).to_string();
            eprintln!("veil: {message}");
            platform::show_error(t(Key::MainOpenFailedTitle), &message);
            std::process::exit(2);
        }
    };
    veil_ui::diag::perf_stage("cli-done");
    let (initial_path, initial_sample) = match &launch {
        cli::Launch::Default => (None, true),
        cli::Launch::Open(path) | cli::Launch::NewWindow(Some(path)) => {
            let path = match cli::absolute_path(path) {
                Ok(path) => path,
                Err(e) => {
                    let message = error::AppError::from(e).to_string();
                    eprintln!("veil: {message}");
                    platform::show_error(t(Key::MainOpenFailedTitle), &message);
                    std::process::exit(2);
                }
            };
            (Some(path), false)
        }
        cli::Launch::NewWindow(None) => (None, false),
    };

    let (primary, requests) = match platform::ipc::acquire() {
        Ok(platform::ipc::Instance::Secondary) => {
            let request = platform::ipc::IpcRequest::NewWindow(initial_path);
            if let Err(e) = platform::ipc::send(&request) {
                let message = error::AppError::from(e).to_string();
                platform::show_error(t(Key::MainOpenFailedTitle), &message);
                std::process::exit(1);
            }
            return;
        }
        Ok(platform::ipc::Instance::Primary(primary)) => {
            let requests = match primary.listen() {
                Ok(requests) => requests,
                Err(e) => {
                    let message = error::AppError::from(e).to_string();
                    platform::show_error(t(Key::MainOpenFailedTitle), &message);
                    std::process::exit(1);
                }
            };
            (Some(primary), Some(requests))
        }
        Err(e) => {
            let message = error::AppError::from(e).to_string();
            platform::show_error(t(Key::MainOpenFailedTitle), &message);
            std::process::exit(1);
        }
    };
    veil_ui::diag::perf_stage("ipc-done");

    let doc = if let Some(path) = initial_path {
        match load_document(&path) {
            Ok((text, bom)) => Doc {
                text,
                path: Some(path),
                bom,
                resume: false,
                open_error: None,
            },
            // 读取失败不弹原生框：以空白草稿开窗，首帧由应用内错误模态告知（可重试/换文件/关闭）
            Err(failure) => {
                let message = platform::open_failure_text(&path, &failure);
                eprintln!("无法读取 {}: {message}", path.display());
                Doc {
                    text: String::new(),
                    path: None,
                    bom: false,
                    resume: false,
                    open_error: Some(StartupError {
                        path,
                        title: t(Key::MainOpenFailedTitle).to_string(),
                        message,
                    }),
                }
            }
        }
    } else {
        Doc {
            text: if initial_sample {
                sample_document().to_owned()
            } else {
                String::new()
            },
            path: None,
            bom: false,
            resume: initial_sample,
            open_error: None,
        }
    };

    veil_ui::diag::perf_stage("doc-load");

    let doc_requests = requests.map(|requests| {
        let (tx, rx) = std::sync::mpsc::channel();
        if let Err(e) = std::thread::Builder::new()
            .name("veil-document-loader".into())
            .spawn(move || {
                while let Ok(platform::ipc::IpcRequest::NewWindow(path)) = requests.recv() {
                    let doc = match path {
                        Some(path) => match load_document(&path) {
                            Ok((text, bom)) => Doc {
                                text,
                                path: Some(path),
                                bom,
                                resume: false,
                                open_error: None,
                            },
                            // 失败也照常开新窗口，由首帧应用内模态告知（不再从后台线程弹原生框）
                            Err(failure) => {
                                let message = platform::open_failure_text(&path, &failure);
                                eprintln!("无法读取 {}: {message}", path.display());
                                Doc {
                                    text: String::new(),
                                    path: None,
                                    bom: false,
                                    resume: false,
                                    open_error: Some(StartupError {
                                        path,
                                        title: t(Key::MainOpenFailedTitle).to_string(),
                                        message,
                                    }),
                                }
                            }
                        },
                        None => Doc {
                            text: String::new(),
                            path: None,
                            bom: false,
                            resume: false,
                            open_error: None,
                        },
                    };
                    if tx.send(doc).is_err() {
                        break;
                    }
                }
            })
        {
            platform::show_error(t(Key::MainOpenFailedTitle), &e.to_string());
            std::process::exit(1);
        }
        rx
    });

    let result = veil_ui::run(
        doc,
        move || veil_ui::Ports {
            clipboard: clipboard(),
            store: Box::new(Fs),
            clock: platform::system_clock(),
            math: math_renderer(),
            mermaid: platform::mermaid::mermaid_renderer(),
            images: image_loader(),
            assets: asset_store(),
            exporter: exporter(),
            dialogs: platform::dialogs(),
            watcher: platform::watcher(),
            theme_env: platform::theme_env(),
            persist_env: platform::persist_env(),
            print: platform::print(),
            url_opener: platform::url_opener(),
            ime_anchor: platform::ime_anchor(),
        },
        // 非首窗创建失败（如第二窗口）：发布构建无控制台，必须弹可见错误框。
        platform::show_window_create_error,
        doc_requests,
    );
    drop(primary);
    if let Err(e) = result {
        eprintln!("{e}");
        // 发布构建无控制台：必须弹可见错误框，不能只写 stderr 后静默退出。
        platform::fatal_error(&e.to_string());
        std::process::exit(1);
    }
}

/// 便携模式：`veil.exe` 同目录存在 `veil.portable` 标记文件时，把 `VEIL_HOME`
/// 指向 exe 目录——配置、会话、快照、日志都落在该目录，不写 `%APPDATA%\Veil`。
///
/// 显式设置的 `VEIL_HOME`（自动化取证隔离/脚本）优先，便携标记不覆盖它。
/// 必须在创建任何线程之前调用：`std::env::set_var` 不是线程安全的。
fn apply_portable_home() {
    let exe = std::env::current_exe().ok();
    let Some(home) = portable_home(exe.as_deref(), std::env::var_os("VEIL_HOME")) else {
        return;
    };
    std::env::set_var("VEIL_HOME", home);
}

/// 纯判定：没有显式 `VEIL_HOME`，且 exe 同目录存在普通文件 `veil.portable` 时，
/// 返回该目录。标记是目录或不存在都不启用——避免误把带同名目录的解压结果当便携版。
fn portable_home(exe: Option<&Path>, veil_home: Option<OsString>) -> Option<PathBuf> {
    if veil_home.is_some_and(|value| !value.is_empty()) {
        return None;
    }
    let dir = exe?.parent()?;
    dir.join("veil.portable")
        .is_file()
        .then(|| dir.to_path_buf())
}

/// HTML 导出器：latex-rust 出 SVG（与编辑器共用字体）；落盘复用 Fs 原子写。
/// 字体初始化失败时导出器拒绝工作（eprintln 可读错误），不影响编辑器其余功能。
fn exporter() -> Box<dyn veil_ui::Exporter> {
    match latex_rust::MathFont::stix_two_math() {
        Ok(font) => Box::new(export::HtmlExporter {
            font,
            store: Box::new(Fs),
        }),
        Err(e) => {
            eprintln!("数学字体初始化失败，HTML 导出不可用: {e}");
            Box::new(NoExport)
        }
    }
}

/// 字体初始化失败的兜底导出器：恒 Err（同 NoMath 模式）。
struct NoExport;
impl veil_ui::Exporter for NoExport {
    fn export_html(
        &mut self,
        _s: &veil_core::Session,
        _style: veil_ui::ExportStyle,
        _p: Option<&Path>,
        _t: Option<&Path>,
        _mermaids: Option<&std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
    ) -> Result<PathBuf, UiError> {
        Err(UiError::export_font_unavailable())
    }
}

/// latex-rust 渲染器（ADR-002）：STIX Two Math 字体内嵌于 crate，无 vendor 资产。
/// 手写 parse→layout→render_png 链以取 MathBox.height 算基线（行内公式与文本基线对齐）。
/// 3.0.1 的 render_png 文档仍明示忽略 PngOptions.display（display 只对 latex_to_png 生效），
/// 且基线本就需要 tree.height，故手写链保留。
/// 字号：块级 display 12pt；行内 text 8pt（8pt@144dpi = 16px em，与正文 BASE_FONT_SIZE 对齐）。
/// 颜色由调用方给定（切片 17）：深色主题下公式与正文同色，否则深底黑字不可读。
struct LatexMath {
    font: latex_rust::MathFont,
}
impl veil_ui::MathRenderer for LatexMath {
    fn render(
        &mut self,
        tex: &str,
        display: bool,
        scale: f32,
        color: [u8; 3],
    ) -> Result<MathImage, UiError> {
        let pt = if display { 12.0 } else { 8.0 };
        let dpi = 144.0 * scale;
        let ast =
            latex_rust::parse(tex).map_err(|e| UiError::math(MathStage::Parse, e.to_string()))?;
        let style = if display {
            latex_rust::MathStyle::Display
        } else {
            latex_rust::MathStyle::Text
        };
        let em_pt = latex_rust::Dim::parse(&format!("{pt}"));
        let tree = latex_rust::layout_with_em_size_pt(&ast, &self.font, style, &em_pt)
            .map_err(|e| UiError::math(MathStage::Layout, e.to_string()))?;
        let mut opt = latex_rust::PngOptions::new();
        opt.font_size_pt = latex_rust::Dim::parse(&format!("{pt}"));
        opt.dpi = latex_rust::Dim::parse(&format!("{dpi}"));
        opt.color = latex_rust::Color::rgb(color[0], color[1], color[2]);
        let png = latex_rust::render_png(&tree, &self.font, &opt)
            .map_err(|e| UiError::math(MathStage::Raster, e.to_string()))?;
        let data = decode_png_rgba(&png)?;
        // 基线 = height(em) × em_px，与 raster.rs 的图内基线公式一致（baseline = height*em_px）
        let em_px = pt * dpi / 72.0;
        let h = f32::from_bits(tree.height.to_ieee32_bits());
        let baseline = (h * em_px).round().clamp(0.0, data.height as f32) as u32;
        Ok(MathImage {
            pixels: data.pixels,
            width: data.width,
            height: data.height,
            baseline,
        })
    }
}

fn math_renderer() -> Box<dyn veil_ui::MathRenderer> {
    match latex_rust::MathFont::stix_two_math() {
        Ok(font) => Box::new(LatexMath { font }),
        Err(e) => {
            eprintln!("数学字体初始化失败，公式将显示源码: {e}");
            Box::new(NoMath)
        }
    }
}

/// 字体初始化失败的兜底：恒 Err → 全部数学块降级源码显示（ADR-002 降级策略）。
struct NoMath;
impl veil_ui::MathRenderer for NoMath {
    fn render(
        &mut self,
        _tex: &str,
        _display: bool,
        _scale: f32,
        _color: [u8; 3],
    ) -> Result<MathImage, UiError> {
        Err(UiError::math(MathStage::FontUnavailable, ""))
    }
}

/// PNG 字节 → RGBA8 位图（切片 13 通用解码：latex-rust 产物为 RGBA8；文档图片可能是
/// RGB/灰度/调色板，统一经 png 变换展开为 straight alpha RGBA8）。
fn decode_png_rgba(png: &[u8]) -> Result<ImageData, UiError> {
    let mut decoder = png::Decoder::new(std::io::Cursor::new(png));
    // 调色板/低位深灰度展开、16-bit 降为 8-bit、tRNS 转 alpha
    decoder.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = decoder
        .read_info()
        .map_err(|e| UiError::image(ImageStage::Decode, e.to_string()))?;
    let size = reader
        .output_buffer_size()
        .ok_or_else(|| UiError::image(ImageStage::Decode, t(Key::ErrPngOutputOverflow)))?;
    let mut buf = vec![0; size];
    let info = reader
        .next_frame(&mut buf)
        .map_err(|e| UiError::image(ImageStage::Decode, e.to_string()))?;
    if info.bit_depth != png::BitDepth::Eight {
        return Err(UiError::image(
            ImageStage::Decode,
            tf(Key::ErrPngBitDepth, &[&format!("{:?}", info.bit_depth)]),
        ));
    }
    buf.truncate(info.buffer_size());
    let n = info.width as usize * info.height as usize;
    let pixels = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity(n * 4);
            for c in buf.chunks_exact(3) {
                out.extend_from_slice(&[c[0], c[1], c[2], 255]);
            }
            out
        }
        png::ColorType::Grayscale => {
            let mut out = Vec::with_capacity(n * 4);
            for &g in &buf {
                out.extend_from_slice(&[g, g, g, 255]);
            }
            out
        }
        png::ColorType::GrayscaleAlpha => {
            let mut out = Vec::with_capacity(n * 4);
            for c in buf.chunks_exact(2) {
                out.extend_from_slice(&[c[0], c[0], c[0], c[1]]);
            }
            out
        }
        // EXPAND 后不应出现调色板类型
        png::ColorType::Indexed => {
            return Err(UiError::image(ImageStage::Decode, t(Key::ErrIndexedPng)))
        }
    };
    Ok(ImageData {
        pixels,
        width: info.width,
        height: info.height,
    })
}

/// 文档内图片加载器（切片 13 + 阶段 1）：std 读文件；PNG 走 png 解码，
/// 其余位图格式经 WIC。失败返回 Err 由视图降级 alt 文本（不每帧重试）。
/// 远程图片（v1.4）由 `HttpFetcher` 后台抓取，结果经 `poll_remote` 非阻塞取走。
struct FsImages {
    remote: platform::http::HttpFetcher,
}

impl FsImages {
    pub(crate) fn new() -> Self {
        Self {
            remote: platform::http::HttpFetcher::new(),
        }
    }
}

impl veil_ui::ImageLoader for FsImages {
    fn load(&mut self, path: &Path) -> Result<ImageData, UiError> {
        let bytes =
            std::fs::read(path).map_err(|e| UiError::image(ImageStage::Read, e.to_string()))?;
        // PNG 走既有 png 解码（调色板/灰度/16-bit 经 png 变换展开）；
        // 其余格式（JPEG/WebP/BMP/GIF/TIFF）经 WIC，系统缺编解码器时返回可读错误
        if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
            decode_png_rgba(&bytes)
        } else {
            platform::decode_image(path)
                .map_err(|e| UiError::image(ImageStage::Decode, e.to_string()))
        }
    }

    fn request_remote(&mut self, url: &str) {
        self.remote.request(url);
    }

    fn poll_remote(&mut self) -> Vec<(String, Result<ImageData, UiError>)> {
        self.remote
            .poll()
            .into_iter()
            .map(|(url, res)| {
                (
                    url,
                    res.map_err(|e| UiError::image(ImageStage::Remote, e.to_string())),
                )
            })
            .collect()
    }
}

fn image_loader() -> Box<dyn veil_ui::ImageLoader> {
    Box::new(FsImages::new())
}

/// 粘贴图片资产存储（切片 14）：在文档旁 `<stem>.assets/` 落盘 PNG。
/// 文件名固定 `image-<n>.png`（n 递增、跳过已存在，不覆盖既有资产）；目录名由文档
/// stem sanitize 后拼 `.assets`（非法字符/分隔符替换为 `_`，禁止 `.`/`..` 目录穿越）。
struct FsAssets {
    next: u32,
}
impl veil_ui::AssetStore for FsAssets {
    fn save_pasted_image(&mut self, doc: &Path, image: &ImageData) -> Result<String, UiError> {
        let dir_name = asset_dir_name(doc);
        let dir = doc
            .parent()
            .unwrap_or_else(|| Path::new(""))
            .join(&dir_name);
        std::fs::create_dir_all(&dir).map_err(|e| UiError::io_create_dir(&dir, e))?;
        let (name, n) = unique_asset_name(&dir, self.next);
        self.next = n;
        let png = encode_png_rgba(image)?;
        let path = dir.join(&name);
        // 原子写：同目录 tmp + rename（同 Fs::save 语义）
        let tmp = dir.join(format!(".{name}.tmp"));
        std::fs::write(&tmp, png)
            .and_then(|()| std::fs::rename(&tmp, &path))
            .map_err(|e| UiError::io_write(&path, e))?;
        Ok(format!("{dir_name}/{name}"))
    }

    fn migrate_relative_assets(
        &mut self,
        old_doc: &Path,
        new_doc: &Path,
        urls: &[String],
    ) -> veil_ui::AssetMigration {
        let mut report = veil_ui::AssetMigration::default();
        let (Some(old_dir), Some(new_dir)) = (old_doc.parent(), new_doc.parent()) else {
            return report;
        };
        for url in urls {
            let rel = Path::new(url.trim());
            if rel.as_os_str().is_empty() || rel.is_absolute() {
                continue;
            }
            let dst = new_dir.join(rel);
            // 只允许写入新文档目录之下：相对 URL 里的 `..` 不得把资产写到任意位置。
            if !path_is_within(new_dir, &dst) {
                report.failed.push(format!("{url}: 相对路径越界"));
                continue;
            }
            let src = old_dir.join(rel);
            if src == dst {
                continue;
            }
            let bytes = match std::fs::read(&src) {
                Ok(b) => b,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                    report.missing += 1;
                    continue;
                }
                Err(e) => {
                    report.failed.push(format!("{url}: {e}"));
                    continue;
                }
            };
            match std::fs::read(&dst) {
                Ok(existing) if existing == bytes => continue,
                Ok(_) => {
                    report
                        .failed
                        .push(format!("{url}: 目标已存在不同内容，未覆盖"));
                    continue;
                }
                Err(_) => {}
            }
            if let Some(parent) = dst.parent() {
                if let Err(e) = std::fs::create_dir_all(parent) {
                    report.failed.push(format!("{url}: 创建目录失败 {e}"));
                    continue;
                }
            }
            let mut tmp = dst.as_os_str().to_owned();
            tmp.push(".veil-tmp");
            let tmp = PathBuf::from(tmp);
            match std::fs::write(&tmp, &bytes).and_then(|()| std::fs::rename(&tmp, &dst)) {
                Ok(()) => report.copied += 1,
                Err(e) => {
                    let _ = std::fs::remove_file(&tmp);
                    report.failed.push(format!("{url}: {e}"));
                }
            }
        }
        report
    }
}

fn asset_store() -> Box<dyn veil_ui::AssetStore> {
    Box::new(FsAssets { next: 0 })
}

/// 资产目录名：`notes.md` → `notes.assets`（无扩展名按整名；空名 → `document.assets`）。
fn asset_dir_name(doc: &Path) -> String {
    let name = doc
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("document");
    let stem = Path::new(name)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("document");
    format!("{}.assets", safe_stem(stem))
}

/// 文件名 sanitize：仅保留字母数字（含中文）、`-`、`_`，其余替换为 `_`；限长 64 字符。
/// 结果非空且不含 `.`，故不可能构成 `.`/`..` 目录项。只作用于目录名，天然无路径分隔符。
fn safe_stem(stem: &str) -> String {
    let s: String = stem
        .chars()
        .map(|c| {
            if c.is_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    if s.is_empty() {
        "document".into()
    } else {
        s
    }
}

/// 资产迁移的落点约束：`candidate` 必须位于 `root` 目录之下（按绝对路径词法比较，
/// 消解 `.`/`..`）。相对 URL 中的 `..` 若越出新文档目录，视为不可迁移而不是写到任意位置。
fn path_is_within(root: &Path, candidate: &Path) -> bool {
    lexical_absolute(candidate).starts_with(lexical_absolute(root))
}

/// 绝对化 + 词法消解 `.`/`..`（不访问文件系统，目标可能尚不存在）。
fn lexical_absolute(path: &Path) -> PathBuf {
    use std::path::Component;
    let abs = std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf());
    let mut out = PathBuf::new();
    for c in abs.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// 资产文件名递增避让：从 `next`（0 视作 1）起找第一个不存在的 `image-<n>.png`。
fn unique_asset_name(dir: &Path, next: u32) -> (String, u32) {
    let mut n = next.max(1);
    loop {
        let name = format!("image-{n}.png");
        if !dir.join(&name).exists() {
            return (name, n);
        }
        n += 1;
    }
}

/// RGBA8 → PNG 编码（粘贴资产写入；尺寸与像素长度先校验，不信任外部输入）。
fn encode_png_rgba(image: &ImageData) -> Result<Vec<u8>, UiError> {
    let expect = image.width as usize * image.height as usize * 4;
    if image.pixels.len() != expect {
        return Err(UiError::image(
            ImageStage::Encode,
            tf(
                Key::ErrBitmapSizeMismatch,
                &[
                    &image.pixels.len().to_string(),
                    &image.width.to_string(),
                    &image.height.to_string(),
                ],
            ),
        ));
    }
    let mut out = Vec::new();
    let mut enc = png::Encoder::new(&mut out, image.width, image.height);
    enc.set_color(png::ColorType::Rgba);
    enc.set_depth(png::BitDepth::Eight);
    enc.write_header()
        .map_err(|e| UiError::image(ImageStage::Encode, e.to_string()))?
        .write_image_data(&image.pixels)
        .map_err(|e| UiError::image(ImageStage::Encode, e.to_string()))?;
    Ok(out)
}

/// 清理写入失败留下的同目录临时文件。清理失败不覆盖原始错误，但要留可诊断日志。
fn remove_leftover_tmp(tmp: &Path) {
    if let Err(e) = std::fs::remove_file(tmp) {
        if e.kind() != std::io::ErrorKind::NotFound {
            eprintln!("清理临时文件失败 {}: {e}", tmp.display());
        }
    }
}

/// 文件系统实现：保存为原子写（同目录 tmp + rename），任何失败不留半截文件
/// （INSTANCE §9：Defender 受控文件夹拦截时给可读错误而非崩溃）。
struct Fs;
impl FileStore for Fs {
    fn load(&mut self, path: &Path) -> Result<Vec<u8>, UiError> {
        std::fs::read(path).map_err(UiError::io_plain)
    }
    fn save(&mut self, path: &Path, data: &[u8]) -> Result<(), UiError> {
        let mut tmp = path.as_os_str().to_owned();
        tmp.push(".veil-tmp");
        let tmp = PathBuf::from(tmp);
        // std::fs::rename 在 Windows 覆盖既有目标（MoveFileEx REPLACE_EXISTING），同目录 rename 原子。
        // 写/rename 任一步失败都清理临时文件，避免只读目标等场景留下孤儿 `.veil-tmp`。
        let result = std::fs::write(&tmp, data).and_then(|()| std::fs::rename(&tmp, path));
        if let Err(e) = result {
            remove_leftover_tmp(&tmp);
            return Err(UiError::io_write(path, e));
        }
        Ok(())
    }
    fn list_files(&mut self, dir: &Path) -> Result<Vec<PathBuf>, UiError> {
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).map_err(UiError::io_plain)? {
            let entry = entry.map_err(UiError::io_plain)?;
            if entry.file_type().map(|t| t.is_file()).unwrap_or(false) {
                out.push(entry.path());
            }
        }
        Ok(out)
    }
}

/// 系统剪贴板（arboard 属产品层依赖，veil-ui 仅见 Clipboard trait，INSTANCE §6）。
fn clipboard() -> Box<dyn veil_ui::Clipboard> {
    struct Sys(arboard::Clipboard);
    impl veil_ui::Clipboard for Sys {
        fn get(&mut self) -> Option<String> {
            self.0.get_text().ok()
        }
        fn set(&mut self, text: &str) {
            let _ = self.0.set_text(text);
        }
        /// 富文本读取（切片 11）：系统剪贴板无 HTML 时 Err → 粘贴回退纯文本。
        fn get_html(&mut self) -> Option<String> {
            self.0.get().html().ok()
        }
        /// 位图读取（切片 14）：arboard 统一给出 RGBA8；尺寸/字节数不符视为无图。
        fn get_image(&mut self) -> Option<ImageData> {
            let img = self.0.get_image().ok()?;
            let expect = img.width.saturating_mul(img.height).saturating_mul(4);
            if img.bytes.len() != expect {
                return None;
            }
            Some(ImageData {
                pixels: img.bytes.into_owned(),
                width: img.width as u32,
                height: img.height as u32,
            })
        }
        /// 文件列表读取（资源管理器 Ctrl+C）：Windows 走 CF_HDROP；无文件列表时为空。
        fn get_files(&mut self) -> Vec<std::path::PathBuf> {
            self.0.get().file_list().unwrap_or_default()
        }
    }
    match arboard::Clipboard::new() {
        Ok(c) => Box::new(Sys(c)),
        Err(e) => {
            eprintln!("剪贴板不可用: {e}");
            Box::new(Noop)
        }
    }
}

/// 剪贴板初始化失败（如无显示服务器）的兜底：Ctrl+C/X/V 静默无效，进程不 panic。
struct Noop;
impl veil_ui::Clipboard for Noop {
    fn get(&mut self) -> Option<String> {
        None
    }
    fn set(&mut self, _text: &str) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use veil_ui::{AssetStore, ImageLoader};

    /// 首跑欢迎文档是产品文案：不含内部/QA 术语，只保留三条可发现性提示。
    /// 两个发行版共用同一首跑文档（差异只在 Mermaid 能力）。
    #[test]
    fn sample_is_product_copy_without_internal_terms() {
        let sample = sample_document();
        for banned in [
            "切片",
            "ADR",
            "调试",
            "无路径",
            "验证",
            "候选框",
            "落盘",
            "回退",
            "管线",
            "渲染为图",
            "仅对关联文件生效",
        ] {
            assert!(
                !sample.contains(banned),
                "首跑示例不得出现内部术语：{banned}"
            );
        }
        for hint in ["打开文件", "直接开始写", "导出"] {
            assert!(sample.contains(hint), "缺少可发现性提示：{hint}");
        }
        assert!(sample.starts_with("# 欢迎使用 Veil"));
        assert!(sample.len() > 200, "首跑示例应是一页可读内容");
    }

    /// 首跑示例不是静态展示页：能编辑、能一次撤销复原、能用与产品一致的导出函数产出 HTML。
    #[test]
    fn sample_is_editable_undoable_and_exportable() {
        use veil_core::{Edit, Session};

        let sample = sample_document();
        let mut session = Session::open(sample);
        let len = session.text_len();
        let events = session
            .apply(Edit::Insert {
                at: len,
                text: "\n补充一句。".into(),
            })
            .expect("首跑示例必须可编辑");
        assert!(!events.dirty_blocks.is_empty());
        assert!(session.serialize().ends_with("补充一句。"));
        session.undo().expect("编辑后必须可撤销");
        assert_eq!(session.serialize(), sample, "一次撤销应回到首跑原文");

        let font = latex_rust::MathFont::stix_two_math().expect("STIX math font");
        let html = export::html_of(&session, &veil_ui::ExportStyle::default(), &font, None);
        assert!(html.contains("欢迎使用 Veil"), "导出 HTML 应包含首跑标题");
        assert!(html.contains("打开文件"), "导出 HTML 应包含可发现性提示");
        assert!(!html.trim().is_empty());
    }

    /// 真 latex-rust 渲染链（切片 8）：基线公式 baseline = height(em) × em_px，
    /// 与 crate 内 raster.rs 的图内基线一致。数值为 latex-rust 2.1.1 实测校准，
    /// 3.0.1 升级后复测不变（430 测试全绿，2026-10-25）：
    /// 行内 "x"（8pt@144dpi，em=16px）→ 9x8 图，"x" 无下伸部（depth=0）故 baseline == 图高。
    #[test]
    fn inline_render_has_baseline_and_pixels() {
        let mut m = math_renderer();
        let img = m
            .render("x", false, 1.0, [30, 30, 30])
            .expect("行内 x 渲染");
        assert_eq!(
            (img.width, img.height),
            (9, 8),
            "校准依据 latex-rust 2.1.1 实测"
        );
        assert_eq!(img.baseline, img.height, "无下伸字形：基线 = 图底");
        assert!(img.pixels.chunks_exact(4).any(|p| p[3] > 0), "像素非空");
        // 含下伸的公式（\frac 有 depth）：基线严格在图内
        let frac = m
            .render(r"\frac{1}{2}", false, 1.0, [30, 30, 30])
            .expect("行内 frac 渲染");
        assert!(
            frac.baseline > 0 && frac.baseline < frac.height,
            "有下伸：基线在图内"
        );
        let disp = m
            .render("x", true, 1.0, [30, 30, 30])
            .expect("display x 渲染");
        assert!(
            disp.height > img.height,
            "display 12pt 图高 > 行内 8pt 图高"
        );
    }

    #[test]
    fn invalid_tex_errs_for_source_fallback() {
        let mut m = math_renderer();
        assert!(
            m.render("{", false, 1.0, [30, 30, 30]).is_err(),
            "非法 tex 须 Err（视图降级源码显示）"
        );
    }

    /// 切片 17：公式字形颜色来自主题（深色主题白字/浅色主题黑字）。
    #[test]
    fn render_uses_requested_foreground_color() {
        let mut m = math_renderer();
        let white = m
            .render("x", false, 1.0, [255, 255, 255])
            .expect("白色行内渲染");
        let px = white
            .pixels
            .chunks_exact(4)
            .max_by_key(|p| p[3])
            .expect("图非空");
        assert_eq!(px[3], 255, "实心笔画存在全覆盖像素");
        assert_eq!(&px[..3], &[255, 255, 255], "浅色前景传入渲染器");
        let black = m.render("x", false, 1.0, [0, 0, 0]).expect("黑色行内渲染");
        let px = black
            .pixels
            .chunks_exact(4)
            .max_by_key(|p| p[3])
            .expect("图非空");
        assert_eq!(&px[..3], &[0, 0, 0], "深色前景传入渲染器");
    }

    /// 最小 PNG 生成器（任意 color type / 8-bit）。
    fn png_bytes(w: u32, h: u32, color: png::ColorType, data: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(color);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(data).unwrap();
        out
    }

    #[test]
    fn png_rgba_passthrough() {
        let img = decode_png_rgba(&png_bytes(1, 1, png::ColorType::Rgba, &[1, 2, 3, 4])).unwrap();
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels, vec![1, 2, 3, 4]);
    }

    #[test]
    fn png_rgb_and_grayscale_expand_to_rgba() {
        // RGB → 补 alpha 255
        let rgb = decode_png_rgba(&png_bytes(
            2,
            1,
            png::ColorType::Rgb,
            &[10, 20, 30, 40, 50, 60],
        ))
        .unwrap();
        assert_eq!(rgb.pixels, vec![10, 20, 30, 255, 40, 50, 60, 255]);
        // 灰度 → 三通道复制 + alpha 255
        let gray = decode_png_rgba(&png_bytes(2, 1, png::ColorType::Grayscale, &[7, 8])).unwrap();
        assert_eq!(gray.pixels, vec![7, 7, 7, 255, 8, 8, 8, 255]);
        // 灰度+alpha → RGBA
        let ga =
            decode_png_rgba(&png_bytes(1, 1, png::ColorType::GrayscaleAlpha, &[9, 128])).unwrap();
        assert_eq!(ga.pixels, vec![9, 9, 9, 128]);
    }

    #[test]
    fn image_loader_reads_png_from_disk() {
        let path = std::env::temp_dir().join(format!("veil-img-{}.png", std::process::id()));
        std::fs::write(
            &path,
            png_bytes(1, 1, png::ColorType::Rgba, &[255, 0, 0, 255]),
        )
        .unwrap();
        let got = FsImages::new().load(&path);
        std::fs::remove_file(&path).ok();
        let img = got.expect("磁盘 PNG 应加载成功");
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels, vec![255, 0, 0, 255]);
    }

    #[test]
    fn image_loader_rejects_non_png_bytes() {
        assert!(
            decode_png_rgba(b"not a png").is_err(),
            "非 PNG → Err（视图降级 alt）"
        );
    }

    /// 阶段 1：JPEG 解码（Windows WIC / Linux image crate）——1×1 红像素夹具。
    #[test]
    fn image_loader_decodes_jpeg() {
        let path = std::env::temp_dir().join(format!("veil-img-{}.jpg", std::process::id()));
        std::fs::write(&path, include_bytes!("../tests/fixtures/red.jpg")).unwrap();
        let got = FsImages::new().load(&path);
        std::fs::remove_file(&path).ok();
        let img = got.expect("JPEG 应经平台解码器解码");
        assert_eq!((img.width, img.height), (1, 1));
        assert_eq!(img.pixels.len(), 4, "RGBA8 单像素");
        assert!(img.pixels[0] > 200, "红色通道保留: {:?}", img.pixels);
        assert!(img.pixels[3] > 0, "alpha 不透明");
    }

    /// 阶段 1：损坏的非 PNG 文件返回可读错误而非 panic（视图降级 alt）。
    #[cfg(windows)]
    #[test]
    fn image_loader_reports_wic_failure() {
        let path = std::env::temp_dir().join(format!("veil-bad-{}.jpg", std::process::id()));
        std::fs::write(&path, b"not an image").unwrap();
        let got = FsImages::new().load(&path);
        std::fs::remove_file(&path).ok();
        assert!(got.is_err(), "垃圾字节应解码失败");
    }

    // ---- 图片粘贴资产（切片 14）：safe_stem 防穿越、目录命名、递增避让、PNG 往返 ----

    #[test]
    fn asset_dir_name_and_stem_are_sanitized() {
        assert_eq!(asset_dir_name(Path::new("dir/notes.md")), "notes.assets");
        assert_eq!(
            asset_dir_name(Path::new("dir/无标题 文档.md")),
            "无标题_文档.assets"
        );
        assert_eq!(asset_dir_name(Path::new("..")), "document.assets");
        assert_eq!(
            safe_stem("../../etc"),
            "______etc",
            "分隔符/点号替换，杜绝目录穿越"
        );
        assert_eq!(safe_stem("a b"), "a_b");
        assert_eq!(safe_stem(""), "document");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let p =
            std::env::temp_dir().join(format!("veil-assets-{}-{tag}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&p).unwrap();
        p
    }

    #[test]
    fn fs_save_removes_tmp_when_rename_fails() {
        let dir = temp_dir("fs-save-fail");
        let target = dir.join("a.md");
        // 目标为非空目录：rename(文件 → 目录) 在 Windows/Unix 上都必然失败
        std::fs::create_dir_all(target.join("keep")).unwrap();
        let mut store = Fs;
        let err = store.save(&target, b"data").expect_err("rename 必然失败");
        assert!(!err.to_string().is_empty(), "须返回可诊断错误");
        assert!(
            !dir.join("a.md.veil-tmp").exists(),
            "rename 失败后不得残留临时文件"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    /// D8-07 回归锁：只读目标必须给出可诊断错误、原文件字节不变，
    /// 且不残留 `.veil-tmp`（Windows 的 rename 会因只读属性失败）。
    #[cfg(windows)]
    #[test]
    // 该测试只在 Windows 编译：`false` 是清 FILE_ATTRIBUTE_READONLY，不涉及 Unix 的 world-writable 语义。
    #[allow(clippy::permissions_set_readonly_false)]
    fn read_only_target_save_fails_without_corrupting_original() {
        let dir = temp_dir("fs-save-readonly");
        let target = dir.join("locked.md");
        std::fs::write(&target, b"original\n").unwrap();
        let mut perms = std::fs::metadata(&target).unwrap().permissions();
        perms.set_readonly(true);
        std::fs::set_permissions(&target, perms).unwrap();

        let mut store = Fs;
        let err = store
            .save(&target, b"replacement\n")
            .expect_err("只读目标必须保存失败");
        assert!(!err.to_string().is_empty(), "须返回可诊断错误");
        assert_eq!(
            std::fs::read(&target).unwrap(),
            b"original\n",
            "保存失败不得改动原文件"
        );
        assert!(
            !dir.join("locked.md.veil-tmp").exists(),
            "失败后不得残留临时文件"
        );

        let mut perms = std::fs::metadata(&target).unwrap().permissions();
        perms.set_readonly(false);
        std::fs::set_permissions(&target, perms).ok();
        std::fs::remove_dir_all(&dir).ok();
    }

    /// D6-05 回归锁：含中文、空格、`#`/`&` 与 emoji 的文件名可打开、可保存，
    /// 且字节逐一致（不因路径编码丢字或改写行尾）。
    #[test]
    fn unicode_and_space_filename_roundtrips_bytes() {
        let dir = temp_dir("unicode-path");
        let target = dir.join("目录 空格 #1 & 表情😀.md");
        let bytes = b"# \xe4\xb8\xad\xe6\x96\x87\r\n\r\n- a\r\n";
        std::fs::write(&target, bytes).unwrap();

        let (text, bom) = load_document(&target).expect("特殊文件名必须可打开");
        assert!(!bom, "无 BOM 文件不得被识别为 BOM");
        assert_eq!(text.as_bytes(), bytes, "打开不得改写字节");

        let mut store = Fs;
        store.save(&target, bytes).expect("特殊文件名必须可保存");
        assert_eq!(std::fs::read(&target).unwrap(), bytes, "保存后字节不得变化");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn asset_store_writes_unique_pngs_next_to_doc() {
        let dir = temp_dir("save");
        let doc = dir.join("notes.md");
        let img = ImageData {
            pixels: vec![255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 8, 7, 6],
            width: 2,
            height: 2,
        };
        let mut s = FsAssets { next: 0 };
        assert_eq!(
            s.save_pasted_image(&doc, &img).unwrap(),
            "notes.assets/image-1.png"
        );
        assert_eq!(
            s.save_pasted_image(&doc, &img).unwrap(),
            "notes.assets/image-2.png"
        );
        // 新会话（next 归零）不得覆盖既有资产：跳过 image-1/2 取 image-3
        let mut s2 = FsAssets { next: 0 };
        assert_eq!(
            s2.save_pasted_image(&doc, &img).unwrap(),
            "notes.assets/image-3.png"
        );
        // 落盘确为可解码 PNG，且像素/RGBA 无损
        let bytes = std::fs::read(dir.join("notes.assets/image-1.png")).unwrap();
        let back = decode_png_rgba(&bytes).unwrap();
        assert_eq!((back.width, back.height), (2, 2));
        assert_eq!(back.pixels, img.pixels);
        // 无半截 tmp 残留
        assert!(!dir.join("notes.assets/.image-1.png.tmp").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn migrate_relative_assets_copies_to_new_doc_directory() {
        let old_dir = temp_dir("mig-old");
        let new_dir = temp_dir("mig-new");
        std::fs::create_dir_all(old_dir.join("notes.assets")).unwrap();
        let png = [0x89u8, b'P', b'N', b'G', 1, 2, 3];
        std::fs::write(old_dir.join("notes.assets/image-1.png"), png).unwrap();
        let mut s = FsAssets { next: 0 };
        let report = s.migrate_relative_assets(
            &old_dir.join("notes.md"),
            &new_dir.join("copy.md"),
            &["notes.assets/image-1.png".to_string()],
        );
        assert_eq!(report.copied, 1, "相对资产应复制到新目录同一相对位置");
        assert_eq!(report.incomplete(), 0);
        assert_eq!(
            std::fs::read(new_dir.join("notes.assets/image-1.png")).unwrap(),
            png,
            "资产字节无损"
        );
        assert!(
            !new_dir.join("notes.assets/image-1.png.veil-tmp").exists(),
            "原子写临时文件不残留"
        );
        // 目标已有同内容：不重复写、不算失败
        let again = s.migrate_relative_assets(
            &old_dir.join("notes.md"),
            &new_dir.join("copy.md"),
            &["notes.assets/image-1.png".to_string()],
        );
        assert_eq!((again.copied, again.incomplete()), (0, 0));
        // 源缺失：可见降级（missing 计数），不 panic、不静默
        let missing = s.migrate_relative_assets(
            &old_dir.join("notes.md"),
            &new_dir.join("copy.md"),
            &["notes.assets/gone.png".to_string()],
        );
        assert_eq!(missing.missing, 1);
        assert_eq!(missing.incomplete(), 1);
        std::fs::remove_dir_all(&old_dir).ok();
        std::fs::remove_dir_all(&new_dir).ok();
    }

    #[test]
    fn migrate_relative_assets_rejects_escaping_paths() {
        let old_dir = temp_dir("mig-esc-old");
        let new_dir = temp_dir("mig-esc-new");
        let outside = new_dir.parent().unwrap().join("veil-outside.png");
        std::fs::write(&outside, b"x").ok();
        let mut s = FsAssets { next: 0 };
        let report = s.migrate_relative_assets(
            &old_dir.join("notes.md"),
            &new_dir.join("copy.md"),
            &["../veil-outside.png".to_string()],
        );
        assert_eq!(report.copied, 0);
        assert_eq!(report.failed.len(), 1, "越界 URL 不得写到新文档目录之外");
        std::fs::remove_file(&outside).ok();
        std::fs::remove_dir_all(&old_dir).ok();
        std::fs::remove_dir_all(&new_dir).ok();
    }

    #[test]
    fn encode_png_rejects_inconsistent_pixels() {
        let bad = ImageData {
            pixels: vec![0; 3],
            width: 2,
            height: 2,
        };
        assert!(encode_png_rgba(&bad).is_err(), "尺寸不符须拒绝，不写坏文件");
    }

    // ---- 分层恢复门禁（error-recovery-layering.md §4）：注入失败 → 不 panic + 降级/可归因 Err ----

    /// G-数学字体：字体初始化失败的兜底必须恒 Err（公式降级源码、导出拒绝），进程不 panic。
    #[test]
    fn math_font_unavailable_degrades_without_panic() {
        use veil_ui::{Exporter, MathRenderer};
        let mut no_math = NoMath;
        match no_math.render("x", false, 1.0, [0, 0, 0]) {
            Err(e) => assert!(!e.to_string().is_empty(), "错误须含可归因提示"),
            Ok(_) => panic!("NoMath 必须 Err（公式降级源码）"),
        }

        let mut no_export = NoExport;
        let session = veil_core::Session::open("# t");
        let r = no_export.export_html(&session, veil_ui::ExportStyle::default(), None, None, None);
        assert!(r.is_err(), "NoExport 必须 Err（导出拒绝）");
    }

    /// G-文档加载：IO 错误按 kind 归因，且用户可见提示含路径与"下一步"（信任显性化）。
    #[test]
    fn open_failure_attributes_io_kinds() {
        let notfound =
            platform::OpenFailure::from_io(&std::io::Error::from(std::io::ErrorKind::NotFound));
        assert!(matches!(notfound, platform::OpenFailure::NotFound(_)));
        let denied = platform::OpenFailure::from_io(&std::io::Error::from(
            std::io::ErrorKind::PermissionDenied,
        ));
        assert!(matches!(denied, platform::OpenFailure::Denied(_)));
        let other = platform::OpenFailure::from_io(&std::io::Error::from(
            std::io::ErrorKind::UnexpectedEof,
        ));
        assert!(matches!(other, platform::OpenFailure::Other(_)));
        let text = platform::open_failure_text(Path::new("D:/x.md"), &notfound);
        assert!(text.contains("x.md"), "提示须含路径: {text}");
        assert!(!text.is_empty());
    }

    /// G-文档加载（端到端）：不存在的路径 → NotFound，而非 panic。
    #[test]
    fn load_document_missing_file_is_not_found() {
        let missing = std::env::temp_dir().join(format!("veil-missing-{}.md", std::process::id()));
        let r = load_document(&missing);
        assert!(
            matches!(r, Err(platform::OpenFailure::NotFound(_))),
            "不存在路径必须归因 NotFound"
        );
    }

    /// G-剪贴板：初始化失败的 Noop 兜底各方法安全返回（None/空），进程不 panic。
    #[test]
    fn clipboard_noop_degrades_safely() {
        use veil_ui::Clipboard;
        let mut noop = Noop;
        assert!(noop.get().is_none(), "Noop.get 必须 None");
        noop.set("x"); // 不应 panic
        assert!(noop.get_html().is_none());
        assert!(noop.get_image().is_none());
        assert!(noop.get_files().is_empty());
    }

    /// 便携模式判定：只认 exe 同目录的普通文件标记，显式 VEIL_HOME 永远优先。
    #[test]
    fn portable_home_requires_marker_and_respects_explicit_home() {
        let dir = temp_dir("portable");
        let exe = dir.join("veil.exe");
        std::fs::write(&exe, b"").unwrap();
        assert_eq!(portable_home(Some(&exe), None), None, "无标记不得启用");
        // 同名目录不是标记：避免把普通解压目录误判为便携版
        std::fs::create_dir(dir.join("veil.portable")).unwrap();
        assert_eq!(portable_home(Some(&exe), None), None, "目录不算标记");
        std::fs::remove_dir(dir.join("veil.portable")).unwrap();

        std::fs::write(dir.join("veil.portable"), b"marker\n").unwrap();
        assert_eq!(portable_home(Some(&exe), None), Some(dir.clone()));
        assert_eq!(
            portable_home(Some(&exe), Some(OsString::new())),
            Some(dir.clone()),
            "空 VEIL_HOME 视为未设置"
        );
        assert_eq!(
            portable_home(Some(&exe), Some(OsString::from(r"D:\isolated"))),
            None,
            "显式 VEIL_HOME 优先于便携标记"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
