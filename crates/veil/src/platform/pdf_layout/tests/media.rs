use super::*;

#[test]
fn mermaid_alpha_compositing_handles_transparent_semitransparent_and_opaque_pixels() {
    let rgba = [
        0, 0, 0, 0, // 全透明：白底
        128, 64, 32, 128, // 预乘半透明色
        12, 34, 56, 255, // 不透明：原色不变
    ];
    assert_eq!(
        premultiplied_rgba_to_rgb_on_white(&rgba),
        vec![255, 255, 255, 255, 191, 159, 12, 34, 56]
    );
}

fn lay_mermaid(source: &str, width: u32, height: u32) -> DocLayout {
    let session = Session::open(&format!("```mermaid\n{source}\n```\n"));
    let id = session
        .blocks()
        .into_iter()
        .find_map(|(id, kind, _)| (kind == BlockKind::Mermaid).then_some(id))
        .expect("Mermaid block");
    let mut mermaids = HashMap::new();
    mermaids.insert(
        id,
        veil_ui::MermaidImage {
            data: vec![0; (width * height * 4) as usize],
            width,
            height,
            svg_text: None,
            px_to_pt: 0.75,
        },
    );
    layout_document(
        &session,
        &FakeMetrics,
        PageGeom::a4(20.0),
        LayoutOpts::default(),
        None,
        &mermaids,
    )
}

#[test]
fn mermaid_flowchart_mindmap_and_sequence_keep_aspect_and_readable_height() {
    let geom = PageGeom::a4(20.0);
    let old_inline_cap = 2.0 * FakeMetrics.line_height(BODY_SIZE);
    for (name, source, width, height) in [
        ("flowchart", "flowchart LR\n  A --> B", 800, 400),
        ("mindmap", "mindmap\n  root((主题))\n    分支", 592, 439),
        (
            "sequence",
            "sequenceDiagram\n  A->>B: 请求\n  B-->>A: 响应",
            500,
            300,
        ),
    ] {
        let doc = lay_mermaid(source, width, height);
        let (x, y, w, h) = doc
            .pages
            .iter()
            .flatten()
            .find_map(|op| match op {
                DrawOp::Image { x, y, w, h, .. } => Some((*x, *y, *w, *h)),
                _ => None,
            })
            .unwrap_or_else(|| panic!("{name}: 应绘制 Mermaid 图片"));
        assert!(h > old_inline_cap + 1.0, "{name}: 仍被两行限高压扁: {h}");
        assert!(
            (w / h - width as f32 / height as f32).abs() < 0.001,
            "{name}: 宽高比改变: {w}×{h}"
        );
        assert!(w <= geom.content_w() + 0.01, "{name}: 越过版心宽");
        assert!(x >= geom.margin_x - 0.01, "{name}: 越过左页边距");
        assert!(y >= geom.top() - 0.01, "{name}: 越过上页边距");
        assert!(
            y + h + 8.0 <= geom.bottom() + 0.01,
            "{name}: 图片及块后间距越过下单页边界"
        );
    }
}

#[test]
fn tall_mermaid_diagram_is_limited_only_by_single_page_safe_height() {
    let geom = PageGeom::a4(20.0);
    let doc = lay_mermaid("sequenceDiagram\n  A->>B: 长图", 400, 1400);
    let (y, w, h) = doc
        .pages
        .iter()
        .flatten()
        .find_map(|op| match op {
            DrawOp::Image { y, w, h, .. } => Some((*y, *w, *h)),
            _ => None,
        })
        .expect("应绘制 Mermaid 图片");
    assert!((h - (geom.content_h() - 12.0)).abs() < 0.01, "高度 {h}");
    assert!((w / h - 400.0 / 1400.0).abs() < 0.001, "限高仍须等比");
    assert!(y + h + 8.0 <= geom.bottom() + 0.01, "不得越出单页");
}

