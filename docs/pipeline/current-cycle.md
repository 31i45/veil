# 当前周期 · 2026-12-18 P1

> **周期切换（2026-12-19）**：审美周期 **AC-1** 已从 **ST0** 重入并完成 ST1，章程见 [01-define-design.md §C](../01-define-design.md)，阶段状态与基线见 [`ac-1-aesthetic-cycle.md`](./ac-1-aesthetic-cycle.md)。**本文件以下内容保留为 P1 历史留档**，不再作为当前队列。

> **发布结案（2026-12-20，v3.1.6）**：本周期以「目录收敛 + 发布链收敛 + 真实发布」结案。
> 发布链为单个 Windows job（`ci.yml` 两个 job）；**UNSIGNED 是显式常态**，记录在
> `release-record.json` 并由发布说明与文档明示；生产签名、真实 SmartScreen、交互层严格冒烟、
> 四项性能预算仍为 `NOT_RUN`，不折算为 PASS。发布事实见
> [`docs/facts/status.md`](../facts/status.md)，SOP 见 `RELEASE-PLAN.md`。Linux 线冻结，
> [`FINAL-STATE.md`](./FINAL-STATE.md) 转为历史留存。

> 状态：**ST6 / ST7 / ST8 已完成，停在 ST9 门口**（ST9 未进入，release fail-closed）。
> 基线：`main` `7ca5f82`（v3.1.5）。
> 集成树：**R23（本机同步提交 `d795979`）**，由云端 R23 交接包（2390 文件 / 33,815,413 B）落库得到，含渲染 P0 三处修复、Calmly/MarkText 参照树与 `linux-port-*`。**完整树号 / files / tree_files / diffstat 一律以 `bash tools/ci/final_state.sh 7ca5f82 HEAD` 的原文输出为准**（见 [`FINAL-STATE.md`](./FINAL-STATE.md) §0），本文件不再手写 40 位哈希，也不再维护轮次表。
> **数字单一事实源**：[`FINAL-STATE.md`](./FINAL-STATE.md)（树号/轮次/规模只在那里改；本文件与 Linux 各阶段文档只引用）。
> 依据：`docs/pipeline/icm-project-pipeline.md`（项目阶段机）。
> 本文只记项目级工作包，不映射 TPT 叶子，不用 Typora 覆盖数决定节奏。
> 证据口径：分支 head 用 `git rev-parse` 实测（2026-12-19）；合计数字在重建树上用 `git diff --shortstat 7ca5f82 d4836202` 复算；所有运行时/签名检查为 `NOT RUN`。

## 0. 一页状态

| 项 | 值 |
|---|---|
| 周期 | 2026-12-18 P1（Win11 首发线） |
| 当前阶段 | **ST9 open**（R23 已入库；ST6/ST7/ST8 已关闭，release fail-closed） |
| 当前最终树 | 见 [`FINAL-STATE.md`](./FINAL-STATE.md) §0（`bash tools/ci/final_state.sh 7ca5f82 HEAD` 实测；本文件不手写） |
| ST5 占用 | **0 / 5**（五包已全部退出 ST5） |
| ST6 已进入 | 是（五包全部通过） |
| ST7 已进入 | 是（按 `core → visual → qa → docs → signing` 集成完毕，产物已并入 R23） |
| ST8 已进入 | 是（R4 复核完成；1 项文档缺陷，无代码否决） |
| ST9 已进入 | **否**（release fail-closed；签名/时间戳/SBOM/回滚包均未验证） |
| RC 候选 | 无（§5 六项未全绿，不切候选） |
| 已发布产物 | 无 |
| 下一条队列 | **ST9 发布门**（无新实现包；Linux P2-0 走 §7 例外） |
| TPT 参照 | `docs/parity/typora-parity-tree.md`，blob `9a5e8d4fb40bdfa9c3346b72f51d073c31293648`（仅阶段 2 输入） |

**结论**：五个工作包已通过 ST6 验证、ST7 集成、ST8 复核，并随云端 R23 交接包落进本机树；本周期唯一剩余入口是 **ST9 发布门**。ST9 未过之前：不切 RC、不发布、不宣称 P1 完成，Linux P2-0 仅按 §7 例外推进。

## 1. 工作包总表（全部已过 ST6/ST7/ST8，停 ST9）

