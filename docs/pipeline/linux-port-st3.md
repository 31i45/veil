# Linux 平台线 ST3 · 路线图与发布计划

> 阶段：**ST3 路线图与发布计划**（依据 `docs/pipeline/icm-project-pipeline.md` §3「ST3 · 路线图与发布计划」）
> 入口：需求输入冻结（ST2）—— **已建立**：[linux-port-st2.md](linux-port-st2.md) 提供 23 条对等需求登记表；本文件评审通过即关闭 R-00。X1/X2/X3 已裁决（协调者代签，用户可否决），见 ST0 §6 与 `current-cycle.md` §7
> 出口：路线图 + 发布列车 + 每里程碑验收门与回滚 + 风险登记
> 状态：**提案，待 ST3 评审**。**本文件不改任何代码**；包内「改动文件与函数」是 ST4 规格的输入清单，不是实现授权
> 阶段字段：负责人 = 产品 + 发布；WIP = ≤3 个里程碑、同时 1 条列车、Linux 线 ST5 独立池 ≤3 包（受 ST0 §6 X2 约束）；失败回退 = 范围不清 → 回 ST2，边界冲突 → 回 ST0，包越界 → 拆包；发布节奏 = 门禁驱动，不按日期，未过 check 不切候选
> 上游：[ST0 章程](linux-port-st0.md)（边界与例外）、[ST1 事实基线](linux-port-gap.md)（全部实测数字的唯一居所）
> 阶段纪律：阶段是门禁不是目录；ST5 WIP=5（本线按 X2 提案独立池 ≤3）；不按日期承诺，未过 check 不切候选

---

## 0. 本文件的阶段边界

| 项 | 本文件负责 | 本文件**不**负责 |
|---|---|---|
| 里程碑范围、顺序、WIP、门禁、回滚 | ✅ | — |
| 工作包的入口/出口、改动面（文件与函数）、测试、验收矩阵、风险、回退 | ✅（作为 ST4 输入） | 逐行规格、契约 diff、ADR 正文（ST4） |
| 性能预算与阈值 | 给候选值与口径 | 冻结签字（ST4 + 产品） |
| 具体实现、补丁、代码改动 | ❌ | ST5 |
| 判定「已支持/超越 Typora」 | ❌ | ST6 证据 + 盲测（未做） |

**与 ST0 的约束关系**：本文件所有范围必须落在 ST0 §2 非目标之内。X1（P1 未过 ST9 不启动 P2 → 已批准书面例外，P1 ST9 保持 open、release fail-closed）、X2（独立 WIP 池 ≤3）、X3（平台线文档为阶段产物）均已裁决（协调者代签，用户可否决）；但**本文件仍须经 ST3 评审**才能开 ST5，评审前只是提案。

---

## 1. 路线图总览（1 条列车，3 个里程碑）

```text
列车 P2-0（Linux 事实与骨架）
 ├─ M1 可构建 + 可打包     : LW-01 / LW-02 / LW-03        （3 包，WIP 上限）
 ├─ M2 文本与图像正确性    : LW-04 / LW-05 / LW-06        （3 包）
 └─ M3 平台能力补齐        : LW-07 → LW-09 / LW-08 / LW-10（4 包，分两波，WIP ≤3）

列车 P2-1（真实桌面验收与发布）——P1 过 ST9 且 M1–M3 全绿后才开
```

| 里程碑 | 范围 | 非目标 | 验收门（全绿才进下一里程碑） | 回滚 |
|---|---|---|---|---|
| **M1** 可构建 + 可打包 | Linux 上零错零警构建；构建 default/no-default + 运行时后端 x11/wayland/hybrid；deb+rpm 可安装可卸载 | 任何平台能力修复；任何 UI 改动 | `cargo build --workspace` 0 error；`clippy -D warnings` 0 warning；`dpkg-deb` 内容与权限断言；容器内 `apt install ./veil.deb` 后可启动并出首帧 | 回退到 M0（无包）；删除 `packaging/` 与 CI job，代码回到 `7ca5f82` 现状 |
| **M2** 文本与图像正确性 | Linux 字体栈；Mermaid 图内文字；JPEG/WebP 解码 | 打印/PDF、系统集成、主题 | `veil-mermaid-offline` 32/32 绿；`veil-ui` 字体类失败清零；JPEG/WebP 夹具渲染 PASS；首帧 `app-fonts` 段 ≤ 20 ms | 逐包独立回退（每包单 commit）；字体包回退不影响 Mermaid 包 |
| **M3** 平台能力补齐 | 文件对话框、单实例、打印/PDF、URL/主题/语言/键位/关联/错误出口 | IME 锚点、工作区矩形、readdir 顺序、体积归因（P2 backlog） | 每包验收矩阵全绿；打印/PDF 有真机 `NOT_RUN` 登记；安装包 MIME/图标/主题项通过校验 | 逐包回退；打印/PDF 可单独关闭（编译期特性） |

**WIP 与顺序**

| 波次 | 包 | 并行 | 入口条件 |
|---|---|---|---|
| W1 | LW-01 | 否 | X1/X2/X3 已批准（协调者代签，用户可否决）+ ST3 评审通过 |
| W2 | LW-02、LW-03 | 可并行 | LW-01 合入且构建绿 |
| W3 | LW-04、LW-05 | 可并行（同源，需协调） | M1 门全绿 |
| W4 | LW-06 | 可与 W3 并行 | M1 门全绿 |
| W5 | LW-07、LW-08 | 可并行 | M2 门全绿 |
| W6 | LW-10、LW-09 | 可并行 | LW-07 合入（对话框/错误出口是打印错误面的前提） |

