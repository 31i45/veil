# FEATURE-PARITY-WAVE1 · 文件树（只读）与搜索/大纲复核

- 文档状态：**ST4 设计规格（候选冻结）**；本文件只定义行为、几何、状态机、实现拆分与验收口径，**不代表已实现**。
- 基线：Veil R19 集成树。`veil-p1-integrated-r19.patch` SHA256 `822141db59f6cec11af86e7e0766036ed6c1e3a41c8bc42c8fc0fb6109e751fd`；应用后 `git write-tree` = `18f9bdefb9aa24b0c2e4819e048a986f271c0702`。
- 上游基线：`main` `7ca5f82`（v3.1.5）。
- 平台顺序：Win11 首发；Linux 随后；macOS/移动端不在本波。
- 交付边界：只出规格与 docs-only patch；不改产品代码、不 push、不创建/修改 release/tag。
- 证据分级：**已验证**（本次执行命令可复算）、**静态可证**（源码/测试可直接读到）、**文档自述**（仓库内对照文档，未实机）、**未验证**（需真机/工具链，标 `NOT_RUN`）。

> 一句话结论：**文件树在 R19 中不存在，是本波唯一新增主项；跨文件全局搜索同样不存在，文档内查找/替换（含正则）与大纲面板已经存在，按用户口径只做差距清单，不重写。** 用户口径中的“全局搜索替换”若指**当前文档全文**，成立；若指**跨文件**，不成立。两种含义在 §2.1 明确分开。

---

## 0. 口径与不可违反的约束

### 0.1 本波做什么

1. 文件树：单文档 / 文件夹 / 工作区三模式；左侧 280px 只读树；右侧现有大纲可同时显示。
2. 文件级实现计划、测试用例、验收指标。
3. 与现有单文档、多窗口、`Ctrl+P`、查找/替换、大纲、版本历史的兼容定义。

### 0.2 本波明确不做

| 非目标 | 理由 |
|---|---|
| 跨文件全局搜索与全局替换 | 用户口径明确；本波只做对照与差距清单（§2.1）。 |
| tabs / 标签页 | 打开文件仍替换当前文档；多文档用多窗口。 |
| 主题画廊 / 自定义主题 UI | 不在 parity wave 1；避免把审美问题伪装成功能问题。 |
| 文件树内新建/重命名/复制/删除/移动/拖拽排序 | 属 P1-16，涉及不可逆用户数据面，另立规格。 |
| 文章列表（P1-12）、最近文件夹（P1-15） | 文件树落地后再评估；本波不先做半套。 |
| 文件树/工作区持久化 | 本波上下文是**会话态**；重启回到单文档 + 最近文件（§3.5）。 |
| 自动文件系统监听根目录 | 本波用 `F5` 手动刷新；当前文档仍由既有 `FileWatcher` 监视。 |
| 无障碍能力 | 团队边界：不做。 |

### 0.3 术语

| 中文 | English | 含义 |
|---|---|---|
| 文件树 | File Tree | 左侧层级面板，只读展示文件夹与受支持文件。 |
| 文件夹 | Folder | 一个磁盘目录，是文件树的根或节点。 |
| 工作区 | Workspace | 同一窗口内 2 个及以上、互不嵌套的文件夹根。 |
| 单文档模式 | Single-document mode | 没有文件夹根；行为与 v3.1.5 完全一致。 |
| 文件夹模式 | Folder mode | 恰好 1 个文件夹根。 |
| 工作区模式 | Workspace mode | 2–16 个互不嵌套的文件夹根。 |

“目录”一词保留给 PDF 目录（Table of Contents），不得用于文件夹，避免与 `docs/design/terminology.md` 冲突。

---

## 1. 基线校验（已验证）

### 1.1 命令与结果

```text
sha256sum /trae/shared/agv2_9b7eb35ef559cd4d6729ab615becdaf10b50a772/veil-p1/veil-p1-integrated-r19.patch
822141db59f6cec11af86e7e0766036ed6c1e3a41c8bc42c8fc0fb6109e751fd  .../veil-p1-integrated-r19.patch
```

在干净 `7ca5f82` 工作树上应用 R19 patch：

```text
git apply .../veil-p1-integrated-r19.patch
git add -A
git write-tree
18f9bdefb9aa24b0c2e4819e048a986f271c0702
```

- patch SHA256 与用户给定值一致：**已验证**。
- write-tree 与用户给定值一致：**已验证**。
- 应用时 `git apply` 报 1 条“new blank line at EOF”空白警告，未阻止应用；该警告属于原始 patch 内容，不是本规格引入。
- 本规格的验证在临时 worktree 中完成，未修改工作区产品代码。

### 1.2 复核范围

- R19 树的相关源码（`crates/**`）与文档（`docs/**`、`README*`、`CHANGELOG.md`）已复核。
- 早期 `file-tree-search.md`：在 R19 树、当前工作区、`/trae/shared` 与本仓库本地 git 历史中均未找到（§2.4）。
- 运行时：沙箱 **无 cargo/rustc**，所有 Rust 行为结论均为静态可证；测试与真机项标 `NOT_RUN`。

---

## 2. 三项复核结论（先给判定）

| 项 | 用户口径 | R19 事实 | 判定 |
|---|---|---|---|
| 全局搜索/替换 + 正则 | 3.1.5 已实现 | `Ctrl+F`/`Ctrl+H` 打开的是**当前文档**查找/替换栏；大小写、正则、捕获组替换、全部替换均存在。跨文件搜索不存在。 | **部分成立**：文档内成立，跨文件不成立。 |
| 大纲浮窗 | 已有 | 右侧停靠的卡片式面板（视觉上浮起，语义上是停靠面板）；标题列表、点击跳转、当前节高亮、面板内滚动存在。过滤/折叠/键盘导航不存在。 | **存在，但有差距**；本波不重写。 |
| 文件树 | 没有 | 无 `FileTree`/`sidebar`/文件夹模型；`FileStore::list_files` 只列一层普通文件；`Ctrl+P` 只列最近文件 + 当前文档所在目录。 | **不存在**；本波新增主项。 |

### 2.0 复核命令摘要（在 R19 树对象上执行）

```text
git grep -in "global_search\|globalsearch" 18f9bdef -- 'crates/**/*.rs'   → 0
git grep -in "file_tree\|filetree\|sidebar" 18f9bdef -- 'crates/**/*.rs'  → 0
git grep -il "outline" 18f9bdef -- 'crates/**/*.rs'                        → 38 个文件
find / -name "file-tree-search.md"                                        → 0
```

计数只能证明“没有这个命名的实现”，因此 §2.1–§2.3 进一步给出行为、状态字段、菜单与测试证据，不依赖命名。

### 2.1 全局搜索/替换 + 正则

#### 2.1.1 存在的部分（静态可证）

| 能力 | 证据 | 行为 |
|---|---|---|
| 查找栏 / 替换栏 | `crates/veil-ui/src/chrome/mod.rs:197-202`；`crates/veil-ui/src/input.rs:174-178` | 编辑菜单“查找/替换”；`Ctrl+F` / `Ctrl+H`。 |
| 状态模型 | `crates/veil-ui/src/view/search_strategy.rs:403-431` | `open`、`replace_open`、`query`、`replace`、`focus`、`case_sensitive`、`regex`、`regex_error`、`matches`、`current`。 |
| 大小写 | 同上 `:415`；`crates/veil-ui/src/interaction/panels.rs:599-609` | 点击栏内开关切换并立即重扫；会话内保持。 |
| 正则 | `search_strategy.rs:326-378`；`panels.rs:611-621` | `Alt+R` 或点击 `.*`；Rust `regex` 线性时间；非法模式置 `regex_error`，无命中，计数区显示错误。 |
| 捕获组替换 | `search_strategy.rs:356-400`；`panels.rs:762-777` | `$1` / `${name}`；单次替换与全部替换同源。 |
| 全部替换 | `panels.rs:780-810` | 一次事务、单撤销步；正则模式逐命中展开。 |
| 无命中/错误态 | `search_strategy.rs:446-467,502-519` | 空查询空串；非法正则“正则错误”；无命中 `0/0` 中性色。 |
| 零宽命中 | `search_strategy.rs:338-378` | 自动忽略。 |
| 回归测试 | `crates/veil-ui/src/app_tests/persist.rs:699-742`；`search_strategy.rs:610-690` | 捕获组、非法正则、替换后重扫。 |

**判定**：`Ctrl+F`/`Ctrl+H` 的“文档内全局替换 + 正则”已实现，且比 Typora 的替换入口更直接（`Ctrl+H` 一次展开替换行）。这里的“全局”指**当前文档全文**，不是跨文件。

#### 2.1.2 不存在的部分（已验证 + 静态可证）

