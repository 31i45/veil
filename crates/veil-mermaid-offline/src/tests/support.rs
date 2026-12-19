//! 测试支撑：SVG 结构/几何/像素校验、CSS 取色与对比度、证据落盘。

use cosmic_text::FontSystem;

use crate::corpus;
use crate::engine::measure_text;
#[derive(Debug)]
pub(super) struct SvgCheck {
    pub(super) view_box: [f64; 4],
    pub(super) bitmap_width: u32,
    pub(super) bitmap_height: u32,
    pub(super) non_transparent_pixels: usize,
}

pub(super) struct Raster {
    width: u32,
    height: u32,
    pixmap: resvg::tiny_skia::Pixmap,
}

pub(super) fn svg_view_box(doc: &roxmltree::Document<'_>) -> Result<[f64; 4], String> {
    let root = doc.root_element();
    let raw_view_box = root
        .attribute("viewBox")
        .or_else(|| root.attribute("viewbox"))
        .ok_or_else(|| "missing viewBox".to_string())?;
    let values: Vec<f64> = raw_view_box
        .split(|c: char| c.is_whitespace() || c == ',')
        .filter(|part| !part.is_empty())
        .map(str::parse)
        .collect::<Result<_, _>>()
        .map_err(|e| format!("invalid viewBox {raw_view_box}: {e}"))?;
    let view_box: [f64; 4] = values
        .try_into()
        .map_err(|_| format!("viewBox must have four numbers: {raw_view_box}"))?;
    let [_, _, width, height] = view_box;
    if !view_box.iter().all(|v| v.is_finite()) || width < 16.0 || height < 16.0 {
        return Err(format!("unreasonable viewBox dimensions: {view_box:?}"));
    }
    let aspect = (width / height).max(height / width);
    if aspect > 20.0 {
        return Err(format!(
            "degenerate viewBox aspect ratio {aspect:.2}: {view_box:?}"
        ));
    }
    Ok(view_box)
}

pub(super) fn validate_root_dimensions(
    doc: &roxmltree::Document<'_>,
    view_box: [f64; 4],
) -> Result<(), String> {
    let root = doc.root_element();
    if root.attribute("viewBox").is_none() {
        return Err("standalone SVG missing case-sensitive viewBox".into());
    }
    for (attribute, expected) in [("width", view_box[2]), ("height", view_box[3])] {
        let raw = root
            .attribute(attribute)
            .ok_or_else(|| format!("standalone SVG missing numeric {attribute}"))?;
        let actual: f64 = raw
            .parse()
            .map_err(|_| format!("standalone SVG {attribute} must be numeric: {raw:?}"))?;
        if !actual.is_finite() || actual <= 0.0 || (actual - expected).abs() > 0.001 {
            return Err(format!(
                "standalone SVG {attribute}={actual} does not match viewBox size {expected}"
            ));
        }
    }
    Ok(())
}

pub(super) fn rasterize_svg(svg: &str) -> Result<(Raster, [f64; 4]), String> {
    let doc = roxmltree::Document::parse(svg).map_err(|e| format!("XML: {e}"))?;
    let view_box = svg_view_box(&doc)?;
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    pin_generic_families(options.fontdb_mut());
    let tree =
        resvg::usvg::Tree::from_str(svg, &options).map_err(|e| format!("resvg parse: {e}"))?;
    let size = tree.size();
    // 最长边固定为 512：旧的超宽 timeline/treemap 会在这里退化成 1–2 像素高。
    let scale = 512.0 / size.width().max(size.height());
    let width = (size.width() * scale).round().max(1.0) as u32;
    let height = (size.height() * scale).round().max(1.0) as u32;
    if width < 16 || height < 16 {
        return Err(format!(
            "degenerate resvg bitmap {width}x{height} from viewBox {view_box:?}"
        ));
    }
    let mut pixmap = resvg::tiny_skia::Pixmap::new(width, height)
        .ok_or_else(|| format!("pixmap allocation failed: {width}x{height}"))?;
    resvg::render(
        &tree,
        tiny_skia_path::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Ok((
        Raster {
            width,
            height,
            pixmap,
        },
        view_box,
    ))
}

/// 与生产路径（`veil::platform::mermaid::pin_generic_families`）同一口径。
///
/// `fontdb` 的默认 generic 是 Arial / Courier New / Times New Roman；Linux 上通常不存在，
/// usvg 排 `<text>` 时查不到族 → 文字像素恒为 0。Windows 上 Arial 存在，保持默认不改。
fn pin_generic_families(db: &mut resvg::usvg::fontdb::Database) {
    #[cfg(not(windows))]
    {
        fn first<'a>(
            db: &resvg::usvg::fontdb::Database,
            candidates: &'a [&'a str],
        ) -> Option<&'a str> {
            candidates.iter().copied().find(|name| {
                db.faces()
                    .any(|f| f.families.iter().any(|(fam, _)| fam == name))
            })
        }
        if let Some(name) = first(db, &["Noto Sans CJK SC", "Noto Sans", "DejaVu Sans"]) {
            db.set_sans_serif_family(name);
        }
        if let Some(name) = first(
            db,
            &["DejaVu Sans Mono", "Noto Sans Mono", "Liberation Mono"],
        ) {
            db.set_monospace_family(name);
        }
        if let Some(name) = first(
            db,
            &["Noto Serif CJK SC", "DejaVu Serif", "Liberation Serif"],
        ) {
            db.set_serif_family(name);
        }
    }
    #[cfg(windows)]
    {
        let _ = db;
    }
}

