use super::*;

use crate::syntax::block::RefMap;
use crate::syntax::model::{HtmlAttrs, HtmlTag, ImageAlign, InlineKind, InlineNode};

fn parse(text: &str) -> Vec<InlineNode> {
    parse_inlines(text, 0, &RefMap::new())
}

/// 首个 Link 节点（含嵌套在强调/删除线内的）。
fn find_link(ns: &[InlineNode]) -> Option<&InlineNode> {
    for n in ns {
        if n.kind == InlineKind::Link {
            return Some(n);
        }
        if let Some(f) = find_link(&n.children) {
            return Some(f);
        }
    }
    None
}

/// 首个 Image 节点（含嵌套）。用于断言「不得误判为图片」。
fn find_image(ns: &[InlineNode]) -> Option<&InlineNode> {
    for n in ns {
        if n.kind == InlineKind::Image {
            return Some(n);
        }
        if let Some(f) = find_image(&n.children) {
            return Some(f);
        }
    }
    None
}

#[test]
fn strong_basic() {
    assert_eq!(sexp(&parse("a **bold** c")), "Strong[2..10 c=4..8]");
}

#[test]
fn emph_basic() {
    assert_eq!(sexp(&parse("*a*")), "Emph[0..3 c=1..2]");
}

#[test]
fn code_is_literal_no_nesting() {
    assert_eq!(sexp(&parse("`**x**`")), "Code[0..7 c=1..6]");
}

#[test]
fn code_span_marker_runs_must_match_length() {
    // Example 347：开 run 3 个、闭 run 2 个 → 不成代码段
    assert_eq!(sexp(&parse("```foo``")), "");
    // 等长 run：``a``
    assert_eq!(sexp(&parse("``a``")), "Code[0..5 c=2..3]");
    // Example 340：内层 `` 不是闭标记，等长的末尾单反引号闭合
    assert_eq!(sexp(&parse("` foo `` bar `")), "Code[0..14 c=1..13]");
}

#[test]
fn math_basic() {
    assert_eq!(sexp(&parse("$x+y$")), "Math[0..5 c=1..4]");
}

#[test]
fn math_rejects_price_and_inner_space() {
    assert_eq!(sexp(&parse("$5 and $6")), ""); // 价格：内容尾空格 + 闭 $ 后随数字
    assert_eq!(sexp(&parse("$x$5")), ""); // 闭 $ 后随数字
    assert_eq!(sexp(&parse("$ x$")), ""); // 首空格
    assert_eq!(sexp(&parse("$x $")), ""); // 尾空格
}

#[test]
fn autolink_uri_and_email() {
    assert_eq!(sexp(&parse("<a+b+c:d>")), "Link[0..9 c=1..8 url=1..8]");
    assert_eq!(sexp(&parse("<a@b.c>")), "Link[0..7 c=1..6 url=1..6]");
    // scheme 至少 2 字符：`<m:abc>` 不是自动链接
    assert_eq!(sexp(&parse("<m:abc>")), "");
    // 内容含空格 / 无 scheme / 空：均非自动链接
    assert_eq!(sexp(&parse("<https://foo.bar/baz bim>")), "");
    assert_eq!(sexp(&parse("<foo.bar.baz>")), "");
    assert_eq!(sexp(&parse("<>")), "");
}

#[test]
fn link_basic() {
    assert_eq!(
        sexp(&parse("[t](http://a)")),
        "Link[0..13 c=1..2 url=4..12]"
    );
}

#[test]
fn link_with_strong_child() {
    // ADR-003 嵌套用例：链接文本内可含 strong
    assert_eq!(
        sexp(&parse("[link **bold**](url)")),
        "Link[0..20 c=1..14 url=16..19 Strong[6..14 c=8..12]]"
    );
}

#[test]
fn strong_with_emph_child() {
    assert_eq!(
        sexp(&parse("**a *b* c**")),
        "Strong[0..11 c=2..9 Emph[4..7 c=5..6]]"
    );
}

#[test]
fn adjacent_strong_runs_nest_per_delimiter_run() {
    // delimiter-run（0c P1 起）：`**a **b** c**` 闭标记就近匹配 → 嵌套 strong，
    // 与 CommonMark 一致（旧「最左匹配得两个并列 strong」分歧已消除）
    assert_eq!(
        sexp(&parse("**a **b** c**")),
        "Strong[0..13 c=2..11 Strong[4..9 c=6..7]]"
    );
}

#[test]
fn unclosed_or_empty_markers_are_text() {
    assert_eq!(sexp(&parse("**a")), ""); // 未闭合
    assert_eq!(sexp(&parse("****")), ""); // 空内容
    assert_eq!(sexp(&parse("*")), "");
    assert_eq!(sexp(&parse("`")), "");
    assert_eq!(sexp(&parse("``")), ""); // 空代码
}

#[test]
fn escaped_markers_are_text() {
    assert_eq!(sexp(&parse("\\*a*")), ""); // `\*a*`
    assert_eq!(sexp(&parse("\\\\**a**")), "Strong[2..7 c=4..5]"); // `\\` 转义反斜杠，其后 strong 仍成立
}

#[test]
fn nesting_depth_capped_at_max() {
    // B5 保险丝：超深嵌套不得栈溢出（MAX_INLINE_DEPTH=16）。
    // image alt 为纯文本（无子节点），嵌套链靠 link→image→link 交替
    let doc = format!("{}a{}", "[![".repeat(40), "](i)](u)".repeat(40));
    let _ = parse(&doc); // 不 panic 即通过
}

#[test]
fn emph_closed_by_first_star_of_double() {
    // 闭 run 长度 2 与开 run 长度 1 匹配：消费 1 个 `*` 成 Emph，余 1 个为纯文本
    assert_eq!(sexp(&parse("*a**")), "Emph[0..3 c=1..2]");
}

#[test]
fn links_do_not_nest() {
    // 内层优先（cmark 括号栈语义）：`[b](u)` 成链，外层开括号失效为纯文本
    assert_eq!(sexp(&parse("[a [b](u)](v)")), "Link[3..9 c=4..5 url=7..8]");
    // 文本可含成对嵌套方括号（#0512）：内层不成链时外层成链
    assert_eq!(
        sexp(&parse("[link [foo [bar]]](/uri)")),
        "Link[0..24 c=1..17 url=19..23]"
    );
    // 内层 `]` 在代码段/行内 HTML 内不参与配对（#0524/#0536）
    assert!(parse("[foo <bar attr=\"](baz)\">")
        .iter()
        .all(|n| n.kind != InlineKind::Link));
    assert_eq!(
        sexp(&parse("[a `]` b](u)")),
        "Link[0..12 c=1..8 url=10..11 Code[3..6 c=4..5]]"
    );
}

#[test]
fn multibyte_offsets_are_bytes() {
    // `中文 ` 7 字节；粗 = 3 字节。一切区间为字节偏移
    assert_eq!(sexp(&parse("中文 **粗**")), "Strong[7..14 c=9..12]");
}

#[test]
fn inline_crosses_soft_break() {
    // 段落内软换行可穿过 inline 内容
    assert_eq!(sexp(&parse("a *b\nc* d")), "Emph[2..7 c=3..6]");
}

#[test]
fn two_code_spans_in_one_line() {
    assert_eq!(
        sexp(&parse("`a` `b`")),
        "Code[0..3 c=1..2] Code[4..7 c=5..6]"
    );
}

#[test]
fn two_math_nodes_in_one_line() {
    assert_eq!(
        sexp(&parse("$a$ b $c$")),
        "Math[0..3 c=1..2] Math[6..9 c=7..8]"
    );
}

#[test]
fn link_url_stops_at_first_paren() {
    // CommonMark：非尖括号 URL 允许平衡括号
    assert_eq!(sexp(&parse("[t](a(b)c)")), "Link[0..10 c=1..2 url=4..9]");
    assert_eq!(sexp(&parse("[t](a(b))")), "Link[0..9 c=1..2 url=4..8]");
    // 未平衡：末尾 `)` 消费后 depth>0，整段非链接
    assert_eq!(sexp(&parse("[t](a(b)")), "");
}

#[test]
fn link_dest_rejects_space() {
    // #0488：`/my uri` 含空格，非合法目标
    assert_eq!(sexp(&parse("[link](/my uri)")), "");
}

