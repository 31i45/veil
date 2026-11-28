# 分层错误与恢复规约

> ADR-style 架构守护文档。本文档是 Veil 错误处理与恢复行为的权威事实来源，
> 与 `architecture-layering.md`（层级边界）、`boundary_guard.rs`（编译期门禁）互为表里。
> 目标：把原本隐式、分散的恢复行为显式化、可验证化，使"分层恢复策略"成为可审计、可回归的工程质量属性。

## 1. 核心原则

**恢复 = 错误 → 降级 → 继续**，不是 panic → 恢复。

release profile 为 `panic="abort"`：任何未捕获 panic 都是进程级终止，`catch_unwind` 在 abort 下不生效。
因此本规约的恢复能力建立在"所有**可恢复**路径都返回 `Result` 并降级"之上；
`panic` 只保留给**不可恢复的程序 bug**（内部不变量被破坏），且必须集中在已知、可审计的位置。

三条铁律：
1. **外部输入绝不应导致 panic**。文件、网络、图片、公式、mermaid、打印等一切外部输入驱动的失败，必须返回 `Result` 或产出降级结果。
2. **降级绝不静默**。任何降级/报错路径都必须保留可归因诊断（原始原因 + 位置 + 用户可执行的下一步）。
3. **不变量断言不改为兜底**。内部 `expect`/`unwrap` 是布局/光标等计算的不变量，改成 `unwrap_or_default` 会把逻辑 bug 变成不可见的错误渲染，比 panic 更难发现。

## 2. 三层错误契约

| 层 | Crate | 错误契约 | 理由 |
|---|---|---|---|
| 策略层 | `veil-core` | 纯计算、无 IO。非法内部状态属程序 bug，可 panic；对外的非法编辑返回 `EditError` | 无外部输入，错误即 bug；保持零依赖、可单测 |
| 机制层 | `veil-ui`、`veil-mermaid-offline`、`veil/src/platform` | 一切外部输入/IO/解析失败**必须返回 `Result` 并降级**，不得 panic；诊断经 `diag`/`eprintln` 归因 | 直接面对文件/网络/系统 API，失败是常态而非异常 |
| 编排层 | `veil` 顶层（`lib.rs`/`cli`/`export`） | 把机制层错误转为用户可见反馈；启动期致命错误弹框退出；运行期错误保证主循环不中断 | 唯一能与用户交互的层，负责"信任显性化" |

**层间错误流向**：策略层 `EditError` → 机制层返回本层错误枚举（`veil-ui::UiError`、
`veil-mermaid-offline::MermaidError`、`veil::platform` 各子模块枚举）→ 编排层经
`From`/显式 `match` 转用户可见反馈（模态/通知/弹框）。跨层不抛异常，只传 `Result`；
原始原因经 `source()` 或结构字段保留，不得压扁为字符串。

## 3. 恢复行为矩阵

> 每行均可 grep 定位。`U=crates/veil-ui/src`，`V=crates/veil/src`，`P=V/platform`，`M=crates/veil-mermaid-offline/src`。
> 定位方式统一为「文件 + 符号名」（2026-11-29 语义拆分后不再记录行号，行号随拆分/格式化即过期）；
> `grep -rn '符号名' U V P M` 即可命中当前实现。模块目录见 `architecture-layering.md` §2。
> "诊断归因"列描述失败时原始原因如何被保留。

