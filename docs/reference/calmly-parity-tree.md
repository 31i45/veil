# Calmly Writer 设计 / 审美 / 交互参照树

> **本文是下一周期 ST1 的参照输入（reference deconstruction），不是结论，也不是排期。**
> 它只回答三件事：Calmly 到底做了什么、为什么这样做、Veil 该借哪一条、不该借哪一条。
>
> - 对象：Calmly Writer（官网 calmlywriter.com；官方发布说明最新为 3.1.0，2026-11-25）
> - 我方基线：`31i45/veil`，分支 `trae/agent-ae7fee48b05e5e95`，HEAD `7ca5f82`（v3.1.5）
> - 日期：2026-12-19
> - 性质：**只读解构**。未改任何代码、未安装任何第三方桌面软件、未 push、未创建或修改 tag/release。

## 文首：依据说明（R19 已入树，按当前事实更正）

> 下面两条是本文初稿写于合并前的事实，已被 R19 树推翻；保留原文位置以免读者误引旧结论。

1. **`docs/parity/typora-parity-tree.md` 在 R19 树内存在**（215 个叶子）。它不是「不存在的文件」；本文初稿写「当前分支与 `origin/main` 都没有」是合并前的事实，现按 R19 更正。TPT 的 slug/叶子计数可由 `docs/parity/coverage.md` §1.3 脚本复算，本轮复跑输出 `leaves=215 ... PASS`。
   - 本文仍不逐叶对齐 TPT（本文是 Calmly 参照树，不是 Typora 覆盖树）；结构模板取自 [P0-feature-parity.md](../review/P0-feature-parity.md)，叶子编号（A1…N1）为本文自建，便于 ST2 逐条引用。
2. **`docs/pipeline/icm-project-pipeline.md` 在 R19 树内存在**，阶段口径为 **ST0–ST10**（ST0 章程与边界 … ST10 复盘与下一周期）。本文初稿写「当前分支无该文件、检索 `ICM`/`生产线`/`ST0–ST9` 均无命中」是合并前的事实，现按 R19 更正；本文按该文档的 **ST1 = 事实基线与架构**口径执行，不再按「ST1 = 参照解构」的临时口径解释。

---

## 0. 结论摘要

1. **三款产品确认为同一产品线的三种交付形态**：Calmly Writer 桌面版（Windows / macOS / Linux，一份授权）、Calmly Writer for Android（Google Play 单独付费）、Calmly Writer Online（免费浏览器版）。官方口径为 "the same calm editor"（W：`online-vs-app.htm`）；线上版与 Android 共用同一份 Web 样式可证（R，Android 端渲染实现未验证 → `NOT_RUN`），桌面端的渲染实现不在本文证据范围内。故本文的量化数值一律限定为**线上版发布产物**。
2. **作者身份可核实，用户的判断成立**：Calmly Studio 由 **Yusef Hassan Montero** 主导，其自我描述为 "a designer, developer, and university professor"，并有 UX 领域公开履历（UX Spain 联合组织者、《No Solo Usabilidad》主编、UX 教材作者）。因此"设计师出身"不是猜测（W：`calmly.studio`、`yusef.es`）。
3. **但"3 款"这个数字需要对账**：Calmly Studio 的作品集实际是 **4 款**（Calmly Script、Calmly Writer、Trusty CSV、Just Write）。"3"最可能指 Calmly Writer 自己的三个交付形态；若指"工作室的软件"，应为 4。两种读法都在 §1.1 列了证据，本文主体只解构 Calmly Writer。
4. **Calmly 的"克制"不是形容词，是可数的**：正文 18 px / 行高 150%、段距 18+18 px（仅 `hover:hover and pointer:fine`，可切换为 0）、版心 6 档（646/846/1072/1296/`calc(75%+50px)`/100%，默认 800）、每主题 24–33 个颜色变量、全局只复用 1 个强调色 `rgb(59,130,246)`（精确 13 处）、**令牌**圆角 3 档 / 阴影 2 档（源码字面量分别为 21 与 7 种，未收敛）、动效 **10 个归一化时长**（0–1.0 s，93% ease-out）、静止态可见按钮 **≤2 个**（右下角计数器旁的两个小按钮，顶部条 `opacity: 0`）（R 级：发布 CSS；更正见「文首之二」）。
5. **它最值得 Veil 学的不是排版数值，而是"控件出场策略"**：没有常驻菜单栏、没有常驻状态栏；鼠标到顶边才出现顶部条，开始打字后**延迟 1 s** 再淡出（R：`style.css` L1943–1976）。Veil 现在常驻 30 px 菜单栏 + 26 px 状态栏，这是两者"纸感"差距的第一因，比行高差距更可感知。
6. **它最大胆的取舍是"标题不加额外间距"**：`h1..h6` 的 `margin` 全为 0，标题与段落共用同一份 18 px 上下内边距，层级只靠 2 / 1.5 / 1.375 / 1.25 / 1.125 / 1em + `700` 字重（R：L3843–3873）。这与 Typora、以及 Veil 的 `HEADING_GAP` 都相反，是"少即是多"的极端样本；本文判定**不照搬**，但可借其"标题前后距必须同源派生"的纪律。
7. **三方在 H1 上分歧最大**：Calmly 2.0×、Typora 2.25×、Veil 屏幕 2.0×（R19 契约：H1 32 px / 正文 16 px）。按同一 16 px 基准折算，Calmly 的阶梯 ≈ 32 / 24 / 22 / 20 / 18 / 16，Veil 视觉契约（R19）是 32 / 26 / 22 / 19 / 16 / 16——**两份独立推导在 H1/H3 上重合**；H1 夹取上限已按契约落到 2.0（§3.2、§4.2 V-C2），不再是 1.6。
8. **Calmly 有一处明确的可访问性/对比度缺陷，不能作为审美依据**：主按钮白字压在 `rgb(59,130,246)` 上实测 **3.68:1**，低于 AA 正文 4.5:1（复算见 §3.C）。Veil 的对比度矩阵比它严格，这条**不照搬**。
9. **焦点模式两家的"暗"不是一回事**：Calmly 把非当前块 `opacity` 降到 **0.2**（合成后对比度 1.38–1.77:1），Veil 是 40% 遮罩且要求压暗文字仍 ≥3:1。Calmly 更"沉浸"，Veil 更"可读"；本文建议**保留 Veil 的判据**，只借"滑块可调"这一交互。
10. **可以直接写成合同条款的有 9 条**（§4.2 V-C1…V-C9），每条都带可执行判据与门禁位置；其余（六主题、打字音、OpenDyslexic、不跟随系统主题、无列表格列宽）**判定不进合同**，理由逐条写在 §5。

---

## 文首之二：R24 复验更正（2026-12-19，AC-1 ST1）

> 复验对象：`https://www.calmlywriter.com/online/common/style.css?v=551e3b08`（**版本串与字节数均未变**：181,542 B / 6,206 行）。
> 结论：**排版类数值全部成立**；有 5 处属「口径过拟合 / 统计不全」，按下列更正，正文相应行已同步改写。

| # | 原写法 | 复验实测 | 更正性质 |
|---|---|---|---|
| 1 | 「动效 5 个时长，全部 ease-out」 | 原文字面量 13 个，归一化后 **10 个**（0 / .1 / .12 / .125 / .15 / .18 / .2 / .25 / .8 / 1.0 s）；主频 0.2 s×41、0.1 s×15、0.25 s×14；缓动 **ease-out 80 / linear 5 / ease 1**（93% 为 ease-out） | 统计口径错误 |
| 2 | 「圆角 3 档」 | **令牌层面** 3 档（4 / 6 / 8，内件派生 3）成立；但源码字面量共 **21 种**（0/2/3/4/6/8/9/10/11/12/18/20/50%/`0 0 4px 4px`），未收敛 | 以令牌冒充全量 |
| 3 | 「阴影 2 档」 | **令牌层面** 2 档（`0 2px 10px 14%` / `0 12px 32px 28%`）成立；字面量共 **7 种**（含 none、inset focus ring、`0 1px 2px var(--menu-hover)`） | 同上 |
| 4 | 「版心 5 档」 | **6 个 modifier**：646 / 846 / 1072 / 1296 / `calc(75% + 50px)`（`prxlwide`，原漏计）/ 100%，另有默认 800 px | 漏计一档 |
| 5 | 「右下计数器随顶部条一起 `opacity: 0`」 | `#countdiv` **无 opacity 声明**，靠 `z-index:-1` + `pointer-events:none` 隐藏（L3604–3620）；顶部条是另一套机制（`#tabcontainer` L1944–1945） | 机制混淆 |

补充两条边界（不改变结论，但必须写清）：

- **段距 18+18 是有条件的**：唯一样式来源在 `@media (hover:hover) and (pointer:fine)`（L5007）内，`padding-top/bottom: 18px`（L5237–5238）；`.nomarginsbetweenP` 会把它覆盖为 0（L5247–5260）。因此「段距可归零」是**用户可切换的两种状态**，不是单一常量。
- **焦点压暗的六个主题值**：light 1.42 / dark 1.77 / sea 1.77 / black 1.55 / dune 1.45 / oldschool 1.38 → 区间应为 **1.38–1.77:1**（旧写 1.38–1.77，舍入差 0.01）。

**仍然无法复验**（`NOT_RUN`，不因本次复验而变化）：静止态可见按钮数（需运行时 DOM 与悬停态）、`app.js` 里 1 s 隐藏定时器的实现（未解析 2.2 MB 打包产物）。

---

## 1. 产品事实核验

### 1.1 "三款软件"到底是什么

| 读法 | 产品 | 平台 | 定位（原文口径） | 价格 | 证据 |
|---|---|---|---|---|---|
| **读法 A（本文采用）** | Calmly Writer 桌面版 | Windows / macOS 12+ / Linux（.deb、.rpm，x64 + ARM64） | "Distraction-Free Writing"，WYSIWYG Markdown | $23.90 一次买断，14 天试用 | W：`download.htm`、`buylicense.htm` |
| | Calmly Writer for Android | Android 7.0+（含 Chromebook） | "The same Calmly Writer on your phone and tablet"，非阉割版 | $16.99，Google Play 单独购买 | W：`online-vs-app.htm`、`help/` |
| | Calmly Writer Online | 浏览器 | "The online editor is free"，浏览器存储，无备份/无 PDF | 免费 | W：`online-help.htm` |
| 读法 B（工作室作品集） | Calmly Script | Win / macOS / Android | 专业编剧软件，Fountain / Final Draft，工业标准分页 | $29 / $19.99 | W：`calmlyscript.com`、`calmly.studio` |
| | Trusty CSV | Web / 桌面 | "Edit CSV files like code, not like a spreadsheet" | 免费 + 桌面版 | W：`trustycsv.com` |
| | Just Write | Web / Windows / macOS / Android | 自由写作，"no delete button" | 免费 | W：`justwrite.page` |

**判定**：`3` 这个数字只在"Calmly Writer 的三种交付形态"这一读法下成立；工作室层面是 4 款。**没有 iOS / iPadOS 版**（官方下载页只列三桌面系统 + Android；第三方对比页也标 iPad 不支持），因此凡涉及 iOS 的交互一律 `UNVERIFIED`，本文不写。

### 1.2 作者与团队

| 项 | 结论 | 证据 |
|---|---|---|
| 主体 | Calmly Studio（联系邮箱 `hello@calmly.studio`；收款由 FastSpring / Google Play 处理） | W：`privacypolicy.htm`、`help/` 常见问题 |
| 负责人 | **Yusef Hassan Montero**，"a designer, developer, and university professor" | W：`https://calmly.studio/`（About 段） |
| 设计履历 | UX Spain 联合组织者（2012–2017）、《No Solo Usabilidad》主编（2003–2019）、《Experiencia de Usuario: Principios y Métodos》作者；现为 UNIR 讲师，研究方向数据设计 | W：`https://www.yusef.es/` |
| 团队规模 | 官方口径 "an independent project, made and maintained by a small team without any investors or big company behind it" | W：`help/` 常见问题 |
| 交叉证据 | 站点分析脚本托管于 `analytics.yusef.es`；Chrome 扩展 "Typewriter – Typing Sounds" 的开发者登记为 Yusef Hassan Montero，联系站点指向 calmlywriter.com | W：首页源码；M：chrome-stats.com |

**判定**：用户"作者是设计师出身"的假设 **成立**（可核实自述 + 公开 UX 履历）。但本文所有审美判断仍只对**产品结果**负责，不用作者背景替代证据。

### 1.3 我查过的来源（全量，含失败项）

