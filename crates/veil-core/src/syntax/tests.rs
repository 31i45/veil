use super::inline::sexp;
use super::*;
use crate::range::Range;

// ===== 列表/引用 inline 范围：标记本身不得被误认（切片 12） =====

#[test]
fn list_item_inline_starts_after_marker() {
    // 「- **a**」：标记占 [0,2)，strong 从 2 起（逐字节：-=0 ' '=1 *=2 *=3 a=4 *=5 *=6）
    let b = Buffer::new("- **a**\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    assert_eq!(sexp(&s.inlines(&b, id).unwrap()), "Strong[2..7 c=4..5]");
    // 无序标记 `*` 自身不得被解析为 emph
    let b2 = Buffer::new("* a\n");
    let s2 = Syntax::new(&b2);
    let id2 = s2.blocks()[0].id;
    assert!(s2.inlines(&b2, id2).unwrap().is_empty());
}

#[test]
fn emphasis_spans_expose_triple_star_structure() {
    // `***b***` → Emph 在外、Strong 在内；最内层优先（内容长度升序）
    let spans = emphasis_spans("***b***");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].kind, InlineKind::Strong);
    assert_eq!(spans[0].open, Range::new(1, 3));
    assert_eq!(spans[0].content, Range::new(3, 4));
    assert_eq!(spans[0].close, Range::new(4, 6));
    assert_eq!(spans[1].kind, InlineKind::Emph);
    assert_eq!(spans[1].open, Range::new(0, 1));
    assert_eq!(spans[1].content, Range::new(1, 6));
    assert_eq!(spans[1].close, Range::new(6, 7));
}

#[test]
fn emphasis_spans_skip_code_and_unmatched_markers() {
    // 代码段内的 `*` 不产生强调；未闭合的 `**` 同理
    assert!(emphasis_spans("`*a*`").is_empty());
    assert!(emphasis_spans("**未闭合").is_empty());
    // 两段独立斜体各为一对，中间的空白不属于任何结构
    let spans = emphasis_spans("*a* *b*");
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].content, Range::new(1, 2));
    assert_eq!(spans[1].content, Range::new(5, 6));
}

#[test]
fn blockquote_inlines_per_line_after_marker() {
    // 「> **a**\n> b *c*」：行 1 strong [2,7)，行 2 emph [12,15)
    let b = Buffer::new("> **a**\n> b *c*\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    assert_eq!(
        sexp(&s.inlines(&b, id).unwrap()),
        "Strong[2..7 c=4..5] Emph[12..15 c=13..14]"
    );
}

#[test]
fn quote_link_ref_def_visible_document_wide() {
    // Example 218：引用块内的定义对全文档可见，且定义行自身不产生 inline
    let b = Buffer::new("[foo]\n\n> [foo]: /url\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 2);
    assert_eq!(
        sexp(&s.inlines(&b, s.blocks()[0].id).unwrap()),
        "Link[0..5 c=1..4 url=16..20]"
    );
    assert!(s.inlines(&b, s.blocks()[1].id).unwrap().is_empty());
    // 定义不能打断进行中段落：剥离视图为单段落时不注册（与顶层规则一致）
    let b2 = Buffer::new("[foo]\n\n> text\n> [foo]: /url\n");
    let s2 = Syntax::new(&b2);
    assert!(s2.inlines(&b2, s2.blocks()[0].id).unwrap().is_empty());
}

#[test]
fn thematic_break_has_no_inlines() {
    let b = Buffer::new("---\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    assert_eq!(s.inlines(&b, id), Some(Vec::new()));
}

#[test]
fn math_block_has_no_inlines() {
    // 与 FencedCode 一致：数学块不解析 inline
    let buf = Buffer::new("$$\n$a$ and **b**\n$$\n");
    let s = Syntax::new(&buf);
    let b = &s.blocks()[0];
    assert_eq!(b.kind, BlockKind::Math);
    assert_eq!(s.inlines(&buf, b.id), Some(Vec::new()));
}

#[test]
fn math_source_strips_markers() {
    let cases = [
        ("$$\nx + y\n$$\n", "x + y"),
        ("$$x+y$$\n", "x+y"),
        ("$$\nx\n\ny\n$$\n", "x\n\ny"), // 内部空行保留
        ("$$\nx\n", "x"),               // 未闭合：余下全是内容
        ("$$\n$$\n", ""),               // 空公式
        ("$$\r\nx\r\n$$\r\n", "x"),     // CRLF：\r 随 lines() 剥除
    ];
    for (doc, want) in cases {
        let buf = Buffer::new(doc);
        let s = Syntax::new(&buf);
        let b = &s.blocks()[0];
        assert_eq!(
            s.math_source(&buf, b.id).as_deref(),
            Some(want),
            "doc={doc:?}"
        );
    }
}

#[test]
fn math_source_single_line_edge_cases() {
    // 文末裸 `$$`（无尾随换行）：单行分支不得下溢 panic
    let buf = Buffer::new("$$");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id).as_deref(), Some(""));
    // 有尾随换行：`$$` 走多行分支（空标记对），同为空公式
    let buf = Buffer::new("$$\n");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id).as_deref(), Some(""));
    // `$$$$`：标记长 = 4，按段落（非 Math），故 None
    let buf = Buffer::new("$$$$");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id), None);
    // 正常单行公式剥两侧标记
    let buf = Buffer::new("$$x$$");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id).as_deref(), Some("x"));
    // 标记内空白：trim 只剥行首尾，内容空白原样保留
    let buf = Buffer::new("$$  $$");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id).as_deref(), Some("  "));
}

