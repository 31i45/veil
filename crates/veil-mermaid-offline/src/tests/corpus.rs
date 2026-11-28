//! corpus 全图型渲染回归：浅色/深色、栅格化不透明、gitGraph 对比度与证据落盘。

use crate::corpus;
use crate::engine::Session;

use super::support::{
    contrast_ratio_css, css_property, gitgraph_branch_label_pixel_contrast, last_css_rule,
    svg_view_box, validate_corpus_svg, validate_mindmap_css_theme, write_corpus_evidence,
};
/// 内嵌 11.12.0 的全部受支持用户图型：同一 Session 逐类渲染，避免只测常见样本。
/// 设置 VEIL_MERMAID_EVIDENCE_DIR 时同时输出本地 SVG 与浏览器并排材料。
#[test]
fn mermaid_11_12_corpus_renders_and_recovers() {
    let mut session = Session::new().expect("initialize Mermaid 11.12.0");
    let mut failures = Vec::new();
    let mut rendered = Vec::new();

    for &(name, source) in corpus::MERMAID_11_12_CORPUS {
        match session.render(source, false) {
            Ok(svg) => {
                let lower = svg.to_ascii_lowercase();
                if svg.len() < 200 || !lower.contains("<svg") || !lower.contains("</svg>") {
                    failures.push(format!("{name}: empty or incomplete SVG"));
                } else if lower.contains("foreignobject") {
                    failures.push(format!("{name}: foreignObject is not supported by resvg"));
                } else if ![
                    "<path",
                    "<rect",
                    "<circle",
                    "<ellipse",
                    "<polygon",
                    "<polyline",
                    "<line",
                ]
                .iter()
                .any(|tag| lower.contains(tag))
                {
                    failures.push(format!("{name}: no drawable SVG geometry"));
                } else {
                    match validate_corpus_svg(name, &svg) {
                        Ok(check) => {
                            if matches!(name, "timeline" | "treemap") {
                                println!(
                                    "{name}: viewBox={:?}, resvg={}x{}, non-transparent={}",
                                    check.view_box,
                                    check.bitmap_width,
                                    check.bitmap_height,
                                    check.non_transparent_pixels
                                );
                            }
                            rendered.push((name, svg));
                        }
                        Err(error) => failures.push(format!("{name}: {error}")),
                    }
                }
            }
            Err(error) => failures.push(format!("{name}: {error}")),
        }
    }

    // 深色主题：同一 corpus 全部图型逐个渲染，作为 F-011「16 图型深色补齐」证据。
    // 只校验成功、与浅色不同、可栅格化且非全透明；观感（深字压深底/裁切）另做目检。
    let mut dark_rendered = Vec::new();
    for &(name, source) in corpus::MERMAID_11_12_CORPUS {
        match session.render(source, true) {
            Ok(svg) => match validate_corpus_svg(name, &svg) {
                Ok(check) => {
                    let light = rendered
                        .iter()
                        .find(|(n, _)| *n == name)
                        .map(|(_, s)| s)
                        .expect("light svg must precede dark");
                    if light == &svg {
                        failures.push(format!("{name}: dark SVG identical to light"));
                    } else if check.non_transparent_pixels == 0 {
                        failures.push(format!("{name}: dark SVG raster is fully transparent"));
                    } else {
                        dark_rendered.push((name, svg));
                    }
                }
                Err(error) => failures.push(format!("{name} (dark): {error}")),
            },
            Err(error) => failures.push(format!("{name} (dark): {error}")),
        }
    }

    if let Err(error) = session.render("graph TD\n  A -->", false) {
        assert!(
            !error.to_string().is_empty(),
            "syntax error must remain readable"
        );
    } else {
        failures.push("invalid source unexpectedly rendered".into());
    }
    match session.render("sequenceDiagram\n  A->>B: recovered", false) {
        Ok(svg) if svg.contains("<svg") => {}
        Ok(_) => failures.push("recovery returned incomplete SVG".into()),
        Err(error) => failures.push(format!("recovery after syntax error failed: {error}")),
    }

    assert!(
        failures.is_empty(),
        "Mermaid corpus failures ({} / {}):\n{}",
        failures.len(),
        corpus::MERMAID_11_12_CORPUS.len(),
        failures.join("\n")
    );
    assert_eq!(rendered.len(), corpus::MERMAID_11_12_CORPUS.len());
    assert_eq!(
        dark_rendered.len(),
        corpus::MERMAID_11_12_CORPUS.len(),
        "每个 corpus 图型都必须产出可栅格化的深色 SVG"
    );

    let (_, mindmap_source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "mindmap")
        .expect("mindmap corpus entry");
    let dark = session.render(mindmap_source, true).expect("dark mindmap");
    let light = &rendered
        .iter()
        .find(|(name, _)| *name == "mindmap")
        .expect("rendered mindmap")
        .1;
    for svg in [light, &dark] {
        assert!(
            svg.contains("aria-roledescription=\"mindmap\""),
            "mindmap structure marker"
        );
        assert!(svg.contains("<path") || svg.contains("<rect") || svg.contains("<ellipse"));
    }
    assert_ne!(
        *light, dark,
        "mindmap light/dark theme evidence must differ"
    );
    validate_mindmap_css_theme(light, &dark);
    let dark_check =
        validate_corpus_svg("mindmap", &dark).expect("dark mindmap geometry and pixels");
    println!(
        "mindmap: light viewBox={:?}, dark viewBox={:?}, dark resvg={}x{}",
        svg_view_box(&roxmltree::Document::parse(light).expect("light mindmap XML"))
            .expect("light mindmap viewBox"),
        dark_check.view_box,
        dark_check.bitmap_width,
        dark_check.bitmap_height
    );

    let (_, kanban_source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "kanban")
        .expect("kanban corpus entry");
    let dark_kanban = session.render(kanban_source, true).expect("dark kanban");
    let kanban_check =
        validate_corpus_svg("kanban", &dark_kanban).expect("dark kanban geometry and pixels");
    println!(
        "kanban: dark viewBox={:?}, dark resvg={}x{}",
        kanban_check.view_box, kanban_check.bitmap_width, kanban_check.bitmap_height
    );

    if let Some(dir) = std::env::var_os("VEIL_MERMAID_EVIDENCE_DIR") {
        write_corpus_evidence(std::path::Path::new(&dir), &rendered, &dark_rendered);
    }
}

