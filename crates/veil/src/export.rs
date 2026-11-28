//! HTML 导出（切片 7）：正文交 `veil_core::html` 唯一 AST→HTML 渲染器。
//! Math 块经 latex-rust → 内嵌 SVG（字形为 path，无外部字体/脚本依赖）；
//! 本模块只负责产品外壳：主题 CSS、图片内嵌/远程剥离、Mermaid 样式占位与警告。
//! 公式渲染失败降级为转义源码 <pre>，绝不中断导出。

use std::cell::RefCell;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use veil_core::html::{render_body, Assets, Options as HtmlOptions};
use veil_core::{percent_decode_path, BlockKind, HtmlTag, InlineKind, InlineNode, Session};
use veil_ui::i18n::{tf, Key};
use veil_ui::type_scale;
use veil_ui::{ExportStyle, Exporter, FileStore};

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

fn head(style: &ExportStyle) -> String {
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

/// 导出侧外置资源：公式 SVG 与 Mermaid 图。
/// Mermaid 内部 `<style>` 先换成占位元素收集，待图片内嵌完成后再按同一前缀恢复。
struct ExportAssets<'a> {
    font: &'a latex_rust::MathFont,
    mermaids: Option<&'a HashMap<veil_core::BlockId, veil_ui::MermaidImage>>,
    styles: RefCell<Vec<String>>,
    prefix: String,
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

/// 行内 HTML 远程图片：解析层把远程地址移出 `src`，渲染后正文已无 URL，
/// 只能回查 AST 才能在导出件顶部给出「远程图片未内联」警告。
fn has_remote_inline_image(session: &Session) -> bool {
    session.blocks().iter().any(|(id, kind, _)| {
        if *kind == BlockKind::Table {
            session.table(*id).is_some_and(|table| {
                table
                    .header
                    .iter()
                    .chain(table.rows.iter().flatten())
                    .any(|cell| inlines_have_remote_image(&cell.inlines))
            })
        } else {
            session
                .block_inlines(*id)
                .is_some_and(|nodes| inlines_have_remote_image(&nodes))
        }
    })
}

fn inlines_have_remote_image(nodes: &[InlineNode]) -> bool {
    nodes.iter().any(|node| match &node.kind {
        InlineKind::HtmlSelfClosed {
            tag: HtmlTag::Img,
            attrs,
        } => attrs.remote_src.is_some(),
        _ => inlines_have_remote_image(&node.children),
    })
}

/// 正文顶部的远程图片警告：中英双语静态文本（导出件脱离应用语言设置，
/// 故不复用 i18n key），保证离线打开时用户知道图片为何缺失。
fn remote_image_warning() -> &'static str {
    concat!(
        "<div class=\"veil-export-warning\" style=\"margin:1em 0;padding:.6em .8em;\
         border:1px solid #d9a441;border-radius:4px;background:#fff8e5;color:#5a4300;\">\n",
        "<strong>远程图片未内联</strong>：本文件包含远程图片，导出时已移除其地址；\
         离线打开时这些图片可能缺失。\n<br>\n",
        "<strong>Remote images not embedded</strong>: remote image sources were removed \
         from this export and may be missing when opened offline.\n",
        "</div>\n"
    )
}

const MERMAID_STYLE_PREFIX: &str = "<veil-mermaid-style-";
const MERMAID_STYLE_CLOSE_PREFIX: &str = "</veil-mermaid-style-";

