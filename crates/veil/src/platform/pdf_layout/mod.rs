//! Markdown → PDF 版面（Wave 4）：块级排版、按宽度换行、分页、目录、页脚。
//!
//! 设计约束：
//! - 分页与书签**同源**（`pages` 索引即 `outline.page_idx`），禁止二次切分；
//! - 只依赖 `TextMetrics` 与 `MediaProvider` 两个接缝，版面逻辑可纯单测；
//! - 无法渲染的图片/公式一律降级为文本，绝不 panic。

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use veil_core::{
    split_heading_id, BlockId, BlockKind, CellAlign, ImageAlign, InlineKind, InlineNode, Range,
    Session,
};
use veil_ui::i18n::{t, Key};

use crate::error::MediaError;
use crate::platform::pdf::{
    DrawOp, ImageData, OutlineItem, TextMetrics, TextRun, A4_HEIGHT, A4_WIDTH,
};

mod blocks;
mod footnote;
mod inline;

use footnote::collect_footnote_numbers;

mod list;
mod media;
mod table;
mod toc;

// =============================================================================
// 版面几何 / 选项 / 输出
// =============================================================================

/// 一页的几何：A4 + 四边等距页边距（pt）。
#[derive(Clone, Copy)]
pub struct PageGeom {
    pub width: f32,
    pub height: f32,
    pub margin_x: f32,
    pub margin_y: f32,
}

impl PageGeom {
    pub fn a4(margin_mm: f32) -> Self {
        // 与配置解析、设置 UI 共用同一区间：这里不再静默提升/压缩用户可见的取值范围。
        let m = (margin_mm.clamp(veil_ui::EXPORT_MARGIN_MM_MIN, veil_ui::EXPORT_MARGIN_MM_MAX))
            * 72.0
            / 25.4;
        Self {
            width: A4_WIDTH,
            height: A4_HEIGHT,
            margin_x: m,
            margin_y: m,
        }
    }

    pub fn content_w(&self) -> f32 {
        (self.width - 2.0 * self.margin_x).max(120.0)
    }

    fn top(&self) -> f32 {
        self.margin_y
    }

    fn bottom(&self) -> f32 {
        self.height - self.margin_y
    }

    fn content_h(&self) -> f32 {
        (self.bottom() - self.top()).max(80.0)
    }
}

#[derive(Clone, Copy, Default)]
pub struct LayoutOpts {
    pub toc: bool,
    /// 是否绘制页脚 `n / total`（跟随导出设置，默认关闭以保持 `Default` 语义）。
    pub page_numbers: bool,
}

/// 链接注释目标。`Anchor` 是排版中途的临时态（按页内锚点键），
/// 全部页面就绪后统一解析为 `Internal`；解析不到的锚点不输出动作。
#[derive(Clone, Debug, PartialEq)]
pub enum LinkTarget {
    /// 外部 URI（仅 http/https/mailto，且长度受限）。
    Uri(String),
    /// 文档内跳转：最终页下标 + 目标左上角（pt，自页面顶部）。
    Internal { page: usize, x: f32, y: f32 },
    /// 尚未解析的锚点键（不会出现在 `DocLayout` 输出中）。
    Anchor(String),
}

/// 链接注释：页面内矩形（pt，y 自页面顶部）+ 目标。
#[derive(Clone, Debug, PartialEq)]
pub struct LinkAnnot {
    pub page: usize,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub target: LinkTarget,
}

/// 版面产物：页面绘制指令 + 图片资源 + 多级书签 + 链接注释。
pub struct DocLayout {
    pub pages: Vec<Vec<DrawOp>>,
    pub images: Vec<ImageData>,
    pub outline: Vec<OutlineItem>,
    pub links: Vec<LinkAnnot>,
}

/// 媒体接缝：图片与公式解码（实现见 `pdf_media`，单测可注入假实现）。
pub trait MediaProvider {
    fn image(&mut self, path: &Path) -> Result<ImageData, MediaError>;
    fn math(&mut self, tex: &str, display: bool) -> Result<ImageData, MediaError>;
}

// =============================================================================
// 样式与行内条目
// =============================================================================

