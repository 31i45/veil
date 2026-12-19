use super::*;

use crate::buffer::Buffer;
use crate::syntax::model::BlockKind;

use super::scan::{atx_level, scan_blocks, scan_blocks_meta};
use super::table::parse_table_cells;

fn kinds(buf: &Buffer) -> Vec<(BlockKind, usize, usize)> {
    scan_blocks(buf, 0, buf.line_count())
}

fn meta(buf: &Buffer) -> Vec<ScannedBlock> {
    scan_blocks_meta(buf, 0, buf.line_count())
}

#[test]
fn parse_headings_and_paragraphs() {
    let b = Buffer::new("# T\n\npara\n\n## H2\n");
    assert_eq!(
        kinds(&b),
        vec![
            (BlockKind::AtxHeading(1), 0, 1),
            (BlockKind::Paragraph, 2, 3),
            (BlockKind::AtxHeading(2), 4, 5),
        ]
    );
}

// ===== Front Matter（TASK04-D001 / D002）=====

#[test]
fn yaml_front_matter_closed() {
    let b = Buffer::new("---\ntitle: Veil\n---\nbody\n");
    let ks = kinds(&b);
    assert_eq!(ks[0].0, BlockKind::FrontMatter("title: Veil\n".to_string()));
    assert_eq!(ks[0].2, 3);
    assert_eq!(ks[1], (BlockKind::Paragraph, 3, 4));
}

#[test]
fn toml_front_matter_is_recognized() {
    // TASK04-D001：`+++` 围栏 + TOML key = value 也必须归为 FrontMatter。
    let b = Buffer::new("+++\ntitle = \"Veil\"\n[draft]\nlist = [1, 2]\n+++\nbody\n");
    let ks = kinds(&b);
    assert_eq!(
        ks[0].0,
        BlockKind::FrontMatter("title = \"Veil\"\n\n[draft]\n\nlist = [1, 2]\n".to_string())
    );
    assert_eq!(ks[0].2, 5);
    assert_eq!(ks[1], (BlockKind::Paragraph, 5, 6));
}

#[test]
fn toml_like_plus_text_without_metadata_is_paragraph() {
    // `+++` 后不是 TOML 元数据时不误判（仍按普通段落/分隔线处理，不吞文档）。
    let b = Buffer::new("+++\n普通段落\n+++\n");
    assert_eq!(kinds(&b), vec![(BlockKind::Paragraph, 0, 3)]);
}

#[test]
fn unclosed_front_matter_keeps_last_line() {
    // TASK04-D002：无闭围栏时最后一行属于 body，不能被当成闭围栏排除。
    let b = Buffer::new("---\na: 1\nb: 2");
    let ks = kinds(&b);
    assert_eq!(ks.len(), 1);
    assert_eq!(ks[0].0, BlockKind::FrontMatter("a: 1\n\nb: 2".to_string()));
    assert_eq!(ks[0].2, 3);
}

#[test]
fn yaml_like_dashes_without_metadata_stay_thematic_break() {
    let b = Buffer::new("---\nplain text\n\n---\n");
    assert_eq!(
        kinds(&b),
        vec![
            (BlockKind::ThematicBreak, 0, 1),
            (BlockKind::Paragraph, 1, 2),
            (BlockKind::ThematicBreak, 3, 4),
        ]
    );
}

#[test]
fn table_code_span_pipe_is_not_a_cell_delimiter() {
    // TASK04-D009：code span 内的 `|` 不拆列（GFM）。
    let cells = parse_table_cells("| `x|y` | z |", 0, 2, &RefMap::new());
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[0].text, "x|y");
    assert_eq!(cells[1].text, "z");
}

#[test]
fn table_escaped_pipe_outside_code_still_single_cell() {
    // 对照：`\|` 仍留在同一格，并还原为字面竖线。
    let cells = parse_table_cells("| x\\|y | z |", 0, 2, &RefMap::new());
    assert_eq!(cells.len(), 2);
    assert_eq!(cells[0].text, "x|y");
    assert_eq!(cells[1].text, "z");
}

#[test]
fn single_img_line_is_paragraph_not_html_block() {
    // 单独成行的 `<img>` 交给行内渲染（缩略图/占位 + alt），不再退化为源码卡。
    let b = Buffer::new("<img src=\"a.png\" alt=\"图\">\n\n<img src=\"b.png\"> trailing\n");
    assert_eq!(
        kinds(&b),
        vec![(BlockKind::Paragraph, 0, 1), (BlockKind::Paragraph, 2, 3),]
    );
}

#[test]
fn unclosed_fence_swallows_to_eof() {
    let b = Buffer::new("a\n```\nb\nc\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::FencedCode(None), 1, 5)
        ]
    );
}

