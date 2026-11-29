use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn heading(&mut self, s: &Session, id: BlockId, level: u8) {
        let (lvl, text) = match s.heading(id) {
            Some((l, t)) => (l, t),
            None => (level, String::new()),
        };
        let text = if self.blank_quote {
            blank_quote_markers(&text).into_owned()
        } else {
            text
        };
        // 标题尾缀 `{#id}` 是锚点指令，不得进入版面可见文本/书签。
        let (text, _) = split_heading_id(&text);
        let size = heading_size(lvl);
        self.ensure(size * 2.4);
        self.y += size * 0.55;
        self.heads.push(Head {
            level: lvl,
            text: text.trim().to_string(),
            page: self.page,
            top_y: self.y,
        });
        let st = Style {
            size,
            bold: true,
            ..Style::body()
        };
        let items: Vec<LItem> = text.trim().chars().map(|c| LItem::Ch(c, st)).collect();
        for line in fill_lines(items, self.max_w(), self.metrics) {
            self.emit_line(line, 0.0, size, CellAlign::None, self.max_w());
        }
        self.y += size * 0.35;
    }

    pub(super) fn code(
        &mut self,
        s: &Session,
        id: BlockId,
        start: usize,
        end: usize,
        fenced: bool,
    ) {
        let code = if fenced {
            s.fenced_code_source(id).unwrap_or((None, String::new()))
        } else {
            (None, {
                let raw = s
                    .text_slice(veil_core::Range { start, end })
                    .unwrap_or_default();
                let raw = if self.blank_quote {
                    blank_quote_markers(&raw).into_owned()
                } else {
                    raw
                };
                raw.lines()
                    .map(|l| l.strip_prefix("    ").unwrap_or(l))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
        };
        let (lang, body) = code;
        let st = Style {
            size: CODE_SIZE,
            ..Style::body()
        };
        let st_label = Style {
            size: 8.0,
            color: COL_MUTED,
            ..Style::body()
        };
        let line_h = self.metrics.line_height(CODE_SIZE);
        let pad = 5.0;
        let bg_w = self.max_w() - 6.0;
        // DEF-T09-E1-005：代码语言标题不得与代码体分页（标题孤行）。
        // 先按最终换行结果测量整块高度：整块 ≤ 一页可用高度时，页底放不下就
        // 整体移到下一页，不在页底切成两段；超长代码块仍按行跨页。
        let label_lines: Vec<Vec<LItem>> = lang
            .as_deref()
            .filter(|l| !l.is_empty())
            .map(|l| {
                let items = l.chars().map(|c| LItem::Ch(c, st_label)).collect();
                fill_lines(items, self.max_w() - 10.0, self.metrics)
            })
            .unwrap_or_default();
        let body_lines: Vec<Vec<Vec<LItem>>> = body
            .lines()
            .map(|raw| {
                let mut chars: Vec<LItem> = raw.chars().map(|c| LItem::Ch(c, st)).collect();
                if chars.is_empty() {
                    chars.push(LItem::Ch(' ', st));
                }
                fill_lines(chars, bg_w - 2.0 * pad, self.metrics)
            })
            .collect();
        // 整块高度 = 块前间距 + 语言标题 + 各行（行高 + 上下内边距）+ 块后间距。
        let block_h = 5.0
            + label_lines.len() as f32 * self.metrics.line_height(8.0)
            + body_lines
                .iter()
                .map(|w| line_h * w.len() as f32 + pad * 2.0)
                .sum::<f32>()
            + 6.0;
        if block_h <= self.geom.content_h()
            && self.y + block_h > self.geom.bottom()
            && self.y > self.geom.top() + 1.0
        {
            self.new_page();
        }
        // 超长代码块：预留「间距 + 标题行 + 首行代码（含底色内边距）」后再落排版位置。
        let label_h = lang
            .as_deref()
            .filter(|l| !l.is_empty())
            .map_or(0.0, |_| self.metrics.line_height(8.0));
        let first_body_h = if body_lines.is_empty() {
            0.0
        } else {
            line_h + pad * 2.0
        };
        self.ensure(5.0 + label_h + first_body_h);
        // 记录「块开始前本页是否为空」：首块只差块前 5pt 间距时，不能为整组
        // 另起一页（会留下空白页或只有语言标题的孤页）。
        let started_on_empty_page = self.y <= self.geom.top() + 1.0;
        self.y += 5.0;
        for line in label_lines {
            self.emit_line(line, 10.0, 8.0, CellAlign::None, self.max_w() - 10.0);
        }

        let mut first_body_group = true;
        for wrapped in body_lines {
            // 单个源码行换行后仍不超过一页：整组在页底放不下就移到下一页。
            // 超过一页（压缩后的超长单行）：按视觉行继续拆分，绝不把底色/文本
            // 画到正文区之外（越界部分在 PDF 中不可见，等同于静默丢内容）。
            //
            // 例外：块开始于空白页时，首组不再整体移页（会留下空白首页 /
            // 只有标题的孤页），而是按剩余高度拆分，让首页直接承载视觉行。
            let group_h = line_h * wrapped.len() as f32 + pad * 2.0;
            let allow_split = first_body_group && started_on_empty_page;
            first_body_group = false;
            if !allow_split && group_h <= self.geom.content_h() {
                self.ensure(group_h);
                self.draw_code_group(wrapped, bg_w, line_h, pad);
                continue;
            }
            let mut rest = wrapped;
            while !rest.is_empty() {
                let avail = (self.geom.bottom() - self.y - pad * 2.0).max(0.0);
                let fit = ((avail / line_h).floor() as usize).max(1).min(rest.len());
                if fit == 1
                    && self.y + line_h + pad * 2.0 > self.geom.bottom()
                    && self.y > self.geom.top() + 1.0
                {
                    self.new_page();
                    continue;
                }
                let chunk: Vec<Vec<LItem>> = rest.drain(..fit).collect();
                self.draw_code_group(chunk, bg_w, line_h, pad);
                if !rest.is_empty() {
                    self.new_page();
                }
            }
        }
        self.y += 6.0;
    }

    /// 画一段代码底色 + 其中若干视觉行（调用方保证本段能放进当前页）。
    fn draw_code_group(&mut self, lines: Vec<Vec<LItem>>, bg_w: f32, line_h: f32, pad: f32) {
        let top = self.y;
        self.pages[self.page].push(DrawOp::Rect {
            x: self.geom.margin_x + 3.0,
            y: top,
            w: bg_w,
            h: line_h * lines.len() as f32 + pad * 2.0,
            color: COL_CODE_BG,
        });
        self.y += pad;
        for line in lines {
            self.emit_line(line, 3.0 + pad, CODE_SIZE, CellAlign::None, bg_w);
        }
        self.y += pad;
    }

    /// 引用/提示块。`callout` 为 `(标签, 图标, 强调色)`；None = 普通引用块。
    /// 标签与图标来自内核统一类型（内置五种 / 自定义配置），三通道同源。
    pub(super) fn quote(
        &mut self,
        s: &Session,
        id: BlockId,
        start: usize,
        end: usize,
        callout: Option<(String, String, [u8; 3])>,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let raw = slice_text(s, start, end);
        let text = blank_container_details_tags(&raw);
        let nodes = s.block_inlines(id).unwrap_or_default();
        let rail_color = callout.as_ref().map_or(COL_RULE, |(_, _, c)| *c);
        let start_y = self.y;
        let page = self.page;
        let bg_at = self.pages[page].len();
        let indent = 16.0;
        let mut first = true;
        for ((li, line), raw_line) in text.split('\n').enumerate().zip(raw.split('\n')) {
            // 该行在块文本中的相对起点
            let rel: usize = text.split('\n').take(li).map(|l| l.len() + 1).sum();
            let b = line.as_bytes();
            let mut i = 0;
            // 嵌套引用每行可能有多层 `>` 标记：逐层剥除，绝不把字面 `>` 带进正文。
            loop {
                while i < b.len() && matches!(b[i], b' ' | b'\t') {
                    i += 1;
                }
                if i < b.len() && b[i] == b'>' {
                    i += 1;
                    if i < b.len() && matches!(b[i], b' ' | b'\t') {
                        i += 1;
                    }
                } else {
                    break;
                }
            }
            let mut cs = i;
            let mut label: Option<(String, [u8; 3])> = None;
            if first {
                // 首行 `[!TYPE]` 标记一律不进入 PDF 文本：内置/自定义换成标签，
                // 未配置类型（普通引用回退）直接跳过标记，绝不显示裸 `[!XXX]`。
                let rest = &line[cs..];
                if rest.starts_with("[!") {
                    if let Some(close) = rest.find(']') {
                        cs += close + 1;
                        if let Some((name, icon, color)) = &callout {
                            let label_text = if icon.is_empty() {
                                name.clone()
                            } else {
                                format!("{icon} {name}")
                            };
                            label = Some((label_text, *color));
                        }
                    }
                }
            }
            first = false;
            let from = start + rel + cs;
            let to = start + rel + line.trim_end().len();
            if from >= to && label.is_none() {
                // 纯 `<details>`/`</details>` 结构行：消隐且不占行高。
                if raw_line.contains('<') {
                    continue;
                }
                self.blank(BODY_SIZE);
                continue;
            }
            if let Some((name, color)) = label {
                let st = Style {
                    size: 10.0,
                    bold: true,
                    color,
                    ..Style::body()
                };
                let items: Vec<LItem> = name.chars().map(|c| LItem::Ch(c, st)).collect();
                for l in fill_lines(items, self.max_w() - indent, self.metrics) {
                    self.emit_line(l, indent, 10.0, CellAlign::None, self.max_w() - indent);
                }
            }
            if from < to {
                self.rich(
                    text.as_ref(),
                    start,
                    from,
                    to,
                    &nodes,
                    Style::body(),
                    indent,
                    media,
                );
            }
        }
        // 装饰按页裁剪：跨页引用/提示块在每页各画一段竖条（及浅底），段底取该页
        // 最后一行正文的 y（末页取当前 y），不再用整块高度越过页边界。
        let end_page = self.page;
        for p in page..=end_page {
            let seg_top = if p == page { start_y } else { self.geom.top() };
            let seg_bottom = if p == end_page {
                self.y
            } else {
                self.page_last_y[p]
            };
            let seg_h = seg_bottom - seg_top;
            if seg_h <= 2.0 {
                continue;
            }
            // 背景先于文字绘制：首页插到本块第一个绘制指令之前；
            // 跨页后的续页由本块开页，本块指令即该页首批内容，插到 0。
            if callout.is_some() {
                let idx = if p == page { bg_at } else { 0 };
                let bg_w = self.max_w() + 4.0;
                self.pages[p].insert(
                    idx,
                    DrawOp::Rect {
                        x: self.geom.margin_x,
                        y: seg_top,
                        w: bg_w,
                        h: seg_h - 2.0,
                        color: tint_on_white(rail_color, 0.10),
                    },
                );
            }
            self.pages[p].push(DrawOp::Rect {
                x: self.geom.margin_x + 1.0,
                y: seg_top + 2.0,
                w: veil_ui::type_scale::rail,
                h: seg_h - 4.0,
                color: rail_color,
            });
        }
        self.y += 6.0;
    }

    /// details 头块的 summary 行（B3）：PDF 恒展开，只画标题行，正文由子块排版。
    /// 箭头用 ▼（U+25BC）而非 ▾（U+25BE），保证微软雅黑等系统字体能渲染。
    pub(super) fn details_summary(&mut self, summary: &str) {
        let st = Style {
            size: 10.0,
            color: COL_TEXT,
            bold: true,
            ..Style::body()
        };
        let mut items = vec![LItem::Ch('▼', st), LItem::Ch(' ', st)];
        items.extend(summary.chars().map(|c| LItem::Ch(c, st)));
        let size = 10.0;
        for l in fill_lines(items, self.max_w(), self.metrics) {
            self.emit_line(l, 0.0, size, CellAlign::None, self.max_w());
        }
        self.y += 4.0;
    }

    pub(super) fn raw_text(&mut self, s: &Session, start: usize, end: usize, size: f32) {
        let text = slice_text(s, start, end);
        let text = if self.blank_quote {
            blank_quote_markers(&text)
        } else {
            Cow::Borrowed(text.as_str())
        };
        let st = Style {
            size,
            color: COL_MUTED,
            ..Style::body()
        };
        for line in text.lines() {
            let items: Vec<LItem> = line.chars().map(|c| LItem::Ch(c, st)).collect();
            if items.is_empty() {
                self.blank(size);
                continue;
            }
            for l in fill_lines(items, self.max_w(), self.metrics) {
                self.emit_line(l, 0.0, size, CellAlign::None, self.max_w());
            }
        }
        self.y += 4.0;
    }

    pub(super) fn rule(&mut self) {
        self.ensure(20.0);
        self.y += 6.0;
        let (left, right, y) = (
            self.geom.margin_x,
            self.geom.margin_x + self.max_w(),
            self.y,
        );
        self.pages[self.page].push(DrawOp::Line {
            x1: left,
            y1: y,
            x2: right,
            y2: y,
            width: HAIRLINE_PT,
            color: COL_RULE,
        });
        self.y += 10.0;
    }
}

fn heading_size(level: u8) -> f32 {
    veil_ui::type_scale::paper_heading_size(level)
}
