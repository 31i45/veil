//! 行内排版与富文本 spans：消隐/链接/脚注引用/单元格富文本与文本属性。
//! 行内节点 → 替换表与样式段，供块排版与表格复用。

use super::*;

/// 单个行内 `<details>` 的排版折叠输入：`expanded == false` 时 body 整段消隐。
#[derive(Clone, Copy, Debug)]
pub struct InlineFold {
    pub body: (usize, usize),
    pub expanded: bool,
}

/// 深层节点优先：caret 落在本节点内、但不落在任何后代节点内时，本节点才显示标记。
/// 与 Typora 对齐：光标在 `**a *b* c**` 的 `b` 上只显示内层 `*b*`，外层 `**` 保持消隐；
/// 否则祖先与后代同时展开会出现「整行星号」的观感（D12-b）。
fn deep_active(node: &InlineNode, caret: usize) -> bool {
    node_active(node.range, caret) && !descendant_covers(&node.children, caret)
}

fn descendant_covers(nodes: &[InlineNode], caret: usize) -> bool {
    nodes
        .iter()
        .any(|n| node_active(n.range, caret) || descendant_covers(&n.children, caret))
}

/// 扁平（先序）区间列表上的同义判定：后代在 preorder 中紧随其后且起点落在本区间内。
/// 用于缓存指纹——`node_ranges` 只存区间不存树，但先序顺序足以还原父子关系。
pub(super) fn deep_active_flat(ranges: &[Range], i: usize, caret: usize) -> bool {
    let r = ranges[i];
    if !node_active(r, caret) {
        return false;
    }
    for d in &ranges[i + 1..] {
        if d.start >= r.end {
            break; // 子树结束：后续为同级或更外层节点
        }
        if node_active(*d, caret) {
            return false;
        }
    }
    true
}

/// 非激活节点的标记段加入消隐集合（块相对 doc 坐标）：
/// `[range.start, content.start)` + `[content.end, range.end)`。
/// Link 的 content 为可见文本，故 `](url)` 整体消隐；Code/Math 的 children 恒空。
pub(super) fn collect_elide(
    nodes: &[InlineNode],
    block: Range,
    caret: usize,
    out: &mut Vec<(usize, usize)>,
) {
    for n in nodes {
        if !deep_active(n, caret) {
            let rs = n.range.start.saturating_sub(block.start);
            let cs = n.content.start.saturating_sub(block.start);
            let ce = n.content.end.saturating_sub(block.start);
            let re = n.range.end.saturating_sub(block.start);
            if rs < cs {
                out.push((rs, cs));
            }
            if ce < re {
                out.push((ce, re));
            }
        }
        collect_elide(&n.children, block, caret, out);
    }
}

/// 行内代码 span 的块相对区间（含两端反引号标记）：CJK↔ASCII 自动间距的排除集。
pub(super) fn collect_code_spans(
    nodes: &[InlineNode],
    block: Range,
    out: &mut Vec<(usize, usize)>,
) {
    for n in nodes {
        if n.kind == InlineKind::Code {
            let rs = n.range.start.saturating_sub(block.start);
            let re = n.range.end.saturating_sub(block.start);
            if rs < re {
                out.push((rs, re));
            }
        }
        collect_code_spans(&n.children, block, out);
    }
}

