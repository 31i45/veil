# Changelog

Veil 版本迭代记录。每个版本的详细修复清单见对应 git tag 的 commit log。

> 历史条目中的依赖版本、advisory 数量、测试数与体积属于当时版本，不代表当前状态。当前事实以
> [`docs/facts/status.md`](docs/facts/status.md) 与 [`docs/facts/dependencies.md`](docs/facts/dependencies.md) 为准。

## v3.1.6 — 2026-12-20

> 收敛版：不新增产品功能、不改视觉契约与渲染实现。目标是让目录、文档、发布链回到同一套事实。

### Release / CI

- `release.yml` 由 8 job / 1100 行收敛为**单个 Windows job**：版本对齐 → 构建 → 全量串行测试 →
  fmt → clippy → 许可清单 → `cargo deny` → PE 契约 → 体积与离线引擎门禁 → tier-0 冒烟 →
  可选签名 → SBOM → SHA-256 → bundle → 安装包校验 → 发布 → 清理陈旧资产。
- `ci.yml` 由 6 job 收敛为 2 job：`gate`（fmt / 全量测试 / 写盘洁净 / clippy / 许可 / SBOM / deny /
  CommonMark / GFM / 体积预算 / 分层信号表）与 `probes`（tier=pr）。
- 删除 `linux.yml`、`qa-interactive.yml`、`core-portability.yml`：Linux 线冻结，仓库不提供
  自托管交互 runner；交互层与四项性能预算明确记为 `NOT_RUN`，不再以“永久排队/永久红”伪装成门禁。
- 删除随发布链收敛失效的脚本：`release_parity.py`、`release_signing_contract.py`、
  `release_manifest.py`、`repro_build.ps1`、`packaging/windows/make-portable.ps1`、
  `qa_gates_selftest.py`、`qa-gates-selftest.ps1`、`signing_dryrun_test.ps1`。
- **门禁工具全部改为 Rust**：新增 workspace 成员 `tools/xtask`（`cargo run -p xtask -- ...`），
  接管 `env-guard`、`probe`（原 `probe_gate.py` + `qa_manifest.py`）与 `digest`
  （原 `rebuild_digest.py` / `rebuild-digest.ps1`）；删除全部 Python 门禁脚本与 CI 中的
  `python` 调用。直接原因：Windows runner 的 cp1252 控制台会让 Python 打印中文时抛
  `UnicodeEncodeError`，使 probes job 假红。
- 探针清单与源码重新对账：登记 4 条 `probe_pixel_baseline` 交互探针（tier=interactive），
  删除 `unimplemented!()` 的占位 `present_to_window_requires_real_surface`，清单计数改为
  28 行 / 27 个测试函数（pr 4 + interactive 24）；修正两条永远无法命中的 `probe_pattern`。
- `xtask probe` 在匹配 `probe_pattern` 前剥离 libtest 的 `test <name> ... ` 前缀，
  使 `^PROBE ...` 在 `--nocapture` 下真实命中；判定强度不变（1 行 test result、passed==1、禁 SKIP）。
- **安装包修复**：删除 ISCC 不支持的 `--no-ide-signtools` / `--no-signing`，Sign Tool 定义改用
  `/S<name>=<command>`；补齐 `installer/veil.iss` 缺失的 `TaskSelected`（`[Code]` 段），
  这是 R23 合入的关联逻辑首次被真正编译时暴露的真实编译失败。

### Signing

- 取消 `ALLOW_UNSIGNED_BETA` 与 `veil-setup-*-UNSIGNED-BETA.exe` 命名：未签名是**显式常态**。
  `release-record.json` 记录 `artifact_class=unsigned` / `signing.status=unsigned`，产物保持
  `veil.exe` 与 `veil-setup-<version>.exe` 规范名，发布说明、README 与事实页一致写明 UNSIGNED。
- 配置 `VEIL_SIGNING_CERTIFICATE_BASE64` / `VEIL_SIGNING_CERTIFICATE_PASSWORD` 时，同一流水线执行
  Authenticode + RFC3161 并在发布前验签；`tools/installer.ps1` 按记录校验，并对 unsigned/signed
  两种记录都要求 `status=passed` 与 `release_ready=true`。

### Docs / Repository

- 版本升到 `3.1.6`；`Cargo.lock`、`packaging/linux/veil.spec` 同步，Linux 打包文件标注为未启用脚手架。
- 双 README、`SECURITY.md`、`SUPPORT.md`、`WINDOWS-ACCEPTANCE.md`、`docs/facts/status.md`、
  `docs/review/external-matters.md`、`RELEASE-PLAN.md` 统一到同一套发布事实，删除
  “workflow 不是 fail-closed / ST9 未实现 / release-signing 同批 / ALLOW_UNSIGNED_BETA” 等过期措辞。
- `RELEASE-PLAN.md` 重写为当前发布 SOP（触发、门禁、资产、NOT_RUN、回滚）。
- 清理本地构建产物与旧归档（`target/`、`release-bundle/veil-v3.1.5*`、`.tmp/`、`.screenshots/`、`__pycache__/`）。

## Unreleased — 文档真相纠偏（p1/docs-truth）

> 仅文档与 docs_policy 测试；不改业务代码，不改视觉契约。

### Docs

- 建立单一事实源：新增 `docs/facts/README.md`（状态词表 `PASS` / `ATTESTED` / `NOT_RUN` 与更新规则）、
  `docs/facts/status.md`（版本、测试口径、DPI/IME/D6 证据状态）、`docs/facts/dependencies.md`
  （产品层 10 个直接外部依赖与 1 条 advisory 豁免）
- `SECURITY.md`：产品层外部依赖 11 → **10**（`pulldown-cmark` 是 `veil-core` dev-dependency）；
  advisory 豁免 3 → **1**（仅 `RUSTSEC-2026-0192`；bincode/rustix 两条已在 v3.1.4 移除）；
  `rquickjs 0.9.0` → **`rquickjs 0.14.0`**；修正 `inline.rs` / `export.rs` / `paint.rs` /
  `interaction.rs` 等拆分后的失效路径与函数名
- `README.md` / `README.zh-CN.md`：英文版历史门禁的「当前 v3.1.4」改为 **v3.1.5**；
  DPI / IME / D6-02 状态统一为 `PASS` / `ATTESTED` / `NOT_RUN`，并链接 `docs/facts/status.md`
- `docs/design/terminology.md`、`docs/design/exception-states.md`：`i18n.rs`、`view/settings.rs`、
  `paint.rs`、`view/layout.rs`、`app.rs`、`doc_state.rs` 等拆分前路径改为当前模块文件
- `docs/qa/audit-checklist.md`、`docs/qa/quality-baseline-2026-12-07.md`、
  `docs/qa/stage1-evaluation-2026-12-07.md`、`docs/review/deferred-and-manual-register-2026-11-27.md`：
  D6-02 统一为 `PASS`（`dpi.jsonl` 四行 PASS + 四张截图），D6-03 微软拼音统一为 `ATTESTED`
  （`ime-result.md` + 截图），微软五笔统一为 `NOT_RUN`
- 历史策略/营销文档：删除「碾压」「最快」「永久放弃 Linux」「安装器永远不做」等过期或不可审计表述；
  `docs/analysis-architecture-and-competitor-gap.md`、`docs/04-strategy-execution-plan.md`、
  `docs/perfect-writing-surface-strategy.md` 明确标注历史快照，平台与分发边界改为「Windows 优先；
  Linux/移动端 P2 后再评估；可选 per-user 安装器已落地」
- `docs/manual-test-veil.md`：核验基准从 v3.0.0 / 14,012,928 B / `ff23c4d9…dd25d0` 更新为
  v3.1.5 / 14,280,192 B / `d4e3a370…d611826a`，并把 `NOT RUN` 统一为 `NOT_RUN`
- `docs/design/visual-contract.md` 纳入 `LIVING_DOCS`：路径由 `visual-tokens` 同批修复，
  单独应用 docs patch 会在路径检查失败；验收面是 docs-truth + visual-tokens 合并树
- `docs_policy` 新增 **6 项**最小机械一致性检查：事实源（版本/依赖数/advisory）、README 版本、
  现行文档代码路径、D6-02/D6-03 证据状态词表、过期营销短语、发布签名文档与 `release.yml` 实际行为一致
- 签名口径：README（双语）、SECURITY、SUPPORT、`docs/facts/status.md` 与
  `docs/review/external-matters.md` 声明 fail-closed 门禁由 `release-signing` **同批**提供：
  合并后 `release.yml` 无证书构建前 `exit 1`、发布前校验 Authenticode；单独应用本 docs patch 时
  `release.yml` 仍是旧行为（`UNSIGNED` + `exit 0`、发布前不验签），不得把 fail-closed 写成已生效；
  `ALLOW_UNSIGNED_BETA` 只构建测试工件、不发布、最终仍 `exit 1`