/// 不只检查 SVG 标签：视图尺寸、关键几何和真实 resvg 像素都必须有效。
pub(super) fn validate_corpus_svg(name: &str, svg: &str) -> Result<SvgCheck, String> {
    let doc = roxmltree::Document::parse(svg).map_err(|e| format!("XML: {e}"))?;
    let view_box = svg_view_box(&doc)?;
    validate_root_dimensions(&doc, view_box)?;
    validate_key_geometry(name, &doc, view_box)?;

    let (raster, raster_view_box) = rasterize_svg(svg)?;
    if name == "treemap" {
        validate_treemap_bitmap(&doc, raster_view_box, &raster)?;
    }
    let non_transparent_pixels = raster
        .pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .filter(|pixel| pixel[3] != 0)
        .count();
    if non_transparent_pixels < 16 {
        return Err(format!(
            "resvg produced only {non_transparent_pixels} non-transparent pixels"
        ));
    }
    Ok(SvgCheck {
        view_box,
        bitmap_width: raster.width,
        bitmap_height: raster.height,
        non_transparent_pixels,
    })
}

pub(super) fn attr_f64(node: roxmltree::Node<'_, '_>, name: &str) -> f64 {
    node.attribute(name)
        .and_then(|value| value.parse().ok())
        .unwrap_or(0.0)
}

pub(super) fn presentation_property(node: roxmltree::Node<'_, '_>, name: &str) -> Option<String> {
    node.attribute("style")
        .and_then(|style| {
            style.split(';').find_map(|declaration| {
                let (property, value) = declaration.split_once(':')?;
                (property.trim() == name).then(|| value.trim().to_string())
            })
        })
        .or_else(|| node.attribute(name).map(str::to_string))
}

pub(super) fn require_visible_paint(
    node: roxmltree::Node<'_, '_>,
    property: &str,
    subject: &str,
) -> Result<(), String> {
    let paint = presentation_property(node, property)
        .ok_or_else(|| format!("{subject} missing {property}"))?;
    if matches!(
        paint.trim().to_ascii_lowercase().as_str(),
        "none" | "transparent"
    ) {
        return Err(format!("{subject} {property} must be non-transparent"));
    }
    for opacity_name in [format!("{property}-opacity"), "opacity".to_string()] {
        if let Some(opacity) = presentation_property(node, &opacity_name) {
            let opacity: f64 = opacity
                .parse()
                .map_err(|_| format!("invalid {subject} {opacity_name}: {opacity}"))?;
            if !opacity.is_finite() || opacity <= 0.0 {
                return Err(format!("{subject} {opacity_name} must be positive"));
            }
        }
    }
    Ok(())
}

pub(super) fn normalized_text(node: roxmltree::Node<'_, '_>) -> String {
    let raw = node
        .descendants()
        .filter(|descendant| descendant.is_text())
        .filter_map(|descendant| descendant.text())
        .collect::<String>();
    raw.split_whitespace().collect::<Vec<_>>().join(" ")
}

pub(super) fn rect_bounds(node: roxmltree::Node<'_, '_>) -> [f64; 4] {
    let (tx, ty) = translation(node);
    [
        attr_f64(node, "x") + tx,
        attr_f64(node, "y") + ty,
        attr_f64(node, "width"),
        attr_f64(node, "height"),
    ]
}

pub(super) fn translation(node: roxmltree::Node<'_, '_>) -> (f64, f64) {
    node.ancestors()
        .filter_map(|ancestor| ancestor.attribute("transform"))
        .filter_map(|transform| {
            let inner = transform
                .trim()
                .strip_prefix("translate(")?
                .strip_suffix(')')?;
            let values: Vec<f64> = inner
                .split(|c: char| c.is_whitespace() || c == ',')
                .filter(|part| !part.is_empty())
                .map(str::parse)
                .collect::<Result<_, _>>()
                .ok()?;
            Some((
                values.first().copied().unwrap_or(0.0),
                values.get(1).copied().unwrap_or(0.0),
            ))
        })
        .fold((0.0, 0.0), |(x, y), (tx, ty)| (x + tx, y + ty))
}

pub(super) fn contains_point(view_box: [f64; 4], x: f64, y: f64) -> bool {
    let [vx, vy, width, height] = view_box;
    let tolerance = 0.51; // Mermaid 部分 viewBox 会 round 到整数。
    x >= vx - tolerance
        && y >= vy - tolerance
        && x <= vx + width + tolerance
        && y <= vy + height + tolerance
}

pub(super) fn raster_alpha_at(raster: &Raster, view_box: [f64; 4], x: f64, y: f64) -> u8 {
    let px = ((x - view_box[0]) * f64::from(raster.width) / view_box[2]).floor() as i32;
    let py = ((y - view_box[1]) * f64::from(raster.height) / view_box[3]).floor() as i32;
    if px < 0 || py < 0 || px >= raster.width as i32 || py >= raster.height as i32 {
        return 0;
    }
    let index = ((py as u32 * raster.width + px as u32) * 4) as usize;
    raster.pixmap.data()[index + 3]
}