> 说明：M2 中 LW-04（字体）与 LW-05（Mermaid 文本）共享「resvg/usvg 默认族」根因，**必须一起设计、分两次提交**（见 R-03）。

---

## 2. 工作包（10 个）

字段说明：`入口`/`出口` 是 ST5 的开关条件；`改动面` 是 ST4 必须逐项签核的文件与函数；`测试` 写命令级判据；`验收` 三分法（云端可判 / 真实桌面 / Win11 真机）；`回退` 是可执行动作。

### LW-01 · 平台能力边界（cfg seam 正确化）

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（阻断：当前 Linux 编译失败） |
| 里程碑 | M1 / W1 |
| 入口 | ST0 §6 X1、X2 签字；ST4 产出「能力边界 ADR」并签核 |
| 出口 | Linux 构建 default/no-default 两组合 + 运行时后端 x11/wayland/hybrid 三组合；`cargo build --workspace` 零错误；`clippy --workspace --all-targets -- -D warnings` 零警告；不新增 `compile_error!`；不出现「再加一层 cfg 兜底」 |
| 改动面（ST4 逐项签核） | `crates/veil/src/platform/mod.rs`：mod 声明块 L10–33、`decode_image` L58–66、`dialogs` L69–78、`print` L81–90、`url_opener` L94–103、`ime_anchor` L106–115、`system_theme` L795–800、`window_effects` L804–808、兜底结构 `NoDialogs` L129–139 / `NoUrlOpener` L141–148 / `NoSystemTheme` L810–817 / `NoEffects` L819–829；`crates/veil/src/platform/pdf/page.rs:10`（`use crate::platform::pdf_layout`）；`crates/veil/src/platform/pdf_layout/mod.rs` 的模块声明（纯逻辑，需跨平台）；`crates/veil/src/lib.rs:11`（`qa` 门面） |
| 设计取向（不许用探针写法） | 引入**能力枚举 + 每平台实现模块**：装配层只做「选择」，不做 `cfg` 分支；`#[cfg]` 只允许出现在具体实现文件内部；`pdf_layout` 与 `pdf` 的类型层跨平台，`pdf_media`（WIC/latex）保持 Windows 实现并新增 Linux 实现位 |
| 测试 | `cargo build --workspace`（两构建组合 + 三运行时后端）；`cargo clippy --workspace --all-targets -- -D warnings`；`cargo test -p veil-core`；`boundary_guard`；新增「装配层不含 `#[cfg(os)]`」静态检查测试 |
| 验收 | 云端可判：构建 + clippy + 静态检查；真实桌面：开窗冒烟；Win11 真机：`cargo build --workspace` 在 windows-latest 等价通过 |
| 风险 | R-01（能力边界被写成第二套 cfg）、R-02（一次改动过大，无法逐包回退） |
| 回退 | 单 commit 回退；回退后 Linux 回到「3 错误」状态（不劣于现状）；Windows 构建不得受回退影响 |
| 估算面 | 1 个 crate 的装配层 + 1 个 import 修正 + 1 处模块门；不含行为改动 |

### LW-02 · Linux 构建与 CI 骨架

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（阻断：无 Linux 门禁，任何结论不可复算） |
| 里程碑 | M1 / W2 |
| 入口 | LW-01 合入且本地构建绿 |
| 出口 | 新增 `linux-build` 作业（fmt / build / clippy `-D warnings` / 两构建组合 + 三运行时后端）；新增 `linux-test`（core / ui / mermaid，headless）；新增 `linux-smoke`（Xvfb + llvmpipe：开窗、首帧、截图存在性、退出码）；全部固定镜像标签，禁止 `latest` |
| 改动面 | 新增 `.github/workflows/linux.yml`；`crates/veil-ui/Cargo.toml`（winit 后端 feature 透传，供 x11-only/wayland-only 组合）；新增 `tools/verify/linux_smoke.sh`（Xvfb 启动、`VEIL_PERF_TRACE=1` 抓首帧、`import -window root` 截图、断言行数与窗口存在）；`tools/verify/linux_perf_gate.sh`（首帧/内存/击键口径，阈值入库） |
| 非目标 | 不在 Linux 上跑 Windows 专属门禁（签名、smoke_launch.ps1、golden Windows 像素） |
| 测试 | 工作流本地 lint（`actionlint`）；注入一个已知回归（例如临时破坏 `pdf/page.rs` 的 import）验证 `linux-build` 必红；`linux-test` 首次运行记录基线失败清单（当前 13 + 5 条） |
| 验收 | 云端可判：workflow 在 PR 上产出的日志与退出码；真实桌面：不需要；Win11 真机：不需要 |
| 风险 | R-04（假绿：Xvfb 下「能开窗」被当成「可用」）、R-05（CI 时长不可接受） |
| 回退 | 删除 workflow 文件与两个脚本；不影响产物 |