| 工作包 | 分支 | 上游 head（2026-12-19 实测） | 上游分支 diff（`7ca5f82..head`） | 集成树归属（R4 复核） | ST5 产物 | 段 |
|---|---|---|---|---:|---|
| 核心链接引用/布局失效 | `p1/core-linkrefs` | `241c212` | 7 files, +474/−32 | 待按树复算 | 链接 epoch、缓存失效、core 测试 | ST9 |
| 视觉令牌 | `p1/visual-tokens` | `78e2c1c` | 331 files, +2597/−1401 | **+4984**（文件数待回填） | 正文 16/26、标题新字阶、accent_fg、Callout 五色、golden 更新 | ST9 |
| QA 门禁 | `p1/qa-gates` | `c971ce0` | 12 files, +832/−133 | **26 files** | CI 硬化、ignored 清单、探针门禁、smoke 强化 | ST9 |
| 文档事实对齐 | `p1/docs-truth` | `a1d62f7` | 28 files, +888/−135 | 待按树复算 | README/CHANGELOG/SECURITY/facts 对齐 | ST9 |
| 发布签名 | `p1/release-signing` | `91c4518` | 9 files, +1572/−317 | 待按树复算 | fail-closed 签名、SBOM、安装/发布脚本 | ST9 |

**数字口径（两列不可混用，也不可相加）**

| 口径 | 含义 | 来源 |
|---|---|---|
| 上游分支 diff | `git diff 7ca5f82 origin/p1/<包>`，本机可复算；反映**分支自身**在 2026-12-19 的状态 | 本机实测（`git fetch origin` + `git diff --shortstat`） |
| 集成树归属 | 合入 R13 树 `d4836202` 后按路径归属到该包的增量；**与分支 diff 不同**（集成期有跨包合并、331 个 golden 重建与修正） | ST8 R4 复核报告（历史口径） |

**合计对齐**：本轮起本文件**不再维护轮次表**。当前树与逐轮数字只写在 [`FINAL-STATE.md`](./FINAL-STATE.md) §0 与「历史树」；本文件只保留下面这条审计链的**结论**，不复制数字。

> **数字单一事实源**：树号/轮次/规模的权威表在 [`FINAL-STATE.md`](./FINAL-STATE.md)。本文件只保留审计链，**下一轮请先改 `FINAL-STATE.md`**，再回到本文件同步引用，避免两边各写一套导致再次漂移（N30）。

逐包上游分支之和为 387 files / +6363 / −2018，**与合计不相等且不应相等**——差额来自跨包重叠、golden 重建与集成修正。任何引用都必须标明来自哪一列与哪一轮/哪棵树；逐包归属的剩余三行用下述命令在重建树回填，回填前标「待按树复算」，不得用分支数字冒充：

```bash
# 在重建的 d4836202 树上执行（7ca5f82 → R9 补丁 → LW-01 代码/文档增量）
git diff --numstat 7ca5f82 d4836202 -- <该包路径集> | awk '{a+=$1; d+=$2; n++} END {print n" files, +"a"/-"d}'
```

> 没有本地 checkout；分支内容以远程 head 为准。本文只记录 2026-12-19 实测 head，不保留 ST5 时点已被取代的旧 head（见 §1 实测列）。

## 2. 每个工作包去 ST6/ST7/ST8/ST9 缺什么（历史留档 + ST9 未闭项）

> **本节 2.1–2.5 的 ST6/ST7/ST8 行已于 2026-12-19 全部关闭**（五包通过验证、集成、复核，产物 = 集成树 `d4836202`），保留原文以形成审计链，**不再作为当前队列**。当前唯一未闭的是各包 **ST9 行**，汇总见 §2.0。

### 2.0 ST9 未闭项（历史；2026-12-20 已按 UNSIGNED 常态结案）

> 结案口径：发布不再要求“有证书才发布”。当前发布为 UNSIGNED 并显式记录；第 1、5 项仍为
> `NOT_RUN` 且不折算为 PASS，第 2–4 项随 v3.1.6 发布链执行（SBOM 生成、安装包版本与 SHA
> 校验、发布说明），真机安装/卸载与回滚演练仍待人工。

