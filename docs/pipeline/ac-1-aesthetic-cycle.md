# AC-1 审美周期（2026-12-19）

> 性质：审美周期的**阶段状态与事实基线**单一居所（ICM ST0–ST10）。
> 章程：[`docs/01-define-design.md` §C](../01-define-design.md)（为谁 / 不做什么 / 谁拍板 / 成功判据 S-1…S-6 / 发布禁忌）。
> 阶段机：[`icm-project-pipeline.md`](./icm-project-pipeline.md)。需求登记：[`requirements-register.md`](./requirements-register.md)。
> 参照树：[`docs/reference/calmly-parity-tree.md`](../reference/calmly-parity-tree.md)（Calmly 事实唯一居所，本文件不复述其数值）。
> 本文只记 AC-1 阶段、WIP、基线与队列；不复制视觉数值（真源是 `visual-contract.md` 与 `tokens.rs`）。

## 0. 一页状态

| 项 | 值 |
|---|---|
| 周期 | **AC-1 审美周期**（Calmly Writer + Script + Online 参照） |
| 当前阶段 | **ST10 复盘结案：内部候选 v3.1.5-rc.1（fail-closed，未发布）** |
| ST0 出口 | 已冻结（提交 `03fba42`，章程 §C） |
| ST1 出口 | 已产出基线（本文 §1）；像素基线 v0 已实测（§1.3），覆盖缺口见 §1.4 |
| ST2 出口 | 已冻结登记（R-07 / R-08 / R-24 / R-25 可排期；R-26 判 `参照保留`），见 §3 |
| ST3 出口 | 已冻结 5 个工作包与发布列车（§4），WIP 满员 |
| ST4 出口 | 已冻结三件产物：契约 **v4**（§十一 8 条 + §十二 5 条）、[`ADR-016`](../adr/ADR-016-chrome-auto-retreat.md)、[`ac-1-test-plan.md`](../design/ac-1-test-plan.md) |
| ST5 出口 | 五包全部落地（WP-4 / EP-1 / EP-3 / EP-2 / DP-1），契约升 **v4.1**；证据见 §6 |
| ST5 WIP | **5 / 5（EP-1 / EP-2 / EP-3 / WP-4 / DP-1 全部完成）** |
| ST6 出口 | **独立验证 PASS**（三轮：FAIL → FAIL → PASS，13 条条款追溯全过，4 组突变全部可红）；报告 [`05-st6-report.md`](../qa/evidence/ac1-st6/05-st6-report.md) |
| ST7 出口 | **集成回归 PASS**（core → visual → qa → docs 顺序合入；全量测试除既有环境红外全绿；体积 14,562,304 B、启动 190 ms 达标）；冒烟 `NOT_RUN`（环境注入 `Character("0")`，pre-AC-1 同样失败）；报告 [`05-st7-report.md`](../qa/evidence/ac1-st7/05-st7-report.md) |
| ST8 出口 | **首轮否决 → 复验放行（附条件）**：F-01（启动态指针 `(0,0)` 被当命中带）已修复并经 ST6/ST7 复核；F-02 档位与登记表已同步；RC `2ef0cd3`（`b82144500030e8aa`）record/smoke/archive/checksum/SBOM 全 passed，unsigned-beta、`release_ready=false`。条件 G-01：ST9 前 bump 版本号并重出 SBOM/record。结论见 [`04-st8-verdict.md`](../qa/evidence/ac1-st8/04-st8-verdict.md) |
| 下一条队列 | **周期已结案**；重入 ST9 需：证书+时间戳 → 安装/卸载 smoke → `release_ready=true`。周期外待办：S-6 走查、真机 DPI/Mica 取证 |
| 基线 HEAD（测量时） | `03fba42`（2026-12-19，ST0 章程提交；ST1 文档提交后 HEAD 前进一格属预期） |
| 工具链 | cargo / rustc `1.99.1`（本机，Windows 11） |
| 参照树版本 | `docs/reference/calmly-parity-tree.md`（R24：新增 Script 枝 §3.O，Online 复验见「文首之二」） |

**一句话**：ST5 已把「纸感差距」落成可跑通、可红可绿的门禁——静止态应用级命中区 0、退场零位移、三主题 × 四档 DPI 矩阵可复算；ST6 独立验证 PASS、ST7 集成绿（冒烟环境阻塞 `NOT_RUN`），但 ST8 红队抓到**启动态 chrome 不退场**（指针初值 `(0,0)` 被当命中带）并否决，现退回 ST5 闭环后再复核。

