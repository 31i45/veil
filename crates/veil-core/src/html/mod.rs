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

mod entities;

use std::collections::{HashMap, HashSet};
use std::fmt::Write as _;

use crate::syntax::{BlockKind, CellAlign, HtmlTag, ImageAlign, InlineKind, InlineNode};
use crate::{BlockId, Range, Session};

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
        if !line.is_empty() {
            lines.push(line);
        }
    }
    lines.join("\n")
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
            escape_text(s)
        }
    }

    /// 代码/原文转义：产品档仅转义 `&<>`（旧导出代码块不转义引号）。
    fn code_escape(&self, s: &str) -> String {
        if self.enrich() {
            escape_text_plain(s)
        } else {
            escape_text_raw(s)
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
                    if self.suppress_callouts {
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

    fn render_fenced(&mut self, id: BlockId, range: Range, lang: &Option<String>) {
        let container = self.s.block_container(id);
        let Some(text) = self.s.text_slice(range) else {
            return;
        };
        let raw_lines: Vec<&str> = text.split_inclusive('\n').collect();
        let lines: Vec<String> = raw_lines
            .iter()
            .map(|l| strip_container_line(l, container.quote_depth, container.list_indent))
            .collect();
        let first = lines.first().map(String::as_str).unwrap_or("");
        let Some((indent, fence_ch, fence_len)) = parse_fence_open(first) else {
            return;
        };
        let mut body = String::new();
        for line in &lines[1..] {
            if is_closing_fence(line, fence_ch, fence_len) {
                break;
            }
            body.push_str(strip_columns(line, indent));
        }
        if !body.is_empty() && !body.ends_with('\n') {
            body.push('\n');
        }
        self.ensure_line_start();
        match lang {
            Some(l) => {
                let l = escape_attr(&unescape_markdown(l));
                let open = format!("<pre><code class=\"language-{l}\">");
                self.write(&open);
            }
            None => self.write("<pre><code>"),
        }
        self.write(&self.code_escape(&body));
        self.write("</code></pre>\n");
    }

    fn render_paragraph(&mut self, id: BlockId, text: &str, base: usize) {
        let nodes = self.s.block_inlines(id).unwrap_or_default();
        let rendered = self.render_region(text, base, &nodes, true);
        if self.enrich() && !self.tight {
            let caption = crate::standalone_image_caption(&nodes, text, base).map(|(_, c)| c);
            let align = nodes.iter().find_map(|n| {
                let align = match &n.kind {
                    InlineKind::HtmlSelfClosed {
                        tag: HtmlTag::Img,
                        attrs,
                    } => attrs.align?,
                    _ => return None,
                };
                crate::image_standalone(text, Range::new(base, base + text.len()), n.range)
                    .then_some(align)
            });
            if caption.is_some() || align.is_some() {
                let class = match align {
                    Some(a @ (ImageAlign::Center | ImageAlign::Right)) => {
                        format!(" class=\"img-{}\"", a.as_str())
                    }
                    _ => String::new(),
                };
                // 行内 HTML `<img>` 独占行时旧导出保留其后的软换行，figure 内因此
                // 在图片与题注之间多一行空行；Markdown 图片无此空行。
                let html_img = nodes.iter().any(|n| {
                    matches!(
                        n.kind,
                        InlineKind::HtmlSelfClosed {
                            tag: HtmlTag::Img,
                            ..
                        }
                    ) && crate::image_standalone(text, Range::new(base, base + text.len()), n.range)
                });
                self.ensure_line_start();
                let open = format!("<figure{class}>\n");
                self.write(&open);
                self.write(&rendered);
                self.write("\n");
                if html_img {
                    self.write("\n");
                }
                if let Some(caption) = caption {
                    let cap = format!("<figcaption>{}</figcaption>\n", self.text_escape(&caption));
                    self.write(&cap);
                }
                self.write("</figure>\n");
                return;
            }
        }
        if self.tight {
            self.write(&rendered);
        } else {
            self.ensure_line_start();
            self.write("<p>");
            self.write(&rendered);
            self.write("</p>\n");
        }
    }

    fn render_quote(&mut self, range: Range) {
        let Some(text) = self.s.text_slice(range) else {
            return;
        };
        // Callout 正文内的嵌套引用：保留 `[!TIP]` 原文（旧导出口径），仅普通引用
        // 才消隐未知 callout 标记。
        let blanked = if self.suppress_callouts {
            std::borrow::Cow::Borrowed(text.as_str())
        } else {
            blank_callout_marker(&text)
        };
        let inner_md = strip_quote_prefix(&blanked);
        // 懒续行（缺 `>` 前缀）在旧导出里只是段落文本，不开启新的块结构。
        let inner = if quote_has_lazy_block_line(&text) {
            format!("<p>{}</p>\n", self.text_escape(inner_md.trim()))
        } else {
            // 引用块内不识别 Callout（旧导出只有顶层 Callout 成立）。
            self.render_sub_with(&inner_md, false, true, true, false, false)
        };
        self.ensure_line_start();
        self.write("<blockquote>\n");
        self.write(&inner);
        self.write("</blockquote>\n");
    }

    fn render_callout(&mut self, kind: &BlockKind, range: Range) -> String {
        let (name, label, icon, color) = match kind {
            BlockKind::Admonition(ty) => (
                ty.name().to_string(),
                ty.label().to_string(),
                ty.icon().to_string(),
                ty.color(),
            ),
            BlockKind::Callout(c) => (c.name.clone(), c.label.clone(), c.icon.clone(), c.color),
            _ => return String::new(),
        };
        let Some(text) = self.s.text_slice(range) else {
            return String::new();
        };
        let blanked = blank_callout_marker(&text);
        let inner_md = strip_quote_prefix(&blanked);
        // 与引用块同一口径：懒续行不开启 Setext/表格等块结构。
        let inner = if quote_has_lazy_block_line(&text) {
            format!("<p>{}</p>\n", self.text_escape(inner_md.trim()))
        } else {
            // 仅内置 Admonition 内链接定义原样成文；自定义 Callout 与引用块一致按定义消费。
            let literal_defs = matches!(kind, BlockKind::Admonition(_));
            self.render_sub_with(&inner_md, false, true, true, literal_defs, false)
        };
        let rgb = format!("#{:02x}{:02x}{:02x}", color[0], color[1], color[2]);
        let title = if icon.is_empty() {
            self.text_escape(&label)
        } else {
            format!("{} {}", self.text_escape(&icon), self.text_escape(&label))
        };
        format!(
            "<div class=\"callout callout-{name}\" style=\"border-left:4px solid {rgb};\
             background:rgba({},{},{},0.10);padding:.5em .9em;border-radius:4px;margin:1em 0\">\n\
             <p class=\"callout-title\" style=\"color:{rgb};font-weight:600;\
             margin:0 0 .3em;font-size:.92em\">{title}</p>\n{inner}</div>\n",
            color[0], color[1], color[2]
        )
    }

    fn render_table(&mut self, id: BlockId, range: Range, wrap_list: bool) {
        let _ = range;
        let Some(table) = self.s.table(id) else {
            return;
        };
        let container = self.s.block_container(id);
        // 产品档沿用既有导出的 pulldown 序列化，并补回容器包裹（引用/列表项内表格
        // 在解析层是独立 Table 块，不能丢失容器语义）。
        let product = self.enrich();
        let quote_depth = if product { container.quote_depth } else { 0 };
        self.ensure_line_start();
        if wrap_list {
            self.write("<ul>\n<li>");
        }
        for _ in 0..quote_depth {
            self.write("<blockquote>\n");
        }
        if product {
            self.write("<table><thead><tr>");
            for (idx, cell) in table.header.iter().enumerate() {
                let attr = product_align_attr(&table.aligns, idx);
                let open = format!("<th{attr}>");
                self.write(&open);
                let html = self.render_table_cell(cell);
                self.write(&html);
                self.write("</th>");
            }
            self.write("</tr></thead><tbody>\n");
            for row in &table.rows {
                self.write("<tr>");
                for (idx, cell) in row.iter().enumerate() {
                    let attr = product_align_attr(&table.aligns, idx);
                    let open = format!("<td{attr}>");
                    self.write(&open);
                    let html = self.render_table_cell(cell);
                    self.write(&html);
                    self.write("</td>");
                }
                self.write("</tr>\n");
            }
            self.write("</tbody></table>\n");
        } else {
            self.write("<table>\n<thead>\n<tr>\n");
            for (idx, cell) in table.header.iter().enumerate() {
                let attr = align_attr(&table.aligns, idx);
                let open = format!("<th{attr}>");
                self.write(&open);
                let html = self.render_table_cell(cell);
                self.write(&html);
                self.write("</th>\n");
            }
            self.write("</tr>\n</thead>\n<tbody>\n");
            for row in &table.rows {
                self.write("<tr>\n");
                for (idx, cell) in row.iter().enumerate() {
                    let attr = align_attr(&table.aligns, idx);
                    let open = format!("<td{attr}>");
                    self.write(&open);
                    let html = self.render_table_cell(cell);
                    self.write(&html);
                    self.write("</td>\n");
                }
                self.write("</tr>\n");
            }
            self.write("</tbody>\n</table>\n");
        }
        for _ in 0..quote_depth {
            self.write("</blockquote>\n");
        }
        if wrap_list {
            self.write("</li>\n</ul>\n");
        }
    }

    fn render_table_cell(&mut self, cell: &crate::syntax::TableCell) -> String {
        let Some(text) = self.s.text_slice(cell.range) else {
            return String::new();
        };
        let prev = self.in_table_cell;
        self.in_table_cell = true;
        let html = self.render_region(&text, cell.range.start, &cell.inlines, true);
        self.in_table_cell = prev;
        html
    }

    /// 列表项连续段：按首行几何还原嵌套层级并成组渲染 `<ul>/<ol>`。
    fn render_list_run(&mut self, items: &[(BlockId, BlockKind, Range)]) {
        let mut infos: Vec<ItemInfo> = Vec::with_capacity(items.len());
        let mut prev_end: Option<usize> = None;
        for (id, kind, range) in items {
            let Some(text) = self.s.text_slice(*range) else {
                continue;
            };
            let Some(marker) = list_marker(&text) else {
                continue;
            };
            let task = match kind {
                BlockKind::ListItem { task, .. } => *task,
                _ => None,
            };
            let mut fragment = item_fragment(&text, &marker);
            if task.is_some() {
                fragment = strip_task_marker(&fragment);
            }
            let loose = fragment_is_loose(&fragment);
            let literal_setext = item_has_lazy_line(&text);
            let separated = prev_end
                .and_then(|p| self.s.text_slice(Range::new(p, range.start)))
                .is_some_and(|gap| gap.contains('\n'));
            prev_end = Some(range.end);
            let _ = id;
            infos.push(ItemInfo {
                marker,
                task,
                fragment,
                loose_internal: loose,
                separated,
                literal_setext,
            });
        }
        let roots = build_list_tree(&infos);
        for list in &roots {
            self.render_list(list);
        }
    }

    fn render_list(&mut self, list: &ListNode) {
        self.ensure_line_start();
        let open = if list.ordered {
            if list.start != 1 {
                format!("<ol start=\"{}\">\n", list.start)
            } else {
                "<ol>\n".to_string()
            }
        } else {
            "<ul>\n".to_string()
        };
        self.write(&open);
        for item in &list.items {
            self.write("<li>");
            let prev_tight = self.tight;
            self.tight = !list.loose;
            let mut content = self.render_sub_with(
                &item.fragment,
                !list.loose,
                false,
                true,
                true,
                item.literal_setext,
            );
            self.tight = prev_tight;
            if let Some(checked) = item.task {
                // 产品档沿用既有导出的 pulldown 属性序/自闭合/换行形态；
                // 一致性档保持 GFM 规范形态（属性序不同、无斜杠）。
                let (input, sep) = if self.enrich() {
                    (
                        if checked {
                            "<input disabled=\"\" type=\"checkbox\" checked=\"\"/>"
                        } else {
                            "<input disabled=\"\" type=\"checkbox\"/>"
                        },
                        "\n",
                    )
                } else {
                    (
                        if checked {
                            "<input checked=\"\" disabled=\"\" type=\"checkbox\">"
                        } else {
                            "<input disabled=\"\" type=\"checkbox\">"
                        },
                        " ",
                    )
                };
                if list.loose {
                    content = content.replacen("<p>", &format!("<p>{input}{sep}"), 1);
                } else {
                    content = format!("{input}{sep}{content}");
                }
            }
            self.write(&content);
            for child in &item.children {
                self.render_list(child);
            }
            self.write("</li>\n");
        }
        let close = if list.ordered { "</ol>\n" } else { "</ul>\n" };
        self.write(close);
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
        let mut source = String::with_capacity(self.inherited_defs.len() + md.len());
        source.push_str(&self.inherited_defs);
        source.push_str(md);
        let session = Session::open(&source);
        let mut r = Renderer::new(&session, self.opts, self.assets);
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

    /// 文末脚注区（逐字复刻产品结构）。
    fn footnotes_html(&mut self, defs: &HashMap<String, String>) -> String {
        let ids: Vec<String> = self.s.footnote_ids().to_vec();
        let mut items = String::new();
        for (idx, id) in ids.iter().enumerate() {
            let Some(body) = defs.get(id) else {
                continue;
            };
            let n = self.s.footnote_number(id).unwrap_or(idx + 1);
            let inner = self.render_sub(body, false, true);
            let inner = inner.trim_end_matches('\n');
            let back = format!("<a class=\"fnback\" href=\"#fnref-{n}\">↩</a>");
            let inner = match inner.rfind("</p>") {
                Some(pos) => format!("{} {back}{}", &inner[..pos], &inner[pos..]),
                None if inner.is_empty() => format!("<p>{back}</p>"),
                None => format!("<p>{inner} {back}</p>"),
            };
            let item = format!("<li id=\"fn-{n}\">{inner}</li>\n");
            items.push_str(&item);
        }
        if items.is_empty() {
            return String::new();
        }
        format!("<section class=\"footnotes\">\n<hr>\n<ol>\n{items}</ol>\n</section>\n")
    }

    // -------------------------------------------------------------------------
    // 行内渲染
    // -------------------------------------------------------------------------

    fn render_region(
        &mut self,
        text: &str,
        base: usize,
        nodes: &[InlineNode],
        at_line_start: bool,
    ) -> String {
        let mut out = String::with_capacity(text.len() + 16);
        let mut cursor = base;
        let end = base + text.len();
        let mut idx = 0usize;
        while idx < nodes.len() {
            let node = &nodes[idx];
            let (s, e) = (node.range.start, node.range.end);
            if s < cursor || e > end || s > e {
                idx += 1;
                continue;
            }
            let gap = &text[cursor - base..s - base];
            let gap_line_start = if cursor == base {
                at_line_start
            } else {
                text[..cursor - base].ends_with('\n')
            };
            out.push_str(&render_text_gap(
                gap,
                gap_line_start,
                false,
                true,
                !self.enrich(),
                self.enrich(),
            ));
            // 产品档：相邻删除线节点（`~~甲~~~~乙~~` 的 AST 会切成两节点）按旧
            // 导出的 pulldown 结果合并为一个 `<del>`，中间 2 个 `~` 作为字面文本。
            if self.enrich() && matches!(node.kind, InlineKind::Strikethrough) {
                let mut j = idx + 1;
                while j < nodes.len()
                    && matches!(nodes[j].kind, InlineKind::Strikethrough)
                    && nodes[j].range.start == nodes[j - 1].range.end
                    && nodes[j].range.end <= end
                {
                    j += 1;
                }
                if j > idx + 1 {
                    out.push_str("<del>");
                    for (k, part) in nodes[idx..j].iter().enumerate() {
                        if k > 0 {
                            // 两个相邻节点各消耗 2 个 `~`，合并后中间 4 连号原样保留。
                            out.push_str("~~~~");
                        }
                        let inner = self.render_region(
                            &text[part.content.start - base..part.content.end - base],
                            part.content.start,
                            &part.children,
                            false,
                        );
                        out.push_str(&inner);
                    }
                    out.push_str("</del>");
                    cursor = nodes[j - 1].range.end;
                    idx = j;
                    continue;
                }
            }
            out.push_str(&self.render_node(text, base, node));
            cursor = e;
            idx += 1;
        }
        let tail = &text[cursor - base..];
        let tail_line_start = if cursor == base {
            at_line_start
        } else {
            text[..cursor - base].ends_with('\n')
        };
        out.push_str(&render_text_gap(
            tail,
            tail_line_start,
            true,
            true,
            !self.enrich(),
            self.enrich(),
        ));
        out
    }

    fn render_node(&mut self, text: &str, base: usize, node: &InlineNode) -> String {
        let raw = &text[node.range.start - base..node.range.end - base];
        match &node.kind {
            InlineKind::Strong => self.wrap_children("strong", text, base, node, None),
            InlineKind::Emph => self.wrap_children("em", text, base, node, None),
            InlineKind::Strikethrough => {
                if self.opts.gfm {
                    self.wrap_children("del", text, base, node, None)
                } else {
                    self.wrap_children("del", text, base, node, Some("~~"))
                }
            }
            InlineKind::Highlight => {
                if self.opts.gfm {
                    self.wrap_children("mark", text, base, node, None)
                } else {
                    self.wrap_children("mark", text, base, node, Some("=="))
                }
            }
            InlineKind::Code => {
                let code = &text[node.content.start - base..node.content.end - base];
                let code = if self.in_table_cell {
                    code.replace("\\|", "|")
                } else {
                    code.to_string()
                };
                let code = normalize_code_span(&code);
                format!("<code>{}</code>", self.code_escape(&code))
            }
            InlineKind::Math => {
                let tex = &text[node.content.start - base..node.content.end - base];
                match self.assets.math(tex, false) {
                    Some(html) => format!("<span class=\"math-inline\">{html}</span>"),
                    None => format!("${}$", self.code_escape(tex)),
                }
            }
            InlineKind::Link => self.render_link(text, base, node),
            InlineKind::Image => self.render_image(text, base, node),
            InlineKind::FootnoteRef => self.render_footnote_ref(text, base, node, raw),
            InlineKind::Html { tag, attrs } => {
                if self.enrich() {
                    self.render_html_node(text, base, node, tag, attrs)
                } else {
                    let open = &text[node.range.start - base..node.content.start - base];
                    let close = &text[node.content.end - base..node.range.end - base];
                    let inner = self.render_region(
                        &text[node.content.start - base..node.content.end - base],
                        node.content.start,
                        &node.children,
                        false,
                    );
                    format!("{open}{inner}{close}")
                }
            }
            InlineKind::HtmlSelfClosed { tag, attrs } => {
                if self.enrich() {
                    self.render_html_self_closed(tag, attrs)
                } else {
                    raw.to_string()
                }
            }
            InlineKind::HtmlLiteral => {
                if self.enrich() {
                    escape_text_plain(raw)
                } else {
                    // 解析器对未闭合标签采用「吞到 EOF」策略；渲染时按行内文本重新扫描，
                    // 合法标签原样输出、非法 `<` 转义，并保留换行/尾随空白语义。
                    let at_ls =
                        node.range.start == base || text[..node.range.start - base].ends_with('\n');
                    let at_end = node.range.end == base + text.len();
                    render_text_gap(raw, at_ls, at_end, true, true, false)
                }
            }
        }
    }

    /// 强调/删除线/高亮的包裹：`literal` 为 Some 时输出源码标记（GFM 关闭的降级）。
    fn wrap_children(
        &mut self,
        tag: &str,
        text: &str,
        base: usize,
        node: &InlineNode,
        literal: Option<&str>,
    ) -> String {
        let inner = self.render_region(
            &text[node.content.start - base..node.content.end - base],
            node.content.start,
            &node.children,
            false,
        );
        match literal {
            Some(mark) => format!("{mark}{inner}{mark}"),
            None => format!("<{tag}>{inner}</{tag}>"),
        }
    }

    fn render_link(&mut self, text: &str, base: usize, node: &InlineNode) -> String {
        let content = &text[node.content.start - base..node.content.end - base];
        let visible = self.render_region(content, node.content.start, &node.children, false);
        let is_autolink = text[node.range.start - base..].starts_with('<');
        // 自动链接：可见文本取尖括号内原文（不处理反斜杠/实体），邮箱补 mailto:。
        if is_autolink {
            if let Some(inside) = self.s.text_slice(node.content) {
                let normalized = crate::normalize_link_url(&inside);
                let text_visible = self.text_escape(&inside);
                // 产品档危险 scheme 不产出 href，但保留链接文字/空 `<a>`（旧导出口径）。
                if self.enrich() && !crate::link_url_is_safe(&normalized) {
                    return format!("<a>{text_visible}</a>");
                }
                let href = escape_href(&normalized);
                return format!("<a href=\"{href}\">{text_visible}</a>");
            }
            return visible;
        }
        let bare = node.url == Some(node.range) && node.content == node.range;
        if bare && !self.opts.gfm {
            return visible;
        }
        let Some(url_range) = node.url else {
            return visible;
        };
        let Some(raw_url) = self.s.text_slice(url_range) else {
            return visible;
        };
        // 自动链接内部不处理反斜杠/实体；普通链接/图片目标需要反转义。
        let resolved = if is_autolink || bare {
            raw_url.clone()
        } else {
            unescape_markdown(&raw_url)
        };
        let href = if bare {
            escape_attr(&crate::normalize_link_url(&raw_url))
        } else {
            escape_href(&resolved)
        };
        // 产品档按安全白名单过滤 href；一致性档遵循参考实现（不按 scheme 过滤，
        // 以便 `ftp://` 等 GFM 自动链接与 CommonMark 自动链接正确成链）。
        if self.enrich() && !crate::link_url_is_safe(&resolved) {
            // 显式链接剥 href 但保留 `<a>` 外壳（旧导出成品 HTML 的形态）；
            // 裸链接本身是文字，直接降级为文本。
            return if bare {
                visible
            } else {
                format!("<a>{visible}</a>")
            };
        }
        let mut out = format!("<a href=\"{href}\"");
        if let Some(title) = node.title {
            if let Some(t) = self.s.text_slice(title) {
                let t = escape_attr(&unescape_markdown(&t));
                let _ = write!(out, " title=\"{t}\"");
            }
        }
        out.push('>');
        out.push_str(&visible);
        out.push_str("</a>");
        out
    }

    fn render_image(&mut self, text: &str, base: usize, node: &InlineNode) -> String {
        let Some(url_range) = node.url else {
            return String::new();
        };
        let Some(raw_url) = self.s.text_slice(url_range) else {
            return String::new();
        };
        let resolved = unescape_markdown(&raw_url);
        // 产品档沿用旧导出：图片目标不做百分号编码（CJK/空格路径原样保留，
        // 由后续 localize_images 决定内嵌或降级）。
        let src = if self.enrich() {
            escape_attr(&resolved)
        } else {
            escape_href(&resolved)
        };
        let alt_src = &text[node.content.start - base..node.content.end - base];
        let alt_nodes = crate::syntax::parse_inline_fragment(alt_src);
        let alt = plain_region(alt_src, 0, &alt_nodes);
        let alt = escape_attr(&alt);
        let mut out = format!("<img src=\"{src}\" alt=\"{alt}\"");
        if let Some(title) = node.title {
            if let Some(t) = self.s.text_slice(title) {
                let t = escape_attr(&unescape_markdown(&t));
                let _ = write!(out, " title=\"{t}\"");
            }
        }
        out.push_str(" />");
        out
    }

    fn render_footnote_ref(
        &mut self,
        text: &str,
        base: usize,
        node: &InlineNode,
        raw: &str,
    ) -> String {
        let id = &text[node.content.start - base..node.content.end - base];
        // 查根文档继承表：容器子 Session 内既无定义也无编号。
        let (Some(&n), true) = (self.fn_numbers.get(id), self.fn_defs.contains(id)) else {
            return self.text_escape(raw);
        };
        let k = self.fn_occ.entry(id.to_string()).or_insert(0);
        *k += 1;
        let anchor = if *k == 1 {
            format!("fnref-{n}")
        } else {
            format!("fnref-{n}-{k}")
        };
        format!("<sup class=\"fnref\"><a href=\"#fn-{n}\" id=\"{anchor}\">[{n}]</a></sup>")
    }

    fn render_html_node(
        &mut self,
        text: &str,
        base: usize,
        node: &InlineNode,
        tag: &HtmlTag,
        attrs: &crate::HtmlAttrs,
    ) -> String {
        let name = tag.to_str();
        if crate::should_strip_html(name) {
            return String::new();
        }
        let inner = self.render_region(
            &text[node.content.start - base..node.content.end - base],
            node.content.start,
            &node.children,
            false,
        );
        let attr_str = format_html_attrs(attrs);
        if attr_str.is_empty() {
            format!("<{name}>{inner}</{name}>")
        } else {
            format!("<{name} {attr_str}>{inner}</{name}>")
        }
    }

    fn render_html_self_closed(&self, tag: &HtmlTag, attrs: &crate::HtmlAttrs) -> String {
        match tag {
            HtmlTag::Br => "<br>".to_string(),
            HtmlTag::Img => {
                let src = attrs.src.as_deref().unwrap_or("");
                let alt = attrs.alt.as_deref().unwrap_or("");
                if attrs.remote_src.is_some() {
                    return format!(
                        "<img alt=\"{}\"> <!-- veil blocked remote -->",
                        escape_attr(alt)
                    );
                }
                if src.is_empty() {
                    return format!(
                        "<img alt=\"{}\"> <!-- veil image unavailable -->",
                        escape_attr(alt)
                    );
                }
                let mut img = format!("<img src=\"{}\"", escape_attr(src));
                if !alt.is_empty() {
                    let _ = write!(img, " alt=\"{}\"", escape_attr(alt));
                }
                if let Some(width) = attrs.width {
                    let _ = write!(img, " width=\"{width}\"");
                }
                if let Some(height) = attrs.height {
                    let _ = write!(img, " height=\"{height}\"");
                }
                img.push('>');
                img
            }
            _ => String::new(),
        }
    }
}

// =============================================================================
// 列表几何与树
// =============================================================================

struct ListMarker {
    /// 首行缩进列数。
    indent: usize,
    /// 内容起始列数（用于续行去缩进与嵌套判定）。
    content_col: usize,
    /// 内容起始字节偏移（首行内）。
    content_byte: usize,
    ordered: bool,
    marker: u8,
    start: u64,
}

struct ItemInfo {
    marker: ListMarker,
    task: Option<bool>,
    fragment: String,
    loose_internal: bool,
    separated: bool,
    literal_setext: bool,
}

struct ListNode {
    ordered: bool,
    start: u64,
    loose: bool,
    items: Vec<ListItemNode>,
}

struct ListItemNode {
    task: Option<bool>,
    fragment: String,
    children: Vec<ListNode>,
    literal_setext: bool,
}

/// 首行列表标记几何（tab 按 4 列制表位展开）。
fn list_marker(line: &str) -> Option<ListMarker> {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    while i < b.len() {
        match b[i] {
            b' ' => {
                indent += 1;
                i += 1;
            }
            b'\t' => {
                indent += 4 - (indent % 4);
                i += 1;
            }
            _ => break,
        }
    }
    let (ordered, marker, marker_len, start_digits) = if b.get(i).is_some_and(u8::is_ascii_digit) {
        let ds = i;
        while i < b.len() && b[i].is_ascii_digit() && i - ds < 9 {
            i += 1;
        }
        let digits = &line[ds..i];
        let marker = match b.get(i)? {
            b'.' => b'.',
            b')' => b')',
            _ => return None,
        };
        i += 1;
        (true, marker, i - ds, Some(digits))
    } else {
        let marker = match b.get(i)? {
            b'-' => b'-',
            b'*' => b'*',
            b'+' => b'+',
            _ => return None,
        };
        i += 1;
        (false, marker, 1usize, None)
    };
    let start = match start_digits {
        Some(d) => d.parse::<u64>().ok()?,
        None => 1,
    };
    let mut spaces = 0usize;
    while i < b.len() {
        match b[i] {
            b' ' => {
                spaces += 1;
                i += 1;
            }
            b'\t' => {
                spaces += 4 - ((indent + marker_len + spaces) % 4);
                i += 1;
            }
            _ => break,
        }
    }
    if i < b.len() && spaces == 0 && !matches!(b[i], b'\r' | b'\n') {
        return None;
    }
    let blank = line[i..].trim().is_empty();
    let content_col = if blank || spaces >= 5 {
        indent + marker_len + 1
    } else {
        indent + marker_len + spaces
    };
    Some(ListMarker {
        indent,
        content_col,
        content_byte: i,
        ordered,
        marker,
        start,
    })
}

/// 列表项内容（首行从 content_byte 起；续行剥至多 content_col 列缩进）。
fn item_fragment(text: &str, m: &ListMarker) -> String {
    let mut out = String::with_capacity(text.len());
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        if idx == 0 {
            out.push_str(&line[m.content_byte.min(line.len())..]);
        } else {
            out.push_str(strip_columns(line, m.content_col));
        }
    }
    out
}

/// 剥除行首至多 `cols` 列缩进（tab 按 4 列展开；遇非空白即停）。
fn strip_columns(line: &str, cols: usize) -> &str {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut col = 0usize;
    while i < b.len() && col < cols {
        match b[i] {
            b' ' => {
                col += 1;
                i += 1;
            }
            b'\t' => {
                col += 4 - (col % 4);
                i += 1;
            }
            _ => break,
        }
    }
    &line[i..]
}

/// 列表项是否含懒续行（首行之后存在顶格非空行）：这类行在旧导出中只是段落
/// 文本，不开启 Setext 标题等块结构。
fn item_has_lazy_line(text: &str) -> bool {
    text.split_inclusive('\n').skip(1).any(|line| {
        let t = line.trim_end_matches(['\r', '\n']);
        !t.trim().is_empty() && !t.starts_with([' ', '\t'])
    })
}

/// 剥除 GFM 任务框前缀 `[x] `/`[ ] `（含紧随一个空格）。
fn strip_task_marker(fragment: &str) -> String {
    if let Some(rest) = fragment
        .strip_prefix("[x] ")
        .or_else(|| fragment.strip_prefix("[X] "))
        .or_else(|| fragment.strip_prefix("[ ] "))
    {
        rest.to_string()
    } else {
        fragment.to_string()
    }
}

/// 片段是否为「松」内容：项内两个块级元素之间出现空白行（代码块内部的空行不算）。
fn fragment_is_loose(md: &str) -> bool {
    let s = Session::open(md);
    let blocks = s.blocks();
    for pair in blocks.windows(2) {
        let gap = Range::new(pair[0].2.end, pair[1].2.start);
        if s.text_slice(gap).is_some_and(|g| g.contains('\n')) {
            return true;
        }
    }
    false
}

fn build_list_tree(infos: &[ItemInfo]) -> Vec<ListNode> {
    struct ArenaItem {
        info: usize,
        children: Vec<usize>, // 子列表 id
    }
    struct ArenaList {
        ordered: bool,
        marker: u8,
        start: u64,
        items: Vec<usize>,
        loose: bool,
    }
    let mut lists: Vec<ArenaList> = Vec::new();
    let mut items: Vec<ArenaItem> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    // (content_col, item_id, list_id)
    let mut stack: Vec<(usize, usize, usize)> = Vec::new();

    for (idx, info) in infos.iter().enumerate() {
        let indent = info.marker.indent;
        while let Some(&(cc, _, _)) = stack.last() {
            if indent < cc {
                stack.pop();
            } else {
                break;
            }
        }
        let parent = stack.last().map(|&(_, item, _)| item);
        let parent_list = stack.last().map(|&(_, _, lid)| lid);
        // 目标列表：根层或父项下的最后一个同类列表。
        let target = match parent {
            None => roots
                .iter()
                .rev()
                .find(|&&lid| {
                    let l = &lists[lid];
                    l.ordered == info.marker.ordered && l.marker == info.marker.marker
                })
                .copied(),
            Some(pid) => items[pid]
                .children
                .iter()
                .rev()
                .find(|&&lid| {
                    let l = &lists[lid];
                    l.ordered == info.marker.ordered && l.marker == info.marker.marker
                })
                .copied(),
        };
        let list_id = match target {
            Some(lid) => lid,
            None => {
                let lid = lists.len();
                let l = ArenaList {
                    ordered: info.marker.ordered,
                    marker: info.marker.marker,
                    start: info.marker.start,
                    items: Vec::new(),
                    loose: false,
                };
                lists.push(l);
                match parent {
                    None => roots.push(lid),
                    Some(pid) => items[pid].children.push(lid),
                }
                // 父项内容与首个嵌套项之间有空行：外层列表变松（项内空行规则）。
                if info.separated {
                    if let Some(pl) = parent_list {
                        lists[pl].loose = true;
                    }
                }
                lid
            }
        };
        let item_id = items.len();
        items.push(ArenaItem {
            info: idx,
            children: Vec::new(),
        });
        let is_first = lists[list_id].items.is_empty();
        lists[list_id].items.push(item_id);
        if info.loose_internal || (!is_first && info.separated) {
            lists[list_id].loose = true;
        }
        stack.push((info.marker.content_col, item_id, list_id));
    }

    fn build(lid: usize, lists: &[ArenaList], items: &[ArenaItem], infos: &[ItemInfo]) -> ListNode {
        let l = &lists[lid];
        let items_out = l
            .items
            .iter()
            .map(|&iid| {
                let it = &items[iid];
                let info = &infos[it.info];
                ListItemNode {
                    task: info.task,
                    fragment: info.fragment.clone(),
                    children: it
                        .children
                        .iter()
                        .map(|&c| build(c, lists, items, infos))
                        .collect(),
                    literal_setext: info.literal_setext,
                }
            })
            .collect();
        ListNode {
            ordered: l.ordered,
            start: l.start,
            loose: l.loose,
            items: items_out,
        }
    }

    roots
        .iter()
        .map(|&lid| build(lid, &lists, &items, infos))
        .collect()
}

// =============================================================================
// 块级辅助
// =============================================================================

fn heading_level(kind: &BlockKind) -> Option<u8> {
    match kind {
        BlockKind::AtxHeading(level) | BlockKind::SetextHeading(level) => Some(*level),
        _ => None,
    }
}

/// 标题内容区间（块内字节偏移 + 内容切片），与产品导出口径逐条对应。
fn heading_content<'a>(kind: &BlockKind, text: &'a str) -> (usize, &'a str) {
    match kind {
        BlockKind::AtxHeading(_) => {
            let line = text.split('\n').next().unwrap_or("");
            let (cs, ce) = atx_content_span(line);
            (cs, &line[cs..ce])
        }
        BlockKind::SetextHeading(_) => {
            let end = text.trim_end_matches('\n').rfind('\n').unwrap_or(0);
            (0, &text[..end])
        }
        _ => (0, text),
    }
}

fn atx_content_span(line: &str) -> (usize, usize) {
    let t = line.trim_start();
    let indent = line.len() - t.len();
    let hashes = t.bytes().take_while(|&b| b == b'#').count();
    let mut cs = (indent + hashes).min(line.len());
    if matches!(line.as_bytes().get(cs), Some(b' ') | Some(b'\t')) {
        cs += 1;
    }
    let mut ce = line.trim_end().len();
    let hashed_end = line[..ce].trim_end_matches('#').len();
    if hashed_end < ce
        && (hashed_end == cs
            || (hashed_end > 0
                && matches!(
                    line.as_bytes().get(hashed_end - 1),
                    Some(b' ') | Some(b'\t')
                )))
    {
        ce = line[..hashed_end].trim_end().len();
    }
    (cs, ce.max(cs))
}

/// 产品档表格对齐：沿用既有导出的 `style="text-align: …"`（含 left）。
fn product_align_attr(aligns: &[CellAlign], idx: usize) -> String {
    match aligns.get(idx) {
        Some(CellAlign::Left) => " style=\"text-align: left\"".to_string(),
        Some(CellAlign::Center) => " style=\"text-align: center\"".to_string(),
        Some(CellAlign::Right) => " style=\"text-align: right\"".to_string(),
        _ => String::new(),
    }
}

fn align_attr(aligns: &[CellAlign], idx: usize) -> String {
    match aligns.get(idx) {
        Some(CellAlign::Center) => " align=\"center\"".to_string(),
        Some(CellAlign::Right) => " align=\"right\"".to_string(),
        _ => String::new(),
    }
}

/// 解析围栏开标记行：返回 (缩进列数, 围栏字符, 围栏长度)。非围栏返回 None。
fn parse_fence_open(line: &str) -> Option<(usize, u8, usize)> {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    while i < b.len() && matches!(b[i], b' ' | b'\t') {
        indent += if b[i] == b'\t' { 4 - (indent % 4) } else { 1 };
        i += 1;
    }
    if indent > 3 {
        return None;
    }
    let ch = *b.get(i)?;
    if ch != b'`' && ch != b'~' {
        return None;
    }
    let start = i;
    while i < b.len() && b[i] == ch {
        i += 1;
    }
    let len = i - start;
    (len >= 3).then_some((indent, ch, len))
}

/// 围栏闭标记行：缩进 ≤3、同字符 run ≥ 开标记长度、其后仅空白。
fn is_closing_fence(line: &str, ch: u8, len: usize) -> bool {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    while i < b.len() && matches!(b[i], b' ' | b'\t') {
        indent += if b[i] == b'\t' { 4 - (indent % 4) } else { 1 };
        i += 1;
    }
    if indent > 3 {
        return false;
    }
    let start = i;
    while i < b.len() && b[i] == ch {
        i += 1;
    }
    if i - start < len {
        return false;
    }
    line[i..].trim().is_empty()
}

/// 剥除容器前缀（引用 `>` 层 + 列表项内容缩进）。
fn strip_container_line(line: &str, quote_depth: u8, list_indent: u8) -> String {
    let mut s = line;
    for _ in 0..quote_depth {
        let b = s.as_bytes();
        let mut j = 0usize;
        while j < b.len() && matches!(b[j], b' ' | b'\t') {
            j += 1;
        }
        if b.get(j) != Some(&b'>') {
            break;
        }
        s = &s[j + 1..];
        if s.starts_with([' ', '\t']) {
            s = &s[1..];
        }
    }
    strip_columns(s, list_indent as usize).to_string()
}

/// 缩进代码块：逐行剥除 4 列缩进（tab 按 4 列展开），保留行尾换行。
fn dedent_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b, true),
            None => (line, false),
        };
        out.push_str(strip_columns(body, 4));
        if nl {
            out.push('\n');
        }
    }
    out
}