/// R4（PDF 侧）：高于一页的显示公式与 Mermaid 同规则——等比压到一页内容高。
#[test]
fn tall_display_math_scales_to_single_page_content_height() {
    struct TallMathMedia;
    impl MediaProvider for TallMathMedia {
        fn image(&mut self, _path: &Path) -> Result<ImageData, MediaError> {
            Err(MediaError::Stub("无图片".into()))
        }
        fn math(&mut self, _tex: &str, _display: bool) -> Result<ImageData, MediaError> {
            Ok(ImageData {
                w: 100,
                h: 2000,
                rgb: vec![255; 100 * 2000 * 3],
                baseline_px: 0.0,
                px_to_pt: 1.0,
            })
        }
    }

    let geom = PageGeom::a4(20.0);
    let doc = lay_media("$$\nx\n$$\n", &mut TallMathMedia);
    let (y, w, h) = doc
        .pages
        .iter()
        .flatten()
        .find_map(|op| match op {
            DrawOp::Image { y, w, h, .. } => Some((*y, *w, *h)),
            _ => None,
        })
        .expect("显示公式应绘制为图片");
    let cap = geom.content_h() - 12.0;
    assert!(h <= cap + 0.01, "公式图高度 {h} 应 ≤ 一页可用高 {cap}");
    assert!((h - cap).abs() < 0.01, "超高公式应压到上限，实际 {h}");
    assert!((w / h - 100.0 / 2000.0).abs() < 0.001, "限高仍须等比");
    assert!(y + h + 8.0 <= geom.bottom() + 0.01, "不得越出单页");
    assert_eq!(doc.pages.len(), 1, "单条超高公式不得跨页");
}

/// 完整版 corpus 逐图走「本地 SVG → 高 DPI 位图 → 原生 PDF」；逐图释放位图以限制峰值内存。
#[cfg(feature = "mermaid-offline")]
#[test]
fn offline_mermaid_corpus_pdf_uses_local_images() {
    use crate::platform::pdf::{find_cjk_font, render_pages};
    use veil_ui::MermaidRenderer;

    let font_path = find_cjk_font().expect("Windows CJK font");
    let mut renderer = crate::platform::mermaid_offline::OfflineMermaid::new();

    for &(name, source) in veil_mermaid_offline::corpus::MERMAID_11_12_CORPUS {
        let markdown = format!("# {name}\n\n```mermaid\n{source}\n```\n");
        let session = Session::open(&markdown);
        let id = session
            .blocks()
            .into_iter()
            .find_map(|(id, kind, _)| (kind == BlockKind::Mermaid).then_some(id))
            .expect("Mermaid block");
        let image = renderer
            .render_blocking(name.into(), source.into(), false)
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        let mut mermaids = HashMap::new();
        mermaids.insert(id, image);

        let doc = layout_document(
            &session,
            &FakeMetrics,
            PageGeom::a4(20.0),
            LayoutOpts::default(),
            None,
            &mermaids,
        );
        assert_eq!(doc.images.len(), 1, "{name}: PDF 必须重新光栅化本地 SVG");
        assert!(!doc.images[0].rgb.is_empty(), "{name}: empty RGB image");
        assert_eq!(
            doc.pages
                .iter()
                .flatten()
                .filter(|op| matches!(op, DrawOp::Image { .. }))
                .count(),
            1,
            "{name}: Mermaid 必须生成图片绘制指令"
        );
        let bytes = render_pages(
            &doc.pages,
            &doc.images,
            &doc.outline,
            &doc.links,
            Path::new(font_path),
        )
        .unwrap_or_else(|error| panic!("{name}: PDF render: {error}"));
        assert!(bytes.starts_with(b"%PDF-"), "{name}: PDF header");
        assert!(bytes.ends_with(b"%%EOF"), "{name}: PDF trailer");
        assert!(
            String::from_utf8_lossy(&bytes).contains("/Subtype /Image"),
            "{name}: PDF image XObject missing"
        );
    }
}

/// 假媒体：返回固定尺寸图片，公式一律降级。
struct FakeImageMedia;

impl MediaProvider for FakeImageMedia {
    fn image(&mut self, _path: &Path) -> Result<ImageData, MediaError> {
        Ok(ImageData {
            w: 240,
            h: 150,
            rgb: vec![0; 240 * 150 * 3],
            baseline_px: 150.0,
            px_to_pt: 1.0,
        })
    }

    fn math(&mut self, _tex: &str, _display: bool) -> Result<ImageData, MediaError> {
        Err(MediaError::Stub("假媒体不支持公式".into()))
    }
}

fn lay_media(md: &str, media: &mut dyn MediaProvider) -> DocLayout {
    let session = Session::open(md);
    let mermaids = std::collections::HashMap::new();
    layout_document(
        &session,
        &FakeMetrics,
        PageGeom::a4(20.0),
        LayoutOpts::default(),
        Some(media),
        &mermaids,
    )
}

/// 假媒体：图片固定尺寸，公式渲染为固定位图（记录调用参数）。
struct FakeMathMedia {
    calls: Vec<(String, bool)>,
}

impl FakeMathMedia {
    fn new() -> Self {
        Self { calls: Vec::new() }
    }
}

