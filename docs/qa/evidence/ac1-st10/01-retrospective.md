AC-1 审美周期 · ST10 复盘（01）
================================
日期：2026-12-20
结案对象：AC-1（Calmly Writer + Script + Online 参照审美周期），ST0–ST10
结案形态：**内部候选 + fail-closed，未发布**（无代码签名证书）

## 1. 交付结果
| 交付 | 落点 | 证据 |
|---|---|---|
| chrome 出场/退场（顶+底同时、1 s 延迟、入场 ≤120 ms、`Esc Esc` ≤500 ms 召回、静息命中区 0、命中=绘制） | `chrome/mod.rs`、`app/frame.rs`、`chrome/paint.rs` | `ac1-st7-f01/02-gates.txt`、probe 10/0 |
| 启动态修正（F-01）：指针 `(0,0)` 不再被当作在命中带 | `app/state.rs`、`frame.rs`、`qa.rs` | `ac1-st5-f01/01-fix.txt`、`ac1-st6-f01/01-st6-verification.md` |
| 焦点压暗闭集 `{28,40,48}%`、默认 40%、三主题 × 三档 ≥3.0:1、单层遮罩 | `tokens.rs`、`theme/config.rs`、`paint/mod.rs`、设置行 | `ac1-st6` 矩阵、`theme_matrix_tests` |
| 视图菜单「文档统计」+ 状态栏摘要 | ~~`interaction_menu/dispatch.rs`、`i18n`~~ → 用户裁定 2026-12-20 移除菜单项（底栏常驻统计已足够），菜单动作 41→40 | `chrome/tests.rs`、`app_tests/chrome_ui.rs` |
| 内部 RC `3.1.5-rc.1`（SBOM/侧车/record/回滚物） | `release-bundle/veil-v3.1.5-rc.1/` | `ac1-st9/03-st9-report.md` |
| 发布门 | **fail-closed**：无证书 `SIGNING REQUIRED` exit 1 | `ac1-st9/01-failclosed.txt` |

## 2. 质量事件时间线（只列影响结论的）
| 阶段 | 事件 | 处置 |
|---|---|---|
| ST5 实现 | P55 在浅色主题合成仅 2.60–2.81:1（K4） | 用户裁定新增 P48，闭集收窄为 `{28,40,48}` |
| ST6 首轮 | ①§十二 2/3/5 追溯缺口 ②单层遮罩用例空跑（空文档无可压暗块） | 补追溯 + 改用 PARAS/`clear_notice`，本地突变变红后重验 |
| ST7 首轮 | 冒烟 `close-timeout` | 复现定因：环境注入 `Character("0")`；判 NOT_RUN 并留复现命令 |
| ST8 首轮 | **否决**：F-01 启动态 chrome 常驻（S-1 盲区）；F-02 章程 55% | 退回 ST5 修 F-01，文档同批同步 |
| ST6 复核（F-01） | **首轮 FAIL**：V1/V2 守卫断言恒绿、V3 真实 `CursorMoved` 无门禁 | 补真实事件门禁 + 可判别守卫断言，M1/M2/M3 逐一变红后 PASS |
| ST7 复集成 | 全绿 + 冒烟 PASS（436 ms） | 首轮环境阻塞闭环 |
| ST8 复验 | 放行（附条件）：F-01 真闭环、发布链自洽 | 条件 G-01 |
| ST9 | G-01 版本号冲突 → `3.1.5-rc.1`；无证书 → fail-closed | 内部 RC `375d5833019cad7e`，未发布 |

## 3. 根因归纳（四类，均为「证据」而非「审美判断」问题）
1. **门禁先设前置再断言 ⇒ 启动路径盲区**：F-01 的所有用例都先 `set_pointer`，真实启动态无人覆盖。
   → 规则：每条交互态断言必须配一条「不设前置」的启动态版本。
2. **断言共享同一时限来源 ⇒ 恒绿**：1 s 守卫与 chrome 离场期限同源，M3 突变不红。
   → 规则：不同机制不得共享同一 deadline 作为唯一候选；突变必须能指出「是哪一个机制满足的」。
3. **门面绕过真实入口 ⇒ 接线无覆盖**：`qa::set_pointer` 越过 `CursorMoved`。
   → 规则：凡「真实事件 → 状态」的接线，必须有经真实 `WindowEvent` 的用例。
4. **文档先行于实现 ⇒ 声明 > 证据**：章程 S-3 仍写 55%、登记表写「未实现」。
   → 规则：实现批次必须同批改声明；`docs_policy` 只能兜住可机械校验的部分。

附：发布流程对**环境注入**敏感（`Character("0")` 非确定性），已在 ST7/ST9 两次留痕，按环境风险登记，不冒充产品通过。

## 4. 遗留 NOT_RUN 与风险接受
| 项 | 状态 | 接受方式 |
|---|---|---|
| Authenticode 签名 / RFC3161 时间戳 / SmartScreen | NOT_RUN | fail-closed：保持 unsigned-beta，不发布、不打 tag |
| 安装/卸载/升级 smoke | NOT_RUN | 用户裁定本机不执行；重入 ST9 时补 |
| 真机 150% DPI / Mica 截图 | **已完成（2026-12-20）** | [`dpi-150/`](../ac1-st9/dpi-150/03-readme.md)：`GetDpiForWindow=144`，浅/深两主题窗口截图 |
| S-6 五名非作者走查 | NOT_RUN | 登记表 R-25 标注；不通过按 §C6 整包回退 chrome 出场策略 |
| 上一版本发布包可用性 | NOT_RUN | 以 tag 源码可重建 + 当前 bundle 作对照 |
| 4 条 ignored 像素探针、`present_to_window_requires_real_surface` | NOT_RUN | 需真窗口/HWND，CI 外手工取证 |
| 环境红 `shell::…second_window_failure_*` | 非确定性 | 多轮 4 次全绿、1 次红；记录原始 left 值，不复述为产品缺陷 |

## 5. 结案口径
- AC-1 **以内部候选 `v3.1.5-rc.1` 结案**：全部审美判据有像素/状态机/像素矩阵证据；
  chrome 出场与压暗两条主线均满足契约 v4.1，且证据链经两轮红队（否决→放行）。
- **未发布**：`release_ready=false`、`signing=unsigned-beta`，既有 tag 未移动。
- 重入 ST9 的条件：①提供证书与时间戳环境；②补安装/卸载 smoke；③`release_ready=true` 后才允许发布。
- 下一周期建议（不在 AC-1 内）：S-6 走查、真机 DPI/Mica 取证、签名基建。

## 6. 复盘数据
- 集成基线：`2ef0cd3`（全量 `cargo test --workspace` exit 0；veil-ui lib 1565/0；probe 10/0 + 9/0）。
- 体积：RC 14,579,200 B（≤14 MiB）；启动：ST7 436 ms / ST9 765 ms（≤1000 ms）。
- 发布链：record build/smoke/archive/checksum 全 passed；SBOM 362 == `Cargo.lock`。
- 提交序列（7 位，未 push）：`2331ae6` → `340d9fa` → `5ad3163` → `2ef0cd3` → `31101c8` → 版本 bump → `09ee702`。
