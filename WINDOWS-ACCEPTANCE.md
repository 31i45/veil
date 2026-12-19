# Veil Windows 安装 / 便携 / 真机验收包

> 基线：R19 集成树（patch SHA-256 `822141db59f6cec11af86e7e0766036ed6c1e3a41c8bc42c8fc0fb6109e751fd`，应用后 `git write-tree` = `18f9bdefb9aa24b0c2e4819e048a986f271c0702`；父提交 `7ca5f82`，版本 `3.1.5`）。
> 本文只写可复核事实：**A** = 本机命令已验证；**B** = 源码/脚本静态可证，未在 Windows 编译运行；**D** = 需 Windows 真机/ISCC/签名环境，一律 `NOT_RUN`。
> 禁止把 `NOT_RUN` 写成 PASS；没有截图、日志或哈希的条目不算通过。

## 0. 一句话结论

安装器、便携打包与平台 seam 已按 Windows 优先整理完毕，可交给 Windows 构建机出包；但本沙箱是 Linux，**未产出 veil.exe / veil-setup-*.exe，未运行任何 Windows 行为**。真机 11 项全部 `NOT_RUN`，签名与 SmartScreen 仍为发布阻塞。

| 交付物 | 状态 | 证据 |
|---|---|---|
| 安装器脚本重写（双模式、关联、升级/卸载、版本资源、图标、x64、关闭运行实例） | **B** | [installer/veil.iss](installer/veil.iss)；[契约检查](docs/qa/evidence/windows-acceptance-2026-12-19/05-installer-contract.txt) 27/27 |
| 便携 zip 打包脚本 | **A**（Linux 演练全流程） | [tools/portable.ps1](tools/portable.ps1)；[演练记录](docs/qa/evidence/windows-acceptance-2026-12-19/03-portable-rehearsal.txt) |
| 便携模式（配置/会话/快照/日志随 exe 目录） | **A**（Linux 单测）/ **D**（Windows） | [lib.rs](crates/veil/src/lib.rs#L284-L301)；[测试](crates/veil/src/lib.rs#L1282) |
| 文件关联 / 单实例 / DPI / IME / GDI 打印 / 原生 PDF / Mica | **B** | [平台 seam 审计](docs/qa/evidence/windows-acceptance-2026-12-19/04-platform-seam.txt) |
| 云端 Windows 构建 exe + installer | **NOT_RUN** | 无 clang-cl / rc.exe / ISCC；[构建尝试](docs/qa/evidence/windows-acceptance-2026-12-19/02-windows-build-attempt.txt) |
| 真机 11 项 | **NOT_RUN** | 本文第 3 节逐项步骤与预期 |
| 代码签名 / SmartScreen | **NOT_RUN** | 本轮不签名、不创建 release |

## 1. 交付物与 Windows 侧出包命令

在 Windows 11 x64 构建机仓库根目录执行（PowerShell 7；安装器要求 Inno Setup 6.3+）：

```powershell
# 1) 构建、门禁、bundle（未签名 beta；正式发布必须提供证书）
pwsh -NoProfile -File tools/release.ps1 -AllowUnsignedBeta

# 2) 安装器（ISCC 路径按机器调整；无证书时输出 ...-UNSIGNED-BETA.exe）
pwsh -NoProfile -File tools/installer.ps1 -AllowUnsignedBeta

# 3) 便携 zip（读取 release-bundle\veil-v3.1.5）
pwsh -NoProfile -File tools/portable.ps1
```

产物：

- `release-bundle\veil-v3.1.5\veil.exe` + `.sha256` + `release-record.json`
- `release-bundle\veil-setup-3.1.5-UNSIGNED-BETA.exe` + `.sha256`
- `release-bundle\veil-portable-3.1.5.zip` + `.sha256` + `veil-portable-3.1.5.json`

便携 zip 内含 `veil.portable` 标记；程序启动时若发现该标记且未显式设置 `VEIL_HOME`，配置、会话、版本历史、快照与崩溃日志都写到解压目录，不写 `%APPDATA%\Veil`。删除标记即回到常规行为。

## 2. 安装模式矩阵

| 模式 | 触发方式 | 安装目录 | `.md` 关联 | 卸载 |
|---|---|---|---|---|
| 当前用户（默认） | 直接运行；或 `/CURRENTUSER` | `%LOCALAPPDATA%\Programs\Veil` | 安装时调用 `veil.exe /register /quiet` 写 HKCU，只填空位 | 卸载器调用 `/unregister /quiet`，只删本程序写入且未被改写的值 |
| 所有用户（机器级） | 安装向导选择；或 `/ALLUSERS` | `%ProgramFiles%\Veil` | 安装器写 HKLM：ProgID、DefaultIcon、`shell\open\command`、`.md\OpenWithProgids`、`Applications\veil.exe` | Inno 按 `uninsdeletekey` / `uninsdeletevalue` 删除 HKLM 项 |
| 便携 | 解压 zip，直接运行 `veil.exe` | 任意可写目录 | 不自动注册；需要时手动 `veil.exe /register` | 关闭程序后删除整个目录；已注册则先 `/unregister` |
| 覆盖升级 | 直接运行新版本安装包 | 沿用上次目录（`UsePreviousAppDir=yes`） | 保留原有关联；勾选任务时补空缺 | 同模式卸载；用户数据保留 |

共同约束：

- 同一 `AppId`（Inno 写法 `{{00420A86-79F1-4485-ABB5-40BB8C2868E9}`）保证升级与卸载识别稳定，发布后不得更改。
- 安装器不写 `UserChoice`、不写 `.md` 默认值，不抢默认应用；默认应用只能由用户在系统设置里选择。
- x64 专用：`ArchitecturesAllowed=x64compatible`，机器级安装使用 64 位注册表视图。
- 覆盖升级时 `CloseApplications=yes` 会先关闭正在运行的 `veil.exe`；`RestartApplications=no` 不会背着用户重启。
- 静默安装示例：

```powershell
.\veil-setup-3.1.5-UNSIGNED-BETA.exe /VERYSILENT /CURRENTUSER /TASKS="associate,desktopicon"
.\veil-setup-3.1.5-UNSIGNED-BETA.exe /VERYSILENT /ALLUSERS /TASKS="associate"
```

## 3. 真机验收（逐项）

准备：一台 Windows 11 x64（Mica 需 22H2+）、一台可切换 100/125/150/200% 的显示器、第二块不同缩放显示器、微软拼音、Microsoft Print to PDF；准备一份含中英文、表格、图片、公式、脚注、长文档的 `.md` 语料。每项先记录时间、系统版本、缩放、输入法、产物 SHA-256。

### W1 启动

- 前置：干净用户配置（先备份并移走 `%APPDATA%\Veil`）。
- 步骤：
  1. 核对产物：`Get-FileHash .\veil.exe -Algorithm SHA256` 与 sidecar 一致。
  2. 开始菜单启动 Veil，记录进程启动到窗口出现的时间。
  3. 观察是否出现控制台窗口、白屏、闪烁、未响应；确认首屏是「欢迎使用 Veil」示例页。
  4. 查看 `%APPDATA%\Veil\config.toml` 是否在退出后生成（或 `VEIL_HOME` 指定目录）。
- 预期：单进程、无控制台、窗口 ≤1 秒出现（1 秒是发布合同的窗口预算）；标题为 `veil`；示例页可输入；UI 语言跟随系统；不自动联网。
- 证据：`Get-Process veil`、计时截图/录屏、`config.toml` 路径与内容、SHA-256。
- 判定：`PASS / FAIL / NOT_RUN`。

### W2 SmartScreen 与 MotW

- 前置：把 setup 或便携 zip 放到一台 HTTP 服务器，用 Edge 从另一台机器下载；**不能**用本地复制文件冒充下载（本地文件没有 Mark-of-the-Web）。
- 步骤：
  1. `Get-Item .\veil-setup-*.exe -Stream Zone.Identifier` 确认存在 MotW。
  2. 双击运行，记录 SmartScreen 文案（「Windows 已保护你的电脑」/「未知发布者」/直接运行）。
  3. 右键属性 → 勾选「解除锁定」后再运行，记录差异。
  4. `Get-AuthenticodeSignature .\veil-setup-*.exe | Format-List` 记录签名状态与发布者。
- 预期：本轮 `UNSIGNED-BETA` 必须出现未知发布者/警告，**不得**记录为已信任；签名版应显示证书发布者名称，时间戳有效。SmartScreen 信誉需要真实下载量与时间，不能由本机构造。
- 证据：SmartScreen 截图、`Zone.Identifier`、签名输出、下载 URL 与时间。
- 判定：未签名版本出现警告 = 符合预期；「没有警告」才是异常。

### W3 Mica / DWM

- 前置：Windows 11 22H2+，Settings → Personalization → Colors 可切换浅色/深色。
- 步骤：
  1. 浅色主题启动，整窗截图；切深色，重启 Veil，再截图。
  2. 观察标题栏明暗是否跟随；窗口边缘、标题栏与内容区是否有黑块、白闪、发虚。
  3. 可选只读检查 DWM 背景类型（PowerShell + C# P/Invoke `DwmGetWindowAttribute`，属性 38）：记录返回值 2（`DWMSBT_MAINWINDOW`）或失败码。
  4. 在 Win10 或关闭「透明效果」的环境重复一次，确认失败时退化为纯色而不是黑块。
- 预期：明暗主题标题栏正确；Mica 在支持的 Win11 上生效；内容区仍是不透明纸张，材质只影响窗口背景/标题栏；不支持时静默退纯色，不崩溃、不报错弹窗。
- 证据：浅色/深色整窗截图、DWM 返回值、系统版本与「透明效果」开关状态。
- 判定：`PASS / FAIL / NOT_RUN`；「看不出材质」不能直接判 PASS，必须结合 DWM 返回值或系统版本说明。

### W4 四档 DPI（100 / 125 / 150 / 200%）

- 前置：单显示器；每档切换后注销并重新登录（或重启 Veil），确保进程以新 DPI 启动。
- 步骤（每一档重复）：
  1. Settings → Display → Scale 设为 100/125/150/200%。
  2. 运行现有取证脚本：
     ```powershell
     pwsh -NoProfile -File tools/verify/assisted/dpi.ps1 -Dpi 100 -Capture -OutDir evidence\dpi-100
     pwsh -NoProfile -File tools/verify/assisted/dpi.ps1 -Dpi 125 -Capture -OutDir evidence\dpi-125
     pwsh -NoProfile -File tools/verify/assisted/dpi.ps1 -Dpi 150 -Capture -OutDir evidence\dpi-150
     pwsh -NoProfile -File tools/verify/assisted/dpi.ps1 -Dpi 200 -Capture -OutDir evidence\dpi-200
     ```
  3. 每档打开同一份语料，检查：标题/正文/代码块/表格/图片/公式不裁切；状态栏不压任务栏；光标落点与鼠标点击一致（点按、拖选、双击选词）；菜单/查找栏/模态不越界。
  4. 记录 `GetDpiForWindow` 实测值。
- 预期：四档窗口 DPI 依次为 96 / 120 / 144 / 192；界面清晰不模糊；布局与命中按 `dpi × zoom` 线性缩放；切档后不残留旧尺寸缓存。
- 证据：每档整窗 PNG + `dpi.jsonl`（脚本自动追加）+ 光标落点录屏/截图。
- 判定：请求档位与实测不一致时脚本会写 `NOT_RUN` 并退出 2；不得拿其他档位截图冒充。

### W5 多屏与混合 DPI

- 前置：两台显示器，缩放不同（如 100% + 150%），扩展模式。
- 步骤：
  1. 在 100% 屏启动，拖到 150% 屏，再拖回；记录 `GetDpiForWindow` 变化。
  2. 在两屏分别最大化/还原；打开菜单、查找栏、右键菜单、模态。
  3. 在 150% 屏输入中文，观察 IME 候选窗位置（与 W7 联测）。
- 预期：跨屏时窗口按新屏 DPI 重排，文字与控件不模糊、不裁切；菜单不跑到另一屏；光标与点击位置一致；IME 候选窗仍贴光标。
- 证据：两屏截图、DPI 值、录屏。
- 判定：`PASS / FAIL / NOT_RUN`。

### W6 触控 / 触笔

- 前置：带触控屏或触笔的 Windows 11 设备。
- 步骤：
  1. 单指/笔尖点击正文，观察是否落光标。
  2. 拖动选择一段文字；双指滚动；尝试长按。
  3. 在表格、代码块、图片上重复。
- 预期（诚实口径）：当前事件循环只处理鼠标/滚轮/键盘/IME，**没有 `WindowEvent::Touch` 分支**（全库仅在测试中出现 `TouchPhase`）。因此触控可能只在系统合成鼠标事件时部分可用，也可能完全无响应；必须记录实际现象。
- 证据：录屏 + 设备型号 + 系统版本。
- 判定：若点击不能落光标或不能选择，记 `FAIL（未实现触控事件）`，不得写 PASS；该结论进入已知限制，不在本轮用补丁掩盖。

### W7 IME（微软拼音）

- 前置：微软拼音；准备中文、标点、表格、代码块。
- 步骤（沿用 `docs/qa/evidence/assisted-2026-11-27/ime-result.md` 六步）：
  1. 正文输入 `zhongwen`，观察组合下划线与候选窗是否贴光标。
  2. 空格上屏，确认只提交一次、不丢字、不重复。
  3. 输入中标点、退格、Esc 取消组合。
  4. 在表格单元格内输入中文并上屏。
  5. 点击别处失焦，再点回，继续输入。
  6. 切换英文键盘布局再切回，重复一次。
- 预期：候选窗与组合窗锚点都在光标区域左上角（Imm32 纠正），不低一行、不偏到上一行；preedit 自绘正常；提交文本与屏幕一致；Esc 不留下半截组合；表格与失焦重聚焦不丢字。
- 证据：录屏、上屏文本文件、保存后的字节 SHA-256、输入法版本。
- 判定：`PASS / FAIL / NOT_RUN`。

### W8 打印与 PDF

- 前置：Microsoft Print to PDF 可用；可选实体打印机。
- 步骤 A（原生导出）：
  1. 打开含中英文、表格、图片、公式、脚注、书签的长文档。
  2. 文件 → 导出 → PDF，保存。
  3. 在 Edge/Acrobat 打开：选中并搜索中文；检查书签、页码、图片、公式、脚注、A4 纸张。
- 步骤 B（GDI 打印到 PDF）：
  1. 文件 → 打印，选择 Microsoft Print to PDF，打印全部页。
  2. 保存输出 PDF，与步骤 A 对比分页与页边距。
  3. 记录状态栏是否出现「版面不可用，已降级」等提示。
  4. 取消一次打印，确认不产生文件、不崩溃。
- 预期：原生 PDF 是矢量文本（可搜索/可复制、带 ToUnicode 与书签）；GDI 打印与 PDF 共用同一 `pdf_layout` 分页；中文字体不缺字、不糊；取消不写半成品；失败给可操作错误而不是位图替代。
- 证据：两份 PDF、页数、搜索/选中截图、打印对话框截图、状态栏提示。
- 判定：`PASS / FAIL / NOT_RUN`。

### W9 文件关联

- 前置：先让 `.md` 默认关联到另一个程序（如记事本），用于证明不抢默认。
- 步骤（当前用户模式）：
  1. 安装时勾选「Associate .md files with Veil」。
  2. 导出并核对注册表：
     ```powershell
     reg query HKCU\Software\Classes\Veil.Markdown /s
     reg query HKCU\Software\Classes\.md\OpenWithProgids
     reg query HKCU\Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.md\UserChoice
     ```
  3. 双击 `.md`：记录实际打开的程序；右键「打开方式」确认 Veil 在列表中。
  4. 在 Veil 中执行 `veil.exe /unregister`，再核对注册表与默认程序。
- 步骤（机器级模式）：
  1. 用 `/ALLUSERS` 安装并勾选关联。
  2. 核对 `HKLM\Software\Classes\Veil.Markdown`、`HKLM\Software\Classes\.md\OpenWithProgids`、`HKLM\Software\Classes\Applications\veil.exe`。
  3. 卸载后确认这些键被删除，其他程序关联与 `UserChoice` 不变。
- 预期：只登记候选（`OpenWithProgids`）与 ProgID；不写 `UserChoice`、不改 `.md` 默认值；原默认程序不被抢；`/unregister` 只删本程序写入且未被改写的值；卸载不残留 HKLM 关联。
- 证据：安装前/后/卸载后三次 `reg export`，双击与「打开方式」截图。
- 判定：`PASS / FAIL / NOT_RUN`。

### W10 单实例

- 前置：同一登录会话。
- 步骤：
  1. 启动 Veil，再执行 `Start-Process .\veil.exe -ArgumentList 'D:\docs\b.md'`。
  2. 记录进程数、窗口数、第二个进程是否快速退出。
  3. 在远程桌面开第二个会话，重复启动，确认两个会话各有自己的实例（按会话隔离是设计）。
  4. 可选：用 Process Explorer/handle 查看命名互斥 `Local\Veil.SingleInstance.<session>` 与管道。
- 预期：同一会话只保留一个主进程；第二次启动把请求经命名管道发给主实例并新开窗口，不丢文档、不弹错误；跨会话互不干扰；命名管道拒绝远程客户端。
- 证据：`Get-Process veil`、窗口标题列表、录屏、互斥/管道截图。
- 判定：`PASS / FAIL / NOT_RUN`。

### W11 安装 / 卸载 / 升级

- 前置：准备 v3.1.5 旧安装包与新构建包；备份 `%APPDATA%\Veil`。
- 步骤 A（当前用户干净安装）：
  1. 安装，核对目录、开始菜单/桌面快捷方式、控制面板「应用」条目版本与卸载图标。
  2. 卸载，核对程序文件/快捷方式/ARP 条目/HKCU 关联删除，`%APPDATA%\Veil` 保留。
- 步骤 B（机器级干净安装）：`/ALLUSERS` 重复 A，核对 `%ProgramFiles%\Veil`、HKLM 卸载项与 HKLM 关联。
- 步骤 C（覆盖升级）：
  1. 先装 v3.1.5，修改配置并保存一个文档，保持 Veil 运行。
  2. 直接运行新安装包，观察是否提示关闭 Veil；完成后核对版本、配置、最近文件、关联、快捷方式未重复。
- 步骤 D（回滚）：
  1. 卸载新版本，重新安装 v3.1.5。
  2. 核对用户数据仍在、关联可用、能正常打开文档。
- 预期：安装/卸载无残留、无重复 ARP 项；升级沿用目录、关闭运行实例、保留用户数据与关联；卸载默认不删用户数据；失败时可用旧安装包回滚。
- 证据：`%TEMP%\Setup Log*.txt`、安装/卸载截图、`reg export`、目录树、版本信息。
- 判定：`PASS / FAIL / NOT_RUN`。

## 4. 回滚方案

| 场景 | 回滚动作 | 数据影响 |
|---|---|---|
| 新安装器安装失败/异常 | 运行卸载器；仍失败则手动删除安装目录与对应卸载项（当前用户：HKCU；机器级：HKLM） | `%APPDATA%\Veil` 不动 |
| 升级后异常 | 卸载新版本，重装 v3.1.5；用户数据与文档不动 | 配置/会话/历史保留 |
| 关联异常 | `veil.exe /unregister`；机器级安装则卸载重装或手动删除 HKLM 的 `Veil.Markdown`、`.md\OpenWithProgids\Veil.Markdown`、`Applications\veil.exe` | 不改默认应用 |
| 便携版异常 | 关闭程序，删除解压目录；若曾 `/register`，先 `/unregister` | 数据在解压目录，随目录删除 |
| SmartScreen/签名问题 | 换回上一版已签名产物；无签名版本只作内测，不对外分发 | 无 |

## 5. 未验证项与阻塞

1. **Windows 构建与安装器编译**：本沙箱 Linux，缺 `clang-cl`、`lld-link`、`llvm-ar`、`rc.exe`、Inno Setup `ISCC` 与 Wine；`cargo xwin check --target x86_64-pc-windows-msvc` 在 `rquickjs-sys` 处失败。未产出 exe/安装器，未运行任何 Windows 行为。命令与日志见 [02-windows-build-attempt.txt](docs/qa/evidence/windows-acceptance-2026-12-19/02-windows-build-attempt.txt)。
2. **签名与 SmartScreen**：本轮不签名、不创建 release/tag、不 push；`UNSIGNED-BETA` 不可作为对外发布资产。证书与 SmartScreen 信誉仍需外部条件。
3. **真机项 W1–W11**：全部 `NOT_RUN`；尤其四档 DPI、多屏混合 DPI、Mica、IME、GDI 打印、文件关联、单实例、安装/卸载/升级必须由真机执行。
4. **触控**：代码未处理 `WindowEvent::Touch`，本轮不猜实现；真机若不可用记 FAIL 并进入已知限制。
5. **未改 CI**：`.github/workflows/**` 未触碰；发布流水线仍由发布任务负责。

## 6. 证据索引

目录：[`docs/qa/evidence/windows-acceptance-2026-12-19/`](docs/qa/evidence/windows-acceptance-2026-12-19/)

| 文件 | 内容 |
|---|---|
| `00-environment.txt` | 宿主、工具链、缺失工具清单 |
| `01-baseline.txt` | patch SHA-256、apply、write-tree 校验 |
| `02-windows-build-attempt.txt` | xwin 失败原因、ISCC/Wine 缺失 |
| `03-portable-rehearsal.txt` | 便携脚本语法、真实 v3.1.5 exe 演练、zip 条目与哈希 |
| `04-platform-seam.txt` | 关联/单实例/DPI/IME/打印/Mica 代码事实与行号 |
| `05-installer-contract.txt` | 安装器 27 项静态契约检查 |
| `06-linux-tests.txt` | 便携模式单测与 `cargo fmt --check` 结果 |

复现基线：

```bash
sha256sum veil-p1-integrated-r19.patch
git apply --check veil-p1-integrated-r19.patch
git apply --index veil-p1-integrated-r19.patch
git write-tree   # 18f9bdefb9aa24b0c2e4819e048a986f271c0702
```

复现静态契约：`python3` 读取 `installer/veil.iss`、`tools/portable.ps1`、`crates/veil/src/lib.rs`，检查双模式、HKLM 门控、`/register`/`/unregister`、无 `UserChoice`、无 `.md` 默认值、便携标记与哈希校验（输出见证据 05）。
