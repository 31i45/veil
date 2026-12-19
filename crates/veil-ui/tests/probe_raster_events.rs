//! 可行性探针（**不是功能开发**）：只回答两个问题，并留下可复算证据。
//!
//! Q1 离屏取帧 + 稳定哈希：无窗口（headless）下能否把一帧渲染成像素缓冲，
//!    且同一文档连续两次渲染是否逐字节相同。
//! Q2 合成事件注入：`PointerMoved` / `PointerButton` / `MouseWheel` / `Ime(Preedit|Commit)`
//!    能否在测试里构造并喂给 headless app，从而断言点击落块、拖拽选区、IME 落位。
//!
//! 只经 `veil_ui::qa` 公共门面（`#[doc(hidden)]`，产品路径不经过该模块），
//! 不改动任何产品行为。事件类型直接用 winit 枚举（产品的真实事件入口），
//! `DeviceId::dummy()` 是 winit 官方为单测提供的公开构造器。

use std::time::{Duration, Instant};

use veil_core::BlockKind;
use veil_ui::qa::{QaApp, QaChromeState};
use winit::dpi::PhysicalPosition;
use winit::event::{
    DeviceId, ElementState, Ime, MouseButton, MouseScrollDelta, TouchPhase, WindowEvent,
};

// ---------------------------------------------------------------------------
// 取证小工具
// ---------------------------------------------------------------------------

