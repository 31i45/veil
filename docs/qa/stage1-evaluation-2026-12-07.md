# Veil Stage 1 评估：可量化三产品对照（2026-12-07）

> 2026-12-18 文档纠偏：本报告是 **2026-12-07 历史快照**。仅将 D6-02 / D6-03 / D6-07 的状态词与计数回填为 [`docs/facts/status.md`](../facts/status.md) 的统一口径；其余数字、结论与当日记录不改写。
>
> 起点：`quality-audit-phase0-1-plan.md`（Phase 0+1，HEAD 214a803）
> 本阶段范围：只做可自动化、可复现、可量化的对照与修复；不推送 GitHub；不改产品契约
> 对照产品：Typora 0.9.86（旧版）、Typedown 1.2.18.0（MSIX/WinUI）
> 2026-12-08 后续：Q-D5-01 已按产品口径关闭——首帧 89.0 ms 达标，全量顺序排版改为后台/导出 `<300 ms` 护栏（234.48 ms PASS）；详见 `quality-baseline-2026-12-07.md` §6。

## 1. 结论

1. **跨产品结构 diff 不可行，文件级保存保真可行**。Typora 0.9.86 无 CLI、UIA 只能读菜单；Typedown 可用命令行打开、UIA 可点菜单，但 WebView2 正文无 UIA 文本；Veil 内容区自绘且 UIA 已移除。三者的可量化交集是「打开 → 保存 → 文件字节 diff」。
2. **Veil 的渲染正确性用内部一致性门禁量化**。本阶段把 CommonMark Suite B 精确 HTML 从 **630/652 提升到 640/652**，规范化从 **631/652 提升到 641/652**；残余 12 例逐条登记，不做无归因的重构。
3. **保存保真对照**：Veil 6/6 逐字节一致（含 BOM/CRLF、修改后保存）；Typora 0.9.86 在本次 6 样本中同样 6/6；Typedown 唯一可完成的 S3 显示 BOM 去除、CRLF→LF、文本不变。参考产品只作观测，不作 Veil 缺陷。
4. **Q-D5-01 保持登记**：5005 块全量排版 229.62 ms 未达内部 <100 ms（Stage 3 已从 276.01 ms 降至 229.62 ms，−17%）；`cold_layout=185.57 ms`（约 81%），主因是每块 shaping 固定成本 + 代码块一次性解析。已完成两处定向优化（见 §11），架构级重写另行立项，不调阈值。

## 2. 方法与证据边界

- **结构真值**：Veil 只认进程内门面（`crates/veil-ui/src/qa.rs`、`crates/veil/src/qa.rs`）与 `veil-core` 公开 API；参考产品不提供可比结构树。
- **硬门禁**：Veil 一致性、语法矩阵、全量测试、性能门禁。参考产品结果只进观测表，不参与 Veil 判定。
- **像素**：截图只作证据，不作门禁。
- **版本折扣**：Typora 0.9.86 与 1.x 在 CLI/UIA/配置格式上差异大，结论不外推。

## 3. 三产品自动化能力（实测）

| 能力 | Veil | Typora 0.9.86 | Typedown 1.2.18.0 |
|---|---|---|---|
| 带文件启动 | `veil.exe <file>` | `Typora.exe <file>` | `Typedown.exe <file>`（full-trust MSIX） |
| CLI 导出 | 无（走进程内门面） | 不支持（`--help/--version/--export` 均被忽略） | 不支持（无参数解析） |
| 保存自动化 | `Ctrl+S`（需前台） | `Ctrl+S`（需前台；盲发会落到其它应用） | `Ctrl+S` 或 UIA 菜单 Invoke |
| 正文 UIA | 无（产品裁决移除） | 无（Document 不支持 TextPattern/ValuePattern） | 无（WebView2 仅 Pane） |
| 保存保真 | 字节可逆契约（本次 6/6） | 未修改不重写；修改保存保留 BOM/CRLF（本次 6/6） | 去 BOM、CRLF→LF；文本不变（S3 n=1） |
| 证据 | `qa.rs` dump/HTML/PDF | 保存前后 SHA-256/字节 diff | 保存前后 SHA-256/字节 diff |

## 4. 保存保真矩阵（6 样本）

> 样本：S1 LF 纯文本；S2 CRLF；S3 BOM+CRLF；S4 表格+任务列表；S5 脚注+行内公式+Mermaid；S6 中文+emoji+硬换行。
> 指标：逐字节一致数 / BOM 保留数 / CRLF 保留数 / 内容改写样本数。

### 4.1 结论表

| 产品 | 逐字节一致 | BOM 保留 | CRLF 保留 | 内容改写 | 样本数 | 归类 |
|---|---|---|---|---|---|---|
| Veil | 6/6 | 1/1 | 2/2 | 0/6 | 6 | 契约保真：保存仅写回相同字节 |
| Typora 0.9.86 | 6/6 | 1/1 | 2/2 | 0/6 | 6 | 实测保真（未修改时不重写） |
| Typedown 1.2.18.0 | 0/1 | 0/1 | 0/1 | 0/1 | 1（仅 S3） | 编码/行尾规范化：去 BOM、CRLF→LF，文本不变 |

### 4.2 每样本明细

> SHA-256 取前 12 位；LF=裸 LF 行数；"同前"=保存后字节完全一致。

