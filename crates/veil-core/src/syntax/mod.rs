//! 块级增量解析 + inline 解析。
//!
//! 块级 v0 子集：ATX 标题 / 围栏代码块 / 数学块（pandoc 风格 `$$`）/ GFM 表格 /
//! 列表项 / 引用块 / 分隔线 / 段落（GFM 其余块留待后续增量）。
//! 脏块重同步规则（定义文档反例 1 的落地）：
//! 从脏区所在块起点重扫，向后扩展，直至扫描出的块边界与既有块（平移后）
//! 在「起始行 + 种类」上重新对齐；对齐点之后的旧块整体保留（id 不变）。
//! 围栏代码块吞咽、setext、表格头等向后/向前污染由此规则统一覆盖。
//!
//! inline v0 子集：`**`、`*`、`` ` ``、`[text](url)`、`![alt](url)`、`$math$`，
//! 语义取舍逐条列于 `inline` 模块注释块并钉在测试上。

mod block;
mod helpers;
mod inline;
mod lines;
mod model;
mod types;

#[cfg(test)]
mod tests;

use std::hash::{Hash, Hasher};

pub use block::{list_signature, set_image_alt_fallback, split_row as split_table_row, task_span};
pub(crate) use model::Block;
pub use model::{
    block_html_tag_allowed, sanitize_style, should_strip_html, AdmonitionType, BlockContainer,
    BlockId, BlockKind, Callout, CellAlign, HtmlAttrs, HtmlStyle, HtmlTag, ImageAlign, InlineKind,
    InlineNode, Table, TableCell, HTML_BLOCK_TAGS, HTML_INLINE_WHITELIST,
};

pub(crate) use helpers::parse_inline_fragment;
pub use helpers::{block_is_image_only, image_standalone, standalone_image_caption};
pub use types::{emphasis_spans, EmphasisSpan};

use crate::buffer::Buffer;
use crate::callouts::CalloutRegistry;
use crate::range::Range;
use block::{
    fence_close, fence_open, heading_content_span, is_thematic_break, line_text, list_mark,
    normalize_label, parse_delim_row, parse_footnote_def, parse_link_ref_def, parse_table_cells,
    quote_link_ref_defs, scan_blocks_meta, scan_next_meta, strip_container_line, visible_text,
    RefMap, ScannedBlock,
};
use helpers::{callout_marker_name, collect_footnote_refs, quote_inlines};
use inline::parse_inlines;
use lines::{block_byte_range, table_line_content};

pub(crate) struct Syntax {
    blocks: Vec<Block>,
    next_id: u64,
    /// 文档级链接引用表（0c P0-1）：规范化 label → (dest, title) 绝对区间。
    /// 派生数据：new/reparse 后由 LinkRefDef 块按需重建，不持久化、不进撤销栈。
    /// 重建条件见 `reparse`：只有定义本身被编辑、或被增删/平移时才重建（区间必须
    /// 跟随字节位移）；纯定义之后的编辑不触碰本表。
    refs: RefMap,
    /// 引用表语义代次：规范化 label → dest/title **文本** 的确定性哈希，与定义所在
    /// 字节区间无关。行内解析（`[x][r]` / shortcut `[r]` / 图片引用）与表格单元格
    /// 解析都以 `refs` 为输入，故定义内容变化会改变这些块的渲染结果，即使它们的
    /// 块结构与 BlockId 完全不变。视图层把本代次纳入布局基础键，保证「改定义 →
    /// 依赖它的块全部重排」，不依赖 `dirty_blocks`（后者只承诺块结构）。
    ref_epoch: u64,
    /// 派生脚注编号表：id → 编号（1 起）。new/reparse 后按需全量重算（出现 `[^`
    /// 或已有脚注时），不持久化、不进撤销栈；视图侧以 `footnote_epoch` 摘要参与
    /// 布局缓存键，保证文首新增引用后文末脚注块编号失效重排。
    footnote_numbers: std::collections::HashMap<String, usize>,
    /// 编号顺序的 id 列表（下标 + 1 = 编号），供视图按序渲染脚注区。
    footnote_ids: Vec<String>,
    /// 脚注编号代次：`footnote_ids` 顺序与编号的确定性哈希，随 `build_footnotes`
    /// 一次算好。视图布局缓存键直接读它，避免每帧克隆/哈希整张 id 表。
    footnote_epoch: u64,
    /// 脚注定义表：id → 首个定义的首行内容区间（重复定义 first wins）。
    /// 仅用于视图取定义内容；编号与它无关（未被引用的定义不占号）。
    footnote_defs: std::collections::HashMap<String, Range>,
    /// BlockId → blocks 内索引（new/reparse 后重建，O(1) 查表替代 iter().find）。
    id_index: std::collections::HashMap<BlockId, usize>,
    /// 最近一次 `reparse` 实际扫描的行跨度（只读观测值，不参与解析语义）。
    last_rescan_lines: usize,
    /// 自定义 Callout 表（`callouts.json`）：解析期把 `> [!NAME]` 引用块
    /// 分类为 `BlockKind::Callout`。空表时仅五种内置 GFM Alerts 生效。
    callouts: CalloutRegistry,
}

