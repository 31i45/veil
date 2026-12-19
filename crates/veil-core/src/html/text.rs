//! 文本转义、实体解码与行内纯文本辅助。

use std::fmt::Write as _;

use crate::syntax::{InlineKind, InlineNode};

use super::entities;

/// HTML 正文文本转义：`&` `<` `>` `"`（与 cmark 一致，不转义 `'`）。
pub(super) fn escape_text(s: &str) -> String {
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
pub(super) fn escape_text_raw(s: &str) -> String {
    escape_text(s)
}

/// 属性值转义：额外的 `'` → `&#39;`（与 pulldown `escape_html` 一致）。
pub(super) fn escape_attr(s: &str) -> String {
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
pub(super) fn escape_attr_entities(s: &str) -> String {
    escape_keeping_entities(s, true)
}

/// 正文文本转义：保留已是完整字符引用的 `&…;`，其余 `&` 与 `<` `>` 照常转义。
///
/// 用在「作者写的是 HTML」的两处：块级 HTML 净化的文本节点、`HtmlLiteral`
/// 产品档降级。两者旧实现都用 [`escape_text_plain`]，把 `&nbsp;` 写成
/// `&amp;nbsp;`，浏览器便显示字面实体；同时裸 `&` 仍必须转义，故不能直接原样输出。
pub(super) fn escape_text_entities(s: &str) -> String {
    escape_keeping_entities(s, false)
}

/// 共用实现：字符引用原样保留，其余四类特殊字符按 `escape_quotes` 决定 `"`。
fn escape_keeping_entities(s: &str, escape_quotes: bool) -> String {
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
            '"' if escape_quotes => out.push_str("&quot;"),
            '"' => out.push('"'),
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
pub(super) fn escape_href(url: &str) -> String {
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
pub(super) fn render_text_gap(
    text: &str,
    at_line_start: bool,
    at_region_end: bool,
    raw_html: bool,
    escape_quotes: bool,
    sanitize_raw: bool,
) -> String {
    // 一致性档需要把合法行内 raw HTML 原样输出（CommonMark §6.6）。标签/注释可跨行，
    // 必须在整段文本上扫描；逐行处理会把跨行标签拆成普通文本并转义。
    if raw_html && !sanitize_raw {
        return render_text_gap_raw(text, at_line_start, at_region_end, escape_quotes);
    }
    render_text_gap_lines(
        text,
        at_line_start,
        at_region_end,
        raw_html,
        escape_quotes,
        sanitize_raw,
    )
}

/// 跨行 raw HTML 感知的文本空隙渲染：识别到的 HTML 片段原样输出，其余按行语义渲染。
fn render_text_gap_raw(
    text: &str,
    at_line_start: bool,
    at_region_end: bool,
    escape_quotes: bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = 0usize;
    let mut search = 0usize;
    while let Some(rel) = text[search..].find('<') {
        let lt = search + rel;
        // 反斜杠转义的 `<` 不是 HTML 起点（如 `\<br/>`），交回文本路径处理。
        let escaped = text[..lt].bytes().rev().take_while(|&b| b == b'\\').count() % 2 == 1;
        let Some(len) = (!escaped).then(|| scan_inline_html(&text[lt..])).flatten() else {
            search = lt + 1;
            continue;
        };
        let chunk = &text[cursor..lt];
        if !chunk.is_empty() {
            let chunk_at_start = if cursor == 0 {
                at_line_start
            } else {
                text[..cursor].ends_with('\n')
            };
            out.push_str(&render_text_gap_lines(
                chunk,
                chunk_at_start,
                false,
                true,
                escape_quotes,
                false,
            ));
        }
        out.push_str(&text[lt..lt + len]);
        cursor = lt + len;
        search = cursor;
    }
    if cursor < text.len() {
        let chunk_at_start = if cursor == 0 {
            at_line_start
        } else {
            text[..cursor].ends_with('\n')
        };
        out.push_str(&render_text_gap_lines(
            &text[cursor..],
            chunk_at_start,
            at_region_end,
            true,
            escape_quotes,
            false,
        ));
    }
    out
}

fn render_text_gap_lines(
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
        // CRLF 与 LF 等价：行尾 `\r` 不进入正文，也不参与行尾硬换行判定。
        let raw_line = if has_nl {
            seg[..seg.len() - 1]
                .strip_suffix('\r')
                .unwrap_or(&seg[..seg.len() - 1])
        } else {
            *seg
        };
        let strip_leading = idx > 0 || at_line_start;
        let mut content = if strip_leading {
            raw_line.trim_start_matches([' ', '\t'])
        } else {
            raw_line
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
                let spaces = raw_line.len() - raw_line.trim_end_matches([' ', '\t']).len();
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
                        // 白名单外标签：属性走与块级完全相同的净化规则
                        // （`on*`/`srcdoc`/`srcset`/`ping` 丢弃、`style` 过安检、
                        // URL 过 scheme 白名单），标签本身保留——旧实现只保留
                        // 无属性裸标签，`<div class="x">` 这类会退化成可见源码。
                        out.push_str(&super::sanitize::sanitize_tag_text(raw, &name));
                        i += len;
                        continue;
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
pub(super) fn escape_text_plain(s: &str) -> String {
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

/// 标签名长度（`<` 后的字节数）；非字母开头返回 None。
pub(super) fn tag_head_len(inner: &str) -> Option<usize> {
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

/// 行内原始标签名（小写）；注释/声明返回 None。
fn inline_raw_tag_name(raw: &str) -> Option<String> {
    let rest = raw.strip_prefix('<')?;
    let rest = rest.strip_prefix('/').unwrap_or(rest);
    let len = tag_head_len(rest)?;
    Some(rest[..len].to_ascii_lowercase())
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
pub(super) fn unescape_markdown(s: &str) -> String {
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
pub(super) fn normalize_code_span(code: &str) -> String {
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
pub(super) fn plain_region(text: &str, base: usize, nodes: &[InlineNode]) -> String {
    let mut out = String::with_capacity(text.len());
    let mut cursor = base;
    let end = base + text.len();
    for node in nodes {
        if node.range.start < cursor || node.range.end > end || node.range.end < node.range.start {
            continue;
        }
        out.push_str(&plain_gap(
            &text[cursor - base..node.range.start - base],
            cursor == base,
        ));
        out.push_str(&plain_node(text, base, node));
        cursor = node.range.end;
    }
    out.push_str(&plain_gap(&text[cursor - base..], cursor == base));
    out
}

/// 纯文本空隙：只剥除区域起始处的行首空白；节点之后的空白必须保留
/// （如 `![*foo* bar]` 的 alt 应为 `foo bar`，而不是 `foobar`）。
fn plain_gap(s: &str, at_region_start: bool) -> String {
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0usize;
    let mut at_line_start = at_region_start;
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
        // 纯文本口径取字形（与预览/PDF 的可见文本一致）。
        InlineKind::Emoji => {
            let name = &text[node.content.start - base..node.content.end - base];
            crate::emoji_glyph(name).map_or_else(
                || text[node.range.start - base..node.range.end - base].to_string(),
                str::to_string,
            )
        }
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
