AC-1 ST8 · 红队 checklist（02）
================================
复核人：独立红队上下文（未参与 AC-1 实现，只读复核，拥有否决权）
范围：`git diff 1c616a8..26a340c`（39 files, +5139/−186）、RC 字节、发布/冒烟/签名脚本
复核日期：2026-12-19
工作树：`git status --porcelain` 为空（只读；未改任何文件）

## 0. 裁决
**否决**（可快速闭环）。阻断项 2 条：
- F-01 启动路径指针默认 `(0,0)` 被当作「在 chrome 命中带」，静止时 chrome 不会自动退场，S-1 在启动路径不成立；门禁用例先 `set_pointer` 形成证据盲区。
- F-02 章程 S-3 仍写 `{28,40,55}%`，与契约 v4.1 / 实现 / 断言 `{28,40,48}%` 相反（§C5 第 4 条）。

## 1. 发现表（本机复核已逐条验证）

| 编号 | 级别 | 事实 | 证据 | 影响 |
|---|---|---|---|---|
| F-01 | **阻断** | 指针初值 `(0,0)`；`chrome_pointer_in_band()` 判 `y < MENU_H*scale` 恒真；`Reveal::update` 在带内每 tick 刷 `last_input` 且 `target=true`；无 `CursorEntered` 兜底，`mouse` 仅由 `CursorMoved` 写入 ⇒ 启动后不动鼠标则 chrome 常驻 | `crates/veil-ui/src/app/mod.rs:392`（`PhysicalPosition::new(0.0,0.0)`）、`app/frame.rs:694-702`、`chrome/mod.rs:161-190`（update）、`chrome/mod.rs:108-120`（Default target=true）；探针 `probe_pixel_baseline.rs:487,496` 均先 `set_pointer` | S-1「静止 2 s 可点击控件 ≤2」在真实启动路径不成立；纯键盘用户菜单命中区常驻 |
| F-02 | 高 | 章程 S-3 档位 `{28,40,55}%`；契约 v4.1 / tokens / 测试为 `{28,40,48}%`，且测试断言 55 不属闭集 | `docs/01-define-design.md:244`；`docs/design/visual-contract.md:456`；`crates/veil-ui/src/tokens.rs:80-85` | 验收标准与实现相反，S-3 不能作为验收依据 |
| F-03 | 高 | 发布记录 `status=failed`、`artifact_class=pending`、`smoke=failed`、`archive/checksum=skipped`、`signing=pending`；`tests/clippy` 被 `-SkipTest/-SkipClippy` 跳过 | `target/release/release-record.json`（本轮 01 已摘录） | 无「已过闸字节」可切 RC/签名 |
| F-04 | 中 | 本机 `veil-ui --lib` 1564 passed / 1 failed（`shell::…second_window_failure_*`，左值 `"0# 原始文档…"`）；`release.ps1` Step 3 因此必失败 | 红队亲跑 `cargo test -p veil-ui --lib`；`docs/qa/evidence/ac1-st7/03-gates.txt` | 已如实登记，但发布脚本在本机不可闭合 |
| F-05 | 中 | 需求登记状态失真：R-07/R-08 = `已规格·未实现`；R-24/R-25 = `已登记`；R-24 阈值写 ≤120 ms，实现/契约/测试计划为 500 ms | `docs/pipeline/requirements-register.md:53-54,95-96`；`chrome/mod.rs` `ESC_RECALL_WINDOW` | 5 个包仅 R-09 可追溯「已实现」，ST9 追溯会断 |
| F-06 | 中 | 无回滚包、无上一版本产物：`release-bundle/` 不存在，`target/release` 无 `.sha256` | `ls release-bundle/`、`find target -name veil.exe` | ST8「回滚包可用」不成立 |
| F-07 | 低 | `paint/mod.rs` 注释仍写 `{28,40,55}%`（同文件 `:32-33` 已是 48） | `crates/veil-ui/src/paint/mod.rs:761` | 误导维护，重演 K4 |
| F-08 | 低 | 周期文档 §1 仍记 `FOCUS_DIM_ALPHA = alpha::SCRIM`（常量已删）；EP-3 阈值写 ≤120 ms | `docs/pipeline/ac-1-aesthetic-cycle.md:50,154` | 文档指针失效/阈值失真 |
| F-09 | 低 | `pub mod qa` 编进 rlib（非 `cfg(test)`）；但发布 exe 中 `QaChromeState/hit_regions` 出现 0 次 | `crates/veil-ui/src/lib.rs:42-44`；`grep -a -c` 实测 0 | 未泄漏到产品路径；仅体积/攻击面噪声 |
| F-10 | 低 | 既有环境变量可改产品行为：`VEIL_SOURCE_PLAIN=1`、`VEIL_UI_LANG`、`VEIL_HOME` | `theme/config.rs:373-384,512`；`crates/veil/src/lib.rs:63`；`git log -S` 指向非 AC-1 提交 | 非本周期引入；需在 ST9 文档标注 |
| F-11 | 信息 | AC-1 区间 Cargo.lock/Cargo.toml 零变化；SBOM/签名如实 NOT_RUN | `git diff --stat 1c616a8..26a340c -- Cargo.lock Cargo.toml crates/*/Cargo.toml` 空 | 支持 S-5 零新依赖；供应链无静默绕过 |

## 2. 复核通过的部分（有证据）
- **隐私/零后台网络**：远程图片默认 `false`（`theme/config.rs:315`），绘制层与发起点双重 gating；WinHTTP 仅在请求线程内 `WinHttpOpen`，启动路径无网络；「检查更新」只 `open_url`；中英隐私文案声明无遥测/无后台更新；写盘边界限 `%APPDATA%\Veil` / `VEIL_HOME`；`remove_dir_all` 仅临时目录；凭证扫描为空。
- **fail-closed**：冒烟失败在归档前 `Write-Fail`；签名缺失即中止（除显式 unsigned-beta，且 `release_ready=false`）；SBOM 自检 throw；签名后三处哈希复校。
- **无 AC-1 新增特例/调试残留**：`VEIL_DBG` 全仓 0 命中；`unimplemented!` 仅在真机探针；AC-1 区间未新增 env 开关。

## 3. NOT_RUN（如实）
1. 启动冒烟（环境注入按键，`stage=close-timeout`）——本轮未重跑，沿用 ST7 证据。
2. 真机 150% DPI / Mica / 字体回退截图。
3. S-6 五名非作者走查。
4. 代码签名 / SmartScreen / RFC3161 时间戳。
5. SBOM 生成与落盘。
6. 回滚包 / 上一版本产物。
7. pre-AC-1 二进制复现（只读约束未 checkout）。
8. 全量 `cargo test --workspace`（红队只跑了 lib/probe/docs_policy/clippy；全量沿用 ST7）。

## 4. 对 ST9 的条件（若 F-01/F-02 闭环）
1. F-01 修复必须有**不调用 `set_pointer`** 的启动态断言：新 App + `tick(+1s)` ⇒ `resting_affordances()==0`。
2. 文档同步：章程 S-3=48、登记表状态与 500 ms 阈值、周期文档 §1/§4、`paint` 注释。
3. 发布链：在测试+冒烟可过环境重跑 `release.ps1` 全门禁，`status=passed` 且 `sha256` 与 exe 逐字节一致；此前不得 tag。
4. 留存回滚包与 SBOM；无证书则显式 unsigned-beta，不切正式发布。
5. 环境红（shell '0' 注入、冒烟阻塞）可书面接受，前提真机冒烟与 S-6 在 ST9 前补齐。
