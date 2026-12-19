//! `xtask env-guard`：逃逸变量守卫（`UPDATE_GOLDEN` / `QA_ALLOW_FAIL` / `VEIL_CARGO`）。
//!
//! 这三个变量能让「金样被自动改写」「断言失败不 panic」「整条探针门禁换成任意可执行文件」，
//! 是门禁里最危险的假绿开关。规则刻意做成不可绕过：
//! - **CI 中无条件失败**：只要存在即 FAIL，审批字符串也不能豁免。
//! - **本地必须显式审批**：必须同时给 `VEIL_QA_APPROVAL=<工单号或说明>`（≥6 字符），否则 FAIL。
//!   审批字符串会原样打印进日志与证据，便于事后追责。
//! - Rust 测试侧有同样的守卫，所以「跳过本命令」并不能绕过。

use std::collections::BTreeSet;

/// 能「改写门禁结论」的开关。新增同类开关必须先登记到这里。
const ESCAPE_HATCHES: [&str; 3] = ["UPDATE_GOLDEN", "QA_ALLOW_FAIL", "VEIL_CARGO"];

const APPROVAL_VAR: &str = "VEIL_QA_APPROVAL";
const MIN_APPROVAL_LEN: usize = 6;

/// 已知的 `VEIL_*` 运行参数（仅用于提示；未知项只警告，避免把正常调试参数误判成逃逸）。
const KNOWN_VEIL_VARS: [&str; 19] = [
    "VEIL_QA_APPROVAL",
    "VEIL_PATHOLOGICAL_EVAL",
    "VEIL_PATHOLOGICAL_OOM",
    "VEIL_MINDMAP_DUMP",
    "VEIL_RESIDUAL_DUMP",
    "VEIL_TYPOGRAPHY_CAPTURE",
    "VEIL_TYPOGRAPHY_CORPUS",
    "VEIL_MERMAID_EVIDENCE_DIR",
    "VEIL_PERF_PROBE",
    "VEIL_PERF_TRACE",
    "VEIL_UI_LANG",
    "VEIL_HOME",
    "VEIL_SOURCE_PLAIN",
    "VEIL_BREAK_PROBE",
    "VEIL_COMMIT_OVERRIDE",
    "VEIL_SIGNING_CERTIFICATE_BASE64",
    "VEIL_SIGNING_CERTIFICATE_PASSWORD",
    "VEIL_SIGNING_TIMESTAMP_URL",
    "VEIL_INTERACTIVE_READY",
];

/// CI 环境探测：任一变量存在且非空即视为 CI。
const CI_MARKERS: [&str; 4] = ["GITHUB_ACTIONS", "CI", "TF_BUILD", "BUILD_BUILDID"];

pub fn run(args: &[String]) -> i32 {
    let mut force_ci = false;
    let mut force_local = false;
    for arg in args {
        match arg.as_str() {
            "--ci" => force_ci = true,
            "--local" => force_local = true,
            "-h" | "--help" => {
                println!("用法：xtask env-guard [--ci|--local]");
                return 0;
            }
            other => {
                eprintln!("ENV-GUARD FAIL stage=args 未知参数 `{other}`（只允许 --ci / --local）");
                return 2;
            }
        }
    }
    if force_ci && force_local {
        eprintln!("ENV-GUARD FAIL stage=args --ci 与 --local 互斥");
        return 2;
    }

    let ci = if force_ci {
        true
    } else if force_local {
        false
    } else {
        is_ci_environment()
    };

    let approval = std::env::var_os(APPROVAL_VAR)
        .map(|value| value.to_string_lossy().trim().to_string())
        .unwrap_or_default();
    let present: Vec<&str> = ESCAPE_HATCHES
        .iter()
        .copied()
        .filter(|name| std::env::var_os(name).is_some())
        .collect();

    println!(
        "ENV-GUARD mode={} escape_hatches={}",
        if ci { "ci" } else { "local" },
        if present.is_empty() {
            "none".to_string()
        } else {
            present.join(",")
        }
    );

    let mut failures: Vec<String> = Vec::new();
    if !present.is_empty() {
        if ci {
            failures.push(format!(
                "CI 环境检测到逃逸变量 {}：这三个变量只能在本地显式取证时使用，CI 中无条件失败。 请从 job env / repository variable / 调用命令行中移除。",
                present.join(", ")
            ));
        } else if approval.chars().count() < MIN_APPROVAL_LEN {
            failures.push(format!(
                "本地检测到逃逸变量 {}：必须同时设置 {APPROVAL_VAR}=<工单号或说明>（≥{MIN_APPROVAL_LEN} 字符），并在提交说明中引用该审批。",
                present.join(", ")
            ));
        } else {
            println!("ENV-GUARD approval={approval}（已记录，将写入证据）");
        }
    }

    let unknown: Vec<String> = std::env::vars_os()
        .map(|(name, _)| name.to_string_lossy().into_owned())
        .filter(|name| name.starts_with("VEIL_") && !KNOWN_VEIL_VARS.contains(&name.as_str()))
        .collect::<BTreeSet<String>>()
        .into_iter()
        .collect();
    if !unknown.is_empty() {
        println!("ENV-GUARD warn=unknown-veil-vars {}", unknown.join(","));
    }

    if !failures.is_empty() {
        for failure in &failures {
            println!("ENV-GUARD FAIL {failure}");
        }
        println!("ENV-GUARD VERDICT=FAIL");
        return 1;
    }

    println!("ENV-GUARD VERDICT=PASS");
    0
}

fn is_ci_environment() -> bool {
    CI_MARKERS.iter().any(|name| {
        std::env::var_os(name)
            .map(|value| !value.is_empty())
            .unwrap_or(false)
    })
}