/// 缺失/远程 `<img src alt>` 的占位替换：无可用位图时整段标签换成 `[alt]` 可见文本，
/// 并登记占位区间供 paint 画浅灰占位框。可加载的本地图片走 `kept`（NBSP 占位 + 位图 blit）。
pub(super) fn collect_html_img_subs(
    nodes: &[InlineNode],
    block: Range,
    caret: usize,
    kept: &[&InlineImg],
    captions: &[ImageCaption],
    out: &mut Vec<Sub>,
    placeholders: &mut Vec<(usize, usize)>,
) {
    for n in nodes {
        if let InlineKind::HtmlSelfClosed {
            tag: HtmlTag::Img,
            attrs,
        } = &n.kind
        {
            // 激活态显源码：标签区间已不消隐，勿再替换成占位文本
            let active = node_active(n.range, caret);
            if !active && !kept.iter().any(|im| im.range == n.range) {
                let rs = n.range.start.saturating_sub(block.start);
                let re = n.range.end.saturating_sub(block.start);
                if rs < re {
                    // 带题注的图片：alt 由下方题注给出，占位只提示「图片不可用」。
                    let label = if captions.iter().any(|c| c.range == n.range) {
                        t(Key::ImageAltFallback).to_string()
                    } else {
                        match attrs.alt.as_deref().filter(|a| !a.is_empty()) {
                            Some(alt) => format!("[{alt}]"),
                            None => t(Key::ImageAltFallback).to_string(),
                        }
                    };
                    out.push(Sub::fill(rs, re, label));
                    placeholders.push((rs, re));
                }
            }
        }
        collect_html_img_subs(&n.children, block, caret, kept, captions, out, placeholders);
    }
}

/// `<br>` 硬换行替换：递归找全部 `HtmlSelfClosed(Br)` 节点，整段 range 替换为单个 `\n`。
/// void 自闭合标签（`<br>` / `<br/>`）的 range 即为完整标签区间，无 children / content。
/// 调用方只在 !reveal_all 时调用（源码模式显示原文，不做 HTML 断行替换）。
pub(super) fn collect_br_subs(nodes: &[InlineNode], block: Range, out: &mut Vec<Sub>) {
    for n in nodes {
        match &n.kind {
            InlineKind::HtmlSelfClosed { tag, .. } if *tag == HtmlTag::Br => {
                let rs = n.range.start.saturating_sub(block.start);
                let re = n.range.end.saturating_sub(block.start);
                if rs < re {
                    out.push(Sub::fill(rs, re, "\n"));
                }
            }
            _ => {}
        }
        collect_br_subs(&n.children, block, out);
    }
}

/// `:smile:` 短代码替换：非激活整段替换为字形（源码偏移区间 → 字形文本），
/// 激活态显源码（与 `<br>` / 图片占位同一策略：光标进入时不隐藏作者写的东西）。
/// 与导出同源：字形只取 [`veil_core::emoji_glyph`]，解析层已保证短代码存在。
pub(super) fn collect_emoji_subs(
    nodes: &[InlineNode],
    block: Range,
    caret: usize,
    body: &str,
    out: &mut Vec<Sub>,
) {
    for n in nodes {
        if n.kind == InlineKind::Emoji && !node_active(n.range, caret) {
            let rs = n.range.start.saturating_sub(block.start);
            let re = n.range.end.saturating_sub(block.start);
            let cs = n.content.start.saturating_sub(block.start);
            let ce = n.content.end.saturating_sub(block.start);
            if rs < re && ce <= body.len() {
                if let Some(glyph) = veil_core::emoji_glyph(&body[cs..ce]) {
                    out.push(Sub::fill(rs, re, glyph));
                }
            }
        }
        collect_emoji_subs(&n.children, block, caret, body, out);
    }
}

/// `<q>` 双引号插入：非激活节点的内容两端各插入零宽 `“`/`”`。
/// 与 [block::push_visible] 的表格可见文本口径一致（表格单元格同样补引号）。
pub(super) fn collect_q_subs(nodes: &[InlineNode], block: Range, caret: usize, out: &mut Vec<Sub>) {
    for n in nodes {
        if let InlineKind::Html {
            tag: HtmlTag::Q, ..
        } = &n.kind
        {
            if !node_active(n.range, caret) {
                let cs = n.content.start.saturating_sub(block.start);
                let ce = n.content.end.saturating_sub(block.start);
                if cs < ce {
                    out.push(Sub::insert(cs, "“"));
                    out.push(Sub::insert(ce, "”"));
                } else {
                    out.push(Sub::insert(cs, "“”"));
                }
            }
        }
        collect_q_subs(&n.children, block, caret, out);
    }
}

