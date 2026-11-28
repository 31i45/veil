use super::*;

impl<'a> Ctx<'a> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn list_item(
        &mut self,
        s: &Session,
        id: BlockId,
        start: usize,
        end: usize,
        ordered: bool,
        depth: u8,
        task: Option<bool>,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let raw = slice_text(s, start, end);
        let text = blank_container_details_tags(&raw);
        let text = if self.blank_quote {
            blank_quote_markers(&text)
        } else {
            text
        };
        let visible = text.trim_end().len();
        let (prefix, content_rel) = list_prefix(&text, ordered, task.is_some());
        let nodes = s.block_inlines(id).unwrap_or_default();
        let indent = 16.0 + f32::from(depth) * 14.0;

        let mut items: Vec<LItem> = Vec::new();
        let st = Style::body();
        for c in prefix.chars() {
            items.push(LItem::Ch(c, st));
        }
        // 行内内容（从标记后开始）
        let base = start;
        let from = start + content_rel;
        let to = start + visible;
        if from < to {
            self.emit_inlines(&text, base, from, to, &nodes, st, &mut items, media);
        }
        let avail = (self.max_w() - indent).max(40.0);
        for line in fill_lines(items, avail, self.metrics) {
            self.emit_line(line, indent, BODY_SIZE, CellAlign::None, avail);
        }
        self.y += 2.0;
    }
}

/// 列表前缀与内容起点（相对块文本的字节偏移）。
fn list_prefix(text: &str, ordered: bool, task: bool) -> (String, usize) {
    let b = text.as_bytes();
    let mut i = 0;
    while i < b.len() && (b[i] == b' ' || b[i] == b'\t') {
        i += 1;
    }
    let mut num = String::new();
    if ordered {
        while i < b.len() && b[i].is_ascii_digit() {
            num.push(b[i] as char);
            i += 1;
        }
        if i < b.len() && (b[i] == b'.' || b[i] == b')') {
            i += 1;
        }
    } else if i < b.len() && matches!(b[i], b'-' | b'*' | b'+') {
        i += 1;
    }
    while i < b.len() && b[i] == b' ' {
        i += 1;
    }
    // 任务列表复选框
    if task && i + 2 < b.len() && b[i] == b'[' {
        let done = matches!(b[i + 1], b'x' | b'X');
        i += 3;
        while i < b.len() && b[i] == b' ' {
            i += 1;
        }
        return (if done { "☑ ".into() } else { "☐ ".into() }, i);
    }
    let prefix = if ordered {
        if num.is_empty() {
            "1. ".to_string()
        } else {
            format!("{num}. ")
        }
    } else {
        "• ".to_string()
    };
    (prefix, i)
}
