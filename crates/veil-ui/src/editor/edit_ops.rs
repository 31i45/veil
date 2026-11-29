use super::*;

impl Editor {
    /// Tab / Shift+Tab（C3）：无选区时 Tab 在光标处插 4 空格、Shift+Tab 反缩进当前行；
    /// 有选区时对触及的每一行做行首前缀变换，整段一次 `Replace`——单撤销步可整体回退。
    /// 落点按行前缀增量平移：caret 含行首前缀（Bias::Right），anchor 不含
    /// （Bias::Left 恒留新行首之前，与 mark 偏置语义一致）。
    pub(super) fn apply_indent(&mut self, indent: bool) -> Option<Vec<BlockId>> {
        let selection = self.selection();
        if selection.is_none() && indent {
            let at = self.caret();
            let dirty = self
                .session
                .apply(Edit::Insert {
                    at,
                    text: INDENT.into(),
                })
                .expect("caret 恒合法")
                .dirty_blocks;
            self.collapse_to(self.caret());
            return Some(dirty);
        }
        let sel = selection.unwrap_or_else(|| self.line_bounds(self.caret()));
        let plan = self.indent_plan(sel, !indent)?;
        let (caret, anchor) = (self.caret(), self.anchor_offset());
        let (new_caret, new_anchor) = (plan.map(caret, true), plan.map(anchor, false));
        let dirty = self
            .session
            .apply(Edit::Replace {
                range: plan.span,
                text: plan.text,
            })
            .ok()?
            .dirty_blocks;
        self.set_marks(new_caret, new_anchor);
        Some(dirty)
    }

    /// Alt+↑/↓（行移动）：把选区覆盖的行（无选区则光标所在行）整体上/下移一行。
    /// 行内容按行序重排、分隔符位置不变——CRLF 与「末行是否带换行」原样保留；
    /// 整段一次 `Replace` = 单撤销步。端点按 (行, 列) 映射，光标随行移动。
    pub(super) fn move_lines(&mut self, up: bool) -> Option<Vec<BlockId>> {
        let len = self.session.text_len();
        let text = self.session.text_slice(Range::new(0, len))?;
        let starts = line_starts(&text);
        let count = starts.len();
        let (first, last) = match self.selection() {
            Some(sel) => {
                let a = line_index(&starts, sel.start);
                let mut b = line_index(&starts, sel.end);
                // 选区终点恰在行首：该行未被选中，不参与移动（主流编辑器语义）
                if b > a && sel.end == starts[b] {
                    b -= 1;
                }
                (a, b)
            }
            None => {
                let i = line_index(&starts, self.caret());
                (i, i)
            }
        };
        if up && first == 0 {
            return None;
        }
        if !up && last + 1 >= count {
            return None;
        }
        // 行内容与分隔符分离：分隔符按位置保留（重排只动内容）
        let mut lines: Vec<&str> = Vec::with_capacity(count);
        let mut seps: Vec<&str> = Vec::with_capacity(count);
        for (i, &s) in starts.iter().enumerate() {
            let e = starts.get(i + 1).copied().unwrap_or(len);
            let mut ce = e;
            if ce > s && text.as_bytes()[ce - 1] == b'\n' {
                ce -= 1;
                if ce > s && text.as_bytes()[ce - 1] == b'\r' {
                    ce -= 1;
                }
            }
            lines.push(&text[s..ce]);
            seps.push(&text[ce..e]);
        }
        let (lo, hi, delta) = if up {
            (first - 1, last, -1isize)
        } else {
            (first, last + 1, 1isize)
        };
        if up {
            lines[lo..=hi].rotate_left(1);
        } else {
            lines[lo..=hi].rotate_right(1);
        }
        let span_start = starts[lo];
        let span_end = starts.get(hi + 1).copied().unwrap_or(len);
        let mut seg = String::with_capacity(span_end - span_start);
        for i in lo..=hi {
            seg.push_str(lines[i]);
            seg.push_str(seps[i]);
        }
        let (caret, anchor) = (self.caret(), self.anchor_offset());
        let mut new_text = String::with_capacity(len + seg.len() - (span_end - span_start));
        new_text.push_str(&text[..span_start]);
        new_text.push_str(&seg);
        new_text.push_str(&text[span_end..]);
        let new_starts = line_starts(&new_text);
        let span = Range::new(span_start, span_end);
        let map = |off: usize| -> usize {
            if off < span.start {
                off
            } else if off >= span.end {
                off + seg.len() - (span.end - span.start)
            } else {
                let li = line_index(&starts, off);
                let col = off - starts[li];
                let nli = if li >= first && li <= last {
                    (li as isize + delta) as usize
                } else {
                    (li as isize - delta) as usize
                };
                new_starts[nli] + col
            }
        };
        let (new_caret, new_anchor) = (map(caret), map(anchor));
        let ev = self
            .session
            .apply(Edit::Replace {
                range: span,
                text: seg,
            })
            .ok()?;
        self.set_marks(new_caret, new_anchor);
        Some(ev.dirty_blocks)
    }

