use super::*;

impl App {
    /// 记录窗口移动后的几何（尺寸沿用已存值）。`minimized` 为真时忽略事件：
    /// 最小化窗口的 Moved 坐标是 -32000 哨兵，不得写入持久化几何。
    pub(crate) fn on_window_moved(&mut self, x: i32, y: i32, minimized: bool) {
        if minimized {
            return;
        }
        let (width, height) = self.window_state.geom.or(self.config.window).map_or_else(
            || self.logical_window_size_of().unwrap_or((900, 700)),
            |g| (g.width, g.height),
        );
        self.window_state.geom = Some(WindowGeom {
            width,
            height,
            x,
            y,
        });
        self.window_state.geom_dirty = true;
    }
    pub(crate) fn win_size(&self) -> (u32, u32) {
        // 打印中：「窗口」即打印页帧（无菜单栏/状态栏），render() 产出整页帧
        if let Some(p) = &self.window_state.print {
            return (p.w.max(1), p.h.max(1));
        }
        // 测试注入的尺寸优先于无窗口默认值（打印语义已在上一分支返回，不受影响）
        #[cfg(test)]
        if let Some(size) = self.window_state.test_size {
            return size;
        }
        self.window_state
            .window
            .as_ref()
            .map(|w| {
                let s = w.inner_size();
                (s.width.max(1), s.height.max(1))
            })
            .unwrap_or((800, 600))
    }

    pub(crate) fn viewport(&self) -> Viewport {
        let (w, h) = self.win_size();
        // 打印中：内容视口 = 整帧（chrome 不绘制，无菜单栏/状态栏扣减）
        if self.window_state.print.is_some() {
            return Viewport {
                x: 0.0,
                y: 0.0,
                w: w as f32,
                h: h as f32,
            };
        }
        chrome::viewport(w, h, self.input_state.scale)
    }

    /// 当前窗口的逻辑尺寸（物理尺寸 / 缩放因子）。无窗口、物理尺寸为 0（最小化）
    /// 或缩放因子非法时返回 None——此时尺寸不可作为可持久化的几何。
    fn logical_window_size_of(&self) -> Option<(u32, u32)> {
        let window = self.window_state.window.as_ref()?;
        let scale = window.scale_factor();
        if !scale.is_finite() || scale <= 0.0 {
            return None;
        }
        let size = window.inner_size();
        if size.width == 0 || size.height == 0 {
            return None;
        }
        let w = (size.width as f64 / scale).round().max(1.0) as u32;
        let h = (size.height as f64 / scale).round().max(1.0) as u32;
        Some((w, h))
    }

    pub(crate) fn request_redraw(&self) {
        if let Some(w) = &self.window_state.window {
            w.request_redraw();
        }
    }

    /// 输入活跃信号：键按下 / 鼠标落点 / 拖选 / IME 提交 / 正文滚轮。
    /// 立即让光标回到可见态，并把闪烁周期的起点清空交由下一次 `tick` 重新起算。
    /// 只靠 `tick` 检测 caret 位移不够：Ctrl/Shift、点击原位、滚轮等输入不改变
    /// caret，光标会继续停在被隐藏的半周期里，用户感知为「闪烁响应慢」。
    pub(crate) fn note_caret_activity(&mut self) {
        // 本来可见时不需要为了闪烁重置而重绘（像素不变）；只在隐藏半周期里补帧。
        let was_hidden = !self.cursor_visible;
        self.cursor_visible = true;
        // None 而非 Some(now)：周期起点由后续 tick 的 `now` 决定，
        // 避免事件处理与下一帧之间存在时差时把到期点算偏。
        self.last_blink = None;
        if was_hidden {
            self.request_redraw();
        }
    }

    /// 闪烁是否活跃：非打印 + 无 IME 组合串。
    ///
    /// 未命名草稿（`path == None`）与已保存文档统一闪烁：首屏新开窗口没有路径，
    /// 若按路径判断会导致插入点不闪，用户无法确认编辑器已获得焦点。
    fn blink_active(&self) -> bool {
        self.window_state.print.is_none() && self.editor.preedit().is_none()
    }

    /// 窗口焦点变化（winit `WindowEvent::Focused`）：写入焦点表达状态，仅在
    /// 真的变化时请求一次重绘（失焦 → 空心插入点）。不注册任何定时器/周期回调。
    pub(crate) fn set_window_focused(&mut self, focused: bool) {
        if self.ui_state.focused != focused {
            self.ui_state.focused = focused;
            self.request_redraw();
        }
    }