/// 引用表语义代次：逐条哈希「规范化 label + dest 文本 + title 文本」，再按条目
/// XOR 折叠（与 `HashMap` 迭代顺序无关）；空表为 0，非空表避免折叠为 0。
///
/// 为什么不含字节区间：在定义之前插入任何字符都会平移区间，但解析语义不变；
/// 若区间参与代次，定义上方的每次击键都会让全文布局失配（退化为全量重排）。
/// 反之，label 集合或 dest/title 文本变化（新增/删除定义、改 URL/title）会改变
/// 行内解析结果，代次必须变化。
fn refs_epoch(refs: &RefMap, buf: &Buffer) -> u64 {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0000_0100_0000_01b3;

    fn feed(mut h: u64, s: &str) -> u64 {
        for b in s.as_bytes() {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0000_0100_0000_01b3);
        }
        h
    }

    let mut acc = 0u64;
    for (label, (dest, title)) in refs {
        let mut h = feed(OFFSET, label);
        // label/dest 边界与 dest/title 存在性都要编码，避免拼接歧义
        h = (h ^ 0xFF).wrapping_mul(PRIME);
        h = feed(h, &buf.slice(dest.start, dest.end));
        if let Some(t) = title {
            h = (h ^ 0x01).wrapping_mul(PRIME);
            h = feed(h, &buf.slice(t.start, t.end));
        } else {
            h = h.wrapping_mul(PRIME);
        }
        acc ^= h.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    if acc == 0 && !refs.is_empty() {
        1
    } else {
        acc
    }
}

impl Syntax {
    pub fn new(buf: &Buffer) -> Self {
        Self::new_with_callouts(buf, &CalloutRegistry::default())
    }

    /// 带自定义 Callout 表的构造入口（产品层从 `callouts.json` 注入）。
    pub fn new_with_callouts(buf: &Buffer, callouts: &CalloutRegistry) -> Self {
        let mut syntax = Syntax {
            blocks: Vec::new(),
            next_id: 0,
            refs: RefMap::new(),
            ref_epoch: 0,
            footnote_numbers: std::collections::HashMap::new(),
            footnote_ids: Vec::new(),
            footnote_epoch: 0,
            footnote_defs: std::collections::HashMap::new(),
            id_index: std::collections::HashMap::new(),
            last_rescan_lines: 0,
            callouts: callouts.clone(),
        };
        let raw = scan_blocks_meta(buf, 0, buf.line_count());
        syntax.blocks = raw
            .into_iter()
            .map(|b| {
                let kind = syntax.classify_callout(buf, b.kind, b.start);
                syntax.fresh_block(buf, kind, b.start, b.end, b.container, b.table_lines)
            })
            .collect();
        syntax.build_refs(buf);
        // 先建 id 索引：build_footnotes 经 `inlines` 查块，依赖索引已就绪。
        syntax.rebuild_id_index();
        syntax.build_footnotes(buf);
        syntax
    }

    /// 引用块首行 `> [!NAME]` → 配置里定义的自定义 Callout；未配置的名字
    /// 保持 `BlockQuote`（视图层负责隐藏裸标记文本）。
    fn classify_callout(&self, buf: &Buffer, kind: BlockKind, start_line: usize) -> BlockKind {
        if kind != BlockKind::BlockQuote {
            return kind;
        }
        let line = line_text(buf, start_line);
        let Some(name) = callout_marker_name(&line) else {
            return kind;
        };
        match self.callouts.get(&name) {
            Some(c) => BlockKind::Callout(c.clone()),
            None => kind,
        }
    }

    /// 重建引用表：遍历 LinkRefDef 块解析定义文本（first wins）；引用块内部经
    /// 容器剥离后同样扫描（CommonMark：容器内定义对全文档可见，Example 218）。
    /// O(块数) + O(定义数)，击键热路径可接受（定义块稀少；普通块不触碰文本）。
    fn build_refs(&mut self, buf: &Buffer) {
        self.refs.clear();
        for b in &self.blocks {
            if !matches!(b.kind, BlockKind::LinkRefDef | BlockKind::BlockQuote) {
                continue;
            }
            let start = buf.offset_of_line(b.start_line);
            let end = if b.end_line < buf.line_count() {
                buf.offset_of_line(b.end_line)
            } else {
                buf.len()
            };
            let text = buf.slice(start, end);
            if b.kind == BlockKind::BlockQuote {
                for (label, dest, title) in quote_link_ref_defs(&text, start) {
                    self.refs.entry(label).or_insert((dest, title));
                }
                continue;
            }
            let Some(ast) = parse_link_ref_def(&text, start) else {
                continue; // 防御：块种类与解析同源，不应失败
            };
            let label = normalize_label(&buf.slice(ast.label.start, ast.label.end));
            self.refs.entry(label).or_insert((ast.dest, ast.title));
        }
        self.ref_epoch = refs_epoch(&self.refs, buf);
    }

