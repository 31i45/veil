//! 列表几何还原与 `<ul>/<ol>` 渲染。

use crate::syntax::BlockKind;
use crate::{BlockId, Range, Session};

use super::block::strip_columns;
use super::MAX_NESTING_DEPTH;

struct ListMarker {
    /// 首行缩进列数。
    indent: usize,
    /// 内容起始列数（用于续行去缩进与嵌套判定）。
    content_col: usize,
    /// 内容起始字节偏移（首行内）。
    content_byte: usize,
    ordered: bool,
    marker: u8,
    start: u64,
}

struct ItemInfo {
    marker: ListMarker,
    task: Option<bool>,
    fragment: String,
    loose_internal: bool,
    separated: bool,
    literal_setext: bool,
}

struct ListNode {
    ordered: bool,
    start: u64,
    loose: bool,
    items: Vec<ListItemNode>,
}

struct ListItemNode {
    task: Option<bool>,
    fragment: String,
    children: Vec<ListNode>,
    literal_setext: bool,
}

impl super::Renderer<'_> {
    /// 列表项连续段：按首行几何还原嵌套层级并成组渲染 `<ul>/<ol>`。
    pub(super) fn render_list_run(&mut self, items: &[(BlockId, BlockKind, Range)]) {
        let mut infos: Vec<ItemInfo> = Vec::with_capacity(items.len());
        let mut prev_end: Option<usize> = None;
        for (id, kind, range) in items {
            let Some(text) = self.s.text_slice(*range) else {
                continue;
            };
            let Some(marker) = list_marker(&text) else {
                continue;
            };
            let task = match kind {
                BlockKind::ListItem { task, .. } => *task,
                _ => None,
            };
            let mut fragment = item_fragment(&text, &marker);
            if task.is_some() {
                fragment = strip_task_marker(&fragment);
            }
            let loose = fragment_is_loose(&fragment);
            let literal_setext = item_has_lazy_line(&text);
            let separated = prev_end
                .and_then(|p| self.s.text_slice(Range::new(p, range.start)))
                .is_some_and(|gap| gap.contains('\n'));
            prev_end = Some(range.end);
            let _ = id;
            infos.push(ItemInfo {
                marker,
                task,
                fragment,
                loose_internal: loose,
                separated,
                literal_setext,
            });
        }
        let roots = build_list_tree(&infos);
        for list in &roots {
            self.render_list(list);
        }
    }

    fn render_list(&mut self, list: &ListNode) {
        self.ensure_line_start();
        let open = if list.ordered {
            if list.start != 1 {
                format!("<ol start=\"{}\">\n", list.start)
            } else {
                "<ol>\n".to_string()
            }
        } else {
            "<ul>\n".to_string()
        };
        self.write(&open);
        for item in &list.items {
            self.write("<li>");
            let prev_tight = self.tight;
            self.tight = !list.loose;
            // 产品档沿用旧导出的「定义按源码可见」；一致性档按 CommonMark 不输出定义。
            let literal_link_defs = self.enrich();
            let mut content = self.render_sub_with(
                &item.fragment,
                !list.loose,
                false,
                true,
                literal_link_defs,
                item.literal_setext,
            );
            self.tight = prev_tight;
            if let Some(checked) = item.task {
                // 产品档沿用既有导出的 pulldown 属性序/自闭合/换行形态；
                // 一致性档保持 GFM 规范形态（属性序不同、无斜杠）。
                let (input, sep) = if self.enrich() {
                    (
                        if checked {
                            "<input disabled=\"\" type=\"checkbox\" checked=\"\"/>"
                        } else {
                            "<input disabled=\"\" type=\"checkbox\"/>"
                        },
                        "\n",
                    )
                } else {
                    (
                        if checked {
                            "<input checked=\"\" disabled=\"\" type=\"checkbox\">"
                        } else {
                            "<input disabled=\"\" type=\"checkbox\">"
                        },
                        " ",
                    )
                };
                if list.loose {
                    content = content.replacen("<p>", &format!("<p>{input}{sep}"), 1);
                } else {
                    content = format!("{input}{sep}{content}");
                }
            }
            self.write(&content);
            for child in &item.children {
                self.render_list(child);
            }
            self.write("</li>\n");
        }
        let close = if list.ordered { "</ol>\n" } else { "</ul>\n" };
        self.write(close);
    }
}

