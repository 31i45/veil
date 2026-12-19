# 视觉契约 v4

- 版本：v4.1（2026-12-19，ST5 实现窗回填）
- 状态：生效，后续所有视觉改动的唯一裁决依据
- 变更摘要：v4 全部条款保留。v4.1 只改 §十二 与 §5 阶梯的一处数值：焦点压暗第三档由 55% 收窄为 48%（新增 `AlphaStep::P48`），原因是 55% 在浅色主题合成后正文 2.60:1、`fg` 2.81:1，物理上无法满足 §十二 第 2 条的 ≥3.0:1；48% 三主题实测 3.13–5.75:1。规则条数不变（62 / 53）。
- 适用范围：屏幕渲染（`crates/veil-ui`）、HTML/PDF 导出（`crates/veil`）
- 口径（v4 复核）：本文件共 **62 条编号规则**（v3 的 49 条 + §十一 8 条 + §十二 5 条）；其中 §6.2 的 10 步叠放顺序按 1 条计，归并后为 **53 条可独立判定条款**。外部任务口径中的《41 条视觉体验合同》（`docs/design/visual-experience-contract.md`）**不在树内**，仅作外部参照；禁止把本文件的 62/53 写成 49/40 或 41。
- 数值依据文件：`crates/veil-ui/src/tokens.rs`、`crates/veil-ui/src/theme/tokens.rs`、`crates/veil-ui/src/theme/callouts.rs`、`crates/veil-ui/src/view/style.rs`、`crates/veil-ui/src/view/layout/mod.rs`、`crates/veil/src/platform/pdf_layout/`、`crates/veil-ui/src/theme_matrix_tests.rs`、`crates/veil-ui/src/visual_regression_tests.rs`、`crates/veil-ui/src/metric_lint_tests.rs`

本契约只写可执行规则，不写风格描述。凡与本文冲突的视觉实现，以本文为准；若要偏离，先改本文并记录理由，再改代码。

## 文首：四项决策

| 决策项 | 结论 | 理由 |
|---|---|---|
| Sepia | 不做 | 需先证明它是「同一张纸的第三种质感」而非第三套皮肤。 |
| 高对比度主题 | 保留，按本契约重做 | 它是系统集成入口，但现状是一套独立高饱和色，需纳入统一目标矩阵。 |
| H4–H6 | 单一基准比值表 + 通道夹取 | 屏幕与纸面各写一套会使导出版式与屏幕版式长期漂移，必须同源派生、按通道夹取。 |
| Callout 色彩 | 5 个固定锚点 + 自定义色 OKLab 最近邻量化，不收敛为 3 族 | 内置语义本就有 Note / Tip / Important / Warning / Caution 五类；压成 3 族会丢掉「提示 / 重要 / 警告」的语义区分，并连带改 parser、`callouts.json`、图标与既有测试。五色是**独立闭集子预算**，只出现在 Callout 块内的 10% tint、左竖条与图标徽标，不进入正文文字，因此不突破正文 ≤3 类彩色预算。 |
| 应用内图标 | 不建图标系统，仅允许单色语义徽标，16/18 网格（执行条款见 §九） | 图标系统会引入第三套几何与色相，当前只需错误/警告等少量语义徽标，单色 + 固定网格即可。 |

---

## 一、色彩层级预算

**作用域**：正文视口（`theme.bg` 以上的文档内容区），不含 chrome 条带、浮层与模态。

**一屏非灰颜色上限**：

| 预算 | 上限 | 允许项 |
|---|---|---|
| 正文区彩色 | ≤ 3 类（不计 Callout） | 链接/强调色（`theme.link` 与 `theme.accent` 同属一族，计 1 类）、危险色（`theme.danger`）、标记色（`theme.mark_bg`）；Callout 另有 **5 个固定锚点**（Note/Tip/Important/Warning/Caution），是独立闭集子预算，只允许出现在 Callout 块内，不占用这 3 类 |
| 代码块内彩色 | 独立预算 7 类 | 语法 token：`keyword` / `string` / `comment` / `number` / `function` / `type_name` / `punctuation`（`theme::SyntaxColors` 的全部字段） |

规则：

1. 代码块内的 7 类语法色不占用正文区的 3 类预算，两块预算互不叠加、互不挪用。
2. 灰阶、surface 底色、状态遮罩（`sel` / `hover`）、`kbd` 与表格网格不计入彩色预算。
3. 作者内联 `background-color`（`Style.bg`，见 §6.3）是内容色而非主题层级色，同样不计入彩色预算。
4. **颜色只用于区分层级，不做装饰。** 任何「为了好看」而新增的彩色即为违规；新增彩色必须同时说明它区分的是哪两个层级。
5. 同一层级在同一屏内只允许一种颜色表达；`link` 与 `accent` 在浅色下同为 `[43,108,176]`，属同一族，不得视为两类。
6. **Callout 固定 5 锚点，不收敛为 3 族**：`theme::CalloutPalette` 每主题只产出 5 个强调色（Note/Tip/Important/Warning/Caution）；自定义 `callouts.json` 的颜色按 OKLab 最近邻量化到五色之一（`paint::callout_accent`），作者色不得直接进入正文视口。理由见文首决策表：五色对应五种既有语义，压成 3 族会丢失「提示 / 重要 / 警告」的区分，且需同步改 parser、配置、图标与测试；作为独立闭集子预算，五色只用于块内浅底（10% tint）、左竖条与图标徽标，不把强调色当正文文字，因此不与正文 ≤3 类彩色预算冲突。
7. **两条预算正交**：正文 ≤3 类是「正文文字/标记」预算，Callout 5 锚点是「块级装饰」预算；不得把 5 锚点读成 5 类正文彩色，也不得用 3 类预算去删减 Callout 的内置语义。
8. **可测判据**：`CalloutPalette::colors().len() == 5`；任意自定义色量化结果必须 ∈ 五色闭集；五色只出现在 tint / rail / badge；五色在底色与 10% tint 上的图形对比度 ≥3:1。

## 二、灰阶与色相

**基调**：浅色为纸白基调，深色为炭灰基调，高对比度为纯黑基调。三者共用同一套中性灰阶，不各立一套。

现状（`crates/veil-ui/src/theme/tokens.rs`）：

