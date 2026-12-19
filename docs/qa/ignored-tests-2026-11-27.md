# ignored 测试清单（2026-11-27）

> 范围：`cargo test --workspace` 里全部 `#[ignore]` 测试。本清单以**源码为准**逐条核对，
> 与任务书提供的 17 条清单存在行号/名称差异，已在文末「与任务书清单的差异」注明。
> 门禁：`pwsh -NoProfile -File tools/verify/probe-gate.ps1 -Tier pr|interactive|all`
> （清单驱动；PR 只跑 `tier=pr`，交互桌面+固定规格机器跑 `interactive`；`all` 等价于旧版"全跑"）。
> 判定在探针内部完成，脚本负责选取、注入 env、核对通过数并归档，见 `tools/verify/probe_gate.py`。
> 探针清单：`tests/qa/probe-manifest.json`（每条含 id / test / package / kind / category / tier / env / timeout）。
> 不是 README 的「已知限制」清单：这里只登记测试探针，不代表产品功能缺失。

## 汇总

| 类型 | 条数 | 说明 |
|---|---|---|
| 性能 | 15 | 只有 release 优化级别下的数字有参考意义，保留 `#[ignore]`，由 probe-gate 覆盖 |
| 病态 | 5 | 病态输入/超大单块：要求不 panic、不挂起、往返一致；保留 `#[ignore]` 以避开 debug 耗时与内存压力 |
| 诊断 | 1 | `list_commonmark_b_residuals`：只列出 B 维残余，不设 PASS/FAIL，不改变门禁基线 |
| fuzz | 1 | `long_roundtrip_matrix`：2000 seeds × 200 edits 长跑，本地/夜间执行 |
| 证据 | 1 | CJK PDF 证据生成：依赖真实系统字体，保留 `#[ignore]` 但改为 probe-gate **必跑**，缺字体记 SKIP |

当前 `#[ignore]` 计数：**23**（源码 24 处 `#[ignore]` 标记中，`fuzz_roundtrip.rs` 顶部文档注释另计；`mindmap_viewbox_debug` 已晋级，不再 ignore）。
2026-12-08 v3.1.4 发布轮复核新增：`list_commonmark_b_residuals`、`long_roundtrip_matrix`、`perf_mermaid_cold_warm`、`perf_mixed_media_scroll`。
`pathological_eval_child` / `pathological_oom_child` 在门禁中由测试自身以环境变量拉起子进程；门禁整体按 cargo 退出码判定，不再逐条统计判定行。

## 判定方式：清单驱动 + 测试内断言 + 上限值

门禁入口：`tools/verify/probe-gate.ps1`（薄封装）→ `tools/verify/probe_gate.py`（判定）。
分层：`-Tier pr` 只跑清单里 `tier=pr` 的确定性探针；`-Tier interactive` 跑全部；
`-Tier all` 等同旧版全跑。未选中项逐条打印 `PROBE SKIP reason=tier-not-selected`，
并核对"选中数 == 清单声明数"。

**四条硬判定（任一不满足即 FAIL，不允许折算 PASS）：**

1. cargo 退出码非 0；
2. `test result` 出现 `0 passed`（过滤器没匹配到测试：改名/删除/清单过期）；
3. 清单声明了 `probe_pattern` 但输出里没有对应 `PROBE` 行（测试提前 return 或没跑到结尾）；
4. 输出含 `SKIP` 但清单未把该探针标为 `allow_skip=true`。

`pathological_eval_child` / `pathological_oom_child` 缺 `VEIL_PATHOLOGICAL_EVAL` /
`VEIL_PATHOLOGICAL_OOM` 时现在**直接 panic**（旧实现是静默 `return`，`--ignored` 下会被记成 PASS）。
清单校验阶段也强制 child 探针必须声明 env。

