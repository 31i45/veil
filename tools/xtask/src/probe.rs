//! `xtask probe`：清单驱动的 ignored 探针门禁。
//!
//! 判定顺序（任一不满足即 FAIL，不允许折算 PASS）：退出码 → 失败数 → 空跑 →
//! 探针行 → SKIP 语义。退出码约定：0 PASS / 1 FAIL / 2 清单或工具错误 / 3 NOT_RUN。
//!
//! 与旧 `tools/verify/probe_gate.py` 的差别只在实现语言：清单校验、cargo 身份校验
//! （只信 `rustup which cargo` 与 `$CARGO_HOME/bin/cargo`，**绝不信任 PATH**）、
//! 逐条 SKIP、报告字段全部保留。

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use regex::{Regex, RegexBuilder};
use serde_json::{json, Map, Value};

use crate::log;
use crate::manifest::{self, Probe, SourceStatus};
use crate::proc::{self, RunError};

/// `test result: ok. 1 passed; 0 failed; 0 ignored; …` 判定行。
const TEST_RESULT_PATTERN: &str = r"(?m)^test result: (?P<verdict>\w+)\. (?P<passed>\d+) passed; (?P<failed>\d+) failed; (?P<ignored>\d+) ignored";
/// 输出里出现 SKIP 标记即阻断：SKIP 不得折算通过。
const SKIP_LINE_PATTERN: &str = r"(?m)^\s*SKIP(?::|\s)";
/// 报告与日志里保留的输出尾部长度（字符）。
const OUTPUT_TAIL_CHARS: usize = 4000;

struct Options {
    tier: String,
    manifest: Option<PathBuf>,
    list: bool,
    dry_run: bool,
    report: Option<PathBuf>,
}

