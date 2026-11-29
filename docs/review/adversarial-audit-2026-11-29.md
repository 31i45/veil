# Veil 对抗审计台账（2026-11-29）

> 对应 spec：`.trae/specs/harden-veil-via-adversarial-audit/`。
> 性质：多组专家并行审计 + 交叉对抗复核。每条结论必须有可复现证据；
> 未处理项不得留白，必须落到 `CLOSED` / `ACCEPTED` / `REJECTED` 之一。
> 本文件随各审计组提交增量更新，最终由收口 Task 合并为完整台账。

## 0. 基线（审计开始时冻结）

| 项 | 值 |
|---|---|
| HEAD | `60623a4 docs: close UI split spec and refresh baselines` |
| 版本 | 3.1.1（不改） |
| veil 测试 | 288 passed / 1 ignored |
| veil-core 测试 | 377 passed / 1 ignored |
| veil-ui 测试 | 1483 passed / 14 ignored |
| veil-mermaid-offline 测试 | 29 passed / 1 ignored |
| boundary_guard | 13 passed |
| CommonMark / GFM | A 652/652、B 精确 630、规范化 631、C/D 650；GFM A/C/D 23、规范化 23（上一轮实测，本轮回归复核） |
| README / 版本 / NOT RUN | 中英 README 未改；NOT RUN 清单未改 |
| probe-gate | **FAIL**：`platform::pdf_layout::tests::layout::generate_wave4_sample_pdf` 读取 `.trae/specs/wave4-pdf-fidelity/evidence/sample.md` 失败（`Os { code: 3, kind: NotFound }`），cargo 退出 101；其余 17 条 ignored 探针因 cargo 中止未执行。归档：`docs/qa/probe-gate-2026-11-29.md`。**未改写为 PASS**。 |

> **基线后复跑（2026-11-29 08:25，G5-01 修复后）**：`generate_wave4_sample_pdf` 已通过（`pages=4 outline=8 images=3 bytes=327498`），被阻塞的 17 条 ignored 探针恢复执行并通过；probe-gate 仍 exit 101，唯一失败为性能探针 `app_tests::render::perf_huge_block`（2MB 首键 p95 85.4ms > 80ms，发生于并行审计构建负载下），移交 G3 在空闲环境复跑与处置。归档：`docs/qa/probe-gate-2026-11-29.md`、`target/audit/g5.md`。
>
> **G3 空闲环境复跑（2026-11-29，G4 提交后）**：`perf_huge_block` 与完整 probe-gate 均通过——1MB edit_p95 46.7ms / 2MB 56.1ms（预算 80ms）/ 10MB 162.1ms（预算 200ms），probe-gate **PASS**（exit 0，18 条 ignored 探针全过）。确认 wave-1 的失败为并行构建负载抖动，非产品缺陷（G3-09/G3-10 判 REJECTED）。

### 0.1 风险站点库存（产品源码；排除 `tests/`、`app_tests/`、`tests.rs`、`*_tests.rs`）

统计口径：按正则计数（`unwrap()`、`expect(`、`unsafe {`、`&ident[..]` 字符串字节切片）。

| 指标 | 数量 |
|---|---:|
| 产品源码文件（含风险点） | 104 |
| `unwrap()` | 503 |
| `expect(` | 206 |
| `unsafe {` | 107 |
| 字符串字节切片 | 302 |

高密度文件（前 10，完整清单见 `target/audit/inventory.txt`，由 Task 1 生成）：

| 文件 | unwrap | expect | unsafe | slice |
|---|---:|---:|---:|---:|
| `crates/veil-ui/src/editor/caret.rs` | 110 | 2 | 0 | 0 |
| `crates/veil-ui/src/editor/apply.rs` | 89 | 12 | 0 | 5 |
| `crates/veil/src/platform/http.rs` | 22 | 3 | 17 | 11 |
| `crates/veil/src/platform/print.rs` | 11 | 0 | 39 | 0 |
| `crates/veil/src/platform/mod.rs` | 41 | 1 | 0 | 0 |
| `crates/veil-core/src/session.rs` | 34 | 3 | 0 | 2 |
| `crates/veil/src/platform/ipc.rs` | 15 | 3 | 12 | 6 |
| `crates/veil-ui/src/view/table_strategy/mod.rs` | 24 | 10 | 0 | 1 |
| `crates/veil/src/lib.rs` | 21 | 12 | 0 | 2 |
| `crates/veil/src/platform/pdf/mod.rs` | 7 | 25 | 0 | 1 |