| 角色 | 浅色 | 深色 | 高对比度 |
|---|---|---|---|
| `bg` | `[255,255,255]` | `[30,30,30]` | `[0,0,0]` |
| `chrome_bg` | `[248,248,248]` | `[38,38,38]` | `[15,15,15]` |
| `code_bg` | `[245,245,245]` | `[40,40,40]` | `[20,20,20]` |
| `table_head_bg` | `[246,248,250]` | `[42,42,42]` | `[30,30,30]` |
| `popup_bg` | `[255,255,255]` | `[45,45,45]` | `[10,10,10]` |
| `modal_bg` | `[249,250,252]` | `[49,49,49]` | `[20,20,20]` |
| `grid` | `[136,141,148]` | `[112,116,122]` | `[180,180,180]` |
| `chrome_border` | `[208,213,221]` | `[70,74,80]` | `[255,255,255]` |
| `border_strong` | `[125,133,143]` | `[120,126,136]` | `[130,130,130]` |
| `thumb` | `[176,184,195]` | `[96,102,110]` | `[200,200,200]` |

**统一灰阶档位（L\* 明度，%）**：

```
核心档：0 / 2 / 4 / 8 / 12 / 16 / 24 / 32 / 48 / 56 / 68 / 76 / 84 / 88 / 92 / 96 / 100
补档：  20   （深色 surface 家族必需：modal 现值 L* ≈ 20.3，落在 16 与 24 之间无法归位）
```

规则：

1. 后续新增或调整的**中性色必须从上述档位取值**，禁止新增手填 RGB 字面量；唯一例外是 §七 功能边界所需的 `border_strong`，按 L\*48–56 区间档登记（见规则 7）。
2. 现有数值按 L\* 就近登记到档位（浅色：`bg`→100、`chrome_bg`→97.6、`code_bg`→96.5；深色：`bg`→12、`chrome_bg`→15.2、`code_bg`→16.1、`popup_bg`→18.5、`modal_bg`→20.3）。逐项落表的迁移在 W3 执行；本契约生效后**只禁止新增未登记字面量**，不要求一次性重排现值。
3. 色相只允许两类：严格中性（R=G=B），或单一的冷调偏移族（蓝分量最高）。禁止暖偏中性色与多彩中性色。
4. 冷调偏移以现状最大值为上限：`thumb` 浅色 `B−R = 19`；`chrome_border` 浅色 `B−R = 13`；`grid` 浅色 `B−R = 12`；`modal_bg` 浅色 `B−R = 3`；`table_head_bg` 浅色 `B−R = 4`。新增中性色不得超过 `B−R = 19`。
5. 层级分离：`modal_bg ≠ popup_bg ≠ chrome_bg`，两两可被人眼区分（见 §七 的分离口径）。
6. **高对比度由统一来源派生**（`theme::Theme::high_contrast`，实现在 `theme::shared_palette`）：上表高对比度列的中性槽位全部取自统一灰阶登记档（`bg` L\*0、`popup_bg` [10,10,10]、`chrome_bg` [15,15,15]、`code_bg`/`modal_bg` [20,20,20]、`table_head_bg` [30,30,30]、`hover` [50,50,50]、`grid` [180,180,180]、`thumb` [200,200,200]），不再单独手写；`link`/`danger`/`accent` 由共享色相锚点（沿用浅色 `[43,108,176]` / `[178,34,34]`）向白色提亮至纯黑底 7:1；`accent_fg` 固定为 `[190,215,240]`（对纯黑 14.17:1、对合成选区 5.59:1）；`mark_bg` 由 mark 色相 `[255,247,153]` 压暗至白字 7:1；7 个语法 token 由深色色板按 `code_bg` [20,20,20] 提亮至 4.5:1。派生结果由 `theme::tests` 与 `theme_matrix_tests` 逐 token 锁定。
7. `border_strong`（功能边界）与 `chrome_border`（装饰边界）语义分离：前者登记在 L\*48–56 区间（浅 55.2 / 深 52.6 / 高对比 54.4），B−R ≤19，对 `popup_bg` / `modal_bg` / `chrome_bg` ≥3:1；后者仅用于分隔线、浮层卡片边与图片占位，按 ≥1.4:1 可见性验收。

## 三、字号与行高比值表

### 3.1 基准字号（`tokens::typography`）

| 通道 | 字号 | 行高 | 行高/字号 | 现状来源 |
|---|---|---|---|---|
| 正文 | 16.0 | 26.0 | 1.625 | `BODY_SIZE` / `BODY_LINE_HEIGHT` |
| UI（chrome / 浮层 / 模态正文） | 13.0 | 18.0 | 1.385 | `UI_SIZE` / `UI_LINE_HEIGHT` |
| 代码 | 14.0 | 21.0 | 1.5 | `CODE_SIZE` / `CODE_LINE_HEIGHT`（显式行高，不再由正文同比派生） |
| 模态标题 | 15.0 | 22.0 | 1.467 | `DIALOG_TITLE_SIZE` / `surface::DIALOG_TITLE_LINE_HEIGHT` |

规则：行高只能由字号乘上述固定比值得到，禁止逐块另设行距。

**正文节奏（冻结）**：

| 量 | 值 | 来源 |
|---|---|---|
| 块间空行 | 8.0 | `doc::BLANK_LINE_H` |
| 相邻块段距 | 8.0 | `doc::PARA_GAP` |
| 段间基线距 | 42.0 = 26 + 8 + 8 | 上式之和 |
| 标题后段距 | 16.0 | `doc::HEADING_GAP = PARA_GAP × 2` |
| 标题—正文基线距 | 42.0 = 26 + 16 | 上式之和 |

`BLANK_LINE_H` 是**固定物理像素**，不再乘正文行高；`BLANK_LINE_LINES` 仅保留给文末预留空段落（以行高计）。

### 3.2 标题基准比值表（唯一基准，冻结）

标题一律以**正文字号为基准**乘比值，不占 `typography` 的 UI 字阶。

| 级别 | 基准比值 | 纸面字号（× 11.0） | 屏幕夹取上限 | 屏幕比值 | 屏幕字号（× 16.0） | 屏幕行高 |
|---|---|---|---|---|---|---|
| H1 | 2.00 | 22.0 | 2.0 | 2.0 | 32.0 | 38.0 |
| H2 | 1.64 | 18.0 | 1.625 | 1.625 | 26.0 | 32.0 |
| H3 | 1.41 | 15.5 | 1.375 | 1.375 | 22.0 | 28.0 |
| H4 | 1.27 | 14.0 | 1.1875 | 1.1875 | 19.0 | 25.0 |
| H5 | 1.18 | 13.0 | 1.0 | 1.0 | 16.0 | 22.0 |
| H6 | 1.14 | 12.5 | 1.0 | 1.0 | 16.0 | 22.0 |

H5/H6 在屏幕上归并到正文档（16px），只在纸面保留六档细分。屏幕标题字号全部为整数像素。

