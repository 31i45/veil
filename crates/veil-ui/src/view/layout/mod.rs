//! cosmic-text 排版引擎：块级布局、命中检测、光标坐标、光栅化。
//! 布局单位即物理像素——缩放因子由 shell 在 width/metrics 上乘入，本层无 DPI 概念。
//!
//! 消隐机制（统一）：行尾 `\r` 与非激活 inline 节点的标记段都不参与排版（`\r` 交给
//! cosmic 会渲染成缺字形框；标记消隐即 Reveal）。两类区间统一进消隐集合，由
//! `OffsetMap` 负责 doc↔layout 坐标换算——对外偏移一律为文档坐标。
//! 激活规则 v0：`range.start <= caret <= range.end` 闭区间，逐节点独立、嵌套各自生效。

use std::collections::{HashMap, HashSet};

use cosmic_text::{
    fontdb, Attrs, Buffer, Color, Cursor, Family, FontSystem, Metrics, Shaping, Style as FontStyle,
    SwashCache, Weight, Wrap,
};
use veil_core::{task_span, BlockId, BlockKind, HtmlTag, InlineKind, InlineNode, Range};

use super::highlight::{to_styles, Highlighter};
use super::style::{style_spans, Style};
use crate::geometry::{BASE_FONT_SIZE, BASE_LINE_HEIGHT};
use crate::i18n::{t, tf, Key};
use crate::theme::{DocFontFamily, DocMargin, SyntaxColors, Theme};
use crate::tokens::typography;
use crate::type_scale;

/// 行内资源键：占位图与位图缓存之间的寻址键（切片 8/13 共用占位机制）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum InlineAsset {
    /// 行内公式：键 = TeX 源码（内容寻址缓存）。
    Math(String),
    /// 文档内图片：键 = 按文档目录解析后的绝对路径（自然尺寸缓存）。
    Image(String),
    /// Mermaid 块位图：键 = block_id.to_string()（通过 BlockId → MermaidImage 寻址）。
    Mermaid(String),
}

/// 行内资源图（输入）：非激活 Math/Image 节点的渲染结果，供占位排版。
pub struct InlineImg {
    /// 节点区间（doc 绝对坐标，含 `$` / `![` 标记）。
    pub range: Range,
    /// 位图缓存键（绘制时据此取图）。
    pub key: InlineAsset,
    /// 占位宽度（= 显示宽度；图片已按版心宽等比缩放时小于自然宽）。
    pub width: u32,
    pub height: u32,
    /// 图顶到基线的像素（与文本行基线对齐）。图片取 height（底边贴基线）。
    pub baseline: u32,
    /// 独占视觉行时的水平对齐（`<img align>`）；行内图片为 None（不打断行内流）。
    pub align: Option<veil_core::ImageAlign>,
}

/// 行内资源图（输出）：排版后的块内物理像素位置。
/// `x` 左缘、`y` 图顶（= 行基线 - baseline，可为负，frame.blit 裁剪）。
pub struct PlacedImg {
    pub key: InlineAsset,
    pub x: f32,
    pub y: f32,
    pub width: u32,
    pub height: u32,
}

/// 任务列表自绘方框（块内物理像素）：`(x, y)` 为方框左上角，`side` 为边长（正方形）。
/// 几何只由行高推导（`side` = 0.9 × 行高），不取字形宽度、不随正文字族变化；
/// 勾选态只影响绘制内容（填充/对勾），不改变外接矩形。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskBox {
    pub x: f32,
    pub y: f32,
    pub side: f32,
    pub done: bool,
}

/// 任务列表标记（块相对 doc 区间 + 勾选态）：排版期用于生成固定宽度占位，
/// 并在成形后换算成 [`TaskBox`] 供绘制层自绘。
#[derive(Clone, Copy, Debug)]
struct TaskMark {
    start: usize,
    end: usize,
    done: bool,
}

/// 任务框侧边（物理像素）：0.9 × 行高，最少 3px。行高来自排版度量（与字族无关），
/// 勾选态不参与计算，保证勾选前后几何完全一致。
pub(crate) fn task_box_side(line_height: f32) -> f32 {
    (line_height * 0.9).round().max(3.0)
}

/// 任务框占位槽宽（物理像素）= 方框侧边 + 间距（0.35 × 行高）。
/// 排版期换算成等宽 NBSP 个数预留横向空间；占位宽度与勾选态无关。
pub(crate) fn task_box_slot(line_height: f32) -> f32 {
    task_box_side(line_height) + (line_height * 0.35).round().max(1.0)
}

/// 图片题注输入：仅**独立成行**的图片、且 alt 非空。
/// `text` 只用于视图显示（位于图片下方、占用独立一行），不参与文档字节与编辑映射。
pub struct ImageCaption {
    /// 图片节点区间（doc 绝对坐标），用于激活判定与「是否已出图」比对。
    pub range: Range,
    /// alt 原文（已把内部换行折成空格；其余字符不改写）。
    pub text: String,
}

/// 块级字号倍率（标题）。样式语义见 style.rs 头注。
/// 标题比值统一由 `type_scale::screen_heading_scale` 派生（纸面基准表 + 屏幕夹取）。
fn block_scale(kind: BlockKind) -> f32 {
    match kind {
        BlockKind::AtxHeading(level) | BlockKind::SetextHeading(level) => {
            type_scale::screen_heading_scale(level)
        }
        _ => 1.0,
    }
}

/// 标题级别（H1–H6）；非标题返回 None。
fn heading_level(kind: &BlockKind) -> Option<u8> {
    match kind {
        BlockKind::AtxHeading(level) | BlockKind::SetextHeading(level) => Some(*level),
        _ => None,
    }
}

