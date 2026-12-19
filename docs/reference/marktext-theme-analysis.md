# MarkText 主题系统拆解与 Veil 多主题决策

> **阶段**：下一周期 ST1 参照分析（Reference Analysis）。
> **结论性质**：只做参照拆解、成本量化与方案建议；不改代码，不 push，不创建或修改 release/tag。
> **对照版本**：Veil `7ca5f82`（v3.1.5，2026-12-14）；MarkText `b354187`（`0.25.0-dev`，2026-12-16）。
> **MarkText 证据基址**：下文 `packages/...` 路径均指
> `https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/` 下的文件与行号。
> **证据等级**：`B` 静态源码/数值可证；`C` 仓库文档或截图自述；`T` 官方公开资料；`I` 设计判断（附可测判据）；`NOT_RUN` 本沙箱无法验证。
> **阶段口径（R19 更正）**：`docs/pipeline/icm-project-pipeline.md` 已在 R19 树内，阶段为 **ST0–ST10**；初稿写「该文件在本工作区不存在」是合并前事实，现已失效。本文按该文档的 **ST1（事实基线与架构）**结构交付：参照拆解 → 成本量化 → 方案评估 → 推荐 → 证据与 NOT_RUN。

---

## 0. 结论摘要

### 0.1 一句话结论

**不吸纳 MarkText 式多套主题。** Veil 应把 Light / Dark / High Contrast 当作三个「显示模式」（同一套语义 token 的三种约束解），而不是三套皮肤；下一周期只补两个缺口：**高对比度显式可选**与**导出/打印主题合同**。第二套内置皮肤与用户 CSS 均推迟，且必须通过明确门禁。

### 0.2 关键数字

