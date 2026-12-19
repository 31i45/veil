//! 浮层零位移与停靠面板回归（阶段 3 / B1）。
//!
//! 契约：浮层（菜单/查找/提示）以覆盖方式绘制，不改变正文视口与块布局；
//! 停靠面板（大纲）按 `PANEL_W` 预留版心，但不得改变块缓存与滚动位置。

use super::*;

/// 浮层绘制范围（含投影外扩）：Float 档阴影最大外扩 + 向下偏移。
fn with_shadow(rect: crate::geometry::Rect, scale: f32) -> (i32, i32, i32, i32) {
    use crate::theme::surface;
    let spread = (surface::SHADOW_FLOAT
        .iter()
        .map(|(s, _)| *s)
        .fold(0.0f32, f32::max)
        * scale)
        .ceil() as i32
        + 1;
    let off = surface::shadow_offset_y(scale).ceil() as i32 + 1;
    (
        rect.x.floor() as i32 - spread,
        rect.y.floor() as i32 - spread,
        (rect.x + rect.w).ceil() as i32 + spread,
        (rect.y + rect.h).ceil() as i32 + spread + off,
    )
}

/// 断言矩形之外的像素与基线逐字节相同；返回矩形内发生变化的像素数。
fn assert_only_bounds_changed(
    base: &[u32],
    now: &[u32],
    w: u32,
    h: u32,
    bounds: (i32, i32, i32, i32),
    what: &str,
) -> usize {
    assert_eq!(base.len(), now.len(), "{what}: 帧长度变化");
    let (x0, y0, x1, y1) = bounds;
    let mut changed = 0usize;
    for y in 0..h {
        for x in 0..w {
            let i = (y as usize) * (w as usize) + x as usize;
            let inside = (x as i32) >= x0 && (x as i32) < x1 && (y as i32) >= y0 && (y as i32) < y1;
            if inside {
                if base[i] != now[i] {
                    changed += 1;
                }
            } else {
                assert_eq!(
                    base[i], now[i],
                    "{what}: 浮层矩形外像素被改动 (x={x}, y={y})"
                );
            }
        }
    }
    changed
}

/// 三类浮层（菜单 / 查找 / 提示）在同一文档同一光标下都不得推动正文：
/// 浮层矩形外像素逐字节等于基线，视口与版心宽不变；关闭后整帧可逆。
#[test]
fn overlays_do_not_shift_body_pixels() {
    let store = MemStore::default();
    let text = "# 标题\n\n第一段正文内容足够可见。\n\n第二段正文内容。\n\n第三段正文内容。\n";
    let mut a = app(text, Some("a.md"), false, &store);
    a.window_state.test_size = Some((900, 700));
    a.editor.apply(Intent::MoveDocEnd).unwrap();
    // 光标闪烁会让「开→关」比对引入与浮层无关的差异：固定为不可见。
    a.cursor_visible = false;

    a.paint();
    let (win_w, win_h) = a.win_size();
    let scale = a.input_state.scale;
    let base = a.window_state.frame.as_ref().unwrap().pixels.clone();
    let base_cw = a.content_width();
    let base_vp = a.viewport();
    let check_viewport = |a: &App, what: &str| {
        assert_eq!(a.content_width(), base_cw, "{what}: 版心宽被浮层改变");
        let vp = a.viewport();
        assert_eq!(
            (vp.x, vp.y, vp.w, vp.h),
            (base_vp.x, base_vp.y, base_vp.w, base_vp.h),
            "{what}: 正文视口被浮层改变"
        );
    };

    // a) 菜单：绘制路径与回归测试共用 `popup_layout_bounded`（同一矩形口径）。
    a.ui_state.chrome.open = Some(0);
    a.paint();
    let recent = a.recent_labels();
    let p = chrome::popup_layout_bounded(
        0,
        scale,
        &recent,
        win_w as f32,
        win_h as f32,
        a.ui_state.chrome.popup_scroll,
    );
    // 展开中的菜单标题会换成按下色：它属于菜单浮层自身的装饰，合并进浮层矩形。
    let (_, title_x, title_w) = chrome::menu_bar_rects(scale)[0];
    let title_right = title_x + title_w;
    let popup_right = p.x + p.w;
    let menu_rect = crate::geometry::Rect {
        x: p.x.min(title_x),
        y: 0.0,
        w: popup_right.max(title_right) - p.x.min(title_x),
        h: p.y + p.h,
    };
    let frame = a.window_state.frame.as_ref().unwrap();
    let changed = assert_only_bounds_changed(
        &base,
        &frame.pixels,
        win_w,
        win_h,
        with_shadow(menu_rect, scale),
        "菜单",
    );
    assert!(changed > 0, "菜单浮层必须真的绘制像素");
    check_viewport(&a, "菜单");
    a.ui_state.chrome.close();
    a.paint();
    assert_eq!(
        a.window_state.frame.as_ref().unwrap().pixels,
        base,
        "关闭菜单后整帧像素必须可逆"
    );

    // b) 查找：查询行与替换行（即便替换行未展开）包络外扩后作为浮层矩形。
    a.perform_menu(MenuAction::Find);
    a.cursor_visible = false;
    a.paint();
    let l = a.search_rect().expect("查找栏应已打开");
    let row = search::replace_layout(&l, scale).row;
    let bar_right = l.bar.x + l.bar.w;
    let row_right = row.x + row.w;
    let bar_bottom = l.bar.y + l.bar.h;
    let row_bottom = row.y + row.h;
    let search_rect = crate::geometry::Rect {
        x: l.bar.x.min(row.x),
        y: l.bar.y.min(row.y),
        w: bar_right.max(row_right) - l.bar.x.min(row.x),
        h: bar_bottom.max(row_bottom) - l.bar.y.min(row.y),
    };
    let frame = a.window_state.frame.as_ref().unwrap();
    let changed = assert_only_bounds_changed(
        &base,
        &frame.pixels,
        win_w,
        win_h,
        with_shadow(search_rect, scale),
        "查找",
    );
    assert!(changed > 0, "查找栏必须真的绘制像素");
    check_viewport(&a, "查找");
    a.close_search();
    a.paint();
    assert_eq!(
        a.window_state.frame.as_ref().unwrap().pixels,
        base,
        "关闭查找栏后整帧像素必须可逆"
    );

    // c) 提示：足够长的通知必然升级为状态栏上方的浮层（完整呈现、不省略）。
    let notice = "这是一段很长的通知文本，用于验证提示浮层以覆盖方式绘制且不推动正文。".repeat(6);
    a.ui_state.chrome.notify_error(&notice);
    a.paint();
    let card = chrome::notice_overlay_card(
        &mut a.engine,
        &a.ui_state.chrome.notice,
        win_w as f32,
        win_h as f32,
        scale,
    );
    let frame = a.window_state.frame.as_ref().unwrap();
    let changed = assert_only_bounds_changed(
        &base,
        &frame.pixels,
        win_w,
        win_h,
        with_shadow(card, scale),
        "提示",
    );
    assert!(changed > 0, "提示浮层必须真的绘制像素");
    check_viewport(&a, "提示");
    a.ui_state.chrome.notice.clear();
    a.ui_state.chrome.notice_kind_text.clear();
    a.paint();
    assert_eq!(
        a.window_state.frame.as_ref().unwrap().pixels,
        base,
        "提示消退后整帧像素必须可逆"
    );
}