| 样本 | 保存前 字节/SHA/BOM/LF/CRLF | Veil 后 | Typora 后 | Typedown 后 |
|---|---|---|---|---|
| S1 纯 LF | 224/C497311D37A0/无/12/0 | 同前 | 同前 | BLOCKED |
| S2 纯 CRLF | 235/66184795FB63/无/0/12 | 同前 | 同前 | BLOCKED |
| S3 BOM+CRLF | 257/6B50A2D94A25/有/0/10 | 同前 | 同前 | 244/8F1C04B101FA/无/10/0 |
| S4 表格+任务 | 213/B6DA599D5DC8/无/13/0 | 同前 | 同前 | BLOCKED |
| S5 脚注+公式+Mermaid | 247/F7C697BBA025/无/14/0 | 同前 | 同前 | BLOCKED |
| S6 中文+emoji+硬换行 | 285/ED0E7B2D9586/无/10/0 | 同前 | 同前 | BLOCKED |

**按键有效性对照**：点击正文输入 `x` 后再 `Ctrl+S`，三者均落盘（Veil 258 B、BOM/CRLF 保留；Typora 258 B、BOM/CRLF 保留；Typedown 247 B、BOM 去除、CRLF→LF），排除「Ctrl+S 未送达」误判。

**与先前单样本探查的偏差**：早期探查曾观察到 Typora 保存剥 BOM；本次 6 样本矩阵未复现。0.9.86 的写盘行为依赖是否实际修改/触发重写，**以本次 n=6 为准**，不据此判 Veil 缺陷。

**证据与清理**：当次临时目录 `%TEMP%\veil-eval-839858`（`results\*/matrix.csv`、`run.log`、截图）已在收尾时整体删除；进程数=0。数据来自当次实测日志，方法可用 `tools/walkthrough.ps1` 的前台/按键手法复现。

## 5. 渲染结构改进（Veil 内部，硬门禁）

### 5.1 修复前后

| 指标 | 修复前 | 修复后 | 变化 |
|---|---|---|---|
| CommonMark 结构 A | 652/652 | 652/652 | 0 |
| CommonMark 精确 HTML B | 630/652 | **640/652** | +10 |
| CommonMark 规范化 B | 631/652 | **641/652** | +10 |
| CommonMark 行内 C/D | 650/652 | 650/652 | 0 |
| GFM A/C/D 与规范化 | 23/23 | 23/23 | 0 |
| 语法矩阵 | 15036/15036 | 15036/15036 | 0 |

### 5.2 本阶段修复的 10 例

| 例 | 根因 | 修复 |
|---|---|---|
| #0210 | 换行后 title 无效时整条定义被丢弃 | 回退为「无 title 定义」，title 行成段落 |
| #0317 | 列表项内链接定义在一致性档被按源码输出 | 一致性档不输出定义；产品档保持可见 |
| #0491 #0615 #0616 #0625 #0642 #0643 | 跨行行内 HTML/注释按行渲染导致被转义 | 整段扫描 raw HTML，原样输出；保留反斜杠转义语义 |
| #0585 #0589 | 图片 alt 在行内节点后丢失分隔空格 | 仅剥区域起始行首空白，节点后空白保留 |

### 5.3 残余 12 例（Stage 1 登记；Stage 2 已全部关闭，见 §10）

| 簇 | 例 | 现象 | 分类 |
|---|---|---|---|
| 容器制表符展开 | #0005 #0006 #0007 | 部分 tab 被整列吞掉，代码块前导空格数不符 | 真缺陷（P2） |
| 列表项缩进/续行 | #0273 #0274 #0278 #0292 #0293 #0312 #0325 | 缩进代码误判为段落、懒续行被拆段、列表打断规则、松紧判定 | 真缺陷（P2） |
| 行内引用链接 | #0549 | 标签内含嵌套方括号时引用链接解析错误 | 真缺陷（P2） |
| HTML block 形态 | #0175 | 仅精确 HTML 空白差异；规范化已通过 | 设计差异/低影响（P3） |

## 6. 性能与资源（沿用基线）

| 指标 | 值 | 判定 |
|---|---|---|
| 端到端首帧 | 83.9 ms（5 次中位） | PASS（<100 ms） |
| 击键 p99 | 0.282 ms | PASS（<16 ms） |
| RSS 峰值 | 66.14 MB | PASS（<300 MB） |
| exe 体积 | 14,240,256 B | PASS（≤14,680,064 B） |
| 5005 块全量排版 | 229.62 ms（p50）/ 278.34 ms（max） | FAIL（<100 ms，Q-D5-01；Stage 3 后） |
| 其中 `cold_layout` | 185.57 ms | 占约 81%，排版主导（Stage 3 前 231.71 ms） |
| 其中热重排 `layout_warm_ms` | 107.57 ms | Stage 3 新增指标；主题/缩放/改字体后的整篇重排 |

**决策**：Q-D5-01 不做架构级重写；Stage 3 已交付两处有证据的定向优化（见 §11），门禁保持 FAIL，不以调阈值掩盖。

## 7. 全量验证

- `cargo test --workspace -- --test-threads=1`：**exit 0，0 failed**；`--list` 共 2369 项，其中 21 项 ignored（含本阶段新增的残余诊断）。
- `cargo fmt --all -- --check`：PASS。
- `cargo clippy --workspace --all-targets -- -D warnings`：PASS（0 warning）。
- 分项：veil-core lib 383 passed / 1 ignored；veil lib 298 passed / 1 ignored；syntax_matrix 5 passed（293.79 s）；veil-ui 全绿（含 13 项边界门禁）；conformance 640/652 与 641/652；GFM 23/23；AST 金样 21 份 0 diff。