## v3.1.5 — 2026-12-14

> 补丁版：`v3.1.4` 之后 2 个提交。无产品功能新增；修复 Issue #14（源码模式长行横向溢出窗口），并把跨平台哨兵降为手动触发。

### Fixed

- Issue #14：源码模式「纯文本行视图」的长物理行按版心软换行，不再横向溢出窗口右缘。折行与正文同口径（UAX #14：CJK 逐字可断、行首/行尾禁则生效、超宽单词回退逐字形断行）；一物理行仍是一个合成块，文档字节与保存结果不变
- 源码模式的视口外行高按折行数预估：滚动条与总高不再在长行进入视口时才突然伸缩
- 回归锁：`source_plain_long_line_wraps_within_content_width`、`source_plain_wrapped_line_navigates_by_visual_line`、`source_plain_offscreen_long_line_estimate_counts_wrapping`、`source_plain_long_code_line_keeps_blank_line_model`

### Changed

- 新增 `core-portability.yml`：`veil-core` 的平台无关性检查改为维护者 `workflow_dispatch` 手动触发，不参与 push / tag 门禁，也不是 `release.yml` 的依赖。理由与此前移除 Linux CI 一致：Veil 只发布 Windows 产物，日常发布不为此消耗门禁时间

### Docs

- 发布前清理：删除本地 `target/`、空目录与旧日志，仓库内只保留当前实现、可复现脚本与仍被文档引用的证据
- README 双语文档同步版本号、发布事实与工作流清单

## v3.1.4 — 2026-12-08

> 补丁版：`v3.1.3` 之后 30 个提交的收敛发布。无产品功能新增；包含 CommonMark 残余清零、性能与高亮缓存回填、视觉契约清偿、菜单溢出修复与质量门禁补强。

### Added

- AST 结构金样（21 份）与确定性往返 fuzz harness；CI 单独暴露 AST 与 fuzz 门禁
- 质量审计基线、可执行检查表、issue 模板、agent 角色与语料分类；`docs/qa/quality-baseline-2026-12-07.md` 记录真实命令与指标
- 回归锁：Unicode/空格文件名往返、菜单快捷键冲突、只读目标保存、PDF 字体子集、CRLF 跨行移动、标题/列表退语法、混合媒体滚动探针、Mermaid 异步预览 SVG 缓存

### Changed

- CommonMark 残余清零：结构 652/652、精确 HTML 652/652；行内 650/652，剩余两项为产品 GFM 裸 URL 自动成链的已知偏差
- 全量排版门禁口径修订：`<100 ms` 保留给端到端首帧，全量顺序排版改为后台/导出 `<300 ms` 回归护栏；不采用 Basic 塑形、估算块高或延迟高亮等降质方案
- 代码块高亮复用缓存并跳过围栏行；Mermaid 异步预览按同源同主题缓存 SVG，重复预览请求 80.1 → 8.4 ms
- 视觉契约：新增 `border_strong` 区分功能描边与装饰 chrome；滚动条闲置 alpha 对齐阶梯，悬停/拖动对 `chrome_bg` ≥3:1
- 菜单与弹层统一走 `popup_layout_bounded`：长菜单不越窗口底边，支持滚轮/键盘滚动并绘制细滚动条
- CI 与发布聚焦 Windows 单产物：删除 `core-linux` job；`veil-core` 仍保持平台无关，但不再维护 Linux CI 覆盖，避免为不存在的 Linux 产品消耗门禁时间

### Fixed

- Issue #13：高 DPI 下最近文件等长菜单越出窗口，末项不可达
- CommonMark 10 项 HTML 残余与中文标点/容器组合的导出差异
- 错误徽标改为 2px danger 环 + 镂空 + 感叹号线稿；新增浮层零位移与大纲停靠回归
- 清除占位 alpha 裸值 48，归入 20% alpha 阶梯
- 菜单快捷键提示与实际绑定不一致（30 条提示全部可达）
- 并行 CI 下回归锁的假红：loopback fixture 显式切回阻塞并改用 IPv4 回环地址；系统字体库回归锁改为初始化计数断言；QuickJS 病态 eval 子进程等待上限 5 s → 30 s，避免调度饥饿误判，同时仍能拦住中断器失效的无限循环
- 依赖审计：`serde_json` 1.0.154 → 1.0.157（修复 RUSTSEC-2026-0649 / RUSTSEC-2026-0650），`pin-project-lite` 0.2.18 → 0.2.19（解除 yanked）；移除 `deny.toml` 中已不再命中的两条例外

### Docs

- 视觉契约 §3.2/§7 改为可复算口径；三主题正文/次要文字/链接对比度纳入门禁
- Backlog 更新：B-07 并行排版架构仅登记；B-08 真机 150% 视觉走查 `NOT RUN`；B-09 高对比滚动条观感仅登记；B-10 已关闭
- 本版发布前清理：删除本地 `target/`（约 8.06 GB）、`bench/results/`、`.screenshots/`、本地 `evidence/`、忽略截图与旧 `release-bundle/`；仓库内被文档引用的历史审计证据与语法矩阵金样保留

## v3.1.3 — 2026-11-29

> `v3.1.2` 发布轮因 `THIRD-PARTY-LICENSES.md` 未随依赖清单同步，发布门禁在“第三方许可清单新鲜度”一步失败，未生成 Release；该 tag 已删除，避免被误当成已发布版本。本版为同一代码基线的修订发布：重新生成许可清单后按原计划交付。

### Build
- 重新生成 `THIRD-PARTY-LICENSES.md`（362 个 Rust 包），修复 v3.1.2 发布轮的许可清单新鲜度门禁失败

### Changed
- Markdown 渲染收敛为单一来源：`veil-core::html` 直接消费 AST 生成 HTML，产品导出与 PDF 脚注共用同一条路径；`pulldown-cmark` 退出产品依赖，仅保留为一致性门禁的测试参照
- CommonMark 一致性门禁的 Suite B 改为校验真实渲染器，基线由 627/628 上调到 630/631（精确/规范化）
- 产品源码中的 `Result<_, String>` 全部迁移为分层错误枚举（`UiError`、`MermaidError`、platform/编排层错误），`Display` 文案与迁移前逐字一致
- `syntax/block`、`syntax/inline`、`html`、`export`、`platform/pdf_layout` 按语义边界拆分为目录模块，单个逻辑模块 ≤1500 行

- UI 与平台编排模块按职责拆分：`app`、`editor`、`interaction`、`interaction_menu`、`view/layout`、`paint`、`view/table_strategy`、`view/settings`、`theme`、`i18n`、`document/doc_state`、`platform/pdf`、Mermaid 引擎；公开路径与行为不变
- 残余风险收口：打印任务返回 `PrintError`、多段落脚注以单空格连接、第三方诊断改为穷尽 `ThirdPartySource`、错误矩阵改为「文件 + 符号」定位

### Added
- 边界守卫新增 6 条门禁（共 13 条）：未类型化错误（`String`/`&str`/`&'static str`）、`pulldown_cmark`、`thiserror`/`anyhow`、全局 1500 行预算、泛化 `Opaque`、语法层不得依赖 HTML 渲染器
- 阶段评估：`docs/review/evaluation/evaluation-render-ir-errors-2026-11-29.md`

### Fixed
- 对抗审计残余风险收口：Mermaid 自动预览改为视口驱动 + 64 MiB 聚合位图预算（LRU，视口内 pin，导出后回压）；远程图片增加 60 s 总时限；QuickJS OOM 后自愈（清挂起异常 + GC，子进程探针验证）；首块近整页高代码块不再产生空白首页；10 MB 性能探针采样 9→21 使 p95 不再恒等最大值（预算未改）
- 对抗审计 P0/P1：2000 层引用/列表渲染栈溢出、剪贴板 HTML 深嵌套栈溢出、引用定义行尾反斜杠跨行吞正文、CRLF 文档行尾粘贴图片多出空行、长代码块后台高亮回填后布局不更新、超大单图被自身逐出、Mermaid 字体库每次重扫、换文档 Mermaid 位图串档、导出图片预算 TOCTOU 下溢、PDF 超长代码行越出版心、probe-gate 依赖被忽略的 `.trae` 夹具
- 导出本地图片拒绝带根/UNC 路径（含无源路径的草稿导出），避免打开导出件时隐式访问本地或 SMB 资源

### Docs
- 新增对抗审计台账 `docs/review/adversarial-audit-2026-11-29.md` 与阶段评估 `docs/review/evaluation/evaluation-adversarial-audit-2026-11-29.md`
- 发布文档纠偏：v3.1.1 实际发布产物为 **UNSIGNED**（未配置签名 secrets），双 README、商业落地页、PRIVACY 与外部事项清单统一为真实状态；生产签名的三条候选路径、触发条件与轮换责任写入 `docs/review/external-matters.md`
- 仓库清理：删除 `target/`、`bench/results/`、空的 `.screenshots/` 与本地产物，移除已被现行报告取代的生成型 QA 报告；仓库只保留当前实现、可复现脚本与仍被引用的证据

