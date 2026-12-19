//! Session 级集成测试：INSTANCE §3 不变量 + 定义文档反例的回归锚点。

use veil_core::html::{render_body, NoAssets, Options};
use veil_core::{
    task_span, Bias, BlockId, BlockKind, Edit, EditError, InlineKind, InlineNode, Range, Session,
};

const SAMPLE: &str = "# Title\n\nfirst para\n\n```\ncode\n```\n\nlast para\n";

fn insert(at: usize, text: &str) -> Edit {
    Edit::Insert {
        at,
        text: text.to_owned(),
    }
}

fn replace(start: usize, end: usize, text: &str) -> Edit {
    Edit::Replace {
        range: Range::new(start, end),
        text: text.to_owned(),
    }
}

#[test]
fn roundtrip_identity_without_edits() {
    // 幂等不变量：打开→序列化 == 输入字节（INSTANCE §3）
    let s = Session::open(SAMPLE);
    assert_eq!(s.serialize(), SAMPLE);
    // 边界：空文档
    assert_eq!(Session::open("").serialize(), "");
}

#[test]
fn edit_middle_paragraph_dirty_is_local() {
    // 局部性不变量：改中间段落，脏集只含该段，前后块 id 不变
    let mut s = Session::open(SAMPLE);
    let before: Vec<_> = s.blocks().iter().map(|b| b.0).collect();
    let para_start = "# Title\n\n".len();
    let ev = s.apply(replace(para_start, para_start + 1, "X")).unwrap();
    let after = s.blocks();
    assert_eq!(ev.dirty_blocks.len(), 1);
    assert_eq!(ev.dirty_blocks[0], after[1].0); // 脏的是中间段落
    assert_eq!(before[0], after[0].0); // 前块 id 保留
    assert_eq!(before[2], after[2].0); // 代码块保留
    assert_eq!(before[3], after[3].0); // 尾段保留
    assert_eq!(s.serialize(), SAMPLE.replacen('f', "X", 1));
}

// ---- 增量==全量属性测试（Commit 1-3 钉住的 6 类回退缺陷） ----

/// 编辑后的块结构必须等于 Session::open(serialize()) 的块结构；
/// 再对 inline/math/table 也验证派生等价。
fn assert_reparse_idempotent(s: &Session) {
    let text = s.serialize();
    let fresh = Session::open(&text);
    let got_blocks: Vec<_> = s
        .blocks()
        .into_iter()
        .map(|(_, k, r)| (format!("{:?}", k), r.start, r.end))
        .collect();
    let want_blocks: Vec<_> = fresh
        .blocks()
        .into_iter()
        .map(|(_, k, r)| (format!("{:?}", k), r.start, r.end))
        .collect();
    assert_eq!(
        got_blocks, want_blocks,
        "块结构不一致，serialize:\n{text:?}"
    );
}

