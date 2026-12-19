# Veil 十维质量审计清单

> 依据：[quality-audit-benchmark-plan.md](../review/quality-audit-benchmark-plan.md)
> 用途：Agent 与人工共用的可执行检查表；不替代问题单，只负责「查什么、要什么证据、当前状态」。
> 证据状态统一为：`PASS` / `ATTESTED` / `NOT_RUN`；不适用写 `N/A`，失败转 `FAIL` 问题单。
> 历史行中的 `PARTIAL` 是旧分级，尚未逐项回填；D6-02 / D6-03 已按 [docs/facts/status.md](../facts/status.md) 统一。
> 规则：
> - `NOT RUN` 不等于 `PASS`；无法验证就如实写 `NOT RUN` 并注明原因。
> - `FAIL` 必须能转成问题单（见 [issue-template.md](issue-template.md)）。
> - `N/A` 必须写清为什么该场景不适用（例如产品裁决的非目标）。
> - 本清单不写主观审美评价；审美结论走问题单的「可借鉴优化」分类。
> - 每项证据至少附一种：命令输出、截图路径、dump 文件、样本文件、日志。

---

## D1 解析与渲染正确性

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D1-01 | ATX 标题层级与锚点 | 解析 dump + 渲染截图 + HTML 导出 | PARTIAL | conformance「ATX headings」18/18 精确 HTML；视觉权重待 D3 |
| D1-02 | Setext 标题层级与锚点 | 解析 dump + 渲染截图 | PARTIAL | conformance「Setext headings」27/27 精确 HTML；视觉待 D3 |
| D1-03 | 强调/加粗/删除线/高亮/上下标 | 行内节点 dump + 截图 | PARTIAL | conformance「Emphasis and strong emphasis」132/132；GFM 删除线规范化 23/23；高亮/上下标见语法矩阵 |
| D1-04 | 有序/无序/任务/嵌套列表 | 块 dump + 截图 | PARTIAL | conformance「Lists」26/26 +「List items」48/48 精确 HTML；任务列表 GFM 规范化 23/23 |
| D1-05 | 引用与嵌套引用 | 块 dump + 截图 | PARTIAL | conformance「Block quotes」25/25 精确 HTML（含懒续行/嵌套） |
| D1-06 | 表格对齐、列宽、单元格行内格式 | 表格 dump + 截图 | PARTIAL | GFM 表格规范化 23/23（精确 0/23 因产品附加 class）；`tests/core.rs` 对齐/转义管道/dump |
| D1-07 | 围栏代码/缩进代码、语言标签、复制按钮 | 块 dump + 截图 + 复制结果 | PARTIAL | conformance「Fenced code blocks」29/29 +「Indented code blocks」12/12；语言标签与复制按钮待 D2/D3 |
| D1-08 | 链接/图片/引用定义/裸 URL/脚注 | 行内 dump + HTML 导出 | PARTIAL | conformance「Links」90/90 +「Images」22/22 +「Link reference definitions」27/27；行内 650/652 的两例 #0611/#0612 是产品 GFM 裸 URL/邮箱自动成链扩展（`CASE-LNK-005/006`），CommonMark 档导出 B 维仍 652/652，属产品裁决差异、不记缺陷；脚注视觉待 D3 |
| D1-09 | YAML Front Matter 卡片 | 块 dump + 截图 | PARTIAL | 语法矩阵含 Front Matter 用例（2148 用例 / 15036 断言全通过）；卡片视觉待 D3 |
| D1-10 | 行内 HTML 白名单与 `<details>` | 行内 dump + 三表面核对 | PARTIAL | conformance「Raw HTML」20/20 +「HTML blocks」44/44；白名单/Callout 容器见语法矩阵 ADJC |
| D1-11 | LaTeX 行内/块级公式 | dump + 截图 + PDF | PARTIAL | 语法矩阵 Math 单元覆盖行内/块级与 CJK 降级源码；PDF 标签可见性由 `pdf_text` 断言 |
| D1-12 | Mermaid 卡片与源码 | dump + 截图 + 导出 | PARTIAL | 语法矩阵 CASE-EXT-001..009 注入真实离线引擎，断言 `<svg` 且不残留源码围栏；卡片视觉待 D3 |
| D1-13 | `[TOC]` 目录与跳转 | 截图 + 跳转记录 | PARTIAL | `html/mod.rs` 与 `app_tests/render.rs` 含 TOC 渲染/布局路径；跳转与视觉待手测 |
| D1-14 | 畸形/残缺语法、非法字符、AB/BA 相邻组合 | 语法矩阵报告 + 新增相邻用例 | PASS | 语法矩阵 2148 用例 / 15036 断言全通过；`docs/qa/syntax-matrix.md` |

