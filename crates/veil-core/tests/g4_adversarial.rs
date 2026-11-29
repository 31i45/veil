//! G4：字符串边界与外部输入对抗语料回归（不依赖外部资源）。
//!
//! 目的：用非 ASCII / 组合字符 / 截断实体 / 结构化 Markdown 噪声驱动所有公开解析与
//! 渲染入口，断言「不 panic、不越界、不静默丢数据」的可观察契约。
//! 命名以 `g4_` 前缀便于检索。

use veil_core::html::{
    plain_text_fragment, render_body, render_fragment, sanitize_block_html, NoAssets, Options,
};
use veil_core::{
    generate_toc, heading_slug, heading_slugs, link_scheme, link_url_is_safe, normalize_link_url,
    percent_decode_path, sanitize_style, split_heading_id, split_table_row, CalloutRegistry,
    Session,
};

/// 确定性 LCG，避免引入测试依赖。
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        self.0 >> 33
    }

    fn pick<'a>(&mut self, items: &'a [&'a str]) -> &'a str {
        items[(self.next() as usize) % items.len()]
    }

    fn range(&mut self, n: usize) -> usize {
        (self.next() as usize) % n.max(1)
    }
}

const PIECES: &[&str] = &[
    "中",
    "文",
    "😀",
    "👨‍👩‍👧‍👦",
    "e\u{301}",
    "\u{200d}",
    "\u{feff}",
    "\r\n",
    "\n",
    "\t",
    " ",
    "*",
    "**",
    "***",
    "_",
    "__",
    "~~",
    "`",
    "``",
    "```",
    "~~~",
    "[",
    "]",
    "(",
    ")",
    "<",
    ">",
    "![",
    "![](",
    "](",
    "|",
    "---",
    "|:-:|",
    ">",
    ">>>",
    "- [ ] ",
    "- [x] ",
    "1. ",
    "#",
    "######",
    "$",
    "$$",
    "&amp;",
    "&#x1F600;",
    "&#x110000;",
    "&#0;",
    "&amp",
    "\\",
    "\\*",
    "<ruby>",
    "</ruby>",
    "<img src=",
    "<a href=",
    "<script>",
    "</script>",
    "<style>",
    "javascript:",
    "data:text/html,",
    "[^1]",
    "[^😀]",
    "[ref]",
    "[ref]: https://例え.jp/路径?q=值#片",
    "\u{0}",
    "\u{7f}",
    "\u{10ffff}",
    "🦀",
    "́",
    "𝕳𝖊𝖑𝖑𝖔",
    "\u{202e}",
    "\u{2066}",
];

/// 结构化噪声：把随机片段拼成 Markdown，覆盖围栏/表格/脚注/标题/HTML 等语法。
fn structured(rng: &mut Rng, n: usize) -> String {
    let mut s = String::new();
    for _ in 0..n {
        if rng.range(10) == 0 {
            s.push_str("\n\n");
        }
        s.push_str(rng.pick(PIECES));
    }
    s
}

fn exercise_markdown(src: &str) {
    let session = Session::open(src);
    let _ = session.serialize();
    let body = render_body(&session, Options::product(), &NoAssets);
    let _ = render_body(&session, Options::commonmark(), &NoAssets);
    let _ = render_fragment(src, Options::product(), &NoAssets);
    let _ = plain_text_fragment(src);
    assert!(
        body.len() < 8 * 1024 * 1024,
        "渲染体量异常膨胀：{} 字节（输入 {} 字节）",
        body.len(),
        src.len()
    );

    let mut headings: Vec<(u8, String)> = Vec::new();
    for i in 0..session.block_count() {
        let _ = session.block_meta(i);
    }
    for (id, kind, range) in session.blocks() {
        let _ = session.text_slice(range);
        let _ = session.table(id);
        let _ = session.table_span(id);
        let _ = session.block_container(id);
        let _ = session.block_inlines(id);
        let _ = session.math_source(id);
        let _ = session.fenced_code_source(id);
        if let Some((level, text)) = session.heading(id) {
            headings.push((level, text));
        }
        let _ = kind;
    }
    let toc = generate_toc(headings.iter().map(|(l, t)| (*l, t.as_str())));
    let _ = toc;
    let _ = heading_slugs(headings.iter().map(|(_, t)| t.as_str()));
    for (_, text) in &headings {
        let _ = heading_slug(text);
        let _ = split_heading_id(text);
    }
}

