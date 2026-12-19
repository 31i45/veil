# Typora Parity Tree v0（TPT v0）

> 对象：Veil `main` / 基线提交 `7ca5f82`（v3.1.5，2026-12-14）
> 标杆：Typora（版本未核实，见 §0.3）官方支持文档镜像 `support.typoraio.cn`，抓取日 2026-12-18
> 性质：**只读行为模型**。Typora 闭源，本树不是源码导出，而是「用户可见行为 + 官方文档证据 + Veil 代码证据」的对照表。
> 作者：Veil 产品负责人；用途：P0 阶段门的 parity 审计底稿。
> 方法：ICM（Interpretable Context Methodology）× UNIX 目录树 × 单一职责叶子。

## 0. 阅读须知

### 0.1 证据分级（只允许这四级）

| 级别 | 含义 | 本树的使用方式 |
|---|---|---|
| **DOC** | Typora 官方支持文档（`support.typoraio.cn`）明文 | 引用页面 slug + 原句/要点；**不**把文档没写的当事实 |
| **CSS** | 官方文档中给出的 CSS 选择器/属性片段（Typora 主题即 CSS） | 标注为 CSS，并注明「来自文档内嵌 CSS，未取得主题 `.css` 原文件」 |
| **SCREENSHOT** | 官方文档截图或实机截图 | 本树 **0 条**：文档站截图存在，但本轮未逐张目视核对，不冒充证据 |
| **HANDS-ON** | 本机安装 Typora 实测 | 本树 **0 条**：未购买、未安装（与基线报告一致） |

规则：

1. 文档未记载的行为写 `UNVERIFIED`，不得用「Typora 应该……」补齐。
2. 缺文档 ≠ Typora 没有该功能；只表示**本轮无法证明**。
3. Veil 侧证据一律给 `文件:行号`；无法给出代码路径的写 `未实现`，并附检索命令。
4. `parity` 只表示**行为面存在且可验证**，不表示质量、性能、审美已等同（见 §0.4）。

### 0.2 Typora 证据注册表（DOC）

所有页面均抓取自 `https://support.typoraio.cn/<slug>/`，HTTP 200，抓取日 2026-12-18。正文中以下列代号引用。

- 一个代号至少对应一个 slug；`TYPO`、`LICENSE`、`ACTIVATE` 是多页代号，展开集合写在「slug」列。
- 代号必须被正文引用，slug 必须出现在附录 A 的 80 行枚举表里；两条一致性由 `coverage.md §1.3` 的脚本断言，不靠人工记忆。

| 代号 | slug | 本树用到的核心内容 |
|---|---|---|
| FM | File-Management | 文件型编辑器、文件树/文章列表、全局搜索、标签、最近、Quick Open、排序、文件操作、JumpList |
| SEARCH | Search | 文档内查找替换、跨文件搜索（大小写/整词/正则）、Quick Open |
| EXPORT | Export | HTML/图片/PDF/Word/ODT/RTF/ePub/LaTeX/Wiki/OPML/RevealJS、Pandoc、页眉页脚、元数据、封面、导出项 |
| AUTOSAVE | Auto-Save | Windows/Linux 自动保存（默认 5 分钟）、未保存草稿恢复 |
| VC | Version-Control | macOS 系统版本；**Windows/Linux 不提供版本控制**，只有草稿 |
| SHORTCUT | Shortcut-Keys | 菜单快捷键全集、快捷键自定义（conf.user.json） |
| TABLE | Table-Editing | 表格创建、行列增删、列宽、对齐、行列拖拽 |
| MATH | Math | MathJax、物理包、mhchem、交叉引用、自动编号、行内公式兼容模式 |
| MDREF | Markdown-Reference | GFM 语法总表；P3 逐条语法的证据来源 |
| DIAGRAM | Draw-Diagrams-With-Markdown | Mermaid 等图表 |
| IMAGES | Images | 拖放/粘贴/选择插入、相对路径、`typora-root-url`、删除/移动/重命名图片 |
| UPLOAD | Upload-Image | 图床上传（iPic/uPic/PicGo 等） |
| YAML | YAML | Front Matter、导出变量、PDF 元数据、每文件配置 |
| TOC | TOC | `[toc]`、层级控制、自动编号、导出 TOC |
| OUTLINE | Outline | 大纲面板、当前标题高亮、过滤、平铺/折叠、导出大纲 |
| QUICK | Quick-Start | 首次启动引导、界面分区说明、文档站入口 |
| FOCUS | Focus-and-Typewriter-Mode | 专注模式、打字机模式及偏好 |
| ZOOM | Zoom | 菜单缩放、捏合、Ctrl+滚轮 |
| WORD | Word-Count | 状态栏字数、行/字符/阅读时间、选区计数、中文口径 |
| SPELL | Spellcheck | 系统拼写、词典下载、学习/取消学习；中日文不检查 |
| CODE | Code-Fences | 语法高亮、复制代码、行号、自动折行、缩进、默认语言 |
| COPY | Copy-and-Paste | 多格式剪贴板、纯文本粘贴、Copy as Markdown、无主题复制、Copy as HTML |
| LINKS | Links | 引用式链接、自动链接、本地文件链接、内部链接、打开协议 |
| PAGEBREAK | Page-Breaks | 自动分页（CSS）、强制分页、打印分页 |
| THEMES | About-Themes | 6 套内置主题、CSS 主题、浅/深独立主题、主题文件夹、主题库 |
| CSS | Add-Custom-CSS | `base.user.css`、`[theme].user.css`、CSS 调试 |
| TYPO | Line-Spacing / Width-of-Writing-Area / Typeset | 行距/段距 CSS、版心宽度 CSS、两端对齐/垂直书写/RTL |
| STRICT | Strict-Mode | 严格 GFM 模式（`#Header` 不识别等） |
| SMARTY | SmartyPants | 智能引号、破折号、省略号、输入时/渲染时转换、Unicode 标点重映射 |
| HTML | HTML | 行内/块级 HTML、实体、视频/音频/嵌入、`<script>` 原样显示、限制 |
| RTL | RTL | `direction: rtl` 实验支持 |
| TASK | Task-List | 任务列表与快速改状态 |
| LIST | List-Style | 有序/无序/嵌套列表样式定制 |
| LINEBREAK | Line-Break | 单换行、空白、Enter 语义、Markdown 换行 |
| PREF | Advance-Config | `conf.user.json`：字体、隐藏菜单栏、keyBinding、启动参数 |
| WIN | Typora-on-Windows | 非管理员安装、JumpList、命令行、右键新建、置顶、深色、行尾 |
| LAUNCH | Launch-Arguments | 启动参数、代理、flags |
| SHELL | Use-Typora-From-Shell-or-cmd | 命令行调用 |
| LANG | Languages-Support | 约 30 种界面语言 |
| LICENSE | License-Agreement / purchase | 商业许可、试用/购买、设备数 |
| ACTIVATE | activation / My-License | 激活、许可证管理、离线激活 |
| SYSTEM | System-Requirements | 系统要求 |
| MEDIA | Media | 视频/音频/网页嵌入 |
| TEXT | Text-Snippet | Typora **明确不支持**文本片段 |

### 0.3 本轮无法验证的 Typora 事实（D 级）

- Typora 具体版本号、安装包签名与体积：未安装、未下载（`typora.io` 与 `theme.typora.io` 在本沙箱 TLS 阻断；仅镜像可达）。
- 实机交互：光标手感、滚动惯性、IME 候选窗、打印对话框、文件关联行为：`HANDS-ON = 0`。
- 主题 `.css` 原文与默认行高：只拿到文档内嵌 CSS 片段（如 GitHub 主题 `line-height: 1.6`），未取得主题文件。
- 文档未记载的能力（命令面板、版本历史、标签页等在 Windows 的行为）：`UNVERIFIED`，不作为要求。
- 价格、许可条款细节、更新策略：只读文档，未购买授权。

### 0.4 状态与层的定义

**状态**（互斥，必须四选一）：

| 状态 | 判定 |
|---|---|
| `parity` | Veil 存在同一用户场景下的等价行为，且有可执行夹具；不评价质量 |
| `partial` | 有用户路径，但存在本叶「目标」中点名的边界 |
| `missing` | 无用户路径；给检索证据 |
| `non-goal` | 已有产品决策不做；需在 `coverage.md` 标注是「已决」还是「待拍板」 |
| `differentiator` | **仅 D 枝**：Veil 独有/领先点，不参与 parity 统计，必须绑定指标 |

**层**（重要度，写在叶子标题中，不是新增字段）：

| 层 | 含义 | 典型 |
|---|---|---|
| **A** | 核心写作闭环；缺一项就不能声称 parity | 编辑、渲染、文件、保存、PDF、主题基线 |
| **B** | 日常迁移/审美/平台必需 | 文件树、全局搜索、表格、图片、快捷键、多语言 |
| **C** | 外围、低频、平台特定或实验性 | RTL、垂直书写、JumpList、Shell 集成 |

### 0.5 叶子 schema（固定 13 字段，不增不减）

每个叶子固定包含：`id / path / 单一职责 / 用户可见行为 / Typora 证据 / Veil 当前 / 目标 / 状态 / 测试夹具 / 视觉规格 / 性能预算 / 负责人 / 风险`。

- 父节点只做分组与路由，**不承担验收**；任何验收只发生在叶子。
- 一个叶子只描述**一个行为契约**或**一个视觉契约**；禁止「杂项/其他/高级功能」桶。
- `path` 是稳定 slug，不随文档章节标题变化。
- `负责人` 用角色名（产品/UX/视觉/内核/渲染/平台/QA/安全/文档），不用人名。
- `视觉规格` 引用 `docs/design/visual-contract.md` 的节号；无视觉产出的叶子写「无」。
- `性能预算` 引用 `coverage.md §5 Metric Contract` 的指标 ID；非性能叶写「无」。

（本节即 ICM 的叶子 contract；ICM 采纳/不采纳见 §1。）

## 1. ICM 对齐

### 1.1 ICM 来源与快照

| 项 | 值 |
|---|---|
| 仓库 | `https://github.com/RinDig/icm-architect`（MIT） |
| 取得方式 | `codeload.github.com` tarball，`main` 分支，2026-12-18 |
| 快照 SHA-256 | `c4f479287905fad458a34f2ed68f21862e1330a241c44c6e5515f60fceaa2937`（`repo.tar.gz`） |
| 已读文件 | `README.md`、`SKILL.md`（122 行）、`references/core.md`（72 行）、`references/forms.md`、`references/system-map.md`（124 行）、`assets/templates/object.md`、`process.md`、`stage-CONTEXT.md` |
| 状态 | **ICM: VERIFIED（快照级）**；未取得 commit SHA（GitHub API 限流），以 tarball 哈希锁定 |

ICM 的定义（`SKILL.md:9`）：用目录结构承担编排——编号文件夹表达顺序、层级表达上下文范围、纯 Markdown 承载状态；入口文件是 catalog，只路由不装内容。

### 1.2 采纳的 ICM 规则（直接来自 ICM）

| ICM 规则 | 出处 | 在 TPT 中的落点 |
|---|---|---|
| 一个文件夹一个职责（Unix/Parnas） | `SKILL.md:17` | 一个叶子一个行为契约；父枝只分组 |
| 目录是 catalog，不装书 | `SKILL.md:18`、`core.md:63` | 主枝只放路由表与计数；验收只在叶子 |
| 每步以 check 结束 | `SKILL.md:22`、`core.md:50` | 每叶必须有 `测试夹具` + `视觉规格`/`性能预算`；没有 check 的叶子不得标 `parity` |
| 不建空桶、不过度结构化 | `SKILL.md:67`、`system-map.md:47` | 不设「杂项/其他」；Typora 明确不支持的（文本片段）不造叶子 |
| 一事实一居所，链接优于复制 | `SKILL.md:24`、`core.md:64` | Typora 行为只在叶子写一次；跨叶引用写叶子 ID，不复制长文 |
| 状态在盘上 | `SKILL.md:25` | `状态` 是唯一验收状态；不写「进行中」之类的口头状态 |
| 冷读 walk test | `SKILL.md:94-107` | `coverage.md §2` 的冷读测试：只读树 + 覆盖报告能否回答「X 在哪、什么状态、缺什么」 |
| 闭集节点类型 | `system-map.md:38`（`_meta/schema.md`） | 11 主枝 + `differentiators` 闭集；叶子 13 字段闭集 |
| 引用到源码，不把 map 变成第二份规格 | `system-map.md:17` | Veil 只引 `文件:行号`；不复制实现 |
| universe: live / leftover / ghost | `system-map.md:21-24` | 折叠进 `状态` + `风险`：`missing` 但 README 宣称已做的记为 ghost，写入风险；不新增字段 |
| 变更影响 Hits / Does not hit | `system-map.md:96-101` | 每叶 `风险` 写「改这里会/不会影响谁」的一阶影响 |
| 无引用不删、先提案再迁移 | `SKILL.md:84-90` | 本轮只读新建 `docs/parity/`，不移动任何既有文件 |

### 1.3 本地适配（不是 ICM 原样）

| ICM 形态 | TPT 的适配 | 理由 |
|---|---|---|
| 独立 workspace + `AGENTS.md` + 编号文件夹 | 既有仓库内 `docs/parity/` 两文件 | 交付要求限定两文件；在仓库里再造 11 个文件夹属过度结构化 |
| Pipeline 的 `output/` 交接 | 叶子 → `coverage.md` 统计 → 阶段门判定 | 单次分析，不是重复生产线 |
| `CONTEXT.md` 每文件夹一份 | 每主枝开头一张 3 行路由表；叶子自带 contract | 避免 11 份空壳合同 |
| 每步上下文 < 8000 tokens | 每叶 ≤ 120 词、每主枝 ≤ 1 屏（约 150 行） | 同一可审计目标，按阅读单位缩放 |
| factory / product 分目录 | 证据注册表（§0.2）= factory；叶子与覆盖报告 = product | 不复制文档原文，只引 slug |
| 模板复制实例化 | 叶子统一 13 字段模板 | 同形才可脚本统计 |

### 1.4 ICM 四项自检（对 TPT 执行）

| 检查 | 方法 | 结果 |
|---|---|---|
| 单一职责 | 逐叶读「单一职责」，出现 `和/与/以及` 连接两个可独立验收的行为即拆 | 见 `coverage.md §3`；记录的拆分见 P2/P3 |
| 重叠 | 以 `path` 与「用户可见行为」比对；同一行为不得出现在两枝 | 见 `coverage.md §3`；`differentiators` 与 parity 严格分居 |
| 孤儿 | 每个叶子必须有父枝；每个父枝至少 1 叶；每个叶子至少 1 条 Typora 证据 | 见 `coverage.md §3` |
| 每叶可验证 | 每叶必须有 `测试夹具`（现有或待建）与可观测判据 | 见 `coverage.md §3`；`missing` 叶以「待建夹具」显式登记 |

### 1.5 不采纳 ICM 的部分（及理由）

1. **不建编号 stage 文件夹**：TPT 是分类树，不是有顺序的生产线；编号只用于叶子 ID 的稳定排序。
2. **不写 `AGENTS.md` 入口**：仓库已有 `README.md`/`docs/` 路由；新增入口会制造第二事实源。
3. **不引入 `_tools/index.py` 生成索引**：本轮交付禁止新增脚本文件；统计用一次性命令并在 `coverage.md` 记录命令，保证可复算。
4. **不把 `universe` 变成第 14 个字段**：用户给定 13 字段闭集；用 `状态` + `风险` 承载 ghost/leftover 语义。
5. **不做 ICM 的 Build/Restructure 迁移**：本轮只读；任何仓库重组都超出授权。

## 2. 主枝路由（catalog）

| 枝 | 名称 | 叶子数 | 验收焦点 | 负责人 |
|---|---|---:|---|---|
| P1 | 产品与模式 | 20 | 信息架构、模式、面板、设置 | 产品 / UX |
| P2 | 编辑与输入 | 27 | 文本操作、查找、IME、输入法边界 | 内核 / UX |
| P3 | Markdown 内容 | 45 | 语法、块/行内对象、内容能力 | 内核 |
| P4 | 视觉系统 | 26 | 排版、主题、主题生态、界面外观 | 视觉 |
| P5 | 导出与打印 | 24 | 导出格式、PDF、打印、分页 | 平台 / 产品 |
| P6 | 平台集成 | 18 | 文件关联、系统对话框、DPI、文件系统 | 平台 |
| P7 | 性能 | 11 | 启动/击键/滚动/内存/体积 | 渲染 |
| P8 | 信任与恢复 | 11 | 保存、恢复、冲突、隐私、安全渲染 | 安全 / QA |
| P9 | 分发与安装 | 12 | 安装、卸载、签名、许可、平台覆盖 | 安全 / 发布 |
| P10 | 文档与引导 | 9 | 帮助、参考、排障、反馈 | 文档 |
| D | differentiators | 12 | Veil 要赢的点（不混入 parity） | 产品 |
| **合计** | | **215** | parity 203 + differentiator 12 | |

> 计数由叶子 `id` 前缀统计（命令见 `coverage.md §1`）；本表必须与报告一致。

## 3. P1 产品与模式

> 路由：产品形态 → 视图模式 → 导航面板 → 全局 chrome → 设置。叶子只管行为，不重复 P2 的文本操作、P4 的视觉令牌。

### P1-01 · A · 文件型单文档工作流

- **id**: P1-01
- **path**: `product-modes/01-workflow/single-file-document`
- **单一职责**: 以磁盘上的单个 `.md` 文件为唯一工作单位，不引入项目/库/工作区概念。
- **用户可见行为**: 打开即一个文档；保存写回原文件；没有「项目」侧栏或工作区切换。
- **Typora 证据**: DOC [FM] “As a file based Markdown editor, Typora does not have concepts like ‘default working folder’…”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: `crates/veil-ui/src/document/doc_state/open.rs:1-17`（打开/最近即文档）；`crates/veil-ui/src/document/session.rs:1-4`（会话只记最近路径）。
- **目标**: 保持文件型单文档；不引入 vault/项目层。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/io.rs`（打开/保存/另存为路径）。
- **视觉规格**: 无（状态栏文件名沿用 `visual-contract.md §9` 图标规则之外的既有布局）。
- **性能预算**: 无（启动见 P7-01）。
- **负责人**: 产品
- **风险**: 若未来加文件树（P1-11），不得把「文件夹」升级成隐式工作区，否则破坏单文档模型。

### P1-02 · A · 多窗口

- **id**: P1-02
- **path**: `product-modes/01-workflow/multi-window`
- **单一职责**: 在不改变当前窗口文档/光标/脏状态的前提下打开一个独立编辑窗口。
- **用户可见行为**: 菜单「新建窗口」/`Ctrl+Shift+N` 打开新窗口；两窗各自持有文档。
- **Typora 证据**: DOC [SHORTCUT] File 表 “New Window — Ctrl + Shift + N / Command + Shift + N”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/input.rs:106-107`（`Action::NewWindow`）；`crates/veil/src/platform/ipc.rs:1-22`（跨进程新窗口协议）。
- **目标**: 保持独立窗口语义，不引入跨窗口共享文档。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/chrome_ui.rs`（新窗口动作）；`crates/veil/src/platform/ipc.rs` 内联测试。
- **视觉规格**: 无（窗口材质见 P4-26）。
- **性能预算**: 多窗口资源见 P7-10。
- **负责人**: 平台
- **风险**: 若引入标签页会波及撤销栈/自动保存/窗口几何三处状态，当前明确不做（见 P1 范围外说明）。

### P1-03 · A · 实时渲染编辑

- **id**: P1-03
- **path**: `product-modes/02-modes/live-rendered-editing`
- **单一职责**: 在同一个编辑面内把 Markdown 语法即时呈现为渲染态，光标进入时展开源码。
- **用户可见行为**: 输入 `**x**` 后立即显示粗体；光标进入标记区显示源码；离开后收回。
- **Typora 证据**: DOC [MDREF] “Span elements will be parsed and rendered right after typing. Moving the cursor to the middle of a span element will expand that element into the Markdown source.”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-ui/src/document/block_index.rs:11-34`（脏块增量索引）；`crates/veil-ui/src/view/layout/mod.rs:603-632`（编辑态/视图态双呈现）。
- **目标**: 保持「源码即真值 + 光标处显标记」；不做第二份富文本模型。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`；`crates/veil-ui/src/app_tests/blocks.rs`。
- **视觉规格**: `visual-contract.md §3.1`（正文 16/22）与 §6.2（样式叠加顺序）。
- **性能预算**: 击键 P7-03；首帧 P7-02。
- **负责人**: 内核
- **风险**: 任何「渲染期改写源码」都会破坏往返一致性（D-01），视为回归。

### P1-04 · A · 源码模式

- **id**: P1-04
- **path**: `product-modes/02-modes/source-mode`
- **单一职责**: 一键把整篇文档切换为纯 Markdown 源码视图，并保持光标与滚动位置。
- **用户可见行为**: `Ctrl+/` 切换；表格/公式也显示源码；再切回渲染态位置不跳。
- **Typora 证据**: DOC [SHORTCUT] View 表 “Source Code Mode — Ctrl + /”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/input.rs:118-119`；`crates/veil-ui/src/view/source_layout.rs:1-12`（纯文本行几何）。
- **目标**: 同一文档真值的视图切换，非第二文档。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/view.rs`；`crates/veil-ui/src/view/source_layout.rs` 内联测试。
- **视觉规格**: 源码行号开关见 P2-21；字体沿用代码字阶 `visual-contract.md §3.3`。
- **性能预算**: 大文档切换见 P7-04。
- **负责人**: 内核
- **风险**: 导出/打印必须强制渲染态（README 已声明），否则会产生源码泄漏。

### P1-05 · B · 专注模式

- **id**: P1-05
- **path**: `product-modes/02-modes/focus-mode`
- **单一职责**: 压暗当前段之外的正文，只保留当前写作块为正常对比度。
- **用户可见行为**: 菜单切换专注模式；非当前段整体变淡；关闭即恢复。
- **Typora 证据**: DOC [FOCUS] “When ‘Focus Mode’ is enabled, Typora will fade out other contents except current line/block.”。来源 `https://support.typoraio.cn/Focus-and-Typewriter-Mode/`。
- **Veil 当前**: `crates/veil-ui/src/paint/mod.rs:748-756`（按当前块压暗）。
- **目标**: 压暗强度走视觉契约，不引入可调滑块。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/view.rs`（模式开关）；`crates/veil-ui/src/paint/mod.rs:937-947`（焦点态）。
- **视觉规格**: `visual-contract.md §5` alpha 阶梯（非当前内容压暗 40%）。
- **性能预算**: 无（每帧已有块遍历）。
- **负责人**: 视觉
- **风险**: 压暗若用任意 alpha 会破坏八档 alpha 契约（§5）。

### P1-06 · B · 打字机模式

- **id**: P1-06
- **path**: `product-modes/02-modes/typewriter-mode`
- **单一职责**: 输入时滚动文档，使光标保持在视口垂直中部。
- **用户可见行为**: 开启后连续输入，光标位置固定在屏幕中部，文本向上滚动。
- **Typora 证据**: DOC [FOCUS] “Typewriter mode … scrolls the article to keep current caret fixed when typing.”。来源 `https://support.typoraio.cn/Focus-and-Typewriter-Mode/`。
- **Veil 当前**: `crates/veil-ui/src/paint_overlay.rs:18-30`（目标滚动位）；`:1187-1192`（开启时钳位到首尾）。
- **目标**: 仅输入驱动；文档首尾无法居中时贴边，不制造空白。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/paint_overlay.rs` 内联测试；`crates/veil-ui/src/app_tests/view.rs`。
- **视觉规格**: 无（滚动位置，不改排版）。
- **性能预算**: 滚动 P7-05。
- **负责人**: 渲染
- **风险**: 与平滑滚动（P4-25）叠加时可能出现双滚动源，需明确只有一个真值。

### P1-07 · B · 视图缩放与全屏

- **id**: P1-07
- **path**: `product-modes/02-modes/zoom-fullscreen`
- **单一职责**: 整体缩放编辑视图，并提供无边框全屏。
- **用户可见行为**: `Ctrl+=`/`Ctrl+-`/`Ctrl+0`、`Ctrl+滚轮` 缩放 50%–300%；`F11` 全屏。
- **Typora 证据**: DOC [ZOOM] “You could zoom in / out the view from view menu…”; DOC [SHORTCUT] “Toggle Fullscreen — F11”。来源 `https://support.typoraio.cn/Zoom/`、`.../Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/input.rs:133-138`；`crates/veil-ui/src/app/frame.rs:596`（滚轮缩放）。
- **目标**: 缩放只影响视图，不改文档字号设置；全屏不进入独立模式。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/input.rs:314-330`（缩放/全屏键位）。
- **视觉规格**: 缩放后仍走 `visual-contract.md §3` 的字号/行高比例，不产生非整数像素令牌。
- **性能预算**: 高 DPI/4K 见 P7-11。
- **负责人**: 渲染
- **风险**: 缩放是会话态（README 声明不持久化），与 Typora 的持久化差异未核实，标 UNVERIFIED 不视为缺口。

### P1-08 · A · 侧栏容器

- **id**: P1-08
- **path**: `product-modes/03-navigation/sidebar-container`
- **单一职责**: 提供一个可开合的侧栏容器，承载大纲/文件/文章三类面板。
- **用户可见行为**: 侧栏可显示/隐藏；同一时刻展示一种导航内容。
- **Typora 证据**: DOC [FM] “Typora has two types of sidebar: Outline Panel / File Tree / File List”；DOC [OUTLINE] 可从 View → Outline 开合。来源 `https://support.typoraio.cn/File-Management/`、`.../Outline/`。
- **Veil 当前**: `crates/veil-ui/src/chrome/mod.rs:215-217`（仅大纲开关）；`crates/veil-ui/src/view/outline.rs:1-14`（右侧停靠，无容器抽象）。
- **目标**: 容器化三种面板，但不改变「大纲是常驻面板」的现语义。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app_tests/view.rs`（大纲开合）。
- **视觉规格**: `visual-contract.md §6.4`（浮层与停靠面板）。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 容器化会改变正文版心宽度来源，需同步 P4-05 与 P4-27。

### P1-09 · B · 大纲导航与当前节高亮

- **id**: P1-09
- **path**: `product-modes/03-navigation/outline-navigation`
- **单一职责**: 列出文档标题、点击跳转，并标记光标所在节。
- **用户可见行为**: 大纲列出 H1–H6；点击条目跳转；滚动/编辑时当前条目标记。
- **Typora 证据**: DOC [OUTLINE] “click an outline item to quickly navigate… the Header of the current active section will be marked”。来源 `https://support.typoraio.cn/Outline/`。
- **Veil 当前**: `crates/veil-ui/src/view/outline.rs:87-100`（`current_index`）；`crates/veil-ui/src/interaction/panels.rs`（开合/跳转）。
- **目标**: 当前节高亮与点击跳转同源，不维护第二份标题列表。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/outline.rs:263-275`（当前节判定）；`app_tests/view.rs`。
- **视觉规格**: `visual-contract.md §6.4`（面板宽 240、行高 surface 令牌）。
- **性能预算**: 无（标题数线性）。
- **负责人**: UX
- **风险**: 标题 slug 与导出锚点共用规则（`veil-core/src/slug.rs`），改一处必须同时验证 P5-14。

### P1-10 · C · 大纲过滤与折叠

- **id**: P1-10
- **path**: `product-modes/03-navigation/outline-filter-collapse`
- **单一职责**: 在大纲内按关键词过滤标题，并在平铺/可折叠两种视图间切换。
- **用户可见行为**: 输入关键词只剩匹配标题；可切平铺或折叠层级。
- **Typora 证据**: DOC [OUTLINE] “Filter / Search in Headers… Flat / Collapse Outline”。来源 `https://support.typoraio.cn/Outline/`。
- **Veil 当前**: 未实现（`grep -rin 'outline.*filter\|collaps' crates` 无命中；大纲仅全量列表）。
- **目标**: 过滤是视图态；折叠不改变文档标题层级。
- **状态**: missing
- **测试夹具**: 待建：`crates/veil-ui/src/view/outline.rs` 过滤/折叠纯函数测试。
- **视觉规格**: 沿用面板行高与缩进令牌，不新增字号。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 折叠状态若持久化会引入第二状态源；建议会话态。

### P1-11 · A · 文件树

- **id**: P1-11
- **path**: `product-modes/03-navigation/file-tree`
- **单一职责**: 以层级树展示当前文件夹内受支持的文档，并支持开合文件夹。
- **用户可见行为**: 打开文件夹后左侧出现树；文件夹可展开；点击文件打开。
- **Typora 证据**: DOC [FM] “File Tree (display loaded folder in tree hierarchy)”；“only folder and files that are supported by Typora … will be displayed”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: 未实现（`grep -ri 'file_tree\|sidebar' crates --include='*.rs'` 0 命中；无文件夹模型）。
- **目标**: 只读展示 + 打开；文件写操作拆到 P1-16，避免一个叶子承担两件事。
- **状态**: missing
- **测试夹具**: 待建：`crates/veil-ui/src/app_tests/tree.rs`（多级目录夹具 + 非 Markdown 过滤）。
- **视觉规格**: `visual-contract.md §6.4` 面板几何；树缩进用 4 的倍数（§间距）。
- **性能预算**: 大目录见 P7-09。
- **负责人**: UX
- **风险**: 文件树会把「单文档」升级为「文件夹上下文」，需先拍板 D6（基线报告 §8）。

### P1-12 · B · 文章列表

