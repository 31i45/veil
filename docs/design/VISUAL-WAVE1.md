# 视觉 wave 1：屏幕与导出的同一套 token、HTML 输出可信度

范围：**只改视觉 / 渲染 / 导出**。不含功能与交互改动；不改 `release.yml`、不改共享契约、不改 pinfall 任何文件。
基线：R19 集成补丁（SHA256 `822141db59f6cec11af86e7e0766036ed6c1e3a41c8bc42c8fc0fb6109e751fd`），应用后 `write-tree`
`18f9bdefb9aa24b0c2e4819e048a986f271c0702`，已作为本地提交 `2890832` 落在分支
`trae/agent-c15c09da35954c1f`（本波在其之上再本地提交，不 push、不打 tag、不碰 release）。

---

## 0. 一句话结论

本波做成了三件事：**（1）导出件不再与屏幕各写一套数值**（表格 12×8、代码 14/21＋12×8、Callout 3px 竖条与 10% tint、
列表 24px 缩进、标题段前段后全部从 `tokens` / `type_scale` 派生）；**（2）HTML 输出从「转义保平安」变成「白名单透传」**
（HTML 块、HTML 实体、带属性的行内非白名单标签，C13 最大短板）；**（3）颜色第一次有了语义层与四入口**
（System / Light / Dark / HC + 角色映射，深色导出不再沿用浅色 Callout 锚点）。

本波**没有**新增动效、没有新增主题画廊、没有做浅深双绑定。所有「未跑」项在 §9 逐条列出，不写 PASS。

---

## 1. 改动文件（14 个源文件 + 295 份金样）

| 文件 | 改动 | 依据 / 判据 |
|---|---|---|
| `crates/veil-ui/src/type_scale.rs` | 新增「导出标尺」再导出段（正文/代码字号行高、六种内边距、列表缩进、引用内缩、Callout tint），并加 `export_metrics_match_screen_tokens` | 导出侧此前在格式串里另写 `.4em .6em`、`.5em .9em`、`1em`；同一语义两套数值即静默漂移。判据：`assert_eq!(body_size, 16.0)` 等 14 条逐值断言 |
| `crates/veil-ui/src/theme/tokens.rs` | `ExportStyle` 增 `table_head` / `grid` / `callouts[5]`；抽出 `rgb_of`；`from_theme` 与 `default` 同源填充 | 旧导出没有表头底色、表格线复用 `chrome_border`（与屏幕 `grid` 不同色）、Callout 无主题色。判据：`export_style_maps_theme_colors` 扩展 5 条断言 |
| `crates/veil-ui/src/theme/callouts.rs` | `colors()` 从 `#[cfg(test)]` 提升为正式访问器（返回按值数组） | 导出需要五色闭集，不能只让测试看得见。判据：既有 `accents_stay_visible_on_base_and_tint` 改为按值遍历，仍 ≥3:1 |
| `crates/veil-ui/src/theme/semantic.rs` | **新增**：`ThemeFlavor`（四入口闭集）＋ `SurfaceRole` / `TextRole` / `BorderRole` ＋ `Semantic`（角色 → 颜色）＋ 4 个测试 | 见 §4。判据：`contrast_matrix_holds_for_all_flavors` 覆盖 4 入口 × 6 面 × 5 前景 |
| `crates/veil-ui/src/theme/mod.rs` | 声明 `mod semantic`（`#[allow(dead_code)]`，暂不进公共面）并重导出 | 见 §4「为什么不进公共面」 |
| `crates/veil-core/src/syntax/model.rs` | 新增 `HTML_BLOCK_TAGS`（40 个结构标签）与 `block_html_tag_allowed` | C13：旧产品档块级 HTML 只放行行内白名单，`<div>`/`<section>`/`<table>` 被转义成可见文本。判据：`block_html_allows_structural_tags_and_strips_danger` |
| `crates/veil-core/src/syntax/mod.rs`、`src/lib.rs` | 导出上述两项 | 供 `html` 层与金样工具跨层引用 |
| `crates/veil-core/src/html/sanitize.rs` | 文本节点改用 `escape_text_entities`；块级判定改用 `block_html_tag_allowed`；新增 `sanitize_tag_text`（单标签重序列化，属性走同一套净化） | 实体被二次转义（`&nbsp;` → `&amp;nbsp;`，浏览器显示字面实体）；行内层与块级层不得各写一套属性规则 |
| `crates/veil-core/src/html/text.rs` | 新增 `escape_text_entities`（保留完整字符引用，其余 `&`/`<`/`>` 照常转义）；`escape_attr_entities` 与之共用实现；行内非白名单标签改走 `sanitize_tag_text`；删除 `is_plain_inline_tag` | 旧实现只保留「无属性裸标签」，`<div class="x">` 退化成可见源码；`&` 一律转义导致实体失真。判据：`block_html_keeps_author_entities`、`inline_non_whitelisted_tag_keeps_sanitized_attrs` |
| `crates/veil-core/src/html/inline.rs` | `HtmlLiteral` 产品档改用 `escape_text_entities` | 未闭合白名单标签降级为字面时同样不得二次转义实体 |
| `crates/veil-core/src/html/block.rs` | Callout：竖条 4px → **3px（= `doc::QUOTE_RAIL`）**；内置五类不再内联颜色，改带 `callout-<name>` 类；自定义类保留 `--cal` + 10% tint；几何（padding/radius/margin）全部交给 CSS | 屏幕 rail 是 3px、tint 是 `CALLOUT_TINT_ALPHA=0.10`、颜色走 `CalloutPalette::for_theme`；导出的 4px 与内联浅色锚点在深色下只有 2.9:1 |
| `crates/veil/src/export/head.rs` | CSS 重写：新增段落/列表/标题节奏、表格表头底与 12×8 单元格、代码 14/21＋12×8、Callout 五类主题色与 3px 竖条、引用 8px 内缩；`16px/1.625` 改写为等价的 `16px/26px` | 见 §5 像素标注与 §6 对比度。判据：`export_css_matches_screen_metrics`（新增，20 条断言） |
| `crates/veil/src/export/mod.rs` | `dark_style()` 补三组新字段（深色网格 `#70747a`、表头 `#2a2a2a`、提亮后的五色）；3 个 Callout 测试改为断言「类名承载颜色、无内联色」 | 深色导出不得保留浅色锚点 |
| `crates/veil-core/src/html/mod.rs`、`tests/g1_regressions.rs`、`crates/veil/tests/syntax_matrix.rs` | 断言随新契约更新（`<div>` 原样保留、事件属性剥离、实体保留） | 旧断言写死了「产品档不回写 div」，与本次目标相反 |
| `docs/qa/golden/html/*.html`（295 份） | 头部整体替换（字节一致）＋ 33 份正文更新（27 Callout、7 `div`、1 `align="center"` 段落） | 见 §8 金样重建流程 |
| `rebuild-golden-head.py`、`rebuild-golden-body.py` | **新增**：从 `head.rs` 的 `format!` 字面量反解并重建金样头部；正文按固定模式改 | 无编译器环境下的唯一可复现手段；脚本自带一致性校验与「未知转义即中止」保险 |
| `rebuild_digest.py` | **新增**：`adjacency-digest` 的跨平台审计/重建（默认只读审计、`--apply-goldens`、`--run`） | 见 §8.4；ps1 只是 cargo 守卫外壳，Linux 无 pwsh 也能走同一套守卫，且能在无工具链时离线修有金样的 129 行 |