    /// 链接引用表语义代次（label 集合与 dest/title 文本的确定性哈希）；空表为 0。
    /// 仅当解析语义可能变化时改变，字节区间平移不改变它。
    pub fn ref_epoch(&self) -> u64 {
        self.ref_epoch
    }

    /// 重建脚注派生表（与 `build_refs` 同点位、同生命周期）：
    /// - `footnote_numbers` / `footnote_ids`：按**文档顺序首次引用**从 1 递增；
    ///   同 id 重复引用同号，未被引用的定义不占号。
    /// - `footnote_defs`：id → 首个定义内容区间（重复定义 first wins）。
    ///
    /// 全量重算的代价是逐块 inline 解析；为守住击键热路径，块文本不含 `[^` 时
    /// 直接跳过（脚注在普通文档里稀疏），不改变语义。
    fn build_footnotes(&mut self, buf: &Buffer) {
        self.footnote_numbers.clear();
        self.footnote_ids.clear();
        self.footnote_defs.clear();
        for i in 0..self.blocks.len() {
            let (kind, start_line, end_line) = {
                let b = &self.blocks[i];
                (b.kind.clone(), b.start_line, b.end_line)
            };
            if kind == BlockKind::FootnoteDef {
                let line = line_text(buf, start_line);
                let base = buf.offset_of_line(start_line);
                if let Some((id_range, content)) = parse_footnote_def(&line, base) {
                    let id = buf.slice(id_range.start, id_range.end);
                    self.footnote_defs.entry(id).or_insert(content);
                }
                continue;
            }
            if kind.has_no_inlines() {
                continue;
            }
            let start = buf.offset_of_line(start_line);
            let end = if end_line < buf.line_count() {
                buf.offset_of_line(end_line)
            } else {
                buf.len()
            };
            if !buf.slice(start, end).contains("[^") {
                continue;
            }
            let block_id = self.blocks[i].id;
            let Some(nodes) = self.inlines(buf, block_id) else {
                continue;
            };
            collect_footnote_refs(
                &nodes,
                buf,
                &mut self.footnote_numbers,
                &mut self.footnote_ids,
            );
        }
        // 编号代次在这里一次算好：视图侧每帧都要它，不能每帧重扫整张 id 表。
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.footnote_ids.len().hash(&mut h);
        for (i, id) in self.footnote_ids.iter().enumerate() {
            id.hash(&mut h);
            (i + 1).hash(&mut h);
        }
        self.footnote_epoch = h.finish();
    }

    /// 脚注编号代次（顺序与编号的确定性哈希）；无脚注时为固定值。
    pub fn footnote_epoch(&self) -> u64 {
        self.footnote_epoch
    }

    /// 脚注编号（1 起）；未引用/未知 id 返回 None。
    pub fn footnote_number(&self, id: &str) -> Option<usize> {
        self.footnote_numbers.get(id).copied()
    }

    /// 已编号脚注 id（文档顺序，下标 + 1 = 编号）。
    pub fn footnote_ids(&self) -> &[String] {
        &self.footnote_ids
    }

    /// 脚注首个定义的首行内容区间（绝对字节偏移）；无定义返回 None。
    pub fn footnote_definition(&self, id: &str) -> Option<Range> {
        self.footnote_defs.get(id).copied()
    }

    /// 重建 BlockId → blocks 索引 HashMap（每次 new/reparse 后调用）。
    fn rebuild_id_index(&mut self) {
        self.id_index.clear();
        for (i, b) in self.blocks.iter().enumerate() {
            self.id_index.insert(b.id, i);
        }
    }

    /// O(1) 按 BlockId 查块引用（内部 helper，替代 iter().find）。
    fn get_block(&self, id: BlockId) -> Option<&Block> {
        let idx = self.id_index.get(&id)?;
        self.blocks.get(*idx)
    }

    /// 块 id 是否仍存活（O(1)）。
    pub fn contains_block(&self, id: BlockId) -> bool {
        self.id_index.contains_key(&id)
    }

    /// 块在文档中的序号（O(1)）。
    pub fn block_position(&self, id: BlockId) -> Option<usize> {
        self.id_index.get(&id).copied()
    }

    pub fn blocks(&self) -> &[Block] {
        &self.blocks
    }

    /// 最近一次 `reparse` 实际扫描的行跨度（只读观测值，不影响解析结果）。
    /// 口径：重扫起点（含向前扩展/列表区域回走后的 `scan_from`）到扫描终止行（不含）；
    /// 命中旧块对齐而提前收尾时，对齐行自身不计入。全量首扫（`new`）记 0。
    pub fn last_rescan_lines(&self) -> usize {
        self.last_rescan_lines
    }

