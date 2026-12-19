# P1 门禁补丁交接说明（`p1/qa-gates`，ST6 第二轮 + ST8 整改后）

> **已被取代（2026-12-20，v3.1.6）**：本文描述的 `release_parity` / `qa_gates_selftest` /
> `qa-interactive` 门禁已随发布链收敛删除，`release.yml` 与 `ci.yml` 已重写。本文保留为
> 历史交接记录，**不得**作为当前门禁或脚本清单的依据；当前事实见 `docs/facts/status.md`
> 与 `.github/workflows/`。
>
> **Python 门禁已迁移（2026-12-20）**：`tools/verify/` 下的 4 个 Python 门禁脚本
> （env_guard / probe_gate / qa_manifest / patch_scope）已删除，现由 Rust 的 `tools/xtask` 承担 ——
> `cargo run -p xtask --locked -- env-guard|probe|digest …`；`rebuild-digest.ps1` 同样迁到
> `xtask digest`。本文出现的 Python 命令与已删除脚本均为历史记录。

> 基线：`main` @ v3.1.5　性质：**只改 CI / 验证脚本 / 测试 / 文档**，`release.yml` 未改（该文件归 release-signing）。
> 依据：P0 审计 `qa.md` §4–§6；红队 ST6 第一轮 5 项 + 第二轮 G-1 / E-1 + 追加 9 项；ST8 复核 4 项 + N1 升级 + ST9 N11/N12（F1–F3、N1、N11/N12，见 §3）。
> 本文数字默认出自 §4 的命令输出；显式标注"ST8 复核"或"未实测（NOT_RUN）"的除外。
> 若与脚本不符，以脚本为准并视为本文缺陷。

---

## 0. 身份与复现（先读，B-1）

**规范 base：`7ca5f824dc7f62829a9e8332b724ba79eb3f0a91`**（v3.1.5 main）。
不要在其它 base 上对比树哈希——本补丁此前曾在一个被额外证据提交改过的 base 上应用，
那个树值已作废，本文件不再引用。

```bash
git checkout -b p1/qa-gates 7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
git -c core.autocrlf=false apply --binary --index /path/to/qa-gates.patch
git write-tree                       # ← 唯一权威树哈希
git ls-files -s | grep -E 'tools/verify|tests/qa|\.github/workflows'
```

**树哈希不写死在本文件里**：本文件自身就在补丁内，任何一次编辑都会改变树哈希，
写死的值必然与实际不符。**权威值 = 在规范 base 上执行 `git write-tree` 的实算结果**，
每次交接随报告给出。

补丁不含任何证据目录（evidence-only 提交不在本补丁内）。**文件集 = 26 个**，
清单不在此处复述（复述必漂移），以
`patch_scope.py --patch qa-gates.patch`（该脚本已删除）打印的
`PATCH-SCOPE files=26` 与逐行路径为唯一事实源。

---

## 1. 必须最先读：行为变更

| # | 变更 | 影响 |
|---|---|---|
| **B1** | `smoke_launch.ps1` 默认 `-Mode release`；非交互 → `stage=not-run-non-interactive` + **exit 1**。`-Mode diagnostic` **禁止**用于发布 | `release.yml:115` 不写 `-Mode`，用的是脚本默认值 `release`，**行为等价、不判红**；但托管 runner 仍是 Session 0，冒烟必须绑自托管交互 runner |
| **B2** | `UPDATE_GOLDEN` / `QA_ALLOW_FAIL` / `VEIL_CARGO` 在 CI 无条件失败；本地需 `VEIL_QA_APPROVAL` | 清理仓库变量与本地 profile |
| **B3** | `release.yml` 与 CI 的差异由 `release_parity.py` 硬判定 | `release-parity` job 在 release.yml 修好前恒红（刻意） |
| **B4** | 探针清单的源码事实源改为 `cargo test -- --ignored --list` | 无 cargo 时探针门禁结论是 **NOT_RUN**，不是 PASS |
| **B5** | 摘要重建只走 `rebuild-digest.ps1 -Approval <工单号>` | 测试内 `digest_expected()` 的 panic 文案直接指向该工具 |

