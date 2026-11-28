use super::*;

impl Editor {
    /// 应用文档级意图。返回 None = 无意图效果（空撤销栈、文首退格等），视图无需重绘。
    /// 选区存在时：插入/换行/删除替换选区，移动键坍缩到选区端点，纯扩选意图继续扩选。
    /// 成功的内容编辑（插入/删除/换行/撤销/重做）置脏标记；移动与失败操作不置脏。
    pub fn apply(&mut self, intent: Intent) -> Option<Vec<BlockId>> {
        let mutating = matches!(
            intent,
            Intent::InsertText(_)
                | Intent::DeleteBackward
                | Intent::DeleteForward
                | Intent::Newline
                | Intent::Indent
                | Intent::Dedent
                | Intent::ToggleWrap(_)
                | Intent::InsertLink
                | Intent::MoveLineUp
                | Intent::MoveLineDown
                | Intent::DuplicateLineUp
                | Intent::DuplicateLineDown
                | Intent::DeleteWordBackward
                | Intent::DeleteWordForward
                | Intent::Undo
                | Intent::Redo
        );
        let r = self.apply_inner(intent);
        if mutating && r.is_some() {
            self.dirty = true;
        }
        r
    }

    /// 表格结构编辑（Ctrl+Enter 追加行、右键插入/删除行列）：整块替换，
    /// 并把光标落到新源码中的 `caret_in_block` 处。
    /// 所有表格结构编辑必须经此门面（脏标、撤销分组、光标位置同源），
    /// 视图层不得再直接 `session_mut().apply`。
    pub(crate) fn replace_table_block(
        &mut self,
        block: Range,
        new_src: String,
        caret_in_block: usize,
    ) -> Option<Vec<BlockId>> {
        self.session.break_undo_group();
        let ev = self
            .session
            .apply(Edit::Replace {
                range: block,
                text: new_src,
            })
            .ok()?;
        self.dirty = true;
        let _ = self.set_caret(block.start + caret_in_block);
        Some(ev.dirty_blocks)
    }

    /// 切换任务列表复选框（P3-5，点击方框）。`state_range` 为状态字符（` `/`x`）的
    /// 文档字节区间，`checked` 为目标态。光标保持原位（点击方框不移动光标，
    /// 与 GitHub 行为一致）；等长替换故各标记无需位移。成功即置脏标。
    pub(crate) fn toggle_task(
        &mut self,
        state_range: Range,
        checked: bool,
    ) -> Option<Vec<BlockId>> {
        let ev = self
            .session
            .apply(Edit::Replace {
                range: state_range,
                text: if checked { "x" } else { " " }.into(),
            })
            .ok()?;
        self.dirty = true;
        Some(ev.dirty_blocks)
    }

    /// 版本历史恢复（B8a）：整篇替换为快照文本，单个撤销事务（Ctrl+Z 可回退）。
    /// 光标落到文首；成功即置脏标——恢复是写入编辑器缓冲区，不直接覆盖磁盘。
    pub(crate) fn replace_all_text(&mut self, text: &str) -> Option<Vec<BlockId>> {
        let len = self.session.text_len();
        self.session.break_undo_group();
        let ev = self
            .session
            .apply(Edit::Replace {
                range: Range::new(0, len),
                text: text.into(),
            })
            .ok()?;
        self.dirty = true;
        self.set_caret(0);
        Some(ev.dirty_blocks)
    }

    /// 查找替换·单次：替换某个命中区间（一步事务），光标落在替换文本之后。
    pub(crate) fn replace_range(&mut self, range: Range, text: &str) -> Option<Vec<BlockId>> {
        let ev = self
            .session
            .apply(Edit::Replace {
                range,
                text: text.into(),
            })
            .ok()?;
        self.dirty = true;
        self.set_caret(range.start + text.len());
        Some(ev.dirty_blocks)
    }

    /// 查找替换·全部：`ranges` 按起点升序且互不重叠，首尾之间整段一次 `Replace`，
    /// 保证全部替换是单个撤销事务。返回 (脏块, 替换次数)；无命中 None。
    pub(crate) fn replace_all(
        &mut self,
        ranges: &[Range],
        text: &str,
    ) -> Option<(Vec<BlockId>, usize)> {
        let (first, last) = (ranges.first()?, ranges.last()?);
        let len = self.session.text_len();
        let hay = self.session.text_slice(Range::new(0, len))?;
        let mut out = String::with_capacity(len + ranges.len() * text.len());
        let mut at = first.start;
        for r in ranges {
            out.push_str(&hay[at..r.start]);
            out.push_str(text);
            at = r.end;
        }
        debug_assert_eq!(at, last.end, "命中区间升序且互不重叠");
        let ev = self
            .session
            .apply(Edit::Replace {
                range: Range::new(first.start, last.end),
                text: out,
            })
            .ok()?;
        self.dirty = true;
        self.set_caret(first.start);
        Some((ev.dirty_blocks, ranges.len()))
    }

