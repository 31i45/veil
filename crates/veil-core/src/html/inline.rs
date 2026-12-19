//! 行内渲染：文本空隙、强调、代码、链接/图片、脚注引用与行内 HTML。

use std::fmt::Write as _;

use crate::syntax::{HtmlTag, InlineKind, InlineNode};

use super::text::{
    escape_attr, escape_attr_entities, escape_href, escape_text_entities, normalize_code_span,
    plain_region, render_text_gap, unescape_markdown,
};

impl super::Renderer<'_> {
    pub(super) fn render_region(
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
            // `:smile:` → 字形（与 Typora 导出同口径：输出 Unicode 字符本身）。
            // 一致性档（非产品档）按参考实现字面保留短代码源码。
            InlineKind::Emoji => {
                let name = &text[node.content.start - base..node.content.end - base];
                match crate::emoji_glyph(name) {
                    Some(glyph) if self.enrich() => glyph.to_string(),
                    _ => raw.to_string(),
                }
            }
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
                    // 字面降级保留作者写的字符引用（`&nbsp;` 等），否则浏览器会把
                    // `&amp;nbsp;` 显示成字面文本；裸 `&`/`<`/`>` 仍照常转义。
                    escape_text_entities(raw)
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
