//! 视觉回归门禁（P1）：字号/行高/段距/内边距/标题字阶/DPI 吸附。
//!
//! 这些断言只读令牌，不依赖字体光栅；任何视觉改动若偏离契约 §3 的像素表，
//! 会在这里以具体数值失败，而不是等到真机截图才发现版式漂移。

use crate::tokens::{doc, typography};
use crate::type_scale::{screen_heading_line_height, screen_heading_scale};

/// 正文与代码：16/26（1.625）、14/21（1.5）。
#[test]
fn body_and_code_metrics_match_contract() {
    assert_eq!(typography::BODY_SIZE, 16.0);
    assert_eq!(typography::BODY_LINE_HEIGHT, 26.0);
    assert_eq!(
        typography::BODY_LINE_HEIGHT / typography::BODY_SIZE,
        1.625,
        "正文行高/字号必须为 1.625"
    );
    assert_eq!(typography::CODE_SIZE, 14.0);
    assert_eq!(typography::CODE_LINE_HEIGHT, 21.0);
    assert_eq!(
        typography::CODE_LINE_HEIGHT / typography::CODE_SIZE,
        1.5,
        "代码行高/字号必须为 1.5"
    );
}

/// 段距：空行 8 + 段距 8，段间基线距 42px（26 + 8 + 8）。
#[test]
fn paragraph_rhythm_is_42px_baseline_delta() {
    assert_eq!(doc::BLANK_LINE_H, 8.0);
    assert_eq!(doc::PARA_GAP, 8.0);
    assert_eq!(
        typography::BODY_LINE_HEIGHT + doc::BLANK_LINE_H + doc::PARA_GAP,
        42.0
    );
    // 标题与正文的基线距同节奏：26 + HEADING_GAP(16) = 42。
    assert_eq!(doc::HEADING_GAP, 16.0);
    assert_eq!(typography::BODY_LINE_HEIGHT + doc::HEADING_GAP, 42.0);
}

/// 屏幕标题字阶：32 / 26 / 22 / 19 / 16 / 16，H5/H6 归并到正文档。
#[test]
fn heading_pixels_match_contract() {
    let expected = [32.0f32, 26.0, 22.0, 19.0, 16.0, 16.0];
    for (i, want) in expected.iter().enumerate() {
        let level = i as u8 + 1;
        let px = typography::BODY_SIZE * screen_heading_scale(level);
        assert_eq!(px, *want, "H{level} 必须为 {want}px，实际 {px}");
    }
    assert_eq!(
        screen_heading_scale(5),
        screen_heading_scale(6),
        "H5/H6 必须归并到同一档"
    );
}

/// 表格 12×8、代码卡 12×8、列表一级缩进 24（真实 x 缩进见 app_tests）。
#[test]
fn container_padding_and_list_indent_match_contract() {
    assert_eq!(doc::TABLE_PAD_X, 12.0);
    assert_eq!(doc::TABLE_PAD_Y, 8.0);
    assert_eq!(doc::CODE_PAD_X, 12.0);
    assert_eq!(doc::CODE_PAD_Y, 8.0);
    assert_eq!(doc::LIST_INDENT, 24.0);
}

/// 标题行高独立于正文字号：H1 32/38；逐级行高 ≥ 字号 + 5px。
#[test]
fn heading_line_heights_are_not_body_26() {
    let px = [32.0f32, 26.0, 22.0, 19.0, 16.0, 16.0];
    for (i, size) in px.iter().enumerate() {
        let lh = screen_heading_line_height(i as u8 + 1);
        assert!(
            lh >= size + 5.0,
            "H{} 行高 {lh} 相对字号 {size} 过紧",
            i + 1
        );
    }
    assert_eq!(screen_heading_line_height(1), 38.0, "H1 必须为 32/38");
}

/// 100/125/150/200% DPI：标尺按线性缩放，**不做整数吸附**；
/// 吸附只发生在绘制矩形，不改变行高/字号标尺。
#[test]
fn dpi_scale_matrix_is_linear() {
    // (名称, 基准, 100%, 125%, 150%, 200%)：与契约 §3.4 的线性值逐项一致。
    let matrix: [(&str, f32, [f32; 4]); 7] = [
        (
            "正文行高",
            typography::BODY_LINE_HEIGHT,
            [26.0, 32.5, 39.0, 52.0],
        ),
        ("空行", doc::BLANK_LINE_H, [8.0, 10.0, 12.0, 16.0]),
        ("段距", doc::PARA_GAP, [8.0, 10.0, 12.0, 16.0]),
        ("列表缩进", doc::LIST_INDENT, [24.0, 30.0, 36.0, 48.0]),
        ("表格横向内边距", doc::TABLE_PAD_X, [12.0, 15.0, 18.0, 24.0]),
        (
            "代码行高",
            typography::CODE_LINE_HEIGHT,
            [21.0, 26.25, 31.5, 42.0],
        ),
        (
            "H1",
            typography::BODY_SIZE * screen_heading_scale(1),
            [32.0, 40.0, 48.0, 64.0],
        ),
    ];
    for (name, base, want) in matrix {
        for (i, scale) in [1.0f32, 1.25, 1.5, 2.0].into_iter().enumerate() {
            let got = base * scale;
            assert!(
                (got - want[i]).abs() < 1e-6,
                "{name} 在 {scale}× 的线性值应为 {}，实际 {got}",
                want[i]
            );
        }
    }
}
