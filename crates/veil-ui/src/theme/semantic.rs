//! 语义 token 层（视觉 wave 1）：把 `Theme` 的物理色字段收拢为「角色 → 颜色」的
//! 唯一映射，供屏幕绘制与 HTML/PDF 导出共同消费。
//!
//! 三层约定：
//! 1. **入口闭集**：[`ThemeFlavor`] 只有 System / Light / Dark / HighContrast 四项，
//!    不做主题画廊、不做「浅深双绑定」（每个入口解析出唯一一套色，不叠加另一套）。
//! 2. **角色语义**：[`SurfaceRole`] / [`TextRole`] / [`BorderRole`] 是调用方唯一允许
//!    引用的名字；「表头底」「代码底」这类特化面走 [`SurfaceRole`] 的专门成员，
//!    调用方不再靠字段名猜语义。
//! 3. **不新增色值**：四入口全部落到既有 `Theme::light/dark/high_contrast/of`，
//!    高对比度仍由共享锚点按 WCAG 门禁派生，语义层只做映射与门禁。
//!
//! 本模块不含几何量：字号/行高/内边距归 `type_scale` 与 `tokens`。

use veil_core::BlockKind;

use super::callouts::CalloutPalette;
use super::config::ThemeMode;
use super::tokens::Theme;

/// 主题入口闭集（四入口）：System 跟随系统外观，其余三个是显式选择。
///
/// 为什么独立于 [`ThemeMode`]：`ThemeMode` 是持久化配置的三值枚举（system/light/dark），
/// 高对比度是渲染内部的第四个入口、不进配置面；语义层需要四个入口同时可解析，
/// 故在这里给出闭集，而不改动配置格式（不做主题画廊）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ThemeFlavor {
    /// 跟随系统明暗（由调用方传入系统外观）。
    System,
    /// 强制浅色。
    Light,
    /// 强制深色。
    Dark,
    /// 高对比度（AAA，7:1）。
    HighContrast,
}

impl ThemeFlavor {
    /// 四个入口（遍历/门禁用；顺序固定，便于测试与文档逐条对齐）。
    pub const ALL: [Self; 4] = [Self::System, Self::Light, Self::Dark, Self::HighContrast];

    /// 稳定标识（日志/取证报告用；不进配置文件）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
            Self::HighContrast => "high-contrast",
        }
    }

    /// 解析到最终调色板。`system_dark` 只在 [`ThemeFlavor::System`] 下生效。
    pub fn resolve(self, system_dark: bool) -> Theme {
        match self {
            Self::System => Theme::of(ThemeMode::System, system_dark),
            Self::Light => Theme::of(ThemeMode::Light, false),
            Self::Dark => Theme::of(ThemeMode::Dark, false),
            Self::HighContrast => Theme::high_contrast(),
        }
    }
}

/// 底色层级角色（S5 四档 + 两个内容特化面）。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SurfaceRole {
    /// 页面/窗口底层。
    Base,
    /// chrome 条带（不弹起）。
    Card,
    /// 浮层/弹出。
    Popup,
    /// 模态对话框（最深一层弹起）。
    Modal,
    /// 代码卡底色（Card 档特化）。
    Code,
    /// 表头底色（Card 档特化）。
    TableHead,
}

impl SurfaceRole {
    /// 六个面（对比度矩阵按此顺序遍历）。
    pub const ALL: [Self; 6] = [
        Self::Base,
        Self::Card,
        Self::Popup,
        Self::Modal,
        Self::Code,
        Self::TableHead,
    ];
}

/// 文字/图形前景角色。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TextRole {
    /// 正文前景（≥7:1 on Base）。
    Body,
    /// 次要文字（状态栏、题注；≥4.5:1）。
    Muted,
    /// 链接。
    Link,
    /// 危险/失败态。
    Danger,
    /// 强调色作为前景（按钮文字/描边）。
    Accent,
}

impl TextRole {
    pub const ALL: [Self; 5] = [
        Self::Body,
        Self::Muted,
        Self::Link,
        Self::Danger,
        Self::Accent,
    ];
}

/// 边界强度角色。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BorderRole {
    /// 装饰边界（分隔线、浮层卡片边、图片占位）：可见性按 ≥1.4:1 验收。
    Decorative,
    /// 功能边界（输入框、按钮、滚动条可操作态）：≥3:1。
    Functional,
}

/// 语义调色板：一个主题 + 与它同源的 callout 五色闭集。
#[derive(Clone, Copy, Debug)]
pub struct Semantic {
    theme: Theme,
    callouts: CalloutPalette,
}

