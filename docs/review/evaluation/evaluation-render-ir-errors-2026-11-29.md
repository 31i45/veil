# 评估：单一渲染源、分层错误与语义边界（2026-11-29）

对应 spec：`.trae/specs/unify-render-ir-and-error-boundaries/`。
本文件按阶段记录实测指标、关键决策与残余风险；阶段完成后追加，不覆盖既有结论。

## 阶段一：单一渲染源

### 改动

- `veil-core` 新增 `html/`：唯一 AST→HTML 渲染器（`render_body` / `render_fragment` /
  `plain_text_fragment`），以 `BlockKind + InlineNode + BlockContainer` 为输入。
- `InlineNode` 增加 `title: Option<Range>`：行内链接/图片与引用式链接/图片都记录 title，
  使 IR 对链接语义无损（此前 title 在解析时被跳过）。
- `veil-core` 内置 HTML5 实体表（自 pulldown-cmark 0.13.5 原样复制，保留 MIT 版权头），
  行内文本按 CommonMark 解码实体、反转义反斜杠后再转义输出。
- `crates/veil/src/export.rs` 改为调用 `veil_core::html::render_body`（产品档）；
  `pulldown-cmark` 从 `veil` 的依赖中移除。外壳（主题 CSS、远程图片警告、图片 data URI）
  仍留在编排层。
- `platform/pdf_layout.rs` 的脚注纯文本改用 `plain_text_fragment`，删除 pulldown。
- CommonMark/GFM 一致性门禁的 Suite B 改为调用真实渲染器；一致性档与产品档的差异只由
  `Options { product, gfm }` 表达。

### 指标（release，实测）

| 指标 | 迁移前 | 迁移后 | 基线 |
|---|---|---|---|
| CommonMark Suite A 块序列 | 652/652 | 652/652 | 652 |
| CommonMark Suite B 精确 HTML | 627/652 | **630/652** | 630（已上调） |
| CommonMark Suite B 规范化 | 628/652 | **631/652** | 631（已上调） |
| CommonMark Suite C 行内计数 | 650/652 | 650/652 | 650 |
| CommonMark Suite D 行内结构 | 650/652 | 650/652 | 650 |
| GFM A / 规范化 / C / D | 23/23 | 23/23 | 23 |

Suite B 精确/规范化各 +3，来自一致性档不再把 GFM 裸链接扩展带入 CommonMark 期望
（Examples 611/612 等不再被导出侧误伤）。GFM 规范化维持 23/23。

### 验证