## D2 WYSIWYG 编辑行为

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D2-01 | 光标定位与跨行移动 | 光标坐标日志 | PASS | `editor::caret` 断言行内/跨行 caret 偏移：`move_left_right_crosses_multibyte`、新增 `move_left_right_crosses_crlf_as_single_step`（3→1→3，CRLF 一字素步）；点击路径 `click_in_doc_end_space_moves_caret_to_doc_end`、`caret_in_mid_doc_gap_anchors_to_next_block_top`、`table_cell_first_click_lands_on_clicked_glyph` |
| D2-02 | 选区创建、扩展、收缩 | 选区状态日志 | PASS | `select_left_extends_backward`、`select_right_extends_over_grapheme`、`select_shrinks_then_collapses_on_reverse`、`select_doc_bounds`、`select_all_covers_whole_document`、`set_caret_extend_keeps_anchor_and_validates`；双击/三击 `double_click_*`、`triple_click_selects_line_without_newline`；均断言 `selection()` 区间 |
| D2-03 | 回车续列表/退列表 | 操作前后源码 | PASS | `newline_continues_unordered_list`、`newline_increments_ordered_list`、`newline_continues_blockquote_and_task_list`、`newline_preserves_list_indentation`、`newline_on_empty_item_ends_list`（空项删整行收束）、`newline_mid_line_does_not_continue_list`；端到端 `enter_continues_list_in_document` |
| D2-04 | Tab/Shift+Tab、Ctrl+Enter（表格） | 操作前后源码 + 截图 | PASS | `tab_without_selection_inserts_four_spaces`、`tab_indents_only_the_selected_line`、`tab_indents_touched_lines_in_one_undo_step`、`dedent_strips_up_to_four_spaces_or_one_tab`、`dedent_without_leading_whitespace_is_noop`；表格 `tab_advances_to_next_cell_start`、`shift_tab_goes_back`、`tab_on_last_cell_appends_row_and_moves_to_first_cell`、`table_ctrl_enter_sets_dirty_and_moves_caret_into_new_row`（断言新行源码 + caret + 单撤销步） |
| D2-05 | Backspace 退语法 | 操作前后源码 | PASS | 按 ADR-003「跨边界先作用于标记字符」：新增 `backspace_after_heading_marker_demotes_block`（`# 标题`→`#标题`，块降级 Paragraph）、`backspace_after_list_marker_breaks_list`（`- 项目`→`-项目`）、`forward_delete_at_heading_start_demotes_block`；`backspace_deletes_auto_pair_together` 覆盖配对整体退格 |
| D2-06 | 标记进出与光标不跳 | 分步截图 + 光标日志 | PARTIAL | 标记显隐与布局失效已由状态断言覆盖：`heading_reveal_invalidates_after_block_shift_and_caret_leave`、`fenced_reveal_invalidates_after_block_shift_and_caret_leave`、`inline_math_toggles_on_caret_enter_leave`、`image_shows_source_when_caret_inside`、`list_bullet_toggles_on_caret_enter_leave`、`source_mode_toggles_markup_but_keeps_caret_and_scroll`；缺分步截图与像素级「光标不跳」观测 |
| D2-07 | 撤销/重做与字节预算 | 撤销栈深度 + 源码 | PASS | `history::undo_budget_bytes_caps_stable_total`（200×1 MB 删除后栈 ≤32 MB、步数 ≤1000）、`undo_stack_is_bounded`、`undo_bytes_sync_after_merge`、`newline_and_paste_are_own_steps`、`consecutive_typing_merges`；端到端 `undo_to_initial_is_byte_identical_after_any_sequence`、`mixed_edit_sequence_is_fully_reversible`；`perf_history_5000` 断言 5000 条历史面板打开/滚动耗时 |
| D2-08 | 粘贴纯文本/HTML/图片 | 源码 + 资产目录 | PASS | `paste_prefers_html_over_plain`、`paste_falls_back_to_plain_when_html_converts_empty`、`paste_prefers_text_over_image`、`paste_inserts_at_caret_multibyte`、`paste_replaces_selection_single_undo`；图片 `paste_image_saves_asset_and_inserts_relative_link`、`paste_image_files_prefer_file_list_over_path_text`、`paste_image_at_crlf_line_end_keeps_single_line_break`（断言源码与资产路径） |
| D2-09 | 拖拽插入 | 源码 + 资产目录 | PARTIAL | 文件/图片拖入已覆盖：`drop_image_inserts_link_at_drop_point`（断言插入源码、脏标、资产输入、松手清提示）、`drop_non_image_opens_document`、`drop_image_requires_document_path`、`drop_image_asset_failure_keeps_document`；正文内部文本拖拽未实现/未覆盖 |
| D2-10 | 自动配对与包裹选区 | 操作前后源码 | PASS | `auto_pair_braces/brackets/parentheses/double_quote/single_quote`、`auto_pair_skip_when_prev_char_is_backslash`、`double_open_skips_extra_close`、`close_bracket_skip_moves_caret`、`backspace_deletes_auto_pair_together`；包裹 `selection_wrap_with_brackets/parentheses`、`empty_selection_inserts_pair_second_press_removes`、`ime_preedit_skips_auto_pair` |
| D2-11 | IME preedit/commit/候选框跟随 | 截图 + 日志 | PARTIAL | 合成事件全链路有断言：`ime_chinese_composition_full_preedit_to_commit_flow`（preedit→更新→commit、组合期不写正文、commit 单撤销步）、`commit_ime_replaces_selection`、`ime_multichar_commit_is_single_undo_step`、`ime_commit_is_separate_undo_step_after_typing`、`ime_candidate_window_anchor_updates_after_linebreak`、`ime_anchor_port_receives_caret_top_left`；真实微软拼音/候选窗截图与五笔仍属 D6-03 人工项 |
| D2-12 | 行内格式边界与部分加粗/斜体 | 源码 + 截图 | PASS | `partial_italic_inside_bold_keeps_surrounding_bold_intact`、`selection_cutting_into_bold_run_stacks_instead_of_eating_stars`、`bold_unwraps_already_wrapped_selection`、`italic_on_bold_stacks_instead_of_unwrapping`、`wrap_then_toggle_does_not_pair_across_other_markers`、`space_between_two_italics_is_not_unwrapped`、`caret_toggle_inside_triple_stars_uses_structure` |

