//! 浮层与设置：大纲/源码模式/设置模态、快速打开、查找替换。

use crate::app::{App, ConfigSave};
use crate::chrome;
use crate::geometry::Rect;
use crate::i18n::{t, tf, Key as I18nKey};
use crate::theme::{Theme, ThemeMode};
use crate::view::{outline, quick_open, search};
use veil_core::BlockKind;

impl App {
    /// 切换大纲面板：版心宽变化等价一次 resize，布局/表格键随宽度量化值失配。
    pub(crate) fn toggle_outline(&mut self) {
        self.ui_state.outline.open = !self.ui_state.outline.open;
        self.ui_state.outline.hover = None;
        self.ui_state.outline.scroll = 0.0;
        // 重新打开时强制按光标同步一次（避免沿用上次的「已跟随」位置）
        self.ui_state.outline.last_caret = None;
        self.refresh_index();
        if self.ui_state.outline.open {
            self.refresh_outline();
        } else {
            self.ui_state.outline.entries.clear();
        }
        self.ensure_layouts_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        self.set_ime_area();
        self.request_redraw();
    }
    /// 切换源码模式（Ctrl+/）：全文按 Markdown 源码排版。
    /// source_mode 进入 base_key → 布局/光栅/表格缓存按因果键整体失配，无需手工清缓存；
    /// 光标与滚动位置不受影响（不动 editor，也不写 scroll_y）。
    pub(crate) fn toggle_source_mode(&mut self) {
        self.input_state.source_mode = !self.input_state.source_mode;
        self.refresh_index();
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        self.set_ime_area();
        self.request_redraw();
    }
    /// 打开设置模态（Ctrl+, / 视图菜单 → 设置…）。
    /// 先关掉可能打开的主菜单/右键菜单，避免层叠遮挡。
    pub(crate) fn open_settings(&mut self) {
        // 关掉主菜单、右键菜单（打开设置前清理）
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        // 关掉其他浮层（查找、快速打开）
        self.ui_state.search.open = false;
        self.ui_state.quick.open = false;
        let buttons = crate::view::settings::buttons();
        // 探测已安装字族（含是否含中文字形）：打开设置时快照一次，供字体字段循环选择。
        let families = self.engine.installed_families();
        let form =
            crate::view::settings::SettingsForm::from_config_with_families(&self.config, &families);
        let state = crate::view::settings::SettingsState::new(&form);
        self.ui_state.settings = Some(crate::app::SettingsModal {
            form,
            state,
            layout: None,
            buttons,
        });
        self.sync_ime_for_modal();
        self.request_redraw();
    }
    /// 设置模态结论落地：
    /// - OK（BTN_OK）：把表单值应用到 Config，写 config.toml（ConfigSave::All），刷新 UI（主题/字体/滚动等立即生效）。
    /// - Reset Defaults（BTN_RESET_DEFAULTS）：只在表单内恢复默认（用户还可以 OK/Cancel）。
    /// - Cancel（BTN_CANCEL）：关闭不写盘。
    pub(crate) fn resolve_settings(&mut self, id: u16) {
        use crate::view::settings::{BTN_CANCEL, BTN_OK, BTN_RESET_DEFAULTS};
        let Some(s) = self.ui_state.settings.as_mut() else {
            return;
        };
        match id {
            BTN_OK => {
                // 应用表单值到 Config
                let previous_window = self.config.window;
                let previous_language = self.config.ui_language;
                self.config = s.form.apply(&self.config);
                // 清除/恢复默认几何（DEF-T07-002）：本次 apply 明确移除了窗口几何时，
                // 必须一并丢弃本会话的几何脏位，否则关闭时 finish_close 会把此前
                // resize 得到的当前几何写回，覆盖刚清除的结果。用户之后再次移动/缩放
                // 窗口会重新置脏，届时恢复正常持久化。
                if self.config.window != previous_window {
                    self.window_state.geom_dirty = false;
                    if self.config.window.is_none() {
                        self.window_state.geom = None;
                    }
                }
                // 持久化完整 Config；失败时 save_config 已写入可见错误，不得被
                // 后续成功提示覆盖（DEF-T10-008）。
                let saved = self.save_config(ConfigSave::All);
                // 立即刷新所有受影响的 UI（主题模式、字体等）
                self.refresh_settings_effects();
                if saved {
                    // 界面语言只在启动时读取，改动后必须提示重启；其余设置立即生效。
                    self.ui_state.chrome.notice = if self.config.ui_language != previous_language {
                        t(I18nKey::NoticeUiLanguageRestart).into()
                    } else {
                        t(I18nKey::NoticeSettingsSaved).into()
                    };
                }
                self.ui_state.settings = None;
                self.sync_ime_for_modal();
                self.request_redraw();
            }
            BTN_RESET_DEFAULTS => {
                // 表单内恢复默认（不改 Config）：用户还可以 OK 或 Cancel；保留本次字族列表。
                s.form = s.form.reset_defaults();
                s.state = crate::view::settings::SettingsState::new(&s.form);
                s.layout = None; // 强制在下次 paint 时重算
                self.request_redraw();
            }
            BTN_CANCEL => {
                self.ui_state.settings = None;
                self.sync_ime_for_modal();
                self.request_redraw();
            }
            _ => {}
        }
    }
    /// 设置应用后立即生效：主题模式、字体缓存。不要求重启。
    ///
    /// 走 `refresh_theme_visuals` 而非只换 `Theme` 值：主题代次必须递增，否则
    /// Dark→System（系统为浅色）时布局/光栅缓存仍按旧深色主题命中，正文保持浅灰。
    pub(crate) fn refresh_settings_effects(&mut self) {
        // 1) 主题：mode 变了需要重新取系统深色并刷新 Theme 派生值
        if self.config.mode == ThemeMode::System {
            if let Some(dark) = self.ports.system.is_dark() {
                self.input_state.system_dark = dark;
            }
        }
        self.input_state.theme = Theme::of(self.config.mode, self.input_state.system_dark);
        // 2) 正文排版：字号/行高/字体族先落到排版引擎；它们同时进入 `BaseKey`，
        //    随后的主题代次递增会按新排版输入整体重排（无需重启）。
        self.engine.set_doc_typography(
            self.config.doc_font_size,
            self.config.doc_line_height,
            self.config.doc_font_family,
            self.config.doc_font_face.as_deref(),
        );
        // 3) 版心边距：屏幕档位同步到排版引擎；进入 BaseKey 后重排。
        self.engine
            .set_doc_margin(self.config.doc_margin, self.config.doc_margin_px);
        // 4) 文档字体族/字号/行高/制表符 + 主题配色：统一由主题刷新入口
        //    递增代次、重排可见块并重算几何（base_key 同时含 typography/theme）。
        self.refresh_theme_visuals();
        self.set_ime_area();
        // 成功/失败提示由 resolve_settings 按落盘结果决定，这里不写 notice。
    }
    /// 切换专注模式（阶段 1）：只改视觉开关，不动真值/派生缓存；重绘即生效。
    /// 与打字机模式互斥：开启专注时关闭打字机。
    pub(crate) fn toggle_focus(&mut self) {
        let on = !self.ui_state.writing.focus;
        self.ui_state.writing.focus = on;
        if on {
            self.ui_state.writing.typewriter = false;
        }
        self.ui_state.chrome.notice = tf(
            I18nKey::NoticeFocusMode,
            &[if on {
                t(I18nKey::ToggleOn)
            } else {
                t(I18nKey::ToggleOff)
            }],
        );
        self.request_redraw();
    }
    /// 切换打字机模式：开启时关闭专注模式；滚动锚点只在 `scroll_to_caret` 生效。
    pub(crate) fn toggle_typewriter(&mut self) {
        let on = !self.ui_state.writing.typewriter;
        self.ui_state.writing.typewriter = on;
        if on {
            self.ui_state.writing.focus = false;
        }
        self.ui_state.chrome.notice = tf(
            I18nKey::NoticeTypewriterMode,
            &[if on {
                t(I18nKey::ToggleOn)
            } else {
                t(I18nKey::ToggleOff)
            }],
        );
        self.request_redraw();
    }
    /// 从块索引重建标题条目（仅面板开启时需要）：`Session::heading` 剥除 ATX 与
    /// inline 标记，空标题不生成条目。条目顺序即文档顺序。
    pub(crate) fn refresh_outline(&mut self) {
        let mut entries = Vec::new();
        for g in &self.index.blocks {
            if !matches!(
                g.kind,
                BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_)
            ) {
                continue;
            }
            let Some((level, text)) = self.editor.session().heading(g.id) else {
                continue;
            };
            if text.is_empty() {
                continue;
            }
            entries.push(crate::view::OutlineEntry {
                level,
                text,
                block: g.id,
                start: g.range.start,
            });
        }
        let count = entries.len();
        self.ui_state.outline.entries = entries;
        if self.ui_state.outline.hover.is_some_and(|h| h >= count) {
            self.ui_state.outline.hover = None;
        }
    }
    /// `[TOC]` 视图目录的标题输入：按文档顺序返回 (级别, 剥标记文本)。
    /// 与大纲面板同源（`Session::heading`），空标题不入目录。
    pub(crate) fn toc_entries(&self) -> Vec<(u8, String)> {
        let mut out = Vec::new();
        for g in &self.index.blocks {
            if !matches!(
                g.kind,
                BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_)
            ) {
                continue;
            }
            let Some((level, text)) = self.editor.session().heading(g.id) else {
                continue;
            };
            if !text.is_empty() {
                out.push((level, text));
            }
        }
        out
    }
    /// 大纲面板矩形（关闭时 None）：右缘贴滚动条左缘，纵向占满内容视口。
    pub(crate) fn outline_rect(&self) -> Option<Rect> {
        if !self.ui_state.outline.open {
            return None;
        }
        let vp = self.viewport();
        Some(outline::panel_rect(
            vp.x + vp.w - chrome::SCROLL_W * self.input_state.scale,
            vp.y,
            vp.h,
            self.input_state.scale,
        ))
    }
    /// 点击条目：光标落到标题块起点，并把该块顶滚到视口顶。
    pub(crate) fn jump_outline(&mut self, index: usize) {
        let Some(entry) = self.ui_state.outline.entries.get(index).cloned() else {
            return;
        };
        let top = self
            .index
            .blocks
            .iter()
            .find(|g| g.id == entry.block)
            .map(|g| g.top);
        if !self.editor.set_caret(entry.start) {
            return;
        }
        self.window_state.goal_x = None;
        if let Some(top) = top {
            let vp = self.viewport();
            let max = chrome::max_scroll(vp, self.doc_height());
            let target =
                (top - self.engine.doc_margin_px() * self.input_state.scale).clamp(0.0, max);
            self.window_state.goal_y = target;
            self.window_state.scroll_y = self.window_state.goal_y;
        }
        self.set_ime_area();
        self.request_redraw();
    }
    // ── 快速打开（阶段 1）：浮层候选、只读过滤与打开 ───────────────────────────

    /// 浮层矩形（关闭时 None）：内容视口内水平居中。
    pub(crate) fn quick_rect(&self) -> Option<quick_open::Layout> {
        if !self.ui_state.quick.open {
            return None;
        }
        let vp = self.viewport();
        Some(quick_open::layout(
            vp.x,
            vp.y,
            vp.w,
            vp.h,
            self.input_state.scale,
            self.ui_state.quick.filtered.len(),
        ))
    }

    /// 打开浮层（Ctrl+P / 菜单）：关闭菜单与查找栏，重建候选（最近文件 + 当前目录）。
    pub(crate) fn open_quick(&mut self) {
        self.close_history(); // 浮层互斥：任何时刻只有一个导航面板
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        if self.ui_state.search.open {
            self.ui_state.search.open = false;
            self.ui_state.search.replace_open = false;
            self.ui_state.search.clear();
        }
        self.editor.clear_preedit();
        self.ui_state.quick.open = true;
        self.ui_state.quick.kind = quick_open::QuickKind::Files;
        self.refresh_quick();
    }

    /// 打开命令面板（Ctrl+Shift+P）：与快速打开共用浮层骨架，候选来自菜单命令。
    /// 关闭菜单/查找栏并清空查询，空查询即列出全部命令。
    pub(crate) fn open_command_palette(&mut self) {
        self.close_history();
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        if self.ui_state.search.open {
            self.ui_state.search.open = false;
            self.ui_state.search.replace_open = false;
            self.ui_state.search.clear();
        }
        self.editor.clear_preedit();
        self.ui_state.quick.open = true;
        self.ui_state.quick.kind = quick_open::QuickKind::Commands;
        self.ui_state.quick.read_failed = false;
        self.ui_state.quick.query.clear();
        self.ui_state.quick.items = quick_open::command_items();
        self.ui_state.quick.refilter();
        self.set_ime_area();
        self.request_redraw();
    }

    /// 命令面板 toggle（Ctrl+Shift+P）：命令面板已开则关；文件浮层已开则切换为命令面板。
    pub(crate) fn toggle_command_palette(&mut self) {
        if self.ui_state.quick.open && self.ui_state.quick.kind == quick_open::QuickKind::Commands {
            self.close_quick();
        } else {
            self.open_command_palette();
        }
    }

    /// 重建候选：最近文件（去重）在前，当前文档所在目录的 Markdown 文件其后。
    /// 无关联路径的草稿只有最近文件；目录读取失败记录到 `read_failed`，
    /// 由浮层显示错误提示（不折叠成「无候选」）。
    pub(crate) fn refresh_quick(&mut self) {
        let dir = self
            .doc
            .path
            .as_ref()
            .and_then(|p| p.parent())
            .map(|d| d.to_path_buf());
        let (files, read_failed) = match dir.as_ref() {
            Some(d) => match self.ports.store.list_files(d) {
                Ok(files) => (files, false),
                Err(_) => (Vec::new(), true),
            },
            None => (Vec::new(), false),
        };
        self.ui_state.quick.read_failed = read_failed;
        self.ui_state.quick.items = quick_open::candidates(
            &self.persist_state.recent,
            &files,
            quick_open::CANDIDATE_CAP,
        );
        self.ui_state.quick.refilter();
        self.set_ime_area();
        self.request_redraw();
    }

    /// 关闭浮层（Esc / 点击面板外）：清空查询与候选。
    pub(crate) fn close_quick(&mut self) {
        if !self.ui_state.quick.open {
            return;
        }
        self.ui_state.quick.open = false;
        self.ui_state.quick.clear();
        self.editor.clear_preedit();
        self.set_ime_area();
        self.request_redraw();
    }

    /// 快速打开 toggle（Ctrl+P）：已开则关，未开则开。
    pub(crate) fn toggle_quick(&mut self) {
        if self.ui_state.quick.open {
            self.close_quick();
        } else {
            self.open_quick();
        }
    }

    /// 按 Esc 优先级关闭面板：快速打开 > 替换栏 > 查找栏 > 大纲面板 > 源码模式。
    /// 无面板打开时关闭菜单和右键菜单（兜底）。全屏不受 Esc 影响。
    pub(crate) fn close_top_panel(&mut self) {
        if self.ui_state.quick.open {
            self.close_quick();
            return;
        }
        if self.ui_state.search.open && self.ui_state.search.replace_open {
            self.close_search();
            return;
        }
        if self.ui_state.search.open {
            self.close_search();
            return;
        }
        if self.ui_state.outline.open {
            self.toggle_outline();
            return;
        }
        if self.input_state.source_mode {
            self.toggle_source_mode();
            return;
        }
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        self.request_redraw();
    }

    /// 查找栏 toggle（Ctrl+F）：已开则关，未开则开。
    pub(crate) fn toggle_search(&mut self) {
        if self.ui_state.search.open {
            self.close_search();
        } else {
            self.open_search();
        }
    }

    /// 替换栏 toggle（Ctrl+H）：已开 replace_open 则关整个 search，否则打开替换。
    pub(crate) fn toggle_replace(&mut self) {
        if self.ui_state.search.open && self.ui_state.search.replace_open {
            self.close_search();
        } else {
            self.open_replace();
        }
    }

    /// 过滤串追加（含 IME 提交）：重算候选并回到首项。
    pub(crate) fn quick_input(&mut self, text: &str) {
        if !self.ui_state.quick.open || text.is_empty() {
            return;
        }
        self.ui_state.quick.query.push_str(text);
        self.ui_state.quick.refilter();
        self.set_ime_area();
        self.request_redraw();
    }

    pub(crate) fn quick_backspace(&mut self) {
        if !self.ui_state.quick.open {
            return;
        }
        if self.ui_state.quick.query.pop().is_some() {
            self.ui_state.quick.refilter();
            self.set_ime_area();
            self.request_redraw();
        }
    }

    pub(crate) fn quick_step(&mut self, delta: i32) {
        if !self.ui_state.quick.open {
            return;
        }
        self.ui_state.quick.step(delta);
        self.request_redraw();
    }

    /// Home：选中首个候选。
    pub(crate) fn quick_first(&mut self) {
        self.quick_select(0);
    }

    /// End：选中末个候选（空列表时归零）。
    pub(crate) fn quick_last(&mut self) {
        let last = self.ui_state.quick.filtered.len().saturating_sub(1);
        self.quick_select(last);
    }

    /// PageUp/PageDown：按面板可见行数翻页。
    pub(crate) fn quick_page(&mut self, direction: i32) {
        let step = quick_open::MAX_VISIBLE as i32;
        self.quick_step(direction * step);
    }

    /// 直接定位选中项（钳制在 `filtered` 范围内并同步滚动）。
    fn quick_select(&mut self, selected: usize) {
        if !self.ui_state.quick.open {
            return;
        }
        let n = self.ui_state.quick.filtered.len();
        let quick = &mut self.ui_state.quick;
        quick.selected = if n == 0 { 0 } else { selected.min(n - 1) };
        quick.ensure_visible();
        self.request_redraw();
    }

    /// 回车/点击：打开选中项。文件候选走 open_path（脏文档由它拒绝并提示）；
    /// 命令候选关闭面板后复用菜单动作分派，不新增命令语义。
    pub(crate) fn quick_accept(&mut self) {
        if self.ui_state.quick.kind == quick_open::QuickKind::Commands {
            let Some(action) = self.ui_state.quick.current().and_then(|it| it.action) else {
                return;
            };
            self.close_quick();
            self.perform_menu(action);
            return;
        }
        let Some(path) = self.ui_state.quick.current().map(|it| it.path.clone()) else {
            return;
        };
        self.close_quick();
        self.open_path(path);
    }

    // ── 文档内查找（P3-3）：浮栏状态、只读输入与命中跳转 ─────────────────────

    /// 查找栏矩形（关闭时 None）：贴内容视口右上角，右缘让出滚动条与大纲面板。
    pub(crate) fn search_rect(&self) -> Option<search::BarLayout> {
        if !self.ui_state.search.open {
            return None;
        }
        let vp = self.viewport();
        let panel = if self.ui_state.outline.open {
            outline::PANEL_W * self.input_state.scale
        } else {
            0.0
        };
        let right = vp.x + vp.w - chrome::SCROLL_W * self.input_state.scale - panel;
        Some(search::layout(right, vp.y, self.input_state.scale))
    }

    /// 打开查找栏（Ctrl+F / 菜单）：查询清空、文档转只读。已打开时仅重申查询焦点。
    pub(crate) fn open_search(&mut self) {
        if self.ui_state.search.open {
            self.ui_state.search.focus = search::Field::Query;
            self.set_ime_area();
            self.request_redraw();
            return;
        }
        self.close_history(); // 浮层互斥：任何时刻只有一个导航面板
        self.close_quick();
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        self.editor.clear_preedit();
        self.ui_state.search.open = true;
        self.ui_state.search.replace_open = false;
        self.ui_state.search.clear();
        self.set_ime_area();
        self.request_redraw();
    }

    /// 打开查找替换栏（Ctrl+H / 菜单）：首次打开焦点落在查询串（先输词再 Tab 到替换，
    /// 避免首字进替换框导致「无命中、看似无响应」）；栏已开时只展开替换行并聚焦替换串。
    pub(crate) fn open_replace(&mut self) {
        self.close_history(); // 浮层互斥：任何时刻只有一个导航面板
        self.close_quick();
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        if self.ui_state.search.open {
            self.ui_state.search.replace_open = true;
            self.ui_state.search.focus = search::Field::Replace;
        } else {
            self.ui_state.search.open = true;
            self.ui_state.search.replace_open = true;
            self.ui_state.search.clear();
            self.ui_state.search.focus = search::Field::Query;
        }
        self.set_ime_area();
        self.request_redraw();
    }

    /// 关闭查找栏（Esc / ×）：查询与替换串清空、高亮消失；光标停在当前命中处不动。
    pub(crate) fn close_search(&mut self) {
        if !self.ui_state.search.open {
            return;
        }
        self.ui_state.search.open = false;
        self.ui_state.search.replace_open = false;
        self.ui_state.search.clear();
        self.editor.clear_preedit();
        self.set_ime_area();
        self.request_redraw();
    }

    /// Tab 在查询/替换两个输入框之间切换焦点（仅替换模式）。
    pub(crate) fn search_toggle_field(&mut self) {
        if !self.ui_state.search.open || !self.ui_state.search.replace_open {
            return;
        }
        self.ui_state.search.focus = match self.ui_state.search.focus {
            search::Field::Query => search::Field::Replace,
            search::Field::Replace => search::Field::Query,
        };
        self.set_ime_area();
        self.request_redraw();
    }

    /// 「区分大小写」开关：翻转后立即重扫（n/m 与光标同步），会话内保持。
    pub(crate) fn search_toggle_case(&mut self) {
        if !self.ui_state.search.open {
            return;
        }
        self.ui_state.search.case_sensitive = !self.ui_state.search.case_sensitive;
        self.search_rescan();
        self.set_ime_area();
        self.request_redraw();
    }

    /// 「正则模式」开关（点击 `. *` 或 Alt+R）：翻转后立即重扫，会话内保持。
    /// 关闭时查询串回到逐字面量匹配，不改变已输入内容。
    pub(crate) fn search_toggle_regex(&mut self) {
        if !self.ui_state.search.open {
            return;
        }
        self.ui_state.search.regex = !self.ui_state.search.regex;
        self.search_rescan();
        self.set_ime_area();
        self.request_redraw();
    }

    /// Enter：查询框内 = 下一个命中；替换框内 = 替换当前并前进到下一处
    /// （复用 `replace_current`），Ctrl+Enter = 全部替换（复用 `replace_all`）。
    pub(crate) fn search_enter(&mut self) {
        if self.ui_state.search.focus != search::Field::Replace {
            self.search_next();
            return;
        }
        if self.input_state.mods.ctrl {
            self.replace_all();
            return;
        }
        let Some(m) = self.ui_state.search.current_match() else {
            return;
        };
        // 替换串落盘后长度可能变化：以「旧起点 + 实际写入字节数」为下一处起点。
        // 正则模式下写入长度由捕获组展开决定，不能用模板原串长度。
        let Some(inserted) = self.replace_current() else {
            return;
        };
        let from = m.start + inserted;
        self.ui_state.search.select_after(from);
        self.jump_to_match();
    }

    /// 焦点框追加文本（含 IME 提交）：查询变化才重算匹配并跳首个。
    pub(crate) fn search_input(&mut self, text: &str) {
        if !self.ui_state.search.open || text.is_empty() {
            return;
        }
        match self.ui_state.search.focus {
            search::Field::Query => {
                self.ui_state.search.query.push_str(text);
                self.search_rescan();
            }
            search::Field::Replace => {
                self.ui_state.search.replace.push_str(text);
                self.request_redraw();
            }
        }
    }

    /// 焦点框退格：仅查询变化才重算并跳首个。
    pub(crate) fn search_backspace(&mut self) {
        if !self.ui_state.search.open {
            return;
        }
        match self.ui_state.search.focus {
            search::Field::Query => {
                if self.ui_state.search.query.pop().is_some() {
                    self.search_rescan();
                }
            }
            search::Field::Replace => {
                if self.ui_state.search.replace.pop().is_some() {
                    self.request_redraw();
                }
            }
        }
    }

    /// 查找栏内粘贴（Ctrl+V）：只取剪贴板纯文本，剥掉换行变成单行，
    /// 文件列表/图片在查找栏语境下一律当作无效（查询框不接受 markdown）。
    pub(crate) fn search_paste(&mut self) {
        if !self.ui_state.search.open {
            return;
        }
        let Some(raw) = self.ports.clipboard.get() else {
            return;
        };
        if raw.is_empty() {
            return;
        }
        // 单行化：\r\n / \n / \r 统一换成空格；过长直接丢弃后半段（查询框几百字够用）
        const MAX: usize = 500;
        let single: String = raw
            .chars()
            .map(|c| if c == '\n' || c == '\r' { ' ' } else { c })
            .take(MAX)
            .collect();
        if single.is_empty() {
            return;
        }
        match self.ui_state.search.focus {
            search::Field::Query => {
                self.ui_state.search.query.push_str(&single);
                self.search_rescan();
            }
            search::Field::Replace => {
                self.ui_state.search.replace.push_str(&single);
                self.request_redraw();
            }
        }
    }

    /// 下一个命中（循环）。
    pub(crate) fn search_next(&mut self) {
        if self.ui_state.search.step(true).is_some() {
            self.jump_to_match();
        }
    }

    /// 上一个命中（循环）。
    pub(crate) fn search_prev(&mut self) {
        if self.ui_state.search.step(false).is_some() {
            self.jump_to_match();
        }
    }

    /// Home：跳到首个命中（查询框无内部光标，故按命中导航）。
    pub(crate) fn search_first_match(&mut self) {
        if self.ui_state.search.matches.is_empty() {
            return;
        }
        self.ui_state.search.current = 0;
        self.jump_to_match();
    }

    /// End：跳到末个命中。
    pub(crate) fn search_last_match(&mut self) {
        let Some(last) = self.ui_state.search.matches.len().checked_sub(1) else {
            return;
        };
        self.ui_state.search.current = last;
        self.jump_to_match();
    }

    /// 单次替换：替换当前命中（一步事务），重扫后跳到剩余的首个命中。
    /// 返回实际写入的字节数（正则捕获展开后可能不同于模板长度），供调用方定位下一处。
    pub(crate) fn replace_current(&mut self) -> Option<usize> {
        if !self.ui_state.search.open || !self.ui_state.search.replace_open {
            return None;
        }
        let m = self.ui_state.search.current_match()?;
        let text = self.replacement_text(m);
        let dirty = self.editor.replace_range(m, &text)?;
        self.window_state.goal_x = None;
        self.after_edit(dirty);
        self.search_rescan(); // 命中缓存重建：后续替换绝不基于旧区间
        Some(text.len())
    }

    /// 单处替换文本：正则模式下按捕获组展开模板（`$1`/`${name}`），字面量模式原样使用。
    /// 展开失败（理论上不会，命中来自同一模式）时回退为模板原文，保证替换可用。
    fn replacement_text(&self, m: veil_core::Range) -> String {
        let st = &self.ui_state.search;
        if !st.regex {
            return st.replace.clone();
        }
        let n = self.editor.session().text_len();
        let hay = self
            .editor
            .session()
            .text_slice(veil_core::Range::new(0, n))
            .unwrap_or_default();
        search::expand_one(&hay, &st.query, st.case_sensitive, m, &st.replace)
            .unwrap_or_else(|| st.replace.clone())
    }

    /// 全部替换：一次事务覆盖所有命中（单撤销步），随后重建命中缓存。
    pub(crate) fn replace_all(&mut self) {
        if !self.ui_state.search.open || !self.ui_state.search.replace_open {
            return;
        }
        let st = &self.ui_state.search;
        let outcome = if st.regex {
            // 正则：逐命中展开捕获组，每处替换文本可能不同。
            let n = self.editor.session().text_len();
            let hay = self
                .editor
                .session()
                .text_slice(veil_core::Range::new(0, n))
                .unwrap_or_default();
            let Ok(edits) =
                search::expand_replacements(&hay, &st.query, st.case_sensitive, &st.replace)
            else {
                return;
            };
            self.editor.replace_all_with(&edits)
        } else {
            let matches = st.matches.clone();
            let text = st.replace.clone();
            self.editor.replace_all(&matches, &text)
        };
        let Some((dirty, _)) = outcome else {
            return;
        };
        self.window_state.goal_x = None;
        self.after_edit(dirty);
        self.search_rescan();
    }

    /// 全文重扫：查询变化或替换落盘后执行，随后跳到当前命中。
    fn search_rescan(&mut self) {
        let n = self.editor.session().text_len();
        let hay = self
            .editor
            .session()
            .text_slice(veil_core::Range::new(0, n))
            .unwrap_or_default();
        self.ui_state.search.rescan(&hay);
        self.jump_to_match();
    }

    /// 光标落到当前命中起点并滚动入视口（纯视图移动，不置脏）。
    fn jump_to_match(&mut self) {
        let Some(m) = self.ui_state.search.current_match() else {
            self.set_ime_area();
            self.request_redraw(); // 无命中亦须刷新计数标签
            return;
        };
        if !self.editor.set_caret(m.start) {
            return;
        }
        // B3：命中位于折叠 details 内 → 自动展开（块级组或行内 details），
        // 否则命中高亮画不出来、光标落在隐藏区。
        self.sync_details_at_caret();
        self.window_state.goal_x = None;
        self.after_edit(Vec::new()); // 补齐可见/光标块布局并滚动入视口
        self.set_ime_area();
    }
}