pub(super) fn validate_treemap_bitmap(
    doc: &roxmltree::Document<'_>,
    view_box: [f64; 4],
    raster: &Raster,
) -> Result<(), String> {
    // 在每叶下部、远离中央文字和边缘 stroke 的区域采样。透明叶上即使仍有
    // 文字像素，也不能让分块可见性检查假阳性。
    for (leaf_index, leaf) in doc
        .descendants()
        .filter(|node| {
            node.tag_name().name() == "rect"
                && node
                    .attribute("class")
                    .is_some_and(|class| class.split_whitespace().any(|c| c == "treemapLeaf"))
        })
        .enumerate()
    {
        let [x, y, width, height] = rect_bounds(leaf);
        let mut covered = 0;
        for row in 0..4 {
            for column in 0..10 {
                let sample_x = x + width * (0.15 + 0.70 * column as f64 / 9.0);
                let sample_y = y + height * (0.78 + 0.12 * row as f64 / 3.0);
                covered += usize::from(raster_alpha_at(raster, view_box, sample_x, sample_y) >= 24);
            }
        }
        if covered < 36 {
            return Err(format!(
                "treemap leaf {leaf_index} background pixel coverage failed: {covered}/40"
            ));
        }
    }

    // 每个标签单独检查其基线附近的高不透明度像素，避免只有分块而没有文字。
    for (text, label) in doc
        .descendants()
        .filter(|node| {
            node.tag_name().name() == "text"
                && node.attribute("class").is_some_and(|class| {
                    class
                        .split_whitespace()
                        .any(|c| c == "treemapLabel" || c == "treemapValue")
                })
        })
        .map(|node| (normalized_text(node), node))
    {
        if !matches!(text.as_str(), "Phones" | "30" | "Laptops" | "20") {
            continue;
        }
        let (tx, ty) = translation(label);
        let x = attr_f64(label, "x") + tx;
        let y = attr_f64(label, "y") + ty;
        let font_size = presentation_property(label, "font-size")
            .and_then(|value| value.trim_end_matches("px").parse::<f64>().ok())
            .unwrap_or(16.0);
        let x_radius = (text.chars().count() as f64 * font_size * 0.45).max(font_size);
        let is_value = label
            .attribute("class")
            .is_some_and(|class| class.split_whitespace().any(|c| c == "treemapValue"));
        let (top, bottom) = if is_value {
            (y, y + font_size * 1.2)
        } else {
            (y - font_size * 0.8, y + font_size * 0.45)
        };
        let sx = f64::from(raster.width) / view_box[2];
        let sy = f64::from(raster.height) / view_box[3];
        let left = ((x - x_radius - view_box[0]) * sx)
            .floor()
            .clamp(0.0, f64::from(raster.width)) as u32;
        let right = ((x + x_radius - view_box[0]) * sx)
            .ceil()
            .clamp(0.0, f64::from(raster.width)) as u32;
        let top = ((top - view_box[1]) * sy)
            .floor()
            .clamp(0.0, f64::from(raster.height)) as u32;
        let bottom = ((bottom - view_box[1]) * sy)
            .ceil()
            .clamp(0.0, f64::from(raster.height)) as u32;
        let mut opaque = 0;
        for py in top..bottom {
            for px in left..right {
                let index = ((py * raster.width + px) * 4) as usize;
                opaque += usize::from(raster.pixmap.data()[index + 3] >= 200);
            }
        }
        if opaque < 8 {
            return Err(format!(
                "treemap label {text:?} has only {opaque} opaque resvg pixels"
            ));
        }
    }
    Ok(())
}

pub(super) fn validate_mindmap_geometry(
    doc: &roxmltree::Document<'_>,
    view_box: [f64; 4],
) -> Result<(), String> {
    let mut centers = [None; 4];
    for node in doc.descendants().filter(|node| {
        node.tag_name().name() == "g"
            && node
                .attribute("class")
                .is_some_and(|class| class.split_whitespace().any(|c| c == "mindmap-node"))
    }) {
        let index = node
            .attribute("id")
            .and_then(|id| id.strip_prefix("node_"))
            .and_then(|index| index.parse::<usize>().ok())
            .ok_or_else(|| "mindmap node id missing".to_string())?;
        if index >= centers.len() || centers[index].is_some() {
            return Err(format!("unexpected or duplicate mindmap node_{index}"));
        }
        centers[index] = Some(translation(node));
    }
    let [Some(root), Some(first), Some(grandchild), Some(second)] = centers else {
        return Err("mindmap corpus must contain node_0 through node_3".into());
    };
    for (index, (x, y)) in [root, first, grandchild, second].into_iter().enumerate() {
        if !contains_point(view_box, x, y) {
            return Err(format!("mindmap node_{index} center outside viewBox"));
        }
    }
    let horizontal_span = root.0.max(first.0).max(grandchild.0).max(second.0)
        - root.0.min(first.0).min(grandchild.0).min(second.0);
    if view_box[2] < view_box[3] * 1.5 || horizontal_span < view_box[2] * 0.60 {
        return Err(format!(
                "mindmap horizontal layout required: viewBox={view_box:?}, center span={horizontal_span:.2}"
            ));
    }
    if root.0 - first.0 < 40.0 || second.0 - root.0 < 40.0 {
        return Err(format!(
                "mindmap primary branches must extend to both sides: root={root:?}, first={first:?}, second={second:?}"
            ));
    }
    if first.0 - grandchild.0 < 40.0 {
        return Err(format!(
                "mindmap grandchild must continue the left branch: first={first:?}, grandchild={grandchild:?}"
            ));
    }
    Ok(())
}

pub(super) fn has_class(node: roxmltree::Node<'_, '_>, expected: &str) -> bool {
    node.attribute("class")
        .is_some_and(|class| class.split_whitespace().any(|c| c == expected))
}

