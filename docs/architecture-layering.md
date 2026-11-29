# 三层架构：策略 / 机制 / 编排

> ADR-style 架构守护文档。本文档为 `boundary_guard.rs` 与 crate 顶部层级注释的事实来源。

## 1. 定义

| 层 | 英文名 | 职责 | 特征 |
|---|---|---|---|
| 策略层 | Strategy | 数据模型 + 纯计算 | 无 IO、无状态副作用、可单测 |
| 机制层 | Mechanism | 渲染管线 + 平台桥接 | 有 IO、有缓存、依赖策略层 |
| 编排层 | Orchestration | GUI 主循环 + 用户交互 + 多能力协调 | 依赖策略 + 机制、不自建 GUI 原子 |

## 2. Crate 映射

### 策略层 — veil-core
- `crates/veil-core/` — 整个 crate（唯一策略层 crate）
  - 模块：`buffer`、`callouts`、`history`、`link_safety`、`mermaid`、`range`、`session`、`slug`、`syntax`（block / inline / model）、`toc`
- veil crate 中 **不存在** `core_strategy/` 模块；策略层完整收敛于 `veil-core`。

策略层公开依赖 **仅限 std + 纯计算库**，当前硬依赖精确为 **3 项**：`lapce-xi-rope`、`serde`、`serde_json`。
（未启用的候选：`pulldown-cmark` 仅作为 dev-dependency 用于 CommonMark 一致性门禁，不进入生产依赖；`regex`、`latex-rust`、`pdf-writer`、`ttf-parser`、`subsetter`、`notify`、`resvg` 均为上层 crate 的依赖，策略层不引用）

**禁止** GUI crate（`winit`、`cosmic-text`、`softbuffer`、`syntect` 在其渲染端）、异步运行时（`tokio`、`async-std`、`pollster`）、网络 IO、QuickJS。

模块结构（2026-11-29 拆分）：`syntax/block/` 按扫描/容器/列表/引用/HTML/表格切开，
`syntax/inline/` 按解析/分隔符/转义/HTML/链接目标/裸链接切开；`html/` 是唯一 IR→HTML
渲染器（`mod/block/inline/list/table/sanitize/footnote/text`，`entities.rs` 为 vendored
实体数据表）。语法模块不得依赖 `html`，方向固定为「语法 → IR → 表面」。

机制层 UI 编排按职责拆分：`app/`（状态/端口/帧）、`editor/`（意图/光标/IME/行操作）、
`interaction/`（键鼠/滚轮/面板/剪贴板）、`interaction_menu/`（调度/可用性/上下文）、
`view/layout/`、`paint/`、`view/table_strategy/`、`view/settings/`、`theme/`、`i18n/`、
`document/doc_state/`；平台侧 `veil/src/platform/pdf/`，Mermaid 侧
`lib/engine/worker/render/protocol`。公开路径保持不变，拆分只改文件归属。

> 现行硬门禁见 `crates/veil-ui/tests/boundary_guard.rs`：
> - `veil_core_dependencies_stay_minimal` — 白名单语义，出现未登记依赖即失败
> - `allowed_core_dependencies_exclude_gui_and_async_crates` — 白名单自身不得收录 GUI/async crate
> - `veil_core_manifest_mentions_no_gui_or_async_crate` — manifest 不得出现黑名单 crate 名

### 机制层 — veil-ui + veil-mermaid-offline + veil/platform
- `crates/veil-ui/` — 整个 crate 及所有子模块
  - 顶层模块：`anim`、`app`、`autosave`、`chrome`、`docio`、`document`（doc_state / persist / block_index / recovery / session / snapshot / history）、`editor`、`geometry`、`html`、`i18n`、`image`、`input`、`interaction`、`math`、`mermaid_renderer`、`mode`、`paint`、`perf`、`print`、`search`（含 search_strategy / search_view）、`shell`、`stats`、`style`、`theme`、`tokens`、`view`（cache / ctx_menu / frame / highlight / layout / linebreak / modal / outline / quick_open / settings / style / table / table_strategy / table_view）
- `crates/veil-mermaid-offline/` — 整个 crate（QuickJS + mermaid 引擎 = 渲染机制）
- `crates/veil/src/platform/` — 远程 Mermaid / HTTP / PDF 光栅化 / 进程监视等平台桥接
  - 模块：`assoc`、`clock`、`error`、`http`、`ipc`、`mermaid`、`mermaid_offline`、`pdf`、`pdf_layout/`（mod/blocks/inline/list/table/media/footnote/toc）、`pdf_media`、`print`、`shell`、`theme`、`watch`、`wic`、`windows`

机制层公开依赖 **策略层 + 平台库**：`veil-core`、`winit`、`cosmic-text`、`softbuffer`、`syntect`、`image`、`resvg`（光栅化）、WinHTTP、`rquickjs`。

**禁止** veil crate 的编排层类型（GUI 主循环、窗口事件、快捷键）。`veil/ui` 与 `veil-mermaid-offline` 的 Cargo.toml 不得 `path = "../veil"`。

> 现行硬门禁见 `boundary_guard.rs`：`veil_ui_does_not_depend_on_veil_crate`、`veil_mermaid_offline_does_not_depend_on_veil_crate`、`veil_mermaid_offline_does_not_depend_on_veil_ui`（机制层 crate 之间不得反向依赖）。

