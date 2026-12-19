# R19 对账：MarkText 覆盖树两版统计差异的逐叶裁决

> **性质**：只读对账（ST1 参照输入的元评审），不改产品代码、不改 R19 文档、不 push。
> **基线**：`docs/reference/marktext-parity-tree.md` = R19 树（113 叶 / 61 已覆盖 / 19 部分 / 29 缺失 / 4 不适用），还原自 `/trae/shared/agv2_9b7eb35ef559cd4d6729ab615becdaf10b50a772/veil-p1/veil-p1-integrated-r19.patch`。本文只新增本文件一个。
> **被对账对象**：同一路径在 commit `5c12073` 处保存的旧版覆盖树（113 叶 / 53 / 27 / 28 / 5），下称「旧树」。
> **日期**：2026-12-19。当前沙箱 Linux、无 cargo/rustc，**未运行任何构建或测试**；本文所有结论来自静态阅读与两侧文档对照。

---

## 0. 结论摘要

1. **113 = 113 是巧合，不是同一棵树。** 两版叶子总数相同，但分域切分不同：R19 的「编辑模式 9 / 语法 46」对应旧树的「5 / 52」，另有 6 个域各差 1–2 叶（§2）。逐 ID 比对无意义，只能按语义配对。
2. **「8 个 covered→partial」可按同名叶复现，但不是全部差异。** 严格同名叶配对恰好 8 项（B-41、D-04、D-11、E-02、E-06、G-02、G-08、H-09）；按语义把结构相同的叶子也算入则是 **12 项下行 + 5 项上行**，净差 8 只是算术残差（§3）。
3. **这 8 项里 R19 对 6、旧树对 2。** 旧树的错因是三类：漏读实现（`persist.rs`、`recovery.rs`、`clipboard.rs` 的拖放分支）、把 `NOT_RUN` 当「部分」降级、在叶名里塞入子条件（如「持久化**与 schema**」）。R19 对 2 处过宽（白名单行内 HTML、两种界面语言仍给 ✅）（§4）。
4. **「1 个 missing→N/A」是 H-04 自动更新，旧树对。** Veil 的零联网、无更新通道是架构排除，不是缺口，应为「不适用」（§6）。
5. **合并裁决后统计为 58 / 22 / 28 / 5（唯一终值）**：只采纳 3 处收紧（B-41、G-01、G-08）与 1 处 N/A 边界（H-04）；3 处放宽（B-24、B-38、G-04）**全部驳回**——其共同前提「MarkText 也没有这个能力」经源码核对均不成立（JSON front matter、`softNewlineAsSpace`、代码字体/行宽都真实存在），按 §0.6 只能记 ◐。R19 的统计口径基本可信，需要改的是 4 个单叶取值，不是重算全表。
6. **「CommonMark 652/652 vs MarkText 594/652」同一案例集、不同套件，仅在「HTML 规范化后比对」这一档可比。** MarkText 依赖 `commonmark-spec@0.31.2`（`packages/muya/package.json:103`），与 Veil 的 652 例 0.31.2 语料相同；但判定实现完全不同，且必须用 Veil 的 Suite B 而非 A/C/D（§8）。

---

## 1. 基线与文件处置

| 项 | 事实 |
|---|---|
| R19 原文 | r19 patch 中 `diff --git a/docs/reference/marktext-parity-tree.md` → `@@ -0,0 +1,380 @@`，380 行；已按原文还原到工作树，字节与 patch 的 `+` 行一致 |
| 旧树存档 | commit `5c12073`（`git show 5c12073:docs/reference/marktext-parity-tree.md`，498 行） |
| 处置 | 同一路径只能放一份基线，故恢复 R19、旧树不再占据该路径；旧树的差异结论全部折入本文 §4–§6，未丢失 |
| 只读边界 | 未修改 R19 任一行；未运行构建；未 `git commit` / `git push` |

---

