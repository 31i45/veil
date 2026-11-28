use crate::range::Range;
use crate::syntax::model::{InlineKind, InlineNode};

/// Unicode 标点（flanking 判定用）：ASCII 精确；非 ASCII 近似 P/S 类（见模块头注）。
pub(super) fn is_unicode_punctuation(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_punctuation()
    } else {
        !c.is_alphanumeric() && !c.is_whitespace()
    }
}

/// 强调分隔符 run（段内字节区间 [start, start+len) 的未消费余量）。
#[derive(Clone, Copy)]
pub(super) struct Delim {
    pub(super) chr: u8, // b'*' | b'_'
    pub(super) start: usize,
    pub(super) len: usize,
    pub(super) can_open: bool,
    pub(super) can_close: bool,
}

/// 段内 token：原子节点（连带本段已产生的强调嵌套深度）或待匹配分隔符 run。
/// 纯文本不产生 token（inline 节点只承载构造）。
// 解析期瞬态 token，避免为 HTML 属性装箱带来每 token 分配。
#[allow(clippy::large_enum_variant)]
pub(super) enum Tok {
    Node(InlineNode, u8),
    Delim(Delim),
}

/// 单段内强调包裹深度上限。CommonMark 不设限，但视图层（style/layout）递归遍历
/// 行内树：恶意语料（百万 `*`）会产生超深树打爆视图栈。32 远超真实/规范语料
/// （最深 3 层），仅作保险丝；超限的配对按不匹配处理（分隔符落回纯文本）。
pub(super) const EMPH_MAX_DEPTH: u8 = 32;

/// 阶段二：分隔符匹配为 Emph/Strong。闭标记左→右扫描，就近回溯同字符可开 run；
/// rule of 3：一方可开可闭时两 run 长度和为 3 的倍数则禁止配对（皆为 3 的倍数除外）。
/// 命中时开 run 自内容侧、闭 run 自内容侧各消费 1/2 个字符包裹中间 token。
/// 未匹配 run 收尾时落回纯文本（不产生节点）。
///
/// floor 防退化 O(n²)：按（字符 × 亦可开 × 长度%3）记录失败闭标记的字节位置下限，
/// 同类后续闭标记不回扫下限之前；每次成功匹配后清零（结构已变，旧结论失效）。
pub(super) fn resolve_emphasis(toks: Vec<Tok>, base: usize) -> Vec<InlineNode> {
    let mut toks = toks;
    let mut floor = [[0usize; 3]; 4];
    let mut i = 0;
    while i < toks.len() {
        let Tok::Delim(c) = toks[i] else {
            i += 1;
            continue;
        };
        if !c.can_close {
            i += 1;
            continue;
        }
        let fidx = usize::from(c.chr == b'_') * 2 + usize::from(c.can_open);
        // 回溯最近同字符可开 run；rule of 3 不合者跳过，继续找更早的
        let mut j = i;
        let opener = loop {
            if j == 0 {
                break None;
            }
            j -= 1;
            let Tok::Delim(o) = toks[j] else {
                continue;
            };
            if o.start < floor[fidx][c.len % 3] {
                break None;
            }
            if o.chr != c.chr || !o.can_open {
                continue;
            }
            let rule3 = (o.can_close || c.can_open)
                && (o.len + c.len) % 3 == 0
                && (o.len % 3 != 0 || c.len % 3 != 0);
            if rule3 {
                continue;
            }
            break Some((j, o));
        };
        let Some((j, o)) = opener else {
            floor[fidx][c.len % 3] = c.start;
            if c.can_open {
                i += 1; // 亦可开：留作后续闭标记的开方候选
            } else {
                toks.remove(i); // 纯闭 run 永不可能匹配，移除防反复回扫
            }
            continue;
        };
        let use_n = if o.len >= 2 && c.len >= 2 { 2 } else { 1 };
        // 深度保险丝：最近开 run 产生最低嵌套深度；它超限则更早开 run（包裹更宽）
        // 必超限 → 直接等同无开标记处理
        let nest = 1 + toks[j + 1..=i]
            .iter()
            .map(|t| match t {
                Tok::Node(_, d) => *d,
                Tok::Delim(_) => 0,
            })
            .max()
            .unwrap_or(0);
        if nest > EMPH_MAX_DEPTH {
            floor[fidx][c.len % 3] = c.start;
            if c.can_open {
                i += 1;
            } else {
                toks.remove(i);
            }
            continue;
        }
        // 摘除 j..=i；children 为中间 token 的节点（分隔符 run 落为纯文本）
        let removed: Vec<Tok> = toks.splice(j..=i, []).collect();
        let mid = removed.len() - 2; // 去掉首尾的开/闭 run 自身
        let children = removed
            .into_iter()
            .skip(1)
            .take(mid)
            .filter_map(|t| match t {
                Tok::Node(n, _) => Some(n),
                Tok::Delim(_) => None,
            })
            .collect();
        let node = InlineNode {
            kind: if use_n == 2 {
                InlineKind::Strong
            } else {
                InlineKind::Emph
            },
            range: Range::new(base + o.start + o.len - use_n, base + c.start + use_n),
            content: Range::new(base + o.start + o.len, base + c.start),
            url: None,
            title: None,
            children,
        };
        let mut seg = Vec::with_capacity(3);
        if o.len > use_n {
            seg.push(Tok::Delim(Delim {
                len: o.len - use_n,
                ..o
            }));
        }
        seg.push(Tok::Node(node, nest));
        let closer_left = c.len - use_n;
        if closer_left > 0 {
            seg.push(Tok::Delim(Delim {
                start: c.start + use_n,
                len: closer_left,
                ..c
            }));
        }
        let seg_len = seg.len();
        toks.splice(j..j, seg);
        floor = [[0; 3]; 4];
        // 闭 run 有余量：继续以它为闭标记匹配更早开 run；否则越过插入片段
        i = if closer_left > 0 {
            j + seg_len - 1
        } else {
            j + seg_len
        };
    }
    toks.into_iter()
        .filter_map(|t| match t {
            Tok::Node(n, _) => Some(n),
            Tok::Delim(_) => None,
        })
        .collect()
}
