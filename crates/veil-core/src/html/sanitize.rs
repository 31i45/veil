//! 产品档块级 HTML 净化（迁自 `veil/src/export.rs`，保持行为一致）。

use std::fmt::Write as _;

use super::text::{escape_attr, escape_text_entities, tag_head_len};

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
    crate::block_html_tag_allowed(tag)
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
/// pulldown 会把这些容器内的 HTML 块原样写出；顶层只放行行内白名单 ∪
/// [`crate::HTML_BLOCK_TAGS`]（视觉 wave 1 扩集：`<div>`/`<section>`/`<table>`
/// 等纯结构标签不再被转义成可见文本）。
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
            // 文本节点保留作者写的字符引用（`&nbsp;` / `&amp;` / `&#123;`）：
            // 旧实现一律 `&` → `&amp;`，导出的浏览器里会显示字面 `&amp;nbsp;`。
            out.push_str(&escape_text_entities(&src[start..i]));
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
                out.push_str(&escape_text_entities(&src[i..end]));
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
                out.push_str(&escape_text_entities(&src[i..end]));
            }
            i = end;
            continue;
        }
        let Some(len) = tag_head_len(inner) else {
            out.push_str(&escape_text_entities(&src[i..end]));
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
            out.push_str(&escape_text_entities(&src[i..end]));
        }
        i = end;
    }
    out
}

/// 单个行内标签的安全重序列化（产品档：`raw` 形如 `<div class="x">` / `</div>`）。
///
/// 为什么单独一个入口：行内层遇到白名单外标签时，解析层已把它降级为文本，
/// 由文本渲染路径按「标签 + 属性」重放。属性走与块级完全相同的净化规则
/// （`on*` / `srcdoc` / `srcset` / `ping` 丢弃，`style` 走 `sanitize_style`，
/// URL 走 `link_url_is_safe`），因此两处不会各写一套判定。
pub(super) fn sanitize_tag_text(raw: &str, name: &str) -> String {
    let body = raw
        .strip_prefix('<')
        .and_then(|r| r.strip_suffix('>'))
        .unwrap_or(raw);
    if let Some(close) = body.strip_prefix('/') {
        let len = tag_head_len(close).unwrap_or(close.len());
        return format!("</{}>", &close[..len]);
    }
    let len = tag_head_len(body).unwrap_or(0);
    let head = &body[..len];
    let self_closed = body.trim_end().ends_with('/');
    let attrs = sanitize_block_attrs(&body[len..], name);
    if self_closed {
        format!("<{head}{attrs} />")
    } else {
        format!("<{head}{attrs}>")
    }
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