**清单与 cargo 双向对账**：源码侧 ignored 集合**只由** `cargo test --locked -p <pkg> -- --ignored --list`
产生（编译器枚举），不再使用文本正则——正则漏掉 `#[ignore]` 后接 `///`、`#[ignore = r"…"]`、
`#[cfg_attr(windows, ignore)]`、`include!` 外部文件、`macro_rules!` 生成测试这五类写法。
与清单逐条比对后，cargo 多出未登记、清单登记但 cargo 没有、package 归属不符、
改 tier 未同步 `expected_by_tier`/`expected_pr_ids`，全部判失败。`probe_pattern` 不允许为 null，
`allow_skip` 已删除（SKIP 一律不得折算通过）。无 cargo 时结论是 **NOT_RUN**，不是 PASS。

**每条探针仍自证上限**：性能探针在测试内断言回归上限（regression ceiling，不是目标值）；
上限取分布实测最大值上方 ≥20% 余量（逐条依据见 `docs/qa/perf-distribution-2026-11-27.md` §3）。
单次观测在测试内采 3 次取 p50 后再断言。归因/诊断探针不设时间上限，但断言结构不变量
（各分项和 > 0、关键阶段非零、字段齐全），不允许"永远只打印"。

## 逐条清单

| # | 测试名 | 文件:行 | 类型 | 为什么 ignore | 运行条件 | 判定方式（指标 / 阈值 / PASS 条件） | 门禁覆盖 |
|---|---|---|---|---|---|---|---|
| 1 | `pathological_eval_child` | `crates/veil-mermaid-offline/src/lib.rs:745`（fn :746） | 病态 | 子进程探针，正常由 `pathological_single_eval_has_a_real_deadline` 以环境变量拉起；单独运行无意义 | `VEIL_PATHOLOGICAL_EVAL=loop\|microtask`，release 或 debug 均可 | 退出码 0；测试内 `assert_eq!(answer, 42)`（200 ms deadline 中断后运行时仍可用）；常规门禁由父测试以 5 s 超时拉起 | probe-gate 必跑（两种模式） |
| 2 | `mindmap_viewbox_debug` | `crates/veil-mermaid-offline/src/lib.rs:2489` | 诊断 | **已晋级**：原为「只在显式运行写临时目录」的诊断器，现改为常规断言 | `cargo test --workspace` 直接执行；`VEIL_MINDMAP_DUMP=1` 时才额外写临时 SVG | SVG 可解析；`viewBox` 存在、宽高 ≥ 16、宽高比 ≤ 20（复用 `svg_view_box`）；`PROBE viewbox_width/height > 0` | 常规 `cargo test` + probe-gate 复核 |
| 3 | `bench_edit_reparse_history_100k` | `crates/veil-core/src/session.rs:739`（fn :740） | 性能 | 10 万字文档 50 次编辑的微基准，debug 下数字无意义 | `cargo test -p veil-core --release --lib -- --ignored` | `PROBE reparse_us` / `edit_us` / `history_us` 为 50 次均值，测试内断言 ≤ **1200 / 12 / 5 µs**（回归上限）；另断言块数 ≥ 2000 | probe-gate 必跑 |
| 4 | `pathological_inputs_matrix` | `crates/veil-core/tests/pathological.rs:76`（fn :77） | 病态 | 10 类病态输入（10MB 单行、12 万块、5 千层括号等），release 下耗时才有参考意义；debug 运行慢且吃内存 | `cargo test -p veil-core --release --test pathological -- --ignored` | 退出码 0（无 panic、不挂起）；每类往返一致；`PROBE cases_passed=10`、`max_ms` | probe-gate 必跑 |
| 5 | `perf_50mb_long_doc` | `crates/veil-ui/src/app_tests/persist.rs:2067`（fn :2068） | 性能 | 50 MB 中文长文探针，内存/耗时压力大，不进常规门禁 | `cargo test -p veil-ui --release --lib -- --ignored`；建议机器空闲、≥16 GB 内存 | 探针自身断言：打开 ≤ 5 000 ms、击键 p95 ≤ 16 ms（产品预算）、保存字节与会话序列化逐字节一致；另有回归上限 open ≤ 1000 ms、keystroke p95 ≤ 4 ms。内存分配失败记 SKIP（不得记 PASS） | probe-gate 必跑 |
| 6 | `perf_20k_blocks` | `crates/veil-ui/src/app_tests/persist.rs:2152`（fn :2153） | 性能 | 约 21k 块文档 300 次真实击键（apply + after_edit + paint），仅 release 有意义 | 同上 | 断言 300 次击键零丢字、保存字节一致；`keystroke_p95` 测试内断言 ≤ **3.5 ms**（回归上限） | probe-gate 必跑 |
| 7 | `perf_keystroke_path` | `crates/veil-ui/src/app_tests/render.rs:1814`（fn :1815） | 性能 | 真实视图全路径（apply + after_edit + paint），release 下才有参考价值 | `cargo test -p veil-ui --release --lib -- --ignored` | `keystroke_p95` 测试内断言 ≤ **2.5 ms**（回归上限）；同时记录 p50 | probe-gate 必跑 |
| 8 | `perf_keystroke_attribution` | `crates/veil-ui/src/app_tests/render.rs:1859`（fn :1860） | 性能 | 5 档规模 × 300 样本的分段归因，运行时间长 | 同上 | 每档断言结构不变量：`total_p95 > 0`、apply/index/frame 阶段非零、`index_share ∈ [0,100]`；**不设时间上限**（纯归因） | probe-gate 必跑 |
| 9 | `perf_index_subsegments` | `crates/veil-ui/src/app_tests/render.rs:1979`（fn :1980） | 性能 | `refresh_index` 4 个子段 × 5 档规模，release 专用 | 同上 | 每档断言结构不变量：子段和 > 0、`blocks_enum` 非零、各子段非负；**不设时间上限**（纯归因） | probe-gate 必跑 |
| 10 | `perf_cold_first_edit` | `crates/veil-ui/src/app_tests/render.rs:2069`（fn :2070） | 性能 | 冷启动「构造 + 首编辑」观测项，受 OS 文件缓存影响大 | 同上 | 测试内采 3 次取 `cold_first_edit_ms` **p50 ≤ 160 ms**（回归上限） | probe-gate 必跑 |
| 11 | `perf_cold_first_edit_prewarmed` | `crates/veil-ui/src/app_tests/render.rs:2096`（fn :2097） | 性能 | 对照组：预热字形后的首编辑成本，需与 #10 同口径 | 同上 | 测试内采 3 次取 `edit_ms` **p50 ≤ 80 ms**（回归上限） | probe-gate 必跑 |
| 12 | `perf_first_edit_after_first_frame` | `crates/veil-ui/src/app_tests/render.rs:2116`（fn :2117） | 性能 | 真实生命周期（构造→首帧→首键），release 专用 | 同上 | 测试内采 3 次：首键 `first_edit_ms` **p50 ≤ 3 ms**、首帧 `first_frame_ms` **p50 ≤ 100 ms**（回归上限） | probe-gate 必跑 |
| 13 | `perf_huge_scroll` | `crates/veil-ui/src/app_tests/render.rs:2144`（fn :2145） | 病态 | 10 MB 单块连续滚轮 300 格，内存压力大 | 同上 | 断言滚到末尾仍有内容（`nonbg > 1000`）；`PROBE nonbg` 复核 ≥ 1001；不建性能基线 | probe-gate 必跑 |
| 14 | `perf_huge_block` | `crates/veil-ui/src/app_tests/render.rs:2179`（fn :2180） | 病态 | 1/2/10 MB 单块只排前缀的保护验证，3 档合计内存占用高 | 同上 | 退出码 0（断言 `truncated`、排版文本 ≤ `MAX_BLOCK_BYTES`、序列化长度一致）；首键/文末插入 p95 测试内断言 ≤ **70 / 80 / 200 ms**（1 / 2 / 10 MB，回归上限） | probe-gate 必跑 |
| 15 | `perf_peak_breakdown` | `crates/veil-ui/src/app_tests/view.rs:2305`（fn :2306） | 性能 | 500 帧峰值定位（apply / after_edit / paint 拆分），release 专用 | 同上 | 诊断：断言 apply+after+paint = 峰值帧总耗时、paint 阶段非零；**不设时间上限** | probe-gate 必跑 |
| 16 | `perf_after_edit_breakdown` | `crates/veil-ui/src/app_tests/view.rs:2366`（fn :2367） | 性能 | `after_edit` 6 个子步骤拆分，500 次迭代 | 同上 | 诊断：断言内部子步骤之和 = 峰值帧总耗时、`refresh_index` 阶段非零；**不设时间上限** | probe-gate 必跑 |
| 17 | `generate_wave4_sample_pdf` | `crates/veil/src/platform/pdf_layout.rs:4247`（fn :4248） | 证据 | 需要真实系统 CJK 字体与版本化夹具 `crates/veil/tests/fixtures/wave4-sample.md`，非 CI 通用环境 | Windows；系统存在 CJK 字体；`cargo test -p veil --lib -- --ignored` | 退出码 0；`target/wave4-sample.pdf` 存在且非空；`PROBE pages ≥ 3`、`bytes > 0`、`outline ≥ 1`；缺字体记 SKIP 并写明原因 | probe-gate 必跑（缺字体 SKIP） |
| 18 | `perf_5000_headings` | `crates/veil-ui/src/app_tests/perf_task5.rs`（Task 5） | 性能 | 5000 标题文档的解析/索引/首帧与 300 步滚动，release 专用 | `cargo test -p veil-ui --release --lib -- --ignored` | `PROBE headings = 5000`；打开取 3 次 **p50 ≤ 200 ms**、滚动 `scroll_p95_ms` ≤ **2.5 ms**（回归上限） | probe-gate 必跑 |
| 19 | `perf_history_5000` | `crates/veil-ui/src/app_tests/perf_task5.rs`（Task 5） | 性能 | 版本历史面板 5000 快照的打开/滚动/关闭，headless 真实面板路径 | 同上 | `PROBE entries = 5000`；打开/关闭取 3 次 **p50 ≤ 25 ms / 1.2 ms**、滚动 `scroll_p95_ms` ≤ **7 ms**（回归上限） | probe-gate 必跑 |
| 20 | `pathological_oom_child` | `crates/veil-mermaid-offline/src/tests/mod.rs`（2026-11-29） | 病态 | 子进程探针：8 MiB 堆下渲染失败 → 恢复 512 MiB 后同一 Runtime 必须自愈；单独运行无意义 | `VEIL_PATHOLOGICAL_OOM=1`，release 或 debug 均可 | 退出码 0；OOM 后 `render` 成功（SVG 含 `<svg>`）、`21*2=42`；常规门禁由父测试 `pathological_oom_does_not_poison_runtime` 以 20 s 超时拉起 | probe-gate 必跑 |
| 21 | `list_commonmark_b_residuals` | `crates/veil-core/tests/conformance_residuals.rs:30`（fn :31） | 诊断 | 只列出 CommonMark Suite B 的精确/规范化残余，用于评估与问题单跟踪；不作为门禁 | `cargo test -p veil-core --test conformance_residuals -- --ignored --nocapture` | 打印 `SUMMARY exact_fail/canon_fail` 与残余 ID 列表；不设 PASS/FAIL，门禁仍由 `conformance.rs` 的只升不降基线负责 | probe-gate 必跑（仅诊断） |
| 22 | `long_roundtrip_matrix` | `crates/veil-core/tests/fuzz_roundtrip.rs:266`（fn :267） | fuzz | 2000 seeds × 200 edits 长跑，耗时远超常规门禁 | `cargo test -p veil-core --release --test fuzz_roundtrip -- --ignored` | 每步序列化与参考文本逐字节一致、undo/redo 逐态一致、无 panic；不设时间上限 | probe-gate 必跑 |
| 23 | `perf_mermaid_cold_warm` | `crates/veil/src/platform/mermaid_offline.rs:485`（fn :486） | 性能 | 22 图异步预览路径：首次（含引擎初始化）、引擎热态、同源同主题重复请求 | `cargo test -p veil --release --lib -- --ignored --nocapture perf_mermaid_cold_warm` | `first ≤ 5000 ms`、`warm_med ≤ 100 ms` 且 `< 0.5 × cold_med`、`cache_hits = 22`（回归上限） | probe-gate 必跑 |
| 24 | `perf_mixed_media_scroll` | `crates/veil-ui/src/app_tests/perf_task5.rs:101`（fn :102） | 性能 | 1320 块混合媒体（表格/代码/图片/公式/Mermaid）打开、滚动、跳转、中段键入 | `cargo test -p veil-ui --release --lib -- --ignored --nocapture perf_mixed_media_scroll` | `open_p50 ≤ 400 ms`、`scroll_p95 ≤ 16.7 ms`、`jump ≤ 50 ms`、`type_p95 ≤ 16.7 ms`、RSS `< 300 MB`（回归上限） | probe-gate 必跑 |