    /// 查找替换·全部（逐命中文本）：正则模式捕获组展开后每处替换文本可能不同。
    /// `edits` 按起点升序且互不重叠；首尾之间整段一次 `Replace`，仍为单个撤销事务。
    /// 返回 (脏块, 替换次数)；无命中 None。
    pub(crate) fn replace_all_with(
        &mut self,
        edits: &[(Range, String)],
    ) -> Option<(Vec<BlockId>, usize)> {
        let ((first, _), (last, _)) = (edits.first()?, edits.last()?);
        let len = self.session.text_len();
        let hay = self.session.text_slice(Range::new(0, len))?;
        let mut out = String::with_capacity(len);
        let mut at = first.start;
        for (r, text) in edits {
            out.push_str(&hay[at..r.start]);
            out.push_str(text);
            at = r.end;
        }
        debug_assert_eq!(at, last.end, "命中区间升序且互不重叠");
        let ev = self
            .session
            .apply(Edit::Replace {
                range: Range::new(first.start, last.end),
                text: out,
            })
            .ok()?;
        self.dirty = true;
        self.set_caret(first.start);
        Some((ev.dirty_blocks, edits.len()))
    }
    fn apply_inner(&mut self, intent: Intent) -> Option<Vec<BlockId>> {
        if self.preedit.is_some() {
            return None; // 组合期按键归 IME（Windows 下 IME 消费组合键，此乃兜底）
        }
        // 表格单元格内 Enter：GFM 单元格不支持软换行，裸插 \n 会把一行拆成
        // 缺首尾竖线的畸形行（DEF-T67-E1-001）。此时保持源码不变即安全行为；
        // 需要加行请用表格右键菜单的“下方插入行”。
        if matches!(intent, Intent::Newline) && self.touches_table() {
            return None;
        }
        // 非编辑的光标移动/选区变化即断开撤销分组（VS Code 语义）。此处是 Intent 分派的
        // 唯一入口，故单点接线；编辑意图不在此列，否则连续输入会被拆成单字符撤销。
        if matches!(
            intent,
            Intent::MoveLeft
                | Intent::MoveRight
                | Intent::WordLeft
                | Intent::WordRight
                | Intent::MoveDocStart
                | Intent::MoveDocEnd
                | Intent::SelectLeft
                | Intent::SelectRight
                | Intent::SelectWordLeft
                | Intent::SelectWordRight
                | Intent::SelectDocStart
                | Intent::SelectDocEnd
                | Intent::SelectAll
        ) {
            self.session.break_undo_group();
        }
        // 行内格式意图自带选区语义，先于此处分流（下方两个 match 的同名臂仅为穷尽性）
        match intent {
            Intent::ToggleWrap(marker) => return self.apply_wrap(marker),
            Intent::InsertLink => return self.apply_link(),
            _ => {}
        }
        let c = self.caret();
        if let Some(sel) = self.selection() {
            match intent {
                Intent::InsertText(text) => {
                    // 选区包裹：输入单字符开括号时，用 open + 选区文本 + close 包裹选中内容。
                    if text.chars().count() == 1 {
                        let ch = text.chars().next().unwrap();
                        if let Some(close) = Self::matching_close(ch) {
                            let selected_text = self.session.text_slice(sel).expect("选区恒合法");
                            let wrap = format!("{ch}{selected_text}{close}");
                            let ev = self
                                .session
                                .apply(Edit::Replace {
                                    range: sel,
                                    text: wrap,
                                })
                                .expect("选区恒合法");
                            let new_caret = sel.start + 1 + selected_text.len() + 1;
                            return Some(self.collapse_and_return(ev.dirty_blocks, new_caret));
                        }
                    }
                    let at = sel.start + text.len();
                    let ev = self
                        .session
                        .apply(Edit::Replace { range: sel, text })
                        .expect("选区来自 mark 恒合法");
                    return Some(self.collapse_and_return(ev.dirty_blocks, at));
                }
                Intent::Newline => {
                    let text = self.line_ending;
                    let ev = self
                        .session
                        .apply(Edit::Replace {
                            range: sel,
                            text: text.into(),
                        })
                        .expect("选区恒合法");
                    return Some(self.collapse_and_return(ev.dirty_blocks, sel.start + text.len()));
                }
                Intent::DeleteBackward
                | Intent::DeleteForward
                | Intent::DeleteWordBackward
                | Intent::DeleteWordForward => {
                    let ev = self
                        .session
                        .apply(Edit::Delete { range: sel })
                        .expect("选区恒合法");
                    return Some(self.collapse_and_return(ev.dirty_blocks, sel.start));
                }
                Intent::MoveLeft | Intent::WordLeft => return Some(self.collapse_to(sel.start)),
                Intent::MoveRight | Intent::WordRight => return Some(self.collapse_to(sel.end)),
                Intent::MoveDocStart => return Some(self.collapse_to(0)),
                Intent::MoveDocEnd => {
                    let end = self.session.text_len();
                    return Some(self.collapse_to(end));
                }
                Intent::Undo | Intent::Redo => {}
                // Select* 意图继续扩选（不走「编辑意图」优先通道）
                Intent::SelectLeft
                | Intent::SelectRight
                | Intent::SelectWordLeft
                | Intent::SelectWordRight
                | Intent::SelectDocStart
                | Intent::SelectDocEnd
                | Intent::SelectAll => {}
                // 缩进选中行：选区保留（落点随行首前缀平移），在主 match 中统一处理
                Intent::Indent | Intent::Dedent => {}
                // 行移动 / 行复制：整块重排或插入后按端点逐行映射，选区保留
                Intent::MoveLineUp
                | Intent::MoveLineDown
                | Intent::DuplicateLineUp
                | Intent::DuplicateLineDown => {}
                // 已于入口分流（穷尽性占位）
                Intent::ToggleWrap(_) | Intent::InsertLink => {}
            }
        }
        match intent {
            Intent::InsertText(text) => {
                // 单字符拦截：括号/引号自动配对、右括号跳过、双开跳过。
                if text.chars().count() == 1 {
                    let ch = text.chars().next().unwrap();

                    // 自动配对：开括号 → 插入 open+close，光标落在中间
                    if let Some(close) = Self::matching_close(ch) {
                        // 转义保护：前一个字节是 `\` 则跳过配对
                        let escaped = if c == 0 {
                            false
                        } else {
                            self.byte_at(c - 1) == Some(b'\\')
                        };
                        if !escaped {
                            // 双开跳过：光标后紧邻同字符（比如已在 `(|)` 之间再打 `(`）
                            let next_byte = self.byte_at(c);
                            if next_byte != Some(ch as u8) {
                                let insert = format!("{ch}{close}");
                                let dirty = self
                                    .session
                                    .apply(Edit::Insert {
                                        at: c,
                                        text: insert,
                                    })
                                    .expect("caret 恒合法")
                                    .dirty_blocks;
                                let new_caret = c + ch.len_utf8();
                                self.collapse_to(new_caret);
                                return Some(dirty);
                            }
                        }
                    }

                    // 右括号跳过：光标后已存在该右括号 → 纯光标移动，不插入
                    if Self::is_close_bracket(ch) && self.byte_at(c) == Some(ch as u8) {
                        let new_caret = c + ch.len_utf8();
                        self.collapse_to(new_caret);
                        return Some(Vec::new());
                    }
                }

                let dirty = self
                    .session
                    .apply(Edit::Insert { at: c, text })
                    .expect("caret 恒合法")
                    .dirty_blocks;
                // anchor 是 Bias::Left：纯插入时留在原处会与右移的 caret 构成伪选区
                // （下一字符将替换刚输入内容）。插入后 anchor 必须追齐 caret。
                self.collapse_to(self.caret());
                Some(dirty)
            }
            Intent::DeleteBackward => {
                let prev = self.session.prev_grapheme(c)?;
                // 反向删自动配对：光标前是开括号且光标后是匹配闭括号 → 两者一起删。
                if let (Some(prev_ch), Some(next_ch)) = (self.char_at(prev), self.char_at(c)) {
                    if Self::is_open_bracket(prev_ch)
                        && Self::matching_close(prev_ch) == Some(next_ch)
                    {
                        let end = c + next_ch.len_utf8();
                        return self
                            .session
                            .apply(Edit::Delete {
                                range: Range::new(prev, end),
                            })
                            .ok()
                            .map(|e| self.collapse_and_return(e.dirty_blocks, prev));
                    }
                }
                // CRLF 视为一个换行单位：删到行尾 `\n` 时连同前面的 `\r` 一起删，
                // 否则会留下孤立 `\r`（破坏源码真值与后续行级判定）
                let mut start = prev;
                if prev > 0
                    && self.byte_at(prev) == Some(b'\n')
                    && self.byte_at(prev - 1) == Some(b'\r')
                {
                    start -= 1;
                }
                self.session
                    .apply(Edit::Delete {
                        range: Range::new(start, c),
                    })
                    .ok()
                    .map(|e| e.dirty_blocks)
            }
            Intent::DeleteForward => {
                let next = self.session.next_grapheme(c)?;
                // 同理：正向删到 `\r` 时把紧随的 `\n` 一并删掉
                let mut end = next;
                if self.byte_at(c) == Some(b'\r') && self.byte_at(next) == Some(b'\n') {
                    end += 1;
                }
                self.session
                    .apply(Edit::Delete {
                        range: Range::new(c, end),
                    })
                    .ok()
                    .map(|e| e.dirty_blocks)
            }
            Intent::Newline => Some(self.newline(c)),
            Intent::MoveLeft => self.session.prev_grapheme(c).map(|p| self.collapse_to(p)),
            Intent::MoveRight => self.session.next_grapheme(c).map(|p| self.collapse_to(p)),
            Intent::WordLeft => self.word_move(c, false, false),
            Intent::WordRight => self.word_move(c, true, false),
            Intent::SelectWordLeft => self.word_move(c, false, true),
            Intent::SelectWordRight => self.word_move(c, true, true),
            Intent::MoveDocStart => Some(self.collapse_to(0)),
            Intent::MoveDocEnd => Some(self.collapse_to(self.session.text_len())),
            Intent::SelectLeft => self.session.prev_grapheme(c).map(|p| self.extend_to(p)),
            Intent::SelectRight => self.session.next_grapheme(c).map(|p| self.extend_to(p)),
            Intent::SelectDocStart => (c > 0).then(|| self.extend_to(0)),
            Intent::SelectDocEnd => {
                let end = self.session.text_len();
                (c < end).then(|| self.extend_to(end))
            }
            Intent::SelectAll => {
                let end = self.session.text_len();
                if end == 0 {
                    return None; // 空文档无可选内容
                }
                // 先坍缩到文首（anchor=Bias::Left 落 0），再扩到文末（caret=Bias::Right 落 end）
                self.set_caret(0);
                Some(self.extend_to(end))
            }
            Intent::Indent => self.apply_indent(true),
            Intent::Dedent => self.apply_indent(false),
            Intent::MoveLineUp => self.move_lines(true),
            Intent::MoveLineDown => self.move_lines(false),
            Intent::DuplicateLineUp => self.duplicate_lines(true),
            Intent::DuplicateLineDown => self.duplicate_lines(false),
            Intent::DeleteWordBackward => {
                let text = self.full_text()?;
                let line = self.line_bounds(c);
                let start = word_left(&text, c).max(line.start);
                if start >= c {
                    return None;
                }
                self.session
                    .apply(Edit::Delete {
                        range: Range::new(start, c),
                    })
                    .ok()
                    .map(|e| e.dirty_blocks)
            }
            Intent::DeleteWordForward => {
                let text = self.full_text()?;
                let line = self.line_bounds(c);
                let end = word_right(&text, c).min(line.end);
                if end <= c {
                    return None;
                }
                self.session
                    .apply(Edit::Delete {
                        range: Range::new(c, end),
                    })
                    .ok()
                    .map(|e| e.dirty_blocks)
            }
            Intent::Undo => {
                let r = self.session.undo().map(|e| e.dirty_blocks);
                if r.is_some() {
                    self.collapse_to(self.caret());
                }
                r
            }
            Intent::Redo => {
                let r = self.session.redo().map(|e| e.dirty_blocks);
                if r.is_some() {
                    self.collapse_to(self.caret());
                }
                r
            }
            // 已于入口分流（穷尽性占位）
            Intent::ToggleWrap(_) | Intent::InsertLink => unreachable!("入口已分流"),
        }
    }

