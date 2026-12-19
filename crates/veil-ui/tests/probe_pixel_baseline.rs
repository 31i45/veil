//! AC-1 ST1 像素基线探针（**只测量，不设门禁**）。
//!
//! 目的：把「审美是否达到目标」从主观描述变成**可复算的像素事实**。
//! 取帧路径与产品一致（headless `App::render()` → `Frame::pixels`，XRGB `0x00RRGGBB`），
//! 不经过截图工具，因此不受窗口装饰/Mica 干扰，也不引入任何新依赖。
//!
//! 运行（不进入常规 CI，不产生 golden 写入）：
//! ```text
//! cargo test -p veil-ui --test probe_pixel_baseline -- --ignored --nocapture
//! ```
//!
//! 口径限制（ST1 记录，不得当作已覆盖）：
//! - 仅 Light 主题、DPR=1.0：`veil_ui::qa` 门面尚未暴露主题/缩放设置，属 harness 缺口；
//! - 字体光栅与机器相关：**行距/段落节距/chrome 条带**是字体无关量，可作为基线；
//!   墨迹连通块数量是代理指标（proxy），只用于趋势，不作为门禁。

use std::collections::HashMap;

use veil_ui::qa::QaApp;

/// 4 段纯正文：用于测段落节距（应为 26 + 8 + 8 = 42 逻辑像素）。
const PARAS: &str = "第一段用于测量段落节距。\n\n第二段用于测量段落节距。\n\n第三段用于测量段落节距。\n\n第四段用于测量段落节距。\n";

fn channels(c: u32) -> (f64, f64, f64) {
    let r = f64::from((c >> 16) & 0xFF) / 255.0;
    let g = f64::from((c >> 8) & 0xFF) / 255.0;
    let b = f64::from(c & 0xFF) / 255.0;
    (r, g, b)
}

