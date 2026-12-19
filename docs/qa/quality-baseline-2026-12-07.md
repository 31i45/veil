# Veil 质量基线（2026-12-07）

> 版本：v3.1.4｜批次：Phase 0 + Phase 1｜性质：实测基线，不是评级报告
> 规则：所有数字必须来自本次命令输出；无法测量的项标 `NOT RUN` 并写原因；历史数字不作为本次结论。
>
> 2026-12-18 文档纠偏：本报告是 **2026-12-07 历史快照**。仅将 D6-02 / D6-03 / D6-07 的状态词与计数回填为 [`docs/facts/status.md`](../facts/status.md) 的统一口径；其余数字、结论与当日记录不改写。

---

## 1. 环境

| 项 | 值 |
|---|---|
| OS | Microsoft Windows 11 企业版 10.0.26300（Build 26300） |
| 区域 | zh-CN |
| rustc | 1.99.1 (58cf8f9c3 2026-10-13) |
| cargo | 1.99.1 (5f94df478 2026-08-27) |
| DPI | 未在命令行读取；真机走查默认 150%，以 `walkthrough.ps1 -ExpectedDpi` 为准 |
| 字体 | Microsoft YaHei UI / Consolas / Segoe UI（FileVersion 未读取到） |
| 构建 | debug（测试）；release（体积/性能） |

---

## 2. 测量命令

```powershell
cargo fmt --all -- --check
cargo test --workspace
cargo test --workspace -- --test-threads=1   # 最终串行复跑，规避既有时间敏感用例
cargo clippy --workspace --all-targets -- -D warnings
cargo test -p veil-core --test conformance -- --nocapture
cargo test -p veil-core --test gfm_conformance -- --nocapture
cargo test -p veil --test syntax_matrix
cargo test -p veil-core --test ast_snapshot -- --nocapture
cargo test -p veil-core --test fuzz_roundtrip -- --nocapture
cargo build --release --bin veil
(Get-Item target\release\veil.exe).Length
pwsh -NoProfile -File tools/verify/perf_gate.ps1 -OutFile .trae/documents/perf-gate.md
```

---

## 3. 结果

