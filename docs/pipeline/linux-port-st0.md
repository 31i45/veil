# Linux 平台线 ST0 · 章程与边界

> 阶段：**ST0 章程与边界**（依据 `docs/pipeline/icm-project-pipeline.md` §3「ST0 · 章程与边界」）
> 基线：`main` `7ca5f82`（v3.1.5）；本文件首批落库时所在提交见 §10
> 状态：**PASS（协调者代签，用户可否决）** —— 五问已齐备；§6 的 3 项例外已裁决并留档（协调者代签 2026-12-19，依据用户「授权云端自行决策 + Linux 先行」；用户保留否决权，否决即回 PARTIAL）
> 本文件不写任何实测数字：Linux 事实基线唯一居所为 [linux-port-gap.md](linux-port-gap.md)（ST1），路线图唯一居所为 [linux-port-st3.md](linux-port-st3.md)（ST3）

---

## 0. 阶段口径修正说明（先读）

本文件的前一版把 ST0 当作「可行性报告」。按 R6 合入的生产线文档，**ST0 是章程与边界，不是可行性**；可行性属 **ST1 事实基线与架构**。已按阶段定义重排：

| 内容 | 旧位置 | 现位置 |
|---|---|---|
| 定位 / 非目标 / 决策权 / 成功标准 / 发布边界 | 无（缺失） | **本文件（ST0）** |
| 环境、工具链、构建、运行、性能、测试、NOT_RUN、平台耦合全景、可复用抽象、打包与 CI 现状 | 本文件 §2–§8 | [linux-port-gap.md](linux-port-gap.md)（ST1） |
| P0/P1/P2 收敛成的可执行包、里程碑、发布列车、风险登记、回退 | 本文件 §9 + gap §3–§7 | [linux-port-st3.md](linux-port-st3.md)（ST3） |

生产线约定照抄、不改：阶段是顺序与门禁，**不是目录**（`icm-project-pipeline.md:71`）；一事实一居所（§1.3）；未执行一律写 `NOT RUN`，不冒充已验证。

---

## 1. 为谁（定位）

| 项 | 章程 |
|---|---|
| 用户 | Linux 桌面用户（x86_64，X11 或 Wayland，GNOME/KDE/XFCE 级完整桌面） |
| 交付形态 | `deb` / `rpm` 包（apt / dnf 可安装），单二进制 + 桌面项 + 图标 + MIME 关联 |
| 与主线关系 | **Linux 是 P2 平台线**；Win11 首发（P1）仍是发布主线，Linux 不改变 P1 的产品形态 |
| 云端先行的理由 | 云端 Win11 VM 只能 TCG、无 Mica/GPU/真实 DPI，P1 的真机证据在云端不可得；Linux 云端的构建/开窗/排版/输入**可判定**，先把可判定部分做掉，避免空转 |
| 不服务的场景 | 无头服务器、容器内长期运行、只读文件系统、无 fontconfig 的最小系统（这些只作为**验证环境**，不是产品目标） |

## 2. 不做什么（非目标）

| 非目标 | 理由 |
|---|---|
| 不宣称「超越 Typora」 | 超越只由同机盲测（n≥40、偏好率 ≥60%、Wilson 95% CI 下限 >50%）与真机证据判定；Linux 线当前只有功能与像素证据，**没有盲测**，任何「碾压/最强」表述禁止出现在代码、文档、发布说明 |
| 不做跨平台像素级复刻 | 字体度量不可移植；`docs/design/visual-contract.md` 的像素 golden 只能同平台比对，跨平台只比结构（行数、块高、断行） |
| 不做 Mica/亚克力等 Windows 合成特效的等价物 | Linux 无对应系统材质；不发明「伪磨砂」 |
| 不做 WebView、账号、遥测、自动更新 | 与主项目边界一致（`README.md` §Platform boundary、`PRIVACY.md`） |
| 不引入 GPU 渲染 | ADR-011 延期；`Cargo.lock` 中 wgpu 计数 0；Linux 继续走 softbuffer 软件呈现 |
| 不做无障碍扩展 | 与当前项目范围一致（`docs/review/accessibility-scope-and-limits.md`） |
| 不新增应用内图标资产 | `docs/design/visual-contract.md` §九；**豁免**：桌面/安装包图标（`hicolor` 多尺寸 PNG + SVG）属发行资产，不是应用内图标系统 |
| 不支持 ARM64 / macOS / 移动端 | 本线只做 x86_64 Linux；其余平台需另立章程 |

## 3. 谁拍板（决策权）

