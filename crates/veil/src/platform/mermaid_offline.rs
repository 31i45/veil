//! 离线 Mermaid 渲染适配层（唯一发行产物 veil.exe 的渲染器）。
//!
//! SVG 来自 QuickJS + mermaid.js（`veil-mermaid-offline`），全程在进程内完成，
//! 不发起任何网络请求。光栅化与导出用的 SVG 文本走同一条 resvg 管线。
//!
//! 惰性初始化：`OfflineMermaid::new()` 只构造空句柄，不 spawn 线程、不加载 QuickJS；
//! 首次 `request` / `render_blocking` 才创建 `MermaidEngine`。这样没有 Mermaid 块的
//! 文档不为未使用的引擎付空闲内存成本（见 evidence/decision/baseline.md §10）。

use std::collections::{HashMap, VecDeque};
use std::time::{Duration, Instant};

use veil_mermaid_offline::MermaidEngine;
use veil_ui::{MermaidStage, UiError};

/// 渲染产物（SVG 文本）缓存上限：条目数与字节数双限。
///
/// 动机（D5-07 实测）：同一源码重复渲染时，QuickJS + mermaid.js 仍要 ~80 ms/块。
/// 主题往返、同源多图、滚动回看（异步预览）都会再次请求同一源码；SVG 与 DPI
/// 无关，缓存后可跳过 JS 渲染，只付 resvg 光栅化成本。
const SVG_CACHE_MAX_BYTES: usize = 8 * 1024 * 1024;
const SVG_CACHE_MAX_ENTRIES: usize = 128;

/// FNV-1a 64：缓存键的一部分；碰撞时用完整 source 再核对一次，不会误命中。
fn fnv1a(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// 源码 + 主题 → SVG 文本的 FIFO 缓存（带字节/条目上限）。
struct SvgCache {
    entries: HashMap<(u64, bool), (String, String)>,
    order: VecDeque<(u64, bool)>,
    bytes: usize,
    max_bytes: usize,
    max_entries: usize,
}

impl SvgCache {
    fn new() -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            bytes: 0,
            max_bytes: SVG_CACHE_MAX_BYTES,
            max_entries: SVG_CACHE_MAX_ENTRIES,
        }
    }

    fn key(source: &str, dark: bool) -> (u64, bool) {
        (fnv1a(source.as_bytes()), dark)
    }

    fn get(&self, source: &str, dark: bool) -> Option<&str> {
        let (hash, dark) = Self::key(source, dark);
        self.entries
            .get(&(hash, dark))
            .and_then(|(stored, svg)| (stored == source).then_some(svg.as_str()))
    }

    fn put(&mut self, source: String, dark: bool, svg: String) {
        // 单条就超预算时不缓存，避免把其它可用条目全部逐出。
        if svg.len() > self.max_bytes {
            return;
        }
        let key = Self::key(&source, dark);
        if let Some((_, old)) = self.entries.remove(&key) {
            self.bytes = self.bytes.saturating_sub(old.len());
            self.order.retain(|k| *k != key);
        }
        self.bytes += svg.len();
        self.entries.insert(key, (source, svg));
        self.order.push_back(key);
        while self.entries.len() > 1
            && (self.bytes > self.max_bytes || self.entries.len() > self.max_entries)
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some((_, old)) = self.entries.remove(&oldest) {
                self.bytes = self.bytes.saturating_sub(old.len());
            }
        }
    }

    #[cfg(test)]
    fn total_bytes(&self) -> usize {
        self.bytes
    }
}

/// 离线引擎错误 → 视图层类型化错误；阶段分类保留，`Display` 文本不变。
fn map_mermaid_error(err: veil_mermaid_offline::MermaidError) -> UiError {
    use veil_mermaid_offline::MermaidError as M;
    let stage = match &err {
        M::WorkerSpawn { .. } => MermaidStage::Worker,
        M::Init { .. } | M::Script { .. } => MermaidStage::Init,
        M::Exec { .. } => MermaidStage::Exec,
        M::Timeout { .. } | M::SyncTimeout => MermaidStage::Timeout,
        M::NotReady { .. } => MermaidStage::NotReady,
        M::Source { .. } => MermaidStage::Source,
    };
    UiError::mermaid(stage, err.to_string())
}

/// 导出期同步渲染等待上限（离线本机渲染通常 < 1s）。
const BLOCKING_TIMEOUT: Duration = Duration::from_secs(30);