    /// 行内格式切换（3c-1）：有选区包裹/解包裹 marker；空选区插标记对、光标居中，
    /// 光标已在某个强调结构内时删该结构的标记。整段一次 Replace——单撤销步。
    /// 判定全部交给 veil-core 的强调解析器（`emphasis_spans`）：`***` 嵌套、
    /// 代码段/行内其他 `*`、选区切进标记串等歧义都不再由字符奇偶猜。
    fn apply_wrap(&mut self, marker: &str) -> Option<Vec<BlockId>> {
        let m = marker.len();
        let ch = marker.as_bytes()[0];
        let kind = if m == 1 {
            InlineKind::Emph
        } else {
            InlineKind::Strong
        };
        if let Some(sel) = self.selection() {
            let doc = self.full_text()?;
            // 选区边界压在 marker 串内部时先外扩到整串，避免把 `**` 切出半个 `*`。
            let (s, e) = Self::expand_over_runs(&doc, sel.start, sel.end, ch);
            let text = doc.get(s..e)?;
            let span = if text.contains('\n') {
                None
            } else {
                Self::span_at_selection(&doc, s, e, kind, ch)
            };
            if let Some((rs, cs, ce, re)) = span {
                // 选区恰为某强调结构：摘掉标记、保留内容
                let ev = self
                    .session
                    .apply(Edit::Replace {
                        range: Range::new(rs, re),
                        text: doc[cs..ce].to_string(),
                    })
                    .ok()?;
                return Some(self.collapse_and_return(ev.dirty_blocks, rs + (ce - cs)));
            }
            // 多行选区 / 无结构命中：沿用「首尾整串 marker」判定
            let enclosed =
                text.len() >= 2 * m && text.starts_with(marker) && text.ends_with(marker);
            let double_wrapped = enclosed && m == 1 && {
                let inner = &text[m..text.len() - m];
                inner.starts_with(marker) && inner.ends_with(marker)
            };
            let wrapped = enclosed && text.len() > 2 * m && !double_wrapped;
            let (new, at) = if wrapped {
                let inner = &text[m..text.len() - m];
                (inner.to_string(), s + inner.len())
            } else {
                (format!("{marker}{text}{marker}"), e + 2 * m)
            };
            let ev = self
                .session
                .apply(Edit::Replace {
                    range: Range::new(s, e),
                    text: new,
                })
                .ok()?;
            return Some(self.collapse_and_return(ev.dirty_blocks, at));
        }
        let c = self.caret();
        let text = self.full_text().unwrap_or_default();
        // 只解析 caret 所在行：跨行/跨块配对会把别处的另一个标记当成这一对
        // （真机曾出现「删掉大段正文」）。
        let line_start = text[..c].rfind('\n').map_or(0, |i| i + 1);
        let line_end = text[c..].find('\n').map_or(text.len(), |i| c + i);
        let line = &text[line_start..line_end];
        let local = c - line_start;
        // emphasis_spans 已按内容长度升序（最内层优先），首个命中即最内层结构。
        // 光标取「开标记起点..闭标记末尾」：既覆盖内容区，也覆盖光标恰在
        // `**`/`*` 内部或紧邻标记的情形；否则会再叠一对标记（DEF-T67-E1-002）。
        let hit = emphasis_spans(line).into_iter().find(|sp| {
            sp.kind == kind
                && line[sp.open.start..sp.open.end].bytes().all(|b| b == ch)
                && local >= sp.open.start
                && local <= sp.close.end
        });
        if let Some(sp) = hit {
            let ev = self
                .session
                .apply(Edit::Replace {
                    range: Range::new(line_start + sp.open.start, line_start + sp.close.end),
                    text: line[sp.content.start..sp.content.end].to_string(),
                })
                .ok()?;
            return Some(self.collapse_and_return(
                ev.dirty_blocks,
                line_start + sp.open.start + sp.content.len(),
            ));
        }
        // 兜底：caret 恰在空标记对正中（连按两次取消），且两侧 marker 串各到
        // run 边界——绝不从更长/残缺的串里抠出两个字符。
        let b = text.as_bytes();
        if m <= c && c + m <= b.len() {
            let left_ok = b[c - m..c].iter().all(|&x| x == ch) && (c == m || b[c - m - 1] != ch);
            let right_ok =
                b[c..c + m].iter().all(|&x| x == ch) && (c + m == b.len() || b[c + m] != ch);
            if left_ok && right_ok {
                let ev = self
                    .session
                    .apply(Edit::Replace {
                        range: Range::new(c - m, c + m),
                        text: String::new(),
                    })
                    .ok()?;
                return Some(self.collapse_and_return(ev.dirty_blocks, c - m));
            }
        }
        // 兜底：插新的标记对（空选区场景，光标居中）
        let ev = self
            .session
            .apply(Edit::Insert {
                at: c,
                text: format!("{marker}{marker}"),
            })
            .expect("caret 恒合法");
        Some(self.collapse_and_return(ev.dirty_blocks, c + m))
    }