pub fn run(args: &[String]) -> i32 {
    let options = match parse_options(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            print_usage();
            return 0;
        }
        Err(message) => {
            eprintln!("PROBE-GATE FAIL stage=args {message}");
            print_usage();
            return 2;
        }
    };

    let manifest = match manifest::load(options.manifest.as_deref()) {
        Ok(manifest) => manifest,
        Err(err) => {
            log("PROBE-GATE FAIL stage=manifest");
            log(&err.0);
            return 2;
        }
    };

    // cargo 身份先验证：源码 ignored 集合只能由真实 cargo 枚举。
    let repo_root = manifest::repo_root();
    let cargo_argv = match resolve_cargo(&repo_root) {
        Ok(argv) => argv,
        Err(message) => {
            log(&message);
            return 2;
        }
    };

    let (probes, source_status) = match manifest::validate(&manifest, &repo_root, &cargo_argv) {
        Ok(result) => result,
        Err(err) => {
            log("PROBE-GATE FAIL stage=manifest");
            log(&err.0);
            return 2;
        }
    };
    let (chosen, rest) = match manifest::select(&probes, &options.tier) {
        Ok(split) => split,
        Err(err) => {
            log("PROBE-GATE FAIL stage=manifest");
            log(&err.0);
            return 2;
        }
    };

    let expected = manifest::expected_count(&manifest, &options.tier);
    let workspace = manifest::workspace_root_for(&manifest.path);

    log(&format!(
        "PROBE-GATE manifest={}",
        manifest::display_path(&manifest.path)
    ));
    log(&format!("PROBE-GATE sha256={}", manifest.sha256));
    log(&format!(
        "PROBE-GATE source_scan={}",
        source_status.as_str()
    ));
    if source_status != SourceStatus::Cargo {
        log(
            "PROBE-GATE NOT_RUN source_scan：未用 cargo 枚举 #[ignore]，\
             清单与源码的一致性**未经证实**，本次结果不得作为门禁证据",
        );
    }
    log(&format!(
        "PROBE-GATE tier={} selected={} expected={expected} counts={}",
        options.tier,
        chosen.len(),
        manifest::describe_counts(&probes)
    ));

    if source_status != SourceStatus::Cargo && !options.dry_run && !options.list {
        // 环境缺失（无链接器）时不再逐个跑探针：那是「假装跑过」，会掩盖真实原因。
        log("");
        log(&format!(
            "PROBE-GATE VERDICT=NOT_RUN tier={} source_scan=not-run selected={}",
            options.tier,
            chosen.len()
        ));
        log("PROBE-GATE NOT_RUN reason=source-scan-unavailable：结果不得作为门禁证据");
        return 3;
    }

    if options.list {
        for probe in &chosen {
            log(&format!(
                "  SELECT {} ({}/{}, {})",
                probe.id, probe.kind, probe.category, probe.profile
            ));
        }
        for probe in &rest {
            log(&format!(
                "  SKIP   {} (tier={} 不在本次分层)",
                probe.id, probe.tier
            ));
        }
        return 0;
    }

    // 未选中项必须显式 SKIP，避免「少跑却看起来全绿」。
    for probe in &rest {
        log(&format!(
            "PROBE SKIP id={} tier={} reason=tier-not-selected",
            probe.id, probe.tier
        ));
    }

    if expected >= 0 && chosen.len() as i64 != expected {
        log(&format!(
            "PROBE-GATE FAIL stage=count detail=选中 {} 条与清单声明 {expected} 条不符",
            chosen.len()
        ));
        return 1;
    }

    let mut records: Vec<Map<String, Value>> = Vec::new();
    for probe in &chosen {
        log(&format!(
            "PROBE RUN id={} kind={} tier={} timeout_s={}",
            probe.id, probe.kind, probe.tier, probe.timeout_s
        ));
        let record = run_probe(probe, &cargo_argv, &workspace, options.dry_run);
        log(&format!(
            "PROBE {} id={} passed={} failed={} probe_line={} {} elapsed_s={}",
            field_str(&record, "status"),
            field_str(&record, "id"),
            field_u64(&record, "passed"),
            field_u64(&record, "failed"),
            field_bool(&record, "probe_line"),
            match record.get("fail_kind").and_then(Value::as_str) {
                Some(kind) => format!("fail_kind={kind}"),
                None => String::new(),
            },
            record
                .get("elapsed_s")
                .map(|value| value.to_string())
                .unwrap_or_else(|| "0".to_string())
        ));
        if field_str(&record, "status") == "FAIL" {
            log(&format!("  detail={}", field_str(&record, "detail")));
            let tail = record
                .get("output_tail")
                .and_then(Value::as_str)
                .unwrap_or_default();
            let lines: Vec<&str> = tail.trim().lines().collect();
            let start = lines.len().saturating_sub(25);
            for line in &lines[start..] {
                log(&format!("  out| {line}"));
            }
        }
        records.push(record);
    }

    let passed = records
        .iter()
        .filter(|record| field_str(record, "status") == "PASS")
        .count();
    let failed = records
        .iter()
        .filter(|record| field_str(record, "status") == "FAIL")
        .count();
    let skipped = records
        .iter()
        .filter(|record| field_str(record, "status") == "SKIP")
        .count();
    let not_run = records
        .iter()
        .filter(|record| field_str(record, "status") == "NOT_RUN")
        .count();
    let blocking_skip = skipped;
    let total_passed: u64 = records
        .iter()
        .map(|record| record.get("passed").and_then(Value::as_u64).unwrap_or(0))
        .sum();

    // 通过数必须与「清单声明的选中数」逐一对齐：多一条少一条都失败。
    let count_ok = total_passed == chosen.len() as u64;
    if !count_ok {
        log(&format!(
            "PROBE-GATE FAIL stage=asserted-count detail=实际通过测试数 {total_passed} 与选中数 {} 不符",
            chosen.len()
        ));
    }

    let mut verdict = if failed == 0
        && not_run == 0
        && skipped == 0
        && chosen.len() == records.len()
        && count_ok
        && source_status == SourceStatus::Cargo
    {
        "PASS"
    } else {
        "FAIL"
    };
    if options.dry_run {
        verdict = "NOT_RUN";
    } else if source_status != SourceStatus::Cargo {
        // 源码一致性未经证实：只能是 NOT_RUN，绝不能是 PASS。
        verdict = "NOT_RUN";
    }

    log("");
    log(&format!(
        "PROBE-GATE VERDICT={verdict} tier={} source_scan={} selected={} passed={passed} \
         failed={failed} skipped={skipped} not_run={not_run} asserted={total_passed} \
         blocking_skip={blocking_skip} unselected={}",
        options.tier,
        source_status.as_str(),
        chosen.len(),
        rest.len()
    ));

    if let Some(report_path) = &options.report {
        let unselected: Vec<Value> = rest
            .iter()
            .map(|probe| {
                json!({
                    "id": probe.id,
                    "tier": probe.tier,
                    "status": "SKIP(tier-not-selected)",
                })
            })
            .collect();
        let report = json!({
            "schema_version": 1,
            "gate": "probe-gate",
            "tier": options.tier,
            "source_scan": source_status.as_str(),
            "manifest": manifest::display_path(&manifest.path),
            "manifest_sha256": manifest.sha256,
            "selected": chosen.len(),
            "expected": expected,
            "passed": passed,
            "failed": failed,
            "asserted": total_passed,
            "skipped": skipped,
            "not_run": not_run,
            "blocking_skip": blocking_skip,
            "unselected": unselected,
            "verdict": verdict,
            "probes": records,
        });
        // 相对路径以清单所在仓库根为基准；报告固定 UTF-8 无 BOM、LF 换行。
        let target = if report_path.is_absolute() {
            report_path.clone()
        } else {
            workspace.join(report_path)
        };
        match write_report(&target, &report) {
            Ok(()) => log(&format!(
                "PROBE-GATE report={}",
                manifest::display_path(&target)
            )),
            Err(message) => {
                log(&format!("PROBE-GATE FAIL stage=report {message}"));
                return 1;
            }
        }
    }

    // 约定：环境缺失（无链接器）→ NOT_RUN / exit 3，既不算 PASS 也不算 FAIL；
    // 目标平台（Windows CI）上缺链接器必须 FAIL —— 见 manifest 的 reason 判定。
    if verdict == "NOT_RUN" && !options.dry_run {
        log("PROBE-GATE NOT_RUN reason=source-scan-unavailable：结果不得作为门禁证据");
        return 3;
    }
    if verdict == "PASS" {
        0
    } else {
        1
    }
}

