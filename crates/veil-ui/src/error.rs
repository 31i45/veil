//! 视图层类型化错误：所有跨端口/跨模块失败统一收敛到 [`UiError`]。
//!
//! 设计约束（阶段二·分层类型化错误）：
//! - 字段结构化：路径、操作种类、原因枚举、底层错误源，而不是每个变体包一个 `String`；
//! - 用户可见文本与迁移前的 `String` 错误**逐字一致**：`Display` 复用既有 `i18n`
//!   词条与格式串组合，不新增也不改动任何文案；
//! - 底层 `std::io::Error` / `FromUtf8Error` 通过 [`std::error::Error::source`] 保留，
//!   跨层传播只经 `From` / 显式 `match`，不吞掉原始原因。
//!
//! 仅当端口替身或第三方库只能提供不透明诊断文本时，才用 [`UiError::stub`]
//! （`OpaqueOrigin::Stub` / `ThirdParty`）作为兜底；产品路径优先使用结构化变体。

use std::fmt;
use std::path::PathBuf;

use crate::i18n::{t, tf, Key};

/// 视图层统一错误。
#[derive(Debug)]
pub enum UiError {
    /// 文件系统 IO 失败（读/写/建目录/改名/删除/监听挂载）。
    Io(IoError),
    /// 配置目录/数据目录未提供（实现未注入路径）。
    MissingLocation(Location),
    /// 文本不是合法 UTF-8（文档正文或配置）。
    NotUtf8(TextTarget),
    /// 崩溃恢复文件结构损坏（仅内部诊断使用）。
    Recovery(RecoveryError),
    /// 版本快照存储失败。
    Snapshot(SnapshotError),
    /// 文件监听不可用。
    Watch(WatchError),
    /// 用系统默认程序打开链接失败。
    Link(LinkError),
    /// 文档导出失败。
    Export(ExportError),
    /// 文档内图片加载/解码失败。
    Image(ImageError),
    /// 公式渲染失败。
    Math(MathError),
    /// Mermaid 渲染失败。
    Mermaid(MermaidError),
    /// 冲突副本文件名已耗尽（无法再避让）。
    ConflictNameExhausted,
    /// 事件循环/启动阶段失败。
    Platform(PlatformError),
    /// 无法结构化的兜底诊断（替身端口或第三方库原文）。
    Opaque {
        origin: OpaqueOrigin,
        detail: String,
    },
}

/// IO 操作种类：决定 `Display` 复用的既有 i18n 模板。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IoOp {
    /// 仅输出底层原因（如 `Fs::load` 的 `e.to_string()`）。
    Plain,
    /// `{path}: {source}`（配置/恢复/会话读取）。
    PathPrefixed,
    /// `error.io_write_file`：`{}（写入 {}）`。
    WriteFile,
    /// `error.io_create_dir`：`{}（创建 {}）`。
    CreateDir,
    /// `error.snapshot_dir_create`：`创建快照目录失败: {}`。
    SnapshotDirCreate,
    /// `error.snapshot_read`：`快照不存在或不可读（{}）: {}`。
    SnapshotRead,
    /// `error.snapshot_delete`：`删除快照失败（{}）: {}`。
    SnapshotDelete,
    /// `error.history_clear`：`清空历史失败: {}`。
    HistoryClear,
    /// `error.snapshot_migrate`：`迁移快照失败: {}`。
    SnapshotMigrate,
    /// `error.watch_path`：`{}（监听 {}）`。
    WatchPath,
}

/// 带操作上下文与底层错误源的 IO 失败。
#[derive(Debug)]
pub struct IoError {
    pub op: IoOp,
    /// 操作对象；`Display` 需要的模板会使用它。
    pub path: Option<PathBuf>,
    pub source: std::io::Error,
}

/// 缺失的可写位置。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    /// `error.no_config_dir`
    ConfigDir,
    /// `error.no_data_dir`
    DataDir,
}

