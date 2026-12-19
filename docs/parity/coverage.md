# Typora Parity Coverage v0

> 配套树：[`typora-parity-tree.md`](typora-parity-tree.md)
> 基线：Veil `main` `7ca5f82`（v3.1.5，2026-12-14）
> Typora 证据：`support.typoraio.cn` 官方文档镜像；首页去重 123 条站内链接，收敛为 80 个文档 slug（剔除规则见 TPT 附录 A.2），抓取日 2026-12-18
> 性质：只读审计；不改实现、不改 CI、不改视觉 token。
> 结论口径：**已验证 / 推断 / 未验证** 三分，禁止把推断写成事实。

## 0. 口径

- **Typora 叶子总数**：215（parity 203 + differentiator 12）。
- **parity 叶子**：只算 P1–P10；D 枝单独计数，防止「拿独有能力充数」。
- **已映射**：Veil 存在用户路径（`parity` + `partial`），不等于质量达标。
- **missing**：全库检索无用户路径，或路径存在但完全不覆盖该行为。
- **non-goal**：产品明确不做；分「已决」与「待拍板」。
- **证据强度**：`strong`（DOC 明文 + 可定位原句）、`weak`（DOC 未载，标 `UNVERIFIED`）、`none`（无 Typora 证据，仅 Veil 侧）。
- **文档 slug 已处置**：该页挂了至少一个叶子，或写明「不构成用户行为叶」的理由；**不**表示行为等价，也不表示该页覆盖了全部相关叶。
- Typora 闭源：本树是行为模型，不是源码导出。

## 1. 计数（可复算）

| 指标 | 值 |
|---|---:|
| Typora 文档 slug（首页 123 条去重链接 → 80 条文档页） | 80 |
| 附录 A 的 slug 行数 | 80 |
| 文档 slug 有叶子映射 | 77 / 80 |
| 文档 slug 无叶子映射（`—`，逐行给理由） | 3 / 80 |
| slug → 叶子 映射对 | 313 |
| 重复映射对（同一 slug + 同一叶子） | 0 |
| 被文档 slug 引用的叶子 | 194 / 215 |
| 未被任何文档 slug 引用的叶子 | 21 / 215（P7 11、D 4、P9 3、P10 2、P6 1） |
| 仅语义补挂的映射对（正文未点名该页） | 65（分布在 33 个 slug） |
| Typora 证据代号（DOC） | 44（全部被正文引用，无悬空代号） |
| 叶子总数 | 215 |
| parity 叶子（P1–P10） | 203 |
| differentiator 叶子（D） | 12 |
| parity 叶子中 `parity` | 93 |
| parity 叶子中 `partial` | 46 |
| parity 叶子中 `missing` | 44 |
| parity 叶子中 `non-goal` | 20 |
| 已映射（parity + partial） | 139 / 203（68.5%） |
| 未实现（missing） | 44 / 203（21.7%） |
| 非目标（non-goal） | 20 / 203（9.9%） |
| 证据弱（叶子内出现 `UNVERIFIED`） | 49 / 203（24.1%） |
| `HANDS-ON` 证据 | 0 |
| `SCREENSHOT` 证据 | 0 |
| 重复 `id` / 重复 `path` | 0 / 0 |
| 叶子 13 字段完整 | 215 / 215 |

### 1.1 分状态 × 层

| 层 | parity | partial | missing | non-goal | 合计 |
|---|---:|---:|---:|---:|---:|
| A（核心闭环） | 74 | 14 | 6 | 2 | 96 |
| B（日常/审美/平台） | 18 | 26 | 18 | 5 | 67 |
| C（外围/低频） | 1 | 6 | 20 | 13 | 40 |
| **合计** | **93** | **46** | **44** | **20** | **203** |

读法：A 层 74 项已有路径，但 **20 项仍是 partial/missing**；这 20 项决定「能否称为 Typora parity」，不是靠 B/C 数量补齐。

### 1.2 分枝分布

| 枝 | 叶子 | parity | partial | missing | non-goal |
|---|---:|---:|---:|---:|---:|
| P1 产品与模式 | 20 | 10 | 5 | 5 | 0 |
| P2 编辑与输入 | 27 | 12 | 4 | 10 | 1 |
| P3 Markdown 内容 | 45 | 28 | 4 | 8 | 5 |
| P4 视觉系统 | 26 | 12 | 9 | 3 | 2 |
| P5 导出与打印 | 24 | 7 | 4 | 7 | 6 |
| P6 平台集成 | 18 | 7 | 4 | 4 | 3 |
| P7 性能 | 11 | 1 | 10 | 0 | 0 |
| P8 信任与恢复 | 11 | 11 | 0 | 0 | 0 |
| P9 分发与安装 | 12 | 5 | 3 | 2 | 2 |
| P10 文档与引导 | 9 | 0 | 3 | 5 | 1 |