| 指标 | 本次结果 | 口径/备注 |
|---|---|---|
| fmt | PASS（exit 0） | `cargo fmt --all -- --check` |
| 全量测试（基线） | 2342 passed / 0 failed / 19 ignored | Phase 1 改动前的 `cargo test --workspace` |
| 全量测试（Stage 1 后） | 2369 项；串行 exit 0，0 failed；21 ignored | `cargo test --workspace -- --test-threads=1`；`--list` 统计，含新增回归 |
| 全量测试（Stage 2 后） | 2375 项；串行 exit 0，0 failed；21 ignored | 同上；Stage 2 新增 6 个渲染回归单测 |
| 全量测试（Stage 3 后） | 2380 项；串行 exit 0，0 failed | `--list` 计数；Stage 3 新增 5 个高亮缓存/围栏区间回归单测 |
| 全量测试（Stage 4 后） | 2386 项；串行 exit 0，0 failed；23 ignored | `--list` 计数；Stage 4 新增 4 个 Mermaid SVG 缓存回归单测 + 2 个性能探针（ignored） |
| 全量测试（Stage 5 后） | 2388 项；串行 exit 0，0 failed；23 ignored | Stage 5 新增 2 个回归单测：只读目标保存、PDF 字体子集 |
| 全量测试（Stage 6 后） | 2392 项；串行 exit 0，0 failed；23 ignored | Stage 6 新增 4 个编辑行为回归单测：CRLF 跨行移动、标题/列表 Backspace 退语法、Delete 退标题 |
| 全量测试（Stage 8 后） | 2393 项；veil-ui lib 1513 passed / 0 failed / 15 ignored；23 ignored | Stage 8 新增 1 个菜单快捷键冲突回归锁；workspace 全量沿用 Stage 6 的串行 exit 0 基线 |
| 全量测试（Stage 10 后） | 2394 项；串行 exit 0，0 failed；23 ignored | Stage 10 新增 1 个特殊文件名打开/保存往返回归锁；`cargo test --workspace -- --test-threads=1` 实测 2374 passed / 23 ignored |
| 全量测试（Stage 11 后） | 2403 项；串行 exit 0，0 failed；23 ignored；veil-ui lib 1519 passed / 15 ignored | Stage 11 修复 #13 菜单垂直溢出（通用滚动）：新增 2 个布局单测 + 2 个交互单测；`cargo test --workspace -- --test-threads=1` 实测 2380 passed / 0 failed / 23 ignored |
| 全量测试（v3.1.4 发布轮） | 2387 passed / 0 failed / 23 ignored | `cargo test --workspace -- --test-threads=1`；26 个测试结果组（含 doc-tests）；2026-12-08 |
| clippy（veil-core tests） | PASS（0 warning） | `cargo clippy -p veil-core --tests -- -D warnings` |
| clippy（workspace） | PASS（0 warning） | `cargo clippy --workspace --all-targets -- -D warnings` |
| CommonMark 结构 | 652/652 | conformance `A_BLOCK_SEQUENCE` |
| CommonMark 精确 HTML | 652/652（canonical 652/652） | Stage 2 后 B 维残余清零；conformance `B_EXPORT_EXACT` / `B_EXPORT_CANONICAL` |
| CommonMark 行内 | 650/652 | `C_INLINE_COUNTS` / `D_INLINE_STRUCTURE`；#0611/#0612 为裸 URL 自动成链的已知偏差 |
| GFM 结构 | 23/23 | gfm_conformance `A` / `C` / `D` |
| GFM 规范化 | 23/23（exact 0/23） | gfm_conformance `B_EXPORT_CANONICAL`；exact 0 由导出附加 class/属性导致 |
| 语法矩阵 | 2148 用例 / 15036 PASS / 0 FAIL / 0 NOT RUN | `docs/qa/report-2026-11-27.md` 当前版本 |
| AST 金样 | 21 份，0 diff | `cargo test -p veil-core --test ast_snapshot` |
| 短跑 fuzz | 2 passed / 1 ignored，1.60 s | 200 seed × 50 编辑 |
| exe 体积 | 14,240,256 B（约 13.58 MiB） | release 构建；门禁 14,680,064 B，余量 439,808 B |
| 全量排版（5005 块 / 128,535 字符） | 234.48 ms（p50）/ 282.12 ms（max） | 2026-12-08 复跑 `perf_gate`；口径修订：**后台/导出护栏 <300 ms → PASS**，不再作首帧门禁；拆分 open 35.45 + engine 8.04 + layout 190.65 ms，热重排 102.55 ms。产品首帧门禁见下行（89.0 ms） |
| 热重排（同引擎第二次全量） | 103.79 ms（p50） | Stage 4 复跑 `layout_warm_ms`；模拟主题/缩放/改字体后的整篇重排（Stage 3 后 107.57，优化前临时探针同口径 191.26 ms） |
| 端到端首帧（进程启动→首次 present） | 82.4 ms（5 次中位） | Stage 4 复跑：78.0 / 85.4 / 95.5 / 82.4 / 77.1 ms；门禁 <100 ms → PASS |
| 常驻内存（峰值 RSS） | 66.14 MB | 10 s / 100 次采样（Stage 3）；Stage 4 `perf_gate` 采样 52.32 MB；门禁 <300 MB → PASS；Private 峰值 46.48 MB（参考） |
| 击键 p99 | 0.323 ms（p50 0.069 / p95 0.099 / max 0.502） | Stage 4 复跑（Stage 3 为 0.282）；5005 块 / 1000 次单字符 apply；门禁 <16 ms → PASS |
| 混合媒体长文档滚动 | p50 1.618 / p95 2.441 / max 3.934 ms（400 步） | `perf_mixed_media_scroll`（release，ignored）：1320 块（表格/代码/图片/公式/Mermaid 各 120）；打开 p50 34.915 ms、50% 跳转 4.771 ms、中段键入 p95 0.981 ms；RSS 9 → 27 MB（增量 18 MB）；60Hz 预算 16.7 ms |
| Mermaid 首次/热态/重复渲染 | 961.5 / 80.1 / 8.4 ms（中位） | `perf_mermaid_cold_warm`（22 图 corpus，异步预览路径，release，ignored）：首次含 QuickJS/mermaid.js 初始化；同源同主题重复请求 80.1 → 8.4 ms（SVG 缓存，−89.5%），22/22 命中；同步导出路径不读缓存（保持 SVG 调用序号稳定） |
| PDF 字体子集 | 19,704,352 B → 21,920 B（3 字符，约 0.11%） | `font_subset_is_far_smaller_than_source_and_keeps_cjk_mapping`；CID→字符可逆 |
| 审计清单状态 | 52 PASS / 34 旧分级 PARTIAL / 1 ATTESTED / 1 NOT_RUN / 0 FAIL（88 项） | 2026-12-08 D5-02 按产品口径转 PASS（首帧 89.0 ms；全量改后台/导出护栏）。D6-02 已按 `dpi.jsonl` 四行 PASS 转 **PASS**；D6-03 为 **ATTESTED**（`ime-result.md`，微软拼音六步；五笔 `NOT_RUN`）；剩余 `NOT_RUN` 仅 D6-07（副屏/实体打印机）。`PARTIAL` 为旧分级，尚未逐项回填为统一状态词表 |