/// 脚注引用替换：非激活 `[^id]` → `[n]`，同时返回替换区间供样式层染链接色。
/// `footnotes` 缺省或 id 无编号时**保留源码原文**：宁可露出 `[^id]`，
/// 也不把未定义引用伪装成已编号（不背叛源码）。
pub(super) fn footnote_ref_subs(
    nodes: &[InlineNode],
    block: Range,
    caret: usize,
    body: &str,
    footnotes: Option<&FootnoteCtx>,
) -> (Vec<Sub>, Vec<(usize, usize)>) {
    fn walk(
        nodes: &[InlineNode],
        block: Range,
        caret: usize,
        body: &str,
        footnotes: Option<&FootnoteCtx>,
        subs: &mut Vec<Sub>,
        links: &mut Vec<(usize, usize)>,
    ) {
        for n in nodes {
            if n.kind == InlineKind::FootnoteRef && !node_active(n.range, caret) {
                let rs = n.range.start.saturating_sub(block.start);
                let re = n.range.end.saturating_sub(block.start).min(body.len());
                let cs = n.content.start.saturating_sub(block.start);
                let ce = n.content.end.saturating_sub(block.start).min(body.len());
                // 截断块（cap_body）可能切掉引用尾部：越界即保持原样，不猜。
                if rs < re && rs < body.len() && cs < ce && ce <= body.len() {
                    match footnotes.and_then(|f| f.number(&body[cs..ce])) {
                        Some(num) => {
                            subs.push(Sub::fill(rs, re, format!("[{num}]")));
                            links.push((rs, re));
                        }
                        None => subs.push(Sub::fill(rs, re, body[rs..re].to_string())),
                    }
                }
            }
            walk(&n.children, block, caret, body, footnotes, subs, links);
        }
    }

    let mut subs = Vec::new();
    let mut links = Vec::new();
    walk(nodes, block, caret, body, footnotes, &mut subs, &mut links);
    (subs, links)
}

/// 在样式段上叠加「链接色区间」（脚注引用替换段）。
/// `style_spans` 会把同式相邻段合并（引用两侧都是默认样式），因此必须按
/// 链接区间边界重新切分，再逐段求并，不能直接改整段。
pub(super) fn with_link_spans(
    segments: Vec<(usize, usize, Style)>,
    links: &[(usize, usize)],
    text_len: usize,
) -> Vec<(usize, usize, Style)> {
    if links.is_empty() {
        return segments;
    }
    let mut bounds: Vec<usize> = vec![0, text_len];
    for &(s, e, _) in &segments {
        bounds.push(s);
        bounds.push(e);
    }
    for &(s, e) in links {
        bounds.push(s.min(text_len));
        bounds.push(e.min(text_len));
    }
    bounds.sort_unstable();
    bounds.dedup();
    let mut out: Vec<(usize, usize, Style)> = Vec::new();
    for w in bounds.windows(2) {
        let (s, e) = (w[0], w[1]);
        if s >= e {
            continue;
        }
        let mut st = segments
            .iter()
            .find(|(ss, se, _)| *ss <= s && e <= *se)
            .map(|x| x.2)
            .unwrap_or_default();
        if links.iter().any(|&(fs, fe)| fs <= s && e <= fe) {
            // 脚注引用 `[^id]` → 上标 `[n]`（与 HTML 导出 `<sup>` 语义一致）。
            // 光标进入引用节点时按 Reveal 契约显源码原文，编号呈现不受影响。
            st.link = true;
            st.size_factor = Some(0.75);
            st.baseline_shift = Some(-1.0);
        }
        match out.last_mut() {
            Some(last) if last.2 == st && last.1 == s => last.1 = e,
            _ => out.push((s, e, st)),
        }
    }
    out
}