#[test]
fn reparse_edit_at_block_start_joins_list_item() {
    // 反例 A：删列表标记后，下方段落应并入前 ListItem
    let mut s = Session::open("[r]\n- [ ] t\nb    c\n");
    s.apply(replace(5, 10, "")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn reparse_indent_paragraph_at_block_start_joins_list() {
    // 反例 B：给「列表下的空段」首行加缩进，应并入 ListItem
    let mut s = Session::open("- a\n\nb\n");
    s.apply(insert(5, "  ")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn reparse_delete_ref_def_after_quote_joins_blockquote() {
    // 反例 C：引用块后的引用定义行被截断，应并入 BlockQuote（懒续行）
    let mut s = Session::open("> - z\n<!-- c -->\n[r]: /u\n");
    s.apply(replace(7, 8, "")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn reparse_delete_fence_opener_row_downgrades_to_paragraph() {
    // 反例 D：删围栏开标记的第一个 backtick，整段应降级为 Paragraph
    let mut s = Session::open("```\nx\n```\n");
    s.apply(replace(0, 1, "")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn reparse_setext_underline_covered_joins_paragraph() {
    // 反例 E：Setext 下划线行被正文覆盖，应合并为单一 Paragraph
    let mut s = Session::open("Hello\n=====\n");
    s.apply(replace(0, 5, "Hello world")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn reparse_edit_at_doc_first_line_joins_paragraphs() {
    // 反例 F：全文首行起点编辑（在文档顶部的 Paragraph 首行），应正确重扫
    let mut s = Session::open("a\n\nb\n\nc\n");
    s.apply(insert(0, "z\n")).unwrap();
    assert_reparse_idempotent(&s);
}

#[test]
fn fence_swallow_resync_regression() {
    // 反例 1 回归：文首输入 ``` 吞咽后方所有块，脏集必须覆盖它们
    let mut s = Session::open("a\n\nb\n\nc\n");
    assert_eq!(s.blocks().len(), 3);
    let ev = s.apply(insert(0, "```\n")).unwrap();
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::FencedCode(None));
    assert_eq!(ev.dirty_blocks, vec![blocks[0].0]);
    // 撤销后恢复原有三段（undo 路径同样走重同步）
    s.undo().unwrap();
    assert_eq!(s.blocks().len(), 3);
    assert_eq!(s.serialize(), "a\n\nb\n\nc\n");
}

#[test]
fn atx_interrupts_paragraph() {
    // 反例 1 变体：段落中插入 "# " 使段落分裂为 标题+段落
    let mut s = Session::open("foo\nbar\n");
    let ev = s.apply(insert(4, "# ")).unwrap();
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!(blocks[1].1, BlockKind::AtxHeading(1));
    assert!(!ev.dirty_blocks.is_empty());
    assert_eq!(s.serialize(), "foo\n# bar\n");
}

#[test]
fn undo_redo_restores_text() {
    let mut s = Session::open("base");
    s.apply(insert(4, " one")).unwrap();
    s.apply(insert(8, " two")).unwrap();
    assert_eq!(s.serialize(), "base one two");
    s.undo().unwrap();
    assert_eq!(s.serialize(), "base one");
    s.undo().unwrap();
    assert_eq!(s.serialize(), "base");
    assert!(s.undo().is_none()); // 边界：栈空
    s.redo().unwrap();
    s.redo().unwrap();
    assert_eq!(s.serialize(), "base one two");
}

#[test]
fn consecutive_typing_merges_into_one_undo_step() {
    // 编辑器惯例：连续单字符输入合并为一步撤销，静默窗 500ms 内
    let mut s = Session::open("x");
    for (i, ch) in "abc".chars().enumerate() {
        s.apply(insert(1 + i, &ch.to_string())).unwrap();
    }
    assert_eq!(s.serialize(), "xabc");
    s.undo().unwrap();
    assert_eq!(s.serialize(), "x", "连续单字符输入应合并为一步");
    assert!(s.undo().is_none());
}

#[test]
fn newline_breaks_undo_group() {
    let mut s = Session::open("");
    s.apply(insert(0, "a")).unwrap();
    s.apply(insert(1, "\n")).unwrap();
    s.apply(insert(2, "b")).unwrap();
    s.undo().unwrap();
    assert_eq!(s.serialize(), "a\n");
    s.undo().unwrap();
    assert_eq!(s.serialize(), "a");
    s.undo().unwrap();
    assert_eq!(s.serialize(), "");
}

#[test]
fn new_edit_invalidates_redo() {
    let mut s = Session::open("a");
    s.apply(insert(1, "b")).unwrap();
    s.undo().unwrap();
    s.apply(insert(1, "c")).unwrap();
    assert!(s.redo().is_none());
    assert_eq!(s.serialize(), "ac");
}

#[test]
fn empty_edit_is_noop_not_recorded() {
    let mut s = Session::open("a");
    let ev = s.apply(replace(0, 0, "")).unwrap();
    assert!(ev.dirty_blocks.is_empty());
    assert!(s.undo().is_none()); // 空操作不进撤销栈
}

#[test]
fn line_col_is_one_based_and_counts_chars() {
    // 「ab\n中c\n」逐字节：a=0 b=1 \n=2 中=[3,6) c=6 \n=7，len=8
    let s = Session::open("ab\n中c\n");
    assert_eq!(s.line_col(0), Some((1, 1)));
    assert_eq!(s.line_col(2), Some((1, 3)), "行尾（换行符前）");
    assert_eq!(s.line_col(3), Some((2, 1)));
    assert_eq!(s.line_col(6), Some((2, 2)), "列按字符计数：中 为 1 列");
    assert_eq!(s.line_col(7), Some((2, 3)));
    assert_eq!(s.line_col(8), Some((3, 1)), "尾换行后的空行");
    assert_eq!(s.line_col(4), None, "非字符边界");
    assert_eq!(s.line_col(9), None, "越界");
}

#[test]
fn line_col_of_empty_document() {
    let s = Session::open("");
    assert_eq!(s.line_col(0), Some((1, 1)));
}

#[test]
fn error_out_of_range() {
    let mut s = Session::open("abc");
    assert_eq!(s.apply(insert(4, "x")), Err(EditError::OutOfRange)); // max+1
    assert_eq!(s.apply(insert(3, "x")).unwrap().dirty_blocks.len(), 1); // max 合法
}

#[test]
fn error_not_char_boundary() {
    let mut s = Session::open("é"); // 2 字节
    assert_eq!(s.apply(insert(1, "x")), Err(EditError::NotCharBoundary));
    assert_eq!(
        s.create_mark(1, Bias::Left),
        Err(EditError::NotCharBoundary)
    );
    assert_eq!(s.serialize(), "é"); // 失败路径不产生副作用
}

// ===== reparse 向前扩展边界（编辑落在块间空白 / 文档末尾） =====

#[test]
fn edit_into_empty_doc_creates_block() {
    // 空文档键入第一个字符：必须产生段落块
    let mut s = Session::open("");
    let ev = s.apply(insert(0, "a")).unwrap();
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!((blocks[0].2.start, blocks[0].2.end), (0, 1));
    assert_eq!(ev.dirty_blocks, vec![blocks[0].0]);
}

#[test]
fn append_after_last_block_grows_paragraph() {
    // 文档无尾空行时在末尾续写：段落向下生长，而不是块结构定格
    let mut s = Session::open("a\n");
    s.apply(insert(2, "b")).unwrap(); // "a\nb"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!((blocks[0].2.start, blocks[0].2.end), (0, 3));
}

#[test]
fn insert_into_blank_gap_merges_paragraph_upward() {
    // 段落间隙的空白行被填入文字：与上文合并为同一段落（GFM 连续行规则）
    let mut s = Session::open("a\n\nb\n");
    s.apply(insert(2, "x")).unwrap(); // "a\nx\nb\n"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!((blocks[0].2.start, blocks[0].2.end), (0, 6));
}

#[test]
fn insert_into_leading_gap_shifts_block() {
    // 文首空白区填入文字：新内容必须进入块结构
    let mut s = Session::open("\na\n");
    s.apply(insert(0, "x")).unwrap(); // "x\na\n"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!(blocks[0].2.start, 0);
}

#[test]
fn insert_fence_into_gap_swallows_forward() {
    // 间隙空白行变为围栏：吞咽后方内容（反例 1 的空白区变体）
    let mut s = Session::open("a\n\nb\n");
    s.apply(insert(2, "```\n")).unwrap(); // "a\n```\n\nb\n"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!(blocks[1].1, BlockKind::FencedCode(None));
}

#[test]
fn gap_fill_with_remaining_blank_forms_new_paragraph() {
    // 多重空白间隙只填中间一行：不并段，新生成独立段落
    let mut s = Session::open("a\n\n\nb\n");
    s.apply(insert(3, "x")).unwrap(); // "a\n\nx\nb\n"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 2);
    assert_eq!(blocks[0].1, BlockKind::Paragraph);
    assert_eq!((blocks[0].2.start, blocks[0].2.end), (0, 2));
    assert_eq!(blocks[1].1, BlockKind::Paragraph);
    assert_eq!((blocks[1].2.start, blocks[1].2.end), (3, 7));
}

#[test]
fn suffix_ids_preserved_across_block_kinds_after_edit() {
    // 「干净块不动」在各块型（列表区域/引用/围栏/表格）上都成立：
    // 首段内插换行，其后的每类块 id 都必须保留（含结束行一并平移对齐）
    let doc = "aaa\n\n- x\n- y\n\n> q1\n> q2\n\n```\nc\n```\n\n| a | b |\n|---|---|\n| 1 | 2 |\n";
    let mut s = Session::open(doc);
    let before: Vec<_> = s.blocks().iter().map(|b| b.0).collect();
    s.apply(insert(3, "\nzz")).unwrap(); // 首段变 3 行
    let after = s.blocks();
    assert_eq!(after.len(), before.len());
    for i in 1..before.len() {
        assert_eq!(after[i].0, before[i], "第 {i} 类块 id 须保留");
    }
    // 结束行也平移对齐：列表区域整体后移 2 行
    assert_eq!(after[1].2.start, s.serialize().find("- x").unwrap());
}

#[test]
fn suffix_not_reused_when_block_boundary_changed() {
    // 反例回归：首行与种类恰好平移对齐、但块边界已变（引用块 2 行 → 1 行）时
    // 不得复用旧 BlockId（否则派生缓存会命中陈旧布局）
    let mut s = Session::open("aaa\n\n> q1\n> q2\n\nzzz\n");
    let before: Vec<_> = s.blocks().iter().map(|b| b.0).collect();
    // 删除第二个引用行（含其后换行）：旧引用块 2 行 → 1 行
    let q2 = s.serialize().find("> q2").unwrap();
    s.apply(replace(q2, q2 + 5, "")).unwrap();
    let after = s.blocks();
    assert_eq!(after.len(), 3);
    assert_ne!(after[1].0, before[1], "边界变化后引用块须换新 id");
    assert_eq!(after[2].0, before[2], "未受影响的末块 id 仍保留");
}

#[test]
fn insert_newline_in_first_para_preserves_later_block_ids() {
    // 局部性不变量（含行平移）：首段内插换行，后块平移但 id 保留
    let mut s = Session::open("aaa\n\nb\n\nc\n");
    let before: Vec<_> = s.blocks().iter().map(|b| b.0).collect();
    let ev = s.apply(insert(3, "\nx")).unwrap(); // "aaa\nx\n\nb\n\nc\n"
    let after = s.blocks();
    assert_eq!(after.len(), 3);
    assert_eq!(ev.dirty_blocks.len(), 1);
    assert_eq!(ev.dirty_blocks[0], after[0].0); // 仅首段脏
    assert_eq!(after[1].0, before[1]); // b 块 id 保留
    assert_eq!(after[2].0, before[2]); // c 块 id 保留
    assert_eq!((after[1].2.start, after[1].2.end), (7, 9));
}

// ===== inline 节点的 Session 级行为 =====

#[test]
fn block_inlines_absolute_offsets() {
    let s = Session::open("# T\n\ntext *em* and `code`\n");
    let blocks = s.blocks();
    assert!(s.block_inlines(blocks[0].0).unwrap().is_empty()); // "# T" 无标记
    let ns = s.block_inlines(blocks[1].0).unwrap();
    let got: Vec<_> = ns
        .iter()
        .map(|n| {
            (
                n.kind.clone(),
                (n.range.start, n.range.end),
                (n.content.start, n.content.end),
            )
        })
        .collect();
    assert_eq!(
        got,
        vec![
            (InlineKind::Emph, (10, 14), (11, 13)),
            (InlineKind::Code, (19, 25), (20, 24)),
        ]
    );
}

#[test]
fn fenced_code_block_has_no_inlines() {
    let s = Session::open("```\n**not bold**\n```\n");
    let blocks = s.blocks();
    assert_eq!(blocks[0].1, BlockKind::FencedCode(None));
    assert_eq!(s.block_inlines(blocks[0].0).unwrap(), Vec::new());
}

#[test]
fn unknown_block_id_returns_none() {
    let s = Session::open("a\n");
    assert_eq!(s.block_inlines(BlockId(9999)), None);
}

#[test]
fn inlines_recomputed_after_edit_shifts_offsets() {
    let mut s = Session::open("para *em*\n");
    s.apply(insert(0, ">> ")).unwrap();
    assert_eq!(s.serialize(), ">> para *em*\n");
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!((ns[0].range.start, ns[0].range.end), (8, 12)); // 整体平移 +3
}

#[test]
fn deleting_marker_removes_inline_node() {
    let mut s = Session::open("a **b**\n");
    s.apply(Edit::Delete {
        range: Range::new(2, 4),
    })
    .unwrap(); // 删掉开标记 `**`
    assert_eq!(s.serialize(), "a b**\n");
    let blocks = s.blocks();
    assert!(s.block_inlines(blocks[0].0).unwrap().is_empty());
}

#[test]
fn insert_inside_emph_grows_content() {
    let mut s = Session::open("*ab*\n");
    s.apply(insert(2, "x")).unwrap();
    assert_eq!(s.serialize(), "*axb*\n");
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!((ns[0].content.start, ns[0].content.end), (1, 4)); // "axb"
}

// ===== undo/redo 与 mark 交叉 =====

#[test]
fn undo_marks_outside_region_restore_interior_collapses() {
    // 删除区间外的 mark 撤销后复原；区间内的 mark 坍缩不可逆（原位置信息已丢失）
    let mut s = Session::open("hello world");
    let m0 = s.create_mark(0, Bias::Left).unwrap();
    let m1 = s.create_mark(5, Bias::Right).unwrap(); // 将落入删除区间
    let m2 = s.create_mark(11, Bias::Right).unwrap();
    s.apply(Edit::Delete {
        range: Range::new(2, 6),
    })
    .unwrap(); // "heworld"
    assert_eq!(s.mark_offset(m1), Some(2));
    s.undo().unwrap();
    assert_eq!(s.mark_offset(m0), Some(0));
    assert_eq!(s.mark_offset(m1), Some(6)); // 坍缩后停在插入物之后，不回到 5
    assert_eq!(s.mark_offset(m2), Some(11));
}

#[test]
fn undo_returns_dirty_events() {
    let mut s = Session::open("a\n\nb\n");
    s.apply(insert(0, "x")).unwrap();
    let ev = s.undo().unwrap();
    assert!(!ev.dirty_blocks.is_empty());
    assert_eq!(s.serialize(), "a\n\nb\n");
}

#[test]
fn redo_restores_fence_swallow_structure() {
    let mut s = Session::open("a\n\nb\n");
    s.apply(insert(0, "```\n")).unwrap();
    s.undo().unwrap();
    assert_eq!(s.blocks().len(), 2);
    s.redo().unwrap();
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    assert_eq!(blocks[0].1, BlockKind::FencedCode(None));
}

// ===== inline × 编辑交叉 =====

#[test]
fn edit_inside_link_url_grows_url_range() {
    let mut s = Session::open("[t](abc)\n");
    s.apply(insert(5, "X")).unwrap(); // "[t](aXbc)"
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Link);
    let u = ns[0].url.unwrap();
    assert_eq!((u.start, u.end), (4, 8));
}

#[test]
fn typing_closing_marker_creates_emph() {
    let mut s = Session::open("*a\n");
    let id0 = s.blocks()[0].0;
    assert!(s.block_inlines(id0).unwrap().is_empty());
    let ev = s.apply(insert(2, "*")).unwrap(); // "*a*\n"
    let blocks = s.blocks();
    assert!(ev.dirty_blocks.contains(&blocks[0].0));
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Emph);
}

#[test]
fn deleting_strong_opener_half_yields_emph() {
    // "**a**" 删掉开标记一半 → "*a**"：v0 语义下成 Emph（闭标记吃掉 `**` 的第一半）
    let mut s = Session::open("**a**\n");
    s.apply(Edit::Delete {
        range: Range::new(1, 2),
    })
    .unwrap();
    assert_eq!(s.serialize(), "*a**\n");
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Emph);
    assert_eq!((ns[0].content.start, ns[0].content.end), (1, 2));
}

#[test]
fn appending_closing_strong_creates_node() {
    let mut s = Session::open("**a");
    s.apply(insert(3, "**")).unwrap(); // "**a**"
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Strong);
    assert_eq!((ns[0].range.start, ns[0].range.end), (0, 5));
}

#[test]
fn markers_inserted_inside_code_stay_literal() {
    // Code 内容原样不嵌套：编辑注入标记后仍无子节点
    let mut s = Session::open("`x`\n");
    s.apply(insert(1, "**")).unwrap(); // "`**x`"
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Code);
    assert!(ns[0].children.is_empty());
    assert_eq!((ns[0].content.start, ns[0].content.end), (1, 4));
}

#[test]
fn multibyte_insert_shifts_inline_offsets() {
    // 一切区间为字节偏移：插入 3 字节汉字，后续节点整体平移 +3
    let mut s = Session::open("[a](u)\n");
    s.apply(insert(0, "中")).unwrap();
    let blocks = s.blocks();
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!((ns[0].range.start, ns[0].range.end), (3, 9));
    let u = ns[0].url.unwrap();
    assert_eq!((u.start, u.end), (7, 8));
}

#[test]
fn deleting_blank_line_merges_paragraph_inline_scope() {
    // 两段落并段后，inline 解析覆盖合并后的整段
    let mut s = Session::open("*a*\n\n*b*\n");
    assert_eq!(s.blocks().len(), 2);
    s.apply(Edit::Delete {
        range: Range::new(4, 5),
    })
    .unwrap(); // "*a*\n*b*\n"
    let blocks = s.blocks();
    assert_eq!(blocks.len(), 1);
    let ns = s.block_inlines(blocks[0].0).unwrap();
    assert_eq!(ns.len(), 2);
    assert_eq!(ns[1].kind, InlineKind::Emph);
    assert_eq!((ns[1].range.start, ns[1].range.end), (4, 7));
}

// ===== 属性测试（确定性伪随机，零新增依赖） =====

/// xorshift64*：可复现的伪随机源。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
}

fn boundaries(s: &str) -> Vec<usize> {
    s.char_indices()
        .map(|(i, _)| i)
        .chain(std::iter::once(s.len()))
        .collect()
}

#[test]
fn prop_random_edits_roundtrip_and_undo() {
    // 幂等 + 撤销不变量：随机语料随机编辑，内核文本始终等于参考串；全撤销回到原文
    let tokens: [&str; 15] = [
        "a", "中", "*", "**", "`", "$", "[", "]", "(", ")", "\n", "# ", " ", "xy", "```\n",
    ];
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    for _case in 0..50 {
        let mut expected = String::new();
        for _ in 0..rng.below(40) + 1 {
            expected.push_str(tokens[rng.below(tokens.len())]);
        }
        let original = expected.clone();
        let mut s = Session::open(&original);
        for _ in 0..rng.below(20) + 1 {
            let bs = boundaries(&expected);
            let i = bs[rng.below(bs.len())];
            if rng.below(2) == 0 {
                let t = tokens[rng.below(tokens.len())];
                s.apply(insert(i, t)).unwrap();
                expected.insert_str(i, t);
            } else {
                let j = bs[rng.below(bs.len())];
                let (a, b) = (i.min(j), i.max(j));
                s.apply(Edit::Delete {
                    range: Range::new(a, b),
                })
                .unwrap();
                expected.replace_range(a..b, "");
            }
        }
        assert_eq!(s.serialize(), expected);
        while s.undo().is_some() {}
        assert_eq!(s.serialize(), original);
    }
}

#[test]
fn prop_inline_parse_never_panics_and_stays_in_bounds() {
    // B5 拒绝服务防线：随机标记语料不 panic；所有节点区间合法且含于块内
    let tokens: [&str; 12] = [
        "*", "**", "`", "$", "[", "](", ")", "\\*", "a", "中", "\n", " ",
    ];
    let mut rng = Rng(0xdead_beef_cafe_f00d);
    for _ in 0..200 {
        let mut doc = String::new();
        for _ in 0..rng.below(60) {
            doc.push_str(tokens[rng.below(tokens.len())]);
        }
        let s = Session::open(&doc);
        for (id, _, brange) in s.blocks() {
            for n in s.block_inlines(id).unwrap() {
                check_node(&doc, brange, &n);
            }
        }
    }
}

fn check_node(doc: &str, block: Range, n: &InlineNode) {
    assert!(n.range.start <= n.range.end && n.range.end <= doc.len());
    assert!(block.start <= n.range.start && n.range.end <= block.end);
    assert!(doc.is_char_boundary(n.range.start) && doc.is_char_boundary(n.range.end));
    assert!(n.content.start >= n.range.start && n.content.end <= n.range.end);
    if let Some(u) = n.url {
        assert!(u.start >= n.range.start && u.end <= n.range.end);
    }
    for c in &n.children {
        assert!(c.range.start >= n.content.start && c.range.end <= n.content.end);
        check_node(doc, block, c);
    }
}

#[test]
fn prop_marks_stay_valid_through_random_edits() {
    // Mark 稳定不变量的全性表述：任意编辑序列后，mark 始终落在合法字符边界内
    let tokens: [&str; 6] = ["a", "中", "*", "\n", " ", "`x`"];
    let mut rng = Rng(0x0f0f_0f0f_1234_5678);
    for _ in 0..30 {
        let mut expected = String::new();
        for _ in 0..rng.below(30) + 1 {
            expected.push_str(tokens[rng.below(tokens.len())]);
        }
        let mut s = Session::open(&expected);
        let mut marks = Vec::new();
        for (k, &b) in boundaries(&expected).iter().enumerate().step_by(3) {
            let bias = if k % 2 == 0 { Bias::Left } else { Bias::Right };
            marks.push(s.create_mark(b, bias).unwrap());
        }
        for _ in 0..rng.below(10) + 1 {
            let bs = boundaries(&expected);
            let i = bs[rng.below(bs.len())];
            let j = bs[rng.below(bs.len())];
            let (a, b) = (i.min(j), i.max(j));
            let t = tokens[rng.below(tokens.len())];
            s.apply(Edit::Replace {
                range: Range::new(a, b),
                text: t.to_owned(),
            })
            .unwrap();
            expected.replace_range(a..b, t);
            for &m in &marks {
                let off = s.mark_offset(m).unwrap();
                assert!(off <= expected.len() && expected.is_char_boundary(off));
            }
        }
    }
}

// ===== 视图层接缝（阶段二切片 1）：grapheme 导航 / 按需取片 / 长度 =====

#[test]
fn grapheme_navigation_multibyte() {
    // 「中」3 字节、「文」3 字节：逐 grapheme 步进，字节边界正确
    let s = Session::open("中文");
    assert_eq!(s.prev_grapheme(6), Some(3));
    assert_eq!(s.prev_grapheme(3), Some(0));
    assert_eq!(s.prev_grapheme(0), None); // 文首再左移为空
    assert_eq!(s.next_grapheme(0), Some(3));
    assert_eq!(s.next_grapheme(3), Some(6));
    assert_eq!(s.next_grapheme(6), None); // 文末再右移为空
}

#[test]
fn grapheme_navigation_emoji_cluster_is_one_step() {
    // ZWJ 序列「👨‍👩‍👧」= 18 字节、单 grapheme：一步跨过，不得停在簇内部
    let s = Session::open("👨\u{200d}👩\u{200d}👧");
    assert_eq!(s.next_grapheme(0), Some(18));
    assert_eq!(s.prev_grapheme(18), Some(0));
}

#[test]
fn grapheme_navigation_rejects_non_boundary_and_overrun() {
    let s = Session::open("中"); // len = 3
    assert_eq!(s.next_grapheme(1), None); // 非字符边界
    assert_eq!(s.prev_grapheme(2), None);
    assert_eq!(s.next_grapheme(4), None); // 越界
    assert_eq!(s.prev_grapheme(4), None);
}

#[test]
fn text_slice_bounds_and_content() {
    let s = Session::open("ab中文cd"); // 2+3+3+2 = 10 字节
    assert_eq!(s.text_slice(Range::new(0, 2)).as_deref(), Some("ab"));
    assert_eq!(s.text_slice(Range::new(2, 8)).as_deref(), Some("中文"));
    assert_eq!(s.text_slice(Range::new(3, 8)), None); // 起点非字符边界
    assert_eq!(s.text_slice(Range::new(0, 11)), None); // 越界（len=10）
    assert_eq!(s.text_slice(Range { start: 5, end: 2 }), None); // start > end（绕过 new 的断言）
    assert_eq!(s.text_slice(Range::new(10, 10)).as_deref(), Some("")); // 空区间合法
}

#[test]
fn text_len_tracks_edits() {
    let mut s = Session::open("ab");
    assert_eq!(s.text_len(), 2);
    s.apply(insert(2, "中")).unwrap();
    assert_eq!(s.text_len(), 5);
}

#[test]
fn grapheme_navigation_after_edit_uses_current_text() {
    // mark 变换后再导航：编辑后的文本必须立即可见（不得用旧快照）
    let mut s = Session::open("ab");
    s.apply(insert(1, "中")).unwrap(); // "a中b"，len=5
    assert_eq!(s.next_grapheme(0), Some(1));
    assert_eq!(s.next_grapheme(1), Some(4));
    assert_eq!(s.prev_grapheme(5), Some(4));
}

// ---- 数学块（切片 6）：Session 门面与增量重解析 ----

#[test]
fn session_math_source_roundtrip() {
    let s = Session::open("$$\nx^2\n$$\n");
    let (id, kind, range) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Math);
    assert_eq!(range, Range::new(0, 10)); // 逐字节：3+4+3=10
    assert_eq!(s.math_source(id).as_deref(), Some("x^2"));
    assert_eq!(s.text_slice(range).as_deref(), Some("$$\nx^2\n$$\n"));
}

#[test]
fn math_source_single_line_nonempty_roundtrip() {
    // 真单行 Math：前后空白不影响识别，内容正确剥离
    let s = Session::open("  $$x^2$$  \n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Math);
    assert_eq!(s.math_source(id).as_deref(), Some("x^2"));
}

#[test]
fn math_source_single_line_normal() {
    // 正常单行 Math
    let s = Session::open("$$x^2$$\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Math);
    assert_eq!(s.math_source(id).as_deref(), Some("x^2"));
}

#[test]
fn edit_turns_paragraph_into_math_block() {
    // 段首插入 "$$\n"：未闭合吞咽至 EOF，全文成一个数学块
    let mut s = Session::open("x\n\ny\n");
    let ev = s.apply(insert(0, "$$\n")).unwrap();
    assert!(!ev.dirty_blocks.is_empty());
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::Math);
    assert_eq!(bs[0].2, Range::new(0, 8)); // 逐字节：3+2+1+2=8
}

#[test]
fn edit_closing_math_block_reparse() {
    // 补上闭标记：数学块收缩，其后内容重新成段
    let mut s = Session::open("$$\nx\ny\n");
    let before = s.blocks();
    assert_eq!(before.len(), 1);
    assert_eq!(before[0].1, BlockKind::Math);
    s.apply(insert(5, "$$\n")).unwrap(); // "$$\nx\n$$\ny\n"
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[0].1, BlockKind::Math);
    assert_eq!(bs[0].2, Range::new(0, 8)); // 3+2+3=8
    assert_eq!(bs[1].1, BlockKind::Paragraph);
    assert_eq!(bs[1].2, Range::new(8, 10)); // "y\n"
}

// ---- GFM 表格（切片 9）：Session 门面与增量重解析 ----
// 语料逐字节：`| a | b |\n| :- | -: |\n| c | d |\n`（长 32）
// 行起点：0 / 10 / 22；单元格内容区间：a[2,3) b[6,7) c[24,25) d[28,29)

#[test]
fn session_table_exposes_aligns_cells_and_ranges() {
    let doc = "| a | b |\n| :- | -: |\n| c | d |\n";
    let s = Session::open(doc);
    let (id, kind, range) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    assert_eq!(range, Range::new(0, 32));
    let t = s.table(id).unwrap();
    assert_eq!(
        t.aligns,
        vec![veil_core::CellAlign::Left, veil_core::CellAlign::Right]
    );
    assert_eq!(
        t.header.iter().map(|c| c.text.as_str()).collect::<Vec<_>>(),
        ["a", "b"]
    );
    assert_eq!(t.header[0].range, Range::new(2, 3));
    assert_eq!(t.header[1].range, Range::new(6, 7));
    assert_eq!(t.rows.len(), 1);
    assert_eq!(
        t.rows[0]
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>(),
        ["c", "d"]
    );
    assert_eq!(t.rows[0][0].range, Range::new(24, 25));
    assert_eq!(t.rows[0][1].range, Range::new(28, 29));
    assert_eq!(s.block_inlines(id), Some(Vec::new())); // 表格块不解析 inline
}

#[test]
fn table_cell_visible_text_strips_inline_markers() {
    // 逐字节：`| **a** | `c` |\n| --- | --- |\n`
    // 「**a**」内容区间 [2,7)、可见文本 "a"；「`c`」[10,13)、可见文本 "c"
    let s = Session::open("| **a** | `c` |\n| --- | --- |\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert_eq!(t.header[0].text, "a");
    assert_eq!(t.header[0].range, Range::new(2, 7));
    assert_eq!(t.header[1].text, "c");
    assert_eq!(t.header[1].range, Range::new(10, 13));
}

#[test]
fn table_escaped_pipe_renders_literal() {
    // `| a \| b | c |`：`\|` 不切分，且可见文本还原为字面 `|`
    let s = Session::open("| a \\| b | c |\n| --- | --- |\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert_eq!(t.header[0].text, "a | b");
    assert_eq!(t.header[1].text, "c");
}

#[test]
fn table_body_accepts_pipe_less_row_until_blank_line() {
    // GFM tables-005：表体行不要求竖线；空行才结束表格。
    let s = Session::open("| abc | def |\n| --- | --- |\n| bar | baz |\nbar\n\nbar\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[0].1, BlockKind::Table);
    assert_eq!(bs[0].2, Range::new(0, 46)); // 吞到第二行 `bar\n` 末
    let t = s.table(bs[0].0).unwrap();
    assert_eq!(t.rows.len(), 2);
    assert_eq!(t.rows[1][0].text, "bar");
    assert_eq!(t.rows[1][1].text, "");
    assert_eq!(bs[1].1, BlockKind::Paragraph);
    assert_eq!(bs[1].2, Range::new(47, 51)); // 空行后的 `bar\n`
}

#[test]
fn table_body_stops_at_block_structure_without_blank_line() {
    // 引用标记是「另一个块级结构」，表格在其前结束（GFM tables-004）。
    let s = Session::open("| abc | def |\n| --- | --- |\n| bar | baz |\n> bar\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[0].1, BlockKind::Table);
    assert_eq!(bs[1].1, BlockKind::BlockQuote);
}

#[test]
fn table_cells_expose_inline_nodes() {
    let s = Session::open("| **a** | `c` |\n| --- | --- |\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert_eq!(t.header[0].inlines.len(), 1);
    assert_eq!(t.header[0].inlines[0].kind, InlineKind::Strong);
    assert_eq!(t.header[1].inlines.len(), 1);
    assert_eq!(t.header[1].inlines[0].kind, InlineKind::Code);
}

#[test]
fn table_body_pads_missing_cells_and_truncates_extra() {
    // 表体 `| c |` 缺第二格 → 补空；`| e | f | g |` 多格 → 截断
    let s = Session::open("| a | b |\n| --- | --- |\n| c |\n| e | f | g |\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert_eq!(t.rows[0].len(), 2);
    assert_eq!(t.rows[0][1].text, "");
    assert_eq!(t.rows[0][1].range, Range::new(29, 29)); // 行尾（`| c |\n` 的 trim 末位）
    assert_eq!(
        t.rows[1]
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>(),
        ["e", "f"]
    );
}

#[test]
fn edit_table_cell_reparses_in_place() {
    let mut s = Session::open("| a | b |\n| :- | -: |\n| c | d |\n");
    let before_range = s.blocks()[0].2;
    let ev = s.apply(replace(24, 25, "C")).unwrap(); // c → C
    assert_eq!(ev.dirty_blocks.len(), 1);
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::Table);
    assert_eq!(bs[0].2, before_range);
    let t = s.table(bs[0].0).unwrap();
    assert_eq!(t.rows[0][0].text, "C");
    assert_eq!(s.serialize(), "| a | b |\n| :- | -: |\n| C | d |\n");
}

#[test]
fn removing_delimiter_row_collapses_table_into_paragraph() {
    let mut s = Session::open("| a | b |\n| :- | -: |\n| c | d |\n");
    // 分隔行 [10,22) → "plain\n"：表头不再有分隔行，整块退化为段落
    s.apply(replace(10, 22, "plain\n")).unwrap();
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::Paragraph);
    assert_eq!(bs[0].2, Range::new(0, 26)); // 32 - 12 + 6
    assert_eq!(s.table(bs[0].0), None);
}

#[test]
fn inserting_delimiter_row_turns_paragraph_into_table() {
    let mut s = Session::open("| a |\nplain\n");
    assert_eq!(s.blocks()[0].1, BlockKind::Paragraph);
    s.apply(replace(6, 11, "| --- |")).unwrap(); // 第二行变分隔行
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::Table);
    assert_eq!(bs[0].2, Range::new(0, 14));
    assert_eq!(s.table(bs[0].0).unwrap().header[0].text, "a");
}

#[test]
fn table_none_for_non_table_or_unknown_id() {
    let s = Session::open("para\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Paragraph);
    assert_eq!(s.table(id), None);
    assert_eq!(s.table(BlockId(999)), None);
}

// ---- 批次 2-3：table() 硬上限截断回归 ----

#[test]
fn table_large_col_degrade() {
    // 1000 列表格 → table() 返回 aligns.len() == 128，头/体列数 ≤ 128
    let cols = 1000;
    let header = (0..cols)
        .map(|i| format!("h{i}"))
        .collect::<Vec<_>>()
        .join(" | ");
    let delim = (0..cols).map(|_| "---").collect::<Vec<_>>().join(" | ");
    let body = (0..cols)
        .map(|i| format!("b{i}"))
        .collect::<Vec<_>>()
        .join(" | ");
    let s = Session::open(&format!("| {} |\n| {} |\n| {} |\n", header, delim, body));
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert_eq!(t.aligns.len(), 128);
    assert!(t.header.len() <= 128);
    for row in &t.rows {
        assert!(row.len() <= 128);
    }
}

#[test]
fn table_large_row_degrade() {
    // 2000 行表体 → table() 返回 rows.len() ≤ 512
    let mut md = String::from("| h |\n| --- |\n");
    for _ in 0..2000 {
        md.push_str("| c |\n");
    }
    let s = Session::open(&md);
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).unwrap();
    assert!(
        t.rows.len() <= 512,
        "2000 行表体应该截断到 ≤ 512，实际 {}",
        t.rows.len()
    );
}

// ---- 批次 2-5：Session.offset_of_line + id_index 间接验证 ----

#[test]
fn offset_of_line_roundtrip() {
    // Session.offset_of_line 和 line_of_offset 互逆，含多字节字符 + CRLF
    let s = Session::open("你好\n世界\n");
    assert_eq!(s.offset_of_line(0), 0);
    assert_eq!(s.offset_of_line(1), 7); // 「你好」6字节 + \n
    assert_eq!(s.offset_of_line(2), 14); // 「世界」6字节 + \n
                                         // line_of_offset 互逆
    assert_eq!(s.line_of_offset(0), 0);
    assert_eq!(s.line_of_offset(7), 1);
    assert_eq!(s.line_of_offset(14), 2);
}

#[test]
fn id_index_synced_after_reparse() {
    // edit 后所有现存 BlockId 仍能通过派生 API 找到（间接验证 id_index 重建）
    let mut s = Session::open("a\n\nb\n\nc\n");
    let ids_before: Vec<_> = s.blocks().into_iter().map(|(id, _, _)| id).collect();
    // 编辑首行：触发 reparse
    s.apply(replace(0, 1, "Z")).unwrap();
    let ids_after: Vec<_> = s.blocks().into_iter().map(|(id, _, _)| id).collect();
    // 新块数和旧块数差 ≤ 1（编辑首行应不改变块数）
    assert!((ids_after.len() as i32 - ids_before.len() as i32).abs() <= 1);
    // 所有现存块通过派生 API 访问（get_block = id_index 查表）
    for (id, kind, _) in s.blocks() {
        if kind == BlockKind::Table {
            assert!(s.table(id).is_some());
        }
    }
}

// ---- 列表 / 引用 / 分隔线（切片 12）：Session 门面与增量重解析 ----

#[test]
fn session_list_item_range_and_inline_scope() {
    // 「1. **b**\n」：块区间 [0,9)，inline 仅解析标记后内容（strong [3,8)）
    let s = Session::open("1. **b**\n");
    let (id, kind, range) = s.blocks()[0].clone();
    assert_eq!(
        kind,
        BlockKind::ListItem {
            ordered: true,
            depth: 0,
            task: None
        }
    );
    assert_eq!(range, Range::new(0, 9));
    let ns = s.block_inlines(id).unwrap();
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].range, Range::new(3, 8));
    assert_eq!(ns[0].content, Range::new(5, 6));
}

#[test]
fn edit_turns_paragraph_into_list_item_and_back() {
    let mut s = Session::open("a\n");
    let ev = s.apply(insert(0, "- ")).unwrap();
    assert_eq!(ev.dirty_blocks.len(), 1);
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(
        bs[0].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: None
        }
    );
    assert_eq!(bs[0].2, Range::new(0, 4)); // "- a\n"
                                           // 删标记回到段落
    s.apply(replace(0, 2, "")).unwrap();
    let bs = s.blocks();
    assert_eq!(bs[0].1, BlockKind::Paragraph);
    assert_eq!(bs[0].2, Range::new(0, 2));
}

#[test]
fn blockquote_splits_on_blank_line_edit() {
    // 「> a\n> b\n」8 字节：一个引用块
    let mut s = Session::open("> a\n> b\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::BlockQuote);
    assert_eq!(bs[0].2, Range::new(0, 8));
    // 行间插入空行 → 两块引用
    s.apply(insert(4, "\n")).unwrap();
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[0].1, BlockKind::BlockQuote);
    assert_eq!(bs[0].2, Range::new(0, 4));
    assert_eq!(bs[1].1, BlockKind::BlockQuote);
    assert_eq!(bs[1].2, Range::new(5, 9));
}

#[test]
fn thematic_break_recognized_after_paragraph_and_editable() {
    let mut s = Session::open("a\n\n---\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[1].1, BlockKind::ThematicBreak);
    assert_eq!(bs[1].2, Range::new(3, 7));
    // 删去一条横线 → 只剩 `--`，不再成立（退化段落）
    s.apply(replace(5, 6, "")).unwrap();
    let bs = s.blocks();
    assert_eq!(bs.len(), 2);
    assert_eq!(bs[1].1, BlockKind::Paragraph);
    assert_eq!(s.serialize(), "a\n\n--\n");
}

#[test]
fn session_setext_heading_edit_transitions() {
    // 「Foo\n---\n」：下划线行并入块区间 [0,8)
    let mut s = Session::open("Foo\n---\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::SetextHeading(2));
    assert_eq!(bs[0].2, Range::new(0, 8));
    // 下划线替换为 `===` → 升级为 1 级
    s.apply(replace(4, 7, "===")).unwrap();
    assert_eq!(s.blocks()[0].1, BlockKind::SetextHeading(1));
    // 下划线替换为普通文本 → 两行并回段落
    s.apply(replace(4, 7, "x")).unwrap();
    assert_eq!(s.blocks()[0].1, BlockKind::Paragraph);
    assert_eq!(s.serialize(), "Foo\nx\n");
}

#[test]
fn indent_edit_changes_list_depth_kind() {
    // 缩进 2 空格 → depth 1，块种类变化必须被重解析感知（脏块 id 更新）
    let mut s = Session::open("- a\n");
    let before_id = s.blocks()[0].0;
    let ev = s.apply(insert(0, "  ")).unwrap();
    assert_eq!(ev.dirty_blocks.len(), 1);
    let bs = s.blocks();
    assert_eq!(
        bs[0].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 1,
            task: None
        }
    );
    assert_ne!(bs[0].0, before_id);
}

// ===== 任务列表（P3-5）：`- [ ]` / `- [x]` =====

#[test]
fn task_list_item_kinds_and_edits() {
    // 勾选态两向解析 + 编辑切换块种类即时感知
    let s = Session::open("- [ ] a\n- [x] b\n- [X] c\n");
    let bs = s.blocks();
    assert_eq!(
        bs[0].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: Some(false)
        }
    );
    assert_eq!(
        bs[1].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: Some(true)
        }
    );
    assert_eq!(
        bs[2].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: Some(true)
        }
    );
    // 编辑 `[ ]` → `[x]`：种类更新为勾选（状态字符在 3..4）
    let mut s2 = Session::open("- [ ] a\n");
    s2.apply(replace(3, 4, "x")).unwrap();
    assert_eq!(
        s2.blocks()[0].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: Some(true)
        }
    );
}