**标题行高（冻结）**：标题行高独立于正文 26px，由 `type_scale::SCREEN_HEADING_LINE_HEIGHT` 单点定义（H1–H6 = 38 / 32 / 28 / 25 / 22 / 22）。H1 32px 若套用正文 26px 线盒，上伸部与下一行正文相撞；38px 使线盒比 = 1.1875，且 H1–H6 行高均 ≥ 字号 + 5px。屏幕布局与 HTML 导出共用该表（`view/layout` 的 `Metrics`、`export/head` 的 `line-height`）。

**唯一基准比值表 + 通道夹取规则**：

```
paper_ratio(level)  = 基准比值(level)                      // 纸面：全额使用
screen_ratio(level) = min( 基准比值(level), cap(level) )     // 屏幕：按级别上限夹取
cap = [2.0, 1.625, 1.375, 1.1875, 1.0, 1.0]（H1..H6）
```

- 纸面保留六档细分（`crates/veil/src/platform/pdf_layout/` 的 `heading_size`）。
- 屏幕把 H1–H6 逐级夹到 `cap`（`crates/veil-ui/src/view/layout/mod.rs` 的 `block_scale`，SetextHeading(1)/(2) 与 AtxHeading(1)/(2) 同级）。
- **两处必须从同一张基准表派生，禁止各写一套。** 现状已同源：屏幕（`view/layout` 的 `block_scale`）、纸面（`platform/pdf_layout` 的 `heading_size`）与 HTML 导出（`export/head`）均取自 `veil_ui::type_scale` 的同一基准表，各自按通道夹取，结果与本表逐格一致。

### 3.3 纸面代码 / 表格字号（正文比值派生，冻结）

纸面正文以外的两个专用字阶同样只由**正文字号乘固定比值**派生，不另立任意值：

| 档 | 比值 | 纸面字号（× 11.0） | 唯一来源 |
|---|---|---|---|
| 纸面代码 | 0.875 | 9.625 | `type_scale::paper_code_size()`（`PAPER_CODE_RATIO`） |
| 纸面表格 | 0.8 | 8.8 | `type_scale::paper_table_size()`（`PAPER_TABLE_RATIO`） |

- 唯一来源是 `crates/veil-ui/src/type_scale.rs` 的 `paper_code_size` / `paper_table_size`；`crates/veil/src/platform/pdf_layout/` 的 `CODE_SIZE` / `TABLE_SIZE` 只能引用它们，不得再写字面量。
- 行高随字号同比（`metrics.line_height(size)`），与 §3.1「行高只由字号乘固定比值得到」一致。
- **纸面字号不再出现 9.3 一类任意值**：任何未在本节与 §3.1 / §3.2 登记的纸面字号都视为违规。

### 3.4 屏幕容器几何与 DPI 缩放（冻结）

| 量 | 100% DPI | 令牌 |
|---|---|---|
| 表格单元格内边距 | 12 × 8 | `doc::TABLE_PAD_X` / `TABLE_PAD_Y` |
| 代码卡内边距 | 12 × 8 | `doc::CODE_PAD_X` / `CODE_PAD_Y` |
| 列表一级缩进 | 24（二级 48） | `doc::LIST_INDENT`；一级内容列 2 × `LIST_STEP(12)` |
| 正文字号 / 行高 | 16 / 26 | `typography::BODY_SIZE` / `BODY_LINE_HEIGHT` |
| 代码字号 / 行高 | 14 / 21 | `typography::CODE_SIZE` / `CODE_LINE_HEIGHT` |

**DPI 线性缩放矩阵（标尺值，不做整数吸附）**：

| 量 | 125% | 150% | 200% |
|---|---|---|---|
| 正文行高 26 | 32.5 | 39 | 52 |
| 空行 8 | 10 | 12 | 16 |
| 段距 8 | 10 | 12 | 16 |
| 列表缩进 24 | 30 | 36 | 48 |
| 表格横向内边距 12 | 15 | 18 | 24 |
| 代码行高 21 | 26.25 | 31.5 | 42 |
| H1 32 | 40 | 48 | 64 |

规则：

1. 100% DPI 下所有基准值必须是整数像素；125/150/200% 下**字号与行高按线性缩放，不吸附**（32.5 就是 32.5，不写成 33）。
2. `geometry::snap_to_pixel` 只用于绘制矩形/线宽/圆角的像素对齐；它不改变行高、字号与本节矩阵。
3. 由 `visual_regression_tests::dpi_scale_matrix_is_linear` 锁定全表；表中数值是真实线性值。
4. HTML 导出正文为 `16px/1.625`（26px），与屏幕正文同值；标题 `line-height` 取 §3.2 的屏幕行高表。

### 3.5 绘制层零裸浮点（冻结）

绘制层（`paint/mod.rs`、`paint/decor.rs`、`paint/overlay.rs`、`paint/scrollbar.rs`、`paint/text.rs`、`paint_table.rs`、`paint_overlay.rs`、`chrome/paint.rs`）只允许取 `tokens::paint` 或本文件具名常量，不得出现裸设计浮点值。

- 口径：排除测试区、注释、字符串；排除中性恒等 `0.0` / `1.0`；`2.0` 只在乘除因子位置（`/ 2.0`、`2.0 * x`）视为中性，`max(2.0)`、`+ 2.0` 等独立取值仍须命名；`1.` 这类省略小数位的写法同样识别。
- 门禁：`metric_lint_tests::no_bare_float_literals_in_paint_layers`，命中数必须为 0；失败输出 `路径:行号: 原文`。
- P1 前基线 63 处（其中 1 处为已具名常量 `TYPEWRITER_ANCHOR`），P1 后裸值 0 处。
- 历史面板空态行距不再硬编码 `22.0`，改用 `view::history::EMPTY_LINE_H = UI 行高 18 + 8`，不随正文 26px 漂移。

## 四、线宽语义族

线宽只有三档，全部承载语义，不做自由取值。

| 档 | 值（1.0× 逻辑 px） | 令牌 | 唯一语义 |
|---|---|---|---|
| hairline | 1.0 | `tokens::stroke::HAIRLINE` | 分隔线、表格网格、边框、`kbd` 描边、文字装饰线（下划/上划/删除/虚线） |
| caret | 2.0 | `tokens::surface::CARET_WIDTH` | 文本插入光标 |
| rail | 3.0 | `tokens::doc::QUOTE_RAIL` | 引用块左竖条、详情竖条 |

规则：