---

## 2. G-1：源码事实源不再用正则

`qa_manifest.collect_ignored_via_cargo()` 逐包执行：

```bash
cargo test --locked -p <pkg> -- --ignored --list
```

由编译器/测试框架枚举，天然覆盖正则永远漏的五种写法：

| 编号 | 写法 | 正则能否发现 |
|---|---|---|
| B1 | `#[ignore]` 后隔 `///` 文档注释再 `fn` | 否 |
| B2 | `#[ignore = r"…"]` | 依实现，易漏 |
| B3 | `#[cfg_attr(windows, ignore)]` | 否 |
| B4 | `include!("crates/ 之外的文件")` | 否 |
| B5 | `macro_rules!` 生成的测试 | 否 |

自检 `check_source_truth()` 会临时建一个只含 B1–B5 的 crate 并断言 5 个名字都出现在 `--ignored --list` 里（B3 仅 Windows 生效）。本地无 cargo → **NOT_RUN**，严格模式判 FAIL，绝不用正则结果冒充 PASS。

**计数口径必须分平台标注，禁止写成简单的 "21/21"**：

| 口径 | 数值 | 说明 |
|---|---|---|
| 源码 `#[ignore]` 标记 | 24 个 | `grep -rn '#\[ignore' --include=*.rs crates/` 实测 |
| 唯一测试名 | 23 个 | 清单 24 行 / 23 个唯一 `test`（同名不同模块按 `module_path` 区分） |
| Linux `cargo test -- --ignored --list` | 21 条 | 其余标记受 Windows / `cfg` 条件编译，本平台不进入 test harness |
| Windows（CI 目标） | 未实测（NOT_RUN） | 目标平台的完整枚举必须在 windows-2022 上跑一次 `--ignored --list` 才能定稿；清单当前 24 行 / 23 唯一测试 |

三套数字分别对应"源码标记 / 清单唯一测试 / 平台可枚举"，混用会得出错误结论；
本沙箱无 C 链接器，`--ignored --list` 自身也是 NOT_RUN，上表 21 条为 ST8 复核给出的平台实测值，未在本机复算。

---

## 3. E-1…E-9 其余整改

