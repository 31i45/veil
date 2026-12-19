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
use std::time::{Duration, Instant};

use veil_ui::qa::{QaApp, QaChromeState, QaHitKind, ThemeFlavor};

/// 三主题 × 四档 DPI 矩阵（契约 §十 的 3 套色板与 §3.4 的四档缩放）。
const THEMES: [(&str, ThemeFlavor); 3] = [
    ("light", ThemeFlavor::Light),
    ("dark", ThemeFlavor::Dark),
    ("high-contrast", ThemeFlavor::HighContrast),
];
const SCALES: [f32; 4] = [1.0, 1.25, 1.5, 2.0];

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
        runs.iter()
            .map(|(a, b)| format!("{a}-{b}"))
            .collect::<Vec<_>>()
            .join(","),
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

fn capture_with(text: &str, flavor: ThemeFlavor, scale: f32) -> Frame {
    let mut app = QaApp::new(text);
    app.set_flavor(flavor);
    app.set_scale(scale);
    let (w, h, px) = app.render_pixels();
    Frame { w, h, px }
}

/// WP-4：三主题 × 四档 DPI 像素矩阵（打印口径，ST6 复跑取证）。
#[test]
#[ignore = "像素矩阵探针：只在手动取证时运行，不参与常规门禁"]
fn probe_theme_dpi_matrix() {
    for (theme_name, flavor) in THEMES {
        for scale in SCALES {
            let f = capture_with(PARAS, flavor, scale);
            let bg = f.paper();
            let menu = f.top_band();
            let status = f.bottom_band();
            let x1 = f.w.saturating_sub((12.0 * scale).ceil() as u32);
            let caret_cols = f.tall_columns(bg, menu, f.h - status, (20.0 * scale) as u32);
            let runs = Frame::runs(&f.ink_rows_skip(bg, menu, f.h - status, 0, x1, &caret_cols));
            let text_runs: Vec<(u32, u32)> =
                runs.iter().copied().filter(|(a, b)| b - a > 4).collect();
            let starts: Vec<u32> = text_runs.iter().map(|r| r.0).collect();
            let mut deltas: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
            deltas.sort_unstable();
            let pitch = deltas.get(deltas.len() / 2).copied().unwrap_or(0);
            let c = f.extreme_ink_contrast(bg, menu, f.h - status);
            let tag = format!("{theme_name}@{scale}");
            probe("ac1_matrix", &format!("{tag}:menu_band_h"), menu, "px");
            probe("ac1_matrix", &format!("{tag}:status_band_h"), status, "px");
            probe("ac1_matrix", &format!("{tag}:para_pitch"), pitch, "px");
            probe(
                "ac1_matrix",
                &format!("{tag}:body_ink_contrast"),
                format!("{c:.2}"),
                "ratio",
            );
        }
    }
}

/// WP-4：把 ST1 的 `PROBE` 基线转成可红可绿的断言（Light / DPR 1.0 / 800×600）。
///
/// 只断言字体无关量与契约下限：条带高度、纸面行数、段落节距、对比度下限。
/// 墨迹起点等字形相关量留给矩阵探针（打印），不进入门禁。
#[test]
fn pixel_baseline_assertions() {
    let f = capture(PARAS);
    assert_eq!((f.w, f.h), (800, 600), "headless 默认帧尺寸");
    assert_eq!(f.paper(), 0x00FF_FFFF, "纸面底色必须是 Light 主题 bg");
    // token 30 px = 29 px 纯色 + 1 px 分隔线；底栏 = 1 px 分隔线 + 25 px。
    assert_eq!(f.top_band(), 29, "顶栏纯色行数");
    assert_eq!(f.bottom_band(), 25, "底栏纯色行数");
    let paper_rows = (0..f.h).filter(|&y| f.row_modal(y) == f.paper()).count();
    assert_eq!(paper_rows, 544, "纸面行数 = 600 − 30 − 26");

    // 段落节距 42 = 26 + 8 + 8（契约 §3.1）。
    let bg = f.paper();
    let x1 = f.w.saturating_sub(12);
    let caret_cols = f.tall_columns(bg, 29, 574, 20);
    let runs = Frame::runs(&f.ink_rows_skip(bg, 29, 574, 0, x1, &caret_cols));
    let starts: Vec<u32> = runs
        .iter()
        .copied()
        .filter(|(a, b)| b - a > 4)
        .map(|r| r.0)
        .collect();
    let mut deltas: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
    deltas.sort_unstable();
    assert_eq!(
        deltas.get(deltas.len() / 2).copied(),
        Some(42),
        "段落节距必须是 42 px（实测起点 {starts:?}）"
    );

    // 正文墨迹对纸面：契约 §7 目标 ≥4.5:1。
    let body = f.extreme_ink_contrast(bg, 29, 574);
    assert!(body >= 4.5, "正文墨迹对比度 {body:.2} 低于 4.5:1");
}