> **迁移说明（v3.1.6，2026-12-20）**：上表两个 `rebuild-*.py`、`rebuild_digest.py` 与
> `rebuild-digest.ps1` 已随「门禁工具 Rust 化」从仓库移除（一次性取证/重建工具，
> 见 git 历史）；摘要审计/重建现由
> `cargo run -p xtask --locked -- digest [--apply-goldens | --run --approval <工单号>]` 承担，
> 三档模式与守卫语义不变。本文其余段落保留最初写作时的历史口径。

---

## 2. 语义 token 层与四入口（变更单）

### 2.1 四入口闭集

| 入口 | 解析 | 说明 |
|---|---|---|
| `System` | `Theme::of(ThemeMode::System, system_dark)` | 跟随系统明暗；**只在系统外观变化时换色**，不叠加第二套 |
| `Light` | `Theme::of(ThemeMode::Light, false)` | 强制浅色 |
| `Dark` | `Theme::of(ThemeMode::Dark, false)` | 强制深色 |
| `HighContrast` | `Theme::high_contrast()` | AAA（7:1），由共享锚点按门禁派生 |

- `ThemeFlavor::ALL` 固定顺序 `system / light / dark / high-contrast`，测试锁定 `as_str()` 列表；
- **不做**主题画廊（33 套式的社区调色板集合被明确否决）；**不做**浅深双绑定（一个入口只解析出一套色）；
- 高对比度仍不进配置格式（`ThemeMode` 三值不动），本波只把它接进语义层，避免动交互面。

### 2.2 角色

| 类别 | 角色 | 映射字段 |
|---|---|---|
| surface | `Base` / `Card` / `Popup` / `Modal` / `Code` / `TableHead` | `bg` / `chrome_bg` / `popup_bg` / `modal_bg` / `code_bg` / `table_head_bg` |
| text | `Body` / `Muted` / `Link` / `Danger` / `Accent` | `fg` / `muted` / `link` / `danger` / `accent_fg` |
| border | `Decorative`（≥1.4:1）/ `Functional`（≥3:1） | `chrome_border` / `border_strong` |
| callout | 五类内置（固定档）+ 自定义量化 | `CalloutPalette::for_theme` |

