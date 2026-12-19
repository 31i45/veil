//! 绘制层浮点字面量静态扫描（视觉契约 §3.4）：
//! 绘制模块不得出现裸设计数值，必须取 `tokens` 或本模块具名常量。
//!
//! 口径：
//! - 扫描 `paint.rs` / `paint_table.rs` / `paint_overlay.rs` / `paint/*.rs` /
//!   `chrome/paint.rs` 的生产代码；
//! - 忽略测试区域、行内注释、字符串字面量；
//! - 忽略中性算术值 `0.0` / `1.0` / `2.0`（不是设计取值，是边界与倍率恒等式）；
//! - 忽略 `const NAME: f32 = ...` 定义行：具名常量正是收敛目标。
//!
//! 失败信息为 `路径:行号: 原文`，便于直接改到令牌。

use std::fs;
use std::path::{Path, PathBuf};

/// veil-ui crate 根目录（编译期注入，不依赖测试运行目录）。
fn crate_src() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// 绘制层文件清单（与 P0 视觉报告的扫描面一致）。
fn scan_targets() -> Vec<PathBuf> {
    let src = crate_src();
    let mut files = vec![
        src.join("paint/mod.rs"),
        src.join("paint/decor.rs"),
        src.join("paint/overlay.rs"),
        src.join("paint/scrollbar.rs"),
        src.join("paint/text.rs"),
        src.join("paint_table.rs"),
        src.join("paint_overlay.rs"),
        src.join("chrome/paint.rs"),
    ];
    files.retain(|p| p.is_file());
    files.sort();
    files
}

/// 去掉行内注释（`//` 之后不参与扫描）。
fn strip_comment(line: &str) -> &str {
    match line.find("//") {
        Some(i) => &line[..i],
        None => line,
    }
}

/// 去掉字符串字面量内容（保留引号外的代码结构）。
fn strip_strings(code: &str) -> String {
    let mut out = String::with_capacity(code.len());
    let mut in_str = false;
    let mut escaped = false;
    for c in code.chars() {
        if in_str {
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == '"' {
                in_str = false;
                out.push('"');
            }
            continue;
        }
        if c == '"' {
            in_str = true;
            out.push('"');
        } else {
            out.push(c);
        }
    }
    out
}

/// 该行是否是具名常量定义（`const NAME: f32 = ...`，允许 `pub`/`pub(crate)` 前缀）。
fn is_const_definition(code: &str) -> bool {
    let Some(at) = code.find("const ") else {
        return false;
    };
    code[..at]
        .chars()
        .all(|c| c.is_ascii_alphabetic() || matches!(c, '(' | ')' | '_' | ' '))
}

/// 中性算术值：0/1 恒等；2.0 仅在乘除因子位置视为中性（`/ 2.0`、`2.0 * x`），
/// `max(2.0)`、`+ 2.0` 这类独立取值仍须命名。
fn is_neutral(lit: &str, code: &str, start: usize, end: usize) -> bool {
    let lower = lit.to_ascii_lowercase();
    let core = lower.trim_end_matches("f32");
    match core {
        "0.0" | "1.0" => true,
        "2.0" => {
            let before = code[..start].trim_end();
            let after = code[end..].trim_start();
            before.ends_with('*') || before.ends_with('/') || after.starts_with('*')
        }
        _ => false,
    }
}

/// 单行扫描：返回命中的浮点字面量（已剔除注释、字符串、常量定义与中性值）。
fn float_hits(line: &str) -> Vec<String> {
    let code = strip_strings(strip_comment(line));
    if is_const_definition(&code) {
        return Vec::new();
    }
    let bytes = code.as_bytes();
    let mut hits = Vec::new();
    let mut i = 0usize;
    while i < bytes.len() {
        let c = bytes[i] as char;
        if !c.is_ascii_digit() {
            i += 1;
            continue;
        }
        // 前一个字符是标识符/小数点 → 不是新字面量（`v1.0`、`x.0`）。
        if i > 0 {
            let prev = bytes[i - 1] as char;
            if prev.is_ascii_alphanumeric() || prev == '_' || prev == '.' {
                i += 1;
                continue;
            }
        }
        let start = i;
        while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
            i += 1;
        }
        // 小数点：`1.5` 与 `1.` 都是浮点；`1..` 是区间，跳过。
        if i >= bytes.len() || bytes[i] != b'.' {
            continue;
        }
        if i + 1 < bytes.len() && bytes[i + 1] == b'.' {
            i += 1;
            continue;
        }
        i += 1;
        while i < bytes.len() && (bytes[i] as char).is_ascii_digit() {
            i += 1;
        }
        let mut end = i;
        if end < bytes.len() && (bytes[end] == b'f' || bytes[end] == b'F') {
            end += 1;
            if end < bytes.len() && bytes[end] == b'3' {
                end += 1;
                if end < bytes.len() && bytes[end] == b'2' {
                    end += 1;
                }
            }
        }
        let lit = &code[start..end];
        if !is_neutral(lit, &code, start, end) {
            hits.push(lit.to_string());
        }
    }
    hits
}