pub(super) fn validate_relationship_labels(
    doc: &roxmltree::Document<'_>,
    view_box: [f64; 4],
    box_class: &str,
    expected_count: usize,
    requirement: bool,
) -> Result<(), String> {
    let css = doc
        .descendants()
        .find(|node| node.tag_name().name() == "style")
        .map(normalized_text)
        .unwrap_or_default();
    if !css.contains(&format!(".{box_class}{{fill:")) {
        return Err(format!("diagram theme is missing .{box_class} fill"));
    }

    let labels: Vec<_> = doc
        .descendants()
        .filter(|node| node.tag_name().name() == "g" && has_class(*node, "edgeLabel"))
        .collect();
    if labels.len() != expected_count {
        return Err(format!(
            "expected {expected_count} relationship labels, found {}",
            labels.len()
        ));
    }
    for label in labels {
        let backgrounds: Vec<_> = label
            .descendants()
            .filter(|node| node.tag_name().name() == "rect" && has_class(*node, "background"))
            .collect();
        let [background] = backgrounds.as_slice() else {
            return Err("relationship label must have exactly one background rect".into());
        };
        if !has_class(*background, box_class) {
            return Err(format!("relationship label background missing {box_class}"));
        }
        let bounds = rect_bounds(*background);
        if bounds[2] <= 0.0
            || bounds[3] <= 0.0
            || !contains_point(view_box, bounds[0], bounds[1])
            || !contains_point(view_box, bounds[0] + bounds[2], bounds[1] + bounds[3])
        {
            return Err(format!(
                "relationship label box outside viewBox: {bounds:?}"
            ));
        }

        let text = label
            .descendants()
            .find(|node| node.tag_name().name() == "text")
            .ok_or_else(|| "relationship label text missing".to_string())?;
        let value = normalized_text(text);
        if requirement {
            let valid = value
                .strip_prefix("<<")
                .and_then(|inner| inner.strip_suffix(">>"))
                .is_some_and(|inner| {
                    !inner.is_empty()
                        && inner
                            .chars()
                            .all(|character| character.is_ascii_alphabetic())
                });
            if !valid {
                return Err(format!(
                    "requirement relation must be a decoded <<stereotype>>, found {value:?}"
                ));
            }
        } else if value.is_empty() {
            return Err("ER relationship label is empty".into());
        }
        let (tx, ty) = translation(text);
        let text_x = attr_f64(text, "x") + tx;
        let text_y = attr_f64(text, "y") + ty;
        if !contains_point(bounds, text_x, text_y) {
            return Err(format!(
                "relationship label text {value:?} is outside its background"
            ));
        }
    }
    Ok(())
}

pub(super) fn path_commands(d: &str) -> Result<Vec<(char, Vec<f64>)>, String> {
    let commands: Vec<_> = d
        .match_indices(|character: char| "MmLlHhVvCcSsQqTtAaZz".contains(character))
        .collect();
    let Some((first, _)) = commands.first() else {
        return Err("marker path has no drawing commands".into());
    };
    if !d[..*first].trim().is_empty() {
        return Err("marker path has data before its first command".into());
    }
    let mut parsed = Vec::new();
    for (index, (start, command)) in commands.iter().enumerate() {
        let end = commands.get(index + 1).map_or(d.len(), |(next, _)| *next);
        let numbers = d[start + command.len()..end]
            .split(|character: char| character.is_whitespace() || character == ',')
            .filter(|part| !part.is_empty())
            .map(str::parse)
            .collect::<Result<Vec<f64>, _>>()
            .map_err(|error| format!("invalid marker path number: {error}"))?;
        parsed.push((command.chars().next().expect("SVG command"), numbers));
    }
    Ok(parsed)
}

pub(super) fn absolute_endpoint(command: char, numbers: &[f64]) -> Option<(f64, f64)> {
    let arity = match command {
        'M' | 'L' => 2,
        'C' => 6,
        'Q' => 4,
        _ => return None,
    };
    if numbers.is_empty() || !numbers.len().is_multiple_of(arity) {
        return None;
    }
    Some((numbers[numbers.len() - 2], numbers[numbers.len() - 1]))
}

pub(super) fn validate_marker_paths(doc: &roxmltree::Document<'_>) -> Result<(), String> {
    for path in doc.descendants().filter(|node| {
        node.tag_name().name() == "path"
            && (node.attribute("marker-end").is_some() || node.attribute("marker-start").is_some())
    }) {
        let d = path
            .attribute("d")
            .ok_or_else(|| "marker path missing d".to_string())?;
        let commands = path_commands(d)?;
        for (command, numbers) in &commands {
            if *command == 'C' {
                if numbers.is_empty() || !numbers.len().is_multiple_of(6) {
                    return Err(format!("malformed cubic marker path: {d}"));
                }
                for cubic in numbers.as_chunks::<6>().0 {
                    if cubic[0] == cubic[2]
                        && cubic[2] == cubic[4]
                        && cubic[1] == cubic[3]
                        && cubic[3] == cubic[5]
                    {
                        return Err(format!("zero-length cubic breaks marker tangent: {d}"));
                    }
                }
            }
        }
        for index in 1..commands.len() {
            let (command, numbers) = &commands[index];
            if *command != 'L' {
                continue;
            }
            let (previous_command, previous_numbers) = &commands[index - 1];
            if let (Some(end), Some(previous)) = (
                absolute_endpoint(*command, numbers),
                absolute_endpoint(*previous_command, previous_numbers),
            ) {
                if end == previous {
                    return Err(format!(
                        "duplicate line endpoint breaks marker tangent: {d}"
                    ));
                }
            }
        }
    }
    Ok(())
}