/// F-011：corpus 全部图型深色渲染成功、与浅色不同、可栅格化且非全透明。
/// 对已确认 fill 规则稳定的图型追加深底对比度断言（journey 标题 / pie 图例 /
/// packet 字段标签 / c4 Rel / radar 轴标签）；其余图型靠逐图目检（证据 PNG
/// 已合成到应用深色底）留档。
#[test]
fn dark_corpus_renders_differs_and_rasterizes_opaque() {
    /// 深色主题正文底色（veil-ui `Theme::dark().bg` = GRAY_30）。
    const PAGE: &str = "#1e1e1e";
    let mut session = Session::new().expect("initialize Mermaid 11.12.0");
    let mut checked = 0usize;
    for &(name, source) in corpus::MERMAID_11_12_CORPUS {
        let light = session
            .render(source, false)
            .unwrap_or_else(|e| panic!("{name} light: {e}"));
        let dark = session
            .render(source, true)
            .unwrap_or_else(|e| panic!("{name} dark: {e}"));
        assert_ne!(dark, light, "{name}: 深色 SVG 必须与浅色不同");
        assert!(
            !dark.contains("<foreignObject"),
            "{name}: 深色 SVG 不得包含 resvg 无法栅格化的 foreignObject"
        );
        let check = validate_corpus_svg(name, &dark)
            .unwrap_or_else(|e| panic!("{name} 深色 SVG 校验失败: {e}"));
        assert!(
            check.non_transparent_pixels >= 16,
            "{name}: 深色 SVG 栅格化后近全透明（{} 像素）",
            check.non_transparent_pixels
        );
        match name {
            // Mermaid 的 journey 标题是 fill=""（无效值），resvg 会按黑色绘制；
            // 该图型限定覆盖保证标题在深底上为白色。
            "journey" => {
                let fill = css_property(last_css_rule(&dark, "text[fill=\"\"]"), "fill");
                let ratio = contrast_ratio_css(fill, PAGE);
                assert!(
                    ratio >= 4.5,
                    "journey 标题对比度 {ratio:.2}（{fill} on {PAGE}）"
                );
            }
            // pie 图例文字 fill 由 Mermaid dark 主题固定为浅色。
            "pie" => {
                let fill = css_property(last_css_rule(&dark, ".legend text"), "fill");
                let ratio = contrast_ratio_css(fill, PAGE);
                assert!(
                    ratio >= 4.5,
                    "pie 图例对比度 {ratio:.2}（{fill} on {PAGE}）"
                );
            }
            // packet 字段标签落在实心 packetBlock（fill #333）上。
            "packet" => {
                let fill = css_property(last_css_rule(&dark, ".packetLabel"), "fill");
                let ratio = contrast_ratio_css(fill, "#333333");
                assert!(
                    ratio >= 4.5,
                    "packet 字段标签对比度 {ratio:.2}（{fill} on #333333）"
                );
            }
            // c4 Rel 标签/连线由 Mermaid 固定写死 #444444；深色下按 aria 限定
            // 精确覆盖（本语料中 #444444 只出现在 Rel 元素上）。
            "c4context" => {
                let fill = css_property(last_css_rule(&dark, "text[fill=\"#444444\"]"), "fill");
                let ratio = contrast_ratio_css(fill, PAGE);
                assert!(
                    ratio >= 4.5,
                    "c4 Rel 标签对比度 {ratio:.2}（{fill} on {PAGE}）"
                );
            }
            // radar 轴标签原为 lightgrey（`color` 不影响 fill，实际继承 #ccc），
            // 压在半透明浅色网格上合成约 #585858；改为白字后对比度约 7:1。
            "radar" => {
                let fill = css_property(last_css_rule(&dark, ".radarAxisLabel"), "fill");
                let ratio = contrast_ratio_css(fill, "#585858");
                assert!(
                    ratio >= 4.5,
                    "radar 轴标签对比度 {ratio:.2}（{fill} on 网格合成 #585858）"
                );
            }
            _ => {}
        }
        checked += 1;
    }
    assert_eq!(checked, corpus::MERMAID_11_12_CORPUS.len());
}
/// F-011 收口：gitGraph 分支标签深色对比度。
///
/// 实测原状 `#2c2c2c` 压药丸 `#797d7d` = 3.35:1（低于 AA 4.5）。不重排分支配色，
/// 只按 `aria-roledescription="gitGraph"` 限定给标签文字加黑色描边（`paint-order:stroke`
/// 让描边在字芯之下），再对光栅结果重新采样字芯与药丸底色。
#[test]
fn dark_gitgraph_branch_label_meets_wcag_aa() {
    let mut session = Session::new().expect("initialize Mermaid");
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "gitgraph")
        .expect("gitgraph corpus entry");
    let light = session.render(source, false).expect("light gitgraph");
    let dark = session.render(source, true).expect("dark gitgraph");

    let rule = last_css_rule(
        &dark,
        "[aria-roledescription=\"gitGraph\"] .branchLabel text",
    );
    assert_eq!(css_property(rule, "stroke"), "#000000");
    assert_eq!(css_property(rule, "paint-order"), "stroke");
    assert!(
        !light.contains("aria-roledescription=\"gitGraph\"] .branchLabel"),
        "浅色主题不得套用 gitGraph 描边覆盖"
    );

    let (ratio, foreground, background) = gitgraph_branch_label_pixel_contrast(&dark);
    println!(
            "dark gitGraph branch label: contrast={ratio:.2}, mean text RGB={foreground:?}, pill RGB={background:?}"
        );
    assert!(
            ratio >= 4.5,
            "gitGraph 分支标签对比度 {ratio:.2} 未达 AA 4.5（text {foreground:?} on pill {background:?}）"
        );
}
