//! Callout 五色闭集（视觉契约 §1）：正文视口只允许这五种强调色。
//!
//! 内置五类（Note / Tip / Important / Warning / Caution）各有固定锚点；自定义
//! `callouts.json` 的颜色不直接进入绘制层，而是按 OKLab 最近邻量化到五色之一。
//! 这样「作者可配色」不会把第七、第八种彩色带进正文，彩色预算仍是闭集。

use veil_core::{AdmonitionType, BlockKind};

use super::tokens::{lift_to_contrast, Theme};

/// 五色闭集的锚点（浅色主题原值；深色/高对比度按对比度门禁提亮）。
pub(crate) const CALLOUT_ANCHORS: [[u8; 3]; 5] = [
    [9, 105, 218],  // Note
    [26, 127, 55],  // Tip
    [130, 80, 223], // Important
    [154, 103, 0],  // Warning
    [207, 34, 46],  // Caution
];

/// 闭集大小：任何主题、任何配置下，正文视口最多五种 callout 彩色。
pub(crate) const CALLOUT_COUNT: usize = CALLOUT_ANCHORS.len();

/// 单主题下的五色闭集。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct CalloutPalette {
    colors: [[u8; 3]; CALLOUT_COUNT],
}

impl CalloutPalette {
    /// 按主题派生：浅色用锚点；深色/高对比度逐色提亮到图形对比度门禁。
    pub(crate) fn for_theme(theme: &Theme) -> Self {
        let bg = [theme.bg[0], theme.bg[1], theme.bg[2]];
        // 图形（竖条/徽标）只需 3:1；这里留到 4.5，保证 10% tint 上仍清晰。
        let min_ratio = if theme.bg == [0, 0, 0, 255] { 7.0 } else { 4.5 };
        let mut colors = CALLOUT_ANCHORS;
        for c in &mut colors {
            *c = lift_to_contrast(*c, bg, min_ratio);
        }
        Self { colors }
    }

    /// 五色闭集（绘制层与 HTML/PDF 导出共同消费）。
    pub(crate) fn colors(&self) -> [[u8; 3]; CALLOUT_COUNT] {
        self.colors
    }

    /// Callout 强调色：内置类型取固定档；自定义色量化到最近锚点。
    pub(crate) fn accent(&self, kind: &BlockKind) -> Option<[u8; 3]> {
        let index = match kind {
            BlockKind::Admonition(ty) => match ty {
                AdmonitionType::Note => 0,
                AdmonitionType::Tip => 1,
                AdmonitionType::Important => 2,
                AdmonitionType::Warning => 3,
                AdmonitionType::Caution => 4,
            },
            BlockKind::Callout(c) => nearest_anchor_index(c.color),
            _ => return None,
        };
        Some(self.colors[index])
    }
}