#[test]
fn link_dest_rejects_newline() {
    // #0490：裸目标不可含换行
    assert_eq!(sexp(&parse("[link](foo\nbar)")), "");
    // #0491：尖括号目标同样不可含换行
    assert_eq!(sexp(&parse("[link](<foo\nbar>)")), "");
}

#[test]
fn link_dest_angle_bracket() {
    // 尖括号目标：内容不含换行/未转义尖括号
    assert_eq!(
        sexp(&parse("[t](</my uri>)")),
        "Link[0..14 c=1..2 url=5..12]"
    );
    // #0493：转义 `>` 后无闭合尖括号 → 非链接
    assert_eq!(sexp(&parse("[link](<foo\\>)")), "");
    // #0494：`<b)c` 缺闭合尖括号
    assert_eq!(sexp(&parse("[a](<b)c")), "");
}

#[test]
fn link_dest_balanced_parens() {
    // #0497：`foo(and(bar)` 缺一层闭括号
    assert_eq!(sexp(&parse("[link](foo(and(bar))")), "");
    // 平衡括号合法
    assert_eq!(
        sexp(&parse("[link](foo(and(bar)))")),
        "Link[0..21 c=1..5 url=7..20]"
    );
}

#[test]
fn bare_url_basic_prefixes() {
    // W1-5：三种前缀（url 指向源码本身，协议补全在消费侧完成）
    assert_eq!(sexp(&parse("www.a.com")), "Link[0..9 c=0..9 url=0..9]");
    assert_eq!(
        sexp(&parse("http://a.com")),
        "Link[0..12 c=0..12 url=0..12]"
    );
    assert_eq!(
        sexp(&parse("https://a.com")),
        "Link[0..13 c=0..13 url=0..13]"
    );
    assert_eq!(
        sexp(&parse("Visit www.a.com now")),
        "Link[6..15 c=6..15 url=6..15]"
    );
}

#[test]
fn bare_url_trailing_punctuation_stripped() {
    // GFM：`.` `,` `;` `:` `!` `?` `*` `_` `~` 不属于 URL 尾
    for (src, end) in [
        ("www.a.com.", 9usize),
        ("www.a.com,", 9),
        ("www.a.com;", 9),
        ("www.a.com:", 9),
        ("www.a.com!", 9),
        ("www.a.com?", 9),
        ("**www.a.com**", 11),
        ("_www.a.com_", 10),
        ("~~www.a.com~~", 11),
    ] {
        let ns = parse(src);
        let link = find_link(&ns).expect(src);
        assert_eq!(link.url.unwrap().end, end, "{src} 尾部标点应剥离");
    }
}

#[test]
fn legacy_spaced_anchor_destination_is_parsed() {
    // 旧版 Veil 目录锚点含空格：仍须识别为链接，目标原文保持完整（含空白）。
    let src = "[第三章 结论](#第三章 - 结论)";
    let ns = parse(src);
    let link = find_link(&ns).expect("含空格锚点应成链");
    let url = link.url.expect("应有目标区间");
    assert_eq!(&src[url.start..url.end], "#第三章 - 结论");
    assert_eq!(link.range.end, src.len());
    let src = "[1.1 背景](#11- 背景)";
    let ns = parse(src);
    let link = find_link(&ns).expect("带编号的含空格锚点应成链");
    let url = link.url.unwrap();
    assert_eq!(&src[url.start..url.end], "#11- 背景");
    assert_eq!(link.range.end, src.len());
    // 目标前允许空白、尾随空白：`(# 第一章 - 介绍 )`
    let src = "[第一章 介绍](# 第一章 - 介绍 )";
    let link = parse(src)
        .into_iter()
        .find(|n| n.kind == InlineKind::Link)
        .expect("含前导/尾随空格的锚点应成链");
    let url = link.url.unwrap();
    assert_eq!(&src[url.start..url.end], "# 第一章 - 介绍 ");
    // 括号平衡不跨越 `)`；未闭合仍不是链接。
    let src = "[x](#a (b) c)";
    let ns = parse(src);
    let link = find_link(&ns).expect("平衡括号内的空格可容错");
    let url = link.url.unwrap();
    assert_eq!(&src[url.start..url.end], "#a (b) c");
    assert_eq!(sexp(&parse("[x](#a")), "");
}

#[test]
fn spaced_non_anchor_destination_stays_invalid() {
    // 只放宽 `#` 锚点：外部 URL / 危险 scheme 含空格仍按 CommonMark 判非法。
    for src in [
        "[x](https://a.example/a b)",
        "[x](javascript:alert(1) x)",
        "[x](a b)",
    ] {
        // 裸 URL 自动识别可能另建链接节点，但 `[x](...)` 整体不得成链。
        let ns = parse(src);
        assert!(
            ns.iter()
                .filter(|n| n.kind == InlineKind::Link)
                .all(|n| n.range.start != 0),
            "{src} 不得因锚点容错整体成链"
        );
    }
    // 标准 `(#a \"title\")` 仍走 title 分支：目标不含 title。
    let src = "[x](#a \"t\")";
    let link = parse(src)
        .into_iter()
        .find(|n| n.kind == InlineKind::Link)
        .expect("带 title 的锚点链接");
    let url = link.url.unwrap();
    assert_eq!(&src[url.start..url.end], "#a");
}

#[test]
fn bare_url_balanced_parens_kept() {
    // GFM 规则：成对括号属 URL，未配对的 `)` 终止
    let ns = parse("www.a.com/x+(b)");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 15);
    let ns = parse("(www.a.com/x)");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 12, "外层未配对 `)` 不计入");
}

#[test]
fn bare_url_not_inside_code_or_autolink_or_markup() {
    // 代码段内不成链（已被 Code 节点覆盖）
    assert_eq!(sexp(&parse("`www.a.com`")), "Code[0..11 c=1..10]");
    // CommonMark 显式自动链接（`<...>`）由原逻辑处理，裸 URL 不抢
    assert_eq!(
        sexp(&parse("<http://a.com>")),
        "Link[0..14 c=1..13 url=1..13]"
    );
    // `<...>` 内含空格 → 显式自动链接非法，裸 URL 也不应接管
    assert_eq!(sexp(&parse("<http://a.com x>")), "");
    // 已有链接文本内不成链
    assert_eq!(
        sexp(&parse("[www.a.com](u)")),
        "Link[0..14 c=1..10 url=12..13]"
    );
}

#[test]
fn bare_url_unbalanced_parens_stripped_after_suffix() {
    // GFM：扫到空白后才按括号收支剥尾部 `)`；中段未配对 `)` 不影响
    let ns = parse("www.a.com/x+(b))+ok");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 19, "尾部 `ok` 属 URL，中段 `)` 保留");
    let ns = parse("www.a.com/x+(b)))");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 15, "多出的两个 `)` 应剔除");
}

#[test]
fn bare_url_entity_tail_excluded() {
    // `&hl;` 是实体样式，整体排除；正常 `&x=y` 保留
    let ns = parse("www.a.com/?q=a&hl;");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(
        &"www.a.com/?q=a&hl;"[..link.url.unwrap().end],
        "www.a.com/?q=a"
    );
    let ns = parse("www.a.com/?q=a&hl=en");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 20);
}

#[test]
fn bare_url_any_scheme() {
    // 任意 `scheme://`（含 ftp）都成链；scheme 至少 2 字符
    let ns = parse("ftp://foo.bar.baz");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 17);
    assert_eq!(sexp(&parse("m://x.y")), "");
    // `www.` 紧贴单词内部不接管
    assert_eq!(sexp(&parse("awww.a.com")), "");
}

#[test]
fn bare_url_stops_at_cjk_punctuation() {
    // TASK04-D003：`。下` 不得成为链接的一部分。
    let src = "见 https://example.com。下";
    let ns = parse(src);
    let link = find_link(&ns).expect("裸 URL 应成链");
    assert_eq!(
        &src[link.url.unwrap().start..link.url.unwrap().end],
        "https://example.com"
    );
    // 全角逗号/括号同样终止；括号后的中文保留。
    let src = "看 https://a.example/x，后再看";
    let ns = parse(src);
    let link = find_link(&ns).expect("裸 URL 应成链");
    assert_eq!(
        &src[link.url.unwrap().start..link.url.unwrap().end],
        "https://a.example/x"
    );
    // 对照：URL 内的非 ASCII 字母（中文路径）仍被保留。
    let src = "https://例子.example/路径";
    let ns = parse(src);
    let link = find_link(&ns).expect("裸 URL 应成链");
    assert_eq!(link.url.unwrap().end, src.len());
}

