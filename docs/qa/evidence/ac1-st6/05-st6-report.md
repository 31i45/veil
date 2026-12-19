# AC-1 ST6 独立验证报告（05，第三轮 · 终版）

- 版本：veil `3.1.5`
- HEAD：`fe27e29`（三轮：`53cd087` → `af09e51` → `fe27e29`）
- 工具链：`rustc 1.99.1` / `cargo 1.99.1`
- 验证日期：2026-12-19（Asia/Shanghai）
- **最终裁决：PASS —— ST6 出口达成**
- 遗留 `NOT_RUN`：150% DPI 真机窗口截图（含 Mica / 字体回退）、其余三档 DPI 真机切换、S-6 可发现性走查、代码签名/SmartScreen（ST9）

---

## 1. 上下文分离声明

本报告由**未参与任何 AC-1 实现**的独立验证上下文产出（三轮均由同一验证上下文执行）。本上下文没有编写/修改
AC-1 的任何产品代码、测试或设计文档，不接受实现者自证；结论只建立在亲自执行的命令输出、亲自阅读的代码位置、
亲手做的突变反证上。

本轮写操作仅限 `docs/qa/evidence/ac1-st6/` 下证据文件；主工作区 `d:/VSCode/Veil` 未执行任何 cargo 命令，
`CARGO_TARGET_DIR=D:/VSCode/Veil/target` 只作依赖缓存复用（**源码为干净克隆**）。克隆与突变副本 `git status --porcelain` 均核对为空。

## 2. 三轮对照（历史不被覆盖）

| 项 | 第一轮 `53cd087` | 第二轮 `af09e51` | 第三轮 `fe27e29` |
|---|---|---|---|
| 裁决 | FAIL | FAIL | **PASS** |
| clippy | 绿 | 绿 | 绿（12.14 s 真实重编译） |
| `veil-ui --lib` | 1564 / 1（仅既有红） | 首跑 1563/2（+diag 偶发），复跑 5 次 1564/1 | **连跑 2 次均 1564/1（仅既有红，未复现 diag）** |
| `veil --lib` | 307 | 307 | 307 |
| `docs_policy` | 17 | 17 | 17 |
| `probe_pixel_baseline` | 6 passed | 9 passed | **9 passed** |
| 矩阵 PROBE | 48 | 48 | 48（数值三轮逐项相同） |
| 突变 A / B | 红 / 红 | 红 / 红 | **红 / 红** |
| 突变 C（`focus_dim_alpha` 48→P55） | **存活** | 红 | **红** |
| 突变 D（去掉浮层互斥） | —（用例尚不存在） | **不红（空跑）** | **红（2976/480000 像素）** |

三轮各自的失败项：
1. 第一轮：§十二 2（运行期绑定无断言，突变 C 存活）、§十二 3（无断言）、§十二 5（残留无断言）。
2. 第二轮：仅 §十二 3——实现已修（`focus_dim_layer_active`），但用例用空文档，压暗无像素可落 ⇒ 断言空跑。
3. 第三轮：用例改用正文（`fe27e29`），四项突变全部可红，无未通过项。

## 3. 门禁复跑（`02-gates.txt`）

| 命令 | 期望 | 实测 | 结论 |
|---|---|---|---|
| `cargo clippy --workspace --all-targets -- -D warnings` | 绿 | exit 0（12.14 s，`Compiling veil-ui/veil-mermaid-offline/veil` 真实重检） | PASS |
| `cargo test -p veil-ui --lib`（第 1 次） | 1564 passed / 1 failed（仅既有环境红） | `1564 passed; 1 failed; 15 ignored` | PASS |
| `cargo test -p veil-ui --lib`（第 2 次） | 同上 | `1564 passed; 1 failed; 15 ignored` | PASS |
| `cargo test -p veil --lib` | 307 passed | `307 passed; 0 failed; 2 ignored` | PASS |
| `cargo test -p veil --test docs_policy` | 17 passed | `17 passed; 0 failed` | PASS |
| `cargo test -p veil-ui --test probe_pixel_baseline` | **9 passed** | `9 passed; 0 failed; 4 ignored` | PASS |
| `probe_theme_dpi_matrix -- --ignored --nocapture` | 48 条 PROBE | exit 0，PROBE 48 行 | PASS |

