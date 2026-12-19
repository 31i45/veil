//! AST → HTML 唯一渲染器。
//!
//! 输入永远是 [`Session`] 的块/行内 IR（Markdown 源码是唯一真值），输出正文 HTML：
//! 不含 `<html>/<head>/<body>`、主题 CSS、图片 data URI 内嵌与远程图片警告——这些
//! 属于产品外壳职责（见 `veil/src/export.rs` 的后处理），不在本模块内。
//!
//! 产品档与一致性档共用同一实现，差异只由 [`Options`] 表达：
//! - `product = false`：一致性档（CommonMark/GFM 门禁），输出纯 CommonMark/GFM
//!   语义——标题无锚点、图片不加 `<figure>` 题注、块级 HTML 原样输出、行内 HTML 原样。
//! - `product = true`：产品档，额外启用标题锚点、独占行图片题注包裹、HTML 净化
//!   （`sanitize_block_html`）与行内白名单标签重序列化。
//! - `gfm = true`：启用 GFM 扩展（删除线 `<del>`、高亮 `<mark>`、裸链接/裸邮箱成链）。
//!
//! 嵌入子文档（脚注定义正文、callout 正文、列表项/引用块内容）在 IR 上不被拆块，
//! 本模块用 [`Session::open`] 重新解析后交同一渲染器递归渲染；[`render_fragment`]
//! 是这套内部能力中唯一公开的入口，禁止用它替换主文档渲染。
//!
//! 实现按语义边界拆为子模块：`block`（块级）、`inline`（行内）、`list`（列表树）、
//! `table`（表格）、`sanitize`（HTML 净化）、`footnote`（脚注区与定义收集）、
//! `text`（转义/实体/纯文本）与 `entities`（实体表）。

mod block;
mod entities;
mod footnote;
mod inline;
mod list;
mod sanitize;
mod table;
mod text;

use std::collections::{HashMap, HashSet};

use crate::syntax::{BlockKind, InlineNode};
use crate::{BlockId, Range, Session};

use block::{
    blank_callout_marker, blank_quote_markers, dedent_code, heading_content, heading_level,
};
use footnote::{collect_footnote_defs, collect_link_defs};
use text::{escape_attr, escape_text_plain, plain_region};

pub use sanitize::sanitize_block_html;

/// 嵌入子文档 / 列表嵌套的最大递归深度（防御恶意深嵌套导致栈溢出）。
///
/// 超过上限不再递归解析，而是把剩余源码转义进 `<pre>` 输出，保证内容可见且不丢数据。
pub(super) const MAX_NESTING_DEPTH: usize = 64;

/// 渲染档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Options {
    /// 产品档富化开关（标题锚点 + 图片题注 + HTML 净化）。一致性档为 false。
    pub product: bool,
    /// 启用 GFM 扩展（删除线 / 高亮 / 裸链接成链）。
    pub gfm: bool,
}

impl Options {
    /// CommonMark 一致性档：无锚点、无富化、无 GFM 扩展。
    pub const fn commonmark() -> Self {
        Self {
            product: false,
            gfm: false,
        }
    }

    /// 产品导出档：标题锚点 + 富化 + GFM 扩展。
    pub const fn product() -> Self {
        Self {
            product: true,
            gfm: true,
        }
    }
}

/// 外置资源（数学 SVG / Mermaid SVG）。一致性档用 [`NoAssets`] 走源码降级。
pub trait Assets {
    /// 行内/块级公式渲染为 HTML 片段；失败返回 None 时降级为源码。
    fn math(&self, tex: &str, display: bool) -> Option<String>;
    /// Mermaid 图渲染；None 时降级为源码围栏。
    fn mermaid(&self, session: &Session, id: BlockId) -> Option<String>;
    /// Mermaid 无渲染数据时的产品化降级片段；None 时用通用源码围栏。
    fn mermaid_unavailable(&self, _session: &Session, _id: BlockId) -> Option<String> {
        None
    }
}

/// 无外置资源：数学/Mermaid 全部走源码降级。
pub struct NoAssets;

impl Assets for NoAssets {
    fn math(&self, _tex: &str, _display: bool) -> Option<String> {
        None
    }
    fn mermaid(&self, _session: &Session, _id: BlockId) -> Option<String> {
        None
    }
}

/// 渲染正文 HTML（不含文档外壳与主题 CSS，不内嵌图片）。
pub fn render_body(session: &Session, opts: Options, assets: &dyn Assets) -> String {
    let mut r = Renderer::new(session, opts, assets);
    r.append_footnotes = true;
    r.init_root_context();
    r.render_doc();
    r.out
}