/// 纸面正文字号：单一来源为 `veil_ui::type_scale`（契约 §3.2 的标题比值除数）。
const BODY_SIZE: f32 = veil_ui::type_scale::PAPER_BODY_PX;
/// 纸面代码字号：正文 × 0.875 = 9.625（契约 §3.3，唯一来源 `type_scale`）。
const CODE_SIZE: f32 = veil_ui::type_scale::paper_code_size();
/// 纸面表格字号：正文 × 0.8 = 8.8（契约 §3.3，唯一来源 `type_scale`）。
const TABLE_SIZE: f32 = veil_ui::type_scale::paper_table_size();

/// 纸面 hairline：按 96 dpi 逻辑像素换算到 PDF 的 pt（1 px = 72/96 pt）。
/// 语义取 `type_scale::hairline`，数值换算后用于表格网格与分隔线（契约 §四）。
const HAIRLINE_PT: f32 = veil_ui::type_scale::hairline * 72.0 / 96.0;

const COL_TEXT: [u8; 3] = [24, 28, 35];
const COL_MUTED: [u8; 3] = [107, 114, 128];
const COL_LINK: [u8; 3] = [37, 99, 235];
const COL_RULE: [u8; 3] = [209, 213, 219];
const COL_CODE_BG: [u8; 3] = [243, 244, 246];

/// 强调色按比例混入白底（Callout 浅底色；与预览 10% 同比例，PDF 恒浅色页面）。
fn tint_on_white(accent: [u8; 3], ratio: f32) -> [u8; 3] {
    let r = ratio.clamp(0.0, 1.0);
    let mix = |a: u8| ((a as f32) * r + 255.0 * (1.0 - r)).round() as u8;
    [mix(accent[0]), mix(accent[1]), mix(accent[2])]
}
const COL_HEAD_BG: [u8; 3] = [249, 250, 251];

/// 表格单元格水平内边距（pt）；行高额外留 `TABLE_PAD * 1.4` 的上下留白。
const TABLE_PAD: f32 = 4.5;

#[derive(Clone, Copy, PartialEq)]
struct Style {
    size: f32,
    bold: bool,
    italic: bool,
    monospace: bool,
    underline: bool,
    strike: bool,
    highlight: Option<[u8; 3]>,
    color: [u8; 3],
}

impl Style {
    fn body() -> Self {
        Self {
            size: BODY_SIZE,
            bold: false,
            italic: false,
            monospace: false,
            underline: false,
            strike: false,
            highlight: None,
            color: COL_TEXT,
        }
    }
}

#[derive(Clone)]
struct BoxItem {
    id: usize,
    w: f32,
    h: f32,
    /// 图顶到基线的距离（pt）。
    baseline: f32,
    /// 独占行图片的水平对齐（`<img align>`）；行内图片为 None。
    align: Option<ImageAlign>,
}

#[derive(Clone)]
enum LItem {
    Ch(char, Style),
    Box(BoxItem),
    /// 链接起点：携带 `Ctx::link_targets` 下标；跨行时每行各成一个矩形。
    LinkOpen(u32),
    LinkClose,
}

fn item_width(it: &LItem, m: &dyn TextMetrics) -> f32 {
    match it {
        LItem::Ch(c, s) => m.width_of_style(*c, s.size, s.monospace),
        LItem::Box(b) => b.w,
        LItem::LinkOpen(_) | LItem::LinkClose => 0.0,
    }
}