| # | 未闭项 | 判据 | 状态 |
|---|---|---|---|
| 1 | 真实代码签名（证书 + RFC3161 时间戳） | `signtool verify /pa /all /v` 通过；无证书时明确失败 | `NOT_RUN`（云端无证书/无 MSVC 签名环境） |
| 2 | SBOM 与 `Cargo.lock` 一致 | 逐组件可追溯；版本号一致 | `NOT_RUN` |
| 3 | 安装/卸载/升级 smoke | 安装包与 exe 哈希可复算；卸载无残留 | `NOT_RUN`（需 Win11 真机） |
| 4 | 回滚包与发布说明 | 回滚包可安装；说明覆盖视觉契约 v2、体积、限制、签名状态 | 未产出 |
| 5 | SmartScreen 表现记录 | 首发机记录 | `NOT_RUN`（云端 VM 不可判） |
| 6 | README/CHANGELOG 与最终树一致 | 版本号、体积、限制、签名状态一致 | 待随 RC 核对 |
| 7 | **Windows 侧门禁红（R23 本机首见）** | `clippy --workspace --all-targets -- -D warnings` 0 warnings；`cargo test --workspace` 绿 | **部分闭**：D-1/D-2 已修并复核绿（clippy EXIT=0、fmt OK、`veil --lib` 307/0）；**D-3 `syntax_matrix_surfaces` 仍红**，需 Linux 对照。证据 `docs/qa/evidence/windows-2026-12-19/02-windows-build-test.txt`，口径见 `requirements-register.md` §5 |

### 2.1 core-linkrefs

| 段 | 缺什么 | 判据 |
|---|---|---|
| ST6 | 干净检出复跑；证明链接引用变更会使旧布局失效；内部链接/引用式链接边界用例 | 目标测试在 ST5 曾红、ST6 绿；无跳过的缓存用例 |
| ST7 | 与视觉/缓存的集成；全量测试；golden 无未解释差异 | `cargo test --workspace` 绿；链接 epoch 不影响无关块 |
| ST8 | 本地文件/外部协议链接的安全边界；路径穿越检查 | 红队无否决；无新增网络/命令执行面 |
| ST9 | 进入 Win11 发布说明；无独立产物 | 发布说明列出行为变更；回滚方案存在 |

**ST6 入口**：先跑引用式链接解析 + stale layout 复现；失败即回 ST5，不进入其它包。

### 2.2 visual-tokens

| 段 | 缺什么 | 判据 |
|---|---|---|
| ST6 | 331 个 golden 逐项归因；四档 DPI；三主题对比度；像素 diff | 预期变更清单签字；无未归因 diff |
| ST7 | 在 core 之后合入；HTML/PDF/打印 smoke；golden 重建 | 全量 golden 通过；导出像素与屏幕契约一致 |
| ST8 | Callout 五色闭集是否越出彩色预算；accent_fg 不得当正文色；无裸浮点 | 视觉契约 v2 逐条核对；红队无否决 |
| ST9 | 发布说明记录视觉契约 v2；截图/证据归档 | 版本说明与视觉契约一致 |

**ST6 入口**：视觉令牌包先验正文字号/行高，再验段距/字阶；不要一次签 331 个 golden。

### 2.3 qa-gates

| 段 | 缺什么 | 判据 |
|---|---|---|
| ST6 | 门禁自测：注入已知回归必须红；ignored 清单完整性；CI 稳定性 | 至少一个注入回归被拦；无「降阈值变绿」 |
| ST7 | 在代码/视觉之后合入；确认门禁不误伤；运行时长可接受 | 全量 CI 绿；门禁不依赖本地缓存 |
| ST8 | 不得把真实失败标 ignored；不得静默跳过；阈值不得下调 | 红队检查 ignored manifest 与阈值 diff |
| ST9 | 发布门禁证据随产物归档 | 发布记录含门禁运行结果 |

**说明**：`qa-gates` 是工具工作包，不是用户功能；它的 ST9 是「随版本归档」，不是独立发布。

### 2.4 docs-truth

| 段 | 缺什么 | 判据 |
|---|---|---|
| ST6 | 声明→证据逐条核对；链接检查；中英一致性 | 每条「已支持」有代码/夹具；无 ghost 声明 |
| ST7 | 在行为冻结后合入；`docs_policy` 测试；目录/链接 | 文档测试绿；无失效链接 |
| ST8 | 不得把计划写成已支持；不得删已知限制；隐私声明与代码一致 | 红队抽查 10 条声明全部有证据 |
| ST9 | 发布说明/README 与最终产物一致 | 版本号、体积、限制、签名状态一致 |

**ST6 入口**：先核对 docs-truth 工作包引入的 `facts/status.md`（未合入前以 `docs/qa/release-facts-2026-11-27.md` 为准），再抽查 README/CHANGELOG。

