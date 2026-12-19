//! 设置模态绘制：遮罩、卡片、字段控件、字体弹层、窗口几何行与按钮。

use crate::geometry::Rect;
use crate::i18n::{t, Key};
use crate::theme::{surface, DocMargin, ThemeMode, UiLanguage};
use crate::tokens::{palette, typography};
use crate::view::modal::{self, ButtonRole, ModalButton, Text};
use crate::view::Frame;

use super::input::SettingsState;
use super::layout::{FieldRects, SettingsLayout};
use super::model::{font_picker_geom, FieldKind, FieldValue, SettingsField, SettingsForm};

/// 绘制设置模态：遮罩 → 卡片 → 标题 → 字段 → 按钮。
#[allow(clippy::too_many_arguments)]
pub(crate) fn paint(
    frame: &mut Frame,
    vp: Rect,
    scale: f32,
    theme: &crate::theme::Theme,
    form: &SettingsForm,
    state: &SettingsState,
    layout: &SettingsLayout,
    buttons: &[ModalButton],
    text: &mut dyn Text,
) {
    // 遮罩
    frame.fill_rect(
        vp.x as i32,
        vp.y as i32,
        vp.w.max(0.0) as u32,
        vp.h.max(0.0) as u32,
        [0, 0, 0, surface::scrim_alpha(theme.dark)],
    );
    paint_card(frame, scale, theme, layout.card);

    let card = layout.card;
    let p = surface::dialog_padding(scale);
    let title_line_h = surface::dialog_title_line_height(scale);
    let title = t(Key::ModalSettingsTitle);
    text.draw_title(
        frame,
        title,
        theme.text,
        (card.x + p) as i32,
        (card.y + p) as i32,
    );

    // 绘制每个字段
    let body_top = card.y + p + title_line_h + surface::dialog_title_gap(scale);
    let _ = body_top; // body_top 通过 layout.fields 的 label rects 承载

    for (i, (f, fr)) in form.fields.iter().zip(layout.fields.iter()).enumerate() {
        // 滚动隐藏的行是空矩形：不画标签也不画控件，避免溢到按钮区。
        if fr.control.w <= 0.0 || fr.control.h <= 0.0 {
            continue;
        }
        let is_focused = state.focused_button.is_none() && state.focused_field == i;
        // 字体弹层打开时，字体控件本身变成查询输入框（无独立搜索行，控件即搜索框）。
        let query = if matches!(f.kind, FieldKind::FontFamily) {
            form.font_picker.as_ref().map(|p| p.query.as_str())
        } else {
            None
        };
        paint_field_label(frame, text, f, fr, theme);
        paint_field_control(frame, text, f, fr, theme, scale, is_focused, query);
    }
    paint_font_picker(frame, text, form, layout, theme, scale);

    // 字族缺中文提示：不阻塞选择，仅说明正文会回退到系统字体。
    if let Some(r) = layout.font_hint {
        let line = elide_with_ellipsis(t(Key::SettingsFontMissingCjk), r.w, |s| text.width(s));
        text.draw(frame, &line, theme.muted, r.x as i32, r.y as i32);
    }

    // 窗口几何行：值文本先按可用宽度截断，再画按钮。两者共用 layout 的矩形，
    // 因此绘制区域与命中区域天然一致，且值文本永远不会覆盖按钮。
    if let (Some(f), Some(value_rect)) = (
        form.fields
            .iter()
            .find(|f| matches!(f.kind, FieldKind::WindowGeom)),
        layout.window_geom_value,
    ) {
        let full = match &f.value {
            FieldValue::Geom(Some((w, h, x, y))) => {
                format!("{} × {}  (x={}, y={})", w, h, x, y)
            }
            FieldValue::Geom(None) => t(Key::SettingsWindowGeomNone).into(),
            _ => String::new(),
        };
        // 用真实文本度量做二分截断：复用 Text::width，不另造一套估算表。
        let fitted = elide_with_ellipsis(&full, value_rect.w, |s| text.width(s));
        text.draw(
            frame,
            &fitted,
            theme.muted,
            value_rect.x as i32,
            value_rect.y as i32,
        );

        if let Some(r) = layout.window_geom_clear.as_ref() {
            if matches!(&f.value, FieldValue::Geom(Some(_))) {
                paint_buttonish(
                    frame,
                    text,
                    t(Key::SettingsResetWindowGeom),
                    theme,
                    r,
                    scale,
                    state.hovered_clear,
                );
            } else {
                paint_clear_stub(frame, theme, r);
            }
        }
    }

    // 按钮
    paint_buttons(frame, scale, theme, buttons, state, layout, text);
}