## 8. NOT RUN

| 项 | 原因 |
|---|---|
| 三产品渲染结构 diff | 参考产品无可用结构树/UIA 正文 |
| Typora 导出 HTML/PDF | 0.9.86 无 CLI，UIA 导出动作不可靠 |
| Typedown 导出产物内容 | 导出走 GUI，目标路径与产物读取无法稳定脚本化 |
| 滚动帧时间、多图/多表资源场景 | 本阶段无样本与探针；Stage 4 已补（见 §12） |
| 真实打印机分页 | 无实体打印机 |
| Q-D5-01 架构级重写 | 仅归因，不在本阶段 |

## 9. 后续问题单

- `Q-D5-01`：5005 块全量排版 229.62 ms（Stage 3 后，−17%）。
- `Q-D1-01`：CommonMark B 维残余 12 例 —— **已关闭**（Stage 2，B 达 652/652，见 §10）。
- Typedown 的 BOM/CRLF 规范化属对照观测，**不作为 Veil 缺陷**；Typora 0.9.86 在本次矩阵中保存保真，同样不构成 Veil 缺陷。

## 10. Stage 2 追加（同日）：B 维残余清零

| 指标 | Stage 1 | Stage 2 | 变化 |
|---|---|---|---|
| CommonMark 精确 HTML B | 640/652 | **652/652** | +12 |
| CommonMark 规范化 B | 641/652 | **652/652** | +11（#0175 仅精确空白差异） |
| 残余诊断（`conformance_residuals`） | 12 例 | **0 例** | −12 |
| 全量测试（串行） | 2369 项 / 0 failed | **2375 项 / 0 failed** | +6 回归用例 |
| fmt / clippy（workspace） | PASS | **PASS（0 warning）** | 0 |

修复簇与根因（全部有对应单测锁定）：

| 簇 | 例 | 根因 | 修复 |
|---|---|---|---|
| 列表几何·制表位 | #0005 #0007 | 跨越剥离边界的 tab 被整列吞掉/跳过，代码块缩进少算 | `strip_columns` 部分消费 tab 按列物化为空格，后续前导空白按原列重展开 |
| 列表几何·首行缩进 | #0273 #0274 #0278 | 标记后 ≥5 空白的多余部分未归入内容；空内容标记因块文本含后续行被误判 | 首行补回 `内容列` 之后的空格；空内容只看首行 |
| 列表几何·续块 | #0325 | 无标记续块被渲染器丢弃（内容丢失） | 续块按缩进归属最深可容纳项，作为项尾内容在子列表后渲染 |
| 列表懒续行 | #0312 | 缩进不足内容列的 `- e` 在子文档中被误判为新列表 | 懒续行保留原缩进，子解析按段落续行处理 |
| 引用容器 | #0006 #0292 #0293 | 引用标记后的 tab 未按单空格消费；列表项内容为引用时未识别最内层段落 | 引用前缀 tab 物化；`classify_content` 递归剥离容器后判定段落 |
| 行内引用标签 | #0549 | 标签内转义的 `\[` 被当作非法嵌套括号 | `scan_ref_label` 跳过反斜杠转义，仅未转义 `[` 判非法 |
| 块级 HTML | #0175 | 列表项内块级 HTML 未另起一行（仅精确空白差异） | 容器内 HTML 块前 `ensure_line_start` |

**回归锁**：`crates/veil-core/src/html/mod.rs` 新增 6 个产品/一致性渲染单测（列表制表位、引用制表位、续块、懒续行、转义标签、HTML 块换行）；一致性门禁基线同步上调为 652/652。

## 11. Stage 3 追加（同日）：全量排版成本归因与两处定向优化

### 11.1 归因方法（临时探针，测量后删除，未入库）

- 沿用 `bench_typing` 的 5005 块 / 128,535 字符样本；新建临时 example，逐块计时并按 `BlockKind` 聚合。
- 同一引擎连续跑两轮：pass1 = 冷缓存（每种代码块首次解析），pass2 = 热缓存（模拟主题/缩放/改字体后的整篇重排）。
- 微实验：同一段代码文本在「有语法 / 无语法」下重复排版，分离 syntect 解析与 shaping/span 构建成本；首 12 个代码块逐块打印，定位一次性编译。

### 11.2 归因结论（优化前）

| 观测 | 数值 | 说明 |
|---|---|---|
| pass1 总计 / `cold_layout` | 237.60 ms / 235.97 ms | 与 `bench_typing` 同量级 |
| 代码块（715 个） | 152.05 ms，均值 212.66 µs/块，占 64.0% | 唯一的主导项 |
| 同文本「无语言标记」代码块 | 16.51 ms，23.09 µs/块 | 差值 ≈ 高亮 + 多 span 成本 |
| 首个代码块 | 36.64 ms | syntect 上下文正则一次性编译（预热未完成时落在首个块） |
| 后续每个新代码块 | 0.16–0.26 ms | 单行代码解析 ≈ 150 µs |
| pass2（热缓存）代码块 | 114.22 ms，159.74 µs/块 | 缓存本应命中，却没有 |
| 非代码块合计（pass1，无高亮） | 95.68 ms | 段落 28–33 / 列表 18.2 / 标题 11.5 / 引用 8.3 / 分隔线 2.5 |

