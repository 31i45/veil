//! 几何编排：视口/版心、块高、光标坐标与可见性判定。

use crate::app::App;
use crate::chrome;
use crate::document::block_index::{gap_after, gap_between, BlockGeom};
use crate::geometry::{BASE_FONT_SIZE, BASE_LINE_HEIGHT, MARGIN};
use crate::view::{history, outline};
use veil_core::{BlockContainer, BlockKind, Range};

impl App {
    // ── 几何编排（原 geometry.rs）：视口区间/块高/光标坐标/Reveal 指纹 ────────────

    /// 屏幕版心 `(x, width)`（物理像素）：运行时边距 + 可读列宽上限 + 居中。
    ///
    /// 边距与上限都从 `LayoutEngine` 读取（配置档位在启动/设置确认时落进去）；
    /// 打印路径不经过这里，仍用固定 `MARGIN`（PDF 语义不受设置影响）。
    fn doc_content_span(&self) -> (f32, f32) {
        let (w, _) = self.win_size();
        let scale = self.input_state.scale;
        let reserved_right = chrome::SCROLL_W * scale
            + if self.ui_state.outline.open {
                outline::PANEL_W * scale
            } else {
                0.0
            };
        let reserved_left = if self.ui_state.history.open {
            history::PANEL_W * scale
        } else {
            0.0
        };
        crate::geometry::content_span(
            w as f32,
            scale,
            self.engine.doc_margin_px(),
            self.engine.doc_readable_cols(),
            reserved_right,
            reserved_left,
        )
    }

    pub(crate) fn content_width(&self) -> f32 {
        // 打印：无滚动条/大纲面板，版心 = 页宽 - 两侧页边距（3b），不受屏幕档位影响
        if self.window_state.print.is_some() {
            let (w, _) = self.win_size();
            return (w as f32 - 2.0 * MARGIN * self.input_state.scale).max(32.0);
        }
        self.doc_content_span().1
    }

    /// 文档内容坐标系横向原点（物理像素）：打印为左边距；
    /// 屏幕语义下超宽窗口把版心居中，窄窗口等于左边距。
    pub(crate) fn content_x(&self) -> f32 {
        if self.window_state.print.is_some() {
            return MARGIN * self.input_state.scale;
        }
        self.doc_content_span().0
    }

    /// 容器内表格的水平缩进（物理像素）：引用每层一级、列表按内容列。
    /// 与正文同源缩放：外层引用条在版心左侧 8px，表格内容随层右移。
    pub(crate) fn table_indent(&self, container: BlockContainer) -> f32 {
        let scale = self.input_state.scale;
        (f32::from(container.quote_depth) * crate::tokens::doc::QUOTE_STEP
            + f32::from(container.list_indent) * crate::tokens::doc::LIST_STEP)
            * scale
    }

    /// 行内图片可用的最大宽度（B4）：版心宽扣除容器内边距
    /// （引用/列表缩进 + details 卡片内边距），至少 32px。
    pub(crate) fn image_max_width(&self, container: BlockContainer, width: f32) -> f32 {
        let pad = self.table_indent(container)
            + if container.details {
                crate::tokens::doc::DETAILS_PAD * self.input_state.scale
            } else {
                0.0
            };
        (width - pad).max(32.0)
    }

    /// 独占一行图片的高度上限（物理像素）：窗口可视高度 × 80%。
    /// 与版心宽上限一起由 `fit_size_box` 取较小比例，从而「等比适配、不溢出视口」。
    /// 该值是布局输入（缓存键 `BaseKey::img_h_q` 收录其整数像素值），
    /// 因此窗口高度变化会让旧布局自动失配重排。
    pub(crate) fn image_max_height(&self) -> f32 {
        (self.viewport().h * crate::tokens::doc::IMG_STANDALONE_VIEWPORT_RATIO).max(1.0)
    }

