use crate::range::Range;
use crate::syntax::model::{InlineKind, InlineNode};

/// 裸 URL / 裸邮箱自动成链（GFM 自动链接扩展，视图态增强）。
/// URL 前缀为任意 `scheme://`（scheme = `[A-Za-z][A-Za-z0-9+.-]{1,31}`）或 `www.`；
/// 邮箱为 `local@domain`（domain 至少一个点、末字符为字母数字）。
/// 扫描到空白/`<` 为止，再按 GFM 规则剥尾部标点（`&entity;` 整体排除、
/// 尾部 `)` 按括号收支剥离），跳过已由 Code/Link/Autolink 覆盖的区间。
/// 不修改源码字节（协议补全在消费侧完成）。
pub(super) fn link_bare_urls(
    text: &str,
    base: usize,
    mut nodes: Vec<InlineNode>,
) -> Vec<InlineNode> {
    link_bare_urls_in(text, base, &mut nodes);
    nodes.sort_by_key(|n| n.range.start);
    nodes
}

/// 单层裸链接扫描；Emph/Strong/Strikethrough 先递归处理内容区
/// （其 `content` 为内层文本的绝对区间），容器自身区间在父层已计入覆盖。
fn link_bare_urls_in(text: &str, base: usize, nodes: &mut Vec<InlineNode>) {
    for n in nodes.iter_mut() {
        if matches!(
            n.kind,
            InlineKind::Emph | InlineKind::Strong | InlineKind::Strikethrough
        ) {
            let c = n.content;
            let sub = &text[(c.start - base)..(c.end - base)];
            link_bare_urls_in(sub, c.start, &mut n.children);
        }
    }
    // 本层已覆盖区间（[start, end) 绝对偏移）
    let mut covered: Vec<(usize, usize)> =
        nodes.iter().map(|n| (n.range.start, n.range.end)).collect();
    covered.sort_unstable();

    let bytes = text.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'@' {
            if let Some((s, e)) = scan_bare_email(bytes, i) {
                if !is_covered(&covered, base + s) && !inside_angle(bytes, s) {
                    push_bare_link(nodes, &mut covered, base, s, e);
                    i = e;
                    continue;
                }
            }
            i += 1;
            continue;
        }
        let Some(prefix) = url_prefix(bytes, i) else {
            i += 1;
            continue;
        };
        // 词内不接管（`xhttp://` 不是自动链接）；CJK 等非 ASCII 前缀照常成链
        if !at_token_boundary(bytes, i) {
            i += 1;
            continue;
        }
        let abs_start = base + i;
        if is_covered(&covered, abs_start) || inside_angle(bytes, i) {
            i += 1;
            continue;
        }
        let j = url_end(text, i, prefix);
        if j > i + prefix {
            push_bare_link(nodes, &mut covered, base, i, j);
        }
        i = j.max(i + 1);
    }
}

/// 位置是否落在既有节点（Code/Link/Autolink 等）覆盖的区间内。
fn is_covered(covered: &[(usize, usize)], abs: usize) -> bool {
    covered.iter().any(|&(s, e)| s <= abs && abs < e)
}

/// 位置是否处于未闭合的 `<...>` 内（CommonMark autolink / 原始 HTML 标签）：
/// 向前扫描 ≤50 字节，跳过成对的 `>`…`<`，若存在未匹配的 `<` 说明仍在尖括号
/// 作用域。裸链接不应从这里抢链接——由 try_autolink/HTML 逻辑接管，可能因
/// 空格/非法字符拒绝，拒绝后该位置应保持纯文本。注意 `<` 本身允许出现在 URL
/// 中作为终止符，故仅在当前位置之前判定。
fn inside_angle(bytes: &[u8], pos: usize) -> bool {
    let mut depth = 0i32;
    let mut checked = 0usize;
    let mut k = pos;
    while k > 0 && checked < 50 {
        k -= 1;
        checked += 1;
        match bytes[k] {
            // 反向扫描：先遇到闭合 `>` 说明该尖括号区间在当前位置之前结束，
            // 跳过它与其开 `<`；只有孤立未配对的 `<` 才表示当前位置在尖括号内。
            b'>' => depth += 1,
            b'<' => {
                if depth == 0 {
                    return true;
                }
                depth -= 1;
            }
            _ => {}
        }
    }
    false
}

/// 裸 URL 前缀长度（`www.` 或 `scheme://`）。scheme 规则同 CommonMark：
/// `[A-Za-z][A-Za-z0-9+.-]{1,31}`，故总长 2..=32 后接 `://`。
fn url_prefix(bytes: &[u8], i: usize) -> Option<usize> {
    if bytes[i..].starts_with(b"www.") {
        return Some(4);
    }
    if !bytes[i].is_ascii_alphabetic() {
        return None;
    }
    let mut k = i + 1;
    while k < bytes.len()
        && k - i < 32
        && (bytes[k].is_ascii_alphanumeric() || matches!(bytes[k], b'+' | b'.' | b'-'))
    {
        k += 1;
    }
    if !(2..=32).contains(&(k - i)) || !bytes[k..].starts_with(b"://") {
        return None;
    }
    Some(k - i + 3)
}

/// 自动链接的左边界：不能紧贴字母数字或 scheme 字符（否则只是普通单词的一部分）。
fn at_token_boundary(bytes: &[u8], i: usize) -> bool {
    i == 0 || !(bytes[i - 1].is_ascii_alphanumeric() || matches!(bytes[i - 1], b'+' | b'.' | b'-'))
}