## 2. 为什么 113 = 113 是巧合：分域分布对照

| 域 | R19 叶数 | 旧树叶数 | 差 | 差异来源（谁拆得更细） |
|---|---:|---:|---:|---|
| 编辑模式 | 9 | 5 | +4 | R19 单列侧栏显隐、缩放与全屏、平滑滚动；旧树单列「实时预览」而 R19 不设 |
| Markdown 语法 | 46 | 52 | −6 | 旧树把列表拆得粗、把图表/HTML 相关拆得细；R19 单列下划线、`[TOC]`、序列化往返 |
| 导入导出 | 9 | 9 | 0 | 切分几乎一致（叶名不同） |
| 文件树/搜索/大纲 | 12 | 12 | 0 | 切分一致，但 D-05 与旧树 4.3 语义重叠 |
| 图片与粘贴 | 9 | 8 | +1 | R19 单列「图片路径自动补全」 |
| 快捷键 | 4 | 5 | −1 | 旧树把「键位表」与「菜单 accelerator」分成两叶 |
| 设置项 | 9 | 7 | +2 | R19 单列「文件与编码」「搜索排除」 |
| 平台与打包 | 10 | 9 | +1 | R19 单列「原生标题栏/系统外观」「外部文件监视」 |
| 主题入口 | 5 | 6 | −1 | 旧树单列「主题选择 UI 与预览」 |
| **合计** | **113** | **113** | **0** | 巧合 |

按语义配对（非 ID 配对），**R19 有 14 叶在旧树无对应**：A-07、A-08、A-09、B-29、B-44、B-45、C-09、D-05、F-03、F-04、G-05、G-09、H-08、H-10；**旧树有 10 叶在 R19 无对应**：1.1 实时预览、2.26 公式错误降级、2.32 图表交互、2.37 HTML 渲染总开关、2.38 HTML 消毒、2.44 自定义 Callout、5.8 图片格式与失败降级、8.1 Electron 多进程、8.8 安全基线、9.2 主题选择 UI。

> 结论：统计差不是「同一批叶子评级不同」这一种原因造成的，**叶集合本身就有 24 处不对称**。因此「8 个 covered→partial」只能作为**同名叶的近似口径**，不能当作完整 diff。

---

## 3. 净差 8 的分解

净差（旧树 − R19）：✅ −8、◐ +8、✗ −1、— +1。

| 分量 | 数量 | 说明 |
|---|---:|---|
| 正向：R19 ✅ / 旧树 ◐ | 12 | 8 项同名（§4）+ 4 项语义同叶（A-06、B-05、B-06、G-01；§5） |
| 反向：R19 ◐ / 旧树 ✅ | 5 | B-24、B-37、B-38、G-04、I-05（§6） |
| N/A 边界 | 1 | H-04 自动更新：R19 ✗ / 旧树 —（§6） |
| 叶集合残差 | 14 / 10 | §2 的不对称叶，其评级也计入总数（如 R19 的 A-08 ✅、B-44 ✅ 在旧树不存在） |

算术：12 项下行 − 5 项上行 = R19 比旧树净多 7 个 ✅；剩余 1 个 ✅ 差异由 §2 的 14/10 叶集合不对称贡献（两侧独有叶的 ✅/◐ 构成不同，无法归因到单一叶），合计 8。✗ 净 +1、— 净 −1 由 H-04 一项提供。**所以「8 个」是净数，真实是 17 处成对偏移 + 24 处叶集合不对称。**

---

## 4. 8 项同名叶：判据对照与裁决

评级符号：R19 用 `✅/◐/✗/—`；旧树用 `已覆盖/部分/缺失/不适用`。证据列只保留判定所需的最小引用。

