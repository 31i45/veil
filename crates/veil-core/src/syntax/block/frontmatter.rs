/// Front Matter 围栏开标记：`---`（YAML）、`+++`（TOML）或 `;;;`（JSON）
/// （≥3 字符，无 info string、无缩进）。返回分隔符字节和长度。
/// 只在文档首行命中（调用方约束）。
pub(super) fn frontmatter_open(line: &str) -> Option<(u8, usize)> {
    // 围栏必须在行首（不允许缩进）：缩进的 `---` 在 CommonMark 里是分隔线/缩进代码，
    // 不能吞掉整篇文档。
    let t = line;
    let b = t.as_bytes();
    let ch = *b.first()?;
    if ch != b'-' && ch != b'+' && ch != b';' {
        return None;
    }
    let mut n = 0usize;
    while b.get(n) == Some(&ch) {
        n += 1;
    }
    if n < 3 {
        return None;
    }
    // Front Matter 围栏后不允许 info string（围栏后必须是空白或行尾）
    let rest = t[n..].trim();
    if !rest.is_empty() {
        return None;
    }
    Some((ch, n))
}

/// Front Matter 闭围栏：同开围栏字符和长度。
pub(super) fn frontmatter_close(line: &str, ch: u8, len: usize) -> bool {
    let t = line.trim();
    let b = t.as_bytes();
    if b.first() != Some(&ch) {
        return false;
    }
    let mut n = 0usize;
    while b.get(n) == Some(&ch) {
        n += 1;
    }
    n >= len && t[n..].trim().is_empty()
}

/// YAML Front Matter body 判定：非空行须为注释、列表项或 `key:` 形态。
pub(super) fn looks_like_yaml_frontmatter(lines: &[&str]) -> bool {
    let non_empty: Vec<&&str> = lines.iter().filter(|s| !s.is_empty()).collect();
    !non_empty.is_empty()
        && non_empty.iter().all(|s| {
            let trimmed = s.trim_start();
            if trimmed.is_empty() {
                return true;
            }
            // - item（列表项）
            if trimmed.starts_with("- ") || trimmed == "-" {
                return true;
            }
            // # 注释
            if trimmed.starts_with('#') {
                return true;
            }
            // key: 或 key: value（简单 key 后面跟冒号）
            // key 可含字母/数字/下划线/短横线/点/中文
            let has_colon = trimmed.contains(':');
            let key_part = trimmed.split(':').next().unwrap_or("");
            let key_valid = !key_part.is_empty()
                && key_part.chars().all(|c| {
                    c.is_alphanumeric() || c == '_' || c == '-' || c == '.' || !c.is_ascii()
                });
            has_colon && key_valid
        })
}

/// TOML Front Matter body 判定：非空行须为注释、`[section]`、`key = value`，
/// 或前一条 `key = value` 的延续（数组/内联表跨行时的 `,`/`]`/`}` 结尾）。
pub(super) fn looks_like_toml_frontmatter(lines: &[&str]) -> bool {
    let non_empty: Vec<&&str> = lines.iter().filter(|s| !s.is_empty()).collect();
    !non_empty.is_empty()
        && non_empty.iter().all(|s| {
            let trimmed = s.trim_start();
            if trimmed.is_empty() {
                return true;
            }
            if trimmed.starts_with('#') || trimmed.starts_with('[') {
                return true;
            }
            if trimmed.ends_with(',') || trimmed.ends_with(']') || trimmed.ends_with('}') {
                return true;
            }
            let Some((key, _)) = trimmed.split_once('=') else {
                return false;
            };
            let key = key.trim();
            !key.is_empty()
                && key
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.' | '"' | '\''))
        })
}

/// JSON Front Matter body 判定（`;;;` 围栏）：整体去空白后必须是 `{…}` 或 `[…]`。
/// 只看首尾括号，不解析 JSON——解析失败由渲染层按源码卡片降级，不吞正文。
pub(super) fn looks_like_json_frontmatter(lines: &[&str]) -> bool {
    let joined = lines.join("\n");
    let t = joined.trim();
    !t.is_empty()
        && ((t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')))
}

/// v0 数学块标记（pandoc 风格 `$$`）：`$$` 独占行 = 开/闭标记（Some(false)）；
/// `$$x$$` 单行自足（Some(true)，要求内容非空即标记长 > 4）。
/// `$$x`（开标记后随同行内容且不闭合）不算标记——独占行约束收紧误判面。
///
/// 不认 `\[`/`\]`：CommonMark 里 `\[` 是转义方括号，任何形式的块级接管都会把
/// 作者写的字面括号变成公式（`CASE-INL-022` 因此回归），故块级只保留 `$$`。
pub(super) fn math_marker(t: &str) -> Option<bool> {
    if !t.starts_with("$$") {
        return None;
    }
    if t == "$$" {
        return Some(false);
    }
    if t.len() > 4 && t.ends_with("$$") {
        return Some(true);
    }
    None
}