> 注：P7 只有「二进制体积」有发布门禁可判 parity，其余 10 项全部 `partial` 是刻意诚实——没有同机 Typora 对照，任何「已达 parity」都是推断。

### 1.3 映射表复算（唯一口径）

旧的「80 / 80 文档 slug 已映射」是单项断言：表里只有 53 个不同 slug、4 行合并名（`A / B`）、2 行区间省略（`P1-11…P1-17`），无法机械复算。现拆成四个互相独立的指标，每个都能回到 TPT 附录 A 逐行核对：

1. **slug 行数** = 附录 A 数据行数，必须 = 80，且 slug 集合与冻结的 80 条逐字相等；
2. **映射行数（映射对）** = 全表叶子 id 出现次数之和；
3. **未被引用的叶子** = 215 − 至少被一个 slug 挂到的叶子；
4. **重复映射对** = 同一 (slug, 叶子) 出现 ≥2 次，必须 = 0。

脚本同时校验：叶子 id 必须存在于 `### <id> ·` 标题；`依据` 列标 `引` 的对必须在正文 `Typora 证据` 行被点名，标 `义` 的必须没有被点名；注册表代号与正文引用双向完整（无悬空代号、无未登记代号）。

在仓库根目录执行（只用标准库，不新增文件）：

```bash
python3 - <<'PY'
#!/usr/bin/env python3
"""复算 TPT 附录 A 的 slug 映射口径（见 docs/parity/coverage.md §1.3）。
用法：在仓库根目录 python3 - <<'PY' ... 粘贴本段 ... PY；只用标准库。"""
import re
from collections import Counter

TPT = 'docs/parity/typora-parity-tree.md'
EXPECTED = """About-Themes Acknowledgement Add-Custom-CSS Add-Search-Service Advance-Config
Auto-Numbering Auto-Pair Auto-Save Backgound Change-Styles-in-Focus-Mode Code-Block-Styles
Code-Fences Code-Fences-Language-Support Copy-and-Paste Custom-Font Dark-Mode Debug-Themes
Delete-Range Draw-Diagrams-With-Markdown Export File-Management Focus-and-Typewriter-Mode
GDPR-Compliance Get-Logs HTML Images Install-and-Use-Pandoc Install-and-Use-VLOOK
Languages-Support Launch-Arguments Launch-Options License-Agreement Line-Break Line-Spacing
Links List-Style Markdown-Export Markdown-Reference Math Media My-License New-File-in-Context
Older-Windows-Support Older-macOS-Support Open-in-Typora-VS-Code-Extension Outline Page-Breaks
Privacy-Policy Quick-Start RTL Report-Bugs Resize-Image Search Shortcut-Keys SmartyPants Snap
Spellcheck Strict-Mode Sublime Support-MathJax Sync System-Requirements TOC Table-Editing
Task-List Text-Snippet Trouble-Shooting Typeset Typora-on-Linux Typora-on-Windows
Typora-on-macOS Upload-Image Use-Typora-From-Shell-or-cmd Version-Control
Width-of-Writing-Area Word-Count YAML Zoom activation purchase""".split()
assert len(EXPECTED) == 80 and len(set(EXPECTED)) == 80

text = open(TPT, encoding='utf-8').read()
lines = text.splitlines()

# 1) 叶子：标题形如 '### P3-09 · A · ...' 或 '### D-01 · ...'
leaves = [re.match(r'^### ([PD]\d*-\d+) ·', l).group(1) for l in lines
          if re.match(r'^### ([PD]\d*-\d+) ·', l)]
assert len(leaves) == 215, f'叶子数 {len(leaves)} != 215'
assert len(set(leaves)) == 215, '叶子 id 重复'

# 2) 注册表：§0.2 内 '| CODE | slug[/slug] | ...' 行
a = next(i for i, l in enumerate(lines) if l.startswith('### 0.2'))
b = next(i for i, l in enumerate(lines) if l.startswith('### 0.3'))
reg = {}
for l in lines[a:b]:
    m = re.match(r'^\| ([A-Z]+) \| ([^|]+?) \|', l)
    if m:
        slugs = [s.strip().strip('`').strip('/') for s in m.group(2).split('/')]
        if slugs and all(re.fullmatch(r"[A-Za-z0-9'\-]+", s) for s in slugs):
            reg[m.group(1)] = slugs
assert reg, '注册表解析失败'
assert all(s in EXPECTED for v in reg.values() for s in v), '注册表出现非文档 slug'

# 3) 附录 A 数据行：'| # | `slug` | ids | 依据 | 说明 |'
sec = text[text.index('### A.3'):text.index('### A.4')]
rows = []
for l in sec.splitlines():
    m = re.match(r'^\| (\d+) \| `([^`]+)` \| ([^|]*) \| ([^|]*) \|', l)
    if m:
        ids = [] if m.group(3).strip() == '—' else m.group(3).split()
        rows.append((m.group(2), ids, m.group(4).strip()))