/// 容器内嵌套围栏代码（REN-SWEEP-002）：把围栏内容行覆盖为等宽 + 代码底色。
/// 覆盖而非叠加：围栏内容里的 `**`/`` ` `` 等行内标记不应生效（它们属于代码）。
pub(super) fn with_container_code_spans(
    segments: Vec<(usize, usize, Style)>,
    code: &[(usize, usize)],
    text_len: usize,
) -> Vec<(usize, usize, Style)> {
    if code.is_empty() {
        return segments;
    }
    let mut bounds: Vec<usize> = vec![0, text_len];
    for &(s, e, _) in &segments {
        bounds.push(s);
        bounds.push(e);
    }
    for &(s, e) in code {
        bounds.push(s.min(text_len));
        bounds.push(e.min(text_len));
    }
    bounds.sort_unstable();
    bounds.dedup();
    let mut out: Vec<(usize, usize, Style)> = Vec::new();
    for w in bounds.windows(2) {
        let (s, e) = (w[0], w[1]);
        if s >= e {
            continue;
        }
        let st = if code.iter().any(|&(cs, ce)| cs <= s && e <= ce) {
            Style {
                mono: true,
                code_bg: true,
                ..Default::default()
            }
        } else {
            segments
                .iter()
                .find(|(ss, se, _)| *ss <= s && e <= *se)
                .map(|x| x.2)
                .unwrap_or_default()
        };
        match out.last_mut() {
            Some(last) if last.2 == st && last.1 == s => last.1 = e,
            _ => out.push((s, e, st)),
        }
    }
    out
}

/// 解析脚注定义首行前缀 `[^id]: `（块相对）→ (前缀结束偏移, id 区间)。
/// 与 core 的 `parse_footnote_def` 同口径（缩进 ≤3、id 允许字母数字/-/_、`]:`），
/// 但只做「标记消隐 + 编号」所需的定位，不重新解释块语义。
fn footnote_def_prefix(body: &str) -> Option<(usize, std::ops::Range<usize>)> {
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    let bytes = body.as_bytes();
    if indent > 3 || bytes.get(indent) != Some(&b'[') || bytes.get(indent + 1) != Some(&b'^') {
        return None;
    }
    let id_start = indent + 2;
    let mut i = id_start;
    loop {
        let ch = body.get(i..)?.chars().next()?;
        if ch == ']' {
            break;
        }
        if !(ch.is_alphanumeric() || ch == '-' || ch == '_') {
            return None;
        }
        i += ch.len_utf8();
    }
    if i == id_start || body.as_bytes().get(i + 1) != Some(&b':') {
        return None;
    }
    let line_end = body.find('\n').unwrap_or(body.len());
    let mut prefix_end = (i + 2).min(line_end);
    // 标记后的一个空格一并消隐（GFM 惯例），与 content 区间是否含空格无关。
    if body.as_bytes().get(prefix_end) == Some(&b' ') && prefix_end < line_end {
        prefix_end += 1;
    }
    Some((prefix_end, id_start..i))
}

/// 脚注定义块装饰：消隐 `[^id]:`（含一个空格），有编号时以 `n. ` 插入到内容前，
/// 块末追加 `↩`。光标进入块 → 沿用既有 reveal 规则，返回空装饰（源码原样）。
pub(super) fn footnote_def_decor(
    body: &str,
    block: Range,
    caret: usize,
    footnotes: Option<&FootnoteCtx>,
) -> BlockDecor {
    if node_active(block, caret) {
        return BlockDecor::default();
    }
    let Some((prefix_end, id_range)) = footnote_def_prefix(body) else {
        return BlockDecor::default();
    };
    let mut decor = BlockDecor {
        subs: vec![Sub::elide(0, prefix_end)],
        prefix_len: 0,
        // 未编号（定义未被引用）也保留返回标记：它是「定义块」的视觉标识，不依赖编号。
        suffix_len: "↩".len(),
    };
    if let Some(n) = footnotes.and_then(|f| f.number(&body[id_range])) {
        let text = format!("{n}. ");
        decor.prefix_len = text.len();
        decor.subs.push(Sub::insert(prefix_end, text));
    }
    decor.subs.push(Sub::insert(body.len(), "↩"));
    decor
}