/// 编码失败的文本域。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextTarget {
    /// `error.not_utf8`
    Document,
    /// `error.config_not_utf8`
    Config,
}

/// 恢复文件的结构化损坏原因（逐字对齐迁移前文案）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryError {
    /// 非恢复文件（魔数不符）
    BadMagic,
    /// bom 字段非法
    BadBom,
    /// `{name} 字段非法`
    BadField { name: &'static str },
    /// checksum 字段非法
    BadChecksumField,
    /// path_len 溢出
    PathLenOverflow,
    /// 路径字节不完整
    TruncatedPath,
    /// 路径后缺换行
    MissingPathNewline,
    /// 内容长度不符（声明 N，实际 M，可能被截断）
    ContentLengthMismatch { declared: usize, actual: usize },
    /// 内容校验失败（可能损坏）
    ChecksumMismatch,
    /// 路径非 UTF-8
    PathNotUtf8,
    /// 内容非 UTF-8
    ContentNotUtf8,
    /// 头部行不完整
    IncompleteHeader,
}

/// 版本快照存储的非 IO 失败。
#[derive(Clone, Debug)]
pub enum SnapshotError {
    /// 写快照失败，`cause` 为底层原子写错误（保留嵌套可读原因）。
    Write { cause: Box<UiError> },
    /// 快照元数据校验失败（文件已损坏）。
    MetaMismatch,
    /// 快照不是有效 UTF-8。
    NotUtf8 { source: std::string::FromUtf8Error },
    /// 时间戳读取失败（系统时钟早于 Unix 纪元）。
    Clock { detail: String },
}

/// 文件监听失败。
#[derive(Clone, Debug)]
pub enum WatchError {
    /// 文件监听初始化失败。
    Init,
    /// 监听目录挂载失败；`detail` 为 notify 的可读诊断。
    Path { dir: PathBuf, detail: String },
}

/// 链接打开失败。
#[derive(Clone, Debug)]
pub enum LinkError {
    /// 不支持的链接协议。
    Protocol { url: String },
    /// `ShellExecuteW` 返回错误码区间。
    ShellExecute { code: isize },
    /// 当前平台不支持打开链接。
    Unsupported,
}

/// 导出失败。
#[derive(Clone, Debug)]
pub enum ExportError {
    /// 文档还没有保存位置，无法导出。
    DraftNoPath,
    /// 数学字体不可用（导出器无法初始化）。
    FontUnavailable,
    /// 底层存储写入失败（原样传播）。
    Store(Box<UiError>),
}

/// 图片处理阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImageStage {
    /// 读取文件失败。
    Read,
    /// 解码/格式校验失败。
    Decode,
    /// 编码/写出图片失败。
    Encode,
    /// 远程抓取失败。
    Remote,
}

/// 图片加载/解码失败：阶段 + 可读诊断。
#[derive(Clone, Debug)]
pub struct ImageError {
    pub stage: ImageStage,
    pub detail: String,
}

/// 公式渲染阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MathStage {
    /// 数学字体不可用。
    FontUnavailable,
    /// TeX 解析失败。
    Parse,
    /// 排版失败。
    Layout,
    /// 光栅化失败。
    Raster,
    /// PNG 解码失败。
    PngDecode,
}

/// 公式渲染失败：阶段 + 可读诊断。
#[derive(Clone, Debug)]
pub struct MathError {
    pub stage: MathStage,
    pub detail: String,
}

/// Mermaid 渲染阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MermaidStage {
    /// JS 引擎/脚本初始化失败。
    Init,
    /// JS 执行或结果探测失败。
    Exec,
    /// 渲染超时。
    Timeout,
    /// SVG 解析失败。
    SvgParse,
    /// 位图尺寸/分配失败。
    Size,
    /// 渲染工作线程失败。
    Worker,
    /// 引擎未就绪/渲染停滞。
    NotReady,
    /// Mermaid 源码本身导致的错误（JS 异常文本）。
    Source,
    /// 实现不支持该调用。
    Unsupported,
}