| 决策 | 拍板人 | 工程师的权限边界 |
|---|---|---|
| 开/停 Linux 平台线、例外裁决（§6） | 产品负责人（用户） | 只能提出并记录，不得自行放行 |
| 平台能力取舍（例如「Linux 打印首发做不做」） | 产品负责人 | 给成本、风险、证据缺口，不替产品决定 |
| 视觉数值与契约修改 | 产品 + UX/视觉 | **必须先改 `visual-contract.md` 再改代码**；不得在实现里私改 token |
| 架构改动（新增端口/依赖/分层） | 架构（内核/渲染） | 必须有 ADR；不得用 `#[cfg]` 兜底替代设计 |
| 性能预算与门禁阈值 | 渲染与性能工程师提案，产品签核 | **禁止下调阈值换绿**；变更必须记录口径与理由 |
| 验收判定（PASS / FAIL / NOT_RUN） | QA | 工程师不得自评通过；`NOT_RUN` 不得改写为 PASS |

## 4. 什么算成功

Linux 线本周期（P2-0）成功的**唯一判据**是「ST3 冻结的验收矩阵全绿且证据可复算」，具体：

1. **可构建**：Linux 上 `cargo build --workspace` 零错误、`cargo clippy --workspace --all-targets -- -D warnings` 零警告（X11-only / Wayland-only / 双后端三种 feature 组合）。
2. **可打包**：`deb` 与 `rpm` 可在干净容器安装、启动、卸载；`desktop-file-validate`、`appstreamcli validate` 通过；依赖清单由 `ldd` 实测而非猜测。
3. **可判定项全 PASS**：ST3 验收矩阵中「Linux 云端可判定」列全部 PASS，且每项有命令 + 原始输出。
4. **不可判定项全部登记**：必须回 Win11 真机 / 必须真实 Linux 桌面的项，全部带 owner、判定条件、当前 `NOT_RUN`。
5. **不越界声明**：README 与发布说明在拿到真机与盲测证据前，不出现「Linux 已支持」「超越 Typora」类断言。

**不构成成功**：测试变绿但无真机复现；功能数量增加；自评「手感更好」；云端 Xvfb 截图替代真实桌面验收。

## 5. 什么绝不发布

| 绝不发布 | 依据 |
|---|---|
| 任一 ST6 未通过的包进入产物 | `icm-project-pipeline.md` §4.2 禁止 ST5→ST8 |
| 把 `NOT_RUN` 写成 PASS 的文档/发布说明 | 同上 §4.3 第 9 条（文档虚报 → 回 ST4/ST5） |
| 下调阈值、`continue-on-error`、把真实失败标 `ignored` | `qa-gates` 硬化后的门禁条款 |
| 用「再加一层 `#[cfg]` 兜底」掩盖平台差异的实现 | 用户既定质量规则（不允许补丁/兜底掩盖问题） |
| 未通过 ST8 红队、未过 ST9 的 Windows 产物 | P1 发布门 |
| 未验证依赖清单的 Linux 包；未做安装/卸载 smoke 的包 | 本文件 §4.2 |
| 任何 Linux 包发布到公开渠道 | 本周期**只做本地 commit，不 push、不创建 release/tag** |

## 6. 例外与冲突裁决（**已裁决：协调者代签，用户可否决**）

生产线文档与本线存在 3 处硬冲突。裁决已记录如下；签署方式为**协调者代签**（依据用户「授权云端自行决策」且明确要求 Linux 先行），**用户保留否决权**——任一条被否即回退为冲突状态、本文件回 PARTIAL。

| # | 冲突点 | 原文 | 裁决（2026-12-19，协调者代签） |
|---|---|---|---|
| X1 | P1 未过 ST9 不得启动 P2 | `icm-project-pipeline.md` §ST3 check、§ST9；`current-cycle.md` §4.3 | **批准书面例外**：Linux P2-0 可在 P1 ST9 关闭前启动。**P1 ST9 保持 open，不得因此宣称 P1 完成**；release 仍 fail-closed；Linux 产物在 P1 ST9 通过前不发布、不对外声明支持 |
| X2 | ST5 WIP = 5/5 已满 | `icm-project-pipeline.md` §5.1、§5.3；`current-cycle.md` §0 | **批准**：Linux 使用**独立 WIP 池 ≤3**；P1 五个包已退出 ST5，不占 Linux 槽位。占用与例外已记入 `current-cycle.md` |
| X3 | 「物理上只有 `docs/pipeline/` 两个文件」 | `icm-project-pipeline.md:71` | **批准**：`linux-port-*.md` 是**阶段产物**，不是新的生产线定义；canonical 仍是 `icm-project-pipeline.md` + `current-cycle.md`；不新增阶段、不改 ST0–ST10 定义 |

**签署记录**