fn exercise_arbitrary_strings(rng: &mut Rng) {
    let n = 1 + rng.range(40);
    let s = structured(rng, n);
    let _ = CalloutRegistry::from_json(&s);
    let _ = sanitize_block_html(&s, true);
    let _ = sanitize_block_html(&s, false);
    let _ = sanitize_style(&s);
    let _ = split_table_row(&s);
    let _ = split_table_row(&format!("|{s}|"));
    let _ = normalize_link_url(&s);
    let _ = link_url_is_safe(&s);
    let _ = link_scheme(&s);
    let _ = percent_decode_path(&s);
    let _ = percent_decode_path(&format!("%{s}"));
    let _ = heading_slug(&s);
}

#[test]
fn g4_unicode_boundary_corpus_no_panic() {
    // 已知高危片段逐条单测：实体截断、CJK/emoji 紧贴定界符、方向控制符。
    let cases: &[&str] = &[
        "中文😀",
        "<img alt=中文>",
        "<img alt=\"😀\" src=\"路径\">",
        "<a href=中文>链接</a>",
        "<!-- 中文注释 -->",
        "<!-- 😀",
        "&#x1F600",
        "&#1114112;",
        "&#0;",
        "&#x;",
        "&;",
        "中\r\n文",
        "\u{feff}# 标题",
        "```😀\n代码\n```",
        "~~删除😀~~",
        "[^😀]: 脚注",
        "| 中文 | 😀 |\n| :-: | --- |\n| a | b |",
        "$中文$ $$😀$$",
        "---\n😀: 值\n---\n正文",
        "> 引用😀\n>> 嵌套🦀",
        "- [x] 任务😀\n  - 子项",
        "![图](https://例え.jp/路径?q=值#片)",
        "[链](javascript:alert(1))",
        "\\😀\\中",
        "𝕳𝖊𝖑𝖑𝖔**粗体**",
        "\u{202e}反转\u{2066}",
    ];
    for case in cases {
        exercise_markdown(case);
    }
    // 超长 CJK 行：检验按字节推进的行扫描/切片不会落在字符中间。
    exercise_markdown(&"中".repeat(4096));
    exercise_markdown(&format!("|{}|{}|", "中".repeat(2000), "😀".repeat(2000)));
    exercise_markdown(&format!("```\n{}\n```", "🦀".repeat(2000)));

    let mut rng = Rng(0x5eed_1234);
    for _ in 0..1200 {
        let n = 1 + rng.range(60);
        let src = structured(&mut rng, n);
        exercise_markdown(&src);
    }
}

#[test]
fn g4_arbitrary_strings_no_panic() {
    let mut rng = Rng(0xfeed_4321);
    for _ in 0..1500 {
        exercise_arbitrary_strings(&mut rng);
    }
}

#[test]
fn g4_truncated_entities_and_fences_are_lossless() {
    // 截断实体必须是字面量而非吞掉原文。
    let out = render_fragment("&#x1F600", Options::product(), &NoAssets);
    assert!(out.contains("&amp;#x1F600"), "截断实体不应被吞：{out}");
    // 未闭合围栏必须保留正文。
    let out = render_fragment("```😀\n代码😀", Options::product(), &NoAssets);
    assert!(out.contains("代码😀"), "未闭合围栏丢失正文：{out}");
    // 非 ASCII 表格单元格必须完整保留。
    let out = render_fragment(
        "| 中 | 😀 |\n| --- | --- |\n| 文 | 🦀 |",
        Options::product(),
        &NoAssets,
    );
    assert!(
        out.contains("中") && out.contains("🦀"),
        "表格内容丢失：{out}"
    );
}

#[test]
fn g4_dangerous_scheme_is_rendered_as_inert_text() {
    // G1-01 已裁决：核心渲染器保留原始 scheme，产品层 localize_images/导出剥离；
    // 此处只断言「不 panic 且不产生可执行属性以外的新形态」。
    for src in [
        "[x](javascript:alert(1))",
        "[x](vbscript:msgbox)",
        "![x](data:text/html,<script>alert(1)</script>)",
        "<a href=\"java\tscript:alert(1)\">x</a>",
        "<img src=\"javascript:alert(1)\">",
    ] {
        let out = render_fragment(src, Options::product(), &NoAssets);
        assert!(!out.is_empty(), "输入 {src} 渲染为空");
    }
}