/// 为本次导出选择源文中不存在的占位前缀，避免用户伪造标签被当成可信 SVG 样式。
fn mermaid_style_prefix(session: &Session) -> String {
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
fn protect_mermaid_styles(svg: &str, styles: &mut Vec<String>, prefix: &str) -> String {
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
fn restore_mermaid_styles(html: &str, styles: &[String], prefix: &str) -> String {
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

/// href 属性值转义（`&` 与引号必须转义，裸 URL 常见 `?a=1&b=2`）。
/// 已是完整字符引用（`&amp;` / `&#38;` / `&#x26;`）的 `&` 保持原样，
/// 输入 `A &amp; B` 不会被二次转义成 `A &amp;amp; B`。
fn escape_attr(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(pos) = rest.find(['&', '"', '<', '>']) {
        out.push_str(&rest[..pos]);
        let tail = &rest[pos..];
        let c = tail.chars().next().unwrap_or('&');
        match c {
            '&' => {
                if let Some(len) = html_entity_len(tail) {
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
/// `&#x1F;`。非法/未闭合返回 None（调用方按裸 `&` 转义）。
fn html_entity_len(s: &str) -> Option<usize> {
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

// =============================================================================
// 图片自包含（DEF-T09-001 / DEF-T09-002）
// =============================================================================

/// 单张图片内嵌上限：超过则不内嵌（避免导出件因单张大图失控）。
const MAX_INLINE_IMAGE_BYTES: u64 = 8 * 1024 * 1024;
/// 全部内嵌图片总量上限：超出的图片降级为 alt-only。
const MAX_INLINE_IMAGE_TOTAL_BYTES: u64 = 24 * 1024 * 1024;

/// 远程图片地址被删除后留下的标记；导出件据它在正文顶部放可见警告，
/// 让「未内联」成为用户看得见的事实，而不是静默丢图。
const REMOTE_IMAGE_MARKER: &str = "<!-- veil blocked remote -->";
/// 非位图 data URI 等可携带脚本的地址被删除后留下的标记（与远程图片区分）。
const BLOCKED_IMAGE_MARKER: &str = "<!-- veil blocked src -->";

/// 图片 `src` 的处置结果。
enum ImageSrc {
    /// 原标签保持不变（无 src、已是安全 data URI、或调用方无基准目录）。
    Keep,
    /// 改写为内嵌 data URI。
    Data(String),
    /// 远程地址：删除 src，绝不产生远程请求。
    BlockedRemote,
    /// 非位图 data URI：删除 src（可携带脚本，不可内联）。
    Blocked,
    /// 本地不可用/超限/格式不支持：删除 src，保留 alt。
    Unavailable,
}

/// 成品 HTML 的 `<img>` 自包含化：远程 src 删除，本地图片按 `base_dir` 内嵌。
/// 只处理标签本身；正文/代码块里的字面 `<img ...>` 文本不受影响。
/// 返回值第二项表示是否剥离过远程地址（供顶部警告判定）。
fn localize_images(html: &str, base_dir: Option<&Path>) -> (String, bool) {
    let b = html.as_bytes();
    let mut out = String::with_capacity(html.len());
    let mut budget = MAX_INLINE_IMAGE_TOTAL_BYTES;
    let mut blocked_remote = false;
    let mut i = 0;
    while i < b.len() {
        if b[i] != b'<' {
            let start = i;
            while i < b.len() && b[i] != b'<' {
                i += 1;
            }
            out.push_str(&html[start..i]);
            continue;
        }
        let Some(end) = tag_end(b, i + 1) else {
            out.push_str(&html[i..]);
            break;
        };
        let inner = &html[i + 1..end - 1];
        let Some(len) = tag_head_len(inner) else {
            out.push_str(&html[i..end]);
            i = end;
            continue;
        };
        if !inner[..len].eq_ignore_ascii_case("img") {
            out.push_str(&html[i..end]);
            i = end;
            continue;
        }
        let attrs = parse_tag_attrs(&inner[len..]);
        let src = attrs
            .iter()
            .find(|(name, _)| name == "src")
            .and_then(|(_, value)| value.as_deref());
        match decide_image_src(src, base_dir, &mut budget) {
            ImageSrc::Keep => out.push_str(&html[i..end]),
            ImageSrc::Data(uri) => out.push_str(&render_img_tag(&attrs, Some(&uri))),
            ImageSrc::BlockedRemote => {
                blocked_remote = true;
                out.push_str(&render_img_tag(&attrs, None));
                out.push(' ');
                out.push_str(REMOTE_IMAGE_MARKER);
            }
            ImageSrc::Blocked => {
                out.push_str(&render_img_tag(&attrs, None));
                out.push(' ');
                out.push_str(BLOCKED_IMAGE_MARKER);
            }
            ImageSrc::Unavailable => {
                out.push_str(&render_img_tag(&attrs, None));
                out.push_str(" <!-- veil image unavailable -->");
            }
        }
        i = end;
    }
    (out, blocked_remote)
}

/// 判定单个图片 src 的处置方式（`budget` 为剩余可内嵌字节数）。
fn decide_image_src(src: Option<&str>, base_dir: Option<&Path>, budget: &mut u64) -> ImageSrc {
    let Some(raw) = src else {
        return ImageSrc::Keep;
    };
    let value = raw.trim();
    if value.is_empty() {
        return ImageSrc::Keep;
    }
    match veil_core::link_scheme(value).as_deref() {
        // 远程资源：导出件不得隐式联网（离线打开也不该产生第三方请求）。
        Some("http" | "https") => ImageSrc::BlockedRemote,
        // 作者已写成 data URI：只接受位图 MIME，SVG 等可携带脚本的一律删除。
        Some("data") => {
            if is_data_image(value) {
                ImageSrc::Keep
            } else {
                ImageSrc::Blocked
            }
        }
        // file:/javascript:/盘符绝对路径等：不读取、不写出，降级为 alt。
        Some(_) => ImageSrc::Unavailable,
        None => {
            let Some(dir) = base_dir else {
                return ImageSrc::Keep;
            };
            let path = dir.join(percent_decode_path(strip_query_fragment(value)));
            let Ok(meta) = std::fs::metadata(&path) else {
                return ImageSrc::Unavailable;
            };
            if !meta.is_file() || meta.len() > MAX_INLINE_IMAGE_BYTES || meta.len() > *budget {
                return ImageSrc::Unavailable;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                return ImageSrc::Unavailable;
            };
            let Some(mime) = image_mime(&bytes) else {
                return ImageSrc::Unavailable;
            };
            *budget -= bytes.len() as u64;
            ImageSrc::Data(format!("data:{mime};base64,{}", base64_encode(&bytes)))
        }
    }
}

/// 按原属性顺序重建 `<img>`：`src` 有值时写内嵌 URI，否则整条省略（alt 仍在）。
fn render_img_tag(attrs: &[(String, Option<String>)], src: Option<&str>) -> String {
    let mut out = String::from("<img");
    for (name, value) in attrs {
        if name == "src" {
            if let Some(uri) = src {
                out.push_str(&format!(" src=\"{}\"", escape_attr(uri)));
            }
            continue;
        }
        match value {
            Some(v) => out.push_str(&format!(" {name}=\"{}\"", escape_attr(v))),
            None => {
                out.push(' ');
                out.push_str(name);
            }
        }
    }
    out.push('>');
    out
}

/// 解析标签属性为 `(小写名, 原始值)`；值已做 HTML 实体还原，重建时统一转义。
fn parse_tag_attrs(attr_src: &str) -> Vec<(String, Option<String>)> {
    let mut out = Vec::new();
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
        let mut value = None;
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
                value = Some(decode_attr(&attr_src[vs..i.min(attr_src.len())]));
                i = (i + 1).min(b.len());
            } else {
                let vs = i;
                while i < b.len() && !matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
                    i += 1;
                }
                value = Some(decode_attr(&attr_src[vs..i]));
            }
        }
        if !name.is_empty() {
            out.push((name, value));
        }
    }
    out
}

/// 还原常见 HTML 实体（属性值解析用；重建时由 `escape_attr` 统一再转义）。
fn decode_attr(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'&' {
            if let Some((ch, used)) = decode_entity(&s[i..]) {
                out.push(ch);
                i += used;
                continue;
            }
        }
        let ch = s[i..].chars().next().unwrap_or('\u{0}');
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

/// 解码 `&#NN;` / `&#xNN;` / `&amp;` 等实体；无法识别返回 None。
fn decode_entity(s: &str) -> Option<(char, usize)> {
    let semi = s[1..].find(';').map(|p| p + 1)?;
    let body = &s[1..semi];
    let ch = if let Some(hex) = body.strip_prefix("#x").or_else(|| body.strip_prefix("#X")) {
        char::from_u32(u32::from_str_radix(hex, 16).ok()?)?
    } else if let Some(dec) = body.strip_prefix('#') {
        char::from_u32(dec.parse::<u32>().ok()?)?
    } else {
        match body {
            "amp" => '&',
            "lt" => '<',
            "gt" => '>',
            "quot" => '"',
            "apos" => '\'',
            _ => return None,
        }
    };
    Some((ch, semi + 1))
}

/// 去掉本地路径上的 `?query` 与 `#fragment`（导出只关心文件本身）。
fn strip_query_fragment(value: &str) -> &str {
    let cut = value.find(['?', '#']).unwrap_or(value.len());
    &value[..cut]
}

/// 按魔数判定位图 MIME；SVG 等文本格式不内嵌（可携带脚本）。
fn image_mime(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        Some("image/png")
    } else if bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        Some("image/jpeg")
    } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        Some("image/gif")
    } else if bytes.len() >= 12 && bytes.starts_with(b"RIFF") && &bytes[8..12] == b"WEBP" {
        Some("image/webp")
    } else if bytes.starts_with(b"BM") && bytes.len() > 26 {
        Some("image/bmp")
    } else {
        None
    }
}

/// `data:image/<位图>;base64,` 判定（大小写不敏感；payload 须为纯 base64）。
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

/// base64 编码（标准字母表，带 `=` 填充）：`base64` crate 的 STANDARD 引擎。
fn base64_encode(bytes: &[u8]) -> String {
    STANDARD.encode(bytes)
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
    ) -> Result<PathBuf, String> {
        let out = match target {
            Some(t) => t.to_path_buf(),
            None => source_path
                .ok_or_else(|| {
                    veil_ui::i18n::t(veil_ui::i18n::Key::ErrExportDraftNoPath).to_string()
                })?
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
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::rc::Rc;

    fn font() -> latex_rust::MathFont {
        latex_rust::MathFont::stix_two_math().unwrap()
    }

    /// 从完整文档中切出 body 段（模板外壳另有钉死测试）。
    fn body_of(md: &str) -> String {
        let s = Session::open(md);
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        let body = html.split_once("<body>\n").unwrap().1;
        body.strip_suffix("</body>\n</html>\n").unwrap().to_string()
    }

    /// 纯 TOC 标记段落是视图指令：导出不输出 `<p>[TOC]</p>`，标题照常输出。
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
    fn base64_encode_matches_rfc4648_vectors() {
        assert_eq!(base64_encode(b""), "");
        assert_eq!(base64_encode(b"f"), "Zg==");
        assert_eq!(base64_encode(b"fo"), "Zm8=");
        assert_eq!(base64_encode(b"foo"), "Zm9v");
        assert_eq!(base64_encode(b"foob"), "Zm9vYg==");
        assert_eq!(base64_encode(b"fooba"), "Zm9vYmE=");
        assert_eq!(base64_encode(b"foobar"), "Zm9vYmFy");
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
        assert!(
            body.starts_with("<div class=\"callout callout-note\" style=\""),
            "实际输出: {body}"
        );
        assert!(body.contains("border-left:4px solid #0969da"), "{body}");
        assert!(body.contains("background:rgba(9,105,218,0.10)"), "{body}");
        assert!(
            body.contains("<p class=\"callout-title\" style=\"color:#0969da;"),
            "{body}"
        );
        assert!(body.contains("i Note"), "图标 + 标签: {body}");
        assert!(body.contains("注意事项"), "{body}");
        assert!(!body.contains("[!NOTE]"), "不得露出标记: {body}");
        assert!(
            !body.contains("<blockquote>"),
            "callout 不输出 blockquote: {body}"
        );
    }

    #[test]
    fn all_five_alert_types_have_own_class_and_color() {
        for (ty, class, color) in [
            ("NOTE", "note", "#0969da"),
            ("TIP", "tip", "#1a7f37"),
            ("IMPORTANT", "important", "#8250df"),
            ("WARNING", "warning", "#9a6700"),
            ("CAUTION", "caution", "#cf222e"),
        ] {
            let body = body_of(&format!("> [!{ty}]\n> x\n"));
            assert!(body.contains(&format!("callout-{class}\"")), "{ty}: {body}");
            assert!(
                body.contains(&format!("border-left:4px solid {color}")),
                "{ty}: {body}"
            );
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
        assert!(body.contains("border-left:4px solid #cc0000"), "{body}");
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
    fn standalone_image_exports_semantic_figure_and_caption() {
        assert_eq!(
            body_of("![示例](img/a.png)\n"),
            "<figure>\n<img src=\"img/a.png\" alt=\"示例\" />\n<figcaption>示例</figcaption>\n</figure>\n"
        );
        let body = body_of("![长 CJK 题注](img/a.png)\n");
        assert!(body.contains("<figure>"), "独立图片应使用 figure：{body}");
        assert!(
            body.contains("<figcaption>长 CJK 题注</figcaption>"),
            "{body}"
        );
    }

    #[test]
    fn inline_and_empty_alt_images_do_not_get_captions() {
        for body in [
            body_of("前文 ![行内图](img/a.png) 后文\n"),
            body_of("![](img/a.png)\n"),
            body_of("![   ](img/a.png)\n"),
        ] {
            assert!(!body.contains("<figure>"), "不得生成独立题注：{body}");
            assert!(
                !body.contains("<figcaption>"),
                "不得生成 figcaption：{body}"
            );
        }
    }

    #[test]
    fn consecutive_standalone_images_each_get_caption() {
        // 与屏幕/PDF 共用内核判定：两个独占段落的图片各自出题注
        let body = body_of("![甲](img/a.png)\n\n![乙](img/b.png)\n");
        assert_eq!(body.matches("<figcaption>").count(), 2, "{body}");
        assert!(body.contains("<figcaption>甲</figcaption>"), "{body}");
        assert!(body.contains("<figcaption>乙</figcaption>"), "{body}");
    }

    #[test]
    fn multiple_images_in_one_paragraph_get_no_caption() {
        // 同段多图（换行或同一行）不派生题注，与屏幕语义一致
        for body in [
            body_of("![甲](img/a.png)\n![乙](img/b.png)\n"),
            body_of("![甲](img/a.png) ![乙](img/b.png)\n"),
        ] {
            assert!(!body.contains("<figcaption>"), "{body}");
        }
    }

    #[test]
    fn fullwidth_image_delimiters_export_as_image() {
        // N1：全角定界符与编辑器同语义（core 已产出 Image 节点），导出不得退化为源码文字
        assert_eq!(
            body_of("![示例]（img/a.png）\n"),
            "<figure>\n<img src=\"img/a.png\" alt=\"示例\" />\n<figcaption>示例</figcaption>\n</figure>\n"
        );
        // 半角/全角混用同样成立
        for md in ["![示例]（img/a.png)\n", "![示例](img/a.png）\n"] {
            let body = body_of(md);
            assert!(
                body.contains("<img src=\"img/a.png\" alt=\"示例\" />"),
                "{md}: {body}"
            );
        }
        // 目标含空格：导出侧改用 `<...>` 形式交给 pulldown，仍须成图
        let body = body_of("![未命名 图]（未命名 图.png）\n");
        assert!(body.contains("<img "), "{body}");
        assert!(body.contains("alt=\"未命名 图\""), "{body}");
        assert!(!body.contains("![未命名"), "不得残留源码语法：{body}");
    }

    #[test]
    fn standalone_html_img_exports_figure_without_relaxing_attribute_whitelist() {
        let body = body_of(
            "<img src=\"img/a.png\" alt=\"安全题注\" onerror=\"alert(1)\" width=\"120\">\n",
        );
        assert!(body.contains("<figure>"), "{body}");
        assert!(body.contains("<figcaption>安全题注</figcaption>"), "{body}");
        assert!(body.contains("width=\"120\""), "{body}");
        assert!(!body.contains("onerror"), "事件属性仍须清理：{body}");
    }

    #[test]
    fn caption_text_and_dangerous_image_scheme_stay_sanitized() {
        let body = body_of("![<script>alert(1)</script>](javascript:alert(1))\n");
        assert!(body.contains("<figcaption>&lt;script&gt;alert(1)&lt;/script&gt;</figcaption>"));
        assert!(!body.contains("<script>"), "题注不得注入脚本：{body}");
        assert!(
            !body.contains("src=\"javascript:"),
            "危险 scheme 仍须清理：{body}"
        );
    }

    #[test]
    fn html_img_explicit_size_exported() {
        // `<img width height>` 的显式尺寸须写回导出 HTML（parse_open_tag 白名单收集）。
        let body = body_of("<img src=\"img/a.png\" alt=\"示例\" width=\"120\" height=\"80\">\n");
        assert!(body.contains("src=\"img/a.png\""), "实际输出: {body}");
        assert!(body.contains("width=\"120\""), "实际输出: {body}");
        assert!(body.contains("height=\"80\""), "实际输出: {body}");
        // 非法值被解析层丢弃 → 导出不得出现 width/height
        let body = body_of("<img src=\"img/a.png\" width=\"100px\">\n");
        assert!(!body.contains("width="), "实际输出: {body}");
        assert!(!body.contains("height="), "实际输出: {body}");
    }

    #[test]
    fn html_img_alignment_exports_figure_class_without_leaking_attr() {
        let body = body_of("<img src=\"img/a.png\" align=\"center\">\n");
        assert!(body.contains("<figure class=\"img-center\">"), "{body}");
        assert!(!body.contains("align="), "对齐属性不得原样泄漏：{body}");
        let body = body_of("<img src=\"img/a.png\" align=\"right\">\n");
        assert!(body.contains("<figure class=\"img-right\">"), "{body}");
        // 行内图片 / 非法值：不改变版式，也不写 align。
        let body = body_of("前文 <img src=\"img/a.png\" align=\"center\"> 后文\n");
        assert!(!body.contains("<figure"), "{body}");
        assert!(!body.contains("align="), "{body}");
        let body = body_of("<img src=\"img/a.png\" align=\"justify\">\n");
        assert!(!body.contains("class=\"img-"), "{body}");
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
    fn math_failure_degrades_to_escaped_source() {
        // 非法命令触发渲染失败 → 转义源码兜底（< > 必须转义）
        let body = body_of("$$\na < b \\notacmd\n$$\n");
        assert_eq!(
            body,
            "<pre class=\"math-source\">a &lt; b \\notacmd</pre>\n"
        );
    }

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
    fn dark_style() -> ExportStyle {
        ExportStyle {
            dark: true,
            bg: [30, 30, 30],
            text: [220, 220, 220],
            muted: [160, 160, 160],
            link: [127, 180, 245],
            code_bg: [40, 40, 40],
            border: [60, 64, 70],
            // `Theme::dark()` 的 mark_bg 与 bg 合成后的呈现色（[122,96,0,179] over [30,30,30]）
            mark_bg: [95, 76, 9],
            danger: [255, 130, 130],
            font_family: None,
        }
    }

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
        let body = body_of("<pre class=\"x\" onclick=\"alert(1)\" style=\"color:red;position:fixed\">a < b</pre>\n");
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
        fn load(&mut self, path: &Path) -> Result<Vec<u8>, String> {
            self.files
                .borrow()
                .get(path)
                .cloned()
                .ok_or_else(|| "文件不存在".to_string())
        }
        fn save(&mut self, path: &Path, data: &[u8]) -> Result<(), String> {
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

    // ===== Task 4：HTML/PDF 导出缺陷回归 =====

    /// 唯一临时目录（带进程/纳秒后缀，避免并行测试互相踩踏）。
    fn temp_dir(tag: &str) -> PathBuf {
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

    /// 最小 PNG 头（导出只做魔数判定，不解码像素）。
    const PNG_HEADER: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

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
    fn remote_image_src_is_not_exported() {
        // DEF-T09-001：远程 URL 不得写入 src，也不得出现在导出件任何位置。
        let body = body_of("![远程](https://example.invalid/p.png)\n");
        assert!(!body.contains("example.invalid"), "实际输出: {body}");
        assert!(!body.contains("src=\"http"), "实际输出: {body}");
        assert!(
            body.contains("<img alt=\"远程\">") && body.contains("<!-- veil blocked remote -->"),
            "须降级为 alt-only: {body}"
        );
    }

    #[test]
    fn remote_inline_img_src_is_not_exported() {
        // 行内 HTML 图片的远程地址（core 存在 remote_src）同样不得还原。
        let body = body_of("<img src=\"https://example.invalid/a.png\" alt=\"远程\">\n");
        assert!(!body.contains("example.invalid"), "实际输出: {body}");
        assert!(!body.contains("src=\"http"), "实际输出: {body}");
    }

    #[test]
    fn remote_markdown_image_adds_visible_export_warning() {
        // 远程图片不能内联时必须可见提示，不得静默丢图。
        let s = Session::open("![远程](https://example.invalid/p.png)\n");
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        assert!(
            html.contains("veil-export-warning"),
            "应有可见警告块: {html}"
        );
        assert!(html.contains("远程图片未内联"), "须有中文说明");
        assert!(html.contains("Remote images not embedded"), "须有英文说明");
        let warning = html.find("veil-export-warning").expect("warning block");
        let image = html.find("<img").expect("degraded image");
        assert!(warning < image, "警告须位于正文之前");
        assert!(!html.contains("example.invalid"), "远程地址不得出现");
        assert!(!html.contains("src=\"http"), "不得引用远程图片");
    }

    #[test]
    fn remote_inline_html_image_adds_visible_export_warning() {
        // 行内 HTML 图片的远程地址同样触发同一警告。
        let s = Session::open("<img src=\"https://example.invalid/a.png\" alt=\"远程\">\n");
        let html = html_of(&s, &ExportStyle::default(), &font(), None);
        assert!(
            html.contains("veil-export-warning"),
            "应有可见警告块: {html}"
        );
        assert!(!html.contains("example.invalid"), "远程地址不得出现");
    }

    #[test]
    fn local_image_export_has_no_remote_warning() {
        // 无远程图片时不得出现警告噪音。
        let dir = temp_dir("warn-local");
        std::fs::write(dir.join("p.png"), PNG_HEADER).unwrap();
        let s = Session::open("![pic](p.png)\n");
        let html = html_of_doc(&s, &ExportStyle::default(), &font(), Some(&dir), None);
        assert!(
            !html.contains("veil-export-warning"),
            "本地图片不应触发远程警告: {html}"
        );
        assert!(html.contains("data:image/png;base64,"), "本地图片须内嵌");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn local_image_is_embedded_as_data_uri() {
        // DEF-T09-002：本地图片内嵌为 data URI，移动导出件后图片仍可用。
        let dir = temp_dir("embed");
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("assets/p.png"), PNG_HEADER).unwrap();
        let s = Session::open("![pic](assets/p.png)\n");
        let html = html_of_doc(&s, &ExportStyle::default(), &font(), Some(&dir), None);
        assert!(
            html.contains("src=\"data:image/png;base64,iVBORw0KGgoAAAAA\""),
            "须内嵌为 data URI: {html}"
        );
        assert!(!html.contains("src=\"assets/p.png\""), "不得保留相对外链");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn missing_local_image_degrades_without_src() {
        let dir = temp_dir("missing");
        let s = Session::open("![pic](assets/missing.png)\n");
        let html = html_of_doc(&s, &ExportStyle::default(), &font(), Some(&dir), None);
        assert!(!html.contains("src="), "不得保留断链: {html}");
        assert!(
            html.contains("<img alt=\"pic\">") && html.contains("<!-- veil image unavailable -->"),
            "须降级为 alt-only: {html}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn non_raster_image_is_not_embedded() {
        // SVG 可携带脚本，导出器只内嵌位图格式。
        let dir = temp_dir("svg");
        std::fs::write(
            dir.join("v.svg"),
            b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>",
        )
        .unwrap();
        let s = Session::open("![v](v.svg)\n");
        let html = html_of_doc(&s, &ExportStyle::default(), &font(), Some(&dir), None);
        assert!(!html.contains("src="), "SVG 不得内嵌/外链: {html}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn oversized_local_image_degrades_instead_of_bloating_export() {
        let dir = temp_dir("oversize");
        let mut bytes = PNG_HEADER.to_vec();
        bytes.resize(MAX_INLINE_IMAGE_BYTES as usize + 1, 0);
        std::fs::write(dir.join("big.png"), &bytes).unwrap();
        let s = Session::open("![big](big.png)\n");
        let html = html_of_doc(&s, &ExportStyle::default(), &font(), Some(&dir), None);
        assert!(
            !html.contains("src="),
            "超限图片应降级: {}",
            &html[..200.min(html.len())]
        );
        assert!(html.contains("<!-- veil image unavailable -->"));
        std::fs::remove_dir_all(&dir).unwrap();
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

    #[test]
    fn data_uri_images_only_allow_raster_mime() {
        // 自包含 data URI 只对位图放行；SVG/文本 data URI 仍按危险 scheme 处理。
        let body = body_of("![x](data:image/png;base64,iVBORw0KGgo=)\n");
        assert!(
            body.contains("src=\"data:image/png;base64,iVBORw0KGgo=\""),
            "{body}"
        );
        let body = body_of("![x](data:image/svg+xml;base64,PHN2Zy8+)\n");
        assert!(!body.contains("data:image/svg"), "{body}");
        assert!(!body.contains("src="), "{body}");
    }
}
