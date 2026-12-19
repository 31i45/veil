# 当前事实与证据状态

> 最后核对：2026-12-19 · 对应源码：`main` @ `398b89b`（workspace `version = "3.1.5-rc.1"`）
>
> 本页只记录当前可核对事实。历史数字、日期化报告与旧版本 CHANGELOG 条目不是本页的替代来源。

## 版本

- 当前源码版本：`3.1.5-rc.1`（`Cargo.toml` 的 `[workspace.package] version`，四个 workspace crate 共用）。
- 唯一发行产物：单文件 `veil.exe`；可选 per-user 安装器 `veil-setup-<version>.exe`。
- 发布通道：Windows-only；Linux/macOS 不在当前版本范围，P2 之后再评估，不作永久放弃承诺。

## 测试口径

- 当前验收基线（2026-12-14 本机串行）：

  ```text
  cargo test --workspace -- --test-threads=1
  2391 passed / 0 failed / 23 ignored
  26 个测试结果组（含 doc-tests）
  ```

- `cargo clippy --workspace --all-targets -- -D warnings`：0 warnings。
- `cargo fmt --all -- --check`：通过。
- **待对账**：仓库内曾出现 `2404` / `2414` 的候选计数，尚未用 `cargo test --list` 完成逐项对账，
  不作为事实引用。对账完成后先更新本页，再更新 README 与发布事实。
- **R23 本机 Windows 运行（2026-12-19）**：`veil-core --lib` 393 passed / 0 failed；`veil-ui --lib`
  1554 passed / 0 failed / 15 ignored；`cargo fmt --check` 通过；`clippy -D warnings` **失败**（2 项，见
  `docs/qa/evidence/windows-2026-12-19/02-windows-build-test.txt` D-1/D-2）；`cargo test --workspace`
  因 `-p veil --test syntax_matrix` 失败中断（D-3），**未产出可信聚合数**，故上表的 2391 仍是
  2026-12-14 基线，不是 R23 口径。修复 D-1/D-2/D-3 后再回填本页与 README。
- **R19 信息底座补丁**：`docs_policy` 增加 4 条 40 位哈希解析负向用例；本沙箱无 cargo/rustc，
  未重跑，故上面的 `2391 passed` 仍是 2026-12-14 基线，不是补丁后的计数。重跑后先更新本页。

## 证据状态

状态词表定义见 [`README.md`](README.md#状态词表)。

| ID | 事实 | 状态 | 证据 |
|---|---|---|---|
| D6-02 | 系统 DPI 100 / 125 / 150 / 200 四档首帧 | `PASS` | `docs/qa/evidence/assisted-2026-11-27/dpi.jsonl`（四行 `status=PASS`）与 `dpi-{100,125,150,200}.png` |
| D6-03 | 真机微软拼音六步（preedit / 上屏 / 选词 / 行首行尾表格 / Esc / 失焦回焦） | `ATTESTED` | `docs/qa/evidence/assisted-2026-11-27/ime-result.md` 与 `ime-*.png`；人工协同执行，未生成机器可重放 JSONL |
| D6-03-WUBI | 微软五笔 | `NOT_RUN` | 测试机未安装该输入法（`ime-result.md` 第 7 行） |
| D6-07 | 副屏与实体打印机 | `NOT_RUN` | 无设备；Print-to-PDF 已覆盖分页模型，不等于实体打印 |
| SIGNING | 生产可信签名 | `NOT_RUN` | v3.1.5 为 `UNSIGNED`。fail-closed 由 `release-signing` **同批**提供：合并后无证书构建前 `exit 1`、发布前校验 Authenticode；单独应用 docs patch 时 `release.yml` 仍是旧行为（`UNSIGNED` + `exit 0`），不得当作已生效。`ALLOW_UNSIGNED_BETA` 不是绕过开关：只构建测试用 UNSIGNED-BETA 工件，不发布，最终仍 `exit 1` |
| SMARTSCREEN | 真实 SmartScreen 行为 | `NOT_RUN` | 无跨机签名产物可验证 |
| ACTIONS | 远端 GitHub Actions 发布链 | `PASS` | v3.1.5 tag run `49245120083` 成功并发布四件资产（历史记录见 `docs/qa/release-facts-2026-11-27.md`） |
| NETCAP | 真实网络抓包归因 | `ATTESTED` | `PRIVACY.md` 记录范围受限的本机抓包；不代表全场景零出站 |

历史文档中的 D6-02 / D6-03 若出现 `PARTIAL` 或 `NOT RUN`，属于未回填的旧口径，以本表为准。

## 发布资产（v3.1.5）

| 项 | 值 | 来源 |
|---|---|---|
| Release `veil.exe` | 14,280,192 B（13.62 MiB） | Release 资产与 `veil.exe.sha256` |
| Release SHA-256 | `d4e3a370f9a0d387018922d56f3433858fee7a3377a254e7cee1ea89d611826a` | 同上 |
| 本机构建 `veil.exe` | 14,260,224 B（约 13.60 MiB） | `docs/qa/release-facts-2026-11-27.md` |

本机与 CI 构建存在环境差异；对外以 Release 资产及其 sidecar 为准。

## 机器可读事实块

`crates/veil/tests/docs_policy.rs` 读取下表并与 `Cargo.toml`、`crates/veil/Cargo.toml`、
`deny.toml` 及 README 交叉校验。修改时必须同步更新测试期望。

<!-- facts:begin -->
| key | value |
|---|---|
| version | 3.1.5-rc.1 |
| normal_external_deps | 10 |
| advisory_exceptions | 1 |
| tests_passed | 2391 |
| tests_failed | 0 |
| tests_ignored | 23 |
| dpi_d6_02 | PASS |
| ime_d6_03 | ATTESTED |
| ime_wubi | NOT_RUN |
| d6_07 | NOT_RUN |
| production_signing | NOT_RUN |
| real_smartscreen | NOT_RUN |
| remote_github_actions | PASS |
<!-- facts:end -->