    /// 某块的 inline 节点（绝对字节偏移）。派生数据：访问时按块当前文本即时解析，
    /// 不持久化、不进撤销栈——块区间由 reparse 维护，故编辑后查询恒正确。
    /// FencedCode/IndentedCode/Math/Table/ThematicBreak 恒为空（无 inline）；未知 id 返回 None。
    /// 列表/引用仅解析标记（`- ` / `> `）之后的内容，标记本身不得被 inline 误认。
    pub fn inlines(&self, buf: &Buffer, block: BlockId) -> Option<Vec<InlineNode>> {
        self.inlines_within(buf, block, usize::MAX)
    }

    /// `inlines` 的前缀版本：只解析块首起 `max_bytes` 以内的 inline 节点（绝对偏移）。
    /// 排版只消费可渲染前缀（超限块仅排前缀），调用方据此避免每次击键解析整块
    /// 10 MB 文本；命中范围之外的节点本就不会进入排版，语义不变。
    pub fn inlines_within(
        &self,
        buf: &Buffer,
        block: BlockId,
        max_bytes: usize,
    ) -> Option<Vec<InlineNode>> {
        let b = self.get_block(block)?;
        if b.kind.has_no_inlines() {
            return Some(Vec::new());
        }
        let start = buf.offset_of_line(b.start_line);
        let block_end = if b.end_line < buf.line_count() {
            buf.offset_of_line(b.end_line)
        } else {
            buf.len()
        };
        let mut end = start.saturating_add(max_bytes).min(block_end);
        while end > start && !buf.is_char_boundary(end) {
            end -= 1;
        }
        let truncated = end < block_end;
        let text = buf.slice(start, end);
        Some(match b.kind {
            BlockKind::ListItem { .. } => {
                let cs = list_mark(&text).map(|m| m.content_start).unwrap_or(0);
                // 项内围栏代码不解析 inline（0c P0-3：多行项可含围栏，v0 规则同
                // 区域扫描器——闭合围栏任意缩进）；首行跳过标记，续行整行解析。
                let mut out = Vec::new();
                let mut in_fence: Option<(u8, usize)> = None;
                let mut off = 0usize;
                for (idx, line) in text.split_inclusive('\n').enumerate() {
                    let skip = if idx == 0 { cs.min(line.len()) } else { 0 };
                    let seg = &line[skip..];
                    let t = seg.trim_start();
                    if let Some((ch, len)) = in_fence {
                        if fence_close(t, ch, len) {
                            in_fence = None;
                        }
                    } else if let Some((ch, len, _)) = fence_open(t) {
                        in_fence = Some((ch, len));
                    } else if is_thematic_break(t) {
                        // 项内分隔线（Example 61）：无 inline
                    } else {
                        out.extend(parse_inlines(seg, start + off + skip, &self.refs));
                    }
                    off += line.len();
                }
                out
            }
            BlockKind::BlockQuote | BlockKind::Callout(_) => {
                quote_inlines(&text, start, &self.refs)
            }
            // Setext：inline 仅解析内容行，下划线行不参与（0c P0-2）
            BlockKind::SetextHeading(_) => {
                if truncated {
                    // 前缀不含下划线行：按普通行内容解析，避免为取末行再切整块。
                    parse_inlines(&text, start, &self.refs)
                } else {
                    let ul = buf.offset_of_line(b.end_line - 1);
                    parse_inlines(&buf.slice(start, ul), start, &self.refs)
                }
            }
            _ => parse_inlines(&text, start, &self.refs),
        })
    }

    fn fresh_block(
        &mut self,
        buf: &Buffer,
        kind: BlockKind,
        start_line: usize,
        end_line: usize,
        container: BlockContainer,
        table_lines: Option<usize>,
    ) -> Block {
        let id = BlockId(self.next_id);
        self.next_id += 1;
        Block {
            id,
            kind,
            start_line,
            end_line,
            range: block_byte_range(buf, start_line, end_line),
            container,
            table_lines,
        }
    }

