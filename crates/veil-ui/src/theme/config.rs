//! 配置值与配置文件读写：主题/语言/排版取值、默认值、路径推导与保留式写盘。

use std::ffi::OsString;
use std::path::PathBuf;

use crate::error::UiError;
use crate::i18n::{t, Key};

/// 主题模式：跟随系统 / 强制浅色 / 强制深色。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum ThemeMode {
    #[default]
    System,
    Light,
    Dark,
}

impl ThemeMode {
    /// 配置值解析（严格小写，与 `as_str` 严格互逆）。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(ThemeMode::System),
            "light" => Some(ThemeMode::Light),
            "dark" => Some(ThemeMode::Dark),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::System => "system",
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
        }
    }

    /// 状态栏提示用中文标签。
    pub fn label(self) -> &'static str {
        crate::i18n::t(match self {
            ThemeMode::System => crate::i18n::Key::MenuViewThemeSystem,
            ThemeMode::Light => crate::i18n::Key::MenuViewThemeLight,
            ThemeMode::Dark => crate::i18n::Key::MenuViewThemeDark,
        })
    }
}

/// 界面语言选择：自动（跟随系统）/ 中文 / English。
///
/// 只在启动时决定 `i18n::init_locale`，会话内不热切换；改动写盘后重启生效。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum UiLanguage {
    #[default]
    Auto,
    ZhCn,
    EnUs,
}

impl UiLanguage {
    /// 配置值解析（严格大小写，与 `as_str` 严格互逆）。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "auto" => Some(UiLanguage::Auto),
            "zh-CN" => Some(UiLanguage::ZhCn),
            "en-US" => Some(UiLanguage::EnUs),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            UiLanguage::Auto => "auto",
            UiLanguage::ZhCn => "zh-CN",
            UiLanguage::EnUs => "en-US",
        }
    }

    /// 手动选择时的启动语言码；`Auto` 返回 None（交给环境变量/系统语言决定）。
    pub fn code(self) -> Option<&'static str> {
        match self {
            UiLanguage::Auto => None,
            UiLanguage::ZhCn => Some("zh-CN"),
            UiLanguage::EnUs => Some("en-US"),
        }
    }
}

/// 正文字体族预置（保持 `Copy`：只存枚举，排版时映射到 `&'static str` / 通用族）。
///
/// `System` 不显式设置 family，沿用既有字体回退链（视觉不变）。
/// 具体已安装字族由 [`Config::doc_font_face`] 单独承载（`None` = 沿用这里四档）。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DocFontFamily {
    #[default]
    System,
    Sans,
    Serif,
    Mono,
}

impl DocFontFamily {
    /// 配置值解析（严格小写，与 `as_str` 严格互逆）。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "system" => Some(DocFontFamily::System),
            "sans" => Some(DocFontFamily::Sans),
            "serif" => Some(DocFontFamily::Serif),
            "mono" => Some(DocFontFamily::Mono),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DocFontFamily::System => "system",
            DocFontFamily::Sans => "sans",
            DocFontFamily::Serif => "serif",
            DocFontFamily::Mono => "mono",
        }
    }

    /// 缓存键用的稳定判别值（与 `as_str` 同序，仅需进程内稳定）。
    pub(crate) fn key(self) -> u8 {
        match self {
            DocFontFamily::System => 0,
            DocFontFamily::Sans => 1,
            DocFontFamily::Serif => 2,
            DocFontFamily::Mono => 3,
        }
    }
}

/// 屏幕版心边距档位（与 PDF 导出边距 `export_margin_mm` 完全无关）。
///
/// 只描述「屏幕阅读时的左右留白」；可用宽度超过可读列宽上限时，
/// 除 `Full` 外仍受上限约束并居中。
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DocMargin {
    /// 紧凑：8 逻辑像素。
    Compact,
    /// 标准（默认）：16 逻辑像素，与改造前 `tokens::doc::MARGIN` 一致。
    #[default]
    Standard,
    /// 宽松：32 逻辑像素。
    Relaxed,
    /// 全宽：16 逻辑像素，且不启用可读列宽上限（按窗口铺满）。
    Full,
    /// 自定义：取 `Config::doc_margin_px`（夹取 4..=200 逻辑像素）。
    Custom,
}

