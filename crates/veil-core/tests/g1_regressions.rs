//! G1（解析与渲染组）对抗审计回归测试。
//!
//! 覆盖：档位边界、嵌入子文档容器、行内 IR 不变量、HTML 白名单/危险 scheme、
//! 表格对齐/details/未知 callout 回退、引用式链接与脚注编号、深嵌套栈溢出防护。

use veil_core::html::{render_body, sanitize_block_html, NoAssets, Options};
use veil_core::{BlockKind, CellAlign, InlineKind, InlineNode, Session};

fn product(md: &str) -> String {
    render_body(&Session::open(md), Options::product(), &NoAssets)
}

fn commonmark(md: &str) -> String {
    render_body(&Session::open(md), Options::commonmark(), &NoAssets)
}

// ===== 审计面 1：Options{product,gfm} 档位边界 =====

#[test]
fn g1_option_tier_boundaries() {
    let gfm_only = Options {
        product: false,
        gfm: true,
    };
    // 一致性档没有 GFM 删除线：原样文本。
    assert!(commonmark("~~x~~\n").contains("~~x~~"));
    // GFM 档成 `<del>` 且不产生标题锚点（product=false）。
    let gfm_html = render_body(&Session::open("~~x~~\n# T\n"), gfm_only, &NoAssets);
    assert!(gfm_html.contains("<del>x</del>"), "{gfm_html}");
    assert!(!gfm_html.contains("id="), "{gfm_html}");
    // 一致性档标题无锚点；产品档有锚点。
    assert!(commonmark("# T\n").contains("<h1>T</h1>"));
    assert!(product("# T\n").contains("<h1 id=\"t\">T</h1>"));
}

// ===== 审计面 2：嵌入子文档四类容器 =====

#[test]
fn g1_embedded_subdocs_render_nested_blocks() {
    // callout 正文里的嵌套列表。
    let callout = product("> [!NOTE]\n> 标题\n> - 项1\n> - 项2\n");
    assert!(
        callout.contains("class=\"callout callout-note\""),
        "{callout}"
    );
    assert!(
        callout.contains("<ul>\n<li>项1</li>\n<li>项2</li>"),
        "{callout}"
    );
    // 列表项里的嵌套列表。
    let nested = product("- 外层\n  - 内层\n");
    assert_eq!(nested.matches("<ul>").count(), 2, "{nested}");
    assert!(nested.contains("<li>外层\n<ul>"), "{nested}");
    // 引用块里的标题与段落。
    let quote = product("> # 引用标题\n> 段落\n");
    assert!(
        quote.contains("<blockquote>\n<h1>引用标题</h1>\n<p>段落</p>"),
        "{quote}"
    );
    // 脚注正文里的引用块（嵌套块）。
    let fnote = product("[^a]: 正文\n\n    > 引用\n\nx[^a]\n");
    assert!(fnote.contains("<li id=\"fn-1\"><p>正文</p>"), "{fnote}");
    assert!(fnote.contains("<blockquote>"), "{fnote}");
    // 重复脚注定义：first wins，编号稳定，第二次引用加后缀锚点。
    let dup = product("[^a]: one\n\n[^a]: two\n\nx[^a] y[^a]\n");
    assert_eq!(dup.matches("<li id=\"fn-1\">").count(), 1, "{dup}");
    assert!(dup.contains("id=\"fnref-1\""), "{dup}");
    assert!(dup.contains("id=\"fnref-1-2\""), "{dup}");
    assert!(dup.contains("<p>one "), "{dup}");
    assert!(!dup.contains("two"), "{dup}");
}

// ===== 审计面 3：行内 IR 不变量 =====

