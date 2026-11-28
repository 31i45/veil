use crate::buffer::Buffer;
use crate::syntax::model::BlockKind;

use super::scan::{indent_info, line_text};

// ===== 原始 HTML 块（CommonMark §4.6） =====
//
// 七种类型，起始条件均为「行首 ≤3 缩进后以 `<` 开头」：
// - 类型 1：`<script`/`<pre`/`<style`/`<textarea`（大小写不敏感，后接空白/>//）
//   → 终止于匹配的闭合标签（同标签名，大小写不敏感）。
// - 类型 2：`<!--` → 终止于 `-->`。
// - 类型 3：`<?` → 终止于 `?>`。
// - 类型 4：`<!` 后接大写 ASCII 字母 → 终止于 `>`。
// - 类型 5：`<![CDATA[` → 终止于 `]]>`。
// - 类型 6：`<`/`</` 后接块级标签名（见 BLOCK_LEVEL_TAGS），后接空白/>// →
//   终止于空行；可打断段落。
// - 类型 7：整行为一个完整开标签 `</?name attrs>` 或闭标签 `</name>`，标签名不在
//   类型 6 列表中 → 终止于空行；不可打断段落。
// 块内不解析 inline，源码原样渲染（与 FencedCode/IndentedCode 一致）。

/// HTML 块起始类型。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum HtmlStart {
    /// 类型 1：闭合标签名（小写）。
    CloseTag(&'static str),
    /// 类型 2：`-->`。
    Comment,
    /// 类型 3：`?>`。
    ProcInst,
    /// 类型 4：`>`。
    Doctype,
    /// 类型 5：`]]>`。
    Cdata,
    /// 类型 6/7：空行终止（type6 决定是否打断段落）。
    BlankLine { type6: bool },
}

/// 块级标签名（CommonMark §4.6 类型 6 列表，全部小写）。
const BLOCK_LEVEL_TAGS: &[&str] = &[
    "address",
    "article",
    "aside",
    "base",
    "basefont",
    "blockquote",
    "body",
    "caption",
    "center",
    "col",
    "colgroup",
    "dd",
    "details",
    "dialog",
    "dir",
    "div",
    "dl",
    "dt",
    "embed",
    "fieldset",
    "figcaption",
    "figure",
    "footer",
    "form",
    "frame",
    "frameset",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "head",
    "header",
    "hr",
    "html",
    "iframe",
    "legend",
    "li",
    "link",
    "main",
    "menu",
    "menuitem",
    "nav",
    "noframes",
    "ol",
    "optgroup",
    "option",
    "output",
    "p",
    "param",
    "picture",
    "progress",
    "rb",
    "rp",
    "rt",
    "rtc",
    "ruby",
    "section",
    "source",
    "summary",
    "table",
    "tbody",
    "td",
    "template",
    "textarea",
    "tfoot",
    "th",
    "thead",
    "title",
    "tr",
    "track",
    "ul",
    "video",
];

/// 校验单行是否以合法 `<details ...>` 开标签起始（属性极简解析）。
/// 命中返回 `Some(open_default)`（是否含无值 `open` 属性）；否则 None（回退 HtmlBlock）。
pub(super) fn details_open_tag(first_line: &str) -> Option<bool> {
    let trimmed = first_line.trim_start();
    let lower = trimmed.to_ascii_lowercase();
    if !lower.starts_with("<details") {
        return None;
    }
    let after = &lower[8..]; // 跳过 "<details"
    let bytes = after.as_bytes();
    let mut open_default = false;
    let mut i = 0;
    // 允许紧跟空白、`>`、`/>`
    while i < bytes.len() && matches!(bytes[i], b' ' | b'\t' | b'\n' | b'\r') {
        i += 1;
    }
    if i < bytes.len() && bytes[i] == b'/' {
        // `<details />` 无意义——当作普通 HtmlBlock
        return None;
    }
    // 属性扫描（极简）：只识别 `open`（无值）和 `>`/`/>` 终止
    while i < bytes.len() {
        while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
            i += 1;
        }
        if i >= bytes.len() {
            break;
        }
        if bytes[i] == b'>' {
            break;
        }
        if bytes[i] == b'/' {
            // `/>` 自闭合 details 无意义
            return None;
        }
        // 属性名：字母 + alnum + -/_/:/.
        if !bytes[i].is_ascii_alphabetic() && bytes[i] != b'_' {
            // 非法属性字符 → 整行不是合法 details 开标签
            return None;
        }
        let an_start = i;
        i += 1;
        while i < bytes.len()
            && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'_' | b'.' | b':' | b'-'))
        {
            i += 1;
        }
        let attr_name = &after[an_start..i].to_ascii_lowercase();
        // 跳过可选 `="..."`
        if i < bytes.len() && bytes[i] == b'=' {
            i += 1;
            while i < bytes.len() && matches!(bytes[i], b' ' | b'\t') {
                i += 1;
            }
            if i < bytes.len() && (bytes[i] == b'"' || bytes[i] == b'\'') {
                let q = bytes[i];
                i += 1;
                while i < bytes.len() && bytes[i] != q {
                    i += 1;
                }
                if i < bytes.len() {
                    i += 1;
                }
            } else {
                // 无引号值：跳过到空白或 >
                while i < bytes.len() && !matches!(bytes[i], b' ' | b'\t' | b'>' | b'/') {
                    i += 1;
                }
            }
        }
        if attr_name == "open" {
            open_default = true;
        }
    }
    Some(open_default)
}

