use super::*;

use crate::buffer::Buffer;
use crate::syntax::model::{AdmonitionType, BlockKind};

use super::scan::{is_fence, scan_blocks, scan_blocks_meta};

fn kinds(buf: &Buffer) -> Vec<(BlockKind, usize, usize)> {
    scan_blocks(buf, 0, buf.line_count())
}

// ===== B2：容器内表格（引用 / 列表项 / details） =====

fn meta(buf: &Buffer) -> Vec<ScannedBlock> {
    scan_blocks_meta(buf, 0, buf.line_count())
}

#[test]
fn quote_inner_table_becomes_table_block() {
    let b = Buffer::new("> | a | b |\n> | --- | --- |\n> | 1 | 2 |\n");
    let m = meta(&b);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].kind, BlockKind::Table);
    assert_eq!((m[0].start, m[0].end), (0, 3));
    assert_eq!(m[0].container.quote_depth, 1);
}

#[test]
fn nested_quote_inner_table_tracks_depth() {
    let b = Buffer::new("> > | a |\n> > | --- |\n> > | 1 |\n");
    let m = meta(&b);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].kind, BlockKind::Table);
    assert_eq!(m[0].container.quote_depth, 2);
}

#[test]
fn quote_mixed_text_and_table_splits_blocks() {
    // GFM 表体行不要求竖线：表格后的 `> 后文` 无空行分隔时仍是表体行，
    // 因此用引用内空行（`>`）终止表格，验证切段顺序。
    let b = Buffer::new("> 前文\n> | a |\n> | --- |\n>\n> 后文\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::BlockQuote, 0, 1),
            (BlockKind::Table, 1, 3),
            (BlockKind::BlockQuote, 3, 5),
        ]
    );
}

#[test]
fn list_item_inner_table_becomes_table_block() {
    let b = Buffer::new("- | a | b |\n  | --- | --- |\n  | 1 | 2 |\n");
    let m = meta(&b);
    assert_eq!(m.len(), 1, "整项即表格：{m:?}");
    assert_eq!(m[0].kind, BlockKind::Table);
    assert_eq!((m[0].start, m[0].end), (0, 3));
    assert_eq!(m[0].container.list_indent, 2);
}

#[test]
fn details_inner_table_becomes_child_table_block() {
    let b = Buffer::new("<details>\n<summary>S</summary>\n| a |\n| --- |\n| 1 |\n</details>\n");
    let m = meta(&b);
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(matches!(m[0].kind, BlockKind::Details { .. }));
    assert_eq!((m[0].start, m[0].end), (0, 2));
    assert_eq!(m[1].kind, BlockKind::Table);
    assert_eq!((m[1].start, m[1].end), (2, 6));
    assert!(m[1].container.details);
    assert_eq!(m[1].table_lines, Some(3));
}

#[test]
fn non_table_container_content_is_not_reclassified() {
    // 引用内普通段落（含竖线但不构成表格）仍是引用块
    let b = Buffer::new("> a | b\n> --- | not-a-delim\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 2)]);
    // 列表项内普通文本 + 竖线仍为列表项
    let b = Buffer::new("- a | b\n  --- | ???\n");
    assert_eq!(
        kinds(&b),
        [(
            BlockKind::ListItem {
                ordered: false,
                depth: 0,
                task: None,
            },
            0,
            2,
        )]
    );
    // details 内非表格内容保持整块
    let b = Buffer::new("<details>\n<summary>S</summary>\nplain\n</details>\n");
    assert!(matches!(kinds(&b)[0].0, BlockKind::Details { .. }));
}

// ===== G7：容器内 Mermaid 围栏提升 =====

#[test]
fn quote_inner_mermaid_becomes_mermaid_block() {
    let b = Buffer::new("> 前文\n>\n> ```mermaid\n> flowchart TD\n>     A[x] --> B[y]\n> ```\n");
    let m = meta(&b);
    assert_eq!(m.len(), 2, "{m:?}");
    assert_eq!(m[0].kind, BlockKind::BlockQuote);
    assert_eq!((m[0].start, m[0].end), (0, 2));
    assert_eq!(m[1].kind, BlockKind::Mermaid);
    assert_eq!((m[1].start, m[1].end), (2, 6));
    assert_eq!(m[1].container.quote_depth, 1);
    assert_eq!(m[1].container.list_indent, 0);
}

#[test]
fn list_item_inner_mermaid_becomes_mermaid_block() {
    let b = Buffer::new(
        "- 前文\n\n  ```mermaid\n  flowchart TD\n      A[x] --> B[y]\n  ```\n\n  后文\n",
    );
    let m = meta(&b);
    assert_eq!(
        m.iter()
            .map(|b| (b.kind.clone(), b.start, b.end))
            .collect::<Vec<_>>(),
        vec![
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None,
                },
                0,
                2
            ),
            (BlockKind::Mermaid, 2, 6),
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None,
                },
                6,
                8
            ),
        ]
    );
    assert_eq!(m[1].container.list_indent, 2);
    assert_eq!(m[1].container.quote_depth, 0);
}