/// 单块排版上限（v0 保护）：超过只排前缀并显式降级，不再为整块成形。
/// 根因：`shape_until_scroll` 会为块内全部字符生成字形，光栅又按「宽 × 块高 × 4B」
/// 分配，1MB 文本即可放大到约 1.9GB。64 KiB / 512 硬行把最坏情况限制在几十 MB，
/// 且正常段落与常规代码块远低于该值，不受影响。
pub(crate) const MAX_BLOCK_BYTES: usize = 64 * 1024;
pub(crate) const MAX_BLOCK_LINES: usize = 512;
/// 光栅面积上限（像素）：极端版心/字体度量下的安全网。
pub(crate) const MAX_RASTER_PX: usize = 24_000_000;

/// 超限提示文案：由绘制层画在内容之后，明确告知「未渲染」而非静默截断。
pub(crate) fn oversize_notice(full_len: usize) -> String {
    tf(
        Key::BlockOversizeNotice,
        &[&format!("{:.1}", full_len as f64 / (1024.0 * 1024.0))],
    )
}

/// 取可排版前缀：先按字节上限截到字符边界，再按硬行上限回退到行首。
/// 返回 (前缀, 是否截断)。优先整行截断，避免把一行切成半个字形。
fn cap_body(body: &str) -> (&str, bool) {
    let mut end = body.len().min(MAX_BLOCK_BYTES);
    while end > 0 && !body.is_char_boundary(end) {
        end -= 1;
    }
    let mut lines = 0usize;
    let mut cut = end;
    for (i, b) in body.as_bytes().iter().enumerate().take(end) {
        if *b == b'\n' {
            lines += 1;
            if lines >= MAX_BLOCK_LINES {
                cut = i; // 不含该换行：硬行数不超过上限
                break;
            }
        }
    }
    end = end.min(cut);
    if end >= body.len() {
        return (body, false);
    }
    // 回退到最近的换行（最多 4 KiB，避免极长行丢掉过多内容）
    if let Some(p) = body[..end].rfind('\n') {
        if end - p <= 4096 {
            end = p;
        }
    }
    (&body[..end], true)
}

/// 图片显示尺寸（B4）：宽 ≤ `max_w`、高 ≤ `max_h`，等比缩放且绝不放大。
/// 至少 1px；两轴独立取整会有 ≤1px 的比例误差（与既有 `fit_size` 同口径）。
pub(crate) fn fit_size_box(w: u32, h: u32, max_w: f32, max_h: f32) -> (u32, u32) {
    let w = w.max(1) as f32;
    let h = h.max(1) as f32;
    let s = (max_w / w).min(max_h.max(1.0) / h).min(1.0);
    (
        (w * s).round().max(1.0) as u32,
        (h * s).round().max(1.0) as u32,
    )
}

/// 显式尺寸（HTML `<img width height>`）：给定轴直接用给定值，缺失轴按原图比例推算；
/// 与 `fit_size_box` 不同，这里允许放大（作者显式指定即应生效），只把两轴等比夹到
/// `max_w`/`max_h`（调用方传「版心宽 × 4」）——防止离谱属性值把版面撑到不可用。
pub(crate) fn explicit_size(
    w: u32,
    h: u32,
    want_w: Option<u32>,
    want_h: Option<u32>,
    max_w: f32,
    max_h: f32,
) -> (u32, u32) {
    let w = w.max(1) as f32;
    let h = h.max(1) as f32;
    let (dw, dh) = match (want_w, want_h) {
        (Some(ew), Some(eh)) => (ew.max(1) as f32, eh.max(1) as f32),
        (Some(ew), None) => {
            let ew = ew.max(1) as f32;
            (ew, (h * ew / w).round().max(1.0))
        }
        (None, Some(eh)) => {
            let eh = eh.max(1) as f32;
            ((w * eh / h).round().max(1.0), eh)
        }
        (None, None) => (w, h),
    };
    // 只缩到上限，不再往下缩：显式小图应保持显式尺寸。
    let s = (max_w.max(1.0) / dw).min(max_h.max(1.0) / dh).min(1.0);
    (
        (dw * s).round().max(1.0) as u32,
        (dh * s).round().max(1.0) as u32,
    )
}

/// 行内图片的最终显示尺寸：有显式宽/高时走 `explicit_size`（上限 = 版心宽 ×4）；
/// 否则按默认限宽限高（`fit_size_box`，仅缩小不放大）。
pub(crate) fn image_display_size(
    nat_w: u32,
    nat_h: u32,
    explicit: (Option<u32>, Option<u32>),
    max_w: f32,
    max_h: f32,
) -> (u32, u32) {
    match explicit {
        (None, None) => fit_size_box(nat_w, nat_h, max_w, max_h),
        _ => explicit_size(
            nat_w,
            nat_h,
            explicit.0,
            explicit.1,
            max_w * crate::tokens::doc::IMG_EXPLICIT_MAX_RATIO,
            max_w * crate::tokens::doc::IMG_EXPLICIT_MAX_RATIO,
        ),
    }
}

// 独占一行的图片判定与独立图片题注均由内核提供单一真值
// （`veil_core::{image_standalone, standalone_image_caption}`），
// 视图、HTML 导出与 PDF 导出共用同一语义，不再各自实现。

/// 替换段：块相对 doc 区间 `[doc_start, doc_end)` → `fill` 文本。
/// `fill` 为空即消隐；非空时整段替换（长度可同可异）。fill 可含换行（`<br>`、题注），
/// 行基对替换段同样扫描。行内公式占位（NBSP）与块级替换（列表/引用/分隔线）共用此结构。
#[derive(Clone, Debug)]
struct Sub {
    doc_start: usize,
    doc_end: usize,
    fill: String,
    /// 图片题注段：视图派生文本，构建排版文本时回报其 layout 区间用于上色。
    caption: bool,
}

impl Sub {
    fn elide(doc_start: usize, doc_end: usize) -> Self {
        Sub {
            doc_start,
            doc_end,
            fill: String::new(),
            caption: false,
        }
    }

