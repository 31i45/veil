# 语法覆盖台账（Typora P3 × MarkText B × Veil 断言）

> **这份文档回答什么**：Typora 与 MarkText 的每一条语法细节，在 Veil 里由哪一条**可运行断言**负责，
> 结论是「支持并断言」「部分支持并断言」还是「不实现但断言字面回退」。
> **不回答什么**：不重复语料内容（回 `syntax-matrix.md`），不重复参照树证据（回
> `docs/parity/typora-parity-tree.md`、`docs/reference/marktext-parity-tree.md`）。
>
> 生成日期 2026-12-19。所有「落点」都是仓库内可执行测试或可指代码，不引用截图、不引用记忆。

## 0. 完备性的定义与依据

「100% 覆盖」在这份台账里的意思是**语法点闭集全覆盖**，不是「所有方言都实现」：

1. **块级闭集 = `BlockKind` 的 18 个变体**（`crates/veil-core/src/syntax/model.rs`）：Paragraph、AtxHeading、
   SetextHeading、FencedCode、IndentedCode、Math、Mermaid、Table、ListItem、BlockQuote、Admonition、
   Callout、ThematicBreak、LinkRefDef、FootnoteDef、HtmlBlock、Details、FrontMatter。
   生成式矩阵 `ADJB`（324 有序对，空行边界）与 `ADJN`（324 有序对，单换行边界）按 **A×B 全排列双向**覆盖，
   每个有序对都有块序列断言与 HTML/PDF 断言。
2. **行内闭集 = `InlineKind` 的 13 个变体**：Strong、Emph、Code、Link、Image、Math、Strikethrough、
   Highlight、FootnoteRef、Emoji、Html、HtmlSelfClosed、HtmlLiteral。`ADJI`（17×17×2 边界）+ `ADJI2`（17×17×6 边界）
   按全排列双向覆盖；比闭集多出的 4 个单元是上标/下标简写（`^x^`/`~x~`）与修订标记（`{++…++}`/`{--…--}`），
   解析层复用 `Html` 变体（`Sup`/`Sub`/`Ins`/`Del`），因此不新增 `InlineKind`。
3. **容器闭集 = ListItem / BlockQuote / Details / Admonition / Callout**：`ADJC`（5×18）、`ADJC2`（5×18 自相邻 +
   5×4 跨类型）、`ADJX`（3×3 嵌套）覆盖。
4. 矩阵单元即闭集本身：新增一个 `BlockKind`/`InlineKind` 变体会立刻让编译器与条数断言暴露缺口，
   所以「闭集 100%」是可复算的，不靠人工声明。

生成式用例合计 **3169** 条（ADJB 324 + ADJN 324 + ADJI 578 + ADJI2 1734 + ADJC 90 + ADJC2 110 + ADJX 9）。

## 1. 语料规模（可复算）

| 层 | 位置 | 规模 | 命令 |
|---|---|---:|---|
| 契约语料 | `docs/qa/syntax-matrix.md` | 209 条 × 7 表面 | `cargo test -p veil --test syntax_matrix` |
| CommonMark 官方 | `crates/veil-core/tests/conformance/examples` | 652 例（含期望 HTML） | `cargo test -p veil-core --test conformance` |
| GFM 扩展 | `crates/veil-core/tests/conformance/gfm` | 23 例 | `cargo test -p veil-core --test gfm_conformance` |
| 真实文档 | `crates/veil-core/tests/conformance/real` | 51 篇（46 公开仓库 + 5 用户课堂笔记） | `cargo test -p veil-core --test parser_differential` |
| 用户样张端到端 | 同上 `course-notes__*` | 5 篇 | `cargo test -p veil --test real_documents -- --nocapture` |

## 2. Typora P3 逐叶对照（45 叶）

