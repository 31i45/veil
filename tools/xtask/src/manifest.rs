//! `tests/qa/probe-manifest.json` 的加载、校验与分层选择（探针门禁唯一事实源）。
//!
//! 设计约束（与旧 `tools/verify/qa_manifest.py` 一一对应）：
//! - 清单是**唯一事实源**：探针的 package / target / env / tier / 超时只允许写在这里。
//! - 计数是硬断言：`expected_total` / `expected_unique_tests` / `expected_by_tier` /
//!   `expected_pr_ids` 任何一项与实际内容不符即判失败。新增或删除一行 `#[ignore]`
//!   测试而不同步清单时，门禁必须变红，而不是静默少跑。
//! - 源码侧的 ignored 集合**只由 cargo 产生**（`cargo test -- --ignored --list`）：
//!   任何文本正则都无法覆盖文档注释、raw string、`cfg_attr`、`include!`、
//!   `macro_rules!` 生成的测试。
//!
//! 本模块不判定探针结果，只做解析、对账与命令构造。

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use regex::Regex;
use serde_json::Value;

use crate::proc::{self, RunError};
use crate::sha256;

pub const SCHEMA_VERSION: i64 = 1;

/// 允许的分层：pr = 每个 PR/push 都跑；interactive = 交互桌面 + 固定规格机器。
pub const VALID_TIERS: [&str; 2] = ["pr", "interactive"];
const VALID_KINDS: [&str; 6] = [
    "perf",
    "pathological",
    "fuzz",
    "diagnostic",
    "evidence",
    "child",
];
const VALID_TARGET_KINDS: [&str; 2] = ["lib", "test"];
const VALID_PROFILES: [&str; 2] = ["debug", "release"];

/// child 探针由父测试以环境变量拉起；缺 env 时测试自身必须失败，这里也强制要求声明。
const CHILD_REQUIRED_ENV: [(&str, &[&str]); 2] = [
    ("pathological_eval_child", &["VEIL_PATHOLOGICAL_EVAL"]),
    ("pathological_oom_child", &["VEIL_PATHOLOGICAL_OOM"]),
];

/// `cargo test -- --ignored --list` 的测试行后缀。
const HARNESS_LINE_SUFFIX: &str = ": test";

/// 链接器缺失的特征串。真实 workspace 里 `linker `cc` not found` 出现在输出前部，
/// 所以必须扫**完整输出**，不能只看尾部若干行。
const LINKER_FAILURE_PATTERNS: [&str; 7] = [
    r"linker .*not found",
    r"linker .*not recognized",
    r"unable to find library -lc",
    r"cannot find -lc",
    r"link\.exe.*not found",
    r"LINK : fatal error",
    r"failed to find tool.*cc",
];

/// 清单结构或计数不合法。消息直接进 CI 日志，必须可整改。
#[derive(Debug)]
pub struct ManifestError(pub String);

impl std::fmt::Display for ManifestError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// 加载后的清单：保留原始 JSON 与指纹。
pub struct Manifest {
    /// 调用方给出的路径（可能是相对路径），日志与报告原样使用。
    pub path: PathBuf,
    pub sha256: String,
    pub value: Value,
}

/// 一条探针。字段已通过校验；`probe_pattern` 必为正则，不存在 null。
#[derive(Debug, Clone)]
pub struct Probe {
    pub id: String,
    pub test: String,
    pub package: String,
    pub target_kind: String,
    pub target_name: Option<String>,
    pub kind: String,
    pub category: String,
    pub tier: String,
    pub profile: String,
    pub timeout_s: u64,
    pub env: Vec<(String, String)>,
    pub probe_pattern: String,
    pub module_path: Option<String>,
}

/// 源码侧 ignored 集合的取得状态：`not-run` 表示**未经证实**，调用方不得当 PASS。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceStatus {
    Cargo,
    NotRun,
}

impl SourceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            SourceStatus::Cargo => "cargo",
            SourceStatus::NotRun => "not-run",
        }
    }
}

/// 源码扫描失败的原因分类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScanReason {
    /// 目标平台之外缺 C 链接器：记 NOT_RUN，不算测试失败。
    LinkerMissing,
    /// 真失败（编译错误、包名错、工具缺失）。
    BuildFailed,
}

pub struct ScanError {
    pub message: String,
    pub reason: ScanReason,
}

