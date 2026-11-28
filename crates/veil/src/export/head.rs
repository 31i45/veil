//! HTML 外壳与主题 CSS：最小自包含文档模板、颜色插值与正文字族栈。

use veil_ui::type_scale;
use veil_ui::ExportStyle;
/// 文档外壳：最小自包含模板（无外部资源）。样式由当前主题快照生成，
/// 使导出产物与编辑器屏幕配色一致（深色主题导出深色页面）。
/// 为什么用 format! 而非固定常量：只有 6 个色值参与拼接，成本可忽略；
/// 这样无需维护第二份调色板，也避免「改了主题忘了改导出」的漂移。
/// 导出的正文字族栈：显式族名在前、浏览器默认兜底。
/// 族名来自系统字体库，仍按 CSS 字符串白名单过滤，避免引号/分号破坏样式表。
fn css_font_stack(name: Option<&str>) -> String {
    let Some(name) = name else {
        return "system-ui,sans-serif".to_string();
    };
    let clean: String = name
        .chars()
        .filter(|c| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '.'))
        .collect();
    let clean = clean.trim();
    if clean.is_empty() {
        return "system-ui,sans-serif".to_string();
    }
    format!("'{clean}',system-ui,sans-serif")
}

pub(super) fn head(style: &ExportStyle) -> String {
    let bg = hex(style.bg);
    let text = hex(style.text);
    let muted = hex(style.muted);
    let link = hex(style.link);
    let code_bg = hex(style.code_bg);
    let border = hex(style.border);
    let mark_bg = hex(style.mark_bg);
    let danger = hex(style.danger);
    // 线宽与标题比值只从 `type_scale` 取（契约 §3.2 / §四），格式串里不再写数字。
    let hairline = type_scale::hairline;
    let rail = type_scale::rail;
    // 六档屏幕比值一次算好；H4–H6 在屏幕档同为 1.1（由 `type_scale` 的字号测试钉死），
    // 故合并为一条规则，仍用派生值而非字面量。
    let heading = [1u8, 2, 3, 4, 5, 6].map(type_scale::screen_heading_scale);
    let [h1, h2, h3, h4, ..] = heading;
    let body_font = css_font_stack(style.font_family);
    // 深色页面须声明 color-scheme：否则浏览器默认的滚动条/表单控件仍是浅色，观感割裂
    let scheme = if style.dark {
        ":root{color-scheme:dark}\n"
    } else {
        ""
    };
    format!(
        "<!DOCTYPE html>\n<html lang=\"zh-CN\">\n<head>\n<meta charset=\"utf-8\">\n\
         <meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n\
         <title>veil</title>\n<style>\n{scheme}\
         body{{max-width:44em;margin:2em auto;padding:0 1em;\
         font:16px/1.6 {body_font};background:{bg};color:{text};\
         overflow-wrap:anywhere;word-break:break-word}}\n\
         h1{{font-size:{h1}em}}\n\
         h2{{font-size:{h2}em}}\n\
         h3{{font-size:{h3}em}}\n\
         h4,h5,h6{{font-size:{h4}em}}\n\
         a{{color:{link}}}\n\
         code,pre{{background:{code_bg};border:{hairline}px solid {border};\
         font-family:Consolas,Menlo,monospace}}\n\
         code{{padding:.1em .3em}}\n\
         pre{{padding:.8em;overflow-x:auto}}\n\
         pre code{{padding:0;border:none}}\n\
         kbd{{border:{hairline}px solid {border};border-radius:3px;padding:.05em .35em;\
         font-size:.9em;font-weight:600;background:{code_bg};\
         box-shadow:0 {hairline}px 0 {border}}}\n\
         sub,sup{{font-size:.75em;line-height:0}}\n\
         sub{{vertical-align:-0.25em}}\n\
         sup{{vertical-align:0.5em}}\n\
         mark{{background:{mark_bg};color:inherit;padding:0 .1em;border-radius:2px}}\n\
         abbr[title]{{text-decoration:underline dotted;cursor:help}}\n\
         details{{margin:.8em 0;padding:.2em .6em;border-left:{rail}px solid {border}}}\n\
         summary{{cursor:pointer;font-weight:600}}\n\
         details[open] summary{{margin-bottom:.4em}}\n\
         img{{max-width:100%;height:auto}}\n\
         figure{{margin:1em 0;text-align:left}}\n\
         figure.img-center{{text-align:center}}\n\
         figure.img-right{{text-align:right}}\n\
         figcaption{{margin-top:.4em;color:{muted};font-size:.9em;\
         overflow-wrap:anywhere;word-break:break-word}}\n\
         td img,th img{{max-height:2.4em}}\n\
         blockquote{{border-left:{rail}px solid {border};margin-left:0;padding-left:1em;color:{muted}}}\n\
         table{{border-collapse:collapse}}\n\
         th,td{{border:{hairline}px solid {border};padding:.4em .6em}}\n\
         hr{{border:none;border-top:{hairline}px solid {border}}}\n\
         div.math{{text-align:center;margin:1em 0}}\n\
         span.math-inline{{display:inline-block;vertical-align:middle;line-height:0;max-width:100%}}\n\
         span.math-inline svg{{display:block;max-width:100%;height:auto}}\n\
         pre.math-source{{color:{danger};background:{code_bg}}}\n\
         .fnref a{{text-decoration:none}}\n\
         .footnotes{{border-top:{hairline}px solid {border};margin-top:2em;\
         padding-top:.5em;color:{muted};font-size:.9em}}\n\
         </style>\n</head>\n<body>\n"
    )
}

