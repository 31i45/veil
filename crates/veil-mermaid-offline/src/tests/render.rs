//! 渲染冒烟与主题样式（浅色/深色、流程图、甘特、饼图、mindmap）。

use crate::corpus;
use crate::engine::Session;
use crate::render_blocking;

use super::support::{
    assert_mindmap_root_label_centered_inside, contrast_ratio, contrast_ratio_css,
    contrast_ratio_css_composited, css_property, has_class, last_css_rule,
    mindmap_label_pixel_contrast, normalized_text, validate_mindmap_css_theme,
};
/// 冒烟：完整 mermaid.js 在 QuickJS 内出图，且不依赖 foreignObject（resvg 不支持）。
#[test]
fn renders_flowchart_as_text_svg() {
    let svg = render_blocking("graph TD\n A[开始] --> B{判断}\n B -->|是| C[结束]", false)
        .expect("flowchart render");
    assert!(svg.contains("<svg"), "svg root missing");
    assert!(svg.contains("<text"), "expected <text> labels");
    assert!(
        !svg.to_ascii_lowercase().contains("foreignobject"),
        "htmlLabels must be disabled for resvg"
    );
}

/// 深色主题应产出与浅色不同的样式（缓存/重排依赖该差异）。
#[test]
fn dark_theme_differs() {
    let light = render_blocking("graph TD\n A --> B", false).expect("light");
    let dark = render_blocking("graph TD\n A --> B", true).expect("dark");
    assert_ne!(light, dark);
}

/// Task 8B.2：边标签颜色必须来自最终 SVG 的生效规则，并覆盖真实“是/否”元素。
#[test]
fn dark_flowchart_edge_label_contrast_uses_final_svg_css() {
    let source = "flowchart LR\n  A[开始] --> B{判断}\n  B -->|是| C[完成]\n  B -->|否| A";
    let mut session = Session::new().expect("initialize Mermaid");
    let dark = session.render(source, true).expect("dark flowchart");
    let light = session.render(source, false).expect("light flowchart");
    let doc = roxmltree::Document::parse(&dark).expect("dark flowchart SVG XML");
    let labels: Vec<_> = doc
        .descendants()
        .filter(|node| {
            node.tag_name().name() == "g"
                && has_class(*node, "edgeLabel")
                && !normalized_text(*node).is_empty()
        })
        .collect();
    assert_eq!(labels.len(), 2, "expected visible 是/否 edge labels");
    for label in labels {
        assert!(matches!(normalized_text(label).as_str(), "是" | "否"));
        assert!(
            label
                .descendants()
                .any(|node| node.tag_name().name() == "rect"),
            "edge label background rect missing"
        );
        assert!(
            label
                .descendants()
                .any(|node| node.tag_name().name() == "text"),
            "edge label text missing"
        );
    }

    let text = css_property(last_css_rule(&dark, ".edgeLabel .label text{"), "fill");
    let rect_rule = last_css_rule(&dark, ".edgeLabel rect{");
    let background = css_property(rect_rule, "fill");
    let opacity = css_property(rect_rule, "opacity")
        .parse::<f64>()
        .expect("numeric edge label opacity");
    assert_eq!(text, "#ffffff");
    assert_eq!(background, "#4b5563");
    assert_eq!(opacity, 1.0);
    let ratio = contrast_ratio_css(text, background);
    assert!(
        ratio >= 4.5,
        "dark flowchart edge label contrast {ratio:.2} ({text} on {background})"
    );
    assert!(
        !light.contains("[aria-roledescription=\"flowchart-v2\"] .edgeLabel"),
        "light flowchart must not receive dark edge label overrides"
    );
}

/// 语法错误必须返回可读错误（上层降级为源码块），且引擎仍可继续使用。
#[test]
fn invalid_source_is_recoverable() {
    let err = render_blocking("graph TD\n A -->", false).expect_err("should fail");
    assert!(!err.to_string().is_empty());
    let ok = render_blocking("sequenceDiagram\n A->>B: hi", false).expect("recover");
    assert!(ok.contains("<svg"));
}

/// mindmap 渲染：cytoscape+cose-bilkent 布局，不依赖 canvas 2D。
/// linkedom 提供容器尺寸与 SVG 几何测量，径向初始化沿横向分配主分支。
#[test]
fn mindmap_renders_svg() {
    let svg = render_blocking(
        "mindmap\n  root((中心))\n    子节点一\n      孙节点\n    子节点二",
        false,
    )
    .expect("mindmap should render SVG");
    assert!(svg.contains("<svg"), "svg root missing");
    assert!(svg.contains("<text"), "text labels missing");
    assert!(
        svg.contains("<path") || svg.contains("<rect") || svg.contains("<ellipse"),
        "nodes/edges missing (expected path/rect/ellipse)"
    );
    assert!(
        !svg.to_ascii_lowercase().contains("foreignobject"),
        "htmlLabels must be disabled"
    );
}

