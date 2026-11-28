//! PDF 对象与绘制指令写入：位图 XObject、颜色/文本/线条/矩形指令与内容流。

use pdf_writer::types::Predictor;
use pdf_writer::{Filter, Name, Pdf, Ref};

use super::font::{FontResource, TextMetrics};
use super::page::y_from_top;
/// 已解码位图（RGB8，行主序）。`px_to_pt` 把像素换算为排版点数（图片按 96dpi，公式按渲染 dpi）。
#[derive(Clone)]
pub struct ImageData {
    pub w: u32,
    pub h: u32,
    pub rgb: Vec<u8>,
    /// 图顶到基线的像素数（行内公式对齐用）。
    pub baseline_px: f32,
    pub px_to_pt: f32,
}

impl ImageData {
    pub fn pt_w(&self) -> f32 {
        self.w as f32 * self.px_to_pt
    }

    pub fn pt_h(&self) -> f32 {
        self.h as f32 * self.px_to_pt
    }

    pub fn baseline_pt(&self) -> f32 {
        self.baseline_px * self.px_to_pt
    }
}
/// 图像样本 Flate 压缩阈值：原始 RGB ≥ 64 KiB 才压缩，小图保持原始写入避免无谓 CPU。
pub(super) const IMAGE_COMPRESS_MIN_BYTES: usize = 64 * 1024;

/// 拼接 PNG 中所有 IDAT 块的数据。PNG 的 IDAT 是单一 zlib 流的连续切片，
/// 拼接结果可直接交给 PDF `FlateDecode` 解码。
fn png_idat_stream(png: &[u8]) -> Option<Vec<u8>> {
    const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
    if png.get(..8)? != SIGNATURE {
        return None;
    }
    let mut pos = 8;
    let mut zlib = Vec::new();
    while pos + 8 <= png.len() {
        let len = u32::from_be_bytes([png[pos], png[pos + 1], png[pos + 2], png[pos + 3]]) as usize;
        let kind = &png[pos + 4..pos + 8];
        let data_end = pos.checked_add(8)?.checked_add(len)?;
        if data_end + 4 > png.len() {
            return None;
        }
        if kind == b"IDAT" {
            zlib.extend_from_slice(&png[pos + 8..data_end]);
        } else if kind == b"IEND" {
            break;
        }
        pos = data_end + 4;
    }
    (!zlib.is_empty()).then_some(zlib)
}

/// 把 RGB8 样本编码成 PNG（每行 NoFilter）并取出完整 zlib 流，供 PDF
/// `FlateDecode` + `Predictor 15` 使用。返回 None 表示无需压缩（样本过小）、
/// 通道数不符或编码失败，调用方应回退到原始写入。
pub(super) fn compress_image_samples(rgb: &[u8], w: u32, h: u32) -> Option<Vec<u8>> {
    if rgb.len() < IMAGE_COMPRESS_MIN_BYTES {
        return None;
    }
    // 只接受严格的 RGB8 行主序样本，通道数不一致时保守回退。
    let expected = (w as usize).checked_mul(h as usize)?.checked_mul(3)?;
    if rgb.len() != expected {
        return None;
    }

    let mut png_bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png_bytes, w, h);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        // NoFilter 让每行以字节 0 开头，正是 PDF Predictor 15 的 PNG 行格式。
        encoder.set_filter(png::Filter::NoFilter);
        let mut writer = encoder.write_header().ok()?;
        writer.write_image_data(rgb).ok()?;
        writer.finish().ok()?;
    }
    png_idat_stream(&png_bytes)
}

