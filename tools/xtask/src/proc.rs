//! 子进程执行：线程读管道（避免 Windows 下管道写满导致死锁）+ 轮询 `try_wait` 实现超时。
//!
//! 与 Python 版 `subprocess.run(capture_output=True, timeout=...)` 的语义对齐：
//! 输出按 UTF-8 宽松解码（`String::from_utf8_lossy`），超时先 kill 再尽力收集已有输出，
//! 绝不因为控制台代码页或非法字节而返回错误。

use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// 读取线程收尾的最长等待：子进程退出后管道本应立刻 EOF，这里只是兜底防挂死。
const DRAIN_TIMEOUT: Duration = Duration::from_secs(30);
/// 轮询 `try_wait` 的间隔。
const POLL_INTERVAL: Duration = Duration::from_millis(50);

/// 一次子进程运行的结果。
pub struct Outcome {
    /// 退出码；超时或被信号终止记 -1。
    pub code: i32,
    pub timed_out: bool,
    pub stdout: String,
    pub stderr: String,
}

impl Outcome {
    /// 合并输出（stdout 在前、stderr 在后），与 Python 版的 `stdout + stderr` 一致。
    pub fn combined(&self) -> String {
        let mut text = String::with_capacity(self.stdout.len() + self.stderr.len());
        text.push_str(&self.stdout);
        text.push_str(&self.stderr);
        text
    }
}

/// 启动失败的两类原因：探针需要把「可执行文件不存在」单独记成 `cargo-missing`。
pub enum RunError {
    NotFound,
    Io(String),
}

/// 运行子进程并等待结束；`extra_env` 覆盖继承来的同名变量。
pub fn run(
    argv: &[String],
    cwd: &Path,
    extra_env: &[(String, String)],
    timeout: Duration,
) -> Result<Outcome, RunError> {
    let (exe, rest) = argv
        .split_first()
        .ok_or_else(|| RunError::Io("命令为空：argv 至少需要一个可执行文件".to_string()))?;

    let mut command = Command::new(exe);
    command
        .args(rest)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (key, value) in extra_env {
        command.env(key, value);
    }

    let mut child = command.spawn().map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => RunError::NotFound,
        _ => RunError::Io(format!("无法启动 `{exe}`：{err}")),
    })?;

    let out_buf = Arc::new(Mutex::new(Vec::new()));
    let err_buf = Arc::new(Mutex::new(Vec::new()));
    let (done_tx, done_rx) = mpsc::channel();
    let mut pending = 0usize;
    if let Some(pipe) = child.stdout.take() {
        pump(pipe, Arc::clone(&out_buf), done_tx.clone());
        pending += 1;
    }
    if let Some(pipe) = child.stderr.take() {
        pump(pipe, Arc::clone(&err_buf), done_tx.clone());
        pending += 1;
    }

    let started = Instant::now();
    let mut timed_out = false;
    let mut code = -1;
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                code = status.code().unwrap_or(-1);
                break;
            }
            Ok(None) => {}
            Err(err) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(RunError::Io(format!("等待子进程失败：{err}")));
            }
        }
        if started.elapsed() >= timeout {
            timed_out = true;
            let _ = child.kill();
            let _ = child.wait();
            break;
        }
        std::thread::sleep(POLL_INTERVAL);
    }

    drain(&done_rx, pending);

    Ok(Outcome {
        code,
        timed_out,
        stdout: take_text(&out_buf),
        stderr: take_text(&err_buf),
    })
}

/// 读线程：把管道内容持续追加到共享缓冲区，结束时投递一个完成信号。
fn pump<R: Read + Send + 'static>(
    mut source: R,
    sink: Arc<Mutex<Vec<u8>>>,
    done: mpsc::Sender<()>,
) {
    std::thread::spawn(move || {
        let mut chunk = [0u8; 8192];
        loop {
            match source.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    let mut guard = sink.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
                    guard.extend_from_slice(&chunk[..read]);
                }
                Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
                // 管道被对端关闭等读错误：停止读取即可，退出码与已有输出仍然有效。
                Err(_) => break,
            }
        }
        let _ = done.send(());
    });
}

/// 有界等待读线程收尾；迟迟不 EOF 时保留已收到的部分输出，不阻塞门禁。
fn drain(done_rx: &mpsc::Receiver<()>, pending: usize) {
    let deadline = Instant::now() + DRAIN_TIMEOUT;
    for _ in 0..pending {
        let left = deadline.saturating_duration_since(Instant::now());
        match done_rx.recv_timeout(left) {
            Ok(()) => {}
            Err(RecvTimeoutError::Timeout) | Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

/// 取走共享缓冲区文本（UTF-8 宽松解码，非法字节记替换符而不是报错）。
fn take_text(buf: &Arc<Mutex<Vec<u8>>>) -> String {
    let bytes = {
        let mut guard = buf.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        std::mem::take(&mut *guard)
    };
    String::from_utf8_lossy(&bytes).into_owned()
}