#[test]
fn math_source_none_for_non_math() {
    let buf = Buffer::new("para\n");
    let s = Syntax::new(&buf);
    assert_eq!(s.math_source(&buf, s.blocks()[0].id), None);
}

#[test]
fn table_delimiter_aligns_all_kinds() {
    let b = Buffer::new("| a | b | c | d |\n| :-- | --: | :-: | --- |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(
        t.aligns,
        [
            CellAlign::Left,
            CellAlign::Right,
            CellAlign::Center,
            CellAlign::None
        ]
    );
}

#[test]
fn table_derivation_strips_container_prefixes() {
    // 引用 / 列表 / details 内表格：单元格文本与区间必须基于剥前缀后的内容。
    let quote = Buffer::new("> | a | b |\n> | --- | --- |\n> | 1 | 2 |\n");
    let s = Syntax::new(&quote);
    assert_eq!(s.blocks()[0].kind, BlockKind::Table);
    let t = s.table(&quote, s.blocks()[0].id).unwrap();
    assert_eq!(t.header[0].text, "a");
    assert_eq!(t.header[1].text, "b");
    assert_eq!(t.rows[0][0].text, "1");
    let r = t.header[0].range;
    assert_eq!(&quote.slice(r.start, r.end), "a");

    let list = Buffer::new("- | k | v |\n  | --- | --- |\n  | 1 | 2 |\n");
    let s = Syntax::new(&list);
    assert_eq!(s.blocks()[0].kind, BlockKind::Table);
    let t = s.table(&list, s.blocks()[0].id).unwrap();
    assert_eq!(t.header[0].text, "k");
    assert_eq!(t.header[1].text, "v");
    let r = t.rows[0][0].range;
    assert_eq!(&list.slice(r.start, r.end), "1");

    let details =
        Buffer::new("<details>\n<summary>S</summary>\n| a |\n| --- |\n| 1 |\n</details>\n");
    let s = Syntax::new(&details);
    let block = &s.blocks()[1];
    assert_eq!(block.kind, BlockKind::Table);
    let t = s.table(&details, block.id).unwrap();
    assert_eq!(t.header[0].text, "a");
    assert_eq!(t.rows[0][0].text, "1");
    let span = s.table_span(&details, block.id).unwrap();
    assert_eq!(
        &details.slice(span.start, span.end),
        "| a |\n| --- |\n| 1 |\n"
    );
}