/// 颜色 → CSS 十六进制（小写，`#rrggbb`）。
fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::super::test_support::{dark_style, font};
    use super::*;
    use crate::export::html_of;
    use veil_core::Session;
    #[test]
    fn document_shell_wraps_body() {
        let s = Session::open("x\n");
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        assert!(
            html.starts_with("<!DOCTYPE html>\n<html"),
            "实际输出: {html}"
        );
        assert!(html.contains("<meta charset=\"utf-8\">"));
        assert!(html.contains("<body>\n<p>x</p>\n</body>"));
        assert!(html.ends_with("</html>\n"));
    }

    /// 深色样式：取值与 `ExportStyle::from_theme(&Theme::dark())` 的映射一致
    /// （映射本身由 veil-ui 的 theme 测试钉死，此处只消费公开快照）。
    #[test]
    fn shell_colors_follow_style_and_dark_declares_scheme() {
        let s = Session::open("x\n");
        let light = html_of(&s, &ExportStyle::default(), &font(), None);
        // 默认浅色：与改造前硬编码色一致（视觉不回退）
        assert!(light.contains("background:#ffffff"), "实际输出: {light}");
        assert!(light.contains("color:#1e1e1e"), "实际输出: {light}");
        assert!(light.contains("background:#f5f5f5"), "实际输出: {light}");
        assert!(light.contains("a{color:#2b6cb0}"), "实际输出: {light}");
        assert!(
            !light.contains("color-scheme:dark"),
            "浅色不得声明深色 color-scheme"
        );
        let dark = html_of(&s, &dark_style(), &font(), None);
        let scheme_and_body = ":root{color-scheme:dark}\n\
             body{max-width:44em;margin:2em auto;padding:0 1em;\
             font:16px/1.6 system-ui,sans-serif;background:#1e1e1e;color:#dcdcdc;\
             overflow-wrap:anywhere;word-break:break-word}";
        assert!(
            dark.contains(scheme_and_body),
            "scheme 必须是完整规则，且 body 背景/前景规则紧随其后: {dark}"
        );
        assert!(dark.contains("a{color:#7fb4f5}"), "实际输出: {dark}");
        assert!(
            dark.contains(
                "code,pre{background:#282828;border:1px solid #3c4046;\
                 font-family:Consolas,Menlo,monospace}"
            ),
            "深色代码背景与边框必须有效: {dark}"
        );
        assert!(!dark.contains("<style>\ncolor-scheme"));
    }

    #[test]
    fn body_font_follows_explicit_family_and_sanitizes_name() {
        let s = Session::open("x\n");
        let style = ExportStyle {
            font_family: Some("SimSun"),
            ..ExportStyle::default()
        };
        let html = html_of(&s, &style, &font(), None);
        assert!(
            html.contains("font:16px/1.6 'SimSun',system-ui,sans-serif"),
            "显式字族必须进入导出样式: {html}"
        );
        // 引号/分号等会被过滤，无法逃出 CSS 字符串
        let style = ExportStyle {
            font_family: Some("Bad';}body{display:none"),
            ..ExportStyle::default()
        };
        let html = html_of(&s, &style, &font(), None);
        assert!(
            html.contains("font:16px/1.6 'Badbodydisplaynone',system-ui,sans-serif"),
            "族名必须白名单过滤: {html}"
        );
        assert!(!html.contains("display:none"), "不得注入额外规则: {html}");
    }

    #[test]
    fn dark_math_inherits_page_foreground_for_inline_and_block() {
        let session = Session::open("inline $x$\n\n$$\ny\n$$\n");
        let dark = html_of(&session, &dark_style(), &font(), None);
        assert!(dark.contains("<span class=\"math-inline\"><svg"));
        assert!(dark.contains("<div class=\"math\"><svg"));
        assert_eq!(dark.matches("fill=\"currentColor\"").count(), 2);
        assert!(
            !dark.contains("fill=\"#000000\""),
            "深色页面不得保留默认黑色公式字形: {dark}"
        );
    }

    #[test]
    fn export_head_styles_inline_html_whitelist() {
        // 行内白名单 HTML 的预览样式（kbd/sub/sup/mark/abbr/details/img）必须在导出件
        // 里逐条落地，否则「导出件与预览不一致」（AC-3 三通道一致性）。
        let style = ExportStyle::default();
        let css = head(&style);
        // kbd：描边圆角矩形 + 浅灰底（code_bg）+ 下沉阴影（border），与预览层一致
        assert!(
            css.contains(
                "kbd{border:1px solid #dddddd;border-radius:3px;padding:.05em .35em;\
                 font-size:.9em;font-weight:600;background:#f5f5f5;\
                 box-shadow:0 1px 0 #dddddd}"
            ),
            "实际输出: {css}"
        );
        // sub/sup：0.75 倍字号 + 基线偏移
        assert!(
            css.contains("sub,sup{font-size:.75em;line-height:0}"),
            "实际输出: {css}"
        );
        assert!(
            css.contains("sub{vertical-align:-0.25em}"),
            "实际输出: {css}"
        );
        assert!(css.contains("sup{vertical-align:0.5em}"), "实际输出: {css}");
        // mark：主题 mark_bg src-over 到页面底后的不透明呈现色，文字保持正文色
        assert!(
            css.contains("mark{background:#fff9b7;color:inherit;padding:0 .1em;border-radius:2px}"),
            "实际输出: {css}"
        );
        // abbr：虚线下划线
        assert!(
            css.contains("abbr[title]{text-decoration:underline dotted;cursor:help}"),
            "实际输出: {css}"
        );
        // details/summary：折叠块 + 左侧竖线（border 色随主题）
        assert!(
            css.contains("details{margin:.8em 0;padding:.2em .6em;border-left:3px solid #dddddd}"),
            "实际输出: {css}"
        );
        assert!(
            css.contains("summary{cursor:pointer;font-weight:600}"),
            "实际输出: {css}"
        );
        assert!(
            css.contains("details[open] summary{margin-bottom:.4em}"),
            "实际输出: {css}"
        );
        // img：正文图只限宽不限高（导出是「按原尺寸阅读」，不再压成 2/6 行缩略图）；
        // 表格单元格仍限高 1.5 行（2.4em），避免单元格被单图撑爆。
        assert!(
            css.contains("img{max-width:100%;height:auto}"),
            "实际输出: {css}"
        );
        assert!(
            !css.contains("img{max-width:100%;height:auto;max-height"),
            "正文图不得再带 max-height: {css}"
        );
        assert!(
            !css.contains("p>img:only-child,figure img{max-height"),
            "独占行图的 max-height 必须删除: {css}"
        );
        assert!(
            css.contains("figcaption{margin-top:.4em;color:#666666;font-size:.9em;overflow-wrap:anywhere;word-break:break-word}"),
            "题注样式与换行兜底：{css}"
        );
        assert!(
            css.contains("td img,th img{max-height:2.4em}"),
            "实际输出: {css}"
        );
        // 颜色经 format! 插值：深色主题下变量必须换成主题色而非写死浅色
        let dark = head(&dark_style());
        assert!(
            dark.contains("details{margin:.8em 0;padding:.2em .6em;border-left:3px solid #3c4046}"),
            "实际输出: {dark}"
        );
        assert!(
            dark.contains("background:#282828;box-shadow:0 1px 0 #3c4046}"),
            "实际输出: {dark}"
        );
        // 标题：比值来自唯一基准表的屏幕档（契约 §3.2），h5/h6 不得小于正文
        let scale = type_scale::screen_heading_scale;
        for (level, tag) in [(1u8, "h1"), (2, "h2"), (3, "h3")] {
            let rule = format!("{tag}{{font-size:{}em}}", scale(level));
            assert!(css.contains(&rule), "缺少派生标题规则 `{rule}`: {css}");
        }
        assert!(
            css.contains(&format!("h4,h5,h6{{font-size:{}em}}", scale(4))),
            "h4–h6 必须从派生比值生成: {css}"
        );
        assert!(
            css.contains("h4,h5,h6{font-size:1.1em}"),
            "h5/h6 不得小于正文: {css}"
        );
        // 引用竖条 = rail（3px），与屏幕侧同源；分隔线/表格/代码边框 = hairline（1px）
        assert!(
            css.contains("blockquote{border-left:3px solid #dddddd;margin-left:0;padding-left:1em;color:#666666}"),
            "实际输出: {css}"
        );
        assert_eq!(type_scale::rail, 3.0);
        assert_eq!(type_scale::hairline, 1.0);
        // 公式渲染失败：危险色 + 主题代码底，不得复用浅色红/浅红
        assert!(
            css.contains("pre.math-source{color:#b22222;background:#f5f5f5}"),
            "实际输出: {css}"
        );
        assert!(
            dark.contains("pre.math-source{color:#ff8282;background:#282828}"),
            "实际输出: {dark}"
        );
        assert!(
            dark.contains("mark{background:#5f4c09;"),
            "深色 mark 必须用深色主题派生色: {dark}"
        );
        for banned in ["#fff799", "#a00", "#fdf5f5"] {
            assert!(
                !dark.contains(banned),
                "深色导出不得保留写死浅色 `{banned}`: {dark}"
            );
        }
    }

    #[test]
    fn long_unbroken_line_wraps_within_page() {
        // DEF-T09-E1-002：超长无断点行不得造成页面级横向溢出。
        let long = "A".repeat(400);
        let html = html_of(
            &Session::open(&format!("{long}\n")),
            &ExportStyle::default(),
            &font(),
            None,
        );
        assert!(
            html.contains("overflow-wrap:anywhere") && html.contains("word-break:break-word"),
            "须有换行兜底 CSS"
        );
    }
}