/// 引用块首行 `[!NAME]` 标记区间（与 core/预览同一识别口径）。
fn callout_marker_span(text: &str) -> Option<(usize, usize)> {
    let line = text.split_inclusive('\n').next()?;
    let b = line.as_bytes();
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    if b.get(indent) != Some(&b'>') {
        return None;
    }
    let mut i = indent + 1;
    while matches!(b.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    if b.get(i) != Some(&b'[') || b.get(i + 1) != Some(&b'!') {
        return None;
    }
    let close = line[i..].find(']')? + i;
    Some((i, close + 1))
}

fn blank_callout_marker(text: &str) -> std::borrow::Cow<'_, str> {
    match callout_marker_span(text) {
        Some((s, e)) => {
            let mut out = String::with_capacity(text.len());
            out.push_str(&text[..s]);
            out.push_str(&" ".repeat(e - s));
            out.push_str(&text[e..]);
            std::borrow::Cow::Owned(out)
        }
        None => std::borrow::Cow::Borrowed(text),
    }
}

/// 把每行行首的引用标记 `>` 替换为等长空格（保留行内节点绝对偏移）。
fn blank_quote_markers(text: &str) -> std::borrow::Cow<'_, str> {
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
    out.map_or(std::borrow::Cow::Borrowed(text), std::borrow::Cow::Owned)
}