#[test]
fn table_escaped_pipe_is_not_a_separator() {
    // `| a \| b | c |`：首格内容含转义竖线，切分仍为两格
    let b = Buffer::new("| a \\| b | c |\n| --- | --- |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(t.header.len(), 2);
    assert_eq!(t.header[0].text, "a | b");
    assert_eq!(t.header[1].text, "c");
}

#[test]
fn table_cell_text_visible_and_range_trimmed() {
    // 「| **a** | `c` |」：内容区间各自 trim，可见文本剥标记
    let b = Buffer::new("| **a** | `c` |\n| --- | --- |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(t.header[0].text, "a");
    assert_eq!(t.header[0].range, Range::new(2, 7));
    assert_eq!(t.header[1].text, "c");
    assert_eq!(t.header[1].range, Range::new(10, 13));
}

#[test]
fn table_body_cells_pad_and_truncate() {
    let b = Buffer::new("| a | b |\n| --- | --- |\n| c |\n| e | f | g |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(
        t.rows[0]
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>(),
        ["c", ""]
    );
    assert_eq!(
        t.rows[1]
            .iter()
            .map(|c| c.text.as_str())
            .collect::<Vec<_>>(),
        ["e", "f"]
    );
}

#[test]
fn table_cell_image_shows_alt_text() {
    // 单元格内 Image 的可见文本 = alt（切片 13：导出/网格共用 visible_text）
    let b = Buffer::new("| ![a](p) |\n| --- |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(t.header[0].text, "a");
}

#[test]
fn table_cell_br_and_html_img_visible_text() {
    let b = Buffer::new("| a<br>b | <img src=\"p.png\" alt=\"图\"> |\n| --- | --- |\n");
    let s = Syntax::new(&b);
    let t = s.table(&b, s.blocks()[0].id).unwrap();
    assert_eq!(
        t.header[0].text, "a\nb",
        "<br> 在单元格可见文本中应为硬换行"
    );
    assert_eq!(t.header[1].text, "图", "HTML img 的可见文本应为 alt");
}

#[test]
fn heading_text_strips_atx_and_inline_markers() {
    let buf = Buffer::new("# Title ###\n\n## **B** and `c`\n\n###\n\n# Title#\n\npara\n");
    let s = Syntax::new(&buf);
    let heads: Vec<_> = s
        .blocks()
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::AtxHeading(_)))
        .collect();
    assert_eq!(heads.len(), 4);
    assert_eq!(s.heading(&buf, heads[0].id), Some((1, "Title".into())));
    assert_eq!(s.heading(&buf, heads[1].id), Some((2, "B and c".into())));
    assert_eq!(s.heading(&buf, heads[2].id), Some((3, String::new())));
    // 闭合序列须由空白引出：紧贴文本的 `#` 属内容
    assert_eq!(s.heading(&buf, heads[3].id), Some((1, "Title#".into())));
    // 非标题块返回 None
    let para = s.blocks().last().unwrap().id;
    assert_eq!(s.heading(&buf, para), None);
}

// ===== Setext 标题（0c P0-2）：派生数据与增量 =====

#[test]
fn setext_heading_text_and_level() {
    // 内容行 inline 标记剥除；多行内容合并（保留行间换行）
    let buf = Buffer::new("Foo *bar*\n=========\n\n多行\n内容\n---\n");
    let s = Syntax::new(&buf);
    let heads: Vec<_> = s
        .blocks()
        .iter()
        .filter(|b| matches!(b.kind, BlockKind::SetextHeading(_)))
        .collect();
    assert_eq!(heads.len(), 2);
    assert_eq!(s.heading(&buf, heads[0].id), Some((1, "Foo bar".into())));
    assert_eq!(s.heading(&buf, heads[1].id), Some((2, "多行\n内容".into())));
}

#[test]
fn setext_inlines_exclude_underline() {
    // 「Foo *bar*\n---\n」：emph [4,9) 内容 [5,8)；下划线行不产生节点
    let buf = Buffer::new("Foo *bar*\n---\n");
    let s = Syntax::new(&buf);
    let b = &s.blocks()[0];
    assert_eq!(sexp(&s.inlines(&buf, b.id).unwrap()), "Emph[4..9 c=5..8]");
}

#[test]
fn reparse_paragraph_becomes_setext_on_blank_delete() {
    // 「Foo\n\n===\n」删除空行（旧行 1）→ 段落转 Setext；向前扩展必须重扫段首
    let mut b = Buffer::new("Foo\n\n===\n");
    let mut s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 2);
    b.edit(4, 5, ""); // 删第二个 \n
    s.reparse(&b, 1, 2, 1);
    let got: Vec<_> = s
        .blocks()
        .iter()
        .map(|b| (b.kind.clone(), b.start_line, b.end_line))
        .collect();
    assert_eq!(got, [(BlockKind::SetextHeading(1), 0, 2)]);
}

#[test]
fn reparse_setext_survives_content_edit() {
    // 内容行内编辑不改变块结构（「Foo\n===\n」Foo → Foox）
    let mut b = Buffer::new("Foo\n===\n");
    let mut s = Syntax::new(&b);
    b.edit(3, 3, "x");
    s.reparse(&b, 0, 1, 1);
    assert_eq!(s.blocks()[0].kind, BlockKind::SetextHeading(1));
    assert_eq!((s.blocks()[0].start_line, s.blocks()[0].end_line), (0, 2));
}

#[test]
fn reparse_underline_edit_drops_to_paragraph() {
    // 「Foo\n===\n」下划线改为文本（旧行 1）→ 整体退化为单段落
    let mut b = Buffer::new("Foo\n===\n");
    let mut s = Syntax::new(&b);
    b.edit(4, 7, "x"); // === → x
    s.reparse(&b, 1, 2, 2);
    let got: Vec<_> = s
        .blocks()
        .iter()
        .map(|b| (b.kind.clone(), b.start_line, b.end_line))
        .collect();
    assert_eq!(got, [(BlockKind::Paragraph, 0, 2)]);
}

// ===== 多行列表项与懒续行（0c P0-3）：派生数据与增量 =====

#[test]
fn inlines_multiline_list_item() {
    // 「- **a**\n  *b*\n」：strong 在首行 [2,7)，emph 在续行 [10,13)
    let b = Buffer::new("- **a**\n  *b*\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    assert_eq!(
        sexp(&s.inlines(&b, id).unwrap()),
        "Strong[2..7 c=4..5] Emph[10..13 c=11..12]"
    );
}

