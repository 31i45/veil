# Veil 对抗审计台账（2026-11-29）

> 对应 spec：`.trae/specs/harden-veil-via-adversarial-audit/`。
> 性质：多组专家并行审计 + 交叉对抗复核。每条结论必须有可复现证据；
> 未处理项不得留白，必须落到 `CLOSED` / `ACCEPTED` / `REJECTED` 之一。
> 本文件随各审计组提交增量更新，最终由收口 Task 合并为完整台账。

## 0. 基线（审计开始时冻结）

| 项 | 值 |
|---|---|
| HEAD | `60623a4 docs: close UI split spec and refresh baselines` |
| 版本 | 3.1.1（不改） |
| veil 测试 | 288 passed / 1 ignored |
| veil-core 测试 | 377 passed / 1 ignored |
| veil-ui 测试 | 1483 passed / 14 ignored |
| veil-mermaid-offline 测试 | 29 passed / 1 ignored |
| boundary_guard | 13 passed |
| CommonMark / GFM | A 652/652、B 精确 630、规范化 631、C/D 650；GFM A/C/D 23、规范化 23（上一轮实测，本轮回归复核） |
| README / 版本 / NOT RUN | 中英 README 未改；NOT RUN 清单未改 |
| probe-gate | **FAIL**：`platform::pdf_layout::tests::layout::generate_wave4_sample_pdf` 读取 `.trae/specs/wave4-pdf-fidelity/evidence/sample.md` 失败（`Os { code: 3, kind: NotFound }`），cargo 退出 101；其余 17 条 ignored 探针因 cargo 中止未执行。归档：`docs/qa/probe-gate-2026-11-29.md`。**未改写为 PASS**。 |

### 0.1 风险站点库存（产品源码；排除 `tests/`、`app_tests/`、`tests.rs`、`*_tests.rs`）

统计口径：按正则计数（`unwrap()`、`expect(`、`unsafe {`、`&ident[..]` 字符串字节切片）。

| 指标 | 数量 |
|---|---:|
| 产品源码文件（含风险点） | 104 |
| `unwrap()` | 503 |
| `expect(` | 206 |
| `unsafe {` | 107 |
| 字符串字节切片 | 302 |

高密度文件（前 10，完整清单见 `target/audit/inventory.txt`，由 Task 1 生成）：

| 文件 | unwrap | expect | unsafe | slice |
|---|---:|---:|---:|---:|
| `crates/veil-ui/src/editor/caret.rs` | 110 | 2 | 0 | 0 |
| `crates/veil-ui/src/editor/apply.rs` | 89 | 12 | 0 | 5 |
| `crates/veil/src/platform/http.rs` | 22 | 3 | 17 | 11 |
| `crates/veil/src/platform/print.rs` | 11 | 0 | 39 | 0 |
| `crates/veil/src/platform/mod.rs` | 41 | 1 | 0 | 0 |
| `crates/veil-core/src/session.rs` | 34 | 3 | 0 | 2 |
| `crates/veil/src/platform/ipc.rs` | 15 | 3 | 12 | 6 |
| `crates/veil-ui/src/view/table_strategy/mod.rs` | 24 | 10 | 0 | 1 |
| `crates/veil/src/lib.rs` | 21 | 12 | 0 | 2 |
| `crates/veil/src/platform/pdf/mod.rs` | 7 | 25 | 0 | 1 |

## 1. 审计口径

- **严重度**：P0 数据丢失/崩溃/可利用安全面/静默错误输出；P1 用户可见错误/跨表面不一致/突破性能预算；
  P2 边缘缺陷或证据缺口（修复或书面接受）；P3 文档/登记/卫生。
- **证据类型**：回归测试、可复现命令输出、二进制/字节对比、日志或截图。
- **关闭状态**：`CLOSED`（测试名 + 提交）、`ACCEPTED`（理由 + 可观察重开判据）、`REJECTED`（证据不足说明）。
- **修复纪律**：禁止新增 allowlist/特例、放宽或删除门禁、修改既有断言/金样/基线、`unwrap_or_default` 静默兜底、
  字符串错误回潮、改 NOT RUN、改版本号、push/Release。

## 2. 覆盖矩阵

| 输入/输出面 | 归属组 | 证据类型 |
|---|---|---|
| Markdown 文件（CommonMark/GFM、嵌入子文档、IR） | G1 | 一致性门禁 + 差分 + 回归测试 |
| HTML 净化 / 实体 / 脚注 / 表格 | G1 | 单测 + 字节断言 |
| 光标/选区/IME/撤销/表格编辑/查找替换 | G2 | 状态机单测 + 交互回归 |
| 菜单/命令面板/设置/自动保存/恢复/外部修改/IPC | G2 | 单测 + 状态断言 |
| 缓存失效 / 长文档 / 超大块 / 历史面板 | G3 | 性能探针 + 一致性属性测试 |
| 图片解码 / 远程图片 / QuickJS 资源上限 | G3 | 上限断言 + 中断测试 |
| 本地/远程图片、配置 TOML、callouts JSON、恢复文件、IPC 帧 | G4 | 恶意/损坏输入回归 |
| 文件路径（相对资产迁移、只读、符号链接） | G4 | 路径用例 |
| HTML/PDF/打印产物、字体、主题对比度、DPI | G5 | 字节级断言 + 视觉契约测试 |
| 剪贴板 | G2（状态）/ G4（内容安全） | 端口替身 + scheme 净化 |

各组至少 6 个具名审计面，见对应 Task 的执行记录。

## 3. 发现台账

> ID 规则：`G<组>-<两位序号>`。状态列只允许 `CLOSED` / `ACCEPTED` / `REJECTED` / `OPEN`（收口时必须清零 OPEN）。

| ID | 组 | 严重度 | 标题 | 最小复现 | 实际/期望 | 根因 | 修复与回归测试 | 状态 |
|---|---|---|---|---|---|---|---|---|
| G5-01 | G5 | P1 | probe-gate 在干净工作区不可运行：证据生成测试依赖被 `.gitignore` 排除的 `.trae/specs/wave4-pdf-fidelity/evidence/sample.md` | `pwsh -NoProfile -File tools/verify/probe-gate.ps1` | 实际：panic（NotFound），exit 101；期望：门禁可运行并给出确定结论 | 测试夹具放在不可版本化的路径；缺失时 panic 而非 SKIP | 待 Task 6 修复 | OPEN |

（后续各组在此表追加；分组明细见 §3.x。）

## 4. 对抗复核记录

> 规则：每条 `CLOSED`/`ACCEPTED` 至少一次异组复核；必须记录「重跑证伪 / 修复充分性 / 反例注入」的实际尝试与结果。

| 条目 | 发现组 | 复核组 | 重跑证伪 | 修复充分性 | 反例注入 | 结论 |
|---|---|---|---|---|---|---|
| （待 Task 7 填写） | | | | | | |

## 5. 残余风险与结论

（待 Task 8 填写：按组/严重度/关闭方式统计、残余风险、一句话结论。）