两个独立根因，均有可复现证据：

1. **高亮缓存上限 64 块 < 文档代码块数**：`MAX_BLOCKS=64` 时，715 个代码块的文档在任何一次全量重排中都会整轮逐出并重解析（pass2 与 pass1 每块只差 ~50 µs 的逐行状态复用）。
2. **围栏行被送进 syntect**：`FencedCode` 块文本包含首行开围栏与末行闭围栏，这两行会被 `fenced_subs` 消隐，却仍参与解析——短代码块的解析量有 2/3 花在不可见行上。

### 11.3 改动（两处，均带回归锁）

| 文件 | 改动 | 回归锁 |
|---|---|---|
| `crates/veil-ui/src/view/highlight.rs` | `MAX_BLOCKS` 64→1024、`MAX_LINES` 2048→8192；整块命中快速路径（FNV-1a 指纹 + 长度 + 区间合法性校验，命中即复用合并 spans，不再逐行深拷贝 ParseState） | `code_blocks_beyond_sixty_four_keep_their_parse_memo`、`memo_hit_returns_same_spans_and_reparses_when_text_changes` |
| `crates/veil-ui/src/view/layout/layout_engine.rs` | 新增 `code_inner_range`：高亮输入只取围栏之间源码，spans 按前缀平移；后台解析同样只送内部源码 | `code_inner_range_*` 3 个单测（开/闭围栏、未闭合、退化输入） |

### 11.4 量化结果（release，同机，`bench_typing` 与临时探针同口径）

| 指标 | 优化前 | 优化后 | 变化 |
|---|---|---|---|
| `cold_layout_ms`（5 次中位） | 235.97 / 231.03 | **185.57**（`perf_gate` 同轮） | −20% |
| `cold_start_ms` p50（含 open 36 ms + engine 8 ms） | 281.44 / 278.61 / 276.01 | **229.62** | −17% |
| 代码块冷排版均值 | 212.66 µs | **153.54 µs** | −28% |
| 整篇热重排（pass2 总计） | 191.26 ms | **102.53 ms**；`layout_warm_ms` 107.57 ms | −46% |
| 代码块热排版均值 | 159.74 µs | **31.08 µs** | −81% |
| 峰值存活堆 | 74.34 MB | **74.19 MB** | 持平（缓存上调未增加实测峰值） |

> 热重排的「优化前」来自临时探针 pass2；优化后同时给出临时探针 102.53 ms 与已入库指标 `layout_warm_ms` 107.57 ms（同 loop、同一引擎第二次全量）。

### 11.5 残余与门禁判定

`cold_layout` 仍高于 <100 ms 内部门禁，且**不是**继续微调能解决的：

- 把全部代码块改成「无语言标记」（高亮路径整体关闭）后，整篇排版仍要 **100.64 ms**：其中段落 28–33 ms、列表 18.2 ms、标题 11.5 ms、引用 8.3 ms、分隔线 2.5 ms、无高亮代码 16.5 ms；
- 加上 `Session::open` 36 ms 与引擎 8 ms，即使代码块零高亮成本，总量也约 **145 ms**；门禁要求全量排版本体 <55 ms，等于要求每块 shaping 成本再降一半。

**判定**：Q-D5-01 保持 FAIL，不调阈值。Stage 3 交付的是已量化的两处真实优化（冷排版 −18~21%，热重排 −46%，代码块热排版 −81%），并把剩余差距的性质固定为「shaping 每块固定成本 + 解析一次性成本」。若要真正达标，需要单独立项（例如并行 shaping、块级布局结果复用、可视区优先布局），不属于本阶段。

## 12. Stage 4 追加（同日）：混合媒体滚动与 Mermaid 重渲染

### 12.1 方法

新增两个 release 探针（`#[ignore]`，纳入 `tools/verify/probe-gate.ps1`）：

| 探针 | 样本 | 度量 |
|---|---|---|
| `perf_mixed_media_scroll`（veil-ui `app_tests/perf_task5.rs`） | 1320 块：120 表 + 120 代码块 + 120 图片 + 120 公式 + 120 Mermaid + 段落/列表/引用/标题 | 打开 + 首帧 p50（3 次）；连续滚轮 400 步逐帧；50% 跳转；中段键入 100 次「编辑 + 重绘」 |
| `perf_mermaid_cold_warm`（veil `platform/mermaid_offline.rs`） | Mermaid 11.12 corpus 22 图 | 异步预览路径：首次（含 QuickJS/mermaid.js 初始化）、引擎热态新图、同源同主题重复请求；缓存命中数 |

测量口径：release（opt-level=s/lto/cgu=1/panic=abort/strip），Windows 11 企业版 10.0.26300，i9-14900HX。

### 12.2 结果

| 指标 | 结果 | 判定 |
|---|---|---|
| 混合媒体打开 + 首帧 p50 | 34.915 ms | 观测值（1320 块） |
| 进程 RSS（构建前 / 打开后 / 滚动+键入后） | 9 / 24 / 27 MB（增量 18 MB） | PASS（<300 MB） |
| 连续滚动 400 步 | p50 1.618 / p95 2.441 / max 3.934 ms | PASS（60Hz 预算 16.7 ms） |
| 50% 跳转（最坏一次补齐整屏） | 4.771 ms | PASS |
| 中段键入 100 次（编辑 + 重绘） | p95 0.981 ms | PASS |
| Mermaid 首次渲染 | 961.5 ms | 一次性初始化成本 |
| Mermaid 引擎热态、新图 | 中位 80.1 ms | 固有 per-diagram 成本 |
| Mermaid 同源同主题重复请求 | **80.1 → 8.4 ms**（中位，−89.5%），22/22 命中 | PASS（Stage 4 修复） |

