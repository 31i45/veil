//! 右键上下文菜单：等价判定、上下文命中与 details/TOC 折叠。

use crate::app::App;
use crate::interaction::mermaid_body_is_empty;
use crate::paint::{active_cell_index, table_cell_start};
use crate::view::ctx_menu::{CtxKind, TableCtx};
use crate::view::{block_details_spans, ctx_menu};
use veil_core::BlockKind;

impl App {
    // ── 右键上下文菜单（2f）：选区/链接/块三类上下文 ─────────────────────────

    /// 当前右键菜单布局（关闭时仍有意义但调用方只在 open 时使用）：钳位进内容视口。
    pub(crate) fn ctx_layout(&self) -> ctx_menu::Layout {
        let vp = self.viewport();
        ctx_menu::layout(
            self.ui_state.ctx.items(),
            self.ui_state.ctx.x,
            self.ui_state.ctx.y,
            vp.x + vp.w,
            vp.y + vp.h,
            self.input_state.scale,
        )
    }

    /// 右键按下：落点在选区内保留选区，否则移动光标；链接上给出「复制链接地址」。
    /// 查找/快速打开浮层期间与 chrome 区域不弹；已打开时按新位置重开。
    pub(crate) fn on_right_click(&mut self) {
        let (mx, my) = (
            self.input_state.mouse.x as f32,
            self.input_state.mouse.y as f32,
        );
        let vp = self.viewport();
        if self.ui_state.modal.is_some() {
            return; // 模态优先：不叠加右键菜单
        }
        if self.ui_state.quick.open || self.ui_state.search.open || self.ui_state.history.open {
            return; // 模态浮层优先：不叠加右键菜单
        }
        if my < vp.y || my >= vp.y + vp.h {
            return; // 菜单栏/状态栏区域无右键菜单
        }
        self.ui_state.chrome.close();
        let Some(off) = self.hit_offset() else {
            return;
        };
        let in_sel = self
            .editor
            .selection()
            .is_some_and(|s| s.start <= off && off < s.end);
        let (kind, link, mermaid_body, insert_start, mermaid_occurrence) = if in_sel {
            (CtxKind::Selection, None, None, None, None)
        } else {
            self.editor.set_caret(off);
            self.window_state.goal_x = None;
            // 优先级：图片（单元格内也命中）→ 表格内 link → table_ctx →
            // mermaid 围栏块（带专用菜单）→ 块级 link → 普通块
            // 图片与链接共用同一份 inline 解析（原实现各解析一次整块）。
            let nodes = self.inlines_at_offset(off);
            match nodes.as_deref().and_then(|n| self.image_at_in(n, off)) {
                Some((path, missing, remote_blocked)) => {
                    if missing {
                        // 缺失图片：菜单打开时给出可见提示（DEF-T67-E1-005）。
                        self.ui_state.chrome.notify_error(
                            crate::i18n::t(crate::i18n::Key::NoticeImageMissing)
                                .replace("{}", &path),
                        );
                    }
                    (
                        CtxKind::Image {
                            path,
                            missing,
                            remote_blocked,
                        },
                        None,
                        None,
                        None,
                        None,
                    )
                }
                None => match nodes.as_deref().and_then(|n| self.link_at_in(n, off)) {
                    Some(url) => (CtxKind::Link, Some(url), None, None, None),
                    None => match self.table_ctx_at(off) {
                        Some(tc) => (CtxKind::Table(tc), None, None, None, None),
                        None => match self.plain_code_block_at(off) {
                            Some(id) => (CtxKind::CodeBlock { id }, None, None, None, None),
                            None => match self.mermaid_block_info_at(off) {
                                Some((body, body_start, _end)) if mermaid_body_is_empty(&body) => {
                                    // 空块右键也把光标落到 body 起点：模板项只在这里有意义，
                                    // 落在点击位置会破坏围栏结构。
                                    self.editor.set_caret(body_start);
                                    let occurrence = self.mermaid_occurrence_at(off);
                                    (
                                        CtxKind::MermaidEmptyBlock,
                                        None,
                                        Some(body),
                                        Some(body_start),
                                        Some(occurrence.unwrap_or(0)),
                                    )
                                }
                                Some((body, _start, _end)) => {
                                    let occurrence = self.mermaid_occurrence_at(off);
                                    (CtxKind::MermaidBlock, None, Some(body), None, occurrence)
                                }
                                None => {
                                    // Details 块优先于普通块：右键菜单给折叠/展开项。
                                    // B3：命中 details 子块时同样归到所属头块，菜单行为一致。
                                    let details_kind = self
                                        .index
                                        .blocks
                                        .iter()
                                        .find(|g| g.range.start <= off && off <= g.range.end)
                                        .and_then(|g| {
                                            let id = if matches!(&g.kind, BlockKind::Details { .. })
                                            {
                                                g.id
                                            } else {
                                                g.details_parent?
                                            };
                                            Some(CtxKind::Details {
                                                id,
                                                expanded: self
                                                    .ui_state
                                                    .expanded_details
                                                    .contains(&id),
                                            })
                                        });
                                    (
                                        details_kind.unwrap_or(CtxKind::Block),
                                        None,
                                        None,
                                        None,
                                        None,
                                    )
                                }
                            },
                        },
                    },
                },
            }
        };
        self.enter_exclusive_overlay();
        self.ui_state.ctx.open_at(mx, my, kind, link, mermaid_body);
        self.ui_state.ctx.mermaid_insert_start = insert_start;
        self.ui_state.ctx.mermaid_occurrence = mermaid_occurrence;
        self.set_ime_area();
        self.request_redraw();
    }
    /// 偏移所在表格的行列上下文：命中单元格直接取，竖线/分隔行取同一行最近单元格。
    /// 表头（及分隔行）`body_row` 为 None，只给列操作。
    fn table_ctx_at(&self, off: usize) -> Option<TableCtx> {
        let g =
            self.index.blocks.iter().find(|g| {
                g.kind == BlockKind::Table && g.range.start <= off && off <= g.range.end
            })?;
        let tbl = self.editor.session().table(g.id)?;
        let ncols = tbl.aligns.len().max(1);
        if let Some(flat) = active_cell_index(&tbl, off) {
            if flat < tbl.header.len() {
                return Some(TableCtx {
                    body_row: None,
                    col: flat,
                    ncols,
                });
            }
            let mut idx = flat - tbl.header.len();
            for (r, row) in tbl.rows.iter().enumerate() {
                if idx < row.len() {
                    return Some(TableCtx {
                        body_row: Some(r),
                        col: idx,
                        ncols,
                    });
                }
                idx -= row.len();
            }
            return None;
        }
        // 结构字符（竖线/分隔行）：按同一行最近单元格兜底
        let src = self.editor.session().text_slice(g.range)?;
        let rel = off.saturating_sub(g.range.start).min(src.len());
        let last_line = src.trim_end_matches(['\n', '\r']).matches('\n').count();
        let line_index = src[..rel].matches('\n').count().min(last_line);
        let body_row = if line_index >= 2 && line_index - 2 < tbl.rows.len() {
            Some(line_index - 2)
        } else {
            None
        };
        let mut best = (usize::MAX, 0usize);
        for c in 0..ncols {
            let d = table_cell_start(&src, line_index, c).abs_diff(rel);
            if d < best.0 {
                best = (d, c);
            }
        }
        Some(TableCtx {
            body_row,
            col: best.1,
            ncols,
        })
    }
    /// 偏移是否命中 mermaid 围栏代码块：命中返回 (剥掉围栏的 body 源码, body 绝对起点)。
    /// body 起点 = 开围栏行换行之后；无换行（未闭合且无 body）时返回 None。
    fn mermaid_block_info_at(&self, off: usize) -> Option<(String, usize, usize)> {
        let g = self.index.blocks.iter().find(|g| {
            g.range.start <= off
                && off <= g.range.end
                && (matches!(
                    &g.kind,
                    BlockKind::FencedCode(Some(l)) if l.eq_ignore_ascii_case("mermaid")
                ) || g.kind == BlockKind::Mermaid)
        })?;
        let (_, body) = self.editor.session().fenced_code_source(g.id)?;
        let src = self.editor.session().text_slice(g.range)?;
        let first_nl = src.find('\n')?;
        Some((body, g.range.start + first_nl + 1, g.range.end))
    }
    /// 左键命中空 mermaid 块：光标落到该块 body 起点，并在鼠标处打开仅含
    /// 三条模板项的菜单。返回 true 表示本次点击已被消费。
    pub(crate) fn try_open_mermaid_empty_menu(&mut self) -> bool {
        // 源码模式展示原始围栏、不出现卡片头与提示行：点击必须保持普通落光标，
        // 否则用户改源码时会被菜单劫持（与 Wave 5「源码模式无叠加」一致）。
        if self.source_mode() {
            return false;
        }
        let Some(off) = self.hit_offset() else {
            return false;
        };
        // 块间距点击也会被 hit_offset 归入上一块末尾；空块左键会弹菜单，
        // 因此要求点击 y 落在该块视觉高度内，避免块后空白误触。
        let vp = self.viewport();
        let y = self.input_state.mouse.y as f32 - vp.y + self.window_state.scroll_y;
        let inside = self
            .index
            .blocks
            .iter()
            .find(|g| {
                g.range.start <= off
                    && off <= g.range.end
                    && (matches!(
                        &g.kind,
                        BlockKind::FencedCode(Some(l)) if l.eq_ignore_ascii_case("mermaid")
                    ) || g.kind == BlockKind::Mermaid)
            })
            .is_some_and(|g| y >= g.top && y < g.top + self.block_height(g));
        if !inside {
            return false;
        }
        let Some((body, body_start, _end)) = self.mermaid_block_info_at(off) else {
            return false;
        };
        if !mermaid_body_is_empty(&body) {
            return false;
        }
        // 与普通鼠标单击落光标一致：先断组，模板插入才会成为独立撤销步。
        self.editor.break_undo_group();
        if !self.editor.set_caret(body_start) {
            return false;
        }
        self.window_state.goal_x = None;
        let (mx, my) = (
            self.input_state.mouse.x as f32,
            self.input_state.mouse.y as f32,
        );
        self.enter_exclusive_overlay();
        self.ui_state
            .ctx
            .open_at(mx, my, CtxKind::MermaidEmptyBlock, None, Some(body));
        self.ui_state.ctx.mermaid_insert_start = Some(body_start);
        self.set_ime_area();
        self.request_redraw();
        true
    }
    /// 行内 `<details>` 的 summary 点击（B3）：命中 summary 可见文本 → 切换折叠。
    /// 纯视图态：不移动光标、不写文档字节、不产生撤销步。
    fn try_toggle_inline_details_on_click(&mut self) -> bool {
        let Some(off) = self.hit_offset() else {
            return false;
        };
        let Some((id, range, kind, is_block_details)) = self
            .index
            .blocks
            .iter()
            .find(|g| !self.block_hidden(g) && g.range.start <= off && off < g.range.end)
            .map(|g| {
                (
                    g.id,
                    g.range,
                    g.kind.clone(),
                    matches!(g.kind, BlockKind::Details { .. }),
                )
            })
        else {
            return false;
        };
        // 块级 details 头块另有折叠入口；这里只处理块内行内 details。
        // （头块自身的 `<details>` 未闭合，inline 解析可能产出 Details 节点，
        //  若不排除会误把点击记到「行内折叠」集合里，块级点击就失效了。）
        if is_block_details {
            return false;
        }
        let text = self.editor.session().text_slice(range).unwrap_or_default();
        if !text.contains("<details") {
            return false;
        }
        let Some(nodes) = self.editor.session().block_inlines(id) else {
            return false;
        };
        let body = text.strip_suffix('\n').unwrap_or(&text);
        let spans = block_details_spans(&kind, body, &nodes, range);
        for s in spans {
            let Some((ss, se)) = s.summary else { continue };
            let (abs_s, abs_e) = (range.start + ss, range.start + se);
            if abs_s <= off && off < abs_e {
                let key = (id, s.key);
                if !self.ui_state.expanded_inline_details.remove(&key) {
                    self.ui_state.expanded_inline_details.insert(key);
                } else {
                    // 收起：光标若在正文内（隐藏区）则移到 summary 文本起点。
                    let caret = self.editor.caret();
                    let body = (range.start + s.body.0, range.start + s.body.1);
                    if body.0 <= caret && caret < body.1 {
                        self.editor.set_caret(abs_s);
                    }
                }
                // 折叠态进入排版键：重算几何 + 重绘（缓存按基础键自然失配）。
                self.recompute_geometry();
                self.request_redraw();
                return true;
            }
        }
        false
    }
    /// B3 兜底：光标落在 details 隐藏区（任意路径：撤销/搜索/跳转）时展开归属。
    /// 行内 details 的正文若包含光标，同样展开该行内 details。
    pub(crate) fn sync_details_at_caret(&mut self) {
        let caret = self.effective_caret();
        // 光标停在 details 闭标签行（纯 chrome，不属于任何块）：非选区状态下
        // 吸附到前一个可见块末尾，避免「光标悬空 / 画到文档尾」。
        if self.editor.selection().is_none()
            && !self
                .index
                .blocks
                .iter()
                .any(|g| g.range.start <= caret && caret <= g.range.end)
        {
            let snap = {
                let s = self.editor.session();
                let line = s.line_of_offset(caret);
                let ls = s.offset_of_line(line);
                let le = s.offset_of_line(line + 1);
                let is_close = s
                    .text_slice(veil_core::Range::new(ls, le))
                    .is_some_and(|t| t.to_ascii_lowercase().contains("</details"));
                if is_close {
                    self.index
                        .blocks
                        .iter()
                        .rev()
                        .find(|g| g.range.end <= ls && !self.block_hidden(g))
                        .and_then(|g| {
                            s.text_slice(g.range)
                                .map(|t| g.range.start + t.trim_end_matches(['\n', '\r']).len())
                        })
                } else {
                    None
                }
            };
            if let Some(target) = snap {
                self.editor.set_caret(target);
                return;
            }
        }
        let (id, range, kind, hidden) = {
            let Some(g) = self
                .index
                .blocks
                .iter()
                .find(|g| g.range.start <= caret && caret < g.range.end)
                .or_else(|| {
                    self.index
                        .blocks
                        .iter()
                        .rev()
                        .find(|g| g.range.start <= caret)
                })
            else {
                return;
            };
            (g.id, g.range, g.kind.clone(), self.block_hidden(g))
        };
        if hidden {
            let mut p = self
                .index
                .blocks
                .iter()
                .find(|b| b.id == id)
                .and_then(|b| b.details_parent);
            let mut changed = false;
            while let Some(pid) = p {
                changed |= self.ui_state.expanded_details.insert(pid);
                p = self
                    .index
                    .blocks
                    .iter()
                    .find(|b| b.id == pid)
                    .and_then(|h| h.details_parent);
            }
            if changed {
                self.recompute_geometry();
            }
            return;
        }
        let text = self.editor.session().text_slice(range).unwrap_or_default();
        if !text.contains("<details") {
            return;
        }
        let Some(nodes) = self.editor.session().block_inlines(id) else {
            return;
        };
        let body = text.strip_suffix('\n').unwrap_or(&text);
        let mut changed = false;
        for s in block_details_spans(&kind, body, &nodes, range) {
            let body = (range.start + s.body.0, range.start + s.body.1);
            if body.0 <= caret && caret < body.1 {
                changed |= self.ui_state.expanded_inline_details.insert((id, s.key));
            }
        }
        if changed {
            self.recompute_geometry();
        }
    }
    /// REN-SWEEP-001：Front Matter 的「非活动隐藏 / 光标进入显源码」是纯视图态，
    /// 不参与布局缓存键；光标进入或离开时触发一次几何重算，让块高在 0 与源码高
    /// 之间切换（块字节与解析结果不变）。
    pub(crate) fn sync_frontmatter_at_caret(&mut self) {
        let caret = self.effective_caret();
        let revealed = self.index.blocks.iter().any(|g| {
            self.block_is_frontmatter(g) && g.range.start <= caret && caret <= g.range.end
        });
        if revealed != self.ui_state.frontmatter_revealed {
            self.ui_state.frontmatter_revealed = revealed;
            self.index.geometry_stale = true;
        }
    }
    /// Details 块折叠/展开：命中 Details 块 → 根据展开态和 y 位置决定是否切换。
    /// 收起态：整块可视区（仅 summary 一行）点击都触发展开；
    /// 展开态：只 summary 行（y ∈ [top, top + line_h)）触发收起，正文区落光标。
    /// 返回 true 表示本次点击已被折叠逻辑消费（不走后续 point_caret）。
    pub(crate) fn try_toggle_details_on_click(&mut self) -> bool {
        if self.try_toggle_inline_details_on_click() {
            return true;
        }
        let Some(off) = self.hit_offset() else {
            return false;
        };
        let Some(g) = self
            .index
            .blocks
            .iter()
            .find(|g| g.range.start <= off && off <= g.range.end)
        else {
            return false;
        };
        let BlockKind::Details { .. } = &g.kind else {
            return false;
        };
        let is_expanded = self.ui_state.expanded_details.contains(&g.id);
        let vp = self.viewport();
        let y = self.input_state.mouse.y as f32 - vp.y + self.window_state.scroll_y;
        let block_h = self.block_height(g);
        if !(y >= g.top && y < g.top + block_h) {
            return false; // 点击在块后间距或更下方 → 不折叠
        }
        if !is_expanded {
            // 收起态：点击整块（只有一行可视）= 展开
            self.toggle_details(g.id);
            return true;
        }
        // 展开态：点击在 summary 行 = 收起，否则落光标。
        // y / g.top 是物理像素，`doc_line_height` 是逻辑基准，必须乘 scale；
        // 否则非 100% DPI 下 summary 行会被判成正文区，点击无法收起。
        let line_h = self.engine.doc_line_height() * self.input_state.scale;
        if y < g.top + line_h {
            self.toggle_details(g.id);
            return true;
        }
        false
    }
    /// 点击生成目录（`[TOC]`）的某一行 → 跳到对应标题；源码态或光标在块内时不拦截。
    /// 目录文本是视图派生（`toc_display_text` 一行一条目），文档字节不受点击影响。
    pub(crate) fn try_jump_toc_on_click(&mut self) -> bool {
        if self.source_mode() || self.window_state.print.is_some() {
            return false;
        }
        let Some(off) = self.hit_offset() else {
            return false;
        };
        let Some(g) = self
            .index
            .blocks
            .iter()
            .find(|g| g.range.start <= off && off <= g.range.end)
        else {
            return false;
        };
        if !g.toc_marker {
            return false;
        }
        let (id, start, end) = (g.id, g.range.start, g.range.end);
        let caret = self.effective_caret();
        if start <= caret && caret <= end {
            return false; // 光标在块内：显示 `[TOC]` 源码，按普通编辑处理
        }
        self.ensure_block(id);
        let entry = {
            let Some(m) = self.cache.layouts.get(&id) else {
                return false;
            };
            if !m.value.toc_rendered {
                return false;
            }
            m.value.line_at_layout(off.saturating_sub(start))
        };
        self.jump_to_toc_entry(entry)
    }
    /// 目录第 `entry` 行对应的标题（跳过空标题，与 `toc_entries` 同源）→ 落光标并滚动。
    fn jump_to_toc_entry(&mut self, entry: usize) -> bool {
        let mut seen = 0usize;
        let target = self.index.blocks.iter().find_map(|g| {
            if !matches!(
                g.kind,
                BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_)
            ) {
                return None;
            }
            let (_, text) = self.editor.session().heading(g.id)?;
            if text.is_empty() {
                return None;
            }
            let hit = seen == entry;
            seen += 1;
            hit.then_some(g.range.start)
        });
        let Some(off) = target else {
            return false;
        };
        if !self.editor.set_caret(off) {
            return false;
        }
        self.window_state.goal_x = None;
        self.scroll_to_caret();
        self.request_redraw();
        true
    }
}