impl MediaProvider for FakeMathMedia {
    fn image(&mut self, _path: &Path) -> Result<ImageData, MediaError> {
        Ok(ImageData {
            w: 240,
            h: 150,
            rgb: vec![0; 240 * 150 * 3],
            baseline_px: 150.0,
            px_to_pt: 1.0,
        })
    }

    fn math(&mut self, tex: &str, display: bool) -> Result<ImageData, MediaError> {
        self.calls.push((tex.to_string(), display));
        Ok(ImageData {
            w: 40,
            h: 16,
            rgb: vec![255; 40 * 16 * 3],
            baseline_px: 12.0,
            px_to_pt: 1.0,
        })
    }
}

/// 回归：`math()` 返回 Ok 时，公式必须以位图（版面 `DrawOp::Image` → PDF
/// `/Subtype /Image` 图像 XObject）进入导出，不得被静默丢弃，也不得退化为
/// LaTeX 源码文字。
#[cfg(windows)]
#[test]
fn math_image_becomes_image_xobject_in_pdf() {
    // 正文只含中文：ASCII 公式源码字符只会来自公式，便于在 PDF 中判定文字泄漏。
    let md = "引子 $zq$ 尾声\n\n$$zq_{99}$$\n";
    let mut media = FakeMathMedia::new();
    let doc = lay_media(md, &mut media);

    // —— 版面层 ——
    assert_eq!(
        media.calls,
        vec![("zq".to_string(), false), ("zq_{99}".to_string(), true)],
        "行内与块级公式都应交给 media.math 渲染"
    );
    let images: Vec<&DrawOp> = doc
        .pages
        .iter()
        .flatten()
        .filter(|op| matches!(op, DrawOp::Image { .. }))
        .collect();
    assert_eq!(images.len(), 2, "两个公式都应产出图像指令，不得被静默丢弃");
    for op in &images {
        let DrawOp::Image { w, h, id, .. } = op else {
            unreachable!()
        };
        assert_eq!((*w, *h), (40.0, 16.0), "公式图像应使用 media 返回的尺寸");
        assert_eq!(doc.images[*id].pt_w(), 40.0);
    }
    let text = all_text(&doc);
    assert!(
        !text.contains("zq"),
        "公式不得退化为 LaTeX 源码文字: {text}"
    );

    // —— PDF 层 ——
    let font_path = crate::platform::pdf::find_cjk_font().expect("需要 CJK 字体渲染 PDF");
    let bytes = crate::platform::pdf::render_pages(
        &doc.pages,
        &doc.images,
        &doc.outline,
        &doc.links,
        Path::new(font_path),
    )
    .expect("应产出 PDF");
    let pdf = String::from_utf8_lossy(&bytes);
    assert!(
        pdf.contains("/Subtype /Image"),
        "公式应作为图像 XObject 嵌入"
    );
    assert!(pdf.contains("/Im0 Do"), "内容流应绘制公式位图");
    assert!(
        pdf.matches("/Im1 Do").count() == 1,
        "两个公式位图都应被内容流引用"
    );

    // 用与 render_pages 相同的字符集重建字体，把内容流中的 Tj 十六进制串解码回文字；
    // 公式源码（zq）若被当作文字写出，解码结果里必然出现这些 ASCII 字符。
    let page_chars: Vec<char> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) => Some(t.text.chars()),
            _ => None,
        })
        .flatten()
        .chain(doc.outline.iter().flat_map(|o| o.title.chars()))
        .collect();
    let font = crate::platform::pdf::FontResource::load_and_subset(
        Path::new(font_path),
        page_chars,
        false,
    )
    .expect("字体子集");
    let decode = |hex: &str| -> String {
        let digits: String = hex.chars().filter(char::is_ascii_hexdigit).collect();
        digits
            .as_bytes()
            .chunks_exact(4)
            .filter_map(|c| std::str::from_utf8(c).ok())
            .filter_map(|s| u16::from_str_radix(s, 16).ok())
            .filter_map(|cid| font.cid_to_char.get(cid as usize).copied())
            .collect()
    };
    let mut shown = String::new();
    for piece in pdf.split(" Tj") {
        let tail = piece.rsplit('\n').next().unwrap_or("");
        let is_cid_hex = tail.starts_with('<')
            && tail.ends_with('>')
            && tail
                .chars()
                .all(|c| c.is_ascii_hexdigit() || c == '<' || c == '>');
        if is_cid_hex {
            shown.push_str(&decode(tail));
        }
    }
    assert!(
        shown.contains("引子") && shown.contains("尾声"),
        "PDF 应写出正文文字: {shown}"
    );
    assert!(
        !shown.contains('z') && !shown.contains('q'),
        "公式源码不得作为文字写入 PDF: {shown}"
    );
}

