use super::*;

// ===== Task 5：链接注释 =====

#[test]
fn external_and_anchor_links_emit_annotations() {
    let doc = lay(
        "[官网](https://example.com/guide)\n\n# 章节一\n\n回到[章节](#章节一)\n",
        false,
    );
    let uris: Vec<&LinkAnnot> = doc
        .links
        .iter()
        .filter(|l| matches!(l.target, LinkTarget::Uri(_)))
        .collect();
    assert_eq!(uris.len(), 1, "外链应生成一条 URI 注释: {:?}", doc.links);
    assert!(matches!(
        &uris[0].target,
        LinkTarget::Uri(u) if u == "https://example.com/guide"
    ));
    assert!(uris[0].w > 0.0 && uris[0].h > 0.0, "矩形须非零");
    let internal: Vec<&LinkAnnot> = doc
        .links
        .iter()
        .filter(|l| matches!(l.target, LinkTarget::Internal { .. }))
        .collect();
    assert_eq!(internal.len(), 1, "内链应生成一条跳转注释: {:?}", doc.links);
    if let LinkTarget::Internal { page, y, .. } = internal[0].target {
        assert_eq!(page, 0);
        let head_y = doc.outline[0].top_y;
        assert!(
            (y - head_y).abs() < 1.0,
            "锚点应指向标题顶部: {y} vs {head_y}"
        );
    }
}

#[test]
fn wrapped_link_gets_one_rect_per_line() {
    let label = "长链接文字".repeat(30);
    let md = format!("[{label}](https://example.com/long)\n");
    let doc = lay(&md, false);
    let rects: Vec<&LinkAnnot> = doc
        .links
        .iter()
        .filter(|l| matches!(l.target, LinkTarget::Uri(_)))
        .collect();
    assert!(rects.len() >= 2, "跨行链接应逐行生成矩形: {}", rects.len());
    for r in rects {
        assert!(r.y >= 0.0 && r.h > 0.0, "矩形坐标须有效: {r:?}");
    }
}

#[test]
fn footnote_ref_and_definition_get_bidirectional_annotations() {
    let doc = lay("正文[^a]\n\n[^a]: 注释\n", false);
    let internal: Vec<&LinkAnnot> = doc
        .links
        .iter()
        .filter(|l| matches!(l.target, LinkTarget::Internal { .. }))
        .collect();
    assert_eq!(
        internal.len(),
        2,
        "引用→定义 与 定义→引用 各一条: {:?}",
        doc.links
    );
    assert!(
        (internal[0].y - internal[1].y).abs() > 1.0,
        "两条注释应位于不同垂直位置"
    );
}

#[test]
fn link_spanning_pages_gets_rect_on_each_page() {
    // 跨页链接：同一 URL 的文字跨过分页，每页各自一个矩形（页下标正确）。
    let label = "跨页链接".repeat(1500);
    let doc = lay(&format!("[{label}](https://example.com/paged)\n"), false);
    let pages: std::collections::HashSet<usize> = doc.links.iter().map(|l| l.page).collect();
    assert!(pages.len() >= 2, "跨页链接应在多页生成矩形: {:?}", pages);
    assert!(doc.links.iter().all(|l| l.page < doc.pages.len()));
}

#[test]
fn dangerous_schemes_and_overlong_urls_emit_no_actions() {
    let doc = lay(
        "[a](javascript:alert(1)) [b](file:///C:/secret.txt) [c](data:text/html,hi)\n",
        false,
    );
    assert!(
        doc.links.is_empty(),
        "危险 scheme 不得生成动作: {:?}",
        doc.links
    );
    let long = format!("[x](https://example.com/{})\n", "x".repeat(2100));
    let doc = lay(&long, false);
    assert!(
        doc.links.is_empty(),
        "超长 URL 不得生成动作: {:?}",
        doc.links
    );
}

// ===== N3c / N3b：高亮与 Callout 的 PDF 通道 =====

#[test]
fn highlight_emits_mark_background_on_text() {
    let doc = lay("==hi==\n", false);
    let marked: Vec<&str> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) if t.highlight == Some([255, 247, 153]) => Some(t.text.as_str()),
            _ => None,
        })
        .collect();
    assert!(
        marked.iter().any(|t| t.contains("hi")),
        "高亮文字须带 <mark> 底色: {marked:?}"
    );
}

