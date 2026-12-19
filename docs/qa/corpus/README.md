# Veil 评测语料目录说明

> 依据：[quality-audit-benchmark-plan.md](../review/quality-audit-benchmark-plan.md) §L0.2。
> 原则：**先复用，再扩充**；不重复造已有语料，不创建空目录。

---

## 1. 现有语料（Phase 1 直接复用）

| 语料 | 位置 | 规模 | 用途 |
|---|---|---|---|
| CommonMark 官方例 | `crates/veil-core/tests/conformance/examples` | 652 例 | 规范一致性 |
| GFM 扩展例 | `crates/veil-core/tests/conformance/gfm` | 23 例 | 表格/任务列表/删除线/自动链接 |
| 真实文档 | `crates/veil-core/tests/conformance/real` | 51 篇（46 公开仓库 + 5 用户课堂笔记） | 差分 oracle / 真实结构 |
| 语法矩阵 | `docs/qa/syntax-matrix.md` | 200 条契约 | 7 表面断言 |
| 生成式相邻 | `crates/veil/tests/syntax_matrix.rs` | 2009 用例（18 块 × 18 × 2 边界 + 12 行内 × 12 × 2/6 边界 + 容器/嵌套） | AB/BA 相邻组合 |
| 病态输入 | `crates/veil-core/tests/pathological.rs` | 10 类 | 鲁棒性（ignored/release） |
| 对抗片段 | `crates/veil-core/tests/g4_adversarial.rs` | 固定噪声 | 字符串边界 |
| HTML 金样 | `docs/qa/golden/html` | 295 份 | 导出回归 |

**结论**：Phase 1 的 AST 金样与 fuzz 优先使用上述语料/片段，不新建重复目录。

---

## 2. 未来分类（Phase 2+ 再落地）

```text
docs/qa/corpus/
  standard/   # 规范正例；与 conformance/examples 同源时不重复拷贝
  edge/       # 残缺标记、超长行、极深嵌套、空段落、特殊字符、混合编码
  real/       # 真实长文档；必须脱敏
  diff/       # 三产品表现有分歧的争议样本；必须标结论分类
```

### 命名

```text
<类别>/<语法或场景>-<序号>-<一句话>.<ext>
例：edge/table-broken-001.md
    edge/long-line-001.md
    diff/code-fence-lang-001.md
```

### 每条样本的元数据

- `diff/` 样本必须附：三产品截图、环境信息、结论分类（真缺陷/设计差异/可借鉴/既有决策）。
- `real/` 样本必须脱敏；不得包含个人信息、密钥、内部链接。
- 超大文件只保留体积档位与生成方式，不把巨型文件直接入库。

---

## 3. 入库规则

1. **不创建空目录**：本批次只保留本说明；等有真实样本再建分类目录。
2. **不复制已有语料**：能引用 `conformance/` 与 `syntax-matrix.md` 的，不再拷贝一份。
3. **可复现**：生成式样本必须带生成脚本或固定 seed，避免「只此一份」。
4. **可归类**：每条样本能回答「它覆盖哪个维度、哪个语法、哪个表面」。
5. **可回归**：新增样本必须至少进一个自动化测试或金样；否则只是素材，不是语料。

---

## 4. 与评测流程的关系

```text
语料 → 结构/行为/性能采集 → 问题单 → 修复 → 回归用例 → 语料扩充
```

- 结构回归：AST 金样 + HTML 金样 + 语法矩阵。
- 行为回归：操作链脚本 + 光标/选区/撤销日志。
- 性能回归：`tools/bench/*` + perf 探针。
- 争议样本：进 `diff/`，不直接判为缺陷。