    fn fill(doc_start: usize, doc_end: usize, text: impl Into<String>) -> Self {
        Sub {
            doc_start,
            doc_end,
            fill: text.into(),
            caption: false,
        }
    }

    /// 纯插入：零宽源码区间 → 有宽展示文本（脚注定义的编号前缀 / 块末 `↩`）。
    /// 插入段不消费源码字符，doc 坐标只作锚点。
    fn insert(doc: usize, text: impl Into<String>) -> Self {
        Sub {
            doc_start: doc,
            doc_end: doc,
            fill: text.into(),
            caption: false,
        }
    }

    /// 题注插入：零宽锚点 → 独立一行题注（fill 自带前后换行）。
    fn caption(doc: usize, text: impl Into<String>) -> Self {
        Sub {
            doc_start: doc,
            doc_end: doc,
            fill: text.into(),
            caption: true,
        }
    }
}

/// 坐标映射段。`sub` 为替换段在已接受替换表中的下标；`None` 为保留源文本段。
#[derive(Clone, Copy)]
struct Seg {
    layout_start: usize,
    doc_start: usize,
    layout_len: usize,
    doc_len: usize,
    sub: Option<usize>,
}

/// doc↔layout 坐标换算段表：doc 升序、互不重叠，layout 侧致密覆盖 `[0, layout_len)`。
/// 普通保留段 ll==dl；替换段（行内公式占位、列表符号、引用标记空格）layout 长度 = fill 长度；
/// 消隐段（fill 为空）不发 seg，仅推进 doc 游标。
struct OffsetMap {
    segs: Vec<Seg>,
    layout_len: usize,
    doc_len: usize,
}

impl OffsetMap {
    /// 由替换段构造，返回 (映射, 已接受替换表)。不变量：替换段两两仅允许包含关系
    /// （占位段覆盖其内消隐段，如多行公式内的 \r）。包含于前段的后来者丢弃；
    /// 其余重叠属调用方违约，防御性跳过不崩。
    fn from_spans(doc_len: usize, spans: &[Sub]) -> (Self, Vec<Sub>) {
        let mut sorted: Vec<Sub> = spans.to_vec();
        // 同起点：零宽插入最先（否则会被同起点的替换段包含判定吃掉），
        // 其次长者在前（占位段先于其内消隐段入表，保证包含判定命中）。
        sorted.sort_unstable_by(|a, b| {
            a.doc_start.cmp(&b.doc_start).then_with(|| {
                match (a.doc_end == a.doc_start, b.doc_end == b.doc_start) {
                    (true, false) => std::cmp::Ordering::Less,
                    (false, true) => std::cmp::Ordering::Greater,
                    _ => b
                        .doc_end
                        .cmp(&a.doc_end)
                        .then_with(|| b.fill.len().cmp(&a.fill.len())),
                }
            })
        });
        let mut accepted: Vec<Sub> = Vec::new();
        for sub in sorted {
            let (s, e) = (sub.doc_start.min(doc_len), sub.doc_end.min(doc_len));
            if s > e || (s == e && sub.fill.is_empty()) {
                continue;
            }
            if s == e {
                // 纯插入：不占源码字符，只要求不落在已接受替换段内部（会把替换段劈开）。
                if accepted.last().is_some_and(|last| s < last.doc_end) {
                    continue;
                }
                accepted.push(Sub {
                    doc_start: s,
                    doc_end: s,
                    fill: sub.fill,
                    caption: sub.caption,
                });
                continue;
            }
            match accepted.last() {
                Some(last) if s >= last.doc_start && e <= last.doc_end => continue, // 包含于前段：丢弃
                Some(last) if s < last.doc_end => continue, // 违约重叠：防御跳过
                _ => accepted.push(Sub {
                    doc_start: s,
                    doc_end: e,
                    fill: sub.fill,
                    caption: sub.caption,
                }),
            }
        }
        let mut segs = Vec::new();
        let (mut d, mut l) = (0, 0);
        for (i, sub) in accepted.iter().enumerate() {
            let (s, e) = (sub.doc_start, sub.doc_end);
            if d < s {
                segs.push(Seg {
                    layout_start: l,
                    doc_start: d,
                    layout_len: s - d,
                    doc_len: s - d,
                    sub: None,
                });
                l += s - d;
            }
            let ll = sub.fill.len();
            if ll > 0 {
                segs.push(Seg {
                    layout_start: l,
                    doc_start: s,
                    layout_len: ll,
                    doc_len: e - s,
                    sub: Some(i),
                });
                l += ll;
            }
            d = e;
        }
        if d < doc_len {
            segs.push(Seg {
                layout_start: l,
                doc_start: d,
                layout_len: doc_len - d,
                doc_len: doc_len - d,
                sub: None,
            });
            l += doc_len - d;
        }
        (
            OffsetMap {
                segs,
                layout_len: l,
                doc_len,
            },
            accepted,
        )
    }

    /// doc 偏移 → layout 偏移。落在消隐区间或替换段内时钳到其布局起点（= 图左缘/替换文本左缘）。
    fn doc_to_layout(&self, p: usize) -> usize {
        let i = self.segs.partition_point(|s| s.doc_start <= p);
        match i.checked_sub(1).map(|j| self.segs[j]) {
            // 零宽插入段：doc 锚点落在装饰之前（块末光标停在 `↩` 前，而不是跳到最后）。
            Some(seg) if seg.doc_len == 0 => seg.layout_start,
            Some(seg) if p < seg.doc_start + seg.doc_len => {
                if seg.sub.is_some() {
                    seg.layout_start
                } else {
                    seg.layout_start + (p - seg.doc_start)
                }
            }
            _ => self
                .segs
                .get(i)
                .map(|s| s.layout_start)
                .unwrap_or(self.layout_len),
        }
    }

