//! 设置表单模型：字段规格、当前值、字体候选与表单构造/回写。

use crate::geometry::Rect;
use crate::i18n::{t, Key};
use crate::theme::{Config, DocFontFamily, DocMargin, ThemeMode, UiLanguage};

use super::layout::SettingsLayout;

/// 字段种类：决定渲染和键盘/鼠标交互。
#[derive(Clone, Debug)]
pub(crate) enum FieldKind {
    /// 主题模式：三选一 radio（跟随系统/浅色/深色）。
    ThemeMode,
    /// 界面语言：三选一（自动/中文/English），改动重启后生效。
    UiLanguage,
    /// 数字输入（字号 10..=32 / 页边距 5..=50 / tab 宽 2/4）。
    Number(NumberRange),
    /// 开关：布尔 toggle。
    Toggle,
    /// 焦点压暗档位：三选一（28% / 40% / 48%，契约 §十二 闭集）。
    FocusDim,
    /// 字体族下拉：四档预置 + 任意已安装字族（逐个切换）。
    FontFamily,
    /// 版心：五选一（紧凑/标准/宽松/全宽/自定义）。
    DocMargin,
    /// 窗口几何：只读展示当前 width×height / x,y + "清除" 按钮。
    WindowGeom,
}

/// 数字输入的允许范围：夹取到合法值。
#[derive(Clone, Copy, Debug)]
pub(crate) struct NumberRange {
    pub min: f32,
    pub max: f32,
    pub step: f32,
    /// 如果为 true，只允许整数（tab_width 场景）。
    pub integers_only: bool,
}

/// 单个表单字段：规格 + 当前值 + 可选的临时值（数字输入框的打字缓冲）。
#[derive(Clone, Debug)]
pub(crate) struct SettingsField {
    pub(crate) label: Key,
    pub(crate) kind: FieldKind,
    /// 主值：radio / toggle / number / dropdown 的选中值。
    pub(crate) value: FieldValue,
    /// 只读展示字段：不能获得焦点、不能被编辑（如窗口几何）。
    pub(crate) read_only: bool,
}

#[derive(Clone, Debug)]
pub(crate) enum FieldValue {
    ThemeMode(ThemeMode),
    UiLanguage(UiLanguage),
    Number(f32),
    Toggle(bool),
    FontFamily(FontSelection),
    DocMargin(DocMargin),
    /// 窗口几何：Option<(w,h,x,y)>；None = 未记录。
    Geom(Option<(u32, u32, i32, i32)>),
}

/// 字体选择：四档预置，或某个具体已安装字族（`cjk` = 是否自带中文字形）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FontSelection {
    Preset(DocFontFamily),
    Installed { name: String, cjk: bool },
}

impl FontSelection {
    /// 在表单可选列表中的展示名。
    pub(super) fn display(&self) -> String {
        match self {
            FontSelection::Preset(fam) => match fam {
                DocFontFamily::System => t(Key::SettingsFontSystem).into(),
                DocFontFamily::Sans => t(Key::SettingsFontSans).into(),
                DocFontFamily::Serif => t(Key::SettingsFontSerif).into(),
                DocFontFamily::Mono => t(Key::SettingsFontMono).into(),
            },
            FontSelection::Installed { name, .. } => name.clone(),
        }
    }
}

/// 设置表单：构造时从 Config 拷贝所有字段值，OK 时回写到 Config。
#[derive(Clone, Debug)]
pub(crate) struct SettingsForm {
    pub(crate) fields: Vec<SettingsField>,
    /// 字体字段的可选值：四档预置 + 打开设置时探测到的已安装字族。
    /// 仅在表单生命周期内使用（不落盘）；字体探测较贵，因此随表单快照一次。
    pub(crate) font_options: Vec<FontSelection>,
    /// 字体选择弹层（None = 未打开）。放在表单上而非 `SettingsState`：
    /// 后者是 Copy 的轻量状态，不宜持堆分配的查询串与候选表。
    pub(crate) font_picker: Option<FontPicker>,
}

/// 字体选择弹层：查询串 + 过滤后的候选下标（指向 `font_options`）+ 选中/滚动位置。
#[derive(Clone, Debug, Default)]
pub(crate) struct FontPicker {
    pub(crate) query: String,
    pub(crate) hits: Vec<usize>,
    pub(crate) sel: usize,
    pub(crate) top: usize,
}

