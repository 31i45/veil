//! 断行/禁则/探针：悬挂标点、CJK 间距胶水、成形后断行违例探测。
//! 禁则表真值仍在 `view::linebreak`，本文件只做排版期应用与探测。

use super::*;

use crate::view::linebreak as kinsoku;
#[cfg(test)]
pub(crate) use crate::view::linebreak::{LINE_END_FORBIDDEN, LINE_START_FORBIDDEN};

/// 行尾可悬挂标点（闭标点，墨形偏全角框左半）：满行时光栅右移半字宽，
/// 墨缘对齐版心右缘、标点凸出（悬挂式 v0）。居中墨形的省略号/破折号不在此列。
fn hangable_end(ch: char) -> bool {
    matches!(
        ch,
        '\u{3002}'
            | '\u{3001}'
            | '\u{FF0C}'
            | '\u{FF0E}'
            | '\u{FF1B}'
            | '\u{FF1A}'
            | '\u{FF1F}'
            | '\u{FF01}'
            | '\u{FF09}'
            | '\u{3011}'
            | '\u{300B}'
            | '\u{300D}'
            | '\u{300F}'
            | '\u{201D}'
            | '\u{2019}'
    )
}

/// 满行末字悬挂判定：返回 (右移量, 目标字形下标)。
/// 仅当行基本排满（行宽与版心差 ≤ 0.25 字号）、最右字形恰为单个可悬挂闭标点、
/// 且其 advance 右缘即行宽时生效；RTL 行与无定宽 buffer（preedit）不悬挂。
pub(super) fn hang_shift(
    run: &cosmic_text::LayoutRun,
    width_opt: Option<f32>,
) -> (f32, Option<usize>) {
    let Some(width) = width_opt else {
        return (0.0, None);
    };
    if run.rtl {
        return (0.0, None);
    }
    let Some((i, g)) = run
        .glyphs
        .iter()
        .enumerate()
        .max_by(|a, b| (a.1.x + a.1.w).total_cmp(&(b.1.x + b.1.w)))
    else {
        return (0.0, None);
    };
    let tol = g.font_size * 0.25;
    if (width - run.line_w).abs() > tol || (g.x + g.w - run.line_w).abs() > tol {
        return (0.0, None); // 未排满/超宽词/末字形右缘异常：不悬挂
    }
    let cluster = &run.text[g.start..g.end];
    let mut it = cluster.chars();
    let (Some(c), None) = (it.next(), it.next()) else {
        return (0.0, None);
    };
    if !hangable_end(c) {
        return (0.0, None);
    }
    (g.w * 0.5, Some(i))
}

/// CJK 字符判定：覆盖中日韩统一表意文字、韩文音节、平假名/片假名、
/// 全角标点/字母（Halfwidth & Fullwidth Forms）及 CJK 符号与标点。
/// v0 近似（不覆盖 Extension B-F 等生僻区；命中不到只是不加间距，不会崩）。
pub(super) fn is_cjk(ch: char) -> bool {
    let cp = ch as u32;
    (0x4E00..=0x9FFF).contains(&cp)
        || (0x3400..=0x4DBF).contains(&cp)
        || (0xAC00..=0xD7AF).contains(&cp)
        || (0x3040..=0x309F).contains(&cp)
        || (0x30A0..=0x30FF).contains(&cp)
        || (0xF900..=0xFAFF).contains(&cp)
        || (0x3000..=0x303F).contains(&cp)
        || (0xFF00..=0xFFEF).contains(&cp)
}

/// 边界跳过：已存在空白/换行/全角空格 → 不再加间距。
fn cjk_boundary_skip(prev: char, next: char) -> bool {
    prev.is_whitespace()
        || next.is_whitespace()
        || prev == '\n'
        || next == '\n'
        || prev == '\r'
        || next == '\r'
        || (prev as u32) == 0x3000
        || (next as u32) == 0x3000
}