### 2.5 release-signing

| 段 | 缺什么 | 判据 |
|---|---|---|
| ST6 | 签名 dry-run；无证书时 fail-closed；RFC3161 时间戳；SBOM 与 `Cargo.lock` 一致 | `signtool verify /pa /all /v` 通过；UNSIGNED 不得静默放行 |
| ST7 | 最后合入；安装/卸载/升级 smoke；签名产物与 SHA 侧车一致 | 安装包/ exe 哈希可复算 |
| ST8 | 私钥/证书不进仓库；失败不得降级发布；供应链可追溯 | 红队检查 secrets、脚本、日志 |
| ST9 | 真实证书签名；时间戳；SBOM；回滚包；发布说明 | 用户可验证签名；SmartScreen 路径有记录 |

**ST6 入口**：先证明「不配置证书 → 明确失败/不发布」，再证明「配置证书 → 签名+时间戳通过」。

## 3. 共同缺口（跨工作包）

1. **Windows 工具链分环境**：云端沙箱只有 rustc/cargo 1.99.1（Linux 目标可 `cargo build`），**没有 MSVC 链接器与 Windows SDK**；本机 Win11 有 `x86_64-pc-windows-msvc`，Windows 侧 ST6 证据改由本机产出（见 `docs/qa/evidence/windows-2026-12-19/`）。
2. **本机无 WSL**：Linux 构建/打包在本机为 `NOT_RUN`；Linux P2-0 的事实继续以云端 R16 重出包为准，不在本机重做。
3. **无 Windows 签名环境**：`signtool`、证书、时间戳服务未验证（本机与云端均未配置）。
4. **无 Typora 实机证据的量化记录**：本机已装 Typora / MarkText 可做对照，但 TPT 的 `HANDS-ON` / `SCREENSHOT` 证据仍为 0；审美/手感不作为 ST6 证据。
5. **无 RC 产物**：尚未切候选（§5 未全绿），ST9 没有对象。
6. **P1 无正式需求登记表**：ST2 尚未为 P1 建立字段完整的 register；当前 5 个包来自 P1 计划，不是 TPT 叶子。（Linux 线已有 `linux-port-st2.md`，两者不可互相顶替。本轮以 `docs/pipeline/requirements-register.md` 补齐 P1 侧。）

## 4. 下一段入口（**ST9 发布门**，不并行开新实现）

### 4.1 唯一入口

**ST9：对 R23 树的产物盖章。** 五包已过 ST6/ST7/ST8，没有「先送某包进 ST6」这一步。

理由：

- 签名必须对最终字节盖章：任何前置改动都会使签名失效，故 ST9 是最后一门，且只对 RC 生效。
- ST9 的判据多是 Windows 专有（证书、时间戳、SmartScreen、真机安装），云端只能 `NOT_RUN`，不得代签。
- §5 六项未全绿之前不切 RC，因此 ST9 当前**没有对象**——这是缺口，不是阶段停滞。

### 4.2 ST6→ST9 执行顺序（已执行完毕，留档）

| 顺序 | 工作包 | 段 | 并行 | 入口条件 |
|---:|---|---|---|---|
| 1 | core-linkrefs | ST6 | 否 | 干净检出；链接 epoch 用例 |
| 2 | visual-tokens | ST6 | 可与 3 并行 | core 的缓存语义已验 |
| 3 | qa-gates | ST6 | 可与 2 并行 | 注入回归用例 |
| 4 | docs-truth | ST6 | 否 | 行为冻结后核对声明 |
| 5 | release-signing | ST6 | 否 | 前四包 ST6 通过 |

ST6 最多 3 个包同时验证；建议前两包串行建立验证基线，再放开并行。**以上顺序已于 2026-12-19 全部走完**（`core → visual → qa → docs → signing`），结果 = 集成树 `d4836202`。

### 4.3 何时允许开新工作包

同时满足：

1. ST5 活跃工作包 < 5（现为 **0 / 5**，五包已退出）。
2. ST6 队列 < 3（现为空）。
3. 新包有 ST4 签核规格与验收口径。
4. 不依赖未拍板决策（例如文件树相关包仍被 D6 阻塞）。
5. **ST9 未闭期间不开新的 P1 实现包**；唯一的并行例外是 Linux P2-0，按 §7 的 X1 书面例外执行。

候选下一周期工作包（不在本周期 ST5）：

