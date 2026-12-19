AC-1 ST6 独立复核 · F-01 修复（01）
=====================================
复核人：独立 ST6 上下文（未参与修复，两轮：首轮 FAIL → 补强后复验 PASS）
对象：提交 `2331ae6`（修复）+ `340d9fa`（门禁补强）
日期：2026-12-19

## 1. 裁决
**PASS**（首轮三项发现全部闭合；2 条低级别文档观察项，不阻断）。
产品行为与证据链同时成立；本报告不接受实现者自证，结论均来自独立副本实测。

## 2. 两轮对照
| 项 | 首轮 `2331ae6` | 复验 `340d9fa` |
|---|---|---|
| 裁决 | FAIL（证据盲区，非行为错误） | **PASS** |
| M1：删 `!pointer_known` 守卫 | 新用例红（Revealed vs Hidden） | 红（复验重做一致） |
| M2：删 `CursorMoved` 的 `pointer_known = true` | **无门禁可抓（盲区）** | 新用例红（Hidden vs Revealed） |
| M3：删 next_wake 的 startup 守卫登记 | **恒绿（断言失效）** | 单测红（expect None） |
| 55% 残留 | 参照树/规格档案有残留 | 现行表述无残留（仅 §5 阶梯 P55 合法） |

## 3. 补强内容（ST5）
1. `tests/probe_raster_events.rs::real_cursor_moved_reveals_chrome_from_retreat`：
   启动先离场，再喂真实 `WindowEvent::CursorMoved` 到顶带，断言 `Revealed`。
2. `app_tests/render.rs::startup_gate_registers_deadline_in_next_wake`：
   改为「指针已知且在带内」⇒ chrome 无离场期限，1 s 守卫成为唯一候选；断言可判别来源。
3. 参照树 3 处、契约 §5 两处符号指针、`.trae/specs`（不入库）同步为 48% / `focus_dim_alpha`。

## 4. 复验门禁（独立副本 @340d9fa）
| 门禁 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | exit 0（21.36 s，0 warning） |
| `cargo test -p veil-ui --lib` | 1565 passed / 0 failed / 15 ignored |
| `cargo test -p veil-ui --test probe_pixel_baseline` | 10 passed / 0 failed / 4 ignored |
| `cargo test -p veil-ui --test probe_raster_events` | 9 passed / 0 failed / 1 ignored |
| `cargo test -p veil --test docs_policy` | 17 passed / 0 failed |

环境红 `Character("0")` 本轮未复现；仍按环境风险登记，不计入 AC-1 通过。

## 5. 副作用
`340d9fa` 改动仅 2 个测试文件 + 2 个文档，**零产品代码**；`2331ae6` 的产品改动面为
`InputState.pointer_known` 字段、`CursorMoved` 置位、`chrome_pointer_in_band` 短路、`qa::set_pointer`
同步。`chrome_pointer_in_band` 消费者仍仅 `reveal_tick` / `next_wake`；`viewport`、缩放、打印、
浮层互斥、Esc 召回均未触碰；像素/事件门禁全绿（含 `retreat_does_not_move_text_one_pixel`、
`focus_dim_*`、`esc_esc_recalls_retreated_chrome`）。

## 6. 观察项（不阻断）
1. 旧符号 `FOCUS_DIM_ALPHA` 仍存于 `docs/review/paint-hardcode-audit.md`（历史审计），建议随下批文档同步。
2. 行为取舍：指针静止停在窗口上但从未产生 `CursorMoved`（winit `CursorEntered` 无坐标）时，
   1 s 后 chrome 仍离场；移动鼠标或 `Esc Esc` 即恢复。记入产品说明，不视为缺陷。

## 7. NOT_RUN
真机 GUI 冒烟（启动态离场/悬停召回）、S-6 五人走查、4 条 ignored 像素测量探针、
`present_to_window_requires_real_surface`（需 HWND）。
