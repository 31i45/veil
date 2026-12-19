//! 块级排版：块级标记消隐/替换、列表与容器嵌套、排版文本装配。
//! 只产出替换表与排版文本，成形与光栅化仍在入口模块与 `layout_engine`。

use super::*;

/// 构造排版文本与坐标映射：行尾 `\r`、非激活节点标记、块级替换统一进替换表。
/// 返回 (排版文本, OffsetMap, 每逻辑行布局起始偏移, 源换行符的块相对偏移)。
/// 调用方已剥唯一尾 `\n`。
/// 排版文本构建结果：文本、坐标映射、行基、源换行偏移、题注 layout 区间。
type BuildLayoutText = (
    String,
    OffsetMap,
    Vec<usize>,
    Vec<usize>,
    Vec<(usize, usize)>,
);

pub(super) fn build_layout_text(
    body: &str,
    block: Range,
    inlines: &[InlineNode],
    caret: usize,
    subs: &[Sub],
    apply_cjk: bool,
    reveal_all: bool,
) -> BuildLayoutText {
    let mut all: Vec<Sub> = Vec::new();
    // 行尾 \r：仅剥「后继为 \n 或文末」的 \r（行内孤 \r 保持原样，与切片 1 行为一致）
    let bytes = body.as_bytes();
    for i in 0..bytes.len() {
        if bytes[i] == b'\r' && (i + 1 == bytes.len() || bytes[i + 1] == b'\n') {
            all.push(Sub::elide(i, i + 1));
        }
    }
    let mut elide: Vec<(usize, usize)> = Vec::new();
    if !reveal_all {
        collect_elide(inlines, block, caret, &mut elide);
    }
    all.extend(elide.iter().map(|&(s, e)| Sub::elide(s, e)));
    all.extend_from_slice(subs);
    if apply_cjk {
        let mut code_spans = Vec::new();
        collect_code_spans(inlines, block, &mut code_spans);
        // 块级消隐（含硬换行反斜杠）同样不得参与 CJK 自动间距；否则同起点的
        // 间距 fill 会压过 elide，把本应隐藏的标记重新拼回 shaped 文本。
        let mut typo_elide = elide;
        typo_elide.extend(
            subs.iter()
                .filter(|s| s.fill.is_empty() && s.doc_start < s.doc_end)
                .map(|s| (s.doc_start, s.doc_end)),
        );
        all.extend(build_typo_subs(body, &code_spans, &typo_elide));
    }
    let (map, accepted) = OffsetMap::from_spans(body.len(), &all);
    // 保留段取源文本并记行基；替换段写 fill（fill 可含换行，如 `<br>` 与题注）。
    let mut layout_text = String::with_capacity(map.layout_len);
    let mut line_bases = vec![0];
    let mut source_newlines: Vec<usize> = Vec::new();
    let mut caption_spans: Vec<(usize, usize)> = Vec::new();
    for seg in &map.segs {
        match seg.sub {
            Some(i) => {
                // 替换段 fill 可能含换行（br → \n、题注行），也要扫描记行基。
                let sub = &accepted[i];
                let fill = &sub.fill;
                let layout_start = layout_text.len();
                for (j, b) in fill.bytes().enumerate() {
                    if b == b'\n' {
                        line_bases.push(layout_start + j + 1);
                        // 替换段没有源文本坐标，source_newlines 不记（这些换行是虚拟的）。
                    }
                }
                if sub.caption {
                    // 题注 fill 含起/止换行，整段作为一个 span：换行必须随 span 入文本，
                    // 否则题注会与上一行拼在同一视觉行（set_rich_text 只拼接 span 文本）。
                    caption_spans.push((layout_start, layout_start + fill.len()));
                }
                layout_text.push_str(fill);
            }
            None => {
                let seg_text = &body[seg.doc_start..seg.doc_start + seg.doc_len];
                for (j, b) in seg_text.bytes().enumerate() {
                    if b == b'\n' {
                        line_bases.push(seg.layout_start + j + 1);
                        source_newlines.push(seg.doc_start + j);
                    }
                }
                layout_text.push_str(seg_text);
            }
        }
    }
    (layout_text, map, line_bases, source_newlines, caption_spans)
}

/// 先序收集全部行内节点区间（doc 绝对坐标；调用方随即转块相对）：激活指纹按固定顺序折叠。
pub(super) fn collect_node_ranges(nodes: &[InlineNode], out: &mut Vec<Range>) {
    for n in nodes {
        out.push(n.range);
        collect_node_ranges(&n.children, out);
    }
}