/// 贪心换行：优先在空格处断行；CJK 任意断行；超长串硬断。
fn fill_lines(items: Vec<LItem>, max_w: f32, m: &dyn TextMetrics) -> Vec<Vec<LItem>> {
    let max_w = max_w.max(24.0);
    let mut lines: Vec<Vec<LItem>> = Vec::new();
    let mut cur: Vec<LItem> = Vec::new();
    let mut w = 0.0f32;
    let mut last_space: Option<(usize, f32)> = None;

    for it in items {
        let iw = item_width(&it, m);
        if w + iw > max_w && !cur.is_empty() {
            match last_space {
                Some((bi, _bw)) if bi > 0 && bi < cur.len() => {
                    let split = kinsoku_break(&cur, bi, None);
                    let rest = cur.split_off(split);
                    lines.push(cur);
                    cur = rest;
                    last_space = None;
                }
                _ => {
                    let next = match &it {
                        LItem::Ch(c, _) => Some(*c),
                        _ => None,
                    };
                    let split = kinsoku_break(&cur, cur.len(), next);
                    if split < cur.len() {
                        let rest = cur.split_off(split);
                        lines.push(cur);
                        cur = rest;
                    } else {
                        lines.push(std::mem::take(&mut cur));
                    }
                    last_space = None;
                }
            }
            while matches!(cur.first(), Some(LItem::Ch(' ', _))) {
                cur.remove(0);
            }
            w = cur.iter().map(|i| item_width(i, m)).sum();
            if matches!(&it, LItem::Ch(' ', _)) {
                continue;
            }
        }
        w += iw;
        cur.push(it);
        if matches!(cur.last(), Some(LItem::Ch(' ', _))) {
            last_space = Some((cur.len(), w));
        }
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

/// 中文断行禁则用的行首禁排字符（标点/闭符号不得出现在行首）。
fn is_line_start_forbidden(c: char) -> bool {
    matches!(
        c,
        '，' | '。'
            | '、'
            | '；'
            | '：'
            | '？'
            | '！'
            | '）'
            | '〕'
            | '］'
            | '｝'
            | '〉'
            | '》'
            | '」'
            | '』'
            | '】'
            | '”'
            | '’'
            | '…'
            | '‥'
            | '·'
            | '．'
            | ','
            | '.'
            | ';'
            | ':'
            | '?'
            | '!'
            | ')'
            | ']'
            | '}'
    )
}

/// 行尾禁排字符（开符号/开引号不得留在行尾）。
fn is_line_end_forbidden(c: char) -> bool {
    matches!(
        c,
        '（' | '〔'
            | '［'
            | '｛'
            | '〈'
            | '《'
            | '「'
            | '『'
            | '【'
            | '“'
            | '‘'
            | '('
            | '['
            | '{'
    )
}

/// 直觉断点 `n`（[0,n) 留在本行）→ 禁则修正后的断点。
///
/// 只做最小避头尾：行首禁排字符随前一字符一起下移；行尾禁排字符下移。
/// 修正后至少保留一个 item，避免产生空行；`next` 是尚未入行的下一个字符
/// （硬断时断点正好在它之前）。
fn kinsoku_break(cur: &[LItem], n: usize, next: Option<char>) -> usize {
    if cur.is_empty() {
        return n;
    }
    let mut n = n.clamp(1, cur.len());
    let first_char = cur[n.min(cur.len())..]
        .iter()
        .find_map(|it| match it {
            LItem::Ch(c, _) => Some(*c),
            _ => None,
        })
        .or(next);
    // 避头：下一行首字是闭符号 → 把本行末尾的普通字一起带到下一行。
    // 连续闭符号（如 `。」`）最多再带一个字，避免把前一个闭符号留在行首。
    if let Some(c) = first_char {
        if is_line_start_forbidden(c) {
            let mut moved = 0;
            while n >= 2 && moved < 2 {
                let LItem::Ch(prev, _) = &cur[n - 1] else {
                    break;
                };
                n -= 1;
                moved += 1;
                if !is_line_start_forbidden(*prev) {
                    break;
                }
            }
        }
    }
    // 避尾：本行末字是开符号 → 把它推到下一行。
    if n >= 2 {
        if let LItem::Ch(prev, _) = &cur[n - 1] {
            if is_line_end_forbidden(*prev) {
                n -= 1;
            }
        }
    }
    n
}

// =============================================================================
// 版面上下文
// =============================================================================

struct Head {
    level: u8,
    text: String,
    page: usize,
    top_y: f32,
}

/// 链接目标白名单：仅 `http(s)://`、`mailto:` 与文档内 `#锚点`。
/// 危险 scheme（javascript:/file:/data: 等）、含空白/控制字符或超长 URL
/// 一律不生成可执行动作——保持链接样式，但不输出注释。
fn link_target(url: &str) -> Option<LinkTarget> {
    const MAX_URI: usize = 2048;
    let u = url.trim();
    if u.is_empty() || u.len() > MAX_URI || u.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return None;
    }
    if let Some(anchor) = u.strip_prefix('#') {
        return (!anchor.is_empty()).then(|| LinkTarget::Anchor(anchor.to_string()));
    }
    let lower = u.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") || lower.starts_with("mailto:")
    {
        Some(LinkTarget::Uri(u.to_string()))
    } else {
        None
    }
}

struct Ctx<'a> {
    metrics: &'a dyn TextMetrics,
    geom: PageGeom,
    pages: Vec<Vec<DrawOp>>,
    /// 与 `pages` 一一对应：该页内容已推进到的最低 y（自页顶，pt）。
    /// 供跨页块（引用/提示）按页裁剪装饰，避免用整块高度越过页边界。
    page_last_y: Vec<f32>,
    images: Vec<ImageData>,
    heads: Vec<Head>,
    page: usize,
    y: f32,
    /// 行内图片高度上限（正文行高倍数，B4）：默认 2 行，独占一行放宽到 6 行，
    /// 表格单元格 1.5 行。与编辑视图同一策略，保证三通道尺寸一致。
    img_max_lines: f32,
    /// 正在排版的带题注独立图片；加载失败时用通用占位，避免 alt 与题注重复。
    captioned_image: Option<Range>,
    /// 已定义脚注 id → 编号（文档首次引用顺序，与 HTML 导出同源）。
    /// 缺定义的引用不进表：引用处保留可读原文，不生成断号。
    footnotes: HashMap<String, usize>,
    /// 链接注释（页下标为当前页；目录插页后统一平移）。
    links: Vec<LinkAnnot>,
    /// 页内锚点：键 → (页下标, 目标 y)。标题 slug 与脚注双向锚点共用。
    anchors: HashMap<String, (usize, f32)>,
    /// 本轮链接目标表（`LItem::LinkOpen` 携带下标）。
    link_targets: Vec<LinkTarget>,
    /// 正在跨越的链接：(目标下标, 本行起点 x)。行尾闭合本行矩形并保留跨行状态。
    open_link: Option<(u32, f32)>,
    /// Mermaid 渲染结果：BlockId → MermaidImage（SVG + 位图）。
    mermaids: &'a std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>,
    /// 当前块在引用容器内（`container.quote_depth > 0` 且 kind 非引用类）：
    /// 行首 `>` 按 BlockQuote 同一规则等长消隐，避免提升块把前缀带进版面。
    blank_quote: bool,
}

