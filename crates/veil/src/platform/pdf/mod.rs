//! 原生 PDF 导出（Wave 4）：绘制原语 + Type0/CIDFontType2 + ToUnicode CMap + 多级书签。
//!
//! 本模块只负责「页面上的绘制指令 → PDF 字节」，版面由 `pdf_layout` 产出；
//! 两者分离让换行/分页可纯逻辑单测，不必依赖真实字体光栅。
//!
//! 依赖边界：pdf-writer / ttf-parser / subsetter 仅本模块使用。
//! 字体来源：运行时从 `C:\Windows\Fonts\` 读取 simhei.ttf → msyh.ttc → simsun.ttc 链。

#![allow(clippy::manual_find)]

mod font;
mod outline;
mod page;
mod writer;

#[allow(unused_imports)]
pub use font::{fallback_font_candidates, FontResource};
pub use font::{find_cjk_font, FontMetrics, TextMetrics};
pub use outline::OutlineItem;
#[allow(unused_imports)]
pub use page::y_from_top;
pub use page::{render_pages, A4_HEIGHT, A4_WIDTH};
pub use writer::{DrawOp, ImageData, TextRun};
// =============================================================================
// 单元测试
// =============================================================================

#[cfg(test)]
mod tests {
    use super::font::{
        build_to_unicode_cmap, find_fallback_font, find_monospace_font, load_fallback_fonts,
    };
    use super::writer::{
        compress_image_samples, content_stream, content_stream_with_fonts_and_mono,
        split_font_runs, write_image_xobject, IMAGE_COMPRESS_MIN_BYTES,
    };
    use super::*;
    use crate::platform::pdf_layout::{LinkAnnot, LinkTarget};
    use pdf_writer::{Pdf, Ref};
    use std::collections::HashMap;
    use std::path::Path;

    #[test]
    fn a4_dimensions_are_correct() {
        assert!((A4_WIDTH - 595.28).abs() < 0.01);
        assert!((A4_HEIGHT - 841.89).abs() < 0.01);
    }

    #[test]
    fn y_from_top_inverts_correctly() {
        assert!((y_from_top(0.0) - A4_HEIGHT).abs() < 0.01);
        assert!((y_from_top(A4_HEIGHT) - 0.0).abs() < 0.01);
    }

    #[test]
    fn to_unicode_cmap_formats_correctly() {
        let cid_to_char = vec!['\0', 'A', '中', '\0', '文', '😀'];
        let cmap = build_to_unicode_cmap(&cid_to_char);
        let s = String::from_utf8_lossy(&cmap);
        assert!(s.contains("/CIDSystemInfo"));
        assert!(s.contains("beginbfchar"));
        assert!(s.contains("<0001> <0041>"));
        assert!(s.contains("<0002> <4E2D>"));
        assert!(s.contains("<0004> <6587>"));
        assert!(
            s.contains("<0005> <D83DDE00>"),
            "BMP 外字符应映射为 UTF-16 代理对"
        );
    }

    #[test]
    fn to_unicode_cmap_chunks_by_100() {
        // 120 个 BMP 字符应拆成 100 + 20 两个块，单块不得超过规范上限。
        let chars: Vec<char> = (0x4E00u32..0x4E00 + 120)
            .filter_map(char::from_u32)
            .collect();
        let mut cid_to_char = vec!['\0'];
        cid_to_char.extend(chars);
        let s = String::from_utf8_lossy(&build_to_unicode_cmap(&cid_to_char)).to_string();
        assert!(s.contains("100 beginbfchar"));
        assert!(s.contains("20 beginbfchar"));
    }