/// 仓库根：`cargo run -p xtask` 始终在同一棵树里，编译期清单目录上溯两级即仓库根。
/// 二进制被复制到别处时退回当前工作目录，避免用错根却静默跑过。
pub fn repo_root() -> PathBuf {
    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Ok(root) = manifest_dir.join("..").join("..").canonicalize() {
        if root.join("tests/qa/probe-manifest.json").is_file() {
            return root;
        }
    }
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

/// 默认清单：`<仓库根>/tests/qa/probe-manifest.json`。
pub fn default_manifest_path() -> PathBuf {
    repo_root()
        .join("tests")
        .join("qa")
        .join("probe-manifest.json")
}

/// 清单所在仓库根（`<根>/tests/qa/probe-manifest.json` 里清单文件上溯三级），
/// 相对报告路径以此为基准。
pub fn workspace_root_for(manifest_path: &Path) -> PathBuf {
    let resolved = manifest_path
        .canonicalize()
        .unwrap_or_else(|_| manifest_path.to_path_buf());
    resolved
        .parent()
        .and_then(Path::parent)
        .and_then(Path::parent)
        .map(Path::to_path_buf)
        .unwrap_or_else(repo_root)
}

/// 展示用路径：去掉 Windows canonicalize 带来的 `\\?\` 前缀，保证日志与报告可读、可 grep。
pub fn display_path(path: &Path) -> String {
    let text = path.display().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(rest) => rest.to_string(),
        None => text,
    }
}

/// 读取并指纹化清单。任何异常都转成可整改的 `ManifestError`。
pub fn load(path: Option<&Path>) -> Result<Manifest, ManifestError> {
    let path = path
        .map(Path::to_path_buf)
        .unwrap_or_else(default_manifest_path);
    if !path.is_file() {
        return Err(ManifestError(format!("探针清单不存在：{}", path.display())));
    }
    let bytes = std::fs::read(&path)
        .map_err(|err| ManifestError(format!("探针清单不可读：{}（{err}）", path.display())))?;
    let value: Value = serde_json::from_slice(&bytes).map_err(|err| {
        ManifestError(format!(
            "探针清单不是合法 JSON：{}（{err}）",
            path.display()
        ))
    })?;
    if !value.is_object() {
        return Err(ManifestError(format!(
            "探针清单根节点必须是 JSON 对象：{}",
            path.display()
        )));
    }
    Ok(Manifest {
        path,
        sha256: sha256::hex_digest(&bytes),
        value,
    })
}

