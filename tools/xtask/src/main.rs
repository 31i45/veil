//! Veil 的 CI 门禁工具（xtask）。
//!
//! 取代已删除的 `tools/verify/{env_guard,probe_gate,qa_manifest}.py`：门禁不再依赖
//! Python 解释器，也不会因 Windows 控制台代码页（cp1252）打印中文而抛 `UnicodeEncodeError`
//! 变红——Rust 标准库在 Windows 上直接写 UTF-16 控制台，输出编码与代码页无关。
//!
//! 子命令：
//! - `xtask env-guard [--ci|--local]`：逃逸变量守卫。
//! - `xtask probe --tier <pr|interactive|all> [--manifest PATH] [--list] [--dry-run] [--report PATH]`：
//!   清单驱动的 ignored 探针门禁。
//!
//! 退出码：0 PASS / 1 FAIL / 2 清单或工具错误 / 3 NOT_RUN。

mod digest;
mod env_guard;
mod manifest;
mod probe;
mod proc;
mod sha256;

use std::process::ExitCode;

/// 门禁日志：一行一段，前缀保持 `ENV-GUARD` / `PROBE-GATE` / `PROBE ` / `REBUILD-DIGEST`，
/// 便于既有文档与 CI 日志按 grep 复核。
pub fn log(message: &str) {
    println!("{message}");
}

const USAGE: &str = "\
用法：
  xtask env-guard [--ci|--local]
  xtask probe --tier <pr|interactive|all> [--manifest PATH] [--list] [--dry-run] [--report PATH]
  xtask digest [--apply-goldens] [--run --approval <工单号>] [--dry-run]";

fn main() -> ExitCode {
    // 参数按 UTF-8 宽松解码：路径含非 UTF-8 字节时也不 panic。
    let args: Vec<String> = std::env::args_os()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();

    let code: u8 = match args.first().map(String::as_str) {
        Some("env-guard") => env_guard::run(&args[1..]) as u8,
        Some("probe") => probe::run(&args[1..]) as u8,
        Some("digest") => digest::run(&args[1..]) as u8,
        Some("-h") | Some("--help") => {
            println!("{USAGE}");
            0
        }
        Some(other) => {
            eprintln!("未知子命令 `{other}`");
            println!("{USAGE}");
            2
        }
        None => {
            println!("{USAGE}");
            2
        }
    };
    ExitCode::from(code)
}