#[test]
fn standalone_images_emit_visible_captions_below_images() {
    let mut media = FakeImageMedia;
    let doc = lay_media(
        "![独立题注](fake.png)\n\n<img src=\"fake.png\" alt=\"HTML 题注\">\n",
        &mut media,
    );
    assert_eq!(
        doc.pages
            .iter()
            .flatten()
            .filter(|op| matches!(op, DrawOp::Image { .. }))
            .count(),
        2,
        "Markdown 与 HTML 独立图片都应绘制"
    );
    for expected in ["独立题注", "HTML 题注"] {
        let caption = doc
            .pages
            .iter()
            .flatten()
            .find_map(|op| match op {
                DrawOp::Text(t) if t.text == expected => Some(t),
                _ => None,
            })
            .unwrap_or_else(|| panic!("独立图片应输出可见题注 {expected}"));
        assert_eq!(caption.size, 9.5);
        assert_eq!(caption.color, COL_MUTED);
    }
    let first_image = doc
        .pages
        .iter()
        .flatten()
        .find_map(|op| match op {
            DrawOp::Image { y, h, .. } => Some((*y, *h)),
            _ => None,
        })
        .expect("应有独立图片");
    let first_caption_y = doc
        .pages
        .iter()
        .flatten()
        .find_map(|op| match op {
            DrawOp::Text(t) if t.text == "独立题注" => Some(t.y),
            _ => None,
        })
        .expect("应有首个题注");
    assert!(
        first_caption_y >= first_image.0 + first_image.1,
        "题注应位于图片下方"
    );
}

#[test]
fn html_img_alignment_shifts_draw_x_within_content_width() {
    let mut media = FakeImageMedia;
    let geom = PageGeom::a4(20.0);
    let image_x = |md: &str, media: &mut FakeImageMedia| {
        let doc = lay_media(md, media);
        doc.pages
            .iter()
            .flatten()
            .find_map(|op| match op {
                DrawOp::Image { x, w, .. } => Some((*x, *w)),
                _ => None,
            })
            .expect("应绘制图片")
    };
    let (x, w) = image_x("<img src=\"fake.png\" align=\"center\">\n", &mut media);
    let expect = geom.margin_x + (geom.content_w() - w) * 0.5;
    assert!((x - expect).abs() < 0.5, "center x={x} expect={expect}");
    let (x, w) = image_x("<img src=\"fake.png\" align=\"right\">\n", &mut media);
    let expect = geom.margin_x + (geom.content_w() - w);
    assert!((x - expect).abs() < 0.5, "right x={x} expect={expect}");
    // 无 align / 行内图片：保持版心左缘续排。
    let (x, _) = image_x("<img src=\"fake.png\">\n", &mut media);
    assert!((x - geom.margin_x).abs() < 0.5, "left x={x}");
    let (x, _) = image_x(
        "前文 <img src=\"fake.png\" align=\"center\"> 后文\n",
        &mut media,
    );
    assert!(x > geom.margin_x, "行内图片不得跳位：x={x}");
    assert!(x < geom.margin_x + w + 30.0, "行内图片应紧随前文：x={x}");
}

#[test]
fn inline_and_empty_alt_images_do_not_emit_captions() {
    let mut media = FakeImageMedia;
    let doc = lay_media(
        "前文 ![行内替代](fake.png) 后文\n\n![](fake.png)\n\n![   ](fake.png)\n",
        &mut media,
    );
    let text = all_text(&doc);
    assert!(text.contains("前文") && text.contains("后文"), "{text}");
    assert!(!text.contains("行内替代"), "行内图片不得派生题注: {text}");
    assert!(
        doc.pages.iter().flatten().all(|op| !matches!(
            op,
            DrawOp::Text(t) if (t.size - 9.5).abs() < 0.01 && t.color == COL_MUTED
        )),
        "行内与空 alt 图片不得产生独立题注样式: {text}"
    );
}