/// 尝试把 type6 `<details>` 开标签解析成 BlockKind::Details。
/// 返回 None 说明不是合法 details 开标签（属性不合法等），调用方应回退 HtmlBlock。
/// 成功则返回 `Some((BlockKind::Details { summary, open_default }, n_lines))`，
/// n_lines = 块占行数（含开标签行、summary 行、内容、`</details>` 行）。
pub(super) fn try_details_block(
    buf: &Buffer,
    line: usize,
    total: usize,
    first_line: &str,
) -> Option<(BlockKind, usize)> {
    // 1) 首行必须是合法 `<details>` 开标签（标签名 + 属性 + `>` 或 `/>` 或 EOL）
    let open_default = details_open_tag(first_line)?;

    // 2) 消耗行：直到配对的 `</details>`（B3：按嵌套深度配对，内层 details 不会
    //    提前终止外层块；不要求整行闭合——与 html_block_lines 类型 1 同源扫描）
    let mut n = 1usize; // 首行已消费
    let mut depth = 1usize; // 当前嵌套深度（首行已含一个 `<details`）
    let mut summary = String::new();
    // summary 在 details 块起始处（首行之后，结束闭合标签之前）扫描 `<summary>…</summary>`
    // 策略：逐行向前，遇到 `<summary>` 且含 `</summary>` 就提取；summary 只允许出现在块起始段
    let mut summary_seen = false;
    while line + n < total {
        let l = line_text(buf, line + n);
        let ll = l.to_ascii_lowercase();
        let opens = ll.matches("<details").count();
        let closes = ll.matches("</details").count();
        depth += opens;
        if closes > 0 {
            depth = depth.saturating_sub(closes);
            if depth == 0 {
                n += 1;
                break;
            }
        }
        // 空行不算块结束——内部允许空行
        // summary 只在闭合标签之前找（B3：与头块切分共用同一提取规则）
        if !summary_seen {
            if let Some(s) = summary_on_line(&l) {
                if !s.is_empty() {
                    summary = s;
                }
                summary_seen = true;
            }
        }
        n += 1;
    }
    let kind = BlockKind::Details {
        summary,
        open_default,
    };
    Some((kind, n))
}

/// 从单行文本提取 `<summary>…</summary>` 的可见文本（B3）。
/// 仅接受同一行内闭合的形态（与既有块级 summary 提取口径一致）；无则 None。
pub(super) fn summary_on_line(line: &str) -> Option<String> {
    let lt = line.to_ascii_lowercase();
    let sp = lt.find("<summary")?;
    // 开标签名后须为空白或 `>`（排除 `<summaryfoo>`）
    let byte_after = lt.as_bytes().get(sp + 8).copied();
    if !matches!(byte_after, None | Some(b'>') | Some(b' ') | Some(b'\t')) {
        return None;
    }
    let rel_close = lt[sp..].find("</summary")?;
    let close_abs = sp + rel_close;
    let ba = lt.as_bytes().get(close_abs + 9).copied();
    if !matches!(ba, None | Some(b'>') | Some(b' ') | Some(b'\t')) {
        return None;
    }
    let open_inner = &lt[sp + 8..close_abs];
    let tag_end_rel = open_inner.find('>')?;
    let content_abs = sp + 8 + tag_end_rel + 1;
    if content_abs > close_abs {
        return None;
    }
    Some(line[content_abs..close_abs].trim().to_string())
}

