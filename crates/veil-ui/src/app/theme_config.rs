use super::*;

impl App {
    /// 窗口外观效果（深色标题栏/Mica）：窗口创建或主题切换时调用；无窗口/非 Win32 静默跳过。
    /// 效果失败不影响内容绘制（内容区始终为不透明底色，Win10 上即纯色外观）。
    pub(super) fn apply_window_effects(&mut self) {
        // 测试注入的原生句柄：headless 无 winit 窗口时仍可验证下发内容与时机。
        #[cfg(test)]
        if let Some(native) = self.window_state.test_native {
            self.apply_window_effects_to(native);
            return;
        }
        #[cfg(windows)]
        {
            use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
            let Some(win) = &self.window_state.window else {
                return;
            };
            let Ok(handle) = win.window_handle() else {
                return;
            };
            if let RawWindowHandle::Win32(p) = handle.as_raw() {
                self.apply_window_effects_to(crate::theme::NativeWindow { hwnd: p.hwnd.get() });
            }
        }
        #[cfg(not(windows))]
        let _ = &self.ports.effects;
    }

    /// 把窗口外观效果下发给已解析的原生窗口：深色标题栏 + 擦除色 = 当前主题底色。
    /// 与 HWND 获取解耦，使「主题切换后使用当前主题 bg」可在无窗口测试中验证。
    #[cfg(any(windows, test))]
    pub(crate) fn apply_window_effects_to(&mut self, native: crate::theme::NativeWindow) {
        self.ports
            .effects
            .apply(native, self.input_state.theme.dark);
        // 未绘制区域擦除色 = 主题底色：首帧覆盖前不会露出系统默认黑色
        self.ports
            .effects
            .set_background(native, window_erase_rgb(self.input_state.theme.bg));
    }
    /// 主题切换后刷新按颜色生成的全部缓存：主题代次递增使全部颜色相关派生缓存
    /// 按因果键失效（布局含语法高亮色，自本次起同步重排）；窗口外观同步更新。
    /// pub(crate) 供性质测试（S6 阶段 B）构造主题切换序列。
    pub(crate) fn refresh_theme_visuals(&mut self) {
        self.engine.set_syntax_colors(self.input_state.theme.syntax);
        self.engine.set_link_color(self.input_state.theme.link);
        self.engine.set_muted_color(self.input_state.theme.muted);
        // 导出样式与渲染样式同点更新：主题切换后立即导出也应拿到新配色
        self.doc.export_style = ExportStyle::from_theme(&self.input_state.theme);
        // 导出正文字族与屏内排版保持同族（引擎在设置生效时已驻留该名）。
        self.doc.export_style.font_family = self.engine.doc_face();
        self.input_state.revs.theme += 1;
        self.ui_state.chrome.clear_label_cache();
        // Mermaid 位图随主题重渲：dark 参数进渲染请求，主题切换必须清空位图/失败记忆/去重集合，
        // 下一帧 trigger_mermaid_auto 会按新 theme 重新投递本地渲染请求
        self.cache.mermaid_imgs.clear();
        self.cache.mermaid_failed.clear();
        self.mermaid_auto_requested.clear();
        self.pending_mermaid_auto.clear();
        // 代次递增后按新调色板重排/重渲：只重做可见块，几何按新高度重算
        self.refresh_index();
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        self.apply_window_effects();
        self.request_redraw();
    }

    /// 源码模式有效值：打印/导出期间恒 false（纸面永远是渲染态），
    /// 打印结束回到屏幕后按用户开关恢复。base_key 与渲染判定统一读此口。
    pub(crate) fn source_mode(&self) -> bool {
        self.input_state.source_mode && self.window_state.print.is_none()
    }

