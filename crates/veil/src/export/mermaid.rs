//! Mermaid 内部 `<style>` 保护/恢复：导出净化前换成占位，完成后按同一前缀还原。

use veil_core::Session;

use super::tag_end;
const MERMAID_STYLE_PREFIX: &str = "<veil-mermaid-style-";
const MERMAID_STYLE_CLOSE_PREFIX: &str = "</veil-mermaid-style-";

/// 为本次导出选择源文中不存在的占位前缀，避免用户伪造标签被当成可信 SVG 样式。
pub(super) fn mermaid_style_prefix(session: &Session) -> String {
    let source = session.serialize();
    let mut prefix = MERMAID_STYLE_PREFIX.to_string();
    let mut nonce = 0u64;
    while source.contains(&prefix) {
        nonce += 1;
        prefix = format!("{MERMAID_STYLE_PREFIX}x{nonce:x}-");
    }
    prefix
}

fn mermaid_style_placeholder(prefix: &str, index: usize) -> String {
    format!("{prefix}{index}></{}{index}>", &prefix[1..])
}

fn tag_boundary(b: Option<&u8>) -> bool {
    matches!(
        b,
        None | Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')
    )
}

/// 跳过危险标签的内容，返回其闭标签之后的位置；无闭标签则吞到末尾。
/// `script`/`style`/`textarea` 的内容是原始文本，不参与嵌套计数。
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

/// 只保护离线渲染器提供的 Mermaid SVG 样式：其余 SVG 标签与属性仍走原有净化。
/// 占位前缀按文档避开源文；最终恢复只接受本次前缀，其余保留占位会转义。
pub(super) fn protect_mermaid_styles(svg: &str, styles: &mut Vec<String>, prefix: &str) -> String {
    let lower = svg.to_ascii_lowercase();
    let mut out = String::with_capacity(svg.len());
    let mut pos = 0;
    while let Some(rel) = lower[pos..].find("<style") {
        let start = pos + rel;
        if !tag_boundary(lower.as_bytes().get(start + "<style".len())) {
            out.push_str(&svg[pos..start + 1]);
            pos = start + 1;
            continue;
        }
        let Some(open_end) = tag_end(svg.as_bytes(), start + 1) else {
            break;
        };
        let inner = &svg[start + 1..open_end - 1];
        let end = if inner.trim_end().ends_with('/') {
            open_end
        } else {
            let after = skip_element(svg, open_end, "style");
            let has_close = lower[open_end..after].rfind("</style").is_some_and(|rel| {
                let close = open_end + rel;
                tag_end(lower.as_bytes(), close + 1) == Some(after)
            });
            if !has_close {
                out.push_str(&svg[pos..start + 1]);
                pos = start + 1;
                continue;
            }
            after
        };
        out.push_str(&svg[pos..start]);
        let index = styles.len();
        styles.push(svg[start..end].to_string());
        out.push_str(&mermaid_style_placeholder(prefix, index));
        pos = end;
    }
    out.push_str(&svg[pos..]);
    out
}