/// Mermaid 渲染失败：阶段 + 可读诊断。
#[derive(Clone, Debug)]
pub struct MermaidError {
    pub stage: MermaidStage,
    pub detail: String,
}

/// 平台事件循环/启动阶段失败。
#[derive(Clone, Debug)]
pub enum PlatformError {
    /// 创建事件循环或请求线程失败。
    EventLoopCreate { detail: String },
    /// 事件循环运行失败。
    EventLoopRun { detail: String },
    /// 启动阶段已本地化的失败文本（如首窗创建失败）。
    Startup { detail: String },
}

/// 兜底诊断的来源。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OpaqueOrigin {
    /// headless 替身/门面端口。
    Stub,
    /// 第三方库原文。
    ThirdParty,
}

impl UiError {
    /// 构造带路径与底层错误源的 IO 失败。
    pub fn io(op: IoOp, path: Option<PathBuf>, source: std::io::Error) -> Self {
        Self::Io(IoError { op, path, source })
    }

    /// `{path}: {source}` 形态的读取失败。
    pub fn io_path(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::PathPrefixed, Some(path.into()), source)
    }

    /// 仅输出底层原因的失败。
    pub fn io_plain(source: std::io::Error) -> Self {
        Self::io(IoOp::Plain, None, source)
    }

    /// 写入文件失败（`error.io_write_file`）。
    pub fn io_write(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::WriteFile, Some(path.into()), source)
    }

    /// 创建目录失败（`error.io_create_dir`）。
    pub fn io_create_dir(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::CreateDir, Some(path.into()), source)
    }

    /// 快照目录创建失败。
    pub fn snapshot_dir_create(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::SnapshotDirCreate, Some(path.into()), source)
    }

    /// 快照读取失败。
    pub fn snapshot_read(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::SnapshotRead, Some(path.into()), source)
    }

    /// 快照删除失败。
    pub fn snapshot_delete(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::io(IoOp::SnapshotDelete, Some(path.into()), source)
    }

    /// 清空历史失败。
    pub fn history_clear(source: std::io::Error) -> Self {
        Self::io(IoOp::HistoryClear, None, source)
    }

    /// 迁移快照失败。
    pub fn snapshot_migrate(source: std::io::Error) -> Self {
        Self::io(IoOp::SnapshotMigrate, None, source)
    }

    /// 监听目录失败。
    pub fn watch_path(dir: impl Into<PathBuf>, detail: impl Into<String>) -> Self {
        Self::Watch(WatchError::Path {
            dir: dir.into(),
            detail: detail.into(),
        })
    }

    /// 缺失配置/数据目录。
    pub fn missing_location(location: Location) -> Self {
        Self::MissingLocation(location)
    }

    /// 文本编码失败。
    pub fn not_utf8(target: TextTarget) -> Self {
        Self::NotUtf8(target)
    }

    /// 恢复文件结构损坏。
    pub fn recovery(reason: RecoveryError) -> Self {
        Self::Recovery(reason)
    }

    /// 快照写入失败（包装底层原子写错误，保留嵌套文案）。
    pub fn snapshot_write(cause: UiError) -> Self {
        Self::Snapshot(SnapshotError::Write {
            cause: Box::new(cause),
        })
    }

    /// 快照元数据校验失败。
    pub fn snapshot_meta() -> Self {
        Self::Snapshot(SnapshotError::MetaMismatch)
    }

    /// 快照内容非 UTF-8。
    pub fn snapshot_not_utf8(source: std::string::FromUtf8Error) -> Self {
        Self::Snapshot(SnapshotError::NotUtf8 { source })
    }

    /// 快照时间戳读取失败。
    pub fn snapshot_clock(detail: impl Into<String>) -> Self {
        Self::Snapshot(SnapshotError::Clock {
            detail: detail.into(),
        })
    }

    /// 导出目标缺失。
    pub fn export_draft_no_path() -> Self {
        Self::Export(ExportError::DraftNoPath)
    }

    /// 导出器字体不可用。
    pub fn export_font_unavailable() -> Self {
        Self::Export(ExportError::FontUnavailable)
    }

    /// 导出时底层存储失败（原样传播）。
    pub fn export_store(cause: UiError) -> Self {
        Self::Export(ExportError::Store(Box::new(cause)))
    }

    /// 图片加载/解码失败。
    pub fn image(stage: ImageStage, detail: impl Into<String>) -> Self {
        Self::Image(ImageError {
            stage,
            detail: detail.into(),
        })
    }

    /// 公式渲染失败。
    pub fn math(stage: MathStage, detail: impl Into<String>) -> Self {
        Self::Math(MathError {
            stage,
            detail: detail.into(),
        })
    }

    /// Mermaid 渲染失败。
    pub fn mermaid(stage: MermaidStage, detail: impl Into<String>) -> Self {
        Self::Mermaid(MermaidError {
            stage,
            detail: detail.into(),
        })
    }

    /// 冲突副本名耗尽。
    pub fn conflict_name_exhausted() -> Self {
        Self::ConflictNameExhausted
    }

    /// 创建事件循环失败。
    pub fn event_loop_create(detail: impl Into<String>) -> Self {
        Self::Platform(PlatformError::EventLoopCreate {
            detail: detail.into(),
        })
    }

    /// 事件循环运行失败。
    pub fn event_loop_run(detail: impl Into<String>) -> Self {
        Self::Platform(PlatformError::EventLoopRun {
            detail: detail.into(),
        })
    }

    /// 启动阶段已本地化的失败文本。
    pub fn startup(detail: impl Into<String>) -> Self {
        Self::Platform(PlatformError::Startup {
            detail: detail.into(),
        })
    }

    /// 替身/门面端口的兜底诊断（仅用于 headless 测试门面与第三方不透明文本）。
    pub fn stub(detail: impl Into<String>) -> Self {
        Self::Opaque {
            origin: OpaqueOrigin::Stub,
            detail: detail.into(),
        }
    }

    /// 第三方库原文诊断。
    pub fn third_party(detail: impl Into<String>) -> Self {
        Self::Opaque {
            origin: OpaqueOrigin::ThirdParty,
            detail: detail.into(),
        }
    }
}