fn paint_field_label(
    frame: &mut Frame,
    text: &mut dyn Text,
    f: &SettingsField,
    fr: &FieldRects,
    theme: &crate::theme::Theme,
) {
    let label_text = t(f.label);
    // 只读字段（窗口几何）仍可操作「清除」，标签不能画成禁用灰，
    // 否则整行会被误读为不可用。
    text.draw(
        frame,
        label_text,
        theme.text,
        fr.label.x as i32,
        fr.label.y as i32,
    );
}

#[allow(clippy::too_many_arguments)] // 绘制原语：控件/主题/缩放/焦点/查询天然多参
fn paint_field_control(
    frame: &mut Frame,
    text: &mut dyn Text,
    f: &SettingsField,
    fr: &FieldRects,
    theme: &crate::theme::Theme,
    scale: f32,
    is_focused: bool,
    font_query: Option<&str>,
) {
    let c = fr.control;
    let cr = surface::corner_radius(scale);

    if f.read_only {
        // 只读：画浅灰底；值文本由 paint() 统一按可用矩形的裁切后绘制，
        // 这里不再直接落字（避免值文本越过右侧「清除」按钮）。
        frame.fill_rounded_rect(
            c.x.round() as i32,
            c.y.round() as i32,
            c.w.max(0.0).round() as u32,
            c.h.max(0.0).round() as u32,
            cr,
            palette::surface_popup(theme),
        );
        return;
    }

    // 非只读：画控件底（描边 + 焦点环）
    let border_color = if is_focused {
        theme.accent_fg
    } else {
        [
            theme.border_strong[0],
            theme.border_strong[1],
            theme.border_strong[2],
        ]
    };
    stroke_frame(frame, c, cr, border_color, palette::surface_popup(theme));

    // 焦点环先画（在值文本下层），避免覆盖文本；与模态/查找共用对比度与 DPI 策略。
    if is_focused {
        let inner = palette::surface_popup(theme);
        let ring = modal::focus_ring_color(theme, [inner[0], inner[1], inner[2]]);
        modal::focus_ring(frame, c, cr, ring, inner, scale);
    }

    // 控件值文本（在焦点环上层，始终可见）
    let inner_x = c.x + 6.0 * scale;
    let inner_y = c.y + (c.h - typography::UI_LINE_HEIGHT * scale) * 0.5;
    let value_text = match font_query {
        Some("") => t(Key::SettingsFontSearch).to_string(),
        Some(q) => q.to_string(),
        None => field_value_display(f),
    };
    // 字族名可达 64 字节，按控件可用宽度截断，避免压到卡片边缘。
    let fitted = elide_with_ellipsis(&value_text, (c.w - 12.0 * scale).max(0.0), |s| {
        text.width(s)
    });

    text.draw(
        frame,
        &fitted,
        if is_focused { theme.text } else { theme.muted },
        inner_x as i32,
        inner_y as i32,
    );
}

/// 字体候选弹层：选中行用 hover 底，其余行 muted；无匹配时给一行提示。
fn paint_font_picker(
    frame: &mut Frame,
    text: &mut dyn Text,
    form: &SettingsForm,
    layout: &SettingsLayout,
    theme: &crate::theme::Theme,
    scale: f32,
) {
    let Some(g) = font_picker_geom(layout, form) else {
        return;
    };
    let Some(picker) = form.font_picker.as_ref() else {
        return;
    };
    let cr = surface::corner_radius(scale);
    stroke_frame(
        frame,
        g.rect,
        cr,
        [
            theme.border_strong[0],
            theme.border_strong[1],
            theme.border_strong[2],
        ],
        palette::surface_popup(theme),
    );
    let line_h = typography::UI_LINE_HEIGHT * scale;
    let pad_x = 6.0 * scale;
    let x = (g.rect.x + pad_x) as i32;
    if picker.hits.is_empty() {
        let ty = g.rect.y + (g.row_h - line_h) * 0.5;
        text.draw(
            frame,
            t(Key::SettingsFontNoMatch),
            theme.muted,
            x,
            ty.round() as i32,
        );
        return;
    }
    for row in 0..g.rows {
        let Some(&opt) = picker.hits.get(picker.top + row) else {
            break;
        };
        let row_y = g.rect.y + row as f32 * g.row_h;
        let selected = picker.top + row == picker.sel;
        if selected {
            frame.fill_rect(
                g.rect.x.round() as i32,
                row_y.round() as i32,
                g.rect.w.max(0.0) as u32,
                g.row_h.ceil() as u32,
                theme.hover,
            );
        }
        let label = form.font_options[opt].display();
        let fitted = elide_with_ellipsis(&label, (g.rect.w - 12.0 * scale).max(0.0), |s| {
            text.width(s)
        });
        let ty = row_y + (g.row_h - line_h) * 0.5;
        text.draw(
            frame,
            &fitted,
            if selected { theme.text } else { theme.muted },
            x,
            ty.round() as i32,
        );
    }
}