1. 每档只能用于其语义，不得跨用（例：不得用 2px 画分隔线，不得用 1px 画引用竖条）。
2. 禁止新增自由线宽；任何新线条必须从 1 / 2 / 3 中选一，并写明语义。
3. 缩放后必须保底 1 物理像素（现状在绘制点以 `.max(1.0)` 保证，见 `crates/veil-ui/src/paint/mod.rs`），且须吸附到整数物理像素（`tokens` 的像素对齐测试）。

## 五、alpha 阶梯

所有半透明色的 alpha 分量只能取下列离散档（百分数 → alpha 字节 = `round(p × 255 / 100)`）：

| 档位 | alpha 字节 | 语义用途 |
|---|---|---|
| 8% | 20 | 最轻底色偏移（极浅 tint） |
| 12% | 31 | 悬停/焦点的最轻档 |
| 20% | 51 | 选中底色轻档 |
| 28% | 71 | 选中底色、遮罩最低档 |
| 40% | 102 | 遮罩、深色选区 |
| 48% | 122 | 焦点压暗最高档（浅色主题仍 ≥3:1，见 §十二） |
| 55% | 140 | 半透明强调、mark 底轻档 |
| 70% | 179 | mark 底、高存在感半透明 |
| 100% | 255 | 不透明 |

规则：

1. 所有 `[u8; 4]` 的 alpha 必须来自上表，禁止任意值。
2. 当前散落值收敛目标（就近取档，收敛后须复跑 §七 门禁）：

| 现值 | 出处 | 百分比 | 收敛档 |
|---|---|---|---|
| 80 | `sel`（浅色）、`SCRIM_ALPHA_LIGHT` | 31.4% | 28% |
| 110 | `sel`（深色） | 43.1% | 40% |
| 120 | `SCRIM_ALPHA_DARK`、`DROP_DIM_ALPHA`（拖放遮罩） | 47.1% | 40%（102） |
| 160 | `focus_dim_alpha`（专注模式压暗，默认 P40） | 62.7% | 40%（102） |
| 170 | `state::focus_bg` | 66.7% | 70% |
| 180 | `mark_bg`（浅色） | 70.6% | 70% |
| 210 | `mark_bg`（深色） | 82.4% | 70%（待复验；若 §七 对比度不足则取 100%） |
| 200 | `paint/decor.rs` 的 `OverKind::DottedUnderline`（abbr 虚线） | 78.4% | 70%（179） |
| 64 | `paint/text.rs` 的 Front Matter 折叠提示分隔线 | 25.1% | 28%（71） |
| 170（滚动条闲置 alpha） | `chrome/paint.rs` 滚动条拇指（主视图与大纲） | 66.7% | 70%（179，已归位） |

3. 阴影层的 alpha（`surface::SHADOW_FLOAT` / `surface::SHADOW_WINDOW`）是叠层累积值，不属本阶梯，保持现状。
4. **内容压制态**（专注模式压暗 `focus_dim_alpha(percent)`、拖放遮罩 `DROP_DIM_ALPHA`）同属本阶梯：
   二者统一取 40% 档（`alpha::SCRIM` = 102）。被压暗正文按**次要文字档 ≥ 3:1** 验收，
   **不适用正文 7:1**——压制态的设计目标就是让非当前内容退后，用全量正文对比度验收会
   把压暗层压得形同虚设。压暗层只改视觉，不改文档字节（见 §6.2 冲突裁决）。

## 六、装饰白名单与冲突裁决

### 6.1 白名单（`crates/veil-ui/src/view/style.rs` 的 `Style` 全部 15 个样式位）

| 字段 | 类型 | 层 | 语义 | 屏幕 | 导出 |
|---|---|---|---|---|---|
| `bold` | bool | 字形 | 加粗 | 绘制 | 输出 |
| `italic` | bool | 字形 | 斜体 | 绘制 | 输出 |
| `mono` | bool | 字形 | 等宽族 | 绘制 | 输出 |
| `link` | bool | 前景 | 链接色（不自动加下划线） | 绘制 | 输出 |
| `strikethrough` | bool | 装饰线 | 删除线（x-height 中点） | 绘制 | 输出 |
| `color` | `Option<[u8;3]>` | 前景 | 显式前景色（语法高亮 / HTML color） | 绘制 | 输出 |
| `size_factor` | `Option<f32>` | 几何 | sub/sup 缩字（0.75） | 生效 | 输出 |
| `baseline_shift` | `Option<f32>` | 几何 | sub/sup 基线偏移（±1em） | 生效 | 输出 |
| `mark_bg` | bool | 底层 | mark 底色（取 `theme.mark_bg`） | 绘制 | 输出 |
| `dotted_underline` | bool | 装饰线 | abbr 虚线下划线 | 绘制 | 输出 |
| `kbd_frame` | bool | 底层 | kbd 底 + 1px 描边 | 绘制 | 输出 |
| `code_bg` | bool | 底层 | 行内代码圆角底色 | 绘制 | 输出 |
| `bg` | `Option<[u8;3]>` | 底层 | 作者 `background-color`（**内容色**：不取主题色、不占彩色预算） | 绘制（rank 5，最上层） | 保留 |
| `underline` | bool | 装饰线 | 实线下划线 | 绘制 | 输出 |
| `overline` | bool | 装饰线 | 上划线 | 绘制 | 输出 |

白名单外不得新增样式位；任何新装饰必须先进本表再实现。

`bg` 是内容色（裁决见 §6.3）：不取主题色、不占 §一 彩色预算、不随主题变化、不担保对比度；解析层只接受 RGB，恒不透明，因而不涉 §五 alpha 阶梯。

### 6.2 叠加确定顺序（back → front，唯一顺序）

1. 几何解析：`size_factor` → `baseline_shift`（在 shaping 前生效，不产生绘制）
2. `code_bg`
3. `mark_bg`
4. `kbd_frame`（先 `kbd_bg` 填充，再 1px 描边）
5. `bg`（作者底色，内容色；见 §6.3）
6. 字形光栅：`mono` → `italic` → `bold`（族选择/字形选择，可叠加）
7. `strikethrough`
8. `dotted_underline`
9. `underline`
10. `overline`

顺序依据现状 `crates/veil-ui/src/view/layout/layout_engine.rs`（`decorations_under` 依次压入 code_bg → mark_bg → kbd_frame → bg；`strikes` 先于 `decorations_over`；`decorations_over` 依次为 dotted_underline → underline → overline）与 `crates/veil-ui/src/paint/mod.rs`（strikes 先画，decorations_over 后画）。

冲突裁决：

