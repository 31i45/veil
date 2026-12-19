# 文档事实源（Single Source of Truth）

本目录是 Veil 对外文档中**可机械核对事实**的唯一来源。README、SECURITY、CHANGELOG 与
`docs/` 下的现行文档引用这里的数字、状态与路径，而不是各自维护一份副本。

## 文件

| 文件 | 内容 |
|---|---|
| `status.md` | 版本、测试口径、证据状态（DPI / IME / 签名 / CI 等）与机器可读事实块 |
| `dependencies.md` | 产品层直接依赖、advisory 豁免与许可证口径 |

## 状态词表

所有证据状态只能取以下三个值：

| 状态 | 定义 | 最低证据要求 |
|---|---|---|
| `PASS` | 已执行且通过，证据可由机器复核 | 仓库内可复现的命令输出、JSONL、日志或测试名 |
| `ATTESTED` | 人工/协同执行并有人签字，证据已入仓但不可由机器重放 | 截图、结果文件或带日期的人工确认；必须写明未落盘的部分 |
| `NOT_RUN` | 未执行，或执行条件不成立 | 写明原因（缺设备、缺证书、范围外等） |

禁止使用 `PARTIAL`、`PENDING`、`已有防护` 等词作为**当前状态**。历史文档中已存在的
`PARTIAL` 保留原貌，但不得作为当前结论引用；现行结论以 `status.md` 为准。

## 更新规则

1. **先改事实源，再改引用方**：任何数字、版本、路径或状态变化，先更新 `docs/facts/`，
   再同步 README / SECURITY / CHANGELOG。
2. **每个数字都要有证据或命令**：不能只写结论。命令型事实写复现命令，证据型事实写仓库内路径。
3. **历史记录：结论不改写，状态词可受控回填**：CHANGELOG 旧版本条目、`docs/qa/` 与
   `docs/review/` 的日期化报告、ADR 是历史快照，结论与当日数字不因当前事实变化而改写。
   例外：证据状态词（`PASS` / `ATTESTED` / `NOT_RUN`）可在历史标注下回填，但必须在文首加
   时间戳说明、保留原日期，并链接 `status.md` 作为当前口径。本轮 D6-02 / D6-03 / D6-07 的
   回填已按此规则在 `quality-baseline-2026-12-07.md`、`stage1-evaluation-2026-12-07.md`、
   `deferred-and-manual-register-2026-11-27.md` 标注为历史快照说明。
4. **机器可读块**：`status.md` 中 `<!-- facts:begin -->` 与 `<!-- facts:end -->` 之间的表格
   由 `crates/veil/tests/docs_policy.rs` 读取。新增/修改键值时必须同步更新测试期望。
5. **路径必须存在**：现行文档引用的 Rust 源文件路径（以 `crates/` 开头、以 `.rs` 结尾）由
   docs_policy 检查；重构拆分后必须更新引用，不得指向已删除的旧文件。
   **`docs/design/visual-contract.md` 已加入 `LIVING_DOCS`**。R19 起该文档的代码路径已在同一棵树内；
   本文档树（R19）的路径检查以 `docs_policy` 为准，若拆分代码路径，必须同批更新该文档。
6. **门禁覆盖**：`crates/veil/tests/docs_policy.rs` 现有 **13 个测试函数**（含第 13 条 40 位哈希冻结），
   覆盖版本、产品依赖数、advisory 条数、现行文档代码路径、证据状态词表、发布签名文档与
   `release.yml` 实际行为一致。40 位哈希门的**能力边界**由同文件内 4 条解析负向用例锁定：
   它只识别恰好 40 位的连续十六进制串，拼接（80 位）、断字（两段）与 64 位 sha256 不会命中。

## 外部参照（不在本仓库 R19 树内）

以下材料在 R19 树内**不存在**，只能作为外部参照；任何替代摘要、推断矩阵或本地转述都
**不是仓库事实**，不得作为验收证据或门禁输入。

| 外部参照 | R19 状态 | 本仓库的替代口径 |
|---|---|---|
| `docs/design/visual-experience-contract.md`（41 条视觉体验合同） | 不在树内 | 视觉事实源是 `docs/design/visual-contract.md`；R19 实测 49 条编号规则，§6.2 叠放序归并后 40 条可独立判定条款。禁止把 49/40 写成 41 |
| 12 项产品指标合同 | 不在树内 | `docs/parity/coverage.md` §5 的 M1–M20 是 TPT v0 指标表，不是这 12 项；两者不得互相冒充 |
| 80 行视觉矩阵 | 不在树内 | 未入树；任何按 80 行整理的版本均标注为**推断**，不作为仓库事实 |
| `file-tree-search.md` | 不在树内 | 文件树/全局搜索缺口见 `docs/parity/coverage.md` §4 #2–#4 与 TPT P1-11/P1-13/P1-16 |
| `visual-delta-v1` | 不在树内 | 其替代材料/摘要一律标注为**推断**，不得写成已验证差异或验收结论 |

## 复核命令

```powershell
# 版本
Select-String -Path Cargo.toml -Pattern '^version ='

# 产品层直接依赖（10 个外部 crate）
cargo tree -p veil --edges normal --depth 1

# advisory 豁免（1 条）
Select-String -Path deny.toml -Pattern 'RUSTSEC-'

# 测试口径
cargo test --workspace -- --test-threads=1
cargo test --workspace -- --list

# 文档门禁
cargo test -p veil --test docs_policy
cargo fmt --all -- --check
```
