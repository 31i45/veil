# Veil 十维质量审计清单

> 依据：[quality-audit-benchmark-plan.md](../review/quality-audit-benchmark-plan.md)
> 用途：Agent 与人工共用的可执行检查表；不替代问题单，只负责「查什么、要什么证据、当前状态」。
> 状态只允许：`PASS` / `FAIL` / `NOT RUN` / `N/A`。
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
| D2-01 | 光标定位与跨行移动 | 光标坐标日志 | NOT RUN | |
| D2-02 | 选区创建、扩展、收缩 | 选区状态日志 | NOT RUN | |
| D2-03 | 回车续列表/退列表 | 操作前后源码 | NOT RUN | |
| D2-04 | Tab/Shift+Tab、Ctrl+Enter（表格） | 操作前后源码 + 截图 | NOT RUN | |
| D2-05 | Backspace 退语法 | 操作前后源码 | NOT RUN | |
| D2-06 | 标记进出与光标不跳 | 分步截图 + 光标日志 | NOT RUN | |
| D2-07 | 撤销/重做与字节预算 | 撤销栈深度 + 源码 | NOT RUN | |
| D2-08 | 粘贴纯文本/HTML/图片 | 源码 + 资产目录 | NOT RUN | |
| D2-09 | 拖拽插入 | 源码 + 资产目录 | NOT RUN | |
| D2-10 | 自动配对与包裹选区 | 操作前后源码 | NOT RUN | |
| D2-11 | IME preedit/commit/候选框跟随 | 截图 + 日志 | NOT RUN | |
| D2-12 | 行内格式边界与部分加粗/斜体 | 源码 + 截图 | NOT RUN | |

## D3 视觉与排版

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D3-01 | 浅色/深色主题一致性 | 双主题截图 | NOT RUN | |
| D3-02 | 字体回退（雅黑/Consolas） | 字体版本 + 截图 | NOT RUN | |
| D3-03 | 行高/段距/缩进/标题权重 | 几何 dump 或像素测量 | PARTIAL | `layout_tests`：空文本行高、有序号宽度增长行高不变、视觉行行高=图高（100 px）等几何断言；字号/间距令牌与标题权重待截图 |
| D3-04 | 行长上限与居中 | 多宽度截图（1440/1920/2560） | PARTIAL | `long_cjk_caption_wraps_within_content_width`、`narrow_width_wrap_keeps_single_placement` 断言行长上限与单次换行；多窗口宽度视觉待截图 |
| D3-05 | 代码块配色与对比度 | 对比度比值 + 截图 | NOT RUN | |
| D3-06 | 表格布局与列宽 | 截图 + 几何数据 | NOT RUN | |
| D3-07 | 打印分页 | 分页模型 + 打印预览/PDF | NOT RUN | |
| D3-08 | 中文禁则与中西文间距 | 截图局部放大 | NOT RUN | |
| D3-09 | 三档字号、4 倍数间距、单 accent、≤160 ms 动效 | 设计令牌核对 + 截图 | NOT RUN | |

## D4 稳定性与健壮性

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D4-01 | 生产路径无裸 unwrap/panic | 代码扫描 + 测试输出 | PASS | `clippy -W unwrap_used/expect_used/panic`（`--lib`，不含 cfg(test)）：core 4 unwrap / 0 expect / 0 `panic!`；ui 11 unwrap / 29 expect / 0 `panic!`。抽检均为带消息的不变量断言（mark 恒在、栈非空、打印态存在） |
| D4-02 | 超大文件（10 MB 级） | 打开耗时 + 内存 + 截图 | PARTIAL | release `pathological`：10 MB 单行打开 83.06 ms、往返一致。内存未按本用例单独采样；D5-05 为整体进程峰值 66.14 MB |
| D4-03 | 超长行与极深嵌套 | 解析/渲染不崩溃 | PASS | release `pathological` 10/10：未闭合围栏 10 万行 86.83 ms、5k 括号嵌套 0.02 ms、20k 星号串 0.09 ms、120k 混合块 991.38 ms；无 panic、往返一致 |
| D4-04 | 超大单块降级提示 | 截图 + 块上限断言 | NOT RUN | |
| D4-05 | 混合编码/BOM/CRLF | 往返字节对比 | PASS | 语法矩阵 `byte_opts`（bom/crlf/no-final-newline）跨 7 表面；CRLF 块结构测试；基线报告 §3 |
| D4-06 | 损坏文件/异常读取 | 错误提示 + 不崩溃 | NOT RUN | |
| D4-07 | 递归引用与长时 soak | 日志 + 资源曲线 | NOT RUN | |