/// 反斜杠硬换行标记：CommonMark 行尾 `\` + 换行即硬换行，`\` 本身不是正文。
/// 非活动块把该反斜杠消隐（换行仍由源 `\n` 保留，语义与命中映射不变）；
/// 活动块/源码模式显原文。偶数个连续反斜杠已被转义为字面 `\`，不处理。
/// `code_spans`（容器内嵌围栏代码的行区间）内的反斜杠是代码内容，同样不处理。
pub(super) fn hard_break_subs(
    body: &str,
    block: Range,
    caret: usize,
    inlines: &[InlineNode],
    container_code: &[(usize, usize)],
) -> Vec<Sub> {
    if node_active(block, caret) {
        return Vec::new();
    }
    let mut code_spans = container_code.to_vec();
    collect_code_spans(inlines, block, &mut code_spans);
    let bytes = body.as_bytes();
    let mut out = Vec::new();
    let mut line_start = 0usize;
    for (i, &b) in bytes.iter().enumerate() {
        if b != b'\n' {
            continue;
        }
        if i > line_start && bytes[i - 1] == b'\\' {
            let mut n = 0usize;
            let mut j = i - 1;
            loop {
                n += 1;
                if j == line_start || bytes[j - 1] != b'\\' {
                    break;
                }
                j -= 1;
            }
            let in_code = code_spans.iter().any(|&(s, e)| j >= s && j < e);
            if n % 2 == 1 && !in_code {
                out.push(Sub::elide(j, j + 1));
            }
        }
        line_start = i + 1;
    }
    out
}

/// 块级替换（切片 12）：任务列表复选框（自绘方框占位）、无序列表符号 `•`、
/// 引用行首 `>` → 空格、分隔线整行消隐；标题 `#` 与围栏 ` ``` ` 同规则消隐（B7）。
/// 激活判据沿用块区间闭区间；引用块逐行判定（光标所在行显源码，其余行隐标记）。
#[allow(clippy::too_many_arguments)] // 包装层比内部多一个容器归属参数
pub(super) fn block_subs(
    kind: BlockKind,
    body: &str,
    block: Range,
    caret: usize,
    ordinal: Option<u32>,
    toc_list: bool,
    tasks: &mut Vec<TaskMark>,
    quote_depth: u8,
) -> Vec<Sub> {
    let mut out = block_subs_kind(kind.clone(), body, block, caret, ordinal, toc_list, tasks);
    // 容器内提升块（Details 头块及其子块等）：kind 不再是 BlockQuote，但正文仍带
    // 引用前缀。与 BlockQuote 同一规则逐行等长消隐 `>`（保留缩进/行高）。
    if quote_depth > 0
        && !matches!(
            kind,
            BlockKind::BlockQuote | BlockKind::Callout(_) | BlockKind::Admonition(_)
        )
    {
        out.extend(quote_line_subs(body, block, caret));
    }
    out
}

