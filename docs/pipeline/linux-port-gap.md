# Linux 平台线 ST1 · 事实基线与架构

> 阶段：**ST1 事实基线与架构**（依据 `docs/pipeline/icm-project-pipeline.md` §3「ST1 · 事实基线与架构」）
> 入口：ST0 章程冻结 —— **PASS（协调者代签，用户可否决；见 `linux-port-st0.md` §6）**；本文件只记录**事实**，不代替裁决
> 出口：可复算的事实基线（main SHA、构建/运行依赖、分层边界、已知不可用环境）
> 阶段字段：负责人 = 架构/内核 + QA；WIP = 2 条基线（产品基线＝本文件，架构基线＝`docs/architecture-layering.md`）；失败回退 = 事实与代码/环境不一致 → 回 ST0（边界不明）或补 ADR；发布节奏 = **不发布**，基线变更只记录、不触发版本
> 角色：本文件是 Linux 平台线**所有实测数字的唯一居所**；ST0 只写结论，ST3 只写范围与门
> 证据口径：每条给命令；未执行写 `NOT RUN` 并写明缺什么；截图与日志均为真实进程产物

---

## 1. 可复算事实（ST1 check 实测）

```text
$ git rev-parse HEAD
20d321480e88995151bf23125c6f07dc5759e047      # 20d3214「feat: update workspace」= 7ca5f82 + 本线两份文档与 4 张截图
$ git log --oneline -2
20d3214 feat: update workspace
7ca5f82 docs(release): record v3.1.5 assets, gates and signing status   # 代码基线（v3.1.5）

$ cargo metadata --format-version 1 --no-deps | python3 -c "import json,sys;print(len(json.load(sys.stdin)['packages']))"
4                    # veil-core / veil-ui / veil-mermaid-offline / veil
$ cargo metadata --format-version 1 | python3 -c "import json,sys;print(len(json.load(sys.stdin)['packages']))"
362                  # 含传递依赖的全部包

$ cargo test -p veil-ui --test boundary_guard
test result: ok. 13 passed; 0 failed; 0 ignored          # 分层边界与 docs/architecture-layering.md 一致
```

| 事实 | 值 | 说明 |
|---|---|---|
| 代码基线 | `7ca5f82`（v3.1.5） | `20d3214` 只增加 `docs/pipeline/` 文档与截图，**无代码改动** |
| 工作区 crate | 4 个（core / ui / mermaid-offline / veil） | 与 `architecture-layering.md` 三层映射一致 |
| 依赖规模 | 362 个包（含传递） | 未做依赖预算增量对比（`NOT RUN`：缺基线快照同居所） |
| 架构边界 | `boundary_guard` 13/13 PASS on Linux | 机制层/编排层未反向依赖；产品层不使用未类型化错误 |
| 已知不可用环境 | 云端 Win11 VM 只有 TCG、无 GPU/真实 DPI/Mica；本 Linux 沙箱无 `/dev/dri` | 两类环境的能力边界见 §2、§7 |

## 2. 执行环境（可复算）

| 项 | 实测值 | 命令 |
|---|---|---|
| OS / 内核 | Debian 13 (trixie)，Linux 6.18.5，x86_64 | `cat /etc/os-release` / `uname -a` |
| CPU / 内存 | 5 vCPU / 9 GiB | `nproc` / `free -g` |
| GPU 设备 | **无** `/dev/dri` | `ls /dev/dri` |
| 显示服务 | X.Org 21.1.16，`DISPLAY=:99`，1364×1024×24bit（Xvfb + XFCE/xfwm4/picom） | `xdpyinfo -display :99` |
| Wayland | weston headless 后端（自建 socket） | `weston --backend=headless-backend.so` |
| 渲染器 | Mesa 25.0.7 **llvmpipe**（LLVM 19.1.7），`Accelerated: no` | `LIBGL_ALWAYS_SOFTWARE=1 glxinfo -B` |
| 字体 | fontconfig 157 项：DejaVu / Liberation / Noto Sans CJK / Noto Color Emoji；**无 Microsoft YaHei / Segoe UI / Consolas** | `fc-list : family \| sort -u` |
| Rust | rustc 1.99.1 (58cf8f9c3 2026-10-13)，cargo 1.99.1 (5f94df478) | `rustc -V` / `cargo -V` |
| 原生工具链 | gcc 14.2.0、GNU ld 2.44、pkg-config 1.8.1 | `gcc --version` 等 |
| 网络 | 出网需 HTTP 代理 `http://127.0.0.1:18080`；apt 默认源 `mirrors.volces.com` 不可达 | `env \| grep -i proxy` |