**为什么不进 `veil-ui` 公共面**：`Semantic` 的参数与返回值涉及 `Theme`，而 `Theme` 按 ADR-009 有意不收进公共 API。
本波把语义层落在 `theme` 内部（`#[allow(dead_code)] mod semantic;` + `pub use`），由本 crate 测试与下一批绘制/导出接线消费；
等 `Theme` 的公开面单独评审通过再开放，避免为一个视觉波次扩大 API 契约。

### 2.3 导出快照新增字段（`ExportStyle`）

| 字段 | 浅色默认 | 深色 | 来源 |
|---|---|---|---|
| `table_head` | `#f6f8fa` | `#2a2a2a` | `theme.table_head_bg`（屏幕表头填充） |
| `grid` | `#888d94` | `#70747a` | `theme.grid`（屏幕 1px 网格） |
| `callouts[5]` | `#0969da / #1a7f37 / #8250df / #9a6700 / #cf222e` | `#3986e1 / #42955a / #986ee5 / #a97e26 / #db5b64` | `CalloutPalette::for_theme`，深色按 ≥4.5:1 提亮 |

浅色默认值与改造前硬编码的导出色逐色一致（`bg #ffffff`、`text #1e1e1e`、`muted #666666`、`link #2b6cb0`、
`code_bg #f5f5f5`、`border #dddddd`、`mark #fff9b7`、`danger #b22222`），**没有顺手改视觉基调**。

---

## 3. 像素级标注（屏幕 → 导出）

| 元素 | 屏幕 | 导出 CSS | 一致性 |
|---|---|---|---|
| 正文 | 16 / 26 | `font:16px/26px`（原 `16px/1.625`，等值改写） | 同值 |
| 段落 | 段距 8 + 空行 8 → 基线距 42 | `p{margin:0 0 16px}` | 同值（26+16=42） |
| 标题 | 32/26/22/19/16/16，行高 38/32/28/25/22/22 | `h1..h6{font-size:<派生>em;line-height:<派生>px}` | 同源（`type_scale::screen_heading_*`） |
| 标题段前 | — | H1 32 / H2 24 / H3–H6 16（`heading_gap×2`、`×1.5`、`×1`） | 新增，规则化 |
| 标题段后 | `HEADING_GAP`=16 | `margin-bottom:16px` | 同值 |
| 列表 | 每级 `LIST_INDENT`=24 | `ul,ol{padding-left:24px}`；`li>p{margin:0 0 8px}` | 同值 |
| 代码 | 14 / 21，卡内边距 12×8 | `font-size:14px;line-height:21px`；`pre{padding:8px 12px}` | 同值（原只有 `.8em` 一个值） |
| 行内代码 | 14 / 21 | `code{padding:2px 4px}` | 近似（原 `.1em .3em`，14px 下 1.4×4.2） |
| 表格 | 单元格 12×8；网格 `theme.grid` 1px；表头 `table_head_bg` 填充 | `th,td{border:1px solid <grid>;padding:8px 12px}`；`th{background:<table_head>}` | 同源（原为 `.4em .6em` + `chrome_border` + 无表头底） |
| 引用 | rail 3px、内缩 8 | `blockquote{border-left:3px solid;padding-left:8px}` | 同值（原 `padding-left:1em`） |
| Callout | rail 3px、tint 10%、文字距盒左缘 = 内缩 − rail = 5 | `.callout{border-left:3px solid var(--cal);background:rgba(...,0.1);padding:0 0 0 5px;margin:16px 0 16px -8px}` | 同几何（原 4px / `.5em .9em`） |
| 分隔线 | hairline 1px | `hr{border-top:1px}` | 同值 |
| 详情块 | rail 3px | `details{border-left:3px}` | 同值（未改） |

**Callout 的 `margin-left:-8px`** 不是随手负数：屏幕的 tint 矩形从版心左缘向左扩 `QUOTE_INSET`=8px，文字仍在版心线；
导出用「负外边距 8 + 左内边距 5 + 3px 边框」复现同一条基线，故文字位置与屏幕逐像素对齐。

---

## 4. 对比度矩阵（三主题实测，脚本复算）

门禁口径：正文 ≥7:1；次要/链接/危险/强调 ≥4.5:1（HC 强调 7:1）；网格与功能边界 ≥3:1；装饰边界 ≥1.4:1。