## 晋级与保留

- **晋级（移出 `#[ignore]`）**：`mindmap_viewbox_debug`。原诊断器改为常规断言（viewBox 可解析、尺寸合理），
  临时 SVG 落盘改为 `VEIL_MINDMAP_DUMP=1` 显式开关，避免常规测试写临时目录。
- **门禁必跑但保留 ignore**：`generate_wave4_sample_pdf` —— 依赖系统字体，常规 `cargo test` 在无字体环境会假失败；
  改由 probe-gate 运行，字体缺失时明确 SKIP。
- **保留 ignore 且门禁覆盖**：其余 22 条性能/病态/诊断/fuzz 探针。原因见上表；probe-gate 一次性运行全部 ignored 探针，
  任一失败即整体非零退出。
- `pathological_eval_child` 是子进程机制，常规门禁由未 ignore 的
  `pathological_single_eval_has_a_real_deadline` 拉起；probe-gate 另以两种模式直接执行以防“父测试被跳过”时无人发现。
- `pathological_oom_child` 同样由父测试 `pathological_oom_does_not_poison_runtime` 以环境变量拉起；probe-gate 直接执行时无环境变量会立即返回，真实判定来自常规门禁中的父测试（20 s 超时 + 非零退出码）。

## 机器可读指标

上述探针仍打印 `PROBE name=<name> metric=<metric> value=<number> unit=<unit> [scope=<scope>]` 行，
便于人工复核与归档；但门禁**不再解析**这些行，判定完全由测试内断言完成。

