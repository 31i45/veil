//! 覆盖层共享几何与视觉：光标插入点样式、链接悬停浮层的截断与定位。
//! 选区/preedit/查找高亮的落帧入口在 `paint_overlay`，本文件只提供共享口径。

use super::*;

/// 链接浮层可用文本宽（物理像素）：视口宽减去两侧留白与内边距。
pub(crate) fn link_tip_max_text_w(vp: crate::chrome::Viewport, scale: f32) -> f32 {
    let pad = crate::theme::surface::padding(scale);
    (vp.w - 2.0 * (LINK_TIP_EDGE * scale + pad)).max(1.0)
}

/// 链接浮层 ASCII 字符宽度估算（相对 UI 字号）。
const LINK_TIP_ASCII_CHAR_RATIO: f32 = crate::tokens::paint::LINK_TIP_ASCII_CHAR_RATIO;

fn link_tip_char_w(c: char, scale: f32) -> f32 {
    if c.is_ascii() {
        crate::tokens::typography::UI_SIZE * LINK_TIP_ASCII_CHAR_RATIO * scale
    } else {
        crate::tokens::typography::UI_SIZE * scale
    }
}

/// 按视口宽截断单行 URL：放不下时保留前缀并追加省略号。
pub(crate) fn truncate_link_tip(text: &str, max_w: f32, scale: f32) -> (String, f32) {
    let w: f32 = text.chars().map(|c| link_tip_char_w(c, scale)).sum();
    if w <= max_w {
        return (text.to_string(), w);
    }
    let ell_w = link_tip_char_w('…', scale);
    let mut out = String::new();
    let mut w = 0.0;
    for c in text.chars() {
        let cw = link_tip_char_w(c, scale);
        if w + cw + ell_w > max_w {
            break;
        }
        out.push(c);
        w += cw;
    }
    out.push('…');
    (out, w + ell_w)
}

/// 链接浮层矩形：锚点上方 24px，水平以锚点为中心，四边夹取在视口内。
/// 上方放不下时改到锚点下方（仍夹取），保证整卡可见且不越界。
pub(crate) fn link_tip_rect(
    w: f32,
    h: f32,
    anchor_x: f32,
    anchor_y: f32,
    vp: crate::chrome::Viewport,
    scale: f32,
) -> Rect {
    let edge = LINK_TIP_EDGE * scale;
    let gap = LINK_TIP_GAP * scale;
    let max_x = (vp.x + vp.w - edge - w).max(vp.x + edge);
    let x = (anchor_x - w / 2.0).clamp(vp.x + edge, max_x);
    let mut y = anchor_y - gap - h;
    if y < vp.y + edge {
        y = (anchor_y + gap).min((vp.y + vp.h - edge - h).max(vp.y + edge));
    }
    Rect { x, y, w, h }
}

/// 插入点的焦点表达：聚焦实心；失焦空心框（不依赖 alpha 合成，语义最直接）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CaretVisual {
    Solid,
    Hollow,
}

/// 焦点状态 → 插入点视觉（纯函数，便于断言）。
pub(crate) fn caret_visual(focused: bool) -> CaretVisual {
    if focused {
        CaretVisual::Solid
    } else {
        CaretVisual::Hollow
    }
}
