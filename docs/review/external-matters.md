# 外部事项清单

> 维护人：Veil 项目主维护者
> 最后更新：2026-12-20（v3.1.6 发布轮：目录收敛、workflow 精简为 CI + Release；生产签名仍为 NOT RUN）

本清单记录超出代码仓边界、需由真人/外部系统完成的 release 阻塞项，以及证书等长期维护计划。每项标注责任人、前置条件与当前状态。

## 发布阻塞项

| # | 事项 | 责任人 | 前置条件 | 当前状态 |
|---|---|---|---|---|
| 1 | **生产可信签名** — SignPath Foundation / Azure Artifact Signing / 商业 OV/EV 三选一 | 主维护者（身份验证 + 付费） | 身份验证完成；证书私钥以 Repository Secrets 形式注入 `VEIL_SIGNING_CERTIFICATE_BASE64` + `VEIL_SIGNING_CERTIFICATE_PASSWORD`；时间戳 URL 配置 `VEIL_SIGNING_TIMESTAMP_URL` | **NOT RUN** — 当前发布为 **UNSIGNED**。2026-11-29 实测 v3.1.1 Release 的 `veil.exe` 为 `NotSigned`，确认 secrets 未配置；v3.1.3 / v3.1.4 / v3.1.5 沿用同一未配置状态。三条候选路径见 §签名与证书维护计划 |
| 2 | **真实 SmartScreen / MotW 下载** — 从 Release 下载带 Mark-of-the-Web 的产物，验证 SmartScreen 信誉/警告/拦截行为 | 主维护者 + 全新 Windows VM | #1 完成（可信生产签名存在） | **NOT RUN** |
| 3 | **跨机信任与吊销演练** — 从非开发机下载签名产物，验证发布者身份、证书链、吊销检查 | 主维护者 + 至少一台全新 Windows 设备 | #1 完成（生产签名含 CRL/AIA）；或先在可信生产环境测试 | **NOT RUN** — 自签名证书无公共同名吊销机制 |
| 4 | **远端 GitHub Actions 真实触发** — 推送 `v*` tag 后验证发布链（单 Windows job） | 主维护者 | `v*` tag push | **PASS（历史）** — v3.1.1 run `46159504267`、v3.1.0 run `46089558590`、v3.1.3 run `46242745123`、v3.1.4 run `47964556386` 与 v3.1.5 run `49245120083` 均成功并发布 4 件资产（UNSIGNED）；v3.1.6 的 run 在发布后回填到 `docs/facts/status.md` |
| 5 | **外部安全审计** — 独立第三方对远程图片抓取、Mermaid 渲染 QuickJS 沙箱、资源上限边界做代码级审计 + 恶意构造测试 | 外部安全团队 | 生产签名 + 发布就绪（确保审计对象即发布对象） | **NOT RUN** — 历史自签名回环/QuickJS 中断边界已自证，但无独立第三方背书 |
| 6 | ~~**NVDA / 其他 AT 用户测试**~~ — 功能已移除 | — | — | **不适用** — 2026-11-25 产品决定移除 AccessKit 无障碍支持（最终移除提交 `3a6d72d`）：真实 Narrator 只能朗读窗口/文档标题，无法进入菜单与正文。原前置条件（AccessKit handlers、中文语音包）一并关闭，详见 `.trae/specs/remediate-product-trust-and-accessibility/review.md` Review 3 |
| 7 | **多设备 / 物理打印** — 至少两台物理打印驱动 + 一台虚拟化驱动，验证分页、中文字体、页边距、纸张尺寸 | 主维护者 + 物理/虚拟化打印机环境 | 打印机可用；`platform::print` + `pdf_layout` 已交付 | **NOT RUN** — GDI 打印路径代码已存在，但本轮无物理设备验证 |

## 不在本清单中（已完成或已降为文档声明）

- **历史自签名流水线验证**：2026-11-23 本机自签名证书 Authenticode + RFC3161 时间戳 + 验签已完成（仅用于验证流水线，不是生产信任锚）
- **范围受限本机抓包**：`pktmon` 历史记录已在 PRIVACY.md 中声明，不宣称全场景零出站
- **代码级单元/integration tests**：属于仓库内部责任，已在 `cargo test --workspace --release -- --test-threads=1` 中覆盖

## 签名与证书维护计划

