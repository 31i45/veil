//! 设置模态交互：焦点/滚动状态、Tab 顺序、命中与键盘/点击处理。

use crate::geometry::Rect;
use crate::input::Key as InputKey;
use crate::theme::{ThemeMode, UiLanguage};

use super::layout::{SettingsLayout, BUTTON_TAB_ORDER};
use super::model::{font_picker_geom, FieldKind, FieldValue, SettingsForm, FONT_PICKER_MAX_ROWS};

/// 设置模态交互状态：焦点字段（Tab 切）+ 悬停（按钮/控件）+ 清除按钮悬停。
#[derive(Clone, Copy, Debug)]
pub(crate) struct SettingsState {
    pub(crate) focused_field: usize,
    pub(crate) focused_button: Option<usize>,
    pub(crate) hovered_button: Option<usize>,
    pub(crate) hovered_clear: bool,
    /// 低高度/窄窗口下的字段滚动首行（DEF-T07-E1-001）。
    pub(crate) scroll_rows: usize,
}

impl SettingsState {
    pub(crate) fn new(form: &SettingsForm) -> Self {
        // 初始焦点落在第一个非只读字段上；没有则落在第一个按钮。
        let first_editable = form.fields.iter().position(|f| !f.read_only);
        Self {
            focused_field: first_editable.unwrap_or(0),
            focused_button: first_editable.is_none().then_some(BUTTON_TAB_ORDER[0]),
            hovered_button: None,
            hovered_clear: false,
            scroll_rows: 0,
        }
    }

    /// 滚轮/键盘滚动字段区：`delta` > 0 表示向上（朝首行）。
    /// 由 shell 在设置模态打开时调用，不触碰正文滚动。
    pub(crate) fn scroll(&mut self, delta: i32, max_scroll: usize) {
        let next = (self.scroll_rows as i32 + delta).clamp(0, max_scroll as i32);
        self.scroll_rows = next as usize;
    }

    /// 保证键盘焦点行落在可视区：焦点在窗口外时把可视区滚到包含它。
    pub(crate) fn reveal_focused(&mut self, scroll: usize, shown_rows: usize) {
        if self.focused_button.is_some() || shown_rows == 0 {
            return;
        }
        if self.focused_field < scroll {
            self.scroll_rows = self.focused_field;
        } else if self.focused_field >= scroll + shown_rows {
            self.scroll_rows = self.focused_field + 1 - shown_rows;
        }
    }

    /// Tab 顺序：非只读字段（按视觉行序）→ OK → Restore Defaults → Cancel；
    /// Shift+Tab 反向。线性不环形：首项再 Shift+Tab / 末项再 Tab 原地不动，
    /// 避免键盘用户在面板里「绕圈」丢失当前位置。
    pub(crate) fn tab(&mut self, form: &SettingsForm, shift: bool) {
        let non_readonly: Vec<usize> = form
            .fields
            .iter()
            .enumerate()
            .filter(|(_, f)| !f.read_only)
            .map(|(i, _)| i)
            .collect();
        let total = non_readonly.len() + BUTTON_TAB_ORDER.len();
        if total == 0 {
            return;
        }
        let cur_pos = match self.focused_button {
            Some(button) => {
                non_readonly.len()
                    + BUTTON_TAB_ORDER
                        .iter()
                        .position(|&index| index == button)
                        .unwrap_or(0)
            }
            None => non_readonly
                .iter()
                .position(|&i| i == self.focused_field)
                .unwrap_or(0),
        };
        let next = if shift {
            cur_pos.saturating_sub(1)
        } else {
            (cur_pos + 1).min(total - 1)
        };
        if next < non_readonly.len() {
            self.focused_field = non_readonly[next];
            self.focused_button = None;
        } else {
            self.focused_button = Some(BUTTON_TAB_ORDER[next - non_readonly.len()]);
        }
    }

