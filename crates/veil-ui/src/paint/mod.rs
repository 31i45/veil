//! 帧合成：背景/块内容/选区/光标与 preedit 绘制。所有输入为
//! 已排版的几何与缓存，本文件不触发重新排版（除 paint 开头的两遍收敛）。
//! 查找栏与表格网格的绘制片段在 `view::search_view` / `view::table_view`。

use crate::app::{App, WindowState};
use crate::chrome;
use crate::document::block_index::BlockGeom;
use crate::geometry::Rect;
use crate::i18n::{t, Key};
use crate::view::{
    block_details_spans, image_is_standalone, node_active, oversize_notice, Frame, ImageCaption,
    InlineAsset, InlineFold, InlineImg, LayoutEngine, LayoutKey, Memo, OverKind, UnderKind,
    MAX_BLOCK_BYTES,
};
use softbuffer::Surface;
use std::collections::HashSet;
use std::num::NonZeroU32;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;
use veil_core::{BlockId, BlockKind, HtmlTag, InlineKind, InlineNode, Range};
use winit::window::Window;

pub(crate) use crate::paint_table::{
    active_cell_index, table_cell_start, table_delete_column, table_delete_row,
    table_insert_column, table_insert_row, table_set_align,
};
#[cfg(test)]
pub(crate) use crate::paint_table::{
    join_row, parse_aligns, split_row, table_append_row, table_cell_img_seeds,
};

// 专注模式压暗强度由配置档位决定（契约 §十二：闭集 28/40/48%，默认 40%），
// 见 `tokens::alpha::focus_dim_alpha`；绘制层不再保留固定单值。

/// 待排版图片：(节点区间, url, 显式宽高, 对齐)。显式宽高仅来自 HTML
/// `<img width height>`，对齐仅来自 `<img align>`；Markdown 图片两者皆无。
struct PendingImage {
    range: Range,
    url: String,
    explicit: (Option<u32>, Option<u32>),
    align: Option<veil_core::ImageAlign>,
}

/// 拖放悬停压暗强度（阶段 1）：内容区背景覆盖，突出居中提示条。
///
/// 取契约 §5 阶梯的 40% 档（原 120，47.1%，不在阶梯内）：与专注压暗同一档，
/// 被压暗正文 ≥ 3:1；提示条自身由不透明 popup 底绘制，40% 已足够突出。
pub(crate) const DROP_DIM_ALPHA: u8 = crate::tokens::alpha::SCRIM;

/// 链接悬停浮层（N5）：视口边留白 / 锚点上方间距（逻辑像素，乘 scale）。
const LINK_TIP_EDGE: f32 = 8.0;
const LINK_TIP_GAP: f32 = 24.0;

mod decor;
mod overlay;
mod scrollbar;
mod text;

pub(crate) use decor::{paint_over_decor, paint_under_decor};
pub(crate) use overlay::{
    caret_visual, link_tip_max_text_w, link_tip_rect, truncate_link_tip, CaretVisual,
};
#[cfg(test)]
pub(crate) use text::fit_size;
pub(crate) use text::{is_remote_image_url, local_image_path};

use decor::tint;
#[cfg(test)]
use text::mermaid_display_size;
use text::{
    callout_accent, callout_icon, draw_arrow_down, draw_arrow_right, draw_task_box,
    paint_code_header, paint_empty_hint, paint_frontmatter_collapsed, paint_mermaid_loading,
};

/// present 前置条件：帧像素数与 surface 缓冲长度一致才可整块拷贝。
/// 最小化时 Resized 宽/高为 0，surface 不 resize 而帧被钳成 1×1，长度失配即丢帧。
pub(crate) fn can_present(frame_len: usize, target_len: usize) -> bool {
    frame_len == target_len
}

/// 呈现面写入端口：把 softbuffer 的 `resize` / `buffer_mut` 两步显式建模，
/// 使「先 resize 再 buffer_mut」的顺序可在无真实窗口时用假实现验证。
/// 实现方必须保证 `present_pixels` 只会在成功 `resize` 之后被调用。
pub(crate) trait PresentSink {
    /// 设置 surface 缓冲尺寸；失败返回 false（调用方放弃本帧，不得再取 buffer）。
    fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> bool;
    /// 取 buffer、校验长度、拷贝并 present。softbuffer 未 resize 时取 buffer 会 panic，
    /// 因此调用方必须先通过 `resize` 完成尺寸同步。
    fn present_pixels(&mut self, pixels: &[u32]) -> bool;
}

/// 真实 softbuffer 呈现面适配器。
pub(crate) struct SoftSurface<'a>(pub(crate) &'a mut Surface<Arc<Window>, Arc<Window>>);

impl PresentSink for SoftSurface<'_> {
    fn resize(&mut self, width: NonZeroU32, height: NonZeroU32) -> bool {
        self.0.resize(width, height).is_ok()
    }

    fn present_pixels(&mut self, pixels: &[u32]) -> bool {
        let Ok(mut target) = self.0.buffer_mut() else {
            return false;
        };
        if !can_present(pixels.len(), target.len()) {
            return false;
        }
        target.copy_from_slice(pixels);
        target.present().is_ok()
    }
}

/// 一帧的呈现前置决策（纯函数）：只在帧尺寸与客户区一致时允许触碰 surface。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SurfaceStep {
    /// 帧尺寸为 0，或帧尺寸与当前客户区不一致（窗口已变化）：本帧不呈现。
    Skip,
    /// surface 尚未设置尺寸或尺寸与帧不一致：必须先 resize 再取 buffer。
    Resize { width: u32, height: u32 },
    /// surface 尺寸已与帧一致：可直接取 buffer 呈现。
    Draw,
}

/// 决定 present 如何触碰 surface。顺序不可交换：
/// 0×0 防护 → 帧/客户区一致性（stale 检查）→ surface 尺寸同步。
/// 客户区为 None（headless）时不阻止；真实窗口的 0×0 客户区视为不可呈现。
pub(crate) fn surface_step(
    frame: (u32, u32),
    client: Option<(u32, u32)>,
    surface_size: Option<(u32, u32)>,
) -> SurfaceStep {
    if frame.0 == 0 || frame.1 == 0 {
        return SurfaceStep::Skip;
    }
    if let Some(client) = client {
        if client.0 == 0 || client.1 == 0 || client != frame {
            return SurfaceStep::Skip;
        }
    }
    match surface_size {
        Some(size) if size == frame => SurfaceStep::Draw,
        _ => SurfaceStep::Resize {
            width: frame.0,
            height: frame.1,
        },
    }
}