    /// Shift+Alt+↑/↓（行复制）：选区覆盖的行（无选区则当前行）整体复制一份。
    /// up：副本插在原块**之前**；down：副本插在原块**之后**（允许末行下插，与 MoveLine down 不同）。
    /// 光标跳到新副本块首行第一列；CRLF / 末行换行原样保留；整段一次 `Replace` = 单撤销步。
    pub(super) fn duplicate_lines(&mut self, up: bool) -> Option<Vec<BlockId>> {
        let len = self.session.text_len();
        let text = self.session.text_slice(Range::new(0, len))?;
        let starts = line_starts(&text);
        let count = starts.len();
        let (first, last) = match self.selection() {
            Some(sel) => {
                let a = line_index(&starts, sel.start);
                let mut b = line_index(&starts, sel.end);
                if b > a && sel.end == starts[b] {
                    b -= 1;
                }
                (a, b)
            }
            None => {
                let i = line_index(&starts, self.caret());
                (i, i)
            }
        };
        // 边界：up 时首行上无位置可插；down 时末行下**可以**插（复制不是移动）
        if up && first == 0 {
            return None;
        }
        if !up && count == 0 {
            return None;
        }
        // 行内容与分隔符分离（与 move_lines 同一路径，确保 CRLF 原样保留）
        let mut lines: Vec<&str> = Vec::with_capacity(count);
        let mut seps: Vec<&str> = Vec::with_capacity(count);
        for (i, &s) in starts.iter().enumerate() {
            let e = starts.get(i + 1).copied().unwrap_or(len);
            let mut ce = e;
            if ce > s && text.as_bytes()[ce - 1] == b'\n' {
                ce -= 1;
                if ce > s && text.as_bytes()[ce - 1] == b'\r' {
                    ce -= 1;
                }
            }
            lines.push(&text[s..ce]);
            seps.push(&text[ce..e]);
        }
        // 构造要插入的副本块（= 原段行内容 + 分隔符）；此处**不**处理末尾换行，
        // 因为 original + insert 之间可能需要额外补一个 sep（见下）
        let mut insert_block = String::new();
        for i in first..=last {
            insert_block.push_str(lines[i]);
            insert_block.push_str(seps[i]);
        }
        let span_start = starts[first];
        let span_end = starts.get(last + 1).copied().unwrap_or(len);
        let original_span_len = span_end - span_start;
        // 被复制块最后一行没有换行时，original 与 insert 之间需要补一个 sep——
        // 否则两者会连成一行（"b"+"b"="bb"）。sep 风格跟随文件：有任何 "\r\n" 就用 CRLF。
        let sep_between = if seps[last].is_empty() {
            let is_crlf = seps.contains(&"\r\n");
            if is_crlf {
                "\r\n"
            } else {
                "\n"
            }
        } else {
            ""
        };
        // up：副本在前（insert + sep + original）；down：副本在后（original + sep + insert）
        let replacement = if up {
            format!(
                "{}{}{}",
                insert_block,
                sep_between,
                &text[span_start..span_end]
            )
        } else {
            format!(
                "{}{}{}",
                &text[span_start..span_end],
                sep_between,
                insert_block
            )
        };
        // 替换后净新增字节数（替换长度 - 原 span 长度）
        let net_added = replacement.len() - original_span_len;
        let anchor = self.anchor_offset();
        // 光标映射策略：复制是整段插入，原文本中 off >= span_start（up）或 >= span_end（down）
        // 的位置全部右移 net_added。但 caret 单独处理——VS Code 风格：跳到新副本块首行首列
        // up：新副本在原块之前 → span_start 不变
        // down：新副本在 original + sep_between 之后 → span_end + sep_between.len()
        let anchor_map = |off: usize| -> usize {
            let before = if up { span_start } else { span_end };
            if off < before {
                off
            } else {
                off + net_added
            }
        };
        let new_anchor = anchor_map(anchor);
        let new_caret = if up {
            span_start
        } else {
            span_end + sep_between.len()
        };
        let ev = self
            .session
            .apply(Edit::Replace {
                range: Range::new(span_start, span_end),
                text: replacement,
            })
            .ok()?;
        self.set_marks(new_caret, new_anchor);
        Some(ev.dirty_blocks)
    }