impl DocMargin {
    /// 配置值解析（严格小写，与 `as_str` 严格互逆）。
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "compact" => Some(DocMargin::Compact),
            "standard" => Some(DocMargin::Standard),
            "relaxed" => Some(DocMargin::Relaxed),
            "full" => Some(DocMargin::Full),
            "custom" => Some(DocMargin::Custom),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            DocMargin::Compact => "compact",
            DocMargin::Standard => "standard",
            DocMargin::Relaxed => "relaxed",
            DocMargin::Full => "full",
            DocMargin::Custom => "custom",
        }
    }

    /// 屏幕版心边距（逻辑像素，未乘 scale）；`Custom` 用用户值并夹取。
    pub fn margin_px(self, custom_px: f32) -> f32 {
        match self {
            DocMargin::Compact => 8.0,
            DocMargin::Standard | DocMargin::Full => DEFAULT_DOC_MARGIN_PX,
            DocMargin::Relaxed => 32.0,
            DocMargin::Custom => clamp_doc_margin_px(custom_px),
        }
    }

    /// 是否启用可读列宽上限（只有 `Full` 关闭）。
    pub(crate) fn readable_cap(self) -> bool {
        !matches!(self, DocMargin::Full)
    }
}

/// 窗口几何（逻辑宽高 + 物理坐标），由 UI 层在启动/退出时读写。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WindowGeom {
    pub width: u32,
    pub height: u32,
    pub x: i32,
    pub y: i32,
}

/// 正文字号默认值（物理像素基准）：单一来源 `tokens::typography::BODY_SIZE`。
pub(super) const DEFAULT_DOC_FONT_SIZE: f32 = crate::tokens::typography::BODY_SIZE;
/// 正文行高默认值（物理像素基准）：单一来源 `tokens::typography::BODY_LINE_HEIGHT`。
pub(super) const DEFAULT_DOC_LINE_HEIGHT: f32 = crate::tokens::typography::BODY_LINE_HEIGHT;
/// 屏幕版心边距默认值（逻辑像素）：单一来源 `tokens::doc::MARGIN`（Standard 档）。
const DEFAULT_DOC_MARGIN_PX: f32 = crate::tokens::doc::MARGIN;
/// 自定义版心边距允许范围（逻辑像素）。
pub(crate) const DOC_MARGIN_PX_MIN: f32 = 4.0;
pub(crate) const DOC_MARGIN_PX_MAX: f32 = 200.0;

/// 自定义版心边距夹取：4..=200 逻辑像素。
pub(crate) fn clamp_doc_margin_px(v: f32) -> f32 {
    v.clamp(DOC_MARGIN_PX_MIN, DOC_MARGIN_PX_MAX)
}
/// 正文字号允许范围（物理像素基准）。
const DOC_FONT_SIZE_MIN: f32 = 10.0;
const DOC_FONT_SIZE_MAX: f32 = 32.0;
/// 字体族值最大长度：超长视为无法识别（防止恶意/损坏配置）。
pub(super) const DOC_FONT_FAMILY_MAX_LEN: usize = 64;
/// 显式字族名最大长度（字节）：超长/空串视为无法识别。
pub(crate) const DOC_FONT_FACE_MAX_LEN: usize = 64;
/// 制表符宽度默认值（兼容 2 与 4，Task D 新增）。
const DEFAULT_TAB_WIDTH: u8 = 4;
/// 图片缓存字节上限默认值（MiB）：容纳一屏图文混排的若干张大图，超出后按 LRU 逐出。
/// 已从 Config 固化为常量：UI 不再暴露、config.toml 不再读取/写出（旧键静默忽略）。
pub(crate) const DEFAULT_IMAGE_CACHE_LIMIT_MB: u32 = 200;

/// 正文字号夹取：10..=32。
pub(super) fn clamp_font_size(v: f32) -> f32 {
    v.clamp(DOC_FONT_SIZE_MIN, DOC_FONT_SIZE_MAX)
}

/// 字符串 → TOML 基本字符串字面量（全量转义，保证与 `toml_edit` 解析严格互逆）。
fn toml_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04X}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 正文行高夹取：字号..=字号×3（保证行高不小于字号、又不至于过分稀疏）。
pub(super) fn clamp_line_height(v: f32, size: f32) -> f32 {
    v.clamp(size, size * 3.0)
}

/// PDF 页边距的合法区间（毫米）：配置解析、设置 UI 与 PDF 排版共用，
/// 避免 UI 提供会被排版层静默修正的值。
pub const EXPORT_MARGIN_MM_MIN: f32 = 5.0;
pub const EXPORT_MARGIN_MM_MAX: f32 = 50.0;