/// WP-4：三主题 × 四档 DPI 的条带与节距可断言（字体无关量的线性关系）。
#[test]
fn theme_dpi_matrix_is_measurable() {
    for (theme_name, flavor) in THEMES {
        for scale in SCALES {
            let f = capture_with(PARAS, flavor, scale);
            let bg = f.paper();
            let menu = f.top_band();
            let status = f.bottom_band();
            // 条带高度由 MENU_H/STATUS_H × scale 派生：允许 1 px 的分隔线/取整差。
            let want_menu = 30.0 * scale;
            let want_status = 26.0 * scale;
            assert!(
                (menu as f32 - want_menu).abs() <= 2.0,
                "{theme_name}@{scale}: 顶栏 {menu} 与 {want_menu} 偏差过大"
            );
            assert!(
                (status as f32 - want_status).abs() <= 2.0,
                "{theme_name}@{scale}: 底栏 {status} 与 {want_status} 偏差过大"
            );
            // 节距线性：42 × scale，允许 1 px 取整差。
            let x1 = f.w.saturating_sub((12.0 * scale).ceil() as u32);
            let caret_cols = f.tall_columns(bg, menu, f.h - status, (20.0 * scale) as u32);
            let runs = Frame::runs(&f.ink_rows_skip(bg, menu, f.h - status, 0, x1, &caret_cols));
            let starts: Vec<u32> = runs
                .iter()
                .copied()
                .filter(|(a, b)| b - a > 4)
                .map(|r| r.0)
                .collect();
            let mut deltas: Vec<u32> = starts.windows(2).map(|w| w[1] - w[0]).collect();
            deltas.sort_unstable();
            let pitch = deltas.get(deltas.len() / 2).copied().unwrap_or(0) as f32;
            assert!(
                (pitch - 42.0 * scale).abs() <= 1.0,
                "{theme_name}@{scale}: 段落节距 {pitch} 与 {:.1} 偏差过大（起点 {starts:?}）",
                42.0 * scale
            );
            // 三主题正文可读性下限仍是 4.5:1（高对比度主题应更高）。
            let c = f.extreme_ink_contrast(bg, menu, f.h - status);
            assert!(
                c >= 4.5,
                "{theme_name}@{scale}: 正文墨迹对比度 {c:.2} 低于 4.5:1"
            );
        }
    }
}

// ---------------------------------------------------------------------------
// EP-1 / EP-3：chrome 出场策略（状态机、静止态预算、命中与绘制同源、零位移）
// ---------------------------------------------------------------------------

/// 静止态预算：应用级命中区只计非展开的菜单项与状态栏动作。
fn resting_affordances(app: &QaApp) -> usize {
    app.hit_regions()
        .iter()
        .filter(|h| !h.expanded)
        .filter(|h| matches!(h.kind, QaHitKind::MenuItem | QaHitKind::StatusAction))
        .count()
}

/// 命中集合与绘制控件集合必须逐项一致（隐形按钮 = 缺陷）。
fn assert_hit_matches_paint(app: &QaApp) {
    let key = |h: &veil_ui::qa::QaHit| {
        let kind = match h.kind {
            QaHitKind::MenuItem => 0u8,
            QaHitKind::StatusAction => 1,
            QaHitKind::Scrollbar => 2,
            QaHitKind::Document => 3,
        };
        (
            kind,
            h.x.to_bits(),
            h.y.to_bits(),
            h.w.to_bits(),
            h.h.to_bits(),
            h.expanded,
        )
    };
    let mut hit: Vec<_> = app.hit_regions().iter().map(&key).collect();
    let mut painted: Vec<_> = app.painted_controls().iter().map(&key).collect();
    hit.sort_unstable();
    painted.sort_unstable();
    assert_eq!(hit, painted, "命中区与绘制控件必须一一对应");
}

#[test]
fn startup_without_pointer_input_retreats_chrome() {
    // 启动态：从未收到 CursorMoved，`mouse` 的 (0,0) 只是占位，不得当作"指针在顶带内"。
    let mut app = QaApp::new(PARAS);
    let t0 = Instant::now();
    app.tick(t0);
    app.tick(t0 + Duration::from_millis(1000));
    app.tick(t0 + Duration::from_millis(1140));
    app.render();
    assert_eq!(
        app.chrome_state(),
        QaChromeState::Hidden,
        "零指针输入时 chrome 必须在 1 s 延迟后离场，不得常驻"
    );
    assert_eq!(
        resting_affordances(&app),
        0,
        "启动态静止 1 s 后应用级命中区必须为 0"
    );
    assert_hit_matches_paint(&app);

    // 首次真实指针事件落在命中带内：按入场时序恢复。
    app.set_pointer(400.0, 5.0);
    app.tick(t0 + Duration::from_millis(1150));
    app.tick(t0 + Duration::from_millis(1166));
    app.tick(t0 + Duration::from_millis(1270));
    app.render();
    assert_eq!(app.chrome_state(), QaChromeState::Revealed);
    assert_eq!(resting_affordances(&app), 4);
    assert_hit_matches_paint(&app);
}

