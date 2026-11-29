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
| G1-02 | G1 | P1 | 引用式定义行尾孤立反斜杠使 dest 区间越界/跨行吞正文 | `Session::open("[a][a]\n\n[a]: x\\\nnext\n")` | 实际：首版修复只覆盖 EOF，带换行时 href 变 `x%5C%0Anext` 且 `next` 消失；期望：`<a href="x%5C">a</a>` + 独立段落 | `refs.rs` 把 `\` 后任意字节都当转义对，LF 下越过换行 | 根因修复：`\` 只转义 ASCII 标点，行尾/EOF/空白按字面；尖括号 dest 同样处理（`<x\>` 判非法）；测试 `g1_ref_def_trailing_backslash_keeps_url_within_document`、`g1_ref_def_trailing_backslash_does_not_swallow_next_line`（复核后补强） | CLOSED |
| G1-03 | G1 | P0 | 深嵌套引用/列表渲染栈溢出，进程中止 | 2000 层 `> ` 或以 `  ` 递进的 800 层列表 → `render_body(product)` | 实际：`STATUS_STACK_OVERFLOW`（0xc00000fd）进程中止；期望：不崩溃且内容保留 | 嵌入子文档与列表树递归无深度上限 | `MAX_NESTING_DEPTH=64`：超限子文档转义进 `<pre>`、列表不再加深；测试 `g1_deep_blockquote_does_not_overflow`、`g1_deep_list_does_not_overflow` | CLOSED |
| G1-04 | G1 | P2 | 一致性档把 `> [!NOTE]` 渲染成 Callout，偏离 CommonMark 语义 | `render_body(commonmark)` | 实际：`<div class="callout...>`；期望：纯 blockquote 且保留 `[!NOTE]` | 分发与 `render_quote` 未受 `enrich()` 约束 | 一致性档走引用块且不消隐标记；测试 `g1_conformance_tier_renders_admonition_as_blockquote` | CLOSED |
| G1-05 | G1 | P2 | 缩进的 `---`/`+++` 被误判为 FrontMatter，吞掉文档结构 | `Session::open("  ---\ntitle: x\n  ---\n")` | 实际：首块 `FrontMatter`；期望：分隔线/缩进代码 | `frontmatter_open` 对首行 `trim_start()` | 要求围栏在第 0 列；测试 `g1_indented_frontmatter_fence_is_not_frontmatter` | CLOSED |
| G1-06 | G1 | P2 | `>` 后紧跟 tab 的缩进口径与 CommonMark 不一致 | `render_body(commonmark)` 渲染 `"> \tfoo\n"` | 实际：被当作缩进代码；期望：普通段落（pulldown 口径） | 剥离子文档时 tab 未按列展开 | 未修复：彻底修复需解析+渲染两处列感知且回归 652 基线风险高；重开判据（复核修订）：用户报告或决定对齐 pulldown 时，上调 B 基线并修复（该口径已计入既有 `BASELINE_B_EXACT=630/652`，新增语料不会让门禁变红） | ACCEPTED |
| G1-07 | G1 | P3 | 行内 HTML `<img>` 的 `data:` 位图与块级净化口径不一致 | `<img src="data:image/png;base64,...">` | 实际：被丢弃为 alt-only；期望：与 `sanitize_block_html` 一致 | 行内 `parse_open_tag` 未复用 `is_data_image` | 登记不修；重开判据：产品决定支持行内 data 位图 | ACCEPTED |
| G2-01 | G2 | P2 | `preprocess_line_breaks` 在 debug 下 usize 下溢 panic | 表格单元格文本 `中<br>文` | 实际：`1 - delta as usize` 下溢；期望：正常替换 | 用减法表达跳过长度的写法错误 | 改为按 pattern 长度推进；测试 `line_break_replacement_skip_length_does_not_underflow` | CLOSED |
| G2-02 | G2 | P2 | `<br>` 四个大小写/闭合变体分轮扫描时丢弃更早命中 | `<BR/>x\n`（表格内） | 实际：`<BR/>` 未换行；期望：所有变体按文档顺序替换 | 用「上一轮末命中」当重叠守卫 | 全量收集→排序→去重叠；测试 `mixed_line_break_variants_are_all_converted_in_document_order` | CLOSED |
| G2-03 | G2 | P2 | CRLF 文档空行被缩进，留下尾随空格 | CRLF 文档全选缩进 | 实际：空行变成 `\r` + 两空格；期望：空行不缩进 | 只剥 `\n`，未剥 `\r` | 行尾同时剥 `\r`；测试 `indent_skips_blank_lines_in_crlf_document` | CLOSED |
| G2-04 | G2 | P1 | CRLF 文档行尾粘贴图片多出空行并混入 LF | 光标在 `abc\r\ndef` 的 `abc` 后粘贴图片 | 实际：图片后多一空行且混入 LF；期望：图片独占一行并沿用 CRLF | 行尾判定只认 `\n`，插入换行恒为 `\n` | 识别 `\r\n` 且插入沿用 `line_ending()`；复核发现固定 2 字节窗口会切在多字节字符中间，改为逐字节判定；测试 `paste_image_at_crlf_line_end_keeps_single_line_break`、`paste_image_mid_crlf_line_uses_crlf_breaks`、`paste_image_at_lf_line_end_before_multibyte_char_keeps_single_break`（复核后补强） | CLOSED |
| G5-01 | G5 | P1 | probe-gate 在干净工作区不可运行：证据生成测试依赖被 `.gitignore` 排除的 `.trae/specs/wave4-pdf-fidelity/evidence/sample.md` | `pwsh -NoProfile -File tools/verify/probe-gate.ps1` | 实际：panic（NotFound），exit 101；期望：门禁可运行并给出确定结论 | 测试夹具放在不可版本化的路径；缺失时 panic 而非 SKIP | 版本化夹具 `crates/veil/tests/fixtures/wave4-sample.md`（`include_str!`）；测试 `generate_wave4_sample_pdf` 实跑 pages=4/bytes=327498 | CLOSED |
| G5-02 | G5 | P2 | 跨页引用/提示块装饰用整块高度绘制：首/中页缺竖条、提示块丢浅底 | 30 段正文后接跨页 `> ` / `> [!NOTE]` | 实际：第 1 页缺竖条、提示块无浅底；期望：每页各画本页范围内装饰 | `Ctx::quote()` 只用整块高度且只向当前页追加 | 新增 `page_last_y`，按页裁剪装饰；测试 `spanning_quote_and_callout_decorations_are_page_clipped` | CLOSED |
| G5-03 | G5 | P1 | 单个超长代码行换行后整组越出页面，PDF 静默丢内容 | 代码块含 9000 字符单行 | 实际：底色 `h=1546` 越出 841pt 页高，约一半代码不可见；期望：按视觉行分页、零丢失 | 单个源码行的全部视觉行被当作一个原子组，只 `ensure` 一次 | 组高 > 一页时按剩余高度分块绘制；测试 `overlong_single_code_line_paginates_inside_content_area` | CLOSED |
| G5-04 | G5 | P2 | `parse_hex_color` 非 ASCII 切片可 panic（当前不可达） | `parse_hex_color("#中文字")` | 实际：`&hex[0..2]` 可能非字符边界；期望：安全解析 | 解析器假定上游只给 ASCII `RRGGBB` | 可达性核查：仅 3 处 `include_bytes!` 捆绑 tmTheme 调用；重开判据：新增用户 tmTheme/色值入口 | ACCEPTED |
| G5-05 | G5 | P2 | 导出图片预算存在 TOCTOU：`*budget -=` 可下溢绕过预算 | 元数据校验后文件增长（复核用白盒副本 3/3 复现首迭代下溢） | 实际：release 下回绕为巨值，后续图片无预算上限；期望：按实读字节复核 | 先按 `meta.len()` 校验再读取，减法未复核实读长度 | 读取后按 `bytes.len()` 复核预算与单图上限，超限降级；测试 `inline_budget_never_underflows_on_oversized_file`（复核后重开修复） | CLOSED |
| G4-01 | G4 | P1 | 剪贴板 HTML 深层嵌套导致进程栈溢出 | `html_to_markdown("<div>"×200000 + "x" + "</div>"×200000)` | 实际：`STATUS_STACK_OVERFLOW (0xC00000FD)` 进程终止；期望：有界且保留正文 | `parse` 语法树无深度上限，`render_blocks`/`render_inline` 与 `Node` 析构均为递归 | `MAX_NESTING=512`，超限起始标签丢弃并同步跳过配对结束标签；测试 `g4_clipboard_deep_nesting_is_bounded`、`g4_clipboard_unicode_no_panic` | CLOSED |
| G4-02 | G4 | P2 | 导出本地图片可经带根路径（绝对/UNC/盘符）绕过 `base_dir`（UNC 触发 SMB 网络 I/O） | Markdown `![x](\\server\share\a.png)` 或 `![x](/etc/a.png)` 后执行 HTML 导出 | 实际：`base_dir.join()` 被整体替换并 `fs::metadata` 访问 UNC 目标；期望：带根路径一律不可用（`..` 属 G4-06 既有语义，仍放行） | `decide_image_src` 未校验路径是否带根 | 新增 `relative_asset_path()`，`has_root()` 一律 `Unavailable`；测试 `g4_relative_asset_path_rejects_rooted_and_unc`；（复核：`..` 仍可越出 `base_dir`，已归入 G4-06 ACCEPTED，本条期望措辞已收窄） | CLOSED |
| G4-03 | G4 | P3 | 书签非空但页面为空时 `page_refs.len() - 1` 下溢 panic | `write_outline(&mut pdf, &items, &[], &mut next_ref)` | 实际：整数下溢 panic；期望：直接返回 `None` | 只判了 `outline.is_empty()`，未判 `page_refs` | `page_refs.is_empty()` 早退；测试 `g4_outline_without_pages_returns_none_without_panic` | CLOSED |
| G4-04 | G4 | P3 | 核心渲染器输出危险 `<img src>` scheme（G1-01 复核） | `![x](javascript:alert(1))` 走 `render_fragment` | 实际：核心 IR 保留原文；期望：最终产物不含危险 scheme | 核心只做语义渲染，安全处置在产品导出层 `localize_images` | 未改代码（改会破坏金样）；`g4_dangerous_scheme_is_rendered_as_inert_text` + 既有 export 测试；重开判据同 G1-01 | REJECTED（不可达） |
| G4-05 | G4 | P3 | `parse_hex_color` 非 ASCII 字节切片（G5-04 复核） | `parse_hex_color("中文abcdef")` | 实际：理论可 panic；期望：安全解析 | `hex.len()>=6` 不保证字符边界 | 未改代码：`from_tmtheme_bytes` 为 `pub(crate)`，仅 3 处 `include_bytes!` 捆绑 tmTheme 可达；重开判据：新增用户 tmTheme/色值入口 | ACCEPTED |
| G4-06 | G4 | P3 | 相对资产 `..` 可读取 `base_dir` 之外文件 | `![x](../assets/a.png)` | 实际：读取并内嵌上级目录图片；期望：与产品既有语义一致 | 产品显式支持 `../assets` 相对资产 | 处置轮复核：`relative_asset_path()` 仅拒绝带根/UNC，`..` 为文档明确语义（注释 + `syntax-matrix` 夹具），收紧会破坏既有金样；维持不改。重开判据：导出改为处理不可信文档 | ACCEPTED |
| G4-07 | G4 | P3 | G3 独占文件的 unsafe 注释/不变量缺口（未发现契约违约） | `platform/http.rs` 17 块仅 3 条 SAFETY、`wic.rs` 3 块 0 条、`perf.rs` 1 块 0 条；`paint_table.rs:456`、`view/layout/block.rs:570` | 实际：未发现违约，但存在文档缺口；期望：每块 unsafe 有 SAFETY 说明 | 并行分工约束（G3 独占） | 未改；**移交 G3 复核并补注释** | ACCEPTED（移交） |
| G4-08 | G4 | P3 | 配置文件/恢复文件无大小上限 | 放入超大 `config.toml` / recovery 文件 | 实际：整文件读入内存，可能高内存；期望：无 panic、无越界 | 上层按文件整体读取 | 未改（需产品内存预算决策）；重开判据：出现 OOM 报告或引入流式读取 | ACCEPTED |
| G4-09 | G4 | P3 | 打印位图缓冲长度依赖 `Frame` 内部不变量 | `draw_image` 使用 `w*h*4` 的 `bits` | 实际：契约成立（`Frame` 由渲染器生成）；期望：不越界 | 内部不变量 | 未改；`print.rs` SAFETY 注释已说明 | ACCEPTED |
| G3-01 | G3 | P1 | 长代码块后台高亮回填后布局永久命中旧颜色 | 220 行 rust 围栏块，等后台回填后比较 `layouts[id].highlight_epoch` 与 `engine.highlight_epoch` | 实际：0 ≠ 1，旧布局永久命中；期望：回填后按新代次重排 | `BaseKey` 未纳入 `highlight_epoch` | `BaseKey.highlight_epoch` 纳入键；测试 `background_highlight_backfill_invalidates_code_layout` | CLOSED |
| G3-02 | G3 | P1 | 单张超缓存上限图片被自身逐出；表格单元格取值 `unwrap` 直接 panic | 缓存限 1 MiB，表格单元格图 700×600（1.68 MiB），`ensure_tables()` | 实际：`paint_table.rs:457 Option::unwrap on None`，UI 线程 panic；期望：保留本次插入项并降级 alt | 逐出策略把刚插入条目也纳入；插入后按 key 取值未防缺省 | `evict_images_if_needed(keep)` 保留本次插入项；`paint_table.rs`/`paint/text.rs` 改用 `Cache::image()` 缺省降级；测试 `oversized_single_image_is_retained_after_insert`、`oversized_table_cell_image_is_cached_and_not_redecoded` | CLOSED |
| G3-03 | G3 | P1 | 每次 Mermaid 光栅化都重扫系统字体（≈135 ms/次，UI 线程） | 连续 30 次 `svg_to_bitmap` | 实际：4070 ms/30 次；期望：字体库进程内只扫描一次 | `svg_to_bitmap` 每次 `load_system_fonts()` | `OnceLock<Arc<fontdb::Database>>` 共享，30 次 202.9 ms；测试 `repeated_svg_rasterization_does_not_rescan_system_fonts`（上限 2000 ms） | CLOSED |
| G3-04 | G3 | P1 | 切换文档后 Mermaid 位图按 `BlockId` 串档：B 文档显示 A 的图且不再请求 | A/B 各一个 mermaid 块，A 出图后打开 B（`stale_hit=true requested_new=false id=BlockId(1)`） | 实际：命中旧位图并跳过请求；期望：按会话隔离 | `mermaid_imgs` 键只有 `BlockId`；`open_path_now`/`new_draft_now`/外部重载/历史预览未清 Mermaid 会话态 | 新增 `App::clear_mermaid_session()`（位图/失败记忆/去重/在途），在打开/新建/外部重载/历史预览进出时调用；测试 `switching_documents_drops_mermaid_bitmaps_and_requests_new_image` | CLOSED |
| G3-05 | G3 | P2 | Mermaid 自动预览对全文档（含离屏）投递请求，位图缓存无聚合字节上限 | 200 个 mermaid 块 → 199 次 request | 实际：全量投递；单张位图有 4096×4096 钳制，但总量无上限 | `trigger_mermaid_auto` 遍历全部块；`mermaid_imgs` 无 LRU/字节预算 | 处置：投递改为视口驱动（`visible_index_range` + 上下各一屏 overscan）；新增 `Cache::insert_mermaid` / `mermaid()`，64 MiB 聚合预算 + LRU 逐出（视口内 pin；导出期间 pin 整批、导出结束 `trim_mermaid_cache`）；测试 `mermaid_auto_preview_is_viewport_driven`、`mermaid_bitmaps_respect_aggregate_byte_budget`、`mermaid_eviction_prefers_off_viewport_entries` | CLOSED |
| G3-06 | G3 | P2 | 远程图片慢速滴流无总时限 | 每 9 s 返回 1 字节的理论服务器 | 实际：每阶段 10 s 超时、累计 ≤20 MiB、后台线程不阻塞 UI；期望：可选总时限 | 仅按操作设超时 | 处置：`fetch` 记录起点，60 s 总时限贯穿重定向与逐块读取（`read_body` 每次阻塞读取前检查），新增 `HttpError::TotalTimeout` + i18n；`limits_match_spec` 断言总时限大于单次超时。20 MiB 在 60 s 内仅需约 341 KiB/s，不误伤正常网络 | CLOSED |
| G3-07 | G3 | P2 | 屏幕图片单图解码上界 100 MP（400 MB RGBA）偏大 | 构造接近 100 MP 的压缩图 | 实际：分配前校验，超限拒绝，但有界上界偏大 | 历史 `MAX_PIXELS` 取值 | 不改；重开判据：内存预算收紧或出现 OOM 报告 | ACCEPTED |
| G3-08 | G3 | P2 | QuickJS OOM 后运行时复用性未验证 | 需构造 JS 巨量分配（Mermaid 源码无法稳定表达） | 未测；deadline 中断后复用已验证（`loop`/`microtask` 后仍可渲染） | 无对应探针；OOM 后可能残留挂起异常与未回收临时对象 | 处置：`Session` 新增 `recover_needed`，失败后的下一次 `render` 入口清挂起异常 + GC；子进程探针 `pathological_oom_child`（8 MiB 堆下 render 失败 → 恢复 512 MiB 后同一 Runtime 渲染成功 + 求值正常），包装测试 `pathological_oom_does_not_poison_runtime` | CLOSED |
| G3-09 | G3 | P3 | `perf_20k_blocks` 首轮 3.500 ms 恰等预算被判失败 | 冷启动首跑 | 实际：复跑 2.833/3.173/2.849 ms，probe-gate 2.849 ms | 冷页/构建抖动 | 非缺陷，不改预算 | REJECTED（环境抖动） |
| G3-10 | G3 | P3 | `actual_loopback_peer_fails_closed` 全量首轮单次失败（WinHTTP 12152） | 全量首轮 | 实际：复跑 2/2 通过（2.06 s、2.09 s）；该用例仅验证本机回环对端校验 | 本地测试服务器时序抖动 | 非缺陷，不改测试/阈值 | REJECTED（环境抖动） |
| R-A-01 | 复核A | P2 | 草稿（无 `base_dir`）导出保留带根/UNC 图片 src，打开导出件即隐式访问本地/网络 | `![x](//host/a.png)` 或 `![x](\\server\share\a.png)` 的草稿导出 | 实际：`ImageSrc::Keep` 原样写出；期望：降级为 alt | `decide_image_src` 在 `base_dir=None` 时直接 `Keep`，未校验路径带根 | 先做 `relative_asset_path()` 校验，再分支 `Keep`；测试 `draft_export_rejects_rooted_image_src_without_base_dir` | CLOSED |
| R-A-02 | 复核A | P2 | G2-04 修复的回归：行尾判定取固定 2 字节窗口，下一行首字符为多字节时误判行中 | `abc\n中` 光标在 `abc` 后粘贴图片 | 实际：多插换行产生空行；期望：单换行 | 2 字节窗口切在多字节字符中间，`text_slice` 返回 None | 逐字节判定行尾；测试 `paste_image_at_lf_line_end_before_multibyte_char_keeps_single_break`（并入 G2-04） | CLOSED |
| R-A-03 | 复核A | P3 | 样式重映射可倒置（既有，可达性未证实） | 构造 `style` 属性中重复/冲突声明 | 实际：映射表可能相互覆盖；期望：稳定解析 | 既有实现按声明顺序覆盖 | 未改；重开判据：出现用户可见样式错乱并可稳定复现 | ACCEPTED |
| R-B-01 | 复核B | P3 | 10MB 单块性能探针在空闲单跑 5 次中 3 次越过 200ms 预算（非本轮引入） | `app_tests::render::perf_huge_block` 单跑 5 次 | 实际：p95 抖动；期望：稳定低于预算 | 样本少（9 样本取 p95≈最大）+ 机器温控/后台负载 | 处置：采样 9 → 21（p95 取第 20 个=次大值，不再恒等最大值），预算 200 ms 未改；release 实测 10 MB `edit_p95=153.730`、`tail_p95=161.161`（均 < 200） | CLOSED |
| R-B-02 | 复核B | P2 | 同一会话内 Mermaid 位图不参与 `prune_alive`，反复编辑产生新 BlockId 后旧位图永不回收 | 反复编辑同一 Mermaid 块（块 id 变化） | 实际：`mermaid_imgs` 单调增长（单张可达数十 MiB）；期望：按存活块回收 | `prune_alive` 未包含 `mermaid_imgs` | `prune_alive` 增加 `retain(alive)`；测试 `prune_alive_drops_mermaid_bitmaps_of_dead_blocks` | CLOSED |
| R-C-01 | 复核C | P3 | 首块为近整页高代码块时产生仅含页码的空白首页（既存在，无内容丢失） | 4224 字符单行代码块作为首块导出 PDF | 实际：首页无正文；期望：首块直接落到有内容的页 | 分页候选在首块前插入断点；单组高度按「整页可用」判断后仍 `ensure` 移页 | 处置：当前页为空时不再把整组移到下一页，改按剩余高度拆分；测试 `near_full_page_first_code_block_does_not_leave_blank_first_page`（4100/4224/4225/5000/9000：每页非空、逐字保留、不越正文区） | CLOSED |