    /// 打印态超高显示公式的等比缩放系数（1.0 = 不缩放；仅打印态且图像高于
    /// 一页可用高时 < 1）。
    ///
    /// 「一页可用高」= 页帧高 × `IMG_STANDALONE_VIEWPORT_RATIO`：打印视口即页帧，
    /// 与独立图片/Mermaid 共用同一上限。PDF 侧的对应规则在
    /// `pdf_layout::push_math_image`：可用高 = `content_h - 12pt`（`content_h` 已
    /// 扣除上下页边距，12pt 预留块前后间距）；打印页帧含页边距，故按视口比例取。
    /// 屏幕常规编辑恒为 1.0，不因打印才出现的规则改变块高/命中。
    pub(crate) fn math_print_scale(&self, img_h: f32) -> f32 {
        if self.window_state.print.is_none() || img_h <= 0.0 {
            return 1.0;
        }
        let avail = self.image_max_height();
        if img_h > avail {
            avail / img_h
        } else {
            1.0
        }
    }

    /// 数学图的实际显示尺寸（物理像素）：屏幕态 = 原尺寸；打印态超高时等比缩小。
    /// 块高度、blit 尺寸与命中几何都从这里取，保证三者同口径。
    pub(crate) fn math_display_size(&self, img: &crate::math::MathImage) -> (u32, u32) {
        let k = self.math_print_scale(img.height as f32);
        if k >= 1.0 {
            return (img.width, img.height);
        }
        (
            ((img.width as f32) * k).round().max(1.0) as u32,
            ((img.height as f32) * k).round().max(1.0) as u32,
        )
    }

    /// Front Matter 是否按「非活动态隐藏」处理（REN-SWEEP-001）。
    /// 源码模式恒显示原文；光标进入块内（WYSIWYM）显示原文可编辑；
    /// 打印/导出无光标语义，与 HTML 导出保持一致直接隐藏。
    pub(crate) fn frontmatter_hidden(&self, g: &BlockGeom, caret: usize) -> bool {
        self.block_is_frontmatter(g)
            && !self.source_mode()
            && (self.window_state.print.is_some() || !crate::view::node_active(g.range, caret))
    }

    /// 文档顶部 YAML/TOML Front Matter 解析为 `FrontMatter` 块；但夹具中
    /// 也常见「正文中间单独成段的 TOML Front Matter」示例——内核只认文档首行，
    /// 视图层按同构语法识别段落形态的 TOML Front Matter（不改变块结构/字节），
    /// 使其在 WYSIWYG 非活动态同样隐藏（REN-SWEEP-001）。
    /// 判定结果由索引期缓存（`BlockGeom::frontmatter_like`），此处只读标志：
    /// 每帧 O(块数) 切片解析会拖慢大文档真实击键（DEF-RENDER-FINAL-001）。
    pub(crate) fn block_is_frontmatter(&self, g: &BlockGeom) -> bool {
        g.frontmatter_like
    }

    /// 是否因祖先 details 折叠而不可见（B3）。几何重算期间块表被临时取走，
    /// 此时回退到预计算的 `details_hidden`；其余时候沿归属链实时判定，
    /// 保证视图态在几何重算之外被直接修改（测试/交互）也立即正确。
    pub(crate) fn block_hidden(&self, g: &BlockGeom) -> bool {
        if self.window_state.print.is_some() {
            return false;
        }
        if g.container.details_depth == 0 {
            return false;
        }
        if self.index.blocks.is_empty() {
            return g.details_hidden;
        }
        let mut parent = g.details_parent;
        if parent.is_none() {
            let want = g.container.details_depth - 1;
            parent = self
                .index
                .blocks
                .iter()
                .rev()
                .filter(|b| b.range.start < g.range.start)
                .find(|b| {
                    matches!(b.kind, BlockKind::Details { .. }) && b.container.details_depth == want
                })
                .map(|b| b.id);
        }
        while let Some(id) = parent {
            if !self.ui_state.expanded_details.contains(&id) {
                return true;
            }
            parent = self
                .index
                .blocks
                .iter()
                .find(|b| b.id == id)
                .and_then(|h| h.details_parent);
        }
        false
    }