| 情形 | 裁决 |
|---|---|
| `color` 与 `link` 同时为真 | `color` 优先；`link` 仅在 `color` 为 `None` 时改前景色 |
| `color` / `link` 均缺省 | 用 `theme.fg`（表格内用 `theme.text`） |
| `mark_bg` 与 `code_bg` 同时为真 | 两者都画，按 2→3 顺序；`mark_bg` 覆盖 `code_bg` |
| `kbd_frame` 与任意底层同时为真 | `kbd_frame` 覆盖其下所有底层 |
| `underline` 与 `dotted_underline` 同区间 | 实线后画（第 9 步）覆盖虚线（第 8 步），两线同基线位；禁止调换顺序 |
| `overline` / `underline` / `strikethrough` 同时 | 三条线各自绘制，互不抑制，位置固定（上划线在字顶、下划线在基线下 1px、删除线在 x-height 中点） |
| `bg` 与 `code_bg` / `mark_bg` / `kbd_frame` 同时为真 | `bg` 在 rank 5，不透明覆盖其下所有底色（`kbd` 的描边随之不可见）；导出侧 inline `background-color` 同样优先于这三者的主题底色 |
| 嵌套显式 `color` / `background-color` | 取最内层（与 CSS 内联嵌套、导出件浏览器渲染一致） |
| 装饰线与 `size_factor` / `baseline_shift` | 装饰线随字形度量走，不另立偏移 |
| 任意叠加 | 不得产生 §四 之外的线宽；alpha 只能取 §五 档位（abbr 虚线已收敛到 70% 档，见 §五） |
| 专注模式压暗 / 拖放遮罩与任意内容 | 压暗层最后画（覆盖可见内容），只改视觉、不改文档字节与派生缓存；alpha 取 §五 阶梯 40% 档，被压暗正文按次要文字 ≥ 3:1 验收，不适用正文 7:1 |

#### 6.2.1 15 个样式位的并存与优先级矩阵（可执行表）

「锁定」列给出把它们钉在测试上的用例（`crates/veil-ui/src/view/style.rs` 的 `mod tests`、`view/layout_tests.rs`、`crates/veil/src/export/` 的测试模块）。

| # | 样式位 | 允许并存的位 | 叠加时的确定行为 | 禁止 / 退化 | 锁定 |
|---|---|---|---|---|---|
| 1 | `bold` | 全部字形/装饰位 | 与 `italic` / `mono` 同开即三者叠加；不改字号与几何 | 无 | `bold_and_italic_compose` |
| 2 | `italic` | 全部字形/装饰位 | 与 `bold` / `mono` 叠加；`<var>` = `italic` + `mono` | 无 | `bold_and_italic_compose`、`html_semantic_style_attr_maps_to_color_and_weights` |
| 3 | `mono` | `bold` / `italic` / `size_factor` / 全部装饰位 | 只改字族，不改字号；字号恒由 `size_factor` 决定 | 不得用 `mono` 表达字号或字重 | `kbd_and_code_union_bold_mono_frame_and_bg`、`code_mono_math_plain` |
| 4 | `link` | 全部 | 仅当 `color = None` 时以前景改用主题链接色；`link` 位本身不加下划线 | 与 `color` 同开时 `color` 胜出 | `link_marks_text_and_url_but_not_body` |
| 5 | `color` | 全部（含 `bg`） | 显式前景色优先于 `link`；与底色分属前后景，互不抑制；嵌套取最内层 | 不得由 `bg` 反推或改写前景色 | `background_color_with_mark_and_nested_precedence` |
| 6 | `strikethrough` | `underline` / `overline` / 字形位 | 独立绘制，位置在 x-height 中点；`~~` / `<s>` / `<del>` / `text-decoration:line-through` 同义 | 无 | `strikethrough_and_underline_are_independent`、`strikethrough_nests_with_strong` |
| 7 | `size_factor` | `baseline_shift` / `mono` / 全部装饰位 | 只缩放字号（乘 `metrics.size`，行高同比）；装饰线随缩放后的字形度量 | 嵌套 `sub`/`sup`/`small` 不复合，取最外层显式值；不得据此改字号表（§3.2） | `html_semantic_style_attr_maps_to_color_and_weights` |
| 8 | `baseline_shift` | `size_factor` / 全部 | `sub` 下移、`sup` 上移（±4 逻辑 px，按 scale 缩放） | 不得改行高之外的几何 | `inline_html_sub_sup_scaled_down` |
| 9 | `mark_bg` | `code_bg` / 字形位 / 装饰线 | rank 3；与 `code_bg` 同区间时两者都画，`mark_bg` 覆盖 `code_bg` 底色 | 被 `kbd_frame`(4)、`bg`(5) 覆盖 | `mark_and_code_both_set_with_mark_drawn_above`、`highlight_uses_mark_bg_token` |
| 10 | `dotted_underline` | `underline` / `overline` | rank 8；与实线同区间时实线后画（9）覆盖虚线（8），两线同基线位 | 禁止调换 8 / 9 两步 | `strikethrough_and_underline_are_independent` |
| 11 | `kbd_frame` | `code_bg` / `mark_bg` / `bold` | rank 4；先填 `kbd_bg` 再 1px `kbd_border` 描边，覆盖其下主题底层 | 与 `bg` 同区间时填充被不透明 `bg` 覆盖 | `kbd_and_code_union_bold_mono_frame_and_bg`、`under_decor_stack_order_matches_visual_contract` |
| 12 | `code_bg` | `mark_bg` / `kbd_frame` | rank 2，最底主题底层；Markdown/HTML `code` 同时置 `mono` | 不得反向覆盖 `mark_bg` / `kbd_frame` | `mark_and_code_both_set_with_mark_drawn_above` |
| 13 | `bg` | 全部 | rank 5，最上层；不透明填充，恒不随主题变化；嵌套取最内层 | 不参与主题彩色预算 / 灰阶 / alpha，不得替代主题底色；不担保对比度（作者自负，§6.3） | `background_color_with_mark_and_nested_precedence`、`inline_background_color_is_preserved_on_export` |
| 14 | `underline` | `dotted_underline` / `strikethrough` / `overline` | rank 9；与虚线同区间时覆盖虚线 | 无 | `strikethrough_and_underline_are_independent` |
| 15 | `overline` | 全部装饰线 | rank 10；字顶 1px | 无 | `html_semantic_style_attr_maps_to_color_and_weights` |

通用规则：