pub(super) fn validate_key_geometry(
    name: &str,
    doc: &roxmltree::Document<'_>,
    view_box: [f64; 4],
) -> Result<(), String> {
    validate_marker_paths(doc)?;
    match name {
        "timeline" => {
            let title = doc
                .descendants()
                .find(|node| {
                    node.tag_name().name() == "text" && node.attribute("font-size") == Some("4ex")
                })
                .ok_or_else(|| "timeline title missing".to_string())?;
            let (tx, ty) = translation(title);
            let title_x = attr_f64(title, "x") + tx;
            let title_y = attr_f64(title, "y") + ty;
            if !contains_point(view_box, title_x, title_y) {
                return Err(format!(
                    "timeline title outside viewBox: ({title_x}, {title_y})"
                ));
            }
            let mut line_count = 0;
            for line in doc
                .descendants()
                .filter(|node| node.tag_name().name() == "line")
            {
                let (tx, ty) = translation(line);
                for (x_name, y_name) in [("x1", "y1"), ("x2", "y2")] {
                    let x = attr_f64(line, x_name) + tx;
                    let y = attr_f64(line, y_name) + ty;
                    if !contains_point(view_box, x, y) {
                        return Err(format!("timeline line outside viewBox: ({x}, {y})"));
                    }
                }
                line_count += 1;
            }
            if line_count < 3 {
                return Err("timeline structural lines missing".into());
            }
            let axis = doc
                .descendants()
                .find(|node| {
                    node.tag_name().name() == "line" && node.attribute("stroke-width") == Some("4")
                })
                .ok_or_else(|| "timeline main axis missing".to_string())?;
            if (attr_f64(axis, "x2") - attr_f64(axis, "x1")).abs() < 600.0 {
                return Err("timeline main axis collapsed".into());
            }
            let event_lines = doc
                .descendants()
                .filter(|node| {
                    node.tag_name().name() == "line" && node.attribute("stroke-width") == Some("2")
                })
                .count();
            if event_lines != 2 {
                return Err(format!(
                    "expected two timeline event lines, found {event_lines}"
                ));
            }
            for expected in ["2024", "First event", "2025", "Second event"] {
                let label = doc
                    .descendants()
                    .find(|node| {
                        node.tag_name().name() == "text" && normalized_text(*node) == expected
                    })
                    .ok_or_else(|| format!("timeline label {expected:?} missing"))?;
                if presentation_property(label, "display").as_deref() == Some("none") {
                    return Err(format!("timeline label {expected:?} is hidden"));
                }
                let (tx, ty) = translation(label);
                if !contains_point(
                    view_box,
                    attr_f64(label, "x") + tx,
                    attr_f64(label, "y") + ty,
                ) {
                    return Err(format!("timeline label {expected:?} outside viewBox"));
                }
            }
        }
        "treemap" => {
            let mut leaves = Vec::new();
            for leaf in doc.descendants().filter(|node| {
                node.tag_name().name() == "rect"
                    && node
                        .attribute("class")
                        .is_some_and(|class| class.split_whitespace().any(|c| c == "treemapLeaf"))
            }) {
                let [x, y, width, height] = rect_bounds(leaf);
                let right = x + width;
                let bottom = y + height;
                if !contains_point(view_box, x, y) || !contains_point(view_box, right, bottom) {
                    return Err(format!(
                        "treemap leaf outside viewBox: ({x}, {y})..({right}, {bottom})"
                    ));
                }
                require_visible_paint(leaf, "fill", "treemap leaf")?;
                require_visible_paint(leaf, "stroke", "treemap leaf")?;
                leaves.push([x, y, width, height]);
            }
            if leaves.len() != 2 {
                return Err(format!(
                    "expected two treemap leaves, found {}",
                    leaves.len()
                ));
            }

            for expected in ["Phones", "30", "Laptops", "20"] {
                let matching: Vec<_> = doc
                    .descendants()
                    .filter(|node| {
                        node.tag_name().name() == "text"
                            && node.attribute("class").is_some_and(|class| {
                                class
                                    .split_whitespace()
                                    .any(|c| c == "treemapLabel" || c == "treemapValue")
                            })
                            && normalized_text(*node) == expected
                    })
                    .collect();
                if matching.len() != 1 {
                    return Err(format!(
                        "treemap label {expected:?} must occur once, found {}",
                        matching.len()
                    ));
                }
                let label = matching[0];
                if presentation_property(label, "display").as_deref() == Some("none")
                    || presentation_property(label, "visibility").as_deref() == Some("hidden")
                {
                    return Err(format!("treemap label {expected:?} is hidden"));
                }
                require_visible_paint(label, "fill", "treemap label")?;
                let (tx, ty) = translation(label);
                let x = attr_f64(label, "x") + tx;
                let y = attr_f64(label, "y") + ty;
                if !leaves.iter().any(|[lx, ly, width, height]| {
                    x >= *lx && x <= *lx + *width && y >= *ly && y <= *ly + *height
                }) {
                    return Err(format!("treemap label {expected:?} is outside both leaves"));
                }
            }
        }
        "er" => validate_relationship_labels(doc, view_box, "relationshipLabelBox", 2, false)?,
        "requirement" => validate_relationship_labels(doc, view_box, "reqLabelBox", 1, true)?,
        "block" => {
            let edges = doc
                .descendants()
                .filter(|node| {
                    node.tag_name().name() == "path" && node.attribute("marker-end").is_some()
                })
                .count();
            if edges != 1 {
                return Err(format!("expected one block marker edge, found {edges}"));
            }
        }
        "mindmap" => validate_mindmap_geometry(doc, view_box)?,
        _ => {}
    }
    Ok(())
}

pub(super) fn last_css_rule<'a>(svg: &'a str, selector: &str) -> &'a str {
    let selector_start = svg
        .rfind(selector)
        .unwrap_or_else(|| panic!("missing CSS selector {selector}"));
    let rule_start = svg[selector_start..]
        .find('{')
        .map(|offset| selector_start + offset + 1)
        .expect("CSS rule start");
    let rule_end = svg[rule_start..]
        .find('}')
        .map(|offset| rule_start + offset)
        .expect("CSS rule end");
    &svg[rule_start..rule_end]
}

pub(super) fn css_property<'a>(rule: &'a str, property: &str) -> &'a str {
    rule.split(';')
        .filter_map(|declaration| declaration.split_once(':'))
        .find(|(name, _)| name.trim() == property)
        .map(|(_, value)| value.trim().trim_end_matches("!important").trim())
        .unwrap_or_else(|| panic!("missing CSS property {property} in {rule}"))
}

pub(super) fn relative_luminance_rgb(channels: [f64; 3]) -> f64 {
    let channels = channels.map(|value| {
        let value = value / 255.0;
        if value <= 0.04045 {
            value / 12.92
        } else {
            ((value + 0.055) / 1.055).powf(2.4)
        }
    });
    0.2126 * channels[0] + 0.7152 * channels[1] + 0.0722 * channels[2]
}

pub(super) fn relative_luminance(color: &str) -> f64 {
    assert_eq!(color.len(), 7, "expected #RRGGBB: {color}");
    let channels = [1, 3, 5].map(|start| {
        f64::from(u8::from_str_radix(&color[start..start + 2], 16).expect("hex color"))
    });
    relative_luminance_rgb(channels)
}