| # | 失败点 | 源码位置 | 失败分类 | 恢复动作 | 用户可见性 | 诊断归因 | 守护测试 |
|---|---|---|---|---|---|---|---|
| 1 | 文档加载 | `V/lib.rs` `load_document`；`P/error.rs` `open_failure_text` / `OpenFailure` | IO / 非 UTF-8 | `OpenFailure` 归因 → 空白草稿开窗 | 首帧可重试模态 | 是：`OpenFailure` 保留路径+IO 种类+原因+下一步 | `open_failure_text` 各分支 |
| 2 | 数学渲染（非法 tex） | `V/lib.rs` `LatexMath::render`；`U/math.rs` `MathRenderer` | TeX 解析/光栅 | `Err` + 记忆失败 | 源码显示 | 是：`MathError { stage, detail }`（latex-rust 原文）+ stderr | `invalid_tex_errs_for_source_fallback` |
| 3 | 数学字体初始化 | `V/lib.rs` `math_renderer`（`NoMath`） | 字体内嵌加载 | `NoMath`/`NoExport` 恒 `Err` | 公式降级源码、导出拒绝 | 是：`Err` + stderr | 见 §4 门禁 G-数学字体 |
| 4 | 本地图片加载 | `V/lib.rs` `FsImages::load` / `decode_png_rgba` | IO / 解码 | `Err` + 记忆失败 | alt 文本 | 是：`ImageError { stage, detail }`（WIC HRESULT 结构化）+ stderr | `image_loader_rejects_non_png_bytes`、`image_loader_reports_wic_failure` |
| 5 | 远程图片加载 | `U/app/assets.rs` `App::poll_remote_images`；`V/lib.rs` `FsImages::request_remote` / `poll_remote` | 网络 / 解码 | 记忆失败 + 通知 | alt + 状态栏 | 是：`HttpError`/`ImageError` 注入 `remote_failed`，原因 stderr（G1 已补） | 远程失败注入用例 |
| 6 | mermaid 渲染 | `M/engine.rs` `Session`、`M/render.rs` `Session::render`；`U/app/assets.rs` `App::trigger_mermaid_auto` / `poll_remote_images` | JS / 超时 / SVG | `Err` + 三次熔断 | 源码 + 原因通知 | 是：`MermaidError { stage, detail }`（QuickJS 原文）裁剪进状态栏 | mermaid 失败计数用例 |
| 7 | 剪贴板初始化 | `V/lib.rs` `clipboard`（`Noop`） | arboard | `Noop` 兜底 | 无（Ctrl+C/V 静默无效） | 是：stderr | 见 §4 门禁 G-剪贴板 |
| 8 | 文件保存 | `V/lib.rs` `Fs::save`；`U/document/doc_state/save.rs` `App::save` | 写 / rename | 清 tmp + `Err` + 保脏 | 模态/通知 | 是：`IoError { op, path, source }` 保留路径+原因 | `fs_save_removes_tmp_when_rename_fails` |
| 9 | 资产迁移 | `V/lib.rs` `FsAssets::migrate_relative_assets` | IO / 越界 | 逐项跳过，另存继续 | 数量通知 | 是：`AssetMigration::failed` 记录失败项 | `migrate_relative_assets_*` |
| 10 | HTTP 抓取 | `P/http.rs` `HttpFetcher::request` / `fetch_once` / `validate_host` | URL / HTTP / 线程 | URL 校验回传 Err；spawn 失败回传 Err（G3） | 经 #5 降级 | 是：`HttpError` 结构化变体（URL/重定向/WinHTTP/线程） | `actual_loopback_peer_fails_closed` 等 |
| 11 | IPC 单实例 | `V/lib.rs` `run`；`P/ipc.rs` `read_frame` / `write_frame` / `PrimaryInstance::acquire` | OS / 帧 | 入口 `Err` 退出；运行期帧失败诊断后继续（G4） | 模态 | 是：`IpcError`；入口模态、帧失败 stderr | IPC 帧/超时用例 |
| 12 | 打印 | `P/print.rs` `WinPrint::print` / `run_print_job` / `run_layout_job` / `build_print_layout` | Win32 / GDI | 用户取消静默；API 失败诊断（G5）；版面失败回退 | 通知/模态 | 是：`PrintError`（启动/新页/中断/结束阶段变体）+ 错误码 stderr | 打印版面回退用例 |
| 13 | HTML 导出 | `V/export/mod.rs` `HtmlExporter::export_html`；`U/document/doc_state/export.rs` `App::ensure_mermaid_for_export` | 媒体 / IO | 公式源码、图片 alt 或 `Err` | 模态/降级产物 | 是：`UiError::Export(ExportError)` / `MediaError` | 导出失败通知用例 |
| 14 | PDF 导出 | `P/pdf_media.rs` `PdfMedia::image` / `PdfMedia::math`；`P/print.rs` `try_native_pdf` | 媒体 / IO | 公式经 `catch_unwind` 隔离为 Err + 媒体降级 | 模态 | 是：`MediaError::{Math,Image}` + `PrintError` | `math_image_becomes_image_xobject_in_pdf` |
| 15 | 配置/主题加载 | `U/app/mod.rs` `App::new`（`ConfigStore::load` → `decode_config`）；`U/app/theme_config.rs` `App::save_config`；`U/theme/parse.rs` `decode_config` | TOML / IO | 解析错→默认+通知；读取 NotFound 静默、其余诊断（G2） | 解析错通知 | 是：`ConfigParse.ignored` + 解析原因；读取失败 `UiError::Io` | 配置损坏/忽略用例 |
| 16 | 快照/会话/恢复 | `U/document/doc_state/autosave.rs` `App::maybe_recovery_write`；`U/document/doc_state/save.rs` `App::save`；`U/document/recovery.rs` `decode_recovery` | IO / 损坏 | 写失败 `Err` 重试 + 通知；坏恢复清除 | 部分通知 | 是：`RecoveryError` 结构化损坏原因 + stderr/通知 | 恢复写入失败用例 |
| 17 | 文件监听 | `P/watch.rs` `NotifyWatcher::watch` / `NotifyWatcher::poll`；`U/document/doc_state/watch.rs` `App::poll_external` | notify | watch 失败 `Err` 继续编辑；错误事件诊断后跳过（G6） | 初始化通知 | 是：`WatchError::Path { dir, detail }` + 事件错误 stderr | `same_target` 过滤用例 |