/// 最终 URL/危险标签净化完成后，按本次文档的完整自定义元素恢复内部 Mermaid 样式。
/// 其他保留占位（含闭标签）一律转义，普通标签与普通文本不受影响。
pub(super) fn restore_mermaid_styles(html: &str, styles: &[String], prefix: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        let candidate = &rest[start..];
        if let Some(suffix) = candidate.strip_prefix(prefix) {
            let digits = suffix.bytes().take_while(u8::is_ascii_digit).count();
            if digits > 0 {
                if let Ok(index) = suffix[..digits].parse::<usize>() {
                    let placeholder = mermaid_style_placeholder(prefix, index);
                    if candidate.starts_with(&placeholder) {
                        if let Some(style) = styles.get(index) {
                            out.push_str(style);
                            rest = &candidate[placeholder.len()..];
                            continue;
                        }
                    }
                }
            }
        }
        if candidate.starts_with(MERMAID_STYLE_PREFIX)
            || candidate.starts_with(MERMAID_STYLE_CLOSE_PREFIX)
        {
            out.push_str("&lt;");
        } else {
            out.push('<');
        }
        rest = &candidate[1..];
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::super::test_support::font;
    use super::*;
    use crate::export::html_of;
    use std::collections::HashMap;
    use veil_core::BlockKind;
    use veil_ui::ExportStyle;
    /// 完整版把 11.12.0 corpus 的每张本地 SVG 内嵌；关闭远程图片也不影响导出。
    #[cfg(feature = "mermaid-offline")]
    #[test]
    fn offline_mermaid_corpus_html_is_self_contained() {
        use veil_ui::MermaidRenderer;

        let mut markdown = String::new();
        for (name, source) in veil_mermaid_offline::corpus::MERMAID_11_12_CORPUS {
            markdown.push_str(&format!("## {name}\n\n```mermaid\n{source}\n```\n\n"));
        }
        let session = Session::open(&markdown);
        let ids: Vec<_> = session
            .blocks()
            .into_iter()
            .filter_map(|(id, kind, _)| (kind == BlockKind::Mermaid).then_some(id))
            .collect();
        assert_eq!(
            ids.len(),
            veil_mermaid_offline::corpus::MERMAID_11_12_CORPUS.len()
        );

        let mut renderer = crate::platform::mermaid_offline::OfflineMermaid::new();
        let mut images = HashMap::new();
        let mut svg_roots = Vec::new();
        let mut mermaid_style_count = 0;
        for (&(name, source), id) in veil_mermaid_offline::corpus::MERMAID_11_12_CORPUS
            .iter()
            .zip(ids)
        {
            let image = renderer
                .render_blocking(name.into(), source.into(), false)
                .unwrap_or_else(|error| panic!("{name}: {error}"));
            let svg = image
                .svg_text
                .clone()
                .unwrap_or_else(|| panic!("{name}: missing local SVG"));
            assert!(
                !svg.to_ascii_lowercase().contains("foreignobject"),
                "{name}"
            );
            mermaid_style_count += svg.matches("<style").count();
            let root_end = svg
                .find('>')
                .unwrap_or_else(|| panic!("{name}: no SVG root"));
            svg_roots.push((name, svg[..=root_end].to_string()));
            images.insert(id, image);
        }

        let html = html_of(&session, &ExportStyle::default(), &font(), Some(&images));
        assert_eq!(
            html.matches("<div class=\"veil-mermaid\"").count(),
            svg_roots.len(),
            "每个 corpus 块都必须使用本地 Mermaid 数据"
        );
        assert!(html.matches("<svg").count() >= svg_roots.len());
        for (name, root) in &svg_roots {
            assert!(
                html.contains(root.as_str()),
                "{name}: 本地 SVG 根节点未内嵌"
            );
        }
        assert!(
            mermaid_style_count > 0,
            "真实 Mermaid corpus 应产出主题 CSS"
        );
        assert_eq!(
            html.matches("<style").count(),
            mermaid_style_count + 1,
            "文档 head 之外的 style 必须全部来自并保留于内部 Mermaid SVG"
        );
        assert!(!html.contains(MERMAID_STYLE_PREFIX), "占位元素须全部恢复");
        let mermaid_css = html
            .split("<style")
            .skip(1)
            .filter_map(|tail| tail.split_once("</style>").map(|(css, _)| css))
            .collect::<String>();
        for selector in [".section-0 text", "text.task", ".node-bkg"] {
            assert!(
                mermaid_css.contains(selector),
                "真实 Mermaid 主题规则 {selector} 在最终净化后丢失"
            );
        }
        let lower = html.to_ascii_lowercase();
        for forbidden in [
            "mermaid.ink",
            "mermaid.live",
            "mermaid 渲染数据不可用",
            "foreignobject",
            "<script",
            "src=\"http",
            "href=\"http",
            "@import",
        ] {
            assert!(!lower.contains(forbidden), "导出不得包含 {forbidden}");
        }
    }

    #[test]
    fn mermaid_style_restore_keeps_user_html_sanitization() {
        let session = Session::open(
            "<style>body{display:none}</style>\n\n<script>alert(1)</script>\n\n\
             <veil-mermaid-style-0></veil-mermaid-style-0>\n\n\
             ```mermaid\nflowchart TD\n  A --> B\n```\n\n[bad](javascript:alert(1))\n",
        );
        let id = session
            .blocks()
            .into_iter()
            .find_map(|(id, kind, _)| (kind == BlockKind::Mermaid).then_some(id))
            .expect("Mermaid block");
        let mut images = HashMap::new();
        images.insert(
            id,
            veil_ui::MermaidImage {
                data: Vec::new(),
                width: 1,
                height: 1,
                svg_text: Some(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>.node-bkg{fill:#eeeeee}</style><path class=\"node-bkg\" d=\"M0 0L1 1\"/></svg>"
                        .to_string(),
                ),
                px_to_pt: 0.75,
            },
        );
        let html = html_of(&session, &ExportStyle::default(), &font(), Some(&images));
        assert!(html.contains("<style>.node-bkg{fill:#eeeeee}</style>"));
        assert!(
            html.contains(
                "<svg xmlns=\"http://www.w3.org/2000/svg\"><style>.node-bkg{fill:#eeeeee}</style>"
            ),
            "内部 style 必须位于 Mermaid SVG；实际输出: {html}"
        );
        assert!(
            !html.contains("<p><style"),
            "用户段落不得恢复 style: {html}"
        );
        assert_eq!(
            html.matches("<style").count(),
            2,
            "head + 内部 SVG；实际输出: {html}"
        );
        assert!(!html.contains(MERMAID_STYLE_PREFIX));
        for forbidden in ["display:none", "<script", "alert(1)", "javascript:"] {
            assert!(
                !html.contains(forbidden),
                "用户 HTML/URL 仍须剥除 {forbidden}"
            );
        }
    }
}