## v3.1.1 — 2026-11-28

### Added
- 「编辑」菜单与命令面板新增「复制代码块」（`Ctrl+Shift+C`）；光标不在围栏代码块内时菜单项置灰并给出原因
- 可读下限放不下时，宽表自动进入可读模式并显示主题化横向滚动条：可拖动滑块、点轨道跳转，Shift+滚轮仍可用

### Changed
- 表格混排单元格（行内代码/粗体）按实际样式字宽测量折行，不再按默认字宽估算；文字、网格线、底色与合成位图统一裁切在表格矩形内
- 默认压缩采用「可读下限优先注水」：短列先保到 `MIN_COL_WIDTH`，缺口只由长列承担
- 应用图标垂直光学居中：256px 基准帧的 V 墨迹偏移由 4.5px 收敛到 0.5px，并同步重生成多尺寸 ICO 与窗口 32×32 RGBA

### Fixed
- Issue #11：宽表格文字越出版心、画到窗口右缘之外的问题
- 菜单快捷键提示与实际绑定的一致性（30 条提示全部可达）

### Docs
- 新增 `docs/review/icon-audit-2026-11-28.md` 与 `docs/review/menu-shortcut-audit-2026-11-28.md`
- 台账关闭「五笔」「实体打印」两项（用户决定不做），DPI 逐档命中记为「用户人工确认 PASS」

## v3.1.0 — 2026-11-28

`v3.0.2` 之后共 143 个提交。本版为 v3.0.2 之后的首个发布版本，包含用户可见的新能力，因此按语义化版本升 minor。

### Added
- 可搜索命令面板（`Ctrl+Shift+P`），覆盖全部菜单命令并可直接执行
- 打印快捷键 `Ctrl+Alt+P`
- 设置面：正文行高可配置并暴露到设置面板、可搜索的字体族选择弹层、键盘可导航的设置面板、界面语言手动选择（自动 / 中文 / English，重启生效）
- 源码模式「纯文本行视图」开关（`source_plain_lines`，默认开）：每个物理行（含空行）都可寻址，关闭后回到块布局源码视图；两种排版保存字节相同
- 输入法：组合串窗口锚定光标、预编辑文本可读；微软拼音真机六步 PASS（预编辑、上屏、第 2 候选、行首/行尾、表格单元格、Esc 哈希不变）
- 高对比度主题响应 `WM_SYSCOLORCHANGE` 实时切换；1.0–2.0 缩放下的像素对齐
- 异常状态矩阵（44 格）与中性空态；任务复选框等宽绘制；Mermaid 块「渲染中…」胶囊；被全局策略阻止的远程图片可就地允许并立即重试
- 主题：alpha 阶梯与确定性内容状态堆叠；浅色代码块 7 个 token 全部 ≥ 4.5:1；`mark` 与公式失败配色由主题派生
- 安全：本地图片路径限制在文档目录内；SVG 光栅化入口收窄；威胁模型与逐表面回归测试

### Changed
- 语法矩阵扩展为 175 条契约用例 + 生成式相邻/容器组合，合计 2148 条用例，跨 7 个表面执行；26 个 NOT RUN 归零
- 容器内的 Mermaid 围栏块提升为独立图表块（列表项/Callout/引用），不再降级为代码
- PDF / 打印分页统一：表格只在整行边界分页并在续页重复表头；超高行不再从行中间硬切；短代码块整块移页；高于一页的显示公式等比缩放到一页内。打印与原生 PDF 使用同一规则
- PDF 位图改为 Flate + PNG predictor，整档 10.26 MB → 341 KB
- HTML 导出：TOC、标题锚点、图片与硬换行处理对齐渲染面
- 性能：首帧增量排版、非关键启动工作延后、字体按需加载、代码块光栅优化、语法预热、几何重算后保持光标可见；10 MB 单块首键 p95 976 ms → 147 ms
- 文件 IO 与恢复：rename 失败清理孤儿临时文件；补齐只读、满盘、外部变更、写入中断的恢复矩阵
- 依赖升级：notify 9、rquickjs 0.14、toml_edit 0.25；移除 accesskit（本周期内先尝试接入后撤回，最终发行物不含该能力）
- 文档：术语表、视觉契约、全维度审计、完美表面台账与发布事实同步

### Fixed
- 浅色主题代码块语法配色重做，7 个 token 全部达到 WCAG AA 4.5:1 对比度
- HTML 导出补齐 H1–H6 样式，导出标题层级与屏幕一致
- 导出中 `mark` 与公式失败配色改由主题派生，深色导出不再出现亮黄块
- 空态改用中性色，危险色只用于错误与危险操作
- PDF 页边距范围统一为 5–50 mm，超范围值不再静默提升
- 快速打开区分「目录读取失败」与「无结果」
- 图片预览位图缺失与公式渲染失败给出界面提示
- 语法矩阵测试 NOT RUN 从 26 降为 0
- 自定义字族测试改为选择真正覆盖简体中文的已安装字族；环境没有任何覆盖字族时跳过而不是失败（CI 字体差异导致的假失败）

## v3.0.2 — 2026-11-24

### Added
- 打字机模式恢复：视图菜单开关，光标所在行固定在视口 42% 高度处，与专注模式互斥，不持久化（启动回默认）。该功能在 v2.0.0「双产物收敛」中被顺带删除（`remove typewriter/smooth-scroll knobs`），当时没有产品论证；本次按最小表面恢复——不进入配置项，也不写入 README 卖点

### Changed
- 界面语言改为启动时自动适配 Windows 显示语言：中文系统 zh-CN、英文系统 en-US、其他语言统一 en-US；508 条界面文案全量英译，英文系统不存在回退中文的缺口
- 不提供运行时手动切换；`VEIL_UI_LANG=zh-CN|en-US` 仅用于 QA，不是产品开关
- CLI、系统对话框、状态栏等用户可见中文已收进 i18n；`<img>` 无 alt 时的降级占位也随 UI 语言走（`[图片]` / `[Image]`）。诊断导出文件（支持/调试专用）仍保持中文，属产品边界

### Removed
- `.trae/` 移出版本控制，`.gitignore` 整体忽略该目录（本地 agent 工作区不再随仓库发布）
- 3 份 roadmap（v1.1 / v1.2 / v2.0）从 `.trae/specs/release-and-roadmap/` 迁至 `docs/roadmap/`

## v3.0.1 — 2026-11-23

**Patch release — 产品行为零变化，构建管道与仓库健康度全面清理**。所有改动为构建改进、文档更新、自动化验证落地、历史文件归档。

### Build & Pipeline
- `ci.yml` 新增 `core-linux` job（ubuntu-latest + cargo check/test veil-core），与 release.yml 中已有版本对齐
- `release.yml` 补齐 per-user 安装包链路：tag 版本一致性门禁 → 组装已验证 bundle → Chocolatey 安装 Inno Setup 6 → `tools/installer.ps1` 产出 `veil-setup-<version>.exe` + sidecar；Release 资产固定为 `veil.exe`、`veil.exe.sha256`、`veil-setup-<version>.exe`、`veil-setup-<version>.exe.sha256` 四件，SBOM 仅作构建证据不上传
- `deny.toml` 对 3 条 allowed RustSec（bincode RUSTSEC-2025-0141、ttf-parser RUSTSEC-2026-0192、rustix RUSTSEC-2026-0486）加 `reason` 字段说明风险等级、影响范围、当前无安全修复路径
- `cargo fmt` 零不一致；`cargo clippy` 零警告；`cargo deny check` 全绿（advisories ok / bans ok / licenses ok / sources ok）

### Docs
- README badges 6 → 9（新增 Build/Stars/Forks/Downloads，删除过时 "no installer" 字样）
- README 新增 Repository Structure 表格 + evidence/ ~343 MB 分级说明 + docs/ 子目录导航
- README + README.zh-CN.md NOT RUN 声明集中到 `## Trust & Verification Status` 章节（中英文各一），下载段落精简
- 中文 README ADR-012 重复条目删除
- 5 个根目录 evaluation*.md 归位 `docs/review/evaluation/`（git mv 保留历史）
- 新增 `docs/commercial/LANDING.md` + `LICENSE-FAQ.md`（中英各 2 份）
- 新增 `EVALUATION-FINAL-v3.0.md` 最终发布评价报告

### Test & Automation
- **walkthrough.ps1 打字→撤销→保存自动化全链路 PASS**（exit_code=0，40 steps 全 OK，VEIL_HOME 快照 54B → 79B → 54B 精确验证）
- evidence/not-run/automation/ 全量 4 个子目录（ci-static-verify / core-cross-platform-check / dpi-150-evidence / typing-verify）+ SUMMARY.md 汇总
- git stash `cargo-fmt-noise-task04` drop（纯格式噪声）