```text
$ LIBGL_ALWAYS_SOFTWARE=1 glxinfo -B | head -8
direct rendering: Yes
Extended renderer info (GLX_MESA_query_renderer):
    Vendor: Mesa (0xffffffff)
    Device: llvmpipe (LLVM 19.1.7, 256 bits) (0xffffffff)
    Version: 25.0.7
    Accelerated: no
$ ls /dev/dri
ls: cannot access '/dev/dri': 没有那个文件或目录
```

复现环境（仅容器内，不涉及仓库）：

```bash
sudo sed -i 's|http://mirrors.volces.com|https://mirrors.tuna.tsinghua.edu.cn|g' /etc/apt/sources.list.d/debian.sources
sudo apt-get -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 update -qq
sudo apt-get -o Acquire::http::Proxy=http://127.0.0.1:18080 -o Acquire::https::Proxy=http://127.0.0.1:18080 install -y \
  build-essential pkg-config libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev libx11-dev \
  libxcursor-dev libxrandr-dev libxi-dev libgl1-mesa-dri mesa-utils libegl1 libglx-mesa0 \
  xvfb x11-utils x11-apps imagemagick fonts-dejavu-core fontconfig libfontconfig1-dev libfreetype6-dev \
  weston xdotool xclip
```

## 3. 构建事实

### 3.1 工作区原始构建：失败（3 个错误）

```bash
cargo build --workspace --locked 2>&1 | tee /tmp/lp/build.log   # 在仓库根目录执行
```

```text
error[E0432]: unresolved import `crate::platform::pdf_layout`
  --> crates/veil/src/platform/pdf/page.rs:10:22
   | use crate::platform::pdf_layout::{LinkAnnot, LinkTarget};
note: found an item that was configured out
  --> crates/veil/src/platform/mod.rs:20:16
19 | #[cfg(windows)]
   |       ------- the item is gated here
20 | pub(crate) mod pdf_layout;

error[E0425]: cannot find type `NativeWindow` in this scope
   --> crates/veil/src/platform/mod.rs:826:34
826 |     fn apply(&mut self, _window: NativeWindow, _dark: bool) {}

error[E0433]: cannot find type `LinkError` in this scope
   --> crates/veil/src/platform/mod.rs:146:27
146 |         Err(UiError::Link(LinkError::Unsupported))

error: could not compile `veil` (lib) due to 3 previous errors; 6 warnings emitted
```

依赖层零错误（winit 0.30.13 的 X11+Wayland 后端、softbuffer 0.4.8、cosmic-text 0.19、rquickjs 内联 QuickJS C、resvg 0.50 全部编译通过）；错误集中在产品 crate `veil`。全量依赖编译约 4 分钟（5 vCPU）。

### 3.2 最小探针：3 行 cfg 修正后构建成功（**不落在工作区**）

为区分「Linux 不可移植」与「3 处 cfg 边界写错」，把仓库复制到 `/tmp/lp/probe` 后做最小改动（工作区文件未改动）：