#[test]
fn no_bare_float_literals_in_paint_layers() {
    let targets = scan_targets();
    assert!(
        targets.len() >= 8,
        "扫描文件过少（{} 个），疑似路径失效",
        targets.len()
    );
    let src = crate_src();
    let mut hits: Vec<String> = Vec::new();
    for path in &targets {
        let Ok(text) = fs::read_to_string(path) else {
            continue;
        };
        let rel = path
            .strip_prefix(&src)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        let mut in_test_region = false;
        let mut depth: i32 = 0;
        let mut opened = false;
        for (idx, raw) in text.lines().enumerate() {
            let code = strip_comment(raw);
            if in_test_region {
                depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
                if depth > 0 {
                    opened = true;
                }
                let closed = (opened && depth <= 0) || (!opened && code.trim_end().ends_with(';'));
                if closed {
                    in_test_region = false;
                    depth = 0;
                    opened = false;
                }
                continue;
            }
            if code.trim_start().starts_with("#[cfg(test)]") {
                in_test_region = true;
                depth = 0;
                opened = false;
                continue;
            }
            for hit in float_hits(raw) {
                hits.push(format!("{rel}:{}: {}  [命中 {hit}]", idx + 1, raw.trim()));
            }
        }
    }
    assert!(
        hits.is_empty(),
        "绘制层出现裸浮点字面量（应改取 tokens::paint 或具名常量）：\n{}",
        hits.join("\n")
    );
}

/// 扫描器自检：既不漏抓设计值，也不误报中性值/常量/注释/字符串。
#[test]
fn scanner_flags_design_values_only() {
    let flagged = [
        "let h = row.h - 12.0 * scale;",
        "let r = 1.5 * scale;",
        "let step = (3.0 * scale).round();",
        "let ratio = row.w * 0.45;",
        "let x = 1. * scale;",
        "let pad = some.min(2.0);",
        "let w = rw2 + 2.0;",
    ];
    for line in flagged {
        assert!(!float_hits(line).is_empty(), "`{line}` 应被判为裸设计数值");
    }
    let clean = [
        "const INDICATOR_W: f32 = 3.0;",
        "pub(crate) const HALF: f32 = 0.5;",
        "let y = (a + b) / 2.0;",
        "let d = 2.0 * vp.h;",
        "let span = 1..total;",
        "let z = 0.0;",
        "let one = 1.0;",
        "// 旧值 12.0 已迁到 tokens",
        "let s = \"v1.5 is not a token\";",
        "let x = crate::tokens::paint::INDICATOR_W * scale;",
    ];
    for line in clean {
        let hits = float_hits(line);
        assert!(hits.is_empty(), "`{line}` 不应命中: {hits:?}");
    }
}

/// 浮层绘制文件（弹层 / 浮层卡片 / 模态 / 设置面板）：不得新增 hairline 描边。
fn overlay_paint_targets() -> Vec<PathBuf> {
    let src = crate_src();
    let mut files = vec![
        src.join("paint_overlay.rs"),
        src.join("chrome/paint.rs"),
        src.join("view/modal.rs"),
        src.join("view/settings/paint.rs"),
    ];
    files.retain(|p| p.is_file());
    files.sort();
    files
}

/// 逐条核准的 hairline 用途：（相对路径, 该行必须包含的片段, 出现次数, 理由）。
///
/// 口径同 `color_lint_tests`：条目一旦不再命中就失败，避免白名单变成永久后门。
const ALLOWED_HAIRLINE: &[(&str, &str, usize, &str)] = &[(
    "chrome/paint.rs",
    "stroke::HAIRLINE as u32,",
    2,
    "菜单栏底边 + 状态栏顶边：chrome 分隔线（契约 §四 hairline 的正当用途），不是浮层描边",
)];

