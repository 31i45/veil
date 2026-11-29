//! 编辑器交互策略核心：光标（mark）、IME preedit 视图态、文档级意图应用。
//! 纯逻辑、零 GUI 依赖；像素级命中与坐标换算属 layout 层（机制与策略分离，INSTANCE §0）。

use crate::editor_helpers::{
    dedent_prefix_len, detect_line_ending, indent_prefix, line_index, line_starts, list_marker,
    word_left, word_right, word_run, IndentPlan, INDENT,
};
use veil_core::{
    emphasis_spans, Bias, BlockId, BlockKind, Edit, InlineKind, MarkId, Range, Session,
};

/// 文档级意图（input 层翻译产出；视觉行内移动/点击由 shell 经 layout 直接换算偏移，
/// 不走这里）。preedit 激活期间一切意图被忽略——组合期按键归 IME 所有。
/// `Select*` 为扩选（anchor 不动、caret 移动），视觉行扩选由 shell 走 `set_caret_extend`。
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Intent {
    InsertText(String),
    DeleteBackward,
    DeleteForward,
    Newline,
    MoveLeft,
    MoveRight,
    MoveDocStart,
    MoveDocEnd,
    SelectLeft,
    SelectRight,
    /// Ctrl+←/→：按词移动（字母数字/下划线 + CJK 表意字为一个词，换行是硬边界）。
    WordLeft,
    WordRight,
    /// Ctrl+Shift+←/→：按词扩选（anchor 不动）。
    SelectWordLeft,
    SelectWordRight,
    SelectDocStart,
    SelectDocEnd,
    /// 全选（Ctrl+A）：anchor 落文首、caret 落文末，随后输入即整体替换。
    SelectAll,
    /// 缩进（Tab）：无选区插 4 空格；有选区对触及的每行加 4 空格（空行跳过）。
    Indent,
    /// 反缩进（Shift+Tab）：删除行首至多 4 个空格或 1 个制表符，绝不删非空白字符。
    Dedent,
    /// 行内格式切换（3c-1）：有选区包裹/解包裹 marker（`**`/`*` 等）；空选区插入
    /// 标记对、光标居中，光标恰在标记对中时删除标记对（连按两次取消）。
    ToggleWrap(&'static str),
    /// 插入链接（3c-1）：选区作链接文本 `[sel]()`、光标入括号；空选区 `[]()`、光标入方括号。
    InsertLink,
    /// Alt+↑/↓：选区覆盖的行（无选区则当前行）整体上/下移一行；单撤销步，光标随行移动。
    MoveLineUp,
    MoveLineDown,
    /// Shift+Alt+↑/↓：选区覆盖的行（无选区则当前行）整体复制到上/下一行位置；
    /// 原行保留；up 时新块插在原块之前（光标跳到新块首行），down 时插在原块之后。
    /// 边界：up 时首行上为空操作；down 时末行下可插（不同于 MoveLine）。单撤销步、CRLF 原样保留。
    DuplicateLineUp,
    DuplicateLineDown,
    /// Ctrl+Backspace / Ctrl+Delete：按词删除。词边界复用 Ctrl+←/→（`word_left`/`word_right`），
    /// 遇换行即停（不跨段落边界）。
    DeleteWordBackward,
    DeleteWordForward,
    Undo,
    Redo,
}

/// IME 组合中状态：纯视图装饰，不进入 Session 文本与撤销栈（INSTANCE §3 注解不持久化的同族约束）。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Preedit {
    pub text: String,
    /// 组合串内光标字节区间（winit `Ime::Preedit` 原样透传）。
    pub cursor: Option<(usize, usize)>,
}

pub struct Editor {
    session: Session,
    /// bias Right：在光标处插入文本后光标停在插入物之后（ADR-003 规则表）。
    caret: MarkId,
    /// bias Left：选区锚点。与 caret 重合即坍缩（无选区）。
    anchor: MarkId,
    preedit: Option<Preedit>,
    /// 自上次 mark_saved 以来文档内容是否被修改（v0：光标移动不置脏；
    /// 撤销/重做总置脏，即使内容回到保存点——记事本同语义）。
    dirty: bool,
    /// 文档换行风格（首个换行序列决定）。编辑插入新行时沿用，避免在 CRLF
    /// 文档里混入 LF 而构成隐式规范化（阶段 2 源码真值不变量）。
    line_ending: &'static str,
}

