//! 图片自包含：远程 src 剥离、本地图片 data URI 内嵌、MIME 判定与远程图片警告。

use std::path::Path;

use base64::engine::general_purpose::STANDARD;
use base64::Engine as _;
use veil_core::{percent_decode_path, BlockKind, HtmlTag, InlineKind, InlineNode, Session};

use super::{tag_end, tag_head_len};
/// 行内 HTML 远程图片：解析层把远程地址移出 `src`，渲染后正文已无 URL，
/// 只能回查 AST 才能在导出件顶部给出「远程图片未内联」警告。
pub(super) fn has_remote_inline_image(session: &Session) -> bool {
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
pub(super) fn remote_image_warning() -> &'static str {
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
pub(super) fn localize_images(html: &str, base_dir: Option<&Path>) -> (String, bool) {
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

/// 本地图片只接受相对路径：UNC / 盘符 / 根相对路径一律拒绝。
///
/// 直接 `base_dir.join(value)` 时，带前缀的绝对路径会整段替换 `base_dir`，
/// UNC 路径甚至会在 `fs::metadata` 阶段发起 SMB 网络请求——与「导出件不得隐式联网」冲突。
/// `..` 仍放行：产品支持 `../assets/a.png` 这类相对资产（见 `docs/qa/syntax-matrix.md`）。
fn relative_asset_path(value: &str) -> Option<String> {
    let rel = percent_decode_path(strip_query_fragment(value));
    if Path::new(&rel).has_root() || is_windows_absolute(&rel) {
        return None;
    }
    Some(rel)
}

/// Windows 语义的「绝对 / UNC / 盘符」判定：**与宿主 OS 无关**。
///
/// `Path::has_root()` 在 Unix 上对 `\\server\share\a.png`、`C:\Windows\a.png`
/// 判假，导出时会把跨平台文档里的 Windows 绝对路径当成相对路径放行（V-2/V-3）；
/// UNC 还会让打开端在 `metadata` 阶段发起 SMB 请求，违反「导出件不得隐式联网」。
///
/// 判定口径（导出安全边界，宁可拒绝）：
/// - 以 `\` 或 `/` 开头：反斜杠 UNC、反斜杠根相对、POSIX 根相对；
/// - 盘符 `X:` 前缀：`C:\a.png`、`C:/a.png`，以及驱动器相对形式 `C:a.png`
///   （Windows 下会相对「当前驱动器目录」解析，`base_dir.join` 无法约束）。
fn is_windows_absolute(value: &str) -> bool {
    let bytes = value.as_bytes();
    if matches!(bytes.first(), Some(b'\\' | b'/')) {
        return true;
    }
    bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':'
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
            // 无论有无 `base_dir`，带根/UNC 的 src 都不允许保留：草稿导出件
            // 打开时会隐式访问本地绝对路径或发起 SMB 请求（R-A-01）。
            let Some(rel) = relative_asset_path(value) else {
                return ImageSrc::Unavailable;
            };
            let Some(dir) = base_dir else {
                return ImageSrc::Keep;
            };
            let path = dir.join(rel);
            let Ok(meta) = std::fs::metadata(&path) else {
                return ImageSrc::Unavailable;
            };
            if !meta.is_file() || meta.len() > MAX_INLINE_IMAGE_BYTES || meta.len() > *budget {
                return ImageSrc::Unavailable;
            }
            let Ok(bytes) = std::fs::read(&path) else {
                return ImageSrc::Unavailable;
            };
            // 按实读字节复核预算：metadata 与 read 之间文件可能变大（TOCTOU），
            // 只信声明长度会让 `-=` 下溢。超限按不可用降级，不写出超预算内容。
            if bytes.len() as u64 > MAX_INLINE_IMAGE_BYTES || bytes.len() as u64 > *budget {
                return ImageSrc::Unavailable;
            }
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

#[cfg(test)]
mod tests {
    use super::super::test_support::{body_of, font, temp_dir};
    use super::*;
    use crate::export::{html_of, html_of_doc};
    use veil_ui::ExportStyle;

    /// G4：本地图片路径不得带根/前缀，避免导出期读取 `base_dir` 之外或触发 UNC 网络 I/O；
    /// 相对路径（含 `..`）保持产品既有语义。
    #[test]
    fn g4_relative_asset_path_rejects_rooted_and_unc() {
        assert_eq!(
            relative_asset_path("assets/a.png").as_deref(),
            Some("assets/a.png")
        );
        assert_eq!(
            relative_asset_path("../assets/a.png").as_deref(),
            Some("../assets/a.png")
        );
        for bad in [
            r"\\server\share\a.png",
            r"C:\Windows\a.png",
            "/etc/a.png",
            r"\server\a.png",
            "%5C%5Cserver%5Cshare%5Ca.png",
        ] {
            assert!(
                relative_asset_path(bad).is_none(),
                "根/前缀路径必须拒绝：{bad}"
            );
        }
    }
    /// 复核回归（R-A-01）：没有 `base_dir` 的草稿导出时，带根/UNC 的 src 也必须拒绝，
    /// 否则导出的 HTML 一打开就会访问本地绝对路径或发起 SMB 请求。
    #[test]
    fn draft_export_rejects_rooted_image_src_without_base_dir() {
        let mut budget = 1024u64;
        for src in [
            "//host/share/a.png",
            r"\\server\share\a.png",
            "/etc/a.png",
            r"C:\Windows\a.png",
            r"\\?\C:\a.png",
        ] {
            assert!(
                matches!(
                    decide_image_src(Some(src), None, &mut budget),
                    ImageSrc::Unavailable
                ),
                "草稿导出必须拒绝根/UNC src：{src}"
            );
        }
        assert_eq!(budget, 1024, "被拒绝的 src 不得消耗预算");
        // 纯相对路径保持原样（无法内嵌时由打开端按同目录解析）。
        assert!(matches!(
            decide_image_src(Some("assets/a.png"), None, &mut budget),
            ImageSrc::Keep
        ));
    }

    /// 复核回归（G5-05）：预算按实读字节复核，不得因元数据与读取之间的差异下溢。
    #[test]
    fn inline_budget_never_underflows_on_oversized_file() {
        let dir = temp_dir("budget-underflow");
        let p = dir.join("a.png");
        let bytes = [0x89u8, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];
        std::fs::write(&p, bytes).unwrap();
        let mut budget = 4u64; // 小于文件实际长度
        let got = decide_image_src(Some("a.png"), Some(&dir), &mut budget);
        assert!(matches!(got, ImageSrc::Unavailable), "超预算文件应降级");
        assert_eq!(budget, 4, "预算不得下溢/被扣减");
        let _ = std::fs::remove_dir_all(dir);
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

    /// 最小 PNG 头（导出只做魔数判定，不解码像素）。
    const PNG_HEADER: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0];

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