| 项 | 内容 |
|---|---|
| 签字 | 协调者代签（2026-12-19） |
| 授权依据 | 用户授权云端自行决策；用户明确要求 Linux 先行 |
| 保留权利 | **用户可否决**；否决即 X1/X2/X3 回到未裁决状态，本文件回 PARTIAL，ST3/ST4 入口失效 |
| 记账位置 | `docs/pipeline/current-cycle.md` 的「Linux P2-0 例外与 WIP 记账」节（与 P1 周期同源，防两套口径） |

**裁决后的硬约束（不因例外放宽）**：P1 ST9 open 期间，Linux 线只产出「事实 + 骨架 + 可判定的验收」；不得发布、不得改 README 的 Windows-only 声明、不得把 Linux 包送入 P1 的 ST7 集成顺序。

## 7. 可行性判定摘要（结论在 ST0，数字在 ST1）

| 项 | 结论 | 证据位置 |
|---|---|---|
| 是否允许开 Linux 线 | **GO（有条件）**：可构建（1 文件 3 行 cfg 边界修正后）、可开窗（X11 + Wayland）、可排版（中文/表格/代码/公式/emoji）、可输入（键入 + 剪贴板） | ST1 §3–§5 |
| 阻断级缺陷 | 当前 HEAD 有 3 个编译期硬错误；Mermaid 图内文字全空；JPEG/WebP 不显示；打印/PDF 不支持；无单实例；界面语言恒中文 | ST1 §3、§5、§6 |
| 性能 | Linux release 首帧中位 **324.0 ms**，超 Windows 门禁（<100 ms）3 倍以上；增量集中在字体全量扫描与窗口创建 | ST1 §4 |
| 测试可移植性 | `veil-core` 全绿、`boundary_guard` 13/13 绿；`veil-ui` 13 条失败、`veil-mermaid-offline` 5 条失败（均有归因） | ST1 §6 |

**章程级结论**：Linux 线**允许以 P2-0 形态开线**（受 §6 X1/X2 裁决约束），**不允许**以「Linux 已支持」或「超越 Typora」名义对外表达。

## 8. 本阶段的 WIP / 回退 / 发布节奏

| 字段 | 内容 |
|---|---|
| WIP | 1 份章程（本文件）；禁止并行第二套 Linux 定位 |
| 失败回退 | 退回产品重写章程；不得用路线图（ST3）代替章程，也不得用实测数据（ST1）代替边界判断 |
| 发布节奏 | **不发布**；本阶段不切任何候选、不打 tag、不 push |
| 进入 ST1 的条件 | 五问齐备（PASS）+ X1/X2/X3 裁决（**PASS，协调者代签，用户可否决**） |
| 本阶段 check | 五问逐项可答（PASS）；例外裁决有书面签字（**PASS（代签）**）；无不写「不做什么」的空章程（PASS） |
| 阶段判定 | **PASS（协调者代签，用户可否决）**；用户否决即回 PARTIAL |

## 9. 与其它阶段文档的关系

| 文档 | 阶段 | 与本文的关系 |
|---|---|---|
| [linux-port-gap.md](linux-port-gap.md) | ST1 事实基线与架构 | 提供本文 §7 的所有数字；本文不复制其数据 |
| [linux-port-st2.md](linux-port-st2.md) | ST2 需求输入 | 把本文 §2 非目标与 §4 成功标准落成字段完整的需求登记表；R-00 因此关闭 |
| [linux-port-st3.md](linux-port-st3.md) | ST3 路线图与发布计划 | 把 ST1 的缺口收敛为里程碑与工作包；范围不得超出本文 §2 的非目标 |
| `icm-project-pipeline.md` | 项目阶段机（canonical） | 本文只实例化 ST0 字段，不修改阶段定义 |
| `current-cycle.md` | 当前 P1 周期（canonical） | X1/X2/X3 裁决已回写其中「Linux P2-0 例外与 WIP 记账」节，保证两个周期口径一致 |

## 10. 变更记录

| 日期 | 变更 | 说明 |
|---|---|---|
| 2026-12-19 | 首版（作为「可行性报告」） | 阶段口径错误：把 ST0 当可行性 |
| 2026-12-19 | 重排为 ST0 章程与边界 | 依 R6 生产线文档；实测内容迁往 ST1，包与路线图迁往 ST3；新增 §6 例外裁决（当时 PENDING） |
| 2026-12-19 | §6 裁决落档，状态 PARTIAL → PASS | X1 批准书面例外（P1 ST9 保持 open、release fail-closed）；X2 独立 WIP 池 ≤3；X3 平台线文档为阶段产物。**协调者代签，用户可否决** |
