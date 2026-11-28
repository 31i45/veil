//! 容器/块级判定辅助：独占图片与题注、脚注编号收集、引用块 inline、自定义 Callout 名。

use crate::buffer::Buffer;
use crate::range::Range;

use super::block::{quote_def_lines, quote_marker_pos, RefMap};
use super::inline::parse_inlines;
use super::model::{InlineKind, InlineNode};
/// 块文本剥掉给定图片源码后是否只剩空白（独占一行图片的判定基础）。
/// `img_ranges` 为文档绝对区间；`text` 是 `block` 区间内的块文本。
pub fn block_is_image_only(text: &str, block: Range, img_ranges: &[Range]) -> bool {
    if img_ranges.is_empty() {
        return false;
    }
    let mut keep = String::new();
    let mut pos = 0usize;
    let mut ranges: Vec<Range> = img_ranges.to_vec();
    ranges.sort_by_key(|r| r.start);
    for r in ranges {
        let s = r.start.saturating_sub(block.start).min(text.len());
        let e = r.end.saturating_sub(block.start).min(text.len());
        if !(text.is_char_boundary(s) && text.is_char_boundary(e)) || s < pos || s >= e {
            continue;
        }
        keep.push_str(&text[pos..s]);
        pos = e;
    }
    if pos < text.len() {
        keep.push_str(&text[pos..]);
    }
    keep.trim().is_empty()
}

/// 单张图片是否「独占一行」：图片所在的**视觉行**（两个换行之间）除该图源码外只剩空白。
/// 多行段落里图片之后另起一行的正文（如 `![a](p.png)\nX`）不应把这张图降级为
/// 行内小图——它自己的那一行仍是纯图片；同一行内有任意正文时返回 false。
/// 视图、HTML 与 PDF 导出共用此判定。
pub fn image_standalone(text: &str, block: Range, img: Range) -> bool {
    if img.start < block.start || img.end > block.end || img.start >= img.end {
        return false;
    }
    let s = img.start - block.start;
    let e = img.end - block.start;
    if e > text.len() || !text.is_char_boundary(s) || !text.is_char_boundary(e) {
        return false;
    }
    let line_start = text[..s].rfind('\n').map_or(0, |i| i + 1);
    let line_end = text[e..].find('\n').map_or(text.len(), |i| e + i);
    let line = &text[line_start..line_end];
    let base = block.start + line_start;
    block_is_image_only(
        line,
        Range::new(base, block.start + line_end),
        &[Range::new(base + (s - line_start), base + (e - line_start))],
    )
}

/// 段落只含一张独立图片时返回 `(图片区间, alt 题注)`；行内、多图与空 alt 均不派生题注。
/// 屏幕题注、HTML `<figcaption>` 与 PDF 题注共用本函数，保证三端语义一致。
pub fn standalone_image_caption(
    nodes: &[InlineNode],
    text: &str,
    base: usize,
) -> Option<(Range, String)> {
    let mut images = nodes.iter().filter(|n| n.is_image());
    let node = images.next()?;
    if images.next().is_some() {
        return None;
    }
    let block = Range::new(base, base + text.len());
    if !image_standalone(text, block, node.range) {
        return None;
    }
    let alt = match &node.kind {
        InlineKind::Image => {
            text.get(node.content.start.checked_sub(base)?..node.content.end.checked_sub(base)?)?
        }
        InlineKind::HtmlSelfClosed { attrs, .. } => attrs.alt.as_deref()?,
        _ => return None,
    };
    let caption = alt.trim().replace(['\r', '\n'], " ");
    (!caption.is_empty()).then_some((node.range, caption))
}

/// 按文档顺序（前序）收集脚注引用并编号：首次出现的 id 取下一个递增编号。
/// 编号只由引用决定，定义块不参与；这也保证了「未被引用的定义不占号」。
pub(super) fn collect_footnote_refs(
    nodes: &[InlineNode],
    buf: &Buffer,
    numbers: &mut std::collections::HashMap<String, usize>,
    ids: &mut Vec<String>,
) {
    for n in nodes {
        if n.kind == InlineKind::FootnoteRef {
            let id = buf.slice(n.content.start, n.content.end);
            if let std::collections::hash_map::Entry::Vacant(e) = numbers.entry(id) {
                ids.push(e.key().clone());
                e.insert(ids.len());
            }
        }
        collect_footnote_refs(&n.children, buf, numbers, ids);
    }
}

