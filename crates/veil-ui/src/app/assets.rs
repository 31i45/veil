use super::*;

impl App {
    /// 文档整体替换（打开/新建/外部重载/历史预览切换）后清理 Mermaid 会话态。
    ///
    /// Mermaid 位图按 `BlockId` 寻址，而 `BlockId` 只在单次文档块结构内唯一：
    /// 换文档后同一 id 可能对应另一块，若保留旧位图会「显示上一份文档的图」；
    /// 更隐蔽的是 `mermaid_imgs.contains_key` 会让新块被当成已渲染而永不请求，
    /// 旧文档的在途请求回包后也会按旧 id 写进新文档。因此换文档与换主题一样，
    /// 必须清空位图、失败记忆、去重集合与在途队列。
    pub(crate) fn clear_mermaid_session(&mut self) {
        self.cache.clear_mermaid_all();
        self.cache.mermaid_failed.clear();
        self.mermaid_auto_requested.clear();
        self.pending_mermaid_auto.clear();
    }

    /// 导出结束：把为「三端同源」临时 pin 的位图压回聚合预算内（保留当前视口）。
    pub(crate) fn trim_mermaid_cache(&mut self) {
        let pinned: std::collections::HashSet<BlockId> = {
            let visible = self.visible_index_range();
            self.index
                .blocks
                .get(visible)
                .map(|s| s.iter().map(|g| g.id).collect())
                .unwrap_or_default()
        };
        self.cache.trim_mermaid(&pinned);
    }

    /// 该 Mermaid 块是否处于「已排队 / 渲染中」：请求已投递、尚未回包且还没有位图。
    /// 绘制层据此显示轻量加载提示；回包（成功/失败）后自然返回 false。
    pub(crate) fn mermaid_block_loading(&self, id: BlockId) -> bool {
        !self.cache.mermaid_imgs.contains_key(&id)
            && self.pending_mermaid_auto.iter().any(|p| p.block_id == id)
    }

    /// 自动触发 Mermaid 实时预览：扫描所有 BlockKind::Mermaid 块，
    /// 非源码模式 + caret 不在块内 + 未请求过 → 用稳定 label 投递本地渲染器。
    /// 渲染完全在进程内完成，不产生任何网络请求。
    ///
    /// 失败记忆策略：同一 (source_hash, dark) 连续失败 ≥ MAX_MERMAID_FAIL_COUNT（3）
    /// 次才永久禁用；源码超限（> 128 KiB）不进失败记忆，允许用户编辑后自动重试。
    pub(crate) fn trigger_mermaid_auto(&mut self) {
        if self.source_mode() {
            return;
        }
        let theme_dark = self.input_state.theme.dark;
        let caret = self.effective_caret();
        let session = self.editor.session();
        /// 同一源码连续失败 N 次后永久禁用自动预览，直到源码变化或主题切换。
        const MAX_MERMAID_FAIL_COUNT: u8 = 3;

        // 视口驱动：只对可见区间（含上下各一屏 overscan）内的 Mermaid 块投递。
        // 旧实现遍历全文，200 个图块的文档在打开瞬间就排队 199 次渲染并全部驻留内存；
        // 现在滚动到附近时才请求，配合位图聚合预算（见 Cache::insert_mermaid）形成
        // 「视口工作集」上界。导出/打印仍走各自的同步补齐路径，不受此处影响。
        let visible = self.visible_index_range();
        let candidates: Vec<(BlockId, veil_core::BlockKind, veil_core::Range)> = self
            .index
            .blocks
            .get(visible)
            .map(|s| s.iter().map(|g| (g.id, g.kind.clone(), g.range)).collect())
            .unwrap_or_default();

        for (block_id, kind, range) in candidates {
            if kind != veil_core::BlockKind::Mermaid {
                continue;
            }
            // caret 在块内 → 编辑态，不自动渲染（与 math_shows_image 同逻辑）
            if range.start <= caret && caret <= range.end {
                continue;
            }
            // 源码 hash + 主题做去重键：同一 Mermaid 块同一主题只请求一次。
            // 必须用 fenced_code_source 取围栏**内容**：block range 含 ``` 围栏行，
            // 直接 text_slice 会把 fence 一起喂给 mermaid（解析失败）。
            let source = session
                .fenced_code_source(block_id)
                .map(|(_, body)| body)
                .unwrap_or_default();
            // 空块没有可渲染图形，不投递必然失败的请求。
            if source.trim().is_empty() {
                continue;
            }
            let source_hash = {
                use std::hash::{Hash, Hasher};
                let mut h = std::collections::hash_map::DefaultHasher::new();
                source.hash(&mut h);
                h.finish()
            };
            let key = (source_hash, theme_dark);
            // 已成功渲染过的块不再请求
            if self.cache.mermaid_imgs.contains_key(&block_id) {
                continue;
            }
            // 已请求过（pending）的不再重复投递（等待回包）
            if self.mermaid_auto_requested.contains(&key) {
                continue;
            }
            // 同一源码连续失败 ≥ MAX 次 → 永久禁用自动预览
            if self.cache.mermaid_failed.get(&key).copied().unwrap_or(0) >= MAX_MERMAID_FAIL_COUNT {
                continue;
            }
            // 源码超长 → 直接跳过 + 提示；不进失败记忆：
            // 用户编辑源码变小后应该能自动重试
            if source.len() > 128 * 1024 {
                self.ui_state
                    .chrome
                    .notify_error(t(Key::NoticeMermaidSourceTooLarge));
                continue;
            }

            let label = format!(
                "mermaid-auto:{:016x}",
                content_hash(format!("{source}\0{theme_dark}").as_bytes())
            );
            self.mermaid_auto_requested.insert(key);
            self.pending_mermaid_auto.push(PendingMermaidAuto {
                block_id,
                source_hash,
                label: label.clone(),
                dark: theme_dark,
            });
            self.ports.mermaid.request(label, source, theme_dark);
        }
    }