/// 字体弹层几何：锚在字体控件正下方，行高与控件一致；绘制/命中/滚轮共用。
#[derive(Clone, Copy, Debug)]
pub(crate) struct FontPickerGeom {
    pub(crate) rect: Rect,
    pub(crate) row_h: f32,
    pub(crate) rows: usize,
}

/// 弹层最大行数（同时是键盘移动的保守上界）。
pub(super) const FONT_PICKER_MAX_ROWS: usize = 8;

/// 计算字体弹层几何：无弹层/字段被滚动隐藏时返回 None。
/// 行数夹取到「卡片底边之上」且不超过 8 行，保证列表永不压住底部按钮。
pub(crate) fn font_picker_geom(
    layout: &SettingsLayout,
    form: &SettingsForm,
) -> Option<FontPickerGeom> {
    let picker = form.font_picker.as_ref()?;
    let idx = form
        .fields
        .iter()
        .position(|f| matches!(f.kind, FieldKind::FontFamily))?;
    let c = layout.fields.get(idx)?.control;
    if c.w <= 0.0 || c.h <= 0.0 {
        return None;
    }
    let row_h = c.h;
    let top = c.y + c.h + 2.0;
    let bottom = layout.card.y + layout.card.h - row_h * 0.5;
    let avail = (bottom - top).max(row_h);
    let max_rows = ((avail / row_h).floor() as usize).clamp(1, FONT_PICKER_MAX_ROWS);
    let rows = max_rows.min(picker.hits.len().max(1));
    Some(FontPickerGeom {
        rect: Rect {
            x: c.x,
            y: top,
            w: c.w,
            h: row_h * rows as f32,
        },
        row_h,
        rows,
    })
}

/// 四档预置（顺序固定：系统默认 → 无衬线 → 衬线 → 等宽）。
const FONT_PRESETS: [DocFontFamily; 4] = [
    DocFontFamily::System,
    DocFontFamily::Sans,
    DocFontFamily::Serif,
    DocFontFamily::Mono,
];

impl SettingsForm {
    pub(crate) fn from_config(cfg: &Config) -> Self {
        Self::from_config_with_families(cfg, &[])
    }