assert len(rows) == 80, f'slug 行数 {len(rows)} != 80'
assert [s for s, _, _ in rows] == sorted(EXPECTED, key=str.lower), 'slug 集合与冻结 80 条不一致'
assert len({s for s, _, _ in rows}) == 80, 'slug 重复'

# 4) 叶子 id 必须存在；统计映射对
bad = [x for _, ids, _ in rows for x in ids if x not in set(leaves)]
assert not bad, f'未知叶子 id: {bad}'
pairs = [(s, x) for s, ids, _ in rows for x in ids]
dup = [k for k, v in Counter(pairs).items() if v > 1]
assert not dup, f'重复映射对: {dup}'
mapped = {x for _, x in pairs}
mapped_slugs = sum(1 for _, ids, _ in rows if ids)

# 5) 交叉核对：'引' 必须是正文引用；'义' 必须不是
def cited(slug):
    out = set()
    heads = [(i, re.match(r'^### ([PD]\d*-\d+) ·', l).group(1)) for i, l in enumerate(lines)
             if re.match(r'^### ([PD]\d*-\d+) ·', l)]
    for k, (i, lid) in enumerate(heads):
        end = heads[k + 1][0] if k + 1 < len(heads) else len(lines)
        ev = '\n'.join(l for l in lines[i:end] if l.startswith('- **Typora 证据**'))
        urls = set(re.findall(r'support\.typoraio\.cn/([A-Za-z0-9\'\-]+)/', ev))
        slugs = set(urls)
        for c in re.findall(r'\[([A-Z]+)\]', ev):
            grp = set(reg.get(c, []))
            slugs |= (grp & urls) or grp
        if slug in slugs:
            out.add(lid)
    return out

sem = 0
for slug, ids, kind in rows:
    c = cited(slug)
    if kind == '引':
        assert ids and set(ids) <= c, f'{slug} 标 引 但正文未点名: {set(ids) - c}'
    elif kind == '引+义':
        assert set(ids) - c, f'{slug} 标 引+义 但没有语义补挂'
        sem += len(set(ids) - c)
    elif kind == '义':
        assert ids and not (set(ids) & c), f'{slug} 标 义 但正文已点名'
        sem += len(ids)
    else:
        assert not ids, f'{slug} 无依据却有叶子'

assert len(mapped) == 194 and len(set(leaves) - mapped) == 21
assert len(pairs) == 313 and sem == 65 and mapped_slugs == 77

# 6) 代号双向完整：注册的都被引用，引用的都已注册
body = '\n'.join(lines[:a] + lines[b:])  # 去掉注册表自身
used = set(re.findall(r'\[([A-Z]+)\]', body))
assert set(reg) <= used, f'注册但正文未引用: {sorted(set(reg) - used)}'
assert used <= set(reg), f'正文引用但未注册: {sorted(used - set(reg))}'

print(f'slug_rows={len(rows)} mapped_slugs={mapped_slugs} empty_slugs={len(rows)-mapped_slugs} '
      f'map_pairs={len(pairs)} duplicate_pairs={len(dup)} leaves={len(leaves)} '
      f'leaves_mapped={len(mapped)} unmapped_leaves={len(set(leaves)-mapped)} '
      f'semantic_pairs={sem} codes={len(reg)}')
print('PASS')
PY
```

本次输出（2026-12-19）：

```text
slug_rows=80 mapped_slugs=77 empty_slugs=3 map_pairs=313 duplicate_pairs=0 leaves=215 leaves_mapped=194 unmapped_leaves=21 semantic_pairs=65 codes=44
PASS
```

读法：

- **77 / 80** 而不是 80 / 80：3 个 slug 没有叶子（`Acknowledgement` 法律致谢、`Install-and-Use-VLOOK` 第三方插件、`Text-Snippet` Typora 明确不支持），理由写在 TPT 附录 A.3。
- **313 对**里有 **65 对**是「页面没被任何叶子点名、按语义补挂」（33 个 slug），这部分是判断不是引用；脚本把它单独计数，避免把判断混进事实。
- **21 个叶子**没有文档归宿：P7 全部 11 个性能叶（Typora 文档不公布性能数字）、D-08/D-10/D-11/D-12（Veil 自有主张）、P9-08/P9-09/P6-14/P10-09（文档未载）、P9-04/P10-05（由 29 个 `What's-New-*` 页覆盖，它们不是文档 slug）。

## 2. ICM 对齐

### 2.1 ICM 快照与适用性

