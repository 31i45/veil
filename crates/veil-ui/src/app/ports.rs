use super::*;

/// 系统剪贴板抽象：实现由产品层（veil）注入，本层不依赖具体剪贴板库（INSTANCE §6）。
pub trait Clipboard {
    fn get(&mut self) -> Option<String>;
    fn set(&mut self, text: &str);
    /// 富文本（HTML）读取（切片 11）：默认 None，纯文本实现无需改动。
    /// 产品层接入系统 HTML 剪贴板；粘贴时优先于纯文本（HTML→Markdown）。
    fn get_html(&mut self) -> Option<String> {
        None
    }
    /// 位图读取（切片 14）：默认 None；无文本/HTML 时粘贴图片落盘并插入链接。
    fn get_image(&mut self) -> Option<ImageData> {
        None
    }
    /// 文件列表读取（资源管理器 Ctrl+C 复制的文件）：默认空。
    /// 系统剪贴板的文件复制同时会附带路径文本，故粘贴时须先于文本分支判定，
    /// 否则粘出来的是路径字符串而不是图片。
    fn get_files(&mut self) -> Vec<PathBuf> {
        Vec::new()
    }
}

/// 文件读写抽象：实现由产品层（veil）注入（同 Clipboard 模式，INSTANCE §6）。
/// 字节级接口：BOM/UTF-8 编解码为本层纯逻辑（docio），实现只做字节搬运。
/// `save` 须原子（产品层用 tmp+rename）：任何失败不得留下半截文件。
pub trait FileStore {
    fn load(&mut self, path: &Path) -> Result<Vec<u8>, UiError>;
    fn save(&mut self, path: &Path, data: &[u8]) -> Result<(), UiError>;
    /// 列出目录内的普通文件（快速打开，阶段 1）：只做 IO，不排序/不按扩展名过滤
    /// （候选语义在视图层）。默认空实现：测试与不关心文件树的实现无需改动。
    fn list_files(&mut self, _dir: &Path) -> Result<Vec<PathBuf>, UiError> {
        Ok(Vec::new())
    }
}

/// 本地时钟抽象（信任显性化）：状态栏「已保存 HH:MM」的时间来源。
/// 由产品层注入（Windows 走手写 Win32 `GetLocalTime`），本层不依赖任何系统时间 API，
/// 测试注入固定时钟即可断言文案。返回值须为两位补零的 `HH:MM`。
pub trait Clock {
    fn local_hhmm(&self) -> String;
    /// 快照时间戳的本地展示文本（`YYYY-MM-DD HH:MM:SS`）。默认按 UTC 派生，
    /// 产品层可覆写为本地时区；测试注入固定值即可断言文案。
    fn local_datetime(&self, ts_ms: u64) -> String {
        format_unix_ms_utc(ts_ms)
    }
}

/// Unix 毫秒 → `YYYY-MM-DD HH:MM:SS`（UTC）。快照列表的兜底格式：
/// 不依赖系统时区，保证 headless 测试与跨平台文案稳定。
pub fn format_unix_ms_utc(ts_ms: u64) -> String {
    let secs = (ts_ms / 1000) as i64;
    let sod = secs.rem_euclid(86_400);
    let days = secs.div_euclid(86_400);
    // Howard Hinnant civil_from_days：1970-01-01 起的天数 → 公历日期
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02} {:02}:{:02}:{:02}",
        sod / 3600,
        (sod % 3600) / 60,
        sod % 60
    )
}

/// 文件对话框抽象（切片 15）：实现由产品层（veil）注入，本层不依赖具体 GUI 框架。
/// 取消（用户关闭对话框）返回 None；路径选择成功后由 shell 负责读写与状态切换。
pub trait FileDialog {
    fn open_markdown(&mut self) -> Option<PathBuf>;
    /// 另存为对话框。`suggested` 可为完整路径（含目录，用于定位到文档所在目录），
    /// 也可为裸文件名（草稿首次保存）：平台层负责补上用户「文档」目录。
    fn save_markdown(&mut self, suggested: &str) -> Option<PathBuf>;
    /// 选择图片文件（2f 插入图片入口）。默认 None：不关心图片的实现无需改动。
    fn open_image(&mut self) -> Option<PathBuf> {
        None
    }
    /// 导出目标对话框：每次导出都调用（导出是显式副作用，不复用源文件目录）。
    /// `ext` 为扩展名（`html` / `pdf`），决定标题与过滤器；`suggested` 语义同
    /// `save_markdown`。默认 None：不实现导出的平台视为取消，不产生输出。
    fn save_export(&mut self, _suggested: &str, _ext: &str) -> Option<PathBuf> {
        None
    }
    /// 导出纯文本（诊断信息）保存对话框：默认 None（视为取消）。
    /// `ext` 为扩展名（如 `txt`），决定过滤器与默认后缀。
    fn save_text(&mut self, _suggested: &str, _ext: &str) -> Option<PathBuf> {
        None
    }
}

