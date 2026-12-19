# MarkText 功能与 Markdown 语法覆盖树（ICM 下一周期 ST1 参照输入）

> **性质**：只读参照解构（ST1），是下一周期定义阶段的输入，不是排期承诺；本文件不修改任何产品代码、不 push、不生成构建产物。
> **事实源**：`github.com/marktext/marktext` @ `b35418715b83cc1f83b66014a1d12c52886966fb`（2026-12-16，`marktext-monorepo` 0.25.0-dev；下文所有 `MT/...` 链接均指向该提交）。
> **对照对象**：Veil @ `7ca5f82`（v3.1.5 工作树）。当前沙箱为 Linux 且无 cargo/rustc，**未运行任何构建或测试**；Veil 结论只来自代码与仓库文档。
> **日期**：2026-12-19。`marktexts.com.cn` 访问日期同为 2026-12-19。

---

## 0. 依据、口径与已知差异

### 0.1 为什么没有按 `docs/parity/typora-parity-tree.md` 组织

`docs/parity/` 目录在 Veil 仓库中**不存在**（`docs/` 下只有 adr、commercial、design、qa、review、roadmap 与若干根级文档）。因此按用户给出的回退规则，本文件改为对齐仓库**既有对标文档**的格式与证据纪律：

- 章节与判定口径取自 [P0-feature-parity.md](../review/P0-feature-parity.md)：先给「口径与边界」，再给「功能矩阵」，矩阵逐项给出「✅/◐/✗ + 代码证据」，最后给「硬缺口/结论」。
- 用例分组与「表面」概念取自 [syntax-matrix.md](../qa/syntax-matrix.md)：Markdown 语法按块级/行内/链接/图片/表格/代码/扩展/边界分组，并在需要时标注「编辑器/HTML/PDF/打印」四表面。
- 树形结构是本文件新增的组织方式（分支 → 叶子），但每个叶子仍保留 P0 的「事实 + 等级 + 证据」三件套，便于后续逐条转成验收矩阵。

**这是格式回退，不是对 Typora parity tree 内容的替代**：如果后续补入 `docs/parity/typora-parity-tree.md`，本文件的叶子编号（A/B/C…）可直接挂到该树对应节点下。

### 0.2 ICM 阶段口径的依据缺口

`docs/pipeline/icm-project-pipeline.md` 在基线提交 `7ca5f82` 下不存在，但在 **R19 树内存在**（阶段 ST0–ST10）。初稿写「同样不存在」指的是基线提交，不是当前集成树；本节保留当时的依据缺口记录，阶段口径现按 R19 文档的 **ST1（事实基线与架构）**核对。因此：

- 本文件初稿只采用用户明确给出的阶段标签「下一周期 ST1 参照解构」，不擅自补造 ICM 的阶段编号、进入/退出条件或交付物定义。
- 文中「输入/不承诺/供定义阶段取舍」的措辞是据此推导的最小口径；R19 已提供 ST0–ST10，回填时应按该文档核对本文件是否满足 ST1 的退出条件。
- 该缺口在基线时是流程债：**参照解构没有可引用的阶段定义**，会让「做到什么程度算完成」无法裁决；R19 已解除该缺口。

### 0.3 `marktexts.com.cn` 与仓库的差异（入口只作入口）

站点可访问（`https://marktexts.com.cn` → 301 → `https://www.marktexts.com.cn/`），页面标题自称「官方网站」，但：

| 项 | 站点说法 | 仓库事实（`b354187`） | 裁决 |
|---|---|---|---|
| 版本 | 「v0.17.1 最新稳定版」 | `package.json` 为 `0.25.0-dev`（monorepo 根与 `packages/desktop`） | 站点版本滞后，**以仓库为准** |
| 主题数 | 「内置 … 等六款精美主题」 | `packages/desktop/src/renderer/src/assets/themes/` 下 33 个 `*.theme.css` + 2 个子目录（codemirror/export） | 站点严重滞后，**以仓库为准** |
| 官方文档域名 | 站点自身 | README 指向 `https://marktext.me/docs/...`；仓库未引用 `marktexts.com.cn` | 站点非仓库声明的官方域 |
| 功能表述 | HTML/PDF + Pandoc、三模式、KaTeX、front matter/emoji/脚注 | 与代码一致，但**默认值被省略**（脚注、GitHub Alerts、高亮、上下标、行内 diff 默认关闭） | 方向一致、粒度不足，不能作为事实源 |

结论：站点只能作为「用户入口/营销页」，**所有实现事实以仓库提交为准**；站点未提供任何可核对的源码路径或提交号。

### 0.4 TPT 的解释

需求中的「Typora/TPT」未在仓库中出现。本文件按字面把它解释为 **Typora Parity Tree（TPT）**，即「与 Typora 对齐的参照树」；因此矩阵中的「Typora/TPT」列回答的是「该叶子在 Typora parity 语境下是否等价/更强/更弱/不存在」。

- Typora 为闭源产品，本列依据公开产品页与公开 Markdown 参考，属**推断级证据**，未做同机核验。
- 若 TPT 实际指另一份内部产物，受影响的只有该列，不影响 MarkText 事实列、Veil 证据列与统计口径。

### 0.5 证据等级

| 等级 | 含义 | 本文件用法 |
|---|---|---|
| 代码可证实 | 仓库文件 + 行号可直接核对 | MarkText 事实、Veil 差距 |
| 文档可证实 | 仓库 README/CHANGELOG/契约文档明确写下 | Veil 的「已书面排除」与非目标 |
| 推断 | 由代码结构或公开资料推导，未运行验证 | Typora/TPT 列、MarkText 的行为差异 |
| NOT_RUN | 当前环境无法验证 | Veil 的交互效果、性能、跨平台、真机行为 |

### 0.6 覆盖等级与符号

- **Veil 覆盖**：`✅ 已覆盖`（存在完整用户路径且与 MarkText 能力等价）、`◐ 部分`（子集/有边界/需额外语法）、`✗ 缺失`、`— 不适用`（Veil 无该表面或平台，或已书面排除且不属于本轮参照范围）。
- **MT 覆盖**：`完整` / `子集` / `开关`（能力存在但默认关闭，需偏好开启）/ `无`。
- **性质**：`标准`（CommonMark 0.31.2 / GFM 0.29 规范要求）、`生态`（Pandoc 或事实标准扩展）、`产品`（MarkText 自己的产品选择）。
- **Typora/TPT**：`≡` 等价、`⊃` Typora 更强、`⊂` Typora 更弱、`—` Typora 无对应、`?` 未核实。

### 0.7 仓库结构提示（避免按旧资料误读）

MarkText 已重构为 pnpm monorepo：编辑器内核在 `packages/muya/src/`，桌面壳在 `packages/desktop/src/`（main / preload / renderer），网站与文档在 `packages/website/`。网络上的大量 MarkText 资料仍按旧的 `src/main`、`src/muya/lib` 描述，**路径不可直接套用**；本文件一律使用当前提交的真实路径。

另有三处「文档与代码不一致」需要先记录，避免把旧结论当事实：

1. README 只写「Output **HTML** and **PDF**」，但代码还提供 Pandoc 转换入口（9 种格式），只是被 `showPandocConvert` 默认关闭（`preferences.ts:165`、`file.ts:180-189`）。
2. 上下标的默认值在两层不一致：muya 默认 `superSubScript: true`（`config/index.ts:356`），桌面偏好默认 `false`（`preferences.ts:204`）；运行时以后者为用户可见默认。
3. 旧版 muya 的 focus mode 曾是「声明了选项但从不生效」的空实现，当前版本已修复并加了回归测试（`focusMode.spec.ts:6-9`）；引用旧资料时需注意。

---

