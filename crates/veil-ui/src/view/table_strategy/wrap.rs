//! 折行与占位预处理：公式/图片 NBSP 占位、`<br>` 换行、单元格排版输入装配。
//! 只改写可见文本与坐标，不做成形；禁则折行在 `table_view`。

use super::*;

use crate::view::layout::cell_style_spans;

/// 把单元格可见文本中的公式区间替换为 NBSP 占位（个数 = ceil(图宽 / NBSP 宽)），
/// 并同步重映射已生成的图片占位。返回 (占位后文本, 公式占位段)。
fn math_placeholders(
    text: &str,
    maths: &[CellMath],
    nbsp_w: f32,
    images: &mut [PendingImg],
) -> (String, Vec<PendingMath>) {
    let mut out = String::with_capacity(text.len() + maths.len() * 8);
    let mut pending = Vec::with_capacity(maths.len());
    let mut replacements = Vec::with_capacity(maths.len());
    let mut cursor = 0usize;
    let mut sorted: Vec<&CellMath> = maths.iter().collect();
    sorted.sort_by_key(|m| (m.range.start, m.range.end));
    for m in sorted {
        let (s, e) = (m.range.start.min(text.len()), m.range.end.min(text.len()));
        if s < cursor || e <= s {
            continue; // 防御：区间须有序且不重叠
        }
        out.push_str(&text[cursor..s]);
        // 向上取整：占位必须覆盖图宽，避免公式压住后续文本。
        let n = ((m.w as f32 / nbsp_w).ceil() as usize).max(1);
        let start = out.len();
        let nbsp = "\u{A0}".repeat(n);
        out.push_str(&nbsp);
        let target = Range::new(start, start + nbsp.len());
        pending.push(PendingMath {
            range: target,
            w: m.w,
            h: m.h,
            tex: m.tex.clone(),
        });
        replacements.push((m.range, target));
        cursor = e;
    }
    out.push_str(&text[cursor..]);

    for image in images {
        let remap = |pos: usize, is_end: bool| -> usize {
            let mut delta = 0isize;
            for &(source, target) in &replacements {
                if pos < source.start
                    || (is_end && pos == source.start && source.start == source.end)
                {
                    break;
                }
                if pos >= source.end {
                    delta +=
                        (target.end - target.start) as isize - (source.end - source.start) as isize;
                    continue;
                }
                return target.start;
            }
            (pos as isize + delta).max(0) as usize
        };
        image.range = Range::new(
            remap(image.range.start, false),
            remap(image.range.end, true),
        );
    }
    (out, pending)
}

/// `<br>` / `<br/>` / `<BR>` / `<BR/>` → `\n`。
///
/// GFM 允许表格单元格内嵌原始 HTML `<br>` 做硬换行；core 的 cell.text 不会剥离它
/// （InlineKind 无 Html 变体），故保留在可见文本里。本函数把四种大小写/闭合变体
/// 统一替换为单个 `\n`，并按替换位置重映射样式段坐标，使后续 `wrap_cell_text`
/// 的硬行拆分与富文本叠加一致。
#[allow(clippy::type_complexity)]
fn preprocess_line_breaks(
    text: &str,
    styles: Option<&[(usize, usize, Style)]>,
) -> (String, Option<Vec<(usize, usize, Style)>>) {
    // 替换计划：按起始位置升序，记录每个替换造成的位移差（Δ = new_len - old_len）。
    // `<br>` → `\n`:  4→1 → Δ=-3
    // `<br/>` → `\n`: 5→1 → Δ=-4
    // 大写变体同长度，Δ 相同。
    let patterns: &[&str] = &["<br/>", "<BR/>", "<br>", "<BR>"]; // 长的先匹配

    // 四个 pattern 分轮扫描，命中天然乱序：先全部收集，再按起点排序、同起点取最长。
    // 不能拿「上一轮最后一个命中」当重叠守卫——那会把排在更早位置的另一个变体
    // （如 `<BR/>` 在 `<br/>` 之前）直接丢弃。
    let mut hits: Vec<(usize, usize)> = Vec::new(); // (起点, pattern 长度)
    for &pat in patterns {
        let mut from = 0usize;
        while let Some(off) = text[from..].find(pat) {
            let abs = from + off;
            hits.push((abs, pat.len()));
            from = abs + pat.len();
            if from >= text.len() {
                break;
            }
        }
    }
    if hits.is_empty() {
        return (text.to_owned(), styles.map(|s| s.to_vec()));
    }
    hits.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    // 过滤重叠：同起点只保留最长变体；不同起点在这些固定字面量上不会相交。
    let mut changes: Vec<(usize, usize)> = Vec::with_capacity(hits.len());
    let mut guard = 0usize;
    for (start, len) in hits {
        if start >= guard {
            changes.push((start, len));
            guard = start + len;
        }
    }

    // 构建替换后的文本
    let mut out = String::with_capacity(text.len() + changes.len());
    let mut cursor = 0usize;
    for &(start, len) in &changes {
        out.push_str(&text[cursor..start]);
        out.push('\n');
        cursor = start + len; // 跳过被替换的 pattern 长度
    }
    out.push_str(&text[cursor..]);

    // 重映射样式段：对每个 (s, e) 减去所有 start < pos 的累计 Δ
    let remap = |pos: usize| -> usize {
        let mut acc = 0isize;
        for &(s, len) in &changes {
            if s < pos {
                acc += 1 - len as isize;
            } else {
                break; // 已按 start 升序
            }
        }
        (pos as isize + acc).max(0) as usize
    };
    let new_styles = styles.map(|list| {
        list.iter()
            .map(|&(s, e, ref st)| (remap(s), remap(e), *st))
            .collect()
    });
    (out, new_styles)
}

