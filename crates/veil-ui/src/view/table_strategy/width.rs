//! 列宽分配与压缩策略：内在宽测量、可读下限注水压缩、用户拖动覆盖。
//! 只算列宽向量，不接触字形成形与行高。

use super::*;

/// 列宽收缩下限（基准字号下）：再窄会把文本挤成逐字折行。
pub(crate) const MIN_COL_WIDTH: f32 = 40.0;

/// 整个单元格是否为 ASCII 单词或带匹配反引号的 code span。
fn is_atomic_cell_text(text: &str) -> bool {
    let bytes = text.as_bytes();
    if !bytes.is_empty() && bytes.iter().all(u8::is_ascii_alphanumeric) {
        return true;
    }
    let open = bytes.iter().take_while(|&&b| b == b'`').count();
    let close = bytes.iter().rev().take_while(|&&b| b == b'`').count();
    open > 0 && open == close && open + close < bytes.len()
}

/// 用其他列在硬下限以上的空间补偿短原子 token，保护后总表宽不增加。
fn protect_short_atomic_columns(
    cols: &mut [f32],
    hard_min: f32,
    readable_min: f32,
    preferred: &[f32],
) {
    let need: f32 = cols
        .iter()
        .zip(preferred)
        .map(|(w, p)| (p - w).max(0.0))
        .sum();
    if need <= 0.0 {
        return;
    }
    let room: f32 = cols
        .iter()
        .zip(preferred)
        .map(|(w, p)| (w - hard_min.max(*p)).max(0.0))
        .sum();
    if room <= 0.0 {
        return;
    }
    let factor = (room / need).min(1.0);
    let mut boosted = 0.0f32;
    for (w, p) in cols.iter_mut().zip(preferred) {
        let delta = (*p - *w).max(0.0) * factor;
        *w += delta;
        boosted += delta;
    }
    // 先只从「仍高于可读下限」的长列回收，避免把刚刚保住下限的窄列再压回去；
    // 极窄窗口下长列余量不足时，才允许继续向 hard_min 回收。
    let mut remaining = boosted;
    for floor in [readable_min, hard_min] {
        for (w, p) in cols.iter_mut().zip(preferred) {
            let available = (*w - floor.max(*p)).max(0.0);
            let taken = available.min(remaining);
            *w -= taken;
            remaining -= taken;
            if remaining <= 0.001 {
                break;
            }
        }
        if remaining <= 0.001 {
            break;
        }
    }
}