1. 15 位的 bool 位一律按并集（OR）合并；`Option` 位按类别取值——颜色类（`color` / `bg`）取**最内层**，几何类（`size_factor` / `baseline_shift`）取**最外层**非 `None`（不复合）。
2. 不存在互斥的位组合：15 位任意子集都可同时置位；约束来自**绘制顺序**（§6.2）与**取值域**（§四 线宽 / §五 alpha），而非组合禁止。
3. 屏幕与导出一致：主题底层（`code_bg` / `mark_bg` / `kbd_frame`）在 HTML 导出侧由 `<code>` / `<mark>` / `<kbd>` 选择器生成、PDF 侧由 `Style.highlight` 表达，屏幕按 rank 绘制；作者 `bg` 三侧都保留（§6.3）。导出侧 `<kbd>` 的 `font-size:.9em`、`<code>` 的 1px 边框属导出盒模型细节，不改变样式位置位与叠放裁决。

### 6.3 `Style.bg`（作者 `background-color`）的裁决

- **结论（W3 裁决）**：**接受为内容色，屏幕与导出两侧都保留。** 方案 A 生效；不采用「删屏幕保主题纯度」的方案 B。
- **事实依据**：屏幕侧 `view/layout/layout_engine.rs` 产出 `UnderKind::StyleBg(rgb)`（rank 5），`paint/decor.rs` 的 `paint_under_decor` 以 `[r,g,b,255]` 不透明填充（测试 `layout_inline_tests::inline_html_style_bg_and_underline_decorations`）；HTML 导出侧由 `veil_core::html` 的产品档输出净化后的 `style="background-color:#rrggbb"`（测试 `inline_background_color_is_preserved_on_export`）；PDF 侧 `platform/pdf_layout/` 把 `background_color` 写入 `Style.highlight`（覆盖 mark/code 的默认底色）。三侧都保留，符合「屏幕与导出必须一致」。
- **约束（生效）**：
  1. 不参与 §一 的正文彩色预算——它是内容色，不是主题层级色；
  2. 不随主题变化：浅色 / 深色 / 高对比度三主题下显示同一个作者色；
  3. 恒不透明：解析层（`veil_core::HtmlStyle`）只接受 RGB，无 alpha 通道，故不进 §五 阶梯；
  4. 不进入 §七 对比度矩阵，**不做对比度担保**（作者自负）；只禁止它影响字形可读性以外的任何主题语义（不得借 `bg` 改写前景色、线宽、字号、主题色阶）；
  5. 与主题底层叠加时排最上（rank 5），不透明覆盖 `code_bg` / `mark_bg` / `kbd_frame` 的填充；嵌套时取最内层。
- **禁止**：把 `bg` 当作主题色使用（如用它替代 `mark_bg` / `code_bg` 表达语义），或在导出 CSS 中为它派生主题色。
- **视觉影响说明**：该裁决不删除任何现有绘制。此前 §6.3 的「仅导出侧保留」是错误描述（屏幕早已绘制），本次修正的是文档而非视觉；唯一由此产生的行为变更是嵌套显式 `color` / `background-color` 改为内层优先（与导出一致），单层 `<span style="background-color:...">` 的外观不变。

### 6.4 浮层与停靠面板

- **浮层**（菜单、搜索、提示）：以覆盖方式绘制，不改变正文视口与块布局。同一文档、同一光标下，开启/关闭前后浮层矩形之外的像素逐字节相同（`overlays_do_not_shift_body_pixels`）；`content_width` 与 `viewport` 不随浮层状态变化。
- **停靠面板**（大纲、历史）：开启时按 `PANEL_W` 预留版心，不按浮层零位移验收；开启/关闭不得改变块缓存与滚动位置（`outline_dock_keeps_blocks_and_scroll`），版心宽度按 `PANEL_W` 精确收窄。

## 七、对比度目标矩阵

**测量口径**：

- 对比度：WCAG 2.x 相对亮度比 `(L1+0.05)/(L2+0.05)`，sRGB→线性用 `c ≤ 0.03928 ? c/12.92 : ((c+0.055)/1.055)^2.4`，系数 `0.2126/0.7152/0.0722`（`crates/veil-ui/src/theme_matrix_tests.rs` 已按此实现）。
- 半透明色先做 src-over 合成到实际背景，再测合成结果。
- 层级分离：OKLab 欧氏色差 ΔE_OK（含明度与色度三轴），CIELAB ΔE 2 ≈ ΔE_OK 0.02。现状已实现（`crates/veil-ui/src/tokens.rs` 的 `oklab` / `de_ok`，门禁 `surface_hierarchy_is_perceptually_separated`：card–popup ≥ 0.02，modal 与 popup/card 之一 ≥ 0.01）。若该实现将来被回退为仅比明度差的 ΔL 版本，则按**待修正项**处理，不得以 ΔL 冒充感知色差。

| 类别 | 目标 | 浅色 | 深色 | 高对比度 |
|---|---|---|---|---|
| 正文文字 / 底色 | ≥ 7:1 | 16.67 | 12.16 | 21.00 |
| 次要文字（`muted`）/ 底色 | ≥ 4.5:1 | 5.10 | 6.38 | 11.30 |
| 次要文字（`muted`）/ `hover` | ≥ 4.5:1 | 4.53 | 4.60 | 6.90 |
| 强调色文字（`accent_fg`）/ `bg`·`chrome_bg`·`popup_bg`·`hover`·合成 `sel` | ≥ 4.5:1 | 最低 4.63（sel） | 最低 4.73（sel） | 最低 5.59（sel） |
| 语法 token / `code_bg` | ≥ 4.5:1 | 3 主题 × 7 token 门禁通过（`syntax_tokens_meet_contrast_on_code_bg`） | 同左 | 同左 |
| 链接 / 底色 | ≥ 4.5:1 | 5.42 | 7.74 | 7.03 |
| mark 上正文 | ≥ 4.5:1 | 已断言通过 | 已断言通过 | 已断言通过 |
| `kbd` 文字 / `kbd_bg` | ≥ 4.5:1 | 已断言通过 | 已断言通过 | 已断言通过 |
| 表格线（`grid`）/ 底色 | ≥ 3:1 | 3.34 | 3.55 | 10.13 |
| 滚动条拇指闲置态（`thumb` alpha 179 合成）/ 轨道（`chrome_bg`） | ≥ 1.5:1 | 1.54 | 1.96 | 6.08 |
| 滚动条拇指可操作态（`border_strong` 不透明）/ 轨道（`chrome_bg`） | ≥ 3:1 | 3.52 | 3.70 | 4.99 |
| 功能边界（`border_strong`）/ `popup_bg` | ≥ 3:1 | 3.73 | 3.69 | 5.30 |
| 功能边界（`border_strong`）/ `modal_bg` | ≥ 3:1 | 3.58 | 3.48 | 4.79 |
| 功能边界（`border_strong`）/ `chrome_bg` | ≥ 3:1 | 3.52 | 3.70 | 4.99 |
| 装饰边界（`chrome_border`）/ 页面底（`bg`） | ≥ 1.4:1 | 1.47 | 1.87 | 21.00 |
| 装饰边界（`chrome_border`）/ 卡片底（`chrome_bg`） | 登记参考（不入 1.4 门禁） | 1.39 | 1.70 | 19.17 |
| 装饰边界（`chrome_border`）/ 浮层底（`popup_bg`） | ≥ 1.4:1 | 1.47 | 1.54 | 19.80 |
| 装饰性占位（图片占位）/ 底色 | ≥ 1.4:1 | 已断言通过 | 已断言通过 | 已断言通过 |