    /// 构造表单并纳入已安装字族（`(族名, 是否含中文字形)`，已去重排序）。
    pub(crate) fn from_config_with_families(cfg: &Config, installed: &[(String, bool)]) -> Self {
        let mut font_options: Vec<FontSelection> = FONT_PRESETS
            .iter()
            .copied()
            .map(FontSelection::Preset)
            .collect();
        // 含中文的族排在前面：最常见的选择（中文正文）无需穿过一长串西文族。
        for want_cjk in [true, false] {
            for (name, cjk) in installed.iter().filter(|(_, c)| *c == want_cjk) {
                font_options.push(FontSelection::Installed {
                    name: name.clone(),
                    cjk: *cjk,
                });
            }
        }
        let selected = match &cfg.doc_font_face {
            Some(name) => FieldValue::FontFamily(FontSelection::Installed {
                name: name.clone(),
                cjk: installed
                    .iter()
                    .find(|(n, _)| n == name)
                    .map_or(false, |(_, c)| *c),
            }),
            None => FieldValue::FontFamily(FontSelection::Preset(cfg.doc_font_family)),
        };
        // 配置里的族名可能已卸载：仍纳入列表，保证展示与「切走再切回」可用。
        if let FieldValue::FontFamily(sel @ FontSelection::Installed { .. }) = &selected {
            if !font_options.contains(sel) {
                font_options.push(sel.clone());
            }
        }
        let fields = vec![
            SettingsField {
                label: Key::SettingsThemeMode,
                kind: FieldKind::ThemeMode,
                value: FieldValue::ThemeMode(cfg.mode),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsUiLanguage,
                kind: FieldKind::UiLanguage,
                value: FieldValue::UiLanguage(cfg.ui_language),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsDocFontSize,
                kind: FieldKind::Number(NumberRange {
                    min: 10.0,
                    max: 32.0,
                    step: 1.0,
                    integers_only: true,
                }),
                value: FieldValue::Number(cfg.doc_font_size),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsDocLineHeight,
                kind: FieldKind::Number(NumberRange {
                    min: 10.0,
                    max: 96.0,
                    step: 1.0,
                    integers_only: true,
                }),
                value: FieldValue::Number(cfg.doc_line_height),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsDocFontFamily,
                kind: FieldKind::FontFamily,
                value: selected.clone(),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsDocMargin,
                kind: FieldKind::DocMargin,
                value: FieldValue::DocMargin(cfg.doc_margin),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsDocMarginPx,
                kind: FieldKind::Number(NumberRange {
                    min: crate::theme::DOC_MARGIN_PX_MIN,
                    max: crate::theme::DOC_MARGIN_PX_MAX,
                    step: 1.0,
                    integers_only: true,
                }),
                value: FieldValue::Number(cfg.doc_margin_px),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsAllowRemoteImages,
                kind: FieldKind::Toggle,
                value: FieldValue::Toggle(cfg.allow_remote_images),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsSourcePlainLines,
                kind: FieldKind::Toggle,
                value: FieldValue::Toggle(cfg.source_plain_lines),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsFocusDim,
                kind: FieldKind::FocusDim,
                value: FieldValue::Number(f32::from(cfg.focus_dim_percent)),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsWindowGeom,
                kind: FieldKind::WindowGeom,
                value: FieldValue::Geom(cfg.window.map(|w| (w.width, w.height, w.x, w.y))),
                read_only: true,
            },
            SettingsField {
                label: Key::SettingsExportPageNumbers,
                kind: FieldKind::Toggle,
                value: FieldValue::Toggle(cfg.export_page_numbers),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsExportToc,
                kind: FieldKind::Toggle,
                value: FieldValue::Toggle(cfg.export_toc),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsExportMarginMm,
                kind: FieldKind::Number(NumberRange {
                    min: crate::theme::EXPORT_MARGIN_MM_MIN,
                    max: crate::theme::EXPORT_MARGIN_MM_MAX,
                    step: 1.0,
                    integers_only: false,
                }),
                value: FieldValue::Number(cfg.export_margin_mm),
                read_only: false,
            },
            SettingsField {
                label: Key::SettingsTabWidth,
                kind: FieldKind::Number(NumberRange {
                    min: 2.0,
                    max: 4.0,
                    step: 2.0,
                    integers_only: true,
                }),
                value: FieldValue::Number(cfg.tab_width as f32),
                read_only: false,
            },
        ];
        Self {
            fields,
            font_options,
            font_picker: None,
        }
    }

    /// 重置为默认配置，但保留本次打开设置时探测到的字族列表。
    pub(crate) fn reset_defaults(&self) -> Self {
        let mut form = Self::from_config(&Config::default());
        form.font_options = self.font_options.clone();
        form
    }

    /// 当前字体字段的选择（缺字段时为 None）。
    pub(crate) fn font_selection(&self) -> Option<&FontSelection> {
        self.fields.iter().find_map(|f| match &f.value {
            FieldValue::FontFamily(sel) if matches!(f.kind, FieldKind::FontFamily) => Some(sel),
            _ => None,
        })
    }

    /// 所选具体字族是否缺少中文字形（预置档位走系统回退链，恒视为可用）。
    pub(crate) fn font_missing_cjk(&self) -> bool {
        matches!(
            self.font_selection(),
            Some(FontSelection::Installed { cjk: false, .. })
        )
    }

    /// 在可选字族列表中前后切换（`delta` 为 ±1，越界循环）。
    pub(crate) fn cycle_font(&mut self, delta: i32) {
        let Some(idx) = self
            .fields
            .iter()
            .position(|f| matches!(f.kind, FieldKind::FontFamily))
        else {
            return;
        };
        let current = match self.fields.get(idx).map(|f| &f.value) {
            Some(FieldValue::FontFamily(sel)) => sel.clone(),
            _ => return,
        };
        let Some(pos) = self.font_options.iter().position(|o| *o == current) else {
            return;
        };
        let n = self.font_options.len() as i32;
        if n == 0 {
            return;
        }
        let next = (pos as i32 + delta).rem_euclid(n) as usize;
        self.fields[idx].value = FieldValue::FontFamily(self.font_options[next].clone());
    }