fn display_path(path: &Option<PathBuf>) -> String {
    path.as_ref()
        .map(|p| p.display().to_string())
        .unwrap_or_default()
}

impl fmt::Display for IoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = display_path(&self.path);
        let source = self.source.to_string();
        match self.op {
            IoOp::Plain => write!(f, "{source}"),
            IoOp::PathPrefixed => write!(f, "{path}: {source}"),
            IoOp::WriteFile => write!(f, "{}", tf(Key::ErrIoWriteFile, &[&source, &path])),
            IoOp::CreateDir => write!(f, "{}", tf(Key::ErrIoCreateDir, &[&source, &path])),
            IoOp::SnapshotDirCreate => {
                write!(f, "{}", tf(Key::ErrSnapshotDirCreate, &[&source]))
            }
            IoOp::SnapshotRead => write!(f, "{}", tf(Key::ErrSnapshotRead, &[&path, &source])),
            IoOp::SnapshotDelete => {
                write!(f, "{}", tf(Key::ErrSnapshotDelete, &[&path, &source]))
            }
            IoOp::HistoryClear => write!(f, "{}", tf(Key::ErrHistoryClear, &[&source])),
            IoOp::SnapshotMigrate => write!(f, "{}", tf(Key::ErrSnapshotMigrate, &[&source])),
            IoOp::WatchPath => write!(f, "{}", tf(Key::ErrWatchPath, &[&source, &path])),
        }
    }
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecoveryError::BadMagic => f.write_str("非恢复文件（魔数不符）"),
            RecoveryError::BadBom => f.write_str("bom 字段非法"),
            RecoveryError::BadField { name } => write!(f, "{name} 字段非法"),
            RecoveryError::BadChecksumField => f.write_str("checksum 字段非法"),
            RecoveryError::PathLenOverflow => f.write_str("path_len 溢出"),
            RecoveryError::TruncatedPath => f.write_str("路径字节不完整"),
            RecoveryError::MissingPathNewline => f.write_str("路径后缺换行"),
            RecoveryError::ContentLengthMismatch { declared, actual } => write!(
                f,
                "内容长度不符（声明 {declared}，实际 {actual}，可能被截断）"
            ),
            RecoveryError::ChecksumMismatch => f.write_str("内容校验失败（可能损坏）"),
            RecoveryError::PathNotUtf8 => f.write_str("路径非 UTF-8"),
            RecoveryError::ContentNotUtf8 => f.write_str("内容非 UTF-8"),
            RecoveryError::IncompleteHeader => f.write_str("头部行不完整"),
        }
    }
}