| 编号 | 整改 |
|---|---|
| **B-2** | `release_parity.py` 扫描 **release.yml 与 ci.yml 的每个 job 与 step** 的 `continue-on-error`，出现即 FAIL（`needs`/`if` 无法恢复失败信号）。自检对两份文件各注入一次该变异，断言 parity 变红 |
| BYPASS-1 | ignored 集合按 `{测试名: [(包, 完整路径)]}` 收集；同名不同模块 → FAIL 并要求 `module_path`；清单可用 `module_path` 精确绑定 |
| BYPASS-2 | cargo 默认**不再走 PATH**：只接受 `rustup which cargo` 或 `$CARGO_HOME/bin/cargo`（`~/.cargo/bin` 兜底）；显式 `--cargo` 必须命中白名单，否则 `cargo-untrusted-path`。另校验 `cargo --version`、`rustc --version`、`cargo metadata` 的 workspace members。威胁模型：本地攻击者若控制 `CARGO_HOME`/rustup 仍可伪造，**CI 是信任边界**；默认不信任 PATH |
| E-1 | patch 复现改为 `apply --binary --index` + `git write-tree`；不再声称可复现的 commit SHA |
| 1 | `qa-interactive` 的 `runs-on` 改为 `${{ fromJSON(vars.VEIL_INTERACTIVE_RUNNER) }}`；preflight 校验**同一变量**是 JSON 数组且含 `self-hosted`/`windows`，否则 `exit 1` |
| 2 | `ci.yml` 独立 **size-budget** job；`signal-summary` 改口；`release_parity` 增 CI 侧体积预算检查 |
| 3 | selftest job 固定 `pyyaml==6.0.3` 并校验版本 |
| 4 | 清单删除 `allow_skip`；任何 SKIP 一律 FAIL |
| 5 | perf 证据块逐项生成，删除"四项全部达标" |
| 6 | 见 BYPASS-2 |
| 7 | `writes-guard` 改为跑完 **完整 `cargo test --workspace`** 后做 `git status --porcelain` 全量断言 |
| 8 | `rebuild-digest.ps1`；`digest_expected()` 在已审批引导模式下返回空表，panic 文案指向该工具 |
| 9 | `release_parity` 分 `ci` / `release` 两类计数；`CARGO_RUN_RE` 只解析 `run:` 值，不匹配 step 名 |
| **D1** | `--ignored --list` 因缺链接器无法执行时：非目标平台记 `NOT_RUN`（`probe_gate` exit 3），**不记 FAIL、不折算 PASS**；Windows 缺链接器仍判 FAIL |
| **D2** | 清单按行对账（不再按 `test` 建字典）：同名多行的每一行都独立校验 `package`/`module_path`，第一行写错也会红 |
| **D3** | `patch_scope.py` 删除 `--allow-release-yml` 无效开关；`release.yml` 永不由本包放行 |
| **D4** | `release_parity` 识别手写 `rustup toolchain install --component` / `rustup component add`，不再只读 `with.components` |
| 10 | `REQUIRED_CHECKS` 硬编码 44 项 + 名称唯一 + PyYAML 版本断言；**本包越权**改由 `patch_scope.py` 在 patch 级别判定（不再冻结 `release.yml` blob） |
| **ST8-F1** | `-Mode release` 判定改为**行为等价**：脚本 `$Mode` 默认值即 `release`，`release.yml` 省略 `-Mode` 不再误红；显式 `diagnostic`、或默认值被改成 `diagnostic` 后再省略，仍判 FAIL（自检含 3 个用例） |
| **ST8-F2** | 降级态不再只 grep `pass-degraded`：同时断言 `not-run-non-interactive` 存在、映射 `NOT_RUN`、仅 `diagnostic` 可 `exit 0`、非 PASS 路径 `exit 1`；把降级态改判 `PASS` 的合成脚本会被判红 |
| **ST8-F3** | `patch_scope.py` 删除裸 `tools/` 前缀，收窄为 11 个精确文件；签名链（`tools/signing.ps1`、`tools/release.ps1`、`tools/sign_artifact.ps1`、`tools/sbom.ps1`、`tools/installer.ps1`、`release_signing_contract.py`、`tools/verify/signing_dryrun_test.ps1`）越界即红，自检用合成 patch 正反各验一次 |
| **ST8-N1** | 真正的 fail-closed 开关是 `smoke_launch.ps1` 的 `$status = if ($stage -eq 'pass') { 'PASS' } else { 'FAIL' }`：现在断言该条件**严格等于** `$stage -eq 'pass'`，并逐个 if 块检查"任何 `exit 0` 的条件必须含 `$Mode -eq 'diagnostic'`"。新增负向合成脚本，**只**放宽这条三元式（标签与 `exit 1` 都不动）即判红 |
| **ST9-N11** | 不再对 `$status` / `exit` 做文本匹配，改为结构判定：枚举脚本全部 `exit`，要求"3×`exit 1` + 2×`exit 0`"基线、无函数体内 exit、无变量间接 exit；唯一的降级态入口是 diagnostic 守卫内 `exit 0`，另一条收尾 `exit 0` 必须无守卫且位于 `if ($status -eq 'FAIL') { exit 1 }` 之后。`$status` 只允许一处**顶层初始化**三元式，后置改写/函数包装/复合赋值全部判红 |
| **ST9-N12** | 归一化引号风格与 `-eq` 操作数顺序：`{ "PASS" }` 与 `if ('pass' -eq $stage)` 两种合法重构保持绿（自检各有正例） |

---

