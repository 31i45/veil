//! 单例 QuickJS Runtime 与初始化：内存/栈上限、文本度量桥、linkedom 与 mermaid 脚本加载。

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::Instant;

use cosmic_text::{Attrs, Buffer, Family, FontSystem, Metrics, Shaping};
use rquickjs::{Context, Ctx, Function, Runtime};

use crate::protocol::{InitStage, MermaidError};

/// 完整 mermaid UMD 产物（pin 版本见 assets/NOTICE.md）。
const MERMAID_JS: &str = include_str!("../assets/mermaid.min.js");
/// linkedom 构建期转换后的经典脚本。
const LINKEDOM_JS: &str = include_str!(concat!(env!("OUT_DIR"), "/linkedom.js"));
/// headless DOM 引导（全局对象 + SVG 度量 + canvas 桩）。
const BOOTSTRAP_JS: &str = include_str!("../assets/bootstrap.js");

/// QuickJS 堆上限：完整 mermaid + 单个大型图绰绰有余，同时防止失控增长。
const MEMORY_LIMIT: usize = 512 * 1024 * 1024;

pub(crate) struct Session {
    /// 字段顺序即析构顺序：Context 必须先于 Runtime 释放。
    pub(crate) ctx: Context,
    /// 仅用于维持 Runtime 生命周期（Context 内部只持有裸指针）。
    #[allow(dead_code)]
    rt: Runtime,
    pub(crate) deadline: Rc<Cell<Option<Instant>>>,
    pub(crate) counter: u64,
    /// 上一次渲染是否以错误结束。QuickJS 在 OOM/中断后可能残留挂起异常与
    /// 未回收的临时对象；下一次渲染开始前做一次「清异常 + GC」，使同一
    /// Runtime 可继续服务，而不是永久毒化。
    pub(crate) recover_needed: bool,
}

impl Session {
    pub(crate) fn new() -> Result<Self, MermaidError> {
        let rt = Runtime::new().map_err(|e| MermaidError::Init {
            stage: InitStage::Runtime,
            detail: e.to_string(),
        })?;
        rt.set_memory_limit(MEMORY_LIMIT);
        let deadline = Rc::new(Cell::new(None));
        let interrupt_deadline = deadline.clone();
        rt.set_interrupt_handler(Some(Box::new(move || {
            interrupt_deadline
                .get()
                .is_some_and(|deadline| Instant::now() >= deadline)
        })));
        // Chevrotain 的 parser 在 gitGraph / treemap 等图型中递归较深；
        // QuickJS 默认栈上限会在合法小图上提前溢出。
        rt.set_max_stack_size(4 * 1024 * 1024);
        let ctx = Context::full(&rt).map_err(|e| MermaidError::Init {
            stage: InitStage::Context,
            detail: e.to_string(),
        })?;

        // 文本度量桥：mermaid 的 getBBox 依赖真实字形宽度，否则节点/边尺寸塌缩。
        // FontSystem 只在本线程使用，用 Rc<RefCell> 共享给 JS 回调。
        let fonts = Rc::new(RefCell::new(FontSystem::new()));
        let fonts_cb = fonts.clone();

        ctx.with(|ctx| -> Result<(), MermaidError> {
            let measure = Function::new(
                ctx.clone(),
                move |text: String, _family: String, size: f64| -> f64 {
                    measure_text(&mut fonts_cb.borrow_mut(), &text, size as f32) as f64
                },
            )
            .map_err(|e| MermaidError::Init {
                stage: InitStage::BindMeasure,
                detail: e.to_string(),
            })?;
            ctx.globals()
                .set("__veilMeasureText", measure)
                .map_err(|e| MermaidError::Init {
                    stage: InitStage::SetMeasure,
                    detail: e.to_string(),
                })?;

            run_script(&ctx, "linkedom", LINKEDOM_JS)?;
            run_script(&ctx, "bootstrap", BOOTSTRAP_JS)?;
            run_script(&ctx, "mermaid", MERMAID_JS)?;

            let probe: String =
                ctx.eval("typeof mermaid.render")
                    .map_err(|e| MermaidError::Init {
                        stage: InitStage::Probe,
                        detail: e.to_string(),
                    })?;
            if probe != "function" {
                return Err(MermaidError::NotReady {
                    detail: "mermaid.render not available after load".into(),
                });
            }
            Ok(())
        })?;

        Ok(Self {
            ctx,
            rt,
            deadline,
            counter: 0,
            recover_needed: false,
        })
    }

    /// 渲染失败后的自愈：丢弃挂起异常并立即 GC，释放失败调用留下的临时对象。
    /// OOM 时 JS 栈已展开，相关对象变为不可达，GC 后可恢复可用堆空间。
    pub(crate) fn recover_after_error(&self) {
        self.ctx.with(|ctx| {
            let _ = ctx.catch();
        });
        self.rt.run_gc();
    }

    /// 测试专用：收紧堆上限，构造确定性的 QuickJS OOM（生产固定 512 MiB）。
    #[cfg(test)]
    pub(crate) fn set_memory_limit_for_test(&mut self, bytes: usize) {
        self.rt.set_memory_limit(bytes);
    }
}

pub(crate) fn run_script(ctx: &Ctx, name: &'static str, src: &str) -> Result<(), MermaidError> {
    ctx.eval::<(), _>(src).map_err(|e| MermaidError::Script {
        name,
        detail: error_text(ctx, e),
    })
}

/// rquickjs 的 Display 不含异常消息，必须用 `ctx.catch()` 取回可读文本。
pub(crate) fn error_text(ctx: &Ctx, err: rquickjs::Error) -> String {
    let exc = ctx.catch();
    let detail = exc
        .as_string()
        .and_then(|s| s.to_string().ok())
        .unwrap_or_else(|| format!("{exc:?}"));
    format!("{err}: {detail}")
}

/// 最小 JSON 字符串转义（只用于把 JS 源码/ID 安全嵌进脚本字面量）。
pub(crate) fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' => out.push_str("\\u2028"),
            '\u{2029}' => out.push_str("\\u2029"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}
/// 用 cosmic-text 度量一行文本宽度（与编辑器同一字体栈）。
pub(crate) fn measure_text(fonts: &mut FontSystem, text: &str, size: f32) -> f32 {
    if text.is_empty() {
        return 0.0;
    }
    let size = if size.is_finite() && size > 0.0 {
        size
    } else {
        16.0
    };
    let metrics = Metrics::new(size, size * 1.35);
    let mut buffer = Buffer::new(fonts, metrics);
    let attrs = Attrs::new().family(Family::SansSerif);
    buffer.set_text(text, &attrs, Shaping::Advanced, None);
    buffer.set_size(None, None);
    buffer.shape_until_scroll(fonts, false);
    buffer
        .layout_runs()
        .map(|run| run.line_w)
        .fold(0.0f32, f32::max)
}