### Evidence Baseline（双 Review 全 PASS）
- `cargo clippy --workspace --all-targets -- -D warnings`: 0 warnings ✅
- `cargo test --workspace --lib`: 1313 passed / 0 failed / 12 ignored ✅
- `cargo test -p veil-core --test conformance --test gfm_conformance`: 2 passed ✅
- `cargo build --release --bin veil`: veil.exe = 13.40 MiB（≤14 MiB gate）✅
- evidence/ 总量 2192 files / ~343 MB（gitignored，仅摘要提交）

## v3.0.0 — 2026-11-21

**BREAKING**：只发布一个 `veil.exe`；Mermaid 改为进程内本地渲染。最终干净重建产物 2026-11-21（commit `0d229eb`，SHA 见 Notes）；UX 实测构建为同源码的 `8DF551F8…9B456763`，不是最终发布包；2026-11-20 为初版构建，其体积/SHA 仅作历史参照。

### BREAKING
- 停止发布 `veil-full.exe`：删除 `veil-full` bin、`required-features` 分支与 `target-full` 发布路径。**迁移：此前使用较大离线发行包的用户直接改用新的 `veil.exe`，能力不减**；文件关联与 `/register` 行为不变
- Mermaid 改为本地渲染：`mermaid-offline` 成为默认 feature，唯一产物内置 QuickJS + 完整 `mermaid.js`，图表源码永不离开本机
- 移除在线预览与在线图片链接：不再提供把图表源码发给第三方服务的渲染路径，也不再有「复制预览链接」动作；需要外部编辑时使用显式的「复制源码 / 在 mermaid.live 打开」（URL 不携带源码，产品自身不上传）

### Added
- 离线引擎惰性初始化：`OfflineMermaid::new()` 不再在进程启动时创建 QuickJS runtime 或加载 `linkedom` + `mermaid.min.js`；首次图表请求才初始化，没有 Mermaid 块的文档不再为空闲引擎付出约 41 MiB WorkingSet（D1 前置条件）
- 发布门禁改为单产物：`veil.exe ≤14 MiB`，且二进制必须包含离线引擎特征串（`QuickJS` / `linkedom`）

### Changed
- 发布管线只剩一条：一次干净构建（默认 feature）、一次串行测试、一次 clippy、一次门禁、一次冒烟、一份 SHA-256；`CARGO_TARGET_DIR` 统一为默认 `target`
- workspace 版本号升至 3.0.0

### Fixed（UX 工艺：反馈、焦点与可发现性，commits `eb8825a`、`3d6adf4`、`7c00765`、`345d8c6`、`77b88e2`、`ce038eb`、`c19a082`、`0d229eb`）
- 状态栏按「文件名 > 保存态 > 外部变更 > 源码模式」降级，长路径与窄窗口下不再截断「未保存 / 已保存」；移除与「未保存」重复的 ` *` 脏标
- 通知不再静默丢失：中段空间不足时依次压缩左文、占用右文、浮层显示；错误类通知不再 6 秒自动消失，保留到下一次通知或用户处理
- 导出失败提示补齐下一步；崩溃恢复提示说明恢复对象、时间与保存去向；未保存关闭对话框逐项说明保存 / 不保存 / 取消的后果，默认焦点为保存
- 菜单与右键菜单显示真实快捷键，禁用项显示原因；新增命令矩阵测试锁定同一动作单一主入口
- `Esc` 关闭查找、快速打开、设置、右键菜单后归还正文焦点，光标、选区与滚动位置不变；焦点环在浅/深主题下保持可见
- 首窗按 Windows 工作区收敛尺寸与位置，150% 小屏不再出现窗口超出屏幕或被任务栏遮挡
- 收尾修复 R1：700px 长名 + 脏态 + 错误通知不再挤掉「 · 未保存」与右侧统计，通知升级为状态栏上方浮层并完整折行
- 收尾修复 R2：文件菜单把禁用原因计入弹窗宽度，动作名与原因不再被中段省略，宽度上限 420 逻辑 px
- 收尾修复 R3：崩溃恢复提示改走浮层，完整保留恢复对象、恢复时间与保存去向
- 图片类失败提示补齐「原因 + 下一步」：读取、保存、格式不支持、文件缺失与远程加载失败均说明可执行的下一步，并新增测试锁定（commit `345d8c6`）
- 最小窗口 520×360：用户拖拽与配置恢复路径钳制到 520×360 逻辑，最小尺寸下错误通知与状态栏仍完整可读（commit `ce038eb`）
- 错误类通知常驻复验：链接不支持与图片格式错误通知在 7 秒后逐字节不变，不再随 TTL 自动消失（commit `77b88e2`）
- 链接与外部文件提示补齐「原因 + 下一步」：链接不支持 / 打开失败属错误类，通知 7 秒后逐字节不变；文件被外部删除 / 暂不可读沿用短时的状态提示（6 s），但文案已含现状与可执行下一步（commit `c19a082`）
- 失败文案全量穷举：新增 `all_failure_notices_offer_next_step` 锁测试，覆盖 A/D 类 51 个 Key（含 3 个致命启动、4 个 CLI），逐条断言现状词 + 「下一步」/「重启应用」，并显式排除 B/C 类纯引导与成功/状态提示；配置未保存与 Mermaid 快照失败补实拍（commit `0d229eb`）

### Fixed（Task 9A：两路评审可控 FAIL 闭环，commits `518ae84`、`97d3a60`）
- 普通远程图片默认关闭：仅在用户显式 opt-in（视图 → 允许远程图片）后才加载 http/https 图片，默认零后台网络；导出/PDF 永不包含远程资源
- `mermaid.live` 打开失败可见且可恢复：浏览器打开失败时给出用户可见提示与恢复动作，不再静默失败；菜单命名统一为「在 mermaid.live 打开」并补失败路径测试
- 非首窗创建失败用户可见：第二窗口创建失败时在现存窗口显示可见错误 + 恢复动作，现有文档不丢不关；补行为测试（`shell.rs` +370 行、`platform/error.rs`）
- `VEIL_HOME` 隔离 smoke：smoke 子进程使用独立临时 `VEIL_HOME` 且不传文档路径，不读写真实 `%APPDATA%\Veil` 或恢复真实用户文档；`tools/smoke_launch.ps1` 记录 SessionId/桌面可用性
- 20k 击键探针：新增 `perf_20k_blocks`（21,000 块 / 300 样本）覆盖 G2 门槛，当时构建（`ce038eb`）实测最差 p95 3.031 ms ≤ 16 ms（历史证据 `evidence/ux/final-v3/perf/run2.log`；最终产物复测见 Notes）

### Notes
- **最终发布产物（2026-11-21 UX 收口干净重建，commit `0d229eb`）**：14,012,928 B ≈ 13.36 MiB（门禁 ≤14 MiB，余量 667,136 B）；SHA-256 `FF23C4D9621D586E8EDCEE90FB7D573C6DF0665B98C4AE4A32FDFB974DDD25D0`（`FF23C4D9…DD25D0`）。UX 证据（`evidence/ux/after-v7/`、`final-v5/`）绑定的是同一源码的前一构建 `8DF551F8D363C73DE1F35887042BEC7775E5AB8D1FFEDB50F365AE7E9B456763`（同为 14,012,928 B，差异仅为 PE 时间戳），不属于最终发布包。历史参照：commit `c19a082` 为 14,011,392 B / SHA `B921300F…F237DE3B`（`after-v6/`、`final-v4/`）；commit `ce038eb` 为 14,010,880 B / SHA `FC6BCCD4…F9D01C`（`after-v5/`、`final-v3/` 为其历史证据）；commit `345d8c6` 为 14,010,368 B / SHA `17d8e081…beca5ee1`（`after-v3/`、`final-v2/`）；commit `77b88e2` 为 14,010,880 B / SHA `C24599BE…CC1269`（`after-v4/`）；commit `7c00765` 同为 14,010,368 B / SHA `25fea5f3…2b67`（`after-v2/`、`final/` 为更早的历史中间证据）；commit `97d3a60` 为 13,998,592 B / SHA `58c9ad0d…d4ab75`；2026-11-20 初版构建 13,995,008 B / SHA `3f7e164b…a596b`（均不作最终发布物校验）。
- **门禁**：最终机器可读发布记录 `evidence/release/release-record.json`（由构建输出 `target/release/` 下的同名文件在构建后归档；`target/` 为可再生产物）记录 build / size_gate / feature_gate（QuickJS + linkedom + mermaid 命中）/ smoke / tests / clippy / checksum / archive 全部 `status=passed`，`release_ready=true`（commit `0d229eb`）；最终一次 `veil-ui` lib 分项为 **1281 passed / 11 ignored**。此前 commit `c19a082` 为 1280 passed / 11 ignored，commit `ce038eb` 为 1278 passed / 11 ignored，commit `97d3a60` 的串行 `cargo test --workspace --release -- --test-threads=1` 记录为 **1919 passed / 0 failed / 15 ignored**；2026-11-20 初版构建记录为 1911 passed / 15 ignored（均为历史参照）。
- 构建与门禁原始记录见 `evidence/release/v3-build.md`（初版）与 `evidence/release/release-record.json`（最终；`target/` 已清理，可用 `tools/release.ps1` 重建）