```text
$ cd /tmp/lp/probe && git diff --stat
 crates/veil/src/platform/mod.rs | 6 +++---
 1 file changed, 3 insertions(+), 3 deletions(-)

@@ -16,7 +16,6 @@
-#[cfg(windows)]
 pub(crate) mod pdf_layout; // Wave 4：Markdown → PDF 版面（纯逻辑，可单测）
@@ -40,8 +39,9 @@
 use veil_ui::{
-    ConfigStore, FileDialog, FileWatcher, ImageData, Location, PersistEnv, RecoveryStore,
-    SessionStore, SnapshotMeta, SnapshotStore, SystemTheme, ThemeEnv, UiError, WindowEffects,
+    ConfigStore, FileDialog, FileWatcher, ImageData, LinkError, Location, NativeWindow, PersistEnv,
+    RecoveryStore, SessionStore, SnapshotMeta, SnapshotStore, SystemTheme, ThemeEnv, UiError,
+    WindowEffects,
 };
```

```text
$ cargo build --workspace --offline
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 12.38s
$ cargo build --release --bin veil --offline
    Finished `release` profile [optimized] target(s) in 3m 12s
$ stat -c '%s bytes' target/release/veil
16104880 bytes
$ 构建警告数（veil lib）
134 warnings
```

| 事实 | 值 |
|---|---|
| Linux release 产物 | 16,104,880 B（15.36 MiB） |
| Windows v3.1.5 基线体积 | 14,135,296 B |
| 差异 | +13.9%（**原因未验证**：未做 ELF/PE section 级比对） |
| Linux 编译警告 | 134 条（均为 cfg 掉 Windows 路径后的 `dead_code`/`unused`）；Windows CI 是 `-D warnings` 零警告门禁 |

> 事实判定：错误 3 处、位置集中、语义是「名字解析」而非架构不可移植 → 属 **cfg 边界缺陷**。探针写法**不是**建议修法（用户规则禁止补丁式兜底），正确修法属 ST3/ST4 范围。

## 4. 运行事实

### 4.1 X11：开窗 + 首帧

```bash
cd /tmp/lp/probe && DISPLAY=:99 VEIL_PERF_TRACE=1 VEIL_HOME=/tmp/lp/home ./target/debug/veil /tmp/lp/doc.md
```

```text
veil-stage-ms: cli-done 6.1
veil-stage-ms: ipc-done 6.7
veil-stage-ms: doc-load 6.9
veil-stage-ms: app-config 36.0
veil-stage-ms: app-theme 36.7
veil-stage-ms: app-startup-doc 36.8
veil-stage-ms: app-editor 38.1
veil-stage-ms: app-fonts 96.7
veil-stage-ms: app-index 97.4
veil-stage-ms: app-new 97.4
veil-stage-ms: window-created 193.4
veil-stage-ms: first-render-start 193.4
veil-stage-ms: first-present 328.5
veil-first-frame-ms: 328.5
```

窗口真实存在（X 服务器读回）：

```text
$ xwininfo -root -tree | grep "veil\" \"veil\""
0x2000002 "…": ("veil" "veil")  900x700+2+28  +222+158
```

![X11 首帧：正文/表格/代码块/引用/列表/emoji](assets/linux-st0-x11-first-frame.png)

### 4.2 输入：键入 + 系统剪贴板

```bash
printf 'CLIPBOARD-PASTE-OK 中文粘贴' | xclip -selection clipboard -d :99
xdotool windowactivate --sync $WID; xdotool key --window $WID ctrl+v
xdotool type --window $WID "typed-by-xdotool"
```

![X11 输入：剪贴板粘贴 + 键入均进入编辑器](assets/linux-st0-x11-input.png)

状态栏由「90 字 · 行 1, 列 1」变为「100 字 · 行 1, 列 40」。

### 4.3 Wayland：headless weston

```text
veil-stage-ms: app-fonts 78.7
veil-stage-ms: window-created 369.5
veil-stage-ms: first-present 434.3
veil-first-frame-ms: 434.3            # release；headless 合成器，不可作为真实桌面基线
```

### 4.4 首帧性能（ST1 事实，release，X11）