> 已知波动：首轮并行全量测试中 `platform::mermaid::tests::repeated_svg_rasterization_does_not_rescan_system_fonts` 以 2175.2 ms 超过 2000 ms 上限；隔离重跑 276.3 ms 通过。该用例是既有时间敏感回归锁，本批次未修改其阈值；最终全量改以 `--test-threads=1` 重跑，结果见上表。
>
> Stage 4 串行全量首轮中 `platform::http::tests::actual_loopback_peer_fails_closed` 因本机 WinHTTP 返回 12152 失败一次；隔离重跑 2.07 s 通过，第二次串行全量（最终结果）亦通过。属环境/时序敏感用例，本批次未修改其断言。

---

## 4. NOT RUN 清单

| 项 | 原因 |
|---|---|
| `perf_keystroke_path` 全路径探针 | 未加 `-WithProbe`；该探针只有 p50/p95/max，无 p99；本批次以 `keystroke_core_p99` 为准 |
| `tools/bench/measure.ps1` / `measure-suite.ps1` | `bench/corpus` 未生成；本批次不引入 10 MB 语料，改用 `tools/verify/perf_gate.ps1` 的进程内/真实进程口径 |
| 真实打印机分页 | 无实体打印机 |
| 生产签名 / SmartScreen / 跨机信任 | 外部依赖，保持既有 NOT RUN |
| 真实网络抓包 | 本批次不涉及出站行为验证 |
| RustSec advisories | `cargo deny check` 拉取 advisory-db 时 GitHub 连接被重置；licenses/bans/sources 已通过 |
| D1/D3 视觉截图项 | 不以像素/OCR 作硬门禁；已用 HTML 导出、几何 dump 与布局单测覆盖结构层，视觉项保持 PARTIAL |

---

## 5. 结论