/// 配置内容：主题模式 + PDF 导出设置 + 正文排版 + 窗口几何。
///
/// 因 `doc_font_face` 承载任意字族名，本结构不再 `Copy`（改为 `Clone`）。
#[derive(Clone, PartialEq, Debug)]
pub struct Config {
    pub mode: ThemeMode,
    /// 界面语言（默认自动跟随系统）；仅启动时生效，改动需重启。
    pub ui_language: UiLanguage,
    /// PDF 页边距（毫米）。
    pub export_margin_mm: f32,
    /// PDF 页脚页码 `n / total`。
    pub export_page_numbers: bool,
    /// PDF 目录页。
    pub export_toc: bool,
    /// 正文字体族（仅作用于正文/表格文本，UI chrome 不变）。
    pub doc_font_family: DocFontFamily,
    /// 显式字族名（已安装系统字体）；`None` = 沿用 `doc_font_family` 四档预置，
    /// `Some(name)` = 正文优先使用该族（缺字仍走既有 CJK 回退链）。
    pub doc_font_face: Option<String>,
    /// 正文字号（物理像素基准，夹取 10..=32）。
    pub doc_font_size: f32,
    /// 正文行高（物理像素基准，夹取 字号..=字号×3）。
    pub doc_line_height: f32,
    /// 屏幕版心/页边距档位（与 PDF 页边距 `export_margin_mm` 无关）。
    pub doc_margin: DocMargin,
    /// 自定义版心边距（逻辑像素，仅 `doc_margin = custom` 生效，夹取 4..=200）。
    pub doc_margin_px: f32,
    /// 普通远程图片自动加载（默认关）；true = 用户显式允许，false = 全局阻止，只显示 alt 文本。
    pub allow_remote_images: bool,
    /// 源码模式「纯文本行视图」（默认开）：开启后空行成为可寻址行。
    /// 仅影响源码模式的排版/光标几何，不改变保存字节。
    pub source_plain_lines: bool,
    /// 制表符宽度（2 或 4，默认 4）；其它值夹到 4。
    pub tab_width: u8,
    /// 焦点模式压暗档位（百分比，闭集 28/40/48，默认 40）。
    /// 只影响非当前块的遮罩 alpha（契约 §十二），不随主题/DPI 改变。
    pub focus_dim_percent: u8,
    /// 上次退出时的窗口几何；首次运行或配置缺失时为 `None`。
    pub window: Option<WindowGeom>,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            mode: ThemeMode::System,
            ui_language: UiLanguage::Auto,
            export_margin_mm: 20.0,
            export_page_numbers: true,
            export_toc: true,
            doc_font_family: DocFontFamily::System,
            doc_font_face: None,
            doc_font_size: DEFAULT_DOC_FONT_SIZE,
            doc_line_height: DEFAULT_DOC_LINE_HEIGHT,
            doc_margin: DocMargin::Standard,
            doc_margin_px: DEFAULT_DOC_MARGIN_PX,
            allow_remote_images: false,
            source_plain_lines: true,
            tab_width: DEFAULT_TAB_WIDTH,
            focus_dim_percent: crate::tokens::alpha::FOCUS_DIM_DEFAULT_PERCENT,
            window: None,
        }
    }
}

impl Config {
    /// 生成配置文件文本（写入即此格式；`parse_config(to_toml())` 恒等往返）。
    pub fn to_toml(&self) -> String {
        let mut text = format!(
            "{}\nmode = \"{}\"\nui_language = \"{}\"\n\
             export_margin_mm = {}\nexport_page_numbers = {}\nexport_toc = {}\n\
             doc_font_family = \"{}\"\ndoc_font_size = {}\ndoc_line_height = {}\n\
             doc_margin = \"{}\"\ndoc_margin_px = {}\n\
             allow_remote_images = {}\nsource_plain_lines = {}\ntab_width = {}\n\
             focus_dim_percent = {}\n",
            t(Key::ConfigHeader),
            self.mode.as_str(),
            self.ui_language.as_str(),
            self.export_margin_mm,
            self.export_page_numbers,
            self.export_toc,
            self.doc_font_family.as_str(),
            self.doc_font_size,
            self.doc_line_height,
            self.doc_margin.as_str(),
            self.doc_margin_px,
            self.allow_remote_images,
            self.source_plain_lines,
            self.tab_width,
            self.focus_dim_percent,
        );
        if let Some(face) = &self.doc_font_face {
            text.push_str(&format!("doc_font_face = {}\n", toml_string(face)));
        }
        if let Some(w) = self.window {
            text.push_str(&format!(
                "window_width = {}\nwindow_height = {}\nwindow_x = {}\nwindow_y = {}\n",
                w.width, w.height, w.x, w.y
            ));
        }
        text
    }

