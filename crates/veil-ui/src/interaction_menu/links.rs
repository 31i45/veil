//! 命中上下文：inline 解析、链接/图片/脚注定位与打开。

use crate::app::App;
use crate::i18n::{t, tf, Key as I18nKey};
use crate::interaction::footnote_def_id;
use crate::paint::active_cell_index;
use veil_core::{heading_slug, heading_slugs, BlockKind, HtmlTag, InlineKind, InlineNode, Range};

impl App {
    /// 命中偏移所在块的 inline 节点（表格按单元格取，其余取块 inlines）。
    pub(crate) fn inlines_at_offset(&self, offset: usize) -> Option<Vec<InlineNode>> {
        let g = self
            .index
            .blocks
            .iter()
            .find(|g| g.range.start <= offset && offset < g.range.end)?;
        match g.kind {
            BlockKind::Table => {
                let tbl = self.editor.session().table(g.id)?;
                let flat = active_cell_index(&tbl, offset)?;
                let cell = if flat < tbl.header.len() {
                    tbl.header.get(flat)?
                } else {
                    let mut idx = flat - tbl.header.len();
                    let mut found: Option<_> = None;
                    for row in &tbl.rows {
                        if idx < row.len() {
                            found = row.get(idx);
                            break;
                        }
                        idx -= row.len();
                    }
                    found?
                };
                Some(cell.inlines.clone())
            }
            _ => self.editor.session().block_inlines(g.id),
        }
    }
    /// 命中偏移处的 inline 链接 URL（含标记区命中；引用式链接无 url 区间不识别）。
    /// 扩展：表格单元格内的 inline 链接也能命中（`block_inlines(Table)` 恒为空，
    /// 需从 `table.cell.inlines` 逐级检索）。
    pub(crate) fn link_at(&self, offset: usize) -> Option<String> {
        let nodes = self.inlines_at_offset(offset)?;
        self.link_at_in(&nodes, offset)
    }
    /// 在已解析的 inline 节点中取链接 URL：悬停/右键共用同一份解析结果。
    pub(crate) fn link_at_in(&self, nodes: &[InlineNode], offset: usize) -> Option<String> {
        fn find(nodes: &[InlineNode], off: usize) -> Option<&InlineNode> {
            nodes.iter().find_map(|n| {
                if n.range.start <= off && off < n.range.end {
                    if n.kind == InlineKind::Link && n.url.is_some() {
                        return Some(n);
                    }
                    find(&n.children, off)
                } else {
                    None
                }
            })
        }
        let url = find(nodes, offset)?.url?;
        self.editor.session().text_slice(url)
    }
    /// 命中偏移处的图片源与缺失状态（DEF-T67-E1-005）。
    /// 支持 Markdown `![alt](src)` 与白名单自闭合 `<img src="…">`；
    /// 远程/内联图片视为“存在”，本地图片按文档目录解析后探测文件。
    /// 测试辅助入口：命中偏移处的图片源与缺失状态。
    #[cfg(test)]
    pub(crate) fn image_at(&self, offset: usize) -> Option<(String, bool)> {
        let nodes = self.inlines_at_offset(offset)?;
        self.image_at_in(&nodes, offset)
            .map(|(path, missing, _)| (path, missing))
    }
    /// 在已解析的 inline 节点中取图片源、缺失状态与「远程被阻止」状态（右键与悬停共用单次解析）。
    pub(super) fn image_at_in(
        &self,
        nodes: &[InlineNode],
        offset: usize,
    ) -> Option<(String, bool, bool)> {
        fn find(nodes: &[InlineNode], off: usize) -> Option<&InlineNode> {
            nodes.iter().find_map(|n| {
                if n.range.start <= off && off < n.range.end {
                    if matches!(n.kind, InlineKind::Image)
                        || matches!(
                            &n.kind,
                            InlineKind::HtmlSelfClosed {
                                tag: HtmlTag::Img,
                                ..
                            }
                        )
                    {
                        return Some(n);
                    }
                    find(&n.children, off)
                } else {
                    None
                }
            })
        }
        let node = find(nodes, offset)?;
        let src = match &node.kind {
            InlineKind::Image => {
                let range = node.url?;
                Some(self.editor.session().text_slice(range)?)
            }
            InlineKind::HtmlSelfClosed {
                tag: HtmlTag::Img,
                attrs,
            } => Some(attrs.src.clone().unwrap_or_default()),
            _ => return None,
        };
        let src = src?.trim().to_string();
        if src.is_empty() {
            return None;
        }
        let missing = match crate::paint::local_image_path(&src, self.doc.path.as_deref()) {
            Some(path) => !path.exists(),
            None => false,
        };
        // 远程图且全局安全策略阻止加载：右键菜单就地提供「允许远程图片（全局）」。
        let remote_blocked =
            crate::paint::is_remote_image_url(&src) && !self.config.allow_remote_images;
        Some((src, missing, remote_blocked))
    }
    /// 在已解析的 inline 节点中取 `<abbr title="…">` 文本（悬停单次解析共用）。
    /// 空 title 不产出提示（HTML 语义上等同于无提示）。
    pub(crate) fn abbr_title_in(nodes: &[InlineNode], offset: usize) -> Option<&str> {
        fn find(nodes: &[InlineNode], off: usize) -> Option<&str> {
            nodes.iter().find_map(|n| {
                if n.range.start <= off && off < n.range.end {
                    if let InlineKind::Html {
                        tag: HtmlTag::Abbr,
                        attrs,
                    } = &n.kind
                    {
                        if let Some(t) = attrs.title.as_deref().filter(|t| !t.is_empty()) {
                            return Some(t);
                        }
                    }
                    find(&n.children, off)
                } else {
                    None
                }
            })
        }
        find(nodes, offset)
    }
    /// 命中偏移处的脚注引用 id（`[^id]` 的整段 `range` 包含判定）。
    /// 渲染态 `[^id]` 是替换段 `[n]`，点击 `[n]` 逆映射出的 doc 偏移仍落在节点
    /// `range` 内，因此这里只能按源码区间判命中，不能拿可见文本 `[n]` 反查。
    fn footnote_ref_id_at(&self, offset: usize) -> Option<String> {
        let g = self
            .index
            .blocks
            .iter()
            .find(|g| g.range.start <= offset && offset < g.range.end)?;
        let nodes = self.editor.session().block_inlines(g.id)?;
        fn find(nodes: &[InlineNode], off: usize) -> Option<Range> {
            nodes.iter().find_map(|n| {
                if n.range.start <= off && off < n.range.end {
                    if n.kind == InlineKind::FootnoteRef {
                        return Some(n.content);
                    }
                    find(&n.children, off)
                } else {
                    None
                }
            })
        }
        let content = find(&nodes, offset)?;
        self.editor.session().text_slice(content)
    }
    /// 文档顺序中首个 `[^id]` 引用节点起点（多引用时规范为「回到第一次引用」）。
    fn first_footnote_ref(&self, id: &str) -> Option<usize> {
        // 块按索引顺序、inline 按节点顺序递归，即文档顺序。
        let session = self.editor.session();
        for g in &self.index.blocks {
            let Some(nodes) = session.block_inlines(g.id) else {
                continue;
            };
            for n in &nodes {
                if let Some(p) = self.find_inline_ref(n, id) {
                    return Some(p);
                }
            }
        }
        None
    }
    fn find_inline_ref(&self, n: &InlineNode, id: &str) -> Option<usize> {
        if n.kind == InlineKind::FootnoteRef
            && self.editor.session().text_slice(n.content).as_deref() == Some(id)
        {
            return Some(n.range.start);
        }
        n.children.iter().find_map(|c| self.find_inline_ref(c, id))
    }
    /// 应用内跳转统一落点：设置光标 + 滚到可见。只动光标标记与滚动量，
    /// 不编辑文档、不开撤销步（Ctrl+单击跳转不是编辑行为）。
    fn jump_to_offset(&mut self, target: usize) {
        if !self.editor.set_caret(target) {
            return;
        }
        self.window_state.goal_x = None;
        self.scroll_to_caret();
        self.set_ime_area();
        self.request_redraw();
    }
    /// Ctrl+单击脚注引用 → 定义内容起点。命中即消费点击（返回 true），
    /// 未定义时提示但光标保持原位——用户预期是「跳过去」，不是「落光标」。
    pub(crate) fn follow_footnote_ref(&mut self, offset: usize) -> bool {
        let Some(id) = self.footnote_ref_id_at(offset) else {
            return false;
        };
        let def = self.editor.session().footnote_definition(&id);
        match def {
            Some(def) => self.jump_to_offset(def.start),
            None => {
                self.ui_state
                    .chrome
                    .notify_error(t(I18nKey::NoticeFootnoteDefMissing));
                self.request_redraw();
            }
        }
        true
    }
    /// Ctrl+单击定义块末尾 `↩` → 该 id 的首个引用（`↩` 为零宽插入段，锚在块末）。
    pub(crate) fn follow_footnote_back(&mut self, offset: usize) -> bool {
        // 文末无换行时块末命中可能等于 range.end，故对最后一个块补一次回退查找。
        let Some(idx) = self
            .index
            .blocks
            .iter()
            .position(|g| g.range.start <= offset && offset < g.range.end)
            .or_else(|| {
                self.index
                    .blocks
                    .iter()
                    .rposition(|g| g.range.end == offset)
            })
        else {
            return false;
        };
        let (kind, range) = {
            let g = &self.index.blocks[idx];
            (g.kind.clone(), g.range)
        };
        if kind != BlockKind::FootnoteDef {
            return false;
        }
        let text = self.editor.session().text_slice(range).unwrap_or_default();
        // 排版 body 会剥掉末尾单个 `\n`（`↩` 插在 body.len() 处），故块末正文
        // 末尾 = range.end - 1；命中逆映射只可能得到该点或 range.end（文末无换行）。
        // 判 `offset >= body_end` 即命中返回标记，不必再猜可见字符宽度。
        let body_end = range.start + text.strip_suffix('\n').unwrap_or(&text).len();
        if offset < body_end {
            return false;
        }
        let Some(id) = footnote_def_id(&text) else {
            return false;
        };
        let target = self.first_footnote_ref(id);
        match target {
            Some(start) => self.jump_to_offset(start),
            None => {
                self.ui_state
                    .chrome
                    .notify_error(t(I18nKey::NoticeFootnoteRefMissing));
                self.request_redraw();
            }
        }
        true
    }
    /// Ctrl+单击 `[文本](#slug)` → 同文档标题起点。
    /// slug 先按导出口径（`heading_slugs` 去重结果）原样匹配，未命中再按
    /// `heading_slug` 归一化匹配，容忍用户手写 `#Hello World` 这类非导出值。
    pub(crate) fn jump_to_anchor(&mut self, url: &str) {
        let slug = url.trim().trim_start_matches('#');
        let target = {
            let session = self.editor.session();
            let mut starts = Vec::new();
            let mut texts = Vec::new();
            for g in &self.index.blocks {
                if !matches!(
                    g.kind,
                    BlockKind::AtxHeading(_) | BlockKind::SetextHeading(_)
                ) {
                    continue;
                }
                if let Some((_, text)) = session.heading(g.id) {
                    starts.push(g.range.start);
                    texts.push(text);
                }
            }
            let slugs = heading_slugs(texts.iter().map(String::as_str));
            let exact = slugs.iter().position(|s| s == slug);
            exact
                .or_else(|| {
                    let norm = heading_slug(slug);
                    slugs.iter().position(|s| *s == norm)
                })
                .map(|i| starts[i])
        };
        match target {
            Some(start) => self.jump_to_offset(start),
            None => {
                self.ui_state
                    .chrome
                    .notify_error(t(I18nKey::NoticeAnchorMissing));
                self.request_redraw();
            }
        }
    }
    /// 用系统默认程序打开链接：Ctrl+左键与右键菜单「在浏览器中打开」共用此路径。
    /// 协议白名单在此统一校验（不信任文档内容）；`#anchor` 属应用内跳转（另一任务），
    /// 静默忽略，绝不交给系统 shell。失败原因直接写状态栏，不打断编辑。
    pub(crate) fn open_link(&mut self, url: &str) {
        let trimmed = url.trim();
        if trimmed.starts_with('#') {
            return; // 应用内锚点：由后续任务处理，这里不弹提示也不调端口
        }
        // 裸 `www.` 链接在源码里没有协议，打开前补齐（否则被协议白名单拒绝）
        let target = crate::normalize_link_url(trimmed);
        if !crate::url_is_openable(&target) {
            self.ui_state
                .chrome
                .notify_error(tf(I18nKey::NoticeLinkUnsupported, &[&target]));
            self.request_redraw();
            return;
        }
        if let Err(e) = self.ports.url_opener.open_url(&target) {
            self.ui_state
                .chrome
                .notify_error(tf(I18nKey::NoticeLinkFailed, &[&e.to_string()]));
        }
        self.request_redraw();
    }
}