- `cargo test -p veil --release -- --test-threads=1`：通过（lib 288、`syntax_matrix` 5、`docs_policy` 等）。
- `cargo test -p veil-ui --release -- --test-threads=1`：1483 + 7 passed。
- `cargo test -p veil-core --release --lib`：373 passed。
- `cargo test -p veil-core --test conformance|gfm_conformance --release`：通过。
- `cargo test -p veil --release --test syntax_matrix -- --test-threads=1`：5 passed（219.87s）。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`：通过。
- `crates/*/src/**` 无 `pulldown_cmark`；`crates/veil/Cargo.toml` 无该依赖。

### 决策与边界（重要）

1. **嵌入子文档**：IR 对引用块/列表项/callout/脚注正文只保留行块，不拆内部段落与嵌套块。
   渲染器对这些区域用**同一 core 解析器**重新解析为子文档后递归渲染；这不是第二个解析
   实现（pulldown 已退出），而是 IR 的容器组合边界。外层链接引用定义与脚注编号/定义
   通过 `inherited_defs` 与共享脚注上下文注入子文档，跨容器引用与重复脚注编号已用单测覆盖。
2. **档位**：`product=false` 为 CommonMark/GFM 一致性档（无标题锚点、无 figure 富化、
   块级 HTML 原样）；`product=true` 为产品档（锚点、figure、HTML 净化、GFM 扩展）。
   `gfm` 独立控制删除线/高亮/裸链接。
3. **安全**：HTML 块与行内白名单标签在生成期净化；成品不再做 `sanitize_html_urls` 正则
   二次修补。危险 scheme/属性、脚本标签用例由 `syntax_matrix` 覆盖。

### 残余风险

- **已关闭（本次提交）**：`html/mod.rs` 仍约 2.8k 行 —— 阶段三已拆为
  `html/{mod,block,inline,list,table,sanitize,footnote,text}`（最大 677 行），
  本 spec 把行数预算升级为全局门禁。
- **保留并说明**：列表项与围栏代码的容器前缀剥离仍包含少量行级几何代码；这些代码只做
  「去容器前缀/取围栏体」，不重新判定 Markdown 语法。本次范围是行数门禁与错误收口，
  未合并这些原语；改动它们须同步 product/commonmark 两档渲染测试。
- **已关闭（本次提交）**：PDF 多段落脚注的纯文本分隔符 —— `plain_text_fragment`
  改为逐块去空白后以**单个空格**连接，新增 `plain_text_joins_paragraphs_with_single_space`
  锁定「恰好一个空格、无 `\n`、不粘连」。

## 阶段二：分层类型化错误

### 改动

- `veil-ui` 新增 `src/error.rs`：`UiError` 按域拆分（`Io/IoOp`、`Recovery`、`Snapshot`、
  `Watch`、`Link`、`Export`、`Image`、`Math`、`Mermaid`、`Platform` 等），字段为路径、
  操作种类、底层 `io::Error`/`FromUtf8Error` 等结构化数据；`Display` 复用既有 i18n 词条。
- `veil-mermaid-offline` 新增 `MermaidError`（`WorkerSpawn/Init/Script/Exec/Timeout/SyncTimeout/NotReady/Source`）。
- `veil` 新增 `src/error.rs`：`CliError`、`IpcError`、`AssocError`、`HttpError`、`ImageError`、
  `PdfError`、`MediaError`、`PrintError`、`DiagError`、`QaError`，由 `PlatformError`/`AppError`
  聚合；跨层只经 `From`/显式 `match`。
- 产品源码（排除测试）`Result<_, String>`：**189 → 0**。
- `crates/veil-ui/tests/boundary_guard.rs` 新增三条源码门禁：字符串错误计数 0、产品路径无
  `pulldown_cmark`、产品依赖无 `thiserror`/`anyhow`。
- `docs/error-recovery-layering.md` §2/§5 改为新契约（每层错误枚举 + 手写 `Display`）。

### 验证

- `cargo test --workspace --release -- --test-threads=1`：全绿
  （veil 288、veil-core 373 + 各集成、veil-ui 1483、mermaid 29、boundary_guard 10）。
- `cargo clippy --workspace --all-targets --release -- -D warnings`：通过。
- `cargo fmt --all --check`：通过。
- 门禁输出：`product_sources_have_no_string_error_results`、
  `product_sources_do_not_reparse_with_pulldown`、
  `product_manifests_exclude_untyped_error_crates` 均 pass。
- `parser_differential`：GFM 语料改用 GFM 档计量（与 `gfm_conformance` 同口径），
  渲染差分 34 → 21，低于基线 28；CommonMark/GFM 结构基线不变。

### 决策与残余风险

1. **已关闭（本次提交）**：第三方/替身端口的不透明诊断不再用泛化 `{ origin, detail }`
   兜底 —— `UiError::Opaque`/`OpaqueOrigin` 已删除，改为穷尽枚举
   `ThirdParty { source: ThirdPartySource, detail }`（Winit/QuickJS/WIC/LatexRust/CosmicText，
   无 `Other`）+ 测试门面专用 `PortUnsupported` + `#[cfg(test)]` 的 `Stub`；
   产品源码禁止出现 `Opaque`/`OpaqueOrigin` 的门禁已加入（详见 `error-recovery-layering.md` §5.1）。
2. **已关闭（本次提交）**：`platform/print.rs` 的 `run_print_job`/`run_layout_job`
   返回 `Result<usize, PrintError>`（新增启动/新页/中断/结束阶段变体，文案逐字不变）；
   边界门禁的未类型化错误扫描扩展为 `String | &str | &'static str`。
3. **已关闭（本次提交）**：`docs/error-recovery-layering.md` §3 矩阵的行号已改为
   「文件 + 符号名」，并按拆分后的目录逐行核对符号存在。

## 阶段三：语义边界拆分

### 改动

| 原文件 | 拆分后 | 结果 |
|---|---|---|
| `veil-core/src/syntax/block.rs`（4.5k） | `syntax/block/{mod,scan,frontmatter,list,container,html,table,refs,tests_blocks,tests_containers}.rs` | 最大 1049 行 |
| `veil-core/src/syntax/inline.rs`（3.2k） | `syntax/inline/{mod,parser,delim,escape,html,link_dest,bare_links,tests}.rs` | 最大 1388 行 |
| `veil-core/src/html/mod.rs`（2.9k） | `html/{mod,block,inline,list,table,sanitize,footnote,text}.rs` | 最大 677 行；`entities.rs` 为 vendored 数据表 |
| `veil/src/platform/pdf_layout.rs`（4.4k） | `platform/pdf_layout/{mod,blocks,inline,list,table,media,footnote,toc,tests/}.rs` | 最大 889 行 |
| `veil/src/export.rs`（2.4k） | `export/{mod,head,assets,images,mermaid}.rs` | 最大 1097 行 |

- 公开 API/公开路径不变：`veil_core::syntax::block::*`、`html::*`、`crate::export::*`、
  `platform::pdf_layout::*` 的调用点零改动；内部仅提升到 `pub(super)`/`pub(crate)`。
- `docs/architecture-layering.md`：模块结构、门禁清单（11 项）与代码规模基线
  （core 39 文件 18,117 行；ui 83 文件 78,256 行；veil 45 文件 18,564 行；mermaid 2 文件 2,541 行）已更新。
- 新增门禁 `split_modules_stay_under_line_budget`：拆分目标目录内单个逻辑模块 ≤1500 行，
  `html/entities.rs` 作为 vendored 数据表不计入（注释写明）。

### 验证

- `cargo test --workspace --release -- --test-threads=1`：全绿（veil 288、core 373 + 各集成、
  ui 1483、mermaid 29、boundary_guard 11）。
- CommonMark A 652、B 精确 630、规范化 631；GFM A/C/D 23、规范化 23；`parser_differential` 2 passed。
- `syntax_matrix` 5 passed（227.97s）、`docs_policy` 6 passed。
- `cargo fmt --all --check`、`cargo clippy --workspace --all-targets --release -- -D warnings`：通过。
- 测试断言、金样、基线均未修改；`#[test]` 数量前后一致（block 107、inline 109、pdf_layout 57）。

### 残余风险 / 明确边界

- **已关闭（本次提交）**：`veil-ui` 的 UI 编排巨型模块（`app.rs`、`interaction.rs`、
  `view/layout.rs`、`view/settings.rs`、`theme.rs`、`i18n.rs`、`paint.rs`、`editor.rs`、
  `view/table_strategy.rs`、`document/doc_state.rs`、`interaction_menu.rs`）已按五组语义拆分；
  产品源码仅剩 vendored `html/entities.rs` 超过 1500 行。
- **保留并说明**：`html/entities.rs` 是第三方数据表（保留 MIT 头），作为全局行数预算的
  唯一豁免，不按逻辑模块约束。
- **保留并说明**：`docs/` 中其他历史 `export.rs` 路径叙述未在本 spec 任务内全面刷新；
  本次只刷新了错误矩阵的定位列（§3）。架构文档的规模基线由收口任务统一更新。

## 后续 spec：UI 拆分与残余收口

对应 `.trae/specs/split-ui-monoliths-and-close-residuals/`。五组语义拆分与上一阶段残余项收口
合并交付，行为/API/视觉不变。

### 五组拆分（实测最大逻辑模块行数）

| 组 | 范围 | 拆分后最大逻辑模块 |
|---|---|---:|
| 1 状态与端口 | `app/`、`document/doc_state/`、`editor/` | 1354 行（`editor/apply.rs`） |
| 2 交互分发 | `interaction/`、`interaction_menu/` | 841 行（`interaction/panels.rs`） |
| 3 视图与绘制 | `view/layout/`、`paint/`、`view/table_strategy/` | 1394 行（`view/layout/layout_engine.rs`） |
| 4 外壳与配置 | `view/settings/`、`theme/`、`i18n/` | 1257 行（`view/settings/mod.rs`） |
| 5 平台与语法 | `platform/pdf/`、`veil-mermaid-offline/`、`syntax/` | 894 行（`syntax/inline/parser.rs`） |

全局实测：产品源码（排除 `tests/`、`app_tests/`、`*_tests.rs`、`tests.rs`）仅
`crates/veil-core/src/html/entities.rs`（vendored 数据表，2167 行）超过 1500 行；
行数门禁已从「目标目录白名单」升级为**全局规则**。

### 门禁（`boundary_guard.rs`，13 项）

新增/收紧 4 项：未类型化错误扩展为 `String | &str | &'static str`（原仅 `String`）、
全局行数预算、产品源码禁止 `Opaque`/`OpaqueOrigin`、`syntax` 不得依赖 HTML 渲染器。
原有 9 项（依赖白名单/黑名单、UI 不依赖编排层、Mermaid 不直连光栅化、无 pulldown、
无 thiserror/anyhow）保持不变。

### 残余状态

- **已关闭**：`print.rs` 静态字符串错误；PDF 多段落脚注分隔符；`Opaque` 兜底；
  错误矩阵行号定位；UI 巨型模块。
- **已补齐契约**：引用块/列表项/callout/脚注正文四类嵌入子文档均覆盖
  「外层引用式链接 + 根脚注编号/重复出现」；`syntax → html` 由门禁守护。
- **保留并说明**：`html/entities.rs` 是 vendored 数据表，唯一行数豁免；
  `MediaError::Stub` 仍为 `#[cfg(test)]` 测试替身；第三方原文仍经 `MermaidError`/
  `MathError`/`ImageError`/`PlatformError` 的 stage+detail 承载，泛化通道仅保留
  `ThirdPartySource` 穷尽枚举。

## 总览

| 阶段 | 提交 | 结果 |
|---|---|---|
| 一 · 单一渲染源 | `05e6f24` | 产品导出/PDF 与门禁共用 `veil_core::html`；pulldown 退出产品路径；CommonMark B 630/631 |
| 二 · 分层类型化错误 | `09624e1` | 产品 `Result<_, String>` 189 → 0；11 项边界门禁 |
| 三 · 语义边界拆分 | `eb62666` | block/inline/html/export/pdf_layout 目录化，单模块 ≤1500 行 |
| 四 · UI 拆分与残余收口 | 本 spec | 五组语义拆分；13 项门禁；产品源码仅 entities.rs >1500 |

本变更不推送 GitHub、不发布 Release、不改版本号；NOT RUN 清单与双 README 文案未改动。

残余风险（按影响排序）：
1. **保留并说明**：IR 对容器内部段落/嵌套块不拆块，渲染器用同一 core 解析器递归处理嵌入
   子文档；这是容器组合边界（不是第二解析器），四类容器契约与 `syntax → html` 门禁已覆盖。
2. **已关闭（本次提交）**：`veil-ui` UI 编排巨型模块已按五组拆分，全部 ≤1500 行。
3. **已关闭（本次提交）**：第三方/替身端口改用 `ThirdPartySource` 穷尽枚举 +
   `PortUnsupported`/`#[cfg(test)] Stub`，产品源码禁止 `Opaque`。
4. **已关闭（本次提交）**：`platform/print.rs` 返回 `PrintError`；vendored 实体数据表
   作为唯一、注释写明的行数豁免保留。
