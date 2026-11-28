/// 全角圆括号（Chinese IME 常把图片语法写成 `![a]（p.png）`）：按字节比较，
/// 任意位置切片都安全（不会切在多字节字符内部）。
pub(super) const FW_OPEN: &[u8] = "（".as_bytes();
const FW_CLOSE: &[u8] = "）".as_bytes();

/// 链接目标解析结果：`(url_start, url_end, title 内容区间, 闭定界符之后)`。
pub(super) type LinkDest = (usize, usize, Option<(usize, usize)>, usize);

/// 解析 `](` 后的链接目标与可选 title（CommonMark §6.3）。
/// 返回 `(url_start, url_end, title, end)`：url 区间为内容（不含尖括号），
/// title 为 title 内容区间 `(start, end)`（不含引号/括号），end 为闭 `)` 之后。
/// 目标：`<...>`（无换行/未转义尖括号）或裸目标（无空格/换行/控制字符，括号须平衡）。
/// title：`"..."` / `'...'` / `(...)`（无换行，未转义闭标记结束）。
/// `image=true` 时闭定界符额外接受全角 `）`（可与半角 `)` 混用），目标内的
/// `（`/`）` 同样参与括号平衡；链接仍严格只认半角。
pub(super) fn parse_link_dest(s: &str, start: usize, image: bool) -> Option<LinkDest> {
    let b = s.as_bytes();
    let mut pos = start;
    // 跳过前导空白（含换行——CommonMark 允许组件间空白含换行）
    while pos < b.len() && matches!(b[pos], b' ' | b'\t' | b'\n' | b'\r') {
        pos += 1;
    }
    let (url_start, url_end);
    if pos < b.len() && b[pos] == b'<' {
        // 尖括号目标
        let cs = pos + 1;
        let mut i = cs;
        loop {
            if i >= b.len() {
                return None;
            }
            match b[i] {
                b'>' => {
                    let inner = &s[cs..i];
                    if inner.contains('\n') || inner.contains('\r') {
                        return None;
                    }
                    url_start = cs;
                    url_end = i;
                    pos = i + 1;
                    break;
                }
                b'\\' if i + 1 < b.len() => i += 2,
                b'<' | b'\n' | b'\r' => return None,
                _ => i += 1,
            }
        }
    } else {
        // 裸目标
        let mut depth: u32 = 0;
        let mut i = pos;
        loop {
            if i >= b.len() {
                return None; // 无 `)` 闭合
            }
            if b[i] == b')' {
                if depth == 0 {
                    url_start = pos;
                    url_end = i;
                    pos = i;
                    break;
                }
                depth -= 1;
                i += 1;
            } else if b[i] == b'(' {
                depth += 1;
                i += 1;
            } else if image && b[i..].starts_with(FW_CLOSE) {
                if depth == 0 {
                    url_start = pos;
                    url_end = i;
                    pos = i;
                    break;
                }
                depth -= 1;
                i += FW_CLOSE.len();
            } else if image && b[i..].starts_with(FW_OPEN) {
                depth += 1;
                i += FW_OPEN.len();
            } else if b[i] == b'\\' && i + 1 < b.len() {
                i += 2;
            } else if matches!(b[i], b' ' | b'\t' | b'\n' | b'\r') {
                url_start = pos;
                url_end = i;
                pos = i;
                break;
            } else if b[i] <= 0x1f || b[i] == 0x7f {
                return None;
            } else {
                i += 1;
            }
        }
        if depth > 0 {
            return None; // 括号未平衡
        }
    }
    // 跳过目标后空白（含换行）
    while pos < b.len() && matches!(b[pos], b' ' | b'\t' | b'\n' | b'\r') {
        pos += 1;
    }
    // 可选 title
    let mut title: Option<(usize, usize)> = None;
    if pos < b.len() && matches!(b[pos], b'"' | b'\'' | b'(') {
        let close = match b[pos] {
            b'"' => b'"',
            b'\'' => b'\'',
            _ => b')',
        };
        pos += 1;
        let ts = pos;
        loop {
            if pos >= b.len() {
                return None;
            }
            match b[pos] {
                b'\\' if pos + 1 < b.len() => pos += 2,
                b'\n' | b'\r' => return None,
                c if c == close => {
                    title = Some((ts, pos));
                    pos += 1;
                    break;
                }
                _ => pos += 1,
            }
        }
        while pos < b.len() && matches!(b[pos], b' ' | b'\t' | b'\n' | b'\r') {
            pos += 1;
        }
    }
    if pos < b.len() && b[pos] == b')' {
        Some((url_start, url_end, title, pos + 1))
    } else if image && b[pos..].starts_with(FW_CLOSE) {
        Some((url_start, url_end, title, pos + FW_CLOSE.len()))
    } else {
        // 旧版 Veil 插入的目录锚点含空格（`(#第三章 - 结论)`、`(#11- 背景)`）：
        // 标准裸目标在空白处即终止，整条链接会退化成纯文本。仅对同文档锚点
        // （目标以 `#` 开头）放宽空白，其它目标/危险 scheme 保持严格解析。
        parse_fragment_dest(s, start, image)
    }
}