/// 写入一张 RGB8 位图 XObject：≥64 KiB 的大图压成 FlateDecode + PNG predictor，
/// 编码失败或小图回退原始写入，导出不因压缩失败而失败。
pub(super) fn write_image_xobject(pdf: &mut Pdf, image_ref: Ref, img: &ImageData) {
    if let Some(samples) = compress_image_samples(&img.rgb, img.w, img.h) {
        let mut x = pdf.image_xobject(image_ref, &samples);
        x.width(img.w as i32)
            .height(img.h as i32)
            .color_space_name(Name(b"DeviceRGB"))
            .bits_per_component(8)
            .filter(Filter::FlateDecode);
        let mut parms = x.decode_parms();
        parms
            .predictor(Predictor::PngOptimum)
            .colors(3)
            .bits_per_component(8)
            .columns(img.w as i32);
    } else {
        let mut x = pdf.image_xobject(image_ref, &img.rgb);
        x.width(img.w as i32)
            .height(img.h as i32)
            .color_space_name(Name(b"DeviceRGB"))
            .bits_per_component(8);
    }
}
/// 一段同一样式的文本。`x`/`y` 为页面顶部起算，`y` 是基线。
#[derive(Clone, Debug)]
pub struct TextRun {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    pub text: String,
    pub bold: bool,
    pub italic: bool,
    pub monospace: bool,
    pub underline: bool,
    pub strike: bool,
    pub highlight: Option<[u8; 3]>,
    pub color: [u8; 3],
}