### LW-03 · Linux 打包骨架（deb / rpm）

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（阻断：无产物形态，P2 无法交付） |
| 里程碑 | M1 / W2 |
| 入口 | LW-01 合入；图标与 `.desktop` 内容在 ST4 冻结（含 ST0 §2 的图标豁免写明） |
| 出口 | `deb` 与 `rpm` 可构建；干净容器 `apt install ./veil_*.deb` / `dnf install veil-*.rpm` 成功；安装后 `veil` 可启动出首帧；`dpkg -r` / `dnf remove` 无残留；`desktop-file-validate` 与 `appstreamcli validate` 通过 |
| 改动面 | `crates/veil/Cargo.toml` 增加 `[package.metadata.deb]`（或独立 `nfpm.yaml`）；新增 `packaging/veil.desktop`、`packaging/io.github.veil.metainfo.xml`、`packaging/veil-mime.xml`、`packaging/icons/hicolor/{16,24,32,48,64,128,256,512}x*/apps/veil.png` + `scalable/apps/veil.svg`；新增 `tools/package-linux.sh`；`.github/workflows/linux.yml` 增加 `package` 作业 |
| 依赖清单 | 由 `ldd target/release/veil` 实测确定（当前推断项：`libxkbcommon0`、`libxkbcommon-x11-0`、`libwayland-client0`、`libx11-6`、`fontconfig`、`libfreetype6`；打印包再加 `cups-client`）——**ST4 必须以实测替换推断** |
| 测试 | `dpkg-deb --contents` 断言行清单与 `/usr/bin/veil` 权限 0755；`rpm -qlp` 同断言；容器内安装→启动→`kill`→卸载；`desktop-file-validate`；`appstreamcli validate --no-net` |
| 验收 | 云端可判：包内容、安装/卸载、desktop/metainfo 校验；真实桌面：桌面项出现在菜单、图标分辨率正确；Win11 真机：不需要 |
| 风险 | R-06（依赖漏列导致目标机缺库）、R-07（图标与视觉契约 §九 冲突未书面豁免） |
| 回退 | 删除 `packaging/` 与 metadata 段；不触碰源码 |

### LW-04 · Linux 字体栈与族表

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（首帧 61 ms 增量 + 3 条字体测试失败 + 无 CJK/等宽保证） |
| 里程碑 | M2 / W3 |
| 入口 | M1 门全绿；ST4 产出「跨平台字体栈与度量容差」契约 diff（先改契约再改代码） |
| 出口 | Linux 首帧 `app-fonts` 段 ≤ 20 ms；`veil-ui` 字体类 3 条用例转绿；CJK/拉丁/等宽/emoji 四类字面无缺字；`doc_family` 在 Linux 映射到真实存在的族 |
| 改动面 | `crates/veil-ui/src/view/layout/mod.rs`：`ESSENTIAL_FONT_GROUPS` L722–733、`MINIMAL_FONT_FILES` L738–753、`system_font_dir` L758–765、`minimal_font_system` L782–799、`new_font_system` L819–851；`crates/veil-ui/src/tokens.rs:405-407`（族表）；`crates/veil-ui/src/view/layout/layout_engine.rs:46`（`load_system_fonts` 调用点）；`docs/design/visual-contract.md`（新增跨平台字体节） |
| 非目标 | 不追求与 Windows 同像素；不引入字体资产（不内嵌字体文件）；不改字号/行高 token |
| 测试 | `cargo test -p veil-ui view::layout::typography_tests`；`view::layout::inline_tests::codeblock_latin_face_is_mono_family`；新增「fontconfig 查询命中率」用例（CJK/emoji/mono 各 1）；首帧分段埋点对比（`VEIL_PERF_TRACE=1`，5 次中位） |
| 验收 | 云端可判：测试 + 首帧分段 + 缺字断言；真实桌面：不同发行版默认字体（Debian/Ubuntu/Fedora）三等分抽检；Win11 真机：Windows 字体路径不回归（`minimal_font_system` 仍走原闭集） |
| 风险 | R-08（视觉契约像素 golden 失效）、R-09（fontconfig 在最小系统缺失） |
| 回退 | 单 commit 回退到 Windows-only 字体发现；回退后 Linux 仍可用（全量扫描），只是慢 61 ms |

### LW-05 · Mermaid 图内文字

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（图形无文字 = 功能不可用；5 条用例失败） |
| 里程碑 | M2 / W3（与 LW-04 协同，独立提交） |
| 入口 | LW-04 的字体栈设计已签核（同源问题，先定字体再修 SVG 侧） |
| 出口 | 中文与 ASCII 两种 Mermaid 流程图标签均有像素；`veil-mermaid-offline` 32/32 绿；截图基线新增「Mermaid 中文标签」项 |
| 改动面 | `crates/veil/src/platform/mermaid.rs`：`system_fontdb` L40–49、`svg_to_bitmap` L59–96（`resvg::usvg::Options.fontdb` 与默认族设置）；`crates/veil-mermaid-offline/src/render.rs:64-69`（`initialize({... fontFamily: 'sans-serif' ...})`）；`crates/veil-mermaid-offline/src/engine.rs:60`（测量用 `FontSystem::new()`）；测试支撑 `src/tests/support.rs:908,988,1046` |
| 非目标 | 不换渲染器（不引 Chrome/Node）；不改 mermaid.js 版本；不改图表主题色 |
| 测试 | 复现脚本：中文标签流程图 + 英文标签流程图各 1，断言非背景像素占比；`cargo test -p veil-mermaid-offline`（5 条失败必须转绿）；`tests::corpus::dark_corpus_renders_differs_and_rasterizes_opaque` |
| 验收 | 云端可判：像素断言 + 截图；真实桌面：不需要；Win11 真机：Mermaid 渲染不回归（同命令在 Windows 上应仍绿） |
| 风险 | R-10（修复只对 `sans-serif` 生效，配置为具名字体时再次失败）、R-11（resvg 文本度量与 mermaid 布局度量不一致导致标签溢出） |
| 回退 | 单 commit 回退；回退后 Mermaid 仍「有图无字」（不劣于现状） |

### LW-06 · 图片解码（JPEG / WebP / BMP）