/// 自定义色 → 最近锚点（OKLab 欧氏距离，含明度与色度三轴）。
fn nearest_anchor_index(rgb: [u8; 3]) -> usize {
    let target = oklab(rgb);
    let mut best = 0usize;
    let mut best_d = f32::MAX;
    for (i, anchor) in CALLOUT_ANCHORS.iter().enumerate() {
        let lab = oklab(*anchor);
        let d = (0..3)
            .map(|k| (target[k] - lab[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        if d < best_d {
            best_d = d;
            best = i;
        }
    }
    best
}

/// sRGB 分量 → 线性光（IEC 61966-2-1）。
fn srgb_to_linear(v: u8) -> f32 {
    let u = v as f32 / 255.0;
    if u <= 0.040_45 {
        u / 12.92
    } else {
        ((u + 0.055) / 1.055).powf(2.4)
    }
}

/// sRGB 色 → OKLab（Björn Ottosson, 2020）。
fn oklab(c: [u8; 3]) -> [f32; 3] {
    let (r, g, b) = (
        srgb_to_linear(c[0]),
        srgb_to_linear(c[1]),
        srgb_to_linear(c[2]),
    );
    let l = 0.412_221_47 * r + 0.536_332_54 * g + 0.051_445_99 * b;
    let m = 0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b;
    let s = 0.088_302_46 * r + 0.281_718_84 * g + 0.629_978_7 * b;
    let (l, m, s) = (l.cbrt(), m.cbrt(), s.cbrt());
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

#[cfg(test)]
mod tests {
    use super::{CalloutPalette, CALLOUT_ANCHORS, CALLOUT_COUNT};
    use crate::theme::tokens::contrast_ratio;
    use crate::theme::Theme;
    use veil_core::{AdmonitionType, BlockKind, Callout};

    fn rgb(c: [u8; 4]) -> [u8; 3] {
        [c[0], c[1], c[2]]
    }

    /// 五色闭集在所有主题下都恰好五项，且深色/高对比度不复用浅色原值。
    #[test]
    fn palette_is_closed_at_five_per_theme() {
        assert_eq!(CALLOUT_COUNT, 5);
        let light = CalloutPalette::for_theme(&Theme::light());
        assert_eq!(light.colors(), CALLOUT_ANCHORS, "浅色直接用锚点");
        let dark = CalloutPalette::for_theme(&Theme::dark());
        let hc = CalloutPalette::for_theme(&Theme::high_contrast());
        assert_ne!(dark.colors(), light.colors());
        assert_ne!(hc.colors(), light.colors());
    }

    /// 竖条/徽标是图形：在底色与 10% tint 上均 ≥3:1（深色/HC 的锚点已提亮）。
    #[test]
    fn accents_stay_visible_on_base_and_tint() {
        for theme in [Theme::light(), Theme::dark(), Theme::high_contrast()] {
            let bg = rgb(theme.bg);
            let palette = CalloutPalette::for_theme(&theme);
            for color in palette.colors() {
                let tint = [
                    ((color[0] as u32 * 10 + bg[0] as u32 * 90 + 50) / 100) as u8,
                    ((color[1] as u32 * 10 + bg[1] as u32 * 90 + 50) / 100) as u8,
                    ((color[2] as u32 * 10 + bg[2] as u32 * 90 + 50) / 100) as u8,
                ];
                assert!(
                    contrast_ratio(color, bg) >= 3.0,
                    "callout 色 {color:?} 在底色 {bg:?} 上不足 3:1"
                );
                assert!(
                    contrast_ratio(color, tint) >= 3.0,
                    "callout 色 {color:?} 在 tint {tint:?} 上不足 3:1"
                );
            }
        }
    }

    /// 任意自定义色都只能落到五色之一，绝不把第六种彩色带进正文。
    #[test]
    fn custom_colors_quantize_into_the_five() {
        let palette = CalloutPalette::for_theme(&Theme::light());
        for raw in [
            [255, 0, 255],
            [0, 255, 0],
            [1, 2, 3],
            [255, 255, 255],
            [0, 0, 0],
            [171, 205, 239],
        ] {
            let kind = BlockKind::Callout(Callout {
                name: "custom".into(),
                label: "Custom".into(),
                color: raw,
                icon: "!".into(),
            });
            let got = palette.accent(&kind).expect("自定义 callout 必须有落点");
            assert!(
                palette.colors().contains(&got),
                "自定义色 {raw:?} 量化结果 {got:?} 不在五色闭集内"
            );
        }
        let builtins: Vec<_> = [
            AdmonitionType::Note,
            AdmonitionType::Tip,
            AdmonitionType::Important,
            AdmonitionType::Warning,
            AdmonitionType::Caution,
        ]
        .into_iter()
        .map(|ty| {
            palette
                .accent(&BlockKind::Admonition(ty))
                .expect("内置 callout 必须有颜色")
        })
        .collect();
        assert_eq!(builtins.len(), 5);
        assert_eq!(
            builtins
                .iter()
                .collect::<std::collections::BTreeSet<_>>()
                .len(),
            5,
            "内置五类必须互不同色"
        );
    }
}