    /// 保存配置文本：原文是严格 TOML 且不含表段时原地编辑（保留注释、未知键与键顺序），
    /// 否则回退整文件重生成（与替换前行为一致）。
    ///
    /// 「表段」一律回退：历史 `[theme]` 段的键在旧行解析里按顶层生效，保留嵌套表会改变
    /// 下次加载的语义（ADR-012 / S2）。
    pub fn to_toml_preserving(&self, original: Option<&str>) -> String {
        original
            .and_then(|text| edit_existing_toml(text, self))
            .unwrap_or_else(|| self.to_toml())
    }

    /// 源码模式纯文本行视图是否启用：环境变量 `VEIL_SOURCE_PLAIN=1` 仅用于灰度，
    /// 值为 `1` 时强制开启；其他值（含 `0`/空串/未设置）不覆盖配置。
    pub fn source_plain_lines_enabled(&self) -> bool {
        env_force_source_plain(std::env::var("VEIL_SOURCE_PLAIN").ok().as_deref())
            || self.source_plain_lines
    }
}

/// 环境变量灰度开关的纯函数形态（便于单测，不触碰进程环境）。
pub(super) fn env_force_source_plain(raw: Option<&str>) -> bool {
    raw == Some("1")
}

/// 原地编辑已存在的严格 TOML 配置；返回 `None` 表示必须回退整文件重生成。
///
/// 仅当整文档可被 TOML 解析且不含任何表段时启用：关键字值逐项覆盖，未知键与注释原样保留。
fn edit_existing_toml(text: &str, cfg: &Config) -> Option<String> {
    let mut doc: toml_edit::DocumentMut = text.parse().ok()?;
    if doc
        .iter()
        .any(|(_, item)| item.is_table() || item.is_array_of_tables())
    {
        return None;
    }
    set_item(&mut doc, "mode", toml_edit::value(cfg.mode.as_str()));
    set_item(
        &mut doc,
        "ui_language",
        toml_edit::value(cfg.ui_language.as_str()),
    );
    set_item(
        &mut doc,
        "export_margin_mm",
        toml_edit::value(f64::from(cfg.export_margin_mm)),
    );
    set_item(
        &mut doc,
        "export_page_numbers",
        toml_edit::value(cfg.export_page_numbers),
    );
    set_item(&mut doc, "export_toc", toml_edit::value(cfg.export_toc));
    set_item(
        &mut doc,
        "doc_font_family",
        toml_edit::value(cfg.doc_font_family.as_str()),
    );
    // 显式字族：None 时主动移除旧键，避免「改回四档预置」后重启仍读回旧字族。
    match &cfg.doc_font_face {
        Some(face) => set_item(&mut doc, "doc_font_face", toml_edit::value(face.as_str())),
        None => {
            doc.remove("doc_font_face");
        }
    }
    set_item(
        &mut doc,
        "doc_font_size",
        toml_edit::value(f64::from(cfg.doc_font_size)),
    );
    set_item(
        &mut doc,
        "doc_line_height",
        toml_edit::value(f64::from(cfg.doc_line_height)),
    );
    set_item(
        &mut doc,
        "doc_margin",
        toml_edit::value(cfg.doc_margin.as_str()),
    );
    set_item(
        &mut doc,
        "doc_margin_px",
        toml_edit::value(f64::from(cfg.doc_margin_px)),
    );
    set_item(
        &mut doc,
        "allow_remote_images",
        toml_edit::value(cfg.allow_remote_images),
    );
    set_item(
        &mut doc,
        "source_plain_lines",
        toml_edit::value(cfg.source_plain_lines),
    );
    set_item(
        &mut doc,
        "tab_width",
        toml_edit::value(i64::from(cfg.tab_width)),
    );
    set_item(
        &mut doc,
        "focus_dim_percent",
        toml_edit::value(i64::from(cfg.focus_dim_percent)),
    );
    // 已固化的旧键：保存时主动剥离，旧配置在下次保存后自动清理。
    doc.remove("image_cache_limit_mb");
    const WINDOW_KEYS: [&str; 4] = ["window_width", "window_height", "window_x", "window_y"];
    if let Some(w) = cfg.window {
        set_item(
            &mut doc,
            WINDOW_KEYS[0],
            toml_edit::value(i64::from(w.width)),
        );
        set_item(
            &mut doc,
            WINDOW_KEYS[1],
            toml_edit::value(i64::from(w.height)),
        );
        set_item(&mut doc, WINDOW_KEYS[2], toml_edit::value(i64::from(w.x)));
        set_item(&mut doc, WINDOW_KEYS[3], toml_edit::value(i64::from(w.y)));
    } else {
        for key in WINDOW_KEYS {
            doc.remove(key);
        }
    }
    Some(doc.to_string())
}

