//! 行内装饰：下划线/底色/边框与强调色混合（块与表格共用同一套规则）。

use super::*;

/// 强调色按 `ratio` 混入底色（Callout 浅底色；PDF/HTML 用同一比例保持视觉一致）。
pub(crate) fn tint(accent: [u8; 3], base: [u8; 4], ratio: f32) -> [u8; 4] {
    let r = ratio.clamp(0.0, 1.0);
    let mix = |a: u8, b: u8| ((a as f32) * r + (b as f32) * (1.0 - r)).round() as u8;
    [
        mix(accent[0], base[0]),
        mix(accent[1], base[1]),
        mix(accent[2], base[2]),
        255,
    ]
}

/// 行内前置装饰（块与表格共用同一套颜色/圆角规则）：`x/y/w/h` 为目标矩形，
/// 调用方已按像素对齐并外扩 1px（装饰比字形框略大，观感更完整）。
/// 顺序语义：code 底色在最先，mark 其次，kbd 最后（重叠时后者覆盖前者）。
#[allow(clippy::too_many_arguments)] // 内部位图操作参数天然多（同其它绘制原语）
pub(crate) fn paint_under_decor(
    frame: &mut Frame,
    x: i32,
    y: i32,
    w: u32,
    h: u32,
    kind: &UnderKind,
    theme: &crate::theme::Theme,
    scale: f32,
) {
    let radius = (2.0 * scale).max(1.0);
    match kind {
        UnderKind::MarkBg => frame.fill_rect(x, y, w, h, theme.mark_bg),
        UnderKind::KbdFrame => {
            // 边框用「外框边框色 + 内缩 1px 底色」叠出（stroke 的透明挖空
            // 在 src-over 下无效，会把整块涂成边框色）。颜色必须取自主题：
            // 深色下若用浅色底，浅色字坐在近白块上会形成眩光、整段不可读。
            let border = theme.kbd_border;
            frame.fill_rounded_rect(
                x,
                y,
                w.max(2),
                h.max(2),
                radius,
                [border[0], border[1], border[2], 255],
            );
            if w > 2 && h > 2 {
                frame.fill_rounded_rect(
                    x + 1,
                    y + 1,
                    w - 2,
                    h - 2,
                    (radius - 1.0).max(0.0),
                    theme.kbd_bg,
                );
            }
        }
        UnderKind::ImagePlaceholder => {
            // 占位块也必须是主题色：深色下浅灰块等同于一块亮斑。
            frame.fill_rounded_rect(x, y, w.max(2), h.max(2), radius, theme.chrome_border);
            if w > 2 && h > 2 {
                frame.fill_rounded_rect(
                    x + 1,
                    y + 1,
                    w - 2,
                    h - 2,
                    (radius - 1.0).max(0.0),
                    theme.code_bg,
                );
            }
        }
        UnderKind::InlineCodeBg => {
            frame.fill_rounded_rect(
                x,
                y,
                w.max(2),
                h.max(2),
                radius,
                crate::tokens::palette::code_bg(theme),
            );
        }
        UnderKind::StyleBg([r, g, b]) => {
            frame.fill_rect(x, y, w, h, [*r, *g, *b, 255]);
        }
    }
}

/// 行内后置装饰（块与表格共用）：`(x, y_top, w, h)` 为区间在目标坐标的矩形
/// （逐视觉行分段），下划线画在行底往上 2px。
#[allow(clippy::too_many_arguments)] // 内部位图操作参数天然多（同其它绘制原语）
pub(crate) fn paint_over_decor(
    frame: &mut Frame,
    x: i32,
    y_top: i32,
    w: u32,
    h: f32,
    kind: &OverKind,
    theme: &crate::theme::Theme,
    scale: f32,
) {
    match kind {
        OverKind::DottedUnderline => {
            // 原 alpha 200（78.4%）→ 契约 §5 的 70% 档。
            let color = [
                theme.muted[0],
                theme.muted[1],
                theme.muted[2],
                crate::tokens::alpha::MARK,
            ];
            let uy = y_top + h as i32 - 2; // 行底往上 2px，恒 1px 厚
                                           // 点线：x 方向每 `step` 画 `dash` 段（1–2px），随 DPI 缩放。
            let step = (crate::tokens::paint::OVER_DOT_STEP * scale)
                .round()
                .max(crate::tokens::paint::OVER_DOT_STEP) as i32;
            let dash = (step / 2).max(1);
            let end = x + w as i32;
            let mut cx = x;
            while cx < end {
                let d = dash.min(end - cx) as u32;
                frame.fill_rect(cx, uy, d, 1, color);
                cx += step;
            }
        }
        OverKind::Underline => {
            // 实线下划线：行底往上 1–2px，粗细随 DPI 缩放。
            let th = (scale.round() as i32).max(1);
            let uy = y_top + h as i32 - 1 - th;
            frame.fill_rect(
                x,
                uy,
                w,
                th as u32,
                [theme.fg[0], theme.fg[1], theme.fg[2], 255],
            );
        }
        OverKind::Overline => {
            let th = (scale.round() as i32).max(1);
            frame.fill_rect(
                x,
                y_top,
                w,
                th as u32,
                [theme.fg[0], theme.fg[1], theme.fg[2], 255],
            );
        }
    }
}
