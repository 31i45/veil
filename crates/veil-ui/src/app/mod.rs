//! winit + softbuffer 薄壳：事件翻译、脏块重建、帧合成与呈现。
//! 策略全在 editor/input；本层只做接线与像素搬运（INSTANCE §7 接缝）。

use std::collections::HashMap;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use softbuffer::{Context, Surface};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::{ElementState, Ime, MouseButton, MouseScrollDelta, WindowEvent};
use winit::event_loop::ActiveEventLoop;
#[cfg(windows)]
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::{Icon, Window, WindowId};

use crate::autosave::Autosave;
use crate::chrome::{self, Chrome, NoticeKind, Viewport};
use crate::docio::{decode, encode};
use crate::document::{history, recovery, session};
use crate::editor::Editor;
use crate::error::UiError;
use crate::geometry::{clamp_window_geom, ScreenRect, BASE_LINE_HEIGHT};
use crate::i18n::{clip_error, t, tf, Key};
use crate::image::{AssetStore, ImageData, ImageLoader};
use crate::input::{Key as InputKey, Mods};
use crate::interaction::ZOOM_WHEEL_PX;
use crate::math::MathRenderer;
use crate::mermaid_renderer::MermaidRenderer;
use crate::mode::Mode;
use crate::print::{Print, PrintState};
use crate::theme::{
    self, Config, ConfigStore, ExportStyle, SystemTheme, Theme, ThemeEnv, ThemeMode, WindowEffects,
    WindowGeom,
};
use crate::view::{
    quick_open, search, source_layout::SourceLayout, Cache, Frame, History, LayoutEngine, Outline,
    QuickOpen, Revs, Search,
};

// 各域 impl App 的注册由 lib.rs 的模块声明承担（同 crate 内 impl 自动链接）。

use crate::document::block_index::BlockIndex;
use crate::document::Persist;
use veil_core::{BlockContainer, BlockId, BlockKind, Range};

/// 外部文件监听轮询间隔（切片 16）：事件在实现侧入队，主线程按此节奏非阻塞取走。
/// 仅在有路径时设置唤醒，草稿空转不产生周期性唤醒。
const WATCH_POLL: Duration = Duration::from_millis(300);
/// 系统外观轮询间隔（切片 17）：仅在「跟随系统」时启用；注册表读取开销可忽略。
const THEME_POLL: Duration = Duration::from_secs(1);
/// 远程图片结果轮询间隔：仅在有 pending 请求时启用（干净文档不产生周期唤醒）。
const REMOTE_POLL: Duration = Duration::from_millis(100);
/// 光标闪烁半周期（600 ms 可见 / 600 ms 不可见）——标准文本编辑器节拍。
const CURSOR_BLINK: Duration = Duration::from_millis(600);

/// 状态栏提示的短暂存活时长（成功/普通提示）；新提示写入后重新计时。
/// 错误类通知（`NoticeKind::Error`）不参与该超时，保留到被新通知替换或用户处理。
const NOTICE_TTL: Duration = Duration::from_secs(6);

mod assets;
mod frame;
mod ports;
mod source_plain;
mod state;
mod theme_config;

pub use ports::*;
pub(crate) use state::*;

pub struct Doc {
    pub text: String,
    /// None = 无关联文件的草稿（Ctrl+S 拒绝，另存为待 chrome UI）。
    pub path: Option<PathBuf>,
    /// 读入时是否剥除了 BOM（保存时还原，保往返字节一致）。
    pub bom: bool,
    /// 启动恢复模式（0b）：无 CLI 参数时置 true——允许从崩溃恢复草稿/会话
    /// 最近文件重建文档；CLI 显式打开时置 false（恢复文件保留不动）。
    pub resume: bool,
    /// 启动即失败：以空白草稿开窗，并在首帧弹出应用内错误模态。
    pub open_error: Option<StartupError>,
}