| 配对 | Light | Dark | HC |
|---|---|---|---|
| 正文 fg / Base | 16.67:1 | 12.16:1 | 21.00:1 |
| 次要 muted / Base | 5.10:1 | 6.38:1 | 11.30:1 |
| 链接 link / Base | 5.42:1 | 7.74:1 | 7.03:1 |
| 危险 danger / Base | 6.68:1 | 6.96:1 | 7.03:1 |
| 强调 accent_fg / Base | 6.79:1 | 8.26:1 | 14.17:1 |
| 正文 fg / 表头底 | 15.66:1 | 10.47:1 | 16.67:1 |
| 正文 fg / 代码底 | 15.29:1 | 10.75:1 | 18.42:1 |
| 次要 muted / 表头底 | 4.79:1 | 5.49:1 | 8.97:1 |
| 次要 muted / 代码底 | 4.68:1 | 5.64:1 | 9.91:1 |
| 网格 grid / Base | 3.34:1 | 3.55:1 | 10.13:1 |
| 网格 grid / 表头底 | 3.14:1 | 3.05:1 | 8.04:1 |
| 功能边界 / Popup | 3.73:1 | 3.37:1 | 5.15:1 |
| 装饰边界 / Base | 1.47:1 | 1.87:1 | 21.00:1 |
| 装饰边界 / Popup | 1.47:1 | 1.54:1 | 19.80:1 |

Callout（竖条/徽标是图形，阈值 ≥3:1；导出件另需在 tint 上可辨）：

| 类型 | Light / Base | Dark / Base | HC / Base | 最差 tint 上 |
|---|---|---|---|---|
| Note | 5.19:1 | 4.50:1 | 7.03:1 | 3.97:1 |
| Tip | 5.08:1 | 4.51:1 | 7.00:1 | 3.99:1 |
| Important | 5.05:1 | 4.52:1 | 7.03:1 | 4.01:1 |
| Warning | 4.87:1 | 4.52:1 | 7.04:1 | 3.98:1 |
| Caution | 5.36:1 | 4.52:1 | 7.04:1 | 4.04:1 |

可测判据：`semantic.rs::contrast_matrix_holds_for_all_flavors`（4 入口 × 6 面 × 5 前景 + 边界 + 网格）、
`callouts.rs::accents_stay_visible_on_base_and_tint`、`tokens.rs::export_style_maps_theme_colors`。

> 三处「擦线」值需要点名：浅色装饰边界 1.47:1（阈值 1.4）与浅色网格压表头 3.14:1（阈值 3.0）。
> 深色装饰边界在 R21 集成树里曾只有 **1.32:1**（`chrome_border` `[60,64,70]` 压 `popup_bg` 45）：
> 已把深色值提到 `[70,74,80]` 修到 1.54:1（bg 1.87 / modal 1.46），合同 §7 同步登记，见 §11。
> 本波选择**不改色值**（改色会牵动 §二 灰阶登记与既有 22 条主题敏感合同），只把门禁写进测试；
> 若要抬到 1.5 / 3.3，属于下一波「灰阶重排」，须同批准入。

---

## 5. 41 条视觉合同逐条映射

口径沿用 `docs/reference/marktext-theme-analysis.md` 附录 A：`visual-contract.md` 编号行 42 条，§6.2 的 10 步叠放
按 1 条计，故 **41 条**（5+7+3+3+4+5+4+4+6）。下表按章节逐条给结论；「—」表示本波未触及且无风险。

### §1 色彩层级预算（5 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 代码 7 类语法色不占正文 3 类预算 | 不变 | 未改 `SyntaxColors` |
| 2 | 灰阶/surface/遮罩/kbd/网格不计彩色预算 | 新增 `TableHead`、`Code` 作为 surface 角色（灰阶，不计预算） | `semantic.rs::roles_map_to_theme_fields_without_drift` |
| 3 | 作者 `background-color` 不进预算 | 不变（`Style.bg` 逻辑未动） | — |
| 4 | 颜色只区分层级 | 本波新增颜色 0 个（只有角色映射） | §2.3 逐色对照 |
| 5 | 同层单色表达 | 不变 | — |
| 6 | Callout 固定 5 锚点 | 导出改为消费同一 5 色闭集（此前内联浅色锚点） | `export_css_matches_screen_metrics` 五类逐条 |
| 7 | 两条预算正交 | 不变 | — |
| 8 | 可测判据 `colors().len()==5` | 保留；`colors()` 提升为正式访问器 | `callouts.rs` 测试 |

### §2 灰阶与色相（7 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 中性色只从档位取值 | 新增字段全部取自既有 `theme.grid` / `theme.table_head_bg`，无新字面量 | `tokens.rs::from_theme` |
| 2 | 现有数值按 L\* 登记 | 不变 | — |
| 3 | 色相只允许严格中性或冷调 | 不变 | — |
| 4 | 冷调以现状 B−R 为上限 | 不变 | — |
| 5 | `modal ≠ popup ≠ chrome` | 不变；语义层把三档显式化 | `roles_map_to_theme_fields_without_drift` |
| 6 | HC 由统一来源派生 | `ThemeFlavor::HighContrast` 落到 `Theme::high_contrast()`，不新增色表 | `four_flavors_resolve_to_existing_palettes` |
| 7 | 功能/装饰边界语义分离 | `BorderRole::{Functional, Decorative}` 落位 | 对比度矩阵两行 |