/// 呈现一帧：任何 `buffer_mut()` 之前必定先完成 surface 尺寸同步。
///
/// 调用顺序（回归重点）：取帧尺寸并做 0×0 防护 → stale 检查（不碰 surface）
/// → resize（失败即返回）→ 取 buffer/校验/拷贝/present。
/// `surface_size` 由调用方跨帧跟踪（softbuffer 0.4 未暴露 `size()`）。
pub(crate) fn present_frame<S: PresentSink + ?Sized>(
    frame: Option<&Frame>,
    printing: bool,
    client: Option<(u32, u32)>,
    surface: Option<&mut S>,
    surface_size: &mut Option<(u32, u32)>,
) -> bool {
    let Some(frame) = frame else {
        return false;
    };
    // 打印期间的帧是「页帧」语义（尺寸 ≠ 客户区），不得 present 到窗口
    if printing {
        return false;
    }
    let step = surface_step((frame.width, frame.height), client, *surface_size);
    if step == SurfaceStep::Skip {
        return false;
    }
    let Some(surface) = surface else {
        return false;
    };
    if let SurfaceStep::Resize { width, height } = step {
        let (Some(width), Some(height)) = (NonZeroU32::new(width), NonZeroU32::new(height)) else {
            return false;
        };
        if !surface.resize(width, height) {
            // resize 失败：surface 尺寸仍未知/不符，绝不能继续取 buffer。
            return false;
        }
        *surface_size = Some((width.get(), height.get()));
    }
    surface.present_pixels(&frame.pixels)
}