## D5 性能与资源

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D5-01 | 冷启动（应用内与窗口句柄两口径） | 多次采样 + 中位数 | PASS | 端到端首帧 82.4 ms（Stage 4 复跑 5 次中位，<100 ms）；窗口句柄口径未单独采样 |
| D5-02 | 大文件打开耗时 | 10k 块/10 万字级 | FAIL | 5005 块 / 128,535 字符全量排版 p50 222.26 ms（`cold_layout` 177.75 ms、热重排 103.79 ms），内部门禁 <100 ms；Stage 3 已把 `cold_layout` 231.71→185.57 ms、热重排 191→108 ms，归因见 `stage1-evaluation-2026-12-07.md` §11；问题单 Q-D5-01 |
| D5-03 | 击键到上屏 p95 | perf 探针输出 | PASS | 内核 apply p99 0.282 ms、p95 0.105 ms（<16 ms）；全路径 p95 未采样 |
| D5-04 | 长文档滚动帧时间 | 帧时间采样 | PASS | `perf_mixed_media_scroll`（release，默认忽略）：1320 块混合媒体文档，连续滚轮 400 步 p50 1.618 / p95 2.441 / max 3.934 ms；50% 跳转 4.771 ms；中段键入 p95 0.981 ms（60Hz 帧预算 16.7 ms） |
| D5-05 | 内存峰值与增长 | Private Working Set | PASS | 真实进程 RSS 峰值 66.14 MB（<300 MB）；Private 峰值 46.48 MB |
| D5-06 | 多表格/代码块/图片场景 | 资源采样 | PASS | `perf_mixed_media_scroll`：120 表 + 120 代码块 + 120 图片 + 120 公式 + 120 Mermaid，打开 p50 34.915 ms；进程 RSS 9 → 24（打开）→ 27 MB（滚动 + 键入后），增量 18 MB（<300 MB）；滚动/键入帧时间见 D5-04 |
| D5-07 | Mermaid 首次与重复渲染 | 耗时采样 | PASS | `perf_mermaid_cold_warm`（22 图 corpus，异步预览路径）：首次 961.5 ms（含 QuickJS/mermaid.js 初始化）、引擎热态新图中位 80.1 ms；同源同主题重复请求 80.1 → 8.4 ms（SVG 缓存，−89.5%），22/22 命中；同步导出路径不读缓存以保证 SVG 调用序号稳定；4 项回归锁 |
| D5-08 | exe 体积 | release 构建字节数 | PASS | 14,240,256 B ≤ 14,680,064 B |

## D6 跨平台与兼容

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D6-01 | Windows 10/11 x64 启动与基本编辑 | 系统版本 + 截图 | NOT RUN | |
| D6-02 | DPI 100/125/150/200 首帧与命中 | 截图 + 点击记录 | NOT RUN | |
| D6-03 | 中英输入法（含五笔） | IME 六步证据 | NOT RUN | |
| D6-04 | 高对比度 | 截图 | NOT RUN | |
| D6-05 | 特殊文件名/路径 | 打开/保存记录 | NOT RUN | |
| D6-06 | 外链/本地图片协议 | 点击/加载记录 | NOT RUN | |
| D6-07 | 副屏与实体打印机 | 设备记录（无设备则 NOT RUN） | NOT RUN | |

## D7 交互与可用性

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D7-01 | 快捷键映射与冲突 | 键位表 + 实测 | NOT RUN | |
| D7-02 | 菜单分组/禁用态/省略号 | 截图 + 菜单模型 | NOT RUN | |
| D7-03 | 右键菜单 | 截图 + 动作结果 | NOT RUN | |
| D7-04 | 焦点顺序与键盘可达 | 操作录屏/日志 | NOT RUN | |
| D7-05 | 中英文界面完整 | 双语文案对照 | NOT RUN | |
| D7-06 | 空状态与错误提示 | 截图 | NOT RUN | |
| D7-07 | 命令面板/快速打开/大纲/设置 | 操作记录 + 截图 | NOT RUN | |