fn check_nodes(s: &Session, text: &str, base: usize, nodes: &[InlineNode]) {
    let mut prev_end = 0usize;
    for n in nodes {
        assert!(
            n.range.start >= base && n.range.end <= base + text.len(),
            "node {:?} range {:?} 越出块 [base={base}, len={}]",
            n.kind,
            n.range,
            text.len()
        );
        assert!(
            n.content.start >= n.range.start && n.content.end <= n.range.end,
            "node {:?} content {:?} 不在 range {:?} 内",
            n.kind,
            n.content,
            n.range
        );
        let (s0, e0) = (n.range.start - base, n.range.end - base);
        assert!(
            text.is_char_boundary(s0) && text.is_char_boundary(e0),
            "node {:?} range 不是字符边界",
            n.kind
        );
        assert!(s0 >= prev_end, "node {:?} 与前驱重叠", n.kind);
        prev_end = e0;
        if let Some(u) = n.url {
            assert!(u.start <= u.end, "node {:?} url 反向", n.kind);
            assert!(
                s.text_slice(u).is_some(),
                "node {:?} url {:?} 不是文档合法区间",
                n.kind,
                u
            );
        }
        for c in &n.children {
            assert!(
                c.range.start >= n.content.start && c.range.end <= n.content.end,
                "子节点 {:?} 越出父节点 {:?} 的 content",
                c.kind,
                n.kind
            );
        }
        let cbase = n.content.start;
        let ctext = &text[n.content.start - base..n.content.end - base];
        check_nodes(s, ctext, cbase, &n.children);
    }
}

#[test]
fn g1_ir_invariants_hold_on_adversarial_corpus() {
    let corpus = [
        "[a][a]\n\n[a]: x\\",
        "e\u{0301}**组合**🎨[链接](x)",
        "**中文** and *English* `code`",
        "[![图](a.png)](https://e.com)",
        "> [!NOTE]\n> 中文[^1]\n\n[^1]: 脚注",
        "| 名 | 值 |\n| :-: | --: |\n| 中 | 1 |",
        "<details>\n<summary>S</summary>\n\n- 内部\n\n</details>",
        "`a``b` $$x$$ ~~y~~ ==z==",
        "[^a]: 正文\n\n    - 子项\n\n[^a]: 重复\n\nx[^a]",
        "\u{FEFF}---\ntitle: x\n---\n",
        "<a href=\"javascript:alert(1)\">x</a> <img src=\"data:image/png;base64,AAAA\">",
        "---\nplain\n\n---\n",
        "a  \nb\\\nc",
    ];
    for md in corpus {
        let s = Session::open(md);
        for (id, kind, range) in s.blocks() {
            let Some(text) = s.text_slice(range) else {
                panic!("块 {kind:?} 区间 {range:?} 不是合法文档切片: {md:?}");
            };
            if let Some(nodes) = s.block_inlines(id) {
                check_nodes(&s, &text, range.start, &nodes);
            }
            if kind == BlockKind::Table {
                let t = s.table(id).expect("Table 块应有派生数据");
                for cell in t.header.iter().chain(t.rows.iter().flatten()) {
                    let ct = s.text_slice(cell.range).expect("单元格区间合法");
                    check_nodes(&s, &ct, cell.range.start, &cell.inlines);
                }
            }
        }
    }
}

// ===== 审计面 4：HTML 白名单与危险 scheme / 实体 =====

#[test]
fn g1_block_html_sanitize_and_entities() {
    assert!(!sanitize_block_html("<script>alert(1)</script>", false).contains("script"));
    for bad in [
        "<a href=\"javascript&#58;alert(1)\">x</a>",
        "<A HREF=\"JaVaScRiPt:alert(1)\">x</A>",
        "<a href=\"java\tscript:alert(1)\">x</a>",
        "<a href=\"%6a%61vascript:alert(1)\">x</a>",
        "<a href=\"file:///C:/x\">x</a>",
    ] {
        let out = sanitize_block_html(bad, false).to_ascii_lowercase();
        for token in ["javascript", "file:"] {
            assert!(
                !out.contains(token),
                "危险 scheme 未剥离: {bad:?} -> {out:?}"
            );
        }
    }
    // data: 仅放行位图 MIME。
    assert!(
        !sanitize_block_html("<img src=\"data:image/svg+xml;base64,AAAA\">", false)
            .contains("src=")
    );
    assert!(
        sanitize_block_html("<img src=\"data:image/png;base64,AAAA\">", false)
            .contains("src=\"data:image/png;base64,AAAA\"")
    );
    // 文本实体与原始 HTML 转义：脚本不能以标签形态出现。
    let p = product("2 < 3 & &lt;script&gt;alert(1)&lt;/script&gt;\n");
    assert!(p.contains("&lt;script&gt;"), "{p}");
    assert!(!p.contains("<script>"), "{p}");
    // 一致性档块级 HTML 原样透传；产品档自视觉 wave 1 起保留块级白名单标签
    // （`HTML_BLOCK_TAGS`：div/section/table/details …），但属性仍走同一套净化。
    assert!(commonmark("<div>\nhi\n</div>\n").contains("<div>"));
    assert!(
        product("<div>\nhi\n</div>\n").contains("<div>"),
        "块级白名单标签必须原样保留（C13 最大短板）"
    );
    assert!(
        !product("<div onclick=\"x()\">hi</div>\n").contains("onclick"),
        "白名单标签的事件属性必须剥离"
    );
    assert!(
        product("<div class=\"note\">\nhi\n</div>\n").contains("<div class=\"note\">"),
        "安全属性必须保留（否则样式类全丢）"
    );
}