/// URL 终点：扫到空白/控制符/`<` 或 CJK 标点（`。`、`、`、全角括号等）为止，
/// 随后按 GFM 规则剥除尾部：
/// - `?!.,:*_~'\"` 反复剥；
/// - 尾部 `&name;`（name 全字母）整体排除；
/// - 尾部 `)` 按全串括号收支剥离（`(business))+ok` 的 `)` 中段不受影响）。
fn url_end(text: &str, i: usize, prefix: usize) -> usize {
    let bytes = text.as_bytes();
    let mut j = i + prefix;
    while j < bytes.len() {
        let b = bytes[j];
        if b.is_ascii_whitespace() || b < 0x20 || b == b'<' {
            break;
        }
        if b < 0x80 {
            j += 1;
            continue;
        }
        // 非 ASCII 按字符推进：CJK 标点是句子边界，不属于裸 URL。
        let c = text[j..].chars().next().unwrap_or('\u{fffd}');
        if is_cjk_url_terminator(c) {
            break;
        }
        j += c.len_utf8();
    }
    while j > i + prefix {
        let lb = bytes[j - 1];
        if matches!(
            lb,
            b'.' | b',' | b':' | b'!' | b'?' | b'*' | b'_' | b'~' | b'\'' | b'"'
        ) {
            j -= 1;
            continue;
        }
        if lb == b';' {
            let mut k = j - 1;
            while k > i + prefix && bytes[k - 1].is_ascii_alphabetic() {
                k -= 1;
            }
            if k < j - 1 && bytes[k - 1] == b'&' {
                j = k - 1; // `&name;` 属实体样式，整体排除
            } else {
                j -= 1;
            }
            continue;
        }
        break;
    }
    let mut opens = 0i32;
    let mut closes = 0i32;
    for &b in &bytes[i..j] {
        match b {
            b'(' => opens += 1,
            b')' => closes += 1,
            _ => {}
        }
    }
    while closes > opens && j > i + prefix && bytes[j - 1] == b')' {
        j -= 1;
        closes -= 1;
    }
    j
}

/// CJK 标点（句子/短语边界）：裸 URL 在此终止，避免把后续中文吞进链接。
/// 覆盖 CJK 符号标点、全角 ASCII 标点、中文引号/省略号/破折号与中点。
fn is_cjk_url_terminator(c: char) -> bool {
    matches!(
        c,
        '\u{3001}'..='\u{3003}'
            | '\u{3008}'..='\u{3011}'
            | '\u{3014}'..='\u{301B}'
            | '\u{301D}'..='\u{301F}'
            | '\u{3030}'
            | '\u{FF01}'..='\u{FF0F}'
            | '\u{FF1A}'..='\u{FF20}'
            | '\u{FF3B}'..='\u{FF40}'
            | '\u{FF5B}'..='\u{FF65}'
            | '\u{2018}'..='\u{201F}'
            | '\u{2013}'..='\u{2014}'
            | '\u{2025}'..='\u{2026}'
            | '\u{00B7}'
            | '\u{30FB}'
    )
}

/// 裸邮箱候选：`at` 指向 `@`。local 反向取 `[alnum .!#$%&'*+/=?^_`{|}~-]`，
/// 首尾须为字母数字；domain 正向取 `[alnum ._-]`，剥句末句点后要求至少一个点、
/// 末字符为字母数字（因此 `a@b.c-` / `a@b.c_` 整体不成链）。
fn scan_bare_email(bytes: &[u8], at: usize) -> Option<(usize, usize)> {
    let mut s = at;
    while s > 0 && is_email_local_byte(bytes[s - 1]) {
        s -= 1;
    }
    if s == at || !bytes[s].is_ascii_alphanumeric() || !bytes[at - 1].is_ascii_alphanumeric() {
        return None;
    }
    // scheme 前缀（`mailto:foo@bar.baz`）或路径分隔符后的片段不当作裸邮箱
    if s > 0 && matches!(bytes[s - 1], b':' | b'/' | b'\\' | b'@') {
        return None;
    }
    let mut end = at + 1;
    while end < bytes.len()
        && (bytes[end].is_ascii_alphanumeric() || matches!(bytes[end], b'.' | b'-' | b'_'))
    {
        end += 1;
    }
    while end > at + 1 && bytes[end - 1] == b'.' {
        end -= 1;
    }
    let domain = &bytes[at + 1..end];
    if !domain.contains(&b'.') || !domain[domain.len() - 1].is_ascii_alphanumeric() {
        return None;
    }
    let labels_ok = domain.split(|&b| b == b'.').all(|l| {
        !l.is_empty()
            && l.len() <= 63
            && l[0].is_ascii_alphanumeric()
            && l.iter().all(|c| c.is_ascii_alphanumeric() || *c == b'-')
    });
    labels_ok.then_some((s, end))
}

/// 裸邮箱 local 部分允许的字节（GFM atext + `.`）。
fn is_email_local_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b".!#$%&'*+/=?^_`{|}~-".contains(&b)
}

/// 追加裸链接节点并登记覆盖区间（`url` 与 `content` 同指源码本身）。
fn push_bare_link(
    nodes: &mut Vec<InlineNode>,
    covered: &mut Vec<(usize, usize)>,
    base: usize,
    s: usize,
    e: usize,
) {
    let range = Range::new(base + s, base + e);
    nodes.push(InlineNode {
        kind: InlineKind::Link,
        range,
        content: range,
        url: Some(range),
        title: None,
        children: Vec::new(),
    });
    covered.push((range.start, range.end));
}
