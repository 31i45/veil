//! `xtask digest`：审计 / 重建 `docs/qa/adjacency-digest.txt`（摘要表）。
//!
//! 三档模式（与旧 `tools/verify/rebuild_digest.py` 一一对应）：
//! - 默认：只读审计（CI 可跑）。有过期行即 exit 1，绝不写盘。
//! - `--apply-goldens --approval <工单号>`：只用全文金样重算「有金样」的行，
//!   其余行仍只能由 Rust 渲染器生成，结尾报 `PARTIAL`，不许当已重建。
//! - `--run --approval <工单号> [--dry-run]`：同一套守卫 + `cargo test … syntax_matrix`
//!   让测试侧（`UPDATE_GOLDEN=1`）全量重写摘要。
//!
//! 守卫：`--apply-goldens` / `--run` 都拒绝在 CI 中执行，且必须给审批号；
//! `--run` 还要求「真的跑到了用例」——0 个用例（非 Windows 主机上 `syntax_matrix`
//! 被 `#![cfg(windows)]` 掉）一律 `VERDICT=FAIL reason=zero-tests`，绝不把空跑当已重建。

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::OnceLock;
use std::time::Duration;

use regex::Regex;

use crate::manifest;
use crate::proc::{self, RunError};
use crate::sha256;

const DIGEST_RELPATH: &str = "docs/qa/adjacency-digest.txt";
const GOLDEN_RELDIR: &str = "docs/qa/golden/html";

/// 生成器命令（与旧 Python/ps1 版逐字一致，不加多余参数）。
const CARGO_ARGS: [&str; 8] = [
    "test",
    "-p",
    "veil",
    "--locked",
    "--test",
    "syntax_matrix",
    "--",
    "--nocapture",
];

/// 全量重建可能要跑完整个相邻用例矩阵，给足时间（超时按失败处理）。
const RUN_TIMEOUT: Duration = Duration::from_secs(6 * 60 * 60);

#[derive(Default)]
struct Options {
    apply_goldens: bool,
    run: bool,
    approval: Option<String>,
    dry_run: bool,
}

pub fn run(args: &[String]) -> i32 {
    let options = match parse_options(args) {
        Ok(Some(options)) => options,
        Ok(None) => {
            println!(
                "用法：xtask digest [--apply-goldens] [--run --approval <工单号>] [--dry-run]"
            );
            return 0;
        }
        Err(message) => {
            eprintln!("REBUILD-DIGEST REFUSED reason=args {message}");
            return 2;
        }
    };

    let root = manifest::repo_root();

    if options.apply_goldens {
        if let Some(code) = refuse_in_ci("apply-goldens") {
            return code;
        }
        return match require_approval(options.approval.as_deref(), "apply-goldens") {
            Ok(approval) => apply_goldens(&root, &approval),
            Err(code) => code,
        };
    }
    if options.run {
        if let Some(code) = refuse_in_ci("run") {
            return code;
        }
        return match require_approval(options.approval.as_deref(), "run") {
            Ok(approval) => run_cargo(&root, &approval, options.dry_run),
            Err(code) => code,
        };
    }
    audit(&root)
}

fn parse_options(args: &[String]) -> Result<Option<Options>, String> {
    let mut options = Options::default();
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "-h" | "--help" => return Ok(None),
            "--apply-goldens" => options.apply_goldens = true,
            "--run" => options.run = true,
            "--dry-run" => options.dry_run = true,
            "--approval" => {
                let Some(value) = args.get(index + 1) else {
                    return Err("`--approval` 需要一个值".to_string());
                };
                options.approval = Some(value.clone());
                index += 1;
            }
            other => return Err(format!("未知参数 `{other}`")),
        }
        index += 1;
    }
    if options.apply_goldens && options.run {
        return Err("`--apply-goldens` 与 `--run` 互斥".to_string());
    }
    Ok(Some(options))
}

