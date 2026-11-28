use super::*;

/// 纯 TOC 标记是视图指令：PDF/打印版面与 HTML 一致，不输出字面 `[TOC]`，标题照常。
#[test]
fn toc_marker_paragraph_is_not_laid_out() {
    for marker in ["[TOC]", "[[TOC]]"] {
        let doc = lay(&format!("{marker}\n\n# 第一章\n"), false);
        let text = all_text(&doc);
        assert!(!text.contains(marker), "不得排版字面 {marker}：{text}");
        assert_eq!(
            text.matches("第一章").count(),
            1,
            "标题应照常排版且仅一次：{text}"
        );
    }
}

/// 反斜杠转义与硬换行：`\*` 显示字面星号，行尾 `\` 不显示，正文与标题同理。
#[test]
fn backslash_escapes_and_hard_breaks_are_rendered_like_editor() {
    let doc = lay("\\*不是强调\\*\n", false);
    let text = all_text(&doc);
    assert!(text.contains("*不是强调*"), "转义星号应显示为字面：{text}");
    assert!(!text.contains('\\'), "转义反斜杠不得进入版面：{text}");

    let doc = lay("第一行\\\n第二行\n", false);
    let text = all_text(&doc);
    assert!(text.contains("第一行") && text.contains("第二行"), "{text}");
    assert!(!text.contains('\\'), "硬换行反斜杠不得进入版面：{text}");

    // 代码内容不解释转义
    let doc = lay("`\\*x\\*`\n", false);
    let text = all_text(&doc);
    assert!(text.contains("\\*x\\*"), "代码中的反斜杠应原样：{text}");
}

/// 标题尾缀 `{#id}` 是锚点指令：版面正文与书签都不得显示。
#[test]
fn heading_trailing_id_is_hidden_from_text_and_outline() {
    let doc = lay("## 安装 {#install}\n", false);
    let text = all_text(&doc);
    assert!(text.contains("安装"), "{text}");
    assert!(!text.contains("{#install}"), "{text}");
    assert_eq!(doc.outline.len(), 1);
    assert_eq!(doc.outline[0].title, "安装");
}

/// B7：多级中文标题的版面书签必须保留层级与文本；页数/书签数与标题数一致。
#[test]
fn multilevel_chinese_headings_produce_nested_outline() {
    let md = "# 第一章 引言\n\n正文一。\n\n## 1.1 背景\n\n正文二。\n\n### 1.1.1 细节\n\n\
                  正文三。\n\n## 1.2 目标\n\n正文四。\n\n# 第二章 实现\n\n正文五。\n";
    let doc = lay(md, false);
    let titles: Vec<&str> = doc.outline.iter().map(|o| o.title.as_str()).collect();
    let levels: Vec<u8> = doc.outline.iter().map(|o| o.level).collect();
    assert_eq!(
        titles,
        vec![
            "第一章 引言",
            "1.1 背景",
            "1.1.1 细节",
            "1.2 目标",
            "第二章 实现"
        ],
        "书签标题必须与标题文本逐字一致（含中文）"
    );
    assert_eq!(levels, vec![1, 2, 3, 2, 1], "书签层级必须与 H1/H2/H3 对应");
    assert!(!doc.pages.is_empty(), "应有可打印页");
    // 每个书签必须落在有效页内，跳转目标才有意义。
    for o in &doc.outline {
        assert!(o.page_idx < doc.pages.len());
        assert!(o.top_y.is_finite() && o.top_y >= 0.0);
    }
    // 页数不因书签多少而膨胀：书签数 = 标题数，页数由内容决定。
    assert_eq!(doc.outline.len(), 5);
}

#[test]
fn markers_are_stripped() {
    let md = "# 标题\n\n**粗体** 与 *斜体* 与 ~~删除~~ 与 `代码` 与 [链接](https://e.com)\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    for bad in ["#", "**", "~~", "`", "](", "https://e.com"] {
        assert!(!text.contains(bad), "不应出现标记 {bad:?}，实际：{text}");
    }
    for good in ["标题", "粗体", "斜体", "删除", "代码", "链接"] {
        assert!(text.contains(good), "应保留可见文本 {good:?}");
    }
}