### §3 字号与行高（3 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 100% DPI 整数像素、缩放不吸附 | 不变（导出 CSS 用整数 px） | `export_metrics_match_screen_tokens` |
| 2 | `snap_to_pixel` 只管矩形 | 不变 | — |
| 3 | 全表由 DPI 矩阵锁定 | 不变 | `visual_regression_tests::dpi_scale_matrix_is_linear` |
| 4(§3.4) | HTML 导出正文 `16px/1.625`（26px），标题行高取 §3.2 屏幕表 | 保留同值，改写为等价的 `16px/26px`（由 `body_line_height` 派生）+ 标题行高仍由 `screen_heading_line_height` 派生 | `export_css_matches_screen_metrics`、`head.rs` 标题派生断言 |

### §4 线宽语义族（3 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 每档只用于其语义 | Callout 竖条 4px → **3px**（归 `rail`）；表格/代码/分隔线仍 `hairline` | `export_css_matches_screen_metrics`：`border-left:3px`、`border:1px` |
| 2 | 不新增自由线宽 | 导出侧不再出现 4px；`rail`/`hairline` 全部来自 `type_scale` | `assert_eq!(rail, 3.0)` 等 |
| 3 | 缩放保底 1 物理像素 | 不变（导出 CSS 由浏览器缩放） | — |

### §5 alpha 阶梯（4 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | alpha 必须来自阶梯 | Callout tint 用 `CALLOUT_TINT_ALPHA`=0.10（阶梯 8%/12% 邻近档，屏幕既有值） | `assert_eq!(callout_tint_alpha, 0.10)` |
| 2 | 散落值收敛 | 导出侧唯一 alpha 就是 tint；`mark_bg` 已在快照里合成不透明色（不留 alpha） | `tokens.rs` 注释与断言 |
| 3 | 阴影层不属阶梯 | 未触及 | — |
| 4 | 内容压制态同属阶梯 | 未触及 | — |

### §6 装饰白名单与叠放（5 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 15 位 bool 按并集/最内层 | 不变 | — |
| 2 | 无互斥组合 | 不变 | — |
| 3 | 屏幕与导出一致：`code_bg`/`mark_bg`/`kbd_frame` 由 `<code>`/`<mark>`/`<kbd>` 选择器生成 | 保留并收紧：`pre code` 不重复描边，`code` 内边距改为像素值 | `head.rs` 既有 kbd/mark 断言 |
| 4 | §6.2 叠放序（10 步） | 不变 | `under_decor_stack_order_matches_visual_contract` |
| 5 | §6.3 作者底色裁决 | 不变 | — |

### §7 对比度矩阵（4 条 + 15 行）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | HC 同口径进矩阵 | 是：4 入口全跑 | §4 矩阵 + `contrast_matrix_holds_for_all_flavors` |
| 2 | 多主题逐一测 | 是：Light / Dark / HC | 同上 |
| 3 | 叠加场景测合成色 | Callout 色测「压 tint」；网格测「压表头底」 | §4 表格 |
| 4 | 本表是唯一门禁口径，新增颜色先登记再断言 | 新增 3 个快照字段均先登记（§2.3）后加断言 | `tokens.rs` / `head.rs` |

### §8 冻结量（4 项）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 正文 16/26 | 不变（导出同步改用同一常量） | `export_metrics_match_screen_tokens` |
| 2 | 代码 14/21 | 不变，且首次写进导出 CSS | 同上 |
| 3 | `code_bg` 浅/深 | 不变 | — |
| 4 | rail 3 / hairline 1 | 不变，导出侧首次真正用上 rail=3 | 同上 |

### §9 图标规则（6 条）

| # | 合同 | 本波 | 证据 |
|---|---|---|---|
| 1 | 不引入图标资产 | 是（Callout 徽标仍是字体字符，未引 SVG/icon font） | `block.rs` 未增资源 |
| 2–5 | 语义徽标/单色线稿/16-18px/线宽三档 | 不变（屏幕侧未改） | — |
| 6 | 图标不驱动布局 | 不变；导出侧 `.callout-title` 不参与几何 | — |

**统计**：41 条中本波**直接落地 14 条**（§1-2、§1-6、§2-5、§2-6、§2-7、§3-4、§4-1、§4-2、§5-1、§5-2、§6-3、§7-1…4 中的 4 条、§8-1/2/4），
**明确不触及 27 条**（无风险，均有既有测试看守）。没有任何一条被「放宽」；新增门禁只有加严。

---

## 6. C13：HTML 块 / 实体 / 行内非白名单标签

