//! 编排层与机制层（platform）的类型化错误。
//!
//! 设计约束（阶段二·第二半）：
//! - 每个机制子模块拥有自己的错误枚举（CLI / IPC / 关联 / HTTP / 图片 / PDF /
//!   版面媒体 / 打印 / 崩溃取证 / QA 门面），字段结构化：路径、URL 片段、状态码、
//!   错误码、操作种类与底层 `io::Error` / `veil_ui::UiError` 错误源；
//! - `Display` 文案与迁移前的 `String` 错误**逐字一致**：复用既有 `i18n` 词条与
//!   格式串，不新增也不改动任何文案；
//! - 底层错误经 [`std::error::Error::source`] 保留；跨层传播只经 `From` / 显式
//!   `match`，不吞掉原始原因；
//! - 不引入 `thiserror` / `anyhow` 等新依赖；第三方不透明诊断以
//!   `{ phase, detail: String }` 结构化后兜底，产品路径优先使用结构化变体。

use std::fmt;
use std::path::PathBuf;

use veil_ui::i18n::{t, tf, Key};
use veil_ui::UiError;

// =============================================================================
// 编排层：CLI
// =============================================================================

/// 命令行参数解析/路径规范化失败。
#[derive(Debug)]
pub enum CliError {
    /// 未知选项（`-` 开头且非终止符）。
    UnknownOption { arg: String },
    /// 参数数量/形态不符合用法说明。
    Usage,
    /// 路径为空或含 NUL。
    InvalidPath,
    /// 读取当前工作目录失败。
    CurrentDir { source: std::io::Error },
    /// `..` 越过根目录。
    PathOutOfBounds,
}

impl fmt::Display for CliError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CliError::UnknownOption { arg } => {
                f.write_str(&tf(Key::CliUnknownOption, &[arg, t(Key::CliUsage)]))
            }
            CliError::Usage => f.write_str(t(Key::CliUsage)),
            CliError::InvalidPath => f.write_str(t(Key::CliInvalidPath)),
            CliError::CurrentDir { source } => {
                f.write_str(&tf(Key::CliCurrentDir, &[&source.to_string()]))
            }
            CliError::PathOutOfBounds => f.write_str(t(Key::CliPathOutOfBounds)),
        }
    }
}

impl std::error::Error for CliError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            CliError::CurrentDir { source } => Some(source),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：单实例 IPC
// =============================================================================

/// IPC 帧/路径/传输失败。
#[derive(Debug)]
pub enum IpcError {
    /// 文档路径必须是绝对路径。
    PathNotAbsolute,
    /// 路径不是有效 UTF-8。
    PathNotUtf8,
    /// 路径为空或含 NUL。
    PathInvalid,
    /// 路径字节数超限。
    PathTooLong,
    /// 帧长度字段不合法。
    FrameLengthInvalid,
    /// 帧魔数/版本/类型不匹配。
    FrameMagic,
    /// 帧标志位不合法。
    FrameFlags,
    /// 无路径帧携带了额外数据。
    FrameTrailingData,
    /// 路径帧的路径为空。
    FramePathEmpty,
    /// 帧内路径不是有效 UTF-8。
    FramePathUtf8,
    /// 帧长度超出允许范围。
    FrameLengthOverLimit,
    /// 帧头读取截断。
    FrameHeaderTruncated { source: std::io::Error },
    /// 帧内容读取截断。
    FramePayloadTruncated { source: std::io::Error },
    /// 写出帧失败（管道写入/刷新）。
    Write { source: std::io::Error },
    /// 创建单实例互斥体失败。
    MutexCreate { source: std::io::Error },
    /// 监听线程创建失败。
    ListenerSpawn { source: std::io::Error },
    /// 连接主进程失败；`detail` 为最后一次打开管道的可读诊断。
    ConnectPrimary { detail: String },
    /// 当前平台不支持。
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
}

