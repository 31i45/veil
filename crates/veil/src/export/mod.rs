//! HTML 导出（切片 7）：正文交 `veil_core::html` 唯一 AST→HTML 渲染器。
//! Math 块经 latex-rust → 内嵌 SVG（字形为 path，无外部字体/脚本依赖）；
//! 本模块只负责产品外壳：主题 CSS、图片内嵌/远程剥离、Mermaid 样式占位与警告。
//! 公式渲染失败降级为转义源码 <pre>，绝不中断导出。
//!
//! 按语义拆分：`head`（外壳/主题 CSS）、`assets`（Math/Mermaid 资源）、
//! `images`（图片自包含）、`mermaid`（Mermaid 样式保护/恢复）。

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use veil_core::html::{render_body, Options as HtmlOptions};
use veil_core::Session;
use veil_ui::{ExportStyle, Exporter, FileStore, UiError};

use assets::ExportAssets;
use head::head;
use images::{has_remote_inline_image, localize_images, remote_image_warning};
use mermaid::{mermaid_style_prefix, restore_mermaid_styles};

mod assets;
mod head;
mod images;
mod mermaid;

/// 会话 → 自包含 HTML 文档（纯函数，headless 可测）。
/// `style` 为当前主题快照（值语义），由调用方（App）在主题切换点同步，本函数不感知主题。
pub fn html_of(
    session: &Session,
    style: &ExportStyle,
    font: &latex_rust::MathFont,
    mermaids: Option<&std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
) -> String {
    html_of_doc(session, style, font, None, mermaids)
}

/// 同 [`html_of`]，但可用 `base_dir` 把文档内相对图片内嵌为 data URI。
/// `None` = 调用方无文档目录（纯内存测试/草稿），相对图片保持原样。
pub fn html_of_doc(
    session: &Session,
    style: &ExportStyle,
    font: &latex_rust::MathFont,
    base_dir: Option<&Path>,
    mermaids: Option<&std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
) -> String {
    let prefix = mermaid_style_prefix(session);
    let assets = ExportAssets {
        font,
        mermaids,
        styles: RefCell::new(Vec::new()),
        prefix: prefix.clone(),
    };
    // 正文由 core 唯一渲染器产出；产品档启用锚点、题注、HTML 净化与 GFM 扩展。
    let body = render_body(session, HtmlOptions::product(), &assets);
    // 图片自包含：远程 src 一律删除（导出件不得隐式联网），本地图片按文档目录
    // 内嵌为 data URI；无法读取/超限/格式不支持时降级为 alt-only，不保留断链。
    let (localized, blocked_remote) = localize_images(&body, base_dir);
    let styles = assets.styles.into_inner();
    let content = restore_mermaid_styles(&localized, &styles, &prefix);
    // 远程图片无法在离线导出件里内联：正文顶部给可见警告，避免用户以为图片凭空消失。
    // 行内 HTML `<img>` 的远程地址在解析层移出 src，正文已无痕迹，故另扫 AST。
    let warning = if blocked_remote || has_remote_inline_image(session) {
        remote_image_warning()
    } else {
        ""
    };
    format!("{}{warning}{content}</body>\n</html>\n", head(style))
}

/// 标签名长度（字母开头，后续 alnum/-）；不是合法标签返回 `None`。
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

/// `<` 之后找标签结束 `>`（跳过引号内的 `>`），返回 `>` 之后的位置。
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

/// 重名导出递增命名：`name.ext` 已存在时改用 `name (2).ext`、`name (3).ext`……
/// 只用于导出目标（不替换既有文件）；任何 IO 异常按「可用」处理，交由写入报错。
pub(crate) fn unique_file_path(path: &Path) -> PathBuf {
    if !path.exists() {
        return path.to_path_buf();
    }
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = path
        .extension()
        .map(|e| e.to_string_lossy().into_owned())
        .unwrap_or_default();
    for n in 2..1000u32 {
        let name = if ext.is_empty() {
            format!("{stem} ({n})")
        } else {
            format!("{stem} ({n}).{ext}")
        };
        let candidate = path.with_file_name(name);
        if !candidate.exists() {
            return candidate;
        }
    }
    path.to_path_buf()
}

/// 产品层导出器：HTML 写到源文件同名的 .html（经 FileStore 原子写）。
pub struct HtmlExporter {
    pub font: latex_rust::MathFont,
    pub store: Box<dyn FileStore>,
}

