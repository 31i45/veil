use crate::buffer::Buffer;
use crate::syntax::model::BlockKind;

use super::container::strip_containers;
use super::frontmatter::math_marker;
use super::scan::{
    atx_level, col_to_byte, fence_close, fence_open, indent_info, interrupts_paragraph,
    is_thematic_break, line_text,
};

// ===== 列表项 / 引用块 / 分隔线 =====
//
// v0 取舍（逐条钉在测试上）：
// - 列表项（0c P0-3 区域扫描）：标记后须为空白或行尾（`-tag` 非列表，`---` 归分隔线）。
//   有序标记为 1–9 位数字 + `.`/`)`。块起始标记要求缩进 ≤3（Ex 289，4+ 属缩进代码）。
//   内容列 = 缩进 + 标记宽 W + 空白数 N（N ≥ 5 或空内容时取 W+1）；续行缩进 ≥ 内容列
//   并入项；项间/项内空行不终止列表（宽松列表）；段落可无缩进懒续行（不可跨空行、
//   不可遇可打断段落者）。`depth` = 缩进字节 / 2 上限 8（视觉深度；结构嵌套由栈判定）。
// - 引用块：连续 `>` 行 + 段落懒续行合为一块，空行终止；`>` 标记要求缩进 ≤3（Ex 231）。
// - 分隔线：`-` / `*` / `_` 同字符 ≥ 3，其间只允许空白；段落续行位置的
//   `=+`/`-+` 归 setext 下划线（见 `setext_underline`），块起始恒为分隔线。

/// 列表标记几何。
pub(crate) struct ListMark {
    pub ordered: bool,
    /// 视觉深度 = 缩进列 / 2（上限 8）；结构嵌套由区域扫描器的栈判定。
    pub depth: u8,
    /// 首行内容实际起点（inline 解析 / 任务复选框定位用）。
    pub content_start: usize,
    /// 前导空白列宽（tab 按 4 列制表位展开；缩进合法性/嵌套判定用）。
    pub indent_cols: usize,
    /// 标记后空白字节数 N。
    pub n_spaces: usize,
    /// 内容列 = 缩进列 + 标记宽 W + N 列；N ≥ 5 或空内容时取 W+1（CommonMark §5.2）。
    pub content_col: usize,
    /// 标记字节：`-`/`*`/`+` 或有序分隔符 `.`/`)`（列表分组签名用）。
    pub marker: u8,
    /// 有序标记起始号（段落打断要求 == 1，Example 304）。
    pub start: u32,
    /// 标记后仅有空白：块起始合法（Ex 278），但不打断段落（Ex 285）。
    pub blank_content: bool,
}

/// 识别行首列表标记；非列表返回 None。`text` 可为整行（含行尾换行）。
pub(crate) fn list_mark(text: &str) -> Option<ListMark> {
    let (indent_cols, indent) = indent_info(text);
    let b = text.as_bytes();
    let (ordered, marker, marker_len, start) = match b.get(indent)? {
        &c @ (b'-' | b'*' | b'+') => (false, c, 1, 0),
        d if d.is_ascii_digit() => {
            let digits = b[indent..]
                .iter()
                .take_while(|x| x.is_ascii_digit())
                .count();
            if digits > 9 {
                return None;
            }
            match b.get(indent + digits) {
                Some(&delim @ (b'.' | b')')) => {
                    let start = text[indent..indent + digits].parse().ok()?;
                    (true, delim, digits + 1, start)
                }
                _ => return None,
            }
        }
        _ => return None,
    };
    let after = indent + marker_len;
    // 标记后空白：字节数与列数分开记（tab 按 4 列制表位推进）
    let mut n_spaces = 0usize;
    let mut n_cols = 0usize;
    let mut col = indent_cols + marker_len;
    while let Some(&c) = b.get(after + n_spaces) {
        match c {
            b' ' => {
                col += 1;
                n_cols += 1;
            }
            b'\t' => {
                let adv = 4 - col % 4;
                col += adv;
                n_cols += adv;
            }
            _ => break,
        }
        n_spaces += 1;
    }
    let blank_content = matches!(b.get(after + n_spaces), None | Some(b'\n') | Some(b'\r'));
    if n_spaces == 0 && !blank_content {
        return None; // 标记后非空白：`-tag` / `1.x`
    }
    let content_col = if blank_content || n_cols >= 5 {
        indent_cols + marker_len + 1
    } else {
        indent_cols + marker_len + n_cols
    };
    Some(ListMark {
        ordered,
        depth: (indent_cols / 2).min(8) as u8,
        content_start: after + n_spaces,
        indent_cols,
        n_spaces,
        content_col,
        marker,
        start,
        blank_content,
    })
}

