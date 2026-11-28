//! 渲染工作线程、请求队列与同步渲染入口。

use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::engine::Session;
use crate::protocol::{Job, MermaidError, RenderReply};
use crate::render::RENDER_TIMEOUT;
/// 离线 Mermaid 引擎句柄（可克隆给多处使用；内部只持有通道）。
pub struct MermaidEngine {
    jobs: Sender<Job>,
    results: Receiver<RenderReply>,
}

impl MermaidEngine {
    /// 启动渲染工作线程。初始化失败（QuickJS/脚本）以 Err 返回，调用方降级为源码块。
    pub fn new() -> Result<Self, MermaidError> {
        let (job_tx, job_rx) = channel::<Job>();
        let (res_tx, res_rx) = channel::<RenderReply>();
        std::thread::Builder::new()
            .name("veil-mermaid-offline".into())
            .spawn(move || worker(job_rx, res_tx))
            .map_err(|e| MermaidError::WorkerSpawn {
                detail: e.to_string(),
            })?;
        Ok(Self {
            jobs: job_tx,
            results: res_rx,
        })
    }

    /// 投递一次渲染（立即返回；结果经 `try_recv` 取回）。
    pub fn submit(&self, label: String, source: String, dark: bool) {
        let _ = self.jobs.send(Job {
            label,
            source,
            dark,
        });
    }

    /// 非阻塞取走全部已完成结果。
    pub fn try_recv(&self) -> Vec<RenderReply> {
        let mut out = Vec::new();
        while let Ok(item) = self.results.try_recv() {
            out.push(item);
        }
        out
    }
}
fn worker(jobs: Receiver<Job>, results: Sender<RenderReply>) {
    let mut session = Session::new();
    let init_error = session.as_ref().err().cloned();
    while let Ok(job) = jobs.recv() {
        let reply = match session.as_mut() {
            Ok(s) => s.render(&job.source, job.dark),
            Err(_) => Err(init_error
                .clone()
                .unwrap_or_else(|| MermaidError::NotReady {
                    detail: "init failed".into(),
                })),
        };
        if results.send((job.label, reply)).is_err() {
            break;
        }
    }
}
/// 同步渲染（测试/脚本用）：内部起一个临时引擎，阻塞直到结果返回。
pub fn render_blocking(source: &str, dark: bool) -> Result<String, MermaidError> {
    let engine = MermaidEngine::new()?;
    engine.submit("__sync__".into(), source.to_string(), dark);
    let deadline = Instant::now() + RENDER_TIMEOUT + Duration::from_secs(10);
    loop {
        for (label, res) in engine.try_recv() {
            if label == "__sync__" {
                return res;
            }
        }
        if Instant::now() > deadline {
            return Err(MermaidError::SyncTimeout);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}
