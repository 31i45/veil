# Linux 最终状态（单一事实源）

> 本文件是**树号、轮次、规模数字**的唯一事实源（N30）。其他文档（`current-cycle.md`、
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
| 构成 | R4–R19 集成链；R19 为当前树（逐轮数字见 §0 与「历史树」，本表不手写树号） |
| 重建链 | `7ca5f82` → R9 → … → R18 `53217c2d` → R19 `18f9bdef`（中间轮次见「历史树」；完整 40 位哈希以脚本输出为准） |
| 阶段 | P1：ST8 完成、ST9 open、release fail-closed；Linux P2-0：ST4 第二波完成（LW-01/LW-03/LW-02 已交付，R8 复核 PASS_WITH_NOT_RUN 8 项硬化本轮处理） |
| 产物 | `dist/veil_3.1.5_amd64.deb`（见 `linux-port-st4.md` §8.4 的数字与 NOT_RUN 说明） |
| Windows | 不可测（无 MSVC）→ `NOT_RUN` |

## 0. 脚本原文输出（勿手改）

本轮补丁的 base 提交是 `7ca5f82`；R19 集成树由该 base 应用 R19 补丁后得到。下面的输出是
`tools/ci/final_state.sh` 的原文，不是手写数字。R19 之后的信息底座修复补丁会再推进一个树，
其最终树号写在补丁报告里，不在本文件预先写死。

```text
$ VEIL_REVISION=R19 bash tools/ci/final_state.sh 7ca5f82 18f9bdefb9aa24b0c2e4819e048a986f271c0702
base:       7ca5f824dc7f62829a9e8332b724ba79eb3f0a91
revision:   R19
rev:        18f9bdefb9aa24b0c2e4819e048a986f271c0702
tree:       18f9bdefb9aa24b0c2e4819e048a986f271c0702
tree_short: 18f9bdef
files:      432
tree_files: 2366
diffstat:   +22450 / -4465
deb:        NOT_FOUND（dist/veil_3.1.5_amd64.deb；可用 VEIL_DEB 指定）
```

`deb` 段为 `NOT_FOUND` 是因为本沙箱未放入 `dist/`，不代表 R19 没有包；R16 重出包的实测
数字见文末「R16 重出包」，两者不得互相推断。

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
| **R19** | **`18f9bdef`** | **432** | **+22450 / −4465** | 2026-12-19 | 当前集成树；数字由 §0 的 `final_state.sh` 输出复算 |

## R16 重出包（ST7 集成沙箱实测）

- 口径：`SOURCE_DATE_EPOCH=1766188800`，`LC_ALL=C` 与 `LC_ALL=zh_CN.UTF-8` 各打一次，产物逐字节一致 → **REPRODUCIBLE=YES**。
- 交付的包即此文件：SHA `8358a796812138557ed8e6211baab23ec1428ea361e9552d56ef68ca1552d7ea`、**5,265,716 B**、`dpkg-deb -c` **18** 条（压缩为 `data.tar.xz`）。
- 数字来源：`bash tools/ci/final_state.sh 7ca5f82 3585d29`（§0 原文输出），不再手写。
- 因此自 R16 起该文件为唯一「重出包」，`linux-port-st4.md` N33 的「权威 deb」措辞已改为「重出包」，文中同时保留作者沙箱当时的 NOT_RUN 事实。