/// 列表分组签名（0c P0-3）：(是否有序, 标记字节)。仅块起始标记（缩进 ≤3）有签名；
/// 续块首行（无合法标记）返回 None——调用方据此令续块随前项归并。
pub fn list_signature(line: &str) -> Option<(bool, u8)> {
    let m = list_mark(line)?;
    (m.indent_cols <= 3).then_some((m.ordered, m.marker))
}

/// GFM 任务列表复选框（P3-5）：`- [ ]` / `- [x]` / `- [X]`（有序标记同）。
/// 复选框须紧随列表标记空白（内容起点处），其后须为空白或行尾（`- [x]tag` 不算）。
/// 返回 `(标记起点 = 缩进起, 状态字符偏移, 复选框区间终点 = 内容起点, 勾选态)`。
pub fn task_span(text: &str) -> Option<(usize, usize, usize, bool)> {
    let m = list_mark(text)?;
    // 复选框须紧随标记后的单个空白（v0 严格：`-  [x]` 双空格不算）
    if m.n_spaces != 1 {
        return None;
    }
    let b = text.as_bytes();
    let i = m.content_start;
    if b.get(i) != Some(&b'[') {
        return None;
    }
    let done = match b.get(i + 1)? {
        b' ' => false,
        b'x' | b'X' => true,
        _ => return None,
    };
    if b.get(i + 2) != Some(&b']') {
        return None;
    }
    // 复选框后须为空白或行尾；空白并入复选框区间（视图折叠为 ☐/☑ 后不留双空格）
    let end = match b.get(i + 3) {
        Some(b' ') | Some(b'\t') => i + 4,
        None | Some(b'\n') | Some(b'\r') => i + 3,
        _ => return None,
    };
    let indent = text.len() - text.trim_start_matches([' ', '\t']).len();
    Some((indent, i + 1, end, done))
}

