//! 设置模态的控件几何：卡片、字段、按钮与字体弹层锚点（纯函数，headless 可测）。

use crate::geometry::Rect;
use crate::i18n::{t, Key};
use crate::theme::surface;
use crate::tokens::typography;
use crate::view::modal::{ButtonRole, ModalButton, Text};

use super::model::{FieldKind, SettingsForm};

/// 按钮 id（统一常量，避免魔法数字）。
pub(crate) const BTN_OK: u16 = 1;
pub(crate) const BTN_RESET_DEFAULTS: u16 = 2;
pub(crate) const BTN_CANCEL: u16 = 3;

/// 键盘焦点顺序：按视觉从左到右的阅读顺序 OK → Restore Defaults → Cancel
/// （值为 buttons() 中的索引；按钮自右向左排布，故索引与视觉顺序一致）。
pub(super) const BUTTON_TAB_ORDER: [usize; 3] = [0, 1, 2];

/// 「清除」按钮的水平内边距：按钮宽度按标签实测宽 + 两侧内边距，
/// 不再用固定 120px（小于标签宽时文字会溢出描边，看起来不像按钮）。
const GEOM_CLEAR_PAD_X: f32 = 10.0;
/// 值文本左内边距（与只读控件内文一致）。
const GEOM_VALUE_PAD_X: f32 = 4.0;
/// 值文本与「清除」按钮之间的最小间隔：给按钮边界留呼吸位，避免贴边。
const GEOM_VALUE_GAP: f32 = 8.0;

/// 控件矩形：用于命中判定和键盘导航。
#[derive(Clone, Debug)]
pub(crate) struct FieldRects {
    pub(crate) label: Rect,
    /// 主控件（radio 群 / toggle / number input / dropdown / 只读展示）。
    pub(crate) control: Rect,
}

/// 设置模态布局：卡片 + 每个字段的矩形 + 按钮矩形。
#[derive(Clone, Debug)]
pub(crate) struct SettingsLayout {
    pub(crate) card: Rect,
    pub(crate) fields: Vec<FieldRects>,
    pub(crate) buttons: Vec<Rect>,
    pub(crate) button_ids: Vec<u16>,
    pub(crate) window_geom_clear: Option<Rect>,
    /// 窗口几何值文本的可用矩形：右边界已让出按钮与间隔，绘制时必须按此裁切。
    pub(crate) window_geom_value: Option<Rect>,
    /// 当前滚动到的首行下标（DEF-T07-E1-001）。
    pub(crate) scroll: usize,
    /// 当前视口内实际可显示的行数（含被滚动隐藏的字段不绘制）。
    pub(crate) shown_rows: usize,
    /// 最大滚动行数；0 表示所有字段都能同时显示。
    pub(crate) max_scroll: usize,
    /// 字族缺中文提示行（仅当字体行可见且所选族无中文字形时存在）。
    pub(crate) font_hint: Option<Rect>,
}

pub(crate) fn buttons() -> Vec<ModalButton> {
    vec![
        ModalButton::new(BTN_OK, t(Key::BtnConfirm).to_string(), ButtonRole::Primary),
        ModalButton::new(
            BTN_RESET_DEFAULTS,
            t(Key::BtnRestoreDefaults).to_string(),
            ButtonRole::Secondary,
        ),
        ModalButton::new(
            BTN_CANCEL,
            t(Key::BtnCancel).to_string(),
            ButtonRole::Secondary,
        ),
    ]
}

/// 卡片宽度 → (标签列宽, 控件列宽)。布局与回归测试共用，避免上限/比例常量两处漂移。
pub(super) fn label_and_control_widths(card_w: f32, scale: f32, label_col_w: f32) -> (f32, f32) {
    let p = surface::dialog_padding(scale);
    let field_gap_x = 10.0 * scale;
    let inner_w = (card_w - 2.0 * p).max(0.0);
    // 0.5 比例上限：760 宽卡片下 inner_w = 720，label_w 可达 320（≥ 最长英文标签）。
    let label_w = label_col_w.min(inner_w * 0.5);
    (label_w, (inner_w - label_w - field_gap_x).max(0.0))
}