fn block_subs_kind(
    kind: BlockKind,
    body: &str,
    block: Range,
    caret: usize,
    ordinal: Option<u32>,
    toc_list: bool,
    tasks: &mut Vec<TaskMark>,
) -> Vec<Sub> {
    match kind {
        BlockKind::ListItem { task: Some(_), .. } => {
            // 标记消隐只跟光标所在行：多行项（项内含围栏/多段）不因光标落在
            // 第 3 行就把整个项打回源码。
            if line_active(body, block, caret, 0) {
                return Vec::new();
            }
            // 任务框不再用 `☐`/`☑` 字形（两者字面宽窄不同，勾选/换字族都会改几何）：
            // 标记段登记为 `TaskMark`，由调用方替换成定宽占位，方框在绘制层自绘。
            if let Some((start, _, end, done)) = task_span(body) {
                tasks.push(TaskMark { start, end, done });
            }
            Vec::new()
        }
        BlockKind::ListItem {
            ordered: true,
            depth,
            task: None,
        } => {
            // 激活（光标在标记行）→ 显源码编号，用户可直接改写 Markdown。
            if line_active(body, block, caret, 0) {
                return Vec::new();
            }
            // 续块（无标记）不编号：其缩进必然大于标记列（与 list_marker_of 同一判据）。
            let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
            if indent > usize::from(depth) * 2 + 1 {
                return Vec::new();
            }
            // 编号由文档块顺序派生（BlockKind 不含起始号）；拿不到顺序的调用方
            //（单块排版/打印）保留源码，避免把后续项错误地重置成 1。
            let Some((start, end, _, delim)) = ordered_marker(body) else {
                return Vec::new();
            };
            // 旧版目录列表：条目文本已自带层级编号，标记替换为等宽空格，
            // 只保留源码缩进层级，不再叠加有序序号。
            if toc_list {
                return vec![Sub::fill(start, end, " ".repeat(end - start))];
            }
            let Some(n) = ordinal else {
                return Vec::new();
            };
            // 编号变宽（9→10）时补前导空格到源码标记宽度，保持内容列不变；
            // 行高只由行数决定，与编号宽度无关（与「标记消隐不改行高」同一约束）。
            let digits = (end - start) - 1;
            let number = n.to_string();
            let mut fill = String::new();
            for _ in number.len()..digits {
                fill.push(' ');
            }
            fill.push_str(&number);
            fill.push(delim as char);
            vec![Sub::fill(start, end, fill)]
        }
        BlockKind::ListItem { ordered: false, .. } => {
            if line_active(body, block, caret, 0) {
                return Vec::new();
            }
            match bullet_pos(body) {
                Some(p) if toc_list => vec![Sub::fill(p, p + 1, " ")],
                Some(p) => vec![Sub::fill(p, p + 1, "•")],
                None => Vec::new(),
            }
        }
        BlockKind::BlockQuote => quote_subs(body, block, caret),
        BlockKind::Callout(c) => callout_subs(&c, body, block, caret),
        BlockKind::Admonition(ty) => admonition_subs(ty, body, block, caret),
        BlockKind::ThematicBreak => {
            if node_active(block, caret) {
                Vec::new()
            } else {
                vec![Sub::elide(0, body.len())]
            }
        }
        // 标题/围栏：非激活时隐源码标记（与列表/引用/分隔线同一 WYSIWYM 规则）。
        BlockKind::AtxHeading(level) => heading_subs(level, body, block, caret),
        BlockKind::SetextHeading(_) => setext_subs(body, block, caret),
        BlockKind::FencedCode(lang) => fenced_subs(body, block, caret, lang.as_deref()),
        // Mermaid 独立块类型：badge 渲染复用 fenced_subs 的 mermaid 分支逻辑
        BlockKind::Mermaid => fenced_subs(body, block, caret, Some("mermaid")),
        // 折叠块：标签由 inline 消隐机制去掉后，再压掉标签行的换行与块内 Markdown
        // 结构标记，让 summary / 正文以可见文本（段落）形式完整显示。
        BlockKind::Details { .. } => details_subs(body),
        _ => Vec::new(),
    }
}

/// ATX 标题：非激活时消隐缩进(≤3) + `#`×1..=6 + 其后空白。
/// 行内文本与行高不变（只去掉前缀字形），光标进入块即还原源码。
/// H4–H6 同字号，标记区改为缩进空格（2 个半角空格/级）以保留层级可辨；
/// H1–H3 仍有字号差异，保持纯消隐。
fn heading_subs(level: u8, body: &str, block: Range, caret: usize) -> Vec<Sub> {
    if node_active(block, caret) {
        return Vec::new();
    }
    let Some(end) = atx_marker_end(body).filter(|&end| end > 0) else {
        return Vec::new();
    };
    if level >= 4 {
        let indent = usize::from(level - 3) * 2;
        return vec![Sub::fill(0, end, " ".repeat(indent))];
    }
    vec![Sub::elide(0, end)]
}

/// Setext 标题：非激活时只把末行下划线（`===` / `---`）换成等长空格。
/// 不用消隐：末行纯空时排版会丢行高（光标进出会跳），空格占位保持行高与行宽。
/// 内容可跨多行（CommonMark：段落全部行 + 下划线行构成标题），除末行外的
/// 内容行一律保留，不能按「首行之后全换成空格」处理，否则中间行整段不可见。
fn setext_subs(body: &str, block: Range, caret: usize) -> Vec<Sub> {
    if node_active(block, caret) {
        return Vec::new();
    }
    let trimmed = body.trim_end_matches(['\r', '\n']);
    let Some(start) = trimmed.rfind('\n').map(|i| i + 1) else {
        return Vec::new();
    };
    if start >= body.len() {
        return Vec::new();
    }
    let n = body[start..].chars().count().max(1);
    vec![Sub::fill(start, body.len(), " ".repeat(n))]
}

/// `<details>` **头块**渲染（B3 起头块只含开标签行 + summary 行）：
/// 1) 显式消隐 `<details>` / `<summary>` / `</summary>` 裸标签（header 内的
///    `<details>` 未闭合，行内解析退化为 HtmlLiteral，不参与 collect_elide）；
/// 2) 消隐头块内全部换行，让 summary 压成单行（折叠态高度 = 一行；
///    summary 与正文已拆成兄弟块，不再需要逐行清理 Markdown 结构标记）。
///    光标进入头块或右键落光标时不恢复标签行，避免折叠几何被隐藏正文重新撑开。
fn details_subs(body: &str) -> Vec<Sub> {
    let mut out = Vec::new();
    elide_details_tag(body, "<details", &mut out);
    elide_details_tag(body, "<summary", &mut out);
    elide_details_tag(body, "</summary>", &mut out);
    for (i, b) in body.bytes().enumerate() {
        if b == b'\n' {
            out.push(Sub::elide(i, i + 1));
        }
    }
    out
}