/// DOM 测量必须按 path 命令解析 h/v/q，而不是把数字两两分组。
#[test]
fn path_bbox_respects_command_arity() {
    let session = Session::new().expect("initialize Mermaid");
    let bbox: String = session.ctx.with(|ctx| {
            ctx.eval(
                r#"(function() {
                    var path = document.createElementNS('http://www.w3.org/2000/svg', 'path');
                    path.setAttribute('d', 'M-52 9.6 v-19.2 q0,-5 5,-5 h94 q5,0 5,5 v19.2 q0,5 -5,5 h-94 q-5,0 -5,-5 Z');
                    document.documentElement.appendChild(path);
                    var b = path.getBBox();
                    return [b.x, b.y, b.width, b.height].join(',');
                })()"#,
            )
            .expect("measure command-aware path bbox")
        });
    let values: Vec<f64> = bbox
        .split(',')
        .map(str::parse)
        .collect::<Result<_, _>>()
        .expect("numeric bbox");
    let expected = [-52.0, -14.6, 104.0, 29.2];
    assert_eq!(values.len(), expected.len());
    for (actual, expected) in values.into_iter().zip(expected) {
        assert!(
            (actual - expected).abs() < 1e-6,
            "bbox mismatch: {actual} != {expected}"
        );
    }
}

/// sequenceDiagram：参与者框 + 消息箭头。
#[test]
fn renders_sequence_svg() {
    let svg = render_blocking(
            "sequenceDiagram\n    Alice->>+Bob: Hello Bob\n    Bob-->>-Alice: Hi Alice\n    Alice->>Bob: How are you?",
            false,
        )
        .expect("sequence render");
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<text"), "sequence 应有 <text> 标签");
    assert!(
        !svg.to_ascii_lowercase().contains("foreignobject"),
        "htmlLabels 必须关闭"
    );
}

/// gantt 时间线：横向甘特条。
#[test]
fn renders_gantt_svg() {
    let svg = render_blocking(
            "gantt\n    title 项目进度\n    dateFormat  YYYY-MM-DD\n    section 开发\n    设计阶段    :a1, 2025-01-01, 14d\n    编码阶段    :after a1, 20d\n    section 测试\n    单元测试    :2025-01-20, 10d",
            false,
        )
        .expect("gantt render");
    assert!(svg.contains("<svg"));
    assert!(svg.contains("<text"), "gantt 应有 <text> 标签");
    assert!(
        !svg.to_ascii_lowercase().contains("foreignobject"),
        "htmlLabels 必须关闭"
    );
}

/// Task 7.1：gantt 任务/分节文字默认 11px 偏小；通过 `gantt.fontSize` /
/// `sectionFontSize` 显式抬到 14px（Mermaid 公开配置项，不改布局算法）。
#[test]
fn gantt_task_and_section_text_have_min_font_size() {
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "gantt")
        .expect("gantt corpus entry");
    let svg = render_blocking(source, false).expect("gantt render");
    let doc = roxmltree::Document::parse(&svg).expect("gantt SVG XML");
    for class in ["taskText", "sectionTitle"] {
        let nodes: Vec<_> = doc
            .descendants()
            .filter(|node| {
                node.tag_name().name() == "text"
                    && node
                        .attribute("class")
                        .is_some_and(|value| value.split_whitespace().any(|token| token == class))
            })
            .collect();
        assert!(!nodes.is_empty(), "{class} missing in gantt SVG");
        for node in nodes {
            let size = node
                .attribute("font-size")
                .and_then(|value| value.parse::<f64>().ok())
                .unwrap_or_else(|| panic!("{class} missing numeric font-size"));
            assert!(
                size >= 14.0,
                "{class} font-size must be >= 14px, got {size}"
            );
        }
    }
}

/// Task 7.1 / 7.4：深色 gantt 的任务文字与任务条底色达到 WCAG AA。
/// 颜色取自 Mermaid 主题 CSS（`.taskText0` / `.task0`），非人工目检。
#[test]
fn dark_gantt_task_text_has_readable_contrast() {
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "gantt")
        .expect("gantt corpus entry");
    let mut session = Session::new().expect("initialize Mermaid");
    let dark = session.render(source, true).expect("dark gantt render");
    let text = css_property(last_css_rule(&dark, ".taskText0"), "fill");
    let bar = css_property(last_css_rule(&dark, ".task0"), "fill");
    let ratio = contrast_ratio_css(text, bar);
    assert!(
        ratio >= 4.5,
        "dark gantt task text contrast {ratio:.2} ({text} on {bar})"
    );
}