## 1. 审计口径

- **严重度**：P0 数据丢失/崩溃/可利用安全面/静默错误输出；P1 用户可见错误/跨表面不一致/突破性能预算；
  P2 边缘缺陷或证据缺口（修复或书面接受）；P3 文档/登记/卫生。
- **证据类型**：回归测试、可复现命令输出、二进制/字节对比、日志或截图。
- **关闭状态**：`CLOSED`（测试名 + 提交）、`ACCEPTED`（理由 + 可观察重开判据）、`REJECTED`（证据不足说明）。
- **修复纪律**：禁止新增 allowlist/特例、放宽或删除门禁、修改既有断言/金样/基线、`unwrap_or_default` 静默兜底、
  字符串错误回潮、改 NOT RUN、改版本号、push/Release。

## 2. 覆盖矩阵

| 输入/输出面 | 归属组 | 证据类型 |
|---|---|---|
| Markdown 文件（CommonMark/GFM、嵌入子文档、IR） | G1 | 一致性门禁 + 差分 + 回归测试 |
| HTML 净化 / 实体 / 脚注 / 表格 | G1 | 单测 + 字节断言 |
| 光标/选区/IME/撤销/表格编辑/查找替换 | G2 | 状态机单测 + 交互回归 |
| 菜单/命令面板/设置/自动保存/恢复/外部修改/IPC | G2 | 单测 + 状态断言 |
| 缓存失效 / 长文档 / 超大块 / 历史面板 | G3 | 性能探针 + 一致性属性测试 |
| 图片解码 / 远程图片 / QuickJS 资源上限 | G3 | 上限断言 + 中断测试 |
| 本地/远程图片、配置 TOML、callouts JSON、恢复文件、IPC 帧 | G4 | 恶意/损坏输入回归 |
| 文件路径（相对资产迁移、只读、符号链接） | G4 | 路径用例 |
| HTML/PDF/打印产物、字体、主题对比度、DPI | G5 | 字节级断言 + 视觉契约测试 |
| 剪贴板 | G2（状态）/ G4（内容安全） | 端口替身 + scheme 净化 |

各组至少 6 个具名审计面，见对应 Task 的执行记录。

## 3. 发现台账

> ID 规则：`G<组>-<两位序号>`。状态列只允许 `CLOSED` / `ACCEPTED` / `REJECTED` / `OPEN`（收口时必须清零 OPEN）。