#[test]
fn closed_fence_then_paragraph() {
    let b = Buffer::new("```\nx\n```\nb\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::FencedCode(None), 0, 3),
            (BlockKind::Paragraph, 3, 4)
        ]
    );
}

#[test]
fn atx_requires_space_or_eol() {
    assert_eq!(atx_level("#tag"), None); // GFM：`#tag` 不是标题
    assert_eq!(atx_level("# t"), Some(1));
    assert_eq!(atx_level("#"), Some(1));
    assert_eq!(atx_level("####### x"), None); // 7 个 # 超出 1–6
}

#[test]
fn empty_doc_has_no_blocks() {
    assert!(kinds(&Buffer::new("")).is_empty());
}

#[test]
fn atx_levels_one_to_six() {
    for n in 1..=6usize {
        let t = format!("{} h", "#".repeat(n));
        assert_eq!(atx_level(&t), Some(n as u8));
    }
}

#[test]
fn paragraph_interrupted_by_fence_without_blank() {
    // GFM：围栏可直接打断段落，无需空行
    let b = Buffer::new("a\n```\nb\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::FencedCode(None), 1, 4)
        ]
    );
}

#[test]
fn whitespace_only_line_is_blank() {
    let b = Buffer::new("a\n \nb\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::Paragraph, 2, 3)]
    );
}

#[test]
fn indented_atx_recognized() {
    // v0 简化：trim_start 后判定，不限缩进量（GFM 仅允许 ≤3 空格）
    let b = Buffer::new("  ## h\n");
    assert_eq!(kinds(&b), [(BlockKind::AtxHeading(2), 0, 1)]);
}

#[test]
fn crlf_doc_block_structure() {
    // CRLF：\r 残留在行尾，trim 视为空白；块结构不受影响
    let b = Buffer::new("# T\r\n\r\npara\r\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::AtxHeading(1), 0, 1),
            (BlockKind::Paragraph, 2, 3)
        ]
    );
}

// ===== 列表项 / 引用块 / 分隔线（切片 12）：识别与边界 =====

#[test]
fn list_items_unordered_and_ordered() {
    // 缩进 0/2 → depth 0/1；有序标记保留种类。
    // 「  2) d」（0c P0-3）：缩进 2 < 「1. c」内容列 3 → 反缩进闭合该项，弹栈后
    // 顶层自由开项（起始号非 1 亦可，Ex 302 同型）→ 顶层兄弟项。
    let b = Buffer::new("- a\n  - b\n1. c\n  2) d\n");
    assert_eq!(
        kinds(&b),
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
                    ordered: true,
                    depth: 0,
                    task: None
                },
                2,
                3
            ),
            (
                BlockKind::ListItem {
                    ordered: true,
                    depth: 1,
                    task: None
                },
                3,
                4
            ),
        ]
    );
}

#[test]
fn list_marker_requires_blank_or_eol() {
    // GFM：`-tag` 与 `1.x` 均非列表；裸标记（空项）合法
    assert_eq!(
        kinds(&Buffer::new("-tag\n")),
        [(BlockKind::Paragraph, 0, 1)]
    );
    assert_eq!(kinds(&Buffer::new("1.x\n")), [(BlockKind::Paragraph, 0, 1)]);
    assert_eq!(
        kinds(&Buffer::new("-\n")),
        [(
            BlockKind::ListItem {
                ordered: false,
                depth: 0,
                task: None
            },
            0,
            1
        )]
    );
    // 10 位数字超出 v0 有序标记上限
    assert_eq!(
        kinds(&Buffer::new("1234567890. x\n")),
        [(BlockKind::Paragraph, 0, 1)]
    );
}

#[test]
fn list_depth_caps_at_eight() {
    // 深层嵌套：每层 `  - ` 深入一级，depth = 层数、上限 8
    let mut doc = String::new();
    for k in 0..10usize {
        doc.push_str(&" ".repeat(2 * k));
        doc.push_str("- x\n");
    }
    let b = Buffer::new(&doc);
    let got = kinds(&b);
    assert_eq!(got.len(), 10);
    for (k, (kind, s, e)) in got.iter().enumerate() {
        let BlockKind::ListItem { depth, .. } = kind else {
            panic!("line {k} 应为列表项");
        };
        assert_eq!(*depth, k.min(8) as u8, "line {k}");
        assert_eq!((*s, *e), (k, k + 1));
    }
}

#[test]
fn list_interrupts_paragraph() {
    // GFM：列表项可打断段落（无需空行）
    let b = Buffer::new("a\n- b\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (
                BlockKind::ListItem {
                    ordered: false,
                    depth: 0,
                    task: None
                },
                1,
                2
            )
        ]
    );
}

