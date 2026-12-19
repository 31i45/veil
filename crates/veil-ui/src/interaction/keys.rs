//! 按键翻译与分发：winit 事件 → 内部 `Key`，按模式优先级路由到动作；
//! 含垂直/行首行尾/翻页光标移动。

use crate::app::App;
use crate::chrome;
use crate::editor::Intent;
use crate::input::{Action, Key, Mods};
use crate::mode::{route, Cmd};
use std::time::Instant;
use veil_core::BlockKind;
use winit::event::ElementState;
use winit::keyboard::{Key as WKey, KeyCode, NamedKey, PhysicalKey};
use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

impl App {
    pub(crate) fn on_key(&mut self, event: &winit::event::KeyEvent) {
        if event.state != ElementState::Pressed {
            return;
        }
        // 任意按下都算活跃：Ctrl/Shift 等不产生 Action、也不移动 caret 的键
        // 同样要让隐藏半周期里的光标立刻回来。
        self.note_caret_activity();
        // chrome 离场延迟也从键盘输入起算（契约 §十一 第 4 条）。
        self.note_user_input();
        let started = Instant::now();
        let Some(key) = map_key(event, self.input_state.mods) else {
            return;
        };
        self.route_key_with_focus(key);
        crate::perf::key(started.elapsed());
    }
    /// 单个内部键的路由与执行：`on_key` 与测试共用同一入口。
    /// 模式优先级与各模式的按键语义只在 `mode::route` 一处表达。
    pub(crate) fn route_key(&mut self, key: Key) {
        // 图片放大预览优先：打开时它是唯一输入接收者（缩放/平移/Esc 关闭）。
        if self.ui_state.image_preview.is_some() {
            self.image_preview_key(&key);
            return;
        }
        // 设置模态优先（优先级高于普通 modal）：打开时它是唯一输入接收者
        if self.ui_state.settings.is_some() {
            let mods = self.input_state.mods;
            // 先更新 layout（scale 变化时需要）
            let layout = self.settings_layout();
            let id = if let Some(s) = self.ui_state.settings.as_mut() {
                let id = s.state.on_key(&key, mods, &mut s.form, &layout);
                // 低高度滚动：键盘焦点移到视口外时自动滚到可见（DEF-T07-E1-001）
                s.state.reveal_focused(layout.scroll, layout.shown_rows);
                id
            } else {
                None
            };
            match id {
                Some(id) => self.resolve_settings(id),
                None => self.request_redraw(),
            }
            return;
        }
        // 模态优先：打开时它是唯一输入接收者，其余路由（菜单/浮层/正文）全部让位
        if self.ui_state.modal.is_some() {
            let shift = self.input_state.mods.shift;
            let id = if let Some(a) = self.ui_state.modal.as_mut() {
                a.state.on_key(&key, shift, &a.spec)
            } else {
                None
            };
            match id {
                Some(id) => self.resolve_modal(id),
                None => self.request_redraw(),
            }
            return;
        }
        // 退场态 `Esc` 连按召回（契约 §十一 第 4 条）：无浮层占用时接管 Esc。
        // 菜单/搜索/模态打开时 chrome 恒为显示态，这里的条件不成立，Esc 走原语义。
        if key == Key::Escape
            && !self.ui_state.chrome.chrome_visible()
            && !self.chrome_suppressed()
        {
            let now = Instant::now();
            if self.ui_state.chrome.recall_esc(now) {
                self.ui_state.chrome.note_input(now);
                self.request_redraw();
                return;
            }
        }
        let cmd = route(
            self.mode(),
            key,
            self.input_state.mods,
            self.editor.preedit().is_some(),
        );
        match cmd {
            Cmd::Ignore => {}
            Cmd::OpenQuick => self.toggle_quick(),
            Cmd::CloseMenu => self.close_top_panel(),
            Cmd::MenuMove(d) => self.menu_move(d),
            Cmd::MenuSwitch(d) => self.menu_switch(d),
            Cmd::MenuAccept => self.menu_accept(),
            // 快速打开浮层动作自带重绘与 IME 区域刷新
            Cmd::QuickClose => self.close_quick(),
            Cmd::QuickAccept => self.quick_accept(),
            Cmd::QuickMove(d) => self.quick_step(d),
            Cmd::QuickFirst => self.quick_first(),
            Cmd::QuickLast => self.quick_last(),
            Cmd::QuickPage(d) => self.quick_page(d),
            Cmd::QuickBackspace => self.quick_backspace(),
            Cmd::QuickInput(t) => self.quick_input(&t),
            // 查找栏动作自带重绘与 IME 区域刷新
            Cmd::CloseSearch => self.close_search(),
            Cmd::SearchInput(t) => self.search_input(&t),
            Cmd::SearchBackspace => self.search_backspace(),
            Cmd::SearchPaste => self.search_paste(),
            Cmd::SearchToggleField => self.search_toggle_field(),
            Cmd::SearchToggleRegex => self.search_toggle_regex(),
            Cmd::SearchNext => self.search_enter(),
            Cmd::SearchPrev => self.search_prev(),
            Cmd::SearchFirstMatch => self.search_first_match(),
            Cmd::SearchLastMatch => self.search_last_match(),
            // 版本历史：导航/恢复/关闭（预览只读，动作自带重绘）
            Cmd::HistoryClose => self.close_history(),
            Cmd::HistoryMove(d) => self.history_step(d),
            Cmd::HistoryRestore => self.history_restore_selected(),
            Cmd::Edit(Action::Doc(Intent::Indent)) if !self.editor.preedit().is_some() => {
                if !self.tab_next_cell() {
                    self.perform_action(Action::Doc(Intent::Indent));
                }
                self.set_ime_area();
            }
            Cmd::Edit(Action::Doc(Intent::Dedent)) if !self.editor.preedit().is_some() => {
                if !self.tab_prev_cell() {
                    self.perform_action(Action::Doc(Intent::Dedent));
                }
                self.set_ime_area();
            }
            Cmd::Edit(Action::Doc(Intent::Newline)) if self.input_state.mods.ctrl => {
                if !self.table_ctrl_enter() {
                    self.perform_action(Action::Doc(Intent::Newline));
                }
                self.set_ime_area();
            }
            Cmd::Edit(action) => {
                self.perform_action(action);
                self.set_ime_area();
            }
        }
    }
    /// Home/End（及 Shift 扩选）：光标落到当前视觉行首/尾（`visual_line_edges` 语义）。
    pub(crate) fn move_line_edge(&mut self, start: bool, extend: bool) {
        let caret = self.editor.caret();
        let Some((id, range)) = self
            .index
            .blocks
            .iter()
            .find(|g| g.range.start <= caret && caret <= g.range.end)
            .map(|g| (g.id, g.range))
        else {
            return;
        };
        self.ensure_block(id);
        let Some(l) = self.cache.layouts.get(&id) else {
            return;
        };
        let (s, e) = self.engine.visual_line_edges(l, caret - range.start);
        let target = range.start + if start { s } else { e };
        let moved = if extend {
            self.editor.set_caret_extend(target)
        } else {
            self.editor.set_caret(target)
        };
        if !moved {
            return;
        }
        self.window_state.goal_x = None; // 水平移动：重置目标列
        self.request_redraw();
    }
    pub(crate) fn move_vertical(&mut self, delta: i32, extend: bool) {
        let caret = self.editor.caret();
        let Some(bi) =
            self.index.blocks.iter().position(|g| {
                !self.block_hidden(g) && g.range.start <= caret && caret <= g.range.end
            })
        else {
            return;
        };
        let (id, range) = {
            let g = &self.index.blocks[bi];
            (g.id, g.range)
        };
        // 当前块可能不在视口内：垂直移动前按需补齐
        self.ensure_block(id);
        let (cx, cy, ch, lh) = {
            let Some(l) = self.cache.layouts.get(&id) else {
                return;
            };
            let (cx, cy, ch) = self.engine.caret_xy(l, caret - range.start);
            (cx, cy, ch, l.height)
        };
        let goal = *self.window_state.goal_x.get_or_insert(cx);
        // 目标：本块上/下一视觉行；越界则上/下一块的末/首行
        let target_y_local = cy + if delta < 0 { -1.0 } else { ch };
        let target = if target_y_local >= 0.0 && target_y_local < lh {
            let l = &self.cache.layouts[&id];
            range.start + self.engine.hit(l, goal, target_y_local)
        } else {
            // B3：折叠 details 的隐藏子块不接收光标——上下移动跳过整组。
            let next_i = if delta < 0 {
                (0..bi)
                    .rev()
                    .find(|&i| !self.block_hidden(&self.index.blocks[i]))
            } else {
                (bi + 1..self.index.blocks.len())
                    .find(|&i| !self.block_hidden(&self.index.blocks[i]))
            };
            let Some(ni) = next_i else {
                return;
            };
            let (nid, nkind, nrange) = {
                let g = &self.index.blocks[ni];
                (g.id, g.kind.clone(), g.range)
            };
            // 目标相邻块同样按需补齐（含表格网格/数学图）
            self.ensure_block(nid);
            if nkind == BlockKind::Table && self.table_shows_grid(nid, &nrange) {
                let Some(t) = self.cache.tables.get(&nid) else {
                    return;
                };
                t.hit(goal, if delta < 0 { t.height - 1.0 } else { 0.0 })
            } else {
                let Some(nl) = self.cache.layouts.get(&nid) else {
                    return;
                };
                let y = if delta < 0 { nl.height - 1.0 } else { 0.0 };
                nrange.start + self.engine.hit(nl, goal, y).min(nrange.len())
            }
        };
        if extend {
            self.editor.set_caret_extend(target);
        } else {
            self.editor.set_caret(target);
        }
        self.scroll_to_caret();
        self.request_redraw();
    }
    /// PageUp/PageDown：按视口翻页（滚动量复用 `chrome::page_scroll`），光标随页移动，
    /// 保持原列（goal_x）并夹在新视口内。
    pub(crate) fn page_vertical(&mut self, dir: i32) {
        if dir == 0 {
            return;
        }
        let vp = self.viewport();
        let old_scroll = self.window_state.scroll_y;
        let new_scroll = chrome::page_scroll(vp, self.doc_height(), old_scroll, dir.signum());
        let caret = self.editor.caret();
        let Some(bi) = self.caret_block_index() else {
            self.window_state.goal_y = new_scroll;
            self.window_state.scroll_y = self.window_state.goal_y;
            self.request_redraw();
            return;
        };
        let (id, range, top) = {
            let g = &self.index.blocks[bi];
            (g.id, g.range, g.top)
        };
        self.ensure_block(id);
        let (cx, cy, ch) = {
            let Some(l) = self.cache.layouts.get(&id) else {
                return;
            };
            self.engine.caret_xy(l, caret - range.start)
        };
        let goal = *self.window_state.goal_x.get_or_insert(cx);
        let line_h = ch.max(1.0);
        let old_bottom = (old_scroll + vp.h - line_h).max(old_scroll);
        let base = (top + cy).clamp(old_scroll, old_bottom);
        let target_y = (base + dir.signum() as f32 * vp.h * 0.9)
            .clamp(new_scroll, (new_scroll + vp.h - line_h).max(new_scroll));
        // 目标行所在块（块间空白归入上一块，与 hit_offset 同口径）
        let ti = self
            .index
            .blocks
            .iter()
            .rposition(|g| g.top <= target_y)
            .unwrap_or(0);
        let (tid, tkind, trange, ttop) = {
            let g = &self.index.blocks[ti];
            (g.id, g.kind.clone(), g.range, g.top)
        };
        self.ensure_block(tid);
        let target = if tkind == BlockKind::Table && self.table_shows_grid(tid, &trange) {
            let Some(t) = self.cache.tables.get(&tid) else {
                return;
            };
            t.hit(goal, (target_y - ttop).clamp(0.0, t.height - 1.0))
        } else {
            let Some(l) = self.cache.layouts.get(&tid) else {
                return;
            };
            trange.start
                + self
                    .engine
                    .hit(l, goal, (target_y - ttop).max(0.0))
                    .min(trange.len())
        };
        self.window_state.goal_y = new_scroll;
        self.window_state.scroll_y = self.window_state.goal_y;
        if !self.editor.set_caret(target) {
            return;
        }
        self.scroll_to_caret();
        self.request_redraw();
    }
}