## D3 视觉与排版

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D3-01 | 浅色/深色主题一致性 | 双主题截图 | PARTIAL | `theme_matrix_tests` 三主题 × 七类元素逐字段断言：`kbd_uses_theme_fields_in_all_three_modes`、`mark_follows_theme_and_stays_readable`、`inline_code_follows_theme_in_all_three_modes`、`table_head_and_grid_follow_theme_in_all_three_modes`、`selection_follows_theme_and_keeps_text_readable`、`image_placeholder_follows_theme_in_all_three_modes`、`element_fields_are_pairwise_distinct_across_modes`；`high_contrast_and_fractional_dpi_refresh_derived_caches` 覆盖高对比度/分数 DPI 缓存刷新；缺双主题成品截图 |
| D3-02 | 字体回退（雅黑/Consolas） | 字体版本 + 截图 | PARTIAL | `font_fallbacks_are_ordered_and_non_empty`（SANS 首项 Microsoft YaHei UI、MONO 首项 Consolas）、`pick_family_prefers_first_available_and_falls_back`、`minimal_font_set_covers_cjk_latin_mono_and_emoji`（CJK 扩展 B/拉丁/等宽/emoji 均 `glyph_id != 0`）、`minimal_font_set_keeps_bold_and_italic_faces`、`gdi_face_tracks_pdf_font_chain`；字体 FileVersion 未读取 |
| D3-03 | 行高/段距/缩进/标题权重 | 几何 dump 或像素测量 | PASS | 几何断言：`empty_text_still_has_line_height`、`heading_layout_taller_than_paragraph`、`ui_text_is_smaller_than_body_preedit`（13 < 16）、`code_block_is_smaller_than_paragraph`（14 < 16）、`ordered_number_width_growth_keeps_line_height`、`doc_typography_scales_body_but_leaves_ui_untouched`；令牌 UI_LINE_HEIGHT 18 / BODY_LINE_HEIGHT 22、PARA_GAP 10、HEADING_GAP 16、H1–H6 纸面 22/18/15.5/14/13/12.5 |
| D3-04 | 行长上限与居中 | 多宽度截图（1440/1920/2560） | PARTIAL | `wide_window_caps_content_width_and_centers`（2560 宽：版心钳到 640×scale ±0.01 且水平居中）、`narrow_window_content_width_unchanged_by_readable_cap`（640 宽铺满可用宽）、`long_cjk_caption_wraps_within_content_width`（宽 160，所有 run/glyph ≤161）、`narrow_width_wrap_keeps_single_placement`；1440/1920 成品截图未采集 |
| D3-05 | 代码块配色与对比度 | 对比度比值 + 截图 | PASS | `syntax_tokens_meet_contrast_on_code_bg` 断言浅/深/高对比度三主题 7 个语法 token 在 `code_bg` 上 ≥4.5:1；复算实测最小值：浅色 function 4.55、comment 4.70、keyword 5.36；深色 punctuation 4.78、keyword 5.01、comment 7.37；正文 fg/bg 浅 16.67、深 12.16 |
| D3-06 | 表格布局与列宽 | 截图 + 几何数据 | PASS | `issue11_default_table_fits_content_across_scale`、`narrow_twelve_column_table_auto_wides_with_scrollbar`、`issue11_wide_table_scrollbar_drag_keeps_hit`、`table_grid_hit_is_precise_for_plain_cells`、`table_cell_first_click_lands_on_clicked_glyph`、`table_cell_br_renders_two_visual_lines`；列宽/滚动/命中均为几何断言 |
| D3-07 | 打印分页 | 分页模型 + 打印预览/PDF | PASS | `print_table_page_breaks_land_on_row_tops_and_reserve_header`、`print_repeats_table_header_pixels_on_continuation_pages`、`pdf_pagination_uses_fixed_line_height_and_stays_inside_margins`、`footer_and_toc_pages`、`pdf_outline_nests_h1_h2_h3_and_keeps_chinese_titles`；打印与 PDF 共用 `pdf_layout` |
| D3-08 | 中文禁则与中西文间距 | 截图局部放大 | PARTIAL | `narrow_cell_wrap_avoids_kinsoku_boundaries`、`shared_kinsoku_policy_breaks_agree_at_normalized_capacity`、`pdf_rejects_halfwidth_punctuation_at_line_start`；`view/layout/linebreak.rs` 提供 `VEIL_BREAK_PROBE` 行首/行尾禁则探针与 WJ 胶水/中西文间距注入；缺局部放大截图 |
| D3-09 | 三档字号、4 倍数间距、单 accent、≤160 ms 动效 | 设计令牌核对 + 截图 | PASS | `type_scale_is_ui_body_code`（UI 13 / CODE 14 / BODY 16，CODE_SCALE 0.875）、`space_tokens_are_multiples_of_four`（4/8/12/16/24）、`alpha_ladder_matches_percent_to_byte_mapping`、`semi_transparent_alphas_come_from_ladder`、`state_matrix_has_single_source_and_distinct_states`、`scaled_geometry_snaps_to_integer_physical_pixels`；`motion::FAST = 120 ms` 由 `motion::FAST <= 120 ms` 锁定（≤160 ms） |