/// 剥掉引用块一行行首的 `>`（只剥一层），保留懒续行原文。
fn strip_quote_prefix(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let b = line.as_bytes();
        let mut j = 0usize;
        while j < b.len() && matches!(b[j], b' ' | b'\t') {
            j += 1;
        }
        if j < b.len() && b[j] == b'>' {
            let mut rest = &line[j + 1..];
            if rest.starts_with(' ') {
                rest = &rest[1..];
            }
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// 引用/callout 的懒续行里是否出现会被误判为块结构的内容（Setext 下划线或表格行）。
/// 只有这类行才需要整段按段落输出；普通懒续行交子渲染即可（缩进代码不能打断段落）。
fn quote_has_lazy_block_line(text: &str) -> bool {
    text.split_inclusive('\n').skip(1).any(|line| {
        let t = line.trim_start_matches([' ', '\t']);
        let t = t.trim_end_matches(['\r', '\n']);
        !t.is_empty()
            && !t.starts_with('>')
            && (t.starts_with("===") || t.starts_with("---") || t.contains('|'))
    })
}

// =============================================================================
// 文本转义与实体解码
// =============================================================================

/// HTML 正文文本转义：`&` `<` `>` `"`（与 cmark 一致，不转义 `'`）。
fn escape_text(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            _ => out.push(c),
        }
    }
    out
}