## 4. 恢复门禁（回归测试）

为每条关键恢复路径常驻"注入失败 → 断言不 panic + 降级或可归因 Err"的测试。
已在矩阵"守护测试"列标注对应测试名。本规约要求：

- **G-数学字体**：构造数学字体不可用的 fake，断言 `NoMath.render` 与 `NoExport.export_html` 恒返回 `Err`（公式降级源码、导出拒绝），进程不 panic。
- **G-剪贴板**：构造剪贴板初始化失败的 fake，断言 `Noop` 各方法安全返回（`None`/空），不 panic。
- **G-远程图片**：注入失败结果，断言进入 `remote_failed` 记忆并保留诊断（G1）。
- **G-文档加载**：注入不存在/非 UTF-8/无权限路径，断言 `OpenFailure::{NotFound,NotUtf8,Denied}` 归因正确且 `open_failure_text` 含下一步。
- **G-配置**：注入损坏 TOML → 默认配置 + 可见通知；注入读取失败 → 默认配置 + 诊断（G2）。
- **反向验证**：人为把任一恢复路径改为 `panic!`，对应门禁测试必须失败（验证后还原）。

## 5. 错误类型层级决策

**结论（2026-11-29 修订，取代原"保持 `Result<_, String>`"的裁决）：每层返回本层错误枚举，
跨层只用 `From`/显式 `match`；不引入 thiserror/anyhow，`Display` 手写并复用既有 i18n 词条。**

| 方案 | 收益 | 代价 | 裁决 |
|---|---|---|---|
| 每层一个/一组错误枚举，结构化字段 + `Display` + `Error::source` | 失败原因可穷尽 match、可归因；字符串不再充当类型；门禁可机械验证 | 需逐模块迁移；`Display` 需保持文案逐字一致 | **采纳** |
| `Result<_, String>` + i18n | 认知负担低、文案天然完整 | 无法穷尽处理、无法按层约束、文案与机器判定原因混为一谈；189 处字符串错误不可门禁 | 取代 |
| 引入 thiserror/anyhow | 少写样板 | 新增依赖与发行体积；两套派生模型并存；与"手写、可审计"风格不符 | 否决 |

理由：恢复策略仍是"按失败点统一定义降级动作"（§3 矩阵），但错误载体必须是类型而非文本：
编排层要知道"是 URL 非法、私网地址被拒、还是 WinHTTP 错误码"，才能在不改变降级动作的前提
下保留可归因诊断；字符串错误让这类判断只能靠子串匹配。手写枚举避免新依赖，`Display` 复用
既有 i18n key，因此用户可见文案与迁移前逐字一致。

门禁（`crates/veil-ui/tests/boundary_guard.rs`）：
- 产品源码（排除测试模块与测试目录）未类型化错误 `Result<_, String | &str | &'static str>` 计数为 0；
- 产品路径无 `pulldown_cmark`（渲染只能经 `veil_core::html`）；
- 四个产品 crate 的清单不含 `thiserror`/`anyhow`；
- 任意产品源码单个 `.rs` ≤1500 行（唯一豁免 vendored `html/entities.rs`，全局规则、无目录白名单）；
- 产品源码不得出现通用不透明诊断兜底 `Opaque`/`OpaqueOrigin`（防止字符串错误换皮回潮）；
- `veil-core/src/syntax/**` 不得引用 HTML 渲染器（`crate::html` / `veil_core::html` / 非 `super::` 的 `html::`），
  保证「语法 → IR」单向。