#[test]
fn long_cjk_caption_wraps_within_content_width() {
    let caption = "长中文题注".repeat(30);
    let mut media = FakeImageMedia;
    let doc = lay_media(&format!("![{caption}](fake.png)\n"), &mut media);
    let runs: Vec<&TextRun> = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) if (t.size - 9.5).abs() < 0.01 && t.color == COL_MUTED => Some(t),
            _ => None,
        })
        .collect();
    assert!(runs.len() >= 2, "长 CJK 题注应换成多行: {runs:?}");
    assert_eq!(
        runs.iter().map(|t| t.text.as_str()).collect::<String>(),
        caption
    );
    let geom = PageGeom::a4(20.0);
    for run in runs {
        let width: f32 = run
            .text
            .chars()
            .map(|c| FakeMetrics.width_of(c, run.size))
            .sum();
        assert!(
            width <= geom.content_w() + 0.01,
            "题注行宽 {width} 不得越出版心 {}",
            geom.content_w()
        );
    }
}

#[test]
fn long_caption_does_not_overlap_following_inline_image() {
    let caption = "长中文题注".repeat(30);
    let mut media = FakeImageMedia;
    let doc = lay_media(
        &format!("![{caption}](fake.png)\n\n后文 ![行内](fake.png) 文本\n"),
        &mut media,
    );
    let last_caption_baseline = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) if (t.size - 9.5).abs() < 0.01 && t.color == COL_MUTED => Some(t.y),
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    let inline_image_y = doc
        .pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Image { y, .. } => Some(*y),
            _ => None,
        })
        .next_back()
        .expect("应有后续行内图片");
    assert!(
        inline_image_y >= last_caption_baseline + 2.0,
        "行内图片顶部 {inline_image_y} 不得侵入末行题注基线 {last_caption_baseline} 之上"
    );
}

#[test]
fn missing_standalone_image_uses_placeholder_without_duplicating_caption() {
    let doc = lay(
        "![缺失独立题注](missing.png)\n\n\
             <img src=\"missing.png\" alt=\"缺失 HTML 题注\">\n\n\
             前文 ![行内缺失替代](missing.png) 后文\n",
        false,
    );
    let text = all_text(&doc);
    for caption in ["缺失独立题注", "缺失 HTML 题注"] {
        assert_eq!(text.matches(caption).count(), 1, "{text}");
    }
    assert_eq!(
        text.matches("[图片]").count(),
        2,
        "缺图应使用通用占位: {text}"
    );
    assert_eq!(
        text.matches("行内缺失替代").count(),
        1,
        "行内缺图仍保留 alt: {text}"
    );
}

#[test]
fn standalone_image_is_placed_below_previous_content() {
    let md = "| 列A | 列B |\n| --- | --- |\n| 1 | 2 |\n\n![图片](fake.png)\n\n图片之后的段落。\n";
    let session = Session::open(md);
    let metrics = FakeMetrics;
    let mut media = FakeImageMedia;
    let mermaids = std::collections::HashMap::new();
    let doc = layout_document(
        &session,
        &metrics,
        PageGeom::a4(20.0),
        LayoutOpts::default(),
        Some(&mut media),
        &mermaids,
    );
    let ops: Vec<&DrawOp> = doc.pages.iter().flat_map(|p| p.iter()).collect();
    let img_idx = ops
        .iter()
        .position(|op| matches!(op, DrawOp::Image { .. }))
        .expect("应绘制图片");
    let (img_y, img_h) = match ops[img_idx] {
        DrawOp::Image { y, h, .. } => (*y, *h),
        _ => unreachable!(),
    };
    // B4：独占一行图片限高 6×正文行高（11pt × 1.55 × 6 ≈ 102.3pt），与编辑视图一致。
    let cap = 6.0 * metrics.line_height(BODY_SIZE);
    assert!(
        (img_h - cap).abs() < 0.01,
        "图片高度应为 {cap}pt，实际 {img_h}"
    );

    // 图片顶部不得高于表格底边（表格横线的最大 y）。
    let table_bottom = ops[..img_idx]
        .iter()
        .filter_map(|op| match op {
            DrawOp::Line { y1, y2, .. } => Some(y1.max(*y2)),
            _ => None,
        })
        .fold(f32::MIN, f32::max);
    assert!(
        img_y >= table_bottom,
        "独占图片顶部 {img_y} 不应高于表格底边 {table_bottom}"
    );

    // 后续文本应排在图片底部之下（行高按图片高度前进）。
    let next_text_y = ops[img_idx + 1..]
        .iter()
        .find_map(|op| match op {
            DrawOp::Text(t) => Some(t.y),
            _ => None,
        })
        .expect("图片后应有文本");
    assert!(
        next_text_y >= img_y + img_h,
        "后续文本基线 {next_text_y} 应在图片底部 {} 之下",
        img_y + img_h
    );
}