impl Exporter for HtmlExporter {
    fn export_html(
        &mut self,
        session: &Session,
        style: ExportStyle,
        source_path: Option<&Path>,
        target: Option<&Path>,
        mermaids: Option<&std::collections::HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
    ) -> Result<PathBuf, UiError> {
        let out = match target {
            Some(t) => t.to_path_buf(),
            None => source_path
                .ok_or_else(UiError::export_draft_no_path)?
                .with_extension("html"),
        };
        // DEF-T09-004：重名导出递增命名，绝不替换既有文件。
        let out = unique_file_path(&out);
        // 本地图片按文档所在目录解析并内嵌（草稿无源路径时保留相对外链）。
        let base_dir = source_path.and_then(|p| p.parent());
        let html = match base_dir {
            Some(dir) => html_of_doc(session, &style, &self.font, Some(dir), mermaids),
            None => html_of(session, &style, &self.font, mermaids),
        };
        self.store.save(&out, html.as_bytes())?;
        Ok(out)
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::PathBuf;

    use veil_core::Session;
    use veil_ui::ExportStyle;

    pub(crate) fn font() -> latex_rust::MathFont {
        latex_rust::MathFont::stix_two_math().unwrap()
    }

    /// 从完整文档中切出 body 段（模板外壳另有钉死测试）。
    pub(crate) fn body_of(md: &str) -> String {
        let s = Session::open(md);
        let html = super::html_of(&s, &ExportStyle::default(), &font(), None);
        let body = html.split_once("<body>\n").unwrap().1;
        body.strip_suffix("</body>\n</html>\n").unwrap().to_string()
    }

    /// 唯一临时目录（带进程/纳秒后缀，避免并行测试互相踩踏）。
    pub(crate) fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "veil_export_test_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// 深色样式：取值与 `ExportStyle::from_theme(&Theme::dark())` 的映射一致
    /// （映射本身由 veil-ui 的 theme 测试钉死，此处只消费公开快照）。
    pub(crate) fn dark_style() -> ExportStyle {
        ExportStyle {
            dark: true,
            bg: [30, 30, 30],
            text: [220, 220, 220],
            muted: [160, 160, 160],
            link: [127, 180, 245],
            code_bg: [40, 40, 40],
            // `Theme::dark().chrome_border`（已按 §7 浮层底 1.4 门禁提到 [70,74,80]）。
            border: [70, 74, 80],
            // `Theme::dark()` 的 table_head_bg / grid（屏幕表格同源）。
            table_head: [42, 42, 42],
            grid: [112, 116, 122],
            // `CalloutPalette::for_theme(&Theme::dark())`：五色锚点在深底上按门禁
            // 提亮到 ≥4.5:1（派生关系由 veil-ui 的 callouts 测试钉死，此处只消费结果）。
            callouts: [
                [57, 134, 225],
                [66, 149, 90],
                [152, 110, 229],
                [169, 126, 38],
                [219, 91, 100],
            ],
            // `Theme::dark()` 的 mark_bg 与 bg 合成后的呈现色（[122,96,0,179] over [30,30,30]）
            mark_bg: [95, 76, 9],
            danger: [255, 130, 130],
            font_family: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::{body_of, dark_style, font, temp_dir};
    use super::*;
    use std::collections::HashMap;
    use std::rc::Rc;
    #[test]
    fn toc_marker_paragraph_is_not_exported() {
        for marker in ["[TOC]", "[[TOC]]"] {
            let md = format!("{marker}\n\n# 第一章\n");
            let body = body_of(&md);
            assert!(!body.contains(marker), "导出不得输出字面 {marker}：{body}");
            assert!(!body.contains("<p>"), "TOC 标记段落不得产生 <p>：{body}");
            assert!(
                body.contains("<h1 id=\"第一章\">第一章</h1>"),
                "标题应照常导出：{body}"
            );
        }
    }

    /// Admonition 文档语法：`[!NOTE]` 独占一行，标题/正文在后续 `>` 行。
    /// 标记行后直接写标题会被 CommonMark 当作缩进代码（`<pre><code>    标题`），
    /// 这里锁死正确形态，防止夹具/解析回归。
    #[test]
    fn admonition_marker_on_own_line_keeps_title_paragraph() {
        let body = body_of("> [!NOTE]\n> 标题\n>\n> 正文\n");
        assert!(body.contains("<p>标题</p>"), "标题应为段落：{body}");
        assert!(body.contains("<p>正文</p>"), "正文应为段落：{body}");
        assert!(
            !body.contains("<pre><code>"),
            "标题/正文不得被渲染为缩进代码块：{body}"
        );
    }

    /// 标题尾缀 `{#id}`：作为标题 id，且不出现在可见文本；正文中的 `{#…}` 不受影响。
    #[test]
    fn heading_trailing_id_becomes_anchor_and_stays_hidden() {
        let body = body_of("## 安装 {#install}\n");
        assert!(
            body.contains("<h2 id=\"install\">安装</h2>"),
            "标题尾缀应转为 id 并从可见文本移除：{body}"
        );
        assert!(!body.contains("{#install}"), "{body}");

        let body = body_of("正文里的 {#keep} 保持原样\n\n# 标题 {#tid}\n");
        assert!(
            body.contains("{#keep}"),
            "正文中的普通花括号不得被吞：{body}"
        );
        assert!(
            body.contains("<h1 id=\"tid\">标题</h1>"),
            "标题 id 应生效：{body}"
        );
    }

    /// 含 TOC 文字的普通段落照常导出（不误伤正文）。
    #[test]
    fn toc_marker_inside_paragraph_is_kept() {
        let body = body_of("说明 [TOC] 的用法\n");
        assert!(
            body.contains("[TOC]"),
            "普通段落中的标记文字不应被吞：{body}"
        );
        assert!(body.contains("<p>"), "{body}");
    }

    /// B3：details 子块导出时仍包在 <details open> 内，嵌套结构闭合正确。
    #[test]
    fn details_children_are_wrapped_in_details() {
        let body = body_of(
            "<details>\n<summary>S</summary>\n## H\n\npara\n\n<details>\n<summary>I</summary>\ninner\n</details>\n</details>\n",
        );
        let open = body.matches("<details open>").count();
        let close = body.matches("</details>").count();
        assert_eq!(open, 2, "嵌套 details 两个开标签：{body}");
        assert_eq!(close, 2, "闭合标签数量与开标签一致：{body}");
        assert!(body.contains("<h2 id=\"h\">H</h2>"), "标题子块：{body}");
        assert!(body.contains("<p>para</p>"), "段落子块：{body}");
        let outer_end = body.rfind("</details>").unwrap();
        assert!(
            body.find("<p>inner</p>").unwrap() < outer_end,
            "嵌套正文应在外层闭合前输出：{body}"
        );
    }

    #[test]
    fn inline_abbr_title_entity_is_not_double_escaped() {
        // TASK04-D007：作者已写好的实体只做一次处理，不得变成 `&amp;amp;`。
        let body = body_of("<abbr title=\"A &amp; B\">AB</abbr>\n");
        assert_eq!(body, "<p><abbr title=\"A &amp; B\">AB</abbr></p>\n");
        // 裸 `&` 仍必须转义为实体。
        let body = body_of("<abbr title=\"A & B\">AB</abbr>\n");
        assert_eq!(body, "<p><abbr title=\"A &amp; B\">AB</abbr></p>\n");
    }

    #[test]
    fn inline_details_open_attribute_is_exported() {
        // TASK04-D008：行内 `<details open>` 的布尔属性在导出件中保留。
        let body = body_of("before <details open><summary>Sum</summary>body</details> after\n");
        assert!(
            body.contains("<details open><summary>Sum</summary>"),
            "实际输出: {body}"
        );
        assert!(!body.contains("<details >"), "不得产生空属性: {body}");
    }

    #[test]
    fn heading_and_paragraph_inlines() {
        // 逐字节期望按 pulldown-cmark 0.13 默认输出手工核算：ATX → <h1>…</h1>\n；
        // 段落 → <p>…</p>\n；** → <strong>；` → <code>
        // 标题改为手写输出并带 slug 锚点（id 由标题文本去重得到，见 heading_slugs）
        assert_eq!(
            body_of("# Hi\n\nplain **b** and `c`\n"),
            "<h1 id=\"hi\">Hi</h1>\n<p>plain <strong>b</strong> and <code>c</code></p>\n"
        );
    }

    #[test]
    fn fenced_code_escapes_html() {
        assert_eq!(
            body_of("```\nif a < b {}\n```\n"),
            "<pre><code>if a &lt; b {}\n</code></pre>\n"
        );
    }

    #[test]
    fn fenced_code_language_class_preserves_rust_alias_and_unknown_language() {
        for (lang, marker) in [
            ("rust", "let rust = 1;"),
            ("rs", "let alias = 1;"),
            ("not-a-known-language", "let unknown = 1;"),
        ] {
            let body = body_of(&format!("```{lang}\n{marker}\n```\n"));
            assert!(
                body.contains(&format!("<code class=\"language-{lang}\">{marker}")),
                "语言语义应保留：{body}"
            );
            assert!(!body.contains("<script"), "未知语言不得产生脚本：{body}");
        }
    }

    #[test]
    fn fenced_code_language_attribute_is_escaped() {
        let body = body_of("```unknown\"><script>alert(1)</script>\nlet x = 1;\n```\n");
        assert!(
            !body.contains("<script>"),
            "info string 不得注入标签：{body}"
        );
        assert!(
            body.contains("&quot;&gt;&lt;script&gt;"),
            "语言名应转义：{body}"
        );
        assert!(body.contains("let x = 1;"), "代码正文须保留：{body}");
    }

    #[test]
    fn strikethrough_exports_as_del() {
        // GFM 扩展显式开启：~~ → <del>
        assert_eq!(
            body_of("done ~~gone~~ keep\n"),
            "<p>done <del>gone</del> keep</p>\n"
        );
    }

    // ===== N3c：`==高亮==` 三通道 =====

    #[test]
    fn highlight_exports_as_mark() {
        assert_eq!(body_of("a ==hi== b\n"), "<p>a <mark>hi</mark> b</p>\n");
        // 行内语法仍生效：粗体/代码在 mark 内继续解析
        assert_eq!(
            body_of("==**粗** `c`==\n"),
            "<p><mark><strong>粗</strong> <code>c</code></mark></p>\n"
        );
    }

    #[test]
    fn highlight_in_heading_and_table() {
        assert_eq!(body_of("# ==T==\n"), "<h1 id=\"t\"><mark>T</mark></h1>\n");
        let table = body_of("| a |\n| --- |\n| ==x== |\n");
        assert!(
            table.contains("<td><mark>x</mark></td>"),
            "实际输出: {table}"
        );
    }

    #[test]
    fn highlight_escapes_non_whitelisted_html() {
        let body = body_of("==<script>alert(1)</script>==\n");
        assert!(
            body.contains("<mark>&lt;script&gt;alert(1)&lt;/script&gt;</mark>"),
            "实际输出: {body}"
        );
        assert!(!body.contains("<script>"), "禁止裸脚本进导出: {body}");
    }

    #[test]
    fn highlight_roundtrip_is_byte_identical() {
        let src = "# ==标题==\n\n> ==引用==\n\n- ==项==\n\n| a |\n| --- |\n| ==格== |\n";
        let s = Session::open(src);
        assert_eq!(s.serialize(), src, "往返字节差必须为 0");
    }

    // ===== N3b：Callout 导出 =====

    #[test]
    fn gfm_alert_exports_typed_callout_div() {
        let body = body_of("> [!NOTE]\n> 注意事项\n");
        // 视觉 wave 1：内置五类的强调色交给导出 CSS（`.callout-note`），
        // HTML 只带语义类名——深色/HC 因此能拿到按主题提亮的色值。
        assert!(
            body.starts_with("<div class=\"callout callout-note\">"),
            "实际输出: {body}"
        );
        assert!(
            !body.contains("border-left:4px"),
            "竖条几何必须归 CSS（rail = 3px），不得再内联: {body}"
        );
        assert!(
            body.contains("<p class=\"callout-title\">i Note</p>"),
            "标题只带语义类名: {body}"
        );
        assert!(body.contains("注意事项"), "{body}");
        assert!(!body.contains("[!NOTE]"), "不得露出标记: {body}");
        assert!(
            !body.contains("<blockquote>"),
            "callout 不输出 blockquote: {body}"
        );
    }

    #[test]
    fn all_five_alert_types_have_own_class_and_color() {
        for (ty, class) in [
            ("NOTE", "note"),
            ("TIP", "tip"),
            ("IMPORTANT", "important"),
            ("WARNING", "warning"),
            ("CAUTION", "caution"),
        ] {
            let body = body_of(&format!("> [!{ty}]\n> x\n"));
            assert!(
                body.starts_with(&format!("<div class=\"callout callout-{class}\">")),
                "{ty}: {body}"
            );
            // 颜色不再内联（否则深色导出会保留浅色锚点）；类名即颜色入口。
            assert!(!body.contains("style="), "{ty}: 不得内联色值: {body}");
        }
    }

    #[test]
    fn custom_callout_uses_config_label_color_and_class() {
        let reg = veil_core::CalloutRegistry::from_json(
            r##"[{"name":"FIXME","label":"待修复","color":"#c00","icon":"!"}]"##,
        );
        let s = Session::open_with_callouts("> [!FIXME]\n> 内容\n", &reg);
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        let body = html.split_once("<body>\n").unwrap().1;
        assert!(
            body.contains("<div class=\"callout callout-fixme\""),
            "{body}"
        );
        // 自定义色无法预置在主题 CSS 里：以内联 `--cal` + 10% tint 下发。
        assert!(
            body.contains("style=\"--cal:#cc0000;background:rgba(204,0,0,0.10)\""),
            "{body}"
        );
        assert!(body.contains("! 待修复"), "{body}");
        assert!(body.contains("内容"), "{body}");
        assert!(!body.contains("[!FIXME]"), "{body}");
    }

    #[test]
    fn unknown_callout_falls_back_to_blockquote_without_marker() {
        let body = body_of("> [!BOGUS]\n> body\n");
        assert!(body.starts_with("<blockquote>"), "回退普通引用: {body}");
        assert!(body.contains("body"), "{body}");
        assert!(!body.contains("[!BOGUS]"), "不得显示裸标记: {body}");
        assert!(!body.contains("callout"), "{body}");
    }

    #[test]
    fn callout_roundtrip_is_byte_identical() {
        let src = "> [!NOTE]\n> n\n\n> [!WARNING]\n> w\n";
        let s = Session::open(src);
        assert_eq!(s.serialize(), src);
    }

    #[test]
    fn bare_links_export_as_anchors() {
        // GFM 自动链接扩展：`www.` 补 http、裸邮箱补 mailto；
        // URL 中的 `&` 在 href 与可见文本里都必须转义。
        // 非白名单 scheme（ftp 等）只保留可见文本，不产出 `<a>`。
        assert_eq!(
            body_of("Visit www.a.com/x, or ftp://a.b/c\n"),
            "<p>Visit <a href=\"http://www.a.com/x\">www.a.com/x</a>, or \
             ftp://a.b/c</p>\n"
        );
        assert_eq!(
            body_of("mail foo@bar.baz\n"),
            "<p>mail <a href=\"mailto:foo@bar.baz\">foo@bar.baz</a></p>\n"
        );
        assert_eq!(
            body_of("www.a.com/?a=1&b=2\n"),
            "<p><a href=\"http://www.a.com/?a=1&amp;b=2\">www.a.com/?a=1&amp;b=2</a></p>\n"
        );
        // 代码段与显式链接不受影响（后者链接文本照旧、目标不被改写）
        assert_eq!(
            body_of("`www.a.com` and [t](u)\n"),
            "<p><code>www.a.com</code> and <a href=\"u\">t</a></p>\n"
        );
    }

    #[test]
    fn bare_link_in_table_cell_exported() {
        // 表格单元格的行内节点不在 block_inlines 上，导出侧需单独收集
        assert_eq!(
            body_of("| a |\n| - |\n| www.a.com |\n"),
            "<table><thead><tr><th>a</th></tr></thead><tbody>\n\
             <tr><td><a href=\"http://www.a.com\">www.a.com</a></td></tr>\n\
             </tbody></table>\n"
        );
    }

    #[test]
    fn task_list_exports_as_checkbox_input() {
        // GFM 任务列表：`[ ]` / `[x]` → checkbox input（pulldown 原生输出带换行）
        assert_eq!(
            body_of("- [ ] todo\n- [x] done\n"),
            "<ul>\n<li><input disabled=\"\" type=\"checkbox\"/>\ntodo</li>\n<li><input disabled=\"\" type=\"checkbox\" checked=\"\"/>\ndone</li>\n</ul>\n"
        );
    }

    #[test]
    fn gfm_table_renders_as_html_table() {
        // pulldown-cmark 0.13.5 表格输出逐字节核算：对齐写 style，thead/tbody 分行位置固定
        assert_eq!(
            body_of("| a | b |\n| :-- | --: |\n| 1 | 2 |\n"),
            "<table><thead><tr><th style=\"text-align: left\">a</th><th style=\"text-align: right\">b</th></tr></thead><tbody>\n<tr><td style=\"text-align: left\">1</td><td style=\"text-align: right\">2</td></tr>\n</tbody></table>\n"
        );
    }

    #[test]
    fn quoted_gfm_table_nests_inside_blockquote() {
        let body = body_of("> | a | b |\n> | :-- | --: |\n> | 1 | 2 |\n");
        assert!(body.starts_with("<blockquote>"), "实际输出: {body}");
        let open = body.find("<table>").expect("引用内应输出表格");
        let close = body.find("</blockquote>").expect("应有引用闭合");
        assert!(open < close, "<table> 必须在 <blockquote> 内：{body}");
        assert!(body.contains("text-align: left") && body.contains("text-align: right"));
        assert!(!body.contains("| ---"), "分隔行不得出现在导出中：{body}");
    }

    #[test]
    fn list_item_table_exports_as_table() {
        let body = body_of("- | a | b |\n  | --- | --- |\n  | 1 | 2 |\n");
        assert!(
            body.contains("<table>"),
            "列表项内表格应输出 <table>：{body}"
        );
        assert!(body.contains("<li>"), "应保留列表项包裹：{body}");
    }

    #[test]
    fn details_child_table_stays_inside_details() {
        let body = body_of("<details>\n<summary>S</summary>\n| a |\n| --- |\n| 1 |\n</details>\n");
        assert!(
            body.contains("<details open><summary>S</summary>"),
            "{body}"
        );
        let open = body.find("<table>").expect("details 内应输出表格");
        let close = body
            .rfind("</details>")
            .expect("B2：子表格后应补 details 闭合");
        assert!(open < close, "<table> 必须在 <details> 内：{body}");
    }

    #[test]
    fn adjacent_list_items_merge_into_single_list() {
        // 逐项独立解析会碎裂为多个 <ul>；合并连续列表项后为单一列表（切片 12）
        assert_eq!(
            body_of("- a\n- b\n"),
            "<ul>\n<li>a</li>\n<li>b</li>\n</ul>\n"
        );
        // 空行分隔仍属同一（松散）列表：不得拆成两个 <ul>
        assert_eq!(
            body_of("- a\n\n- b\n"),
            "<ul>\n<li>\n<p>a</p>\n</li>\n<li>\n<p>b</p>\n</li>\n</ul>\n"
        );
        // 有序列表编号连续呈现（拆分将重置为 1）
        assert_eq!(
            body_of("1. a\n2. b\n"),
            "<ol>\n<li>a</li>\n<li>b</li>\n</ol>\n"
        );
    }

    #[test]
    fn blockquote_and_thematic_break_export() {
        assert_eq!(
            body_of("> a\n> b\n"),
            "<blockquote>\n<p>a\nb</p>\n</blockquote>\n"
        );
        assert_eq!(body_of("---\n"), "<hr />\n");
    }

    #[test]
    fn export_has_no_remote_resources() {
        // 单文件自包含是离线编辑器的硬约束：不得引入任何 http(s) 资源或 @import
        for style in [ExportStyle::default(), dark_style()] {
            let html = html_of(&Session::open("# T\n\n[a](b.md)\n"), &style, &font(), None);
            assert!(!html.contains("src=\"http"), "不得引用远程图片/脚本");
            assert!(!html.contains("href=\"http"), "不得引用远程样式/链接");
            assert!(!html.contains("@import"), "不得 @import 远程样式表");
            assert!(!html.contains("http"), "实际输出: {html}");
        }
    }

    // ===== 标题锚点 =====

    #[test]
    fn heading_slugs_are_document_scoped_and_deduped() {
        // 英文小写、中文原样、重名追加 -1、标点丢弃；闭合 `#` 序列不进入内容
        assert_eq!(
            body_of("# Hello World\n\n## 安装 ##\n\n# Hello World\n\n### a.b:c;d\n"),
            "<h1 id=\"hello-world\">Hello World</h1>\n<h2 id=\"安装\">安装</h2>\n<h1 id=\"hello-world-1\">Hello World</h1>\n<h3 id=\"abcd\">a.b:c;d</h3>\n"
        );
    }

    #[test]
    fn heading_inlines_render_inside_anchor() {
        // slug 取自可见文本（Bold c → bold-c），行内格式仍由 pulldown 渲染
        assert_eq!(
            body_of("# **Bold** `c`\n"),
            "<h1 id=\"bold-c\"><strong>Bold</strong> <code>c</code></h1>\n"
        );
    }

    #[test]
    fn setext_heading_gets_slug() {
        // 内容行与下划线行同属一块：渲染只取内容行，id 与 ATX 同一 slug 规则
        assert_eq!(body_of("标题\n===\n"), "<h1 id=\"标题\">标题</h1>\n");
    }

    #[test]
    fn ordered_list_marker_in_heading_stays_literal_text() {
        // 标题内容只有行内语义：`1. 正文段落` 不得被 pulldown 当成有序列表
        assert_eq!(
            body_of("## 1. 正文段落\n"),
            "<h2 id=\"1-正文段落\">1. 正文段落</h2>\n"
        );
        // 多行 Setext（中置 FrontMatter 场景）同样逐行按行内渲染，不产生列表
        let body = body_of("标题: 中文标题\n作者: 张三\n---\n");
        assert!(
            body.contains("中文标题") && body.contains("张三"),
            "实际输出: {body}"
        );
        assert!(!body.contains("<ol>"), "实际输出: {body}");
    }

    #[test]
    fn anchor_href_is_preserved_and_javascript_rejected() {
        // 白名单 `<a>` 的 href 必须保留（预览/导出同源）
        assert_eq!(
            body_of("<a href=\"https://example.com\">链接</a>\n"),
            "<p><a href=\"https://example.com\">链接</a></p>\n"
        );
        // javascript: 仍被解析层置空：标签保留、目标不输出
        let body = body_of("<a href=\"javascript:alert(1)\">x</a>\n");
        assert_eq!(body, "<p><a>x</a></p>\n");
        assert!(!body.contains("javascript"), "实际输出: {body}");
    }

    #[test]
    fn crossed_inline_tags_export_as_escaped_literal() {
        // 交叉标签（<kbd><mark>…</kbd></mark>）整段按字面显示，不得漏出孤立闭标签
        let body = body_of("交叉标签：<kbd><mark>交叉</kbd></mark> 应原样显示。\n");
        assert!(
            body.contains("&lt;kbd&gt;&lt;mark&gt;交叉&lt;/kbd&gt;&lt;/mark&gt;"),
            "实际输出: {body}"
        );
        assert!(!body.contains("<kbd>"), "实际输出: {body}");
        assert!(!body.contains("</mark>"), "实际输出: {body}");
    }

    #[test]
    fn inline_semantic_tags_keep_sanitized_style() {
        // 用户真机缺陷：<strong style="color:red">VISUAL</strong> 必须原样保留语义标签，
        // 且 style 只保留白名单声明。
        let body = body_of("<strong style=\" color: red\">VISUAL</strong>\n");
        assert!(
            body.contains("<strong style=\"color:red\">VISUAL</strong>"),
            "实际输出: {body}"
        );
        assert!(
            !body.contains("position") && !body.contains("url("),
            "实际输出: {body}"
        );
        // 注入声明逐条丢弃，合法声明保留；不得出现 javascript:/position/url(
        let body = body_of(
            "<span style=\"color:red;position:fixed;background-image:url(javascript:x)\">x</span>\n",
        );
        assert!(
            body.contains("<span style=\"color:red\">x</span>"),
            "实际输出: {body}"
        );
        for bad in ["javascript:", "position", "url(", "expression"] {
            assert!(!body.contains(bad), "输出不应含 {bad}: {body}");
        }
    }

    /// 契约 §6.3：`Style.bg`（作者 `background-color`）是内容色，导出必须保留。
    /// 屏幕侧由 `view/layout_engine.rs` 产出 `UnderKind::StyleBg` 并以不透明色绘制
    /// （`view/layout_inline_tests.rs::inline_html_style_bg_and_underline_decorations`
    /// 锁定）。本用例锁定导出侧，两侧都保留才算「所见即所得」。
    #[test]
    fn inline_background_color_is_preserved_on_export() {
        let body = body_of("<span style=\"background-color:#ff0000\">x</span>\n");
        assert!(
            body.contains("<span style=\"background-color:#ff0000\">x</span>"),
            "作者底色必须在导出件中保留: {body}"
        );
        // 与 mark 叠加：导出侧 inline style 优先于 mark 的主题底色，底色不丢失
        let body = body_of("<mark style=\"background-color:#00ff00\">m</mark>\n");
        assert!(
            body.contains("<mark style=\"background-color:#00ff00\">m</mark>"),
            "mark 上的作者底色必须在导出件中保留: {body}"
        );
        // 与 markdown 高亮（== == → <mark>）叠加同样保留
        let body = body_of("a <mark style=\"background-color:#0000ff\">b</mark> c\n");
        assert!(
            body.contains("<mark style=\"background-color:#0000ff\">b</mark>"),
            "实际输出: {body}"
        );
    }

    #[test]
    fn block_html_strips_scripts_styles_and_embeds() {
        // DEF-T11-001：块级原始 HTML 不得原样交给 push_html。
        let body = body_of(
            "<script>alert(1)</script>\n\n<style>body{display:none}</style>\n\n\
             <iframe src=\"https://evil/x\"></iframe>\n\n<object data=\"file:///C:/x\"></object>\n\n\
             <embed src=\"data:text/html;base64,AA\">\n\n\
             <form action=\"https://evil\"><input value=\"x\"></form>\n\n\
             <textarea>do not submit</textarea>\n",
        );
        for bad in [
            "<script",
            "</script",
            "<style",
            "<iframe",
            "<object",
            "<embed",
            "<form",
            "<textarea",
        ] {
            assert!(!body.contains(bad), "不应含 {bad}: {body}");
        }
        for leaked in ["alert(1)", "display:none", "do not submit"] {
            assert!(!body.contains(leaked), "危险标签内容须整段剥除: {body}");
        }
    }

    #[test]
    fn block_html_keeps_whitelisted_tags_with_safe_attrs() {
        // 块级白名单标签保留语义；on* 与危险 style 声明被剥除。
        let body = body_of(
            "<pre class=\"x\" onclick=\"alert(1)\" style=\"color:red;position:fixed\">a < b</pre>\n",
        );
        assert!(
            body.contains("<pre class=\"x\" style=\"color:red\">"),
            "{body}"
        );
        assert!(!body.contains("onclick"), "{body}");
        assert!(!body.contains("position"), "{body}");
        assert!(body.contains("a &lt; b"), "正文须转义: {body}");
        assert!(body.contains("</pre>"), "闭标签须保留: {body}");
        // 注释与声明整体丢弃，不残留隐藏载体。
        let body = body_of("<!-- <script>alert(1)</script> -->\n\n<!DOCTYPE html>\n");
        assert!(!body.contains("<script"), "{body}");
        assert!(!body.contains("DOCTYPE"), "{body}");
    }

    #[test]
    fn dangerous_link_schemes_are_stripped_from_export() {
        // DEF-T11-002：Markdown 链接、行内 <a>、图片目标与引用式定义统一过滤。
        let body = body_of(
            "[JS](javascript:alert(1))\n[JS mixed](JaVaScRiPt:alert(1))\n\
             [entity](javascript&#58;alert(1))\n[data](data:text/html;base64,AA)\n\
             [file](file:///C:/x)\n[vb](vbscript:MsgBox(1))\n\
             [ws](java%0ascript:alert(1))\n\n\
             <a href=\"javascript:alert(1)\">html</a>\n\n\
             ![img](javascript:alert(1))\n",
        );
        let lower = body.to_ascii_lowercase();
        for bad in ["javascript:", "data:", "file:", "vbscript:"] {
            assert!(!lower.contains(bad), "不应含 {bad}: {body}");
        }
        assert!(body.contains(">html</a>"), "标签文字保留: {body}");
    }

    #[test]
    fn safe_link_schemes_and_relative_targets_are_preserved() {
        let body = body_of(
            "[a](https://example.com/x) [b](mailto:a@b.c) [c](tel:+123) \
             [d](#install) [e](img/a.png)\n",
        );
        for good in [
            "href=\"https://example.com/x\"",
            "href=\"mailto:a@b.c\"",
            "href=\"tel:+123\"",
            "href=\"#install\"",
            "href=\"img/a.png\"",
        ] {
            assert!(body.contains(good), "应保留 {good}: {body}");
        }
    }

    #[test]
    fn dangerous_reference_link_definition_is_stripped() {
        // 引用式目标的 href 由 pulldown 从定义处生成，须在成品标签上复核。
        let body = body_of("[x][r]\n\n[r]: javascript:alert(1)\n");
        assert!(
            !body.to_ascii_lowercase().contains("javascript:"),
            "实际输出: {body}"
        );
        assert!(body.contains('x'), "可见文字保留: {body}");
    }

    #[test]
    fn anchor_href_matches_heading_id() {
        // ASCII 目标可与 id 逐字对照；中文 id 保持原样（pulldown 会对 URL 做
        // 百分号编码，浏览器按 URL 规则解码后仍命中同一锚点）。
        let body = body_of("[go](#install)\n\n## Install\n");
        assert!(body.contains("href=\"#install\""), "实际输出: {body}");
        assert!(body.contains("id=\"install\""), "实际输出: {body}");
        let cn = body_of("## 安装\n");
        assert!(cn.contains("id=\"安装\""), "实际输出: {cn}");
    }

    // ===== 脚注导出 =====

    #[test]
    fn single_footnote_renders_ref_and_section() {
        let body = body_of("文本[^1]\n\n[^1]: 说明\n");
        assert!(
            body.contains("<sup class=\"fnref\"><a href=\"#fn-1\" id=\"fnref-1\">[1]</a></sup>"),
            "实际输出: {body}"
        );
        assert!(
            body.contains(
                "<section class=\"footnotes\">\n<hr>\n<ol>\n<li id=\"fn-1\"><p>说明 <a class=\"fnback\" href=\"#fnref-1\">↩</a></p></li>\n</ol>\n</section>\n"
            ),
            "实际输出: {body}"
        );
        // 引用与定义前缀都被消耗，正文中不得再有原始标记
        assert!(!body.contains("[^1]"), "实际输出: {body}");
    }

    #[test]
    fn footnotes_number_by_first_reference_and_dedupe_anchors() {
        // 首次引用顺序：b=1、a=2；b 的第二次引用 id 加 -2 后缀，回跳仍指首次
        let body = body_of("a[^b] b[^a] c[^b]\n\n[^a]: A\n[^b]: B\n");
        assert_eq!(
            body.matches("id=\"fnref-1\"").count(),
            1,
            "实际输出: {body}"
        );
        assert!(body.contains("id=\"fnref-1-2\""), "实际输出: {body}");
        assert!(body.contains("href=\"#fnref-1\""), "实际输出: {body}");
        assert!(
            body.contains(
                "<li id=\"fn-1\"><p>B <a class=\"fnback\" href=\"#fnref-1\">↩</a></p></li>"
            ),
            "实际输出: {body}"
        );
        assert!(
            body.contains(
                "<li id=\"fn-2\"><p>A <a class=\"fnback\" href=\"#fnref-2\">↩</a></p></li>"
            ),
            "实际输出: {body}"
        );
        let first = body.find("<li id=\"fn-1\">").unwrap();
        let second = body.find("<li id=\"fn-2\">").unwrap();
        assert!(first < second, "脚注须按编号升序: {body}");
        assert!(!body.contains("[^"), "实际输出: {body}");
    }

    #[test]
    fn undefined_footnote_ref_stays_literal() {
        // core 会给引用编号，但没有定义就无法产出条目：保留原文、不产生断链
        let body = body_of("无定义 [^ghost]\n");
        assert!(body.contains("[^ghost]"), "实际输出: {body}");
        assert!(!body.contains("footnotes"), "实际输出: {body}");
    }

    #[test]
    fn footnote_ref_inside_code_is_not_replaced() {
        // core 不在代码跨度/围栏内产出 FootnoteRef，源码中的同名文本必须原样保留
        let body = body_of("```\n[^1]\n```\n\n[^1]: x\n");
        assert!(body.contains("[^1]"), "实际输出: {body}");
        assert!(!body.contains("footnotes"), "实际输出: {body}");
        // 代码跨度同理：core 只产出 Code 节点，不得按区间误替换
        let inline = body_of("`[^1]`\n\n[^1]: x\n");
        assert!(inline.contains("<code>[^1]</code>"), "实际输出: {inline}");
        assert!(!inline.contains("footnotes"), "实际输出: {inline}");
    }

    #[test]
    fn unreferenced_footnote_definition_is_not_exported() {
        let body = body_of("[^unused]: 未引用\n\n普通段落\n");
        assert!(!body.contains("未引用"), "实际输出: {body}");
        assert!(!body.contains("footnotes"), "实际输出: {body}");
        assert!(body.contains("<p>普通段落</p>"), "实际输出: {body}");
    }

    #[test]
    fn footnote_definition_renders_inline_formatting() {
        // 定义正文仍经 pulldown 解析：**粗** → <strong>，返回链接落在段落末尾
        let body = body_of("x[^1]\n\n[^1]: **粗** 体\n");
        assert!(
            body.contains(
                "<p><strong>粗</strong> 体 <a class=\"fnback\" href=\"#fnref-1\">↩</a></p>"
            ),
            "实际输出: {body}"
        );
    }

    #[test]
    fn multiline_footnote_definition_continues_paragraph() {
        // 续行在源码里须缩进 4 列；导出剥掉该缩进后继续同一段落，
        // 否则 pulldown 会把它当作缩进代码块输出 <pre>。
        let body = body_of("x[^1]\n\n[^1]: 第一行\n    第二行\n");
        assert!(
            body.contains("<p>第一行\n第二行 <a class=\"fnback\" href=\"#fnref-1\">↩</a></p>"),
            "实际输出: {body}"
        );
        assert!(!body.contains("<pre>"), "实际输出: {body}");
    }

    #[test]
    fn footnote_export_stays_self_contained() {
        let s = Session::open("x[^1]\n\n[^1]: **粗**\n");
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        assert!(!html.contains("http"), "实际输出: {html}");
        assert!(
            html.contains(".fnref a{text-decoration:none}"),
            "实际输出: {html}"
        );
        assert!(html.contains(".footnotes{"), "实际输出: {html}");
    }

    #[derive(Default)]
    struct MemStore {
        files: Rc<RefCell<HashMap<PathBuf, Vec<u8>>>>,
    }
    impl FileStore for MemStore {
        fn load(&mut self, path: &Path) -> Result<Vec<u8>, UiError> {
            self.files.borrow().get(path).cloned().ok_or_else(|| {
                UiError::io_path(path, std::io::Error::from(std::io::ErrorKind::NotFound))
            })
        }
        fn save(&mut self, path: &Path, data: &[u8]) -> Result<(), UiError> {
            self.files
                .borrow_mut()
                .insert(path.to_path_buf(), data.to_vec());
            Ok(())
        }
    }

    #[test]
    fn exporter_writes_sibling_html_via_atomic_store() {
        let store = MemStore::default();
        let files = store.files.clone();
        let mut e = HtmlExporter {
            font: font(),
            store: Box::new(store),
        };
        let s = Session::open("# T\n");
        let style = ExportStyle::default();
        let got = e
            .export_html(&s, style, Some(Path::new("dir/a.md")), None, None)
            .unwrap();
        assert_eq!(got, PathBuf::from("dir/a.html")); // 同名换扩展名
        let bytes = files.borrow()[Path::new("dir/a.html")].clone();
        assert_eq!(
            String::from_utf8(bytes).unwrap(),
            html_of(&s, &style, &font(), None)
        ); // 落盘内容 = html_of 输出
    }

    #[test]
    fn exporter_rejects_draft_without_writing() {
        let store = MemStore::default();
        let files = store.files.clone();
        let mut e = HtmlExporter {
            font: font(),
            store: Box::new(store),
        };
        let s = Session::open("x\n");
        assert!(e
            .export_html(&s, ExportStyle::default(), None, None, None)
            .is_err()); // 草稿：可读错误
        assert!(files.borrow().is_empty()); // 无半截产物
    }

    #[test]
    fn exporter_writes_to_explicit_target_for_draft() {
        let store = MemStore::default();
        let files = store.files.clone();
        let mut e = HtmlExporter {
            font: font(),
            store: Box::new(store),
        };
        let s = Session::open("x\n");
        // 草稿无源路径，但用户已在对话框选定目标：按目标落盘
        let got = e
            .export_html(
                &s,
                ExportStyle::default(),
                None,
                Some(Path::new("out/draft.html")),
                None,
            )
            .unwrap();
        assert_eq!(got, PathBuf::from("out/draft.html"));
        assert_eq!(files.borrow().len(), 1);
    }

    #[test]
    fn front_matter_is_hidden_from_export() {
        // DEF-T09-DEEP-001：元数据不得变成 <hr> + 正文标题。
        let body = body_of("---\ntitle: 标题\ntags: [a, b]\n---\n正文\n");
        assert!(!body.contains("title:"), "实际输出: {body}");
        assert!(!body.contains("<hr"), "实际输出: {body}");
        assert!(!body.contains("tags:"), "实际输出: {body}");
        assert!(body.contains("<p>正文</p>"), "正文须保留: {body}");
    }

    #[test]
    fn link_ref_defs_prefix_keeps_indented_code_block() {
        // DEF/CASE-ADJB-086/239：跨块引用定义被收集为 `defs` 前缀时，若与缩进代码
        // 行直接拼接（`[乙]: url\n    甲`），pulldown 会把 `    甲` 当作定义段落的
        // 懒续行（缩进代码不能打断段落），IndentedCode 降级为 `<p>`。修复后定义与
        // 正文之间补空行，缩进代码仍是独立块。
        let body = body_of("[乙]: https://e.test/乙\n\n    甲\n");
        assert!(body.contains("<pre>"), "缩进代码须保留 <pre>：{body}");
        assert!(body.contains("<code>"), "缩进代码须保留 <code>：{body}");
        let pre = body.find("<pre>").expect("应有 <pre>");
        let label = body.find('甲').expect("应有可见文本 甲");
        assert!(label > pre, "甲 须落在代码块内：{body}");
        assert!(!body.contains("<p>甲</p>"), "不得降级为段落：{body}");
    }

    #[test]
    fn adjacent_highlights_export_two_marks() {
        // CASE-ADJI-184：4 连等号边界修复后，`==甲====乙==` 应导出两个 `<mark>`。
        let body = body_of("==甲====乙==\n");
        assert_eq!(body.matches("<mark>").count(), 2, "应为两个 <mark>：{body}");
        assert!(body.contains("<mark>甲</mark>"), "甲 应在 mark 内：{body}");
        assert!(body.contains("<mark>乙</mark>"), "乙 应在 mark 内：{body}");
    }

    #[test]
    fn export_target_increments_on_collision() {
        // DEF-T09-004：重名导出递增命名，不替换既有文件。
        let dir = temp_dir("increment");
        let first = dir.join("doc.html");
        std::fs::write(&first, b"old").unwrap();
        assert_eq!(unique_file_path(&first), dir.join("doc (2).html"));
        std::fs::write(dir.join("doc (2).html"), b"old2").unwrap();
        assert_eq!(unique_file_path(&first), dir.join("doc (3).html"));

        let mut e = HtmlExporter {
            font: font(),
            store: Box::new(MemStore::default()),
        };
        let got = e
            .export_html(
                &Session::open("x\n"),
                ExportStyle::default(),
                None,
                Some(&first),
                None,
            )
            .unwrap();
        assert_eq!(got, dir.join("doc (3).html"));
        assert_eq!(std::fs::read(&first).unwrap(), b"old", "既有文件不得被替换");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