#[test]
fn admonition_inner_mermaid_becomes_mermaid_block() {
    let b =
        Buffer::new("> [!NOTE] 标题\n> ```mermaid\n> flowchart TD\n>     A[x] --> B[y]\n> ```\n");
    let m = meta(&b);
    assert_eq!(m.len(), 2, "{m:?}");
    assert_eq!(m[0].kind, BlockKind::Admonition(AdmonitionType::Note));
    assert_eq!((m[0].start, m[0].end), (0, 1));
    assert_eq!(m[1].kind, BlockKind::Mermaid);
    assert_eq!(m[1].container.quote_depth, 1);
}

#[test]
fn details_inner_mermaid_becomes_child_mermaid_block() {
    let b = Buffer::new(
            "<details>\n<summary>S</summary>\n\n```mermaid\nflowchart TD\n    A[x] --> B[y]\n```\n\n</details>\n",
        );
    let m = meta(&b);
    assert_eq!(m.len(), 2, "{m:?}");
    assert!(matches!(m[0].kind, BlockKind::Details { .. }));
    assert_eq!(m[1].kind, BlockKind::Mermaid);
    assert!(m[1].container.details);
    assert_eq!(m[1].container.details_depth, 1);
}

// ===== Task 2：容器内 `<details>` 识别 =====

#[test]
fn details_inside_list_item_becomes_details_block() {
    let b = Buffer::new(
        "- 甲容器\n\n  <details>\n  <summary>乙容器</summary>\n\n  乙正文\n\n  </details>\n",
    );
    let m = meta(&b);
    assert_eq!(
        m.iter()
            .map(|b| (b.kind.clone(), b.start, b.end))
            .collect::<Vec<_>>(),
        vec![
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None,
                },
                0,
                2
            ),
            (
                BlockKind::Details {
                    summary: "乙容器".to_string(),
                    open_default: false,
                },
                2,
                4
            ),
            (BlockKind::Paragraph, 5, 6),
        ],
        "{m:?}"
    );
    assert_eq!(m[1].container.list_indent, 2);
    assert_eq!(m[1].container.details_depth, 0);
    assert_eq!(m[2].container.list_indent, 2);
    assert!(m[2].container.details);
    assert_eq!(m[2].container.details_depth, 1);
}

#[test]
fn details_inside_block_quote_becomes_details_block() {
    let b = Buffer::new(
        "> 甲容器\n>\n> <details>\n> <summary>乙容器</summary>\n>\n> 乙正文\n>\n> </details>\n",
    );
    let m = meta(&b);
    assert_eq!(
        m.iter()
            .map(|b| (b.kind.clone(), b.start, b.end))
            .collect::<Vec<_>>(),
        vec![
            (BlockKind::BlockQuote, 0, 2),
            (
                BlockKind::Details {
                    summary: "乙容器".to_string(),
                    open_default: false,
                },
                2,
                4
            ),
            (BlockKind::Paragraph, 5, 6),
        ],
        "{m:?}"
    );
    assert_eq!(m[1].container.quote_depth, 1);
    assert_eq!(m[1].container.list_indent, 0);
    assert_eq!(m[2].container.quote_depth, 1);
    assert_eq!(m[2].container.details_depth, 1);
}