/// 外部依赖端口聚合（公共 API）：所有产品层注入的 trait/配置打包成一个 struct，
/// 避免 run/App::new 参数列表继续膨胀。ThemeEnv / PersistEnv 在此保持分组，
/// 内部 AppPorts 会拆平它们。
pub struct Ports {
    pub clipboard: Box<dyn Clipboard>,
    pub store: Box<dyn FileStore>,
    /// 本地时钟：状态栏「已保存 HH:MM」的唯一时间来源（测试注入固定值）。
    pub clock: Box<dyn Clock>,
    pub math: Box<dyn MathRenderer>,
    pub mermaid: Box<dyn MermaidRenderer>,
    pub images: Box<dyn ImageLoader>,
    pub assets: Box<dyn AssetStore>,
    pub exporter: Box<dyn Exporter>,
    pub dialogs: Box<dyn FileDialog>,
    pub watcher: Box<dyn FileWatcher>,
    pub theme_env: ThemeEnv,
    pub persist_env: PersistEnv,
    pub print: Box<dyn Print>,
    pub url_opener: Box<dyn UrlOpener>,
    /// IME 锚点纠正（Windows 产品层注入；测试用空实现）。
    pub ime_anchor: Box<dyn ImeAnchor>,
}
pub(crate) struct App {
    pub(crate) doc: DocState,
    /// 启动时读入的配置（主题模式 + PDF 导出设置）；写回时整体落盘。
    pub(crate) config: Config,
    /// 自定义 Callout 表（启动时读 `callouts.json`）：重建编辑器时随文档解析注入。
    pub(crate) callouts: veil_core::CalloutRegistry,
    pub(crate) window_state: WindowState,
    pub(crate) editor: Editor,
    pub(crate) engine: LayoutEngine,
    /// 块几何索引（P1a）：全量块枚举的唯一缓存来源，替代每次读取时的 `blocks()`。
    pub(crate) index: BlockIndex,
    /// 派生缓存（布局/光栅/公式/图片/表格）与因果键查询。
    pub(crate) cache: Cache,
    /// 等待本地 Mermaid 渲染结果的自动预览队列（label 为匹配键）。
    pub(crate) pending_mermaid_auto: Vec<PendingMermaidAuto>,
    /// 已请求过的 Mermaid (source_hash, dark) 集合——同一源码 + 主题不重复请求。
    pub(crate) mermaid_auto_requested: std::collections::HashSet<(u64, bool)>,
    pub(crate) input_state: InputState,
    /// 11 个外部注入的端口（Clipboard / FileStore / MathRenderer / ImageLoader /
    /// AssetStore / Exporter / FileDialog / FileWatcher / ConfigStore / SystemTheme /
    /// WindowEffects）聚合为单结构（ADR-009 S5）。
    pub(crate) ports: AppPorts,
    pub(crate) persist_state: PersistState,
    pub(crate) ui_state: UIState,
    // —— 光标闪烁状态 —— //
    /// 当前光标是否可见（tick 中每 600 ms 翻转一次）。
    pub(crate) cursor_visible: bool,
    /// 最近一次可见性翻转时刻：`None` 表示尚未开始闪烁（或首次进入）。
    pub(crate) last_blink: Option<Instant>,
    /// 上一次 tick 记录的 caret 值——用于检测 caret 移动并立即重置可见性。
    pub(crate) last_seen_caret: usize,
    /// 推迟到首帧之后执行的启动工作（最近文件登记 / 文件监听启动）。
    pub(crate) deferred_startup: DeferredStartup,
}

/// 15 个平台端口聚合结构：能力集合，不携带状态语义（ADR-009 决策六）。
/// 全部为 Box<dyn Trait>，由产品层注入（veil/main.rs 各 impl 对应 trait）。
pub(crate) struct AppPorts {
    pub(crate) clipboard: Box<dyn Clipboard>,
    pub(crate) store: Box<dyn FileStore>,
    pub(crate) clock: Box<dyn Clock>,
    pub(crate) math: Box<dyn MathRenderer>,
    pub(crate) mermaid: Box<dyn MermaidRenderer>,
    pub(crate) images: Box<dyn ImageLoader>,
    pub(crate) assets: Box<dyn AssetStore>,
    pub(crate) exporter: Box<dyn Exporter>,
    pub(crate) dialogs: Box<dyn FileDialog>,
    pub(crate) watcher: Box<dyn FileWatcher>,
    pub(crate) config: Box<dyn ConfigStore>,
    pub(crate) system: Box<dyn SystemTheme>,
    pub(crate) effects: Box<dyn WindowEffects>,
    pub(crate) recovery: Box<dyn RecoveryStore>,
    pub(crate) session: Box<dyn SessionStore>,
    pub(crate) snapshot: Box<dyn SnapshotStore>,
    pub(crate) print: Box<dyn Print>,
    pub(crate) url_opener: Box<dyn UrlOpener>,
    pub(crate) ime_anchor: Box<dyn ImeAnchor>,
}

