# Probe gate 结果（2026-11-29）

> 本文件由 `tools/verify/probe-gate.ps1` 自动生成，重复运行整体覆盖。
> 判定在探针内部完成（测试内断言回归上限/结构不变量）；本脚本只运行与归档。

- 时间：2026-11-29 08:17:56 +08:00
- 机器：Intel(R) Core(TM) i9-14900HX / Microsoft Windows 11 企业版 10.0.26300
- 工具链：rustc 1.99.1 (58cf8f9c3 2026-10-13)
- 结果：**FAIL**（cargo exit 101）
- 构建耗时：2.3 s
- 运行耗时：2.4 s
- 串行执行：`RUST_TEST_THREADS=1`（避免性能探针互相抢 CPU）
- 失败用例总数（解析 `test result:` 行）：1

## 命令

```text
cargo test --workspace --release --no-run
cargo test --workspace --release -- --ignored --nocapture
```

## 探针结果行

- `test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 288 filtered out; finished in 0.00s`

## 输出尾部（最后 120 行）

```text
[1m[92m    Finished[0m ]8;;https://doc.rust-lang.org/cargo/reference/profiles.html#default-profiles\`release` profile [optimized]]8;;\ target(s) in 1.98s
[1m[92m     Running[0m unittests src\lib.rs (target\release\deps\veil-b8e36baeb526b0ae.exe)

running 1 test

thread 'platform::pdf_layout::tests::layout::generate_wave4_sample_pdf' (23800) panicked at crates\veil\src\platform\pdf_layout\tests\layout.rs:276:66:
样例 Markdown: Os { code: 3, kind: NotFound, message: "系统找不到指定的路径。" }
test platform::pdf_layout::tests::layout::generate_wave4_sample_pdf ... FAILED

failures:

failures:
    platform::pdf_layout::tests::layout::generate_wave4_sample_pdf

test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 288 filtered out; finished in 0.00s

note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace
[1m[91merror[0m: test failed, to rerun pass `-p veil --lib`
```