# Veil 发布计划（P1 发布链 · 本地验证轮）

> 性质：**只做本地验证**。本文件不声称任何 CI 实跑结果；没有跑过的项一律写 `NOT_RUN`。
> 本仓库仍是 **UNSIGNED** 状态，签名、SmartScreen 复评、跨机信任、外部审计均未完成。

## 0. 身份与复现

| 项 | 值 |
|---|---|
| 基线树 | `veil-p1-integrated-r19.patch` |
| 基线 SHA256 | `822141db59f6cec11af86e7e0766036ed6c1e3a41c8bc42c8fc0fb6109e751fd`（实算一致） |
| base commit | `7ca5f824dc7f62829a9e8332b724ba79eb3f0a91` |
| 应用后 write-tree | `18f9bdefb9aa24b0c2e4819e048a986f271c0702`（实算一致） |
| 本轮产物 | `veil-p1-release-r20.patch`（相对 write-tree 的增量） |

复现：

```bash
git checkout -b p1/release-r20 7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
git apply --index /trae/shared/.../veil-p1-integrated-r19.patch
git write-tree                       # 必须 = 18f9bdefb9aa24b0c2e4819e048a986f271c0702
git apply --index veil-p1-release-r20.patch
```

## 1. 本轮范围

改：`.github/workflows/release.yml`（重写为多作业发布链）、`tools/verify/release_manifest.py`（新增）、
`tools/verify/repro_build.ps1`（新增）、`packaging/windows/make-portable.ps1`（新增）、本文件。

**未改**：`installer/veil.iss`、`tools/installer.ps1`、`tools/release.ps1`、`tools/sign_artifact.ps1`、
`tools/signing.ps1`、`tools/sbom.ps1`、`tools/package-linux.sh`、任何产品视觉/功能代码。

## 2. 发布链结构（8 个 job）

| job | runner | 作用 | 失败即阻断 |
|---|---|---|---|
| `preflight` | ubuntu-24.04 | 版本对齐（tag == Cargo.toml）、PyYAML 6.0.3、逃逸守卫、**release_parity + signing contract 自检**、交互 runner 就绪探测 | 是 |
| `windows-build` | windows-2022 | fmt → test → clippy×2 → 探针(pr) → 许可/deny → **二次构建可复现** → PE 契约 → 体积 → 签名 → SBOM → 安装包 → 便携 zip → 分阶段上传 | 是 |
| `linux-packages` | ubuntu-24.04 | 测试基线（`packaging/linux/expected-failures.txt`）→ deb/rpm → 元数据与安装/卸载冒烟 → SBOM | 是 |
| `interactive-smoke` | `[self-hosted, windows, veil-interactive]` | tier-0 严格冒烟（`-Mode release`）+ 四项性能预算（`-Tier interactive`）+ 全量探针 | 是 |
| `tier0-gate` | ubuntu-24.04 | 交互 runner 未就绪时**显式失败**并打印 `RELEASE SMOKE NOT RUN` | 是 |
| `release-manifest` | ubuntu-24.04 | 对下载到的真实字节重算哈希 → `SHA256SUMS` + `artifact-manifest.json` | 是 |
| `enforce-signed` | ubuntu-24.04 | 非 signed 模式以失败收尾（`Refusing to finish green without a signed release.`） | 是 |
| `publish` | ubuntu-24.04 | 仅 tag + `dry_run=false` + signed + 仓库开关 + 冒烟通过时，用 gh CLI 上传资产 | 默认不可达 |

`publish` 永不执行 `git push` / `git tag`；顶层 `permissions: contents: read`，写权限只在 `publish` 内授予。

## 3. 8 条 release 缺口逐条证据

判定口径：`python3 tools/verify/release_parity.py`（不以文档承诺为证据）。

| # | 缺口 | 关闭方式 | 证据 |
|---|---|---|---|
| 1 | rustfmt 组件未装 | `windows-build` → `rustup toolchain install 1.99.1 --profile minimal --component rustfmt,clippy` | `[PASS] release 安装 rustfmt 组件 — 检测到组件=['clippy', 'rustfmt']` |
| 2 | 无 `cargo fmt --check` | 同上 job `格式门禁（cargo fmt --check）` | `[PASS] release 执行 cargo fmt --check` |
| 3 | clippy 无 `--all-features` | 两个 clippy 步骤（默认面 + all-features 面，均 `-D warnings`） | `[PASS] release clippy 带 --all-features`，行=`['cargo clippy --workspace --all-targets --locked …','cargo clippy --workspace --all-features --all-targets --locked …']` |
| 4 | 无逃逸变量守卫 | preflight / windows / linux / interactive 四层各执行 `python tools/verify/env_guard.py --ci` | `[PASS] release 执行逃逸变量守卫` |
| 5 | 无 ignored 探针门禁 | `windows-build`：`probe_gate.py --tier pr`；`interactive-smoke`：`--tier interactive` | `[PASS] release 执行 ignored 探针门禁` |
| 6 | 无四项性能预算 | `interactive-smoke`：`perf_gate.ps1 -Tier interactive -SkipBuild` | `[PASS] release 执行四项性能预算` |
| 7 | 冒烟绑托管 runner | `interactive-smoke` 的 `runs-on: [self-hosted, windows, veil-interactive]`；未就绪时 `tier0-gate` 非零退出 | `[PASS] RELEASE SMOKE 要求交互 runner（job=interactive-smoke） — runs-on=['self-hosted', 'windows', 'veil-interactive']` |
| 8 | 残留 `pass-degraded` | 全文件无该字符串；降级态只认 `not-run-non-interactive` | `[PASS] release 冒烟降级态不得判通过（not-run-non-interactive） — 状态名存在、映射 NOT_RUN、exit 白名单成立、$status 锁定、无 pass-degraded 残留` |