    /// 取走已完成的远程图片 + 本地 Mermaid 渲染结果。
    ///
    /// 两条管线：
    /// 1. 远程图片管线：`ports.images.poll_remote()` 取走 `ImageData`（PNG 解码后的字节）
    ///    —— 仅服务普通远程 `<img>`（用户显式允许时）。
    /// 2. Mermaid SVG 管线：`ports.mermaid.poll()` 取走本地渲染的 `MermaidImage`。
    ///
    /// 任一结果都递增 remote_images 代次并触发重排重绘。
    pub(crate) fn poll_remote_images(&mut self) {
        // —— 管线 1：远程图片（PNG/JPEG/WebP 等 ImageData） ——
        let img_results = self.ports.images.poll_remote();
        let img_had = !img_results.is_empty();
        let mut failed = false;
        for (url, result) in img_results {
            self.cache.remote_pending.remove(&url);
            match result {
                Ok(img) => {
                    self.cache.remote_failed.remove(&url);
                    self.cache.insert_remote_image(url, img);
                }
                Err(e) => {
                    // 诊断归因：保留具体失败原因（网络/解码），对齐 mermaid 分支，不静默吞错。
                    eprintln!("远程图片加载失败 {url}: {e}");
                    self.cache.remote_failed.insert(url);
                    failed = true;
                }
            }
        }

        // —— 管线 2：Mermaid 本地渲染 + resvg 光栅化 ——
        let mermaid_results = self.ports.mermaid.poll();
        // 当前可见块（含 overscan）：位图逐出时保留它们，避免「逐出→重渲」抖动。
        let pinned: std::collections::HashSet<BlockId> = {
            let visible = self.visible_index_range();
            self.index
                .blocks
                .get(visible)
                .map(|s| s.iter().map(|g| g.id).collect())
                .unwrap_or_default()
        };
        let mut mermaid_changed = false;
        // Mermaid 专属失败原因（裁剪后进状态栏）：与普通远程图片失败区分，符合 AC-7
        let mut mermaid_err: Option<String> = None;
        for (label, result) in mermaid_results {
            if let Some(pos) = self
                .pending_mermaid_auto
                .iter()
                .position(|p| p.label == label)
            {
                let pending = self.pending_mermaid_auto.remove(pos);
                match result {
                    Ok(bitmap) => {
                        let key = (pending.source_hash, pending.dark);
                        // 成功渲染后清除失败记忆：同一源码下次变更（key 变了）自然重新计时
                        self.cache.mermaid_failed.remove(&key);
                        self.mermaid_auto_requested.remove(&key);
                        self.cache.insert_mermaid(pending.block_id, bitmap, &pinned);
                        mermaid_changed = true;
                    }
                    Err(e) => {
                        // 同一 (source_hash, dark) 连续失败 N 次才永久禁用
                        let key = (pending.source_hash, pending.dark);
                        let count = self.cache.mermaid_failed.get(&key).copied().unwrap_or(0);
                        self.cache.mermaid_failed.insert(key, count + 1);
                        self.mermaid_auto_requested.remove(&key);
                        failed = true;
                        mermaid_err = Some(clip_error(&e.to_string()));
                        eprintln!("Mermaid 渲染失败 (连续第 {} 次): {e}", count + 1);
                    }
                }
            }
        }

        if failed || mermaid_changed || img_had {
            if failed {
                // Mermaid 失败优先展示其具体原因（已裁剪为单行）；普通远程图片失败用通用文案
                self.ui_state.chrome.notify_error(match mermaid_err {
                    Some(e) => tf(Key::NoticeMermaidRenderFailed, &[&e]),
                    None => t(Key::NoticeRemoteImageFailed).to_string(),
                });
            }
            self.input_state.revs.remote_images += 1;
            self.refresh_index();
            self.ensure_layouts_visible();
            self.ensure_math_visible();
            self.ensure_tables_visible();
            self.recompute_geometry();
            self.request_redraw();
        }
    }
}