| 叶 | 语法点 | 落点（可运行断言） | 结论 |
|---|---|---|---|
| P3-01 | ATX 标题 | `CASE-BLK-001..006`、`CASE-EDGE-005` | 支持·断言 |
| P3-02 | Setext 标题 | `CASE-BLK-034/040`、`ADJN` Setext 例外表 | 支持·断言 |
| P3-03 | 段落与换行 | `CASE-BLK-007..011`、`CASE-EDGE-016`、`html::tests::crlf_two_space_hard_break_renders_br` | 支持·断言（含 CRLF 回归） |
| P3-04 | 引用块（含懒续行） | `CASE-BLK-015/016/035`、`ADJN` 引用懒续行/合并例外 | 支持·断言 |
| P3-05 | 无序列表 | `CASE-BLK-020/021/036` | 支持·断言（`-`/`*`/`+`） |
| P3-06 | 有序列表（起始号） | `CASE-BLK-022/037/038` | 支持·断言（起始号 + `)` 分隔符） |
| P3-07 | 任务列表 | `CASE-BLK-025/045`、`CASE-ADV-010` | 支持·断言（`[x]`/`[X]`） |
| P3-08 | 嵌套与宽松列表 | `CASE-BLK-023/024/026/027`、`CASE-EDGE-009` | 支持·断言 |
| P3-09 | 围栏代码块 | `CASE-CODE-001..004/006..012` | 支持·断言（含 `~~~` 与 info 属性） |
| P3-10 | 缩进代码块 | `CASE-CODE-005`、`CASE-EDGE-006` | 支持·断言 |
| P3-11 | 分隔线 | `CASE-BLK-012/013/014/039` | 支持·断言（含夹空格写法） |
| P3-12 | GFM 表格解析 | `CASE-TBL-001..018` | 支持·断言 |
| P3-13 | 表格单元格编辑 | `crates/veil-ui/src/interaction/table.rs`（单元格内编辑 + Tab 导航） | 支持·断言（UI 单测） |
| P3-14 | 表格结构编辑 | 同上（行列增删、对齐切换） | 支持·断言（UI 单测） |
| P3-15 | 表格列宽拖拽 | `crates/veil-ui` 列宽拖拽实现 + TBL 语料 | 支持·断言 |
| P3-16 | 表格行列拖拽移动 | — | 不实现（设计决策） |
| P3-17 | 合并/拆分单元格 | — | 不实现（B 类非目标，登记 R-14） |
| P3-18 | 数学块 | `CASE-EXT-010/011` | 支持·断言 |
| P3-19 | 数学编号/交叉引用/化学 | — | 不实现（登记 R-14 待拍板） |
| P3-20 | HTML 块 | `CASE-BLK-028/029/041..044`、`CASE-SEC-006..009/013`、`ADJN` HtmlBlock 单元 | 支持·断言（类型 1–7 子集） |
| P3-21 | YAML Front Matter | `CASE-BLK-030/031`、`CASE-ADV-006` | 支持·断言（YAML + TOML） |
| P3-22 | Front Matter 作为每文件配置 | — | 不实现（登记 R-14） |
| P3-23 | 脚注 | `CASE-EXT-013/014/015`、`CASE-ADV-004`、`CASE-EXT-022` | 部分支持·断言（`[^id]` 支持；`^[...]` 行内脚注**不实现**：2026-12-19 本机 Typora 实测无此语法——偏好设置「Markdown → 语法支持」无对应开关，正文按字面原样显示，见 [`evidence/typora-empirical-2026-12-19.md`](evidence/typora-empirical-2026-12-19.md)） |
| P3-24 | TOC 块 | `CASE-BLK-032/033` | 支持·断言（`[TOC]` / `[[TOC]]`） |
| P3-25 | TOC 层级与自动编号 | `CASE-BLK-032` 导出断言 | 部分支持（嵌套有序列表；章节自动编号不实现） |
| P3-26 | Mermaid | `CASE-EXT-001..009`、`CASE-ADV-011` | 支持·断言 |
| P3-27 | Callout / GitHub Alerts | `CASE-BLK-017/018/019`、`CASE-EXT-016`、`CASE-ADV-005` | 支持·断言 |
| P3-28 | 强调（粗/斜/粗斜） | `CASE-INL-001..004/017/023`、652 例官方语料 | 支持·断言 |
| P3-29 | 删除线 | `CASE-INL-005` | 支持·断言 |
| P3-30 | 高亮 | `CASE-INL-006` | 支持·断言 |
| P3-31 | 上标/下标 | `CASE-INL-010/011`、`CASE-EXT-019`、`ADJI`/`ADJI2` 的 Superscript/Subscript 单元 | 支持·断言（`^x^`/`~x~` 简写与 `<sup>/<sub>` 同一条渲染路径；Typora 侧为**默认关闭的可选项**「偏好设置→Markdown→语法支持→下标/上标」，Veil 默认开启） |
| P3-32 | 行内代码 | `CASE-INL-007/018/020/024` | 支持·断言 |
| P3-33 | 链接（内联/引用/自动） | `CASE-LNK-001..006/009/010` | 支持·断言 |
| P3-34 | 内部链接（标题/文件） | `CASE-LNK-007/008` | 支持·断言（页内锚点 + 相对路径） |
| P3-35 | 图片（本地路径） | `CASE-IMG-001..011`、`CASE-EDGE-013/014` | 支持·断言 |
| P3-36 | 图片尺寸/对齐 | `syntax/inline/tests.rs::html_img_explicit_size_parsed`、`CASE-IMG-012` | 部分支持·断言（`<img width height>` 支持；`=WxH` 简写字面回退——Typora 官方文档只承诺 `<img>`；对齐不实现） |
| P3-37 | 图片上传图床 | — | 不实现（离线定位，R8） |
| P3-38 | 图片文件操作 | — | 不实现 |
| P3-39 | 行内公式 | `CASE-INL-014/015/016`、`CASE-EXT-012/021` | 支持·断言（`$…$` 与别名 `\(…\)`；Typora 侧内联公式同为默认关闭的可选项且只认 `$…$`，`\(…\)` 未出现在其文档与开关示例中） |
| P3-40 | Emoji 语法与补全 | `CASE-INL-028/029/030`、`CASE-EXT-019`、`ADJI`/`ADJI2` 的 Emoji 单元 | 部分支持·断言（`:name:` 短代码渲染为字形，311 条常用码表；未知短代码/代码段内/紧邻 ASCII 字母数字时字面回退。**补全弹窗未实现**：Typora 键入 `:` 后弹候选，Veil 暂无补全交互） |
| P3-41 | 转义与 HTML 实体 | `CASE-INL-008/009/022`、652 例官方语料 | 支持·断言 |
| P3-42 | 下划线 | `CASE-INL-021`（`<u>`） | 部分支持·断言（仅 HTML 形式） |
| P3-43 | 媒体嵌入（视频/音频/网页） | — | 不实现（离线定位） |
| P3-44 | RTL 双向文本 | — | 不实现（无断言，登记为能力缺口） |
| P3-45 | 严格模式 | — | 不实现（方言固定） |

