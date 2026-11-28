//! 旧版（浏览器失败）SVG 的结构/几何回归校验与 viewBox 诊断。

use crate::corpus;
use crate::engine::Session;

use super::support::{
    contrast_ratio, css_property, has_class, last_css_rule, normalized_text, rasterize_svg,
    svg_view_box, validate_corpus_svg, validate_key_geometry, validate_mindmap_geometry,
    validate_treemap_bitmap,
};
#[test]
fn legacy_percent_sized_standalone_svgs_are_rejected() {
    let legacy = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="-5 -45 29.48046875 90" width="100%"><rect width="20" height="80" fill="white"/></svg>"#;
    for name in ["flowchart", "class", "state", "er", "requirement", "block"] {
        let error = validate_corpus_svg(name, legacy)
            .expect_err("percentage-sized legacy standalone SVG must fail");
        assert!(
            error.contains("numeric") || error.contains("missing numeric"),
            "{name}: unexpected error: {error}"
        );
    }

    let fixed = legacy.replace("width=\"100%\"", "width=\"29.48046875\" height=\"90\"");
    validate_corpus_svg("flowchart", &fixed)
        .expect("numeric standalone dimensions must rasterize normally");
    let lowercase = fixed.replace("viewBox", "viewbox");
    assert!(validate_corpus_svg("packet", &lowercase)
        .expect_err("browser-inert lowercase viewbox must fail")
        .contains("case-sensitive viewBox"));
}

/// 旧 ER/requirement 标签与 block 箭头即使 XML/resvg 可解析，也必须被结构几何拒绝。
#[test]
fn legacy_relationship_labels_and_block_tangent_are_rejected() {
    let er = r#"<svg viewBox="0 0 100 100"><style>.relationshipLabelBox{fill:white}</style>
            <g class="edgeLabel"><rect class="background" width="40" height="20"/><text x="5" y="15">places</text></g>
            <g class="edgeLabel"><rect class="background" y="30" width="40" height="20"/><text x="5" y="45">contains</text></g></svg>"#;
    let er_doc = roxmltree::Document::parse(er).expect("legacy ER XML");
    assert!(
        validate_key_geometry("er", &er_doc, [0.0, 0.0, 100.0, 100.0])
            .expect_err("untyped ER label boxes must fail")
            .contains("relationshipLabelBox")
    );

    let requirement = r#"<svg viewBox="0 0 120 40"><style>.reqLabelBox{fill:white}</style>
            <g class="edgeLabel"><rect class="background" width="110" height="30"/>
            <text x="5" y="20">&amp;lt;&amp;lt;satisfies&amp;gt;&amp;gt;</text></g></svg>"#;
    let requirement_doc = roxmltree::Document::parse(requirement).expect("legacy requirement XML");
    assert!(
        validate_key_geometry("requirement", &requirement_doc, [0.0, 0.0, 120.0, 40.0])
            .expect_err("untyped requirement label box must fail")
            .contains("reqLabelBox")
    );
    let encoded_only =
        requirement.replace("class=\"background\"", "class=\"background reqLabelBox\"");
    let encoded_doc = roxmltree::Document::parse(&encoded_only).expect("encoded requirement XML");
    assert!(
        validate_key_geometry("requirement", &encoded_doc, [0.0, 0.0, 120.0, 40.0])
            .expect_err("double-encoded requirement relation must fail")
            .contains("decoded <<stereotype>>")
    );

    let block = r#"<svg viewBox="-5 -45 29.48046875 90">
            <path marker-end="url(#arrow)" d="M9.74,-4L9.74,-3.333C9.74,-2.667,9.74,-1.333,9.74,-0.667C9.74,0,9.74,0,9.74,0L9.74,0"/></svg>"#;
    let block_doc = roxmltree::Document::parse(block).expect("legacy block XML");
    assert!(
        validate_key_geometry("block", &block_doc, [-5.0, -45.0, 29.48046875, 90.0])
            .expect_err("zero-length terminal cubic must fail")
            .contains("marker tangent")
    );
}