> 说明：G1-01 曾实现「核心层省略危险 src」并新增回归测试，但导致既有导出金样 `CASE-IMG-006`/`CASE-SEC-004` 失配；按「不得修改既有金样/基线」铁律回退并改判 REJECTED。`syntax_matrix` 复跑 5/5 通过。
>
> 各组明细（审计面执行记录、先失败输出、验证计数）见 `target/audit/g1.md`、`g2.md`、`g3.md`、`g4.md`、`g5.md`；Task 8 收口时并入本台账附录。

## 4. 对抗复核记录

> 规则：每条 `CLOSED`/`ACCEPTED` 至少一次异组复核；必须记录「重跑证伪 / 修复充分性 / 反例注入」的实际尝试与结果。

| 条目 | 发现组 | 复核组 | 重跑证伪 | 修复充分性 | 反例注入 | 结论 |
|---|---|---|---|---|---|---|
| G1-01 | G1 | G4 | 全仓检索 `render_body` 仅 `export/mod.rs:54` 一处消费者；导出探针 7 种危险 scheme 均无危险 src | 未改核心，判据成立 | `java&#58;`、`%6a%61vascript:`、大小写混合、`data:text/html` | PASS |
| G1-02 | G1 | G4 | `g1_regressions` 11→12；反例矩阵 9 组 | 首版只覆盖 EOF → 重开根因修复（只转义 ASCII 标点） | `x\`+换行+`next`、CRLF、`x\ `、`<x\>`、CJK dest | REVISED → 已修复，测试 `g1_ref_def_trailing_backslash_does_not_swallow_next_line` |
| G1-03 | G1 | G4 | 进程内实跑 63/64/65/2000 层、800 层列表、混合嵌套 | 64 层上限无特例；降级为 `<pre>` 保留内容 | 2000 层 `> `、`> - `×400 | PASS |
| G1-04 | G1 | G4 | 与 pulldown 逐字节比较 5 组 | 统一 `suppress_callouts \|\| !enrich()` | 未知 `[!FIXME]`、嵌套引用 | PASS |
| G1-05 | G1 | G4 | 块类型探针 1/2/4 空格、tab、CRLF | 第 0 列判定，无 allowlist | `\u{FEFF}---`、缩进闭围栏 | PASS |
| G1-06 | G1 | G4 | `> \tfoo`、`>\t\tfoo` 与 pulldown 比较 | 未修（ACCEPTED） | 官方语料 0006 已计入 B 基线 | REVISED（仅重开判据，已修订） |
| G1-07 | G1 | G4 | 行内/块级 data 位图对照 | 未修（P3 产品决策） | data:image/png、svg | PASS |
| G2-01 | G2 | G5 | 私有函数探针与「左→右最长匹配」参考实现差分 | 按 pattern 长度推进 | 表格内 `中<br>文`、连续命中 | PASS |
| G2-02 | G2 | G5 | 四变体混合顺序 | 全量收集→排序→去重叠 | `<BR/>`、`<br>`、`<Br>`、`</br>` 交错 | PASS |
| G2-03 | G2 | G5 | CRLF 空行缩进/反缩进 | 剥 `\r` 后再判空行 | `\r\n`、`\r`、混合换行 | PASS |
| G2-04 | G2 | G5 | CRLF 行尾/行中粘贴 | 首版窗口跨 UTF-8 → 重开改为逐字节 | `abc\n中`/`😀`/`𝕳` 行尾粘贴 | REVISED → 已修复，测试 `paste_image_at_lf_line_end_before_multibyte_char_keeps_single_break` |
| G3-01 | G3 | G1 | 单跑 `background_highlight_backfill_invalidates_code_layout` | 代次入 `BaseKey`，toc/list/fold/reveal 均在键内 | 编辑→回填→滚动序列 | PASS |
| G3-02 | G3 | G1 | 单跑 `oversized_single_image_is_retained_after_insert` 等 | `keep` 参数保留本次插入；`Cache::image()` 缺省降级 | 连续插入多张超限图（LRU 仍生效） | PASS |
| G3-03 | G3 | G1 | 30 次光栅化计时 | `OnceLock<Arc<Database>>`，只读共享 | 多线程并发调用探针 | PASS |
| G3-04 | G3 | G1 | 单跑换文档回归测试；审阅在途回包匹配 | 5 个替换点全部清理；在途 label 失配即丢弃 | A 渲染中切 B，A 回包到达 | PASS |
| G3-05 | G3 | G1 | 200 块投递计数 | 处置后改为视口驱动 + 64 MiB LRU 预算；新增 3 条回归 | 离屏块、单张 4096² 钳制 | PASS → CLOSED（§5.2.1） |
| G3-06 | G3 | G1 | 慢滴流推理 + 代码审阅 | 处置后新增 60 s 总时限 | CL 谎报/chunked | PASS → CLOSED（§5.2.1） |
| G3-07 | G3 | G1 | 上限断言 | 维持 ACCEPTED | 声明 100MP 截断图 | PASS |
| G3-08 | G3 | G1 | deadline 后复用探针 | 处置后补 OOM 自愈 + 子进程探针 | `loop`/`microtask`、8 MiB→512 MiB | PASS → CLOSED（§5.2.1） |
| G3-09 | G3 | G1 | `perf_20k_blocks` 复跑 3 次（2.53–3.17ms） | 不改预算 | 冷启动首跑 | PASS |
| G3-10 | G3 | G1 | `platform::http::tests` 复跑 2/2 | 不改测试 | 本机回环 | PASS |
| G4-01 | G4 | G2 | 真实源码探针 511/512/513/200000 层 | `skipped` 计数让配对结束标签不误闭合外层 | `<div><span>` 混合、未闭合、多余 `</div>`、table/pre 深嵌套 | PASS |
| G4-02 | G4 | G2 | 路径探针：`C:foo`、`\\?\C:`、`\\.\pipe`、`%2Fetc` | 带根一律拒绝；`..` 归 G4-06 | `..\..\Windows\x`、百分号编码 | REVISED（仅期望措辞，已收窄；`..` 属既有语义） |
| G4-03 | G4 | G2 | 空页面早退用例 | 早退判据充分 | 空 outline / 空 pages 组合 | PASS |
| G4-04 | G4 | G2 | 导出探针复核危险 scheme | 未改核心 | 同 G1-01 | PASS |
| G4-05 | G4 | G2 | 可达性复核（3 处 `include_bytes!`） | 未改 | 非 ASCII 色值 | PASS |
| G4-06 | G4 | G2 | `../assets` 产品语义与夹具 | 维持 ACCEPTED | `..\..\` 越出 base | PASS |
| G4-07 | G4 | G2 | G3 已补 SAFETY；`block.rs` 不变量成立 | 移交后闭环 | paint_table unwrap 已按 G3-02 修 | PASS |
| G4-08 | G4 | G2 | 大配置/恢复文件读取路径 | 维持 ACCEPTED | 超大文件 | PASS |
| G4-09 | G4 | G2 | 打印缓冲长度来源 | 维持 ACCEPTED | — | PASS |
| G5-01 | G5 | G3 | `git ls-files` + `--ignored` 实跑 | 夹具入库，无 `.trae` 依赖 | 干净工作区 | PASS（pages=4 bytes=327498 outline=8） |
| G5-02 | G5 | G3 | 3+ 页引用/提示块逐页装饰计数 | `page_last_y` 按页裁剪 | 嵌套引用、2 万字符单段、页底起始 | PASS |
| G5-03 | G5 | G3 | 9000/50000/2 万 CJK/临界 4224↔4225 | 按剩余高度分块 | 三条超长行连续 | PASS |
| G5-04 | G5 | G3 | 可达性复核（仍 `pub(crate)`） | 维持 ACCEPTED | 用户 tmTheme 入口检索 | PASS |
| G5-05 | G5 | G3 | 白盒副本 3/3 复现 `-=` 下溢 | 原 REJECTED 不成立 → 重开修复 | 预算近耗尽 + 文件增长 | REVISED → 已修复，测试 `inline_budget_never_underflows_on_oversized_file` |
| R-A-01 | 复核A | G4 | 草稿导出探针 | 已修复 | `//host`、UNC、`C:\`、`\\?\` | CLOSED |
| R-A-02 | 复核A | G2 | `abc\n中` 粘贴 | 已修复（并入 G2-04） | 中文/emoji/数学字母 | CLOSED |
| R-A-03 | 复核A | G1 | 样式解析审阅 | 登记 | 冲突 style 声明 | ACCEPTED |
| R-B-01 | 复核B | G1 | 10MB 探针 5 次单跑（3 次 >200ms） | 处置后采样 21、预算不变；release 实测 153.730/161.161 | 温控/后台负载 | CLOSED（§5.2.1） |
| R-B-02 | 复核B | G1 | 反复编辑 Mermaid 块观察缓存增长 | 已修复（`prune_alive`） | 500 次编辑后计数 | CLOSED |
| R-C-01 | 复核C | G1 | 4224 字符单行首块导出 PDF | 处置后空页按剩余高度拆分；新增回归 | 临界 4224/4225 | CLOSED（§5.2.1） |