    /// 插入链接（3c-1）：选区作链接文本、光标入 `()`；空选区插 `[]()`、光标入 `[]`。
    /// v1 新增：无选区时 toggle 检测——caret 已在 `[text](url)` 内部则解包裹成 `text`。
    fn apply_link(&mut self) -> Option<Vec<BlockId>> {
        // toggle 检测只在无选区时生效（有选区直接走原有包裹逻辑，避免 URL 丢失边界）
        if self.selection().is_none() {
            let c = self.caret();
            let text = self.full_text().unwrap_or_default();
            if let Some((link_start, link_end)) = Self::find_link_pair(&text, c) {
                // 解包裹：[text](url) → text，提取 `[..]` 内部文本
                let close_bracket = text[link_start..].find(']').map(|i| link_start + i)?;
                let inner = text[link_start + 1..close_bracket].to_string();
                let ev = self
                    .session
                    .apply(Edit::Replace {
                        range: Range::new(link_start, link_end),
                        text: inner,
                    })
                    .ok()?;
                return Some(self.collapse_and_return(ev.dirty_blocks, link_start));
            }
        }
        if let Some(sel) = self.selection() {
            let text = self.session.text_slice(sel)?;
            let at = sel.start + text.len() + 3; // `[` + 文本 + `](` 之后，光标落在 `()` 内
            let ev = self
                .session
                .apply(Edit::Replace {
                    range: sel,
                    text: format!("[{text}]()"),
                })
                .expect("选区恒合法");
            return Some(self.collapse_and_return(ev.dirty_blocks, at));
        }
        let c = self.caret();
        let ev = self
            .session
            .apply(Edit::Insert {
                at: c,
                text: "[]()".into(),
            })
            .expect("caret 恒合法");
        Some(self.collapse_and_return(ev.dirty_blocks, c + 1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ed(text: &str, caret: usize) -> Editor {
        let mut e = Editor::new(text);
        assert!(e.set_caret(caret));
        e
    }

    // ---- 行内格式（3c-1）：ToggleWrap 包裹切换 + InsertLink ----

    /// 造带选区的编辑器：anchor 定锚、caret 扩选到 caret。
    fn sel_ed(text: &str, anchor: usize, caret: usize) -> Editor {
        let mut e = Editor::new(text);
        assert!(e.set_caret(anchor));
        assert!(e.set_caret_extend(caret));
        e
    }

    #[test]
    fn bold_wraps_selection_single_undo_step() {
        let mut e = sel_ed("hello world", 0, 5);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "**hello** world");
        assert_eq!(e.caret(), 9, "光标停在包裹文本之后");
        assert!(e.selection().is_none());
        assert!(e.is_dirty());
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), "hello world", "包裹是单撤销步");
    }

