/// CommonMark：反斜杠可转义一切 ASCII 标点（`!` 为 Image 开标记首字符，亦在内）。
pub(super) fn is_escapable(c: char) -> bool {
    c.is_ascii_punctuation()
}

/// `text` 中第一个未被反斜杠转义的 `$` 字节偏移。连续反斜杠按奇偶判定
/// （`\\$` 是字面反斜杠 + 定界符，`\$` 是转义美元）。
pub(super) fn find_unescaped_dollar(text: &str) -> Option<usize> {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'\\' => {
                let mut n = 0usize;
                while i + n < b.len() && b[i + n] == b'\\' {
                    n += 1;
                }
                i += n;
                if i < b.len() && b[i] == b'$' {
                    // 奇数个反斜杠：`$` 被转义，跳过；偶数个：未转义（留待外层循环识别）。
                    if n % 2 == 1 {
                        i += 1;
                        continue;
                    }
                    return Some(i);
                }
                continue;
            }
            b'$' => return Some(i),
            _ => i += 1,
        }
    }
    None
}