    /// 打开字体选择弹层：默认选中当前值，并把它滚进可视区。
    pub(crate) fn open_font_picker(&mut self) {
        let current = self.font_selection().cloned();
        let mut picker = FontPicker {
            query: String::new(),
            hits: (0..self.font_options.len()).collect(),
            sel: 0,
            top: 0,
        };
        if let Some(current) = current {
            picker.sel = self
                .font_options
                .iter()
                .position(|o| *o == current)
                .unwrap_or(0);
        }
        picker.top = picker.sel.saturating_sub(FONT_PICKER_MAX_ROWS - 1);
        self.font_picker = Some(picker);
    }

    pub(crate) fn close_font_picker(&mut self) {
        self.font_picker = None;
    }

    /// 查询串追加（IME 提交或普通字符）后重新过滤。
    pub(crate) fn font_query_push(&mut self, s: &str) {
        let Some(mut picker) = self.font_picker.take() else {
            return;
        };
        picker.query.push_str(s);
        Self::refilter_fonts(&self.font_options, &mut picker);
        self.font_picker = Some(picker);
    }

    /// 退格：删除查询串最后一个字符并重新过滤。
    pub(crate) fn font_query_pop(&mut self) {
        let Some(mut picker) = self.font_picker.take() else {
            return;
        };
        picker.query.pop();
        Self::refilter_fonts(&self.font_options, &mut picker);
        self.font_picker = Some(picker);
    }