/// 写证据报告：UTF-8 无 BOM、LF 换行、末尾单个换行。
fn write_report(path: &Path, report: &Value) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|err| format!("无法创建报告目录 {}：{err}", parent.display()))?;
    }
    let mut text =
        serde_json::to_string_pretty(report).map_err(|err| format!("报告无法序列化：{err}"))?;
    text.push('\n');
    std::fs::write(path, text.as_bytes())
        .map_err(|err| format!("无法写入 {}：{err}", path.display()))
}

/// 执行单条探针并按固定顺序判定。
fn run_probe(
    probe: &Probe,
    cargo_argv: &[String],
    workspace: &Path,
    dry_run: bool,
) -> Map<String, Value> {
    let mut argv = cargo_argv.to_vec();
    argv.extend(manifest::cargo_argv(probe));

    let mut envs = probe.env.clone();
    // 性能探针必须串行；即便 cargo 侧已给 --test-threads=1，也用环境变量兜底。
    envs.push(("RUST_TEST_THREADS".to_string(), "1".to_string()));

    let mut record = Map::new();
    record.insert("id".to_string(), json!(probe.id));
    record.insert("test".to_string(), json!(probe.test));
    record.insert("package".to_string(), json!(probe.package));
    record.insert("kind".to_string(), json!(probe.kind));
    record.insert("category".to_string(), json!(probe.category));
    record.insert("tier".to_string(), json!(probe.tier));
    record.insert("profile".to_string(), json!(probe.profile));
    record.insert("command".to_string(), json!(shell_join(&argv)));
    record.insert(
        "env".to_string(),
        Value::Object(
            probe
                .env
                .iter()
                .map(|(key, value)| (key.clone(), json!(value)))
                .collect(),
        ),
    );
    record.insert("status".to_string(), json!("NOT_RUN"));

    if dry_run {
        record.insert("detail".to_string(), json!("dry-run：未执行"));
        return record;
    }

    let started = Instant::now();
    let outcome = match proc::run(
        &argv,
        workspace,
        &envs,
        Duration::from_secs(probe.timeout_s),
    ) {
        Ok(outcome) => outcome,
        Err(RunError::NotFound) => {
            mark_fail(
                &mut record,
                "cargo-missing",
                format!("找不到 cargo 可执行文件：{:?}", cargo_argv.first()),
            );
            return record;
        }
        Err(RunError::Io(message)) => {
            mark_fail(&mut record, "spawn", message);
            return record;
        }
    };

    if outcome.timed_out {
        record.insert("elapsed_s".to_string(), json!(round2(started.elapsed())));
        let partial = outcome.stdout.clone();
        mark_fail(
            &mut record,
            "timeout",
            format!("超过 timeout_s={}s", probe.timeout_s),
        );
        record.insert("output_tail".to_string(), json!(tail_chars(&partial)));
        return record;
    }

    record.insert("elapsed_s".to_string(), json!(round2(started.elapsed())));
    record.insert("exit_code".to_string(), json!(outcome.code));

    let output = outcome.combined();
    let matches: Vec<_> = test_result_regex().captures_iter(&output).collect();
    let sum_group = |group: &str| -> u64 {
        matches
            .iter()
            .map(|captures| {
                captures
                    .name(group)
                    .and_then(|value| value.as_str().parse::<u64>().ok())
                    .unwrap_or(0)
            })
            .sum()
    };
    let passed_total = sum_group("passed");
    let failed_total = sum_group("failed");
    let ignored_total = sum_group("ignored");
    record.insert("test_result_lines".to_string(), json!(matches.len()));
    record.insert("passed".to_string(), json!(passed_total));
    record.insert("failed".to_string(), json!(failed_total));
    record.insert("ignored".to_string(), json!(ignored_total));

    // 清单里的 probe_pattern 已在校验阶段编译过；这里按多行语义再编译一次。
    let normalized = strip_libtest_prefixes(&output);
    let probe_hit = match RegexBuilder::new(&probe.probe_pattern)
        .multi_line(true)
        .build()
    {
        Ok(pattern) => pattern.is_match(&normalized),
        Err(err) => {
            mark_fail(
                &mut record,
                "probe-pattern",
                format!("probe_pattern 无法编译：{err}"),
            );
            return record;
        }
    };
    record.insert("probe_line".to_string(), json!(probe_hit));
    record.insert("output_tail".to_string(), json!(tail_chars(&output)));

    // 判定顺序：退出码 → 失败数 → 空跑 → 探针行 → SKIP 语义。
    if outcome.code != 0 {
        mark_fail(
            &mut record,
            "exit",
            format!("cargo 退出码 {}", outcome.code),
        );
        return record;
    }
    if failed_total > 0 {
        mark_fail(
            &mut record,
            "failed-tests",
            format!("{failed_total} 个断言失败"),
        );
        return record;
    }
    // 求和不设上限可伪造：过滤器只命中一个测试，就必须恰好 1 行 test result、passed==1。
    if matches.len() != 1 {
        mark_fail(
            &mut record,
            "test-result-lines",
            format!(
                "期望恰好 1 行 `test result`，实际 {} 行：多行累加可以被伪造，必须逐行核对",
                matches.len()
            ),
        );
        return record;
    }
    if passed_total != 1 {
        let (kind, detail) = if passed_total == 0 {
            (
                "zero-selected",
                "过滤器只应命中 1 个测试，实际 passed=0：0 passed 说明测试改名/被删除/清单过期，禁止记为通过".to_string(),
            )
        } else {
            (
                "unexpected-pass-count",
                format!("过滤器只应命中 1 个测试，实际 passed={passed_total}：多于 1 个说明过滤器过宽或输出被伪造"),
            )
        };
        mark_fail(&mut record, kind, detail);
        return record;
    }
    if !probe_hit {
        mark_fail(
            &mut record,
            "probe-missing",
            format!(
                "未匹配到 PROBE 行 {:?}：测试可能提前 return（缺 env）或未跑到结尾",
                probe.probe_pattern
            ),
        );
        return record;
    }
    if skip_line_regex().is_match(&output) {
        // SKIP 一律不得折算通过：要么修好环境让探针真跑，要么按 NOT_RUN 记录并阻断。
        mark_fail(
            &mut record,
            "skip-not-allowed",
            "输出含 SKIP 标记：SKIP 不得折算 PASS（清单已删除 allow_skip 逃生字段）".to_string(),
        );
        return record;
    }

    record.insert("status".to_string(), json!("PASS"));
    record.insert("detail".to_string(), json!(""));
    record
}