- 来源：`https://github.com/RinDig/icm-architect`（MIT），`main`，2026-12-18。
- 快照 SHA-256：`c4f479287905fad458a34f2ed68f21862e1330a241c44c6e5515f60fceaa2937`。
- 判定：**ICM 适合作为「目录即架构」的约束，不适合直接套成产品功能树**。ICM 的原生对象是「一个 workspace 的上下文工厂」，TPT 的对象是「一个竞品的用户可见面」；因此只采纳其不变量，不搬其目录流水线。

### 2.2 直接采纳（来自 ICM）

| ICM 规则 | TPT 落点 | 结果 |
|---|---|---|
| 一个文件夹一个职责 | 一个叶子一个行为契约 | 采纳；见 §3 单一职责检查 |
| catalog 不装书 | 主枝只做路由/计数，验收只在叶子 | 采纳 |
| 每步以 check 结束 | 每叶 `测试夹具`+`视觉规格`/`性能预算` | 采纳；没有 check 不得标 parity |
| 不建空桶/不过度结构化 | 无「杂项/其他」；无插件生态叶 | 采纳；Text-Snippet/VLOOK 明确排除 |
| 一事实一居所 | Typora 行为只写一次，跨叶引 ID | 采纳 |
| 状态在盘上 | `状态` 是唯一验收态 | 采纳 |
| 冷读 walk test | 本报告 §6 的「只看两文件能否答三问」 | 采纳 |
| 闭集 schema | 11 主枝 + D；叶子 13 字段 | 采纳 |
| 引用而非复制 | Veil 只给 `文件:行号`；Typora 只给 slug | 采纳 |
| universe live/leftover/ghost | 折叠进 `状态`+`风险`，不新增字段 | 采纳（本地化） |

### 2.3 本地适配（非 ICM 原样）

| ICM 形态 | TPT 选择 | 理由 |
|---|---|---|
| 11 个编号 stage 文件夹 | 两个 Markdown 文件 + 11 个逻辑主枝 | 交付限定两文件；物理再造目录属过度结构化 |
| `AGENTS.md` 入口 | 不新增 | 避免第二事实源 |
| `CONTEXT.md` 每目录 | 每主枝 1 行路由 | 11 份空壳合同无价值 |
| 每步 <8k tokens | 每叶 ≤120 词、每主枝 ≤1 屏 | 按阅读单位缩放 |
| factory/product 物理分居 | 证据注册表 vs 叶子（逻辑分居） | 同仓库内不复制文档正文 |
| `_tools/index.py` | 一次性命令 + 命令留档 | 本轮禁止新增脚本 |

### 2.4 ICM 四项自检（对 215 叶执行）

| 检查 | 方法 | 结果 |
|---|---|---|
| 单一职责 | 读「单一职责」；两个可独立验收的行为用「和/与」连接即拆 | **通过（有例外）**：P2-04/P2-05 按「块 vs 行/句」拆；P3-01/P3-02 按「ATX vs Setext」拆；P5-15 与 P5-16 按「Word vs 其他办公格式」拆。P7 的性能叶按「场景」而非「函数」定义，属允许的非功能契约。 |
| 重叠 | `id`/`path` 唯一性 + 行为比对 | **通过**：0 重复；已处理 3 处边界（P3-12 解析 vs P3-13 单元格编辑；P1-08 容器 vs P1-09 大纲内容；D-06 版本历史 vs P8 恢复）。 |
| 孤儿 | 每叶有父枝、每枝 ≥1 叶、每叶 ≥1 条 Typora 证据 | **通过**：11 枝 + D 全部非空；0 叶无父；0 叶无 Typora 证据（weak 也算有来源）。 |
| 每叶可验证 | 每叶有夹具（现有或待建）与可观测判据 | **通过（结构）**：215/215 有夹具字段；44 个 missing 叶全部登记了待建夹具或现成验证入口（P9-08 为现有签名 workflow）。**未通过（执行）**：本沙箱无 cargo，0 条夹具在本轮被实际运行。 |

### 2.5 不采纳 ICM 的部分

1. 不建 stage 文件夹/流水线：TPT 是分类，不是生产顺序。
2. 不写 `AGENTS.md`：入口会与 README 争夺事实源。
3. 不引入索引脚本：交付边界只允许两文件。
4. 不把 `universe` 升为字段：维持 13 字段闭集。
5. 不做 Build/Restructure：本轮只读。

## 3. 结构自检细节