- **id**: P1-12
- **path**: `product-modes/03-navigation/article-list`
- **单一职责**: 以扁平列表展示当前文件夹的文章，并可按父文件夹分组。
- **用户可见行为**: 列表模式显示同层/跨层文章；可开/关「按文件夹分组」。
- **Typora 证据**: DOC [FM] “File List (display files in loaded folder as lists)”；排序项 “Group by Folder”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: 未实现（无文件列表；Quick Open 仅候选，不是常驻列表）。
- **目标**: 列表与树共享同一文件枚举源，避免两套排序。
- **状态**: missing
- **测试夹具**: 待建：与 P1-11 共用目录夹具。
- **视觉规格**: 行高沿用面板 surface 令牌。
- **性能预算**: 同 P7-09。
- **负责人**: UX
- **风险**: 与文件树同时存在时的切换状态需定义默认值，否则用户每次启动都要重选。

### P1-13 · A · 全局搜索（含标签检索）

- **id**: P1-13
- **path**: `product-modes/03-navigation/global-search`
- **单一职责**: 跨当前文件夹内文件搜索文本，并支持大小写/整词/正则；`#tag` 作为普通文本检索。
- **用户可见行为**: `Ctrl+Shift+F` 打开搜索；结果按文件分组；可开关大小写/整词/正则。
- **Typora 证据**: DOC [FM] “Global Search… Tags: Typora does not support #tags natively… search ‘#tags’ in the global search”；DOC [SEARCH] “it supports toggles of case sensitive / insensitive, match whole word, and match with regular expression”。来源 `https://support.typoraio.cn/File-Management/`、`.../Search/`。
- **Veil 当前**: 未实现（仅文档内查找 `view/search_strategy`；`grep -ri global_search` 0 命中）。
- **目标**: 结果只读预览 + 跳转；不做索引缓存（首版线性扫描，交给 P7-09 预算）。
- **状态**: missing
- **测试夹具**: 待建：多文件夹具 + 大小写/整词/正则三组断言。
- **视觉规格**: 搜索面板沿用浮层几何（`visual-contract.md §6.4`）。
- **性能预算**: P7-09（1 万文件线性扫描上限）。
- **负责人**: UX / 内核
- **风险**: 标签若未来要结构化，需独立语法决策；本叶只覆盖「按文本搜 #tag」。

### P1-14 · B · Quick Open

- **id**: P1-14
- **path**: `product-modes/03-navigation/quick-open`
- **单一职责**: 用模糊过滤在最近文件与当前目录文件中快速打开一个文档。
- **用户可见行为**: `Ctrl+P` 弹出浮层；输入过滤；↑↓ 选择；Enter 打开；Esc 关闭。
- **Typora 证据**: DOC [FM] “Open Quickly… Ctrl+P… fuzzy search to find & open files in the current folder”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: `crates/veil-ui/src/view/quick_open.rs:1-10`；`crates/veil-ui/src/chrome/mod.rs:140-144`。
- **目标**: 候选只来自最近 + 当前目录；不递归扫描整个磁盘。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/quick_open.rs` 内联测试（去重/过滤/边界）。
- **视觉规格**: 浮层 520 宽、10 行可见（`quick_open.rs:18-24`）。
- **性能预算**: 候选上限见 `quick_open.rs:25-27`，无独立指标。
- **负责人**: UX
- **风险**: 与命令面板共用骨架；改过滤算法会同时影响 P2 之外的命令入口。

### P1-15 · B · 最近文件与文件夹

- **id**: P1-15
- **path**: `product-modes/03-navigation/recent-items`
- **单一职责**: 记录并展示最近打开的文件/文件夹，支持置顶与清理。
- **用户可见行为**: File 菜单出现最近文件；最近文件夹可置顶/移除/清空。
- **Typora 证据**: DOC [FM] “Recent files / folders… File → Open Recent… pin… clear”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: `crates/veil-ui/src/chrome/mod.rs:340-362`（最近文件动态菜单）；`crates/veil-ui/src/document/session.rs:1-4`（上限 10）。文件夹/置顶未实现。
- **目标**: 文件最近已够；文件夹最近随 P1-11 一起设计，不先做半套。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/document/session.rs` 内联测试（保序/去重/截断）。
- **视觉规格**: 菜单项沿用 `chrome` 菜单几何。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 最近列表是明文路径（隐私面），需与 P8-07 一致。

### P1-16 · A · 文件树文件操作

- **id**: P1-16
- **path**: `product-modes/03-navigation/file-operations`
- **单一职责**: 在文件树内新建/重命名/复制/删除/移动文件或文件夹，并支持撤销与刷新。
- **用户可见行为**: 右键菜单出现新建/重命名/删除/复制路径/在资源管理器中显示；排序可切；可手动刷新。
- **Typora 证据**: DOC [FM] “Actions in File Sidebar… Open / Open in New Window / Undo File Operations / New File/Folder / Duplicate / Rename / Delete / Copy File Path / Reveal…”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: 未实现（无文件树；`/register` 仅文件关联，不做文件操作）。
- **目标**: 只做「不破坏外部引用」的最小集；删除进回收站；撤销仅最近一次（Typora 同口径）。
- **状态**: missing
- **测试夹具**: 待建：临时目录 + 重命名/删除/移动/撤销各一例。
- **视觉规格**: 右键菜单沿用 `view/ctx_menu.rs` 几何。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 文件操作是不可逆用户数据面；未做冲突检测前不得默认覆盖。

### P1-17 · B · 启动会话恢复

- **id**: P1-17
- **path**: `product-modes/04-lifecycle/startup-session`
- **单一职责**: 启动时决定打开哪个文档（上次文件/默认文件夹/命令行）。
- **用户可见行为**: 重开上次文档；可用启动参数指定文件；可配置默认文件夹。
- **Typora 证据**: DOC [FM] “Reopen Last File on Launch… Preferences Panel → General → On Launch”；“Set Default Folder on Launch… launch options”。来源 `https://support.typoraio.cn/File-Management/`。
- **Veil 当前**: `crates/veil-ui/src/document/session.rs:3-4`（首行 = 会话恢复目标）；`crates/veil-ui/src/document/doc_state/open.rs:7-16`（载入最近）。默认文件夹/启动面板未实现。
- **目标**: 启动决议只保留一条优先级链，不新增隐式状态。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app_tests/io.rs`；`session.rs` 内联测试。
- **视觉规格**: 无。
- **性能预算**: 冷启动 P7-01。
- **负责人**: 产品
- **风险**: 崩溃恢复（P8-02）优先级必须高于会话恢复，否则会用旧会话覆盖未保存草稿。

### P1-18 · B · 菜单栏与右键菜单

- **id**: P1-18
- **path**: `product-modes/05-chrome/menus`
- **单一职责**: 提供文件/编辑/视图/帮助等菜单与上下文菜单，并保证每一项有可见启用态。
- **用户可见行为**: 顶部菜单可键盘操作；右键菜单随上下文变化；禁用项有原因。
- **Typora 证据**: DOC [SHORTCUT] “You can find shortcut keys on the right side of each menu item within the menu bar”；DOC [TABLE] 右键菜单增删行列。来源 `https://support.typoraio.cn/Shortcut-Keys/`、`.../Table-Editing/`。
- **Veil 当前**: `crates/veil-ui/src/chrome/mod.rs:131-282`；`crates/veil-ui/src/view/ctx_menu.rs:1-40`；禁用原因 `chrome/mod.rs:923-953`。
- **目标**: 菜单是唯一动作目录；命令面板与右键菜单从同一表派生。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/chrome/tests.rs`（菜单表/禁用态）；`app_tests/chrome_ui.rs`。
- **视觉规格**: 菜单排版沿用 `visual-contract.md §3.1`（UI 13/18）与 §6.4。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 新增菜单项必须同时进 i18n 两语言与命令面板，否则出现第三套入口。

### P1-19 · B · 状态栏

- **id**: P1-19
- **path**: `product-modes/05-chrome/status-bar`
- **单一职责**: 在窗口底部显示文件名/保存态/外部变更/字数/行列等状态，并按优先级降级。
- **用户可见行为**: 状态栏显示文件名与保存时间；窄窗口先省略低优先级段；错误常驻。
- **Typora 证据**: DOC [WORD] “Word count is displayed on status bar (Windows/Linux)… Typora also counts lines, and characters, and estimated reading time”；DOC [SPELL] 状态栏拼写图标。来源 `https://support.typoraio.cn/Word-Count/`、`.../Spellcheck/`。
- **Veil 当前**: `crates/veil-ui/src/chrome/mod.rs:682-755`（优先级/分段/统计文案）；统计见 `crates/veil-ui/src/stats.rs:1-8`。
- **目标**: 保持「文件名 > 保存态 > 外部变更 > 源码模式」的降级顺序；字符数与阅读时间未做。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/chrome/tests.rs`（状态栏降级）；`app_tests/chrome_ui.rs`。
- **视觉规格**: `visual-contract.md §3.1`（UI 13/18）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 增加「字符数/阅读时间」会拉宽状态栏，需先验证 520px 最小窗口仍能降级。

### P1-20 · A · 偏好设置面板

- **id**: P1-20
- **path**: `product-modes/05-chrome/preferences`
- **单一职责**: 提供可键盘操作的设置面板，修改后立即生效并持久化。
- **用户可见行为**: `Ctrl+,` 打开；可改主题/语言/字体/字号/行高/边距/导出页码等；重启后保留。
- **Typora 证据**: DOC [SHORTCUT] “Preference — Ctrl + ,”；DOC [PREF] `conf.user.json` 高级设置；各页引用 Preferences 的 General/Editor/Appearance/Markdown/Image/Export 分区。来源 `https://support.typoraio.cn/Shortcut-Keys/`、`.../Advance-Config/`。
- **Veil 当前**: `crates/veil-ui/src/view/settings/model.rs:194-293`（13 项 + 只读几何）；`crates/veil-ui/src/theme/config.rs:264-295`；持久化 `app/theme_config.rs:104-124`。
- **目标**: 设置项与 `config.toml` 一一对应；不引入「设置搜索」。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/settings/mod.rs` 内联测试（14 行/写回）；`app_tests/persist.rs`。
- **视觉规格**: `visual-contract.md §6.4`（模态几何）；行高 surface 令牌。
- **性能预算**: 无。
- **负责人**: 视觉 / 产品
- **风险**: Typora 的设置分区远多于 14 行；继续加项前必须先删冗余项，否则模态会变成功能清单。

## 4. P2 编辑与输入

> 路由：选区/删除 → 剪贴板 → 输入增强 → 查找 → 统计/输入法。Markdown 语法本身在 P3。

### P2-01 · A · 事务化撤销与重做

- **id**: P2-01
- **path**: `edit-input/01-history/undo-redo`
- **单一职责**: 以事务为单位撤销/重做编辑，一次用户操作等于一个撤销步。
- **用户可见行为**: `Ctrl+Z`/`Ctrl+Y` 逐步回退/前进；表格结构变更、行移动各为一步。
- **Typora 证据**: DOC [SHORTCUT] Edit 表列出剪切/复制/粘贴/全选，**未列 Undo/Redo**；按通用编辑器基线，Typora 侧 `UNVERIFIED`。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-core/src/history.rs:1-20`；`crates/veil-ui/src/editor/apply.rs:1-40`（事务入口）。
- **目标**: 撤销组只由编辑事务产生，视图切换/缩放不入栈。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/history.rs` 内联测试；`app_tests/app.rs`（多步撤销）。
- **视觉规格**: 无。
- **性能预算**: 大历史见 P7-07。
- **负责人**: 内核
- **风险**: Typora 侧证据弱；若盲测发现合并粒度不同，只能改事务边界，不能改 `history.rs` 的栈语义。

### P2-02 · A · 双击选词与三击选行

- **id**: P2-02
- **path**: `edit-input/02-selection/word-line`
- **单一职责**: 双击选中一个词，三击选中一行。
- **用户可见行为**: 双击任一词选中整词；三击选中整行（含行尾）。
- **Typora 证据**: DOC [SHORTCUT] “Select Word — Ctrl + D”；鼠标双击/三击未在文档明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/interaction/mouse.rs:431-473`（点击计数分发/选词/选行）。
- **目标**: 词边界走字素簇，不把 CJK 标点并入词。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/interaction/mouse.rs` 内联测试。
- **视觉规格**: 选择底色走 `visual-contract.md §5` 的 `sel` 档。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 双击与 Ctrl+click 打开链接（P6-09）共享命中区，改动需同时回归两者。

### P2-03 · B · 选句与样式范围

- **id**: P2-03
- **path**: `edit-input/02-selection/sentence-style-scope`
- **单一职责**: 选中当前句，或选中光标所在的整段行内样式范围。
- **用户可见行为**: `Ctrl+L` 选句/表格行；`Ctrl+E` 选样式范围/表格单元格。
- **Typora 证据**: DOC [SHORTCUT] “Select Line/Sentence — Ctrl + L”；“Select Style Scope — Ctrl + E”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: 未实现（`input.rs` 无 `Ctrl+L`/`Ctrl+E` 绑定；仅表格 Tab 导航）。
- **目标**: 句子边界按 CJK/拉丁标点分别定义，不复用「行」。
- **状态**: missing
- **测试夹具**: 待建：`crates/veil-ui/src/interaction/keys.rs` 选句/样式范围用例。
- **视觉规格**: 选择底色同 P2-02。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 与表格「选行」语义冲突（Typora 在表格里 Ctrl+L 选行）；需先定义上下文分派。

### P2-04 · A · 删除块/段落

- **id**: P2-04
- **path**: `edit-input/03-delete/block-paragraph`
- **单一职责**: 删除光标所在的整段块级内容（标题/段落/列表项）。
- **用户可见行为**: 触发后整块消失，周围块合并且一次可撤销。
- **Typora 证据**: DOC [Delete-Range] “Delete Paragraph / Block… remove current paragraph-level blocks”。来源 `https://support.typoraio.cn/Delete-Range/`。
- **Veil 当前**: 未实现（无「删块」动作；`Alt+↑/↓` 仅移行）。
- **目标**: 块删除 = 一个事务；不留下空块。
- **状态**: missing
- **测试夹具**: 待建：`crates/veil-ui/src/editor/edit_ops.rs` 块删除 + 撤销用例。
- **视觉规格**: 删除后块间距立即重排，不留幽灵高度。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 删除块会跨过不可见标记（表格/公式），必须复用块边界而非文本换行。

### P2-05 · B · 删除行/句（上下文相关）

- **id**: P2-05
- **path**: `edit-input/03-delete/line-sentence`
- **单一职责**: 在段落中删当前句、在表格中删当前行、在代码/公式中删当前行、空块则删块。
- **用户可见行为**: 同一命令随上下文改变删除范围。
- **Typora 证据**: DOC [Delete-Range] “In a paragraph, delete line / sentence will delete current sentence. In a table, it delete current table row. In code block or math block, it remove current line…”来源 `https://support.typoraio.cn/Delete-Range/`。
- **Veil 当前**: 未实现（无该上下文命令；表格行删除走右键菜单，代码块无删行命令）。
- **目标**: 只在四种上下文内分派，不做通用「删行」。
- **状态**: missing
- **测试夹具**: 待建：段落/表格/代码/公式四上下文 × 撤销。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: UX / 内核
- **风险**: 与 P2-18 的「删除行 non-goal」区分：这里不是代码编辑器的删行快捷键，而是 Typora 的上下文删除语义。

### P2-06 · B · 删除词

- **id**: P2-06
- **path**: `edit-input/03-delete/word`
- **单一职责**: 删除光标前/后的一个词，且不跨行。
- **用户可见行为**: `Ctrl+Backspace`/`Ctrl+Delete` 删除一个词；行首/行尾停住。
- **Typora 证据**: DOC [SHORTCUT] “Delete Word — Ctrl + Shift + D”；DOC [Delete-Range] “Delete Word…”。来源 `https://support.typoraio.cn/Shortcut-Keys/`、`.../Delete-Range/`。
- **Veil 当前**: `crates/veil-ui/src/input.rs`（`Ctrl+Backspace/Delete` 绑定）；`crates/veil-ui/src/editor/edit_ops.rs`（按词删除）。
- **目标**: 词边界与 P2-07 导航同源。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/editor/edit_ops.rs` 内联测试；`app_tests/app.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: Typora 的 `Ctrl+Shift+D` 与 Veil 的 `Ctrl+Backspace` 键位不同，属键位差异而非行为缺口。

### P2-07 · A · 光标导航（字素/词/行/文档首尾）

- **id**: P2-07
- **path**: `edit-input/04-caret/navigation`
- **单一职责**: 按字素、词、视觉行、文档首尾移动光标，并可扩展选择。
- **用户可见行为**: 方向键/`Ctrl+←→`/`Home`/`End`/`Ctrl+Home`/`Ctrl+End`/`PgUp`/`PgDn` 均落在合法字素边界。
- **Typora 证据**: DOC [SHORTCUT] “Jump to Top — Ctrl + Home”“Jump to Bottom — Ctrl + End”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/input.rs:60-100,230-240`；`crates/veil-ui/src/editor/caret.rs`。
- **目标**: 视觉行与逻辑行分离；上下移动保持 goal column。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/editor/caret.rs` 内联测试；`app_tests/blocks.rs`。
- **视觉规格**: 光标闪烁/焦点态见 `visual-contract.md §6`（caret 2px）。
- **性能预算**: 击键 P7-03。
- **负责人**: 内核
- **风险**: CJK 组合字符与 emoji ZWJ 必须按字素簇，否则退格会切坏字符。

### P2-08 · A · 剪切/复制/粘贴

- **id**: P2-08
- **path**: `edit-input/05-clipboard/cut-copy-paste`
- **单一职责**: 通过系统剪贴板完成纯文本剪切/复制/粘贴。
- **用户可见行为**: `Ctrl+X/C/V` 作用于选区；粘贴保留换行；不产生富文本副作用。
- **Typora 证据**: DOC [COPY] “Cut/Copy/Paste” 与多格式剪贴板说明；DOC [SHORTCUT]。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: `crates/veil-ui/src/interaction/clipboard.rs:1-40`；`crates/veil-ui/src/input.rs:158-162`。
- **目标**: 纯文本为最低公分母；富文本路径见 P2-11/P2-12。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/interaction/clipboard.rs` 内联测试；`app_tests/app.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: Windows 剪贴板多格式共存时，写错格式会让粘贴到 Word 变成源码。

### P2-09 · B · 粘贴为纯文本

- **id**: P2-09
- **path**: `edit-input/05-clipboard/paste-plain`
- **单一职责**: 忽略剪贴板中的 HTML/RTF，只粘贴纯文本。
- **用户可见行为**: `Ctrl+Shift+V` 粘贴纯文本，不触发 Markdown 解释。
- **Typora 证据**: DOC [COPY] “Paste as Plain Text… Command/Ctrl+Shift+V”。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: 未实现（`input.rs` 仅 `Ctrl+V → Paste`；无 `Ctrl+Shift+V` 分支）。
- **目标**: 纯文本粘贴不经过 HTML→Markdown 转换。
- **状态**: missing
- **测试夹具**: 待建：剪贴板双格式（HTML + 纯文本）用例。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 与 P2-12 的 HTML 优先策略相反，必须由修饰键显式分派，不能靠内容嗅探。

### P2-10 · B · 复制为 Markdown

- **id**: P2-10
- **path**: `edit-input/05-clipboard/copy-markdown`
- **单一职责**: 把渲染态选区导出为 Markdown 源码文本放入剪贴板。
- **用户可见行为**: `Ctrl+Shift+C` 复制后，粘到纯文本编辑器得到 `**粗体**` 而非 `粗体`。
- **Typora 证据**: DOC [COPY] “Copy as Markdown… Command/Ctrl+Shift+C”。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: 未实现；`Ctrl+Shift+C` 被「复制代码块」占用（`input.rs:96-97,158`）。
- **目标**: 键位冲突需先定夺：改代码块复制键或换 Copy as Markdown 键。
- **状态**: missing
- **测试夹具**: 待建：选区含粗体/链接/列表的复制往返。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: UX / 内核
- **风险**: 这是**可见键位冲突**，不解决就不能声称输入 parity。

### P2-11 · C · 复制为 HTML / 无主题样式

- **id**: P2-11
- **path**: `edit-input/05-clipboard/copy-html`
- **单一职责**: 把选区以 HTML 源码或无语义外样式的富文本写入剪贴板。
- **用户可见行为**: 复制到代码编辑器得到 HTML；复制到富文本编辑器保留语义标签但不带主题字体/颜色。
- **Typora 证据**: DOC [COPY] “Copy without Theme Styling”“Copy as HTML Code”。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: 未实现（`arboard` 路径仅纯文本；无 HTML 剪贴板写入）。
- **目标**: 只做「复制为 HTML」；无主题复制依赖 HTML 生成器，暂不扩。
- **状态**: missing
- **测试夹具**: 待建：选区 HTML 生成快照。
- **视觉规格**: HTML 内联样式必须从当前主题令牌生成，不硬编码颜色。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 剪贴板 HTML 是注入面，必须复用导出净化（P8-09）。

### P2-12 · A · HTML→Markdown 粘贴