/// 覆盖一个键的值，同时保留原有的值前后装饰（行尾注释、空格）。
fn set_item(doc: &mut toml_edit::DocumentMut, key: &str, mut item: toml_edit::Item) {
    match doc.get_mut(key) {
        Some(existing) => {
            let decor = existing.as_value().map(|v| v.decor().clone());
            if let (Some(decor), Some(value)) = (decor, item.as_value_mut()) {
                *value.decor_mut() = decor;
            }
            *existing = item;
        }
        None => {
            doc.insert(key, item);
        }
    }
}

/// 配置文件路径：Windows `%APPDATA%\Veil\config.toml`；其余平台
/// `$XDG_CONFIG_HOME/veil/config.toml` 或 `$HOME/.config/veil/config.toml`。
/// 内部环境变量 `VEIL_HOME` 非空时优先：配置改到 `<VEIL_HOME>/config.toml`
/// （仅供测试/自动化取证隔离，不进入设置界面与用户文档）。
pub fn config_path() -> Option<PathBuf> {
    config_path_with(
        std::env::var_os("VEIL_HOME").filter(|s| !s.is_empty()),
        std::env::var_os("APPDATA").filter(|s| !s.is_empty()),
        std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()),
        std::env::var_os("HOME").filter(|s| !s.is_empty()),
    )
}

/// 应用数据目录（0b 恢复/会话文件的公共父目录）：与配置同根。
/// Windows `%APPDATA%\Veil`；其余 `$XDG_CONFIG_HOME/veil` 或 `$HOME/.config/veil`。
/// `VEIL_HOME` 非空时即为该目录本身（同 `config_path` 的隔离用途）。
pub fn data_dir() -> Option<PathBuf> {
    data_dir_with(
        std::env::var_os("VEIL_HOME").filter(|s| !s.is_empty()),
        std::env::var_os("APPDATA").filter(|s| !s.is_empty()),
        std::env::var_os("XDG_CONFIG_HOME").filter(|s| !s.is_empty()),
        std::env::var_os("HOME").filter(|s| !s.is_empty()),
    )
}

/// 配置路径推导（含 `VEIL_HOME` 覆盖）的纯函数形态：空串视为未设置，回落旧行为。
pub fn config_path_with(
    veil_home: Option<OsString>,
    appdata: Option<OsString>,
    xdg: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = veil_home.filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(dir).join("config.toml"));
    }
    config_path_of(appdata, xdg, home)
}

/// 数据目录推导（含 `VEIL_HOME` 覆盖）的纯函数形态：空串视为未设置，回落旧行为。
pub fn data_dir_with(
    veil_home: Option<OsString>,
    appdata: Option<OsString>,
    xdg: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = veil_home.filter(|s| !s.is_empty()) {
        return Some(PathBuf::from(dir));
    }
    data_dir_of(appdata, xdg, home)
}

/// 数据目录推导的纯函数形态（测试注入环境变量，不触碰真实用户目录）。
pub fn data_dir_of(
    appdata: Option<OsString>,
    xdg: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = appdata {
        return Some(PathBuf::from(dir).join("Veil"));
    }
    if let Some(dir) = xdg {
        return Some(PathBuf::from(dir).join("veil"));
    }
    home.map(|dir| PathBuf::from(dir).join(".config").join("veil"))
}