    /// 数学块的 TeX 源码（视图渲染/导出的输入）：多行剥开闭标记行，单行剥两侧 `$$`；
    /// 中间行原样保留（含空行，`\r` 随 lines() 剥除）。非数学块/未知 id 返回 None。
    pub fn math_source(&self, buf: &Buffer, block: BlockId) -> Option<String> {
        let b = self.get_block(block)?;
        if b.kind != BlockKind::Math {
            return None;
        }
        let start = buf.offset_of_line(b.start_line);
        let end = if b.end_line < buf.line_count() {
            buf.offset_of_line(b.end_line)
        } else {
            buf.len()
        };
        let text = buf.slice(start, end);
        if b.end_line == b.start_line + 1 {
            // 单行 `$$x$$`：trim 去行尾空白/换行后剥两侧标记
            let t = text.trim();
            if t.len() <= 4 {
                // 文末裸 `$$`（无尾随换行）被识别为单行 Math：无内容可剥，返回空公式
                return Some(String::new());
            }
            return Some(t[2..t.len() - 2].to_string());
        }
        let mut lines = text.lines();
        lines.next(); // 开标记行
        let mut body: Vec<&str> = lines.collect();
        if body.last().is_some_and(|l| l.trim() == "$$") {
            body.pop(); // 闭标记行（未闭合时无此行，全为内容）
        }
        Some(body.join("\n"))
    }

    /// 围栏代码块的 lang + body（剥掉开/闭围栏行）。非围栏块/未知 id 返回 None。
    /// body 不含开/闭 ``` 行，适合直接喂给语法高亮或 mermaid.live 预览。
    pub fn fenced_code_source(
        &self,
        buf: &Buffer,
        block: BlockId,
    ) -> Option<(Option<String>, String)> {
        let b = self.get_block(block)?;
        let lang = match &b.kind {
            BlockKind::FencedCode(l) => l.clone(),
            BlockKind::Mermaid => Some("mermaid".to_string()),
            _ => return None,
        };
        let start = buf.offset_of_line(b.start_line);
        let end = if b.end_line < buf.line_count() {
            buf.offset_of_line(b.end_line)
        } else {
            buf.len()
        };
        let text = buf.slice(start, end);
        let mut lines = text.lines();
        lines.next(); // 开围栏行（```mermaid）
                      // 容器内代码块的每行带容器前缀（`>` / 列表缩进）；逐行剥离后才是正文。
                      // 顶层块容器为默认值，剥离函数原样返回，不改变既有行为。
        let mut body: Vec<String> = lines
            .map(|l| strip_container_line(l, b.container, false).to_string())
            .collect();
        // 闭围栏行（```）只有 trim 后才等于 ```，未闭合围栏不会被吞进来
        if let Some(last) = body.last() {
            let trimmed = last.trim_start_matches([' ', '\t']);
            let is_fence = (trimmed.starts_with("```") && !trimmed[3..].contains('`'))
                || (trimmed.starts_with("~~~") && !trimmed[3..].contains('~'));
            if is_fence {
                body.pop();
            }
        }
        Some((lang, body.join("\n")))
    }

    /// 表格派生数据：表头/表体单元格与列对齐。非表格块/未知 id 返回 None。
    /// 单元格文本为「剥除 inline 标记后的可见文本」；区间为 trim 后的内容区间
    /// （绝对字节偏移）。表体行按列数补空/截断（GFM 行为）。
    /// 列数硬上限 128、总行数硬上限 512——超限截断降级不崩溃。
    const MAX_TABLE_COLS: usize = 128;
    const MAX_TABLE_ROWS: usize = 512;

    pub fn table(&self, buf: &Buffer, block: BlockId) -> Option<Table> {
        let b = self.get_block(block)?;
        if b.kind != BlockKind::Table {
            return None;
        }
        let table_lines = b.table_lines.unwrap_or(b.end_line - b.start_line);
        if table_lines < 2 {
            return None;
        }
        let delim_line = line_text(buf, b.start_line + 1);
        let (_, delim_src) = table_line_content(&delim_line, b.container);
        let mut aligns = parse_delim_row(delim_src)?;
        // 列数硬上限截断
        if aligns.len() > Self::MAX_TABLE_COLS {
            aligns.truncate(Self::MAX_TABLE_COLS);
        }
        let head_line = line_text(buf, b.start_line);
        let (head_off, head_src) = table_line_content(&head_line, b.container);
        let header_line_off = buf.offset_of_line(b.start_line);
        let header = parse_table_cells(
            head_src,
            header_line_off + head_off,
            aligns.len(),
            &self.refs,
        );
        let total_body = table_lines.saturating_sub(2);
        let capped_body = total_body.min(Self::MAX_TABLE_ROWS);
        let mut rows = Vec::with_capacity(capped_body);
        for line in b.start_line + 2..(b.start_line + 2 + capped_body) {
            let off = buf.offset_of_line(line);
            let line_text = line_text(buf, line);
            let (content_off, content) = table_line_content(&line_text, b.container);
            rows.push(parse_table_cells(
                content,
                off + content_off,
                aligns.len(),
                &self.refs,
            ));
        }
        Some(Table {
            aligns,
            header,
            rows,
        })
    }

    /// 表格实际字节区间（Details 内表格的块区间可能吞入尾部闭标签行）。
    pub fn table_span(&self, buf: &Buffer, block: BlockId) -> Option<Range> {
        let b = self.get_block(block)?;
        if b.kind != BlockKind::Table {
            return None;
        }
        let lines = b.table_lines.unwrap_or(b.end_line - b.start_line);
        let end_line = (b.start_line + lines).min(b.end_line);
        Some(block_byte_range(buf, b.start_line, end_line))
    }