    /// 块是否完全在扩展视口外（复用 `visible_index_range` 的口径：上一屏 + 下一屏 overscan）。
    /// 用于几何重算跳过 cache miss 的 offscreen 块，避免全量 LayoutKey 比对。
    fn block_is_offscreen(&self, g: &BlockGeom) -> bool {
        let vp = self.viewport();
        let lo = self.window_state.scroll_y - vp.h;
        let hi = self.window_state.scroll_y + 2.0 * vp.h;
        let bot = g.top + g.height;
        g.top > hi || bot < lo
    }

    /// details 卡片需额外覆盖的子块高度（B3：所有层级更深的后续块）。
    /// 按块高 + 与几何一致的段距累加（隐藏子块高度 0、组内段距 0），
    /// 不依赖子块 `top` 是否已重算，视图态变化后可立即取到正确高度。
    pub(crate) fn details_children_height(&self, g: &BlockGeom) -> f32 {
        let Some(i) = self.index.blocks.iter().position(|b| b.id == g.id) else {
            return 0.0;
        };
        let scale = self.input_state.scale;
        let mut total = 0.0;
        // 首子块与头块之间同样有段距（见 gap_between 的头块→首子块分支）。
        let mut prev: Option<&BlockGeom> = Some(g);
        for next in &self.index.blocks[i + 1..] {
            if next.container.details_depth <= g.container.details_depth {
                break;
            }
            if self.block_hidden(next) {
                continue; // 折叠子块整组 0 高，也不贡献段距
            }
            if let Some(p) = prev {
                let blank = self.blank_lines_in_gap(p.range, next.range);
                total += gap_between(
                    &p.kind,
                    p.range,
                    p.container,
                    &next.kind,
                    next.range,
                    next.container,
                    blank,
                    self.engine.doc_line_height(),
                ) * scale;
            }
            total += self.block_height(next);
            prev = Some(next);
        }
        total
    }

    /// 文档总高（含首尾外边距），滚动条与滚轮钳位依据。
    pub(crate) fn doc_height(&self) -> f32 {
        if self.index.blocks.is_empty() {
            2.0 * self.engine.doc_margin_px() * self.input_state.scale
        } else {
            self.index.total_h
        }
    }

    /// 文本布局缺失（键失配或视口外未排版）时回退廉价估算高度。
    /// 数学/表格分别取渲染图与网格高度（键校验与绘制同源）。
    pub(crate) fn block_height(&self, g: &BlockGeom) -> f32 {
        self.block_height_with(g, self.base_key(), self.effective_caret())
    }

    /// `block_height` 的内核：基础键与光标由调用方预先取好，供几何重算的
    /// O(块数) 循环复用，避免每块重复构造全文派生键。
    pub(crate) fn block_height_with(
        &self,
        g: &BlockGeom,
        base: crate::view::cache::BaseKey,
        caret: usize,
    ) -> f32 {
        // B3：折叠 details 的隐藏子块不渲染、不占高度（不是光栅裁剪）。
        if self.block_hidden(g) {
            return 0.0;
        }
        // REN-SWEEP-001：非活动态 Front Matter 折叠为零内容高度，但保留一条
        // 可点击折叠条（打印态仍为 0）：否则整块消失后无法用鼠标进入编辑。
        if self.frontmatter_hidden(g, caret) {
            if self.window_state.print.is_some() {
                return 0.0;
            }
            return (crate::tokens::doc::FM_COLLAPSED_H * self.input_state.scale).round();
        }
        // Details 头块折叠态：只显示 summary 单行 + ▼/▶ 箭头。折叠态是纯 UI 状态，
        // 不参与 layout 缓存 key；直接在 block_height 层面钳高度，避免缓存污染。
        // 光标进入 summary 或右键菜单落光标时也保持同一折叠几何。
        // 打印态恒展开（用户想看完整内容），跳过折叠钳制。
        if let BlockKind::Details { .. } = &g.kind {
            if self.window_state.print.is_none() && !self.ui_state.expanded_details.contains(&g.id)
            {
                // 物理像素：doc_line_height 是逻辑像素基准，几何与文本光栅都乘 scale
                return (self.engine.doc_line_height() * self.input_state.scale).round();
            }
        }
        if g.kind == BlockKind::Math && self.math_shows_image(g.id, &g.range) {
            return self
                .cache
                .math(g.id, self.math_key(g.id))
                .map_or(g.est_h, |m| self.math_display_size(m).1 as f32);
        }
        if g.kind == BlockKind::Table && self.table_shows_grid(g.id, &g.range) {
            return self
                .cache
                .table(g.id, self.table_key(g.id))
                .map_or(g.est_h, |t| t.height);
        }
        // PERF: 视口外 cache miss 直接返回 est_h，跳过 LayoutKey 构造与 reveal_state
        // 比对——recompute_geometry 对 5000+ offscreen 块全量查表曾是首帧瓶颈。
        // 打印态跳过优化（需要全量真实几何）。cache hit 的 offscreen 块仍须走
        // 正常 cache.layout 路径：它们可能是之前滚到过又滚走的，已排好真实高度。
        if self.window_state.print.is_none()
            && self.block_is_offscreen(g)
            && !self.cache.has_layout(g.id)
        {
            return g.est_h;
        }
        self.cache
            .layout(
                g.id,
                &g.kind,
                g.range,
                base,
                caret,
                self.toc_layout_epoch(g),
            )
            .map_or(g.est_h, |l| l.height)
    }