/// 纯函数：根据视口 + scale + form + text，产出 SettingsLayout。
/// 不在模块内持有任何状态，headless 可测。
pub(crate) fn layout(
    vp: Rect,
    scale: f32,
    form: &SettingsForm,
    text: &mut dyn Text,
    buttons: &[ModalButton],
    scroll_rows: usize,
) -> SettingsLayout {
    let p = surface::dialog_padding(scale);
    let title_line_h = surface::dialog_title_line_height(scale);
    let body_line_h = surface::dialog_body_line_height(scale);
    let bh = surface::dialog_button_height(scale);
    let gap = surface::dialog_button_gap(scale);
    let row_gap = body_line_h * 0.7;
    let field_gap_x = 10.0 * scale;
    // 标签列上限：英文最长标签「Include Table of Contents in PDF Export」约 312px。
    let label_col_w_max = 320.0 * scale;
    let control_h = body_line_h * 1.4;

    let title = t(Key::ModalSettingsTitle);
    let title_w = text.title_width(title);

    // 标签列宽：只测当前语言（语言在进程内启动后固定，不会运行时切换），
    // 避免中文界面按英文长标签预留出大段空白。
    let label_col_w = form
        .fields
        .iter()
        .map(|f| text.width(t(f.label)))
        .fold(0.0, f32::max)
        .min(label_col_w_max);

    // 控件列自然宽
    let control_col_w = 380.0 * scale;

    let inner_w = label_col_w + field_gap_x + control_col_w;

    // 按钮宽
    let widths: Vec<f32> = buttons
        .iter()
        .map(|b| {
            let pad = 2.0 * 12.0 * scale; // BUTTON_PAD_X
            (text.width(&b.display_label()) + pad).max(surface::dialog_button_min_width(scale))
        })
        .collect();
    let buttons_w = widths.iter().sum::<f32>()
        + if widths.len() > 1 {
            gap * (widths.len() - 1) as f32
        } else {
            0.0
        };

    let desired = (title_w).max(inner_w).max(buttons_w) + 2.0 * p;

    let margin = surface::dialog_margin(scale);
    let max_vp_w = (vp.w - 2.0 * margin).max(0.0);
    let hi = surface::dialog_max_width(scale).min(max_vp_w);
    let lo = surface::dialog_min_width(scale).min(hi);
    let card_w = desired.clamp(lo, hi);

    let max_vp_h = (vp.h - 2.0 * margin).max(0.0);
    let n_fields = form.fields.len().max(1) as f32;
    let fixed_top = 2.0 * p + title_line_h + surface::dialog_title_gap(scale);
    let fixed_bottom = bh + surface::dialog_body_gap(scale);
    let avail_h = (max_vp_h - fixed_top - fixed_bottom).max(0.0);
    let hint_h = if form.font_missing_cjk() {
        body_line_h
    } else {
        0.0
    };
    let max_rows_avail = ((avail_h - hint_h).max(0.0) / (control_h + row_gap)).floor();
    let shown_rows = (n_fields.min(max_rows_avail).max(1.0)) as usize;
    let max_scroll = (form.fields.len().saturating_sub(shown_rows)).min(form.fields.len());
    let scroll = scroll_rows.min(max_scroll);
    let body_h =
        shown_rows as f32 * control_h + (shown_rows as f32 - 1.0).max(0.0) * row_gap + hint_h;
    let card_h = (fixed_top + body_h + fixed_bottom).min(max_vp_h);

    let card = Rect {
        x: vp.x + (vp.w - card_w) * 0.5,
        y: vp.y + (vp.h - card_h) * 0.5,
        w: card_w,
        h: card_h,
    };

    // 排版字段行（只排显示的那些；超出部分截断）
    let (label_w, control_w) = label_and_control_widths(card.w, scale, label_col_w);
    let control_x = card.x + p + label_w + field_gap_x;

    let mut field_rects = Vec::with_capacity(form.fields.len());
    let mut font_hint = None;
    let mut top_y = card.y + p + title_line_h + surface::dialog_title_gap(scale);
    let visible_end = (scroll + shown_rows).min(form.fields.len());

    for (idx, f) in form.fields.iter().enumerate() {
        // 超出可视区的行给零矩形：命中/绘制都按空矩形跳过，绝不越出卡片
        // 覆盖到按钮区域（DEF-T07-E1-001）。
        if idx < scroll || idx >= visible_end {
            field_rects.push(FieldRects {
                label: Rect::default(),
                control: Rect::default(),
            });
            continue;
        }
        let label = Rect {
            x: card.x + p,
            y: top_y + (control_h - body_line_h) * 0.5,
            w: label_w,
            h: body_line_h,
        };
        let control = Rect {
            x: control_x,
            y: top_y,
            w: control_w,
            h: control_h,
        };
        field_rects.push(FieldRects { label, control });
        if matches!(f.kind, FieldKind::FontFamily) && hint_h > 0.0 {
            font_hint = Some(Rect {
                x: control_x,
                y: top_y + control_h + 2.0 * scale,
                w: control_w,
                h: body_line_h,
            });
        }
        top_y += control_h + hint_h + row_gap;
    }

    // 按钮排布（自右向左）
    let y = card.y + card.h - p - bh;
    let mut button_rects: Vec<Rect> = vec![
        Rect {
            x: 0.0,
            y,
            w: 0.0,
            h: bh
        };
        buttons.len()
    ];
    let ids: Vec<u16> = buttons.iter().map(|b| b.id).collect();
    let mut cursor_x = card.x + card.w - p;
    let gaps = if buttons.len() > 1 {
        gap * (buttons.len() - 1) as f32
    } else {
        0.0
    };
    let avail_buttons = ((card.w - 2.0 * p) - gaps).max(0.0);
    let sum: f32 = widths.iter().sum();
    let fitted: Vec<f32> = if sum > avail_buttons && sum > 0.0 {
        widths.iter().map(|w| w * avail_buttons / sum).collect()
    } else {
        widths.to_vec()
    };
    for (i, w) in fitted.iter().enumerate().rev() {
        let x = cursor_x - *w;
        button_rects[i] = Rect { x, y, w: *w, h: bh };
        cursor_x = x - gap;
    }

    // "清除"窗口几何按钮位置（在 WindowGeom 控件矩形内偏右）
    let window_geom_idx = form
        .fields
        .iter()
        .position(|f| matches!(f.kind, FieldKind::WindowGeom));
    let window_geom_clear = window_geom_idx.and_then(|idx| {
        let control = &field_rects[idx].control;
        if control.w <= 0.0 || control.h <= 0.0 {
            return None;
        }
        // 宽度按标签实测：文字必须落在描边内，否则会退化成"无边界纯文本"。
        let label_w = text.width(t(Key::SettingsResetWindowGeom));
        let bw = (label_w + 2.0 * GEOM_CLEAR_PAD_X * scale)
            .min(control.w)
            .max(0.0);
        Some(Rect {
            x: control.x + control.w - bw,
            y: control.y + (control.h - body_line_h) * 0.5 - 2.0,
            w: bw,
            h: body_line_h + 4.0,
        })
    });

    // 值文本可用宽度 = 控件宽 − 左内边距 − 按钮宽 − 间隔；剩余宽度交给截断，
    // 从布局层面保证值文本与按钮永不重叠（绘制只按这个矩形裁切）。
    let window_geom_value = window_geom_idx.zip(window_geom_clear).map(|(idx, clear)| {
        let control = &field_rects[idx].control;
        let line_h = typography::UI_LINE_HEIGHT * scale;
        let x = control.x + GEOM_VALUE_PAD_X * scale;
        Rect {
            x,
            y: control.y + (control.h - line_h) * 0.5,
            w: (clear.x - GEOM_VALUE_GAP * scale - x).max(0.0),
            h: line_h,
        }
    });

    SettingsLayout {
        card,
        fields: field_rects,
        buttons: button_rects,
        button_ids: ids,
        window_geom_clear,
        window_geom_value,
        scroll,
        shown_rows,
        max_scroll,
        font_hint,
    }
}