| 能力 | 证据 | 结论 |
|---|---|---|
| 跨文件搜索 | 全仓 `grep -ri 'global_search\|全局搜索'` 仅命中文档，无代码；编辑菜单只有查找/替换。 | 不存在。 |
| 搜索结果按文件分组 | 无结果列表模型；`Search.matches` 是当前文档字节区间。 | 不存在。 |
| 搜索范围/排除（隐藏、忽略、大小上限） | 无配置键；`docs/reference/marktext-parity-tree.md:235` 对照项在 Veil 为 `✗`。 | 不存在。 |
| 跨文件替换 | 无入口、无事务模型。 | 不存在。 |
| 整词匹配 | `Search` 只有 `case_sensitive`/`regex`；`BarLayout` 只有大小写与正则两个小按钮（`search_strategy.rs:90-104`）。 | 不存在；这是**真实差距**，但按用户口径本波不改。 |

`FileStore::list_files` 只列一层普通文件（`crates/veil-ui/src/app/ports.rs:32-38`；产品实现 `crates/veil/src/lib.rs:711-719`），`Ctrl+P` 候选只用“最近文件 + 当前文档所在目录”（`crates/veil-ui/src/interaction/panels.rs:346-366`），没有任何跨目录内容扫描能力。这是“跨文件全局搜索不存在”的结构性证据。

#### 2.1.3 与 Typora / MarkText 的差距清单（只列，不实现）

| ID | 差距 | 对照 | 级别 | 证据 |
|---|---|---|---|---|
| G-S1 | 无跨文件搜索/替换 | Typora Global Search（`docs/parity/typora-parity-tree.md:396-410`）；MarkText D-06（`docs/reference/marktext-parity-tree.md:186`） | A（迁移阻断） | §2.1.2 |
| G-S2 | 无整词匹配 | Typora 搜索支持 whole word（TPT `:402`） | B | `search_strategy.rs:403-431` |
| G-S3 | 大小写开关无键盘入口 | 可用性差距；Typora 是否绑定快捷键未核实 | C | 仅 `mouse.rs:301` 调用 `search_toggle_case` |
| G-S4 | 无搜索范围/排除项 | MarkText D-06/G-09（`marktext-parity-tree.md:235`） | B | 无配置键 |
| G-S5 | 无搜索历史/最近查询 | Typora 行为未核实 | C | 无状态字段 |
| G-S6 | 查找栏内 `Ctrl+P` 穿透到快速打开 | 与 Veil 既有设计一致，不视为差距 | — | `mode.rs:150-157` |

**本波处置**：不重复实现、不重写；G-S1/G-S2/G-S4 进入下一波候选，G-S3/G-S5 先做可用性判断，不因“Typora 可能有”而立项。

### 2.2 大纲（“浮窗”）

#### 2.2.1 存在形态（静态可证）

| 项 | 事实 | 证据 |
|---|---|---|
| 形态 | 右侧停靠、卡片式浮起面板；不是模态浮窗。视觉契约把它归为“停靠面板”，按 `PANEL_W` 预留版心。 | `docs/design/visual-contract.md:339-342`；`crates/veil-ui/src/view/outline.rs:59-68` |
| 宽度 | 基准 240px；右侧卡片宽 = 240 − 8 外边距。 | `outline.rs:13`；`paint_overlay.rs:223-232` |
| 内容 | 文档顺序的 ATX/Setext 标题；空标题不生成条目；inline 标记剥除。 | `interaction/panels.rs:189-218` |
| 当前节 | 最后一个 `start <= caret` 的标题；左内侧 accent 指示条 + hover 底色。 | `outline.rs:87-89`；`paint_overlay.rs:234-291` |
| 点击跳转 | 光标落到标题块起点，并把标题块顶滚到视口顶。 | `interaction/panels.rs:253-277` |
| 滚动 | 指针在面板内时滚轮只滚面板；不改变正文滚动。 | `interaction/wheel.rs:132-147` |
| 空态 | `outline.empty` = “无标题 / No headings”，中性色。 | `paint_overlay.rs:327-343`；`i18n/zh_cn.rs:157` |
| 快捷键 | `Ctrl+Shift+O` 开合。 | `input.rs:166`；`mode.rs:197` |
| 测试 | 开合/版心/条目/悬停；点击跳转；滚轮隔离。 | `app_tests/view.rs:654-796` |

#### 2.2.2 差距清单（只列，不实现）

| ID | 差距 | 对照 | 级别 | 证据 |
|---|---|---|---|---|
| G-O1 | 无标题过滤 | Typora Outline “Filter / Search in Headers”（TPT `:348-362`） | A | 全仓无过滤命中；`outline.rs` 只有 `entries` |
| G-O2 | 无平铺/折叠层级 | Typora “Flat / Collapse Outline”（同上） | A | 无折叠字段/控件 |
| G-O3 | 当前条目标记只随光标，不随正文滚动 | Typora 文档称 scroll/edit 时标记当前节（TPT `:338`） | B | `paint_overlay.rs:202-203` 仅用 `effective_caret()`；滚动不改 caret |
| G-O4 | 无键盘导航/焦点 | Typora 是否支持未核实；Veil 自身可用性缺口 | B | `mode.rs:1-5` 明确“大纲不进入 Mode”；仅鼠标点击/滚轮 |
| G-O5 | 固定右侧，不能左右切换 | MarkText D-09（`marktext-parity-tree.md:189`）；Typora 未核实 | C | `outline.rs:59-68` |
| G-O6 | 长标题截断不换行 | MarkText `wordWrapInToc`（同上） | C | `outline.rs:159-183` |
| G-O7 | 无复制标题链接/复制 TOC | MarkText D-10（`marktext-parity-tree.md:190`） | C | 无对应动作 |
| G-O8 | 无层级过滤后的“无匹配”空态 | 因无过滤，尚不存在 | C | — |

**判定**：大纲的“列表 + 点击跳转 + 当前节高亮 + 空态”已达到 Typora 的主路径；G-O1/G-O2 是明确缺失，G-O3/G-O4 是体验差距。按用户口径本波不改；若后续立项，必须单独立规格，不能借文件树 patch 顺手改。

### 2.3 文件树

**不存在**，证据：

1. 全仓无 `FileTree` / `file_tree` / `sidebar` 命中（R19 树）。
2. `DocState` 只有单个 `path: Option<PathBuf>`（`crates/veil-ui/src/app/state.rs:303-315`），没有文件夹/根集合。
3. `FileStore::list_files` 只列目录内普通文件，不返回目录、不递归（`app/ports.rs:32-38`；`crates/veil/src/lib.rs:711-719`）。
4. 菜单只有文件/编辑/视图/帮助四组，无文件夹入口（`chrome/mod.rs:129-287`）。
5. 会话只存最近文件（`document/session.rs:13-50`），启动只决定“打开哪个文档”（`app/mod.rs:166-182`）。
6. TPT 与覆盖表均记为 missing（`docs/parity/typora-parity-tree.md:364-378`；`docs/parity/coverage.md:290`）。

### 2.4 早期 `file-tree-search.md`

**未找到**。检索范围与结果：

```text
find / -name "file-tree-search.md"                  → 无结果
find /trae/shared -iname "*file*tree*"              → 无结果
git log --all --oneline -- "*file-tree*"            → 无结果
git log --all --diff-filter=A --name-only -- "*file-tree-search*" → 无结果
```

因此本规格的输入改为：TPT P1-08/P1-09/P1-11/P1-13/P1-16、`docs/parity/coverage.md` 缺口表、`docs/reference/marktext-parity-tree.md` 的 D-01/D-06/D-08/D-09，以及 R19 源码。**不虚构早期文档的内容**。

---

## 3. 产品模型与三模式

### 3.1 模式由根数量派生（单一真值）

```text
roots.len() == 0  → 单文档模式
roots.len() == 1  → 文件夹模式
roots.len() >= 2  → 工作区模式
```

- 不新增“模式开关”字段；模式永远是 `roots` 的派生投影，避免第二状态源。
- `roots` 是每个窗口（每个 `App`）独立的会话态，不写入 `session.txt`，不与其它窗口共享。
- 当前文档与根集合解耦：文件夹模式不要求当前文档位于根内；文档可以来自任意位置，树只显示上下文，不劫持文档。

### 3.2 根模型

```text
Root {
    path: PathBuf,      // 绝对路径，打开时由 std::path::absolute 规整；不做 canonicalize
    key: String,        // 路径比较键：Windows 小写化 + 分隔符统一；Unix 原样
    name: String,       // 文件夹名；同名根追加 " · <父目录名>" 消歧
}
```

不变量：

