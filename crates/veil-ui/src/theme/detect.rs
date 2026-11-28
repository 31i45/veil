//! 平台接缝：系统外观、窗口效果与主题环境注入。

use super::config::ConfigStore;

/// 原生窗口句柄（v1 仅 Windows）：深色标题栏 / Mica 背景需要 HWND。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct NativeWindow {
    pub hwnd: isize,
}

/// 系统外观抽象：实现由产品层注入（Windows 读注册表 `AppsUseLightTheme`）。
/// 读取失败返回 None（按浅色处理，不影响其它功能）。
pub trait SystemTheme {
    fn is_dark(&mut self) -> Option<bool>;

    /// 系统是否启用界面动画（Windows「显示动画」设置，S6）。
    /// 默认 true：不关心此能力的实现无需改动；产品层读系统设置覆盖。
    fn animations_enabled(&mut self) -> bool {
        true
    }

    /// 系统是否启用高对比度模式（Windows 高对比度预设）。
    /// 显式用户主题选择（light/dark）不被覆盖，仅「跟随系统」时生效。
    /// 默认 false：无此能力的平台/实现无需改动。
    fn is_high_contrast(&mut self) -> bool {
        false
    }
}

/// 窗口系统外观效果：深色标题栏与 Mica 背景材质。失败静默——内容区始终绘制不透明底色，
/// 因此 Win10/无 Mica 环境下自动退化为纯色外观，无需调用方分支。
pub trait WindowEffects {
    fn apply(&mut self, window: NativeWindow, dark: bool);

    /// 把窗口类背景画刷设为指定 RGB：首帧呈现前任何未绘制区域显示主题底色，
    /// 而不是系统默认的黑色。默认空实现，平台/测试无需改动。
    fn set_background(&mut self, _window: NativeWindow, _color: [u8; 3]) {}
}

/// 主题相关平台能力集合（产品层一次性注入，避免 `run` 参数继续膨胀）。
pub struct ThemeEnv {
    pub config: Box<dyn ConfigStore>,
    pub system: Box<dyn SystemTheme>,
    pub effects: Box<dyn WindowEffects>,
    /// 自定义 Callout 表（`%APPDATA%\Veil\callouts.json`，产品层读取；空表 = 仅内置）。
    pub callouts: veil_core::CalloutRegistry,
}