| 项 | 内容 |
|---|---|
| 优先级 | **P0**（用户可见：插入的 JPEG 不显示） |
| 里程碑 | M2 / W4 |
| 入口 | M1 门全绿；ST4 明确「错误分类与降级文案」不变 |
| 出口 | Linux 上 JPEG/WebP/BMP/GIF 可显示（`ImageData` 契约不变）；损坏文件仍降级 alt；PNG 路径不回退；Windows 仍走 WIC 且行为不变 |
| 改动面 | `crates/veil/src/platform/mod.rs:58-66`（`decode_image` 分派）；新增 `crates/veil/src/platform/image_linux.rs`（`image` crate 实现，含尺寸上限与像素格式转换）；`crates/veil/Cargo.toml`（`image` 由传递依赖改为显式声明，版本与 lock 对齐）；`crates/veil/src/lib.rs` 的 `FsImages` 测试（新增 JPEG 用例，取消 `#[cfg(windows)]` 限制） |
| 非目标 | 不支持 SVG/AVIF 首发；不做远程图片（属 LW-10 的 http 侧） |
| 测试 | 夹具：`tests/fixtures/red.jpg`（已有）+ 新增 1×1 WebP/BMP；`image_loader_decodes_jpeg_via_wic` 改造为跨平台用例；解码失败用例（垃圾字节）；20 MiB 上限用例复用 |
| 验收 | 云端可判：夹具渲染 + 截图；真实桌面：不需要；Win11 真机：WIC 路径不回归（`cfg(windows)` 用例仍绿） |
| 风险 | R-12（新增依赖抬高体积，超 14 MiB 门禁口径变化）、R-13（解码器对恶意样本的稳健性） |
| 回退 | 单 commit 回退；回退后 Linux 仅 PNG（现状） |

### LW-07 · 文件对话框（GTK 或 XDG Portal）

| 项 | 内容 |
|---|---|
| 优先级 | P1（首发可用性：打开/另存为当前是空操作） |
| 里程碑 | M3 / W5 |
| 入口 | M2 门全绿；ST4 定选型（portal 优先 or GTK 直接依赖）与降级路径 |
| 出口 | 打开 Markdown / 另存为可用；取消与失败可区分；`suggested` 语义（完整路径定位目录 / 裸文件名补「文档」目录）与 Windows 版一致；主线程不阻塞 |
| 改动面 | `crates/veil/src/platform/mod.rs:69-78`（`dialogs()`）；`crates/veil/src/platform/mod.rs:129-139`（删除 `NoDialogs` 或保留为 headless 实现）；新增 `crates/veil/src/platform/dialogs_linux.rs`；`crates/veil/Cargo.toml`（`ashpd` + tokio 或 `gtk4`）；`crates/veil-ui/src/app/ports.rs:76` 契约不变 |
| 非目标 | 不做自绘文件浏览器；不做最近文件系统级集成（属桌面环境） |
| 测试 | 集成：Xvfb 下触发打开菜单 → 断言对话框窗口出现（`xwininfo` 类名）→ ESC 关闭；保存路径回填用例（纯逻辑，headless）；`app_tests` 中 `save_as_*` 3 条失败用例转绿 |
| 验收 | 云端可判：对话框出现/取消/返回路径；真实桌面：portal 在 GNOME/KDE 的实际外观与「最近位置」；Win11 真机：Windows 对话框不回归 |
| 风险 | R-14（GTK 依赖链过重导致打包膨胀）、R-15（portal 在无 portal 的桌面不可用） |
| 回退 | 单 commit 回退到 `NoDialogs`；或 feature 关闭（若 ST4 采用可选依赖） |

### LW-08 · 单实例与多窗口 IPC

| 项 | 内容 |
|---|---|
| 优先级 | P1（双开两个窗口，会话/恢复态互相踩踏） |
| 里程碑 | M3 / W5 |
| 入口 | M2 门全绿；ST4 定「socket 路径与权限」和 `XDG_RUNTIME_DIR` 缺失时的行为 |
| 出口 | 二次启动把路径转给首实例并不开新窗；首实例收到后开新窗口；崩溃后残留 socket 可恢复；帧协议与超时语义不变（复用 `encode_frame`/`decode_frame`） |
| 改动面 | `crates/veil/src/platform/ipc.rs:362-381`（替换非 Windows 实现）、`ipc.rs:136-240`（Windows 实现保持）、新增 `ipc/unix.rs`（`UnixListener` + `flock` 锁文件 + 帧读写超时）；`crates/veil/src/lib.rs:121-135`（`acquire`/`send` 调用点保持签名） |
| 非目标 | 不做跨用户/跨机器转发；不做「单窗口内多标签」 |
| 测试 | 纯逻辑：`encode_frame`/`decode_frame` 往返（已有）；集成：连续两次启动 → 断言进程数 1、窗口数 2、路径正确；socket 被占用/权限不足的错误路径；`XDG_RUNTIME_DIR` 缺失的回退路径 |
| 验收 | 云端可判：进程/窗口计数 + 路径断言；真实桌面：不同桌面环境的运行时目录；Win11 真机：命名互斥路径不回归 |
| 风险 | R-16（残留 socket 导致「永远 Secondary」）、R-17（容器/CI 无 `XDG_RUNTIME_DIR`） |
| 回退 | 单 commit 回退；回退后回到「无单实例」（现状） |

### LW-09 · 打印与 PDF 导出