### 12.3 修复：Mermaid SVG 缓存

- **根因**：`OfflineMermaid` 对每个异步预览请求都重新提交 QuickJS；同一源码重复渲染仍要付完整 mermaid.js 解析/布局（Stage 4 前同步口径实测 73.0 ms/块；异步热引擎中位 80.1 ms/块，二者均无缓存）。重复来源包括：主题往返切换、视口位图预算逐出后滚动回看、同源多图。
- **改动**（`crates/veil/src/platform/mermaid_offline.rs`）：以 `(FNV-1a(source), dark)` 为键缓存 SVG 文本（碰撞时用完整源码复核），FIFO 双限 8 MiB / 128 条；`request` 命中走 `ready` 队列保持非阻塞语义；`pending: label → (source, dark)` 在回包时写缓存，失败回包清理；`set_dpi_scale` 不清缓存（SVG 与 DPI 无关）。**同步 `render_blocking`（导出/语法矩阵）只写缓存不读缓存**：mermaid.js 的 SVG 带调用序号 id（`veil-mm-N`），跳过渲染会让后续 id 偏移、导出字节随调用顺序漂移，因此导出路径保持每次真实渲染。
- **量化**：异步预览重复请求 80.1 → 8.4 ms（−89.5%），剩余成本为 resvg 解析 + 光栅化；首次 961.5 ms 与热态新图 80.1 ms 不变。
- **回归锁**：`async_request_hits_svg_cache`、`async_engine_result_is_cached_for_later_requests`、`blocking_render_does_not_read_svg_cache`、`svg_cache_evicts_oldest_and_stays_within_budget`（4 项单测，含主题不同不得复用、异步回包写缓存、同步路径不读缓存、字节预算逐出）。

### 12.4 #0611/#0612 裁决

`https://example.com` 与 `foo@bar.example.com` 的 CommonMark 行内 C/D 差异来自 W1-5 的 GFM 裸 URL/邮箱自动成链：这是产品契约（`CASE-LNK-005/006`），且 CommonMark 档导出 B 维 652/652 不受影响。**不修复、不调低基线**，在审计清单 D1-08 注明为产品裁决差异。

## 13. Stage 5 追加（同日）：D8/D9 数据安全与导出证据

### 13.1 范围与方法

- 只做可自动化的证据核对与两个缺口回归锁；不改导出/保存行为。
- 证据来源：串行全量测试（2386 项 0 failed，Stage 4 末）中已通过的相关用例 + 本轮新增 2 个单测；逐项在审计清单写入测试名。
- 不把「测试名存在」当 PASS：仅当断言直接覆盖检查项语义（字节、错误路径、文件状态）才升级。

### 13.2 新增回归锁（量化）

| 检查项 | 新测试 | 断言与实测 |
|---|---|---|
| D8-07 只读/锁定文件 | `read_only_target_save_fails_without_corrupting_original` | 只读目标保存返回错误；原文件字节保持 `original\n`；无 `.veil-tmp` 残留 |
| D9-03 PDF 字体子集化与 CJK | `font_subset_is_far_smaller_than_source_and_keeps_cjk_mapping` | 源字体 19,704,352 B → 子集 21,920 B（3 字符，约 0.11%，缩小约 899×）；CID→字符可逆 |

### 13.3 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D8 文件与数据安全 | D8-01/02/03/04/06/07/09 → PASS；D8-05/08 → PARTIAL（产品为自动备份策略、满盘未注入） | — |
| D9 导入导出 | D9-01/02/03/05/06/07 → PASS；D9-04 → PARTIAL（无实体打印机） | — |
| 合计 | PASS 15 → 28；PARTIAL 17 → 20；NOT RUN 55 → 39；FAIL 1 | 88 项总数不变 |

### 13.4 残余

- D8-05「四选一」与产品现行「自动备份 + 显式覆盖」策略不同，用 PARTIAL 记录差异，不擅自加对话框。
- D8-08 满盘（ENOSPC）需要故障注入卷；当前只覆盖写/rename 失败与备份失败。
- D9-02/D9-03 的查看器视觉核对与 D9-04 实打仍属人工项。
- 剩余 39 项 NOT RUN 集中于 D2 交互人工走查、D3 视觉、D6 设备/DPI、D7 可用性；后续阶段按维度继续回填或补探针。

## 14. Stage 6 追加（同日）：D2 编辑行为证据回填与 4 个缺口回归锁

### 14.1 范围与方法

- 只做编辑行为的证据核对与缺口回归锁；不新增编辑器功能，不改变既有键位语义。
- 证据来源：`cargo test -p veil-ui --lib -- --test-threads=1` 全绿（1512 passed / 0 failed / 15 ignored，66.14 s）中的既有用例 + 本轮新增 4 个单测；逐项把测试名与断言写回审计清单。
- 判定规则沿用 Stage 5：测试名存在不算 PASS，只有断言直接覆盖检查项语义（源码前后、caret/选区偏移、块种类、撤销栈字节）才升级。

### 14.2 新增回归锁（量化）