/// 消隐 details 头块中的裸标签（`<details ...>` / `<summary ...>` / `</summary>`）。
fn elide_details_tag(body: &str, needle: &str, out: &mut Vec<Sub>) {
    let lower = body.to_ascii_lowercase();
    let mut from = 0usize;
    while let Some(i) = lower[from..].find(needle) {
        let start = from + i;
        let Some(rel) = body[start..].find('>') else {
            break;
        };
        let end = start + rel + 1;
        out.push(Sub::elide(start, end));
        from = end;
    }
}

/// ATX 标记结束位置（块相对）：CommonMark 允许 ≤3 空格缩进、`#` 后接空白或行尾。
fn atx_marker_end(body: &str) -> Option<usize> {
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    if indent > 3 {
        return None;
    }
    let bytes = body.as_bytes();
    let hashes = bytes[indent..].iter().take_while(|&&b| b == b'#').count();
    if hashes == 0 || hashes > 6 {
        return None;
    }
    let after = indent + hashes;
    if after < bytes.len() && !matches!(bytes[after], b' ' | b'\t') {
        return None;
    }
    let mut end = after;
    while end < bytes.len() && matches!(bytes[end], b' ' | b'\t') {
        end += 1;
    }
    Some(end)
}

/// 围栏代码：非激活时消隐开围栏行（含语言标记）与闭合围栏行，保留换行（行高不变）。
/// 未闭合围栏只有开围栏行需要消隐。
/// mermaid 块特殊处理：开围栏行替换为 `◈ <类型徽标>` 卡片头（调用 `veil_core::detect_type`
/// 识别 body 类型并映射到中文徽标）；空或只有 `%%` 注释的块在头下方插入一行提示。
/// 源码模式下外层不会进入本函数（`reveal_all` 短路），天然隔离。
fn fenced_subs(body: &str, block: Range, caret: usize, lang: Option<&str>) -> Vec<Sub> {
    if node_active(block, caret) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let first_end = body.find('\n').unwrap_or(body.len());
    if first_end > 0 {
        if lang.is_some_and(|l| l.eq_ignore_ascii_case("mermaid")) {
            // 去掉开/闭围栏行，拿到真正的源码 body 供 detect_type 识别
            let last_start = body.rfind('\n').map(|nl| nl + 1).unwrap_or(body.len());
            let closed = last_start > first_end && fence_line(&body[last_start..]);
            let body_mid_full = &body[first_end + 1..];
            let body_mid = if closed {
                // body_mid_full 末尾带闭合围栏行，按它在 body 中的起点切
                let fence_in_mid = last_start - (first_end + 1);
                &body_mid_full[..fence_in_mid]
            } else {
                body_mid_full
            };
            let badge = match veil_core::detect_type(body_mid) {
                Some("flowchart") => Key::MermaidFlowchart,
                Some("sequence") => Key::MermaidSequence,
                Some("class") => Key::MermaidClass,
                Some("state") => Key::MermaidState,
                Some("er") => Key::MermaidEr,
                Some("gantt") => Key::MermaidGantt,
                Some("pie") => Key::MermaidPie,
                _ => Key::MermaidUnknown,
            };
            out.push(Sub::fill(0, first_end, tf(Key::MermaidBadge, &[t(badge)])));
            // 空块提示：所有非空行都是 %% 注释 → 提示用户插入模板
            let is_empty = body_mid
                .lines()
                .map(|l| l.trim())
                .all(|l| l.is_empty() || l.starts_with("%%"));
            if is_empty {
                let insert_pos = first_end + 1;
                if insert_pos <= body.len() {
                    out.push(Sub::insert(insert_pos, t(Key::MermaidEmptyHint)));
                }
            }
        } else {
            out.push(Sub::elide(0, first_end));
        }
    }
    if let Some(nl) = body.rfind('\n') {
        let last_start = nl + 1;
        if last_start > first_end && fence_line(&body[last_start..]) {
            // 闭合围栏在末行：消隐会让纯空末行丢行高，用等长空格占位
            let n = body[last_start..].chars().count().max(1);
            out.push(Sub::fill(last_start, body.len(), " ".repeat(n)));
        }
    }
    out
}

