# 依赖与 advisory 事实

> 核对对象：`crates/veil/Cargo.toml`（产品二进制 `veil`）与 `deny.toml`。
> 复核命令：`cargo tree -p veil --edges normal --depth 1`、`cargo deny check`。

## 产品层直接依赖

`veil` 的直接依赖为 **10 个外部 crate + 3 个本地 path crate**，与代码中的端口实现一一对应。
`pulldown-cmark` 不是产品依赖：它只作为 `veil-core` 的 dev-dependency 用于 CommonMark
一致性门禁，因此不计入本表。

| # | 外部 crate | 声明 | 用途 |
|---|---|---|---|
| 1 | `arboard` | `3` | 系统剪贴板 |
| 2 | `latex-rust` | `3.0`（`png` feature） | 公式排版与光栅化 |
| 3 | `png` | `0.18` | 解码 latex-rust 输出的 PNG |
| 4 | `base64` | `0.23` | HTML 导出内嵌图片的 data URI |
| 5 | `notify` | `9` | 外部文件监听 |
| 6 | `pdf-writer` | `0.15` | 原生 PDF 导出 |
| 7 | `ttf-parser` | `0.25` | PDF 字体解析 |
| 8 | `subsetter` | `0.2.6` | PDF 字体子集化 |
| 9 | `resvg` | `0.50` | Mermaid SVG 光栅化 |
| 10 | `tiny-skia-path` | `0.12` | 变换与路径类型 |

本地 path crate：`veil-core`、`veil-ui`、`veil-mermaid-offline`（`mermaid-offline` 默认 feature，惰性初始化）。

### 产品层 dev-dependencies

| crate | 声明 | 用途 |
|---|---|---|
| `unicode-linebreak` | `0.1.5` | UAX #14 断点候选，仅测试期使用 |

> `veil-core` 的 `pulldown-cmark = 0.13` 同样只是 dev-dependency；其他 workspace crate 的
> 依赖见各自的 `Cargo.toml`。

## advisory 豁免

`deny.toml` 的 `[advisories].ignore` 当前只有 **1 条**已评审豁免：

| ID | 依赖 | 理由 |
|---|---|---|
| `RUSTSEC-2026-0192` | `ttf-parser` 0.25.1 | 低风险、未维护；上游迁移到 `skrifa` 需 `fontdb` / `cosmic-text` 先升级，暂缓到 v3.1 之后重评 |

`CHANGELOG.md` 中 v3.0.1 记录的另外两条（`RUSTSEC-2025-0141` bincode、`RUSTSEC-2026-0486`
rustix）已在 v3.1.4 的依赖升级中移除。它们可能仍出现在 `Cargo.lock` 的传递依赖图里，
但**不是**当前 `deny.toml` 的豁免项。

## 许可证口径

`deny.toml` 的 `[licenses]` 允许列表：

`MIT`、`Apache-2.0`、`Apache-2.0 WITH LLVM-exception`、`BSD-2-Clause`、`BSD-3-Clause`、
`ISC`、`Zlib`、`Unicode-3.0`、`BSL-1.0`、`CC0-1.0`；`confidence-threshold = 0.93`。

`[bans]` 禁止新的通配版本；`[sources]` 拒绝未知 registry / git。第三方许可证正文与
完整包清单见根目录 `THIRD-PARTY-LICENSES.md`。
