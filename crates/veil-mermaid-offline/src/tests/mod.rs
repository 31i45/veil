//! 离线 Mermaid 单元测试：渲染冒烟、主题对比度、SVG 结构与 corpus 校验。

mod corpus;
mod render;
mod support;
mod validation;

use std::time::{Duration, Instant};

use crate::engine::Session;
#[test]
#[ignore]
fn pathological_eval_child() {
    let Ok(mode) = std::env::var("VEIL_PATHOLOGICAL_EVAL") else {
        return;
    };
    let session = Session::new().expect("initialize Mermaid");
    session
        .deadline
        .set(Some(Instant::now() + Duration::from_millis(200)));
    session.ctx.with(|ctx| {
        if mode == "loop" {
            assert!(ctx.eval::<(), _>("while (true) {}").is_err());
        } else {
            ctx.eval::<(), _>(
                "Promise.resolve().then(function spin() { Promise.resolve().then(spin); });",
            )
            .expect("queue microtask loop");
            while ctx.execute_pending_job() {}
        }
    });
    session.deadline.set(None);
    let answer: i32 = session
        .ctx
        .with(|ctx| ctx.eval("21 * 2"))
        .expect("runtime remains usable after interruption");
    assert_eq!(answer, 42);
    println!(
        "PROBE name=pathological_eval_child metric=answer value={answer} unit=int scope={mode}"
    );
}

#[test]
fn pathological_single_eval_has_a_real_deadline() {
    for mode in ["loop", "microtask"] {
        let mut child = std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "tests::pathological_eval_child",
                "--ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("VEIL_PATHOLOGICAL_EVAL", mode)
            .spawn()
            .expect("spawn pathological eval child");
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("poll pathological eval child") {
                assert!(status.success(), "{mode} child failed: {status}");
                break;
            }
            // 子进程自身的 deadline 是 200 ms；父进程只负责发现“完全挂死”。
            // CI 并行门禁会用满所有核心，5 s 可能只是调度饥饿；30 s 仍能可靠
            // 拦住中断器失效导致的无限循环。
            if started.elapsed() > Duration::from_secs(30) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} eval did not terminate when the deadline elapsed");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// 子进程内的 OOM 复用验证（G3-08）：收紧堆上限 → 触发确定性的 QuickJS
/// 内存耗尽 → 恢复上限后同一 Runtime 必须仍能求值并渲染正常图表。
///
/// 放在子进程：OOM 是进程级压力，若实现有缺陷导致 abort/panic，父测试能
/// 以非零退出码报错，而不会污染整个测试二进制。
#[test]
#[ignore]
fn pathological_oom_child() {
    if std::env::var("VEIL_PATHOLOGICAL_OOM").is_err() {
        return;
    }
    let mut session = Session::new().expect("initialize Mermaid");
    // 8 MiB 堆：完整 mermaid.js 已加载，剩余空间不足以完成一次真实渲染，
    // 这次 render 会以 OOM 类错误结束（走产品同一条渲染管线）。
    session.set_memory_limit_for_test(8 * 1024 * 1024);
    let oom = session.render("graph TD\nA-->B", false);
    assert!(oom.is_err(), "受限堆下的渲染必须失败，而不是返回损坏结果");
    session.deadline.set(None);

    // 恢复生产上限后，同一 Session 必须自愈：下一次渲染成功。
    // 自愈由 render 入口完成（清挂起异常 + GC），不依赖测试手工清理。
    session.set_memory_limit_for_test(512 * 1024 * 1024);
    let svg = session
        .render("graph TD\nA-->B", false)
        .expect("render must succeed after OOM");
    assert!(
        svg.contains("<svg"),
        "OOM 后同一引擎必须仍能渲染：{svg:.64}"
    );

    // 复用点二：普通求值仍可用。
    let answer: i32 = session
        .ctx
        .with(|ctx| ctx.eval("21 * 2"))
        .expect("runtime must remain usable after OOM");
    assert_eq!(answer, 42);
    println!("PROBE name=pathological_oom metric=answer value={answer} unit=int");
}

#[test]
fn pathological_oom_does_not_poison_runtime() {
    let mut child = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "tests::pathological_oom_child",
            "--ignored",
            "--nocapture",
            "--test-threads=1",
        ])
        .env("VEIL_PATHOLOGICAL_OOM", "1")
        .spawn()
        .expect("spawn pathological OOM child");
    let started = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("poll pathological OOM child") {
            assert!(status.success(), "OOM reuse child failed: {status}");
            break;
        }
        if started.elapsed() > Duration::from_secs(20) {
            let _ = child.kill();
            let _ = child.wait();
            panic!("OOM reuse child did not terminate within 20s");
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}