- **父节点不承担验收**：P1–P10/D 标题下只有路由句，没有「通过/失败」判定。
- **无「杂项/其他/高级」桶**：全文检索无这些词作为叶子名。
- **证据类型**：Typora 侧 `DOC` 203/203，`CSS` 3 叶（P4-03/P4-04/P4-05 的文档内嵌 CSS），`SCREENSHOT` 0，`HANDS-ON` 0。
- **Veil 证据**：全部给 `文件:行号` 或明确「未实现 + 检索命令」；未用 README 当唯一代码证据（README 只作行为声明）。
- **已知结构性弱点**：
  1. 49 叶 Typora 证据弱（文档未载，标 `UNVERIFIED`），集中在 P1 生命周期、P6 系统行为、P7 性能。
  2. 44 个 missing 叶的夹具是「待建」，不是已存在。
  3. 3 个 Typora 文档页未取得正文（Troubleshooting、Typora-on-macOS/Linux 细节），只按标题映射。
  4. 21 叶没有任何文档 slug 归宿（P7 11、D 4、P9 3、P10 2、P6 1），见 TPT 附录 A.4。
  5. 313 个映射对里 65 对是语义补挂，页面未被任何叶子点名；这部分是判断，脚本只保证它被如实标出。

## 4. 最严重的 20 个缺口

> 排序 = 用户迁移阻断 × 使用频率 × 修复不可替代性。`A` 为发布阻断级，`B` 为显著迁移摩擦。

| # | 叶子 | 缺口 | 级别 | 为什么严重 | 下一步 |
|---|---|---|---|---|---|
| 1 | P9-08 | exe/安装包全部 UNSIGNED | A | SmartScreen 首次运行即拦截；「顶级商业产品」不成立 | 购买 OV/EV 证书 + RFC3161 时间戳 + 跨机验证 |
| 2 | P1-11 | 无文件树 | A | 无法以文件夹为单位工作；Typora 用户第一入口缺失 | 先定 D6（文件夹模型），再做只读树 |
| 3 | P1-13 | 无跨文件全局搜索 | A | 迁移后无法检索多文件；标签检索也无处落地 | 线性扫描首版 + 大小写/整词/正则 |
| 4 | P1-16 | 无文件树文件操作 | A | 新建/重命名/删除/移动全部回到资源管理器 | 与 P1-11 同批；删除进回收站 + 单步撤销 |
| 5 | P1-08 | 侧栏只有大纲，无容器 | A | 文件树/文章列表无落点；版心宽度会被动变化 | 容器化三面板，先定默认面板 |
| 6 | P5-15 | 无 Word (.docx) 导出 | A | 办公场景硬需求；Typora 有参考模板 | 自研最小 OOXML 写入器（不引 Pandoc） |
| 7 | P3-35 | 图片只保证 PNG | A | 真实文档 JPEG/WebP 大量破图 | 扩到 PNG/JPEG/GIF/WebP + 明确失败文案 |
| 8 | P5-01 | 导出格式面只有 HTML/PDF | A | 用户按 Typora 格式表预期落空 | 先补图片/Word，再逐项拍板长尾 |
| 9 | P5-21 | 打印无纸张/页眉页脚选项 | A | 打印是 Typora 核心出口；当前只有基础 GDI | 与 P5-09/P5-10 共用 PDF 选项模型 |
| 10 | P3-06 | 有序列表丢起始号 | A | `3.` 开头的列表渲染从 1 开始，语义错误 | AST 加 `start`，同步 HTML/PDF/Word |
| 11 | P2-04 | 无「删除块/段落」 | A | 高频编辑动作缺失；只能逐字删 | 按块边界删除，一步撤销 |
| 12 | P4-04/P4-07 | 段距 10px、标题层级偏平 | A | 直接决定「像不像 Typora」的审美判断 | 先改视觉契约，再改 token（禁止直接调数值） |
| 13 | P2-23 | 字数只有字数/行/列 | A | 缺字符数/阅读时间/选区计数，写作者会立刻发现 | 增量统计扩展，禁止全量重算 |
| 14 | P4-20 | 3 套语义主题 vs Typora 6 套外观主题 | A | 不是数量问题，是「主题生态」缺位 | 先拍板 D8：外观主题还是只做语义主题 |
| 15 | P2-10 | 无「复制为 Markdown」 | B | `Ctrl+Shift+C` 被代码块复制占用，键位冲突可见 | 先定键位所有权，再实现 |
| 16 | P2-09 | 无「粘贴为纯文本」 | B | 从网页/Word 粘贴无法只要文字 | `Ctrl+Shift+V` 显式分派 |
| 17 | P2-25 | 无快捷键自定义 | B | 迁移用户键位肌肉记忆无法保留 | 键位表与菜单动作同源后开放覆盖 |
| 18 | P5-10/P5-11 | PDF 无页眉页脚/元数据/封面 | B | 正式文档导出不完整 | 变量集 + 元数据 + 纯排版封面 |
| 19 | P5-22 | 无强制/自动分页 | B | 长文打印/PDF 无法控制章节断页 | 分页标记 + H1 自动分页设置 |
| 20 | P3-38 | 无图片文件操作 | B | 删图/移图/重命名仍要回资源管理器 | 默认只删引用，删文件二次确认 |