    /// layout 偏移 → doc 偏移（hit 逆映射）。布局坐标致密，必落在某段内。
    /// 替换段内按中点规则落段首/尾（点击公式图或列表符号左右半 → 光标落符号边界）。
    fn layout_to_doc(&self, l: usize) -> usize {
        if l >= self.layout_len {
            return self.doc_len;
        }
        let i = self.segs.partition_point(|s| s.layout_start <= l);
        match i.checked_sub(1).map(|j| self.segs[j]) {
            Some(seg) if l < seg.layout_start + seg.layout_len => {
                if seg.sub.is_some() {
                    if (l - seg.layout_start) * 2 < seg.layout_len {
                        seg.doc_start
                    } else {
                        seg.doc_start + seg.doc_len
                    }
                } else {
                    seg.doc_start + (l - seg.layout_start)
                }
            }
            _ => self.doc_len, // 致密覆盖下不可达，防御
        }
    }
}

/// 脚注渲染上下文：全文编号表（id → 序号）+ 前缀装饰色。
/// 为什么独立成表：编号是全文派生量（按首次引用顺序），若每个块回查会话就是
/// O(块数 × 全文)；这里每轮排版构建一次，块内查询为 HashMap O(1)。
pub(crate) struct FootnoteCtx {
    numbers: HashMap<String, usize>,
    muted: [u8; 3],
}

impl FootnoteCtx {
    pub(crate) fn new(ids: &[String], muted: [u8; 3]) -> Self {
        let numbers = ids
            .iter()
            .enumerate()
            .map(|(i, id)| (id.clone(), i + 1))
            .collect();
        Self { numbers, muted }
    }

    /// 未引用/未定义 → None（调用方保留源码原文，不伪造编号）。
    fn number(&self, id: &str) -> Option<usize> {
        self.numbers.get(id).copied()
    }

    fn muted(&self) -> [u8; 3] {
        self.muted
    }
}

/// 块级装饰段：`subs` 之外还记录装饰在 layout 中的宽度，
/// 供 `layout_block` 为「不来自源码」的前缀/后缀补齐样式 span。
#[derive(Default)]
struct BlockDecor {
    subs: Vec<Sub>,
    prefix_len: usize,
    suffix_len: usize,
}

/// 前置装饰（文本之下绘制）类别：mark 底色 / kbd 圆角边框 / 行内代码底色。
/// 装饰区间为块相对 doc 坐标（与 strikes 同源），paint 层经 selection_rects 取物理矩形。
/// 颜色在 paint 层按主题取（mark 浅黄、kbd 灰描边、code 主题 code_bg）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UnderKind {
    /// mark 底色（浅黄柔和色，按主题微调明度）。
    MarkBg,
    /// kbd 圆角边框（按键样式，1px 灰描边 + 浅灰底）。
    KbdFrame,
    /// 缺失/远程 `<img>` 的占位框（浅灰底 + 灰描边）。
    ImagePlaceholder,
    /// 行内代码底色（`` `x` `` / `<code>` / 行内 `<pre>`）：主题 code_bg + 轻微圆角。
    InlineCodeBg,
    /// `style="background-color:..."` 的自定义底色（取值由解析层校验）。
    StyleBg([u8; 3]),
}

/// 前置装饰的唯一叠加顺序（back → front），与视觉契约 §6.2 逐条对应：
/// `code_bg`(2) → `mark_bg`(3) → `kbd_frame`(4) → `bg`(5)；几何解析不产生绘制。
/// `ImagePlaceholder` 是图片占位几何，永远在最底层（契约未单列，按“几何最底”处置）。
///
/// 绘制层必须按 `rank()` 稳定排序后再画，不得依赖 `decorations_under` 的构造顺序。
#[allow(dead_code)] // 顺序契约的显式声明：绘制层按 rank 排序，本表供测试逐条锁定
pub const STACK_ORDER: &[UnderKind] = &[
    UnderKind::ImagePlaceholder,
    UnderKind::InlineCodeBg,
    UnderKind::MarkBg,
    UnderKind::KbdFrame,
    UnderKind::StyleBg([0, 0, 0]),
];

impl UnderKind {
    /// 叠放层级（越大越靠前）。数值即契约 §6.2 的步骤号；同一 rank 内保持构造顺序。
    pub fn rank(&self) -> u8 {
        match self {
            UnderKind::ImagePlaceholder => 1,
            UnderKind::InlineCodeBg => 2,
            UnderKind::MarkBg => 3,
            UnderKind::KbdFrame => 4,
            UnderKind::StyleBg(_) => 5,
        }
    }
}

/// Sub/Sup 基线偏移物理像素：±4 逻辑像素按 DPI 缩放（正数下移 = sub，负数上移 = sup）。
pub(crate) fn script_shift_px(shift: f32, scale: f32) -> f32 {
    shift * 4.0 * scale
}

/// 后置装饰（文本之上绘制）类别：abbr 虚线下划线。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum OverKind {
    /// abbr 虚线下划线（提示可展开缩写）。
    DottedUnderline,
    /// `<u>` / `<ins>` / `text-decoration:underline` 的实线下划线。
    Underline,
    /// `text-decoration:overline` 的上划线。
    Overline,
}

/// 目录展示文本：用 core 的 [`veil_core::generate_toc`] 派生层级/锚点，再转成
/// 视图可见的列表行（`• 标题`，每级 3 空格缩进）。不参与文档字节与编辑映射。
pub(crate) fn toc_display_text(entries: &[(u8, String)]) -> String {
    let raw = veil_core::generate_toc(entries.iter().map(|(l, t)| (*l, t.as_str())));
    let mut out = String::new();
    for line in raw.lines() {
        let indent = line.len() - line.trim_start_matches(' ').len();
        let item = line.trim_start();
        let label = item
            .strip_prefix("- [")
            .and_then(|rest| rest.rsplit_once("](#"))
            .map(|(label, _)| label)
            .unwrap_or(item)
            .replace("\\[", "[")
            .replace("\\]", "]");
        out.push_str(&" ".repeat(indent));
        out.push_str("• ");
        out.push_str(&label);
        out.push('\n');
    }
    while out.ends_with('\n') {
        out.pop();
    }
    out
}