impl<'a> Ctx<'a> {
    fn new(
        metrics: &'a dyn TextMetrics,
        geom: PageGeom,
        mermaids: &'a std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>,
    ) -> Self {
        Self {
            metrics,
            geom,
            pages: Vec::new(),
            page_last_y: Vec::new(),
            images: Vec::new(),
            heads: Vec::new(),
            page: 0,
            y: geom.top(),
            img_max_lines: 2.0,
            captioned_image: None,
            footnotes: HashMap::new(),
            links: Vec::new(),
            anchors: HashMap::new(),
            link_targets: Vec::new(),
            open_link: None,
            mermaids,
            blank_quote: false,
        }
    }

    fn new_page(&mut self) {
        self.pages.push(Vec::new());
        self.page_last_y.push(self.geom.top());
        self.page = self.pages.len() - 1;
        self.y = self.geom.top();
    }

    fn ensure(&mut self, need: f32) {
        if self.y + need > self.geom.bottom() && self.y > self.geom.top() + 1.0 {
            self.new_page();
        }
    }

    fn max_w(&self) -> f32 {
        self.geom.content_w()
    }

    /// 渲染一行（行内条目 → TextRun / Image）。
    fn emit_line(
        &mut self,
        line: Vec<LItem>,
        indent: f32,
        base_size: f32,
        align: CellAlign,
        line_w: f32,
    ) {
        // 基线以上/以下分别取文本与 Box 的最大需求：含行内图片时图顶不得越过
        // 当前 y 压住前一段（尤其是多行题注），文本 descent 也须留在本行高度内。
        let text_h = self.metrics.line_height(base_size);
        let text_above = self.metrics.ascent(base_size);
        let has_text = line.iter().any(|it| matches!(it, LItem::Ch(..)));
        let mut above = if has_text { text_above } else { 0.0 };
        let mut below = if has_text { text_h - text_above } else { 0.0 };
        for it in &line {
            if let LItem::Box(b) = it {
                above = above.max(b.baseline);
                below = below.max(b.h - b.baseline);
            }
        }
        let h = above + below;
        self.ensure(h);
        let line_top = self.y;
        let baseline = self.y + above;

        let mut x = self.geom.margin_x + indent;
        if !matches!(align, CellAlign::None | CellAlign::Left) {
            let wid: f32 = line.iter().map(|i| item_width(i, self.metrics)).sum();
            let slack = (line_w - wid).max(0.0);
            x += if matches!(align, CellAlign::Center) {
                slack / 2.0
            } else {
                slack
            };
        }

        let mut buf = String::new();
        let mut style: Option<Style> = None;
        // 跨行链接：本行从行首重新起算，行尾再闭合（每行一个可点击矩形）。
        if let Some((idx, _)) = self.open_link {
            self.open_link = Some((idx, x));
        }
        for it in line {
            match it {
                LItem::LinkOpen(idx) => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut x,
                        self.metrics,
                        baseline,
                    );
                    self.open_link = Some((idx, x));
                }
                LItem::LinkClose => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut x,
                        self.metrics,
                        baseline,
                    );
                    if let Some((idx, sx)) = self.open_link.take() {
                        self.push_link(idx, sx, x, line_top, h);
                    }
                }
                LItem::Ch(c, st) => {
                    if style != Some(st) {
                        flush_run(
                            &mut self.pages,
                            self.page,
                            &mut buf,
                            &mut style,
                            &mut x,
                            self.metrics,
                            baseline,
                        );
                        style = Some(st);
                    }
                    buf.push(c);
                }
                LItem::Box(b) => {
                    flush_run(
                        &mut self.pages,
                        self.page,
                        &mut buf,
                        &mut style,
                        &mut x,
                        self.metrics,
                        baseline,
                    );
                    // 独占行图片按 align 在可排版宽内偏移；行内图片保持续排位置。
                    let bx = match b.align {
                        Some(ImageAlign::Center) => {
                            self.geom.margin_x + indent + ((line_w - b.w) * 0.5).max(0.0)
                        }
                        Some(ImageAlign::Right) => {
                            self.geom.margin_x + indent + (line_w - b.w).max(0.0)
                        }
                        _ => x,
                    };
                    let top = baseline - b.baseline;
                    self.pages[self.page].push(DrawOp::Image {
                        x: bx,
                        y: top,
                        w: b.w,
                        h: b.h,
                        id: b.id,
                    });
                    x = bx + b.w;
                }
            }
        }
        flush_run(
            &mut self.pages,
            self.page,
            &mut buf,
            &mut style,
            &mut x,
            self.metrics,
            baseline,
        );
        // 行尾仍处于链接内：本行矩形到此为止，跨行状态保留给下一行。
        if let Some((idx, sx)) = self.open_link {
            self.push_link(idx, sx, x, line_top, h);
        }
        self.y += h;
        self.page_last_y[self.page] = self.y;
    }

    /// 记录一个链接标记下标（`LItem::LinkOpen` 引用它）。
    fn link_mark(&mut self, target: LinkTarget) -> u32 {
        self.link_targets.push(target);
        (self.link_targets.len() - 1) as u32
    }

    /// 把 `[x0, x1)` × 本行高登记为链接矩形；零宽（空链接/行首尾相接）跳过。
    fn push_link(&mut self, idx: u32, x0: f32, x1: f32, top: f32, h: f32) {
        if x1 <= x0 + 0.1 {
            return;
        }
        let Some(target) = self.link_targets.get(idx as usize).cloned() else {
            return;
        };
        self.links.push(LinkAnnot {
            page: self.page,
            x: x0,
            y: top,
            w: x1 - x0,
            h,
            target,
        });
    }

    fn blank(&mut self, size: f32) {
        self.ensure(self.metrics.line_height(size));
        self.y += self.metrics.line_height(size) * 0.55;
        self.page_last_y[self.page] = self.y;
    }
}