#[test]
fn bare_url_after_closed_autolink_is_linked() {
    // TASK04-D010：闭合的 `<...>` 不能再把后续裸 URL 判为“尖括号内”而抑制。
    let src = "<https://a.example> https://b.example www.example.com";
    let ns = parse(src);
    let links: Vec<&InlineNode> = ns.iter().filter(|n| n.kind == InlineKind::Link).collect();
    assert_eq!(links.len(), 3, "自动链接 + 两个裸链接: {ns:?}");
    assert_eq!(links[0].range.end, 19);
    assert_eq!(
        &src[links[1].range.start..links[1].range.end],
        "https://b.example"
    );
    assert_eq!(
        &src[links[2].range.start..links[2].range.end],
        "www.example.com"
    );
    // 对照：普通文本中的 `>` 不影响其后裸 URL。
    let ns = parse("x > y https://b.example");
    assert_eq!(ns.iter().filter(|n| n.kind == InlineKind::Link).count(), 1);
}

#[test]
fn escaped_dollar_is_not_math_closer() {
    // TASK04-D005：`\$` 是转义美元，不是闭定界符。
    let ns = parse("$6 \\$");
    assert!(
        ns.iter().all(|n| n.kind != InlineKind::Math),
        "$6 \\$ 不应形成 Math: {ns:?}"
    );
    // 对照：未转义 `$` 仍闭合。
    assert_eq!(sexp(&parse("$x$")), "Math[0..3 c=1..2]");
    // 两个反斜杠是字面反斜杠 + 真定界符。
    assert_eq!(sexp(&parse("$x\\\\$")), "Math[0..5 c=1..4]");
}

#[test]
fn inline_details_open_attribute_is_preserved() {
    // TASK04-D008：布尔属性 `open` 必须记录（导出层写回 `<details open>`）。
    let ns = parse("<details open><summary>S</summary>body</details>");
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Details);
            assert!(attrs.open, "open 属性应保留");
        }
        other => panic!("expected Html Details, got {other:?}"),
    }
    let ns = parse("<details><summary>S</summary>body</details>");
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => assert!(!attrs.open),
        other => panic!("expected Html Details, got {other:?}"),
    }
}

#[test]
fn bare_email_autolink() {
    for src in ["foo@bar.baz", "hello+xyz@mail.example", "a.b-c_d@a.b"] {
        let ns = parse(src);
        let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
        assert_eq!(link.url.unwrap().end, src.len(), "{src} 应整体成链");
    }
    // 域名含 `+` 非法；尾部 `-` / `_` 非法；句末 `.` 不属于链接
    for src in [
        "hello@mail+xyz.example",
        "a.b-c_d@a.b-",
        "a.b-c_d@a.b_",
        "foo@bar",
    ] {
        assert_eq!(sexp(&parse(src)), "", "{src} 不应成链");
    }
    let ns = parse("a.b-c_d@a.b.");
    let link = ns.iter().find(|n| n.kind == InlineKind::Link).unwrap();
    assert_eq!(link.url.unwrap().end, 11);
    // 代码段/尖括号内不接管
    assert_eq!(sexp(&parse("`foo@bar.baz`")), "Code[0..13 c=1..12]");
    assert_eq!(
        sexp(&parse("<foo@bar.baz>")),
        "Link[0..13 c=1..12 url=1..12]"
    );
    // 已有 scheme 前缀（`mailto:`）不当作裸邮箱
    assert_eq!(sexp(&parse("mailto:foo@bar.baz")), "");
}

#[test]
fn link_dest_with_title() {
    assert_eq!(
        sexp(&parse("[t](/url \"title\")")),
        "Link[0..17 c=1..2 url=4..8]"
    );
    assert_eq!(
        sexp(&parse("[t](/url 'title')")),
        "Link[0..17 c=1..2 url=4..8]"
    );
    assert_eq!(
        sexp(&parse("[t](/url (title))")),
        "Link[0..17 c=1..2 url=4..8]"
    );
    // #0508：双引号 title 内含未转义 `"`
    assert_eq!(sexp(&parse("[t](/url \"title \"and\" title\")")), "");
}

#[test]
fn link_dest_empty_allowed() {
    assert_eq!(sexp(&parse("[t]()")), "Link[0..5 c=1..2 url=4..4]");
}

#[test]
fn link_dest_multiline_whitespace() {
    // #0510：`](` 与目标之间、目标与 title 之间允许换行
    assert_eq!(
        sexp(&parse("[link](   /uri\n  \"title\"  )")),
        "Link[0..27 c=1..5 url=10..14]"
    );
}

#[test]
fn link_dest_invalid_falls_back_to_shortcut() {
    // #0568：`[foo](not a link)` URL 含空格 → inline 链接失败，shortcut 查表
    let mut refs = RefMap::new();
    refs.insert("foo".into(), (crate::range::Range::new(21, 26), None));
    let nodes = parse_inlines("[foo](not a link)", 0, &refs);
    assert_eq!(sexp(&nodes), "Link[0..5 c=1..4 url=21..26]");
}

// ===== Image（切片 13）：`![alt](url)` =====

#[test]
fn image_basic() {
    // 逐字节：!=0 [=1 a=2 ]=3 (=4 p=5 . . n g = 5..10 )=10
    assert_eq!(sexp(&parse("![a](p.png)")), "Image[0..11 c=2..3 url=5..10]");
}

#[test]
fn image_empty_alt_allowed() {
    // ![]()：空 alt 与空 URL 均合法（CommonMark 图片语法）；视图侧无加载键时显 alt
    assert_eq!(sexp(&parse("![](u)")), "Image[0..6 c=2..2 url=4..5]");
    assert_eq!(sexp(&parse("![]()")), "Image[0..5 c=2..2 url=4..4]");
}

#[test]
fn image_unclosed_or_missing_url_is_text() {
    assert_eq!(sexp(&parse("![a](u")), ""); // 未闭合 `)`
    assert_eq!(sexp(&parse("![a]")), ""); // 缺 `](`
                                          // 空 URL 仍是 Image（不是退化成 Link 的 `[a]()`）
    assert_eq!(sexp(&parse("![a]()")), "Image[0..6 c=2..3 url=5..5]");
}

#[test]
fn image_alt_may_nest_inline() {
    // CommonMark：image alt 为纯文本，不产生子节点
    assert_eq!(sexp(&parse("![**b**](u)")), "Image[0..11 c=2..7 url=9..10]");
}

#[test]
fn image_inside_link_text() {
    // 徽章写法：Link 文本内嵌 Image，两者区间各自独立
    assert_eq!(
        sexp(&parse("[![a](i)](u)")),
        "Link[0..12 c=1..8 url=10..11 Image[1..8 c=3..4 url=6..7]]"
    );
}

#[test]
fn image_fullwidth_delimiters() {
    // 全角开闭：`!` `[` 图(3B) `]` `（`(3B) `a.png` `）`(3B)
    assert_eq!(
        sexp(&parse("![图]（a.png）")),
        "Image[0..17 c=2..5 url=9..14]"
    );
}

#[test]
fn image_fullwidth_mixed_with_halfwidth() {
    // 只换开定界符：`（` 3B 与半角 `)` 混用
    assert_eq!(
        sexp(&parse("![图]（a.png)")),
        "Image[0..15 c=2..5 url=9..14]"
    );
    // 只换闭定界符：半角 `(` 与 `）` 3B 混用
    assert_eq!(
        sexp(&parse("![图](a.png）")),
        "Image[0..15 c=2..5 url=7..12]"
    );
}

#[test]
fn image_fullwidth_requires_paired_closer() {
    // 只有开定界符全角、没有闭合符：仍是普通文字（不吞后续内容）
    assert_eq!(sexp(&parse("![图]（a.png")), "");
    assert!(find_image(&parse("![图]（a.png")).is_none());
}

#[test]
fn plain_fullwidth_parentheses_are_not_images() {
    // 普通正文里的全角括号不得被当成图片定界符
    assert_eq!(sexp(&parse("这是（说明）文字")), "");
    assert!(find_image(&parse("这是（说明）文字")).is_none());
    // 强调内的全角括号同理
    assert!(find_image(&parse("**（强调）**")).is_none());
    // 纯 ASCII 图片目标含空格仍按 CommonMark 语义降级为文字（不受本扩展影响）
    assert!(find_image(&parse("![a](x y)")).is_none());
}