/// 图片目标的空白容错（仅全角定界符场景）：标准裸目标在空白处即止，
/// `![图]（未命名 图.png）` 会整段退化成文字。这里取到首个未嵌套的闭定界符
/// （`）` 或 `)`），允许目标含空格/制表符，首尾空白裁掉；跨行仍不识别。
pub(super) fn parse_image_dest_spaces(s: &str, start: usize) -> Option<LinkDest> {
    let b = s.as_bytes();
    let mut depth: u32 = 0;
    let mut i = start;
    while i < b.len() {
        if b[i] == b')' {
            if depth == 0 {
                let (a, z) = trim_dest_span(b, start, i);
                return Some((a, z, None, i + 1));
            }
            depth -= 1;
            i += 1;
        } else if b[i] == b'(' {
            depth += 1;
            i += 1;
        } else if b[i..].starts_with(FW_CLOSE) {
            if depth == 0 {
                let (a, z) = trim_dest_span(b, start, i);
                return Some((a, z, None, i + FW_CLOSE.len()));
            }
            depth -= 1;
            i += FW_CLOSE.len();
        } else if b[i..].starts_with(FW_OPEN) {
            depth += 1;
            i += FW_OPEN.len();
        } else if b[i] == b'\\' && i + 1 < b.len() {
            i += 2;
        } else if matches!(b[i], b'\n' | b'\r') || (b[i] < 0x20 && b[i] != b'\t') {
            return None;
        } else {
            i += 1;
        }
    }
    None
}

/// 目标区间首尾的空白/制表符裁除（字节偏移）。
fn trim_dest_span(b: &[u8], start: usize, end: usize) -> (usize, usize) {
    let mut a = start;
    let mut z = end;
    while a < z && matches!(b[a], b' ' | b'\t') {
        a += 1;
    }
    while z > a && matches!(b[z - 1], b' ' | b'\t') {
        z -= 1;
    }
    (a, z)
}

/// 同文档锚点容错目标：`#` 起头、允许空白、括号须平衡、不得跨行。
/// 只放宽空白与括号——`#` 片段不会交给系统 shell，安全面与标准解析一致。
fn parse_fragment_dest(s: &str, start: usize, image: bool) -> Option<LinkDest> {
    let b = s.as_bytes();
    let mut pos = start;
    while pos < b.len() && matches!(b[pos], b' ' | b'\t') {
        pos += 1;
    }
    if b.get(pos) != Some(&b'#') {
        return None;
    }
    let url_start = pos;
    let mut depth: u32 = 0;
    let mut i = pos;
    loop {
        if i >= b.len() {
            return None; // 无 `)` 闭合
        }
        if b[i] == b')' {
            if depth == 0 {
                return Some((url_start, i, None, i + 1));
            }
            depth -= 1;
            i += 1;
        } else if b[i] == b'(' {
            depth += 1;
            i += 1;
        } else if image && b[i..].starts_with(FW_CLOSE) {
            if depth == 0 {
                return Some((url_start, i, None, i + FW_CLOSE.len()));
            }
            depth -= 1;
            i += FW_CLOSE.len();
        } else if image && b[i..].starts_with(FW_OPEN) {
            depth += 1;
            i += FW_OPEN.len();
        } else if b[i] == b'\\' && i + 1 < b.len() {
            i += 2;
        } else if matches!(b[i], b'\n' | b'\r') || (b[i] < 0x20 && b[i] != b'\t') {
            return None;
        } else {
            i += 1;
        }
    }
}