## 4. 当前实测数字（全部由脚本产生，可在同一棵树上复算）

**合并树**（ST7/ST8 的集成口径）= 规范 base + `release-signing.patch` + 本包 patch：

```bash
git checkout -b merged 7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
git -c core.autocrlf=false apply --binary --index release-signing.patch
git -c core.autocrlf=false apply --binary --index qa-gates.patch
```

```text
# 历史记录：以下 Python 脚本均已删除（当前门禁见 §7）
release_parity.py
  RELEASE-PARITY VERDICT=FAIL checks=21 failed=8 ci_defects=0 release_gaps=8

qa_gates_selftest.py --relaxed
  QA-GATES-SELFTEST VERDICT=PASS_WITH_NOT_RUN checks=44/44 passed=42 failed=0 not_run=2 missing=0
  注：`44/44` 只表示 **44 项必需检查全部存在且都跑过**，不等于全绿；
      本次是 42 PASS + 2 NOT_RUN（无链接器、无 pwsh），NOT_RUN 不计为通过。

qa_gates_selftest.py --strict
  本机（Linux，无 C 链接器 / 无 pwsh）：VERDICT=FAIL（2 项 NOT_RUN 按严格口径判负，exit 1）
  远端 CI（windows-2022）：**未运行 → NOT_RUN**（本包未 push，树内没有 run 链接，
  不得引用任何"远端 CI 44/44 PASS"的说法）

patch_scope.py --patch qa-gates.patch
  PATCH-SCOPE VERDICT=PASS files=26

cargo fmt --all -- --check
  有 cargo/rustfmt 的环境：无输出 → CLEAN；无 cargo 的环境：NOT_RUN（既不得记 PASS，也不得记 FAIL）
```

`--strict` 的口径 = **任何 NOT_RUN 判负**（与 `qa_gates_selftest.py` 文件头契约一致）：
这不是环境缺陷，而是拒绝"没跑成"充当证据；本机无工具链时用 `--relaxed`，
并在证据包里显式标注 NOT_RUN。

合并树上的 8 项 release 缺口（全部归 `release.yml`，本包不改该文件）：

1. `rustfmt` 组件（release-signing 当前只装 clippy）
2. `cargo fmt --check`
3. clippy `--all-features`
4. `env_guard.py`（逃逸变量守卫）
5. `probe_gate.py`（ignored 探针）
6. `perf_gate.ps1 -Tier interactive`（四项性能预算）
7. 冒烟绑 `self-hosted` 交互 runner
8. 清理 `pass-degraded` 陈旧注释（该状态已改名 `not-run-non-interactive`）

数字以脚本输出为唯一事实源：本文只复述命令与当次输出，不作为判定依据。

---

## 5. `release.yml` 必改项（归 release-signing，本包不改）

> **状态更新**：`release-signing` 的 ST6 已 PASS，`release.yml` 已由该包修改
> （+322/−100，无证书时构建前 `exit 1`，旧的 `UNSIGNED … exit 0` 已删除）。
> 本包**不再冻结** `release.yml`，只需要它可以被 `release_parity.py` 解析并判定。
> 下列条目是对齐清单；其中 **8 项**由 `release_parity.py` 判定（见 §4），
> 供 release-signing 对齐与合并后复核。


1. 冒烟绑自托管交互 runner；无 runner 时失败并打印 `RELEASE SMOKE NOT RUN`，**不得**改 diagnostic（`-Mode` 可省略：脚本默认即 `release`）。
2. 工具链加 `rustfmt` + `cargo fmt --all -- --check`。
3. clippy 改 `--workspace --all-features --all-targets -- -D warnings`。
4. 所有 cargo 调用加 `--locked`。
5. 加 `cargo run -p xtask --locked -- env-guard --ci`。
6. 加 `cargo run -p xtask --locked -- probe --tier pr`（发布前另需 interactive 全量）。
7. 加 `pwsh -File tools/verify/perf_gate.ps1 -Tier interactive`（交互 runner 上）。
8. SBOM 改为 upload-artifact 留档。
9. 补 `timeout-minutes` / `concurrency`；删除 `:110-112` 的 `pass-degraded` 注释（该状态已改名为 `not-run-non-interactive`，且必须阻断），替换 `:64-65` 关于 20 ms 墙钟的过期理由。

