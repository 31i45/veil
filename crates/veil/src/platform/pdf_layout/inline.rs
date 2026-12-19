use super::*;

impl<'a> Ctx<'a> {
    pub(super) fn paragraph(
        &mut self,
        s: &Session,
        id: BlockId,
        start: usize,
        end: usize,
        indent: f32,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let text = slice_text(s, start, end);
        let text = if self.blank_quote {
            blank_quote_markers(&text)
        } else {
            Cow::Borrowed(text.as_str())
        };
        let visible = text.trim_end().len();
        let nodes = s.block_inlines(id).unwrap_or_default();
        // B4：段落含独立图片 → 放宽到 6 行（与编辑视图/HTML 导出同策略）。
        // 独立图片判定与题注均取自内核单一真值，三端语义一致。
        let prev_limit = self.img_max_lines;
        let block = Range::new(start, start + text.len());
        if nodes
            .iter()
            .any(|n| n.is_image() && veil_core::image_standalone(&text, block, n.range))
        {
            self.img_max_lines = 6.0;
        }
        let caption = veil_core::standalone_image_caption(&nodes, &text, start);
        let prev_captioned = self.captioned_image;
        self.captioned_image = caption.as_ref().map(|(range, _)| *range);
        self.rich(
            &text,
            start,
            start,
            start + visible,
            &nodes,
            Style::body(),
            indent,
            media,
        );
        self.captioned_image = prev_captioned;
        self.img_max_lines = prev_limit;
        if let Some((_, caption)) = caption {
            let st = Style {
                size: 9.5,
                color: COL_MUTED,
                ..Style::body()
            };
            let items: Vec<LItem> = caption.chars().map(|c| LItem::Ch(c, st)).collect();
            let avail = (self.max_w() - indent).max(40.0);
            self.y += 2.0;
            for line in fill_lines(items, avail, self.metrics) {
                self.emit_line(line, indent, st.size, CellAlign::None, avail);
            }
        }
        self.y += 5.0;
    }