/// 外部文件变更事件（切片 16）：只关心当前关联文件，不携带路径。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FileEvent {
    /// 内容被写入/替换（外部编辑器的原子保存也算）。
    Changed,
    /// 文件被删除或改名离开原路径。
    Removed,
}

/// 文件系统监听抽象（切片 16）：实现由产品层（veil）注入 notify，本层只做策略。
/// 实现须监听目标文件的父目录并过滤目标名，以兼容「tmp + rename」式原子保存；
/// `poll` 非阻塞取走事件，无事件返回空。
pub trait FileWatcher {
    fn watch(&mut self, path: &Path) -> Result<(), UiError>;
    fn unwatch(&mut self);
    fn poll(&mut self) -> Vec<FileEvent>;
}

/// HTML 导出抽象：实现由产品层（veil）注入（同 FileStore 模式，INSTANCE §6）。
/// 成功返回产物路径；草稿无路径等可预期失败返回 Err（调用方走 stderr，不崩溃）。
/// `style` 是当前主题的不可变快照（值传递）：导出器无需感知 Theme/App，只按色值出样式。
pub trait Exporter {
    /// `target` 为调用方已选定的输出路径（草稿态经对话框选定）；None 表示沿用
    /// 源文件同目录同名规则（`source_path.with_extension("html")`）。
    /// `mermaids` 是已光栅化的 Mermaid 渲染结果（BlockId → MermaidImage）。
    /// None 或空时，Mermaid 块降级为源码代码围栏。
    fn export_html(
        &mut self,
        session: &veil_core::Session,
        style: ExportStyle,
        source_path: Option<&Path>,
        target: Option<&Path>,
        mermaids: Option<&std::collections::HashMap<veil_core::BlockId, crate::MermaidImage>>,
    ) -> Result<PathBuf, UiError>;
}

/// 用系统默认程序打开链接：实现由产品层（veil）注入（同 Clipboard 模式）。
/// `Err(UiError)` 的 `Display` 是可直接展示给用户的失败原因（不崩溃、不吞错）。
pub trait UrlOpener {
    fn open_url(&mut self, url: &str) -> Result<(), UiError>;
}

/// IME 组合窗/候选窗锚点纠正：实现由产品层（veil）注入，纯 UI 层不写 Win32。
///
/// 为什么需要：winit 0.30 把 `COMPOSITIONFORM.ptCurrentPos` 写在光标矩形底部
/// （`y + height`），候选窗却用顶部；两者不一致会让系统组合窗低一行。
/// `x/y` 是光标区域左上角，`w/h` 是区域尺寸（物理像素），与 `set_ime_cursor_area` 同语义。
pub trait ImeAnchor {
    fn correct(&mut self, hwnd: isize, x: f64, y: f64, w: f64, h: f64);
}

/// 默认空实现：headless 测试与不关心 IME 的平台无需改动。
pub struct NoopImeAnchor;

impl ImeAnchor for NoopImeAnchor {
    fn correct(&mut self, _hwnd: isize, _x: f64, _y: f64, _w: f64, _h: f64) {}
}

/// 取窗口原生句柄（Win32 HWND）；非 Windows 或句柄不可用时返回 None。
#[cfg(windows)]
pub(super) fn window_hwnd(w: &Window) -> Option<isize> {
    match w.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(not(windows))]
pub(super) fn window_hwnd(_w: &Window) -> Option<isize> {
    None
}

/// 链接协议白名单：只放行 http/https/mailto/tel（大小写不敏感，允许前导空白）。
/// 为什么：链接文本来自文档内容（不可信输入），相对路径、`file:`、`javascript:` 等
/// 一旦交给系统 shell 就是任意本地程序/脚本执行入口，故一律拒绝。
/// scheme 提取与导出/剪贴板共用 `veil_core::link_scheme`（含实体/百分号/控制字符混淆还原）。
/// 应用内锚点（`#...`）不归本端口处理（由锚点跳转任务负责），调用方须先自行忽略。
pub fn url_is_openable(url: &str) -> bool {
    matches!(
        veil_core::link_scheme(url).as_deref(),
        Some("http" | "https" | "mailto" | "tel")
    )
}

/// 链接目标归一化：GFM 裸链接补全为可直接使用的目标——
/// 裸链接目标的归一化（`www.example.com` → `http://…`，裸邮箱 → `mailto:…`）。
/// 实现已下沉到 `veil_core`，此处仅重导出以保持 `veil_ui::normalize_link_url` 路径。
pub use veil_core::normalize_link_url;

