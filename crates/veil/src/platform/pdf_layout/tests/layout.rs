use super::*;

/// 页边距夹取与配置/设置 UI 共用同一区间（5–50mm），不再高于 50。
#[test]
fn page_margin_clamps_to_shared_interval() {
    let mm = |g: PageGeom| g.margin_x * 25.4 / 72.0;
    assert!((mm(PageGeom::a4(0.0)) - 5.0).abs() < 0.01);
    assert!((mm(PageGeom::a4(2.5)) - 5.0).abs() < 0.01);
    assert!((mm(PageGeom::a4(60.0)) - 50.0).abs() < 0.01);
    assert!((mm(PageGeom::a4(20.0)) - 20.0).abs() < 0.01);
}

#[test]
fn heading_sizes_are_monotonic() {
    let md = "# 一级\n\n## 二级\n\n### 三级\n\n#### 四级\n\n##### 五级\n\n###### 六级\n\n正文\n";
    let doc = lay(md, false);
    let mut sizes = Vec::new();
    for page in &doc.pages {
        for op in page {
            if let DrawOp::Text(t) = op {
                if ["一级", "二级", "三级", "四级", "五级", "六级"].contains(&t.text.trim())
                {
                    sizes.push(t.size);
                }
            }
        }
    }
    assert_eq!(sizes.len(), 6, "应找到 6 级标题，实际 {sizes:?}");
    for w in sizes.windows(2) {
        assert!(w[0] > w[1], "标题字号应严格递减：{sizes:?}");
    }
    assert!(*sizes.last().unwrap() >= BODY_SIZE);
}

/// 纸面字号/线宽必须从 `veil_ui::type_scale` 取语义值，不另立一套字面量。
#[test]
fn paper_fonts_and_strokes_come_from_type_scale() {
    assert_eq!(BODY_SIZE, veil_ui::type_scale::PAPER_BODY_PX);
    assert_eq!(
        CODE_SIZE,
        veil_ui::type_scale::paper_code_size(),
        "纸面代码字号必须取自 type_scale"
    );
    assert!(
        (CODE_SIZE - 9.625).abs() < 1e-6,
        "纸面代码字号必须约为 9.625pt，实际 {CODE_SIZE}"
    );
    assert!(
        (CODE_SIZE - BODY_SIZE * 0.875).abs() < 1e-6,
        "纸面代码字号必须等于正文 × 0.875，实际 {CODE_SIZE}"
    );
    assert_eq!(
        TABLE_SIZE,
        veil_ui::type_scale::paper_table_size(),
        "纸面表格字号必须取自 type_scale"
    );
    assert!(
        (TABLE_SIZE - 8.8).abs() < 1e-4,
        "纸面表格字号必须约为 8.8pt，实际 {TABLE_SIZE}"
    );
    assert!(
        (TABLE_SIZE - BODY_SIZE * 0.8).abs() < 1e-6,
        "纸面表格字号必须等于正文 × 0.8，实际 {TABLE_SIZE}"
    );
    assert_eq!(
        HAIRLINE_PT,
        veil_ui::type_scale::hairline * 72.0 / 96.0,
        "hairline 只做 96dpi→pt 换算，不得写自由线宽"
    );
    assert_eq!(veil_ui::type_scale::rail, 3.0);
}

#[test]
fn lines_never_overflow_content_width() {
    let long = "超长段落".repeat(160);
    let md = format!("{}\n\n{long}\n", "CJK 与 ascii 混排 longwordwithoutanyspacesxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx".repeat(6));
    let doc = lay(&md, false);
    let geom = PageGeom::a4(20.0);
    let right = geom.margin_x + geom.content_w();
    let m = FakeMetrics;
    for page in &doc.pages {
        for op in page {
            if let DrawOp::Text(t) = op {
                let w = m.text_width(&t.text, t.size);
                assert!(
                    t.x + w <= right + 0.5,
                    "文本越界：x={} w={} right={} text={:?}",
                    t.x,
                    w,
                    right,
                    t.text
                );
            }
        }
    }
}