/// 代码/数学等原文转义：不做实体解码，仅转义四个 HTML 特殊字符。
fn escape_text_raw(s: &str) -> String {
    escape_text(s)
}

/// 属性值转义：额外的 `'` → `&#39;`（与 pulldown `escape_html` 一致）。
fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(c),
        }
    }
    out
}

/// 行内 HTML 属性值转义：已是完整字符引用（`&amp;` / `&#38;` / `&#x26;`）
/// 的 `&` 保持原样，避免 `A &amp; B` 被二次转义成 `A &amp;amp; B`。
/// 仅产品档的行内 HTML 重序列化使用；Markdown 链接/图片仍走 [`escape_attr`]。
fn escape_attr_entities(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find(['&', '"', '<', '>']) {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let c = tail.chars().next().unwrap_or('&');
        match c {
            '&' => {
                if let Some(len) = entity_ref_len(tail) {
                    out.push_str(&tail[..len]);
                    rest = &tail[len..];
                    continue;
                }
                out.push_str("&amp;");
            }
            '"' => out.push_str("&quot;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => {}
        }
        rest = &tail[c.len_utf8()..];
    }
    out.push_str(rest);
    out
}

/// `s`（以 `&` 开头）为完整字符引用时返回其字节长度：`&name;` / `&#123;` /
/// `&#x1F;`。非法/未闭合返回 None。
fn entity_ref_len(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() != Some(&b'&') {
        return None;
    }
    let mut i = 1usize;
    if b.get(i) == Some(&b'#') {
        i += 1;
        let hex = matches!(b.get(i), Some(b'x' | b'X'));
        if hex {
            i += 1;
        }
        let start = i;
        while i < b.len()
            && if hex {
                b[i].is_ascii_hexdigit()
            } else {
                b[i].is_ascii_digit()
            }
        {
            i += 1;
        }
        if i == start || i - start > 8 {
            return None;
        }
    } else {
        if !b.get(i).is_some_and(|c| c.is_ascii_alphabetic()) {
            return None;
        }
        i += 1;
        while i < b.len() && b[i].is_ascii_alphanumeric() && i < 32 {
            i += 1;
        }
    }
    (b.get(i) == Some(&b';')).then_some(i + 1)
}

/// href 转义：百分号编码 + `&`/`'` 实体（与 pulldown `escape_href` 一致）。
fn escape_href(url: &str) -> String {
    let mut out = String::with_capacity(url.len());
    for &b in url.as_bytes() {
        if b >= 0x80 || !href_safe(b) {
            match b {
                b'&' => out.push_str("&amp;"),
                b'\'' => out.push_str("&#x27;"),
                _ => {
                    let _ = write!(out, "%{b:02X}");
                }
            }
        } else {
            out.push(b as char);
        }
    }
    out
}

/// pulldown `HREF_SAFE` 的可打印 ASCII 子集（其余一律百分号编码）。
fn href_safe(c: u8) -> bool {
    if !(0x21..=0x7e).contains(&c) {
        return false;
    }
    !matches!(
        c,
        b'"' | b'&' | b'\'' | b'<' | b'>' | b'[' | b'\\' | b']' | b'`' | b'{' | b'|' | b'}'
    )
}

/// 行内文本空隙渲染：实体解码、反斜杠反转义、HTML 转义、行尾硬/软换行。
fn render_text_gap(
    text: &str,
    at_line_start: bool,
    at_region_end: bool,
    raw_html: bool,
    escape_quotes: bool,
    sanitize_raw: bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let segments: Vec<&str> = text.split_inclusive('\n').collect();
    let last = segments.len().saturating_sub(1);
    for (idx, seg) in segments.iter().enumerate() {
        let has_nl = seg.ends_with('\n');
        let content = if has_nl {
            // CRLF 与 LF 等价：行尾 `\r` 不进入正文。
            seg[..seg.len() - 1]
                .strip_suffix('\r')
                .unwrap_or(&seg[..seg.len() - 1])
        } else {
            *seg
        };
        let strip_leading = idx > 0 || at_line_start;
        let mut content = if strip_leading {
            content.trim_start_matches([' ', '\t'])
        } else {
            content
        };
        // 仅行尾换行或区域末尾剥除尾随空白；行中紧邻行内节点前的空格必须保留。
        if has_nl || at_region_end {
            content = content.trim_end_matches([' ', '\t']);
        }
        let is_region_final = has_nl && idx == last && at_region_end;
        if has_nl && !is_region_final {
            // 行内换行：判定硬/软换行
            let bs = content.bytes().rev().take_while(|&b| b == b'\\').count();
            let (body, hard) = if bs % 2 == 1 {
                (&content[..content.len() - 1], true)
            } else {
                // 2+ 尾随空格在 trim 前已被移除，需回看原始行尾
                let raw = &seg[..seg.len() - 1];
                let spaces = raw.len() - raw.trim_end_matches([' ', '\t']).len();
                (content, spaces >= 2)
            };
            out.push_str(&render_text_segment(
                body,
                raw_html,
                escape_quotes,
                sanitize_raw,
            ));
            out.push_str(if hard { "<br />\n" } else { "\n" });
        } else {
            // 区域末尾：不产生换行/硬换行
            out.push_str(&render_text_segment(
                content,
                raw_html,
                escape_quotes,
                sanitize_raw,
            ));
        }
    }
    out
}

/// 单行（无换行）文本段渲染：反斜杠反转义 + 实体解码 + HTML 转义；
/// 纯一致性档额外识别合法行内 raw HTML（CommonMark §6.6），原样输出。
fn render_text_segment(s: &str, raw_html: bool, escape_quotes: bool, sanitize_raw: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'<' if raw_html => {
                if let Some(len) = scan_inline_html(&s[i..]) {
                    let raw = &s[i..i + len];
                    if !sanitize_raw {
                        out.push_str(raw);
                        i += len;
                        continue;
                    }
                    if let Some(name) = inline_raw_tag_name(raw) {
                        if crate::should_strip_html(&name) {
                            // 行内危险标签按可见文本转义（不用裸标签，也不吞正文）。
                            out.push_str("&lt;");
                            i += 1;
                            continue;
                        }
                        // 未知标签：仅保留无属性的裸标签（安全默认），带属性/事件
                        // 属性的未知标签转义为可见文本。
                        if !is_plain_inline_tag(raw) {
                            out.push_str("&lt;");
                            i += 1;
                            continue;
                        }
                    }
                    out.push_str(raw);
                    i += len;
                } else {
                    out.push_str("&lt;");
                    i += 1;
                }
            }
            b'\\' => {
                if let Some(&next) = b.get(i + 1) {
                    if is_ascii_punct(next) {
                        push_escaped(&mut out, next as char, escape_quotes);
                        i += 2;
                        continue;
                    }
                }
                out.push('\\');
                i += 1;
            }
            b'&' => {
                if let Some(len) = push_entity_escaped(&s[i..], &mut out, escape_quotes) {
                    i += len;
                } else {
                    out.push_str("&amp;");
                    i += 1;
                }
            }
            _ => {
                let ch = s[i..].chars().next().unwrap_or('&');
                push_escaped(&mut out, ch, escape_quotes);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// 解码实体后按正文文本上下文转义写入（如 `&amp;` → `&amp;`、`&quot;` → `&quot;`）。
fn push_entity_escaped(rest: &str, out: &mut String, escape_quotes: bool) -> Option<usize> {
    let mut tmp = String::new();
    let len = push_entity(rest, &mut tmp)?;
    for c in tmp.chars() {
        push_escaped(out, c, escape_quotes);
    }
    Some(len)
}

fn push_escaped(out: &mut String, c: char, escape_quotes: bool) {
    match c {
        '&' => out.push_str("&amp;"),
        '<' => out.push_str("&lt;"),
        '>' => out.push_str("&gt;"),
        '"' if escape_quotes => out.push_str("&quot;"),
        _ => out.push(c),
    }
}

/// 文本上下文转义：仅 `&<>`（旧导出 pulldown 口径，不转义引号）。
fn escape_text_plain(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            _ => out.push(c),
        }
    }
    out
}

/// 行内原始标签名（小写）；注释/声明返回 None。
fn inline_raw_tag_name(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix('<')?;
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let len = tag_head_len(rest)?;
    Some(rest[..len].to_ascii_lowercase())
}

/// 未知标签是否可安全原样保留：只有裸标签（无属性），允许 `</x>` 与 `<x/>`。
fn is_plain_inline_tag(raw: &str) -> bool {
    let Some(rest) = raw.strip_prefix('<') else {
        return false;
    };
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let Some(len) = tag_head_len(rest) else {
        return false;
    };
    let tail = rest[len..].trim();
    tail.is_empty() || tail == ">" || tail == "/>"
}

fn is_ascii_punct(c: u8) -> bool {
    c.is_ascii_punctuation()
}

/// 识别一段行内 raw HTML（CommonMark §6.6）：注释 / PI / 声明 / CDATA / 开闭标签。
/// 返回消费字节数；非法返回 None（调用方转义 `<`）。
fn scan_inline_html(s: &str) -> Option<usize> {
    let b = s.as_bytes();
    if b.first() != Some(&b'<') {
        return None;
    }
    if let Some(rest) = s.strip_prefix("<!--") {
        // HTML5 空注释 `<!-->` / `<!--->` 立即结束
        if rest.starts_with('>') {
            return Some(5);
        }
        if rest.starts_with("->") {
            return Some(6);
        }
        return s.find("-->").map(|p| p + 3);
    }
    if s.starts_with("<![CDATA[") {
        return s.find("]]>").map(|p| p + 3);
    }
    if s.starts_with("<?") {
        return s.find("?>").map(|p| p + 2);
    }
    if s.starts_with("<!") {
        if !b.get(2).is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        return s.find('>').map(|p| p + 1);
    }
    if s.starts_with("</") {
        let mut i = 2usize;
        if !b.get(i).is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        i += 1;
        while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
            i += 1;
        }
        while i < b.len() && is_html_ws(b[i]) {
            i += 1;
        }
        return (b.get(i) == Some(&b'>')).then_some(i + 1);
    }
    // 开标签：< 标签名 属性* 可选空白 可选 / >
    let mut i = 1usize;
    if !b.get(i).is_some_and(u8::is_ascii_alphabetic) {
        return None;
    }
    i += 1;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
        i += 1;
    }
    loop {
        while i < b.len() && is_html_ws(b[i]) {
            i += 1;
        }
        match b.get(i) {
            Some(b'>') => return Some(i + 1),
            Some(b'/') => {
                return (b.get(i + 1) == Some(&b'>')).then_some(i + 2);
            }
            Some(_) => {}
            None => return None,
        }
        // 属性名前必须有空白：上一层循环已消费空白，这里 i 必须紧接属性名；
        // 若上一轮未消费空白（例如紧贴标签名），则非法。
        if i > 0 && !is_html_ws(b[i - 1]) {
            return None;
        }
        if !(b[i].is_ascii_alphabetic() || matches!(b[i], b'_' | b':')) {
            return None;
        }
        i += 1;
        while i < b.len()
            && (b[i].is_ascii_alphanumeric() || matches!(b[i], b'_' | b'.' | b':' | b'-'))
        {
            i += 1;
        }
        let save = i;
        while i < b.len() && is_html_ws(b[i]) {
            i += 1;
        }
        if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && is_html_ws(b[i]) {
                i += 1;
            }
            match b.get(i) {
                Some(b'"') | Some(b'\'') => {
                    let q = b[i];
                    i += 1;
                    while i < b.len() && b[i] != q {
                        i += 1;
                    }
                    if i >= b.len() {
                        return None;
                    }
                    i += 1;
                }
                Some(_) => {
                    let vs = i;
                    while i < b.len()
                        && !matches!(
                            b[i],
                            b' ' | b'\t' | b'\n' | b'\r' | b'"' | b'\'' | b'=' | b'<' | b'>' | b'`'
                        )
                    {
                        i += 1;
                    }
                    if i == vs {
                        return None;
                    }
                }
                None => return None,
            }
        } else {
            i = save;
        }
    }
}