#[test]
fn retreat_after_delay_zeroes_resting_affordances() {
    let mut app = QaApp::new(PARAS);
    // 指针在顶带内：显示并刷新离场延迟起算点。
    app.set_pointer(400.0, 5.0);
    let t0 = Instant::now();
    app.tick(t0);
    app.render();
    assert_eq!(app.chrome_state(), QaChromeState::Revealed);
    assert_eq!(resting_affordances(&app), 4, "四条菜单标题都是命中区");
    assert_hit_matches_paint(&app);

    // 指针移出命中带：1 s 内不得离场（契约 §十一 第 3/4 条）。
    app.set_pointer(400.0, 300.0);
    app.tick(t0 + Duration::from_millis(999));
    assert_eq!(app.chrome_state(), QaChromeState::Revealed);
    // 到期帧只切换目标态（覆盖度仍为 0，像素与显示态一致）。
    app.tick(t0 + Duration::from_millis(1000));
    assert_eq!(app.chrome_state(), QaChromeState::Revealed);
    app.tick(t0 + Duration::from_millis(1016));
    assert_eq!(app.chrome_state(), QaChromeState::Hiding);
    // 120 ms 淡化后完全退场。
    app.tick(t0 + Duration::from_millis(1140));
    assert_eq!(app.chrome_state(), QaChromeState::Hidden);
    app.render();
    assert_eq!(resting_affordances(&app), 0, "静息时应用级命中区必须为 0");
    assert_hit_matches_paint(&app);

    // 指针回到命中带：≤120 ms 恢复（入口帧仍为纸面，下一帧开始淡入）。
    app.set_pointer(400.0, 5.0);
    app.tick(t0 + Duration::from_millis(1150));
    assert_eq!(app.chrome_state(), QaChromeState::Hidden);
    app.tick(t0 + Duration::from_millis(1166));
    assert_eq!(app.chrome_state(), QaChromeState::Showing);
    app.tick(t0 + Duration::from_millis(1270));
    assert_eq!(app.chrome_state(), QaChromeState::Revealed);
    app.render();
    assert_eq!(resting_affordances(&app), 4);
    assert_hit_matches_paint(&app);
}

#[test]
fn retreat_does_not_move_text_one_pixel() {
    let mut app = QaApp::new(PARAS);
    app.set_pointer(400.0, 5.0);
    let t0 = Instant::now();
    app.tick(t0);
    let before = app.render_pixels();
    let tops_before: Vec<u32> = app.blocks().iter().map(|b| b.top as u32).collect();

    app.set_pointer(400.0, 300.0);
    app.tick(t0 + Duration::from_millis(1200));
    app.tick(t0 + Duration::from_millis(1320));
    assert_eq!(app.chrome_state(), QaChromeState::Hidden);
    let after = app.render_pixels();
    let tops_after: Vec<u32> = app.blocks().iter().map(|b| b.top as u32).collect();
    assert_eq!(tops_before, tops_after, "退场不得改变块几何（零重排）");

    // 正文区首个墨迹行逐像素一致：退场只改两条带的绘制。
    let f_before = Frame {
        w: before.0,
        h: before.1,
        px: before.2,
    };
    let f_after = Frame {
        w: after.0,
        h: after.1,
        px: after.2,
    };
    let bg = f_before.paper();
    // 光标竖线随 600 ms 闪烁在前后两帧可能一显一隐：按列剔除，只比较文字墨迹。
    let caret_cols = f_before.tall_columns(bg, 30, f_before.h - 26, 20);
    let first_ink = |f: &Frame, skip: &[u32]| {
        (30..f.h - 26)
            .find(|&y| {
                let modal = f.row_modal(y);
                f.row(y)
                    .iter()
                    .enumerate()
                    .any(|(x, &c)| c != modal && !skip.contains(&(x as u32)))
            })
            .unwrap_or(u32::MAX)
    };
    assert_eq!(
        first_ink(&f_before, &caret_cols),
        first_ink(&f_after, &caret_cols),
        "退场/入场前后正文墨迹起点不得变化"
    );
}

