//! 离线 Mermaid 渲染核心：QuickJS 内运行完整 `mermaid.js`，配 linkedom 提供 headless DOM。
//!
//! 数据流：
//! ```text
//! MermaidEngine::submit(label, source, dark)
//!   → 渲染工作线程（单例 QuickJS Runtime，避免每次重建）
//!     → mermaid.initialize({theme, htmlLabels:false})
//!     → mermaid.render(id, source)  （异步，靠微任务泵推进）
//!     → 返回 SVG 文本
//! ```
//!
//! 为什么独立线程：QuickJS Runtime 不是 Send，且初始化（解析 ~3 MB JS）代价高；
//! 常驻一个工作线程既满足 trait 的非阻塞语义，又只付一次初始化成本。

#![allow(clippy::needless_return)]

mod engine;
mod protocol;
mod render;
mod worker;

#[doc(hidden)]
pub mod corpus;

pub use protocol::{ExecStage, InitStage, MermaidError, RenderReply};
pub use worker::{render_blocking, MermaidEngine};

#[cfg(test)]
mod tests;