补充观察（不进前 20）：P4-21/P4-22（自定义 CSS/主题安装）是**感知最强但决策未定**的缺口，若不做必须在发布说明中主动解释；P1-12（文章列表）与 P1-15（最近文件夹）会在文件树落地后自然缓解；P10-01/P10-02（帮助/参考）决定自助率，但不阻断写作。

## 5. Metric Contract（differentiator 的唯一验收口径）

> 仓库此前没有 `Metric Contract` 文档（检索 `Metric Contract|指标合同` 0 命中）。本表是 TPT 定义的 v0，供 D 枝与 P7 共用。状态：`C` = 仅有历史/静态证据，`NOT RUN` = 未执行，`PASS` = 本轮可复算通过。

| ID | 指标 | 目标 | 验证方法 | 当前状态 |
|---|---|---|---|---|
| M1 | 冷启动到可交互 | ≤300ms（门禁 ≤1000ms） | `tools/smoke_launch.ps1` × 10 次取 p95 | C（历史 89.0ms） |
| M2 | 首帧 | ≤100ms | `bench/` 首帧探针 | C（历史 89.0ms） |
| M3 | 击键延迟 | p99 ≤1ms；p99.9 ≤4ms | `bench/keystroke_p99.rs` | C（历史 p99 0.291ms） |
| M4 | 大文档打开 | 1MB ≤150ms；10MB ≤1.5s 首屏 | 固定语料 × 3 次 | NOT RUN |
| M5 | 滚动帧时间 | p95 ≤16.7ms | 混合媒体滚动探针 | C（历史 p95 2.441ms） |
| M6 | 内存 | 空载 ≤80MB；10 万字 ≤120MB；1h 增长 ≤10% | RSS 采样 | C（历史 66.3MB） |
| M7 | 二进制体积 | ≤14MiB | `.github/workflows/release.yml` 资产边界 | C（14.26/14.28MB 两处口径不一致） |
| M8 | 重块渲染 | 单块 p95 ≤16.7ms；Mermaid 缓存命中 ≤10ms | `perf_render_mixed_media` | C（80.1→8.4ms） |
| M9 | 导出耗时 | 1 万字 PDF ≤2s；HTML ≤500ms | 固定文档 × 3 次 | NOT RUN |
| M10 | 长跑/多窗口 | 空闲 CPU ≈0；三窗口 RSS ≤3×+20% | 1h 采样 | NOT RUN |
| M11 | 4K/高刷 | 3840×2160 单帧 ≤16.7ms | 真机帧时间 | NOT RUN |
| M12 | 往返一致 | 未编辑保存字节一致率 100%（含 CRLF/BOM） | 语料往返 diff | C（历史 20/20） |
| M13 | 网络 | 后台请求 0；远程图需显式 opt-in | 真机抓包 1h | NOT RUN |
| M14 | CJK 禁则 | golden 集违例 0 | `view/linebreak.rs` + golden | NOT RUN |
| M15 | PDF 可提取 | 文本可提取率 100%；书签层级正确 | `pdftotext` + 书签断言 | NOT RUN |
| M16 | 崩溃丢失 | ≤2s；恢复成功率 100% | 杀进程 × 10 次 | NOT RUN |
| M17 | 对比度 | 正文 ≥7:1；次要/链接 ≥4.5；网格/边界 ≥3 | `color_lint_tests` 三主题 | C（测试存在，未在本沙箱运行） |
| M18 | 命令覆盖 | 菜单动作命令面板覆盖 100% | 菜单表 vs 候选表 diff | C（静态同源） |
| M19 | 结构预算 | core 依赖 ≤3；GUI/async 0；单文件 ≤1500 行 | `boundary_guard` + clippy | C（静态） |
| M20 | 账号/激活 | 账号 0、激活服务器 0 | 代码/网络审计 | PASS（MIT，无账号） |

**D 枝映射**：D-01→M12；D-02→M1/M7；D-03→M8/M13；D-04→M14；D-05→M9/M15；D-06→M16；D-07→M17；D-08→M18；D-09→M13；D-10→M1/M2/M3/M5/M6；D-11→M19；D-12→M17。12/12 有指标，无「口号型 differentiator」。

## 6. 门禁判定

### 6.1 覆盖门（G1：可见面是否被穷举）

判定：**PASS（结构）/ 证据仅 DOC**

通过依据：

- 80 个文档 slug 全部有处置：77 个挂到叶子，3 个为 `—` 并写明理由（TPT 附录 A.3）；映射对 313、重复 0，脚本可复算（§1.3）。
- 215 叶、0 重复 `id`/`path`、0 孤儿、0「杂项」桶。
- 13/13 字段齐全，215/215 有测试夹具字段与 Typora 证据字段。

保留意见（不构成 FAIL，但必须在 v1 前消除）：