// ===== 审计面 5：表格对齐 / details / 未知 callout 回退 =====

#[test]
fn g1_table_alignment_details_and_unknown_callout() {
    let s = Session::open("| a | b | c |\n| :-: | --: | --- |\n| 1 | 2 | 3 |\n");
    let (id, kind, _) = s.blocks()[0].clone();
    assert_eq!(kind, BlockKind::Table);
    let t = s.table(id).expect("table derive");
    assert_eq!(
        t.aligns,
        vec![CellAlign::Center, CellAlign::Right, CellAlign::None]
    );
    let html = product("| a | b | c |\n| :-: | --: | --- |\n| 1 | 2 | 3 |\n");
    assert!(
        html.contains("<th style=\"text-align: center\">a</th>"),
        "{html}"
    );
    assert!(
        html.contains("<th style=\"text-align: right\">b</th>"),
        "{html}"
    );
    assert!(html.contains("<th>c</th>"), "{html}");

    let details = product("<details>\n<summary>S</summary>\n\n正文\n\n</details>\n");
    assert!(
        details.contains("<details open><summary>S</summary>"),
        "{details}"
    );
    assert!(details.contains("<p>正文</p>"), "{details}");
    assert!(details.contains("</details>"), "{details}");

    // 未知 callout 类型（不在内置/注册表）回退普通引用块（产品档消隐标记）。
    let unknown = product("> [!FIXME]\n> hi\n");
    assert!(unknown.contains("<blockquote>"), "{unknown}");
    assert!(!unknown.contains("[!FIXME]"), "{unknown}");
}

// ===== 审计面 6：引用式链接 / 脚注编号 / 裸链接 / 行内 HTML =====

#[test]
fn g1_link_and_inline_html_safety() {
    let bare = product("www.example.com and mail@example.com\n");
    assert!(
        bare.contains("<a href=\"http://www.example.com\">www.example.com</a>"),
        "{bare}"
    );
    assert!(
        bare.contains("<a href=\"mailto:mail@example.com\">mail@example.com</a>"),
        "{bare}"
    );

    let a = product("<a href=\"javascript:alert(1)\">x</a>\n");
    assert!(!a.contains("javascript"), "{a}");
    assert!(a.contains("<a>x</a>"), "{a}");

    let img = product("<img src=\"javascript:alert(1)\">\n");
    assert!(!img.contains("javascript"), "{img}");

    // 尖括号 destination 保留内部空格并百分号编码。
    let spaced = product("[a](<b c>)\n");
    assert!(spaced.contains("href=\"b%20c\""), "{spaced}");
}

// ===== G1-02 回归：引用式定义行尾反斜杠的 dest 区间不得越界 =====

#[test]
fn g1_ref_def_trailing_backslash_keeps_url_within_document() {
    let md = "[a][a]\n\n[a]: x\\";
    let s = Session::open(md);
    let url = s
        .blocks()
        .iter()
        .filter_map(|(id, _, _)| s.block_inlines(*id))
        .flatten()
        .find(|n| matches!(n.kind, InlineKind::Link))
        .and_then(|n| n.url)
        .expect("应解析出引用式链接");
    assert!(
        url.end <= md.len(),
        "url 越界: {url:?} > doclen {}",
        md.len()
    );
    assert!(s.text_slice(url).is_some(), "url 不是合法文档区间: {url:?}");
    // 与 pulldown-cmark 一致：行尾反斜杠按字面保留。
    assert_eq!(commonmark(md), "<p><a href=\"x%5C\">a</a></p>\n");
}