fn mark_fail(record: &mut Map<String, Value>, kind: &str, detail: String) {
    record.insert("status".to_string(), json!("FAIL"));
    record.insert("fail_kind".to_string(), json!(kind));
    record.insert("detail".to_string(), json!(detail));
}

fn field_str(record: &Map<String, Value>, key: &str) -> String {
    record
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

fn field_u64(record: &Map<String, Value>, key: &str) -> u64 {
    record.get(key).and_then(Value::as_u64).unwrap_or(0)
}

fn field_bool(record: &Map<String, Value>, key: &str) -> String {
    match record.get(key).and_then(Value::as_bool) {
        Some(true) => "true".to_string(),
        Some(false) => "false".to_string(),
        None => "null".to_string(),
    }
}

fn test_result_regex() -> &'static Regex {
    static COMPILED: OnceLock<Regex> = OnceLock::new();
    COMPILED.get_or_init(|| Regex::new(TEST_RESULT_PATTERN).expect("内置判定行正则必须可编译"))
}

fn skip_line_regex() -> &'static Regex {
    static COMPILED: OnceLock<Regex> = OnceLock::new();
    COMPILED.get_or_init(|| Regex::new(SKIP_LINE_PATTERN).expect("内置 SKIP 正则必须可编译"))
}

/// 剥掉 libtest 在 `--nocapture` 下加的行首 `test <ident> ... ` 前缀。
///
/// libtest 先写 `test tests::foo ... `（无换行）再让测试自身输出，于是测试打印的
/// `PROBE …` 行就落在同一行中部，`^PROBE` 这类锚点永远不命中。这里只剥 libtest 前缀，
/// 测试自身的输出逐字保留，判定强度不变（仍要求恰好 1 行 `test result`、passed==1、无 SKIP）。
fn strip_libtest_prefixes(output: &str) -> String {
    fn libtest_prefix_regex() -> &'static Regex {
        static COMPILED: OnceLock<Regex> = OnceLock::new();
        COMPILED.get_or_init(|| {
            Regex::new(r"(?m)^test \S+ \.\.\. ").expect("内置 libtest 前缀正则必须可编译")
        })
    }
    libtest_prefix_regex().replace_all(output, "").into_owned()
}