| # | 来源 | 类型 | 用途 | 结果 |
|---|---|---|---|---|
| 1 | `https://calmlywriter.com/` | 官网 | 定位、平台、主题、卖点 | 通读 |
| 2 | `https://calmlywriter.com/download.htm` | 官网 | 平台矩阵、安装包、许可证范围 | 通读 |
| 3 | `https://calmlywriter.com/online-vs-app.htm` | 官网 | 三形态能力差异（关键：同一编辑器） | 通读 |
| 4 | `https://calmlywriter.com/online-help.htm` | 官网 | 线上版限制、保存/备份语义 | 通读 |
| 5 | `https://calmlywriter.com/no-ai.htm` | 官网 | 设计价值观（8 条宣言） | 通读 |
| 6 | `https://calmlywriter.com/aesthetic-notepad.htm` | 官网 | 审美自述（主题、排版、声音） | 通读 |
| 7 | `https://calmlywriter.com/markdown-editor.htm` | 官网 | Markdown 方言与竞品对比口径 | 抓取（摘要级） |
| 8 | `https://calmlywriter.com/help/` 及其子页（约 18 个） | 官方帮助 | 本文事实主体（窗口/焦点/主题/字体/字数/保存/导出/快捷键） | 通读 |
| 9 | `https://calmlywriter.com/releasenotes.htm` | 官方 | 迭代节奏与"Improved UI design"的分布 | 通读 |
| 10 | `https://calmlywriter.com/privacypolicy.htm` | 官方 | 主体、数据边界、Android 网络权限解释 | 通读 |
| 11 | `https://www.calmlywriter.com/online/` + `common/style.css?v=551e3b08` + `app.a1a4804e.js` | **发布产物** | 量化令牌（本文 R 级证据全部来自这里） | 下载并解析（style.css 181,542 B / app.js 2,261,741 B；`online.css` 仅确认存在） |
| 12 | `https://calmly.studio/` | 工作室 | 产品组合与作者身份 | 通读 |
| 13 | `https://www.yusef.es/` | 个人站 | 设计履历 | 通读 |
| 14 | `https://www.calmlyscript.com/` | 姊妹产品 | 家族审美一致性 | 抓取（摘要级） |
| 15 | `https://trustycsv.com/`、`https://justwrite.page/` | 姊妹产品 | 家族审美一致性 | 抓取 |
| 16 | `https://play.google.com/store/apps/details?id=com.calmlywriter.app` | 应用商店 | Android 版开发者/评分/权限 | **失败**：`ERR_CONNECTION_CLOSED`（沙箱网络策略），标 `NOT_RUN`，不引用商店页任何字段 |
| 17 | App Store 检索（"Calmly Writer" + iOS） | 应用商店 | 是否存在 iOS 版 | 无官方条目；官方下载页与第三方对比页均无 iOS → 判定"不存在"，不写 iOS 行为 |
| 18 | `chrome-stats.com` 的 Typewriter 扩展页 | 第三方 | 开发者身份交叉验证 | 仅作旁证 |
| 19 | Typora 官方主题仓库 CSS / 支持文档 | 竞品公开资料 | 三方定位（§6） | 沿用上一周期 P0 视觉审计 §6.1 已核对的公开值，未安装 Typora |

**没有做过的事**（避免误读）：未安装 Calmly Writer 桌面版或 Android 版（沙箱无 Windows/Android 与 GUI）；未运行线上编辑器（只读其发布产物）；未购买授权；未使用任何破解包；未对 Calmly 做像素级截图比对（沙箱内 `google-chrome` 是被托管的启动器，不接受 `--headless --screenshot` 参数，见 §7）。

---

## 2. 方法与证据等级

### 2.1 六级证据

| 级 | 含义 | 本文用法 |
|---|---|---|
| **W** | 官方网页 / 官方帮助的原文 | 引用 URL + 原文短句；原文为英文，不作意译替代 |
| **R** | **发布产物**（线上 CSS/JS，带版本串与行号） | 量化数值的唯一硬依据；行号对应 `common/style.css?v=551e3b08` |
| **M** | 第三方评测 / 商店 / 对比站 | 只作旁证，不单独支撑结论 |
| **B** | Veil 仓库内静态可证（代码/文档/测试） | "对 Veil 的落点"一列 |
| **I** | 设计判断（需评审） | 明确标 `I`，并尽量给可测判据 |
| **UNVERIFIED / NOT_RUN** | 无法核实 / 无法在云端执行 | 不填推测，逐条列在 §7 |

### 2.2 量化口径

- **字号/行高/间距**：直接读发布 CSS 的声明值，不做"看起来差不多"的估算。CSS 的 `em` 以编辑区 `font-size: 100%`（= `body` 的 18 px）为基数复算，复算结果在文中标"≈"。
- **颜色数**：统计每个主题选择器内的自定义属性个数（`--*: `），以及整份样式表的**去重颜色字面量**个数（`rgb()/rgba()/#hex`）。
- **对比度**：WCAG 2.x 相对亮度，半透明先 src-over 合成到实际底色，`(L1+0.05)/(L2+0.05)`；命令见 §9。
- **动效**：统计 `transition` / `animation` 的时长字面量分布，不按"感觉快/慢"描述。
- **可见控件数**：以"静止态（未悬停、未选中、未打字）窗口内可点击元素"计数，依据官方对窗口的描述与 CSS 的默认 `opacity`。

### 2.3 三条自我约束

1. **不用推测填充桌面行为**：桌面版的焦点滑块、打字音、三标签溢出、PDF 导出等，只有官方文字描述时按 W 级引用"它宣称这样做"，**不写"实测如何"**；需要实测的一律 `NOT_RUN`。
2. **不把营销文案当设计证据**："beautiful typography" 之类只用于说明意图（I 级），数值一律回到 CSS。
3. **不为了对齐竞品而建议加功能**：每条"可借鉴"都必须能落到 Veil 的某个既有模块或契约条款，否则写进 §5"不照搬"。

---

## 3. 参照树

### 3.0 树形总览

```text
Calmly Writer（同一内核 × 三种交付）
├─ A 排版与字阶 ......... A1 正文 18/150 · A2 标题 2/1.5/1.375/1.25/1.125/1em · A3 三字体+系统字体 · A4 百分比字号与五档行距
├─ B 留白与节奏 ......... B1 版心五档 · B2 编辑区内边距 48/50 · B3 段距 18+18（可归零）
├─ C 色彩与对比 ......... C1 六主题+自定义 · C2 不跟随系统 · C3 单强调色 · C4 每主题 24–33 变量 · C5 对比度实测
├─ D 焦点模式/打字机 .... D1 焦点模式 0.2 · D2 打字机滚动恒开 · D3 非闪烁/隐藏光标 · D4 全屏与 Esc
├─ E 极简 chrome ........ E1 顶部条 hover 出场+1s 延迟 · E2 去系统标题栏 · E3 滚动条隐藏 · E4 右下计数器 · E5 ToC 条件出现
├─ F 菜单与设置 ......... F1 单一汉堡菜单 · F2 五个设置分区 · F3 分段/滑块/色板 · F4 无快捷键自定义
├─ G 文件与导出 ......... G1 四格式+专有格式 · G2 自动保存 · G3 备份/版本/回收站 · G4 docx/PDF 导出 · G5 PDF 无页边距 · G6 Front Matter 保真
├─ H 模式切换 ........... H1 Esc 统一出口 · H2 三种"少"的组合 · H3 预览标签 · H4 无源码模式
├─ I 动效与反馈 ......... I1 0.2s 主导 · I2 焦点 0.25/0.1s · I3 顶部条 0.25s+1s 延迟 · I4 打字音 · I5 光标不闪
├─ J 键盘与快捷键 ....... J1 平台分栏 · J2 长按 Ctrl 提醒 · J3 F6 焦点到菜单 · J4 格式快捷键与列表 Tab
├─ K 首启与空状态 ....... K1 首启即空白页 · K2 试用与只读降级 · K3 空文档命名规则
├─ L 长文与分心控制 ..... L1 ToC · L2 目标/阅读时间 · L3 多标签与会话恢复 · L4 无 streak
├─ M 表格与代码 ......... M1 表格不拖列宽 · M2 代码块无语言选择器
└─ N 家族一致性 ......... N1 四产品同一"安静工具"语言
```

---

### 3.A 排版与字阶

