//! 真实文档端到端回归：用户提供的 5 份 RHEL9 课堂笔记（`conformance/real/course-notes__*`）。
//!
//! 目的：证明语法矩阵不是「自说自话」——同一套解析/渲染/导出链路必须在真实长文档上
//! 走通，且指标可复算。
//!
//! 每篇都必须成立：
//! 1. UTF-8 解码成功，`Session::open` 不 panic；
//! 2. 无编辑往返字节完全一致（源码即真值）；
//! 3. headless UI 布局可完成：块数 > 0、文档高度有限且 > 0；打印分页 ≥1、断点单调；
//! 4. HTML 导出成功：长度 > 0，正文无未转义 `<script`；
//! 5. PDF 导出成功：页数 ≥ 1，版面文本非空。
//!
//! 指标用 `cargo test -p veil --test real_documents -- --nocapture` 打印，
//! 供 `docs/qa/evidence/real-samples-2026-12-19.md` 复算。

#![cfg(windows)]

use std::collections::BTreeMap;
use std::path::Path;

use veil_core::{BlockKind, Session};
use veil_ui::qa::QaApp;

const REAL_DIR: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../veil-core/tests/conformance/real"
);

const SAMPLES: [&str; 5] = [
    "course-notes__RH124-RHEL9_md",
    "course-notes__RHEL9-134_md",
    "course-notes__RHEL9-294_md",
    "course-notes__Practice-RHCSA10_md",
    "course-notes__Practice-RH342v10_md",
];

fn kind_name(k: &BlockKind) -> &'static str {
    match k {
        BlockKind::Paragraph => "Paragraph",
        BlockKind::AtxHeading(_) => "AtxHeading",
        BlockKind::SetextHeading(_) => "SetextHeading",
        BlockKind::FencedCode(_) => "FencedCode",
        BlockKind::IndentedCode => "IndentedCode",
        BlockKind::Math => "Math",
        BlockKind::Mermaid => "Mermaid",
        BlockKind::Table => "Table",
        BlockKind::ListItem { .. } => "ListItem",
        BlockKind::BlockQuote => "BlockQuote",
        BlockKind::Admonition(_) => "Admonition",
        BlockKind::Callout(_) => "Callout",
        BlockKind::ThematicBreak => "ThematicBreak",
        BlockKind::LinkRefDef => "LinkRefDef",
        BlockKind::FootnoteDef => "FootnoteDef",
        BlockKind::HtmlBlock => "HtmlBlock",
        BlockKind::Details { .. } => "Details",
        BlockKind::FrontMatter(_) => "FrontMatter",
    }
}

fn body_of(html: &str) -> &str {
    match (html.find("<body>"), html.rfind("</body>")) {
        (Some(a), Some(b)) => &html[a + 6..b],
        _ => html,
    }
}

#[test]
fn real_course_notes_end_to_end() {
    let dir = Path::new(REAL_DIR);
    let mut total_blocks = 0usize;
    for name in SAMPLES {
        let path = dir.join(name);
        let bytes = std::fs::read(&path).unwrap_or_else(|e| panic!("{name}: 读取失败 {e}"));
        let text = String::from_utf8(bytes.clone())
            .unwrap_or_else(|e| panic!("{name}: 非 UTF-8（{}）", e.utf8_error()));
        let line_count = text.lines().count();

        // 1. 解析（不改文档）
        let session = Session::open(&text);
        let blocks = session.blocks();
        assert!(!blocks.is_empty(), "{name}: 解析出 0 个块");
        total_blocks += blocks.len();

        // 2. 无编辑往返：字节完全一致
        let roundtrip = session.serialize();
        assert!(
            roundtrip == text,
            "{name}: 往返改变字节（源 {} B，回写 {} B）",
            bytes.len(),
            roundtrip.len()
        );

        let mut kinds: BTreeMap<&'static str, usize> = BTreeMap::new();
        for (_, kind, _) in &blocks {
            *kinds.entry(kind_name(kind)).or_insert(0) += 1;
        }
        let mut kind_list: Vec<String> = kinds
            .iter()
            .map(|(k, n)| format!("{k}:{n}"))
            .collect::<Vec<_>>();
        kind_list.sort();

        // 3. headless UI 布局 + 打印分页
        let mut app = QaApp::new(&text);
        app.render();
        let ui_blocks = app.blocks();
        let total_h = app.total_h();
        assert_eq!(
            ui_blocks.len(),
            blocks.len(),
            "{name}: UI 块数与解析块数不一致"
        );
        assert!(
            total_h.is_finite() && total_h > 0.0,
            "{name}: 文档高度异常（{total_h}）"
        );
        let print = app.print_model(1240, 1754);
        assert!(print.pages >= 1, "{name}: 打印分页为 0");
        assert_eq!(
            print.breaks.len(),
            print.pages,
            "{name}: 页数与断点数不一致"
        );
        for pair in print.breaks.windows(2) {
            assert!(
                pair[1] > pair[0],
                "{name}: 分页断点非递增（{} → {}）",
                pair[0],
                pair[1]
            );
        }

        // 4. HTML 导出
        let html = veil::qa::html_of_doc(&text, Some(dir))
            .unwrap_or_else(|e| panic!("{name}: HTML 导出失败 {e:?}"));
        assert!(!html.is_empty(), "{name}: HTML 导出为空");
        let body = body_of(&html);
        assert!(
            !body.contains("<script"),
            "{name}: HTML 正文出现未转义 <script"
        );
        assert!(
            !body.contains("src=\"http"),
            "{name}: HTML 正文出现外链远程资源"
        );

        // 5. PDF 导出
        let pdf =
            veil::qa::pdf_of_doc(&text).unwrap_or_else(|e| panic!("{name}: PDF 导出失败 {e:?}"));
        assert!(pdf.page_count >= 1, "{name}: PDF 页数为 0");
        assert!(!pdf.text.trim().is_empty(), "{name}: PDF 版面文本为空");

        println!(
            "SAMPLE {name} bytes={} lines={} blocks={} total_h={:.1} print_pages={} html_bytes={} pdf_pages={} pdf_bytes={} kinds=[{}]",
            bytes.len(),
            line_count,
            blocks.len(),
            total_h,
            print.pages,
            html.len(),
            pdf.page_count,
            pdf.bytes_len,
            kind_list.join(" ")
        );
    }
    assert!(total_blocks > 0);
    println!("SAMPLE_TOTAL blocks={total_blocks}");
}