#[derive(Clone, Debug)]
pub enum DrawOp {
    Text(TextRun),
    Rect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: [u8; 3],
    },
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        width: f32,
        color: [u8; 3],
    },
    Image {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        id: usize,
    },
}
fn color_cmd(c: [u8; 3], stroke: bool) -> String {
    let f = |v: u8| v as f32 / 255.0;
    format!(
        "{:.3} {:.3} {:.3} {}",
        f(c[0]),
        f(c[1]),
        f(c[2]),
        if stroke { "RG" } else { "rg" }
    )
}
/// 把一段文本按「主字体能否覆盖」切成若干 (是否用回退字体, 片段)。
/// 缺字且回退字体也无字形时仍留在主字体（走 `?` 兜底）。
#[cfg(test)]
pub(super) fn split_font_runs(
    text: &str,
    primary: &FontResource,
    fallback: Option<&FontResource>,
) -> Vec<(bool, String)> {
    let mut runs: Vec<(bool, String)> = Vec::new();
    for c in text.chars() {
        let use_fb = !primary.covers(c) && fallback.is_some_and(|f| f.covers(c));
        match runs.last_mut() {
            Some((fb, s)) if *fb == use_fb => s.push(c),
            _ => runs.push((use_fb, c.to_string())),
        }
    }
    runs
}
/// 把一段文本按「第几个字体覆盖该字符」切成若干 (字体下标, 片段)。
/// 下标 0 = 主字体，1..=n = 回退字体（/F2../Fn）。所有字体都不覆盖时留在主字体。
fn split_font_runs_multi(text: &str, fonts: &[&FontResource]) -> Vec<(usize, String)> {
    let mut runs: Vec<(usize, String)> = Vec::new();
    for c in text.chars() {
        let idx = fonts.iter().position(|f| f.covers(c)).unwrap_or(0);
        match runs.last_mut() {
            Some((i, s)) if *i == idx => s.push(c),
            _ => runs.push((idx, c.to_string())),
        }
    }
    runs
}
/// 内容流（测试用两字体快捷入口）：主字体 + 可选单一回退字体。
#[cfg(test)]
pub(super) fn content_stream(
    page: &[DrawOp],
    font: &FontResource,
    fallback: Option<&FontResource>,
) -> Vec<u8> {
    let fallbacks: Vec<&FontResource> = fallback.into_iter().collect();
    content_stream_with_fonts_and_mono(page, font, &fallbacks, None)
}
/// 内容流：文本按字体覆盖能力切 run，逐段切换 `/F1`、`/F2`…
/// 保证 emoji、CJK 扩展 B 等主字体缺字仍以真实字形与 ToUnicode 输出。
pub(super) fn content_stream_with_fonts_and_mono(
    page: &[DrawOp],
    font: &FontResource,
    fallbacks: &[&FontResource],
    monospace: Option<&FontResource>,
) -> Vec<u8> {
    let mut out = String::new();
    for op in page {
        match op {
            DrawOp::Rect { x, y, w, h, color } => {
                out.push_str(&format!(
                    "{} {x:.2} {:.2} {w:.2} {h:.2} re f\n",
                    color_cmd(*color, false),
                    y_from_top(y + h)
                ));
            }
            DrawOp::Line {
                x1,
                y1,
                x2,
                y2,
                width,
                color,
            } => {
                out.push_str(&format!(
                    "{} {:.2} w {x1:.2} {:.2} m {x2:.2} {:.2} l S\n",
                    color_cmd(*color, true),
                    width,
                    y_from_top(*y1),
                    y_from_top(*y2)
                ));
            }
            DrawOp::Image { x, y, w, h, id } => {
                out.push_str(&format!(
                    "q {w:.2} 0 0 {h:.2} {x:.2} {:.2} cm /Im{id} Do Q\n",
                    y_from_top(y + h)
                ));
            }
            DrawOp::Text(t) => {
                // inline code 优先尝试真实等宽字体；其缺字仍按主字体、Unicode 回退链处理。
                let mut fonts: Vec<&FontResource> = Vec::new();
                let mut names: Vec<String> = Vec::new();
                if t.monospace {
                    if let Some(mono) = monospace {
                        fonts.push(mono);
                        names.push("FM".into());
                    }
                }
                fonts.push(font);
                names.push("F1".into());
                for (i, f) in fallbacks.iter().enumerate() {
                    fonts.push(*f);
                    names.push(format!("F{}", i + 2));
                }
                let runs = split_font_runs_multi(&t.text, &fonts);
                let tw: f32 = runs
                    .iter()
                    .map(|(fi, s)| fonts[*fi].text_width(s, t.size))
                    .sum();
                if let Some(bg) = t.highlight {
                    out.push_str(&format!(
                        "{} {:.2} {:.2} {:.2} {:.2} re f\n",
                        color_cmd(bg, false),
                        t.x,
                        y_from_top(t.y + t.size * 0.28),
                        tw,
                        t.size * 1.28
                    ));
                }
                let tm_y = y_from_top(t.y);
                out.push_str("BT\n");
                if t.bold {
                    // 用「填充+描边」加粗，避免二次绘制造成笔画重影。
                    out.push_str(&format!("{}\n", color_cmd(t.color, true)));
                    out.push_str(&format!("{:.2} w 2 Tr\n", t.size * 0.028));
                }
                let mut x = t.x;
                for (fi, text) in runs {
                    let f = fonts[fi];
                    let tm = if t.italic {
                        format!("1 0 0.24 1 {x:.2} {tm_y:.2} Tm")
                    } else {
                        format!("1 0 0 1 {x:.2} {tm_y:.2} Tm")
                    };
                    let name = &names[fi];
                    out.push_str(&format!("/{name} {:.2} Tf\n", t.size));
                    out.push_str(&format!("{}\n", color_cmd(t.color, false)));
                    out.push_str(&format!("{tm}\n"));
                    out.push_str(&format!("{} Tj\n", f.encode_cid_hex(&text)));
                    x += f.text_width(&text, t.size);
                }
                if t.bold {
                    out.push_str("0 Tr\n");
                }
                out.push_str("ET\n");

                if t.underline {
                    out.push_str(&format!(
                        "{} {:.2} w {:.2} {:.2} m {:.2} {:.2} l S\n",
                        color_cmd(t.color, true),
                        0.6,
                        t.x,
                        y_from_top(t.y + t.size * 0.14),
                        t.x + tw,
                        y_from_top(t.y + t.size * 0.14)
                    ));
                }
                if t.strike {
                    let y = y_from_top(t.y + t.size * 0.32);
                    out.push_str(&format!(
                        "{} {:.2} w {:.2} {y:.2} m {:.2} {y:.2} l S\n",
                        color_cmd(t.color, true),
                        0.6,
                        t.x,
                        t.x + tw
                    ));
                }
            }
        }
    }
    out.into_bytes()
}