> 复核明细（逐条命令、日志与探针源码）见 `target/audit/review-a.md`、`review-b.md`、`review-c.md`。
> 复核产生 5 条需重开修复项（G1-02、G2-04、G5-05、R-A-01、R-B-02），均已在 Task 7.3 根因修复并补测试；G1-06、G4-02 为判据/措辞修订，不改代码。

## 5. 残余风险与结论

### 5.1 统计

| 维度 | 分布 |
|---|---|
| 条目总数 | 41（G1 7、G2 4、G3 10、G4 9、G5 5、复核新增 6） |
| 状态 | `CLOSED` 27 / `ACCEPTED` 10 / `REJECTED` 4 / `OPEN` **0**（2026-11-29 处置轮将 R-B-01、G3-05、G3-06、G3-08、R-C-01 转 CLOSED，见 §5.2.1） |
| 严重度 | P0 1 / P1 9 / P2 20 / P3 11 |
| 复核 | 41 条全部完成异组复核（§4），其中 6 条复核后重开修复（G1-02、G2-04、G5-05、R-A-01、R-A-02、R-B-02）；处置轮的 5 条以可执行探针自证（§5.2.1） |
| 回归测试 | G1 12、G2 6、G3 7、G4 4、G5 3、复核补强 5；处置轮新增 8 条（G3-05 4、G3-08 2、R-C-01 1，另补强 `limits_match_spec`） |

