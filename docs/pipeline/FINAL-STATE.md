# Linux 最终状态（历史留存 · 线路已冻结）

> **状态（2026-12-20，v3.1.6）**：Linux 线已冻结。仓库不再有 Linux workflow，
> `packaging/linux/` 仅作为未来 P2 的脚手架保留，不参与任何发布 job。
> 本文件保留为 Linux 试点阶段的历史记录，**不再维护树号与轮次**；当前版本、发布资产与
> 证据状态以 [`docs/facts/status.md`](../facts/status.md) 为准。
>
> 以下历史内容与新增轮次无关；任何数字只属于其标明的轮次。

> 本文件曾是**树号、轮次、规模数字**的唯一事实源（N30）。其他文档（`current-cycle.md`、
> 各 `linux-port-st*.md`）引用本文件，不再各自维护一套数字；需要更新时**只改这里**，
> 其余文档只写「见 `FINAL-STATE.md`」。
> 更新规则：每轮复核（R*）由复核者改本文件 + 改 `revision` 行；禁止在别处另写一套树号。
>
> **数字不手写**（R9 复核 B1 / 文档冻结项）：本文件的树号、files、diffstat 一律粘贴
> `bash tools/ci/final_state.sh <base> <rev>` 的原文输出，不再手打 40 位哈希；
> 文档中出现的任何 40 位哈希必须登记在 `docs/qa/known-hashes.txt`（每条带含义），
> 由 `crates/veil/tests/docs_policy.rs` 的第 13 条断言守护。

| 项 | 值 |
|---|---|
| revision | 取 `bash tools/ci/final_state.sh 7ca5f82 HEAD` 的 `revision:` 行（HEAD 短提交号；需要钉住某次时用 `VEIL_REVISION` 覆盖），不再手写轮次 |
| 当前最终树 | 取同一输出的 `tree:` / `tree_short:`；规模取 `files:` / `tree_files:` / `diffstat:`；包取 `deb_*` 段。本表不手写树号与轮次 |
| 基线 | `main` `7ca5f82`（v3.1.5） |
| 构成 | R4–R23 集成链；**R23 为当前树**（本机同步提交 `d795979`，内容 = 云端 R23 交接包，见 §0.1） |
| 重建链 | `7ca5f82` → R9 → … → R19 `18f9bdef` → R22（`8117eacb` 之后的集成补丁） → R23（本机 `d795979`）；中间轮次见「历史树」，完整 40 位哈希以脚本输出为准 |
| 阶段 | P1：ST8 完成、ST9 open、release fail-closed；Linux P2-0：ST4 第二波完成（LW-01/LW-03/LW-02 已交付）；Windows 证据：**本机 Win11 具备 MSVC 工具链，已从「云端不可测」转为可判**（证据待回填，见 §0.2） |
| 产物 | `dist/veil_3.1.5_amd64.deb`（见 `linux-port-st4.md` §8.4 的数字与 NOT_RUN 说明） |
| Windows | 云端沙箱：`NOT_RUN`（无 MSVC）；本机 Win11：可测（`cargo 1.99.1` + `x86_64-pc-windows-msvc`） |

## 0. 脚本原文输出（勿手改）

本轮交付方式与上一轮不同：R23 由云端交接包（`Temp/veil-r23-src.zip`）落进本机仓库，不再靠补丁
应用。下面的输出是 `tools/ci/final_state.sh` 的原文，不是手写数字。

```text
$ bash tools/ci/final_state.sh 7ca5f82 HEAD
base:       7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
revision:   d795979
rev:        HEAD
tree:       14dd74f3f7f39e39baf956308dd4f6bbfb6a2973
tree_short: 14dd74f3
files:      481
tree_files: 2390
diffstat:   +34467 / -6819
deb:        NOT_FOUND（dist/veil_3.1.5_amd64.deb；可用 VEIL_DEB 指定）
```

`deb` 段为 `NOT_FOUND` 是因为本机未放入 `dist/`，不代表 R23 没有包；R16 重出包的实测
数字见文末「R16 重出包」，两者不得互相推断。

### 0.1 为什么本机树号与云端树号不同（可复核）

云端交付清单（`Temp/veil-r23-src.manifest.txt`）记录 `zip 内容树 = e3594a0c`，本机复算得
`14dd74f3`。差异来源已定位，三条证据都可当场复核：

| # | 复核项 | 命令 | 实测 |
|---|---|---|---|
| 1 | 文件清单 1:1 | `git ls-files` 对比包内清单 | 2390 / 2390，无缺失、无多余 |
| 2 | 字节总量 | `git ls-files -z \| xargs -0 stat -c %s \| awk '{s+=$1}END{print s}'` | `33815413`，等于清单的「zip 解压后字节」 |
| 3 | 索引 mode | `git ls-files -s \| cut -c1-6 \| sort \| uniq -c` | `2390 100644`（Windows checkout 无法表达 POSIX 可执行位） |