/// tiny-skia 输出预乘 RGBA；DeviceRGB 没有 alpha，写入 PDF 前先合成到白底。
fn premultiplied_rgba_to_rgb_on_white(rgba: &[u8]) -> Vec<u8> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for px in rgba.chunks_exact(4) {
        let white = 255 - px[3];
        rgb.push(px[0].saturating_add(white));
        rgb.push(px[1].saturating_add(white));
        rgb.push(px[2].saturating_add(white));
    }
    rgb
}

fn flush_run(
    pages: &mut [Vec<DrawOp>],
    page: usize,
    buf: &mut String,
    style: &mut Option<Style>,
    x: &mut f32,
    m: &dyn TextMetrics,
    baseline: f32,
) {
    if buf.is_empty() {
        *style = None;
        return;
    }
    if let Some(s) = *style {
        let w = m.text_width_styled(buf, s.size, s.monospace);
        pages[page].push(DrawOp::Text(TextRun {
            x: *x,
            y: baseline,
            size: s.size,
            text: std::mem::take(buf),
            bold: s.bold,
            italic: s.italic,
            monospace: s.monospace,
            underline: s.underline,
            strike: s.strike,
            highlight: s.highlight,
            color: s.color,
        }));
        *x += w;
    }
    *style = None;
}

fn slice_text(s: &Session, start: usize, end: usize) -> String {
    s.text_slice(Range::new(start, end)).unwrap_or_default()
}