汇总实测：

```
RELEASE-PARITY VERDICT=PASS checks=21 failed=0 ci_defects=0 release_gaps=0
python3 tools/verify/release_signing_contract.py   → 60 passed, 0 failed
python3 tools/verify/env_guard.py --ci             → ENV-GUARD VERDICT=PASS
python3 tools/verify/qa_gates_selftest.py --relaxed → 44/44 passed=42 failed=0 not_run=2
bash -n（ubuntu job 的全部 bash run 块）           → ok=21 bad=0
```

`--relaxed` 的 2 项 `NOT_RUN`：`cargo --ignored --list`（本机无 cargo/链接器）、`PowerShell 语法解析`
（本机无 pwsh）。**不计为通过**。

## 4. Windows 可复现构建

实现（`windows-build`）：

1. `CARGO_TARGET_DIR=target` 固定主 target 目录；不使用任何构建缓存 action，构建前 `cargo clean -p`。
2. `RUSTFLAGS` 在基础值 `-C target-feature=+crt-static` 上追加：
   `-C link-arg=/Brepro`（去掉 PE 时间戳）、`--remap-path-prefix=<workspace>=veil`、
   `--remap-path-prefix=<CARGO_HOME>\registry\src=registry-src`、`--remap-path-prefix=<CARGO_HOME>\git=registry-git`。
   路径含空格则直接失败（rustflags 会被错误切分）。
3. `VEIL_COMMIT_OVERRIDE=<short sha>` 固定构建身份（`crates/veil-ui/build.rs` 会把它编进二进制），
   工作树脏则失败。
4. 第一次构建 → `target/release/veil.exe`；`tools/verify/repro_build.ps1` 在 `target-repro/`
   做**第二次独立构建**，逐字节比较 SHA-256 与大小，并把 `rustc -Vv`、`RUSTFLAGS`、两侧哈希写入
   `target/repro/repro-build.json`（该文件随发布资产上传，并嵌入 `release-record.json`）。
5. 结果同时要求 `veil.exe` 字节里含本次提交号（防止复用旧产物）。

实测状态：**NOT_RUN**（本机为 Linux 沙箱，无 cargo/rustc/Windows）。本门禁在首次 Windows CI 运行前
不得声称"已可复现"；若两侧哈希不同，门禁会让整条发布链变红，而不是降级为告警。

## 5. 证书与密钥的用户输入点

仓库内**不存放**任何证书/私钥（`release_signing_contract.py` 会扫描 `.pfx/.p12/.pem/.key`，命中即失败）。

| 输入点 | 名称 | 谁提供 | 说明 |
|---|---|---|---|
| GitHub Secret | `VEIL_SIGNING_CERTIFICATE_BASE64` | 你（用户） | PFX 的 Base64；仅在 `windows-build` 内落盘到 `RUNNER_TEMP`，用完 `if: always()` 删除 |
| GitHub Secret | `VEIL_SIGNING_CERTIFICATE_PASSWORD` | 你 | 只经环境变量传入；**从不**出现在命令行/日志（静态契约有断言） |
| GitHub Variable | `VEIL_SIGNING_TIMESTAMP_URL` | 你 | RFC3161 时间戳服务，默认 `http://timestamp.digicert.com` |
| GitHub Variable | `ALLOW_UNSIGNED_BETA` | 你（仅测试） | 打开后产出 `-UNSIGNED-BETA` 资产并以失败收尾 |
| GitHub Variable | `VEIL_INTERACTIVE_READY` | 你 | `true` 才允许 tier-0 冒烟 job 排队；否则 `tier0-gate` 失败 |
| GitHub Variable | `VEIL_RELEASE_PUBLISH_ENABLED` | 你 | `true` 才允许 `publish` job 存在 |
| 本地签名 | `tools/release.ps1 -CertificatePath/-CertificateThumbprint` | 你 | 口令走 `VEIL_SIGNING_CERTIFICATE_PASSWORD`，不走 argv |

缺失证书时的行为：构建前 `exit 1`（`Refusing to build a release that would be UNSIGNED.`）。
`ALLOW_UNSIGNED_BETA=true` 时照常构建、资产带 `UNSIGNED-BETA` 后缀、`release_ready=false`、结束时失败。

## 6. 发布步骤（SOP）

**阶段 A：本地（无需网络）**