#[test]
fn inlines_outer_continuation_chunk() {
    // 外层项续块（首行无标记）：inline 从块起点解析（行 3 `  *c*`，块起 11）
    let b = Buffer::new("* a\n  * b\n\n  *c*\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 3);
    let chunk = &s.blocks()[2];
    assert!(matches!(chunk.kind, BlockKind::ListItem { .. }));
    assert_eq!((chunk.start_line, chunk.end_line), (3, 4));
    assert_eq!(
        sexp(&s.inlines(&b, chunk.id).unwrap()),
        "Emph[13..16 c=14..15]"
    );
}

#[test]
fn blockquote_inlines_with_lazy_line() {
    // 「> **a**\n*b*\n」：懒续行无 `>`，inline 从行首解析
    let b = Buffer::new("> **a**\n*b*\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    assert_eq!(
        sexp(&s.inlines(&b, id).unwrap()),
        "Strong[2..7 c=4..5] Emph[8..11 c=9..10]"
    );
}

#[test]
fn reparse_edit_inside_list_region_rescans_from_region_start() {
    // 「* a\n  * b\n\n  c\n」删空行（旧行 2）→ 续行归属须回走至区域起点重扫
    let mut b = Buffer::new("* a\n  * b\n\n  c\n");
    let mut s = Syntax::new(&b);
    b.edit(10, 11, ""); // 删空行的 \n
    s.reparse(&b, 2, 3, 2);
    let got: Vec<_> = s
        .blocks()
        .iter()
        .map(|b| (b.kind.clone(), b.start_line, b.end_line))
        .collect();
    assert_eq!(
        got,
        [
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None
                },
                0,
                1
            ),
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 1,
                    task: None
                },
                1,
                2
            ),
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None
                },
                2,
                3
            ),
        ]
    );
}

#[test]
fn reparse_list_prefix_items_keep_ids() {
    // 「- a\n- b\n- c\n」编辑第二项内容：首项区间未触编辑，id 保留（干净块不动）
    let mut b = Buffer::new("- a\n- b\n- c\n");
    let mut s = Syntax::new(&b);
    let first_id = s.blocks()[0].id;
    b.edit(6, 7, "B"); // b → B
    s.reparse(&b, 1, 2, 2);
    assert_eq!(s.blocks().len(), 3);
    assert_eq!(s.blocks()[0].id, first_id);
    assert_ne!(s.blocks()[1].id, first_id);
}

#[test]
fn reparse_typing_continuation_extends_list_item() {
    // 「- a\n」末尾追加续行 → 项区间向下生长为 [0,2)
    let mut b = Buffer::new("- a\n");
    let mut s = Syntax::new(&b);
    b.edit(4, 4, "  b\n");
    s.reparse(&b, 1, 1, 2);
    assert_eq!(s.blocks().len(), 1);
    assert_eq!((s.blocks()[0].start_line, s.blocks()[0].end_line), (0, 2));
}

#[test]
fn reparse_lazy_line_joins_blockquote() {
    // 「> a\n\n」在空行（行 1）填入文本 → 懒续行并入引用块
    let mut b = Buffer::new("> a\n\n");
    let mut s = Syntax::new(&b);
    b.edit(4, 4, "b");
    s.reparse(&b, 1, 1, 1);
    let got: Vec<_> = s
        .blocks()
        .iter()
        .map(|b| (b.kind.clone(), b.start_line, b.end_line))
        .collect();
    assert_eq!(got, [(BlockKind::BlockQuote, 0, 2)]);
}

#[test]
fn table_block_has_no_inlines_and_non_table_returns_none() {
    let buf = Buffer::new("| **a** |\n| --- |\n");
    let s = Syntax::new(&buf);
    let b = &s.blocks()[0];
    assert_eq!(b.kind, BlockKind::Table);
    assert_eq!(s.inlines(&buf, b.id), Some(Vec::new()));
    let p = Buffer::new("para\n");
    let s2 = Syntax::new(&p);
    assert_eq!(s2.table(&p, s2.blocks()[0].id), None);
}

// ===== 引用式链接/图片（0c P0-1）：引用表 + 三种形式 =====

fn para_inlines(doc: &str) -> (Syntax, Buffer, Vec<InlineNode>) {
    let b = Buffer::new(doc);
    let s = Syntax::new(&b);
    let p = s
        .blocks()
        .iter()
        .find(|b| b.kind == BlockKind::Paragraph)
        .expect("段落块");
    let nodes = s.inlines(&b, p.id).unwrap();
    (s, b, nodes)
}

#[test]
fn shortcut_link_resolves_via_ref_table() {
    // `[foo]\n\n[foo]: /url "t"`：shortcut 链接；url 指向定义处 dest 绝对区间
    let (_s, b, nodes) = para_inlines("[foo]\n\n[foo]: /url \"t\"\n");
    assert_eq!(sexp(&nodes), "Link[0..5 c=1..4 url=14..18]");
    // url 区间取自定义处源码
    assert_eq!(&b.slice(0, b.len())[14..18], "/url");
}