/// 校验并返回 (probes, source_status)。任何不合法都返回 `ManifestError`。
pub fn validate(
    manifest: &Manifest,
    repo_root: &Path,
    cargo_argv: &[String],
) -> Result<(Vec<Probe>, SourceStatus), ManifestError> {
    let mut problems: Vec<String> = Vec::new();

    if manifest.value.get("schema_version").and_then(Value::as_i64) != Some(SCHEMA_VERSION) {
        problems.push(format!(
            "schema_version 必须是 {SCHEMA_VERSION}，实际 {}",
            jsonish(manifest.value.get("schema_version"))
        ));
    }

    let raw_probes = match manifest.value.get("probes").and_then(Value::as_array) {
        Some(items) if !items.is_empty() => items,
        _ => return Err(ManifestError("探针清单缺少非空的 probes 数组".to_string())),
    };

    let mut seen_ids: BTreeSet<String> = BTreeSet::new();
    let mut probes: Vec<Probe> = Vec::new();
    for (index, raw) in raw_probes.iter().enumerate() {
        if let Some(probe) = parse_probe(index, raw, &mut problems, &mut seen_ids) {
            probes.push(probe);
        }
    }

    if !problems.is_empty() {
        return Err(ManifestError(format!(
            "探针清单不合法：\n- {}",
            problems.join("\n- ")
        )));
    }

    // ---- 计数硬断言：清单增删一行必须失败 ----
    let total = probes.len() as i64;
    let unique_tests = probes
        .iter()
        .map(|probe| probe.test.as_str())
        .collect::<BTreeSet<_>>()
        .len() as i64;
    let by_tier = tier_counts(&probes);

    let declared_total = manifest.value.get("expected_total").and_then(Value::as_i64);
    if declared_total != Some(total) {
        problems.push(format!(
            "expected_total={} 与实际行数 {total} 不符：新增/删除探针必须同步更新清单的计数常量",
            jsonish(manifest.value.get("expected_total"))
        ));
    }
    let declared_unique = manifest
        .value
        .get("expected_unique_tests")
        .and_then(Value::as_i64);
    if declared_unique != Some(unique_tests) {
        problems.push(format!(
            "expected_unique_tests={} 与实际唯一测试数 {unique_tests} 不符",
            jsonish(manifest.value.get("expected_unique_tests"))
        ));
    }
    let declared_tiers = manifest
        .value
        .get("expected_by_tier")
        .and_then(Value::as_object)
        .cloned()
        .unwrap_or_default();
    for tier in VALID_TIERS {
        let declared = declared_tiers.get(tier).and_then(Value::as_i64);
        let actual = *by_tier.get(tier).unwrap_or(&0);
        if declared != Some(actual) {
            problems.push(format!(
                "expected_by_tier.{tier}={} 与实际 {actual} 不符",
                jsonish(declared_tiers.get(tier))
            ));
        }
    }
    let unknown_tiers: Vec<&str> = declared_tiers
        .keys()
        .map(String::as_str)
        .filter(|tier| !VALID_TIERS.contains(tier))
        .collect();
    if !unknown_tiers.is_empty() {
        problems.push(format!("expected_by_tier 出现未知分层：{unknown_tiers:?}"));
    }

    if !problems.is_empty() {
        return Err(ManifestError(format!(
            "探针清单计数不一致：\n- {}",
            problems.join("\n- ")
        )));
    }

    // ---- 与源码双向对账：缺失、多发、包归属都必须失败 ----
    // 逐行对账：同名 test 允许多行（不同 module_path），不能按 test 建字典，
    // 否则第一行会被第二行覆盖，第一行的 module_path 写错也不会被发现。
    let mut rows_by_name: BTreeMap<&str, Vec<&Probe>> = BTreeMap::new();
    for probe in &probes {
        rows_by_name
            .entry(probe.test.as_str())
            .or_default()
            .push(probe);
    }
    let packages: Vec<String> = probes
        .iter()
        .map(|probe| probe.package.clone())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();

    let mut source_status = SourceStatus::Cargo;
    match collect_ignored_via_cargo(&packages, cargo_argv, repo_root) {
        Err(scan) => {
            // 目标平台是 Windows（CI 有 MSVC 链接器），缺链接器必须 FAIL；
            // 其它平台缺链接器属环境边界，记 NOT_RUN，不能当测试失败，也不能折算 PASS。
            if scan.reason == ScanReason::LinkerMissing && !cfg!(windows) {
                source_status = SourceStatus::NotRun;
            } else {
                problems.push(format!("cargo --ignored --list 失败：{}", scan.message));
            }
        }
        Ok(source) => reconcile_source(&source, &rows_by_name, &mut problems),
    }

    // tier 变化无法单独识别时，至少保证「pr 集合」与声明列表严格一致；
    // 任何一条被改 tier 都会让这条断言失败。
    let pr_ids: Vec<String> = sorted_pr_ids(&probes);
    if let Some(declared) = manifest
        .value
        .get("expected_pr_ids")
        .and_then(Value::as_array)
    {
        let mut declared_ids: Vec<String> = declared
            .iter()
            .map(|item| match item.as_str() {
                Some(text) => text.to_string(),
                None => item.to_string(),
            })
            .collect();
        declared_ids.sort();
        if declared_ids != pr_ids {
            problems.push(format!(
                "expected_pr_ids 与实际 pr 分层不一致（改 tier 必须显式更新该列表）：声明 {declared_ids:?} vs 实际 {pr_ids:?}"
            ));
        }
    }

    if !problems.is_empty() {
        return Err(ManifestError(format!(
            "探针清单与源码不一致：\n- {}",
            problems.join("\n- ")
        )));
    }

    Ok((probes, source_status))
}

