//! 块内容文本：排版准备的惰性补齐（布局/公式/图片）、代码头与空文档提示、
//! 任务框与 Callout 等块内容装饰。所有几何来自已排版结果，不在此重排。

use super::*;

/// Callout（内置五种 + 自定义）的强调色；非 Callout 块返回 None。
/// 自定义色在主题层量化为五色闭集，绝不把任意色带进正文视口。
pub(super) fn callout_accent(kind: &BlockKind, theme: &crate::theme::Theme) -> Option<[u8; 3]> {
    crate::theme::CalloutPalette::for_theme(theme).accent(kind)
}

/// Callout 图标（短文本 + 强调色）；普通引用块返回 None。
pub(super) fn callout_icon<'a>(
    kind: &'a BlockKind,
    theme: &crate::theme::Theme,
) -> Option<(&'a str, [u8; 3])> {
    let color = callout_accent(kind, theme)?;
    let icon = match kind {
        BlockKind::Admonition(ty) => ty.icon(),
        BlockKind::Callout(c) => c.icon.as_str(),
        _ => return None,
    };
    Some((icon, color))
}

/// ▼ 箭头（尖头朝下）：等腰三角形，底在顶部。用 Frame 逐行 fill_rect 画。
pub(super) fn draw_arrow_down(frame: &mut Frame, cx: i32, cy: i32, size: i32, color: [u8; 3]) {
    let c = [color[0], color[1], color[2], 255];
    let half = size / 2;
    for row in -half..=half {
        let bar_w = (half - row).max(1) as u32;
        frame.fill_rect(cx - bar_w as i32 / 2, cy + row, bar_w, 1, c);
    }
}

/// ▶ 箭头（尖头朝右）：等腰三角形，底在左侧。
pub(super) fn draw_arrow_right(frame: &mut Frame, cx: i32, cy: i32, size: i32, color: [u8; 3]) {
    let c = [color[0], color[1], color[2], 255];
    let half = size / 2;
    for col in -half..=half {
        let bar_h = (half - col).max(1) as u32;
        frame.fill_rect(cx + col, cy - bar_h as i32 / 2, 1, bar_h, c);
    }
}

/// 任务列表自绘方框（Task 5）：外接矩形恒为 `(x, y, side, side)`（排版期按行高定死），
/// 描边一律沿内缘绘制，勾选态只换描边色并叠对勾 —— 不整块填充，避免实心块在视觉上
/// 比未选中的细描边「更大」；方框位置/边长/圆角/描边宽度不因勾选或正文字族变化。
#[allow(clippy::too_many_arguments)] // 方框绘制参数天然多（同 frame 的位图原语）
pub(super) fn draw_task_box(
    frame: &mut Frame,
    x: i32,
    y: i32,
    side: i32,
    done: bool,
    theme: &crate::theme::Theme,
    scale: f32,
    bg: [u8; 4],
) {
    let side = side.max(3);
    let stroke = (scale.round() as i32).max(1).min(side / 2);
    let radius = (2.0 * scale)
        .max(1.0)
        .min(side as f32 * crate::tokens::paint::TASK_BOX_RADIUS_RATIO);
    // 描边：外框实色 + 内缩 stroke 的底色/强调色覆盖（src-over 下 stroke 挖空无效）。
    let border = if done { theme.accent_fg } else { theme.muted };
    frame.fill_rounded_rect(
        x,
        y,
        side as u32,
        side as u32,
        radius,
        [border[0], border[1], border[2], 255],
    );
    let inner = side - 2 * stroke;
    if inner > 0 {
        // 勾选态不整块填充强调色：实心块在视觉上比细描边「更大」，会让勾选前后
        // 看起来不是一个尺寸。两态都保持底色 + 描边，勾选只换描边色并叠对勾。
        frame.fill_rounded_rect(
            x + stroke,
            y + stroke,
            inner as u32,
            inner as u32,
            (radius - stroke as f32).max(0.0),
            bg,
        );
    }
    if done {
        // 对勾：两条斜线（粗细 = stroke），端点按方框比例取，不新增依赖也不用字形。
        let c = [
            theme.accent_fg[0],
            theme.accent_fg[1],
            theme.accent_fg[2],
            255,
        ];
        let (x0, y0) = (x as f32, y as f32);
        let s = side as f32;
        let p = |fx: f32, fy: f32| (x0 + s * fx, y0 + s * fy);
        let path = crate::tokens::paint::CHECK_PATH;
        let (ax, ay) = p(path[0].0, path[0].1);
        let (bx, by) = p(path[1].0, path[1].1);
        let (cx, cy) = p(path[2].0, path[2].1);
        fill_line(frame, ax as i32, ay as i32, bx as i32, by as i32, stroke, c);
        fill_line(frame, bx as i32, by as i32, cx as i32, cy as i32, stroke, c);
    }
}