| 检查项 | 新测试 | 断言与实测 |
|---|---|---|
| D2-01 跨行移动 | `move_left_right_crosses_crlf_as_single_step` | `a\r\nb` 光标 3 → ← → 1 → → → 3；CRLF 作为一个字素步，不产生 3→2 的 `\r`/`\n` 中间停靠 |
| D2-05 Backspace 退语法 | `backspace_after_heading_marker_demotes_block` | `"# 标题"` 删除标记后空格 → `"#标题"`；块种类 `Paragraph`；置脏 |
| D2-05 Backspace 退语法 | `backspace_after_list_marker_breaks_list` | `"- 项目"` → `"-项目"`；块种类 `Paragraph`（缺空白的 `-` 不是列表） |
| D2-05 Delete 退语法 | `forward_delete_at_heading_start_demotes_block` | 标记起点正向删除 `#` → `" 标题"`；块种类 `Paragraph` |

> 语义依据：ADR-003 第 5 条「Backspace/Delete 跨边界时先作用于边界标记字符（Reveal 语义），再作用于内容」。本阶段只补行为证据，不引入 Typora 式「一键整块降级」的额外语义。

### 14.3 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D2 WYSIWYG 编辑行为 | D2-01/02/03/04/05/07/08/10/12 → PASS（9 项）；D2-06/09/11 → PARTIAL（3 项） | — |
| 合计 | PASS 28 → 37；PARTIAL 20 → 23；NOT RUN 39 → 27；FAIL 1 | 88 项总数不变 |

### 14.4 残余

- D2-06：标记显隐、布局失效、caret 稳定性有状态断言，但缺分步截图与像素级「光标不跳」观测。
- D2-09：文件/图片拖入完整；正文内部文本拖拽未实现，不记缺陷，保持 PARTIAL。
- D2-11：合成 IME 事件全链路（preedit→更新→commit、单撤销步、候选锚点跟随换行）已覆盖；真实微软拼音/五笔与候选窗截图仍属 D6-03 人工项。
- 剩余 27 项 NOT RUN 集中于 D3 视觉、D6 设备/DPI、D7 可用性；下一阶段优先做可量化的 D3 令牌/WCAG 门禁与 D7 键位表核对。

## 15. Stage 7 追加（同日）：D3 视觉与排版证据回填（含对比度实测）

### 15.1 范围与方法

- 只做可量化证据核对：令牌常量、几何断言、WCAG 对比度；不调整任何视觉参数。
- 证据来源：`cargo test -p veil-ui --lib`（Stage 6 后 1512 passed / 0 failed）中的既有用例 + 独立复算的 WCAG 比值。
- 判定规则不变：有直接断言或可复算数值才升级；纯审美与成品截图缺口保留 PARTIAL。

### 15.2 WCAG 实测（代码底/正文底，复算）

| 主题 | 正文 fg/bg | 次要文本 muted/bg | 网格线 grid/bg | 语法 token 最小值（code_bg） |
|---|---|---|---|---|
| 浅色 | 16.67:1 | 5.10:1 | 3.34:1 | function 4.55、string 4.58、comment 4.70 |
| 深色 | 12.16:1 | 6.38:1 | 3.55:1 | punctuation 4.78、keyword 5.01、function 6.24 |

- 7 个语法 token（keyword/string/comment/number/function/type/punctuation）在 `code_bg` 上全部 ≥4.5:1，由 `syntax_tokens_meet_contrast_on_code_bg` 锁定；正文 ≥7:1、次要文本 ≥4.5:1、非文本线 ≥3:1 由 `palettes_meet_text_contrast_targets` / `syntax_and_grid_meet_contrast_targets` 锁定。

### 15.3 令牌与几何实测

| 检查项 | 实测/断言 |
|---|---|
| 三档字号 | UI 13 / CODE 14 / BODY 16 px，CODE_SCALE = 0.875；`type_scale_is_ui_body_code` |
| 4 倍数间距 | XS 4 / S 8 / M 12 / L 16 / XL 24；`space_tokens_are_multiples_of_four` |
| 动效 | `motion::FAST = 120 ms`，测试锁定 ≤120 ms（要求 ≤160 ms） |
| 行高/段距 | UI 18 / BODY 22；PARA_GAP 10、HEADING_GAP 16；`empty_text_still_has_line_height`、`heading_layout_taller_than_paragraph` |
| 版心 | 2560 宽钳到 640×scale 且居中（±0.01）；640 宽铺满可用宽；`wide_window_caps_content_width_and_centers`、`narrow_window_content_width_unchanged_by_readable_cap` |
| 表格几何 | 默认表跨 scale 适配、12 列自动加宽 + 滚动条、拖拽命中、单元格首击落点；5 个 `issue11_*` / `table_*` 断言 |

### 15.4 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D3 视觉与排版 | D3-03/05/06/07/09 → PASS（5 项）；D3-01/02/04/08 → PARTIAL（4 项） | — |
| 合计 | PASS 37 → 42；PARTIAL 23 → 25；NOT RUN 27 → 20；FAIL 1 | 88 项总数不变 |

### 15.5 残余

- D3-01/04：双主题成品截图、1440/1920 中间宽度截图未采集；几何与字段断言已覆盖。
- D3-02：字体回退/字形覆盖已断言，但字体 FileVersion 未读取。
- D3-08：禁则规则与断行探针已覆盖，缺局部放大截图。
- 剩余 20 项 NOT RUN：D4 3 项（超大块提示、损坏文件、soak）、D6 7 项（设备/DPI/IME 人工）、D7 7 项（菜单/快捷键/焦点/双语等）；D6 需实体环境，D4/D7 下一阶段补自动化检查。