#[test]
fn details_inside_admonition_becomes_details_block() {
    // `[!NOTE]` Callout 与普通引用同规则：内层 `<details>` 提升为独立块，
    // 首段仍是 Admonition（`[!NOTE]` 标题只出现一次），后续 details 子块归属正确。
    let b = Buffer::new(
            "> [!NOTE] 甲容器\n>\n> <details>\n> <summary>乙容器</summary>\n>\n> 乙正文\n>\n> </details>\n",
        );
    let m = meta(&b);
    assert_eq!(
        m.iter()
            .map(|b| (b.kind.clone(), b.start, b.end))
            .collect::<Vec<_>>(),
        vec![
            (BlockKind::Admonition(AdmonitionType::Note), 0, 2),
            (
                BlockKind::Details {
                    summary: "乙容器".to_string(),
                    open_default: false,
                },
                2,
                4,
            ),
            (BlockKind::Paragraph, 5, 6),
        ],
        "{m:?}"
    );
    assert_eq!(m[1].container.quote_depth, 1);
    assert_eq!(m[1].container.details_depth, 0);
    assert_eq!(m[2].container.quote_depth, 1);
    assert_eq!(m[2].container.details_depth, 1);
    assert_eq!(
        m.iter()
            .filter(|b| matches!(b.kind, BlockKind::Admonition(_)))
            .count(),
        1,
        "`[!NOTE]` 标题不得重复成块：{m:?}"
    );
}

#[test]
fn details_inside_callout_keeps_code_and_table_owned() {
    // Callout（提示框）内 details 的 Code / Table 子块须归属 details 层级，
    // 不得因容器类型退回正文形态。
    let b = Buffer::new(
            "> [!TIP]\n> <details>\n> <summary>明细</summary>\n>\n> ```rust\n> fn main() {}\n> ```\n>\n> | a | b |\n> | --- | --- |\n> | 1 | 2 |\n>\n> </details>\n",
        );
    let m = meta(&b);
    assert_eq!(
        m[0].kind,
        BlockKind::Admonition(AdmonitionType::Tip),
        "{m:?}"
    );
    assert_eq!((m[0].start, m[0].end), (0, 1), "{m:?}");
    assert!(
        matches!(m[1].kind, BlockKind::Details { .. }),
        "details 未提升：{m:?}"
    );
    assert_eq!((m[1].start, m[1].end), (1, 3), "{m:?}");
    let code = m
        .iter()
        .find(|b| matches!(b.kind, BlockKind::FencedCode(_)))
        .unwrap_or_else(|| panic!("details 内代码块未识别：{m:?}"));
    assert_eq!((code.start, code.end), (4, 7), "{m:?}");
    assert!(code.container.details);
    assert_eq!(code.container.details_depth, 1);
    assert_eq!(code.container.quote_depth, 1);
    let table = m
        .iter()
        .find(|b| b.kind == BlockKind::Table)
        .unwrap_or_else(|| panic!("details 内表格未识别：{m:?}"));
    assert_eq!((table.start, table.end), (8, 11), "{m:?}");
    assert!(table.container.details);
    assert_eq!(table.container.details_depth, 1);
    assert_eq!(table.container.quote_depth, 1);
}

#[test]
fn details_inside_nested_list_item_tracks_content_column() {
    let b = Buffer::new(
            "- 外层\n  - 乙项\n    <details>\n    <summary>乙容器</summary>\n    乙正文\n    </details>\n",
        );
    let m = meta(&b);
    let pos = m
        .iter()
        .position(|b| matches!(b.kind, BlockKind::Details { .. }))
        .unwrap_or_else(|| panic!("嵌套列表项内 details 未识别：{m:?}"));
    assert_eq!((m[pos].start, m[pos].end), (2, 4), "{m:?}");
    assert_eq!(m[pos].container.list_indent, 4);
    let child = m
        .iter()
        .find(|b| b.kind == BlockKind::Paragraph)
        .unwrap_or_else(|| panic!("details 正文应拆为段落子块：{m:?}"));
    assert_eq!((child.start, child.end), (4, 5), "{m:?}");
    assert_eq!(child.container.list_indent, 4);
    assert_eq!(child.container.details_depth, 1);
}