#[test]
fn image_fullwidth_alt_and_dest_with_spaces() {
    // alt 含空格、目标含空格：alt/dest 区间须各自正确切出
    let nodes = parse("![未命名 图]（a b.png）");
    assert_eq!(sexp(&nodes), "Image[0..29 c=2..15 url=19..26]");
    let img = nodes.first().expect("image node");
    assert_eq!(&"![未命名 图]（a b.png）"[2..15], "未命名 图");
    assert_eq!(&"![未命名 图]（a b.png）"[19..26], "a b.png");
    assert_eq!(img.kind, InlineKind::Image);
}

#[test]
fn escaped_bang_is_literal() {
    // `\!` 转义后余下 `[a](u)` 按普通 Link 解析
    assert_eq!(sexp(&parse("\\![a](u)")), "Link[2..8 c=3..4 url=6..7]");
}

// ===== Highlight（N3c）：`==text==` =====

#[test]
fn highlight_basic() {
    assert_eq!(sexp(&parse("a ==hi== c")), "Highlight[2..8 c=4..6]");
}

#[test]
fn highlight_nests_strong_and_code() {
    assert_eq!(
        sexp(&parse("==**b** `c`==")),
        "Highlight[0..13 c=2..11 Strong[2..7 c=4..5] Code[8..11 c=9..10]]"
    );
}

#[test]
fn highlight_empty_single_or_triple_equals_is_text() {
    assert_eq!(sexp(&parse("==a")), ""); // 未闭合
    assert_eq!(sexp(&parse("====")), ""); // `===` 不是开标记（空内容同理）
    assert_eq!(sexp(&parse("a =x= b")), ""); // 单 `=` 为纯文本
    assert_eq!(sexp(&parse("===x===")), ""); // 三连 `=` 边界不成节点
                                             // 三连边界不吞掉后续正常高亮
    assert_eq!(sexp(&parse("=== a ==b==")), "Highlight[6..11 c=8..9]");
}

#[test]
fn escaped_equals_is_literal() {
    assert_eq!(sexp(&parse("\\==x==")), "");
    assert_eq!(sexp(&parse("\\=\\=x\\=\\=")), "");
}

#[test]
fn highlight_multibyte_offsets_are_bytes() {
    assert_eq!(sexp(&parse("中文 ==亮==")), "Highlight[7..14 c=9..12]");
}

#[test]
fn highlight_adjacent_leftmost() {
    assert_eq!(sexp(&parse("==a ==b==")), "Highlight[0..6 c=2..4]");
}

#[test]
fn highlight_stop_bounds_bracket_pairs() {
    assert_eq!(
        sexp(&parse("==a [b c== d](url)==")),
        "Highlight[0..10 c=2..8]"
    );
}

#[test]
fn highlight_adjacent_four_equals_splits_into_two() {
    // 两个相邻高亮的 4 连等号边界：前两个 `=` 闭合前一个高亮、后两个开启后一个。
    let text = "==甲====乙==";
    let ns = parse(text);
    assert_eq!(sexp(&ns), "Highlight[0..7 c=2..5] Highlight[7..14 c=9..12]");
    assert_eq!(ns.len(), 2);
    assert!(ns.iter().all(|n| n.kind == InlineKind::Highlight));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "甲");
    assert_eq!(&text[ns[1].content.start..ns[1].content.end], "乙");
    // 区间互不重叠（首尾相接）。
    assert!(ns[0].range.end <= ns[1].range.start);
}

#[test]
fn highlight_triple_equals_boundaries_stay_literal() {
    // 4 连 run 是唯一豁免：长度 3 的 run 既不开也不闭。
    assert_eq!(sexp(&parse("===x===")), "");
    // `==x===` 的闭标记落在长度 3 的 run 上，维持「不可闭」→ 整体字面文本，
    // 不拆出 `Highlight("x")` + 字面 `=`。
    assert_eq!(sexp(&parse("==x===")), "");
}

// ===== Strikethrough（P3-4）：`~~del~~` =====

#[test]
fn strikethrough_basic() {
    assert_eq!(sexp(&parse("a ~~del~~ c")), "Strikethrough[2..9 c=4..7]");
}

#[test]
fn strikethrough_nests_strong() {
    assert_eq!(
        sexp(&parse("~~a **b** c~~")),
        "Strikethrough[0..13 c=2..11 Strong[4..9 c=6..7]]"
    );
}

#[test]
fn strikethrough_unclosed_or_empty_is_text() {
    assert_eq!(sexp(&parse("~~a")), ""); // 未闭合
    assert_eq!(sexp(&parse("~~~~")), ""); // 空内容
    assert_eq!(sexp(&parse("a ~1 b ~2")), ""); // 价格风单波浪线不误判
}

#[test]
fn single_tilde_pair_is_subscript() {
    // 单 `~` 不再是纯文本：`~x~` 是 Typora 下标简写（见 try_sup_sub）
    let text = "a ~x~ b";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Sub));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "x");
}

#[test]
fn escaped_tilde_is_literal() {
    assert_eq!(sexp(&parse("\\~\\~x")), ""); // `\~` 两处均为字面文本
}

#[test]
fn strikethrough_adjacent_leftmost() {
    // 最左匹配：`~~a ~~b~~` 先在内部 `~~` 闭合（content "a "），
    // 余下 `b~~` 的开标记未闭合为纯文本——与 strong 的已知分歧一致
    assert_eq!(sexp(&parse("~~a ~~b~~")), "Strikethrough[0..6 c=2..4]");
}

#[test]
fn strikethrough_multibyte_offsets_are_bytes() {
    // `中文 ` 7 字节；删 = 3 字节
    assert_eq!(sexp(&parse("中文 ~~删~~")), "Strikethrough[7..14 c=9..12]");
}

#[test]
fn strikethrough_stop_bounds_bracket_pairs() {
    // 括号配对不得跨越本层 stop：`[b` 的 `]` 在 `~~` 之后 → 不成对、不成链，
    // 删除线在第一个 `~~` 闭合（内容 "a [b c"），其后 ` d](url)~~` 全为纯文本
    assert_eq!(
        sexp(&parse("~~a [b c~~ d](url)~~")),
        "Strikethrough[0..10 c=2..8]"
    );
}

#[test]
fn strikethrough_still_allows_link_inside() {
    // 现状不得回退：stop 之内的 `[x](u)` 仍正常成链
    assert_eq!(
        sexp(&parse("~~[x](u)~~")),
        "Strikethrough[0..10 c=2..8 Link[2..8 c=3..4 url=6..7]]"
    );
}

#[test]
fn code_span_wins_over_strikethrough_stop() {
    // 代码段优先级高于删除线：首个 `~~` 是代码段内容，闭标记须取最后的 `~~`
    assert_eq!(
        sexp(&parse("~~a `b~~` c~~")),
        "Strikethrough[0..13 c=2..11 Code[4..9 c=5..8]]"
    );
}

#[test]
fn nested_strikethrough_limits_are_per_layer() {
    // 每层各求 limit：外层先在自己的 stop 处闭合，其后 `[a](u)` 在顶层正常成链
    assert_eq!(
        sexp(&parse("~~x ~~y [a](u)~~")),
        "Strikethrough[0..6 c=2..4] Link[8..14 c=9..10 url=12..13]"
    );
}

// ===== CommonMark delimiter-run 语义（0c P1，语料 Emphasis 段锚点） =====

#[test]
fn flanking_open_followed_by_whitespace_is_text() {
    // #0351/#0379：开标记后随空白 → 不可开
    assert_eq!(sexp(&parse("a * foo bar*")), "");
    assert_eq!(sexp(&parse("** foo bar**")), "");
    assert_eq!(sexp(&parse("*foo bar\n*")), ""); // #0367：闭标记前换行（空白）
}

#[test]
fn flanking_close_preceded_by_whitespace_is_text() {
    // #0366/#0391：闭标记前为空白 → 不可闭
    assert_eq!(sexp(&parse("*foo bar *")), "");
    assert_eq!(sexp(&parse("**foo bar **")), "");
}

