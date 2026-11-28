use super::*;

#[test]
fn quoted_table_lays_out_as_nested_grid() {
    let md = "> | 列A | 列B |\n> | --- | ---: |\n> | 1 | 2 |\n";
    let doc = lay(md, false);
    let text = all_text(&doc);
    assert!(text.contains("列A") && text.contains("列B"), "{text}");
    assert!(!text.contains("|"), "分隔行/管道符不得进入 PDF：{text}");

    let margin_x = PageGeom::a4(20.0).margin_x;
    let cell = doc
        .pages
        .iter()
        .flatten()
        .find_map(|op| match op {
            DrawOp::Text(t) if t.text.trim() == "列A" => Some(t),
            _ => None,
        })
        .expect("应绘制表头单元格");
    assert!(
        cell.x > margin_x,
        "引用内表格应右移：x={} margin={margin_x}",
        cell.x
    );
    assert!(
        doc.pages
            .iter()
            .flatten()
            .any(|op| matches!(op, DrawOp::Line { .. })),
        "嵌套表格应绘制网格线"
    );
}

#[test]
fn table_cell_inlines_preserve_bold_italic_code_and_link() {
    // Task 7.2：表格单元格与正文同源消费 inlines，不再退化为纯文本。
    let md =
        "| 列 | 值 |\n| --- | --- |\n| **粗体** | *斜体* `代码` [链接](https://example.com) |\n";
    let doc = lay(md, false);
    let runs: Vec<&TextRun> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) => Some(t),
            _ => None,
        })
        .collect();
    assert!(
        runs.iter().any(|r| r.text.contains("粗体") && r.bold),
        "粗体应保留为 bold TextRun: {:?}",
        runs.iter().map(|r| &r.text).collect::<Vec<_>>()
    );
    assert!(
        runs.iter().any(|r| r.text.contains("斜体") && r.italic),
        "斜体应保留为 italic TextRun"
    );
    assert!(
        runs.iter()
            .any(|r| r.text.contains("代码") && r.highlight == Some(COL_CODE_BG)),
        "行内代码应保留浅灰底色"
    );
    assert!(
        runs.iter().any(|r| r.text.contains("代码") && r.monospace),
        "行内代码应使用真实 monospace 字体资源"
    );
    let link = runs
        .iter()
        .find(|r| r.text.contains("链接"))
        .expect("链接文字应绘制");
    assert!(
        link.underline && link.color == COL_LINK,
        "链接应保留下划线/链接色：underline={} color={:?}",
        link.underline,
        link.color
    );
    assert!(
        doc.links.iter().any(|l| matches!(
            &l.target,
            LinkTarget::Uri(u) if u == "https://example.com"
        )),
        "表格内链接应生成 URI 注释"
    );
}

/// R2：表格断页落在整行边界（表头算第 0 行），续页顶部必须重绘表头。
/// 单行自身高于整页可用高度时才允许行内硬切（R1 例外，另见
/// `table_long_cell_is_not_truncated_and_paginates`）。
#[test]
fn table_paginates_on_row_boundaries_and_repeats_header() {
    let mut md = String::from("| 列A | 列B |\n| --- | --- |\n");
    for i in 0..120 {
        md.push_str(&format!("| r{i:03} | v{i:03} |\n"));
    }
    let doc = lay(&md, false);
    let geom = PageGeom::a4(20.0);
    let line_h = FakeMetrics.line_height(TABLE_SIZE);
    let row_h = line_h + TABLE_PAD * 1.4;
    let header_baseline = geom.top() + TABLE_PAD * 0.7 + FakeMetrics.ascent(TABLE_SIZE);
    assert!(
        doc.pages.len() >= 3,
        "120 行表格应跨多页: {}",
        doc.pages.len()
    );
    for (pi, page) in doc.pages.iter().enumerate() {
        let mut runs: Vec<&TextRun> = page
            .iter()
            .filter_map(|op| match op {
                DrawOp::Text(t) if (t.size - TABLE_SIZE).abs() < 0.01 => Some(t),
                _ => None,
            })
            .collect();
        // 每页页首都必须是表头（首页原表头，续页重绘）。
        let head = runs
            .iter()
            .find(|r| r.text.contains("列A"))
            .unwrap_or_else(|| panic!("第 {pi} 页缺少表头文本"));
        assert!(head.bold, "第 {pi} 页表头应为粗体: {head:?}");
        assert!(
            (head.y - header_baseline).abs() < 0.5,
            "第 {pi} 页表头不在页首: y={} vs {header_baseline}",
            head.y
        );
        // R1：每页所有单元格基线都落在行网格上（没有行被从中间切开）。
        // 同一视觉行有多个单元格：先按 y 去重成「行」再校验。
        runs.sort_by(|a, b| a.y.total_cmp(&b.y));
        let mut row_ys: Vec<f32> = Vec::new();
        for r in &runs {
            if row_ys.last().is_none_or(|&y| (r.y - y).abs() >= 0.5) {
                row_ys.push(r.y);
            }
        }
        for (k, &y) in row_ys.iter().enumerate() {
            let expect = header_baseline + k as f32 * row_h;
            assert!(
                (y - expect).abs() < 0.5,
                "第 {pi} 页第 {k} 个视觉行不在行边界: y={y} vs {expect}"
            );
        }
    }
}