    pub(crate) fn set_ime_area(&mut self) {
        let (x, y, h) = if let Some(l) = self.quick_rect() {
            // 快速打开：候选框贴过滤串末端
            let pad = quick_open::PAD * self.input_state.scale;
            let qw = quick_open::text_width(&self.ui_state.quick.query, self.input_state.scale)
                .min((l.input.w - 2.0 * pad).max(0.0));
            (l.input.x + pad + qw, l.input.y + l.input.h * 0.5, l.input.h)
        } else {
            match self.search_rect() {
                // 查找栏：候选框贴当前焦点框文本末端（文档光标被栏覆盖，不参与定位）
                Some(l)
                    if self.ui_state.search.replace_open
                        && self.ui_state.search.focus == search::Field::Replace =>
                {
                    let r = search::replace_layout(&l, self.input_state.scale);
                    let w =
                        search::text_width(&self.ui_state.search.replace, self.input_state.scale)
                            .min(r.text.w);
                    (r.text.x + w, r.row.y + r.row.h * 0.5, r.row.h)
                }
                Some(l) => {
                    let qw =
                        search::text_width(&self.ui_state.search.query, self.input_state.scale)
                            .min(l.text.w);
                    (l.text.x + qw, l.bar.y + l.bar.h * 0.5, l.bar.h)
                }
                None => self.caret_screen(),
            }
        };
        // 测试 hook：无论有没有窗口都记录坐标，供锚点正确性断言。
        #[cfg(test)]
        self.window_state.ime_area_calls.push((x, y, h));
        // 生产路径：只有有窗口才向 winit 下发；锚点纠正端口始终收到调用
        // （headless 无窗口时 hwnd = 0，产品实现直接返回），便于单测断言接线。
        let hwnd = self
            .window_state
            .window
            .as_ref()
            .and_then(|w| super::ports::window_hwnd(w))
            .unwrap_or(0);
        if let Some(w) = self.window_state.window.clone() {
            w.set_ime_cursor_area(
                PhysicalPosition::new(x as f64, y as f64),
                PhysicalSize::new(2.0, h as f64),
            );
        }
        // winit 把组合窗锚点写在光标矩形底部（y + height），候选窗却用顶部；
        // 产品层在这里用 Imm* 把两者都拉回左上角。
        self.ports
            .ime_anchor
            .correct(hwnd, x as f64, y as f64, 2.0, h as f64);
    }

    /// 打开/关闭模态时同步 IME：模态独占键盘，若 IME 仍启用，
    /// 中文输入法会先吞掉字母与 Esc，助记符和取消键都到不了弹窗。
    pub(crate) fn sync_ime_for_modal(&mut self) {
        let allowed = self.ui_state.modal.is_none() && self.ui_state.settings.is_none();
        if let Some(w) = &self.window_state.window {
            w.set_ime_allowed(allowed);
        }
        if !allowed {
            self.enter_exclusive_overlay();
        }
    }

    /// 独占覆盖层（菜单/右键/历史/预览/模态）打开的唯一收口：
    /// 组合串属于正文，覆盖层接管输入前必须立即收掉，避免残留下划线或误上屏。
    pub(crate) fn enter_exclusive_overlay(&mut self) {
        self.editor.clear_preedit();
    }

    /// 模态独占覆盖层：弹窗出现前收掉菜单/右键菜单/快速打开/查找栏，
    /// 避免弹窗下方仍可交互，也避免结论落地后浮层重新出现。
    pub(crate) fn close_lite_overlays(&mut self) {
        self.ui_state.chrome.close();
        self.ui_state.ctx.close();
        self.close_quick();
        self.close_search();
    }
}
impl App {
    /// 合并执行待处理的窗口尺寸变化（3e R2）：拖拽改尺寸时系统会连发 Resized，
    /// 逐事件 `refresh_index`（含全部块高度估算与全文统计）会让主线程积压，
    /// 后续方向键等输入被推迟。这里一帧最多重建/重排一次。
    /// 返回是否实际执行了重建。
    pub(crate) fn apply_pending_resize(&mut self) -> bool {
        if !self.window_state.resize_pending {
            return false;
        }
        self.window_state.resize_pending = false;
        // 宽度变化：换行/列宽依赖版心宽；键中的版心宽量化值随之变化，
        // 布局/光栅/表格自然失配，无需显式清缓存
        self.refresh_index();
        self.ensure_layouts_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        true
    }