| 项 | 内容 |
|---|---|
| 优先级 | P1（当前完全不支持；PDF 是导出主出口） |
| 里程碑 | M3 / W6 |
| 入口 | LW-07 合入（错误出口可用）；LW-04 合入（PDF 字体来源）；ST4 冻结「打印后端」与「PDF 字体发现」规格 |
| 出口 | PDF 导出产出可搜索、可复制、含 CJK 子集的矢量 PDF；分页/书签/页码与 `pdf_layout` 同源；打印经 CUPS 出纸（真机项 `NOT_RUN` 可接受但必须登记）；失败时保留既有目标文件并给可操作错误 |
| 改动面 | `crates/veil/src/platform/print.rs`（GDI 实现拆为 `print/windows.rs`；新增 `print/mod.rs` 共享分页与 `print/cups.rs`）；`crates/veil/src/platform/pdf/font.rs:13-56`（字体候选表改为 fontconfig 发现，Windows 路径保留）；`crates/veil/src/platform/mod.rs:81-90`（`print()` 装配）；`crates/veil-ui/src/print.rs:33-41`（trait 与 `NoPrint` 不动，仅装配替换）；`crates/veil/Cargo.toml`（CUPS 绑定或 `lp` 子进程，二选一由 ST4 定） |
| 非目标 | 不做打印预览窗口；不做位图 PDF；不替换 `pdf-writer`/`subsetter` |
| 测试 | PDF：导出夹具 → `pdffonts`/`pdftotext`（可选工具）断言字体子集与文本可提取；页数/书签与 `pdf_layout` 单测同源；错误路径（只读目录、CJK 字体缺失）；打印：无 CUPS 时必须给明确错误（`NOT_RUN` 真机） |
| 验收 | 云端可判：PDF 生成、字体子集、文本可提取、分页一致；真实桌面：CUPS 队列真实出纸（`NOT_RUN`）；Win11 真机：GDI 打印与 PDF 不回归 |
| 风险 | R-18（CUPS 依赖过重）、R-19（PDF 字体子集化在 Noto CJK 上的 ToUnicode 正确性）、R-20（打印错误面阻塞 UI） |
| 回退 | 单 commit 回退到 `NoPrint`；PDF 与打印在同一包内可用 feature 分别关闭（ST4 决定粒度） |

### LW-10 · 平台集成（URL / 主题 / 语言 / 键位 / 关联 / 错误出口）

| 项 | 内容 |
|---|---|
| 优先级 | P1（多项用户可见缺口；单包内按子项可独立提交） |
| 里程碑 | M3 / W6 |
| 入口 | LW-07 合入（错误出口复用对话框机制） |
| 出口 | 子项逐条 PASS：①链接经 `xdg-open` 打开且保留 `link_safety` 校验；②深色模式经 portal 生效且正文/代码/表格配色正确；③`LANG`/`LC_MESSAGES` 解析语言，非 zh/en 有明确兜底；④打印快捷键在 Linux 可触发且不产生杂字符；⑤文件关联经 `.desktop` + `xdg-mime` 可注册/可撤销；⑥进程级错误有可见提示（非 `eprintln`） |
| 改动面 | `crates/veil/src/platform/shell.rs`（新增 Linux 实现或扩展）；`crates/veil/src/platform/theme.rs`（portal/GTK 读取，新增 `theme_linux.rs`）；`crates/veil/src/platform/locale.rs:52-60`（`system_langid` 改为 locale 解析）；`crates/veil-ui/src/input.rs:186`（键位映射，需产品决策 `Ctrl+P` 冲突）；`crates/veil/src/platform/assoc.rs:92-95`（Linux 实现）；`crates/veil/src/platform/error.rs:120-147`（GUI 错误出口） |
| 非目标 | 不做托盘图标、通知、自动更新；不做桌面环境专属集成（GNOME/KDE 扩展） |
| 测试 | URL：拒绝私有地址用例保持绿 + `xdg-open` 替身（PATH 注入假脚本）断言调用参数；主题：stub portal 返回 dark → 断言 token 选择；语言：`LANG=de_DE` / `LANG=zh_CN` / 空 三例；键位：X11 合成事件断言动作而非文本；关联：临时 `XDG_DATA_HOME` 下注册/撤销往返；错误出口：开源失败路径断言对话框出现 |
| 验收 | 云端可判：除真实主题外观与真实浏览器外的全部子项；真实桌面：深色模式观感、菜单里「打开方式」；Win11 真机：全部 Windows 实现不回归 |
| 风险 | R-21（`Ctrl+P` 已被快速打开占用，需产品裁决，可能触发键位契约变更）、R-22（portal 不可用时的降级被写成兜底补丁） |
| 回退 | 子项独立提交，逐项回退；任一项回退不影响其它项 |

---

## 3. 验收矩阵（三分法，包级汇总）

### 3.1 Linux 云端可判定（本线主战场）

| 判据 | 适用包 | 现状（ST1） |
|---|---|---|
| 构建 0 error / clippy 0 warning（两构建组合 + 三运行时后端） | LW-01、LW-02 | FAIL（3 error / 134 warning） |
| `veil-core` 全绿 + `boundary_guard` 全绿 | LW-01 | PASS |
| `veil-ui` / `veil-mermaid-offline` 全绿 | LW-04、LW-05、LW-07 | 13 + 5 FAIL |
| Xvfb 开窗 + 首帧埋点 + 截图存在性 | LW-02、LW-03、全部 | PASS（324.0 ms，超预算） |
| 渲染像素断言（CJK/表格/代码/公式/Mermaid/图片） | LW-04、LW-05、LW-06 | 部分 FAIL |
| 输入：键入、剪贴板、快捷键动作 | LW-08、LW-10 | 部分 PASS（`Ctrl+Alt+P` FAIL） |
| 进程/窗口计数（单实例） | LW-08 | FAIL |
| 打包内容、安装/卸载、desktop/metainfo 校验 | LW-03 | 未建立 |
| PDF 生成 + 字体子集 + 文本可提取 | LW-09 | FAIL |
| 首帧/击键 p99/RSS 门禁 | LW-02 起 | 仅首帧 |