impl App {
    /// 渲染纯化（ADR-009 决策五）：产出完整帧缓冲，只读真值、只填派生缓存。
    /// 无 surface（headless）时仍能运行——`win_size()` 兜底尺寸，供幂等断言与真实像素路径测试。
    /// surface 存在性只影响 present() 侧的外部副作用。
    /// 返回 `&mut Frame` 是为了渲染外测试能继续读像素；产品层 paint() 会在 present 后归还。
    pub(crate) fn render(&mut self) -> &mut Frame {
        let (w, h) = self.win_size();
        // 首次绘制（或索引尚未建立）时补一次；其余时机由编辑/打开/resize 维护
        if self.index.blocks.is_empty() {
            self.refresh_index();
        }
        // B3：光标落在折叠 details 的隐藏区时先展开（键盘/撤销/搜索等任意路径的兜底）。
        self.sync_details_at_caret();
        // REN-SWEEP-001：光标进入/离开 Front Matter 时切换「隐藏 ↔ 显源码」。
        self.sync_frontmatter_at_caret();
        // 视口驱动惰性排版（P1b）：缓存命中时 ensure 只做键比对；仅当本轮真的
        // 新增了布局/公式/表格（geometry_stale）才需要 O(块数) 重算几何——
        // 编辑路径已在 after_edit 末尾重算过，击键后的首帧直接跳过整篇累计。
        // 估算高度偏小可能让视口底部露出未排版块，故补排后最多再收敛一轮。
        self.ensure_layouts_visible();
        self.ensure_math_visible();
        self.ensure_tables_visible();
        // 估算高度欠估的块（典型：从未排版的图片块）在重算时展开为真实高度，
        // 文档变高会让原本可见的光标掉到视口下方。此处先记录重算前的可见性，
        // 收敛后仅在「可见 → 不可见」时把光标拉回，不做无条件每帧跟随，
        // 否则用户主动滚走看别处时会被强行拽回。
        let recompute_pending = self.index.geometry_stale;
        let caret_visible_before = recompute_pending && self.caret_in_viewport();
        if recompute_pending {
            self.recompute_geometry();
            self.ensure_layouts_visible();
            self.ensure_math_visible();
            self.ensure_tables_visible();
            if self.index.geometry_stale {
                self.recompute_geometry();
            }
        }
        if caret_visible_before && !self.caret_in_viewport() {
            self.scroll_to_caret();
        }
        let base = self.base_key();
        let caret = self.effective_caret();
        // 帧缓冲跨帧复用：仅尺寸变化才重新分配（每帧只做一次底色填充）
        let mut frame = self.window_state.frame.take().unwrap_or_else(|| {
            Frame::new(
                w,
                h,
                crate::tokens::palette::surface_base(&self.input_state.theme),
            )
        });
        frame.reset(
            w,
            h,
            crate::tokens::palette::surface_base(&self.input_state.theme),
        );
        let scale = self.input_state.scale;
        let theme = self.input_state.theme;
        let vp = self.viewport();
        // 窗口缩放/文档变短后滚动量可能越界：绘制前统一钳位（滚动条与内容同源）。
        // 打印中跳过：滚动即分页断点，末页可越过 max_scroll（页尾留空由帧底色承担）。
        if self.window_state.print.is_none() {
            let max = chrome::max_scroll(vp, self.doc_height());
            self.window_state.scroll_y = self.window_state.scroll_y.clamp(0.0, max);
            self.window_state.goal_y = self.window_state.goal_y.clamp(0.0, max);
        }
        // 空文档首行引导：正文没有任何内容时补一句可开始写作的提示（打印不出现）。
        if self.window_state.print.is_none() && self.editor.session().text_len() == 0 {
            let hint_x = self.content_x();
            let hint_y = vp.y + self.engine.doc_margin_px() * scale;
            paint_empty_hint(
                &mut frame,
                &mut self.engine,
                &mut self.ui_state.chrome.labels,
                &theme,
                scale,
                hint_x,
                hint_y,
            );
        }
        // 打印中不画选区：输出为文档最终形态，不含任何交互态
        let sel = if self.window_state.print.is_none() {
            self.editor.selection()
        } else {
            None
        };
        // 只遍历视口覆盖的块（含 overscan），不再逐块判定后 continue
        let vis = self.visible_index_range();
        // 专注模式压暗需要二次遍历同一区间（主循环按值消费区间）
        let vis_focus = vis.clone();
        let inline_key = self.inline_key();
        let image_base = self.input_state.revs.image_base;
        // 超限块降级提示：内容画完后再画，避免与文本光栅/选区叠加顺序冲突
        let mut oversize: Vec<(i32, f32, usize)> = Vec::new();
        for g in &self.index.blocks[vis] {
            if self.block_hidden(g) {
                continue; // B3：折叠 details 的隐藏子块整组不渲染（非光栅裁剪）
            }
            if self.frontmatter_hidden(g, caret) {
                // REN-SWEEP-001：非活动态 Front Matter 不绘制正文，但保留一条
                // 可点击折叠条（打印态高度仍为 0，也不绘制）。
                if self.window_state.print.is_none() {
                    let sy = (vp.y + g.top - self.window_state.scroll_y).round();
                    let fh = self.block_height_with(g, base, caret);
                    let fx = self.content_x();
                    let fw = self.content_width();
                    paint_frontmatter_collapsed(
                        &mut frame,
                        &mut self.engine,
                        &mut self.ui_state.chrome.labels,
                        &theme,
                        scale,
                        fx,
                        sy,
                        fw,
                        fh,
                    );
                }
                continue;
            }
            let (id, kind, range, top) = (g.id, g.kind.clone(), g.range, g.top);
            let sy = (vp.y + top - self.window_state.scroll_y) as i32;
            if (sy as f32) >= vp.y + vp.h
                || sy + self.block_height_with(g, base, caret) as i32 <= vp.y as i32
            {
                continue; // 视口外不画（布局已缓存，光栅按需）
            }
            if self.math_shows_image(id, &range) {
                // 数学块渲染态：图整体替换文本光栅（display 公式居中）。
                // 打印态超高公式按 `math_display_size` 等比缩到一页可用高内，
                // 与块高度/命中同一口径（屏幕态 k=1，等价原尺寸 blit）。
                let img = &self.cache.math_imgs[&id].value;
                let (dw, dh) = self.math_display_size(img);
                let x =
                    (self.content_x() + ((self.content_width() - dw as f32) / 2.0).max(0.0)) as i32;
                if dw == img.width && dh == img.height {
                    frame.blit(&img.pixels, img.width, img.height, x, sy);
                } else {
                    frame.blit_scaled(&img.pixels, img.width, img.height, dw, dh, x, sy);
                }
                continue;
            }
            // 仅网格态才走表格绘制；源码模式（或光标落在结构字符上）必须落到
            // 文本光栅路径，否则表格块只会画空白并跳过原始行。
            if kind == BlockKind::Table
                && self.table_shows_grid(id, &range)
                && self.block_height_with(g, base, caret) > 0.0
            {
                // 容器内表格先画引用条（表格分支会提前 continue，装饰 match 不覆盖）。
                self.paint_quote_rails(&mut frame, g, sy);
                self.paint_table(&mut frame, id, sy);
                continue;
            }
            let Some(lk) =
                self.cache
                    .raster_key(id, &kind, range, base, caret, self.toc_layout_epoch(g))
            else {
                continue;
            };
            // 光栅只覆盖当前可见行带（块内高清坐标），并对齐到一屏高度：
            // 超高单块（10 MB 只排 64 KiB 前缀，块高可达上万像素）不再为每次击键
            // 逐字光栅化整块；滚动在同一带内复用，跨带时按带重生。
            let h_px = {
                let l = &self.cache.layouts[&id].value;
                l.height.ceil().max(1.0) as u32
            };
            let v0 = (-sy).max(0) as u32;
            let v1 = ((frame.height as i32 - sy).max(0) as u32).min(h_px);
            let band = (vp.h.round() as u32).max(1);
            let win_y0 = (v0 / band) * band;
            let win_y1 = (win_y0 + 2 * band).min(h_px).max(v1.min(h_px));
            if self.cache.raster(id, lk).is_none() || !self.cache.raster_covers(id, v0, v1) {
                let l = &self.cache.layouts[&id].value;
                let r = self.engine.rasterize_windowed(l, theme.fg, win_y0, win_y1);
                self.cache.rasters.insert(id, Memo { key: lk, value: r });
                self.cache.set_raster_window(id, (win_y0, win_y1));
            }
            let l = &self.cache.layouts[&id].value;
            if matches!(
                kind,
                BlockKind::FencedCode(_)
                    | BlockKind::IndentedCode
                    | BlockKind::HtmlBlock
                    | BlockKind::FrontMatter(_)
                    | BlockKind::Mermaid
            ) {
                let (rw, rh) = {
                    let r = &self.cache.rasters[&id].value;
                    (r.1, r.2)
                };
                let pad_x = (crate::tokens::doc::CODE_PAD_X * scale).round() as i32;
                let pad_y = (crate::tokens::doc::CODE_PAD_Y * scale).round() as i32;
                // Mermaid 块若已有位图渲染态，文本光栅只含 NBSP 占位，高度 = 位图高度。
                // 必须用 block_height_with 取整块高度（含位图撑开的部分），否则代码底色只盖占位。
                let bg_h = if matches!(kind, BlockKind::Mermaid) {
                    self.block_height_with(g, base, caret)
                } else {
                    rh as f32
                };
                frame.fill_rect(
                    self.content_x() as i32 - pad_x,
                    sy - pad_y,
                    rw + 2 * pad_x as u32,
                    (bg_h + 2.0 * pad_y as f32).max(1.0) as u32,
                    crate::tokens::palette::code_bg(&theme),
                );
            }
            // Callout（N3b）：强调色 10% 浅底色覆盖整块（含引用缩进区），文字仍后绘。
            if let Some(accent) = callout_accent(&kind, &theme) {
                let bh = self.block_height_with(g, base, caret) as u32;
                let inset = (crate::tokens::doc::QUOTE_INSET * scale) as i32;
                let x = self.content_x() as i32 - inset;
                let w = (self.content_width() as i32 + inset).max(1) as u32;
                frame.fill_rect(
                    x,
                    sy,
                    w,
                    bh,
                    tint(
                        accent,
                        crate::tokens::palette::surface_base(&theme),
                        crate::tokens::paint::CALLOUT_TINT_ALPHA,
                    ),
                );
            }
            // 查找命中高亮（P3-3）：全部命中用 hover 色，当前命中用选区色；打印不画
            if self.window_state.print.is_none() {
                self.paint_match_highlights(&mut frame, l, &range, sy);
            }
            // 选区高亮：先画底色再 blit 字形，文本保持可读
            if let Some(sel) = sel {
                let (s, e) = (sel.start.max(range.start), sel.end.min(range.end));
                if s < e {
                    for (rx, ry, rw, rh) in
                        self.engine
                            .selection_rects(l, s - range.start, e - range.start)
                    {
                        frame.fill_rect(
                            (self.content_x() + rx) as i32,
                            sy + ry as i32,
                            rw as u32,
                            rh as u32,
                            theme.sel,
                        );
                    }
                }
            }
            // 前置装饰：行内代码底色 / mark 底色 / kbd 圆角边框。在文本光栅之下绘制，
            // 折行 span 按 selection_rects 分段画，每段独立底色/边框。
            // 选区可能覆盖装饰 — 装饰在选区高亮之后、文本 blit 之前，保持可见。
            // 叠放顺序由 `UnderKind::rank()` 决定（契约 §6.2），稳定排序保留同层构造顺序。
            let cx0 = self.content_x() as i32;
            // 装饰区间已是块相对 doc 坐标（与 strikes 同源），直接交给 selection_rects。
            let mut under: Vec<(usize, usize, &UnderKind)> = l
                .decorations_under
                .iter()
                .map(|(s, e, kind)| (*s, *e, kind))
                .collect();
            under.sort_by_key(|(_, _, kind)| kind.rank());
            for (s, e, kind) in under {
                for (rx, ry, rw2, rh2) in self.engine.selection_rects(l, s, e) {
                    paint_under_decor(
                        &mut frame,
                        cx0 + (rx - 1.0) as i32,
                        sy + (ry - 1.0) as i32,
                        (rw2 + crate::tokens::paint::SELECTION_RECT_PAD_TOTAL) as u32,
                        (rh2 + crate::tokens::paint::SELECTION_RECT_PAD_TOTAL) as u32,
                        kind,
                        &theme,
                        scale,
                    );
                }
            }
            let (px, rw, rh) = &self.cache.rasters[&id].value;
            // Details 卡片底/边框必须先于文本光栅绘制，否则不透明卡片会把正文整块盖住。
            // 折叠箭头在文本之后补画（见下方块级装饰分支）。
            let details_card = if matches!(&kind, BlockKind::Details { .. }) {
                let expanded = self.ui_state.expanded_details.contains(&id);
                let bh = self.block_height_with(g, base, caret) as i32;
                // B2：展开态卡片覆盖紧随其后的子表格，视觉上仍是同一张卡片。
                let extra = if expanded {
                    self.details_children_height(g) as i32
                } else {
                    0
                };
                let cw = self.content_width() as u32;
                let cx = self.content_x() as i32;
                let pad = ((crate::tokens::doc::DETAILS_PAD * scale)
                    .max(crate::tokens::paint::DETAILS_PAD_MIN)) as i32;
                let radius = (crate::tokens::paint::DETAILS_CARD_RADIUS * scale).max(1.0);
                let card_y = sy - pad / 2;
                let card_h = bh + extra + pad;
                let card_x = cx - pad;
                let card_w = cw + 2 * pad as u32;
                let card_bg = crate::tokens::palette::details_card_bg(&theme, expanded);
                let card_border = [theme.grid[0], theme.grid[1], theme.grid[2], 255];
                frame.fill_rounded_rect(card_x, card_y, card_w, card_h as u32, radius, card_border);
                if card_w > 2 && card_h > 2 {
                    frame.fill_rounded_rect(
                        card_x + 1,
                        card_y + 1,
                        card_w - 2,
                        (card_h - 2) as u32,
                        (radius - 1.0).max(0.0),
                        card_bg,
                    );
                }
                Some((expanded, cx, cw, bh, pad))
            } else {
                None
            };
            // Details 块折叠态：只 blit summary 单行的像素高度，正文区域用卡片底遮罩。
            // 打印态恒展开（skip 折叠钳制），让正文完整渲染。
            let is_collapsed_details = self.window_state.print.is_none()
                && matches!(&kind, BlockKind::Details { .. })
                && !self.ui_state.expanded_details.contains(&id);
            let blit_h = if is_collapsed_details {
                // 折叠高度与几何同源（block_height 已含 DPI 缩放），保证 summary 行不被裁切
                (self.block_height_with(g, base, caret).round() as u32).clamp(1, *rh)
            } else {
                *rh
            };
            // 任务列表自绘方框（Task 5）：几何在排版期由行高定死（勾选前后同一矩形），
            // 勾选态只换描边色并叠对勾，不整块填充，故换字族/勾选都不改视觉尺寸。
            // 未勾选方框内部用所在块底色（Callout 浅底 / Details 卡片底），避免页面底色露出。
            let task_box_bg = if let Some(accent) = callout_accent(&kind, &theme) {
                tint(
                    accent,
                    crate::tokens::palette::surface_base(&theme),
                    crate::tokens::paint::CALLOUT_TINT_ALPHA,
                )
            } else if details_card.is_some() {
                crate::tokens::palette::details_card_bg(
                    &theme,
                    self.ui_state.expanded_details.contains(&id),
                )
            } else {
                crate::tokens::palette::surface_base(&theme)
            };
            for b in &l.task_boxes {
                draw_task_box(
                    &mut frame,
                    (self.content_x() + b.x) as i32,
                    sy + b.y as i32,
                    b.side.round() as i32,
                    b.done,
                    &theme,
                    scale,
                    task_box_bg,
                );
            }
            frame.blit(px, *rw, blit_h, self.content_x() as i32, sy);
            // 删除线（P3-4）：叠加在字形之上；cosmic-text 无原生支持，
            // 按可视行矩形在文本中线画横线（粗细随 DPI 缩放）
            for (s, e) in &l.strikes {
                for (rx, ry, rw2, rh2) in self.engine.selection_rects(l, *s, *e) {
                    let th = (scale as i32).max(1);
                    frame.fill_rect(
                        (self.content_x() + rx) as i32,
                        sy + (ry + rh2 * crate::tokens::paint::HALF) as i32 - th / 2,
                        rw2 as u32,
                        th as u32,
                        [theme.fg[0], theme.fg[1], theme.fg[2], 255],
                    );
                }
            }
            // 后置装饰：abbr 虚线下划线。画在 strikes 之后、imgs 之前。
            for &(s, e, ref kind) in &l.decorations_over {
                for (rx, ry, rw2, rh2) in self.engine.selection_rects(l, s, e) {
                    paint_over_decor(
                        &mut frame,
                        (self.content_x() + rx) as i32,
                        sy + ry as i32,
                        rw2 as u32,
                        rh2,
                        kind,
                        &theme,
                        scale,
                    );
                }
            }
            // 行内公式/图片：位置在排版期已定（PlacedImg），叠在文本光栅之上。
            // 图片按占位显示尺寸最近邻缩放（缓存保留自然尺寸，不生成缩放副本）。
            for p in &l.imgs {
                let dx = (self.content_x() + p.x) as i32;
                let dy = sy + p.y as i32;
                match &p.key {
                    InlineAsset::Math(tex) => {
                        if let Some(img) = self.cache.inline_math(tex, inline_key) {
                            frame.blit(&img.pixels, img.width, img.height, dx, dy);
                        }
                    }
                    InlineAsset::Image(key) => {
                        if let Some(img) = self.cache.image_or_remote(key, image_base) {
                            frame.blit_scaled(
                                &img.pixels,
                                img.width,
                                img.height,
                                p.width,
                                p.height,
                                dx,
                                dy,
                            );
                        }
                    }
                    InlineAsset::Mermaid(block_id_str) => {
                        // key = block_id.to_string()，转回 BlockId 查 mermaid_imgs
                        if let Ok(bid) = block_id_str.parse::<u64>() {
                            let block_id = veil_core::BlockId(bid);
                            if let Some(img) = self.cache.mermaid(block_id) {
                                frame.blit_scaled(
                                    &img.data, img.width, img.height, p.width, p.height, dx, dy,
                                );
                            }
                        }
                    }
                }
            }
            // 块级装饰（切片 12）：引用左竖条；分隔线非激活时画居中横线
            match kind {
                BlockKind::BlockQuote => {
                    let bh = self.block_height_with(g, base, caret) as u32;
                    frame.fill_rect(
                        self.content_x() as i32 - (crate::tokens::doc::QUOTE_INSET * scale) as i32,
                        sy,
                        (crate::tokens::doc::QUOTE_RAIL * scale).max(1.0) as u32,
                        bh,
                        theme.grid,
                    );
                    // REN-SWEEP-004：多层引用按层级补画次级引用条。
                    self.paint_nested_quote_rails(&mut frame, g, l, sy);
                }
                BlockKind::Admonition(_) | BlockKind::Callout(_) => {
                    // 提示块：左竖条按类型着色（引用灰条 → 语义/配置色），不改字节。
                    let bh = self.block_height_with(g, base, caret) as u32;
                    let rail_color = match callout_accent(&kind, &theme) {
                        Some([r, g, b]) => [r, g, b, 255],
                        None => theme.grid,
                    };
                    let rail_x =
                        self.content_x() as i32 - (crate::tokens::doc::QUOTE_INSET * scale) as i32;
                    frame.fill_rect(
                        rail_x,
                        sy,
                        (crate::tokens::doc::QUOTE_RAIL * scale).max(1.0) as u32,
                        bh,
                        rail_color,
                    );
                    // 图标徽标：强调色小方块 + 反色图标字形（三种通道同一图标文本）。
                    if let Some((icon, color)) = callout_icon(&kind, &theme) {
                        let sz = (crate::tokens::paint::CALLOUT_BADGE_SIZE * scale)
                            .max(crate::tokens::paint::CALLOUT_BADGE_MIN);
                        let bx = rail_x - sz as i32 - (2.0 * scale) as i32;
                        let radius = (crate::tokens::paint::CALLOUT_BADGE_RADIUS * scale).max(1.0);
                        frame.fill_rounded_rect(
                            bx,
                            sy,
                            sz as u32,
                            sz as u32,
                            radius,
                            [color[0], color[1], color[2], 255],
                        );
                        let ink = crate::tokens::palette::surface_base(&theme);
                        let ink = [ink[0], ink[1], ink[2]];
                        if let Some(lab) = self.ui_state.chrome.labels.get_or_insert(
                            &mut self.engine,
                            icon,
                            ink,
                            scale,
                        ) {
                            frame.blit(
                                &lab.pixels,
                                lab.w,
                                lab.h,
                                bx + ((sz - lab.w as f32) / 2.0).round() as i32,
                                sy + ((sz - lab.h as f32) / 2.0).round() as i32,
                            );
                        }
                    }
                }
                BlockKind::Details { .. } => {
                    // 卡片底/边框已在文本光栅之前绘制；这里只补折叠箭头（▶ 收起 / ▼ 展开）。
                    if let Some((expanded, cx, cw, bh, pad)) = details_card {
                        let arrow_size = (crate::tokens::paint::DETAILS_ARROW_SIZE * scale)
                            .max(crate::tokens::paint::DETAILS_ARROW_MIN)
                            as i32;
                        let arrow_x = cx + cw as i32 - arrow_size - pad;
                        let arrow_cy = sy + bh / 2;
                        if expanded {
                            draw_arrow_down(&mut frame, arrow_x, arrow_cy, arrow_size, theme.fg);
                        } else {
                            draw_arrow_right(&mut frame, arrow_x, arrow_cy, arrow_size, theme.fg);
                        }
                    }
                }
                BlockKind::FencedCode(_) => {
                    if let Some(h) = self.code_header_layout(g) {
                        let content_x = self.content_x();
                        paint_code_header(
                            &mut frame,
                            &mut self.engine,
                            &mut self.ui_state.chrome.labels,
                            &h,
                            &theme,
                            scale,
                            content_x,
                        );
                    }
                }
                BlockKind::ThematicBreak if !node_active(range, caret) => {
                    let bh = self.block_height_with(g, base, caret);
                    frame.fill_rect(
                        self.content_x() as i32,
                        sy + (bh * crate::tokens::paint::HALF) as i32,
                        self.content_width().max(1.0) as u32,
                        1,
                        theme.grid,
                    );
                }
                BlockKind::Math => {
                    // 渲染失败降级源码：在块右上角补一行次要提示（失败不再静默）。
                    if let Some(hint) = self.math_failure_notice(id, &range) {
                        let right = self.content_x() + self.content_width();
                        if let Some(lab) = self.ui_state.chrome.labels.get_or_insert(
                            &mut self.engine,
                            t(hint),
                            theme.danger,
                            scale,
                        ) {
                            let x = (right - lab.w as f32).round() as i32;
                            frame.blit(&lab.pixels, lab.w, lab.h, x, sy);
                        }
                    }
                }
                BlockKind::Mermaid
                    if self.window_state.print.is_none() && self.mermaid_block_loading(id) =>
                {
                    // 已排队/渲染中：块右上角轻量胶囊，回包后自动消失（失败态仍显示源码）。
                    let (cx, cw) = (self.content_x(), self.content_width());
                    paint_mermaid_loading(
                        &mut frame,
                        &mut self.engine,
                        &mut self.ui_state.chrome.labels,
                        &theme,
                        scale,
                        cx,
                        cw,
                        sy,
                    );
                }
                _ => {}
            }
            if l.truncated {
                oversize.push((sy, l.height, l.full_len));
            }
        }
        // 打印续页（R2）：页首落在表格内部时，整页内容已按 scroll_y 下移表头高；
        // 顶部先铺整页宽纸色盖住上一行残影，再重绘该表表头行（表宽可能窄于页宽）。
        if let Some(r) = self
            .window_state
            .print
            .as_ref()
            .and_then(|p| p.resume.clone())
        {
            let bg = crate::tokens::palette::surface_base(&theme);
            let band = r.height.ceil().max(1.0) as u32;
            frame.fill_rect(0, 0, frame.width, band, bg);
            self.paint_repeated_table_header(&mut frame, r.table, 0);
        }
        // 专注模式（阶段 1）：非光标块整体压暗（背景色半透明覆盖，内容与装饰一并变淡）。
        // 只读视觉，不动真值与派生缓存；当前块保持原样，光标随后绘制仍清晰。打印不压暗。
        if self.window_state.print.is_none() && self.ui_state.writing.focus {
            let focused = self.caret_block_index().map(|i| self.index.blocks[i].id);
            let dim = {
                let bg = crate::tokens::palette::surface_base(&theme);
                // 档位取自配置闭集 {28,40,55}%，默认 40%（契约 §十二）。
                let alpha = crate::tokens::alpha::focus_dim_alpha(self.config.focus_dim_percent);
                [bg[0], bg[1], bg[2], alpha]
            };
            for g in &self.index.blocks[vis_focus] {
                if focused == Some(g.id) {
                    continue;
                }
                let sy = (vp.y + g.top - self.window_state.scroll_y) as i32;
                let h = self.block_height_with(g, base, caret).ceil() as u32;
                frame.fill_rect(0, sy, vp.w.ceil() as u32, h.max(1), dim);
            }
        }
        // 超限块降级提示：块高已含提示行，画在文本之后、光标/选区之上
        let notice_x = self.content_x().round() as i32;
        for (sy, bh, full) in oversize {
            let notice = oversize_notice(full);
            let mid = sy as f32 + bh - self.engine.doc_line_height() * scale / 2.0;
            if let Some(l) = self.ui_state.chrome.labels.get_or_insert(
                &mut self.engine,
                &notice,
                theme.muted,
                scale,
            ) {
                frame.blit(
                    &l.pixels,
                    l.w,
                    l.h,
                    notice_x,
                    (mid - l.h as f32 / 2.0).round() as i32,
                );
            }
        }
        // 光标/浮层/chrome 只在屏幕语义下绘制；打印帧 = 纯文档内容（3b）
        if self.window_state.print.is_none() {
            let (line, col) = self.editor.session().line_col(caret).unwrap_or((1, 1));
            let dirty = self.history_live_dirty();
            let external = self.external_state();
            let doc_h = self.doc_height();
            // 查找栏/版本历史打开时文档只读：光标与 preedit 均由浮层承接，不画在正文
            if !self.ui_state.search.open && !self.ui_state.history.open {
                self.paint_caret_and_preedit(&mut frame);
            }
            // 大纲面板（P3-2）：内容之后、chrome 之前（标题区/状态栏覆盖上溢行）
            self.paint_outline(&mut frame);
            // 版本历史（B8a）：左侧快照列表；右侧正文区即只读预览
            self.paint_history(&mut frame);
            // 查找栏（P3-3）：浮在内容/大纲之上、chrome 之前的最后一层内容装饰
            self.paint_search(&mut frame);
            // 快速打开（阶段 1）：浮在查找栏之上
            self.paint_quick(&mut frame);
            // 右键菜单（2f）：浮在全部内容浮层之上、chrome 之前
            self.paint_ctx_menu(&mut frame);
            // 链接悬停提示（N5）：正文之后、chrome 之前的轻量浮层
            self.paint_link_tooltip(&mut frame);
            // 拖放悬停提示（阶段 1）：浮在最上层内容装饰
            self.paint_drop_hint(&mut frame);
            // chrome 最后绘制（不透明覆盖内容；滚动条区保留给状态栏行列）
            let recent = self.recent_labels();
            let flags = self.menu_flags();
            self.ui_state.chrome.paint(
                &mut frame,
                &mut self.engine,
                vp,
                scale,
                &theme,
                self.doc.path.as_deref(),
                dirty,
                external,
                self.persist_state.last_saved_hhmm.as_deref(),
                self.ui_state.writing.words,
                line,
                col,
                doc_h,
                self.window_state.scroll_y,
                &recent,
                flags,
            );
            // L2 命中刻度：滚动条之后绘制，叠在轨道/滑块上（只作位置提示）
            self.paint_search_ticks(&mut frame, vp);
        }
        // 应用内设置模态（优先级高于普通 modal）：覆盖菜单栏与状态栏的最后一层；打印帧不含遮罩
        if self.ui_state.image_preview.is_some() && self.window_state.print.is_none() {
            crate::view::image_preview::paint(self, &mut frame);
        } else if self.ui_state.settings.is_some() && self.window_state.print.is_none() {
            self.paint_settings(&mut frame);
        } else if self.ui_state.modal.is_some() && self.window_state.print.is_none() {
            self.paint_modal(&mut frame);
        }
        // 视口驱动缓存回收：paint 帧末尾把 rasters/layouts/tables 从"全部累积"剪到
        // "可见区间 + caret 块 + 块级公式图"量级，防止滚动过程中内存持续增长。
        // 滚动是纯 view-only 操作，不触发 refresh_index → prune_alive，光栅累积永不回收。
        let vp_range = self.visible_index_range();
        let mut keep: HashSet<BlockId> = self.index.blocks[vp_range].iter().map(|g| g.id).collect();
        if let Some(i) = self.caret_block_index() {
            keep.insert(self.index.blocks[i].id);
        }
        keep.extend(self.cache.math_imgs.keys().copied());
        self.cache.prune_viewport(&keep, &base);
        // 记录本帧画出的光标位置：`tick` 据此避免为同一次光标移动再补一帧。
        self.window_state.last_painted_caret = Some(self.editor.caret());
        // 归还缓冲供下一帧复用；返回 &mut Frame 供产品层 present() 与测试断言
        self.window_state.frame = Some(frame);
        // 首帧已产出：停止后台语法预热，剩余语言的编译 CPU 不再进入交互期。
        crate::view::highlight::stop_syntax_prewarm();
        self.window_state.frame.as_mut().unwrap()
    }