/// 渲染嵌入子文档（脚注定义正文、callout 正文等 IR 设计上不被拆块的片段）。
///
/// 只用在这两类「嵌入子文档」场景；主文档渲染一律走 [`render_body`]。
pub fn render_fragment(md: &str, opts: Options, assets: &dyn Assets) -> String {
    let session = Session::open(md);
    render_body(&session, opts, assets)
}

/// 把一段 Markdown 片段压成可见纯文本（供 PDF 脚注等纯文本场景）。
///
/// 代码用原文，强调/标记剥除，换行变空格，任务框保留 `[x] ` / `[ ] `，
/// 脚注引用保留 `[^id]`（与产品导出对脚注正文的纯文本口径一致）。
pub fn plain_text_fragment(md: &str) -> String {
    let s = Session::open(md);
    let mut lines = Vec::new();
    for (id, kind, range) in s.blocks() {
        let Some(text) = s.text_slice(range) else {
            continue;
        };
        let line = match &kind {
            BlockKind::FencedCode(_) => s
                .fenced_code_source(id)
                .map(|(_, body)| body)
                .unwrap_or_default(),
            BlockKind::IndentedCode => dedent_code(&text),
            BlockKind::Math => s.math_source(id).unwrap_or_default(),
            BlockKind::Mermaid => s.fenced_code_source(id).map(|(_, b)| b).unwrap_or_default(),
            BlockKind::ThematicBreak
            | BlockKind::LinkRefDef
            | BlockKind::FootnoteDef
            | BlockKind::FrontMatter(_)
            | BlockKind::HtmlBlock => String::new(),
            BlockKind::Details { summary, .. } => summary.clone(),
            BlockKind::Table => s
                .table(id)
                .map(|t| {
                    let mut cells: Vec<String> = t.header.iter().map(|c| c.text.clone()).collect();
                    for row in &t.rows {
                        cells.extend(row.iter().map(|c| c.text.clone()));
                    }
                    cells.join(" ")
                })
                .unwrap_or_default(),
            _ => {
                let nodes = s.block_inlines(id).unwrap_or_default();
                plain_region(&text, range.start, &nodes)
            }
        };
        // 块区间可能包含段末空行，行内纯文本会产生多余空格：逐块去首尾空白，
        // 保证多段之间恒为一个分隔空格。
        let line = line.trim();
        if !line.is_empty() {
            lines.push(line.to_string());
        }
    }
    // 段落间用单个空格连接：纯文本消费者（PDF 脚注）不需要硬换行，也不能让两段粘连。
    lines.join(" ")
}

// =============================================================================
// 渲染器
// =============================================================================

struct Renderer<'a> {
    s: &'a Session,
    opts: Options,
    assets: &'a dyn Assets,
    out: String,
    end_newline: bool,
    /// 紧凑列表内：段落不包 `<p>`（对应 pulldown TightParagraph）。
    tight: bool,
    /// 文档级脚注正文是否追加（子文档递归时不追加）。
    append_footnotes: bool,
    /// 标题块序号 → 文档级去重 slug。
    slugs: HashMap<usize, String>,
    /// 脚注 id → 已出现次数（`fnref-n` / `fnref-n-2`）；子文档继承并回写。
    fn_occ: HashMap<String, usize>,
    /// 根文档的链接引用定义源码（每个定义行带换行，末尾再留一个空行）。
    /// 每次嵌入子文档解析时前置，保证容器内 `[t][x]` 仍能解析。
    inherited_defs: String,
    /// 根文档脚注 id → 编号（子文档查此表，而非查子 Session）。
    fn_numbers: HashMap<String, usize>,
    /// 根文档已定义的脚注 id 集合。
    fn_defs: HashSet<String>,
    /// 子文档源码中继承定义前缀的字节长度（位于该前缀内的 LinkRefDef 是注入项，
    /// 必须消费而不能按列表项/Admonition 的“字面正文”规则输出）。
    inherited_prefix_len: usize,
    /// 正在渲染表格单元格：`\|` 需按 GFM 规则还原为 `|`（代码段内同样适用）。
    in_table_cell: bool,
    /// Callout 正文内不再识别嵌套 Callout（产品旧口径：嵌套标记回退普通引用块）。
    suppress_callouts: bool,
    /// 嵌入子文档（列表项/引用/callout/脚注正文）：产品档不生成标题锚点。
    nested: bool,
    /// 列表项子文档：链接定义按普通正文输出（旧导出在列表项内不成立）。
    literal_link_defs: bool,
    /// 列表项含懒续行：其中的 Setext 下划线按字面段落输出。
    literal_setext: bool,
    /// 嵌入子文档递归深度（根文档 0，每层 `render_sub_with` +1）。
    depth: usize,
}

