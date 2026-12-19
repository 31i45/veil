//! 仅 T5 语料 harness 使用的只读门面（`#[doc(hidden)]`）。
//!
//! 产品路径不经过本模块：它只把既有的 headless `App`（无窗口、无副作用端口）
//! 装配起来，并向集成测试暴露块几何、纯文本、模式开关、光标带与打印分页模型。
//! 不新增依赖、不改变任何产品行为；所有端口均为空实现。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::app::{
    App, Clipboard, Clock, Doc, Exporter, FileDialog, FileEvent, FileStore, FileWatcher, Ports,
    RecoveryStore, SessionStore, SnapshotMeta, SnapshotStore, UrlOpener,
};
use crate::chrome;
use crate::error::UiError;
use crate::image::{AssetMigration, AssetStore, ImageData, ImageLoader};
use crate::math::{MathImage, MathRenderer};
use crate::mermaid_renderer::{MermaidImage, MermaidRenderer};
use crate::print::{NoPrint, PrintSession};
use crate::theme::{ConfigStore, ExportStyle, NativeWindow, SystemTheme, ThemeEnv, WindowEffects};
use veil_core::{BlockKind, Range};

/// 主题入口闭集透传：qa 门面已隐藏，外部取证只需要这四项。
pub use crate::theme::ThemeFlavor;

/// 命中区类别（与 `chrome::HitKind` 一一对应；qa 门面对外暴露的稳定名称）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QaHitKind {
    MenuItem,
    StatusAction,
    Scrollbar,
    Document,
}

/// 一个命中区/控件矩形（物理像素）。
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct QaHit {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub kind: QaHitKind,
    /// 位于已展开弹出菜单内：静止态预算计数时排除。
    pub expanded: bool,
}

/// chrome 出场四态（只读投影，供时序断言）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum QaChromeState {
    Revealed,
    Showing,
    Hiding,
    Hidden,
}

fn qa_hit_kind(kind: chrome::HitKind) -> QaHitKind {
    match kind {
        chrome::HitKind::MenuItem => QaHitKind::MenuItem,
        chrome::HitKind::StatusAction => QaHitKind::StatusAction,
        chrome::HitKind::Scrollbar => QaHitKind::Scrollbar,
        chrome::HitKind::Document => QaHitKind::Document,
    }
}

fn qa_hit(r: chrome::HitRect) -> QaHit {
    QaHit {
        x: r.x,
        y: r.y,
        w: r.w,
        h: r.h,
        kind: qa_hit_kind(r.kind),
        expanded: r.expanded,
    }
}

/// 单块几何（逻辑像素，文档坐标）：用途仅为 harness 的不重叠/越界断言。
pub struct QaBlock {
    pub kind: BlockKind,
    pub top: f32,
    pub height: f32,
    /// 因祖先 `<details>` 折叠而不可见：此时高度 0 属预期，harness 不得判为缺陷。
    pub details_hidden: bool,
}

/// 打字机模式下的光标带（物理像素，屏幕坐标）。
pub struct QaCaret {
    pub y: f32,
    pub h: f32,
    pub viewport_y: f32,
    pub viewport_h: f32,
    pub scroll: f32,
    pub max_scroll: f32,
}

/// 打印模型的分页结构。
pub struct QaPrint {
    pub pages: usize,
    pub breaks: Vec<f32>,
    pub total_h: f32,
}

/// headless App 包装：构造后即完成索引/字体系统初始化，无窗口与文件副作用。
pub struct QaApp {
    app: App,
}

impl QaApp {
    pub fn new(text: &str) -> Self {
        Self::new_with_callouts(text, &veil_core::CalloutRegistry::default())
    }

    /// 带自定义 Callout 配置的 headless App（harness 的 ADJC Callout 用例使用）：
    /// 只影响 `> [!NAME]` 的解析分类，不改变任何产品默认行为。
    pub fn new_with_callouts(text: &str, callouts: &veil_core::CalloutRegistry) -> Self {
        Self {
            app: App::new(
                Doc {
                    text: text.to_string(),
                    path: None,
                    bom: false,
                    resume: false,
                    open_error: None,
                },
                qa_ports(callouts),
            ),
        }
    }

    /// 触发一次真实渲染（视口驱动惰性排版 + 几何重算）。
    pub fn render(&mut self) {
        let _ = self.app.render();
    }

    /// 时间输入：与产品事件循环同一入口（离场延迟、淡化与自动保存都只读该时刻）。
    pub fn tick(&mut self, now: Instant) {
        self.app.tick(now);
    }

    /// 指针位置（物理像素）：与 `CursorMoved` 写入的字段同源，不绕过状态机。
    pub fn set_pointer(&mut self, x: f64, y: f64) {
        self.app.input_state.mouse = winit::dpi::PhysicalPosition::new(x, y);
        self.app.input_state.pointer_known = true;
    }