/// 单独成行的 `<img ...>`：整行只有这一个标签（属性后直接 `>`），无其他文本。
/// 这类行按段落解析，让行内 img 走图片占位/缩略图路径。
pub(super) fn is_single_img_line(line: &str) -> bool {
    let t = line.trim();
    if !t.to_ascii_lowercase().starts_with("<img") {
        return false;
    }
    match t.as_bytes().get(4).copied() {
        Some(b' ') | Some(b'\t') | Some(b'>') | Some(b'/') => {}
        _ => return false,
    }
    let Some(end) = t.find('>') else {
        return false;
    };
    t[end + 1..].trim().is_empty() && !t[1..end].contains('<')
}

/// 判定行首是否为 HTML 块起始；返回起始类型（含终止方式）。
pub(super) fn html_block_start(line: &str) -> Option<HtmlStart> {
    let (indent, start) = indent_info(line);
    if indent > 3 {
        return None;
    }
    let b = line.as_bytes();
    if b.get(start) != Some(&b'<') {
        return None;
    }
    let rest = &line[start..];
    // 类型 2：注释 `<!--`
    if rest.starts_with("<!--") {
        return Some(HtmlStart::Comment);
    }
    // 类型 3：处理指令 `<?`
    if rest.starts_with("<?") {
        return Some(HtmlStart::ProcInst);
    }
    // 类型 5：CDATA `<![CDATA[`
    if rest.starts_with("<![CDATA[") {
        return Some(HtmlStart::Cdata);
    }
    // 类型 4：`<!` 后接大写字母
    if rest.len() >= 3 && rest.as_bytes()[1] == b'!' && rest.as_bytes()[2].is_ascii_uppercase() {
        return Some(HtmlStart::Doctype);
    }
    // 类型 1：script/pre/style/textarea
    let lower = rest.to_ascii_lowercase();
    for tag in ["script", "pre", "style", "textarea"] {
        if lower.starts_with(&format!("<{tag}")) {
            let after = lower.as_bytes().get(tag.len() + 1);
            if matches!(
                after,
                Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'>') | Some(b'/')
            ) {
                return Some(HtmlStart::CloseTag(tag));
            }
        }
    }
    // 解析标签名：可选 `/`，然后 `[A-Za-z][A-Za-z0-9-]*`
    let after_lt = &rest[1..];
    let (closing, name_start) = if after_lt.starts_with('/') {
        (true, 1)
    } else {
        (false, 0)
    };
    let name_bytes = &after_lt.as_bytes()[name_start..];
    let name_len = name_bytes
        .iter()
        .take(1)
        .filter(|c| c.is_ascii_alphabetic())
        .count();
    if name_len == 0 {
        return None;
    }
    let mut n = 1usize;
    while n < name_bytes.len() && (name_bytes[n].is_ascii_alphanumeric() || name_bytes[n] == b'-') {
        n += 1;
    }
    let name = std::str::from_utf8(&name_bytes[..n])
        .ok()?
        .to_ascii_lowercase();
    let after_name = &after_lt[name_start + n..];
    // 类型 6：块级标签，后接空白/>//
    if BLOCK_LEVEL_TAGS.contains(&name.as_str()) {
        let c = after_name.as_bytes().first().copied();
        if matches!(
            c,
            Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r') | Some(b'>') | Some(b'/')
        ) {
            return Some(HtmlStart::BlankLine { type6: true });
        }
    }
    // 类型 7：完整标签行（开或闭），标签名后至行尾只允许属性 + `>` + 空白。
    // 闭合标签：`</name>` 后只允许空白至行尾。
    if closing {
        let after = after_name.trim_end_matches(['\r', '\n']);
        if after.starts_with('>') && after[1..].trim().is_empty() {
            return Some(HtmlStart::BlankLine { type6: false });
        }
        return None;
    }
    // 开标签：解析属性（仅允许双引号属性值，保守匹配类型 7），然后 `>` + 空白至行尾。
    // 属性前必须有空白（`<m:abc>` 非法：`m` 后非空白且非 `>`/`/`）。
    let mut i = 0usize;
    let ab = after_name.as_bytes();
    // 标签名后必须紧跟 `>`、`/>` 或空白（引出属性）；否则非完整标签。
    match ab.first().copied() {
        Some(b'>') => {
            if after_name[1..]
                .trim_end_matches(['\r', '\n'])
                .trim()
                .is_empty()
            {
                return Some(HtmlStart::BlankLine { type6: false });
            }
            return None;
        }
        Some(b'/') if ab.get(1) == Some(&b'>') => {
            if after_name[2..]
                .trim_end_matches(['\r', '\n'])
                .trim()
                .is_empty()
            {
                return Some(HtmlStart::BlankLine { type6: false });
            }
            return None;
        }
        Some(b' ') | Some(b'\t') => {}
        _ => return None,
    }
    // 属性序列：名称 + 可选 `="..."`，属性间空白
    while i < ab.len() {
        // 跳过前导空白
        while i < ab.len() && matches!(ab[i], b' ' | b'\t') {
            i += 1;
        }
        // 整行空白到了 EOF：这是合法的空属性区（类型 6/7 允许 `>EOF`）
        if i >= ab.len() {
            return None; // 不是合法类型 6/7（没有 > 闭合）
        }
        if ab[i] == b'>' {
            i += 1;
            // 行尾只允许空白
            if after_name[i..]
                .trim_end_matches(['\r', '\n'])
                .trim()
                .is_empty()
            {
                return Some(HtmlStart::BlankLine { type6: false });
            }
            return None;
        }
        if ab[i] == b'/' && ab.get(i + 1) == Some(&b'>') {
            i += 2;
            if after_name[i..]
                .trim_end_matches(['\r', '\n'])
                .trim()
                .is_empty()
            {
                return Some(HtmlStart::BlankLine { type6: false });
            }
            return None;
        }
        // 属性名：`[A-Za-z_:][A-Za-z0-9_.:-]*`
        if !ab[i].is_ascii_alphabetic() && ab[i] != b'_' && ab[i] != b':' {
            return None;
        }
        i += 1;
        while i < ab.len()
            && (ab[i].is_ascii_alphanumeric() || matches!(ab[i], b'_' | b'.' | b':' | b'-'))
        {
            i += 1;
        }
        // 可选 `="..."` 值
        if i < ab.len() && ab[i] == b'=' {
            i += 1;
            if ab.get(i) != Some(&b'"') {
                return None; // 类型 7 仅允许双引号属性值
            }
            i += 1;
            while i < ab.len() && ab[i] != b'"' {
                i += 1;
            }
            if i >= ab.len() {
                return None;
            }
            i += 1; // 跳过闭合引号
        }
    }
    None
}