/// 启动文档决议（0b）：resume 模式下按「崩溃恢复 > 会话恢复 > 传入文档」重建。
/// 非 resume（CLI 显式打开）只加载最近列表（菜单需要），恢复文件保留不动。
fn startup_doc(ports: &mut AppPorts, doc: Doc) -> StartupDoc {
    let recent = ports
        .session
        .load()
        .map(|t| session::parse_session(&t))
        .unwrap_or_default();
    let mut out = StartupDoc {
        doc,
        baseline: None,
        recovered: false,
        missing: false,
        notice: String::new(),
        recovery_hash: None,
        recent,
    };
    if !out.doc.resume {
        return out;
    }
    // 1. 崩溃恢复优先：恢复文件 = 最后一个未保存状态
    if let Ok(bytes) = ports.recovery.load() {
        match recovery::decode_recovery(&bytes) {
            Ok(r) => {
                let disk = r.path.as_ref().and_then(|p| ports.store.load(p).ok());
                match disk {
                    // 恢复内容 == 磁盘内容：上次保存成功但清理残留失败——干净打开并自清
                    Some(d) if d == encode(&r.text, r.bom) => {
                        let _ = ports.recovery.clear();
                        out.doc.text = r.text;
                        out.doc.path = r.path;
                        out.doc.bom = r.bom;
                        out.baseline = Some(d);
                    }
                    _ => {
                        out.baseline = disk; // 磁盘读不到时 None → 以内容编码兜底
                        out.missing = r.path.is_some() && out.baseline.is_none();
                        // 恢复提示带上真实对象、时间与保存去向：路径为文件名的文件，无路径即「未命名草稿」；
                        // 时间为本次恢复发生的本地时刻（恢复文件本身不含时间戳）。保存去向按原路径
                        // 推导（父目录名），无路径时说明可直接选择新位置，避免提示只在状态栏止步。
                        let name = r
                            .path
                            .as_ref()
                            .and_then(|p| p.file_name())
                            .and_then(|n| n.to_str())
                            .unwrap_or(t(Key::UntitledDraft));
                        let save_hint = match r
                            .path
                            .as_ref()
                            .and_then(|p| p.parent())
                            .and_then(|dir| dir.file_name())
                            .and_then(|n| n.to_str())
                        {
                            Some(dir) => tf(Key::RecoveredSaveToDir, &[dir]),
                            None if r.path.is_some() => t(Key::RecoveredSaveToFile).to_string(),
                            None => t(Key::RecoveredSaveChooseLocation).to_string(),
                        };
                        let hhmm = ports.clock.local_hhmm();
                        out.notice = tf(Key::NoticeRecovered, &[name, &hhmm, &save_hint]);
                        out.doc.text = r.text;
                        out.doc.path = r.path;
                        out.doc.bom = r.bom;
                        out.recovered = true;
                        // 快照仍在磁盘上且已被本会话消费：记下它的指纹，保存成功时才能
                        // 正确作废。否则 clear_recovery 会误判「本会话没写过」而跳过清除，
                        // 导致旧草稿每次启动都被恢复、每次都要另存为（3e 修 R1）。
                        out.recovery_hash = Some(recovery::fnv64(&bytes));
                    }
                }
            }
            Err(e) => {
                // 损坏的恢复文件：忽略并清除（否则每次启动都报错；内容已在磁盘基线之外不可信）
                eprintln!("崩溃恢复文件损坏，已忽略: {e}");
                let _ = ports.recovery.clear();
            }
        }
    }
    // 2. 会话恢复：恢复未生效且传入的是无路径草稿（默认样例）→ 打开最近文件
    if !out.recovered && out.doc.path.is_none() {
        if let Some(last) = out.recent.first().cloned() {
            match ports
                .store
                .load(&last)
                .and_then(|b| decode(&b).map(|(t, bom)| (t, bom, b)))
            {
                Ok((text, bom, bytes)) => {
                    out.doc.text = text;
                    out.doc.path = Some(last);
                    out.doc.bom = bom;
                    out.baseline = Some(bytes);
                }
                Err(e) => eprintln!("会话恢复失败（打开默认文档） {}: {e}", last.display()),
            }
        }
    }
    out
}

/// 启动决议结果：文档 + 基线/脏态/提示等副产物。
struct StartupDoc {
    doc: Doc,
    /// 磁盘基线（恢复/会话场景）；None = 以 text 编码为基线（干净打开）。
    baseline: Option<Vec<u8>>,
    /// 崩溃恢复的脏文档：打开即标脏。
    recovered: bool,
    /// 恢复目标磁盘缺失/不可读：置 missing 提示态。
    missing: bool,
    notice: String,
    /// 启动时从恢复文件消费到的快照指纹（R1）：非 None 表示磁盘上尚存属于本会话文档的
    /// 恢复副本，保存成功后须清除；None 表示磁盘上无本会话副本（不得误清他处快照）。
    recovery_hash: Option<u64>,
    recent: Vec<PathBuf>,
}

