//! 剪贴板粘贴、图片插入与拖放。

use crate::app::App;
use crate::html::html_to_markdown;
use crate::i18n::{t, tf, Key as I18nKey};
use std::path::Path;
use veil_core::{BlockKind, Range};

impl App {
    /// 粘贴（切片 11/14）：文件列表中的图片优先（资源管理器 Ctrl+C），
    /// 其次 HTML→Markdown，再纯文本；文本皆空时尝试位图：落盘 `<doc>.assets/` 并插入链接。
    /// 草稿（无关联文件）拒绝图片粘贴（无写入基准），文档不变、不置脏。
    pub(crate) fn paste_clipboard(&mut self) {
        // 文件复制在 Windows 上同时附带路径文本，故文件判定必须先于文本分支，
        // 否则粘出来的是路径字符串而不是图片。非图片文件不在此处理，仍走文本分支。
        let images: Vec<_> = self
            .ports
            .clipboard
            .get_files()
            .into_iter()
            .filter(|p| crate::image::is_image_path(p))
            .collect();
        if !images.is_empty() {
            self.insert_image_files(&images);
            return;
        }
        let md = self
            .ports
            .clipboard
            .get_html()
            .map(|h| {
                let mut md = html_to_markdown(&h);
                // 转换结果恒以单个换行收尾；原样插入会在行中凭空断行（B7-3），剥掉这一个
                if md.ends_with('\n') {
                    md.pop();
                }
                md
            })
            .filter(|m| !m.trim().is_empty());
        if let Some(text) = md.or_else(|| self.ports.clipboard.get()) {
            self.insert_paste(&text);
            return;
        }
        let Some(img) = self.ports.clipboard.get_image() else {
            return;
        };
        self.insert_image_data(&img);
    }
    /// 位图插入（切片 14 / 阶段 1 拖拽共用）：落盘 `<doc>.assets/` 并插入 `![](相对路径)`。
    /// 草稿（无关联文件）拒绝（无写入基准），文档不变、不置脏；落盘失败同样保持原样并提示。
    pub(crate) fn insert_image_data(&mut self, img: &crate::image::ImageData) {
        let Some(doc) = self.doc.path.clone() else {
            self.ui_state
                .chrome
                .notify_error(t(I18nKey::NoticeImagePasteNeedsFile));
            eprintln!("图片粘贴需要关联文件（草稿无落盘目录）");
            self.request_redraw();
            return;
        };
        match self.ports.assets.save_pasted_image(&doc, img) {
            Ok(rel) => self.insert_paste(&self.image_paragraph_markup(&rel)),
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(I18nKey::NoticeImageSaveFailed, &[&e.to_string()]));
                eprintln!("图片落盘失败（文档未改动）: {e}");
                self.request_redraw();
            }
        }
    }
    /// 将已经渲染的 Mermaid 位图保存为独立 PNG 快照，再插入相对路径。
    /// 插入前按「源码哈希 + 同源码序号」重新定位当前块：0 个匹配或序号越界
    /// （目标块已被删除/改写）都安全丢弃并提示。
    /// 锚点 = 目标块的结束位置（闭围栏之后），`set_caret` 失败同样不插入。
    /// 先落盘、后移动光标和改正文；草稿或落盘失败时原文与光标均不变，也不回退 URL。
    pub(crate) fn insert_mermaid_snapshot(
        &mut self,
        img: &crate::image::ImageData,
        source_hash: u64,
        occurrence: Option<usize>,
    ) {
        let Some(doc) = self.doc.path.clone() else {
            self.ui_state
                .chrome
                .notify_error(t(I18nKey::NoticeMermaidSnapshotNeedsFile));
            self.request_redraw();
            return;
        };
        let Some(end) = self.mermaid_snapshot_anchor(source_hash, occurrence) else {
            self.ui_state
                .chrome
                .notify_error(t(I18nKey::NoticeMermaidSnapshotStale));
            self.request_redraw();
            return;
        };
        match self.ports.assets.save_pasted_image(&doc, img) {
            Ok(rel) => {
                if !self.editor.set_caret(end) {
                    self.ui_state
                        .chrome
                        .notify_error(t(I18nKey::NoticeMermaidSnapshotStale));
                    self.request_redraw();
                    return;
                }
                self.window_state.goal_x = None;
                self.insert_paste(&self.image_paragraph_markup(&rel));
                self.ui_state.chrome.notice = tf(I18nKey::NoticeMermaidImageInserted, &[&rel]);
            }
            Err(e) => {
                self.ui_state.chrome.notify_error(tf(
                    I18nKey::NoticeMermaidSnapshotSaveFailed,
                    &[&e.to_string()],
                ));
                self.request_redraw();
            }
        }
    }
    /// 在当前索引中按源码哈希定位 Mermaid 块，返回闭围栏之后的插入锚点。
    /// `occurrence` 是请求发起时记录的「同源码块序号」：匹配数 >1 时按序号选目标；
    /// 0 个匹配或序号越界（请求的块已被删除/改写）返回 None。
    /// 没有序号（历史调用）时只在唯一匹配下插入，避免猜测用户意图。
    fn mermaid_snapshot_anchor(
        &self,
        source_hash: u64,
        occurrence: Option<usize>,
    ) -> Option<usize> {
        let mut ends = Vec::new();
        for g in &self.index.blocks {
            let is_mermaid = matches!(
                &g.kind,
                BlockKind::FencedCode(Some(l)) if l.eq_ignore_ascii_case("mermaid")
            ) || g.kind == BlockKind::Mermaid;
            if !is_mermaid {
                continue;
            }
            let hash = self
                .editor
                .session()
                .fenced_code_source(g.id)
                .map(|(_, body)| crate::app::content_hash(body.as_bytes()));
            if hash == Some(source_hash) {
                ends.push(g.range.end);
            }
        }
        match occurrence {
            Some(i) => ends.get(i).copied(),
            None if ends.len() == 1 => ends.first().copied(),
            None => None,
        }
    }
    /// 记录光标所在 Mermaid 块在同源码块中的序号（0-based，按文档顺序）。
    pub(crate) fn mermaid_occurrence_at(&self, off: usize) -> Option<usize> {
        let target = self.index.blocks.iter().find(|g| {
            g.range.start <= off
                && off <= g.range.end
                && (matches!(
                    &g.kind,
                    BlockKind::FencedCode(Some(l)) if l.eq_ignore_ascii_case("mermaid")
                ) || g.kind == BlockKind::Mermaid)
        })?;
        let target_hash = self
            .editor
            .session()
            .fenced_code_source(target.id)
            .map(|(_, body)| crate::app::content_hash(body.as_bytes()))?;
        let mut n = 0;
        for g in &self.index.blocks {
            let is_mermaid = matches!(
                &g.kind,
                BlockKind::FencedCode(Some(l)) if l.eq_ignore_ascii_case("mermaid")
            ) || g.kind == BlockKind::Mermaid;
            if !is_mermaid {
                continue;
            }
            let hash = self
                .editor
                .session()
                .fenced_code_source(g.id)
                .map(|(_, body)| crate::app::content_hash(body.as_bytes()));
            if hash == Some(target_hash) {
                if g.id == target.id {
                    return Some(n);
                }
                n += 1;
            }
        }
        None
    }
    /// 图片文件插入（剪贴板文件列表）：与拖入同一条路径——解码 → 落盘 assets → 独占段插入。
    /// 多个图片文件按顺序各成一段；草稿/落盘失败语义由 `insert_image_data` 统一处理。
    fn insert_image_files(&mut self, paths: &[std::path::PathBuf]) {
        for path in paths {
            match self.ports.images.load(path) {
                Ok(img) => self.insert_image_data(&img),
                Err(e) => {
                    self.ui_state
                        .chrome
                        .notify_error(tf(I18nKey::NoticeImageReadFailed, &[&e.to_string()]));
                    eprintln!("图片读取失败（文档未改动）{}: {e}", path.display());
                    self.request_redraw();
                }
            }
        }
    }
    /// 插入图片入口（2f）：菜单「插入图片」→ 系统对话框选图 → 插入相对路径链接。
    /// 草稿（无关联文件）拒绝（无相对路径基准）；非图片扩展名拒绝；取消无副作用。
    pub(crate) fn insert_image_via_dialog(&mut self) {
        let Some(doc) = self.doc.path.clone() else {
            self.ui_state
                .chrome
                .notify_error(t(I18nKey::NoticeInsertImageNeedsFile));
            self.request_redraw();
            return;
        };
        let Some(img) = self.ports.dialogs.open_image() else {
            return;
        };
        if !crate::image::is_image_path(&img) {
            self.ui_state
                .chrome
                .notify_error(t(I18nKey::NoticeUnsupportedImage));
            self.request_redraw();
            return;
        }
        let target = image_link_target(&doc, &img);
        self.insert_paste(&self.image_paragraph_markup(&target));
    }
    /// 拖拽悬停（阶段 1）：记录文件名供绘制落点提示；离开窗口（None）清空。
    pub(crate) fn hover_file(&mut self, path: Option<std::path::PathBuf>) {
        self.input_state.drop_file = path;
        self.request_redraw();
    }
    /// 拖放文件（阶段 1）：图片解码后插入落点；其余文件按文档打开。
    /// 落点 = 拖拽期间的鼠标位置（未命中正文时沿用当前光标）。
    pub(crate) fn drop_file(&mut self, path: std::path::PathBuf) {
        self.input_state.drop_file = None;
        if self.ui_state.modal.is_some() {
            return; // 模态独占：拖放不改变文档，也不叠加打开意图
        }
        // 拖放是文档级动作：先收起浮层/菜单，避免编辑与浮层共存
        self.close_quick();
        self.close_search();
        self.ui_state.chrome.close();
        if !crate::image::is_image_path(&path) {
            self.open_path(path);
            return;
        }
        self.point_caret(false); // 图片插入点 = 鼠标落点
        match self.ports.images.load(&path) {
            Ok(img) => self.insert_image_data(&img),
            Err(e) => {
                self.ui_state
                    .chrome
                    .notify_error(tf(I18nKey::NoticeImageReadFailed, &[&e.to_string()]));
                eprintln!("图片读取失败（文档未改动）{}: {e}", path.display());
                self.request_redraw();
            }
        }
    }
    /// 粘贴文本/图片链接：有选区则替换，单次撤销事务；空串不产生编辑。
    pub(crate) fn insert_paste(&mut self, text: &str) {
        if let Some(dirty) = self.editor.paste(text) {
            self.window_state.goal_x = None;
            self.after_edit(dirty);
        }
    }
    /// Typora 式「图片独占一段」：根据光标/选区起点与周围文本的关系，
    /// 构建 `![](path)` 前后的换行，让图片 markdown 自成段落。
    /// - 光标在行首/文档头：前缀空
    /// - 光标在行尾/文档尾：后缀空
    /// - 有选区：以选区起点为插入基准（选区整体被替换）
    fn image_paragraph_markup(&self, path: &str) -> String {
        let session = self.editor.session();
        let text_len = session.text_len();
        let caret = self.editor.caret();
        let start = self.editor.selection().map(|s| s.start).unwrap_or(caret);
        // 换行沿用文档风格：CRLF 文档里插入 LF 会混入两种换行（源码真值不变量）。
        let eol = self.editor.line_ending();

        // 行首判定：光标前一字节是 \n，或就在文档开头（CRLF 的前一字节同样是 \n）
        let at_line_start = start == 0
            || session
                .text_slice(Range::new(start - 1, start))
                .map(|s| s == "\n")
                .unwrap_or(false);
        let prefix = if at_line_start { "" } else { eol };

        // 行尾判定：光标后是 \n、是 CRLF 的 \r\n，或就在文档末尾。
        // 逐字节判断，不取固定 2 字节窗口：窗口会切在多字节字符中间，
        // `text_slice` 返回 None 会把同行的中文/emoji 误判为行中而多插换行。
        let byte_at = |i: usize| -> Option<u8> {
            session
                .text_slice(Range::new(i, (i + 1).min(text_len)))
                .and_then(|s| s.as_bytes().first().copied())
        };
        let at_line_end = start >= text_len
            || match byte_at(start) {
                Some(b'\n') => true,
                Some(b'\r') => byte_at(start + 1) == Some(b'\n'),
                _ => false,
            };
        let suffix = if at_line_end { "" } else { eol };

        format!("{prefix}![]({path}){suffix}")
    }
}

/// 图片链接目标（2f）：文档目录内取相对路径，目录外取绝对路径；
/// 统一 / 分隔符（Markdown 链接语义），含空格加 <> 定界。
fn image_link_target(doc: &Path, img: &Path) -> String {
    let base = doc.parent().unwrap_or_else(|| Path::new(""));
    let rel = img.strip_prefix(base).unwrap_or(img);
    let s = rel.to_string_lossy().replace('\\', "/");
    if s.contains(' ') {
        format!("<{s}>")
    } else {
        s
    }
}