#[test]
fn task_span_parses_checkbox_variants() {
    // (缩进起, 状态字符, 区间终点含尾空格, 勾选态)；边角逐条钉死
    assert_eq!(task_span("- [ ] a\n"), Some((0, 3, 6, false)));
    assert_eq!(task_span("- [x] a\n"), Some((0, 3, 6, true)));
    assert_eq!(task_span("- [X] a\n"), Some((0, 3, 6, true)));
    assert_eq!(task_span("+ [x] a\n"), Some((0, 3, 6, true)));
    assert_eq!(task_span("* [x] a\n"), Some((0, 3, 6, true)));
    assert_eq!(task_span("1. [x] a\n"), Some((0, 4, 7, true)));
    assert_eq!(task_span("  - [ ] a\n"), Some((2, 5, 8, false)));
    assert_eq!(task_span("- [x]\n"), Some((0, 3, 5, true))); // 行尾项
    assert_eq!(task_span("- [x]  a\n"), Some((0, 3, 6, true))); // 只并入一个空白
                                                                // 非任务
    assert_eq!(task_span("- [ ]a\n"), None); // 后无空白
    assert_eq!(task_span("- a [ ] b\n"), None); // 不在内容起点
    assert_eq!(task_span("-  [x] a\n"), None); // 标记后双空格（v0 严格）
    assert_eq!(task_span("- [] a\n"), None); // 空复选框
    assert_eq!(task_span("- [y] a\n"), None); // 非法状态
    assert_eq!(task_span("- a\n"), None); // 普通列表项
}

#[test]
fn blockquote_groups_consecutive_marker_lines() {
    let b = Buffer::new("> a\n> b\n\n> c\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::BlockQuote, 0, 2), (BlockKind::BlockQuote, 3, 4)]
    );
}

#[test]
fn blockquote_requires_gt_and_interrupts_paragraph() {
    let b = Buffer::new("a\n> b\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::BlockQuote, 1, 2)]
    );
    // 0c P0-3：无 `>` 的段落文本行按懒续行并入引用块
    assert_eq!(
        kinds(&Buffer::new("> a\nb\n")),
        [(BlockKind::BlockQuote, 0, 2)]
    );
}

#[test]
fn thematic_break_variants() {
    for line in ["---", "***", "___", "- - -", "* * *", "_ _ _", "----"] {
        let b = Buffer::new(&format!("{line}\n"));
        assert_eq!(
            kinds(&b),
            [(BlockKind::ThematicBreak, 0, 1)],
            "line={line:?}"
        );
    }
    // 不足 3 或混入异字符 → 非分隔线
    for line in ["--", "-*-", "**", "__"] {
        let b = Buffer::new(&format!("{line}\n"));
        assert_ne!(
            kinds(&b),
            [(BlockKind::ThematicBreak, 0, 1)],
            "line={line:?}"
        );
    }
}

#[test]
fn thematic_break_wins_over_list_marker_at_block_start() {
    // `---` 不是列表项（列表标记后须为空白或行尾）；块起始恒为分隔线
    // （setext 下划线只识别于段落续行位置，见下方 Setext 组）
    let b = Buffer::new("---\n");
    assert_eq!(kinds(&b), [(BlockKind::ThematicBreak, 0, 1)]);
}

#[test]
fn html_hr_line_becomes_thematic_break() {
    // REN-SWEEP-005：独立 `<hr>` 行等价分隔线，不再落进 HtmlBlock 代码卡。
    for line in ["<hr>", "<HR>", "<hr/>", "<hr />", "<hr  />"] {
        let b = Buffer::new(&format!("a\n\n{line}\n\nb\n"));
        assert_eq!(
            kinds(&b),
            [
                (BlockKind::Paragraph, 0, 1),
                (BlockKind::ThematicBreak, 2, 3),
                (BlockKind::Paragraph, 4, 5),
            ],
            "line={line:?}"
        );
    }
    // 带属性/其他内容的行仍走 HTML 块（白名单不放宽、也不误判）。
    let b = Buffer::new("<hr class=\"x\">\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 1)]);
    let b = Buffer::new("<hr> tail\n");
    assert_eq!(kinds(&b), [(BlockKind::HtmlBlock, 0, 1)]);
    // 段落后的 `<hr>` 可打断段落（类型 6 打断规则不变）。
    let b = Buffer::new("para\n<hr>\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::ThematicBreak, 1, 2)
        ]
    );
}

// ===== 多行列表项 / 宽松列表 / 懒续行（0c P0-3）=====
//
// CommonMark 0.31.2 §5.2/§5.3：列表项以「内容列」吸纳后续行——续行缩进 ≥ 内容列
// （内容列 = 标记缩进 + 标记宽 W + 空白数 N；N ≥ 5 或内容为空时取 W+1），项间/项内
// 空行不终止列表（宽松列表）；段落可直接懒续行（无需缩进），可打断段落的块
// （ATX/围栏/分隔线/非空列表标记/引用）不可懒续。块起始的列表标记要求缩进 ≤3。
// 已知分歧（钉死）：制表位按字节计（Tabs 增量）；项内围栏吞咽按 v0 规则（闭合
// 围栏任意缩进）；项内缩进代码/HTML 块的内部结构不解析（归 P1/P2）。

