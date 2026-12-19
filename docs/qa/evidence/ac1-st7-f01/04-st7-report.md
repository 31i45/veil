# AC-1 ST7 复集成报告（04）

- 版本：veil `3.1.5`
- HEAD：`5ad3163`（F-01 修复 `2331ae6` + 门禁补强 `340d9fa` + ST6 证据）
- 日期：2026-12-19
- **裁决：PASS（全绿）** —— 全量测试 exit 0、启动冒烟 PASS、体积与启动预算达标。

## 1. 出口判据
| 判据 | 实测 | 结论 |
|---|---|---|
| `cargo test --workspace` | exit=0；veil 307、veil-core 419、mermaid 30、veil-ui **1565/0**、probe 10+9、golden HTML 5 | PASS |
| fmt / clippy | exit 0 / exit 0 | PASS |
| 跨工作流回归 | 骨架未变（打开/编辑/大纲/表格/导出/打印/设置/主题），新增 F-01 启动态与真实 CursorMoved 两条门禁 | PASS |
| 体积 ≤14 MiB | 14,562,304 B（余量 117,760 B） | PASS |
| 启动预算 ≤1000 ms | **436 ms** | PASS |
| `tools/smoke_launch.ps1` | **PASS**（含隔离检查全绿） | PASS |
| 冒烟历史差异 | 首轮 `close-timeout` 归因环境注入 `Character("0")`；本轮同脚本 PASS，闭环 | 已解释 |

## 2. 与首轮 ST7 的差异
1. 首轮唯一未过项是冒烟环境阻塞；本轮同机同脚本通过 ⇒ 环境偶发已用实跑证伪，不需要产品改动。
2. 新增 F-01 修复（启动态指针未知不判命中带）及其两条门禁，均通过。
3. 全量测试本轮无既有环境红（`shell::…second_window_failure_*` 未复现）；该项仍按环境风险登记。

## 3. 证据
| 内容 | 路径 |
|---|---|
| 全量测试日志（exit=0） | [`01-workspace-test.log`](./01-workspace-test.log) |
| 门禁/体积/启动/SHA | [`02-gates.txt`](./02-gates.txt) |
| 冒烟 PASS 与隔离 | [`03-smoke.txt`](./03-smoke.txt) |
| ST6 复核 PASS | [`../ac1-st6-f01/01-st6-verification.md`](../ac1-st6-f01/01-st6-verification.md) |
| F-01 修复说明 | [`../ac1-st5-f01/01-fix.txt`](../ac1-st5-f01/01-fix.txt) |

## 4. 遗留 NOT_RUN
真机 150% DPI / Mica / 字体回退截图、S-6 五名非作者走查、签名/SBOM/回滚包（ST9 发布门）。
以上均未冒充通过；ST8 红队复验时须继续如实登记。

## 5. 结论
ST7 复集成**全绿**，可进入 ST8 红队复验（同一 checklist 逐条关闭 F-01/F-02 并复核发布链）。