1. 根两两**不嵌套**：不允许一个根是另一个根的祖先或后代（Windows 大小写不敏感比较）。
2. 根数量上限 **16**；超过给错误提示，不静默丢弃。
3. 根路径必须存在且是目录；对话框已保证，但刷新时可能失效（§6.4）。
4. 根不写 `session.txt`；关闭窗口即消失。

### 3.3 文件枚举规则

| 规则 | 定义 | 理由 |
|---|---|---|
| 扩展名 | 复用 `quick_open::is_markdown`：`md` / `markdown` / `mdown` / `mkd` / `mkdn`，大小写不敏感。 | 单一规则，避免两套“什么算 Markdown”。 |
| 目录 | 全部显示，除非名字以 `.` 开头或是链接/重解析点。 | 不静默隐藏真实结构；点目录（`.git`）默认排除。 |
| 文件 | 只显示 Markdown 家族；其它文件不显示。 | 与 Typora “only supported files” 同口径（TPT `:370`）。 |
| 隐藏 | 仅按名字前缀 `.` 判定；不读 Windows Hidden 属性。 | 规则简单、跨平台一致；系统隐藏属性列为未验证。 |
| 链接 | 符号链接、目录联接、重解析点一律不显示、不跟随。 | 防循环与重复路径；产品层负责识别。 |
| 排序 | 目录在前、文件在后；组内按名字 `to_lowercase()` 字典序；同键按原始名字/路径字节稳定排序。 | 可复算；不做自然数字排序。 |
| 空目录 | 显示；展开后给一行“此文件夹为空”。 | 不隐藏真实结构，也不静默折叠成“没有”。 |
| 名称 | 显示文件名；非 UTF-8 名称用 `to_string_lossy`，不得 panic。 | 跨平台容错。 |

### 3.4 上限与截断

| 常量 | 值 | 行为 |
|---|---|---|
| `ROOT_CAP` | 16 | 第 17 个根拒绝，错误提示 `tree.notice.root_limit`。 |
| `DIR_ENTRY_CAP` | 20 000 | 单个目录读到 20 000 条后停止，标记 `truncated`。 |
| `VISIBLE_ROW_CAP` | 20 000 | 可见行总计达到上限后停止展开/显示后续行，标记 `truncated`。 |
| `TRUNCATED_HINT` | `tree.limit.truncated` | 在截断位置显示“仅显示前 {n} 项”，中性色；这不是错误，但**必须可见**。 |

### 3.5 持久化与启动（本波裁决）

- 文件树开合、根集合、展开集合、滚动、选中项都是**会话态**，不落盘。
- 启动仍走既有决议：崩溃恢复 > 会话恢复（最近文件）> 传入文档（`app/mod.rs:166-182`）。
- 重启后回到单文档模式；这是本波的有意非目标，避免在 D6 未正式拍板前引入 `session.txt` 新格式与多窗口写冲突。
- 若产品要求“重启恢复上次文件夹”，必须单独立项，定义根集合的持久化格式与多窗口合并规则；不得在文件树实现里顺手加。

### 3.6 与既有能力的兼容（硬约束）

| 既有能力 | 兼容定义 |
|---|---|
| 单文档 | 根为空时，树关闭、版心、菜单可用性、快捷键、启动/恢复、最近文件全部与 v3.1.5 一致。 |
| 多窗口 | 每个窗口独立 `roots`；在 A 窗口打开文件夹不影响 B。`Ctrl+Shift+N` 新窗口始终单文档。 |
| `Ctrl+P` 快速打开 | 候选集合**不变**：最近文件 + 当前文档所在目录的 Markdown；不加入树根。树只负责文件夹导航。 |
| `Ctrl+F` / `Ctrl+H` | 不变；树焦点下作为全局动作穿透，打开查找/替换。 |
| `Ctrl+Shift+O` 大纲 | 不变；树与大纲可共存，窄窗有明确优先级（§4.2）。 |
| `Ctrl+Shift+H` 版本历史 | 不变；历史面板打开时占据左侧，树暂时不绘制/不预留（§4.2）。 |
| 未保存守卫 | 树点击文件必须走 `open_path` → `begin_unsaved(PendingIntent::OpenRecent(path))`（`document/doc_state/open.rs:192-200`），不得直接 `open_path_now`。 |
| 外部文件变更 | 当前文档仍由既有 `FileWatcher` 监视；树不新增 watcher，不改变冲突/外删状态机。 |
| 撤销/脏标 | 树的展开/选中/滚动/刷新不得触碰 `Editor`、undo 栈、baseline、dirty。 |
| 多窗口会话 | 树不写 `session.txt`；既有最近文件合并逻辑不变。 |

---

## 4. 布局、几何与视觉契约增量

### 4.1 坐标与宽度（像素契约）

| 常量 | 值（1.0×） | 说明 |
|---|---|---|
| `TREE_W` | 280 | 左侧预留总宽（含外边距）。 |
| `TREE_PANEL_MARGIN` | 8 | 复用 `theme::surface::PANEL_MARGIN`。 |
| 树卡片 | `x = vp.x + 8`，`w = 280 − 8 = 272`，`y = vp.y + 8`，`h = vp.h − 16` | 与右侧大纲镜像；卡片右缘正好在 `vp.x + 280`。 |
| `HEAD_H` | 34 | 复用大纲标题区高。 |
| `ROW_H` | 28 | 复用 `theme::surface::ROW_HEIGHT`。 |
| `PAD` | 12 | 复用 `theme::surface::PADDING`。 |
| `INDENT_STEP` | 16 | 树层级缩进；4 的倍数。 |
| 滚动条 | 轨道宽 3、右内缩 6、圆角 1.5、最小拇指 24 | 复用 `tokens::paint::PANEL_SCROLL_*` 与 `surface::scrollbar_min_thumb`。 |
| 圆角 | 6（吸附整数物理像素） | 复用 `surface::corner_radius`。 |

**版心计算**：`interaction/geometry.rs:20-30` 的 `reserved_left` 增加树分支，优先级：

```text
reserved_left = if history.open { 300 } else if tree.open { 280 } else { 0 }
reserved_right = SCROLL_W + if outline.open { 240 } else { 0 }
```

`content_span` 仍按 `geometry.rs:126-142` 计算，`:135` 的 `.max(32.0)` 是最终硬底，不得改。

### 4.2 共存、优先级与窄窗

**左侧优先级**：版本历史 > 文件树。历史打开时树保留状态但不绘制、不预留、不参与命中；历史关闭后树恢复。这样不破坏既有历史面板行为，也不引入两个左侧面板叠加。

**左右共存**：树 280 + 大纲 240 + 滚动条 12 + 两侧边距 + 正文最小 192。定义：

```text
BODY_MIN = 192
// 下列数值均为 1.0× 逻辑基准；实现时全部乘 scale，并与 content_span 的物理像素同口径。
can_show_tree   = inner_w >= 280 + 12 + 2*margin + BODY_MIN
can_show_both   = inner_w >= 280 + 240 + 12 + 2*margin + BODY_MIN
```

- 默认 `margin = 16` 时：`can_show_tree` 需要 516（窗口最小宽 520，满足）；`can_show_both` 需要 756（均为 1.0×；DPI 下同乘 `scale`）。
- 打开树时若 `!can_show_both` 且大纲开着：**自动收起大纲**（只改会话态），状态栏提示 `tree.notice.outline_collapsed`；正文仍满足 `BODY_MIN`。
- 树已开且 `!can_show_both` 时再次打开大纲：**拒绝**，状态栏提示 `tree.notice.too_narrow_outline`；菜单项同时按 `disabled.window_too_narrow` 显示禁用原因。
- 树已开但 `!can_show_tree`（只可能出现在自定义大边距或窗口被系统改小）：自动收起树，状态栏提示 `tree.notice.tree_collapsed`；下次宽度满足时由用户显式重开，不自动弹出。
- 不使用“面板覆盖正文”的兜底；所有状态变化都可见、可解释。

### 4.3 树行几何

```text
row_x        = panel.x + PAD
chevron_box  = 12 × 12，位于 row_x + depth*16
text_x       = chevron_box.right + 6          // 文件行同样预留 18px，保证名称左对齐
text_w       = panel.right - PAD - text_x
```

- 目录行：`chevron`（收起 ▶ / 展开 ▼）+ 名称；文件行：不画 chevron，名称起点与目录名称一致。
- 名称超宽：复用 `outline::fit_label` 的估算与 `…` 截断；不得越界绘制。
- 行高 28；标题区 34；第一行顶端 = `panel.y + HEAD_H`。

### 4.4 状态色（只允许既有 token）

