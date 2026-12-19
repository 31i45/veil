//! 块级渲染：段落、围栏/缩进代码、引用块、Callout 及块级容器前缀辅助。

use crate::syntax::{BlockKind, HtmlTag, ImageAlign, InlineKind};
use crate::{BlockId, Range};

use super::text::{escape_attr, unescape_markdown};

impl super::Renderer<'_> {
    pub(super) fn render_paragraph(&mut self, id: BlockId, text: &str, base: usize) {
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

    pub(super) fn render_fenced(&mut self, id: BlockId, range: Range, lang: &Option<String>) {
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
            body.push_str(&strip_columns(line, indent));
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

    pub(super) fn render_quote(&mut self, range: Range) {
        let Some(text) = self.s.text_slice(range) else {
            return;
        };
        // Callout 正文内的嵌套引用：保留 `[!TIP]` 原文（旧导出口径），仅普通引用
        // 才消隐未知 callout 标记。
        // 一致性档不消隐 `[!TYPE]`：CommonMark 语义下它就是引用块正文。
        let blanked = if self.suppress_callouts || !self.enrich() {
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

    pub(super) fn render_callout(&mut self, kind: &BlockKind, range: Range) -> String {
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
        // 颜色归属：内置五类的强调色由导出 CSS 按主题派生（`.callout-note` …），
        // 屏幕上同样走 `CalloutPalette::for_theme`——两侧同源，深色/HC 自动提亮。
        // 自定义 Callout 的作者色无法预置在 CSS 里，仍内联下发 `--cal` + 10% tint
        // （竖条宽度/内边距/圆角/外边距全部由 CSS 统一，不再内联几何量）。
        let style = match kind {
            BlockKind::Admonition(_) => String::new(),
            _ => format!(
                " style=\"--cal:{rgb};background:rgba({},{},{},0.10)\"",
                color[0], color[1], color[2]
            ),
        };
        format!(
            "<div class=\"callout callout-{name}\"{style}>\n\
             <p class=\"callout-title\">{title}</p>\n{inner}</div>\n"
        )
    }
}

// =============================================================================
// 块级辅助
// =============================================================================

/// 标题层级（ATX / Setext）。
pub(super) fn heading_level(kind: &BlockKind) -> Option<u8> {
    match kind {
        BlockKind::AtxHeading(level) | BlockKind::SetextHeading(level) => Some(*level),
        _ => None,
    }
}

/// 标题内容区间（块内字节偏移 + 内容切片），与产品导出口径逐条对应。
pub(super) fn heading_content<'a>(kind: &BlockKind, text: &'a str) -> (usize, &'a str) {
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

/// 剥除行首至多 `cols` 列缩进（tab 按 4 列展开；遇非空白即停）。
///
/// tab 跨越剥离边界时按 CommonMark 制表位语义物化为空格：被消费的 tab 只取
/// `cols` 内的列，剩余列以空格保留；其后前导空白按原始列宽一并展开（剥除列数
/// 非 4 的倍数时，剩余 tab 在剥离后的字符串里列相位已改变，不展开会少算缩进）。
pub(super) fn strip_columns(line: &str, cols: usize) -> std::borrow::Cow<'_, str> {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut col = 0usize;
    let mut partial = false;
    while i < b.len() && col < cols {
        match b[i] {
            b' ' => {
                col += 1;
                i += 1;
            }
            b'\t' => {
                let adv = 4 - (col % 4);
                if col + adv > cols {
                    partial = true;
                    i += 1;
                    break;
                }
                col += adv;
                i += 1;
            }
            _ => break,
        }
    }
    let rest = &line[i..];
    let lead = rest.len() - rest.trim_start_matches([' ', '\t']).len();
    if !partial && (cols.is_multiple_of(4) || !rest[..lead].contains('\t')) {
        return std::borrow::Cow::Borrowed(rest);
    }
    let mut out = String::with_capacity(line.len() - i + 8);
    if partial {
        // 该 tab 原宽 = 自 `col` 起至下一制表位；只消费到 `cols`，其余补空格。
        let width = 4 - col % 4;
        out.push_str(&" ".repeat(width - (cols - col)));
        col += width;
    }
    let mut j = i;
    while j < b.len() {
        match b[j] {
            b' ' => {
                out.push(' ');
                col += 1;
                j += 1;
            }
            b'\t' => {
                let adv = 4 - col % 4;
                out.push_str(&" ".repeat(adv));
                col += adv;
                j += 1;
            }
            _ => break,
        }
    }
    out.push_str(&line[j..]);
    std::borrow::Cow::Owned(out)
}

/// 缩进代码块：逐行剥除 4 列缩进（tab 按 4 列展开），保留行尾换行。
pub(super) fn dedent_code(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.split_inclusive('\n') {
        let (body, nl) = match line.strip_suffix('\n') {
            Some(b) => (b, true),
            None => (line, false),
        };
        out.push_str(&strip_columns(body, 4));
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

pub(super) fn blank_callout_marker(text: &str) -> std::borrow::Cow<'_, str> {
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
pub(super) fn blank_quote_markers(text: &str) -> std::borrow::Cow<'_, str> {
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
            let rest = &line[j + 1..];
            if let Some(tail) = rest.strip_prefix(' ') {
                out.push_str(tail);
            } else if rest.starts_with('\t') {
                // 标记后的 tab 视为单个空格（CommonMark §2.2）：只消费 1 列，其余列
                // 物化为空格；后续前导空白按原始列宽展开，保证引用内缩进不变。
                let col = j + 1; // `>` 之后的列（`>` 前只可能是空格）
                let width = 4 - col % 4;
                out.push_str(&" ".repeat(width - 1));
                let mut c = col + width;
                let mut k = 1usize;
                let rb = rest.as_bytes();
                while k < rb.len() {
                    match rb[k] {
                        b' ' => {
                            out.push(' ');
                            c += 1;
                            k += 1;
                        }
                        b'\t' => {
                            let adv = 4 - c % 4;
                            out.push_str(&" ".repeat(adv));
                            c += adv;
                            k += 1;
                        }
                        _ => break,
                    }
                }
                out.push_str(&rest[k..]);
            } else {
                out.push_str(rest);
            }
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