/// winit 键 → 内部 `Key`。
///
/// 关键约束（K1 二次修复）：Windows 上 `event.text` 是**剥离 Ctrl 后**的文本
/// （Ctrl+S 的 text 就是 `"s"`），所以 Ctrl 按下时绝不能走文本分支，否则全部
/// Ctrl 组合都会变成 `Key::Text("s")` → `translate` 返回 None → 快捷键静默失效。
/// Ctrl 组合一律交给 `key_without_modifiers()`（还原字母）；AltGr（Ctrl+Alt）
/// 仍需走文本，否则欧洲布局字符无法上屏。
pub(crate) fn map_key(event: &winit::event::KeyEvent, mods: Mods) -> Option<Key> {
    let ctrl = mods.ctrl && !mods.alt;
    if ctrl {
        if let Some(key) = ctrl_punctuation(&event.logical_key, event.physical_key) {
            return Some(key);
        }
    }
    map_key_parts(event.text.as_deref(), event.key_without_modifiers(), mods)
}

/// Ctrl 组合下的标点快捷键：`/`（源码模式）、`,`（设置）与小键盘缩放键。
/// 逻辑键与物理键都认：部分布局/IME 只给其中之一（如在 Windows 中文输入法下
/// 逻辑键可能不是字符键）。仅 Ctrl 组合调用，普通标点仍走文本分支，不被吞。
/// 小键盘 `+`/`-`/`0` 在 NumLock 开/关时逻辑键可能是 `+`/`-`/`0` 或导航键，
/// 故同时按物理键识别，缩放语义与主键盘 `Ctrl+=/-/0` 一致（DEF-T06-004）。
pub(crate) fn ctrl_punctuation(logical: &WKey, physical: PhysicalKey) -> Option<Key> {
    let logical = match logical {
        WKey::Character(c) => Some(c.as_str()),
        _ => None,
    };
    if logical == Some("/") || physical == PhysicalKey::Code(KeyCode::Slash) {
        return Some(Key::Slash);
    }
    if logical == Some(",") || physical == PhysicalKey::Code(KeyCode::Comma) {
        return Some(Key::Comma);
    }
    if logical == Some("+") || physical == PhysicalKey::Code(KeyCode::NumpadAdd) {
        return Some(Key::Equal);
    }
    if physical == PhysicalKey::Code(KeyCode::NumpadSubtract) {
        return Some(Key::Minus);
    }
    if physical == PhysicalKey::Code(KeyCode::Numpad0) {
        return Some(Key::Digit0);
    }
    None
}