fn is_html_ws(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\n' | b'\r')
}

/// 解码 `rest`（以 `&` 开头）的实体并写入 `out`，返回消费字节数；未识别返回 None。
fn push_entity(rest: &str, out: &mut String) -> Option<usize> {
    let b = rest.as_bytes();
    if b.first() != Some(&b'&') {
        return None;
    }
    if b.get(1) == Some(&b'#') {
        let mut i = 2usize;
        let hex = matches!(b.get(i), Some(b'x' | b'X'));
        if hex {
            i += 1;
        }
        let start = i;
        let max = if hex { 6 } else { 7 };
        while i < b.len()
            && i - start < max
            && if hex {
                b[i].is_ascii_hexdigit()
            } else {
                b[i].is_ascii_digit()
            }
        {
            i += 1;
        }
        if i == start || b.get(i) != Some(&b';') {
            return None;
        }
        let digits = &rest[start..i];
        let value = if hex {
            u32::from_str_radix(digits, 16).ok()?
        } else {
            digits.parse::<u32>().ok()?
        };
        let ch = if value == 0 || value > 0x10_FFFF || (0xD800..=0xDFFF).contains(&value) {
            '\u{FFFD}'
        } else {
            char::from_u32(value)?
        };
        out.push(ch);
        Some(i + 1)
    } else {
        let start = 1usize;
        if !b.get(start).is_some_and(u8::is_ascii_alphabetic) {
            return None;
        }
        let mut i = start;
        while i < b.len() && b[i].is_ascii_alphanumeric() && i - start < 32 {
            i += 1;
        }
        if b.get(i) != Some(&b';') {
            return None;
        }
        let rep = entities::get(&b[start..i])?;
        out.push_str(rep);
        Some(i + 1)
    }
}