既有环境红同一性：`crates/veil-ui/src/shell.rs:633`，`left: "0# 原始文档…"` vs `right: "# 原始文档…"`（前缀多一个 `0`），
失败用例 `shell::tests::real_event_loop::second_window_failure_real_event_loop_and_native_prompt`
——与任务书描述的已知红**逐项一致（同一条）**，不计入本次失败。

`diag::ring_buffer` 偶发：本轮 2/2 未复现；累计 12 次全量 lib 仅命中 1 次（第二轮门禁首跑），
`diag.rs` 不在任何 AC-1 提交内（最近改动 `a24191d`），属既有 flaky（详见 `02-gates.txt`），不改变 AC-1 任何判据。

## 4. 像素矩阵（`03-matrix.txt`）

48 条 = 3 主题 × 4 档 DPI × 4 指标：

| 指标 | 1.0 / 1.25 / 1.5 / 2.0 | 期望 | 判定 |
|---|---|---|---|
| `menu_band_h` | 29 / 36 / 44 / 59 | `30×scale`（±2） | PASS |
| `status_band_h` | 25 / 32 / 38 / 51 | `26×scale`（±2） | PASS |
| `para_pitch` | 42 / 53 / 63 / 84 | `42×scale`（±1，线性） | PASS |
| `body_ink_contrast` | light 16.86 / dark 12.16 / HC 21.00 | ≥4.5 | PASS |

三主题逐档同值（几何只随 scale），与第一、二轮**逐项相同** ⇒ 三轮修复均未改动条带/节距/对比度像素。

## 5. 工作包判定

| 包 | 结论 | 依据 |
|---|---|---|
| **WP-4** | PASS | `qa` 门面 `set_flavor`/`set_scale`/`hit_regions`/`painted_controls`/`chrome_state`/`tick`/`set_pointer`/`press_escape` + 本轮新增 `open_about_modal`/`set_focus_dim`/`focus_dim_percent`/`clear_notice`（`qa.rs:212–230`，均走产品路径）；矩阵 48 条 + 非 ignored 可红断言齐备。 |
| **EP-1** | PASS | 静止态命中区 0（`:508`，突变 B 红）；零位移 `retreat_does_not_move_text_one_pixel`；时序 999/1000/1016/1140、1150/1166/1270（突变 A 红于 `:503`）；命中=绘制 `assert_hit_matches_paint`（第二/三轮以组 B′/B 证明可红）。 |
| **EP-2** | PASS | ① 闭集 PASS；② 运行期绑定 PASS（矩阵经 `focus_dim_alpha()` 构造 + 交叉断言，突变 C 红于 `:310`）；③ 三主题×三档 ≥3.0 PASS；④ 残留与档位保持 PASS（`focus_mode_off_leaves_no_alpha_residue` 自带 `assert_ne!(before, dimmed)`；`focus_dim_tiers_are_runtime_bound_and_persist` 验 28%/48% 呈现差 + 切主题/DPI 后仍为 48）；⑤ 单层遮罩 PASS（`focus_dim_layer_active` + 用例改用正文，**突变 D 红于 `:683`**）；⑥ 入口复用 PASS（`Key::SettingsFocusDim`，无新页面文件）。 |
| **EP-3** | PASS | `ESC_RECALL_WINDOW=500 ms` + `reveal_esc_recall_window_is_500ms` + `esc_esc_recalls_retreated_chrome`；`keys.rs:75–78` 守卫（chrome 不可见 且 无浮层占用）保证原语义；既有 Esc 测试未被改动。 |
| **DP-1** | PASS | `docs_policy` 17/17 绿（含第 13 条 40 位哈希冻结，本轮证据一律 7 位短哈希）；§十一/§十二 13 条逐条可追溯（§6）。 |

