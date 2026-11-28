//! 导出侧外置资源：公式 SVG 与 Mermaid 图，`veil_core::html::Assets` 的产品层实现。

use std::cell::RefCell;
use std::collections::HashMap;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use veil_core::html::Assets;
use veil_core::Session;
use veil_ui::i18n::{tf, Key};

use super::mermaid::protect_mermaid_styles;
/// 导出侧外置资源：公式 SVG 与 Mermaid 图。
/// Mermaid 内部 `<style>` 先换成占位元素收集，待图片内嵌完成后再按同一前缀恢复。
pub(super) struct ExportAssets<'a> {
    pub(super) font: &'a latex_rust::MathFont,
    pub(super) mermaids: Option<&'a HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
    pub(super) styles: RefCell<Vec<String>>,
    pub(super) prefix: String,
}

impl Assets for ExportAssets<'_> {
    fn math(&self, tex: &str, display: bool) -> Option<String> {
        // 块级保留 math_svg 的原始换行；行内压成单行（与既有导出逐字一致）。
        let svg = math_svg(tex, self.font, display)?;
        Some(if display { svg } else { svg.replace('\n', "") })
    }

    fn mermaid(&self, _session: &Session, id: veil_core::BlockId) -> Option<String> {
        let image = self.mermaids?.get(&id)?;
        if let Some(svg) = &image.svg_text {
            return Some(protect_mermaid_styles(
                svg,
                &mut self.styles.borrow_mut(),
                &self.prefix,
            ));
        }
        // 只有位图：base64 内嵌（与既有 `<img .../>` 形态逐字一致）。
        let b64 = STANDARD.encode(&image.data);
        Some(format!(
            "<img src=\"data:image/png;base64,{b64}\" width=\"{}\" height=\"{}\" alt=\"Mermaid diagram\"/>",
            image.width, image.height
        ))
    }

    fn mermaid_unavailable(&self, session: &Session, id: veil_core::BlockId) -> Option<String> {
        let range = session
            .blocks()
            .into_iter()
            .find_map(|(block, _, range)| (block == id).then_some(range))?;
        let source = session.text_slice(range).unwrap_or_default();
        // 与既有导出逐字一致：注释提示 + 源码围栏（源码里的 `&<>` 只做最小编码）。
        let escaped = source
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('>', "&gt;");
        Some(tf(Key::ExportMermaidUnavailable, &[&escaped]))
    }
}

/// latex-rust 的默认黑色改为继承页面前景色；显式 TeX 颜色仍保留。
fn math_svg(tex: &str, font: &latex_rust::MathFont, display: bool) -> Option<String> {
    let mut opt = latex_rust::SvgOptions::new();
    opt.display = display;
    let svg = latex_rust::latex_to_svg(tex, font, &opt).ok()?;
    // 内嵌进 HTML 须剥 XML 声明（<?xml ?> 仅允许在独立文档开头），并去掉首尾空白。
    let inline = svg.split_once("?>").map(|(_, rest)| rest).unwrap_or(&svg);
    Some(
        inline
            .trim()
            .replacen("fill=\"#000000\"", "fill=\"currentColor\"", 1),
    )
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{body_of, font};
    use super::*;
    #[test]
    fn math_block_becomes_svg_in_div() {
        // 校准依据（2026-10-25 探针实测）：latex_to_svg 产物含 <?xml ?> 声明且尾带 \n，
        // math_html 剥声明+trim 后单行包装；SVG 内容由 latex-rust 自身测试钉死，此处只钉结构
        let body = body_of("$$\n\\frac{1}{2}\n$$\n");
        assert!(
            body.starts_with("<div class=\"math\"><svg"),
            "实际输出: {body}"
        );
        assert!(body.ends_with("</svg></div>\n"), "实际输出: {body}");
        assert!(!body.contains("math-source"));
    }

    #[test]
    fn inline_math_becomes_text_style_svg_without_literal_delimiters() {
        let body = body_of("before $\\frac{1}{2}$ after\n");
        assert!(
            body.starts_with("<p>before <span class=\"math-inline\"><svg"),
            "实际输出: {body}"
        );
        assert!(body.ends_with("</span> after</p>\n"), "实际输出: {body}");
        assert!(!body.contains('$'), "不得残留 $...$ 源码: {body}");
        assert!(!body.contains("math-source"));
        let font = font();
        let text_style = math_svg(r"\frac{1}{2}", &font, false)
            .expect("inline math")
            .replace('\n', "");
        let display_style = math_svg(r"\frac{1}{2}", &font, true)
            .expect("display math")
            .replace('\n', "");
        assert_ne!(text_style, display_style, "测试公式须区分文本/显示样式");
        assert!(
            body.contains(text_style.as_str()),
            "行内公式必须使用 display=false"
        );
    }

    #[test]
    fn inline_math_failure_keeps_original_source() {
        let body = body_of("bad $a < b \\notacmd$\n");
        assert!(body.contains("$a &lt; b \\notacmd$"), "实际输出: {body}");
        assert!(!body.contains("math-inline"), "实际输出: {body}");
    }

    #[test]
    fn math_failure_degrades_to_escaped_source() {
        // 非法命令触发渲染失败 → 转义源码兜底（< > 必须转义）
        let body = body_of("$$\na < b \\notacmd\n$$\n");
        assert_eq!(
            body,
            "<pre class=\"math-source\">a &lt; b \\notacmd</pre>\n"
        );
    }
}