    #[test]
    fn bold_unwraps_already_wrapped_selection() {
        let mut e = sel_ed("**hello** rest", 0, 9);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "hello rest");
        assert_eq!(e.caret(), 5);
    }

    #[test]
    fn italic_on_bold_stacks_instead_of_unwrapping() {
        // 选区恰为 `**b**`：单星 marker 不得误拆双星包裹，再包一层成加粗斜体
        let mut e = sel_ed("**b**", 0, 5);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "***b***");
    }

    #[test]
    fn italic_on_cjk_selection_does_not_panic() {
        // 回归：旧实现用 text[1..] / text[..len-1] 判双包裹，选区首尾是 CJK 时
        // 字节下标不在字符边界 → panic。Ctrl+I 选中中文即崩溃。
        let src = "混合元素";
        let mut e = sel_ed(src, 0, src.len());
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), format!("*{src}*"));
        assert_eq!(e.caret(), src.len() + 2);
    }

    #[test]
    fn italic_on_cjk_bold_stacks_instead_of_unwrapping() {
        let src = "**加粗**";
        let mut e = sel_ed(src, 0, src.len());
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), format!("*{src}*"));
    }

    #[test]
    fn empty_selection_inserts_pair_second_press_removes() {
        let mut e = ed("ab", 1);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "a****b");
        assert_eq!(e.caret(), 3, "光标居中于标记对");
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(
            e.session().serialize(),
            "ab",
            "光标在标记对中再按一次删除标记对"
        );
        assert_eq!(e.caret(), 1);
    }

    /// I3 验证：表格单元格即普通源码字节区间（cell 特判仅影响渲染与 Tab 导航），
    /// ToggleWrap 在 cell 内必须在源码层面生效且为单撤销步；「疑似无效」是渲染层
    /// 不解析行内样式造成的视觉错觉，而非编辑路径失败。
    #[test]
    fn toggle_wrap_inside_table_cell_edits_source() {
        let src = "| a | b |\n|---|---|\n| c | d |";
        let c = src.find("| c |").unwrap() + 2; // 数据行 cell 文本 'c' 的字节起点

        // 选中 cell 文本：包裹为 *c*，undo 一次还原
        let mut e = sel_ed(src, c, c + 1);
        assert!(
            e.apply(Intent::ToggleWrap("*")).is_some(),
            "cell 内 ToggleWrap 须在源码层面生效"
        );
        assert_eq!(e.session().serialize(), "| a | b |\n|---|---|\n| *c* | d |");
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), src, "cell 内包裹是单撤销步");

        // 空选区 caret 落在 cell 内（'c' 之后）：插入标记对、光标居中
        let mut e = ed(src, c + 1);
        assert!(e.apply(Intent::ToggleWrap("*")).is_some());
        assert_eq!(e.session().serialize(), "| a | b |\n|---|---|\n| c** | d |");
        assert_eq!(e.caret(), c + 2, "光标居中于标记对");
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), src);
    }

    #[test]
    fn link_wraps_selection_caret_in_parens() {
        let mut e = sel_ed("see here", 4, 8);
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "see [here]()");
        assert_eq!(e.caret(), 11, "光标入 `()` 便于直接输 URL");
        assert!(e.is_dirty());
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), "see here", "插链接是单撤销步");
    }

    #[test]
    fn link_empty_selection_inserts_skeleton_caret_in_brackets() {
        let mut e = ed("ab", 1);
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "a[]()b");
        assert_eq!(e.caret(), 2, "光标入 `[]` 便于直接输链接文本");
    }

    // ---- toggle 扩展扫描回归（真机 D9/D11/Ctrl+K 缺陷修复）----

    /// D9 直接复现：选中 → Ctrl+B 一次包裹（光标坍缩到末尾）→ Ctrl+B 二次应解包裹还原
    #[test]
    fn bold_wrap_then_toggle_unwraps_without_reselection() {
        let mut e = sel_ed("hello world", 0, 5);
        // 第一次 Ctrl+B：包裹成功，光标移到末尾（caret=9），选区坍缩
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "**hello** world");
        assert_eq!(e.caret(), 9);
        assert!(e.selection().is_none());
        // 第二次 Ctrl+B：应解包裹还原（光标虽在 marker 末尾，扩展扫描仍能匹配）
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "hello world");
        // caret 落在解包裹文本末尾 "hello" 末尾 = 5
        assert_eq!(e.caret(), 5);
    }

    /// D11：同 D9 但 marker=`*`（斜体）
    #[test]
    fn italic_wrap_then_toggle_unwraps_without_reselection() {
        let mut e = sel_ed("hello world", 0, 5);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "*hello* world");
        assert_eq!(e.caret(), 7);
        assert!(e.selection().is_none());
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "hello world");
        assert_eq!(e.caret(), 5);
    }

    /// 原有空选区二次 toggle 回归保护：caret 恰在 `****` 正中
    #[test]
    fn empty_bold_pair_toggle_still_works_after_wrap_then_wrap() {
        let mut e = ed("ab", 1);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "a****b");
        assert_eq!(e.caret(), 3);
        // 二次 toggle：扩展扫描找到 marker 对 → 解包裹
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "ab");
        // 解包裹后 caret 落在原内容区间末尾——空内容区间 inner_start=2, inner_end=2
        // collapse_and_return 用 inner_end=2
        assert_eq!(e.caret(), 1);
    }

    /// Ctrl+K toggle：caret 在 `[text](url)` 的 `text` 内部 → 解包裹成 `text`
    #[test]
    fn link_toggle_removes_when_caret_inside_brackets() {
        let src = "see [here](http://x) now";
        // 验证 src 结构："see [here](http://x) now"
        // "see " (0..4), "[here]" (4..9), "(http://x)" (9..20), " now" (20..24)
        let here_start = src.find("here").unwrap(); // = 5
        let mut e = ed(src, here_start + 1); // caret 在 "here" 中间
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "see here now");
        // collapse_and_return 用 link_start = 4（原 `[` 位置），解包裹后 "see " 是 4 字节，caret=4 即 "h" 位置
        assert_eq!(e.caret(), 4);
    }

    /// Ctrl+K toggle：caret 在 `(url)` 括号内 → 同样能解包裹
    #[test]
    fn link_toggle_removes_when_caret_inside_url_parens() {
        let src = "see [here](http://x) now";
        let close_paren = src.find(')').unwrap(); // = 19
        let mut e = ed(src, close_paren - 1); // caret 在 URL 最后一个字符 'x' 位置（18）
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "see here now");
        assert_eq!(e.caret(), 4);
    }

    /// Ctrl+K toggle：caret 在 link 外部 → 应插新 `[]()`（原有行为，不是 toggle）
    #[test]
    fn link_no_toggle_when_caret_outside_link() {
        let src = "see [here](x) more";
        // caret 在 "see " 之后、link 之前（位置 4）
        let mut e = ed(src, 4);
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "see []()[here](x) more");
        assert_eq!(e.caret(), 5);
    }

    /// 复现：文档里存在多个 `**` 时，选中包裹后二次 Ctrl+B 不得跨块误配对
    #[test]
    fn wrap_then_toggle_does_not_pair_across_other_markers() {
        let src = "# 混合元素测试\n\n第二行有**粗体**\n";
        // 选中 "混合"：'#'+' '=2 字节，混=2..5，合=5..8
        let mut e = sel_ed(src, 2, 8);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        let after_first = e.session().serialize();
        assert_eq!(after_first, "# **混合**元素测试\n\n第二行有**粗体**\n");
        // 二次 Ctrl+B：只能解掉刚插入的这一对，绝不能碰后面的 `**粗体**`
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), src);
    }

    /// 回归：孤立 marker 后接 CJK 时扫描不得触发 "not a char boundary" panic
    #[test]
    fn wrap_toggle_scan_across_cjk_does_not_panic() {
        // 只有一个 `**`，右侧全是 CJK，扫描需跨过多字节字符
        let src = "**混合元素测试：未闭合的标记";
        let mut e = ed(src, 2);
        // 不得 panic；找不到配对的 pair → 退化为插新标记对
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "******混合元素测试：未闭合的标记");
    }

    #[test]
    fn replace_table_block_sets_dirty_and_moves_caret_into_new_row() {
        let src = "| a | b |\n|---|---|\n| c | d |\n";
        let new_src = "| a | b |\n|---|---|\n| c | d |\n|  |  |\n";
        let body = new_src.trim_end_matches(['\n', '\r']);
        let row_start = body.rfind('\n').map(|i| i + 1).unwrap_or(0);
        let caret_in_block = body[row_start..]
            .find('|')
            .map(|i| row_start + i + 2)
            .unwrap_or(row_start);

        let mut e = ed(src, 0);
        let dirty = e
            .replace_table_block(
                Range::new(0, src.len()),
                new_src.to_string(),
                caret_in_block,
            )
            .expect("表格追加行应成功");

        assert!(!dirty.is_empty(), "追加行必须返回脏块");
        assert!(
            e.is_dirty(),
            "表格结构编辑必须置脏标（自动保存/崩溃恢复依赖）"
        );
        assert_eq!(e.session().serialize(), new_src);
        assert_eq!(e.caret(), caret_in_block, "光标落在新行首单元格");
        assert!(
            new_src[caret_in_block..].starts_with(" |"),
            "光标位置应位于空单元格内容处"
        );

        e.apply(Intent::Undo).expect("追加行可撤销");
        assert_eq!(e.session().serialize(), src, "追加行是单撤销步");
    }

    /// Ctrl+K toggle：空 URL 的 link `[text]()` 也能解包裹
    #[test]
    fn link_toggle_with_empty_url() {
        let src = "hello [world]() end";
        // "hello " (0..6), "[world]" (6..13), "()" (13..15), " end" (15..19)
        let world_mid = src.find("world").unwrap() + 2; // = 6+2 = 8，在 "world" 中间
        let mut e = ed(src, world_mid);
        e.apply(Intent::InsertLink).unwrap();
        assert_eq!(e.session().serialize(), "hello world end");
        // link_start = 6，解包裹后 "hello " 是 6 字节，caret=6 即 "w" 位置
        assert_eq!(e.caret(), 6);
    }

    // ---- 选区切进标记串 / `***` 嵌套的结构感知回归 ----

    /// 真机缺陷复现：粗体里只选部分文字加斜，返回的正文里不得残留孤立星号。
    /// 选区完全落在内容段内，包裹只作用于选区字节。
    #[test]
    fn partial_italic_inside_bold_keeps_surrounding_bold_intact() {
        // `**English**`：E=2 n=3 g=4 l=5 i=6 s=7 h=8，选 "gli" = [4,7)
        let src = "**English**";
        let mut e = sel_ed(src, 4, 7);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "**En*gli*sh**");
        assert_eq!(e.caret(), 9);
        // 再按一次只摘掉刚插入的斜体，粗体原样
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), src);
        assert_eq!(e.caret(), 7);
    }

    /// 真机缺陷根因：选区边界压在 `**` 内部（选了 `*English*`）时，旧判定把它
    /// 当成完整的 `*…*` 解包裹，两侧各吃掉一个星号，残留的孤立 `*` 与同行其他
    /// 标记错配。现在先外扩到 run 边界，按「加粗上叠斜体」处理。
    #[test]
    fn selection_cutting_into_bold_run_stacks_instead_of_eating_stars() {
        let src = "**English**";
        let mut e = sel_ed(src, 1, 10); // 只选中 `*English*`
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "***English***");
        assert_eq!(e.caret(), 13);
    }

    /// `***b***` 全选后 Ctrl+B：摘内层 `**` 得到 `*b*`（而不是再包一层）
    #[test]
    fn bold_toggle_on_triple_stars_removes_inner_pair() {
        let src = "***b***";
        let mut e = sel_ed(src, 0, src.len());
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "*b*");
        assert_eq!(e.caret(), 2);
    }

    /// `***b***` 全选后 Ctrl+I：摘外层 `*` 得到 `**b**`
    #[test]
    fn italic_toggle_on_triple_stars_removes_outer_pair() {
        let src = "***b***";
        let mut e = sel_ed(src, 0, src.len());
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "**b**");
        assert_eq!(e.caret(), 5);
    }

    /// 空光标路径同样按结构裁决：`***b***` 内按 Ctrl+B → `*b*`，再按 Ctrl+I → `b`
    #[test]
    fn caret_toggle_inside_triple_stars_uses_structure() {
        let mut e = ed("***b***", 3);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "*b*");
        assert_eq!(e.caret(), 2);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "b");
        assert_eq!(e.caret(), 1);
    }

    /// DEF-T67-E1-002：光标落在强调起始 `**`/`*` 内部或紧邻标记时，
    /// 再按 Ctrl+B/I 必须解除已有结构，而不是再叠一对标记。
    #[test]
    fn toggle_inside_opening_marker_unwraps_instead_of_stacking() {
        // 光标位于 `**` 两个星号之间。
        let mut e = ed("**BOLD**", 1);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "BOLD");
        assert_eq!(e.caret(), 4, "摘除后光标落在内容末尾");

        // 光标紧邻开标记之前（local == open.start）。
        let mut e = ed("**BOLD**", 0);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "BOLD");

        // 强调单星号同理。
        let mut e = ed("*it*", 1);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "it");

        // 结构外的普通文本仍正常包裹，不得被误判为命中。
        let mut e = ed("plain", 5);
        e.apply(Intent::ToggleWrap("**")).unwrap();
        assert_eq!(e.session().serialize(), "plain****");
    }

    /// 两个斜体相邻时，选中中间空白不得被误判成「已包裹」而拆掉两侧标记
    #[test]
    fn space_between_two_italics_is_not_unwrapped() {
        let src = "*a* *b*";
        // "*a*" (0..3), " " (3..4), "*b*" (4..7)
        let mut e = sel_ed(src, 3, 4);
        e.apply(Intent::ToggleWrap("*")).unwrap();
        assert_eq!(e.session().serialize(), "*a** **b*");
        // 两侧斜体未被摘除
        assert!(e.session().serialize().starts_with("*a*"));
        assert!(e.session().serialize().ends_with("*b*"));
    }

    // ---- Task 1：行移动（Alt+↑/↓）与按词删除（Ctrl+Backspace/Delete）----

    #[test]
    fn move_line_up_swaps_with_previous_and_caret_follows() {
        let mut e = ed("a\nb\nc", 2); // 光标在 "b" 行首
        e.apply(Intent::MoveLineUp).unwrap();
        assert_eq!(e.session().serialize(), "b\na\nc");
        assert_eq!(e.caret(), 0, "光标随 b 行移到文首");
        e.apply(Intent::MoveLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nc");
        assert_eq!(e.caret(), 2, "反向移动光标回到原位置");
    }

    #[test]
    fn move_line_down_swaps_with_next() {
        let mut e = ed("a\nb\nc", 0);
        e.apply(Intent::MoveLineDown).unwrap();
        assert_eq!(e.session().serialize(), "b\na\nc");
        assert_eq!(e.caret(), 2);
    }

    #[test]
    fn move_line_at_boundaries_is_noop() {
        let mut e = ed("a\nb", 0);
        assert_eq!(e.apply(Intent::MoveLineUp), None, "首行上移无效果");
        let mut e = ed("a\nb", 3);
        assert_eq!(e.apply(Intent::MoveLineDown), None, "末行下移无效果");
    }

    #[test]
    fn move_line_is_single_undo_step() {
        let src = "a\nb\nc";
        let mut e = ed(src, 2);
        assert!(e.apply(Intent::MoveLineUp).is_some());
        assert_eq!(e.session().serialize(), "b\na\nc");
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), src, "一次行移动是单撤销步");
    }

    #[test]
    fn move_selected_lines_up_moves_whole_block() {
        let src = "a\nb\nc\nd";
        let mut e = sel_ed(src, 2, 5); // 选中 "b\nc"
        e.apply(Intent::MoveLineUp).unwrap();
        assert_eq!(e.session().serialize(), "b\nc\na\nd");
        assert_eq!(e.selection(), Some(Range::new(0, 3)), "选区随行移动");
    }

    #[test]
    fn move_lines_round_trip_restores_bytes_cjk() {
        // 性质：行移动 ×2 再反向 ×2 回到原字节（含 CJK 多行）
        let src = "第一行\n第二行中文\n第三行\n第四行";
        let caret = src.find("第四行").unwrap();
        let mut e = ed(src, caret);
        e.apply(Intent::MoveLineUp).unwrap();
        e.apply(Intent::MoveLineUp).unwrap();
        e.apply(Intent::MoveLineDown).unwrap();
        e.apply(Intent::MoveLineDown).unwrap();
        assert_eq!(e.session().serialize(), src);
        assert_eq!(e.caret(), caret, "光标回到原字节位置");
    }

    #[test]
    fn move_line_preserves_crlf_and_missing_final_newline() {
        // 分隔符按位置保留：CRLF 与「末行无换行」均不得被规范化
        let mut e = ed("a\r\nb", 3);
        e.apply(Intent::MoveLineUp).unwrap();
        assert_eq!(e.session().serialize(), "b\r\na");
        e.apply(Intent::MoveLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\r\nb");
    }

    // ---- Task 1：行复制（Shift+Alt+↑/↓）----

    #[test]
    fn duplicate_line_up_copies_and_caret_jumps_to_new_row() {
        // 光标在行 1（"b"），Shift+Alt+↑：副本插到"b"**上方**
        let mut e = ed("a\nb\nc", 2);
        e.apply(Intent::DuplicateLineUp).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nb\nc");
        assert_eq!(e.caret(), 2, "光标跳到新副本首行首列");
    }

    #[test]
    fn duplicate_line_down_copies_and_caret_jumps_to_new_row() {
        // 光标在行 1（"b"），Shift+Alt+↓：副本插到"b"**下方**
        let mut e = ed("a\nb\nc", 2);
        e.apply(Intent::DuplicateLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nb\nc");
        assert_eq!(e.caret(), 4, "光标跳到新副本首行首列");
    }

    #[test]
    fn duplicate_line_selection_copies_entire_block() {
        // 选中跨两行（"b\nc"），Shift+Alt+↓：新块完整复制原两行
        let src = "a\nb\nc\nd";
        let mut e = sel_ed(src, 2, 5); // 选中 "b\nc"
        e.apply(Intent::DuplicateLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nc\nb\nc\nd");
        // 光标应跳到新复制块首行第一列
        assert_eq!(e.caret(), 6);
    }

    #[test]
    fn duplicate_line_up_at_first_row_is_noop() {
        let mut e = ed("a\nb", 0);
        assert_eq!(e.apply(Intent::DuplicateLineUp), None, "首行向上复制无效果");
        assert_eq!(e.session().serialize(), "a\nb");
    }

    #[test]
    fn duplicate_line_down_at_last_row_is_allowed() {
        // 与 MoveLine down 不同：末行下可以插副本
        let mut e = ed("a\nb", 3); // 光标在 b 行首
        assert!(e.apply(Intent::DuplicateLineDown).is_some());
        assert_eq!(e.session().serialize(), "a\nb\nb");
        assert_eq!(e.caret(), 4);
    }

    #[test]
    fn duplicate_line_preserves_crlf_and_missing_final_newline() {
        // CRLF 原样保留
        let mut e = ed("a\r\nb", 3);
        e.apply(Intent::DuplicateLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\r\nb\r\nb");
        // 末行无换行也原样保留
        let mut e = ed("a\nb", 3);
        e.apply(Intent::DuplicateLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nb");
    }

    #[test]
    fn duplicate_line_is_single_undo_step() {
        let src = "a\nb\nc";
        let mut e = ed(src, 2);
        e.apply(Intent::DuplicateLineDown).unwrap();
        assert_eq!(e.session().serialize(), "a\nb\nb\nc");
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), src, "一次复制是单撤销步");
    }

    #[test]
    fn duplicate_line_round_trip_restores_bytes_cjk() {
        // CJK 多行复制 × Undo 必须逐字节回原
        let src = "第一行\n第二行中文\n第三行\n第四行";
        let caret = src.find("第三行").unwrap();
        let mut e = ed(src, caret);
        e.apply(Intent::DuplicateLineDown).unwrap();
        e.apply(Intent::Undo).unwrap();
        assert_eq!(e.session().serialize(), src);
        assert_eq!(e.caret(), caret, "光标回到原字节位置");
    }

    #[test]
    fn ctrl_backspace_deletes_word_and_keeps_caret_at_word_start() {
        let mut e = ed("foo bar baz", 11);
        e.apply(Intent::DeleteWordBackward).unwrap();
        assert_eq!(e.session().serialize(), "foo bar ");
        assert_eq!(e.caret(), 8);
        e.apply(Intent::DeleteWordBackward).unwrap();
        assert_eq!(e.session().serialize(), "foo ");
        assert_eq!(e.caret(), 4);
    }

    #[test]
    fn ctrl_backspace_cjk_uses_word_boundary() {
        let mut e = ed("中文字符", 12);
        e.apply(Intent::DeleteWordBackward).unwrap();
        assert_eq!(e.session().serialize(), "");
        assert_eq!(e.caret(), 0);
    }

    #[test]
    fn repeated_ctrl_backspace_stops_at_line_start() {
        // 性质：连续按词删除不跨过换行（行首不吞上一行内容）
        let mut e = ed("foo bar\nbaz", 7);
        e.apply(Intent::DeleteWordBackward).unwrap(); // "foo "
        e.apply(Intent::DeleteWordBackward).unwrap(); // 清空首行
        assert_eq!(e.session().serialize(), "\nbaz");
        assert_eq!(e.caret(), 0);
        assert_eq!(
            e.apply(Intent::DeleteWordBackward),
            None,
            "行首按不吞上一行（此处已到文首）"
        );
        let mut e = ed("foo\nbar", 4);
        assert_eq!(
            e.apply(Intent::DeleteWordBackward),
            None,
            "行首按不吞上一行内容"
        );
        assert_eq!(e.session().serialize(), "foo\nbar");
    }

    #[test]
    fn ctrl_delete_forward_deletes_word_to_line_end() {
        let mut e = ed("foo bar baz", 4);
        e.apply(Intent::DeleteWordForward).unwrap();
        assert_eq!(e.session().serialize(), "foo  baz");
        assert_eq!(e.caret(), 4);

        let mut e = ed("foo\nbar", 3);
        assert_eq!(
            e.apply(Intent::DeleteWordForward),
            None,
            "行尾正向删除不吞换行"
        );
        assert_eq!(e.session().serialize(), "foo\nbar");
    }

    #[test]
    fn word_delete_with_selection_deletes_selection_only() {
        let mut e = sel_ed("foo bar", 4, 7);
        e.apply(Intent::DeleteWordBackward).unwrap();
        assert_eq!(e.session().serialize(), "foo ");
        assert_eq!(e.caret(), 4);
    }

    // ---- 自动配对（Task C）----

    #[test]
    fn auto_pair_parentheses() {
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("(".into())).unwrap();
        assert_eq!(e.session().serialize(), "()");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn auto_pair_brackets() {
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("[".into())).unwrap();
        assert_eq!(e.session().serialize(), "[]");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn auto_pair_braces() {
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("{".into())).unwrap();
        assert_eq!(e.session().serialize(), "{}");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn auto_pair_double_quote() {
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("\"".into())).unwrap();
        assert_eq!(e.session().serialize(), "\"\"");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn auto_pair_single_quote() {
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("'".into())).unwrap();
        assert_eq!(e.session().serialize(), "''");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn auto_pair_skip_when_prev_char_is_backslash() {
        let mut e = Editor::new("\\");
        assert!(e.set_caret(1));
        e.apply(Intent::InsertText("(".into())).unwrap();
        // 不应配对，文本应为 "\(" 而非 "\()"
        assert_eq!(e.session().serialize(), "\\(");
        assert_eq!(e.caret(), 2);
    }

    #[test]
    fn close_bracket_skip_moves_caret() {
        let mut e = Editor::new("()");
        assert!(e.set_caret(1)); // 光标在 "(" 和 ")" 之间
        e.apply(Intent::InsertText(")".into())).unwrap();
        assert_eq!(e.session().serialize(), "()"); // 文本不变
        assert_eq!(e.caret(), 2); // 光标跳到结尾
    }

    #[test]
    fn double_open_skips_extra_close() {
        // 光标处是同开括号 → 只插入不配对，避免出现 spurious 配对
        let mut e = Editor::new("((x");
        assert!(e.set_caret(1)); // 光标处是第二个 "("
        e.apply(Intent::InsertText("(".into())).unwrap();
        // 光标处已有 "(" → 只插入，不配对 → "(((x"
        assert_eq!(e.session().serialize(), "(((x");
        assert_eq!(e.caret(), 2);
    }

    #[test]
    fn selection_wrap_with_parentheses() {
        let mut e = sel_ed("abc", 0, 3);
        e.apply(Intent::InsertText("(".into())).unwrap();
        assert_eq!(e.session().serialize(), "(abc)");
        assert_eq!(e.caret(), 5); // 闭括号之后
    }

    #[test]
    fn selection_wrap_with_brackets() {
        let mut e = sel_ed("abc", 0, 3);
        e.apply(Intent::InsertText("[".into())).unwrap();
        assert_eq!(e.session().serialize(), "[abc]");
        assert_eq!(e.caret(), 5);
    }

    #[test]
    fn backspace_deletes_auto_pair_together() {
        // 键入 "(" → "()" 光标在中间 → Backspace → 两个一起删
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("(".into())).unwrap();
        assert_eq!(e.session().serialize(), "()");
        assert_eq!(e.caret(), 1);
        e.apply(Intent::DeleteBackward).unwrap();
        assert_eq!(e.session().serialize(), "");
        assert_eq!(e.caret(), 0);
    }

    #[test]
    fn backspace_does_not_delete_non_matching_pair() {
        // 光标在 "(" 之后、 "]" 之前 → Backspace 只删 "("
        let mut e = Editor::new("a(]b");
        assert!(e.set_caret(2));
        e.apply(Intent::DeleteBackward).unwrap();
        assert_eq!(e.session().serialize(), "a]b");
        assert_eq!(e.caret(), 1);
    }

    #[test]
    fn ime_preedit_skips_auto_pair() {
        let mut e = Editor::new("");
        e.set_preedit("x".into(), None);
        // preedit 激活 → apply 返回 None，配对逻辑也被跳过（由 L403 守卫）
        assert_eq!(e.apply(Intent::InsertText("(".into())), None);
        assert_eq!(e.session().serialize(), "");
    }

    #[test]
    fn auto_pair_not_confused_by_nested_brackets() {
        // 键入 "[" → "[]"，光标在中间；再键入 "(" → "()" 自动配对插在光标处 → "[()]"
        let mut e = Editor::new("");
        e.apply(Intent::InsertText("[".into())).unwrap();
        assert_eq!(e.session().serialize(), "[]");
        assert_eq!(e.caret(), 1);
        e.apply(Intent::InsertText("(".into())).unwrap();
        assert_eq!(e.session().serialize(), "[()]");
        // 现在光标在 "(" 和 ")" 之间（位置2），光标处是 ")"
        assert_eq!(e.caret(), 2);
        // 将光标移到 ")" 和 "]" 之间（位置3），然后键入 "]" → 跳过
        assert!(e.set_caret(3));
        e.apply(Intent::InsertText("]".into())).unwrap();
        assert_eq!(e.session().serialize(), "[()]"); // 文本不变
        assert_eq!(e.caret(), 4); // 光标到末尾
    }
}