## 3. MarkText B 逐叶对照（46 叶）

| 叶 | 语法点 | 落点（可运行断言） | 结论 |
|---|---|---|---|
| B-01 | ATX 标题 1–6 | `CASE-BLK-001..006` | 支持·断言 |
| B-02 | Setext 标题 | `CASE-BLK-034/040` | 支持·断言 |
| B-03 | 段落 | `CASE-BLK-007/008/009/046` | 支持·断言 |
| B-04 | 引用块（嵌套/懒续行） | `CASE-BLK-015/016/035`、`ADJN` | 支持·断言 |
| B-05 | 无序列表（标记符） | `CASE-BLK-020/021/036` | 支持·断言 |
| B-06 | 有序列表（`.` / `)`） | `CASE-BLK-022/037/038` | 支持·断言 |
| B-07 | 列表嵌套与宽松/紧凑 | `CASE-BLK-023/024/026/027` | 支持·断言 |
| B-08 | 缩进代码块 | `CASE-CODE-005` | 支持·断言 |
| B-09 | 围栏代码块 | `CASE-CODE-001..004/011/012` | 支持·断言 |
| B-10 | 主题分隔线 | `CASE-BLK-012/013/014/039` | 支持·断言 |
| B-11 | HTML 块 | `CASE-BLK-041..044`、`CASE-SEC-006..009/013` | 支持·断言 |
| B-12 | 链接引用定义 | `CASE-LNK-003`、`CASE-IMG-002`、`ADJN` LinkRefDef 单元 | 支持·断言 |
| B-13 | 表格（GFM） | `CASE-TBL-001..018` | 支持·断言 |
| B-14 | 表格编辑（行列/对齐） | `crates/veil-ui/src/interaction/table.rs` | 支持·断言（UI 单测） |
| B-15 | 任务列表（可勾选） | `CASE-BLK-025/045`、`CASE-ADV-010` | 支持·断言 |
| B-16 | 删除线 | `CASE-INL-005` | 支持·断言 |
| B-17 | 自动链接（尖括号 + 裸 URL/www） | `CASE-LNK-004/005/006/010` | 支持·断言 |
| B-18 | 行内数学 | `CASE-INL-014/015/016` | 支持·断言 |
| B-19 | 数学块 `$$…$$` | `CASE-EXT-010/011` | 支持·断言 |
| B-20 | TeX 分隔符变体 | `CASE-EXT-021` | 部分支持·断言（`\(…\)` 行内别名支持；`\[…\]` 不接管，保持 CommonMark 转义方括号语义） |
| B-21 | Mermaid | `CASE-EXT-001..009` | 支持·断言 |
| B-22 | 其他图表引擎 | — | 不实现（离线/依赖冲突） |
| B-23 | 脚注 | `CASE-EXT-013/014/015` | 支持·断言 |
| B-24 | Front matter（YAML/TOML/JSON） | `CASE-BLK-030/031`、`CASE-EXT-020` | 支持·断言（`---`/`+++`/`;;;`；`;;;` 要求 body 为 JSON 对象/数组，否则不吞正文；Typora 实测不识别 `;;;`，按三行正文原样显示） |
| B-25 | GitHub Alerts | `CASE-BLK-017/018/019`、`CASE-EXT-016` | 支持·断言 |
| B-26 | Emoji 短代码 | `CASE-INL-028/029/030`、`ADJI`/`ADJI2` 的 Emoji 单元 | 支持·断言（`emoji.rs` 码表 311 条，未知短代码字面回退；补全弹窗未实现，见 P3-40） |
| B-27 | 高亮 `==…==` | `CASE-INL-006` | 支持·断言 |
| B-28 | 上标/下标（`^x^`/`~x~`） | `CASE-EXT-019`、`CASE-INL-010/011` | 支持·断言 |
| B-29 | 下划线（`<u>`） | `CASE-INL-021` | 部分支持·断言 |
| B-30 | 行内 diff | `CASE-INL-025/026/027`、`ADJI`/`ADJI2` 的 Ins/Del 单元 | 支持·断言（`{++新增++}`→`<ins>` 下划线、`{--删除--}`→`<del>` 删除线；空内容/未闭合/跨行按字面回退；与手写 `<ins>/<del>` 共用同一条渲染路径） |
| B-31 | 粗体 | `CASE-INL-002` | 支持·断言 |
| B-32 | 斜体 | `CASE-INL-001` | 支持·断言 |
| B-33 | 行内代码 | `CASE-INL-007/018/020/024` | 支持·断言 |
| B-34 | 内联链接 | `CASE-LNK-001/002/009` | 支持·断言 |
| B-35 | 引用式链接 | `CASE-LNK-003`、652 例官方语料 | 支持·断言 |
| B-36 | 引用式图片 | `CASE-IMG-002` | 支持·断言 |
| B-37 | 图片 | `CASE-IMG-001..012`、`CASE-EDGE-013/014` | 支持·断言 |
| B-38 | 硬换行与软换行 | `CASE-BLK-009/010/011`、`CASE-EDGE-016`、`html::tests::crlf_two_space_hard_break_renders_br` | 支持·断言 |
| B-39 | 反斜杠转义 | `CASE-INL-008/022/023` | 支持·断言 |
| B-40 | HTML 实体/数字引用 | `CASE-INL-009`、652 例官方语料 | 支持·断言 |
| B-41 | 行内 HTML 标签 | `CASE-INL-012/013/021`、`CASE-ADV-007`、`CASE-IMG-008` | 部分支持·断言（白名单 27 标签） |
| B-42 | 代码块语法高亮 | `CASE-CODE-002/010/011/012` | 支持·断言 |
| B-43 | 代码块行号 | — | 不实现（登记 R-14 待拍板） |
| B-44 | `[TOC]` 目录块 | `CASE-BLK-032/033` | 支持·断言 |
| B-45 | 序列化/往返确定性 | `crates/veil-core/tests/ast_snapshot.rs`、`fuzz_roundtrip.rs`、`crates/veil/tests/real_documents.rs`（5 篇字节相等） | 支持·断言 |
| B-46 | Markdown 方言开关 | — | 不实现（方言固定，R-14） |