impl fmt::Display for SnapshotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SnapshotError::Write { cause } => {
                write!(f, "{}", tf(Key::ErrSnapshotWrite, &[&cause.to_string()]))
            }
            SnapshotError::MetaMismatch => f.write_str(t(Key::ErrSnapshotMeta)),
            SnapshotError::NotUtf8 { source } => {
                write!(f, "{}", tf(Key::ErrSnapshotUtf8, &[&source.to_string()]))
            }
            SnapshotError::Clock { detail } => f.write_str(detail),
        }
    }
}

impl fmt::Display for WatchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WatchError::Init => f.write_str(t(Key::ErrWatchInit)),
            WatchError::Path { dir, detail } => {
                write!(
                    f,
                    "{}",
                    tf(Key::ErrWatchPath, &[detail, &dir.display().to_string()])
                )
            }
        }
    }
}

impl fmt::Display for LinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            LinkError::Protocol { url } => {
                write!(f, "{}", tf(Key::ErrShellProtocol, &[url]))
            }
            LinkError::ShellExecute { code } => {
                write!(f, "{}", tf(Key::ErrShellExecute, &[&code.to_string()]))
            }
            LinkError::Unsupported => f.write_str(t(Key::ErrUrlUnsupported)),
        }
    }
}

impl fmt::Display for ExportError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExportError::DraftNoPath => f.write_str(t(Key::ErrExportDraftNoPath)),
            ExportError::FontUnavailable => f.write_str(t(Key::ErrMathFontUnavailable)),
            ExportError::Store(cause) => write!(f, "{cause}"),
        }
    }
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl fmt::Display for MathError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.stage {
            MathStage::FontUnavailable => f.write_str(t(Key::ErrMathFontUnavailable)),
            _ => f.write_str(&self.detail),
        }
    }
}

impl fmt::Display for MermaidError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::EventLoopCreate { detail } => {
                write!(f, "{}", tf(Key::ErrEventLoopCreate, &[detail]))
            }
            PlatformError::EventLoopRun { detail } => {
                write!(f, "{}", tf(Key::ErrEventLoopRun, &[detail]))
            }
            PlatformError::Startup { detail } => f.write_str(detail),
        }
    }
}

impl fmt::Display for UiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            UiError::Io(e) => write!(f, "{e}"),
            UiError::MissingLocation(loc) => f.write_str(match loc {
                Location::ConfigDir => t(Key::ErrNoConfigDir),
                Location::DataDir => t(Key::ErrNoDataDir),
            }),
            UiError::NotUtf8(target) => f.write_str(match target {
                TextTarget::Document => t(Key::ErrNotUtf8),
                TextTarget::Config => t(Key::ErrConfigNotUtf8),
            }),
            UiError::Recovery(e) => write!(f, "{e}"),
            UiError::Snapshot(e) => write!(f, "{e}"),
            UiError::Watch(e) => write!(f, "{e}"),
            UiError::Link(e) => write!(f, "{e}"),
            UiError::Export(e) => write!(f, "{e}"),
            UiError::Image(e) => write!(f, "{e}"),
            UiError::Math(e) => write!(f, "{e}"),
            UiError::Mermaid(e) => write!(f, "{e}"),
            UiError::ConflictNameExhausted => f.write_str(t(Key::NoticeConflictNameExhausted)),
            UiError::Platform(e) => write!(f, "{e}"),
            UiError::Opaque { detail, .. } => f.write_str(detail),
        }
    }
}