pub(super) fn field_value_display(f: &SettingsField) -> String {
    match &f.value {
        FieldValue::ThemeMode(m) => match m {
            ThemeMode::System => t(Key::SettingsFollowSystem).into(),
            ThemeMode::Light => t(Key::SettingsLight).into(),
            ThemeMode::Dark => t(Key::SettingsDark).into(),
        },
        FieldValue::UiLanguage(l) => match l {
            UiLanguage::Auto => t(Key::SettingsLangAuto).into(),
            UiLanguage::ZhCn => t(Key::SettingsLangZhCn).into(),
            UiLanguage::EnUs => t(Key::SettingsLangEnUs).into(),
        },
        FieldValue::Number(v) => {
            if matches!(f.kind, FieldKind::FocusDim) {
                format!("{}%", *v as u8)
            } else if let FieldKind::Number(range) = &f.kind {
                if range.integers_only {
                    format!("{}", *v as i32)
                } else {
                    format!("{:.1}", v)
                }
            } else {
                format!("{}", v)
            }
        }
        FieldValue::Toggle(b) => t(if *b { Key::ToggleOn } else { Key::ToggleOff }).into(),
        FieldValue::FontFamily(sel) => sel.display(),
        FieldValue::DocMargin(m) => match m {
            DocMargin::Compact => t(Key::SettingsMarginCompact).into(),
            DocMargin::Standard => t(Key::SettingsMarginStandard).into(),
            DocMargin::Relaxed => t(Key::SettingsMarginRelaxed).into(),
            DocMargin::Full => t(Key::SettingsMarginFull).into(),
            DocMargin::Custom => t(Key::SettingsMarginCustom).into(),
        },
        FieldValue::Geom(_) => String::new(), // 只读路径处理
    }
}

fn stroke_frame(frame: &mut Frame, r: Rect, radius: f32, border: [u8; 3], bg: [u8; 4]) {
    let x = r.x.round() as i32;
    let y = r.y.round() as i32;
    let w = r.w.max(0.0).round() as u32;
    let h = r.h.max(0.0).round() as u32;
    frame.fill_rounded_rect(x, y, w, h, radius, [border[0], border[1], border[2], 255]);
    if w > 2 && h > 2 {
        frame.fill_rounded_rect(x + 1, y + 1, w - 2, h - 2, (radius - 1.0).max(0.0), bg);
    }
}

fn paint_card(frame: &mut Frame, scale: f32, theme: &crate::theme::Theme, card: Rect) {
    let x = card.x.round() as i32;
    let y = card.y.round() as i32;
    let w = card.w.max(0.0).round() as u32;
    let h = card.h.max(0.0).round() as u32;
    let r = surface::dialog_radius(scale);
    frame.fill_shadow_high(x, y, w, h, r, scale, theme.dark);
    frame.fill_rounded_rect(x, y, w, h, r, theme.chrome_border);
    if w > 2 && h > 2 {
        frame.fill_rounded_rect(
            x + 1,
            y + 1,
            w - 2,
            h - 2,
            (r - 1.0).max(0.0),
            palette::surface_popup(theme),
        );
    }
}

fn paint_buttons(
    frame: &mut Frame,
    scale: f32,
    theme: &crate::theme::Theme,
    buttons: &[ModalButton],
    state: &SettingsState,
    layout: &SettingsLayout,
    text: &mut dyn Text,
) {
    let radius = surface::corner_radius(scale);
    let line_h = typography::UI_LINE_HEIGHT * scale;
    for (i, button) in buttons.iter().enumerate() {
        let Some(&rect) = layout.buttons.get(i) else {
            continue;
        };
        if rect.w <= 0.0 || rect.h <= 0.0 {
            continue;
        }
        let x = rect.x.round() as i32;
        let y = rect.y.round() as i32;
        let w = rect.w.round() as u32;
        let h = rect.h.round() as u32;
        let hovered = state.hovered_button == Some(i);
        let focused = state.focused_button == Some(i);
        match button.role {
            ButtonRole::Primary => {
                frame.fill_rounded_rect(
                    x,
                    y,
                    w,
                    h,
                    radius,
                    [theme.accent[0], theme.accent[1], theme.accent[2], 255],
                );
                let fg = theme.accent_text;
                if focused {
                    let inner = [theme.accent[0], theme.accent[1], theme.accent[2], 255];
                    modal::focus_ring(frame, rect, radius, fg, inner, scale);
                }
                draw_btn_text(frame, text, &button.display_label(), fg, rect, line_h);
            }
            ButtonRole::Danger | ButtonRole::Secondary => {
                let (border, fg) = if button.role == ButtonRole::Danger {
                    (theme.danger, theme.danger)
                } else {
                    (
                        [
                            theme.border_strong[0],
                            theme.border_strong[1],
                            theme.border_strong[2],
                        ],
                        theme.text,
                    )
                };
                stroke_frame(frame, rect, radius, border, palette::surface_popup(theme));
                if hovered {
                    frame.fill_hover(
                        x,
                        y,
                        w,
                        h,
                        scale,
                        [theme.hover[0], theme.hover[1], theme.hover[2], 128],
                    );
                }
                if focused {
                    let inner = if hovered {
                        theme.hover
                    } else {
                        palette::surface_popup(theme)
                    };
                    let ring = modal::focus_ring_color(theme, [inner[0], inner[1], inner[2]]);
                    modal::focus_ring(frame, rect, radius, ring, inner, scale);
                }
                draw_btn_text(frame, text, &button.display_label(), fg, rect, line_h);
            }
        }
    }
}