#### A1｜正文 18 px / 行高 150%
- **Calmly 做法**：编辑区继承 `body` 的 18 px（`font-size: 100%`），`line-height` 150% ≈ 27 px；字号以百分比设置，默认 100，范围 40–600，`Ctrl + / -` 调整、中间键复位 100（W：`help/focus-and-appearance/fonts-width-and-spacing/`；R：`style.css` L499–501、L720–722）。
- **意图**："阅读优先于密度"——1.5 行高对衬线、等宽、CJK 都安全；把字号交给用户，则默认值只需"不出错"。
- **可借鉴**：行高/字号 ≥1.5 作为长文底线；"百分比字号 + 键盘加减 + 一键复位"是一个比 `px` 数字更抗 DPI 漂移的心理模型。
- **不该照搬**：18 px 默认 + 百分比缩放在 125% 屏上会落到 22.5 px 等非整数值，与 Veil 的整数像素契约（`visual-contract.md` §8 冻结口径、`tokens` 像素对齐测试）直接冲突；且 Veil 的版心按"40 全角列"定宽（`doc::READABLE_COLS`），默认 16 px 是版心推导的结果，不宜单改字号。
- **Veil 落点**：`tokens.rs::typography::{BODY_SIZE, BODY_LINE_HEIGHT}`（[tokens.rs](../../crates/veil-ui/src/tokens.rs#L396-L398)）；契约 §3.1。建议维持 16 px，行高按 P0 提案 26 px（1.625），字号缩放继续走 `user_zoom` 0.5–3.0（[wheel.rs](../../crates/veil-ui/src/interaction/wheel.rs#L35-L47)），不引入"百分比字号"概念。

#### A2｜标题阶梯：2 / 1.5 / 1.375 / 1.25 / 1.125 / 1em
- **Calmly 做法**：H1–H6 全部 `font-weight: 700`、`line-height: 150%`、`margin: 0`，字号按上述比值乘正文；H6 与正文同号（R：`style.css` L3843–3873）。按 18 px 折算 ≈ 36 / 27 / 24.75 / 22.5 / 20.25 / 18。
- **意图**：用**字号比**表达层级，不叠加上下间距、不加下划线/色块，保证"任何一级标题都不制造额外的空白块"。
- **可借鉴**：① H6 = 正文号（层级到底就停）；② 一套比值贯穿全部级别，不出现"某级特调"；③ 标题行高与正文同比例，标题不会把行盒撑成半行。
- **不该照搬**：H2→H3 只差 9.1%、H4→H5 只差 11.1%、H5→H6 只差 12.5%，三级都低于"≥13% 才用字号表达层级"的通用门限（I）；24.75/22.5/20.25 不是整数像素；标题 `margin: 0` 在 WYSIWYM（空行可见）的 Veil 里会让"标题贴着上段"显得失控。
- **Veil 落点**：`type_scale.rs::SCREEN_HEADING_CAP`（[type_scale.rs](../../crates/veil-ui/src/type_scale.rs#L32)）与契约 §3.2。建议按 §4.2 V-C1/V-C2 改为 32/26/22/19/16/16（H5/H6 归并），并把"相邻级差 ≥13%"写成断言。

#### A3｜三种内置字体（默认等宽）+ 系统字体 + OpenDyslexic
- **Calmly 做法**：内置衬线 / **等宽（默认）** / 无衬线三选一，桌面版在分隔线下再列系统全部字体；另有 OpenDyslexic 模式（W：同上帮助页）。CSS 侧为 `Serif` / `Roboto Mono` / `Open Sans` / `OpenDyslexic` 四条族链（R：L3822–3841）。
- **意图**："打字机"气质从字体开始：等宽是默认，让空白页先像稿纸而不是文档；衬线/无衬线是"出版稿"选项。
- **可借鉴**：字体切换只暴露 3 个语义档（衬线/等宽/无衬线），系统字体列表藏在分隔线下——这是一个很好的"默认不吓人"的设置层级样板。
- **不该照搬**：默认等宽会让 CJK 字宽与标点节奏整体变形（等宽西文 + 全角中文混排时基线观感不一致），Veil 的正文字体契约（`SANS_FAMILIES` / `MONO_FAMILIES`）与中文长文优先的用户群不匹配；OpenDyslexic 属于无障碍能力，按既定边界不做。
- **Veil 落点**：`tokens.rs::typography::{SANS_FAMILIES, MONO_FAMILIES}`（[tokens.rs](../../crates/veil-ui/src/tokens.rs#L405-L407)）、`view/settings/model.rs` 的 `FONT_PRESETS`。只借"3 档 + 分隔线下的系统字体"这一设置层级，默认仍为无衬线。

#### A4｜行距五档 + 段距开关
- **Calmly 做法**：行距为单倍 / 1.25 / 1.5 / 1.75 / 双倍，实现为 150% / 175% / 200% / 250% / 300%（R：L841–853，注意档名与百分比并非线性对应）；另有"Margin between paragraphs"开关，关掉即段落紧贴（`.nomarginsbetweenP` 把上下内边距归零，R：L5243–5258）；这些**只影响屏幕**，只有字体与字号进入 PDF（W：帮助页原文）。
- **意图**：把"排版"拆成两个独立旋钮（行内、段间），并明确"屏幕排版 ≠ 纸面排版"，避免用户以为改了屏幕就会改文件。
- **可借鉴**：① 段距单独开关（Veil 的空行是语义，不能关，但可以给"紧凑/舒适"两档）；② "屏幕设置不写入文件"要在设置项旁明说（Veil 已有此性质，但没有文案表达）。
- **不该照搬**：五档行距 + 300% 上限会让"文档看起来像另一个产品"，破坏 Veil 的像素契约与版心列宽推导；且档名（1.25）与实际值（175%）不一致，属于命名债（I）。
- **Veil 落点**：`view/settings/model.rs`（若做"紧凑/舒适"两档）、`tokens::doc::{PARA_GAP, BLANK_LINE_LINES}`。建议**先不做**行距档位，只在设置里加一行"屏幕排版不影响导出"的说明（文案属 UX，落 `i18n/key.rs`）。

---

### 3.B 留白与节奏

#### B1｜版心五档：646 / 846 / 1072 / 1296 / 百分比
- **Calmly 做法**：`Text width` 五档，narrow 约 60 字符（"the width of a book"），medium / wide / two extra-wide / full；CSS 为 `max-width: 646 / 846 / 1072 / 1296 / calc(75% + 50px) / 100%`，默认 `800px`（W：帮助页；R：L715–731）。
- **意图**：宽度是**阅读长度**的函数，而不是"窗口越宽字越多"；60 字符 ≈ 一本书的行长，是它给"长文"的默认答案。
- **可借鉴**：用"字符数"而不是"像素"向用户描述宽度档（"about 60 characters, the width of a book"），这句话本身就是好的设置文案。
- **不该照搬**：646→846 的档距是 200 px 且全部硬编码，没有从字号派生的规则；Veil 的版心由 `READABLE_COLS × 字宽` 推导（40 全角列），换成 Calmly 的固定像素会破坏 CJK 列宽契约。
- **Veil 落点**：`doc::READABLE_COLS`（[tokens.rs](../../crates/veil-ui/src/tokens.rs#L425-L426)）与 `theme::DocMargin` 五档。只借"用字符数解释宽度"的文案策略，不改几何来源。

#### B2｜编辑区内边距 48 / 50 px
- **Calmly 做法**：可编辑层 `padding: 48px`，顶部单列 50 px（R：L733–739）。相对 18 px 正文即 ≈2.7 em。
- **意图**：让首行永远不贴窗口顶/侧，给"进入写作"一个视觉缓冲；顶边 50 而非 48，是为了不和顶部条的可拖拽区打架（I，CSS 注释未明说）。
- **可借鉴**：内边距从同一组数值（48/50）派生、且是 4 的倍数；顶部略大于侧边这一"不对称"是有理由的。
- **不该照搬**：Veil 有 Win11 Mica 标题栏 + 自绘菜单栏，窗口顶部的安全区由 chrome 决定（`MENU_H=30`），不能照抄 50 px。
- **Veil 落点**：`doc::MARGIN` 与 `theme::DocMargin`、`chrome::MENU_H`。若要改，必须同时给 125/150/200% 的 snap 值（契约 §2.10 的像素标注表）。

#### B3｜段距 18 + 18 px（可一键归零）
- **Calmly 做法**：段落（以及标题、列表）上下各 18 px 内边距，`p` 自身 `margin: 0`（R：L1208–1212、L5231–5244）；关闭"段间空白"后同一组选择器归零（R：L5243–5258）。
- **意图**：段距只有一个来源——块的上下一对内边距；标题不另设前/后距，因此"任何两个块之间的距离"永远可预测。
- **可借鉴**：**段距只允许一个数**。Veil 现在是"空行 1 行 + PARA_GAP 10"两个来源叠加（22+22+10=54 px = 2.45 行），这正是 P0 视觉审计 D8 指出的节奏问题；Calmly 用一个 36 px（2 em）证明了"单一来源"可行。
- **不该照搬**：Calmly 的段距与标题间距同值（标题不额外留白），在 Veil 的 WYSIWYM 里会让 `## 标题` 与上段粘在一起；且 36 px @18 px = 2 em，比 Veil 提案的 16 px 总距大一倍多，会显著降低每屏信息量。
- **Veil 落点**：`tokens::doc::{PARA_GAP, BLANK_LINE_LINES, HEADING_GAP}`（[tokens.rs](../../crates/veil-ui/src/tokens.rs#L420-L427)）、`document/block_index.rs` 的块间距累计。按 P0 提案：空行 8 px + `PARA_GAP` 8 px = 42 px 总距；标题保留"前距 ≥ 后距 ×2"。

---

### 3.C 色彩与对比

#### C1｜六主题 + 一个自定义色（自动派生）
- **Calmly 做法**：Light / Dark / Black（OLED）/ Sea / Dune / Classic（八十年代蓝底白字），外加第七个色板"自选底色"，应用自行推导文字与菜单色（W：`help/focus-and-appearance/themes-and-colors/`）。CSS 侧 6 组主题变量：`body`（Light，33 个变量）、`.darkmode`、`.bluemode`、`.blackmode`、`.dunemode`、`.oldschool`（各 24–25 个）（R：L5–L170）。
- **意图**：主题是"氛围"而非"皮肤"——每个主题改的是**底色 + 文字 + 菜单 + 选区**这一组耦合值，保证对比关系不破；自定义色只让用户选底色，其余由系统算，避免用户做出不可读的组合。
- **可借鉴**：**自定义主题只开放"一个旋钮"（底色）**，派生规则由产品持有。这比 Veil 现在"三套内置主题"更克制，也比 Typora 的"自定义 CSS"更安全。
- **不该照搬**：六主题与 Veil 的色彩预算（正文 ≤3 类彩色）无关，但会带来 6 套对比度矩阵的维护成本；Veil 的 `theme_matrix_tests` 是三主题 × 全矩阵，扩到 6 套的成本是线性的。另有 `Classic` 的 `rgb(0,0,170)` 蓝底，与 Veil "冷调中性 + 单一强调色"的基调冲突（I）。
- **Veil 落点**：`theme/tokens.rs`、`theme_matrix_tests.rs`。建议**不扩主题数量**，只借"自定义底色 → 派生"的交互模型，作为后续"Sepia/纸色"决策（契约文首已冻结：不做 Sepia）的备选路径。

#### C2｜明确不跟随系统深浅色
- **Calmly 做法**：帮助页原文："Calmly Writer does not switch theme with the system's light and dark mode: the theme you choose is the theme you get, at any hour."（W）
- **意图**：避免"白天截图是白、晚上截图是黑"的不确定性；对以"氛围"为卖点的产品，用户的审美选择优先级高于系统的省电/时段建议。
- **可借鉴**：把"主题是用户资产"写进设置文案（Veil 的 `ThemeMode::System` 会让截图随系统变，视觉回归基线需要固定主题）。
- **不该照搬**：Win11 用户的系统预期是"跟随"，且 Veil 已有 `ThemeMode::{System, Light, Dark}` 与三主题矩阵；取消跟随会引发"为什么晚上打开还是白的"的负反馈。
- **Veil 落点**：`theme.rs` 的 `ThemeMode`、`interaction_menu::dispatch` 的 `ThemeSystem/Light/Dark`。**判定：保留跟随**，但在视觉回归与文档截图里强制固定主题（已有做法，保持）。

#### C3｜单强调色 + 可换文字/光标色
- **Calmly 做法**：全局唯一强调色 `rgb(59,130,246)`，在样式表中被引用 13 次（R）；文字色可选默认/蓝/粉/绿/橙/自定义，光标色同理，光标形可选竖线/方块/下划线（W）。
- **意图**：界面只允许一个"可点击"的颜色；个性化被限制在**正文与光标**这两个不承载控件语义的位置。
- **可借鉴**：**"一个强调色"是硬约束**，且强调色的使用点可枚举（13 处）；光标颜色与正文色分离（默认蓝光标 `rgb(42,186,255)`），让光标永远比文字更显眼（R：L859）。
- **不该照搬**：允许用户改正文色会直接击穿对比度矩阵（Veil 的 7:1/4.5:1 门禁无法对任意用户色成立）；光标形状三选一属于"可玩性"，与 Veil 的极简定位不符。
- **Veil 落点**：`theme::Theme` 的 `accent` / 契约 §1（色彩预算）。建议把"accent 只用于填充底、文字用 `accent_fg`"（P0 §3.4 已提）写进契约，并把"accent 使用点清单"做成可 grep 的门禁。

#### C4｜每个主题 24–33 个颜色变量
- **Calmly 做法**：Light 33 个（含浮层/工具提示/分段控件/选区/焦点环等），其余主题 24–25 个；整份样式表去重后 148 个颜色字面量（R，统计命令见 §9）。
- **意图**：颜色变量的数量≈"产品需要区分的表面数"，不是"设计师能想到的颜色数"。
- **可借鉴**：把"变量数量"当作可审计指标：新增一个颜色必须对应一个新的**表面**，否则复用。
- **不该照搬**：148 个字面量说明变量并没有完全收口（仍有多处直写 `rgba()`），这是"有令牌但没有门禁"的状态——正是 Veil P0 审计 D1–D10 要避免的。
- **Veil 落点**：`tokens.rs::palette`、`color_lint_tests.rs`。建议把"新增颜色必须登记到 palette 且被门禁覆盖"作为契约条款（Veil 已有 `color_lint_tests`，可直接扩）。

#### C5｜对比度实测（复算）
- **Calmly 做法**：正文/底色对比度很高（10.57–16.83:1），但**主按钮白字压在强调色上只有 3.68:1**；焦点模式压暗后的文字合成对比度仅 1.38–1.77:1（复算，输入值取自 R 级 CSS）。
- **意图**：正文可读性优先；按钮与"压暗态"被当作装饰性表面处理，没有单独的门槛。
- **可借鉴**：正文 10:1 以上的"纸感"来自**深灰文字 + 非纯白底**（60/250 而不是 0/255），这比纯黑纯白更柔和，且不牺牲对比度。
- **不该照搬**：3.68:1 的按钮文字与 1.38:1 的压暗文字都不能进 Veil——P0 已实测 Veil 自己也有 2.15/3.95/4.28 的失败组合，说明这类问题一旦没有矩阵就会复现。
- **Veil 落点**：`theme_matrix_tests.rs` 与契约 §7。建议新增"accent 填充底上的文字 ≥4.5"与"压暗态 ≥3.0"两行（P0 §3.5 已列）。

| 组合（Calmly） | 实测 | Veil 对应门禁 |
|---|---:|---|
| 正文 `rgb(60,60,60)` / 底 `rgb(250,250,250)`（Light） | 10.57 | ≥7.0（PASS） |
| 正文 `rgb(230,230,230)` / `rgb(36,36,36)`（Dark） | 12.44 | ≥7.0（PASS） |
| 正文 / 底（Black / Sea / Dune / Classic） | 16.83 / 11.71 / 12.14 / 10.65 | ≥7.0（PASS） |
| 白字 / 主按钮 `rgb(59,130,246)` | **3.68** | ≥4.5（**FAIL，不照搬**） |
| 压暗 20% 后的正文 / 底（Light…Classic） | **1.42 / 1.78 / 1.55 / 1.77 / 1.45 / 1.38** | ≥3.0（**FAIL，不照搬**） |

---

### 3.D 焦点模式与打字机模式

#### D1｜焦点模式：非当前段落 `opacity: 0.2`，滑块可调
- **Calmly 做法**：`Ctrl+M` 切换；除当前段外全部淡出，透明度 0.2 为默认（`--focusmodeopacity: 0.2`），设置里有滑块"from barely dimmed to almost invisible"；淡化过渡 0.25 s，当前块恢复 0.1 s（W：`focus-mode-and-full-screen`；R：L1–3、L973–982、L1049–1057）。
- **意图**：焦点模式的作用是"把页面缩到一句话"，因此允许**极低**的可读性；被淡出的内容不是给人读的，是"还在那里的证据"。
- **可借鉴**：① 强度可调（滑块）而不是布尔开关；② 当前块的恢复速度快于背景淡化（0.1 s vs 0.25 s），让"跟着光标走"的感觉更跟手。
- **不该照搬**：0.2 的透明度合成后只有 1.4–1.8:1，违反 Veil 契约 §5 规则 4（压暗正文 ≥3:1）；且 Veil 是整块矩形遮罩（`paint/mod.rs` 的 `focus_dim_alpha`），机制不同，照搬数值没有可比性。
- **Veil 落点**：`paint/mod.rs` 的 `focus_dim_alpha(config.focus_dim_percent)` 与契约 §5 规则 4。只借"强度可调"，档位限定在契约 alpha 阶梯（28% / 40% / 48%；v4.1 K4 将 55% 收窄为 48%），默认 40%。

#### D2｜打字机滚动：恒开、无设置
- **Calmly 做法**：帮助页原文："The text always scrolls so that the line you are writing stays around the middle of the window… **There is no setting for it.**"（W）
- **意图**：把"视线不动"当成编辑器的物理属性，而不是偏好项；少一个开关就少一次"我是不是开错了"的自我怀疑。
- **可借鉴**：对**已经被证明普遍有益**的行为，不给开关——这是"少即是多"在设置层面的落地方式。
- **不该照搬**：Veil 已有 `Typewriter` 切换（`MenuAction::ToggleTypewriter`）与 `TYPEWRITER_ANCHOR = 0.42`；移除开关会破坏既有用户肌肉记忆，也会让"我不喜欢页面自己滚"的用户无路可走。
- **Veil 落点**：`paint_overlay.rs::TYPEWRITER_ANCHOR`（[paint_overlay.rs](../../crates/veil-ui/src/paint_overlay.rs#L13-L22)）。建议：保持开关，但把默认锚点从 0.42 提到 0.5（与 Calmly "around the middle" 对齐），并把该值登记进 `tokens::doc`（P0 §2.9 已列）。

#### D3｜光标：可静态、可打字时隐藏
- **Calmly 做法**："Hide caret when typing"（打字时不显示光标，停手即回）、"Non-blinking caret"（不闪）、"Caret shape"（竖线/方块/下划线）；CSS `caret-animation: manual` 支撑不闪（W；R：L906、L859）。
- **意图**：闪烁是"系统在提醒你它在等你"，与"沉浸"相冲突；静态光标更像钢笔尖。
- **可借鉴**：**"打字时隐藏光标"** 是一个极低成本、极高"高级感"的细节，且不改变任何几何。
- **不该照搬**：完全去掉闪烁会让部分用户找不到插入点（尤其大屏、低对比主题）；光标形状属于装饰。
- **Veil 落点**：`app/mod.rs` 的 `CURSOR_BLINK = 600ms`（[app/mod.rs](../../crates/veil-ui/src/app/mod.rs#L56)）、`app/frame.rs::blink_active`。建议新增设置项"停笔后显示光标"（打字期间不绘制光标，暂停 500 ms 后恢复闪烁），判据：键盘事件后 500 ms 内光标 alpha = 0，之后恢复既有 600 ms 半周期。

#### D4｜全屏与 Esc
- **Calmly 做法**：`F11` / `⌃⌘F` 全屏，`Esc Esc` 退出；Esc 同时关闭搜索、目录、文档面板、菜单并让标签回来（W：`the-window`）。
- **意图**：全屏是"模式"，Esc 是"退出一切模式"的单一约定。
- **可借鉴**：**Esc 语义收敛**——一个键负责所有"退出当前层"，用户不需要记 N 个关闭方式。
- **不该照搬**：`Esc Esc`（按两次）在桌面是少见约定，Veil 的 Esc 已用于关闭浮层/搜索，加"两次退全屏"会造成歧义。
- **Veil 落点**：`interaction` 的 Esc 路由、`MenuAction::ToggleFullscreen`。建议：全屏退出仍用 `F11`，Esc 只关最上层浮层（保持现状），在帮助里明确层级。

---

### 3.E 极简 chrome

#### E1｜顶部条：hover 出场，打字后延迟 1 s 淡出
- **Calmly 做法**：静止态看不到任何条；鼠标到窗口顶边才出现"菜单按钮 + 标签 + ＋"；开始打字后 `opacity 0.25s ease-out` + **`delay 1s`** 再淡出（W：`the-window`；R：L1943–1976，含 `translateY(-18px)` 与 `.hide-delayed` 的 `transition: … 0.25s ease-out 1s`）。
- **意图**：屏幕只有纸。控件不是被"藏起来"，而是**在你不需要时不存在**；1 s 的延迟保证"打完一句想点标签"时它还没走。
- **可借鉴**：① 延迟淡出（而不是立即消失）；② 位移只有 18 px（≈1 行），不做大幅滑入；③ 出场由"指针到顶边"触发，不占用快捷键。
- **不该照搬**：Veil 的菜单栏是自绘的主要功能入口（含 20+ 动作），整体隐藏会让"找一个不常用命令"变难；Windows 用户也习惯看到菜单栏。
- **Veil 落点**：`chrome/mod.rs` 的 `MENU_H/STATUS_H` 与 `paint_overlay` 的 Fade（`anim.rs`）。建议作为 **P1 可选项**："沉浸"模式下菜单栏/状态栏按 E1 规则淡出（1 s 延迟 + 120 ms 淡出，保持 Veil 单一时长），判据：静止 2 s 后可见控件数 = 0，鼠标移入顶边 100 ms 内恢复。

#### E2｜去掉系统标题栏（Win/Linux）
- **Calmly 做法**：Windows/Linux 无系统标题栏，最小化/最大化/关闭放在自定义顶部条右端；macOS 保留系统按钮（W：`the-window`）。
- **意图**：少一条 32 px 的灰色带，就多一行文字的空间；同时让顶部条与内容同底。
- **可借鉴**：把窗口控制按钮并入"内容顶边"，而不是另一条 bar。
- **不该照搬**：Veil 已经做了自绘标题栏 + Mica（`docs/adr/ADR-005-self-drawn-chrome.md`），但把按钮放进"hover 才出现"的条里，会在用户想关窗时先等它出现——Calmly 的按钮常驻在条右端，这点不能省。
- **Veil 落点**：`ADR-005`、`app.rs` 的窗口属性。**判定：已具备，不新增**；若做 E1，窗口按钮必须常驻。

#### E3｜滚动条打字时隐藏
- **Calmly 做法**：滚动条在写作时隐藏，鼠标移到右边缘才出现（W：`the-window`）。
- **意图**：滚动条是"位置指示器"，写作时不需要位置，只需要下一句。
- **可借鉴**：以"指针位置"而非"是否在滚动"作为显示条件，避免滚动时闪。
- **不该照搬**：Veil 的滚动条只有 12 px 且已是低对比（`SCROLL_W=12`），隐藏带来的"我现在在文档哪里"的焦虑大于收益；且 Veil 有大纲面板承担定位。
- **Veil 落点**：`chrome::SCROLL_W`、`chrome/paint.rs`。**判定：不做**，列入 §5。

#### E4｜右下角计数器
- **Calmly 做法**：右下角常驻"字数 / 字符 / 阅读时间"，旁边两个小按钮（目标、显示项），`Ctrl+Shift+C` 可在打字时隐藏（隐藏后数字仍在主菜单里）（W：`word-count-and-targets`）。
- **意图**：把"进度"放在视线之外的角落，且**允许彻底消失**；隐藏不是删除，菜单里仍可查。
- **可借鉴**：① 计数器可隐藏但数据不丢；② 阅读时间默认按 270 wpm（"average adult reading silently"）——一个具体、可解释的默认值。
- **不该照搬**：写作目标（`312 of 1,500 words`）是"目标管理"，会引入 gamification 语义，与 Veil "不做 streak"的定位冲突（虽然 Calmly 自己也说不做 streak，但目标计数本质相同）。
- **Veil 落点**：`chrome/mod.rs` 的 `StatusStats`、`stats.rs`。建议：状态栏已有字数/行列，补"阅读时间"可选显示；不加目标。

#### E5｜目录图标：有标题才出现
- **Calmly 做法**：文档出现第一个标题后，右上角才出现目录图标；无标题的文档里"它根本不在"；隐藏标签时它随标签一起淡出（W：`headings-and-table-of-contents`）。
- **意图**：**控件存在性 = 内容存在性**，而不是"功能存在性"。空文档不该有一个点不开的按钮。
- **可借鉴**：条件化 chrome（conditional presence）。这是"可见控件数"能压到 0 的关键手法之一。
- **不该照搬**：Veil 的大纲入口在菜单里（`ToggleOutline`），不在屏幕上，已经满足"不占可见面积"；再加一个浮动图标反而增加视觉噪音。
- **Veil 落点**：`interaction_menu` 的 `ToggleOutline`、`view/outline.rs`。**判定：不新增浮动图标**，但可把"文档无标题时大纲面板显示空态文案"作为一致性改进。

---

### 3.F 菜单与设置

#### F1｜单一汉堡菜单（9 项）
- **Calmly 做法**：菜单按钮只有三横线；菜单项为 new / open / documents / save / save as / export / print / full screen / settings，多数右侧标快捷键（W：`the-window`）。
- **意图**：文件生命周期 + 视图 + 设置，全部收进一个入口；没有"文件/编辑/视图/帮助"四个顶级菜单。
- **可借鉴**：**一个入口 + 右侧快捷键提示**，是"极简 chrome"与"可发现性"的折中；`Documents` 作为菜单项直接展开侧栏，而不是独立的第五个按钮。
- **不该照搬**：Veil 现有菜单已按动作分组（文件/编辑/视图/格式/帮助），改成单列 9 项会把 20+ 动作藏进二级；且 Veil 的菜单栏承担"当前文档状态"的可视锚点。
- **Veil 落点**：`chrome/mod.rs` 的 `MenuAction` 与 `paint.rs`。只借"菜单项右侧显示快捷键"（Veil 已部分具备，可补齐一致性）。

#### F2｜设置五个分区
- **Calmly 做法**：`Page`（主题/字体/字号/宽度/行距）、`Formatting`（Markdown 快捷输入的三个开关、工具栏）、`Customization`（打字音、OpenDyslexic、标签分组）、`Saving and backups`、`Distraction free`（焦点模式及其滑块、隐藏光标、非闪烁光标、打字时隐藏标签）（W：各帮助页）。
- **意图**：分区按**用户的心理任务**命名（"让页面像我的" / "分心"），而不是按实现模块（"外观" / "编辑器"）。
- **可借鉴**：`Distraction free` 这个分区名——把"少"做成一个可参观的地方，而不是散落在各处的开关。
- **不该照搬**：Veil 设置项少（主题、边距、字体），硬套五个分区会出现空分区；分区名应等设置项数量到位后再定。
- **Veil 落点**：`view/settings/{model,layout}.rs`。建议：新增设置项时统一进 `Distraction free` 组，而不是散落到"视图"。

#### F3｜分段选择器 + 滑块 + 色板
- **Calmly 做法**：主题用色板网格，宽度/行距/字号用分段选择器（segmented），焦点强度与音量用滑块；分段控件圆角 `--radius-control: 6px`，内部滑块 `calc(6px - 3px) = 3px`，复选框 `3px`（R：L43–45；W：帮助页配图描述）。
- **意图**：同一类"多选一"永远用同一种控件；圆角做**几何派生**（内件 = 外件 − 内边距），保证同心。
- **可借鉴**：**派生式圆角**（`radius_segment = radius_control − 3`）——这是"像素对齐"之外更容易被忽视的一条；Veil 的 `CORNER_RADIUS=6 / DIALOG_RADIUS=8` 目前是并列两个值，没有派生关系。
- **不该照搬**：分段选择器需要 1 px 轨道与内阴影配合，Veil 自绘（无 GUI 依赖）成本高；且 Veil 设置项当前用行式布局已足够。
- **Veil 落点**：`tokens.rs::surface::{CORNER_RADIUS, DIALOG_RADIUS}`。建议只借"派生"思想：新增 `RADIUS_CONTROL`(=4) 与 `RADIUS_SEGMENT = RADIUS_CONTROL − PAD`，写成 const 表达式并加断言。

#### F4｜不做快捷键自定义
- **Calmly 做法**：快捷键固定，按平台惯例；没有自定义界面（W：`keyboard-shortcuts` 全表）。
- **意图**：快捷键是产品的一部分，不是配置项；少一个配置页，少一类"我的快捷键丢了"的支持工单。
- **可借鉴**：**不把一切都做成可配置**。
- **不该照搬**：Veil 已有多套快捷键与 IME/输入法冲突风险（CJK 用户尤其），完全不支持自定义在中文环境会挨骂；但可以"不做图形化改键器"，只提供配置文件覆盖（Veil 已有 config）。
- **Veil 落点**：`docs/adr/ADR-007-config-theme.md`、`config` 读取路径。**判定：不做改键 UI**，保留配置文件级覆盖。

---

### 3.G 文件与导出

#### G1｜四种保存格式 + 专有 `.calmly`
- **Calmly 做法**：`.calmly`（默认，"a plain text file inside, readable with any editor"，实际为 HTML 容器）/ `.md` / `.txt` / `.html`；`.docx` 只导入不保存；可设"新文档默认格式"（W：`files/formats`）。
- **意图**：默认格式必须能装下"评论 + 脚注 + 书写方向"这些 Markdown 装不下的东西，但又要能被任意编辑器打开——所以选了一个"文本化的 HTML"。
- **可借鉴**：**默认格式的能力上限 = 产品功能的超集**；同时明确告诉用户"与别的工具协作就选 .md"。
- **不该照搬**：Veil 的哲学是"源码即真值、往返字节一致"（`docs/review/P0-feature-parity.md` §4），引入一个专有容器会直接破坏这一条；用户会问"我的文件为什么变了"。
- **Veil 落点**：`docio.rs`、`main.rs` 的原子写。**判定：不引入专有格式**，Markdown 即真值；`comments`/`footnotes` 若要做，必须找到 Markdown 内的表达（Calmly 的脚注用 `[^1]`，可借鉴）。

#### G2｜自动保存：改动后约 2 秒、桌面默认关
- **Calmly 做法**："the document is written to its file as you type, a couple of seconds after each change"；桌面默认关、Android 默认开；打开时 Save 项会消失；只对 `.calmly`/`.md` 生效，`.txt/.html/.docx` 不自动保存（会丢内容）（W：`files/saving-and-autosave`）。
- **意图**：自动保存是"能力"不是"强制"；对会丢失表达力的格式（txt/html/docx）拒绝自动保存，是一种**防数据损失的克制**。
- **可借鉴**：① "不能无损保存的格式，就不自动保存"这条判断非常专业；② 自动保存开启后把 Save 菜单项移除，UI 不撒谎。
- **不该照搬**：Veil 的默认是自动保存 + 备份（`autosave.rs`），且 Markdown 是无损的，Calmly 的格式门槛在 Veil 不存在。
- **Veil 落点**：`autosave.rs`、`chrome` 的保存状态文案。建议：当保存目标为只读/不可无损格式（如导出 HTML）时，状态栏明确"不自动保存"，避免同类风险。

#### G3｜备份、版本历史与 15 天回收站
- **Calmly 做法**：每个标签都有独立备份；关闭未保存的标签会进"closed documents trash"，保留 15 天；版本历史可回退（W：`files/backups-and-previous-versions`）。
- **意图**：把"悔棋"做成默认能力，而不是弹窗劝阻（"是否保存？"只有一个正确答案时，弹窗就是噪音）。
- **可借鉴**：**关闭即入回收站（15 天）** 比"是否保存"对话框更安静，也更安全。
- **不该照搬**：15 天是产品策略（要维护回收站目录与策略）；Veil 已有版本历史（`VersionHistory`）与外部修改检测，再叠一层回收站会引入第三套恢复语义。
- **Veil 落点**：`view/history`、`document::ExternalState`。建议：只借"关闭未保存文档时，文案给出可恢复路径"这一 UX 细节。

#### G4｜导出 docx / PDF；HTML 与 MD 走"另存为"
- **Calmly 做法**：Export 只给 Word 与 PDF；HTML/Markdown 不是"导出"而是"另存的格式"；PDF"按屏幕上的字体与字号排版，没有页边距设置"，脚注放文末（W：`files/export-and-print`）。
- **意图**：区分"导出（给别人看）"与"另存（给自己改）"两个动作，避免用户在 Export 菜单里找 .md。
- **可借鉴**：菜单语义分组（Export vs Save as）比"一个大导出菜单列 8 种格式"更清楚。
- **不该照搬**：PDF 无页边距/纸张设置，在中文公文/论文场景不可接受；Veil 的 PDF 管线（`platform/pdf_layout/`）已有纸张与版式参数，不应收回。
- **Veil 落点**：`interaction_menu` 的 `Export` / `ExportPdf` / `SaveAs`、`pdf_layout`。建议：菜单文案区分"导出 PDF"与"另存为 Markdown"，不加新格式。

#### G5｜Front Matter 原样保留
- **Calmly 做法**：文件顶部的 YAML/TOML/JSON front matter "kept out of the way and written back unchanged when you save"，保证静态站点生成器的文件能往返（W：`files/formats`）。
- **意图**：编辑器不拥有文件的全部语义，元数据属于工具链。
- **可借鉴**：**往返保真是可宣传的能力**，它能直接换来"敢在真实项目里用"的信任。
- **不该照搬**：Veil 已有 Front Matter 折叠条（`FM_COLLAPSED_H`），策略已存在；不需要照搬其"折叠不可见"的呈现。
- **Veil 落点**：`block_index` 的 Front Matter 折叠、`docio` 的往返测试。建议：把"front matter 字节级往返"列为门禁用例（若尚无）。

---

### 3.H 模式切换

#### H1｜Esc 是统一出口
- **Calmly 做法**：Esc 退出全屏、关闭搜索/目录/文档面板/菜单、让标签回来（W：`the-window`）。
- **意图**：一个"离开当前层"的通用手势，减少模式焦虑。
- **可借鉴**：把"Esc 的层级顺序"写成文档（Veil 已实现类似逻辑，但缺一份对用户的说明）。
- **不该照搬**：Calmly 的 `Esc Esc` 退全屏，与"Esc 关浮层"存在语义重叠；Veil 不引入双击 Esc。
- **Veil 落点**：`interaction` 的 Esc 路由、`docs/manual-test-veil.md`（补一条 Esc 层级走查）。

#### H2｜三种"少"的组合方式
- **Calmly 做法**：焦点模式（淡出其它段）、全屏（去窗口边框）、打字机（光标居中）三者互相独立，可任意组合；打字机恒定开启（W：`focus-mode-and-full-screen`）。
- **意图**：不做一个"禅模式"总开关，而是三个正交维度，用户自己组合。
- **可借鉴**：**正交**比"预设模式"更好维护，也更少"这个模式和那个模式能不能一起开"的疑问。
- **不该照搬**：Veil 的 `focus` 与 `typewriter` 已经正交（`writing.focus` / `writing.typewriter`），不需要改；但"焦点 + 打字机 + 全屏"的组合缺少一个一眼可懂的入口（现在是三个菜单项）。
- **Veil 落点**：`ui_state.writing`、`interaction_menu` 的 `ToggleFocus/ToggleTypewriter/ToggleFullscreen`。建议：菜单里把三项相邻放置并标注当前状态（Veil 已有勾选态，保持）。

#### H3｜预览标签（斜体）与"点开即替换"
- **Calmly 做法**：从 Documents 面板单击打开的是"预览"：标签名斜体，下一个点击替换它；一旦输入或保存就变成正式标签（W：`tabs-and-windows`、`files/documents`）。
- **意图**：减少"我只是看一眼"造成的标签爆炸。
- **可借鉴**：**预览语义**（临时 vs 固定）是长文/多文件场景的高价值细节。
- **不该照搬**：Veil 无标签页，单文档单窗口；引入预览标签等于引入标签系统，属于产品级新增。
- **Veil 落点**：无（Veil 无 tabs）。若未来做 `Documents` 面板，可直接采用该语义。

#### H4｜没有"源码模式"
- **Calmly 做法**：始终 WYSIWYG，标记在输入后消失；"Nothing is left to render later: the document on screen is the document"；可以关掉三条 Markdown 快捷输入规则，但没有独立源码视图（W：`formatting-as-you-type`）。
- **意图**：拒绝"两种真相"，避免用户在两种视图之间校对。
- **可借鉴**：这句话本身是很好的产品立场文案，可直接对标 Veil 的"源码即真值"。
- **不该照搬**：Veil 的模型相反（源码为真值 + 光标处展开标记 + 可选源码模式），且这是 Veil 的核心差异；不能为了"像 Calmly"而收起源码模式。
- **Veil 落点**：`mode.rs`、`MenuAction::ToggleSourceMode`。**判定：保留**，并把"单一真相"的表述改成 Veil 自己的版本（"文件就是所见，标记只在光标处出现"）。

---

### 3.I 动效与反馈

#### I1｜0.2 s 主导 + 全部 ease-out
- **Calmly 做法**：全样式表 41 处 `0.2s`、15 处 `0.1s`、14 处 `0.25s`、8 处 `0.12s`、4 处 `0.15s`、6 处 `0.18s`；缓动一律 `ease-out`（R，统计见 §9）。
- **意图**：快、无回弹、无弹簧；动效只服务于"状态变化被看见"，不表演。
- **可借鉴**：**单一缓动 + 极窄时长带（0.1–0.25 s）**；并且大量使用 0.2 s 这一"中间值"。
- **不该照搬**：六个时长档对 Veil 的"只有 120 ms"纪律来说是退步；Veil 的单值策略更容易做"关闭动画后逐像素等同静态"的判据。
- **Veil 落点**：`tokens::motion::FAST`（[tokens.rs](../../crates/veil-ui/src/tokens.rs#L467-L478)）。**判定：保持 120 ms 单值**；若为焦点模式新增"大面积淡化"，见 V-C7。

#### I2｜焦点模式的 0.25 s / 0.1 s 双层节奏
- **Calmly 做法**：非当前块 0.25 s 淡出，当前块 0.1 s 提亮（R：L973–982、L1049–1057）。
- **意图**：**"进入"慢、"跟随"快**——光标移动时当前块立刻清晰，背景缓慢跟上，形成"光在动"的感觉。
- **可借鉴**：两个方向用不同时长，是动效设计里少见的"因果不对称"，成本极低、体感明显。
- **不该照搬**：Veil 当前是遮罩矩形（一次性覆盖所有非当前块），不存在"逐块提亮"的路径；实现不对称需要改绘制结构。
- **Veil 落点**：`paint/mod.rs` 的 focus 绘制、`anim.rs` 的 Fade。建议：暂不改结构，仅在"焦点块边框/底色"这类既有元素上做快慢区分（P2）。

#### I3｜顶部条的 0.25 s + 1 s 延迟
- **Calmly 做法**：隐藏时 `transition: opacity 0.25s ease-out 1s, transform 0.25s ease-out 1s`；显示时无延迟（R：L1974–1976）。
- **意图**：**离场慢、入场快**——避免"刚要点击它却消失了"的挫败。
- **可借鉴**：延迟只加在离场方向，这是"反误触"的标准手法。
- **不该照搬**：Veil 若做沉浸模式，延迟宜用 800–1200 ms，但淡出时长应保持 120 ms（与全局一致），否则会出现第二个时长档。
- **Veil 落点**：`anim.rs`、`chrome/paint.rs`。见 E1 的判据。

#### I4｜打字音（三风格 + 独立音量）
- **Calmly 做法**：Typewriter / Keyboard / Taps 三种，逐键音高微变以防循环感，空格/回车/退格/翻页有独立音，滑块调音量，默认关闭且记忆（W：`typing-sounds`）。
- **意图**：把"打字"变成一个可听的仪式；它不改变任何像素，却显著改变"我在写作"的感受。
- **可借鉴**：**默认关闭 + 记住选择**；"音高微变防循环"是音频细节的范本。
- **不该照搬**：Veil 是单文件、零遥测、体积敏感（5.23 MiB）的产品，塞入音频资产与混音路径会破坏体积与"无多余依赖"的定位；且办公室场景下声音是负体验。
- **Veil 落点**：无。**判定：不做**（列入 §5）。

#### I5｜光标不闪（可选）
- 见 D3，不重复。补充：`caret-animation: manual` 是 CSS 层面的"关掉浏览器默认闪烁"，比"用 JS 定时器画光标"便宜得多（R：L906）。

---

### 3.J 键盘与快捷操作

#### J1｜平台惯例分栏
- **Calmly 做法**：帮助文档用"Windows and Linux / Mac"两列表，逐条给两套键；Mac 上换用 `⌥⌘→` 切标签（因为 `Ctrl+Tab` 被系统占用）、拼写语言无快捷键（W：`keyboard-shortcuts`）。
- **意图**：尊重平台，而不是"一套键走天下"。
- **可借鉴**：**为"被系统占用的组合键"准备替代方案**，并在文档里说明原因。
- **不该照搬**：Veil 当前以 Windows 首发，Mac 尚未实现；提前写两套表会制造"文档承诺 > 实现"的风险（P0 已批评过 README 数字漂移）。
- **Veil 落点**：`input.rs` 的键位表、`docs/manual-test-veil.md`。建议：文档只写已实现平台，未实现平台标 `NOT_RUN`。

#### J2｜长按 Ctrl 显示快捷键提醒
- **Calmly 做法**：单独按住 `Ctrl`/`⌘` 一会儿，底部出现格式快捷键条，松手消失；"It is there for the first weeks, until the shortcuts are in your fingers"（W：`toolbar-and-shortcuts-overlay`）。
- **意图**：**零常驻面积的教学**——不占用任何屏幕，只在用户"想找快捷键"时出现。
- **可借鉴**：这是"首启教学"的最佳形态之一：无弹窗、无 checklist、无进度、可错过。
- **不该照搬**：长按检测需要 300–500 ms 的定时器与"按键未产生输入"的判定，和 IME 组合期可能冲突（中文用户长按 Ctrl 可能触发输入法切换）。
- **Veil 落点**：`input.rs`、`i18n`。建议：改为"按住 Ctrl 时，在状态栏替换为快捷键提示"（不新增浮层），避开 IME 冲突；判据：按下 Ctrl 后 250 ms 内状态栏出现提示，松开立即复原。

#### J3｜F6 把焦点移到菜单
- **Calmly 做法**：`F6` 在文本与菜单之间移动键盘焦点（W：`keyboard-shortcuts`）。
- **意图**：纯键盘用户的"出口"。
- **可借鉴**：一个键完成"从写作到导航"的切换。
- **不该照搬**：Veil 是自绘 chrome，焦点系统不完整（菜单为鼠标路径 + 快捷键直达）。
- **Veil 落点**：`interaction` 键盘路由。**判定：P2**，只有在真正实现键盘菜单导航时才需要。

#### J4｜格式快捷键与列表内 Tab
- **Calmly 做法**：`Ctrl+B/I/U/D/K`、`Ctrl+1…6`、`Ctrl+Shift+B`（引用）、`Ctrl+Shift+7/8/9`（有序/无序/清单）、`Ctrl+Alt+F`（脚注）、`Ctrl+Alt+C`（评论）；列表内 `Tab` 降级、`Shift+Tab` 升级，列表外 `Tab` 插入 em space（W）。
- **意图**：**每个格式都有键**，工具栏只是"给鼠标用户的镜像"；`Tab` 在列表外插入 em space 是"排版级"的细节（中文首行缩进可用两个 em space）。
- **可借鉴**：`Tab` 的双语义（列表内缩进 / 列表外插入全角空格）——对中文写作是刚需；`Ctrl+Shift+7/8/9` 与 Word 一致，迁移成本低。
- **不该照搬**：`Ctrl+1…6` 会与部分输入法/浏览器扩展冲突（Veil 需自行验证）；脚注/评论是 Veil 未实现的能力。
- **Veil 落点**：`input.rs` 的 `Intent`、`editor` 的 Tab 处理、`i18n`。建议：先做"列表内 Tab 缩进 + 列表外插入两个全角空格"，`Ctrl+Shift+7/8/9` 可作 P1。

---

### 3.K 首启与空状态

#### K1｜首启即空白页，无欢迎弹窗
- **Calmly 做法**：帮助页原文："When you open Calmly Writer you see your text and very little else. Everything the app has is still there, but it shows up only when you reach for it."（W：`the-window`）；没有首次启动向导、没有模板库、没有示例文档（W：`install-and-update` 只讲安装与更新）。
- **意图**：第一屏就是"可以开始写"的纸；学习通过"长按 Ctrl"与"hover 顶边"这种零成本方式发生。
- **可借鉴**：**首启不解释自己**。这是"自信产品"的典型姿态，也避免了"关掉向导后什么都不记得"。
- **不该照搬**：Veil 有 Markdown 语法与自绘 chrome 两个需要一点解释的东西（尤其"源码即真值"），完全没有引导会让首批用户不知道"标记为什么会出现"。
- **Veil 落点**：`app.rs` 启动路径、`docs/design/exception-states.md`。建议：不做弹窗，但在**空文档**里用一行 `muted` 文案说明"直接开始输入 Markdown；标记会随光标出现"——文案随第一次输入消失，且不产生额外控件。

#### K2｜试用与授权降级
- **Calmly 做法**：14 天全功能试用；到期后仍可"打开、查看、导出"，但不能编辑，输入授权码恢复；Android 无试用但有 30 天退款（W：`trial-and-license`）。
- **意图**：到期不是"锁死"，而是"只读"——用户的数据永远能拿出来。
- **可借鉴**：**降级而非锁死**：只读 + 可导出，是最不激怒人的付费墙。
- **不该照搬**：Veil 是买断/开源形态（依 `LICENSE-FAQ.md`），没有试用期机制；引入只读降级会带来授权校验代码，与"单文件、无遥测"冲突。
- **Veil 落点**：`docs/commercial/LICENSE-FAQ.md`。**判定：不引入**。

#### K3｜空文档命名与默认目录
- **Calmly 做法**：新文档用首行命名（或 *Untitled*），重名变 `Title (2)`；可选"文件名前缀日期 YYYY-MM-DD"；默认目录 `Documents/Calmly Writer`（W：`files/saving-and-autosave`）。
- **意图**：让"命名"这件事在写作开始后自动完成，而不是在开始时打断。
- **可借鉴**：**首行即标题**（Veil 的快速打开/大纲已用标题语义，可延伸到"未命名文档"的显示名）。
- **不该照搬**：默认往 `Documents/Calmly Writer` 落盘，会在用户没选择时就创建目录；Veil 的"未命名草稿"策略更轻。
- **Veil 落点**：`app` 的草稿命名、`chrome` 的标题显示。建议：未命名草稿在标题栏显示首行前 20 字（灰显），不落盘。

---

### 3.L 长文与分心控制

#### L1｜目录面板（标题缩进 12/24/30/36/39 px）
- **Calmly 做法**：目录项字号 15 px，按级别缩进 12 / 24 / 30 / 36 / 39 px；当前项左侧 2 px 实线高亮；打字时随标签一起淡出（R：L5120–5168；W：`headings-and-table-of-contents`）。
- **意图**：缩进不是等差的（24→30→36→39 递减增幅），越深越紧凑，避免深层标题把面板撑爆。
- **可借鉴**：**非等差缩进**——一个很小的数值设计，让 6 级目录在窄面板里仍可读。
- **不该照搬**：Veil 大纲是独立面板（`view/outline.rs`），有自己的行高与缩进；照搬这组数字会与 `UI_SIZE=13` 的字号不匹配。
- **Veil 落点**：`view/outline.rs`。建议：按 `space` 刻度（4/8/12/16/24）给出大纲缩进，例如 8/16/24/32/40（P2，需渲染确认）。

#### L2｜字数、阅读时间与目标
- 见 E4。补充：评论不计入字数（"they are notes about the text, not the text"）——**统计口径要写清楚**，这是 Veil `stats.rs` 可以借鉴的一条规则（Veil 已有"跳过 Markdown 标记"的测试 `word_count_skips_markdown_markers`，方向一致）。

#### L3｜多标签、分窗口与会话恢复
- **Calmly 做法**：每个文档一个标签；可开第二窗口（各自标签）；退出后下次启动恢复第一个窗口的标签与顺序；系统里双击文件在已运行实例中开新标签（W：`tabs-and-windows`）。
- **意图**：把"多个正在写的东西"当成常态。
- **可借鉴**：会话恢复只恢复"第一个窗口"的标签——**有边界的恢复**，比"恢复所有窗口"更可预期。
- **不该照搬**：Veil 是单文档单窗口（无 tabs），引入标签是产品级新增；且 Veil 有"新建独立窗口"（`MenuAction::NewWindow`），已覆盖"并排看两份"。
- **Veil 落点**：`window_state`。**判定：不做标签**；若要补"最近文件"，`OpenRecent(i)` 已存在，可加强其可达性。

#### L4｜反 streak / 反提醒
- **Calmly 做法**：宣言原文："There are no streaks to keep up and nothing reminding you to come back. Calmly Writer doesn't compete for your attention"（W：`no-ai.htm`）。
- **意图**：不把"写作"变成 KPI。
- **可借鉴**：**不做留存机制**，在文案上明确说出来——这本身是品牌资产。
- **不该照搬**：无（Veil 也没有 streak）。
- **Veil 落点**：`README` / `docs/commercial/LANDING.md` 的定位文案。建议：把"不追踪、不提醒、不做 streak"写进对外定位，与 Calmly 形成同类但更强的对照（Veil 还多一条"无 WebView/无遥测"）。

---

### 3.M 表格与代码

#### M1｜表格：默认 3×3，单元格只装一段，不拖列宽
- **Calmly 做法**：斜杠菜单插入 3 列 3 行（首行表头）；光标在表内时底部出现工具条（加/删行列、删表）；两条兼容规则："a cell holds one paragraph"、"columns are not resized by hand"；表格比版心宽时**溢出到版心之外**而不是压缩列（W：`tables-code-and-quotes`）。
- **意图**：表格是"Markdown 的表格"，不是"电子表格"；一旦允许拖列宽，就必然要往文件里写宽度，破坏纯文本。
- **可借鉴**：**"不拖列宽"是一个有原则的拒绝**，并且用"溢出而不压缩"作为代价补偿——这比"支持拖拽但保存丢宽度"更诚实。
- **不该照搬**：Typora 用户把"拖列宽"当基本操作，Veil 的 `ADR-013-table-layout.md` 已投入列宽策略；完全不支持会明显落后（`docs/review/P0-feature-parity.md` 已把表格编辑列为硬缺口 #1）。
- **Veil 落点**：`docs/adr/ADR-013-table-layout.md`、`view/table.rs`、`view/table_strategy/width.rs`。建议：保留计算列宽，但**列宽不写入文件**（与 Calmly 同立场），并在 UI 上不做拖拽手柄——这样"看起来支持"却不产生格式债。

#### M2｜代码块：无语言选择器，保留语言串，禁智能标点
- **Calmly 做法**：代码块等宽字体、原样保留（"no smart quotes, no Markdown shortcuts, no comments inside it"）；没有语言选择器，但 Markdown 里写的 ```` ```js ```` 会被保留，以便在别处高亮（W：`tables-code-and-quotes`）。
- **意图**：编辑器不假装自己是 IDE；语言串是"给下游工具看的"，不是"给本产品配置高亮用的"。
- **可借鉴**：**保留但不解释** 语言串——极低成本，换来"文件拿到 GitHub 就是对的"。
- **不该照搬**：Veil 已有语法高亮（`ADR-012-syntax-highlighting.md`），完全不提供语言选择会让高亮能力不可发现；且代码块内"禁智能标点"Veil 已做到（源码即真值天然满足）。
- **Veil 落点**：`ADR-012`、`paint/text.rs` 的代码样式。建议：代码块头部的语言标签做成可点击（现为只读 `muted`），这是"保留但不解释"与"可发现"的折中。

---

### 3.N 家族一致性

#### N1｜四款产品共用一套"安静工具"语言
- **Calmly 做法**：Calmly Studio 的四个产品共用同一句自述："Quiet tools for focused work."；每个产品首页都是"一句话主张 + 一个动词按钮 + 大留白"，没有功能矩阵表在首屏（W：`calmly.studio`、四个产品站）。
- **意图**：产品组合本身就是品牌；单个产品不需要靠"功能多"证明自己。
- **可借鉴**：**一句话 + 一个按钮**的首屏结构，以及"同一工作室产品共享设计语言"的纪律（跨产品一致性 > 单产品惊艳）。
- **不该照搬**：Veil 的落地页需要承载"单文件 / 无 WebView / 性能数据"等硬信息（`docs/commercial/LANDING.md` 已有结构），不能只留一句话。
- **Veil 落点**：`docs/commercial/LANDING*.md`、`README*.md`。建议：把"Quiet tools for focused work"式的定位句抽出来，作为 Veil 的对外一句话（当前 README 首屏信息密度偏高，属于 I 级判断）。

---

### 3.O Calmly Script 枝（R24 新增，2026-12-19）

> 证据级别同 §2.1。Script 桌面版**未安装、未购买**：R 级取自官网内嵌演示的打包 CSS（`/_astro/app.CPT4tstv.css`，76,809 字符、单行压缩，只能按**字符偏移**定位）；该 CSS 与安装包 1.1.0 是否逐值一致标 `UNVERIFIED`。

#### O1｜「一页纸 + 顶部让位、底部常驻」
- **Script 做法**：顶部标题条（文档名 + File/Edit/Format/View/Help + Preview/Settings）在打字时淡出，指针移到顶部或 **`Esc Esc`** 召回；偏好项 "Hide the menu bar when typing" **默认开**；Preview 打开期间常驻。**底部 footer 常驻不隐藏**（元素菜单、B/I/U、页/词/场/时长计数器）（W：`/help/getting-started/the-window/`）。
- **意图**：让位只发生在「标题与导航」；工具与进度必须随时可见。
- **与 Writer 的差异**：Writer 隐藏顶部标签栏、计数器可整条隐藏；Script 反而把底部做成常驻带。
- **可借鉴**：① `Esc` 召回（比"移指针到顶边"更快）；② 让位对象限定为导航。
- **不借鉴**：再叠一条底部工具带——Veil 已有状态栏，新增带=新增控件，违反 C2。
- **Veil 落点**：V-C8 必须先回答「底栏是否随顶栏一起退场」；Script 提供了家族内部的反例。

#### O2｜静止态可见控件 ≈13（I 级汇总）
- **Script 做法**：顶部 8 个（5 菜单 + Preview + Settings + 文档名）+ 底部 5 个（元素菜单、B/I/U、计数器），静止态全部可见（W 计数）；**淡化粒度是行**（Focus Mode 暗化非当前行）。
- **判定**：**「≤2」是 Writer 的策略，不是家族策略**。因此 V-C6 的依据只能写「Writer」，不能写「家族一致」；把两条栏一起隐藏，是比两家都更强的取舍，必须单独举证可发现性（S-6）。

#### O3｜字符计量版心 + 固定栏宽
- **Script 做法**：屏幕字体 Courier Prime（默认）/ Courier Prime Sans / Roboto Mono + 系统字体；字号 **50–400%**；行距 1 / 1.25 / **1.5（默认）** / 2；版心按字符计量 `calc(动作列 × 1ch + .9ch + 96px)`，`padding: 84px 48px 40cqh`（W + R：偏移 ≈3480–3700）。
- **判定**：不照搬。Markdown 长文用字符计量会横滚；Veil 的版心是像素列宽（`READABLE_COLS`），换算是单向的。

#### O4｜分页与导出同源（唯一一条架构级可借鉴）
- **Script 做法**：Preview 就是**打印产物本身**，与 PDF/DOCX 页数逐页一致；7 条分页裁决等价 Final Draft（角色名不与台词分离、长台词按句断、每侧 ≥2 行、场景头不落页脚、转场不居页首等）；A4 与 Letter 只动边距，**版心、断页、页数不变**（W：`/help/document-types/how-pages-are-counted/`）。
- **可借鉴**：打印预览必须复用**同一份 layout 结果**，不得另写一套断页。
- **Veil 落点**：`crates/veil/src/platform/pdf_layout` 与打印预览的单一来源。这是纪律，不是新功能。

#### O5｜Focus 0.2 + 滑杆（与 Writer 同源）
- **Script 做法**：`--focusmodeopacity: .2`；`transition: opacity .25s ease-out`；预览侧 `.1s`（W + R：偏移 11 / 5193 / 36526）；快捷键 `Ctrl+M`。
- **判定**：数值不照搬（合成后 1.38–1.77:1，低于 Veil 契约 3:1）；只借「滑杆可调」。

#### O6｜9 套主题 + 导入 VS Code 主题、不跟随系统
- **Script 做法**：Calmly Light（默认）/ Dark / Sea / Dune + GitHub Light、Catppuccin Latte、GitHub Dark、Catppuccin Mocha、Tokyo Night；可导入 VS Code 主题 `.json`；CSS 无 `prefers-color-scheme`（W + R）。
- **判定**：不照搬。Veil 的主题闭集与「跟随系统」已裁决（契约 §十、R-10/R-11）。

#### O7｜动效 0.1–0.25 s / ease-out，无 reduced-motion
- **Script 做法**：时长族 `.1 / .15 / .2 / .25 s`，缓动基本 `ease-out`；CSS **无** `prefers-reduced-motion`（R）。
- **判定**：借时长族纪律（与 Veil `motion::FAST=120ms` / `DIM=250ms` 同量级）；Veil 的「关闭动画」比它完整，不引入第三档。

#### O8｜首启纯空白
- **Script 做法**：首启即空白页，无欢迎页/引导层；示例剧本藏在 Help 菜单（W）。
- **判定**：不照搬。编剧知道下一步；Markdown 用户不知道语法边界，需要最小提示（且提示不得新增常驻控件）。

#### O9｜家族一致性对照（Writer vs Script）

| 项 | Writer | Script | 判定 |
|---|---|---|---|
| 无干扰主张 | "Distraction-Free Writing" | "Professional screenwriting. Without the clutter." | 一致 |
| Focus 快捷键 | `Ctrl+M` | `Ctrl+M` | 一致 |
| 淡化粒度 | 段落 + 滑杆 | **行** + 滑杆 | 收紧 |
| 顶栏隐藏 | 隐藏标签栏，默认开 | 隐藏菜单栏，默认开 | 同策略 |
| 底部条 | 计数器可隐藏 | **常驻不隐藏** | **分歧** |
| 打字机滚动 | 强制常开、无设置 | 帮助无条目（`NOT_RUN`） | 待定 |
| 主题 | 6 + 自定义色，不跟随系统 | 9 + 导入 VS Code 主题，不跟随系统 | 扩展 |
| 字号 | 40–600% | 50–400% | 收紧 |
| 版心 | 5 档列宽可调（R24 复验：6） | 随排版列，不可调 | 收紧 |

**结论（I）**：Script 对 Veil 的审美贡献集中在两条纪律——**只让导航让位、工具与进度不动**，以及**`Esc` 召回**；它同时证明「隐藏底栏」在家族内没有共识。因此 AC-1 若隐藏底栏，必须由用户裁决，并以 S-6 可发现性走查作为放行证据，不能以「家族一致」背书。

---

## 4. 量化回答：Calmly 的"克制"由哪些具体选择构成

### 4.1 十个可数的选择

| # | 维度 | Calmly 的具体值 | 证据 | 与 Veil 现值对比 |
|---|---|---|---|---|
| 1 | 正文字号 / 行高 | 18 px / 150%（≈27 px） | R：L499–501、L720–722 | 16 / 26（1.625） |
| 2 | 字阶层级数 | 6 级中只有 5 个不同字号（H6=正文） | R：L3843–3860 | 6 级中 5 个不同字号（H5/H6 同号） |
| 3 | H1/正文 比 | 2.0 | R | 2.0（屏幕夹取，32/16） |
| 4 | 段距 | 18 + 18 px（唯一来源 `padding-top/bottom`，可切换为 0） | R：L5237–5238（媒体查询 L5007）、`.nomarginsbetweenP` L5247–5260 | 空行 8 + `PARA_GAP` 8（固定像素，见契约 §3.1） |
| 5 | 版心档位 | **6 档** + 默认 800 px：646/846/1072/1296/`calc(75%+50px)`/100% | R：L715、L726–731 | `READABLE_COLS=40` 单档 + 边距 5 档 |
| 6 | 每主题颜色变量 | 33（Light）/ 24–25（其余 5 套） | R：L5–L170 | 三主题 × 约 20 个槽位 + 7 语法色 |
| 7 | 强调色数量 | 1 个（`rgb(59,130,246)`，13 处引用） | R | 1 个 `accent` + `link` 同族（契约 §1 已约束） |
| 8 | 圆角 | **令牌** 3 档：4 / 6 / 8（内件派生 3）；源码字面量 21 种，未收敛 | R：L37–45 | 2 档：6（浮层）/ 8（模态），无派生 |
| 9 | 阴影 | **令牌** 2 档：`0 2px 10px 14%` / `0 12px 32px 28%`；字面量 7 种 | R：L35–36 | 5 层叠加 ×（深色 ×1.25 / 高对比 ×1.35） |
| 10 | 动效 | 10 个归一化时长（0–1.0 s），ease-out 80 / linear 5 / ease 1；无入场动画 | R：统计见 §9 | 1 个时长（120 ms）+ 1 条曲线 |
| 11 | 静止态可见按钮 | 2（右下计数器旁的目标/显示按钮；顶部条 `opacity: 0`） | R：L1847–1976；W：`the-window` | 常驻菜单栏（30 px）+ 状态栏（26 px）+ 滚动条（12 px） |
| 12 | 浮层描边 | 0（CSS 注释明写"加线在每种情况下都更差"） | R：L29–34 | `chrome_border` / `border_strong` 两档线宽参与浮层 |
| 13 | 状态文字对比度 | 白字 / 强调底 **3.68:1**（不达标） | 复算 | 契约 §7 目标 ≥4.5（三主题矩阵，逐项断言） |
| 14 | 压暗态对比度 | **1.38–1.77:1**（不达标） | 复算 | 契约 §5 规则 4：≥3:1 |

> 说明：第 11 行的"2 个按钮"是**静止态**；Calmly 在 hover 顶边、选中文本、进入表格时会临时出现工具条/顶部条/更多按钮。这不是"永远没有控件"，而是"控件不常驻、且总数不超过一只手"。

### 4.2 可以写进 Veil 视觉体验合同的 9 条

> 编号前缀 `V-C` 表示"Visual Contract 候选"。每条都给判据与门禁位置；**本文不改契约**，只提交候选。

| 编号 | 条款 | 判据（可执行） | 依据 | 落点 |
|---|---|---|---|---|
| **V-C1** | 正文行高比 ≥1.5，段距只有一个来源 | 同一段相邻基线距恒定；段间总距由"空行高度 + 块间隙"两值相加且只在 `tokens::doc` 定义 | Calmly 单一来源 + P0 §2.2/§2.3 | `tokens::doc`、`block_index` |
| **V-C2** | 屏幕 H1 夹取上限为 2.0（R19 契约已落地；旧值 1.6），H5/H6 归并正文 | `screen_heading_scale(1)=2.0`；H5=H6=1.0；相邻级比 ≥1.13 或明确同级 | Calmly 2.0 与 Veil 纸面 2.00 独立重合；Calmly 自身 H5→H6 仅 12.5% 反证"归并" | `type_scale.rs`、契约 §3.2 |
| **V-C3** | 强调色只能有一个，且"填充"与"前景"分离 | `accent` 只作底；文字一律 `accent_fg`；`grep accent` 使用点可枚举 | Calmly 单强调色 13 处复用 + P0 §3.4 | `theme/tokens.rs`、`theme_matrix_tests.rs` |
| **V-C4** | 圆角三档且派生 | `RADIUS_CONTROL=4 < CORNER_RADIUS=6 < DIALOG_RADIUS=8`；`RADIUS_SEGMENT = RADIUS_CONTROL − PAD(3)`；断言严格递增且为整数 | Calmly 4/6/8 + 内件派生 3 | `tokens::surface` |
| **V-C5** | 浮层零描边 + 两档阴影 | 浮层只允许 `SHADOW_FLOAT` / `SHADOW_WINDOW`；不得为浮层新增 hairline 边框 | Calmly CSS 注释（"tried, worse in every case"）+ Veil 已有双影 | `tokens::surface`、`paint` 白名单 |
| **V-C6** | 静止态可见按钮预算 ≤ 2 | 未悬停/未选中/未打字时，可点击控件数 ≤2（Veil 建议：菜单按钮 + 状态栏统计各 1） | Calmly 2 个；Veil 需保留可发现性，取同等预算 | `chrome/mod.rs`、`app/frame.rs` |
| **V-C7** | 动效时长只允许两档：120 ms（交互）与 250 ms（大面积淡化） | `motion::FAST=120ms`；新增 `motion::DIM=250ms` 仅用于焦点/沉浸模式的全屏 alpha 变化；关闭动画后两者都退化为 0 | Calmly 0.25 s 用于焦点淡化；Veil 单值 120 ms 对全屏淡化偏硬（I） | `tokens::motion`、`anim.rs` |
| **V-C8** | 离场延迟、入场即时 | 顶部条/状态栏若做自动隐藏：离场 `delay 1s + 120 ms`，入场 ≤120 ms 无延迟；隐藏后可见按钮数回落到 V-C6 的预算内 | Calmly `0.25s ease-out 1s` 离场、无延迟入场 | `anim.rs`、`chrome/paint.rs` |
| **V-C9** | 压暗态 ≥3:1，且档位来自 alpha 阶梯 | `focus_dim_alpha(percent) ∈ {28, 40, 48}%`，默认 40%（v4.1 K4：55% 收窄为 48%）；压暗文字对底 ≥3.0 | 契约 §5 规则 4（已有）+ Calmly 0.2 的反例 | `tokens.rs`、`paint/mod.rs`、`theme_matrix_tests.rs` |

### 4.3 不能写进合同的三类

1. **"2 个常驻按钮 + 其余全隐藏"**：Calmly 能做到，是因为它的功能入口只有菜单 + 快捷键，且计数器本身是文本；Veil 的菜单栏同时承担"菜单 + 标题 + 状态"的信息职能，压到同等水平会牺牲可发现性。→ 合同只写"≤2"（V-C6），不要求"0"。
2. **"标题零额外间距"**：与 Veil 的 WYSIWYM 空行语义冲突（用户会看到空行却感受不到段距）。→ 合同只写"标题前距 ≥ 后距 ×2"（契约已有精神）。
3. **"六主题 + 自定义底色"**：会让对比度矩阵从 3 套变 7 套，维护成本线性上升，且与"Sepia 不做"的既有决策冲突。→ 不进合同。

---

### 4.4 落地状态（R23 复核）

> 状态**不写在这里**，单一事实源是 [`docs/pipeline/requirements-register.md`](../../docs/pipeline/requirements-register.md) 的 G1/G2 行。
> 本表只做编号映射，避免「参照树里说自己已落地」的分裂。

| 合同 | 登记号 | R23 复核的一句话结论 |
|---|---|---|
| V-C1 | R-01 | `typography::BODY_LINE_HEIGHT = 26.0`，段距单源（`PARA_GAP` 派生 `HEADING_GAP`） |
| V-C2 | R-02 | `SCREEN_HEADING_CAP = [2.0, 1.625, 1.375, 1.1875, 1.0, 1.0]`，H5/H6 已归并 |
| V-C3 | R-03 | `theme/tokens.rs` 已有 `accent_fg`，与 `accent` 分工冻结在契约 §七 |
| V-C4 | R-04 | 未落地：只有 `CORNER_RADIUS=6` / `DIALOG_RADIUS=8`，无 `RADIUS_CONTROL` 与 `RADIUS_SEGMENT` |
| V-C5 | R-05 | 未落地为可断言条款：阴影是 `SHADOW_LAYERS` 五层 / High 七层，无 `SHADOW_FLOAT`/`SHADOW_WINDOW` 白名单 |
| V-C6 | R-07 | 未落地：无静止态控件预算断言 |
| V-C7 | R-06 | 未落地：`motion` 只有 `FAST=120ms`，无 `DIM=250ms` |
| V-C8 | R-08 | 未落地：无顶/底栏延迟淡出 |
| V-C9 | R-09 | 默认值已落地（`focus_dim_alpha`，默认 40%），`{28,40,48}` 可调阶梯已实现（v4.1 K4 收窄） |

## 5. 不该照搬的十条（附理由与风险）

| # | 不照搬项 | 理由 | 若照搬的风险 |
|---|---|---|---|
| 1 | 默认等宽字体 | CJK 长文基线不稳；Veil 正文契约是无衬线 | 中文用户第一眼觉得"字怪"，且行宽推导失效 |
| 2 | 百分比字号（40–600） | 与整数像素契约冲突；16 px 是版心推导结果 | 125% DPI 出现 22.5 px，像素回归基线全红 |
| 3 | 标题 `margin: 0` | WYSIWYM 空行可见，标题必须与上段有呼吸 | 标题"贴住"上一段，长文层级读不出来 |
| 4 | 焦点模式 0.2 透明度 | 合成后 1.38–1.77:1，低于契约 §5 的 3:1 | 非当前段完全不可读，用户误以为文档丢了内容 |
| 5 | 主按钮白字 / 强调色（3.68:1） | 低于 AA 4.5:1 | 视觉回归的对比度门禁必红；且是真实可读性问题 |
| 6 | 六主题 + 自定义底色 | 矩阵维护成本线性上升；与"不做 Sepia"冲突 | 三套矩阵变七套，`theme_matrix_tests` 爆炸 |
| 7 | 打字音 | 体积敏感（单文件 5.23 MiB）+ 办公场景负体验 | 二进制膨胀、需要音频解码依赖 |
| 8 | 不跟随系统主题 | Win11 用户预期是跟随；Veil 已有 `ThemeMode::System` | 晚上打开仍是白底，差评集中在"不智能" |
| 9 | 专有 `.calmly` 格式 | 破坏"源码即真值 + 往返字节一致" | 用户文件被改写，`docio` 往返测试失去意义 |
| 10 | 试用到期降级为只读 | Veil 无授权校验代码，且与单文件/无遥测冲突 | 需要引入许可校验与联网，破坏隐私定位 |

补充两条**"可以借但要改造"**（不算在十条内）：
- **顶部条 hover 出场**：借延迟与位移，但窗口按钮必须常驻（否则关窗要多一步）。
- **不拖列宽**：借"列宽不写入文件"的立场，但不拒绝"计算列宽"（Veil 的 `table_strategy` 已投入）。

---

## 6. 与 Typora / Veil 的三方定位（只引用公开资料）

| 指标 | Calmly Writer（R/W） | Typora（公开 CSS，T1） | Veil 现值（B） | 判定 |
|---|---|---|---|---|
| 正文 | 18 px / 150% | 16 px / 1.6 | 16 px / 1.625（26 px） | 行高：三者接近，Veil 略宽于 Typora |
| H1 / 正文 | 2.00 | 2.25 em | 2.00（屏幕夹取，32/16） | Veil 与 Calmly 相同，低于 Typora |
| H2 / H3 | 1.50 / 1.375 | 1.75 / 1.50 | 1.625 / 1.375 | Veil 介于两者之间 |
| H6 | 1.00（=正文） | 1.00（灰色） | 1.00（=正文） | Veil 与两家一致，不再"比正文大的 H6" |
| 段距 | 18 + 18（可归零） | ≈0.8 em | 空行 8 + 段距 8（固定像素） | 见契约 §3.1；Veil 与 Calmly 都接近单源 |
| 列表缩进 | 未逐项公开（TOC 缩进 12/24/30/36/39） | 30 px | 24 px（一级；二级 48） | 见契约 §3.4 |
| 表格内边距 | 未公开（单元格只装一段） | 6 × 13 | 12 × 8 | 见契约 §3.4 |
| 代码 | 等宽，保留语言串，无选择器 | 0.9 em，语言高亮 | 14 px / 21 | 行高为整数（契约 §3.1） |
| 常驻 chrome | 0 条（仅右下计数器） | 菜单栏 + 侧栏 | 菜单栏 30 + 状态栏 26 | Veil 最"重" |
| 主题 | 6 + 自定义色 | 6 内置 + CSS 自定义 | 3 内置 | 三方策略不同 |

**定位结论**（I）：Calmly 是"氛围型极简"（把屏幕让给纸），Typora 是"功能型文档编辑器"（Markdown 的完整实现），Veil 是"内核型编辑器"（真值、延迟、可复现）。三者不是同一条赛道上的三个刻度，**Veil 不该用 Calmly 的数值去替换自己的排版**，而应吸收它的**出场策略与克制纪律**（V-C5/V-C6/V-C7/V-C8），同时保留自己在对比度、像素对齐、CJK 上的严格性。

---

## 7. NOT_RUN 清单（桌面端专属，未在云端验证）

| # | 项 | 为什么不能验证 | 本文的处理 |
|---|---|---|---|
| 1 | 桌面版焦点模式滑块的实际档位与手感 | 需安装 Windows/macOS/Linux 桌面版；沙箱无 GUI、未安装 `.deb` | 只引用官方描述，数值取 CSS 的 0.2 默认值，滑块区间标 `UNVERIFIED` |
| 2 | 打字音三风格的音色与延迟 | 需音频设备与桌面版 | 只引用帮助页文字，不做主观评价 |
| 3 | 顶部条 hover 的真实延迟与触发区域 | 需真实指针 | CSS 给出 1 s 延迟与 18 px 位移；触发区域标 `UNVERIFIED` |
| 4 | 焦点模式在超长文档下的滚动跟随 | 需真机 + 长文档 | 未验证；不写结论 |
| 5 | 标签溢出到 `…` 菜单的行为 | 需多标签交互 | 只引用帮助页文字 |
| 6 | PDF / docx 导出的实际版式 | 需桌面版 | 只引用"无页边距设置"等官方口径 |
| 7 | Android 端的 WebView 渲染是否与线上 CSS 完全一致 | 需 Android 设备 | 标 `UNVERIFIED`；所有 CSS 数值只声称"线上版" |
| 8 | 线上编辑器的交互实测（打字、焦点切换、主题切换） | 沙箱的 `google-chrome` 是被托管启动器，不接受 `--headless --screenshot`（`Browser entrypoint accepts URLs/files, not Chrome launch flags`）；未走浏览器代理 | 本文全部数值来自**发布产物静态解析**，未做交互实测；DW 级结论一律不写 |
| 9 | Google Play 商店页（评分、权限、更新日期） | `ERR_CONNECTION_CLOSED` | 不引用任何商店页字段 |
| 10 | iOS / iPadOS 版本 | 官方无此产品 | 判定"不存在"，不写相关行为 |

---

## 8. 对 Veil 的落点汇总

> 优先级：**P0** = 影响"每屏可感知"的审美差距；**P1** = 需要渲染/交互配合；**P2** = 可选细节。本文不改代码，仅给落点。
>
> R19 复核：下表保留初稿落点作追溯。正文行高 26 px、段距单源（空行 8 + 段距 8）、H1 屏幕 2.0、H5/H6 归并 16 px 已在 `docs/design/visual-contract.md` §3.1/§3.2 落地；"待办"只适用尚未落地的行。

| 优先级 | 事项 | 文件 / 模块 | 契约条款 | 判据 |
|---|---|---|---|---|
| P0 | 正文行高 22→26，段距单源化 | `tokens.rs` `doc::{PARA_GAP, BLANK_LINE_LINES, HEADING_GAP}`、`document/block_index.rs` | §3.1、V-C1 | 40 列段落块高 = 20×26；段间 = 42 ±0.5 px |
| P0 | 屏幕 H1 夹取 1.6→2.0，H5/H6 归并 | `type_scale.rs`、`view/layout` `block_scale`、`platform/pdf_layout` | §3.2、V-C2 | 相邻级比 ≥1.13；H5=H6=16 |
| P0 | 强调色填充/前景分离 | `theme/tokens.rs`、`theme_matrix_tests.rs` | §1、§7、V-C3 | 三主题 × 5 底 ≥4.5 |
| P0 | 圆角三档派生 | `tokens::surface` | V-C4 | 4 < 6 < 8，`SEGMENT = 4 − 3` |
| P1 | 沉浸模式：顶/底栏延迟淡出 | `chrome/mod.rs`、`chrome/paint.rs`、`anim.rs` | V-C6、V-C8 | 静止 2 s 可见控件 ≤2；离场 1 s 延迟 + 120 ms |
| P1 | 计数器补"阅读时间"、可隐藏 | `chrome/mod.rs` `StatusStats`、`stats.rs` | — | 隐藏后数据仍可从菜单查看 |
| P1 | 打字时隐藏光标（可选项） | `app/frame.rs::blink_active`、`view/settings` | — | 键入 500 ms 内光标不可见，随后恢复 600 ms 半周期 |
| P1 | 列表内 Tab 缩进 / 列表外全角空格 | `input.rs`、`editor` | — | 列表内文本左缘 +24；列表外插入 2 个 em space |
| P1 | 空文档一行 `muted` 提示 | `app.rs` 启动路径、`i18n` | — | 首次输入后提示消失，不新增控件 |
| P2 | 大纲缩进改 `space` 刻度 | `view/outline.rs` | — | 8/16/24/32/40，与 `UI_SIZE=13` 同屏不拥挤 |
| P2 | 代码块语言标签可点击 | `paint/text.rs`、`interaction`（点击命中） | — | 点击后进入语言串编辑，不写新语法 |
| P2 | 焦点块"快亮/慢暗"不对称动效 | `paint/mod.rs`、`anim.rs` | V-C7 | 焦点块 ≤120 ms，背景 ≤250 ms |
| — | 不做：标签页、专有格式、打字音、试用降级、六主题、不跟随系统 | — | — | 见 §5 |

---

## 9. 证据索引与复算

### 9.1 关键来源

| 主题 | 来源 |
|---|---|
| 产品与平台 | `https://calmlywriter.com/`、`https://calmlywriter.com/download.htm` |
| 三形态对比 | `https://calmlywriter.com/online-vs-app.htm`、`https://calmlywriter.com/online-help.htm` |
| 作者身份 | `https://calmly.studio/`、`https://www.yusef.es/` |
| 窗口与 chrome | `https://calmlywriter.com/help/getting-started/the-window/` |
| 标签与会话恢复 | `https://calmlywriter.com/help/getting-started/tabs-and-windows/` |
| 焦点模式/全屏/光标 | `https://calmlywriter.com/help/focus-and-appearance/focus-mode-and-full-screen/` |
| 主题与颜色 | `https://calmlywriter.com/help/focus-and-appearance/themes-and-colors/` |
| 字体/字号/宽度/行距 | `https://calmlywriter.com/help/focus-and-appearance/fonts-width-and-spacing/` |
| 字数/阅读时间/目标 | `https://calmlywriter.com/help/focus-and-appearance/word-count-and-targets/` |
| 打字音 | `https://calmlywriter.com/help/focus-and-appearance/typing-sounds/` |
| 格式与 Front Matter | `https://calmlywriter.com/help/files/formats/` |
| 保存与自动保存 | `https://calmlywriter.com/help/files/saving-and-autosave/` |
| 导出与打印 | `https://calmlywriter.com/help/files/export-and-print/` |
| 文档面板 | `https://calmlywriter.com/help/files/documents/` |
| 工具栏与长按 Ctrl | `https://calmlywriter.com/help/writing/toolbar-and-shortcuts-overlay/` |
| 标题与目录 | `https://calmlywriter.com/help/writing/headings-and-table-of-contents/` |
| 表格/代码/引用 | `https://calmlywriter.com/help/writing/tables-code-and-quotes/` |
| 边打边排版 | `https://calmlywriter.com/help/writing/formatting-as-you-type/` |
| 快捷键全表 | `https://calmlywriter.com/help/reference/keyboard-shortcuts/` |
| 价值观（无 AI/无 streak） | `https://calmlywriter.com/no-ai.htm` |
| 审美自述 | `https://calmlywriter.com/aesthetic-notepad.htm` |
| 发布产物 | `https://www.calmlywriter.com/online/common/style.css?v=551e3b08`、`.../common/online.css?v=…`、`.../app.a1a4804e.js` |
| 版本与迭代 | `https://calmlywriter.com/releasenotes.htm`（3.1.0，2026-11-25） |
| 姊妹产品 | `https://www.calmlyscript.com/`、`https://trustycsv.com/`、`https://justwrite.page/` |

### 9.2 复算命令（可复现）

```bash
# 1) 抓取发布产物（版本串以页面实际引用为准）
curl -sS -o style.css 'https://www.calmlywriter.com/online/common/style.css?v=551e3b08'
curl -sS -o app.js    'https://www.calmlywriter.com/online/app.a1a4804e.js'

# 2) 动效时长分布
grep -oE '[0-9.]+m?s\b' style.css | sort | uniq -c | sort -rn

# 3) 颜色字面量去重计数（本文 148）
python3 - <<'PY'
import re, collections
s = open('style.css', encoding='utf-8', errors='ignore').read()
cols = re.findall(r'rgba?\([^)]*\)|#[0-9a-fA-F]{3,8}', s)
print(len(collections.Counter(re.sub(r'\s+', '', c).lower() for c in cols)))
PY

# 4) 对比度（WCAG 2.x）
python3 - <<'PY'
def lin(v):
    u = v / 255
    return u / 12.92 if u <= 0.03928 else ((u + 0.055) / 1.055) ** 2.4
def lum(c):
    return 0.2126 * lin(c[0]) + 0.7152 * lin(c[1]) + 0.0722 * lin(c[2])
def cr(a, b):
    la, lb = lum(a), lum(b)
    hi, lo = max(la, lb), min(la, lb)
    return round((hi + 0.05) / (lo + 0.05), 2)
print(cr((60, 60, 60), (250, 250, 250)))   # 10.57
print(cr((255, 255, 255), (59, 130, 246))) # 3.68
PY
```

### 9.3 本文引用的 CSS 行号（`style.css?v=551e3b08`）

| 内容 | 行号 |
|---|---|
| 焦点模式默认不透明度 / 浮层阴影与圆角 / 无描边注释 | L1–3、L33–45 |
| 六套主题变量（Light/Dark/Sea/Black/Dune/Classic） | L5–50、L52–170 |
| `body` 18 px / 135%；编辑区 150% / 800 px；版心五档；内边距 48/50 | L499–501、L711–739 |
| 行距五档（150/175/200/250/300） | L841–853 |
| 光标 `caret-animation: manual` / 光标色 | L906、L859 |
| 焦点模式淡出 / 当前块提亮 | L973–982、L1007–1057 |
| 段落 `margin: 0` / 段落上下 18 px | L1208–1212、L5231–5244 |
| 顶部条位移 −18 px / 标签容器 / 离场 1 s 延迟 | L1847–1866、L1925–1976 |
| 目录项 15 px 与缩进 12/24/30/36/39 | L5120–5168 |

---

## 附录：原文摘录（避免转述失真）

> "When you open Calmly Writer you see your text and very little else. Everything the app has is still there, but it shows up only when you reach for it." —— `help/getting-started/the-window/`
>
> "The text always scrolls so that the line you are writing stays around the middle of the window, the way a typewriter keeps the current line in the same place. There is no setting for it." —— `help/focus-and-appearance/focus-mode-and-full-screen/`
>
> "Calmly Writer does not switch theme with the system's light and dark mode: the theme you choose is the theme you get, at any hour." —— `help/focus-and-appearance/themes-and-colors/`
>
> "Two rules keep tables compatible with Markdown…: a cell holds one paragraph, and columns are not resized by hand. A table wider than the text column is drawn wider than the text, so it does not squeeze its columns." —— `help/writing/tables-code-and-quotes/`
>
> "Nothing is left to render later: the document on screen is the document." —— `help/writing/formatting-as-you-type/`
>
> "There are no streaks to keep up and nothing reminding you to come back. Calmly Writer doesn't compete for your attention; it tries to help you focus it on what really matters." —— `no-ai.htm`
>
> "Calmly Studio is led by Yusef Hassan Montero, a designer, developer, and university professor." —— `calmly.studio`
>
> "/* … Each has its shadow and its corners, and neither a border: with a line around them they looked worse in every case (tried, a line of grey drawn with the shadow). */" —— `style.css` L29–34
