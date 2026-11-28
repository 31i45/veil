//! 脚注区与脚注/链接定义收集。

use std::collections::HashMap;

use crate::syntax::BlockKind;
use crate::{BlockId, Range, Session};

impl super::Renderer<'_> {
    /// 文末脚注区（逐字复刻产品结构）。
    pub(super) fn footnotes_html(&mut self, defs: &HashMap<String, String>) -> String {
        let ids: Vec<String> = self.s.footnote_ids().to_vec();
        let mut items = String::new();
        for (idx, id) in ids.iter().enumerate() {
            let Some(body) = defs.get(id) else {
                continue;
            };
            let n = self.s.footnote_number(id).unwrap_or(idx + 1);
            let inner = self.render_sub(body, false, true);
            let inner = inner.trim_end_matches('\n');
            let back = format!("<a class=\"fnback\" href=\"#fnref-{n}\">↩</a>");
            let inner = match inner.rfind("</p>") {
                Some(pos) => format!("{} {back}{}", &inner[..pos], &inner[pos..]),
                None if inner.is_empty() => format!("<p>{back}</p>"),
                None => format!("<p>{inner} {back}</p>"),
            };
            let item = format!("<li id=\"fn-{n}\">{inner}</li>\n");
            items.push_str(&item);
        }
        if items.is_empty() {
            return String::new();
        }
        format!("<section class=\"footnotes\">\n<hr>\n<ol>\n{items}</ol>\n</section>\n")
    }
}

/// 收集根文档全部链接引用定义源码，供嵌入子文档前置（旧 `with_defs` 口径）：
/// 每条定义以换行结尾，整体再补一个空行，避免定义与正文懒续行粘连。
pub(super) fn collect_link_defs(session: &Session) -> String {
    let mut out = String::new();
    for (_, kind, range) in session.blocks() {
        if kind != BlockKind::LinkRefDef {
            continue;
        }
        let Some(text) = session.text_slice(range) else {
            continue;
        };
        out.push_str(&text);
        if !text.ends_with('\n') {
            out.push('\n');
        }
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out
}

pub(super) fn collect_footnote_defs(
    session: &Session,
    blocks: &[(BlockId, BlockKind, Range)],
) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for (_, kind, range) in blocks {
        if *kind != BlockKind::FootnoteDef {
            continue;
        }
        let Some(text) = session.text_slice(*range) else {
            continue;
        };
        if let Some((id, body)) = split_footnote_def(&text) {
            out.entry(id).or_insert(body);
        }
    }
    out
}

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
    let mut body = String::new();
    body.push_str(
        tail.strip_prefix(' ')
            .unwrap_or(tail)
            .trim_end_matches(['\r', '\n']),
    );
    for line in lines {
        body.push('\n');
        body.push_str(strip_continuation_indent(line));
    }
    Some((id.to_string(), body))
}

fn strip_continuation_indent(line: &str) -> &str {
    let n = line.bytes().take(4).take_while(|&b| b == b' ').count();
    &line[n..]
}