## 1. 事实基线（ST1）

### 1.1 代码与工具链

| 项 | 实测 |
|---|---|
| HEAD | `03fba42`（`docs(pipeline): 冻结 AC-1 审美周期章程（ST0）`） |
| crate 分层 | `veil` → `veil-ui` → `veil-core`（单向，`boundary_guard` 守护） |
| 工具链 | cargo 1.99.1 / rustc 1.99.1 |
| 渲染栈 | winit + softbuffer + cosmic-text，自绘 chrome，无 egui / 无 WebView |

### 1.2 令牌实测（数值真源，本文只引位置）

| 令牌 | 实测值 | 出处 |
|---|---|---|
| 正文 | `BODY_SIZE=16` / `BODY_LINE_HEIGHT=26`（1.625） | `crates/veil-ui/src/tokens.rs:420,422` |
| 段距 | `PARA_GAP=8`、`HEADING_GAP=16`（= `PARA_GAP×2`）、`BLANK_LINE_H=8` | `tokens.rs:453,456,460` |
| 动效 | `FAST=120ms`、`DIM=250ms`、`TIERS=[FAST,DIM]`（两档闭集） | `tokens.rs:610,615,619` |
| alpha 阶梯 | `P8/P12/P20/P28/P40/P48/P55/P70/P100`（v4.1 增 `P48`）；`SCRIM=P40` | `tokens.rs:15-33,70` |
| 焦点压暗 | `focus_dim_alpha(config.focus_dim_percent)`，闭集 `{28,40,48}%`（默认 40%） | `crates/veil-ui/src/tokens.rs`（闭集）／`paint/mod.rs`（绘制读取） |
| 圆角 | `RADIUS_CONTROL=4 < CORNER=6 < DIALOG=8`；`SEGMENT=CONTROL−PAD(3)` | `tokens.rs:137,144` |
| 阴影 | `SHADOW_FLOAT`(5 层) / `SHADOW_WINDOW`(7 层)，`SHADOW_TIERS` 两档白名单 | `tokens.rs:107,114,129` |
| chrome | `MENU_H=30.0`、`STATUS_H=26.0`、`SCROLL_W=12` | `crates/veil-ui/src/chrome/mod.rs:25,26` |

**判定**：R-04 / R-05 / R-06 的令牌已落地（与登记表一致）；R-07 / R-08 仍无实现；R-09 只有固定 40%。

### 1.3 像素基线 v0（实测，非推断）

证据：[`docs/qa/evidence/ac1-st1/01-pixel-baseline.txt`](../qa/evidence/ac1-st1/01-pixel-baseline.txt)
探针：`crates/veil-ui/tests/probe_pixel_baseline.rs`（`#[ignore]`，只测量、不设门禁）
命令：`cargo test -p veil-ui --test probe_pixel_baseline -- --ignored --nocapture`

| 指标 | 实测 | 与契约关系 | 判定 |
|---|---:|---|---|
| 帧尺寸 | 800 × 600 | headless 默认（无窗口） | 口径 |
| 纸面底色 | `#FFFFFF` | Light 主题 `bg` | 一致 |
| 顶部 chrome | 29 px `#F8F8F8` + 1 px `#D0D5DD` 分隔线 = **30 px** | `MENU_H=30` | 一致（差 1 不是缺陷，是分隔线） |
| 纸面行数 | **544 px**（y=30…573） | `600 − 30 − 26` | 一致 |
| 底部 chrome | 1 px 分隔线 + 25 px `#F8F8F8` = **26 px** | `STATUS_H=26` | 一致 |
| 相邻段落首行墨迹起点 | 52 / 94 / 136 / 178 → 节距 **42 px** | `26 + 8 + 8 = 42`（契约 §3.1） | 一致 |
| 正文墨迹对纸面（最有利像素） | **16.86 : 1** | 契约 §7 目标 ≥4.5 | 通过 |
| 焦点压暗后墨迹对纸面 | **4.48 : 1** | 契约 §5 规则 4 目标 ≥3.0 | 通过 |
| 顶栏墨迹列组 | 4（proxy） | 可视字符组数，非命中区枚举 | 仅趋势 |
| 底栏墨迹列组 | 10（proxy） | 同上 | 仅趋势 |
| 常驻 chrome 像素总量 | **56 px**（30 + 26） | 参照树判定的"纸感第一因" | 待 ST5 |