#[test]
fn inline_code_uses_monospace_metrics_and_unicode_fallback_width() {
    let doc = lay("A `im中` B\n", false);
    let runs: Vec<&TextRun> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    let code = runs
        .iter()
        .find(|r| r.text == "im中")
        .expect("inline code 应独立成 TextRun");
    assert!(code.monospace, "inline code 必须携带 monospace 样式");
    let after = runs
        .iter()
        .find(|r| r.text.contains('B'))
        .expect("代码后的正文应绘制");
    assert!(!after.monospace, "普通正文不得变成 monospace");
    let expected_code_w = 2.0 * 0.60 * BODY_SIZE + BODY_SIZE;
    assert!(
        (after.x - code.x - expected_code_w).abs() < 0.001,
        "ASCII 走 0.60em 等宽，中文字符回退为 1.0em：code.x={} after.x={}",
        code.x,
        after.x
    );
}

#[test]
fn semantic_inline_html_and_style_render() {
    let md = "<strong style=\"color:red\">VISUAL</strong> 与 <q>引用</q> 与 <u>下划</u> \
                  与 <s>删除</s> 与 <small>小字</small> 与 \
                  <span style=\"color:red;position:fixed\">红字</span>\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    for bad in ["<strong", "style=", "position", "<q>", "<small"] {
        assert!(
            !text.contains(bad),
            "PDF 不应含源码/危险声明 {bad:?}：{text}"
        );
    }
    assert!(text.contains("VISUAL"), "实际：{text}");
    assert!(text.contains("“引用”"), "q 应带双引号：{text}");

    let find = |needle: &str| {
        doc.pages
            .iter()
            .flatten()
            .find_map(|op| match op {
                DrawOp::Text(t) if t.text.contains(needle) => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("找不到文本 {needle:?}"))
    };
    let strong = find("VISUAL");
    assert!(strong.bold, "strong 应粗体");
    assert_eq!(strong.color, [255, 0, 0], "style color:red 应生效");
    assert!(find("下划").underline, "u 应下划线");
    assert!(find("删除").strike, "s 应删除线");
    assert!(find("小字").size < BODY_SIZE, "small 应缩小");
    assert_eq!(find("红字").color, [255, 0, 0], "span style 应生效");
}

/// B3：details 正文子块（Paragraph / BlockQuote / 列表 / 表格…）必须出现在 PDF 里。
/// 真机曾出现只有 summary 标题行、正文完全丢失的退化。
#[test]
fn details_body_blocks_render_in_pdf() {
    let md = "# H\n\n\
                  <details>\n\
                  <summary>S</summary>\n\
                  para inside\n\n\
                  > quote inside\n\
                  </details>\n\n\
                  tail\n";
    let session = Session::open(md);
    let doc = lay_with(&session, false);
    let text = all_text(&doc);
    assert!(
        text.contains("para inside"),
        "details 内段落必须进 PDF: {text}"
    );
    assert!(
        text.contains("quote inside"),
        "details 内引用必须进 PDF: {text}"
    );
    assert!(
        text.contains("tail"),
        "details 后的尾部段落必须进 PDF: {text}"
    );
}

/// 真机 b7-outline.md 复刻：details 内正文段落 + 前后空行。
#[test]
fn details_from_real_machine_walkthrough_renders_body() {
    let md = "## 2.3 折叠块\n\n\
                  <details>\n\
                  <summary>展开查看中文摘要</summary>\n\n\
                  折叠块内部的中文正文也应出现在 PDF 中。\n\n\
                  </details>\n\n\
                  ## 2.4 图片\n";
    let session = Session::open(md);
    let doc = lay_with(&session, false);
    let text = all_text(&doc);
    assert!(
        text.contains("展开查看中文摘要"),
        "summary 必须进 PDF: {text}"
    );
    assert!(
        text.contains("折叠块内部的中文正文也应出现在 PDF 中。"),
        "details 内正文必须进 PDF: {text}"
    );
    assert!(text.contains("2.4 图片"), "后续块必须进 PDF: {text}");
}