impl App {
    pub(crate) fn new(doc: Doc, ports: Ports) -> Self {
        // 启动即失败的目标：文档以空白草稿开窗，错误在窗口建好后用应用内模态告知
        let open_error = doc.open_error.clone();
        let ThemeEnv {
            mut config,
            mut system,
            effects,
            callouts,
        } = ports.theme_env;
        let PersistEnv {
            recovery,
            session,
            snapshot,
        } = ports.persist_env;
        // 系统外观读不到（非 Windows/注册表异常）按浅色处理：不影响其它功能
        let system_dark = system.is_dark().unwrap_or(false);
        let high_contrast = system.is_high_contrast();
        let (app_config, config_notice) = match config.load() {
            Ok(text) => match theme::decode_config(text.as_bytes()) {
                Ok(p) if p.ignored == 0 => (p.config, String::new()),
                Ok(p) => (
                    p.config,
                    tf(Key::NoticeConfigIgnored, &[&p.ignored.to_string()]),
                ),
                Err(e) => (
                    Config::default(),
                    tf(Key::NoticeConfigInvalid, &[&e.to_string()]),
                ),
            },
            // 读取失败（含首跑文件不存在）：用默认配置。原始原因记入内部诊断通道
            // （diag 对用户不可见，首跑的"文件不存在"也在此记录，便于排查权限/损坏类失败）。
            Err(e) => {
                crate::diag::record("config", format!("配置读取失败，使用默认配置: {e}"));
                (Config::default(), String::new())
            }
        };
        crate::diag::perf_stage("app-config");
        // 跟随系统且高对比度开启时，强制使用高对比度主题（覆盖 light/dark）
        let theme = if app_config.mode == ThemeMode::System && high_contrast {
            Theme::high_contrast()
        } else {
            Theme::of(app_config.mode, system_dark)
        };
        // 导出样式随主题一起初始化：之后只在 refresh_theme_visuals 一处同步，避免两处漂移
        let export_style = ExportStyle::from_theme(&theme);
        crate::diag::perf_stage("app-theme");
        let mut ports = AppPorts {
            clipboard: ports.clipboard,
            store: ports.store,
            clock: ports.clock,
            math: ports.math,
            mermaid: ports.mermaid,
            images: ports.images,
            assets: ports.assets,
            exporter: ports.exporter,
            dialogs: ports.dialogs,
            watcher: ports.watcher,
            config,
            system,
            effects,
            recovery,
            session,
            snapshot,
            print: ports.print,
            url_opener: ports.url_opener,
            ime_anchor: ports.ime_anchor,
        };
        let start = startup_doc(&mut ports, doc);
        crate::diag::perf_stage("app-startup-doc");
        let mut editor = Editor::new_with_callouts(&start.doc.text, &callouts);
        crate::diag::perf_stage("app-editor");
        if start.recovered {
            editor.set_dirty(true); // 恢复内容相对磁盘基线是未保存修改
        }
        let initial_caret = editor.caret();
        let mut persist = Persist::default();
        if start.missing {
            persist.set_missing(true);
        }
        // 图片缓存字节上限固化为常量 DEFAULT_IMAGE_CACHE_LIMIT_MB（200 MiB，0 = 不限制）
        let mut cache = Cache::default();
        cache.set_image_limit_mb(theme::DEFAULT_IMAGE_CACHE_LIMIT_MB);
        // 字体系统在 LayoutEngine::new 内创建：提前绑定到局部变量，便于在其后埋点。
        let engine = LayoutEngine::new();
        crate::diag::perf_stage("app-fonts");
        let mut app = App {
            doc: DocState {
                path: start.doc.path.clone(),
                history_key: start
                    .doc
                    .path
                    .as_deref()
                    .map(history::doc_key)
                    .unwrap_or_else(history::session_key),
                bom: start.doc.bom,
                baseline: start
                    .baseline
                    .unwrap_or_else(|| encode(&start.doc.text, start.doc.bom)),
                export_style,
            },
            config: app_config,
            window_state: WindowState::default(),
            editor,
            engine,
            index: BlockIndex::default(),
            cache,
            pending_mermaid_auto: Vec::new(),
            mermaid_auto_requested: std::collections::HashSet::new(),
            callouts,
            input_state: InputState {
                revs: Revs::default(),
                mouse: PhysicalPosition::new(0.0, 0.0),
                pointer_known: false,
                mods: Mods::default(),
                scale: 1.0,
                dpi_scale: 1.0,
                user_zoom: 1.0,
                zoom_accum: 0.0,
                theme,
                system_dark,
                high_contrast,
                last_theme_check: None,
                drop_file: None,
                source_mode: false,
            },
            ports,
            persist_state: PersistState {
                persist,
                autosave: Autosave::default(),
                recovery_hash: start.recovery_hash,
                recovery_failed_at: None,
                recent: start.recent,
                last_saved_hhmm: None,
                snapshot_deadline: None,
            },
            ui_state: UIState::default(),
            cursor_visible: true,
            last_blink: None,
            last_seen_caret: initial_caret,
            deferred_startup: DeferredStartup::default(),
        };
        app.ui_state.chrome.notify(
            if start.notice.is_empty() {
                config_notice
            } else {
                start.notice // 恢复提示优先于配置提示
            },
            NoticeKind::Info,
        );
        app.engine.set_syntax_colors(app.input_state.theme.syntax);
        app.engine.set_link_color(app.input_state.theme.link);
        app.engine.set_muted_color(app.input_state.theme.muted);
        // 正文排版（字号/行高/字体族）：必须在首次排版前设置；缓存此时为空，无需失效。
        app.engine.set_doc_typography(
            app.config.doc_font_size,
            app.config.doc_line_height,
            app.config.doc_font_family,
            app.config.doc_font_face.as_deref(),
        );
        app.engine
            .set_doc_margin(app.config.doc_margin, app.config.doc_margin_px);
        app.doc.export_style.font_family = app.engine.doc_face();
        app.refresh_index();
        crate::diag::perf_stage("app-index");
        // 真实 `recompute_geometry()` 推迟到首次 render 的 `geometry_stale` 分支。
        // 窗口尚未创建时 cosmic-text 无 viewport，提前重算只会在 cache.layout()
        // 上做全量 miss 判定（每块构造 BaseKey + 哈希 + 查表），算完首次 render 还会
        // 重跑一次——直接删掉，让 estimate_geometry 用 est_h 先顶一下。
        // 启动即登记最近文件（CLI 打开/会话恢复/崩溃恢复路径统一入口）+ 启动文件监听：
        // 两者都不影响首帧内容（最近列表只喂菜单/快速打开，监听只为后续外部变更轮询），
        // 推迟到首帧呈现后再执行，把会话落盘与监听线程创建的 IO 移出首帧关键路径。
        // 语义不变：`flush_deferred_startup` 在首次呈现（或兜底显示）后必执行一次。
        if let Some(p) = app.doc.path.clone() {
            app.deferred_startup.note_opened = Some(p);
        }
        app.deferred_startup.watch = true;
        if let Some(err) = open_error {
            // 窗口建不起来时这条详情就是用户唯一能看到的线索，先留存再交给应用内模态。
            app.window_state.startup_error = Some(err.message.clone());
            app.show_startup_error(err);
        }
        app
    }
}
/// 首窗默认逻辑尺寸（无窗口几何记录时使用）。
const DEFAULT_WIN_W: u32 = 900;
const DEFAULT_WIN_H: u32 = 700;
/// 主窗口最小内部尺寸（逻辑像素）：再小状态栏与多行通知浮层就压成不可读。
/// 仍小于默认 900×700，小屏上不会被强行放大。
pub(crate) const MIN_WINDOW_SIZE: (f32, f32) = (520.0, 360.0);
/// 最小高度须完整容纳的通知行数（错误通知常驻，必须可读）。
#[cfg(test)]
pub(crate) const MIN_NOTICE_LINES: f32 = 4.0;
/// 非客户区预留（物理像素）：覆盖标题栏与边框；150% 下实测约 22×56。
const NON_CLIENT_W: u32 = 24;
const NON_CLIENT_H: u32 = 64;
/// 首窗与工作区边缘的留白（物理像素，每侧）：避免贴住任务栏/屏幕边缘。
const WORK_AREA_MARGIN: u32 = 8;