### 编排层 — veil bin + 顶层协调
- `crates/veil/src/main.rs` — 唯一发行产物 veil.exe 的启动 + wiring（默认含离线 Mermaid）
- `crates/veil/src/lib.rs` — 顶层 `run()` 函数 + 多能力协调（编辑循环、预览触发、缓存刷新）
  - 模块：`cli`、`export`、`platform`
- `crates/veil/src/platform/` 虽在 veil crate 内，但其职责属于机制层（平台桥接），因此 **同时** 被机制层与编排层引用是允许的。

依赖 **策略 + 机制** 两层。**禁止** 绕过 `veil-ui` 的 trait 接口直连内部实现（例如不得绕过 `MermaidRenderer` trait 直接调 `resvg::render`）。

## 3. 允许 / 禁止依赖矩阵

| From \\ To | veil-core (策略) | veil-ui (机制) | veil-mermaid-offline (机制) | veil bin (编排) | veil/platform (机制) |
|---|---|---|---|---|---|
| veil-core | ✅ self-ref | ❌ | ❌ | ❌ | ❌ |
| veil-ui | ✅ | ❌ self-ref | ✅ (renderer impl) | ❌ | ✅ (via trait) |
| veil-mermaid-offline | ✅ | ❌ | ❌ self-ref | ❌ | ❌ |
| veil bin | ✅ | ✅ | ✅ | ✅ self-ref | ✅ |
| veil/platform | ✅ | ✅ | ✅ | ❌ | ❌ self-ref |

核心解读：编排层可以引用策略与机制两层；机制层只能下指策略与平行的机制 crate，**绝不能** 上指编排层；策略层对任何上层无感。

## 4. 关键 trait 边界

- `veil_ui::MermaidRenderer` — 机制层对外暴露；编排层不感知内部实现（远程 vs 离线）
- `veil_ui::MathRenderer` — 同上（纯 Rust latex-rust 实现；替换面收敛为一个 trait 实现）
- `veil_ui::Ports` — 依赖注入结构体（**不是 trait**），编排层用它把策略层与机制层能力传入 UI 子系统

语法高亮没有对外 trait：`veil-ui` 的 `view::highlight` 在机制层内部直接使用 syntect，对编排层不可见。

这些 trait 位于 `veil-ui` 顶层 `lib.rs` 的 `pub use` 区，属于 **编排 ↔ 机制** 的契约。任何新增渲染管线都必须走 trait，**不得** 在 `veil/bin` 中直接构造具体实现。

> 硬门禁：`boundary_guard.rs` 的 `orchestration_layer_does_not_rasterize_svg_directly` 检查 `veil/src/lib.rs` 与 `veil/src/export/` 全部文件不出现 `resvg::` / `usvg::`。（`latex_rust` 不禁止：编排层是 `MathRenderer` 实现的构造方。）

## 5. 与既有架构守卫的关系

- `crates/veil-ui/tests/boundary_guard.rs` 为唯一编译期门禁，共 13 个测试：
  1. `veil_core_dependencies_stay_minimal` — 策略层依赖白名单
  2. `allowed_core_dependencies_exclude_gui_and_async_crates` — 白名单自检
  3. `veil_core_manifest_mentions_no_gui_or_async_crate` — 策略层 GUI/async 黑名单
  4. `veil_ui_does_not_depend_on_veil_crate` — 机制层不得反向依赖编排层
  5. `veil_mermaid_offline_does_not_depend_on_veil_crate` — 同上（QuickJS crate）
  6. `veil_mermaid_offline_does_not_depend_on_veil_ui` — 机制层横向不得反向依赖
  7. `orchestration_layer_does_not_rasterize_svg_directly` — 编排层不得绕过 `MermaidRenderer` 直连光栅化
  8. `product_sources_have_no_untyped_error_results` — 产品代码不得返回 `Result<_, String|&str|&'static str>`
  9. `product_sources_do_not_reparse_with_pulldown` — 产品路径不得重新引入 `pulldown_cmark`
  10. `product_manifests_exclude_untyped_error_crates` — 不得引入 `thiserror`/`anyhow`
  11. `split_modules_stay_under_line_budget` — 全部产品逻辑模块单文件 ≤1500 行（仅 vendored `html/entities.rs` 数据表豁免）
  12. `product_sources_do_not_use_generic_opaque_diagnostics` — 禁止泛化 `Opaque` 诊断，第三方必须具名
  13. `syntax_layer_does_not_depend_on_html_renderer` — 语法层不得依赖 IR→HTML 渲染器（允许语法自带的 `super::html` 扫描原语）
- `veil-core` 顶部注释已声明"零 GUI、零异步运行时依赖"，与 `boundary_guard.rs` 互为表里。
- 各 crate 顶部新增层级注释，使 `cargo doc` 与 `cargo metadata` 即可看出层级归属。
- 未来新增 crate 必须先在本文档登记层级，再提交 `Cargo.toml`，避免边界从一开始就被破坏。

## 6. 代码规模基线（2026-11-29）

| Crate | 层级 | src 文件数 | src 行数 |
|---|---|---|---|
| veil-core | 策略 | 43 | 18,182 |
| veil-ui | 机制 | 138 | 79,261 |
| veil | 编排 + platform | 49 | 18,617 |
| veil-mermaid-offline | 机制 | 11 | 2,583 |

> 行数含各文件内联测试模块。该基线仅用于判断"代码量增长是否发生在正确层级"，不作为门禁。
