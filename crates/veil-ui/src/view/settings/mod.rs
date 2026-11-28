//! 设置模态：自绘表单，承载 Config 全部字段的即时编辑。
//!
//! 独立于 modal.rs：后者只处理「静态文本 + OK/Cancel」类弹窗；设置表单有 10+ 个
//! 可编辑控件（radio / toggle / number input / dropdown / 只读展示），需要独立的
//! 布局、绘制和交互路径。子模块按职责拆为模型、几何、绘制与交互。
#![allow(
    unused_variables,
    clippy::if_same_then_else,
    clippy::unnecessary_map_or
)]

mod input;
mod layout;
mod model;
mod paint;

pub(crate) use input::SettingsState;
pub(crate) use layout::{buttons, layout, SettingsLayout, BTN_CANCEL, BTN_OK, BTN_RESET_DEFAULTS};
pub(crate) use model::{font_picker_geom, SettingsForm};
pub(crate) use paint::paint;
// 其余类型是表单内部结构（消费方为测试与后续批次），保留内部路径并豁免未用告警。
#[allow(unused_imports)]
pub(crate) use layout::FieldRects;
#[allow(unused_imports)]
pub(crate) use model::{
    FieldKind, FieldValue, FontPicker, FontSelection, NumberRange, SettingsField,
};
#[allow(unused_imports)]
pub(crate) use paint::elide_with_ellipsis;

#[cfg(test)]
mod tests {
    use super::layout::{label_and_control_widths, BUTTON_TAB_ORDER};
    use super::model::FONT_PICKER_MAX_ROWS;
    use super::paint::field_value_display;
    use super::*;
    use crate::geometry::Rect;
    use crate::i18n::{t, translate, Key, LOCALES};
    use crate::input::{Key as InputKey, Mods};
    use crate::theme::{surface, Config, DocFontFamily, DocMargin, ThemeMode, UiLanguage};
    use crate::tokens::palette;
    use crate::view::modal::{self, Text};
    use crate::view::Frame;
    use std::time::Instant;

    const EPSILON: f32 = 0.001;

    /// 确定性文本度量：只影响宽度，不在几何测试中绘制像素。
    struct FakeText;

    impl Text for FakeText {
        fn width(&mut self, s: &str) -> f32 {
            s.chars().count() as f32 * 8.0
        }

        fn draw(&mut self, _frame: &mut Frame, _s: &str, _color: [u8; 3], _x: i32, _y: i32) {}
    }