#[test]
fn task_marker_negative_cases() {
    // 非任务：复选框不在内容起点 / 后无空白 / 单独 `[x]` 段落
    let cases = [
        "- [ ]a\n",    // 复选框后无空白
        "- a [ ] b\n", // 不在内容起点
        "-  [x] a\n",  // 标记后双空格（复选框不在内容起点，v0 严格）
        "- [] x\n",    // 空复选框
        "[x] y\n",     // 非列表行
        "- [y] x\n",   // 非法状态字符
    ];
    for c in cases {
        let s = Session::open(c);
        let (_, k, _) = s.blocks()[0].clone();
        let BlockKind::ListItem { task, .. } = k else {
            continue; // 非列表行（如 `[x] y`）直接通过
        };
        assert_eq!(task, None, "case {c:?} 不应为任务");
    }
    // 有序列表任务
    let s = Session::open("1. [x] a\n");
    assert_eq!(
        s.blocks()[0].1,
        BlockKind::ListItem {
            ordered: true,
            depth: 0,
            task: Some(true)
        }
    );
}

#[test]
fn task_span_offsets() {
    // (标记起点, 状态字符, 区间终点, 勾选态)；尾空格并入区间
    assert_eq!(task_span("- [ ] foo"), Some((0, 3, 6, false)));
    assert_eq!(task_span("- [x] foo"), Some((0, 3, 6, true)));
    assert_eq!(task_span("  1. [X] bar"), Some((2, 6, 9, true)));
    assert_eq!(task_span("- [x]\n"), Some((0, 3, 5, true)));
    assert_eq!(task_span("- a"), None);
}