- G1 的 PASS 只表示「文档面被穷举并逐行处置」，**不表示 215 叶都被文档覆盖**：194/215 叶有文档归宿，21 叶没有（P7 11、D 4、P9 3、P10 2、P6 1，逐条见 TPT 附录 A.4）。
- 313 个映射对里 65 对是语义补挂（页面未被任何叶子点名），属判断而非引用；不得当作证据。
- `HANDS-ON=0`、`SCREENSHOT=0`，49 叶证据弱；3 个页面只按标题映射（§3 已披露）。
- Typora 的「文档没写」不等于「没有」，§15 已列 10 条未知。

### 6.2 对齐门（G2：每个 parity 叶是否真的对齐且被验证）

判定：**FAIL**

失败依据：

1. 203 个 parity 叶中只有 93 个 `parity`，46 个 `partial`、44 个 `missing`。
2. 本沙箱无 cargo/rustc（团队环境事实），215 条夹具 **0 条实际执行**；`PASS` 只能来自历史报告，不能算本轮验收。
3. Typora 侧无一次盲测/实机对照；「对齐」目前是静态代码映射，不是行为等价证明。
4. A 层仍有 6 个 missing、14 个 partial（见 §4）。

### 6.3 超越门（G3：differentiator 是否被证明领先）

判定：**NOT RUN**

原因：

- 12 个 D 叶全部绑定 M1–M20，但其中只有 M1/M2/M3/M5/M6/M7/M8/M12/M17/M18/M19/M20 有历史或静态证据；M9/M13/M14/M15/M16 仍为 `NOT RUN`。
- 没有同机 Typora 基线，无法证明「领先」；只能证明「有预算、有测试入口」。
- 超越门不得用功能数量论证；本树也未使用功能数量。

### 6.4 P0 阶段门（发布前）

判定：**FAIL**

阻断项：

1. G2 = FAIL；A 层缺口未清零。
2. P9-08 代码签名未完成（发布硬阻塞）。
3. D1（超越 Typora 的验收定义）、D2（默认行高/段距）、D3（字体托管）、D6（文件夹模型）未拍板。
4. 无正版 Typora 实机对照，无法完成「审美超越」的盲测。

## 7. Non-goal 清单

### 7.1 已决（有仓库/用户依据）

| 叶子 | 决策 | 依据 |
|---|---|---|
| P2-22 拼写检查 | 不做 | `README.md:126-138` 明确列为 non-goal |
| P3-17 表格合并/拆分 | 不做 | `README.md:126-138`（GFM 往返优先） |
| P5-14 PDF via Pandoc | 不做 | 单文件/零运行时约束 |
| P5-16 ODT/RTF/ePub/LaTeX | 不做 | 同上 |
| P5-17 Wiki/rst/Textile/OPML/RevealJS | 不做 | 同上 |
| P5-19 自定义导出命令 | 不做 | 任意代码执行面，违背安全边界 |
| P6-13 代理 | 不做 | 直连 + peer 校验（`http.rs:523-525`） |
| P6-14 自动更新 | 不做 | `README` 无后台更新；手动检查 |
| P9-06 商业许可/激活 | 不做 | MIT，无账号/激活 |
| P9-12 macOS | P3 前不做 | 用户路线：Win11 → Linux → 其他 |
| P10-09 无障碍 | 不做 | 用户明确「不做无障碍」 |
| P2-21 子项「整词」 | 不做 | README 已记录用 `\b` 替代（叶子本身仍 partial） |

### 7.2 待拍板（必须由用户选择，本文不代替决策）

| 叶子 | 选项 | 推荐 | 代价 |
|---|---|---|---|
| P3-37 图床上传 | A 不做 / B 显式上传（用户配置端点） | **A**（与零网络承诺一致） | 失去「一键发博客」人群 |
| P3-43 媒体播放 | A 不做 / B 系统播放器打开 | **B**（不做内嵌 WebView） | 视频不能内嵌预览 |
| P3-44 RTL | A 不做 / B 段落级方向 | **A**（Win11 首发） | 阿拉伯语/希伯来语用户不可用 |
| P3-45 严格模式 | A 不做 / B 双解析器 | **A**（D-01 优先） | 与 Typora 严格模式有行为差异 |
| P4-21 自定义 CSS | A 不做 / B 受限样式 DSL | **A**（自绘契约） | 失去主题生态与审美玩家 |
| P4-22 主题安装 | A 不做 / B 随 P4-21 | **A**（依赖 P4-21） | 同上 |
| P5-18 Markdown 重格式化 | A 不做 / B 仅导出新文件 | **B**（不改源码） | 多一个格式转换入口 |
| P6-18 外部搜索服务 | A 不做 / B `https` 白名单 | **A**（低价值 + 注入面） | 少一个右键项 |

> 这些不是「功能债」，是产品边界。未拍板前，覆盖报告不得把它们算作 missing 来驱动开发。