    /// Enter（C4）：行尾且行首是列表/引用标记时续写下一项（编号递增、任务项给未勾选）；
    /// 空列表项则删去整行标记以收束列表；其余情形仍是普通换行。
    /// 行中间回车不做续行（与主流编辑器一致，避免拆词时凭空造出列表）。
    /// 光标/选区是否触及表格块。Enter 在表格内必须保持结构（DEF-T67-E1-001）。
    pub(super) fn touches_table(&self) -> bool {
        let start = self.selection().map_or(self.caret(), |sel| sel.start);
        self.session.blocks().iter().any(|(_, kind, range)| {
            matches!(kind, BlockKind::Table) && range.start <= start && start < range.end
        })
    }

    pub(super) fn newline(&mut self, caret: usize) -> Vec<BlockId> {
        let at_line_end = match self.session.next_grapheme(caret) {
            None => true,
            // `\r\n` 按 UAX#29 是一个字素簇；单独 `\r` 或 `\n` 也属行尾
            Some(next) => matches!(
                self.session.text_slice(Range::new(caret, next)).as_deref(),
                Some("\n" | "\r" | "\r\n")
            ),
        };
        let marker = if at_line_end {
            let line = self.line_bounds(caret);
            self.session
                .text_slice(line)
                .as_deref()
                .and_then(list_marker)
        } else {
            None
        };
        match marker {
            Some(m) if m.empty => {
                let line = self.line_bounds(caret);
                let dirty = self
                    .session
                    .apply(Edit::Delete { range: line })
                    .expect("行区间恒合法")
                    .dirty_blocks;
                self.collapse_to(self.caret());
                dirty
            }
            Some(m) => {
                let dirty = self
                    .session
                    .apply(Edit::Insert {
                        at: caret,
                        text: format!("{}{}", self.line_ending, m.next),
                    })
                    .expect("caret 恒合法")
                    .dirty_blocks;
                self.collapse_to(self.caret()); // 同 InsertText：换行后 anchor 追齐 caret
                dirty
            }
            None => {
                let dirty = self
                    .session
                    .apply(Edit::Insert {
                        at: caret,
                        text: self.line_ending.into(),
                    })
                    .expect("caret 恒合法")
                    .dirty_blocks;
                self.collapse_to(self.caret());
                dirty
            }
        }
    }
    /// 行级缩进计划：行区间 = 选区起点行 ..= 终点行；去掉换行后为空的行不做前缀
    /// 变换（Ctrl+A 后 Tab 不会给文末幻影行留下尾随空格）。全部变动为空时 None。
    fn indent_plan(&self, sel: Range, dedent: bool) -> Option<IndentPlan> {
        let len = self.session.text_len();
        let text = self.session.text_slice(Range::new(0, len))?;
        let starts = line_starts(&text);
        let first = line_index(&starts, sel.start);
        let last = line_index(&starts, sel.end);
        let mut out = String::with_capacity(text.len() + INDENT.len());
        // 行级缩进按上下文选前缀：列表项/段落用 2 空格，引用行加一层 `> `。
        // 2 空格既能让本解析器的列表 depth 加一（depth = 缩进字节/2），
        // 又低于 4 空格的缩进代码块阈值，不会把整段段落变成 IndentedCode。

        let mut lines = Vec::new();
        for i in first..=last {
            let s = starts[i];
            let e = starts.get(i + 1).copied().unwrap_or(len);
            let line = &text[s..e];
            let content = line.strip_suffix('\n').unwrap_or(line);
            // CRLF 行的 `\r` 也是行尾符而非内容：不剥掉它，空行会变成「含 \r 的非空行」
            // 而被缩进，给 CRLF 文档的空行留下尾随空格（LF 文档不会）。
            let content = content.strip_suffix('\r').unwrap_or(content);
            if content.is_empty() {
                out.push_str(line); // 空行不缩进
                continue;
            }
            if dedent {
                let cut = dedent_prefix_len(content);
                out.push_str(&line[cut..]);
                if cut > 0 {
                    lines.push((s, -(cut as isize)));
                }
            } else {
                let prefix = indent_prefix(content);
                out.push_str(prefix);
                out.push_str(line);
                lines.push((s, prefix.len() as isize));
            }
        }
        if lines.is_empty() {
            return None;
        }
        let end = starts.get(last + 1).copied().unwrap_or(len);
        Some(IndentPlan {
            span: Range::new(starts[first], end),
            text: out,
            lines,
        })
    }
}