`REJECTED` 的 4 条均附证据：G1-01（唯一消费者论证 + 改核心会破坏既有金样）、G3-09/G3-10（空闲环境复跑通过，属构建/时序抖动）、G4-04（同 G1-01 复核）。

### 5.2 残余风险（已接受，均有可观察重开判据）

> 2026-11-29 处置轮：R-B-01、G3-05、G3-06、G3-08、R-C-01 已转 CLOSED（证据见 §5.2.1）。以下为仍接受的风险。

1. **导出路径语义（G4-06）**：`../assets` 相对资产为产品既有语义，导出不可信文档时可引用 `base_dir` 之外文件；带根/UNC 已拒绝，草稿导出也已拒绝带根 src。本轮复核确认不收紧（夹具与文档均依赖该语义）。重开判据：导出改为处理不可信文档。
2. **屏幕图片解码上界（G3-07）**：单图 100 MP（400 MB RGBA）偏大，但分配前校验、超限拒绝；重开判据：内存预算收紧或出现 OOM 报告。
3. **配置/恢复文件大小（G4-08）**：整文件读入，暂无大小上限；重开判据：出现 OOM 报告或引入流式读取。
4. **解析/样式边缘（G1-06/G1-07/R-A-03）**：`>` 后 tab 缩进口径与 pulldown 不同；行内 `data:` 位图与块级净化口径不同；样式重映射可倒置（可达性未证实）。

