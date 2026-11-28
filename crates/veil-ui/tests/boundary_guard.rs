//! 边界守卫（D3.1）：`veil-core` 必须保持零 GUI / 零异步依赖。
//! 依赖边界是构建事实，直接读被守护 crate 的清单，比文档约定更早失效。
//! 缓存失效入口的唯一性由 `app_tests::memo_hit_equals_forced_after_any_sequence`
//! 等基线性质测试守护（派生缓存命中 == 强制重算）。
//!
//! 另含产品源码门禁（阶段二·分层类型化错误 / 本 spec 的残余收口）：
//! - 产品代码不得返回未类型化错误 `Result<_, String | &str | &'static str>`
//!   （测试模块与测试目录除外）；
//! - 产品路径不得重新引入 `pulldown_cmark`（渲染只能经 `veil_core::html`）；
//! - 产品依赖不得引入 `thiserror` / `anyhow`（手写枚举 + `Display`）；
//! - 全局行数预算：任意产品源码单个 `.rs` ≤1500 行（唯一豁免是 vendored 实体表）；
//! - 不得回潮通用不透明诊断兜底；语法层不得依赖 HTML 渲染器（语法 → IR 单向）。

const CORE_MANIFEST: &str = include_str!("../../veil-core/Cargo.toml");

/// 策略层依赖白名单：veil-core 只允许这三项。
/// 新增依赖须同步更新 ALLOWED 并说明理由（ADR-001：内核不得引入 GUI/异步运行时）。
const ALLOWED: [&str; 3] = ["lapce-xi-rope", "serde", "serde_json"];

/// GUI / 异步运行时黑名单（不区分连字符/下划线写法）。
const BANNED_CRATES: [&str; 9] = [
    "winit",
    "cosmic-text",
    "softbuffer",
    "arboard",
    "notify",
    "latex-rust",
    "tokio",
    "async-std",
    "pollster",
];

/// 取 `[dependencies]` 段（不含 dev-dependencies）。
fn core_dependencies_section() -> &'static str {
    CORE_MANIFEST
        .split_once("[dependencies]")
        .and_then(|(_, rest)| rest.split_once("[dev-dependencies]"))
        .map(|(deps, _)| deps)
        .expect("veil-core/Cargo.toml 必须含 [dependencies] 与 [dev-dependencies] 段")
}

/// `[dependencies]` 段内出现的顶层键（依赖名）。
fn core_dependency_names() -> Vec<&'static str> {
    core_dependencies_section()
        .lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .filter_map(|l| l.split_once('=').map(|(k, _)| k.trim()))
        .filter(|k| !k.is_empty())
        .collect()
}

/// 白名单语义：出现未登记依赖即失败（精确清单匹配会在条目顺序/注释变化时误报）。
#[test]
fn veil_core_dependencies_stay_minimal() {
    let unknown: Vec<&str> = core_dependency_names()
        .into_iter()
        .filter(|k| !ALLOWED.contains(k))
        .collect();
    assert!(
        unknown.is_empty(),
        "veil-core 出现未登记的依赖 {unknown:?}：新增依赖须同步更新 ALLOWED 并说明理由\
         （ADR-001：内核不得引入 GUI/异步运行时）"
    );
}

/// 白名单自身不得收录 GUI / 异步黑名单里的 crate（防止门禁被放宽）。
#[test]
fn allowed_core_dependencies_exclude_gui_and_async_crates() {
    for banned in BANNED_CRATES {
        let hyphen = banned.replace('_', "-");
        let underscore = banned.replace('-', "_");
        assert!(
            !ALLOWED
                .iter()
                .any(|a| a.replace('_', "-") == hyphen || a.replace('-', "_") == underscore),
            "ALLOWED 不得收录 {banned}"
        );
    }
}

#[test]
fn veil_core_manifest_mentions_no_gui_or_async_crate() {
    for banned in BANNED_CRATES {
        assert!(
            !CORE_MANIFEST.contains(banned),
            "veil-core 不得依赖 {banned}"
        );
    }
}

// ---------------------------------------------------------------------------
// 三层架构守卫：机制层不得反向依赖编排层（详见 docs/architecture-layering.md）
// ---------------------------------------------------------------------------