    /// 时间输入的唯一入口：外部轮询、系统外观、自动保存、恢复写盘都只读调用方注入的
    /// `now`（ADR-009 决策三「时间作为输入」）。顺序不可交换：外部修改须先挂起自动保存。
    pub(crate) fn tick(&mut self, now: Instant) {
        // 首帧兜底（Task 5）：隐藏窗口的唤醒源只有这里，超时后无论如何都要显示。
        if self.window_state.startup.is_some() {
            self.settle_startup(false, now);
        }
        self.poll_external();
        self.poll_system_theme(now);
        self.trigger_mermaid_auto();
        self.poll_remote_images();
        // chrome 出场状态机（契约 §十一）：离场延迟与淡化都在这里推进。
        self.reveal_tick(now);
        // 只读浏览版本历史期间冻结所有持久化副作用：浏览不得改变文档字节，
        // 也不得在预览暂存实时编辑器时触发自动保存/恢复写盘。
        if self.ui_state.history.open {
            return;
        }
        // —— 光标闪烁：caret 移动立即重置；条件满足时每 600 ms 翻转可见性 —— //
        let caret = self.editor.caret();
        if caret != self.last_seen_caret {
            self.cursor_visible = true;
            self.last_blink = Some(now);
            // 显式补帧：不能依赖各编辑路径自带的重绘。只有光标移动、无脏块时
            // 没有任何 after_edit 调用，画面会停留在隐藏半周期的旧帧（光标没跟上）。
            // 若该位置已在最近一帧画过（编辑路径的重绘），再请求只会重复整帧。
            if self.window_state.last_painted_caret != Some(caret) {
                self.request_redraw();
            }
            self.last_seen_caret = caret;
        }
        if self.blink_active() {
            match self.last_blink {
                None => {
                    self.last_blink = Some(now);
                    self.cursor_visible = true;
                }
                Some(t) if now.duration_since(t) >= CURSOR_BLINK => {
                    self.cursor_visible = !self.cursor_visible;
                    self.last_blink = Some(now);
                    // WaitUntil 只唤醒事件循环，不会自行产生 RedrawRequested；
                    // 可见性翻转后必须显式请求重绘，否则屏幕会一直保留旧光标帧。
                    self.request_redraw();
                }
                _ => {} // 间隔未到，保持当前可见性
            }
        } else {
            // 闪烁不活跃：强制可见（preedit / 打印期间应显示）
            self.cursor_visible = true;
            self.last_blink = None;
        }
        self.maybe_autosave(now);
        self.maybe_recovery_write(now);
        self.maybe_snapshot(now);
        self.expire_notice(now);
    }

    /// 状态栏提示超时消退：同一文本从首次被看到起计时，到期清空并重绘。
    /// 错误类通知不参与超时，保留到被新通知替换或用户处理。
    fn expire_notice(&mut self, now: Instant) {
        if self.ui_state.chrome.notice.is_empty() {
            self.window_state.notice_seen = None;
            return;
        }
        if !self.ui_state.chrome.current_notice_kind().expires() {
            // 错误提示常驻：清掉计时，下一次新通知会重新计时。
            self.window_state.notice_seen = None;
            return;
        }
        let notice = &self.ui_state.chrome.notice;
        match &self.window_state.notice_seen {
            Some((text, at)) if text == notice => {
                if now.duration_since(*at) >= NOTICE_TTL {
                    self.ui_state.chrome.notice.clear();
                    self.window_state.notice_seen = None;
                    // 就地复制反馈与提示同寿：提示消退时按钮也回到「复制」。
                    self.window_state.code_copied = None;
                    self.request_redraw();
                }
            }
            _ => self.window_state.notice_seen = Some((notice.clone(), now)),
        }
    }

    /// 版本历史快照触发（N1）：30 分钟节流 + 保存前留档（`save` 内）。
    /// 稳定身份键：有路径按路径哈希，未命名草稿按本次会话 id。
    fn maybe_snapshot(&mut self, now: Instant) {
        // 基础条件：dirty + 非 hold + 非 IME（未命名草稿也允许按会话键归档）
        if !self.editor.is_dirty()
            || self.persist_state.persist.hold()
            || self.editor.preedit().is_some()
        {
            return;
        }
        // 节流：deadline 未到则跳过（None = 首次 dirty 立即触发）
        if let Some(deadline) = self.persist_state.snapshot_deadline {
            if now < deadline {
                return;
            }
        }
        let text = self.editor.session().serialize();
        if !text.is_empty() {
            // 先留档磁盘基线，再记当前缓冲：保证列表里旧版本早于新版本，
            // 也避免 30 分钟快照抢在保存留档之前造成顺序倒挂。
            let archive_notice = self.archive_baseline();
            let current_err = self
                .ports
                .snapshot
                .save_snapshot(self.doc.history_key, &text)
                .err();
            // 周期快照失败同样不可静默（release 无控制台）：状态栏留痕。
            if let Some(e) = current_err {
                eprintln!("版本快照写入失败: {e}");
                self.ui_state
                    .chrome
                    .notify_error(tf(Key::NoticeSnapshotFailed, &[&e.to_string()]));
            } else if let Some(n) = archive_notice {
                self.ui_state.chrome.notify_error(n);
            }
        }
        // 重置节流 deadline
        self.persist_state.snapshot_deadline =
            Some(now + Duration::from_secs(SNAPSHOT_INTERVAL_MIN * 60));
    }

