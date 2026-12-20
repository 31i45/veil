# 当前事实与证据状态

> 最后核对：2026-12-20 · 对应源码：`main` @ `b50ae12`（workspace `version = "3.1.6"`）
>
> 本页只记录当前可核对事实。历史数字、日期化报告与旧版本 CHANGELOG 条目不是本页的替代来源。

## 版本

- 当前源码版本：`3.1.6`（`Cargo.toml` 的 `[workspace.package] version`，四个 workspace crate 共用）。
- 唯一发行产物：单文件 `veil.exe`；可选 per-user 安装器 `veil-setup-<version>.exe`。
- 发布通道：Windows-only；Linux/macOS 不在当前版本范围，P2 之后再评估，不作永久放弃承诺。

## 测试口径

- 当前验收基线（2026-12-20 本机 Windows，debug profile，串行）：

  ```text
  cargo test --workspace --locked -- --test-threads=1
  2497 passed / 0 failed / 28 ignored
  29 个测试结果组（含 doc-tests）
  ```

  上述是**门禁工具 Rust 化（xtask）落地前**的基线。xtask 迁移后新增 14 个单元测试、
  移除 1 个 `unimplemented!()` 占位 ignored 测试，新计数以 CI run 为准并在发布后回填。
  发布链在托管 Windows runner 上另跑一次 `--release` 串行测试。

- `cargo clippy --workspace --all-targets --locked -- -D warnings`：0 warnings（2026-12-20 本机）。
- `cargo fmt --all -- --check`：通过（2026-12-20 本机）。
- `cargo deny check`：advisories / bans / licenses / sources 全部 ok（2026-12-20 本机）。
- **已关闭的历史缺陷**：R23 记录的 D-1（Linux 打印变体未按 target 门控）、D-2（`write_with_newline`）、
  D-3（`syntax_matrix` 公式夹具未注入渲染器）已在后续提交修复；v3.1.6 复核中 `clippy -D warnings`、
  `fmt --check` 与全量测试均通过，不再沿用 R23 的失败结论。
- **待对账**：仓库内曾出现 `2404` / `2414` 的候选计数，未用于本页；如需引用请先用 `cargo test --list` 逐项对账。

## 证据状态

状态词表定义见 [`README.md`](README.md#状态词表)。

| ID | 事实 | 状态 | 证据 |
|---|---|---|---|
| D6-02 | 系统 DPI 100 / 125 / 150 / 200 四档首帧 | `PASS` | `docs/qa/evidence/assisted-2026-11-27/dpi.jsonl`（四行 `status=PASS`）与 `dpi-{100,125,150,200}.png` |
| D6-03 | 真机微软拼音六步（preedit / 上屏 / 选词 / 行首行尾表格 / Esc / 失焦回焦） | `ATTESTED` | `docs/qa/evidence/assisted-2026-11-27/ime-result.md` 与 `ime-*.png`；人工协同执行，未生成机器可重放 JSONL |
| D6-03-WUBI | 微软五笔 | `NOT_RUN` | 测试机未安装该输入法（`ime-result.md` 第 7 行） |
| D6-07 | 副屏与实体打印机 | `NOT_RUN` | 无设备；Print-to-PDF 已覆盖分页模型，不等于实体打印 |
| SIGNING | 生产可信签名 | `NOT_RUN` | v3.1.6 为 `UNSIGNED`：发布流水线未配置证书时在 `release-record.json` 记录 `artifact_class=unsigned`，产物保持规范命名，发布说明与文档明示未签名；配置证书后同一流水线改为 Authenticode + RFC3161 并在发布前验签。未签名是显式状态，不是静默降级 |
| SMARTSCREEN | 真实 SmartScreen 行为 | `NOT_RUN` | 无跨机签名产物可验证 |
| ACTIONS | 远端 GitHub Actions 发布链 | `PASS` | v3.1.6 tag run `50571536651` 成功并发布四件资产（UNSIGNED，已下载复核 SHA-256）；v3.1.5 run `49245120083` 同样 PASS |
| NETCAP | 真实网络抓包归因 | `ATTESTED` | `PRIVACY.md` 记录范围受限的本机抓包；不代表全场景零出站 |

历史文档中的 D6-02 / D6-03 若出现 `PARTIAL` 或 `NOT RUN`，属于未回填的旧口径，以本表为准。

## 发布资产（v3.1.6）

| 项 | 值 | 来源 |
|---|---|---|
| Release `veil.exe` | 14,582,272 B（13.91 MiB） | Release 资产与 `veil.exe.sha256` |
| Release SHA-256 | `50e87776c0b6e5a83761e45e64b5d55ce4c2e1c60bd8e7d691bb604d593f17ef` | 同上（2026-12-20 下载复核一致） |
| `veil-setup-3.1.6.exe` | 6,983,371 B；SHA-256 `4669d55ae44d30100e86de2eb03ac6b39b3642da8cc3aff5caad12a1290dfbda` | Release 资产与其 sidecar（复核一致） |

发布 run：`50571536651`（单 Windows job，UNSIGNED，四件资产齐全）。

本机与 CI 构建存在环境差异；对外以 Release 资产及其 sidecar 为准。

## 发布资产（v3.1.5，历史）

| 项 | 值 | 来源 |
|---|---|---|
| Release `veil.exe` | 14,280,192 B（13.62 MiB） | Release 资产与 `veil.exe.sha256` |
| Release SHA-256 | `d4e3a370f9a0d387018922d56f3433858fee7a3377a254e7cee1ea89d611826a` | 同上 |
| 本机构建 `veil.exe` | 14,260,224 B（约 13.60 MiB） | `docs/qa/release-facts-2026-11-27.md` |

历史构建与 v3.1.6 不可混用。

## 机器可读事实块

`crates/veil/tests/docs_policy.rs` 读取下表并与 `Cargo.toml`、`crates/veil/Cargo.toml`、
`deny.toml` 及 README 交叉校验。修改时必须同步更新测试期望。

<!-- facts:begin -->
| key | value |
|---|---|
| version | 3.1.6 |
| normal_external_deps | 10 |
| advisory_exceptions | 1 |
| tests_passed | 2497 |
| tests_failed | 0 |
| tests_ignored | 28 |
| dpi_d6_02 | PASS |
| ime_d6_03 | ATTESTED |
| ime_wubi | NOT_RUN |
| d6_07 | NOT_RUN |
| production_signing | NOT_RUN |
| real_smartscreen | NOT_RUN |
| remote_github_actions | PASS |
<!-- facts:end -->