fn li(ordered: bool, depth: u8, s: usize, e: usize) -> (BlockKind, usize, usize) {
    (
        BlockKind::ListItem {
            ordered,
            depth,
            task: None,
        },
        s,
        e,
    )
}

#[test]
fn list_item_continuation_lines_join_same_block() {
    // 续行缩进 ≥ 内容列（2）即并入项
    let b = Buffer::new("- foo\n  bar\n  baz\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3)]);
    // 空行不终止列表：两个空行后仍是项内容（Example 262）
    let b = Buffer::new("- foo\n\n\n  bar\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 4)]);
    // Example 256：项间空行 + 宽松
    let b = Buffer::new("- one\n\n  two\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3)]);
}

#[test]
fn list_item_content_column_rules() {
    // Example 277：`-  foo` → 内容列 3；`   bar` 并入
    let b = Buffer::new("-  foo\n\n   bar\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3)]);
    // Example 271：`  10.  foo` → 内容列 8；`           bar`（11 ≥ 8）并入
    let b = Buffer::new("  10.  foo\n\n           bar\n");
    assert_eq!(kinds(&b), [li(true, 1, 0, 3)]);
    // Example 273：N=5 → 内容列 = W+1 = 3；`   paragraph` 并入
    let b = Buffer::new("1.     indented code\n\n   paragraph\n\n       more code\n");
    assert_eq!(kinds(&b), [li(true, 0, 0, 5)]);
    // Example 257/258 边界：` -    one` → 内容列 6；缩进 5 不入项（≥4 列 → 缩进代码）、
    // 缩进 6 入项
    let b = Buffer::new(" -    one\n\n     two\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::IndentedCode, 2, 3)]
    );
    let b = Buffer::new(" -    one\n\n      two\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3)]);
}

#[test]
fn list_marker_at_block_start_max_indent_3() {
    // Example 289：4 空格缩进的标记不是列表（缩进代码块）
    let b = Buffer::new("    1.  A paragraph\n        with two lines.\n");
    assert_eq!(kinds(&b), [(BlockKind::IndentedCode, 0, 2)]);
    // 3 空格合法
    let b = Buffer::new("   1.  A paragraph\n       with two lines.\n");
    assert_eq!(kinds(&b), [li(true, 1, 0, 2)]);
}

#[test]
fn list_item_empty_marker_and_fence_inside() {
    // Example 279：标记后仅空白 → 内容列 = 缩进+W+1
    let b = Buffer::new("-   \n  foo\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 2)]);
    // Example 278：空内容项 + 项内围栏（围栏吞咽含空行）
    let b = Buffer::new("-\n  foo\n-\n  ```\n  bar\n  ```\n-\n      baz\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 2), li(false, 0, 2, 6), li(false, 0, 6, 8)]
    );
    // Example 318：项内围栏吞噬其间的空行
    let b = Buffer::new("- a\n- ```\n  b\n\n\n  ```\n- c\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), li(false, 0, 1, 6), li(false, 0, 6, 7)]
    );
}

#[test]
fn list_item_empty_first_line_closed_by_blank() {
    // Example 280：空首行项遇空行永久闭合，后续缩进文本是列表外段落
    let b = Buffer::new("-\n\n  foo\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::Paragraph, 2, 3)]
    );
    // 无空行时后续内容行正常入项（Example 279 同型）
    let b = Buffer::new("-\n  foo\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 2)]);
    // 已有内容的项不受空行影响（宽松列表项内空行后续块仍入项）
    let b = Buffer::new("- a\n\n  b\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3)]);
    // 父项因子项而有内容：空行不闭合它，外层续行仍入项（产外层续块）
    let b = Buffer::new("-\n  - a\n\n  b\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), li(false, 1, 1, 2), li(false, 0, 3, 4)]
    );
}

#[test]
fn list_item_lazy_continuation() {
    // Example 290/291：项内段落可无缩进懒续行
    let b = Buffer::new("  1.  A paragraph\nwith two lines.\n");
    assert_eq!(kinds(&b), [li(true, 1, 0, 2)]);
    let b = Buffer::new("  1.  A paragraph\n    with two lines.\n");
    assert_eq!(kinds(&b), [li(true, 1, 0, 2)]);
    // 懒续行不跨空行：空行后无缩进文本终止列表
    let b = Buffer::new("- a\n\nb\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::Paragraph, 2, 3)]
    );
    // 懒续行遇可打断段落者即止
    let b = Buffer::new("- a\n# h\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::AtxHeading(1), 1, 2)]
    );
    let b = Buffer::new("- a\n> q\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::BlockQuote, 1, 2)]
    );
    // 项后的 `---` 是分隔线（不打断为项内 setext：下划线须达内容列，Example 94）
    let b = Buffer::new("- a\n---\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), (BlockKind::ThematicBreak, 1, 2)]
    );
}

#[test]
fn list_item_paragraph_interruption_rules() {
    // Example 304：起始号非 1 的有序标记不打断段落
    let b = Buffer::new("The number of windows in my house is\n14.  The number of doors is 6.\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 2)]);
    // 起始号 1 可以打断
    let b = Buffer::new("a\n1. b\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 1), li(true, 0, 1, 2)]);
    // Example 285：空内容标记（`*` / `1.` 独占行）不打断段落
    let b = Buffer::new("foo\n*\n\nfoo\n1.\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 2), (BlockKind::Paragraph, 3, 5)]
    );
    // 块起始处空内容标记仍是合法项（Example 278）
    let b = Buffer::new("-\n  foo\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 2)]);
}

#[test]
fn list_item_nested_and_outer_continuation() {
    // Example 307：嵌套项 + 两个空行 + 内容列续行并入最内项
    let b = Buffer::new("- foo\n  - bar\n    - baz\n\n\n      bim\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), li(false, 1, 1, 2), li(false, 2, 2, 6)]
    );
    // Example 325：外层项续行（缩进 2 = 外层内容列）在内层项闭合后成为续块，
    // 归属外层项签名（无序、depth 0）
    let b = Buffer::new("* foo\n  * bar\n\n  baz\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), li(false, 1, 1, 2), li(false, 0, 3, 4)]
    );
}

#[test]
fn list_item_containers_inside_item() {
    // Example 254：项内容列内的续行/缩进代码/引用全部并入
    let b = Buffer::new(
        "1.  A paragraph\n    with two lines.\n\n        indented code\n\n    > A block quote.\n",
    );
    assert_eq!(kinds(&b), [li(true, 0, 0, 6)]);
    // Example 320：项内引用（含空引用行）
    let b = Buffer::new("* a\n  > b\n  >\n* c\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 3), li(false, 0, 3, 4)]);
    // Example 321：项内引用后接项内围栏
    let b = Buffer::new("- a\n  > b\n  ```\n  c\n  ```\n- d\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 5), li(false, 0, 5, 6)]);
    // Example 300：项内 ATX 与 setext 下划线（达内容列）
    let b = Buffer::new("- # Foo\n- Bar\n  ---\n  baz\n");
    assert_eq!(kinds(&b), [li(false, 0, 0, 1), li(false, 0, 1, 4)]);
}

#[test]
fn list_marker_change_produces_sibling_blocks() {
    // Example 301/302：标记变化在块层各自成块（列表分组由上层按签名归并）
    let b = Buffer::new("- foo\n- bar\n+ baz\n");
    assert_eq!(
        kinds(&b),
        [li(false, 0, 0, 1), li(false, 0, 1, 2), li(false, 0, 2, 3)]
    );
    let b = Buffer::new("1. foo\n2. bar\n3) baz\n");
    assert_eq!(
        kinds(&b),
        [li(true, 0, 0, 1), li(true, 0, 1, 2), li(true, 0, 2, 3)]
    );
    // Example 297：有序项后以内容列内缩进的 bullet 起新项
    let b = Buffer::new("10) foo\n   - bar\n");
    assert_eq!(kinds(&b), [li(true, 0, 0, 1), li(false, 1, 1, 2)]);
}

#[test]
fn blockquote_lazy_continuation() {
    // Example 247：基本懒续行
    let b = Buffer::new("> bar\nbaz\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 2)]);
    // Example 233：懒续行后 `>` 行再接续，整段一块
    let b = Buffer::new("> bar\nbaz\n> foo\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 3)]);
    // Example 250：嵌套引用的懒续行并入最外层引用块
    let b = Buffer::new("> > > foo\nbar\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 2)]);
    // Example 292：项内引用的懒续行
    let b = Buffer::new("> 1. > Blockquote\ncontinued here.\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 2)]);
    // Example 238：缩进 ≥4 的行不构成列表标记，懒续行并入
    let b = Buffer::new("> foo\n    - bar\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 2)]);
}

#[test]
fn blockquote_lazy_stops_at_interrupters() {
    // ATX / 列表 / 围栏可打断段落 → 不懒续
    let b = Buffer::new("> # foo\nbar\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::BlockQuote, 0, 1), (BlockKind::Paragraph, 1, 2)]
    );
    let b = Buffer::new("> a\n- b\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::BlockQuote, 0, 1), li(false, 0, 1, 2)]
    );
    let b = Buffer::new("> a\n```\nx\n```\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::BlockQuote, 0, 1),
            (BlockKind::FencedCode(None), 1, 4)
        ]
    );
    // Example 93：setext 下划线可懒续（不打断段落），并入引用块
    let b = Buffer::new("> foo\nbar\n===\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 3)]);
    // 空行终止引用（懒续行不跨空行）
    let b = Buffer::new("> a\n\nb\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::BlockQuote, 0, 1), (BlockKind::Paragraph, 2, 3)]
    );
}

#[test]
fn blockquote_marker_max_indent_3() {
    // Example 231：4 空格缩进的 `>` 不是引用（缩进代码块）
    let b = Buffer::new("    > # Foo\n    > bar\n");
    assert_eq!(kinds(&b), [(BlockKind::IndentedCode, 0, 2)]);
    // 3 空格合法
    let b = Buffer::new("   > foo\n");
    assert_eq!(kinds(&b), [(BlockKind::BlockQuote, 0, 1)]);
}

// ===== Setext 标题（0c P0-2）：识别边界 =====
//
// CommonMark 0.31.2 §Setext headings：内容行（段落）+ 下划线行（`=+` → 1 级、
// `-+` → 2 级，≥1 字符，前导 ≤3 空格，字符间无空白，允许尾随空白）。
// 关键优先级：段落续行位置 `---` 是下划线而非分隔线；块起始/列表项/引用块后
// 仍是分隔线；`***`/`___` 无 setext 含义。

#[test]
fn setext_basic_levels() {
    let b = Buffer::new("Foo\n===\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(1), 0, 2)]);
    let b = Buffer::new("Foo\n---\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 2)]);
    // 下划线 ≥1 字符即合法（Example 83）
    let b = Buffer::new("Foo\n=\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(1), 0, 2)]);
    // 单个 `-`：空列表项不打断段落，下划线胜出
    let b = Buffer::new("Foo\n-\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 2)]);
}

#[test]
fn setext_multiline_content() {
    // Example 95：多行内容整体成标题
    let b = Buffer::new("Foo\nBar\n---\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 3)]);
}

#[test]
fn setext_underline_indent_and_trailing_ws() {
    // Example 86：≤3 空格前导 + 尾随空白合法
    let b = Buffer::new("Foo\n   ----   \n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 2)]);
    // Example 84：内容行/下划线各带 ≤3 缩进
    let b = Buffer::new("  Foo\n  ===\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(1), 0, 2)]);
}

#[test]
fn setext_underline_four_indent_is_continuation() {
    // Example 87：4 空格缩进的 `---` 既非下划线也非分隔线（缩进代码不打断段落）
    let b = Buffer::new("Foo\n    ---\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 2)]);
}

#[test]
fn setext_underline_no_internal_blanks() {
    // Example 88：`= =` 非法下划线 → 段落续行
    let b = Buffer::new("Foo\n= =\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 2)]);
    // `--- -` 非法下划线但合法分隔线（字符间夹空白只放行分隔线规则）
    let b = Buffer::new("Foo\n--- -\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::ThematicBreak, 1, 2)
        ]
    );
}

#[test]
fn setext_needs_paragraph_immediately_above() {
    // Example 97/104：空行隔开后 `===` 是段落、`---` 是分隔线
    let b = Buffer::new("Foo\n\n===\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::Paragraph, 2, 3)]
    );
    let b = Buffer::new("Foo\n\n---\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::ThematicBreak, 2, 3)
        ]
    );
}

#[test]
fn setext_not_after_list_or_quote() {
    // Example 94/99：列表项后的 `---` 是分隔线
    let b = Buffer::new("- Foo\n---\n");
    assert_eq!(
        kinds(&b),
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
            (BlockKind::ThematicBreak, 1, 2)
        ]
    );
    // Example 92/101：引用块后的 `---` 是分隔线
    let b = Buffer::new("> Foo\n---\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::BlockQuote, 0, 1),
            (BlockKind::ThematicBreak, 1, 2)
        ]
    );
}

#[test]
fn setext_escaped_underline_is_paragraph() {
    // Example 106：`\---` 是转义文本行
    let b = Buffer::new("Foo\nbar\n\\---\nbaz\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 4)]);
}

#[test]
fn setext_crlf_and_trailing_content_ws() {
    let b = Buffer::new("Foo\r\n---\r\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 2)]);
    // Example 89：内容行尾随两空格无碍
    let b = Buffer::new("Foo  \n-----\n");
    assert_eq!(kinds(&b), [(BlockKind::SetextHeading(2), 0, 2)]);
}

#[test]
fn setext_stars_and_underscores_are_thematic_breaks() {
    // Example 105：`* * *`/`***`/`___` 无 setext 含义，仍是分隔线
    let b = Buffer::new("Foo\n* * *\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::ThematicBreak, 1, 2)
        ]
    );
}

#[test]
fn setext_sequence_after_initial_rule() {
    // Example 96：`---` 块起始为分隔线，其后 Foo/Bar 各自成 2 级标题
    let b = Buffer::new("---\nFoo\n---\nBar\n---\nBaz\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::ThematicBreak, 0, 1),
            (BlockKind::SetextHeading(2), 1, 3),
            (BlockKind::SetextHeading(2), 3, 5),
            (BlockKind::Paragraph, 5, 6)
        ]
    );
}

// ===== 数学块（切片 6，pandoc 风格 `$$`）：独占行开闭 + 单行 `$$x$$` =====

#[test]
fn math_block_multiline() {
    let b = Buffer::new("$$\nx+y\n$$\n");
    assert_eq!(kinds(&b), [(BlockKind::Math, 0, 3)]);
}

#[test]
fn math_block_single_line() {
    let b = Buffer::new("$$x+y$$\n");
    assert_eq!(kinds(&b), [(BlockKind::Math, 0, 1)]);
}

#[test]
fn math_block_unclosed_swallows_to_eof() {
    // 与围栏一致的吞咽行为
    let b = Buffer::new("a\n$$\nx\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::Math, 1, 4)]
    );
}

#[test]
fn math_block_interrupts_paragraph_without_blank() {
    // 与围栏/ATX 一致：`$$` 标记行可直接打断段落
    let b = Buffer::new("a\n$$\nx\n$$\nb\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::Math, 1, 4),
            (BlockKind::Paragraph, 4, 5)
        ]
    );
}

#[test]
fn math_single_line_interrupts_paragraph() {
    let b = Buffer::new("a\n$$x$$\nb\n");
    assert_eq!(
        kinds(&b),
        [
            (BlockKind::Paragraph, 0, 1),
            (BlockKind::Math, 1, 2),
            (BlockKind::Paragraph, 2, 3)
        ]
    );
}

#[test]
fn math_marker_edge_cases() {
    // `$$$$`：单行形态要求内容非空（标记长 > 4），否则按段落
    let b = Buffer::new("$$$$\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 1)]);
    // `$$x`：开标记非独占行，v0 不认；其后 `$$` 独占行开块并吞至 EOF
    let b = Buffer::new("$$x\n$$\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::Math, 1, 3)]
    );
}

#[test]
fn fence_swallows_math_markers() {
    // 围栏优先级高于数学块：`$$` 行在围栏内只是代码内容
    let b = Buffer::new("```\n$$\n```\n");
    assert_eq!(kinds(&b), [(BlockKind::FencedCode(None), 0, 3)]);
}

// ===== B3：details 内部真子块 =====

#[test]
fn details_body_splits_into_native_child_blocks() {
    let doc = "<details>\n<summary>S</summary>\n## H2\n\n- a\n- b\n\n```rust\ncode\n```\n\n| x |\n| --- |\n| 1 |\n\npara\n</details>\n";
    let b = Buffer::new(doc);
    let m = meta(&b);
    // 头块只含开标签 + summary 行；闭标签行不进入任何块。
    assert_eq!(m[0].start, 0);
    assert_eq!(m[0].end, 2);
    assert_eq!(m[0].container.details_depth, 0);
    let kinds: Vec<BlockKind> = m.iter().map(|x| x.kind.clone()).collect();
    assert!(matches!(kinds[0], BlockKind::Details { .. }));
    assert_eq!(kinds[1], BlockKind::AtxHeading(2));
    assert_eq!(
        kinds[2],
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: None
        }
    );
    assert_eq!(
        kinds[3],
        BlockKind::ListItem {
            ordered: false,
            depth: 0,
            task: None
        }
    );
    assert!(matches!(kinds[4], BlockKind::FencedCode(Some(ref l)) if l == "rust"));
    assert_eq!(kinds[5], BlockKind::Table);
    assert_eq!(kinds[6], BlockKind::Paragraph);
    // 所有子块带同层归属；覆盖开头到闭标签前。
    for blk in &m[1..] {
        assert_eq!(blk.container.details_depth, 1, "{:?}", blk.kind);
        assert!(blk.container.details);
    }
    assert_eq!(m.last().unwrap().end, 16, "正文最后一行（闭标签前）");
    assert!(
        m.iter().all(|blk| blk.end <= 16),
        "闭标签行（16）不属于任何块"
    );
}

#[test]
fn nested_details_uses_monotonic_depth() {
    let doc = "<details>\n<summary>O</summary>\n<details>\n<summary>I</summary>\nx\n</details>\ny\n</details>\n";
    let b = Buffer::new(doc);
    let m = meta(&b);
    let depths: Vec<u8> = m.iter().map(|x| x.container.details_depth).collect();
    assert_eq!(depths, [0, 1, 2, 1]);
    assert!(
        matches!(m[1].kind, BlockKind::Details { .. }),
        "嵌套 details 头块"
    );
    assert_eq!(m[0].end, 2);
    // 外层闭标签行（7）不进入任何块；内层闭标签行（5）同样不留痕。
    assert!(m.iter().all(|blk| blk.end <= 7));
}

// ===== GFM 表格（切片 9）：块识别边界 =====

#[test]
fn table_basic_header_delimiter_body() {
    let b = Buffer::new("| a | b |\n| :- | -: |\n| 1 | 2 |\n3 | 4\n");
    assert_eq!(kinds(&b), [(BlockKind::Table, 0, 4)]);
}

#[test]
fn table_requires_delimiter_row_and_matching_columns() {
    // 无分隔行 → 段落
    assert_eq!(
        kinds(&Buffer::new("| a | b |\n| 1 | 2 |\n")),
        [(BlockKind::Paragraph, 0, 2)]
    );
    // 列数不一致 → 非表格
    assert_eq!(
        kinds(&Buffer::new("| a | b |\n| --- |\n")),
        [(BlockKind::Paragraph, 0, 2)]
    );
    // 分隔格非法（无连字符）→ 非表格
    assert_eq!(
        kinds(&Buffer::new("| a |\n| x |\n")),
        [(BlockKind::Paragraph, 0, 2)]
    );
    // 仅表头（无分隔行）→ 段落
    assert_eq!(
        kinds(&Buffer::new("| a | b |\n")),
        [(BlockKind::Paragraph, 0, 1)]
    );
}

#[test]
fn table_outer_pipes_optional_and_single_column() {
    // 无外层竖线：GFM 允许
    let b = Buffer::new("a | b\n--- | ---\n1 | 2\n");
    assert_eq!(kinds(&b), [(BlockKind::Table, 0, 3)]);
    // 单列表格
    let b = Buffer::new("| a |\n| --- |\n| b |\n");
    assert_eq!(kinds(&b), [(BlockKind::Table, 0, 3)]);
}

#[test]
fn table_body_stops_at_blank_or_block_start() {
    // 空行终止表格；其后新表头缺分隔行 → 段落
    let b = Buffer::new("| a |\n| --- |\n| b |\n\n| c |\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Table, 0, 3), (BlockKind::Paragraph, 4, 5)]
    );
    // 无竖线的非空行仍是表体行（GFM tables-005：缺格补空），不终止表格
    let b = Buffer::new("| a |\n| --- |\n| b |\ntail\n");
    assert_eq!(kinds(&b), [(BlockKind::Table, 0, 4)]);
    // 下一块起始（ATX）打断表格
    let b = Buffer::new("| a |\n| --- |\n| b |\n## h | x\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Table, 0, 3), (BlockKind::AtxHeading(2), 3, 4)]
    );
}

#[test]
fn table_from_paragraph_tail() {
    // GFM（cmark-gfm/pulldown 同规则）：分隔行把进行中段落的最后一行提升为
    // 表头，之前的段落行保留；表格不是「打断」段落，而是从段落尾部接管。
    let b = Buffer::new("para\n| a |\n| --- |\n");
    assert_eq!(
        kinds(&b),
        [(BlockKind::Paragraph, 0, 1), (BlockKind::Table, 1, 3)]
    );
}

// ===== JSON Front Matter（`;;;`）=====

#[test]
fn json_frontmatter_recognized() {
    let b = Buffer::new(";;;\n{\"title\": \"测试\"}\n;;;\n\n正文\n");
    let bs = kinds(&b);
    assert_eq!(bs.len(), 2);
    assert!(matches!(bs[0].0, BlockKind::FrontMatter(_)));
    assert_eq!((bs[0].1, bs[0].2), (0, 3));
    assert_eq!(bs[1].0, BlockKind::Paragraph);
}

#[test]
fn json_frontmatter_rejects_non_json_body() {
    // 非 JSON 形态：不得当元数据吞掉，`;;;` 行按正文可见
    let b = Buffer::new(";;;\ntitle = x\n;;;\n");
    assert_eq!(kinds(&b), [(BlockKind::Paragraph, 0, 3)]);
}

#[test]
fn json_frontmatter_multiline_object() {
    let b = Buffer::new(";;;\n{\n  \"a\": 1\n}\n;;;\n\n正文\n");
    let bs = kinds(&b);
    assert_eq!(bs.len(), 2);
    assert!(matches!(bs[0].0, BlockKind::FrontMatter(_)));
    assert_eq!((bs[0].1, bs[0].2), (0, 5));
}