/// kinsoku 胶水字符 = 左粘 ∪ 右粘（判定与禁则表同源于 `view::linebreak`）。
/// 已知简化：fallback 字体链中 WJ 有约 1.3px 的零墨 advance（非 tofu），
/// 每个粘连点带来发丝级缝隙；`word_joiner_adds_no_advance` 守住 tofu 退化。
fn is_glue_punct(ch: char) -> bool {
    kinsoku::glue_before(ch) || kinsoku::glue_after(ch)
}

/// 中文排版替换表 v0 = kinsoku 胶水段 + 中西文自动间距。
/// 两趟产出互不重叠（间距在胶水字符两侧一律不注入），from_spans 可直接归并。
/// 被包含在 elide/占位区的 sub 会被 from_spans 丢弃，
/// 无需显式过滤（代码块、图片占位、行内公式标记都已在前一步进替换表）。
/// 例外：`elided` 须显式过滤——单字符消隐段（如 Link 的 `[`）与同区间的间距 fill
/// 在 from_spans 中同起点「长者优先」，fill 会胜出并把已消隐的标记重新画出来。
pub(super) fn build_typo_subs(
    body: &str,
    code_spans: &[(usize, usize)],
    elided: &[(usize, usize)],
) -> Vec<Sub> {
    let mut subs = Vec::new();
    // 第一趟：kinsoku 胶水段。左粘字符前插 WJ（文首/硬行首无需，与换行粘连本就无断点）、
    // 右粘字符后插 WJ（行尾同理）；WJ×/×WJ 禁断使 run 内不断、与相邻字不断。
    for g in kinsoku::glue_spans(body) {
        subs.push(Sub::fill(g.start, g.end, g.fill));
    }
    // 第二趟：CJK↔ASCII 边界间距——把「另一侧的首字符」替换为「空格+原字符」，
    // 让 OffsetMap 自动吸收新增字节。胶水字符两侧跳过（省略号/破折号是中文标点，
    // 不加间距；也避免与第一趟的 sub 撞区间）。
    let mut it = body.char_indices().peekable();
    while let Some((_i, ch)) = it.next() {
        let Some(&(j, next)) = it.peek() else { break };
        if is_glue_punct(ch) || is_glue_punct(next) {
            continue;
        }
        // 行内代码 span（含两端反引号）内永不插间距：内容里的 CJK↔ASCII 边界
        // 必须保持源码原样；而两端反引号标记处于消隐区间，若在此生成 fill，会与
        // elide 同起点竞争并被优先采纳（fill 胜 elide），把反引号重新画出来。
        if code_spans.iter().any(|&(s, e)| (s..e).contains(&j)) {
            continue;
        }
        // 被消隐的字符不参与间距：它不会出现在排版文本里，注入空格只会在
        // from_spans 中与消隐段争同一起点（fill 胜 elide），把标记残片画出来。
        if elided.iter().any(|&(s, e)| s <= j && j < e) {
            continue;
        }
        if cjk_boundary_skip(ch, next) {
            continue;
        }
        if is_cjk(ch) == is_cjk(next) {
            continue;
        }
        let nl = next.len_utf8();
        subs.push(Sub::fill(j, j + nl, format!(" {next}")));
    }
    subs
}

