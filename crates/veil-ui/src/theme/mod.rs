//! 主题与配置（切片 17）：调色板、极简 TOML 子集解析、配置路径，以及平台接缝 trait。
//!
//! 零 GUI 依赖：解析/序列化/路径推导/主题判定全部为纯函数，headless 可测。
//! 平台能力（注册表系统外观、DWM 深色标题栏/Mica、配置落盘）以 trait 声明，由产品层注入。

//!
//! 配置格式（极简，共 17 个顶层键）：
//! ```toml
//! mode = "system"        # system | light | dark
//! ui_language = "auto"   # auto | zh-CN | en-US（重启生效）
//! export_margin_mm = 20  # PDF 页边距（毫米）
//! export_page_numbers = true
//! export_toc = true
//! doc_font_family = "system"  # system | sans | serif | mono
//! doc_font_size = 16     # 正文基准字号（物理像素），夹取 10..=32
//! doc_line_height = 26   # 正文基准行高（物理像素），夹取 字号..=字号×3
//! allow_remote_images = false  # 默认阻止普通远程图片；true = 用户显式允许
//! tab_width = 4          # 制表符宽度（2 或 4），默认 4
//! # 图片缓存字节上限固化为常量 DEFAULT_IMAGE_CACHE_LIMIT_MB（200 MiB），不再可配置
//! # 以下四项仅在窗口几何已知时成组写入（旧配置不含这些键）
//! window_width = 1200    # 逻辑宽，480..=8192
//! window_height = 800    # 逻辑高，360..=8192
//! window_x = 100         # 物理坐标
//! window_y = 100
//! ```
//! 历史格式的 `[theme]` 段标题行仍被接受但直接跳过，便于旧配置无损升级。

mod callouts;
mod config;
mod detect;
mod parse;
// 语义 token 层（视觉 wave 1）：内部模块，暂不进 `veil-ui` 公共面（ADR-009 收窄面）。
// 消费方是本 crate 的测试与后续批次的绘制/导出接线，故豁免「未使用」告警。
#[allow(dead_code)]
mod semantic;
mod tokens;

pub use config::{
    config_path, data_dir, Config, ConfigStore, DocFontFamily, DocMargin, ThemeMode, UiLanguage,
    WindowGeom, EXPORT_MARGIN_MM_MAX, EXPORT_MARGIN_MM_MIN,
};
// 路径推导纯函数形态的消费方主要是测试（取证隔离），非测试构建下豁免重导出告警。
pub(crate) use config::{
    clamp_doc_margin_px, DEFAULT_IMAGE_CACHE_LIMIT_MB, DOC_FONT_FACE_MAX_LEN, DOC_MARGIN_PX_MAX,
    DOC_MARGIN_PX_MIN,
};
#[allow(unused_imports)]
pub use config::{config_path_of, config_path_with, data_dir_of, data_dir_with};
pub use detect::{NativeWindow, SystemTheme, ThemeEnv, WindowEffects};
// `parse_config` / `ConfigParse` / `SurfaceLevel` 的消费方主要在测试与后续批次，
// 非测试构建下经本模块重导出时按 `unused_imports` 豁免。
#[allow(unused_imports)]
pub use parse::{decode_config, parse_config, ui_language_from_config_bytes, ConfigParse};
#[allow(unused_imports)]
pub use tokens::{ExportStyle, SurfaceLevel, SyntaxColors, Theme};
// 语义 token 层（视觉 wave 1）：四入口 + 角色映射。消费方目前在测试与后续批次，
// 非测试构建下按 `unused_imports` 豁免，避免「已定义未接线」被当成死代码。
#[allow(unused_imports)]
pub use semantic::{BorderRole, Semantic, SurfaceRole, TextRole, ThemeFlavor};

pub(crate) use crate::tokens::surface;
pub(crate) use callouts::CalloutPalette;

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::error::UiError;

    /// 无配置文件（load 恒 Err、save 静默成功）。
    pub struct NoConfig;
    impl ConfigStore for NoConfig {
        fn load(&mut self) -> Result<String, UiError> {
            Err(UiError::stub("测试无配置文件"))
        }
        fn save(&mut self, _text: &str) -> Result<(), UiError> {
            Ok(())
        }
    }

    /// 固定系统外观（None = 读取不可用）。
    pub struct FixedSystem(pub Option<bool>);
    impl SystemTheme for FixedSystem {
        fn is_dark(&mut self) -> Option<bool> {
            self.0
        }
    }

    pub struct NoEffects;
    impl WindowEffects for NoEffects {
        fn apply(&mut self, _window: NativeWindow, _dark: bool) {}
    }

    /// 既有测试的默认主题环境：无配置、系统外观不可读、无窗口效果。
    pub fn env() -> ThemeEnv {
        ThemeEnv {
            config: Box::new(NoConfig),
            system: Box::new(FixedSystem(None)),
            effects: Box::new(NoEffects),
            callouts: veil_core::CalloutRegistry::default(),
        }
    }
}