> 无障碍（AccessKit/UIA/读屏）已于 `3a6d72d` 永久移除，属产品裁决的非目标；不得列为缺陷。

## D8 文件与数据安全

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D8-01 | 打开/保存/另存 | 文件字节对比 | NOT RUN | |
| D8-02 | 自动保存 | 时间线 + 文件字节 | NOT RUN | |
| D8-03 | 崩溃恢复 | 恢复后内容对比 | NOT RUN | |
| D8-04 | 覆盖提示与备份 | 截图 + 备份文件 | NOT RUN | |
| D8-05 | 外部变更四选一 | 操作记录 + 文件状态 | NOT RUN | |
| D8-06 | 版本历史快照 | 面板截图 + 恢复结果 | NOT RUN | |
| D8-07 | 只读/锁定文件 | 错误提示 + 不损坏 | NOT RUN | |
| D8-08 | 满盘/写入中断 | 错误提示 + 原文件保留 | NOT RUN | |
| D8-09 | BOM/CRLF 往返 | 字节级 diff | NOT RUN | |

## D9 导入导出

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D9-01 | HTML 自包含与主题 CSS | 导出文件 + 浏览器截图 | NOT RUN | |
| D9-02 | PDF 矢量、目录、页码、页边距 | 导出文件 + 查看器截图 | NOT RUN | |
| D9-03 | PDF 字体子集化与 CJK | 导出文件 + 字体检查 | NOT RUN | |
| D9-04 | 打印（GDI）与分页 | 打印输出/预览 | NOT RUN | |
| D9-05 | 图片/公式/Mermaid/脚注/锚点 | 导出对照 | NOT RUN | |
| D9-06 | 远程资源排除 | 导出文件扫描 | NOT RUN | |
| D9-07 | 导出失败保留原文件 | 故障注入 + 文件字节 | NOT RUN | |

## D10 工程质量

| ID | 检查项 | 证据要求 | 状态 | 备注 |
|---|---|---|---|---|
| D10-01 | 端口 trait 与单向依赖 | `cargo tree` + 代码审查 | PASS | `cargo tree --depth 1`：veil-core 仅 xi-rope/serde/serde_json；veil-ui→veil-core；veil→veil-ui/veil-core/mermaid。依赖单向无环，core 不含 UI 依赖 |
| D10-02 | 错误传播与可见性 | 代码审查 + 故障注入 | NOT RUN | |
| D10-03 | 线程安全与资源释放 | 代码审查 + soak | NOT RUN | |
| D10-04 | 巨型模块与 stringly 错误 | 代码统计 | PASS | 最大生产模块 `html/entities.rs` 2162 行；其余 >1500 行文件均为 `app_tests/*` 与 `layout*_tests` 测试；生产代码无单文件 >2200 行 |
| D10-05 | 测试集中度与覆盖 | 测试统计 | PASS | 2375 项：core 503 / ui 1530 / veil 310 / mermaid 32；21 ignored（长跑/诊断） |
| D10-06 | 依赖/许可证审计 | `cargo deny check` | PARTIAL | `cargo deny check licenses bans sources`：`bans ok, licenses ok, sources ok`；advisories 需拉取 RustSec 数据库，GitHub 连接被重置未能验证 |
| D10-07 | panic 可复现性 | fuzz/日志 | PASS | `fuzz_roundtrip::short_roundtrip_matrix`：200 seeds×50 edits=10,000 次编辑，每步断言 serialize 与参考文本一致、undo/redo 逐态一致；`short_adversarial_inputs_do_not_panic` 覆盖空/空白/长星号串/未闭合围栏等 |
| D10-08 | 文档与实现一致 | 文档核对 | NOT RUN | |

---

## 使用建议

1. **先跑自动化能覆盖的项**（D1、D4、D5、D9、D10 的一部分），再跑需要人眼/设备的项。
2. **先结构后像素**：D1 先看 dump，D3 再看截图；不要把截图差异直接写成缺陷。
3. **每轮只填真实做过的项**；未做的保持 `NOT RUN`，不要批量填 `PASS`。
4. **FAIL 立即转问题单**；同一现象只开一条，避免重复计数。