## 6. 契约条款逐条追溯（13 条，全部 PASS）

### §十一 chrome 出场与静止态预算

| # | 判据 | 断言 / 证据 / 代码位置 | 结论 |
|---|---|---|---|
| 1 | 几何不变，视口不随退场扩张 | `chrome/mod.rs:239–249`（`viewport()` 不读 chrome 状态）；`chrome/tests.rs:15 viewport_excludes_menu_and_status`；`probe_pixel_baseline.rs:525 retreat_does_not_move_text_one_pixel` | **PASS** |
| 2 | 双栏同退、同一状态机、禁止各自计时 | 单例 `Reveal`（`chrome/mod.rs:92–236`）；`chrome/paint.rs:461–466, 514–521` 两栏同用 `covered`；`retreat_after_delay_zeroes_resting_affordances`（4→0） | **PASS**（弱证据：无「底栏墨迹行数=0」的逐条带像素断言，建议后续补，不阻断） |
| 3 | 离场 `1 s + 120 ms`，入场 ≤120 ms 无延迟 | `chrome/mod.rs:70`（`HIDE_DELAY=1 s`）、`tokens.rs:635`（`FAST=120 ms`）；`probe_pixel_baseline.rs:497–518`；`chrome/tests.rs:2043`；**突变 A 红于 `:503`** | **PASS** |
| 4 | 触发条件；浮层期间不离场；Esc 双按 ≤500 ms | `frame.rs:689–692`（命中带）、`chrome/mod.rs:72`+`194–214`、`keys.rs:75–78`、`frame.rs:695–705`（`chrome_suppressed` 含菜单/搜索/历史/右键/模态/设置/图片预览/打印）；`reveal_esc_recall_window_is_500ms`、`esc_esc_recalls_retreated_chrome`、`reveal_suppressed_or_pointer_in_band_stays_shown` | **PASS** |
| 5 | 静息应用级命中区 = 0（上限 2）；计数域排除 | `probe_pixel_baseline.rs:508`（**突变 B 红**：4≠0）；`resting_affordances`（`:450–456`，只数非展开 MenuItem/StatusAction）；`chrome/tests.rs:2122` | **PASS** |
| 6 | 命中与绘制同源、一一对应 | `assert_hit_matches_paint`（`:459–481`，三处调用）；`hit_rects` 与 `Chrome::paint` 共用 `menu_bar_rects`/`popup_layout_bounded`/`scroll_thumb`；第二轮组 B′ 红于 `:480` | **PASS** |
| 7 | 可发现性：菜单 ≤2 次交互可达；统计可从菜单取得 | 指针入带即召回（1 次）+ 点菜单标题（第 2 次）；`MenuAction::DocumentStats` 在视图菜单（`chrome/mod.rs:305, 467–470`）；`document_stats_menu_reports_words_line_and_column`（`app_tests/chrome_ui.rs:568`）断言「3 字/行 2/列 2」 | **PASS** |
| 8 | 关闭动画后时长 0 ms，第 5/6/7 条判据不变 | `chrome/mod.rs:124–129, 175–181`（`animations=false` 时 `covered` 直接到位）；`chrome/tests.rs:2109 reveal_animations_off_snaps_to_target` | **PASS**（弱证据：该用例只断言时长归 0，未在 animations=off 下重跑预算/同源/可达性；三条判据只依赖 `covered==0`，判成立） |

### §十二 焦点压暗档位