impl Semantic {
    /// 由主题派生（callout 五色同源派生，不重复计算）。
    pub fn of(theme: Theme) -> Self {
        let callouts = CalloutPalette::for_theme(&theme);
        Self { theme, callouts }
    }

    /// 按入口解析并派生。
    pub fn flavor(flavor: ThemeFlavor, system_dark: bool) -> Self {
        Self::of(flavor.resolve(system_dark))
    }

    /// 底层主题（仍需读几何/语法色板时的逃生口；颜色请走角色方法）。
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// 底色。
    pub fn surface(&self, role: SurfaceRole) -> [u8; 4] {
        match role {
            SurfaceRole::Base => self.theme.bg,
            SurfaceRole::Card => self.theme.chrome_bg,
            SurfaceRole::Popup => self.theme.popup_bg,
            SurfaceRole::Modal => self.theme.modal_bg,
            SurfaceRole::Code => self.theme.code_bg,
            SurfaceRole::TableHead => self.theme.table_head_bg,
        }
    }

    /// 前景。
    pub fn foreground(&self, role: TextRole) -> [u8; 3] {
        match role {
            TextRole::Body => self.theme.fg,
            TextRole::Muted => self.theme.muted,
            TextRole::Link => self.theme.link,
            TextRole::Danger => self.theme.danger,
            TextRole::Accent => self.theme.accent_fg,
        }
    }

    /// 边界。
    pub fn border(&self, role: BorderRole) -> [u8; 4] {
        match role {
            BorderRole::Decorative => self.theme.chrome_border,
            BorderRole::Functional => self.theme.border_strong,
        }
    }

    /// 表格/代码网格线。
    pub fn grid(&self) -> [u8; 4] {
        self.theme.grid
    }

    /// Callout 强调色（内置五类取固定档，自定义色量化到最近锚点）。
    pub fn callout(&self, kind: &BlockKind) -> Option<[u8; 3]> {
        self.callouts.accent(kind)
    }
}

#[cfg(test)]
mod tests {
    use super::{BorderRole, Semantic, SurfaceRole, TextRole, ThemeFlavor};
    use crate::theme::tokens::contrast_ratio;
    use crate::theme::Theme;
    use veil_core::{AdmonitionType, BlockKind};

    fn rgb(c: [u8; 4]) -> [u8; 3] {
        [c[0], c[1], c[2]]
    }

    /// 四入口闭集：System 只在系统外观下分叉，其余三项与显式构造逐字段一致。
    #[test]
    fn four_flavors_resolve_to_existing_palettes() {
        assert_eq!(ThemeFlavor::ALL.len(), 4);
        // 只比较可观察色值（`Theme::mode` 是配置来源标记，不参与视觉判定）。
        let look = |t: Theme| (t.dark, t.bg, t.fg, t.code_bg, t.chrome_bg);
        assert_eq!(
            look(ThemeFlavor::System.resolve(false)),
            look(Theme::light())
        );
        assert_eq!(look(ThemeFlavor::System.resolve(true)), look(Theme::dark()));
        assert_eq!(look(ThemeFlavor::Light.resolve(true)), look(Theme::light()));
        assert_eq!(look(ThemeFlavor::Dark.resolve(false)), look(Theme::dark()));
        assert_eq!(
            look(ThemeFlavor::HighContrast.resolve(false)),
            look(Theme::high_contrast())
        );
        // 标识稳定且互不相同（取证报告按它落表）
        let names: Vec<&str> = ThemeFlavor::ALL.iter().map(|f| f.as_str()).collect();
        assert_eq!(names, ["system", "light", "dark", "high-contrast"]);
    }

    /// 角色映射不得漂移：每个角色都能在主题字段里逐字节找到同源值。
    #[test]
    fn roles_map_to_theme_fields_without_drift() {
        let t = Theme::light();
        let s = Semantic::of(t);
        assert_eq!(s.surface(SurfaceRole::Base), t.bg);
        assert_eq!(s.surface(SurfaceRole::Card), t.chrome_bg);
        assert_eq!(s.surface(SurfaceRole::Popup), t.popup_bg);
        assert_eq!(s.surface(SurfaceRole::Modal), t.modal_bg);
        assert_eq!(s.surface(SurfaceRole::Code), t.code_bg);
        assert_eq!(s.surface(SurfaceRole::TableHead), t.table_head_bg);
        assert_eq!(s.foreground(TextRole::Body), t.fg);
        assert_eq!(s.foreground(TextRole::Muted), t.muted);
        assert_eq!(s.foreground(TextRole::Link), t.link);
        assert_eq!(s.foreground(TextRole::Danger), t.danger);
        assert_eq!(s.foreground(TextRole::Accent), t.accent_fg);
        assert_eq!(s.border(BorderRole::Decorative), t.chrome_border);
        assert_eq!(s.border(BorderRole::Functional), t.border_strong);
        assert_eq!(s.grid(), t.grid);
    }