**方法说明（可复算）**：`QaApp::render_pixels()` 返回的位图与产品 `Frame::pixels` **同源**（present 是唯一外部副作用），因此这里量的是"窗口真正收到的像素"，不含窗口装饰与 Mica。行众数色用于识别条带边界（对字形抗锯齿与光标稳健）；段落节距用"连续墨迹段起点差"取中位数；对比度用 WCAG 2.x 相对亮度，取区域内**最有利像素**（可读性上限）。

### 1.4 像素基线的覆盖缺口（ST4 必须关闭，否则 ST6 不可放行）

| # | 缺口 | 现状 | 关闭判据 |
|---|---|---|---|
| 1 | 三主题像素基线（Dark / HighContrast） | ST5 已关闭：`QaApp::set_flavor` 与 `probe_theme_dpi_matrix` 输出三主题矩阵 | 门面暴露主题选择，探针输出三主题矩阵 |
| 2 | 四档 DPI（1.0 / 1.25 / 1.5 / 2.0） | ST5 已关闭：`QaApp::set_scale` 与矩阵探针输出四档节距与条带 | 门面暴露 scale；探针输出四档节距与条带 |
| 3 | S-1「静止态可点击控件 ≤2」 | ST5 已关闭：`hit_regions()` / `painted_controls()` / `chrome_state()` 与 `retreat_after_delay_zeroes_resting_affordances` | 在 ST4 定义可测口径（命中区枚举，或"栏是否绘制"的等价判据） |
| 4 | 真机窗口像素（装饰 / Mica / 字体回退） | ST6 复核仍 **`NOT_RUN`**（验证会话无法切换系统缩放；headless 四档矩阵已覆盖几何） | 真机 150% DPI 截图 + 与 headless 帧比对差异归因（ST9/实机） |
| 5 | 探针的 golden 断言 | ST5 已关闭：`pixel_baseline_assertions` / `theme_dpi_matrix_is_measurable` 为常规门禁 | ST5 把基线转成断言（ST6 才可"曾红今绿"） |

> 缺口 1/2 是**门面 API 缺失**，不是产品缺陷；但按"不能让验证等实现"的纪律，它们必须在 ST4 之前进设计，在 ST5 里由独立工作包关闭。

### 1.5 测试与门禁现状（本机实测）

证据：[`02-test-baseline.txt`](../qa/evidence/ac1-st1/02-test-baseline.txt)、[`03-failure-and-syntax.txt`](../qa/evidence/ac1-st1/03-failure-and-syntax.txt)

| 命令 | 结果 | 判定 |
|---|---|---|
| `cargo test -p veil-ui`（lib） | 1557 passed / **1 failed** / 15 ignored | 既有红，见下 |
| `cargo test -p veil --lib` | 307 passed / 0 failed / 2 ignored | 绿 |
| `cargo test -p veil --test syntax_matrix` | 5 passed（471.58 s） | 绿（`syntax_matrix_surfaces` 本机不再复现红） |

**唯一失败**：`shell::tests::real_event_loop::second_window_failure_real_event_loop_and_native_prompt`
- 断言位置 `crates/veil-ui/src/shell.rs:633`，差值为**文本前缀多一个 `0`**：

```text
left : "0# 原始文档\n\n第二窗口失败后这段文字必须保留。"
right: "# 原始文档\n\n第二窗口失败后这段文字必须保留。"
```

- 判定：与审美无关的**既有失败**，属于渲染/持久化路径的独立缺陷；AC-1 不修（章程 C2「不新增功能」不含修 bug，但本周期范围是表现层）。已登记为 ST2 输入，由用户决定是否开独立周期。

### 1.6 环境与 `NOT_RUN`（不得冒充已验证）

| 项 | 状态 | 解除条件 |
|---|---|---|
| 真实代码签名 + RFC3161 时间戳 | `NOT_RUN` | 具备证书与时间戳服务 |
| SBOM 与 `Cargo.lock` 一致性 | `NOT_RUN` | ST9 前补齐脚本执行 |
| 安装 / 卸载 / 升级 smoke | `NOT_RUN` | 需要打包产物 |
| 真实 SmartScreen 表现 | `NOT_RUN` | 首发机记录 |
| 三主题 × 四档 DPI 像素矩阵 | `NOT_RUN` | 关闭 §1.4 缺口 1/2 |
| 真机窗口截图（含 Mica 与字体回退） | `NOT_RUN` | 关闭 §1.4 缺口 4 |
| Calmly 桌面版实测对照 | `NOT_RUN` | 未安装、未购买；只用发布产物静态证据 |

