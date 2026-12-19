# 真实样张实测证据（2026-12-19）

> 被测对象：用户提供的 5 份 RHEL9 课堂笔记（Markdown，LF、无 BOM）。
> 目的：证明语法矩阵与语料不是「自说自话」——同一套解析 / 往返 / UI 布局 / 打印分页 / HTML / PDF
> 链路必须在真实长文档上走通，且每一步都能复算。
>
> 语料已入库：`crates/veil-core/tests/conformance/real/course-notes__*`（来源登记见同目录 `index.tsv`）。
> 本文件的全部数字来自下面两条命令的原样输出，未做手工修正。

## 1. 复算命令

```bash
# 端到端（解析 / 往返 / UI 布局 / 打印分页 / HTML / PDF），打印 SAMPLE 行
cargo test -p veil --test real_documents -- --nocapture

# 双解析器差分（Veil vs pulldown-cmark，含本 5 篇在内的 51 篇真实文档）
cargo test -p veil-core --test parser_differential -- --nocapture
```

环境：Windows 11 / rustc 1.99.1 msvc / `cargo test`（debug）。两条命令均 `EXIT=0`。

## 2. 逐篇指标（`real_documents` 输出原文）

| 样张 | 字节 | 行 | 块 | 文档高度 | 打印页 | HTML 字节 | PDF 页 | PDF 字节 | 块类型分布 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `course-notes__RH124-RHEL9_md` | 48,990 | 1,238 | 156 | 40,030 | 20 | 60,689 | 41 | 673,721 | AtxHeading 61 / FencedCode 41 / Table 24 / Paragraph 17 / BlockQuote 11 / HtmlBlock 1 / ListItem 1 |
| `course-notes__RHEL9-134_md` | 147,489 | 4,082 | 611 | 120,836 | 58 | 167,420 | 130 | 1,422,263 | AtxHeading 170 / FencedCode 197 / Paragraph 165 / ListItem 46 / Table 18 / ThematicBreak 15 |
| `course-notes__RHEL9-294_md` | 78,953 | 3,084 | 355 | 82,160 | 41 | 92,731 | 97 | 964,752 | AtxHeading 159 / FencedCode 159 / Paragraph 29 / Table 8 |
| `course-notes__Practice-RHCSA10_md` | 42,871 | 1,607 | 218 | 45,198 | 20 | 56,016 | 18 | 603,674 | ListItem 83 / Paragraph 45 / AtxHeading 38 / BlockQuote 23 / Admonition 21 / FencedCode 7 / Table 1 |
| `course-notes__Practice-RH342v10_md` | 41,481 | 1,494 | 186 | 41,632 | 19 | 54,031 | 18 | 589,788 | ListItem 75 / Paragraph 34 / AtxHeading 33 / BlockQuote 19 / Admonition 17 / FencedCode 7 / Table 1 |
| 合计 | 359,784 | 11,505 | 1,526 | — | 158 | 430,887 | 304 | 4,254,198 | — |

测试耗时 10.92 s（debug，含 5 篇 × 6 类出口）。

## 3. 每篇都成立的断言（`crates/veil/tests/real_documents.rs`）

1. UTF-8 解码成功，`Session::open` 不 panic；
2. **无编辑往返字节完全一致**（`serialize() == 原文`，5/5）；
3. headless UI 布局完成：UI 块数 == 解析块数、文档高度有限且 > 0；
4. 打印分页模型：页数 ≥ 1、断点数 == 页数、断点严格递增；
5. HTML 导出成功且非空，正文无未转义 `<script`、无 `src="http` 外链；
6. PDF 导出成功：页数 ≥ 1、版面文本非空。

任何一条不成立，测试即失败——不是「打印观察值就算过」。

## 4. 双解析器差分（51 篇真实文档）

`CORPUS real` 原样输出：

```text
files=51 panics=0 type_mismatch=8 semantic_only=6 match=37 aligned=37 unaligned=0
blocks=2611 text_equal=2609 offset_equal=1929 boundary_notation=680 text_diff=2 render_diff=0
```

- **panic = 0**：51 篇真实文档无一让解析链崩。
- **块骨架差异 8 篇 ≤ 既有基线 19**（基线值见 `crates/veil-core/tests/parser_differential.rs:43`，本轮未放宽）。
- 5 篇新样张中 2 篇含编辑器扩展块（`Admonition(Tip/Important)`），归入「语法覆盖」类
  （参照解析器 pulldown-cmark 不识别 GFM Alerts），其余 3 篇骨架一致。

## 5. 观察项（不作缺陷判定，留观）

| 观察 | 数据 | 说明 |
|---|---|---|
| PDF 页数与打印分页模型页数不同 | 例：`RHEL9-134` PDF 130 页 vs 打印模型 58 页 | 两者参数不同：PDF 走 `PageGeom::a4(20.0)`（A4 点制 + 20pt 边距 + `FontMetrics`），打印模型走 1240×1754 逻辑像素。当前只断言两者各自自洽（页数≥1、断点单调），不要求数值相等；若要统一，属排版契约变更，另立需求 |
| 代码块内 CRLF 保留 | `crlf-fence` 探针：`<pre><code>` 内保留 `\r\n` | 源码真值优先（不擅自归一化换行）；5 份样张均为 LF，不受影响 |
| 行内 HTML 注释原样留在段落内 | `段落 <!-- 注释 --> 结束` → `<p>` 内保留注释 | 注释不执行、不构成脚本通道；与块级注释（剥除）口径不同，属既有设计 |

## 6. 本轮同时修复的缺陷（与样张相关的回归）

- **D-4**：CRLF 文档「行尾两空格」硬换行丢失 `<br />`。根因在
  `crates/veil-core/src/html/text.rs::render_text_gap_lines` 回看原始行尾时残留 `\r`。
  已修复并加回归测试 `html::tests::crlf_two_space_hard_break_renders_br`。
  影响面：Windows 用户（绝大多数 `.md` 为 CRLF）的硬换行导出。
- **D-3**：语法矩阵 ADJN × HtmlBlock 的 34 条残余失败为矩阵期望写错（`&lt;` ↔ `<div>`），
  已按 CommonMark §4.6 与官方例 0150 改正，矩阵全绿。