/// 反转义 Markdown 目标/标题：反斜杠转义 + 实体解码（不转义 HTML）。
fn unescape_markdown(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0usize;
    while i < b.len() {
        match b[i] {
            b'\\' if i + 1 < b.len() && is_ascii_punct(b[i + 1]) => {
                out.push(b[i + 1] as char);
                i += 2;
            }
            b'&' => {
                if let Some(len) = push_entity(&s[i..], &mut out) {
                    i += len;
                } else {
                    out.push('&');
                    i += 1;
                }
            }
            _ => {
                let ch = s[i..].chars().next().unwrap_or('&');
                out.push(ch);
                i += ch.len_utf8();
            }
        }
    }
    out
}

/// 代码段内容归一（CommonMark）：内部换行→空格；两侧各一个空格且非全空格时各去一个。
fn normalize_code_span(code: &str) -> String {
    let replaced: String = code
        .chars()
        .map(|c| if c == '\n' { ' ' } else { c })
        .collect();
    let all_space = replaced.chars().all(|c| c == ' ');
    if !all_space && replaced.starts_with(' ') && replaced.ends_with(' ') && replaced.len() >= 2 {
        replaced[1..replaced.len() - 1].to_string()
    } else {
        replaced
    }
}

/// 行内可见纯文本（供 alt 与 `plain_text_fragment`）：不加 HTML 转义，换行变空格。
fn plain_region(text: &str, base: usize, nodes: &[InlineNode]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = base;
    let end = base + text.len();
    for node in nodes {
        if node.range.start < cursor || node.range.end > end || node.range.end < node.range.start {
            continue;
        }
        out.push_str(&plain_gap(&text[cursor - base..node.range.start - base]));
        out.push_str(&plain_node(text, base, node));
        cursor = node.range.end;
    }
    out.push_str(&plain_gap(&text[cursor - base..]));
    out
}