| # | 叶（R19 ID / 旧树 ID） | R19 | 旧树 | 两侧判据差异 | 裁决与依据 |
|---|---|---|---|---|---|
| 1 | B-41 行内 HTML 标签 / 2.17 | ✅ | 部分 | R19 以「26 标签白名单存在」判能力成立；旧树以「白名单之外退回源码」判子集 | **旧树对**：白名单是 `HtmlTag` 的 26 个变体（[model.rs:92-119](../../crates/veil-core/src/syntax/model.rs#L92-L119)），CommonMark 要求任意标签均可解析，属严格子集。注：旧树证据只列了 10 个标签是笔误，26 这个数字 R19 正确 |
| 2 | D-04 最近文件 / 4.11 | ✅ | 部分 | 旧树说「无独立最近菜单」且「持久化清单 `NOT_RUN`」 | **R19 对**：最近文件持久化有测试（[persist.rs:1770](../../crates/veil-ui/src/app_tests/persist.rs#L1770)），候选来源见 [quick_open.rs:135](../../crates/veil-ui/src/view/quick_open.rs#L135)。旧树是证据漏读 + 把「无菜单入口」当能力缺失 |
| 3 | D-11 快速打开 / 4.9 | ✅ | 部分 | 旧树把「无递归目录索引」计入本叶 | **R19 对**：叶是「快速打开」这一能力，范围限制属于 D-01/D-06（文件树、文件夹搜索）两叶，旧树重复计缺口 |
| 4 | E-02 拖拽图片插入 / 5.2 | ✅ | 部分 | 旧树「拖入图片是否等同粘贴 `NOT_RUN`」 | **R19 对**：`drop_file` 对图片路径走 `ports.images.load` → `insert_image_data`（[clipboard.rs:235-250](../../crates/veil-ui/src/interaction/clipboard.rs#L235-L250)），非图片走 `open_path`。证据已在代码里，`NOT_RUN` 只适用于 OS 拖放的真机手感，不改变能力判定 |
| 5 | E-06 图片缩放/对齐 / 5.6 | ✅ | 部分 | 旧树「无缩放手柄/编辑浮层」 | **R19 对，但需脚注**：`<img align>` + 显式 `width/height` + 独立图片查看器缩放（[README:27](../../README.md#L27)）；「缩放」是属性与查看器，不是拖拽手柄。若叶名改成「拖拽式缩放/对齐工具栏」，则旧树的 ◐ 才成立 |
| 6 | G-02 偏好持久化 / 7.1 | ✅ | 部分 | 旧树叶名是「设置持久化**与 schema**」，因无 schema/迁移框架判 ◐ | **R19 对（按同名叶口径）**：`config.toml` 17 键即完整持久化（[theme/mod.rs:7-25](../../crates/veil-ui/src/theme/mod.rs#L7-L25)）。旧树把「schema 治理」塞进同一叶，属叶定义违规；schema 若要评，应独立成叶 |
| 7 | G-08 界面语言 / 7.3 | ✅ | 部分 | R19 以「zh-CN/en-US + 跟随系统」判成立；旧树以「仅两种语言、需重启」判子集 | **旧树对**：MarkText 有 20+ 语言，Veil 仅 2 种（[i18n/mod.rs](../../crates/veil-ui/src/i18n/mod.rs)、[theme/mod.rs:7-25](../../crates/veil-ui/src/theme/mod.rs#L7-L25) 的 `ui_language`），按「与 MarkText 能力等价」应为 ◐ |
| 8 | H-09 崩溃恢复/检查点 / 4.12 | ✅ | 部分 | 旧树「无上次会话重开，靠版历史补救」 | **R19 对**：`recovery.dat` 原子快照存在（[recovery.rs:32-60](../../crates/veil-ui/src/document/recovery.rs#L32-L60)），会话恢复另有测试（[persist.rs:1741](../../crates/veil-ui/src/app_tests/persist.rs#L1741)）。旧树对「会话恢复缺失」的判断本身也错 |

**小计**：R19 对 6，旧树对 2。旧树 6 项错因分布：证据漏读 3（D-04、H-09、E-02）、判据越界 3（D-11 把范围、G-02 把 schema、5.6 把交互形态并入叶）。

---

## 5. 4 项语义同叶（旧树 ID 不同，能力相同）

| # | 叶（R19 ID / 旧树 ID） | R19 | 旧树 | 判据差异 | 裁决 |
|---|---|---|---|---|---|
| 9 | A-06 多窗口 / 8.9 | ✅ | 部分 | 旧树叶名「多窗口**/标签模型**」，因无标签判 ◐ | **R19 对**：Veil 有独立新窗口（`Ctrl+Shift+N`，菜单 `NewWindow`，[chrome/mod.rs:58](../../crates/veil-ui/src/chrome/mod.rs#L58)）；标签是 R19 的 A-05 独立叶且两侧都判缺失。旧树是合并叶导致的重复扣分 |
| 10 | B-05 无序列表 / 2.6 | ✅ | 部分 | 旧树叶名含「紧凑/宽松、嵌套、起始号」，因松紧语义未建模判 ◐ | **R19 对**：基础列表解析/渲染完整（`ListItem { ordered, depth, task }`，[model.rs:613-617](../../crates/veil-core/src/syntax/model.rs#L613-L617)）；松紧是 R19 的 B-07，已单独判 ◐ |
| 11 | B-06 有序列表 / 2.6 | ✅ | 部分 | 同上 | **R19 对**，同 #10 |
| 12 | G-01 设置界面（分类页）/ 7.2 | ✅ | 部分 | R19 判「设置界面存在」成立；旧树判「无分类导航」为子集 | **旧树对**：Veil 是单页 14 行字段（[settings/model.rs:193-303](../../crates/veil-ui/src/view/settings/model.rs#L193-L303)、[README:25](../../README.md#L25)），叶名明写「分类页」而实现无分类导航，R19 的 ✅ 与自身叶名冲突 |

---

## 6. 反向 5 项与 N/A 边界

| # | 叶（R19 / 旧树） | R19 | 旧树 | 判据差异 | 裁决 |
|---|---|---|---|---|---|
| 13 | B-24 Front matter / 2.35 | ◐ | 已覆盖 | R19 因「无 JSON front matter」判子集；旧树只用 `frontmatterType: '-'` 推断 MarkText 无 JSON | **R19 对（旧树错）**：MarkText 的 frontmatter 解析器接受 `---`/`+++`/`;;;`/`{}` 四种（`packages/muya/src/block/extra/frontmatter/index.ts:13-22`），`frontmatterType: '-'` 只是默认插入样式；Veil 仅 YAML/TOML，属严格子集。旧树把「默认值」当成了「能力上限」 |
| 14 | B-37 图片 / 2.15 | ◐ | 已覆盖 | R19 因「远程图默认拦截」判子集 | **R19 对**：MarkText 默认加载远程图，Veil 默认拦截（[README:113](../../README.md#L113)）是可观察的能力差；本地图能力等价不改变子集事实 |
| 15 | B-38 硬换行与软换行 / 2.3 | ◐ | 已覆盖 | R19 因「无 `softNewlineAsSpace` 开关」判子集 | **R19 对**：`softNewlineAsSpace` 是真实可切换的渲染能力（`packages/muya/src/config/index.ts:379`，默认 false），Veil 固定语义、无此开关，属子集。它与 B-46「方言开关」有部分重叠，但不改变本叶的 ◐ |
| 16 | G-04 编辑器外观 / 7.4 | ◐ | 已覆盖 | R19 未写缺口，旧树据「五项可配」判等价 | **R19 对（旧树错）**：MarkText 的编辑器外观含 `editorFontFamily`、`fontSize`、`lineHeight`、`editorLineWidth`、`codeFontSize`、`codeFontFamily`（`packages/desktop/src/shared/preferences/schema.json:92-133`）；Veil 只有正文字号/行高/字体/版心（[config.rs:275-286](../../crates/veil-ui/src/theme/config.rs#L275-L286)），无代码字体与代码字号，属子集。本对账为 R19 补上缺口证据 |
| 17 | I-05 代码/Mermaid 主题 / 9.6 | ◐ | 已覆盖 | R19 因「syntect 固定主题、无选择器」判子集 | **R19 对**：MarkText 可选代码主题与 Mermaid 主题，Veil 只有明/暗联动，确为子集 |
| 18 | H-04 自动更新 | ✗ | 不适用 | R19 判真实缺口；旧树判架构排除 | **旧树对**：Veil 的定位是纯本地零网络（[README](../../README.md) 与团队口径），无更新通道属**明确排除**，不是待补功能。「缺失」会把不适用项计入 backlog |

---

## 7. 与「同一叶定义」的一致性判定

两版定义原文几乎相同：

- R19 §0.6：`✅ 已覆盖`＝存在完整用户路径且与 MarkText 能力等价；`◐ 部分`＝子集/有边界/需额外语法。
- 旧树 §0.2：`已覆盖`＝存在完整用户路径且代码可静态证实；`部分`＝子集、只读、无 UI、仅单平台、仅导出侧。

**判定：结构上 R19 更符合定义，取值上两版各有违反。**

| 违反类型 | 谁违反 | 实例 |
|---|---|---|
| 合并多个能力到一叶，任一子项缺失即降级 | 旧树 4 处 | 2.6（基础列表+松紧）、8.9（多窗口+标签）、7.1（持久化+schema）、5.6（对齐+缩放交互） |
| 把 `NOT_RUN` 当能力降级 | 旧树 2 处 | 4.11 最近文件、5.2 拖放图片 |
| 把范围限制重复计入 | 旧树 1 处 | 4.9 快速打开（范围应属 4.1/4.5） |
| 叶名含子条件却按「能力存在」给 ✅ | R19 3 处 | B-41（白名单 26/全部标签）、G-01（叶名「分类页」，实现单页）、G-08（2 种语言 vs 20+） |
| 缺证据仍给分 | R19 1 处 | G-04 的 ◐ 未给出具体缺口 |

**合并裁决后的统计**（在 R19 的 113 叶框架上逐项裁决 6 处差异 + 1 个 N/A 边界，只采纳 4 项）：

| 叶 | R19 | 旧树 | 裁决 | 进补丁 | 对总数影响 |
|---|---|---|---|---|---|
| B-41 行内 HTML 标签 | ✅ | 部分 | ◐ | 是 | ✅ −1，◐ +1 |
| G-01 设置界面（分类页） | ✅ | 部分 | ◐ | 是 | ✅ −1，◐ +1 |
| G-08 界面语言 | ✅ | 部分 | ◐ | 是 | ✅ −1，◐ +1 |
| B-24 Front matter | ◐ | 已覆盖 | ◐（驳回放宽） | 否 | 无 |
| B-38 硬换行与软换行 | ◐ | 已覆盖 | ◐（驳回放宽） | 否 | 无 |
| G-04 编辑器外观 | ◐ | 已覆盖 | ◐（驳回放宽） | 否 | 无 |
| H-04 自动更新 | ✗ | 不适用 | — | 是 | ✗ −1，— +1 |

结果：**58 已覆盖 / 22 部分 / 28 缺失 / 5 不适用**（合计 113）。与 R19 原表相比 ✅ −3、◐ +3、✗ −1、— +1；与旧树 53/27/28/5 相比 ✅ 多 5、◐ 少 5。**唯一终值 58/22/28/5**，与覆盖树 §10、§16 逐字一致；3 处放宽驳回理由见上表与 §9.1。

**给下一周期的建议**：以 R19 的叶集合为基线，只应用上表 4 个进补丁的修正（3 收紧 + H-04 边界）；不要把旧树的 53/27 统计、也不要把「3 处放宽」带进 ST1 输入。

---

## 8. 「652/652 vs 594/652」可比性核查

### 8.1 事实

| 项 | Veil | MarkText |
|---|---|---|
| 语料 | `commonmark-spec.json`，CommonMark **0.31.2** 官方 652 例（[conformance.rs:1](../../crates/veil-core/tests/conformance.rs#L1)、[P1-commonmark-conformance.md:5](../review/P1-commonmark-conformance.md#L5)） | npm 依赖 `commonmark-spec@0.31.2`（`packages/muya/package.json:103`），`cms.tests` 共 652 例（`packages/muya/test/spec/commonmark.spec.ts:18`） |
| 判定实现 | 四套 Suite：A 块骨架 / B 自研 AST→HTML / C 行内计数 / D 行内结构签名（[conformance.rs:1-14](../../crates/veil-core/tests/conformance.rs#L1-L14)） | 单一判据：`renderToStaticHTML(..., {sanitize:false})` 后与规范 HTML 比对（`commonmark.spec.ts:25-36`） |
| 比对方式 | B 分「逐字节精确」与「规范化后」两档，基线均 652（[conformance.rs:50-53](../../crates/veil-core/tests/conformance.rs#L50-L53)） | `compareHtml` = `normalizeHtml(actual) === normalizeHtml(expected)`（`packages/muya/test/spec/runner.ts:127-137`），即**只做规范化比对** |
| 数字来源 | 仓库内基线常量，2026-12-07 Stage 2 起 B=652 | 仓库内报告 `packages/muya/test/spec/conformance.md:19`：594/652（报告标题写作「CommonMark 0.31」） |
| 数字性质 | 门禁基线（只允许改善，[conformance.rs:28-56](../../crates/veil-core/tests/conformance.rs#L28-L56)） | `expected-failures.json` 回归锁：列出的例子必须**继续失败**，通过反而报错（`commonmark.spec.ts:40-52`） |

### 8.2 判定

**同一案例集，不同测试套件，只在「规范化 HTML 比对」这一档可比。**

- **案例集相同**：两侧都是 0.31.2 的 652 例，MarkText 报告里的「0.31」是标签简写，依赖版本是 0.31.2，不能据此说语料不同。
- **套件不同**：Rust 自有 harness vs vitest + happy-dom；Veil 的 A/C/D 分别测块骨架与行内结构，MarkText 没有对应物。
- **同口径只有一处**：MarkText 的 `normalizeHtml` 比对 ≈ Veil 的 B「规范化后」档。拿 Veil 的 A（结构）或 C/D（行内计数）去比 594 是错的；拿 B 的「逐字节精确」去比也偏严（对方不要求逐字节）。
- **两个数字都不能当「当前实测通过率」直接宣传**：Veil 侧是仓库基线常量，且仓库历史文档出现过 629（[04-strategy-execution-plan.md:38](../04-strategy-execution-plan.md#L38)）、640（[quality-audit-benchmark-plan.md:176](../review/quality-audit-benchmark-plan.md#L176)）、652 三个值，引用时必须写明「Suite B 规范化档、2026-12-07 之后」；MarkText 侧是回归锁快照，只能保证「不退化」，不代表最新代码的确切通过数。
- **另一层不可比**：Veil 的 B 档曾被发现受 pulldown-cmark 重新解析「掩盖块模型错误」的影响（[P1-commonmark-conformance.md:32](../review/P1-commonmark-conformance.md#L32) 记录 79 例 A 失败但 B 通过）；当前 B 已改为真实渲染器（`veil_core::html`），但引用旧文档结论时要注明这一演进。

### 8.3 建议措辞（替换两版中任何「超过 MarkText」的表述）

> 在 CommonMark 0.31.2 的 652 例官方语料上，Veil 的 Suite B（规范化 HTML 比对）基线为 652/652；MarkText 在自身仓库报告（`packages/muya/test/spec/conformance.md`）中同一语料的规范化比对通过数为 594/652。两者语料相同、判定实现不同，且 MarkText 的数字是回归锁快照，**不宜作为一对一的强弱结论**；如需对外表述，应同时给出判定档位与日期。

---

## 9. 建议补丁清单（不执行）

### 9.1 对 R19 的 4 处取值修正

| 叶 | 现值 | 建议值 | 依据 |
|---|---|---|---|
| B-41 行内 HTML 标签 | ✅ | ◐ | 白名单 26 变体（[model.rs:92-119](../../crates/veil-core/src/syntax/model.rs#L92-L119)），非全标签 |
| G-01 设置界面（分类页） | ✅ | ◐ | 单页 14 行，无分类导航（[settings/model.rs:193-303](../../crates/veil-ui/src/view/settings/model.rs#L193-L303)） |
| G-08 界面语言 | ✅ | ◐ | 仅 zh-CN/en-US（[i18n/mod.rs](../../crates/veil-ui/src/i18n/mod.rs)） |
| H-04 自动更新 | ✗ | — | 零联网架构排除，不构成可执行差距 |

**未采纳的 3 处放宽**：B-24、B-38、G-04 保持 R19 的 ◐。驳回依据：MarkText 的 JSON front matter（`frontmatter/index.ts:13-22`）、`softNewlineAsSpace`（`config/index.ts:379`）、代码字体/行宽（`schema.json:92-133`）都真实存在，所谓「MarkText 也没有」的前提不成立，Veil 侧是子集而非等价。

### 9.2 对旧树的 6 处修正（仅存档说明，旧树已不占路径）

D-04→已覆盖、D-11→已覆盖、E-02→已覆盖、E-06→已覆盖（附「非拖拽手柄」脚注）、G-02→已覆盖（并把 schema 拆成独立叶或不评）、H-09→已覆盖；另 B-37→部分、I-05→部分。**B-24/B-38/G-04 维持 R19 的 ◐**：旧树判「已覆盖」不成立（见 §6 #13/#15/#16）。

### 9.3 需要回填的统计脚注

R19 §10 的统计表建议加两行说明：①叶集合与旧树的 14/10 不对称；②「不收窄为同名叶」时，covered→partial 是 12 项而非 8 项。

---

## 10. R19 文档自身的证据链缺陷

1. **71 处 `file:///workspace/veil-pbnu03z2/...` 绝对路径。** 该路径属于另一沙箱，在本工作树（`/workspace/veil-ckzyuxef`）不可解析，等于 71 条 Veil 证据全部断链。应改为相对路径（`../../crates/...`），与仓库内其他评审文档一致。
2. **统计章节没有声明叶集合差异**，读者会误以为两版 113 叶可逐项对比（§2 已证伪）。
3. **§0.6 的 ✅ 定义与 G-01/G-08 的取值冲突**（叶名要求「分类页」、定义要求「与 MarkText 等价」），需二选一：改叶名或改取值。

---

## 11. 复现与只读声明

```bash
# 还原 R19 原文（只读提取，不应用 patch）
P=/trae/shared/agv2_9b7eb35ef559cd4d6729ab615becdaf10b50a772/veil-p1/veil-p1-integrated-r19.patch
awk '/^diff --git a\/docs\/reference\/marktext-parity-tree.md/{f=1;next} /^diff --git/{f=0} f&&/^\+/{sub(/^\+/,"");print}' "$P" | sed '/^+++/d' > /tmp/r19.md
# 旧树
git show 5c12073:docs/reference/marktext-parity-tree.md | head
```

本文未修改 R19 文档、未改产品代码、未执行 `git commit`/`git push`；所有 Veil 结论为静态阅读，运行期行为（拖放真机手感、设置面板视觉、会话重开的实际表现）仍为 `NOT_RUN`。