#[test]
fn full_and_collapsed_reference_links() {
    let (_s, _b, nodes) = para_inlines("[a][x] [b][]\n\n[x]: /u1\n[b]: /u2\n");
    assert_eq!(
        sexp(&nodes),
        "Link[0..6 c=1..2 url=19..22] Link[7..12 c=8..9 url=28..31]"
    );
}

#[test]
fn reference_link_unknown_label_is_text() {
    // 查无定义：无节点；内部 inline 正常解析（`[*foo*]` 的 emph 仍在）
    let (_s, _b, nodes) = para_inlines("[foo] [*bar*]\n");
    assert_eq!(sexp(&nodes), "Emph[7..12 c=8..11]");
}

#[test]
fn reference_label_normalization_case_and_ws() {
    // label 匹配：大小写不敏感 + 内部空白折叠
    let (_s, _b, nodes) = para_inlines("[FOO  bar]\n\n[foo bar]: /u\n");
    assert_eq!(sexp(&nodes), "Link[0..10 c=1..9 url=23..25]");
}

#[test]
fn reference_first_definition_wins() {
    let (_s, b, nodes) = para_inlines("[a]\n\n[a]: /first\n[a]: /second\n");
    let url = nodes[0].url.unwrap();
    assert_eq!(&b.slice(0, b.len())[url.start..url.end], "/first");
}

#[test]
fn reference_image_all_forms() {
    let (_s, _b, nodes) = para_inlines("![a] ![b][x] ![c][]\n\n[a]: /1\n[x]: /2\n[c]: /3\n");
    assert_eq!(
            sexp(&nodes),
            "Image[0..4 c=2..3 url=26..28] Image[5..12 c=7..8 url=34..36] Image[13..19 c=15..16 url=42..44]"
        );
}

#[test]
fn inline_link_wins_over_reference() {
    // `[a](/inline)` 优先于引用式（同 label 有定义也用 inline URL）
    let (_s, _b, nodes) = para_inlines("[a](/inline)\n\n[a]: /ref\n");
    assert_eq!(sexp(&nodes), "Link[0..12 c=1..2 url=4..11]");
}

// ===== GFM 脚注（定义块 / 引用 inline / 派生编号表） =====

#[test]
fn footnote_def_block_and_indented_continuation() {
    // 续行须缩进 ≥4 列（与缩进代码块同口径）；末尾空行不计入块区间
    let b = Buffer::new("正文\n\n[^1]: 第一行\n    续行\n\n尾段\n");
    let s = Syntax::new(&b);
    let kinds: Vec<_> = s.blocks().iter().map(|b| b.kind.clone()).collect();
    assert_eq!(
        kinds,
        [
            BlockKind::Paragraph,
            BlockKind::FootnoteDef,
            BlockKind::Paragraph
        ]
    );
    let def = &s.blocks()[1];
    assert_eq!((def.start_line, def.end_line), (2, 4));
    // 定义块按源码渲染：无 inline（不背叛源码，与 LinkRefDef 一致）
    assert_eq!(s.inlines(&b, def.id), Some(Vec::new()));
}