    /// 主题入口（四值闭集）：与产品 `ThemeFlavor::resolve` 同一条路径。
    pub fn set_flavor(&mut self, flavor: ThemeFlavor) {
        self.app.input_state.theme = flavor.resolve(self.app.input_state.system_dark);
        self.app.input_state.high_contrast = matches!(flavor, ThemeFlavor::HighContrast);
        self.app.refresh_theme_visuals();
    }

    /// 缩放（`{1.0, 1.25, 1.5, 2.0}`）：与 `ScaleFactorChanged` 同一条路径。
    pub fn set_scale(&mut self, scale: f32) {
        self.app.input_state.set_dpi(scale);
        self.app.ui_state.chrome.clear_label_cache();
        self.app.refresh_index();
        self.app.ensure_layouts_visible();
        self.app.ensure_math_visible();
        self.app.ensure_tables_visible();
        self.app.recompute_geometry();
    }

    /// 命中区枚举（与绘制同源几何；退场后不含菜单标题）。
    pub fn hit_regions(&self) -> Vec<QaHit> {
        let (w, h) = self.app.win_size();
        let vp = self.app.viewport();
        let scale = self.app.input_state.scale;
        let recent = self.app.recent_labels();
        chrome::hit_rects(
            w as f32,
            h as f32,
            scale,
            vp,
            self.app.doc_height(),
            self.app.ui_state.chrome.open,
            &recent,
            self.app.ui_state.chrome.popup_scroll,
            self.app.ui_state.chrome.chrome_visible(),
        )
        .into_iter()
        .map(qa_hit)
        .collect()
    }

    /// 上一帧实际绘制的控件矩形（供与 `hit_regions` 做一一对应断言）。
    pub fn painted_controls(&self) -> Vec<QaHit> {
        self.app
            .ui_state
            .chrome
            .painted
            .iter()
            .copied()
            .map(qa_hit)
            .collect()
    }

    /// chrome 出场四态（只读）。
    pub fn chrome_state(&self) -> QaChromeState {
        match self.app.ui_state.chrome.chrome_state() {
            chrome::Visibility::Revealed => QaChromeState::Revealed,
            chrome::Visibility::Showing => QaChromeState::Showing,
            chrome::Visibility::Hiding => QaChromeState::Hiding,
            chrome::Visibility::Hidden => QaChromeState::Hidden,
        }
    }

    /// 退场态 `Esc` 连按召回：与产品键盘路由同一入口。
    pub fn press_escape(&mut self) {
        self.app.route_key_with_focus(crate::input::Key::Escape);
    }

    /// 打开「关于」模态（契约 §十二 第 3 条单层遮罩验证用）。
    pub fn open_about_modal(&mut self) {
        self.app.show_about_modal();
    }

    /// 设置焦点压暗档位（写产品配置字段，绘制层同一读取路径）。
    pub fn set_focus_dim(&mut self, percent: u8) {
        self.app.config.focus_dim_percent = percent;
    }

    /// 当前焦点压暗档位（切换主题/DPI 后必须保持不变）。
    pub fn focus_dim_percent(&self) -> u8 {
        self.app.config.focus_dim_percent
    }

    /// 清空状态栏提示：像素断言前剔除「专注模式已开启/关闭」等提示文字差异。
    pub fn clear_notice(&mut self) {
        self.app.ui_state.chrome.notice.clear();
    }

    pub fn blocks(&self) -> Vec<QaBlock> {
        self.app
            .index
            .blocks
            .iter()
            .map(|g| QaBlock {
                kind: g.kind.clone(),
                top: g.top,
                height: g.height,
                details_hidden: g.details_hidden,
            })
            .collect()
    }

    pub fn total_h(&self) -> f32 {
        self.app.index.total_h
    }

    /// 文档源文本（Markdown 原文；模式开关是纯视觉，不应改变它）。
    pub fn text(&self) -> String {
        let s = self.app.editor.session();
        s.text_slice(Range::new(0, s.text_len()))
            .unwrap_or_default()
    }

    /// 渲染一帧并取回位图：`(宽, 高, XRGB u32 像素)`，与 `Frame::pixels` 同源。
    /// headless 下无 surface，`render()` 仍产出完整帧（present 侧才是唯一外部副作用）。
    pub fn render_pixels(&mut self) -> (u32, u32, Vec<u32>) {
        let frame = self.app.render();
        (frame.width, frame.height, frame.pixels.clone())
    }

    /// 把一条 winit 窗口事件喂给 headless App（与产品事件循环同一入口）。
    /// 合成指针/滚轮/IME 事件因此可以走完整的状态机，而不是绕过它直调内部方法。
    pub fn window_event(&mut self, event: winit::event::WindowEvent) {
        self.app.handle_window_event(event);
    }