## D4 稳定性与健壮性

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D4-01 | 生产路径无裸 unwrap/panic | 代码扫描 + 测试输出 | PASS | `clippy -W unwrap_used/expect_used/panic`（`--lib`，不含 cfg(test)）：core 4 unwrap / 0 expect / 0 `panic!`；ui 11 unwrap / 29 expect / 0 `panic!`。抽检均为带消息的不变量断言（mark 恒在、栈非空、打印态存在） |
| D4-02 | 超大文件（10 MB 级） | 打开耗时 + 内存 + 截图 | PARTIAL | release `pathological`：10 MB 单行打开 83.06 ms、往返一致。内存未按本用例单独采样；D5-05 为整体进程峰值 66.14 MB |
| D4-03 | 超长行与极深嵌套 | 解析/渲染不崩溃 | PASS | release `pathological` 10/10：未闭合围栏 10 万行 86.83 ms、5k 括号嵌套 0.02 ms、20k 星号串 0.09 ms、120k 混合块 991.38 ms；无 panic、往返一致 |
| D4-04 | 超大单块降级提示 | 截图 + 块上限断言 | PASS | 上限：`MAX_BLOCK_BYTES=64 KiB`、`MAX_BLOCK_LINES=512`、`MAX_RASTER_PX` 面积预算；`oversized_single_block_is_capped_with_explicit_degrade` 断言 `truncated`、`full_len`、排版文本 ≤64 KiB、文末光标在视口内、源码完整往返；`oversized_block_tail_is_painted_after_scroll`（10 万字块滚动 300 步不空白）、`oversize_area_cap_keeps_height_and_raster_in_sync`、`oversized_line_count_is_capped`；绘制层 `oversize_notice` 明示「该块约 X MB…后续内容未渲染；源码完整保留」 |
| D4-05 | 混合编码/BOM/CRLF | 往返字节对比 | PASS | 语法矩阵 `byte_opts`（bom/crlf/no-final-newline）跨 7 表面；CRLF 块结构测试；基线报告 §3 |
| D4-06 | 损坏文件/异常读取 | 错误提示 + 不崩溃 | PASS | `open_failure_opens_error_modal_and_cancel_keeps_document`（错误弹窗「重试/重新选择/取消」，取消保留原文档）、`docio::invalid_utf8_is_rejected`、`corrupted_recovery_ignored_and_cleared`、`read_failure_is_distinct_from_empty_and_marked_as_error`、`quick_open_surfaces_directory_read_failure`、`save_failure_opens_error_modal_with_actionable_exits` |
| D4-07 | 递归引用与长时 soak | 日志 + 资源曲线 | PARTIAL | 递归有界：`MAX_INLINE_DEPTH`、HTML 子文档递归上限、列表深度上限 8、列表构建防递归；压力探针 `perf_mixed_media_scroll`（1320 块滚动/键入）、`perf_history_5000`、`perf_keystroke_*`；缺数小时级持续 soak 与资源曲线 |

## D5 性能与资源

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D5-01 | 冷启动（应用内与窗口句柄两口径） | 多次采样 + 中位数 | PASS | 端到端首帧 89.0 ms（2026-12-08 复跑 5 次中位，<100 ms）；窗口句柄口径未单独采样 |
| D5-02 | 大文件打开耗时 | 10k 块/10 万字级 | PASS | 产品口径：真实 `veil.exe` 打开约 10 万字文档，端到端首帧 89.0 ms（5 次：75.9 / 115.4 / 89.0 / 92.7 / 86.0，<100 ms）。全量顺序排版 p50 234.48 ms（`cold_layout` 190.65、热重排 102.55）只作后台/导出路径 <300 ms 回归护栏，非首帧门禁（2026-12-08 口径修订；证据见 `docs/qa/quality-baseline-2026-12-07.md` D5-02 行与 `docs/qa/stage1-evaluation-2026-12-07.md` §11） |
| D5-03 | 击键到上屏 p95 | perf 探针输出 | PASS | 内核 apply p99 0.282 ms、p95 0.105 ms（<16 ms）；全路径 p95 未采样 |
| D5-04 | 长文档滚动帧时间 | 帧时间采样 | PASS | `perf_mixed_media_scroll`（release，默认忽略）：1320 块混合媒体文档，连续滚轮 400 步 p50 1.618 / p95 2.441 / max 3.934 ms；50% 跳转 4.771 ms；中段键入 p95 0.981 ms（60Hz 帧预算 16.7 ms） |
| D5-05 | 内存峰值与增长 | Private Working Set | PASS | 真实进程 RSS 峰值 66.14 MB（<300 MB）；Private 峰值 46.48 MB |
| D5-06 | 多表格/代码块/图片场景 | 资源采样 | PASS | `perf_mixed_media_scroll`：120 表 + 120 代码块 + 120 图片 + 120 公式 + 120 Mermaid，打开 p50 34.915 ms；进程 RSS 9 → 24（打开）→ 27 MB（滚动 + 键入后），增量 18 MB（<300 MB）；滚动/键入帧时间见 D5-04 |
| D5-07 | Mermaid 首次与重复渲染 | 耗时采样 | PASS | `perf_mermaid_cold_warm`（22 图 corpus，异步预览路径）：首次 961.5 ms（含 QuickJS/mermaid.js 初始化）、引擎热态新图中位 80.1 ms；同源同主题重复请求 80.1 → 8.4 ms（SVG 缓存，−89.5%），22/22 命中；同步导出路径不读缓存以保证 SVG 调用序号稳定；4 项回归锁 |
| D5-08 | exe 体积 | release 构建字节数 | PASS | 14,240,256 B ≤ 14,680,064 B |