fn draw_btn_text(
    frame: &mut Frame,
    text: &mut dyn Text,
    label: &str,
    color: [u8; 3],
    rect: Rect,
    line_h: f32,
) {
    let tw = text.width(label);
    let x = rect.x + (rect.w - tw) * 0.5;
    let y = rect.y + (rect.h - line_h) * 0.5;
    text.draw(frame, label, color, x as i32, y as i32);
}

fn paint_clear_stub(frame: &mut Frame, theme: &crate::theme::Theme, r: &Rect) {
    let x = r.x.round() as i32;
    let y = r.y.round() as i32;
    let w = r.w.round() as u32;
    let h = r.h.round() as u32;
    // 半透明占位：有位置但无描边/无文字，明确不是可点按钮
    // （之前实心灰块更像"禁用按钮"，反而暗示这里能点）。
    // alpha 取契约 §5 的 20% 档（原裸值 48 就近归位，视觉差异不可见）。
    frame.fill_rounded_rect(
        x,
        y,
        w,
        h,
        2.0,
        [
            theme.chrome_border[0],
            theme.chrome_border[1],
            theme.chrome_border[2],
            crate::tokens::alpha::AlphaStep::P20.byte(),
        ],
    );
}

fn paint_buttonish(
    frame: &mut Frame,
    text: &mut dyn Text,
    label: &str,
    theme: &crate::theme::Theme,
    r: &Rect,
    scale: f32,
    hovered: bool,
) {
    let x = r.x.round() as i32;
    let y = r.y.round() as i32;
    let w = r.w.round() as u32;
    let h = r.h.round() as u32;
    let cr = surface::corner_radius(scale);
    // 浅底（Card 档）+ 1px 描边：与只读控件的 Popup 底色区分，hover 时描边转强调色。
    let bg = palette::surface_card(theme);
    let border = if hovered {
        theme.accent_fg
    } else {
        [
            theme.border_strong[0],
            theme.border_strong[1],
            theme.border_strong[2],
        ]
    };
    stroke_frame(frame, *r, cr, border, bg);
    if hovered {
        frame.fill_hover(
            x,
            y,
            w,
            h,
            scale,
            [theme.hover[0], theme.hover[1], theme.hover[2], 128],
        );
    }
    let tw = text.width(label);
    let line_h = typography::UI_LINE_HEIGHT * scale;
    let tx = r.x + (r.w - tw) * 0.5;
    let ty = r.y + (r.h - line_h) * 0.5;
    text.draw(frame, label, theme.text, tx as i32, ty as i32);
}

/// 尾部省略：在 `max_w` 内尽量保留前缀，末尾补 `…`。
///
/// `measure` 由调用方注入（生产即 `Text::width`，测试用等宽假度量），
/// 复用真实栅格化度量，避免另造一套与绘制不一致的宽度估算；
/// 前缀越长越宽，故二分找最长可行前缀，只需 O(log n) 次度量。
pub(crate) fn elide_with_ellipsis(
    text: &str,
    max_w: f32,
    mut measure: impl FnMut(&str) -> f32,
) -> String {
    if max_w <= 0.0 {
        return String::new();
    }
    if measure(text) <= max_w {
        return text.to_string();
    }
    // 连省略号都放不下：留空，避免画出半截字形更难辨认。
    if measure("…") > max_w {
        return String::new();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let mut candidate: String = chars[..mid].iter().collect();
        candidate.push('…');
        if measure(&candidate) <= max_w {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut out: String = chars[..lo].iter().collect();
    out.push('…');
    out
}