pub struct OfflineMermaid {
    /// 首次渲染请求时才创建；`None` 表示尚未初始化。
    engine: Option<MermaidEngine>,
    /// render_blocking 期间收到的其它块结果：暂存给下一次 poll，避免丢失。
    backlog: VecDeque<(String, Result<veil_ui::MermaidImage, UiError>)>,
    /// 缓存命中、等下一次 poll 转成位图的结果（保持 request 的非阻塞语义）。
    ready: VecDeque<(String, String)>,
    /// 已提交给引擎的 label → (源码, 主题)：回包时据此写入 SVG 缓存。
    pending: HashMap<String, (String, bool)>,
    cache: SvgCache,
    scale: f32,
    #[cfg(test)]
    cache_hits: usize,
}

impl OfflineMermaid {
    /// 惰性句柄：不 spawn、不加载 QuickJS，空闲进程零引擎成本。
    pub fn new() -> Self {
        Self {
            engine: None,
            backlog: VecDeque::new(),
            ready: VecDeque::new(),
            pending: HashMap::new(),
            cache: SvgCache::new(),
            scale: 2.0,
            #[cfg(test)]
            cache_hits: 0,
        }
    }

    /// 首次使用时创建离线引擎；创建失败返回可读错误，下次请求重试（可恢复）。
    fn ensure_engine(&mut self) -> Result<(), UiError> {
        if self.engine.is_some() {
            return Ok(());
        }
        let engine = MermaidEngine::new().map_err(map_mermaid_error)?;
        self.engine = Some(engine);
        Ok(())
    }

    /// SVG → 位图（并保留原始 SVG 文本供 HTML 导出内嵌）。
    fn convert(&self, svg: String) -> Result<veil_ui::MermaidImage, UiError> {
        let bmp = super::mermaid::svg_to_bitmap(&svg, self.scale)?;
        Ok(veil_ui::MermaidImage {
            data: bmp.data,
            width: bmp.width,
            height: bmp.height,
            svg_text: Some(svg),
            px_to_pt: bmp.px_to_pt,
        })
    }

    #[cfg(test)]
    fn engine_started(&self) -> bool {
        self.engine.is_some()
    }

    /// 命中缓存时登记一次命中计数（仅测试可观测）。
    fn note_hit(&mut self) {
        #[cfg(test)]
        {
            self.cache_hits += 1;
        }
    }

    /// 引擎回包：按 label 取回提交时的源码/主题，成功则写入 SVG 缓存。
    fn remember_source(&mut self, label: &str, svg: &str) {
        if let Some((source, dark)) = self.pending.remove(label) {
            self.cache.put(source, dark, svg.to_string());
        }
    }
}

impl Default for OfflineMermaid {
    fn default() -> Self {
        Self::new()
    }
}

impl veil_ui::MermaidRenderer for OfflineMermaid {
    fn request(&mut self, label: String, source: String, dark: bool) {
        if let Some(svg) = self.cache.get(&source, dark).map(str::to_string) {
            self.note_hit();
            self.ready.push_back((label, svg));
            return;
        }
        if let Err(e) = self.ensure_engine() {
            self.backlog.push_back((label, Err(e)));
            return;
        }
        if let Some(engine) = &self.engine {
            self.pending.insert(label.clone(), (source.clone(), dark));
            engine.submit(label, source, dark);
        }
    }

    fn poll(&mut self) -> Vec<(String, Result<veil_ui::MermaidImage, UiError>)> {
        let raw = match &self.engine {
            Some(engine) => engine.try_recv(),
            // 未初始化：没有在途渲染，只返回 backlog（含初始化失败的可读错误）。
            None => Vec::new(),
        };
        let mut out: Vec<_> = self.backlog.drain(..).collect();
        while let Some((label, svg)) = self.ready.pop_front() {
            out.push((label, self.convert(svg)));
        }
        for (label, res) in raw {
            if let Ok(svg) = &res {
                self.remember_source(&label, svg);
            } else {
                self.pending.remove(&label);
            }
            let img = res
                .map_err(map_mermaid_error)
                .and_then(|svg| self.convert(svg));
            out.push((label, img));
        }
        out
    }

    fn set_dpi_scale(&mut self, scale: f32) {
        // SVG 与 DPI 无关：缓存保留，缩放后只重新光栅化。
        self.scale = scale;
    }