| 轮次 | first-frame-ms | 备注 |
|---|---|---|
| 1 | 170.1 | 冷启动 |
| 2 | 338.6 | |
| 3 | 324.0 | |
| **中位** | **324.0** | Windows 门禁 < 100 ms → **不达标** |

阶段分解（244.3 ms 那次）：

```text
cli-done 2.2 → ipc-done 2.6 → doc-load 3.0 → app-config 41.2 → app-theme 41.3
→ app-startup-doc 41.6 → app-editor 41.7 → app-fonts 102.4 → app-index 102.5
→ app-new 102.5 → window-created 179.7 → first-render-start 179.7 → first-present 244.3
```

| 段 | 增量 | 归因 |
|---|---|---|
| `app-config` | +38 ms | 首次读 `$XDG_CONFIG_HOME/veil`（空目录），overlayfs 冷读 |
| `app-fonts` | **+61 ms** | `minimal_font_system()` 在 Linux 必返回 `None`（无 `SystemRoot/windir`）→ 回退 `FontSystem::new()` 全量扫描 |
| `window-created` | **+77 ms** | winit X11 连接 + 建窗 + 首轮配置 |
| 首帧绘制 | +65 ms | 布局 + 光栅 + softbuffer present |

其他：debug 首帧 328.5 / 340.1 ms；Wayland headless debug 562.6 ms。

## 5. 能力事实矩阵（实测）

| 能力 | 结果 | 证据 |
|---|---|---|
| 中文正文 / 标题 / 列表 / 引用 / 表格 / 代码块（语言标签 + 复制按钮） | **PASS** | 首帧截图 |
| Emoji（Noto Color Emoji） | **PASS** | 首帧截图 |
| 行内公式 `$E=mc^2$`、块级积分式 | **PASS** | 渲染探针截图 |
| PNG 图片 | **PASS** | 渲染探针截图 |
| JPEG / WebP | **FAIL** | stderr `图片加载失败（降级为 alt 文本） …/pic.jpg: 当前平台仅支持 PNG 图片` |
| Mermaid 图形（节点/箭头/连线） | **PASS** | 渲染探针截图 |
| Mermaid 图内文字（ASCII 与中文各测一次） | **FAIL**：标签全空 | 两个探针均无文字；单测 `id="node_0" has too few rasterized text pixels` |
| 导出 PDF | **FAIL** | 状态栏 `当前平台暂不支持导出 PDF；可改用「导出 HTML」，或在支持打印的平台上重试` |
| 打印 `Ctrl+Alt+P` | **FAIL**：未触发动作，插入字符 `p`（两次复现） | 截图 + `veil-ui/src/input.rs:186` |
| 文件关联 `/register` | **FAIL**：`exit=1` | `Veil 文件关联失败: 当前平台不支持文件关联（仅 Windows）` |
| 单实例 | **FAIL**：两进程各自开窗 | `xwininfo` 两个 `("veil" "veil")` |
| 界面语言跟随系统 | **FAIL**：`LANG=en_US.UTF-8` 仍中文 | 对照截图；`platform/locale.rs:58-60` |
| 打开/另存为对话框 | **FAIL**：空操作（`NoDialogs` 恒 `None`） | `platform/mod.rs:129-139`（代码事实，未截图） |
| 崩溃取证落盘 | `NOT RUN` | 未触发 panic |

![Mermaid 图形正常、图内文字全空；公式正常](assets/linux-st0-render-mermaid-math.png)

![PDF 导出不支持的真机提示](assets/linux-st0-pdf-unsupported.png)

## 6. 测试事实

```bash
cargo test -p veil-core --offline
cargo test -p veil-mermaid-offline --offline
cargo test -p veil-ui --offline
cargo test -p veil-ui --test boundary_guard --offline
```