impl fmt::Display for IpcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpcError::PathNotAbsolute => f.write_str(t(Key::IpcPathAbsolute)),
            IpcError::PathNotUtf8 => f.write_str(t(Key::IpcPathUtf8)),
            IpcError::PathInvalid => f.write_str(t(Key::IpcPathInvalid)),
            IpcError::PathTooLong => f.write_str(t(Key::IpcPathTooLong)),
            IpcError::FrameLengthInvalid => f.write_str("IPC 帧长度无效"),
            IpcError::FrameMagic => f.write_str("IPC 帧标识或版本无效"),
            IpcError::FrameFlags => f.write_str("IPC 帧标志无效"),
            IpcError::FrameTrailingData => f.write_str("无路径 IPC 帧包含额外数据"),
            IpcError::FramePathEmpty => f.write_str("IPC 路径为空"),
            IpcError::FramePathUtf8 => f.write_str("IPC 路径不是有效 UTF-8"),
            IpcError::FrameLengthOverLimit => f.write_str("IPC 帧长度超出限制"),
            IpcError::FrameHeaderTruncated { source } => {
                write!(f, "IPC 帧头截断: {source}")
            }
            IpcError::FramePayloadTruncated { source } => {
                write!(f, "IPC 帧内容截断: {source}")
            }
            IpcError::Write { source } => write!(f, "{source}"),
            IpcError::MutexCreate { source } => write!(f, "{source}"),
            IpcError::ListenerSpawn { source } => write!(f, "{source}"),
            IpcError::ConnectPrimary { detail } => {
                f.write_str(&tf(Key::IpcConnectPrimary, &[detail]))
            }
            IpcError::Unsupported => f.write_str(t(Key::IpcUnsupported)),
        }
    }
}

impl std::error::Error for IpcError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            IpcError::FrameHeaderTruncated { source }
            | IpcError::FramePayloadTruncated { source }
            | IpcError::Write { source }
            | IpcError::MutexCreate { source }
            | IpcError::ListenerSpawn { source } => Some(source),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：文件关联（注册表）
// =============================================================================

/// 注册表操作种类：决定 `Display` 复用的既有 i18n 上下文词条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AssocOp {
    OpenKey,
    CreateKey,
    WriteValue,
    ReadValue,
    DeleteValue,
    DeleteKey,
}

impl AssocOp {
    fn key(self) -> Key {
        match self {
            AssocOp::OpenKey => Key::AssocOpenKeyFailed,
            AssocOp::CreateKey => Key::AssocCreateKeyFailed,
            AssocOp::WriteValue => Key::AssocWriteValueFailed,
            AssocOp::ReadValue => Key::AssocReadValueFailed,
            AssocOp::DeleteValue => Key::AssocDeleteValueFailed,
            AssocOp::DeleteKey => Key::AssocDeleteKeyFailed,
        }
    }
}

/// 文件关联注册/撤销失败。
#[derive(Debug)]
pub enum AssocError {
    /// 定位当前可执行文件失败。
    LocateExe { source: std::io::Error },
    /// 可执行文件路径不是有效 UTF-8。
    ExeNotUtf8,
    /// 注册表调用返回错误码。
    Registry {
        op: AssocOp,
        code: i32,
        source: std::io::Error,
    },
    /// 当前平台不支持。
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
}

impl AssocError {
    /// 注册表操作失败：保留错误码与对应的 `io::Error` 诊断。
    pub(crate) fn registry(op: AssocOp, code: i32) -> Self {
        Self::Registry {
            op,
            code,
            source: std::io::Error::from_raw_os_error(code),
        }
    }
}

impl fmt::Display for AssocError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AssocError::LocateExe { source } => {
                f.write_str(&tf(Key::AssocLocateExe, &[&source.to_string()]))
            }
            AssocError::ExeNotUtf8 => f.write_str(t(Key::AssocExeNotUtf8)),
            AssocError::Registry { op, code, source } => f.write_str(&tf(
                Key::AssocErrWithCode,
                &[t(op.key()), &source.to_string(), &code.to_string()],
            )),
            AssocError::Unsupported => f.write_str(t(Key::AssocUnsupported)),
        }
    }
}

impl std::error::Error for AssocError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AssocError::LocateExe { source } | AssocError::Registry { source, .. } => Some(source),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：远程图片抓取（HTTP）
// =============================================================================

/// WinHTTP 操作种类：决定「失败（错误码 N）」前的上下文词条。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HttpOp {
    OpenSession,
    Connect,
    CreateRequest,
    SetTimeouts,
    ConfigureRequest,
    SendRequest,
    ReceiveResponse,
    ReadStatus,
    ReadBody,
}