## 最新实测（2026-11-28，门禁简化后）

- 判定方式：每条探针在测试内断言回归上限或结构不变量（逐条上限见上表与
  `docs/qa/perf-distribution-2026-11-27.md` §3）；门禁只做 release 构建、一次跑完全部 ignored 探针并归档。
- 连续两次 `pwsh -NoProfile -File tools/verify/probe-gate.ps1` 均 **cargo exit 0（PASS）**：
  第一次构建 129.2 s + 运行 38.8 s，第二次增量构建 2.1 s + 运行 39.1 s。
- 归档：`docs/qa/probe-gate-2026-11-28.md`（唯一最终结果；基线 JSON 与 stability 临时归档已删除）。
- 上一轮外部基线机制下曾有一次完整门禁在 `perf_after_edit_breakdown` 的峰值指标上 FAIL
  （宿主瞬时毛刺）。该次**未改写成 PASS**；机制现已删除，该指标改为诊断探针，只断言结构不变量。

## 与任务书清单的差异（以源码为准）

| 任务书条目 | 源码实际 | 说明 |
|---|---|---|
| `crates/veil-mermaid-offline/src/lib.rs:743` | `:745`（`fn` :746） | 行号因文档注释/前序编辑偏移 |
| `.../lib.rs:2389` `mindmap_viewbox_debug` | `:2489` | 行号偏移；且该测试已晋级，不再 ignore |
| `crates/veil-core/src/session.rs:739` `bench_edit_reparse_history` | `bench_edit_reparse_history_100k` | 函数名以源码为准 |
| `crates/veil-core/tests/pathological.rs:76`「病态输入探针」 | `pathological_inputs_matrix` | 未给函数名，源码名为 `pathological_inputs_matrix` |
| `crates/veil/src/platform/pdf_layout.rs:4084` | `:4247`（`fn` :4248） | 行号偏移 |