| 套件 | 结果 | 判定 |
|---|---|---|
| `veil-core` | **390 用例：389 pass / 1 ignored**，集成套件（conformance、gfm、fuzz、real-world）全绿 | Linux 可直接作 core 门禁环境 |
| `veil-mermaid-offline` | 32 用例：**25 pass / 5 fail / 2 ignored** | 失败全部指向「图内文字没有像素」 |
| `veil-ui` | 1534 用例：**1506 pass / 13 fail / 15 ignored**（50.2 s） | 13 条按根因分六类（与下表 6 行一一对应） |
| `veil`（**LW-01 后首次进入 harness**，R11 树 `fcc754c8`） | lib 目标 263 用例：**259 pass / 3 fail / 1 ignored**（5.48 s）；`--list` 全目标共 **275** 条，其中 **68 条 `pdf_layout`**；ignored = `platform::mermaid_offline::tests::perf_mermaid_cold_warm`（性能探针） | 3 条全为既有 Linux 路径/字体语义问题（V-2/V-3/V-4），逐条登记见 `linux-port-st4.md` §3.7；V-1（`head.rs:297` 断言缺陷）已由 R11 的 `6704c669` 修正**转绿**（`head.rs` −4，仅删断言，无行为改动）。该包在 `LW-01` 之前**无法在 Linux 编译**，故 ST1 首版没有本行；R10 报的「58 条 `pdf_layout`」是旧口径（口径差见下） |
| `boundary_guard` | **13 pass / 0 fail** | 架构边界在 Linux 成立 |

**`pdf_layout` 用例数对账（以 `cargo test -p veil -- --list` 为准）**

```bash
cargo test -p veil --locked -- --list 2>/dev/null | grep 'platform::pdf_layout::tests::.*: test$' | wc -l   # 68
```

| 子模块 | 条数 |
|---|---:|
| `consistency` | 8 |
| `layout` | 17 |
| `links` | 11 |
| `media` | 12 |
| `table` | 5 |
| `text` | 13 |
| `spike` | 2（`spike::pdf_linebreak_spike_compare_current_and_unicode_linebreak`、`spike::pdf_linebreak_spike_mandatory_breaks_and_overlong_words`） |
| **合计** | **68** |

**R10 的 58 从哪来**：`68 − consistency(8) − spike(2) = 58`。即旧数字是在 `consistency`（屏幕/PDF 一致性套件）与 `spike`（断行考古用例）两个子模块纳入前统计的，之后未更新。证据：R10 自己的 `veil-list.log`（tree `34159bd2`）里 `pdf_layout::tests::` 行同样是 68 条，其中 `consistency` 8、`spike` 2——**旧口径与 R10 自身日志也不一致**。故一律以 `--list` 的 **68** 为准。

`veil-mermaid-offline` 失败原文：

```text
thread 'tests::render::dark_mindmap_all_label_levels_have_readable_pixels' panicked at
crates/veil-mermaid-offline/src/tests/support.rs:988:5:
id="node_0" has too few rasterized text pixels
```

失败清单与根因归类：

| 根因 | 用例 |
|---|---|
| 字体族/字面（Windows 族名落空） | `view::layout::typography_tests::minimal_font_set_keeps_bold_and_italic_faces`、`…::minimal_font_set_covers_cjk_latin_mono_and_emoji`、`view::layout::inline_tests::codeblock_latin_face_is_mono_family` |
| 文本度量/断行漂移 | `view::layout::inline_tests::word_joiner_adds_no_advance`、`app_tests::app::source_plain_long_line_wraps_within_content_width`、`app_tests::render::oversized_block_tail_is_painted_after_scroll` |
| POSIX 文件语义 | `docio::tests::recovery_read_only_target_fails_without_clobbering`（POSIX 目录可写即可 rename 覆盖只读文件） |
| 目录枚举顺序 | `view::quick_open::tests::candidates_put_recent_first_and_dedup_dir_files` |
| 图片/资产迁移路径 | `security_tests::image_reference_legitimate_paths_still_work`、`app_tests::app::save_as_asset_migration_incomplete_is_visible`、`app_tests::app::save_as_to_other_directory_migrates_relative_images` |
| Mermaid | `app_tests::media::mermaid_snapshot_relative_path_survives_document_move`、`app_tests::blocks::dark_kbd_renders_on_dark_surface` |