/// 系统主显示器工作区（物理像素）：Windows 用 `SPI_GETWORKAREA` 扣除任务栏/停靠栏；
/// 非 Windows 或调用失败返回 None，由 winit 显示器整屏矩形回退。
#[cfg(windows)]
fn system_work_area() -> Option<ScreenRect> {
    #[repr(C)]
    struct WorkRect {
        left: i32,
        top: i32,
        right: i32,
        bottom: i32,
    }
    #[link(name = "user32")]
    extern "system" {
        fn SystemParametersInfoW(
            action: u32,
            param: u32,
            data: *mut core::ffi::c_void,
            win_ini: u32,
        ) -> i32;
    }
    const SPI_GETWORKAREA: u32 = 0x0030;
    let mut rect = WorkRect {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    // SAFETY: rect 是有效的可写 RECT；SPI_GETWORKAREA 只写入该结构，不持有指针。
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut rect as *mut WorkRect).cast(), 0)
    };
    if ok == 0 {
        return None;
    }
    let w = (rect.right - rect.left).max(0) as u32;
    let h = (rect.bottom - rect.top).max(0) as u32;
    (w > 0 && h > 0).then_some(ScreenRect {
        x: rect.left,
        y: rect.top,
        w,
        h,
    })
}

#[cfg(not(windows))]
fn system_work_area() -> Option<ScreenRect> {
    None
}