    /// 字段值切换：toggle / radio / dropdown 点击或空格键触发。
    pub(crate) fn toggle_field(&mut self, form: &mut SettingsForm) {
        if self.focused_button.is_some() {
            return;
        }
        // 字体字段：打开可搜索的候选弹层（←/→ 仍保留为快速微调）。
        if matches!(
            form.fields.get(self.focused_field).map(|f| &f.kind),
            Some(FieldKind::FontFamily)
        ) {
            form.open_font_picker();
            return;
        }
        if matches!(
            form.fields.get(self.focused_field).map(|f| &f.kind),
            Some(FieldKind::DocMargin)
        ) {
            form.cycle_doc_margin(1);
            return;
        }
        let Some(f) = form.fields.get_mut(self.focused_field) else {
            return;
        };
        if f.read_only {
            return;
        }
        match (&f.kind, &mut f.value) {
            (FieldKind::Toggle, FieldValue::Toggle(b)) => *b = !*b,
            (FieldKind::FocusDim, FieldValue::Number(v)) => {
                // 闭集三档循环：28% → 40% → 48% → 28%（契约 §十二）。
                *v = match *v as u8 {
                    28 => 40.0,
                    40 => 48.0,
                    _ => 28.0,
                };
            }
            (FieldKind::ThemeMode, FieldValue::ThemeMode(m)) => {
                *m = match *m {
                    ThemeMode::System => ThemeMode::Light,
                    ThemeMode::Light => ThemeMode::Dark,
                    ThemeMode::Dark => ThemeMode::System,
                };
            }
            (FieldKind::UiLanguage, FieldValue::UiLanguage(l)) => {
                *l = match *l {
                    UiLanguage::Auto => UiLanguage::ZhCn,
                    UiLanguage::ZhCn => UiLanguage::EnUs,
                    UiLanguage::EnUs => UiLanguage::Auto,
                };
            }
            (FieldKind::Number(range), FieldValue::Number(v)) => {
                let step = range.step;
                if range.integers_only {
                    let cur = (*v as i32) as f32;
                    let next = cur + step;
                    *v = if next <= range.max { next } else { range.min };
                } else {
                    let next = *v + step;
                    *v = if next <= range.max { next } else { range.min };
                }
            }
            _ => {}
        }
    }

    /// 数字输入框按键（用于数字输入的 +/- 调整）。
    pub(crate) fn adjust_number(&mut self, form: &mut SettingsForm, delta: f32) {
        if self.focused_button.is_some() {
            return;
        }
        let Some(f) = form.fields.get_mut(self.focused_field) else {
            return;
        };
        if f.read_only {
            return;
        }
        let FieldKind::Number(range) = &f.kind else {
            return;
        };
        if let FieldValue::Number(v) = &mut f.value {
            let raw = if range.integers_only {
                *v as i32
            } else {
                *v as i32
            };
            let step = range.step;
            let nudge = (delta as i32 * step as i32) as f32;
            *v = (*v + nudge).clamp(range.min, range.max);
            if range.integers_only {
                *v = *v as i32 as f32;
            }
            // tab_width 只允许 2 或 4
            if range.min == 2.0 && range.max == 4.0 && range.integers_only {
                let n = *v as u8;
                *v = if n == 2 || n == 4 { n as f32 } else { 4.0 };
            }
            _ = raw;
        }
    }

