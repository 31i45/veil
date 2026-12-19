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