pub(super) fn contrast_ratio(foreground: &str, background: &str) -> f64 {
    let foreground = relative_luminance(foreground);
    let background = relative_luminance(background);
    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
}

/// CSS 颜色（`#rgb` / `#rrggbb` / `hsl(h,s%,l%)`）→ RGB 0..255。
/// 只覆盖 Mermaid 主题样式实际使用的写法；其他格式直接失败，避免静默跳过断言。
pub(super) fn css_color_rgb(value: &str) -> [f64; 3] {
    let value = value.trim();
    if let Some(hex) = value.strip_prefix('#') {
        return match hex.len() {
            6 => [0, 2, 4].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 2], 16).unwrap())),
            3 => [0, 1, 2].map(|i| f64::from(u8::from_str_radix(&hex[i..i + 1], 16).unwrap() * 17)),
            _ => panic!("unsupported hex color {value}"),
        };
    }
    let inner = value
        .strip_prefix("hsl(")
        .and_then(|rest| rest.strip_suffix(')'))
        .unwrap_or_else(|| panic!("unsupported CSS color {value}"));
    let parts: Vec<&str> = inner.split(',').map(str::trim).collect();
    assert_eq!(parts.len(), 3, "malformed hsl() {value}");
    let hue = parts[0].trim_end_matches("deg").parse::<f64>().unwrap();
    let sat = parts[1].trim_end_matches('%').parse::<f64>().unwrap() / 100.0;
    let light = parts[2].trim_end_matches('%').parse::<f64>().unwrap() / 100.0;
    let c = (1.0 - (2.0 * light - 1.0).abs()) * sat;
    let h = (hue.rem_euclid(360.0)) / 60.0;
    let x = c * (1.0 - (h.rem_euclid(2.0) - 1.0).abs());
    let (r, g, b) = match h as u32 {
        0 => (c, x, 0.0),
        1 => (x, c, 0.0),
        2 => (0.0, c, x),
        3 => (0.0, x, c),
        4 => (x, 0.0, c),
        _ => (c, 0.0, x),
    };
    let m = light - c / 2.0;
    [r + m, g + m, b + m].map(|channel| (channel * 255.0).round())
}

pub(super) fn contrast_ratio_css(foreground: &str, background: &str) -> f64 {
    let foreground = relative_luminance_rgb(css_color_rgb(foreground));
    let background = relative_luminance_rgb(css_color_rgb(background));
    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
}

pub(super) fn contrast_ratio_css_composited(
    foreground: &str,
    background: &str,
    opacity: f64,
) -> f64 {
    assert!((0.0..=1.0).contains(&opacity));
    let foreground = css_color_rgb(foreground);
    let background_rgb = css_color_rgb(background);
    let composited: [f64; 3] = std::array::from_fn(|index| {
        foreground[index] * opacity + background_rgb[index] * (1.0 - opacity)
    });
    let foreground = relative_luminance_rgb(composited);
    let background = relative_luminance_rgb(background_rgb);
    (foreground.max(background) + 0.05) / (foreground.min(background) + 0.05)
}

pub(super) fn assert_mindmap_root_label_centered_inside(svg: &str) {
    let doc = roxmltree::Document::parse(svg).expect("mindmap SVG XML");
    let svg_root = doc.root_element();
    let svg_id = svg_root.attribute("id").expect("mindmap SVG id");
    assert_eq!(svg_root.attribute("aria-roledescription"), Some("mindmap"));
    let root = doc
        .descendants()
        .find(|node| has_class(*node, "section-root"))
        .expect("mindmap section-root");
    assert_eq!(normalized_text(root), "Veil");
    let label = root
        .children()
        .find(|node| has_class(*node, "label"))
        .expect("root .label container");
    let text = label
        .descendants()
        .find(|node| node.tag_name().name() == "text")
        .expect("root text");
    assert_eq!(normalized_text(text), "Veil");

    // SVG style 属于 XML 文本，Mermaid 序列化会把子选择器的 `>` 转义为 `&gt;`。
    let selector =
        format!("#{svg_id}[aria-roledescription=\"mindmap\"] .section-root&gt;.label text{{");
    let anchor = css_property(last_css_rule(svg, &selector), "text-anchor");
    assert_eq!(anchor, "middle");

    // 文字与圆心处于同一 section-root 局部坐标系；居中后左右边界都必须落在圆内。
    let circle = root
        .children()
        .find(|node| node.tag_name().name() == "circle")
        .expect("root circle");
    let center_x = attr_f64(circle, "cx");
    let radius = attr_f64(circle, "r");
    let text_x = text
        .descendants()
        .find(|node| node.tag_name().name() == "tspan" && node.attribute("x").is_some())
        .and_then(|node| node.attribute("x"))
        .unwrap_or("0")
        .parse::<f64>()
        .expect("numeric root text x");
    let anchor_x = translation(text).0 - translation(root).0 + text_x;
    let root_style = last_css_rule(svg, &format!("#{svg_id}{{"));
    let font_size = css_property(root_style, "font-size")
        .trim_end_matches("px")
        .parse::<f32>()
        .expect("mindmap root font size in px");
    let text_width = f64::from(measure_text(&mut FontSystem::new(), "Veil", font_size));
    assert!(
        anchor_x - text_width / 2.0 >= center_x - radius
            && anchor_x + text_width / 2.0 <= center_x + radius,
        "centered Veil bounds [{}, {}] exceed circle [{}, {}]",
        anchor_x - text_width / 2.0,
        anchor_x + text_width / 2.0,
        center_x - radius,
        center_x + radius
    );

    // 光栅差分直接防止白字越出圆形后落到透明页面；只隐藏根文字，不改布局尺寸。
    let node_id = root.attribute("id").expect("root node id");
    let node_marker = format!("id=\"{node_id}\"");
    let node_start = svg.find(&node_marker).expect("root node in SVG");
    let text_start = node_start + svg[node_start..].find("<text ").expect("root text in SVG");
    let mut without_label = svg.to_string();
    without_label.insert_str(text_start + "<text".len(), " style=\"display:none\"");
    let (actual, _) = rasterize_svg(svg).expect("rasterize mindmap");
    let (background, _) = rasterize_svg(&without_label).expect("rasterize root background");
    let mut inside = 0usize;
    let mut escaped = 0usize;
    for (actual, background) in actual
        .pixmap
        .data()
        .as_chunks::<4>()
        .0
        .iter()
        .zip(background.pixmap.data().as_chunks::<4>().0)
    {
        if actual != background {
            if background[3] == u8::MAX {
                inside += 1;
            } else {
                escaped += 1;
            }
        }
    }
    assert!(inside >= 16, "root Veil has too few visible text pixels");
    assert_eq!(escaped, 0, "root Veil pixels escaped the opaque circle");
}