#[test]
fn outline_pages_match_heading_pages() {
    let mut md = String::from("# 总标题\n\n");
    for i in 0..3 {
        md.push_str(&format!("## 第 {i} 节\n\n"));
        for _ in 0..40 {
            md.push_str("这是填充段落，用来把章节推到后续页面。\n\n");
        }
    }
    let doc = lay(&md, false);
    let s = Session::open(&md);
    eprintln!(
        "DEBUG pages={} blocks={} kinds={:?}",
        doc.pages.len(),
        s.blocks().len(),
        s.blocks()
            .iter()
            .take(6)
            .map(|b| b.1.clone())
            .collect::<Vec<_>>()
    );
    assert!(doc.pages.len() >= 3, "应分多页（实际 {}）", doc.pages.len());
    for item in &doc.outline {
        let page_text = page_text(&doc.pages[item.page_idx]);
        assert!(
            page_text.contains(&item.title),
            "书签《{}》的页码 {} 不含该标题",
            item.title,
            item.page_idx
        );
    }
    assert_eq!(doc.outline.first().unwrap().level, 1);
    assert!(doc.outline.iter().any(|o| o.level == 2));
}

#[test]
fn footer_and_toc_pages() {
    let mut md = String::from("# 第一章\n\n");
    for _ in 0..50 {
        md.push_str("目录测试段落。\n\n");
    }
    md.push_str("## 第二节\n\n更多内容。\n");
    let doc = lay(&md, true);
    assert!(doc.pages.len() >= 2);
    // 首页为目录页
    assert!(page_text(&doc.pages[0]).contains("目录"));
    // 每页都有 n / total 页脚
    let total = doc.pages.len();
    for (i, page) in doc.pages.iter().enumerate() {
        let expected = format!("{} / {total}", i + 1);
        assert!(
            page_text(page).contains(&expected),
            "第 {} 页缺少页脚 {expected}",
            i + 1
        );
    }
    // 目录页码 = 书签实际页 + 1（人类可读页码）
    let first = &doc.outline[0];
    let human = first.page_idx + 1;
    let toc_text = page_text(&doc.pages[0]);
    assert!(
        toc_text.contains("第一章") && toc_text.contains(&human.to_string()),
        "目录页应含标题与页码 {human}：{toc_text}"
    );
}

#[test]
fn block_prefixes_and_rails() {
    let md = "# T\n\n- 项目甲\n- 项目乙\n\n3. 有序项\n\n- [ ] 待办\n- [x] 已完成\n\n> 引用内容\n\n> [!NOTE]\n> 注意事项\n\n```rust\nfn main() {}\n```\n\n| 列A | 列B |\n| --- | --- |\n| 1 | 2 |\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    assert!(text.contains("• "), "无序列表前缀缺失");
    assert!(text.contains("3. "), "有序列表前缀缺失");
    assert!(text.contains("☐ "), "任务列表未完成前缀缺失");
    assert!(text.contains("☑ "), "任务列表已完成前缀缺失");
    assert!(text.contains("Note"), "Admonition 标签缺失");

    let mut rects = 0;
    let mut rails = 0;
    let mut lines = 0;
    let mut code_bg = false;
    for page in &doc.pages {
        for op in page {
            match op {
                DrawOp::Rect { w, color, .. } => {
                    rects += 1;
                    if *w <= 4.0 && *w >= 2.0 {
                        rails += 1;
                    }
                    if *color == COL_CODE_BG {
                        code_bg = true;
                    }
                }
                DrawOp::Line { .. } => lines += 1,
                _ => {}
            }
        }
    }
    assert!(rects > 0);
    assert!(rails >= 1, "引用/Admonition 左侧竖条缺失");
    assert!(code_bg, "代码块浅灰底缺失");
    assert!(lines >= 5, "表格网格线不足：{lines}");
}