/// 首窗几何：把默认逻辑尺寸收敛到当前显示器工作区（优先 `work_area`，否则整屏）
/// 内并居中，保证窗口与标题栏不越界且不压住任务栏。
/// `screens` 为空（无显示器信息）时原样返回默认尺寸。
pub(crate) fn fit_initial_window(
    desired_w: u32,
    desired_h: u32,
    screens: &[(ScreenRect, f32)],
    work_area: Option<(ScreenRect, f32)>,
) -> WindowGeom {
    let Some(&(screen, screen_scale)) = screens.first() else {
        return WindowGeom {
            width: desired_w.max(1),
            height: desired_h.max(1),
            x: 0,
            y: 0,
        };
    };
    let (area, scale) = work_area.unwrap_or((screen, screen_scale));
    let scale = if scale.is_finite() && scale > 0.0 {
        scale
    } else {
        1.0
    };
    let chrome_w = 2 * WORK_AREA_MARGIN + NON_CLIENT_W;
    let chrome_h = 2 * WORK_AREA_MARGIN + NON_CLIENT_H;
    let max_w = (((area.w.saturating_sub(chrome_w)) as f32) / scale)
        .floor()
        .max(1.0) as u32;
    let max_h = (((area.h.saturating_sub(chrome_h)) as f32) / scale)
        .floor()
        .max(1.0) as u32;
    // 最小尺寸是硬约束：工作区极小时也不能把窗口收敛到不可读尺寸；
    // 由 winit 的最小尺寸保证真实窗口不会更小。
    let (min_w, min_h) = (MIN_WINDOW_SIZE.0 as u32, MIN_WINDOW_SIZE.1 as u32);
    let width = desired_w.clamp(min_w, max_w.max(min_w));
    let height = desired_h.clamp(min_h, max_h.max(min_h));
    let phys_w = (width as f32 * scale).round() as i64;
    let phys_h = (height as f32 * scale).round() as i64;
    let outer_w = phys_w + NON_CLIENT_W as i64;
    let outer_h = phys_h + NON_CLIENT_H as i64;
    let avail_w = area.w as i64 - i64::from(2 * WORK_AREA_MARGIN);
    let avail_h = area.h as i64 - i64::from(2 * WORK_AREA_MARGIN);
    let x = area.x as i64 + i64::from(WORK_AREA_MARGIN) + (avail_w - outer_w).max(0) / 2;
    let y = area.y as i64 + i64::from(WORK_AREA_MARGIN) + (avail_h - outer_h).max(0) / 2;
    let clamp_pos = |v: i64| v.clamp(i32::MIN as i64, i32::MAX as i64) as i32;
    WindowGeom {
        width,
        height,
        x: clamp_pos(x),
        y: clamp_pos(y),
    }
}
impl App {
    /// 记录启动失败详情：已有文档打开错误时保留（用户更关心打开了什么），追加窗口侧诊断。
    fn record_startup_error(&mut self, detail: String) {
        self.window_state.startup_error = Some(match self.window_state.startup_error.take() {
            Some(existing) => format!("{existing}\n{detail}"),
            None => detail,
        });
    }

