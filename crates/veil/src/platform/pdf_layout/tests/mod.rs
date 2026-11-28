use super::*;

/// 确定性假度量：ASCII 0.55em、CJK 1.0em、空格 0.28em。
struct FakeMetrics;

impl TextMetrics for FakeMetrics {
    fn width_of(&self, c: char, size: f32) -> f32 {
        let em = if c == ' ' {
            0.28
        } else if c.is_ascii() {
            0.55
        } else {
            1.0
        };
        em * size
    }

    fn width_of_monospace(&self, c: char, size: f32) -> Option<f32> {
        c.is_ascii().then_some(0.60 * size)
    }
}

fn lay(md: &str, toc: bool) -> DocLayout {
    let session = Session::open(md);
    let metrics = FakeMetrics;
    let geom = PageGeom::a4(20.0);
    let mermaids = std::collections::HashMap::new();
    layout_document(
        &session,
        &metrics,
        geom,
        LayoutOpts {
            toc,
            page_numbers: true,
        },
        None,
        &mermaids,
    )
}

fn lay_with(session: &Session, toc: bool) -> DocLayout {
    let metrics = FakeMetrics;
    let geom = PageGeom::a4(20.0);
    let mermaids = std::collections::HashMap::new();
    layout_document(
        session,
        &metrics,
        geom,
        LayoutOpts {
            toc,
            page_numbers: true,
        },
        None,
        &mermaids,
    )
}

fn page_text(page: &[DrawOp]) -> String {
    page.iter()
        .filter_map(|op| match op {
            DrawOp::Text(t) => Some(t.text.as_str()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn all_text(doc: &DocLayout) -> String {
    doc.pages
        .iter()
        .map(|p| page_text(p))
        .collect::<Vec<_>>()
        .join("\n")
}

mod layout;
mod links;
mod media;
mod table;
mod text;

#[path = "../../pdf_layout_consistency_tests.rs"]
mod consistency;

#[path = "../../pdf_linebreak_spike_tests.rs"]
mod spike;