    /// 正文光标偏移（UTF-8 字节）。
    pub fn caret_offset(&self) -> usize {
        self.app.editor.caret()
    }

    /// 当前选区（半开区间，UTF-8 字节）；无选区为 None。
    pub fn selection(&self) -> Option<(usize, usize)> {
        self.app.editor.selection().map(|r| (r.start, r.end))
    }

    /// 当前 IME 组合串（文本 + 串内光标区间）；无组合态为 None。
    pub fn preedit(&self) -> Option<(String, Option<(usize, usize)>)> {
        self.app
            .editor
            .preedit()
            .map(|p| (p.text.clone(), p.cursor))
    }

    /// 偏移所在块在 `blocks()` 中的下标；偏移落在所有块范围外为 None。
    pub fn block_index_at(&self, offset: usize) -> Option<usize> {
        self.app
            .index
            .blocks
            .iter()
            .position(|g| g.range.start <= offset && offset < g.range.end)
    }

    pub fn toggle_focus(&mut self) {
        self.app.toggle_focus();
    }

    pub fn toggle_typewriter(&mut self) {
        self.app.toggle_typewriter();
    }

    /// 把光标放到中段块起点（多字节安全：取块区间起点，必为字符边界）。
    pub fn set_caret_middle(&mut self) {
        let n = self.app.index.blocks.len();
        if n == 0 {
            return;
        }
        let start = self.app.index.blocks[n / 2].range.start;
        self.app.editor.set_caret(start);
    }

    pub fn scroll_to_caret(&mut self) {
        self.app.scroll_to_caret();
    }

    pub fn caret(&mut self) -> QaCaret {
        let vp = self.app.viewport();
        let (_, y, h) = self.app.caret_screen();
        let max_scroll = chrome::max_scroll(vp, self.app.doc_height());
        QaCaret {
            y,
            h,
            viewport_y: vp.y,
            viewport_h: vp.h,
            scroll: self.app.window_state.scroll_y,
            max_scroll,
        }
    }

    /// 打印模型：进入打印态（全量重排 + 分页），取页数/断点后立即恢复屏幕态。
    /// 物理打印（GDI 设备上下文）不在本门面内，harness 一律记 NOT RUN。
    pub fn print_model(&mut self, w: u32, h: u32) -> QaPrint {
        let mut session = PrintSession::for_qa(&mut self.app);
        let pages = session.begin(w, h, 1.0);
        let breaks = session.page_breaks().to_vec();
        // 打印态下的文档高度（页帧语义）；`end()` 后恢复为屏幕语义，故须先取。
        let total_h = session.app.doc_height();
        session.end();
        QaPrint {
            pages,
            breaks,
            total_h,
        }
    }
}

// ---- 端口：全部空实现（headless，无 IO/无 GUI） ----

struct QaClipboard;
impl Clipboard for QaClipboard {
    fn get(&mut self) -> Option<String> {
        None
    }
    fn set(&mut self, _text: &str) {}
}

struct QaStore;
impl FileStore for QaStore {
    fn load(&mut self, path: &Path) -> Result<Vec<u8>, UiError> {
        Err(UiError::port_unsupported(
            "qa store",
            format!("不读取文件（{}）", path.display()),
        ))
    }
    fn save(&mut self, _path: &Path, _data: &[u8]) -> Result<(), UiError> {
        Ok(())
    }
}

struct QaClock;
impl Clock for QaClock {
    fn local_hhmm(&self) -> String {
        "00:00".into()
    }
}

struct QaMath;
impl MathRenderer for QaMath {
    fn render(
        &mut self,
        _tex: &str,
        _display: bool,
        _scale: f32,
        _color: [u8; 3],
    ) -> Result<MathImage, UiError> {
        Err(UiError::port_unsupported("qa matherer", "未注入公式渲染器"))
    }
}

struct QaMermaid;
impl MermaidRenderer for QaMermaid {
    fn request(&mut self, _label: String, _source: String, _dark: bool) {}
    fn poll(&mut self) -> Vec<(String, Result<MermaidImage, UiError>)> {
        Vec::new()
    }
    fn set_dpi_scale(&mut self, _scale: f32) {}
}

struct QaImages;
impl ImageLoader for QaImages {
    fn load(&mut self, path: &Path) -> Result<ImageData, UiError> {
        Err(UiError::port_unsupported(
            "qa images",
            format!("不读取图片（{}）", path.display()),
        ))
    }
}

struct QaAssets;
impl AssetStore for QaAssets {
    fn save_pasted_image(&mut self, _doc: &Path, _image: &ImageData) -> Result<String, UiError> {
        Err(UiError::port_unsupported("qa assets", "只读"))
    }
    fn migrate_relative_assets(
        &mut self,
        _old_doc: &Path,
        _new_doc: &Path,
        _urls: &[String],
    ) -> AssetMigration {
        AssetMigration::default()
    }
}