/// Task 8A.3 / 8B.2：dark gantt 的普通任务、标题、分节、网格和轴文字满足对比度要求；
/// 所有颜色均从最终 SVG CSS 提取，tick 还需按其实际 opacity 合成后再计算。
#[test]
fn dark_gantt_bars_grid_and_axis_have_readable_contrast() {
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "gantt")
        .expect("gantt corpus entry");
    let mut session = Session::new().expect("initialize Mermaid");
    let dark = session.render(source, true).expect("dark gantt render");
    let light = session.render(source, false).expect("light gantt render");

    for index in 0..4 {
        let bar_selector = format!(".task{index}");
        let text_selector = format!(".taskText{index}");
        let outside_selector = format!(".taskTextOutside{index}");
        let bar = css_property(last_css_rule(&dark, &bar_selector), "fill");
        let text = css_property(last_css_rule(&dark, &text_selector), "fill");
        let outside = css_property(last_css_rule(&dark, &outside_selector), "fill");
        assert_eq!(bar, "#8b949e");
        assert_eq!(text, "#111418");
        assert_eq!(outside, "#ffffff");

        let text_bar_ratio = contrast_ratio_css(text, bar);
        assert!(
            text_bar_ratio >= 4.5,
            "dark gantt taskText{index} contrast {text_bar_ratio:.2} ({text} on {bar})"
        );
        for page in ["#282828", "#1e1e1e"] {
            let bar_page_ratio = contrast_ratio_css(bar, page);
            assert!(
                bar_page_ratio >= 3.0,
                "dark gantt task{index} contrast {bar_page_ratio:.2} ({bar} on {page})"
            );
            let outside_page_ratio = contrast_ratio_css(outside, page);
            assert!(
                    outside_page_ratio >= 4.5,
                    "dark gantt taskTextOutside{index} contrast {outside_page_ratio:.2} ({outside} on {page})"
                );
        }
    }

    let doc = roxmltree::Document::parse(&dark).expect("dark gantt SVG XML");
    for (selector, class) in [
        (".titleText{", "titleText"),
        (".sectionTitle{", "sectionTitle"),
    ] {
        let color = css_property(last_css_rule(&dark, selector), "fill");
        assert_eq!(color, "#ffffff");
        assert!(
            doc.descendants().any(|node| has_class(node, class)),
            "dark gantt must contain an actual {class} element"
        );
        for page in ["#282828", "#1e1e1e"] {
            let ratio = contrast_ratio_css(color, page);
            assert!(
                ratio >= 4.5,
                "dark gantt {class} contrast {ratio:.2} ({color} on {page})"
            );
        }
    }

    let grid_rule = last_css_rule(&dark, ".grid .tick{");
    let grid = css_property(grid_rule, "stroke");
    let axis = css_property(last_css_rule(&dark, ".grid .tick text{"), "fill");
    assert_eq!(grid, "#8c8c8c");
    assert_eq!(axis, "#ffffff");
    let tick_opacity = css_property(grid_rule, "opacity")
        .parse::<f64>()
        .expect("numeric dark gantt tick opacity");
    let grid_ratio = contrast_ratio_css_composited(grid, "#282828", tick_opacity);
    assert!(
        grid_ratio >= 3.0,
        "dark gantt grid contrast {grid_ratio:.2} ({grid} at opacity {tick_opacity} on #282828)"
    );
    let axis_ratio = contrast_ratio_css_composited(axis, "#282828", tick_opacity);
    assert!(
        axis_ratio >= 4.5,
        "dark gantt axis contrast {axis_ratio:.2} ({axis} at opacity {tick_opacity} on #282828)"
    );
    assert!(
        !light.contains("[aria-roledescription=\"gantt\"]"),
        "light gantt must not receive dark overrides"
    );
}