impl HttpOp {
    fn key(self) -> Key {
        match self {
            HttpOp::OpenSession => Key::HttpOpOpenSession,
            HttpOp::Connect => Key::HttpOpConnect,
            HttpOp::CreateRequest => Key::HttpOpCreateRequest,
            HttpOp::SetTimeouts => Key::HttpOpSetTimeouts,
            HttpOp::ConfigureRequest => Key::HttpOpConfigureRequest,
            HttpOp::SendRequest => Key::HttpOpSendRequest,
            HttpOp::ReceiveResponse => Key::HttpOpReceiveResponse,
            HttpOp::ReadStatus => Key::HttpOpReadStatus,
            HttpOp::ReadBody => Key::HttpOpReadBody,
        }
    }
}

/// 远程图片 URL 校验、WinHTTP 抓取与解码失败。
#[derive(Debug)]
pub enum HttpError {
    // —— URL 解析/安全校验（纯函数） ——
    UrlEmpty,
    UrlTooLong {
        max: usize,
    },
    UrlControl,
    MissingScheme,
    UnsupportedScheme {
        scheme: String,
    },
    MissingHost,
    UserInfo,
    Ipv6MissingBracket,
    HostTrailingChars,
    Ipv6NeedsBrackets,
    PortEmpty,
    PortInvalid {
        port: String,
    },
    PortOutOfRange {
        port: String,
    },
    HostInvalidChars,
    Ipv6Invalid {
        host: String,
    },
    LocalhostBlocked,
    NumericHostBlocked {
        host: String,
    },
    HostInvalid {
        host: String,
    },
    PrivateAddressBlocked {
        addr: String,
    },
    // —— 重定向 ——
    RedirectEmpty,
    RedirectTooMany {
        max: usize,
    },
    RedirectMissingLocation,
    RedirectDowngrade,
    // —— WinHTTP FFI ——
    WinHttp {
        op: HttpOp,
        code: u32,
    },
    PeerVerifyFailed {
        code: u32,
    },
    PeerFamilyUnsupported,
    PeerPortMismatch {
        actual: u16,
        expected: u16,
    },
    Status {
        code: u32,
    },
    // —— 响应体/解码 ——
    ResponseTooLarge {
        limit_mib: u64,
        bytes: u64,
    },
    ResponseEmpty,
    /// 整次抓取（含重定向与逐块读取）超过总时限。
    TotalTimeout {
        seconds: u64,
    },
    TempWrite {
        source: std::io::Error,
    },
    /// 后台抓取线程创建失败。
    ThreadSpawn {
        source: std::io::Error,
    },
    /// WIC/PNG 解码失败。
    Image(ImageError),
}