/// 只读审计：打印计数、过期行与建议；有过期行 exit 1。
fn audit(root: &Path) -> i32 {
    let digest_path = root.join(DIGEST_RELPATH);
    let entries = match read_digest(&digest_path) {
        Ok(entries) => entries,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let goldens = match golden_hashes(&root.join(GOLDEN_RELDIR)) {
        Ok(goldens) => goldens,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let backed: Vec<&String> = entries
        .keys()
        .filter(|id| goldens.contains_key(*id))
        .collect();
    let stale: Vec<&String> = backed
        .iter()
        .copied()
        .filter(|id| entries[*id] != goldens[*id])
        .collect();
    let not_in_digest = goldens
        .keys()
        .filter(|id| !entries.contains_key(*id))
        .count();
    let runtime_only = entries.len() - backed.len();

    println!(
        "DIGEST-AUDIT 行数={} 有金样={} 一致={} 过期={} 只能由 Rust 重建={}",
        entries.len(),
        backed.len(),
        backed.len() - stale.len(),
        stale.len(),
        runtime_only
    );
    println!(
        "  - 金样总数={}；其中不在摘要表={not_in_digest}（非相邻组成员，本就不进摘要，正常）",
        goldens.len()
    );
    for id in stale.iter().take(8) {
        println!(
            "  STALE {id} digest={} golden={}",
            short(&entries[*id]),
            short(&goldens[*id])
        );
    }
    if stale.len() > 8 {
        println!("  …… 另 {} 行过期", stale.len() - 8);
    }
    if !stale.is_empty() {
        println!(
            "  建议：`--apply-goldens --approval <工单号>` 先修有金样的行，\
             其余 `--run --approval <工单号>` 用 Rust 渲染器补齐。"
        );
        // 审计结论显式打 VERDICT：STALE 必须 exit 1，不得被读成「已重建」。
        println!("DIGEST-AUDIT VERDICT=STALE");
        return 1;
    }
    println!("DIGEST-AUDIT VERDICT=PASS");
    0
}

/// 只用全文金样重算「有金样」的行；剩余行仍待 `--run`。
fn apply_goldens(root: &Path, approval: &str) -> i32 {
    let digest_path = root.join(DIGEST_RELPATH);
    let mut entries = match read_digest(&digest_path) {
        Ok(entries) => entries,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };
    let goldens = match golden_hashes(&root.join(GOLDEN_RELDIR)) {
        Ok(goldens) => goldens,
        Err(message) => {
            eprintln!("{message}");
            return 1;
        }
    };

    let mut updated = 0usize;
    for (id, hash) in entries.iter_mut() {
        if let Some(golden) = goldens.get(id) {
            if golden != hash {
                *hash = golden.clone();
                updated += 1;
            }
        }
    }
    let leftover = entries.len()
        - entries
            .keys()
            .filter(|id| goldens.contains_key(*id))
            .count();

    if updated == 0 {
        println!("DIGEST-APPLY-GOLDENS approval={approval} VERDICT=NOOP（有金样的行已一致）");
    } else {
        // 与 `syntax_matrix::write_digest` 同格式：按 CASE id 升序，`<id> <hash>\n`（LF）。
        let body: String = entries
            .iter()
            .map(|(id, hash)| format!("{id} {hash}\n"))
            .collect();
        if let Err(err) = std::fs::write(&digest_path, body.as_bytes()) {
            eprintln!(
                "摘要写入失败（{}）：{err}",
                manifest::display_path(&digest_path)
            );
            return 1;
        }
        println!(
            "DIGEST-APPLY-GOLDENS approval={approval} updated={updated} lines={}",
            entries.len()
        );
        match std::fs::read(&digest_path) {
            Ok(bytes) => println!("  after={}", sha256::hex_digest(&bytes)),
            Err(err) => eprintln!("写入后校验失败（摘要不可读）：{err}"),
        }
    }
    println!(
        "DIGEST-APPLY-GOLDENS VERDICT=PARTIAL leftover_runtime_only={leftover}\
         （这些行没有全文金样，只能 `--run`；不要把 PARTIAL 当已重建）"
    );
    0
}

/// 用测试侧生成器全量重建（与 ps1 等价），并核对「真的跑了用例」。
fn run_cargo(root: &Path, approval: &str, dry_run: bool) -> i32 {
    let digest_path = root.join(DIGEST_RELPATH);
    let before = std::fs::read(&digest_path)
        .map(|bytes| sha256::hex_digest(&bytes))
        .unwrap_or_else(|_| "<missing>".to_string());
    println!("REBUILD-DIGEST approval={approval} digest={DIGEST_RELPATH} before={before}");
    println!(
        "  将执行：cargo {}（VEIL_QA_APPROVAL + UPDATE_GOLDEN=1）",
        CARGO_ARGS.join(" ")
    );
    println!("  注意：该次运行结果不得作为门禁证据；请在提交说明中引用审批号。");
    if dry_run {
        println!("REBUILD-DIGEST DRY_RUN=1（未执行）");
        return 0;
    }

    let argv: Vec<String> = std::iter::once("cargo".to_string())
        .chain(CARGO_ARGS.iter().map(|arg| arg.to_string()))
        .collect();
    let envs = [
        ("VEIL_QA_APPROVAL".to_string(), approval.to_string()),
        ("UPDATE_GOLDEN".to_string(), "1".to_string()),
    ];
    let outcome = match proc::run(&argv, root, &envs, RUN_TIMEOUT) {
        Ok(outcome) => outcome,
        Err(RunError::NotFound) => {
            println!("REBUILD-DIGEST FAIL reason=cargo-not-found");
            println!(
                "  需要 Rust 工具链（rustc + 可用的 C 链接器）；\
                 无工具链时只能用默认审计 / --apply-goldens。"
            );
            return 1;
        }
        Err(RunError::Io(message)) => {
            println!("REBUILD-DIGEST FAIL reason=cargo-not-found detail={message}");
            return 1;
        }
    };
    // 子进程输出集中回放：判定只依赖输出内容与退出码，不依赖是否实时转发。
    print!("{}", outcome.combined());
    let tests_ran = count_tests(&outcome.combined());

    if outcome.code != 0 || outcome.timed_out {
        println!(
            "REBUILD-DIGEST FAIL reason=generator-failed exit={} tests={tests_ran}",
            outcome.code
        );
        return clamp_exit(outcome.code);
    }
    // 0 个用例 = 生成器根本没跑（典型原因：syntax_matrix 是 windows-only，
    // 在非 Windows 主机上被 cfg 掉）。退出码 0 不能当作「已重建」。
    if tests_ran == 0 {
        println!("REBUILD-DIGEST FAIL reason=zero-tests");
        println!(
            "  syntax_matrix 执行了 0 个用例，摘要不可能被重写：\
             该测试文件是 `#![cfg(windows)]`，非 Windows 主机只能跑空二进制。"
        );
        println!("  请改用 Windows 主机（或能跑该 target 的环境），不要用本次结果声明已重建。");
        return 1;
    }
    if !digest_path.is_file() {
        println!("REBUILD-DIGEST FAIL reason=digest-not-written");
        return 1;
    }
    let after = match std::fs::read(&digest_path) {
        Ok(bytes) => sha256::hex_digest(&bytes),
        Err(err) => {
            println!("REBUILD-DIGEST FAIL reason=digest-unreadable detail={err}");
            return 1;
        }
    };
    let lines = std::fs::read_to_string(&digest_path)
        .map(|text| text.lines().count())
        .unwrap_or(0);
    println!("REBUILD-DIGEST after={after} lines={lines} tests={tests_ran}");
    println!("  人工审查：git diff --stat -- {DIGEST_RELPATH}");
    print_git_diff(root);
    if after == before {
        // 用例真跑了但摘要一字未变：多半本就最新。不算失败，但也**不许**报 REBUILT。
        println!("REBUILD-DIGEST VERDICT=UNCHANGED（摘要未变；请人工确认本应无变化）");
        return 0;
    }
    println!("REBUILD-DIGEST VERDICT=REBUILT（需人工 review 后提交）");
    0
}

/// 打印 `git diff --stat`（best-effort：没有 git 时不影响判定）。
fn print_git_diff(root: &Path) {
    let argv: Vec<String> = ["git", "--no-pager", "diff", "--stat", "--", DIGEST_RELPATH]
        .iter()
        .map(|arg| arg.to_string())
        .collect();
    if let Ok(outcome) = proc::run(&argv, root, &[], Duration::from_secs(120)) {
        print!("{}", outcome.combined());
    }
}

fn refuse_in_ci(mode: &str) -> Option<i32> {
    let in_ci = std::env::var_os("CI")
        .map(|value| !value.is_empty())
        .unwrap_or(false);
    if !in_ci {
        return None;
    }
    println!("REBUILD-DIGEST REFUSED reason=ci-environment mode={mode}");
    println!("  摘要重建不得在 CI 中执行：那等于让门禁生成自己的判据。");
    Some(2)
}

fn require_approval(approval: Option<&str>, mode: &str) -> Result<String, i32> {
    match approval.map(str::trim) {
        Some(value) if !value.is_empty() => Ok(value.to_string()),
        _ => {
            println!("REBUILD-DIGEST REFUSED reason=approval-empty mode={mode}");
            Err(2)
        }
    }
}

/// 按 `syntax_matrix::digest_expected` 的同口径解析：`<id> <sha256>`，空行忽略。
fn read_digest(path: &Path) -> Result<BTreeMap<String, String>, String> {
    let text = std::fs::read_to_string(path).map_err(|err| {
        format!(
            "摘要文件不可读（{}）：{err}；缺失不得跳过比对",
            manifest::display_path(path)
        )
    })?;
    let mut entries: BTreeMap<String, String> = BTreeMap::new();
    for (index, line) in text.lines().enumerate() {
        let mut parts = line.split_whitespace();
        let Some(id) = parts.next() else {
            continue;
        };
        let Some(hash) = parts.next() else {
            return Err(format!(
                "摘要行格式不合法（{}:{}）：`{line}` 缺少 SHA-256",
                manifest::display_path(path),
                index + 1
            ));
        };
        entries.insert(id.to_string(), hash.to_string());
    }
    if entries.is_empty() {
        return Err(format!(
            "摘要文件解析后为空（{}）：空文件等于没有比对基准",
            manifest::display_path(path)
        ));
    }
    Ok(entries)
}

/// 每份全文金样的 SHA-256（= 该用例整篇 HTML 的哈希）。
fn golden_hashes(dir: &Path) -> Result<BTreeMap<String, String>, String> {
    let entries = std::fs::read_dir(dir)
        .map_err(|err| format!("金样目录不可读（{}）：{err}", manifest::display_path(dir)))?;
    let mut hashes: BTreeMap<String, String> = BTreeMap::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|ext| ext.to_str()) != Some("html") {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        let bytes = std::fs::read(&path)
            .map_err(|err| format!("金样不可读（{}）：{err}", manifest::display_path(&path)))?;
        hashes.insert(stem.to_string(), sha256::hex_digest(&bytes));
    }
    Ok(hashes)
}

/// 数出 libtest 实际执行的用例数（`running N tests` 优先，兜底用 `N passed`）。
fn count_tests(output: &str) -> u64 {
    fn count_regex() -> &'static Regex {
        static COMPILED: OnceLock<Regex> = OnceLock::new();
        COMPILED.get_or_init(|| {
            Regex::new(r"(?m)^running (\d+) tests?$").expect("内置 running 正则必须可编译")
        })
    }
    fn passed_regex() -> &'static Regex {
        static COMPILED: OnceLock<Regex> = OnceLock::new();
        COMPILED.get_or_init(|| {
            Regex::new(r"(?m)^test result: .*?(\d+) passed").expect("内置 passed 正则必须可编译")
        })
    }
    let sum = |regex: &Regex| -> u64 {
        regex
            .captures_iter(output)
            .map(|captures| {
                captures
                    .get(1)
                    .and_then(|value| value.as_str().parse::<u64>().ok())
                    .unwrap_or(0)
            })
            .sum()
    };
    let ran = sum(count_regex());
    if ran > 0 {
        return ran;
    }
    sum(passed_regex())
}