#[test]
fn fill_lines_applies_chinese_kinsoku_rules() {
    let st = Style::body();
    let items = |text: &str| -> Vec<LItem> { text.chars().map(|c| LItem::Ch(c, st)).collect() };
    // FakeMetrics：CJK 1em @ 11pt → 一行正好 43 个字。
    let line_w = 43.0 * 11.0;
    let rendered = |lines: Vec<Vec<LItem>>| -> Vec<String> {
        lines
            .iter()
            .map(|line| {
                line.iter()
                    .filter_map(|item| match item {
                        LItem::Ch(c, _) => Some(*c),
                        _ => None,
                    })
                    .collect::<String>()
            })
            .collect()
    };

    // 避头：断点正好落在句号前 → 句号不得出现在下一行行首。
    let text = format!("{}。结尾", "甲".repeat(43));
    let lines = rendered(fill_lines(items(&text), line_w, &FakeMetrics));
    assert!(lines.len() >= 2, "{lines:?}");
    for line in &lines {
        assert!(!line.starts_with('。'), "句号不得出现在行首：{lines:?}");
    }
    assert!(lines[1].starts_with("甲。"), "{lines:?}");

    // 避尾：开括号不得留在行尾。
    let text = format!("{}（后", "乙".repeat(42));
    let lines = rendered(fill_lines(items(&text), line_w, &FakeMetrics));
    assert!(lines.len() >= 2, "{lines:?}");
    for line in &lines {
        assert!(!line.ends_with('（'), "开括号不得留在行尾：{lines:?}");
    }
    assert!(lines[1].starts_with('（'), "{lines:?}");

    // 连续闭符号（`。」`）不得把后一个闭符号孤立到行首。
    let text = format!("{}。」尾", "丙".repeat(43));
    let lines = rendered(fill_lines(items(&text), line_w, &FakeMetrics));
    for line in &lines {
        assert!(
            !line.starts_with(['。', '」']),
            "连续闭符号不得出现在行首：{lines:?}"
        );
    }
}

#[test]
fn degrades_without_media() {
    let md = "文本 ![图片](missing.png) 与 $x^2$\n\n$$\\frac{1}{2}$$\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    assert!(text.contains("图片"), "图片应降级为 alt 文本");
    assert!(text.contains("$x^2$"), "行内公式应降级为源码");
    assert!(text.contains("\\frac"), "块级公式应降级为源码");
}

/// 证据生成（手动）：用真实字体 + 媒体管线把样例渲染为 `target/wave4-sample.pdf`。
/// 运行：`cargo test -p veil generate_wave4_sample_pdf -- --ignored --nocapture`
///
/// 样例 Markdown 是随仓库提交的版本化夹具（`crates/veil/tests/fixtures/wave4-sample.md`），
/// 用 `include_str!` 在编译期内嵌，干净检出下不依赖任何被 `.gitignore` 排除的路径。
#[cfg(windows)]
#[test]
#[ignore = "证据生成：需要真实 CJK 字体，非 CI 门禁"]
fn generate_wave4_sample_pdf() {
    use crate::platform::pdf::{find_cjk_font, render_pages, FontMetrics};
    use crate::platform::pdf_media::PdfMedia;

    let manifest_dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .to_path_buf();
    let md = include_str!("../../../../tests/fixtures/wave4-sample.md");
    // 媒体基准目录同样指向版本化夹具目录（`red.jpg` 随之提交）。
    let fixtures = manifest_dir.join("tests/fixtures");
    let font_path = find_cjk_font().expect("系统 CJK 字体");
    let metrics = FontMetrics::load(std::path::Path::new(font_path), md.chars()).expect("字体度量");
    let session = Session::open(md);
    let mut media = PdfMedia::new(Some(fixtures), Some(crate::math_renderer()));
    let mermaids = std::collections::HashMap::new();
    let doc = layout_document(
        &session,
        &metrics,
        PageGeom::a4(20.0),
        LayoutOpts {
            toc: true,
            page_numbers: true,
        },
        Some(&mut media),
        &mermaids,
    );
    let bytes = render_pages(
        &doc.pages,
        &doc.images,
        &doc.outline,
        &doc.links,
        std::path::Path::new(font_path),
    )
    .expect("渲染 PDF");
    let out = root.join("target/wave4-sample.pdf");
    std::fs::write(&out, &bytes).expect("写样例 PDF");
    eprintln!(
        "sample: pages={} outline={} images={} bytes={}",
        doc.pages.len(),
        doc.outline.len(),
        doc.images.len(),
        bytes.len()
    );
    println!(
        "PROBE name=generate_wave4_sample_pdf metric=pages value={} unit=count",
        doc.pages.len()
    );
    println!(
        "PROBE name=generate_wave4_sample_pdf metric=bytes value={} unit=byte",
        bytes.len()
    );
    println!(
        "PROBE name=generate_wave4_sample_pdf metric=outline value={} unit=count",
        doc.outline.len()
    );
    assert!(doc.pages.len() >= 3, "样例应跨多页");
    assert!(!doc.outline.is_empty(), "样例应有书签");
}