#[test]
fn flanking_punctuation_rules() {
    // #0352/#0380：开标记后随标点且前为字母（非空白非标点）→ 不可开
    assert_eq!(sexp(&parse("a*\"foo\"*")), "");
    assert_eq!(sexp(&parse("a**\"foo\"**")), "");
    // #0368/#0392：第二个 run 前为 `(` 标点、后为字母 → 不可开不可闭
    assert_eq!(sexp(&parse("*(*foo)")), "");
    assert_eq!(sexp(&parse("**(**foo)")), "");
    // #0354：`$`/`£`/`€` 属标点（Unicode S 类）→ 不可开/不可闭
    assert_eq!(sexp(&parse("*$*alpha.")), "");
    assert_eq!(sexp(&parse("*£*bravo.")), "");
    assert_eq!(sexp(&parse("*€*charlie.")), "");
}

#[test]
fn underscore_basic_and_intraword_boundary() {
    // #0357：单词边界 `_` 正常成 Emph
    assert_eq!(sexp(&parse("_foo bar_")), "Emph[0..9 c=1..8]");
    // #0364：开 `_` 前为 `-` 标点 → 允许；闭 `_` 后为行尾
    assert_eq!(sexp(&parse("foo-_(bar)_")), "Emph[4..11 c=5..10]");
    // #0376：词内 `_`（两侧皆字母）不可开不可闭，外圈成对
    assert_eq!(sexp(&parse("_foo_bar_baz_")), "Emph[0..13 c=1..12]");
}

#[test]
fn intraword_underscore_neither_opens_nor_closes() {
    assert_eq!(sexp(&parse("foo_bar_baz_")), "");
    assert_eq!(sexp(&parse("a_b_c")), "");
}

#[test]
fn double_underscore_strong() {
    // #0382/#0402：词内 `__`（双侧皆字母）不可开闭 → 仅最外圈成对
    assert_eq!(sexp(&parse("__foo__")), "Strong[0..7 c=2..5]");
    assert_eq!(sexp(&parse("__foo__bar__baz__")), "Strong[0..17 c=2..15]");
}

#[test]
fn mixed_runs_split_emph_over_strong() {
    // #0350 族：`***foo***` 就近消费 → 外层 Emph（run 首字符）套内层 Strong
    assert_eq!(
        sexp(&parse("***foo***")),
        "Emph[0..9 c=1..8 Strong[1..8 c=3..6]]"
    );
    // #0413：开 run 长 3 拆为 2（strong，靠内容侧）+ 1（emph，靠外侧）；串长 13
    assert_eq!(
        sexp(&parse("***foo** bar*")),
        "Emph[0..13 c=1..12 Strong[1..8 c=3..6]]"
    );
}

#[test]
fn run_of_four_nests_strong() {
    // #0464：`****foo****` → 两层嵌套 Strong
    assert_eq!(
        sexp(&parse("****foo****")),
        "Strong[0..11 c=2..9 Strong[2..9 c=4..7]]"
    );
}

#[test]
fn rule_of_three_blocks_match() {
    // #0412：`*foo**bar*` 内 `**`（可开可闭）与外 `*` 长度和为 3 的倍数 → 不匹配
    assert_eq!(sexp(&parse("*foo**bar*")), "Emph[0..10 c=1..9]");
    // 开 run 余量消费自内容侧：`**a*` → `*` + Emph
    assert_eq!(sexp(&parse("**a*")), "Emph[1..4 c=2..3]");
}

#[test]
fn nested_emph_star() {
    // #0409：闭 run 长度 2 拆两次，就近匹配 → 嵌套 Emph
    assert_eq!(
        sexp(&parse("*foo *bar**")),
        "Emph[0..11 c=1..10 Emph[5..10 c=6..9]]"
    );
}

#[test]
fn emph_wraps_link_atom_and_link_text_resolves_emph() {
    // 强调可跨链接原子成对；链接文本内部的强调在递归段内解析
    assert_eq!(
        sexp(&parse("*[a](u)*")),
        "Emph[0..8 c=1..7 Link[1..7 c=2..3 url=5..6]]"
    );
    assert_eq!(
        sexp(&parse("[*a*](u)")),
        "Link[0..8 c=1..4 url=6..7 Emph[1..4 c=2..3]]"
    );
}

#[test]
fn escaped_underscore_is_literal() {
    // 可转义集扩展至全部 ASCII 标点（CommonMark）：`\_` 不成标记
    assert_eq!(sexp(&parse("\\_a\\_")), "");
    // #0449：转义符自身为内容，外圈 `_` 成对
    assert_eq!(sexp(&parse("foo _\\__")), "Emph[4..8 c=5..7]");
}

#[test]
fn cjk_punctuation_flanking() {
    // CJK 标点按 Unicode P 类参与 flanking：`*强调。*` 闭标记前为 `。`（标点）、
    // 后为行尾（空白）→ 可闭
    assert_eq!(sexp(&parse("*强调。*")), "Emph[0..11 c=1..10]");
    // `「`（Ps）前导不影响开标记判定
    assert_eq!(sexp(&parse("「*a*」")), "Emph[3..6 c=4..5]");
}

#[test]
fn intraword_star_allowed() {
    // `*` 无 intraword 限制：`a*b*c*` 首个配对成 Emph
    assert_eq!(sexp(&parse("a*b*c*")), "Emph[1..4 c=2..3]");
}

// ---- 批次 2-1b：括号索引预扫回归测试 ----

#[test]
fn bracket_index_matched_link_and_image() {
    // 合法链接/图片——括号索引能正确配对，pair_resolves 能正确识别
    assert_eq!(sexp(&parse("[a](b)")), "Link[0..6 c=1..2 url=4..5]");
    assert_eq!(sexp(&parse("![a](b)")), "Image[0..7 c=2..3 url=5..6]");
    // 未配对 [ —— bracket_pairs 返回 None → try_link 返回 None → 按裸文本
    assert_eq!(sexp(&parse("[[[")), "");
    assert_eq!(sexp(&parse("a [b c")), "");
}

#[test]
fn bracket_index_image_inner_not_killed() {
    // 图片开括号（内层）永不淘汰外层链接开括号
    // "[![a](b)]" —— 外层 [ 配 ]，内层 ![a](b) 成图（内层是图片开括号，不淘汰外层）
    assert_eq!(
        sexp(&parse("[![a](b)]")),
        "Image[1..8 c=3..4 url=6..7]" // 内层图片命中后淘汰了外层链接（内层是链接？不对）
    );
}

#[test]
fn bracket_index_unpaired_perf() {
    // 性能断言：10000 个未配对 [ —— 括号索引让 O(N·n) 变成 O(n)
    let s = "[".repeat(10_000);
    let start = std::time::Instant::now();
    let nodes = parse_inlines(&s, 0, &RefMap::new());
    let elapsed = start.elapsed();
    // 全是裸文本，不应产生任何节点
    assert!(nodes.is_empty(), "未配对 [ 不应产生节点");
    // ≤ 50ms：预扫一次 O(n) 就能解决所有未配对括号
    assert!(
        elapsed < std::time::Duration::from_millis(50),
        "10k 未配对 [ inline 解析 {}ms 超过 50ms 预算，O(n²) 仍存在",
        elapsed.as_millis()
    );
}

// ---- 批次 2-2：反引号 run 索引回归测试 ----

#[test]
fn code_span_basic_and_nested() {
    assert_eq!(sexp(&parse("`code`")), "Code[0..6 c=1..5]");
    assert_eq!(sexp(&parse("``")), ""); // 空代码段
    assert_eq!(sexp(&parse("```foo``")), ""); // 不等长 run（Example 347）
                                              // 独立代码段 + 后续文本；node.end = close_pos + open = 3
    assert_eq!(sexp(&parse("`a`b`")), "Code[0..3 c=1..2]");
}

#[test]
fn code_span_unmatched_perf() {
    // 性能断言：512KB 含不匹配反引号 run
    // O(n) 预扫 + O(runs) 查找，73ms 是线性水平（原 O(n²) 是秒级）
    let s = format!("`{}", "x".repeat(256 * 1024));
    let start = std::time::Instant::now();
    let _ = parse_inlines(&s, 0, &RefMap::new());
    let elapsed = start.elapsed();
    assert!(
        elapsed < std::time::Duration::from_millis(500),
        "512KB 不匹配反引号 inline 解析 {}ms 超过 500ms 预算",
        elapsed.as_millis()
    );
}

// ===== 批次 3：行内 HTML 白名单 =====