    /// 行内内容排版：`from..to` 为可见区间（绝对偏移），`base` 为 text 在文档中的起点。
    #[allow(clippy::too_many_arguments)]
    pub(super) fn rich(
        &mut self,
        text: &str,
        base: usize,
        from: usize,
        to: usize,
        nodes: &[InlineNode],
        style: Style,
        indent: f32,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let mut items: Vec<LItem> = Vec::new();
        self.emit_inlines(text, base, from, to, nodes, style, &mut items, media);
        let avail = (self.max_w() - indent).max(40.0);
        for line in fill_lines(items, avail, self.metrics) {
            self.emit_line(line, indent, style.size, CellAlign::None, avail);
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn emit_inlines(
        &mut self,
        text: &str,
        base: usize,
        from: usize,
        to: usize,
        nodes: &[InlineNode],
        style: Style,
        out: &mut Vec<LItem>,
        media: &mut Option<&mut dyn MediaProvider>,
    ) {
        let mut cur = from;
        for node in nodes {
            let ns = node.range.start.max(from);
            let ne = node.range.end.min(to);
            if ns >= ne {
                continue;
            }
            if ns > cur {
                push_chars(out, text, base, cur, ns, style);
            }
            match node.kind {
                InlineKind::Strong => self.emit_inlines(
                    text,
                    base,
                    node.content.start.max(ns),
                    node.content.end.min(ne),
                    &node.children,
                    Style {
                        bold: true,
                        ..style
                    },
                    out,
                    media,
                ),
                InlineKind::Emph => self.emit_inlines(
                    text,
                    base,
                    node.content.start.max(ns),
                    node.content.end.min(ne),
                    &node.children,
                    Style {
                        italic: true,
                        ..style
                    },
                    out,
                    media,
                ),
                InlineKind::Strikethrough => self.emit_inlines(
                    text,
                    base,
                    node.content.start.max(ns),
                    node.content.end.min(ne),
                    &node.children,
                    Style {
                        strike: true,
                        ..style
                    },
                    out,
                    media,
                ),
                // N3c：`==x==` 与 `<mark>` 同一高亮底色。
                InlineKind::Highlight => self.emit_inlines(
                    text,
                    base,
                    node.content.start.max(ns),
                    node.content.end.min(ne),
                    &node.children,
                    Style {
                        highlight: Some([255, 247, 153]),
                        ..style
                    },
                    out,
                    media,
                ),
                InlineKind::Code => {
                    let st = Style {
                        monospace: true,
                        highlight: Some(COL_CODE_BG),
                        ..style
                    };
                    // 代码内容原样：反斜杠与行尾 `\` 不是转义/硬换行标记。
                    push_raw_chars(
                        out,
                        text,
                        base,
                        node.content.start.max(ns),
                        node.content.end.min(ne),
                        st,
                    );
                }
                InlineKind::Link => {
                    // 链接注释：外部 URI / 文档内锚点；不在白名单内则只保留样式。
                    let url = node
                        .url
                        .and_then(|r| {
                            text.get(r.start.saturating_sub(base)..r.end.saturating_sub(base))
                        })
                        .unwrap_or("");
                    let mark = link_target(url).map(|t| self.link_mark(t));
                    if let Some(idx) = mark {
                        out.push(LItem::LinkOpen(idx));
                    }
                    self.emit_inlines(
                        text,
                        base,
                        node.content.start.max(ns),
                        node.content.end.min(ne),
                        &node.children,
                        Style {
                            color: COL_LINK,
                            underline: true,
                            ..style
                        },
                        out,
                        media,
                    );
                    if mark.is_some() {
                        out.push(LItem::LinkClose);
                    }
                }
                InlineKind::Image => {
                    let url = node
                        .url
                        .and_then(|r| {
                            text.get(r.start.saturating_sub(base)..r.end.saturating_sub(base))
                        })
                        .unwrap_or("");
                    let alt = text
                        .get(
                            node.content.start.saturating_sub(base)
                                ..node.content.end.saturating_sub(base),
                        )
                        .unwrap_or("");
                    match self.insert_image(url, media) {
                        Some(id) => out.push(LItem::Box(BoxItem {
                            id,
                            w: self.images[id].pt_w(),
                            h: self.images[id].pt_h(),
                            baseline: self.images[id].pt_h(),
                            align: None,
                        })),
                        None => {
                            let st = Style {
                                italic: true,
                                color: COL_MUTED,
                                ..style
                            };
                            let fallback = if self.captioned_image == Some(node.range) {
                                t(Key::ImageAltFallback)
                            } else {
                                alt
                            };
                            for c in fallback.chars() {
                                out.push(LItem::Ch(c, st));
                            }
                        }
                    }
                }
                InlineKind::Math => {
                    let tex = text
                        .get(
                            node.content.start.saturating_sub(base)
                                ..node.content.end.saturating_sub(base),
                        )
                        .unwrap_or("");
                    match self.insert_math(tex, false, media) {
                        Some(id) => {
                            let im = &self.images[id];
                            out.push(LItem::Box(BoxItem {
                                id,
                                w: im.pt_w(),
                                h: im.pt_h(),
                                baseline: im.baseline_pt(),
                                align: None,
                            }))
                        }
                        None => {
                            let st = Style {
                                color: COL_MUTED,
                                ..style
                            };
                            for c in format!("${tex}$").chars() {
                                out.push(LItem::Ch(c, st));
                            }
                        }
                    }
                }
                InlineKind::FootnoteRef => {
                    let id_txt = text
                        .get(
                            node.content.start.saturating_sub(base)
                                ..node.content.end.saturating_sub(base),
                        )
                        .unwrap_or("");
                    let num = self.footnotes.get(id_txt).copied();
                    match num {
                        Some(num) => {
                            // 首次引用位置 = 文末脚注的返回锚点；引用数字链接到定义。
                            self.anchors
                                .entry(format!("fnref:{id_txt}"))
                                .or_insert((self.page, self.y));
                            let idx = self.link_mark(LinkTarget::Anchor(format!("fn:{id_txt}")));
                            out.push(LItem::LinkOpen(idx));
                            for c in format!("[{num}]").chars() {
                                out.push(LItem::Ch(
                                    c,
                                    Style {
                                        color: COL_LINK,
                                        size: style.size * 0.85,
                                        ..style
                                    },
                                ));
                            }
                            out.push(LItem::LinkClose);
                        }
                        // 引用无定义：保留源码原文（可读），不伪造编号/断链。
                        None => push_chars(
                            out,
                            text,
                            base,
                            node.range.start,
                            node.range.end,
                            Style {
                                color: COL_LINK,
                                size: style.size * 0.85,
                                ..style
                            },
                        ),
                    }
                }
                // `:smile:`：与预览/HTML 同口径输出字形（逐字符走回退字体选择，
                // emoji 字形由回退字体提供，主字体缺字不会降级为 `?`）。
                InlineKind::Emoji => {
                    let name = text
                        .get(
                            node.content.start.saturating_sub(base)
                                ..node.content.end.saturating_sub(base),
                        )
                        .unwrap_or("");
                    match veil_core::emoji_glyph(name) {
                        Some(glyph) => {
                            for c in glyph.chars() {
                                out.push(LItem::Ch(c, style));
                            }
                        }
                        None => {
                            push_chars(out, text, base, node.range.start, node.range.end, style)
                        }
                    }
                }
                // Task 3-5：PDF 渲染层按 tag 分派 Html 标签。
                // kbd: 粗体（kbd 外框在 PDF 里简化为粗体+深色字，paint.rs 才画描边）
                // sub/sup: 缩放 0.7（PDF 暂只缩字，偏移留后续）
                // mark: 加 highlight 底色
                // code: 同行内代码样式（等宽+浅底）
                // a: 链接色
                // strong/b/em/i/cite/u/ins/s/del/small/var/q 与预览同语义；
                // style 属性在解析层已净化，此处按白名单语义叠加。
                InlineKind::Html { tag, ref attrs } => {
                    let mut st = match tag {
                        veil_core::HtmlTag::Kbd => Style {
                            bold: true,
                            ..style
                        },
                        veil_core::HtmlTag::Strong | veil_core::HtmlTag::B => Style {
                            bold: true,
                            ..style
                        },
                        veil_core::HtmlTag::Em
                        | veil_core::HtmlTag::I
                        | veil_core::HtmlTag::Cite
                        | veil_core::HtmlTag::Var => Style {
                            italic: true,
                            ..style
                        },
                        veil_core::HtmlTag::U | veil_core::HtmlTag::Ins => Style {
                            underline: true,
                            ..style
                        },
                        veil_core::HtmlTag::S | veil_core::HtmlTag::Del => Style {
                            strike: true,
                            ..style
                        },
                        veil_core::HtmlTag::Small => Style {
                            size: style.size * 0.85,
                            ..style
                        },
                        veil_core::HtmlTag::Sub => Style {
                            size: style.size * 0.7,
                            ..style
                        },
                        veil_core::HtmlTag::Sup => Style {
                            size: style.size * 0.7,
                            ..style
                        },
                        veil_core::HtmlTag::Mark => Style {
                            highlight: Some([255, 247, 153]),
                            ..style
                        },
                        veil_core::HtmlTag::Code => Style {
                            highlight: Some(COL_CODE_BG),
                            ..style
                        },
                        veil_core::HtmlTag::A => Style {
                            color: COL_LINK,
                            underline: true,
                            ..style
                        },
                        _ => style,
                    };
                    if let Some(raw) = attrs.style.as_deref() {
                        let hs = veil_core::HtmlStyle::parse(raw);
                        st.bold |= hs.bold;
                        st.italic |= hs.italic;
                        st.underline |= hs.underline;
                        st.strike |= hs.strike;
                        if let Some(c) = hs.color {
                            st.color = c;
                        }
                        if let Some(bg) = hs.background_color {
                            st.highlight = Some(bg);
                        }
                        if let Some(px) = hs.size_px {
                            // CSS px → PDF pt（96dpi 参考）。
                            st.size = px * 0.75;
                        }
                    }
                    // `<q>` 双引号包裹：与预览/导出语义一致。
                    let is_q = matches!(tag, veil_core::HtmlTag::Q);
                    if is_q {
                        out.push(LItem::Ch('“', st));
                    }
                    self.emit_inlines(
                        text,
                        base,
                        node.content.start.max(ns),
                        node.content.end.min(ne),
                        &node.children,
                        st,
                        out,
                        media,
                    );
                    if is_q {
                        out.push(LItem::Ch('”', st));
                    }
                }
                // 自闭合白名单：br 断行（PDF 里输出一个空格，让 fill_lines 在空格处自然换行；
                // 未来可在 LItem 加 Br variant 做硬断行）、img 复用现有图片路径
                InlineKind::HtmlSelfClosed { tag, ref attrs } => match tag {
                    veil_core::HtmlTag::Br => out.push(LItem::Ch(' ', style)),
                    veil_core::HtmlTag::Img => {
                        // 远程 src 解析层已置空；本地路径复用 insert_image
                        let url = attrs.src.as_deref().unwrap_or("");
                        let alt = attrs.alt.as_deref().unwrap_or("");
                        match self.insert_image(url, media) {
                            Some(id) => out.push(LItem::Box(BoxItem {
                                id,
                                w: self.images[id].pt_w(),
                                h: self.images[id].pt_h(),
                                baseline: self.images[id].pt_h(),
                                align: attrs.align.filter(|_| {
                                    veil_core::image_standalone(
                                        text,
                                        Range::new(base, base + text.len()),
                                        node.range,
                                    )
                                }),
                            })),
                            None => {
                                let st = Style {
                                    italic: true,
                                    color: COL_MUTED,
                                    ..style
                                };
                                let fallback = if self.captioned_image == Some(node.range) {
                                    t(Key::ImageAltFallback)
                                } else {
                                    alt
                                };
                                for c in fallback.chars() {
                                    out.push(LItem::Ch(c, st));
                                }
                            }
                        }
                    }
                    _ => {}
                },
                // 非白名单 HTML 源码原样：PDF 里不画尖括号（escape 留 export.rs 处理），
                // 只输出子节点（HtmlLiteral 无子节点，等价于整段跳过）。
                InlineKind::HtmlLiteral => {}
            }
            cur = cur.max(ne);
        }
        if cur < to {
            push_chars(out, text, base, cur, to, style);
        }
    }
}

fn push_chars(out: &mut Vec<LItem>, text: &str, base: usize, from: usize, to: usize, style: Style) {
    if from >= to || from < base {
        return;
    }
    // from/to 是文档绝对偏移，text 是本块切片 → 必须先减去 base 再与切片长度比较。
    let (a, b) = (from - base, to - base);
    if b > text.len() || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return;
    }
    // CommonMark 反斜杠转义：`\*` 显示字面 `*`；行尾 `\` + 换行是硬换行标记，
    // 反斜杠本身不显示（与编辑器/HTML 一致）。其余反斜杠保持原样。
    let mut it = text[a..b].chars().peekable();
    while let Some(c) = it.next() {
        if c == '\\' {
            match it.peek().copied() {
                Some('\n') | Some('\r') => continue,
                Some(n) if n.is_ascii_punctuation() => {
                    it.next();
                    out.push(LItem::Ch(n, style));
                    continue;
                }
                _ => {}
            }
        }
        out.push(LItem::Ch(
            if c == '\n' || c == '\t' { ' ' } else { c },
            style,
        ));
    }
}

/// 代码等原文片段：不解释反斜杠转义，仅把换行/制表符折叠为空格。
fn push_raw_chars(
    out: &mut Vec<LItem>,
    text: &str,
    base: usize,
    from: usize,
    to: usize,
    style: Style,
) {
    if from >= to || from < base {
        return;
    }
    let (a, b) = (from - base, to - base);
    if b > text.len() || !text.is_char_boundary(a) || !text.is_char_boundary(b) {
        return;
    }
    for c in text[a..b].chars() {
        out.push(LItem::Ch(
            if c == '\n' || c == '\t' { ' ' } else { c },
            style,
        ));
    }
}
