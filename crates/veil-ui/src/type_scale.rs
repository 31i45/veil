//! 字号比值与线宽语义的唯一来源（视觉契约 §3.2 / §四）。
//!
//! 标题以**纸面字号表**为唯一基准：纸面（PDF）全额使用 H1–H6 六档，
//! 屏幕（`view::layout::block_scale`）按级别上限夹取。两侧都从本模块派生，
//! 禁止再各写一套字面量。
//!
//! 线宽只做语义再导出，数值仍以 `tokens` 中的常量为唯一来源（此处不复制数字）。

/// 纸面正文字号（pt）：标题基准比值的除数。
pub const PAPER_BODY_PX: f32 = 11.0;

/// 纸面 H1–H6 字号（pt）：唯一基准表（契约 §3.2，冻结）。
pub const PAPER_HEADING_PX: [f32; 6] = [22.0, 18.0, 15.5, 14.0, 13.0, 12.5];

/// 纸面代码字号相对正文的比值（契约 §3.3：11.0 × 0.875 = 9.625）。
pub const PAPER_CODE_RATIO: f32 = 0.875;

/// 纸面表格字号相对正文的比值（契约 §3.3：11.0 × 0.8 = 8.8）。
pub const PAPER_TABLE_RATIO: f32 = 0.8;

/// 纸面代码字号（pt）：由正文乘固定比值派生，禁止另写任意字面量。
pub const fn paper_code_size() -> f32 {
    PAPER_BODY_PX * PAPER_CODE_RATIO
}

/// 纸面表格字号（pt）：由正文乘固定比值派生，禁止另写任意字面量。
pub const fn paper_table_size() -> f32 {
    PAPER_BODY_PX * PAPER_TABLE_RATIO
}

/// 屏幕 H1–H6 比值上限（契约 §3.2 的 cap 列，冻结）。
/// 正文 16px × 上限 = 32 / 26 / 22 / 19 / 16 / 16（H5/H6 归并到正文档）。
pub const SCREEN_HEADING_CAP: [f32; 6] = [2.0, 1.625, 1.375, 1.1875, 1.0, 1.0];

/// 屏幕 H1–H6 行高（物理像素，契约 §3.2）。
/// H1 32px 若沿用正文 26px 会过紧；标题按各自字号给 1.19–1.38 的独立行高，
/// 其中 H1 = 38px（32 × 1.1875），保证不压到上行正文的下伸部。
pub const SCREEN_HEADING_LINE_HEIGHT: [f32; 6] = [38.0, 32.0, 28.0, 25.0, 22.0, 22.0];

/// 线宽 rail（3.0）：引用块左竖条、详情竖条。
pub use crate::tokens::doc::QUOTE_RAIL as rail;
/// 线宽 hairline（1.0）：分隔线、表格网格、边框、文字装饰线。
pub use crate::tokens::stroke::HAIRLINE as hairline;
/// 线宽 caret（2.0）：文本插入光标。
pub use crate::tokens::surface::CARET_WIDTH as caret;

// ===== 屏幕与导出共用的排版标尺（语义再导出，数值唯一来源仍是 `tokens`）=====
//
// HTML 导出曾经在格式串里另写一套 padding/margin 字面量，导致「屏幕上 12×8、
// 导出里 .4em .6em」这类静默漂移。下面按语义再导出 `tokens` 里的同一批常量，
// 导出 CSS 只允许引用这里，不得再写第二套数值。