struct QaExporter;
impl Exporter for QaExporter {
    fn export_html(
        &mut self,
        _session: &veil_core::Session,
        _style: ExportStyle,
        _source_path: Option<&Path>,
        _target: Option<&Path>,
        _mermaids: Option<&HashMap<veil_core::BlockId, MermaidImage>>,
    ) -> Result<PathBuf, UiError> {
        Err(UiError::port_unsupported("qa exporter", "只读"))
    }
}

struct QaDialogs;
impl FileDialog for QaDialogs {
    fn open_markdown(&mut self) -> Option<PathBuf> {
        None
    }
    fn save_markdown(&mut self, _suggested: &str) -> Option<PathBuf> {
        None
    }
}

struct QaWatcher;
impl FileWatcher for QaWatcher {
    fn watch(&mut self, _path: &Path) -> Result<(), UiError> {
        Ok(())
    }
    fn unwatch(&mut self) {}
    fn poll(&mut self) -> Vec<FileEvent> {
        Vec::new()
    }
}

struct QaUrl;
impl UrlOpener for QaUrl {
    fn open_url(&mut self, _url: &str) -> Result<(), UiError> {
        Ok(())
    }
}

struct QaConfig;
impl ConfigStore for QaConfig {
    fn load(&mut self) -> Result<String, UiError> {
        Err(UiError::port_unsupported("qa config", "无配置文件"))
    }
    fn save(&mut self, _text: &str) -> Result<(), UiError> {
        Ok(())
    }
}

struct QaSystem;
impl SystemTheme for QaSystem {
    fn is_dark(&mut self) -> Option<bool> {
        None
    }
}

struct QaEffects;
impl WindowEffects for QaEffects {
    fn apply(&mut self, _window: NativeWindow, _dark: bool) {}
}

struct QaRecovery;
impl RecoveryStore for QaRecovery {
    fn load(&mut self) -> Result<Vec<u8>, UiError> {
        Err(UiError::port_unsupported("qa recovery", "空槽"))
    }
    fn save(&mut self, _data: &[u8]) -> Result<(), UiError> {
        Ok(())
    }
    fn clear(&mut self) -> Result<(), UiError> {
        Ok(())
    }
}

struct QaSession;
impl SessionStore for QaSession {
    fn load(&mut self) -> Result<String, UiError> {
        Err(UiError::port_unsupported("qa session", "空"))
    }
    fn save(&mut self, _text: &str) -> Result<(), UiError> {
        Ok(())
    }
}

struct QaSnapshots;
impl SnapshotStore for QaSnapshots {
    fn save_snapshot(
        &mut self,
        _doc_key: u64,
        _snapshot_text: &str,
    ) -> Result<SnapshotMeta, UiError> {
        Err(UiError::port_unsupported("qa snapshots", "只读"))
    }
    fn list_snapshots(&mut self, _doc_key: u64) -> Result<Vec<SnapshotMeta>, UiError> {
        Ok(Vec::new())
    }
    fn read_snapshot(&mut self, _doc_key: u64, _ts_ms: u64) -> Result<String, UiError> {
        Err(UiError::port_unsupported("qa snapshots", "只读"))
    }
    fn delete_snapshot(&mut self, _doc_key: u64, _ts_ms: u64) -> Result<(), UiError> {
        Ok(())
    }
    fn clear_snapshots(&mut self, _doc_key: u64) -> Result<usize, UiError> {
        Ok(0)
    }
    fn prune(&mut self, _doc_key: u64, _keep_newest: usize) -> Result<usize, UiError> {
        Ok(0)
    }
    fn migrate_key(&mut self, _from: u64, _to: u64) -> Result<usize, UiError> {
        Ok(0)
    }
}

fn qa_ports(callouts: &veil_core::CalloutRegistry) -> Ports {
    Ports {
        clipboard: Box::new(QaClipboard),
        store: Box::new(QaStore),
        clock: Box::new(QaClock),
        math: Box::new(QaMath),
        mermaid: Box::new(QaMermaid),
        images: Box::new(QaImages),
        assets: Box::new(QaAssets),
        exporter: Box::new(QaExporter),
        dialogs: Box::new(QaDialogs),
        watcher: Box::new(QaWatcher),
        theme_env: ThemeEnv {
            config: Box::new(QaConfig),
            system: Box::new(QaSystem),
            effects: Box::new(QaEffects),
            callouts: callouts.clone(),
        },
        persist_env: crate::app::PersistEnv {
            recovery: Box::new(QaRecovery),
            session: Box::new(QaSession),
            snapshot: Box::new(QaSnapshots),
        },
        print: Box::new(NoPrint),
        url_opener: Box::new(QaUrl),
        ime_anchor: Box::new(crate::app::NoopImeAnchor),
    }
}