/// 按字节等长把行首引用标记 `>` 替换为空格（保留缩进/行内节点偏移）：
/// 容器内提升块（Details 头块及其子块）kind 不再是 BlockQuote，但正文仍带 `>` 前缀。
fn blank_quote_markers(text: &str) -> Cow<'_, str> {
    let mut out: Option<String> = None;
    let mut line_off = 0usize;
    for line in text.split_inclusive('\n') {
        let bytes = line.as_bytes();
        let mut j = 0usize;
        loop {
            while j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'>' {
                let buf = out.get_or_insert_with(|| text.to_string());
                buf.replace_range(line_off + j..line_off + j + 1, " ");
                j += 1;
                if j < bytes.len() && matches!(bytes[j], b' ' | b'\t') {
                    j += 1;
                }
            } else {
                break;
            }
        }
        line_off += line.len();
    }
    out.map_or(Cow::Borrowed(text), Cow::Owned)
}

/// 容器块（引用/提示/列表项）内的 `<details>` 开闭标签是结构标记，不得作为正文进 PDF。
///
/// 屏幕层把这些区间折叠消隐，但容器块不是 Details 头块，标签夹在块文本里
/// （闭标签常被行内解析退化为普通文本）。这里按字节等长替换为空格，
/// 保持块内行内节点的偏移与行结构不变。
fn blank_container_details_tags(text: &str) -> Cow<'_, str> {
    let lower = text.to_ascii_lowercase();
    let mut out: Option<String> = None;
    let mut i = 0;
    while let Some(rel) = lower[i..].find('<') {
        let s = i + rel;
        let Some(gt) = lower[s..].find('>') else {
            break;
        };
        let e = s + gt + 1;
        let tag = &lower[s..e];
        if tag.starts_with("<details") || tag.starts_with("</details") {
            let buf = out.get_or_insert_with(|| text.to_string());
            buf.replace_range(s..e, &" ".repeat(e - s));
        }
        i = e;
    }
    match out {
        Some(v) => Cow::Owned(v),
        None => Cow::Borrowed(text),
    }
}

// =============================================================================
// 入口
// =============================================================================