/// 单块排版结果。`line_bases[i]` = 第 i 个逻辑行在排版文本（layout 坐标）中的起始字节偏移。
pub struct BlockLayout {
    pub(crate) buffer: Buffer,
    map: OffsetMap,
    line_bases: Vec<usize>,
    /// 排版文本（`\r` 与隐藏标记已剥除）：Reveal 行为的直接观测量。
    layout_text: String,
    pub height: f32,
    /// 行内公式图的块内位置（切片 8）；shell 按 tex 取位图 blit。
    pub imgs: Vec<PlacedImg>,
    /// 删除线区间（块相对 doc 坐标，含标记；paint 层经 selection_rects 取可视矩形）。
    pub strikes: Vec<(usize, usize)>,
    /// 前置装饰（文本光栅之下绘制）：块相对 doc 坐标 + 装饰类别。
    /// 含 mark 底色、kbd 圆角边框；用 selection_rects 取物理矩形。
    pub decorations_under: Vec<(usize, usize, UnderKind)>,
    /// 后置装饰（文本光栅之上绘制）：块相对 doc 坐标 + 装饰类别。
    /// 含 abbr 虚线下划线；strikethrough 沿用 strikes 字段。
    pub decorations_over: Vec<(usize, usize, OverKind)>,
    /// 任务列表自绘方框（块内物理像素）：几何由行高推导，勾选前后完全一致。
    pub task_boxes: Vec<TaskBox>,
    /// Sub/Sup 基线偏移区间（**layout 坐标**，(start, end, 物理像素 dy)）：
    /// 光栅化时按字形起点命中，正数下移（sub）、负数上移（sup）。
    pub script_ranges: Vec<(usize, usize, f32)>,
    /// 全部行内节点区间（**块相对坐标**，先序遍历）：Reveal 激活指纹的输入。
    /// 用相对坐标而非文档绝对坐标，保证块整体平移（增量重解析保留 id）后指纹仍平移不变。
    node_ranges: Vec<Range>,
    /// 行内图片区间（**块相对坐标**，按起点排序）：激活位决定占位/显源码，同属排版输入。
    img_ranges: Vec<Range>,
    /// 源文本换行符的块相对偏移（不含尾 `\n`）：引用块按行激活判定的输入。
    source_newlines: Vec<usize>,
    /// 原块正文字节数（不含尾换行）；大于排版覆盖范围时说明只排了前缀。
    pub full_len: usize,
    /// 是否因超单块上限而只排前缀（绘制层据此画降级提示）。
    pub truncated: bool,
    /// 本块源码是否为 `[TOC]` 标记（视图层目录替换的适用对象）。
    pub(crate) toc_source: bool,
    /// 当前布局是否为生成的目录（false 时显示源码标记）。
    pub(crate) toc_rendered: bool,
}

impl BlockLayout {
    pub fn layout_text(&self) -> &str {
        &self.layout_text
    }

    /// 布局文本偏移 → 逻辑行下标（越界夹到末行）。生成目录的行与条目一一对应，
    /// 点击行据此定位要跳转的标题。
    pub(crate) fn line_at_layout(&self, off: usize) -> usize {
        let off = off.min(self.layout_text.len());
        self.line_bases
            .partition_point(|&b| b <= off)
            .saturating_sub(1)
    }

    /// Reveal 激活指纹：块级激活（引用按行、列表/分隔线按块）与全部行内节点的激活位。
    /// 仅依赖 caret 与块结构（结构随 BlockId 固化），供派生缓存按因果键判定是否重排。
    /// 指纹相等 ⇔ 排版依赖的激活状态相同（64 位 FNV 折叠；碰撞概率忽略不计）。
    pub(crate) fn reveal_state(&self, kind: &BlockKind, block: Range, caret: usize) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        // caret 在块外 → 任何节点都不可能激活。必须显式守卫：块未参与重解析（id 保留）
        // 但整体平移后，旧布局的指纹输入仍会与块内 caret 误配。
        let inside = block.start <= caret && caret <= block.end;
        let rel = if inside { caret - block.start } else { 0 };
        // TOC 标记块：视图态渲染目录、编辑态显 `[TOC]` 源码。目录布局没有行内节点，
        // 必须显式把 caret 是否在块内折进指纹，否则缓存命中路径不会随光标进出失效。
        if self.toc_source {
            fnv(&mut h, inside as u64);
        }
        match kind {
            BlockKind::BlockQuote | BlockKind::Admonition(_) | BlockKind::Callout(_) => {
                // 引用/提示块按行：line=0 即块外，天然区分「块外」与「块内任意行」。
                let line = if inside {
                    self.source_newlines.partition_point(|&o| o < rel) as u64 + 1
                } else {
                    0
                };
                fnv(&mut h, line);
            }
            // 块级标记显隐按整块 caret 判定（`block_subs`/`hard_break_subs`）：普通段落
            // 反斜杠硬换行、标题 `#`/Setext 下划线/围栏/列表符号/分隔线/脚注定义前缀。
            // 漏折任一种 → caret 进出块时缓存不变，残留旧态。
            BlockKind::Paragraph
            | BlockKind::ListItem { .. }
            | BlockKind::ThematicBreak
            | BlockKind::AtxHeading(_)
            | BlockKind::SetextHeading(_)
            | BlockKind::FencedCode(_)
            | BlockKind::FootnoteDef => {
                fnv(&mut h, inside as u64);
            }
            _ => {}
        }
        for i in 0..self.node_ranges.len() {
            // 与 collect_elide 同源：深层节点优先（caret 落在后代内则祖先不显示标记）。
            let active = inside && deep_active_flat(&self.node_ranges, i, rel);
            fnv(&mut h, (i as u64) << 1 | active as u64);
        }
        // 图片激活位：与节点分域折叠（前置 u64::MAX 作域分隔），避免与节点索引位混淆。
        if !self.img_ranges.is_empty() {
            fnv(&mut h, u64::MAX);
            for (i, r) in self.img_ranges.iter().enumerate() {
                let active = inside && node_active(*r, rel);
                fnv(&mut h, (i as u64) << 1 | active as u64);
            }
        }
        h
    }
}