/// 关系解码不能只为 satisfies 写特例；同一通用路径覆盖其他合法 stereotype。
#[test]
fn requirement_relation_stereotypes_render_once_decoded() {
    let (_, template) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "requirement")
        .expect("requirement corpus entry");
    let mut session = Session::new().expect("initialize Mermaid");
    for relation in ["satisfies", "verifies", "refines"] {
        let source = template.replacen("satisfies", relation, 1);
        let svg = session
            .render(&source, false)
            .unwrap_or_else(|error| panic!("{relation} render failed: {error}"));
        validate_corpus_svg("requirement", &svg)
            .unwrap_or_else(|error| panic!("{relation} validation failed: {error}"));
        let doc = roxmltree::Document::parse(&svg).expect("requirement XML");
        let label = doc
            .descendants()
            .find(|node| node.tag_name().name() == "g" && has_class(*node, "edgeLabel"))
            .and_then(|label| {
                label
                    .descendants()
                    .find(|node| node.tag_name().name() == "text")
            })
            .map(normalized_text)
            .expect("requirement relation text");
        assert_eq!(label, format!("<<{relation}>>"));
        assert!(!svg.contains("&amp;lt;"));
        assert!(!svg.contains("&amp;gt;"));
    }
}

/// 浏览器验收发现的两份旧 viewBox 必须同时被比例和关键几何检查拒绝。
#[test]
fn legacy_degenerate_viewboxes_are_rejected() {
    let timeline = r#"<svg viewBox="-50 -62.8 63150.9296875 119.2">
            <text font-size="4ex" x="31350.40234375" y="20">History</text>
            <g class="lineWrapper"><line x1="150" y1="168" x2="63450.8046875" y2="168"/></g>
            <line x1="295" y1="118" x2="295" y2="366"/>
            <line x1="495" y1="118" x2="495" y2="366"/>
        </svg>"#;
    let timeline_doc = roxmltree::Document::parse(timeline).expect("legacy timeline XML");
    let timeline_box = [-50.0, -62.8, 63150.9296875, 119.2];
    assert!(
        validate_key_geometry("timeline", &timeline_doc, timeline_box)
            .expect_err("old timeline geometry must fail")
            .contains("outside viewBox")
    );
    assert!(validate_corpus_svg("timeline", timeline)
        .expect_err("old timeline aspect must fail")
        .contains("aspect ratio"));

    let treemap = r#"<svg viewBox="-8 -20.8 10101.3046875 35.2">
            <g transform="translate(10,35)"><rect class="treemapLeaf" width="584" height="355"/></g>
            <g transform="translate(604,35)"><rect class="treemapLeaf" width="386" height="355"/></g>
        </svg>"#;
    let treemap_doc = roxmltree::Document::parse(treemap).expect("legacy treemap XML");
    let treemap_box = [-8.0, -20.8, 10101.3046875, 35.2];
    assert!(validate_key_geometry("treemap", &treemap_doc, treemap_box)
        .expect_err("old treemap geometry must fail")
        .contains("outside viewBox"));
    assert!(validate_corpus_svg("treemap", treemap)
        .expect_err("old treemap aspect must fail")
        .contains("aspect ratio"));
}

/// 浏览器失败的透明 treemap 使用健康 viewBox：结构样式与局部位图都必须独立拒绝它。
#[test]
fn legacy_transparent_treemap_is_rejected() {
    let treemap = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="2 -3.4 996 401.4" width="996" height="401.4">
            <g transform="translate(10,35)"><rect class="treemapLeaf" width="584" height="355" fill="transparent" stroke="transparent" fill-opacity="0.3"/></g>
            <g transform="translate(604,35)"><rect class="treemapLeaf" width="386" height="355" fill="transparent" stroke="transparent" fill-opacity="0.3"/></g>
            <text class="treemapLabel" x="292" y="177.5" style="text-anchor:middle;dominant-baseline:middle;font-size:38px;fill:#ffffff">Phones</text>
            <text class="treemapValue" x="292" y="198.5" style="text-anchor:middle;dominant-baseline:hanging;font-size:23px;fill:#ffffff">30</text>
            <text class="treemapLabel" x="797" y="177.5" style="text-anchor:middle;dominant-baseline:middle;font-size:38px;fill:black">Laptops</text>
            <text class="treemapValue" x="797" y="198.5" style="text-anchor:middle;dominant-baseline:hanging;font-size:23px;fill:black">20</text>
        </svg>"##;
    let doc = roxmltree::Document::parse(treemap).expect("legacy treemap XML");
    let view_box = [2.0, -3.4, 996.0, 401.4];
    assert!(validate_key_geometry("treemap", &doc, view_box)
        .expect_err("transparent fill must fail")
        .contains("non-transparent"));
    let (raster, raster_view_box) = rasterize_svg(treemap).expect("rasterize legacy treemap");
    assert!(validate_treemap_bitmap(&doc, raster_view_box, &raster)
        .expect_err("text pixels must not hide a transparent leaf")
        .contains("background pixel coverage"));
    assert!(validate_corpus_svg("treemap", treemap)
        .expect_err("complete validation must reject the browser failure")
        .contains("non-transparent"));
}