    /// 对比度矩阵：四入口 × 六个面 × 五个前景角色。
    ///
    /// 门禁口径（视觉契约 §7）：正文 ≥7:1、次要/链接/危险/强调 ≥4.5:1
    /// （代码底与表头底按内容底检查，HC 全部按 7:1）。
    #[test]
    fn contrast_matrix_holds_for_all_flavors() {
        for flavor in ThemeFlavor::ALL {
            let s = Semantic::of(flavor.resolve(false));
            let hc = matches!(flavor, ThemeFlavor::HighContrast);
            for surface in SurfaceRole::ALL {
                let bg = rgb(s.surface(surface));
                let body = contrast_ratio(s.foreground(TextRole::Body), bg);
                assert!(
                    body >= 7.0,
                    "{} / {surface:?}: 正文对比度 {body:.2} < 7.0",
                    flavor.as_str()
                );
                for role in [TextRole::Muted, TextRole::Link, TextRole::Danger] {
                    let c = contrast_ratio(s.foreground(role), bg);
                    assert!(
                        c >= 4.5,
                        "{} / {surface:?} / {role:?}: 对比度 {c:.2} < 4.5",
                        flavor.as_str()
                    );
                }
                let accent = contrast_ratio(s.foreground(TextRole::Accent), bg);
                let accent_min = if hc { 7.0 } else { 4.5 };
                assert!(
                    accent >= accent_min,
                    "{} / {surface:?} / Accent: 对比度 {accent:.2} < {accent_min}",
                    flavor.as_str()
                );
            }
            // 边界强度：装饰 ≥1.4:1、功能 ≥3:1（对 Base 与 Popup 两个常用承载面）。
            for carrier in [SurfaceRole::Base, SurfaceRole::Popup] {
                let bg = rgb(s.surface(carrier));
                let deco = contrast_ratio(rgb(s.border(BorderRole::Decorative)), bg);
                assert!(
                    deco >= 1.4,
                    "{} / {carrier:?}: 装饰边界 {deco:.2} < 1.4",
                    flavor.as_str()
                );
                let func = contrast_ratio(rgb(s.border(BorderRole::Functional)), bg);
                assert!(
                    func >= 3.0,
                    "{} / {carrier:?}: 功能边界 {func:.2} < 3.0",
                    flavor.as_str()
                );
            }
            // 网格线：表格线压在 Base 与表头底上，均按非文本装饰线 ≥3:1。
            for carrier in [SurfaceRole::Base, SurfaceRole::TableHead] {
                let bg = rgb(s.surface(carrier));
                let grid = contrast_ratio(rgb(s.grid()), bg);
                assert!(
                    grid >= 3.0,
                    "{} / {carrier:?}: 网格线 {grid:.2} < 3.0",
                    flavor.as_str()
                );
            }
        }
    }

    /// Callout 五色在四入口下都可取、且两个非浅色入口不复用浅色原值。
    #[test]
    fn callout_roles_are_theme_derived() {
        let kinds = [
            BlockKind::Admonition(AdmonitionType::Note),
            BlockKind::Admonition(AdmonitionType::Tip),
            BlockKind::Admonition(AdmonitionType::Important),
            BlockKind::Admonition(AdmonitionType::Warning),
            BlockKind::Admonition(AdmonitionType::Caution),
        ];
        let light: Vec<[u8; 3]> = kinds
            .iter()
            .map(|k| {
                Semantic::flavor(ThemeFlavor::Light, false)
                    .callout(k)
                    .unwrap()
            })
            .collect();
        assert_eq!(light.len(), 5);
        for flavor in [ThemeFlavor::Dark, ThemeFlavor::HighContrast] {
            let s = Semantic::of(flavor.resolve(false));
            let lifted: Vec<[u8; 3]> = kinds.iter().map(|k| s.callout(k).unwrap()).collect();
            assert_ne!(
                lifted,
                light,
                "{} 必须按门禁提亮 callout 色",
                flavor.as_str()
            );
        }
    }
}