/// 取输出尾部若干字符（按字符而非字节，避免切碎多字节字符）。
fn tail_chars(text: &str) -> String {
    let total = text.chars().count();
    if total <= OUTPUT_TAIL_CHARS {
        return text.to_string();
    }
    text.chars().skip(total - OUTPUT_TAIL_CHARS).collect()
}

fn round2(elapsed: Duration) -> f64 {
    let seconds = elapsed.as_secs_f64() * 100.0;
    seconds.round() / 100.0
}

/// 与 `shlex.quote` 等价的展示用引号：命令里出现空格也能被人工复原。
fn shell_join(argv: &[String]) -> String {
    argv.iter()
        .map(|arg| shell_quote(arg))
        .collect::<Vec<_>>()
        .join(" ")
}

fn shell_quote(arg: &str) -> String {
    let safe = !arg.is_empty()
        && arg
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-@%+=:,./\\".contains(c));
    if safe {
        arg.to_string()
    } else {
        format!("'{}'", arg.replace('\'', r"'\''"))
    }
}

/// 可信 cargo 候选：`rustup which cargo` 与 `$CARGO_HOME/bin/cargo`。
///
/// **PATH 不被采用**：把假 cargo 放到 PATH 前面就能整体伪造门禁。
/// 威胁模型：本地攻击者若能改 `CARGO_HOME` / 劫持 rustup 仍可伪造；CI 是信任边界，
/// 发布证据必须来自 CI 运行。此处的目标是「不默认信任 PATH」，而不是绝对防篡改。
fn trusted_cargo_candidates() -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(rustup) = which("rustup") {
        let argv = vec![
            rustup.display().to_string(),
            "which".to_string(),
            "cargo".to_string(),
        ];
        if let Ok(outcome) = proc::run(&argv, &manifest::repo_root(), &[], Duration::from_secs(120))
        {
            let stdout = outcome.stdout.trim();
            if outcome.code == 0 && !stdout.is_empty() {
                candidates.push(PathBuf::from(stdout));
            }
        }
    }
    let exe = cargo_exe_name();
    if let Some(cargo_home) = std::env::var_os("CARGO_HOME") {
        candidates.push(PathBuf::from(cargo_home).join("bin").join(exe));
    }
    if let Some(home) = user_home() {
        candidates.push(home.join(".cargo").join("bin").join(exe));
    }
    candidates
}

