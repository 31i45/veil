use crate::syntax::model::{HtmlAttrs, ImageAlign};

/// 行内 HTML 标签/自动链接的结束位置（`>` 之后）：`lt` 处 `<` 后须接字母或 /!?，
/// 且其后存在 `>`；否则返回 None（按普通字符处理）。
pub(super) fn html_tag_end(s: &str, lt: usize) -> Option<usize> {
    let b = s.as_bytes();
    let tag_like = matches!(b.get(lt + 1), Some(c) if c.is_ascii_alphabetic()
        || *c == b'/' || *c == b'!' || *c == b'?');
    if !tag_like {
        return None;
    }
    // 引号内的 `>`（如 `style="font-family:'a>b'"`）不是标签结束；找不到合法结束
    // 则回退到第一个 `>`（保持历史容错行为，不把整段吞掉）。
    let mut quote = 0u8;
    let mut i = lt + 1;
    while i < b.len() {
        let c = b[i];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if c == b'>' {
            return Some(i + 1);
        }
        i += 1;
    }
    s[lt..].find('>').map(|rel| lt + rel + 1)
}

/// 显式尺寸属性值 → 像素数：只接受纯十进制数字（可带首尾空白），且必须 > 0。
/// `0` / 空串 / `100px` / `-5` / 溢出 u32 的长数字都视为非法（返回 None，属性忽略）。
fn parse_px(v: Option<&str>) -> Option<u32> {
    let t = v?.trim();
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse::<u32>().ok().filter(|n| *n > 0)
}