## v2.0.1 — 2026-11-20

首次双产物发布（v2.0.0）被 CI 测试非确定性阻断，本版只修门禁与测试，不改产品行为。

### Fixed
- `remote_svg_mock_succeeds_for_preview_and_export` 看门狗从 2s 提升到 30s：首次 resvg/fontdb 初始化在冷缓存、高并发 runner 上可能超过 2s；该测试验证正确性而非延迟
- 深色 mindmap 标签对比度改为检查字芯（前 10% 最实心像素）而非中位数：抗锯齿边缘占比随平台字体/hinting 变化，CI 与本地中位数可差 2:1，导致同一主题假失败；字芯仍需 ≥ WCAG AA 4.5
- 发布产物新鲜度：CI 与 release 在 rust-cache 恢复后清理工作区 crate（保留第三方依赖缓存），防止缓存指纹时间戳比 checkout 源码新时复用旧测试二进制（v2.0.0 发布日志已出现指向旧源码行号的 panic）

## v2.0.0 — 2026-11-20

双发行产物：`veil.exe`（远程 Mermaid）+ `veil-full.exe`（完全离线 Mermaid）。

### Added
- `veil-full.exe`：新增 `crates/veil-mermaid-offline`（rquickjs 0.9 + 完整 `mermaid.js` 11.12.0 + linkedom headless DOM），Mermaid 图表全程本地渲染、零网络；与 `veil.exe` 共用同一 `lib::run()`，只有渲染器实现不同
- 构建：`mermaid-offline` cargo feature + `src/bin/veil-full.rs`（`required-features`）；`release.yml` 以隔离的 `target-default` / `target-full` 同时构建/上传两个 exe 与 SHA-256，并加体积硬门禁（`veil.exe` ≤10 MiB、`veil-full.exe` ≤14 MiB）
- 发布门禁：默认版按 ASCII 内容特征负向检查 QuickJS/linkedom/cytoscape/fcose，完整版正向检查同样的引擎特征（不再检查 `include_str!` 不保留的 `mermaid.min.js` 文件名）；Cargo test/clippy 的非零退出码不再被管道吞掉，Clippy 覆盖 `--all-targets`
- Mermaid 快照：`mermaid_insert_url` 旧键静默忽略，两个发行版都始终写本地 `assets` 相对路径，绝不插入 mermaid.ink URL。源码始终是唯一真值，光标进入显示代码底色/等宽字体的围栏，快照被明确表达为独立且可能过期
- 在线预览提示：`veil.exe` 自动渲染可见 Mermaid 块同样会把源码发给 mermaid.ink，首次自动请求显示一次性第三方提示，不再静默上传；离线实现不提示
- 零级发布门禁：新增 `tools/smoke_launch.ps1`，对两个 release exe 验证「主窗口可见 + 标题正确 + 进程存活 + 无 stderr panic + 正常关闭」；`release.yml` 在两个 exe 构建后执行冒烟，失败即阻断发布

### Changed
- 字体：文本光栅化把行基线（含上下标偏移）吸附到整数物理像素，消除行基线小数带来的垂直亚像素模糊；布局、光标、选区与命中几何不变。拉丁优先字体栈经实际解析与 A/B 目检后否决，维持 `Microsoft YaHei UI` 优先并记录原因
- 导出 PDF 失败语义：保留既有目标文件，显示可操作错误（中文字体/目标路径/权限/文件占用），不再回退打印或位图 PDF；导出为唯一矢量出口
- 文件菜单：导出 HTML、导出 PDF、打印…；「打印…」仍走系统打印对话框 + GDI，并与 PDF 共用 `pdf_layout` 分页
- Mermaid 渲染：`MermaidRenderer::request` / `render_blocking` 改为携带 `(label, source, dark)`：远程实现用 label（mermaid.ink URL），离线实现直接用源码；上层缓存、去重与 pending 匹配逻辑不变
- 结构：`crates/veil/src/main.rs` 拆为 `lib.rs`（`pub fn run()`）+ 两个薄入口，默认产物行为不变

### Removed
- 明确不采用 v1.9.0 的 `veil-mermaid` 实现（Tiny 子集 / 手写 DOM shim / 自有 worker 与缓存），也不提供「从 v1.9.0 取回」的路径
- 应用内「打印预览」：删除菜单项、整页位图覆盖层、预览端口方法与相关文案/测试；预览改为导出 PDF 后用系统查看器查看
- GDI 位图 PDF 回退：删除「Microsoft Print to PDF」位图兜底与「回退打印对话框」路径；导出 PDF 只保留原生矢量管线
- 打字机模式：删除视图菜单开关及相关状态/文案（专注模式保留）；模式切换不再作为可发现设置项
  （v3.0.1 后已按最小表面恢复，见 Unreleased）