/// 代码卡内边距（12 × 8）。
pub use crate::tokens::doc::CODE_PAD_X as code_pad_x;
pub use crate::tokens::doc::CODE_PAD_Y as code_pad_y;
pub use crate::tokens::doc::HEADING_GAP as heading_gap;
/// 表格单元格内边距（12 × 8）。
pub use crate::tokens::doc::TABLE_PAD_X as table_pad_x;
pub use crate::tokens::doc::TABLE_PAD_Y as table_pad_y;
/// 相邻块段距（8）、标题后间距（16）、空行高度（8）。
pub use crate::tokens::doc::{BLANK_LINE_H as blank_line_h, PARA_GAP as para_gap};
/// 引用块竖条内缩（8）与列表每级缩进（24）。
pub use crate::tokens::doc::{LIST_INDENT as list_indent, QUOTE_INSET as quote_inset};
/// Callout 浅底色透明度（10%）。
pub use crate::tokens::paint::CALLOUT_TINT_ALPHA as callout_tint_alpha;
/// 正文字号 / 行高（16 / 26）。
pub use crate::tokens::typography::BODY_LINE_HEIGHT as body_line_height;
pub use crate::tokens::typography::BODY_SIZE as body_size;
/// 代码字号 / 行高（14 / 21）。
pub use crate::tokens::typography::CODE_LINE_HEIGHT as code_line_height;
pub use crate::tokens::typography::CODE_SIZE as code_size;

/// 标题级别索引：1..=6 直接取；越界（含 0 与 7+）按 6 处理，
/// 与既有 `heading_size` 的 `_ => 12.5` 一致。
fn heading_index(level: u8) -> usize {
    match level {
        1..=6 => level as usize - 1,
        _ => 5,
    }
}

/// 纸面标题字号（pt）：H1–H6 = 22.0 / 18.0 / 15.5 / 14.0 / 13.0 / 12.5。
pub fn paper_heading_size(level: u8) -> f32 {
    PAPER_HEADING_PX[heading_index(level)]
}

/// 屏幕标题字号倍率（相对正文字号）：`min(纸面比值, 级别上限)`。
pub fn screen_heading_scale(level: u8) -> f32 {
    let idx = heading_index(level);
    (PAPER_HEADING_PX[idx] / PAPER_BODY_PX).min(SCREEN_HEADING_CAP[idx])
}

/// 屏幕标题行高（物理像素）：H1 38 / H2 32 / H3 28 / H4 25 / H5–H6 22。
pub fn screen_heading_line_height(level: u8) -> f32 {
    SCREEN_HEADING_LINE_HEIGHT[heading_index(level)]
}

#[cfg(test)]
mod tests {
    use super::{
        paper_code_size, paper_heading_size, paper_table_size, screen_heading_scale, PAPER_BODY_PX,
        PAPER_CODE_RATIO, PAPER_HEADING_PX, PAPER_TABLE_RATIO,
    };
    use crate::tokens::typography::BODY_SIZE;

    /// 屏幕比值必须精确等于新字阶（H1–H6：32 / 26 / 22 / 19 / 16 / 16）。
    #[test]
    fn screen_heading_scale_matches_contract_targets() {
        let expected = [2.0f32, 1.625, 1.375, 1.1875, 1.0, 1.0];
        for (i, want) in expected.iter().enumerate() {
            let level = i as u8 + 1;
            assert_eq!(
                screen_heading_scale(level),
                *want,
                "H{level} 屏幕比值必须保持 {want}"
            );
        }
    }

    /// 纸面字号必须精确等于重构前的字面量（H1–H6）。
    #[test]
    fn paper_heading_size_matches_legacy_literals() {
        let expected = [22.0f32, 18.0, 15.5, 14.0, 13.0, 12.5];
        assert_eq!(PAPER_HEADING_PX, expected);
        for (i, want) in expected.iter().enumerate() {
            let level = i as u8 + 1;
            assert_eq!(
                paper_heading_size(level),
                *want,
                "H{level} 纸面字号必须保持 {want}"
            );
        }
    }

    /// 越界级别按 6 处理（与既有 `_ => 12.5` 一致）。
    #[test]
    fn out_of_range_levels_fall_back_to_h6() {
        for level in [0u8, 7, 9, u8::MAX] {
            assert_eq!(paper_heading_size(level), paper_heading_size(6));
            assert_eq!(screen_heading_scale(level), screen_heading_scale(6));
        }
    }