fn plain_gap(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut at_line_start = true;
    while i < b.len() {
        match b[i] {
            b'\\' if i + 1 < b.len() && is_ascii_punct(b[i + 1]) => {
                out.push(b[i + 1] as char);
                i += 2;
                at_line_start = false;
            }
            b'&' => {
                if let Some(len) = push_entity(&s[i..], &mut out) {
                    i += len;
                } else {
                    out.push('&');
                    i += 1;
                }
                at_line_start = false;
            }
            b'\n' => {
                while out.ends_with([' ', '\t']) {
                    out.pop();
                }
                out.push(' ');
                i += 1;
                at_line_start = true;
            }
            b' ' | b'\t' if at_line_start => {
                i += 1;
            }
            _ => {
                let ch = s[i..].chars().next().unwrap_or('&');
                out.push(ch);
                i += ch.len_utf8();
                at_line_start = false;
            }
        }
    }
    out
}

fn plain_node(text: &str, base: usize, node: &InlineNode) -> String {
    match &node.kind {
        InlineKind::Strong | InlineKind::Emph => plain_region_children(text, base, node),
        InlineKind::Strikethrough | InlineKind::Highlight => {
            plain_region_children(text, base, node)
        }
        InlineKind::Code => {
            normalize_code_span(&text[node.content.start - base..node.content.end - base])
        }
        InlineKind::Math => format!(
            "${}$",
            &text[node.content.start - base..node.content.end - base]
        ),
        InlineKind::Link => plain_region_children(text, base, node),
        InlineKind::Image => {
            let src = &text[node.content.start - base..node.content.end - base];
            let nodes = crate::syntax::parse_inline_fragment(src);
            plain_region(src, 0, &nodes)
        }
        InlineKind::FootnoteRef => text[node.range.start - base..node.range.end - base].to_string(),
        InlineKind::Html { .. } => plain_region_children(text, base, node),
        InlineKind::HtmlSelfClosed { .. } | InlineKind::HtmlLiteral => String::new(),
    }
}

fn plain_region_children(text: &str, base: usize, node: &InlineNode) -> String {
    plain_region(
        &text[node.content.start - base..node.content.end - base],
        node.content.start,
        &node.children,
    )
}

// =============================================================================
// 脚注定义
// =============================================================================