/// 斜线段（Bresenham，每步画 `thickness` 见方的小块）：用于任务框对勾。
fn fill_line(
    frame: &mut Frame,
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
    thickness: i32,
    color: [u8; 4],
) {
    let t = thickness.max(1) as u32;
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = (if x0 < x1 { 1 } else { -1 }, if y0 < y1 { 1 } else { -1 });
    let (mut x, mut y) = (x0, y0);
    let mut err = dx + dy;
    loop {
        frame.fill_rect(x, y, t, t, color);
        if x == x1 && y == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// 代码块头部控件布局（物理像素，视口坐标）：复制按钮 + 语言标签。
/// 锚定代码块首行（围栏行消隐后为空白行），不参与排版，因此不改换行/块高。
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct CodeHeaderLayout {
    /// 复制按钮命中/绘制矩形。
    pub(crate) button: Rect,
    /// 语言标签文本（无语言/未知信息时为 None）。
    pub(crate) label: Option<String>,
    /// 刚复制过该块：按钮标签就地显示「已复制」。
    pub(crate) copied: bool,
    /// 首行行顶与行高（标签垂直居中用）。
    pub(crate) line_top: f32,
    pub(crate) line_h: f32,
}

/// 绘制代码块头部的语言标签与复制按钮（在代码文本之后调用，保证按钮在最上层）。
/// 独立函数而非 `App` 方法：绘制循环借用了 `self.index.blocks`，按字段借用避开整 self 冲突。
pub(super) fn paint_code_header(
    frame: &mut Frame,
    engine: &mut LayoutEngine,
    labels: &mut crate::chrome::LabelCache,
    h: &CodeHeaderLayout,
    theme: &crate::theme::Theme,
    scale: f32,
    content_x: f32,
) {
    let b = h.button;
    frame.fill_rounded_rect(
        b.x.round() as i32,
        b.y.round() as i32,
        b.w.max(1.0) as u32,
        b.h.max(1.0) as u32,
        (crate::tokens::paint::CODE_HEADER_BUTTON_RADIUS * scale).max(1.0),
        crate::tokens::palette::surface_popup(theme),
    );
    // 1px 描边：四边各一条，避免引入新的绘制原语。
    let border = [
        theme.border_strong[0],
        theme.border_strong[1],
        theme.border_strong[2],
        255,
    ];
    let (bx, by, bw, bh) = (
        b.x.round() as i32,
        b.y.round() as i32,
        b.w.max(1.0) as i32,
        b.h.max(1.0) as i32,
    );
    frame.fill_rect(bx, by, bw as u32, 1, border);
    frame.fill_rect(bx, by + bh - 1, bw as u32, 1, border);
    frame.fill_rect(bx, by, 1, bh as u32, border);
    frame.fill_rect(bx + bw - 1, by, 1, bh as u32, border);
    let copy_text = if h.copied {
        t(Key::CodeCopiedButton)
    } else {
        t(Key::CodeCopyButton)
    };
    if let Some(lab) = labels.get_or_insert(engine, copy_text, theme.muted, scale) {
        frame.blit(
            &lab.pixels,
            lab.w,
            lab.h,
            bx + (bw - lab.w as i32) / 2,
            by + (bh - lab.h as i32) / 2,
        );
    }
    // 语言标签右对齐在按钮左侧；未知语言保留 info string 原文。
    if let Some(text) = h.label.as_deref() {
        if let Some(lab) = labels.get_or_insert(engine, text, theme.muted, scale) {
            let gap = (crate::tokens::space::S * scale).round() as i32;
            let x = bx - gap - lab.w as i32;
            if x >= content_x as i32 {
                frame.blit(
                    &lab.pixels,
                    lab.w,
                    lab.h,
                    x,
                    h.line_top.round() as i32 + ((h.line_h - lab.h as f32) / 2.0).round() as i32,
                );
            }
        }
    }
}

/// 非活动态 Front Matter 的折叠条：左侧 ▸、灰色「Front Matter」与右侧细分隔线。
/// 整条都是可点击区域（点击由 `hit_offset` 落光标，光标进入即展开源码）。
#[allow(clippy::too_many_arguments)] // 绘制原语参数天然多（同其它位图操作）
pub(super) fn paint_frontmatter_collapsed(
    frame: &mut Frame,
    engine: &mut LayoutEngine,
    labels: &mut crate::chrome::LabelCache,
    theme: &crate::theme::Theme,
    scale: f32,
    x: f32,
    y: f32,
    w: f32,
    h: f32,
) {
    let cy = (y + h / 2.0).round() as i32;
    let ax = x.round() as i32 + (crate::tokens::paint::FM_ARROW_INSET * scale).round() as i32;
    let arrow = (crate::tokens::paint::FM_ARROW_SIZE * scale)
        .round()
        .max(crate::tokens::paint::FM_ARROW_SIZE_MIN) as i32;
    draw_arrow_right(frame, ax, cy, arrow, theme.muted);
    let tx = ax + arrow + (crate::tokens::space::S * scale).round() as i32;
    if let Some(lab) =
        labels.get_or_insert(engine, t(Key::FrontMatterCollapsed), theme.muted, scale)
    {
        frame.blit(&lab.pixels, lab.w, lab.h, tx, cy - lab.h as i32 / 2);
        let lx = tx + lab.w as i32 + (crate::tokens::space::S * scale).round() as i32;
        let lw = (x + w).round() as i32 - lx;
        if lw > 0 {
            frame.fill_rect(
                lx,
                cy,
                lw as u32,
                1,
                // 原 alpha 64（25.1%）→ 契约 §5 的 28% 档。
                [
                    theme.muted[0],
                    theme.muted[1],
                    theme.muted[2],
                    crate::tokens::alpha::SELECT,
                ],
            );
        }
    }
}

/// 空文档首行引导：仅当文档没有任何内容时画一行弱化提示，不参与命中与排版。
pub(super) fn paint_empty_hint(
    frame: &mut Frame,
    engine: &mut LayoutEngine,
    labels: &mut crate::chrome::LabelCache,
    theme: &crate::theme::Theme,
    scale: f32,
    x: f32,
    y: f32,
) {
    if let Some(lab) = labels.get_or_insert(engine, t(Key::DocEmptyHint), theme.muted, scale) {
        frame.blit(
            &lab.pixels,
            lab.w,
            lab.h,
            x.round() as i32,
            y.round() as i32,
        );
    }
}

impl App {
    /// 代码块头部控件几何：只对 WYSIWYG（非源码/非打印）下的可见围栏块生效。
    /// 位置随 `g.top` / 滚动 / scale 推导，缩放与 DPI 变化后自然稳定。
    pub(crate) fn code_header_layout(&self, g: &BlockGeom) -> Option<CodeHeaderLayout> {
        if self.source_mode() || self.window_state.print.is_some() || self.block_hidden(g) {
            return None;
        }
        let BlockKind::FencedCode(lang) = &g.kind else {
            return None;
        };
        let scale = self.input_state.scale;
        let vp = self.viewport();
        // 代码块首行按代码行高（21）锚定，不跟正文 26 错位。
        let line_h =
            self.engine.doc_line_height() * crate::tokens::typography::CODE_LINE_SCALE * scale;
        let line_top = vp.y + g.top - self.window_state.scroll_y;
        if line_top >= vp.y + vp.h || line_top + line_h <= vp.y {
            return None; // 首行不在视口：不绘制、不可命中
        }
        let pad_x = crate::tokens::doc::CODE_PAD_X * scale;
        let h = (crate::tokens::paint::CODE_HEADER_BUTTON_H * scale)
            .round()
            .max(crate::tokens::paint::CODE_HEADER_BUTTON_H_MIN);
        let w = (crate::tokens::paint::CODE_HEADER_BUTTON_W * scale)
            .round()
            .max(crate::tokens::paint::CODE_HEADER_BUTTON_W_MIN);
        // 锚定代码卡右上角：卡片宽度跟随最长行（与 code_bg 同源光栅宽度）；
        // 首帧无光栅时回退版心右缘，下一帧即稳定到卡片右缘。
        let base = self.base_key();
        let caret = self.effective_caret();
        let ink_w = self
            .cache
            .raster_key(
                g.id,
                &g.kind,
                g.range,
                base,
                caret,
                self.toc_layout_epoch(g),
            )
            .and_then(|k| self.cache.raster(g.id, k))
            .map(|r| r.1 as f32);
        let right = match ink_w {
            Some(rw) => self.content_x() + rw.max(w + pad_x),
            None => self.content_x() + self.content_width() - pad_x,
        };
        Some(CodeHeaderLayout {
            button: Rect {
                x: right - w,
                y: line_top + (line_h - h) * crate::tokens::paint::HALF,
                w,
                h,
            },
            label: lang
                .as_deref()
                .and_then(crate::view::highlight::language_label),
            copied: self.window_state.code_copied == Some(g.id),
            line_top,
            line_h,
        })
    }

    /// 行内公式图：tex 内容寻址缓存；未命中时渲染并写缓存，失败记入失败表并返回 None
    /// （调用方降级为源码/文本显示，正文与表格单元格共用同一策略与缓存）。
    pub(crate) fn inline_math_image(&mut self, tex: &str) -> Option<&crate::math::MathImage> {
        let key = self.inline_key();
        let dpi_q = self.dpi_q();
        if self.cache.inline_failed(tex, dpi_q) {
            return None;
        }
        if self.cache.inline_math(tex, key).is_none() {
            let scale = self.input_state.scale;
            let fg = self.input_state.theme.fg;
            match self.ports.math.render(tex, false, scale, fg) {
                Ok(img) => {
                    self.cache
                        .inline_math
                        .insert(tex.to_owned(), Memo { key, value: img });
                }
                Err(e) => {
                    eprintln!("行内公式渲染失败（降级为源码显示）: {e}");
                    self.cache.inline_failed.insert(
                        tex.to_owned(),
                        Memo {
                            key: dpi_q,
                            value: (),
                        },
                    );
                    return None;
                }
            }
        }
        self.cache.inline_math(tex, key)
    }

    /// 补齐缺失布局（键命中则零开销）。Reveal 激活已并入布局键，光标移动后
    /// 指纹失配即自动重排，无需另设失效调用（ADR-009 决策四）。
    /// 行内公式（切片 8）：块内非激活 Math 节点渲染出图（tex 内容寻址缓存），
    /// 传占位信息给 layout；失败记 inline_failed 降级源码显示，不每帧重试。
    /// 文档内图片（切片 13）：非激活 Image 节点按文档目录解析相对 URL，经 ImageLoader
    /// 加载自然尺寸位图；宽超版心等比缩放后占位；失败/远程 URL 降级 alt 文本。
    pub(crate) fn ensure_layouts_range(&mut self, indices: std::ops::Range<usize>) {
        let width = self.content_width();
        let caret = self.effective_caret();
        let base = self.base_key();
        let reveal_all = self.source_mode();
        // 纯文本行视图：等宽、按版心软换行、统一行高（合成行块已在 ensure_layouts_visible 建好）。
        self.engine.set_plain_lines(self.source_plain_active());
        // 脚注编号表：每轮构建一次（O(引用数)），块内查询 O(1)，不逐块回查会话。
        let footnotes = self.footnote_ctx();
        self.engine.set_scale(self.input_state.scale);
        let Some(blocks) = self.index.blocks.get(indices) else {
            return;
        };
        // TOC 目录条目：仅文档含标记块且需要渲染目录时才扫描标题（编辑/源码态零成本）。
        let mut toc_entries: Option<Vec<(u8, String)>> = None;
        // 先收集待排块与其行内公式/图片（session 借用期），再调渲染器/加载器（&mut self）
        let mut pending = Vec::new();
        for g in blocks {
            if self.block_hidden(g) {
                continue; // 折叠 details 的隐藏子块不排版（展开时再惰性补齐）
            }
            let (id, kind, range) = (g.id, g.kind.clone(), g.range);
            let toc_epoch = self.toc_layout_epoch(g);
            // `[TOC]` 标记：视图态渲染生成目录，源码态/光标在块内时原样显示标记。
            let toc_rendered =
                g.toc_marker && !reveal_all && !(range.start <= caret && caret <= range.end);
            if self
                .cache
                .layout(id, &kind, range, base, caret, toc_epoch)
                .is_some_and(|l| l.toc_rendered == toc_rendered)
            {
                continue;
            }
            let text = self.editor.session().text_slice(range).unwrap_or_default();
            let toc_text = if toc_rendered {
                let entries = toc_entries.get_or_insert_with(|| self.toc_entries());
                Some(crate::view::toc_display_text(entries))
            } else {
                None
            };
            let inlines = self
                .editor
                .session()
                .block_inlines_within(id, MAX_BLOCK_BYTES)
                .unwrap_or_default();
            let mut maths: Vec<(Range, String)> = Vec::new(); // (节点区间, tex)
                                                              // (节点区间, url, 显式宽高)：Markdown 图片无显式尺寸（None, None），
                                                              // HTML `<img width height>` 由解析层白名单收集后带下来。
            let mut images: Vec<PendingImage> = Vec::new();
            let mut stack: Vec<&InlineNode> = inlines.iter().collect();
            while let Some(n) = stack.pop() {
                if !node_active(n.range, caret) {
                    match n.kind {
                        InlineKind::Math => {
                            let tex = self
                                .editor
                                .session()
                                .text_slice(n.content)
                                .unwrap_or_default();
                            maths.push((n.range, tex));
                        }
                        InlineKind::Image => {
                            if let Some(url) = n.url {
                                let url = self.editor.session().text_slice(url).unwrap_or_default();
                                images.push(PendingImage {
                                    range: n.range,
                                    url,
                                    explicit: (None, None),
                                    align: None,
                                });
                            }
                        }
                        // 行内/块级 `<img src alt>`：本地 src 走与 Markdown Image 相同的
                        // 加载/缩略图路径；远程地址由解析层存在 `remote_src`（src 为空），
                        // 这里与 Markdown 远程图片走同一套按需加载。
                        InlineKind::HtmlSelfClosed {
                            tag: HtmlTag::Img,
                            ref attrs,
                        } => {
                            if let Some(src) = attrs.src.as_deref().or(attrs.remote_src.as_deref())
                            {
                                images.push(PendingImage {
                                    range: n.range,
                                    url: src.to_string(),
                                    explicit: (attrs.width, attrs.height),
                                    align: attrs.align,
                                });
                            }
                        }
                        _ => {}
                    }
                }
                stack.extend(n.children.iter());
            }
            // B3：行内/容器内 `<details>` 折叠输入（仅含该标记的块才扫描，普通块零开销）。
            // 容器块（引用/列表）里的标签常退化为 HtmlLiteral，行内节点树收集不到，
            // 由 `block_details_spans` 的逐行扫描分支补齐；两者按开标签偏移去重。
            let folds: Vec<InlineFold> = if text.contains("<details") {
                let body = text.strip_suffix('\n').unwrap_or(&text);
                block_details_spans(&kind, body, &inlines, range)
                    .into_iter()
                    .map(|s| InlineFold {
                        body: s.body,
                        expanded: self.ui_state.expanded_inline_details.contains(&(id, s.key)),
                    })
                    .collect()
            } else {
                Vec::new()
            };
            pending.push((
                id,
                kind,
                range,
                text,
                inlines,
                maths,
                images,
                folds,
                toc_text,
                g.toc_marker,
                g.toc_list,
                toc_epoch,
            ));
        }
        let image_base = self.input_state.revs.image_base;
        for (
            id,
            kind,
            range,
            text,
            inlines,
            maths,
            images,
            folds,
            toc_text,
            toc_marker,
            toc_list,
            toc,
        ) in pending
        {
            let mut imgs = Vec::new();
            let container = self.editor.session().block_container(id);
            let img_max_w = self.image_max_width(container, width);
            // B4：行内图片限高 4×正文行高；独占一行改用「窗口可视高度 × 80%」——
            // 行高倍数会把正常截图压成小黑块。宽度上限 = 版心宽 - 容器内边距。
            // 独占判定按「图片所在视觉行」而非整块：段落里图片后另起一行的正文
            // （如 `![a](p.png)\nX`）不应把该图降级为行内小图。
            // 非显式尺寸时仅缩小、不放大。
            let scale = self.input_state.scale;
            let line_h = self.engine.doc_line_height() * scale;
            let inline_max_h = crate::tokens::doc::IMG_INLINE_LINES * line_h;
            for (nrange, tex) in maths {
                // 失败记忆/渲染失败 → 降级源码（Reveal 消隐态）显示，不每帧重试。
                let Some(img) = self.inline_math_image(&tex) else {
                    continue;
                };
                imgs.push(InlineImg {
                    range: nrange,
                    key: InlineAsset::Math(tex),
                    width: img.width,
                    height: img.height,
                    baseline: img.baseline,
                    align: None,
                });
            }
            // 图片题注候选（独立图片 + alt 非空）：与 HTML/PDF 导出共用内核判定
            // （`veil_core::standalone_image_caption`），三端题注语义一致。
            // 缺失图片时题注仍显示（布局层把缺失节点降级为通用占位以避免与 alt 重复）。
            let mut captions: Vec<ImageCaption> = Vec::new();
            if kind == BlockKind::Paragraph {
                if let Some((nr, caption)) =
                    veil_core::standalone_image_caption(&inlines, &text, range.start)
                {
                    captions.push(ImageCaption {
                        range: nr,
                        text: caption,
                    });
                }
            }
            for PendingImage {
                range: nrange,
                url,
                explicit,
                align,
            } in images
            {
                // HTML `width`/`height` 是 CSS 逻辑像素 → 乘 DPI 转布局物理像素。
                let explicit = (
                    explicit
                        .0
                        .map(|v| (v as f32 * scale).round().max(1.0) as u32),
                    explicit
                        .1
                        .map(|v| (v as f32 * scale).round().max(1.0) as u32),
                );
                // 独占判定按「图片所在视觉行」：行内图片不产生题注，避免打断行内排版。
                let standalone = image_is_standalone(&text, range, nrange);
                // 对齐只对独占视觉行的图片生效；行内图片保持基线内联，不跳位。
                let align = standalone.then_some(align).flatten();
                let max_h = if standalone {
                    self.image_max_height()
                } else {
                    inline_max_h
                };
                let key = if let Some(path) = local_image_path(&url, self.doc.path.as_deref()) {
                    let key = path.to_string_lossy().into_owned();
                    if self.cache.image_failed(&key, image_base) {
                        continue;
                    }
                    if self.cache.image(&key, image_base).is_none() {
                        match self.ports.images.load(&path) {
                            Ok(img) => {
                                self.cache.insert_inline_image(
                                    key.clone(),
                                    Memo {
                                        key: image_base,
                                        value: img,
                                    },
                                );
                            }
                            Err(e) => {
                                eprintln!(
                                    "图片加载失败（降级为 alt 文本） {}: {e}",
                                    path.display()
                                );
                                self.cache.image_failed.insert(
                                    key,
                                    Memo {
                                        key: image_base,
                                        value: (),
                                    },
                                );
                                continue;
                            }
                        }
                    }
                    key
                } else if is_remote_image_url(&url) {
                    // 远程图片：默认自动加载；全局阻止/已失败/源码模式 → alt 占位。
                    if self.source_mode()
                        || !self.config.allow_remote_images
                        || self.cache.remote_failed.contains(&url)
                    {
                        continue;
                    }
                    let Some((w, h)) = self.cache.remote_image(&url).map(|i| (i.width, i.height))
                    else {
                        // 本帧占位；首次遇到才发起请求（pending 去重）。
                        self.request_remote_image(&url);
                        continue;
                    };
                    let (dw, dh) =
                        crate::view::image_display_size(w, h, explicit, img_max_w, max_h);
                    imgs.push(InlineImg {
                        range: nrange,
                        key: InlineAsset::Image(url),
                        width: dw,
                        height: dh,
                        baseline: dh, // 底边贴基线
                        align,
                    });
                    continue;
                } else {
                    continue; // 内联 data URL 或草稿相对路径：降级 alt 文本
                };
                let Some(nat) = self.cache.image(&key, image_base) else {
                    // 加载成功后仍取不到（超大图片被缓存策略淘汰的极端路径）：
                    // 与加载失败同义，降级为 alt 文本，不用会 panic 的索引。
                    continue;
                };
                let (dw, dh) = crate::view::image_display_size(
                    nat.width, nat.height, explicit, img_max_w, max_h,
                );
                imgs.push(InlineImg {
                    range: nrange,
                    key: InlineAsset::Image(key),
                    width: dw,
                    height: dh,
                    baseline: dh, // 底边贴基线
                    align,
                });
            }
            // Mermaid 块位图占位：cache 里有该 block_id 的 MermaidImage → 构造 InlineImg
            // 覆盖整个块（含围栏），LayoutEngine 用 NBSP 占位 + paint 按 key blit。
            // 位图是「CSS 尺寸 × 光栅倍率」的副本（`px_to_pt` 记录倍率），不能直接把
            // 像素当逻辑尺寸：宽图会越出版心并与相邻块重叠。这里还原 CSS 尺寸、乘以
            // 界面 DPI，再复用图片的限宽/限高口径。
            if matches!(kind, BlockKind::Mermaid) {
                if let Some(bm) = self.cache.mermaid(id) {
                    let (dw, dh) = mermaid_display_size(
                        bm.width,
                        bm.height,
                        bm.px_to_pt,
                        scale,
                        img_max_w,
                        self.image_max_height(),
                    );
                    imgs.push(InlineImg {
                        range,
                        key: InlineAsset::Mermaid(id.0.to_string()),
                        width: dw,
                        height: dh,
                        baseline: dh,
                        align: None,
                    });
                }
            }
            let l = match toc_text {
                Some(toc) => self.engine.layout_toc(&toc, width),
                None => {
                    let mut l = self.engine.layout_block_with_captions_in_container(
                        kind.clone(),
                        &text,
                        range,
                        &inlines,
                        width,
                        caret,
                        &imgs,
                        reveal_all,
                        Some(footnotes.as_ref()),
                        &folds,
                        // 有序列表显示编号：编号在块索引层按文档顺序派生（BlockKind 不含起始号）。
                        self.index.list_ordinals.get(&id).copied(),
                        toc_list,
                        &captions,
                        container.quote_depth,
                    );
                    l.toc_source = toc_marker;
                    l
                }
            };
            let reveal = l.reveal_state(&kind, range, caret);
            self.cache.layouts.insert(
                id,
                Memo {
                    key: LayoutKey {
                        base,
                        reveal,
                        toc,
                        highlight_epoch: self.engine.highlight_epoch,
                    },
                    value: l,
                },
            );
            // 块高从估算变为实测：标记几何待重算，渲染帧只做一次 O(块数) 累计。
            self.index.geometry_stale = true;
        }
    }

    /// 发起远程图片请求（pending 去重）：全局阻止/已失败/源码模式一律不请求。
    pub(crate) fn request_remote_image(&mut self, url: &str) {
        if self.source_mode()
            || !self.config.allow_remote_images
            || self.cache.remote_failed.contains(url)
        {
            return;
        }
        if self.cache.remote_pending.insert(url.to_string()) {
            self.ports.images.request_remote(url);
        }
    }

    /// 光标在块内为源码态不渲染；失败记入 math_failed 不再每帧重试（降级源码显示）。
    /// 源码模式整块显示原文，不需要公式图，也不产图缓存。
    pub(crate) fn ensure_math_range(&mut self, indices: std::ops::Range<usize>) {
        if self.source_mode() {
            return;
        }
        let caret = self.effective_caret();
        let scale = self.input_state.scale;
        let fg = self.input_state.theme.fg;
        let Some(blocks) = self.index.blocks.get(indices.clone()) else {
            return;
        };
        for g in blocks {
            let (id, kind, range) = (g.id, g.kind.clone(), g.range);
            if kind != BlockKind::Math
                || (range.start <= caret && caret <= range.end)
                || self.cache.math(id, self.math_key(id)).is_some()
                || self.cache.math_failed(id, self.math_fail_key(id))
            {
                continue;
            }
            let Some(tex) = self.editor.session().math_source(id) else {
                continue;
            };
            match self.ports.math.render(&tex, true, scale, fg) {
                Ok(img) => {
                    self.cache.math_imgs.insert(
                        id,
                        Memo {
                            key: self.math_key(id),
                            value: img,
                        },
                    );
                    self.index.geometry_stale = true;
                }
                Err(e) => {
                    eprintln!("公式渲染失败（降级为源码显示）: {e}");
                    self.cache.math_failed.insert(
                        id,
                        Memo {
                            key: self.math_fail_key(id),
                            value: (),
                        },
                    );
                    self.index.geometry_stale = true;
                }
            }
        }
    }

    /// 仅渲染视口内（含 overscan）的数学块。
    pub(crate) fn ensure_math_visible(&mut self) {
        let range = self.visible_index_range();
        self.ensure_math_range(range);
    }

    /// 测试专用：全量数学渲染。
    #[cfg(test)]
    pub(crate) fn ensure_math(&mut self) {
        self.ensure_math_range(0..self.index.blocks.len());
    }

    /// 数学块当前是否按渲染图显示：光标在块内（Reveal 同语义）或未渲染时显示源码。
    pub(crate) fn math_shows_image(&self, id: BlockId, range: &veil_core::Range) -> bool {
        if self.source_mode() {
            return false; // 源码模式：全文显原文，不渲染公式图
        }
        let caret = self.effective_caret();
        !(range.start <= caret && caret <= range.end)
            && self.cache.math(id, self.math_key(id)).is_some()
    }

    /// 公式块渲染失败且当前不是按源码编辑时，返回失败提示 key（失败不再静默）。
    /// 只在块级提示一次，不新增弹窗、不改布局高度。
    pub(crate) fn math_failure_notice(&self, id: BlockId, range: &Range) -> Option<Key> {
        (!self.math_shows_image(id, range)
            && self.cache.math_failed(id, self.math_fail_key(id))
            && !node_active(*range, self.effective_caret()))
        .then_some(Key::MathRenderFailedHint)
    }
}

/// 是否为可加载的远程图片地址：trim 后大小写不敏感匹配 `http://` / `https://`。
/// 与 `local_image_path` 的 scheme 判定互补：凡带其它 scheme（data:/file:）都不远程加载。
pub(crate) fn is_remote_image_url(url: &str) -> bool {
    let url = url.trim();
    let b = url.as_bytes();
    (b.len() >= 8 && b[..8].eq_ignore_ascii_case(b"https://"))
        || (b.len() >= 7 && b[..7].eq_ignore_ascii_case(b"http://"))
}

/// 消除路径中的 `.` / `..` 而不访问文件系统（不 `canonicalize`，不存在的文件也能安全解析）。
/// 规则：
/// - `Component::CurDir` 跳过
/// - `Component::ParentDir` 弹出上一个非根组件；若输入就是 `..` 或会越过根，返回 `None`
/// - 保留 Windows 前缀（`C:` / `\\server\share`）与根目录
///
/// 返回 `None` 意味着路径无法在当前语义根下收敛（典型即路径穿越 `/outside-of-root`）。
fn normalize_no_fs(p: &Path) -> Option<PathBuf> {
    let mut out: Vec<Component<'_>> = Vec::new();
    for c in p.components() {
        match c {
            Component::Prefix(_) | Component::RootDir => {
                out.push(c);
            }
            Component::CurDir => {}
            Component::ParentDir => match out.last() {
                Some(Component::Prefix(_)) | Some(Component::RootDir) | None => return None,
                _ => {
                    out.pop();
                }
            },
            Component::Normal(_) => out.push(c),
        }
    }
    if out.is_empty() {
        Some(PathBuf::from("."))
    } else {
        Some(out.iter().collect::<PathBuf>())
    }
}

/// 大小写不敏感（Windows 友好）的 `Component` 相等比较，用于前缀校验。
/// 只对 `Prefix`（Windows 盘符/UNC 服务器）与 `Normal` 组件做 ASCII 小写归一。
///
/// 注：`Component::Normal(&OsStr)` —— `x` 已是 `&OsStr`，直接 `.to_string_lossy()`。
/// `PrefixComponent` 暴露原始前缀串的稳定方式是 `as_os_str`；若该 API 不稳定，
/// 编译阶段会给出明确提示，届时降级为组件级精确相等比较（Windows 盘符大小写
/// 差异场景下误拒绝概率极低，安全优先）。
fn component_eq_ci<'a, 'b>(a: &Component<'a>, b: &Component<'b>) -> bool {
    match (a, b) {
        (Component::CurDir, Component::CurDir)
        | (Component::ParentDir, Component::ParentDir)
        | (Component::RootDir, Component::RootDir) => true,
        (Component::Normal(x), Component::Normal(y)) => x
            .to_string_lossy()
            .eq_ignore_ascii_case(&y.to_string_lossy()),
        // PrefixComponent::as_os_str 在 stable 可用；它返回内部原始前缀字节。
        (Component::Prefix(px), Component::Prefix(py)) => {
            let ax = px.as_os_str().to_string_lossy().to_ascii_lowercase();
            let ay = py.as_os_str().to_string_lossy().to_ascii_lowercase();
            ax == ay
        }
        _ => false,
    }
}

/// 检查 `candidate` 是否位于 `root` 目录下（前缀语义、大小写不敏感、已归一）。
/// 要求 `root` 至少包含一个 `Normal` 组件（即不能直接以根目录作为文档目录）。
fn is_contained_within(root: &Path, candidate: &Path) -> bool {
    let mut rc = root.components();
    let mut cc = candidate.components();
    loop {
        let a = rc.next();
        let b = cc.next();
        match (a, b) {
            (None, None) => return true,     // 等长且完全一致
            (None, Some(_)) => return true,  // root 已耗尽 → candidate 以前缀 root 开头，是后代 ✓
            (Some(_), None) => return false, // candidate 更短，不可能是 root 的后代
            (Some(x), Some(y)) => {
                if !component_eq_ci(&x, &y) {
                    return false;
                }
            }
        }
    }
}

/// 图片 URL → 本地路径（切片 13）。相对 URL 相对文档所在目录；草稿（无路径）的
/// 相对 URL 无法解析；`http:`/`https:`/`data:`/`file:` 等带 scheme 的 URL v0 不加载。
/// Windows 盘符（`C:`）只 1 个字母，不误判为 scheme。
///
/// 安全：返回的路径必须落在文档目录内。实现上先对 `doc_parent` 与拼接后路径做
/// 无文件系统访问的 `.` / `..` 消除（见 `normalize_no_fs`），再做前缀匹配。百分号
/// 编码穿越（`%2E%2E`）在百分号解码后自然触发同一条校验。
pub(crate) fn local_image_path(url: &str, doc: Option<&Path>) -> Option<PathBuf> {
    let url = url.trim();
    if url.is_empty() {
        return None;
    }
    if let Some((scheme, _)) = url.split_once(':') {
        if scheme.len() >= 2 && scheme.chars().all(|c| c.is_ascii_alphabetic()) {
            return None;
        }
    }
    // 百分号编码的中文/空格路径（`%E4%B8%AD` / `%20`）按 UTF-8 解码后再解析；
    // 与 HTML 导出的资产路径口径一致（veil_core::percent_decode_path）。
    let decoded = veil_core::percent_decode_path(url);
    let p = Path::new(&decoded);

    // 无文档上下文时，仅绝对路径且自归一后不越界（不含 `..`）才放行。
    let (base_dir, raw_candidate) = match (doc, p.is_absolute()) {
        (None, false) => return None,
        (None, true) => (None, p.to_path_buf()),
        (Some(d), false) => {
            let parent = d.parent()?;
            (Some(parent.to_path_buf()), parent.join(p))
        }
        (Some(d), true) => (Some(d.parent()?.to_path_buf()), p.to_path_buf()),
    };

    let candidate = normalize_no_fs(&raw_candidate)?;

    if let Some(base) = base_dir {
        let base_norm = normalize_no_fs(&base)?;
        if !is_contained_within(&base_norm, &candidate) {
            return None;
        }
    } else {
        // 草稿无文档：拒绝任何会越出自身根的绝对路径（等价于 `normalize_no_fs` 已做过
        // 根穿越检查）。这里不再额外约束，避免引入不必要的误伤。
    }

    Some(candidate)
}

/// 图片显示尺寸（仅宽度上限；测试与历史调用口径）。生产路径统一走
/// `view::fit_size_box`（同时限宽限高，B4）。
#[cfg(test)]
pub(crate) fn fit_size(w: u32, h: u32, max_width: f32) -> (u32, u32) {
    crate::view::fit_size_box(w, h, max_width, f32::MAX)
}

/// Mermaid 位图的逻辑显示尺寸。
///
/// 位图是「SVG 的 CSS 尺寸 × 光栅倍率」的副本，`px_to_pt = 72 / (96 * scale)`
/// 记录了倍率；直接把位图像素当逻辑尺寸会让宽图（≥2000px）越出版心。
/// 这里先还原 CSS 像素，再乘界面 DPI 得到逻辑像素，最后复用图片的限宽/限高
/// 口径（`image_display_size` → `fit_size_box`，只缩小不放大）。
pub(super) fn mermaid_display_size(
    bmp_w: u32,
    bmp_h: u32,
    px_to_pt: f32,
    ui_scale: f32,
    max_w: f32,
    max_h: f32,
) -> (u32, u32) {
    // px_to_pt = 72 / (96 * raster) → CSS px = 位图 px * px_to_pt * 96 / 72。
    // 非法/缺失换算比时按默认光栅倍率 2.0 还原（与 `svg_to_bitmap` 的 clamp 下限一致）。
    let css_per_bmp = if px_to_pt.is_finite() && px_to_pt > 0.0 {
        px_to_pt * (crate::tokens::paint::PX_PER_INCH / crate::tokens::paint::PT_PER_INCH)
    } else {
        crate::tokens::paint::HALF
    };
    let ui = if ui_scale.is_finite() && ui_scale > 0.0 {
        ui_scale
    } else {
        1.0
    };
    let nat_w = (bmp_w as f32 * css_per_bmp * ui).round().max(1.0) as u32;
    let nat_h = (bmp_h as f32 * css_per_bmp * ui).round().max(1.0) as u32;
    crate::view::image_display_size(nat_w, nat_h, (None, None), max_w, max_h)
}

/// Mermaid 块「已排队 / 渲染中」的轻量提示：块右上角一枚小胶囊（surface 底 + 次要文字）。
/// 只在尚未出图时绘制，回包后（成功/失败）随 `mermaid_block_loading` 归 false 自然消失；
/// 用静态文字而不是动画，避免每帧重绘引起闪烁。
#[allow(clippy::too_many_arguments)] // 绘制辅助参数天然多
pub(super) fn paint_mermaid_loading(
    frame: &mut Frame,
    engine: &mut LayoutEngine,
    labels: &mut crate::chrome::LabelCache,
    theme: &crate::theme::Theme,
    scale: f32,
    x: f32,
    width: f32,
    y: i32,
) {
    let Some(lab) = labels.get_or_insert(engine, t(Key::MermaidLoading), theme.muted, scale) else {
        return;
    };
    let pad_x = (crate::tokens::paint::MERMAID_PILL_PAD_X * scale)
        .round()
        .max(crate::tokens::paint::MERMAID_PILL_PAD_MIN);
    let pad_y = (2.0 * scale).round().max(1.0);
    let w = lab.w as f32 + pad_x * 2.0;
    let h = lab.h as f32 + pad_y * 2.0;
    let bx = (x + width - w).round() as i32;
    let by = y + (2.0 * scale).round() as i32;
    frame.fill_rounded_rect(
        bx,
        by,
        w.round() as u32,
        h.round() as u32,
        (h * crate::tokens::paint::HALF).min(crate::tokens::paint::MERMAID_PILL_RADIUS_MAX * scale),
        theme.popup_bg,
    );
    frame.blit(
        &lab.pixels,
        lab.w,
        lab.h,
        bx + pad_x.round() as i32,
        by + pad_y.round() as i32,
    );
}