/// 已成功加载图片的 alt 可见区间原位替换为 NBSP 占位，排版后再把缩略图叠到占位处。
///
/// 样式段与同格数学区间一起重映射，再生成数学占位，避免「含公式就保留重复 alt」
/// 的同根缺陷。返回 None 表示没有可定位区间（保持原文，如加载失败时显示 alt）。
#[allow(clippy::type_complexity)]
pub(super) fn image_placeholders(
    text: &str,
    styles: Option<&[(usize, usize, Style)]>,
    assets: &[CellImgAsset],
    maths: &[CellMath],
    nbsp_w: f32,
    max_w: f32,
    max_h: f32,
) -> Option<(
    String,
    Option<Vec<(usize, usize, Style)>>,
    Vec<CellMath>,
    Vec<PendingImg>,
)> {
    let mut ordered: Vec<(usize, Range)> = assets
        .iter()
        .enumerate()
        .filter_map(|(i, asset)| asset.alt.map(|range| (i, range)))
        .filter(|(_, r)| {
            r.start <= r.end
                && r.end <= text.len()
                && text.is_char_boundary(r.start)
                && text.is_char_boundary(r.end)
        })
        .collect();
    if ordered.is_empty() {
        return None;
    }
    ordered.sort_by_key(|(i, r)| (r.start, r.end, *i));

    let mut out = String::with_capacity(text.len());
    let mut pending = Vec::with_capacity(ordered.len());
    let mut replacements: Vec<(Range, Range)> = Vec::with_capacity(ordered.len());
    let mut cursor = 0usize;
    for (asset, source) in ordered {
        if source.start < cursor {
            continue; // 防御：重叠区间无法确定唯一 inline 顺序
        }
        out.push_str(&text[cursor..source.start]);
        let (w, h) =
            crate::view::layout::fit_size_box(assets[asset].w, assets[asset].h, max_w, max_h);
        let n = ((w as f32 / nbsp_w).ceil() as usize).max(1);
        let start = out.len();
        out.push_str(&"\u{A0}".repeat(n));
        let target = Range::new(start, out.len());
        pending.push(PendingImg {
            range: target,
            asset,
            w,
            h,
        });
        replacements.push((source, target));
        cursor = source.end;
    }
    if pending.is_empty() {
        return None;
    }
    out.push_str(&text[cursor..]);

    // 起点按替换后位置映射；终点在零宽 alt 前停下，避免空 alt 占位并入前一样式。
    let remap = |pos: usize, is_end: bool| -> usize {
        let mut delta = 0isize;
        for &(source, target) in &replacements {
            if pos < source.start || (is_end && pos == source.start && source.start == source.end) {
                break;
            }
            if pos >= source.end {
                delta +=
                    (target.end - target.start) as isize - (source.end - source.start) as isize;
                continue;
            }
            return target.start;
        }
        (pos as isize + delta).max(0) as usize
    };
    let new_styles = styles.map(|list| {
        list.iter()
            .filter_map(|&(s, e, ref st)| {
                let (s, e) = (remap(s, false), remap(e, true));
                (s < e).then_some((s, e, *st))
            })
            .collect()
    });
    let new_maths = maths
        .iter()
        .filter_map(|m| {
            let (s, e) = (remap(m.range.start, false), remap(m.range.end, true));
            (s < e).then(|| CellMath {
                range: Range::new(s, e),
                ..m.clone()
            })
        })
        .collect();
    Some((out, new_styles, new_maths, pending))
}