/// 判定行是否为可打断段落的 HTML 块起始（类型 1–6；类型 7 不可打断段落）。
pub(super) fn html_block_interrupts_paragraph(line: &str) -> bool {
    match html_block_start(line) {
        Some(HtmlStart::BlankLine { type6 }) => type6,
        Some(_) => true, // 类型 1–5
        None => false,
    }
}

/// HTML 块消耗行数：按起始类型的终止条件扫描。
pub(super) fn html_block_lines(buf: &Buffer, line: usize, total: usize, start: HtmlStart) -> usize {
    match start {
        HtmlStart::BlankLine { .. } => {
            // 类型 6/7：空行终止（不消耗空行）
            let mut n = 1;
            while line + n < total {
                if line_text(buf, line + n).trim().is_empty() {
                    break;
                }
                n += 1;
            }
            n
        }
        _ => {
            // 类型 1–5：扫描终止模式；未闭合则吞咽至 EOF。
            // 首行若已含终止模式（如 `<style>x</style>` 单行），块仅占 1 行。
            if html_line_terminates(&line_text(buf, line), start) {
                return 1;
            }
            let mut n = 1;
            while line + n < total {
                let l = line_text(buf, line + n);
                if html_line_terminates(&l, start) {
                    return n + 1;
                }
                n += 1;
            }
            n
        }
    }
}

/// 单行是否含 HTML 块终止模式（类型 1–5）。
fn html_line_terminates(line: &str, start: HtmlStart) -> bool {
    match start {
        HtmlStart::CloseTag(tag) => {
            // 匹配 `</tag>`（大小写不敏感），tag 后须为 `>` 或空白
            let lower = line.to_ascii_lowercase();
            let needle = format!("</{}", tag);
            let mut search = 0usize;
            while let Some(p) = lower[search..].find(&needle) {
                let pos = search + p;
                let after = pos + needle.len();
                if matches!(
                    lower.as_bytes().get(after),
                    Some(b'>') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')
                ) {
                    return true;
                }
                search = pos + 1;
            }
            false
        }
        HtmlStart::Comment => line.contains("-->"),
        HtmlStart::ProcInst => line.contains("?>"),
        HtmlStart::Doctype => line.contains('>'),
        HtmlStart::Cdata => line.contains("]]>"),
        HtmlStart::BlankLine { .. } => false,
    }
}