/// 校验单条探针；返回 `None` 表示该行不合法（问题已记进 `problems`）。
fn parse_probe(
    index: usize,
    raw: &Value,
    problems: &mut Vec<String>,
    seen_ids: &mut BTreeSet<String>,
) -> Option<Probe> {
    let Some(object) = raw.as_object() else {
        problems.push(format!("probes[{index}] 必须是对象"));
        return None;
    };
    let id = match object.get("id").and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => value.to_string(),
        _ => {
            problems.push(format!("probes[{index}] 缺少 id"));
            return None;
        }
    };
    let where_ = format!("probes[{index}]({id})");
    if !seen_ids.insert(id.clone()) {
        problems.push(format!("{where_} id 重复"));
    }

    let mut row_problems = 0usize;

    let test = match object.get("test").and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => value.to_string(),
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} 缺少 test（Rust 测试函数名，用于 cargo 过滤器）"),
            );
            String::new()
        }
    };
    let package = match object.get("package").and_then(Value::as_str) {
        Some(value) if !value.trim().is_empty() => value.to_string(),
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} 缺少 package"),
            );
            String::new()
        }
    };

    let target_kind = object
        .get("target")
        .and_then(|target| target.get("kind"))
        .and_then(Value::as_str)
        .unwrap_or("");
    let target_name = object
        .get("target")
        .and_then(|target| target.get("name"))
        .and_then(Value::as_str)
        .map(str::to_string);
    if !VALID_TARGET_KINDS.contains(&target_kind) {
        note(
            problems,
            &mut row_problems,
            format!("{where_} target.kind 必须是 {VALID_TARGET_KINDS:?} 之一"),
        );
    } else if target_kind == "test" && target_name.is_none() {
        note(
            problems,
            &mut row_problems,
            format!("{where_} target.kind=test 时必须给 target.name（cargo --test 名）"),
        );
    }

    let kind = match object.get("kind").and_then(Value::as_str) {
        Some(value) if VALID_KINDS.contains(&value) => value.to_string(),
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} kind 必须是 {VALID_KINDS:?} 之一"),
            );
            String::new()
        }
    };
    let tier = match object.get("tier").and_then(Value::as_str) {
        Some(value) if VALID_TIERS.contains(&value) => value.to_string(),
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} tier 必须是 {VALID_TIERS:?} 之一"),
            );
            String::new()
        }
    };
    let profile = match object.get("profile").and_then(Value::as_str) {
        Some(value) if VALID_PROFILES.contains(&value) => value.to_string(),
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} profile 必须是 {VALID_PROFILES:?} 之一"),
            );
            String::new()
        }
    };

    let timeout_s = match object.get("timeout_s").and_then(Value::as_i64) {
        Some(value) if value > 0 => value as u64,
        _ => {
            note(
                problems,
                &mut row_problems,
                format!("{where_} timeout_s 必须是正整数秒"),
            );
            0
        }
    };

    // allow_skip 已删除：任何 SKIP 都不得折算通过，探针要么真跑要么按 NOT_RUN 阻断。
    if object.contains_key("allow_skip") {
        note(
            problems,
            &mut row_problems,
            format!(
                "{where_} 不允许 allow_skip 字段：SKIP 不得折算 PASS，环境不满足请登记为 NOT_RUN 并阻断"
            ),
        );
    }

    let mut env: Vec<(String, String)> = Vec::new();
    match object.get("env") {
        None => {}
        Some(Value::Object(map)) => {
            let mut all_strings = true;
            for (key, value) in map {
                match value.as_str() {
                    Some(text) => env.push((key.clone(), text.to_string())),
                    None => all_strings = false,
                }
            }
            if !all_strings {
                note(
                    problems,
                    &mut row_problems,
                    format!("{where_} env 必须是字符串到字符串的对象"),
                );
            }
        }
        Some(_) => note(
            problems,
            &mut row_problems,
            format!("{where_} env 必须是字符串到字符串的对象"),
        ),
    }

    // 不允许 null：null 等于「这条探针不要求任何完成证据」，会把空跑合法化。
    let probe_pattern = match object.get("probe_pattern").and_then(Value::as_str) {
        Some(pattern) if !pattern.trim().is_empty() => {
            if let Err(err) = Regex::new(pattern) {
                note(
                    problems,
                    &mut row_problems,
                    format!("{where_} probe_pattern 不是合法正则：{err}"),
                );
            }
            pattern.to_string()
        }
        _ => {
            note(
                problems,
                &mut row_problems,
                format!(
                    "{where_} probe_pattern 必须是精确正则（不允许 null）：每条探针都必须输出可机器验证的 PROBE 行"
                ),
            );
            String::new()
        }
    };

    // child 探针：环境变量必须齐备，否则子进程会空跑。
    if kind == "child" {
        if let Some((_, keys)) = CHILD_REQUIRED_ENV
            .iter()
            .find(|(child_test, _)| *child_test == test)
        {
            for key in keys.iter() {
                if !env.iter().any(|(name, _)| name == key) {
                    note(
                        problems,
                        &mut row_problems,
                        format!("{where_} child 探针必须声明 env.{key}"),
                    );
                }
            }
        }
    }

    let reason_present = object
        .get("reason")
        .and_then(Value::as_str)
        .is_none_or(str::is_empty);
    if reason_present {
        note(
            problems,
            &mut row_problems,
            format!("{where_} 缺少 reason（为什么 ignore、如何判定）"),
        );
    }

    if row_problems > 0 {
        return None;
    }

    Some(Probe {
        id,
        test,
        package,
        target_kind: target_kind.to_string(),
        target_name,
        kind,
        category: object
            .get("category")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string(),
        tier,
        profile,
        timeout_s,
        env,
        probe_pattern,
        module_path: object
            .get("module_path")
            .and_then(Value::as_str)
            .map(str::to_string),
    })
}