/// Task 11 真机抽查：引用/列表容器内的 `<details>` 标签不得作为正文进 PDF。
/// 容器块不是 Details 头块，标签藏在块文本里；屏幕层由折叠区间消隐，
/// PDF 层必须同样只输出 summary 与正文。
#[test]
fn container_details_tags_do_not_leak_into_pdf() {
    let md = "> <details>\n\
                  > <summary>引用摘要</summary>\n\
                  > 引用正文\n\
                  > </details>\n\n\
                  - 列表项\n\
                  \x20 <details>\n\
                  \x20 <summary>列表摘要</summary>\n\
                  \x20 列表正文\n\
                  \x20 </details>\n\n\
                  尾\n";
    let session = Session::open(md);
    let doc = lay_with(&session, false);
    let text = all_text(&doc);
    assert!(text.contains("引用摘要"), "summary 必须进 PDF: {text}");
    assert!(text.contains("引用正文"), "容器内正文必须进 PDF: {text}");
    assert!(text.contains("列表摘要"), "列表 summary 必须进 PDF: {text}");
    assert!(
        text.contains("列表正文"),
        "列表容器内正文必须进 PDF: {text}"
    );
    assert!(text.contains("尾"), "后续段落必须进 PDF: {text}");
    let lower = text.to_lowercase();
    assert!(
        !lower.contains("<details") && !lower.contains("</details") && !lower.contains("<summary"),
        "容器内 details 标签不得进 PDF: {text}"
    );
}

/// Task 2 跨表面：引用内 `<details>` 提升为独立块后，PDF 可见文本不得残留
/// 行首 `>` 前缀（与 BlockQuote 同一等长消隐口径）；列表内 details 不受影响。
#[test]
fn promoted_container_details_elide_quote_markers_in_pdf() {
    let quote_md = "> 甲\n\
                        >\n\
                        > <details>\n\
                        > <summary>引用摘要</summary>\n\
                        > 引用正文\n\
                        > </details>\n\n\
                        尾\n";
    let text = all_text(&lay(quote_md, true));
    assert!(
        text.contains("引用摘要") && text.contains("引用正文"),
        "引用内 details 内容必须进 PDF: {text}"
    );
    assert!(
        !text.contains('>'),
        "引用内 details 的 `>` 前缀不得进入 PDF: {text}"
    );

    let list_md = "- 列表项\n\
                       \x20 <details>\n\
                       \x20 <summary>列表摘要</summary>\n\
                       \x20 列表正文\n\
                       \x20 </details>\n\n\
                       尾\n";
    let text = all_text(&lay(list_md, true));
    assert!(
        text.contains("列表摘要") && text.contains("列表正文"),
        "列表内 details 内容必须进 PDF: {text}"
    );
    assert!(
        !text.contains('>'),
        "列表内 details 不应出现 `>` 前缀: {text}"
    );
}

/// Front Matter 是元数据：PDF 不输出元数据正文。
#[test]
fn front_matter_is_not_rendered_in_pdf() {
    let doc = lay("---\ntitle: 标题\ntags: [a, b]\n---\n正文开始。\n", false);
    let text = all_text(&doc);
    assert!(!text.contains("title:"), "元数据不得输出: {text}");
    assert!(!text.contains("tags:"), "元数据不得输出: {text}");
    assert!(text.contains("正文开始"), "正文须保留: {text}");
}

/// DEF-T09-E1-004：嵌套引用不得残留字面 `>`。
#[test]
fn nested_blockquote_strips_all_level_markers() {
    let doc = lay("> 外层\n> > 内层文本\n> > > 第三层\n", false);
    let text = all_text(&doc);
    assert!(!text.contains('>'), "不得残留引用标记: {text}");
    assert!(text.contains("内层文本"), "内层正文须保留: {text}");
}