/// veil-ui（机制层）不得引用 veil crate（编排层）的顶层类型。
/// cargo tree -p veil-ui -e no-dev 不应出现 veil crate；此处 cargo test 的
/// 编译阶段已足够保证依赖方向正确，额外 grep Cargo.toml 作为早期硬门禁。
#[test]
fn veil_ui_does_not_depend_on_veil_crate() {
    let veil_ui_toml = include_str!("../../veil-ui/Cargo.toml");
    assert!(
        !veil_ui_toml.contains("veil = ") || !veil_ui_toml.contains("path = \"../veil\""),
        "veil-ui must not depend on veil crate (策略层: veil-core, 编排层: veil bin)"
    );
}

/// veil-mermaid-offline（机制层）同样不得引用 veil crate（编排层）。
#[test]
fn veil_mermaid_offline_does_not_depend_on_veil_crate() {
    let offline_toml = include_str!("../../veil-mermaid-offline/Cargo.toml");
    assert!(
        !offline_toml.contains("veil = ") || !offline_toml.contains("path = \"../veil\""),
        "veil-mermaid-offline must not depend on veil crate (策略层: veil-core, 编排层: veil bin)"
    );
}

/// 机制层 crate 之间不得反向依赖：veil-mermaid-offline 不引用 veil-ui。
#[test]
fn veil_mermaid_offline_does_not_depend_on_veil_ui() {
    let offline_toml = include_str!("../../veil-mermaid-offline/Cargo.toml");
    assert!(
        !offline_toml.contains("veil-ui"),
        "veil-mermaid-offline（机制层）不得反向依赖 veil-ui"
    );
}

// ---------------------------------------------------------------------------
// 编排层入口守卫：不得绕过 MermaidRenderer trait 直连 SVG 光栅化实现
// ---------------------------------------------------------------------------

/// 编排层（`veil/src/lib.rs`、`veil/src/export/` 下全部模块）只能经
/// `MermaidRenderer` trait 消费 Mermaid；出现 resvg/usvg 即意味着绕过 trait 接缝
/// 直连光栅化实现。`latex_rust` 不在禁止之列：编排层用它构造 `MathRenderer`
/// 实现（ADR-002）。
#[test]
fn orchestration_layer_does_not_rasterize_svg_directly() {
    let root = workspace_root();
    let export_dir = root.join("crates/veil/src/export");
    // 运行期读目录：export 按语义拆分/新增模块时自动纳入，无需逐个登记。
    let mut entries: Vec<PathBuf> = std::fs::read_dir(&export_dir)
        .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", export_dir.display()))
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("rs"))
        .collect();
    entries.sort();
    assert!(
        !entries.is_empty(),
        "export/ 下应至少有一个 .rs 文件: {}",
        export_dir.display()
    );
    let mut sources = vec![(
        "veil/src/lib.rs".to_string(),
        include_str!("../../veil/src/lib.rs").to_string(),
    )];
    for path in entries {
        let name = path
            .strip_prefix(&root)
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        let src = std::fs::read_to_string(&path)
            .unwrap_or_else(|error| panic!("读取 {} 失败: {error}", path.display()));
        sources.push((name, src));
    }
    for (name, src) in &sources {
        for needle in ["resvg::", "usvg::"] {
            assert!(
                !src.contains(needle),
                "编排层 {name} 不得直连光栅化实现（出现 `{needle}`）：请经 MermaidRenderer trait 调用"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// 产品源码守卫：类型化错误 / 单一渲染源 / 错误依赖
// ---------------------------------------------------------------------------

use std::path::{Path, PathBuf};

/// 仓库根（`crates/veil-ui` 的上两级）。
fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(Path::parent)
        .expect("crates/<crate> 上级应为仓库根")
        .to_path_buf()
}

/// 全部产品源码（`crates/*/src/**/*.rs`，排除测试目录与 `*_tests.rs`）。
fn product_sources() -> Vec<(PathBuf, String)> {
    fn walk(dir: &Path, out: &mut Vec<(PathBuf, String)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                // 测试目录不是产品代码：`tests/`、`app_tests/`（含拆分母目录里的 tests/）。
                if name == "tests" || name == "app_tests" {
                    continue;
                }
                walk(&path, out);
            } else if path.extension().and_then(|s| s.to_str()) == Some("rs") {
                let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("");
                if name.ends_with("_tests.rs") || name == "tests.rs" {
                    continue;
                }
                if let Ok(text) = std::fs::read_to_string(&path) {
                    out.push((path, text));
                }
            }
        }
    }
    let crates = workspace_root().join("crates");
    let mut out = Vec::new();
    let Ok(entries) = std::fs::read_dir(&crates) else {
        return out;
    };
    for entry in entries.flatten() {
        let src = entry.path().join("src");
        if src.is_dir() {
            walk(&src, &mut out);
        }
    }
    out
}