/// 列表区域扫描（0c P0-3）：从首个标记行起，产出整片列表的块序列。
/// 栈存开放项的内容列；标记行弹栈至内容列 ≤ 缩进，再验 indent-col ≤ 3（栈空则
/// indent ≤ 3）决定归属层级；内容行并入归属项当前块（跨内层闭合的外层续行产新续块，
/// 继承归属项签名）；空行暂存不终止，但永久闭合尚无内容的项（Ex 280）；懒续行仅续
/// 段落且不跨空行；项内围栏吞咽含空行（v0 规则：闭合围栏任意缩进）。
pub(super) fn scan_list_region(
    buf: &Buffer,
    start: usize,
    total: usize,
) -> (Vec<(BlockKind, usize, usize)>, usize) {
    /// 开放项：内容列 + 项身份 + 续块继承所需的签名信息
    struct OpenItem {
        col: usize,
        id: usize,
        ordered: bool,
        depth: u8,
        /// 是否已有内容（非空首行内容 / 子项 / 续行内容）。
        /// 空行永久闭合无内容的项（cmark：空行仅匹配已有子块的项，Ex 280）。
        has_content: bool,
    }
    let mut blocks: Vec<(BlockKind, usize, usize)> = Vec::new();
    let mut stack: Vec<OpenItem> = Vec::new();
    let mut next_id = 0usize;
    let mut cur = 0usize; // 当前生长块下标（首行必开项，恒定有效）
    let mut cur_item = usize::MAX;
    let mut cur_para = false;
    // 项内围栏：(字符, 长度)；闭合须同字符且长度 ≥ 开围栏。
    let mut in_fence: Option<(u8, usize)> = None;
    let mut pending_blanks = 0usize;
    let mut i = start;

    while i < total {
        let l = line_text(buf, i);
        if let Some((ch, len)) = in_fence {
            blocks[cur].2 = i + 1;
            if fence_close(l.trim_start(), ch, len) {
                in_fence = None;
            }
            i += 1;
            continue;
        }
        if l.trim().is_empty() {
            pending_blanks += 1;
            cur_para = false; // 空行闭合段落：懒续行不跨空行
                              // 空行永久闭合无内容的项（Ex 280：`-\n\n  foo` → 列表外段落）
            while stack.last().is_some_and(|t| !t.has_content) {
                stack.pop();
            }
            i += 1;
            continue;
        }
        let (indent, _) = indent_info(&l);
        // 试弹栈：内容列 > 本行缩进的项对本行闭合（懒续行命中时不提交）
        let mut popped_len = stack.len();
        while popped_len > 0 && stack[popped_len - 1].col > indent {
            popped_len -= 1;
        }
        // 分隔线优先于列表标记（cmark 判定序）：够不着任何开放项且缩进 ≤3 →
        // 顶层分隔线，区域终止（Example 60）；达到某开放项 → 落入内容分支
        // （hr 入项，Example 61 同型）。
        let thematic = is_thematic_break(l.trim_start());
        if thematic && popped_len == 0 && indent <= 3 {
            break;
        }
        if !thematic {
            if let Some(m) = list_mark(&l) {
                let valid = match stack.get(popped_len.wrapping_sub(1)) {
                    _ if popped_len == 0 => indent <= 3,
                    _ => indent - stack[popped_len - 1].col <= 3,
                };
                // 接受规则（对齐 cmark 的「last matched ≠ 段落」判定，Ex 302/312 实测）：
                // - 弹栈（缩进够不着当前项）：当前项及其段落已被反缩进闭合，标记自由
                //   开项——起始号非 1 / 空内容亦可（Ex 302 `3) baz` 开新列表）；
                // - 未弹栈且当前块为开放段落：适用段落打断规则——内容非空且（无序或
                //   起始号为 1）（Ex 285/304 的区域内形态；缩进合法性已由 valid 保证，
                //   此处不再要求绝对缩进 ≤3——嵌套标记缩进可 >3，Ex 307）。
                let accept = valid
                    && (popped_len < stack.len()
                        || !cur_para
                        || (!m.blank_content && (!m.ordered || m.start == 1)));
                if accept {
                    stack.truncate(popped_len);
                    // 子项入栈即父项内容（父项不再是「无内容项」，空行不再闭合它）
                    if let Some(parent) = stack.last_mut() {
                        parent.has_content = true;
                    }
                    let kind = BlockKind::ListItem {
                        ordered: m.ordered,
                        depth: m.depth,
                        task: task_span(&l).map(|(_, _, _, done)| done),
                    };
                    blocks.push((kind, i, i + 1));
                    let id = next_id;
                    next_id += 1;
                    stack.push(OpenItem {
                        col: m.content_col,
                        id,
                        ordered: m.ordered,
                        depth: m.depth,
                        has_content: !m.blank_content,
                    });
                    cur = blocks.len() - 1;
                    cur_item = id;
                    pending_blanks = 0;
                    let (para, fence) = classify_content(&l[m.content_start..]);
                    cur_para = para;
                    in_fence = fence;
                    i += 1;
                    continue;
                }
                // 不能打断段落的标记行 → 懒续为段落文本（落入下方懒续分支）
            }
        }
        if popped_len > 0 {
            // 内容行：并入归属项（indent ≥ 内容列由弹栈不变量保证）
            let (owner_id, owner_ordered, owner_depth, owner_col) = {
                let top = &stack[popped_len - 1];
                (top.id, top.ordered, top.depth, top.col)
            };
            stack.truncate(popped_len);
            stack[popped_len - 1].has_content = true; // 内容行即归属项内容
            if cur_item == owner_id {
                blocks[cur].2 = i + 1; // 延伸覆盖暂存空行
            } else {
                // 外层续块：内层已闭合，归属外层项（无标记无任务框）
                blocks.push((
                    BlockKind::ListItem {
                        ordered: owner_ordered,
                        depth: owner_depth,
                        task: None,
                    },
                    i,
                    i + 1,
                ));
                cur = blocks.len() - 1;
                cur_item = owner_id;
            }
            pending_blanks = 0;
            // 内容列按列计，切片前映射回字节（tab 跨越内容列时取 tab 之后）
            let (para, fence) = classify_content(&l[col_to_byte(&l, owner_col)..]);
            cur_para = para;
            in_fence = fence;
            i += 1;
            continue;
        }
        // 缩进够不着任何开放项：懒续行（不弹栈，项保持开放）
        if pending_blanks == 0 && cur_para && !interrupts_paragraph(&l) {
            blocks[cur].2 = i + 1;
            i += 1;
            continue;
        }
        break; // 区域终止（试弹栈作废）
    }
    (blocks, i - start)
}

/// 项内容分类（懒续行/围栏吞咽判定）：(是否段落, 开启的围栏 (字符, 长度))。
/// 容器性内容（ATX/围栏/数学/分隔线/引用/嵌套标记）均非段落。
fn classify_content(content: &str) -> (bool, Option<(u8, usize)>) {
    let t = content.trim_start();
    if t.trim().is_empty() {
        return (false, None);
    }
    if let Some((ch, len, _)) = fence_open(t) {
        return (false, Some((ch, len)));
    }
    if atx_level(t).is_some() || math_marker(content.trim()).is_some() || is_thematic_break(t) {
        return (false, None);
    }
    // 容器性内容按最内层判定：`> Blockquote` 的最内层是段落，后续无 `>` 的懒续行
    // 仍可续段落（Example 292/293）；`> ``` ` 等最内层为围栏则非段落。
    if t.starts_with('>') || list_mark(content).is_some() {
        let inner = strip_containers(content);
        if inner.len() == content.len() {
            return (false, None); // 防御：未剥动时按容器处理，避免递归
        }
        return classify_content(inner);
    }
    (true, None)
}
