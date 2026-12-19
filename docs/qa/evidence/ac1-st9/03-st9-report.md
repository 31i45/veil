AC-1 ST9 发布门报告（03）
==========================
日期：2026-12-19
HEAD：`556ecd3`（版本号 3.1.5-rc.1；RC 在**干净 detached worktree** @ 556ecd3 构建）
版本：`3.1.5-rc.1`
**裁决：fail-closed（未发布）** —— 无证书 ⇒ 不签、不切正式发布、不动既有 tag。

## 1. 入口条件（ST8 遗留）
| 条件 | 状态 |
|---|---|
| G-01：版本号与 tag `v3.1.5` 冲突 | **已闭环**：`Cargo.toml` → `3.1.5-rc.1`，SBOM/record/包名同步；未移动任何 tag |
| G-02：RC 指纹入仓 | 已闭环（`ac1-st8/01-rc-candidate.txt` §六 + 本报告） |

## 2. 产物（内部 unsigned-beta，不得发布）
| 项 | 值 |
|---|---|
| 路径 | `release-bundle/veil-v3.1.5-rc.1/`（exe / sha256 侧车 / pdb / SBOM / 合规四件 / record；由干净 worktree 构建后复制回主树）；另附 `veil-signed-local.exe`（本地自签名，见 §3 与 `06-local-signing.txt`） |
| 字节 | 14,579,200 B（13.90 MiB ≤ 14 MiB） |
| SHA-256 前 16 | `375d5833019cad7e`（exe = bundle exe = 侧车 = record 一致） |
| 内嵌 commit | `556ecd3`（record `build.commit=556ecd3`，无 `-dirty`；工作树 clean） |
| SBOM | `veil-v3.1.5-rc.1.cdx.json`（bundle 内），components 362 == `Cargo.lock` 362，audit PASS |
| record | build/smoke/archive/checksum 全 `passed`（smoke launch_ms=765 ≤1000）；`artifact_class=unsigned-beta`；`release_ready=false`；`status=skipped` |

## 3. 发布门 check 逐条
| 检查 | 结果 |
|---|---|
| `signtool verify /pa /all /v` | **本地自签名 PASS**：`Status=Valid`、`Successfully verified`（`veil-signed-local.exe`，HEAD `e118828`，sha 前 16 `2D6BE2B18A4CB980`）；公开信任/正式签名 **NOT_RUN** |
| RFC3161 时间戳 | **PASS（本地签名物）**：`TimestampVerified=True`（DigiCert TSA）；正式发布链路 NOT_RUN |
| 签名 fail-closed | **PASS**：无 `-AllowUnsignedBeta` 时 `SIGNING REQUIRED` → exit 1（[`01-failclosed.txt`](./01-failclosed.txt)） |
| SBOM 与 `Cargo.lock` 一致 | **PASS**（362 == 362） |
| SHA-256 侧车 | **PASS**（归档前后复校一致） |
| 安装/卸载/升级 smoke | **NOT_RUN**（用户裁定本机不执行，留待真机/发布环境） |
| 发布说明/归档记录 | record + 本报告 + bundle 内合规四件；**未生成对外 release notes**（未发布） |

## 4. 为什么不发布
- `signing.status=unsigned-beta`、`release_ready=false`：按章程 §C5 第 5 条与阶段机 ST9
  「无签名、无 SBOM 的正式发布 = 禁止」，只产内部构建。本地自签名（`06-local-signing.txt`）
  只证明签名机制与时间戳可用，**不构成公开信任**。
- 未移动/新增 tag：`v3.1.5` 仍指向 `a38fcae`；本 RC 以 `3.1.5-rc.1` 标识区分。
- `release.ps1` Step 7 冒烟被**环境按键注入**阻塞（close-timeout，独立探针已复现），
  因此签名步骤改为同组函数手动执行并独立验证；安装包与 SmartScreen/时间戳的正式链路
  留待有 CA 证书的发布环境。

## 5. NOT_RUN（如实）
1. 正式 CA 签名 / 公开信任链 / SmartScreen（本地自签名与 RFC3161 时间戳已验证，见 [`06-local-signing.txt`](./06-local-signing.txt)）。
2. 本机安装/卸载/升级 smoke（用户裁定跳过）。
3. 其他 DPI（125%/175%/200%）、混合 DPI 多显示器、字体回退截图；150% DPI + Mica 已取证（[`dpi-150/`](./dpi-150/03-readme.md)）。
4. S-6 五名非作者走查。
5. 上一版本发布包（v3.1.4 等）可用性验证。

## 6. 结论与下一步
ST9 **未达成「已发布产物」出口**：fail-closed 生效，产出内部 unsigned-beta RC（`375d5833019cad7e`）
及其 SBOM/侧车/record/回滚物，签名与安装门未通过。
下一步二选一（需用户裁定）：
- **保持未发布**：进入 ST10 复盘，本周期以「内部候选 + fail-closed」结案；
- **有证书后重入 ST9**：提供证书/时间戳环境，重跑 `tools/release.ps1`（不加 `-AllowUnsignedBeta`），
  补安装/卸载 smoke，使 `signing.status=signed`、`release_ready=true` 后才允许发布。