    #[test]
    fn cid_fallback_and_widths_by_cid() {
        let mut char_to_cid = HashMap::new();
        char_to_cid.insert('\0', 0u16);
        char_to_cid.insert('?', 1u16);
        let mut widths = HashMap::new();
        widths.insert('?', 500.0f32);
        let font = FontResource {
            char_to_cid,
            cid_to_char: vec!['\0', '?'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "t".into(),
            widths,
        };
        // 无字形字符不得落到 CID 0/.notdef（否则宽度按 1em 且无 ToUnicode）。
        assert_eq!(font.cid_of('😀'), 1);
        assert_eq!(font.encode_cid_hex("A"), "<0001>");
        // /W 数组按 CID 顺序：CID 0 用 1000，CID 1 用真实 500。
        assert_eq!(font.widths_by_cid(), vec![1000.0, 500.0]);
    }

    #[test]
    fn content_stream_emits_ops() {
        let font = FontResource {
            char_to_cid: HashMap::new(),
            cid_to_char: vec!['\0'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "t".into(),
            widths: HashMap::new(),
        };
        let page = vec![
            DrawOp::Rect {
                x: 10.0,
                y: 20.0,
                w: 30.0,
                h: 40.0,
                color: [255, 0, 0],
            },
            DrawOp::Text(TextRun {
                x: 50.0,
                y: 100.0,
                size: 11.0,
                text: "A".into(),
                bold: true,
                italic: false,
                monospace: false,
                underline: true,
                strike: false,
                highlight: Some([240, 240, 240]),
                color: [0, 0, 0],
            }),
        ];
        let s = String::from_utf8_lossy(&content_stream(&page, &font, None)).to_string();
        assert!(s.contains("re f"), "矩形应输出 re f");
        assert!(s.contains("BT") && s.contains("Tj"), "文本应输出 BT/Tj");
        assert!(s.contains("Tm"), "文本应使用 Tm 定位");
    }

    #[cfg(windows)]
    #[test]
    fn font_candidates_exist_on_windows() {
        assert!(find_cjk_font().is_some(), "Windows 上应有可用 CJK 字体");
    }

    /// DEF-T09-E1-003：主字体缺字时按 run 切换到回退字体（/F2），
    /// 内容流保留真实 CID（而非 `?`），复制文本不失真。
    #[test]
    fn content_stream_switches_to_fallback_font_for_missing_glyphs() {
        let primary = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('A', 1), ('?', 2)]),
            cid_to_char: vec!['\0', 'A', '?'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "primary".into(),
            widths: HashMap::from([('A', 600.0f32), ('?', 500.0)]),
        };
        let fallback = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('😀', 1)]),
            cid_to_char: vec!['\0', '😀'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "emoji".into(),
            widths: HashMap::from([('😀', 1000.0f32)]),
        };
        let page = vec![DrawOp::Text(TextRun {
            x: 50.0,
            y: 100.0,
            size: 11.0,
            text: "A😀A".into(),
            bold: false,
            italic: false,
            monospace: false,
            underline: false,
            strike: false,
            highlight: None,
            color: [0, 0, 0],
        })];
        let s =
            String::from_utf8_lossy(&content_stream(&page, &primary, Some(&fallback))).to_string();
        assert!(s.contains("/F1"), "应有主字体 run: {s}");
        let after_fallback = s.split("/F2").nth(1).expect("emoji 应切到回退字体");
        assert!(
            after_fallback.contains("<0001> Tj"),
            "emoji 应写回退字体真实 CID 而非 ?: {s}"
        );
        assert!(
            !s.contains("<0002> Tj"),
            "不得把 emoji 降级为 `?` 的 CID: {s}"
        );
        // 同一文本在主字体下只写 /F1（回归：不要无条件引用 /F2）。
        let s = String::from_utf8_lossy(&content_stream(&page[..1], &primary, None)).to_string();
        assert!(!s.contains("/F2"), "{s}");
    }

    #[test]
    fn monospace_content_uses_fm_real_widths_and_unicode_fallbacks() {
        let primary = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('i', 1), ('m', 2), ('中', 3), ('?', 4)]),
            cid_to_char: vec!['\0', 'i', 'm', '中', '?'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "primary".into(),
            widths: HashMap::from([('i', 300.0f32), ('m', 700.0), ('中', 1000.0), ('?', 500.0)]),
        };
        let mono = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('i', 1), ('m', 2)]),
            cid_to_char: vec!['\0', 'i', 'm'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "mono".into(),
            widths: HashMap::from([('i', 600.0f32), ('m', 600.0)]),
        };
        let fallback = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('😀', 1)]),
            cid_to_char: vec!['\0', '😀'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "emoji".into(),
            widths: HashMap::from([('😀', 1000.0f32)]),
        };
        let run = TextRun {
            x: 50.0,
            y: 100.0,
            size: 10.0,
            text: "im中😀".into(),
            bold: false,
            italic: false,
            monospace: true,
            underline: false,
            strike: false,
            highlight: Some([240, 240, 240]),
            color: [0, 0, 0],
        };
        let fallbacks = [&fallback];
        let page = vec![DrawOp::Text(run.clone())];
        let s = String::from_utf8_lossy(&content_stream_with_fonts_and_mono(
            &page,
            &primary,
            &fallbacks,
            Some(&mono),
        ))
        .to_string();
        let fm = s.find("/FM 10.00 Tf").expect("ASCII 应用等宽字体");
        let f1 = s.find("/F1 10.00 Tf").expect("中文应回退主字体");
        let f2 = s.find("/F2 10.00 Tf").expect("emoji 应回退 Unicode 字体");
        assert!(fm < f1 && f1 < f2, "字体链顺序错误：{s}");
        assert!(s.contains("1 0 0 1 62.00 741.89 Tm"), "等宽步进错误：{s}");
        assert!(s.contains("1 0 0 1 72.00 741.89 Tm"), "回退步进错误：{s}");
        assert!(
            s.contains("32.00 12.80 re f"),
            "浅底宽度须匹配真实字宽：{s}"
        );
        assert!(
            s.contains("<0003> Tj") && s.contains("<0001> Tj"),
            "缺字不得变成 ?：{s}"
        );

        let normal_page = vec![DrawOp::Text(TextRun {
            monospace: false,
            ..run
        })];
        let normal = String::from_utf8_lossy(&content_stream_with_fonts_and_mono(
            &normal_page,
            &primary,
            &fallbacks,
            Some(&mono),
        ))
        .to_string();
        assert!(
            !normal.contains("/FM"),
            "普通正文不得使用等宽资源：{normal}"
        );
        assert!(
            normal.contains("30.00 12.80 re f"),
            "普通正文仍用比例字宽：{normal}"
        );
    }

    #[test]
    fn split_font_runs_groups_by_coverage() {
        let primary = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('A', 1)]),
            cid_to_char: vec!['\0', 'A'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "p".into(),
            widths: HashMap::new(),
        };
        let fallback = FontResource {
            char_to_cid: HashMap::from([('\0', 0u16), ('😀', 1)]),
            cid_to_char: vec!['\0', '😀'],
            subset_bytes: Vec::new(),
            font_bbox: [0.0; 4],
            ascent: 800.0,
            descent: -200.0,
            base_name: "f".into(),
            widths: HashMap::new(),
        };
        let runs = split_font_runs("AA😀😀A", &primary, Some(&fallback));
        assert_eq!(
            runs,
            vec![
                (false, "AA".to_string()),
                (true, "😀😀".to_string()),
                (false, "A".to_string()),
            ]
        );
    }

    #[cfg(windows)]
    #[test]
    fn render_pages_embeds_emoji_fallback_font() {
        // DEF-T09-E1-003：真实系统字体路径下，emoji 走 /F2 且 ToUnicode 含代理对。
        let Some(fb_path) = find_fallback_font() else {
            return; // 无 emoji 字体的环境不强行失败
        };
        assert!(Path::new(fb_path).exists());
        let pages = vec![vec![DrawOp::Text(TextRun {
            x: 56.0,
            y: 80.0,
            size: 11.0,
            text: "表情 😀 结束".into(),
            bold: false,
            italic: false,
            monospace: false,
            underline: false,
            strike: false,
            highlight: None,
            color: [0, 0, 0],
        })]];
        let bytes = render_pages(&pages, &[], &[], &[], Path::new(find_cjk_font().unwrap()))
            .expect("渲染 PDF");
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("/F2"), "应嵌入并使用回退字体");
        assert!(s.contains("<D83DDE00>"), "ToUnicode 应映射 emoji 代理对");
    }

    #[cfg(windows)]
    #[test]
    fn inline_code_uses_real_monospace_metrics_and_embedded_font() {
        let Some(mono_path) = find_monospace_font() else {
            return; // 无等宽字体的环境明确回退，不用比例字体冒充
        };
        let font_path = find_cjk_font().unwrap();
        let metrics = FontMetrics::load(Path::new(font_path), ['i', 'm', '中']).expect("字体度量");
        let mono_bytes = std::fs::read(mono_path).expect("读取等宽字体");
        let mono_face = ttf_parser::Face::parse(&mono_bytes, 0).expect("解析等宽字体");
        let mono_scale = 1000.0 / mono_face.units_per_em().max(1) as f32;
        let advance = |c| {
            mono_face
                .glyph_index(c)
                .and_then(|gid| mono_face.glyph_hor_advance(gid))
                .expect("等宽字体应覆盖 ASCII") as f32
                * mono_scale
        };
        let size = 10.0;
        let i = metrics.width_of_monospace('i', size).expect("等宽 i 度量");
        let m = metrics.width_of_monospace('m', size).expect("等宽 m 度量");
        assert!((i - advance('i') * size / 1000.0).abs() < 0.001);
        assert!((m - advance('m') * size / 1000.0).abs() < 0.001);
        assert!((i - m).abs() < 0.001, "真实等宽字体的 i/m advance 必须一致");
        if mono_face.glyph_index('中').is_none() {
            assert!(metrics.width_of_monospace('中', size).is_none());
            assert!(
                (metrics.width_of_style('中', size, true) - metrics.width_of('中', size)).abs()
                    < 0.001,
                "等宽字体缺字必须复用主字体/Unicode 回退宽度"
            );
        }

        let pages = vec![vec![DrawOp::Text(TextRun {
            x: 56.0,
            y: 80.0,
            size: 11.0,
            text: "im中".into(),
            bold: false,
            italic: false,
            monospace: true,
            underline: false,
            strike: false,
            highlight: Some([243, 244, 246]),
            color: [0, 0, 0],
        })]];
        let bytes = render_pages(&pages, &[], &[], &[], Path::new(font_path)).expect("渲染 PDF");
        let s = String::from_utf8_lossy(&bytes);
        assert!(
            s.matches("/FM").count() >= 2,
            "页面资源与内容流均应使用 /FM"
        );
        let base_name = Path::new(mono_path)
            .file_stem()
            .and_then(|s| s.to_str())
            .expect("等宽字体名");
        assert!(
            s.contains(&format!("/BaseFont /{base_name}")),
            "应嵌入真实等宽字体 {base_name}"
        );
    }

    /// D9-03 回归锁：嵌入的是子集而非整字体；少量字符的子集体积应远小于源字体，
    /// 且 CID → 字符映射仍能还原原码点（ToUnicode 的前提）。
    #[cfg(windows)]
    #[test]
    fn font_subset_is_far_smaller_than_source_and_keeps_cjk_mapping() {
        let font_path = Path::new(find_cjk_font().unwrap());
        let source_len = std::fs::metadata(font_path).expect("字体元数据").len() as usize;
        let chars = ['中', '文', 'A'];
        let font = FontResource::load_and_subset(font_path, chars, false).expect("字体子集");
        assert!(
            font.subset_bytes.len() * 4 < source_len,
            "子集 {} B 应远小于源字体 {} B",
            font.subset_bytes.len(),
            source_len
        );
        for ch in chars {
            let cid = font.char_to_cid.get(&ch).copied().expect("子集须含字符");
            assert_eq!(font.cid_to_char[cid as usize], ch, "CID 必须可逆映射");
        }
        println!("PROBE name=pdf_font_subset metric=source_bytes value={source_len} unit=B");
        println!(
            "PROBE name=pdf_font_subset metric=subset_bytes value={} unit=B",
            font.subset_bytes.len()
        );
    }

    /// DEF-T09-E1-003 残留：`𠮷`（U+20BB7，CJK 扩展 B）主字体缺字，
    /// 必须由真正覆盖该码点的系统字体承载：内容流用回退字体真实 CID，
    /// ToUnicode 输出原码点（而不是 `?` / 替换字符）。
    #[cfg(windows)]
    #[test]
    fn cjk_ext_b_falls_back_to_covering_font_with_correct_to_unicode() {
        let font_path = Path::new(find_cjk_font().unwrap());
        let primary = FontResource::load_and_subset(font_path, ['𠮷'], false).expect("主字体子集");
        assert!(
            !primary.covers('𠮷'),
            "回归前提：主字体（雅黑/等线链）不覆盖 U+20BB7"
        );
        let fallbacks = load_fallback_fonts(&['𠮷']);
        let fb = fallbacks
            .iter()
            .find(|f| f.covers('𠮷'))
            .expect("系统回退字体必须真实覆盖 U+20BB7（如 SimSun-ExtB）");
        assert!(
            !fb.base_name.contains("seguiemj"),
            "覆盖字体不能是 emoji 字体（其无该字形），实际：{}",
            fb.base_name
        );

        let page = vec![DrawOp::Text(TextRun {
            x: 56.0,
            y: 80.0,
            size: 11.0,
            text: "𠮷".into(),
            bold: false,
            italic: false,
            monospace: false,
            underline: false,
            strike: false,
            highlight: None,
            color: [0, 0, 0],
        })];
        let refs: Vec<&FontResource> = fallbacks.iter().collect();
        let content = String::from_utf8_lossy(&content_stream_with_fonts_and_mono(
            &page, &primary, &refs, None,
        ))
        .to_string();
        let cid = fb.char_to_cid[&'𠮷'];
        assert!(
            content.contains(&format!("<{cid:04X}> Tj")),
            "内容流应写回退字体的真实 CID：{content}"
        );
        assert!(
            !content.contains("<0001> Tj"),
            "不得把 U+20BB7 降级为 `?` 的 CID：{content}"
        );
        assert!(
            String::from_utf8_lossy(&build_to_unicode_cmap(&fb.cid_to_char)).contains("<D842DFB7>"),
            "ToUnicode 应映射 𠮷 的 UTF-16 代理对 D842 DFB7"
        );

        // 端到端：完整 PDF 的 ToUnicode 流可复制出原字符。
        let bytes = render_pages(&[page], &[], &[], &[], font_path).expect("渲染 PDF");
        assert!(String::from_utf8_lossy(&bytes).contains("<D842DFB7>"));
    }

    #[cfg(windows)]
    #[test]
    fn render_pages_produces_valid_pdf_with_outline() {
        let font_path = find_cjk_font().unwrap();
        let pages = vec![
            vec![DrawOp::Text(TextRun {
                x: 56.0,
                y: 80.0,
                size: 22.0,
                text: "第一章 引言".into(),
                bold: true,
                italic: false,
                monospace: false,
                underline: false,
                strike: false,
                highlight: None,
                color: [0, 0, 0],
            })],
            vec![DrawOp::Text(TextRun {
                x: 56.0,
                y: 80.0,
                size: 18.0,
                text: "第二章 实现".into(),
                bold: true,
                italic: false,
                monospace: false,
                underline: false,
                strike: false,
                highlight: None,
                color: [0, 0, 0],
            })],
        ];
        let outline = vec![
            OutlineItem {
                title: "第一章 引言".into(),
                level: 1,
                page_idx: 0,
                top_y: 64.0,
            },
            OutlineItem {
                title: "第二章 实现".into(),
                level: 2,
                page_idx: 1,
                top_y: 64.0,
            },
        ];
        let bytes =
            render_pages(&pages, &[], &outline, &[], Path::new(font_path)).expect("应产出 PDF");
        assert!(bytes.starts_with(b"%PDF-"));
        assert!(bytes.ends_with(b"%%EOF"));
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("/Type0"));
        assert!(s.contains("/CIDFontType2"));
        assert!(s.contains("/ToUnicode"));
        assert!(s.contains("/Outlines"));
        assert!(s.contains("/First"), "书签应有 first（层级树）");
        assert!(s.contains("/Dest"));
    }

    /// G4：书签非空但页面为空时不得因 `page_refs.len() - 1` 下溢 panic，应直接不写大纲。
    #[test]
    fn g4_outline_without_pages_returns_none_without_panic() {
        let mut pdf = Pdf::new();
        let items = vec![OutlineItem {
            title: "中文标题".into(),
            level: 1,
            page_idx: 0,
            top_y: 64.0,
        }];
        let mut next_ref = 1;
        assert!(
            super::outline::write_outline(&mut pdf, &items, &[], &mut next_ref).is_none(),
            "无页面时必须安全返回 None"
        );
    }

    /// B7：H1/H2/H3 中文书签的 PDF 目录对象必须形成正确层级树，
    /// 标题文本按 UTF-16BE 写入（不丢中文），页数/书签数与输入一致。
    #[cfg(windows)]
    #[test]
    fn pdf_outline_nests_h1_h2_h3_and_keeps_chinese_titles() {
        let font_path = find_cjk_font().unwrap();
        let page = |t: &str| {
            vec![DrawOp::Text(TextRun {
                x: 56.0,
                y: 80.0,
                size: 18.0,
                text: t.into(),
                bold: true,
                italic: false,
                monospace: false,
                underline: false,
                strike: false,
                highlight: None,
                color: [0, 0, 0],
            })]
        };
        let pages = vec![page("第一章 引言"), page("1.1 背景")];
        let outline = vec![
            OutlineItem {
                title: "第一章 引言".into(),
                level: 1,
                page_idx: 0,
                top_y: 64.0,
            },
            OutlineItem {
                title: "1.1 背景".into(),
                level: 2,
                page_idx: 1,
                top_y: 64.0,
            },
            OutlineItem {
                title: "1.1.1 细节".into(),
                level: 3,
                page_idx: 1,
                top_y: 200.0,
            },
            OutlineItem {
                title: "1.2 目标".into(),
                level: 2,
                page_idx: 1,
                top_y: 320.0,
            },
        ];
        let bytes =
            render_pages(&pages, &[], &outline, &[], Path::new(font_path)).expect("应产出 PDF");
        let s = String::from_utf8_lossy(&bytes).to_uppercase();
        assert_eq!(s.matches("/TITLE").count(), outline.len(), "书签数=标题数");
        assert_eq!(
            s.matches("/MEDIABOX").count(),
            pages.len(),
            "页数=页面对象数"
        );
        // UTF-16BE（pdf_writer 带 BOM）：中文标题的码元必须原样出现，书签不乱码。
        for title in ["第一章 引言", "1.1 背景", "1.1.1 细节", "1.2 目标"] {
            let hex: String = title
                .encode_utf16()
                .map(|u| format!("{u:04X}"))
                .collect::<Vec<_>>()
                .join("");
            assert!(
                s.contains(&hex),
                "书签标题 {title:?} 必须以 UTF-16BE 写入，缺失 {hex}"
            );
        }
        // 层级树：H1 下有 2 个 H2；第一个 H2 下有 1 个 H3。
        assert!(s.contains("/COUNT 2"), "H1 应有 2 个直接子书签");
        assert!(s.contains("/COUNT 1"), "H2/H3 应有 1 个直接子书签");
        assert!(
            s.matches("/PARENT").count() >= outline.len(),
            "每个书签须有父节点"
        );
        assert!(s.contains("/DEST"), "书签须带跳转目标");
    }

    /// Task 5：外链写 URI 动作、内链写 GoTo + XYZ 目标，页对象挂 /Annots。
    #[cfg(windows)]
    #[test]
    fn pdf_writes_link_annotations_for_uri_and_internal_targets() {
        let font_path = find_cjk_font().unwrap();
        let page = vec![DrawOp::Text(TextRun {
            x: 56.0,
            y: 80.0,
            size: 11.0,
            text: "链接".into(),
            bold: false,
            italic: false,
            monospace: false,
            underline: true,
            strike: false,
            highlight: None,
            color: [37, 99, 235],
        })];
        let links = vec![
            LinkAnnot {
                page: 0,
                x: 40.0,
                y: 80.0,
                w: 60.0,
                h: 12.0,
                target: LinkTarget::Uri("https://example.com/guide".into()),
            },
            LinkAnnot {
                page: 0,
                x: 40.0,
                y: 100.0,
                w: 60.0,
                h: 12.0,
                target: LinkTarget::Internal {
                    page: 0,
                    x: 40.0,
                    y: 120.0,
                },
            },
        ];
        let bytes =
            render_pages(&[page], &[], &[], &links, Path::new(font_path)).expect("应产出 PDF");
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("/Annots"), "页面须挂注释数组");
        assert_eq!(s.matches("/Subtype /Link").count(), 2, "两条链接注释");
        assert!(s.contains("/URI (https://example.com/guide)"));
        assert!(s.contains("/GoTo"), "内链使用 GoTo 动作");
        assert!(s.contains("/XYZ"), "内链目标须带 XYZ 坐标");
        assert_eq!(s.matches("/Rect").count(), 2, "每条注释须有矩形");
    }

    // =========================================================================
    // 图片 Flate 压缩（Task 6.1）
    // =========================================================================

    /// 构造一张接近 Mermaid 输出的近平坦 RGB 图：浅色渐变底 + 少量深色块。
    fn mermaid_like_rgb(w: u32, h: u32) -> Vec<u8> {
        let (wu, hu) = (w as usize, h as usize);
        let mut rgb = vec![0u8; wu * hu * 3];
        for y in 0..hu {
            for x in 0..wu {
                let i = (y * wu + x) * 3;
                let shade = (238 + x * 12 / wu.max(1)).min(255) as u8;
                rgb[i] = shade;
                rgb[i + 1] = shade.saturating_add(2);
                rgb[i + 2] = 252;
            }
        }
        let blocks = [
            (100usize, 200usize, 600usize, 24usize, [32u8, 32, 32]),
            (120, 600, 400, 40, [64, 64, 64]),
            (300, 1200, 900, 16, [40, 90, 160]),
        ];
        for (bx, by, bw, bh, color) in blocks {
            for y in by..(by + bh).min(hu) {
                for x in bx..(bx + bw).min(wu) {
                    let i = (y * wu + x) * 3;
                    rgb[i..i + 3].copy_from_slice(&color);
                }
            }
        }
        rgb
    }

    /// 最坏情况：高噪声 RGB（deflate 几乎无法压缩）。
    fn noise_rgb(w: u32, h: u32) -> Vec<u8> {
        let mut state = 0x1234_5678u32;
        let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
        for _ in 0..(w as usize * h as usize * 3) {
            state = state.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            rgb.push((state >> 16) as u8);
        }
        rgb
    }

    fn crc32(data: &[u8]) -> u32 {
        let mut crc = 0xFFFF_FFFFu32;
        for &b in data {
            crc ^= b as u32;
            for _ in 0..8 {
                let mask = (crc & 1).wrapping_neg();
                crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
            }
        }
        !crc
    }

    fn png_chunk(kind: &[u8; 4], data: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(12 + data.len());
        out.extend_from_slice(&(data.len() as u32).to_be_bytes());
        out.extend_from_slice(kind);
        out.extend_from_slice(data);
        let mut crc_input = Vec::with_capacity(4 + data.len());
        crc_input.extend_from_slice(kind);
        crc_input.extend_from_slice(data);
        out.extend_from_slice(&crc32(&crc_input).to_be_bytes());
        out
    }

    /// 用生产代码产出的 zlib 流重新拼一个最小 PNG，供 `png::Decoder` 回读校验。
    fn assemble_png(w: u32, h: u32, zlib: &[u8]) -> Vec<u8> {
        let mut ihdr = Vec::new();
        ihdr.extend_from_slice(&w.to_be_bytes());
        ihdr.extend_from_slice(&h.to_be_bytes());
        ihdr.extend_from_slice(&[8, 2, 0, 0, 0]); // 8-bit RGB / deflate / no interlace
        let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
        png.extend_from_slice(&png_chunk(b"IHDR", &ihdr));
        png.extend_from_slice(&png_chunk(b"IDAT", zlib));
        png.extend_from_slice(&png_chunk(b"IEND", &[]));
        png
    }

    fn decode_png_rgb(png: &[u8]) -> (u32, u32, Vec<u8>) {
        let decoder = png::Decoder::new(std::io::Cursor::new(png));
        let mut reader = decoder.read_info().expect("解析 PNG 头");
        let mut buf = vec![0; reader.output_buffer_size().expect("输出缓冲大小")];
        let info = reader.next_frame(&mut buf).expect("解码 PNG 帧");
        buf.truncate(info.buffer_size());
        (info.width, info.height, buf)
    }

    #[test]
    fn large_flat_rgb_compresses_under_one_tenth_and_roundtrips() {
        let (w, h) = (1520u32, 2190u32);
        let rgb = mermaid_like_rgb(w, h);
        assert_eq!(rgb.len(), 1520 * 2190 * 3);
        let compressed = compress_image_samples(&rgb, w, h).expect("大图应产出 zlib 流");
        assert!(
            compressed.len() * 10 < rgb.len(),
            "近平坦图压缩后应小于原始 1/10：{} vs {}",
            compressed.len(),
            rgb.len()
        );
        let (dw, dh, decoded) = decode_png_rgb(&assemble_png(w, h, &compressed));
        assert_eq!((dw, dh), (w, h));
        assert_eq!(decoded, rgb, "PNG 解码必须逐字节还原原始 RGB");
    }

    #[test]
    fn noisy_rgb_compresses_losslessly_without_panic() {
        let (w, h) = (256u32, 256u32);
        let rgb = noise_rgb(w, h);
        assert!(rgb.len() >= IMAGE_COMPRESS_MIN_BYTES);
        let compressed = compress_image_samples(&rgb, w, h).expect("高噪声图仍应可编码");
        let (_, _, decoded) = decode_png_rgb(&assemble_png(w, h, &compressed));
        assert_eq!(decoded, rgb, "最坏情况的噪声图也必须无损回读");
    }

    #[test]
    fn small_image_is_left_uncompressed() {
        let rgb = vec![0u8; 32 * 32 * 3];
        assert!(rgb.len() < IMAGE_COMPRESS_MIN_BYTES);
        assert!(compress_image_samples(&rgb, 32, 32).is_none());
    }

    #[test]
    fn pdf_image_xobject_uses_flate_and_png_predictor() {
        let (w, h) = (1520u32, 2190u32);
        let img = ImageData {
            w,
            h,
            rgb: mermaid_like_rgb(w, h),
            baseline_px: 0.0,
            px_to_pt: 0.5,
        };
        let mut pdf = Pdf::new();
        write_image_xobject(&mut pdf, Ref::new(1), &img);
        let bytes = pdf.finish();
        let s = String::from_utf8_lossy(&bytes);
        assert!(s.contains("/Filter /FlateDecode"), "{s}");
        assert!(s.contains("/Predictor 15"), "PNG predictor 应为 15: {s}");
        assert!(s.contains("/Colors 3"), "{s}");
        assert!(s.contains("/BitsPerComponent 8"), "{s}");
        assert!(s.contains("/Columns 1520"), "{s}");
        assert!(
            !s.contains("/Length 9986400"),
            "不得再写入未压缩的原始 RGB 流"
        );
    }

    #[cfg(windows)]
    #[test]
    fn render_pages_compresses_large_mermaid_like_image() {
        let (w, h) = (1520u32, 2190u32);
        let raw = mermaid_like_rgb(w, h);
        let img = ImageData {
            w,
            h,
            rgb: raw.clone(),
            baseline_px: 0.0,
            px_to_pt: 0.5,
        };
        let pages = vec![vec![DrawOp::Image {
            x: 56.0,
            y: 80.0,
            w: 400.0,
            h: 576.0,
            id: 0,
        }]];
        let bytes = render_pages(
            &pages,
            &[img],
            &[],
            &[],
            Path::new(find_cjk_font().unwrap()),
        )
        .expect("渲染 PDF");
        assert!(
            bytes.len() < 1024 * 1024,
            "含大图的 PDF 应显著小于原始位图：{} vs {}",
            bytes.len(),
            raw.len()
        );
        assert!(String::from_utf8_lossy(&bytes).contains("/Predictor 15"));
    }
}