    /// 点击处理：返回被激活的按钮 id，或 None（切换了字段但没点击按钮）。
    pub(crate) fn on_click(
        &mut self,
        mouse: (f32, f32),
        layout: &SettingsLayout,
        form: &mut SettingsForm,
    ) -> Option<u16> {
        // 字体弹层优先：点候选即选中关闭；点其它位置则先关闭弹层再按常规路由。
        if form.font_picker.is_some() {
            if let Some(g) = font_picker_geom(layout, form) {
                if hit(mouse, &g.rect) {
                    let row = ((mouse.1 - g.rect.y) / g.row_h).floor().max(0.0) as usize;
                    let row = row.min(g.rows.saturating_sub(1));
                    let top = form.font_picker.as_ref().map_or(0, |p| p.top);
                    form.pick_font_hit(top + row);
                    return None;
                }
            }
            form.close_font_picker();
        }
        // 先检按钮
        for (i, r) in layout.buttons.iter().enumerate() {
            if hit(mouse, r) {
                return layout.button_ids.get(i).copied();
            }
        }
        // 清除窗口几何
        if let Some(r) = layout.window_geom_clear {
            if hit(mouse, &r) {
                if let Some(f) = form
                    .fields
                    .iter_mut()
                    .find(|f| matches!(f.kind, FieldKind::WindowGeom))
                {
                    f.value = FieldValue::Geom(None);
                }
                return None;
            }
        }
        // 检字段矩形（切换焦点 + 触发值变更）
        for (i, r) in layout.fields.iter().enumerate() {
            if hit(mouse, &r.control) || hit(mouse, &r.label) {
                if form.fields.get(i).map_or(true, |f| f.read_only) {
                    // 只读字段：只切焦点不改变值
                    if !form.fields[i].read_only {
                        // 不应到达这里，但防御性处理
                    }
                } else {
                    self.focused_field = i;
                    self.focused_button = None;
                    self.toggle_field(form);
                }
                return None;
            }
        }
        None
    }

    /// 键盘处理：返回被激活的按钮 id（Enter/Escape 立即返回按钮 id），
    /// 或 None（只是导航/值变更）。
    pub(crate) fn on_key(
        &mut self,
        key: &InputKey,
        mods: crate::input::Mods,
        form: &mut SettingsForm,
        layout: &SettingsLayout,
    ) -> Option<u16> {
        let shift = mods.shift;
        // 字体弹层打开时独占键盘：输入即筛选，↑↓ 选择，Enter 确认，Esc 取消。
        if form.font_picker.is_some() {
            match key {
                InputKey::Escape => form.close_font_picker(),
                InputKey::Up => form.font_picker_move(-1),
                InputKey::Down => form.font_picker_move(1),
                InputKey::PageUp => form.font_picker_move(-(FONT_PICKER_MAX_ROWS as i32)),
                InputKey::PageDown => form.font_picker_move(FONT_PICKER_MAX_ROWS as i32),
                InputKey::Enter => form.apply_font_picker(),
                InputKey::Backspace => form.font_query_pop(),
                InputKey::Text(t) => form.font_query_push(t),
                _ => {}
            }
            return None;
        }
        match key {
            InputKey::Escape => {
                // 返回最后一个按钮 id（通常是 Cancel）
                layout.button_ids.last().copied()
            }
            InputKey::Enter => {
                // 字段上 Enter 与 Space 等价：打开字体弹层 / 切换主题、语言、开关。
                // 只有焦点落在按钮上时才作为「按下按钮」返回 id。
                match self.focused_button {
                    Some(i) => layout.button_ids.get(i).copied(),
                    None => {
                        self.toggle_field(form);
                        None
                    }
                }
            }
            InputKey::Tab => {
                self.tab(form, shift);
                None
            }
            InputKey::Up => {
                self.adjust_number(form, -1.0);
                None
            }
            InputKey::Down => {
                self.adjust_number(form, 1.0);
                None
            }
            InputKey::Left
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::FontFamily)) =>
            {
                form.cycle_font(-1);
                None
            }
            InputKey::Right
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::FontFamily)) =>
            {
                form.cycle_font(1);
                None
            }
            InputKey::Left
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::Number(_))) =>
            {
                self.adjust_number(form, -1.0);
                None
            }
            InputKey::Right
                if form
                    .fields
                    .get(self.focused_field)
                    .map_or(false, |f| matches!(f.kind, FieldKind::Number(_))) =>
            {
                self.adjust_number(form, 1.0);
                None
            }
            InputKey::Text(t) if t == " " => {
                if let Some(i) = self.focused_button {
                    layout.button_ids.get(i).copied()
                } else {
                    self.toggle_field(form);
                    None
                }
            }
            _ => None,
        }
    }
}

fn hit(mouse: (f32, f32), r: &Rect) -> bool {
    let (x, y) = mouse;
    r.w > 0.0 && r.h > 0.0 && x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}