## 1. 编辑模式（A，9 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| A-01 | 源码模式 | [sourceCode.vue:26](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/editorWithTabs/sourceCode.vue#L26) 用 CodeMirror 5 作为第二个编辑器；[keybindingsWindows.ts:89](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L89) `Ctrl+E`；源码行号默认开（[preferences.ts:47](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L47)） | 完整 | 产品 | ≡ | ✅ | Ctrl+/ 切换，[source_plain.rs:9](../../crates/veil-ui/src/app/source_plain.rs#L9)；MarkText 是独立 CodeMirror 实例（两份编辑器状态），Veil 是同一文档的视图（无第二状态）。Veil 无行号 |
| A-02 | 打字机模式 | [editor.vue:2186](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/editorWithTabs/editor.vue#L2186) 用容器 padding 把光标压在视口中线；[editor.vue:2024](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/editorWithTabs/editor.vue#L2024) 跟随光标；`Ctrl+Shift+G`（[keybindingsWindows.ts:90](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L90)） | 完整 | 产品 | ≡ | ✅ | 光标本位 42%，[paint_overlay.rs:18](../../crates/veil-ui/src/paint_overlay.rs#L18)、状态位 [app/state.rs:236](../../crates/veil-ui/src/app/state.rs#L236)；实现是滚动目标而非 padding，短文档不位移（测试 `app_tests/view.rs:2698`） |
| A-03 | 专注模式 | [muya.ts:487](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/muya.ts#L487) `setFocusMode`；[blockSyntax.css:611](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/assets/styles/blockSyntax.css#L611) 非活动块降透明度；`Ctrl+Shift+J`（[keybindingsWindows.ts:91](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L91)） | 完整 | 产品 | ≡ | ✅ | [paint/mod.rs:748](../../crates/veil-ui/src/paint/mod.rs#L748) 只暗非光标块；Veil 专注与打字机**互斥**（`app_tests/view.rs:2665`），MarkText 未发现互斥逻辑（推断） |
| A-04 | 只读/阅读模式 | [templates/view.ts:19-26](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/view.ts#L19-L26) 阅读模式复选；[readingMode.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/readingMode.ts) 统一启用/禁用编辑类菜单；`defaultOpenMode` 取 `edit` 或 `read`（[preferences.ts:33](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L33)） | 完整 | 产品 | ⊂（Typora 有阅读/源码切换但无独立只读态） | ✗ | Veil 只有编辑态；PDF/打印需外部查看器（README:103）。无只读路径可检索 |
| A-05 | 多标签 | [tabs.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/editorWithTabs/tabs.vue)、[index.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/editorWithTabs/index.vue)；`Ctrl+T` 新建标签（[keybindingsWindows.ts:11](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L11)） | 完整 | 产品 | ⊂（Typora 1.6+ 有标签） | ✗ | 单窗口单文档（README:47、:123 用「独立窗口」替代）；多窗口 `Ctrl+Shift+N`([chrome/mod.rs:58](../../crates/veil-ui/src/chrome/mod.rs#L58)) |
| A-06 | 多窗口 | [file.ts:26-32](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L26-L32) `Ctrl+N` 新窗口 | 完整 | 产品 | ≡ | ✅ | [chrome/mod.rs:58](../../crates/veil-ui/src/chrome/mod.rs#L58)；单实例锁见 H-05 |
| A-07 | 侧栏/标签栏显隐 | [templates/view.ts:60-89](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/view.ts#L60-L89) 侧栏、标签栏、TOC 三个复选 + `Ctrl+J/K` | 完整 | 产品 | ⊂（Typora 侧栏可隐藏） | — | Veil 无侧栏/标签栏；大纲是右侧面板（[outline.rs:59](../../crates/veil-ui/src/view/outline.rs#L59)），不存在「显隐侧栏」语义 |
| A-08 | 缩放与全屏 | 缩放 50–300%（[preferences.ts:26](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L26)）；`F11` 全屏（[keybindingsWindows.ts:85](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L85)） | 完整 | 产品 | ≡ | ✅ | `Ctrl+=/-/0`、`F11`（README:122；[chrome/mod.rs:220-233](../../crates/veil-ui/src/chrome/mod.rs#L220-L233)） |
| A-09 | 平滑滚动/隐藏滚动条 | [preferences.ts:27-28](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L27-L28) `hideScrollbar`、`smoothScrolling` | 完整 | 产品 | ? | ✗ | Veil 自绘滚动条，无隐藏/平滑选项（README:98） |

---

## 2. Markdown 语法（B，46 叶）

> 本组把「规范要求」与「MarkText 产品选择」分开看：前 17 叶是 CommonMark/GFM 基础；第 18–30 叶是扩展语法；第 31–43 叶是行内；第 44–46 叶是序列化与方言。MarkText 的非标准语法**几乎全部由一个偏好开关控制**，默认值并不一致（见 0.7 与第 12 节）。

### 2.1 CommonMark / GFM 基础（B-01–B-17）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| B-01 | ATX 标题 1–6 | [atxHeading](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/atxHeading/index.ts)；注册于 [block/index.ts:45-46](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/index.ts#L45-L46) | 完整 | 标准 | ≡ | ✅ | `BlockKind::AtxHeading(u8)`，[model.rs:590](../../crates/veil-core/src/syntax/model.rs#L590) |
| B-02 | Setext 标题 | [setextHeading](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/setextHeading/index.ts) | 完整 | 标准 | ≡ | ✅ | `SetextHeading(u8)`，[model.rs:594](../../crates/veil-core/src/syntax/model.rs#L594)（含「块起始 `---` 仍是分隔线」的边界） |
| B-03 | 段落 | [paragraph](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/paragraph/index.ts) | 完整 | 标准 | ≡ | ✅ | [model.rs:588](../../crates/veil-core/src/syntax/model.rs#L588) |
| B-04 | 引用块（含嵌套/懒续行） | [blockQuote](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/blockQuote/index.ts)；多行引用另由 `multilineBlockquote` 开关控制（[config/index.ts:374](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/index.ts#L374)，默认 false） | 完整 | 标准 + 产品 | ≡ | ✅ | `BlockQuote` 支持懒续行，[model.rs:618-621](../../crates/veil-core/src/syntax/model.rs#L618-L621)；Veil 不提供「多行引用」开关（标准行为恒开） |
| B-05 | 无序列表 | [bulletList](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/bulletList/index.ts)；标记符可配 `* + -`（[preferences.ts:197](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L197)） | 完整 | 标准 + 产品 | ≡ | ✅ | `ListItem { ordered:false, depth, task }`，[model.rs:613-617](../../crates/veil-core/src/syntax/model.rs#L613-L617)；Veil 保留源码标记，不做标记符归一化 |
| B-06 | 有序列表 | [orderList](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/orderList/index.ts)；分隔符 `.`/`)` 可配（[preferences.ts:198](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L198)） | 完整 | 标准 + 产品 | ≡ | ✅ | 同上，`ordered:true` |
| B-07 | 列表嵌套与宽松/紧凑 | [listItem](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/listItem/index.ts)；`preferLooseListItem` 默认 true（[preferences.ts:196](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L196)） | 完整 | 标准 + 产品 | ≡ | ◐ | 多行项/续行/空行已并入，[model.rs:608-612](../../crates/veil-core/src/syntax/model.rs#L608-L612)；但**宽松/紧凑语义未建模为派生数据**，渲染与序列化按源码保留，编辑器不提供「切换宽松」 |
| B-08 | 缩进代码块 | [codeBlock](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/codeBlock/index.ts) | 完整 | 标准 | ≡ | ✅ | `IndentedCode`，[model.rs:597](../../crates/veil-core/src/syntax/model.rs#L597) |
| B-09 | 围栏代码块 | 同上 + 语言输入 [langInputContent](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/content/langInputContent/index.ts)；波浪线围栏测试 [codeFenceTilde.spec.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/__tests__/codeFenceTilde.spec.ts) | 完整 | 标准 | ≡ | ✅ | `FencedCode(Option<String>)`，[model.rs:596](../../crates/veil-core/src/syntax/model.rs#L596) |
| B-10 | 主题分隔线 | [thematicBreak](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/thematicBreak/index.ts) | 完整 | 标准 | ≡ | ✅ | [model.rs:630](../../crates/veil-core/src/syntax/model.rs#L630) |
| B-11 | HTML 块 | [html](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/html/index.ts)；`isHtmlEnabled` 默认 true（[preferences.ts:215](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L215)） | 完整 | 标准 | ≡ | ✅ | `HtmlBlock`（类型 1–7），[model.rs:638-640](../../crates/veil-core/src/syntax/model.rs#L638-L640) |
| B-12 | 链接引用定义 | [referenceDefinitions.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/referenceDefinitions.ts) | 完整 | 标准 | ≡ | ✅ | `LinkRefDef` + 定义表重建，[model.rs:633](../../crates/veil-core/src/syntax/model.rs#L633)、[syntax/mod.rs:127-144](../../crates/veil-core/src/syntax/mod.rs#L127-L144) |
| B-13 | 表格（GFM） | [table](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/gfm/table/index.ts) | 完整 | 标准 | ≡ | ✅ | `BlockKind::Table` + `Table` 派生数据，[model.rs:605-607](../../crates/veil-core/src/syntax/model.rs#L605-L607) |
| B-14 | 表格编辑（行列/对齐） | `insertRow` [table/index.ts:129](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/gfm/table/index.ts#L129)、`insertColumn` :160、`removeRow` :181、`removeColumn` :203、`alignColumn` :234 | 完整 | 产品 | ≡ | ✅ | Tab 导航、行列增删、对齐、列宽拖拽（README:100、:133；[interaction/table.rs:9](../../crates/veil-ui/src/interaction/table.rs#L9)） |
| B-15 | 任务列表（可勾选） | [taskListCheckbox/index.ts:38-96](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/gfm/taskListCheckbox/index.ts#L38-L96) 勾选级联到子项；`autoCheck`/`autoMoveCheckedToEnd` 选项（[config/index.ts:343,381](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/index.ts#L343)） | 完整 | 标准 + 产品 | ≡ | ✅ | `ListItem.task` + 点击切换，[mouse.rs:66](../../crates/veil-ui/src/interaction/mouse.rs#L66)；Veil 无「勾选后移到末尾」选项 |
| B-16 | 删除线（GFM） | [del.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/del.ts) | 完整 | 标准 | ≡ | ✅ | `InlineKind::Strikethrough`，[model.rs:770](../../crates/veil-core/src/syntax/model.rs#L770) |
| B-17 | 自动链接（尖括号 + 裸 URL/www） | [autoLink.ts:1-60](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/autoLink.ts#L1-L60) 实现 GFM §6.9 的 extent 裁剪 | 完整 | 标准 | ≡ | ✅ | `<url>` 判别 [parser.rs:33](../../crates/veil-core/src/syntax/inline/parser.rs#L33)；裸 URL/邮箱 [bare_links.rs:10](../../crates/veil-core/src/syntax/inline/bare_links.rs#L10) |

### 2.2 扩展语法（B-18–B-30）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| B-18 | 行内数学 | KaTeX ^0.19.1（`muya/package.json` dependencies）；`texMathDollars` 默认 true（[preferences.ts:206](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L206)） | 完整 | 生态 | ≡ | ✅ | `InlineKind::Math`，[model.rs:767-768](../../crates/veil-core/src/syntax/model.rs#L767-L768)；latex-rust 纯 Rust 渲染（`crates/veil/Cargo.toml`） |
| B-19 | 数学块 `$$…$$` | [math](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/extra/math/index.ts)；`Ctrl+Alt+N` 插入（[keybindingsWindows.ts:57](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L57)） | 完整 | 生态 | ≡ | ✅ | `BlockKind::Math`，[model.rs:600-601](../../crates/veil-core/src/syntax/model.rs#L600-L601) |
| B-20 | TeX 分隔符变体（GFM `$`…`$`、`\(…\)`、`\\[…\\]`） | `texMathGfm`/`texMathSingleBackslash`/`texMathDoubleBackslash` 三个开关，默认全 false（[preferences.ts:207-209](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L207-L209)） | 开关 | 生态 | ⊂（Typora 支持 `\(\)`/`\[\]`） | ✗ | 仅 `$…$` 与 `$$…$$`（[model.rs:600](../../crates/veil-core/src/syntax/model.rs#L600) 注释）；无 GFM 反引号数学与反斜杠变体 |
| B-21 | Mermaid | 依赖 `mermaid ^12.2.0`；[diagram/index.ts:11](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/utils/diagram/index.ts#L11) | 完整 | 生态 | ≡ | ✅ | 进程内离线引擎（QuickJS + 完整 mermaid.js），[veil-mermaid-offline/src/render.rs](../../crates/veil-mermaid-offline/src/render.rs)；`BlockKind::Mermaid`，[model.rs:602-604](../../crates/veil-core/src/syntax/model.rs#L602-L604) |
| B-22 | 其他图表引擎（PlantUML/Vega-Lite/Vega/Flowchart.js/Sequence） | [diagram/index.ts:6-27](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/utils/diagram/index.ts#L6-L27)；依赖 `vega`/`vega-embed`/`flowchart.js`/`plantumlServer` | 完整 | 产品 | ⊃（Typora 只内置 Mermaid 等少数） | ✗ | 只有 Mermaid 一种图表块。PlantUML 走远端服务（`plantumlServer` 默认 `plantuml.com`），与 Veil 离线原则冲突；Vega/Flowchart/Sequence 可离线但未引入 |
| B-23 | 脚注 | [footnote](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/extra/footnote/index.ts)；解析入口默认 `footnote:false`（[markdownToState.ts:35](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/state/markdownToState.ts#L35)），偏好默认 false（[preferences.ts:205](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L205)） | 开关 | 生态 | ≡ | ✅ | `[^id]` + 定义块，[model.rs:634-637](../../crates/veil-core/src/syntax/model.rs#L634-L637)；渲染/导出见 [html/footnote.rs](../../crates/veil-core/src/html/footnote.rs) 与 README:105 |
| B-24 | Front matter | [frontmatter/index.ts:13-22](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/extra/frontmatter/index.ts#L13-L22)：YAML `---`、TOML `+++`、JSON `;;;` 或 `{}`；`frontMatter` 默认 true（[markdownToState.ts:41](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/state/markdownToState.ts#L41)） | 完整 | 生态 | ≡ | ◐ | 只支持 YAML/TOML，[model.rs:650-653](../../crates/veil-core/src/syntax/model.rs#L650-L653)；**无 JSON front matter**；仅首块识别（与 MarkText 一致） |
| B-25 | GitHub Alerts | [githubAlert](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/extra/githubAlert/index.ts)；`githubAlerts` 默认 false（[preferences.ts:214](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L214)） | 开关 | 生态 | ≡ | ✅ | `Admonition` 五类 + 自定义 `Callout`，[model.rs:622-628](../../crates/veil-core/src/syntax/model.rs#L622-L628)、[callouts.rs](../../crates/veil-core/src/callouts.rs) |
| B-26 | Emoji 短代码 | [rules.ts:40](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/rules.ts#L40) `:name:` + [config/emojis.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/emojis.ts) 词表；词边界约束 [lexer.ts:62-69](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/lexer.ts#L62-L69) | 完整 | 生态 | ≡ | ✗ | 无 `:shortcode:` 语法；只有字体层的 emoji 字形回退（`view/layout/mod.rs:747`），不把短代码转字符 |
| B-27 | 高亮 `==…==` | [rules.ts:85](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/rules.ts#L85)；`highlightSyntax` 默认 false（[preferences.ts:211](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L211)），lexer 门控 [lexer.ts:56](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/lexer.ts#L56) | 开关 | 生态 | ≡ | ✅ | `InlineKind::Highlight`，[model.rs:771-772](../../crates/veil-core/src/syntax/model.rs#L771-L772) |
| B-28 | 上标/下标 | [rules.ts:82-83](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/rules.ts#L82-L83) `^x^` / `~x~`；`superSubScript` 桌面默认 false（[preferences.ts:204](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L204)） | 开关 | 生态 | ≡ | ◐ | 只支持 HTML `<sup>/<sub>`（[model.rs:94-95](../../crates/veil-core/src/syntax/model.rs#L94-L95)），不支持 `^x^`/`~x~` 简写 |
| B-29 | 下划线 | 格式菜单 [format.ts:30-37](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/format.ts#L30-L37)；标记为 `<u>…</u>`（[config/index.ts:43-46](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/index.ts#L43-L46)） | 完整 | 产品 | — | ◐ | 仅 HTML `<u>` 白名单（`HtmlTag::U`，[model.rs:107](../../crates/veil-core/src/syntax/model.rs#L107)）；无 Markdown 标记 |
| B-30 | 行内 diff（GitLab 风格） | [rules.ts:90-95](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/rules.ts#L90-L95)：`{++…++}`/`{--…--}`/`[++…++]`/`[--…--]`；`inlineDiff` 默认 false（[preferences.ts:212](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L212)） | 开关 | 产品 | — | ✗ | 无行内 diff 语法 |

### 2.3 行内与序列化（B-31–B-46）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| B-31 | 粗体 | [strong.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/strong.ts)；`Ctrl+B` | 完整 | 标准 | ≡ | ✅ | `InlineKind::Strong`，[model.rs:757-758](../../crates/veil-core/src/syntax/model.rs#L757-L758) |
| B-32 | 斜体 | [em.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/em.ts)；`Ctrl+I` | 完整 | 标准 | ≡ | ✅ | `Emph`，[model.rs:759-760](../../crates/veil-core/src/syntax/model.rs#L759-L760) |
| B-33 | 行内代码 | [inlineCode.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/inlineCode.ts)；`Ctrl+\`` | 完整 | 标准 | ≡ | ✅ | `Code`，[model.rs:761-762](../../crates/veil-core/src/syntax/model.rs#L761-L762) |
| B-34 | 内联链接 | [link.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/link.ts)；`Ctrl+L` 插入 | 完整 | 标准 | ≡ | ✅ | `Link`，[model.rs:763-764](../../crates/veil-core/src/syntax/model.rs#L763-L764) |
| B-35 | 引用式链接 | [referenceLink.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/referenceLink.ts) | 完整 | 标准 | ≡ | ✅ | 全/简/短形式与「首定义优先」，[syntax/tests.rs:516-555](../../crates/veil-core/src/syntax/tests.rs#L516-L555) |
| B-36 | 引用式图片 | [referenceImage.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/referenceImage.ts) | 完整 | 标准 | ≡ | ✅ | `reference_image_all_forms`，[syntax/tests.rs:546](../../crates/veil-core/src/syntax/tests.rs#L546) |
| B-37 | 图片 | [image.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/image.ts) | 完整 | 标准 | ≡ | ◐ | 本地路径支持 PNG，v1.6 起 WIC 解码多格式（README:95、:116）；远程图默认拦截；无 `![]()` 之外的图床/相对根基准 |
| B-38 | 硬换行与软换行 | [hardLineBreak.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/hardLineBreak.ts)、[softLineBreak.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/softLineBreak.ts)；`softNewlineAsSpace` 默认 false（[config/index.ts:379](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/index.ts#L379)） | 完整 | 标准 + 产品 | ≡ | ◐ | 硬换行按源码保留；软换行是源码真值的一部分，不提供「软换行当空格」的渲染开关；种行内/行尾空格细节见 [syntax/lines.rs](../../crates/veil-core/src/syntax/lines.rs) |
| B-39 | 反斜杠转义 | [backlash.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/backlash.ts) | 完整 | 标准 | ≡ | ✅ | [inline/escape.rs](../../crates/veil-core/src/syntax/inline/escape.rs) |
| B-40 | HTML 实体/数字引用 | [htmlEscape.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/htmlEscape.ts) | 完整 | 标准 | ≡ | ✅ | [html/entities.rs](../../crates/veil-core/src/html/entities.rs) |
| B-41 | 行内 HTML 标签 | [htmlTag.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/htmlTag.ts)、[rawHtml.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/parser/rawHtml.ts) | 完整 | 标准 | ≡ | ◐ | 26 个标签白名单 `HtmlTag`，[model.rs:92-119](../../crates/veil-core/src/syntax/model.rs#L92-L119)；白名单外退回源码文本。白名单 26 个标签是全标签集合的严格子集，按 §0.6 定义记「部分」 |
| B-42 | 代码块语法高亮 | Prism.js ^1.30.0；`highlightSyntax` 默认 false（[preferences.ts:211](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L211)） | 开关 | 产品 | ≡ | ✅ | syntect（fancy-regex），[view/highlight.rs:1](../../crates/veil-ui/src/view/highlight.rs#L1)；语言别名与 75 套语法，[highlight.rs:78-104](../../crates/veil-ui/src/view/highlight.rs#L78-L104) |
| B-43 | 代码块行号 | `codeBlockLineNumbers` 默认 false（[preferences.ts:46](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L46)） | 开关 | 产品 | ≡ | ✗ | 无代码块/源码行号设置；[codeBlockLineNumbers.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/utils/codeBlockLineNumbers.ts) 的等价物不存在 |
| B-44 | `[TOC]` 目录块 | 编辑器不把 `[TOC]` 当语法；只在导出时注入目录（[exportHtml.ts:147](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/exportHtml.ts#L147)、[pdf.ts:36-40](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L36-L40)） | 子集 | 生态 | ⊂（Typora 支持 `[TOC]`） | ✅ | `[TOC]` 渲染为嵌套有序列表，README:26；比 MarkText 更接近 Typora |
| B-45 | 序列化/往返确定性 | [stateToMarkdown.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/state/stateToMarkdown.ts)；测试 [historySerialization.spec.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/__tests__/historySerialization.spec.ts) | 子集 | 标准（工程要求） | — | ✅ | 源码即真值、无编辑时字节相等（README:92、:135；`ast_snapshot`/`fuzz_roundtrip` 测试） |
| B-46 | Markdown 方言开关 | 20+ 布尔开关集中在 [config/index.ts:354-381](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/config/index.ts#L354-L381)：frontMatter/cjkEmphasis/superSubScript/footnote/texMath*/highlightSyntax/inlineDiff/multilineBlockquote/githubAlerts/fancyLists/softNewlineAsSpace/disableHtml 等 | 完整 | 产品 | ⊂（Typora 靠偏好但没这么多语法开关） | ✗ | Veil 方言固定，无逐语法开关；好处是行为可预测、测试矩阵可控（见 12.2 慎用项） |

---

## 3. 导入导出（C，9 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| C-01 | 导入外部文档 | [import/index.vue:30-36](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/import/index.vue#L30-L36) 明示 `.md/.html/.docx/.tex/.wiki`；菜单 [file.ts:157-161](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L157-L161)；实际转换走 pandoc（[actions/file.ts:29-37](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/actions/file.ts#L29-L37)） | 完整 | 产品 | ⊃（Typora 支持更多导入格式） | ✗ | 无导入路径；CLI 只打开 `.md`（[cli.rs](../../crates/veil/src/cli.rs)） |
| C-02 | 导出 HTML | [exportHtml.ts:161](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/exportHtml.ts#L161) `exportStyledHTML`；菜单 [file.ts:163-170](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L163-L170) | 完整 | 标准（导出） | ≡ | ✅ | 自包含 HTML，[export/mod.rs:28-45](../../crates/veil/src/export/mod.rs#L28-L45)；图片可内嵌 data URI、样式随主题 |
| C-03 | 导出 PDF | Chromium `printToPDF`（[actions/file.ts:133](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/actions/file.ts#L133)）；版式/页眉页脚/主题见 [pdf.ts:24-70](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L24-L70) | 完整 | 标准（导出） | ≡ | ✅ | 原生矢量 PDF：书签 [pdf/outline.rs:18](../../crates/veil/src/platform/pdf/outline.rs#L18)、页码/边距/目录页（README:103）；**无页眉页脚与页面尺寸选择** |
| C-04 | Pandoc 多格式导出 | [pandoc.ts:19-29](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/utils/pandoc.ts#L19-L29)：docx/odt/rtf/epub3/latex/rst/org/mediawiki/textile；入口默认隐藏（[preferences.ts:165](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L165)） | 完整 | 产品 | ⊃（Typora 内置部分格式） | ✗ | 无 docx/ePub/LaTeX/MediaWiki 导出；这是 Veil 已声明的产品取向（README:126-137 的导出边界） |
| C-05 | 打印 | [printService.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/services/printService.ts)；菜单 [file.ts:190-196](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L190-L196) | 完整 | 产品 | ≡ | ✅ | GDI 打印对话框 + 与 PDF 共用分页（README:118；[platform/print.rs](../../crates/veil/src/platform/print.rs)） |
| C-06 | 复制为富文本/HTML/纯文本 | `copy-as-rich`/`copy-as-html`/`paste-as-plaintext`（[keybindingsWindows.ts:31-33](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L31-L33)） | 完整 | 产品 | ⊂（Typora 有复制为 HTML/Markdown） | ◐ | 纯文本复制 + HTML→Markdown 粘贴，[clipboard.rs:11](../../crates/veil-ui/src/interaction/clipboard.rs#L11)；无「复制为 HTML/富文本」 |
| C-07 | 导出选项面板 | [exportSettings/index.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/exportSettings/index.vue)；页面尺寸 A3–Tabloid/custom、页眉页脚、标题编号、front matter、主题见 [exportOptions.ts:6-80](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/exportSettings/exportOptions.ts#L6-L80) | 完整 | 产品 | ⊃（Typora 的导出选项较少） | ◐ | 只有「页码/目录页/页边距」三项（[settings/model.rs:270-291](../../crates/veil-ui/src/view/settings/model.rs#L270-L291)） |
| C-08 | 导出主题 | academic / default / liber（[pdf.ts:4-5](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L4-L5)、[exportOptions.ts:67-76](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/exportSettings/exportOptions.ts#L67-L76)） | 完整 | 产品 | ⊃（Typora 用 CSS 主题控制导出） | ✗ | 导出样式跟随当前明/暗主题，无独立导出主题（README:96） |
| C-09 | 图片内嵌/媒体抽取 | HTML 导出内嵌资源；Pandoc 用 `--extract-media`（[pandoc.ts:44-53](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/utils/pandoc.ts#L44-L53)） | 完整 | 产品 | ≡ | ✅ | 相对图片内嵌 data URI，[export/images.rs](../../crates/veil/src/export/images.rs)；缺失/非位图删 `src` 保留 alt |

---

## 4. 文件树 / 搜索 / 大纲（D，12 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| D-01 | 多根文件树 | [tree.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/tree.vue)；多根由 [projectRoots.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/windows/projectRoots.ts)；`File → Add Folder`（[file.ts:50-55](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L50-L55)） | 完整 | 产品 | ⊂（Typora 1.6+ 有文件树，单根） | ✗ | 无文件树模块（全仓无 `FileTree/sidebar` 命中）；只有大纲与 Quick Open |
| D-02 | 新建/重命名/删除/移动 | 侧栏事件 `SIDEBAR::rename`（[tree.vue:540](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/tree.vue#L540)）、`SIDEBAR::remove`（:556）；废纸篓 [trash.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/filesystem/trash.ts)、移动 [sidebarMove.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/filesystem/sidebarMove.ts) | 完整 | 产品 | ⊂ | ✗ | 无文件管理面；只能在系统对话框里另存/打开 |
| D-03 | 拖拽移动与排序 | [useTreeDragDrop.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/useTreeDragDrop.ts)；排序字段 `fileSortBy/fileSortOrder`（[preferences.ts:31-32](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L31-L32)） | 完整 | 产品 | ⊂ | ✗ | 无 |
| D-04 | 最近文件 | [recentDocuments.ts:10](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/recentDocuments.ts#L10) 上限 12；菜单 [file.ts:63-105](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L63-L105) | 完整 | 产品 | ≡ | ✅ | 最近文件 + 当前目录候选，[quick_open.rs:135](../../crates/veil-ui/src/view/quick_open.rs#L135) |
| D-05 | 已打开文件列表 | `openedFilesInSidebar`（[preferences.ts:107](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L107)）、[treeOpenedTab.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/treeOpenedTab.vue) | 完整 | 产品 | ⊂ | ✗ | 多窗口替代；无「已打开文件」汇聚视图 |
| D-06 | 文件夹内全文搜索 | [sideBar/search.vue:250-272](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/search.vue#L250-L272)；ripgrep 参数含隐藏/忽略/符号链接/大小上限；[ripgrepSearcher.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/node/ripgrepSearcher.ts) | 完整 | 产品 | ⊂（Typora 1.7+ 有） | ✗ | 只有文档内查找；无跨文件搜索（README 未列） |
| D-07 | 文档内查找/替换 | [search/index.vue:43-70](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/search/index.vue#L43-L70)：大小写、全词、正则三个独立开关；替换/全部替换 | 完整 | 标准（编辑能力） | ≡ | ◐ | 大小写 + 正则 + 捕获组替换（[search_strategy.rs:62](../../crates/veil-ui/src/view/search_strategy.rs#L62)、:326）；**无全词开关**（README:108 明确以 `\b` 代替） |
| D-08 | 大纲/TOC 面板 | [toc.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/toc.vue)；标题提取 [getTOC.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/state/getTOC.ts) | 完整 | 产品 | ≡ | ✅ | [outline.rs:35](../../crates/veil-ui/src/view/outline.rs#L35)；光标所在标题高亮 `current_index`（:87） |
| D-09 | 大纲位置/换行/折叠 | `tocPosition: left/right`、`wordWrapInToc`（[preferences.ts:29-30](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L29-L30)）；折叠状态持久化 [toc.vue:115-152](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/sideBar/toc.vue#L115-L152) | 完整 | 产品 | ⊂ | ✗ | 固定右侧、无位置/换行/折叠设置；长标题按键宽截断（[outline.rs:159](../../crates/veil-ui/src/view/outline.rs#L159)） |
| D-10 | 标题锚点/复制链接 | [headingCopyLink](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/block/commonMark/headingCopyLink/index.ts)；slug 规则 [slug.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/utils/slug.ts) | 完整 | 产品 | ≡ | ◐ | 标题锚点跳转与导出的 `id` 去重（README:106；[slug.rs](../../crates/veil-core/src/slug.rs)）；无「复制标题链接」菜单项 |
| D-11 | 快速打开 | [commands/quickOpen.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/commands/quickOpen.ts) | 完整 | 产品 | ≡ | ✅ | `Ctrl+P`，候选 = 最近 + 当前目录，[quick_open.rs:135](../../crates/veil-ui/src/view/quick_open.rs#L135) |
| D-12 | 命令面板 | [commandPalette/index.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/commandPalette/index.vue)；`Ctrl+Shift+P` | 完整 | 产品 | ≡ | ✅ | `Ctrl+Shift+P` 命令项 [quick_open.rs:195](../../crates/veil-ui/src/view/quick_open.rs#L195) |

---

## 5. 图片与粘贴（E，9 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| E-01 | 剪贴板图片粘贴 | [clipboard/pasteImage.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/clipboard/pasteImage.ts) | 完整 | 产品 | ≡ | ✅ | 位图写入 `<doc>.assets/` 并插入相对路径，[clipboard.rs:49-60](../../crates/veil-ui/src/interaction/clipboard.rs#L49-L60) |
| E-02 | 拖拽图片插入 | [editor/dragDropImage.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/editor/dragDropImage.ts) | 完整 | 产品 | ≡ | ✅ | 与粘贴共用落盘路径，[clipboard.rs:189](../../crates/veil-ui/src/interaction/clipboard.rs#L189) |
| E-03 | 图片目录与相对路径策略 | `imageFolderPath`、`imagePreferRelativeDirectory`、`imageRelativeDirectoryBase`、`imageRelativeDirectoryName`（[preferences.ts:189-192](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L189-L192)） | 完整 | 产品 | ⊂（Typora 也有，配置更细） | ◐ | 固定 `<doc>.assets/` 增量命名（README:94），无目录/基准配置 |
| E-04 | 图片上传器（PicGo 等） | `currentUploader`（[preferences.ts:253](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L253)）；IPC [uploader.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/ipc/uploader.ts) | 完整 | 产品 | ⊃（Typora 支持多种图床） | ✗ | 无上传通道；Veil 明确不做网络（README:136） |
| E-05 | 图片路径自动补全 | [imagePathAutoComplement.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/utils/imagePathAutoComplement.ts) | 完整 | 产品 | ≡ | ✗ | 无路径补全/候选 |
| E-06 | 图片缩放/对齐 | 未发现缩放句柄或尺寸编辑入口；[ImageSelection.ts:187](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/selection/ImageSelection.ts#L187) 只读取渲染宽度 | 无 | 产品 | ⊂（Typora 支持拖拽缩放） | ✅ | `<img align width height>` + 缩放预览（README:116），**此项 Veil 反超** |
| E-07 | 链接弹窗与点击打开 | [getLinkInfo.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/utils/getLinkInfo.ts)、[linkMouseEvents.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/editor/linkMouseEvents.ts)；`hideLinkPopup`（[preferences.ts:193](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L193)） | 完整 | 产品 | ≡ | ◐ | Ctrl+click 交给系统浏览器 + 右键「Open in Browser/Copy Link Address」（README:104）；无悬停链接弹窗 |
| E-08 | HTML 粘贴转 Markdown | turndown ^7.2.4 + [htmlToMarkdown.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/state/htmlToMarkdown.ts) | 完整 | 产品 | ≡ | ✅ | [html.rs](../../crates/veil-ui/src/html.rs)；优先级：HTML→MD，其次纯文本，最后位图 |
| E-09 | 远程图片 | MarkText 按 `src` 直接载入（含 http/https），加载路径 [loadImageAsync.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/loadImageAsync.ts)、[image.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/inline/renderer/image.ts) | 完整 | 产品 | ≡ | ◐ | 默认拦截，需持久开启 `View → Allow Remote Images`；导出/PDF 永不下载（README:113、:148） |

---

## 6. 快捷键（F，4 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| F-01 | 固定快捷键表 + 菜单加速键 | Windows 表 99 条（[keybindingsWindows.ts:6-100](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L6-L100)）；菜单逐项读取 accelerator（[file.ts:21](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/file.ts#L21) 等） | 完整 | 产品 | ≡ | ✅ | 菜单表 + 快捷键提示同源，[chrome/mod.rs:131-281](../../crates/veil-ui/src/chrome/mod.rs#L131-L281) |
| F-02 | 快捷键自定义 + 冲突检测 | [store/keybindings.ts:76-93](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/keybindings.ts#L76-L93) `getConflicts` + 恢复默认 | 完整 | 产品 | ⊂（Typora 不开放改键） | ✗ | 快捷键编译期固定，无改键/冲突检测 |
| F-03 | 平台差异化键位 | 三份表：[Darwin](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsDarwin.ts)、[Linux](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsLinux.ts)、[Windows](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts) | 完整 | 产品 | ≡ | — | Veil 仅 Windows 产物（README:169），无平台分表 |
| F-04 | IME 与 AltGr 避让 | Windows 表显式避开 `Ctrl+Alt`/AltGr（[keybindingsWindows.ts:2-4](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/keyboard/keybindingsWindows.ts#L2-L4)） | 完整 | 产品 | ≡ | ◐ | IME 是一等公民（候选框跟随、preedit 视图态，README:68）；**AltGr 组合键策略无静态证据，标 NOT_RUN** |

---

## 7. 设置项（G，9 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| G-01 | 设置界面（分类页） | [preference.vue](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/pages/preference.vue)；分类与控件注册 [registry.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/registry.ts) | 完整 | 产品 | ≡ | ◐ | `Ctrl+,` 单页 14 行（13 可编辑 + 1 只读窗口几何），[settings/model.rs:193-303](../../crates/veil-ui/src/view/settings/model.rs#L193-L303)。叶名为「分类页」而实现是单页、无分类导航，按叶名记「部分」 |
| G-02 | 偏好持久化 | [preferenceFile.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/preferences/preferenceFile.ts) | 完整 | 产品 | ≡ | ✅ | `config.toml` 单一来源（README:97） |
| G-03 | Markdown 方言开关 | 语法级布尔开关矩阵 [preferences.ts:196-216](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L196-L216)（fancyLists/footnote/texMath*/highlightSyntax/inlineDiff/multilineBlockquote/githubAlerts/isHtmlEnabled/softNewlineAsSpace 等） | 完整 | 产品 | ⊂ | ✗ | 方言固定，无逐语法开关 |
| G-04 | 编辑器外观 | 字号/行高/行宽/代码字号/代码字体（[preferences.ts:41-50](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L41-L50)） | 完整 | 产品 | ≡ | ◐ | 正文字号/行高/字体/版心边距可调；无代码字体/行宽设置，版心超 1600 px 自动限宽（README:109） |
| G-05 | 文件与编码选项 | 自动保存延迟 5000 ms、EOL、默认编码、自动猜编码、尾随换行（[preferences.ts:21-22、55-60](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L21-L22)、[eol:181-186](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L181-L186)）；编码探测 [encoding.ts:57-80](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/filesystem/encoding.ts#L57-L80) | 完整 | 产品 | ⊂（Typora 有编码/EOL） | ◐ | 编码/BOM 保留、原子写（README:93、P0 表）；**无自动保存延迟、EOL、尾随换行设置** |
| G-06 | 拼写检查 | `spellcheckerEnabled/NoUnderline/Language`（[preferences.ts:102-104](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L102-L104)）+ [spellchecker/index.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/spellchecker/index.ts) | 完整 | 产品 | ≡ | ✗ | 明确非目标（README:130「Spell checking」） |
| G-07 | 自定义 CSS | `customCss`（[preferences.ts:100](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L100)） | 完整 | 产品 | ≡ | ✗ | 无自定义 CSS 入口；主题是编译期常量（[theme](../../crates/veil-ui/src/theme)） |
| G-08 | 界面语言 | `language`（[preferences.ts:38](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L38)）；语料在 [locales](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/locales) | 完整 | 产品 | ≡ | ◐ | zh-CN/en-US + 跟随系统，重启生效（README:171；[i18n](../../crates/veil-ui/src/i18n)）。仅 2 种语言而 MarkText 有 20+，按「与 MarkText 等价」记「部分」 |
| G-09 | 搜索排除/范围 | `searchExclusions`、`searchMaxFileSize`、`searchIncludeHidden`、`searchNoIgnore`、`searchFollowSymlinks`（[preferences.ts:111-115](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L111-L115)） | 完整 | 产品 | ⊂ | ✗ | 无跨文件搜索，故无排除项 |

---

## 8. 平台与打包（H，10 叶）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| H-01 | 三平台构建 | Electron ~45；[electron-builder.yml:120-175](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/electron-builder.yml#L120-L175) win/mac/linux 三组 target | 完整 | 产品 | ≡ | — | 仅 Windows 产物（README:169）；`veil-core` 保持平台无关但不承诺 Linux 支持 |
| H-02 | Windows 安装包 | win：`nsis` + `zip`（[electron-builder.yml:120-136](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/electron-builder.yml#L120-L136)），支持 per-user / machine-wide | 完整 | 产品 | ≡ | ◐ | 单 exe 便携 + 可选 per-user 安装器（README:40-55）；无 machine-wide 安装 |
| H-03 | macOS / Linux 产物 | dmg arm64/x64（[electron-builder.yml:137-158](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/electron-builder.yml#L137-L158)）；AppImage/deb（:159-175） | 完整 | 产品 | ≡ | — | 未构建、未验证（README:169） |
| H-04 | 自动更新 | electron-updater（[actions/marktext.ts:1-76](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/actions/marktext.ts#L1-L76)） | 完整 | 产品 | ≡ | — | 明确不做自动更新/网络（README:136）；只有「检查更新」菜单项打开页面（[chrome/mod.rs:281](../../crates/veil-ui/src/chrome/mod.rs#L281)）。零联网是架构排除，记「不适用」（脚注 ③） |
| H-05 | 单实例与 CLI | 单实例锁 [main/index.ts:70](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/index.ts#L70)；CLI 参数 [cli/parser.ts:44-60](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/cli/parser.ts#L44-L60)：`--new-window/--read-only/--safe/--user-data-dir` 等 | 完整 | 产品 | ⊂（Typora 的 CLI 更少） | ✅ | 命名互斥体单实例 [ipc.rs:232](../../crates/veil/src/platform/ipc.rs#L232)；CLI 打开文件（[cli.rs](../../crates/veil/src/cli.rs)）；无 `--read-only` 等参数 |
| H-06 | 文件关联 | [electron-builder.yml:83-114](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/electron-builder.yml#L83-L114)：md/markdown/mmd/mdown/mdtxt/mdtext | 完整 | 产品 | ≡ | ✅ | README「Open .md Files with Veil」；[platform/assoc.rs](../../crates/veil/src/platform/assoc.rs) |
| H-07 | 系统拼写检查 | [spellchecker/index.ts:23-69](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/spellchecker/index.ts#L23-L69)（Electron session 词典） | 完整 | 产品 | ≡ | ✗ | 明确非目标（README:130） |
| H-08 | 原生标题栏/系统外观 | `titleBarStyle: custom/native`（[preferences.ts:23](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L23)）；[nativeTheme.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/app/nativeTheme.ts) | 完整 | 产品 | ⊂ | ✅ | 深色标题栏/Mica（Windows 专属，README:97、:133） |
| H-09 | 崩溃恢复/检查点 | [checkpointService.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/applicationState/checkpointService.ts)、[closeCoordinator.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/applicationState/closeCoordinator.ts) | 完整 | 产品 | ≡ | ✅ | `recovery.dat` 原子快照（[recovery.rs:32-60](../../crates/veil-ui/src/document/recovery.rs#L32-L60)）+ 版本历史（README:120） |
| H-10 | 外部文件监视 | chokidar + 轮询开关（[watcher.ts:4、:279-285](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/filesystem/watcher.ts#L279-L285)） | 完整 | 产品 | ≡ | ✅ | notify 事件线程（[platform/watch.rs](../../crates/veil/src/platform/watch.rs)）；外部修改三态提示（P0 表 A 组） |

---

## 9. 主题入口（I，5 叶；只盘点功能，取舍交设计侧）

| ID | 叶子 | MarkText 实现事实 | MT | 性质 | Typora/TPT | Veil | Veil 证据与差距 |
|---|---|---|---|---|---|---|---|
| I-01 | 内置主题数量与入口 | [assets/themes](https://github.com/marktext/marktext/tree/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/themes) 下 33 个 `*.theme.css`；主题选择器 [prefComponents/theme](https://github.com/marktext/marktext/tree/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/theme) | 完整 | 产品 | ⊃（Typora 主题靠社区 CSS） | ◐ | 只有 light/dark/system 三态（README:97），无主题清单 |
| I-02 | 跟随系统 | `followSystemTheme` + `lightModeTheme/darkModeTheme`（[preferences.ts:97-99](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L97-L99)） | 完整 | 产品 | ≡ | ✅ | 顶层 `mode = system/light/dark`（README:97） |
| I-03 | 自定义 CSS | `customCss`（[preferences.ts:100](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L100)）；主题加载 [util/theme.ts](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts) | 完整 | 产品 | ≡ | ✗ | 无自定义 CSS；[视觉契约](../design/visual-contract.md) 以常量/门禁固化色彩 |
| I-04 | 导出主题 | academic / liber / default（[pdf.ts:4-5](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L4-L5)） | 完整 | 产品 | ⊃ | ✗ | 导出样式绑定当前明/暗主题，无独立导出主题 |
| I-05 | 代码/Mermaid 主题 | CodeMirror 主题目录 [themes/codemirror](https://github.com/marktext/marktext/tree/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/themes/codemirror)；`mermaidLightTheme/mermaidDarkTheme`（[preferences.ts:92-93](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L92-L93)） | 完整 | 产品 | ⊂ | ◐ | Mermaid 随明/暗切换（[render.rs:21](../../crates/veil-mermaid-offline/src/render.rs#L21)）；代码高亮用 syntect 固定主题，无选择器 |

---

## 10. 覆盖统计

统计口径：叶子 = 上表一行；等级以 **Veil 当前实现**为准（不是 MarkText 是否支持）。共 **113 叶**。跨版本对比限制见脚注 ①。

| 分支 | 叶子数 | ✅ 已覆盖 | ◐ 部分 | ✗ 缺失 | — 不适用 |
|---|---:|---:|---:|---:|---:|
| A 编辑模式 | 9 | 5 | 0 | 3 | 1 |
| B Markdown 语法 | 46 | 33 | 7 | 6 | 0 |
| C 导入导出 | 9 | 4 | 2 | 3 | 0 |
| D 文件树/搜索/大纲 | 12 | 4 | 2 | 6 | 0 |
| E 图片与粘贴 | 9 | 4 | 3 | 2 | 0 |
| F 快捷键 | 4 | 1 | 1 | 1 | 1 |
| G 设置项 | 9 | 1 | 4 | 4 | 0 |
| H 平台与打包 | 10 | 5 | 1 | 1 | 3 |
| I 主题入口 | 5 | 1 | 2 | 2 | 0 |
| **合计** | **113** | **58** | **22** | **28** | **5** |
| **占比** | 100% | **51.3%** | **19.5%** | **24.8%** | **4.4%** |

**读数**：

1. **语法层（B）覆盖最高（33/46）**，且 6 个缺失全部是非标准扩展（TeX 变体、Emoji、行内 diff、代码行号、其他图表、方言开关），没有 CommonMark/GFM 基础语法缺失。
2. **产品面（D/E/G/H/I）是缺口集中区**：文件树 6 项缺失、设置 4 项缺失、主题 2 项缺失，都是「编辑内核之外」的能力。
3. **不适用有 5 项**：侧栏显隐（A-07）、平台分表（F-03）、三平台构建（H-01）、macOS/Linux 产物（H-03）、自动更新（H-04），前四项是 Veil 单平台/单窗口形态的直接结果，H-04 是零联网定位的直接结果（脚注 ③）。
4. **反向差距（Veil 有、MarkText 无）**：表格列宽拖拽（B-14 的 Veil 侧）、图片对齐/缩放（E-06）、`[TOC]`（B-44）、字节级往返（B-45）、原生 PDF 书签（C-03）。这说明 Veil 不是全面落后，而是「内核强、工作面窄」。

---

## 11. 对 Veil 最值得借鉴的 10 项

排序依据：日常频率 × 与 Veil「本地/单文件/源码真值」的一致性 × 是否能在不新增网络与重依赖的前提下落地。

| # | 借鉴项 | 对应叶子 | 具体做法（基于 MarkText 事实） | 为什么值得 |
|---|---|---|---|---|
| 1 | 文件树（多根 + 文件操作 + 拖拽/排序） | D-01/D-02/D-03 | 侧栏树 + `Add Folder` 多根 + 新建/重命名/删除/移动 + 拖拽；排序字段 created/modified/title | Veil 现在只能 Quick Open，长文档项目的「打开→管理→写」闭环不完整；P0 报告 §5 第 7 条已点名「文件树」（最近文件与会话恢复已补齐，树仍缺） |
| 2 | 文件夹内全文搜索 | D-06 | 结果分组「文件 → 命中行」，流式返回、可取消；提供隐藏/忽略/大小上限选项 | 与 Veil 本地架构天然相容；不需要网络，可先用纯 Rust 遍历实现，再评估是否值得引入 ripgrep 二进制 |
| 3 | 多标签 + 已打开文件列表 | A-05/D-05 | 标签栏 `Ctrl+T/Ctrl+W`、`Ctrl+Tab` 循环；侧栏「已打开」分区 | Veil 用多窗口替代，但跨文档来回跳转成本高；标签是「同一窗口内的会话」而非新架构 |
| 4 | 只读/阅读模式 | A-04 | 独立只读态；进入后禁用编辑类菜单与快捷键，保留大纲/查找/复制 | 校对、演示、阅读场景刚需；实现上只是输入门控 + 菜单禁用，不改内核 |
| 5 | Markdown 方言开关（做少量预设，不做 20 个布尔） | B-46/G-03 | 至少提供「标准 / GFM+扩展 / 严格」三档，或单独开关 footnote、front matter、Alerts、TeX 变体 | MarkText 的教训是「开关太多」；Veil 的教训是「全开且不可关」——中间路线是预设 |
| 6 | 快捷键自定义 + 冲突检测 | F-02 | 改键 UI + `getConflicts` 式占用检测 + 恢复默认 | 专业用户迁移成本最低的一刀；不改内核，只改键位表 |
| 7 | 导出选项面板 + 导出主题 | C-07/C-08 | 页面尺寸、页眉页脚、标题编号、导出主题独立于屏幕主题 | Veil 的 PDF 已有书签/目录/页码/边距，补选项即可从「能导出」到「能交付」 |
| 8 | 图片目录策略 + 路径补全 | E-03/E-05 | 可选 `<doc>.assets/`、固定 assets 目录、相对文档/相对根；输入 `![](` 时补全本地图片名 | 多文档仓库/静态站点用户的高频摩擦；Veil 现在固定一种命名 |
| 9 | 大纲位置/折叠 + 复制标题链接 | D-09/D-10 | 大纲左/右切换、长标题换行、折叠状态持久化；标题右键「复制链接」 | Veil 大纲已有跳转与当前标题高亮，补这三个细节即可对齐 Typora 的长文体验 |
| 10 | 源码模式与代码块行号 | B-43/A-01 | 源码模式显示行号；围栏代码块可选行号 | 技术写作与代码评审场景的基础设施；MarkText 两处都做了，Veil 两处都缺 |

> 主题机制（I-03「主题即数据」）只作为**设计侧输入**记录，不在本文件推荐取舍：需求已明确主题取舍由设计侧分析。

---

## 12. 最不值得照搬的 5 项

| # | 不照搬项 | 对应叶子 | 理由 |
|---|---|---|---|
| 1 | Electron 三平台 + 自动更新 | H-01/H-02/H-03/H-04 | 体积、常驻内存、安装器与签名成本全面上升，且自动更新需要网络与遥测式基础设施；与 Veil「单 exe、离线、零运行时」的身份直接冲突。Veil 现有的 portable exe + 可选 per-user 安装器已覆盖同一用户价值 |
| 2 | 网络型能力（PlantUML 远端渲染、图床上传、默认加载远程图） | B-22/E-04/E-09 | 破坏「文档不出机器」的可验证承诺；MarkText 的 PlantUML 默认指向 `plantuml.com`，图片上传器依赖 PicGo。Veil 的远程图已做成默认关闭、导出永不下载，这个边界不应退回 |
| 3 | Pandoc 外部进程做导入/转换 | C-01/C-04 | 引入外部二进制、版本漂移、路径解析与错误面（MarkText 为此写了 `resolveCommand`、`shouldMirrorMedia`、警告聚合等大量胶水）；Veil 的「无外部依赖」比多 9 种导出格式更重要 |
| 4 | 五套图表引擎全量打包 | B-22 | mermaid + vega + vega-embed + flowchart.js + sequence + plantuml 的体积与攻击面远超收益；Veil 已用离线 mermaid 覆盖流程图/时序/甘特/思维导图等主流类型，其余属长尾 |
| 5 | contenteditable/DOM 作为编辑真值 | A-01/A-05（整体架构） | muya 以 DOM 为渲染与选区真值（`block/base`、`utils/snabbdom`），因此需要独立的源码模式编辑器、HTML↔Markdown 双向转换与大量 DOM 选区补丁；Veil 的 rope + 自绘布局 + 源码真值不应为此改写。照搬会同时失去「字节级往返」与「零跳动光标」两项既有优势 |

**附带慎用（不计入 5 项）**：B-46 的 20+ 方言布尔开关。单个开关便宜，组合是乘法；MarkText 用 `markdownToState` 的 options 逐项门控，测试矩阵随之膨胀。若借鉴，应做「预设档位」而不是暴露全部开关。

---

## 13. 「语法标准要求」与「MarkText 产品选择」的分界

### 13.1 分类结果

| 类别 | 叶子 | 数量 | Veil 状态 |
|---|---|---:|---|
| **标准**（CommonMark 0.31.2 / GFM 0.29 的语法与渲染） | B-01–B-13、B-16、B-17、B-31–B-37、B-39–B-41 | 25 | ✅ 22 / ◐ 3（B-07 宽松列表语义、B-37 图片格式与远程边界、B-41 标签白名单子集）/ ✗ 0 |
| **生态约定**（Pandoc 或事实标准扩展，非 GFM 规范） | B-18–B-25、B-27、B-28、B-30、B-38、B-44、B-46 | 14 | ✅ 7 / ◐ 3 / ✗ 4（含 B-46 方言开关） |
| **产品选择**（MarkText 自己的编辑/工作流/打包决策） | 其余全部（A、C、D、E、F、G、H、I 与 B-14/B-15/B-29/B-42/B-43/B-45） | 74 | 见第 10 节分表 |

> 计数说明：B-45（往返确定性）是工程不变量而非语法，计入产品/工程类；B-14/B-15 是标准语法的**编辑交互**，也计入产品类，避免把「语法支持」和「编辑手感」混为一谈。

### 13.2 三条结论

1. **Veil 没有标准层缺口。** 25 个标准叶中 0 缺失（22 ✅ / 3 ◐）；这与 CHANGELOG v3.1.4「结构 652/652、精确 HTML 652/652」一致（文档可证实，未在本沙箱复跑；与 MarkText 594/652 的可比性见脚注 ②）。三个 ◐ 是渲染/格式/白名单边界，不是解析缺失。
2. **MarkText 的「支持 Pandoc selective」本质是产品策略，不是标准。** 脚注、Alerts、高亮、上下标、行内 diff、fancy lists 默认关闭；front matter 与 `$` 数学虽然默认开，也同样由逐语法开关门控。把这些开关当成「Markdown 标准」会误判 Veil 的缺口性质。
3. **Veil 的缺口几乎全在「产品面」。** 28 项缺失中，5 项与 Veil 已声明的非目标同向（Pandoc 导入、Pandoc 转换、图床上传、系统拼写、网络型图表引擎；自动更新已按架构排除改记不适用），其余 23 项是可评估的增强；**语法标准层不需要补课，工作流层需要补齐**。

---

## 14. 差异、未决与 NOT_RUN 清单

### 14.1 事实源差异（需要回填或裁决）

1. **`docs/parity/typora-parity-tree.md` 在基线 `7ca5f82` 不存在，在 R19 树内存在（215 叶）**：本文件仍按 P0/syntax-matrix 格式组织；若要映射到 TPT，应把 A–I 分支映射过去并复核叶子粒度。
2. **`docs/pipeline/icm-project-pipeline.md` 在基线 `7ca5f82` 不存在，在 R19 树内存在（ST0–ST10）**：初稿无法引用 ST1 的阶段定义、退出条件、交付物；R19 已可引用，回填时应按该文档核对，不补造流程。
3. **`marktexts.com.cn` 与仓库不一致**：版本 0.17.1 vs 0.25.0-dev、6 款主题 vs 33 个主题文件；站点非仓库声明的官方域（README 指向 `marktext.me`）。已按用户要求以仓库为准。
4. **MarkText 仓库结构已变**：monorepo `packages/{desktop,muya,website}`；旧资料里的 `src/main`、`src/muya/lib` 路径不再成立。
5. **README 与代码不一致**：README 只写 HTML/PDF，代码另有 Pandoc 9 格式（默认隐藏）；引用功能清单时需注明默认可见性。
6. **默认值两层不一致**：`superSubScript` 在 muya 默认 true、桌面偏好默认 false；`focusMode` 旧版曾是空实现（测试注释明说），当前已修复。

### 14.2 NOT_RUN（当前环境无法验证）

- **MarkText 运行行为**：未执行 `pnpm install` / 构建 / 启动；所有 MarkText 结论来自静态代码与仓库文档。Typora 未安装，Typora/TPT 列全部为公开资料推断。
- **Veil 交互与真机行为**：Linux 沙箱无 cargo/rustc，未构建、未运行测试；涉及光标、IME、DPI、打印、PDF、跨平台、性能的结论均为静态判定。
- **Typora 对照**：无同机实测，`⊃/⊂/≡` 只表示公开能力面的相对关系，不表示质量或性能。
- **AltGr 组合键策略**（F-04）：Veil 侧无静态证据，标 NOT_RUN。
- **MarkText 视觉与主题实际效果**：只盘点文件与入口，未渲染截图。

### 14.3 可复现命令（只读）

```bash
git clone --depth 1 https://github.com/marktext/marktext.git /tmp/marktext
git -C /tmp/marktext log -1 --format='%H %ci %s'   # b35418715b83cc1f83b66014a1d12c52886966fb
# 关键事实均可用 grep/read 复核，例如：
grep -n "file.export-file.pdf" /tmp/marktext/packages/desktop/src/main/keyboard/keybindingsWindows.ts
grep -n "case 'plantuml'" /tmp/marktext/packages/muya/src/utils/diagram/index.ts
```

## 15. 口径脚注

### 15.1 脚注 ①：分域不对称，本表不可与其它 113 叶版本逐项相减

113 = 113 是巧合：本树 A 9 / B 46，并行的另一版 113 叶树是 A 5 / B 52，另有 6 个域各差 1–2 叶；按语义配对，本树有 14 叶在并行版无对应，并行版有 10 叶在本树无对应。因此「8 个 covered→partial」只在同名叶口径成立，完整账目（12 项下行、5 项上行、1 项 N/A 边界）见 [R19 对账](marktext-parity-tree-r19-reconciliation.md) §2–§3 与 §7。统计只在本树叶集合内自洽，禁止跨叶集合直接相减或混用比例。

### 15.2 脚注 ②：652/652 与 MarkText 594/652 的口径

§13.2 的「652/652」指 Veil Suite B（规范化 HTML 比对）基线（[conformance.rs:50-53](../../crates/veil-core/tests/conformance.rs#L50-L53)）。MarkText 的 594/652 出自其仓库 `packages/muya/test/spec/conformance.md:19`，语料同为 CommonMark 0.31.2 的 652 例（npm 依赖 `commonmark-spec@0.31.2`，`packages/muya/package.json:103`），但判定是 `renderToStaticHTML(..., {sanitize:false})` 后经 `compareHtml`（`normalizeHtml` 后全等，`packages/muya/test/spec/runner.ts:127-137`），且该数字是 `expected-failures.json` 回归锁快照。结论：**同一案例集、不同测试套件，仅「规范化 HTML」一档可比**；不得用 Veil 的 A/C/D 套件对 594 作差，也不得据此宣称超越。详见对账文档 §8。

### 15.3 脚注 ③：H-04 记「不适用」而不是「缺失」

Veil 的定位是纯本地、零联网（README:136 明确不做自动更新与网络），没有更新通道不是待补功能，而是架构排除；记「缺失」会把不适用项计入 backlog，并让「28 项缺失」的口径失真。若未来引入更新通道，应同步修订 README 的非目标声明与本表。

---

## 16. 合并裁决表（6 处差异 + H-04，唯一终值）

| 叶 | R19 | 旧树 | 裁决 | 判据与证据 | 进补丁 |
|---|---|---|---|---|---|
| B-41 行内 HTML 标签 | ✅ | 部分 | ◐ | 26 变体白名单（[model.rs:92-119](../../crates/veil-core/src/syntax/model.rs#L92-L119)），CommonMark 允许任意标签，属严格子集 | 是 |
| G-01 设置界面（分类页） | ✅ | 部分 | ◐ | 单页 14 行、无分类导航（[settings/model.rs:193-303](../../crates/veil-ui/src/view/settings/model.rs#L193-L303)），与叶名「分类页」不符 | 是 |
| G-08 界面语言 | ✅ | 部分 | ◐ | 仅 zh-CN/en-US，MarkText 有 20+（[i18n](../../crates/veil-ui/src/i18n)） | 是 |
| B-24 Front matter | ◐ | 已覆盖 | ◐（驳回放宽） | MarkText 解析 `---`/`+++`/`;;;`/`{}` 四种（`packages/muya/src/block/extra/frontmatter/index.ts:13-22`），`frontmatterType: '-'` 只是默认插入样式；Veil 仅 YAML/TOML，属子集 | 否 |
| B-38 硬换行与软换行 | ◐ | 已覆盖 | ◐（驳回放宽） | `softNewlineAsSpace` 是真实开关（`packages/muya/src/config/index.ts:379`，默认 false）；Veil 固定语义、无此开关，属子集 | 否 |
| G-04 编辑器外观 | ◐ | 已覆盖 | ◐（驳回放宽） | MarkText 有 `codeFontSize`/`codeFontFamily`/`editorLineWidth`（`packages/desktop/src/shared/preferences/schema.json:92-133`）；Veil 只有正文字号/行高/字体/版心（[settings/model.rs:193-303](../../crates/veil-ui/src/view/settings/model.rs#L193-L303)） | 否 |
| H-04 自动更新 | ✗ | 不适用 | — | 零联网是架构排除（README:136），不是待补功能 | 是 |

**终值：58 已覆盖 / 22 部分 / 28 缺失 / 5 不适用**（113 叶，与 §10 表逐行一致，不再保留第二个统计）。

**3 处放宽统一驳回理由**：它们的共同前提是「MarkText 也没有这个能力」，逐条核对源码后前提均不成立——JSON front matter、软换行开关、代码字体/行宽都真实存在；按 §0.6 的「等价/子集」口径，Veil 侧只能记 ◐。若上游仍要放宽，须先证明 Veil 具备对应能力（JSON front matter、`softNewlineAsSpace`、代码字体或代码字号任一）。

---

**本文件不含任何构建产物，未修改 Veil 产品代码，未执行 git 写操作。**