    /// 推进全部悬停过渡（S6）：绘制前调用，paint 只读缓存后的 alpha。
    /// 目标项全部来自现有交互态，事件侧无需额外接线。
    pub(crate) fn animate(&mut self, now: Instant) {
        // 出场状态机与绘制同帧推进：paint 读到的覆盖度就是此刻的覆盖度。
        self.reveal_tick(now);
        let ui = &mut self.ui_state;
        let outline = ui.outline.hover;
        ui.outline.fade.tick(now, outline);
        let search = ui
            .search
            .pressed
            .or(ui.search.hover)
            .and_then(search::Hit::anim_index);
        ui.search.fade.tick(now, search);
        let quick = ui.quick.hover;
        ui.quick.fade.tick(now, quick);
        let ctx = ui.ctx.hover;
        ui.ctx.fade.tick(now, ctx);
        ui.chrome.anim_tick(now);
        if let Some(m) = ui.modal.as_mut() {
            let hovered = m.state.hovered;
            m.state.fade.tick(now, hovered);
        }
    }

    /// 是否仍有悬停过渡在跑（事件循环据此按帧继续重绘）。
    pub(crate) fn anim_running(&self) -> bool {
        let ui = &self.ui_state;
        ui.outline.fade.running()
            || ui.search.fade.running()
            || ui.quick.fade.running()
            || ui.ctx.fade.running()
            || ui.chrome.anim_running()
            || ui.modal.as_ref().is_some_and(|m| m.state.fade.running())
    }

    /// 动效总开关（S6）：系统「显示动画」关闭时全部立即到位（逐像素同无动效版本）。
    pub(crate) fn set_animations(&mut self, on: bool) {
        let ui = &mut self.ui_state;
        ui.outline.fade.set_enabled(on);
        ui.search.fade.set_enabled(on);
        ui.quick.fade.set_enabled(on);
        ui.ctx.fade.set_enabled(on);
        ui.chrome.set_animations(on);
        if let Some(m) = ui.modal.as_mut() {
            m.state.fade.set_enabled(on);
        }
    }
}