/// 首行列表标记几何（tab 按 4 列制表位展开）。
fn list_marker(line: &str) -> Option<ListMarker> {
    let b = line.as_bytes();
    let mut i = 0usize;
    let mut indent = 0usize;
    while i < b.len() {
        match b[i] {
            b' ' => {
                indent += 1;
                i += 1;
            }
            b'\t' => {
                indent += 4 - (indent % 4);
                i += 1;
            }
            _ => break,
        }
    }
    let (ordered, marker, marker_len, start_digits) = if b.get(i).is_some_and(u8::is_ascii_digit) {
        let ds = i;
        while i < b.len() && b[i].is_ascii_digit() && i - ds < 9 {
            i += 1;
        }
        let digits = &line[ds..i];
        let marker = match b.get(i)? {
            b'.' => b'.',
            b')' => b')',
            _ => return None,
        };
        i += 1;
        (true, marker, i - ds, Some(digits))
    } else {
        let marker = match b.get(i)? {
            b'-' => b'-',
            b'*' => b'*',
            b'+' => b'+',
            _ => return None,
        };
        i += 1;
        (false, marker, 1usize, None)
    };
    let start = match start_digits {
        Some(d) => d.parse::<u64>().ok()?,
        None => 1,
    };
    let mut spaces = 0usize;
    while i < b.len() {
        match b[i] {
            b' ' => {
                spaces += 1;
                i += 1;
            }
            b'\t' => {
                spaces += 4 - ((indent + marker_len + spaces) % 4);
                i += 1;
            }
            _ => break,
        }
    }
    if i < b.len() && spaces == 0 && !matches!(b[i], b'\r' | b'\n') {
        return None;
    }
    let blank = line[i..].trim().is_empty();
    let content_col = if blank || spaces >= 5 {
        indent + marker_len + 1
    } else {
        indent + marker_len + spaces
    };
    Some(ListMarker {
        indent,
        content_col,
        content_byte: i,
        ordered,
        marker,
        start,
    })
}

/// 列表项内容（首行从 content_byte 起；续行剥至多 content_col 列缩进）。
fn item_fragment(text: &str, m: &ListMarker) -> String {
    let mut out = String::with_capacity(text.len());
    for (idx, line) in text.split_inclusive('\n').enumerate() {
        if idx == 0 {
            out.push_str(&line[m.content_byte.min(line.len())..]);
        } else {
            out.push_str(strip_columns(line, m.content_col));
        }
    }
    out
}

/// 列表项是否含懒续行（首行之后存在顶格非空行）：这类行在旧导出中只是段落
/// 文本，不开启 Setext 标题等块结构。
fn item_has_lazy_line(text: &str) -> bool {
    text.split_inclusive('\n').skip(1).any(|line| {
        let t = line.trim_end_matches(['\r', '\n']);
        !t.trim().is_empty() && !t.starts_with([' ', '\t'])
    })
}

/// 剥除 GFM 任务框前缀 `[x] `/`[ ] `（含紧随一个空格）。
fn strip_task_marker(fragment: &str) -> String {
    if let Some(rest) = fragment
        .strip_prefix("[x] ")
        .or_else(|| fragment.strip_prefix("[X] "))
        .or_else(|| fragment.strip_prefix("[ ] "))
    {
        rest.to_string()
    } else {
        fragment.to_string()
    }
}