#[test]
fn builtin_callout_pdf_has_label_rail_and_tint() {
    let doc = lay("> [!WARNING]\n> 注意\n", false);
    let text: String = doc.pages.iter().map(|p| page_text(p)).collect();
    assert!(text.contains("Warning"), "标签应与预览/HTML 同源: {text}");
    assert!(text.contains("注意"), "{text}");
    assert!(!text.contains("[!WARNING]"), "不得露出标记: {text}");
    let mut rails = 0;
    let mut tint = false;
    for op in doc.pages.iter().flatten() {
        if let DrawOp::Rect { w, color, .. } = op {
            if (*w - 3.0).abs() < 0.01 {
                rails += 1;
                assert_eq!(*color, [154, 103, 0], "竖条用统一强调色");
            }
            if *color == tint_on_white([154, 103, 0], 0.10) {
                tint = true;
            }
        }
    }
    assert!(rails >= 1, "须有强调色竖条");
    assert!(tint, "须有 Callout 浅底色");
}

#[test]
fn custom_callout_pdf_uses_config_label_and_color() {
    let reg = veil_core::CalloutRegistry::from_json(
        r##"[{"name":"FIXME","label":"待修复","color":"#c00","icon":"!"}]"##,
    );
    let session = Session::open_with_callouts("> [!FIXME]\n> 内容\n", &reg);
    let doc = lay_with(&session, false);
    let text: String = doc.pages.iter().map(|p| page_text(p)).collect();
    assert!(text.contains("! 待修复"), "配置标签 + 图标: {text}");
    assert!(text.contains("内容"), "{text}");
    assert!(
        doc.pages.iter().flatten().any(|op| matches!(
            op,
            DrawOp::Rect { w, color, .. } if (*w - 3.0).abs() < 0.01 && *color == [204, 0, 0]
        )),
        "竖条须用配置色"
    );
}

#[test]
fn unknown_callout_pdf_is_plain_quote_without_marker() {
    let doc = lay("> [!BOGUS]\n> body\n", false);
    let text: String = doc.pages.iter().map(|p| page_text(p)).collect();
    assert!(text.contains("body"), "{text}");
    assert!(!text.contains("[!BOGUS]"), "不得露出裸标记: {text}");
    assert!(
        doc.pages.iter().flatten().all(|op| !matches!(
            op,
            DrawOp::Rect { w, color, .. } if (*w - 3.0).abs() < 0.01 && *color != COL_RULE
        )),
        "未知类型竖条应为引用灰"
    );
}

// ===== Task 4：PDF 导出缺陷回归 =====

/// DEF-T09-003：脚注按首次引用递增编号；定义区不得残留 `[^id]:`/`**`/反引号。
#[test]
fn footnote_numbers_follow_first_reference_and_defs_have_no_markup() {
    let md = "第一处[^a]，第二处[^b]，再次[^a]。\n\n\
                  [^a]: 注**一**\n\
                  [^b]: 注`二`\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    assert!(text.contains("[1]"), "首引号应为 1: {text}");
    assert!(text.contains("[2]"), "次引号应为 2: {text}");
    assert!(!text.contains("[^a]"), "定义标记不得外泄: {text}");
    assert!(!text.contains("[^b]"), "定义标记不得外泄: {text}");
    assert!(!text.contains("**"), "强调标记不得外泄: {text}");
    assert!(!text.contains('`'), "代码标记不得外泄: {text}");
    assert!(text.contains("注一"), "定义正文应可读: {text}");
    assert!(text.contains("注二"), "定义正文应可读: {text}");
}

/// 无定义的脚注引用保留可读原文，不生成指向空条目的断号。
#[test]
fn undefined_footnote_keeps_literal_reference() {
    let doc = lay("引用[^missing] 后文。\n", false);
    let text = all_text(&doc);
    assert!(text.contains("[^missing]"), "应保留原文: {text}");
    assert!(!text.contains("[1]"), "不得伪造编号: {text}");
}