impl App {
    pub(crate) fn handle_window_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => {
                // 关窗只是「请求」：脏文档先挂起模态，获准后由 exit_requested 统一退出
                self.confirm_close();
            }
            WindowEvent::Resized(size) => {
                // 重建延迟到下一帧合并执行（见 `apply_pending_resize`）：
                // 事件风暴期间只置位，避免逐事件全量重建。
                // 0×0 尺寸（最小化）也要置位，但跳过 surface.resize 和 request_redraw，
                // 避免让 softbuffer 处理非法尺寸、同时防止 RedrawRequested 驱动
                // 一个仍沿用旧 frame 的 render → scroll_thumb 在 vp.h=1.0 时 panic。
                self.window_state.resize_pending = true;
                // 几何记录（3d）：最大化/最小化（0×0）/非法缩放时的尺寸不是用户想要的大小，
                // 不更新已存几何，只标记待保存；拖动/缩放期间不写盘。
                if size.width == 0 || size.height == 0 {
                    self.window_state.visible = false;
                    return;
                }
                let maximized = self
                    .window_state
                    .window
                    .as_ref()
                    .is_some_and(|w| w.is_maximized());
                if !maximized {
                    if let Some((width, height)) = self.logical_window_size_of() {
                        let (x, y) = self
                            .window_state
                            .geom
                            .or(self.config.window)
                            .map_or((0, 0), |g| (g.x, g.y));
                        self.window_state.geom = Some(WindowGeom {
                            width,
                            height,
                            x,
                            y,
                        });
                        self.window_state.geom_dirty = true;
                    }
                }
                if let (Some(s), Some(w), Some(h)) = (
                    self.window_state.surface.as_mut(),
                    NonZeroU32::new(size.width),
                    NonZeroU32::new(size.height),
                ) {
                    // 只有 resize 成功才记录尺寸：present 以该记录判断能否直接
                    // buffer_mut，失败时保持旧记录，由 present 再做一次 resize。
                    if s.resize(w, h).is_ok() {
                        self.window_state.surface_size = Some((size.width, size.height));
                    }
                }
                if !self.window_state.visible {
                    self.window_state.visible = true;
                }
                if self.window_state.startup.is_some() {
                    // 隐藏阶段：立即在新客户区尺寸上重做首帧，避免旧尺寸帧进入新客户区
                    self.try_show_first_frame();
                } else {
                    self.request_redraw();
                }
            }
            // 窗口移动（3d）：只记录物理坐标，尺寸沿用已存值（无记录时取当前逻辑尺寸），
            // 置脏位待退出时统一落盘。最小化时 Windows 会报 -32000 哨兵坐标，
            // 必须跳过，否则持久化会覆盖可用位置（DEF-T10-E1-001）。
            WindowEvent::Moved(pos) => {
                let minimized = self
                    .window_state
                    .window
                    .as_ref()
                    .is_some_and(|w| w.is_minimized() == Some(true));
                self.on_window_moved(pos.x, pos.y, minimized);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                if let Some(w) = &self.window_state.window {
                    self.input_state.set_dpi(w.scale_factor() as f32);
                }
                crate::diag::set_dpi_scale(self.input_state.scale);
                // DPI 变化：键中的 scale 量化值变化使全部按 scale 生成的缓存失配；
                // chrome 标签按旧 scale 光栅化，仍需显式作废
                self.ui_state.chrome.clear_label_cache();
                // scale 变了，几何累计均按新 scale：索引重建、可见块按新 DPI 重排
                self.refresh_index();
                self.ensure_layouts_visible();
                self.ensure_math_visible();
                self.ensure_tables_visible();
                self.recompute_geometry();
                if self.window_state.startup.is_some() {
                    // 启动期间 DPI 变化同样按新客户区重做首帧
                    self.try_show_first_frame();
                } else {
                    self.request_redraw();
                }
            }
            WindowEvent::Ime(Ime::Preedit(text, cursor)) => {
                self.note_user_input();
                self.ime_preedit(text, cursor)
            }
            WindowEvent::Ime(Ime::Commit(text)) => {
                self.note_user_input();
                self.ime_commit(text)
            }
            WindowEvent::Ime(Ime::Disabled) => self.ime_disabled(),
            // 拖放（阶段 1）：图片插入光标处；其余文件按文档打开
            WindowEvent::DroppedFile(path) => self.drop_file(path),
            WindowEvent::HoveredFile(path) => self.hover_file(Some(path)),
            WindowEvent::HoveredFileCancelled => self.hover_file(None),
            // `on_key` 经 `route_key_with_focus` 路由：无浮层时持续记录正文焦点，
            // Esc 从浮层回到正文时归还，与测试走同一入口。
            WindowEvent::KeyboardInput { event, .. } => self.on_key(&event),
            WindowEvent::ModifiersChanged(m) => {
                let s = m.state();
                self.input_state.mods = Mods {
                    ctrl: s.control_key(),
                    shift: s.shift_key(),
                    alt: s.alt_key(),
                };
            }
            WindowEvent::CursorMoved { position, .. } => {
                self.input_state.mouse = position;
                self.input_state.pointer_known = true;
                self.note_user_input();
                // 复制成功反馈只在该按钮上保留：移开即复原（提示超时也会清）。
                if self.window_state.code_copied.is_some()
                    && self.code_copy_hit() != self.window_state.code_copied
                {
                    self.window_state.code_copied = None;
                    self.request_redraw();
                }
                // 模态打开时它是唯一输入接收者：只更新悬停，不再触达其下浮层/正文
                if self.ui_state.modal.is_some() {
                    let m = (position.x as f32, position.y as f32);
                    let l = self.modal_layout();
                    let changed = self
                        .ui_state
                        .modal
                        .as_mut()
                        .is_some_and(|a| a.state.on_hover(m, &l));
                    if changed {
                        self.request_redraw();
                    }
                    self.apply_pointer();
                    return;
                }
                if self.ui_state.tables.drag.is_some() {
                    // 表格列宽拖动（B2）：视图态即时重排，不触碰文档
                    self.drag_col_to();
                } else if self.ui_state.tables.scroll_drag.is_some() {
                    // 宽表横向滚动条拖动
                    self.drag_table_scroll_to();
                } else if let Some(off) = self.ui_state.chrome.scroll_drag {
                    // 拖动滚动条：按滑块顶边换算滚动量
                    let vp = self.viewport();
                    let doc_h = self.doc_height();
                    self.window_state.goal_y = chrome::scroll_from_thumb(
                        vp,
                        doc_h,
                        self.input_state.mouse.y as f32 - off,
                        self.input_state.scale,
                    );
                    self.window_state.scroll_y = self.window_state.goal_y;
                    self.set_ime_area();
                    self.request_redraw();
                } else if self.window_state.dragging {
                    self.point_caret(true); // 拖选：扩选跟随
                } else {
                    self.update_hover();
                }
                self.apply_pointer();
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Left,
                ..
            } => {
                self.note_user_input();
                // 「退出」已不再是点击的副作用：模态结论会写 exit_requested
                self.on_left_click();
                // 鼠标改光标后刷新快照，否则 Esc 归还的是上一次键盘位置。
                if !self.keyboard_overlay_open() {
                    self.ui_state.focus_return = Some(self.doc_focus());
                }
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                self.note_user_input();
                self.on_right_click();
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Left,
                ..
            } => {
                self.window_state.dragging = false;
                self.ui_state.chrome.scroll_drag = None;
                self.ui_state.tables.scroll_drag = None;
                self.ui_state.search.pressed = None;
                self.end_col_drag();
                // 拖选结束：选区已定型，刷新快照供随后的 Esc 归还。
                if !self.keyboard_overlay_open() {
                    self.ui_state.focus_return = Some(self.doc_focus());
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                self.note_user_input();
                // 图片放大预览：滚轮只服务预览（普通=平移，Ctrl=缩放），不滚动背景文档。
                if self.ui_state.image_preview.is_some() {
                    self.image_preview_wheel(delta);
                    return;
                }
                // 模态/浮层打开时滚轮只服务浮层，绝不缩放背景文档（DEF-T07-003）。
                let overlay_open = self.overlay_blocks_background_wheel();
                if self.input_state.mods.ctrl {
                    if overlay_open {
                        return;
                    }
                    // Ctrl+滚轮 / 触控板捏合（Windows 捏合上报为带 Ctrl 的滚轮事件）：
                    // 用户缩放（3c-2），不滚动。LineDelta 一格折一档像素阈值。
                    let px = match delta {
                        MouseScrollDelta::LineDelta(_, y) => y * ZOOM_WHEEL_PX,
                        MouseScrollDelta::PixelDelta(p) => p.y as f32,
                    };
                    self.zoom_by(px);
                    return;
                }
                let d = match delta {
                    MouseScrollDelta::LineDelta(_, y) => {
                        y * 3.0 * BASE_LINE_HEIGHT * self.input_state.scale
                    }
                    MouseScrollDelta::PixelDelta(p) => p.y as f32,
                };
                self.on_wheel(d);
                // 滚轮改滚动位置后刷新快照，保证 Esc 归还的是用户最后看到的位置。
                if !self.keyboard_overlay_open() {
                    self.ui_state.focus_return = Some(self.doc_focus());
                }
            }
            WindowEvent::RedrawRequested => {
                // 先合并执行待处理尺寸变化，再绘制（一帧一次）
                self.apply_pending_resize();
                // 悬停过渡推进到当前时刻（S6）：绘制侧只读 alpha。
                self.animate(Instant::now());
                if self.window_state.startup.is_some() {
                    // 隐藏阶段的首帧：成功即显示，失败保持隐藏等兜底
                    self.try_show_first_frame();
                    return;
                }
                self.paint();
            }
            // 窗口重新获得焦点：立即校验系统外观（限频轮询最多滞后 1s，此处消除等待）
            WindowEvent::Focused(focused) => {
                // 光标焦点表达：失焦改空心框，仅在状态变化时补一次重绘（无定时器）
                self.set_window_focused(focused);
                self.on_window_focus(focused);
                if !focused {
                    return;
                }
                if !self.window_state.visible {
                    self.window_state.visible = true;
                    self.request_redraw();
                }
                self.input_state.last_theme_check = None;
                self.poll_system_theme(Instant::now());
            }
            // 窗口被系统遮挡：同样视为不可见，防止 paint 在被遮挡窗口上渲染无效帧
            WindowEvent::Occluded(occluded) => {
                self.window_state.visible = !occluded;
                if !occluded {
                    self.request_redraw();
                }
            }
            _ => {}
        }
    }

    /// 窗口焦点变化：失焦即隐藏并清理列宽拖动会话（DEF-T07-004），回焦恢复可见。
    /// 抽成方法便于无事件循环的回归测试直接驱动。
    pub(crate) fn on_window_focus(&mut self, focused: bool) {
        if !focused {
            self.window_state.visible = false;
            self.ui_state.tables.scroll_drag = None;
            self.end_col_drag();
        }
    }

    /// 模态/浮层打开时背景滚轮（含 Ctrl 缩放）必须被拦截（DEF-T07-003）。
    pub(crate) fn overlay_blocks_background_wheel(&self) -> bool {
        self.ui_state.settings.is_some()
            || self.ui_state.modal.is_some()
            || self.ui_state.quick.open
            || self.ui_state.search.open
            || self.ui_state.history.open
    }

    /// 焦点压暗是否生效：与浮层遮罩互斥，同屏只允许一层压暗（契约 §十二 第 3 条）。
    /// 模态/设置/图片预览打开时抑制压暗，避免暗色主题下 P40(102) 与 scrim(102) 叠加。
    pub(crate) fn focus_dim_layer_active(&self) -> bool {
        self.window_state.print.is_none()
            && self.ui_state.writing.focus
            && self.ui_state.modal.is_none()
            && self.ui_state.settings.is_none()
            && self.ui_state.image_preview.is_none()
    }

    /// 指针是否落在顶/底 chrome 命中带内（契约 §十一 第 4 条）。
    /// 打印态没有 chrome，恒为 false。
    pub(crate) fn chrome_pointer_in_band(&self) -> bool {
        if self.window_state.print.is_some() || !self.input_state.pointer_known {
            return false;
        }
        let (_, win_h) = self.win_size();
        let y = self.input_state.mouse.y as f32;
        let scale = self.input_state.scale;
        y < chrome::MENU_H * scale || y >= win_h as f32 - chrome::STATUS_H * scale
    }

    /// 浮层占用期间 chrome 不得离场（契约 §十一 第 4 条）。
    pub(crate) fn chrome_suppressed(&self) -> bool {
        self.window_state.print.is_some()
            || self.ui_state.modal.is_some()
            || self.ui_state.settings.is_some()
            || self.ui_state.image_preview.is_some()
            || self.ui_state.quick.open
            || self.ui_state.search.open
            || self.ui_state.history.open
            || self.ui_state.ctx.open
            || self.ui_state.chrome.is_open()
    }

    /// 推进 chrome 出场状态机；状态有变化时补一帧（退场定时唤醒的唯一落点）。
    pub(crate) fn reveal_tick(&mut self, now: Instant) {
        let before = self.ui_state.chrome.chrome_state();
        let in_band = self.chrome_pointer_in_band();
        let suppressed = self.chrome_suppressed();
        self.ui_state.chrome.reveal_tick(now, in_band, suppressed);
        if self.ui_state.chrome.chrome_state() != before || self.ui_state.chrome.anim_running() {
            self.request_redraw();
        }
    }

    /// 用户输入：刷新 chrome 离场延迟的起算点（契约 §十一 第 4 条）。
    pub(crate) fn note_user_input(&mut self) {
        self.ui_state.chrome.note_input(Instant::now());
    }

    /// 当前是否有独占键盘的浮层（含未进入 `Mode` 的模态/设置/图片预览）。
    fn keyboard_overlay_open(&self) -> bool {
        self.ui_state.modal.is_some()
            || self.ui_state.settings.is_some()
            || self.ui_state.image_preview.is_some()
            || self.mode() != Mode::Document
    }

    /// 正文焦点快照：caret/选区/滚动同源读取，避免三处各写一遍。
    fn doc_focus(&self) -> DocFocus {
        DocFocus {
            caret: self.editor.caret(),
            selection: self.editor.selection(),
            scroll: self.window_state.scroll_y,
        }
    }

    /// 键盘路由前：无浮层时刷新快照（浮层内不得覆盖，否则归还的是浮层内位置）。
    fn begin_keyboard_route(&mut self) -> bool {
        let open = self.keyboard_overlay_open();
        if !open {
            self.ui_state.focus_return = Some(self.doc_focus());
        }
        open
    }

    /// 键盘路由后：仅当「Esc 关闭了浮层」才归还正文焦点与插入点。
    /// 不做无差别归还：回车接受快速打开会换文档，此时保留新文档的焦点。
    fn end_keyboard_route(&mut self, was_open: bool, escape: bool) {
        let open = self.keyboard_overlay_open();
        if escape && was_open && !open {
            if let Some(focus) = self.ui_state.focus_return.take() {
                self.restore_doc_focus(focus);
            }
        }
        if !open {
            self.ui_state.focus_return = Some(self.doc_focus());
        }
    }

    /// 归还正文焦点：光标/选区/滚动回到打开浮层前的位置。
    /// 浮层内若改写文本（替换/恢复），失效偏移保持原样（尽力而为，不 panic）。
    fn restore_doc_focus(&mut self, focus: DocFocus) {
        let len = self.editor.session().text_len();
        let _restored = match focus.selection.filter(|r| r.end <= len) {
            Some(range) => {
                self.editor.set_caret(range.start) && self.editor.set_caret_extend(range.end)
            }
            None if focus.caret <= len => self.editor.set_caret(focus.caret),
            None => false,
        };
        // 偏移失效（浮层内改写文本）时光标保持原样，滚动仍归还到打开前位置。
        let vp = self.viewport();
        let max = chrome::max_scroll(vp, self.doc_height());
        let y = focus.scroll.clamp(0.0, max);
        self.window_state.goal_y = y;
        self.window_state.scroll_y = y;
        self.set_ime_area();
        self.request_redraw();
    }

    /// 单个内部键的路由入口（测试与事件循环共用语义）：包装 `route_key`，
    /// 让纯键盘路径也拥有与真实键盘一致的焦点记录与 Esc 归还。
    pub(crate) fn route_key_with_focus(&mut self, key: InputKey) {
        let escape = key == InputKey::Escape;
        let was_open = self.begin_keyboard_route();
        self.route_key(key);
        self.end_keyboard_route(was_open, escape);
    }

    /// 保存当前窗口几何并报告是否应关闭。Shell 据此只移除一个 WindowId。
    pub(crate) fn finish_close(&mut self) -> bool {
        if !self.window_state.exit_requested {
            return false;
        }
        if self.window_state.geom_dirty {
            let maximized = self
                .window_state
                .window
                .as_ref()
                .is_some_and(|w| w.is_maximized());
            if !maximized {
                if let Some(g) = self.window_state.geom {
                    self.config.window = Some(g);
                }
            }
            self.save_config(ConfigSave::Window);
            self.window_state.geom_dirty = false;
        }
        true
    }

    /// 取外部变更事件、校验系统外观、尝试自动保存与恢复写盘，并返回下次唤醒时刻。
    /// 「恢复/自动保存静默期终点」「监听轮询」「系统外观轮询」的较早者
    /// （干净草稿且显式主题下完全休眠）。
    pub(crate) fn next_wake(&mut self) -> Option<Instant> {
        // 窗口不可见时跳过所有周期性工作——恢复路径由 Resized/Focused/Occluded 主动 request_redraw。
        // 唯一例外是首帧隐藏阶段：必须保留一次唤醒用于兜底显示，否则窗口可能永久不可见。
        if !self.window_state.visible && self.window_state.startup.is_none() {
            return None;
        }
        let now = Instant::now();
        self.tick(now);
        // 恢复写盘（0b）：脏文档（含无路径草稿/冲突挂起）都按静默期调度——
        // 它是比自动保存更宽的最后防线
        let dirty_editing = self.editor.is_dirty() && self.editor.preedit().is_none();
        let mut next = if dirty_editing {
            let autosave_at = self
                .persist_state
                .autosave
                .deadline(self.persist_state.persist.activity());
            // 恢复快照有独立期限（最后一次真实编辑），不受自动保存失败重试影响。
            let recovery_at = self
                .persist_state
                .autosave
                .deadline(self.persist_state.persist.recovery_activity());
            match (autosave_at, recovery_at) {
                (Some(a), Some(r)) => Some(a.min(r)),
                (a, r) => a.or(r),
            }
        } else {
            None
        };
        // 恢复写失败后的退避重试
        if let Some(t) = self.persist_state.recovery_failed_at {
            let retry_at = t + crate::document::doc_state::RECOVERY_RETRY;
            next = Some(next.map_or(retry_at, |x| x.min(retry_at)));
        }
        // 系统外观只可能影响「跟随系统」模式；显式主题/无窗口时不唤醒
        if self.input_state.theme.mode == ThemeMode::System && self.window_state.window.is_some() {
            let theme_at = now + THEME_POLL;
            next = Some(next.map_or(theme_at, |t| t.min(theme_at)));
        }
        if self.doc.path.is_some() {
            let watch_at = now + WATCH_POLL;
            next = Some(next.map_or(watch_at, |t| t.min(watch_at)));
        }
        // 远程图片请求未回：周期轮询结果；全部取完即停止唤醒。
        if !self.cache.remote_pending.is_empty() {
            let remote_at = now + REMOTE_POLL;
            next = Some(next.map_or(remote_at, |t| t.min(remote_at)));
        }
        // 光标闪烁：以「最近一次翻转/活跃重置」时刻为基准算下一次到期点。
        // 若改用 now + CURSOR_BLINK，活跃信号（note_caret_activity）刚重置的周期
        // 会被推到「当前 + 600ms」，与 tick 实际起算的 last_blink 错位，翻转时刻抖动。
        // 历史面板打开时 tick 会提前返回、不会推进闪烁，此时不登记唤醒，避免
        // 陈旧的 last_blink 造成到期点已过 → 事件循环空转。
        if self.blink_active() && !self.ui_state.history.open {
            let blink_at = self
                .last_blink
                .map_or(now + CURSOR_BLINK, |t| (t + CURSOR_BLINK).max(now));
            next = Some(next.map_or(blink_at, |t| t.min(blink_at)));
        }
        // 悬停过渡（S6）：按 ~60fps 推进；帧点未到只登记唤醒，不空转重绘。
        if self.anim_running() {
            let due = self
                .window_state
                .anim_last_frame
                .map_or(now, |t| t + crate::anim::FRAME);
            if now >= due {
                self.window_state.anim_last_frame = Some(now);
                self.request_redraw();
                let frame_at = now + crate::anim::FRAME;
                next = Some(next.map_or(frame_at, |t| t.min(frame_at)));
            } else {
                next = Some(next.map_or(due, |t| t.min(due)));
            }
        }
        // chrome 出场（契约 §十一）：过渡帧由 anim_running 覆盖；只剩「离场延迟到期」
        // 需要单独登记唤醒（指针不在带内、无浮层占用时才可能离场）。
        if !self.chrome_pointer_in_band() && !self.chrome_suppressed() {
            if let Some(at) = self.ui_state.chrome.reveal_deadline(now) {
                next = Some(next.map_or(at, |t| t.min(at)));
            }
        }
        // 首帧隐藏阶段的保护时限：tick 已在此刻之前尝试过兜底显示，仍挂起则登记唤醒。
        if let Some(gate) = &self.window_state.startup {
            let at = gate.deadline();
            next = Some(next.map_or(at, |t| t.min(at)));
        }
        next
    }
}