impl Editor {
    /// 默认构造（无自定义 Callout 配置）：测试与不需要配置的调用方使用。
    #[allow(dead_code)] // 仅 cfg(test) 与无配置调用方使用；生产路径走 new_with_callouts
    pub fn new(text: &str) -> Self {
        Self::new_with_callouts(text, &veil_core::CalloutRegistry::default())
    }

    /// 带自定义 Callout 配置的构造：解析期据此把 `> [!NAME]` 分类为 Callout。
    /// 配置只影响块种类，不影响字节（往返仍恒等）。
    pub fn new_with_callouts(text: &str, callouts: &veil_core::CalloutRegistry) -> Self {
        // 源码真值：打开文档不得改写其字节。`[TOC]` 标记原样保留在文档里，
        // 源码模式因此能看到原始标记（DEF-T05-001），也不会静默写回磁盘。
        let mut session = Session::open_with_callouts(text, callouts);
        let caret = session
            .create_mark(0, Bias::Right)
            .expect("空文档 offset 0 恒合法");
        let anchor = session
            .create_mark(0, Bias::Left)
            .expect("空文档 offset 0 恒合法");
        Editor {
            session,
            caret,
            anchor,
            preedit: None,
            dirty: false,
            line_ending: detect_line_ending(text),
        }
    }

    /// 自上次 `mark_saved` 以来内容是否被修改（保存与标题脏标的判定依据）。
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    /// 恢复场景专用（0b）：崩溃恢复的内容相对磁盘基线是「未保存修改」，打开即标脏。
    /// 正常编辑路径不得调用（脏标只能由内容编辑置位、mark_saved 清除）。
    pub(crate) fn set_dirty(&mut self, dirty: bool) {
        self.dirty = dirty;
    }

    /// 保存成功后由调用方（shell）置回干净态。
    pub fn mark_saved(&mut self) {
        self.dirty = false;
    }

    pub fn session(&self) -> &Session {
        &self.session
    }

    /// 断开撤销分组（最小门面）：鼠标落光标/划选前由交互层调用，
    /// 与键盘移动/扩选路径的断组对齐（VS Code 语义）。
    pub(crate) fn break_undo_group(&mut self) {
        self.session.break_undo_group();
    }

    pub fn caret(&self) -> usize {
        // mark 在 Editor 生命周期内恒存在（仅 remove+create 瞬时不重叠）
        self.session
            .mark_offset(self.caret)
            .expect("caret mark 不被外部移除")
    }

    /// 文档换行风格（首个换行序列决定；全文编辑插入新行沿用，避免混入另一种换行）。
    pub(crate) fn line_ending(&self) -> &'static str {
        self.line_ending
    }
}

impl Editor {
    /// 复制：选中文本（无选区 None）。纯读取，不动文档与选区。
    pub fn copy(&self) -> Option<String> {
        self.session.text_slice(self.selection()?)
    }

    /// 剪切：返回选中文本并删除选区（复用 DeleteBackward 的选区语义，单撤销步）。
    /// 无选区/IME 组合期 None（Typora 行为：无选区剪切不动文档）。
    pub fn cut(&mut self) -> Option<(String, Vec<BlockId>)> {
        let text = self.copy()?;
        let dirty = self.apply(Intent::DeleteBackward)?;
        Some((text, dirty))
    }

    /// 粘贴：插入文本（有选区则替换，InsertText 语义）。空串/组合期 None。
    pub fn paste(&mut self, text: &str) -> Option<Vec<BlockId>> {
        if text.is_empty() {
            return None;
        }
        self.apply(Intent::InsertText(text.to_string()))
    }
}

mod apply;
mod caret;
mod edit_ops;
mod ime;