```bash
python3 tools/verify/env_guard.py --ci
python3 tools/verify/release_parity.py                 # 期望 release_gaps=0
python3 tools/verify/release_signing_contract.py       # 期望 60/0
python3 tools/verify/qa_gates_selftest.py --strict      # 本机无 cargo/pwsh 时按严格口径 FAIL（环境限制，非产品缺陷）
```

**阶段 B：Windows 真机 / CI（需你提供环境）**

1. 注册自托管交互 runner，标签 `self-hosted`、`windows`、`veil-interactive`，设 `VEIL_INTERACTIVE_READY=true`。
2. 配 `VEIL_SIGNING_CERTIFICATE_BASE64` / `_PASSWORD`；OV/EV 证书建议走 HSM 或 SignPath，不要长期把 PFX 放 Secret。
3. 先以 `workflow_dispatch` + `dry_run=true` 跑一次：拿到 `SHA256SUMS`、`artifact-manifest.json`、
   `repro-build.json`、`release-record.json`、`veil-setup-*.exe`、`*-portable.zip`、deb/rpm。
4. 校验：`sha256sum -c SHA256SUMS`、安装器签名 `signtool verify /pa /all`、`Get-AuthenticodeSignature` 为 `Valid` 且时间戳已验证。
5. 真机项（SmartScreen 首次下载信誉、DPI/多屏/触控/IME、文件关联、打印）——**必须在你本机判定**。

**阶段 C：发布（本轮不执行）**

1. bump `Cargo.toml` workspace version + `packaging/linux/veil.spec` 的 `Version`（workflow 会断言两者一致）。
2. 打 tag `vX.Y.Z` 并推送（你执行；本 Agent 不 push、不打 tag、不建 release）。
3. tag 触发 `release.yml`：默认 `dry_run` 语义下**不发布**。
4. 需要真正发布时，才设 `VEIL_RELEASE_PUBLISH_ENABLED=true`，并在 tag 运行中把 `dry_run` 置 false。
5. 发布后核对：资产集合 == `SHA256SUMS` 行数 + 2（`SHA256SUMS` 与 manifest），`artifact-manifest.json` 的 sha256 与下载文件逐一相符。

## 7. NOT_RUN 清单（本轮未验证，不得当作通过）

| 项 | 原因 |
|---|---|
| `cargo fmt / test / clippy` 实跑 | 本机无 cargo/rustc |
| `cargo test -- --ignored --list`（探针源码事实源） | 同上 |
| PowerShell 官方 Parser 解析 `repro_build.ps1` / `make-portable.ps1` | 本机无 pwsh |
| 二次构建哈希一致（可复现实测） | 需 Windows MSVC + rc.exe + Windows SDK |
| Inno Setup 编译、setup/uninstaller 签名 | 需 Windows + 证书 |
| deb/rpm 实际产出与安装冒烟 | 需 Linux 打包机（`dpkg-deb`/`rpmbuild`） |
| Linux SBOM（依赖 ubuntu 镜像自带 pwsh） | 未在镜像上跑过；缺 pwsh 时该步会失败而非跳过 |
| GitHub Actions 实跑（任何 job） | 未 push；树内没有 run 链接 |
| 签名后的 SmartScreen 信誉、跨机信任 | 需真机 + 时间积累 |
| 外部安全审计 | 未开始 |

## 8. 风险与回滚

- **托管 ubuntu 镜像是否自带 pwsh**：`linux-packages` 的 SBOM 步显式 `command -v pwsh`，缺失即失败。首次运行若失败，
  处置是补装 PowerShell 或改用 CI 侧托管 SBOM（需新增独立包，不在本轮范围）。
- **`packaging/linux/veil.spec` 的 `Version` 是字面量**：workflow 已加断言（rpm 产出版本必须等于发布版本），
  bump 时两处必须同步。
- **自托管 runner 无限排队**：`tier0-gate` 与 `preflight` 的 `VEIL_INTERACTIVE_READY` 探测把"未就绪"变成快速失败；
  但 GitHub 没有"runner 在线"接口，在线性只能由冒烟 job 的真实结果证明。
- **回滚**：signed 资产一旦发布，删除 assets 并重新 tag（新版本号）比覆盖同一 tag 更安全；
  `SHA256SUMS` 与 `artifact-manifest.json` 是判定"发布出去的是哪批字节"的唯一依据。

## 9. 证据索引

| 文件 | 内容 |
|---|---|
| `evidence/p1-release/release-parity.txt` | `release_parity.py` 全量输出（21 项，gaps=0） |
| `evidence/p1-release/signing-contract.txt` | `release_signing_contract.py` 输出（60/0） |
| `evidence/p1-release/qa-selftest.txt` | `qa_gates_selftest.py --relaxed` 输出（44/44，42 PASS + 2 NOT_RUN） |
| `evidence/p1-release/release-yml-lint.txt` | YAML 解析、job/runner/step 表、action pin、`git push`/`git tag` 缺席、bash `-n` 21 块 |
| `evidence/p1-release/manifest-selftest.txt` | `release_manifest.py` 正/负用例（确定性、sidecar 不一致、同名冲突、空目录） |
| `evidence/p1-release/not-run.txt` | 本机环境探测（无 cargo/pwsh/Windows）与 NOT_RUN 依据 |