    /// 屏幕实际像素（正文 16 × scale）逐级等于契约目标。
    #[test]
    fn screen_heading_pixels_match_contract_targets() {
        assert_eq!(BODY_SIZE, 16.0);
        assert_eq!(PAPER_BODY_PX, 11.0);
        let expected = [32.0f32, 26.0, 22.0, 19.0, 16.0, 16.0];
        for (i, want) in expected.iter().enumerate() {
            let level = i as u8 + 1;
            let px = BODY_SIZE * screen_heading_scale(level);
            assert_eq!(px, *want, "H{level} 屏幕像素必须保持 {want}");
        }
    }

    /// 纸面代码字号由正文乘固定比值派生（契约 §3.3：11.0 × 0.875 = 9.625）。
    #[test]
    fn paper_code_size_derives_from_body_ratio() {
        assert_eq!(PAPER_BODY_PX, 11.0);
        assert_eq!(PAPER_CODE_RATIO, 0.875);
        assert_eq!(paper_code_size(), 9.625, "纸面代码字号必须精确等于 9.625pt");
        assert_eq!(
            paper_code_size(),
            PAPER_BODY_PX * PAPER_CODE_RATIO,
            "纸面代码字号必须等于正文 × 0.875"
        );
        assert_eq!(
            paper_code_size() / PAPER_BODY_PX,
            PAPER_CODE_RATIO,
            "纸面代码字号 / 正文必须等于 0.875"
        );
    }

    /// 纸面表格字号由正文乘固定比值派生（契约 §3.3：11.0 × 0.8 = 8.8）。
    #[test]
    fn paper_table_size_derives_from_body_ratio() {
        assert_eq!(PAPER_BODY_PX, 11.0);
        assert_eq!(PAPER_TABLE_RATIO, 0.8);
        assert!(
            (paper_table_size() - 8.8).abs() < 1e-4,
            "纸面表格字号必须约为 8.8pt，实际 {}",
            paper_table_size()
        );
        assert!(
            (paper_table_size() - PAPER_BODY_PX * PAPER_TABLE_RATIO).abs() < 1e-6,
            "纸面表格字号必须等于正文 × 0.8"
        );
        assert!(
            (paper_table_size() / PAPER_BODY_PX - PAPER_TABLE_RATIO).abs() < 1e-6,
            "纸面表格字号 / 正文必须等于 0.8"
        );
    }

    /// 导出 CSS 消费的排版标尺必须与屏幕逐值一致（同一来源，不允许导出侧另写一套）。
    #[test]
    fn export_metrics_match_screen_tokens() {
        use super::{
            blank_line_h, body_line_height, body_size, callout_tint_alpha, code_line_height,
            code_pad_x, code_pad_y, code_size, heading_gap, list_indent, para_gap, quote_inset,
            table_pad_x, table_pad_y,
        };
        // 字阶：正文 16/26、代码 14/21（契约 §3.1/§3.3）。
        assert_eq!(body_size, 16.0);
        assert_eq!(body_line_height, 26.0);
        assert_eq!(code_size, 14.0);
        assert_eq!(code_line_height, 21.0);
        // 段距与标题节奏：段距 8、标题后 16、空行 8（段间基线距 26 + 16 = 42）。
        assert_eq!(para_gap, 8.0);
        assert_eq!(blank_line_h, 8.0);
        assert_eq!(heading_gap, 16.0);
        assert_eq!(body_line_height + para_gap + blank_line_h, 42.0);
        // 内边距：代码卡与表格单元格同为 12 × 8。
        assert_eq!((code_pad_x, code_pad_y), (12.0, 8.0));
        assert_eq!((table_pad_x, table_pad_y), (12.0, 8.0));
        // 容器：引用内缩 8、列表缩进 24、Callout tint 10%。
        assert_eq!(quote_inset, 8.0);
        assert_eq!(list_indent, 24.0);
        assert_eq!(callout_tint_alpha, 0.10);
        // 线宽语义：rail 3 / hairline 1（导出与屏幕共用）。
        assert_eq!(super::rail, 3.0);
        assert_eq!(super::hairline, 1.0);
    }
}