/// 是否围栏行：≤3 空格缩进后至少 3 个同种 ``` 或 ~~~。
fn fence_line(line: &str) -> bool {
    let rest = line.trim_start_matches([' ', '\t']);
    if line.len() - rest.len() > 3 {
        return false;
    }
    let Some(&ch) = rest.as_bytes().first() else {
        return false;
    };
    (ch == b'`' || ch == b'~') && rest.as_bytes().iter().take_while(|&&b| b == ch).count() >= 3
}

/// 无序列表符号位置（块相对字节）：缩进后首个 `-` / `*` / `+`。
fn bullet_pos(body: &str) -> Option<usize> {
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    match body.as_bytes().get(indent) {
        Some(b'-') | Some(b'*') | Some(b'+') => Some(indent),
        _ => None,
    }
}

/// 有序列表标记（块相对字节）：`(数字起点, 标记终点, 源码起始编号, 分隔符)`。
/// 只认块首行行首的数字 + `.`/`)`；不含尾随空白（由调用方决定是否保留）。
fn ordered_marker(body: &str) -> Option<(usize, usize, u32, u8)> {
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    let bytes = body.as_bytes();
    let digits = bytes[indent..]
        .iter()
        .take_while(|b| b.is_ascii_digit())
        .count();
    // 与解析层一致：1–9 位数字（10 位不再视为列表标记）
    if digits == 0 || digits > 9 {
        return None;
    }
    let delim = *bytes.get(indent + digits)?;
    if delim != b'.' && delim != b')' {
        return None;
    }
    let start = body[indent..indent + digits].parse().ok()?;
    Some((indent, indent + digits + 1, start, delim))
}

/// 列表项首行标记种类：供编号派生区分「新项」与「无标记续块」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ListMarker {
    /// 无标记的列表续块（项内内容行）：不参与编号，也不打断父层计数。
    None,
    /// 无序标记（`-` / `*` / `+`）。
    Bullet,
    /// 有序标记，携带源码起始编号。
    Ordered(u32),
}

/// 列表项首行标记识别（块文本 → 标记种类）。
///
/// 用 `depth` 排除续块误判：续块内容缩进 = 项内容列，必然大于标记列
///（`depth * 2`，允许 1 列零头），因此「内容行恰好以 `2024. ` 开头」不会被当作新项。
pub(crate) fn list_marker_of(kind: &BlockKind, body: &str) -> ListMarker {
    let BlockKind::ListItem { ordered, depth, .. } = kind else {
        return ListMarker::None;
    };
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    if indent > usize::from(*depth) * 2 + 1 {
        return ListMarker::None;
    }
    if *ordered {
        ordered_marker(body).map_or(ListMarker::None, |(_, _, n, _)| ListMarker::Ordered(n))
    } else if bullet_pos(body).is_some() {
        ListMarker::Bullet
    } else {
        ListMarker::None
    }
}

/// 列表项可见内容起点（标记之后，块内字节偏移）；非列表项、续块与任务项返回 None。
/// 旧版目录列表识别用：只有「标记之后紧接一个整块链接」的项才算目录条目，
/// 任务列表（`- [ ] …`）不参与。
pub(crate) fn list_content_start(kind: &BlockKind, body: &str) -> Option<usize> {
    let BlockKind::ListItem {
        ordered,
        depth,
        task,
    } = kind
    else {
        return None;
    };
    if task.is_some() {
        return None;
    }
    let indent = body.len() - body.trim_start_matches([' ', '\t']).len();
    if indent > usize::from(*depth) * 2 + 1 {
        return None;
    }
    if *ordered {
        ordered_marker(body).map(|(_, end, _, _)| end)
    } else {
        bullet_pos(body).map(|p| p + 1)
    }
}