/// Task 7.1：c4context 的 stereotype 字号由 Mermaid c4 渲染器写死（12px），
/// 没有公开配置项；放大 CSS 会超出按 12px 测量出的固定方框，因此记为
/// **已知降级**，这里只锁定当前值并验证深色底色上的对比度。
#[test]
fn dark_c4_stereotype_contrast_and_fixed_font_size() {
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "c4context")
        .expect("c4context corpus entry");
    let mut session = Session::new().expect("initialize Mermaid");
    let dark = session.render(source, true).expect("dark c4 render");
    let doc = roxmltree::Document::parse(&dark).expect("c4 SVG XML");
    // 已知降级：stereotype 固定 12px；深色主题沿用 c4 自带深蓝底 + 白字。
    for (stereotype, background) in [("<<person>>", "#08427B"), ("<<system>>", "#1168BD")] {
        let node = doc
            .descendants()
            .find(|node| node.tag_name().name() == "text" && normalized_text(*node) == stereotype)
            .unwrap_or_else(|| panic!("c4 stereotype {stereotype} missing"));
        assert_eq!(
            node.attribute("font-size"),
            Some("12"),
            "c4 stereotype 字号由 Mermaid 固定（约 12px）；若上游变更需重新评估"
        );
        let fill = node.attribute("fill").expect("stereotype fill");
        let ratio = contrast_ratio(fill, background);
        assert!(
            ratio >= 4.5,
            "c4 stereotype {stereotype} contrast {ratio:.2} ({fill} on {background})"
        );
    }
}

/// pie 饼图：简单数值列表。
#[test]
fn renders_pie_svg() {
    let svg = render_blocking(
        "pie\n    title 语言分布\n    \"Rust\" : 45\n    \"Go\" : 30\n    \"Python\" : 25",
        false,
    )
    .expect("pie render");
    assert!(svg.contains("<svg"));
    assert!(
        svg.contains("<path") || svg.contains("<ellipse"),
        "pie 应有 path/ellipse 扇区"
    );
    assert!(
        !svg.to_ascii_lowercase().contains("foreignobject"),
        "htmlLabels 必须关闭"
    );
}

/// 正常的环形依赖图不应误触发超时；语法错误仍须可读。
#[test]
fn cyclic_graph_and_invalid_source_remain_recoverable() {
    let result = render_blocking("graph TD\n A-->B\n B-->C\n C-->A", false);
    assert!(result.is_ok(), "正常的环形依赖图也应渲染成功");

    // 真正无法渲染的源码（语法错误或语义错误）应返回错误
    let err = render_blocking("graph TD\n A --> [B\n C -->", false).expect_err("broken");
    assert!(!err.to_string().is_empty(), "错误消息必须可读：{err}");
}
#[test]
fn dark_mindmap_all_label_levels_have_readable_pixels() {
    let mut session = Session::new().expect("initialize Mermaid");
    let (_, source) = corpus::MERMAID_11_12_CORPUS
        .iter()
        .find(|(name, _)| *name == "mindmap")
        .expect("mindmap corpus entry");
    let light = session.render(source, false).expect("light mindmap");
    let dark = session.render(source, true).expect("dark mindmap");
    validate_mindmap_css_theme(&light, &dark);
    let mut failures = Vec::new();
    for (node_index, level) in [(0, "root"), (1, "child"), (2, "grandchild"), (3, "child")] {
        let (ratio, foreground, background) = mindmap_label_pixel_contrast(&dark, node_index);
        println!(
                "dark mindmap node_{node_index} ({level}): contrast={ratio:.2}, mean text RGB={foreground:?}, background RGB={background:?}"
            );
        if ratio < 4.5 {
            failures.push(format!("{level} raster contrast {ratio:.2}"));
        }
    }
    assert!(
        failures.is_empty(),
        "dark mindmap labels must meet WCAG AA: {}",
        failures.join(", ")
    );
}

/// Task 8B.2：完整 Veil 必须在两种主题下居中并留在根圆内；dark 连接线按实际 path 验收。
#[test]
fn mindmap_root_alignment_and_dark_connector_contrast() {
    let source = "mindmap\n  root((Veil))\n    编辑\n      中文排版\n    导出\n      HTML\n      PDF\n    信任\n      本地 Mermaid";
    let mut session = Session::new().expect("initialize Mermaid");
    let light = session.render(source, false).expect("light mindmap");
    let dark = session.render(source, true).expect("dark mindmap");
    assert_mindmap_root_label_centered_inside(&light);
    assert_mindmap_root_label_centered_inside(&dark);

    let doc = roxmltree::Document::parse(&dark).expect("dark mindmap SVG XML");
    assert!(
        doc.descendants()
            .any(|node| { node.tag_name().name() == "path" && has_class(node, "section-edge-0") }),
        "actual section-edge-0 connector missing"
    );
    let stroke = css_property(last_css_rule(&dark, ".section-edge-0{"), "stroke");
    assert_eq!(stroke, "#b8c0cc");
    for page in ["#282828", "#1e1e1e"] {
        let ratio = contrast_ratio_css(stroke, page);
        assert!(
            ratio >= 3.0,
            "dark mindmap connector contrast {ratio:.2} ({stroke} on {page})"
        );
    }
    assert!(
        !light.contains("[aria-roledescription=\"mindmap\"] .section-edge-0"),
        "light mindmap must not receive dark connector overrides"
    );
}