### Fixed
- 启动即崩（0xC0000409）：隐藏首帧路径在 surface 尺寸未设置时调用 `buffer_mut()`，两个 exe 双击无窗口、进程退出。现在任何 `buffer_mut()` 前都先同步 surface 尺寸，隐藏窗口首帧不再依赖首次 `Resized`；补 `PresentSink` 顺序回归测试与真实启动冒烟
- Mermaid 自动预览/导出取源错误：`block range` 含 ``` 围栏行，源码被整段（含 fence）投递，mermaid 报 “No diagram type detected”、mermaid.ink 返回 400；改用 `fenced_code_source` 只取围栏内容，并补回归测试
- mermaid.ink 端点失效：`/img/…?type=svg` 被上游忽略并返回 `image/jpeg`（按 UTF-8 解析必然失败）；改用路径式 `/svg/`，并在 payload 显式下发 `htmlLabels:false`（否则输出 foreignObject，resvg 无法光栅化标签）
- kanban 浅色主题列标题不可读：Mermaid 11.12 默认给 `section-2` 白字 + 浅紫底（对比度不足 2:1）；浅色主题注入深色列标题并加 WCAG AA 回归测试，深色主题保留原浅色标签
- 测试稳定性：默认版远程 SVG mock 使用 20ms 墙钟截止，CPU 争用时会出现假超时；文档记录必须串行执行测试，不改超时或断言口径

### Notes
- 体积（2026-11-20 本机构建，隔离 target）：`veil.exe` 10,064,384 B ≈ 9.60 MiB（较 v1.8.0 的 9,970,176 B +94,208 B，门禁 ≤10 MiB）；`veil-full.exe` 13,993,984 B ≈ 13.34 MiB（离线渲染栈 +3.75 MiB，门禁 ≤14 MiB）
- 测试：串行 `cargo test --workspace --all-features -- --test-threads=1` 1904 passed / 0 failed / 14 ignored（远程 SVG mock 为 20 ms 墙钟截止，并行执行可能假超时）；默认特性 `cargo test -p veil` 215 passed / 1 ignored（差额为 4 项特性门控测试）；`cargo clippy --workspace --all-features --all-targets -- -D warnings` 零警告
- 离线覆盖：flowchart、sequence、class、state、er、journey、gantt、pie、quadrant、requirement、gitgraph、c4context、mindmap、timeline、sankey、xychart、block、packet、kanban、architecture、radar、treemap 共 22 类按内嵌 Mermaid 11.12.0 实际支持逐类验证（含 mindmap canvas2svg 全层级对比度、kanban 列标题与 journey 标签的浅色对比度修复），mindmap/kanban 提供浅深双主题 SVG+PNG 并排证据
- 界面：固定简体中文单语表，不探测系统语言、无运行时切换；正文/导出/图内文字不随 UI 翻译。菜单与快捷键经 195 条命令矩阵走查，缺失项已按证据修复

## v1.9.0 — 2026-11-18

Mermaid L1 内嵌渲染（QuickJS-ng 内嵌官方 Tiny mermaid + resvg 栅格化，路线 A）。

### Added
- Mermaid 图渲染（设置「Mermaid 图渲染」，默认开；关闭后行为与 v1.8 逐字节一致）：预览面板与正文内嵌块直接显示按设备 scale 重栅格化的矢量图——QuickJS-ng（rquickjs）常驻 64MB 栈 worker 线程执行 pin 版本 mermaid 12.3.0 Tiny 子集（官方 ESM chunks 自拼：flowchart/graph/sequence/pie，1,720,018 B 嵌入，无网络依赖），统一 `htmlLabels:false` 产出纯 `<text>` SVG，文本度量由 cosmic-text 注入（CJK 与正文字体栈一致），resvg 全局 fontdb（CJK 兜底 Microsoft YaHei）栅格化为 RGBA；编辑 280ms 防抖、(源码,主题)→SVG 与 (源码,主题,scale)→位图双层缓存，滚动/重绘直绘命中项不重布局
- 安全与降级：3s 看门狗（QuickJS interrupt hook）+ 64MB 内存限制；超时/内存/校验失败转 `MermaidError` 显示并回落源码卡；Tiny 不含的图型（mindmap/architecture/class/state 等）与语法失败走既有 v0 降级卡 + mermaid.live 外链，不显示为错误；HTML 导出内嵌 `sanitize_svg` 清洗后的 SVG；PDF/打印 300dpi 位图嵌入
- 红线更新（v1.9 授权）：exe ≤16 MiB（实测 14,683,136 B ≈ 14.00 MiB，`mermaid-render` 开）、workspace 依赖 ≤240（实测 153）；feature 关闭回落原口径（10,016,256 B ≈ 9.55 MiB / 125 包）

### Notes
- 发布：workspace 版本 1.9.0，tag `v1.9.0`；GitHub Actions `release.yml` 以 `cargo build --release -p veil --features mermaid-render` 构建并上传 `veil.exe`
- spike 实测与结论：本地原型 `quickjs-mermaid-spike` 已清理（`spikes/` 不入库），结论保留于此——断言三例 PASS、引擎冷启字节码路径 58ms、体积增量 4.93 MiB
- `mermaid-render` cargo feature 可整体裁掉渲染栈（依赖 125 包、exe 回 ≤10 MiB 口径）

## v1.8.0 — 2026-11-17

组件替换（代码高亮 → `syntect`、配置写回 → `toml_edit`）+ 查找正则模式 + 缓存治理。

### Added
- 查找正则模式：`.*` 按钮或 `Alt+R` 切换（会话内保持）；`^`/`$` 按行锚定，替换支持 `$1` / `${name}` 捕获组；非法模式查询文字转危险色、计数区显示「正则错误」并禁用替换；零宽命中自动忽略；Rust `regex` 线性时间匹配，无回溯爆炸风险
- 图片缓存上限可从 `config.toml` 的 `image_cache_limit_mb` 配置（默认 200，0 = 不限制，合法 0..=4096；旧配置缺键走默认且不提示）

### Changed
- 代码高亮：自研逐行状态机 → `syntect` 默认语法集（75 套）；scope→语义色映射，输出契约 `(start, end, TokenKind)` 不变，复制/打印/PDF/HTML 导出路径零改动。`SyntaxSet` 经 `OnceLock` 惰性加载（首次遇到代码块才加载），逐行缓存 `ParseState`，单字符编辑只重解析受影响行
- 配置：保存时若原文是严格 TOML 且无表段，用 `toml_edit` 原地覆盖已知键，保留注释、未知键与键顺序；非法值、重复键、`[theme]`/其它表段回退整文件重生成。加载仍走既有行解析，`ignored` 计数与夹取语义不变
- 图片缓存：由「首次插入时间逐出」（实为 FIFO）改为真 LRU——命中即刷新最近使用时间，仍在绘制的图片不会被优先逐出
- 外部文件监听：`same_target` 评估后保持「同目录文件名相等」规则，补注释记录不收紧理由（路径形态差异会漏事件）
- 文档：ADR-012 重写为「条件 Go」；spike 文档新增 S1-b 增量复核；README 中英文更新语言覆盖、ADR 索引（新增 ADR-013/014）与全部数字红线

### Notes
- 体积：release exe 9,970,176 B（≈9.51 MiB，较 v1.7.0 本机构建 7,761,408 B +2,208,768 B，余量 515,584 B）；GitHub v1.8.0 发布资产由 CI 构建，为 9,973,248 B。正则模式相对前一构建仅 +36,864 B——`regex` 早已由 `syntect` 的 `fancy-regex` 传递链接，并非早期预估的 +1.2 MB
- 依赖：`veil-ui`+`veil` 外部直接依赖 17（`veil-ui` 8 + `veil` 9）；workspace 传递依赖 125（按 crate 名去重，normal 边，门禁 200）
- 测试：`cargo test --workspace --release` 1797 passed / 0 failed / 14 ignored；clippy `-D warnings` 零警告
- 性能：1000 行代码块单字符编辑 p95 < 0.5 ms（S1-b）；>200 行块首次显示存在一次性 20–100 ms 高亮成本
- 语言覆盖：旧 19 个规范名中 17 个由默认语法集覆盖；`toml` 与 `dockerfile` 回退纯文本；界面文案仍仅中文（i18n 为单语表，无英文条目）

## v1.7.0 — 2026-11-15

「审计闭环 + 本轮能力」：交互缺陷清零、图片/折叠补齐、Mermaid 预留接口。

> v1.3–v1.6 为同分支波次归档（未单独打 tag），其变更随本版本一并发版。

### Added
- 图片三档对齐：独占行 `<img align="left|center|right">`，屏幕按 `width` 偏移、HTML 导出为 `figure.img-center/img-right`、PDF 同步偏移，三端同语义
- 图片点击放大预览：滚轮平移、`Ctrl+滚轮` 或 `+`/`-` 缩放、`0` 适应、方向键/翻页平移、`Esc`/遮罩关闭；`Ctrl+单击` 仍落光标显示源码
- 容器内 `<details>` 折叠：引用/提示/列表项里点击摘要展开/收起，块高与后续块位移随排版更新、不露裸标签；折叠只进视图态（不写文档、不进撤销栈），光标进入正文自动展开
- Mermaid 后端中立接口 `view/mermaid.rs`：`MermaidRenderer`（源码+主题→SVG 或统一矢量场景）、`MermaidScene`、SVG 清理与场景派生；屏幕内嵌块、预览面板、HTML 导出、PDF 共用同一渲染入口；默认未安装渲染器 → 保持源码卡片 + mermaid.live 降级；不引入 wasmtime/JS、零新增依赖
- 代码块语言标签与一键复制（`Ctrl+Shift+C`、右键首项），复制原文不产生撤销/脏标
- 图片 alt 作为题注；折叠 Front Matter 卡片可点击展开；TOC 锚点跳转与指针反馈
- 应用内打印预览（翻页/缩放/`Esc`）与 PDF 链接注解

### Changed
- 表格编辑：点击落点精确到被点中的字形（纯文本格首点即精确），活动格光标随源码偏移逐字移动，不再固定在格首；富文本格仍落格首
- 性能：footnote epoch 与排版键预计算、Front Matter 标志缓存，压低大文档击键成本；同机复测击键 p95 1.297 ms（5,005 块）/ 1.796 ms（10,500 块），保存字节与序列化逐字节一致
- 文档：README 纠正「不做自动配对」的过时描述（v1.5 已交付），补齐本轮能力；补记此前漏写的大纲面板、版本历史、新建窗口、视图缩放/全屏四项已实现能力；语法高亮语言数按实际文法更正为 17 套（19 个规范名）；依赖计数按实测回填（外部直接依赖 11、normal 边传递依赖 101），修正不存在的 `bench/corpus/` 路径说法并补上 ADR-009/010；明确界面文案当前仅中文；明确应用图标与文档图标均为自绘设计，不使用 Typedown 或任何第三方图标；测试与体积基线更新
- 体积：release exe 7,761,408 B（≈7.40 MiB，门禁 10,485,760 B）；GitHub v1.7.0 发布资产由 CI 构建，为 7,763,456 B

### Fixed
- 渲染：Front Matter、嵌套容器引用标记、水平线、行内 details、脚注、硬换行、表格内图片位置、独立图片块高与段距
- 打印/PDF：引用、列表容器内 `<details>` 的闭标签不再作为正文输出（真机抽查发现；回归 `container_details_tags_do_not_leak_into_pdf`）
- 语法/导出：表格切分单一真源、图片题注规则、导出保留代码语言与题注
- TOC：旧式列表、带空格锚点、重复编号
- 审计批次（2026-11-14/15）：解析、渲染、交互、导出、数据安全、平台与安全共 40+ 项（明细见对应 commit log）

### Notes
- `cargo test --workspace` 1755 passed / 0 failed / 14 ignored；clippy `-D warnings` 零警告
- Mermaid 只交付接口与降级：未捆绑任何渲染运行时，不宣称已可渲染

## v1.6.0 — 2026-11-14（波次归档，未打 tag）

### Fixed
- 链接：CJK 自动间距不再在已消隐的 `[` 上生成同起点 fill，修复「只剩左方括号」的半展开
- TOC：生成改无序列表，消除每行字面 `1.`；排版层新增有序列表自动编号（同层连续、嵌套后继续、激活恢复源码）
- 图片：独占一行按视口高度上限、按视觉行判定；支持 HTML `<img width height>` 显式尺寸并在导出保留；缓存键纳入高度上限
- 设置：窗口几何值按可用宽度省略截断；清除按钮带描边与 hover
- 光标：输入/点击/滚轮立即恢复并重置闪烁周期；闪烁到期以 `last_blink` 为基准，消除翻转抖动
- 查找栏：文件/视图类 Ctrl 组合穿透，编辑/剪贴板类仍归查找栏

## v1.5.0 — 2026-11-13（波次归档，未打 tag）

### Added
- `[TOC]`：纯函数 toc 模块生成带 slug 锚点的嵌套有序列表，随编辑自动刷新
- 光标 600 ms 闪烁：IME 预编辑与打印态暂停
- 自动配对：`()` `[]` `{}` `"` `'` 五类，支持选中包裹、成对退格与转义保护，不干预 IME
- 设置模态：10 个配置项，`Ctrl+,` 打开，改动立即生效

### Fixed
- TOC 载入即刷新；设置框聚焦后值文本被焦点环覆盖；设置 Tab 焦点；闪烁到期不重绘；preedit 防护

## v1.4.0 — 2026-11-13（波次归档，未打 tag）

### Added
- 远程图片默认自动加载；「视图 → 阻止远程图片」全局关闭并持久化
- 安全口径：无 Cookie/`Referer`/凭据、UA 固定 `Veil/<version>`、10 s / 20 MiB、重定向 ≤3 且禁 https→http、SSRF 校验；请求去重、失败记忆、代次失效
- 文档改写为零后台网络承诺：除按需抓取远程图片外不发请求，导出/PDF 永不包含远程资源

### Fixed
- HTML `<img>` 远程 `src` 导出修复；details 三角兼容微软雅黑

## v1.3.0 — 2026-11-13（波次归档，未打 tag）

「设计统一」：令牌单源、表面层级、状态过渡与便携文件关联；含 Wave 7 行内 HTML 白名单与 B8/B9 收口。

### Added
- 原生 PDF 排版保真（Wave 4）：按字形宽度换行、H1–H6 分级字号、列表/引用/Admonition/代码块/表格排版、图片与公式嵌入、页边距、页脚 `n / total`、目录页与多级书签；图片/公式失败降级为 alt/源码，无字体时回退 GDI
- 文件关联 `veil.exe /register` / `/unregister`：写当前用户 ProgID、内嵌文档图标（资源 ID 2）、加入「打开方式」并只补 `.md` 空位；`UserChoice` 从不触碰，默认应用仍需在系统设置中选择
- 窗口几何记忆：`config.toml` 新增 `window_width` / `window_height` / `window_x` / `window_y`，启动恢复上次位置与尺寸；越界坐标夹回可见区，最大化不覆盖常规尺寸
- 状态过渡动效：菜单栏、菜单项、大纲、快速打开、右键菜单、查找栏与对话框按钮 120 ms ease-out cubic 淡入淡出；跟随系统「显示动画」，空闲路径零定时器
- 设计令牌：`tokens::palette` / `state` / `space` / `stroke` / `motion`；`Theme::surface(SurfaceLevel)` 表达 Base / Card / Popup 三层
- 历史、单实例多窗口与 Tab 焦点、i18n、外部变更四按钮模态、启动读取失败应用内错误模态
- Wave 7 顶流行内 HTML 白名单：kbd/sub/sup/mark/abbr/code/a（成对）+ br/img（自闭合）+ details/summary（块级折叠）；预览/打印/PDF/HTML 导出语义一致，导出剥 script/style、白名单外 escape
- 空 Mermaid 块「点击插入模板」：左键命中后弹出三条模板（流程图/时序图/类图），插入 body 起点并把光标定位到插入内容之后，单次 undo 可整体回退

### Changed
- 图标体系改为图片真源：应用图标重做为「白页 + 面纱垂坠 V」；文档图标以自绘设计稿 `icons/Markdown.png` 为准（≥32px 完整保留折页 M↓，≤24px 同色系简化徽标）；两套图标均为 Veil 自绘，不使用 Typedown 或任何第三方图标资源。各 7 档（16/20/24/32/48/64/256）由 `build.rs` 以 `include_bytes!` 嵌入，`icon.rs` 只保留窗口图标 RGBA
- 浮层收敛为单线：只保留边界线，分组改用间距；查找浮栏改版（按钮与计数重排、无命中空态、滚动条命中刻度）
- 字体显式指定：UI 雅黑 13 px、正文 16 px、代码 Consolas 14 px；README 徽章改为 CI 状态 + 动态 Release
- 体积门禁临时统一为单一 release exe ≤ 10 MiB；当前值与基线口径以 README「体积门禁」表为唯一真源

### Fixed
- 代码块与行内代码中文不再空心/描边：等宽路径显式 Consolas，Han 回退 `Microsoft YaHei UI`，与正文同族
- 行内 HTML 装饰（kbd/mark/abbr/sub-sup/code/pre）按下标偏移正确绘制并覆盖表格单元格；abbr 点线 + title tooltip；表格内 `<br>` 换行；块级 details 展开正文可见、折叠行高不裁切
- 行内代码中文不再多出反引号；中置 Front Matter 不再丢行
- 导出：编号标题不再被当有序列表、行内 `<a href>` 不再丢失、交叉标签不再畸形，补齐 kbd/mark/abbr/details/summary/img 的导出 CSS

### Notes
- 历史体积口径（Phase A 基线，仅存档）：运行时代码（非图标）6,048,424 B（门禁 ≤ 6 MiB）、合计 exe 6,105,088 B；当时两套图标合计 56,664 B，不计入代码门禁
- Wave 7 落地时 release exe 7,031,808 B；真机走查修复后 7,056,896 B（门禁 10 MiB 内）
- 真机走查（2026-11-10）：主界面、查找栏、文件菜单（含最近文件）、未保存确认模态、视图菜单、大纲面板渲染正常；动效时序由单元测试覆盖，未做逐帧截图取证
- workspace 传递依赖 117（门禁 ≤ 200）

### 战略级推翻（2026-11-12）
- 推翻 D10⑤「HTML 白名单不做」裁决，改立项 Wave 7 N10-C 顶流行内 HTML 白名单（零脚本、零外链、纯行内 + 块级折叠）。根因：用户定调所有细节必须完美，要求对齐 Typedown / Obsidian / Notion 行为
- 处理规范：**不得静默改写已勾选项**，必须新建推翻 SubTask 与主台账 D10 子条目，保留历史 + 明确新范围 + 交叉引用
- 实现入口：`.trae/specs/extend-n10-top-tier-html/spec.md`（本地 spec，未入库）

## v1.2.0

「手感与表达」：行级操作、可读行宽、状态可见性与焦点表达。

### Added
- 行移动 `Alt+↑` / `Alt+↓`：移动当前行，光标随行，一次 undo 单元
- 翻页 `PgUp` / `PgDn`：按视口翻页并保留目标列
- 按词删除 `Ctrl+Backspace` / `Ctrl+Delete`：复用词边界，不跨行
- 查找「区分大小写」开关（默认关、会话内保持）；`Enter` 替换当前命中并前进，`Ctrl+Enter` 全部替换
- 可读列宽：窗口宽度 >1600 px 时正文列约 40 个全角字宽并居中（≤1600 px 行为不变）
- H4–H6 分级：标记区按 2/4/6 个空格做层级缩进
- 状态栏「已保存 · HH:MM」/「未保存」：保存失败保留脏标记并可见提示
- CLI 打开失败：stderr + 可见错误框（`MessageBoxW`），以退出码 1 结束
- 光标表达焦点：聚焦实心、失焦空心，零定时器

### Changed
- 语法注释与 grid/装饰线对比度达标：注释 明 5.04:1 / 暗 4.98:1；grid 明 3.34:1 / 暗 3.55:1
- 标题段距 16 px（正文 10 px），标题与正文的层次更明显
- 菜单/导出项省略号：`导出 HTML` / `导出 PDF` 去掉多余 `…`，仅需后续对话框的项保留

### Fixed
- `Alt+↓` 行移动后画面滞后：行移动不改变块 id 与行区间，布局缓存键不含内容指纹；改为行移动后递增会话代次（回归用例 `line_move_refreshes_layout_without_further_edit`）

### Notes
- 版本号 1.2.0（workspace 版本与 exe FileVersion/ProductVersion 一致）
- release exe 6,043,136 B（门禁 ≤ 6,291,456 B，余量 248,320 B）
- `cargo test --workspace` 1132 passed / 0 failed / 13 ignored；clippy 零警告
- 击键 p95 6.781 ms（5,005 块）/ 12.379 ms（10,500 块），基线 6.677 / 12.488
- 冷启动（进程内首次编辑）290.0 ms，预热后 130.1 ms；本机实测，受系统文件缓存影响
- Windows 10 未做真机记录，不宣称已验证；Mica 不可用时降级为纯色

## v1.1.0

未单独发布，其变更并入 v1.2.0。

### Added
- 菜单键盘导航：主菜单与右键菜单支持 ↑/↓ 选择、Enter 执行、Esc 关闭，边界钳位，复用既有悬停高亮
- 表格行列增删与列对齐：右键 6 项结构操作（上方/下方插入行、插入左列/右列、删除行、删除列；表头无行操作、单列无删除列），左/居中/右对齐只改写分隔行，一次 undo
- 单元格富文本：非活动单元格渲染粗体/斜体/删除线/行内代码/链接色并隐藏标记，活动单元格显示 Markdown 源码；窄列仍走禁则折行
  - 降级说明：极少数单元格（剥标记结果与内核 `cell.text` 不一致，如含转义 `\|`）该格降级为纯文本显示，其余单元格均为富文本；折行策略未降级
- 源码模式 `Ctrl+/`：全文显示 Markdown 源码（含表格、公式块），切换保持光标与滚动位置；打印/导出始终为渲染态
- 直接导出 PDF `Ctrl+Shift+E` / 文件菜单「导出 PDF…」：默认输出到文档同目录 `<stem>.pdf`（重名递增 ` (2)`/` (3)`），支持目录页、页码、页边距（默认 20 mm），配置写入 `config.toml`；依赖系统「Microsoft Print to PDF」，未保存草稿或无 PDF 打印机时回退系统打印对话框并提示
- 性能探针：`VEIL_PERF_PROBE=1` 输出 `[perf] {json}`（key_us/frame_us/rss_mb/dirty_blocks/total_blocks/rescan_lines/undo_depth）；`tools/walkthrough.ps1 -Perf` 汇总 p50/p95/p99、RSS、rescan 比例
- HTML 导出主题化：内联 CSS 跟随当前浅/深主题（背景、正文、弱化色、链接色、代码底色、边框），深色页面含 `color-scheme: dark`；仍为单文件自包含、无外部资源
- 链接用系统默认程序打开：`Ctrl+单击`（鼠标手势，非新快捷键）http/https/mailto 链接交给系统默认浏览器/邮件客户端，光标不移动；链接右键菜单新增「在浏览器中打开」（位于「复制链接地址」之前）；非白名单协议只提示不打开，Veil 自身不发起网络请求
- GFM 脚注：`[^id]` 引用与 `[^id]: 内容` 定义；渲染态引用显示链接色 `[n]`，定义块隐藏标记并显示「编号 + 内容 + ↩」，编号按全文首次引用顺序；`Ctrl+单击` 引用跳到定义、`Ctrl+单击 ↩` 跳回首次引用；源码模式显示原始标记；HTML 导出生成 `<sup>` 引用与含返回链接的文末脚注列表
- 文档内锚点跳转：`[文本](#slug)` 的 `Ctrl+单击` 跳到对应标题；导出 HTML 的标题带 `id="<slug>"`；重复标题按 `名称`、`名称-1` 去重（与导出共用 `heading_slug` / `heading_slugs` 规则）
- 菜单分组分隔线：文件/编辑/视图三个主菜单按语义分组（新建打开 / 保存 / 导出打印 / 退出；撤销 / 剪贴板 / 格式 / 查找 / 插入），右键菜单同样分组（含表格「行 / 列 / 对齐 / 剪贴板」），最近文件块上下各一条
- 菜单项禁用态：无可撤销步时「撤销」禁点、无重做步时「重做」禁点、干净且有路径时「保存」禁点；禁用项灰显、不参与悬停与键盘导航，点击后菜单保持打开
- 草稿态导出：无关联文件时「导出 HTML / 导出 PDF」先弹保存对话框选定输出位置（取消即中止、不产生文件）；无路径草稿按 `Ctrl+S` 直接转为「另存为」
- 更一致的路径与标题：窗口标题显示文件名（不再显示完整路径）、状态栏显示 `文件名 · 父目录`、保存/另存为/恢复/导出提示统一为「动作：路径」并共用同一路径标签

### Changed
- 快捷键：`Ctrl+P` 改为快速打开（与 VS Code 一致），打印移到 `Ctrl+Shift+P`；查找栏内 `Ctrl+P` 可穿透打开浮层、`Ctrl+Shift+P` 不穿透
- 菜单文案：导出项去掉多余的省略号（`导出 HTML` / `导出 PDF`），仅真正需要后续对话框的项保留 `…`
- 链接改用主题链接色（浅 `#2B6CB0` / 深 `#7FB4F5`），不再与正文同色
- `LayoutEngine::layout_block` 增加 `reveal_all`，源码模式复用同一排版路径
- `Editor::append_table_row` 更名 `replace_table_block`，表格结构变更统一走整块替换
- 发布门禁：release exe 体积断言改为 4–6 MiB；版本断言改为 `^1\.`
- 内部端口变更：`Exporter::export_html` 增加 `ExportStyle` 与 `target` 参数（`veil` 产品层同步），调用方在主题切换点传入当前主题快照；`FileDialog` 新增带默认实现的 `save_export`（导出目标对话框）。对外 CLI / 配置不变
- 本批无新增依赖，`Cargo.toml` 未新增 crate

### Fixed
- `table_delete_row` 在仅两行正文时误删两行
- 链接与正文同色，渲染态无法辨识

### Removed
- `Style.underline`（从未渲染的死状态）

## v1.0.0 — 2026-11-05

首个稳定发布版本：单机单用户纯离线 Markdown 编辑器，零 webview、零外部运行时。

### 内核与文档模型
- 三 crate 单向依赖架构：`veil-core`（纯文本 + 增量解析）→ `veil-ui`（winit + softbuffer 自绘）→ `veil`（平台接缝）
- 增量语义树解析：脏块局部重同步，击键即重排
- 撤销/重做：事务模型，"连续性合并 + 光标移动/扩选断组"（VS Code 式）

### 编辑
- grapheme 边界光标导航（CJK 安全）
- 选区输入替换、撤销单步
- Ctrl+B 粗体 / Ctrl+I 斜体 / Ctrl+K 链接，结构感知 toggle（嵌套 `***` 正确解包裹）
- Ctrl+Shift+I 图片插入（独占段）

### 排版与中日韩细节
- 中英自动间距
- 行首/行尾禁则（正文段落 + 表格单元格）
- 满行悬挂标点
- 表格单元格内嵌网格态（Tab/Shift+Tab 导航，末格 Tab 追加行）
- 公式（latex-rust 纯 Rust 渲染）、图片相对路径、源码标记 reveal 展开/收起
- 超长单行降级提示
- 代码块语法高亮：16 种语言的关键字/字符串/注释/数字/类型着色（自研逐行状态机，不引入 syntect）

### 交互与视图
- Ctrl+滚轮缩放 / Ctrl+=Ctrl+- 档位 / Ctrl+0 还原
- F11 无边框全屏，Esc 只关浮层不退出全屏
- 专注模式 / 打字机模式（互斥切换）
- Ctrl+P 系统打印对话框（自带预览页 + Microsoft Print to PDF）
- Ctrl+Shift+P 快速打开（最近文件 + 当前目录候选）

### 写作闭环
- 中文口径字数统计（CJK 逐字 + ASCII 词）
- 任务列表复选框点击切换
- HTML 导出

### 配置与主题
- 浅色 / 深色 / 跟随系统即时切换 + 重启保持
- 深色标题栏 / Mica（Win11）
- 配置持久化到 `config.toml`

### 数据安全
- 任务管理器杀进程后自动从 recovery.dat 恢复草稿
- 外部修改 1 秒内提示 + 覆盖前备份
- 外部删除自动重建
- 无路径草稿 Ctrl+S 弹另存为，不静默丢弃
- 关窗 / Ctrl+N / Ctrl+O 未保存三选一 MessageBox

### 基线数字
- release exe：5.86 MiB（无外部 DLL 依赖）
- 冷启动：145–200 ms
- 击键 p95：7.12 ms
- 10 万字 150% DPI 滚动峰值：28.83 MB
- cargo test --workspace：910 passed / 0 failed / 12 ignored
- cargo clippy：零警告

### v3.0 final-polish 汇总（2026-11-23）

上轮 cleanup-and-polish-v3 解决用户可见问题（badge 6→9、NOT RUN 集中归档、ci.yml core-linux job）；本轮 final-polish-steve-jobs 解决仓库健康度和自动化验证：

- cargo fmt 零不一致；cargo audit 3 allowed warnings 带 rationale 记录；deny.toml 健康
- walkthrough.ps1 typing→undo→save→export 自动化执行（见 evidence/not-run/automation/typing-verify/）
- 根目录 5 个 evaluation*.md 归位 docs/review/evaluation/
- 商业化物料 docs/commercial/LANDING.md + LICENSE-FAQ.md
- release exe：13.40 MiB（含离线 Mermaid.js）
- evidence/ ~343 MB（render/ 237MB + ux/ 70MB 历史取证包，gitignored）

**v3.0 release readiness**: Yes. All automatable gates green. Remaining 6 items are explicitly needs-user (production signing, SmartScreen, GitHub push, cross-machine trust, DPI other scales, physical printer).