/// R1 例外（登记规则）：单个表格行自身高于一页可用高度时无法整行不拆，
/// 允许在该行内部按视觉行硬切，续页重绘表头；其余行一律只在行边界断页。
#[test]
fn table_long_cell_is_not_truncated_and_paginates() {
    // 旧实现把单元格截断到 6 行并追加 `…`；现在必须完整输出并跨页。
    let body = "乙".repeat(5000);
    let md = format!("| 长文 |\n| --- |\n| {body} |\n");
    let doc = lay(&md, false);
    let text = all_text(&doc);
    assert!(!text.contains('…'), "单元格内容不得静默截断");
    assert_eq!(
        text.matches('乙').count(),
        5000,
        "单元格内容必须逐字完整进入 PDF"
    );
    assert!(doc.pages.len() > 1, "超长表格行必须跨页，而不是被截断");
    // 每一页都要有网格线：拆行后每页重画边框。
    for (i, page) in doc.pages.iter().enumerate() {
        assert!(
            page.iter().any(|op| matches!(op, DrawOp::Line { .. })),
            "第 {i} 页缺少表格网格线"
        );
    }
}

#[test]
fn table_long_row_near_page_bottom_stays_inside_content_area() {
    // 先填到接近页底，再放超长单元格：分页时每个 chunk 都必须整体落在
    // [top, bottom] 内，不能再把首行硬塞进只剩几 pt 的页底（基线越界被裁切）。
    let mut md = String::new();
    for _ in 0..20 {
        md.push_str("填充段落。\n\n");
    }
    md.push_str("| 长文 |\n| --- |\n| ");
    md.push_str(&"乙".repeat(3000));
    md.push_str(" |\n");
    let doc = lay(&md, false);
    let geom = PageGeom::a4(20.0);
    let (top, bottom) = (geom.top(), geom.bottom());
    let mut cells = 0usize;
    let mut chars = 0usize;
    for (pi, page) in doc.pages.iter().enumerate() {
        for op in page {
            if let DrawOp::Text(t) = op {
                if (t.size - TABLE_SIZE).abs() > 0.01 {
                    continue; // 只检查表格单元格，页脚不在正文区
                }
                cells += 1;
                chars += t.text.matches('乙').count();
                assert!(
                    t.y <= bottom + 0.01,
                    "第 {pi} 页表格基线越过正文底：y={} bottom={bottom}",
                    t.y
                );
                assert!(
                    t.y - FakeMetrics.ascent(t.size) >= top - 0.01,
                    "第 {pi} 页表格基线越过正文顶：y={} top={top}",
                    t.y
                );
            }
        }
    }
    assert!(cells > 0, "应绘制表格单元格");
    assert_eq!(chars, 3000, "跨页后单元格内容必须逐字完整");
}