fn cargo_exe_name() -> &'static str {
    if cfg!(windows) {
        "cargo.exe"
    } else {
        "cargo"
    }
}

/// 用户主目录：Windows 用 `USERPROFILE`，其它平台用 `HOME`（对应 `Path.home()`）。
fn user_home() -> Option<PathBuf> {
    let key = if cfg!(windows) { "USERPROFILE" } else { "HOME" };
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}

/// 解析可信 cargo，并先做身份校验（版本形态 + workspace 包名 + rustc 交叉校验）。
fn resolve_cargo(repo_root: &Path) -> Result<Vec<String>, String> {
    let Some(resolved) = trusted_cargo_candidates()
        .into_iter()
        .find(|path| path.is_file())
    else {
        return Err(
            "PROBE-GATE FAIL stage=cargo-unresolved detail=既没有 `rustup which cargo`，\
             也没有 $CARGO_HOME/bin/cargo；PATH 上的 cargo 不被采用（可被伪造）"
                .to_string(),
        );
    };
    log(&format!(
        "PROBE-GATE cargo={}（来源：rustup/CARGO_HOME）",
        resolved.display()
    ));
    let argv = vec![resolved.display().to_string()];
    assert_cargo_identity(&argv, repo_root)?;
    Ok(argv)
}

fn assert_cargo_identity(argv: &[String], repo_root: &Path) -> Result<(), String> {
    let version = run_tool(argv, repo_root, &["--version"])?;
    if version.code != 0 || !looks_like_version(&version.stdout, "cargo") {
        return Err(format!(
            "PROBE-GATE FAIL stage=cargo-identity detail=`{} --version` 输出不像 cargo：{}",
            argv[0],
            first_200(&version.stdout, &version.stderr)
        ));
    }

    let metadata = run_tool(
        argv,
        repo_root,
        &["metadata", "--no-deps", "--format-version", "1"],
    )?;
    let Some(names) = metadata_package_names(&metadata.stdout) else {
        return Err(format!(
            "PROBE-GATE FAIL stage=cargo-metadata detail=`{} metadata` 无法解析：{}",
            argv[0],
            first_200(&metadata.stdout, &metadata.stderr)
        ));
    };
    let required = ["veil-core", "veil-ui", "veil"];
    let missing: Vec<&str> = required
        .iter()
        .copied()
        .filter(|name| !names.contains(*name))
        .collect();
    if !missing.is_empty() {
        return Err(format!(
            "PROBE-GATE FAIL stage=cargo-metadata detail=该 cargo 描述的 workspace 缺少 {missing:?}；疑似假 cargo"
        ));
    }

    match which("rustup") {
        Some(rustup) => {
            let rustup_argv = vec![rustup.display().to_string()];
            let resolved = run_tool(&rustup_argv, repo_root, &["which", "rustc"])?;
            let rustc_path = resolved.stdout.trim();
            if resolved.code != 0 || rustc_path.is_empty() {
                return Err(
                    "PROBE-GATE FAIL stage=rustc-unresolved detail=`rustup which rustc` 失败"
                        .to_string(),
                );
            }
            let rustc_argv = vec![rustc_path.to_string()];
            let rustc = run_tool(&rustc_argv, repo_root, &["--version"])?;
            if rustc.code != 0 || !looks_like_version(&rustc.stdout, "rustc") {
                return Err(format!(
                    "PROBE-GATE FAIL stage=rustc-identity detail=rustc 版本不可识别：{}",
                    first_200(&rustc.stdout, &rustc.stderr)
                ));
            }
        }
        None => log("PROBE-GATE WARNING rustup-missing：跳过 rustc 交叉校验（见威胁模型说明）"),
    }
    Ok(())
}