/// 单元格富文本样式段：剥标记坐标 → 可见文本坐标，致密覆盖 `[0, text_len)`。
/// `text_len` 与 `OffsetMap` 结果不一致（如单元格内 `\|` 转义改写字节）时返回 None，
/// 调用方降级为纯文本。
pub(crate) fn cell_style_spans(
    cell_range: Range,
    text_len: usize,
    inlines: &[InlineNode],
    _link_color: [u8; 3],
) -> Option<Vec<(usize, usize, Style)>> {
    let mut elide: Vec<(usize, usize)> = Vec::new();
    collect_elide(inlines, cell_range, usize::MAX, &mut elide);
    let mut subs: Vec<Sub> = elide.into_iter().map(|(s, e)| Sub::elide(s, e)).collect();
    collect_q_subs(inlines, cell_range, usize::MAX, &mut subs);
    let (map, _) = OffsetMap::from_spans(cell_range.len(), &subs);
    if map.layout_len != text_len {
        return None;
    }
    let mut out: Vec<(usize, usize, Style)> = Vec::new();
    let mut cursor = 0usize;
    for (s, e, st) in style_spans(cell_range.len(), cell_range, inlines) {
        let ls = map.doc_to_layout(s).min(text_len);
        let le = map.doc_to_layout(e).min(text_len);
        if le <= cursor {
            continue;
        }
        let ls = ls.max(cursor);
        if ls > cursor {
            out.push((cursor, ls, Style::default()));
        }
        match out.last_mut() {
            Some(last) if last.1 == ls && last.2 == st => last.1 = le,
            _ => out.push((ls, le, st)),
        }
        cursor = le;
    }
    if cursor < text_len {
        out.push((cursor, text_len, Style::default()));
    }
    Some(out)
}

/// 单元格内 Markdown 图片 alt 的可见文本区间（与 `cell.text` 同坐标，按 inline 先序；
/// alt 为空的节点给零宽区间）。图片成功加载时视图层据此从显示文本中剔除 alt
/// （只留缩略图），失败时保留原文（REN-SWEEP-008）。
/// 映射不可用（与 `cell_style_spans` 同口径）时返回 None，调用方保留原文。
pub(crate) fn cell_image_alt_spans(
    cell_range: Range,
    text_len: usize,
    inlines: &[InlineNode],
) -> Option<Vec<Range>> {
    let mut elide: Vec<(usize, usize)> = Vec::new();
    collect_elide(inlines, cell_range, usize::MAX, &mut elide);
    let mut subs: Vec<Sub> = elide.into_iter().map(|(s, e)| Sub::elide(s, e)).collect();
    collect_q_subs(inlines, cell_range, usize::MAX, &mut subs);
    let (map, _) = OffsetMap::from_spans(cell_range.len(), &subs);
    if map.layout_len != text_len {
        return None;
    }
    fn walk(nodes: &[InlineNode], cell_range: Range, map: &OffsetMap, out: &mut Vec<Range>) {
        for n in nodes {
            if n.kind == InlineKind::Image {
                let s = map.doc_to_layout(n.content.start.saturating_sub(cell_range.start));
                let e = map.doc_to_layout(n.content.end.saturating_sub(cell_range.start));
                out.push(Range::new(s, e.max(s)));
            }
            walk(&n.children, cell_range, map, out);
        }
    }
    let mut out = Vec::new();
    walk(inlines, cell_range, &map, &mut out);
    Some(out)
}

/// 单元格内 Math 节点的可见文本区间：返回 `(可见起点, 可见终点, TeX 内容区间)`。
/// 与 `cell_style_spans` 共用 `collect_elide` + `OffsetMap`，坐标口径与 `cell.text` 一致
/// （`$x^2$` → `x^2`）。字节映射不可用（如 `\|` 转义改写长度）时返回 None，
/// 调用方降级为纯文本、不画公式图。
pub(crate) fn cell_math_spans(
    cell_range: Range,
    text_len: usize,
    inlines: &[InlineNode],
) -> Option<Vec<(usize, usize, Range)>> {
    let mut elide: Vec<(usize, usize)> = Vec::new();
    collect_elide(inlines, cell_range, usize::MAX, &mut elide);
    let mut subs: Vec<Sub> = elide.into_iter().map(|(s, e)| Sub::elide(s, e)).collect();
    collect_q_subs(inlines, cell_range, usize::MAX, &mut subs);
    let (map, _) = OffsetMap::from_spans(cell_range.len(), &subs);
    if map.layout_len != text_len {
        return None;
    }
    fn walk(
        nodes: &[InlineNode],
        cell_range: Range,
        map: &OffsetMap,
        out: &mut Vec<(usize, usize, Range)>,
    ) {
        for n in nodes {
            if n.kind == InlineKind::Math {
                let s = map.doc_to_layout(n.range.start.saturating_sub(cell_range.start));
                let e = map.doc_to_layout(n.range.end.saturating_sub(cell_range.start));
                if s < e {
                    out.push((s, e, n.content));
                }
            }
            walk(&n.children, cell_range, map, out);
        }
    }
    let mut out = Vec::new();
    walk(inlines, cell_range, &map, &mut out);
    Some(out)
}