#[test]
fn esc_esc_recalls_retreated_chrome() {
    let mut app = QaApp::new(PARAS);
    app.set_pointer(400.0, 5.0);
    let t0 = Instant::now();
    app.tick(t0);
    app.set_pointer(400.0, 300.0);
    app.tick(t0 + Duration::from_millis(1200));
    app.tick(t0 + Duration::from_millis(1320));
    assert_eq!(app.chrome_state(), QaChromeState::Hidden);

    app.press_escape();
    assert_eq!(app.chrome_state(), QaChromeState::Hidden, "单次 Esc 不召回");
    app.press_escape();
    let now = Instant::now();
    app.tick(now + Duration::from_millis(16));
    assert_ne!(
        app.chrome_state(),
        QaChromeState::Hidden,
        "退场态 Esc 连按两次必须召回"
    );
    app.tick(now + Duration::from_millis(140));
    app.render();
    assert_eq!(resting_affordances(&app), 4);
}

#[test]
fn retreat_follows_short_document_and_empty_state() {
    // 空文档：静息同样退场；召出后菜单仍可达（不出现「点不开」的控件）。
    let mut app = QaApp::new("");
    app.set_pointer(400.0, 5.0);
    let t0 = Instant::now();
    app.tick(t0);
    app.render();
    assert_eq!(resting_affordances(&app), 4, "空文档召出后菜单必须可达");
    app.set_pointer(400.0, 300.0);
    app.tick(t0 + Duration::from_millis(1200));
    app.tick(t0 + Duration::from_millis(1320));
    app.render();
    assert_eq!(resting_affordances(&app), 0);
}

// ---------------------------------------------------------------------------
// EP-2：压暗档位的运行期绑定、残留与单层遮罩（契约 §十二 2/3/5）
// ---------------------------------------------------------------------------

fn dim_ink_contrast(app: &mut QaApp) -> f32 {
    let (w, h, px) = app.render_pixels();
    let f = Frame { w, h, px };
    let bg = f.paper();
    // 光标在首块：取最后一个块的文字行测被压暗正文的最有利对比度。
    let last_top = app.blocks().last().map(|b| b.top as u32).unwrap_or(40);
    let y0 = last_top.min(f.h.saturating_sub(28));
    let y1 = (y0 + 26).min(f.h - 26);
    f.extreme_ink_contrast(bg, y0, y1) as f32
}

#[test]
fn focus_dim_tiers_are_runtime_bound_and_persist() {
    let mut app = QaApp::new(PARAS);
    app.set_focus_dim(28);
    assert_eq!(app.focus_dim_percent(), 28);
    app.toggle_focus();
    let c28 = dim_ink_contrast(&mut app);
    app.set_focus_dim(48);
    let c48 = dim_ink_contrast(&mut app);
    assert!(
        c48 < c28,
        "档位必须由绘制层实时读取：48% 应比 28% 更暗（{c48:.2} vs {c28:.2}）"
    );
    // 档位是语义值：切主题、切 DPI 都必须保持。
    app.set_flavor(ThemeFlavor::Dark);
    assert_eq!(app.focus_dim_percent(), 48, "切主题后档位必须保持");
    app.set_scale(1.5);
    assert_eq!(app.focus_dim_percent(), 48, "切 DPI 后档位必须保持");
    assert!(
        dim_ink_contrast(&mut app) >= 3.0,
        "深色 48% 压暗后正文仍需 ≥3:1"
    );
}

#[test]
fn focus_mode_off_leaves_no_alpha_residue() {
    let mut app = QaApp::new(PARAS);
    app.render(); // 预热首帧（滚动/缓存初始化），避免把初始化差异当成残留
    app.clear_notice();
    let before = app.render_pixels().2;
    app.toggle_focus();
    app.clear_notice();
    let dimmed = app.render_pixels().2;
    app.toggle_focus();
    app.clear_notice();
    let after = app.render_pixels().2;
    assert_ne!(before, dimmed, "焦点模式必须真的压暗非当前块");
    assert_eq!(before, after, "退出焦点后不得残留任何压暗 alpha");
}

#[test]
fn focus_dim_is_single_layer_under_scrim() {
    // 必须有非光标块（空文档没有可压暗区域，断言会空跑）：用正文段落，
    // 且清空状态栏提示，逐像素差异才只反映「遮罩层数」。
    let mut app = QaApp::new(PARAS);
    app.open_about_modal();
    app.render(); // 预热模态首帧
    app.clear_notice();
    let without_focus = app.render_pixels().2;
    app.toggle_focus();
    app.clear_notice();
    let with_focus = app.render_pixels().2;
    assert_eq!(
        without_focus, with_focus,
        "模态遮罩打开时焦点压暗必须被抑制（同屏只允许一层压暗）"
    );
}