### 3.2 必须真实 Linux 桌面（Xvfb 不可替代）

| 项 | 适用包 | 判定条件 | 当前 |
|---|---|---|---|
| Wayland 分数缩放 125/150% 与 per-output scale | LW-01、LW-04 | GNOME/KDE 实机 2 档截图 + 布局断言 | `NOT_RUN` |
| 真实 IME（ibus/fcitx）候选窗位置 | LW-10（P2 backlog） | 中文输入 6 步走查 | `NOT_RUN` |
| 桌面深色模式（portal）观感 | LW-10 | 系统切换后截图 + token 断言 | `NOT_RUN` |
| 桌面项/图标/MIME 在文件管理器中的实际表现 | LW-03、LW-10 | 「打开方式」列表 + 图标分辨率 | `NOT_RUN` |
| 真实 CUPS 出纸 | LW-09 | 打印 1 页并核对 | `NOT_RUN` |
| 多显示器/热插拔 | LW-01 | 双屏移动窗口 | `NOT_RUN` |
| 4K / 120–165 Hz | LW-02 | 高刷下滚动与首帧 | `NOT_RUN` |

### 3.3 必须回 Win11 真机

| 项 | 原因 | 当前 |
|---|---|---|
| Mica / DWM 深色标题栏 / 高对比度 | Windows 合成器专有 | `NOT_RUN` |
| 真实 DPI 100/125/150/200 与多屏混合缩放 | 需真实显示器 | `NOT_RUN` |
| 微软拼音/五笔真实候选窗 | Windows IME | `NOT_RUN` |
| GDI 打印与 Print-to-PDF | Windows 打印栈 | `NOT_RUN` |
| 文件关联注册表行为（不抢默认） | HKCU 语义 | `NOT_RUN` |
| 命名互斥单实例 | Windows kernel 对象 | `NOT_RUN` |
| Windows 侧 `cargo build/clippy/test` 不回归 | 任何 Linux 包都可能误伤 | 基线已绿（v3.1.5 CI） |

---

## 4. 发布列车与节奏（门禁驱动，不按日期）

| 列车 | 内容 | 启动条件 | 终止条件 | 产物 |
|---|---|---|---|---|
| **P2-0**（本文件） | M1–M3 全绿 | X1 已批准书面例外（P1 ST9 保持 open，release fail-closed）+ ST3 评审通过 | M3 门全绿 | Linux 可构建 + deb/rpm + 能力补齐（**不发布**） |
| **P2-1** | 真实桌面验收 + 发布 | P1 过 ST9；P2-0 全绿；ST6/ST7/ST8/ST9 依次通过 | ST9 通过 | 正式 `deb`/`rpm` + 发布说明（仍受「不 push/不 release」约束，需产品另行授权） |
| **P1**（既有） | Win11 首发 | 已在进行（ST5 满、待 ST6） | ST9 | Windows 产物 |

**硬约束**

1. P2-0 的任何产物**不进入** P1 的 ST7 集成顺序（`core → visual → qa → docs → signing`），也不改动 P1 的 5 个工作包。
2. P1 未过 ST9 前，Linux 包不得对用户发布、不得改 README 的「Windows-only」声明（ST0 §5）。
3. 本周期**只做本地 commit，不 push、不创建 release/tag**。
4. 停手条件沿用生产线 §5.3，并追加：X1/X2 未签字 → 停；ST2 登记表缺失 → 停新增范围（只允许已列 10 包）；任一包试图用 cfg 兜底 → 回 ST4。

---

## 5. 性能预算（候选值，ST4 冻结）

| 指标 | 口径 | Windows 门禁 | Linux 现状（ST1） | **候选预算** |
|---|---|---|---|---|
| 端到端首帧 | 进程入口 → 首次 present，release，10 万字文档，5 次中位 | < 100 ms | **324.0 ms** | **≤ 180 ms**（M1 后重测） |
| `app-fonts` 分段 | 同上埋点 | 无独立门禁 | +61 ms | **≤ 20 ms** |
| `window-created` 分段 | 同上埋点 | 无独立门禁 | +77 ms | **≤ 60 ms**（X11） |
| 击键 p99（内核 apply） | `bench/keystroke_p99.rs` 同口径 | < 16 ms | 未测 | **< 16 ms**（同口径） |
| 常驻 RSS | 打开 10 万字文档后峰值 | < 300 MB | 未测 | **< 300 MB** |
| 产物体积 | release 二进制字节数 | ≤ 14,680,064 B | 16,104,880 B | **≤ 18 MiB（18,874,368 B）＝弱约束**：不阻断 ST4，LW-05/06/09 落地后复评 |

> 预算变更必须记录口径与理由，禁止为了让曲线变绿而放宽（ST0 §3）。上表「候选」未经签核，**不得**作为门禁引用。

### 5.1 首帧测量协议（**方法先定，阈值不签核**）

> 裁决（2026-12-19）：**保持 180 ms 红灯，不签核、不放宽、不改门槛**。下面只固定「怎么测」，让后续复测可比；阈值仍为候选，等 `LW-04` 字体栈优化后复测再谈签核。