- **id**: P2-12
- **path**: `edit-input/05-clipboard/paste-html`
- **单一职责**: 剪贴板含 HTML 时优先转换为 Markdown 再插入。
- **用户可见行为**: 从浏览器/Word 复制富文本，粘贴后得到标题/列表/粗体/链接的 Markdown。
- **Typora 证据**: DOC [COPY] “firstly, Typora choose HTML format in clipboard and convert it into Markdown”。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: `crates/veil-ui/src/html.rs:1-40`；`interaction/clipboard.rs`（HTML 优先分支）。
- **目标**: 转换是纯函数，失败回退纯文本而不是丢内容。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/html.rs` 内联测试；`app_tests/media.rs`。
- **视觉规格**: 转换结果按当前排版渲染，不保留来源字体。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 复杂表格/嵌套列表是转换薄弱区，需与 P3-12 表格解析对齐。

### P2-13 · B · 拖放文件与文本

- **id**: P2-13
- **path**: `edit-input/05-clipboard/drag-drop`
- **单一职责**: 把外部文件/文本拖入窗口，按类型打开文档、插入图片或插入文本。
- **用户可见行为**: 拖 `.md` 打开；拖图片插入 `![]()`；拖文本插入光标处。
- **Typora 证据**: DOC [IMAGES] “Drag & Drop… multiple image files”；DOC [MDREF] 拖放插入图片。来源 `https://support.typoraio.cn/Images/`。
- **Veil 当前**: `crates/veil-ui/src/app/assets.rs`（`DroppedFile` 分支）；图片拖放见 README 第 10 条；**纯文本拖放未验证**。
- **目标**: 文件类型白名单；拖入不静默覆盖当前脏文档。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app_tests/media.rs`（拖放图片）；待补文本拖放。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 拖放是误操作高发区，打开新文档前必须有未保存守卫。

### P2-14 · A · 自动配对括号/引号

- **id**: P2-14
- **path**: `edit-input/06-input-helpers/auto-pair`
- **单一职责**: 输入左括号/引号时自动插入右配对，选中文本时包裹，配对时退格删除一对。
- **用户可见行为**: 输入 `(` 得到 `()`；选中词输入 `"` 得到 `"词"`；在空对中退格删除两字符。
- **Typora 证据**: DOC [Auto-Pair] “enable ‘Auto pair brackets and quotes’… same behavior as most code editors”。来源 `https://support.typoraio.cn/Auto-Pair/`。
- **Veil 当前**: `crates/veil-ui/src/editor/apply.rs:1221-1329`（括号/引号/转义/IME 跳过）。
- **目标**: 只配对 ASCII 括号与引号；IME 组合期不配对。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/editor/apply.rs:1221-1329`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 配对会改变撤销粒度，需保持「一次输入一步撤销」。

### P2-15 · C · Markdown 符号自动配对

- **id**: P2-15
- **path**: `edit-input/06-input-helpers/auto-pair-markdown`
- **单一职责**: 对 `* ~ ` _ = $ ^` 等 Markdown 标记做包裹式配对。
- **用户可见行为**: 选中词输入 `*` 得到 `*词*`；`~`/`=`/`^` 只在包裹时生效，不自动补右侧。
- **Typora 证据**: DOC [Auto-Pair] “Auto Pair for Extended Chars… *, ~, `, or _… for =, $ and ^… ending pair will not be inserted automatically”。来源 `https://support.typoraio.cn/Auto-Pair/`。
- **Veil 当前**: 未实现（`apply.rs` 仅 `()[]{}"''`）。
- **目标**: 包裹语义优先，避免在普通输入时插入不可见标记。
- **状态**: missing
- **测试夹具**: 待建：五种符号 × 有/无选区。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 与 P3-31 高亮/上下标语法开关耦合，需先定义语法是否默认启用。

### P2-16 · C · 智能标点（SmartyPants）

- **id**: P2-16
- **path**: `edit-input/06-input-helpers/smart-punctuation`
- **单一职责**: 把直引号/`--`/`---`/`...` 转为弯引号、破折号、省略号。
- **用户可见行为**: 输入 `"x"` 显示 `“x”`；`--` → `–`；`...` → `…`；代码/公式/YAML 内不转换。
- **Typora 证据**: DOC [SMARTY] “convert ' and " to curly quotes… -- and --- to en dash and em dash… ... to ellipse”。来源 `https://support.typoraio.cn/SmartyPants/`。
- **Veil 当前**: 未实现（`grep -ri 'smarty\|smart_quotes' crates` 0 命中）。
- **目标**: 只做「渲染时转换」，不改源码字节；避免破坏往返一致性。
- **状态**: missing
- **测试夹具**: 待建：引号/破折号/省略号 + 代码块豁免。
- **视觉规格**: 无（字符替换，不改排版令牌）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 「输入时转换」会写脏源码，违反 D-01；本叶目标应明确只做渲染时。

### P2-17 · C · Emoji 自动补全

- **id**: P2-17
- **path**: `edit-input/06-input-helpers/emoji-autocomplete`
- **单一职责**: 输入 `:` + 名称前缀时弹出 emoji 候选并插入。
- **用户可见行为**: 输入 `:smile` 出现候选；Enter 插入 😄；源码保留 `:smile:` 或 Unicode 由实现决定。
- **Typora 证据**: DOC [MDREF] “Enter emoji with syntax :smile:… an auto-complete helper will pop up after typing :”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: 未实现（无 emoji 表/候选浮层）。
- **目标**: 首版只做常用集，不做全量 Unicode 检索。
- **状态**: missing
- **测试夹具**: 待建：10 个常用 emoji 的补全/取消/转义。
- **视觉规格**: 候选浮层沿用 `visual-contract.md §6.4`。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: emoji 渲染依赖系统字体，跨机可能缺字（与 P4-01 字体托管同源）。

### P2-18 · A · Tab 缩进与列表续行

- **id**: P2-18
- **path**: `edit-input/06-input-helpers/indent-list`
- **单一职责**: Tab/Shift+Tab 调整列表缩进；Enter 在列表项内续行、空项退出列表。
- **用户可见行为**: 列表内 Enter 生成同级新项；空项 Enter 退出；Tab 增级、Shift+Tab 降级。
- **Typora 证据**: DOC [SHORTCUT] Paragraph 表 “Indent — Ctrl + [ / Tab”“Outdent — Ctrl + ] / Shift + Tab”；DOC [LINEBREAK] “Enter key in Typora”。来源 `https://support.typoraio.cn/Shortcut-Keys/`、`.../Line-Break/`。
- **Veil 当前**: `crates/veil-ui/src/editor/edit_ops.rs`（列表续行/缩进）；`input.rs`（Tab 绑定）。
- **目标**: 缩进步长与 `tab_width` 设置一致；不把 Tab 写成硬制表符破坏 Markdown。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/editor/edit_ops.rs` 内联测试；`app_tests/blocks.rs`。
- **视觉规格**: 列表缩进视觉见 P4-10。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 代码块内 Tab 语义不同（插入缩进 vs 移动焦点），需按块类型分派。

### P2-19 · A · 文档内查找

- **id**: P2-19
- **path**: `edit-input/07-search/find`
- **单一职责**: 在当前文档内查找文本并高亮命中、显示计数。
- **用户可见行为**: `Ctrl+F` 打开查找栏；输入即时高亮；显示第 n/总数。
- **Typora 证据**: DOC [SEARCH] “command + F (or ctrl + F) to toggle Find panel”。来源 `https://support.typoraio.cn/Search/`。
- **Veil 当前**: `crates/veil-ui/src/view/search_strategy/*`；`view/search_view.rs`；`input.rs` Find。
- **目标**: 查找是视图态，不改文档；命中集合与替换共用。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/search_strategy` 内联测试；`app_tests/overlay.rs`。
- **视觉规格**: 命中高亮走 `visual-contract.md §5`。
- **性能预算**: 大文档查找 P7-04。
- **负责人**: 内核
- **风险**: 正则模式与字面模式必须共用同一命中模型，否则替换会错位。

### P2-20 · A · 替换

- **id**: P2-20
- **path**: `edit-input/07-search/replace`
- **单一职责**: 替换当前命中或全部命中，支持捕获组。
- **用户可见行为**: `Ctrl+H` 展开替换行；`Enter` 替换当前并前进；`Ctrl+Enter` 全部替换为一步撤销。
- **Typora 证据**: DOC [SEARCH] “command + H… replace matches… $0, $1… replaced by matches in brackets”。来源 `https://support.typoraio.cn/Search/`。
- **Veil 当前**: `crates/veil-ui/src/view/search_strategy`（替换事务）；`mode.rs`（`SearchToggleRegex`）。
- **目标**: 全部替换 = 单事务；无效正则明确报错且不写文档。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/overlay.rs`；`search_strategy` 内联测试。
- **视觉规格**: 无。
- **性能预算**: 全量替换 P7-04。
- **负责人**: 内核
- **风险**: 捕获组替换与字面替换共用入口，必须显式区分 `$` 转义。

### P2-21 · B · 查找选项与导航

- **id**: P2-21
- **path**: `edit-input/07-search/options-navigation`
- **单一职责**: 提供大小写/正则开关，并在命中间前后跳转。
- **用户可见行为**: 大小写开关；正则开关；`F3`/`Shift+F3` 或 Enter/Shift+Enter 跳下一个/上一个。
- **Typora 证据**: DOC [SEARCH] “toggles of case sensitive / insensitive, match whole word, and match with regular expression”；DOC [SHORTCUT] Find Next F3 / Find Previous Shift+F3。来源 `https://support.typoraio.cn/Search/`、`.../Shortcut-Keys/`。
- **Veil 当前**: `crates/veil-ui/src/view/search_strategy`（大小写/正则）；`mode.rs`（`SearchNext/SearchPrev`）；**整词缺失**。
- **目标**: 整词明确 non-goal（README 已记录用 `\b` 替代）；F3 键位补齐。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/search_strategy` 内联测试；`app_tests/overlay.rs`。
- **视觉规格**: 查找栏按钮态沿用 120ms 过渡（P4-24）。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 整词 non-goal 需在覆盖报告中经用户确认；否则迁移用户会认为缺失。

### P2-22 · A · 拼写检查

- **id**: P2-22
- **path**: `edit-input/08-proofing/spellcheck`
- **单一职责**: 用系统词典标记拼写错误并支持学习/取消学习。
- **用户可见行为**: 错词下划波浪线；右键学习；状态栏可开合；可切换语言。
- **Typora 证据**: DOC [SPELL] “Typora may use the built-in system spellchecker… learn spelling / unlearn spelling”；中日文不检查。来源 `https://support.typoraio.cn/Spellcheck/`。
- **Veil 当前**: 未实现，且为明确非目标（`README.md:126-138` “Spell checking”）。
- **目标**: 不做；若未来做，只接系统拼写，不内置词典。
- **状态**: non-goal（已决，用户约束）
- **测试夹具**: 无（non-goal）。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 与 Typora 的可见差距；发布说明必须主动披露，不能让迁移用户自行发现。

### P2-23 · A · 字数统计

- **id**: P2-23
- **path**: `edit-input/09-stats/word-count`
- **单一职责**: 统计中文口径字数，并在状态栏/面板展示字数、字符数、行数、阅读时间、选区计数。
- **用户可见行为**: 状态栏实时字数；点击展开字符/行/阅读时间；选中时显示选区计数。
- **Typora 证据**: DOC [WORD] “counts lines, and characters, and estimated reading time… selected text… one Chinese character counts for one word”。来源 `https://support.typoraio.cn/Word-Count/`。
- **Veil 当前**: `crates/veil-ui/src/stats.rs:1-8`（CJK 逐字 + 非 CJK 词）；`document/block_index.rs:11-34`（增量字数）；状态栏 `chrome/mod.rs:724-739` 仅字数/行/列。
- **目标**: 补字符数/行数/阅读时间/选区计数；统计口径与 Typora 一致。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/stats.rs` 内联测试；`block_index.rs` 增量一致性测试。
- **视觉规格**: 状态栏布局见 P1-19。
- **性能预算**: 每次击键全量重算不可接受；必须走增量（P7-03）。
- **负责人**: 内核 / UX
- **风险**: 「字数」与「字符数」定义不同；若混用会直接误导写作者。

### P2-24 · A · 输入法（IME）

- **id**: P2-24
- **path**: `edit-input/10-ime/ime`
- **单一职责**: 接收 IME 组合串/提交串，定位候选窗，并在组合期阻止自动保存与自动配对。
- **用户可见行为**: 中文输入法候选框跟随光标；组合期不闪断；上屏一次成型。
- **Typora 证据**: DOC [LANG] 仅列界面语言，**未载 IME 行为**；`UNVERIFIED`。来源 `https://support.typoraio.cn/Languages-Support/`。
- **Veil 当前**: `crates/veil/src/platform/ime.rs:1-40`；`crates/veil-ui/src/editor/ime.rs`；`autosave.rs:1-12`（组合期不落盘）。
- **目标**: 组合期是纯视图态；失焦提交策略保持现状（待产品取舍）。
- **状态**: parity（Veil 侧有真机六步证据；Typora 侧证据弱）
- **测试夹具**: `docs/qa/evidence/assisted-2026-11-27/ime-result.md`（C 级真机记录）；`editor/apply.rs:1329`（IME 跳过配对）。
- **视觉规格**: 候选窗位置随 caret 几何，不新增样式。
- **性能预算**: 组合期不触发全量索引。
- **负责人**: 平台 / 内核
- **风险**: Typora 侧无文档证据；对外比较只能用「Veil 六步 PASS」，不能说「优于 Typora」。

### P2-25 · B · 快捷键自定义

- **id**: P2-25
- **path**: `edit-input/11-keys/custom-keybindings`
- **单一职责**: 允许用户覆盖菜单命令的键位并持久化。
- **用户可见行为**: 编辑配置文件/设置面板后，重启生效；冲突有提示。
- **Typora 证据**: DOC [SHORTCUT] “Users can set or reassign shortcut keys… conf.user.json… Restart Typora”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: 未实现（`theme/config.rs:264-295` 无键位字段；`input.rs` 硬编码）。
- **目标**: 键位表与菜单动作同源（P1-18），不引入第二套动作名。
- **状态**: missing
- **测试夹具**: 待建：覆盖一个菜单键位 → 重启 → 生效/冲突提示。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 键位可配置会放大与输入法/AltGr 的冲突，需保留「Ctrl+Alt 不算快捷键」的防护。

### P2-26 · B · 自动换行

- **id**: P2-26
- **path**: `edit-input/12-viewport/soft-wrap`
- **单一职责**: 长行在视口内软换行，不插入硬换行。
- **用户可见行为**: 超宽段落自动折行；源码/行号对应不变。
- **Typora 证据**: DOC [CODE] “Auto Wrap Long Lines… provide horizontal scroll”；正文默认软换行（文档未单列，`UNVERIFIED`）。来源 `https://support.typoraio.cn/Code-Fences/`。
- **Veil 当前**: `crates/veil-ui/src/view/layout/linebreak.rs`；`view/layout/mod.rs`（折行布局）。
- **目标**: 正文永远软换行；代码块可配置（P4-13）。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`；`docs/qa/golden/`。
- **视觉规格**: 行高/段距不因折行改变。
- **性能预算**: 长段落折行 P7-02。
- **负责人**: 渲染
- **风险**: 软换行与 CJK 禁则（D-04）共用断行器，改一处必须跑两套夹具。

### P2-27 · C · 行号

- **id**: P2-27
- **path**: `edit-input/12-viewport/line-numbers`
- **单一职责**: 在源码模式与代码块内显示行号。
- **用户可见行为**: 源码模式显示行号；代码块可开/关行号（Typora 设置）。
- **Typora 证据**: DOC [CODE] “Show / Hide Line Numbers… Display line numbers for code fences”。来源 `https://support.typoraio.cn/Code-Fences/`。
- **Veil 当前**: 源码模式有「纯文本行」开关 `config.source_plain_lines`（`theme/config.rs:289-291`）；代码块无行号（`grep -ri line_number` 0 命中）。
- **目标**: 源码行号已够；代码块行号作为可选视图，不写入源码。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/settings/mod.rs:623`（源码行开关）；待补代码块行号。
- **视觉规格**: 行号列宽随位数变化，不挤压代码；字号 `visual-contract.md §3.3`。
- **性能预算**: 代码块行号不得触发全量重排。
- **负责人**: 视觉 / 渲染
- **风险**: 行号属于「纸面」还是「代码」需先定；导出 PDF 不应带编辑器行号。

## 5. P3 Markdown 内容

> 路由：块级语法 → 表格 → 数学/图表/HTML → 行内语法 → 嵌入与解析模式。语法叶子只描述「源码 → 渲染/导出」的语义契约；视觉呈现放 P4。

### P3-01 · A · ATX 标题

- **id**: P3-01
- **path**: `markdown/01-blocks/atx-heading`
- **单一职责**: 把 `#`–`######` 行解析为 1–6 级标题。
- **用户可见行为**: `## 标题` 渲染为 H2；光标进入显示 `##`；缺失空格的 `##标题` 在严格模式下的行为另见 P3-39。
- **Typora 证据**: DOC [MDREF] “Headings”；DOC [STRICT] `###Header` 仅在非严格模式识别。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Strict-Mode/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:589-590`（`AtxHeading(u8)`）；`syntax/block/scan.rs`。
- **目标**: 1–6 级完整；不引入 H7 或自定义级别。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`docs/qa/golden/`。
- **视觉规格**: 标题字阶 P4-07；`visual-contract.md §3.2`。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 标题层级影响 TOC/PDF 书签（P3-21/P5-14），改解析必须同步三处。

### P3-02 · A · Setext 标题

- **id**: P3-02
- **path**: `markdown/01-blocks/setext-heading`
- **单一职责**: 把 `===`/`---` 下划线行解析为 1–2 级标题。
- **用户可见行为**: 段落下一行 `===` 变 H1；`---` 变 H2；块首 `---` 仍是分隔线。
- **Typora 证据**: DOC [MDREF] “Headings”（`This is an H2` 下划线示例）。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:591-594`（含下划线行归属说明）。
- **目标**: 仅段落续行位置识别，避免与分隔线冲突。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`（Setext 专项）。
- **视觉规格**: 同 P3-01。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 与 P3-11 分隔线的判定顺序是经典歧义，必须有回归用例。

### P3-03 · A · 段落与换行

- **id**: P3-03
- **path**: `markdown/01-blocks/paragraph-linebreak`
- **单一职责**: 区分段落、软换行、硬换行（行尾两空格/反斜杠）与空行分块。
- **用户可见行为**: 单回车在 Typora 默认产生新段落；`Shift+Enter` 产生软换行；行尾两空格产生 `<br>`。
- **Typora 证据**: DOC [MDREF] “Paragraph and line breaks”；DOC [LINEBREAK] “Enter key in Typora… Shift + Enter”。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Line-Break/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:588`；`syntax/block/scan.rs`；`view/linebreak.rs`。
- **目标**: Enter 语义按 Typora 默认（新段落），不提供「单回车软换行」开关。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/tests.rs`；`docs/qa/golden/`。
- **视觉规格**: 段距 P4-04。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: Enter 语义是迁移用户第一感知点，若与 Typora 不同会被判为「手感不对」。

### P3-04 · A · 引用块（含懒续行）

- **id**: P3-04
- **path**: `markdown/01-blocks/blockquote`
- **单一职责**: 把连续 `>` 行解析为引用块，并接纳无标记的懒续行。
- **用户可见行为**: 多行引用合为一块；在引用内换行不退出引用；嵌套 `>>` 有层级。
- **Typora 证据**: DOC [MDREF] “Blockquotes”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:618-621`（懒续行已声明）。
- **目标**: 懒续行与嵌套完整；不引入引用内表格的特殊语法。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_containers.rs`。
- **视觉规格**: 引用样式 P4-09。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 引用内嵌列表/代码的边界是 CommonMark 高发分歧点。

### P3-05 · A · 无序列表

- **id**: P3-05
- **path**: `markdown/01-blocks/unordered-list`
- **单一职责**: 解析 `-`/`*`/`+` 列表项及其多行内容。
- **用户可见行为**: 每个标记一行；项内续行/空行仍属同一项；渲染为项目符号。
- **Typora 证据**: DOC [MDREF] “Lists… un-ordered list”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:608-617`（多行项/续块）。
- **目标**: 宽松列表项（多段）与紧凑项都正确。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`docs/qa/golden/`。
- **视觉规格**: 列表样式 P4-10。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 列表项边界错误会连带破坏 P2-18 的缩进/续行。

### P3-06 · A · 有序列表（起始号）

- **id**: P3-06
- **path**: `markdown/01-blocks/ordered-list`
- **单一职责**: 解析 `1.`/`1)` 列表并保留起始编号。
- **用户可见行为**: `3.` 开头的列表从 3 开始编号；后续自动递增。
- **Typora 证据**: DOC [MDREF] “ordered list”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:613-617` 仅 `ordered: bool`，**不携带起始号**（`ListItem` 无 start 字段）。
- **目标**: 保留起始号并在渲染/导出中体现。
- **状态**: partial
- **测试夹具**: 待补：`ordered_list_start_three` 解析/渲染断言。
- **视觉规格**: 编号样式 P4-10。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 加 `start` 字段会改 AST 契约与导出 HTML，需一次性迁移。

### P3-07 · A · 任务列表

- **id**: P3-07
- **path**: `markdown/01-blocks/task-list`
- **单一职责**: 解析 `- [ ]`/`- [x]` 并渲染可勾选复选框。
- **用户可见行为**: 点击复选框切换状态并改写源码；导出为带 checked 的复选框。
- **Typora 证据**: DOC [MDREF] “Task List”；DOC [TASK] “Quickly Changing Task Status”。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Task-List/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:613-617`（`task: Option<bool>`）；交互见 `interaction/table.rs`? 待核。
- **目标**: 勾选是一个撤销步；源码是唯一真值。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`app_tests/blocks.rs`。
- **视觉规格**: 复选框尺寸/对齐走 `visual-contract.md §6` 图标规则。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 点击区域与光标落点冲突，需保证点复选框不改文本光标。

### P3-08 · A · 嵌套与宽松列表

- **id**: P3-08
- **path**: `markdown/01-blocks/nested-loose-list`
- **单一职责**: 按缩进解析嵌套层级，并正确归属空行分隔的多段列表项。
- **用户可见行为**: 2/4 空格缩进产生子列表；项内空行不拆项；退出缩进回到父级。
- **Typora 证据**: DOC [MDREF] “Lists”；DOC [STRICT] 缩进严格程度差异。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Strict-Mode/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:608-611`（depth 上限 8）。
- **目标**: 非严格模式下容忍常见缩进；严格模式见 P3-39。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`tests_containers.rs`。
- **视觉规格**: 缩进步长 P4-10。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: depth 上限 8 是硬约束；超过后视觉层级会丢失，需在文档中写明。

### P3-09 · A · 围栏代码块

- **id**: P3-09
- **path**: `markdown/01-blocks/fenced-code`
- **单一职责**: 解析 ``` / ~~~ 围栏、info string 与语言标签。
- **用户可见行为**: ```rust 渲染为高亮代码块，右上角显示语言；未闭合围栏有明确状态。
- **Typora 证据**: DOC [MDREF] “(Fenced) Code Blocks”；DOC [CODE] 语言/复制/行号。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Code-Fences/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:595-596`；`view/highlight.rs`（syntect）。
- **目标**: info string 首词为语言；未知语言退化为纯文本但保留标签。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`docs/qa/syntax-matrix.md`。
- **视觉规格**: 代码块样式 P4-12。
- **性能预算**: 大代码块 P7-06。
- **负责人**: 内核
- **风险**: 语言别名表与 syntect 语法集不同步会产生「标签有、不亮」的错配。

### P3-10 · A · 缩进代码块

- **id**: P3-10
- **path**: `markdown/01-blocks/indented-code`
- **单一职责**: 把 4 列及以上缩进的行解析为代码块。
- **用户可见行为**: 缩进 4 空格的行渲染为代码；不解析行内 Markdown。
- **Typora 证据**: DOC [MDREF] “(Fenced) Code Blocks” 之外的缩进代码为 CommonMark 基线；文档未单列，`UNVERIFIED`。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:597-599`（tab 按 4 列展开）。
- **目标**: 不与列表续行的缩进混淆。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`。
- **视觉规格**: 同 P3-09。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 列表内缩进代码块是歧义区，需上下文感知。

### P3-11 · A · 分隔线

- **id**: P3-11
- **path**: `markdown/01-blocks/thematic-break`
- **单一职责**: 把 `---`/`***`/`___`（≥3，可夹空白）解析为分隔线。
- **用户可见行为**: 空行上输入 `---` 回车得到水平线；不误判为 Setext/列表。
- **Typora 证据**: DOC [MDREF] “Horizontal Rules… Entering *** or --- on a blank line”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:629-630`。
- **目标**: 与 Setext/列表的优先级固定并测试。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`。
- **视觉规格**: 线宽只允许 hairline（`visual-contract.md §4`）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 用 `border` 画分隔线会引入第 4 种线宽，违反视觉契约。

### P3-12 · A · GFM 表格解析

- **id**: P3-12
- **path**: `markdown/02-tables/parse`
- **单一职责**: 解析表头行、分隔行、表体行与列对齐标记。
- **用户可见行为**: `|a|b|` + `|---|---|` 渲染为两列表格；`:---:` 生效。
- **Typora 证据**: DOC [TABLE] “Typora supports the table syntax of GitHub Flavored Markdown”。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:605-607`；`syntax/block/table.rs`。
- **目标**: 单元格内联解析与表格外一致；不支持的复杂表明确降级。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`docs/qa/golden/`。
- **视觉规格**: 表格样式 P4-11。
- **性能预算**: 大表 P7-08。
- **负责人**: 内核
- **风险**: 表格是 GFM exact 一致性的弱项（历史记录 exact 0/23），导出差异会影响 P5-05。

### P3-13 · A · 表格单元格编辑

- **id**: P3-13
- **path**: `markdown/02-tables/cell-editing`
- **单一职责**: 在渲染态表格中把活动单元格切回 Markdown 源码编辑，其余单元格保持渲染。
- **用户可见行为**: 点击单元格出现源码；Tab/Shift+Tab 在单元格间移动；末格 Tab 追加一行。
- **Typora 证据**: DOC [TABLE] “you can write or edit the Markdown text to add or modify tables”；DOC [SHORTCUT] 表格内 Select Cell/Row。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: README 第 6/11 条；`crates/veil-ui/src/interaction/table.rs`；`paint_table.rs`。
- **目标**: 活动格是视图态，不改其他格渲染；一次结构变更一步撤销。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/tables.rs`。
- **视觉规格**: 单元格内边距 `TABLE_PAD_X/Y`（`tokens.rs:455-456`）。
- **性能预算**: 大表 P7-08。
- **负责人**: 内核 / 渲染
- **风险**: 活动格源码宽度变化会引起列宽跳动，需固定测量策略。

### P3-14 · A · 表格结构编辑

- **id**: P3-14
- **path**: `markdown/02-tables/structure`
- **单一职责**: 增删行列、设置列对齐，并把每次结构变更记为一个撤销步。
- **用户可见行为**: 右键菜单插入/删除行列、设置左/中/右对齐；源码分隔行同步更新。
- **Typora 证据**: DOC [TABLE] “Add Row… Delete Row… Add/Delete Column… Text Alignment in Column”。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: `crates/veil-ui/src/view/ctx_menu.rs:29-31,238-239`；`paint_table.rs:849-866`（对齐源码）。
- **目标**: 结构操作只改表格块，不触碰邻块。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app_tests/tables.rs`（含撤销后对齐复原）。
- **视觉规格**: 列宽/网格见 P4-11。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 删除最后一列/行会产生非法表格，需明确拒绝或保留空表头。

### P3-15 · A · 表格列宽拖拽

- **id**: P3-15
- **path**: `markdown/02-tables/column-width`
- **单一职责**: 拖动列边界调整显示列宽，不写入源码。
- **用户可见行为**: 拖动后列变宽/变窄；重开文档恢复默认测量。
- **Typora 证据**: DOC [TABLE] “Resize Table… Click the far left icon and you will be able to resize the table”。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: `crates/veil-ui/src/view/table_strategy/width.rs`；README 第 11 条。
- **目标**: 列宽是会话态，不写 Markdown。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/table_strategy/mod.rs:562-735`（宽/窄表）。
- **视觉规格**: 最小列宽 `MIN_COL_WIDTH`；内边距 P4-11。
- **性能预算**: 拖拽重排 ≤16ms（P7-08）。
- **负责人**: 渲染
- **风险**: 列宽不持久化与 Typora 可能不同（UNVERIFIED），不视为缺陷。

### P3-16 · C · 表格行列拖拽移动

- **id**: P3-16
- **path**: `markdown/02-tables/reorder`
- **单一职责**: 拖动行/列边界重排行列顺序。
- **用户可见行为**: 按住行/列边缘拖动，整行/列换位，源码同步。
- **Typora 证据**: DOC [TABLE] “Move Row/Column… drag and drop to move it”。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: 未实现（仅列宽拖拽；无行列换位动作）。
- **目标**: 换位是一个撤销步；不改变单元格内容。
- **状态**: missing
- **测试夹具**: 待建：3×3 表拖第 1 行到第 3 行。
- **视觉规格**: 拖拽浮影走 120ms 过渡（P4-24）。
- **性能预算**: 无。
- **负责人**: UX / 内核
- **风险**: 拖拽与文本选择手势冲突，需明确拖拽把手区域。

### P3-17 · B · 表格合并/拆分单元格

- **id**: P3-17
- **path**: `markdown/02-tables/merge-split`
- **单一职责**: 合并/拆分单元格。
- **用户可见行为**: 合并后跨行/跨列；拆分恢复网格。
- **Typora 证据**: DOC [TABLE] 未列合并/拆分；GFM 表格不支持，Typora 侧 `UNVERIFIED`。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: 未实现，且为明确非目标（`README.md:126-138` “Table visual editing beyond the delivered subset (merge/split cells)”）。
- **目标**: 不做；保持 GFM 表格可往返。
- **状态**: non-goal（已决）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 合并会破坏 GFM 往返（D-01），不应为对标引入。

### P3-18 · A · 数学块

- **id**: P3-18
- **path**: `markdown/03-objects/math-block`
- **单一职责**: 把 `$$…$$` 解析为展示公式并渲染。
- **用户可见行为**: `$$` 回车生成公式块；输入 TeX 实时渲染；光标进入显示源码。
- **Typora 证据**: DOC [MATH] “Math blocks are LaTeX expressions wrapped by $$ mark”。来源 `https://support.typoraio.cn/Math/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:600-601`；`crates/veil-ui/src/math.rs:1-20`（latex-rust）。
- **目标**: 常用 TeX 子集；不支持的命令明确降级而不是空白。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/math.rs` 内联测试；`app_tests/media.rs`。
- **视觉规格**: 数学字号/行高 P4-16。
- **性能预算**: 公式重排 P7-06。
- **负责人**: 内核
- **风险**: latex-rust 与 MathJax 的命令覆盖差是结构性差距（P3-19）。

### P3-19 · B · 数学编号/交叉引用/化学

- **id**: P3-19
- **path**: `markdown/03-objects/math-academic`
- **单一职责**: 公式自动编号、`\label`/`\ref` 交叉引用、mhchem 化学式与 physics 包。
- **用户可见行为**: 公式右侧编号；`\ref` 跳转/显示编号；`\ce{}` 渲染化学式。
- **Typora 证据**: DOC [MATH] “Physics Package… mhchem… Cross Reference… Auto Numbering”。来源 `https://support.typoraio.cn/Math/`。
- **Veil 当前**: 未实现（`math.rs` 仅渲染；无编号/引用/化学扩展）。
- **目标**: 先做编号与 `\ref`，化学/物理包视需求；不做完整 MathJax。
- **状态**: missing
- **测试夹具**: 待建：编号 + 两条 `\ref` + 导出 HTML/PDF。
- **视觉规格**: 编号列右对齐；不挤压版心（P4-16）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 编号是文档级状态，会与增量解析的块缓存耦合。

### P3-20 · A · HTML 块

- **id**: P3-20
- **path**: `markdown/03-objects/html-block`
- **单一职责**: 识别块级 HTML，按白名单渲染或原样显示不可见标签。
- **用户可见行为**: `<details>` 可折叠；`<script>`/`<meta>` 显示源码；未知块不执行脚本。
- **Typora 证据**: DOC [HTML] “Block level HTML tags… rendered as an HTML Block… <script>, <meta>… only shows their raw source”。来源 `https://support.typoraio.cn/HTML/`。
- **Veil 当前**: `crates/veil-core/src/syntax/block/html.rs`；`crates/veil-core/src/html/sanitize.rs:163`；`BlockKind::Details`。
- **目标**: 白名单内联/块级；脚本永不执行；`<details>` 视图折叠。
- **状态**: partial
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs`；`veil-core/src/html` 内联测试。
- **视觉规格**: HTML 块沿用正文排版；`<details>` 摘要样式 P4-14。
- **性能预算**: 无。
- **负责人**: 安全 / 内核
- **风险**: HTML 是注入面；任何白名单扩张都必须同时更新 P8-09 的净化测试。

### P3-21 · A · YAML Front Matter

- **id**: P3-21
- **path**: `markdown/03-objects/front-matter`
- **单一职责**: 识别文档首部 `---`/`+++` 元数据块，并在视图中折叠为卡片。
- **用户可见行为**: 首行 `---` 生成 Front Matter；默认折叠，点击展开；源码模式可见。
- **Typora 证据**: DOC [YAML] “Typora now supports YAML Front Matter”；DOC [MDREF] 同。来源 `https://support.typoraio.cn/YAML/`、`.../Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/block/frontmatter.rs`；`crates/veil-ui/src/document/block_index.rs:1022-1027`（卡片标志）。
- **目标**: 只识别文档首部；不解析 YAML 语义到设置（见 P3-22）。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_blocks.rs:33-67`。
- **视觉规格**: Front Matter 卡片样式 P4-17。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 把 Front Matter 当普通段落会导致导出泄漏元数据。

### P3-22 · B · Front Matter 作为导出/每文件配置

- **id**: P3-22
- **path**: `markdown/03-objects/front-matter-vars`
- **单一职责**: 把 Front Matter 字段作为导出变量与每文件配置（标题/作者/页眉页脚/图片根路径等）。
- **用户可见行为**: YAML 里的 `title`/`author`/`header` 影响 PDF；`typora-root-url` 影响图片预览。
- **Typora 证据**: DOC [YAML] “Using the Variables on Export… metadata in Exported PDF… per-document configuration”；DOC [IMAGES] `typora-root-url`。来源 `https://support.typoraio.cn/YAML/`、`.../Images/`。
- **Veil 当前**: 未实现（Front Matter 仅展示，不参与导出/设置；`grep -ri 'front.*export'` 无命中）。
- **目标**: 首版只接 `title`/`author` 到 PDF 元数据；其余字段逐项拍板。
- **状态**: missing
- **测试夹具**: 待建：YAML → PDF 元数据/页眉页脚。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / 平台
- **风险**: 每文件配置是隐式行为，用户难以发现；若做必须提供可见诊断。

### P3-23 · A · 脚注

- **id**: P3-23
- **path**: `markdown/03-objects/footnote`
- **单一职责**: 解析 `[^id]` 引用与定义，按首次引用顺序编号并支持跳转。
- **用户可见行为**: 引用显示 `[n]`；定义区显示编号+内容+返回；Ctrl+click 跳转/返回。
- **Typora 证据**: DOC [MDREF] “Footnotes”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs`（`FootnoteRef`/`FootnoteDef`）；`crates/veil-core/src/html/footnote.rs:10-77`；README 第 16 条。
- **目标**: 编号顺序与导出 HTML 同源。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/html` 内联测试；`app_tests/blocks.rs`。
- **视觉规格**: 脚注样式 P4-18。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 定义缺失时的降级必须可见，不能静默吞引用。

### P3-24 · A · TOC 块

- **id**: P3-24
- **path**: `markdown/03-objects/toc`
- **单一职责**: 把 `[TOC]` 段落替换为随文档更新的嵌套目录，并可跳转。
- **用户可见行为**: 输入 `[TOC]` 生成目录；增删标题后目录自动更新；点击跳转。
- **Typora 证据**: DOC [TOC] “In Typora’s Markdown, [toc] is parsed as ‘Table of Contents’”。来源 `https://support.typoraio.cn/TOC/`。
- **Veil 当前**: `crates/veil-core/src/toc.rs:1-9`；`crates/veil-ui/src/view/layout/mod.rs:632`（视图态替换）。
- **目标**: 目录是派生视图；源码仍保留 `[TOC]`。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/toc.rs` 内联测试；`docs/qa/golden/`。
- **视觉规格**: TOC 样式 P4-18。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 目录层级与标题 slug 必须与 P1-09/P5-14 一致。

### P3-25 · C · TOC 层级与自动编号

- **id**: P3-25
- **path**: `markdown/03-objects/toc-levels`
- **单一职责**: 控制 TOC 显示到几级标题，并可自动编号。
- **用户可见行为**: 只显示 H1–H3；条目带 1./1.1 编号。
- **Typora 证据**: DOC [TOC] “Control TOC Levels… .md-toc-h6 { display:none }”；自动编号需自定义 CSS。来源 `https://support.typoraio.cn/TOC/`。
- **Veil 当前**: 未实现（目录固定全部标题，无层级/编号设置）。
- **目标**: 层级用设置而非 CSS；编号作为独立开关。
- **状态**: missing
- **测试夹具**: 待建：H1–H6 文档 × 三种层级。
- **视觉规格**: 编号缩进与 TOC 缩进同源（P4-18）。
- **性能预算**: 无。
- **负责人**: UX / 视觉
- **风险**: Typora 用 CSS 实现；若 Veil 做成一等设置，会与「CSS 即主题」哲学分叉。

### P3-26 · A · Mermaid 图表

- **id**: P3-26
- **path**: `markdown/03-objects/mermaid`
- **单一职责**: 把 ```mermaid 块解析为图表并渲染，源码仍是真值。
- **用户可见行为**: 图表显示；修改源码后重渲染；失败显示本地错误与源码。
- **Typora 证据**: DOC [DIAGRAM] “Draw Diagrams With Markdown”。来源 `https://support.typoraio.cn/Draw-Diagrams-With-Markdown/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:602-604`；`crates/veil-mermaid-offline/src/engine.rs`；`crates/veil/src/platform/mermaid_offline.rs:113-130`。
- **目标**: 进程内离线渲染；不联网；不支持的类型给出可操作错误。
- **状态**: parity
- **测试夹具**: `crates/veil-mermaid-offline/src/tests/`（22 类 corpus）；`docs/qa/evidence/mermaid-dark-2026-11-27/`。
- **视觉规格**: 图表主题 P4-15。
- **性能预算**: P7-05。
- **负责人**: 渲染
- **风险**: QuickJS 引擎是供应链高风险面；升级 mermaid 需重跑全 corpus。

### P3-27 · B · Callout / GitHub Alerts

- **id**: P3-27
- **path**: `markdown/03-objects/callout`
- **单一职责**: 解析 `> [!NOTE]` 等五种 GitHub Alert，并渲染为带语义色的提示块。
- **用户可见行为**: `> [!WARNING]` 显示警告样式；未知类型退回普通引用。
- **Typora 证据**: DOC [MDREF] “Callouts / Github Style Alerts… enable it in the preferences panel first”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:622-628`（Admonition/Callout 五种类型）。
- **目标**: 语义色只占主题预算；未知类型不发明新色。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/block/tests_containers.rs`；`veil-core/src/callouts.rs`。
- **视觉规格**: 语义色预算 `visual-contract.md §1`；alpha `§5`。
- **性能预算**: 无。
- **负责人**: 视觉 / 内核
- **风险**: 五种语义色会挤占「正文三色预算」，必须先过视觉契约评审。

### P3-28 · A · 强调（粗体/斜体/粗斜体）

- **id**: P3-28
- **path**: `markdown/04-inline/emphasis`
- **单一职责**: 解析 `*`/`_` 的单/双/三重强调，含 CJK 边界。
- **用户可见行为**: `**粗**`、`*斜*`、`***粗斜***` 正确渲染；词内下划线不误判。
- **Typora 证据**: DOC [MDREF] “Emphasis… Strong”；GFM 忽略词内下划线。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:756-760`；`syntax/inline/delim.rs`。
- **目标**: 遵循 GFM flanking；CJK 标点参与边界判定。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`；`docs/qa/golden/`。
- **视觉规格**: 字重/颜色 P4-07。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: CJK 粗斜体与拉丁规则不同，历史已有专项测试，不可简化。

### P3-29 · A · 删除线

- **id**: P3-29
- **path**: `markdown/04-inline/strikethrough`
- **单一职责**: 解析 `~~text~~` 为删除线。
- **用户可见行为**: `~~错~~` 显示删除线；导出为 `<del>`。
- **Typora 证据**: DOC [MDREF] “Strikethrough… ~~Mistaken text.~~”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:769-770`。
- **目标**: 只支持双波浪线；单 `~` 用于下标（P3-31）。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`。
- **视觉规格**: 删除线颜色走次要文本对比度（§7）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 与下标语法冲突，必须按开关分派。

### P3-30 · A · 高亮

- **id**: P3-30
- **path**: `markdown/04-inline/highlight`
- **单一职责**: 解析 `==text==` 为高亮。
- **用户可见行为**: `==重点==` 显示高亮底色；导出为 `<mark>`。
- **Typora 证据**: DOC [MDREF] “Highlight”（需在偏好启用）。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:771-772`。
- **目标**: 高亮底色是内容色，不占主题彩色预算。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`；`view/layout_tests.rs`。
- **视觉规格**: `visual-contract.md §6.3`（作者背景色裁决）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 若高亮用主题色会与引用/链接色冲突。

### P3-31 · C · 上标/下标

- **id**: P3-31
- **path**: `markdown/04-inline/superscript-subscript`
- **单一职责**: 解析 `^sup^` 与 `~sub~` 为上下标。
- **用户可见行为**: `X^2^` 显示上标；`H~2~O` 显示下标。
- **Typora 证据**: DOC [MDREF] “Subscript… ~ to wrap… Superscript… ^ to wrap”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: 未实现（`InlineKind` 无上下标；仅白名单 `<sub>` HTML，见 `model.rs:776-780`）。
- **目标**: 语法开关默认关；开时只影响渲染。
- **状态**: missing
- **测试夹具**: 待建：上下标与删除线/下划线冲突矩阵。
- **视觉规格**: 上下标字号走 `type_scale` 派生，不新增令牌。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: `~` 同时是删除线/下标，`^` 可能与数学冲突，需先定开关矩阵。

### P3-32 · A · 行内代码

- **id**: P3-32
- **path**: `markdown/04-inline/inline-code`
- **单一职责**: 解析反引号包裹的行内代码，内容不解析嵌套。
- **用户可见行为**: `` `x` `` 显示等宽底纹；内部 `*` 不生效。
- **Typora 证据**: DOC [MDREF] “Code… wrap it with backtick quotes”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:761-762`。
- **目标**: 反引号数量匹配规则完整。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`。
- **视觉规格**: 行内代码样式 P4-13。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 反引号内包含反引号的边界是 CommonMark 高频失败点。

### P3-33 · A · 链接（内联/引用式/自动）

- **id**: P3-33
- **path**: `markdown/04-inline/links`
- **单一职责**: 解析内联链接、引用式链接/定义、`<url>` 自动链接与裸 URL。
- **用户可见行为**: `[t](u)`、`[t][id]`、`<https://…>`、`https://…` 均可点击。
- **Typora 证据**: DOC [MDREF] “Links… Inline / Reference / URL’s”；DOC [LINKS]。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Links/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:763-764`；`syntax/inline/bare_links.rs:1-60`；`syntax/block/refs.rs`。
- **目标**: 引用式定义与内联链接共用同一 URL 安全校验（P8-10）。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`；`docs/qa/golden/`。
- **视觉规格**: 链接色 `visual-contract.md §2`（对比度 ≥4.5）。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 裸 URL 的 CJK 终止规则（`bare_links.rs:197`）若改动会吞掉后续中文。

### P3-34 · B · 内部链接（标题/文件）

- **id**: P3-34
- **path**: `markdown/04-inline/internal-links`
- **单一职责**: 支持 `#slug` 标题锚点与相对/绝对文件链接跳转，目标不存在时给出创建提示。
- **用户可见行为**: Ctrl+click `#标题` 跳转；点击 `other.md#h` 打开文件并定位；缺失文件提示创建。
- **Typora 证据**: DOC [LINKS] “Link to Local Files… Internal Links”；DOC [FM] “If the target file does not exist, Typora will guide you to create the file”。来源 `https://support.typoraio.cn/Links/`、`.../File-Management/`。
- **Veil 当前**: `crates/veil-core/src/slug.rs`；`veil-core/src/link_safety.rs`；README 第 17 条仅声明标题锚点，**文件链接未声明**。
- **目标**: 先做标题锚点（已做）+ 同目录文件链接；跨文件锚点后续。
- **状态**: partial
- **测试夹具**: `crates/veil-core/src/slug.rs` 内联测试；`app_tests/blocks.rs`。
- **视觉规格**: 链接色同 P3-33。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 文件链接会把「单文档」模型拉向文件系统导航，需与 P1-11 的边界一起定。

### P3-35 · A · 图片（本地路径）

- **id**: P3-35
- **path**: `markdown/04-inline/images`
- **单一职责**: 解析 `![]()` 并从相对/绝对本地路径加载显示，失败降级 alt。
- **用户可见行为**: 本地图片显示；路径错误显示 alt；相对路径按文档目录解析。
- **Typora 证据**: DOC [MDREF] “Images… relative path will be used”；DOC [IMAGES] 同上。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../Images/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:765-766`；`crates/veil-ui/src/image.rs`；README 第 6 条（仅相对路径 PNG）。
- **目标**: 至少覆盖 PNG/JPEG/GIF/WebP；非 PNG 是当前明确边界。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app_tests/media.rs`；`docs/qa/evidence/`。
- **视觉规格**: 图片对齐/尺寸 P3-36。
- **性能预算**: 图片解码/缓存 P7-06。
- **负责人**: 渲染
- **风险**: 仅 PNG 会让真实文档大量破图；这是 A 层缺口。

### P3-36 · A · 图片尺寸/对齐

- **id**: P3-36
- **path**: `markdown/04-inline/image-size-align`
- **单一职责**: 支持独立图片的宽度/高度与左/中/右对齐。
- **用户可见行为**: `<img align="center" width="300">` 生效；alt 显示为图注。
- **Typora 证据**: DOC [IMAGES] “Resize Image”“Center / do not Center Image”（Typeset CSS）；DOC [MDREF] 图片语法。来源 `https://support.typoraio.cn/Images/`、`.../Typeset/`。
- **Veil 当前**: `crates/veil-ui/src/view/layout/layout_engine.rs:944-945`；`view/layout/mod.rs:48`；README 第 27 条。
- **目标**: 只认显式属性，不猜屏幕宽度。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs:1318-1330`。
- **视觉规格**: 图注字号/间距 P4-14。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: Typora 主要用 CSS 控制图片样式；Veil 用属性，二者不互斥但会产生迁移差异。

### P3-37 · B · 图片上传图床

- **id**: P3-37
- **path**: `markdown/04-inline/image-upload`
- **单一职责**: 把本地图片上传到用户配置的图床并替换为 URL。
- **用户可见行为**: 插入图片时可上传；支持 PicGo/iPic 等；批量上传本地图片。
- **Typora 证据**: DOC [UPLOAD] “Upload Images… iPic / uPic / PicGo-Core / PicList / custom”。来源 `https://support.typoraio.cn/Upload-Image/`。
- **Veil 当前**: 未实现，且与「零后台网络」边界冲突；远程图片仅只读显示（P8-08）。
- **目标**: 不做上传；若做必须显式用户动作 + 可审计端点。
- **状态**: non-goal（待拍板：与隐私承诺冲突）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / 安全
- **风险**: 上传是出站数据面，任何默认开启都会破坏 D-09。

### P3-38 · B · 图片文件操作

- **id**: P3-38
- **path**: `markdown/04-inline/image-file-ops`
- **单一职责**: 删除图片时可选删除磁盘文件；移动/复制/重命名图片并更新引用。
- **用户可见行为**: 右键「删除图片」删除引用及文件；「移动图片到…」改路径并更新 Markdown。
- **Typora 证据**: DOC [IMAGES] “Delete Image… Rename / Move / Copy Image”。来源 `https://support.typoraio.cn/Images/`。
- **Veil 当前**: 未实现（`image.rs` 仅解码；无文件操作）。
- **目标**: 删除磁盘文件必须二次确认；移动只改当前文档引用。
- **状态**: missing
- **测试夹具**: 待建：临时目录 + 引用更新 + 撤销。
- **视觉规格**: 右键菜单沿用 P1-18。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 「删除引用」与「删除文件」混淆会造成用户数据丢失，默认只删引用。

### P3-39 · A · 行内公式

- **id**: P3-39
- **path**: `markdown/04-inline/inline-math`
- **单一职责**: 解析 `$…$` 行内公式并渲染，遵守 Pandoc 风格定界规则。
- **用户可见行为**: `$f=ma$` 行内渲染；`$2` 仍是货币；Esc 可触发预览（Typora）。
- **Typora 证据**: DOC [MATH] “Inline Math… opening $ must not be followed by spaces… closing $ must not be immediately followed by a digit”。来源 `https://support.typoraio.cn/Math/`。
- **Veil 当前**: `crates/veil-core/src/syntax/model.rs:767-768`；`crates/veil-ui/src/math.rs`。
- **目标**: 定界规则与 Typora 默认（Pandoc 风格）一致。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`；`math.rs` 内联测试。
- **视觉规格**: 数学样式 P4-16。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 货币 `$5` 误判是用户最敏感的错误，必须有专项夹具。

### P3-40 · C · Emoji 语法与补全

- **id**: P3-40
- **path**: `markdown/04-inline/emoji`
- **单一职责**: 解析 `:smile:` 为 emoji，并在输入时提供补全。
- **用户可见行为**: `:smile:` 渲染为 😄；输入 `:` 出现候选。
- **Typora 证据**: DOC [MDREF] “Emoji :happy:… auto-complete helper”。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: 未实现（无 emoji 表；补全同 P2-17）。
- **目标**: 只做常用集；未知短码原样显示。
- **状态**: missing
- **测试夹具**: 待建：常用短码 + 未知短码。
- **视觉规格**: emoji 走系统字体，不新增令牌。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: Windows 旧版 emoji 字体缺字，会显示方框。

### P3-41 · A · 转义与 HTML 实体

- **id**: P3-41
- **path**: `markdown/04-inline/escape-entities`
- **单一职责**: 处理反斜杠转义、命名/数字 HTML 实体。
- **用户可见行为**: `\*` 显示字面星号；`&copy;`/`&#169;` 显示 ©。
- **Typora 证据**: DOC [MDREF] “backslash escape”；DOC [HTML] “HTML Entities”。来源 `https://support.typoraio.cn/Markdown-Reference/`、`.../HTML/`。
- **Veil 当前**: `crates/veil-core/src/syntax/inline/escape.rs`；`crates/veil-core/src/html/entities.rs`。
- **目标**: 转义只作用于标点；实体表完整到 HTML4 基线。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/syntax/inline/tests.rs`；`html/entities.rs` 内联测试。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 实体解码发生在解析期还是渲染期会影响往返字节，必须固定一处。

### P3-42 · C · 下划线

- **id**: P3-42
- **path**: `markdown/04-inline/underline`
- **单一职责**: 为选区添加/移除下划线标记。
- **用户可见行为**: `Ctrl+U` 给选区加下划线；再次触发移除。
- **Typora 证据**: DOC [SHORTCUT] Format 表 “Underline — Ctrl + U”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: 未实现（`input.rs` 无 `Ctrl+U`；无 `<u>` 包裹动作）。
- **目标**: 输出 `<u>…</u>` 而非新 Markdown 语法。
- **状态**: missing
- **测试夹具**: 待建：选区加/去下划线 + 导出。
- **视觉规格**: 下划线不改变行高。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: HTML 白名单必须允许 `<u>`，否则导出会被净化掉。

### P3-43 · C · 媒体嵌入（视频/音频/网页）

- **id**: P3-43
- **path**: `markdown/04-inline/media-embed`
- **单一职责**: 渲染 `<video>`/`<audio>` 与内嵌网页容器。
- **用户可见行为**: 视频/音频可播放；嵌入网页显示占位或受限内容。
- **Typora 证据**: DOC [HTML] “Video… Audio… Embed Web Contents”；DOC [MEDIA]。来源 `https://support.typoraio.cn/HTML/`、`.../Media/`。
- **Veil 当前**: 未实现（无媒体播放器；嵌入式网页无 WebView）。
- **目标**: 视频/音频仅显示文件名+打开系统播放器；不做内嵌 WebView。
- **状态**: non-goal（WebView 永久排除；媒体播放待拍板）
- **测试夹具**: 无。
- **视觉规格**: 占位卡片沿用 P4-14。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 不做播放器会被视为功能缺口；需在发布说明明确边界。

### P3-44 · C · RTL 双向文本

- **id**: P3-44
- **path**: `markdown/04-inline/rtl`
- **单一职责**: 支持从右到左书写的段落方向。
- **用户可见行为**: RTL 文档段落右对齐、标点镜像。
- **Typora 证据**: DOC [RTL] “experimental… #write { direction: rtl; }”。来源 `https://support.typoraio.cn/RTL/`。
- **Veil 当前**: 未实现（布局固定 LTR）。
- **目标**: 本轮不做；若做按段落方向属性，不做全局切换。
- **状态**: non-goal（待拍板：Win11 首发是否含 RTL）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: Typora 本身标注 experimental；不构成 parity 硬缺口。

### P3-45 · C · 严格模式

- **id**: P3-45
- **path**: `markdown/05-parsing/strict-mode`
- **单一职责**: 切换严格 GFM 解析（标题需空格、列表缩进严格）。
- **用户可见行为**: 开启后 `###Header` 不再是标题；列表续段缩进要求变严；重启生效。
- **Typora 证据**: DOC [STRICT] “follow GFM’s spec more strictly… `###Header` only in non-strict”。来源 `https://support.typoraio.cn/Strict-Mode/`。
- **Veil 当前**: 未实现（单一容错解析器，无开关）。
- **目标**: 不做双解析器；把容错边界写进契约并测试。
- **状态**: non-goal（待拍板：是否需要严格模式）
- **测试夹具**: `crates/veil-core/src/syntax/tests.rs`（现有容错用例即边界证据）。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核 / 产品
- **风险**: 双解析器会让「同一文档两种 AST」，与 D-01 冲突。

## 6. P4 视觉系统

> 路由：排版令牌 → 块样式 → 主题系统 → 界面外观。所有数值必须落到 `visual-contract.md` 或 `tokens.rs`，禁止在绘制层写裸值。

### P4-01 · A · 正文字体族

- **id**: P4-01
- **path**: `visual/01-typography/body-font`
- **单一职责**: 决定正文使用的字体族，并可被用户覆盖。
- **用户可见行为**: 默认跟随系统；设置里可选系统/无衬线/衬线/等宽；更换后全文重排。
- **Typora 证据**: DOC [TYPO] “Change Font… #write { font-family: … }”；DOC [CSS] 自定义字体。来源 `https://support.typoraio.cn/Typeset/`、`.../Add-Custom-CSS/`。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:405-407`（System 回退链）；`theme/config.rs:92-135`（`DocFontFamily`）；设置行 `view/settings/model.rs:228-233`。
- **目标**: 保持系统托管 + 四档族选择；不内置字体（D3 未拍板）。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`（字体回退）；`app_tests/persist.rs`。
- **视觉规格**: `visual-contract.md §3.1`；字体回退顺序写入契约。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 跨机字形/字宽漂移会让「像素契约」失效（基线 D3）。

### P4-02 · A · 字号

- **id**: P4-02
- **path**: `visual/01-typography/body-size`
- **单一职责**: 决定正文字号，并派生标题/代码/表格字号。
- **用户可见行为**: 设置 10–32px；标题按冻结比值缩放；行高联动。
- **Typora 证据**: DOC [TYPO] “Change Font… font-size”；DOC [CSS]。来源 `https://support.typoraio.cn/Typeset/`。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:396-402`（16/22）；`theme/config.rs:280`；`type_scale.rs:10-32`。
- **目标**: 基准字号唯一，所有派生走 `type_scale`。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/tokens.rs:525-529`；`type_scale.rs` 内联测试。
- **视觉规格**: `visual-contract.md §3.1-3.3`。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 字号改而标题比值不联动，会出现 H2 小于正文的倒挂。

### P4-03 · A · 行距

- **id**: P4-03
- **path**: `visual/01-typography/line-height`
- **单一职责**: 决定正文行内行距，并按字阶派生其他块。
- **用户可见行为**: 设置行高倍率；长文行距可调到舒适值；标题/代码行高同步。
- **Typora 证据**: CSS [TYPO] “line-height… GitHub theme uses 1.6… 1.4–1.6 comfortable”；来源 `https://support.typoraio.cn/Line-Spacing/`（文档内嵌 CSS）。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:398`（22/16 = 1.375）；`theme/config.rs:282`；设置行 `model.rs:217-222`。
- **目标**: 默认值经设计评审后调整（基线 D2 建议 1.6），并保持令牌唯一。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/tokens.rs` 内联测试；`view/layout_tests.rs`。
- **视觉规格**: `visual-contract.md §3.1`；默认值变更必须先改契约。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 1.375 是当前最直接的可感知审美差距（基线 §4.9 第 1 项）。

### P4-04 · A · 段距

- **id**: P4-04
- **path**: `visual/01-typography/paragraph-gap`
- **单一职责**: 决定段落之间与标题之间的垂直间距。
- **用户可见行为**: 段落之间有固定呼吸感；标题前后距大于段距。
- **Typora 证据**: CSS [TYPO] “#write p { margin-top: 0.25rem; margin-bottom: 0.25rem; }”；来源 `https://support.typoraio.cn/Line-Spacing/`。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:420-423`（`PARA_GAP=10`、`HEADING_GAP=16`）；无用户设置。
- **目标**: 保持单一常量；不新增「段距滑块」。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`（间距断言）。
- **视觉规格**: `visual-contract.md §3`；10px 是否偏紧待设计评审。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 10px 不足半行，长文呼吸感弱（基线 §4.3）。

### P4-05 · A · 版心宽度

- **id**: P4-05
- **path**: `visual/01-typography/measure`
- **单一职责**: 决定正文列最大宽度与居中策略。
- **用户可见行为**: 宽窗口下正文列有上限并居中；可设置边距档位。
- **Typora 证据**: CSS [TYPO] “#write { max-width: 1800px; }”；来源 `https://support.typoraio.cn/Width-of-Writing-Area/`。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:425`（>1600px 时约 40 全角字符）；`theme/config.rs:137-190`（`DocMargin`）。
- **目标**: 版心由「字符数」而非像素决定，保证跨字号稳定。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`（宽窗口版心）。
- **视觉规格**: `visual-contract.md §3`；40 全角字符写入契约。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 侧栏（P1-08）出现后版心计算要减面板宽，否则正文偏移。

### P4-06 · B · 对齐（两端/居中）

- **id**: P4-06
- **path**: `visual/01-typography/alignment`
- **单一职责**: 支持正文两端对齐与居中。
- **用户可见行为**: 段落可两端对齐；标题/图片可居中。
- **Typora 证据**: DOC [TYPO] “Justify Alignment… Center alignment”。来源 `https://support.typoraio.cn/Typeset/`。
- **Veil 当前**: 未实现（正文左对齐；图片对齐属 P3-36，不算正文对齐）。
- **目标**: 只做两端对齐；居中由块级样式控制，不做全局开关。
- **状态**: missing
- **测试夹具**: 待建：中英混排两端对齐的避头尾。
- **视觉规格**: 对齐不得改变 `visual-contract.md §3` 的行高。
- **性能预算**: 无。
- **负责人**: 视觉 / 渲染
- **风险**: 两端对齐与 CJK 禁则叠加会放大字间距空洞。

### P4-07 · A · 标题字阶

- **id**: P4-07
- **path**: `visual/01-typography/heading-scale`
- **单一职责**: 定义 H1–H6 的字号、字重、行高与上下间距。
- **用户可见行为**: 六级标题有清晰层级；H4–H6 以缩进区分而不是字号。
- **Typora 证据**: DOC [CSS]/[THEMES] 主题 CSS 决定标题样式；具体比值 `UNVERIFIED`。来源 `https://support.typoraio.cn/Add-Custom-CSS/`。
- **Veil 当前**: `crates/veil-ui/src/type_scale.rs:10-32`；`visual-contract.md §3.2`。
- **目标**: H1–H3 阶梯明显；H4–H6 用缩进（README 已声明不设独立字阶）。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/type_scale.rs` 内联测试；实拍 `docs/qa/evidence/assisted-2026-11-27/dpi-150.png`。
- **视觉规格**: `visual-contract.md §3.2`（冻结比值）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 当前 H2/H3 差距小、H4–H6 近似，层级偏平（基线 §4.3）。

### P4-08 · C · 标题自动编号

- **id**: P4-08
- **path**: `visual/01-typography/heading-numbering`
- **单一职责**: 为正文标题、大纲、TOC 显示自动编号。
- **用户可见行为**: 标题前显示 1./1.1；大纲/TOC 同步。
- **Typora 证据**: DOC [Auto-Numbering] “Auto-numbering in Article… Outline… TOC”（通过自定义 CSS）。来源 `https://support.typoraio.cn/Auto-Numbering/`。
- **Veil 当前**: 未实现（无编号视图层）。
- **目标**: 编号是视图派生，不写入源码；与 TOC 共用计数。
- **状态**: missing
- **测试夹具**: 待建：H1–H3 文档 × 正文/大纲/TOC 三处一致。
- **视觉规格**: 编号颜色走次要文本（§7 对比度 ≥4.5）。
- **性能预算**: 无。
- **负责人**: 视觉 / 内核
- **风险**: 编号会改变标题文本测量，进而影响折行与 PDF 分页。

### P4-09 · A · 引用块样式

- **id**: P4-09
- **path**: `visual/02-blocks/blockquote`
- **单一职责**: 定义引用块的左边线、底色、内边距与文字色。
- **用户可见行为**: 引用有明显边界但不抢正文；嵌套层级可区分。
- **Typora 证据**: 主题 CSS 决定（`DOC [THEMES]` 声明一切样式由 CSS 控制）；具体值 `UNVERIFIED`。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: `crates/veil-ui/src/view/style.rs`；`visual-contract.md §6` 白名单。
- **目标**: 只用 hairline 左边线与 alpha 底色，不新增线宽。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`；`color_lint_tests.rs`。
- **视觉规格**: `visual-contract.md §4`（线宽）、§5（alpha）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 引用底色若用新彩色会突破「正文三色预算」。

### P4-10 · B · 列表样式

- **id**: P4-10
- **path**: `visual/02-blocks/lists`
- **单一职责**: 定义项目符号、编号、缩进与任务复选框的视觉。
- **用户可见行为**: 无序用圆点/空心点分层；有序用数字；任务有复选框。
- **Typora 证据**: DOC [LIST] “Ordered List Styles… Unordered List Styles… Nested Lists… Task Lists”。来源 `https://support.typoraio.cn/List-Style/`。
- **Veil 当前**: `crates/veil-ui/src/view/layout`（列表缩进/标记绘制）；不支持自定义符号。
- **目标**: 三级符号变化由主题固定；不开放用户自定义。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs`；`app_tests/blocks.rs`。
- **视觉规格**: 缩进 14/16px 档；符号对齐到文本基线。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 自定义列表样式是 Typora 的 CSS 生态能力；封闭后会被审美用户视为限制。

### P4-11 · B · 表格样式

- **id**: P4-11
- **path**: `visual/02-blocks/tables`
- **单一职责**: 定义表格边框、单元格内边距、表头强调、列宽策略与斑马纹。
- **用户可见行为**: 表格有清晰网格；表头加粗；列宽按内容或版心分配。
- **Typora 证据**: DOC [TABLE] 表格由主题 CSS 控制；具体内边距 `UNVERIFIED`。来源 `https://support.typoraio.cn/Table-Editing/`。
- **Veil 当前**: `crates/veil-ui/src/tokens.rs:455-456`（`TABLE_PAD 8×5`）；`view/table_strategy/width.rs`。
- **目标**: 表格默认撑满版心；内边距与正文节奏一致。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/view/table_strategy/mod.rs:304-342`。
- **视觉规格**: 表格网格线走 `visual-contract.md §4` hairline；表头不加底色。
- **性能预算**: 大表 P7-08。
- **负责人**: 视觉
- **风险**: 当前表格贴边、内边距小（基线 §4.3），是最易被感知的「工程感」。

### P4-12 · A · 代码块高亮与背景

- **id**: P4-12
- **path**: `visual/02-blocks/code-block`
- **单一职责**: 定义代码块背景、等宽字体、语法高亮配色与复制按钮。
- **用户可见行为**: 代码块有独立底色；关键字/字符串/注释分色；右上角语言标签+复制。
- **Typora 证据**: DOC [CODE] “Syntax Highlight… Code Block Styles/Themes”；DOC [THEMES]。来源 `https://support.typoraio.cn/Code-Fences/`。
- **Veil 当前**: `crates/veil-ui/src/view/highlight.rs`；`tokens.rs:402`（CODE_SCALE）；`theme::SyntaxColors`。
- **目标**: 7 类语法色独立预算，不占正文彩色预算。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/color_lint_tests.rs`；`docs/qa/syntax-matrix.md`。
- **视觉规格**: `visual-contract.md §1`（代码块 7 类彩色预算）。
- **性能预算**: 大代码块 P7-06。
- **负责人**: 视觉 / 渲染
- **风险**: 语法色是 7 类独立预算，任何新 token 都要过 color lint。

### P4-13 · B · 代码块行号/折行/缩进显示

- **id**: P4-13
- **path**: `visual/02-blocks/code-block-options`
- **单一职责**: 控制代码块行号、长行折行/横向滚动、Tab 显示宽度。
- **用户可见行为**: 可开行号；长行可折行；Tab 宽度可设。
- **Typora 证据**: DOC [CODE] “Show / Hide Line Numbers… Auto Wrap Long Lines… Indent Size for Code”。来源 `https://support.typoraio.cn/Code-Fences/`。
- **Veil 当前**: 未实现代码块选项（`config.tab_width` 仅影响编辑缩进；无行号/折行开关）。
- **目标**: 行号默认关；折行默认开（纸面一致）。
- **状态**: missing
- **测试夹具**: 待建：长行/含 Tab 代码块 × 两开关。
- **视觉规格**: 行号列宽固定字符格，不挤压代码。
- **性能预算**: 无。
- **负责人**: 视觉 / 渲染
- **风险**: 折行会改变代码块高度，进而影响滚动锚点与 PDF 分页。

### P4-14 · A · 链接与行内代码样式

- **id**: P4-14
- **path**: `visual/03-inline/links-code`
- **单一职责**: 定义链接、已访问链接、行内代码的视觉区分。
- **用户可见行为**: 链接有颜色且可辨；行内代码有浅底/等宽；悬停有下划线或指针。
- **Typora 证据**: 主题 CSS（`DOC [THEMES]`）；具体色值 `UNVERIFIED`。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: `crates/veil-ui/src/view/style.rs`；链接色 `README.md:92`；`tokens.rs`。
- **目标**: 链接色对比度 ≥4.5；行内代码不改变行高。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/color_lint_tests.rs`；`visual-contract.md §7` 对比度矩阵。
- **视觉规格**: `visual-contract.md §2`（灰阶/色相）、§7。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 链接色是唯一允许的第二彩色，新增会破坏三色预算。

### P4-15 · A · 图片样式与图注

- **id**: P4-15
- **path**: `visual/03-inline/image-style`
- **单一职责**: 定义图片最大宽度、居中、圆角/阴影与 alt 图注排版。
- **用户可见行为**: 图片不超版心；alt 显示为图注；独立图片可居中。
- **Typora 证据**: DOC [IMAGES] “Resize Image… Center / do not Center Image”（Typeset）。来源 `https://support.typoraio.cn/Images/`、`.../Typeset/`。
- **Veil 当前**: `crates/veil-ui/src/view/layout/layout_engine.rs:944-945`；README 第 27 条。
- **目标**: 无阴影、无圆角；图注弱化但不小于 12px。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/view/layout_tests.rs:1318-1330`；`app_tests/media.rs`。
- **视觉规格**: 图注走次要文本（§7 ≥4.5）；图片最大宽 = 版心。
- **性能预算**: 图片解码 P7-06。
- **负责人**: 视觉
- **风险**: 图注字号若小于最小闭集会缺字/糊。

### P4-16 · B · 数学公式样式

- **id**: P4-16
- **path**: `visual/03-inline/math-style`
- **单一职责**: 定义公式字号、行高、上下标缩放与编号列。
- **用户可见行为**: 行内公式与正文基线对齐；展示公式居中或左对齐；编号右对齐。
- **Typora 证据**: DOC [MATH] MathJax 渲染；具体排版 `UNVERIFIED`。来源 `https://support.typoraio.cn/Math/`。
- **Veil 当前**: `crates/veil-ui/src/math.rs:1-20`（latex-rust 光栅化）；`view/layout` 数学块。
- **目标**: 行内公式不撑大行高；展示公式不超版心。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/math.rs` 内联测试；`app_tests/media.rs`。
- **视觉规格**: 数学字号派生自正文（`type_scale`），不新增字族。
- **性能预算**: 公式重排 P7-06。
- **负责人**: 视觉 / 渲染
- **风险**: latex-rust 字形与 MathJax 不同，跨工具导出会出现视觉差异。

### P4-17 · C · Mermaid 主题

- **id**: P4-17
- **path**: `visual/03-inline/mermaid-theme`
- **单一职责**: 让图表配色跟随当前明/暗主题。
- **用户可见行为**: 切主题后图表重渲染并换色；暗色下文字可读。
- **Typora 证据**: DOC [DIAGRAM] 图表由主题 CSS 影响；具体映射 `UNVERIFIED`。来源 `https://support.typoraio.cn/Draw-Diagrams-With-Markdown/`。
- **Veil 当前**: `crates/veil-ui/src/mermaid_renderer.rs`；`platform/mermaid_offline.rs`；`docs/qa/mermaid-dark-2026-11-27.md`。
- **目标**: 只用主题色板；不引入图表专用彩色预算。
- **状态**: parity
- **测试夹具**: `crates/veil-mermaid-offline/src/tests/`；`docs/qa/evidence/mermaid-dark-2026-11-27/`。
- **视觉规格**: 对比度矩阵 `visual-contract.md §7` 覆盖图表文字。
- **性能预算**: P7-05。
- **负责人**: 视觉
- **风险**: 图表内部配色不受 color lint 管控，需单独对比度快照。

### P4-18 · B · 脚注与 TOC 样式

- **id**: P4-18
- **path**: `visual/03-inline/footnote-toc`
- **单一职责**: 定义脚注区、脚注引用、TOC 层级缩进与链接态的视觉。
- **用户可见行为**: 脚注区有分隔线；引用 `[n]` 是链接色；TOC 按层级缩进。
- **Typora 证据**: DOC [TOC] “TOC extracts all headings… Export with TOC”；DOC [MDREF] Footnotes。来源 `https://support.typoraio.cn/TOC/`、`.../Markdown-Reference/`。
- **Veil 当前**: `crates/veil-core/src/html/footnote.rs`；`crates/veil-ui/src/view/layout/mod.rs:632`（TOC）。
- **目标**: 脚注分隔线走 hairline；TOC 缩进步长与大纲一致。
- **状态**: parity
- **测试夹具**: `crates/veil-core/src/html` 内联测试；`view/layout_tests.rs`。
- **视觉规格**: `visual-contract.md §4/§5`；TOC 行高同正文。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 脚注编号与 P3-23 的顺序必须同源，否则导出错位。

### P4-19 · A · 选择/查找命中/焦点样式

- **id**: P4-19
- **path**: `visual/04-states/selection-find-focus`
- **单一职责**: 定义选区、查找命中、当前命中、失焦选区的颜色与层级。
- **用户可见行为**: 选区可见但不遮字；当前命中比普通命中更醒目；窗口失焦时选区变淡。
- **Typora 证据**: 主题 CSS（`DOC [THEMES]`）；具体值 `UNVERIFIED`。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: `crates/veil-ui/src/paint/overlay.rs`；`view/style.rs`；`visual-contract.md §6.2`。
- **目标**: 状态层只用 alpha 阶梯，不新增彩色。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/color_lint_tests.rs`；`paint/mod.rs:937-947`。
- **视觉规格**: `visual-contract.md §5`（sel/hover 遮罩）、§6.2（叠加顺序）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 命中高亮与选区叠加顺序错误会导致文字不可读。

### P4-20 · A · 内置主题集

- **id**: P4-20
- **path**: `visual/05-themes/builtin-themes`
- **单一职责**: 提供多套可选内置主题（浅色/深色）。
- **用户可见行为**: 主题菜单可选多套；切换立即生效。
- **Typora 证据**: DOC [THEMES] “Typora has 6 built-in themes”。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: 3 套（Light/Dark/High Contrast），`visual-contract.md:44-74`；菜单 `chrome/mod.rs:241-245`。
- **目标**: 保持 3 套语义主题；不追求 6 套外观主题（视觉契约优先）。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/color_lint_tests.rs`（三主题对比度）；`tokens.rs` 三主题测试。
- **视觉规格**: `visual-contract.md §2`（共享灰阶/色相锚点）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 主题数量不是审美；差异化的应是排版质量，不是皮肤数量。

### P4-21 · B · 自定义 CSS

- **id**: P4-21
- **path**: `visual/05-themes/custom-css`
- **单一职责**: 允许用户追加 CSS 覆盖当前主题（全局或按主题）。
- **用户可见行为**: 放入 `base.user.css` 后重启生效；可按主题覆盖；可调试。
- **Typora 证据**: DOC [CSS] “base.user.css… [theme].user.css… Debug CSS”。来源 `https://support.typoraio.cn/Add-Custom-CSS/`。
- **Veil 当前**: 未实现（自绘渲染，无 CSS 引擎；`grep -ri custom_css` 0 命中）。
- **目标**: 不做 CSS；若要开放主题，必须设计受限样式 DSL（见 D8 决策）。
- **状态**: non-goal（待拍板：CSS 主题生态 vs 自绘契约）
- **测试夹具**: 无。
- **视觉规格**: 任何开放样式都必须仍过 `visual-contract.md`。
- **性能预算**: 无。
- **负责人**: 产品 / 视觉
- **风险**: 引入 CSS 引擎等于引入 WebView 级复杂度，与 D-02 直接冲突。

### P4-22 · B · 主题安装与主题文件夹

- **id**: P4-22
- **path**: `visual/05-themes/theme-install`
- **单一职责**: 从主题文件夹安装/切换/删除主题。
- **用户可见行为**: 打开主题文件夹；复制 `.css` 后出现在主题菜单；可删除。
- **Typora 证据**: DOC [THEMES] “Custom Themes Installation… Open Theme Folder… Restart”。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: 未实现（主题编译进二进制；无主题目录）。
- **目标**: 与 P4-21 同一决策：不开放 CSS 主题则不做安装。
- **状态**: non-goal（待拍板，依赖 P4-21）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 主题安装会带来资源加载/路径穿越/字体分发三类安全问题。

### P4-23 · B · 浅色/深色独立主题绑定

- **id**: P4-23
- **path**: `visual/05-themes/light-dark-theme-pair`
- **单一职责**: 为浅色模式与深色模式分别记住一套主题，并随系统切换。
- **用户可见行为**: 浅色选 A、深色选 B；系统切换时自动换。
- **Typora 证据**: DOC [THEMES] “You can set separate themes for light mode and dark mode”。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: 仅 Light/Dark/System 三态，无「每模式一套主题」；`theme/config.rs:11-49`。
- **目标**: 三套语义主题下不需要双绑定；若未来加外观主题再做。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app/theme_config.rs` 内联测试。
- **视觉规格**: `visual-contract.md §2`（三主题共享锚点）。
- **性能预算**: 无。
- **负责人**: 视觉
- **风险**: 双绑定与高对比度主题交互复杂，收益低。

### P4-24 · A · 深色模式与跟随系统

- **id**: P4-24
- **path**: `visual/05-themes/dark-mode`
- **单一职责**: 提供浅色/深色/跟随系统三态，并在系统主题变化时重绘。
- **用户可见行为**: 切换后全窗（含菜单/状态栏/滚动条）换色；跟随系统立即响应。
- **Typora 证据**: DOC [THEMES] 浅/深主题；DOC [WIN] “Dark Mode”。来源 `https://support.typoraio.cn/About-Themes/`、`.../Typora-on-Windows/`。
- **Veil 当前**: `crates/veil-ui/src/theme/config.rs:11-49`；`crates/veil/src/platform/theme.rs`；`chrome/mod.rs:241-245`。
- **目标**: 三态持久化；系统切换不需要重启。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/app/theme_config.rs`；`app_tests/chrome_ui.rs`。
- **视觉规格**: `visual-contract.md §2`、§7（两主题各自对比度）。
- **性能预算**: 无。
- **负责人**: 视觉 / 平台
- **风险**: 深色下 Mermaid/图片/表格需要独立对比度快照，不能只测正文。

### P4-25 · C · 滚动条与平滑滚动

- **id**: P4-25
- **path**: `visual/06-motion/scrollbar-smooth-scroll`
- **单一职责**: 定义滚动条外观与滚动是否带平滑/惯性。
- **用户可见行为**: 滚动条细窄、悬停加粗；滚轮滚动是即时或平滑。
- **Typora 证据**: 主题 CSS 控制滚动条；平滑滚动未在文档记载，`UNVERIFIED`。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: `crates/veil-ui/src/paint/scrollbar.rs`（自绘滚动条）；无平滑滚动（基线 §4.5）。
- **目标**: 保持即时滚动（低延迟优先）；不做惯性。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/paint/scrollbar.rs` 内联测试。
- **视觉规格**: 滚动条宽 3px（`visual-contract.md §4` rail）。
- **性能预算**: 滚动 P7-03。
- **负责人**: 视觉 / 渲染
- **风险**: 平滑滚动会引入常驻定时器，违反「空闲不唤醒」原则。

### P4-26 · B · 界面多语言

- **id**: P4-26
- **path**: `visual/07-interface/i18n`
- **单一职责**: 提供界面文案的多语言切换，并跟随系统语言。
- **用户可见行为**: 中文/英文界面；可手动指定；重启生效。
- **Typora 证据**: DOC [LANG] 约 30 种语言清单。来源 `https://support.typoraio.cn/Languages-Support/`。
- **Veil 当前**: `crates/veil-ui/src/i18n/zh_cn.rs`、`en_us.rs`（540 键）；`theme/config.rs:51-90`（`UiLanguage`）。
- **目标**: 保持中/英；不追求 30 种语言数量。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/i18n/` 键完整性测试；`app_tests/chrome_ui.rs`。
- **视觉规格**: 文案变长不得撑破 520px 最小窗口（P1-19）。
- **性能预算**: 无。
- **负责人**: 文档 / 视觉
- **风险**: 新增语言会放大排版验证成本；「少即是多」下不建议扩语言。

## 7. P5 导出与打印

> 路由：导出入口 → 逐格式 → PDF 细节 → 打印/分页。导出不得改变文档；预览与打印共用同一分页器。

### P5-01 · A · 导出入口与格式支持面

- **id**: P5-01
- **path**: `export/01-entry/format-surface`
- **单一职责**: 从菜单/快捷键进入导出，并列出当前可用的导出格式。
- **用户可见行为**: File → Export 有格式子菜单；`Ctrl+E` 直接 HTML，`Ctrl+Shift+E` 直接 PDF。
- **Typora 证据**: DOC [EXPORT] “File → Export… HTML / PDF / Image / Word / OpenOffice / RTF / ePub / LaTeX / Wiki…”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: `crates/veil-ui/src/chrome/mod.rs:149-160`（Export/ExportPdf/Print）；`crates/veil/src/export/mod.rs:28-45`。
- **目标**: 格式面先补齐「HTML/PDF/图片/Word」，其余按需求逐项拍板。
- **状态**: partial
- **测试夹具**: `crates/veil-ui/src/app_tests/chrome_ui.rs`（导出菜单项）；`crates/veil/src/export` 内联测试（95 个）。
- **视觉规格**: 菜单沿用 P1-18。
- **性能预算**: 导出耗时 P7-07。
- **负责人**: 产品 / 平台
- **风险**: 格式数量不是胜负手；每加一种格式都增加一条永久维护面。

### P5-02 · A · 导出路径与命名冲突

- **id**: P5-02
- **path**: `export/01-entry/output-path`
- **单一职责**: 让用户确认导出位置，并在同名时生成不覆盖的新文件名。
- **用户可见行为**: 导出对话框可改路径；同名生成 `名称 (2).pdf`；取消即中止。
- **Typora 证据**: DOC [EXPORT] “Export Location… Export with Previous Settings”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: README 第 14 条；`crates/veil/src/export/mod.rs`；文件名冲突处理在导出编排层。
- **目标**: 永不静默覆盖既有导出文件。
- **状态**: parity
- **测试夹具**: `crates/veil/src/export` 内联测试；`app_tests/io.rs`。
- **视觉规格**: 系统文件对话框（P6-07）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: `(2)` 命名需在 PDF/HTML/图片三种扩展名上一致，否则用户找不到文件。

### P5-03 · B · 导出记忆与每文件配置

- **id**: P5-03
- **path**: `export/01-entry/export-memory`
- **单一职责**: 记住上次导出设置，支持「覆盖上次导出」，并支持 Front Matter 每文件覆盖。
- **用户可见行为**: 再次导出沿用上次格式/路径；一键覆盖上次文件；YAML 可覆盖页眉页脚等。
- **Typora 证据**: DOC [EXPORT] “Export with Previous Settings… Export and Overwrite with Previous… Per-file Configurations”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（每次导出重新确认；无导出历史；Front Matter 不参与配置，P3-22）。
- **目标**: 先做「上次目录/格式」记忆；覆盖上次需显式确认。
- **状态**: missing
- **测试夹具**: 待建：导出两次 → 第二次默认沿用；覆盖确认。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: UX
- **风险**: 导出记忆是隐式状态，必须可清除，否则会导出到意外目录。

### P5-04 · A · HTML（自包含）

- **id**: P5-04
- **path**: `export/02-formats/html-self-contained`
- **单一职责**: 导出单文件 HTML，内联 CSS 与本地资源，无外部依赖。
- **用户可见行为**: 导出的 `.html` 双击即可离线查看；图片以 data URI 内嵌（相对图片）。
- **Typora 证据**: DOC [EXPORT] “HTML… HTML (without styles)… Image… Change Theme”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: `crates/veil/src/export/mod.rs:39-45`（`html_of_doc` + base_dir 内嵌）；README 第 7 条。
- **目标**: 自包含是默认；主题跟随当前明/暗。
- **状态**: parity
- **测试夹具**: `crates/veil/src/export` 内联测试（95 个）；`docs/qa/golden/html/`。
- **视觉规格**: 导出 CSS 从当前主题令牌生成，不硬编码颜色。
- **性能预算**: P7-07。
- **负责人**: 平台
- **风险**: data URI 会让大图 HTML 体积暴涨，需有上限与提示。

### P5-05 · C · HTML（无样式）

- **id**: P5-05
- **path**: `export/02-formats/html-plain`
- **单一职责**: 导出仅语义标签、不含主题 CSS 的 HTML。
- **用户可见行为**: 产出干净 `<h1>/<p>/<table>`，可嵌入既有站点。
- **Typora 证据**: DOC [EXPORT] “HTML (without styles)”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（仅有带内联主题的 HTML）。
- **目标**: 复用同一 HTML 生成器，只切换样式注入。
- **状态**: missing
- **测试夹具**: 待建：同文档两模式 diff，仅 `<style>` 差异。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 无样式 HTML 会暴露标签选择差异（GFM exact 弱项）。

### P5-06 · B · HTML 选项（大纲/自定义内容/YAML/主题）

- **id**: P5-06
- **path**: `export/02-formats/html-options`
- **单一职责**: 控制 HTML 是否含大纲、追加自定义内容、导出 YAML 元数据、选择主题。
- **用户可见行为**: 勾选后 HTML 顶部出现大纲；追加封面/说明；`<meta>` 含标题作者。
- **Typora 证据**: DOC [EXPORT] “Outline… Add Custom Contents… Export YAML meta… Change Theme”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 仅跟随当前主题；无大纲/自定义/元数据选项。
- **目标**: 先做大纲与 `<meta>`；自定义 HTML 片段暂不做。
- **状态**: partial
- **测试夹具**: 待建：三开关 × 标题/作者。
- **视觉规格**: HTML 大纲样式沿用 TOC（P4-18）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 自定义 HTML 片段是注入面，必须净化（P8-09）。

### P5-07 · C · 图片导出

- **id**: P5-07
- **path**: `export/02-formats/image`
- **单一职责**: 把整篇文档渲染为长图，可设宽度/字号/质量/主题。
- **用户可见行为**: 导出 PNG/JPEG 长图；选择主题与宽度。
- **Typora 证据**: DOC [EXPORT] “Image… Width and Font Size… Image Quality… Theme”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（无长图导出）。
- **目标**: 复用屏幕渲染器离屏渲染；不做分页。
- **状态**: missing
- **测试夹具**: 待建：1 万字文档 → 长图尺寸/内存上限。
- **视觉规格**: 长图必须与屏幕同主题令牌。
- **性能预算**: 待定：单张 ≤ 浏览器可打开上限（需实测）。
- **负责人**: 渲染
- **风险**: 超长图会触发 GPU/CPU 纹理上限，需分片策略。

### P5-08 · A · PDF（内置原生）

- **id**: P5-08
- **path**: `export/03-pdf/native`
- **单一职责**: 用原生矢量管线导出 PDF，文本可搜索/复制。
- **用户可见行为**: `Ctrl+Shift+E` 导出 `.pdf`；文本可选；中文不缺字；失败给可操作错误。
- **Typora 证据**: DOC [EXPORT] “PDF… Paper Size… Theme… Page Break… Header / Footer… PDF Metadata”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: `crates/veil/src/platform/pdf/mod.rs`；`pdf/font.rs:330-419`（CJK 子集）；README 第 14 条。
- **目标**: 保持矢量；绝不降级为位图 PDF。
- **状态**: parity
- **测试夹具**: `crates/veil/src/platform/pdf` 内联测试（23 个）；`pdf_layout_consistency_tests.rs`。
- **视觉规格**: 纸张排版沿用 `visual-contract.md §3` 的纸面字阶。
- **性能预算**: P7-07。
- **负责人**: 平台
- **风险**: 无 CJK 字体机器上必须报错而不是导出方框。

### P5-09 · B · PDF 纸张与边距

- **id**: P5-09
- **path**: `export/03-pdf/paper-margin`
- **单一职责**: 选择纸张大小与页边距。
- **用户可见行为**: A4/A5/自定义纸张；边距 5–50mm；导出即生效。
- **Typora 证据**: DOC [EXPORT] “Paper Size (A4, A5, etc) or custom size, and page margins”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: `theme/config.rs:257-261`（`EXPORT_MARGIN_MM_MIN/MAX`）；PDF 固定 A4（`crates/veil/src/platform/pdf/page.rs:16-17` 的 `A4_WIDTH/A4_HEIGHT`）。
- **目标**: 至少 A4/A5/Letter 三档；边距已有。
- **状态**: partial
- **测试夹具**: `crates/veil/src/platform/pdf` 内联测试。
- **视觉规格**: 纸面字阶 `visual-contract.md §3.3`。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 纸张切换会改变分页，需重跑分页一致性测试。

### P5-10 · B · PDF 页眉/页脚

- **id**: P5-10
- **path**: `export/03-pdf/header-footer`
- **单一职责**: 在每页顶部/底部写入可含变量的页眉页脚。
- **用户可见行为**: 设置 `${title} - ${author}`；页脚 `第 ${pageNo}/${pageCount} 页`。
- **Typora 证据**: DOC [EXPORT] “Header / Footer… ${title}… ${pageNo} / ${pageCount}”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（无页眉页脚；仅页码开关）。
- **目标**: 变量集固定；缺值留空不显示 `${}`。
- **状态**: missing
- **测试夹具**: 待建：标题/作者/页码三变量 + 中英混排。
- **视觉规格**: 页眉页脚字号小于正文，走纸面字阶派生。
- **性能预算**: 无。
- **负责人**: 平台 / 视觉
- **风险**: 页眉与正文抢边距，边距太小时会重叠。

### P5-11 · B · PDF 元数据与封面

- **id**: P5-11
- **path**: `export/03-pdf/metadata-cover`
- **单一职责**: 写入 PDF 标题/作者/主题/关键词，并可插入封面/自定义首页。
- **用户可见行为**: 阅读器标题栏显示文档标题；可加封面页与自定义 HTML 封面。
- **Typora 证据**: DOC [EXPORT] “PDF Metadata… Add Custom Content (PDF)… Example: Add Cover Page”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（PDF 仅书签/页码/TOC/边距；无元数据/封面）。
- **目标**: 先接 `title`/`author`；封面不做 HTML 注入，用纯排版模板。
- **状态**: missing
- **测试夹具**: 待建：元数据读取 + 封面页数 + 书签起始页。
- **视觉规格**: 封面用纸面字阶，不引入新字体。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 封面会改变页码与书签偏移，必须与 P5-13 同测。

### P5-12 · A · PDF 书签

- **id**: P5-12
- **path**: `export/03-pdf/bookmarks`
- **单一职责**: 按标题层级生成 PDF 书签。
- **用户可见行为**: PDF 阅读器左侧出现多级目录；点击跳转。
- **Typora 证据**: DOC [OUTLINE] “The outline is auto generated for exported PDF”。来源 `https://support.typoraio.cn/Outline/`。
- **Veil 当前**: `crates/veil/src/platform/pdf/outline.rs:1-20`；`pdf/mod.rs` 书签测试。
- **目标**: 只收 H1–H3（可配）；中文标题按 UTF-16BE 写入。
- **状态**: parity
- **测试夹具**: `crates/veil/src/platform/pdf/mod.rs:587-649`（中文书签嵌套）。
- **视觉规格**: 无（PDF 阅读器渲染）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 标题 slug 与书签目标必须同源（P3-24）。

### P5-13 · A · PDF 页码与 TOC

- **id**: P5-13
- **path**: `export/03-pdf/page-numbers-toc`
- **单一职责**: 在页脚写页码，并可插入带页码的目录页。
- **用户可见行为**: 每页页码；可选 TOC 页；TOC 条目跳转到对应页。
- **Typora 证据**: DOC [EXPORT] “Header / Footer… ${pageNo}”；DOC [TOC] “Export with TOC”。来源 `https://support.typoraio.cn/Export/`、`.../TOC/`。
- **Veil 当前**: `theme/config.rs:269-277`（`export_page_numbers`/`export_toc`）；`platform/pdf/outline.rs`。
- **目标**: 页码/TOC 是设置项，默认关；TOC 页码与书签一致。
- **状态**: parity
- **测试夹具**: `crates/veil/src/platform/pdf` 内联测试；`pdf_layout_consistency_tests.rs`。
- **视觉规格**: 页码字号小于正文；TOC 行距同正文。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: TOC 页会改变总页数，`${pageCount}` 必须二次回填。

### P5-14 · C · PDF via LaTeX/Pandoc

- **id**: P5-14
- **path**: `export/03-pdf/pandoc-latex`
- **单一职责**: 通过外部 Pandoc+LaTeX 引擎生成 PDF。
- **用户可见行为**: 选择 PDF (LaTeX/Pandoc)，指定引擎/模板/元数据。
- **Typora 证据**: DOC [EXPORT] “PDF (LaTeX / Pandoc)… pdflatex, lualatex, xelatex…”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（无外部进程导出管线）。
- **目标**: 不做；原生 PDF 是唯一矢量路径（README 明确）。
- **状态**: non-goal（已决：不引入 Pandoc 依赖）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 引入 Pandoc 会破坏「单文件、零运行时」承诺（D-02）。

### P5-15 · A · Word（.docx）导出

- **id**: P5-15
- **path**: `export/04-formats/docx`
- **单一职责**: 导出 `.docx`，支持样式参考模板。
- **用户可见行为**: 导出 Word 文档；标题/列表/表格保留；可用参考模板定制样式。
- **Typora 证据**: DOC [EXPORT] “Word (.docx)… Style Reference”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现（`grep -ri docx` 0 命中）。
- **目标**: 若做，自带最小 OOXML 写入器，不引 Pandoc；先只覆盖标题/段落/列表/表格/代码。
- **状态**: missing
- **测试夹具**: 待建：解压 docx 校验 `word/document.xml` 结构。
- **视觉规格**: Word 端样式由参考模板决定，不复刻屏幕像素。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: OOXML 是长期维护面；公式/图表/Mermaid 很难等价。

### P5-16 · C · ODT/RTF/ePub/LaTeX 导出

- **id**: P5-16
- **path**: `export/04-formats/office-ebook`
- **单一职责**: 通过 Pandoc 导出 ODT、RTF、ePub、LaTeX。
- **用户可见行为**: 菜单出现对应格式；缺 Pandoc 时提示安装。
- **Typora 证据**: DOC [EXPORT] “OpenOffice (.odt)… RTF… Epub… LaTeX”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现。
- **目标**: 不做；与 P5-14 同一决策（无 Pandoc）。
- **状态**: non-goal（已决）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 同上；格式数量不代表产品质量。

### P5-17 · C · Wiki/rst/Textile/OPML/RevealJS

- **id**: P5-17
- **path**: `export/04-formats/wiki-slides`
- **单一职责**: 导出 MediaWiki/rst/Textile/OPML/RevealJS 等目标格式。
- **用户可见行为**: 菜单可选；输出对应标记语言。
- **Typora 证据**: DOC [EXPORT] “Wiki… Media Wiki… reStructuredText… Textile… OPML… Presentation (RevealJS)”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现。
- **目标**: 不做；外部转换工具可替代。
- **状态**: non-goal（已决）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 长尾格式维护成本 > 收益。

### P5-18 · B · Markdown 重格式化导出

- **id**: P5-18
- **path**: `export/04-formats/markdown-reformat`
- **单一职责**: 把文档转换为其他 Markdown 规范/格式（换行宽度、EOL、缩进、ASCII）。
- **用户可见行为**: 输出规范化 `.md`；可选行宽/CRLF/缩进/仅 ASCII。
- **Typora 证据**: DOC [Markdown-Export] “Convert to other markdown spec… Line Wrap… End of Line… Indent… Only allow ASCII”。来源 `https://support.typoraio.cn/Markdown-Export/`。
- **Veil 当前**: 未实现（无重格式化导出）。
- **目标**: 不做；源码真值下重格式化会改字节，破坏 D-01。
- **状态**: non-goal（待拍板：与往返一致性冲突）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / 内核
- **风险**: 「导出」不应改写用户源码；若做只能写新文件。

### P5-19 · C · 自定义导出命令

- **id**: P5-19
- **path**: `export/04-formats/custom-command`
- **单一职责**: 允许用户配置外部命令作为导出目标。
- **用户可见行为**: 新增导出项，执行自定义命令行。
- **Typora 证据**: DOC [EXPORT] “Other Formats Using Custom Commands… Command… Target File Extension”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现。
- **目标**: 不做；外部命令是任意代码执行面。
- **状态**: non-goal（已决：安全边界）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 安全
- **风险**: 与「无插件/无后台进程」产品约束冲突。

### P5-20 · C · Pandoc 导入

- **id**: P5-20
- **path**: `export/05-import/pandoc-import`
- **单一职责**: 通过 Pandoc 把 docx/rtf 等导入为 Markdown。
- **用户可见行为**: 打开非 `.md` 文件时转换为 Markdown。
- **Typora 证据**: DOC [EXPORT] “Pandoc is also used for importing non-Markdown files such as .docx, .rtf”。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: 未实现。
- **目标**: 不做；与 P5-14 同一决策。
- **状态**: non-goal（已决）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 导入转换质量不可控，且会引入不可审计的第三方进程。

### P5-21 · A · 打印

- **id**: P5-21
- **path**: `export/06-print/print`
- **单一职责**: 通过系统打印对话框打印当前文档，复用 PDF 分页。
- **用户可见行为**: 菜单 File → Print 打开系统打印；可选打印机/份数/页码；取消无副作用。Veil 侧快捷键为 `Ctrl+Alt+P`（Typora 的打印快捷键文档未载）。
- **Typora 证据**: DOC [EXPORT] “only light themes are supported for PDF Export, as well as for print”；DOC [PAGEBREAK] 打印分页 CSS。来源 `https://support.typoraio.cn/Export/`、`.../Page-Breaks/`。
- **Veil 当前**: `crates/veil/src/platform/print.rs:1-20`（GDI + 同一 `pdf_layout`）；README 第 29 条。
- **目标**: 屏幕/PDF/打印共用分页器；打印不产生位图 PDF。
- **状态**: partial（打印存在；纸张/页眉页脚选项缺失）
- **测试夹具**: `crates/veil/src/platform/pdf_layout_consistency_tests.rs`；真机打印 `NOT RUN`。
- **视觉规格**: 打印只允许浅色主题（与 Typora 同口径）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: GDI 打印只在 Windows 真机可验；当前无真机记录。

### P5-22 · B · 分页（强制/自动）

- **id**: P5-22
- **path**: `export/06-print/pagination`
- **单一职责**: 支持强制分页标记与按标题自动分页。
- **用户可见行为**: 插入分页符；导出/打印在某标题前断页。
- **Typora 证据**: DOC [PAGEBREAK] “Automatic Page Breaks… Forced Page Break”。来源 `https://support.typoraio.cn/Page-Breaks/`。
- **Veil 当前**: 未实现（排版器按块高自动断页，但无用户分页符/标题分页选项）。
- **目标**: 强制分页用一个块级标记；自动分页做成导出设置。
- **状态**: missing
- **测试夹具**: 待建：分页符前后页数 + 标题分页（H1）。
- **视觉规格**: 分页不插入可见分隔线（打印/PDF 之外不可见）。
- **性能预算**: 无。
- **负责人**: 平台 / 视觉
- **风险**: 分页符必须同时影响 PDF 与打印，不能只在屏幕显示。

### P5-23 · A · 导出错误处理

- **id**: P5-23
- **path**: `export/07-reliability/errors`
- **单一职责**: 导出失败时保留旧文件并给出可操作错误。
- **用户可见行为**: 字体缺失/目标被锁/路径不可写时提示原因与下一步；旧 PDF 不被破坏。
- **Typora 证据**: DOC [EXPORT] “Require Pandoc to Continue… Other Pandoc Errors”；原生导出错误未载，`UNVERIFIED`。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: README 第 14 条；`crates/veil/src/error.rs`；`export/mod.rs` 错误路径。
- **目标**: 失败即原子回滚，不产生半成品。
- **状态**: parity
- **测试夹具**: `crates/veil/src/export` 内联测试；`app_tests/io.rs`。
- **视觉规格**: 错误框沿用 `visual-contract.md` 的错误态。
- **性能预算**: 无。
- **负责人**: 平台 / QA
- **风险**: 错误文案必须区分「缺字体」「目标被占用」「磁盘满」，否则用户无法自救。

### P5-24 · A · 导出资源策略

- **id**: P5-24
- **path**: `export/07-reliability/remote-assets`
- **单一职责**: 导出/打印永不抓取远程资源。
- **用户可见行为**: 远程图片在导出中不联网；相对图片内嵌；外链保持链接。
- **Typora 证据**: DOC [EXPORT]/[IMAGES] 未明确断网策略，`UNVERIFIED`；按 Veil 隐私约束执行。来源 `https://support.typoraio.cn/Export/`。
- **Veil 当前**: README 第 24 条；`crates/veil/src/export/images.rs`。
- **目标**: 导出无网络副作用；远程图显示占位而非请求。
- **状态**: parity
- **测试夹具**: `crates/veil/src/export` 内联测试（远程资源）。
- **视觉规格**: 占位图沿用 alt 降级（P3-35）。
- **性能预算**: 无。
- **负责人**: 安全
- **风险**: Typora 侧无文档证据；此处是 Veil 的隐私选择，不作为 parity 宣称。

## 8. P6 平台集成

> 路由：文件系统关联 → 启动/Shell → 系统 UI → 文件系统语义。只描述与 Windows 的接缝；渲染/排版在 P4。

### P6-01 · B · `.md` 文件关联

- **id**: P6-01
- **path**: `platform/01-association/file-association`
- **单一职责**: 显式注册/撤销 `.md` 文件关联，且不抢已有默认应用。
- **用户可见行为**: `/register` 后资源管理器双击 `.md` 可用 Veil 打开；`/unregister` 精确撤销。
- **Typora 证据**: DOC [WIN] Windows 安装与“Open with”；DOC [SYSTEM]。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `crates/veil/src/platform/assoc.rs:1-40`（仅 HKCU、仅显式命令、可撤销）。
- **目标**: 不触碰 `UserChoice`；不静默注册。
- **状态**: parity
- **测试夹具**: `crates/veil/src/platform/assoc.rs` 内联测试；真机关联 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 注册表写入是系统级副作用，必须保持「只填空位」。

### P6-02 · C · 右键新建 Markdown 文件

- **id**: P6-02
- **path**: `platform/01-association/shell-new`
- **单一职责**: 在资源管理器右键「新建」中提供 Markdown 文件模板。
- **用户可见行为**: 右键 → 新建 → Markdown 文件，生成空 `.md`。
- **Typora 证据**: DOC [WIN] “New Markdown File from Context Menu”。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: 未实现（`assoc.rs` 只注册打开命令与图标）。
- **目标**: 与 P6-01 同一注册/撤销事务，不单独写注册表。
- **状态**: missing
- **测试夹具**: 待建：注册/撤销后 `ShellNew` 键存在性。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 模板文件路径必须随安装位置变化，便携版会失效。

### P6-03 · B · 命令行打开与启动参数

- **id**: P6-03
- **path**: `platform/02-launch/cli`
- **单一职责**: 解析命令行，打开文件或新窗口，并对未知选项报错。
- **用户可见行为**: `veil.exe note.md` 打开；`veil.exe -- note.md` 处理 `-` 开头文件名；未知选项给可见错误。
- **Typora 证据**: DOC [WIN] “Command Line”；DOC [LAUNCH] “Launch Arguments”；DOC [SHELL]。来源 `https://support.typoraio.cn/Typora-on-Windows/`、`.../Launch-Arguments/`、`.../Use-Typora-From-Shell-or-cmd/`。
- **Veil 当前**: `crates/veil/src/cli.rs:1-60`（`Launch::{Default,Open,NewWindow}`、`--` 终止符、未知选项错误）。
- **目标**: 只保留打开/新窗口/关联三组参数；不支持 Typora 的 Chrome flags。
- **状态**: partial
- **测试夹具**: `crates/veil/src/cli.rs` 内联测试；`app_tests/io.rs`。
- **视觉规格**: 错误框沿用 P5-23。
- **性能预算**: 冷启动 M1。
- **负责人**: 平台
- **风险**: 参数面扩张会变成半个脚本接口，违背极简。

### P6-04 · C · Shell 集成

- **id**: P6-04
- **path**: `platform/02-launch/shell-integration`
- **单一职责**: 从终端/脚本以命令名调用编辑器。
- **用户可见行为**: macOS `open -a Typora file.md`；Windows/Linux 命令行调用。
- **Typora 证据**: DOC [SHELL] “Use Typora from Shell or Cmd”。来源 `https://support.typoraio.cn/Use-Typora-From-Shell-or-cmd/`。
- **Veil 当前**: 未实现（可直接调用 exe 路径，但无安装器写入 PATH/命令别名）。
- **目标**: 不做 PATH 劫持；文档给出「把 exe 目录加入 PATH」的说明即可。
- **状态**: missing
- **测试夹具**: 待建：安装目录下 exe 调用（真机）。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 安装器写 PATH 属系统级改动，默认不做。

### P6-05 · C · JumpList（Windows）

- **id**: P6-05
- **path**: `platform/02-launch/jumplist`
- **单一职责**: 把最近文件/文件夹放进任务栏 JumpList，并支持置顶。
- **用户可见行为**: 右键任务栏图标看到最近文件；可固定常用项。
- **Typora 证据**: DOC [WIN] “Typora will put recent used folders/files on the jump list”。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: 未实现（无 `ICustomDestinationList` 调用；`grep -ri jumplist` 0 命中）。
- **目标**: 只读最近文件，不加入「任务」类别。
- **状态**: missing
- **测试夹具**: 待建：真机 JumpList 条目数/清理。
- **视觉规格**: 系统渲染，无自定义。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: JumpList 会在关闭后仍暴露文件路径（隐私面）。

### P6-06 · C · 窗口置顶

- **id**: P6-06
- **path**: `platform/03-window/always-on-top`
- **单一职责**: 让编辑窗口始终位于其他窗口之上。
- **用户可见行为**: 菜单切换置顶；窗口失去焦点仍在前。
- **Typora 证据**: DOC [WIN] “Pin Window”。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: 未实现（`grep -ri 'always_on_top'` 0 命中）。
- **目标**: 会话态即可，不持久化。
- **状态**: missing
- **测试夹具**: 待建：真机窗口 Z 序。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 置顶会干扰用户其他工作流，默认必须关。

### P6-07 · A · 系统文件对话框

- **id**: P6-07
- **path**: `platform/03-window/file-dialogs`
- **单一职责**: 用系统打开/保存对话框选择文档与导出路径。
- **用户可见行为**: `Ctrl+O`/另存为弹出原生对话框；支持常用路径与文件类型过滤。
- **Typora 证据**: DOC [WIN] 安装/打开路径；原生对话框未明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `crates/veil/src/platform/windows.rs`（`GetOpenFileName`/`GetSaveFileName` FFI）；`platform/mod.rs`。
- **目标**: 只用系统对话框，不自绘文件浏览器。
- **状态**: parity
- **测试夹具**: `app_tests/io.rs`（对话框 trait 桩）；真机 `NOT RUN`。
- **视觉规格**: 系统渲染。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 长路径/网络路径在旧 API 下可能失败（P6-16）。

### P6-08 · B · 剪贴板多格式

- **id**: P6-08
- **path**: `platform/04-system/clipboard-formats`
- **单一职责**: 读写系统剪贴板的文本/HTML/图片格式。
- **用户可见行为**: 从浏览器复制富文本可粘贴为 Markdown；截图可粘贴为图片。
- **Typora 证据**: DOC [COPY] “convert selected content into different formats including HTML, RTF, Plain Text… store simultaneously”。来源 `https://support.typoraio.cn/Copy-and-Paste/`。
- **Veil 当前**: `crates/veil-ui/src/interaction/clipboard.rs`；`crates/veil/src/platform/wic.rs`（图片解码）；无 HTML/RTF 写出。
- **目标**: 读多格式、写纯文本；HTML 写出见 P2-11。
- **状态**: partial
- **测试夹具**: `app_tests/media.rs`（截图粘贴）；待补 HTML 读入。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 多格式剪贴板的所有权/延迟渲染在 Windows 上易出竞态。

### P6-09 · A · 高 DPI 与多显示器

- **id**: P6-09
- **path**: `platform/03-window/dpi-multimonitor`
- **单一职责**: 在 100%–200% DPI 与多显示器间保持布局、字号与光标位置正确。
- **用户可见行为**: 拖到不同 DPI 屏幕，文字清晰、版心不跳、菜单不糊。
- **Typora 证据**: DOC [WIN] “Dark Mode” 等未载 DPI；`UNVERIFIED`。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `crates/veil-ui/src/app/frame.rs:455-457`（`ScaleFactorChanged` 重算）；`docs/qa/evidence/assisted-2026-11-27/dpi.jsonl`（四档 PASS）。
- **目标**: 每屏 DPI 变化即时重排；最小窗口 520×360 不裁切。
- **状态**: parity
- **测试夹具**: `docs/qa/evidence/assisted-2026-11-27/dpi-100.png` 等四档；`dpi.jsonl`。
- **视觉规格**: 所有令牌乘 DPI scale（`tokens.rs`）。
- **性能预算**: 4K 重绘 M11。
- **负责人**: 平台 / 渲染
- **风险**: 跨屏 DPI 切换无真机记录（基线 §4.7 标 D）。

### P6-10 · A · 文件系统监听（外部修改）

- **id**: P6-10
- **path**: `platform/04-system/file-watch`
- **单一职责**: 监听当前文档的外部修改、替换与删除。
- **用户可见行为**: 外部保存后状态栏提示；Veil 不静默覆盖；删除后提示另存。
- **Typora 证据**: DOC [AUTOSAVE]/[VC] 未载外部修改提示；`UNVERIFIED`。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: `crates/veil/src/platform/watch.rs:1-20`（监听父目录 + 文件名过滤）；策略在 `veil-ui`。
- **目标**: 原子替换（tmp+rename）也能感知。
- **状态**: parity
- **测试夹具**: `crates/veil/src/platform/watch.rs` 内联测试；`app_tests/io.rs`。
- **视觉规格**: 状态栏外部变更态（P1-19）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 网络盘/OneDrive 的事件语义不一致，可能漏报。

### P6-11 · A · 行尾与编码/BOM 保留

- **id**: P6-11
- **path**: `platform/04-system/encoding-eol`
- **单一职责**: 保留原文件的 CRLF/LF 与 UTF-8 BOM。
- **用户可见行为**: 打开 CRLF 文件保存后仍 CRLF；带 BOM 文件仍带 BOM。
- **Typora 证据**: DOC [WIN] “Line Ending”；来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `crates/veil-ui/src/docio.rs:1-40`（解码/BOM 记录/行尾保留）。
- **目标**: 字节级往返一致（D-01）；不做编码转换。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/docio.rs` 内联测试；`app_tests/io.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 混合行尾文件必须原样保留，不能「统一」。

### P6-12 · B · 只读与权限错误

- **id**: P6-12
- **path**: `platform/04-system/readonly-permission`
- **单一职责**: 目标文件只读/被占用/无权限时给出可操作错误且不丢编辑内容。
- **用户可见行为**: 保存失败提示原因；内容留在编辑器；可另存为。
- **Typora 证据**: 未在文档明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: `crates/veil/src/error.rs`；`app/state.rs`（保存失败态）；README 第 14/21 条。
- **目标**: 失败不静默；不进入自动重试忙轮询（`autosave.rs:1-6`）。
- **状态**: partial
- **测试夹具**: `app_tests/io.rs`（只读目标）；真机文件锁 `NOT RUN`。
- **视觉规格**: 错误框/状态栏（P1-19）。
- **性能预算**: 无。
- **负责人**: 平台 / QA
- **风险**: Windows 文件锁行为与 Linux 不同，跨平台时需分开测。

### P6-13 · C · 代理与网络

- **id**: P6-13
- **path**: `platform/05-network/proxy`
- **单一职责**: 远程图片请求是否经系统/自定义代理。
- **用户可见行为**: 企业代理环境下远程图片能否加载。
- **Typora 证据**: DOC [LAUNCH] “Launch Typora with proxy…”。来源 `https://support.typoraio.cn/Launch-Arguments/`。
- **Veil 当前**: `crates/veil/src/platform/http.rs:523-525,714`（`WINHTTP_ACCESS_TYPE_NO_PROXY`，刻意直连）。
- **目标**: 保持直连（SSRF 防护要求 peer 可校验）；不为代理开洞。
- **状态**: non-goal（已决：安全优先）
- **测试夹具**: `http.rs` 内联测试；代理环境 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 安全
- **风险**: 企业用户可能完全无法加载远程图片；需在隐私文档说明。

### P6-14 · C · 自动更新

- **id**: P6-14
- **path**: `platform/05-network/auto-update`
- **单一职责**: 检查并安装新版本。
- **用户可见行为**: 启动时提示新版本；可下载安装。
- **Typora 证据**: 文档未单列自动更新，`UNVERIFIED`。来源 `https://support.typoraio.cn/`。
- **Veil 当前**: 未实现，且为明确非目标（`README.md:126-138` 无更新检查；帮助菜单只有 CheckUpdate 打开发布页）。
- **目标**: 不做后台更新；保留手动检查。
- **状态**: non-goal（已决）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / 安全
- **风险**: 安全修复无法自动到达用户（基线风险 7）。

### P6-15 · B · 崩溃日志与诊断导出

- **id**: P6-15
- **path**: `platform/06-diagnostics/crash-diagnostics`
- **单一职责**: 崩溃时落盘报告，并允许用户导出诊断包。
- **用户可见行为**: 崩溃后生成 `veil-crash-*.txt`；帮助菜单可导出诊断。
- **Typora 证据**: DOC [Get-Logs] “Get Logs”；来源 `https://support.typoraio.cn/Get-Logs/`。
- **Veil 当前**: `crates/veil/src/platform/diag.rs`；`crates/veil-ui/src/document/doc_state/export.rs:205-301`（崩溃报告计数/目录）；菜单 `chrome/mod.rs:278`。
- **目标**: 诊断只含版本/配置/日志，不含文档正文。
- **状态**: parity
- **测试夹具**: `doc_state/export.rs` 内联测试；`diag.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: QA / 平台
- **风险**: 诊断包若含路径会泄露用户名/项目名，需脱敏。

### P6-16 · C · 长路径与 Unicode 文件名

- **id**: P6-16
- **path**: `platform/04-system/long-path-unicode`
- **单一职责**: 打开/保存超过 260 字符路径与含 Unicode/空格的文件名。
- **用户可见行为**: 长路径文件可打开；中文/emoji 文件名正确显示与保存。
- **Typora 证据**: 文档未载，`UNVERIFIED`。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `crates/veil/src/platform/windows.rs`（宽字符 FFI）；`path_label` 截断显示；无 `\\?\` 前缀证据。
- **目标**: 至少覆盖 260 字符边界；失败给可见错误。
- **状态**: partial
- **测试夹具**: 待建：长路径/中文/emoji 文件名三例（真机）。
- **视觉规格**: 状态栏文件名截断规则（P1-19）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: `MAX_PATH` 限制是 Windows 专属；不测就不知道边界。

### P6-17 · B · 拖放文件打开

- **id**: P6-17
- **path**: `platform/02-launch/drop-open`
- **单一职责**: 把文件拖到窗口即打开文档（图片则插入）。
- **用户可见行为**: 拖 `.md` 打开；拖图片插入；拖多个文件有明确行为。
- **Typora 证据**: DOC [IMAGES] 拖放图片；文档整体拖放未载，`UNVERIFIED`。来源 `https://support.typoraio.cn/Images/`。
- **Veil 当前**: `crates/veil-ui/src/app/assets.rs`（`DroppedFile`）；README 第 10 条。
- **目标**: 单文件打开；多文件取第一个并提示；脏文档先守卫。
- **状态**: parity
- **测试夹具**: `app_tests/media.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 拖放打开会绕过 CLI 错误提示，失败必须仍可见。

### P6-18 · C · 外部搜索服务

- **id**: P6-18
- **path**: `platform/06-integration/external-search`
- **单一职责**: 对选中文本调用用户配置的外部搜索服务（浏览器搜索）。
- **用户可见行为**: 选中文本右键出现「Search with …」；在系统浏览器打开查询。
- **Typora 证据**: DOC [Add-Search-Service] “Add Search Service”（镜像页存在，正文未抓取，行为按标题保守描述）。来源 `https://support.typoraio.cn/Add-Search-Service/`。
- **Veil 当前**: 未实现（右键菜单无外部搜索项；`view/ctx_menu.rs` 无对应动作）。
- **目标**: 不做；系统浏览器已可复制搜索，避免 URL 模板注入面。
- **状态**: non-goal（待拍板：低价值/安全面）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / 安全
- **风险**: 自定义 URL 模板是注入面；若做必须只允许 `https` 与固定域名白名单。

## 9. P7 性能

> 路由：启动 → 输入 → 滚动 → 资源 → 重块 → 长跑。所有数字必须带机器/构建/样本，历史值不得当验收（基线 §10.2）。指标 ID 定义见 `coverage.md §5`。

### P7-01 · A · 冷启动

- **id**: P7-01
- **path**: `performance/01-startup/cold-start`
- **单一职责**: 从进程启动到窗口可交互的时间。
- **用户可见行为**: 双击 exe 后立即出现窗口，无白屏/黑屏。
- **Typora 证据**: 文档未载性能，`UNVERIFIED`；不以「Electron 慢」作假设。来源 `https://support.typoraio.cn/`。
- **Veil 当前**: 发布门禁有 1 秒冒烟（`README.md:195-205`）；历史 89.0ms 首帧（C 级，`docs/qa/quality-baseline-2026-12-07.md`）。
- **目标**: M1：≤300ms 可交互；门禁 ≤1000ms。
- **状态**: partial（有门禁与历史值；无同机 Typora 对照）
- **测试夹具**: `tools/smoke_launch.ps1`；`bench/run_bench.ps1`。
- **视觉规格**: 无。
- **性能预算**: M1。
- **负责人**: 渲染
- **风险**: 语法正则预热/CJK 字体枚举可能把冷启动推过预算。

### P7-02 · A · 首帧

- **id**: P7-02
- **path**: `performance/01-startup/first-frame`
- **单一职责**: 从窗口创建到第一帧完整呈现的时间。
- **用户可见行为**: 打开文档立刻看到正确排版，不出现半排/跳行。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 只排可视区（`docs/qa/quality-baseline-2026-12-07.md:130`）；历史 89.0ms。
- **目标**: M2：≤100ms；大文档 ≤250ms。
- **状态**: partial
- **测试夹具**: `bench/`；`docs/qa/evidence/assisted-2026-11-27/dpi.jsonl`。
- **视觉规格**: 首帧不得闪现代码字阶/错误主题。
- **性能预算**: M2。
- **负责人**: 渲染
- **风险**: 首帧字体回退会触发二次重排。

### P7-03 · A · 击键延迟

- **id**: P7-03
- **path**: `performance/02-input/keystroke`
- **单一职责**: 一次键入到屏幕更新的延迟。
- **用户可见行为**: 高速输入不卡顿、不丢字、不跳光标。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 历史击键 p99 0.291ms（C 级）；`bench/keystroke_p99.rs`。
- **目标**: M3：p99 ≤1ms；p99.9 ≤4ms。
- **状态**: partial
- **测试夹具**: `bench/keystroke_p99.rs`；`docs/qa/perf-distribution-2026-11-27.md`。
- **视觉规格**: 光标不因重排跳动。
- **性能预算**: M3。
- **负责人**: 渲染 / 内核
- **风险**: 字数统计/块索引若全量重算会直接击穿预算。

### P7-04 · B · 大文档打开

- **id**: P7-04
- **path**: `performance/03-documents/large-open`
- **单一职责**: 打开 1MB/10MB 文档并完成首屏排版。
- **用户可见行为**: 大文档可打开；滚动到底不冻结。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 增量索引 + 视口排版；无 10MB 真机基线（历史样本 10 万字）。
- **目标**: M4：1MB ≤150ms 首屏；10MB ≤1.5s 首屏。
- **状态**: partial
- **测试夹具**: 待建：1MB/10MB 固定语料 + 首屏/全量计时。
- **视觉规格**: 无。
- **性能预算**: M4。
- **负责人**: 渲染
- **风险**: 无上限文档会被当成 DoS 面（基线 §3.11）。

### P7-05 · B · 滚动帧率

- **id**: P7-05
- **path**: `performance/04-render/scroll-frame`
- **单一职责**: 连续滚动时的帧时间。
- **用户可见行为**: 长文滚动顺滑；图片/表格/图表不撕裂。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 历史混合媒体滚动 p95 2.441ms（C 级）；`softbuffer` 全窗重绘，无 damage rect（基线 §3.10）。
- **目标**: M5：p95 ≤16.7ms；4K 下 ≤16.7ms。
- **状态**: partial
- **测试夹具**: `docs/qa/quality-baseline-2026-12-07.md:73`（ignored 性能探针）。
- **视觉规格**: 无。
- **性能预算**: M5。
- **负责人**: 渲染
- **风险**: 4K/120Hz 下整窗写入带宽是结构性风险（基线风险 3）。

### P7-06 · B · 内存占用

- **id**: P7-06
- **path**: `performance/05-resources/memory`
- **单一职责**: 空载与长文编辑的常驻内存。
- **用户可见行为**: 不因长文/图片/图表持续增长；切文档可回收。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 历史 RSS 66.3MB（C 级）；图片 200MiB LRU；Mermaid 64MiB 预算（`SECURITY.md:69`、`PRIVACY.md:45`）。
- **目标**: M6：空载 ≤80MB；10 万字 ≤120MB；1h 增长 ≤10%。
- **状态**: partial
- **测试夹具**: 待建：长跑 RSS 曲线 + 图片/图表压力。
- **视觉规格**: 无。
- **性能预算**: M6。
- **负责人**: 渲染
- **风险**: 图片 LRU 上限是单会话，跨文档是否释放未验证。

### P7-07 · A · 二进制体积

- **id**: P7-07
- **path**: `performance/05-resources/binary-size`
- **单一职责**: 发布 exe 的体积上限。
- **用户可见行为**: 单文件下载/拷贝快，无安装依赖。
- **Typora 证据**: 安装体积未核实（未下载），`UNVERIFIED`。
- **Veil 当前**: README 记录 14,280,192B；质量基线记录 14,260,224B（不一致，基线 §2.6）。发布门禁有体积检查（`.github/workflows/release.yml` artifact boundary）。
- **目标**: M7：≤14MiB（当前门禁）；任何放宽需产品拍板。
- **状态**: parity（Veil 侧有门禁；Typora 无对照）
- **测试夹具**: `.github/workflows/release.yml` artifact boundary；`README.md:223`。
- **视觉规格**: 无。
- **性能预算**: M7。
- **负责人**: 安全 / 发布
- **风险**: 内置 CJK 字体会直接击穿 M7（D3）。

### P7-08 · B · 重块渲染（代码/表格/图表）

- **id**: P7-08
- **path**: `performance/04-render/heavy-blocks`
- **单一职责**: 大代码块、大表格、Mermaid 的布局/重绘时间。
- **用户可见行为**: 编辑大块附近不卡顿；图表 debounce 后刷新。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: syntect 逐行缓存；Mermaid 同源缓存 80.1→8.4ms（C 级）；表格布局策略。
- **目标**: M8：单块重排 p95 ≤16.7ms；Mermaid 缓存命中 ≤10ms。
- **状态**: partial
- **测试夹具**: `docs/qa/quality-baseline-2026-12-07.md:74`；`veil-mermaid-offline/src/tests/`。
- **视觉规格**: 无。
- **性能预算**: M8。
- **负责人**: 渲染
- **风险**: 大表格列宽求解可能退化为 O(n²)。

### P7-09 · B · 导出耗时（HTML/PDF）

- **id**: P7-09
- **path**: `performance/06-io/export-time`
- **单一职责**: 导出 HTML/PDF 的端到端时间。
- **用户可见行为**: 万字文档导出在数秒内完成并显示进度。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 无公开导出耗时基线；PDF 字体子集化是主要成本。
- **目标**: M9：1 万字 PDF ≤2s；HTML ≤500ms。
- **状态**: partial（未测）
- **测试夹具**: 待建：1 万/10 万字固定文档 × HTML/PDF 计时。
- **视觉规格**: 无。
- **性能预算**: M9。
- **负责人**: 平台
- **风险**: 字体子集化在缺字体机器上会走回退链，时间不可预测。

### P7-10 · C · 长会话与多窗口资源

- **id**: P7-10
- **path**: `performance/07-long-run/multi-window`
- **单一职责**: 多窗口/长时间编辑下的 CPU/内存稳定。
- **用户可见行为**: 三窗口并行不互相拖慢；空闲不占 CPU。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: 每窗口独立进程（IPC 新窗口）；空转无定时器（README 第 22/23 条）。
- **目标**: M10：空闲 CPU ≈0；三窗口 RSS ≤3×单窗 +20%。
- **状态**: partial（未测）
- **测试夹具**: 待建：三窗口 1h 采样。
- **视觉规格**: 无。
- **性能预算**: M10。
- **负责人**: 渲染 / 平台
- **风险**: 每窗口独立进程意味着字体/语法表重复占用。

### P7-11 · B · 4K/高刷与全窗重绘

- **id**: P7-11
- **path**: `performance/04-render/hidpi-4k`
- **单一职责**: 4K/高刷新率/大窗口下的帧时间与功耗。
- **用户可见行为**: 4K 全屏滚动不掉帧；风扇不狂转。
- **Typora 证据**: `UNVERIFIED`。
- **Veil 当前**: `softbuffer` 整窗软件缓冲；无 damage rect（基线 §3.10）；现有证据最高 200% DPI / 1826×1335。
- **目标**: M11：4K 单帧 ≤16.7ms；空闲不重绘。
- **状态**: partial
- **测试夹具**: 待建：3840×2160 × 60/120Hz 真机帧时间。
- **视觉规格**: 无。
- **性能预算**: M11。
- **负责人**: 渲染
- **风险**: 不引入 damage rect 就无法证明 4K 高刷可发布。

## 10. P8 信任与恢复

> 路由：保存 → 恢复 → 冲突 → 安全边界。验收标准是「最坏情况下用户丢多少」，不是「有没有功能」。

### P8-01 · A · 自动保存

- **id**: P8-01
- **path**: `trust/01-persistence/autosave`
- **单一职责**: 在用户停止输入后自动把脏缓冲写入磁盘。
- **用户可见行为**: 停止输入约 2 秒后状态栏显示已保存；无「保存中」闪烁。
- **Typora 证据**: DOC [AUTOSAVE] “documents will be saved every 5 minutes… autoSaveTimer”。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: `crates/veil-ui/src/autosave.rs:1-20`（空闲 2s、四条件）；`document/doc_state/autosave.rs`。
- **目标**: 保持 2s 空闲落盘；不在 IME 组合期/冲突挂起时写。
- **状态**: parity
- **测试夹具**: `crates/veil-ui/src/autosave.rs` 内联测试；`app_tests/persist.rs`。
- **视觉规格**: 状态栏保存态（P1-19）。
- **性能预算**: 击键 M3；写盘不得阻塞 UI。
- **负责人**: 内核
- **风险**: 2s 比 Typora 的 5min 激进，网络盘上可能造成写放大。

### P8-02 · A · 未保存草稿恢复

- **id**: P8-02
- **path**: `trust/02-recovery/unsaved-drafts`
- **单一职责**: 崩溃/退出未保存时保留最后一份草稿并可恢复。
- **用户可见行为**: 重启后提示恢复；草稿含路径/BOM/内容；拒绝损坏文件。
- **Typora 证据**: DOC [AUTOSAVE] “Recover Unsaved Drafts… {date}-{filename}.md”；DOC [VC]。来源 `https://support.typoraio.cn/Auto-Save/`、`.../Version-Control/`。
- **Veil 当前**: `crates/veil-ui/src/document/recovery.rs:1-60`（单槽恢复文件、校验和、v1 兼容）。
- **目标**: 崩溃丢失窗口 ≤2s；坏文件不猜。
- **状态**: parity
- **测试夹具**: `document/recovery.rs` 内联测试（截断/校验/路径）。
- **视觉规格**: 恢复提示沿用错误/信息框（P5-23）。
- **性能预算**: 恢复文件写入不得阻塞击键。
- **负责人**: 内核
- **风险**: 单槽恢复只保最后一个未保存状态，多文档时可能互相覆盖。

### P8-03 · A · 崩溃恢复

- **id**: P8-03
- **path**: `trust/02-recovery/crash-restore`
- **单一职责**: 进程异常终止后，下次启动识别并恢复未保存内容。
- **用户可见行为**: 崩溃后重启出现恢复入口；恢复后可继续编辑并另存。
- **Typora 证据**: DOC [AUTOSAVE] “if Typora exits or crashed without saving… Recover Unsaved Drafts”。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: `crates/veil-ui/src/document/recovery.rs`；启动决议见 `document/doc_state/open.rs`；崩溃报告 `diag.rs`。
- **目标**: 恢复优先于会话恢复；恢复后不自动覆盖磁盘。
- **状态**: parity
- **测试夹具**: `app_tests/io.rs`；`recovery.rs` 内联测试。
- **视觉规格**: 恢复提示必须可键盘操作。
- **性能预算**: 冷启动 M1（恢复检查不得超 50ms）。
- **负责人**: 内核 / QA
- **风险**: 恢复文件与自动保存同一目录时需防止递归恢复。

### P8-04 · A · 外部修改检测

- **id**: P8-04
- **path**: `trust/03-conflict/external-change`
- **单一职责**: 检测磁盘文件被其他程序修改/替换/删除，并提示用户。
- **用户可见行为**: 外部保存后状态栏出现「文件已变更」；不静默覆盖。
- **Typora 证据**: 文档未明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: `crates/veil/src/platform/watch.rs:1-20`；`ExternalState::{Changed,BackedUp,Missing}`。
- **目标**: 原子替换与删除都能识别；提示带下一步。
- **状态**: parity
- **测试夹具**: `app_tests/io.rs`；`watch.rs` 内联测试。
- **视觉规格**: 状态栏优先级（P1-19）。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 网络盘事件丢失会导致「以为已同步」。

### P8-05 · A · 冲突备份与三选一

- **id**: P8-05
- **path**: `trust/03-conflict/conflict-backup`
- **单一职责**: 覆盖前归档旧版本，并在冲突时让用户选择保留哪份。
- **用户可见行为**: 覆盖前生成备份；冲突时可选「保留磁盘/保留内存/另存」。
- **Typora 证据**: 文档未明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Version-Control/`。
- **Veil 当前**: README 第 4/31 条；`document/doc_state`（冲突挂起）；`autosave.rs:5-6`（冲突写副本并挂起）。
- **目标**: 永远不静默丢一份内容。
- **状态**: parity
- **测试夹具**: `app_tests/persist.rs`；`autosave.rs` 内联测试。
- **视觉规格**: 冲突对话框按 `visual-contract.md §6.4`。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: 三选一文案若含糊，用户会在压力下选错。

### P8-06 · A · 原子写入

- **id**: P8-06
- **path**: `trust/01-persistence/atomic-write`
- **单一职责**: 保存通过临时文件+rename 完成，避免半写文件。
- **用户可见行为**: 断电/崩溃后原文件仍是完整旧版或完整新版。
- **Typora 证据**: 未明文，`UNVERIFIED`。来源 `https://support.typoraio.cn/Auto-Save/`。
- **Veil 当前**: 保存路径临时文件+rename；`document/doc_state/autosave.rs`。
- **目标**: 同盘 rename；跨盘降级为「先写后删」并提示。
- **状态**: parity
- **测试夹具**: `app_tests/io.rs`；`recovery.rs` 校验和测试。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 内核
- **风险**: Windows 上 rename 目标存在时语义不同，需 `ReplaceFile`/先删。

### P8-07 · A · 隐私（无遥测/本地优先）

- **id**: P8-07
- **path**: `trust/04-security/privacy`
- **单一职责**: 不收集遥测、不后台联网、不要求账号。
- **用户可见行为**: 无登录；无网络请求；隐私政策可读。
- **Typora 证据**: DOC [LICENSE]/[Privacy-Policy] 商业激活与隐私页；具体遥测 `UNVERIFIED`。来源 `https://support.typoraio.cn/Privacy-Policy/`。
- **Veil 当前**: `PRIVACY.md:1-96`；README 第 24 条；无 tokio/后台任务。
- **目标**: 保持零遥测；远程图片显式 opt-in。
- **状态**: parity
- **测试夹具**: 待建：进程网络请求抓包（真机）。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 安全
- **风险**: 「无网络」承诺需要真机抓包证据，当前只有代码静态证据。

### P8-08 · B · 远程图片网络控制

- **id**: P8-08
- **path**: `trust/04-security/remote-images`
- **单一职责**: 默认禁止远程图片；开启后按严格策略抓取。
- **用户可见行为**: 默认不联网；开启后远程图加载；失败显示 alt 与一次性提示。
- **Typora 证据**: DOC [IMAGES] 远程图片显示（默认行为未明），`UNVERIFIED`。来源 `https://support.typoraio.cn/Images/`。
- **Veil 当前**: `theme/config.rs:288-289`（`allow_remote_images`）；`crates/veil/src/platform/http.rs:523-525`（NO_PROXY、私网拒绝）；`PRIVACY.md:45`。
- **目标**: 默认关；无 Cookie/Referer；10s 超时；20MiB 上限。
- **状态**: parity
- **测试夹具**: `http.rs` 内联测试；`app_tests/media.rs`。
- **视觉规格**: 失败占位（P3-35）。
- **性能预算**: 无。
- **负责人**: 安全 / 平台
- **风险**: peer 校验在响应后（基线 §3.11），SSRF 仍有窗口。

### P8-09 · A · 安全渲染与链接协议

- **id**: P8-09
- **path**: `trust/04-security/sanitize-links`
- **单一职责**: 净化 HTML、限制可执行内容、只打开白名单协议。
- **用户可见行为**: `<script>` 不执行；`file://`/`javascript:` 链接被拒绝并提示。
- **Typora 证据**: DOC [HTML] “Typora does not show a preview for invisible tags… only shows their raw source”。来源 `https://support.typoraio.cn/HTML/`。
- **Veil 当前**: `crates/veil-core/src/html/sanitize.rs:163`；`link_safety.rs:19-83`；README 第 15 条。
- **目标**: 白名单最小化；未知标签按字面显示。
- **状态**: parity
- **测试夹具**: `veil-core/src/html` 内联测试；`link_safety.rs` 内联测试。
- **视觉规格**: HTML 字面显示沿用代码字阶。
- **性能预算**: 无。
- **负责人**: 安全
- **风险**: 白名单扩张必须同步净化与导出两条路径。

### P8-10 · B · 执行隔离（数学/Mermaid）

- **id**: P8-10
- **path**: `trust/04-security/execution-isolation`
- **单一职责**: 公式/图表渲染不执行任意脚本、不访问网络。
- **用户可见行为**: Mermaid 源码不出机器；恶意图表不弹窗/不联网。
- **Typora 证据**: DOC [DIAGRAM]/[MATH] 由 Typora 渲染，隔离细节 `UNVERIFIED`。来源 `https://support.typoraio.cn/Draw-Diagrams-With-Markdown/`、`.../Math/`。
- **Veil 当前**: `crates/veil-mermaid-offline/src/engine.rs`（QuickJS 进程内）；`math.rs`（latex-rust 纯 Rust）。
- **目标**: 无网络 API、无文件 API 暴露给图表脚本。
- **状态**: parity
- **测试夹具**: `veil-mermaid-offline/src/tests/`；`docs/qa/mermaid-dark-2026-11-27.md`。
- **视觉规格**: 图表主题 P4-17。
- **性能预算**: M8。
- **负责人**: 安全 / 渲染
- **风险**: QuickJS 是 C 依赖，沙箱边界依赖 rquickjs 配置。

### P8-11 · B · 数据目录与清理

- **id**: P8-11
- **path**: `trust/05-data/data-dir`
- **单一职责**: 定义配置/会话/恢复/崩溃日志/版本历史的目录，并支持清理。
- **用户可见行为**: 设置里可查看数据目录；版本历史可清空；卸载可清理。
- **Typora 证据**: DOC [THEMES] 主题文件夹；DOC [SPELL] `{typora-user-folder}\dictionaries`。来源 `https://support.typoraio.cn/About-Themes/`。
- **Veil 当前**: `crates/veil-ui/src/theme/config.rs:499-583`（`config_path`/`data_dir`）；历史面板可清空（P8 相关）。
- **目标**: 单一 `data_dir`；文档旁不产生隐藏文件（除 `.assets/`）。
- **状态**: parity
- **测试夹具**: `config.rs` 内联测试；`app_tests/persist.rs`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 平台
- **风险**: 版本历史/恢复文件是明文，清理入口必须显眼。

## 11. P9 分发与安装

> 路由：安装 → 卸载 → 身份/信任 → 平台覆盖。验收只看「陌生机器能否安全装上并信任」。

### P9-01 · A · Windows 安装包

- **id**: P9-01
- **path**: `distribution/01-install/windows-installer`
- **单一职责**: 提供可执行的 Windows 安装包并正确放置 exe/快捷方式。
- **用户可见行为**: 双击 setup 完成安装；开始菜单/桌面快捷方式可选。
- **Typora 证据**: DOC [WIN] “Install without Administer Privilege… Advanced Install”。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `installer/veil.iss:1-70`；`.github/workflows/release.yml` 构建 Inno Setup。
- **目标**: 安装包与 exe 同版本、同哈希。
- **状态**: parity
- **测试夹具**: `.github/workflows/release.yml` 资产校验；真机安装 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 发布
- **风险**: 安装包未签名（P9-08）会被 SmartScreen 拦截。

### P9-02 · A · 非管理员安装

- **id**: P9-02
- **path**: `distribution/01-install/per-user`
- **单一职责**: 默认按用户安装，不要求管理员权限。
- **用户可见行为**: 普通用户可安装到 `%LOCALAPPDATA%`，无 UAC。
- **Typora 证据**: DOC [WIN] “Install without Administer Privilege”。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `installer/veil.iss:27-29`（`PrivilegesRequired=lowest`、`{localappdata}\Programs\Veil`）。
- **目标**: 保持 per-user；不写 HKLM。
- **状态**: parity
- **测试夹具**: 真机安装 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 发布
- **风险**: 多用户机器上每个用户各装一份，文件关联也按用户隔离。

### P9-03 · A · 卸载与残留清理

- **id**: P9-03
- **path**: `distribution/02-uninstall/uninstall`
- **单一职责**: 卸载程序、快捷方式与文件关联，不删除用户文档。
- **用户可见行为**: 卸载后 exe/快捷方式/关联消失；用户 `.md` 不受影响。
- **Typora 证据**: 文档未单列卸载，`UNVERIFIED`。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: `installer/veil.iss:57-58`（卸载前 `/unregister`）。
- **目标**: 只删自己创建的内容；数据目录可选保留/删除。
- **状态**: parity
- **测试夹具**: 真机卸载 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 发布
- **风险**: 卸载若误删用户版本历史/恢复文件，会造成二次数据丢失。

### P9-04 · B · 更新日志

- **id**: P9-04
- **path**: `distribution/03-identity/changelog`
- **单一职责**: 每个版本提供可读变更记录。
- **用户可见行为**: 仓库/发布页有 CHANGELOG；版本号与 tag 一致。
- **Typora 证据**: 官方站点有 news/更新页，具体 `UNVERIFIED`。来源 `https://support.typoraio.cn/news/`。
- **Veil 当前**: `CHANGELOG.md:1-488`（20 版）；发布流水线校验 tag=version（`.github/workflows/release.yml:28-42`）。
- **目标**: 变更记录区分「新增/修复/已知限制」。
- **状态**: parity
- **测试夹具**: `.github/workflows/release.yml` 版本身份检查。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档
- **风险**: 40 天 20 版的节奏会让变更记录失去可读性。

### P9-05 · B · 关于与版本显示

- **id**: P9-05
- **path**: `distribution/03-identity/about`
- **单一职责**: 在应用内显示版本、许可与构建信息。
- **用户可见行为**: Help → About 显示版本/许可摘要。
- **Typora 证据**: DOC [My-License]/[ACTIVATE] 许可证面板。来源 `https://support.typoraio.cn/My-License/`。
- **Veil 当前**: `crates/veil-ui/src/interaction_menu/dispatch.rs:216`（`show_about_modal`）；菜单 `chrome/mod.rs:271-275`。
- **目标**: 显示 version + commit（可用时）+ 许可。
- **状态**: parity
- **测试夹具**: `app_tests/chrome_ui.rs`。
- **视觉规格**: 模态沿用 `visual-contract.md §6.4`。
- **性能预算**: 无。
- **负责人**: 发布
- **风险**: 版本号若与 tag 漂移，问题报告无法定位。

### P9-06 · A · 商业许可与激活

- **id**: P9-06
- **path**: `distribution/04-licensing/license-activation`
- **单一职责**: 试用/购买/激活/设备数管理。
- **用户可见行为**: 未激活有试用限制；可输入许可证；可管理设备。
- **Typora 证据**: DOC [LICENSE] 商业许可；DOC [ACTIVATE] 激活/许可证管理。来源 `https://support.typoraio.cn/purchase/`、`.../activation/`。
- **Veil 当前**: MIT，无激活/账号（`LICENSE`）。**不做**。
- **目标**: 保持 MIT；不引入激活服务器。
- **状态**: non-goal（已决：产品形态不同）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 不构成功能缺口，但会让「商业级信任」比较处于不同维度。

### P9-07 · B · 系统要求

- **id**: P9-07
- **path**: `distribution/05-platform/system-requirements`
- **单一职责**: 明确支持的 OS/架构/运行时要求。
- **用户可见行为**: 安装前可确认系统是否受支持。
- **Typora 证据**: DOC [SYSTEM] 系统要求；DOC [WIN]/[Typora-on-macOS]/[Typora-on-Linux]。来源 `https://support.typoraio.cn/System-Requirements/`。
- **Veil 当前**: Win11 23H2+ x64（`README.md:167`）；macOS/Linux 未实现。
- **目标**: 首发只承诺 Win11 x64；Win10「可用但不验收」。
- **状态**: partial
- **测试夹具**: 真机矩阵 `docs/qa/evidence/assisted-2026-11-27/`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品 / QA
- **风险**: 平台覆盖是 Typora 的结构性优势（基线 §4.8 #25）。

### P9-08 · A · 代码签名与 SmartScreen

- **id**: P9-08
- **path**: `distribution/06-trust/code-signing`
- **单一职责**: 用受信任证书签名 exe/安装包，并通过 SmartScreen/时间戳校验。
- **用户可见行为**: 属性页显示可信发布者；首次运行不被 SmartScreen 拦截。
- **Typora 证据**: 商业发行签名，`UNVERIFIED`（未下载安装包）。来源 `https://support.typoraio.cn/`。
- **Veil 当前**: 全部 UNSIGNED（`README.md:38,351`；`.github/workflows/release.yml:126-143` 未配置则打印 UNSIGNED）。
- **目标**: P2 前完成 OV/EV 签名 + RFC3161 时间戳 + 跨机验证。
- **状态**: missing
- **测试夹具**: `.github/workflows/release.yml:144-172`（签名/verify 分支，未启用）；真机 SmartScreen `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 安全 / 发布
- **风险**: **发布硬阻塞**（基线风险 1）；未签名不满足「顶级商业产品标准」。

### P9-09 · B · 安装体积

- **id**: P9-09
- **path**: `distribution/07-size/install-size`
- **单一职责**: 控制安装包与安装目录体积。
- **用户可见行为**: 下载/安装快；磁盘占用可预期。
- **Typora 证据**: 安装体积未核实，`UNVERIFIED`。
- **Veil 当前**: exe ≈14.26MB；安装目录另计（基线 §2.6 口径不一致）。
- **目标**: 安装包 ≤20MB；对外数字与 SHA-256 绑定。
- **状态**: partial
- **测试夹具**: `.github/workflows/release.yml` 资产大小；`README.md:223`。
- **视觉规格**: 无。
- **性能预算**: M7。
- **负责人**: 发布
- **风险**: 体积数字三处不一致（基线 §2.6 #2），对外不可审计。

### P9-10 · C · 静默安装与企业部署

- **id**: P9-10
- **path**: `distribution/01-install/silent-enterprise`
- **单一职责**: 支持静默安装/卸载参数，便于批量部署。
- **用户可见行为**: `setup.exe /SILENT` 完成安装；可配置安装目录。
- **Typora 证据**: DOC [WIN] “Advanced Install”；静默参数 `UNVERIFIED`。来源 `https://support.typoraio.cn/Typora-on-Windows/`。
- **Veil 当前**: Inno Setup 默认支持 `/SILENT`（`installer/veil.iss`）；无企业策略文档。
- **目标**: 保持 Inno 默认参数；不额外做 MSI。
- **状态**: partial
- **测试夹具**: 真机静默安装 `NOT RUN`。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 发布
- **风险**: 企业环境更看重签名与策略，静默安装不是瓶颈。

### P9-11 · B · Linux 包（deb/rpm）

- **id**: P9-11
- **path**: `distribution/05-platform/linux-packages`
- **单一职责**: 提供 deb/rpm 包与仓库安装路径。
- **用户可见行为**: `apt install`/`dnf install` 可用。
- **Typora 证据**: DOC [SHELL] Linux 段；DOC `Typora-on-Linux`（未抓取正文，链接存在）。来源 `https://support.typoraio.cn/Typora-on-Linux/`。
- **Veil 当前**: 未实现（Win x64 only；`README.md:167`；平台 seam 见 ADR-004）。
- **目标**: P3 阶段立项；先完成 seam 实现，再打包。
- **状态**: missing
- **测试夹具**: 待建：`core-portability.yml` 仅 `veil-core`；完整 Linux 构建未验证。
- **视觉规格**: 与 Win 同一视觉契约。
- **性能预算**: 无。
- **负责人**: 平台 / 发布
- **风险**: chrome/FFI/打印/DPI/字体全要重写（基线风险 4）。

### P9-12 · C · macOS 分发

- **id**: P9-12
- **path**: `distribution/05-platform/macos-package`
- **单一职责**: 提供 macOS 安装包/公证。
- **用户可见行为**: dmg 安装；Gatekeeper 通过。
- **Typora 证据**: DOC `Typora-on-macOS`（未抓取正文）。来源 `https://support.typoraio.cn/Typora-on-macOS/`。
- **Veil 当前**: 未实现。
- **目标**: P4 之前不立项（用户路线）。
- **状态**: non-goal（已决：P3 前不考虑）
- **测试夹具**: 无。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 软件渲染在 Retina 的功耗未知（基线 §6.4）。

## 12. P10 文档与引导

> 路由：帮助入口 → 参考 → 排障 → 反馈。只评估「用户能否自助」，不评估文档文采。

### P10-01 · B · 帮助菜单与在线文档

- **id**: P10-01
- **path**: `docs/01-help/help-menu`
- **单一职责**: 从应用内打开帮助/在线文档。
- **用户可见行为**: Help 菜单有「帮助/文档」入口，打开浏览器对应页。
- **Typora 证据**: DOC [QUICK] Quick Start；文档站本身即帮助中心。来源 `https://support.typoraio.cn/Quick-Start/`。
- **Veil 当前**: 未实现（Help 菜单仅 About/CheckUpdate/Diagnostics；`chrome/mod.rs:271-283`）。
- **目标**: 增加一个指向仓库 `docs/` 的入口，不内置完整文档。
- **状态**: missing
- **测试夹具**: 待建：菜单项存在且 URL 可达（不联网测试只校验字符串）。
- **视觉规格**: 菜单项沿用 P1-18。
- **性能预算**: 无。
- **负责人**: 文档
- **风险**: 链接到 GitHub 会把离线用户挡在门外；需同时提供本地 `docs/`。

### P10-02 · B · Markdown 参考

- **id**: P10-02
- **path**: `docs/02-reference/markdown-reference`
- **单一职责**: 提供内置或可访问的 Markdown 语法参考。
- **用户可见行为**: Help → Markdown Reference 打开语法表。
- **Typora 证据**: DOC [MDREF] “Markdown Reference” 全页。来源 `https://support.typora.cn/Markdown-Reference/`（镜像 `/Markdown-Reference/`）。
- **Veil 当前**: 未实现（无内置参考页）。
- **目标**: 不做内置长文；在 `docs/` 提供一份与解析器一致的语法表并链接。
- **状态**: missing
- **测试夹具**: 待建：语法表每条对应一个解析测试 ID。
- **视觉规格**: 文档页不进入应用 UI。
- **性能预算**: 无。
- **负责人**: 文档 / 内核
- **风险**: 参考与解析器漂移会制造「文档说支持、实际不支持」。

### P10-03 · C · 快捷键速查

- **id**: P10-03
- **path**: `docs/02-reference/shortcut-sheet`
- **单一职责**: 提供可检索的全部快捷键表。
- **用户可见行为**: 一页列出菜单命令与键位；可打印。
- **Typora 证据**: DOC [SHORTCUT] “Summary… Frequently Used Shortcut Keys”。来源 `https://support.typoraio.cn/Shortcut-Keys/`。
- **Veil 当前**: 菜单右侧显示键位，但无汇总页。
- **目标**: 由菜单表生成速查表，禁止手写第二份。
- **状态**: missing
- **测试夹具**: 待建：生成表与 `chrome::MENUS` 键位一一对应。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档
- **风险**: 手写速查表必然漂移。

### P10-04 · C · 设置与主题说明

- **id**: P10-04
- **path**: `docs/02-reference/settings-theme-docs`
- **单一职责**: 解释每个设置项与主题能力/限制。
- **用户可见行为**: 文档列出 13 项设置含义、默认值、重启要求。
- **Typora 证据**: DOC [PREF] 高级设置；DOC [CSS]/[THEMES] 主题文档。来源 `https://support.typoraio.cn/Advance-Config/`。
- **Veil 当前**: README 有设置说明（`README.md:259-283`），无独立文档。
- **目标**: 设置项变更时同 PR 更新说明。
- **状态**: missing
- **测试夹具**: 待建：设置字段清单与文档表一致性检查。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档 / 产品
- **风险**: 文档漂移已是历史问题（基线 §3.12 #1/#2）。

### P10-05 · B · 更新日志/What's New

- **id**: P10-05
- **path**: `docs/03-release/whats-new`
- **单一职责**: 让用户看到本版新增/修复/已知限制。
- **用户可见行为**: 更新后可见 What's New；发布页有变更摘要。
- **Typora 证据**: DOC [news] 更新页。来源 `https://support.typoraio.cn/news/`。
- **Veil 当前**: `CHANGELOG.md` 存在；应用内无 What's New。
- **目标**: 应用内只显示「本版 3 条」，详细留 CHANGELOG。
- **状态**: partial
- **测试夹具**: 待建：版本号 → 摘要条目。
- **视觉规格**: 模态沿用 `visual-contract.md §6.4`。
- **性能预算**: 无。
- **负责人**: 文档
- **风险**: 版本节奏快时，摘要会退化为变更流水账。

### P10-06 · B · 故障排查

- **id**: P10-06
- **path**: `docs/03-release/troubleshooting`
- **单一职责**: 对常见失败（字体缺失/打印失败/文件锁/导出失败）给出自助步骤。
- **用户可见行为**: 错误文案带「下一步」；文档有排障页。
- **Typora 证据**: DOC [Troubleshooting]（镜像 404，页面存在但本轮未取得正文，`UNVERIFIED`）；DOC [Get-Logs]。来源 `https://support.typoraio.cn/Get-Logs/`。
- **Veil 当前**: 错误文案可操作（README 第 21 条）；无排障文档。
- **目标**: 每个 P0 错误码对应一条排障条目。
- **状态**: partial
- **测试夹具**: 待建：错误码 → 文档锚点。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档 / QA
- **风险**: 错误码不稳定会让文档锚点失效。

### P10-07 · C · 反馈与问题报告

- **id**: P10-07
- **path**: `docs/04-feedback/report-issue`
- **单一职责**: 从应用内打开问题报告入口，并附带诊断信息。
- **用户可见行为**: Help → Report Issue 打开仓库 issue 页；可附诊断包。
- **Typora 证据**: DOC [Report-Bugs]（链接存在，正文未抓取）。来源 `https://support.typoraio.cn/Report-Bugs/`。
- **Veil 当前**: 未实现（无反馈入口；诊断导出已有 P6-15）。
- **目标**: 只做「打开 issue 页 + 复制诊断路径」，不上传。
- **状态**: missing
- **测试夹具**: 待建：菜单项与 URL 字符串。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档
- **风险**: 自动上传诊断会破坏隐私承诺，禁止。

### P10-08 · C · 隐私政策与许可入口

- **id**: P10-08
- **path**: `docs/05-legal/privacy-license-entry`
- **单一职责**: 在应用内可达隐私政策与许可文本。
- **用户可见行为**: About 里有 Privacy/License 链接或本地页。
- **Typora 证据**: DOC [LICENSE]/[Privacy-Policy]。来源 `https://support.typoraio.cn/Privacy-Policy/`。
- **Veil 当前**: `LICENSE`、`PRIVACY.md` 在仓库；About 模态是否链接未验证（`dispatch.rs:216`）。
- **目标**: About 内提供本地文本入口，不联网。
- **状态**: partial
- **测试夹具**: 待建：About 模态链接存在性。
- **视觉规格**: 无。
- **性能预算**: 无。
- **负责人**: 文档 / 安全
- **风险**: 离线用户打不开在线政策，需本地副本。

### P10-09 · C · 无障碍

- **id**: P10-09
- **path**: `docs/06-scope/accessibility`
- **单一职责**: 屏幕阅读器/高对比/键盘可达等无障碍能力。
- **用户可见行为**: 读屏可朗读正文与控件。
- **Typora 证据**: 未核实，`UNVERIFIED`。来源 `https://support.typoraio.cn/`。
- **Veil 当前**: 明确不支持（`README.md:159-163`；用户决策）。
- **目标**: 不做；不引入 UIA/AccessKit。
- **状态**: non-goal（已决，用户约束）
- **测试夹具**: 无。
- **视觉规格**: 高对比度主题（P4-20）不属于无障碍承诺。
- **性能预算**: 无。
- **负责人**: 产品
- **风险**: 不能把「高对比度主题」宣传成无障碍支持。

## 13. D differentiators（Veil 要赢的点）

> 规则：**不混入 parity**。每个 D 叶必须对应 `coverage.md §5` 的 Metric Contract 指标（M1–M20）或 `visual-contract.md` 的数值节；没有指标就不算 differentiator，只是口号。
> 状态统一为 `differentiator`（不参与 parity 计数）。

### D-01 · 源码真值 + 往返字节一致

- **id**: D-01
- **path**: `differentiators/01-truth/source-of-truth`
- **单一职责**: 编辑、渲染、导出共享同一份 Markdown 文本，任何视图操作都不改写字节。
- **用户可见行为**: 打开再保存，未编辑的文档字节不变；切换源码/渲染/打印不产生脏标记。
- **Typora 证据**: DOC [MDREF] 光标进入展开源码，但 Typora 是 WebView 双模型实现，源码一致性未公开承诺；`UNVERIFIED`。来源 `https://support.typoraio.cn/Markdown-Reference/`。
- **Veil 当前**: `README.md:92`；`crates/veil-core/src/session.rs`（rope 唯一真值）；`docs/qa/` 历史 100% 往返（C 级）。
- **目标**: M12：往返字节一致率 100%（含 CRLF/BOM）。
- **状态**: differentiator
- **测试夹具**: `app_tests/io.rs`；`docio.rs` 行尾/BOM 测试。
- **视觉规格**: 无。
- **性能预算**: M12。
- **负责人**: 内核
- **风险**: 任何「渲染期规范化」都会破坏本项，必须作为发布否决项。

### D-02 · 单文件 exe / 无 WebView / 零运行时

- **id**: D-02
- **path**: `differentiators/02-distribution/single-binary`
- **单一职责**: 一个 exe 完成全部功能，不依赖 Electron/WebView/独立运行时。
- **用户可见行为**: 拷贝 exe 即用；任务管理器只有一个进程（多窗口除外）；无安装依赖。
- **Typora 证据**: Typora 基于 WebView/CodeMirror（DOC 提到 DevTools/`#typora-source .CodeMirror-lines`），来源 `https://support.typoraio.cn/About-Themes/`、`.../Width-of-Writing-Area/`。
- **Veil 当前**: `README.md:17-21`；`Cargo.toml` release profile；`crates/veil/src/main.rs:1-8`。
- **目标**: M7 体积 ≤14MiB；M1 冷启动 ≤300ms。
- **状态**: differentiator
- **测试夹具**: `.github/workflows/release.yml` artifact boundary；`tools/smoke_launch.ps1`。
- **视觉规格**: 无。
- **性能预算**: M1、M7。
- **负责人**: 产品 / 发布
- **风险**: 自绘 chrome 让一切平台行为自负（基线 §3.8）。

### D-03 · 离线 Mermaid 全类型

- **id**: D-03
- **path**: `differentiators/03-offline/offline-mermaid`
- **单一职责**: 在进程内用内置 mermaid.js 渲染全部图表类型，源码不出机器。
- **用户可见行为**: 断网可用；图表不请求任何 CDN；失败给本地错误。
- **Typora 证据**: DOC [DIAGRAM] 支持 Mermaid；是否联网未载，`UNVERIFIED`。来源 `https://support.typoraio.cn/Draw-Diagrams-With-Markdown/`。
- **Veil 当前**: `crates/veil-mermaid-offline/`（QuickJS + 完整 mermaid.js）；`platform/mermaid_offline.rs:113-130`。
- **目标**: M13：图表渲染网络请求 = 0；M8：缓存命中 ≤10ms。
- **状态**: differentiator
- **测试夹具**: `veil-mermaid-offline/src/tests/`（22 类）；`docs/qa/evidence/mermaid-dark-2026-11-27/`。
- **视觉规格**: 图表对比度纳入 `visual-contract.md §7`。
- **性能预算**: M8、M13。
- **负责人**: 渲染 / 安全
- **风险**: QuickJS 是 C 依赖，代码执行面需持续审计。

### D-04 · 中文排版禁则与断行

- **id**: D-04
- **path**: `differentiators/04-typography/cjk-linebreak`
- **单一职责**: 按 CJK 禁则与 UAX #14 断行，行首/行尾非法标点为零。
- **用户可见行为**: 中文长文换行不出现行首逗号/句号；中英混排不裂词。
- **Typora 证据**: Typora 中文排版依赖主题 CSS（DOC [TYPO]），无禁则承诺；`UNVERIFIED`。
- **Veil 当前**: `crates/veil-ui/src/view/linebreak.rs`；`view/layout/linebreak.rs:1-2,96`。
- **目标**: M14：禁则 golden 集违例 = 0。
- **状态**: differentiator
- **测试夹具**: `view/linebreak.rs` 内联测试；`docs/qa/golden/`。
- **视觉规格**: 禁则不改变字距/行高。
- **性能预算**: M14。
- **负责人**: 渲染 / 视觉
- **风险**: 软换行（P2-26）与禁则共用断行器，任何优化都要双跑。

### D-05 · 原生矢量 PDF + CJK 子集

- **id**: D-05
- **path**: `differentiators/05-export/vector-pdf-cjk`
- **单一职责**: 直接生成可搜索/可复制的矢量 PDF，并对 CJK 字体做子集化。
- **用户可见行为**: PDF 文本可选；中文不缺字；文件不因整字体嵌入而暴涨。
- **Typora 证据**: DOC [EXPORT] PDF 由 WebView/Pandoc 生成；是否矢量/子集 `UNVERIFIED`。
- **Veil 当前**: `crates/veil/src/platform/pdf/font.rs:330-419`；`pdf/mod.rs`；README 第 14 条。
- **目标**: M15：文本可提取率 100%；书签层级正确；字体子集 ≤ 文档字符集。
- **状态**: differentiator
- **测试夹具**: `platform/pdf` 内联测试（23 个）；`pdf_layout_consistency_tests.rs`。
- **视觉规格**: PDF 字阶沿用 `visual-contract.md §3.3`。
- **性能预算**: M9、M15。
- **负责人**: 平台
- **风险**: 字体子集化与 ttf-parser/subsetter 版本强耦合。

### D-06 · 版本历史 + 崩溃恢复 + 冲突备份

- **id**: D-06
- **path**: `differentiators/06-trust/version-history`
- **单一职责**: 覆盖前归档、30 分钟快照、崩溃恢复、冲突副本四件事共同构成可回滚的信任链。
- **用户可见行为**: 版本面板可预览/恢复/删除/清空；恢复是一次撤销；冲突不丢内容。
- **Typora 证据**: DOC [VC] “Typora on Window/Linux does not provide version control feature”；来源 `https://support.typoraio.cn/Version-Control/`。
- **Veil 当前**: `crates/veil-ui/src/document/snapshot.rs:1-20`；`app/state.rs:294-300`（30 分钟）；README 第 31 条。
- **目标**: M16：崩溃最大丢失 ≤2s；恢复成功率 100%；快照恢复单步撤销。
- **状态**: differentiator
- **测试夹具**: `app_tests/persist.rs`；`recovery.rs` 内联测试。
- **视觉规格**: 版本面板沿用 `visual-contract.md §6.4`。
- **性能预算**: M16。
- **负责人**: 内核 / 产品
- **风险**: 明文快照是隐私面，需与 P8-11 清理策略一致。

### D-07 · 数值化视觉契约 + 对比度门禁

- **id**: D-07
- **path**: `differentiators/07-visual/visual-contract`
- **单一职责**: 所有视觉决定数值化、可测试，正文对比度 ≥7:1。
- **用户可见行为**: 三种主题下正文/次要/链接/网格对比度可复算；不出现「拍脑袋颜色」。
- **Typora 证据**: Typora 用 CSS 主题（DOC [THEMES]/[CSS]），无对比度门禁公开；`UNVERIFIED`。
- **Veil 当前**: `docs/design/visual-contract.md:285-335`；`crates/veil-ui/src/color_lint_tests.rs`；`tokens.rs:11-70`。
- **目标**: M17：正文 ≥7:1、次要 ≥4.5、链接 ≥4.5、网格 ≥3、功能边界 ≥3。
- **状态**: differentiator
- **测试夹具**: `color_lint_tests.rs`；`tokens.rs` 对比度测试。
- **视觉规格**: 整份 `visual-contract.md`。
- **性能预算**: M17。
- **负责人**: 视觉
- **风险**: 契约治理会降低改版速度；任何视觉创新必须先改文档。

### D-08 · 命令面板 + 全键盘菜单

- **id**: D-08
- **path**: `differentiators/08-interaction/command-palette`
- **单一职责**: 所有菜单动作可搜索执行，菜单可全键盘操作。
- **用户可见行为**: `Ctrl+Shift+P` 搜索命令；↑↓/Enter/Esc 操作菜单；禁用项给出原因。
- **Typora 证据**: Typora 文档未载命令面板，`UNVERIFIED`（不能反证不存在）。
- **Veil 当前**: `crates/veil-ui/src/view/quick_open.rs`（命令候选来自 `chrome::MENUS`）；`mode.rs` 菜单模式；`chrome/mod.rs:923-953`。
- **目标**: M18：菜单动作在命令面板覆盖率 100%；每个禁用项有原因。
- **状态**: differentiator
- **测试夹具**: `chrome/tests.rs`；`quick_open.rs` 内联测试（命令候选）。
- **视觉规格**: 浮层沿用 `visual-contract.md §6.4`。
- **性能预算**: M18。
- **负责人**: UX
- **风险**: 命令面板与菜单同源是前提，出现第二份动作表即失效。

### D-09 · 零遥测 / 零后台网络 / 远程图默认关

- **id**: D-09
- **path**: `differentiators/09-privacy/zero-telemetry`
- **单一职责**: 无遥测、无更新检查、无后台请求；远程图片默认关闭。
- **用户可见行为**: 断网功能完整（远程图除外）；无账号；无请求。
- **Typora 证据**: DOC [Privacy-Policy]/[LICENSE] 商业产品有激活；遥测细节 `UNVERIFIED`。
- **Veil 当前**: `PRIVACY.md:9-45`；`README.md:126-138`；`theme/config.rs:288`。
- **目标**: M13：后台网络请求 = 0；远程图请求需显式 opt-in。
- **状态**: differentiator
- **测试夹具**: 待建：真机抓包 1h。
- **视觉规格**: 无。
- **性能预算**: M13。
- **负责人**: 安全
- **风险**: 「零网络」需要真机证据，当前仅代码静态证明。

### D-10 · 性能预算（首帧/击键/内存）

- **id**: D-10
- **path**: `differentiators/10-performance/budgets`
- **单一职责**: 把首帧、击键、滚动、内存写成可复跑预算并入门禁。
- **用户可见行为**: 大文档输入跟手；滚动顺滑；内存可预期。
- **Typora 证据**: 文档未载性能，`UNVERIFIED`。
- **Veil 当前**: `bench/`；`docs/qa/quality-baseline-2026-12-07.md`；README 第 195-205 行冒烟门禁。
- **目标**: M1 冷启动 ≤300ms、M2 首帧 ≤100ms、M3 击键 p99 ≤1ms、M5 滚动 p95 ≤16.7ms、M6 RSS ≤80MB。
- **状态**: differentiator
- **测试夹具**: `bench/keystroke_p99.rs`；`perf_mixed_media_scroll`（ignored）。
- **视觉规格**: 无。
- **性能预算**: M1/M2/M3/M5/M6。
- **负责人**: 渲染
- **风险**: 4K/高刷（P7-11）未证明，不能对外宣称全面领先。

### D-11 · 分层边界守卫 + 依赖预算

- **id**: D-11
- **path**: `differentiators/11-engineering/boundary-guard`
- **单一职责**: 用测试强制 crate 分层、core 依赖白名单、单文件行数上限。
- **用户可见行为**: 不直接可见；体现为可维护性与升级安全。
- **Typora 证据**: 闭源，无对照，`UNVERIFIED`。
- **Veil 当前**: `crates/veil-ui/tests/boundary_guard.rs:18-21,95-124`；`veil-core/Cargo.toml:7-14`。
- **目标**: M19：core 依赖 ≤3；GUI/async crate 0；单文件 ≤1500 行；clippy 0 warning。
- **状态**: differentiator
- **测试夹具**: `boundary_guard.rs`；CI `ci.yml`。
- **视觉规格**: 无。
- **性能预算**: M19。
- **负责人**: 内核 / QA
- **风险**: 边界守卫只保证结构，不保证产品价值；不能拿它替代用户指标。

### D-12 · 高对比度主题纳入同一对比度矩阵

- **id**: D-12
- **path**: `differentiators/12-visual/high-contrast`
- **单一职责**: 高对比度主题与浅/深主题共用同一套对比度门禁与令牌。
- **用户可见行为**: 系统高对比度下正文/边框仍可读；切换不破排版。
- **Typora 证据**: Typora 有浅/深主题，无公开高对比度矩阵；`UNVERIFIED`。
- **Veil 当前**: `visual-contract.md:315`；`tokens.rs`；`color_lint_tests.rs`。
- **目标**: M17：三主题全部通过同一对比度阈值。
- **状态**: differentiator
- **测试夹具**: `color_lint_tests.rs`；`docs/qa/evidence/assisted-2026-11-27/` 高对比度截图。
- **视觉规格**: `visual-contract.md §7`。
- **性能预算**: M17。
- **负责人**: 视觉
- **风险**: 高对比度不是无障碍功能（P10-09），不能混为一谈。

## 14. 附录 A：Typora 文档 slug → 叶子映射（显式枚举，可复算）

> 来源：镜像首页 `https://support.typoraio.cn/`，抓取日 2026-12-18。
> 首页去重后共 **123** 条站内链接，其中文档 slug **80** 条；其余 43 条按 A.2 剔除。本表逐条枚举这 80 个 slug：一个 slug 一行，叶子 id 全部写出，不使用「P1-11…P1-17」这类区间省略，也不使用「A / B」合并名。
> 「依据」列：`引` = 至少一个叶子的 `Typora 证据` 行点名了该页（URL 或注册表代号）；`引+义` = 既有引用、也按页面语义补挂；`义` = 正文未点名，只按页面语义补挂。插补属于判断，不是引用，脚本单独计数；`—` = 无叶子，理由写在说明列。

### A.1 计数口径

| 指标 | 定义 | 值 |
|---|---|---:|
| slug 行数 | 本表数据行数 | 80 |
| 有叶子映射的 slug | 「叶子 id」列不是 `—` | 77 |
| 无叶子映射的 slug | 「叶子 id」列为 `—` | 3 |
| 映射行数（slug→叶子 映射对） | 全表叶子 id 出现次数之和 | 313 |
| 重复映射对 | 同一 (slug, 叶子 id) 出现 ≥2 次 | 0 |
| 被引用的叶子 | 至少被 1 个 slug 挂到的叶子 | 194 |
| 未被引用的叶子 | 215 − 被引用叶子 | 21 |
| 仅语义补挂的映射对 | 「依据」含 `义` 且正文未点名的对 | 65（分布在 33 个 slug） |

> 21 个未被引用叶子的分布：D 4、P10 2、P6 1、P7 11、P9 3；逐条理由见 A.4。
> 口径变化：旧版写「80 / 80 文档 slug 已映射到叶子」，但表里只有 53 个 slug、4 行合并名、2 行区间省略，无法复算。现按「slug 行数 / 有映射 slug / 映射对」三个独立指标计数，任何一项都可回到表中逐行核对。

### A.2 123 条链接如何收敛成 80 个 slug

| 类别 | 条数 | 处置 |
|---|---:|---|
| 文档 slug | 80 | A.3 逐行枚举 |
| `What's-New-*` 版本日志页 | 29 | 不占 slug 名额；统一映射 P9-04、P10-05 |
| `zh/` 中文重定向入口（含模板残留 `zh${href}`） | 5 | 指向同一英文页，去重 |
| `assets/**` 静态资源 | 8 | 非页面 |
| `news` 博客列表 | 1 | 无行为正文；仅作 P9-04/P10-05 次级来源 |
| **合计** | **123** | 80 + 43 |

复算：`curl -s https://support.typoraio.cn/ | grep -o 'href="/[^"#?]*"' | sort -u | wc -l`。离线时以 A.3 的 80 行 slug 为冻结集合，脚本断言两者逐字相等。

### A.3 80 行显式枚举

| # | slug | 叶子 id（全部） | 依据 | 说明 |
|---:|---|---|---|---|
| 1 | `About-Themes` | D-02 D-07 P4-07 P4-09 P4-12 P4-14 P4-19 P4-20 P4-22 P4-23 P4-24 P4-25 P8-11 P10-04 | 引 | 内置主题集、主题文件夹与浅/深主题绑定 |
| 2 | `Acknowledgement` | — | — | 法律致谢页；不构成用户行为契约 |
| 3 | `activation` | P9-06 | 引 | 激活与离线激活 |
| 4 | `Add-Custom-CSS` | D-07 P4-01 P4-02 P4-07 P4-21 P10-04 | 引 | base.user.css 与 [theme].user.css |
| 5 | `Add-Search-Service` | P6-18 | 引 | 外部搜索服务 URL 模板 |
| 6 | `Advance-Config` | P1-20 P2-25 P10-04 | 引+义 | conf.user.json：偏好项与 keyBinding |
| 7 | `Auto-Numbering` | P3-25 P4-08 | 引+义 | 标题自动编号与 TOC 编号 |
| 8 | `Auto-Pair` | P2-14 P2-15 | 引 | 括号/引号与 Markdown 符号自动配对 |
| 9 | `Auto-Save` | P6-10 P6-12 P8-01 P8-02 P8-03 P8-04 P8-06 | 引 | 定时自动保存与未保存草稿恢复 |
| 10 | `Backgound` | P4-21 | 义 | 背景只经自定义 CSS 提供 |
| 11 | `Change-Styles-in-Focus-Mode` | P1-05 P4-19 | 义 | 专注模式下的样式与焦点态 |
| 12 | `Code-Block-Styles` | P4-12 P4-13 | 义 | 代码块配色、行号与折行显示 |
| 13 | `Code-Fences` | P2-26 P2-27 P3-09 P4-12 P4-13 | 引 | 围栏代码块解析与代码块外观 |
| 14 | `Code-Fences-Language-Support` | P3-09 | 义 | 围栏语言标签与高亮语言表 |
| 15 | `Copy-and-Paste` | P2-08 P2-09 P2-10 P2-11 P2-12 P6-08 | 引 | 多格式剪贴板、纯文本粘贴、Copy as Markdown/HTML |
| 16 | `Custom-Font` | P4-01 P4-02 | 义 | 自定义字体族与字号 |
| 17 | `Dark-Mode` | P4-23 P4-24 | 义 | 深色模式、跟随系统与浅/深主题绑定 |
| 18 | `Debug-Themes` | P4-21 | 义 | CSS 调试入口（开发者工具/检查元素） |
| 19 | `Delete-Range` | P2-04 P2-05 P2-06 | 引+义 | 删除块、删除行/句、删除词 |
| 20 | `Draw-Diagrams-With-Markdown` | D-03 P3-26 P4-17 P8-10 | 引 | Mermaid 解析、主题与执行隔离 |
| 21 | `Export` | D-05 P5-01 P5-02 P5-03 P5-04 P5-05 P5-06 P5-07 P5-08 P5-09 P5-10 P5-11 P5-12 P5-13 P5-14 P5-15 P5-16 P5-17 P5-18 P5-19 P5-20 P5-21 P5-22 P5-23 P5-24 | 引+义 | 导出入口、各格式、路径/选项/错误与资源策略；打印见 P5-21 |
| 22 | `File-Management` | P1-01 P1-08 P1-11 P1-12 P1-13 P1-14 P1-15 P1-16 P1-17 P3-34 P6-05 | 引+义 | 文件型模型、文件树、文章列表、全局搜索、Quick Open、最近、文件操作、会话恢复、JumpList |
| 23 | `Focus-and-Typewriter-Mode` | P1-05 P1-06 | 引 | 专注模式与打字机模式 |
| 24 | `GDPR-Compliance` | P8-07 P10-08 | 义 | 数据最小化与隐私入口 |
| 25 | `Get-Logs` | P6-15 P10-06 | 引 | 日志导出与诊断 |
| 26 | `HTML` | P3-20 P3-41 P3-43 P8-09 | 引 | 块级 HTML、媒体嵌入、安全渲染限制 |
| 27 | `Images` | P2-13 P3-22 P3-35 P3-36 P3-38 P4-15 P5-24 P6-17 P8-08 | 引 | 拖放/粘贴插入、本地路径、尺寸、图片文件操作、拖放打开、远程图片控制 |
| 28 | `Install-and-Use-Pandoc` | P5-14 P5-16 P5-17 P5-19 P5-20 | 义 | Pandoc 依赖与 import/export 命令；正文未逐叶引用，按页面语义挂 |
| 29 | `Install-and-Use-VLOOK` | — | — | 第三方插件生态；Veil 明确不做插件 |
| 30 | `Languages-Support` | P2-24 P4-26 | 引 | 界面多语言 |
| 31 | `Launch-Arguments` | P6-03 P6-13 | 引 | 启动参数、代理与 flags |
| 32 | `Launch-Options` | P1-17 P6-03 | 义 | 启动时恢复会话与打开参数 |
| 33 | `License-Agreement` | D-09 P8-07 P9-06 P10-08 | 引+义 | 商业许可条款与许可入口 |
| 34 | `Line-Break` | P2-18 P3-03 | 引 | Enter 语义、单换行与段落解析 |
| 35 | `Line-Spacing` | D-04 P4-03 P4-04 | 引 | 行距与段距 |
| 36 | `Links` | P3-33 P3-34 P8-09 | 引+义 | 内联/引用式/自动链接、内部链接、协议打开 |
| 37 | `List-Style` | P4-10 | 引 | 有序/无序/嵌套列表样式 |
| 38 | `Markdown-Export` | P5-18 | 引 | Markdown 重格式化导出 |
| 39 | `Markdown-Reference` | D-01 P1-03 P2-13 P2-17 P3-01 P3-02 P3-03 P3-04 P3-05 P3-06 P3-07 P3-08 P3-09 P3-10 P3-11 P3-12 P3-13 P3-14 P3-15 P3-16 P3-17 P3-18 P3-19 P3-20 P3-21 P3-22 P3-23 P3-24 P3-25 P3-26 P3-27 P3-28 P3-29 P3-30 P3-31 P3-32 P3-33 P3-34 P3-35 P3-36 P3-37 P3-38 P3-39 P3-40 P3-41 P3-42 P3-43 P3-44 P3-45 P4-18 P10-02 | 引+义 | GFM 语法总表；逐条落到 P3 全部 45 个语法叶子 |
| 40 | `Math` | P3-18 P3-19 P3-39 P4-16 P8-10 | 引 | 数学块、编号/交叉引用、行内公式、样式与隔离 |
| 41 | `Media` | P3-43 | 引 | 视频/音频/网页嵌入 |
| 42 | `My-License` | P9-05 P9-06 | 引 | 许可证查看与管理 |
| 43 | `New-File-in-Context` | P6-02 | 义 | 资源管理器右键新建 .md |
| 44 | `Older-macOS-Support` | P9-07 | 义 | 旧版 macOS 支持矩阵 |
| 45 | `Older-Windows-Support` | P9-07 | 义 | 旧版 Windows 支持矩阵 |
| 46 | `Open-in-Typora-VS-Code-Extension` | P6-04 | 义 | 外部编辑器/Shell 集成 |
| 47 | `Outline` | P1-08 P1-09 P1-10 P5-12 | 引 | 侧栏容器、大纲导航、过滤折叠、PDF 书签 |
| 48 | `Page-Breaks` | P5-21 P5-22 | 引 | 打印分页与强制/自动分页 |
| 49 | `Privacy-Policy` | P8-07 P10-08 | 引 | 隐私声明与本地优先 |
| 50 | `purchase` | D-09 P8-07 P9-06 P10-08 | 引 | 试用/购买与许可入口 |
| 51 | `Quick-Start` | P10-01 P10-02 | 引+义 | 首次引导与 Markdown 参考入口 |
| 52 | `Report-Bugs` | P10-07 | 引 | 反馈渠道与问题报告 |
| 53 | `Resize-Image` | P3-36 | 义 | 图片尺寸与对齐 |
| 54 | `RTL` | P3-44 | 引 | RTL 双向文本 |
| 55 | `Search` | P1-13 P1-14 P2-19 P2-20 P2-21 | 引+义 | 跨文件搜索、Quick Open、查找替换与选项 |
| 56 | `Shortcut-Keys` | P1-02 P1-04 P1-07 P1-18 P1-20 P2-01 P2-02 P2-03 P2-06 P2-07 P2-08 P2-18 P2-21 P2-25 P3-13 P3-42 P10-03 | 引 | 快捷键全集与自定义；映射到对应动作叶子 |
| 57 | `SmartyPants` | P2-16 | 引 | 智能引号/破折号/省略号 |
| 58 | `Snap` | P9-11 | 义 | Snap 包分发（Linux） |
| 59 | `Spellcheck` | P1-19 P2-22 P8-11 | 引 | 拼写检查与词典 |
| 60 | `Strict-Mode` | P3-01 P3-08 P3-45 | 引 | 严格 GFM 模式 |
| 61 | `Sublime` | P6-04 | 义 | 外部编辑器集成 |
| 62 | `Support-MathJax` | P3-19 | 义 | MathJax 扩展包与化学 |
| 63 | `Sync` | P8-11 | 义 | 文件层同步由外部工具完成；Veil 只保证数据目录可定位 |
| 64 | `System-Requirements` | P6-01 P9-07 | 引 | 系统要求矩阵 |
| 65 | `Table-Editing` | P1-18 P3-12 P3-13 P3-14 P3-15 P3-16 P3-17 P4-11 | 引 | 表格解析、单元格、结构、列宽、拖拽、合并 |
| 66 | `Task-List` | P3-07 | 引 | 任务列表 |
| 67 | `Text-Snippet` | — | — | Typora 明确不支持文本片段；不造叶子 |
| 68 | `TOC` | P3-24 P3-25 P4-18 P5-13 | 引 | TOC 块、层级编号、样式、PDF 页码/目录 |
| 69 | `Trouble-Shooting` | P10-06 | 义 | 故障排查 |
| 70 | `Typeset` | D-04 P3-44 P4-01 P4-02 P4-06 | 引+义 | 两端对齐与 RTL；垂直书写无独立叶子，记为缺口 |
| 71 | `Typora-on-Linux` | P9-11 | 引 | Linux 分发 |
| 72 | `Typora-on-macOS` | P9-12 | 引 | macOS 分发 |
| 73 | `Typora-on-Windows` | P4-24 P6-01 P6-02 P6-03 P6-05 P6-06 P6-07 P6-09 P6-11 P6-16 P9-01 P9-02 P9-03 P9-07 P9-10 | 引 | 文件关联、右键新建、JumpList、置顶、行尾编码、安装与静默部署 |
| 74 | `Upload-Image` | P3-37 | 引 | 图床上传 |
| 75 | `Use-Typora-From-Shell-or-cmd` | P6-03 P6-04 P9-11 | 引 | 命令行打开与 Shell 集成 |
| 76 | `Version-Control` | D-06 P6-10 P8-02 P8-03 P8-05 | 引+义 | Windows 无版本控制，只有草稿与崩溃恢复；D-06 为 Veil 独有 |
| 77 | `Width-of-Writing-Area` | D-04 P4-05 | 引 | 版心宽度 |
| 78 | `Word-Count` | P1-19 P2-23 | 引 | 状态栏字数与选区计数 |
| 79 | `YAML` | P3-21 P3-22 P5-11 | 引+义 | Front Matter 解析、导出配置、PDF 元数据 |
| 80 | `Zoom` | P1-07 | 引 | 视图缩放 |

### A.4 未被任何文档 slug 引用的 21 个叶子

| 叶子 | 原因 |
|---|---|
| D-08 | Veil 自有主张（命令面板），Typora 文档无对应页 |
| D-10 | Veil 自有性能预算，Typora 文档无对应页 |
| D-11 | Veil 分层/依赖预算，Typora 文档无对应页 |
| D-12 | Veil 高对比度主题矩阵，Typora 文档无对应页 |
| P6-14 | 自动更新：Typora 文档未载更新机制 |
| P7-01 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-02 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-03 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-04 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-05 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-06 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-07 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-08 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-09 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-10 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P7-11 | 性能叶：Typora 官方文档不公布启动/击键/内存/体积数字，无对应文档页 |
| P9-04 | 更新日志：由 29 个 `What's-New-*` 页覆盖，它们不是文档 slug（A.2） |
| P9-08 | 代码签名/SmartScreen：Typora 文档未载 |
| P9-09 | 安装体积：Typora 文档未载 |
| P10-05 | 更新日志/What's New：由 29 个 `What's-New-*` 页覆盖，它们不是文档 slug；`news` 仅次级来源 |
| P10-09 | 无障碍：用户明确不做；Typora 文档无对应页 |

### A.5 证据强度备注

- 只按标题映射、正文未取证：`Trouble-Shooting`（镜像 404）、`Typora-on-macOS`/`Typora-on-Linux`（未抓正文）、`Sublime`/`Snap`/`Sync`。
- `Install-and-Use-Pandoc`：正文没有逐叶引用（旧注册表的 `PANDOC` 代号从未被引用，已删除），本表按页面语义挂在 Pandoc 相关导出叶，证据强度 `weak`。
- `Acknowledgement`、`Install-and-Use-VLOOK`、`Text-Snippet`：不构成用户行为叶（法律致谢 / 第三方插件 / Typora 明确不支持，DOC [TEXT]），保留 `—` 以免伪造覆盖。
- `SCREENSHOT` 与 `HANDS-ON` 仍为 0；A.2 的 29 个 What's-New 页未逐页读正文，只用于版本日志叶。

## 15. 附录 B：仍未知的 Typora 行为（不得当作需求）

1. Typora 的准确版本号、发布渠道与签名状态（未下载安装包）。
2. 默认主题的行高/段距/标题比值（只看到 GitHub 主题 1.6 的文档示例）。
3. Windows 下的关闭未保存守卫、单实例行为、标签页（Windows 无标签页，macOS 有）的确切交互。
4. 命令面板是否存在（文档未载，不能反证）。
5. 版本历史在 Windows 的替代行为（文档明确「不提供版本控制」，但系统级恢复未实测）。
6. 图片拖动缩放手势、表格行列拖拽的命中区域、滚动平滑/惯性。
7. 打印对话框的纸张/页眉页脚选项是否与 PDF 导出一致。
8. 主题 CSS 的完整默认值、6 套内置主题的名称与差异。
9. 遥测/崩溃上报的实际行为。
10. 多语言（约 30 种）中各语言下的排版验证。

## 16. 附录 C：版本与变更

- v0（2026-12-18）：首版；Typora 证据仅 DOC/CSS，SCREENSHOT/HANDS-ON 为 0；Veil 证据基于 `7ca5f82`。
- 下一步：补 P6-18、P3 语法表逐条夹具；用正版 Typora 做 5 人盲测后再升 v1（见 `coverage.md §6`）。
