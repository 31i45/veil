use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn footnote_section(&mut self, s: &Session) {
        let mut seen: HashSet<String> = HashSet::new();
        let mut items: Vec<(usize, String, String)> = Vec::new();
        for (_, kind, range) in s.blocks() {
            if kind != BlockKind::FootnoteDef {
                continue;
            }
            let text = slice_text(s, range.start, range.end);
            let Some((id, body)) = split_footnote_def(&text) else {
                continue;
            };
            let Some(num) = self.footnotes.get(&id).copied() else {
                continue; // 未被引用：不占号也不输出
            };
            if !seen.insert(id.clone()) {
                continue; // 重复定义 first wins
            }
            items.push((num, id, footnote_plain_text(&body)));
        }
        if items.is_empty() {
            return;
        }
        items.sort_by_key(|(num, _, _)| *num);
        self.rule();
        let st = Style {
            size: 9.0,
            color: COL_MUTED,
            ..Style::body()
        };
        for (num, id, body) in items {
            // 定义项锚点：正文引用 `[n]` → 此处；本项编号 → 首次引用位置。
            self.ensure(self.metrics.line_height(9.0));
            self.anchors.insert(format!("fn:{id}"), (self.page, self.y));
            let idx = self.link_mark(LinkTarget::Anchor(format!("fnref:{id}")));
            let mut items: Vec<LItem> = Vec::new();
            items.push(LItem::LinkOpen(idx));
            for c in format!("[{num}]").chars() {
                items.push(LItem::Ch(c, st));
            }
            items.push(LItem::LinkClose);
            for c in format!(" {body}").chars() {
                items.push(LItem::Ch(c, st));
            }
            for line in fill_lines(items, self.max_w().max(24.0), self.metrics) {
                self.emit_line(line, 0.0, 9.0, CellAlign::None, self.max_w());
            }
        }
        self.y += 4.0;
    }
}

/// 已定义脚注 id → 编号（按文档首次引用递增；与 HTML 导出同口径）。
/// 缺定义的引用不编号：引用处保留原文，避免生成指向不存在条目的断号。
pub(super) fn collect_footnote_numbers(s: &Session) -> HashMap<String, usize> {
    let mut out = HashMap::new();
    for (idx, id) in s.footnote_ids().iter().enumerate() {
        if s.footnote_definition(id).is_some() {
            out.insert(id.clone(), s.footnote_number(id).unwrap_or(idx + 1));
        }
    }
    out
}

/// 脚注定义块源码 → (id, 正文)。首行剥 `[^id]:`，续行剥块要求的缩进。
fn split_footnote_def(text: &str) -> Option<(String, String)> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    let rest = first.trim_start().strip_prefix("[^")?;
    let (id, tail) = rest.split_once("]:")?;
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_alphanumeric() || c == '-' || c == '_')
    {
        return None;
    }
    let mut body = tail
        .strip_prefix(' ')
        .unwrap_or(tail)
        .trim_end_matches(['\r', '\n'])
        .to_string();
    for line in lines {
        let n = line.bytes().take(4).take_while(|&b| b == b' ').count();
        body.push(' ');
        body.push_str(line[n..].trim_end_matches(['\r', '\n']));
    }
    Some((id.to_string(), body))
}

/// 脚注定义正文 → 可读纯文本：保留文字/代码/任务标记，丢弃强调/反引号等标记。
/// 统一复用 core 的行内纯文本口径，避免 PDF 与 HTML 导出各自维护一份规则。
fn footnote_plain_text(md: &str) -> String {
    veil_core::html::plain_text_fragment(md).trim().to_string()
}