impl Clone for UiError {
    /// 克隆时重建 `io::Error`（保留 `kind` 与可读文本），供测试替身复用错误。
    fn clone(&self) -> Self {
        match self {
            UiError::Io(e) => UiError::Io(IoError {
                op: e.op,
                path: e.path.clone(),
                source: std::io::Error::new(e.source.kind(), e.source.to_string()),
            }),
            UiError::MissingLocation(loc) => UiError::MissingLocation(*loc),
            UiError::NotUtf8(target) => UiError::NotUtf8(*target),
            UiError::Recovery(reason) => UiError::Recovery(*reason),
            UiError::Snapshot(SnapshotError::Write { cause }) => {
                UiError::Snapshot(SnapshotError::Write {
                    cause: Box::new(cause.as_ref().clone()),
                })
            }
            UiError::Snapshot(SnapshotError::MetaMismatch) => {
                UiError::Snapshot(SnapshotError::MetaMismatch)
            }
            UiError::Snapshot(SnapshotError::NotUtf8 { source }) => {
                let bytes = source.as_bytes().to_vec();
                UiError::Snapshot(SnapshotError::NotUtf8 {
                    source: String::from_utf8(bytes).unwrap_err(),
                })
            }
            UiError::Snapshot(SnapshotError::Clock { detail }) => {
                UiError::Snapshot(SnapshotError::Clock {
                    detail: detail.clone(),
                })
            }
            UiError::Watch(WatchError::Init) => UiError::Watch(WatchError::Init),
            UiError::Watch(WatchError::Path { dir, detail }) => UiError::Watch(WatchError::Path {
                dir: dir.clone(),
                detail: detail.clone(),
            }),
            UiError::Link(e) => UiError::Link(e.clone()),
            UiError::Export(ExportError::DraftNoPath) => UiError::Export(ExportError::DraftNoPath),
            UiError::Export(ExportError::FontUnavailable) => {
                UiError::Export(ExportError::FontUnavailable)
            }
            UiError::Export(ExportError::Store(cause)) => {
                UiError::Export(ExportError::Store(Box::new(cause.as_ref().clone())))
            }
            UiError::Image(e) => UiError::Image(ImageError {
                stage: e.stage,
                detail: e.detail.clone(),
            }),
            UiError::Math(e) => UiError::Math(MathError {
                stage: e.stage,
                detail: e.detail.clone(),
            }),
            UiError::Mermaid(e) => UiError::Mermaid(MermaidError {
                stage: e.stage,
                detail: e.detail.clone(),
            }),
            UiError::ConflictNameExhausted => UiError::ConflictNameExhausted,
            UiError::Platform(e) => UiError::Platform(e.clone()),
            UiError::Opaque { origin, detail } => UiError::Opaque {
                origin: *origin,
                detail: detail.clone(),
            },
        }
    }
}

impl std::error::Error for UiError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            UiError::Io(e) => Some(&e.source),
            UiError::Snapshot(SnapshotError::Write { cause }) => Some(cause.as_ref()),
            UiError::Snapshot(SnapshotError::NotUtf8 { source }) => Some(source),
            UiError::Export(ExportError::Store(cause)) => Some(cause.as_ref()),
            _ => None,
        }
    }
}

/// 视图层统一结果。
pub type UiResult<T> = std::result::Result<T, UiError>;