/// 崩溃恢复草稿存储（0b）：单槽字节读写，实现由产品层注入（应用数据目录单文件）。
/// `save` 须原子（tmp+rename）：恢复文件自身半截比没有更糟。
/// `load` 在无恢复文件时返回 Err（正常状态）；`clear` 在文件不存在时视为成功。
pub trait RecoveryStore {
    fn load(&mut self) -> Result<Vec<u8>, UiError>;
    fn save(&mut self, data: &[u8]) -> Result<(), UiError>;
    fn clear(&mut self) -> Result<(), UiError>;
}

/// 会话状态存储（0b）：最近文件小文本读写（形状同 ConfigStore，语义独立）。
/// 实现由产品层注入；`load` 在文件不存在时返回 Err（首次运行属正常）。
pub trait SessionStore {
    fn load(&mut self) -> Result<String, UiError>;
    fn save(&mut self, text: &str) -> Result<(), UiError>;
}

/// 单份版本快照的元数据（N1）：时间戳 + 内容哈希 + 字节数。
/// `ts_ms` 同时是槽名（目录内唯一），`hash` 用于去重与损坏校验，`bytes` 供列表展示。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SnapshotMeta {
    pub ts_ms: u64,
    pub hash: u64,
    pub bytes: u64,
}

/// 快照内容哈希（FNV-1a 64）：产品层写元数据/校验与 UI 去重共用同一实现。
pub fn content_hash(data: &[u8]) -> u64 {
    recovery::fnv64(data)
}

/// 版本历史快照存储（N1）：多槽、按文档稳定身份分目录、原子写。
/// 实现由产品层注入；snapshot_text 是 Markdown 源码纯文本。
///
/// 稳定身份键（`doc_key`）由调用方按「规范化绝对路径」或「未命名草稿会话 id」派生；
/// 实现不得把内容哈希当目录键（内容一变历史就碎成多个目录）。
pub trait SnapshotStore {
    /// 保存一份快照；同一内容（哈希相同）不重复写，返回既有元数据。
    fn save_snapshot(&mut self, doc_key: u64, snapshot_text: &str)
        -> Result<SnapshotMeta, UiError>;
    /// 列出某文档的全部快照，按时间倒序（最新在前）。损坏/缺失项跳过而不是报错。
    fn list_snapshots(&mut self, doc_key: u64) -> Result<Vec<SnapshotMeta>, UiError>;
    /// 读取某槽纯文本；缺失/校验失败返回可读错误（调用方展示错误态，不崩溃）。
    fn read_snapshot(&mut self, doc_key: u64, ts_ms: u64) -> Result<String, UiError>;
    /// 删除某槽（快照 + 元数据）；已不存在视为成功。
    fn delete_snapshot(&mut self, doc_key: u64, ts_ms: u64) -> Result<(), UiError>;
    /// 清空某文档全部快照，返回删除份数。
    fn clear_snapshots(&mut self, doc_key: u64) -> Result<usize, UiError>;
    /// 删除某文档最旧的 N 槽（超出保留上限时调用）。
    fn prune(&mut self, doc_key: u64, keep_newest: usize) -> Result<usize, UiError>;
    /// 未命名草稿首次保存：把临时会话键的快照迁移到路径键目录，返回迁移份数。
    /// 目标目录已有同内容快照时去重跳过。
    fn migrate_key(&mut self, from: u64, to: u64) -> Result<usize, UiError>;
}

/// 持久化能力打包（0b）：崩溃恢复 + 会话/最近文件 + 版本快照。与 ThemeEnv 同模式，
/// 避免 run/App::new 参数继续膨胀。
pub struct PersistEnv {
    pub recovery: Box<dyn RecoveryStore>,
    pub session: Box<dyn SessionStore>,
    pub snapshot: Box<dyn SnapshotStore>,
}

/// 启动即失败：产品层无法读取目标文件时，以空白草稿开窗并让首帧弹出应用内错误模态。
#[derive(Clone, Debug)]
pub struct StartupError {
    /// 读取失败的目标路径（「重试」重读同一文件）。
    pub path: PathBuf,
    /// 弹窗标题（产品层传 `t(Key::MainOpenFailedTitle)`）。
    pub title: String,
    /// 已含路径/原因/下一步的正文（产品层传 `open_failure_text`）。
    pub message: String,
}

impl std::fmt::Display for StartupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // message 已含路径/原因/下一步；title 提供「打开失败」这类归因标签。
        write!(f, "{}：{}", self.title, self.message)
    }
}

impl std::error::Error for StartupError {}