- 文件树/全局搜索：等 D6 文件夹模型拍板。
- 图片格式、Word 导出：先做 ST4 规格，不直接开写。
- Linux 打包：**已获 X1 书面例外**（P2-0 可先行，见 §7）；P1 ST9 未闭前不发布 Linux 产物。

### 4.4 停手条件

- ST9 未闭：停开新 P1 实现包。
- ST6 任一包失败：停队列，回 ST5；不并行推进其它包。
- 331 个 golden 有未归因 diff：停 visual-tokens。
- 签名 dry-run 出现 UNSIGNED 降级：停 release-signing，红队介入。
- 文档声明无证据：停 docs-truth。
- 门禁被降阈值/标 ignored：停 qa-gates。
- 集成树数字与本文不符：停下补 R4 复核，不得用分支数字或估算值填表。

## 5. 周期出口（ST6→ST9）

本周期只有全部满足才可切 RC（勾选状态按 2026-12-19 实测；`NOT_RUN` 不算勾）：

- [x] 5 个工作包各自通过 ST6，证据可复现。（五包均已进入集成树，ST6 是其前提）
- [x] ST7 集成按 `core → visual → qa → docs → signing` 顺序完成。（产物 = `d4836202`）
- [ ] 全量测试、smoke、golden、四档 DPI、三主题通过。（云端可跑部分已完成；**四档 DPI / 三主题 / 真机 smoke 为 `NOT_RUN`**，缺 Win11 真机）
- [x] ST8 红队无代码否决；无补丁/特例/兜底；文档无虚报。（R4 唯一发现是本文件数字与阶段陈旧，本版已修，待复核）
- [ ] ST9 签名、时间戳、SBOM、安装/卸载 smoke 通过。（全部 `NOT_RUN`）
- [ ] 回滚包与发布说明就绪。（未产出）

当前勾选数：**3 / 6**（第 3 项为部分完成，因真机项 `NOT_RUN` 不勾）。

## 6. TPT 参照（不是工作包）

| 项 | 值 |
|---|---|
| 路径 | `docs/parity/typora-parity-tree.md` |
| 版本 | TPT v0（内容引用以 blob 为准，不引用 commit） |
| 引用方式 | `docs/parity/typora-parity-tree.md`，blob `9a5e8d4fb40bdfa9c3346b72f51d073c31293648`（`git ls-tree HEAD docs/parity/typora-parity-tree.md` 可复算）；引入来源见 `docs/parity/coverage.md` 的 R6 补丁记录 |
| 不引用本地 commit | 旧文以「沙箱本地 commit」标识 TPT 版本；该对象不在本仓库对象库内，标识已作废。需要版本定位时用上述 blob 或 `git hash-object` 校验；禁止引用未推送的哈希 |
| 基线 | `main` `7ca5f82` |
| 角色 | 阶段 2 需求参照/覆盖基线 |
| 本周期使用方式 | 只用于需求来源与验收参照；不映射工作包状态 |

规则：

1. TPT 更新（新文档、新证据、叶子修正）**不触发本项目阶段变化**。
2. 只有需求变更（用户决策、竞品行为改变产品目标）才触发 ST2→ST3。
3. 本文不再维护 `leaf-state`，也不把 TPT 的 `parity/partial/missing` 当作工作包完成度。

## 7. Linux P2-0 例外与 WIP 记账（协调者代签，用户可否决）

本节是 X1/X2/X3 裁决在 canonical 周期的记账位置，与 `linux-port-st0.md` §6 同源；两者冲突时以本节为准。

| # | 裁决 | 记账 | 不变项 |
|---|---|---|---|
| X1 | Linux P2-0 可在 P1 ST9 关闭前启动（书面例外） | 例外生效日 2026-12-19；范围仅限「事实基线 + 可构建/可打包骨架 + 云端可判定验收」 | **P1 ST9 保持 open**，不得宣称 P1 完成；release 仍 fail-closed；Linux 产物不发布、不改 README 的 Windows-only 声明、不进入 P1 的 ST7 集成顺序 |
| X2 | Linux 使用独立 WIP 池 ≤3，与 P1 分账 | P1 五个包已退出 ST5（ST5 占用 0/5）；Linux 槽位占用：同时最多 3 个包，波次见 `linux-port-st3.md` §1 | P1 的 ST6 验证能力优先；Linux 包不得占用 P1 的验收资源 |
| X3 | `linux-port-*.md` 是阶段产物，不是新的生产线定义 | 本文件与 `icm-project-pipeline.md` 仍为 canonical；Linux 文件只实例化 ST0–ST3 字段 | 不新增阶段、不改 ST0–ST10 定义、不建 stage 目录 |

