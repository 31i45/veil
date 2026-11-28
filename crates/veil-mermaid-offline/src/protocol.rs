//! 渲染协议：请求（label/source/dark）、回复与初始化/执行错误类型。

use std::time::Duration;

/// QuickJS 初始化子阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InitStage {
    /// 创建 Runtime 失败。
    Runtime,
    /// 创建 Context 失败。
    Context,
    /// 绑定文本度量回调失败。
    BindMeasure,
    /// 注册文本度量全局函数失败。
    SetMeasure,
    /// 加载后探测 `mermaid.render` 失败。
    Probe,
}

/// JS 执行子阶段。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExecStage {
    /// 调用 `mermaid.render` 失败。
    Call,
    /// 探测渲染结果失败。
    Probe,
    /// 推进定时器失败。
    FlushTimers,
}

/// 离线 Mermaid 渲染错误：按初始化/脚本/执行/超时/未就绪分类，
/// `Display` 与迁移前的可读诊断逐字一致。
#[derive(Clone, Debug)]
pub enum MermaidError {
    /// 渲染工作线程启动失败。
    WorkerSpawn { detail: String },
    /// QuickJS 初始化失败。
    Init { stage: InitStage, detail: String },
    /// 预置脚本加载失败（linkedom/bootstrap/mermaid/init）。
    Script { name: &'static str, detail: String },
    /// JS 执行失败。
    Exec { stage: ExecStage, detail: String },
    /// 单次渲染超时。
    Timeout { duration: Duration },
    /// 同步渲染等待超时。
    SyncTimeout,
    /// 引擎未就绪或渲染停滞。
    NotReady { detail: String },
    /// Mermaid 源码本身导致的错误（JS 异常文本）。
    Source { detail: String },
}

impl std::fmt::Display for MermaidError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MermaidError::WorkerSpawn { detail } => {
                write!(f, "spawn mermaid worker failed: {detail}")
            }
            MermaidError::Init { stage, detail } => match stage {
                InitStage::Runtime => write!(f, "QuickJS runtime: {detail}"),
                InitStage::Context => write!(f, "QuickJS context: {detail}"),
                InitStage::BindMeasure => write!(f, "bind measure: {detail}"),
                InitStage::SetMeasure => write!(f, "set measure: {detail}"),
                InitStage::Probe => write!(f, "probe mermaid: {detail}"),
            },
            MermaidError::Script { name, detail } => write!(f, "{name} script: {detail}"),
            MermaidError::Exec { stage, detail } => match stage {
                ExecStage::Call => write!(f, "mermaid.render call: {detail}"),
                ExecStage::Probe => write!(f, "probe result: {detail}"),
                ExecStage::FlushTimers => write!(f, "flush timers: {detail}"),
            },
            MermaidError::Timeout { duration } => write!(f, "timeout after {duration:?}"),
            MermaidError::SyncTimeout => f.write_str("sync render timeout"),
            MermaidError::NotReady { detail } | MermaidError::Source { detail } => {
                f.write_str(detail)
            }
        }
    }
}

impl std::error::Error for MermaidError {}

pub(crate) struct Job {
    pub(crate) label: String,
    pub(crate) source: String,
    pub(crate) dark: bool,
}

/// 渲染结果：(label, 成功为 SVG 文本 / 失败为可读原因)
pub type RenderReply = (String, Result<String, MermaidError>);