## 8. 证据与结论分级

### 8.1 已验证（本轮可复算）

- 树文件存在，215 叶，13/13 字段，0 重复，0 孤儿。
- 80 个 Typora 文档 slug 已逐行枚举并给出处置（77 挂叶子、3 有书面理由）；313 个映射对、0 重复，可由 §1.3 脚本复算。
- 194/215 叶被至少一个文档 slug 引用；其余 21 叶在 TPT 附录 A.4 逐条给原因。
- 44 个 DOC 代号全部被正文引用，无悬空代号；引用的代号全部在 §0.2 注册。
- Veil 侧代码引用均可在仓库定位（静态阅读）；`7ca5f82` 为基线。
- ICM 仓库可下载，快照哈希已记录；采纳/不采纳规则可逐条追溯。
- 沙箱无 cargo/rustc，因此「测试未运行」本身是已验证事实。

### 8.2 推断（合理但未实测）

- 各叶 `状态`（parity/partial/missing）来自代码阅读与 README，不代表运行时行为等价。
- §4 的严重度排序、§7.2 的推荐，均为产品判断。
- Typora 的默认行高/段距/标题比值来自文档 CSS 示例，不是主题原文件。

### 8.3 未验证（不得对外宣称）

- Typora 版本号、签名、安装体积、实机手感、IME、打印对话框。
- Veil 在 4K/120Hz、网络盘、企业代理、只读介质上的行为。
- 所有 M1–M19 指标的本轮实测（除 M20 的静态事实）。
- 「超越 Typora」本身：G3 = NOT RUN。

## 9. 复算命令

> slug 映射口径（slug 行数、映射对、未引用叶子、重复映射、代号双向完整）只在 §1.3 的脚本里定义，不在这里重复一份。

```bash
# 叶子总数（P + D）
grep -c '^### [PD][0-9]*-[0-9]*' docs/parity/typora-parity-tree.md

# 分状态
for s in parity partial missing non-goal differentiator; do
  printf '%s=' "$s"; grep -c "^- \*\*状态\*\*: $s" docs/parity/typora-parity-tree.md
done

# 分主枝
for b in P1 P2 P3 P4 P5 P6 P7 P8 P9 P10 D; do
  printf '%s=' "$b"; grep -c "^### $b-" docs/parity/typora-parity-tree.md
done

# 分层
for t in A B C; do
  printf '%s=' "$t"; grep -c "^### P[0-9]*-[0-9]* · $t ·" docs/parity/typora-parity-tree.md
done

# 字段完整性（每个都应为 215）
for f in id path 单一职责 用户可见行为 'Typora 证据' 'Veil 当前' 目标 状态 测试夹具 视觉规格 性能预算 负责人 风险; do
  printf '%s=' "$f"; grep -c "^- \*\*$f\*\*:" docs/parity/typora-parity-tree.md
done

# 重复 id/path（应输出 0）
grep '^- \*\*id\*\*:' docs/parity/typora-parity-tree.md | sort | uniq -d | wc -l
grep '^- \*\*path\*\*:' docs/parity/typora-parity-tree.md | sort | uniq -d | wc -l
```

## 10. 冷读测试（ICM walk test）

只给一个陌生人这两个文件，问三个问题：

1. **「Typora 的文件树在哪一叶？」** → P1-11；path `product-modes/03-navigation/file-tree`；状态 missing；缺口在 §4 #2。
2. **「Veil 的版本历史算 parity 还是 differentiator？」** → D-06；Typora Windows 明确无版本控制（[VC]）；不进 parity。
3. **「现在能不能说超越 Typora？」** → 不能；G3 = NOT RUN，M1–M19 未实测，且无同机 Typora 基线。

三问均可在两次跳转内回答，无「去翻源码才知道」的叶子。

## 11. 结论

- 本树**可以作为 P0 的 parity 审计底稿**：80 个官方文档 slug 逐行枚举（77 有叶子、3 有书面理由），215 个可验收叶子、13 字段、0 重复、0 空桶，口径可由 §1.3 脚本复算。
- 覆盖的真实数字是 **194/215 叶有文档归宿、313 个映射对、21 叶无文档归宿**；不是「80/80 全覆盖」。65 对语义补挂必须当作判断，不得当作证据。
- 本树**不能作为「已对齐/已超越」的证据**：G2 = FAIL，G3 = NOT RUN；A 层仍有 20 个 partial/missing。
- 最优先的三件事不是加功能，而是：**签名（P9-08）→ 文件树/全局搜索/文件操作（P1-11/13/16）→ 视觉默认值（P4-03/P4-04/P4-07）**。
- 需要用户拍板的 8 个 non-goal（§7.2）应在 P0 结束前给出结论；否则「缺不漏」会退化成「什么都想做」。