## 2. 参照输入（ST1 → ST2）

| 输入 | 位置 | 对 AC-1 的影响 |
|---|---|---|
| Calmly Script 枝（新增） | 参照树 §3.O | 证明「≤2 静止控件」是 **Writer 单家策略**，家族内部对"底栏是否隐藏"存在分歧；贡献两条纪律：只让导航让位、`Esc` 召回 |
| Online 发布产物复验（R24） | 参照树「文首之二」 | 版本串与字节数未变，**排版数值全部成立**；更正 5 处口径（动效时长/缓动、圆角与阴影"令牌 vs 字面量"、版心档数、计数器隐藏机制） |
| Veil 像素基线 v0 | 本文 §1.3 | 把"纸感差距"落成可比较的量：常驻 chrome 56 px、段落节距 42 px、压暗 4.48:1 |

## 3. ST2 登记结果（已冻结，2026-12-19）

| # | 登记行 | 来源 | 裁决 / 待答问题 |
|---|---|---|---|
| 1 | **R-08** 顶栏**与底栏一起**离场（1 s 延迟 + 120 ms） | Writer §3.E E1 + **用户裁定 2026-12-19** | 已裁决：**底栏随顶栏一起退场**；不做「只隐藏顶栏」的半套 |
| 2 | **R-07** 静止态可点击控件 ≤2 | Writer §3.E | 判据锁定为**命中区枚举**（test-only API，ST4 定），不接受墨迹组代理 |
| 3 | **R-25** 退场态可发现性（S-6） | 章程 §C4 | 退场后菜单 ≤2 次交互可达；字数/行列随底栏常驻（用户裁定 2026-12-20 移除菜单项）；需 5 名非作者走查记录 |
| 4 | **R-24** `Esc Esc` 召回 | Script §3.O O1 | 不新建快捷键体系；菜单/搜索激活时 `Esc` 走原语义 |
| 5 | **R-09（未实现部分）** 焦点压暗档位 `{28,40,48}%`（v4.1 修订，原 `{28,40,55}%`） | Writer/Script 共有反例 | 档位入口复用既有设置行，不新建设置页；55% 因浅色主题 2.60–2.81:1 被收窄为 48%（K4，用户 2026-12-19 裁定） |
| — | **R-26** 打印预览与 PDF 共用同一 layout | Script §3.O O4 | 判 **`参照保留`**：属架构纪律，超出章程 C1「屏幕表现层」作用面 |

**明确不实现（已写入登记表 §3）**：Script 的 9 套主题与 VS Code 主题导入（R10）、字符计量版心与 50–400% 字号（R11）、首启纯空白（R12）、底部常驻工具带（R13）。

**ST2 出口判定**：每条候选都能回答「来源是谁、解决什么、不做什么、怎么验收」；无一条以「Calmly 有」为唯一理由。**WIP 计 3 个需求包**（① chrome 出场：R-07 + R-08 + R-25 ② 压暗档位：R-09 ③ 召回：R-24），未超 ST2 上限；R-26 判 `参照保留`，不占 WIP。

## 4. ST3 范围冻结（2026-12-19）

**WIP：5 / 5（满员）**。每包只对应登记行，不跨里程碑；包内不含任何新增功能。