impl fmt::Display for HttpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            HttpError::UrlEmpty => f.write_str(t(Key::HttpUrlEmpty)),
            HttpError::UrlTooLong { max } => {
                f.write_str(&tf(Key::HttpUrlTooLong, &[&max.to_string()]))
            }
            HttpError::UrlControl => f.write_str(t(Key::HttpUrlControl)),
            HttpError::MissingScheme => f.write_str(t(Key::HttpUrlMissingScheme)),
            HttpError::UnsupportedScheme { scheme } => {
                f.write_str(&tf(Key::HttpUnsupportedScheme, &[scheme]))
            }
            HttpError::MissingHost => f.write_str(t(Key::HttpUrlMissingHost)),
            HttpError::UserInfo => f.write_str(t(Key::HttpUrlUserInfo)),
            HttpError::Ipv6MissingBracket => f.write_str(t(Key::HttpIpv6MissingBracket)),
            HttpError::HostTrailingChars => f.write_str(t(Key::HttpHostTrailingChars)),
            HttpError::Ipv6NeedsBrackets => f.write_str(t(Key::HttpIpv6NeedsBrackets)),
            HttpError::PortEmpty => f.write_str(t(Key::HttpPortEmpty)),
            HttpError::PortInvalid { port } => f.write_str(&tf(Key::HttpPortInvalid, &[port])),
            HttpError::PortOutOfRange { port } => {
                f.write_str(&tf(Key::HttpPortOutOfRange, &[port]))
            }
            HttpError::HostInvalidChars => f.write_str(t(Key::HttpHostInvalidChars)),
            HttpError::Ipv6Invalid { host } => f.write_str(&tf(Key::HttpIpv6Invalid, &[host])),
            HttpError::LocalhostBlocked => f.write_str(t(Key::HttpLocalhostBlocked)),
            HttpError::NumericHostBlocked { host } => {
                f.write_str(&tf(Key::HttpNumericHostBlocked, &[host]))
            }
            HttpError::HostInvalid { host } => f.write_str(&tf(Key::HttpHostInvalid, &[host])),
            HttpError::PrivateAddressBlocked { addr } => {
                f.write_str(&tf(Key::HttpPrivateAddressBlocked, &[addr]))
            }
            HttpError::RedirectEmpty => f.write_str(t(Key::HttpRedirectEmpty)),
            HttpError::RedirectTooMany { max } => {
                f.write_str(&tf(Key::HttpRedirectTooMany, &[&max.to_string()]))
            }
            HttpError::RedirectMissingLocation => f.write_str(t(Key::HttpRedirectMissingLocation)),
            HttpError::RedirectDowngrade => f.write_str(t(Key::HttpRedirectDowngrade)),
            HttpError::WinHttp { op, code } => {
                f.write_str(&tf(Key::HttpErrWithCode, &[t(op.key()), &code.to_string()]))
            }
            HttpError::PeerVerifyFailed { code } => write!(
                f,
                "failed to verify remote image peer: WinHTTP error {code}"
            ),
            HttpError::PeerFamilyUnsupported => {
                f.write_str("failed to verify remote image peer: unsupported address family")
            }
            HttpError::PeerPortMismatch { actual, expected } => write!(
                f,
                "remote image connected to unexpected port {actual} (expected {expected})"
            ),
            HttpError::Status { code } => write!(f, "HTTP {code}"),
            HttpError::ResponseTooLarge { limit_mib, bytes } => f.write_str(&tf(
                Key::HttpResponseTooLarge,
                &[&limit_mib.to_string(), &bytes.to_string()],
            )),
            HttpError::ResponseEmpty => f.write_str(t(Key::HttpResponseEmpty)),
            HttpError::TotalTimeout { seconds } => {
                f.write_str(&tf(Key::HttpTimeout, &[&seconds.to_string()]))
            }
            HttpError::TempWrite { source } => {
                f.write_str(&tf(Key::HttpTempWriteFailed, &[&source.to_string()]))
            }
            HttpError::ThreadSpawn { source } => {
                write!(f, "后台抓取线程创建失败: {source}")
            }
            HttpError::Image(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for HttpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            HttpError::TempWrite { source } | HttpError::ThreadSpawn { source } => Some(source),
            HttpError::Image(e) => Some(e),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：图片解码（WIC）
// =============================================================================

/// WIC/COM 调用种类：决定 `error.hresult` 的 `{}` 前缀。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WicOp {
    ComInit,
    CreateFactory,
    OpenDecoder,
    ReadFrame,
    CreateConverter,
    ConvertPixels,
    ReadSize,
    ReadPixels,
}

impl WicOp {
    fn key(self) -> Key {
        match self {
            WicOp::ComInit => Key::WicComInit,
            WicOp::CreateFactory => Key::WicCreateFactory,
            WicOp::OpenDecoder => Key::WicOpenDecoder,
            WicOp::ReadFrame => Key::WicReadFrame,
            WicOp::CreateConverter => Key::WicCreateConverter,
            WicOp::ConvertPixels => Key::WicConvertPixels,
            WicOp::ReadSize => Key::WicReadSize,
            WicOp::ReadPixels => Key::WicReadPixels,
        }
    }
}

/// 非 PNG 位图解码失败（系统编解码器 / 不支持平台）。
#[derive(Debug)]
pub enum ImageError {
    /// COM/WIC 调用返回失败 HRESULT。
    Hresult { op: WicOp, hr: i32 },
    /// WIC 工厂返回空指针。
    FactoryNull,
    /// 解码器返回空指针。
    DecoderNull,
    /// 图片帧返回空指针。
    FrameNull,
    /// 格式转换器返回空指针。
    ConverterNull,
    /// 尺寸为零。
    SizeInvalid { width: u32, height: u32 },
    /// 像素数超限。
    TooLarge { width: u32, height: u32 },
    /// 当前平台没有位图解码器。
    #[cfg_attr(windows, allow(dead_code))]
    Unsupported,
}

impl ImageError {
    /// HRESULT 失败（调用方给出操作种类）。
    pub(crate) fn hresult(op: WicOp, hr: i32) -> Self {
        Self::Hresult { op, hr }
    }
}