| 项 | 规定 |
|---|---|
| 被测对象 | `cargo build --release --locked -p veil` 产物（strip 前后不可混比，记录 `stat -c %s`） |
| 冷启动定义 | 每次采样都是**新进程**：进程入口 → 该进程**首次 present**（`veil-first-frame-ms`）。不预热、不复用进程；不清 OS page cache（清缓存不可复现，故不要求），但**必须连续采样**并在报告中写明「page cache 稳态」 |
| 采样次数 | **n ≥ 11**，逐次记录原始值；报**中位数**、**最大值**、最小值 |
| 参考机 | 无 GPU / **llvmpipe（Mesa 25.0.7）**；Xvfb **1364×1024×24**；rustc 1.99.1；报告须写明内核版本与 Xvfb 参数 |
| 文档 | 固定 `tools/ci/linux-smoke.sh` 内生成的 smoke 文档（中文正文 + 表格 + 代码块 + 公式），不换文档比数字 |
| 命令 | `bash tools/ci/linux-smoke.sh --binary target/release/veil --out dist/ci --runs 11`（脚本取中位数；`VEIL_FIRST_FRAME_BUDGET_MS` 仅控制判定，不改采样） |
| 判定 | 中位数与 180 ms 候选预算比较；**超了就是红**，不允许改 `--budget-ms` 过关，也不允许挑「最好一次」上报 |
| 现状（R11，2026-12-19） | 11 次：146.2 / 154.4 / 154.9 / 165.2 / 175.3 / 182.8 / 187.3 / 217.7 / 243.5 / 250.8 / 269.9 ms → **中位 182.8、最大 269.9** → **超预算，红**；归因 `app-fonts` 全量字体扫描与 `window-created`（ST1 §4） |
| 签核条件 | `LW-04` 落地后按本协议复测，中位 ≤ 180 ms 且最大值可解释；签核动作在 ST3 另立记录，**不在本条内自动生效** |

---

## 6. 风险登记

| # | 风险 | 触发 | 影响 | 缓解 | owner |
|---|---|---|---|---|---|
| R-00 | ~~ST2 无需求登记表~~ **已关闭** | — | — | `linux-port-st2.md` 交付 23 条登记需求；本文件评审通过即生效 | 产品 |
| R-01 | 能力边界退化成「第二套 cfg」 | 修 3 个编译错误图快 | 134 警告继续增长，技术债 | LW-01 加静态检查测试；ST4 ADR 明确禁止 | 架构 |
| R-02 | LW-01 一次改动过大 | 同时改装配/字体/媒体 | 无法逐包回退 | 只做装配与 import；行为改动留给后续包 | 架构 |
| R-03 | 字体与 Mermaid 同源问题被拆成两次改 | 两包并行且不协调 | 视觉回归难定位 | 先定字体契约，再修 SVG 侧；两包共享设计输入 | 渲染 |
| R-04 | 云端「能开窗」被当作「可用」 | 无真机 | 首发翻车 | 三分法矩阵；headless 结果只作回归 | QA |
| R-05 | CI 时长不可接受 | 全量 test + 3 组合构建 | 门禁被绕过 | 分层：build/clippy 必跑，ui test 允许分片 | QA |
| R-06 | deb/rpm 依赖漏列 | 靠推断写 control | 目标机缺库无法启动 | `ldd` 实测 + 容器安装冒烟 | 发布 |
| R-07 | 桌面图标与视觉契约 §九 冲突 | 未书面豁免 | 契约自相矛盾 | ST4 在契约里加「发行资产」豁免条款 | 视觉 |
| R-08 | 像素 golden 跨平台失效 | 字体度量差异 | 331 个 golden 无法复用 | golden 按平台分目录；跨平台只比结构 | 视觉 |
| R-09 | 最小系统无 fontconfig | 精简发行版 | 缺字 | 启动检测 + 明确降级文案（不是静默兜底） | 渲染 |
| R-10 | Mermaid 修复只对 `sans-serif` 有效 | 用户配置具名字体 | 再次空白 | 族名规范化 + 用例覆盖具名字体 | 渲染 |
| R-11 | resvg 度量与 mermaid 布局度量不一致 | 文本宽度不同 | 标签溢出/换行错 | 用同一度量源；加溢出像素断言 | 渲染 |
| R-12 | 新增解码依赖抬高体积 | `image` 全特性 | 超体积门禁 | 只开必要 feature；体积门禁按平台分列 | 渲染 |
| R-13 | 解码器恶意样本 | 用户打开异常图片 | 崩溃/占用 | 尺寸与解码上限；失败降级 alt（沿用现有） | 安全 |
| R-14 | GTK 依赖链过重 | 选 GTK 而非 portal | 打包体积/依赖爆炸 | portal 优先；GTK 作为可选实现 | 平台 |
| R-15 | 无 portal 的桌面 | 轻量 WM | 对话框不可用 | 启动探测 + 明确提示，不做静默空操作 | 平台 |
| R-16 | 残留 socket 导致永远 Secondary | 崩溃未清理 | 无法启动 | 锁文件 + PID 校验 + 超时 | 平台 |
| R-17 | `XDG_RUNTIME_DIR` 缺失 | 容器/CI | 单实例失效 | 显式回退路径 + 测试 | 平台 |
| R-18 | CUPS 依赖过重 | 选 libcups | 体积/打包 | 二选一（`lp` 子进程 or 绑定）在 ST4 定 | 平台 |
| R-19 | Noto CJK 子集 ToUnicode 错误 | 中文字体子集化 | PDF 复制乱码 | 用 `pdftotext` 断言；扩既有 PDF 用例 | 渲染 |
| R-20 | 打印错误面阻塞 UI | 同步 CUPS 调用 | 界面卡死 | 后台线程 + 状态栏错误（复用现有提示条） | 平台 |
| R-21 | `Ctrl+P` 冲突属**本轮不裁决**项 | 打印快捷键重映射 | 键位契约变更 | LW-09 前由 UX 架构师给出快捷键矩阵；矩阵落地前**不改任何快捷键**（含 `Ctrl+Alt+P` 现状保留） | UX 架构 |
| R-22 | portal 不可用被写成兜底补丁 | 图快 | 违反质量规则 | ST4 明确「不可用 = 明确错误」 | 架构 |