| # | 事实 | 数值 | 证据 |
|---|---|---:|---|
| 1 | MarkText 可选 UI 主题 | **33**（10 浅色 + 23 深色） | `B` [config.ts:5-41](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/theme/config.ts#L5-L41) |
| 2 | 每个 MarkText 主题的 CSS 变量 | **122** 个声明 | `B` [dark.theme.css:1-122](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/themes/dark.theme.css#L1-L122) |
| 3 | MarkText 主题 CSS 总量 | 32 个 UI CSS + 31 个 Prism CSS + 2 个导出主题；约 271,864 B | `B` 见 §1.1 |
| 4 | MarkText 主题测试 | **24** 个主题机制用例 / 33 套主题；另有 3 个组件用例 × 32 主题的按钮对比度回归；无截图金样 | `B` 见 §2.2 |
| 5 | 按 Veil 对比度口径复算 MarkText 常用配对 | **81 / 192 失败**；32/32 套主题至少 1 项失败；正文 7:1 口径 **10/32 失败**，4.5:1 口径 **3/32 失败** | `B` 本文 §2.2 复算 |
| 6 | Veil 单套 token 的显示模式 | **3** 模式 × **29** 个颜色值 = **87**；对比度面至少 **66** 个值（15 行 × 3 + 7 语法 × 3） | `B` [tokens.rs:248-290](../../crates/veil-ui/src/theme/tokens.rs#L248-L290)、[visual-contract.md:285-318](../design/visual-contract.md#L285-L318) |
| 7 | 新增 **1** 套 Veil 主题的边际成本 | +29 色值、+22 对比度值、+10 中性槽、+16 张截图（4 尺寸 × 4 DPI）、+22 个主题敏感合同复核实例 | `B/I` 见 §2.4 |
| 8 | 若照搬 33 套到 Veil 门禁下 | 957 色值、726 对比度值、528 张截图、最坏 9,735 份 HTML 金样 | `I` 见 §2.4 |

### 0.3 明确反对的两个极端

1. **反对「为了像 Typora/MarkText 而堆主题」。** 主题数量是内容生态，不是审美能力；MarkText 的 33 套主题没有换来 33 套可验证的对比度，反而带来 6 处注册表、14 个语言包和两套语法高亮体系。Veil 的差异化是像素契约、排版、单文件与离线，不是皮肤商店。`I`
2. **反对「以极简为借口拒绝浅色/深色/高对比」。** 这三者不是装饰皮肤，而是环境适配与系统集成：浅/深响应系统外观，高对比响应 Windows 高对比度。把它们砍掉会让 Win11 高对比用户直接不可读，也会违背已生效的视觉契约 §7。`B` [visual-contract.md:285-318](../design/visual-contract.md#L285-L318)、[theme_config.rs:76-94](../../crates/veil-ui/src/app/theme_config.rs#L76-L94)

> 边界：这里的「高对比」只承诺颜色对比度，不扩展到屏幕阅读器、键盘导航或其他无障碍工程；后者仍按项目既定边界处理（`docs/review/accessibility-scope-and-limits.md`）。`C`

### 0.4 关于「41 条视觉体验合同」的口径（R19 复核）

**结论：41 条不在 R19 仓库里，不能与本树契约混用。** `docs/design/visual-experience-contract.md` 在 R19 树内不存在；树内唯一的视觉事实源是 `docs/design/visual-contract.md`，实测 **49 条编号规则**，把 §6.2 的 10 步叠放顺序按 1 条计后为 **40 条可独立判定条款**。

本文初稿写作「grep 42 条 → 归并 41 条」，该口径已被 R19 实测推翻（42 不是当前计数，41 也不是本树条目数）。本文凡出现「41 条 / 22 条主题敏感 / 53.7%」的段落，均属于**外部 41 条口径**的引用或据此做的推断，已逐处标注；它们不是仓库事实，也不得作为门禁或验收依据。本树口径以 49 条编号规则 / 40 条可独立判定条款为准。详见附录 A。

---

## 1. MarkText 主题机制盘点

### 1.1 内置主题数量与类型

| 类别 | 数量 | 说明 | 证据 |
|---|---:|---|---|
| 可选 UI 主题 | **33** | 10 浅色 + 23 深色；`light` 是基础浅色，无独立 CSS | `B` [config.ts:5-41](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/theme/config.ts#L5-L41)、[menu/templates/theme.ts:10-45](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/templates/theme.ts#L10-L45) |
| UI 主题 CSS | **32** | 每个 122 个变量声明；`light` 由 `assets/styles/index.css` 的 `:root` 承担 | `B` [dark.theme.css:1-122](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/themes/dark.theme.css#L1-L122)、[index.css:1-90](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/styles/index.css#L1-L90) |
| Prism 代码主题 | **31** | 与 UI 主题近似 1:1；`material-dark` 复用 `dark` 的 Prism | `B` `packages/desktop/src/renderer/src/assets/themes/prismjs/` |
| 导出主题 | **3** | `default` + `academic` + `liber`；另可读取用户 `themes/export/*.css` | `B` [pdf.ts:2-3,57-75](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L2-L3)、[exportOptions.ts:73-90](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/exportSettings/exportOptions.ts#L73-L90) |
| 语言包 | **14** | 每个语言包有 33 个主题标签；共 38 个 `menu.theme` 键 | `B` `packages/desktop/static/locales/*.json`、`en.json:145-185` |

**类型判断**：MarkText 的 33 套是「社区调色板集合」，以浅/深二分组织；没有独立的高对比度主题，也没有「系统主题」这个第三套色板。系统跟随是**两个槽位**（`lightModeTheme` / `darkModeTheme`），不是第三套皮肤。`B` [preferences.ts:223-226](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L223-L226)

> 版本提示：这是 `main` 的 `0.25.0-dev`，不是旧发行版 `0.17.1`。旧版的 6 套主题分析不能直接套到当前代码。`B` `packages/desktop/package.json`、`git log -1`。
>
> 公开文档入口：MarkText Themes（`https://marktext.me/docs/themes`）与 Export Themes（`https://marktext.me/docs/export-themes`）；本文数值以源码为准，文档只作入口。`T` [README.md:138](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/README.md#L138)

### 1.2 CSS 变量与选择器组织

**组织方式**：每个主题是一段 `:root { ... }` 变量覆盖，加上少量组件选择器覆盖；基础样式在 `assets/styles/index.css` 定义默认浅色，主题文件只覆盖差异。`B` [index.css:1-90](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/styles/index.css#L1-L90)

静态统计（对 32 个 `.theme.css` 逐文件解析）：

| 指标 | 数值 | 说明 |
|---|---:|---|
| 每主题变量声明 | **122** | 32 × 122 = **3,904** 条 |
| 变量名并集 | **124** | 单主题 122，另有 2 个只在个别主题出现 |
| 含颜色字面量的声明 | **2,103** | 其余是 `var(...)` 别名或非颜色值 |
| 别名声明（`var(--...)`） | **1,644** | 约每主题 51 条；同一语义有 camelCase 与 kebab-case 两套名字 |
| 每主题选择器块 | **10–34**，平均 **15.5** | 32 主题共 **497** 块；`:root` 之外 **465** 块 |
| 选择器去重 | **44** | `.editor-tabs`、`.title-bar ...`、`.mu-float-wrapper`、`::-webkit-scrollbar`、任务列表 checkbox 等 |
| 仓库内未被消费的变量（以 `dark` 为例） | **21** | 静态扫描下限；动态拼接可能漏计 |
| 主题 CSS 体积 | **271,864 B** | 含 Prism 子目录，约 266 KiB |

**关键观察**：

1. **没有收敛的语义 token 层。** 122 个变量里大部分直接是组件/状态名（`--buttonPrimaryBgColorHover`、`--sideBarItemHoverBgColor`、`--floatShadow`），只有少量角色名（`--editorColor`、`--linkColor`）；每个主题必须填满全部 122 个，新增组件往往会新增变量。`B`
2. **两套命名系统并存。** 桌面端主题用 camelCase（`--editorColor`、`--codeBlockBgColor`），核心引擎 `@muyajs/core` 用 kebab-case（`--editor-color`、`--code-block-bg-color`），主题文件里再用别名把两套接起来。`B` [muya/index.css:14-45](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/muya/src/assets/styles/index.css#L14-L45)
3. **主题不只是颜色。** 每个主题还覆盖 10–34 个组件选择器，涉及标签栏、标题栏按钮、滚动条、任务列表 checkbox、Mermaid 预览等；三套主题甚至改了任务列表 checkbox 的形状。`B` 见 §1.2 统计
4. **主题预览只读 4 个变量。** `previews.ts` 只解析 `--editorBgColor`、`--editorColor`、`--themeColor`、`--codeBgColor` 四个值来画预览卡。也就是说，预览卡看起来正常，不能证明代码块、表格、侧栏、选区在真实编辑器中可读。`B` [previews.ts:1-20](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/theme/previews.ts#L1-L20)

### 1.3 用户自定义 CSS

- 偏好项 `customCss` 是一个字符串，默认空；设置页用 `<textarea>` 直接编辑。`B` [preferences.ts:223-226](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L223-L226)、[theme/index.vue:45-60](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/prefComponents/theme/index.vue#L45-L60)
- 注入方式是 `<style id="custom-styles">`，直接写入 `innerHTML`，没有解析、没有白名单、没有作用域限制。`B` [util/theme.ts:250-263](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L250-L263)
- 应用时机是 `app.vue` 对 `customCss` 的 `watch`，与主题切换同层；它加在主题样式之后，因此可以覆盖主题变量、组件样式甚至布局几何。`B` [app.vue:118-130](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/pages/app.vue#L118-L130)
- 它没有像内置主题那样被 `@media not print` 包裹，因此可能进入打印路径；而内置主题被明确排除在打印之外。这是不对称的，按行为推断属于风险而非设计承诺。`B` [util/theme.ts:47-49](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L47-L49)

**结论**：MarkText 的「用户 CSS」不是主题 token 覆盖，而是**任意 CSS 注入**。它给高级用户自由度，但也把像素、排版、导出与支持成本全部转嫁给应用。对 Veil 来说，这与「绘制层禁止裸数值」「像素排版契约」直接冲突。`I`

### 1.4 主题切换与持久化

- 偏好键：`theme`、`followSystemTheme`、`lightModeTheme`、`darkModeTheme`、`customCss`。`B` [preferences.ts:223-226](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/store/preferences.ts#L223-L226)
- 持久化文件：`preferences.json`；`PreferenceFile.update` 原子写（`write-file-atomic`），非法文件只读保留。`B` [preferenceFile.ts:70-110](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/preferences/preferenceFile.ts#L70-L110)
- 切换入口：菜单「主题」与设置页都发 `set-user-preference`，最终更新同一个偏好。`B` [menu/actions/theme.ts:1-10](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/menu/actions/theme.ts#L1-L10)
- 应用方式：`addThemeStyle` 用一个 **33 分支的 `switch`** 选择主题 CSS，再拼上对应的 Prism CSS；同时给 `<body>` 加/移除 `dark` 类，并给 CodeMirror 加 `cm-s-default` / `cm-s-one-dark` / `cm-s-railscasts` 三选一。`B` [util/theme.ts:57-190](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L57-L190)
- 启动首帧：`themeBackgroundColors` 用 32 条映射在窗口创建前画主题底色，避免白闪；未登记主题按 dark/light 回退。`B` [common/theme.ts:41-88](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/common/theme.ts#L41-L88)

**维护乘数**：新增一套主题至少要同步 **6 个注册表**：

| # | 注册表 | 位置 | 每新增一套的改动 |
|---|---|---|---|
| 1 | 设置页主题数组 | `prefComponents/theme/config.ts` | +1 条目 |
| 2 | 菜单浅/深分组 | `main/menu/templates/theme.ts` | +1 条目（还要决定浅/深） |
| 3 | 主题切换 `switch` | `renderer/src/util/theme.ts` | +1 `case` |
| 4 | 主题 CSS 导入/生成器 | `renderer/src/util/themeColor.ts` | +1 import、+1 生成函数 |
| 5 | 暗色分类与首帧底色 | `common/theme.ts` | 深色要进 `railscastsThemes` 或 `oneDarkThemes`；+1 背景色 |
| 6 | 语言包标签 | `static/locales/*.json` | 14 个语言包各 +1 标签 |

此外还有 Prism CSS、CodeMirror 映射、Mermaid 明暗映射。`B` [common/theme.ts:1-38](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/common/theme.ts#L1-L38)、[themes.spec.ts:1-100](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/test/e2e/themes.spec.ts#L1-L100)

### 1.5 深浅色与系统跟随

- 默认 `followSystemTheme: true`，浅色槽 `light`、深色槽 `dark`。`B` [preference.json:73-76](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/static/preference.json#L73-L76)
- 启动时读 `nativeTheme.shouldUseDarkColors`，若系统态与当前主题分类不一致，就切到对应槽。`B` [app/index.ts:190-220](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/app/index.ts#L190-L220)
- 监听 `nativeTheme.on('updated')`，系统变化时按槽切换并写回 `theme`。`B` [app/index.ts:270-285](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/app/index.ts#L270-L285)
- 暗色分类是**硬编码的 23 个 id**（22 个 railscasts + 1 个 one-dark）；`isDarkThemeId` 同时驱动 body 的 `dark` 类、CodeMirror 类、Mermaid 明暗。新增深色主题若忘记登记，会被当成浅色：图标、Mermaid、CodeMirror 都可能错。`B` [common/theme.ts:1-38](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/common/theme.ts#L1-L38)
- **没有高对比度模式**：原生主题源只有 `system` / `light` / `dark` 三值，没有 HC；系统高对比度不参与主题选择。`B` [nativeTheme.ts:3-22](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/main/app/nativeTheme.ts#L3-L22)

### 1.6 导出/打印是否继承主题

**不继承。** 这是 MarkText 主题系统最重要的边界：

1. 所有 UI 主题样式都被 `patchTheme` 包进 `@media not print`，打印时整段不生效。`B` [util/theme.ts:47-49](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L47-L49)
2. 打印样式 `printService.css` 强制 `html, body { background: #ffffff !important; }`，并隐藏编辑器，只显示 `article.print-container`。`B` [printService.css:1-30](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/assets/styles/printService.css#L1-L30)
3. PDF 导出另有一套主题：`default` / `academic` / `liber`，以及用户目录 `themes/export/*.css`；它和当前 UI 主题无关。`B` [pdf.ts:57-75](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/pdf.ts#L57-L75)、[exportOptions.ts:73-90](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/components/exportSettings/exportOptions.ts#L73-L90)
4. HTML 导出走 `github-markdown-css + KaTeX + Prism` 的独立文档壳，不读取当前 UI 主题。`B` [exportHtml.ts:1-12](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/exportHtml.ts#L1-L12)
5. 例外：`customCss` 没有被 `@media not print` 包裹，可能漏进打印；但这是用户注入的任意 CSS，不是主题继承。`B` [util/theme.ts:250-263](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L250-L263)

**对本分析的直接影响**：MarkText 的 33 套主题不需要对 33 × 3 种导出组合负责，因为打印/导出根本不继承；代价是「编辑时看到的」和「打印出来的」是两套审美。Veil 当前相反：`ExportStyle::from_theme(&theme)` 让导出继承当前主题，这是单套 token 架构的优势，不能在引入多主题时丢掉。`B` [theme_config.rs:44-53](../../crates/veil-ui/src/app/theme_config.rs#L44-L53)

### 1.7 主题与语法高亮的耦合

MarkText 有**两套代码高亮**，耦合方式不同：

| 场景 | 引擎 | 主题映射 | 覆盖 |
|---|---|---|---|
| 源码模式 | CodeMirror | 只有 3 类：`cm-s-default` / `cm-s-one-dark` / `cm-s-railscasts` | 22 个深色主题共用 railscasts，1 个用 one-dark，其余用 default |
| 渲染态代码块 | Prism | 31 个 `prismjs/<theme>.theme.css`，每份约 35 个 `.token.*` 选择器 | 与 UI 主题近似 1:1 |
| Mermaid | Mermaid | `resolveMermaidTheme` 只分 light/dark 二元 | 只取明暗，不取具体主题 |
| 启动首帧 | Electron 窗口底色 | 32 条手工背景色映射 | 每主题一条 |

证据：`B` [util/theme.ts:57-60,174-190](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/theme.ts#L57-L60)、[themeColor.ts:1-63](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/renderer/src/util/themeColor.ts#L1-L63)、[common/theme.ts:36-38](https://github.com/marktext/marktext/blob/b35418715b83cc1f83b66014a1d12c52886966fb/packages/desktop/src/common/theme.ts#L36-L38)

**结论**：MarkText 的「主题」不等于「语法高亮主题」。源码模式只有 3 套，渲染态有 31 套；同一套主题在两种模式下可能不一致。Veil 目前是单一 `SyntaxColors`（7 个 token），屏幕、HTML、PDF 同源，这是应保留的架构优势。`B` [tokens.rs:8-18](../../crates/veil-ui/src/theme/tokens.rs#L8-L18)、[visual-contract.md:21-38](../design/visual-contract.md#L21-L38)

### 1.8 机制小结：MarkText 的「主题」是什么

- 它是一套**CSS 变量皮肤**：122 个变量 + 10–34 个组件覆盖；不是收敛的语义 token 系统。
- 它是一个**内容库**：33 套社区调色板，靠数量满足偏好；不是可验证的质量矩阵。
- 它的**切换很轻**（换一段 CSS），但**维护很重**（6 个注册表、14 个语言包、两套语法高亮）。
- 它的**导出不继承**，所以编辑与纸面是两套审美。
- 它**没有高对比度模式**，系统高对比度用户没有专门色板。

这五点决定了：可以学它的「系统跟随 + 双槽」交互，不能学它的「33 套皮肤 + 任意 CSS」架构。`I`

---

## 2. 成本量化：多一套主题到底多多少

### 2.1 计量口径

本文把「一套主题」定义为：**在不改变几何、排版、图标形状的前提下，完整替换一套颜色语义**。Veil 的 `Theme` 结构有 22 个颜色字段 + 7 个语法 token = **29 个颜色值**；`ExportStyle` 另有 8 个颜色值（从 `Theme` 派生）。`B` [tokens.rs:248-290](../../crates/veil-ui/src/theme/tokens.rs#L248-L290)、[tokens.rs:495-580](../../crates/veil-ui/src/theme/tokens.rs#L495-L580)

成本分四层：

1. **token 维护**：29 个颜色值 + 10 个中性 surface 槽 + 7 个语法 token。
2. **对比度校验**：视觉契约 §7 的 15 行 × 3 主题 = 45 个呈现值；语法 7 token × 3 = 21 个；合计至少 **66** 个值。`B` [visual-contract.md:285-318](../design/visual-contract.md#L285-L318)
3. **金样/截图**：4 DPI × 4 逻辑尺寸 × 内容夹具；按 1 个夹具算，每主题 **16** 张。
4. **合同复核**：外部 41 条口径中约 **22 条**与主题颜色相关（该口径不在本树；按本树 40 条重算未执行，属**推断**），需要逐主题重新取证；其余 19 条（字阶、线宽、叠放顺序、图标几何等）不变。

### 2.2 MarkText 的现状成本（33 套）

| 项目 | 数值 | 说明 |
|---|---:|---|
| UI 主题 | 33 | 10 浅 + 23 深 |
| 每主题变量 | 122 | 32 个 CSS 文件共 3,904 条声明 |
| 每主题组件覆盖 | 10–34 块，平均 15.5 | 32 主题共 497 块 |
| Prism 文件 | 31 | 每份约 35 个 token 选择器 |
| 语言标签 | 33 × 14 = **462** | 14 个语言包 |
| 注册表 | **6** | 见 §1.4 |
| 主题机制测试 | **24** | 4 e2e + 4 背景色 + 9 样式注入 + 4 native + 3 Mermaid |
| 绝对对比度矩阵 | **0** | 没有「33 主题 × 15 行」的矩阵 |
| 截图金样 | **0** | `themes.spec.ts` 只有 class/颜色断言，没有 `toHaveScreenshot` |
| 定向对比度回归 | 3 个组件用例 × 32 主题（另有 1 个 setup 用例） | `empty-state-button-contrast.spec.ts` 只测 3 个空态按钮，且是「不低于主按钮」的相对口径，不是 WCAG 绝对门禁 |

**复算结果**（按 Veil 的 WCAG 口径，对 6 个 4.5:1 配对 × 32 主题 = 192 个组合；另补 1 行正文 7:1 作参考）：

| 配对 | 目标 | 失败数 | 失败主题示例 |
|---|---:|---:|---|
| 正文 `--editorColor` / `--editorBgColor` | 7:1（Veil 正文，仅补充） | **10 / 32** | ulysses 2.89、material-dark 4.10、solarized-light 4.13 |
| 正文 `--editorColor` / `--editorBgColor` | 4.5:1（最低可读） | **3 / 32** | material-dark 4.10、solarized-light 4.13、ulysses 2.89 |
| 链接 `--linkColor` / 页面底 | 4.5:1 | **8 / 32** | ayu-light 2.79、everforest-light 3.13、ulysses 3.49 |
| 代码正文 `--codeBlockColor` / 代码底 | 4.5:1 | **4 / 32** | graphite 2.01、ulysses 1.50、solarized-light 3.64 |
| 引用文字 `--blockquoteTextColor` / 页面底 | 4.5:1 | **18 / 32** | solarized-light 2.16、ulysses 2.05、rose-pine-dawn 2.72 |
| 侧栏次要文字 `--sideBarTextColor` / 侧栏底 | 4.5:1 | **31 / 32** | solarized-light 1.82、solarized-dark 1.91、ulysses 1.76 |
| 60% 次要文字 `--editorColor60` / 页面底 | 4.5:1 | **17 / 32** | solarized-light 2.16、ulysses 2.41、one-dark 3.02 |
| **4.5:1 口径合计** | — | **81 / 192** | **32/32 套主题至少 1 项失败**；正文 7:1 行不计入 81 |

> 口径说明：MarkText 自己没有声明这些目标；上表是「如果把这些调色板搬进 Veil 的契约，会怎样」。侧栏/引用/60% 文字按 Veil 的次要文字 4.5:1 计算；若按 MarkText 的实际设计意图，可能允许更低，但这正说明它没有可对外的统一质量承诺。`B/I` 复算脚本见附录 B。

**结论**：MarkText 用 33 套主题换来了广度，但没有换来「每套都可读」的保证。它的测试策略是「关键回归 + 组件抽查」，不是「全主题矩阵」。这不是可以照搬的质量模型。`B`

### 2.3 Veil 现状（3 模式 / 单套 token）

| 项目 | 数值 | 证据 |
|---|---:|---|
| 显示模式 | 3：Light / Dark / HC | `B` [tokens.rs:339-449](../../crates/veil-ui/src/theme/tokens.rs#L339-L449) |
| 每模式颜色值 | 29（22 角色 + 7 语法） | `B` [tokens.rs:248-290](../../crates/veil-ui/src/theme/tokens.rs#L248-L290) |
| 总颜色值 | 87 | `B` 3 × 29 |
| 中性 surface 槽 | 10 × 3 = 30 | `B` `bg` / `chrome_bg` / `code_bg` / `table_head_bg` / `popup_bg` / `modal_bg` / `grid` / `chrome_border` / `border_strong` / `thumb` |
| 对比度值 | 至少 66（45 + 21） | `B` [visual-contract.md:285-318](../design/visual-contract.md#L285-L318) |
| 主题相关测试 | 53（14 主题色板 + 8 配置 + 16 矩阵 + 15 令牌） | `B` [theme/tokens.rs:583-975](../../crates/veil-ui/src/theme/tokens.rs#L583-L975)、[theme_matrix_tests.rs:1-650](../../crates/veil-ui/src/theme_matrix_tests.rs#L1-L650) |
| 主题断言 | 158（84 + 74） | `B` `grep -c assert` |
| 主题相关截图 | 49 张（含 dark/HC/Mermaid dark） | `C` `docs/qa/evidence/` |
| HTML 金样 | 295 份，未按主题分目录 | `C` `docs/qa/golden/html/` |
| DPI 证据 | 100 / 125 / 150 / 200% 各 1 张 | `C` `docs/qa/evidence/assisted-2026-11-27/dpi-{100,125,150,200}.png` |
| 视觉像素硬门禁 | 无；`D1/D3 视觉截图项` 保持 PARTIAL | `C` [quality-baseline:94](../qa/quality-baseline-2026-12-07.md#L94) |

**判定**：Veil 的成本不在「颜色值多」，而在「对比度 + 合同 + 截图」的验证面。29 个颜色值本身只占几十字节；真正贵的是每个颜色都要在 3 种模式、4 档 DPI、导出/打印、表格/代码/浮层等组合里被证明。`B/I`

### 2.4 新增 1 套 Veil 主题的边际成本

假设新主题遵守「只换颜色、不改几何」，且沿用同一套 29 个语义槽：

| 成本项 | 现 3 模式 | 加 1 套 | 边际增量 | 备注 |
|---|---:|---:|---:|---|
| 颜色值 | 87 | 116 | **+29（+33%）** | 22 角色 + 7 语法 |
| 中性 surface 槽 | 30 | 40 | **+10** | 灰阶登记表逐项落表 |
| 语法 token | 21 | 28 | **+7** | 屏幕/HTML/PDF 同源 |
| 对比度值 | 66 | 88 | **+22** | 15 行 + 7 语法 |
| 半透明/叠加态 | 15–18 | 20–24 | **+5–6** | `sel` / `hover` / `mark` / `kbd` / 压暗 |
| 主题测试 | 53 | 55–57 | **+2–4** | 新模式专属回归 |
| 主题断言迭代 | 158 | 183–208 | **+25–50** | 现有 3 模式循环按 4 模式重跑 |
| 截图（1 夹具） | 48 | 64 | **+16** | 4 尺寸 × 4 DPI |
| 截图（3 夹具） | 144 | 192 | **+48** | 内容夹具越多，线性增长 |
| HTML 金样 | 295 | 590 或 295 | **+295 或 0** | 若金样参数化则翻倍；若不参数化，新主题导出未验证 |
| 主题敏感合同复核实例 | 66（22×3） | 88（22×4） | **+22** | 见 §2.5 |
| 跨平台组合 | 12 | 16 | **+4** | 仅 Win11；若 macOS/Linux 加入则 ×3 |
| i18n 标签 | 3 | 4 | **+1 × 2 语言** | 中文/英文 |
| 配置/菜单分支 | 3 | 4 | **+1 每个入口** | 菜单、设置、状态提示 |

**如果照搬 MarkText 的 33 套到 Veil 门禁下**：

| 项目 | 33 套的规模 | 相对现 3 模式 |
|---|---:|---:|
| 颜色值 | 957 | 11.0× |
| 对比度值 | 726 | 11.0× |
| 截图（1 夹具） | 528 | 11.0× |
| HTML 金样（参数化） | 9,735 | 33× |
| 主题敏感合同复核 | 726 | 11.0× |

这还没有算 33 套主题各自的命名、默认值、迁移、支持与「哪套是品牌默认」的争论。**主题数量线性增长，验证成本也线性增长；但用户价值不是线性的。** `I`

### 2.5 对照外部「41 条视觉体验合同」：哪些要重跑（外部口径，非本树计数）

下表按**外部 41 条口径**归类，不是对 R19 树内契约的计数（本树为 49 条编号规则 / 归并后 40 条）。表内章节数只在该外部文档内自洽，引用时必须保留「外部口径/推断」标注：

| 契约章节 | 规则数 | 主题敏感？ | 新增主题要做什么 |
|---|---:|---|---|
| §1 色彩层级预算 | 5 | **是** | 检查 ≤3 类正文彩色、7 类语法色独立预算 |
| §2 灰阶与色相 | 7 | **是** | 10 个中性槽落表、色相族、B−R 上限、HC 派生、边框分离 |
| §3 字号与行高 | 3 | 否 | 不变（主题不改排版） |
| §4 线宽语义族 | 3 | 否 | 不变 |
| §5 alpha 阶梯 | 4 | **是** | 所有半透明色取离散档位 |
| §6 装饰白名单/叠放 | 5 | 否（结构不变） | 15 位结构不变；其中 6 位取主题色，需在颜色证据中复核，但不单独计合同 |
| §7 对比度矩阵 | 4 + 15 行 | **是** | 15 行 × 新主题；7 语法 token 另测 |
| §8 冻结量 | 4 项 | **部分** | `code_bg` 浅/深冻结；标题比值与 `QUOTE_RAIL` 不变 |
| §9 图标规则 | 6 | **部分** | 单色徽标的语义色取 `danger/muted/fg`，随主题变 |
| **合计** | **41** | **22 条（约 53.7%）** | 其余 19 条不随主题变 |

**可测判据**：新增一套主题的 PR 必须附一张「22 条主题敏感合同（外部口径，待按本树 40 条重算）」的逐条证据表；没有这张表，不得进入发布分支。`I`

### 2.6 金样/截图数量：现有证据与缺口

- 现有 **295** 份 HTML 金样在 `docs/qa/golden/html/`，目录只有一层，没有按 light/dark/HC 分目录；说明当前 HTML 金样是**单一样式基线**。`C`
- 现有 **92** 张 PNG 证据，其中 **49** 张文件名带 dark/theme/high-contrast；这些是阶段性证据，不是「3 主题 × 4 DPI × 4 尺寸」的系统矩阵。`C`
- 视觉契约/P0 提案给出的矩阵是 **4 逻辑尺寸 × 4 DPI × 3 主题**；按 1 个内容夹具算就是 **48** 张，正好与现有 49 张主题相关截图同量级。`C` [visual-contract.md:285-318](../design/visual-contract.md#L285-L318)
- 新增 1 套主题的最小完整证据是 **+16 张**（4 尺寸 × 4 DPI × 1 夹具）；若 3 个夹具则是 **+48 张**。`I`
- 若把 HTML 金样也按主题参数化，295 × 33 = **9,735** 份；这会拖垮评审，且大部分差异只是颜色。更合理的做法是「几何金样 1 套 + 颜色截图按主题 16 张 + 对比度矩阵计算」，而不是复制 HTML 金样。`I`

### 2.7 跨平台差异

| 维度 | MarkText | Veil |
|---|---|---|
| 渲染栈 | Electron/Chromium；CSS 主题跨平台共享 | winit + softbuffer 软件渲染 + cosmic-text；自绘 chrome，无 WebView |
| 已验证平台 | Windows/macOS/Linux（Electron 目标） | **仅 Windows x86_64**；Linux/macOS/ARM64 未验证 |
| 字体 | Chromium + 系统字体；有 Linux emoji 补丁 | 系统字体（Microsoft YaHei UI / Consolas / Segoe UI）；缺字回退链 |
| 主题差异 | 颜色 + 组件选择器；跨平台仍需字体/抗锯齿验证 | 主题只应改颜色；几何由 token 冻结，风险较低 |
| 每套主题的组合 | 3 OS × 4 DPI × 字体差异 | 1 OS × 4 DPI × 字体回退；未来 3 OS 则 ×3 |
| 额外系统集成 | `isDarkThemeId` 驱动 body/CodeMirror/Mermaid | `Theme.dark` 驱动标题栏/Mica；HC 读注册表 |

证据：`B` [README.md:21,80](../../README.md#L21)、[architecture-layering.md:23-48](../architecture-layering.md#L23-L48)、[theme.rs:127](../../crates/veil/src/platform/theme.rs#L127)；`C` [quality-baseline:1-15](../qa/quality-baseline-2026-12-07.md#L1-L15)

**结论**：MarkText 的 Chromium 把「渲染差异」收敛到一个引擎，但仍要处理平台字体与 emoji；Veil 的自绘管线把几何控制得更死，却把「每个主题 × 每档 DPI × 每种字体回退」的验证责任留给自己。多一套主题在 Veil 上不是「多一段 CSS」，而是**多一组必须真机取证的像素/对比度组合**。`B/I`

### 2.8 非数值成本

| 成本 | 说明 | 可测判据 |
|---|---|---|
| 审美一致性 | 33 套社区调色板会带来暖色、霓虹、暖灰，与 Veil §2「严格中性或单一冷调族」冲突；要么改契约，要么逐套驳回 | 每套主题的 `B−R`、色相族、正文彩色数可计算 |
| 品牌默认 | 哪套是默认？状态栏/官网/截图/文档全部要选一套；多套会让品牌识别变模糊 | 官网、README、安装器、首屏截图必须一致 |
| 支持 | 「这套主题在 150% 下表格线看不见」会成为支持工单；MarkText 的 81/192 失败就是前车之鉴 | 每套主题的支持工单数、对比度失败数 |
| 导出 | 若导出继承主题，33 套 × PDF/HTML/打印 = 99 种组合；若不继承，用户会问「为什么导出不是这个颜色」 | 导出截图/对比度矩阵覆盖 |
| 迁移 | 主题 id、配置值、语言标签、首帧底色、暗色分类都要迁移；改 id 会破坏用户配置 | 配置 round-trip 测试 |
| 体积 | 33 × 29 × 3 B ≈ 2.9 KB（纯 token）；CSS 式约 266 KiB；都不是主要成本 | 二进制增量 |

**第一性原理**：主题的边际字节成本几乎为零，边际**承诺成本**很高。每增加一套主题，就等于承诺「这套在 4 档 DPI、3 种表面、7 个语法 token、导出/打印、深/浅系统切换下都可读」。`I`

---

## 3. 方案与逐项评估

评分口径：1–5，5 最好（审美一致性/用户价值越高越好；维护/测试/分发风险越低越好）。

### 3.1 方案 A：单套 token + Light / Dark / High Contrast

**做法**：保持当前 `Theme` 单一来源；Light/Dark 跟随系统；HC 由共享锚点派生；导出继承当前主题；不增加第二套皮肤，不开放任意 CSS。

**优点**：

- 审美一致性最高：所有颜色受 §1 彩色预算、§2 灰阶/色相、§5 alpha 阶梯、§7 对比度矩阵约束。
- 维护最低：29 个颜色值 × 3 模式；新增/修改只动一处 token。
- 测试最低：53 个主题测试、158 条断言；已有门禁可复用。
- 导出天然一致：`ExportStyle::from_theme` 让屏幕/HTML/PDF 同源。
- 分发风险最低：无主题商店、无用户 CSS、无额外支持面。

**缺点**：

- 用户选择少；对「不喜欢冷调灰」的用户没有第二条路。
- HC 目前只在「跟随系统 + 系统 HC」时生效，不能显式选择（这是可修的缺口，不是方案缺陷）。
- 若竞品用「主题多」作为卖点，A 在功能清单上不占优。

**适用判据**：Veil 的核心用户是长时间写作的人，不是主题收藏者；只要 Light/Dark/HC 覆盖环境适配，A 就是正确默认。`I`

### 3.2 方案 B：有限内置主题（≤2 个语义变体）

**做法**：在 A 之上，只增加**语义变体**，不增加装饰皮肤。示例：`Paper`（当前冷调纸白/炭灰）+ `Graphite`（严格中性灰，去掉冷调偏移）。两者共用同一套几何、字阶、线宽、图标；只换 29 个颜色值。若未来做 OLED 纯黑或暖纸，必须先改 §2 色相规则并单独评审。

**优点**：

- 审美一致性仍可控：两套都从同一灰阶登记表取值，不引入暖色/霓虹/多色。
- 用户价值中等：给「冷调不适」的用户一个中性选择；比 33 套克制。
- 成本可算：+29 色值、+22 对比度值、+16 截图、+22 合同。
- 分发风险中等：菜单只多一项，不形成商店。

**缺点**：

- 仍然要维护 2 套 × 3 模式 = 6 个色板；对比度面翻倍。
- 第二套的「存在理由」必须可测（用户调研/支持工单），否则就是审美偏好。
- 若第二套允许改组件选择器/几何，就会破坏像素契约；必须禁止。
- 导出/打印组合从 3 变 6；若不做矩阵，就会重演 MarkText 的「主题多但没验证」。

**适用判据**：有明确证据表明「冷调偏移」是用户流失原因；且第二套通过全部 22 条主题敏感合同。`I`

### 3.3 方案 C：开放用户 CSS

这里必须区分两种 C：

| 子方案 | 内容 | 评价 |
|---|---|---|
| C1 任意 CSS | 像 MarkText 一样注入 `<style>`，用户可改颜色、字体、间距、边框、布局 | **反对**：直接破坏像素契约、导出/打印一致性、支持边界；Veil 无 WebView，自建 CSS 解析/级联成本极高 |
| C2 token 覆盖文件 | 用户只提供 29 个语义 token（+7 语法），JSON/TOML，schema 版本化，未知键报错，不改几何 | 可作为 P2 选项；不是「CSS」，是「配色方案」 |

**C1 的具体风险**：

- 任意 CSS 可以改 `font-size`、`line-height`、`padding`、`border-radius`，让「100% DPI 全整数」「线宽 1/2/3 档」「标题比值表」全部失效；视觉契约的 40 条可独立判定条款（R19 树内 49 条编号规则归并；外部 41 条口径见 §0.4）里至少 §3/§4/§6/§8 无法执行。`B` [visual-contract.md:76-141](../design/visual-contract.md#L76-L141)
- Veil 是纯 Rust + 自绘，没有 WebView/Chromium；引入任意 CSS 等于自建 CSS 解析器、选择器匹配、级联、继承、单位换算、字体回退，远超「主题」本身。`B` [README.md:21,80](../../README.md#L21)、[architecture-layering.md:23](../architecture-layering.md#L23)
- 导出/打印必须复用同一套 CSS 语义；否则屏幕与纸面分叉。当前 `ExportStyle` 是窄接口，不支持任意 CSS。`B` [tokens.rs:495-580](../../crates/veil-ui/src/theme/tokens.rs#L495-L580)
- 安全与支持：CSS 可引用远程资源/字体，破坏「纯本地、无遥测」承诺；用户主题坏了无法复现。`I`

**C2 的具体要求**（若未来做）：

1. 只接受 29 个语义键，拒绝未知键、拒绝几何/字体/布局键。
2. schema 版本号；旧版本可迁移；解析失败给出行号与键名，不静默。
3. 每个用户主题都必须过 §7 对比度矩阵；不合格拒绝加载，并提示哪一项不达标。
4. 导出/打印复用同一 token；不引入第二套颜色。
5. 模糊测试：≥10,000 组非法输入，0 panic；不读网络/文件（除主题文件本身）。

**结论**：C1 与 Veil 的架构和契约不相容；C2 可以保留为 P2，但它不是「多主题」，而是「用户配色覆盖」。`I`

### 3.4 方案对比矩阵

| 维度 | A 单套 + 3 模式 | B 有限内置（≤2） | C1 任意 CSS | C2 token 覆盖 |
|---|---:|---:|---:|---:|
| 审美一致性 | **5** | 4 | 1 | 3 |
| 维护成本（越低越好） | **5** | 2 | 1 | 2 |
| 测试成本（越低越好） | **5** | 2 | 1 | 2 |
| 用户价值 | 4 | 3 | 4（极少数） | 4（高级用户） |
| 分发风险（越低越好） | **5** | 3 | 1 | 2 |
| 与像素契约兼容 | **完全** | 完全（仅颜色） | 不兼容 | 兼容（仅 token） |
| 与「少即是多」一致 | **是** | 部分 | 否 | 部分 |
| 建议时序 | **现在** | 有证据再做 | 不做 | P2 再评 |

### 3.5 为什么不做 MarkText 式 33 套

1. **契约冲突**：MarkText 的主题包含暖色（gruvbox）、霓虹（synthwave-84）、多彩（cyberdream、rose-pine）；Veil §2 只允许严格中性或单一冷调偏移族，§1 正文彩色 ≤3 类。照搬就要给每套主题开豁免，契约会失去约束力。`B` [visual-contract.md:21-74](../design/visual-contract.md#L21-L74)
2. **验证不可承受**：33 套 × 22 个对比度值 = 726 个值；33 套 × 16 张截图 = 528 张；这还没有算导出。`I`
3. **审美不统一**：33 套社区调色板不是一个品牌；Veil 的卖点是「一张纸的质感」，不是「33 张纸」。`I`
4. **用户价值不线性**：大多数用户只用 1 套；主题收藏者的价值不足以抵消支持/品牌/验证成本。`I`
5. **竞品逻辑不同**：MarkText 是 Electron + CSS，主题是低成本内容；Veil 是自绘 + 像素契约，主题是高成本承诺。不能把前者的内容策略直接搬到后者的工程体系。`B`

---

## 4. 推荐

### 4.1 推荐结论

**采用方案 A，并补两个明确缺口：**

1. **把 High Contrast 变成显式可选的第三个显示模式**，不再只在「跟随系统 + 系统高对比度」时生效。
2. **把导出/打印主题写进契约**：每个显示模式都必须用同一套 `ExportStyle` 导出，禁止出现 MarkText 式「编辑一套、导出另一套」。

**下一周期不增加第二套内置皮肤，不开放任意 CSS。** 方案 B 只在有证据时评估；方案 C 只保留 C2（token 覆盖）作为 P2 选项。

### 4.2 设计决策与可测判据

| # | 决策 | 依据 | 可测判据 |
|---|---|---|---|
| D1 | Light/Dark/HC 是「显示模式」，不是「主题皮肤」 | 三者由同一套 29 个语义 token 派生；HC 由共享锚点按对比度提升，不手写第二套 | 3 模式共用 `Theme` 字段；HC 无独立手写 RGB（除登记档）；`high_contrast_neutrals_come_from_gray_registry` 通过 |
| D2 | HC 显式可选 | 当前仅 `System + OS HC` 生效，用户无法主动选择；Win11 HC 用户不应被迫改系统全局 | `ThemeMode` 增加 HC 分支；`mode=high-contrast` 可持久化、重启保持；菜单/设置可见；3 模式矩阵全过 |
| D3 | 不增加第二套内置皮肤 | 无用户需求证据；+29 色值/+22 对比度/+16 截图/+22 合同；与「少即是多」冲突 | 需求证据（≥5 个独立请求或支持工单）未满足前，不排期 |
| D4 | 不开放任意 CSS | 会破坏 §3/§4/§6/§8；Veil 无 WebView，自建 CSS 成本极高 | 代码中不出现 `<style>`/CSS 解析器；主题配置只接受 29+7 个 token 键 |
| D5 | 导出继承当前模式 | 单套 token 的自然结果；MarkText 的反例证明分离会产生两套审美 | `ExportStyle::from_theme` 仍为唯一入口；HTML/PDF 的 bg/fg/link/code 与主题一致；3 模式导出截图通过 |
| D6 | 每个新主题必须过 22 条主题敏感合同 | 外部 41 条口径中 22 条与颜色相关（非本树计数；本树 40 条重算未执行）；MarkText 81/192 失败说明「有主题≠可读」 | PR 附「22 条 × 新主题」证据表；15 行 + 7 语法对比度全过；4 DPI × 4 尺寸截图 |
| D7 | 不把主题数量作为竞品指标 | 主题生态是内容广度，不是审美能力；Veil 的差异化是排版/像素/离线/单文件 | 发布说明不列「主题数量」作为卖点；路线图不以 Typora 主题数为目标 |

### 4.3 下一周期可执行清单（决策级，不含代码）

1. **HC 显式模式**：在配置/菜单/状态提示中增加「高对比度」；保持「跟随系统」时自动 HC 的现有行为；显式 HC 不被系统浅/深覆盖。
2. **导出/打印合同**：把「每个显示模式导出自己的 `ExportStyle`」写入视觉契约；补 3 模式 ×（HTML/PDF）截图与对比度断言。
3. **主题敏感合同清单**：把 §2.5 的 22 条做成 QA 检查表；新增颜色/主题必须先填表再改代码。
4. **主题数量门禁**：任何「新增内置主题」提案必须附需求证据、22 条合同证据、16 张截图、导出证据；缺一不排期。
5. **用户配色（若做）**：只做 C2 token 覆盖；schema v1；29+7 键；未知键报错；对比度不合格拒绝加载；不引入 CSS。
6. **不做的清单**：33 套主题画廊、主题商店、任意 CSS、每主题组件选择器覆盖、暖色/霓虹皮肤、把主题数量写进发布卖点。

### 4.4 重新评估方案 B 的触发条件

只有同时满足以下条件，才重新评估「有限内置主题」：

1. **需求证据**：≥5 个独立用户请求，或 ≥3% 的目标用户支持工单指向「冷调/配色不适」；`NOT_RUN`（本周期无用户研究）。
2. **审美证据**：第二套能从同一灰阶登记表派生，不引入暖色/多彩；`B−R ≤ 19`、正文彩色 ≤3 类、7 语法 token 全过 4.5:1。
3. **成本证据**：明确 +29 色值、+22 对比度、+16 截图、+22 合同的排期与负责人；不挤占排版/性能/导出。
4. **分发证据**：菜单/设置/文档/官网的默认主题策略确定；不出现「两套都叫默认」。
5. **验证证据**：22 条主题敏感合同 × 新主题全部有证据；导出/打印 3 模式截图通过。

任一条件不满足，维持 A。`I`

---

## 5. 证据索引

### 5.1 MarkText

| 结论 | 证据 | 等级 |
|---|---|---|
| 33 套可选主题（10 浅 + 23 深） | `config.ts:5-41`、`menu/templates/theme.ts:10-45` | `B` |
| 每主题 122 个变量；32 个 UI CSS | `assets/themes/*.theme.css`、`dark.theme.css:1-122` | `B` |
| 2,103 条含色声明、1,644 条别名、124 个变量名 | 本文脚本统计（附录 B） | `B` |
| 497 个选择器块、44 个唯一选择器、平均 15.5 | 本文脚本统计 | `B` |
| 21 个 `dark` 变量未被仓库 CSS 消费 | 本文脚本统计；动态拼接可能漏计 | `B` |
| 主题预览只读 4 个变量 | `prefComponents/theme/previews.ts:1-20` | `B` |
| 用户 CSS 任意注入、无解析/白名单 | `util/theme.ts:250-263`、`app.vue:118-130` | `B` |
| 偏好持久化 `preferences.json` | `main/preferences/preferenceFile.ts:70-110` | `B` |
| 33 分支切换 + body.dark + CodeMirror 三选一 | `util/theme.ts:57-190` | `B` |
| 6 个主题注册表 | §1.4 表 | `B` |
| 默认系统跟随 + 浅/深双槽 | `static/preference.json:73-76`、`app/index.ts:190-220` | `B` |
| 暗色分类硬编码 23 个 id | `common/theme.ts:1-38` | `B` |
| 无高对比度模式 | `nativeTheme.ts:3-22` | `B` |
| UI 主题不进入打印 | `util/theme.ts:47-49`、`printService.css:1-30` | `B` |
| 导出主题独立（default/academic/liber + 用户目录） | `util/pdf.ts:2-3,57-75`、`exportOptions.ts:73-90` | `B` |
| 双语法高亮体系（CodeMirror 3 类 + Prism 31 套） | `util/theme.ts:57-60,174-190`、`themeColor.ts:1-63` | `B` |
| 24 个主题机制测试、0 截图金样 | `test/e2e/themes.spec.ts`、`test/unit/specs/theme-*.spec.ts` 等 | `B` |
| 81/192 常用配对低于 4.5:1；32/32 主题至少 1 项失败 | 本文复算（附录 B） | `B` |

### 5.2 Veil

| 结论 | 证据 | 等级 |
|---|---|---|
| 3 模式 × 29 色值、单一 `Theme` | `crates/veil-ui/src/theme/tokens.rs:248-290,339-449` | `B` |
| 对比度矩阵 15 行 + 7 语法 | `docs/design/visual-contract.md:285-318` | `B` |
| 本树 40 条可独立判定合同（49 条编号规则，§6.2 叠放序归并）；外部 41 条口径另计 | `grep -cE '^[0-9]+\. ' docs/design/visual-contract.md` = 49；归并后 40 | `B` |
| 53 个主题相关测试、158 条断言 | `theme/tokens.rs`、`theme/config.rs`、`theme_matrix_tests.rs`、`tokens.rs` | `B` |
| HC 目前只在 System + OS HC 生效 | `app/theme_config.rs:76-94`、`app/mod.rs:297-325` | `B` |
| 导出继承当前主题 | `app/theme_config.rs:44-53`、`theme/tokens.rs:495-580` | `B` |
| 主题切换使颜色派生缓存整体失效 | `docs/adr/ADR-007-config-theme.md` 决策 6 | `B` |
| 配置仅模式、不含自定义色值 | `docs/adr/ADR-007-config-theme.md` 约束 | `B` |
| 无 WebView / 纯 Rust 自绘 | `README.md:21,80`、`docs/architecture-layering.md:23` | `B` |
| 视觉截图不是硬门禁（PARTIAL） | `docs/qa/quality-baseline-2026-12-07.md:94` | `C` |
| 295 份 HTML 金样、92 张 PNG、49 张主题相关 | `docs/qa/golden/html/`、`docs/qa/evidence/` | `C` |
| 4 档 DPI 证据 | `docs/qa/evidence/assisted-2026-11-27/dpi-{100,125,150,200}.png` | `C` |
| 高对比度证据 | `docs/qa/evidence/verify/qq-task7-hc-surfaces/` | `C` |
| 无障碍范围已移除，HC 仅视觉模式 | `docs/review/accessibility-scope-and-limits.md` | `C` |

---

## 6. NOT_RUN 清单

| 项 | 原因 | 需要什么才能关闭 |
|---|---|---|
| 基线报告 `VEIL-BASELINE.md` | 不在本仓库；R19 复核时由团队共享盘提供，不能作为仓库内证据 | 保持外部参照，不把其中的数字写成仓库事实 |
| Veil 编译/测试 | 本沙箱无 cargo/rustc | 在 Windows 真机执行 `cargo test --workspace` 与视觉门禁 |
| MarkText 运行时行为 | 未安装/未运行 MarkText，只读源码 | 在 Electron 环境跑 `themes.spec.ts` 与截图 |
| MarkText 渲染对比度 | 本文按 CSS 声明值静态复算，不是屏幕像素测量 | 用 Electron 截图 + 取色器复测 |
| 33 套主题的视觉质量 | 没有逐主题截图/人工评审 | 逐主题 4 DPI 截图 + 人工评审 |
| 用户需求强度 | 无用户调研/支持工单数据 | 5 个独立请求或 3% 目标用户工单 |
| 跨平台（macOS/Linux） | Veil 仅 Windows x86_64 实测 | 对应平台真机与字体/DPI 证据 |
| Typora 对比 | 本任务不要求；不使用未公开资料 | 如需要，正版 Typora + 官方 CSS 同机盲测 |

---

## 附录 A：外部 41 条口径与主题敏感条款（非本树计数）

本附录保留初稿按**外部 41 条口径**整理的章节归类；它不是 R19 树内契约的计数。R19 实测 `docs/design/visual-contract.md` 为 49 条编号规则，§6.2 的 10 步叠放按 1 条计后为 40 条可独立判定条款；下表章节数只在外部的 41 条文档内自洽：

| 章节 | 合同条目数 | 主题敏感数 | 说明 |
|---|---:|---:|---|
| §1 色彩层级预算 | 5 | 5 | 每套主题都要满足彩色预算 |
| §2 灰阶与色相 | 7 | 7 | 10 个中性槽、色相族、B−R、HC 派生 |
| §3 字号与行高 | 3 | 0 | 主题不改排版 |
| §4 线宽语义族 | 3 | 0 | 主题不改线宽 |
| §5 alpha 阶梯 | 4 | 4 | 半透明色取档 |
| §6 装饰白名单/叠放 | 5 | 0 | 3 条一般规则 + 1 条叠放序 + 1 条 §6.3 裁决；结构不变，6 位取主题色但不单独计合同 |
| §7 对比度矩阵 | 4（+15 行） | 4 | 15 行 × 主题 |
| §8 冻结量 | 4 项 | 1 | `code_bg` 浅/深 |
| §9 图标规则 | 6 | 1 | 单色徽标语义色 |
| **合计** | **41** | **22** | 22/41 ≈ **53.7%** |

> 说明（R19 更正）：`grep -cE '^[0-9]+\. '` 当前得到 **49** 行，不是 42；§6.2 的 10 步叠放顺序各占一行，归并后为 **40** 条，不是 41。本附录的 41 条 / 22 条 / 53.7% 仅为外部口径引用，属**推断**，不得当作本仓库事实。`I`

---

## 附录 B：复算方法

以下命令在 MarkText 仓库根目录执行；Veil 仓库只需替换路径。所有数字可由脚本复现。

### B.1 主题数量、变量、选择器

```bash
# 主题 CSS 数量
find packages/desktop/src/renderer/src/assets/themes -maxdepth 1 -name '*.theme.css' | wc -l

# 每个主题的变量声明数（示例 dark）
grep -cE '^\s*--[\w-]+\s*:' packages/desktop/src/renderer/src/assets/themes/dark.theme.css

# 变量并集、含色声明、别名、选择器块
python3 - <<'PY'
import re, glob, collections
files = glob.glob('packages/desktop/src/renderer/src/assets/themes/*.theme.css')
names, vals, sels = set(), [], collections.Counter()
for f in files:
    s = open(f).read()
    for n, v in re.findall(r'^\s*(--[\w-]+)\s*:\s*([^;]+);', s, re.M):
        names.add(n); vals.append(v.strip())
    sels.update(x.strip() for x in re.findall(r'(?m)^([^@/\s][^{\n]*)\{', s))
print('themes', len(files), 'names', len(names), 'decls', len(vals))
print('color decls', sum(1 for v in vals if re.search(r'#[0-9a-fA-F]{3,8}|rgba?\(', v)))
print('aliases', sum(1 for v in vals if v.startswith('var(')))
print('selector blocks', sum(sels.values()), 'unique', len(sels))
PY
```

### B.2 CSS 变量消费面

```bash
python3 - <<'PY'
import re, glob, collections
files = glob.glob('packages/desktop/src/**/*.css', recursive=True) + glob.glob('packages/muya/src/**/*.css', recursive=True)
uses = collections.Counter()
for f in files:
    uses.update(re.findall(r'var\((--[\w-]+)', open(f, errors='ignore').read()))
print('css files', len(files), 'files using vars', sum(1 for f in files if 'var(--' in open(f, errors='ignore').read()))
print('var usages', sum(uses.values()), 'unique', len(uses))
PY
```

### B.3 对比度复算（WCAG 2.x）

```python
import re, glob

def parse(f):
    return dict(re.findall(r'^\s*(--[\w-]+)\s*:\s*([^;]+);', open(f).read(), re.M))

def color(v):
    v = v.strip()
    m = re.match(r'#([0-9a-fA-F]{3,8})$', v)
    if m:
        h = m.group(1)
        if len(h) == 3: return tuple(int(c*2, 16) for c in h) + (255,)
        if len(h) == 6: return tuple(int(h[i:i+2], 16) for i in (0, 2, 4)) + (255,)
        if len(h) == 8: return tuple(int(h[i:i+2], 16) for i in (0, 2, 4, 6))
    m = re.match(r'rgba?\(([^)]+)\)', v)
    if m:
        p = [float(x.strip()) for x in re.split(r'[, /]', m.group(1)) if x.strip()]
        return tuple(p[:3]) + (p[3] if len(p) > 3 else 1.0,)
    return None

def over(c, b):
    a = c[3]
    return tuple(round(c[i]*a + b[i]*(1-a)) for i in range(3))

def lin(v):
    u = v / 255
    return u/12.92 if u <= 0.03928 else ((u+0.055)/1.055)**2.4

def lum(c):
    return 0.2126*lin(c[0]) + 0.7152*lin(c[1]) + 0.0722*lin(c[2])

def cr(a, b):
    la, lb = lum(a), lum(b)
    hi, lo = max(la, lb), min(la, lb)
    return (hi + 0.05) / (lo + 0.05)

pairs = [
    ('--editorColor', '--editorBgColor', 4.5),
    ('--linkColor', '--editorBgColor', 4.5),
    ('--codeBlockColor', '--codeBlockBgColor', 4.5),
    ('--blockquoteTextColor', '--editorBgColor', 4.5),
    ('--sideBarTextColor', '--sideBarBgColor', 4.5),
    ('--editorColor60', '--editorBgColor', 4.5),
]
checks = fails = 0
for f in sorted(glob.glob('packages/desktop/src/renderer/src/assets/themes/*.theme.css')):
    d = parse(f)
    for fg, bg, target in pairs:
        if fg not in d or bg not in d: continue
        c1, c2 = color(d[fg]), color(d[bg])
        if not c1 or not c2: continue
        bgc = c2[:3]
        fc = over(c1, bgc) if len(c1) == 4 and c1[3] < 1 else c1[:3]
        checks += 1
        if cr(fc, bgc) < target: fails += 1
print('checks', checks, 'fails', fails)

# 正文 7:1 参考口径：把第一对的 target 改为 7.0 再跑一次即可。
```

> 注意：B.3 的合计按 4.5:1 统计（81/192）；把第一对 `--editorColor` 的 target 改成 7.0 再跑，得到正文 7:1 口径 10/32。MarkText 自己未声明这些目标；这是「可移植性压力测试」，不是 MarkText 的官方验收结果。`B/I`

---

## 附录 C：MarkText 33 套主题清单（可审计）

**浅色（10）**：`ayu-light`、`light`、`catppuccin-latte`、`everforest-light`、`graphite`、`gruvbox-light`、`rose-pine-dawn`、`solarized-light`、`tokyo-night-light`、`ulysses`

**深色（23）**：`ayu-dark`、`ayu-mirage`、`dark`、`catppuccin-mocha`、`cyberdream`、`dracula`、`everforest-dark`、`gruvbox-dark`、`horizon-dark`、`kanagawa`、`material-dark`、`monokai-pro`、`nightfox`、`nord`、`one-dark`、`oxocarbon-dark`、`palenight`、`rose-pine`、`rose-pine-moon`、`solarized-dark`、`synthwave-84`、`tokyo-night`、`tokyo-night-storm`

**导出（3）**：`default`、`academic`、`liber`；另可读取 `%APPDATA%/MarkText/themes/export/*.css`。

**说明**：`light` 没有独立 `.theme.css`，由 `assets/styles/index.css` 的 `:root` 承担；`material-dark` 复用 `dark` 的 Prism CSS，因此 Prism 文件是 31 而不是 32。`B`

---

## 附录 D：术语

| 术语 | 定义 | 在本文中的用法 |
|---|---|---|
| 显示模式（mode） | 为环境适配而改变颜色约束：Light / Dark / HC | 推荐保留的三种 |
| 皮肤（skin） | 为审美偏好而改变整套颜色（甚至组件样式） | 本文反对大量引入 |
| 语义 token | 稳定的角色名（bg/fg/muted/link/code_bg/...），不绑定组件 | Veil 的 `Theme` 字段 |
| 组件变量 | 绑定组件/状态的变量名（`--buttonPrimaryBgColorHover`） | MarkText 的 122 个变量 |
| 主题敏感合同 | 会随颜色变化而需要重新取证的视觉规则 | 22 条 |

---

**本文只新增 `docs/reference/marktext-theme-analysis.md`；未改代码；未 push；未创建或修改 release/tag。**