/// 旧纵向单列即使所有节点都在 viewBox 内，也必须被横向分支几何拒绝。
#[test]
fn legacy_vertical_mindmap_is_rejected() {
    let mindmap = r#"<svg viewBox="-10 -32.4 153.98722442421308 376.30584746813884">
            <g id="node_0" class="node mindmap-node section-root" transform="translate(80,93)"/>
            <g id="node_1" class="node mindmap-node section-0" transform="translate(80,180)"/>
            <g id="node_2" class="node mindmap-node section-0" transform="translate(75,260)"/>
            <g id="node_3" class="node mindmap-node section-1" transform="translate(85,340)"/>
        </svg>"#;
    let doc = roxmltree::Document::parse(mindmap).expect("legacy mindmap XML");
    let view_box = [-10.0, -32.4, 153.98722442421308, 376.30584746813884];
    assert!(validate_mindmap_geometry(&doc, view_box)
        .expect_err("vertical mindmap must fail")
        .contains("horizontal"));
}

/// 浅色 kanban 的 section-2 默认是白字 + 浅紫底（对比度不足 2:1），必须覆盖为深色标签；
/// 深色主题不套用该覆盖（其分段底色较暗，保留 Mermaid 的浅色标签）。
#[test]
fn kanban_light_section_labels_have_readable_contrast() {
    let mut session = Session::new().expect("initialize Mermaid");
    let source = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "kanban")
        .expect("kanban corpus")
        .1;
    let light = session.render(source, false).expect("light kanban");
    let rule = last_css_rule(&light, ".sections .cluster-label text");
    assert_eq!(css_property(rule, "fill"), "#333333");
    // section-2 底色为 hsl(270,100%,86.27%)，约合 #dcb8ff。
    assert!(
        contrast_ratio("#333333", "#dcb8ff") >= 4.5,
        "kanban 浅色列标题必须达到 WCAG AA"
    );

    let dark = session.render(source, true).expect("dark kanban");
    assert!(
        !dark.contains(".sections .cluster-label"),
        "深色主题不得套用浅色文字覆盖"
    );
}
#[test]
fn mindmap_viewbox_debug() {
    let mut session = Session::new().expect("initialize Mermaid");
    let svg = session
        .render(
            "mindmap\n  root((中心))\n    子节点一\n      孙节点\n    子节点二",
            false,
        )
        .expect("should render");
    let doc = roxmltree::Document::parse(&svg).expect("mindmap SVG 可解析");
    let view_box = svg_view_box(&doc).expect("mindmap viewBox 必须可解析且尺寸合理");
    println!(
        "PROBE name=mindmap_viewbox_debug metric=viewbox_width value={:.1} unit=px",
        view_box[2]
    );
    println!(
        "PROBE name=mindmap_viewbox_debug metric=viewbox_height value={:.1} unit=px",
        view_box[3]
    );
    if let Some(start) = svg.find("viewBox=") {
        let end = svg[start..].find('>').unwrap_or(svg.len() - start) + start;
        println!("{}", &svg[start..end]);
    }
    if std::env::var_os("VEIL_MINDMAP_DUMP").is_some() {
        let path = std::env::temp_dir().join(format!("veil-mindmap-{}.svg", std::process::id()));
        std::fs::write(&path, &svg).expect("write diagnostic SVG");
        println!("SVG: {} ({} bytes)", path.display(), svg.len());
    }
}

/// 浅色 journey 的任务标签默认同样是白字 + 浅紫底（对比度接近 1:1），
/// 必须与 kanban 一样落到 section 级深色文字覆盖。
#[test]
fn journey_light_task_labels_have_readable_contrast() {
    let mut session = Session::new().expect("initialize Mermaid");
    let source = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "journey")
        .expect("journey corpus")
        .1;
    let light = session.render(source, false).expect("light journey");
    // journey 的任务文字是 `text.task`，段落条文字是 `text.journey-section`，
    // 都带 `fill="#fff"` 表现属性，必须用元素+类选择器覆盖。
    let rule = last_css_rule(&light, "text.task");
    assert_eq!(css_property(rule, "fill"), "#333333");
    let section_rule = last_css_rule(&light, "text.journey-section");
    assert_eq!(css_property(section_rule, "fill"), "#333333");
    assert!(
        contrast_ratio("#333333", "#dcb8ff") >= 4.5,
        "journey 浅色任务标签必须达到 WCAG AA"
    );
}