| 状态 | 绘制 | token |
|---|---|---|
| 普通行文字 | 正文色 | `theme.text` |
| 文件夹行文字 | 正文色；不用加粗制造层级 | `theme.text` |
| 悬停 | 行底色淡入 120ms | `theme.hover` + `anim::Fade` |
| 键盘选中（树有焦点） | 行底色 + 左内侧 2px 指示条 | `theme.hover` + `theme.accent_fg` |
| 键盘选中（树无焦点） | 仅行底色，无指示条 | `theme.hover` |
| 当前文档行 | 文字用强调色；不加底色 | `theme.accent_fg` |
| 空态/截断 | 中性小字 | `tokens::state::empty_fg`（= `theme.muted`） |
| 读取错误/根缺失 | 危险小字 | `theme.danger` |
| 面板边界 | 1px | `theme.chrome_border` |
| 焦点环 | 卡片内沿 1px，仅树有焦点时 | `view::modal::focus_ring_color(&theme, popup_rgb)` |

约束：

1. 不新增颜色、不新增字号、不新增图标系统；只允许单色 chevron 与既有 accent 指示条。
2. 当前文档行与键盘选中可叠加：文字 accent + hover 底 + 指示条；不得引入第三种高亮色。
3. 空态不是错误：无文件夹、空文件夹、无 Markdown 全部用中性色；只有读取失败/根缺失用危险色。
4. 焦点环必须与 `popup_bg` 达到 ≥3:1（复用 `focus_ring_color` 的既有回退逻辑）。

### 4.5 绘制顺序

在 `crates/veil-ui/src/paint/mod.rs:795-818` 的屏幕语义分支内：

```text
正文内容 → 光标/preedit → 文件树 → 大纲 → 版本历史 → 查找栏 → 快速打开 → 右键菜单 → 链接提示 → 拖放提示 → chrome
```

树在正文之后、大纲之前；历史打开时 `paint_tree` 直接返回。树不得画到 chrome 菜单栏/状态栏上；卡片高度已限制在内容视口内。

### 4.6 视觉契约增量（待视觉签核）

本规格**不直接改** `docs/design/visual-contract.md`。实施前必须由视觉负责人把以下增量写入 §6.4，并补对应像素测试：

> **左侧文件树停靠面板**：宽 280（含 8px 外边距，卡片 272）；标题区 34、行高 28、内边距 12、层级缩进 16；颜色只用 `popup_bg`/`chrome_border`/`text`/`muted`/`hover`/`accent_fg`/`danger`；焦点环复用 `focus_ring_color`。与右侧大纲共存；左侧优先级为历史 > 文件树；窄窗规则见 FEATURE-PARITY-WAVE1 §4.2。

在签核前，任何像素实现都不得以“先做再补契约”的方式落地。

---

## 5. 交互规格

### 5.1 鼠标

| 区域/动作 | 行为 |
|---|---|
| 左键点击文件夹行 | 选中该行；切换展开/收起；树获得焦点；不打开文档。 |
| 左键点击文件行 | 选中该行；走未保存守卫打开文档；打开成功后焦点回正文；树保持展开与选中。 |
| 左键点击标题区 | 树获得焦点；不折叠面板。 |
| 左键点击空白区 | 树获得焦点；保留原选中项（不清空）。 |
| 悬停行 | 行底色淡入；离开淡出；不改变选中。 |
| 滚轮在树卡片内 | 只滚树；即使没有溢出也不滚正文。 |
| 滚轮在树卡片外 | 走既有正文/大纲/历史逻辑。 |
| 右键根行 | 打开根上下文菜单：`刷新`、`移除此文件夹`。 |
| 右键文件/目录行 | 本波无菜单（不做文件操作）；不弹正文右键菜单。 |
| 双击 | 与单击同义；不定义额外动作。 |
| 拖拽 | 本波不接收、不发起。 |

### 5.2 键盘模型

新增 `Mode::Tree`，仅在“树打开 + 树有焦点 + 没有更高优先级浮层”时生效。模式优先级沿用并扩展 `mode.rs:209-223`：

```text
Menu > History > QuickOpen > Search > Tree > Document
```

树焦点下：

| 键 | 行为 |
|---|---|
| `↑` / `↓` | 在可见行中移动选中，保证可见；不循环。 |
| `PageUp` / `PageDown` | 按可见行数减 1 翻页。 |
| `Home` / `End` | 首行 / 末行。 |
| `→` | 收起目录 → 展开；已展开目录 → 移到第一个子行；文件 → 无动作。 |
| `←` | 已展开目录 → 收起；否则移到父行；根行 → 无动作。 |
| `Enter` | 目录 → 展开/收起；文件 → 打开（走未保存守卫）；无根空态 → 打开文件夹对话框。 |
| `F5` | 刷新当前选中节点所在目录；无选中 → 刷新全部根。 |
| `Esc` | 退出树焦点，回到正文；**不关闭**树、大纲或其它面板。 |
| `Shift+F10` / Menu 键 | 选中根行时打开根上下文菜单；其它行无动作。 |
| 字母/数字/空格 | 忽略（本波不做 type-ahead，避免与正文输入混淆）。 |
| `Tab` / `Shift+Tab` | 忽略（Tab 在正文/表格有既有语义，不在树内复用）。 |

### 5.3 全局快捷键穿透（不破坏现有键位）

在 `mode.rs:85-90` 已有“新窗口进程级动作”先例：`Ctrl+Shift+N` 在所有模式生效。新增同样先例：

```text
Ctrl+Shift+B → ToggleFileTree（所有模式）
```

树焦点下沿用 `passes_through_search` 的白名单（`mode.rs:189-207`），并明确：

| 键 | 树焦点下 |
|---|---|
| `Ctrl+S` / `Ctrl+Shift+S` | 保存 / 另存为（作用于当前文档）。 |
| `Ctrl+O` | 打开（未保存守卫）；树保持。 |
| `Ctrl+N` | 新建草稿（未保存守卫）；树保持。 |
| `Ctrl+Shift+N` | 新窗口（单文档）。 |
| `Ctrl+P` | 快速打开（候选规则不变）。 |
| `Ctrl+Shift+P` | 命令面板。 |
| `Ctrl+F` / `Ctrl+H` | 查找 / 替换。 |
| `Ctrl+Shift+O` | 大纲开合。 |
| `Ctrl+Shift+H` | 版本历史。 |
| `Ctrl+Shift+E` / `Ctrl+E` | 导出 PDF / HTML。 |
| `Ctrl+,` | 设置。 |
| `Ctrl+/` | 源码模式。 |
| `Ctrl+=` / `Ctrl+-` / `Ctrl+0` | 缩放。 |
| `Ctrl+B/I/K/A/V/X/Z/Y` 等编辑类 | **不穿透**；树焦点下无效，避免看不见的正文改动。 |
| `Ctrl+Shift+F` | **保持未绑定**，留给未来的跨文件搜索；本波不得占用。 |

`Ctrl+Shift+B` 的选择理由：`Ctrl+B` 已是加粗，`Ctrl+Shift+B` 在 R19 全仓无绑定；不挪用 `Ctrl+Shift+O`（大纲）、`Ctrl+Shift+F`（未来全局搜索）、`Ctrl+Shift+H`（历史）。这是 Veil 自有键位，不宣称与 Typora 相同。

### 5.4 菜单与命令面板

文件菜单（在“打开…”之后插入）：

| 菜单项 | 动作 | 快捷键提示 | 可用性 |
|---|---|---|---|
| 打开文件夹… | 选择目录，替换全部根 | 无 | 恒可用 |
| 添加文件夹到工作区… | 追加一个根；无根时等价于“打开文件夹…” | 无 | 恒可用 |
| 关闭文件夹 | 清空根，回到单文档；当前文档不关闭 | 无 | 有根时可用；无根时禁用并显示 `disabled.no_folder` |

视图菜单（在“大纲”之后）：

| 菜单项 | 动作 | 快捷键提示 | 可用性 |
|---|---|---|---|
| 文件树 | 开合树并聚焦 | `Ctrl+Shift+B` | 恒可用（宽度不足时给 `tree.notice.too_narrow`） |
| 刷新文件树 | 重扫已加载目录 | `F5` | 树打开时可用；否则禁用并显示 `disabled.no_tree` |

- 命令面板由 `chrome::MENUS` 自动展开，新项无需单独维护（`view/quick_open.rs:1-6`）。
- 根上下文菜单项：`刷新`（同 F5）、`移除此文件夹`（仅根行）；最后一个根移除后回到单文档。
- 菜单项禁用必须有可见原因（既有 `MenuFlags` + `Disabled*` 机制，`interaction_menu/flags.rs:1-46`）。

### 5.5 焦点与浮层