### 5.1 第三方不透明诊断允许清单

`UiError::ThirdParty { source: ThirdPartySource, detail }` 是唯一允许承载「无法归因到本仓库
阶段」的第三方原文的通用通道；能判定失败阶段的第三方错误用各自具名变体承载（下表）。
`ThirdPartySource` 是穷尽枚举，**没有 `Other` 兜底**，新增来源必须同时更新本节与矩阵。
审计结论（2026-11-29）：现有构造点均已落入具名 stage 变体，`ThirdParty` 暂无调用点；
保留它是为了禁止未来退回到泛化字符串兜底，而不是新增一个可随意使用的入口。

| 来源 | 为什么无法在本仓库内类型化 | 当前承载方式 |
|---|---|---|
| `Winit` | `winit::error::{EventLoopError, OsError}` 与窗口创建失败只提供 `Display`，内部错误种类由操作系统/平台后端决定，winit 不暴露可穷尽枚举 | 平台层先收敛为具名 `PlatformError::{EventLoopCreate, EventLoopRun, Startup}`；仅当某路径确实只剩原文时才允许 `ThirdParty::Winit` |
| `QuickJs` | JS 异常是引擎内字符串（`ctx.exception()`），没有稳定的错误码/阶段；Mermaid 源码本身也会产生任意异常文本 | `MermaidError { stage, detail }`（stage 由本仓库判定，detail 为 QuickJS 原文） |
| `Wic` | COM HRESULT 可结构化（`ImageError::Hresult { op, hr }`），但编解码器附加的诊断文本只能整体取回 | `ImageError { stage, detail }` / `ImageError::Hresult`；HRESULT 不丢失 |
| `LatexRust` | TeX 解析/排版/光栅失败以 `Display` 文本返回，无稳定错误种类 | `MathError { stage, detail }`（stage 由本仓库在调用点判定） |
| `CosmicText` | 字形整形/断行失败属内部不变量（布局路径按 bug 处理，不降级），不进入产品错误路径 | 不构造；若未来出现可归因边界，先用 `ThirdParty::CosmicText` 并更新本节 |

**禁止**：本仓库可归因的失败（IO、配置 TOML、CLI 参数、导出、恢复文件、状态机）不得构造 `ThirdParty`；
测试门面/替身只能构造 `UiError::PortUnsupported { port, detail }` 或（仅 `#[cfg(test)]`）`Stub`，
二者都不进入产品路径。门禁 `product_sources_do_not_use_generic_opaque_diagnostics` 阻止通用兜底回潮。

## 6. 已知约束与合理设计（不改代码，记录在案）

- **PDF 数学公式的 `catch_unwind` 在 release 失效**：`pdf_media.rs:64-68` 用 `catch_unwind(AssertUnwindSafe)` 把 latex-rust 内部 panic 隔离为 `Err`（dev/test 有效）。release 为 `panic="abort"`，`catch_unwind` 不生效——若 latex-rust 在极端 TeX 下 panic，release 仍会 abort。这是 spec 明确不做的"进程级 panic 恢复"；缓解依赖"latex-rust 极少 panic"与 dev 期测试覆盖。不改变 release profile。
- **watch 错误事件跳过是有意设计**：`watch.rs:94-99` 注释明确——notify 错误事件（如缓冲区溢出）不改变"磁盘上是哪一版内容"，跳过以避免一次错误吞掉同批次真实事件。G6 仅补诊断，不改变跳过语义。
- **首次运行配置文件不存在属正常**：`app.rs:1100` 对 NotFound 静默用默认配置是正确行为；G2 只把 NotFound 之外的读取失败补诊断。
- **打印"用户取消"静默**：`print.rs:721` 用户取消不打断工作流是正确行为；G5 只把 API 失败（`CommDlgExtendedError` 非 0）补诊断。

## 7. 与既有守卫的关系

- 本文档定义"错误如何恢复"，`architecture-layering.md` 定义"依赖如何分层"，两者正交。
- 恢复路径的**回归**由 §4 门禁测试守护；层间**依赖方向**由 `boundary_guard.rs` 守护。
- 新增外部输入失败点时，必须先在矩阵登记其恢复动作与守护测试，再提交实现。