// ===== G1-03 回归：一致性档不渲染编辑器 Callout =====

#[test]
fn g1_conformance_tier_renders_admonition_as_blockquote() {
    let cm = commonmark("> [!NOTE]\n> hi\n");
    assert_eq!(cm, "<blockquote>\n<p>[!NOTE]\nhi</p>\n</blockquote>\n");
    assert!(!cm.contains("class=\"callout"), "{cm}");
    assert!(product("> [!NOTE]\n> hi\n").contains("class=\"callout callout-note\""));
    // 未知类型在一致性档同样保留原文。
    assert!(commonmark("> [!FIXME]\n> hi\n").contains("[!FIXME]"));
}

// ===== G1-04 回归：缩进围栏不得误判 Front Matter =====

#[test]
fn g1_indented_frontmatter_fence_is_not_frontmatter() {
    let s = Session::open("  ---\ntitle: x\n  ---\n");
    assert!(
        !matches!(s.blocks()[0].1, BlockKind::FrontMatter(_)),
        "缩进 `---` 不得成为 Front Matter：{:?}",
        s.blocks()
    );
    assert_eq!(s.blocks()[0].1, BlockKind::ThematicBreak);

    let tab = Session::open("\t+++\na = 1\n\t+++\n");
    assert!(
        !tab.blocks()
            .iter()
            .any(|(_, k, _)| matches!(k, BlockKind::FrontMatter(_))),
        "缩进 `+++` 不得成为 Front Matter"
    );
}

// ===== G1-05 回归：深嵌套不得栈溢出 =====

#[test]
fn g1_deep_blockquote_does_not_overflow() {
    let md = format!("{}deep\n", "> ".repeat(2000));
    let html = product(&md);
    assert!(html.contains("<blockquote>"), "正常前缀应渲染为引用块");
    assert!(html.contains("<pre>"), "超过深度上限的部分应降级为可见源码");
}

#[test]
fn g1_deep_list_does_not_overflow() {
    let mut md = String::new();
    for i in 0..800 {
        md.push_str(&"  ".repeat(i));
        md.push_str("- x\n");
    }
    let html = product(&md);
    assert_eq!(html.matches("<li>").count(), 800, "列表项不得丢失");
}

/// 复核回归（G1-02 / review-a）：反斜杠只转义 ASCII 标点。
/// 行尾孤立 `\` 后是换行/空白的常规文档不得让 dest 跨行吞掉下一行正文，
/// CRLF 不得把 `\r` 带进 href，`<x\>` 的 `>` 被转义后定义必须非法。
#[test]
fn g1_ref_def_trailing_backslash_does_not_swallow_next_line() {
    let cases = [
        (
            "[a][a]\n\n[a]: x\\\nnext\n",
            "<a href=\"x%5C\">a</a>",
            Some("next"),
        ),
        (
            "[a][a]\n\n[a]: x\\\r\nnext\r\n",
            "<a href=\"x%5C\">a</a>",
            Some("next"),
        ),
        ("[a][a]\n\n[a]: x\\ \n", "<a href=\"x%5C\">a</a>", None),
        ("[a][a]\n\n[a]: x\\\\\n", "<a href=\"x%5C\">a</a>", None),
    ];
    for (md, href, visible) in cases {
        let html = commonmark(md);
        assert!(html.contains(href), "{md:?} -> {html}");
        assert!(
            !html.contains("%0A") && !html.contains("%0D"),
            "href 不得含换行: {html}"
        );
        if let Some(v) = visible {
            assert!(html.contains(v), "下一行正文必须保留: {html}");
        }
    }
    // `<x\>`：`>` 被转义，尖括号 dest 无合法闭合 → 定义非法，链接保持纯文本。
    let html = commonmark("[a][a]\n\n[a]: <x\\>\n");
    assert!(
        html.contains("[a][a]"),
        "非法尖括号 dest 不应被接受: {html}"
    );
}