正文、次要文字与链接三主题均已有可读性门禁（`body_secondary_and_link_meet_contrast_in_all_modes`）；`muted/hover` 与 `accent_fg` 五类 surface 由 `secondary_text_on_hover_meets_contrast`、`accent_fg_meets_text_contrast_on_all_surfaces` 锁定；滚动条分态与描边语义分别由 `scroll_thumb_states_meet_targets`、`border_strong_splits_from_decorative_border` 锁定；高对比度另有 `high_contrast_meets_readability_floor`。

**强调色分工（冻结）**：

| 槽 | 用途 | 浅色 | 深色 | 高对比度 |
|---|---|---|---|---|
| `accent` | 填充（主按钮底、选区指示条底） | `[43,108,176]` | `[14,99,156]` | 共享锚点提亮至 7:1 |
| `accent_fg` | 文字、焦点环、图标描边、当前项指示条 | `[36,93,152]` | `[135,186,248]` | `[190,215,240]` |
| `accent_text` | 填在 `accent` 上的反色文字 | `[255,255,255]` | `[255,255,255]` | `[0,0,0]` |

深色 `chrome_border` 由 `[60,64,70]` 提到 `[70,74,80]`：深色浮层底（`popup_bg` 45、`modal_bg` 49）比页面底亮，原值在浮层底上只有 1.32:1（< 1.4 门禁），会使浮层卡片边/分隔线在弹起面上消失；调整后 `bg` 1.87、`chrome_bg` 1.70、`popup_bg` 1.54、`modal_bg` 1.46，冷调偏移 `B−R = 10` 与「深色占位亮度 < 0.2」（实测 0.068）两条既有门禁不变。

浅色 `accent_fg` 由推荐值 `[36,95,155]` 微调为 `[36,93,152]`：前者在合成选区上实测 4.497:1，低于 4.5 门禁；后者 4.63:1，色相不变。

深色 `accent` 实测：对 `bg` 2.607:1、对 `popup_bg` 2.153:1、对 `hover` 1.88:1，均不可作为文字；文字/描边必须用 `accent_fg`（最低 4.73:1）。

规则：

1. 高对比度主题同样进入本矩阵，按同口径重做，不得以「高饱和」豁免任何一行。
2. 同一元素在多主题下逐一测，不得只测浅色。
3. 表格线压表头、正文压各类 surface 等叠加场景，测合成后的呈现色，不测声明色。
4. 本表即项目门禁的唯一口径：新增颜色或新状态必须先在表内登记目标与三主题实测值，再补断言；未登记的数值不得被代码当作参考值引用。

## 八、冻结量

以下四项为冻结值：任何改动都必须重跑全部门禁（`cargo test --workspace` 的视觉用例，含 `theme_matrix_tests`、`visual_regression_tests`、`metric_lint_tests`、`tokens` 像素对齐与字号测试、`pdf_layout` 标题字号测试、`docs/qa/golden/html` 字节比对），并在提交说明中写明重跑结果。

| 冻结项 | 值 | 位置 |
|---|---|---|
| `code_bg` 浅色 | `[245,245,245,255]` | `crates/veil-ui/src/theme/tokens.rs`（`Theme::light`） |
| `code_bg` 深色 | `[40,40,40,255]` | `crates/veil-ui/src/theme/tokens.rs`（`Theme::dark`） |
| `QUOTE_RAIL` | `3.0` | `crates/veil-ui/src/tokens.rs`（`doc::QUOTE_RAIL`） |
| 标题比值表 | §3.2 全表（基准比值 H1–H6 = 2.00 / 1.64 / 1.41 / 1.27 / 1.18 / 1.14，屏幕夹取上限 = 2.0 / 1.625 / 1.375 / 1.1875 / 1.0 / 1.0） | `docs/design/visual-contract.md` §3.2（实现位于 `type_scale::SCREEN_HEADING_CAP`、`view/layout/mod.rs`、`platform/pdf_layout/`） |
| 正文节奏 | 16 / 26、空行 8、段距 8、段间基线距 42 | `tokens::typography` / `tokens::doc` |

冻结解释：

- `code_bg` 两值与页面底（浅色 255、深色 30）的差异是「行内代码成块可辨」的最低条件，不得为统一灰阶而收窄。
- `QUOTE_RAIL = 3.0` 是 §四 rail 档的唯一实现，不得并入 hairline 或 caret。
- 标题比值表是 §3.2 那张；改一格即视为改契约，必须先修订本文版本号，再改两侧实现并重跑门禁。

## 九、图标规则

文首「应用内图标 = 不建图标系统，仅单色语义徽标，16/18 网格」的可执行条款：

1. **不引入图标资产**：不得引入图标字体（icon font）、第三方图标集（Lucide / Heroicons / Fluent 等）、SVG 图标包或位图图标文件；不得为图标新增依赖。应用内一切图形只能由现有像素原语（圆角矩形、矩形、线段）绘制。
2. **只允许语义徽标**：图标只能表达状态语义（错误 / 警告 / 信息），不得用于装饰、按钮配图或替代文字标签；徽标旁必须保留文字说明，不得出现「只有图标没有文字」的信息。
3. **单色线稿**：一个徽标只允许一种语义色——取 `theme.danger` / `theme.muted` / `theme.fg` 之一，内部笔画可用其反色；禁止多色、渐变、投影与纯装饰填充。
   - 现状：`paint_error_icon` 已是单色线稿——2px `danger` 外环、表面底色镂空、`danger` 感叹号，尺寸恒为 `DIALOG_ICON_SIZE`；像素测试 `error_badge_is_monochrome_line_art` 锁定环厚与环心底色（1.0 / 1.5 / 2.0 缩放）。