pub(super) fn validate_mindmap_css_theme(light: &str, dark: &str) {
    let dark_text = css_property(last_css_rule(dark, ".mindmap-node text"), "fill");
    let dark_span = css_property(last_css_rule(dark, ".mindmap-node span"), "color");
    let dark_background = css_property(last_css_rule(dark, ".section-root rect"), "fill");
    assert_eq!(dark_text, "#ffffff");
    assert_eq!(dark_span, "#ffffff");
    assert_eq!(dark_background, "#242448");
    assert!(
        contrast_ratio(dark_text, dark_background) >= 4.5,
        "dark mindmap root contrast must meet WCAG AA"
    );

    // 浅主题保持 Mermaid 默认样式，不套用深色的全层级文字覆盖。
    assert_eq!(
        css_property(last_css_rule(light, ".section-root text"), "fill"),
        "#ffffff"
    );
    assert_eq!(
        css_property(last_css_rule(light, ".section-root span"), "color"),
        "#ffffff"
    );
    assert!(!light.contains("#242448"));
    assert!(!light.contains(".mindmap-node text{fill:#ffffff!important;"));
    assert!(!light.contains(".mindmap-node span{color:#ffffff!important;"));
}

pub(super) fn mindmap_label_pixel_contrast(
    svg: &str,
    node_index: usize,
) -> (f64, [f64; 3], [f64; 3]) {
    let node_marker = format!("id=\"node_{node_index}\"");
    let node_start = svg
        .find(&node_marker)
        .unwrap_or_else(|| panic!("missing {node_marker}"));
    let text_start = node_start
        + svg[node_start..]
            .find("<text ")
            .unwrap_or_else(|| panic!("{node_marker} label missing"));
    let mut without_label = svg.to_string();
    // 仅构造测试对照图：隐藏同一节点的文字，以获得每个像素的真实节点底色。
    without_label.insert_str(text_start + "<text".len(), " style=\"display:none\"");

    let (actual, _) = rasterize_svg(svg).expect("rasterize dark mindmap");
    let (background, _) = rasterize_svg(&without_label).expect("rasterize label background");
    assert_eq!(
        (actual.width, actual.height),
        (background.width, background.height)
    );
    let actual_pixels = actual.pixmap.data().as_chunks::<4>().0;
    let background_pixels = background.pixmap.data().as_chunks::<4>().0;
    let mut foreground_sum = [0.0; 3];
    let mut background_sum = [0.0; 3];
    let mut contrasts = Vec::new();
    for (actual, background) in actual_pixels.iter().zip(background_pixels) {
        // 节点内的两种光栅均不透明；比较最终合成色，而非 CSS 颜色字符串。
        if actual[3] == u8::MAX && background[3] == u8::MAX && actual[..3] != background[..3] {
            for channel in 0..3 {
                foreground_sum[channel] += f64::from(actual[channel]);
                background_sum[channel] += f64::from(background[channel]);
            }
            let foreground_luminance = relative_luminance_rgb([
                f64::from(actual[0]),
                f64::from(actual[1]),
                f64::from(actual[2]),
            ]);
            let background_luminance = relative_luminance_rgb([
                f64::from(background[0]),
                f64::from(background[1]),
                f64::from(background[2]),
            ]);
            contrasts.push(
                (foreground_luminance.max(background_luminance) + 0.05)
                    / (foreground_luminance.min(background_luminance) + 0.05),
            );
        }
    }
    assert!(
        contrasts.len() >= 16,
        "{node_marker} has too few rasterized text pixels"
    );
    let count = contrasts.len();
    contrasts.sort_by(f64::total_cmp);
    // 取字芯（最实心的十分之一像素）而不是中位数：抗锯齿边缘像素天然变暗，
    // 其占比随平台字体与 hinting 变化（CI 与本地中位数可差 2:1），不能作为门禁。
    // 字芯达 AA 且平均色正常，才能说明标签不是「暗底暗字」。
    let ratio = contrasts[count * 9 / 10];
    let foreground = foreground_sum.map(|sum| sum / count as f64);
    let background = background_sum.map(|sum| sum / count as f64);
    (ratio, foreground, background)
}
const DARK_EVIDENCE_BG: [u8; 3] = [30, 30, 30];
pub(super) fn gitgraph_branch_label_pixel_contrast(svg: &str) -> (f64, [f64; 3], [f64; 3]) {
    let marker = "<g class=\"branchLabel\">";
    let label_start = svg.find(marker).expect("gitGraph branchLabel missing");
    let text_start = label_start
        + svg[label_start..]
            .find("<text")
            .expect("gitGraph branch label text missing");
    let mut without_label = svg.to_string();
    without_label.insert_str(text_start + "<text".len(), " style=\"display:none\"");

    let (actual, _) = rasterize_svg(svg).expect("rasterize dark gitgraph");
    let (background, _) = rasterize_svg(&without_label).expect("rasterize gitgraph bg");
    assert_eq!(
        (actual.width, actual.height),
        (background.width, background.height)
    );
    let actual_pixels = actual.pixmap.data().as_chunks::<4>().0;
    let background_pixels = background.pixmap.data().as_chunks::<4>().0;
    let mut foreground_sum = [0.0; 3];
    let mut background_sum = [0.0; 3];
    let mut contrasts = Vec::new();
    for (actual, background) in actual_pixels.iter().zip(background_pixels) {
        if actual[3] == u8::MAX && background[3] == u8::MAX && actual[..3] != background[..3] {
            for channel in 0..3 {
                foreground_sum[channel] += f64::from(actual[channel]);
                background_sum[channel] += f64::from(background[channel]);
            }
            let foreground_luminance = relative_luminance_rgb([
                f64::from(actual[0]),
                f64::from(actual[1]),
                f64::from(actual[2]),
            ]);
            let background_luminance = relative_luminance_rgb([
                f64::from(background[0]),
                f64::from(background[1]),
                f64::from(background[2]),
            ]);
            contrasts.push(
                (foreground_luminance.max(background_luminance) + 0.05)
                    / (foreground_luminance.min(background_luminance) + 0.05),
            );
        }
    }
    assert!(
        contrasts.len() >= 24,
        "gitGraph 分支标签文字像素过少: {}",
        contrasts.len()
    );
    let count = contrasts.len();
    contrasts.sort_by(f64::total_cmp);
    let ratio = contrasts[count * 9 / 10];
    let foreground = foreground_sum.map(|sum| sum / count as f64);
    let background = background_sum.map(|sum| sum / count as f64);
    (ratio, foreground, background)
}
pub(super) fn write_png_evidence(
    dir: &std::path::Path,
    name: &str,
    svg: &str,
    bg: Option<[u8; 3]>,
) {
    let (mut raster, _) = rasterize_svg(svg).expect("rasterize Mermaid evidence");
    if let Some(bg) = bg {
        for px in raster.pixmap.data_mut().as_chunks_mut::<4>().0 {
            let alpha = u32::from(px[3]);
            let inv = 255 - alpha;
            for (channel, base) in px.iter_mut().zip(bg) {
                *channel = (u32::from(*channel) + u32::from(base) * inv / 255) as u8;
            }
            px[3] = 255;
        }
    }
    let png = raster
        .pixmap
        .encode_png()
        .expect("encode Mermaid evidence PNG");
    std::fs::write(dir.join(format!("{name}.png")), png).expect("write Mermaid evidence PNG");
}
pub(super) fn write_corpus_evidence(
    dir: &std::path::Path,
    rendered: &[(&str, String)],
    dark_rendered: &[(&str, String)],
) {
    std::fs::create_dir_all(dir).expect("create Mermaid evidence directory");
    let mut html = String::from(
            "<!doctype html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>Veil Mermaid 11.12.0 corpus</title>\
             <style>body{font:16px system-ui;margin:24px;background:#eee;color:#222}section{background:white;margin:16px 0;padding:16px}\
             img{max-width:100%;height:auto;border:1px solid #ccc}.pair{display:grid;grid-template-columns:1fr 1fr;gap:16px}.dark{background:#1e1e1e}</style></head><body>\
             <h1>Mermaid 11.12.0 离线 corpus</h1><p>本地 SVG；本页不加载任何脚本或远程资源。</p>",
        );
    for (name, svg) in rendered {
        let filename = format!("{name}.svg");
        std::fs::write(dir.join(&filename), svg).expect("write corpus SVG");
        // 浅色证据保持透明画布；深色证据合成到应用深色底。
        write_png_evidence(dir, name, svg, None);
        html.push_str(&format!(
                "<section><h2>{name}</h2><p><a href=\"{filename}\">SVG</a> · <a href=\"{name}.png\">PNG</a></p><img src=\"{filename}\" alt=\"{name}\"></section>\n"
            ));
        // 深色证据：每个图型同时落盘 `<name>-dark.svg/png`（F-011 逐图目检输入）。
        let dark_name = format!("{name}-dark");
        let dark_filename = format!("{dark_name}.svg");
        if let Some((_, dark_svg)) = dark_rendered.iter().find(|(n, _)| *n == *name) {
            std::fs::write(dir.join(&dark_filename), dark_svg).expect("write dark corpus SVG");
            write_png_evidence(dir, &dark_name, dark_svg, Some(DARK_EVIDENCE_BG));
            html.push_str(&format!(
                    "<section><h2>{name} 深色</h2><p><a href=\"{dark_filename}\">Dark SVG</a> · <a href=\"{dark_name}.png\">Dark PNG</a></p><div class=\"dark\"><img src=\"{dark_filename}\" alt=\"{name} dark\"></div></section>\n"
                ));
        }
        if *name == "mindmap" {
            html.push_str(
                    "<section><h2>mindmap 主题并排</h2><p><a href=\"mindmap-dark.svg\">Dark SVG</a> · <a href=\"mindmap-dark.png\">Dark PNG</a></p><div class=\"pair\"><div><h3>Light</h3><img src=\"mindmap.svg\"></div>\
                     <div class=\"dark\"><h3>Dark</h3><img src=\"mindmap-dark.svg\"></div></div></section>\n",
                );
        }
    }
    html.push_str(
            "<section><h2>kanban 主题并排</h2><p><a href=\"kanban-dark.svg\">Dark SVG</a> · <a href=\"kanban-dark.png\">Dark PNG</a></p><div class=\"pair\"><div><h3>Light</h3><img src=\"kanban.svg\"></div>\
             <div class=\"dark\"><h3>Dark</h3><img src=\"kanban-dark.svg\"></div></div></section>\n",
        );
    html.push_str("<section><h2>明确不支持</h2><ul>");
    for (name, reason) in corpus::UNSUPPORTED_DIAGRAMS {
        html.push_str(&format!("<li>{name}: {reason}</li>"));
    }
    html.push_str("</ul></section></body></html>\n");
    std::fs::write(dir.join("index.html"), html).expect("write corpus browser index");
}