- `tree.focused` 是“期望焦点”，不因浮层打开而清除；`mode()` 在浮层存在时返回更高优先级，浮层关闭后自然回到 Tree。
- 点击正文、查找栏、快速打开、菜单、历史、设置、模态：`tree.focused = false`（正文/浮层接管）。
- 打开树（`Ctrl+Shift+B` 或菜单）：`tree.open = true`、`tree.focused = true`，并把当前文档行滚入视野（若在根内）。
- 关闭树：`tree.focused = false`；展开/滚动/选中保留在会话内，重开恢复。
- `Esc` 优先级保持既有实现（`interaction/panels.rs:392-410`）：快速打开 > 替换 > 查找 > 大纲 > 源码模式；树不在该链中。树焦点下 `Esc` 只退出焦点，见 §5.2。

---

## 6. 状态机

### 6.1 面板与根

```text
Closed --Ctrl+Shift+B/menu--> Open(no roots) --打开文件夹--> Folder(1 root)
Folder(1 root) --添加文件夹--> Workspace(2+ roots)
Workspace --移除此文件夹/关闭文件夹--> Folder/Document
Document --打开文件夹--> Folder
```

- `open` 与 `roots` 正交：单文档也可以打开空树（显示“未打开文件夹”）。
- 关闭树不清空根；关闭文件夹不清空文档。
- 根变化清空选中与滚动，重载根子项；保留其它根的展开集合（若仍在）。
- 移除/替换根时必须丢弃该根的缓存与展开键；不得让旧 `NodeKey` 指向新根。

### 6.2 打开文件（含未保存冲突）

```text
点击/Enter 文件
  → 选中该行
  → open_path(path)                      // document/doc_state/open.rs:192-200
  → 干净: open_path_now
      → 成功: 更新当前文档、最近文件；树按新路径选中/展开祖先；焦点回正文
      → 失败: 既有打开错误模态；当前文档不变；树选中停留失败行
  → 脏: 既有未保存模态（保存/不保存/取消）
      → 取消: 不打开；树保持原选中与焦点
      → 保存失败: 不打开；文档与树都不变
      → 保存成功: 继续 open_path_now
```

硬约束：

1. 树禁止直接调用 `open_path_now` 绕过守卫。
2. 树禁止在打开过程中修改 `editor`、baseline、undo、dirty。
3. 打开失败不得清空树或折叠目录。
4. 打开成功后若路径在根内，必须展开所有祖先并选中；若不在根内，不清空树选中（只让“当前文档行”为空）。

### 6.3 保存与外部变更

| 事件 | 既有行为 | 树的行为 |
|---|---|---|
| `Ctrl+S` 成功 | 清脏、更新基线、状态栏时间 | 无；若另存为改变了路径，按 §6.4 同步选中 |
| 保存失败 | 错误模态/通知；保持脏 | 无；不得刷新树或清选中 |
| 外部修改当前文档 | `FileWatcher` → 冲突提示 | 无；F5 才更新树 |
| 外部删除当前文档 | 既有 removed 状态 | 无；F5 后该行消失并按 §6.5 选邻近行 |
| 另存为到根内 | 切换路径/基线 | 选中新路径，展开祖先 |
| 另存为到根外 | 切换路径 | 清除“当前文档行”，保留树选中 |

树本身**不写盘**；除根上下文菜单的“移除此文件夹”（只改会话）外，没有任何文件操作。

### 6.4 刷新与错误

刷新（F5 / 菜单 / 根上下文菜单）：

1. 丢弃已加载目录缓存；保留根、展开集合、选中键、滚动。
2. 重新读取根与所有“已展开且父链已展开”的目录；受 `DIR_ENTRY_CAP`/`VISIBLE_ROW_CAP` 限制。
3. 选中键仍存在：保持选中并保证可见。
4. 选中键消失：选中原可见行号的邻近行（先向下、再向上、最后为空）。
5. 根路径不存在：该根显示错误行 `tree.error.root_missing`，不删除根（用户可重试或移除）。
6. 目录读取失败：该目录显示错误行 `tree.error.read_failed`，不清空兄弟节点；再次展开/F5 重试。
7. 截断：在最后一个可显示行之后显示 `tree.limit.truncated`；不得把截断显示成“空”。

### 6.5 空态 / 加载 / 错误 / 降级矩阵

| 场景 | 状态 | 文案 | 颜色 | 可操作 |
|---|---|---|---|---|
| 无根 | 空 | `tree.empty.no_folder` + `tree.empty.no_folder_hint` | 中性 | `Enter` 打开文件夹；`Ctrl+Shift+B` 关闭 |
| 根存在但无 Markdown | 空 | `tree.empty.no_markdown` | 中性 | F5 刷新；文件→打开文件夹 |
| 展开空目录 | 空 | `tree.empty.folder` | 中性 | 收起/刷新 |
| 目录读取失败 | 错误 | `tree.error.read_failed` | 危险 | F5 重试 |
| 根缺失 | 错误 | `tree.error.root_missing` | 危险 | F5 重试；右键移除根 |
| 超过上限 | 降级 | `tree.limit.truncated` | 中性 | F5 重试；缩小范围 |
| 正常扫描 | 加载 | 不适用 | — | 同步扫描；预算见 §10 |

**加载态裁决**：本波不做异步加载。依据：现有快速打开 5 000 文件目录实测约 13 ms（`docs/design/exception-states.md` 快速打开行），树按单目录懒加载，预算见 §10；只有超过预算才在下一波引入加载态。该结论是**设计裁决**，不是实测通过。

### 6.6 窗口宽度状态机

```text
打开树:
  if !can_show_tree:           拒绝，提示 too_narrow；树保持关闭
  else if outline.open && !can_show_both:
       outline.open = false    提示 outline_collapsed
       打开树
  else:                         打开树

打开大纲（树已开）:
  if !can_show_both:            拒绝，提示 too_narrow_outline；菜单显示禁用原因
  else:                         打开大纲

窗口缩窄:
  if tree.open && !can_show_tree:  tree.open=false，提示 tree_collapsed
  if outline.open && tree.open && !can_show_both: outline.open=false，提示 outline_collapsed
```

状态变化只改会话态，不写配置、不改文档。

---

## 7. 文案与 i18n（实施时新增）

文案规则沿用 `docs/design/terminology.md`：菜单/按钮 Title Case；对话框入口才带 `…`；错误句以句号结尾；中英文 `{}` 数量与首尾位置一致。

| key（提案） | zh-CN | en-US | 场景 |
|---|---|---|---|
| `menu.file.open_folder` | 打开文件夹… | Open Folder… | 文件菜单 |
| `menu.file.add_folder` | 添加文件夹到工作区… | Add Folder to Workspace… | 文件菜单 |
| `menu.file.close_folder` | 关闭文件夹 | Close Folder | 文件菜单 |
| `menu.view.file_tree` | 文件树 | File Tree | 视图菜单 |
| `menu.view.refresh_file_tree` | 刷新文件树 | Refresh File Tree | 视图菜单 |
| `shortcut.file_tree` | Ctrl+Shift+B | Ctrl+Shift+B | 菜单提示 |
| `shortcut.refresh` | F5 | F5 | 菜单提示 |
| `tree.title` | 文件树 | File Tree | 标题区（0/1 根） |
| `tree.title.workspace` | 工作区（{} 个文件夹） | Workspace ({} folders) | 标题区（≥2 根） |
| `tree.empty.no_folder` | 未打开文件夹 | No folder open | 空态 |
| `tree.empty.no_folder_hint` | 文件 → 打开文件夹… | File → Open Folder… | 空态提示 |
| `tree.empty.no_markdown` | 此文件夹没有 Markdown 文档 | No Markdown files in this folder | 空态 |
| `tree.empty.folder` | 此文件夹为空 | This folder is empty | 空目录行 |
| `tree.error.read_failed` | 无法读取文件夹：{}。按 F5 重试。 | Could not read folder: {}. Press F5 to retry. | 目录错误 |
| `tree.error.root_missing` | 文件夹已不存在：{}。按 F5 重试，或关闭该文件夹。 | Folder no longer exists: {}. Press F5 to retry or close the folder. | 根缺失 |
| `tree.limit.truncated` | 仅显示前 {} 项 | Showing the first {} items | 截断 |
| `tree.notice.root_limit` | 工作区最多 16 个文件夹 | A workspace can contain at most 16 folders | 超限 |
| `tree.notice.nested_root` | 该文件夹与工作区中已有文件夹相互包含 | That folder overlaps a folder already in the workspace | 嵌套拒绝 |
| `tree.notice.duplicate_root` | 该文件夹已在工作区 | That folder is already in the workspace | 重复根 |
| `tree.notice.outline_collapsed` | 窗口宽度不足，已收起大纲 | Outline collapsed to fit the window | 自动收起 |
| `tree.notice.tree_collapsed` | 窗口宽度不足，已收起文件树 | File tree collapsed to fit the window | 自动收起 |
| `tree.notice.too_narrow` | 窗口宽度不足，无法打开文件树 | Window is too narrow to open the file tree | 拒绝打开 |
| `tree.notice.too_narrow_outline` | 窗口宽度不足，无法同时显示大纲 | Window is too narrow to show both panels | 拒绝大纲 |
| `tree.ctx.refresh` | 刷新 | Refresh | 根右键 |
| `tree.ctx.remove_root` | 移除此文件夹 | Remove This Folder | 根右键 |
| `disabled.no_folder` | 当前没有打开的文件夹 | No folder open | 菜单禁用原因 |
| `disabled.no_tree` | 文件树未打开 | File tree is closed | 菜单禁用原因 |
| `disabled.window_too_narrow` | 窗口宽度不足 | Window too narrow | 菜单禁用原因 |