/// 有序列表显示编号派生（BlockId → 非激活态显示的编号）。
///
/// `BlockKind::ListItem` 不含源码起始号，排版层又必须按语义递增显示，故编号只能在
/// 文档块序列上派生。算法维护「当前各层列表」栈：
/// - 遇到更浅的层级先弹栈：子列表结束后父层继续递增；
/// - 同层同序型视为同一列表，编号 = 计数器并递增（源码写 `1.` 也显示 2./3.）；
/// - 同层换序型、或列表被非列表块打断 → 新列表，从源码首个编号重新起算；
/// - 无标记续块直接跳过（内容属于当前项，不改计数）。
pub(crate) fn ordered_list_ordinals<'a>(
    items: impl Iterator<Item = (BlockId, &'a BlockKind, ListMarker)>,
) -> HashMap<BlockId, u32> {
    struct Level {
        depth: u8,
        ordered: bool,
        next: u32,
    }
    let mut stack: Vec<Level> = Vec::new();
    let mut out = HashMap::new();
    for (id, kind, marker) in items {
        let BlockKind::ListItem { ordered, depth, .. } = kind else {
            // 非列表块结束全部列表：下一个列表必须重新从源码编号起算。
            stack.clear();
            continue;
        };
        if marker == ListMarker::None {
            continue;
        }
        let d = *depth;
        while stack.last().is_some_and(|l| l.depth > d) {
            stack.pop();
        }
        // 同层换了序型 → 新列表；同层同序型 → 同一列表继续。
        if stack
            .last()
            .is_some_and(|l| l.depth == d && l.ordered != *ordered)
        {
            stack.pop();
        }
        if !stack.last().is_some_and(|l| l.depth == d) {
            let start = match marker {
                ListMarker::Ordered(n) => n,
                _ => 1,
            };
            stack.push(Level {
                depth: d,
                ordered: *ordered,
                next: start,
            });
        }
        let level = stack.last_mut().expect("上方刚保证栈顶存在");
        if *ordered {
            out.insert(id, level.next);
            level.next = level.next.saturating_add(1);
        }
    }
    out
}