| 包 | 名称 | 登记行 | 范围 | 非目标 | 验收门 | 回滚 |
|---|---|---|---|---|---|---|
| **EP-1** | chrome 出场策略 | R-07 + R-08 + R-25 | 顶/底栏同时退场（离场 1 s 延迟 + 120 ms、入场 ≤120 ms）；命中区几何；退场后窗口控制仍可用；静止态命中区 ≤2 | 不做"只隐藏顶栏"；不做常驻隐藏开关的第二套 UI；不新增浮动按钮 | 命中区枚举 ≤2；三主题 × 四档 DPI 像素证据；退场/入场零 1 px 正文位移 | 还原该包提交（无 feature flag） |
| **EP-2** | 焦点压暗档位 | R-09（可调部分） | 档位 `{28, 40, 48}%` 取自 `AlphaStep::{P28,P40,P48}`，默认 40%；入口复用既有设置行（v4.1：55% 收窄为 48%，见 K4） | 不新增设置页；不做滑杆连续值；不照搬 0.2 | 三主题 × 三档压暗文字 ≥3:1，逐项断言 | 还原提交 + 重生成对应 golden |
| **EP-3** | `Esc Esc` 召回 | R-24 | 退场态下连按两次 `Esc` ≤500 ms 恢复；菜单/搜索打开时 `Esc` 走原语义 | 不新建快捷键体系；不改既有 `Esc` 语义 | 状态机断言 + 手工走查；与 EP-1 的状态机共用一套 | 还原提交（保留 EP-1） |
| **WP-4** | 视觉回归基线重建与断言 | R-07 判据 / §1.4 缺口 1–3 | 关闭三个 harness 缺口：`qa` 门面暴露主题与 scale；命中区枚举 test-only API；把 ST1 的 `PROBE` 基线转成断言 | 不改产品行为；不引入新依赖；不放宽既有对比度门禁 | 探针从"只打印"变"可红可绿"；三主题 × 四档 DPI 矩阵可跑 | 还原提交（EP-1/EP-2 不受影响） |
| **DP-1** | 契约 v4 与文档事实对齐 | 章程 §C / 契约 v3 | `visual-contract.md` 升 v4：新增出场时序、静止态控件预算、压暗档位条款；同步登记表、周期文档、README 相关描述 | 不删 v3 任何对比度/色阶/字号/线宽/叠放条款 | v4 条款均可指到断言；条款总数不减少；`docs_policy` 全绿 | 还原提交 |

**依赖与并行**

- `EP-1` → `EP-3`（EP-3 依赖出场状态机；不可先做）。
- `EP-2` 与 `WP-4` 可并行；`EP-1` 也依赖 `WP-4` 的命中区枚举 API 才能出验收证据，故 `WP-4` 优先起。
- `DP-1` 在 `EP-1` / `EP-2` 数值定稿后收口（否则契约落后于实现）。
- 集成顺序：`WP-4 → EP-1 → EP-3 → EP-2 → DP-1`（验证能力先于被验证物）。

**发布列车（门禁驱动，不按日期）**

```
ST4 设计冻结 → ST5 实现窗（5/5）→ ST6 独立验证 → ST7 集成回归
→ ST8 RC + 红队 → ST9 发布门（签名不可用则 fail-closed）→ ST10 复盘
```

**风险登记**

| # | 风险 | 触发信号 | 处置 |
|---|---|---|---|
| K1 | 可发现性退化（S-6 / R-25 失败） | 菜单 >2 次交互；底栏统计不可见且无法 1 次召回；走查记录不通过 | 回退 EP-1 全部；不允许"先上线再改" |
| K2 | chrome 出入场导致正文 1 px 位移 | 像素 diff 出现整体 y 抖动 | 回 ST4 重定 viewport 计算；不许用"补偿 1 px"特例 |
| K3 | 命中区与绘制不一致（隐形按钮） | 命中区枚举数 > 可见控件数 | 回 EP-1，命中区必须由同一几何派生 |
| K4 | 压暗档位使对比度门禁红 | 任一主题 × 任一档 <3.0 | 收窄档位集合；不得放宽门禁。**2026-12-19 已触发一次**：P55 浅色主题 2.60–2.81:1 → 用户裁定新增 `P48` 替代 55%（契约 v4.1），门禁阈值不动 |
| K5 | 重建 golden 吞掉真实回归 | 差异未逐条归因 | 退回 ST6；禁止"重新生成基线"式收尾 |
| K6 | 与 P1 ST9 交付物冲突 | 签名/发布脚本被本周期改动 | 签名最后做；本周期不触碰发布脚本 |

## 5. WIP 与停手

- ST2 WIP ≤3（已关闭，实际 3 个需求包）。
- ST5 WIP ≤5（**5/5 已全部完成**）→ 不开第 6 包。
- 出现"必须加功能才能解决"→ 回 ST0/ST2。
- 缺口 1–3/5（`WP-4`）已关闭；缺口 4（真机像素）仍 `NOT_RUN`，由 ST6 补证。
- `K1`/`K2`/`K3` 任一触发 → 回 EP-1 或 ST4，不许打补丁。

## 6. 证据索引

