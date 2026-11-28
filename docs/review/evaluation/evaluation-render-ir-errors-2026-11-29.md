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

- `html/mod.rs` 仍约 2.8k 行（阶段三按语义拆分：文档循环 / 块 / 行内 / 列表 / 表格 / 净化 / 脚注）。
- 列表项与围栏代码的容器前缀剥离仍包含少量行级几何代码；这些代码只做「去容器前缀/取围栏体」，
  不重新判定 Markdown 语法，后续拆分时与 core 既有原语合并。
- PDF 多段落脚注的纯文本分隔符由旧的直接拼接变为 `\n`（单段落完全等价；PDF 用例未覆盖多段落）。