| 项 | 现状 | 触发条件 | 到期前动作 |
|---|---|---|---|
| 自签名开发证书 | `CN=Veil Development (Long-term)`，SHA-1 `86C8793A44EF01EE1633BCF769244894326B4526`，NotAfter **2031-11-23T05:06:11Z**；仅本机当前用户根存储信任。从未进入 Release 流水线 | 仅本地流水线验证 | 在 **2031-08-24** 前决定：废弃，或续期仅用于本机/内测（不能作为发布信任锚） |
| 生产签名（SignPath / Azure / 商业 OV/EV） | **NOT RUN**；当前 GitHub secrets 未配置，v3.1.1 起各次 Release（含 v3.1.5）均为 UNSIGNED | SmartScreen/SAC 成为主要投诉，或需要对外分发 | 提前完成身份验证与付费；把 PFX Base64 与密码写入 Repository Secrets，时间戳 URL 写入 Variables |
| 证书轮换记录 | 指纹只应出现在已签名的发布记录中；当前文档已不再宣称发布产物已签名 | 任何一次证书更换 | 证书轮换必须单独 commit，并同步更新双 README、PRIVACY、`docs/commercial/` 与本清单，再跑一次签名冒烟 |

### 生产签名候选与决策

| 路径 | 适用条件 | 成本 / 前置 | 建议 |
|---|---|---|---|
| SignPath Foundation | 合格开源项目（公开仓库、OSI 许可） | 免费；需身份验证与项目审核 | **首选**：与当前 MIT 开源发布形态最匹配 |
| Azure Artifact Signing | 需要稳定公共信任、非开源资格或更高可控性 | US$9.99/月；美/加身份验证 | 备选：审核未通过或需要托管签名时 |
| 商业 OV / EV 证书 | 需要企业发布者身份或更快 SmartScreen 信誉 | US$129+/年；企业身份验证 | 仅在有商业分发需求时 |

决策规则：先申请 SignPath；被拒或周期不可接受时转 Azure；只有需要 EV 级发布者身份时才购买商业证书。证书与私钥不得进入仓库，也不得交给任何 agent。

> 过期证书不得继续用于发布：`release.yml` 在提供证书时会因验签失败而中止发布，而不是静默产出过期签名的产物。自 v3.1.6 起未签名是**显式常态**：无证书时 `release-record.json` 记录 `artifact_class=unsigned`，产物保持 `veil.exe` / `veil-setup-<version>.exe` 规范命名，发布说明明示 UNSIGNED。配置 `VEIL_SIGNING_CERTIFICATE_BASE64` / `VEIL_SIGNING_CERTIFICATE_PASSWORD` 后，同一流水线改为 Authenticode + RFC3161 并在发布前验签。不存在未签名绕过开关，也不存在“未签名即失败”的隐性门禁。

## 待办分层（P1 / P2 / P3）

| 级别 | 事项 | 为什么还没做 | 完成判据 |
|---|---|---|---|
| P2 | `docs/qa/adjacency-digest.txt` 与 69 份历史金样不一致 | 摘要是 syntax_matrix 的运行时比对基准（全量测试全绿）；这 69 份金样属旧抽样批次遗留、不参与当前抽样比对。`cargo run -p xtask -- digest` 按“摘要 vs 金样”审计，故报 `STALE 69/202` | 先确认方向：若确认为遗留金样，应删除未被抽样的金样文件并重跑；**禁止**用 `--apply-goldens` 直接改写摘要来“变绿” |
| P1 | 交互层严格冒烟与四项性能预算复测 | 仓库不提供自托管交互 runner；发布链只执行托管 runner 可跑的降级冒烟 | 在固定规格机器上手动执行 `tools/smoke_launch.ps1 -Mode release` 与 `tools/verify/perf_gate.ps1 -Tier interactive`，结果写入 `docs/qa/evidence/` |
| P1 | DPI 100/125/200 逐档点按、拖选、双击选词、三击选段，核对光标落点 ≤1 字符 | 用户已人工执行（2026-11-28） | **用户确认 PASS（正常）**；未落盘 jsonl，最终判读以用户口径为准 |
| P1 | 微软五笔真机六步 | 用户决定不做（多人不用五笔）；微软拼音六步已 PASS | **不做** |
| P2 | 失焦提交原始串的取舍 | 用户已拍板：保持现状（不丢字、不重复） | **保持现状** |
| P2 | 实体打印机冒烟 | 用户决定不做：PDF 本就是打印产物，Print-to-PDF 已覆盖应用侧分页 | **不做** |
| P3 | 真实断网抓包归因 | 需要断网环境；PRIVACY 已按「范围受限」声明 | 断网 + `pktmon` 复验，更新 PRIVACY |
| P3 | 无 CJK 字体系统、只读导出目标 | 需要专用环境 | 两个环境的导出/打印冒烟记录 |
| P3 | 外部第三方安全审计 | 需要预算与发布对象冻结 | 审计报告 + 恶意构造用例闭环 |
| 延后 | GPU / 移动端 / PWA / 插件 / 协作 / 合并单元格 | 已在 `docs/roadmap/` 与 README 非目标登记「为什么不做 + 何时重开」 | 触发条件出现时再立项 |