fn run_tool(argv: &[String], cwd: &Path, extra: &[&str]) -> Result<proc::Outcome, String> {
    let mut full = argv.to_vec();
    full.extend(extra.iter().map(|arg| arg.to_string()));
    proc::run(&full, cwd, &[], Duration::from_secs(180)).map_err(|err| match err {
        RunError::NotFound => format!(
            "PROBE-GATE FAIL stage=cargo-missing detail=找不到可执行文件 `{}`；拒绝在无法确认工具来源时继续",
            argv[0]
        ),
        RunError::Io(message) => format!(
            "PROBE-GATE FAIL stage=tool-exec detail=无法执行 `{}`：{message}",
            argv[0]
        ),
    })
}

/// 从 `cargo metadata` 输出里取出包名集合。
fn metadata_package_names(text: &str) -> Option<BTreeSet<String>> {
    let value: Value = serde_json::from_str(text.trim()).ok()?;
    let packages = value.get("packages")?.as_array()?;
    Some(
        packages
            .iter()
            .filter_map(|package| package.get("name").and_then(Value::as_str))
            .map(str::to_string)
            .collect(),
    )
}

/// `cargo 1.99.1` / `rustc 1.99.1 (…)` 形态：等价于 Python 版 `^cargo \d+\.\d+\.\d+`。
fn looks_like_version(text: &str, tool: &str) -> bool {
    let mut parts = text.split_whitespace();
    if parts.next() != Some(tool) {
        return false;
    }
    let Some(version) = parts.next() else {
        return false;
    };
    let bytes = version.as_bytes();
    let mut index = 0usize;
    for part in 0..3 {
        let start = index;
        while index < bytes.len() && bytes[index].is_ascii_digit() {
            index += 1;
        }
        if index == start {
            return false;
        }
        if part < 2 {
            if index >= bytes.len() || bytes[index] != b'.' {
                return false;
            }
            index += 1;
        }
    }
    true
}

/// 取 stdout（为空时退回 stderr）的前 200 个字符，用于错误复述。
fn first_200(primary: &str, secondary: &str) -> String {
    let text = if primary.trim().is_empty() {
        secondary
    } else {
        primary
    };
    text.trim().chars().take(200).collect()
}

/// 最小 `which`：按 PATH 顺序找可执行文件（Windows 兼容 `.exe`）。
fn which(name: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path) {
        if dir.as_os_str().is_empty() {
            continue;
        }
        let direct = dir.join(name);
        if direct.is_file() {
            return Some(direct);
        }
        if cfg!(windows) {
            let with_exe = dir.join(format!("{name}.exe"));
            if with_exe.is_file() {
                return Some(with_exe);
            }
        }
    }
    None
}