通知类别：`tree.error.*` 用错误类别（危险色 + 不自动消失）；`tree.notice.root_limit` 用错误类别；`tree.notice.duplicate_root` / `nested_root` / `outline_collapsed` / `tree_collapsed` / `too_narrow` / `too_narrow_outline` 用信息类别。空态/截断走面板内绘制，不占状态栏。

实施时必须同步：`i18n/key.rs` 枚举、`zh_cn.rs`、`en_us.rs`、`docs/design/terminology.md`（新增 文件树/文件夹/工作区 三条），并补 `every_key_has_en_us_entry_with_placeholder_parity` 覆盖。

---

## 8. 文件级实现计划（只规划，不改代码）

### 8.1 分层与依赖顺序

```text
P0 契约（视觉签核、术语、异常矩阵）
 → P1 纯模型 file_tree.rs + 单测
 → P2 端口 list_dir/open_folder + 产品层实现
 → P3 App 状态/几何/绘制
 → P4 输入（mode/keys/mouse/wheel）
 → P5 菜单/i18n/命令
 → P6 打开/另存为同步、历史优先级、窄窗
 → P7 测试、门禁、真机走查
```

P0 未签核前不得进入 P3 的像素实现；P1/P2 可在纯逻辑/端口层先行。

### 8.2 文件清单

| 文件 | 变更 | 关键点 | 测试 |
|---|---|---|---|
| `crates/veil-ui/src/view/file_tree.rs`（新） | 纯模型/几何 | 根不变量、排序、过滤、`NodeKey`、展开集合、可见行、命中、`ensure_visible`、路径键、截断 | 本文件 `#[cfg(test)]`；§9.1 |
| `crates/veil-ui/src/view/mod.rs` | 导出 | `pub(crate) mod file_tree;`、`pub(crate) use file_tree::{FileTree, ...}` | 编译 |
| `crates/veil-ui/src/app/state.rs` | `UIState` 增加 `tree: FileTree` | 不新增全局字段；默认关闭 | 编译 + 默认态 |
| `crates/veil-ui/src/app/ports.rs` | `DirEntry` + `FileStore::list_dir` 默认实现 | 默认返回 `UiError::port_unsupported("FileStore::list_dir", ...)`，**不得返回空列表**（空列表会把“未实现”伪装成“空文件夹”）；测试替身显式实现。`FileDialog::open_folder` 默认 `None` | 端口测试 |
| `crates/veil/src/lib.rs` | `Fs::list_dir` 产品实现 | `read_dir`；目录/文件/链接；Windows 重解析点；错误带路径 | `crates/veil` 测试；Win11 真机 NOT_RUN |
| `crates/veil/src/platform/windows.rs` | `open_folder` | `IFileOpenDialog` + `FOS_PICKFOLDERS`；取消 None | COM 路径真机 NOT_RUN |
| `crates/veil-ui/src/interaction/tree.rs`（新） | 交互策略 | `toggle_tree`、`open_folder`、`add_root`、`remove_root`、`refresh`、`focus`、`move`、`expand`、`collapse`、`activate`、`sync_doc_selection` | `app_tests/tree.rs` |
| `crates/veil-ui/src/interaction/mod.rs` | 增加 `mod tree;` | 不改既有职责 | 编译 |
| `crates/veil-ui/src/interaction/geometry.rs` | `reserved_left` 树分支 | 历史优先；`content_span` 不动 | `app_tests/view.rs` 版心断言 |
| `crates/veil-ui/src/paint_tree.rs`（新） | 面板绘制 | 卡片/标题/行/chevron/滚动条/空错态/焦点环 | 像素断言 |
| `crates/veil-ui/src/lib.rs` | `mod paint_tree;` | 根模块声明 | 编译 |
| `crates/veil-ui/src/paint/mod.rs` | 调用 `paint_tree` | 正文后、大纲前；历史打开时 no-op | 绘制顺序测试 |
| `crates/veil-ui/src/mode.rs` | `Mode::Tree`、`Cmd::Tree*`、`route`、`mode`、穿透白名单 | 优先级、`Ctrl+Shift+B` 全局、`Esc` 退出焦点、编辑键不穿透 | 本文件测试 + `app_tests` |
| `crates/veil-ui/src/interaction/keys.rs` | 分发 `Cmd::Tree*` | 与既有 `Cmd` 分发同构 | 键位测试 |
| `crates/veil-ui/src/interaction/mouse.rs` | 树命中/点击/右键/焦点 | 行点击、空白、标题、根右键；浮层优先 | 点击测试 |
| `crates/veil-ui/src/interaction/wheel.rs` | 树滚动 | 指针在卡片内只滚树；无溢出不滚正文 | 滚轮测试 |
| `crates/veil-ui/src/chrome/mod.rs` | `MenuAction` 新变体 + 菜单项 + `MenuFlags` | 文件/视图项；禁用原因；`Ctrl+Shift+B`/F5 提示 | `chrome/tests.rs` |
| `crates/veil-ui/src/interaction_menu/dispatch.rs` | 分发新菜单动作 | 打开文件夹/添加/关闭/切换/刷新/移除根 | 菜单测试 |
| `crates/veil-ui/src/interaction_menu/flags.rs` | 树可用性 | 有根/树开/宽度 | 菜单标志测试 |
| `crates/veil-ui/src/view/ctx_menu.rs` | `CtxKind::TreeRoot` + 两项 | 只对根行；不加文件操作 | 右键菜单测试 |
| `crates/veil-ui/src/input.rs` | `Action::ToggleFileTree` 等 | `Ctrl+Shift+B`；不占用 `Ctrl+Shift+F` | 既有键位表测试 |
| `crates/veil-ui/src/document/doc_state/open.rs` | 打开成功后同步树选中 | 不改打开流程；只追加 `sync_doc_selection` | 打开/守卫测试 |
| `crates/veil-ui/src/document/doc_state/*` | 另存为成功后同步树 | 路径变化时展开祖先/清当前行 | 另存为测试 |
| `crates/veil-ui/src/i18n/key.rs`、`zh_cn.rs`、`en_us.rs` | 新增 §7 词条 | `{}` 对齐；Title Case；术语 | i18n 全量断言 |
| `crates/veil-ui/src/app_tests/tree.rs`（新） | 集成测试 | 目录夹具、打开/守卫/错误/窄窗/历史优先级 | §9.2 |
| `crates/veil-ui/src/app_tests/mod.rs` | 声明模块 + `MemStore::list_dir` | 测试替身补端口 | 编译 |
| `crates/veil-ui/src/chrome/tests.rs` | 菜单枚举/动作映射更新 | 新增变体不破坏既有断言 | 既有测试 |
| `docs/design/visual-contract.md` | §6.4 增量（P0 签核） | 280/34/28/16/焦点环/共存 | 像素测试 |
| `docs/design/exception-states.md` | 文件树四态行 | 空/加载/错误/降级 | 文案测试 |
| `docs/design/terminology.md` | 新增三术语 | 文件树/文件夹/工作区 | 术语一致性 |
| `docs/parity/typora-parity-tree.md` | 实施后回填 P1-11 证据 | 不在本规格 patch 内改状态 | — |

### 8.3 关键实现约束

1. **单一枚举源**：树的 Markdown 扩展名必须复用 `quick_open::is_markdown`（`view/quick_open.rs:159-170`），不得复制一份。
2. **单一打开入口**：树打开文件只能走 `open_path`（`document/doc_state/open.rs:192-200`），不得直接 `open_path_now`。
3. **单一版心源**：不得在树里另算正文宽度；只改 `interaction/geometry.rs` 的 `reserved_left`。
4. **单一菜单源**：菜单项、快捷键提示、命令面板都从 `chrome::MENUS` 派生，不另建命令表。
5. **零新颜色**：绘制只用 §4.4 的既有 token；`color_lint_tests` / `metric_lint_tests` 必须继续通过。
6. **行数预算**：新文件各自 < 1500 行（`crates/veil-ui/tests/boundary_guard.rs`）；超了按语义拆，不靠豁免。
7. **无补丁/特例**：不为某个目录名（如 `node_modules`）写特判；只保留通用规则（点前缀、链接、上限）。
8. **不做隐式兜底**：读失败、截断、根缺失都必须有可见状态；不得 `.ok()` 吞掉后显示“空”。

