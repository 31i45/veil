AC-1 ST8 红队复验结论（04）
============================
日期：2026-12-19
对象：HEAD `2ef0cd3`；RC = `release-bundle/veil-v3.1.5/`（unsigned-beta，sha256 前 16 `b82144500030e8aa`）
复核人：同一独立红队上下文（第二轮，只读；结尾 `git status --porcelain` 为空）

## 1. 裁决
**放行（附条件）** —— 允许作为**内部 unsigned-beta 候选**存在；在 G-01/G-02 闭环前，
**不得打 tag、不得对外称正式发布、不得进入正式发布**。
首轮否决项 F-01/F-02/F-03/F-05/F-06/F-07/F-08 已全部闭环。

## 2. 首轮发现闭合核对
| 编号 | 首轮问题 | 复验结论 |
|---|---|---|
| F-01 | 启动态 chrome 不退场（S-1 盲区） | **已闭环**：`pointer_known` 五处接线亲验；两条门禁亲跑（10/0、9/0）；`CursorEntered`/多窗口/恢复流程均无新旁路 |
| F-02 | 章程 S-3=55% | **已清零**：章程=`{28,40,48}`+K4；全仓无把 55% 当现行档位的表述 |
| F-03 | 发布记录 failed、无归档 | **已闭环**：record build/smoke/archive/checksum 全 passed；bundle 与 target record 逐字节一致 |
| F-05 | 登记表失真 | **已清零**：R-07/08/24=已实现，R-25=已实现（S-6 走查 NOT_RUN），R-24 ≤500 ms |
| F-06 | 无回滚物 | **缓解**：bundle 可作内部回滚/对照物；无上一版本发布包，但 tag 源码可重建 |
| F-07/F-08 | 注释/周期文档失效指针 | **已清零** |

## 3. 第二轮新增发现（ST9 入口条件）
| 编号 | 级别 | 事实 | 处置 |
|---|---|---|---|
| G-01 | 中 | tag `v3.1.5`=`a38fcae`（祖先，落后 33 提交）与本 RC 同版本号不同字节 | ST9 前 bump 到 3.1.6 或 `-rc.1`，重出 SBOM/record；**不得移动既有 tag** |
| G-02 | 中 | 首轮 `01-rc-candidate.txt` 未含复验 RC 指纹 | **本轮已闭环**：`01-rc-candidate.txt` §六 已补录 commit/sha/record/bundle/SBOM |
| G-03 | 低 | 环境红 `Character("0")` 非确定性（本轮 4 次全绿，首轮曾命中） | ST9 干净会话复跑或书面接受 |
| G-04 | 低 | `CursorEntered` 无坐标 ⇒ 指针静止悬停但从未移动时 1 s 后仍离场 | 记入产品说明；非缺陷 |

## 4. 复验通过项（有证据）
- **RC 字节自洽**：exe/bundle/侧车/record/SBOM root 五处哈希一致；exe 内嵌 `2ef0cd3`；record 与 bundle record IDENTICAL；SBOM components=362 == Cargo.lock。
- **fail-closed**：`artifact_class=unsigned-beta`、`release_ready=false`、`status=skipped`、`trust_note=must not be published`，未冒充发布。
- **零新依赖/零网络变化**：`Cargo.lock`/`Cargo.toml` 在 `1c616a8..2ef0cd3` 零变化；`crates/veil` 全区间零改动；远程图片默认关与双重 gating、WinHTTP 仅请求线程、检查更新仅 `open_url` 均未触碰。
- **无特例/兜底**：产品增量仅 `pointer_known` 相关（76 行含测试），无 env 开关、TODO/HACK、`allow(dead_code)`；发布 exe 中 `QaChromeState|hit_regions` 命中 0。
- 红队自跑：clippy exit 0、`veil-ui --lib` 1565/0（4 次）、probe 10/0 与 9/0、`docs_policy` 17/0、冒烟 PASS（launch_ms=204）。

## 5. 风险登记（ST9 必须处置或书面接受）
| 风险 | 级别 | 处置 |
|---|---|---|
| 版本号与 tag 冲突（G-01） | 中 | ST9 入口 bump + 重出 SBOM/record |
| 签名/时间戳缺失 | 中 | ST9 fail-closed：无证书只产内部构建，不切正式发布 |
| 环境红非确定性（G-03） | 低 | ST9 干净会话复跑或书面接受 |
| 真机 DPI/Mica、S-6 走查 | 中 | ST9 前补证；S-6 失败按 §C6 整包回退 chrome 出场策略 |
| 无上一版本发布包 | 低 | 以 tag 源码可重建 + 当前 bundle 作对照 |

## 6. NOT_RUN（如实）
代码签名/时间戳/SmartScreen；S-6 五人走查；真机 150% DPI/Mica/字体回退；
`present_to_window_requires_real_surface` 与 4 条 ignored 像素探针；全量 `cargo test --workspace`
与 `release.ps1` 全流程由 ST7 记录（红队未重跑全量）；上一版本发布包验证。

## 7. 结论
ST8 出口达成：**RC 候选 + 红队放行（附条件）+ 风险接受记录**。
G-02 已闭环；G-01 作为 ST9 入口硬条件。下一步进入 ST9 发布门（签名/SBOM/安装/归档），
无证书时保持 `unsigned-beta`，不切正式发布。