impl fmt::Display for ImageError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImageError::Hresult { op, hr } => f.write_str(&tf(
                Key::ErrHresult,
                &[t(op.key()), &format!("{:08X}", *hr as u32)],
            )),
            ImageError::FactoryNull => f.write_str(t(Key::WicFactoryNull)),
            ImageError::DecoderNull => f.write_str(t(Key::WicDecoderNull)),
            ImageError::FrameNull => f.write_str(t(Key::WicFrameNull)),
            ImageError::ConverterNull => f.write_str(t(Key::WicConverterNull)),
            ImageError::SizeInvalid { width, height } => f.write_str(&tf(
                Key::ErrImageSizeInvalid,
                &[&width.to_string(), &height.to_string()],
            )),
            ImageError::TooLarge { width, height } => f.write_str(&tf(
                Key::ErrImageTooLarge,
                &[&width.to_string(), &height.to_string()],
            )),
            ImageError::Unsupported => f.write_str(t(Key::ErrUnsupportedImage)),
        }
    }
}

impl std::error::Error for ImageError {}

// =============================================================================
// 机制层：PDF 字体与渲染
// =============================================================================

/// 字体加载/子集化与页面渲染失败。
#[derive(Debug)]
pub enum PdfError {
    /// 读取字体文件失败。
    FontRead {
        path: PathBuf,
        source: std::io::Error,
    },
    /// ttf-parser 解析失败（第三方原文）。
    FontParse { detail: String },
    /// subsetter 子集化失败（第三方原文）。
    FontSubset { detail: String },
    /// 没有任何可导出的页面。
    NoExportPages,
}

impl fmt::Display for PdfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PdfError::FontRead { path, source } => f.write_str(&tf(
                Key::ErrFontRead,
                &[&path.display().to_string(), &source.to_string()],
            )),
            PdfError::FontParse { detail } => f.write_str(&tf(Key::ErrFontParse, &[detail])),
            PdfError::FontSubset { detail } => f.write_str(&tf(Key::ErrFontSubset, &[detail])),
            PdfError::NoExportPages => f.write_str(t(Key::PrintErrNoExportPages)),
        }
    }
}

impl std::error::Error for PdfError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PdfError::FontRead { source, .. } => Some(source),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：PDF 版面媒体接缝（图片 / 公式）
// =============================================================================

/// 版面媒体（图片/公式）解码失败。
#[derive(Debug)]
pub enum MediaError {
    /// 文档尚未保存，无法解析相对图片路径。
    NoDocPath,
    /// 图片尺寸为零。
    ImageEmpty,
    /// 没有注入公式渲染器。
    MathUnavailable,
    /// 公式渲染器内部 panic（已隔离）。
    MathPanic,
    /// 公式渲染器返回失败。
    Math(UiError),
    /// 公式渲染产物尺寸为零。
    MathEmpty,
    /// 位图解码失败。
    Image(ImageError),
    /// 测试替身的兜底诊断（仅测试构建）。
    #[cfg(test)]
    Stub(String),
}

impl fmt::Display for MediaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MediaError::NoDocPath => f.write_str(t(Key::ErrPdfNoDocPath)),
            MediaError::ImageEmpty => f.write_str(t(Key::ErrPdfImageEmpty)),
            MediaError::MathUnavailable => f.write_str(t(Key::ErrMathRendererUnavailable)),
            MediaError::MathPanic => f.write_str(t(Key::ErrMathRendererInternal)),
            MediaError::Math(e) => write!(f, "{e}"),
            MediaError::MathEmpty => f.write_str(t(Key::ErrMathRenderEmpty)),
            MediaError::Image(e) => write!(f, "{e}"),
            #[cfg(test)]
            MediaError::Stub(detail) => f.write_str(detail),
        }
    }
}

impl std::error::Error for MediaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            MediaError::Math(e) => Some(e),
            MediaError::Image(e) => Some(e),
            _ => None,
        }
    }
}

// =============================================================================
// 机制层：打印 / 原生 PDF 导出
// =============================================================================