#[test]
fn fenced_code_labels_keep_language_and_omit_unlabelled_blocks() {
    let doc = lay(
        "```rust\nlet rust = 1;\n```\n\n\
             ```rs\nlet alias = 1;\n```\n\n\
             ```not-a-known-language\nlet unknown = 1;\n```\n\n\
             ```\nlet plain = 1;\n```\n",
        false,
    );
    let labels: Vec<&str> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) if (t.size - 8.0).abs() < 0.01 && t.color == COL_MUTED => {
                Some(t.text.as_str())
            }
            _ => None,
        })
        .collect();
    assert_eq!(labels, ["rust", "rs", "not-a-known-language"]);
    let text = all_text(&doc);
    for body in [
        "let rust = 1;",
        "let alias = 1;",
        "let unknown = 1;",
        "let plain = 1;",
    ] {
        assert!(text.contains(body), "代码正文须保留 {body}: {text}");
    }
}

/// DEF-T09-E1-005：代码语言标题与首行代码不跨页（遍历边界位置）。
#[test]
fn code_language_label_never_orphans_from_body() {
    for n in 0..90 {
        let mut md = String::new();
        for i in 0..n {
            md.push_str(&format!("段落 {i} 文本 text text text text\n\n"));
        }
        md.push_str("```rust\nlet a = 1;\nlet b = 2;\n```\n");
        let doc = lay(&md, false);
        let mut label_page = None;
        let mut body_page = None;
        for (pi, page) in doc.pages.iter().enumerate() {
            for op in page {
                if let DrawOp::Text(t) = op {
                    if t.text == "rust" {
                        label_page = Some(pi);
                    }
                    if t.text.contains("let a = 1;") {
                        body_page = Some(pi);
                    }
                }
            }
        }
        assert_eq!(label_page, body_page, "n={n}：代码标题与代码体被分页拆开");
    }
}

// ===== Task 5：代码块跨页策略 =====

/// 每页除页脚外的正文文本条数（页脚形如 `1 / 3`）。
fn content_text_count(page: &[DrawOp]) -> usize {
    page.iter()
        .filter(|op| matches!(op, DrawOp::Text(t) if !t.text.contains(" / ")))
        .count()
}

/// 短代码块（整块高度 ≤ 一页可用高度）在页底放不下时整体移到下一页，
/// 不得被页边界切成两段；并且移动不得产生空页。
#[test]
fn short_fenced_code_block_moves_whole_to_next_page() {
    let body = ["let a = 1;", "let b = 2;", "let c = 3;", "let d = 4;"];
    for n in 0..90 {
        let mut md = String::new();
        for i in 0..n {
            md.push_str(&format!("段落 {i} 文本。\n\n"));
        }
        md.push_str("```rust\n");
        for line in body {
            md.push_str(line);
            md.push('\n');
        }
        md.push_str("```\n");
        let doc = lay(&md, false);

        let mut line_pages = Vec::new();
        for line in body {
            let pages: Vec<usize> = doc
                .pages
                .iter()
                .enumerate()
                .filter(|(_, page)| {
                    page.iter()
                        .any(|op| matches!(op, DrawOp::Text(t) if t.text == line))
                })
                .map(|(i, _)| i)
                .collect();
            assert_eq!(
                pages.len(),
                1,
                "n={n}：代码行 `{line}` 应恰好出现一次，实际 {pages:?}"
            );
            line_pages.push(pages[0]);
        }
        assert!(
            line_pages.windows(2).all(|w| w[0] == w[1]),
            "n={n}：短代码块被页边界拆成多页 {line_pages:?}"
        );
        for (pi, page) in doc.pages.iter().enumerate() {
            assert!(
                content_text_count(page) > 0,
                "n={n}：第 {} 页为空页（仅页脚）",
                pi + 1
            );
        }
    }
}