/// 有序列表编号代次：任一 (块, 编号) 变化都改变结果。
///
/// 编号是全文派生量——文首插入一项会让后续块的显示编号改变，而块文本与 BlockId
/// 都可以保持不变（增量重解析只平移）。不带此代次时布局缓存会命中陈旧编号
/// （与脚注编号代次同一因果）。按条目异或折叠，与 HashMap 迭代顺序无关。
pub(crate) fn ordered_list_epoch(ordinals: &HashMap<BlockId, u32>) -> u64 {
    let mut acc = 0u64;
    for (id, n) in ordinals {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        h = (h ^ id.0).wrapping_mul(0x0100_0000_01b3);
        h = (h ^ u64::from(*n)).wrapping_mul(0x0100_0000_01b3);
        acc ^= h.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    acc
}

/// 旧版目录列表集合代次：块进出集合会改变「列表标记是否显示」，
/// 与编号同属全文派生量，必须进入布局基础键（否则邻居变更后命中陈旧布局）。
pub(crate) fn toc_list_epoch(items: &HashSet<BlockId>) -> u64 {
    let mut acc = 0u64;
    for id in items {
        let mut h = 0xcbf2_9ce4_8422_2325u64;
        h = (h ^ id.0).wrapping_mul(0x0100_0000_01b3);
        acc ^= h.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
    acc
}

/// 引用块逐行替换：非激活行的所有层级 `>` 换成空格（保留缩进与行距），
/// 激活行显源码。REN-SWEEP-004：嵌套引用 `> > …` 的每一级标记都要消隐，
/// 级间原有空白自然形成层级缩进（引用条由 paint 按层级补画）。
fn quote_line_subs(body: &str, block: Range, caret: usize) -> Vec<Sub> {
    // 块外（含 usize::MAX 无光标）→ 全部行隐标记
    let c = if block.start <= caret && caret <= block.end {
        caret - block.start
    } else {
        usize::MAX
    };
    let mut out = Vec::new();
    let mut off = 0;
    for line in body.split_inclusive('\n') {
        let visible_end = off + line.trim_end_matches('\n').len();
        if !(off <= c && c <= visible_end) {
            let mut search = 0usize;
            while let Some(p) = quote_marker_pos(&line[search..]) {
                let abs = search + p;
                out.push(Sub::fill(off + abs, off + abs + 1, " "));
                search = abs + 1;
            }
        }
        off += line.len();
    }
    out
}

/// 引用行首 `>` 位置（缩进之后）；与内核识别规则一致。
pub(super) fn quote_marker_pos(line: &str) -> Option<usize> {
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    (line.as_bytes().get(indent) == Some(&b'>')).then_some(indent)
}

/// 普通引用块：逐行消隐 `>`；首行若形如 `[!XXX]`（未配置的 Callout 类型）也一并
/// 消隐——未知类型回退普通引用块时不得露出裸标记文本。
fn quote_subs(body: &str, block: Range, caret: usize) -> Vec<Sub> {
    let mut out = quote_line_subs(body, block, caret);
    if let Some((start, end)) = admonition_marker(body) {
        if !line_active(body, block, caret, 0) {
            out.push(Sub::fill(start, end, ""));
        }
    }
    out
}

/// 自定义 Callout：沿用引用块的 `>` 消隐，首行 `[!NAME]` 替换为配置标签。
fn callout_subs(c: &veil_core::Callout, body: &str, block: Range, caret: usize) -> Vec<Sub> {
    let mut out = quote_line_subs(body, block, caret);
    if line_active(body, block, caret, 0) {
        return out;
    }
    if let Some((start, end)) = admonition_marker(body) {
        out.push(Sub::fill(start, end, &c.label));
    }
    out
}

/// caret 是否落在块内第 `line_idx` 行（含行尾换行前）。
fn line_active(body: &str, block: Range, caret: usize, line_idx: usize) -> bool {
    if !(block.start <= caret && caret <= block.end) {
        return false;
    }
    let rel = caret - block.start;
    let mut off = 0usize;
    for (i, line) in body.split_inclusive('\n').enumerate() {
        let visible_end = off + line.trim_end_matches('\n').len();
        if i == line_idx {
            return off <= rel && rel <= visible_end;
        }
        off += line.len();
    }
    false
}

/// 容器内嵌套块标记的递归排版（REN-SWEEP-002）。
///
/// 引用/提示/自定义 Callout/列表项在块解析里仍是「一个容器块」，这里按行剥掉
/// 容器前缀后**递归识别嵌套块语法**，把标记替换成对应块类型的视觉形式：
/// - 无序列表 → `•`；任务列表 → 自绘方框占位（原缩进保留为层级）
/// - 围栏代码 → 消隐围栏行（含换行），内容行登记为等宽代码区间
/// - `<details>`/`<summary>` 裸标签 → 消隐，正文按普通段落行内语法排版
/// - 独立 `<hr>` 行 → 整行消隐（与块级分隔线一致）
/// - 嵌套 `>` → 由 [`quote_line_subs`] 逐级消隐
///
/// 返回 `(替换段, 代码样式区间)`，均为块相对 doc 坐标。激活行（WYSIWYM）显源码。
pub(super) fn container_nested_subs(
    kind: &BlockKind,
    body: &str,
    block: Range,
    caret: usize,
    tasks: &mut Vec<TaskMark>,
) -> (Vec<Sub>, Vec<(usize, usize)>) {
    let quote_like = matches!(
        kind,
        BlockKind::BlockQuote | BlockKind::Callout(_) | BlockKind::Admonition(_)
    );
    let list_like = matches!(kind, BlockKind::ListItem { .. });
    if !quote_like && !list_like {
        return (Vec::new(), Vec::new());
    }
    let mut subs = Vec::new();
    let mut code = Vec::new();
    let mut off = 0usize;
    let mut in_fence: Option<u8> = None;
    for (idx, line) in body.split_inclusive('\n').enumerate() {
        let visible_end = off + line.trim_end_matches('\n').len();
        // 逐行 Reveal：标记消隐范围 = 光标所在行，而不是整个容器块。
        // 列表项可以很长（真实语料里一个项装十几个围栏），块级激活会把整段
        // 项内容连同围栏标记一起打回源码，屏幕上就是「一堆 ``` 和灰块」；
        // 引用/提示块一直就是这个口径（`line_active`）。
        let active = line_active(body, block, caret, idx);
        // 列表项首行标记由 `block_subs` 处理，避免重复替换。
        if list_like && idx == 0 {
            off += line.len();
            continue;
        }
        // 内容起点：引用类跳过全部 `>` 标记（已被 quote_line_subs 换成空格）；
        // 列表续行同样剥掉嵌套引用标记（列表项没有 quote_line_subs），
        // 缩进只影响视觉层级，不参与后续语法识别。
        let content_off = if quote_like {
            let mut s = 0usize;
            while let Some(p) = quote_marker_pos(&line[s..]) {
                s += p + 1;
            }
            s
        } else {
            let mut s = line.len() - line.trim_start_matches([' ', '\t']).len();
            if in_fence.is_none() {
                while let Some(p) = quote_marker_pos(&line[s..]) {
                    if !active {
                        subs.push(Sub::fill(off + s + p, off + s + p + 1, " "));
                    }
                    s += p + 1;
                }
            }
            s
        };
        let content = line.get(content_off..).unwrap_or("");
        if let Some(ch) = in_fence {
            if is_fence_close(content, ch) {
                in_fence = None;
                if !active {
                    subs.push(Sub::elide(off, off + line.len()));
                }
            } else if !active {
                code.push((off + content_off, visible_end));
            }
        } else if let Some(ch) = fence_open_char(content) {
            in_fence = Some(ch);
            if !active {
                subs.push(Sub::elide(off, off + line.len()));
            }
        } else if !active {
            if is_html_hr_content(content) {
                // 嵌套分隔线：整行消隐（paint 只在块级画分隔线）。
                subs.push(Sub::elide(off, off + line.len()));
            } else {
                elide_nested_details_tags(line, off, &mut subs);
                nested_list_marker_subs(content, off + content_off, &mut subs, tasks);
            }
        }
        off += line.len();
    }
    (subs, code)
}

/// 围栏行（≤3 空格缩进）返回围栏字符，用于进入嵌套代码态。
pub(super) fn fence_open_char(line: &str) -> Option<u8> {
    if !fence_line(line) {
        return None;
    }
    line.trim_start_matches([' ', '\t'])
        .as_bytes()
        .first()
        .copied()
        .filter(|b| *b == b'`' || *b == b'~')
}

/// 嵌套围栏闭合行：同字符、≥3 个、其后只有空白。
pub(super) fn is_fence_close(line: &str, ch: u8) -> bool {
    let rest = line.trim_start_matches([' ', '\t']);
    let run = rest.as_bytes().iter().take_while(|&&b| b == ch).count();
    run >= 3 && rest[run..].trim().is_empty()
}

/// 独立成行的 `<hr>` / `<hr/>`（大小写不敏感、仅空白围绕）。
fn is_html_hr_content(content: &str) -> bool {
    let lower = content.trim().to_ascii_lowercase();
    let Some(rest) = lower.strip_prefix("<hr") else {
        return false;
    };
    let Some(rest) = rest.trim().strip_suffix('>') else {
        return false;
    };
    let rest = rest.trim();
    rest.strip_suffix('/').unwrap_or(rest).trim().is_empty()
}

/// 消隐容器行内的 `<details>` / `</details>` / `<summary>` / `</summary>` 裸标签。
fn elide_nested_details_tags(line: &str, off: usize, out: &mut Vec<Sub>) {
    let lower = line.to_ascii_lowercase();
    for needle in ["</details>", "</summary>", "<details", "<summary"] {
        let mut from = 0usize;
        while let Some(i) = lower[from..].find(needle) {
            let start = from + i;
            let Some(rel) = line[start..].find('>') else {
                break;
            };
            let end = start + rel + 1;
            out.push(Sub::elide(off + start, off + end));
            from = end;
        }
    }
}

/// 容器内嵌套列表标记：任务框 → 登记自绘方框，无序 → `•`；有序保留源码编号。
fn nested_list_marker_subs(
    content: &str,
    base: usize,
    out: &mut Vec<Sub>,
    tasks: &mut Vec<TaskMark>,
) {
    if let Some((start, _, end, done)) = task_span(content) {
        tasks.push(TaskMark {
            start: base + start,
            end: base + end,
            done,
        });
        return;
    }
    if let Some(p) = bullet_pos(content) {
        out.push(Sub::fill(base + p, base + p + 1, "•"));
    }
}

/// Admonition 提示块：沿用引用块的逐行 `>` 消隐，并把首行 `[!TYPE]` 标记
/// 整体替换为可读标签（`Note`/`Tip`/…）。首行激活时保留源码，便于编辑标记。
fn admonition_subs(
    ty: veil_core::AdmonitionType,
    body: &str,
    block: Range,
    caret: usize,
) -> Vec<Sub> {
    let mut out = quote_line_subs(body, block, caret);
    // 首行激活（caret 落在首行内）→ 显示源码标记，不做替换
    if line_active(body, block, caret, 0) {
        return out;
    }
    if let Some((start, end)) = admonition_marker(body) {
        out.push(Sub::fill(start, end, admonition_label(ty)));
    }
    out
}

/// 内置 Callout（GFM Admonition）标签：词条键化后与旧 `AdmonitionType::label()` 逐字一致。
fn admonition_label(ty: veil_core::AdmonitionType) -> &'static str {
    use veil_core::AdmonitionType;
    t(match ty {
        AdmonitionType::Note => Key::CalloutNote,
        AdmonitionType::Tip => Key::CalloutTip,
        AdmonitionType::Important => Key::CalloutImportant,
        AdmonitionType::Warning => Key::CalloutWarning,
        AdmonitionType::Caution => Key::CalloutCaution,
    })
}

/// 首行 `> [!TYPE]` 标记的块相对字节区间 `[start, end)`。
/// 返回 `end` = `]` 之后一字节；标签内容不校验（类由调用方给定）。
fn admonition_marker(body: &str) -> Option<(usize, usize)> {
    let line = body.split_inclusive('\n').next()?;
    let b = line.as_bytes();
    let indent = line.len() - line.trim_start_matches([' ', '\t']).len();
    if b.get(indent) != Some(&b'>') {
        return None;
    }
    let mut i = indent + 1;
    while matches!(b.get(i), Some(b' ' | b'\t')) {
        i += 1;
    }
    if b.get(i) != Some(&b'[') || b.get(i + 1) != Some(&b'!') {
        return None;
    }
    let close = line[i..].find(']')? + i;
    Some((i, close + 1))
}