pub fn layout_document(
    session: &Session,
    metrics: &dyn TextMetrics,
    geom: PageGeom,
    opts: LayoutOpts,
    mut media: Option<&mut dyn MediaProvider>,
    mermaids: &std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>,
) -> DocLayout {
    let mut ctx = Ctx::new(metrics, geom, mermaids);
    ctx.footnotes = collect_footnote_numbers(session);
    ctx.new_page();

    for (id, kind, range) in session.blocks() {
        let (start, end) = (range.start, range.end);
        let container = session.block_container(id);
        ctx.blank_quote = container.quote_depth > 0
            && !matches!(
                kind,
                BlockKind::BlockQuote | BlockKind::Callout(_) | BlockKind::Admonition(_)
            );
        match kind {
            BlockKind::Paragraph => {
                // 纯 TOC 标记是编辑器视图指令（就地生成目录）；PDF/打印与 HTML
                // 一致，不排版字面 `[TOC]`（需要目录页时走 `opts.toc`）。
                if !session
                    .text_slice(range)
                    .is_some_and(|t| veil_core::is_toc_marker(&t))
                {
                    ctx.paragraph(session, id, start, end, 0.0, &mut media);
                }
            }
            BlockKind::AtxHeading(l) | BlockKind::SetextHeading(l) => ctx.heading(session, id, l),
            BlockKind::FencedCode(_) => {
                ctx.code(session, id, start, end, true);
            }
            // Mermaid：优先用缓存位图（若有 SVG 可重新高 DPI 光栅化），无数据降级为源码。
            BlockKind::Mermaid => ctx.mermaid_block(session, id, start, end),
            BlockKind::IndentedCode => ctx.code(session, id, start, end, false),
            BlockKind::Math => ctx.block_math(session, id, &mut media),
            BlockKind::Table => ctx.table(session, id, &mut media),
            BlockKind::ListItem {
                ordered,
                depth,
                task,
            } => ctx.list_item(session, id, start, end, ordered, depth, task, &mut media),
            BlockKind::BlockQuote => ctx.quote(session, id, start, end, None, &mut media),
            BlockKind::Admonition(ty) => ctx.quote(
                session,
                id,
                start,
                end,
                Some((ty.label().to_string(), ty.icon().to_string(), ty.color())),
                &mut media,
            ),
            BlockKind::Callout(c) => ctx.quote(
                session,
                id,
                start,
                end,
                Some((c.label.clone(), c.icon.clone(), c.color)),
                &mut media,
            ),
            BlockKind::ThematicBreak => ctx.rule(),
            BlockKind::LinkRefDef => {}
            // 脚注定义统一在文末按首次引用编号输出，不在此处泄漏源码标记。
            BlockKind::FootnoteDef => {}
            BlockKind::HtmlBlock => ctx.raw_text(session, start, end, 9.0),
            // Front Matter 是元数据：按产品语义隐藏，正文从元数据之后开始。
            BlockKind::FrontMatter(_) => {}
            // B3：Details 头块只含开标签行 + summary 行；PDF 恒按展开态，
            // 只画 summary 标题行，正文由后续子块各自按块型排版。
            BlockKind::Details { summary, .. } => ctx.details_summary(&summary),
        }
    }

    // 文末脚注区（编号与正文引用同源）。
    ctx.footnote_section(session);

    // 去掉末尾的空行留白（若最后一页只有极少量内容，保持原样）
    let toc_pages = if opts.toc && !ctx.heads.is_empty() {
        ctx.insert_toc()
    } else {
        0
    };

    ctx.append_footers(opts.page_numbers);

    let outline = ctx
        .heads
        .iter()
        .map(|h| OutlineItem {
            title: h.text.clone(),
            level: h.level,
            page_idx: h.page + toc_pages,
            top_y: h.top_y,
        })
        .collect();

    // 标题锚点：slug（按标题顺序去重）→（最终页, 标题顶）。登记两份键：
    // 原 slug 与归一化后 slug（作者手写 `#Heading` 也能命中）。
    let titles: Vec<&str> = ctx.heads.iter().map(|h| h.text.as_str()).collect();
    for (h, slug) in ctx
        .heads
        .iter()
        .zip(veil_core::heading_slugs(titles.into_iter()))
    {
        let at = (h.page + toc_pages, h.top_y);
        ctx.anchors
            .entry(veil_core::heading_slug(&slug))
            .or_insert(at);
        ctx.anchors.entry(slug).or_insert(at);
    }
    // 解析文档内锚点：命中则改为 Internal；未命中的锚点丢弃（不输出可执行动作）。
    let margin_x = ctx.geom.margin_x;
    for l in &mut ctx.links {
        let key = match &l.target {
            LinkTarget::Anchor(k) => k.clone(),
            _ => continue,
        };
        let at = ctx
            .anchors
            .get(&key)
            .copied()
            .or_else(|| ctx.anchors.get(&veil_core::heading_slug(&key)).copied());
        if let Some((page, y)) = at {
            l.target = LinkTarget::Internal {
                page,
                x: margin_x,
                y,
            };
        }
    }
    ctx.links
        .retain(|l| !matches!(l.target, LinkTarget::Anchor(_)));

    DocLayout {
        pages: ctx.pages,
        images: ctx.images,
        outline,
        links: ctx.links,
    }
}

#[cfg(test)]
mod tests;