impl<'a> Renderer<'a> {
    fn new(s: &'a Session, opts: Options, assets: &'a dyn Assets) -> Self {
        Self {
            s,
            opts,
            assets,
            out: String::new(),
            end_newline: true,
            tight: false,
            append_footnotes: false,
            slugs: HashMap::new(),
            fn_occ: HashMap::new(),
            inherited_defs: String::new(),
            fn_numbers: HashMap::new(),
            fn_defs: HashSet::new(),
            inherited_prefix_len: 0,
            in_table_cell: false,
            suppress_callouts: false,
            nested: false,
            literal_link_defs: false,
            literal_setext: false,
            depth: 0,
        }
    }

    /// 根文档上下文：收集链接定义源码与脚注编号/定义表，供所有嵌入子文档继承。
    fn init_root_context(&mut self) {
        self.inherited_defs = collect_link_defs(self.s);
        for id in self.s.footnote_ids() {
            if let Some(n) = self.s.footnote_number(id) {
                self.fn_numbers.insert(id.clone(), n);
            }
            if self.s.footnote_definition(id).is_some() {
                self.fn_defs.insert(id.clone());
            }
        }
    }

    /// 正文文本转义：产品档沿用旧导出（pulldown）口径，不把 `"` 写成 `&quot;`；
    /// 一致性档按 CommonMark 参考实现转义。
    fn text_escape(&self, s: &str) -> String {
        if self.enrich() {
            escape_text_plain(s)
        } else {
            text::escape_text(s)
        }
    }

    /// 代码/原文转义：产品档仅转义 `&<>`（旧导出代码块不转义引号）。
    fn code_escape(&self, s: &str) -> String {
        if self.enrich() {
            escape_text_plain(s)
        } else {
            text::escape_text_raw(s)
        }
    }

    /// 产品档富化（题注/净化/锚点重序列化）开关。
    fn enrich(&self) -> bool {
        self.opts.product
    }

    fn write(&mut self, s: &str) {
        if s.is_empty() {
            return;
        }
        self.out.push_str(s);
        self.end_newline = s.ends_with('\n');
    }

    fn ensure_line_start(&mut self) {
        if !self.end_newline {
            self.out.push('\n');
            self.end_newline = true;
        }
    }