/// 超长代码块（整块高度 > 一页可用高度）仍允许跨页：文本行顺序完整，
/// 无丢失、无重复，且确实落在至少两页。
#[test]
fn oversized_code_block_splits_across_pages_in_order() {
    let lines: Vec<String> = (0..80).map(|i| format!("line {i:03}")).collect();
    let mut md = String::from("```rust\n");
    for line in &lines {
        md.push_str(line);
        md.push('\n');
    }
    md.push_str("```\n");
    let doc = lay(&md, false);

    let mut found = Vec::new();
    for (pi, page) in doc.pages.iter().enumerate() {
        for op in page {
            if let DrawOp::Text(t) = op {
                if let Some(idx) = lines.iter().position(|l| l == &t.text) {
                    found.push((idx, pi));
                }
            }
        }
    }
    assert_eq!(
        found.len(),
        lines.len(),
        "超长代码块文本行数量不符（丢失或重复）：{} / {}",
        found.len(),
        lines.len()
    );
    assert!(
        found.iter().map(|(idx, _)| *idx).eq(0..lines.len()),
        "超长代码块文本行顺序被打乱：{:?}",
        found.iter().map(|(idx, _)| *idx).collect::<Vec<_>>()
    );
    let code_pages: HashSet<usize> = found.iter().map(|(_, pi)| *pi).collect();
    assert!(
        code_pages.len() >= 2,
        "超长代码块应跨页，实际只占 {code_pages:?}"
    );
    for (pi, page) in doc.pages.iter().enumerate() {
        assert!(
            content_text_count(page) > 0,
            "第 {} 页为空页（仅页脚）",
            pi + 1
        );
    }
}

/// 非代码块内容的分页语义保持不变：页数固定、段落顺序完整，且无空页。
#[test]
fn non_code_blocks_keep_pagination_semantics() {
    let mut md = String::from("# 分页回归\n\n");
    for i in 0..80 {
        md.push_str(&format!("第 {i} 段：用于回归非代码块分页。\n\n"));
    }
    let doc = lay(&md, false);
    assert_eq!(doc.pages.len(), 3, "非代码块内容页数不应漂移");

    let mut order = Vec::new();
    for page in &doc.pages {
        for op in page {
            if let DrawOp::Text(t) = op {
                if let Some(rest) = t.text.strip_prefix("第 ") {
                    if let Some(num) = rest.split(' ').next() {
                        if let Ok(i) = num.parse::<usize>() {
                            order.push(i);
                        }
                    }
                }
            }
        }
    }
    assert!(
        order.iter().copied().eq(0..80),
        "段落数量/顺序应保持不变：{order:?}"
    );
    for (pi, page) in doc.pages.iter().enumerate() {
        assert!(
            content_text_count(page) > 0,
            "第 {} 页为空页（仅页脚）",
            pi + 1
        );
    }
}

/// 单个源码行超长（如压缩后的 JSON/JS）时，换行出的视觉行必须继续按页拆分：
/// 任何文本基线/代码底色都不得落到正文区外（否则 PDF 里该段不可见 = 静默丢失）。
#[test]
fn overlong_single_code_line_paginates_inside_content_area() {
    let line = "x".repeat(9000);
    let md = format!("```\n{line}\n```\n");
    let doc = lay(&md, false);
    let geom = PageGeom::a4(20.0);
    let (top, bottom) = (geom.top(), geom.bottom());
    let mut chars = 0usize;
    for (pi, page) in doc.pages.iter().enumerate() {
        for op in page {
            match op {
                DrawOp::Text(t) if t.text.contains(" / ") => continue, // 页脚
                DrawOp::Text(t) => {
                    chars += t.text.matches('x').count();
                    assert!(
                        t.y <= bottom + 0.01 && t.y - FakeMetrics.ascent(t.size) >= top - 0.01,
                        "第 {} 页文本基线越出正文区：y={}（{top}..{bottom}）",
                        pi + 1,
                        t.y
                    );
                }
                DrawOp::Rect { y, h, .. } => {
                    assert!(
                        *y >= top - 0.6 && y + h <= bottom + 0.6,
                        "第 {} 页代码底色越出正文区：y={y} h={h}",
                        pi + 1
                    );
                }
                _ => {}
            }
        }
    }
    assert_eq!(chars, 9000, "超长单行内容必须逐字保留");
    assert!(doc.pages.len() >= 2, "超长单行应跨页");
}

