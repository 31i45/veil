//! 单次 `mermaid.render` 调用：主题 CSS、初始化脚本与微任务泵，返回 SVG 文本。

use std::time::{Duration, Instant};

use crate::engine::{error_text, json_string, run_script, Session};
use crate::protocol::{ExecStage, MermaidError};

/// 单次渲染超时：正常图 < 1s；超过说明脚本卡死或死循环。
pub(crate) const RENDER_TIMEOUT: Duration = Duration::from_secs(20);

impl Session {
    pub(crate) fn render(&mut self, source: &str, dark: bool) -> Result<String, MermaidError> {
        // 上一次渲染失败（含 OOM/超时中断）后先自愈：清挂起异常 + GC。
        // 否则同一 Runtime 可能因残留异常或未回收临时对象而永久失败。
        if self.recover_needed {
            self.recover_after_error();
            self.recover_needed = false;
        }
        self.counter += 1;
        let id = format!("veil-mm-{}", self.counter);
        let theme = if dark { "dark" } else { "default" };
        // mindmap 根文字实际位于 .section-root>.label text，旧 .mindmap-node-label 选择器不会命中；
        // 只对根节点文字居中，避免改变其他节点、边标签或图型的锚点。
        // Mermaid 11.12 dark 的 mindmap cScaleLabel 为 lightgrey，细字抗锯齿后在近黑节点上偏暗；
        // 全部层级统一使用白色标签并加深根节点底色，选择器不命中浅主题或其他图型。
        // 浅色主题的分段底色均为浅色 pastel，而 Mermaid 部分 section 的 cScaleLabel 为白色：
        // kanban 列标题与 journey 任务标签因此不可读。这里统一把 section-0..11 的文字改深色；
        // 不覆盖 section-root（浅色 mindmap 根节点保持 Mermaid 默认白字）。
        // `&[aria-roledescription]` 限定图根，避免影响 light、其他图型及 active/done/crit 语义色。
        let theme_css = if dark {
            "themeCSS: '&[aria-roledescription=\"mindmap\"] .section-root>.label text{text-anchor:middle !important;} \
             .mindmap-node text{fill:#ffffff !important;} \
             .mindmap-node span{color:#ffffff !important;fill:#ffffff !important;} \
             .section-root rect,.section-root path,.section-root circle,.section-root polygon{fill:#242448 !important;} \
             &[aria-roledescription=\"mindmap\"] .section-edge-0{stroke:#b8c0cc !important;} \
             &[aria-roledescription=\"flowchart-v2\"] .edgeLabel rect{fill:#4b5563 !important;opacity:1 !important;} \
             &[aria-roledescription=\"flowchart-v2\"] .edgeLabel .label text{fill:#ffffff !important;} \
             &[aria-roledescription=\"gantt\"] .titleText{fill:#ffffff !important;} \
             &[aria-roledescription=\"gantt\"] .sectionTitle{fill:#ffffff !important;} \
             &[aria-roledescription=\"gantt\"] .task0,&[aria-roledescription=\"gantt\"] .task1, \
             &[aria-roledescription=\"gantt\"] .task2,&[aria-roledescription=\"gantt\"] .task3{fill:#8b949e !important;} \
             &[aria-roledescription=\"gantt\"] .taskText0,&[aria-roledescription=\"gantt\"] .taskText1, \
             &[aria-roledescription=\"gantt\"] .taskText2,&[aria-roledescription=\"gantt\"] .taskText3{fill:#111418 !important;} \
             &[aria-roledescription=\"gantt\"] .taskTextOutside0,&[aria-roledescription=\"gantt\"] .taskTextOutside1, \
             &[aria-roledescription=\"gantt\"] .taskTextOutside2,&[aria-roledescription=\"gantt\"] .taskTextOutside3{fill:#ffffff !important;} \
             &[aria-roledescription=\"gantt\"] .grid .tick{stroke:#8c8c8c !important;opacity:0.8 !important;} \
             &[aria-roledescription=\"gantt\"] .grid .tick text{fill:#ffffff !important;} \
             &[aria-roledescription=\"journey\"] text[fill=\"\"]{fill:#ffffff !important;} \
             &[aria-roledescription=\"c4\"] text[fill=\"#444444\"]{fill:#ffffff !important;} \
             &[aria-roledescription=\"c4\"] line[stroke=\"#444444\"]{stroke:#8b949e !important;} \
             &[aria-roledescription=\"radar\"] .radarTitle, \
             &[aria-roledescription=\"radar\"] .radarAxisLabel, \
             &[aria-roledescription=\"radar\"] .radarLegendText{fill:#ffffff !important;color:#ffffff !important;} \
             &[aria-roledescription=\"gitGraph\"] .branchLabel text, \
             &[aria-roledescription=\"gitGraph\"] .branchLabel tspan{paint-order:stroke;stroke:#000000;stroke-width:2.5px;stroke-linejoin:round !important;}', "
        } else {
            "themeCSS: '&[aria-roledescription=\"mindmap\"] .section-root>.label text{text-anchor:middle !important;} \
             .sections .cluster-label text,.sections .cluster-label tspan{fill:#333333 !important;} \
             .section-0 text,.section-1 text,.section-2 text,.section-3 text,.section-4 text, \
             .section-5 text,.section-6 text,.section-7 text,.section-8 text,.section-9 text, \
             .section-10 text,.section-11 text{fill:#333333 !important;} \
             text.task,text.task tspan,text.journey-section,text.journey-section tspan{fill:#333333 !important;}', "
        };
        // htmlLabels:false → 输出 <text> 而非 foreignObject：resvg 无法光栅化 foreignObject。
        let init = format!(
            "mermaid.initialize({{ startOnLoad: false, securityLevel: 'loose', \
             {theme_css}theme: '{theme}', htmlLabels: false, fontFamily: 'sans-serif', \
             flowchart: {{ htmlLabels: false }}, class: {{ htmlLabels: false }}, \
             journey: {{ htmlLabels: false, textPlacement: 'tspan' }}, state: {{ htmlLabels: false }}, \
             gantt: {{ fontSize: 14, sectionFontSize: 14 }} }}); 'ok'"
        );
        let call = format!(
            "globalThis.__veil_out = null; \
             globalThis.__veilErrorText = function(e) {{ \
               var message = String((e && e.message) || e); \
               var stack = (e && e.stack) ? String(e.stack) : ''; \
               return stack && stack !== message ? message + '\\n' + stack : message; \
             }}; \
             try {{ \
               mermaid.render({id}, {src}).then(\
                 function(r) {{ globalThis.__veil_out = {{ ok: globalThis.__veilFinalizeSvg(String(r.svg)) }}; }}, \
                 function(e) {{ globalThis.__veil_out = {{ err: globalThis.__veilErrorText(e) }}; }}\
               ); \
             }} catch(e) {{ \
               globalThis.__veil_out = {{ err: globalThis.__veilErrorText(e) }}; \
             }}; 'queued'",
            id = json_string(&id),
            src = json_string(source),
        );

        let started = Instant::now();
        self.deadline.set(Some(started + RENDER_TIMEOUT));
        let result = self.ctx.with(|ctx| -> Result<String, MermaidError> {
            run_script(&ctx, "init", &init)?;
            ctx.eval::<String, _>(call.as_str())
                .map_err(|e| MermaidError::Exec {
                    stage: ExecStage::Call,
                    detail: error_text(&ctx, e),
                })?;

            let mut idle = 0u32;
            loop {
                let probe: String = ctx
                    .eval(
                        "(function(){ var o = globalThis.__veil_out; \
                         if (!o) return '__VEIL_PENDING__'; \
                         return (o.ok !== undefined) ? ('S' + o.ok) : ('E' + o.err); })()",
                    )
                    .map_err(|e| MermaidError::Exec {
                        stage: ExecStage::Probe,
                        detail: error_text(&ctx, e),
                    })?;
                if probe == "__VEIL_PENDING__" {
                    if ctx.execute_pending_job() {
                        idle = 0;
                        continue;
                    }
                    // 微任务已空：推进被 shim 排队的定时器（若有）。
                    let flushed: i64 = ctx.eval("globalThis.__veilFlushTimers()").map_err(|e| {
                        MermaidError::Exec {
                            stage: ExecStage::FlushTimers,
                            detail: error_text(&ctx, e),
                        }
                    })?;
                    if flushed > 0 {
                        idle = 0;
                        continue;
                    }
                    idle += 1;
                    if idle > 3 {
                        return Err(MermaidError::NotReady {
                            detail: "render stalled: no pending microtasks".into(),
                        });
                    }
                } else if let Some(svg) = probe.strip_prefix('S') {
                    // viewBox 必须由 Mermaid 在修正后的 DOM 测量上自行计算；
                    // 不在 Rust 侧根据部分坐标重写最终尺寸。
                    return Ok(svg.to_string());
                } else if let Some(err) = probe.strip_prefix('E') {
                    return Err(MermaidError::Source {
                        detail: err.to_string(),
                    });
                }
                if started.elapsed() > RENDER_TIMEOUT {
                    return Err(MermaidError::Timeout {
                        duration: RENDER_TIMEOUT,
                    });
                }
            }
        });
        self.deadline.set(None);
        if result.is_err() {
            self.recover_needed = true;
        }
        result
    }
}