**复测（2026-12-19，集成树 `b1dcd366` + LW-01，同一 Xvfb :99 环境）**：1550 用例 → **1524 pass / 11 fail / 15 ignored**（51.0 s）。相对本表 13 条，`app_tests::app::source_plain_long_line_wraps_within_content_width` 与 `app_tests::render::oversized_block_tail_is_painted_after_scroll` 转绿，归因 **P1 的断行/渲染修复**（不是 LW-01）；其余 11 条根因不变，仍属上表六类。用例总数 +16 来自 P1 新增测试。

## 7. 已知不可用环境（NOT RUN 清单）

| 项 | 状态 | 缺什么 |
|---|---|---|
| 真实 GPU 渲染 | `NOT_RUN` | 无 `/dev/dri`；且仓库**零 wgpu**（ADR-011），GPU 路径本不存在 |
| 系统 DPI 125/150/200% 与分数缩放 | `NOT_RUN` | Xvfb 固定 96 dpi 单屏 |
| 多显示器 / 热插拔 | `NOT_RUN` | Xvfb 单屏 |
| 中文 IME 候选窗 | `NOT_RUN` | 容器无 ibus/fcitx |
| 物理打印 / CUPS | `NOT_RUN` | Linux 走 `NoPrint`；无 cupsd |
| 4K / 120–165 Hz | `NOT_RUN` | 虚拟显示 60 Hz |
| 真实键盘布局与 AltGr | `PARTIAL` | 仅 xdotool 合成事件（已复现 `Ctrl+Alt+P` 失效） |
| 远程图片 https 抓取 | `NOT_RUN` | `http.rs` 为 WinHTTP FFI，Linux 无该路径 |
| Windows 专属观感（Mica/DWM/高对比度） | `NOT_RUN` | 平台不存在，转 Win11 真机 |
| 体积差异归因 | `NOT_RUN` | 未做 section 级对比 |
| 依赖预算增量 | `NOT_RUN` | 缺历史快照 |

## 8. 架构边界与平台耦合（事实）

### 8.1 分层（与 `docs/architecture-layering.md` 一致，`boundary_guard` 13/13 验证）

| 层 | crate | Linux 可移植性事实 |
|---|---|---|
| 策略层 | `veil-core` | 零平台依赖；390 用例全绿 |
| 机制层 | `veil-ui`（+ `veil-mermaid-offline`） | 通过端口 trait 与平台解耦；平台差异集中在字体与 Mermaid 文本 |
| 编排层 | `veil` | 平台实现全部手写 Win32 FFI + `#[cfg(windows)]`；非 Windows 只有「编译用兜底」 |

### 8.2 条件编译分布

```text
$ grep -rn "cfg(windows)\|cfg(unix)\|cfg(target_os\|cfg(not(windows))\|compile_error!" --include='*.rs' crates | wc -l
167
$ grep -rln "cfg(windows)" --include='*.rs' crates | wc -l
24
```

集中文件（`#[cfg(windows)]` / `#[cfg(not(windows))]` 成对出现，即「Windows 实现 + 兜底」模式）：

| 文件 | 处数 | 角色 |
|---|---:|---|
| `crates/veil/src/platform/mod.rs` | 35 | 能力装配总闸 |
| `crates/veil/src/platform/assoc.rs` | 11 | `.md` 文件关联（注册表） |
| `crates/veil/src/platform/ipc.rs` | 11 | 单实例 + 新窗口 IPC |
| `crates/veil/src/platform/pdf/mod.rs` | 9 | 原生 PDF 输出 |
| `crates/veil/src/platform/pdf/font.rs` | 9 | PDF 字体链 |
| `crates/veil/src/platform/clock.rs` | 7 | 本地时区 |
| `crates/veil/src/lib.rs` | 4 | `qa` 门面、只读目标保存测试 |