---

## 9. 测试计划

> 当前沙箱无 cargo/rustc，以下全部为**计划**，状态 `NOT_RUN`；实施后必须在有工具链的环境执行并留证据。

### 9.1 纯函数单测（`view/file_tree.rs`）

| 用例 | 断言 |
|---|---|
| `mode_is_derived_from_root_count` | 0/1/2 分别映射三模式；无独立模式字段。 |
| `roots_reject_duplicate_nested_and_over_limit` | 重复、父/子嵌套、第 17 个根均拒绝并给对应错误。 |
| `entries_sort_dirs_first_then_case_insensitive_name` | 目录在前；`A.md`/`a.md` 稳定；CJK 不 panic。 |
| `only_markdown_family_files_are_listed` | 5 个扩展名通过；`.txt`/`.png` 不显示。 |
| `dot_names_and_links_are_skipped` | `.git`、`.hidden.md`、symlink/junction 不显示。 |
| `visible_rows_follow_expansion_and_indent` | 深度→缩进 16 的倍数；收起子项不出现。 |
| `hit_row_matches_visible_rows_and_rejects_header` | 标题区/卡片外/越界均 None。 |
| `ensure_visible_scrolls_both_directions_and_clamps` | 上/下/末行/大滚动量。 |
| `path_key_is_case_insensitive_on_windows` | Windows 键小写；Unix 原样。 |
| `truncation_is_explicit_at_caps` | 达上限产生 `truncated` 行，不是空。 |
| `node_key_survives_root_reorder` | 根增删后旧键不误指向新根。 |

### 9.2 集成测试（`app_tests/tree.rs`）

| 用例 | 断言 |
|---|---|
| `tree_open_reserves_280_and_shrinks_content` | `content_width` 精确减 280；关闭恢复。 |
| `tree_toggle_keeps_caret_selection_and_scroll` | 开/关不改变光标、选区、正文滚动、块缓存。 |
| `opening_folder_lists_children_and_expands_root` | 1 根 → 文件夹模式；根展开；排序正确。 |
| `clicking_file_opens_document` | 文档替换；树选中；焦点回正文。 |
| `dirty_file_click_goes_through_unsaved_modal` | 弹出未保存模态；不直接替换。 |
| `cancel_unsaved_keeps_document_and_previous_selection` | 文档字节/脏标/树选中均不变。 |
| `open_failure_keeps_document_and_shows_error` | 既有打开错误模态；文档不变。 |
| `missing_root_is_error_not_empty` | 危险色 + `root_missing`，不是空态。 |
| `directory_read_failure_is_distinct_from_empty` | 错误/空态文案与颜色不同。 |
| `refresh_preserves_selection_when_path_exists` | F5 后选中/展开保持。 |
| `refresh_selects_neighbor_when_path_disappears` | 先下后上，最后为空。 |
| `workspace_add_remove_and_mode_transitions` | 1→2→1→0；关闭文件夹不关文档。 |
| `nested_and_duplicate_roots_are_rejected` | 提示且根集合不变。 |
| `tree_and_outline_coexist_at_normal_width` | 280+240 同时预留；版心差精确。 |
| `opening_tree_auto_collapses_outline_when_narrow` | 窄窗只留树；提示可见。 |
| `opening_outline_is_refused_when_tree_open_and_narrow` | 大纲不开；提示/禁用原因。 |
| `history_takes_left_precedence_over_tree` | 历史开时树不画/不预留；关后恢复。 |
| `tree_keyboard_moves_expands_collapses_and_activates` | §5.2 全表。 |
| `esc_in_tree_returns_focus_without_closing_panels` | 树/大纲保持打开；光标不变。 |
| `tree_focus_does_not_edit_document` | 字母、Ctrl+B/I/V 等不产生文档变更。 |
| `global_shortcuts_pass_through_tree_focus` | `Ctrl+S/O/P/F/H/Shift+P` 等生效。 |
| `quick_open_candidates_are_unchanged_by_roots` | 候选仍为最近 + 当前文档目录。 |
| `new_window_starts_in_single_document_mode` | 新窗口 roots 为空。 |
| `tree_never_writes_session_or_document` | 打开/滚动/刷新/移除根无保存、无 session 写。 |

### 9.3 菜单/键位/绘制测试

| 用例 | 断言 |
|---|---|
| `file_menu_has_folder_actions` | 新项顺序、快捷键提示、关闭项禁用原因。 |
| `view_menu_has_file_tree_and_refresh` | `Ctrl+Shift+B`/F5 提示；刷新在树关闭时禁用。 |
| `existing_shortcut_table_is_unchanged` | `input.rs`/`mode.rs` 既有断言全绿；`Ctrl+Shift+F` 仍无绑定。 |
| `tree_panel_rect_uses_280_outer_and_8_margin` | x=8,w=272,right=280（1.0×）。 |
| `tree_indent_is_multiple_of_16` | 各深度 x 坐标。 |
| `tree_empty_is_neutral_error_is_danger` | `empty_fg` vs `danger`。 |
| `tree_active_row_uses_accent_fg` | 当前文档行颜色。 |
| `tree_focus_ring_only_when_focused` | 焦点环出现/消失；对比度 ≥3:1。 |
| `tree_scrollbar_only_when_overflow` | 轨道/拇指几何。 |

### 9.4 回归与门禁

- `cargo test -p veil-ui` 全量（含 `app_tests`、`chrome/tests.rs`、`color_lint_tests`、`metric_lint_tests`、`visual_regression_tests`）。
- `cargo test -p veil-core` 全量；`cargo test -p veil --test docs_policy`。
- `crates/veil-ui/tests/boundary_guard.rs`（行数/依赖/类型化错误）。
- `tools/verify/qa_gates_selftest.py`、`release_parity.py` 按发布门禁执行。
- Windows 真机：文件夹对话框、重解析点、DPI 100/125/150/200、三主题、键盘焦点环；全部 `NOT_RUN` 直至用户本机执行。

### 9.5 可用性验证（设计，不阻塞实现）

任务脚本（n≥8 内部走查，非正式盲测）：

1. 从单文档打开一个含 3 层子目录的文件夹，找到并打开目标文件。
2. 只用键盘（`Ctrl+Shift+B` → 方向键 → Enter）打开同一文件。
3. 在脏文档上点击另一个文件，取消未保存；确认文档与树状态不变。
4. 删除一个目录后按 F5，确认错误/邻近选中可理解。
5. 在 1280×800 与 1024×768 下同时打开树与大纲，确认正文仍可读。

记录：完成时间、误点次数、是否需要鼠标、对空/错态的理解。正式偏好率与 Wilson 区间按团队盲测口径另做，不用本走查替代。

---

## 10. 验收指标

| # | 指标 | 目标 | 测量方法 | 当前状态 |
|---|---|---|---|---|
| A1 | 树开/关不改变文档视图 | caret、选区、正文滚动、块缓存全部不变 | `tree_toggle_keeps_caret_selection_and_scroll` | `NOT_RUN` |
| A2 | 版心精确 | 开树后 `content_width` 减少 280；开大纲再减 240 | `content_width` 断言 | `NOT_RUN` |
| A3 | 目录展开延迟 | 5 000 条目 p95 ≤ 30 ms（release） | 固定目录夹具 + 计时；参照快速打开 13 ms | `NOT_RUN` |
| A4 | 大目录截断可见 | 20 000 条后出现 `tree.limit.truncated`，无静默丢失 | 夹具 + 像素/文案断言 | `NOT_RUN` |
| A5 | 未保存守卫 | 树打开文件 100% 经 `begin_unsaved`；取消/保存失败不换文档 | 集成测试 + 代码审查 | `NOT_RUN` |
| A6 | 快捷键零回归 | 既有 `input.rs`/`mode.rs`/`chrome` 断言全绿；`Ctrl+Shift+F` 仍无绑定 | 全量测试 | `NOT_RUN` |
| A7 | 空/错可区分 | 空态中性、错误危险；文案 key 不同 | 绘制/文案断言 | `NOT_RUN` |
| A8 | 单文档零变化 | 根为空时所有既有测试与行为不变 | 全量测试 + 手工对照 | `NOT_RUN` |
| A9 | 多窗口独立 | A 窗口加根不影响 B；新窗口单文档 | 双 App 测试 | `NOT_RUN` |
| A10 | `Ctrl+P` 不变 | 候选 = 最近 + 当前文档目录，不含根 | 候选集合断言 | `NOT_RUN` |
| A11 | 键盘可达 | `Ctrl+Shift+B` + 方向键 + Enter 可打开文件；Esc 回正文不改光标 | 集成测试 | `NOT_RUN` |
| A12 | 视觉预算 | 零新颜色/字号；`color_lint`/`metric_lint` 通过 | 门禁 | `NOT_RUN` |
| A13 | 文本规模 | 新文件 < 1500 行；无新依赖 | `boundary_guard` | `NOT_RUN` |
| A14 | 范围纪律 | 无 tabs/全局替换/主题画廊/文件操作 | 代码审查 + 菜单清点 | 本规格已验证为非目标 |