#[test]
fn html_whitelist_pair_basic() {
    // 两个独立的 <kbd> —— 都被解析成 Html(Kbd)
    let ns = parse("<kbd>Ctrl</kbd>+<kbd>A</kbd>");
    assert_eq!(ns.len(), 2);
    assert!(matches!(&ns[0].kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Kbd));
    assert!(matches!(&ns[1].kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Kbd));
}

#[test]
fn html_whitelist_void_self_closed() {
    // <br> 硬换行 —— HtmlSelfClosed(Br)
    let ns = parse("foo<br>bar");
    assert_eq!(ns.len(), 1);
    assert!(matches!(&ns[0].kind, InlineKind::HtmlSelfClosed { tag, .. } if *tag == HtmlTag::Br));
    // 显式自闭合写法也接受
    let ns = parse("a<br/>b");
    assert_eq!(ns.len(), 1);
    assert!(matches!(&ns[0].kind, InlineKind::HtmlSelfClosed { tag, .. } if *tag == HtmlTag::Br));
}

#[test]
fn html_whitelist_nested_sub_inside_kbd() {
    // <kbd>a<sub>b</sub>c</kbd> —— 子节点里嵌 InlineKind::Html(Sub)
    let ns = parse("<kbd>a<sub>b</sub>c</kbd>");
    assert_eq!(ns.len(), 1);
    let kbd = &ns[0];
    assert!(matches!(&kbd.kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Kbd));
    // 子节点里有 InlineKind::Html(Sub)
    assert!(kbd
        .children
        .iter()
        .any(|c| matches!(&c.kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Sub)));
}

#[test]
fn html_unclosed_pair_falls_back_to_literal() {
    // 未闭合 <kbd> —— 整段退成 HtmlLiteral
    let ns = parse("<kbd>未闭合文本");
    assert_eq!(ns.len(), 1);
    assert!(matches!(&ns[0].kind, InlineKind::HtmlLiteral));
}

#[test]
fn html_crossed_tags_falls_back_to_literal() {
    // <kbd>交叉</sub> —— 找不到 </kbd>，整段退成 HtmlLiteral
    let ns = parse("<kbd>交叉</sub>x");
    assert_eq!(ns.len(), 1);
    assert!(matches!(&ns[0].kind, InlineKind::HtmlLiteral));
}

#[test]
fn html_off_whitelist_passthrough_autolink() {
    // <div>不在白名单 —— try_html 返回 None，标签被跳过，整体按纯文本
    // 但我们无法直接断言 sexp（因为没有节点产出），而是断言没有 InlineKind::Html
    let ns = parse("<div>x</div>");
    assert!(ns
        .iter()
        .all(|n| !matches!(&n.kind, InlineKind::Html { .. })));
    // <script>alert(1)</script> —— 脚本白名单外，不是行内 Html
    let ns = parse("<script>alert(1)</script>");
    assert!(ns
        .iter()
        .all(|n| !matches!(&n.kind, InlineKind::Html { .. } | InlineKind::HtmlLiteral)));
}