/// FNV-1a 折叠：缓存键只需稳定与分散，不需要密码学强度。
fn fnv(h: &mut u64, v: u64) {
    *h = (*h ^ v).wrapping_mul(0x0100_0000_01b3);
}

/// 块级字号相对正文的额外倍率：代码块 14/16，其余 1.0。
fn kind_scale(kind: &BlockKind) -> f32 {
    match kind {
        BlockKind::FencedCode(_)
        | BlockKind::IndentedCode
        | BlockKind::HtmlBlock
        | BlockKind::FrontMatter(_)
        | BlockKind::Mermaid => typography::CODE_SCALE,
        _ => 1.0,
    }
}

/// 块级行高相对正文行高的额外倍率：代码块 21/26（契约 §3.1 的 14/21），其余 1.0。
/// 与 [`kind_scale`] 分开：字号用 14/16，行高用 21/26，两者比例不同。
fn kind_line_scale(kind: &BlockKind) -> f32 {
    match kind {
        BlockKind::FencedCode(_)
        | BlockKind::IndentedCode
        | BlockKind::HtmlBlock
        | BlockKind::FrontMatter(_)
        | BlockKind::Mermaid => typography::CODE_LINE_SCALE,
        _ => 1.0,
    }
}

/// 按序返回第一个可用族：探测函数由调用方注入，便于无系统字体依赖地测试。
fn pick_family<'a>(candidates: &'a [&'a str], available: impl Fn(&str) -> bool) -> Option<&'a str> {
    candidates.iter().copied().find(|name| available(name))
}

/// 正文字体族 → cosmic family：
/// `doc_face` 有值时优先使用该已安装字族；否则 `system` 不设 family（沿用既有回退链）、
/// `sans`/`serif` 显式指定中文字族、`mono` 用通用等宽族。
/// 仅正文/表格文本走这里，UI chrome 不受影响。
pub(super) fn doc_family(
    font: DocFontFamily,
    doc_face: Option<&'static str>,
) -> Option<Family<'static>> {
    if let Some(face) = doc_face {
        return Some(Family::Name(face));
    }
    match font {
        DocFontFamily::System => None,
        DocFontFamily::Sans => Some(Family::Name(DOC_SANS_FAMILY)),
        DocFontFamily::Serif => Some(Family::Name(DOC_SERIF_FAMILY)),
        DocFontFamily::Mono => Some(Family::Monospace),
    }
}

/// 正文「无衬线」显式族名：Windows 沿用视觉契约里的微软雅黑，Linux 用发行版
/// 实际安装的 CJK 族（雅黑/宋体在 Linux 不存在，硬编码会让正文整体走回退链）。
#[cfg(windows)]
const DOC_SANS_FAMILY: &str = "Microsoft YaHei";
#[cfg(not(windows))]
const DOC_SANS_FAMILY: &str = "Noto Sans CJK SC";

/// 正文「衬线」显式族名（同上口径）。
#[cfg(windows)]
const DOC_SERIF_FAMILY: &str = "SimSun";
#[cfg(not(windows))]
const DOC_SERIF_FAMILY: &str = "Noto Serif CJK SC";

/// 必需字面组（Windows 系统字体目录内的文件名）：组内按顺序取第一个可加载的。
/// 任一组缺失或解析失败（非 Windows、精简系统、字体被裁掉）即判定最小闭集不可用，
/// 回退 [`FontSystem::new()`] 的全量系统字体扫描，保证不缺字。
#[cfg(windows)]
const ESSENTIAL_FONT_GROUPS: &[&[&str]] = &[
    // 拉丁 UI / 正文常规
    &["segoeui.ttf"],
    // 正文 CJK（微软雅黑；msyh.ttc 内含 YaHei / YaHei UI 两族）
    &["msyh.ttc", "msyhbd.ttc"],
    // 等宽（代码块 / 行内代码）
    &["consola.ttf", "cascadiamono.ttf"],
];

/// 最小闭集候选文件名（`%SystemRoot%\Fonts` 下）：存在即加载，缺失只影响对应样式。
///
/// 粗体/斜体必须显式列出：缺面时 cosmic-text 会取最近的常规面，强调文本静默退回直立，
/// 视觉上等同字体回退——不能为了启动耗时省掉。
#[cfg(windows)]
const MINIMAL_FONT_FILES: &[&str] = &[
    "segoeui.ttf",      // 拉丁常规
    "segoeuib.ttf",     // 拉丁粗体
    "segoeuii.ttf",     // 拉丁斜体
    "segoeuiz.ttf",     // 拉丁粗斜体
    "msyh.ttc",         // CJK 正文
    "msyhbd.ttc",       // CJK 粗体
    "consola.ttf",      // 等宽常规
    "consolab.ttf",     // 等宽粗体
    "consolai.ttf",     // 等宽斜体
    "consolaz.ttf",     // 等宽粗斜体
    "cascadiamono.ttf", // 等宽后备（Consolas 缺失时）
    "seguiemj.ttf",     // emoji 回退（彩色）
    "simsun.ttc",       // 衬线正文（DocFontFamily::Serif 的显式族名 "SimSun"）
    "simsunb.ttf",      // 生僻汉字兜底（CJK 扩展 B 区，雅黑不覆盖）
];

/// 系统字体目录：`%SystemRoot%\Fonts`（`windir` 兜底，兼容装在非 C 盘的系统）；
/// 两个变量都没有（非 Windows）时返回 `None`。
#[cfg(windows)]
fn system_font_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("SystemRoot")
        .or_else(|| std::env::var_os("windir"))
        .map(|root| std::path::PathBuf::from(root).join("Fonts"))
}