无任何 `compile_error!`：Linux 失败源于名字解析，不是显式拒绝。

### 8.3 呈现路径（事实，非建议）

| 项 | 事实 | 证据 |
|---|---|---|
| 窗口 | winit 0.30，`Window::default_attributes()`，原生装饰，自绘 chrome 仅内容区 | `veil-ui/src/app/mod.rs:643-677` |
| 呈现 | softbuffer 0.4.8：Windows 用 Win32 后端；Linux 用 X11 后端（x11rb + MIT-SHM）与 Wayland 后端（SHM） | `softbuffer-0.4.8/src/backends/x11.rs:35` |
| GPU | 无（wgpu 计数 0） | `Cargo.lock` |
| 字体发现 | 最小闭集读 `%SystemRoot%\Fonts` 的 14 个 Windows 字体文件；非 Windows 回退 `FontSystem::new()` | `veil-ui/src/view/layout/mod.rs:722-851` |
| 字体族名 | `Microsoft YaHei UI` / `Segoe UI` / `Consolas` / `Courier New` | `veil-ui/src/tokens.rs:405-407` |
| IME | Windows：`platform/ime.rs:46-93` Imm32 锚点；Linux：`NoopImeAnchor` | `platform/mod.rs:106-115` |
| 对话框 | Windows：`GetOpenFileNameW` + COM `IFileSaveDialog`；Linux：`NoDialogs` 恒 `None` | `platform/windows.rs:121-153`、`platform/mod.rs:129-139` |
| 单实例 | Windows：命名互斥 + 命名管道；Linux：恒 Primary、`send()` 为 `Unsupported` | `platform/ipc.rs:136-240`、`362-381` |
| URL 打开 | Windows：`ShellExecuteW`；Linux：`Err(Link(Unsupported))` | `platform/shell.rs`、`platform/mod.rs:141-148` |
| 图片解码 | Windows：WIC（JPEG/WebP/BMP/GIF/TIFF）；Linux：恒 `Err(Unsupported)` | `platform/wic.rs`、`platform/mod.rs:63-66` |
| 远程图片 | WinHTTP FFI（1300 行，含私网拒绝/逐跳复核/20 MiB 上限） | `platform/http.rs:447+` |
| 打印 / PDF | 同一 `Print` 端口：GDI 打印 + `render_pages`；字体链是 Windows 路径表 | `platform/print.rs`、`pdf/font.rs:13-56`、`veil-ui/src/print.rs:33-41` |
| 主题 / 外观 | Windows：注册表深色态 + DWM Mica + 高对比度；Linux：`NoSystemTheme` / `NoEffects` | `platform/theme.rs`、`platform/mod.rs:795-829` |
| 系统语言 | Windows：`GetUserDefaultUILanguage`；Linux：恒 0 → 归 `zh-CN` | `platform/locale.rs:52-60` |
| 工作区矩形 | Windows：`SPI_GETWORKAREA`；Linux：`None`（用整屏） | `veil-ui/src/app/mod.rs:481-526` |
| 配置/数据目录 | **已跨平台**：`%APPDATA%` / `$XDG_CONFIG_HOME` / `~/.config`，`VEIL_HOME` 可覆盖 | `veil-ui/src/theme/config.rs:495-560` |
| 文件监听 / 剪贴板 / HTML 导出 | **已跨平台**：notify / arboard / `export/mod.rs:137` | 实测粘贴成功 |

### 8.4 可复用抽象（事实，不是方案）