fn short(hash: &str) -> String {
    hash.chars().take(16).collect()
}

/// 把子进程退出码收敛到 shell 可表达的 1..=255。
fn clamp_exit(code: i32) -> i32 {
    if code <= 0 {
        1
    } else {
        code.min(255)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("veil-xtask-digest-{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("创建临时目录");
        dir
    }

    #[test]
    fn read_digest_parses_entries_and_skips_blank_lines() {
        let dir = temp_dir("parse");
        let path = dir.join("adjacency-digest.txt");
        std::fs::write(&path, "CASE-A 11\n\nCASE-B 22\n").expect("写临时摘要");

        let entries = read_digest(&path).expect("摘要应可解析");
        assert_eq!(entries.len(), 2);
        assert_eq!(entries.get("CASE-B").map(String::as_str), Some("22"));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn read_digest_rejects_missing_hash_and_empty_file() {
        let dir = temp_dir("reject");
        let missing_hash = dir.join("bad.txt");
        std::fs::write(&missing_hash, "CASE-A\n").expect("写临时摘要");
        assert!(read_digest(&missing_hash).is_err(), "缺 SHA-256 必须报错");

        let empty = dir.join("empty.txt");
        std::fs::write(&empty, "\n\n").expect("写空摘要");
        assert!(read_digest(&empty).is_err(), "空文件等于没有比对基准");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn count_tests_reads_libtest_lines() {
        assert_eq!(
            count_tests("running 3 tests\ntest result: ok. 3 passed\n"),
            3
        );
        // 没有 `running` 行时退回 `N passed`。
        assert_eq!(count_tests("test result: ok. 2 passed; 0 failed\n"), 2);
        // 空跑：必须为 0，供 `zero-tests` 判负。
        assert_eq!(
            count_tests("running 0 tests\ntest result: ok. 0 passed\n"),
            0
        );
    }

    #[test]
    fn short_keeps_first_16_chars() {
        assert_eq!(short("0123456789abcdef0123"), "0123456789abcdef");
    }
}