/// 排版 locale：优先 `LC_ALL`/`LC_CTYPE`/`LANG`，取不到时用 `zh-CN`。
///
/// cosmic-text 只用它决定 Han 统一回退族；`zh-CN` 对应微软雅黑，正是最小闭集里
/// 实际加载的 CJK 族，其他语言只会落到同一默认分支。
fn font_locale() -> String {
    for key in ["LC_ALL", "LC_CTYPE", "LANG"] {
        if let Ok(raw) = std::env::var(key) {
            let tag = raw
                .split(['.', '@'])
                .next()
                .unwrap_or_default()
                .replace('_', "-");
            if !tag.is_empty() && tag != "C" && tag != "POSIX" {
                return tag;
            }
        }
    }
    "zh-CN".to_string()
}

/// 只用最小字体闭集构造 `FontSystem`：不枚举系统字体目录，只 `load_font_file` 上面
/// 列出的几个字面。必需组缺失时返回 `None`，由调用方回退全量扫描。
#[cfg(windows)]
fn minimal_font_system() -> Option<FontSystem> {
    let dir = system_font_dir()?;
    let mut db = fontdb::Database::new();
    let mut loaded: Vec<&str> = Vec::new();
    for name in MINIMAL_FONT_FILES {
        let path = dir.join(name);
        if path.is_file() && db.load_font_file(&path).is_ok() {
            loaded.push(name);
        }
    }
    let complete = ESSENTIAL_FONT_GROUPS
        .iter()
        .all(|group| group.iter().any(|name| loaded.contains(name)));
    if !complete {
        return None;
    }
    Some(FontSystem::new_with_locale_and_db(font_locale(), db))
}

/// Linux 最小字体闭集组（绝对路径）：拉丁正文 / CJK 正文 / 等宽，各取组内第一个可用者。
/// 任一必需组缺失即返回 `None`，由调用方回退 `FontSystem::new()` 的全量枚举（慢但不缺字）。
#[cfg(not(windows))]
const LINUX_ESSENTIAL_GROUPS: &[&[&str]] = &[
    &["/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"],
    &[
        "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
        "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
        "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    ],
    &[
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    ],
];

/// Linux 最小闭集候选字面：存在即加载（含粗/斜体与 emoji），缺失只影响对应样式。
#[cfg(not(windows))]
const LINUX_MINIMAL_FONT_FILES: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Oblique.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-BoldOblique.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Bold.ttf",
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono-Oblique.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
];

/// Linux 族回退链：cosmic-text 的 generic family 只能设一个，按序取第一个真实存在的族。
#[cfg(not(windows))]
const LINUX_SANS_FAMILIES: &[&str] = &[
    "Noto Sans CJK SC",
    "Noto Sans",
    "DejaVu Sans",
    "Liberation Sans",
];
#[cfg(not(windows))]
const LINUX_MONO_FAMILIES: &[&str] = &["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono"];

/// 平台族候选：Windows 沿用视觉契约族表，Linux 用发行版实际安装的族。
fn platform_family_candidates() -> (&'static [&'static str], &'static [&'static str]) {
    #[cfg(windows)]
    {
        (typography::SANS_FAMILIES, typography::MONO_FAMILIES)
    }
    #[cfg(not(windows))]
    {
        (LINUX_SANS_FAMILIES, LINUX_MONO_FAMILIES)
    }
}

/// Linux 版最小闭集构造：直接按绝对路径加载，不做目录枚举（首帧 `app-fonts` 预算）。
#[cfg(not(windows))]
fn minimal_font_system() -> Option<FontSystem> {
    let mut db = fontdb::Database::new();
    let mut loaded: Vec<&str> = Vec::new();
    for path in LINUX_MINIMAL_FONT_FILES {
        if std::path::Path::new(path).is_file() && db.load_font_file(path).is_ok() {
            loaded.push(path);
        }
    }
    let complete = LINUX_ESSENTIAL_GROUPS
        .iter()
        .all(|group| group.iter().any(|path| loaded.contains(path)));
    if !complete {
        return None;
    }
    Some(FontSystem::new_with_locale_and_db(font_locale(), db))
}

/// 启动期字体系统构造结果。
struct StartupFonts {
    font_system: FontSystem,
    /// 显式等宽族名（N9：避免 generic Monospace 的候选链截走 Han）。
    mono_family: Option<&'static str>,
    /// 是否只加载了最小闭集（未枚举全部系统字体），供后续按需补全。
    minimal: bool,
}