    fn render_blocking(
        &mut self,
        label: String,
        source: String,
        dark: bool,
    ) -> Result<veil_ui::MermaidImage, UiError> {
        // 导出/测试走同步路径：不读缓存。mermaid.js 的 SVG 带调用序号 id
        // （`veil-mm-N`），跳过渲染会让后续 id 偏移，导出字节随调用顺序漂移；
        // 缓存只服务异步预览（`request`/`poll`），同步路径保持每次真实渲染。
        self.ensure_engine()?;
        if let Some(engine) = &self.engine {
            self.pending.insert(label.clone(), (source.clone(), dark));
            engine.submit(label.clone(), source, dark);
        }

        let deadline = Instant::now() + BLOCKING_TIMEOUT;
        loop {
            let raw = match &self.engine {
                Some(engine) => engine.try_recv(),
                None => Vec::new(),
            };
            for (l, res) in raw {
                if let Ok(svg) = &res {
                    self.remember_source(&l, svg);
                } else {
                    self.pending.remove(&l);
                }
                let img = res
                    .map_err(map_mermaid_error)
                    .and_then(|svg| self.convert(svg));
                if l == label {
                    return img;
                }
                self.backlog.push_back((l, img));
            }
            if Instant::now() > deadline {
                return Err(UiError::mermaid(
                    MermaidStage::Timeout,
                    format!("offline mermaid timeout: {label}"),
                ));
            }
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use veil_ui::MermaidRenderer;

    /// 端到端：离线引擎出 SVG → resvg 光栅化 → 位图 + 原始 SVG 一起返回。
    /// HTML/PDF 导出依赖这两个字段（矢量优先，位图兜底）。
    #[test]
    fn offline_render_yields_bitmap_and_svg() {
        let mut renderer = OfflineMermaid::new();
        let img = renderer
            .render_blocking("lbl".into(), "graph TD\n A[开始] --> B[结束]".into(), false)
            .expect("offline render");
        assert!(img.width > 0 && img.height > 0, "empty bitmap");
        assert_eq!(img.data.len(), img.width as usize * img.height as usize * 4);
        let svg = img.svg_text.as_deref().unwrap_or_default();
        assert!(svg.contains("<svg"), "svg text missing");
        assert!(svg.contains("<text"), "labels must be <text> for resvg");
    }

    /// D1 前置条件：`new()` 不创建引擎；首次渲染请求才初始化，之后立即可用。
    #[test]
    fn new_is_lazy_and_first_render_initializes_engine() {
        let mut renderer = OfflineMermaid::new();
        assert!(!renderer.engine_started(), "new() 不得创建离线引擎");
        assert!(renderer.poll().is_empty(), "未初始化时 poll 只返回 backlog");

        let img = renderer
            .render_blocking("lazy".into(), "graph TD\n A-->B".into(), false)
            .expect("首次 render_blocking 应触发惰性初始化并成功");
        assert!(img.width > 0 && img.height > 0);
        assert!(
            renderer.engine_started(),
            "首次渲染后引擎应已初始化，后续请求复用同一实例"
        );

        // 同一个实例继续服务异步预览请求。
        renderer.request(
            "lazy-preview".into(),
            "pie title x\n \"a\" : 1".into(),
            false,
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some((label, result)) = renderer
                .poll()
                .into_iter()
                .find(|(label, _)| label == "lazy-preview")
            {
                assert_eq!(label, "lazy-preview");
                assert!(result.expect("惰性初始化后异步预览可用").width > 0);
                break;
            }
            assert!(Instant::now() < deadline, "offline preview timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// 导出/测试的同步路径不读缓存：mermaid.js 的 SVG 带调用序号 id，
    /// 跳过渲染会让后续 id 偏移、导出字节随调用顺序漂移。同步结果仍写入缓存，
    /// 供异步预览复用。
    #[test]
    fn blocking_render_does_not_read_svg_cache() {
        let mut renderer = OfflineMermaid::new();
        let src = "graph TD\n A-->B";
        let first = renderer
            .render_blocking("export-a".into(), src.into(), false)
            .expect("首次导出渲染");
        let second = renderer
            .render_blocking("export-b".into(), src.into(), false)
            .expect("第二次导出渲染");
        assert_eq!(renderer.cache_hits, 0, "同步路径不得命中缓存");
        assert_eq!(first.data.len(), second.data.len(), "位图尺寸必须一致");
        assert!(
            renderer.cache.get(src, false).is_some(),
            "同步渲染结果必须写入缓存供预览复用"
        );
    }

    /// 异步 `request` 的缓存命中路径：不提交引擎，下一次 `poll` 直接给出位图。
    #[test]
    fn async_request_hits_svg_cache() {
        let mut renderer = OfflineMermaid::new();
        let src = "pie title x\n \"a\" : 1";
        renderer
            .render_blocking("seed".into(), src.into(), false)
            .expect("预热缓存");
        renderer.cache_hits = 0;

        renderer.request("hit".into(), src.into(), false);
        let hit = renderer
            .poll()
            .into_iter()
            .find(|(label, _)| label == "hit")
            .expect("缓存请求必须在同一次 poll 返回");
        assert!(hit.1.expect("缓存命中必须给出位图").width > 0);
        assert_eq!(renderer.cache_hits, 1);
    }

    /// 异步引擎回包写入缓存：首次 `request` 走引擎，成功后第二次同源请求直接命中。
    #[test]
    fn async_engine_result_is_cached_for_later_requests() {
        let src = "sequenceDiagram\n A->>B: hi";
        let mut renderer = OfflineMermaid::new();
        renderer.request("first".into(), src.into(), false);
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some((label, result)) = renderer
                .poll()
                .into_iter()
                .find(|(label, _)| label == "first")
            {
                assert_eq!(label, "first");
                result.expect("首次异步渲染必须成功");
                break;
            }
            assert!(Instant::now() < deadline, "异步首次渲染超时");
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(
            renderer.cache.get(src, false).is_some(),
            "引擎回包必须写入 SVG 缓存"
        );

        renderer.request("second".into(), src.into(), false);
        let second = renderer
            .poll()
            .into_iter()
            .find(|(label, _)| label == "second")
            .expect("第二次同源请求必须在下一次 poll 返回");
        assert!(second.1.expect("缓存命中必须给出位图").width > 0);
        assert_eq!(renderer.cache_hits, 1);
    }

    /// 缓存上限：超字节预算逐出最旧条目；同键覆盖不重复累计字节。
    #[test]
    fn svg_cache_evicts_oldest_and_stays_within_budget() {
        let mut cache = SvgCache::new();
        cache.max_bytes = 10;
        cache.max_entries = 10;
        cache.put("a".into(), false, "1234".into());
        cache.put("b".into(), false, "5678".into());
        assert_eq!(cache.entries.len(), 2);

        cache.put("c".into(), false, "90ab".into()); // 12 > 10：逐出最旧的 a
        assert_eq!(cache.entries.len(), 2, "超预算必须逐出旧条目");
        assert!(cache.get("a", false).is_none(), "最旧条目应被逐出");
        assert!(cache.get("b", false).is_some());
        assert!(cache.get("c", false).is_some());
        assert!(cache.total_bytes() <= 10, "总量不得超过字节预算");

        // 同键覆盖：先扣旧值再加新值。
        cache.put("c".into(), false, "x".into());
        assert_eq!(cache.entries.len(), 2);
        assert_eq!(cache.total_bytes(), 5, "覆盖后字节数应为 4 + 1");
        assert_eq!(cache.get("c", false), Some("x"));
    }

    /// 完整版请求矩阵：异步预览与同步导出都走本地引擎，互不干扰。
    #[test]
    fn offline_mermaid_preview_and_export_are_always_local() {
        let mut renderer = super::super::mermaid::mermaid_renderer();

        let exported = renderer
            .render_blocking("offline-export".into(), "graph TD\n A-->B".into(), false)
            .expect("blocking export must remain offline-capable");
        assert!(exported
            .svg_text
            .as_deref()
            .is_some_and(|s| s.contains("<svg")));

        renderer.request(
            "offline-preview".into(),
            "sequenceDiagram\n A->>B: local".into(),
            false,
        );
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some((label, result)) = renderer
                .poll()
                .into_iter()
                .find(|(label, _)| label == "offline-preview")
            {
                assert_eq!(label, "offline-preview");
                let preview = result.expect("async preview must remain offline-capable");
                assert!(preview
                    .svg_text
                    .as_deref()
                    .is_some_and(|s| s.contains("<svg")));
                break;
            }
            assert!(Instant::now() < deadline, "offline preview timed out");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// D5-07 产品级样本：异步预览路径的首次渲染（含引擎初始化）、引擎热态新图、
    /// 同源同主题重复请求三档耗时。重复请求走 SVG 缓存，只付 resvg 光栅化。
    ///
    /// cargo test -p veil --release --lib -- --ignored --nocapture perf_mermaid_cold_warm
    #[test]
    #[ignore = "性能探针，不参与常规门禁"]
    fn perf_mermaid_cold_warm() {
        let corpus = veil_mermaid_offline::corpus::MERMAID_11_12_CORPUS;
        assert!(corpus.len() >= 8, "corpus 样本不足：{}", corpus.len());

        // 逐块 request → poll：每张图一收到就丢弃，与 UI 交付位图后的生命周期一致。
        let one = |renderer: &mut OfflineMermaid,
                   label: String,
                   source: String,
                   limit: Duration|
         -> f64 {
            let t = Instant::now();
            renderer.request(label.clone(), source, false);
            loop {
                if let Some((_, res)) = renderer.poll().into_iter().find(|(l, _)| *l == label) {
                    let img = res.expect("corpus 样本必须可渲染");
                    assert!(img.width > 0 && img.svg_text.is_some());
                    break;
                }
                if Instant::now() > t + limit {
                    panic!("Mermaid 渲染超时：{label}");
                }
                std::thread::sleep(Duration::from_millis(2));
            }
            t.elapsed().as_secs_f64() * 1e3
        };
        fn median(v: &mut [f64]) -> f64 {
            v.sort_by(|x, y| x.partial_cmp(y).unwrap());
            v[v.len() / 2]
        }

        let mut renderer = OfflineMermaid::new();
        let first = one(
            &mut renderer,
            "cold-0".into(),
            corpus[0].1.into(),
            Duration::from_secs(10),
        );

        let mut cold = Vec::with_capacity(corpus.len() - 1);
        for (i, (_, source)) in corpus.iter().enumerate().skip(1) {
            cold.push(one(
                &mut renderer,
                format!("cold-{i}"),
                (*source).into(),
                Duration::from_secs(30),
            ));
        }
        let cold_med = median(&mut cold);

        let mut warm = Vec::with_capacity(corpus.len());
        for (i, (_, source)) in corpus.iter().enumerate() {
            warm.push(one(
                &mut renderer,
                format!("warm-{i}"),
                (*source).into(),
                Duration::from_secs(30),
            ));
        }
        let warm_med = median(&mut warm);
        assert_eq!(
            renderer.cache_hits,
            corpus.len(),
            "同源同主题重复请求必须全部命中缓存"
        );

        println!(
            "perf_mermaid n={} first_ms={first:.1} cold_med_ms={cold_med:.1} warm_med_ms={warm_med:.1} cache_hits={}",
            corpus.len(),
            renderer.cache_hits
        );
        println!(
            "PROBE name=perf_mermaid metric=first_ms value={first:.1} unit=ms samples={}",
            corpus.len()
        );
        println!("PROBE name=perf_mermaid metric=cold_med_ms value={cold_med:.1} unit=ms");
        println!("PROBE name=perf_mermaid metric=warm_med_ms value={warm_med:.1} unit=ms");

        // 回归上限（regression ceiling，不是目标值）：首次含 QuickJS/mermaid.js
        // 初始化，允许秒级；重复请求必须停在光栅化量级，只拦「缓存失效/重新初始化」类退化。
        assert!(first <= 5000.0, "首次渲染 {first:.1}ms 超上限 5000 ms");
        assert!(
            warm_med <= 100.0,
            "重复渲染中位 {warm_med:.1}ms 超上限 100 ms"
        );
        assert!(
            warm_med < cold_med * 0.5,
            "缓存命中后中位 {warm_med:.1}ms 应显著低于冷渲染 {cold_med:.1}ms"
        );
    }

    /// 语法错误：返回可读错误而不是 panic，且引擎可继续服务后续请求。
    #[test]
    fn offline_render_error_is_recoverable() {
        let mut renderer = OfflineMermaid::new();
        assert!(renderer
            .render_blocking("bad".into(), "graph TD\n A -->".into(), false)
            .is_err());
        let ok = renderer
            .render_blocking("good".into(), "pie title x\n \"a\" : 1".into(), true)
            .expect("recover");
        assert!(ok.width > 0);
    }
}
