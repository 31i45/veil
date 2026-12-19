# AC-1 ST7 集成回归报告（05）

- 版本：veil `3.1.5`
- HEAD：`278e3b4`（集成前 `c83fab8` + fmt 提交）
- 工具链：`rustc 1.99.1` / `cargo 1.99.1`
- 集成日期：2026-12-19（Asia/Shanghai）
- **裁决：PASS（AC-1 集成范围）** —— 唯一未过项 `tools/smoke_launch.ps1` 判 **NOT_RUN（环境阻塞）**，
  经用户 2026-12-19 裁定按 NOT_RUN 记账；不宣称"release 冒烟绿"。
- 遗留 `NOT_RUN`：启动冒烟真机补证（ST9/用户桌面）、150% DPI 真机/Mica 截图、S-6 走查、签名。

## 1. 出口判据逐条

| ST7 出口判据 | 实测 | 结论 |
|---|---|---|
| 按固定顺序合入（core → visual → qa → docs） | `2c3223a` core → `2bf0926` visual → `af09e51`/`fe27e29` qa → `47c53b2`/`c83fab8`/`278e3b4` docs | PASS |
| `cargo test --workspace` 全绿 | 除 `shell::…second_window_failure_*`（既有环境注入红）外全绿；见 [`03-gates.txt`](./03-gates.txt) | PASS（单红已归因） |
| `cargo fmt --check` / `cargo clippy -D warnings` | 均 exit 0 | PASS |
| 跨工作流回归（打开/编辑/大纲/表格/导出 HTML/打印 PDF/设置/主题） | 8 条工作流全覆盖且全绿；见 [`04-workflow-matrix.md`](./04-workflow-matrix.md) | PASS |
| golden HTML | `tests/syntax_matrix` 5 例绿（475 s） | PASS |
| 体积 ≤14 MiB | 14,562,304 B ≤ 14,680,064 B（余量 117,760 B） | PASS |
| 启动预算 ≤1000 ms | 190 ms（历史 511/749 亦达标） | PASS |
| `tools/smoke_launch.ps1` | **close-timeout**；pre-AC-1 二进制同样失败 ⇒ 环境阻塞 | **NOT_RUN**（[`02-smoke-not-run.txt`](./02-smoke-not-run.txt)） |

## 2. 唯一失败的归因（重要更正）

`shell::tests::real_event_loop::second_window_failure_real_event_loop_and_native_prompt`
断言左值为 `"0# 原始文档…"`，右值为 `"# 原始文档…"`。ST7 用临时插桩（已回滚）证明：
本机环境在窗口显示后会在**零用户输入**下投递一个真实键盘事件 `Character("0")`，
进程据实写入文档 → 文档变脏 → 冒烟关窗触发"未保存"确认 → close-timeout。

- 同一注入在 ST4 冻结二进制上复现 ⇒ 非 AC-1 回归。
- 该注入同时解释既有 shell 红；ST6 报告中"前缀多 0"的表述在此**更正为环境注入**，不是渲染缺陷。
- 产品行为（脏文档关窗确认）正确；未做任何"丢弃启动输入"的特判（违反红线）。

## 3. 已知差异清单

| 项 | 状态 | 处置 |
|---|---|---|
| 环境注入 `Character("0")` | 可复现、可归因 | 记录在案；真机冒烟补证时复核是否同样出现 |
| `shell::…second_window_failure_*` 红 | 环境注入所致 | 不计入 AC-1；不修改测试期望（会掩盖真实输入丢失） |
| 体积余量 117,760 B | 偏小 | ST8/ST9 不新增依赖；超预算即回 ST7 |
| ignored 用例共 27 条 | 既有（矩阵/诊断占位） | 与 AC-1 无关，不在本轮范围 |
| 真机像素 / Mica / 字体回退 | `NOT_RUN` | ST9/实机补证 |
| S-6 可发现性走查（五名非作者） | `NOT_RUN` | ST9 前完成 |

## 4. 证据索引

| 证据 | 路径 |
|---|---|
| 全量测试日志（exit=101，单红） | [`01-workspace-test.log`](./01-workspace-test.log) |
| 启动冒烟结果与根因 | [`02-smoke-not-run.txt`](./02-smoke-not-run.txt) |
| 门禁复跑（fmt/clippy/workspace/体积/启动） | [`03-gates.txt`](./03-gates.txt) |
| 跨工作流回归矩阵 | [`04-workflow-matrix.md`](./04-workflow-matrix.md) |
| 本报告 | `05-st7-report.md` |

## 5. 结论与下一阶段

AC-1 五个工作包在同一集成分支上按固定顺序合入后：全量测试除既有环境红外全绿，
跨八条工作流回归通过，体积与启动预算达标；启动冒烟因环境注入按键判 NOT_RUN 并留证。
**ST7 出口按"集成绿 + 冒烟环境阻塞记账"达成**，可进入 ST8（候选发布与红队否决）；
RC 前必须补真机冒烟与真机像素证据（ST9/实机）。