/// 创建字体系统并显式指定 generic family（D8）。
///
/// 启动路径只加载最小闭集（约几个字体文件），不再全量枚举 `C:\Windows\Fonts`
/// （fontdb 全量扫描约 140 ms）。cosmic-text 的默认族（Open Sans / Noto Sans Mono）
/// 在 Windows 上通常不存在，汉字会走各自回退，造成「`#` 与汉字不同族」——这里按
/// `typography` 的回退链探测已加载的族后显式设置；候选全部缺失时保持 fontdb 默认。
///
/// 返回同时给出探测到的等宽族名：generic `Monospace` 的回退链会先耗尽等宽候选，
/// 旧 CJK 等宽字体（如 MS Gothic）会截走 Han，因此代码文本改用显式族名（N9）。
fn new_font_system() -> StartupFonts {
    // 回退分支：最小闭集不可用（非 Windows / 精简系统 / 字体缺失）时退回原行为——
    // 枚举全部系统字体。宁可启动慢，也不能缺字。
    let (mut fs, minimal) = match minimal_font_system() {
        Some(fs) => (fs, true),
        None => (FontSystem::new(), false),
    };
    let (sans, mono) = {
        let db = fs.db_mut();
        let pick = |candidates: &'static [&'static str]| {
            pick_family(candidates, |name| {
                db.faces()
                    .any(|f| f.families.iter().any(|(fam, _)| fam == name))
            })
        };
        let (sans_candidates, mono_candidates) = platform_family_candidates();
        (pick(sans_candidates), pick(mono_candidates))
    };
    let db = fs.db_mut();
    if let Some(family) = sans {
        db.set_sans_serif_family(family);
    }
    if let Some(family) = mono {
        db.set_monospace_family(family);
    }
    StartupFonts {
        font_system: fs,
        mono_family: mono,
        minimal,
    }
}
pub struct LayoutEngine {
    font_system: FontSystem,
    swash: SwashCache,
    /// DPI 缩放：metrics 统一乘此值，布局单位保持物理像素。
    scale: f32,
    /// 正文字号基准（物理像素，未乘 scale）；配置读入后可覆盖默认值。
    doc_font_size: f32,
    /// 正文行高基准（物理像素，未乘 scale）；配置读入后可覆盖默认值。
    doc_line_height: f32,
    /// 正文字体族（仅正文/表格文本生效，UI chrome 恒用既有字阶）。
    doc_font: DocFontFamily,
    /// 显式正文字族名（`None` = 沿用 `doc_font` 四档预置）。
    ///
    /// 驻留为 `'static`：`cosmic-text` 的 `Attrs` 借用族名，且布局缓存/导出样式
    /// 都要求跨调用存活。设置项变更频率极低（人工操作），每次至多驻留 64 字节。
    doc_face: Option<&'static str>,
    /// 屏幕版心边距（逻辑像素，未乘 scale）：配置档位的运行时解析值。
    doc_margin_px: f32,
    /// 可读列宽上限（全角当量）：`None` = 全宽档（不封顶）。
    doc_readable_cols: Option<f32>,
    /// 源码模式纯文本行视图：按行排版原文（等宽、不折行、统一行高）。
    /// 仅由 `ensure_layouts_range` 在每次排版前按运行时开关设置，不参与缓存键
    /// （合成行块使用独立 id 空间，切换时自然换键）。
    plain_lines: bool,
    /// 启动时探测到的等宽族名：代码/行内代码显式指定，避免 generic Monospace 的
    /// 等宽候选链截走 Han（N9）。
    mono_family: Option<&'static str>,
    /// 启动期只加载了最小字体闭集：首次需要「全部已安装字族」（设置面板列字体、
    /// 应用配置里的自定义字族）时再补一次全量扫描，不拖慢首帧。
    fonts_minimal: bool,
    /// 代码块语法高亮色板（随主题切换更新）。
    syntax: SyntaxColors,
    /// 代码块增量高亮器：语法集惰性加载，逐行状态跨布局复用。
    highlighter: Highlighter,
    /// 链接前景色（随主题切换更新）。
    link_color: [u8; 3],
    /// 次要文本色（图片题注等）：与脚注前缀同源的主题 muted，随主题切换更新。
    muted_color: [u8; 3],
    /// 长代码块后台异步高亮回填代次：任何一个超限 FencedCode 回填颜色后递增；
    /// 递增会自然失效所有 LayoutKey → 触发重排（此时 Highlighter 缓存已命中，
    /// 同步路径瞬间产出颜色）。
    pub highlight_epoch: u64,
    /// 后台高亮器：持有已投递但尚未回填的任务代次，防止重复投递同一块。
    pub pending_background_ticks: std::collections::HashMap<usize, u64>,
    /// 后台 parse 任务投递通道：LayoutEngine 构造时 spawn，每帧 layout_block 命中超限块时
    /// 投递任务；Sender drop 后后台线程自动退出。
    pub(crate) bg_tx: Option<std::sync::mpsc::Sender<crate::view::highlight_bg::BgTask>>,
    /// 后台 parse 结果接收通道：App 层 update 循环每帧 try_recv drain。
    pub(crate) bg_rx: Option<std::sync::mpsc::Receiver<crate::view::highlight_bg::BgResult>>,
}

impl Default for LayoutEngine {
    fn default() -> Self {
        Self::new()
    }
}

/// 激活规则 v0（Reveal）：caret 落在节点闭区间内即激活（显示标记）。
/// 闭区间让光标贴标记边缘时即展开，与 Typora 行为对齐。嵌套由 `collect_elide`
/// 的「深层优先」规则裁决（见 `deep_active`），本函数只回答「区间是否覆盖 caret」。
pub(crate) fn node_active(range: Range, caret: usize) -> bool {
    range.start <= caret && caret <= range.end
}

mod block;
mod decor;
mod hit;
mod inline;
mod layout_engine;
mod linebreak;

pub(crate) use block::{
    list_content_start, list_marker_of, ordered_list_epoch, ordered_list_ordinals, toc_list_epoch,
    ListMarker,
};
pub(crate) use decor::block_details_spans;
pub use inline::InlineFold;
pub(crate) use inline::{cell_image_alt_spans, cell_math_spans, cell_style_spans};

// 跨子模块共用的内部实现：子模块以 `use super::*` 复用同一套名字。
use block::{
    block_subs, build_layout_text, collect_node_ranges, container_nested_subs, fence_open_char,
    hard_break_subs, is_fence_close, quote_marker_pos,
};
pub(crate) use inline::{attrs_of, attrs_of_plain};
use inline::{
    collect_br_subs, collect_code_spans, collect_elide, collect_emoji_subs, collect_html_img_subs,
    collect_q_subs, deep_active_flat, footnote_def_decor, footnote_ref_subs,
    with_container_code_spans, with_link_spans,
};
#[cfg(test)]
use linebreak::is_cjk;
pub(crate) use linebreak::probe_break_violations;
use linebreak::{build_typo_subs, hang_shift};

#[cfg(test)]
mod typography_tests;

#[cfg(test)]
#[path = "../layout_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "../layout_inline_tests.rs"]
mod inline_tests;