fn parse_options(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options {
        tier: "pr".to_string(),
        manifest: None,
        list: false,
        dry_run: false,
        report: None,
    };
    let mut index = 0usize;
    while index < args.len() {
        let arg = args[index].as_str();
        match arg {
            "-h" | "--help" => return Ok(None),
            "--list" => options.list = true,
            "--dry-run" => options.dry_run = true,
            "--tier" | "--manifest" | "--report" => {
                let Some(value) = args.get(index + 1) else {
                    return Err(format!("`{arg}` 需要一个值"));
                };
                match arg {
                    "--tier" => options.tier = value.clone(),
                    "--manifest" => options.manifest = Some(PathBuf::from(value)),
                    _ => options.report = Some(PathBuf::from(value)),
                }
                index += 1;
            }
            other => return Err(format!("未知参数 `{other}`")),
        }
        index += 1;
    }
    Ok(Some(options))
}

fn print_usage() {
    println!("用法：xtask probe --tier <pr|interactive|all> [--manifest PATH] [--list] [--dry-run] [--report PATH]");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn report_is_utf8_without_bom_and_uses_lf() {
        let path = std::env::temp_dir().join("veil-xtask-report-test.json");
        let value = json!({"verdict": "PASS", "note": "中文证据"});
        write_report(&path, &value).expect("写入临时报告");

        let bytes = std::fs::read(&path).expect("读取临时报告");
        assert!(bytes.starts_with(b"{"), "报告不得带 UTF-8 BOM");
        assert!(!bytes.contains(&b'\r'), "报告必须使用 LF 换行");
        assert!(bytes.ends_with(b"\n"), "报告应以换行结尾");
        let text = String::from_utf8(bytes).expect("报告必须是合法 UTF-8");
        assert!(text.contains("中文证据"));
        std::fs::remove_file(&path).expect("清理临时报告");
    }

    #[test]
    fn harness_patterns_match_test_output() {
        let output = "running 1 test\ntest result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 3 filtered out";
        assert_eq!(test_result_regex().captures_iter(output).count(), 1);
        assert!(skip_line_regex().is_match("SKIP: 缺字体\n"));
        assert!(!skip_line_regex().is_match("ok\n"));
    }

    #[test]
    fn libtest_prefix_is_stripped_before_probe_match() {
        // 真实形态：`--nocapture` 下 PROBE 行接在 `test <name> ... ` 之后。
        let raw = "running 1 test\ntest tests::pathological_eval_child ... PROBE name=pathological_eval metric=answer\nok\n";
        let normalized = strip_libtest_prefixes(raw);
        assert!(RegexBuilder::new(r"^PROBE name=pathological_eval ")
            .multi_line(true)
            .build()
            .expect("测试正则可编译")
            .is_match(&normalized));
        assert!(normalized.contains("PROBE name=pathological_eval metric=answer"));
        // 只剥 libtest 前缀，不误伤测试自身行。
        assert_eq!(
            strip_libtest_prefixes("plain line\n"),
            "plain line\n",
            "非 libtest 前缀行必须原样保留"
        );
    }

    #[test]
    fn tail_chars_keeps_last_characters() {
        let text: String = (0..OUTPUT_TAIL_CHARS + 10)
            .map(|_| '中')
            .collect::<String>();
        assert_eq!(tail_chars(&text).chars().count(), OUTPUT_TAIL_CHARS);
        assert_eq!(tail_chars("短"), "短");
    }

    #[test]
    fn shell_quote_quotes_paths_with_spaces() {
        assert_eq!(
            shell_join(&["cargo".to_string(), "test".to_string()]),
            "cargo test"
        );
        assert_eq!(
            shell_join(&["C:\\Program Files\\cargo.exe".to_string()]),
            "'C:\\Program Files\\cargo.exe'"
        );
    }
}