/// 记一条探针级问题，并标脏该行。
fn note(problems: &mut Vec<String>, row_problems: &mut usize, message: String) {
    problems.push(message);
    *row_problems += 1;
}

/// 清单与 cargo 枚举结果的逐行对账。
fn reconcile_source(
    source: &BTreeMap<String, Vec<(String, String)>>,
    rows_by_name: &BTreeMap<&str, Vec<&Probe>>,
    problems: &mut Vec<String>,
) {
    let mut ambiguous: Vec<String> = Vec::new();
    for (name, pairs) in source {
        let distinct: BTreeSet<&str> = pairs.iter().map(|(_, path)| path.as_str()).collect();
        if distinct.len() <= 1 {
            continue;
        }
        let joined = pairs
            .iter()
            .map(|(_, path)| path.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        let packages: BTreeSet<&str> = pairs.iter().map(|(package, _)| package.as_str()).collect();
        for package in packages {
            ambiguous.push(format!("{name}@{package}（{} 处：{joined}）", pairs.len()));
        }
    }
    ambiguous.sort();
    if !ambiguous.is_empty() {
        problems.push(format!(
            "同名 ignored 测试出现在多个模块，清单无法唯一定位（必须用 module_path 区分）：{}",
            ambiguous.join("; ")
        ));
    }

    let source_names: BTreeSet<&str> = source.keys().map(String::as_str).collect();
    let manifest_names: BTreeSet<&str> = rows_by_name.keys().copied().collect();

    let unregistered: Vec<&str> = source_names.difference(&manifest_names).copied().collect();
    if !unregistered.is_empty() {
        problems.push(format!(
            "源码中有 #[ignore] 但清单未登记（新增探针必须进 tests/qa/probe-manifest.json 并同步计数）：{}",
            unregistered.join(", ")
        ));
    }
    let phantom: Vec<&str> = manifest_names.difference(&source_names).copied().collect();
    if !phantom.is_empty() {
        problems.push(format!(
            "清单登记了 cargo 列表里不存在的 ignored 测试（已删除/改名/去掉 #[ignore] 都必须同步清单）：{}",
            phantom.join(", ")
        ));
    }

    let mut mismatched: Vec<String> = Vec::new();
    for (name, rows) in rows_by_name {
        let Some(pairs) = source.get(*name) else {
            continue;
        };
        let source_packages: BTreeSet<&str> =
            pairs.iter().map(|(package, _)| package.as_str()).collect();
        let source_paths: BTreeSet<&str> = pairs.iter().map(|(_, path)| path.as_str()).collect();
        for row in rows {
            if !source_packages.contains(row.package.as_str()) {
                mismatched.push(format!(
                    "{name}(清单 package={}, cargo={source_packages:?})",
                    row.package
                ));
            }
            if let Some(module) = &row.module_path {
                if !source_paths.contains(module.as_str()) {
                    mismatched.push(format!(
                        "{name}(清单 module_path={module}, cargo={source_paths:?})"
                    ));
                }
            }
        }
    }
    mismatched.sort();
    if !mismatched.is_empty() {
        problems.push(format!(
            "清单与 cargo 归属不一致：{}",
            mismatched.join(", ")
        ));
    }
}

/// 逐包执行 `cargo test --locked -p <pkg> -- --ignored --list`。
///
/// 返回 `{测试名: [(包名, 完整路径), …]}`。保留完整路径 `mod::sub::name`，
/// 因为不同模块下的同名 ignored 测试必须能被区分：只取最后一段会让
/// 「新增一个同名不同模块的 ignored 测试」完全隐身。
pub fn collect_ignored_via_cargo(
    packages: &[String],
    cargo_argv: &[String],
    cwd: &Path,
) -> Result<BTreeMap<String, Vec<(String, String)>>, ScanError> {
    let mut found: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    for package in packages {
        let mut argv = cargo_argv.to_vec();
        argv.extend([
            "test".to_string(),
            "--locked".to_string(),
            "--package".to_string(),
            package.clone(),
            "--".to_string(),
            "--ignored".to_string(),
            "--list".to_string(),
        ]);
        let outcome = proc::run(&argv, cwd, &[], Duration::from_secs(1800)).map_err(|err| {
            let detail = match err {
                RunError::NotFound => "可执行文件不存在".to_string(),
                RunError::Io(message) => message,
            };
            ScanError {
                message: format!("无法执行 `{}`：{detail}", argv[0]),
                reason: ScanReason::BuildFailed,
            }
        })?;

        if outcome.code != 0 || outcome.timed_out {
            let full = outcome.combined();
            let lines: Vec<&str> = full.trim().lines().collect();
            let tail = lines
                .iter()
                .rev()
                .take(5)
                .rev()
                .copied()
                .collect::<Vec<_>>()
                .join(" / ");
            return Err(ScanError {
                message: format!("`{}` 退出码 {}：{tail}", argv.join(" "), outcome.code),
                reason: if looks_like_linker_failure(&full) {
                    ScanReason::LinkerMissing
                } else {
                    ScanReason::BuildFailed
                },
            });
        }

        for line in outcome.stdout.lines() {
            let line = line.trim();
            let Some(full_path) = line.strip_suffix(HARNESS_LINE_SUFFIX) else {
                continue;
            };
            let full_path = full_path.trim();
            if full_path.is_empty() {
                return Err(ScanError {
                    message: format!("`{}` 输出了无法解析的测试行：{line:?}", argv.join(" ")),
                    reason: ScanReason::BuildFailed,
                });
            }
            // 逐行解析：每一行都必须归到某个测试名，不允许「只取最后一条」。
            let Some(name) = full_path.rsplit("::").next() else {
                return Err(ScanError {
                    message: format!("`{}` 的行缺少测试名：{line:?}", argv.join(" ")),
                    reason: ScanReason::BuildFailed,
                });
            };
            if name.is_empty() {
                return Err(ScanError {
                    message: format!("`{}` 的行缺少测试名：{line:?}", argv.join(" ")),
                    reason: ScanReason::BuildFailed,
                });
            }
            let entry = (package.clone(), full_path.to_string());
            let bucket = found.entry(name.to_string()).or_default();
            // 同一测试在多个 target 重复打印时去重。
            if !bucket.contains(&entry) {
                bucket.push(entry);
            }
        }
    }
    Ok(found)
}

/// 判断 cargo 失败是否源于「本机没有可用链接器」：去 ANSI 后扫完整输出。
fn looks_like_linker_failure(output: &str) -> bool {
    let stripped = match Regex::new(r"\x1b\[[0-9;]*[A-Za-z]") {
        Ok(pattern) => pattern.replace_all(output, "").into_owned(),
        Err(_) => output.to_string(),
    };
    LINKER_FAILURE_PATTERNS.iter().any(|pattern| {
        Regex::new(&format!("(?i){pattern}"))
            .map(|regex| regex.is_match(&stripped))
            .unwrap_or(false)
    })
}

/// 按分层切分：返回 (选中, 未选中)。tier='all' 选中全部。
pub fn select<'a>(
    probes: &'a [Probe],
    tier: &str,
) -> Result<(Vec<&'a Probe>, Vec<&'a Probe>), ManifestError> {
    if tier == "all" {
        return Ok((probes.iter().collect(), Vec::new()));
    }
    if !VALID_TIERS.contains(&tier) {
        return Err(ManifestError(format!(
            "未知分层 {tier:?}，只允许 {VALID_TIERS:?} 或 all"
        )));
    }
    let mut chosen = Vec::new();
    let mut rest = Vec::new();
    for probe in probes {
        if probe.tier == tier {
            chosen.push(probe);
        } else {
            rest.push(probe);
        }
    }
    Ok((chosen, rest))
}