| 场景 | 改造前 | 改造后 | 判据 |
|---|---|---|---|
| 块级 `<div>` / `<section>` / `<table>` … | 整段转义成可见源码 | 原样保留（`HTML_BLOCK_TAGS` 40 个结构标签），属性按白名单净化 | 金样 `CASE-ADJB-016/106/196/271/286`、`ADJN-232/279` 由 `&lt;div&gt;` 变 `<div>` |
| 块级文本里的实体 | `&nbsp;` → `&amp;nbsp;`（浏览器显示字面） | `&nbsp;` / `&amp;` / `&copy;` / `&#123;` 原样保留；裸 `&` 仍转义 | `block_html_keeps_author_entities` |
| 行内非白名单标签（带属性） | 只保留无属性裸标签，`<div class="x">` 退化为源码 | 标签保留、属性净化后保留（`on*`/`srcdoc`/`srcset`/`ping` 丢弃、`style` 过安检、URL 过 scheme 白名单） | `inline_non_whitelisted_tag_keeps_sanitized_attrs` |
| `HtmlLiteral`（未闭合白名单对） | 整段 `escape_text_plain` | 保留字符引用，其余照转义 | `inline.rs` 注释 + 实体测试 |
| 危险标签 | `script/style/iframe/object/embed/form/textarea` 整段剥除 | 不变（先于白名单判定） | `g1_regressions`、`block_html_allows_structural_tags_and_strips_danger` |

**安全边界没有放宽**：白名单只加「纯结构/语义」标签；危险集仍先行剥除；属性净化只有一份实现
（`sanitize_block_attrs`），块级与行内共用，避免两处判定分叉。`<marquee>` 这类非白名单标签的**带属性**形式仍按可见文本转义。

---

## 7. 屏幕与导出的已知边界（不掩盖）

| 构造 | 屏幕 | 导出 | 裁决 |
|---|---|---|---|
| Markdown 全部块级/行内语法 | 见 §3 表 | 同值 | 一致 |
| 原始 HTML 块 | 以等宽代码卡显示源码（`BlockKind::HtmlBlock` 走 `CODE_SCALE` + `code_bg` 卡） | 输出真实 HTML | **有意不一致**：编辑器是源码视图，导出件是成品。要让屏幕也渲染 HTML 需要真正的 HTML 排版引擎（含 CSS 子集、图片、事件面隔离），不属视觉 wave 1 |
| `<span class="x">` 等**白名单**标签的 `class` | 屏幕不消费 `class` | 导出同样只保留语义标签，`class` 由 `HtmlAttrs` 决定（当前不含 `class` 字段） | 已知缺口，需 `HtmlAttrs` 扩字段（属解析层），排入下一波 |

这两条会写进交接清单，**不算 PASS**。

---

## 8. 金样与门禁

### 8.1 为什么金样必须重建

导出头（`<body>` 之前的全部字节）进了每一份金样；295 份共享同一个头。头部 CSS 一改，295 份全变。
本波同时改了正文（Callout 27 份、`div` 7 份、`align="center"` 段落 1 份，共 33 份）。

### 8.2 重建方式（无编译器环境下的可复现做法）

`rebuild-golden-head.py` 不做「手抄 CSS」：它**读取 `head.rs` 里真实的 `format!` 字面量**，
按 rustc 规则反解转义（`\n`、`\"`、反斜杠续行）与三种花括号语义（`{name}` 实参、`{{`/`}}` 字面量），
再用 `tokens` 派生值代入，逐字节生成新头并替换 295 份文件。脚本自带两道保险：

1. 295 份头必须完全一致，否则中止；
2. 输出与旧头的行级 diff 会打印出来——本次 diff 只包含**预期改动行**（`h1..h6`、`p`、`ul/ol`、`code/pre`、
   `blockquote`、`table`、新增 `.callout*`、`hr`），`kbd`/`details`/`figcaption`/`footnotes`/`math` 行逐字节未变。
   这一点同时验证了「反解器与 rustc 一致」。

`rebuild-golden-body.py` 只做两类固定改写，并对「未登记的转义标签」直接中止（防止新用例漏改）。

### 8.3 必须重跑但本机跑不了的门禁（NOT_RUN，不写 PASS）

本沙箱没有 C 链接器（`cc`/`gcc`/`clang` 全缺，`rust-lld` 与 crt 也不在），`cargo check` 亦因 proc-macro 构建脚本无法链接而失败，
因此**只做了静态校验**：全部改动文件通过 `rustfmt --check`（可证明语法可解析），金样/头一致性由脚本校验通过。