/// 裁掉文件末尾的 `#[cfg(test)] mod tests { ... }` 段。
/// 约定：文件内测试模块一律位于文件末尾（阶段二 SubTask 2.1）。
fn product_part(src: &str) -> &str {
    let mut offset = 0usize;
    for line in src.split_inclusive('\n') {
        if line.trim() == "#[cfg(test)]" {
            let rest = &src[offset + line.len()..];
            let next = rest
                .lines()
                .map(str::trim)
                .find(|l| !l.is_empty() && !l.starts_with("//"));
            if next.is_some_and(|l| l.starts_with("mod ") && l.ends_with('{')) {
                return &src[..offset];
            }
        }
        offset += line.len();
    }
    src
}

/// 统计错误类型未类型化的 `Result<_, T>`：`String` / `&str` / `&'static str`
/// （支持多行泛型、嵌套尖括号与带生命周期引用）。
/// 只认同名标识符：`HashMap<String, String>`、`Vec<String>` 等不会被误计。
fn untyped_error_results(src: &str) -> Vec<String> {
    let bytes = src.as_bytes();
    let mut hits = Vec::new();
    let mut i = 0usize;
    while let Some(found) = src[i..].find("Result") {
        let start = i + found;
        let after = start + "Result".len();
        let ident_before =
            start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_');
        if ident_before {
            i = after;
            continue;
        }
        let mut j = after;
        while j < bytes.len() && bytes[j].is_ascii_whitespace() {
            j += 1;
        }
        if j >= bytes.len() || bytes[j] != b'<' {
            i = after;
            continue;
        }
        let mut depth = 0i32;
        let mut comma = None;
        let mut k = j;
        while k < bytes.len() {
            match bytes[k] {
                b'<' => depth += 1,
                b'>' => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                b',' if depth == 1 && comma.is_none() => comma = Some(k),
                _ => {}
            }
            k += 1;
        }
        if let Some(c) = comma {
            let err = src[c + 1..k].trim().trim_end_matches('>').trim();
            // 去掉引用与生命周期：`&str` / `&'static str` / `&'a str` 都归一到 `str`。
            let bare = err.strip_prefix('&').unwrap_or(err).trim();
            let bare = match bare.strip_prefix('\'') {
                Some(rest) => rest.split_whitespace().nth(1).unwrap_or(bare),
                None => bare,
            };
            if matches!(
                bare,
                "String" | "std::string::String" | "alloc::string::String" | "str"
            ) {
                let line = src[..start].bytes().filter(|&b| b == b'\n').count() + 1;
                hits.push(format!("line {line}: {}", src[start..k + 1].trim()));
            }
        }
        i = k.max(after);
    }
    hits
}