    /// 每视觉行可容纳的字符数（按平均字宽 0.5em 估算，仅用于便宜高度）。
    pub(crate) fn chars_per_line(&self) -> f32 {
        (self.content_width() / (0.5 * BASE_FONT_SIZE * self.input_state.scale)).max(1.0)
    }

    /// 光标所在块索引；文末光标可能落在最后一块的尾换行之后，回退末块。
    pub(crate) fn caret_block_index(&self) -> Option<usize> {
        self.block_index_at_offset(self.editor.caret())
    }

    /// 字节偏移所在块的下标（块区间按文档序排列，二分定位 O(log 块数)）。
    pub(crate) fn block_index_at_offset(&self, offset: usize) -> Option<usize> {
        let blocks = &self.index.blocks;
        let i = blocks.partition_point(|g| g.range.end < offset);
        if blocks
            .get(i)
            .is_some_and(|g| g.range.start <= offset && offset <= g.range.end)
        {
            return Some(i);
        }
        if offset >= self.editor.session().text_len() {
            return blocks.len().checked_sub(1);
        }
        None
    }

    /// 光标前紧邻的尾换行个数（0/1/≥2，按字素回退，多字节字符安全）。
    /// 1 = 同段软换行；≥2 = 段落分隔（markdown 折叠多余空行时的空段落）。
    /// 上限 64：仅用于光标锚定与空行高度累计，避免病态输入逐字素回溯。
    fn trailing_newlines(&self, caret: usize) -> usize {
        let mut n = 0;
        let mut c = caret;
        while n < 64 {
            let Some(p) = self.editor.session().prev_grapheme(c) else {
                break;
            };
            // `\r\n` 按 UAX#29 是单个字素簇：CRLF 文档的回车也必须计入尾换行，
            // 否则光标会落入 caret_xy 的行尾钳制、贴在上一行（I1）。
            if matches!(
                self.editor
                    .session()
                    .text_slice(Range::new(p, c))
                    .as_deref(),
                Some("\n" | "\r\n")
            ) {
                n += 1;
                c = p;
            } else {
                break;
            }
        }
        n
    }

    /// 光标是否完整落在正文视口内（与测试同一 1px 容差，避免取整抖动误判）。
    /// 依赖几何：调用方在几何重算前后各取一次，用于判定「重算把光标挤出视口」。
    pub(crate) fn caret_in_viewport(&mut self) -> bool {
        let vp = self.viewport();
        let (_, cy, ch) = self.caret_screen();
        cy >= vp.y - 1.0 && cy + ch <= vp.y + vp.h + 1.0
    }