结论：两个树号的差异**只可能来自 mode 位**，文件内容逐字节相同。本仓库此后以 `14dd74f3` 为树号；
引用云端树号时必须同时写明「云端 Linux 树 / 本机 Windows 树」，不得混用。

### 0.2 Windows 侧证据（本机 Win11）

云端沙箱的无 MSVC 结论 **只对云端成立**。本机 Win11 具备 `cargo 1.99.1` 与
`x86_64-pc-windows-msvc`，构建与测试证据落在 `docs/qa/evidence/windows-2026-12-19/`，
状态词回填 `docs/facts/status.md`。本机未安装 WSL，故 Linux 构建/打包在本机仍为 `NOT_RUN`，
Linux P2-0 的事实继续以云端 R16 重出包为准。


三个口径**不可混用**：

| 字段 | 含义 | 取数方式 |
|---|---|---|
| `files` | 相对基线 `7ca5f82` **有差异的文件数**（不是树内文件总数） | `git diff --shortstat` |
| `tree_files` | 该树内**文件总数** | `git ls-tree -r --name-only` |
| `diffstat` | 插入 / 删除行数 | `git diff --shortstat` |

复现（只读，不改索引、不联网）：

```bash
bash tools/ci/final_state.sh 7ca5f82 HEAD        # 当前（含 revision 与 deb 实测段）
VEIL_REVISION=R19 bash tools/ci/final_state.sh 7ca5f82 18f9bdefb9aa24b0c2e4819e048a986f271c0702   # 钉住 R19 树
```

## 历史树（只读，勿再引用为「当前」）

完整树号一律用脚本取，本表只留 8 位短号与规模：

| 轮次 | 树（短号） | files | +/− | 时点 | 说明 |
|---|---|---|---|---|---|
| R4 | `b1dcd366` | 414 | +20511 / −4434 | 2026-12-19 早先 | P1 五包合入 |
| R10 | `34159bd2` | 416 | +20751 / −4438 | 2026-12-19 04:15 | + LW-01 代码/文档、qa 增量 |
| R11 | `fcc754c8` | 416 | +20803 / −4440 | 2026-12-19 | + V-1 断言修正（`head.rs` −4） |
| R13 | `d4836202` | 426 | +21625 / −4440 | 2026-12-19 | + LW-03/02 代码与文档 |
| R14 | `db5f89fe` | 427 | +21786 / −4440 | 2026-12-19 | + R8 硬化 N30–N38（clippy 独立 job、spec 13 条、`final_state.sh`、`known-hashes.txt`） |
| R15 | `5fb8adca` | 430 | +22144 / −4465 | 2026-12-19 | + release 链 CRT/PE 契约、`build.rs` fail-closed、`.cargo/config.toml` |
| R16 | `8f2dc054` | 432 | +22415 / −4465 | 2026-12-19 | + R9 修正（`docs_policy` 第 13 条 40 位哈希冻结、`known-hashes.txt`、`final_state.sh`） |
| R17 | `b50afebb` | 432 | +22443 / −4465 | 2026-12-19 | 文档事实源修正（E1–E3）：树号/文件数、包字节数、`final_state.sh` 打印 deb 实测 |
| R18 | `53217c2d` | 432 | +22444 / −4465 | 2026-12-19 | N34 实验包与交付包数字分离（对象不在本 shallow 仓库，数字沿用 R18 记录） |
| **R23** | **`14dd74f3`** | **481** | **+34467 / −6819** | 2026-12-19 | **当前集成树**；本机同步云端 R23 交接包（2390 文件 / 33,815,413 B），含渲染 P0 三处修复、Calmly/MarkText 参照树与 `docs/pipeline/linux-port-*`；数字由 §0 的 `final_state.sh` 输出复算 |
| R19 | `18f9bdef` | 432 | +22450 / −4465 | 2026-12-19 | 历史：视觉 wave1 与 FEATURE-PARITY-WAVE1 的比对基线 |

## R16 重出包（ST7 集成沙箱实测）

- 口径：`SOURCE_DATE_EPOCH=1766188800`，`LC_ALL=C` 与 `LC_ALL=zh_CN.UTF-8` 各打一次，产物逐字节一致 → **REPRODUCIBLE=YES**。
- 交付的包即此文件：SHA `8358a796812138557ed8e6211baab23ec1428ea361e9552d56ef68ca1552d7ea`、**5,265,716 B**、`dpkg-deb -c` **18** 条（压缩为 `data.tar.xz`）。
- 数字来源：`bash tools/ci/final_state.sh 7ca5f82 3585d29`（§0 原文输出），不再手写。
- 因此自 R16 起该文件为唯一「重出包」，`linux-port-st4.md` N33 的「权威 deb」措辞已改为「重出包」，文中同时保留作者沙箱当时的 NOT_RUN 事实。