| 类别 | 路径 |
|---|---|
| 像素基线 | [`docs/qa/evidence/ac1-st1/01-pixel-baseline.txt`](../qa/evidence/ac1-st1/01-pixel-baseline.txt) |
| 测试基线 | [`02-test-baseline.txt`](../qa/evidence/ac1-st1/02-test-baseline.txt) |
| 失败与语法矩阵 | [`03-failure-and-syntax.txt`](../qa/evidence/ac1-st1/03-failure-and-syntax.txt) |
| 探针源码 | [`crates/veil-ui/tests/probe_pixel_baseline.rs`](../../crates/veil-ui/tests/probe_pixel_baseline.rs) |
| ST5 三主题 × 四档 DPI 矩阵 | [`docs/qa/evidence/ac1-st5/01-probe-matrix.txt`](../qa/evidence/ac1-st5/01-probe-matrix.txt) |
| ST6 独立验证报告（PASS） | [`docs/qa/evidence/ac1-st6/05-st6-report.md`](../qa/evidence/ac1-st6/05-st6-report.md) |
| ST6 门禁/矩阵/突变/性能 | [`02-gates.txt`](../qa/evidence/ac1-st6/02-gates.txt)、[`03-matrix.txt`](../qa/evidence/ac1-st6/03-matrix.txt)、[`04-mutation-redproof.txt`](../qa/evidence/ac1-st6/04-mutation-redproof.txt)、[`06-perf.csv`](../qa/evidence/ac1-st6/06-perf.csv) |
| ST7 集成报告（PASS / 冒烟 NOT_RUN） | [`docs/qa/evidence/ac1-st7/05-st7-report.md`](../qa/evidence/ac1-st7/05-st7-report.md) |
| ST7 全量测试与门禁 | [`01-workspace-test.log`](../qa/evidence/ac1-st7/01-workspace-test.log)、[`03-gates.txt`](../qa/evidence/ac1-st7/03-gates.txt) |
| ST7 冒烟 NOT_RUN 归因 | [`02-smoke-not-run.txt`](../qa/evidence/ac1-st7/02-smoke-not-run.txt) |
| ST7 跨工作流矩阵 | [`04-workflow-matrix.md`](../qa/evidence/ac1-st7/04-workflow-matrix.md) |
| ST8 RC 候选记录（未成立） | [`01-rc-candidate.txt`](../qa/evidence/ac1-st8/01-rc-candidate.txt) |
| ST8 红队 checklist | [`02-red-team-checklist.md`](../qa/evidence/ac1-st8/02-red-team-checklist.md) |
| ST8 否决结论与风险登记 | [`03-verdict.md`](../qa/evidence/ac1-st8/03-verdict.md) |
| ST5 回退修复 F-01（启动态指针判定） | [`01-fix.txt`](../qa/evidence/ac1-st5-f01/01-fix.txt) |
| ST6 复核 F-01（首轮 FAIL → PASS） | [`01-st6-verification.md`](../qa/evidence/ac1-st6-f01/01-st6-verification.md) |
| ST7 复集成 PASS（全量 + 冒烟） | [`04-st7-report.md`](../qa/evidence/ac1-st7-f01/04-st7-report.md)、[`02-gates.txt`](../qa/evidence/ac1-st7-f01/02-gates.txt)、[`03-smoke.txt`](../qa/evidence/ac1-st7-f01/03-smoke.txt) |
| ST8 复验：放行（附条件） | [`04-st8-verdict.md`](../qa/evidence/ac1-st8/04-st8-verdict.md)、[`01-rc-candidate.txt` §六](../qa/evidence/ac1-st8/01-rc-candidate.txt) |
| ST9 fail-closed（内部 RC 3.1.5-rc.1） | [`03-st9-report.md`](../qa/evidence/ac1-st9/03-st9-report.md)、[`01-failclosed.txt`](../qa/evidence/ac1-st9/01-failclosed.txt)、[`02-rc-build.txt`](../qa/evidence/ac1-st9/02-rc-build.txt) |
| ST9 补充：本地自签名（含时间戳） | [`06-local-signing.txt`](../qa/evidence/ac1-st9/06-local-signing.txt) |
| ST9 补充：真机 150% DPI / Mica 截图 | [`03-readme.md`](../qa/evidence/ac1-st9/dpi-150/03-readme.md) |
| ST10 复盘结案 | [`01-retrospective.md`](../qa/evidence/ac1-st10/01-retrospective.md) |
| 参照树 | [`docs/reference/calmly-parity-tree.md`](../reference/calmly-parity-tree.md) |