    /// 光标屏幕矩形（物理像素，含菜单栏偏移）。(x, y, h)；找不到所在块（空文档）时落视口原点。
    pub(crate) fn caret_screen(&mut self) -> (f32, f32, f32) {
        let caret = self.editor.caret();
        let vp = self.viewport();
        let scale = self.input_state.scale;
        let margin = self.content_x();
        let line_h = BASE_LINE_HEIGHT * scale;
        let scroll = self.window_state.scroll_y;
        // 严格包含（不用文末回退），先分流「光标在块尾换行之后」的情形
        if let Some(i) = self
            .index
            .blocks
            .iter()
            .position(|g| g.range.start <= caret && caret <= g.range.end)
        {
            let (id, start, end, top, is_table) = {
                let g = &self.index.blocks[i];
                (
                    g.id,
                    g.range.start,
                    g.range.end,
                    g.top,
                    g.kind == BlockKind::Table,
                )
            };
            // 网格态表格：源码排版坐标与网格几何不一致，光标改画在活动单元格内容起点
            // （与点击落点、Tab 落点同源，避免「悬空光标」）。
            if is_table
                && self.caret_in_table_cell(id)
                && self.table_shows_grid(id, &Range::new(start, end))
            {
                if let Some((x, y, h)) = self.table_caret_xy(id, top, caret) {
                    return (x, y, h);
                }
            }
            // Enter 后新行尚未成块：布局里没有对应视觉行，钳回末字形会让光标/preedit/
            // IME 候选框贴在上一段末尾（真机缺陷 ①③）。改为锚到文本将出现的位置：
            // 1 个尾换行 = 同段下一视觉行；≥2 = 新段顶边（块底 + 段距）。
            //
            // 纯文本行视图（source_plain_lines）：每一行都是独立块、行尾就是真实
            // 行尾，换行由下一行块承载；此锚定会把光标画到下一行，故跳过。
            if !self.source_plain_active()
                && caret == end
                && caret > start
                && self.trailing_newlines(caret) > 0
            {
                let nl = self.trailing_newlines(caret);
                let kind = self.index.blocks[i].kind.clone();
                self.ensure_block(id);
                if let Some(l) = self.cache.layouts.get(&id) {
                    // 空行高度（B5）：Enter×1 = 同段下一视觉行（块底）；
                    // Enter×n（n≥2）= 块底 + 段距 + (n-1) 个满行高，与
                    // `gap_between` 的空行累计一致，提交前后光标不跳变。
                    let y = if nl == 1 {
                        top + l.height
                    } else {
                        top + l.height
                            + (gap_after(&kind) + (nl - 1) as f32 * self.engine.doc_line_height())
                                * scale
                    };
                    return (margin, vp.y + y - scroll, line_h);
                }
            }
            // 视口外块可能尚未布局：光标路径按需补齐
            self.ensure_block(id);
            if let Some(l) = self.cache.layouts.get(&id) {
                let (x, y, h) = self.engine.caret_xy(l, caret - start);
                return (margin + x, vp.y + top + y - scroll, h);
            }
        }
        // 块间空隙（Enter 产生的空段尚未成块）：锚到下一块顶边 = 新段将出现的位置；
        // 文末无下一块时锚到末块底 + 段距。旧行为落视口原点，IME 候选框停在左上角。
        if let Some(next) = self.index.blocks.iter().find(|g| g.range.start >= caret) {
            let top = next.top;
            return (margin, vp.y + top - scroll, line_h);
        }
        if let Some(last) = self.index.blocks.last() {
            let top = last.top;
            let h = self.block_height(last);
            let gap = gap_after(&last.kind);
            // 末块之后仍有尾换行（块区间不含尾部空行）：每个空行占 1 行高（B5）。
            let blank = self.blank_lines_in_gap(last.range, Range::new(caret, caret)) as f32;
            return (
                margin,
                vp.y + top + h + (gap + blank * self.engine.doc_line_height()) * scale - scroll,
                line_h,
            );
        }
        (margin, vp.y + margin - scroll, line_h)
    }
}
