//! 页面内容流、资源字典、页面树、链接注释与整份 PDF 的组装。

use std::collections::BTreeSet;
use std::path::Path;

use pdf_writer::types::{ActionType, AnnotationFlags, AnnotationType};
use pdf_writer::{Name, Pdf, Rect, Ref, Str};

use crate::error::PdfError;
use crate::platform::pdf_layout::{LinkAnnot, LinkTarget};

use super::font::{find_monospace_font, load_fallback_fonts, write_type0_font, FontResource};
use super::outline::{write_outline, OutlineItem};
use super::writer::{content_stream_with_fonts_and_mono, write_image_xobject, DrawOp, ImageData};
/// A4 默认尺寸（pt，72 pt / inch）。
pub const A4_WIDTH: f32 = 595.28;
pub const A4_HEIGHT: f32 = 841.89;
/// 页面顶部起算的 Y → PDF 坐标系 Y（原点在左下角）。
pub fn y_from_top(top_pt: f32) -> f32 {
    A4_HEIGHT - top_pt
}

/// URI 文本 → PDF 字节串可安全承载的 ASCII：非 ASCII 字节按 UTF-8 百分号编码，
/// 避免查看器把 PDFDocEncoding 字节串误读成乱码链接。
fn uri_ascii(uri: &str) -> String {
    let mut out = String::with_capacity(uri.len());
    for b in uri.bytes() {
        if b.is_ascii() && !b.is_ascii_control() {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}
/// 把版面渲染为完整 PDF 字节。
pub fn render_pages(
    pages: &[Vec<DrawOp>],
    images: &[ImageData],
    outline: &[OutlineItem],
    links: &[LinkAnnot],
    font_path: &Path,
) -> Result<Vec<u8>, PdfError> {
    if pages.is_empty() {
        return Err(PdfError::NoExportPages);
    }

    let mut chars: Vec<char> = Vec::new();
    for p in pages {
        for op in p {
            if let DrawOp::Text(t) = op {
                chars.extend(t.text.chars());
            }
        }
    }
    for o in outline {
        chars.extend(o.title.chars());
    }
    let font = FontResource::load_and_subset(font_path, chars.iter().copied(), false)?;

    // DEF-T09-E1-003：主字体缺字（emoji / CJK 扩展 B 等）时按「真实字形覆盖」
    // 逐个字符选择回退字体并子集化。不能只试 emoji 字体——`𠮷`(U+20BB7) 只
    // 由 SimSun-ExtB 等扩展区字体覆盖；也不能按文件名假设覆盖范围。
    let missing: Vec<char> = chars
        .iter()
        .copied()
        .filter(|c| *c != '\0' && !font.covers(*c))
        .collect();
    let fallback_fonts = load_fallback_fonts(&missing);
    let monospace_chars: BTreeSet<char> = pages
        .iter()
        .flatten()
        .filter_map(|op| match op {
            DrawOp::Text(t) if t.monospace => Some(t.text.chars()),
            _ => None,
        })
        .flatten()
        .collect();
    let monospace_font = if monospace_chars.is_empty() {
        None
    } else {
        find_monospace_font().and_then(|path| {
            FontResource::load_and_subset(Path::new(path), monospace_chars.iter().copied(), false)
                .ok()
        })
    };

    let mut pdf = Pdf::new();

    let page_tree_id = Ref::new(2);
    let font_desc_ref = Ref::new(5);
    let cid_font_ref = Ref::new(6);
    let type0_ref = Ref::new(7);
    let tu_cmap_ref = Ref::new(8);
    let font_stream_ref = Ref::new(9);

    // 页面引用与内容流引用依次分配
    let mut next_ref: i32 = 10;
    let mut page_refs: Vec<Ref> = Vec::new();
    let mut content_refs: Vec<Ref> = Vec::new();
    for _ in pages {
        page_refs.push(Ref::new(next_ref));
        next_ref += 1;
        content_refs.push(Ref::new(next_ref));
        next_ref += 1;
    }

    // 图片 XObject 引用
    let image_refs: Vec<Ref> = images
        .iter()
        .map(|_| {
            let r = Ref::new(next_ref);
            next_ref += 1;
            r
        })
        .collect();

    // 回退字体对象引用：每套字体 5 个（FontDescriptor/CIDFont/Type0/ToUnicode/字体流）
    let fallback_refs: Vec<(Ref, Ref, Ref, Ref, Ref)> = (0..fallback_fonts.len())
        .map(|_| {
            let mut next = || {
                let r = Ref::new(next_ref);
                next_ref += 1;
                r
            };
            (next(), next(), next(), next(), next())
        })
        .collect();

    let monospace_refs = monospace_font.as_ref().map(|_| {
        let mut next = || {
            let r = Ref::new(next_ref);
            next_ref += 1;
            r
        };
        (next(), next(), next(), next(), next())
    });

    let fb_refs: Vec<&FontResource> = fallback_fonts.iter().collect();

    // 链接注释：按页归组并按序分配引用（与 `page_links` 一一对应）。
    let mut page_links: Vec<Vec<&LinkAnnot>> = vec![Vec::new(); pages.len()];
    for l in links {
        if let Some(v) = page_links.get_mut(l.page) {
            v.push(l);
        }
    }
    let annot_refs: Vec<Vec<Ref>> = page_links
        .iter()
        .map(|v| {
            v.iter()
                .map(|_| {
                    let r = Ref::new(next_ref);
                    next_ref += 1;
                    r
                })
                .collect()
        })
        .collect();

    for (i, page) in pages.iter().enumerate() {
        let mut used: BTreeSet<usize> = BTreeSet::new();
        for op in page {
            if let DrawOp::Image { id, .. } = op {
                used.insert(*id);
            }
        }

        let mut page_obj = pdf.page(page_refs[i]);
        page_obj
            .parent(page_tree_id)
            .media_box(Rect::new(0.0, 0.0, A4_WIDTH, A4_HEIGHT))
            .contents(content_refs[i]);

        let mut res = page_obj.insert(Name(b"Resources")).dict();
        {
            let mut fonts = res.insert(Name(b"Font")).dict();
            fonts.pair(Name(b"F1"), type0_ref);
            for (k, r) in fallback_refs.iter().enumerate() {
                let name = format!("F{}", k + 2);
                fonts.pair(Name(name.as_bytes()), r.2);
            }
            if let Some(r) = monospace_refs.as_ref() {
                fonts.pair(Name(b"FM"), r.2);
            }
        }
        if !used.is_empty() && !image_refs.is_empty() {
            let mut xobj = res.insert(Name(b"XObject")).dict();
            for id in used {
                if id < image_refs.len() {
                    let name = format!("Im{id}");
                    xobj.pair(Name(name.as_bytes()), image_refs[id]);
                }
            }
        }
        drop(res);
        if !annot_refs[i].is_empty() {
            page_obj.annotations(annot_refs[i].iter().copied());
        }
        drop(page_obj);

        let content =
            content_stream_with_fonts_and_mono(page, &font, &fb_refs, monospace_font.as_ref());
        pdf.stream(content_refs[i], content.as_ref());
    }

    // —— 链接注释对象 ——
    // 外部链接用 URI 动作；文档内锚点/脚注用 GoTo + XYZ 目标。
    for (i, annots) in page_links.iter().enumerate() {
        for (r, l) in annot_refs[i].iter().zip(annots.iter()) {
            let mut a = pdf.annotation(*r);
            a.subtype(AnnotationType::Link)
                .rect(Rect::new(
                    l.x,
                    y_from_top(l.y + l.h),
                    l.x + l.w,
                    y_from_top(l.y),
                ))
                .border(0.0, 0.0, 0.0, None)
                .flags(AnnotationFlags::PRINT);
            match &l.target {
                LinkTarget::Uri(u) => {
                    let uri = uri_ascii(u);
                    a.action()
                        .action_type(ActionType::Uri)
                        .uri(Str(uri.as_bytes()));
                }
                LinkTarget::Internal { page, x, y } => {
                    let target = page_refs.get(*page).copied().unwrap_or(page_refs[0]);
                    a.action()
                        .action_type(ActionType::GoTo)
                        .destination()
                        .page(target)
                        .xyz(*x, y_from_top(*y), None);
                }
                // 未解析锚点不应出现在版面产物中；防御性跳过。
                LinkTarget::Anchor(_) => {}
            }
        }
    }

    pdf.pages(page_tree_id)
        .kids(page_refs.iter().copied())
        .count(page_refs.len() as i32);

    // —— 图片对象 ——
    for (i, img) in images.iter().enumerate() {
        write_image_xobject(&mut pdf, image_refs[i], img);
    }

    // —— 字体 ——
    write_type0_font(
        &mut pdf,
        &font,
        font_desc_ref,
        cid_font_ref,
        type0_ref,
        tu_cmap_ref,
        font_stream_ref,
    );
    for (fb, (fd, cid_r, type0_r, tu, stream)) in fallback_fonts.iter().zip(fallback_refs) {
        write_type0_font(&mut pdf, fb, fd, cid_r, type0_r, tu, stream);
    }
    if let (Some(mono), Some((fd, cid_r, type0_r, tu, stream))) =
        (monospace_font.as_ref(), monospace_refs)
    {
        write_type0_font(&mut pdf, mono, fd, cid_r, type0_r, tu, stream);
    }

    // —— 书签（多级）——
    let outline_root_ref = write_outline(&mut pdf, outline, &page_refs, &mut next_ref);

    let catalog_id = Ref::new(1);
    let mut catalog = pdf.catalog(catalog_id);
    catalog.pages(page_tree_id);
    if let Some(ref r) = outline_root_ref {
        catalog.outlines(*r);
    }
    drop(catalog);

    Ok(pdf.finish())
}
