//! 鼠标命中、点选/双击/三击、拖选与悬停。

use crate::app::App;
use crate::chrome;
use crate::view::{ctx_menu, history, outline, quick_open, search};
use std::time::{Duration, Instant};
use veil_core::{task_span, BlockId, BlockKind};

/// 连续点击（双击/三击）的最大间隔。
const CLICK_GAP: Duration = Duration::from_millis(500);

/// 连续点击允许的位置漂移（逻辑像素）。
const CLICK_SLOP: f64 = 4.0;

impl App {
    /// 块内物理坐标 → 文档偏移：表格网格态走单元格命中（落单元格内容起点），
    /// 其余走文本布局命中。
    pub(crate) fn hit_block(
        &self,
        id: BlockId,
        kind: BlockKind,
        range: &veil_core::Range,
        x: f32,
        y: f32,
    ) -> Option<usize> {
        if kind == BlockKind::Table && self.table_shows_grid(id, range) {
            return self.cache.tables.get(&id).map(|t| t.hit(x, y));
        }
        let l = self.cache.layouts.get(&id)?;
        Some(range.start + self.engine.hit(l, x, y).min(range.len()))
    }
    /// 鼠标位置 → 文档偏移（块间空白归入下一块起始；视口顶部之上归首块）。
    pub(crate) fn hit_offset(&mut self) -> Option<usize> {
        let vp = self.viewport();
        let x = (self.input_state.mouse.x as f32 - self.content_x()).max(0.0);
        let y = (self.input_state.mouse.y as f32 - vp.y + self.window_state.scroll_y).max(0.0);
        // 文末输入空间（B5）：点击末块下方的留白 → 光标直接落文档末尾，
        // 而不是被末块的行尾钳制吸到最后一行的某个字上。
        if let Some(last) = self
            .index
            .blocks
            .iter()
            .rev()
            .find(|g| !self.block_hidden(g))
        {
            if y >= last.top + self.block_height(last) {
                return Some(self.editor.session().text_len());
            }
        }
        let (id, kind, range, top) = {
            let blocks = &self.index.blocks;
            let g = blocks
                .iter()
                .rev()
                .find(|g| !self.block_hidden(g) && g.top <= y)
                .or_else(|| blocks.iter().find(|g| !self.block_hidden(g)))?;
            (g.id, g.kind.clone(), g.range, g.top)
        };
        // 命中块可能尚未布局：先按需补齐再读缓存
        self.ensure_block(id);
        self.hit_block(id, kind, &range, x, (y - top).max(0.0))
    }
    /// 点击任务列表复选框（P3-5）：命中方框区域则切换勾选态并返回 true
    /// （光标保持原位）。方框区域 = 任务项首行、内容文本起点左侧
    /// （缩进起至尾随空格前）；激活态显源码时点击 `[ ]` 同样可切换。
    pub(crate) fn try_toggle_task(&mut self) -> bool {
        let vp = self.viewport();
        let x = self.input_state.mouse.x as f32 - self.content_x();
        let y = self.input_state.mouse.y as f32 - vp.y + self.window_state.scroll_y;
        let (id, kind, range, top) = {
            let blocks = &self.index.blocks;
            let Some(g) = blocks
                .iter()
                .rev()
                .find(|g| !self.block_hidden(g) && g.top <= y)
                .or_else(|| blocks.iter().find(|g| !self.block_hidden(g)))
            else {
                return false;
            };
            (g.id, g.kind.clone(), g.range, g.top)
        };
        let BlockKind::ListItem {
            task: Some(cur), ..
        } = kind
        else {
            return false;
        };
        self.ensure_block(id);
        let Some(l) = self.cache.layouts.get(&id) else {
            return false;
        };
        let Some(text) = self.editor.session().text_slice(range) else {
            return false;
        };
        let body = text.trim_end_matches(['\n', '\r']);
        let Some((start, state_pos, content_start, _)) = task_span(body) else {
            return false;
        };
        // 首行判定 + 方框区域：[缩进起 x, 文本起点 x)（☐ 与尾随空格均为命中区；
        // 替换段内部 doc 偏移钳到布局起点，故不得用尾随空格前偏移取右缘）
        let cy = y - top;
        let (tx, ty, th) = self.engine.caret_xy(l, content_start);
        if cy < ty || cy >= ty + th {
            return false;
        }
        let (ix, _, _) = self.engine.caret_xy(l, start);
        if x < ix || x >= tx {
            return false;
        }
        let state = veil_core::Range::new(range.start + state_pos, range.start + state_pos + 1);
        let Some(dirty) = self.editor.toggle_task(state, !cur) else {
            return false;
        };
        self.after_edit(dirty);
        true
    }
    /// 落点更新 caret。`extend` = 保留 anchor（拖选/Shift+点击）。
    pub(crate) fn point_caret(&mut self, extend: bool) {
        let Some(target) = self.hit_offset() else {
            return;
        };
        // 点击定位/拖选：即使落到同一位置（caret 不变）也要让光标恢复可见。
        self.note_caret_activity();
        if extend {
            self.editor.set_caret_extend(target);
        } else {
            self.editor.set_caret(target);
        }
        self.window_state.goal_x = None;
        self.set_ime_area();
        self.request_redraw();
    }
    /// 左键按下路由（模态 > 右键菜单 > 菜单 > 菜单栏 > 滚动条 > 状态栏 > 正文光标）。
    /// 返回值恒为 false：退出统一由模态结论写 `exit_requested`。
    /// 菜单打开时点击外部只关菜单、不移动光标。
    pub(crate) fn on_left_click(&mut self) -> bool {
        let (mx, my) = (
            self.input_state.mouse.x as f32,
            self.input_state.mouse.y as f32,
        );
        // 图片放大预览：点击遮罩关闭；点在图上保持打开（与系统看图器一致），
        // 期间不落光标、不开撤销步、不改文档。
        if self.ui_state.image_preview.is_some() {
            let inside = crate::view::image_preview::image_rect(self)
                .is_some_and(|r| mx >= r.x && mx < r.x + r.w && my >= r.y && my < r.y + r.h);
            if !inside {
                self.close_image_preview();
            }
            return false;
        }
        // 设置模态优先（优先级高于普通 modal）：只判定按钮/字段命中，遮罩/空白点击一律吞掉
        if self.ui_state.settings.is_some() {
            let l = self.settings_layout();
            let hit = self
                .ui_state
                .settings
                .as_mut()
                .and_then(|s| s.state.on_click((mx, my), &l, &mut s.form));
            if let Some(id) = hit {
                self.resolve_settings(id);
            }
            self.request_redraw();
            return false;
        }
        // 模态优先：只判定按钮命中，遮罩/空白点击一律吞掉且不关闭（须显式作答）
        if self.ui_state.modal.is_some() {
            let l = self.modal_layout();
            let hit = self
                .ui_state
                .modal
                .as_mut()
                .and_then(|a| a.state.on_click((mx, my), &l));
            if let Some(id) = hit {
                self.resolve_modal(id);
            }
            self.request_redraw();
            return false;
        }
        let scale = self.input_state.scale;
        let vp = self.viewport();
        let win_w = vp.w;
        // 弹出菜单按整个窗口高度约束（绘制同样以帧高为准），不能用正文视口高。
        let win_h = self.win_size().1 as f32;
        // 版本历史（B8a）：左侧列表 + 正文区只读预览；面板内外点击都不落正文光标
        if self.ui_state.history.open {
            let l = self.history_layout();
            let count = self.ui_state.history.entries.len();
            let top = history::first_visible(self.ui_state.history.scroll, scale);
            match history::hit(&l, top, count, mx, my, scale) {
                history::Hit::Row(i) => self.history_select(i),
                history::Hit::Action(a) => self.history_action(a),
                history::Hit::Background | history::Hit::Outside => {}
            }
            self.request_redraw();
            return false;
        }
        // 右键菜单打开中：命中项执行；其余位置（含面板内空白）关闭并吞掉
        if self.ui_state.ctx.open {
            let l = self.ctx_layout();
            let hit = ctx_menu::hit(&l, mx, my);
            if let Some(i) = hit {
                if let Some(a) = self.ui_state.ctx.action(i) {
                    self.ctx_exec(a);
                }
            }
            self.ui_state.ctx.close();
            self.request_redraw();
            return false;
        }
        if let Some(open) = self.ui_state.chrome.open {
            let recent = self.recent_labels();
            if let Some(item) = chrome::hit_popup_item_bounded(
                mx,
                my,
                open,
                scale,
                &recent,
                win_w,
                win_h,
                self.ui_state.chrome.popup_scroll,
            ) {
                if let Some(action) = chrome::action_at(open, item, &recent) {
                    // 禁用项：吞掉点击、菜单保持打开（与原生菜单一致）
                    if !chrome::action_enabled(action, self.menu_flags()) {
                        return false;
                    }
                    self.ui_state.chrome.close();
                    return self.perform_menu(action);
                }
                self.ui_state.chrome.close();
                return false;
            }
            if chrome::popup_contains_bounded(
                mx,
                my,
                open,
                scale,
                &recent,
                win_w,
                win_h,
                self.ui_state.chrome.popup_scroll,
            ) {
                return false; // 弹窗内边距：吞掉点击
            }
            self.ui_state.chrome.close();
            if let Some(m) = chrome::hit_menu_bar(mx, my, scale) {
                if m != open {
                    self.enter_exclusive_overlay();
                    self.ui_state.chrome.open = Some(m);
                }
                self.request_redraw();
                return false;
            }
            self.request_redraw();
            return false;
        }
        if let Some(m) = chrome::hit_menu_bar(mx, my, scale) {
            // 菜单与快速打开/查找栏互斥：开启菜单前先收掉轻量浮层
            self.close_quick();
            self.close_search();
            self.enter_exclusive_overlay();
            self.ui_state.chrome.toggle(m);
            self.request_redraw();
            return false;
        }
        // 快速打开浮层（阶段 1）：浮在内容与查找栏之上
        if let Some(l) = self.quick_rect() {
            let count = self.ui_state.quick.filtered.len();
            match quick_open::hit(&l, self.ui_state.quick.top, count, mx, my) {
                Some(i) => {
                    self.ui_state.quick.selected = i;
                    self.quick_accept();
                }
                None if l.panel.contains(mx, my) => {} // 面板内空白：吞掉点击
                None => self.close_quick(),            // 面板外：关闭浮层
            }
            return false;
        }
        // 查找栏（P3-3）：浮在内容之上，先于滚动条/大纲/正文命中
        if let Some(l) = self.search_rect() {
            let hit = search::hit(&l, scale, self.ui_state.search.replace_open, mx, my);
            // active 态：按下即记录，松开（app.rs 的 Released 分支）清空。
            if let Some(h) = hit {
                self.ui_state.search.pressed = Some(h);
                self.request_redraw();
            }
            match hit {
                Some(search::Hit::Close) => {
                    self.close_search();
                    return false;
                }
                Some(search::Hit::Prev) => {
                    self.search_prev();
                    return false;
                }
                Some(search::Hit::Next) => {
                    self.search_next();
                    return false;
                }
                Some(search::Hit::ToggleCase) => {
                    self.search_toggle_case();
                    return false;
                }
                Some(search::Hit::ToggleRegex) => {
                    self.search_toggle_regex();
                    return false;
                }
                Some(search::Hit::QueryText) => {
                    self.ui_state.search.focus = search::Field::Query;
                    self.set_ime_area();
                    self.request_redraw();
                    return false;
                }
                Some(search::Hit::ReplaceText) => {
                    self.ui_state.search.focus = search::Field::Replace;
                    self.set_ime_area();
                    self.request_redraw();
                    return false;
                }
                Some(search::Hit::ReplaceOne) => {
                    let _ = self.replace_current();
                    return false;
                }
                Some(search::Hit::ReplaceAll) => {
                    self.replace_all();
                    return false;
                }
                Some(search::Hit::Bar) => return false, // 栏内空白：吞掉点击
                None => {}
            }
        }
        let doc_h = self.doc_height();
        if chrome::scrollbar_hit(vp, doc_h, mx, my, scale) {
            if let Some((ty, th)) =
                chrome::scroll_thumb(vp, doc_h, self.window_state.scroll_y, scale)
            {
                if my >= ty && my < ty + th {
                    self.ui_state.chrome.scroll_drag = Some(my - ty);
                } else {
                    let dir = if my < ty { -1 } else { 1 };
                    let new = chrome::page_scroll(vp, doc_h, self.window_state.scroll_y, dir);
                    self.window_state.goal_y = new;
                    self.window_state.scroll_y = self.window_state.goal_y;
                    self.set_ime_area();
                    self.request_redraw();
                }
            }
            return false;
        }
        if my < vp.y || my >= vp.y + vp.h {
            return false; // 状态栏等 chrome 区域：不落光标
        }
        // 大纲面板：点击条目跳转；面板内其它位置吞掉点击（不落光标）
        if let Some(panel) = self.outline_rect() {
            if mx >= panel.x && mx < panel.x + panel.w {
                if let Some(i) = outline::hit_row(
                    panel,
                    self.ui_state.outline.entries.len(),
                    self.ui_state.outline.scroll,
                    scale,
                    mx,
                    my,
                ) {
                    self.jump_outline(i);
                }
                return false;
            }
        }
        // 代码块复制按钮优先于落光标：命中即复制并吞掉点击。
        if self.try_copy_code_block() {
            return false;
        }
        // Ctrl+左键：应用内跳转（`#anchor` → 脚注引用 → 定义末尾返回）优先，
        // 其余 http/https/mailto 才交给系统默认程序。必须在此提前返回——
        // 后续落光标/双击选词会移动光标、改选区，甚至开启撤销步，
        // 而「跳转/打开链接」都不应产生任何编辑副作用（文档真值保持只读）。
        if self.input_state.mods.ctrl {
            if let Some(off) = self.hit_offset() {
                let link = self.link_at(off);
                if let Some(url) = link.as_deref().filter(|u| u.trim().starts_with('#')) {
                    self.jump_to_anchor(url);
                    return false;
                }
                if self.follow_footnote_ref(off) || self.follow_footnote_back(off) {
                    return false;
                }
                if let Some(url) = link {
                    self.open_link(&url);
                    return false;
                }
            }
        }
        // 点击已渲染的图片 → 放大预览（Ctrl+点击保持原「落光标显源码」路径）。
        if !self.input_state.mods.ctrl && self.try_open_image_preview() {
            return false;
        }
        // 表格横向滚动条：位于表格底部，优先于列宽拖动与落光标。
        if self.try_start_table_scroll_drag() {
            self.request_redraw();
            return false;
        }
        // 表格列宽拖动（B2）：优先于落光标；命中分隔线则吞掉本次点击。
        if self.try_start_col_drag() {
            self.request_redraw();
            return false;
        }
        // 空 Mermaid 块提示点击：空块没有其它点击语义（无正文可选、非表格、
        // 无任务框），因此允许点击整块卡片（含提示行）触发模板菜单；非空块
        // 仍走普通落光标/双击选词，分支顺序不变。
        if self.try_open_mermaid_empty_menu() {
            return false;
        }
        // 生成目录（`[TOC]`）条目点击：跳转到对应标题。源码态/光标在块内不改写文档。
        if self.try_jump_toc_on_click() {
            return false;
        }
        // Details 块折叠/展开：收起态点击整块 = 展开（唯一交互入口）；
        // 展开态点击 summary 行 = 收起（y ∈ [top, top + line_h)），
        // 正文区点击照常落光标。优先级高于 point_caret。
        if self.try_toggle_details_on_click() {
            return false;
        }
        self.window_state.dragging = true;
        if self.try_toggle_task() {
            self.window_state.dragging = false; // 方框切换：不进入拖选
            return false;
        }
        // 与键盘移动/扩选断组对齐：鼠标单击/双击/三击落正文均开启新撤销步
        self.editor.break_undo_group();
        match self.click_count() {
            2 => self.select_word_at_mouse(),
            3 => self.select_line_at_mouse(),
            _ => self.point_caret(self.input_state.mods.shift),
        }
        false
    }
    /// 正文连续点击计数（1 单击 / 2 双击 / 3 三击）：同点（≤4 逻辑 px）且
    /// 间隔 ≤500ms 递增；三击之后继续连点则重新从单击计起。
    fn click_count(&mut self) -> u8 {
        let now = Instant::now();
        let pos = self.input_state.mouse;
        let slop = CLICK_SLOP * self.input_state.scale as f64;
        let count = match self.window_state.last_click {
            Some((t, p, n))
                if now.duration_since(t) <= CLICK_GAP
                    && (p.x - pos.x).abs() <= slop
                    && (p.y - pos.y).abs() <= slop =>
            {
                if n >= 3 {
                    1
                } else {
                    n + 1
                }
            }
            _ => 1,
        };
        self.window_state.last_click = Some((now, pos, count));
        count
    }
    /// 双击选词：命中偏移处按字符类别选中整词/空白串。
    pub(crate) fn select_word_at_mouse(&mut self) {
        let Some(off) = self.hit_offset() else {
            return;
        };
        if !self.editor.select_word_at(off) {
            return;
        }
        self.window_state.goal_x = None;
        self.set_ime_area();
        self.request_redraw();
    }
    /// 三击选行：命中偏移处选中整行（不含行尾换行）。
    pub(crate) fn select_line_at_mouse(&mut self) {
        let Some(off) = self.hit_offset() else {
            return;
        };
        if !self.editor.select_line_at(off) {
            return;
        }
        self.window_state.goal_x = None;
        self.set_ime_area();
        self.request_redraw();
    }
    /// 悬停高亮（右键菜单项 / 菜单标题 / 弹出菜单项 / 大纲条目）。
    pub(crate) fn update_hover(&mut self) {
        let (x, y) = (
            self.input_state.mouse.x as f32,
            self.input_state.mouse.y as f32,
        );
        if self.ui_state.ctx.open {
            let l = self.ctx_layout();
            let h = ctx_menu::hit(&l, x, y);
            if self.ui_state.ctx.hover != h {
                self.ui_state.ctx.hover = h;
                self.request_redraw();
            }
            self.set_hover_link(None, x, y);
            return; // 右键菜单打开时其余悬停不更新
        }
        if self.ui_state.history.open {
            let l = self.history_layout();
            let count = self.ui_state.history.entries.len();
            let top = history::first_visible(self.ui_state.history.scroll, self.input_state.scale);
            let h = history::hit(&l, top, count, x, y, self.input_state.scale);
            let hover = match h {
                history::Hit::Row(i) => Some(i),
                _ => None,
            };
            let action = match h {
                history::Hit::Action(a) => Some(a),
                _ => None,
            };
            if self.ui_state.history.hover != hover || self.ui_state.history.hover_action != action
            {
                self.ui_state.history.hover = hover;
                self.ui_state.history.hover_action = action;
                self.request_redraw();
            }
            self.ui_state.chrome.hover_menu = None;
            self.ui_state.chrome.hover_item = None;
            self.set_hover_link(None, x, y);
            return; // 历史面板打开：不更新正文/其它面板悬停
        }
        if self.ui_state.chrome.scroll_hover {
            self.ui_state.chrome.scroll_hover = false;
        }
        let menu = chrome::hit_menu_bar(x, y, self.input_state.scale);
        let popup_scroll = self.ui_state.chrome.popup_scroll;
        let item = self.ui_state.chrome.open.and_then(|open| {
            let recent = self.recent_labels();
            let (win_w, win_h) = self.win_size();
            chrome::hit_popup_item_bounded(
                x,
                y,
                open,
                self.input_state.scale,
                &recent,
                win_w as f32,
                win_h as f32,
                popup_scroll,
            )
            .map(|i| (open, i))
        });
        if self.ui_state.chrome.hover_menu != menu || self.ui_state.chrome.hover_item != item {
            self.ui_state.chrome.hover_menu = menu;
            self.ui_state.chrome.hover_item = item;
            self.request_redraw();
        }
        // 悬停最近文件项时，状态栏显示完整路径；离开后恢复原提示
        let recent_paths = &self.persist_state.recent;
        let is_recent_hover = item.and_then(|(open, i)| {
            let recent = self.recent_labels();
            chrome::action_at(open, i, &recent)
        });
        match is_recent_hover {
            Some(chrome::MenuAction::OpenRecent(idx)) if idx < recent_paths.len() => {
                if self.ui_state.chrome.saved_notice.is_none() {
                    self.ui_state.chrome.saved_notice = Some(self.ui_state.chrome.notice.clone());
                }
                self.ui_state.chrome.notice = recent_paths[idx].display().to_string();
            }
            _ => {
                if let Some(saved) = self.ui_state.chrome.saved_notice.take() {
                    self.ui_state.chrome.notice = saved;
                }
            }
        }
        // 滚动条悬停：与点击命中同一判据（轨道/滑块），拖动中也保持高亮
        let vp = self.viewport();
        let sh_bar = chrome::scrollbar_hit(vp, self.doc_height(), x, y, self.input_state.scale);
        if self.ui_state.chrome.scroll_hover != sh_bar {
            self.ui_state.chrome.scroll_hover = sh_bar;
            self.request_redraw();
        }
        let row = self.outline_rect().and_then(|p| {
            outline::hit_row(
                p,
                self.ui_state.outline.entries.len(),
                self.ui_state.outline.scroll,
                self.input_state.scale,
                x,
                y,
            )
        });
        if self.ui_state.outline.hover != row {
            self.ui_state.outline.hover = row;
            self.request_redraw();
        }
        // 查找栏按钮悬停（栏外与栏内空白均为 None/Bar，仅按钮高亮）
        let sh = self.search_rect().and_then(|l| {
            search::hit(
                &l,
                self.input_state.scale,
                self.ui_state.search.replace_open,
                x,
                y,
            )
        });
        if self.ui_state.search.hover != sh {
            self.ui_state.search.hover = sh;
            self.request_redraw();
        }
        // 快速打开候选项悬停
        let qrow = self.quick_rect().and_then(|l| {
            quick_open::hit(
                &l,
                self.ui_state.quick.top,
                self.ui_state.quick.filtered.len(),
                x,
                y,
            )
        });
        if self.ui_state.quick.hover != qrow {
            self.ui_state.quick.hover = qrow;
            self.request_redraw();
        }
        // 悬停提示（N5）：正文与表格单元格内的 Link 节点显示完整目标 URL；
        // `<abbr title>` 显示 title 文本（同一浮层样式）。模态/拖动（含表格列宽）不显示；
        // 选区覆盖、鼠标移出正文区同样清除。
        let inside = x >= vp.x && x < vp.x + vp.w && y >= vp.y && y < vp.y + vp.h;
        let (tip, tip_is_link) = if !inside
            || self.ui_state.modal.is_some()
            || self.window_state.dragging
            || self.ui_state.tables.drag.is_some()
        {
            (None, false)
        } else {
            match self.hit_offset() {
                Some(off)
                    if !self
                        .editor
                        .selection()
                        .is_some_and(|s| s.start <= off && off < s.end) =>
                {
                    // 链接与 abbr 命中共享同一份 inline 解析（原实现各解析一次整块）。
                    match self.inlines_at_offset(off) {
                        Some(nodes) => {
                            if let Some(u) = self.link_at_in(&nodes, off) {
                                (Some(crate::normalize_link_url(&u)), true)
                            } else {
                                (Self::abbr_title_in(&nodes, off).map(str::to_owned), false)
                            }
                        }
                        None => (None, false),
                    }
                }
                _ => (None, false),
            }
        };
        self.ui_state.hover_link_is_link = tip.is_some() && tip_is_link;
        self.apply_pointer();
        self.set_hover_link(tip, x, y);
    }
    /// 指针形状映射：模态/按钮/链接/大纲/快速打开 = 手型；正文 = 文本；其余 = 默认。
    /// 仅在形状变化时写窗口，避免每次鼠标移动都下发。
    pub(crate) fn apply_pointer(&mut self) {
        use winit::window::CursorIcon;
        let icon = if self.ui_state.modal.is_some() || self.ui_state.image_preview.is_some() {
            CursorIcon::Default
        } else if self.ui_state.search.hover.is_some()
            || self.ui_state.quick.hover.is_some()
            || self.ui_state.outline.hover.is_some()
            || self.code_copy_hit().is_some()
            || self.ui_state.hover_link_is_link
        {
            CursorIcon::Pointer
        } else {
            let vp = self.viewport();
            let (mx, my) = (
                self.input_state.mouse.x as f32,
                self.input_state.mouse.y as f32,
            );
            if mx >= vp.x && mx < vp.x + vp.w && my >= vp.y && my < vp.y + vp.h {
                CursorIcon::Text
            } else {
                CursorIcon::Default
            }
        };
        if self.window_state.pointer == Some(icon) {
            return;
        }
        self.window_state.pointer = Some(icon);
        if let Some(w) = &self.window_state.window {
            w.set_cursor(icon);
        }
    }
    /// 写入链接悬停态：URL 未变不重绘（鼠标在链接内移动保留首次锚点，
    /// 浮层位置稳定）；进入/离开/换链接才请求重绘。无定时器。
    fn set_hover_link(&mut self, url: Option<String>, x: f32, y: f32) {
        let same = match (&url, &self.ui_state.hover_link) {
            (None, None) => true,
            (Some(u), Some((cur, _, _))) => u == cur,
            _ => false,
        };
        if same {
            return;
        }
        self.ui_state.hover_link = url.map(|u| (u, x, y));
        self.request_redraw();
    }
}