#[test]
fn product_sources_have_no_untyped_error_results() {
    let mut failures = Vec::new();
    for (path, text) in product_sources() {
        let hits = untyped_error_results(product_part(&text));
        if !hits.is_empty() {
            let rel = path.strip_prefix(workspace_root()).unwrap_or(&path);
            failures.push(format!("{}: {hits:?}", rel.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "产品代码仍返回未类型化错误 Result<_, String|&str|&'static str>（应返回本层错误枚举）：{failures:#?}"
    );
}

#[test]
fn product_sources_do_not_reparse_with_pulldown() {
    let mut failures = Vec::new();
    for (path, text) in product_sources() {
        if product_part(&text).contains("pulldown_cmark") {
            let rel = path.strip_prefix(workspace_root()).unwrap_or(&path);
            failures.push(rel.display().to_string());
        }
    }
    assert!(
        failures.is_empty(),
        "产品代码重新引入 pulldown_cmark（Markdown 只能经 veil_core::html 渲染）：{failures:?}"
    );
}

/// 全局行数预算：任意产品源码单个 `.rs` ≤1500 行。
/// 唯一豁免 `crates/veil-core/src/html/entities.rs`——vendored HTML5 实体数据表
/// （原样复制自 pulldown-cmark，保留 MIT 头），不是逻辑代码，不按模块预算约束。
/// 规则是全局的：不设目录白名单，测试文件由 `product_sources` 按名称排除。
#[test]
fn split_modules_stay_under_line_budget() {
    let mut failures = Vec::new();
    for (path, text) in product_sources() {
        let rel = path
            .strip_prefix(workspace_root())
            .unwrap_or(&path)
            .to_string_lossy()
            .replace('\\', "/");
        if rel.ends_with("html/entities.rs") {
            continue; // vendored 数据表
        }
        let lines = text.lines().count();
        if lines > 1500 {
            failures.push(format!("{rel}: {lines} 行"));
        }
    }
    assert!(
        failures.is_empty(),
        "产品源码超过 1500 行预算（唯一豁免 html/entities.rs）：{failures:?}"
    );
}

/// 防止「字符串错误换皮」回潮：产品源码不得出现通用不透明诊断兜底。
/// 本仓库可归因的失败必须用具名结构化变体；第三方只能经 `ThirdPartySource` 穷尽枚举。
#[test]
fn product_sources_do_not_use_generic_opaque_diagnostics() {
    let mut failures = Vec::new();
    for (path, text) in product_sources() {
        let src = product_part(&text);
        if src.contains("Opaque") || src.contains("OpaqueOrigin") {
            let rel = path.strip_prefix(workspace_root()).unwrap_or(&path);
            failures.push(rel.display().to_string());
        }
    }
    assert!(
        failures.is_empty(),
        "产品源码不得出现通用不透明诊断（Opaque/OpaqueOrigin）：第三方请用具名 ThirdPartySource，\
         本仓库路径请用结构化变体。命中：{failures:?}"
    );
}

/// 语法层 → IR 单向：`veil-core/src/syntax/**` 不得依赖 HTML 渲染器。
/// 语法层自带同名的 `syntax::html`（HTML 块/标签扫描原语），`super::html::…` 是本地模块，
/// 合法；跨层引用 `crate::html` / `veil_core::html` / 裸 `html::` 一律拒绝。
#[test]
fn syntax_layer_does_not_depend_on_html_renderer() {
    let syntax_root = workspace_root().join("crates/veil-core/src/syntax");
    let mut failures = Vec::new();
    for (path, text) in product_sources() {
        if !path.starts_with(&syntax_root) {
            continue;
        }
        let src = product_part(&text);
        if let Some(pos) = renderer_html_reference(src) {
            let line = src[..pos].bytes().filter(|&b| b == b'\n').count() + 1;
            let rel = path.strip_prefix(workspace_root()).unwrap_or(&path);
            failures.push(format!("{}:{line}", rel.display()));
        }
    }
    assert!(
        failures.is_empty(),
        "syntax 不得依赖 HTML 渲染器（语法 → IR 单向；本地 super::html 除外）：{failures:?}"
    );
}

/// 返回首个「依赖渲染器 html 模块」的字节位置。
fn renderer_html_reference(src: &str) -> Option<usize> {
    if let Some(pos) = src.find("crate::html") {
        return Some(pos);
    }
    if let Some(pos) = src.find("veil_core::html") {
        return Some(pos);
    }
    let mut base = 0usize;
    while let Some(offset) = src[base..].find("html::") {
        let abs = base + offset;
        if !src[..abs].ends_with("super::") {
            return Some(abs);
        }
        base = abs + "html::".len();
    }
    None
}

#[test]
fn product_manifests_exclude_untyped_error_crates() {
    for (name, manifest) in [
        ("veil-core", include_str!("../../veil-core/Cargo.toml")),
        ("veil-ui", include_str!("../../veil-ui/Cargo.toml")),
        (
            "veil-mermaid-offline",
            include_str!("../../veil-mermaid-offline/Cargo.toml"),
        ),
        ("veil", include_str!("../../veil/Cargo.toml")),
    ] {
        for needle in ["thiserror", "anyhow"] {
            assert!(
                !manifest.contains(needle),
                "{name}/Cargo.toml 不得引入 {needle}：错误类型手写 Display/Error，避免两套模型"
            );
        }
    }
}