/// `map_key` 的纯函数内核：文本 / 无修饰键 / 修饰键三份输入，可穷举测试。
pub(crate) fn map_key_parts(text: Option<&str>, wom: WKey, mods: Mods) -> Option<Key> {
    let ctrl = mods.ctrl && !mods.alt;
    if !ctrl {
        if let Some(t) = text {
            if !t.is_empty() && !t.chars().any(|c| c.is_control()) {
                return Some(Key::Text(t.to_string()));
            }
        }
    }
    match wom {
        WKey::Named(NamedKey::ArrowLeft) => Some(Key::Left),
        WKey::Named(NamedKey::ArrowRight) => Some(Key::Right),
        WKey::Named(NamedKey::ArrowUp) => Some(Key::Up),
        WKey::Named(NamedKey::ArrowDown) => Some(Key::Down),
        WKey::Named(NamedKey::Home) => Some(Key::Home),
        WKey::Named(NamedKey::End) => Some(Key::End),
        WKey::Named(NamedKey::PageUp) => Some(Key::PageUp),
        WKey::Named(NamedKey::PageDown) => Some(Key::PageDown),
        WKey::Named(NamedKey::Backspace) => Some(Key::Backspace),
        WKey::Named(NamedKey::Delete) => Some(Key::Delete),
        WKey::Named(NamedKey::Enter) => Some(Key::Enter),
        WKey::Named(NamedKey::Tab) => Some(Key::Tab),
        WKey::Named(NamedKey::Escape) => Some(Key::Escape),
        WKey::Named(NamedKey::F11) => Some(Key::F11),
        WKey::Named(NamedKey::Space) => Some(Key::Text(" ".into())),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("z") => Some(Key::Z),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("y") => Some(Key::Y),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("c") => Some(Key::C),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("x") => Some(Key::X),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("v") => Some(Key::V),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("s") => Some(Key::S),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("o") => Some(Key::O),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("e") => Some(Key::E),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("f") => Some(Key::F),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("h") => Some(Key::H),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("a") => Some(Key::A),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("n") => Some(Key::N),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("p") => Some(Key::P),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("r") => Some(Key::R),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("b") => Some(Key::B),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("i") => Some(Key::I),
        WKey::Character(c) if c.as_str().eq_ignore_ascii_case("k") => Some(Key::K),
        // Ctrl+0/-/= 缩放（3c-2）：无 ctrl 时这些字符的文本由上方 Text 分支承载
        WKey::Character(c) if c.as_str() == "0" => Some(Key::Digit0),
        WKey::Character(c) if c.as_str() == "-" => Some(Key::Minus),
        WKey::Character(c) if c.as_str() == "=" => Some(Key::Equal),
        _ => None,
    }
}
