AC-1 ST7 跨工作流回归矩阵（HEAD 278e3b4）
==========================================
口径：`cargo test --workspace --no-fail-fast` 全绿日志（[`01-workspace-test.log`](./01-workspace-test.log)）中
通过用例的**用例名匹配计数**；括号内为承载该工作流的关键套件。计数用于证明"有覆盖且全绿"，
不作为复杂度指标。唯一红为既有环境注入红（见 03 §唯一失败）。

| 工作流 | 通过用例数 | 关键套件 |
|---|---|---|
| 打开 / 编辑（含打字、光标、撤销重做、持久化） | 406 | veil-ui lib `app_tests::render`（幂等/回放/撤销字节一致）、`persist_state_machine_invariants_hold_after_any_sequence`、veil `tests/real_documents` |
| 大纲 | 19 | veil-ui lib `outline` 用例；outline 面板命中/跳转 |
| 表格 | 167 | veil-ui lib `table` 用例；`replace_table_block` 门面（脏标/撤销/光标同源） |
| 导出 HTML | 131 | veil lib `export`（离线 mermaid 自包含）、`tests/syntax_matrix`（golden HTML 5 例 / 475 s） |
| 打印 PDF | 28 | veil lib `print` / `platform::pdf_layout`（离线 mermaid 走本地图片） |
| 设置 | 49 | veil-ui lib `view::settings`（含 FocusDim 28→40→48 循环与 `48%` 显示）、`theme::config` roundtrip |
| 主题 | 105 | veil-ui lib `theme` 用例；`tests/boundary_guard` 13；`probe_pixel_baseline` 9（三主题 × 四档 DPI）；`theme_matrix` 48 条 PROBE |
| 启动 / 关窗 | — | `tools/smoke_launch.ps1` → **NOT_RUN**（环境注入，见 02）；启动预算 190 ms ≤ 1000 ms 已实测 |

## 集成关注点复核
1. **核心入口一致性**：`MenuAction::DocumentStats` 只在 `interaction_menu/dispatch.rs` 消费，
   统计走 `status_stats(words,line,col)`，无第二份实现（`chrome_ui` 用例覆盖）。
2. **视觉令牌单一真源**：`tokens::focus_dim_alpha(percent)` 被设置页、压暗绘制、矩阵断言三处共用；
   矩阵断言与闭集逐字节相等（EP-2 突变 C 曾红）。
3. **编号/文案**：`i18n` 中英各一条 `MenuViewDocumentStats` / `SettingsFocusDim`，`docs_policy` 17 例绿。
4. **无新增依赖 / 无网络**：Cargo.lock 未变；`syntax_matrix` 的离线 mermaid 断言绿。
5. **体积**：14,562,304 B（余量 117,760 B）；fmt / clippy 均 exit 0。