/// 块几何快照：`(id, top, height)` 逐项比对，锁住「停靠不重排纵向布局」。
fn block_snapshot(a: &App) -> Vec<(BlockId, f32, f32)> {
    a.index
        .blocks
        .iter()
        .map(|g| (g.id, g.top, g.height))
        .collect()
}

/// 大纲是停靠面板：开启时版心精确收窄 `PANEL_W`，但块缓存/纵向布局与滚动位置不变；
/// 关闭后全部恢复。浮层矩形外逐字节要求只适用于真浮层，不适用于被收窄的正文。
#[test]
fn outline_dock_keeps_blocks_and_scroll() {
    let store = MemStore::default();
    let mut text = String::from("# 标题\n\n");
    for i in 0..80 {
        text.push_str(&format!("段落{i}\n\n"));
    }
    let mut a = app(&text, None, false, &store);
    // 取真正窄窗口（不触达可读列宽上限）：开面板后版心精确减去面板宽。
    a.window_state.test_size = Some((640, 700));
    // 短行在两种版心宽下都不会折行，因此块高/top 只应保持不变。
    a.window_state.scroll_y = 120.0;
    a.window_state.goal_y = 120.0;
    a.paint();
    // 先全量排版再取快照：懒排版会把视口外块留在估算高度，那不是「重排」；
    // 这里比较真实几何，验证停靠只改版心宽、不改纵向布局。
    a.ensure_layouts_all();
    a.recompute_geometry();
    a.paint();

    let base_cw = a.content_width();
    let base_vp = a.viewport();
    let base_scroll = a.window_state.scroll_y;
    assert!(base_scroll > 0.0, "测试文档须可滚动");
    let base_blocks = block_snapshot(&a);
    assert!(base_blocks.len() > 80, "文档须含标题与多段正文");

    a.toggle_outline();
    a.paint();
    a.ensure_layouts_all();
    a.recompute_geometry();
    a.paint();
    assert!(a.ui_state.outline.open, "大纲应已开启");
    assert!(
        (base_cw - a.content_width() - outline::PANEL_W * a.input_state.scale).abs() < 0.01,
        "开启大纲后版心宽须精确减去 PANEL_W"
    );
    let vp = a.viewport();
    assert_eq!(
        (vp.x, vp.y, vp.w, vp.h),
        (base_vp.x, base_vp.y, base_vp.w, base_vp.h),
        "停靠面板不得改变正文视口"
    );
    assert_eq!(
        a.window_state.scroll_y, base_scroll,
        "开启大纲不得改变滚动位置"
    );
    assert_eq!(
        block_snapshot(&a),
        base_blocks,
        "开启大纲不得改变块缓存/纵向布局"
    );

    a.toggle_outline();
    a.paint();
    a.ensure_layouts_all();
    a.recompute_geometry();
    a.paint();
    assert!(!a.ui_state.outline.open, "大纲应已关闭");
    assert!(
        (a.content_width() - base_cw).abs() < 0.01,
        "关闭大纲后版心宽须恢复"
    );
    assert_eq!(
        a.window_state.scroll_y, base_scroll,
        "关闭大纲不得改变滚动位置"
    );
    assert_eq!(
        block_snapshot(&a),
        base_blocks,
        "关闭大纲后块缓存/纵向布局须恢复"
    );
}
