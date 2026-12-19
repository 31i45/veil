//! chrome 绘制：菜单栏、状态栏、滚动条与弹出菜单。
//! 输入为模型层（super::*）的几何/命中与 cache 的标签位图，自身不做命中判定。

use std::path::Path;

use super::{
    action_checked, action_enabled, disabled_reason, menu_bar_rects, menu_rows, pick_status_tier,
    popup_layout_bounded, scroll_thumb, status_parts, status_stats, status_words,
    theme_action_matches, Chrome, MenuFlags, StatusTier, Viewport, MENUS, MENU_H, SCROLL_W,
    STATUS_H,
};
use crate::document::ExternalState;
use crate::i18n::{t, Key};
use crate::theme::Theme;
use crate::tokens::{palette, space, state, stroke, typography};
use crate::view::{Frame, LayoutEngine};

/// 文本排版宽度：UI 字阶（13px）排版后取文末光标的 x（单行 = 总宽）。
/// 纯测量路径，不经标签缓存（S1）。
pub(super) fn measure_w(engine: &mut LayoutEngine, text: &str) -> f32 {
    let layout = engine.layout_ui(text);
    engine.caret_xy(&layout, layout.layout_text().len()).0
}

/// 中段省略（S1）：放不下时二分保留字符数，拼 `头…尾`。
/// head/tail 随保留数单调扩增、候选宽度单调不减，二分收敛；
/// keep = 全长时候选为「全文插省略号」必超宽，上界不变量成立。
pub(super) fn ellipsize_middle(engine: &mut LayoutEngine, text: &str, avail: f32) -> String {
    if measure_w(engine, text) <= avail {
        return text.to_string();
    }
    let offs: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    let n = offs.len();
    let build = |keep: usize| -> String {
        let head = keep / 2;
        let tail = keep - head; // 尾 >= 头：文件名/扩展名优先可见
        let tail_start = if tail == 0 {
            text.len()
        } else {
            offs[n - tail]
        };
        format!("{}…{}", &text[..offs[head]], &text[tail_start..])
    };
    let (mut lo, mut hi) = (0usize, n); // build(lo) 可放下、build(hi) 放不下
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if measure_w(engine, &build(mid)) <= avail {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    build(lo)
}

/// 浮层折行：按内宽贪心断行，中文按字断、英文优先在最近空格断；不插入省略号。
/// 用于必须完整呈现的通知（崩溃恢复等），保证对象/时间/去向等字段不丢。
pub(super) fn wrap_notice(engine: &mut LayoutEngine, text: &str, max_w: f32) -> Vec<String> {
    let mut out = Vec::new();
    if text.is_empty() {
        return out;
    }
    for para in text.split('\n') {
        if para.is_empty() {
            out.push(String::new());
            continue;
        }
        if max_w <= 0.0 {
            out.push(para.to_string());
            continue;
        }
        let mut start = 0usize;
        let mut line_w = 0.0f32;
        let mut last_space: Option<usize> = None;
        for (byte_idx, ch) in para.char_indices() {
            let mut buf = [0u8; 4];
            let cw = measure_w(engine, ch.encode_utf8(&mut buf));
            if ch == ' ' {
                last_space = Some(byte_idx);
            }
            if line_w + cw > max_w && byte_idx > start {
                let split = last_space.filter(|&s| s > start).unwrap_or(byte_idx);
                out.push(para[start..split].trim_end().to_string());
                start = if split == byte_idx {
                    byte_idx
                } else {
                    split + 1
                };
                line_w = 0.0;
                last_space = None;
                for (i, c) in para[start..byte_idx].char_indices() {
                    if c == ' ' {
                        last_space = Some(start + i);
                    }
                    let mut buf = [0u8; 4];
                    line_w += measure_w(engine, c.encode_utf8(&mut buf));
                }
            }
            line_w += cw;
        }
        out.push(para[start..].trim_end().to_string());
    }
    out
}

/// 状态栏左右文本布局结果（像素宽为排版实测值）。
pub(super) struct StatusFit {
    pub left: String,
    pub right: String,
    pub left_w: f32,
    pub right_w: f32,
}

/// 通知浮层几何（逻辑像素）：以状态栏上沿为底向上排版，整体夹在客户区内。
#[derive(Clone, Debug, PartialEq)]
pub(super) struct NoticeOverlay {
    /// 卡片左上角与尺寸（`y` 为卡顶；`y + h <= 状态栏上沿`）。
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    /// 单行行高。
    pub line_h: f32,
    /// 每行文本矩形的顶边 y（绝对坐标），长度 = 空间允许保留的行数。
    pub rows: Vec<f32>,
}

/// 浮层几何（纯函数，可单测）：从状态栏上沿向上排版并 clamp 到客户区顶部
/// （不压住菜单栏）；高度不足时减少保留行数，保证每行矩形都在客户区内。
pub(super) fn notice_overlay_layout(
    line_count: usize,
    win_w: f32,
    win_h: f32,
    scale: f32,
) -> NoticeOverlay {
    let pad = space::M * scale;
    let w = (win_w - 2.0 * pad).max(1.0);
    let status_y = (win_h - STATUS_H * scale).max(0.0);
    let top = (MENU_H * scale).clamp(0.0, status_y);
    let line_h = typography::UI_LINE_HEIGHT * scale;
    let vpad = space::S * scale;
    let avail_h = (status_y - top).max(0.0);
    // 至少给一行留机会（极端退化窗口也画出来，由下方行矩形钳位保证不越界）。
    let max_lines = if avail_h <= 2.0 * vpad + line_h {
        1
    } else {
        ((avail_h - 2.0 * vpad) / line_h).floor() as usize
    };
    let n = line_count.min(max_lines);
    let h = (n as f32 * line_h + 2.0 * vpad).min(avail_h);
    let y = (status_y - h).max(top);
    let mut rows = Vec::with_capacity(n);
    for i in 0..n {
        let ry = y + vpad + i as f32 * line_h;
        if ry < 0.0 || ry + line_h > win_h + crate::tokens::paint::SUB_PIXEL_EPS {
            break; // 防御：任何情况下行矩形都不得越出客户区
        }
        rows.push(ry);
    }
    NoticeOverlay {
        x: pad,
        y,
        w,
        h,
        line_h,
        rows,
    }
}

/// 空间不足时保留哪些行：优先首行与末行（中间行让位），绝不省略成半行。
pub(super) fn notice_overlay_lines(lines: &[String], capacity: usize) -> Vec<String> {
    if capacity >= lines.len() {
        return lines.to_vec();
    }
    match capacity {
        0 => Vec::new(),
        1 => vec![lines.first().cloned().unwrap_or_default()],
        cap => {
            let mut out = lines[..cap - 1].to_vec();
            if let Some(last) = lines.last() {
                out.push(last.clone());
            }
            out
        }
    }
}

/// 通知的落位方式。任何路径都必须真正绘制，不存在「直接不画」或「省略后塞回中段」。
#[derive(Clone, Copy, PartialEq, Debug)]
pub(super) enum NoticeSlot {
    /// 无通知。
    None,
    /// 左右文本之间的空白：中心对齐；可容纳全文，否则不使用本档。
    Middle { x0: f32, x1: f32 },
    /// 右文区：右文本次让位，通知全文左对齐绘制。
    RightText { x0: f32, x1: f32 },
    /// 状态栏上方浮层：按窗口宽度换行，完整呈现，不省略任何字符。
    Overlay,
}

impl Chrome {
    /// 状态栏左文适配（S1）：超宽时中段省略为 head…tail（尾多留，路径文件名优先可见）。
    /// 结果按 (原文, 可用宽, scale) 缓存；测量走 layout_ui，不污染标签缓存。
    fn fit_middle(
        &mut self,
        engine: &mut LayoutEngine,
        text: &str,
        avail: f32,
        scale: f32,
    ) -> String {
        let key = (text.to_string(), avail.to_bits(), scale.to_bits());
        if let Some(hit) = self.status_fit.get(&key) {
            return hit.clone();
        }
        let fitted = ellipsize_middle(engine, text, avail);
        self.status_fit.insert(key, fitted.clone());
        fitted
    }

    /// 状态栏左右文本布局（纯计算，不绘制）：按优先级丢低优先段，必要时让右文
    /// 退化为仅字数；文件身份与保存态始终保留，文件名可中段省略但不整体消失。
    #[allow(clippy::too_many_arguments)] // 状态栏聚合字段
    pub(super) fn layout_status(
        &mut self,
        engine: &mut LayoutEngine,
        path: Option<&Path>,
        dirty: bool,
        external: ExternalState,
        source_mode: bool,
        saved_hhmm: Option<&str>,
        words: usize,
        line: usize,
        col: usize,
        win_w: f32,
        scale: f32,
    ) -> StatusFit {
        let parts = status_parts(path, dirty, external, source_mode, saved_hhmm);
        let stats_full = status_stats(words, line, col);
        let stats_min = status_words(words);
        let right_edge = win_w - SCROLL_W * scale - space::M * scale;
        let left_x = space::M * scale;
        let gap = space::M * scale;
        let (full, no_src, core) = (parts.full(), parts.without_source(), parts.core());
        let w_full = measure_w(engine, &full);
        let w_no_src = measure_w(engine, &no_src);
        let stats_full_w = measure_w(engine, &stats_full);
        let stats_min_w = measure_w(engine, &stats_min);
        let avail_full = (right_edge - stats_full_w - left_x - gap).max(0.0);
        let avail_min = (right_edge - stats_min_w - left_x - gap).max(0.0);
        let tier = pick_status_tier(w_full, w_no_src, avail_full);
        // 只有连「保存态 + 文件名最少可读宽度」都放不下时，右文才退化为仅字数；
        // 否则保留完整行列，改为收缩文件名（700px 长路径场景）。
        let save_w = measure_w(engine, &parts.save);
        let (right, right_w, avail) = match tier {
            StatusTier::Full | StatusTier::NoSource => (stats_full, stats_full_w, avail_full),
            StatusTier::Core if avail_full >= save_w + space::XL * scale => {
                (stats_full, stats_full_w, avail_full)
            }
            StatusTier::Core => (stats_min, stats_min_w, avail_min),
        };
        let mut left = match tier {
            StatusTier::Full => full,
            StatusTier::NoSource => no_src,
            StatusTier::Core => core,
        };
        let mut left_w = measure_w(engine, &left);
        // 兜底：仍超宽时收缩文件名，保存态完整保留。
        if left_w > avail {
            let save_w = measure_w(engine, &parts.save);
            let room = (avail - save_w).max(0.0);
            let identity = self.fit_middle(engine, &parts.identity, room, scale);
            left = format!("{identity}{}", parts.save);
            left_w = measure_w(engine, &left);
            if left_w > avail {
                left = self.fit_middle(engine, &left, avail, scale);
                left_w = measure_w(engine, &left);
            }
        }
        StatusFit {
            left,
            right,
            left_w,
            right_w,
        }
    }

    /// 在 `layout_status` 之上决定通知落位：左文最多压缩到「文件名 + 保存态」，
    /// 之后不再为通知牺牲保存态；中段放不下全文时依次占用右文区、升级为浮层。
    /// 通知永远完整绘制，绝不省略后再塞回中段（R1/R3）。
    #[allow(clippy::too_many_arguments)] // 状态栏聚合字段
    pub(super) fn layout_status_notice(
        &mut self,
        engine: &mut LayoutEngine,
        path: Option<&Path>,
        dirty: bool,
        external: ExternalState,
        source_mode: bool,
        saved_hhmm: Option<&str>,
        words: usize,
        line: usize,
        col: usize,
        win_w: f32,
        scale: f32,
        notice: Option<&str>,
    ) -> (StatusFit, NoticeSlot) {
        let mut fit = self.layout_status(
            engine,
            path,
            dirty,
            external,
            source_mode,
            saved_hhmm,
            words,
            line,
            col,
            win_w,
            scale,
        );
        let Some(text) = notice.filter(|t| !t.is_empty()) else {
            return (fit, NoticeSlot::None);
        };
        let notice_w = measure_w(engine, text);
        let left_x = space::M * scale;
        let right_edge = win_w - SCROLL_W * scale - space::M * scale;
        let gap = space::M * scale;
        let center_x1 = right_edge - fit.right_w - gap;
        let x0 = left_x + fit.left_w + gap;
        if notice_w <= center_x1 - x0 {
            return (fit, NoticeSlot::Middle { x0, x1: center_x1 });
        }
        // 压缩左文：只到「文件名 + 保存态」为止。保存态不再为通知让位。
        let parts = status_parts(path, dirty, external, source_mode, saved_hhmm);
        let save_w = measure_w(engine, &parts.save);
        let room = (center_x1 - left_x - save_w).max(0.0);
        let identity = self.fit_middle(engine, &parts.identity, room, scale);
        fit.left = format!("{identity}{}", parts.save);
        fit.left_w = measure_w(engine, &fit.left);
        let x0 = left_x + fit.left_w + gap;
        if notice_w <= center_x1 - x0 {
            return (fit, NoticeSlot::Middle { x0, x1: center_x1 });
        }
        // 占用右文区：右文让位，但通知仍完整绘制（不省略）。
        if notice_w <= right_edge - x0 {
            return (fit, NoticeSlot::RightText { x0, x1: right_edge });
        }
        (fit, NoticeSlot::Overlay)
    }

    /// 状态栏上方浮层：按窗口宽度折行完整呈现通知，不做任何字符省略；
    /// 从状态栏上沿向上排版并夹在客户区内（不压菜单栏）；行高不足时减少行数，
    /// 但首行与末行都保留在窗口内。只在状态栏中段与右文区都容不下全文时使用。
    #[allow(clippy::too_many_arguments)]
    fn draw_notice_overlay(
        &mut self,
        frame: &mut Frame,
        engine: &mut LayoutEngine,
        text: &str,
        win_w: f32,
        win_h: f32,
        scale: f32,
        theme: &Theme,
    ) {
        let inner = (win_w - 2.0 * space::M * scale - 2.0 * space::S * scale).max(1.0);
        let lines = wrap_notice(engine, text, inner);
        let layout = notice_overlay_layout(lines.len(), win_w, win_h, scale);
        let shown = notice_overlay_lines(&lines, layout.rows.len());
        frame.fill_surface_card(
            layout.x.round() as i32,
            layout.y.round() as i32,
            layout.w.ceil() as u32,
            layout.h.ceil() as u32,
            scale,
            theme.dark,
            palette::surface_popup(theme),
            theme.chrome_border,
        );
        let text_x = layout.x + space::S * scale;
        for (line, &ry) in shown.iter().zip(layout.rows.iter()) {
            if line.is_empty() {
                continue;
            }
            self.draw_left(
                frame,
                engine,
                line,
                text_x,
                ry + layout.line_h / 2.0,
                state::disabled_fg(theme),
                scale,
            );
        }
    }

    #[allow(clippy::too_many_arguments)] // 内部绘制函数参数天然多
    fn draw_left(
        &mut self,
        frame: &mut Frame,
        engine: &mut LayoutEngine,
        text: &str,
        x: f32,
        mid_y: f32,
        color: [u8; 3],
        scale: f32,
    ) -> f32 {
        let Some(l) = self.labels.get_or_insert(engine, text, color, scale) else {
            return 0.0;
        };
        let y = mid_y - l.h as f32 / 2.0;
        frame.blit(&l.pixels, l.w, l.h, x.round() as i32, y.round() as i32);
        l.w as f32
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_right(
        &mut self,
        frame: &mut Frame,
        engine: &mut LayoutEngine,
        text: &str,
        right_x: f32,
        mid_y: f32,
        color: [u8; 3],
        scale: f32,
    ) -> f32 {
        let Some(l) = self.labels.get_or_insert(engine, text, color, scale) else {
            return 0.0;
        };
        let x = right_x - l.w as f32;
        let y = mid_y - l.h as f32 / 2.0;
        frame.blit(&l.pixels, l.w, l.h, x.round() as i32, y.round() as i32);
        l.w as f32
    }

    /// 绘制全部 chrome（内容之后调用，不透明覆盖）。返回窗口宽高无关，仅按 vp 推导。
    /// `recent` 为最近文件标签（0b 动态菜单项；与命中/分发共用同一份）。
    #[allow(clippy::too_many_arguments)]
    pub fn paint(
        &mut self,
        frame: &mut Frame,
        engine: &mut LayoutEngine,
        vp: Viewport,
        scale: f32,
        theme: &Theme,
        path: Option<&Path>,
        dirty: bool,
        external: ExternalState,
        saved_hhmm: Option<&str>,
        words: usize,
        line: usize,
        col: usize,
        doc_h: f32,
        scroll: f32,
        recent: &[String],
        flags: MenuFlags,
    ) {
        let win_w = frame.width as f32;
        let win_h = frame.height as f32;
        let menu_h = MENU_H * scale;
        let status_h = STATUS_H * scale;
        self.painted.clear();
        // 出场状态（契约 §十一）：只改绘制与命中，几何（vp）不变。
        let covered = self.chrome_covered();
        let visible = self.chrome_visible();
        let menu_rects = menu_bar_rects(scale);

        // 完全退场：两条带直接不画（帧底色即纸面）；滚动条仍在视口内单独绘制。
        if covered < 1.0 {
            // 菜单栏
            frame.fill_rect(
                0,
                0,
                frame.width,
                menu_h.ceil() as u32,
                palette::surface_card(theme),
            );
            let menu_fade = self.menu_fade.view(self.hover_menu);
            for &(i, x, w) in &menu_rects {
                // active（已展开）用按下色，hover 用悬停色：六态单源。
                // hover 走过渡不透明度（S6），active 即时到位。
                let bg = if self.open == Some(i) {
                    Some(state::pressed_bg(theme))
                } else if let Some(a) = menu_fade.alpha_of(i) {
                    let h = state::hover_bg(theme);
                    Some([h[0], h[1], h[2], a])
                } else {
                    None
                };
                if let Some(color) = bg {
                    frame.fill_rect(
                        x.round() as i32,
                        1,
                        w.ceil() as u32,
                        (menu_h - 1.0).max(1.0) as u32,
                        color,
                    );
                }
                self.draw_left(
                    frame,
                    engine,
                    t(MENUS[i].title),
                    x + crate::tokens::paint::MENU_LABEL_INSET * scale,
                    menu_h / 2.0,
                    theme.text,
                    scale,
                );
            }
            frame.fill_rect(
                0,
                menu_h as i32 - 1,
                frame.width,
                stroke::HAIRLINE as u32,
                theme.chrome_border,
            );

            // 状态栏
            let status_y = win_h - status_h;
            frame.fill_rect(
                0,
                status_y as i32,
                frame.width,
                status_h.ceil() as u32,
                palette::surface_card(theme),
            );
            frame.fill_rect(
                0,
                status_y as i32,
                frame.width,
                stroke::HAIRLINE as u32,
                theme.chrome_border,
            );
            let mid = status_y + status_h / 2.0;
            let notice_text = self.notice.clone();
            let (fit, slot) = self.layout_status_notice(
                engine,
                path,
                dirty,
                external,
                flags.source,
                saved_hhmm,
                words,
                line,
                col,
                win_w,
                scale,
                if notice_text.is_empty() {
                    None
                } else {
                    Some(&notice_text)
                },
            );
            let StatusFit { left, right, .. } = fit;
            let left_x = space::M * scale;
            let right_edge = win_w - SCROLL_W * scale - space::M * scale;

            self.draw_left(
                frame,
                engine,
                &left,
                left_x,
                mid,
                state::disabled_fg(theme),
                scale,
            );
            if !matches!(slot, NoticeSlot::RightText { .. }) {
                self.draw_right(
                    frame,
                    engine,
                    &right,
                    right_edge,
                    mid,
                    state::disabled_fg(theme),
                    scale,
                );
            }
            match slot {
                NoticeSlot::None => {}
                NoticeSlot::Middle { x0, x1 } => {
                    let avail_notice = (x1 - x0).max(1.0);
                    if let Some(l) = self.labels.get_or_insert(
                        engine,
                        &notice_text,
                        state::disabled_fg(theme),
                        scale,
                    ) {
                        let x = x0 + (avail_notice - l.w as f32) / 2.0;
                        let y = mid - l.h as f32 / 2.0;
                        frame.blit(&l.pixels, l.w, l.h, x.round() as i32, y.round() as i32);
                    }
                }
                NoticeSlot::RightText { x0, .. } => {
                    self.draw_left(
                        frame,
                        engine,
                        &notice_text,
                        x0,
                        mid,
                        state::disabled_fg(theme),
                        scale,
                    );
                }
                NoticeSlot::Overlay => {
                    self.draw_notice_overlay(
                        frame,
                        engine,
                        &notice_text,
                        win_w,
                        win_h,
                        scale,
                        theme,
                    );
                }
            }

            // 离场/入场淡化：以纸面色按覆盖度盖住两条带（covered=0 时不画）。
            if covered > 0.0 {
                let bg = palette::surface_base(theme);
                let a = (covered.clamp(0.0, 1.0) * f32::from(crate::tokens::alpha::OPAQUE)).round()
                    as u8;
                let veil = [bg[0], bg[1], bg[2], a];
                frame.fill_rect(0, 0, frame.width, menu_h.ceil() as u32, veil);
                let status_y = (win_h - status_h).max(0.0);
                frame.fill_rect(
                    0,
                    status_y as i32,
                    frame.width,
                    status_h.ceil() as u32,
                    veil,
                );
            }

            // 命中与绘制同源：只有完全显示时才登记控件矩形。
            if visible {
                for &(_, x, w) in &menu_rects {
                    self.painted.push(super::HitRect {
                        x,
                        y: 0.0,
                        w,
                        h: menu_h,
                        kind: super::HitKind::MenuItem,
                        expanded: false,
                    });
                }
            }
        }

        // 滚动条：胶囊滑块。闲置 70% 档保持安静；悬停/拖动 border_strong 不透明，
        // 对轨道 ≥3:1。几何全程不变，避免尺寸抖动。最小高度由 scroll_thumb 的
        // THUMB_MIN_H 保证。滚动条不随 chrome 退场（契约 §十一 第 5 条计数域排除）。
        if let Some((ty, th)) = scroll_thumb(vp, doc_h, scroll, scale) {
            let x = win_w - SCROLL_W * scale;
            frame.fill_rect(
                x.round() as i32,
                vp.y as i32,
                (SCROLL_W * scale).ceil() as u32,
                vp.h.ceil() as u32,
                palette::surface_card(theme),
            );
            let tw = ((SCROLL_W - space::XS) * scale).max(1.0);
            let active = self.scroll_hover || self.scroll_drag.is_some();
            let fill = if active {
                [
                    theme.border_strong[0],
                    theme.border_strong[1],
                    theme.border_strong[2],
                    crate::tokens::alpha::OPAQUE,
                ]
            } else {
                [
                    theme.thumb[0],
                    theme.thumb[1],
                    theme.thumb[2],
                    crate::tokens::alpha::MARK,
                ]
            };
            frame.fill_rounded_rect(
                (x + 2.0 * scale).round() as i32,
                ty.round() as i32,
                tw.ceil() as u32,
                th.max(1.0) as u32,
                tw / 2.0,
                fill,
            );
            self.painted.push(super::HitRect {
                x,
                y: vp.y,
                w: SCROLL_W * scale,
                h: vp.h,
                kind: super::HitKind::Scrollbar,
                expanded: false,
            });
        }
        // 文档内容区：不属于静止态预算，但保留在命中集合里与绘制同源对照。
        self.painted.push(super::HitRect {
            x: vp.x,
            y: vp.y,
            w: vp.w,
            h: vp.h,
            kind: super::HitKind::Document,
            expanded: false,
        });

        // 弹出菜单（最后画：压过菜单栏下缘与内容）
        if let Some(open) = self.open {
            let rows = menu_rows(open, recent);
            let p = popup_layout_bounded(open, scale, recent, win_w, win_h, self.popup_scroll);
            frame.fill_surface_card(
                p.x.round() as i32,
                p.y.round() as i32,
                p.w.ceil() as u32,
                p.h.ceil() as u32,
                scale,
                theme.dark,
                palette::surface_popup(theme),
                theme.chrome_border,
            );
            // 滚动时项矩形可能落到卡片外：所有菜单墨迹裁在卡片内。
            frame.set_clip(
                p.x.floor() as i32,
                p.y.floor() as i32,
                p.w.ceil() as u32,
                p.h.ceil() as u32,
            );
            let pad = crate::theme::surface::padding(scale);
            let popup_fade = self.popup_fade.view(self.hover_item.map(|(_, i)| i));
            for (i, ix, iy, iw, ih) in &p.items {
                if *iy + *ih <= p.y || *iy >= p.y + p.h {
                    continue; // 滚出卡片
                }
                self.painted.push(super::HitRect {
                    x: *ix,
                    y: *iy,
                    w: *iw,
                    h: *ih,
                    kind: super::HitKind::MenuItem,
                    expanded: true,
                });
                let Some((label, shortcut, action)) = rows.get(*i) else {
                    continue;
                };
                let enabled = action_enabled(*action, flags);
                // 禁用项不参与高亮（原生菜单语义：置灰且无悬停反馈）
                // 悬停高亮走过渡不透明度（S6）。
                if enabled {
                    if let Some(a) = popup_fade.alpha_of(*i) {
                        let h = state::hover_bg(theme);
                        frame.fill_hover(
                            ix.round() as i32,
                            iy.round() as i32,
                            iw.ceil() as u32,
                            ih.ceil() as u32,
                            scale,
                            [h[0], h[1], h[2], a],
                        );
                    }
                }
                // 主题项 / 开关项：开启态在右侧显示「当前」（快捷键列复用）。
                // 禁用项不用置灰了事：右侧改为 muted 的不可用原因（宽度已在布局中预留）。
                let is_current =
                    theme_action_matches(*action, theme.mode) || action_checked(*action, flags);
                let reason = if enabled {
                    None
                } else {
                    disabled_reason(*action, flags)
                };
                let hint = if is_current {
                    t(Key::MenuCurrent)
                } else if let Some(reason) = reason {
                    t(reason)
                } else {
                    shortcut
                };
                let inner = iw - 2.0 * pad;
                // 动作名优先：先按整名占宽，剩余空间才给提示列（快捷键/禁用原因）。
                // 空间不足时省略的只能是提示，动作名永不截断——否则用户看不清在选什么。
                let label_w = measure_w(engine, label);
                let shown = if label_w > inner {
                    ellipsize_middle(engine, label, inner)
                } else {
                    label.to_string()
                };
                let used_label_w = measure_w(engine, &shown);
                let hint_avail = (inner - used_label_w - space::XL * scale).max(0.0);
                let hint_shown: String = if hint.is_empty() || hint_avail <= space::S * scale {
                    String::new()
                } else if measure_w(engine, hint) > hint_avail {
                    ellipsize_middle(engine, hint, hint_avail)
                } else {
                    hint.to_string()
                };
                let label_color = if enabled {
                    theme.text
                } else {
                    state::disabled_fg(theme)
                };
                self.draw_left(
                    frame,
                    engine,
                    &shown,
                    ix + pad,
                    iy + ih / 2.0,
                    label_color,
                    scale,
                );
                if !hint_shown.is_empty() {
                    self.draw_right(
                        frame,
                        engine,
                        &hint_shown,
                        ix + iw - pad,
                        iy + ih / 2.0,
                        if is_current {
                            state::selected_fg(theme)
                        } else {
                            state::disabled_fg(theme)
                        },
                        scale,
                    );
                }
            }
            // 内容高于卡片：右侧画细滚动条，提示还有项可滚。
            if p.max_scroll > crate::tokens::paint::SUB_PIXEL_EPS && p.h > 2.0 * space::S * scale {
                let track_h = p.h - crate::tokens::paint::SCROLL_TRACK_INSET_Y * scale;
                let thumb_h = (track_h * (p.h / p.content_h.max(1.0)))
                    .max(crate::tokens::paint::SCROLL_MIN_THUMB * scale)
                    .min(track_h);
                let thumb_y = p.y
                    + crate::tokens::paint::SCROLL_TRACK_RIGHT_INSET * scale
                    + (track_h - thumb_h) * (p.scroll / p.max_scroll).clamp(0.0, 1.0);
                frame.fill_rounded_rect(
                    (p.x + p.w - crate::tokens::paint::SCROLL_TRACK_RIGHT_INSET * scale).round()
                        as i32,
                    thumb_y.round() as i32,
                    (crate::tokens::paint::SCROLL_TRACK_W * scale).ceil() as u32,
                    thumb_h.max(1.0) as u32,
                    crate::tokens::paint::SCROLL_TRACK_RADIUS * scale,
                    [
                        theme.thumb[0],
                        theme.thumb[1],
                        theme.thumb[2],
                        crate::tokens::alpha::MARK,
                    ],
                );
            }
            frame.clear_clip();
        }
    }
}