/// 打印作业或 PDF 导出落盘失败。
#[derive(Debug)]
pub enum PrintError {
    /// 备份既有目标文件失败。
    BackupOld { source: std::io::Error },
    /// 写入目标文件失败。
    WriteTarget { source: std::io::Error },
    /// 系统无可用 CJK 字体。
    NoCjkFont,
    /// 文档为空。
    DocEmpty,
    /// 没有可打印的页面。
    NoPrintablePages,
    /// 没有可导出的页面。
    NoExportPages,
    /// PDF 字节数超过上限（MB）。
    TooLarge { megabytes: usize },
    /// 写临时文件失败。
    WriteTemp { source: std::io::Error },
    /// 用临时文件替换目标失败；`detail` 为替换环节的可读诊断。
    ReplaceTarget { detail: String },
    /// 启动打印作业（`StartDocW`）失败。
    StartJob,
    /// Linux：系统没有 CUPS 打印命令 `lp`（未安装 `cups-client`）。
    #[cfg(target_os = "linux")]
    CupsUnavailable,
    /// Linux：`lp` 进程无法启动（权限、资源等 IO 失败）。
    #[cfg(target_os = "linux")]
    CupsSpawn { source: std::io::Error },
    /// Linux：CUPS 拒绝作业；`exit_code` 为 `lp` 的退出码。
    #[cfg(target_os = "linux")]
    CupsRejected { exit_code: i32 },
    /// 打印过程中新起一页（`StartPage`）失败。
    InterruptedNewPage,
    /// 打印页面中途失败（贴帧或 `EndPage`）。
    InterruptedPartial,
    /// 结束打印作业（`EndDoc`）失败。
    InterruptedEnd,
    /// 字体/渲染失败。
    Pdf(PdfError),
}

impl fmt::Display for PrintError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PrintError::BackupOld { source } => {
                f.write_str(&tf(Key::PrintErrBackupOld, &[&source.to_string()]))
            }
            PrintError::WriteTarget { source } => {
                f.write_str(&tf(Key::PrintErrWriteTarget, &[&source.to_string()]))
            }
            PrintError::NoCjkFont => f.write_str(t(Key::PrintErrNoCjkFont)),
            PrintError::DocEmpty => f.write_str(t(Key::PrintErrDocEmpty)),
            PrintError::NoPrintablePages => f.write_str(t(Key::PrintErrNoPrintablePages)),
            PrintError::NoExportPages => f.write_str(t(Key::PrintErrNoExportPages)),
            PrintError::TooLarge { megabytes } => {
                f.write_str(&tf(Key::PrintErrPdfTooLarge, &[&megabytes.to_string()]))
            }
            PrintError::WriteTemp { source } => {
                f.write_str(&tf(Key::PrintErrWriteTemp, &[&source.to_string()]))
            }
            PrintError::ReplaceTarget { detail } => {
                f.write_str(&tf(Key::PrintErrReplaceTarget, &[detail]))
            }
            PrintError::StartJob => f.write_str(t(Key::PrintErrStartJob)),
            #[cfg(target_os = "linux")]
            PrintError::CupsUnavailable => f.write_str(t(Key::PrintErrCupsUnavailable)),
            #[cfg(target_os = "linux")]
            PrintError::CupsSpawn { source } => {
                f.write_str(&tf(Key::PrintErrCupsSpawn, &[&source.to_string()]))
            }
            #[cfg(target_os = "linux")]
            PrintError::CupsRejected { exit_code } => {
                f.write_str(&tf(Key::PrintErrCupsRejected, &[&exit_code.to_string()]))
            }
            PrintError::InterruptedNewPage => f.write_str(t(Key::PrintErrInterruptedNewPage)),
            PrintError::InterruptedPartial => f.write_str(t(Key::PrintErrInterruptedPartial)),
            PrintError::InterruptedEnd => f.write_str(t(Key::PrintErrInterruptedEnd)),
            PrintError::Pdf(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PrintError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PrintError::BackupOld { source }
            | PrintError::WriteTarget { source }
            | PrintError::WriteTemp { source } => Some(source),
            #[cfg(target_os = "linux")]
            PrintError::CupsSpawn { source } => Some(source),
            PrintError::Pdf(e) => Some(e),
            _ => None,
        }
    }
}

impl From<PdfError> for PrintError {
    fn from(e: PdfError) -> Self {
        PrintError::Pdf(e)
    }
}

// =============================================================================
// 机制层：崩溃取证
// =============================================================================

/// 崩溃报告原子落盘失败。
#[derive(Debug)]
pub enum DiagError {
    /// 创建目录 / 写临时文件 / 改名失败；`path` 为失败位置。
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
}

impl fmt::Display for DiagError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DiagError::Write { path, source } => {
                write!(f, "{}: {}", path.display(), source)
            }
        }
    }
}

impl std::error::Error for DiagError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            DiagError::Write { source, .. } => Some(source),
        }
    }
}

// =============================================================================
// 机制层：T5 QA 门面
// =============================================================================