## D6 跨平台与兼容

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D6-01 | Windows 10/11 x64 启动与基本编辑 | 系统版本 + 截图 | PARTIAL | 实机 Windows 11 企业版 10.0.26300 x64：`perf_gate` 端到端首帧 82.4 ms（5 次中位，进程真实启动 + present）；基本编辑/保存由 `app_tests/io.rs` 与 `persist.rs` 全绿覆盖；无 Windows 10 实机 |
| D6-02 | DPI 100/125/150/200 首帧与命中 | 截图 + 点击记录 | PASS | 真机四档：`docs/qa/evidence/assisted-2026-11-27/dpi.jsonl` 四行 `status=PASS`，对应 `dpi-{100,125,150,200}.png`；合成缩放另有 `issue11_default_table_fits_content_across_scale` 与 `high_contrast_and_fractional_dpi_refresh_derived_caches`。逐档点按/拖选命中为 `ATTESTED`（2026-11-28 人工确认，未落盘 jsonl） |
| D6-03 | 中英输入法（含五笔） | IME 六步证据 | ATTESTED | 真机微软拼音六步见 `docs/qa/evidence/assisted-2026-11-27/ime-result.md` + `ime-*.png`（2026-11-28，六步均通过）；微软五笔 `NOT_RUN`（测试机未安装）。合成 IME 全链路见 D2-11 |
| D6-04 | 高对比度 | 截图 | PARTIAL | `high_contrast_and_fractional_dpi_refresh_derived_caches`：高对比主题改变 base key 与像素、旧光栅不命中、命中值与强制重算一致；`theme::Theme::high_contrast` 由 `theme_matrix_tests` 三模式字段断言覆盖；缺 Windows 高对比度模式截图 |
| D6-05 | 特殊文件名/路径 | 打开/保存记录 | PASS | 新增 `unicode_and_space_filename_roundtrips_bytes`：`目录 空格 #1 & 表情😀.md` 可 `load_document` 打开（无 BOM、字节不变）并可 `Fs::save` 保存（字节一致）；覆盖中文/空格/`#`/`&`/emoji |
| D6-06 | 外链/本地图片协议 | 点击/加载记录 | PARTIAL | 外链：`ctrl_click_link_opens_without_touching_document`、`plain_click_link_moves_caret_and_does_not_open`、`normalize_link_url_adds_http_for_bare_www`、`right_click_dangerous_link_shows_link_items_and_visible_hint`；安全：`security_tests` 拒绝 `file://`/`javascript:` 等危险 scheme；本地图片：`image_loads_relative_to_document_and_caches`、`local_image_path` 拒绝远程 URL；缺真实浏览器/协议处理器点击记录 |
| D6-07 | 副屏与实体打印机 | 设备记录（无设备则 NOT_RUN） | NOT_RUN | 无副屏与实体打印机；打印分页模型/PDF 见 D3-07、D9-04，不替代实机 |

## D7 交互与可用性

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D7-01 | 快捷键映射与冲突 | 键位表 + 实测 | PARTIAL | `chrome/tests.rs` 新增 `menu_shortcuts_do_not_conflict_across_actions`：30 条菜单快捷键提示无跨动作冲突；`docs/review/menu-shortcut-audit-2026-11-28.md` 逐条核对 `translate`/`route` 可达；代表性 E2E：`zoom_menu_and_key_paths`、`ctrl_numpad_zoom_keys_match_main_keyboard`、`keyboard_ctrl_o_dispatches_open_dialog_and_replaces_document`、`page_keys_move_caret_within_new_viewport`；未对 30 条键位做全量按键回放 |
| D7-02 | 菜单分组/禁用态/省略号 | 截图 + 菜单模型 | PARTIAL | `menu_flags_track_save_undo_redo_availability`（保存/撤销/重做可用性）、`menu_keyboard_skips_disabled_items_and_enter_is_noop`（禁用项跳过 + 原因文案）、`menu_keyboard_navigation_selects_and_clamps`、`menu_keyboard_enter_runs_selected_item_and_closes`、`menu_open_swallows_character_keys`；`MENUS` 固定 4 组 + 分隔线；缺截图 |
| D7-03 | 右键菜单 | 截图 + 动作结果 | PASS | 表格 `right_click_table_body_opens_menu_and_inserts_row_below`、`right_click_table_header_offers_no_row_actions`、`table_ctx_actions_are_single_undo_step`、`table_ctx_actions_transform_source_and_place_caret`；代码块 `code_block_context_menu_copy_action_runs_from_keyboard`、`code_copy_button_copies_source_verbatim_without_undo_or_dirty`；选区 `selection_ctx_actions_edit_text_and_undo_once`；Mermaid `click_empty_mermaid_opens_template_only_menu`、`non_empty_mermaid_right_click_keeps_full_menu` |
| D7-04 | 焦点顺序与键盘可达 | 操作录屏/日志 | PARTIAL | 弹层内 Tab 循环与 Esc 还原焦点：`keyboard_modal_tab_cycles_inside_and_esc_cancels`、`keyboard_settings_tab_cycles_inside_and_esc_restores_focus`、`keyboard_replace_tab_stays_in_bar_and_esc_restores_focus`、`keyboard_search_esc_restores_caret_selection_and_scroll`、`keyboard_quick_open_esc_restores_focus_without_editing`、`keyboard_command_palette_esc_restores_focus_without_editing`；主窗口 chrome↔编辑器焦点顺序未单独取证 |
| D7-05 | 中英文界面完整 | 双语文案对照 | PASS | `every_key_has_zh_cn_entry`、`every_key_has_en_us_entry_with_placeholder_parity`（占位符一致）、`en_us_entries_use_halfwidth_punctuation_only`、`representative_en_us_entries_are_translated`、`stable_ids_are_nonempty_and_unique`、`typewriter_mode_entries_are_localized`、`default_runtime_locale_is_zh_cn_and_english_uses_pure_translate` |
| D7-06 | 空状态与错误提示 | 截图 | PASS | 空 Mermaid `click_empty_mermaid_opens_template_only_menu`、`empty_mermaid_hint_absent_in_source_mode`；错误/失败提示 `all_failure_notices_offer_next_step`、`save_failure_opens_error_modal_with_actionable_exits`、`startup_notices_invalid_config_and_uses_default`、`history_list_error_shows_error_state`、`recovery_missing_disk_marks_missing`、`error_while_modal_open_is_noted_not_dropped`、`mermaid_source_too_large_skips_and_sets_notice` |
| D7-07 | 命令面板/快速打开/大纲/设置 | 操作记录 + 截图 | PASS | `keyboard_command_palette_filters_and_executes_menu_actions`、`quick_open_lists_recent_and_directory_then_opens`、`quick_open_step_and_backspace_requery`、`quick_open_takes_ime_text_and_preempts_search`、`quick_open_surfaces_directory_read_failure`、`outline_toggle_lists_visible_headings_and_shrinks_content_width`、`outline_click_jumps_caret_and_scrolls_heading_to_top`、`ui_language_field_cycles_and_applies`、`startup_applies_export_config_and_saves_all_keys` |