| # | 判据 | 断言 / 证据 / 代码位置 | 结论 |
|---|---|---|---|
| 1 | 档位闭集 `{P28,P40,P48}`、默认 P40、禁止第四档/裸浮点/滑杆 | `tokens.rs:82–85`；`focus_dim_tiers_are_closed_set_and_default_is_p40`（`tokens.rs:670`）；配置层双层过滤 `theme/parse.rs:141–148`、`view/settings/model.rs:600–609` | **PASS** |
| 2 | 三主题 × 三档压暗后 ≥3.0:1，且绘制层取值与闭集绑定 | `theme_matrix_tests.rs:295–325`（`dims` 经 `focus_dim_alpha()` 构造 + 交叉断言「闭集字节 ≡ `focus_dim_alpha` 逐项」，`:302–316`）；**突变 C 红于 `:310`** | **PASS** |
| 3 | 单层遮罩：浮层打开时抑制压暗 | 实现 `App::focus_dim_layer_active`（`frame.rs:684–690`，排除打印/模态/设置/图片预览）+ `paint/mod.rs:757`；契约 v4.1 澄清见 `visual-contract.md` §十二 3；**判据用例 `focus_dim_is_single_layer_under_scrim`（`probe_pixel_baseline.rs:672`，正文文档）在突变 D 下红于 `:683`（2976/480000 像素）** | **PASS** |
| 4 | 入口不新建 | `Key::SettingsFocusDim`（`view/settings/model.rs:600–609`）；`2bf0926`/`af09e51`/`fe27e29` 均未新增设置页文件 | **PASS** |
| 5 | 退出焦点后无残留；切主题/DPI 档位保持 | `focus_mode_off_leaves_no_alpha_residue`（`:656`：`assert_ne!(before, dimmed)` 自检 + `assert_eq!(before, after)` 逐字节）；`focus_dim_tiers_are_runtime_bound_and_persist`（`:635`：28%/48% 呈现对比度差 + 切 `Dark`/`1.5` 后仍 48）；`config_roundtrip_all_fields_through_file`（`theme/config.rs:734`） | **PASS** |

**追溯结论：13 / 13 PASS**，无「指不到断言或证据」的条款。

## 7. 突变反证（`04-mutation-redproof.txt`）

| 组 | 突变 | 目标用例 | 结果 |
|---|---|---|---|
| A | `Reveal::update` 判定整段 → `let desired = true;` | `retreat_after_delay_zeroes_resting_affordances` | **红**：`:503` `Revealed ≠ Hiding` |
| B | `hit_rects`：`if drawn` → `if drawn \|\| true` | 同上 | **红**：`:508` 静止态命中区 `4 ≠ 0` |
| C | `focus_dim_alpha`：`48 => P55` | `theme_matrix_tests::dim_overlay_keeps_text_above_secondary_contrast` | **红**：`:310` `[71,102,122] ≠ [71,102,140]` |
| D | `focus_dim_layer_active` 去掉浮层互斥 | `focus_dim_is_single_layer_under_scrim` | **红**：`:683`「模态遮罩打开时焦点压暗必须被抑制」，2976/480000 像素不同 |

四组**全部变红**，覆盖 §十一 3/4、§十一 5/6、§十二 2、§十二 3 四类判据。副本收尾 `git status --porcelain` 为空，HEAD 仍 `fe27e29`。

K5（禁止靠重生基线吞差异）：三轮修复提交均未触碰 `docs/qa/golden/` 或任何基线文件；`probe_pixel_baseline.rs`
只新增用例（`af09e51`）与改用例数据（`fe27e29`），既有断言阈值一字未改；矩阵 48 条三轮逐项相同 ⇒ **PASS**。

## 8. K1–K5 核对

| 风险 | 判据 | 证据 | 结论 |
|---|---|---|---|
| **K1 可发现性** | 退场态菜单 ≤2 次交互可达；统计可从菜单取得 | 指针入带即召回（第 1 次交互）+ 点菜单标题（第 2 次）；`MenuAction::DocumentStats` 在视图菜单；`document_stats_menu_reports_words_line_and_column` 断言「3 字/行 2/列 2」；菜单展开期间 `chrome_suppressed()` 含 `chrome.is_open()`，不离场 | **PASS** |
| **K2 零位移** | 退场/入场逐帧正文零 1 px 位移 | `retreat_does_not_move_text_one_pixel`（块 top 全等 + 首行墨迹行号相等）；`viewport()` 与 chrome 状态无关 | **PASS** |
| **K3 命中=绘制** | 枚举一一对应且数量相等 | `assert_hit_matches_paint`（三处调用）；组 B 红于预算、组 B′（第二轮）红于一一对应 | **PASS** |
| **K4 三主题×三档 ≥3.0** | 压暗后文字对底 ≥3.0:1 | `dim_overlay_keeps_text_above_secondary_contrast`（3 主题 × 3 档 × {fg,text} + drop 遮罩）；第一轮组 C′ 曾给出 light 2.81 < 3.0 的红证 | **PASS** |
| **K5 禁止重生基线** | 不得靠重生基线吞差异 | 见 §7 末段 | **PASS** |