/// 路径推导的纯函数形态（测试注入环境变量，不触碰真实用户目录）。
pub fn config_path_of(
    appdata: Option<OsString>,
    xdg: Option<OsString>,
    home: Option<OsString>,
) -> Option<PathBuf> {
    if let Some(dir) = appdata {
        return Some(PathBuf::from(dir).join("Veil").join("config.toml"));
    }
    if let Some(dir) = xdg {
        return Some(PathBuf::from(dir).join("veil").join("config.toml"));
    }
    home.map(|dir| {
        PathBuf::from(dir)
            .join(".config")
            .join("veil")
            .join("config.toml")
    })
}

/// 配置读写抽象（切片 17）：实现由产品层注入，`save` 须原子写并按需创建父目录。
/// `load` 在文件不存在时返回 Err（正常状态：调用方静默使用默认配置）。
pub trait ConfigStore {
    fn load(&mut self) -> Result<String, UiError>;
    fn save(&mut self, text: &str) -> Result<(), UiError>;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{decode_config, parse_config, ConfigParse};

    #[test]
    fn config_path_prefers_appdata_then_xdg_then_home() {
        let appdata = OsString::from(r"C:\Users\u\AppData\Roaming");
        let xdg = OsString::from("/home/u/.config");
        let home = OsString::from("/home/u");
        assert_eq!(
            config_path_of(Some(appdata.clone()), Some(xdg.clone()), Some(home.clone())),
            Some(PathBuf::from(&appdata).join("Veil").join("config.toml"))
        );
        assert_eq!(
            config_path_of(None, Some(xdg.clone()), Some(home.clone())),
            Some(PathBuf::from(&xdg).join("veil").join("config.toml"))
        );
        assert_eq!(
            config_path_of(None, None, Some(home.clone())),
            Some(
                PathBuf::from(&home)
                    .join(".config")
                    .join("veil")
                    .join("config.toml")
            )
        );
        assert_eq!(config_path_of(None, None, None), None);
    }

    /// 取证隔离：`VEIL_HOME` 非空时配置与数据目录都落到该根下，压过 APPDATA/XDG/HOME。
    #[test]
    fn veil_home_overrides_config_and_data_paths() {
        let veil_home = OsString::from(r"D:\tmp\veil-home");
        let appdata = OsString::from(r"C:\Users\u\AppData\Roaming");
        let xdg = OsString::from("/home/u/.config");
        let home = OsString::from("/home/u");
        assert_eq!(
            config_path_with(
                Some(veil_home.clone()),
                Some(appdata.clone()),
                Some(xdg.clone()),
                Some(home.clone())
            ),
            Some(PathBuf::from(&veil_home).join("config.toml"))
        );
        assert_eq!(
            data_dir_with(
                Some(veil_home.clone()),
                Some(appdata.clone()),
                Some(xdg.clone()),
                Some(home.clone())
            ),
            Some(PathBuf::from(&veil_home))
        );
    }

    /// 空字符串等同未设置：不得生成相对路径，必须回落到旧行为。
    #[test]
    fn empty_veil_home_falls_back_to_legacy_paths() {
        let empty = OsString::from("");
        let appdata = OsString::from(r"C:\Users\u\AppData\Roaming");
        let xdg = OsString::from("/home/u/.config");
        let home = OsString::from("/home/u");
        assert_eq!(
            config_path_with(
                Some(empty.clone()),
                Some(appdata.clone()),
                Some(xdg.clone()),
                Some(home.clone())
            ),
            config_path_of(Some(appdata.clone()), Some(xdg.clone()), Some(home.clone()))
        );
        assert_eq!(
            data_dir_with(
                Some(empty.clone()),
                Some(appdata.clone()),
                Some(xdg.clone()),
                Some(home.clone())
            ),
            data_dir_of(Some(appdata.clone()), Some(xdg.clone()), Some(home.clone()))
        );
    }

    // ------------------------------------------------------------------
    // 配置读写 round-trip（文件级）：写 config.toml → 重新读取 → 语义比较。
    // 用真实落盘字节而非内存字符串，锁住 UTF-8/BOM/换行与 toml_edit 输出格式。
    // ------------------------------------------------------------------

    /// 唯一临时配置文件：`std::env::temp_dir()` + 进程 id/时间戳/自增序号。
    /// Drop 时删除，断言失败展开也会清理。
    struct TempConfig(std::path::PathBuf);