/// `qa` 只读门面失败（仅 T5 语料 harness 使用）。
#[cfg(windows)]
#[derive(Debug)]
pub enum QaError {
    /// STIX 公式字体不可用（HTML 导出无法初始化公式）。
    FontUnavailable,
    /// 离线 Mermaid 渲染器的进程级互斥锁中毒。
    MermaidLocked,
    /// Mermaid 渲染失败。
    Mermaid(UiError),
    /// 未找到 CJK 字体。
    NoCjkFont,
    /// PDF 字体/渲染失败。
    Pdf(PdfError),
}

#[cfg(windows)]
impl fmt::Display for QaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            QaError::FontUnavailable => f.write_str("STIX 公式字体不可用"),
            QaError::MermaidLocked => f.write_str("Mermaid 渲染器锁中毒"),
            QaError::Mermaid(e) => write!(f, "{e}"),
            QaError::NoCjkFont => f.write_str("未找到 CJK 字体"),
            QaError::Pdf(e) => write!(f, "{e}"),
        }
    }
}

#[cfg(windows)]
impl std::error::Error for QaError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            QaError::Mermaid(e) => Some(e),
            QaError::Pdf(e) => Some(e),
            _ => None,
        }
    }
}

// =============================================================================
// 聚合：platform 层
// =============================================================================

/// 机制层（platform）错误的统一包装。
///
/// 跨层调用（编排层 → 机制层）只经 `From` 提升，保留原始结构化原因。
#[derive(Debug)]
pub enum PlatformError {
    Assoc(AssocError),
    Ipc(IpcError),
    Http(HttpError),
    Image(ImageError),
    Pdf(PdfError),
    Media(MediaError),
    Print(PrintError),
    Diag(DiagError),
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::Assoc(e) => write!(f, "{e}"),
            PlatformError::Ipc(e) => write!(f, "{e}"),
            PlatformError::Http(e) => write!(f, "{e}"),
            PlatformError::Image(e) => write!(f, "{e}"),
            PlatformError::Pdf(e) => write!(f, "{e}"),
            PlatformError::Media(e) => write!(f, "{e}"),
            PlatformError::Print(e) => write!(f, "{e}"),
            PlatformError::Diag(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for PlatformError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            PlatformError::Assoc(e) => Some(e),
            PlatformError::Ipc(e) => Some(e),
            PlatformError::Http(e) => Some(e),
            PlatformError::Image(e) => Some(e),
            PlatformError::Pdf(e) => Some(e),
            PlatformError::Media(e) => Some(e),
            PlatformError::Print(e) => Some(e),
            PlatformError::Diag(e) => Some(e),
        }
    }
}

macro_rules! impl_platform_from {
    ($($variant:ident => $ty:ty),* $(,)?) => {
        $(
            impl From<$ty> for PlatformError {
                fn from(e: $ty) -> Self {
                    PlatformError::$variant(e)
                }
            }
        )*
    };
}

impl_platform_from! {
    Assoc => AssocError,
    Ipc => IpcError,
    Http => HttpError,
    Image => ImageError,
    Pdf => PdfError,
    Media => MediaError,
    Print => PrintError,
    Diag => DiagError,
}

// =============================================================================
// 聚合：编排层入口
// =============================================================================

/// 编排层（`run()` 启动路径）错误。
///
/// CLI 参数与机制层失败在入口处统一收敛，仅用于给出可读提示并决定退出码。
#[derive(Debug)]
pub enum AppError {
    Cli(CliError),
    Platform(PlatformError),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AppError::Cli(e) => write!(f, "{e}"),
            AppError::Platform(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for AppError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            AppError::Cli(e) => Some(e),
            AppError::Platform(e) => Some(e),
        }
    }
}

impl From<CliError> for AppError {
    fn from(e: CliError) -> Self {
        AppError::Cli(e)
    }
}

impl From<PlatformError> for AppError {
    fn from(e: PlatformError) -> Self {
        AppError::Platform(e)
    }
}

macro_rules! impl_app_from_platform {
    ($($ty:ty),* $(,)?) => {
        $(
            impl From<$ty> for AppError {
                fn from(e: $ty) -> Self {
                    AppError::Platform(PlatformError::from(e))
                }
            }
        )*
    };
}

impl_app_from_platform! {
    AssocError,
    IpcError,
    HttpError,
    ImageError,
    PdfError,
    MediaError,
    PrintError,
    DiagError,
}