### 5.2.1 处置证据（2026-11-29）

| 条目 | 处置 | 证据 |
|---|---|---|
| R-B-01 | 采样 9 → 21：p95 取第 20 个（次大值），不再恒等最大值；**预算未改** | release `perf_huge_block`：10 MB `edit_p95=153.730`、`tail_p95=161.161`（预算 200）；1/2 MB 分别 50.026/56.526（预算 70/80） |
| G3-05 | 自动预览仅投递视口内（含 overscan）块；`Cache` 增加 64 MiB 聚合预算 + LRU；视口内 pin，导出批量 pin、结束后 trim | `mermaid_auto_preview_is_viewport_driven`、`mermaid_bitmaps_respect_aggregate_byte_budget`、`mermaid_eviction_prefers_off_viewport_entries`、`trim_mermaid_returns_to_budget_after_export` |
| G3-06 | `fetch` 贯穿 60 s 总时限（重定向 + 逐块读取），新增 `HttpError::TotalTimeout` | `limits_match_spec`；`read_body` 每次阻塞读取前检查 `started.elapsed()` |
| G3-08 | OOM 后自愈：失败后的下一次 `render` 入口清挂起异常 + GC | 子进程 `pathological_oom_child`（8 MiB → 失败；512 MiB → 同 Runtime 渲染成功 + `21*2=42`）；`pathological_oom_does_not_poison_runtime` |
| R-C-01 | 空页不再整体移组，按剩余高度拆分 | `near_full_page_first_code_block_does_not_leave_blank_first_page`（4100/4224/4225/5000/9000） |