---

## 7. ST4 交接（本文件签核后必须产出的规格）

| # | ST4 交付物 | 覆盖包 | 签核人 |
|---|---|---|---|
| S-1 | ADR：平台能力边界（装配层不做 os 分支；`#[cfg]` 只出现在实现文件） | LW-01 | 架构 |
| S-2 | 契约 diff：`visual-contract.md` 增加「跨平台字体栈与度量容差」+「发行图标豁免」 | LW-03、LW-04 | 视觉 + 产品 |
| S-3 | 测试计划：Linux 三组合构建矩阵、headless 冒烟、像素断言清单（含 Mermaid 中文标签） | LW-02、LW-05 | QA |
| S-4 | 规格：对话框选型与降级、单实例 socket 协议与恢复、打印后端二选一 | LW-07、LW-08、LW-09 | 平台 + 架构 |
| S-5 | 快捷键矩阵（`Ctrl+P` 归属，由 UX 架构师出）＋ 语言兜底策略 | LW-10（矩阵亦是 LW-09 前置） | UX 架构 + 产品 |
| S-6 | 性能预算冻结（本文件 §5 候选值 → 签核值）+ 门禁阈值入库 | 全部 | 渲染 + 产品 |

**ST3 出口判定**：入口已满足（ST2 登记表 + X1/X2/X3 裁决）；§1 里程碑门、§2 包字段、§3 验收矩阵、§6 风险登记齐备 → 出口内容完整。**当前状态 = 提案（待 ST3 评审签字）**；评审通过后 ST4 入口合法，未通过不得进 ST4，更不得进 ST5。

**包 ↔ 需求追溯**（ST2 登记表 ID）：

| 包 | 承接需求 |
|---|---|
| LW-01 | 全部（构建/门禁前提，无独立需求 ID） |
| LW-02 | 全部（门禁载体） |
| LW-03 | 交付形态（deb/rpm），无独立需求 ID |
| LW-04 | R-L05 |
| LW-05 | R-L03 |
| LW-06 | R-L04、R-L06（位图粘贴） |
| LW-07 | R-L09 |
| LW-08 | R-L10 |
| LW-09 | R-L15、R-L16 |
| LW-10 | R-L11、R-L12、R-L17、R-L18、R-L19（动作侧，键位矩阵另行）、R-L20 |

---

## 8. 签署记录（**协调者签字 2026-12-19 · 用户可否决**）

| 项 | 内容 |
|---|---|
| 签字 | 协调者签字（2026-12-19） |
| 决定 | **ST3 通过，进入 ST4 第一波 `LW-01`**（能力边界 + Linux 构建/打包骨架的前半段） |
| 依据 | **ST8 R5 PASS**（复核结论）；本文件 §1 里程碑门、§2 包字段、§3 验收矩阵、§6 风险登记齐备 |
| 已知待回填项 | **N17–N22**（6 项）登记为已知待回填，**不阻断 ST4**；内容以 ST8 R5 报告为准，本文件不复制；回填后在本节追加一行「N17–N22 已回填」，未回填前不得把相关结论写成 PASS |
| 保留权利 | **用户可否决**；否决即本文件回 `PARTIAL`，ST4 已开工的 `LW-01` 停在证据阶段，不进入 ST5 |
| 生效范围 | 仅 `LW-01`；`LW-02`/`LW-03` 及其余包需各自经 ST4 签核后按 §1 波次开 |
| 与 §1 波次的关系 | W1（`LW-01`）的启动条件「ST3 评审通过」由本节满足；其余条件（X1/X2/X3 已批准、独立 WIP ≤3）见 ST0 §6 与 `current-cycle.md` §7 |

## 9. 变更记录

| 日期 | 变更 |
|---|---|
| 2026-12-19 | 首版：由 ST1 的 P0/P1/P2 缺口收敛为 3 里程碑 / 10 工作包；补验收矩阵、风险登记、性能候选预算与 ST4 交接；标注 ST2 入口缺口与 X1/X2 依赖 |
| 2026-12-19 | 裁决落档：ST2 登记表建立（R-00 关闭、入口合法）；X1 批准书面例外（P1 ST9 保持 open、release fail-closed）；X2 独立 WIP 池 ≤3；X3 平台线文档为阶段产物；`Ctrl+P` 本轮不裁决（R-21 转 UX 架构，矩阵前不改快捷键）；体积 18 MiB 标为弱约束、不阻断 ST4；新增包↔需求追溯表 |
| 2026-12-19 | **协调者签字，进入 ST4 第一波 `LW-01`**；依据 ST8 R5 PASS；N17–N22 记为已知待回填、不阻断 ST4；用户可否决，否决回 PARTIAL |
| 2026-12-19 | 新增 §5.1 首帧测量协议（方法固定、阈值不签核） | 裁决：保持 180 ms 红灯，不放宽 | 规定冷启动定义、n≥11、中位+最大、参考机 llvmpipe/1364×1024、命令与脚本、判定与签核条件；现状 R11 中位 182.8 > 180 → 红，等 `LW-04` 后复测再谈签核 |