/// 从一段开标签源码（如 `<abbr title="x">`）中抽取标签名、是否自闭合、白名单属性。
/// 标签名必须以字母开头、后接 alnum/-；不满足返回 None（不是合法标签）。
/// 属性名必须以字母开头；白名单收集 `title`/`src`/`alt`（`<a>` 另收 `href`、
/// `<img>` 另收 `width`/`height`）与净化后的 `style`；`on*` 一律忽略；
/// `src`/`href` 统一经 [`crate::link_url_is_safe`] 过滤，非白名单 scheme 置空。
/// 属性值支持 `"..."` / `'...'` / 无引号。
pub(super) fn parse_open_tag(src: &str) -> Option<(String, bool, HtmlAttrs)> {
    // src 形如 "kbd>" 或 "img src=\"x\" />"（不含 `<`）。须以字母开头。
    let bytes = src.as_bytes();
    if bytes.is_empty() || !bytes[0].is_ascii_alphabetic() {
        return None;
    }
    // 标签名：字母 + alnum + -
    let mut tn = 1;
    while tn < bytes.len() && (bytes[tn].is_ascii_alphanumeric() || bytes[tn] == b'-') {
        tn += 1;
    }
    let tag_name = src[..tn].to_ascii_lowercase();
    let rest = &src[tn..];
    let rb = rest.as_bytes();
    let mut i = 0;
    let mut attrs = HtmlAttrs::default();
    let mut self_closed = false;
    'outer: while i < rb.len() {
        // 跳过前导空白
        while i < rb.len() && matches!(rb[i], b' ' | b'\t' | b'\n' | b'\r') {
            i += 1;
        }
        if i >= rb.len() {
            break;
        }
        if rb[i] == b'/' {
            // 自闭合标记：`/>`
            if rb.get(i + 1) == Some(&b'>') {
                self_closed = true;
                break;
            }
            i += 1;
            continue;
        }
        if rb[i] == b'>' {
            break;
        }
        // 属性名：字母 + alnum + - + _ + . + :
        if !rb[i].is_ascii_alphabetic() && rb[i] != b'_' {
            // 非合法属性字符——跳过整段直到下一个空白或 >
            while i < rb.len() && !matches!(rb[i], b' ' | b'\t' | b'>' | b'/') {
                i += 1;
            }
            continue;
        }
        let an_start = i;
        i += 1;
        while i < rb.len()
            && (rb[i].is_ascii_alphanumeric() || matches!(rb[i], b'_' | b'.' | b':' | b'-'))
        {
            i += 1;
        }
        let an = &rest[an_start..i].to_ascii_lowercase();
        // 跳 `=` 与可选引号
        let mut val: Option<String> = None;
        if i < rb.len() && rb[i] == b'=' {
            i += 1;
            while i < rb.len() && matches!(rb[i], b' ' | b'\t') {
                i += 1;
            }
            let quote = if i < rb.len() && (rb[i] == b'"' || rb[i] == b'\'') {
                let q = rb[i];
                i += 1;
                q
            } else {
                0 // 无引号
            };
            let vs = i;
            if quote != 0 {
                while i < rb.len() && rb[i] != quote {
                    i += 1;
                }
                if i < rb.len() {
                    // i 当前指向闭引号；[vs..i) 是纯值
                    val = Some(rest[vs..i].to_string());
                    i += 1; // 跳过闭引号
                }
            } else {
                while i < rb.len() && !matches!(rb[i], b' ' | b'\t' | b'>' | b'/') {
                    i += 1;
                }
                val = Some(rest[vs..i.min(rb.len())].to_string());
            }
            if quote != 0 && i <= vs {
                // 没找到闭引号——放弃这个属性
                continue 'outer;
            }
        }
        // 白名单属性收集
        let on_event = an.starts_with("on");
        if on_event {
            continue; // 事件属性一律忽略
        }
        if an == "style" {
            // 只保留白名单属性与合法值；非法声明逐条丢弃，标签本身仍生效。
            if let Some(v) = val {
                attrs.style = crate::syntax::model::sanitize_style(&v);
            }
            continue;
        }
        match an.as_str() {
            "title" => attrs.title = val,
            "src" => {
                if let Some(ref v) = val {
                    // 非白名单 scheme（javascript:/data:/file:/vbscript: 等）连 src 都不写。
                    if !crate::link_url_is_safe(v) {
                        attrs.src = None;
                        attrs.remote_src = None;
                        continue;
                    }
                    let lower = v.to_ascii_lowercase();
                    if lower.starts_with("http://") || lower.starts_with("https://") {
                        // 远程地址不写入 src（导出/PDF 依赖 src 为空），仅存 remote_src 供 UI 加载。
                        attrs.src = None;
                        attrs.remote_src = Some(v.trim().to_string());
                    } else {
                        attrs.src = val;
                    }
                }
            }
            // `<font color="…">`：旧式 HTML 着色属性，等价于 `style="color:…"`。
            // 归一化成 `#rrggbb` 后并入 style 通道，屏幕/导出/PDF 共用同一解析结果；
            // 若同一标签还带 `style`，把属性声明放在前面，保证 CSS 优先级（style 胜出）。
            "color" if tag_name == "font" => {
                if let Some(hex) = val
                    .as_deref()
                    .and_then(crate::syntax::model::normalize_css_color)
                {
                    let decl = format!("color:{hex}");
                    attrs.style = Some(match attrs.style.take() {
                        Some(s) if !s.is_empty() => format!("{decl}; {s}"),
                        _ => decl,
                    });
                }
            }
            "alt" => attrs.alt = val,
            // `<details open>` 是布尔属性：只保留属性存在性，导出时写回 `open`
            // （值本身无安全语义，任何写法都等价于 true）。
            "open" if tag_name == "details" => attrs.open = true,
            // 显式尺寸只对 `<img>` 有意义（其它标签渲染/导出都不读这两个字段）。
            // 只接受纯十进制数字：`100px` / `50%` / 负数等一律当非法值忽略，
            // 避免把非像素语义的单位误当像素放大版面。
            "width" if tag_name == "img" => attrs.width = parse_px(val.as_deref()),
            "height" if tag_name == "img" => attrs.height = parse_px(val.as_deref()),
            // 对齐只收集 left/center/right；其它值（含 CSS 单位/表达式）一律忽略。
            "align" if tag_name == "img" => {
                attrs.align = val.as_deref().and_then(ImageAlign::parse);
            }
            // 只有 `<a>` 的 href 参与渲染/导出；非白名单 scheme 置空（保留标签与文字）。
            "href" if tag_name == "a" => {
                if let Some(ref v) = val {
                    attrs.href = crate::link_url_is_safe(v).then(|| v.clone());
                }
            }
            _ => {}
        }
    }
    Some((tag_name, self_closed, attrs))
}