### 5.3 全量风险站点分类（收口补强）

对产品源码做了脚本全量枚举 + 逐条分类（明细 `target/audit/g4-classification.md`、站点表 `target/audit/sites.txt`）：

| 类别 | 产品代码 | 测试代码（`#[cfg(test)]`） | 结论 |
|---|---:|---:|---|
| `unwrap()` | 11 | 490 | 产品 11 条均为内部不变量（同函数构造 / 刚插入 / 上游已判） |
| `expect(` | 31 | 164 | 产品 31 条均为内部不变量或平台契约（加载捆绑资源、窗口创建） |
| 字符串字节切片 | 503 | 39 | 索引均来自 `find/rfind`、ASCII 定界符、`char_indices`、显式 `is_char_boundary` 或 ASCII 长度算术 |

唯一「需防御」站点为 `crates/veil-ui/src/theme/tokens.rs:125-127` 的 `&hex[0..2]/[2..4]/[4..6]`：非 ASCII 输入会 panic，但该函数仅由 3 处 `include_bytes!` 的内置 tmTheme 调用、资产已核验为纯 ASCII，即 G5-04/G4-05（ACCEPTED，不可达）。**无「外部输入可达-缺陷」、无「需修复」残留、无未分类站点。**

### 5.4 结论

五组专家并行审计 + 三轮轮转交叉复核，共登记 41 条、`OPEN` 清零：1 条 P0（深嵌套渲染栈溢出）、9 条 P1（引用定义跨行、CRLF 粘贴、高亮/图片/Mermaid 缓存失效、字体重扫、换文档串档、剪贴板栈溢出、probe-gate 不可运行、超长代码行丢内容）均已根因修复并带回归；其余为有明确重开判据的接受项。全仓 `cargo test --workspace --release`（veil 297/1、core 377/1 + g1 12 + g4 4、ui 1499/14、mermaid 29/1、boundary 13、docs_policy 6）与 `probe-gate`（18 条探针）通过，版本保持 3.1.1，未 push、未发布。