#[test]
fn footnote_def_never_becomes_link_ref_def() {
    // 判定优先 + parse_link_ref_def 显式排除 `^`：`[^1]: …` 只能是脚注定义
    let b = Buffer::new("[^1]: /url\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 1);
    assert_eq!(s.blocks()[0].kind, BlockKind::FootnoteDef);
    // 文档内 `[^1]` 仍是脚注引用，不是 shortcut 链接
    let b2 = Buffer::new("[^1]\n\n[^1]: /url\n");
    let s2 = Syntax::new(&b2);
    assert_eq!(
        sexp(&s2.inlines(&b2, s2.blocks()[0].id).unwrap()),
        "FootnoteRef[0..4 c=2..3]"
    );
}

#[test]
fn footnote_def_indentation_and_non_continuation() {
    // ≤3 空格合法
    let b = Buffer::new("   [^a]: x\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks()[0].kind, BlockKind::FootnoteDef);
    // 4 空格属缩进代码领地
    let b = Buffer::new("    [^a]: x\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks()[0].kind, BlockKind::IndentedCode);
    // 非缩进续行另起段落
    let b = Buffer::new("[^a]: x\nnot continuation\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 2);
    assert_eq!(s.blocks()[1].kind, BlockKind::Paragraph);
    // 定义不打断进行中段落（与 LinkRefDef 同构）
    let b = Buffer::new("文本\n[^a]: x\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 1);
    assert_eq!(s.blocks()[0].kind, BlockKind::Paragraph);
}

#[test]
fn footnote_ref_skipped_in_code_and_fenced_blocks() {
    // 代码跨度内不解析
    let b = Buffer::new("`[^1]`\n");
    let s = Syntax::new(&b);
    assert_eq!(
        sexp(&s.inlines(&b, s.blocks()[0].id).unwrap()),
        "Code[0..6 c=1..5]"
    );
    // 围栏代码块无 inline
    let b = Buffer::new("```\n[^1]\n```\n");
    let s = Syntax::new(&b);
    assert_eq!(s.inlines(&b, s.blocks()[0].id), Some(Vec::new()));
}

#[test]
fn footnote_ref_not_parsed_in_image_syntax() {
    let b = Buffer::new("![^1]\n");
    let s = Syntax::new(&b);
    assert!(s.inlines(&b, s.blocks()[0].id).unwrap().is_empty());
    // 即使存在同名定义，`![^id]` 仍属图片语法，不得拆出脚注引用
    let b = Buffer::new("![^1]\n\n[^1]: x\n");
    let s = Syntax::new(&b);
    assert!(s.inlines(&b, s.blocks()[0].id).unwrap().is_empty());
}

#[test]
fn footnote_ref_without_definition_still_parsed() {
    // 解析层不依赖定义：缺失定义也产出节点（视图按编号表缺失降级纯文本）
    let b = Buffer::new("无定义 [^ghost]\n");
    let s = Syntax::new(&b);
    assert_eq!(
        sexp(&s.inlines(&b, s.blocks()[0].id).unwrap()),
        "FootnoteRef[10..18 c=12..17]"
    );
    assert_eq!(s.footnote_number("ghost"), Some(1));
    assert_eq!(s.footnote_definition("ghost"), None);
}

#[test]
fn footnote_numbers_follow_first_reference_order() {
    let b = Buffer::new("[^b] [^a] [^b]\n\n[^a]: A\n[^b]: B\n[^c]: C\n");
    let s = Syntax::new(&b);
    // 首次引用顺序：b 先于 a；同 id 重复引用同号
    assert_eq!(s.footnote_number("b"), Some(1));
    assert_eq!(s.footnote_number("a"), Some(2));
    // 未被引用的定义不占号
    assert_eq!(s.footnote_number("c"), None);
    assert_eq!(s.footnote_ids(), ["b", "a"]);
}

#[test]
fn footnote_ref_inside_details_body_is_numbered() {
    // details 正文拆成兄弟块，脚注按文档顺序编号、引用与定义一一对应
    let b = Buffer::new(
        "<details>\n<summary>更多</summary>\n\n正文 [^d]\n\n</details>\n\n[^d]: 定义\n",
    );
    let s = Syntax::new(&b);
    assert_eq!(s.footnote_number("d"), Some(1));
    assert_eq!(s.footnote_ids(), ["d"]);
    assert!(s.footnote_definition("d").is_some());
}

#[test]
fn no_inline_block_kinds_single_source() {
    // 共享判定：代码/数学/表格/分隔线/引用定义/脚注定义/HTML/FrontMatter 无 inline
    for kind in [
        BlockKind::FencedCode(None),
        BlockKind::IndentedCode,
        BlockKind::Math,
        BlockKind::Table,
        BlockKind::ThematicBreak,
        BlockKind::LinkRefDef,
        BlockKind::FootnoteDef,
        BlockKind::HtmlBlock,
        BlockKind::FrontMatter(String::new()),
    ] {
        assert!(kind.has_no_inlines(), "{kind:?}");
    }
    // Details/段落/标题/列表/引用含 inline
    for kind in [
        BlockKind::Details {
            summary: "s".into(),
            open_default: false,
        },
        BlockKind::Paragraph,
        BlockKind::AtxHeading(1),
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: None,
        },
        BlockKind::BlockQuote,
    ] {
        assert!(!kind.has_no_inlines(), "{kind:?}");
    }
}

#[test]
fn footnote_duplicate_definition_first_wins() {
    let b = Buffer::new("[^a]: first\n[^a]: second\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 2);
    let r = s.footnote_definition("a").unwrap();
    assert_eq!(&b.slice(0, b.len())[r.start..r.end], " first");
}

#[test]
fn footnote_chinese_id() {
    let b = Buffer::new("脚注[^中文-id_2]。\n\n[^中文-id_2]: 定义\n");
    let s = Syntax::new(&b);
    assert_eq!(s.footnote_number("中文-id_2"), Some(1));
    assert_eq!(s.footnote_ids(), ["中文-id_2"]);
    let r = s.footnote_definition("中文-id_2").unwrap();
    assert_eq!(&b.slice(0, b.len())[r.start..r.end], " 定义");
}

#[test]
fn footnote_def_inside_blockquote_uses_container_stripping() {
    // 引用块内定义走 LinkRefDef 同一容器剥离路径：定义行不产生 inline，
    // 引用块本身仍为 BlockQuote（不是段落，也不误判成顶层 FootnoteDef）
    let b = Buffer::new("> 引用\n>\n> [^n]: 定义\n");
    let s = Syntax::new(&b);
    assert_eq!(s.blocks().len(), 1);
    assert_eq!(s.blocks()[0].kind, BlockKind::BlockQuote);
    assert!(s.inlines(&b, s.blocks()[0].id).unwrap().is_empty());
    // 定义行紧跟正文（无空行）时按段落续行处理，不能拆成定义
    let b = Buffer::new("> text\n> [^n]: 定义\n");
    let s = Syntax::new(&b);
    assert_eq!(
        sexp(&s.inlines(&b, s.blocks()[0].id).unwrap()),
        "FootnoteRef[9..13 c=11..12]"
    );
}

#[test]
fn reparse_rebuilds_ref_table() {
    // 编辑定义行后引用表同步：改 dest → url 指向新位置
    let mut b = Buffer::new("[a]\n\n[a]: /old\n");
    let mut s = Syntax::new(&b);
    // 把 `/old` 改为 `/new`（同长度，简化行号不变）
    let off = b.len() - 5; // `/old` 起点
    b.edit(off, off + 4, "/new");
    s.reparse(&b, 2, 3, 3);
    let p = s
        .blocks()
        .iter()
        .find(|x| x.kind == BlockKind::Paragraph)
        .unwrap();
    let nodes = s.inlines(&b, p.id).unwrap();
    let url = nodes[0].url.unwrap();
    assert_eq!(&b.slice(0, b.len())[url.start..url.end], "/new");
}

// ===== N3c：`==高亮==` 的跨行/表格边界 =====

#[test]
fn highlight_is_confined_to_one_line() {
    let b = Buffer::new("==a\nb==\n");
    let s = Syntax::new(&b);
    let p = s.blocks()[0].id;
    let nodes = s.inlines(&b, p).unwrap();
    assert!(
        nodes.iter().all(|n| n.kind != InlineKind::Highlight),
        "跨行不得识别为高亮"
    );
}

#[test]
fn highlight_inside_table_cell() {
    let b = Buffer::new("| a |\n| --- |\n| ==x== |\n");
    let s = Syntax::new(&b);
    let id = s.blocks()[0].id;
    let t = s.table(&b, id).unwrap();
    let kinds: Vec<InlineKind> = t.rows[0][0]
        .inlines
        .iter()
        .map(|n| n.kind.clone())
        .collect();
    assert_eq!(kinds, vec![InlineKind::Highlight], "表格单元格内同样生效");
}

// ===== N3b：自定义 Callout 分类 =====

fn registry() -> CalloutRegistry {
    CalloutRegistry::from_json(r##"[{"name":"FIXME","label":"待修复","color":"#c00","icon":"!"}]"##)
}

#[test]
fn custom_callout_is_classified_when_configured() {
    let b = Buffer::new("> [!FIXME] 内容\n> 第二行\n");
    let s = Syntax::new_with_callouts(&b, &registry());
    match &s.blocks()[0].kind {
        BlockKind::Callout(c) => {
            assert_eq!(c.name, "fixme");
            assert_eq!(c.label, "待修复");
            assert_eq!(c.color, [204, 0, 0]);
        }
        other => panic!("应分类为 Callout: {other:?}"),
    }
    // inline 仍按引用块口径（剥 `>`）：`[!FIXME]` 不是行内节点，内容文本照常解析
    let nodes = s.inlines(&b, s.blocks()[0].id).unwrap();
    assert!(
        nodes.iter().all(|n| !n.range.is_empty()),
        "inline 区间不得为空"
    );
}

#[test]
fn custom_callout_name_is_case_insensitive() {
    let b = Buffer::new("> [!fixme] x\n");
    let s = Syntax::new_with_callouts(&b, &registry());
    assert!(matches!(&s.blocks()[0].kind, BlockKind::Callout(c) if c.name == "fixme"));
}

#[test]
fn unknown_callout_falls_back_to_blockquote() {
    for src in ["> [!BOGUS] x\n", "> [!NOTE2] x\n"] {
        let s = Syntax::new_with_callouts(&Buffer::new(src), &registry());
        assert_eq!(
            s.blocks()[0].kind,
            BlockKind::BlockQuote,
            "未知类型回退普通引用块: {src}"
        );
    }
}

#[test]
fn builtin_alerts_win_over_custom_registry() {
    let b = Buffer::new("> [!NOTE] x\n");
    let s = Syntax::new_with_callouts(&b, &registry());
    assert_eq!(
        s.blocks()[0].kind,
        BlockKind::Admonition(AdmonitionType::Note)
    );
}

#[test]
fn five_builtin_alert_types_and_warn_alias() {
    for (src, ty) in [
        ("> [!NOTE] x\n", AdmonitionType::Note),
        ("> [!TIP] x\n", AdmonitionType::Tip),
        ("> [!IMPORTANT] x\n", AdmonitionType::Important),
        ("> [!WARNING] x\n", AdmonitionType::Warning),
        ("> [!CAUTION] x\n", AdmonitionType::Caution),
        ("> [!warn] x\n", AdmonitionType::Warning),
        ("> [!caution] x\n", AdmonitionType::Caution),
    ] {
        let s = Syntax::new(&Buffer::new(src));
        assert_eq!(
            s.blocks()[0].kind,
            BlockKind::Admonition(ty),
            "内置类型识别（大小写不敏感 + WARN 别名）: {src}"
        );
    }
}

#[test]
fn builtin_callout_visual_tokens_are_distinct() {
    // 每种都有统一图标 / 强调色；互不重复，便于真机区分。
    let all = [
        AdmonitionType::Note,
        AdmonitionType::Tip,
        AdmonitionType::Important,
        AdmonitionType::Warning,
        AdmonitionType::Caution,
    ];
    let mut names: Vec<&str> = all.iter().map(|t| t.name()).collect();
    let n = names.len();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), n, "类型名唯一（CSS 类名不冲突）");
    let mut colors: Vec<[u8; 3]> = all.iter().map(|t| t.color()).collect();
    colors.sort_unstable();
    colors.dedup();
    assert_eq!(colors.len(), n, "五种强调色唯一");
    assert!(all
        .iter()
        .all(|t| !t.icon().is_empty() && !t.label().is_empty()));
}

#[test]
fn custom_callout_survives_incremental_reparse() {
    let mut b = Buffer::new("> [!FIXME] x\n");
    let mut s = Syntax::new_with_callouts(&b, &registry());
    // 在正文末尾追加字符（同块内编辑，首行标记不变）
    let at = b.len() - 2;
    b.edit(at, at, "!");
    s.reparse(&b, 0, 1, 1);
    assert!(
        matches!(&s.blocks()[0].kind, BlockKind::Callout(c) if c.name == "fixme"),
        "重解析后仍为自定义 Callout"
    );
}

// ===== G7：容器内 Mermaid 围栏提升 + 源码前缀剥离 =====

/// 取文档中唯一的 Mermaid 块源码正文（`fenced_code_source` 的 body）。
fn mermaid_body(b: &Buffer, s: &Syntax) -> String {
    let block = s
        .blocks()
        .iter()
        .find(|blk| blk.kind == BlockKind::Mermaid)
        .expect("应提升出独立 Mermaid 块");
    s.fenced_code_source(b, block.id).expect("围栏源码").1
}

#[test]
fn quote_mermaid_source_strips_quote_layers() {
    let b = Buffer::new("> ```mermaid\n> flowchart TD\n>     A[x] --> B[y]\n> ```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
}

#[test]
fn nested_quote_mermaid_source_strips_all_layers() {
    let b = Buffer::new("> > ```mermaid\n> > flowchart TD\n> >     A[x] --> B[y]\n> > ```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
}

#[test]
fn list_mermaid_source_strips_only_container_indent() {
    let b = Buffer::new("- 前文\n\n  ```mermaid\n  flowchart TD\n      A[x] --> B[y]\n  ```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
}

#[test]
fn nested_quote_list_mermaid_source_strips_both_prefixes() {
    let b =
        Buffer::new("> - 项目\n>   ```mermaid\n>   flowchart TD\n>     A[x] --> B[y]\n>   ```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n  A[x] --> B[y]");
}

#[test]
fn admonition_mermaid_source_strips_quote_prefix() {
    let b =
        Buffer::new("> [!NOTE] 标题\n> ```mermaid\n> flowchart TD\n>     A[x] --> B[y]\n> ```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
}

#[test]
fn callout_mermaid_source_and_block_kind() {
    let b =
        Buffer::new("> [!FIXME] 标题\n> ```mermaid\n> flowchart TD\n>     A[x] --> B[y]\n> ```\n");
    let s = Syntax::new_with_callouts(&b, &registry());
    let kinds: Vec<BlockKind> = s.blocks().iter().map(|blk| blk.kind.clone()).collect();
    assert!(matches!(kinds[0], BlockKind::Callout(_)), "{kinds:?}");
    assert_eq!(kinds[1], BlockKind::Mermaid);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
    assert_eq!(s.blocks()[1].container.quote_depth, 1);
}

#[test]
fn details_mermaid_source_keeps_relative_indent() {
    let b = Buffer::new(
            "<details>\n<summary>S</summary>\n\n```mermaid\nflowchart TD\n    A[x] --> B[y]\n```\n\n</details>\n",
        );
    let s = Syntax::new(&b);
    assert!(matches!(s.blocks()[0].kind, BlockKind::Details { .. }));
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
}

#[test]
fn top_level_fenced_code_source_is_unchanged() {
    // 顶层围栏代码块的现有行为不得被容器前缀剥离改变。
    let b = Buffer::new("```mermaid\nflowchart TD\n    A[x] --> B[y]\n```\n");
    let s = Syntax::new(&b);
    assert_eq!(mermaid_body(&b, &s), "flowchart TD\n    A[x] --> B[y]");
    let b = Buffer::new("```rust\n    fn f() {}\n```\n");
    let s = Syntax::new(&b);
    let block = &s.blocks()[0];
    assert_eq!(
        s.fenced_code_source(&b, block.id).unwrap().1,
        "    fn f() {}"
    );
}