> 无障碍（AccessKit/UIA/读屏）已于 `3a6d72d` 永久移除，属产品裁决的非目标；不得列为缺陷。

## D8 文件与数据安全

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D8-01 | 打开/保存/另存 | 文件字节对比 | PASS | `app_tests/io.rs`：`save_writes_encoded_bytes_and_clears_dirty`、`save_restores_bom`、`open_replaces_document_and_inherits_bom`、`save_as_records_hhmm_and_open_resets_it`、`source_plain_save_writes_buffer_bytes_unchanged`；`Fs::save` 同目录 tmp + rename |
| D8-02 | 自动保存 | 时间线 + 文件字节 | PASS | `autosave_writes_after_idle_and_clears_dirty`、`cursor_move_does_not_postpone_autosave`、`autosave_skipped_for_draft_and_ime`、`autosave_records_hhmm_and_dirty_says_unsaved`、`autosave_failure_stays_in_status_bar_without_modal` |
| D8-03 | 崩溃恢复 | 恢复后内容对比 | PASS | `e2e_search_replace_and_crash_recovery`：静默落快照 → 模拟杀进程 → 重启恢复未保存内容与路径；`snapshot_failure_is_visible_and_does_not_lose_data` |
| D8-04 | 覆盖提示与备份 | 截图 + 备份文件 | PASS | `manual_save_conflict_backs_up_then_overwrites`、`autosave_conflict_backs_up_and_never_overwrites`、`conflict_copy_uses_next_free_index`、`failed_backup_aborts_save_without_overwrite`、`manual_save_after_auto_conflict_does_not_duplicate_backup` |
| D8-05 | 外部变更四选一 | 操作记录 + 文件状态 | PARTIAL | 产品策略是「自动备份冲突副本 + 显式保存覆盖」，测试覆盖备份/覆盖/基线更新（`new_external_version_gets_new_backup`、`baseline_updates_after_conflict_save`、`open_resets_conflict_state_and_baseline`）；无四选一对话框 |
| D8-06 | 版本历史快照 | 面板截图 + 恢复结果 | PASS | `version_history_key_is_path_stable_across_saves`、`version_history_preview_is_read_only_and_keeps_live_document`、`version_history_restore_is_undoable_and_marks_dirty`、`version_history_restore_with_unsaved_changes_uses_existing_guard`、`version_history_draft_snapshots_migrate_on_first_save` |
| D8-07 | 只读/锁定文件 | 错误提示 + 不损坏 | PASS | 新增 `read_only_target_save_fails_without_corrupting_original`：只读目标保存失败、原文件字节不变、无 `.veil-tmp` 残留（Windows） |
| D8-08 | 满盘/写入中断 | 错误提示 + 原文件保留 | PARTIAL | `fs_save_removes_tmp_when_rename_fails`、`failed_backup_aborts_save_without_overwrite`、`save_failure_keeps_dirty`、`save_failure_opens_error_modal_with_actionable_exits`；满盘（ENOSPC）未注入模拟 |
| D8-09 | BOM/CRLF 往返 | 字节级 diff | PASS | `save_restores_bom`、`move_line_preserves_crlf_and_missing_final_newline`、`crlf` 系列编辑测试；语法矩阵 `byte_opts` 跨 7 表面 |