fn linear(v: f64) -> f64 {
    if v <= 0.040_45 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

/// WCAG 2.x 相对亮度。
fn luminance(c: u32) -> f64 {
    let (r, g, b) = channels(c);
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// WCAG 2.x 对比度（1.0–21.0）由 `Frame::extreme_ink_contrast` 内联计算，
/// 因为需要按「最有利像素」取极值，而不是两枚固定色。

struct Frame {
    w: u32,
    h: u32,
    px: Vec<u32>,
}

impl Frame {
    fn row(&self, y: u32) -> &[u32] {
        let w = self.w as usize;
        let s = y as usize * w;
        &self.px[s..s + w]
    }

    /// 行内出现次数最多的颜色（对字形抗锯齿/光标纹理稳健）。
    fn row_modal(&self, y: u32) -> u32 {
        let mut counts: HashMap<u32, u32> = HashMap::new();
        for &c in self.row(y) {
            *counts.entry(c).or_insert(0) += 1;
        }
        counts
            .into_iter()
            .max_by_key(|(_, n)| *n)
            .map(|(c, _)| c)
            .unwrap_or(0)
    }

    /// 整帧出现次数最多的颜色 = 纸面底色。
    fn paper(&self) -> u32 {
        let mut counts: HashMap<u32, u32> = HashMap::new();
        for &c in &self.px {
            *counts.entry(c).or_insert(0) += 1;
        }
        counts
            .into_iter()
            .max_by_key(|(_, n)| *n)
            .map(|(c, _)| c)
            .unwrap_or(0)
    }

    /// 从顶部向下，行众数颜色与首行相同的连续行数 = 顶部 chrome 条带高度。
    fn top_band(&self) -> u32 {
        let top = self.row_modal(0);
        (0..self.h)
            .take_while(|&y| self.row_modal(y) == top)
            .count() as u32
    }

    /// 从底部向上同理 = 底部 chrome 条带高度。
    fn bottom_band(&self) -> u32 {
        let bottom = self.row_modal(self.h - 1);
        (0..self.h)
            .take_while(|&i| self.row_modal(self.h - 1 - i) == bottom)
            .count() as u32
    }

    /// `[y0, y1)` 内「存在非底色像素」的行号。
    fn ink_rows(&self, bg: u32, y0: u32, y1: u32) -> Vec<u32> {
        self.ink_rows_in(bg, y0, y1, 0, self.w)
    }

    /// 限定横向范围的行墨迹检测（用于剔除滚动条列）：`x0..x1` 半开区间。
    fn ink_rows_in(&self, bg: u32, y0: u32, y1: u32, x0: u32, x1: u32) -> Vec<u32> {
        self.ink_rows_skip(bg, y0, y1, x0, x1, &[])
    }

    /// 同上，并跳过指定列（用于排除光标竖线）。
    fn ink_rows_skip(&self, bg: u32, y0: u32, y1: u32, x0: u32, x1: u32, skip: &[u32]) -> Vec<u32> {
        (y0..y1)
            .filter(|&y| {
                let row = self.row(y);
                (x0..x1).any(|x| !skip.contains(&x) && row[x as usize] != bg)
            })
            .collect()
    }

    /// 纵向墨迹跨度 ≥ `min_h` 的列（光标竖线、滚动条拇指这类非文本元素）。
    fn tall_columns(&self, bg: u32, y0: u32, y1: u32, min_h: u32) -> Vec<u32> {
        let w = self.w as usize;
        (0..self.w)
            .filter(|&x| {
                let mut longest = 0;
                let mut cur = 0;
                for y in y0..y1 {
                    if self.px[y as usize * w + x as usize] != bg {
                        cur += 1;
                        longest = longest.max(cur);
                    } else {
                        cur = 0;
                    }
                }
                longest >= min_h
            })
            .collect()
    }

    /// 限定纵向范围的列墨迹检测（用于按列统计条带内的控件代理）。
    fn ink_cols(&self, bg: u32, y0: u32, y1: u32) -> Vec<u32> {
        (0..self.w)
            .filter(|&x| {
                (y0..y1).any(|y| {
                    let w = self.w as usize;
                    self.px[y as usize * w + x as usize] != bg
                })
            })
            .collect()
    }

    /// 行号连续段（一段墨迹 = 一行文字/一个图标）。
    fn runs(rows: &[u32]) -> Vec<(u32, u32)> {
        let mut out: Vec<(u32, u32)> = Vec::new();
        for &y in rows {
            match out.last_mut() {
                Some(last) if y == last.1 + 1 => last.1 = y,
                _ => out.push((y, y)),
            }
        }
        out
    }

    /// 区域内最暗（或最亮）墨迹像素与底色的对比度：取「最有利」像素，即真实可读上限。
    fn extreme_ink_contrast(&self, bg: u32, y0: u32, y1: u32) -> f64 {
        let bg_lum = luminance(bg);
        let mut best = 1.0_f64;
        for y in y0..y1 {
            for &c in self.row(y) {
                if c == bg {
                    continue;
                }
                let lum = luminance(c);
                let ratio = if lum > bg_lum {
                    (lum + 0.05) / (bg_lum + 0.05)
                } else {
                    (bg_lum + 0.05) / (lum + 0.05)
                };
                if ratio > best {
                    best = ratio;
                }
            }
        }
        best
    }
}

fn capture(text: &str) -> Frame {
    let mut app = QaApp::new(text);
    let (w, h, px) = app.render_pixels();
    Frame { w, h, px }
}

fn probe(name: &str, metric: &str, value: impl std::fmt::Display, unit: &str) {
    println!("PROBE name={name} metric={metric} value={value} unit={unit}");
}

#[test]
#[ignore = "像素基线测量探针：只在手动取证时运行，不参与常规门禁"]
fn probe_chrome_bands_and_paper_rhythm() {
    let f = capture(PARAS);
    let bg = f.paper();
    let menu = f.top_band();
    let status = f.bottom_band();
    probe("ac1_pixel", "frame_w", f.w, "px");
    probe("ac1_pixel", "frame_h", f.h, "px");
    probe("ac1_pixel", "paper_rgb", format!("#{bg:06X}"), "hex");
    probe("ac1_pixel", "menu_band_h", menu, "px");
    probe("ac1_pixel", "status_band_h", status, "px");
    let paper_rows = (0..f.h).filter(|&y| f.row_modal(y) == bg).count();
    probe("ac1_pixel", "paper_rows", paper_rows, "px");
    // 边界行的众数色：用于确认「token 30 px = 29 px 纯色 + 1 px 分隔线」这类差 1 的真相。
    for y in [
        menu.saturating_sub(1),
        menu,
        menu + 1,
        f.h - status - 1,
        f.h - status,
    ] {
        probe(
            "ac1_pixel",
            &format!("row_{y}_modal"),
            format!("#{:06X}", f.row_modal(y)),
            "hex",
        );
    }

    // 正文区：剔除右侧滚动条列与光标竖线列，避免把非文本墨迹当成文本行。
    let x1 = f.w.saturating_sub(12);
    let caret_cols = f.tall_columns(bg, menu, f.h - status, 20);
    let runs = Frame::runs(&f.ink_rows_skip(bg, menu, f.h - status, 0, x1, &caret_cols));
    probe(
        "ac1_pixel",
        "ink_runs",
        format!(
            "{}",
            runs.iter()
                .map(|(a, b)| format!("{a}-{b}"))
                .collect::<Vec<_>>()
                .join(",")
        ),
        "y-range",
    );
    probe(
        "ac1_pixel",
        "caret_cols_excluded",
        format!("{:?}", caret_cols.iter().take(6).collect::<Vec<_>>()),
        "x",
    );
    // 段落节距：只取「整行文本」的起点（行高 > 4 px 的连续墨迹段），排除光标竖线。
    let text_runs: Vec<(u32, u32)> = runs.iter().copied().filter(|(a, b)| b - a > 4).collect();
    let starts: Vec<u32> = text_runs.iter().map(|r| r.0).collect();
    let mut deltas: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    probe("ac1_pixel", "text_run_starts", format!("{starts:?}"), "px");
    deltas.sort_unstable();
    let pitch = deltas.get(deltas.len() / 2).copied().unwrap_or(0);
    probe("ac1_pixel", "para_pitch", pitch, "px");

    let c = f.extreme_ink_contrast(bg, menu, f.h - status);
    probe("ac1_pixel", "body_ink_contrast", format!("{c:.2}"), "ratio");
}

#[test]
#[ignore = "像素基线测量探针：只在手动取证时运行，不参与常规门禁"]
fn probe_resting_affordances() {
    let f = capture(PARAS);
    let bg = f.paper();
    let menu = f.top_band();
    let status = f.bottom_band();
    // 按列统计条带内墨迹段 = 可视字符组/控件的代理数（不是命中区枚举）。
    // 注意：必须用**条带自身底色**，用纸面底色会把整条 chrome 误判为墨迹。
    let menu_bg = f.row_modal(0);
    let status_bg = f.row_modal(f.h - 1);
    let top_cols = Frame::runs(&f.ink_cols(menu_bg, 0, menu));
    let bottom_cols = Frame::runs(&f.ink_cols(status_bg, f.h - status, f.h));
    probe(
        "ac1_affordance",
        "menu_ink_col_groups",
        top_cols.len(),
        "proxy",
    );
    probe(
        "ac1_affordance",
        "status_ink_col_groups",
        bottom_cols.len(),
        "proxy",
    );
    probe(
        "ac1_affordance",
        "chrome_band_px_total",
        menu + status + 2,
        "px",
    );
}

#[test]
#[ignore = "像素基线测量探针：只在手动取证时运行，不参与常规门禁"]
fn probe_focus_dim_contrast() {
    let mut app = QaApp::new(PARAS);
    app.toggle_focus();
    let (w, h, px) = app.render_pixels();
    let f = Frame { w, h, px };
    let bg = f.paper();
    let menu = f.top_band();
    let status = f.bottom_band();
    let runs = Frame::runs(&f.ink_rows_in(bg, menu, f.h - status, 0, f.w.saturating_sub(12)));
    probe("ac1_focus", "ink_runs", runs.len(), "count");
    // 第一段是当前块（不压暗），其余段为压暗态：取后半区测最有利对比度。
    let split = runs.get(runs.len() / 2).map(|r| r.0).unwrap_or(menu);
    let c = f.extreme_ink_contrast(bg, split, f.h - status);
    probe("ac1_focus", "dim_ink_contrast", format!("{c:.2}"), "ratio");
}