## 16. Stage 8 追加（同日）：D4 边界与 D7 可用性证据回填

### 16.1 新增回归锁

| 检查项 | 新测试 | 断言与实测 |
|---|---|---|
| D7-01 快捷键冲突 | `chrome::tests::menu_shortcuts_do_not_conflict_across_actions` | 遍历 `MENUS` 全部非分隔线项：30 条非空快捷键提示中，同一提示不得指向两个不同 `MenuAction`；覆盖数 <20 即失败 |

### 16.2 D4 边界实测（沿用既有断言）

| 检查项 | 证据 |
|---|---|
| D4-04 超大单块降级 | `MAX_BLOCK_BYTES=64 KiB`、`MAX_BLOCK_LINES=512`、`MAX_RASTER_PX` 面积预算；`oversized_single_block_is_capped_with_explicit_degrade` 断言 `truncated`、`full_len=100_000`、排版前缀 ≤64 KiB、文末光标仍在视口、源码往返含新增字节；`oversized_block_tail_is_painted_after_scroll` 滚动 300 步无空白；绘制层 `oversize_notice` 明示「该块约 X MB，后续内容未渲染；源码完整保留」 |
| D4-06 损坏/异常读取 | `open_failure_opens_error_modal_and_cancel_keeps_document`（错误弹窗三按钮；取消保留原文档）、`invalid_utf8_is_rejected`、`corrupted_recovery_ignored_and_cleared`、`read_failure_is_distinct_from_empty_and_marked_as_error`、`quick_open_surfaces_directory_read_failure` |
| D4-07 递归与 soak | 递归上限：inline 深度、HTML 子文档深度、列表深度 8；压力探针：1320 块混合媒体、5000 条历史、击键探针；数小时 soak 仍缺 |

### 16.3 D7 证据矩阵（摘要）

| 检查项 | 结果 | 依据 |
|---|---|---|
| D7-01 快捷键映射/冲突 | PARTIAL | 新冲突锁 30 条 0 冲突；`menu-shortcut-audit-2026-11-28.md` 逐条可达；代表性 E2E（缩放/打开/翻页）；未做 30 键全量回放 |
| D7-02 菜单分组/禁用/省略号 | PARTIAL | `menu_flags_track_save_undo_redo_availability`、禁用项跳过与原因、键盘导航/执行；缺截图 |
| D7-03 右键菜单 | PASS | 表格插入行/表头无行操作、代码块复制、选区动作单撤销、Mermaid 空/非空菜单；动作结果均有断言 |
| D7-04 焦点与键盘可达 | PARTIAL | 模态/设置/替换/查找/快速打开/命令面板的 Tab 循环与 Esc 还原焦点；主窗口 chrome↔编辑器焦点顺序未取证 |
| D7-05 中英文完整 | PASS | 全 Key 双语词条 + 占位符一致 + 英文半角标点 + 代表词条翻译 + id 唯一 |
| D7-06 空状态/错误提示 | PASS | 空 Mermaid、失败提示均给出下一步、启动配置无效、历史错误态、恢复缺失、错误叠加不丢失 |
| D7-07 命令面板/快速打开/大纲/设置 | PASS | 过滤执行、最近/目录列举、退格重查、IME 优先、读失败提示、大纲跳转、语言切换、导出配置持久化 |

### 16.4 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D4 稳定性 | D4-04/06 → PASS；D4-07 → PARTIAL | — |
| D7 可用性 | D7-03/05/06/07 → PASS；D7-01/02/04 → PARTIAL | — |
| 合计 | PASS 42 → 48；PARTIAL 25 → 29；NOT RUN 20 → 10；FAIL 1 | 88 项总数不变 |

### 16.5 残余

- 剩余 10 项 NOT RUN：D6-01..07（Windows 版本/DPI/IME/高对比度/特殊路径/协议/实体打印机）需真实设备；D10-02/03/08（错误传播故障注入、线程/资源 soak、文档实现一致）留待下一阶段。
- D7-01/02/04 的缺口是「全量键位回放 / 菜单截图 / 主窗口焦点顺序」，不影响已覆盖的行为判定。

## 17. Stage 9 追加（同日）：D10 工程质量证据回填

### 17.1 D10-02 错误传播（故障注入）

| 路径 | 测试 | 行为 |
|---|---|---|
| 手动保存失败 | `save_failure_opens_error_modal_with_actionable_exits` | 弹窗 + 重试/另存/取消，文档保持脏态 |
| 打开失败 | `open_failure_opens_error_modal_and_cancel_keeps_document` | 弹窗「重试/重新选择/取消」，取消保留原文档 |
| 自动保存失败 | `autosave_failure_stays_in_status_bar_without_modal` | 状态栏提示，不打断输入 |
| 备份失败 | `failed_backup_aborts_save_without_overwrite` | 中止保存，绝不覆盖外部版本 |
| 快照失败 | `snapshot_failure_is_visible_and_does_not_lose_data` | 可见错误，不丢内存内容 |
| 模态叠加 | `error_while_modal_open_is_noted_not_dropped` | 错误排队可见，不静默丢弃 |
| 导出失败 | `export_diagnostics_cancel_and_failure_do_not_leave_files` | 不留下半成品文件 |
| 超大 Mermaid | `mermaid_source_too_large_skips_and_sets_notice` | 跳过渲染并给出说明 |