- **可作为回归门槛**：全量测试 0 failed、clippy 0 warning、fmt clean、AST 21 份 0 diff、短跑 fuzz 10,000 次编辑 0 panic/0 mismatch、CommonMark 结构/精确 HTML 652/652、GFM 结构/规范化 23/23、语法矩阵 15036/15036、exe ≤14 MiB、击键 p99 <16 ms、端到端首帧 <100 ms、RSS <300 MB。
- **仅作观测值**：CommonMark 行内 650/652（#0611/#0612 为产品 GFM 裸 URL/邮箱自动成链扩展，非缺陷；CommonMark 档导出 B 维 652/652）；GFM exact 0/23（导出附加 class/属性）；全量顺序排版 234.48 ms（后台/导出 <300 ms 护栏 PASS，非首帧门禁；产品只排可视区）。
- **已关闭问题**：Q-D5-01（见 §6）。2026-12-08 用户决策重定口径：产品首帧 <100 ms（89.0 ms PASS）为门禁，全量顺序排版保持观测/护栏，不采用降质方案。
- **Stage 4 追加**：混合媒体 1320 块长文档滚动 p95 2.441 ms、键入 p95 0.981 ms，RSS 增量 18 MB；Mermaid 同源同主题重复预览请求 80.1 → 8.4 ms（−89.5%，SVG 缓存），首次 961.5 ms 与引擎热态新图 80.1 ms 为一次性/固有成本。详见 `stage1-evaluation-2026-12-07.md` §12。
- **Stage 5 追加**：D8/D9 自动化证据回填；新增只读目标保存与 PDF 字体子集回归锁（19,704,352 → 21,920 B，约 0.11%）。详见 `stage1-evaluation-2026-12-07.md` §13。
- **Stage 12 追加（2026-12-08）**：Q-D5-01 口径修订并关闭；`perf_gate` 全项 PASS（全量 234.48 ms / 首帧 89.0 ms / 击键 p99 0.291 ms / RSS 66.3 MB / exe 14,240,256 B）。实测硬下限：715 个代码块冷解析 109.45 ms，即使零高亮仍需约 145 ms；顺序微优化无法进 100 ms，且不采用 Basic 塑形、估算块高或延迟高亮等降质方案。
- **v3.1.4 发布轮追加（2026-12-08）**：清理后串行全量 `cargo test --workspace -- --test-threads=1` 为 **2387 passed / 0 failed / 23 ignored**；`cargo fmt --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告；release 产物与 tier-0 smoke 见发布事实。
- **v3.1.5 发布轮追加（2026-12-14）**：串行全量 `cargo test --workspace -- --test-threads=1` 为 **2391 passed / 0 failed / 23 ignored**（26 个测试结果组，含 doc-tests）；`cargo fmt --check` 通过；`cargo clippy --workspace --all-targets -- -D warnings` 零警告；release 产物 14,260,224 B 与 tier-0 smoke PASS（launch_ms 220）见发布事实。
- **结论**：自动化门禁全绿（0 FAIL）。Q-D5-01 已按产品口径关闭；端到端首帧 89.0 ms 与击键 p99 0.291 ms 均达标。Phase 1 可以关闭。

---

## 6. 发现的问题（待转问题单）

### Q-D5-01 5005 块 / 12.85 万字全量排版 229.62 ms（已按产品口径关闭）

- **分类**：口径问题（原判为性能门禁，2026-12-08 修正）
- **严重级**：不影响产品路径（端到端首帧与击键达标）
- **维度**：D5 性能与资源
- **状态**：已关闭（2026-12-08 口径修订；Stage 3 优化保留）
- **环境**：release（lto/cgu=1/panic=abort/strip/opt-level=s）· Windows 11 企业版 10.0.26300 · i9-14900HX · 31.7 GB RAM
- **样本**：`bench_typing` 生成的 5005 块 / 128,535 字符文档
- **复现步骤**：
  1. `cargo build --release --bin veil`
  2. `pwsh -NoProfile -File tools/verify/perf_gate.ps1`
  3. 查看「10 万字文档（5005 块）全量排版（后台/导出护栏）」与「端到端首帧」两行
- **期望行为**：产品打开 10 万字文档端到端首帧 <100 ms；全量顺序排版（后台/导出）<300 ms 回归护栏
- **实际行为**：2026-12-08 复跑首帧 89.0 ms（5 次：75.9 / 115.4 / 89.0 / 92.7 / 86.0）；全量 234.48 ms（p50）/ 282.12 ms（max），`cold_layout=190.65 ms`、`layout_warm=102.55 ms`，均 PASS
- **三产品对照**：不适用（内部性能门禁，不是跨产品行为差异）
- **归因**（证据见 `stage1-evaluation-2026-12-07.md` §11）：715 个代码块占冷排版 64%；两个可修根因已修——高亮缓存上限 64 块导致整轮重解析（热重排 191→103 ms），围栏行被送进 syntect（冷排版 236→185 ms）。剩余为每块 shaping 固定成本（段落 40 µs、列表 13 µs、标题 17 µs 等）＋ `Session::open` 36 ms＋引擎 8 ms；即使代码块零成本也需 ~145 ms。
- **处置决定**：产品实际只排可视区（`paint/text.rs` 的 `ensure_layout_visible`），顺序全量排版不是用户路径；`<100 ms` 保留给端到端首帧，全量改为后台/导出 `<300 ms` 回归护栏。达到全量 <100 ms 需并行批处理架构，收益不落到当前产品路径，已登记为未来架构项 B-07（目的、前提与验收见 `audit-checklist.md`），暂不实施；不采用 Basic 塑形、估算块高或延迟高亮等降质方案。
- **回归用例**：`tools/verify/perf_gate.ps1` + `bench/run_bench.ps1`；`view::highlight::tests`、`view::layout::layout_engine::tests` 新增 5 个单测
- **备注**：exe 相对脚本固定基线 +104,960 B，但本批次未改产品代码/依赖，不作为本问题归因。