/// 清单为该分层声明的条数；`all` 用 `expected_total`，缺失记 -1（表示未声明）。
pub fn expected_count(manifest: &Manifest, tier: &str) -> i64 {
    if tier == "all" {
        return manifest
            .value
            .get("expected_total")
            .and_then(Value::as_i64)
            .unwrap_or(0);
    }
    manifest
        .value
        .get("expected_by_tier")
        .and_then(Value::as_object)
        .and_then(|tiers| tiers.get(tier))
        .and_then(Value::as_i64)
        .unwrap_or(-1)
}

/// 构造单条探针的 cargo test 命令（不含可执行文件本身）。
pub fn cargo_argv(probe: &Probe) -> Vec<String> {
    let mut argv = vec![
        "test".to_string(),
        "--locked".to_string(),
        "--package".to_string(),
        probe.package.clone(),
    ];
    if probe.target_kind == "lib" {
        argv.push("--lib".to_string());
    } else {
        argv.push("--test".to_string());
        argv.push(probe.target_name.clone().unwrap_or_default());
    }
    if probe.profile == "release" {
        argv.push("--release".to_string());
    }
    argv.extend([
        "--".to_string(),
        "--ignored".to_string(),
        "--nocapture".to_string(),
        "--test-threads=1".to_string(),
        probe.test.clone(),
    ]);
    argv
}