| 端口 | 定义 | Linux 侧现状 |
|---|---|---|
| `FileDialog` | `veil-ui/src/app/ports.rs:76` | `NoDialogs`（恒 None） |
| `UrlOpener` | `ports.rs:136` | `NoUrlOpener` |
| `Print`（含 `export_pdf`） | `veil-ui/src/print.rs:33` | `NoPrint` + trait 默认实现 |
| `ImeAnchor` | `ports.rs:145` | `NoopImeAnchor` |
| `SystemTheme` / `WindowEffects` | `veil-ui/src/theme/detect.rs:33-37` | `NoSystemTheme` / `NoEffects` |
| `NativeWindow` | `theme/detect.rs:7`（`{ hwnd: isize }`） | 可承载 X11 `Window` 值；字段命名是 Windows 语义 |
| `Clipboard` / `FileStore` / `Clock` / `FileWatcher` / 存储四件套 / `Exporter` | `ports.rs:4-226` | 已跨平台可用 |

## 9. 打包与 CI 现状（事实）

| 项 | 现状 | 路径 |
|---|---|---|
| 安装包 | Inno Setup `veil-setup-<ver>.exe`，per-user 装到 `%LOCALAPPDATA%\Programs\Veil` | `installer/veil.iss`、`tools/installer.ps1` |
| 发行脚本 | PowerShell：构建 → 门禁 → 体积 → 冒烟 → 产物 | `tools/release.ps1`、`tools/smoke_launch.ps1` |
| 主 CI | `runs-on: windows-latest`（fmt / test / clippy `-D warnings` / 许可 / SBOM / deny / CommonMark+GFM） | `.github/workflows/ci.yml:10` |
| 发行 CI | `runs-on: windows-latest`，Windows-only（v3.1.4 起移除 `core-linux` job） | `.github/workflows/release.yml:20` |
| Linux CI | 仅手动 `workflow_dispatch`，只跑 `cargo check/test -p veil-core` | `.github/workflows/core-portability.yml:6,19,37-41` |
| 图标资产 | `veil.ico` 46 KB、`veil-doc.ico`、`veil-32.rgba`、`Markdown.png`；**无 hicolor 多尺寸 PNG/SVG** | `icons/` |
| Linux 打包 | **不存在**（无 deb/rpm/AppImage/flatpak 配置，无 `.desktop`，无 AppStream metainfo） | 全仓检索无命中 |

## 10. 与既有基线的一致性核对（ST1 check）

| 事实源 | 声明 | 与本文件是否矛盾 |
|---|---|---|
| `README.md:169` | 「Veil is a Windows-only desktop application … not claimed to build or run on Linux」 | **不矛盾**：本线处于 P2-0 事实阶段，未发布、未声明支持；但其表述需在 P2 正式开线时由产品改写 |
| `docs/qa/release-facts-2026-11-27.md:51,58` | CI/发布范围仅 Windows，`core-linux` job 已移除 | 一致 |
| `docs/qa/quality-baseline-2026-12-07.md` | 质量基线未包含 Linux 运行时 | 一致（本文件补充 Linux 事实，未改写既有基线） |
| `docs/architecture-layering.md` | 三层架构、策略层仅 3 项硬依赖 | 一致（`boundary_guard` 13/13） |
| `docs/design/visual-contract.md:341` | 不引入图标资产 | **潜在冲突**：Linux 桌面项需要多尺寸图标 → 属 ST0 §2 已记录的豁免，需在 ST4 写入契约 |

## 11. 事实缺口（交给 ST2 / ST3，不在本文件裁决）

1. **无正式需求登记表**（ST2 未建立）：Linux 平台线目前只有用户口头目标，缺「来源、用户价值、非目标判定、验收口径、优先级」字段。
2. **依赖预算无历史快照**：362 个包仅记录当前值，无法判断增量。
3. **体积差异未归因**：16,104,880 B vs 14,135,296 B。
4. **真实桌面证据空白**：DPI、IME、主题、CUPS、Wayland 分数缩放全部 `NOT_RUN`（§7）。
5. **X1/X2/X3 例外未签字**（ST0 §6）：在签字前，§3–§9 的事实不得被当作「Linux 支持」的证据引用。