**签署方式**：协调者代签（2026-12-19），依据「授权云端自行决策 + 用户要求 Linux 先行」；**用户可否决**，否决后本节记录作废、Linux 线回 ST0 PARTIAL，且已产出的 Linux 包全部停在 ST5 之前。

**周期口径**：本周期（P1）出口判据不变（§5）；Linux P2-0 的出口判据在 `linux-port-st3.md`，两者**不得合并计算**，也不得用 Linux 绿替代 P1 的任何门。

## 8. 修订记录

| 日期 | 修订 | 触发 | 说明 |
|---|---|---|---|
| 2026-12-18 | 首版（ST5 实现完成） | P1 五包完成实现 | 记录 5/5 WIP 与 ST6 队列 |
| 2026-12-19 | 阶段改为实际 ST8/ST9 状态 | ST8 R4 发现本文件仍停在 ST5 | §0/§1/§2/§4/§5 全部按证据改写：ST6/ST7/ST8 完成、ST9 open、RC 未切；§2 保留 ST5→ST8 历史留档并新增 §2.0 ST9 未闭项 |
| 2026-12-19 | diff 数字改为双口径 | R4 发现 qa-gates 写 12 files 实为 26、visual-tokens 写 +2594 实为 +4984 | §1 拆成「上游分支 diff（本机可复算）」与「集成树归属（R4）」两列；**当时**合计按 `b1dcd366` = 414 files / +20511 / −4434（历史值）；差额来源写明，禁止相加或混用；未回填项标「待按树复算」并给出复算命令 |
| 2026-12-19 | 移除沙箱本地 commit 引用 | 该对象不在库内 | §6 改用 TPT blob `d30e844e…` 定位版本，并写明「禁止引用未推送哈希」 |
| 2026-12-19 | §7 保留 | X1/X2/X3 裁决 | Linux P2-0 例外、独立 WIP ≤3 记账不变；§4.3 的 Linux 条目同步指向 §7 |
| 2026-12-19 04:15 | 树号更新到 R10 `34159bd2` | R10 复核（`st6-lw01`）在带链接器环境产出新树 | 当时最终树为 **`34159bd2` = 416 files / +20751 / −4438**（7ca5f82→R9→LW-01 增量复算）；`b1dcd366` = 414 / +20511 / −4434 标为更早快照。**本行为 R10 历史值** |
| 2026-12-19 | 树号更新到 R13 `d4836202`（R8 硬化） | R13 树（= R11 + LW-03/02 代码 + 合并 docs）成为当前最终树 | 当前最终树改为 **`d4836202` = 426 files / +21625 / −4440**（`git write-tree` 复算一致）；`fcc754c8` = 416 / +20803 / −4440 降为 **R11 历史**；`34159bd2`（R10）、`b1dcd366`（R4）继续作历史；数字以 `FINAL-STATE.md` 为单一事实源 |
| 2026-12-19 | 树号更新到 R11 `fcc754c8`（R12 收口，历史） | R11 树（= R10 + V-1 `6704c669`）为当时最终树 | 当时最终树 **`fcc754c8` = 416 files / +20803 / −4440**；本行为 R11 历史值 |
| 2026-12-19 | 树号更新到 R14 `db5f89fe`，并停写 40 位哈希 | R9 复核 B1/文档冻结项 | 当前最终树 **`db5f89fe` = 427 files / +21786 / −4440**（`bash tools/ci/final_state.sh 7ca5f82 db5f89fe` 实测）；`d4836202`（R13）降为历史；此后树号/规模一律引用脚本输出与 `FINAL-STATE.md`，docs 内 40 位哈希由 `docs/qa/known-hashes.txt` + `docs_policy` 第 13 条断言守护 |
| 2026-12-19 | 树号更新到 R23（本机 `d795979`），停写轮次表 | 云端 R23 交接包落库，项目以本机树为新起点 | 集成树改为 **R23**：`bash tools/ci/final_state.sh 7ca5f82 HEAD` 原文见 `FINAL-STATE.md` §0（481 files / +34467 / −6819 / tree_files 2390）；本文件删除 R14 轮次表，改为一律引用 `FINAL-STATE.md`；§3 缺口按「云端无 MSVC / 本机无 WSL」分环境改写；§4.1 目标树改 R23 |