#[test]
fn html_remote_img_src_stripped() {
    // 远程 src 不写入 src（保持为空），但保留在 remote_src 供 UI 加载
    let ns = parse(r#"<img src="http://evil/x.png" alt="bad">"#);
    assert_eq!(ns.len(), 1);
    match &ns[0].kind {
        InlineKind::HtmlSelfClosed { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Img);
            assert!(attrs.src.is_none(), "远程 src 应被清空");
            assert_eq!(
                attrs.remote_src.as_deref(),
                Some("http://evil/x.png"),
                "远程地址应保留在 remote_src"
            );
            assert_eq!(attrs.alt.as_deref(), Some("bad"));
        }
        _ => panic!("expected HtmlSelfClosed Img"),
    }
    // https 大小写不敏感
    let ns = parse(r#"<img src="HTTPS://Example.COM/a.png">"#);
    match &ns[0].kind {
        InlineKind::HtmlSelfClosed { attrs, .. } => {
            assert!(attrs.src.is_none(), "HTTPS 大写也应视为远程");
            assert_eq!(
                attrs.remote_src.as_deref(),
                Some("HTTPS://Example.COM/a.png")
            );
        }
        _ => panic!(),
    }
    // 本地 src 保留，remote_src 不设置
    let ns = parse(r#"<img src="local.png" alt="ok">"#);
    match &ns[0].kind {
        InlineKind::HtmlSelfClosed { attrs, .. } => {
            assert_eq!(attrs.src.as_deref(), Some("local.png"));
            assert!(attrs.remote_src.is_none(), "本地地址不应进 remote_src");
            assert_eq!(attrs.alt.as_deref(), Some("ok"));
        }
        _ => panic!(),
    }
    // 危险/相对 scheme 均不视为远程
    for input in [
        r#"<img src="javascript:alert(1)">"#,
        r#"<img src="data:image/png;base64,AA">"#,
        r#"<img src="file:///C:/a.png">"#,
        r#"<img src="./a.png">"#,
    ] {
        let ns = parse(input);
        match &ns[0].kind {
            InlineKind::HtmlSelfClosed { attrs, .. } => {
                assert!(attrs.remote_src.is_none(), "{input} 不应进 remote_src");
            }
            _ => panic!("expected HtmlSelfClosed Img for {input}"),
        }
    }
}

#[test]
fn html_img_explicit_size_parsed() {
    // 合法：纯十进制数字（含无引号与首尾空白）
    let ns = parse(r#"<img src="a.png" width="120" height=80>"#);
    match &ns[0].kind {
        InlineKind::HtmlSelfClosed { attrs, .. } => {
            assert_eq!(attrs.width, Some(120));
            assert_eq!(attrs.height, Some(80));
        }
        _ => panic!("expected HtmlSelfClosed Img"),
    }
    // 只给宽：高保持 None（由 UI 按原图比例推高）
    let ns = parse(r#"<img src="a.png" width="120">"#);
    match &ns[0].kind {
        InlineKind::HtmlSelfClosed { attrs, .. } => {
            assert_eq!(attrs.width, Some(120));
            assert_eq!(attrs.height, None);
        }
        _ => panic!("expected HtmlSelfClosed Img"),
    }
    // 非法值：单位/百分比/负数/零/非数字/溢出 → 忽略该属性
    for (input, want_w, want_h) in [
        (r#"<img src="a.png" width="100px">"#, None, None),
        (r#"<img src="a.png" width="50%">"#, None, None),
        (r#"<img src="a.png" width="-5">"#, None, None),
        (r#"<img src="a.png" width="0" height="0">"#, None, None),
        (r#"<img src="a.png" width="abc">"#, None, None),
        (r#"<img src="a.png" height="99999999999">"#, None, None),
        (r#"<img src="a.png" width="">"#, None, None),
        // 一个合法一个非法：只保留合法那个
        (
            r#"<img src="a.png" width="64" height="4x">"#,
            Some(64),
            None,
        ),
    ] {
        match &parse(input)[0].kind {
            InlineKind::HtmlSelfClosed { attrs, .. } => {
                assert_eq!(attrs.width, want_w, "{input} width");
                assert_eq!(attrs.height, want_h, "{input} height");
            }
            _ => panic!("expected HtmlSelfClosed Img for {input}"),
        }
    }
    // 非 img 标签不收集 width/height（白名单按标签收窄）
    let ns = parse(r#"<abbr width="120">x</abbr>"#);
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => assert_eq!(attrs.width, None),
        _ => panic!("expected Html Abbr"),
    }
}

#[test]
fn html_img_align_collected_only_for_whitelisted_values() {
    for (input, want) in [
        (r#"<img src="a.png" align="left">"#, Some(ImageAlign::Left)),
        (
            r#"<img src="a.png" align="CENTER">"#,
            Some(ImageAlign::Center),
        ),
        (
            r#"<img src="a.png" align="centre">"#,
            Some(ImageAlign::Center),
        ),
        (
            r#"<img src="a.png" align=" right ">"#,
            Some(ImageAlign::Right),
        ),
    ] {
        match &parse(input)[0].kind {
            InlineKind::HtmlSelfClosed { attrs, .. } => {
                assert_eq!(attrs.align, want, "{input}");
            }
            _ => panic!("expected HtmlSelfClosed Img for {input}"),
        }
    }
    // 未知值/空值不收集，标签本身仍生效（不破坏白名单）。
    for input in [
        r#"<img src="a.png" align="justify">"#,
        r#"<img src="a.png" align="center; color:red">"#,
        r#"<img src="a.png" align="">"#,
    ] {
        match &parse(input)[0].kind {
            InlineKind::HtmlSelfClosed { attrs, .. } => {
                assert_eq!(attrs.align, None, "{input}")
            }
            _ => panic!("expected HtmlSelfClosed Img for {input}"),
        }
    }
    // 非 img 标签不收集 align。
    match &parse(r#"<span align="center">x</span>"#)[0].kind {
        InlineKind::Html { attrs, .. } => assert_eq!(attrs.align, None),
        _ => panic!("expected Html Span"),
    }
}

#[test]
fn html_abbr_title_collected() {
    let ns = parse(r#"<abbr title="World Wide Web">WWW</abbr>"#);
    assert_eq!(ns.len(), 1);
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Abbr);
            assert_eq!(attrs.title.as_deref(), Some("World Wide Web"));
        }
        _ => panic!("expected Html Abbr"),
    }
}

#[test]
fn html_event_and_style_attrs_ignored() {
    // onclick / style 属性应被忽略；abbr 正常 title 仍被收集
    let input = r#"<abbr onclick="x" style="y" title="T">a</abbr>"#;
    let ns = parse(input);
    eprintln!("ns.len() = {}", ns.len());
    for n in &ns {
        eprintln!("kind = {:?}", n.kind);
    }
    assert_eq!(ns.len(), 1);
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => {
            eprintln!("attrs.title = {:?}", attrs.title);
            assert_eq!(attrs.title.as_deref(), Some("T"));
        }
        _ => panic!(),
    }
}

#[test]
fn html_semantic_tags_whitelisted() {
    // 用户真机截图暴露的常用语义标签：<strong style="color:red">VISUAL</strong>
    let ns = parse(r#"<strong style="color: red">VISUAL</strong>"#);
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Strong);
            assert_eq!(attrs.style.as_deref(), Some("color:red"));
        }
        _ => panic!("expected Html Strong"),
    }
    for (src, want) in [
        ("<b>x</b>", HtmlTag::B),
        ("<em>x</em>", HtmlTag::Em),
        ("<i>x</i>", HtmlTag::I),
        ("<u>x</u>", HtmlTag::U),
        ("<s>x</s>", HtmlTag::S),
        ("<del>x</del>", HtmlTag::Del),
        ("<ins>x</ins>", HtmlTag::Ins),
        ("<q>x</q>", HtmlTag::Q),
        ("<cite>x</cite>", HtmlTag::Cite),
        ("<var>x</var>", HtmlTag::Var),
        ("<samp>x</samp>", HtmlTag::Samp),
        ("<small>x</small>", HtmlTag::Small),
        ("<span>x</span>", HtmlTag::Span),
        ("<font color=\"#0013a1\">x</font>", HtmlTag::Font),
    ] {
        let ns = parse(src);
        assert_eq!(ns.len(), 1, "{src} 应解析为单个节点");
        assert!(
            matches!(&ns[0].kind, InlineKind::Html { tag, .. } if *tag == want),
            "{src} 应解析为 {want:?}"
        );
    }
}

/// `<font color>` 属性（旧式 HTML 着色）并入 style 通道；`background` 简写
/// 等价于 `background-color`。两者都是真实语料里唯一的上色写法，
/// 缺失时屏幕上会出现字面标签（font）或白底白字（kbd background）。
#[test]
fn font_color_attr_and_background_shorthand_are_normalized() {
    let ns = parse(r##"<font color="#0013a1">Hostname</font>"##);
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Font);
            assert_eq!(attrs.style.as_deref(), Some("color:#0013a1"));
        }
        _ => panic!("expected Html Font"),
    }
    // 命名色同样归一化成 #rrggbb（下游只认 hex，避免大小写/别名差异）
    let ns = parse(r#"<font color="RED">x</font>"#);
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => assert_eq!(attrs.style.as_deref(), Some("color:#ff0000")),
        _ => panic!("expected Html Font"),
    }
    // 非法颜色丢弃属性，但标签本身仍按白名单渲染（不回落成字面标签）
    let ns = parse(r#"<font color="expression(alert(1))">x</font>"#);
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Font);
            assert_eq!(attrs.style, None);
        }
        _ => panic!("expected Html Font"),
    }
    // `background` 简写：颜色值等价 background-color；非颜色值整条丢弃
    let st = veil_core_style_of(r##"<kbd style="background: #ec675e; color: #ffffff">x</kbd>"##);
    assert_eq!(st.background_color, Some([0xec, 0x67, 0x5e]));
    assert_eq!(st.color, Some([0xff, 0xff, 0xff]));
    let st = veil_core_style_of(r#"<kbd style="background: url(x)">x</kbd>"#);
    assert_eq!(st.background_color, None, "url() 必须整条丢弃");
}

#[test]
fn html_style_legal_values_kept() {
    let cases = [
        ("#f00", "#f00"),
        ("#ff0000", "#ff0000"),
        ("rgb(1,2,3)", "rgb(1,2,3)"),
        ("rgba(1,2,3,0.5)", "rgba(1,2,3,0.5)"),
        ("hsl(120,50%,50%)", "hsl(120,50%,50%)"),
        ("red", "red"),
    ];
    for (v, want) in cases {
        let src = format!(r#"<span style="color:{v}">x</span>"#);
        let ns = parse(&src);
        match &ns[0].kind {
            InlineKind::Html { attrs, .. } => {
                assert_eq!(attrs.style.as_deref(), Some(&*format!("color:{want}")))
            }
            _ => panic!("expected Html Span"),
        }
    }
    let ns = parse(
        r#"<span style="font-weight:bold;font-style:italic;text-decoration:underline line-through;font-size:14px;font-family:'Segoe UI', Arial">x</span>"#,
    );
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => {
            let st = veil_core_style(attrs);
            assert!(st.bold && st.italic && st.underline && st.strike);
            assert_eq!(st.size_px, Some(14.0));
        }
        _ => panic!("expected Html Span"),
    }
}

#[test]
fn html_style_injections_and_unknown_dropped() {
    // 危险片段/未知属性逐条丢弃，合法声明保留，不整段降级为字面量。
    let ns = parse(
        r#"<strong style="color:red;position:fixed;background-image:url(javascript:x);expression(y);z-index:9">V</strong>"#,
    );
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Strong, "标签本身必须保留");
            assert_eq!(attrs.style.as_deref(), Some("color:red"));
            let st = veil_core_style(attrs);
            assert_eq!(st.color, Some([255, 0, 0]));
        }
        _ => panic!("expected Html Strong"),
    }
    // 全部非法 → 无 style 属性
    let ns = parse(r#"<span style="position:fixed;content:'x'">x</span>"#);
    match &ns[0].kind {
        InlineKind::Html { attrs, .. } => assert!(attrs.style.is_none()),
        _ => panic!("expected Html Span"),
    }
}

#[test]
fn html_style_gt_inside_quotes_does_not_truncate() {
    // style 值内含 `>`、分号、引号：标签边界必须按引号状态判定。
    let src = r#"<span style="font-family:'a>b';color:red">X</span>Y"#;
    let ns = parse(src);
    assert_eq!(ns.len(), 1, "应只产出 span 节点（Y 是普通文本）");
    match &ns[0].kind {
        InlineKind::Html { tag, attrs } => {
            assert_eq!(*tag, HtmlTag::Span);
            assert_eq!(ns[0].range.end, src.find("</span>").unwrap() + 7);
            // `>` 出现在引号内不得截断标签；含 `>` 的 font-family 非法被丢弃，
            // 同一条 style 里的合法 color 声明必须保留。
            assert_eq!(
                attrs.style.as_deref(),
                Some("color:red"),
                "style 解析不得被引号内 `>` 截断: {:?}",
                attrs.style
            );
        }
        _ => panic!("expected Html Span"),
    }
}

#[test]
fn html_semantic_tags_nest() {
    let ns = parse("<strong>a<em>b<u>c</u></em></strong>");
    assert_eq!(ns.len(), 1);
    let strong = &ns[0];
    assert!(matches!(&strong.kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Strong));
    let em = strong
        .children
        .iter()
        .find(|c| matches!(&c.kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::Em))
        .expect("strong 内应有 em");
    assert!(em
        .children
        .iter()
        .any(|c| matches!(&c.kind, InlineKind::Html { tag, .. } if *tag == HtmlTag::U)));
}

fn veil_core_style(attrs: &HtmlAttrs) -> super::super::model::HtmlStyle {
    super::super::model::HtmlStyle::parse(attrs.style.as_deref().unwrap_or(""))
}

/// 便捷：解析单个行内节点并取其 style 声明。
fn veil_core_style_of(src: &str) -> super::super::model::HtmlStyle {
    match &parse(src)[0].kind {
        InlineKind::Html { attrs, .. } => veil_core_style(attrs),
        other => panic!("expected Html node, got {other:?}"),
    }
}

#[test]
fn html_autolink_not_affected() {
    // try_html 在 autolink 形态（无空白 + 含 :/@）时应返回 None，交给 try_autolink
    assert_eq!(sexp(&parse("<a+b+c:d>")), "Link[0..9 c=1..8 url=1..8]");
    assert_eq!(sexp(&parse("<a@b.c>")), "Link[0..7 c=1..6 url=1..6]");
}

// ===== 上下标（Typora 简写）：`^上^` / `~下~` =====

/// 上下标节点的标签（非 Html 节点返回 None）。
fn sup_sub_tag(n: &InlineNode) -> Option<HtmlTag> {
    match n.kind {
        InlineKind::Html { tag, .. } => Some(tag),
        _ => None,
    }
}

#[test]
fn superscript_basic() {
    let text = "E = mc^2^";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Sup));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "2");
    assert_eq!((ns[0].range.start, ns[0].range.end), (6, 9));
}

