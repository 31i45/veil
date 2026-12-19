# Veil 发布 SOP（v3.1.6 起）

> 本文只描述**当前真实存在**的发布链。历史 P1 发布验证记录已随 2026-12-20 目录收敛删除；
> 需要追溯时看 `CHANGELOG.md`、`docs/facts/status.md` 与 git 历史。

## 0. 发布形态

| 项 | 值 |
|---|---|
| 触发 | 推送 `v*` tag（发布）；`workflow_dispatch` 手动跑，默认 `dry_run=true` 不发布 |
| 执行环境 | GitHub 托管 `windows-latest`，单 job，超时 180 分钟 |
| 产物 | `veil.exe`、`veil.exe.sha256`、`veil-setup-<version>.exe`、`veil-setup-<version>.exe.sha256` |
| 签名 | 未配置证书 → `release-record.json` 记录 `artifact_class=unsigned`，发布说明明示 UNSIGNED；配置证书 → Authenticode + RFC3161，发布前验签 |
| 版本 | tag 名必须等于 `Cargo.toml` 的 `[workspace.package] version`，否则构建前失败 |

## 1. 发布前门禁（同一 job 内顺序执行）

1. 版本解析与 tag 对齐；
2. 固定工具链（`rust-toolchain.toml` 的 1.99.1，含 clippy/rustfmt）+ rust-cache；
3. `cargo clean -p` 四个 workspace crate（防止缓存复用旧产物）；
4. `cargo build --release --locked --bin veil`；
5. `cargo test --workspace --release --locked -- --test-threads=1`；
6. `cargo fmt --all -- --check`；
7. `cargo clippy --workspace --all-targets --locked -- -D warnings`；
8. `tools/third_party_notices.ps1 -Check`；
9. `cargo deny check`；
10. `tools/verify/pe_contract.ps1`（静态 CRT + 版本资源）；
11. 体积 14 MiB 上限 + 离线引擎标记（`QuickJS` / `linkedom` / `mermaid`）；
12. `tools/smoke_launch.ps1` tier-0 启动冒烟（托管 runner 无交互桌面时降级为存活/无 panic/正常退出）；
13. 可选签名（`tools/sign_artifact.ps1`）+ 可选验签；
14. SBOM（仅证据，不作为资产）；
15. `veil.exe.sha256`；
16. 组装 `release-bundle/veil-v<version>/` 与 `release-record.json`；
17. `tools/installer.ps1` 构建安装包，校验 `ProductVersion` 与三方 SHA-256 一致；
18. 从 `CHANGELOG.md` 抽取发布说明；
19. `softprops/action-gh-release` 发布四件资产；
20. 清理同一 tag 上不符合白名单的历史资产。

任何一步失败即 job 失败，不使用 `continue-on-error`。

## 2. 发布步骤

```powershell
# 1) 版本与 CHANGELOG 先落地
#    Cargo.toml workspace version = X.Y.Z；CHANGELOG.md 增 "## vX.Y.Z — YYYY-MM-DD"

# 2) 本地验证（必须全绿）
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked -- --test-threads=1

# 3) 推送 main，等 CI（gate / probes）绿
git push origin main

# 4) 打 tag 并推送（触发 Release）
git tag -a vX.Y.Z -m "Veil X.Y.Z"
git push origin vX.Y.Z
```

## 3. 发布后核验

1. Release 资产恰好四件，名称与版本一致；
2. 下载 `veil.exe` 与 `veil-setup-X.Y.Z.exe`，本地重算 SHA-256，与 sidecar 逐字节一致；
3. `(Get-Item .\veil.exe).VersionInfo.ProductVersion` 等于 `X.Y.Z`；
4. 回填 `docs/facts/status.md` 的发布资产表（字节数 + SHA-256）与 Actions run 号；
5. 未签名时，发布说明、README 与 `docs/facts/status.md` 必须一致写明 UNSIGNED。

## 4. 明确 NOT_RUN（不由发布链宣称）

| 项 | 原因 | 解除条件 |
|---|---|---|
| 生产可信签名 / SmartScreen 信誉 | 未购买/未申请证书，未配置 Secrets | 见 `docs/review/external-matters.md` 的证书维护计划 |
| 交互层严格冒烟（窗口可见、标题、1 秒预算） | 需要有人值守的交互桌面 | 在真机执行 `tools/smoke_launch.ps1 -Mode release` 并归档证据 |
| 四项性能预算（首帧 / 击键 p99 / RSS / 全量排版） | 需要固定规格机器 | 执行 `tools/verify/perf_gate.ps1 -Tier interactive` |
| 真实 MotW 下载与 SmartScreen | 需要从公网下载到干净 VM | 生产签名后进行 |
| Linux 构建与打包 | Linux 线冻结，无 Linux job | P2 解冻时另立计划 |
| 二次构建可复现哈希比较 | 双构建门禁已随发布链收敛移除 | 需要时另立独立 job，不影响发布 |

## 5. 回滚

- 已发布资产有问题：**不要覆盖同一 tag**。删除该 Release 与 tag，修正后以新补丁版本重新发布。
- `SHA256SUMS` 不存在；判定“发布出去的是哪批字节”的唯一依据是同 Release 的两份 `.sha256` sidecar 与 `release-record.json`（在构建证据 artifact 中）。
- 发布链失败时不得对外宣称已发布；修因后重新打同一 tag（版本号未变）是允许的，但必须先删除远端 tag 与半成品 Release。