/// FNV-1a 64：逐字节稳定、与平台/Rust 版本无关（`DefaultHasher` 不保证稳定，故不用）。
fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 像素缓冲 → 小端字节流（帧是 `Vec<u32>` 的 XRGB，比较/哈希都按字节做）。
fn pixels_bytes(px: &[u32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(px.len() * 4);
    for p in px {
        out.extend_from_slice(&p.to_le_bytes());
    }
    out
}

fn cursor_moved(app: &mut QaApp, x: f64, y: f64) {
    app.window_event(WindowEvent::CursorMoved {
        device_id: DeviceId::dummy(),
        position: PhysicalPosition::new(x, y),
    });
}

fn left_button(app: &mut QaApp, state: ElementState) {
    app.window_event(WindowEvent::MouseInput {
        device_id: DeviceId::dummy(),
        state,
        button: MouseButton::Left,
    });
}

/// 单击（含释放，保持状态机干净）。
fn click(app: &mut QaApp, x: f64, y: f64) {
    cursor_moved(app, x, y);
    left_button(app, ElementState::Pressed);
    left_button(app, ElementState::Released);
}

/// `blocks()` 中「可见的正文段落块」下标（用于把 y 坐标锚到确定的块上）。
fn visible_paragraphs(app: &QaApp) -> Vec<usize> {
    app.blocks()
        .iter()
        .enumerate()
        .filter(|(_, b)| b.height > 0.0 && matches!(b.kind, BlockKind::Paragraph))
        .map(|(i, _)| i)
        .collect()
}

/// 目标块垂直中线在**屏幕坐标**下的 y（视口无量滚动时）：
/// 命中换算为 `y_doc = mouse.y - vp.y + scroll`（`interaction/mouse.rs`）。
fn block_mid_y(app: &mut QaApp, block: usize) -> f64 {
    let vp_y = app.caret().viewport_y;
    let top = app.blocks()[block].top;
    let h = app.blocks()[block].height;
    f64::from(vp_y + top + h * 0.5)
}

// ---------------------------------------------------------------------------
// Q1：离屏取帧 + 稳定哈希
// ---------------------------------------------------------------------------

const DOC_MIXED: &str = "# 一级标题\n\n段落正文 **粗体** `code` 与 [链接](https://e.com)\n\n- 列表一\n- 列表二\n\n> 引用一行\n\n```rust\nfn f() -> u32 { 42 }\n```\n\n| a | b |\n| --- | --- |\n| 1 | 2 |\n";

/// 同一 headless app 连续两次渲染：尺寸一致、缓冲逐字节一致、哈希一致。
#[test]
fn headless_render_is_byte_identical_across_two_frames() {
    let mut app = QaApp::new(DOC_MIXED);
    let (w1, h1, first) = app.render_pixels();
    let (w2, h2, second) = app.render_pixels();

    let hash1 = fnv1a64(&pixels_bytes(&first));
    let hash2 = fnv1a64(&pixels_bytes(&second));
    println!(
        "FRAME1 {w1}x{h1} u32={} bytes={} hash={hash1:016x}",
        first.len(),
        first.len() * 4
    );
    println!(
        "FRAME2 {w2}x{h2} u32={} bytes={} hash={hash2:016x}",
        second.len(),
        second.len() * 4
    );

    assert!(w1 > 0 && h1 > 0, "headless 帧尺寸必须非零");
    assert_eq!((w1, h1), (w2, h2), "两帧尺寸必须一致");
    assert_eq!(
        first.len() as u32,
        w1 * h1,
        "像素数 = 宽 × 高（每像素一个 u32）"
    );
    assert_eq!(
        pixels_bytes(&first),
        pixels_bytes(&second),
        "同一文档连续两次渲染必须逐字节相同"
    );
    assert_eq!(hash1, hash2, "两次渲染哈希必须一致");

    // 非空帧：至少一个像素与左上角底色不同（证明真的画了内容，不是全底色空帧）。
    let bg = first[0];
    assert!(
        first.iter().any(|p| *p != bg),
        "帧内容不得全为底色（否则「稳定」无意义）"
    );
}

/// 两个独立 headless app 渲染同一文档：哈希是否仍然一致（跨实例/跨进程可比性）。
#[test]
fn headless_render_hash_is_instance_independent() {
    let (_, _, a) = QaApp::new(DOC_MIXED).render_pixels();
    let (_, _, b) = QaApp::new(DOC_MIXED).render_pixels();
    let (ha, hb) = (fnv1a64(&pixels_bytes(&a)), fnv1a64(&pixels_bytes(&b)));
    println!("INSTANCE_A {ha:016x} INSTANCE_B {hb:016x}");
    assert_eq!(a.len(), b.len(), "同文档同尺寸，缓冲长度应一致");
    assert_eq!(ha, hb, "两个独立 headless 实例渲染同一文档应得到同一哈希");
}

/// headless 下无 surface：`present()` 是纯 no-op，取帧不依赖 GPU/窗口。
/// 该断言在公共门面侧无法直接观察（`present` 不外露），此处以「无窗口仍能取到非空帧」旁证：
/// 帧缓冲由 CPU 光栅产出（`view::frame::Frame` 持有 `Vec<u32>`），与 softbuffer 无关。
#[test]
fn headless_frame_needs_no_window_or_surface() {
    let mut app = QaApp::new("# 标题\n\n正文\n");
    let (w, h, px) = app.render_pixels();
    println!("HEADLESS {w}x{h} u32={}", px.len());
    // 无窗口的兜底尺寸（app/frame.rs::win_size 的 (800, 600) 分支）
    assert_eq!((w, h), (800, 600), "无窗口时应使用兜底客户区尺寸");
    assert_eq!(px.len() as u32, 800 * 600);
}

// ---------------------------------------------------------------------------
// Q2：合成事件注入
// ---------------------------------------------------------------------------

/// 合成 CursorMoved + 左键按下/释放 → 落点命中预期的块。
#[test]
fn synthetic_pointer_click_hits_expected_block() {
    let mut app = QaApp::new("# 标题\n\n第一段正文。\n\n第二段正文。\n\n第三段正文。\n");
    app.render();
    let paras = visible_paragraphs(&app);
    assert!(paras.len() >= 3, "文档应至少有 3 个正文段落：{paras:?}");
    let target = paras[1];
    let y = block_mid_y(&mut app, target);

    click(&mut app, 8.0, y);

    let caret = app.caret_offset();
    let hit = app.block_index_at(caret);
    println!("CLICK y={y:.1} target_block={target} caret={caret} block_at_caret={hit:?}");
    assert_eq!(hit, Some(target), "点击落点必须落在被点击的块内");
}

/// 合成拖拽（按下 → 移进 → 移出 → 释放）→ 选区覆盖两个块，且不改文档字节。
#[test]
fn synthetic_pointer_drag_selects_range_across_blocks() {
    const DOC: &str = "# 标题\n\n第一段正文内容\n\n第二段正文内容\n\n第三段正文内容\n";
    let mut app = QaApp::new(DOC);
    app.render();
    let paras = visible_paragraphs(&app);
    assert!(paras.len() >= 3, "文档应至少有 3 个正文段落：{paras:?}");
    let (from, to) = (paras[0], paras[2]);
    let y1 = block_mid_y(&mut app, from);
    let y2 = block_mid_y(&mut app, to);
    let before = app.text();

    cursor_moved(&mut app, 8.0, y1);
    left_button(&mut app, ElementState::Pressed);
    // 拖选：dragging 态下的 CursorMoved 走 point_caret(extend=true)
    cursor_moved(&mut app, 8.0, y2);
    left_button(&mut app, ElementState::Released);

    let (s, e) = app.selection().expect("拖拽必须产生选区");
    // 选区终点是半开区间右端：拖到块起始行首时 e 恰为该块 range.start，
    // 故用 e（块首）与 e-1（块内末字符）双查，任一命中即证明终点落在结束块。
    let end_block = app
        .block_index_at(e)
        .or_else(|| app.block_index_at(e.saturating_sub(1)));
    println!(
        "DRAG y1={y1:.1} y2={y2:.1} sel=({s},{e}) start_block={:?} end_block={end_block:?}",
        app.block_index_at(s)
    );
    assert!(s < e, "向下拖拽必须得到非空选区");
    assert_eq!(app.block_index_at(s), Some(from), "选区起点应在起始块");
    assert_eq!(end_block, Some(to), "选区终点应在结束块");
    assert_eq!(app.text(), before, "拖选不得改动文档字节");
}

/// 合成滚轮（LineDelta）→ 视口滚动量变化，光标与文档不变。
#[test]
fn synthetic_wheel_scrolls_viewport() {
    let doc: String = (0..80).map(|i| format!("第{i}段正文\n\n")).collect();
    let mut app = QaApp::new(&doc);
    app.render();
    let before = app.caret();
    assert_eq!(before.scroll, 0.0, "初始滚动量应为 0");
    assert!(before.max_scroll > 0.0, "长文档必须有可滚动余量");

    app.window_event(WindowEvent::MouseWheel {
        device_id: DeviceId::dummy(),
        delta: MouseScrollDelta::LineDelta(0.0, -3.0),
        phase: TouchPhase::Moved,
    });
    let after = app.caret();
    println!(
        "WHEEL down3 scroll={} max_scroll={}",
        after.scroll, after.max_scroll
    );
    assert!(after.scroll > 0.0, "向下滚轮必须增加滚动量");
    assert!(after.scroll <= after.max_scroll, "滚动量不得超过上限");
}

/// 合成 IME 预编辑 + 提交：预编辑只进视图态（不写正文），提交落在组合起点。
#[test]
fn synthetic_ime_preedit_and_commit_land_at_caret() {
    let mut app = QaApp::new("第一段正文\n\n第二段正文\n");
    app.render();
    let paras = visible_paragraphs(&app);
    let target = paras[1];
    let y = block_mid_y(&mut app, target);
    click(&mut app, 8.0, y);
    let caret = app.caret_offset();
    let before = app.text();
    assert_eq!(
        app.block_index_at(caret),
        Some(target),
        "前置条件：光标应落在第二段"
    );

    app.window_event(WindowEvent::Ime(Ime::Preedit("zhong".into(), Some((0, 5)))));
    let pre = app.preedit();
    println!("PREEDIT caret={caret} preedit={pre:?}");
    assert_eq!(
        pre,
        Some(("zhong".to_string(), Some((0, 5)))),
        "组合串已挂载"
    );
    assert_eq!(app.text(), before, "组合期不得写正文");
    assert_eq!(app.caret_offset(), caret, "组合期光标不动");

    app.window_event(WindowEvent::Ime(Ime::Commit("中文".into())));
    let after = app.text();
    let expect = format!("{}{}{}", &before[..caret], "中文", &before[caret..]);
    println!("COMMIT caret={caret} -> caret={}", app.caret_offset());
    assert!(app.preedit().is_none(), "提交后组合态必须清空");
    assert_eq!(after, expect, "上屏必须落在组合起点");
    assert_eq!(
        app.caret_offset(),
        caret + "中文".len(),
        "提交后光标停在上屏文本之后"
    );
}

/// IME 组合串的**像素**落位：带 preedit 与不带 preedit 的帧差异只出现在光标所在行。
#[test]
fn ime_preedit_pixels_stay_on_caret_line() {
    let mut app = QaApp::new("第一段正文\n\n第二段正文 abc\n");
    app.render();
    let paras = visible_paragraphs(&app);
    let target = paras[1];
    let y = block_mid_y(&mut app, target);
    click(&mut app, 8.0, y);
    let (_, clean) = {
        let (w, h, px) = app.render_pixels();
        ((w, h), px)
    };

    app.window_event(WindowEvent::Ime(Ime::Preedit("zhong".into(), Some((0, 5)))));
    let caret = app.caret();
    let (w, h, dirty) = app.render_pixels();
    assert_eq!(clean.len(), dirty.len(), "两帧尺寸必须一致");
    assert_eq!(clean.len() as u32, w * h);

    let mut diff_rows = Vec::new();
    for row in 0..h {
        let lo = (row * w) as usize;
        let hi = lo + w as usize;
        if clean[lo..hi] != dirty[lo..hi] {
            diff_rows.push(row);
        }
    }
    println!(
        "PREEDIT_PIXELS caret_y={:.1} caret_h={:.1} diff_rows={diff_rows:?}",
        caret.y, caret.h
    );
    assert!(
        !diff_rows.is_empty(),
        "组合串必须真的参与绘制（帧应有差异）"
    );
    let (top, bottom) = (caret.y.floor(), caret.y + caret.h);
    assert!(
        diff_rows
            .iter()
            .all(|r| (*r as f32) >= top && (*r as f32) < bottom),
        "组合串像素必须只影响光标所在行：diff={diff_rows:?} 行带=[{top},{bottom})"
    );
}

// ---------------------------------------------------------------------------
// F-01 回归：真实 CursorMoved 必须让 chrome 从退场态恢复
// ---------------------------------------------------------------------------

/// ST6 V3：`qa::set_pointer` 绕过真实事件入口，需用 `WindowEvent::CursorMoved`
/// 证明 `pointer_known` 的接线；删掉该赋值时本用例必须变红。
#[test]
fn real_cursor_moved_reveals_chrome_from_retreat() {
    let mut app = QaApp::new("# t\n\n正文\n");
    let t0 = Instant::now();
    app.tick(t0);
    app.tick(t0 + Duration::from_millis(1000));
    app.tick(t0 + Duration::from_millis(1140));
    app.render();
    assert_eq!(app.chrome_state(), QaChromeState::Hidden, "启动态先离场");

    cursor_moved(&mut app, 400.0, 5.0); // 真实 winit 事件，不经过 qa::set_pointer
    app.tick(t0 + Duration::from_millis(1150));
    app.tick(t0 + Duration::from_millis(1166));
    app.tick(t0 + Duration::from_millis(1280));
    app.render();
    assert_eq!(
        app.chrome_state(),
        QaChromeState::Revealed,
        "真实指针进入命中带必须召回 chrome"
    );
}

// ---------------------------------------------------------------------------
// 阻塞项
// ---------------------------------------------------------------------------

/// 真实上屏（softbuffer `present`）需要 `EventLoop` + 窗口 HWND，headless 无法构造 `Surface`。
/// 这不影响 Q1/Q2 的结论：取帧与事件注入都发生在 `render()` 之前/之中，与呈现无关；
/// 失败点仅"像素进窗口"这一段，`paint/mod.rs::present` 在无 surface 时直接返回 false。
#[ignore = "阻塞点：softbuffer Surface 需要真实窗口（EventLoop/HWND），headless 无法构造"]
#[test]
fn present_to_window_requires_real_surface() {
    unimplemented!("需真机窗口；headless 下无 Surface 可构造");
}