---

## 6. 分层信号

| 层 | 载体 | 判定 |
|---|---|---|
| gate | `ci.yml` | fmt / 全量测试 / 金样 / 短跑 fuzz / clippy / 许可 / SBOM / deny / CommonMark / GFM（边界守卫在测试内） |
| size-budget | `ci.yml` | 14 MiB + 禁用依赖标记 |
| writes-guard | `ci.yml` | 工作树全量洁净 |
| release-parity | `ci.yml` | release.yml 同构（21 项，含手写 rustup 组件、continue-on-error、体积预算） |
| probes(pr) | `ci.yml` | 4 条，清单与 `--ignored --list` 双向对账 |
| selftest | `ci.yml` | 44 项必需检查全在（缺失即 FAIL） |
| interactive / perf / 全量探针 | `qa-interactive.yml` | preflight 先挡住无 runner 的情况 |
| 汇总 | `ci.yml:signal-summary` | interactive/perf/冒烟标 `NOT_RUN` |

---

## 7. 本地复现

```powershell
cargo run -p xtask --locked -- env-guard --ci
cargo run -p xtask --locked -- probe --tier pr --list
cargo run -p xtask --locked -- probe --tier pr --report target\probe-gate-pr.json
pwsh -NoProfile -File tools/verify/perf_gate.ps1 -Tier pr
release_parity.py                             # 已删除（历史记录）
qa_gates_selftest.py --strict                 # 已删除（历史记录）
cargo run -p xtask --locked -- digest --run --approval <工单号>
```

无 cargo 时探针门禁直接阻断（`stage=cargo-unresolved`，exit 2）；清单与源码一致性
只能由真实 cargo 枚举，不允许用正则结果冒充，也不存在把它折算 PASS 的开关。

---

## 8. 未验证项（本环境无 Windows / GPU / pwsh / cargo）

| 项 | 状态 |
|---|---|
| `cargo test / clippy / fmt` | NOT RUN |
| `--ignored --list` 的 B1–B5 实测 | NOT RUN（需 cargo；自检已就绪，CI 会执行） |
| 5 个 `.ps1` 官方 Parser 解析 | NOT RUN（无 pwsh；`--strict` 下判 FAIL） |
| `smoke_launch.ps1` 双模式 | NOT RUN（需交互桌面） |
| `perf_gate.ps1 -Tier` 分支 | NOT RUN（需 release 产物） |
| `rebuild-digest.ps1` 实际重建 | NOT RUN（需 cargo + 交互审查） |
| GitHub Actions 实跑 | NOT RUN（未 push；树内无 run 链接，任何"远端 CI 全绿"均为无据） |
| `cargo fmt --all -- --check` | 有 cargo/rustfmt 的环境：无输出 → CLEAN；无 cargo 的环境：NOT_RUN（既不得记 PASS，也不得记 FAIL） |

本地已执行：`qa_gates_selftest.py --relaxed`（44/44 **齐备**：42 PASS + 2 NOT_RUN，**不是全绿**）、
`qa_gates_selftest.py --strict`（本机 FAIL，2 项 NOT_RUN 判负，属严格口径而非产品缺陷）、
`release_parity.py`（合并树 21 项、8 release 缺口，设计如此）、
全部 python 脚本 `py_compile`（7 个文件）。

**计数口径说明（42 项与 43 项是环境差异，不是门禁变化）**：同一套 `qa_gates_selftest.py` 在不同机器的齐备计数为 **42 PASS + 2 NOT_RUN**（无 MSVC 链接器 → 依赖编译产物的检查不可判定）或 **43 PASS + 1 NOT_RUN**（有链接器但无 `pwsh`，或反之）。差额只来自**该机器是否具备链接器与 PowerShell**，检查项集合、阈值与判负规则完全一致；两种计数都**不得**记作「全绿」，`--strict` 在两种机器上都可能 FAIL。
远端 CI：**未运行（NOT_RUN）**，本文件不声称任何远端结果。

