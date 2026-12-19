# Veil

![Veil](icons/veil.ico)

[![Release](https://img.shields.io/github/v/release/31i45/veil?label=release&style=flat-square)](https://github.com/31i45/veil/releases)
[![CI](https://img.shields.io/github/actions/workflow/status/31i45/veil/ci.yml?branch=main&label=CI&style=flat-square)](https://github.com/31i45/veil/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg?style=flat-square)](LICENSE)
[![Platform](https://img.shields.io/badge/platform-Windows%2010%2F11%20%C2%B7%20x64-0078d4.svg?style=flat-square)](https://github.com/31i45/veil/releases)
[![Rust](https://img.shields.io/badge/rust-stable%20%C2%B7%20edition%202021-orange.svg?style=flat-square)](https://www.rust-lang.org/)
[![Build](https://img.shields.io/badge/build-portable%20exe%20%C2%B7%20optional%20installer%20%C2%B7%20offline%20mermaid%20%C2%B7%20no%20telemetry-2ea44f.svg?style=flat-square)](https://github.com/31i45/veil/releases)
[![Stars](https://img.shields.io/github/stars/31i45/veil?style=flat-square)](https://github.com/31i45/veil/stargazers)
[![Forks](https://img.shields.io/github/forks/31i45/veil?style=flat-square)](https://github.com/31i45/veil/network/members)
[![Downloads](https://img.shields.io/github/downloads/31i45/veil/total?style=flat-square)](https://github.com/31i45/veil/releases)

[English](README.md)

当前内部候选：**v3.1.5-rc.1**（unsigned-beta，未发布；见 `docs/facts/status.md`）。

## Veil 的起源

Veil 的灵感来自 Typedown — Typedown 是我最喜欢的 Windows Markdown 编辑器，没有之一，但是它启动需要几十秒到数分钟，每次都让人崩溃。Typedown 是 WinUI 框架实现的应用，冷启动快过你完成一杯咖啡的时间本该是理所当然的事，但现实并非如此。

所以，我决定自己复刻。纯 Rust 实现，无 webview、无 Chromium/WebView2 进程、无需单独安装应用运行时。单文件 exe。历史性能数字保留在[历史测量](#历史测量目标值与结果)，并绑定各自构建、日期与测量口径；它们不是当前 v3.1.5 的复测结果。**单机单用户 · 无后台同步、遥测或更新检查 · 永不协作**。

## 下载与使用

**唯一官方下载来源**是 [github.com/31i45/veil/releases](https://github.com/31i45/veil/releases)。可选择便携 `veil.exe` 或可选的 per-user Inno Setup 安装包 `veil-setup-<version>.exe`。两种形态都无需单独安装应用运行时，也不需要管理员权限；两者仍会使用 Windows 系统组件与系统 DLL。请勿使用镜像站或他人重新上传的二进制。

从**同一个 Release** 下载所选产物及其 SHA-256 侧车文件：便携版为 `veil.exe` 与 `veil.exe.sha256`，安装包为 `veil-setup-<version>.exe` 及其对应侧车文件。把每对文件放到同一目录。以下 PowerShell 示例以便携 exe 为例；核验安装包时替换为相应的文件与侧车文件名：

```powershell
$exe = Join-Path $PWD 'veil.exe'
$sidecar = Join-Path $PWD 'veil.exe.sha256'
$expected = ((Get-Content -LiteralPath $sidecar -Raw).Trim() -split '\s+')[0]
$actual = (Get-FileHash -LiteralPath $exe -Algorithm SHA256).Hash
if ($actual -ne $expected) { throw "SHA-256 不匹配：预期 $expected，实际 $actual" }
"SHA-256 核验通过：$actual"
```

不得拿其他 Release 的侧车文件核验当前产物。当前 `v3.1.5` 发布为 **UNSIGNED（未签名）**。fail-closed 发布门禁由 `release-signing` 变更**同批**提供：两个 patch 都合入后，未配置签名证书会在构建前 `exit 1`，发布前校验 Authenticode。单独应用本 docs patch 时，`release.yml` 仍是旧行为（打印 `UNSIGNED`、`exit 0`、发布前不验签），因此 **fail-closed 尚未生效，不能当作既成事实**。`ALLOW_UNSIGNED_BETA` 不是绕过开关：它只构建测试用 UNSIGNED-BETA 工件，不发布，最终仍以 `exit 1` 结束。v3.1.1 至 v3.1.5 的各次发布均为未签名。自签名开发证书 `CN=Veil Development (Long-term)`（SHA-1 指纹 `86C8793A44EF01EE1633BCF769244894326B4526`；NotAfter `2031-11-23T05:06:11Z`）只在 2026-11-23 的本机流水线验证中使用过，其信任仅限该开发机的当前用户根证书存储，**不构成跨机或生产信任锚**。未签名构建可能触发 SmartScreen。SHA-256 一致只能证明文件字节完整，不能代表发布者信誉。若 Windows 出现警告，请核对官方来源、摘要和发布者信息；有任何不一致就停止运行。不要关闭 SmartScreen 或其他 Windows 安全功能。生产签名计划见[可信发布者与外部验证状态](#可信发布者与外部验证状态)。

### 便携 exe

1. 把 `veil.exe` 放到一个打算长期保留的目录（例如 `%LOCALAPPDATA%\Veil`）。Windows 按路径记录文件关联，之后移动 exe 会让关联失效。
2. 双击运行，或执行 `veil.exe 某个文件.md`。

**升级 / 移除**：用新版本 `veil.exe` 覆盖旧 exe。要移除便携版，若执行过 `/register`，先运行 `veil.exe /unregister`，再删除 exe。替换或删除程序均不会删除 `%APPDATA%\Veil` 下的配置、会话、版本历史与日志；如需备份或清除，请自行处理该目录。

### 可选 per-user 安装包

运行 `veil-setup-<version>.exe` 会把 Veil 安装到 `%LOCALAPPDATA%\Programs\Veil`，无需管理员权限，也不会触发 UAC 提权。开始菜单快捷方式默认创建；桌面快捷方式为可选项，默认不勾选。

- **升级**：直接运行同版本或更新版本的安装包覆盖现有安装，无需先卸载。
- **卸载**：使用 Windows「设置 → 应用 → 安装的应用」（应用和功能）中的标准卸载入口。程序文件与快捷方式会被移除。
- **数据**：覆盖升级与卸载都会保留 `%APPDATA%\Veil` 下的配置、会话、版本历史与日志。如需备份或删除，请自行处理该目录。
- **文件关联**：安装器不注册或接管文件关联。卸载器会在删除程序文件前尝试执行一次 `veil.exe /unregister`，清理你可能通过 `/register` 手动注册的关联。

## 把 .md 文件关联到 Veil

Veil 保持便携：启动路径从不碰注册表。关联需要显式开关，且只写当前用户：

```powershell
veil.exe /register     # 写入当前用户 ProgID + 内嵌文档图标，加入「打开方式」，只填空位
veil.exe /unregister   # 只撤销 /register 创建、且当前值仍属于自己的项
```

应用图标（白页 + 面纱垂坠 V）与 `.md` 文档图标（折页 + M↓）均为 Veil 自绘设计，不使用任何第三方图标资源（包括 Typedown 的图标）。

`/register` 不抢默认应用：只填空位，绝不改写 `UserChoice`。要让 `.md` 双击默认由 Veil 打开，请在「设置 → 应用 → 默认应用」中选择 Veil（Windows 不允许程序自行设为默认）。移动 `veil.exe` 后，在旧路径 `/unregister`、新路径 `/register`；也可以手动关联：

1. 右键任意 `.md` 文件，选择 **打开方式** → **选择其他应用**。
2. 选择 **更多应用** → **在这台电脑上查找其他应用**，选中你的 `veil.exe`。
3. 勾选 **始终使用此应用打开 .md 文件**。

## 架构

四个 crate，依赖方向单向（`veil` → `veil-ui` → `veil-core`；`veil-mermaid-offline` 只依赖 `veil-core`；禁止反向）：

| Crate | 职责 |
|---|---|
| `veil-core` | 纯逻辑内核：文档模型、增量解析、编辑事务。零 GUI、零异步运行时依赖 |
| `veil-ui` | 视图适配器：winit + softbuffer 软件呈现 + cosmic-text 排版。chrome（菜单/状态栏/滚动条）自绘，不引入 egui/GL（ADR-005） |
| `veil-mermaid-offline` | Mermaid 引擎：QuickJS + 固定版本完整 `mermaid.js` + linkedom headless DOM；进程内把图表源码变成 SVG，永不联网 |
| `veil` | 产品层二进制：平台接缝（Windows FFI、配置、剪贴板、文件监听）与功能装配 |

> 2026-11-03 v1 发布前将 `veil-egui` 更名为 `veil-ui`：该 crate 自 ADR-005 起已零 egui 依赖，旧名与事实不符。crate 边界与职责未变。
>
> 只有一个应用二进制 `veil.exe`；可选安装包封装同一个 exe。Mermaid 通过 `veil-mermaid-offline`（QuickJS + 完整 `mermaid.js`）在进程内渲染，图表源码永不离开本机。不再有第二个应用二进制，也没有 `veil-full.exe`：离线引擎是默认 feature，并在首次请求图表时才初始化，没有图表的文档不为它付出任何内存成本。

## 已实现功能

1. 文本编辑：插入/删除/撤销/重做（事务）
2. 增量解析与语义树（脏块局部重同步）
3. 光标与选区：grapheme 边界导航；光标进出 `**bold**` 等标记时展开/收起，光标视觉位置不跳；链接使用主题链接色（浅 `#2B6CB0` / 深 `#7FB4F5`），与正文不同色
4. 文件打开/保存：自动保存、外部修改提示与覆盖前备份
5. 剪贴板：纯文本、HTML→Markdown 转换、截图粘贴落盘（`<文档名>.assets/`，递增命名不覆盖）
6. 块级渲染：表格（网格态 + 活动单元格内直接编辑；活动格显示 Markdown 源码，其余单元格渲染粗体/斜体/删除线/行内代码/链接色并隐藏标记）、公式（latex-rust 纯 Rust 路径）、文档内图片（相对路径 PNG；断链降级为 alt 文本；远程 http/https 图片默认关闭；「视图 → 允许远程图片」是持久开关，开启后，之后打开的文档可按需抓取其远程图片，不再逐次提示；加载失败降级为 alt 占位并在状态栏提示一次）
7. HTML 导出：单文件自包含、无外部资源；内联 CSS 跟随当前浅/深主题（背景、正文、弱化色、链接色、代码底色、边框），深色页面含 `color-scheme: dark`
8. 配置与主题：顶层 `mode` 单键（system/light/dark，兼容旧 `[theme] mode`）、跟随系统外观、深色标题栏/Mica、切换持久化
9. 自绘 chrome：菜单栏（↑/↓ 选择、Enter 执行、Esc 关闭，主菜单与右键菜单一致）、状态栏、滚动条；系统文件对话框（打开/另存为）
10. 写作闭环：中文口径字数统计、专注模式（视图开关、不持久化，启动即回默认）、Ctrl+P 快速打开（最近文件 + 当前目录候选）、Ctrl+Shift+P 命令面板、Ctrl+Alt+P 打印、图片粘贴/拖拽插入
11. 表格编辑：Tab / Shift+Tab 在单元格间导航（末格 Tab 追加一行并落到新行首格），Ctrl+Enter 在表尾追加空行；右键菜单支持上方/下方插入行、插入左列/右列、删除行/删除列，以及列对齐（左/居中/右，仅改写分隔行），每次结构变更一次 undo
12. 代码块语法高亮：`syntect`（fancy-regex，纯 Rust）默认语法集（75 套）；旧有 19 个规范名中 17 个被覆盖（`toml` / `dockerfile` 回退纯文本）。语法集在首次遇到代码块时惰性加载，逐行 `ParseState` 缓存使单字符编辑只重解析受影响的行。块右上角显示语言标签（已支持语言用规范名，未知语言保留 info string 原文，无语言时隐藏）与复制按钮，复制内容为代码原文（不含围栏/语言标记，不修改文档、不产生撤销、不置脏）；键盘/菜单路径：`Ctrl+Shift+C` 复制光标所在代码块；入口在**编辑 → 复制代码块**（光标不在围栏块内时置灰）、命令面板，以及代码块右键菜单首项
13. 源码模式：`Ctrl+/` 全文显示 Markdown 源码（含表格与公式块），切换保持光标与滚动位置；打印/导出始终为渲染模式
14. 导出 PDF：`Ctrl+Shift+E` 或 文件 → 导出 PDF，输出位置由你在保存对话框中确认（重名递增 ` (2)`/` (3)`）；可选目录页、页码、页边距（默认 20 mm），配置写入 `config.toml`。这是唯一的 PDF 出口：原生矢量直出（多级书签 + CJK 字体子集化 + 标题/表格/图片/公式排版），可搜索、可复制。原生导出失败时（缺少中文字体、目标目录不可写、文件被占用、成品过大）保留既有目标文件并显示可操作错误，不会打开打印对话框，也不会生成位图 PDF。要预览最终版面，请导出后用系统 PDF 查看器打开。未保存草稿会先弹保存对话框选定输出位置（取消即中止）。
15. 链接打开：`Ctrl+单击`（鼠标手势，不是新快捷键）http/https/mailto 链接时，交给系统默认浏览器/邮件客户端打开，光标不移动；链接右键菜单首项为「在浏览器中打开」，其后为「复制链接地址」；非白名单协议只提示不打开，除按需抓取文档内远程图片外，Veil 自身不发起网络请求
16. GFM 脚注：支持 `[^id]` 引用与 `[^id]: 内容` 定义。渲染模式下引用显示为链接色编号 `[n]`，定义块隐藏标记、显示「编号 + 内容 + ↩」；编号按全文首次引用顺序；`Ctrl+单击` 引用跳到定义、`Ctrl+单击` 定义末尾 `↩` 跳回首次引用；源码模式（`Ctrl+/`）显示原始标记；HTML 导出生成 `<sup>` 引用与文末脚注列表（含返回链接）
17. 文档内锚点跳转：`[文本](#slug)` 的 `Ctrl+单击` 跳到对应标题；导出 HTML 的标题带 `id="<slug>"`；重复标题按 `名称`、`名称-1` 去重（与导出共用同一套 `heading_slug` / `heading_slugs` 规则）
18. 行与导航编辑：`Alt+↑` / `Alt+↓` 移动当前行（一次 undo），`PgUp` / `PgDn` 翻页并保留目标列，`Ctrl+Backspace` / `Ctrl+Delete` 按词删除且不跨行
19. 查找替换：新增「区分大小写」开关（默认关、会话内保持）；正则模式（`.*` 按钮或 `Alt+R`，会话内保持）支持行锚定 `^`/`$`、捕获组替换（`$1` / `${name}`）与非法模式的就地错误提示；`Enter` 替换当前命中并前进，`Ctrl+Enter` 全部替换
20. 版心：窗口宽度 >1600 px 时版心约 40 个全角字宽并居中；H4–H6 按层级缩进；标题段距大于正文段距
21. 状态可见：状态栏按「文件名 > 保存态 > 外部变更 > 源码模式」降级，脏态显示「· 未保存」，干净时显示「· 已保存 HH:MM」；错误通知保留到你处理或下一次动作；CLI 打开失败弹出可见错误框并以退出码 1 结束
22. 光标表达焦点：窗口聚焦时实心、失焦时空心，零定时器、零空闲唤醒
23. 状态过渡：菜单栏、菜单项、大纲、快速打开、右键菜单、查找栏与对话框按钮的悬停/按下高亮以 120 ms ease-out cubic 淡入淡出；仅在动画进行中推进，空闲路径仍然零定时器、不唤醒进程；系统关闭「显示动画」时直接跳到终态
24. 远程图片（v1.4）：http/https 图片默认关闭；「视图 → 允许远程图片」是持久的全局开关，开启后，之后打开的含远程图片文档可按需抓取，不再逐次提示；抓取失败降级为 alt 占位并在状态栏提示一次。请求不携带 Cookie、`Referer` 或任何凭据，UA 固定为 `Veil/<version>`，连接/读取超时 10 s，响应体上限 20 MiB，最多跟随 3 次重定向且拒绝 https→http 降级，拒绝 localhost / 回环 / 私有 / 链路本地地址。导出与 PDF 永不包含远程资源
25. 编辑手感（v1.5）：`()` `[]` `{}` `"` `'` 五类自动配对，支持选中包裹与成对退格；光标 600 ms 闪烁在 IME 预编辑与打印时暂停；`Ctrl+,` 打开设置面板（14 项：13 个可编辑设置 + 只读窗口几何，改动立即生效）
26. 大纲与目录：`[TOC]` 行渲染为带标题锚点的嵌套有序列表，并随编辑自动刷新
27. 图片工作流（v1.6 + 本轮）：alt 文本作为题注；独立图支持 `<img align="left|center|right">` 与显式 `width`/`height`；单击独立图片打开放大预览（滚轮平移、`Ctrl+滚轮` 或 `+`/`-` 缩放、`0` 适应、方向键/翻页平移、`Esc`/遮罩关闭；`Ctrl+单击` 仍落光标显示源码）
28. 阅读与导航：折叠的 Front Matter 卡片可点击展开；标题/TOC 锚点可跳转；可交互 chrome 带指针反馈
29. 打印与 PDF（本轮）：文件 → 打印… 打开系统打印对话框并经 GDI 出纸，复用与 PDF 导出相同的 `pdf_layout` 分页（页码范围、份数与取消由系统对话框处理）；导出 PDF 仍是唯一矢量出口。应用内不再提供打印预览——导出 PDF 后用系统查看器查看最终版面。
30. 行内 HTML 折叠：块级 `<details>` 支持点击摘要展开/收起；引用、提示与列表项内的 `<details>` 同样可折叠（仅视图态，不改写文档字节，光标进入正文自动展开）；屏幕、打印、PDF 与 HTML 导出语义一致
31. 版本历史（`Ctrl+Shift+H`）：每次覆盖保存前自动留档旧磁盘版本，脏缓冲另按 30 分钟节流自动拍快照；面板列出快照并只读预览，可恢复某一版（恢复后 `Ctrl+Z` 一步撤销）、删除单个快照或清空历史
32. 大纲面板（`Ctrl+Shift+O`）：以标题列表呈现当前文档，点击即跳转，随编辑自动刷新；无标题时给出明确空态
33. 视图控制：`Ctrl+=` / `Ctrl+-` / `Ctrl+0` 或 `Ctrl+wheel`（含触控板捏合）以 10% 步进在 50%–300% 缩放（仅会话内，不持久化）；`F11` 全屏
34. 窗口：`Ctrl+Shift+N` 新建独立窗口，当前窗口保留自己的文档、光标与脏状态
35. Mermaid 图：`mermaid` 围栏块始终保留源码卡与模板。可见图块在进程内本地渲染（QuickJS + 完整 `mermaid.js`，含 mindmap 在内的全图型），编辑源码后防抖重渲；引擎在首次请求图表时才创建，没有图表的文档不为它付出成本。渲染永不联网——源码留在本机，失败时给出本地可操作错误，不回退到远程服务。源码始终是唯一真值：光标进入时显示带代码底色、等宽字体与复制按钮的围栏。图块右键菜单提供 **复制源码**、**在 mermaid.live 打开**（复制源码并打开站点；URL 不携带源码，Veil 自身不上传）与 **插入图片快照**——把图写入 `<doc>.assets/mermaid-N.png` 并在块后追加 `![](相对路径)`，一条 undo 回退。旧配置 `mermaid_insert_url` 已静默忽略：只写本地快照，该动作绝不会插入外部图片 URL。快照是独立、可能过期的图片，不是可双向编辑的活图，源码不会被删除或永久隐藏

## 非目标（仍未纳入）

- wgpu/GPU 渲染视图（裁决见 ADR-011：v1 不做，仅在触发条件满足时立项）
- 协作编辑 / CRDT（**当前版本不做 — Veil 单机单用户定位；非永久排除**）
- 拼写检查
- 插件系统
- 移动端 / PWA（仅桌面 exe）
- 表格结构可视化编辑的剩余部分（合并/拆分单元格）；内容编辑、行列增删、列对齐与列宽拖动已支持
- 用于图表渲染的浏览器引擎或 WebView：Mermaid 由 `veil-mermaid-offline`（QuickJS + 完整 `mermaid.js`）在进程内渲染，不含 Chromium；输出统一禁用 `foreignObject`，使 resvg 能栅格化标签
- 独立富文本文档模型：正文始终是 Markdown，`Ctrl+/` 只是同一文档的视图切换
- 任何后台网络：无同步、无更新检查、无遥测，Mermaid 永不联网。普通远程图片仍是独立能力（持久的「视图 → 允许远程图片」开关）：开启后，之后打开的含图片文档可按需请求；关闭它不影响 Mermaid。外部链接与 `mermaid.live` 只在用户显式操作时打开。导出 / PDF 永不包含远程资源。
- 竞品对齐项明确不做：独立的全词匹配开关（正则模式的 `\b` 已覆盖）、`Ctrl+Shift+K` 删除行（`Alt+↑` / `Alt+↓` 已覆盖行级操作）、独立 H5/H6 字阶（层级用缩进表达）。括号/引号自动配对已于 v1.5 交付，不再属于非目标

## 已知限制（渲染与导出）

Veil 不宣称所有 Markdown / Mermaid 语法在渲染模式、源码模式、HTML、PDF、打印五个面都 100% 一致。以下是已知限制，不是「即将支持」的承诺：

- **Mermaid 可读性**：`gantt` 的任务与分节文字通过上游公开的 `gantt.fontSize` / `sectionFontSize` 从默认 11 px 提升到 14 px，由进程内渲染器设置。日期刻度字号与内部布局度量仍由 Mermaid 决定。**局限**：`c4context` 的 stereotype 文字由上游 c4 渲染器固定为约 12 px，没有安全的放大参数（放大 CSS 会超出按 12 px 量出的固定方框），因此记录为**已知降级**，不做假装修复。
- **深色 Mermaid 对比度**：深色主题对所有 22 类 corpus 图型做了逐图目检，PNG/SVG 证据在 `docs/qa/evidence/mermaid-dark-2026-11-27/`（深色位图按 `#1e1e1e` 实际底色合成后检查）。自动断言覆盖：每类深色渲染成功、与浅色不同、可栅格化、非全透明；`mindmap`/`gantt`/`flowchart-v2`/`journey`/`radar`/`c4context`/`pie`/`packet` 另有 WCAG 对比度断言。`gitGraph` 分支标签原为 3.35:1，已按 `aria-roledescription="gitGraph"` 只给标签文字加细描边（不改分支配色与药丸底色），重新光栅采样为 5.04:1（≥4.5，AA 通过）；`c4context` 的 stereotype 字号由上游固定约 12 px，是唯一保留的已知降级。浅色主题下 `kanban`/`journey` 的 section 标签自动 override 为深色，但无对应深色 override。
- **PDF / 打印表格**：单元格文字保留粗体、斜体、行内代码底色、链接颜色/下划线及链接注解；超长单元格跨页续排，不再截断。表格只在整行边界分页，续页顶部重复表头；只有单行自身高于一页时才允许行内硬切（续页仍重复表头）。分页按固定行高估算，极端高的行可能比浏览器多占几页。高于一页的显示公式同样等比缩放到一页可用高内（打印取页帧高 × 80%，PDF 取内容高 − 12pt），不丢内容、不跨页硬切，块高度、绘制与命中使用同一缩放后的几何。
- **窄窗宽表**：默认把列宽压回版心，保证不横向溢出；需要读完整列时，把指针放在表格上按 `Shift+滚轮` 进入可读宽表并横向平移（表底有细指示条），命中、光标与列宽拖动使用同一平移量。打印与导出始终收纳到版心。
- **PDF / 打印中文断行**：已加入简化禁则（闭符号不出现在行首、开符号不留在行尾），但不是完整的 UAX #14 断行与标点挤压，换行位置仍可能与渲染模式（cosmic-text）不同。
- **远程图片**：渲染模式可按需显示（被全局策略阻止时，直接在图片上右键「允许远程图片（全局）」，确认后立即重排重试，无需进入设置页），但 HTML 导出会删除远程 `src`（保证自包含），PDF/打印降级为 alt 文本或 `[图片]`；导出与 PDF 永不下载远程资源。远程图片在会话内存中缓存，默认总上限 200 MiB，超出后按 LRU 逐出最久未使用条目；切换文档时清空；缓存全部在进程内，不会落盘。远程图片抓取上限：单张响应体 20 MiB、单次操作超时 10 秒、整次抓取（含全部重定向与逐块读取）总时限 60 秒、最多 3 次重定向、拒绝 https→http 降级与 localhost/私网/数字型主机。
- **图片采样**：Mermaid 位图先还原 CSS 尺寸并限制在版心内再绘制，但使用最近邻缩放；超大图受版心宽度限制，不会按缩放级别重新光栅化。
- **Details**：渲染模式默认折叠；HTML、PDF 与打印恒展开。这是有意行为，不是跨面缺陷。
- **安全边界三态**（详见 [SECURITY.md](SECURITY.md) 与 [PRIVACY.md](PRIVACY.md)）：Veil 的安全边界按统一三态标签归类——**已复现并修复**两项（远程图片回环绕过、QuickJS 单次执行不受 deadline 控制）；**未复现但有测试**一项（URL 入口 / 重定向 / Mermaid 注入回归）；**仍未验证**三项（实际 peer 核验时机、DNS 切换 / rebinding / TLS 证书链、资源上限恶意实测）。处理不可信文档应保持远程图片关闭。

除渲染与导出外，本节同时记录未验证项与既定产品决策：

- **人工项（assisted 流程，用户只做物理动作）**：两项必测（DPI、真机 IME）已于 2026-11-28 执行，一项可选冒烟（实体打印）保留；三条流程统一为「一条命令启动、分步提示、自动截图/落盘、自动生成判定表」，脚本在 `tools/verify/assisted/{dpi,print,ime}.ps1`，说明见 `tools/verify/assisted/README.md`。当前状态：系统 DPI 100/125/150/200 四档**首帧 PASS**（机器可核对：`docs/qa/evidence/assisted-2026-11-27/dpi.jsonl` 四行 PASS + 四张截图），逐档点按/拖选命中为 **ATTESTED**（2026-11-28 用户人工执行确认，未落盘 jsonl）；实体打印机出纸为 **NOT_RUN**（用户决定：PDF 就是打印产物，Print-to-PDF 已覆盖分页，因此不设实体打印门禁）；真机微软拼音六步为 **ATTESTED**（2026-11-28，截图 + `ime-result.md`）；微软五笔为 **NOT_RUN**（未安装；用户决定）。未执行项一律不构成 PASS。统一状态表见 [docs/facts/status.md](docs/facts/status.md)。其余未验证项：真实断网抓包归因；无 CJK 字体的系统与只读导出目标。v3.1.1 tag 的远端 GitHub Actions run `46159504267` 已 **PASS**（`core-linux` + `release`），Release 含预期四件资产；v3.1.3 tag 的 run `46242745123` 同样 **PASS** 并发布同样的四件资产。高对比度已有一次真实系统切换 PASS（228 ms）与强制高对比度复验截图（见 `docs/qa/release-facts-2026-11-27.md`），但极端主题的实际观感仍需人工确认。无障碍支持已移除，见下方「无障碍」章节。
- **断行依赖：`unicode-linebreak` 结论为 NO-GO（决策记录，不是待办）**：现有断行逻辑已覆盖 99%+ 的真实文本，评估后不引入 `unicode-linebreak`——收益不足以抵消新增依赖。这是已记录的决策，请勿理解为「即将支持」。
- **字体来自系统，仓库不内嵌**：正文按 `fontdb` 枚举出的已安装字体排版；仓库与产物都不内嵌任何字体文件，因此字族选择不会改变 `veil.exe` 的体积。可在「设置 → 正文字体族」中选择任意已安装字族；所选字族缺少某个字形时（例如只含拉丁字形的字族用于中文），自动回退到系统 CJK 字体，不出现方块。
- **源码模式的两种排版**：源码模式对同一份字节提供两种排版。默认是「纯文本行视图」：每个物理行（含空行）都是可寻址行，↑/↓ 会停在空行上；超出版心的长物理行在版心内软换行（按 UAX #14 断行机会；超宽单词回退逐字形断行），不再越过右缘，且一个物理行仍是一个可寻址行。关闭「设置 → 源码模式：纯文本行视图」后回到「块布局 + 显示标记」：块间空行不是独立可寻址行，按 ↑/↓ 会直接跳到相邻块（空行仍可删除：在下一段开头按 Backspace 删掉一个换行，`Ctrl+Z` 可恢复）。两种排版的保存字节完全相同。

## 无障碍

Veil **不提供屏幕阅读器 / UIA 支持**。AccessKit/UIA 层已于提交 `3a6d72d`（`refactor(ui)!: 永久移除无障碍（AccessKit）能力`）永久移除：界面没有可访问性语义树，Narrator/NVDA 等读屏软件无法读取正文、菜单或对话框。

这是明确的非目标，不是「即将支持」的承诺；如果无障碍是硬性需求，请勿选用 Veil。历史范围说明见 [docs/review/accessibility-scope-and-limits.md](docs/review/accessibility-scope-and-limits.md)（仅存档，描述的能力已不存在）。

## 构建 / 运行 / 测试

前置：Rust stable（edition 2021）。验收环境：Windows 11 23H2+；Windows 10 已有使用者实测可用，预期可正常运行，但不在正式验收矩阵内；Mica 亚克力在不可用时自动降级为纯色。

**平台边界：Veil 是 Windows-only 桌面应用。** 不宣称 `veil.exe` 的界面、Windows 集成与发布产物可在 Linux 或 macOS 构建、运行。`veil-core` 按设计保持平台无关，但不是受支持的 Linux 产物。push/tag 与 release CI 均不运行 Linux job；仅保留一个手动触发的 [`Core Portability`](.github/workflows/core-portability.yml) workflow，供维护者在大版本变更时检查 `veil-core`，其结果不代表提供或支持 Linux 应用。

界面语言默认跟随 Windows 显示语言：中文系统使用 zh-CN，英文系统使用 en-US，其他语言统一回落 en-US。也可以在「设置 → 界面语言」中手动选择中文或 English；选择会保存并在重启后生效，选回「自动」即恢复跟随系统。所有界面文案均有中英两份，英文系统上不存在回退到中文的缺口。`VEIL_UI_LANG=zh-CN|en-US` 仅用于 QA，它会覆盖「自动」但不覆盖设置里的手动选择。正文、导出内容与图内文字不随界面翻译。

```powershell
cargo build --workspace
cargo test --workspace
cargo run -p veil -- <file.md>

# 发布产物：只有一个 veil.exe，默认包含离线 Mermaid
cargo build --release --bin veil
cargo test -p veil-mermaid-offline
```

历史发布门禁（v3.0.0 时期记录，**不是当前 v3.1.5 验收**）：串行 `cargo test --workspace --release -- --test-threads=1` 在 commit `0d229eb` 通过（`docs/qa/release-facts-2026-11-27.md`；本地证据包不随仓库分发）；记录的 `veil-ui` lib 分项为 **1281 passed / 11 ignored**。此前 commit `97d3a60` 记录为 1919 passed / 0 failed / 15 ignored（远程 SVG mock 使用 20 ms 墙钟截止，并行执行可能假超时）；同一历史记录还列出默认特性下 `cargo test -p veil --lib` 为 221 passed / 1 ignored，`cargo clippy --workspace --all-targets -- -D warnings` 零警告。当前 v3.1.5 门禁（2026-12-14 本机串行运行）：**2391 行合计 passed / 0 failed / 23 ignored**（全 workspace，含 doc-tests 共 26 个测试结果组）；`cargo clippy --workspace --all-targets -- -D warnings` 零警告。产物大小与 SHA-256 以对应 Release 与侧车文件为准。

`#[ignore]` 探针不再是没人解释的黑洞。现存 23 条 ignored 测试（15 条 release 优化级别性能探针、5 条病态/超大单块探针、1 条长跑 fuzz、1 条诊断、1 条 CJK PDF 证据生成器）逐条登记在 `docs/qa/ignored-tests-2026-11-27.md`，写明为何 ignore、如何判定；`mindmap_viewbox_debug` 已晋级为常规断言。一条命令即可对 release 构建跑完全部探针：

```powershell
pwsh -NoProfile -File tools/verify/probe-gate.ps1
```

门禁刻意保持很薄：构建 release 测试二进制、串行一次性跑完全部 ignored 探针、把输出 tee 到 `docs/qa/probe-gate-<date>.md`，并以 cargo 的退出码退出。**每条探针在测试内断言自己的回归上限或结构不变量**——单次观测在测试内采 3 次并按 p50 断言，归因/诊断探针必须给出非平凡的分项结果，而不是只打印。没有外部基线 JSON、指标正则解析、p50/p95 阈值策略或噪声地板。**FAIL 只意味着探针自身的断言失败。** SKIP 只用于环境缺失（例如系统没有 CJK 字体），绝不记成 PASS。`mindmap_viewbox_debug` 已改为常规断言，只有设置 `VEIL_MINDMAP_DUMP=1` 时才落盘 SVG。

Release CI 在 `v*` tag push 与 `workflow_dispatch` 时运行。手动触发默认 `dry_run=true`，执行 Windows 构建、测试、clippy、产物边界、冒烟、可选 Authenticode/RFC3161 签名与签名后的 SHA-256 校验，但不创建、不上传 GitHub Release；只有 `v*` tag push 可以发布。任何冒烟失败都不得用 `continue-on-error` 掩盖。

## 零级门禁：真实启动冒烟

测试全绿不等于用户双击的 exe 能打开。发布前必须对 release 产物运行真实启动冒烟：

```powershell
pwsh -File tools/smoke_launch.ps1 -ExePath target/release/veil.exe -ExpectedTitlePattern '^veil' -MaxLaunchMs 1000
```

出窗预算是 **1 秒**：`-MaxLaunchMs`（默认 1000）测量「进程启动 → 通过 Win32 `EnumWindows` / `GetWindowText` 找到带标题的顶层窗口」，超限即 `stage=launch-too-slow` 判 FAIL——即使窗口最终出现、标题正确、退出码为 0 也不例外。脚本不使用 `Process.MainWindowHandle` 推断窗口或桌面是否可用。`-TimeoutSeconds`（默认 5 秒）只决定探测时长，用于区分「慢启动」与「压根没出窗」，绝不放宽 1 秒预算。脚本还会校验标题非空（给出 `-ExpectedTitlePattern` 时还需匹配），即使窗口已出现，只要 stderr 含 `panicked at` / `buffer_mut` / `Must set size of surface` 也判失败；随后发送 `WM_CLOSE` 并检查退出码。失败时非零退出，并打印结构化 `SMOKE FAIL ... stage=process-exited|window-timeout|launch-too-slow|stderr-panic|...` 行；每个结果都记录 `launch_ms`、`max_ms`、`session`、`target_session`、`user_interactive`、`desktop` 与窗口探测来源。子进程始终使用新建临时 `VEIL_HOME`，且不传文档参数，因此不会恢复真实用户文档。启动前若已有同名 `veil` 进程，脚本会明确失败并要求先手动关闭，绝不杀它未启动的进程。

**冒烟失败一律不得发布**，单元测试、clippy、体积门禁、截图都不能替代，且发布前必须在本地对最终产物完成交互桌面全量冒烟。CI 在测试/边界门禁之后、上传之前执行同一脚本，且不得使用 `continue-on-error`。

`-Mode release`（默认）才是发布门禁：在 Session 0 或 `UserInteractive=false` 时脚本仍检查进程存活与 `WM_CLOSE` 优雅退出，但结论是 `stage=not-run-non-interactive` 且**退出码 1** —— 窗口、标题、1 秒预算三项断言一条都没执行，因此不存在 PASS。`-Mode diagnostic` 保留存活检查并以退出码 0 结束，但同时打印 `NOT_RUN` 结论与 `DIAGNOSTIC ONLY` 横幅，仅供排障；该结果绝不允许作为 PASS 写入发布证据包。找不到可关闭窗口、关闭超时、非零退出或 panic 在两种模式下都失败；失败后的强制清理绝不算正常退出。权威的视觉启动证据仍来自真实交互桌面。

## 历史测量（目标值与结果）

**以下是历史记录，不是 v3.1.5 的发布 PASS。** 本轮文档纠偏未对当前 v3.1.5 复测启动、击键、Working Set/RSS 或 Private Bytes；这些测量为 **NOT RUN**。产物体积已由 v3.1.5 release 构建实测并记录在下表。每项历史结果只属于其标明的日期、构建与提交。当前产物大小和 SHA-256 必须取自对应 Release 及随包 `veil.exe.sha256`，不得使用此处历史数字核验。复现命令：`cargo test --workspace`、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo run --release -p veil --example bench_typing`、`cargo test -p veil-ui --release --lib -- --ignored --nocapture --test-threads=1 perf_20k_blocks`、`cargo build --release -p veil` + `(Get-Item target\release\veil.exe).Length`，依赖计数用 `cargo tree -p veil --edges normal --prefix none`。方法与明细见 `docs/review/keystroke-attribution.md`。

一致性维度不可混用：**A** 比较顶层 Markdown 生成块序列；**B_EXPORT_EXACT** 精确比较导出 HTML；**B_CANON** 比较规范化后的 HTML；**C** 与参照比较行内节点计数；**D** 比较行内前序森林签名。A/C/D 通过不代表 HTML 精确兼容。CommonMark 的 652 个官方用例与 GFM 的独立 23 例属于不同语料，不得合并为一个兼容率。

| 指标 | 目标值 | 历史结果 |
|---|---|---|
| 冷启动（发布构建，`main`→首帧完成；验收口径；5 次） | ≤ 300 ms | 145–190 ms（**5 次最小–最大值，不是中位数**；2026-11-05，pre-v3 构建；公开摘要未保留精确 commit；`VEIL_BOOT_LOG` 分段探针） |
| 冷启动（进程内打开 + 首次全量排版 + 首次编辑；5 次 p50 / max） | 观察项 | 405.7 ms（应用 188.9 ms + 首编辑 216.8 ms；2026-11-18，`cargo test -p veil-ui --release --lib -- --ignored --nocapture --test-threads=1 perf_cold_first_edit`）。仅代表本机：受系统文件缓存影响，同机重复运行在 290–580 ms 间波动 |
| 冷启动（bench 工具，进程创建→打开→首屏排版；p50 / max） | 观察项 | 576.46 / 599.98 ms（2026-11-09，`cargo run --release -p veil --example bench_typing`；基线 520.87 / 533.85 → +10.7% / +12.4%，回退门禁 ≤ 20%） |
| 冷启动（墙钟，进程创建→首帧；环境观察项） | ≤ 300 ms | 450–529 ms（其中 440–470 ms 在 `main` 之前，属本机进程创建段开销；2026-10-31） |
| 冷启动（窗口句柄口径；P2 对比口径） | — | 30 ms（2026-10-30，`tools/bench/measure.ps1`；只是窗口句柄代理，不代表首帧或可交互延迟） |
| 10 万字文档击键→提交上屏延迟 p95 | ≤ 16 ms | p50 2.231–2.268 ms · p95 2.556–2.615 ms · max ≤3.468 ms（`perf_20k_blocks` 21,000 块 / 300 样本，2 次，历史构建 2026-11-21 commit `0d229eb`；最差 p95 2.615 ms ≤ 16 ms。早期 10k 记录：0.973 / 1.566 ms） |
| 10 万字文档内存（**Working Set / RSS**） | ≤ 150 MB | 40.76 MB（20 页深滚动后的单点观察；2026-11-05，pre-v3 构建；公开摘要未保留精确 commit；**不是 Private Bytes**） |
| 当前 v3.1.5 的 Private Bytes | — | 本轮文档纠偏 **NOT RUN**；不得用上方的 Working Set/RSS 数值替代 |
| 单文件 `veil.exe` 体积 | ≤ 14 MiB = 14,680,064 B | 当前 v3.1.5 Release 资产：**14,280,192 B（13.62 MiB）**，`ProductVersion=3.1.5`；SHA-256 `d4e3a370…d611826a`（完整值见[发布事实](docs/qa/release-facts-2026-11-27.md)）。不同历史构建不可混用（单一产物：离线 Mermaid 引擎 + 完整 `mermaid.js` + resvg，引擎惰性初始化） |
| `veil-core` 单元+属性测试数 | ≥ 80 | 347（历史摘要，非 v3.1.5 复测） |
| e2e 断言数 | ≥ 20 | 41（历史摘要：打开→保存→重开、表格+图片粘贴落盘、查找替换→崩溃恢复→自清） |
| Markdown 往返一致率（无编辑时输出 == 输入字节；按字节比较） | 100% | 100%（历史摘要，非 v3.1.5 复测） |
| CommonMark 0.31.2 — 652 个官方用例，A / B / C / D 维 | — | 2026-12-14 在 v3.1.5 源码上实测：A 652/652 · B_EXPORT_EXACT 652/652 · B_CANON 652/652 · C 650/652 · D 650/652。C/D 的 2 处差异均为 GFM 裸 URL 自动成链（`https://` / `www.` 文本被渲染为链接，CommonMark 保留纯文本），属产品刻意偏差。更早的 pre-v3 公开摘要（2026-10-28）为 A/C/D 652/652、B_EXPORT_EXACT 629/652 · B_CANON 630/652 |
| GFM — 独立 23 例（Tables 8 / TaskList 2 / Strikethrough 2 / Autolinks 11） | — | 历史公开摘要（2026-10-28，pre-v3）：A/C/D 23/23；B_CANON 12/23；其中 11 个 autolink 用例在该摘要中仅作观察。**不代表完整 GFM 兼容** |
| `veil-core` 的 GUI/异步运行时依赖数 | 0 | 0（历史摘要） |
| `veil-ui`+`veil` 外部直接依赖总数（`cargo tree --depth 1`，按 crate 名去重） | ≤ 8（PDF 前置基线；已被 Wave 3 授权引入的 `pdf-writer` + `subsetter` + `ttf-parser` 与 v1.8 的 `regex` 覆盖） | 17（`veil-ui` 8 + `veil` 9；历史摘要） |
| workspace 传递依赖总数（按 crate 名去重，normal 边，含三个 workspace 成员） | ≤ 200 | 125（2026-11-18，`cargo tree -p veil --edges normal --prefix none`） |

## 同机对比（P2 公开基准，2026-10-30）

**Veil 0.1.0 与 MarkText 0.23.0** 的历史对比：同机、同生成 P2 语料、5 轮中位数。用 `tools/bench/gen_corpus.py` 生成语料、`tools/bench/measure.ps1` 测量；语料与结果不入库（10 MB 病态语料按需生成）。方法与限制见 [P2-benchmark.md](docs/review/P2-benchmark.md)。

| 指标 | Veil 0.1.0 | MarkText 0.23.0 | 比较结论 |
|---|---|---|---|
| **Private Bytes**（`PrivateMemorySize64` 进程树求和；5 轮中位数） | 21.51 MB | 365.01 MB | 同指标、同语料下为 **17.0×** |
| 产物 / 安装占用（**定义不同**） | 5.46 MiB，单个 `veil.exe` | 488.95 MB，安装目录总量 | **不计算倍率**：单 exe 与安装目录不是同一产物口径 |
| 冷启动（进程创建→主窗口句柄；5 轮中位数） | 30 ms | 30 ms | 仅此代理指标打平；**不代表首帧或可交互时间相同** |

以上是历史 P2 测量，不是当前 v3.1.5 的对比。尤其不得把上方 40.76 MB 的 Working Set/RSS 观察值与本表 Private Bytes 混比。当前产物请以对应 Release 与 `veil.exe.sha256` 为准。

依赖黑名单：`tokio`、`wasmtime`、一切 webview crate（`webview2-com`/`wry` 等），引入即视为违规。

## 术语

一个概念只用一个词：界面文案、`config.toml` 说明与本 README 保持同词。英文界面标签用标题式，正文叙述用普通句式。

| 术语 | 含义 | 出现位置 |
|---|---|---|
| **渲染模式** | Markdown 文档默认的排版呈现视图。 | 视图菜单的主题项；按 `Ctrl+/` 返回的模式 |
| **源码模式** | 同一份文档的原始 Markdown 视图（`Ctrl+/`）；是视图切换，不是第二套文档模型。 | 视图 → 源码模式；状态栏 |
| **版心** | 屏幕上按可读宽度封顶并居中的正文栏；档位与自定义边距只作用于屏幕。 | 设置 → 版心；设置 → 自定义版心边距 |
| **页边距** | PDF/打印输出的物理页边距，单位为毫米；与版心互不影响。 | 设置 → 导出 PDF 页边距 |
| **界面语言** | 菜单、对话框与提示的语言；更改后重启生效。正文永不随界面翻译。 | 设置 → 界面语言 |

## 设置项（评审）

基线：2026-11-28，源码版本 3.1.0（键集自 2026-11-25 审计以来未变化）。下表逐一列出 17 个独立的顶层键。`doc_font_face` 并入 `doc_font_family`：它是同一设置行的「显式已安装字族」表示，不是额外的用户可见设置项。

| # | 键 | 界面文案 | 是否语义重复 | 结论 | 理由 |
|---:|---|---|---|---|---|
| 1 | `mode` | 主题模式 | 否 | 保留 | `system` / `light` / `dark` 是三个独立外观选择，彼此不可推导。 |
| 2 | `ui_language` | 界面语言 | 否 | 保留 | 与正文内容无关；按设计仅在重启后生效。 |
| 3 | `doc_font_family`（+ `doc_font_face`） | 正文字体族 | 同一设置行的两种表示 | 保留 | 预置枚举与显式已安装字族互斥；删任一个都会丢失能力。设置面板已合并为一行。 |
| 4 | `doc_font_size` | 正文字号（10–32） | 否 | 保留 | 独立排版值，有自身夹取范围。 |
| 5 | `doc_line_height` | 正文行高 | 否 | 保留 | 独立排版值；自 v3.1.0 起在设置面板暴露，读取时不由字号推导。 |
| 6 | `doc_margin` | 版心 | 否 | 保留 | 屏幕版心档位，与 PDF 页边距无关。 |
| 7 | `doc_margin_px` | 自定义版心边距 | 是 `doc_margin = custom` 的参数 | 保留 | 仅在自定义档生效，但仍是独立数值，无法由四个固定档位推导。 |
| 8 | `allow_remote_images` | 允许远程图片 | 同一键也在视图菜单出现 | 保留 | 一个持久状态、两个入口，不是重复键。 |
| 9 | `source_plain_lines` | 源码模式：纯文本行视图 | 仅修饰源码模式 | 保留 | 源码模式内的行排版；默认开启，关闭后保留块布局源码视图。 |
| 10 | `tab_width` | 制表符宽度（2 或 4） | 否 | 保留 | 独立编辑偏好。 |
| 11 | `export_margin_mm` | 导出 PDF 页边距（毫米，0–50） | 与 `doc_margin` 不同 | 保留 | 页边距对应纸面，版心对应屏幕：单位、作用面与用途都不同。 |
| 12 | `export_page_numbers` | 导出 PDF 时显示页码 | 否 | 保留 | 独立 PDF 选项。 |
| 13 | `export_toc` | 导出 PDF 时包含目录页 | 否 | 保留 | 独立 PDF 选项。 |
| 14 | `window_width` | 上次窗口几何（只读） | 同一组原子记录 | 保留 | 四个键一起读写，缺一即整体丢弃。 |
| 15 | `window_height` | 上次窗口几何（只读） | 同一组原子记录 | 保留 | 与第 14 行同一记录。 |
| 16 | `window_x` | 上次窗口几何（只读） | 同一组原子记录 | 保留 | 与第 14 行同一记录。 |
| 17 | `window_y` | 上次窗口几何（只读） | 同一组原子记录 | 保留 | 与第 14 行同一记录。 |

**结论：保留 17 / 合并 0 / 删除 0。** 本轮未找到语义重复或可严格推导的键，因此没有删除任何能力。唯一真正重复的 `doc_font_face` 与 `doc_font_family`，UI 层已合并为一行，但磁盘上两种表示都仍然必要。

## 文档状态与措辞对照

本轮措辞纠偏的状态基线：**源码版本 3.1.5，2026-12-14**。本表用于防止把历史证据误读为当前验收。版本、依赖数、advisory 豁免与证据状态的单一事实源为 [docs/facts/status.md](docs/facts/status.md) 与 [docs/facts/dependencies.md](docs/facts/dependencies.md)；本 README 的数字必须与之一致，机械可核对部分由 `docs_policy` 门禁。

| 材料 | 状态与允许的解读 |
|---|---|
| `README.md` / `README.zh-CN.md` | 当前功能与默认值文档。上述测量与发布数字均为历史；本轮未复测当前 v3.1.5 性能，也未重新执行发布验收。 |
| `docs/commercial/LANDING.md` / `LANDING.zh-CN.md` | 当前公开摘要，不使用未复测的体积或性能数字；能力限制链接回双 README。 |
| `docs/commercial/RELEASE-ARTICLE-3.0.zh-CN.md` | v3.0.1 历史快照（2026-11-23），不是当前发布证据。 |
| `PRIVACY.md` / `SUPPORT.md` | 当前数据与支持边界：本地报告不自动上传、远程图片开关持久保存、检查更新仅打开 Release 页。 |
| `SECURITY.md` | 安全策略。依赖数与 advisory 条数以 [docs/facts/dependencies.md](docs/facts/dependencies.md) 为准，不在本文重复维护。 |
| `docs/review/evaluation/EVALUATION-FINAL-v3.0.md` | 仅是 v3.0.1 历史工程门禁评价；不证明审美、声望、采用度、营收或市场地位。 |
| `docs/review/evaluation/EVALUATION-v3.1.0.md` | 面向 v3.1.1 的评价：逐维度评级、未闭合项与本版不得宣称的内容。 |
| `docs/review/external-matters.md` | 发布阻塞项、生产签名状态、证书续期计划与 P1/P2/P3 待办分层。 |
| 本地 `evidence/` 的 v3.0.0 构建记录 | 仅历史；本地证据包已于 2026-11-28 清理，不随仓库分发。不可用于 v3.1.5 的体积、SHA-256 或发布 PASS。 |
| `.trae/`（本地 AI 工作区） | 已 gitignore，永不随仓库发布。历史文档中引用的路径是「证据曾经所在的本地记录」，不是随仓库分发的文件。 |
| `docs/review/P2-benchmark.md` | 2026-10-30 的 Veil 0.1.0 / MarkText 0.23.0 历史对比；引用时保留其机器、语料、轮数、指标与产物定义。 |

## 文档导航

- `docs/facts/status.md` — 版本、测试口径与证据状态的单一事实源（PASS / ATTESTED / NOT_RUN）
- `docs/facts/dependencies.md` — 直接依赖与 advisory 豁免的单一事实源
- `docs/facts/README.md` — 事实源更新规则、状态词表与复核命令
- `docs/review/v1-2-implementation-log.md` — v1.2 实施记录：实测数字、探针、不做项裁定
- `docs/review/keystroke-attribution.md` — 击键到提交的延迟归因
- `docs/qa/ignored-tests-2026-11-27.md` — 全部 `#[ignore]` 探针：文件、类型、为何忽略、判定方式、门禁覆盖
- `docs/qa/probe-gate-<date>.md` — probe-gate 自动生成的归档（命令、时间、各测试二进制 `test result` 行与输出尾部；判定即 cargo 退出码）
- `docs/qa/perf-distribution-2026-11-27.md` — 关键路径 min/p50/p95/max 分布（含 5000 标题与版本历史面板 5000 快照）
- `docs/qa/last-mile-closeout-2026-11-28.md` — 最后一公里收口：6 个任务状态、证据位置、未闭合人工项与一键命令
- `tools/verify/assisted/README.md` — DPI / 实体打印 / 真机 IME 的 assisted 流程（用户只做物理动作）
- `docs/adr/` — 架构决策记录：
  - ADR-001 rope 选型
  - ADR-002 公式渲染路径
  - ADR-003 光标与编辑点规则
  - ADR-004 平台接缝
  - ADR-005 chrome 自绘 + 系统对话框
  - ADR-006 外部文件监听
  - ADR-007 配置与主题
  - ADR-008 依赖升级策略
  - ADR-009 状态模型（单一真值、正交状态机、因果派生）
  - ADR-010 协作位置模型（v2 设计、v1 冻结 —— Veil 始终本地单机）
  - ADR-011 wgpu 延迟引入（v1 不引入，触发式立项）
  - ADR-012 语法高亮从自研状态机迁移到 `syntect`（fancy-regex），按行增量缓存
  - ADR-013 表格布局保持自研（不引入 `comfy-table`）
  - ADR-014 Quick Open 模糊匹配保持手写（不引入 `fuzzy-matcher`/`nucleo`）
- `docs/roadmap/v1.1-roadmap.md` — v1.1 详细 roadmap
- `docs/roadmap/v1.2-roadmap.md` — v1.2 候选池（排版设置、PDF 书签、字体子集化）
- `docs/roadmap/v2.0-roadmap.md` — v2.0 详细 roadmap（wgpu 后移四条触发条件同时满足才启动）

## 仓库结构

| 路径 | 用途 |
|---|---|
| `crates/` | 源码：`veil-core`（纯逻辑内核）、`veil-ui`（渲染 + 交互）、`veil-mermaid-offline`（QuickJS + mermaid.js 进程内）、`veil`（产品二进制 + 平台接缝） |
| `tools/` | 发布、冒烟、安装包、SBOM、演练脚本 — 全部 PowerShell，Python 仅 bench 辅助 |
| `icons/` | 应用图标（`veil.ico`）与文档类型图标（`veil-doc.ico`） |
| `docs/` | ADR（`adr/`）、公开路线图（`roadmap/`：v1.1/v1.2/v2.0）、策略文档；`review/` 评审基线（G0/G1/G2/P0/P1/P2 + `evaluation/` 子目录含 5 份从根目录归位的评估报告，final-polish 完成）— 作为历史记录保留，部分描述已被取代的方案 |
| `.trae/` | 本地开发工作区（gitignored）——历史 agent spec，不随仓库发布 |
| `.github/workflows/` | `ci.yml`（PR + main 分支门禁）、`release.yml`（`v*` tag 发布 + 手动 dry-run 触发）与 `core-portability.yml`（大版本时手动检查 `veil-core`，不参与任何门禁） |

## 隐私、安全与支持

Veil 以 MIT 许可证免费分发。**设计上不包含遥测，也没有后台更新检查**。**帮助 → 检查更新**只用系统浏览器打开官方 Release 页，不在进程内发起更新请求。远程图片默认关闭，开关状态持久保存：开启后，之后打开含远程图片的文档可按需发起请求，不再逐次提示。外部链接与 mermaid.live 需要用户显式操作。崩溃与诊断报告在本地生成、不自动上传；只有你主动提交时才离开本机。可信生产签名与真实 SmartScreen 仍为 **NOT RUN**；v3.1.5 发布为 **UNSIGNED**。现行发布流水线**不是 fail-closed**：未配置证书时记录 `UNSIGNED` 后继续，发布步骤不校验 Authenticode。无证书即失败、发布前验签的门禁登记为 **ST9**，**尚未实现**，本 docs-only patch 未修改 workflow。v3.1.1 tag 的 GitHub Actions run `46159504267` 已 PASS；v3.1.3 tag 的 run `46242745123` 与 v3.1.4 tag 的 run `47964556386` 同样 PASS 并发布预期四件资产，均为 **UNSIGNED**；v3.1.5 tag 的 run `49245120083` 同样 PASS。历史本机范围受限抓包记录见 [PRIVACY.md](PRIVACY.md)，不代表全场景零出站已验证。

- [PRIVACY.md](PRIVACY.md) — 收集与不收集什么、本地文件位置、网络能力与默认值、远程图片、诊断报告、如何删除数据
- [SECURITY.md](SECURITY.md) — 支持版本（3.x）、私密漏洞报告渠道、报告内容与范围
- [SUPPORT.md](SUPPORT.md) — 官方来源、SHA-256 核验、常见问题、提交问题需附的信息
- [THIRD-PARTY-LICENSES.md](THIRD-PARTY-LICENSES.md) — 随发布包提供的第三方组件与许可证文本

## 可信发布者与外部验证状态

当前 `v3.1.5` 发布为 **UNSIGNED（未签名）**，自 v3.1.1 至 v3.1.5 的各次发布同样未签名。现行发布流水线**不是 fail-closed**：未配置生产或开发签名证书时，签名步骤打印 `UNSIGNED` 并 `exit 0`，发布步骤不校验 Authenticode。无证书即失败、发布前验签的门禁登记为 **ST9**，**尚未实现**，本 docs-only patch 未修改 workflow。自签名开发证书 `CN=Veil Development (Long-term)`（SHA-1 指纹 `86C8793A44EF01EE1633BCF769244894326B4526`；NotAfter `2031-11-23T05:06:11Z`）只在 2026-11-23 的本机流水线验证中使用，且仅在该开发机上被信任。其他机器会显示未知发布者，SmartScreen 也可能警告或拦截。

以下外部验证均保持 **NOT RUN** — 它们需要超出本仓库的操作：

- **可信生产签名**：三条候选路径记录在 [docs/review/external-matters.md](docs/review/external-matters.md)：SignPath Foundation（合格开源项目免费 OV）、Azure Artifact Signing（US$9.99/月）、商业 OV/EV（US$129+/年）。所有路径都需要只能由维护者亲自完成的身份验证和/或付费。尚未申请或购买任何生产证书，也未配置签名 secrets。
- **真实 SmartScreen + MotW 下载**：需要先有上面的可信生产证书。Microsoft SmartScreen 信誉系统随时间累积；即使有可信签名，首次发布仍可能警告。
- **远端 GitHub Actions 证据**：v3.1.1 的 `v*` tag 触发 run `46159504267`；v3.1.3 的 run `46242745123` 与 v3.1.4 的 run `47964556386` 同样 PASS 并发布预期四件资产，v3.1.5 的 run `49245120083` 同样 PASS。从 v3.1.4 起发布流程为 Windows-only（`release` job）；`core-linux` job 已移除，因为 Veil 是 Windows-only 产品，`veil-core` 的平台无关性只由手动 `core-portability.yml` 检查。大小与 SHA 以各 Release 的 sidecar 为准。
- **跨机信任吊销演练**：依赖于真实 CRL/AIA 基础设施，这只有在可信公共 CA 或企业 PKI 下才有。自签名证书没有公共同名吊销机制。

### 建议的下一步（当你准备好时）

1. 阅读 [docs/review/external-matters.md](docs/review/external-matters.md) 中的签名方案与证书维护计划。
2. 判断 SignPath（OSS 基金会，免费）、Azure Public Trust（US$9.99/月，美/加身份）还是商业 OV 证书符合你的约束。
3. 亲自完成身份验证/购买 — 证书和私钥不得进入本仓库，也不得被任何 agent 接触。
4. 获得生产证书后，将其 Base64 PFX 和密码加入 GitHub Repository Secrets（`VEIL_SIGNING_CERTIFICATE_BASE64`、`VEIL_SIGNING_CERTIFICATE_PASSWORD`），并将时间戳 URL 配置为 `VEIL_SIGNING_TIMESTAMP_URL`。
5. 推送 `v*` tag 发布签名 release，然后从一台全新 Windows VM 下载该 release，验证发布者身份、SmartScreen 行为，并建立初始信誉。

## 许可

MIT License · see [LICENSE](LICENSE)。