| 门禁 | 状态 | 需要谁 / 命令 |
|---|---|---|
| `cargo test -p veil-ui`（语义层、对比度、Callout） | NOT_RUN | 有工具链的机器：`cargo test -p veil-ui` |
| `cargo test -p veil-core`（实体、块级白名单、行内标签） | NOT_RUN | `cargo test -p veil-core` |
| `cargo test -p veil --test syntax_matrix`（金样比对，Windows） | NOT_RUN | Windows：`cargo test -p veil --test syntax_matrix` |
| `docs/qa/adjacency-digest.txt` 重建（每例 HTML 的 SHA-256） | **必须重建**（见 §8.4） | 有 Rust 工具链的机器：`cargo run -p xtask --locked -- digest --run --approval <工单号>`；无工具链的机器可先跑 `--apply-goldens` |
| `cargo fmt --check` | 部分 | 只对我改的文件跑过 `rustfmt --check`；仓库其余文件未跑（避免无谓改动） |
| 44 项 QA 自检 / 21 项 release_parity | NOT_RUN | 需完整工具链 |
| 真机截图（Light/Dark/HC × 表格/代码/Callout/列表） | NOT_RUN | 无法构建二进制，无 GPU/显示；**不提供伪造截图** |

> 提醒：`adjacency-digest.txt` 未重建前，Windows 上的 `syntax_matrix` 会大范围红。
> 这是本波唯一「必须由有编译环境的机器完成」的收尾动作，已在交接清单第一行标出。

### 8.4 `adjacency-digest` 的重建办法（含无 pwsh 的 Linux）

> **迁移（v3.1.6）**：本节描述的 `rebuild-digest.ps1` 与 `rebuild_digest.py` 两个脚本
> 均已从仓库移除（见 git 历史）；同一套三档模式与守卫现由
> `cargo run -p xtask --locked -- digest …` 提供。以下内容只作历史记录。

**先说清一件事**：`rebuild-digest.ps1` 里没有任何哈希逻辑。它只是四个守卫
（`CI` 存在即退出 → 必填审批号 → 设 `VEIL_QA_APPROVAL` + `UPDATE_GOLDEN=1` → 跑
`cargo test -p veil --locked --test syntax_matrix` → 打印前后 SHA-256 与 `git diff --stat`）。
真正的生成器是 `crates/veil/tests/syntax_matrix.rs` 的 `sha256_hex(html)`，而 `html` 是**整篇文档**
（含 `<head>` 的 CSS）。所以「Linux 上没有 pwsh」根本不是障碍——障碍只有**有没有 Rust 工具链**。

为此新增 `rebuild_digest.py`（已于 v3.1.6 移除，见 git 历史；现为 `xtask digest`），纯标准库、三档模式、与 ps1 同守卫：

| 模式 | 需要什么 | 能做什么 |
|---|---|---|
| 默认（无参数） | 只要 Python 3 + 仓库文件 | **只读审计**：逐行比对「有全文金样」的摘要行，报一致/过期/只能由 Rust 重建的行数；CI 里也可安全跑（不写盘）；有过期行退出码 1 |
| `--apply-goldens --approval <工单号>` | 只要 Python 3 + 仓库文件 | 用金样字节重算**有金样**的那些行并整表重写（按 CASE id 升序，与 `write_digest` 同格式）；结尾强制打印 `VERDICT=PARTIAL leftover_runtime_only=N`，不许把 PARTIAL 当已重建 |
| `--run --approval <工单号> [--dry-run]` | Rust 1.99.1 + 可用 C 链接器 + `--locked` 依赖可获取 | ps1 的逐条等价物：同一套 CI/审批守卫 + 同一条 cargo 命令 + 前后 SHA-256 / 行数 / `git diff --stat`；**额外要求真的跑到用例**：0 用例（非 Windows 主机上 `syntax_matrix` 被 `#![cfg(windows)]` 掉）一律 `VERDICT=FAIL reason=zero-tests`，摘要未变则 `VERDICT=UNCHANGED`，都不报 REBUILT |

**为什么「离线部分」是可信的**：摘要每行是「该用例整篇 HTML 的 SHA-256」，而被金样抽样的用例，
`docs/qa/golden/html/<CASE>.html` 就是那篇 HTML 的逐字节副本。已在基线 `2890832` 上逐例复核
（`CASE-ADJB-001/016`、`ADJI-001`、`ADJC-001`、`ADJN-001` 五例 5/5 命中），所以这些行可以只用
Python 重算，不需要编译器，也不需要相信任何人手抄的数字。

**本波实测（`python3 rebuild_digest.py`）**：

```
DIGEST-AUDIT 行数=1973 有金样=129 一致=0 过期=129 只能由 Rust 重建=1844
  - 金样总数=295；其中不在摘要表=166（非相邻组成员，本就不进摘要，正常）
```

即：本波改了文档头，1973 行**全部**失效；其中 129 行可离线重算（已实测 `--apply-goldens`
后审计变为「一致=129 过期=0」，随后把该文件还原，未把 PARTIAL 状态提交），剩余 **1844 行必须 `--run`**。
这就是为什么本波的交付不含改过的 digest：宁可留红并写清命令，也不提交一个「改了一半」的摘要。