/// 交叉标签尾部：`close_gt` 处紧跟一个闭标签 `</name>`，而 name 在 `[start, close_gt)`
/// 内有开标签却无配对闭标签 → 返回该闭标签之后的位置。返回 None 表示配对正常。
pub(super) fn cross_tag_tail(src: &str, start: usize, close_gt: usize) -> Option<usize> {
    let rest = src.get(close_gt..)?.strip_prefix("</")?;
    let name_end = rest.find(['>', '/', ' ', '\t', '\n', '\r'])?;
    let name = rest[..name_end].to_ascii_lowercase();
    if name.is_empty() || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        return None;
    }
    let inner = src[start..close_gt].to_ascii_lowercase();
    let needle = format!("<{name}");
    let opened = inner.match_indices(&needle).any(|(i, _)| {
        matches!(
            inner.as_bytes().get(i + needle.len()),
            None | Some(b'>') | Some(b'/') | Some(b' ') | Some(b'\t') | Some(b'\n') | Some(b'\r')
        )
    });
    if !opened {
        return None;
    }
    let gt = rest.find('>')?;
    Some(close_gt + 2 + gt + 1)
}

/// 在开标签结束 `open_end`（`>` 之后）处向后扫描，找同一 `tag_name` 的合法闭标签。
/// 扫描时跳过 `<!-- -->` / `<![CDATA[...]]>` / `<?...?>` / `<!...>` / 自闭合标签，
/// 并正确处理同类嵌套（如 `<div>a<div>b</div></div>`）。找到返回闭标签 `<` 的位置；
/// 到 EOF 仍未找到返回 None。`void_tags` 为自闭合标签集（不参与配对计数）。
pub(super) fn find_matching_close(src: &str, open_end: usize, tag_name: &str) -> Option<usize> {
    let bytes = src.as_bytes();
    let mut i = open_end;
    let mut depth = 0i32;
    while i < bytes.len() {
        if bytes[i] != b'<' {
            i += 1;
            continue;
        }
        // 跳过注释/CDATA/PI/DOCTYPE——整段吞掉
        if src[i..].starts_with("<!--") {
            let end = src[i..]
                .find("-->")
                .map(|r| i + r + 3)
                .unwrap_or(bytes.len());
            i = end;
            continue;
        }
        if src[i..].starts_with("<![CDATA[") {
            let end = src[i..]
                .find("]]>")
                .map(|r| i + r + 3)
                .unwrap_or(bytes.len());
            i = end;
            continue;
        }
        if bytes.get(i + 1) == Some(&b'?') {
            let end = src[i..].find('>').map(|r| i + r + 1).unwrap_or(bytes.len());
            i = end;
            continue;
        }
        if bytes.get(i + 1) == Some(&b'!')
            && bytes.get(i + 2).is_some_and(|c| c.is_ascii_uppercase())
        {
            let end = src[i..].find('>').map(|r| i + r + 1).unwrap_or(bytes.len());
            i = end;
            continue;
        }
        // 解析标签名
        let after_lt = &src[i + 1..];
        let (closing, name_start) = if after_lt.starts_with('/') {
            (true, 1)
        } else {
            (false, 0)
        };
        let nb = after_lt.as_bytes();
        if nb.get(name_start).is_none_or(|c| !c.is_ascii_alphabetic()) {
            i += 1;
            continue;
        }
        let mut nl = 1usize;
        while nl + name_start < nb.len()
            && (nb[nl + name_start].is_ascii_alphanumeric() || nb[nl + name_start] == b'-')
        {
            nl += 1;
        }
        let name_here = after_lt[name_start..name_start + nl].to_ascii_lowercase();
        // 找 `>` 看是否自闭合（引号内的 `>` 不算结束）
        let tag_end = html_tag_end(src, i);
        let self_closed = tag_end.is_some_and(|te| src[i..te - 1].trim_end().ends_with('/'));
        if self_closed && !closing {
            // 自闭合开标签：不计入 depth，直接跳过
            i = tag_end.unwrap_or(bytes.len());
            continue;
        }
        if closing {
            if name_here == tag_name {
                if depth == 0 {
                    return Some(i); // 匹配成功
                } else {
                    depth -= 1;
                }
            }
        } else {
            if name_here == tag_name {
                depth += 1;
            }
        }
        i = tag_end.unwrap_or(bytes.len());
    }
    None
}
