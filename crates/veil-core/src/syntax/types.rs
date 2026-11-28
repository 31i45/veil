//! 共享类型：强调结构的标记/内容区间及其派生。

use crate::range::Range;

use super::block::RefMap;
use super::inline::parse_inlines;
use super::model::{InlineKind, InlineNode};
/// 一个强调结构的标记/内容区间（`*` 系 Emph、`**` 系 Strong），半开区间。
/// 供编辑层做结构感知的 toggle 判定；渲染层仍直接消费 [`InlineNode`]。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct EmphasisSpan {
    /// `Emph` 或 `Strong`。
    pub kind: InlineKind,
    /// 开标记区间。
    pub open: Range,
    /// 内容区间（不含标记）。
    pub content: Range,
    /// 闭标记区间。
    pub close: Range,
}

/// 解析一段文本的全部强调结构，按内容长度升序（最内层优先）。
///
/// 编辑层据此判定「光标是否落在某个已存在的强调结构内」「选区是否恰为某个
/// 结构的整段或内容段」——比按单个字符奇偶配对可靠：`***b***`、`*a* *b*`
/// 中间的空白、代码段内的 `*` 等歧义都交由解析器裁决（与渲染所见完全一致）。
/// 无强调/空文本返回空。
pub fn emphasis_spans(text: &str) -> Vec<EmphasisSpan> {
    let refs = RefMap::new();
    let nodes = parse_inlines(text, 0, &refs);
    let mut out = Vec::new();
    collect_emphasis(&nodes, &mut out);
    out.sort_by_key(|s| s.content.len());
    out
}

fn collect_emphasis(nodes: &[InlineNode], out: &mut Vec<EmphasisSpan>) {
    for n in nodes {
        if matches!(n.kind, InlineKind::Emph | InlineKind::Strong) {
            out.push(EmphasisSpan {
                kind: n.kind.clone(),
                open: Range::new(n.range.start, n.content.start),
                content: n.content,
                close: Range::new(n.content.end, n.range.end),
            });
        }
        collect_emphasis(&n.children, out);
    }
}