#[test]
fn non_mermaid_fence_stays_inside_container() {
    // 普通围栏代码块不提升（容器内代码块行为不变）。
    let quote = Buffer::new("> ```rust\n> fn main() {}\n> ```\n");
    assert_eq!(meta(&quote).len(), 1);
    assert_eq!(meta(&quote)[0].kind, BlockKind::BlockQuote);
    let list = Buffer::new("- 前文\n\n  ```rust\n  fn main() {}\n  ```\n");
    assert_eq!(meta(&list).len(), 1);
    assert!(matches!(meta(&list)[0].kind, BlockKind::ListItem { .. }));
    let admonition = Buffer::new("> [!TIP]\n> ```rust\n> fn main() {}\n> ```\n");
    assert_eq!(meta(&admonition).len(), 1);
    assert!(matches!(
        meta(&admonition)[0].kind,
        BlockKind::Admonition(_)
    ));
}

#[test]
fn nested_quote_list_mermaid_tracks_both_containers() {
    let b =
        Buffer::new("> - 项目\n>   ```mermaid\n>   flowchart TD\n>     A[x] --> B[y]\n>   ```\n");
    let m = meta(&b);
    assert_eq!(m.len(), 2, "{m:?}");
    assert_eq!(m[0].kind, BlockKind::BlockQuote);
    assert_eq!(m[1].kind, BlockKind::Mermaid);
    assert_eq!(m[1].container.quote_depth, 1);
    assert_eq!(m[1].container.list_indent, 2);
}

// ===== 链接引用定义（0c P0-1）：识别边界 =====

#[test]
fn link_ref_def_basic_forms() {
    // 基本形态：单行 1 块 1 行
    let b = Buffer::new("[foo]: /url\n");
    assert_eq!(kinds(&b), [(BlockKind::LinkRefDef, 0, 1)]);
    // title 三种引号同行
    for doc in [
        "[foo]: /url \"t\"\n",
        "[foo]: /url 't'\n",
        "[foo]: /url (t)\n",
    ] {
        let b = Buffer::new(doc);
        assert_eq!(kinds(&b), [(BlockKind::LinkRefDef, 0, 1)], "doc={doc:?}");
    }
    // `<…>` dest、可空；`:` 后零空白
    let b = Buffer::new("[foo]:<bar baz>\n");
    assert_eq!(kinds(&b), [(BlockKind::LinkRefDef, 0, 1)]);
    let b = Buffer::new("[foo]: <>\n");
    assert_eq!(kinds(&b), [(BlockKind::LinkRefDef, 0, 1)]);
}

#[test]
fn link_ref_def_multiline() {
    // dest/title 各允许一个换行：`:` 后换行 + title 独占行
    let b = Buffer::new("[foo]:\n/url\n\"title\"\nafter\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::LinkRefDef, 0, 3), (BlockKind::Paragraph, 3, 4)]
    );
}

#[test]
fn link_ref_def_invalid_cases_fall_back_to_paragraph() {
    for doc in [
        "[foo]: /url \"title\" ok\n", // 同行 title 后尾随垃圾（Example 190）
        "[foo]: <bar>(baz)\n",        // title 与 dest 间无空白（Example 201）
        "[foo]:\n",                   // 缺 dest
        "[foo]: /url \"unclosed\n",   // title 未闭合
        "[]: /url\n",                 // 空 label
        "[foo]: /url(baz\n",          // 裸 dest 括号不平衡
    ] {
        let b = Buffer::new(doc);
        assert!(
            matches!(kinds(&b)[0].0, BlockKind::Paragraph),
            "doc={doc:?} kinds={:?}",
            kinds(&b)
        );
    }
    // 缩进 ≥4 列：定义行落入缩进代码块，不注册定义
    assert_eq!(
        kinds(&Buffer::new("    [foo]: /url\n")),
        [(BlockKind::IndentedCode, 0, 1)]
    );
}

#[test]
fn link_ref_def_crossline_invalid_title_keeps_definition() {
    // Example 210：换行后的 title 无效时，定义仍以 dest 结束，title 行成为段落。
    assert_eq!(
        kinds(&Buffer::new("[foo]: /url\n\"title\" ok\n")),
        [(BlockKind::LinkRefDef, 0, 1), (BlockKind::Paragraph, 1, 2)]
    );
}

#[test]
fn link_ref_def_then_text_becomes_paragraph() {
    // Example 192：定义被吸收，后续文本行成段落
    let b = Buffer::new("[foo]: /url\nbar\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::LinkRefDef, 0, 1), (BlockKind::Paragraph, 1, 2)]
    );
    // 连续定义各自成块
    let b = Buffer::new("[a]: /1\n[b]: /2\ntext\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::LinkRefDef, 0, 1),
            (BlockKind::LinkRefDef, 1, 2),
            (BlockKind::Paragraph, 2, 3)
        ]
    );
}