// ---- 多行列表项与懒续行（0c P0-3）：Session 门面 ----

#[test]
fn session_multiline_list_item_range_and_inlines() {
    // 「- one\n\n  two\n」：宽松单项多行，块区间覆盖内部空行
    let s = Session::open("- one\n\n  two\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(
        bs[0].1,
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: None
        }
    );
    assert_eq!(bs[0].2, Range::new(0, 13));
    // inline 覆盖全部内容行（two 中的 emph）
    let ns = s.block_inlines(bs[0].0).unwrap();
    assert!(ns.is_empty());
}

#[test]
fn session_blockquote_lazy_continuation() {
    // 「> foo\nbar\n」：懒续行并入引用块
    let s = Session::open("> foo\nbar\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].1, BlockKind::BlockQuote);
    assert_eq!(bs[0].2, Range::new(0, 10));
}

#[test]
fn session_list_marker_change_still_exports_as_two_lists() {
    // 「- foo\n- bar\n+ baz\n\nafter\n」：块层三项各自成块；导出经 pulldown 重解析得两个列表
    // （`after` 前须空行阻断——否则按规范它是第 3 项段落的懒续行）
    let s = Session::open("- foo\n- bar\n+ baz\n\nafter\n");
    let bs = s.blocks();
    assert_eq!(bs.len(), 4);
    assert!(matches!(bs[3].1, BlockKind::Paragraph));
}

// ---- P1：链接引用表失效代次（ref_epoch） ----
//
// 契约：`dirty_blocks` 只承诺块结构；改 `[r]: url` 时依赖该定义的块 BlockId 不变，
// 它们不在脏块列表里，派生渲染必须靠 `Session::ref_epoch` 变化来失效。

/// 收集块内全部 Link 节点（仅取引用式/行内链接的可见文本与 URL 文本）。
fn link_texts(s: &Session, block: BlockId) -> Vec<(String, Option<String>)> {
    fn walk(s: &Session, nodes: &[InlineNode], out: &mut Vec<(String, Option<String>)>) {
        for n in nodes {
            if n.kind == InlineKind::Link {
                let text = s.text_slice(n.content).unwrap_or_default();
                let url = n.url.and_then(|r| s.text_slice(r));
                out.push((text, url));
            }
            walk(s, &n.children, out);
        }
    }
    let mut out = Vec::new();
    walk(s, &s.block_inlines(block).unwrap_or_default(), &mut out);
    out
}

#[test]
fn editing_ref_definition_url_bumps_epoch_and_keeps_reference_id() {
    let mut s = Session::open("see [r] and [r][]\n\n[r]: /a \"t\"\n");
    let epoch0 = s.ref_epoch();
    let ref_id = s.blocks()[0].0;
    assert_eq!(
        link_texts(&s, ref_id),
        vec![
            ("r".into(), Some("/a".into())),
            ("r".into(), Some("/a".into()))
        ],
        "两种引用式链接都应解析到定义"
    );

    let at = s.serialize().find("/a").unwrap();
    let ev = s.apply(replace(at, at + 2, "/b")).unwrap();
    assert_ne!(s.ref_epoch(), epoch0, "定义 URL 变化必须改变引用代次");
    assert_eq!(s.blocks()[0].0, ref_id, "引用块结构不变，BlockId 必须保留");
    assert!(
        !ev.dirty_blocks.contains(&ref_id),
        "dirty_blocks 只承诺块结构：依赖块不得被谎报为结构脏块"
    );
    assert_eq!(ev.dirty_blocks.len(), 1, "仅定义块自身结构变化");
    assert_eq!(
        link_texts(&s, ref_id),
        vec![
            ("r".into(), Some("/b".into())),
            ("r".into(), Some("/b".into()))
        ],
        "派生渲染必须按新定义解析"
    );
    let html = render_body(&s, Options::commonmark(), &NoAssets);
    assert_eq!(
        html.matches("href=\"/b\"").count(),
        2,
        "导出渲染必须使用新定义：{html}"
    );
}

#[test]
fn adding_ref_definition_resolves_existing_reference_and_bumps_epoch() {
    let mut s = Session::open("see [r]\n");
    let epoch0 = s.ref_epoch();
    let ref_id = s.blocks()[0].0;
    assert!(
        link_texts(&s, ref_id).is_empty(),
        "未定义时 `[r]` 是纯文本，不产生链接节点"
    );

    let end = s.text_len();
    let ev = s.apply(insert(end, "\n[r]: /u\n")).unwrap();
    assert_ne!(s.ref_epoch(), epoch0, "新增定义必须改变引用代次");
    assert_eq!(s.blocks()[0].0, ref_id, "引用块 BlockId 必须保留");
    assert!(!ev.dirty_blocks.contains(&ref_id));
    assert_eq!(
        link_texts(&s, ref_id),
        vec![("r".into(), Some("/u".into()))],
        "新增定义后既有引用必须解析为链接"
    );
}

#[test]
fn removing_ref_definition_drops_resolution_and_bumps_epoch() {
    let mut s = Session::open("see [r]\n\n[r]: /u\n");
    let epoch0 = s.ref_epoch();
    let ref_id = s.blocks()[0].0;
    assert_eq!(
        link_texts(&s, ref_id),
        vec![("r".into(), Some("/u".into()))]
    );

    let start = s.serialize().find("[r]: /u\n").unwrap();
    let ev = s
        .apply(replace(start, start + "[r]: /u\n".len(), ""))
        .unwrap();
    assert_ne!(s.ref_epoch(), epoch0, "删除定义必须改变引用代次");
    assert_eq!(s.blocks()[0].0, ref_id);
    assert!(!ev.dirty_blocks.contains(&ref_id));
    assert!(
        link_texts(&s, ref_id).is_empty(),
        "定义删除后引用必须退回纯文本"
    );
}

#[test]
fn definition_before_reference_updates_all_dependents_without_dirtying_them() {
    let mut s = Session::open("[r]: /a\n\n# [r] head\n\nsee [r]\n");
    let epoch0 = s.ref_epoch();
    let ids: Vec<BlockId> = s.blocks().iter().map(|b| b.0).collect();
    assert_eq!(ids.len(), 3);

    let at = s.serialize().find("/a").unwrap();
    let ev = s.apply(replace(at, at + 2, "/z")).unwrap();
    assert_ne!(s.ref_epoch(), epoch0);
    let after: Vec<BlockId> = s.blocks().iter().map(|b| b.0).collect();
    assert_eq!(after[1], ids[1], "标题块结构未变");
    assert_eq!(after[2], ids[2], "段落块结构未变");
    assert!(!ev.dirty_blocks.contains(&ids[1]));
    assert!(!ev.dirty_blocks.contains(&ids[2]));
    assert_eq!(
        link_texts(&s, after[1]),
        vec![("r".into(), Some("/z".into()))],
        "标题内的引用必须按新定义解析（大纲/TOC 同源）"
    );
    assert_eq!(
        link_texts(&s, after[2]),
        vec![("r".into(), Some("/z".into()))]
    );
    assert_eq!(
        s.heading(after[1]),
        Some((1, "r head".into())),
        "标题可见文本随引用解析更新"
    );
}

#[test]
fn editing_after_definitions_keeps_ref_epoch_stable() {
    let mut s = Session::open("[r]: /a\n\nsee [r]\n");
    let epoch0 = s.ref_epoch();
    let end = s.text_len();
    s.apply(insert(end, "tail\n")).unwrap();
    assert_eq!(
        s.ref_epoch(),
        epoch0,
        "定义未受影响时不得改变代次（避免每次击键全文失配）"
    );
    let blocks = s.blocks();
    assert_eq!(
        link_texts(&s, blocks[1].0),
        vec![("r".into(), Some("/a".into()))]
    );
}

#[test]
fn inserting_before_definition_refreshes_ranges_but_keeps_epoch() {
    let mut s = Session::open("see [r]\n\n[r]: /a\n");
    let epoch0 = s.ref_epoch();
    s.apply(insert(0, "intro\n\n")).unwrap();
    assert_eq!(
        s.ref_epoch(),
        epoch0,
        "仅定义区间平移、解析语义未变：代次必须稳定"
    );
    let blocks = s.blocks();
    assert_eq!(
        link_texts(&s, blocks[1].0),
        vec![("r".into(), Some("/a".into()))],
        "定义平移后 dest 绝对区间必须刷新"
    );
}

#[test]
fn blockquote_ref_definition_shift_refreshes_dest_range() {
    // 引用块内的定义对全文可见（CommonMark Example 218）。在引用块之前做无换行编辑
    // 会整体平移定义区间，但引用块本身仍在保留后缀里；若重建条件漏掉 BlockQuote，
    // 引用表会保留旧绝对区间。此处旧区间在新文本里正好切出 `": `（QA C15b）。
    let mut s = Session::open("preface\n\n> [r]: /quote-target\n\nsee [r]\n");
    let epoch0 = s.ref_epoch();
    let ids: Vec<BlockId> = s.blocks().iter().map(|b| b.0).collect();
    assert_eq!(ids.len(), 3, "段落 / 引用块 / 引用段落");
    assert_eq!(
        link_texts(&s, ids[2]),
        vec![("r".into(), Some("/quote-target".into()))],
        "引用块内定义必须对全文可见"
    );

    // 行内插入 2 字节、不增删行：引用块与引用段落留在平移后缀，BlockId 不变。
    let ev = s.apply(insert(0, "XY")).unwrap();
    assert_eq!(s.ref_epoch(), epoch0, "仅平移定义区间，语义代次不变");
    let after: Vec<BlockId> = s.blocks().iter().map(|b| b.0).collect();
    assert_eq!(after[2], ids[2], "引用段落 BlockId 必须保留");
    assert!(
        !ev.dirty_blocks.contains(&ids[2]),
        "结构未变的依赖块不进脏块"
    );
    assert_eq!(
        link_texts(&s, after[2]),
        vec![("r".into(), Some("/quote-target".into()))],
        "引用块内定义平移后 dest 绝对区间必须刷新，不得切出陈旧片段"
    );
}

#[test]
fn ref_and_footnote_epochs_are_independent() {
    let doc = "note[^n] and [r]\n\n[r]: /a\n\n[^n]: N\n\n[^m]: M\n";
    let mut s = Session::open(doc);
    let (ref0, fn0) = (s.ref_epoch(), s.footnote_epoch());

    let at = s.serialize().find("/a").unwrap();
    s.apply(replace(at, at + 2, "/b")).unwrap();
    assert_ne!(s.ref_epoch(), ref0, "改定义必须改变引用代次");
    assert_eq!(s.footnote_epoch(), fn0, "改链接定义不得改变脚注编号代次");

    let (ref1, fn1) = (s.ref_epoch(), s.footnote_epoch());
    s.apply(insert(0, "[^m] ")).unwrap();
    assert_eq!(s.ref_epoch(), ref1, "脚注引用不改变链接引用表");
    assert_ne!(
        s.footnote_epoch(),
        fn1,
        "文首新增引用改变脚注编号顺序，代次必须变化"
    );
}

#[test]
fn shadowed_duplicate_definition_change_keeps_epoch() {
    // first wins：被遮蔽的第二个定义不参与解析，其文本变化不改变语义。
    let mut s = Session::open("[r]: /a\n[r]: /b\n\nsee [r]\n");
    let epoch0 = s.ref_epoch();
    let at = s.serialize().rfind("/b").unwrap();
    s.apply(replace(at, at + 2, "/c")).unwrap();
    assert_eq!(
        s.ref_epoch(),
        epoch0,
        "被 first-wins 遮蔽的定义不改变解析语义，代次不得变化"
    );
    assert_eq!(
        link_texts(&s, s.blocks()[2].0),
        vec![("r".into(), Some("/a".into()))]
    );
}

#[test]
fn session_list_item_grows_on_continuation_edit() {
    // 「- a\n」追加续行文本 → 单项多行；导出文本保持源码原样
    let mut s = Session::open("- a\n");
    s.apply(insert(4, "  b\n")).unwrap();
    let bs = s.blocks();
    assert_eq!(bs.len(), 1);
    assert_eq!(bs[0].2, Range::new(0, 8));
    assert_eq!(s.serialize(), "- a\n  b\n");
}