pub(crate) fn attrs_of(
    kind: BlockKind,
    st: Style,
    link_color: [u8; 3],
    doc_font: DocFontFamily,
    doc_face: Option<&'static str>,
    mono_family: Option<&'static str>,
    pt: f32,
) -> Attrs<'static> {
    let a = Attrs::new();
    let a = if st.bold || matches!(kind, BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_)) {
        a.weight(Weight::BOLD)
    } else {
        a
    };
    let a = if st.italic {
        a.style(FontStyle::Italic)
    } else {
        a
    };
    // 代码/行内代码恒用等宽族；其余正文/表格文本按配置的字体族（system 不设）。
    // 显式族名优先：generic Monospace 会先用尽等宽候选，旧 CJK 等宽字体（MS Gothic 等）
    // 会截走 Han 造成与正文不同族；显式族名下 Han 才走脚本回退（N9）。
    let a = if st.mono
        || matches!(
            kind,
            BlockKind::FencedCode(_)
                | BlockKind::IndentedCode
                | BlockKind::HtmlBlock
                | BlockKind::FrontMatter(_)
                | BlockKind::Mermaid
        ) {
        match mono_family {
            Some(name) => a.family(Family::Name(name)),
            None => a.family(Family::Monospace),
        }
    } else if let Some(family) = doc_family(doc_font, doc_face) {
        a.family(family)
    } else {
        a
    };
    // 显式语法高亮色优先；链接在无色时才回落到主题链接色。
    // 语法高亮只作用于代码块（style_spans 不产出），二者不会同时命中。
    let color = st.color.or_else(|| st.link.then_some(link_color));
    let a = if let Some([r, g, b]) = color {
        a.color(Color::rgb(r, g, b))
    } else {
        a
    };
    // Sub/Sup 缩字：覆写 span 的 Metrics（font_size × factor），cosmic-text 自动覆写排版字号。
    // line_height 按同比例缩放，保证行内嵌套 Sub/Sup 不破坏行距。
    // 正文字号通常 14pt，line_height ≈ 21pt（1.5×）；这里用 1.5 默认比例保持一致。
    let a = if let Some(factor) = st.size_factor {
        let scaled_font = pt * factor;
        let scaled_lh = pt * 1.5 * factor;
        a.metrics(Metrics::new(scaled_font, scaled_lh))
    } else {
        a
    };
    a
}

/// 源码模式纯文本行视图的文本属性：恒等宽、常规字重/字形，忽略块级标题放大与
/// 加粗/斜体标记，只保留语法高亮色与链接色。用于逐行排版原文时保证列对齐一致。
pub(crate) fn attrs_of_plain(
    st: Style,
    link_color: [u8; 3],
    mono_family: Option<&'static str>,
    pt: f32,
) -> Attrs<'static> {
    let a = Attrs::new();
    let a = match mono_family {
        Some(name) => a.family(Family::Name(name)),
        None => a.family(Family::Monospace),
    };
    let color = st.color.or_else(|| st.link.then_some(link_color));
    let a = if let Some([r, g, b]) = color {
        a.color(Color::rgb(r, g, b))
    } else {
        a
    };
    if let Some(factor) = st.size_factor {
        a.metrics(Metrics::new(pt * factor, pt * 1.5 * factor))
    } else {
        a
    }
}