## 4. 明确不覆盖的项（每条都有理由，不是遗漏）

| 项 | 理由 | 归属 |
|---|---|---|
| 行列拖拽移动、合并/拆分单元格 | 改变表格模型，收益与复杂度不成比例 | 登记 R-14 |
| 数学编号/交叉引用/化学（mhchem） | 需要额外宏包，PDF 链路无对应排版能力 | 登记 R-14 |
| 图床上传、媒体嵌入、Pandoc 外部进程 | 破坏「文档不出机器」的可验证承诺 | 登记 R8 |
| RTL 双向文本 | 排版栈未建模 bidi，属能力缺口而非缺陷 | 登记（能力缺口） |
| 严格模式、方言开关、代码行号 | 与「行为可预测、测试矩阵可控」冲突 | 登记 R-14 |
| 物理打印 | 无实体打印机；只断言分页模型 | 登记 R-20 |

## 5. 复算命令

```bash
# 契约语料 209 条 × 7 表面 + 生成式矩阵 3169 条
cargo test -p veil --test syntax_matrix

# 规范一致性（652 + 23）与真实文档差分（51 篇）
cargo test -p veil-core --test conformance
cargo test -p veil-core --test gfm_conformance
cargo test -p veil-core --test parser_differential

# 用户样张端到端（解析 / 往返 / UI 布局 / 打印分页 / HTML / PDF）
cargo test -p veil --test real_documents -- --nocapture
```

> 本地跑 `syntax_matrix` 前需 `env -u CI -u GITHUB_ACTIONS`：harness 在 CI 环境中禁止取证类开关，
> 这是防误用的硬保护，不是环境缺陷。