---

## 9. 已知剩余缺口

| # | 缺口 | 归属 |
|---|---|---|
| 1 | action 未固定 commit SHA（`@master`/`@v2`/`@v4`） | CI |
| 2 | `cargo-deny` 未固定版本 | CI |
| 3 | 覆盖率门禁未实现 | P1 |
| 4 | 非 Windows 上 `syntax_matrix` 为空（`#![cfg(windows)]` → 0 测试退出 0） | 实现侧 |
| 5 | `syntax_matrix` 仍写 `docs/qa/report-2026-11-27.md`（writes-guard 会红） | 实现侧 |
| 6 | `SECURITY.md` 依赖/豁免漂移 | 文档门禁 P0-03 |
| 7 | 真机矩阵全部 NOT RUN | qa.md §7 |

---

## 10. 与 `release-signing` 的集成

### 10.1 建议合并顺序

**先 `release-signing`，后 `qa-gates`。** 理由：

- `release_parity.py` 是"读 `release.yml` 再判定"的门禁。若先合 `qa-gates`，
  `release-parity` job 会在 release-signing 落地前持续红（设计如此，但会污染主仓信号）。
- 先合 release-signing 后，`qa-gates` 一落地 `release_parity` 的实测是
  `checks=21 failed=8 ci_defects=0 release_gaps=8`（见 §4 的 8 项）。
  **不要指望 parity 出现 0 缺口**：那意味着 8 条发布门禁没有被真正判定。

**合并后仍应保留为 `release_gaps` 的三项**：`env_guard`、`probe_gate`、`perf_gate`。release-signing 的职责是签名，不覆盖这三条；不为凑数字而放宽 `release_parity`。

若必须先合 `qa-gates`：请把 `release-parity` job 视为"已知红"，并在 release-signing
落地后立刻复跑；**不要**加 `continue-on-error` 或 `if: false` 绕过（自检会判 FAIL）。

### 10.2 冲突面

| 文件 | 双方是否都动 | 冲突风险 | 处理 |
|---|---|---|---|
| `.github/workflows/release.yml` | **只有 release-signing 动** | 无（本包不碰） | 保留 release-signing 版本 |
| `.github/workflows/ci.yml` | 本包动；release-signing 可能"顺手加签名步骤" | 中 | union 保留：本包的 7 个 job + 其签名相关步骤 |
| `tools/verify/*` | 本包新增；release-signing 可能新增签名校验脚本 | 低 | 各自新增文件不冲突；同名文件需人工合并 |
| `docs/qa/*.md` | 双方都可能动 | 中 | 以 §4 的 parity 判定（21 项）为发布门禁口径 |
| `scripts/package-windows.ps1` | 可能只有 release-signing 动 | 低 | 本包不碰 |

### 10.3 合并后必须重跑

```powershell
cargo run -p xtask --locked -- env-guard --ci
cargo run -p xtask --locked -- probe --tier pr --report target\probe-gate-pr.json
pwsh -NoProfile -File tools/verify/perf_gate.ps1 -Tier pr
cargo test --workspace --locked
patch_scope.py --patch <本包 patch>             # 已删除（历史记录）；当时期望 PASS files=26
release_parity.py                               # 已删除（历史记录）；判定口径：ci_defects 必须 0
qa_gates_selftest.py --strict                   # 已删除（历史记录）；齐备 44/44 且 0 项 NOT_RUN 才算全绿
```

注意：合并后 `writes-guard` 仍可能红——`syntax_matrix` 运行时会写
`docs/qa/report-2026-11-27.md`（见 §9 第 5 条，属实现侧待改）。这不是合并引入的问题。