/// 日志用的计数摘要：`rows=24 unique_tests=23 pr=4 interactive=20`。
pub fn describe_counts(probes: &[Probe]) -> String {
    let unique = probes
        .iter()
        .map(|probe| probe.test.as_str())
        .collect::<BTreeSet<_>>()
        .len();
    let by_tier = tier_counts(probes);
    let tiers = VALID_TIERS
        .iter()
        .map(|tier| format!("{tier}={}", by_tier.get(*tier).copied().unwrap_or(0)))
        .collect::<Vec<_>>()
        .join(" ");
    format!("rows={} unique_tests={unique} {tiers}", probes.len())
}

fn tier_counts(probes: &[Probe]) -> BTreeMap<&'static str, i64> {
    let mut counts: BTreeMap<&'static str, i64> = BTreeMap::new();
    for tier in VALID_TIERS {
        let count = probes.iter().filter(|probe| probe.tier == tier).count();
        counts.insert(tier, count as i64);
    }
    counts
}

fn sorted_pr_ids(probes: &[Probe]) -> Vec<String> {
    let mut ids: Vec<String> = probes
        .iter()
        .filter(|probe| probe.tier == "pr")
        .map(|probe| probe.id.clone())
        .collect();
    ids.sort();
    ids
}

/// JSON 值的人类可读形态（缺失记 `null`），用于错误信息复述声明值。
fn jsonish(value: Option<&Value>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "null".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn workspace_root_of_default_manifest_is_repo_root() {
        let manifest = default_manifest_path();
        assert!(
            manifest.is_file(),
            "默认清单必须存在：{}",
            display_path(&manifest)
        );
        assert_eq!(workspace_root_for(&manifest), repo_root());
    }

    #[test]
    fn display_path_strips_verbatim_prefix() {
        assert_eq!(
            display_path(Path::new(r"\\?\D:\Veil\tests\qa")),
            r"D:\Veil\tests\qa"
        );
        assert_eq!(display_path(Path::new(r"D:\Veil")), r"D:\Veil");
    }

    #[test]
    fn select_splits_by_tier() {
        let probe = |id: &str, tier: &str| Probe {
            id: id.to_string(),
            test: format!("test_{id}"),
            package: "veil".to_string(),
            target_kind: "lib".to_string(),
            target_name: None,
            kind: "perf".to_string(),
            category: "timing".to_string(),
            tier: tier.to_string(),
            profile: "debug".to_string(),
            timeout_s: 60,
            env: Vec::new(),
            probe_pattern: "^PROBE ".to_string(),
            module_path: None,
        };
        let probes = vec![probe("a", "pr"), probe("b", "interactive")];

        let (chosen, rest) = select(&probes, "pr").expect("pr 是合法分层");
        assert_eq!(chosen.len(), 1);
        assert_eq!(rest.len(), 1);
        let (all, none) = select(&probes, "all").expect("all 是合法分层");
        assert_eq!((all.len(), none.len()), (2, 0));
        assert!(select(&probes, "nightly").is_err());
    }
}