/// 收集根文档全部链接引用定义源码，供嵌入子文档前置（旧 `with_defs` 口径）：
/// 每条定义以换行结尾，整体再补一个空行，避免定义与正文懒续行粘连。
fn collect_link_defs(session: &Session) -> String {
    let mut out = String::new();
    for (_, kind, range) in session.blocks() {
        if kind != BlockKind::LinkRefDef {
            continue;
        }
        let Some(text) = session.text_slice(range) else {
            continue;
        };
        out.push_str(&text);
        if !text.ends_with('\n') {
            out.push('\n');
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

fn collect_footnote_defs(
    session: &Session,
    blocks: &[(BlockId, BlockKind, Range)],
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (_, kind, range) in blocks {
        if *kind != BlockKind::FootnoteDef {
            continue;
        }
        let Some(text) = session.text_slice(*range) else {
            continue;
        };
        if let Some((id, body)) = split_footnote_def(&text) {
            out.entry(id).or_insert(body);
        }
    }
    out
}

fn split_footnote_def(text: &str) -> Option<(String, String)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    let rest = first.trim_start().strip_prefix("[^")?;
    let (id, tail) = rest.split_once("]:")?;
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    let mut body = String::new();
    body.push_str(
        tail.strip_prefix(' ')
            .unwrap_or(tail)
            .trim_end_matches(['\r', '\n']),
    );
    for line in lines {
        body.push('\n');
        body.push_str(strip_continuation_indent(line));
    }
    Some((id.to_string(), body))
}

fn strip_continuation_indent(line: &str) -> &str {
    let n = line.bytes().take(4).take_while(|&b| b == b' ').count();
    &line[n..]
}

// =============================================================================
// 产品档：行内 HTML 属性重序列化
// =============================================================================

fn format_html_attrs(attrs: &crate::HtmlAttrs) -> String {
    let mut parts = Vec::new();
    if attrs.open {
        parts.push("open".to_string());
    }
    if let Some(href) = attrs.href.as_deref() {
        parts.push(format!("href=\"{}\"", escape_attr_entities(href)));
    }
    if let Some(title) = attrs.title.as_deref() {
        parts.push(format!("title=\"{}\"", escape_attr_entities(title)));
    }
    if let Some(src) = attrs.src.as_deref() {
        parts.push(format!("src=\"{}\"", escape_attr_entities(src)));
    }
    if let Some(alt) = attrs.alt.as_deref() {
        parts.push(format!("alt=\"{}\"", escape_attr_entities(alt)));
    }
    if let Some(width) = attrs.width {
        parts.push(format!("width=\"{width}\""));
    }
    if let Some(height) = attrs.height {
        parts.push(format!("height=\"{height}\""));
    }
    if let Some(style) = attrs.style.as_deref() {
        parts.push(format!("style=\"{}\"", escape_attr_entities(style)));
    }
    parts.join(" ")
}

// =============================================================================
// 产品档：块级 HTML 净化（迁自 `veil/src/export.rs`，保持行为一致）
// =============================================================================

fn tag_head_len(inner: &str) -> Option<usize> {
    let b = inner.as_bytes();
    if b.first().is_none_or(|c| !c.is_ascii_alphabetic()) {
        return None;
    }
    let mut i = 1;
    while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'-') {
        i += 1;
    }
    Some(i)
}

fn tag_end(b: &[u8], start: usize) -> Option<usize> {
    let mut quote = 0u8;
    let mut i = start;
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    None
}

fn tag_boundary(b: Option<&u8>) -> bool {
    matches!(
        b,
        None | Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')
    )
}

fn skip_element(src: &str, from: usize, name: &str) -> usize {
    let lower = src.to_ascii_lowercase();
    let close = format!("</{name}");
    let raw_text = matches!(name, "script" | "style" | "textarea");
    let mut depth = 1usize;
    let mut pos = from;
    while let Some(rel) = lower[pos..].find('<') {
        let at = pos + rel;
        if lower[at..].starts_with(&close) && tag_boundary(lower.as_bytes().get(at + close.len())) {
            depth -= 1;
            if depth == 0 {
                return lower[at..].find('>').map_or(src.len(), |r| at + r + 1);
            }
        } else if !raw_text {
            let open = format!("<{name}");
            if lower[at..].starts_with(&open) && tag_boundary(lower.as_bytes().get(at + open.len()))
            {
                depth += 1;
            }
        }
        pos = at + 1;
    }
    src.len()
}

fn block_tag_allowed(tag: &str) -> bool {
    crate::HTML_INLINE_WHITELIST.contains(&tag)
}

fn is_url_attr(name: &str) -> bool {
    matches!(
        name,
        "href"
            | "src"
            | "action"
            | "formaction"
            | "poster"
            | "background"
            | "cite"
            | "data"
            | "longdesc"
            | "usemap"
            | "manifest"
            | "xlink:href"
    )
}

fn url_attr_is_safe(tag: &str, attr: &str, value: &str) -> bool {
    crate::link_url_is_safe(value)
        || (tag.eq_ignore_ascii_case("img") && attr == "src" && is_data_image(value))
}

fn sanitize_block_attrs(attr_src: &str, tag: &str) -> String {
    let mut out = String::new();
    let b = attr_src.as_bytes();
    let mut i = 0;
    while i < b.len() {
        while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | b'/') {
            i += 1;
        }
        if i >= b.len() {
            break;
        }
        let ns = i;
        while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\n' | b'\r' | b'=' | b'/') {
            i += 1;
        }
        let name = attr_src[ns..i].to_ascii_lowercase();
        while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        let mut val: Option<&str> = None;
        if b.get(i) == Some(&b'=') {
            i += 1;
            while i < b.len() && matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
                i += 1;
            }
            let quote = b.get(i).copied().filter(|c| *c == b'"' || *c == b'\'');
            if let Some(q) = quote {
                i += 1;
                let vs = i;
                while i < b.len() && b[i] != q {
                    i += 1;
                }
                val = Some(&attr_src[vs..i.min(attr_src.len())]);
                i = (i + 1).min(b.len());
            } else {
                let vs = i;
                while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
                    i += 1;
                }
                val = Some(&attr_src[vs..i]);
            }
        }
        if name.is_empty()
            || name.starts_with("on")
            || matches!(name.as_str(), "srcdoc" | "srcset" | "ping")
        {
            continue;
        }
        if name == "style" {
            if let Some(style) = val.and_then(crate::sanitize_style) {
                let _ = write!(out, " style=\"{}\"", escape_attr(&style));
            }
            continue;
        }
        if is_url_attr(&name) {
            if let Some(v) = val {
                if url_attr_is_safe(tag, &name, v) {
                    let _ = write!(out, " {name}=\"{}\"", escape_attr(v));
                }
            }
            continue;
        }
        match val {
            Some(v) => {
                let _ = write!(out, " {name}=\"{}\"", escape_attr(v));
            }
            None => {
                out.push(' ');
                out.push_str(&name);
            }
        }
    }
    out
}

/// 块级原始 HTML 安全化渲染（产品档；一致性档直接输出原文）。
/// `nested=true` 时（列表项/引用/callout 子文档）保留任意非危险标签：旧导出经
/// pulldown 会把这些容器内的 HTML 块原样写出；顶层仍只放行行内白名单。
pub fn sanitize_block_html(src: &str, nested: bool) -> String {
    let b = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let start = i;
            while i < b.len() && b[i] != b'<' {
                i += 1;
            }
            out.push_str(&escape_text_plain(&src[start..i]));
            continue;
        }
        let rest = &src[i..];
        if rest.starts_with("<!--") {
            i = rest.find("-->").map_or(b.len(), |rel| i + rel + 3);
            continue;
        }
        if rest.starts_with("<![CDATA[") {
            i = rest.find("]]>").map_or(b.len(), |rel| i + rel + 3);
            continue;
        }
        if rest.starts_with("<!") || rest.starts_with("<?") {
            i = rest.find('>').map_or(b.len(), |rel| i + rel + 1);
            continue;
        }
        if !matches!(b.get(i + 1), Some(c) if c.is_ascii_alphabetic() || *c == b'/') {
            out.push_str("&lt;");
            i += 1;
            continue;
        }
        let Some(end) = tag_end(b, i + 1) else {
            out.push_str("&lt;");
            i += 1;
            continue;
        };
        let inner = &src[i + 1..end - 1];
        if let Some(close) = inner.strip_prefix('/') {
            let Some(len) = tag_head_len(close) else {
                out.push_str(&escape_text_plain(&src[i..end]));
                i = end;
                continue;
            };
            let raw = &close[..len];
            let name = raw.to_ascii_lowercase();
            if crate::should_strip_html(&name) {
                // 孤立闭标签：丢弃
            } else if nested || block_tag_allowed(&name) {
                out.push_str("</");
                out.push_str(raw);
                out.push('>');
            } else {
                out.push_str(&escape_text_plain(&src[i..end]));
            }
            i = end;
            continue;
        }
        let Some(len) = tag_head_len(inner) else {
            out.push_str(&escape_text_plain(&src[i..end]));
            i = end;
            continue;
        };
        let raw = &inner[..len];
        let name = raw.to_ascii_lowercase();
        let self_closed = inner.trim_end().ends_with('/');
        if crate::should_strip_html(&name) {
            i = if self_closed || name == "embed" {
                end
            } else {
                skip_element(src, end, &name)
            };
            continue;
        }
        if nested || block_tag_allowed(&name) {
            out.push('<');
            out.push_str(raw);
            out.push_str(&sanitize_block_attrs(&inner[len..], &name));
            if self_closed {
                out.push_str(" />");
            } else {
                out.push('>');
            }
        } else {
            out.push_str(&escape_text_plain(&src[i..end]));
        }
        i = end;
    }
    out
}

fn is_data_image(value: &str) -> bool {
    let Some((head, payload)) = value.split_once(',') else {
        return false;
    };
    let lower = head.to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("data:") else {
        return false;
    };
    let Some(mime) = rest.strip_suffix(";base64") else {
        return false;
    };
    let known = [
        "image/png",
        "image/jpeg",
        "image/gif",
        "image/webp",
        "image/bmp",
    ];
    if !known.contains(&mime) {
        return false;
    }
    !payload.is_empty()
        && payload
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'+' | b'/' | b'='))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn render(md: &str) -> String {
        let session = Session::open(md);
        render_body(&session, Options::product(), &NoAssets)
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
}