> 集成树建议顺序：`--apply-goldens` → `--run` → `python3 rebuild_digest.py`（审计必须 0 过期）
> → `cargo test -p veil --test syntax_matrix` 复核 → 单独提交摘要文件，提交说明引用审批号。

---

## 9. 动效规格（本波）

本波**新增动效 0 条**，不改任何曲线/时长/缓动：

- 导出件是静态 HTML，不含动画；
- 屏幕侧 Callout 的颜色来源从内联色改为主题派生色，**颜色切换仍走既有主题切换路径**（无新增过渡）；
- 表格/代码只是数值归位，不引入新的进入/退出动画。

下一波（动效）再给 `durations.rs` 变更单，避免一个波次同时改静态视觉与时间维度、导致回归定位困难。

---

## 10. 交接清单（按优先级）

1. **重建 adjacency digest**：有 Rust 工具链的机器跑
   `python3 rebuild_digest.py --run --approval <工单号>`（Windows 上 ps1 同样可用）；
   无工具链的 Linux 先跑 `--apply-goldens` 修 129 行，再在有工具链的机器补 1844 行，最后
   `python3 rebuild_digest.py` 审计必须 0 过期。**不要把 PARTIAL 当已重建**；
2. 跑 §8.3 的三组 `cargo test`，把 `veil-ui` 的对比度矩阵与 `veil-core` 的实体/白名单测试结果贴回证据区；
3. 真机截图：Light/Dark/HC 各一张「表格＋代码＋Callout＋嵌套列表」同屏，作为 HTML 导出与屏幕一致的像素证据；
4. QA 侧：`docs/qa/syntax-matrix.md` 中 `CASE-IMG-008` 的期望描述仍是「导出转义」，本波后改为原样保留
   （harness 的 `html_contains=align` / `html_not_contains=<img` 仍然成立，**只有文字描述需要改**）——该文件归 QA，本波不改；
5. `visual-contract.md` §3.4 的文字「`16px/1.625`」建议下一版改成「`16px/26px`（= 1.625）」，因为导出侧现在直接写像素，
   语义不变但字面不同；
6. `HtmlAttrs` 增 `class` 字段（解析层），补上白名单标签的样式类保留，收掉 §7 第 2 条缺口。

---

## 11. R21 集成树的三处视觉阻断修复（delta）

R21（tree `72d15fc3`）合并本波后，视觉侧有三处阻断；本 delta 只改这三处，不动其他包。

| # | 阻断 | 定位 | 修法 | 判据 |
|---|---|---|---|---|
| 1 | `contrast_matrix` 新增失败：dark / Popup 装饰边界 **1.32 < 1.4** | `Theme::dark().chrome_border = [60,64,70]` 压 `popup_bg = [45,45,45]`；深色浮层底比页面底亮（45/49 vs 30），装饰边被吃掉 | 深色 `chrome_border` → `[70,74,80]`（冷调 `B−R=10` 不变，深色占位亮度 0.068 < 0.2 不变）：bg 1.87 / chrome_bg 1.70 / popup 1.54 / modal 1.46 | 测试**未改**（仍 ≥1.4）；合同 §2 色彩表与 §7 矩阵同步登记「装饰边界 / popup_bg ≥1.4」 |
| 2 | `fmt --check` 6 文件 8 处 | `head.rs` / `export/mod.rs`×2 / `html/mod.rs` / `syntax/mod.rs`×2 / `semantic.rs` / `type_scale.rs`（导入排序 + 一处断言换行 + 一处 `fn` 体首行被前一轮手工编辑并到同一行） | `cargo fmt --all`，随后 `cargo fmt --all --check` 干净 | 只动这 6 个文件（+19/−16），无逻辑改动 |
| 3 | `rebuild_digest.py --run` 在 `syntax_matrix` 0 tests 时仍报 `VERDICT=REBUILT`（假绿） | `syntax_matrix.rs` 顶部 `#![cfg(windows)]`：非 Windows 主机编译出空测试二进制，cargo 退出 0、摘要一字未动 | `--run` 改为边转发输出边统计 libtest 用例数；`tests == 0` → `VERDICT=FAIL reason=zero-tests`（退出码 1）；用例 >0 但摘要未变 → `VERDICT=UNCHANGED`（不再冒充 REBUILT） | 三种路径均已用假 `cargo` 实测：0 用例 FAIL / 未变 UNCHANGED / 真写入 REBUILT |

深色 `chrome_border` 变更的连带改动（都能被既有门禁复核）：`ExportStyle` 深色快照的 `border`
（`#3c4046` → `#464a50`）、`export/head.rs` 的 3 处深色 CSS 断言、`tokens.rs` 的深色快照断言。
金样不受影响（金样按 `ExportStyle::default()` 浅色渲染）。