> A1–A13 在实现后必须由可复现命令或测试名支撑；不得用“代码已写”代替。

---

## 11. 与既有实现的边界

| 既有实现 | 本波是否修改 | 理由 |
|---|---|---|
| 文档内查找/替换（含正则） | 否 | 已存在；只列差距 G-S2/G-S3/G-S4。 |
| 大纲面板 | 否 | 已存在；只列差距 G-O1–G-O7。 |
| 快速打开 | 否 | 候选规则不变；树不加入候选。 |
| 版本历史 | 仅左侧优先级复用 | 历史打开时树不绘制，不改历史逻辑。 |
| 多窗口 | 否 | 每窗口独立树状态；`Ctrl+Shift+N` 不变。 |
| 会话/恢复 | 否 | 树不写 session；启动决议不变。 |
| 文件监听 | 否 | 树不新增 watcher；F5 手动刷新。 |
| 主题/视觉 token | 否（除 §4.6 待签核增量） | 不新增颜色/字号。 |

---

## 12. 风险与未验证项

| 风险/未知 | 等级 | 处置 |
|---|---|---|
| 280px 与视觉契约 §6.4 尚未正式登记 | 高 | P0 由视觉签核 §4.6 后再写像素代码。 |
| 窄窗下树/大纲共存阈值是设计值，未真机走查 | 中 | 1024/1280/1500 三档手工验证；先按公式实现，不调参掩盖。 |
| Windows 目录联接/重解析点识别 | 高 | 产品层用 `FILE_ATTRIBUTE_REPARSE_POINT`；Win11 真机 `NOT_RUN`。 |
| 非 UTF-8 文件名 | 中 | `to_string_lossy` + 原始路径保留；跨平台夹具。 |
| 大目录同步扫描阻塞 UI | 中 | 单目录懒加载 + 20 000 上限；A3 超预算再评估异步。 |
| 文件树/工作区不持久化是否可接受 | 中 | 本波有意非目标；需产品确认，不在实现中偷加。 |
| 与 Typora 的实际交互差异 | 中 | 只做公开资料/正版对照；不下载破解版；未实机项标 `NOT_RUN`。 |
| 根路径大小写/短路径/UNC | 中 | `absolute` + 小写键；UNC/短路径真机 `NOT_RUN`。 |
| 树焦点下的 IME | 低 | 树不接受文本输入；IME 落点按正文处理，不产生组合串。 |
| 多窗口同时写最近文件 | 低 | 既有合并逻辑不变；树不写 session。 |

**未验证项（必须保留原样）**：所有 `cargo` 测试、Windows 文件夹对话框、重解析点、SmartScreen/签名、真机 DPI/主题、Typora 实机行为，均为 `NOT_RUN`；本规格不把它们写成 PASS。

---

## 附录 A · 键位总表（新增与不变）

| 键 | 作用域 | 状态 |
|---|---|---|
| `Ctrl+Shift+B` | 全局 | **新增**：开合文件树并聚焦。 |
| `F5` | 树焦点 / 树打开时菜单 | **新增**：刷新文件树。 |
| `↑`/`↓`/`PageUp`/`PageDown`/`Home`/`End` | 树焦点 | **新增**：移动选中。 |
| `←`/`→` | 树焦点 | **新增**：收起/展开/父子移动。 |
| `Enter` | 树焦点 | **新增**：展开/打开/无根时选文件夹。 |
| `Esc` | 树焦点 | **新增**：退出树焦点（不关面板）。 |
| `Shift+F10` / Menu | 树焦点根行 | **新增**：根上下文菜单。 |
| `Ctrl+Shift+F` | 全局 | **保持未绑定**，留给未来跨文件搜索。 |
| `Ctrl+F`/`Ctrl+H` | 全局 | 不变：文档内查找/替换。 |
| `Ctrl+Shift+O` | 全局 | 不变：大纲。 |
| `Ctrl+P` | 全局 | 不变：快速打开。 |
| `Ctrl+Shift+P` | 全局 | 不变：命令面板。 |
| `Ctrl+Shift+N` | 全局 | 不变：新窗口（单文档）。 |
| `Ctrl+Shift+H` | 全局 | 不变：版本历史。 |
| `Ctrl+Shift+E` / `Ctrl+E` | 全局 | 不变：导出 PDF / HTML。 |
| `Ctrl+,` | 全局 | 不变：设置。 |
| `Ctrl+/` | 全局 | 不变：源码模式。 |
| `Ctrl+=`/`Ctrl+-`/`Ctrl+0` | 全局 | 不变：缩放。 |
| `F11` | 全局 | 不变：全屏。 |

---

## 附录 B · 证据索引（R19 行号）

| 主题 | 证据 |
|---|---|
| 搜索状态/正则/替换 | `crates/veil-ui/src/view/search_strategy.rs:326-378,403-431,446-467,502-519` |
| 搜索交互 | `crates/veil-ui/src/interaction/panels.rs:518-621,623-645,762-822` |
| 搜索键位 | `crates/veil-ui/src/mode.rs:133-160`；`crates/veil-ui/src/input.rs:174-178` |
| 搜索菜单 | `crates/veil-ui/src/chrome/mod.rs:197-202` |
| 搜索测试 | `crates/veil-ui/src/app_tests/persist.rs:699-742` |
| 大纲几何/状态 | `crates/veil-ui/src/view/outline.rs:13,35-45,59-68,87-89,114-156` |
| 大纲交互 | `crates/veil-ui/src/interaction/panels.rs:13-30,189-277` |
| 大纲绘制/当前节 | `crates/veil-ui/src/paint_overlay.rs:193-382`（`:202-203` 仅光标） |
| 大纲不入 Mode | `crates/veil-ui/src/mode.rs:1-5,209-223` |
| 大纲测试 | `crates/veil-ui/src/app_tests/view.rs:654-796` |
| 文件树缺失 | `crates/veil-ui/src/app/state.rs:303-315`；`crates/veil-ui/src/app/ports.rs:32-38`；`crates/veil/src/lib.rs:711-719` |
| 启动/会话 | `crates/veil-ui/src/app/mod.rs:166-182`；`crates/veil-ui/src/document/session.rs:13-50` |
| 打开守卫 | `crates/veil-ui/src/document/doc_state/open.rs:192-200`；`app/state.rs:12-19` |
| 版心 | `crates/veil-ui/src/interaction/geometry.rs:20-38,126-142` |
| 最小窗口 | `crates/veil-ui/src/app/mod.rs:469` |
| 面板令牌 | `crates/veil-ui/src/tokens.rs:80-98,528-530` |
| 历史面板优先级 | `crates/veil-ui/src/interaction/geometry.rs:26-29`；`crates/veil-ui/src/view/history.rs:14` |
| Esc 优先级 | `crates/veil-ui/src/interaction/panels.rs:392-410` |
| 绘制顺序 | `crates/veil-ui/src/paint/mod.rs:795-818` |
| 菜单表 | `crates/veil-ui/src/chrome/mod.rs:129-287` |
| 菜单标志 | `crates/veil-ui/src/interaction_menu/flags.rs:1-46` |
| 扩展名单一源 | `crates/veil-ui/src/view/quick_open.rs:159-170` |
| 快速打开候选 | `crates/veil-ui/src/interaction/panels.rs:346-366` |

---

## 附录 C · 对照输入

- Typora：`docs/parity/typora-parity-tree.md` P1-08/P1-09/P1-11/P1-13/P1-16；来源为该文件记录的支持文档 slug（`support.typoraio.cn`），本次未重新联网抓取，属**文档自述**。
- MarkText：`docs/reference/marktext-parity-tree.md` D-01/D-06/D-08/D-09/D-10；对照提交 `b35418715b83cc1f83b66014a1d12c52886966fb`（外部对象，不在本仓库）。
- 视觉：`docs/design/visual-contract.md` §6.4；异常态：`docs/design/exception-states.md`；术语：`docs/design/terminology.md`。

**结论分级**：本文件中的代码事实均为静态可证；命令行校验为已验证；Typora/MarkText 行为为文档自述；所有运行期、真机与性能数字为 `NOT_RUN`。