    fn render_doc(&mut self) {
        let blocks = self.s.blocks();
        self.compute_slugs(&blocks);
        let footnote_defs = collect_footnote_defs(self.s, &blocks);
        let mut details_stack: Vec<u8> = Vec::new();
        let mut i = 0usize;
        while i < blocks.len() {
            let (id, kind, range) = blocks[i].clone();
            let depth = self.s.block_container(id).details_depth;
            while let Some(&open_depth) = details_stack.last() {
                if depth <= open_depth {
                    self.write("</details>\n");
                    details_stack.pop();
                } else {
                    break;
                }
            }
            // 纯 `[TOC]` 段落是编辑器视图指令，导出不输出字面标记。
            if kind == BlockKind::Paragraph
                && self
                    .s
                    .text_slice(range)
                    .is_some_and(|t| crate::is_toc_marker(&t))
            {
                i += 1;
                continue;
            }
            match &kind {
                BlockKind::Math if self.nested && self.enrich() => {
                    // 容器子文档里的 `$$` 块在旧导出中只是普通段落（pulldown 不识别
                    // 块公式），保留字面定界符与正文。
                    if let Some(source) = self.s.text_slice(range) {
                        let literal = escape_text_plain(source.trim_end());
                        self.ensure_line_start();
                        if self.tight {
                            self.write(&literal);
                        } else {
                            self.write("<p>");
                            self.write(&literal);
                            self.write("</p>\n");
                        }
                    }
                }
                BlockKind::Math => {
                    let tex = self.s.math_source(id).unwrap_or_default();
                    let html = self
                        .assets
                        .math(&tex, true)
                        .map(|svg| format!("<div class=\"math\">{svg}</div>\n"))
                        .unwrap_or_else(|| {
                            format!(
                                "<pre class=\"math-source\">{}</pre>\n",
                                self.code_escape(&tex)
                            )
                        });
                    self.write(&html);
                }
                BlockKind::Mermaid => {
                    let html = match self.assets.mermaid(self.s, id) {
                        Some(svg) => format!(
                            "<div class=\"veil-mermaid\" style=\"text-align:center;\">{svg}</div>\n"
                        ),
                        None => self
                            .assets
                            .mermaid_unavailable(self.s, id)
                            .unwrap_or_else(|| {
                                let (_, body) = self
                                    .s
                                    .fenced_code_source(id)
                                    .unwrap_or((None, String::new()));
                                let mut code =
                                    String::from("<pre><code class=\"language-mermaid\">");
                                code.push_str(&self.code_escape(&body));
                                if !body.is_empty() {
                                    code.push('\n');
                                }
                                code.push_str("</code></pre>\n");
                                code
                            }),
                    };
                    self.write(&html);
                }
                BlockKind::Admonition(_) | BlockKind::Callout(_) => {
                    // 一致性档没有 Callout 扩展：按引用块输出（保留 `[!TYPE]` 原文）。
                    if self.suppress_callouts || !self.enrich() {
                        self.render_quote(range);
                    } else {
                        let html = self.render_callout(&kind, range);
                        self.write(&html);
                    }
                }
                BlockKind::LinkRefDef
                    if self.nested
                        && self.literal_link_defs
                        && range.start >= self.inherited_prefix_len =>
                {
                    // 容器子文档里的链接定义不成立：旧导出经 pulldown 按普通正文输出
                    // （定义前缀文字 + GFM 裸链接）。转义首字符即可按段落重渲染。
                    if let Some(text) = self.s.text_slice(range) {
                        let literal = format!("\\{text}");
                        let html = self.render_sub_with(
                            &literal,
                            false,
                            true,
                            self.suppress_callouts,
                            true,
                            false,
                        );
                        self.write(&html);
                    }
                }
                BlockKind::LinkRefDef | BlockKind::FootnoteDef | BlockKind::FrontMatter(_) => {}
                BlockKind::Details { summary, .. } => {
                    let head = format!(
                        "<details open><summary>{}</summary>\n",
                        self.text_escape(summary)
                    );
                    self.write(&head);
                    details_stack.push(depth);
                }
                // 容器子文档中懒续行上的 Setext 下划线在旧导出里只是段落文本；
                // 直接按字面段落输出（列表项 tight 时会自然剥掉 `<p>`）。
                BlockKind::SetextHeading(_)
                    if self.nested && self.enrich() && self.literal_setext =>
                {
                    if let Some(text) = self.s.text_slice(range) {
                        let literal = escape_text_plain(text.trim_end());
                        if self.tight {
                            self.write(&literal);
                        } else {
                            self.ensure_line_start();
                            self.write("<p>");
                            self.write(&literal);
                            self.write("</p>\n");
                        }
                    }
                }
                BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_) => {
                    self.render_heading(i, id, &kind, range);
                }
                BlockKind::ListItem { .. } => {
                    let mut j = i;
                    while j < blocks.len() && matches!(blocks[j].1, BlockKind::ListItem { .. }) {
                        j += 1;
                    }
                    self.render_list_run(&blocks[i..j]);
                    i = j;
                    continue;
                }
                BlockKind::HtmlBlock => {
                    if let Some(text) = self.s.text_slice(range) {
                        let safe = if self.enrich() {
                            sanitize_block_html(&text, self.nested)
                        } else {
                            text
                        };
                        // 块级 HTML 是独立块：容器内（列表项/引用）须另起一行，
                        // 与 cmark 的 `<li>\n<div>` 序列化一致。
                        self.ensure_line_start();
                        self.write(&safe);
                        if !safe.is_empty() && !self.end_newline {
                            self.write("\n");
                        }
                    }
                }
                BlockKind::Table => {
                    // 列表项内容整体就是一张表（解析层只留下 Table 块）时，旧导出由
                    // pulldown 补出 `<ul><li>`；若前面已有 ListItem 块则表格只是兄弟块。
                    let previous_is_item =
                        i > 0 && matches!(blocks[i - 1].1, BlockKind::ListItem { .. });
                    let wrap_list = self.enrich()
                        && !previous_is_item
                        && self.s.block_container(id).list_indent > 0;
                    self.render_table(id, range, wrap_list);
                }
                BlockKind::BlockQuote => self.render_quote(range),
                _ => self.render_generic(id, &kind, range),
            }
            i += 1;
        }
        while !details_stack.is_empty() {
            self.write("</details>\n");
            details_stack.pop();
        }
        if self.append_footnotes {
            let notes = self.footnotes_html(&footnote_defs);
            self.write(&notes);
        }
    }

    /// 标题锚点：一次收齐全文标题文本再 slug 化去重（与产品导出口径一致）。
    fn compute_slugs(&mut self, blocks: &[(BlockId, BlockKind, Range)]) {
        if !self.opts.product || self.nested {
            return;
        }
        let mut positions = Vec::new();
        let mut texts = Vec::new();
        let mut explicit = Vec::new();
        for (pos, (id, kind, _)) in blocks.iter().enumerate() {
            if heading_level(kind).is_some() {
                let full = self.s.heading(*id).map(|(_, t)| t).unwrap_or_default();
                let (text, anchor) = crate::split_heading_id(&full);
                positions.push(pos);
                texts.push(text.to_string());
                explicit.push(anchor.map(str::to_string));
            }
        }
        let mut used: HashSet<String> = HashSet::new();
        let mut next_suffix: HashMap<String, usize> = HashMap::new();
        for (k, &pos) in positions.iter().enumerate() {
            let base = explicit[k]
                .clone()
                .unwrap_or_else(|| crate::heading_slug(&texts[k]));
            let mut slug = base.clone();
            while used.contains(&slug) {
                let n = next_suffix.entry(base.clone()).or_insert(0);
                *n += 1;
                slug = format!("{base}-{n}");
            }
            used.insert(slug.clone());
            self.slugs.insert(pos, slug);
        }
    }

    fn render_heading(&mut self, pos: usize, id: BlockId, kind: &BlockKind, range: Range) {
        let level = heading_level(kind).unwrap_or(1);
        let text = self.s.text_slice(range).unwrap_or_default();
        let (offset, content) = heading_content(kind, &text);
        let (content, _) = crate::split_heading_id(content);
        let nodes = self.s.block_inlines(id).unwrap_or_default();
        let base = range.start + offset;
        let filtered: Vec<InlineNode> = nodes
            .into_iter()
            .filter(|n| n.range.start >= base && n.range.end <= base + content.len())
            .collect();
        let inner = self.render_region(content, base, &filtered, true);
        let slug = self.slugs.get(&pos).cloned().unwrap_or_default();
        // 只有顶层标题生成锚点；容器内（列表/引用/callout/脚注）沿用旧导出口径。
        let open = if self.opts.product && !self.nested {
            format!("<h{level} id=\"{}\">", escape_attr(&slug))
        } else {
            format!("<h{level}>")
        };
        self.ensure_line_start();
        self.write(&open);
        self.write(&inner);
        let close = format!("</h{level}>\n");
        self.write(&close);
    }

    fn render_generic(&mut self, id: BlockId, kind: &BlockKind, range: Range) {
        let Some(text) = self.s.text_slice(range) else {
            return;
        };
        let container = self.s.block_container(id);
        let text = if kind == &BlockKind::BlockQuote {
            blank_callout_marker(&text).into_owned()
        } else if container.quote_depth > 0
            && matches!(
                kind,
                BlockKind::Paragraph
                    | BlockKind::AtxHeading(_)
                    | BlockKind::SetextHeading(_)
                    | BlockKind::IndentedCode
                    | BlockKind::ThematicBreak
                    | BlockKind::ListItem { .. }
            )
        {
            blank_quote_markers(&text).into_owned()
        } else {
            text
        };
        match kind {
            BlockKind::Paragraph => self.render_paragraph(id, &text, range.start),
            BlockKind::FencedCode(lang) => self.render_fenced(id, range, lang),
            BlockKind::IndentedCode => {
                let body = dedent_code(&text);
                self.ensure_line_start();
                self.write("<pre><code>");
                self.write(&self.code_escape(&body));
                if !body.is_empty() && !body.ends_with('\n') {
                    self.write("\n");
                }
                self.write("</code></pre>\n");
            }
            BlockKind::ThematicBreak => {
                self.ensure_line_start();
                self.write("<hr />\n");
            }
            _ => {}
        }
    }

    /// 嵌入子文档渲染（列表项/引用块/callout 正文）：另起 Session 复用同一实现。
    /// `start_end_newline` 决定首块是否已处于行首（列表项紧随 `<li>` 时为 false）。
    fn render_sub(&mut self, md: &str, tight: bool, start_end_newline: bool) -> String {
        self.render_sub_with(
            md,
            tight,
            start_end_newline,
            self.suppress_callouts,
            self.literal_link_defs,
            self.literal_setext,
        )
    }

    /// 指定子文档渲染口径（Callout 正文需要额外抑制嵌套 Callout 识别）。
    #[allow(clippy::too_many_arguments)]
    fn render_sub_with(
        &mut self,
        md: &str,
        tight: bool,
        start_end_newline: bool,
        suppress_callouts: bool,
        literal_link_defs: bool,
        literal_setext: bool,
    ) -> String {
        // 外层链接定义前置：子 Session 看不到父文档定义，旧导出用 with_defs 拼接，
        // 这里保持同一口径（定义行结尾 + 一个空行）。
        if self.depth >= MAX_NESTING_DEPTH {
            // 深嵌套上限：不再递归解析（防栈溢出），降级为转义原文，内容不丢失。
            return format!("<pre>{}</pre>\n", self.code_escape(md));
        }
        let mut source = String::with_capacity(self.inherited_defs.len() + md.len());
        source.push_str(&self.inherited_defs);
        source.push_str(md);
        let session = Session::open(&source);
        let mut r = Renderer::new(&session, self.opts, self.assets);
        r.depth = self.depth + 1;
        r.tight = tight;
        r.append_footnotes = false;
        r.end_newline = start_end_newline;
        r.suppress_callouts = suppress_callouts;
        r.nested = true;
        r.literal_link_defs = literal_link_defs;
        r.literal_setext = literal_setext;
        // 脚注上下文与出现次数跨容器共享；子渲染结束后回写计数。
        r.inherited_defs = self.inherited_defs.clone();
        r.inherited_prefix_len = self.inherited_defs.len();
        r.fn_numbers = self.fn_numbers.clone();
        r.fn_defs = self.fn_defs.clone();
        r.fn_occ = std::mem::take(&mut self.fn_occ);
        r.render_doc();
        self.fn_occ = std::mem::take(&mut r.fn_occ);
        r.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(md: &str) -> String {
        let session = Session::open(md);
        render_body(&session, Options::product(), &NoAssets)
    }

    fn render_cm(md: &str) -> String {
        let session = Session::open(md);
        render_body(&session, Options::commonmark(), &NoAssets)
    }

    #[test]
    fn image_alt_keeps_space_between_inline_parts() {
        let html = render("![*foo* bar](/url)\n");
        assert!(
            html.contains("alt=\"foo bar\""),
            "图片 alt 丢失间隔空格: {html}"
        );
    }

    #[test]
    fn multiline_inline_html_passes_through_in_commonmark() {
        let html = render_cm("<a  /><b2\ndata=\"foo\" >\n");
        assert!(
            html.contains("<a  /><b2\ndata=\"foo\" >"),
            "跨行行内 HTML 应原样输出: {html}"
        );
        assert!(!html.contains("&lt;b2"), "跨行标签不应被转义: {html}");
    }

    #[test]
    fn multiline_html_comment_passes_through_in_commonmark() {
        let html = render_cm("foo <!-- this is a --\ncomment - with hyphens -->\n");
        assert!(
            html.contains("<!-- this is a --\ncomment - with hyphens -->"),
            "跨行 HTML 注释应原样输出: {html}"
        );
    }

    #[test]
    fn crlf_two_space_hard_break_renders_br() {
        let lf = render("甲  \n乙\n");
        let crlf = render("甲  \r\n乙\r\n");
        assert!(lf.contains("<br />"), "LF 两空格硬换行应输出 br: {lf:?}");
        assert!(
            crlf.contains("<br />"),
            "CRLF 两空格硬换行应与 LF 等价（回归：行尾 `\\r` 曾使硬换行判定失效）: {crlf:?}"
        );
        assert!(!crlf.contains('\r'), "正文不得残留回车符: {crlf:?}");
    }

    #[test]
    fn crossline_invalid_title_falls_back_to_definition() {
        let session = Session::open("[foo]: /url\n\"title\" ok\n");
        let kinds: Vec<_> = session.blocks().into_iter().map(|(_, k, _)| k).collect();
        assert!(
            matches!(kinds.first(), Some(BlockKind::LinkRefDef)),
            "定义行应成立: {kinds:?}"
        );
        assert!(
            matches!(kinds.get(1), Some(BlockKind::Paragraph)),
            "title 行应成为段落: {kinds:?}"
        );
    }

    #[test]
    fn list_item_link_def_not_rendered_in_commonmark() {
        let html = render_cm("- a\n- b\n\n  [ref]: /url\n- d\n");
        assert!(!html.contains("[ref]"), "定义行不应出现在一致性档: {html}");
        assert!(html.contains("<p>d</p>"), "后续列表项应保留: {html}");
    }

    #[test]
    fn list_partial_tab_indent_expands_to_spaces() {
        let html = render_cm("- foo\n\n\t\tbar\n");
        assert!(
            html.contains("<pre><code>  bar\n"),
            "列表续行的两个制表位应展开为 8 列，剥 2 列容器缩进与 4 列代码缩进后余 2 空格: {html}"
        );
    }

    #[test]
    fn nested_quote_tab_after_marker_expands_to_spaces() {
        let html = render_cm(">\t\tfoo\n");
        assert!(
            html.contains("<pre><code>  foo\n"),
            "引用标记后的 tab 按单空格消费，其余按制表位展开: {html}"
        );
    }

    #[test]
    fn list_continuation_after_nested_list_is_rendered() {
        let html = render_cm("* foo\n  * bar\n\n  baz\n");
        assert!(
            html.contains("<p>foo</p>")
                && html.contains("<li>bar</li>")
                && html.contains("<p>baz</p>"),
            "子列表后的续行不能丢失，且外层列表因空行变松: {html}"
        );
    }

    #[test]
    fn list_lazy_line_keeps_literal_text() {
        let html = render_cm("- a\n - b\n  - c\n   - d\n    - e\n");
        assert!(
            html.contains("<li>d\n- e</li>"),
            "缩进 4 列的 `- e` 不构成新项，应作为项 d 的段落懒续行文本: {html}"
        );
    }

    #[test]
    fn escaped_bracket_in_reference_label_resolves() {
        let html = render_cm("[foo][ref\\[]\n\n[ref\\[]: /uri\n");
        assert!(
            html.contains("<a href=\"/uri\">foo</a>"),
            "引用标签允许转义方括号: {html}"
        );
    }

    #[test]
    fn html_block_in_list_starts_on_new_line() {
        let html = render_cm("- <div>\n- foo\n");
        assert!(
            html.contains("<li>\n<div>\n"),
            "块级 HTML 在列表项内应另起一行: {html}"
        );
    }

    /// 块级 HTML 的文本节点保留作者写的字符引用（视觉 wave 1 / C13）。
    #[test]
    fn block_html_keeps_author_entities() {
        let html = render("<div>&nbsp;&amp; &copy; 1 &lt; 2</div>\n");
        assert!(
            html.contains("&nbsp;&amp; &copy; 1 &lt; 2"),
            "作者实体必须原样进入导出件（否则浏览器显示字面 &amp;nbsp;）: {html}"
        );
        assert!(!html.contains("&amp;nbsp;"), "实体不得二次转义: {html}");
        // 裸 `&` 仍必须转义，不能被「保留实体」放行。
        let bare = render("<div>a & b</div>\n");
        assert!(bare.contains("a &amp; b"), "{bare}");
    }

    /// 块级白名单扩集：结构标签原样保留，危险标签与事件属性仍被剥除。
    #[test]
    fn block_html_allows_structural_tags_and_strips_danger() {
        let html = render("<section class=\"x\"><h2>标题</h2><div>正文</div></section>\n");
        assert!(html.contains("<section class=\"x\">"), "{html}");
        assert!(html.contains("<h2>标题</h2>"), "{html}");
        assert!(html.contains("<div>正文</div>"), "{html}");
        let danger = render("<div onclick=\"a()\">x</div>\n<script>alert(1)</script>\n");
        assert!(!danger.contains("onclick"), "事件属性必须剥离: {danger}");
        assert!(!danger.contains("script"), "危险标签必须剥除: {danger}");
    }

    /// 行内非白名单标签：标签保留、属性走块级同一套净化（此前带属性即退化成源码）。
    #[test]
    fn inline_non_whitelisted_tag_keeps_sanitized_attrs() {
        let html = render("前 <div class=\"note\" data-x=\"1\">中</div> 后\n");
        assert!(
            html.contains("<div class=\"note\" data-x=\"1\">"),
            "安全属性必须保留: {html}"
        );
        let bad = render("前 <div onclick=\"a()\">中</div> 后\n");
        assert!(!bad.contains("onclick"), "事件属性必须剥离: {bad}");
        assert!(bad.contains("<div>"), "标签本身仍保留: {bad}");
    }

    #[test]
    fn quote_resolves_outer_link_definition() {
        let html = render("> [a][x]\n\n[x]: https://e.com\n");
        assert!(
            html.contains("<a href=\"https://e.com\">a</a>"),
            "引用块内应解析外层链接定义: {html}"
        );
    }

    #[test]
    fn list_item_resolves_outer_link_definition() {
        let html = render("- [a][x]\n\n[x]: https://e.com\n");
        assert!(
            html.contains("<a href=\"https://e.com\">a</a>"),
            "列表项内应解析外层链接定义: {html}"
        );
    }

    #[test]
    fn callout_resolves_outer_link_definition() {
        let html = render("> [!NOTE]\n> [a][x]\n\n[x]: https://e.com\n");
        assert!(
            html.contains("<a href=\"https://e.com\">a</a>"),
            "callout 正文内应解析外层链接定义: {html}"
        );
    }

    #[test]
    fn footnote_numbers_and_occurrences_cross_containers() {
        let html = render("文本[^1]\n\n> 引用[^1]\n\n[^1]: 说明\n");
        assert!(
            html.contains("<sup class=\"fnref\"><a href=\"#fn-1\" id=\"fnref-1\">[1]</a></sup>"),
            "主文脚注引用缺失: {html}"
        );
        assert!(
            html.contains("<sup class=\"fnref\"><a href=\"#fn-1\" id=\"fnref-1-2\">[1]</a></sup>"),
            "引用块内第二次引用应复用编号并加 -2 后缀: {html}"
        );
        assert_eq!(
            html.matches("href=\"#fn-1\"").count(),
            2,
            "两处引用应指向同一脚注编号: {html}"
        );
    }

    #[test]
    fn container_footnote_ref_hits_outer_definition() {
        let html = render("> 容器[^1]\n\n[^1]: 说明\n");
        assert!(
            html.contains("<sup class=\"fnref\"><a href=\"#fn-1\" id=\"fnref-1\">[1]</a></sup>"),
            "容器内脚注应命中根文档定义: {html}"
        );
        assert!(html.contains("<li id=\"fn-1\">"), "脚注区应输出: {html}");
    }

    /// 列表项子文档共享根文档脚注编号：第二次出现加 `-2` 后缀。
    #[test]
    fn list_item_footnote_ref_reuses_outer_numbering() {
        let html = render("正文[^1]\n\n- 列表[^1]\n\n[^1]: 说明\n");
        assert!(
            html.contains("href=\"#fn-1\" id=\"fnref-1-2\""),
            "列表项内脚注应复用根编号: {html}"
        );
    }

    /// callout 子文档同样继承根文档脚注编号与已出现次数。
    #[test]
    fn callout_footnote_ref_reuses_outer_numbering() {
        let html = render("正文[^1]\n\n> [!NOTE]\n> callout[^1]\n\n[^1]: 说明\n");
        assert!(
            html.contains("href=\"#fn-1\" id=\"fnref-1-2\""),
            "callout 内脚注应复用根编号: {html}"
        );
    }

    /// 脚注正文本身也是嵌入子文档：既能解析外层引用式链接，也能引用根脚注编号
    /// （重复出现带 `-2` 后缀）。
    #[test]
    fn footnote_body_resolves_outer_link_and_numbers() {
        let html = render(
            "正文[^1] 与 [^2]\n\n[^1]: 脚注 [a][x] 也引用 [^2]\n\n[x]: https://e.com\n\n[^2]: 第二\n",
        );
        assert!(
            html.contains("<a href=\"https://e.com\">a</a>"),
            "脚注正文应解析外层链接定义: {html}"
        );
        assert!(
            html.contains("href=\"#fn-2\" id=\"fnref-2-2\""),
            "脚注正文内重复引用应复用根编号: {html}"
        );
    }

    /// 多段落脚注正文压成纯文本：段间恰好一个空格，不硬换行、不粘连。
    /// PDF 侧 `footnote_plain_text` 直接消费本函数，不再自行拼接分隔符。
    #[test]
    fn plain_text_joins_paragraphs_with_single_space() {
        let text = plain_text_fragment("alpha\n\nbeta");
        assert_eq!(text, "alpha beta", "两段之间应恰好一个空格: {text:?}");
        assert!(!text.contains('\n'), "纯文本不得保留硬换行: {text:?}");
        assert!(!text.contains("alphabeta"), "两段不得直接粘连: {text:?}");
    }
}