    impl TempConfig {
        fn new(tag: &str) -> Self {
            use std::sync::atomic::{AtomicU64, Ordering};
            static SEQ: AtomicU64 = AtomicU64::new(0);
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            let mut path = std::env::temp_dir();
            path.push(format!(
                "veil-config-roundtrip-{}-{nanos}-{}-{tag}.toml",
                std::process::id(),
                SEQ.fetch_add(1, Ordering::Relaxed)
            ));
            TempConfig(path)
        }

        fn write(&self, text: &str) {
            std::fs::write(&self.0, text.as_bytes()).expect("写临时配置");
        }

        /// 产品读取路径等价物：文件字节 → `decode_config`（剥 BOM、要求合法 UTF-8）。
        fn reload(&self) -> ConfigParse {
            let bytes = std::fs::read(&self.0).expect("读临时配置");
            decode_config(&bytes).expect("自产/临时配置必须是合法 UTF-8")
        }

        fn text(&self) -> String {
            std::fs::read_to_string(&self.0).expect("读临时配置文本")
        }
    }

    impl Drop for TempConfig {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }

    /// 全字段（16 个配置字段 + 4 个窗口键）写盘再读回必须恒等。
    /// 这里刻意逐个列出字段而非 `..Default::default()`：新增字段时本测试编译失败，
    /// 强制把新字段纳入 round-trip 门禁。
    #[test]
    fn config_roundtrip_all_fields_through_file() {
        let cfg = Config {
            mode: ThemeMode::Dark,
            ui_language: UiLanguage::ZhCn,
            export_margin_mm: 12.5,
            export_page_numbers: false,
            export_toc: false,
            doc_font_family: DocFontFamily::Serif,
            doc_font_face: Some("Noto Serif CJK SC".to_string()),
            doc_font_size: 18.0,
            doc_line_height: 27.0,
            doc_margin: DocMargin::Custom,
            doc_margin_px: 28.5,
            allow_remote_images: true,
            source_plain_lines: true,
            tab_width: 2,
            focus_dim_percent: 48,
            window: Some(WindowGeom {
                width: 1280,
                height: 800,
                x: -40,
                y: 60,
            }),
        };
        let file = TempConfig::new("all-fields");
        file.write(&cfg.to_toml());

        let p = file.reload();
        assert_eq!(p.config, cfg, "全字段写盘再读回必须恒等");
        assert_eq!(p.ignored, 0, "自产配置不得含无法识别条目");
        // 新版格式：不写历史段标题，窗口几何成组出现。
        let text = file.text();
        assert!(!text.contains("[theme]"), "{text}");
        for key in ["window_width", "window_height", "window_x", "window_y"] {
            assert!(text.contains(key), "有几何时必须写 {key}: {text}");
        }
    }

    /// 手写配置（注释 + 未知键）→ 修改 → 保留式写回 → 再读取：
    /// 已知字段按修改生效，未知键/注释保留，语义不漂移；再次保存字节稳定。
    #[test]
    fn config_roundtrip_edit_then_reload_preserves_semantics() {
        let original = "# 手写注释\nmode = \"light\" # 行尾注释\n\
                        future_flag = true\nfuture_table = { a = 1 }\n\
                        image_cache_limit_mb = 512\nsmooth_scroll = false\n";
        let file = TempConfig::new("hand-written");
        file.write(original);

        let first = file.reload();
        assert_eq!(first.config.mode, ThemeMode::Light);
        assert_eq!(first.ignored, 2, "只有两个未知键计数；已移除旧键静默忽略");

        // 用户在设置里改动若干字段。
        let updated = Config {
            mode: ThemeMode::Dark,
            export_toc: false,
            doc_font_face: Some("SimSun".to_string()),
            tab_width: 2,
            allow_remote_images: true,
            window: Some(WindowGeom {
                width: 1024,
                height: 720,
                x: 10,
                y: -20,
            }),
            ..first.config.clone()
        };
        let saved = updated.to_toml_preserving(Some(original));
        file.write(&saved);

        let reloaded = file.reload();
        assert_eq!(reloaded.config, updated, "保存后重新加载必须等价");
        assert_eq!(reloaded.ignored, 2, "未知键仍按既有口径计数");
        let text = file.text();
        for keep in [
            "# 手写注释",
            "# 行尾注释",
            "future_flag = true",
            "future_table = { a = 1 }",
            "mode = \"dark\"",
            "doc_font_face = \"SimSun\"",
        ] {
            assert!(text.contains(keep), "写回不得丢 {keep}: {text}");
        }
        assert!(
            !text.contains("image_cache_limit_mb"),
            "已固化旧键应在保存时剥离: {text}"
        );
        // 既有容错语义（记录而非修正）：`smooth_scroll` 等已移除旧键会留在文件里，
        // 读取端静默忽略、不计数、不改变行为；保存端只有 `image_cache_limit_mb` 被剥离。
        assert!(
            text.contains("smooth_scroll = false"),
            "已移除旧键按既有语义原样保留: {text}"
        );
        assert_eq!(
            parse_config(&text).config,
            updated,
            "保留的旧键不得回流为行为"
        );
        assert_eq!(parse_config(&text).ignored, 2, "保留的旧键不得计入无法识别");

        // 幂等：对已保存文件再存一次，字节不变（避免每次保存产生 diff）。
        let saved_again = reloaded.config.to_toml_preserving(Some(&text));
        assert_eq!(saved_again, text, "重复保存必须字节稳定");
    }