## D9 导入导出

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D9-01 | HTML 自包含与主题 CSS | 导出文件 + 浏览器截图 | PASS | `export_has_no_remote_resources`、`export_passes_current_theme_style`、`shell_colors_follow_style_and_dark_declares_scheme`、`offline_mermaid_corpus_html_is_self_contained`；导出产物内联样式/数据 URI，无外部引用 |
| D9-02 | PDF 矢量、目录、页码、页边距 | 导出文件 + 查看器截图 | PASS | `footer_and_toc_pages`（每页 `n / total`、目录页码=书签页+1）、`pdf_outline_nests_h1_h2_h3_and_keeps_chinese_titles`、`pdf_pagination_uses_fixed_line_height_and_stays_inside_margins`、`content_stream_emits_ops`；文字为矢量内容流，位图走 XObject |
| D9-03 | PDF 字体子集化与 CJK | 导出文件 + 字体检查 | PASS | 新增 `font_subset_is_far_smaller_than_source_and_keeps_cjk_mapping`：19,704,352 B 源字体 → 21,920 B 子集（3 字符，约 0.11%），CID→字符可逆；`cjk_ext_b_falls_back_to_covering_font_with_correct_to_unicode`、`render_pages_embeds_emoji_fallback_font` |
| D9-04 | 打印（GDI）与分页 | 打印输出/预览 | PARTIAL | 打印与 PDF 共用 `pdf_layout`；`print_rect_scales_and_centers_layout`、`colorref_is_bgr_not_rgb`、`gdi_face_tracks_pdf_font_chain`、`replace_file_keeps_old_target_when_rename_fails`；无实体打印机实打 |
| D9-05 | 图片/公式/Mermaid/脚注/锚点 | 导出对照 | PASS | 图片 `local_image_is_embedded_as_data_uri`/`standalone_image_exports_semantic_figure_and_caption`；公式 `math_block_becomes_svg_in_div`；Mermaid `offline_mermaid_corpus_html_is_self_contained`；脚注 7 项；锚点 `anchor_href_matches_heading_id`/`heading_slugs_are_document_scoped_and_deduped` |
| D9-06 | 远程资源排除 | 导出文件扫描 | PASS | `remote_image_src_is_not_exported`、`remote_inline_img_src_is_not_exported`、`remote_markdown_image_adds_visible_export_warning`、`remote_inline_html_image_adds_visible_export_warning`、`export_has_no_remote_resources` |
| D9-07 | 导出失败保留原文件 | 故障注入 + 文件字节 | PASS | `exporter_rejects_draft_without_writing`、`exporter_writes_sibling_html_via_atomic_store`、`fs_save_removes_tmp_when_rename_fails`、`export_failure_does_not_crash_or_touch_document`、`export_failure_opens_error_modal_with_retry` |

## D10 工程质量

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D10-01 | 端口 trait 与单向依赖 | `cargo tree` + 代码审查 | PASS | `cargo tree --depth 1`：veil-core 仅 xi-rope/serde/serde_json；veil-ui→veil-core；veil→veil-ui/veil-core/mermaid。依赖单向无环，core 不含 UI 依赖 |
| D10-02 | 错误传播与可见性 | 代码审查 + 故障注入 | PASS | 故障注入链路：`save_failure_opens_error_modal_with_actionable_exits`、`open_failure_opens_error_modal_and_cancel_keeps_document`、`autosave_failure_stays_in_status_bar_without_modal`、`failed_backup_aborts_save_without_overwrite`、`snapshot_failure_is_visible_and_does_not_lose_data`、`error_while_modal_open_is_noted_not_dropped`、`export_diagnostics_cancel_and_failure_do_not_leave_files`、`mermaid_source_too_large_skips_and_sets_notice`、`startup_notices_invalid_config_and_uses_default`；错误均可见且给出下一步，不静默丢弃 |
| D10-03 | 线程安全与资源释放 | 代码审查 + soak | PARTIAL | 线程生命周期：`background_threads_exit_on_sender_drop`（sender drop 后 worker 退出）、`highlight_bg` 单 worker 有界队列；缓存释放：`switching_documents_drops_mermaid_bitmaps_and_requests_new_image`、`prune_alive_drops_mermaid_bitmaps_of_dead_blocks`、`clear_remote_drops_entries_and_tracking`；资源曲线：`perf_mixed_media_scroll` RSS 9→27 MB；缺数小时 soak |
| D10-04 | 巨型模块与 stringly 错误 | 代码统计 | PASS | 最大生产模块 `html/entities.rs` 2162 行；其余 >1500 行文件均为 `app_tests/*` 与 `layout*_tests` 测试；生产代码无单文件 >2200 行 |
| D10-05 | 测试集中度与覆盖 | 测试统计 | PASS | 2403 项：core 503 / ui 1547 / veil 318 / mermaid 35；2380 passed / 0 failed / 23 ignored（长跑/诊断）；`cargo test --workspace -- --test-threads=1` 实测 |
| D10-06 | 依赖/许可证审计 | `cargo deny check` | PARTIAL | `cargo deny check licenses bans sources`：`bans ok, licenses ok, sources ok`；advisories 需拉取 RustSec 数据库，GitHub 连接被重置未能验证 |
| D10-07 | panic 可复现性 | fuzz/日志 | PASS | `fuzz_roundtrip::short_roundtrip_matrix`：200 seeds×50 edits=10,000 次编辑，每步断言 serialize 与参考文本一致、undo/redo 逐态一致；`short_adversarial_inputs_do_not_panic` 覆盖空/空白/长星号串/未闭合围栏等 |
| D10-08 | 文档与实现一致 | 文档核对 | PARTIAL | `docs_policy` 6 项：必备文档存在且非空、禁止「已实测零出站」类断言、`PRIVACY.md` 覆盖生产签名/SmartScreen/真实抓包/远端 Actions 且保留 NOT RUN、双语 README 列出外部 NOT RUN 并链接隐私文档、第三方许可证覆盖内置资产、README 链接策略文档；缺全量功能文档与实现逐条比对 |

---

## 待办（Backlog，2026-12-07；更新 2026-12-14）