#[test]
fn link_ref_def_does_not_interrupt_paragraph() {
    // 段落中的定义行是普通文本（定义只识别于块起始）
    let b = Buffer::new("foo\n[bar]: /url\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 2)]);
}

// ===== 缩进代码块 / 围栏边界（0c P1） =====

#[test]
fn indented_code_basic_block() {
    let b = Buffer::new("    a simple\n      indented code block\n");
    assert_eq!(kinds(&b), [(BlockKind::IndentedCode, 0, 2)]);
}

#[test]
fn indented_code_blank_lines_continue_and_trailing_trimmed() {
    // 空行暂存：后续 ≥4 列行续块；末尾空行不计入块区间
    let b = Buffer::new("    chunk1\n\n    chunk2\n\n");
    assert_eq!(kinds(&b), [(BlockKind::IndentedCode, 0, 3)]);
    // 纯空白行同样视为空行
    let b = Buffer::new("    chunk1\n  \n    chunk2\n");
    assert_eq!(kinds(&b), [(BlockKind::IndentedCode, 0, 3)]);
}

#[test]
fn indented_code_cannot_interrupt_paragraph() {
    // Example 70：4 空格缩进的行是段落续行，而非 ATX 标题
    let b = Buffer::new("foo\n    # bar\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 2)]);
}

#[test]
fn indented_code_tab_stops() {
    // \t 从列 0 推进到列 4：与 4 空格等价
    assert_eq!(
        kinds(&Buffer::new("\tfoo\n\tbar\n")),
        [(BlockKind::IndentedCode, 0, 2)]
    );
    // 2 空格 + \t 同样到列 4
    assert_eq!(
        kinds(&Buffer::new("  \tfoo\n")),
        [(BlockKind::IndentedCode, 0, 1)]
    );
    // 4 空格 + \t 的续行
    assert_eq!(
        kinds(&Buffer::new("    foo\n\tbar\n")),
        [(BlockKind::IndentedCode, 0, 2)]
    );
}

#[test]
fn indented_code_precedes_block_markers() {
    // Example 48/69：缩进的分隔线/ATX 是代码，不是块标记
    assert_eq!(
        kinds(&Buffer::new("    ***\n")),
        [(BlockKind::IndentedCode, 0, 1)]
    );
    assert_eq!(
        kinds(&Buffer::new("    # foo\n")),
        [(BlockKind::IndentedCode, 0, 1)]
    );
}

#[test]
fn tilde_fence_supported() {
    assert_eq!(
        kinds(&Buffer::new("~~~\naaa\n~~~\n")),
        [(BlockKind::FencedCode(None), 0, 3)]
    );
    // 闭合围栏须同字符：``` 不闭合 ~~~ 围栏
    assert_eq!(
        kinds(&Buffer::new("~~~\naaa\n```\n~~~\n")),
        [(BlockKind::FencedCode(None), 0, 4)]
    );
}

#[test]
fn fence_close_requires_length_and_whitespace_tail() {
    // 闭合 ≥ 开围栏长度（3 个 ~~~ 不闭合 4 个 ~~~~）
    assert_eq!(
        kinds(&Buffer::new("~~~~\naaa\n~~~\n~~~~\n")),
        [(BlockKind::FencedCode(None), 0, 4)]
    );
    // 闭合标记后只允许空白：` ``` aaa ` 是内容（Example 147）
    assert_eq!(
        kinds(&Buffer::new("```\n``` aaa\n```\n")),
        [(BlockKind::FencedCode(None), 0, 3)]
    );
    // 闭合缩进 >3 列不合法（Example 137）：围栏未闭合，吞咽至 EOF（含尾空行）
    assert_eq!(
        kinds(&Buffer::new("```\naaa\n    ```\n")),
        [(BlockKind::FencedCode(None), 0, 4)]
    );
    // 闭合缩进 ≤3 列合法（Example 135）
    assert_eq!(
        kinds(&Buffer::new("```\naaa\n  ```\n")),
        [(BlockKind::FencedCode(None), 0, 3)]
    );
}

#[test]
fn fence_info_backticks_invalid_for_backtick_fence() {
    // Example 138：``` ``` 的 info 含反引号 → 段落
    assert_eq!(
        kinds(&Buffer::new("``` ```\naaa\n")),
        [(BlockKind::Paragraph, 0, 2)]
    );
    // Example 145：``` aa ``` 同理
    assert_eq!(
        kinds(&Buffer::new("``` aa ```\nfoo\n")),
        [(BlockKind::Paragraph, 0, 2)]
    );
    // ~~~ 围栏的 info 可含反引号（Example 146）
    assert_eq!(
        kinds(&Buffer::new("~~~ aa ``` ~~~\nfoo\n~~~\n")),
        [(BlockKind::FencedCode(Some("aa".to_string())), 0, 3)]
    );
}

#[test]
fn fence_requires_three_markers() {
    // `` 只有两个反引号：不是围栏
    assert!(!is_fence("``"));
    assert_eq!(
        kinds(&Buffer::new("``\nfoo\n``\n")),
        [(BlockKind::Paragraph, 0, 3)]
    );
}

// ===== 原始 HTML 块（CommonMark §4.6）：识别边界 =====

#[test]
fn html_block_type6_div_starts_block() {
    // `<div>` 在类型 6 块级标签列表中；空行终止
    let b = Buffer::new("<div>\nfoo\n</div>\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 3)]);
}

#[test]
fn html_block_table_not_type6() {
    // `table` 不在类型 6 列表；`<table>` 独占行为类型 7
    let b = Buffer::new("<table>\nfoo\n</table>\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 3)]);
}

#[test]
fn html_block_type1_script_ends_at_close() {
    let b = Buffer::new("<script>\nfoo\n</script>\nbar\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::HtmlBlock, 0, 3), (BlockKind::Paragraph, 3, 4)]
    );
}

#[test]
fn html_block_type2_comment_ends_at_close() {
    let b = Buffer::new("<!-- foo\nbar -->\nbaz\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::HtmlBlock, 0, 2), (BlockKind::Paragraph, 2, 3)]
    );
}

// ===== 批次 3：白名单 details 块 =====

#[test]
fn details_block_basic_with_summary() {
    // 核心用例：<details><summary>展开</summary>\n\n## 子标题\n\n</details>
    // 整个区间被包成一个 Details 块（内部嵌套块级内容暂时不递归拆分）
    let b = Buffer::new("<details>\n<summary>展开</summary>\n\n## 子标题\n\n</details>\n");
    let ks = kinds(&b);
    assert_eq!(ks.len(), 1);
    match &ks[0].0 {
        BlockKind::Details {
            summary,
            open_default,
        } => {
            assert_eq!(summary, "展开");
            assert!(!*open_default);
        }
        other => panic!("expected Details, got {:?}", other),
    }
    // 块应包含所有 6 行（含尾空行？scan_blocks 通常不吞尾空行）
    assert_eq!(ks[0].2, 6);
}

#[test]
fn details_block_open_attr() {
    let b = Buffer::new("<details open>\n<summary>默认展开</summary>\n\nfoo\n</details>\n");
    let ks = kinds(&b);
    assert!(matches!(
        &ks[0].0,
        BlockKind::Details {
            open_default: true,
            ..
        }
    ));
}

#[test]
fn details_block_default_closed() {
    let b = Buffer::new("<details>\n<summary>S</summary>\n\nx\n</details>\n");
    let ks = kinds(&b);
    assert!(matches!(
        &ks[0].0,
        BlockKind::Details {
            open_default: false,
            ..
        }
    ));
}

#[test]
fn details_block_no_summary_still_valid() {
    let b = Buffer::new("<details>\n\nfoo\n</details>\n");
    let ks = kinds(&b);
    assert!(matches!(&ks[0].0, BlockKind::Details { summary, .. } if summary.is_empty()));
}

#[test]
fn non_whitelist_summary_without_details_is_html_block() {
    // 没有外层 details 的 <summary> —— 仍然在 BLOCK_LEVEL_TAGS 里 → 进 HtmlBlock
    let b = Buffer::new("<summary>单独</summary>\nfoo\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 2)]);
}

#[test]
fn html_block_type6_div_still_html_block() {
    // <div> 仍是 HtmlBlock（白名单外），details 白名单优先不影响它
    let b = Buffer::new("<div>\nfoo\n</div>\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 3)]);
}