/// 引用块 inline：逐行解析 `>` 与至多一个随行空白之后的内容（base 为行绝对起点）。
/// 属链接引用定义的行跳过——定义被引用表消耗，不产生 inline（Example 218）。
pub(super) fn quote_inlines(text: &str, base: usize, refs: &RefMap) -> Vec<InlineNode> {
    let defs = quote_def_lines(text);
    let mut out = Vec::new();
    let mut off = 0;
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        if defs.iter().any(|&(s, e)| (s..e).contains(&idx)) {
            off += line.len();
            continue;
        }
        let cs = match quote_marker_pos(line) {
            Some(p) => {
                let mut e = p + 1;
                if matches!(line.as_bytes().get(e), Some(b' ') | Some(b'\t')) {
                    e += 1;
                }
                e
            }
            None => 0, // 懒续行（0c P0-3）：无 `>` 标记，从行首解析
        };
        out.extend(parse_inlines(&line[cs..], base + off + cs, refs));
        off += line.len();
    }
    out
}

/// 解析独立行内片段（无引用定义），用于 HTML 渲染器生成图片 alt 纯文本。
pub(crate) fn parse_inline_fragment(text: &str) -> Vec<InlineNode> {
    parse_inlines(text, 0, &RefMap::new())
}

/// 引用块首行 `[!NAME]` 的名字（大小写原样）。仅用于自定义 Callout 分类，
/// 与 `block::scan_one` 的内置识别口径一致（行首 `>` + `[!` + `]`）。
pub(super) fn callout_marker_name(line: &str) -> Option<String> {
    let rest = line.trim_start_matches('>').trim_start();
    let inner = rest.strip_prefix("[!")?;
    let close = inner.find(']')?;
    let name = inner[..close].trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(test)]
mod image_tests {
    use super::*;

    fn inlines(text: &str) -> Vec<InlineNode> {
        parse_inlines(text, 0, &RefMap::new())
    }

    #[test]
    fn image_only_block_ignores_surrounding_whitespace() {
        let r = Range::new(0, 11);
        assert!(
            block_is_image_only("![a](p.png)", r, &[r]),
            "整块只有图片应判定为独占一行"
        );
        let r = Range::new(2, 13);
        assert!(
            block_is_image_only("  ![a](p.png)  ", Range::new(0, 15), &[r]),
            "图片前后空白不影响判定"
        );
        // 块文本常带尾换行：仅空白残留仍应算独占一行（否则会误走行内 4 行限高）
        let r = Range::new(0, 17);
        assert!(
            block_is_image_only("<img src=\"a.png\">\n", Range::new(0, 18), &[r]),
            "仅剩换行也算独占一行"
        );
        assert!(
            !block_is_image_only("x ![a](p.png)", Range::new(0, 13), &[Range::new(2, 13)]),
            "有正文时按行内图处理"
        );
    }

    #[test]
    fn image_standalone_by_visual_line() {
        let r = Range::new(0, 11);
        assert!(image_standalone("![a](p.png)\n", Range::new(0, 12), r));
        // 图片后另起一行的正文：图片仍独占自己的视觉行
        assert!(
            image_standalone("![a](p.png)\nX", Range::new(0, 13), r),
            "下一行正文不应把图片降级为行内"
        );
        assert!(!image_standalone(
            "x ![a](p.png)",
            Range::new(0, 13),
            Range::new(2, 13)
        ));
        assert!(!image_standalone(
            "![a](p.png) x",
            Range::new(0, 13),
            Range::new(0, 11)
        ));
        // 图片前一行有正文不影响本行
        assert!(image_standalone(
            "Y\n![a](p.png)\nX",
            Range::new(0, 15),
            Range::new(2, 13)
        ));
        // 区间越界/空区间防御
        assert!(!image_standalone("abc", Range::new(0, 3), Range::new(0, 2)));
        assert!(!image_standalone("abc", Range::new(0, 3), Range::new(5, 6)));
    }

    #[test]
    fn standalone_caption_rule_is_shared_and_stable() {
        // 单张独立图片：出题注（Markdown alt）
        let text = "![a](p.png)\n";
        let nodes = inlines(text);
        assert_eq!(
            standalone_image_caption(&nodes, text, 0),
            Some((Range::new(0, 11), "a".to_string()))
        );
        // `<img>` 的 alt 同样出题注
        let text = "<img src=\"p.png\" alt=\"图\">\n";
        let nodes = inlines(text);
        assert_eq!(
            standalone_image_caption(&nodes, text, 0).unwrap().1,
            "图".to_string()
        );
        // 同段落两张图（换行或同一行）都不出题注
        for text in ["![a](p.png)\n![b](q.png)\n", "![a](p.png) ![b](q.png)\n"] {
            let nodes = inlines(text);
            assert_eq!(standalone_image_caption(&nodes, text, 0), None, "{text}");
        }
        // 行内图片（同行有正文）不出题注
        let text = "x ![a](p.png)\n";
        let nodes = inlines(text);
        assert_eq!(standalone_image_caption(&nodes, text, 0), None);
        // 空 alt 不出题注
        let text = "![](p.png)\n";
        let nodes = inlines(text);
        assert_eq!(standalone_image_caption(&nodes, text, 0), None);
    }
}