/// 跨页引用/提示块：装饰必须按页裁剪——每页各画一段本页范围内的竖条
/// （提示块还要有浅底），不得把「整块高度」的装饰画到末页或越出内容区。
#[test]
fn spanning_quote_and_callout_decorations_are_page_clipped() {
    let geom = PageGeom::a4(20.0);
    let (top, bottom) = (geom.margin_y, geom.height - geom.margin_y);
    let rail_w = veil_ui::type_scale::rail;
    for (label, first_line, is_callout) in [
        ("quote", "> 引用第 0 行。", false),
        ("callout", "> [!NOTE]\n> 引用第 0 行。", true),
    ] {
        let mut md = String::new();
        // 先垫一段正文，让引用块从页中开始（覆盖 start_y 非页顶的情形）。
        for i in 0..30 {
            md.push_str(&format!("前言 {i}。\n\n"));
        }
        md.push_str(first_line);
        md.push('\n');
        for i in 1..300 {
            md.push_str(&format!("> 引用第 {i} 行。\n"));
        }
        let doc = lay(&md, false);
        let quote_pages: Vec<usize> = doc
            .pages
            .iter()
            .enumerate()
            .filter(|(_, page)| page_text(page).contains("引用第"))
            .map(|(i, _)| i)
            .collect();
        assert!(
            quote_pages.len() >= 2,
            "{label}：回归前提应跨页，实际 {} 页",
            quote_pages.len()
        );
        for &pi in &quote_pages {
            let page = &doc.pages[pi];
            let mut has_rail = false;
            let mut has_band = false;
            for op in page {
                let DrawOp::Rect { y, w, h, .. } = op else {
                    continue;
                };
                let (y, w, h) = (*y, *w, *h);
                assert!(
                    y >= top - 0.6 && y + h <= bottom + 0.6,
                    "{label}：第 {} 页矩形越出内容区（y={y} h={h}）",
                    pi + 1
                );
                if (w - rail_w).abs() < 0.01 {
                    has_rail = true;
                }
                if w > geom.content_w() {
                    has_band = true;
                }
            }
            assert!(has_rail, "{label}：第 {} 页缺少本页范围内的竖条", pi + 1);
            if is_callout {
                assert!(has_band, "{label}：第 {} 页缺少提示浅底", pi + 1);
            }
        }
    }
}

/// R-C-01：首块是「单块高度略超一页」的高代码块时，旧实现先为块前 5pt
/// 间距触发一次分页，再因整组放不下而整体移到下一页，留下只有页码的空白首页。
/// 修复后：当前页为空时不再整体移页，而是按剩余高度拆分，首页直接承载内容。
#[test]
fn near_full_page_first_code_block_does_not_leave_blank_first_page() {
    let geom = PageGeom::a4(20.0);
    let (top, bottom) = (geom.top(), geom.bottom());
    for (n, lang) in [
        (4100usize, None),
        (4224, None),
        (4225, None),
        (5000, None),
        (9000, None),
        // 带语言标题：标题行本身也会占用块前空间，不能让它独自留在上一页。
        (3900, Some("rust")),
        (4224, Some("rust")),
    ] {
        let fence = lang.map_or(String::new(), |l| l.to_string());
        let md = format!("```{fence}\n{}\n```\n", "x".repeat(n));
        let doc = lay(&md, false);
        assert!(!doc.pages.is_empty());
        for (pi, page) in doc.pages.iter().enumerate() {
            let body_chars: usize = page
                .iter()
                .filter_map(|op| match op {
                    DrawOp::Text(t) if !t.text.contains(" / ") => Some(t.text.matches('x').count()),
                    _ => None,
                })
                .sum();
            assert!(
                body_chars > 0,
                "n={n} lang={lang:?}：第 {} 页没有代码正文（空白页或只有标题的孤页）",
                pi + 1
            );
            for op in page {
                match op {
                    DrawOp::Text(t) if t.text.contains(" / ") => {}
                    DrawOp::Text(t) => assert!(
                        t.y <= bottom + 0.01 && t.y - FakeMetrics.ascent(t.size) >= top - 0.01,
                        "n={n}：第 {} 页文本越出正文区：y={}（{top}..{bottom}）",
                        pi + 1,
                        t.y
                    ),
                    DrawOp::Rect { y, h, .. } => assert!(
                        *y >= top - 0.6 && y + h <= bottom + 0.6,
                        "n={n}：第 {} 页代码底色越出正文区：y={y} h={h}",
                        pi + 1
                    ),
                    _ => {}
                }
            }
        }
        let kept: usize = doc
            .pages
            .iter()
            .flat_map(|p| p.iter())
            .filter_map(|op| match op {
                DrawOp::Text(t) if !t.text.contains(" / ") => Some(t.text.matches('x').count()),
                _ => None,
            })
            .sum();
        assert_eq!(kept, n, "n={n}：内容必须逐字保留");
    }
}