    /// 块的容器上下文（仅表格块可能非默认）。
    pub fn block_container(&self, block: BlockId) -> BlockContainer {
        self.get_block(block)
            .map_or_else(BlockContainer::default, |b| b.container)
    }

    /// 标题块派生数据：(级别, 可见文本)。ATX 标记/闭合序列与 inline 标记均剥除
    /// （`## **B**` → `B`）；Setext 取内容行（末行下划线除外）。非标题块/未知 id
    /// 返回 None（大纲面板的数据来源）。
    pub fn heading(&self, buf: &Buffer, block: BlockId) -> Option<(u8, String)> {
        let b = self.get_block(block)?;
        match b.kind {
            BlockKind::AtxHeading(level) => {
                let line = line_text(buf, b.start_line);
                let (cs, ce) = heading_content_span(&line)?;
                let line_off = buf.offset_of_line(b.start_line);
                let content = &line[cs..ce];
                let nodes = parse_inlines(content, line_off + cs, &self.refs);
                Some((
                    level,
                    visible_text(content, &nodes, line_off + cs)
                        .trim()
                        .to_string(),
                ))
            }
            BlockKind::SetextHeading(level) => {
                // 内容 = 除末行（下划线）外的全部行；行间换行保留（HTML 渲染为软换行）
                let start = buf.offset_of_line(b.start_line);
                let ul = buf.offset_of_line(b.end_line - 1);
                let content = buf.slice(start, ul);
                let nodes = parse_inlines(&content, start, &self.refs);
                Some((
                    level,
                    visible_text(&content, &nodes, start).trim().to_string(),
                ))
            }
            _ => None,
        }
    }