## 9. 失败 / NOT_RUN / 未归因差异

### 失败

- **无**（AC-1 范围内 0 项）。三轮累计 5 项缺口全部闭环：F1 运行期绑定、F2 残留与档位保持、F3 单层遮罩实现、F3′ 单层遮罩用例空跑、以及第一轮 §十一 相关弱证据（保持登记为建议）。

### NOT_RUN（遗留项，不阻断 ST6 出口）

| 项 | 原因 | 解除条件 |
|---|---|---|
| **150% DPI 真机窗口截图（含 Mica / 字体回退）** | 会话内无法切换系统缩放；headless 帧不含窗口装饰与 Mica | 用户把系统缩放设为 150% 后在 `fe27e29` 上截图，并对 headless 与真机的条带高度/字体回退差异逐条归因 |
| **其余三档 DPI 真机切换（100/125/200%）** | 同上 | 同上，逐档执行 |
| **S-6 可发现性走查（5 名非作者）** | 无法组织 5 名非作者 | 退化为 5 条预设任务脚本走查并降低结论强度；本报告 K1 仅做代码+断言级核对，**不宣称用户验证通过** |
| 代码签名 / SmartScreen（ST9） | 与本计划无关 | ST9 fail-closed 阶段处理 |

### 未归因差异

- **无**。48 条像素三轮一致；条带比 `30/26×scale` 少 1 是既有口径（分隔线 1 px 计入条带、纯色行少 1，`pixel_baseline_assertions` 已注明）。

### 其他（不阻断，建议单独立项）

- **既有 flaky**：`diag::tests::ring_buffer_keeps_newest_and_seq_increases`（`diag.rs:712`）在第二轮门禁首跑偶发红，
  第三轮 2/2 未复现；根因是进程级环形缓冲 + `diag::record` 会被任意测试线程调用（`app/state.rs:67,70`、`app/mod.rs:313`），
  而 `test_lock()` 只覆盖 `diag::tests`。建议 `cfg(test)` 下让 `record` 也取同一把锁。
- **弱证据两条**：§十一 2（底栏逐条带像素断言）、§十一 8（animations=off 下重跑 5/6/7 判据）。当前由结构同源 + 单状态机保证，
  建议后续各补一条断言以消除弱证据。

## 10. 最终裁决

**PASS —— ST6 出口达成。**

- 干净检出 `fe27e29`，`git status --porcelain` 为空；源码取自克隆，仅复用依赖缓存。
- 门禁全绿（除已知环境红与已归因的既有 flaky）：clippy 绿；`veil-ui --lib` 连跑 2 次均 `1564/1`（唯一失败为既有 `shell.rs:633`）；
  `veil --lib` 307；`docs_policy` 17；`probe_pixel_baseline` **9 passed**；矩阵 **48 条 PROBE**。
- 契约 13 条（§十一 1–8、§十二 1–5）**逐条 PASS 且可追溯**；四组突变 A/B/C/D **全部可红**，第一/二轮的 5 项缺口全部闭环。
- K1–K5 全部 PASS；未归因差异：无。
- 遗留 `NOT_RUN`：150% DPI 真机截图（Mica/字体回退）、其余三档 DPI 真机、S-6 走查、代码签名（ST9）。以上均不属 ST6 可判范围，
  不得以 headless 结果冒充真机结论。