4. **尺寸只允许 16 / 18**：两种逻辑像素边长（1.0× 基准，随 scale 线性放大）。18 用于与模态标题同高的徽标（`surface::DIALOG_ICON_SIZE = 18`，且 `≥ typography::DIALOG_TITLE_SIZE`）；16 预留给与 UI 字号同高的行内位置（当前无实现）。禁止其他尺寸，也禁止非方形网格。
5. **线宽只取 §四 三档**：默认 hairline（1.0，`tokens::stroke::HAIRLINE`）；需要强调笔画时最多 caret（2.0，`surface::CARET_WIDTH`）；rail（3.0）不得用于图标。禁止为图标新增自由线宽。
6. **图标不得驱动布局**：徽标尺寸与间距只允许 `surface::DIALOG_ICON_SIZE` 与 `surface::DIALOG_ICON_GAP` 两个令牌；不得用图标宽度决定行高、按钮宽或栅格，图标必须装入其所在行/控件的既有几何。

## 十、主题闭集

文首「显示模式只有四种」的可执行条款。决策依据见 [`docs/adr/ADR-015-theme-mode-closed-set.md`](../adr/ADR-015-theme-mode-closed-set.md)，
需求登记见 [`docs/pipeline/requirements-register.md`](../pipeline/requirements-register.md) R-10 / R-11。

1. **入口闭集**：`ThemeFlavor` 只允许 `System` / `Light` / `Dark` / `HighContrast` 四项（`crates/veil-ui/src/theme/semantic.rs`）。`System` 不是第五套色板，而是按系统外观解析到 Light 或 Dark；因此实际色板恒为 **3 套**。新增第五项即视为改契约，必须先修订本文与 ADR。
2. **不做皮肤**：不得内置第二套皮肤、不得提供用户 CSS 主题入口、不得提供主题插件或主题包加载。理由不是成本，而是 §七 的对比度矩阵只在有限色板下可判定。
3. **新增颜色的准入**：任何新颜色只能作为「同一套语义 token 的第四种约束解」进入，且必须同时满足 §七 全部行与 §八 冻结量，并补齐 16 张截图基线（4 尺寸 × 4 DPI）。未登记的三主题实测值不得进入代码。
4. **导出/打印共用 token**：导出（HTML/PDF）与打印使用与屏幕相同的语义 token；屏幕与纸面的差异必须逐条写成断言，不得各自演化。差异清单尚未冻结，登记为需求 R-12（`已规格·未实现`）。
5. **反例不可引用**：Calmly 的 `h1..h6 margin: 0`、焦点模式 0.2 opacity（合成后 1.38–1.77:1）、主按钮 3.68:1 三处已判定不进本契约；MarkText 的 33 套主题在 §七 口径下 81/192 配对失败，作为「不做皮肤」的量化反证。

## 十一、chrome 出场与静止态预算

作用域：顶栏（`chrome::MENU_H`）、底栏（`chrome::STATUS_H`）及其命中区。**不含**文档内容区、滚动条（`chrome::SCROLL_W`）与 OS 窗口框架按钮。决策依据见 [`ADR-016`](../adr/ADR-016-chrome-auto-retreat.md)，需求见登记表 R-07 / R-08 / R-24 / R-25。

1. **几何不变**：退场只改变**绘制与命中**，不改变文档视口。`viewport().y` 恒为 `MENU_H × scale`、高度恒为窗口高减去两条带；禁止为"腾出空间"而扩张视口或触发重排版。
2. **双栏同退**：顶栏与底栏在同一状态机下同时退场、同时回归；禁止只退其一，也禁止两栏各自计时。
3. **时序闭集**：离场为 `delay 1 s` + `motion::FAST`(120 ms) 淡化；入场 ≤ `motion::FAST` 且**无延迟**。新增时长或缓动曲线即视为改契约。
4. **触发条件**：离场 = 指针不在顶/底命中带内 **且** 距最后一次输入 ≥1 s；入场 = 指针进入命中带，或在退场态下 `Esc` 连按两次（两次间隔 ≤500 ms）。菜单展开、搜索激活、模态打开期间**不得**离场。
5. **静止态预算**：静息（指针不在命中带、距最后输入 ≥2 s、无浮层）时，应用级可点击命中区 **= 0**；若未来保留任一常驻入口，上限为 **2**。计数域排除：文档内容命中、滚动条、OS 窗口按钮、已展开浮层内的菜单项。
6. **命中与绘制同源**：命中区必须由绘制所用几何**同一函数**派生；禁止维护独立的"隐形按钮"清单。断言以「枚举出的命中区」与「本轮绘制的控件矩形」一一对应且数量相等为判据。
7. **可发现性下限**：退场态下，菜单入口 ≤2 次交互可达；字数/行列统计随底栏常驻显示（用户裁定 2026-12-20：不单列菜单项），退场态下指针入带召回（1 次交互）即可见。此项不满足即判退场策略失败（整包回退，不允许局部豁免）。
8. **动画关闭后的退化**：用户在设置中关闭动画时，离场/入场时长均为 0 ms；第 5、6、7 条的预算、同源与可达性判据**不变**，只把时长归零。

## 十二、焦点压暗档位

作用域：焦点模式（focus mode）对非当前块的压暗。需求见登记表 R-09；取代 v3 中「固定 40%」的单值表述。

1. **档位闭集**：压暗只允许 `tokens::alpha::AlphaStep::{P28, P40, P48}` 三档（28% / 40% / 48%），默认 `P40`。禁止裸浮点、禁止第四档、禁止连续滑杆。**v4.1 修订**：原第三档 `P55` 在浅色主题合成后正文 2.60:1、`fg` 2.81:1，与第 2 条不可同时成立（K4）；按风险预案收窄为 `P48`（alpha 122），实测浅色 3.13–3.47:1、深色 4.53:1、高对比 5.75:1。`P55` 仍保留在 §5 阶梯中用于 mark 底，但不得用于焦点压暗。
2. **对比度下限**：三主题 × 三档，压暗后的文字对底必须 **≥3.0:1**；由 `theme_matrix_tests` 逐项断言，任一失败即门禁红。
3. **单层遮罩**：同一屏只允许一层压暗；压暗层不得与模态遮罩、图片预览遮罩叠加共用同一 alpha。**v4.1 澄清**（ST6 追溯后用户裁定）：语义为「不得叠加」——模态/设置/图片预览打开时抑制焦点压暗（`App::focus_dim_layer_active`），同屏只保留浮层那一层；「alpha 数值相同」（如深色默认 `P40`=102 与 `SCRIM`=102）本身不构成违规。判据：浮层打开前后切换焦点模式，帧像素必须逐字节一致（`focus_dim_is_single_layer_under_scrim`）。
4. **入口不新建**：档位入口复用既有设置行，不新建设置页、不新增浮动控件。
5. **状态约束**：退出焦点模式后不得残留 alpha；切换主题或 DPI 时档位保持（档位是语义值，不是颜色值）。