    /// 以隐藏状态创建窗口并完成 surface 准备。首次显示由调用方随后调用
    /// `begin_startup` 触发。
    pub(crate) fn create_window_hidden(
        &mut self,
        event_loop: &ActiveEventLoop,
    ) -> Option<WindowId> {
        if self.window_state.window.is_some() {
            return None;
        }
        // 窗口几何（3d）：读回上次退出时的逻辑尺寸 + 物理坐标，先按当前显示器集合夹取，
        // 避免显示器拔出/分辨率改变后窗口落在屏外。无几何记录时把默认 900×700
        // 收敛到当前主显示器工作区（150% 小屏 + 任务栏下不再被遮挡）并居中。
        let monitor_rect = |m: &winit::monitor::MonitorHandle| {
            let pos = m.position();
            let size = m.size();
            (
                ScreenRect {
                    x: pos.x,
                    y: pos.y,
                    w: size.width,
                    h: size.height,
                },
                m.scale_factor() as f32,
            )
        };
        let mut monitors: Vec<(ScreenRect, f32)> = event_loop
            .available_monitors()
            .map(|m| monitor_rect(&m))
            .collect();
        // 工作区来自系统主显示器：把主显示器排到首位，保证工作区与其缩放同源。
        let primary = event_loop.primary_monitor().map(|m| monitor_rect(&m));
        if let Some((primary_rect, _)) = primary {
            if let Some(i) = monitors.iter().position(|(rect, _)| *rect == primary_rect) {
                monitors.swap(0, i);
            }
        }
        let screens: Vec<ScreenRect> = monitors.iter().map(|(s, _)| *s).collect();
        let saved_geom = self.config.window.map(|g| clamp_window_geom(g, &screens));
        // 工作区只服务「无保存几何」的默认尺寸与居中：有保存几何时那次系统查询是纯浪费，
        // 因此把查询与默认几何一起按需计算（几何结果与原来完全一致）。
        let mut geom = saved_geom.unwrap_or_else(|| {
            let work_area = match (primary, monitors.first()) {
                (Some((primary_rect, primary_scale)), Some((first, _)))
                    if *first == primary_rect =>
                {
                    system_work_area().map(|area| (area, primary_scale))
                }
                _ => None,
            };
            fit_initial_window(DEFAULT_WIN_W, DEFAULT_WIN_H, &monitors, work_area)
        });
        // 历史几何可能记录过更小的尺寸：最小尺寸对恢复路径同样是硬约束。
        geom.width = geom.width.max(MIN_WINDOW_SIZE.0 as u32);
        geom.height = geom.height.max(MIN_WINDOW_SIZE.1 as u32);
        let attrs = Window::default_attributes()
            .with_title(self.title_text())
            .with_inner_size(LogicalSize::new(geom.width as f32, geom.height as f32))
            .with_min_inner_size(LogicalSize::new(MIN_WINDOW_SIZE.0, MIN_WINDOW_SIZE.1))
            .with_position(PhysicalPosition::new(geom.x, geom.y))
            // 3e 修 A1：exe 内嵌 ICO 只喂任务栏/文件管理器，标题栏图标须显式设置
            .with_window_icon(Some(
                Icon::from_rgba(crate::icon::icon_rgba(), 32, 32).expect("32×32 RGBA 尺寸恒合法"),
            ))
            // 首帧完整性（Task 5）：首帧准备好之前不显示，避免露出黑色未绘制区域
            .with_visible(false);
        let window = match event_loop.create_window(attrs) {
            Ok(w) => Arc::new(w),
            Err(e) => {
                let msg = tf(Key::FatalWindowCreateDetail, &[&e.to_string()]);
                eprintln!("{msg}");
                self.record_startup_error(msg);
                return None;
            }
        };
        window.set_ime_allowed(true);
        self.input_state.set_dpi(window.scale_factor() as f32);
        crate::diag::set_dpi_scale(self.input_state.scale);
        let context = match Context::new(window.clone()) {
            Ok(c) => c,
            Err(e) => {
                let msg = tf(Key::FatalWindowRenderDetail, &[&e.to_string()]);
                eprintln!("{msg}");
                self.record_startup_error(msg);
                return None;
            }
        };
        self.window_state.surface_size = None;
        self.window_state.surface = Surface::new(&context, window.clone()).ok();
        self.set_ime_area();
        self.window_state.window = Some(window);
        // 窗口外观效果（深色标题栏/擦除色/动效开关）推迟到首帧呈现后、显示前执行：
        // 窗口在首帧前始终隐藏，晚几毫秒不可见，却把这段 DWM/系统查询移出窗口创建段。
        // 隐藏窗口不会收到首次 Resized：必须在首次 paint 前显式设置 surface 尺寸，
        // 否则 softbuffer 的 buffer_mut() 会 panic（Must set size of surface...）。
        self.sync_surface_to_client();
        let id = self.window_state.window.as_ref().map(|w| w.id());
        crate::diag::perf_stage("window-created");
        id
    }

    /// 把 surface 尺寸显式同步到当前客户区（隐藏窗口收不到首次 Resized）。
    /// 尺寸取 `win_size()`：恒非零且与 `render` 产出的帧一致，避免「未 resize 就
    /// buffer_mut()」的启动 panic。resize 失败时保持未知尺寸，交由 present 的
    /// 尺寸检查与 1s 兜底处理，不在这里 panic。
    fn sync_surface_to_client(&mut self) {
        let (w, h) = self.win_size();
        let (Some(w), Some(h)) = (NonZeroU32::new(w), NonZeroU32::new(h)) else {
            return;
        };
        let Some(surface) = self.window_state.surface.as_mut() else {
            return;
        };
        if surface.resize(w, h).is_ok() {
            self.window_state.surface_size = Some((w.get(), h.get()));
        }
    }