    fn viewport(width: f32, height: f32) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w: width,
            h: height,
        }
    }

    fn layout_for(vp: Rect, form: &SettingsForm) -> SettingsLayout {
        let mut text = FakeText;
        layout(vp, 1.0, form, &mut text, &buttons(), 0)
    }

    fn layout_scrolled(
        vp: Rect,
        form: &SettingsForm,
        scale: f32,
        scroll_rows: usize,
    ) -> SettingsLayout {
        let mut text = FakeText;
        layout(vp, scale, form, &mut text, &buttons(), scroll_rows)
    }

    fn default_form() -> SettingsForm {
        SettingsForm::from_config(&Config::default())
    }

    fn rectangles(layout: &SettingsLayout) -> Vec<Rect> {
        let mut rects = vec![layout.card];
        for field in &layout.fields {
            rects.push(field.label);
            rects.push(field.control);
        }
        rects.extend(layout.buttons.iter().copied());
        rects.extend(layout.window_geom_clear);
        rects
    }

    fn assert_layout_fits(vp: Rect, layout: &SettingsLayout) {
        for rect in rectangles(layout) {
            assert!(
                rect.x >= vp.x && rect.y >= vp.y,
                "矩形起点越过视口上/左缘: {rect:?}, viewport={vp:?}"
            );
            assert!(
                rect.x + rect.w <= vp.x + vp.w + EPSILON
                    && rect.y + rect.h <= vp.y + vp.h + EPSILON,
                "矩形终点越过视口下/右缘: {rect:?}, viewport={vp:?}"
            );
        }
    }

    fn editable_indices(form: &SettingsForm) -> Vec<usize> {
        form.fields
            .iter()
            .enumerate()
            .filter(|(_, field)| !field.read_only)
            .map(|(index, _)| index)
            .collect()
    }

    #[test]
    fn field_rows_are_strictly_separated() {
        let form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);

        let visible: Vec<&FieldRects> = layout
            .fields
            .iter()
            .filter(|fr| fr.control.w > 0.0)
            .collect();
        for (index, pair) in visible.windows(2).enumerate() {
            let previous = pair[0];
            let next = pair[1];
            assert!(
                next.control.y > previous.control.y + previous.control.h,
                "控件行 {index} 与 {} 重叠",
                index + 1
            );
            assert!(
                next.label.y > previous.label.y + previous.label.h,
                "标签行 {index} 与 {} 重叠",
                index + 1
            );
        }
    }

    /// DEF-T07-E1-001：低高度下只布局可见行，隐藏行的零矩形不得进入卡片/按钮区。
    #[test]
    fn low_height_rows_do_not_overflow_card_or_overlap_buttons() {
        let form = default_form();
        // 150% DPI 下 720px 高窗口：9 行放不下，必须截断/滚动。
        let vp = viewport(720.0, 720.0);
        let layout = layout_scrolled(vp, &form, 1.5, 0);
        assert!(layout.shown_rows < form.fields.len(), "低高度应截断可见行");
        assert!(layout.max_scroll > 0, "应提供滚动余量");

        let full = layout_scrolled(vp, &form, 1.5, layout.max_scroll);
        let card = full.card;
        for fr in &full.fields {
            if fr.control.w <= 0.0 {
                continue;
            }
            assert!(
                fr.control.y + fr.control.h <= card.y + card.h + EPSILON,
                "字段行越过卡片底缘: {fr:?} card={card:?}"
            );
            for button in &full.buttons {
                assert!(
                    fr.control.y + fr.control.h <= button.y + EPSILON
                        || fr.control.y >= button.y + button.h + EPSILON,
                    "字段行与按钮重叠: {fr:?} button={button:?}"
                );
            }
        }
        // 滚到底后最后一行必须可见（可编辑）。
        let last = full.fields.last().expect("字段存在");
        assert!(last.control.w > 0.0, "滚动到底后最后一行必须可见");
    }

    #[test]
    fn every_rectangle_fits_at_minimum_typical_and_large_sizes() {
        let form = default_form();
        for (width, height) in [(800.0, 600.0), (1280.0, 800.0), (1920.0, 1080.0)] {
            let vp = viewport(width, height);
            let layout = layout_for(vp, &form);
            assert_layout_fits(vp, &layout);
        }
    }

    #[test]
    fn action_buttons_have_clickable_target_sizes() {
        let form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);

        assert_eq!(layout.button_ids, [BTN_OK, BTN_RESET_DEFAULTS, BTN_CANCEL]);
        for (id, rect) in layout.button_ids.iter().zip(&layout.buttons) {
            assert!(rect.w >= 80.0, "按钮 {id} 宽度不足: {rect:?}");
            assert!(rect.h >= 28.0, "按钮 {id} 高度不足: {rect:?}");
        }
    }

    #[test]
    fn extreme_font_values_keep_labels_and_controls_contained() {
        let config = Config {
            doc_font_size: 32.0,
            doc_font_family: DocFontFamily::Serif,
            ..Config::default()
        };
        let form = SettingsForm::from_config(&config);
        let vp = viewport(1280.0, 800.0);
        let layout = layout_for(vp, &form);
        assert_layout_fits(vp, &layout);

        let mut text = FakeText;
        for key in [Key::SettingsDocFontSize, Key::SettingsDocFontFamily] {
            let index = form
                .fields
                .iter()
                .position(|field| field.label == key)
                .expect("测试字段必须存在");
            let field = &form.fields[index];
            let rects = &layout.fields[index];
            assert!(
                text.width(t(field.label)) <= rects.label.w + EPSILON,
                "字段标签超出标签矩形: {key:?}"
            );
            assert!(
                text.width(&field_value_display(field)) <= rects.control.w + EPSILON,
                "字段值超出控件矩形: {key:?}"
            );
        }
    }

    /// 回归：英文长标签必须落在 320px 标签列上限内，且 760 宽卡片下控件列不被压缩。
    /// 最长标签为 `SettingsExportToc`（"Include Table of Contents in PDF Export"，
    /// FakeText 8px/char ≈ 312px）。语言在进程内固定，布局按当前语言取宽，
    /// 因此这里直接对英文词条与容量上限做断言，不依赖 zh-CN 布局。
    #[test]
    fn english_labels_fit_inside_label_column() {
        let form = default_form();
        let mut text = FakeText;
        let mut widest: Option<(Key, f32)> = None;
        for field in &form.fields {
            let en = translate(LOCALES, "en-US", field.label)
                .unwrap_or_else(|| panic!("缺少英文词条: {:?}", field.label));
            let w = text.width(en);
            if widest.map_or(true, |(_, max)| w >= max) {
                widest = Some((field.label, w));
            }
        }
        let (widest_key, widest_w) = widest.expect("表单至少有一个字段");

        assert_eq!(
            widest_key,
            Key::SettingsExportToc,
            "最长英文标签应覆盖「导出 PDF 时包含目录页」"
        );
        let label_cap = 320.0;
        assert!(
            widest_w <= label_cap + EPSILON,
            "最长英文标签 {widest_w}px 超出标签列上限 {label_cap}px（{widest_key:?}）"
        );

        // 760 宽（DIALOG_MAX_WIDTH）卡片 + 320 标签上限：label_w 可达上限，控件列仍充足。
        let (label_w, control_w) =
            label_and_control_widths(surface::DIALOG_MAX_WIDTH, 1.0, label_cap);
        assert!(
            label_w >= widest_w - EPSILON,
            "760 宽卡片下标签列 {label_w}px 不足以容纳最长英文标签 {widest_w}px"
        );
        assert!(
            control_w >= 350.0,
            "标签列变宽后控件列不得被压缩: {control_w}"
        );
    }

    /// zh-CN：按当前语言取宽，标签不越界、控件列可用，且不按英文宽度预留空白。
    #[test]
    fn zh_labels_fit_and_control_column_stays_usable() {
        let form = default_form();
        // 新增「正文行高」后 14 行在 800 高下会触发滚动；用足够高的视口验证全部行。
        let layout = layout_for(viewport(1280.0, 1000.0), &form);
        let mut text = FakeText;
        let mut widest_zh = 0.0f32;
        for (field, rects) in form.fields.iter().zip(&layout.fields) {
            assert!(rects.control.w > 0.0, "控件列必须有宽度: {:?}", field.label);
            let w = text.width(t(field.label));
            widest_zh = widest_zh.max(w);
            assert!(
                w <= rects.label.w + EPSILON,
                "zh 标签越界: {:?} {w}px > {}px",
                field.label,
                rects.label.w
            );
        }
        assert!(widest_zh < 320.0, "zh 最长标签不应达到英文标签上限");
        assert!(
            layout.card.w < surface::DIALOG_MAX_WIDTH,
            "zh 卡片不应按英文标签预留到最大宽度: {}",
            layout.card.w
        );
    }

    #[test]
    fn light_and_dark_modes_have_identical_geometry() {
        let light_config = Config {
            mode: ThemeMode::Light,
            ..Config::default()
        };
        let dark_config = Config {
            mode: ThemeMode::Dark,
            ..Config::default()
        };
        let light_form = SettingsForm::from_config(&light_config);
        let dark_form = SettingsForm::from_config(&dark_config);
        let vp = viewport(1280.0, 800.0);

        let light = layout_for(vp, &light_form);
        let dark = layout_for(vp, &dark_form);
        assert_eq!(rectangles(&light), rectangles(&dark));
        assert_eq!(light.button_ids, dark.button_ids);
    }

    fn focus_button(state: &mut SettingsState, layout: &SettingsLayout, id: u16) {
        state.focused_button = Some(
            layout
                .button_ids
                .iter()
                .position(|&candidate| candidate == id)
                .expect("测试按钮必须存在"),
        );
    }

    fn paint_for_test(
        theme: &crate::theme::Theme,
        scale: f32,
        form: &SettingsForm,
        state: &SettingsState,
        layout: &SettingsLayout,
    ) -> Frame {
        let vp = viewport(1280.0, 800.0);
        let mut frame = Frame::new(vp.w as u32, vp.h as u32, palette::surface_base(theme));
        let mut text = FakeText;
        paint(
            &mut frame,
            vp,
            scale,
            theme,
            form,
            state,
            layout,
            &buttons(),
            &mut text,
        );
        frame
    }

    fn top_edge_pixel(frame: &Frame, rect: Rect, offset: u32) -> [u8; 3] {
        let pixel = frame.get(
            (rect.x + rect.w * 0.5).round() as u32,
            rect.y.round() as u32 + offset,
        );
        [pixel[0], pixel[1], pixel[2]]
    }

    #[test]
    fn focused_field_and_secondary_use_shared_contrast_policy() {
        for theme in [
            crate::theme::Theme::light(),
            crate::theme::Theme::dark(),
            crate::theme::Theme::high_contrast(),
        ] {
            let form = default_form();
            let layout = layout_scrolled(viewport(1280.0, 800.0), &form, 1.0, 0);
            let popup = palette::surface_popup(&theme);

            let field_state = SettingsState::new(&form);
            let field = paint_for_test(&theme, 1.0, &form, &field_state, &layout);
            let field_rect = layout.fields[field_state.focused_field].control;
            let expected = modal::focus_ring_color(&theme, [popup[0], popup[1], popup[2]]);
            assert_eq!(
                top_edge_pixel(&field, field_rect, 1),
                expected,
                "字段焦点色必须共享模态策略: dark={}",
                theme.dark
            );

            let mut button_state = SettingsState::new(&form);
            focus_button(&mut button_state, &layout, BTN_CANCEL);
            let button_index = button_state.focused_button.expect("Cancel 焦点必须存在");
            let button_rect = layout.buttons[button_index];
            for hovered in [false, true] {
                button_state.hovered_button = hovered.then_some(button_index);
                let frame = paint_for_test(&theme, 1.0, &form, &button_state, &layout);
                let inner = if hovered { theme.hover } else { popup };
                let expected = modal::focus_ring_color(&theme, [inner[0], inner[1], inner[2]]);
                assert_eq!(
                    top_edge_pixel(&frame, button_rect, 1),
                    expected,
                    "Secondary 焦点色必须匹配实际底色: dark={} hovered={hovered}",
                    theme.dark
                );
            }
        }
    }

    #[test]
    fn field_and_button_focus_rings_share_dpi_thickness() {
        for theme in [
            crate::theme::Theme::light(),
            crate::theme::Theme::dark(),
            crate::theme::Theme::high_contrast(),
        ] {
            let form = default_form();
            let scale = 1.5;
            let layout = layout_scrolled(viewport(1280.0, 800.0), &form, scale, 0);
            let popup = palette::surface_popup(&theme);
            let popup_rgb = [popup[0], popup[1], popup[2]];

            let field_state = SettingsState::new(&form);
            let mut primary_state = SettingsState::new(&form);
            focus_button(&mut primary_state, &layout, BTN_OK);
            let primary_index = primary_state.focused_button.expect("OK 焦点必须存在");
            let mut secondary_state = SettingsState::new(&form);
            focus_button(&mut secondary_state, &layout, BTN_CANCEL);
            let secondary_index = secondary_state.focused_button.expect("Cancel 焦点必须存在");

            let cases = [
                (
                    field_state,
                    layout.fields[field_state.focused_field].control,
                    modal::focus_ring_color(&theme, popup_rgb),
                    popup,
                ),
                (
                    primary_state,
                    layout.buttons[primary_index],
                    theme.accent_text,
                    [theme.accent[0], theme.accent[1], theme.accent[2], 255],
                ),
                (
                    secondary_state,
                    layout.buttons[secondary_index],
                    modal::focus_ring_color(&theme, popup_rgb),
                    popup,
                ),
            ];
            for (state, rect, ring, inner) in cases {
                let frame = paint_for_test(&theme, scale, &form, &state, &layout);
                for offset in [1, 2] {
                    assert_eq!(
                        top_edge_pixel(&frame, rect, offset),
                        ring,
                        "150% DPI 焦点环必须为两个物理像素: dark={} offset={offset}",
                        theme.dark
                    );
                }
                assert_eq!(
                    top_edge_pixel(&frame, rect, 3),
                    [inner[0], inner[1], inner[2]],
                    "焦点环内侧必须恢复实际底色: dark={}",
                    theme.dark
                );
            }
        }
    }

    #[test]
    fn tab_moves_through_editable_fields_before_buttons() {
        let form = default_form();
        let editable = editable_indices(&form);
        let mut state = SettingsState::new(&form);
        assert_eq!(state.focused_field, editable[0]);

        for &expected in editable.iter().skip(1) {
            state.tab(&form, false);
            assert_eq!(state.focused_field, expected);
            assert_eq!(state.focused_button, None);
        }
        state.tab(&form, false);
        assert_eq!(state.focused_button, Some(BUTTON_TAB_ORDER[0]));
    }

    #[test]
    fn shift_tab_reverses_fields_and_action_buttons() {
        let form = default_form();
        let editable = editable_indices(&form);
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);

        // 首项再 Shift+Tab：线性不环形，位置保持不动。
        state.tab(&form, true);
        assert_eq!(state.focused_field, editable[0]);
        assert_eq!(state.focused_button, None);

        // 先走到末项（最后一个按钮 Cancel），再反向走完整条链。
        for _ in 0..(editable.len() + BUTTON_TAB_ORDER.len() - 1) {
            state.tab(&form, false);
        }
        let cancel = layout
            .button_ids
            .iter()
            .position(|&id| id == BTN_CANCEL)
            .expect("Cancel 按钮必须存在");
        assert_eq!(state.focused_button, Some(cancel));

        for expected_id in [BTN_RESET_DEFAULTS, BTN_OK] {
            state.tab(&form, true);
            let expected = layout
                .button_ids
                .iter()
                .position(|&id| id == expected_id)
                .expect("测试按钮必须存在");
            assert_eq!(state.focused_button, Some(expected));
        }
        for &expected in editable.iter().rev() {
            state.tab(&form, true);
            assert_eq!(state.focused_field, expected);
            assert_eq!(state.focused_button, None);
        }

        // 已在首项：Shift+Tab 停在原地，不回环到末项。
        let first = state.focused_field;
        state.tab(&form, true);
        assert_eq!(state.focused_field, first);
        assert_eq!(state.focused_button, None);
    }

    #[test]
    fn tab_order_also_includes_every_action_button() {
        let form = default_form();
        let editable = editable_indices(&form);
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let expected_stops = editable.len() + layout.buttons.len();
        let mut state = SettingsState::new(&form);
        let mut actual_stops = 1;

        for &expected in editable.iter().skip(1) {
            state.tab(&form, false);
            actual_stops += 1;
            assert_eq!(state.focused_field, expected);
            assert_eq!(state.focused_button, None);
        }
        for expected_id in [BTN_OK, BTN_RESET_DEFAULTS, BTN_CANCEL] {
            state.tab(&form, false);
            actual_stops += 1;
            let expected = layout
                .button_ids
                .iter()
                .position(|&id| id == expected_id)
                .expect("测试按钮必须存在");
            assert_eq!(state.focused_button, Some(expected));
        }
        assert_eq!(actual_stops, expected_stops);

        // 末项再 Tab：线性不环形，保持在最后一个按钮上。
        state.tab(&form, false);
        let cancel = layout
            .button_ids
            .iter()
            .position(|&id| id == BTN_CANCEL)
            .expect("Cancel 按钮必须存在");
        assert_eq!(state.focused_button, Some(cancel));
    }

    /// Tab 顺序数组：字段按视觉行序 → OK → Restore Defaults → Cancel，线性不跳不回环。
    #[test]
    fn tab_order_matches_linear_visual_reading_order() {
        #[derive(Debug, PartialEq, Eq)]
        enum Stop {
            Field(usize),
            Button(u16),
        }

        let form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let editable = editable_indices(&form);
        let mut state = SettingsState::new(&form);
        let mut order = vec![Stop::Field(state.focused_field)];
        for _ in 1..(editable.len() + BUTTON_TAB_ORDER.len()) {
            state.tab(&form, false);
            order.push(match state.focused_button {
                Some(i) => Stop::Button(layout.button_ids[i]),
                None => Stop::Field(state.focused_field),
            });
        }

        let mut expected: Vec<Stop> = editable.into_iter().map(Stop::Field).collect();
        expected.extend([
            Stop::Button(BTN_OK),
            Stop::Button(BTN_RESET_DEFAULTS),
            Stop::Button(BTN_CANCEL),
        ]);
        assert_eq!(order, expected, "Tab 顺序必须是可预期的线性阅读顺序");
    }

    /// Esc 分级：弹层打开时第一次 Esc 只关弹层，第二次才关整个设置模态。
    #[test]
    fn escape_closes_font_picker_before_settings_modal() {
        let mut form = SettingsForm::from_config_with_families(
            &Config::default(),
            &[("Arial".to_string(), false)],
        );
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        form.open_font_picker();

        assert_eq!(
            state.on_key(&InputKey::Escape, Mods::default(), &mut form, &layout),
            None,
            "弹层打开时 Esc 不直接关闭模态"
        );
        assert!(form.font_picker.is_none(), "第一次 Esc 只关闭字体弹层");
        assert_eq!(
            state.on_key(&InputKey::Escape, Mods::default(), &mut form, &layout),
            Some(BTN_CANCEL),
            "第二次 Esc 才以取消关闭整个设置模态"
        );
    }

    /// 源码纯文本行开关：绑定 Config.source_plain_lines；Space/Enter 翻转并即时反映到 apply 结果。
    #[test]
    fn source_plain_lines_toggle_binds_and_writes_back_config() {
        let config = Config::default();
        assert!(
            config.source_plain_lines,
            "默认开启纯文本行视图（空行可见）"
        );

        let mut form = SettingsForm::from_config(&config);
        let idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsSourcePlainLines)
            .expect("源码纯文本行开关必须存在");
        assert!(matches!(form.fields[idx].value, FieldValue::Toggle(true)));
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        state.focused_field = idx;
        state.focused_button = None;

        let space = InputKey::Text(" ".to_string());
        assert_eq!(
            state.on_key(&space, Mods::default(), &mut form, &layout),
            None
        );
        assert!(
            !form.apply(&config).source_plain_lines,
            "Space 必须写入关闭"
        );

        assert_eq!(
            state.on_key(&InputKey::Enter, Mods::default(), &mut form, &layout),
            None,
            "字段上的 Enter 与 Space 等价"
        );
        assert!(form.apply(&config).source_plain_lines, "Enter 必须写回开启");

        form.fields[idx].value = FieldValue::Toggle(false);
        assert!(
            form.reset_defaults().apply(&config).source_plain_lines,
            "恢复默认必须回到开启"
        );
    }

    /// Space / Enter 在字体字段上打开候选弹层（不是一次循环）。
    #[test]
    fn space_and_enter_open_font_picker() {
        for key in [InputKey::Text(" ".to_string()), InputKey::Enter] {
            let mut form = SettingsForm::from_config_with_families(
                &Config::default(),
                &[("Arial".to_string(), false)],
            );
            let layout = layout_for(viewport(1280.0, 800.0), &form);
            let mut state = SettingsState::new(&form);
            state.focused_field = font_field_index(&form);
            state.focused_button = None;

            assert_eq!(
                state.on_key(&key, Mods::default(), &mut form, &layout),
                None
            );
            assert!(form.font_picker.is_some(), "Space/Enter 必须打开字体弹层");
        }
    }

    /// 数值项：方向键微调（既有实现），左右与上下都按步长增减并夹取范围。
    #[test]
    fn arrow_keys_adjust_number_fields() {
        let mut form = SettingsForm::from_config(&Config::default());
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        let idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsDocFontSize)
            .expect("正文字号字段必须存在");
        state.focused_field = idx;
        state.focused_button = None;

        let number = |form: &SettingsForm| match form.fields[idx].value {
            FieldValue::Number(v) => v,
            _ => panic!("字号字段必须是数值"),
        };
        let start = number(&form);

        state.on_key(&InputKey::Right, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), start + 1.0, "Right 增加一个步长");
        state.on_key(&InputKey::Left, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), start, "Left 回落一个步长");
        state.on_key(&InputKey::Down, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), start + 1.0, "Down 增加一个步长");
        state.on_key(&InputKey::Up, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), start, "Up 减少一个步长");

        form.fields[idx].value = FieldValue::Number(32.0);
        state.on_key(&InputKey::Right, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), 32.0, "方向键不得越过上限");
        form.fields[idx].value = FieldValue::Number(10.0);
        state.on_key(&InputKey::Left, Mods::default(), &mut form, &layout);
        assert_eq!(number(&form), 10.0, "方向键不得越过下限");
    }

    #[test]
    fn enter_activates_focused_ok_button() {
        let mut form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        focus_button(&mut state, &layout, BTN_OK);

        assert_eq!(
            state.on_key(&InputKey::Enter, Mods::default(), &mut form, &layout),
            Some(BTN_OK)
        );
    }

    #[test]
    fn enter_activates_focused_cancel_button() {
        let mut form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        focus_button(&mut state, &layout, BTN_CANCEL);

        assert_eq!(
            state.on_key(&InputKey::Enter, Mods::default(), &mut form, &layout),
            Some(BTN_CANCEL)
        );
    }

    #[test]
    fn space_activates_focused_button() {
        let mut form = default_form();
        let layout = layout_for(viewport(1280.0, 800.0), &form);
        let mut state = SettingsState::new(&form);
        let space = InputKey::Text(" ".into());

        for id in [BTN_OK, BTN_CANCEL, BTN_RESET_DEFAULTS] {
            focus_button(&mut state, &layout, id);
            assert_eq!(
                state.on_key(&space, Mods::default(), &mut form, &layout),
                Some(id)
            );
        }
    }

    /// 等宽假度量：每字符固定宽度，便于把"字符宽度"作为纯函数入参验证。
    fn equal_width(char_w: f32) -> impl Fn(&str) -> f32 {
        move |s: &str| s.chars().count() as f32 * char_w
    }

    #[test]
    fn elide_keeps_text_when_it_fits() {
        assert_eq!(
            elide_with_ellipsis("abcde", 50.0, equal_width(10.0)),
            "abcde"
        );
    }

    #[test]
    fn elide_drops_last_char_when_one_char_too_wide() {
        // 全文 60 > 59：5 字符 + … = 60 仍超，故只保留 4 字符。
        assert_eq!(
            elide_with_ellipsis("abcdef", 59.0, equal_width(10.0)),
            "abcd…"
        );
    }

    #[test]
    fn elide_is_empty_when_even_ellipsis_does_not_fit() {
        assert_eq!(elide_with_ellipsis("abcdef", 9.0, equal_width(10.0)), "");
    }

    fn geom_form(w: u32, h: u32, x: i32, y: i32) -> SettingsForm {
        let config = Config {
            window: Some(crate::theme::WindowGeom {
                width: w,
                height: h,
                x,
                y,
            }),
            ..Config::default()
        };
        SettingsForm::from_config(&config)
    }

    #[test]
    fn geom_value_text_stays_left_of_clear_button() {
        for (w, h, x, y) in [(2560u32, 1440u32, -1920i32, -200i32), (1681, 864, 8, 8)] {
            let form = geom_form(w, h, x, y);
            let layout = layout_for(viewport(1280.0, 800.0), &form);
            let value_rect = layout
                .window_geom_value
                .expect("窗口几何行必须有值文本矩形");
            let clear = layout
                .window_geom_clear
                .expect("窗口几何行必须有清除按钮矩形");

            // 可用宽度必须整体落在按钮左侧（含间隔）。
            assert!(
                value_rect.x + value_rect.w <= clear.x + EPSILON,
                "值文本矩形越过清除按钮: {value_rect:?} clear={clear:?}"
            );

            // 按生产同一截断函数 + 等宽度量验证绘制右边界。
            let full = format!("{} × {}  (x={}, y={})", w, h, x, y);
            let fitted = elide_with_ellipsis(&full, value_rect.w, equal_width(8.0));
            let right = value_rect.x + 8.0 * fitted.chars().count() as f32;
            assert!(
                right <= clear.x + EPSILON,
                "值文本 {fitted:?} 右边界 {right} 越过清除按钮左边界 {}",
                clear.x
            );
        }
    }

    /// DEF-T07-002：几何字段参与 apply；清除/恢复默认后的 None 必须覆盖旧值。
    #[test]
    fn geometry_field_participates_in_apply_and_can_be_cleared() {
        let config = Config {
            window: Some(crate::theme::WindowGeom {
                width: 900,
                height: 700,
                x: -40,
                y: 30,
            }),
            ..Config::default()
        };
        let mut form = SettingsForm::from_config(&config);
        assert_eq!(
            form.apply(&config).window,
            config.window,
            "未改动时几何原样保留"
        );

        // 模拟「清除」：值变 None，OK 后必须移除 window。
        let geom_idx = form
            .fields
            .iter()
            .position(|f| matches!(f.kind, FieldKind::WindowGeom))
            .expect("几何字段存在");
        form.fields[geom_idx].value = FieldValue::Geom(None);
        assert_eq!(
            form.apply(&config).window,
            None,
            "清除后 apply 不得复活旧几何"
        );

        // 模拟「恢复默认」：默认 Config 无几何记录。
        let defaults = SettingsForm::from_config(&Config::default());
        assert_eq!(defaults.apply(&config).window, None);
    }

    /// 版心档位：五档循环；apply 写回 Config，自定义像素值夹取 4..=200。
    #[test]
    fn doc_margin_field_cycles_and_applies() {
        let config = Config::default();
        let mut form = SettingsForm::from_config(&config);
        let idx = form
            .fields
            .iter()
            .position(|f| matches!(f.kind, FieldKind::DocMargin))
            .expect("版心字段存在");
        assert_eq!(
            field_value_display(&form.fields[idx]),
            t(Key::SettingsMarginStandard)
        );

        // 循环顺序：标准 → 宽松 → 全宽 → 自定义 → 紧凑。
        for want in [
            DocMargin::Relaxed,
            DocMargin::Full,
            DocMargin::Custom,
            DocMargin::Compact,
        ] {
            form.cycle_doc_margin(1);
            assert!(matches!(
                form.fields[idx].value,
                FieldValue::DocMargin(m) if m == want
            ));
        }
        let out = form.apply(&config);
        assert_eq!(out.doc_margin, DocMargin::Compact);

        // 自定义像素字段：越界值在 apply 时夹取。
        let px_idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsDocMarginPx)
            .expect("自定义版心边距字段存在");
        form.fields[px_idx].value = FieldValue::Number(500.0);
        assert_eq!(form.apply(&config).doc_margin_px, 200.0);
        form.fields[px_idx].value = FieldValue::Number(0.0);
        assert_eq!(form.apply(&config).doc_margin_px, 4.0);
        form.fields[px_idx].value = FieldValue::Number(48.0);
        assert_eq!(form.apply(&config).doc_margin_px, 48.0);
    }

    /// PDF 页边距字段与配置/PDF 共用 5–50mm：UI 不提供会被排版静默修正的值。
    #[test]
    fn export_margin_field_range_matches_pdf_interval() {
        let config = Config::default();
        let mut form = SettingsForm::from_config(&config);
        let idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsExportMarginMm)
            .expect("PDF 页边距字段存在");
        assert!(
            matches!(&form.fields[idx].kind, FieldKind::Number(r)
                if r.min == 5.0 && r.max == 50.0),
            "页边距可选范围必须与 PDF 排版一致（5–50mm）"
        );
        form.fields[idx].value = FieldValue::Number(0.0);
        assert_eq!(form.apply(&config).export_margin_mm, 5.0);
        form.fields[idx].value = FieldValue::Number(80.0);
        assert_eq!(form.apply(&config).export_margin_mm, 50.0);
        form.fields[idx].value = FieldValue::Number(20.0);
        assert_eq!(form.apply(&config).export_margin_mm, 20.0);
    }

    /// 正文行高：设置表单可编辑 10..=96，apply 时按字号夹到 [字号, 3×字号]。
    #[test]
    fn doc_line_height_field_applies_clamped_to_font_size() {
        let config = Config::default();
        let mut form = SettingsForm::from_config(&config);
        let idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsDocLineHeight)
            .expect("正文行高字段存在");
        assert!(
            matches!(&form.fields[idx].kind, FieldKind::Number(r)
                if r.min == 10.0 && r.max == 96.0 && r.step == 1.0 && r.integers_only),
            "行高字段应为整数步进 10..=96"
        );

        // 默认 16 字号：低位夹到 16、高位夹到 48。
        form.fields[idx].value = FieldValue::Number(5.0);
        assert_eq!(form.apply(&config).doc_line_height, 16.0);
        form.fields[idx].value = FieldValue::Number(96.0);
        assert_eq!(form.apply(&config).doc_line_height, 48.0);
        form.fields[idx].value = FieldValue::Number(24.0);
        assert_eq!(form.apply(&config).doc_line_height, 24.0);

        // 字号变大后下限跟随字号；字号先于行高写入 out。
        let font_idx = form
            .fields
            .iter()
            .position(|f| f.label == Key::SettingsDocFontSize)
            .expect("正文字号字段存在");
        form.fields[font_idx].value = FieldValue::Number(24.0);
        form.fields[idx].value = FieldValue::Number(10.0);
        assert_eq!(form.apply(&config).doc_line_height, 24.0);

        // 未改动时保留配置原值（默认 22）。
        assert_eq!(
            SettingsForm::from_config(&Config::default())
                .apply(&config)
                .doc_line_height,
            22.0
        );
    }

    /// 界面语言：三档循环；apply 写回 Config（会话内不热切换，重启后生效）。
    #[test]
    fn ui_language_field_cycles_and_applies() {
        let config = Config::default();
        let mut form = SettingsForm::from_config(&config);
        let idx = form
            .fields
            .iter()
            .position(|f| matches!(f.kind, FieldKind::UiLanguage))
            .expect("界面语言字段存在");
        assert_eq!(
            field_value_display(&form.fields[idx]),
            t(Key::SettingsLangAuto)
        );

        // 循环顺序：自动 → 中文 → English → 自动。
        let mut state = SettingsState::new(&form);
        state.focused_field = idx;
        state.focused_button = None;
        for (want, display) in [
            (UiLanguage::ZhCn, t(Key::SettingsLangZhCn)),
            (UiLanguage::EnUs, t(Key::SettingsLangEnUs)),
            (UiLanguage::Auto, t(Key::SettingsLangAuto)),
        ] {
            state.toggle_field(&mut form);
            assert!(matches!(
                form.fields[idx].value,
                FieldValue::UiLanguage(l) if l == want
            ));
            assert_eq!(field_value_display(&form.fields[idx]), display);
        }

        form.fields[idx].value = FieldValue::UiLanguage(UiLanguage::EnUs);
        assert_eq!(form.apply(&config).ui_language, UiLanguage::EnUs);
        // 恢复默认：回到自动跟随系统。
        assert_eq!(
            form.reset_defaults().apply(&config).ui_language,
            UiLanguage::Auto
        );
    }

    fn font_field_index(form: &SettingsForm) -> usize {
        form.fields
            .iter()
            .position(|f| matches!(f.kind, FieldKind::FontFamily))
            .expect("字体字段存在")
    }

    /// 自由字族：可选任意已安装族；apply 写入 `doc_font_face`，切回预置则清空。
    #[test]
    fn font_field_cycles_installed_families_and_applies_choice() {
        let config = Config {
            doc_font_family: DocFontFamily::Serif,
            ..Config::default()
        };
        // 含中文族应排在其它族之前。
        let installed = vec![
            ("Arial".to_string(), false),
            ("Consolas".to_string(), false),
            ("SimSun".to_string(), true),
        ];
        let mut form = SettingsForm::from_config_with_families(&config, &installed);
        let cjk_pos = form
            .font_options
            .iter()
            .position(|o| matches!(o, FontSelection::Installed { name, .. } if name == "SimSun"))
            .expect("SimSun 应可选");
        let latin_pos = form
            .font_options
            .iter()
            .position(|o| matches!(o, FontSelection::Installed { name, .. } if name == "Arial"))
            .expect("Arial 应可选");
        assert!(cjk_pos < latin_pos, "含中文字族应排在其它族之前");

        let target = FontSelection::Installed {
            name: "SimSun".to_string(),
            cjk: true,
        };
        let mut steps = 0;
        while form.font_selection() != Some(&target) {
            form.cycle_font(1);
            steps += 1;
            assert!(
                steps <= form.font_options.len(),
                "循环切换应能在列表长度内到达任意字族"
            );
        }
        let out = form.apply(&config);
        assert_eq!(out.doc_font_face.as_deref(), Some("SimSun"));
        assert_eq!(out.doc_font_family, DocFontFamily::Serif, "预置档位保留");

        // 切回预置：显式族名必须清空，避免预置被覆盖。
        let idx = font_field_index(&form);
        form.fields[idx].value = FieldValue::FontFamily(FontSelection::Preset(DocFontFamily::Sans));
        let out = form.apply(&config);
        assert_eq!(out.doc_font_face, None);
        assert_eq!(out.doc_font_family, DocFontFamily::Sans);
        assert_eq!(font_field_index(&form), idx);
    }

    /// 字体弹层：输入即筛选、Enter 写回；无匹配时保持原值；空格/点击打开的是弹层而非循环。
    #[test]
    fn font_picker_filters_and_applies() {
        let installed = vec![
            ("Consolas".to_string(), false),
            ("Cascadia Code".to_string(), false),
            ("SimSun".to_string(), true),
        ];
        let config = Config::default();
        let mut form = SettingsForm::from_config_with_families(&config, &installed);

        // 空格/点击进入的是可搜索弹层，而不是一次循环。
        let idx = font_field_index(&form);
        let mut state = SettingsState::new(&form);
        state.focused_field = idx;
        state.focused_button = None;
        state.toggle_field(&mut form);
        assert!(form.font_picker.is_some(), "字体字段应打开候选弹层");

        form.font_query_push("sim");
        let hit = form.font_picker.as_ref().unwrap().hits.clone();
        assert_eq!(hit.len(), 1, "查询应过滤到唯一候选");
        assert!(matches!(
            &form.font_options[hit[0]],
            FontSelection::Installed { name, .. } if name == "SimSun"
        ));

        form.apply_font_picker();
        assert!(form.font_picker.is_none(), "Enter 后弹层关闭");
        assert_eq!(form.apply(&config).doc_font_face.as_deref(), Some("SimSun"));

        // 无匹配：Enter 不改变已选值。
        form.open_font_picker();
        form.font_query_push("no-such-font");
        assert!(form.font_picker.as_ref().unwrap().hits.is_empty());
        form.apply_font_picker();
        assert_eq!(form.apply(&config).doc_font_face.as_deref(), Some("SimSun"));
    }

    /// 弹层键盘移动：越界循环，且选中项始终留在可视窗口内。
    #[test]
    fn font_picker_move_wraps_and_keeps_selection_visible() {
        let installed: Vec<(String, bool)> =
            (0..20).map(|i| (format!("Font{i:02}"), false)).collect();
        let mut form = SettingsForm::from_config_with_families(&Config::default(), &installed);
        form.open_font_picker();
        form.font_picker_move(-1); // 从 0 往上越界 → 末项
        let p = form.font_picker.as_ref().unwrap();
        assert_eq!(p.sel, p.hits.len() - 1);
        assert!(p.top + FONT_PICKER_MAX_ROWS > p.sel, "末项必须可见");
        form.font_picker_move(1);
        assert_eq!(
            form.font_picker.as_ref().unwrap().sel,
            0,
            "再下一项回到首项"
        );
    }

    /// 大列表首帧预算：220 个已安装字族下，构造表单 + 打开弹层 + 首次布局。
    /// 口径：使用 `FakeText` 的度量接缝，覆盖真实热点——220 条候选表构建、
    /// 打开弹层后的过滤，以及首帧可见窗口（8 行）的布局。
    ///
    /// 诚实标注：本测试**不含整帧像素光栅化**（遮罩/卡片/阴影的软件填充）。
    /// 实测（同一机器）：本路径 release 96µs / debug 360µs；
    /// 若把 `Frame::new` + `paint` 也计入，release 整帧约 13.8ms，
    /// 开销主要来自 1280×800 遮罩与卡片填充，与字族数量无关。
    /// 本测试锁定的正是「200+ 字族」这条路径，debug 与 release 均按 16ms 断言。
    #[test]
    fn font_picker_220_families_first_frame_within_budget() {
        let installed: Vec<(String, bool)> = (0..220)
            .map(|i| (format!("Family {i:03}"), i % 3 == 0))
            .collect();

        let started = Instant::now();
        let mut form = SettingsForm::from_config_with_families(&Config::default(), &installed);
        form.open_font_picker();
        let vp = viewport(1280.0, 800.0);
        let buttons = buttons();
        let mut text = FakeText;
        let layout = layout(vp, 1.0, &form, &mut text, &buttons, 0);
        let elapsed = started.elapsed();

        assert!(
            form.font_options.len() >= 220,
            "候选表必须包含 220 个字族: {}",
            form.font_options.len()
        );
        assert_eq!(
            form.font_picker.as_ref().map(|p| p.hits.len()),
            Some(form.font_options.len()),
            "空查询必须命中全部候选"
        );
        assert!(
            font_picker_geom(&layout, &form).is_some(),
            "首帧必须给出弹层几何"
        );
        let budget = std::time::Duration::from_millis(16);
        eprintln!(
            "font picker 220 families first frame (list+layout): {elapsed:?} \
             (budget {budget:?}, debug={})",
            cfg!(debug_assertions)
        );
        assert!(
            elapsed < budget,
            "220 字族首帧超出预算: {elapsed:?} >= {budget:?}"
        );
    }

    /// 缺中文提示：仅具体西文字族触发，并排在该字段下方；预置/含中文族不触发。
    #[test]
    fn font_missing_cjk_hint_only_for_latin_installed_family() {
        let installed = vec![
            ("Consolas".to_string(), false),
            ("SimSun".to_string(), true),
        ];
        let vp = viewport(1280.0, 800.0);

        let latin = Config {
            doc_font_face: Some("Consolas".to_string()),
            ..Config::default()
        };
        let form = SettingsForm::from_config_with_families(&latin, &installed);
        assert!(form.font_missing_cjk(), "西文字族应提示缺中文");
        let layout = layout_for(vp, &form);
        let hint = layout.font_hint.expect("缺中文时必须给出提示行");
        let idx = font_field_index(&form);
        assert!(
            hint.y >= layout.fields[idx].control.y + layout.fields[idx].control.h,
            "提示行必须在字体字段下方"
        );
        if let Some(next) = layout.fields.get(idx + 1).filter(|fr| fr.control.w > 0.0) {
            assert!(
                hint.y + hint.h <= next.control.y + EPSILON,
                "提示行不得与下一字段重叠: {hint:?} next={next:?}"
            );
        }

        let cjk = Config {
            doc_font_face: Some("SimSun".to_string()),
            ..Config::default()
        };
        let form = SettingsForm::from_config_with_families(&cjk, &installed);
        assert!(!form.font_missing_cjk());
        assert!(layout_for(vp, &form).font_hint.is_none());

        let preset = SettingsForm::from_config(&Config::default());
        assert!(!preset.font_missing_cjk());
        assert!(layout_for(vp, &preset).font_hint.is_none());
    }

    /// 配置里的字族已被卸载：仍显示并保留在列表中，提示缺中文但不阻塞选择。
    #[test]
    fn configured_face_missing_from_system_stays_selectable() {
        let cfg = Config {
            doc_font_face: Some("Ghost Font".to_string()),
            ..Config::default()
        };
        let form = SettingsForm::from_config_with_families(&cfg, &[]);
        assert_eq!(
            form.font_selection(),
            Some(&FontSelection::Installed {
                name: "Ghost Font".to_string(),
                cjk: false
            })
        );
        assert!(form
            .font_options
            .iter()
            .any(|o| matches!(o, FontSelection::Installed { name, .. } if name == "Ghost Font")));
        assert!(form.font_missing_cjk());
        let out = form.apply(&cfg);
        assert_eq!(out.doc_font_face.as_deref(), Some("Ghost Font"));
    }
}