/// 列宽分配（两遍法的第一遍）：内在宽 + 可读下限注水压缩 + 拖动覆盖。
#[allow(clippy::too_many_arguments)]
pub(super) fn column_widths(
    engine: &mut LayoutEngine,
    inputs: &[(Vec<CellInput<'_>>, bool)],
    ncols: usize,
    images: Option<&HashMap<usize, Vec<CellImgAsset>>>,
    metrics: Metrics,
    pad_x: f32,
    link_color: [u8; 3],
    width: f32,
    wide: bool,
    widths: Option<&[f32]>,
) -> Vec<f32> {
    let scale = engine.scale_factor();
    // 第一遍：内在宽度（不折行），列宽 = 该列最宽单元格 + 两侧内边距。
    // 可定位图片已计入文本占位；仅无法定位的降级图片沿用尾部宽度。
    let mut cols = vec![0.0f32; ncols];
    let mut atomic_min = vec![0.0f32; ncols];
    let mut flat = 0usize;
    for (row, bold) in inputs {
        for (c, cell) in row.iter().enumerate() {
            let (_, cell_w, _) = engine.shape_cell(
                metrics,
                cell.text.as_ref(),
                cell.styles.as_deref(),
                *bold,
                None,
                CellAlign::None,
                link_color,
            );
            let img_w = images
                .and_then(|m| m.get(&flat))
                .map(|list| {
                    let (sum, count) = list
                        .iter()
                        .enumerate()
                        .filter(|(i, _)| !cell.images.iter().any(|p| p.asset == *i))
                        .fold((0.0, 0usize), |(sum, count), (_, img)| {
                            (sum + img.w as f32, count + 1)
                        });
                    if count == 0 {
                        0.0
                    } else {
                        sum + 2.0 * (count - 1) as f32
                    }
                })
                .unwrap_or(0.0);
            // 只保护常规短 token；长英文仍按超宽 token 使用字形级兜底。
            if cell_w <= MIN_COL_WIDTH * scale && is_atomic_cell_text(cell.text.as_ref()) {
                atomic_min[c] = atomic_min[c].max(cell_w + 2.0 * pad_x);
            }
            cols[c] = cols[c].max(cell_w.max(img_w));
            flat += 1;
        }
    }
    for w in &mut cols {
        *w += 2.0 * pad_x;
    }
    let total: f32 = cols.iter().sum();
    // 可读宽表：保留内在列宽（仅保证不低于 MIN_COL_WIDTH），允许超出可用宽；
    // 视图层用 pan 平移，保证每列内容都能读到，而不是把列压到无法阅读。
    if wide {
        for w in &mut cols {
            *w = w.max(MIN_COL_WIDTH * scale);
        }
    } else {
        let min = MIN_COL_WIDTH * scale;
        if total > width && total > 0.0 {
            // 可读下限优先的「注水」压缩：先把按比例会低于 MIN_COL_WIDTH 的短列
            // 抬到下限并固定，缺口只由仍高于下限的长列承担。避免窄列被压到
            // 内容宽 ≈0（逐字折行、墨迹越界），同时总宽仍严格收进可用宽。
            let mut fixed = vec![false; ncols];
            loop {
                let fixed_sum: f32 = cols
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| fixed[*i])
                    .map(|(_, w)| *w)
                    .sum();
                let flex_sum: f32 = cols
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| !fixed[*i])
                    .map(|(_, w)| *w)
                    .sum();
                let budget = (width - fixed_sum).max(0.0);
                if flex_sum <= budget + 0.01 || flex_sum <= 0.0 {
                    if flex_sum > 0.0 {
                        let k = (budget / flex_sum).max(0.0);
                        for (i, w) in cols.iter_mut().enumerate() {
                            if !fixed[i] {
                                *w *= k;
                            }
                        }
                    }
                    break;
                }
                let k = budget / flex_sum;
                let mut newly = false;
                for (i, w) in cols.iter_mut().enumerate() {
                    if !fixed[i] && *w * k < min {
                        *w = min;
                        fixed[i] = true;
                        newly = true;
                    }
                }
                if !newly {
                    for (i, w) in cols.iter_mut().enumerate() {
                        if !fixed[i] {
                            *w *= k;
                        }
                    }
                    break;
                }
                if fixed.iter().all(|f| *f) {
                    break;
                }
            }
        }
        // 极窄窗口 + 多列：所有列都到 MIN_COL_WIDTH 仍放不下时，只能继续按比例
        // 压到 0.4×MIN，保证表格不横向溢出、后续块不被压住。
        let hard_min = MIN_COL_WIDTH * scale * 0.4;
        let sum: f32 = cols.iter().sum();
        if sum > width + 0.01 && sum > 0.0 {
            let k = width / sum;
            for w in &mut cols {
                *w = (*w * k).max(hard_min);
            }
        }
        protect_short_atomic_columns(&mut cols, hard_min, min, &atomic_min);
    }
    // 用户拖动列宽（B2，纯视图态）：长度匹配即覆盖内在宽；
    // 默认模式总宽超出可用宽时按比例压回；可读宽表保留覆盖宽并由 pan 平移。
    if let Some(ov) = widths {
        if ov.len() == ncols {
            for (w, o) in cols.iter_mut().zip(ov) {
                *w = o.max(MIN_COL_WIDTH * scale);
            }
            let t: f32 = cols.iter().sum();
            if !wide && t > width && t > 0.0 {
                let k = width / t;
                for w in &mut cols {
                    *w *= k;
                }
            }
        }
    }
    cols
}