| ID | 组 | 严重度 | 标题 | 最小复现 | 实际/期望 | 根因 | 修复与回归测试 | 状态 |
|---|---|---|---|---|---|---|---|---|
| G1-01 | G1 | P2 | Markdown 图片危险 scheme 写入核心输出（可达性证伪） | `render_body(product)` 渲染 `![x](javascript:alert(1))` | 实际：核心输出含 `src="javascript:..."`；期望：最终产物不得含危险 scheme | 核心渲染器未做 scheme 判定；但产品唯一消费者是导出层，`localize_images` 已剥离，屏幕不消费该 HTML | 不改核心（会破坏既有导出金样 `CASE-IMG-006`/`CASE-SEC-004`）；重开判据：出现第二个 `render_body(product)` 消费者 | REJECTED（不可达） |
| G1-02 | G1 | P1 | 引用式定义行尾孤立反斜杠使 dest 区间越界、链接丢失 | `Session::open("[a][a]\n\n[a]: x\\")` | 实际：url `Range{13,16}` 超出文档长 15，渲染降级为纯文本；期望：`<a href="x%5C">a</a>` | `refs.rs` 裸 dest 扫描 `\` 时 `k += 2` 越过末尾 | 孤反斜杠按字面处理；测试 `g1_ref_def_trailing_backslash_keeps_url_within_document` | CLOSED |
| G1-03 | G1 | P0 | 深嵌套引用/列表渲染栈溢出，进程中止 | 2000 层 `> ` 或以 `  ` 递进的 800 层列表 → `render_body(product)` | 实际：`STATUS_STACK_OVERFLOW`（0xc00000fd）进程中止；期望：不崩溃且内容保留 | 嵌入子文档与列表树递归无深度上限 | `MAX_NESTING_DEPTH=64`：超限子文档转义进 `<pre>`、列表不再加深；测试 `g1_deep_blockquote_does_not_overflow`、`g1_deep_list_does_not_overflow` | CLOSED |
| G1-04 | G1 | P2 | 一致性档把 `> [!NOTE]` 渲染成 Callout，偏离 CommonMark 语义 | `render_body(commonmark)` | 实际：`<div class="callout...>`；期望：纯 blockquote 且保留 `[!NOTE]` | 分发与 `render_quote` 未受 `enrich()` 约束 | 一致性档走引用块且不消隐标记；测试 `g1_conformance_tier_renders_admonition_as_blockquote` | CLOSED |
| G1-05 | G1 | P2 | 缩进的 `---`/`+++` 被误判为 FrontMatter，吞掉文档结构 | `Session::open("  ---\ntitle: x\n  ---\n")` | 实际：首块 `FrontMatter`；期望：分隔线/缩进代码 | `frontmatter_open` 对首行 `trim_start()` | 要求围栏在第 0 列；测试 `g1_indented_frontmatter_fence_is_not_frontmatter` | CLOSED |
| G1-06 | G1 | P2 | `>` 后紧跟 tab 的缩进口径与 CommonMark 不一致 | `render_body(commonmark)` 渲染 `"> \tfoo\n"` | 实际：被当作缩进代码；期望：普通段落（pulldown 口径） | 剥离子文档时 tab 未按列展开 | 未修复：彻底修复需解析+渲染两处列感知且回归 652 基线风险高；重开判据：一致性语料新增该用例 | ACCEPTED |
| G1-07 | G1 | P3 | 行内 HTML `<img>` 的 `data:` 位图与块级净化口径不一致 | `<img src="data:image/png;base64,...">` | 实际：被丢弃为 alt-only；期望：与 `sanitize_block_html` 一致 | 行内 `parse_open_tag` 未复用 `is_data_image` | 登记不修；重开判据：产品决定支持行内 data 位图 | ACCEPTED |
| G2-01 | G2 | P2 | `preprocess_line_breaks` 在 debug 下 usize 下溢 panic | 表格单元格文本 `中<br>文` | 实际：`1 - delta as usize` 下溢；期望：正常替换 | 用减法表达跳过长度的写法错误 | 改为按 pattern 长度推进；测试 `line_break_replacement_skip_length_does_not_underflow` | CLOSED |
| G2-02 | G2 | P2 | `<br>` 四个大小写/闭合变体分轮扫描时丢弃更早命中 | `<BR/>x\n`（表格内） | 实际：`<BR/>` 未换行；期望：所有变体按文档顺序替换 | 用「上一轮末命中」当重叠守卫 | 全量收集→排序→去重叠；测试 `mixed_line_break_variants_are_all_converted_in_document_order` | CLOSED |
| G2-03 | G2 | P2 | CRLF 文档空行被缩进，留下尾随空格 | CRLF 文档全选缩进 | 实际：空行变成 `\r` + 两空格；期望：空行不缩进 | 只剥 `\n`，未剥 `\r` | 行尾同时剥 `\r`；测试 `indent_skips_blank_lines_in_crlf_document` | CLOSED |
| G2-04 | G2 | P1 | CRLF 文档行尾粘贴图片多出空行并混入 LF | 光标在 `abc\r\ndef` 的 `abc` 后粘贴图片 | 实际：图片后多一空行且混入 LF；期望：图片独占一行并沿用 CRLF | 行尾判定只认 `\n`，插入换行恒为 `\n` | 识别 `\r\n` 且插入沿用 `line_ending()`；测试 `paste_image_at_crlf_line_end_keeps_single_line_break`、`paste_image_mid_crlf_line_uses_crlf_breaks` | CLOSED |
| G5-01 | G5 | P1 | probe-gate 在干净工作区不可运行：证据生成测试依赖被 `.gitignore` 排除的 `.trae/specs/wave4-pdf-fidelity/evidence/sample.md` | `pwsh -NoProfile -File tools/verify/probe-gate.ps1` | 实际：panic（NotFound），exit 101；期望：门禁可运行并给出确定结论 | 测试夹具放在不可版本化的路径；缺失时 panic 而非 SKIP | 版本化夹具 `crates/veil/tests/fixtures/wave4-sample.md`（`include_str!`）；测试 `generate_wave4_sample_pdf` 实跑 pages=4/bytes=327498 | CLOSED |
| G5-02 | G5 | P2 | 跨页引用/提示块装饰用整块高度绘制：首/中页缺竖条、提示块丢浅底 | 30 段正文后接跨页 `> ` / `> [!NOTE]` | 实际：第 1 页缺竖条、提示块无浅底；期望：每页各画本页范围内装饰 | `Ctx::quote()` 只用整块高度且只向当前页追加 | 新增 `page_last_y`，按页裁剪装饰；测试 `spanning_quote_and_callout_decorations_are_page_clipped` | CLOSED |
| G5-03 | G5 | P1 | 单个超长代码行换行后整组越出页面，PDF 静默丢内容 | 代码块含 9000 字符单行 | 实际：底色 `h=1546` 越出 841pt 页高，约一半代码不可见；期望：按视觉行分页、零丢失 | 单个源码行的全部视觉行被当作一个原子组，只 `ensure` 一次 | 组高 > 一页时按剩余高度分块绘制；测试 `overlong_single_code_line_paginates_inside_content_area` | CLOSED |
| G5-04 | G5 | P2 | `parse_hex_color` 非 ASCII 切片可 panic（当前不可达） | `parse_hex_color("#中文字")` | 实际：`&hex[0..2]` 可能非字符边界；期望：安全解析 | 解析器假定上游只给 ASCII `RRGGBB` | 可达性核查：仅 3 处 `include_bytes!` 捆绑 tmTheme 调用；重开判据：新增用户 tmTheme/色值入口 | ACCEPTED |
| G5-05 | G5 | P3 | 导出图片预算存在 TOCTOU（元数据与读取非原子） | 需在 `metadata()` 与 `read()` 间并发追加文件 | 实际：推理可能下溢/回绕；期望：按实读字节校验 | 先按 `meta.len()` 校验再读取 | 无可确定性复现，按规则 REJECTED；重开判据：构造稳定并发用例 | REJECTED（证据不足） |
| G4-01 | G4 | P1 | 剪贴板 HTML 深层嵌套导致进程栈溢出 | `html_to_markdown("<div>"×200000 + "x" + "</div>"×200000)` | 实际：`STATUS_STACK_OVERFLOW (0xC00000FD)` 进程终止；期望：有界且保留正文 | `parse` 语法树无深度上限，`render_blocks`/`render_inline` 与 `Node` 析构均为递归 | `MAX_NESTING=512`，超限起始标签丢弃并同步跳过配对结束标签；测试 `g4_clipboard_deep_nesting_is_bounded`、`g4_clipboard_unicode_no_panic` | CLOSED |
| G4-02 | G4 | P2 | 导出本地图片可经绝对/UNC 路径绕过 `base_dir`（UNC 触发 SMB 网络 I/O） | Markdown `![x](\\server\share\a.png)` 或 `![x](/etc/a.png)` 后执行 HTML 导出 | 实际：`base_dir.join()` 被整体替换并 `fs::metadata` 访问 UNC 目标；期望：只读 `base_dir` 内相对资产 | `decide_image_src` 未校验路径是否为相对路径 | 新增 `relative_asset_path()`，`has_root()` 一律 `Unavailable`（`../assets` 既有语义保留）；测试 `g4_relative_asset_path_rejects_rooted_and_unc` | CLOSED |
| G4-03 | G4 | P3 | 书签非空但页面为空时 `page_refs.len() - 1` 下溢 panic | `write_outline(&mut pdf, &items, &[], &mut next_ref)` | 实际：整数下溢 panic；期望：直接返回 `None` | 只判了 `outline.is_empty()`，未判 `page_refs` | `page_refs.is_empty()` 早退；测试 `g4_outline_without_pages_returns_none_without_panic` | CLOSED |
| G4-04 | G4 | P3 | 核心渲染器输出危险 `<img src>` scheme（G1-01 复核） | `![x](javascript:alert(1))` 走 `render_fragment` | 实际：核心 IR 保留原文；期望：最终产物不含危险 scheme | 核心只做语义渲染，安全处置在产品导出层 `localize_images` | 未改代码（改会破坏金样）；`g4_dangerous_scheme_is_rendered_as_inert_text` + 既有 export 测试；重开判据同 G1-01 | REJECTED（不可达） |
| G4-05 | G4 | P3 | `parse_hex_color` 非 ASCII 字节切片（G5-04 复核） | `parse_hex_color("中文abcdef")` | 实际：理论可 panic；期望：安全解析 | `hex.len()>=6` 不保证字符边界 | 未改代码：`from_tmtheme_bytes` 为 `pub(crate)`，仅 3 处 `include_bytes!` 捆绑 tmTheme 可达；重开判据：新增用户 tmTheme/色值入口 | ACCEPTED |
| G4-06 | G4 | P3 | 相对资产 `..` 可读取 `base_dir` 之外文件 | `![x](../assets/a.png)` | 实际：读取并内嵌上级目录图片；期望：与产品既有语义一致 | 产品显式支持 `../assets` 相对资产 | 保留；依据 `docs/qa/syntax-matrix.md:1667` 与 `syntax_matrix.rs:1236` 夹具；重开判据：导出改为处理不可信文档 | ACCEPTED |
| G4-07 | G4 | P3 | G3 独占文件的 unsafe 注释/不变量缺口（未发现契约违约） | `platform/http.rs` 17 块仅 3 条 SAFETY、`wic.rs` 3 块 0 条、`perf.rs` 1 块 0 条；`paint_table.rs:456`、`view/layout/block.rs:570` | 实际：未发现违约，但存在文档缺口；期望：每块 unsafe 有 SAFETY 说明 | 并行分工约束（G3 独占） | 未改；**移交 G3 复核并补注释** | ACCEPTED（移交） |
| G4-08 | G4 | P3 | 配置文件/恢复文件无大小上限 | 放入超大 `config.toml` / recovery 文件 | 实际：整文件读入内存，可能高内存；期望：无 panic、无越界 | 上层按文件整体读取 | 未改（需产品内存预算决策）；重开判据：出现 OOM 报告或引入流式读取 | ACCEPTED |
| G4-09 | G4 | P3 | 打印位图缓冲长度依赖 `Frame` 内部不变量 | `draw_image` 使用 `w*h*4` 的 `bits` | 实际：契约成立（`Frame` 由渲染器生成）；期望：不越界 | 内部不变量 | 未改；`print.rs` SAFETY 注释已说明 | ACCEPTED |
| G3-01 | G3 | P1 | 长代码块后台高亮回填后布局永久命中旧颜色 | 220 行 rust 围栏块，等后台回填后比较 `layouts[id].highlight_epoch` 与 `engine.highlight_epoch` | 实际：0 ≠ 1，旧布局永久命中；期望：回填后按新代次重排 | `BaseKey` 未纳入 `highlight_epoch` | `BaseKey.highlight_epoch` 纳入键；测试 `background_highlight_backfill_invalidates_code_layout` | CLOSED |
| G3-02 | G3 | P1 | 单张超缓存上限图片被自身逐出；表格单元格取值 `unwrap` 直接 panic | 缓存限 1 MiB，表格单元格图 700×600（1.68 MiB），`ensure_tables()` | 实际：`paint_table.rs:457 Option::unwrap on None`，UI 线程 panic；期望：保留本次插入项并降级 alt | 逐出策略把刚插入条目也纳入；插入后按 key 取值未防缺省 | `evict_images_if_needed(keep)` 保留本次插入项；`paint_table.rs`/`paint/text.rs` 改用 `Cache::image()` 缺省降级；测试 `oversized_single_image_is_retained_after_insert`、`oversized_table_cell_image_is_cached_and_not_redecoded` | CLOSED |
| G3-03 | G3 | P1 | 每次 Mermaid 光栅化都重扫系统字体（≈135 ms/次，UI 线程） | 连续 30 次 `svg_to_bitmap` | 实际：4070 ms/30 次；期望：字体库进程内只扫描一次 | `svg_to_bitmap` 每次 `load_system_fonts()` | `OnceLock<Arc<fontdb::Database>>` 共享，30 次 202.9 ms；测试 `repeated_svg_rasterization_does_not_rescan_system_fonts`（上限 2000 ms） | CLOSED |
| G3-04 | G3 | P1 | 切换文档后 Mermaid 位图按 `BlockId` 串档：B 文档显示 A 的图且不再请求 | A/B 各一个 mermaid 块，A 出图后打开 B（`stale_hit=true requested_new=false id=BlockId(1)`） | 实际：命中旧位图并跳过请求；期望：按会话隔离 | `mermaid_imgs` 键只有 `BlockId`；`open_path_now`/`new_draft_now`/外部重载/历史预览未清 Mermaid 会话态 | 新增 `App::clear_mermaid_session()`（位图/失败记忆/去重/在途），在打开/新建/外部重载/历史预览进出时调用；测试 `switching_documents_drops_mermaid_bitmaps_and_requests_new_image` | CLOSED |
| G3-05 | G3 | P2 | Mermaid 自动预览对全文档（含离屏）投递请求，位图缓存无聚合字节上限 | 200 个 mermaid 块 → 199 次 request | 实际：全量投递；单张位图有 4096×4096 钳制，但总量无上限 | `trigger_mermaid_auto` 遍历全部块；`mermaid_imgs` 无 LRU/字节预算 | 未改（改动涉及视口驱动与 LRU 策略，超出 P2 根因范围）；重开判据：出现「多 Mermaid 大文档」内存增长报告或 OOM | ACCEPTED |
| G3-06 | G3 | P2 | 远程图片慢速滴流无总时限 | 每 9 s 返回 1 字节的理论服务器 | 实际：每阶段 10 s 超时、累计 ≤20 MiB、后台线程不阻塞 UI；期望：可选总时限 | 仅按操作设超时 | 不改（内存有界、UI 不阻塞）；重开判据：抓图迁到 UI 线程或观察到内存累积 | ACCEPTED |
| G3-07 | G3 | P2 | 屏幕图片单图解码上界 100 MP（400 MB RGBA）偏大 | 构造接近 100 MP 的压缩图 | 实际：分配前校验，超限拒绝，但有界上界偏大 | 历史 `MAX_PIXELS` 取值 | 不改；重开判据：内存预算收紧或出现 OOM 报告 | ACCEPTED |
| G3-08 | G3 | P2 | QuickJS OOM 后运行时复用性未验证 | 需构造 JS 巨量分配（Mermaid 源码无法稳定表达） | 未测；deadline 中断后复用已验证（`loop`/`microtask` 后仍可渲染） | 无对应探针 | 登记；重开判据：OOM 后下一次渲染失败/panic | ACCEPTED |
| G3-09 | G3 | P3 | `perf_20k_blocks` 首轮 3.500 ms 恰等预算被判失败 | 冷启动首跑 | 实际：复跑 2.833/3.173/2.849 ms，probe-gate 2.849 ms | 冷页/构建抖动 | 非缺陷，不改预算 | REJECTED（环境抖动） |
| G3-10 | G3 | P3 | `actual_loopback_peer_fails_closed` 全量首轮单次失败（WinHTTP 12152） | 全量首轮 | 实际：复跑 2/2 通过（2.06 s、2.09 s）；该用例仅验证本机回环对端校验 | 本地测试服务器时序抖动 | 非缺陷，不改测试/阈值 | REJECTED（环境抖动） |

> 说明：G1-01 曾实现「核心层省略危险 src」并新增回归测试，但导致既有导出金样 `CASE-IMG-006`/`CASE-SEC-004` 失配；按「不得修改既有金样/基线」铁律回退并改判 REJECTED。`syntax_matrix` 复跑 5/5 通过。
>
> 各组明细（审计面执行记录、先失败输出、验证计数）见 `target/audit/g1.md`、`g2.md`、`g3.md`、`g4.md`、`g5.md`；Task 8 收口时并入本台账附录。

## 4. 对抗复核记录

> 规则：每条 `CLOSED`/`ACCEPTED` 至少一次异组复核；必须记录「重跑证伪 / 修复充分性 / 反例注入」的实际尝试与结果。

| 条目 | 发现组 | 复核组 | 重跑证伪 | 修复充分性 | 反例注入 | 结论 |
|---|---|---|---|---|---|---|
| （待 Task 7 填写） | | | | | | |

## 5. 残余风险与结论

（待 Task 8 填写：按组/严重度/关闭方式统计、残余风险、一句话结论。）