    fn refilter_fonts(options: &[FontSelection], picker: &mut FontPicker) {
        let q = picker.query.trim().to_lowercase();
        picker.hits = options
            .iter()
            .enumerate()
            .filter(|(_, o)| q.is_empty() || o.display().to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        picker.sel = 0;
        picker.top = 0;
    }

    /// 键盘上下移动选中项（越界循环），并把选中项保持在可视窗口内。
    pub(crate) fn font_picker_move(&mut self, delta: i32) {
        let Some(p) = self.font_picker.as_mut() else {
            return;
        };
        if p.hits.is_empty() {
            return;
        }
        let n = p.hits.len() as i32;
        p.sel = (p.sel as i32 + delta).rem_euclid(n) as usize;
        if p.sel < p.top {
            p.top = p.sel;
        } else if p.sel >= p.top + FONT_PICKER_MAX_ROWS {
            p.top = p.sel + 1 - FONT_PICKER_MAX_ROWS;
        }
    }

    /// 滚轮滚动候选窗口，并夹取选中项到窗口内。
    pub(crate) fn font_picker_scroll(&mut self, delta: i32, rows: usize) {
        let Some(p) = self.font_picker.as_mut() else {
            return;
        };
        let rows = rows.max(1);
        let max_top = p.hits.len().saturating_sub(rows);
        p.top = (p.top as i32 + delta).clamp(0, max_top as i32) as usize;
        if p.sel < p.top {
            p.sel = p.top;
        } else if p.sel >= p.top + rows {
            p.sel = (p.top + rows - 1).min(p.hits.len().saturating_sub(1));
        }
    }

    /// Enter：把当前选中候选写回字体字段并关闭弹层。
    pub(crate) fn apply_font_picker(&mut self) {
        let Some(p) = self.font_picker.take() else {
            return;
        };
        let Some(&opt) = p.hits.get(p.sel) else {
            return;
        };
        self.set_font_option(opt);
    }

    /// 鼠标点击第 `pos` 个过滤结果（下标指向 `hits`），选中并关闭。
    pub(crate) fn pick_font_hit(&mut self, pos: usize) {
        let Some(p) = self.font_picker.take() else {
            return;
        };
        let Some(&opt) = p.hits.get(pos) else {
            return;
        };
        self.set_font_option(opt);
    }

    fn set_font_option(&mut self, opt: usize) {
        let Some(value) = self.font_options.get(opt).cloned() else {
            return;
        };
        if let Some(field) = self
            .fields
            .iter_mut()
            .find(|f| matches!(f.kind, FieldKind::FontFamily))
        {
            field.value = FieldValue::FontFamily(value);
        }
    }

    /// 版心档位循环（紧凑 → 标准 → 宽松 → 全宽 → 自定义，越界循环）。
    pub(crate) fn cycle_doc_margin(&mut self, delta: i32) {
        const ORDER: [DocMargin; 5] = [
            DocMargin::Compact,
            DocMargin::Standard,
            DocMargin::Relaxed,
            DocMargin::Full,
            DocMargin::Custom,
        ];
        let Some(f) = self
            .fields
            .iter_mut()
            .find(|f| matches!(f.kind, FieldKind::DocMargin))
        else {
            return;
        };
        let FieldValue::DocMargin(m) = &mut f.value else {
            return;
        };
        let pos = ORDER.iter().position(|x| x == m).unwrap_or(1);
        let next = (pos as i32 + delta).rem_euclid(ORDER.len() as i32) as usize;
        *m = ORDER[next];
    }

    /// 将表单值应用到 Config（clone 后返回新 Config）。
    pub(crate) fn apply(&self, cfg: &Config) -> Config {
        let mut out = cfg.clone();
        for f in &self.fields {
            match &f.label {
                Key::SettingsThemeMode => {
                    if let FieldValue::ThemeMode(m) = f.value {
                        out.mode = m;
                    }
                }
                Key::SettingsUiLanguage => {
                    if let FieldValue::UiLanguage(l) = f.value {
                        out.ui_language = l;
                    }
                }
                Key::SettingsDocMargin => {
                    if let FieldValue::DocMargin(m) = f.value {
                        out.doc_margin = m;
                    }
                }
                Key::SettingsDocMarginPx => {
                    if let FieldValue::Number(v) = f.value {
                        out.doc_margin_px = crate::theme::clamp_doc_margin_px(v);
                    }
                }
                Key::SettingsDocFontSize => {
                    if let FieldValue::Number(v) = f.value {
                        out.doc_font_size = v.clamp(10.0, 32.0);
                    }
                }
                Key::SettingsDocLineHeight => {
                    if let FieldValue::Number(v) = f.value {
                        // 行高下限跟随字号、上限 3 倍字号；字号先于本行写入 out。
                        out.doc_line_height = v.clamp(out.doc_font_size, out.doc_font_size * 3.0);
                    }
                }
                Key::SettingsDocFontFamily => {
                    if let FieldValue::FontFamily(sel) = &f.value {
                        match sel {
                            FontSelection::Preset(fam) => {
                                out.doc_font_family = *fam;
                                out.doc_font_face = None;
                            }
                            FontSelection::Installed { name, .. }
                                if name.len() <= crate::theme::DOC_FONT_FACE_MAX_LEN =>
                            {
                                out.doc_font_face = Some(name.clone());
                            }
                            FontSelection::Installed { .. } => {}
                        }
                    }
                }
                Key::SettingsAllowRemoteImages => {
                    if let FieldValue::Toggle(v) = f.value {
                        out.allow_remote_images = v;
                    }
                }
                Key::SettingsSourcePlainLines => {
                    if let FieldValue::Toggle(v) = f.value {
                        out.source_plain_lines = v;
                    }
                }
                Key::SettingsExportPageNumbers => {
                    if let FieldValue::Toggle(v) = f.value {
                        out.export_page_numbers = v;
                    }
                }
                Key::SettingsExportToc => {
                    if let FieldValue::Toggle(v) = f.value {
                        out.export_toc = v;
                    }
                }
                Key::SettingsExportMarginMm => {
                    if let FieldValue::Number(v) = f.value {
                        out.export_margin_mm = v.clamp(
                            crate::theme::EXPORT_MARGIN_MM_MIN,
                            crate::theme::EXPORT_MARGIN_MM_MAX,
                        );
                    }
                }
                Key::SettingsTabWidth => {
                    if let FieldValue::Number(v) = f.value {
                        let v = v as u8;
                        out.tab_width = if v == 2 || v == 4 { v } else { 4 };
                    }
                }
                Key::SettingsFocusDim => {
                    if let FieldValue::Number(v) = f.value {
                        let p = v as u8;
                        // 闭集外的值回落到默认档，不把非法档位写进配置。
                        out.focus_dim_percent = if crate::tokens::alpha::is_focus_dim_percent(p) {
                            p
                        } else {
                            crate::tokens::alpha::FOCUS_DIM_DEFAULT_PERCENT
                        };
                    }
                }
                // 几何字段参与 apply（DEF-T07-002）：清除/恢复默认后的 None 必须
                // 覆盖旧值，OK 才会把移除后的状态写盘并在重启时生效。
                Key::SettingsWindowGeom => {
                    if let FieldValue::Geom(geom) = f.value {
                        out.window = geom.map(|(width, height, x, y)| crate::theme::WindowGeom {
                            width,
                            height,
                            x,
                            y,
                        });
                    }
                }
                _ => {}
            }
        }
        out
    }
}