    /// 编辑后重解析。`edit_start_line`/`old_end_line` 基于旧文档行号，
    /// `new_end_line` 基于新文档。返回脏块 id（视图据此失效缓存）。
    pub fn reparse(
        &mut self,
        buf: &Buffer,
        edit_start_line: usize,
        old_end_line: usize,
        new_end_line: usize,
    ) -> Vec<BlockId> {
        let delta = new_end_line as isize - old_end_line as isize;
        // 前缀：完全在脏区之前的块不动（含 id）
        let mut bi = self
            .blocks
            .iter()
            .position(|b| edit_start_line < b.end_line)
            .unwrap_or(self.blocks.len());
        // 向前扩展：编辑起点落在块间空白或全文末尾时，前块可能向下生长
        // （段落合并），且空白区新增内容本身必须进入重扫——否则新内容
        // 对块结构不可见（tests/core.rs「reparse 向前扩展边界」组钉死）。
        // 同时：编辑起点正好落在当前块首行时，前块也可能向下生长合并进
        // 当前块（删列表/引用标记、给段落首行加缩进）——旧条件 `<` 漏掉
        // 这一族反例（Commit 1-3 钉住 A/B/C 三类）。
        if bi == self.blocks.len() {
            bi = bi.saturating_sub(1);
        } else if edit_start_line <= self.blocks[bi].start_line && bi > 0 {
            bi -= 1;
        }
        // 列表区域回走（0c P0-3）：编辑点落入列表区域（前块同为列表项且间隔全是
        // 空行）时，区域扫描以整片列表为单元，必须回到区域起点重扫——否则空行
        // 增删导致的续行归属/嵌套关系变化对重扫不可见。
        while bi > 0
            && bi < self.blocks.len()
            && matches!(self.blocks[bi].kind, BlockKind::ListItem { .. })
            && matches!(self.blocks[bi - 1].kind, BlockKind::ListItem { .. })
            && (self.blocks[bi - 1].end_line..self.blocks[bi].start_line)
                .all(|l| line_text(buf, l).trim().is_empty())
        {
            bi -= 1;
        }
        // details 子块回走（B3）：子块是独立块，但其容器上下文由所属 Details 头块
        // 的扫描产物给出。编辑点落在子块 / 闭标签行 / 组内空行时，必须回到最外层
        // Details 头块重扫，否则子块会丢掉 `details_depth` 归属、闭标签行也会
        // 被当成正文重新解析。
        if bi > 0 && bi < self.blocks.len() {
            // 编辑点正好在闭标签行（不属于任何块）：回退到其前的末个子块。
            if self.blocks[bi - 1].container.details_depth > 0
                && edit_start_line >= self.blocks[bi - 1].end_line
                && edit_start_line <= self.blocks[bi].start_line
            {
                bi -= 1;
            }
        }
        bi = self.details_root_index(bi);
        let scan_from = if bi < self.blocks.len() {
            self.blocks[bi].start_line.min(edit_start_line)
        } else {
            edit_start_line
        };
        let total = buf.line_count();

        // 重扫：超过新区后，遇到与旧块（平移后）对齐且同种的边界即停，
        // 其后的旧块整体平移保留——这是「干净块不动」承诺的实现。
        // 扫描单元为 scan_next：列表区域整体产出（0c P0-3）。
        let mut produced: Vec<ScannedBlock> = Vec::new();
        let mut suffix_start: Option<usize> = None;
        let mut line = scan_from;
        while line < total {
            if line_text(buf, line).trim().is_empty() {
                line += 1;
                continue;
            }
            let (mut v, consumed) = scan_next_meta(buf, line, total);
            // 先把块扫出来再比对，避免为校验额外扫一遍（旧写法在此处再调
            // scan_next 会退化为 O(n²)）。起始行 + 种类 + **结束行**三者都平移
            // 对齐才算「干净块」；只比起始行与种类时，块边界变化（内容已改，
            // 但首行恰好对齐）仍会复用旧 BlockId，派生缓存于是命中陈旧布局。
            if line > new_end_line {
                if let Some(k) = (bi..self.blocks.len()).find(|&k| {
                    let shifted = self.blocks[k].start_line as isize + delta;
                    shifted >= 0 && shifted as usize == line
                }) {
                    let (nk, ne) = (&v[0].kind, v[0].end);
                    let shifted_end = self.blocks[k].end_line as isize + delta;
                    if *nk == self.blocks[k].kind && shifted_end >= 0 && shifted_end as usize == ne
                    {
                        suffix_start = Some(k);
                        break; // 此后旧块整体平移保留，不再追加刚扫出的 v
                    }
                }
            }
            produced.append(&mut v);
            line += consumed;
        }

        // 观测口径：`scan_from` 到扫描终止行（不含）的行数，即本次逐行检查的跨度；
        // 命中旧块对齐提前收尾时，对齐行未进入 produced，不计入。
        self.last_rescan_lines = line.saturating_sub(scan_from);

        let mut dirty = Vec::with_capacity(produced.len());
        // 前缀原样保留、后缀整片平移：旧块容器按值搬移，避免每次击键克隆
        // 整篇 BlockKind（列表/围栏语言字符串）。旧块只在此处被释放。
        let mut new_blocks = std::mem::take(&mut self.blocks);
        let rest = new_blocks.split_off(bi);
        let replaced_count = suffix_start.map_or(rest.len(), |k| k - bi);
        // 引用表只在「定义可能变化/平移」时重建：
        // - 被替换区含 LinkRefDef/BlockQuote（定义增删改、或引用块内定义受影响）；
        // - 被平移保留的后缀含 LinkRefDef/BlockQuote（定义区间必须跟随字节位移，
        //   否则之后新进入视口的块会按旧区间切出错误的 dest/title）。
        // 纯定义之后的编辑两项都为 false——引用表的每击键全量重建由此消除。
        // 两个标志在既有的 id 收集/平移循环里顺带算出，不额外扫描块表。
        let mut replaced_has_ref_source = false;
        let mut replaced_ids: Vec<BlockId> = Vec::with_capacity(replaced_count);
        for b in rest.iter().take(replaced_count) {
            replaced_ids.push(b.id);
            replaced_has_ref_source |=
                matches!(b.kind, BlockKind::LinkRefDef | BlockKind::BlockQuote);
        }
        let mut shifted_has_ref_source = false;
        let produced_count = produced.len();
        let mut produced_footnote_marker = false;
        let mut produced_ref_definition = false;
        for (i, sb) in produced.into_iter().enumerate() {
            let kind = self.classify_callout(buf, sb.kind, sb.start);
            let (kind, s, e) = (kind, sb.start, sb.end);
            // zip-reuse：与旧块同相对位次且种类一致时，区间不触编辑区
            // [edit_start_line, new_end_line) ⇒ 内容必然未变 ⇒ 保留 id 不脏
            // （0c P0-3：列表区域整体重扫时，编辑点之前的同区域项由此保 id）。
            // 编辑区之前的块坐标不平移，之后的块平移 delta。
            let reused = rest.get(i).and_then(|o| {
                if o.kind != kind {
                    return None;
                }
                let same = if e <= edit_start_line {
                    o.start_line == s && o.end_line == e
                } else if s > new_end_line {
                    (o.start_line as isize + delta) as usize == s
                        && (o.end_line as isize + delta) as usize == e
                } else {
                    false
                };
                if same {
                    Some(o.id)
                } else {
                    None
                }
            });
            let block = match reused {
                Some(id) => Block {
                    id,
                    kind,
                    start_line: s,
                    end_line: e,
                    // 重扫区内的块按新行号一次性换算字节区间（代价只与脏块数相关）。
                    range: block_byte_range(buf, s, e),
                    container: sb.container,
                    table_lines: sb.table_lines,
                },
                None => {
                    let b = self.fresh_block(buf, kind, s, e, sb.container, sb.table_lines);
                    dirty.push(b.id);
                    b
                }
            };
            new_blocks.push(block);
        }
        if let Some(k) = suffix_start {
            // 编辑点之后整片平移：用首个保留块对齐出字节 delta（新首字节 - 旧首字节），
            // 其后所有块只做一次算术加法，不逐块重新做行号换算。
            let rel = k - bi;
            let first = &rest[rel];
            let shifted_start_line = (first.start_line as isize + delta) as usize;
            let byte_delta =
                buf.offset_of_line(shifted_start_line) as isize - first.range.start as isize;
            for b in rest.into_iter().skip(rel) {
                // 已对齐块 shifted >= 0；其后块起始行更大，平移后必然非负
                shifted_has_ref_source |=
                    matches!(b.kind, BlockKind::LinkRefDef | BlockKind::BlockQuote);
                new_blocks.push(Block {
                    id: b.id,
                    kind: b.kind,
                    start_line: (b.start_line as isize + delta) as usize,
                    end_line: (b.end_line as isize + delta) as usize,
                    range: Range::new(
                        (b.range.start as isize + byte_delta) as usize,
                        (b.range.end as isize + byte_delta) as usize,
                    ),
                    container: b.container,
                    table_lines: b.table_lines,
                });
            }
        }
        // 派生表按需重建：普通文档（无脚注/引用定义）不逐块切片全文扫描。
        for b in &new_blocks[bi..bi + produced_count] {
            if matches!(b.kind, BlockKind::LinkRefDef) {
                produced_ref_definition = true;
            }
            if b.kind == BlockKind::FootnoteDef {
                produced_footnote_marker = true;
            }
            if b.kind.has_no_inlines() {
                continue;
            }
            let text = buf.slice(b.range.start, b.range.end);
            if text.contains("[^") {
                produced_footnote_marker = true;
            }
            if b.kind == BlockKind::BlockQuote && text.contains('[') {
                produced_ref_definition = true;
            }
        }
        self.blocks = new_blocks;
        // 重建条件见上方 `replaced_has_ref_source` 注释：定义内容或区间可能已变。
        // 仅凭 `!self.refs.is_empty()` 会在每个击键上全量重扫定义表，已移除。
        if produced_ref_definition || replaced_has_ref_source || shifted_has_ref_source {
            self.build_refs(buf);
        }
        // 同上：编号表经 `inlines` 查块，须在 id 索引重建之后。
        // 位次稳定（脏区新旧块数相同）时只替换脏区 id；块数变化才整表重建。
        if produced_count == replaced_count {
            for id in &replaced_ids {
                self.id_index.remove(id);
            }
            for (i, b) in self.blocks[bi..bi + produced_count].iter().enumerate() {
                self.id_index.insert(b.id, bi + i);
            }
        } else {
            self.rebuild_id_index();
        }
        if produced_footnote_marker
            || !self.footnote_numbers.is_empty()
            || !self.footnote_defs.is_empty()
        {
            self.build_footnotes(buf);
        }
        debug_assert!(self
            .blocks
            .iter()
            .all(|b| b.start_line <= b.end_line && b.range.end <= buf.len()));
        #[cfg(test)]
        self.debug_assert_ranges(buf);
        dirty
    }