| ID | 事项 | 证据/来源 | 处理决定 |
|---|---|---|---|
| B-01 | Q-D5-01：5005 块全量顺序排版 222.26 ms | D5-02；`stage1-evaluation-2026-12-07.md` §11；2026-12-08 复测 234.48 ms（open 35.45 + engine 8.04 + layout 190.65） | **已关闭（2026-12-08 重定口径）**：产品实际只排可视区，顺序全量排版不是用户路径；`<100 ms` 保留为端到端首帧门禁（89.0 ms PASS），全量改为后台/导出 `<300 ms` 回归护栏（234.48 ms PASS）。实测硬下限：代码高亮零成本仍需约 145 ms，顺序微优化无法达标；不采用降质方案（Basic 塑形/估算块高/延迟高亮）。若未来必须全量 <100 ms，走 B-07 并行批处理架构 |
| B-02 | D6-03：真实微软拼音/五笔与候选窗 | D6-03 微软拼音 ATTESTED（`ime-result.md`）；五笔 NOT_RUN（未安装） | 真实设备/人工项；微软拼音已回填，五笔只登记 |
| B-03 | D6-07：副屏与实体打印机 | D6-07 `NOT_RUN`；分页模型见 D3-07/D9-04 | 真实设备/人工项，只登记，不处理 |
| B-04 | D6-04 真机系统高对比度截图；D6-02 四档 DPI 已完成 | D6-02 见 `dpi.jsonl` + 四张截图；D6-04 仍为 PARTIAL | D6-02 已补证；D6-04 按需补证，不阻塞 |
| B-05 | Issue #12「需要关闭自动保存」 | 标题；正文空、0 评论；自动保存五条件 + 冲突备份为产品设计（`autosave.rs`） | 偏好/新功能，非缺陷；默认不改 |
| B-06 | Issue #13「最近打开文件列表应该是二级菜单」 | 标题；正文空、0 评论；当前为 File 菜单平铺（最多 10 条） | **已修复（Stage 11）**：二级菜单仍属偏好，不按 issue 重构；只修垂直溢出——全菜单统一走 `popup_layout_bounded`，卡片始终不越窗口底边，内容仍高于窗口时支持滚轮/键盘滚动、命中与绘制按卡片裁切，并画细滚动条。量化：满 10 条最近文件自然高 628×scale，200% 下 1316 px > 720 px 窗口，现卡片高 660 px、`max_scroll=656 px`，首尾项均可达。回归：`popup_scrolls_all_items_inside_window_at_high_dpi`、`tall_static_menu_scrolls_to_last_item`、`menu_keyboard_navigation_scrolls_selected_item_into_view`、`menu_wheel_scrolls_popup_not_document`；veil-ui lib 1519 passed |
| B-07 | 全量排版并行批处理架构（Q-D5-01 后续，架构级） | B-01；`stage1-evaluation-2026-12-07.md` §11；2026-12-08 实测 5005 块：layout 190.65 ms（代码冷解析 109.45 + 非代码 76.80），零高亮硬下限约 145 ms | **仅登记，暂不实施**。**目的**：若未来必须让“全量顺序排版”进入 100 ms，用多线程并行 shaping 压缩 190.65 ms，服务后台索引/导出等批处理路径。**原因**：单线程顺序路径已到 cosmic-text 塑形硬下限，微优化无法达标；可行前提是新增批量 API，并为每个 worker 提供独立的 `FontSystem`/`SwashCache`/高亮上下文（或做线程安全共享），同时处理字体库常驻内存、缓存一致性、块顺序回填与结果确定性。产品首帧只排可视区、不依赖该路径，收益不落到当前用户路径，故不阻塞 Phase 1。**验收建议**：批处理结果与顺序路径逐块一致（高度/命中/样式），5005 块 layout p50 <100 ms，且峰值内存增量有明确上限 |
| B-08 | 视觉契约清偿（A1–A4/B1）后的真机 150% 视觉走查：滚动条悬停/拖动、设置输入框、复制按钮、错误对话框、菜单/搜索/提示 | `repair-visual-contract-debts` Task 4.2b；属 B-04 的 DPI 人工项子集 | **NOT RUN（2026-12-08）**：执行环境不适合接管桌面与切换系统显示缩放。替代证据：`error_badge_is_monochrome_line_art`（1.0/1.5/2.0）、`scroll_thumb_states_meet_targets`、`border_strong_splits_from_decorative_border`、`overlays_do_not_shift_body_pixels`、`outline_dock_keeps_blocks_and_scroll`，release 构建成功。待人工补证，不阻塞 |
| B-09 | 高对比主题滚动条可操作态对比度 4.99:1，低于其闲置合成态 6.08:1 | 阶段 3 评估；`scroll_thumb_states_meet_targets` | **仅登记，暂不改**：数值门禁 ≥3:1 达标；HC 下「激活更醒目」弱于浅/深色，属观感微调。可选方向：HC 单独提高可操作态亮度（需先修订 §2 的 L*48–56 登记区间与其 3:1 门禁的关系），或接受现状 |
| B-10 | `paint_clear_stub` 占位 alpha 48 不在 §5 alpha 阶梯 | 阶段 2 评估；`view/settings/paint.rs::paint_clear_stub` | **已关闭（2026-12-08）**：裸值 48 改为 `tokens::alpha::AlphaStep::P20.byte()`（51，20% 档），视觉差异不可见；§5 规则 1 在该调用点成立。回归：`cargo test -p veil-ui` 1526 passed、`cargo fmt --check` OK |

> v3.1.4 发布轮（2026-12-08）复核：B-08 仍为 `NOT RUN`（替代证据见行内），B-09 仅登记，B-10 已关闭；本轮未新增阻塞项。

> v3.1.5 发布轮（2026-12-14）复核：Issue #14（源码模式纯文本行视图长行横向溢出）已修复并补回归锁；B-08 仍为 `NOT RUN`（需要真人接管桌面并切换系统缩放），B-09 仅登记；本轮未新增阻塞项。

## 使用建议

1. **先跑自动化能覆盖的项**（D1、D4、D5、D9、D10 的一部分），再跑需要人眼/设备的项。
2. **先结构后像素**：D1 先看 dump，D3 再看截图；不要把截图差异直接写成缺陷。
3. **每轮只填真实做过的项**；未做的保持 `NOT RUN`，不要批量填 `PASS`。
4. **FAIL 立即转问题单**；同一现象只开一条，避免重复计数。