    /// 切换主题模式并持久化。切到「跟随系统」时立即重读一次系统外观与高对比度状态，
    /// 避免沿用陈旧值。高对比度开启时覆盖 light/dark 外观。
    pub(crate) fn set_theme_mode(&mut self, mode: ThemeMode) {
        if mode == ThemeMode::System {
            if let Some(dark) = self.ports.system.is_dark() {
                self.input_state.system_dark = dark;
            }
            self.input_state.high_contrast = self.ports.system.is_high_contrast();
        }
        let new_theme = if mode == ThemeMode::System && self.input_state.high_contrast {
            Theme::high_contrast()
        } else {
            Theme::of(mode, self.input_state.system_dark)
        };
        self.input_state.theme = new_theme;
        self.config.mode = mode;
        crate::app::record_diag("theme", mode.as_str());
        self.input_state.last_theme_check = None;
        self.refresh_theme_visuals();
        // 先给成功提示再落盘：保存失败时错误提示更重要，覆盖为「配置未保存」
        self.ui_state
            .chrome
            .notify(tf(Key::NoticeTheme, &[mode.label()]), NoticeKind::Success);
        self.save_config(ConfigSave::Theme);
        self.request_redraw();
    }

    /// 配置落盘：先读最新文件，只覆盖当前动作负责的字段，避免多窗口旧快照互写。
    /// 返回是否写入成功；失败时已写入可见错误提示，调用方不得再覆盖为成功提示
    /// （DEF-T10-008）。
    pub(crate) fn save_config(&mut self, part: ConfigSave) -> bool {
        let mut merged = self.config.clone();
        // 保留原文：严格 TOML 时原地编辑，注释与未知键不丢（ADR-012 / S2）。
        let raw = self.ports.config.load().ok();
        if let Some(text) = raw.as_deref() {
            if let Ok(parsed) = theme::decode_config(text.as_bytes()) {
                merged = parsed.config;
            }
        }
        match part {
            ConfigSave::Theme => merged.mode = self.config.mode,
            ConfigSave::Window => merged.window = self.config.window,
            ConfigSave::RemoteImages => {
                merged.allow_remote_images = self.config.allow_remote_images
            }
            // All: 完整覆盖所有字段（settings 模态 OK 时）
            ConfigSave::All => {
                merged = self.config.clone();
            }
        }
        let text = merged.to_toml_preserving(raw.as_deref());
        if let Err(e) = self.ports.config.save(&text) {
            self.ui_state
                .chrome
                .notify_error(tf(Key::NoticeConfigNotSaved, &[&e.to_string()]));
            eprintln!("配置保存失败: {e}");
            return false;
        }
        true
    }

    /// 跟随系统时轮询系统外观（限频）；外观/高对比度切换则重建调色板并刷新颜色缓存。
    /// WM_SYSCOLORCHANGE 不直接触发——winit 未暴露该消息；改为 1s 轮询检测。
    pub(crate) fn poll_system_theme(&mut self, now: Instant) {
        if self.input_state.theme.mode != ThemeMode::System {
            return;
        }
        if self
            .input_state
            .last_theme_check
            .is_some_and(|t| now.duration_since(t) < THEME_POLL)
        {
            return;
        }
        self.input_state.last_theme_check = Some(now);
        let Some(dark) = self.ports.system.is_dark() else {
            return;
        };
        let hc = self.ports.system.is_high_contrast();
        let old_dark = self.input_state.system_dark;
        let old_hc = self.input_state.high_contrast;
        self.input_state.system_dark = dark;
        self.input_state.high_contrast = hc;

        // 任何一项变化都需要重建主题
        if hc != old_hc || dark != old_dark {
            let new_theme = if hc {
                Theme::high_contrast()
            } else {
                Theme::of(ThemeMode::System, dark)
            };
            self.input_state.theme = new_theme;
            self.refresh_theme_visuals();
        }
    }

    /// 全局阻止/允许远程图片（视图菜单）：翻转配置并落盘，递增远程图片代次使
    /// 全部布局失配重排（本地图片缓存键不变，不触发重新读盘）。
    pub(crate) fn toggle_remote_images(&mut self) {
        self.config.allow_remote_images = !self.config.allow_remote_images;
        let saved = self.save_config(ConfigSave::RemoteImages);
        self.input_state.revs.remote_images += 1;
        self.refresh_index();
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        self.recompute_geometry();
        // 保存失败时保留 save_config 写入的「配置未保存」，不得假报开关已持久化
        // （DEF-T10-008）。
        if saved {
            self.ui_state.chrome.notify(
                if self.config.allow_remote_images {
                    t(Key::NoticeRemoteImagesAllowed)
                } else {
                    t(Key::NoticeRemoteImagesBlocked)
                },
                NoticeKind::Success,
            );
        }
        self.request_redraw();
    }
}