    /// 呈现分离（ADR-009 决策五）：唯一产生外部副作用的出口。
    /// 从 self.window_state.frame 取缓冲，拷进 surface 并 present；返回是否成功上屏。
    /// 无 surface（headless）、打印页帧、尺寸仍未对齐时返回 false。
    ///
    /// surface 与客户区尺寸不一致时按当前帧尺寸重建后再拷：softbuffer 只对自身缓冲
    /// 尺寸 BitBlt、不会拉伸，沿用旧尺寸会把右下留在未擦除状态（启动黑块）。
    pub(crate) fn present(&mut self) -> bool {
        let WindowState {
            frame,
            print,
            window,
            surface,
            surface_size,
            ..
        } = &mut self.window_state;
        let client = window.as_ref().map(|win| {
            let size = win.inner_size();
            (size.width, size.height)
        });
        let mut sink = surface.as_mut().map(SoftSurface);
        present_frame(
            frame.as_ref(),
            print.is_some(),
            client,
            sink.as_mut().map(|s| s as &mut dyn PresentSink),
            surface_size,
        )
    }

    /// 帧合成完整路径：render → present。产品层事件循环 Redraw 分支唯一调用。
    pub(crate) fn paint(&mut self) {
        let started = std::time::Instant::now();
        let _ = self.render();
        let _ = self.present();
        crate::perf::frame(started.elapsed());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &str = "| a | b |\n| --- | --- |\n| c | d |\n";
    const TABLE_2X2_ALIGNED: &str = "| a | b |\n| :-- | --: |\n| c | d |\n| e | f |\n";

    #[test]
    fn table_html_image_seed_never_strips_visible_alt() {
        let doc =
            "| 左 <img src=\"a.png\" alt=\"HTMLalt\"> 右 | ![MDalt](b.png) |\n| --- | --- |\n";
        let session = veil_core::Session::open(doc);
        let (id, _, _) = session.blocks()[0];
        let table = session.table(id).unwrap();
        let seeds = table_cell_img_seeds(&session, &table, u32::MAX);
        assert!(seeds[&0][0].alt.is_none(), "HTML alt 不得成为删除区间");
        assert!(seeds[&1][0].alt.is_some(), "Markdown alt 才可按区间去重");
        assert_eq!(table.header[0].text, "左 HTMLalt 右");
    }

    #[test]
    fn task_box_center_stays_background_when_checked() {
        // 勾选只换描边色 + 叠对勾，不整块填充：中心像素两态都应是底色，
        // 避免「选中框看起来比未选中框大」（issue #7）。
        let theme = crate::theme::Theme::high_contrast();
        let bg = [250u8, 250, 245, 255];
        for done in [false, true] {
            let mut f = Frame::new(40, 40, bg);
            draw_task_box(&mut f, 5, 5, 20, done, &theme, 1.0, bg);
            assert_eq!(f.get(15, 15), bg, "任务框中心不得填充实色（done={done}）");
            let border = f.get(5, 15);
            let expected = if done { theme.accent_fg } else { theme.muted };
            assert_eq!(
                [border[0], border[1], border[2]],
                expected,
                "描边颜色只由勾选态决定（done={done}）"
            );
        }
    }

    #[test]
    fn caret_visual_marks_focus_state() {
        assert_eq!(caret_visual(true), CaretVisual::Solid, "聚焦：实心插入点");
        assert_eq!(caret_visual(false), CaretVisual::Hollow, "失焦：空心框");
    }

    #[test]
    fn ui_state_focus_defaults_true_and_flips() {
        let mut ui = crate::app::UIState::default();
        assert!(ui.focused, "启动默认聚焦");
        ui.focused = false;
        assert!(!ui.focused, "失焦写入 false");
        ui.focused = true;
        assert!(ui.focused, "重新聚焦写回 true");
    }

    #[test]
    fn append_row_adds_empty_row_with_same_columns() {
        assert_eq!(table_append_row(TABLE), format!("{TABLE}|  |  |\n"));
        // 不足 header + 分隔行时不改动
        assert_eq!(table_append_row("| a |\n"), "| a |\n");
    }

    #[test]
    fn insert_row_above_and_below_keep_alignment() {
        assert_eq!(
            table_insert_row(TABLE_2X2_ALIGNED, 1, true),
            "| a | b |\n| :-- | --: |\n| c | d |\n|  |  |\n| e | f |\n"
        );
        assert_eq!(
            table_insert_row(TABLE_2X2_ALIGNED, 1, false),
            "| a | b |\n| :-- | --: |\n| c | d |\n| e | f |\n|  |  |\n"
        );
        // 分隔行与列数不变
        assert_eq!(
            table_insert_row(TABLE_2X2_ALIGNED, 0, true).lines().nth(1),
            Some("| :-- | --: |")
        );
    }

    #[test]
    fn insert_row_out_of_range_appends_to_tail() {
        assert_eq!(
            table_insert_row(TABLE_2X2_ALIGNED, 99, true),
            format!("{TABLE_2X2_ALIGNED}|  |  |\n")
        );
        assert_eq!(
            table_insert_row(TABLE_2X2_ALIGNED, 99, false),
            format!("{TABLE_2X2_ALIGNED}|  |  |\n")
        );
    }

    #[test]
    fn delete_row_and_last_body_row() {
        assert_eq!(
            table_delete_row(TABLE_2X2_ALIGNED, 0),
            "| a | b |\n| :-- | --: |\n| e | f |\n"
        );
        // 仅剩 1 行 body → 删成只有 header + 分隔行
        assert_eq!(table_delete_row(TABLE, 0), "| a | b |\n| --- | --- |\n");
        // 越界不改动
        assert_eq!(table_delete_row(TABLE, 9), TABLE);
    }

    #[test]
    fn insert_column_keeps_aligns_and_column_count() {
        let out = table_insert_column(TABLE_2X2_ALIGNED, 1);
        assert_eq!(
            out,
            "| a |  | b |\n| :-- | --- | --: |\n| c |  | d |\n| e |  | f |\n"
        );
        assert_eq!(
            parse_aligns(out.lines().nth(1).unwrap()),
            vec![
                veil_core::CellAlign::Left,
                veil_core::CellAlign::None,
                veil_core::CellAlign::Right
            ],
            "插入列不得改动既有列对齐"
        );
        // 追加到末尾
        assert_eq!(
            table_insert_column(TABLE, 9),
            "| a | b |  |\n| --- | --- | --- |\n| c | d |  |\n"
        );
    }

    #[test]
    fn delete_column_and_single_column_boundary() {
        assert_eq!(
            table_delete_column(TABLE_2X2_ALIGNED, 0),
            "| b |\n| --: |\n| d |\n| f |\n"
        );
        assert_eq!(
            table_delete_column(TABLE_2X2_ALIGNED, 1),
            "| a |\n| :-- |\n| c |\n| e |\n"
        );
        // 单列不删除
        assert_eq!(
            table_delete_column("| a |\n| --- |\n| b |\n", 0),
            "| a |\n| --- |\n| b |\n"
        );
    }

    #[test]
    fn set_align_round_trips_and_leaves_other_bytes_untouched() {
        let src = "| a | b |\n| --- | --- |\n| c | d |\n";
        let left = table_set_align(src, 1, veil_core::CellAlign::Left).unwrap();
        assert_eq!(left, "| a | b |\n| --- | :-- |\n| c | d |\n");
        let center = table_set_align(&left, 1, veil_core::CellAlign::Center).unwrap();
        assert_eq!(center, "| a | b |\n| --- | :-: |\n| c | d |\n");
        let right = table_set_align(&center, 1, veil_core::CellAlign::Right).unwrap();
        assert_eq!(right, "| a | b |\n| --- | --: |\n| c | d |\n");
        assert_eq!(
            table_set_align(&right, 1, veil_core::CellAlign::None).unwrap(),
            src,
            "回到无对齐时与原文逐字节一致"
        );
        // 幂等：同值再设一次输出相等
        assert_eq!(
            table_set_align(&right, 1, veil_core::CellAlign::Right),
            Some(right)
        );
    }

    #[test]
    fn set_align_keeps_crlf_and_wide_cell_padding() {
        let src = "| a | b |\r\n| :---: | ---- |\r\n| c | d |\r\n";
        let out = table_set_align(src, 1, veil_core::CellAlign::Center).unwrap();
        assert_eq!(out, "| a | b |\r\n| :---: | :--: |\r\n| c | d |\r\n");
        // 未选中列的 `:---:` 与该列宽度原样保留（总字节长度不变）
        assert_eq!(out.len(), src.len());
        assert_eq!(
            table_set_align(&out, 1, veil_core::CellAlign::None).unwrap(),
            src
        );
        // 窄于 3 的分隔格补齐到 3
        assert_eq!(
            table_set_align("| a |\n| - |\n| b |\n", 0, veil_core::CellAlign::Center).unwrap(),
            "| a |\n| :-: |\n| b |\n"
        );
        // 无外层竖线的单列表格
        assert_eq!(
            table_set_align("a\n---\nb\n", 0, veil_core::CellAlign::Right).unwrap(),
            "a\n--:\nb\n"
        );
    }

    #[test]
    fn set_align_out_of_range_and_non_delimiter_rows() {
        // 单列表格
        assert_eq!(
            table_set_align("| a |\n| --- |\n| b |\n", 0, veil_core::CellAlign::Left).unwrap(),
            "| a |\n| :-- |\n| b |\n"
        );
        // col 越界 / 无分隔行 / 第 2 行不是分隔格
        assert_eq!(table_set_align(TABLE, 2, veil_core::CellAlign::Left), None);
        assert_eq!(
            table_set_align("| a |\n", 0, veil_core::CellAlign::Left),
            None
        );
        assert_eq!(
            table_set_align("| a |\n| x |\n| b |\n", 0, veil_core::CellAlign::Left),
            None
        );
    }

    #[test]
    fn cell_start_skips_pipe_and_spaces() {
        assert_eq!(table_cell_start(TABLE, 0, 0), 2);
        assert_eq!(table_cell_start(TABLE, 0, 1), 6);
        assert_eq!(table_cell_start(TABLE, 1, 0), 12);
        assert_eq!(table_cell_start(TABLE, 2, 0), 26);
        assert_eq!(table_cell_start(TABLE, 2, 1), 30);
        // 无首管道符的行
        assert_eq!(table_cell_start("a | b\n--- | ---\n", 0, 0), 0);
        assert_eq!(table_cell_start("a | b\n--- | ---\n", 0, 1), 4);
        // 越界
        assert_eq!(table_cell_start(TABLE, 9, 0), 0);
        assert_eq!(table_cell_start(TABLE, 0, 9), 0);
    }

    #[test]
    fn cell_start_of_inserted_empty_row_matches_caret_convention() {
        let src = format!("{TABLE}|  |  |\n");
        // 空单元格内容起点 = 闭合管道符位置（与原 Ctrl+Enter 落点一致）
        assert_eq!(table_cell_start(&src, 3, 0), 37);
        assert_eq!(table_cell_start(&src, 3, 1), 40);
    }

    #[test]
    fn row_split_matches_kernel_escaping() {
        // `\|` 与 code span 内的 `|` 都不是列分隔符
        let cells = split_row("| a \\| b | `x|y` | c |");
        assert_eq!(cells, vec!["a \\| b", "`x|y`", "c"]);
        // 写路径整行往返不得改写单元格原文
        assert_eq!(join_row(&cells), "| a \\| b | `x|y` | c |");
    }

    #[test]
    fn table_column_edits_preserve_escaped_cells() {
        let src = "| a \\| b | `x|y` |\n| --- | --- |\n| c \\| d | e |\n";
        let inserted = table_insert_column(src, 1);
        assert_eq!(
            inserted,
            "| a \\| b |  | `x|y` |\n| --- | --- | --- |\n| c \\| d |  | e |\n"
        );
        // 再删除同一列回到原文（列数、转义与内容逐字节一致）
        assert_eq!(table_delete_column(&inserted, 1), src);
        // 追加空行按 header 的 2 列补齐，不因转义竖线多出列
        assert_eq!(table_append_row(src), format!("{src}|  |  |\n"));
    }

    #[test]
    fn table_align_keeps_escaped_cells_and_cell_start() {
        let src = "| a \\| b | c |\n| --- | --- |\n";
        assert_eq!(
            table_set_align(src, 1, veil_core::CellAlign::Center).unwrap(),
            "| a \\| b | c |\n| --- | :-: |\n"
        );
        // 第二列起点按转义口径计算，不被 `\|` 提前截断
        assert_eq!(table_cell_start(src, 0, 1), 11);
    }

    #[test]
    fn mermaid_display_size_restores_css_size_and_clamps_to_content_width() {
        // 2400×1200 位图 @2x → CSS 1200×600；界面 DPI 1.0、版心 640 → 限宽到 640。
        let (w, h) = mermaid_display_size(2400, 1200, 0.375, 1.0, 640.0, 10000.0);
        assert_eq!(w, 640, "宽图必须压到版心宽：{w}");
        assert_eq!(h, 320, "等比缩放后高度：{h}");
        // 小图不被放大：600×300 位图 @2x → CSS 300×150。
        let (w, h) = mermaid_display_size(600, 300, 0.375, 1.0, 640.0, 10000.0);
        assert_eq!((w, h), (300, 150), "小图保持 CSS 尺寸，不放大");
        // 界面 DPI 2.0 时按逻辑像素放大一倍（仍不超版心）。
        let (w, _) = mermaid_display_size(600, 300, 0.375, 2.0, 2000.0, 10000.0);
        assert_eq!(w, 600, "高 DPI 下 CSS 尺寸按界面倍率换算");
        // 非法换算比回退到默认 2x 光栅，不退化为 0。
        let (w, h) = mermaid_display_size(400, 200, f32::NAN, 1.0, 640.0, 10000.0);
        assert_eq!((w, h), (200, 100));
        // 限高同样生效（视口 80%）。
        let (_, h) = mermaid_display_size(800, 8000, 0.375, 1.0, 640.0, 400.0);
        assert_eq!(h, 400);
    }
}