    /// 进入首帧隐藏阶段并立即尝试显示。
    pub(crate) fn begin_startup(&mut self) {
        self.window_state.startup = Some(StartupGate::new(Instant::now()));
        self.try_show_first_frame();
    }

    /// 在当前客户区尺寸上完成一次同步首帧：先合并待处理尺寸变化，再 render + present。
    /// 呈现成功即显示；`present` 失败时保持隐藏，等 Resized/DPI 事件重试，超时兜底。
    /// surface 尺寸已在 `create_window_hidden` 中显式同步；`present` 仍会在 buffer_mut 前
    /// 复核尺寸（隐藏窗口/DPI 变化后不依赖 Resized 一定到达）。
    pub(crate) fn try_show_first_frame(&mut self) {
        if self.window_state.startup.is_none() {
            return;
        }
        // 呈现面不可用（softbuffer 创建/取缓冲失败）：无从「准备好首帧」，
        // 直接显示并由窗口类背景画刷（主题底色）兜底，避免白等 1 秒。
        if self.window_state.surface.is_none() {
            self.settle_startup(true, Instant::now());
            return;
        }
        self.apply_pending_resize();
        crate::diag::perf_stage("first-render-start");
        let _ = self.render();
        let presented = self.present();
        self.settle_startup(presented, Instant::now());
    }

    /// 首帧状态机推进：成功立即显示；超时（无论成败）兜底显示。显示只执行一次。
    fn settle_startup(&mut self, presented: bool, now: Instant) {
        let Some(gate) = self.window_state.startup.as_mut() else {
            return;
        };
        // 只有「首次 present 成功」才算真实首帧；超时兜底显示不打印首帧埋点。
        let first_present = gate.on_present(presented);
        if !(first_present || gate.on_timeout(now)) {
            return;
        }
        self.window_state.startup = None;
        if first_present {
            // 两条都走 stage 异步通道：先入队 `first-present`，再由首帧埋点在
            // 取值后统一排空，保证首帧后立刻退出的进程也不丢最后一行。
            crate::diag::perf_stage("first-present");
            crate::diag::perf_trace_first_frame();
        }
        // 窗口外观效果（深色标题栏 + 擦除色）必须先于显示落地：否则首次显示可能闪系统底色。
        // 无窗口（headless）时同样推进守门状态，效果调用本身静默跳过。
        self.apply_deferred_window_effects();
        if let Some(window) = &self.window_state.window {
            window.set_visible(true);
            window.request_redraw();
        }
        // 首帧已呈现（或超时兜底显示）：执行推迟的非关键启动工作。
        // 放在 set_visible 之后，保证上屏路径不被会话落盘/监听线程创建耽误。
        self.flush_deferred_startup();
    }

    /// 执行推迟到首帧之后的窗口外观效果：深色标题栏 + 擦除色 + 动效开关。
    /// 幂等，只执行一次（present 重试、尺寸变化重做首帧都复用本入口）。
    /// 主题切换仍走 `apply_window_effects`（`refresh_theme_visuals`），不受此守门影响。
    fn apply_deferred_window_effects(&mut self) {
        if self.window_state.effects_applied {
            return;
        }
        self.window_state.effects_applied = true;
        self.apply_window_effects();
        // 动效开关（S6）：系统「显示动画」关闭时悬停高亮立即到位。
        // 首帧画面不含过渡中间态（无悬停/展开菜单），推迟到显示前不影响首帧像素。
        let animations = self.ports.system.animations_enabled();
        self.set_animations(animations);
    }

    /// 执行推迟到首帧之后的启动工作（最近文件登记 + 文件监听）。幂等，只执行一次。
    /// 语义与 `App::new` 中原先的就地调用完全一致，仅时间点更晚。
    pub(crate) fn flush_deferred_startup(&mut self) {
        if let Some(path) = self.deferred_startup.note_opened.take() {
            self.note_opened(path);
        }
        if std::mem::take(&mut self.deferred_startup.watch) {
            self.watch_current();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    /// 启动失败可统一打印并装进 `Box<dyn Error>`（上层消费契约）。
    #[test]
    fn startup_error_display_and_error_trait() {
        let e = StartupError {
            path: PathBuf::from("D:/docs/笔记.md"),
            title: "打开失败".into(),
            message: "无法读取 D:/docs/笔记.md：文件不存在".into(),
        };
        assert!(e.to_string().contains("笔记.md"), "{e}");
        let boxed: Box<dyn std::error::Error> = Box::new(e);
        assert!(!boxed.to_string().is_empty());
    }
}