/// 片段是否为「松」内容：项内两个块级元素之间出现空白行（代码块内部的空行不算）。
fn fragment_is_loose(md: &str) -> bool {
    let s = Session::open(md);
    let blocks = s.blocks();
    for pair in blocks.windows(2) {
        let gap = Range::new(pair[0].2.end, pair[1].2.start);
        if s.text_slice(gap).is_some_and(|g| g.contains('\n')) {
            return true;
        }
    }
    false
}

fn build_list_tree(infos: &[ItemInfo]) -> Vec<ListNode> {
    struct ArenaItem {
        info: usize,
        children: Vec<usize>, // 子列表 id
    }
    struct ArenaList {
        ordered: bool,
        marker: u8,
        start: u64,
        items: Vec<usize>,
        loose: bool,
    }
    let mut lists: Vec<ArenaList> = Vec::new();
    let mut items: Vec<ArenaItem> = Vec::new();
    let mut roots: Vec<usize> = Vec::new();
    // (content_col, item_id, list_id)
    let mut stack: Vec<(usize, usize, usize)> = Vec::new();

    for (idx, info) in infos.iter().enumerate() {
        let indent = info.marker.indent;
        while let Some(&(cc, _, _)) = stack.last() {
            if indent < cc {
                stack.pop();
            } else {
                break;
            }
        }
        let parent = stack.last().map(|&(_, item, _)| item);
        let parent_list = stack.last().map(|&(_, _, lid)| lid);
        // 目标列表：根层或父项下的最后一个同类列表。
        let target = match parent {
            None => roots
                .iter()
                .rev()
                .find(|&&lid| {
                    let l = &lists[lid];
                    l.ordered == info.marker.ordered && l.marker == info.marker.marker
                })
                .copied(),
            Some(pid) => items[pid]
                .children
                .iter()
                .rev()
                .find(|&&lid| {
                    let l = &lists[lid];
                    l.ordered == info.marker.ordered && l.marker == info.marker.marker
                })
                .copied(),
        };
        let list_id = match target {
            Some(lid) => lid,
            None => {
                let lid = lists.len();
                let l = ArenaList {
                    ordered: info.marker.ordered,
                    marker: info.marker.marker,
                    start: info.marker.start,
                    items: Vec::new(),
                    loose: false,
                };
                lists.push(l);
                match parent {
                    None => roots.push(lid),
                    Some(pid) => items[pid].children.push(lid),
                }
                // 父项内容与首个嵌套项之间有空行：外层列表变松（项内空行规则）。
                if info.separated {
                    if let Some(pl) = parent_list {
                        lists[pl].loose = true;
                    }
                }
                lid
            }
        };
        let item_id = items.len();
        items.push(ArenaItem {
            info: idx,
            children: Vec::new(),
        });
        let is_first = lists[list_id].items.is_empty();
        lists[list_id].items.push(item_id);
        if info.loose_internal || (!is_first && info.separated) {
            lists[list_id].loose = true;
        }
        // 深嵌套上限：超过后不再加深树，后续更深项作为最深层兄弟项输出
        // （内容不丢失，同时保证 build/render_list 递归有界，防栈溢出）。
        if stack.len() < MAX_NESTING_DEPTH {
            stack.push((info.marker.content_col, item_id, list_id));
        }
    }

    fn build(lid: usize, lists: &[ArenaList], items: &[ArenaItem], infos: &[ItemInfo]) -> ListNode {
        let l = &lists[lid];
        let items_out = l
            .items
            .iter()
            .map(|&iid| {
                let it = &items[iid];
                let info = &infos[it.info];
                ListItemNode {
                    task: info.task,
                    fragment: info.fragment.clone(),
                    children: it
                        .children
                        .iter()
                        .map(|&c| build(c, lists, items, infos))
                        .collect(),
                    literal_setext: info.literal_setext,
                }
            })
            .collect();
        ListNode {
            ordered: l.ordered,
            start: l.start,
            loose: l.loose,
            items: items_out,
        }
    }

    roots
        .iter()
        .map(|&lid| build(lid, &lists, &items, infos))
        .collect()
}