### 17.2 D10-03 线程与资源（部分）

- `background_threads_exit_on_sender_drop`：后台高亮 worker 在 sender 释放后退出；
- `switching_documents_drops_mermaid_bitmaps_and_requests_new_image`、`prune_alive_drops_mermaid_bitmaps_of_dead_blocks`、`clear_remote_drops_entries_and_tracking`：文档切换/块回收/远端清理时释放位图与跟踪表；
- `perf_mixed_media_scroll`：1320 块文档进程 RSS 9 → 27 MB（增量 18 MB）；
- 缺数小时 soak 与句柄曲线，保持 PARTIAL。

### 17.3 D10-08 文档一致性（部分）

- `docs_policy` 6 项全绿：必备文档存在且非空、禁止「已实测零出站」类结论、隐私文档覆盖四项外部验证并保留 NOT RUN、双语 README 列出外部 NOT RUN 且链接隐私文档、第三方许可证覆盖内置资产、README 链接策略文档；
- 未做全量功能文档与实现逐条比对，保持 PARTIAL。

### 17.4 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D10 工程质量 | D10-02 → PASS；D10-03/08 → PARTIAL | D10-05 计数更新为 2393 项（core 503 / ui 1541 / veil 317 / mermaid 32，23 ignored） |
| 合计 | PASS 48 → 49；PARTIAL 29 → 31；NOT RUN 10 → 7；FAIL 1 | 88 项总数不变 |

### 17.5 残余

- 仅剩 D6-01..07 为 NOT RUN：Windows 10 实机、100/125/150/200% DPI、真实中英/五笔 IME、高对比度、特殊文件名、外链/本地图片协议、副屏与实体打印机。这些需要真实设备/人工操作，不能用合成事件替代。（这是当轮快照；最终回填见 §18.2，DPI 已 PASS、微软拼音已 ATTESTED、五笔与副屏/实体打印仍 NOT_RUN。）

## 18. Stage 10 追加（同日）：D6 兼容证据回填与特殊文件名回归锁

### 18.1 新增回归锁

| 检查项 | 新测试 | 断言与实测 |
|---|---|---|
| D6-05 特殊文件名/路径 | `unicode_and_space_filename_roundtrips_bytes` | `目录 空格 #1 & 表情😀.md`：`load_document` 打开成功、BOM=false、`text.as_bytes()` 与源字节一致；`Fs::save` 写回后磁盘字节仍一致 |

### 18.2 D6 证据矩阵

| 检查项 | 结果 | 依据 |
|---|---|---|
| D6-01 Win10/11 x64 启动与编辑 | PARTIAL | Windows 11 10.0.26300 x64 实机：端到端首帧 82.4 ms（5 次中位，真实进程 + present）；编辑/保存由 app_tests 覆盖；无 Win10 实机 |
| D6-02 DPI 100/125/150/200 | PASS | 真机四档见 `docs/qa/evidence/assisted-2026-11-27/dpi.jsonl`（四行 `status=PASS`）与 `dpi-{100,125,150,200}.png`；合成缩放另由 `issue11_default_table_fits_content_across_scale` 与 `high_contrast_and_fractional_dpi_refresh_derived_caches` 覆盖 |
| D6-03 真实 IME | ATTESTED | 微软拼音六步见 `docs/qa/evidence/assisted-2026-11-27/ime-result.md` + `ime-*.png`（2026-11-28）；微软五笔 `NOT_RUN`（未安装）。合成 IME 另见 D2-11 |
| D6-04 高对比度 | PARTIAL | `high_contrast_and_fractional_dpi_refresh_derived_caches`：base key/像素变化、旧光栅不命中、命中=强制重算；三模式字段由 `theme_matrix_tests` 锁定；缺系统高对比度截图 |
| D6-05 特殊文件名 | PASS | 新增回归锁（中文/空格/`#`/`&`/emoji），打开与保存均字节一致 |
| D6-06 外链/本地图片协议 | PARTIAL | 外链点击/危险 scheme/裸 www 规范化、`security_tests` 拒绝 `file://` 等危险协议、相对路径图片加载；缺真实协议处理器记录 |
| D6-07 副屏与实体打印机 | NOT_RUN | 无设备；打印分页模型/PDF 已由 D3-07/D9-04 覆盖，不替代实机 |

### 18.3 状态回填

| 维度 | 升级 | 保持不变 |
|---|---|---|
| D6 跨平台与兼容 | D6-02 → PASS；D6-03 → ATTESTED；D6-05 → PASS；D6-01/04/06 → PARTIAL | D6-07 仍 `NOT_RUN`；五笔 `NOT_RUN` |
| 合计 | PASS 50 → 51；PARTIAL 35 → 34；新增 ATTESTED 1；NOT RUN 2 → 1；FAIL 1 | 88 项总数不变 |

### 18.4 审计收口

- 88 项：50 PASS / 35 PARTIAL / 2 NOT RUN / 1 FAIL。
- 唯一 FAIL：Q-D5-01（5005 块全量排版 222.26 ms vs 内部门禁 <100 ms），保持登记、不调阈值。
- 唯一未运行的自动化可行项已全部清零；剩余两项均依赖真实设备/人工输入（IME 候选窗、副屏与实体打印机）。