/// 单元格排版输入装配：活动格取源码纯文本，其余取剥标记文本 + 样式段。
#[allow(clippy::too_many_arguments)]
pub(super) fn build_inputs<'a>(
    table: &'a Table,
    ncols: usize,
    active: Option<(usize, &'a str)>,
    raw_cells: Option<&'a HashMap<usize, String>>,
    maths: Option<&HashMap<usize, Vec<CellMath>>>,
    images: Option<&HashMap<usize, Vec<CellImgAsset>>>,
    link_color: [u8; 3],
    nbsp_w: f32,
    width: f32,
    metrics: Metrics,
) -> Vec<(Vec<CellInput<'a>>, bool)> {
    let grid: Vec<(&[TableCell], bool)> = std::iter::once((table.header.as_slice(), true))
        .chain(table.rows.iter().map(|r| (r.as_slice(), false)))
        .collect();

    // 单元格排版输入（两遍法共用）：活动格取源码纯文本，其余取剥标记文本 + 样式段。
    let mut inputs: Vec<(Vec<CellInput<'_>>, bool)> = Vec::with_capacity(grid.len());
    let mut flat = 0usize;
    for (row, bold) in &grid {
        let mut row_in = Vec::with_capacity(ncols);
        for c in 0..ncols {
            let cell = row.get(c);
            let active_src = active.and_then(|(idx, src)| (idx == flat).then_some(src));
            let raw = raw_cells.and_then(|m| m.get(&flat));
            let mut cell_images = Vec::new();
            let (raw_text, raw_styles, cell_maths) = match active_src {
                Some(src) => (Cow::Borrowed(src), None, Vec::new()),
                // 脚注引用单元格：源码原文 + 无样式（不编号、不着色）。
                None => match (cell, raw) {
                    (Some(_), Some(raw)) => (Cow::Borrowed(raw.as_str()), None, Vec::new()),
                    (Some(cell), None) => {
                        let original_maths = maths
                            .and_then(|m| m.get(&flat))
                            .cloned()
                            .unwrap_or_default();
                        let base_styles = if original_maths.is_empty() {
                            cell_style_spans(cell.range, cell.text.len(), &cell.inlines, link_color)
                        } else {
                            None // 含公式格沿用纯文本降级（见模块头注释）。
                        };
                        let assets = images
                            .and_then(|m| m.get(&flat))
                            .map(Vec::as_slice)
                            .unwrap_or(&[]);
                        // 已加载图片在原 alt 位置留白，再同步重映射公式与图片占位。
                        let (visible, styles, visible_maths, mut pending_imgs) =
                            match image_placeholders(
                                &cell.text,
                                base_styles.as_deref(),
                                assets,
                                &original_maths,
                                nbsp_w,
                                width.max(1.0),
                                crate::tokens::doc::IMG_TABLE_LINES * metrics.line_height,
                            ) {
                                Some((t, s, m, i)) => (Cow::Owned(t), s, m, i),
                                None => (
                                    Cow::Borrowed(cell.text.as_str()),
                                    base_styles,
                                    original_maths,
                                    Vec::new(),
                                ),
                            };
                        let input = if visible_maths.is_empty() {
                            (visible, styles, Vec::new())
                        } else {
                            let (text, pending) = math_placeholders(
                                &visible,
                                &visible_maths,
                                nbsp_w,
                                &mut pending_imgs,
                            );
                            (Cow::Owned(text), None, pending)
                        };
                        cell_images = pending_imgs;
                        input
                    }
                    (None, _) => (Cow::Borrowed(""), None, Vec::new()),
                },
            };
            // `<br>` → `\n` 预处理（活动格源码态不做，避免用户看见被改写）。
            let (text, styles) = if active_src.is_some() {
                (raw_text, raw_styles)
            } else {
                let (t, s) = preprocess_line_breaks(raw_text.as_ref(), raw_styles.as_deref());
                (Cow::Owned(t), s)
            };
            row_in.push(CellInput {
                text,
                styles,
                doc_start: cell.map(|x| x.range.start).unwrap_or(0),
                src_len: cell.map(|x| x.range.len()).unwrap_or(0),
                maths: cell_maths,
                images: cell_images,
            });
            flat += 1;
        }
        inputs.push((row_in, *bold));
    }
    inputs
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 回归（G2-01）：旧实现 `cursor = start + (1 - delta as usize)` 在 debug 构建下
    /// usize 下溢 panic（release 只是靠 wrapping 偶然得到正确长度）。任何 `<br>` 命中
    /// 都会触发，本文档用「中文 + `<br>`」最小复现。
    #[test]
    fn line_break_replacement_skip_length_does_not_underflow() {
        let (out, styles) = preprocess_line_breaks("中<br>文", None);
        assert_eq!(out, "中\n文");
        assert!(styles.is_none());
    }

    /// 回归（G2-02）：四个大小写/闭合变体分轮扫描，旧实现用「上一轮最后一个命中」
    /// 当重叠守卫，会把位置更早的另一种变体整段丢弃（既不换行也不报错）。
    #[test]
    fn mixed_line_break_variants_are_all_converted_in_document_order() {
        assert_eq!(preprocess_line_breaks("<BR/>x<br/>", None).0, "\nx\n");
        assert_eq!(preprocess_line_breaks("<br>x<br/>y", None).0, "\nx\ny");
        assert_eq!(
            preprocess_line_breaks("a<br>b<br/>c<BR>d<BR/>e", None).0,
            "a\nb\nc\nd\ne"
        );
        // 无命中不改变文本与样式
        assert_eq!(preprocess_line_breaks("plain", None).0, "plain");
    }

    /// 样式段随替换起点重映射：标记内的 `<br>` 不得让后续样式段错位。
    #[test]
    fn style_ranges_remap_across_line_break_replacements() {
        let style = Style::default();
        let (out, styles) = preprocess_line_breaks("a<br/>b<br>c", Some(&[(0, 12, style)]));
        assert_eq!(out, "a\nb\nc");
        assert_eq!(styles.expect("有样式输入"), vec![(0, 5, style)]);
    }
}