    /// 数值边界（含非二进制精确小数）经写盘/读回后必须逐位相等；
    /// 锁定 `to_toml` 的 f32 文本格式与 `parse_config` 的 f64→f32 读取不产生漂移。
    #[test]
    fn config_roundtrip_numeric_edges_through_file() {
        let file = TempConfig::new("numeric-edges");
        for margin_mm in [5.0_f32, 12.5, 13.7, 20.0, 50.0] {
            for margin_px in [4.0_f32, 28.5, 200.0] {
                for (font_size, line_height) in [
                    (10.0_f32, 10.0_f32),
                    (16.0, 22.0),
                    (18.0, 27.0),
                    (32.0, 96.0),
                ] {
                    let cfg = Config {
                        export_margin_mm: margin_mm,
                        doc_margin: DocMargin::Custom,
                        doc_margin_px: margin_px,
                        doc_font_size: font_size,
                        doc_line_height: line_height,
                        ..Config::default()
                    };
                    file.write(&cfg.to_toml());
                    let p = file.reload();
                    assert_eq!(
                        p.config, cfg,
                        "数值往返漂移: margin_mm={margin_mm} margin_px={margin_px} \
                         size={font_size} line_height={line_height}"
                    );
                    assert_eq!(p.ignored, 0);
                }
            }
        }
    }

    /// 真实世界容错：BOM + CRLF + 历史 `[theme]` 段。读取语义正确；
    /// 保存走整文件重生成（有意为之），重新加载语义仍等价。
    #[test]
    fn config_roundtrip_legacy_section_bom_crlf_keeps_semantics() {
        let original = "\u{feff}[theme]\r\nmode = \"dark\"\r\n# 旧注释\r\n";
        let file = TempConfig::new("legacy-bom");
        file.write(original);

        let p = file.reload();
        assert_eq!(p.config.mode, ThemeMode::Dark);
        assert_eq!(p.ignored, 0, "段标题行不承载配置项，不计数");

        let cfg = Config {
            mode: ThemeMode::Dark,
            ..Config::default()
        };
        // 含表段 → 回退整文件重生成（历史注释被丢弃是既有语义，记录于证据文档）。
        let saved = cfg.to_toml_preserving(Some(original));
        assert!(
            !saved.contains("[theme]"),
            "重生成后不再保留段标题: {saved}"
        );
        file.write(&saved);
        assert_eq!(file.reload().config, cfg);
    }

    /// 未设置 `VEIL_HOME` 时与旧推导逐字节一致。
    #[test]
    fn unset_veil_home_matches_legacy_paths() {
        let appdata = OsString::from(r"C:\Users\u\AppData\Roaming");
        let xdg = OsString::from("/home/u/.config");
        let home = OsString::from("/home/u");
        for (a, x, h) in [
            (Some(appdata.clone()), Some(xdg.clone()), Some(home.clone())),
            (None, Some(xdg.clone()), Some(home.clone())),
            (None, None, Some(home.clone())),
            (None, None, None),
        ] {
            assert_eq!(
                config_path_with(None, a.clone(), x.clone(), h.clone()),
                config_path_of(a.clone(), x.clone(), h.clone())
            );
            assert_eq!(
                data_dir_with(None, a.clone(), x.clone(), h.clone()),
                data_dir_of(a.clone(), x.clone(), h.clone())
            );
        }
    }
}