/// 取一行代码里所有「含 SHADOW 的全大写标识符」，用于枚举绘制层引用到的阴影令牌名。
fn shadow_idents(line: &str) -> Vec<String> {
    let code = strip_strings(strip_comment(line));
    let mut out = Vec::new();
    for token in code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_')) {
        let uppercase = !token.chars().any(|c| c.is_ascii_lowercase());
        if token.contains("SHADOW") && uppercase {
            out.push(token.to_string());
        }
    }
    out
}

/// 相对 crate `src/` 的路径（统一正斜杠）。
fn rel_path(src: &Path, path: &Path) -> String {
    path.strip_prefix(src)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// R-05 / V-C5：浮层两档阴影白名单 + 浮层零描边（不得新增 hairline）。
///
/// 三条判据：
/// 1. `tokens::surface` 里类型为 `&[(f32, u8)]` 的阴影层数组恰好两个
///    （`SHADOW_FLOAT` / `SHADOW_WINDOW`），新增第三档直接失败；
/// 2. 绘制层投影原语（`view/frame.rs` 的 `fill_shadow` / `fill_shadow_high`）只引用这两个
///    白名单名字，不得出现第二个阴影来源；
/// 3. 浮层绘制文件不得用 `stroke::HAIRLINE` 画边框（白名单逐条给理由）。
#[test]
fn overlay_shadows_are_two_tier_whitelist_and_hairline_free() {
    use crate::tokens::surface;
    let src = crate_src();

    // 判据 1：阴影层数组只有两档，且就是白名单的那两个名字。
    let tokens = fs::read_to_string(src.join("tokens.rs")).expect("读取 tokens.rs 失败");
    let mut tiers: Vec<String> = Vec::new();
    for raw in tokens.lines() {
        let code = strip_comment(raw);
        if !code.contains("const ") || !code.contains(": &[(f32, u8)]") {
            continue;
        }
        let after = &code[code.find("const ").expect("已含 const") + "const ".len()..];
        tiers.push(
            after
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect(),
        );
    }
    assert_eq!(
        tiers,
        vec!["SHADOW_FLOAT".to_string(), "SHADOW_WINDOW".to_string()],
        "浮层阴影只允许两档层数组；第三档请在既有两档上调参"
    );
    assert_eq!(
        surface::SHADOW_TIERS.len(),
        tiers.len(),
        "白名单长度必须等于阴影层数组数"
    );

    // 判据 2：投影原语只消费白名单名字。
    let frame = fs::read_to_string(src.join("view/frame.rs")).expect("读取 view/frame.rs 失败");
    let mut used: Vec<String> = Vec::new();
    for raw in frame.lines() {
        for id in shadow_idents(raw) {
            if !used.contains(&id) {
                used.push(id);
            }
        }
    }
    used.sort();
    assert_eq!(
        used,
        vec!["SHADOW_FLOAT".to_string(), "SHADOW_WINDOW".to_string()],
        "投影原语只能引用白名单阴影（R-05）"
    );

    // 判据 3：白名单条目必须与代码一一对上（数量相同、理由留在常量里）。
    for (path, snippet, expected, reason) in ALLOWED_HAIRLINE {
        let text = fs::read_to_string(src.join(path)).expect("读取 hairline 白名单文件失败");
        let found = text
            .lines()
            .filter(|l| strip_comment(l).contains(snippet))
            .count();
        assert_eq!(
            found, *expected,
            "白名单条目与代码不一致（{path}）：{reason}"
        );
    }

    // 判据 3（续）：白名单之外不得出现 hairline。
    let mut hits: Vec<String> = Vec::new();
    for path in &overlay_paint_targets() {
        let rel = rel_path(&src, path);
        let text = fs::read_to_string(path).expect("读取浮层绘制文件失败");
        let allowed: usize = ALLOWED_HAIRLINE
            .iter()
            .filter(|(p, _, _, _)| *p == rel)
            .map(|(_, _, n, _)| *n)
            .sum();
        let found = text
            .lines()
            .filter(|l| strip_comment(l).contains("stroke::HAIRLINE"))
            .count();
        if found != allowed {
            hits.push(format!("{rel}: hairline {found} 处（白名单 {allowed} 处）"));
        }
    }
    assert!(
        hits.is_empty(),
        "浮层绘制出现未核准的 hairline 描边（R-05：浮层零描边，层次靠光）：\n{}",
        hits.join("\n")
    );
}
