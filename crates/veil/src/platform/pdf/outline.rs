//! 多级书签：标题层级树、兄弟链与页面跳转目标。

use pdf_writer::{Pdf, Ref};

use super::page::y_from_top;

/// 书签条目。`level` 为标题级别（1–6），用于构建父子树。
#[derive(Clone, Debug)]
pub struct OutlineItem {
    pub title: String,
    pub level: u8,
    pub page_idx: usize,
    pub top_y: f32,
}

/// 写入多级书签树（标题级别 → 父子/兄弟链），返回目录根引用。
/// 引用分配顺序：先根，再按文档顺序分配各条目，与 `render_pages` 其余对象一致。
pub(super) fn write_outline(
    pdf: &mut Pdf,
    outline: &[OutlineItem],
    page_refs: &[Ref],
    next_ref: &mut i32,
) -> Option<Ref> {
    // 无页面则没有可挂载的书签目标：直接不写大纲（避免下方 `len() - 1` 下溢）。
    if outline.is_empty() || page_refs.is_empty() {
        return None;
    }

    let root_ref = Ref::new(*next_ref);
    *next_ref += 1;
    let item_refs: Vec<Ref> = outline
        .iter()
        .map(|_| {
            let r = Ref::new(*next_ref);
            *next_ref += 1;
            r
        })
        .collect();

    let mut children: Vec<Vec<usize>> = vec![Vec::new(); outline.len()];
    let mut roots: Vec<usize> = Vec::new();
    let mut parent_of: Vec<Option<usize>> = vec![None; outline.len()];
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..outline.len() {
        while let Some(&top) = stack.last() {
            if outline[top].level >= outline[i].level {
                stack.pop();
            } else {
                break;
            }
        }
        parent_of[i] = stack.last().copied();
        match stack.last() {
            Some(&p) => children[p].push(i),
            None => roots.push(i),
        }
        stack.push(i);
    }

    // 兄弟链：prev/next 只在同一父级内连边
    let mut prev_of: Vec<Option<usize>> = vec![None; outline.len()];
    let mut next_of: Vec<Option<usize>> = vec![None; outline.len()];
    for group in children.iter().chain(std::iter::once(&roots)) {
        for w in group.windows(2) {
            next_of[w[0]] = Some(w[1]);
            prev_of[w[1]] = Some(w[0]);
        }
    }

    for (i, entry) in outline.iter().enumerate() {
        let page_idx = entry.page_idx.min(page_refs.len() - 1);
        let page_ref = page_refs[page_idx];
        let pdf_y = y_from_top(entry.top_y);

        let parent_ref = parent_of[i].map(|p| item_refs[p]).unwrap_or(root_ref);

        let mut item = pdf.outline_item(item_refs[i]);
        item.title(pdf_writer::TextStr(&entry.title));
        item.parent(parent_ref);
        if let Some(p) = prev_of[i] {
            item.prev(item_refs[p]);
        }
        if let Some(n) = next_of[i] {
            item.next(item_refs[n]);
        }
        if !children[i].is_empty() {
            let first = item_refs[children[i][0]];
            let last = item_refs[*children[i].last().unwrap()];
            item.first(first);
            item.last(last);
            item.count(children[i].len() as i32);
        }
        item.dest().page(page_ref).xyz(0.0, pdf_y, Some(1.0));
        drop(item);
    }

    let mut root = pdf.outline(root_ref);
    if let Some(&first) = roots.first() {
        root.first(item_refs[first]);
    }
    if let Some(&last) = roots.last() {
        root.last(item_refs[last]);
    }
    root.count(roots.len() as i32);
    drop(root);

    Some(root_ref)
}