/// 真机断行探针：仅在 `VEIL_BREAK_PROBE` 设置时输出行首/行尾禁则违规。
/// 走 stderr（`2> probe.txt` 收集），默认路径只读一次环境变量，无逐块开销。
/// 用途：C2 归因——区分「胶水集合不全」与「断行器绕过断点」。
/// `include_hard=true` 用于表格单元格：单元格折行由本地显式换行实现，
/// 所有视觉行边界都应检查（仍排除首行首、末行尾）。
pub(crate) fn probe_break_violations(buffer: &Buffer, include_hard: bool) {
    use std::sync::OnceLock;
    static ENABLED: OnceLock<bool> = OnceLock::new();
    if !*ENABLED.get_or_init(|| std::env::var_os("VEIL_BREAK_PROBE").is_some()) {
        return;
    }
    let runs: Vec<_> = buffer.layout_runs().collect();
    const WJ: char = '\u{2060}';
    let run_head = |run: &cosmic_text::LayoutRun| -> Option<char> {
        run.glyphs
            .first()
            .and_then(|g| run.text.get(g.start..g.end))
            .and_then(|s| s.chars().next())
    };
    let run_tail = |run: &cosmic_text::LayoutRun| -> Option<char> {
        run.glyphs
            .last()
            .and_then(|g| run.text.get(g.start..g.end))
            .and_then(|s| s.chars().last())
    };
    let visible = |c: char| c != WJ && !c.is_whitespace() && c != '\n' && c != '\r';
    // 行内图片/公式用 NBSP 占位（唯一 NBSP 来源，见上方 Sub::fill）。
    // 占位符本身不可见，但它是视觉行首/行尾的合法对象：其后的标点不属于「行首禁则」，
    // 否则会把 "…行内公式$E=mc^2$，块级公式…" 的逗号误报成行首（真机已确认视觉正确）。
    let starts_with_placeholder = |run: &cosmic_text::LayoutRun| {
        run.glyphs
            .first()
            .and_then(|g| run.text.get(g.start..g.end))
            .is_some_and(|s| s.starts_with('\u{A0}'))
    };
    let ends_with_placeholder = |run: &cosmic_text::LayoutRun| {
        run.glyphs
            .last()
            .and_then(|g| run.text.get(g.start..g.end))
            .is_some_and(|s| s.ends_with('\u{A0}'))
    };
    for (i, run) in runs.iter().enumerate() {
        let wrapped_start = if include_hard {
            i > 0
        } else {
            i > 0 && runs[i - 1].line_i == run.line_i
        };
        let wrapped_end = if include_hard {
            i + 1 < runs.len()
        } else {
            runs.get(i + 1)
                .is_some_and(|next| next.line_i == run.line_i)
        };
        // 胶水保护的两种形态：
        // 1) 本 run 以 WJ 开头→断行点在 WJ 之前（cosmic 正确遵守 WJ 规则）
        // 2) 前一 run 以 WJ 结尾→断行点在 WJ 之后（cosmic 违反 WJ，但 WJ 已阻止
        //    在禁则字符之前断行）
        // 两种情况都不应判为禁则违规。
        let prev_tail_is_wj = i > 0 && run_tail(&runs[i - 1]) == Some(WJ);
        let next_head_is_wj = runs
            .get(i + 1)
            .is_some_and(|next| run_head(next) == Some(WJ));
        let skip_first = run_head(run) == Some(WJ)
            || prev_tail_is_wj
            || starts_with_placeholder(run)
            || (i > 0 && ends_with_placeholder(&runs[i - 1]));
        let skip_last = run_tail(run) == Some(WJ) || next_head_is_wj;
        let first = run
            .glyphs
            .iter()
            .find_map(|g| run.text.get(g.start..g.end)?.chars().find(|&c| visible(c)));
        let last = run.glyphs.iter().rev().find_map(|g| {
            run.text
                .get(g.start..g.end)?
                .chars()
                .rev()
                .find(|&c| visible(c))
        });
        if let Some(c) = first {
            if wrapped_start && !skip_first && kinsoku::forbidden_line_start(c) {
                eprintln!(
                    "[break-probe] 行首禁则违规 line={} char={c:?} text={:?}",
                    run.line_i, run.text
                );
            }
        }
        if let Some(c) = last {
            if wrapped_end && !skip_last && kinsoku::forbidden_line_end(c) {
                eprintln!(
                    "[break-probe] 行尾禁则违规 line={} char={c:?} text={:?}",
                    run.line_i, run.text
                );
            }
        }
    }
}
