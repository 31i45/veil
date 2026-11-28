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
            if started.elapsed() > Duration::from_secs(5) {
                let _ = child.kill();
                let _ = child.wait();
                panic!("{mode} eval did not terminate when the deadline elapsed");
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}