    /// details 归属回走：`bi` 指向块级 details 子块（或内层 Details 头块）时，
    /// 返回其最外层 Details 头块索引；否则原样返回。
    fn details_root_index(&self, mut bi: usize) -> usize {
        if bi >= self.blocks.len() {
            bi = self.blocks.len().saturating_sub(1);
        }
        loop {
            let Some(b) = self.blocks.get(bi) else {
                return bi;
            };
            let depth = b.container.details_depth;
            if depth == 0 {
                return bi;
            }
            let want = depth - 1;
            match (0..bi).rev().find(|&k| {
                matches!(self.blocks[k].kind, BlockKind::Details { .. })
                    && self.blocks[k].container.details_depth == want
            }) {
                Some(parent) => bi = parent,
                None => return bi,
            }
        }
    }

    /// 单元测试专用的 O(块数) 不变量校验：字节区间必须等于行号的换算结果。
    /// 仅编译进 crate 单元测试（集成测试链接不带 `cfg(test)` 的库，生产/普通 debug 无成本）。
    #[cfg(test)]
    fn debug_assert_ranges(&self, buf: &Buffer) {
        let total = buf.line_count();
        for b in &self.blocks {
            assert_eq!(
                b.range.start,
                buf.offset_of_line(b.start_line),
                "Block.start 不匹配 start_line 首字节"
            );
            let end = if b.end_line >= total {
                buf.len()
            } else {
                buf.offset_of_line(b.end_line)
            };
            assert_eq!(b.range.end, end, "Block.end 不匹配 end_line 首字节");
        }
    }
}