#[test]
fn subscript_basic() {
    let text = "H~2~O";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Sub));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "2");
}

#[test]
fn sup_sub_reject_whitespace_empty_and_unclosed() {
    assert_eq!(sexp(&parse("x^a b^")), ""); // 含空白
    assert_eq!(sexp(&parse("x^2")), ""); // 未闭合
    assert_eq!(sexp(&parse("^^")), ""); // 空内容
    assert_eq!(sexp(&parse("x\\^2^")), ""); // 开标记被转义
    assert_eq!(sexp(&parse("a ~ b ~ c")), ""); // 两侧空白的 `~` 是普通字符
}

#[test]
fn strikethrough_wins_over_subscript() {
    // `~~` 优先归删除线，不会被拆成两个下标
    let ns = parse("~~a~~");
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Strikethrough);
}

#[test]
fn sup_sub_adjacent_splits() {
    // 相邻两个上标：`^^` 的第一个字符闭合前一个，第二个开启后一个
    let text = "^甲^^乙^";
    let ns = parse(text);
    assert_eq!(ns.len(), 2);
    assert!(ns.iter().all(|n| sup_sub_tag(n) == Some(HtmlTag::Sup)));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "甲");
    assert_eq!(&text[ns[1].content.start..ns[1].content.end], "乙");
    // 下标后紧跟删除线：`~~~` 的第一个 `~` 闭合下标，其余开删除线
    let text = "~甲~~~乙~~";
    let ns = parse(text);
    assert_eq!(ns.len(), 2);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Sub));
    assert_eq!(ns[1].kind, InlineKind::Strikethrough);
    assert_eq!(&text[ns[1].content.start..ns[1].content.end], "乙");
}

#[test]
fn sup_sub_children_are_parsed() {
    let ns = parse("^**a**^");
    assert_eq!(ns.len(), 1);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Sup));
    assert_eq!(ns[0].children.len(), 1);
    assert_eq!(ns[0].children[0].kind, InlineKind::Strong);
}

#[test]
fn sup_sub_multibyte_offsets_are_bytes() {
    let text = "中文^甲^";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!((ns[0].range.start, ns[0].range.end), (6, 11));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "甲");
}

// ===== 修订标记：`{++新增++}` / `{--删除--}` =====

#[test]
fn ins_del_basic() {
    let text = "甲{++乙++}丙{--丁--}戊";
    let ns = parse(text);
    assert_eq!(ns.len(), 2);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Ins));
    assert_eq!(sup_sub_tag(&ns[1]), Some(HtmlTag::Del));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "乙");
    assert_eq!(&text[ns[1].content.start..ns[1].content.end], "丁");
}

#[test]
fn ins_del_children_are_parsed() {
    let ns = parse("{++**a**++}");
    assert_eq!(ns.len(), 1);
    assert_eq!(sup_sub_tag(&ns[0]), Some(HtmlTag::Ins));
    assert_eq!(ns[0].children[0].kind, InlineKind::Strong);
}

#[test]
fn ins_del_reject_empty_unclosed_cross_line_and_mismatch() {
    assert_eq!(sexp(&parse("{++++}")), ""); // 空内容
    assert_eq!(sexp(&parse("{++a}")), ""); // 缺 `++}`
    assert_eq!(sexp(&parse("{++a\nb++}")), ""); // 跨行不成节点
    assert_eq!(sexp(&parse("{++a--}")), ""); // 闭标记必须同类
    assert_eq!(sexp(&parse("\\{++a++}")), ""); // 开标记被转义，保持字面
}

#[test]
fn ins_del_adjacent_splits() {
    let text = "{++甲++}{++乙++}";
    let ns = parse(text);
    assert_eq!(ns.len(), 2);
    assert!(ns.iter().all(|n| sup_sub_tag(n) == Some(HtmlTag::Ins)));
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "甲");
    assert_eq!(&text[ns[1].content.start..ns[1].content.end], "乙");
}

/// 结构一致性：`{++x++}` 与手写 `<ins>x</ins>` 的节点标签相同，说明三通道共用
/// 同一条渲染路径（视图下划线、HTML `<ins>`、PDF 下划线样式）。
#[test]
fn ins_del_shares_tag_with_html() {
    assert_eq!(sup_sub_tag(&parse("{++a++}")[0]), Some(HtmlTag::Ins));
    assert_eq!(sup_sub_tag(&parse("<ins>a</ins>")[0]), Some(HtmlTag::Ins));
    assert_eq!(sup_sub_tag(&parse("{--a--}")[0]), Some(HtmlTag::Del));
    assert_eq!(sup_sub_tag(&parse("<del>a</del>")[0]), Some(HtmlTag::Del));
}

// ===== Emoji 短代码：`:smile:` =====

#[test]
fn emoji_shortcode_basic() {
    let text = "甲 :smile: 乙";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Emoji);
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "smile");
    assert_eq!((ns[0].range.start, ns[0].range.end), (4, 11));
}

#[test]
fn emoji_unknown_shortcode_and_time_are_literal() {
    assert_eq!(sexp(&parse(":not_an_emoji:")), "");
    assert_eq!(sexp(&parse("12:30:99")), "");
    assert_eq!(sexp(&parse("::smile::")), "");
}

#[test]
fn emoji_requires_boundary_and_skips_code() {
    // 紧邻 ASCII 字母/数字：不识别（避免切开标识符、端口写法）
    assert_eq!(sexp(&parse("a:smile:b")), "");
    assert_eq!(sexp(&parse("x:80:smile:")), "");
    // 代码段内不替换
    assert_eq!(sexp(&parse("`:smile:`")), "Code[0..9 c=1..8]");
    // 中文可直接相邻
    let text = "甲:smile:乙";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Emoji);
}

#[test]
fn emoji_glyph_lookup_matches_table() {
    assert_eq!(veil_core_emoji_glyph("smile"), Some("😄"));
    assert_eq!(veil_core_emoji_glyph("thumbsup"), Some("👍"));
}

/// 便捷包装：码表查询（与 UI/导出同一入口）。
fn veil_core_emoji_glyph(name: &str) -> Option<&'static str> {
    crate::emoji_glyph(name)
}

// ===== TeX 分隔符别名：`\(…\)` / `\[…\]` =====

#[test]
fn math_alias_paren() {
    let text = "行内 \\(x+y\\) 公式";
    let ns = parse(text);
    assert_eq!(ns.len(), 1);
    assert_eq!(ns[0].kind, InlineKind::Math);
    assert_eq!(&text[ns[0].content.start..ns[0].content.end], "x+y");
}

#[test]
fn math_alias_rejects_empty_unclosed_or_bracket_form() {
    assert_eq!(sexp(&parse("\\(\\)")), "");
    assert_eq!(sexp(&parse("\\(x+y")), ""); // 无闭合，保持字面
                                            // `\[…\]` 是转义方括号，不做公式别名（CommonMark 语义）
    assert_eq!(sexp(&parse("\\[a^2\\]")), "");
}
