//! 文档生命周期：打开/另存/保存（含冲突备份与原子落盘）、自动保存调度、
//! 外部变更轮询与标题派生。纯策略与 IO 编排，绘制与交互不在此文件。

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use veil_core::{HtmlTag, InlineKind, InlineNode};

use crate::app::{
    ActiveModal, App, ErrorPurpose, FileEvent, FileStore, ModalPurpose, PendingIntent, StartupError,
};
use crate::chrome::path_label;
use crate::docio::{decode, encode};
use crate::editor::Editor;
use crate::error::UiError;
use crate::i18n::{clip_error, t, tf, Key};
use crate::mermaid_renderer::{MermaidImage, MermaidRenderer};
use crate::view::modal;

use super::{recovery, session, ExternalState};

/// 恢复写盘失败后的退避间隔（0b）：磁盘写失败多为持续状态，5s 重试避免忙轮询。
pub(crate) const RECOVERY_RETRY: Duration = Duration::from_secs(5);

/// 保存来源：自动保存绝不覆盖外部修改，手工保存经备份后允许覆盖。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SaveKind {
    Manual,
    Auto,
}

use super::history;

mod autosave;
mod dialog;
mod export;
mod open;
mod save;
mod title;
mod watch;
