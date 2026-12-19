use super::*;

pub(crate) enum ConfigSave {
    Theme,
    Window,
    RemoteImages,
    /// 完整写入：settings 模态 OK 时，把所有字段一次性写 config.toml。
    All,
}

/// 被挂起的操作意图：模态结论出来后才执行，避免阻塞事件循环。
pub(crate) enum PendingIntent {
    Close,
    New,
    Open,
    OpenRecent(PathBuf),
    /// 版本历史恢复（B8a）：未保存确认通过后把快照文本写回缓冲区。
    RestoreSnapshot(String),
}

/// 错误弹窗的重试语义：失败后用户点「重试」时应重新执行的动作。
/// 保留失败目标（路径），避免用户在弹窗里重试却落到另一个文件。
#[derive(Clone, Debug)]
pub(crate) enum ErrorPurpose {
    /// Ctrl+S 保存失败：重试写同一路径。
    Save,
    /// 另存为失败：重试写同一目标路径。
    SaveAs(PathBuf),
    /// 打开失败：重试读同一路径。
    Open(PathBuf),
    /// 启动即失败：重试读同一路径；其余出口为「打开其他文件」/关闭本窗口。
    Startup(PathBuf),
    /// 导出 HTML 失败：重试走同一导出流程（重新确认输出位置）。
    ExportHtml,
    /// 导出 PDF 失败：重试走同一导出流程。
    ExportPdf,
    /// 打印失败/中断：重试重新打开打印对话框。
    Print,
    /// 删除某份版本快照（B8a）：危险确认后按时间戳删除。
    HistoryDelete(u64),
    /// 清空版本历史（B8a）：危险确认后清空该文档目录。
    HistoryClear,
}

/// 模态用途：区分「未保存确认」（保存/不保存/取消）、错误弹窗（重试/取消）
/// 与外部变更选择（重新加载/保留当前/另存为/取消）。
#[derive(Clone, Debug)]
pub(crate) enum ModalPurpose {
    Unsaved,
    Error(ErrorPurpose),
    External,
    /// 关于弹窗：任何按钮都只关闭；主按钮额外打开官方 Release 页。
    About,
    /// 就地「允许远程图片（全局）」确认：主按钮放开全局开关并立即重排重试。
    RemoteImages,
}

/// 官方唯一入口：关于弹窗「打开项目主页」与「检查更新」共用。
pub(crate) const RELEASES_URL: &str = "https://github.com/31i45/veil/releases";

/// 诊断事件薄封装：veil-ui 单元测试并行运行，测试构建与 `diag` 共用串行锁，
/// 保证依赖事件内容的断言稳定；生产构建直接写入，不引入额外开销。
pub(crate) fn record_diag(kind: &'static str, detail: impl AsRef<str>) {
    #[cfg(test)]
    {
        let _guard = crate::diag::test_lock();
        crate::diag::record(kind, detail);
    }
    #[cfg(not(test))]
    crate::diag::record(kind, detail);
}

/// 应用内模态：规格 + 交互态 + 待执行意图（结论落地后整条替换）。
pub(crate) struct ActiveModal {
    pub(crate) spec: crate::view::modal::ModalSpec,
    pub(crate) state: crate::view::modal::ModalState,
    /// 未保存确认的挂起意图；错误弹窗无此意图（重试动作由 `purpose` 决定）。
    pub(crate) intent: Option<PendingIntent>,
    pub(crate) purpose: ModalPurpose,
}

/// 设置模态：承载 SettingsForm + 独立交互态 + 独立布局。
/// 与 ActiveModal 平行（不走 ModalSpec），因为设置模态有 10+ 可编辑表单控件。
pub(crate) struct SettingsModal {
    pub(crate) form: crate::view::settings::SettingsForm,
    pub(crate) state: crate::view::settings::SettingsState,
    pub(crate) layout: Option<crate::view::settings::SettingsLayout>,
    pub(crate) buttons: Vec<crate::view::modal::ModalButton>,
}

/// 文档视图 UI 组件状态（ADR-009 S6 C6）：chrome/大纲/查找栏/写作模式。
/// 四者是 UI 交互态，无数据互借，合并减少顶层字段。
pub(crate) struct UIState {
    /// 应用内模态（未保存确认等）：Some 时它是唯一输入接收者，绘制在最后一层。
    pub(crate) modal: Option<ActiveModal>,
    /// 设置模态（独立于 modal — 有 10+ 表单控件）。优先级高于 modal。
    pub(crate) settings: Option<SettingsModal>,
    /// 自绘 chrome（切片 15）：菜单/状态栏/滚动条交互态与标签缓存。
    pub(crate) chrome: Chrome,
    /// 大纲面板（P3-2）：标题条目、开关/滚动/悬停。
    pub(crate) outline: Outline,
    /// 文档内查找栏（P3-3）：查询、命中缓存与当前下标。
    pub(crate) search: Search,
    /// 快速打开浮层（阶段 1）：最近文件 + 当前目录候选。
    pub(crate) quick: QuickOpen,
    /// 右键上下文菜单（2f）：选区/链接/块三类上下文的瞬态菜单。
    pub(crate) ctx: crate::view::ctx_menu::CtxMenu,
    /// 写作模式与全文统计（阶段 1）。
    pub(crate) writing: WritingState,
    /// 表格视图态（B2）：用户拖动的列宽覆盖，纯视图，不写回文档。
    pub(crate) tables: TableView,
    /// 窗口焦点（光标表达）：true = 实心插入点，false = 空心框。
    /// 由 `WindowEvent::Focused` 经 `set_window_focused` 写入，默认聚焦。
    pub(crate) focused: bool,
    /// Details 块展开集合：id 在 set 里表示展开，不在里表示收起。
    /// spec 默认收起（空 set = 全收起）；open_default = true 的块在 refresh_index
    /// 后自动预塞进此集合，尊重 HTML `<details open>`。
    pub(crate) expanded_details: std::collections::HashSet<BlockId>,
    /// WYSIWYG 非活动态隐藏 Front Matter（REN-SWEEP-001）：光标是否停在
    /// Front Matter 块内（最近一次 `sync_frontmatter_at_caret` 的判定）。
    /// 状态翻转时触发几何重算，使块高在 0 与源码高之间切换。
    pub(crate) frontmatter_revealed: bool,
    /// 行内 `<details>` 展开集合（B3）：(块 id, `<details` 开标签的块内相对字节)。
    /// 默认收起（空集）；纯视图态，不写文档字节、不进撤销栈。
    pub(crate) expanded_inline_details: std::collections::HashSet<(BlockId, usize)>,
    /// 链接悬停浮层（N5）：(归一化目标 URL, 锚点屏幕 x, y)；None = 不显示。
    /// 由 `update_hover` 每次鼠标移动即时重算，无定时器。
    pub(crate) hover_link: Option<(String, f32, f32)>,
    /// 当前悬停浮层来自真实链接（而非 `<abbr title>`）：指针形状用（链接=手型）。
    pub(crate) hover_link_is_link: bool,
    /// 版本历史面板（N1/B8a）：左侧快照列表 + 正文区只读预览。
    pub(crate) history: History,
    /// 图片放大预览覆盖层：纯视图态，关闭后文档字节与光标不变。
    pub(crate) image_preview: Option<ImagePreview>,
    /// 正文焦点快照（键盘闭环）：最近一次处于正文模式时的光标/选区/滚动。
    /// `Esc` 关闭浮层后据此归还焦点，保证 caret/selection/scroll 与打开前一致。
    pub(crate) focus_return: Option<DocFocus>,
}

/// 正文焦点快照：`caret` 与 `selection` 用文档偏移表达，`scroll` 用视口像素。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DocFocus {
    pub(crate) caret: usize,
    pub(crate) selection: Option<Range>,
    pub(crate) scroll: f32,
}

/// 图片放大预览（覆盖层）：键为本地绝对路径或远程 URL（与行内图片缓存同键）。
/// `zoom = 1.0` 表示适应窗口；`pan` 为相对居中的屏幕像素偏移。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ImagePreview {
    pub(crate) key: String,
    /// 标题（图片 alt 原文；空串时标题只显示「图片预览」）。
    pub(crate) title: String,
    pub(crate) zoom: f32,
    pub(crate) pan: (f32, f32),
}

/// Mermaid 自动实时预览请求：后台本地渲染，回包后直接嵌进编辑界面的
/// LayoutEngine 管线（不经预览浮层）。
#[derive(Clone, Debug)]
pub(crate) struct PendingMermaidAuto {
    pub(crate) block_id: BlockId,
    pub(crate) source_hash: u64,
    /// 请求标签：`mermaid-auto:<hash>`，回包时原样带回用于匹配。
    pub(crate) label: String,
    pub(crate) dark: bool,
}

impl Default for UIState {
    fn default() -> Self {
        Self {
            modal: None,
            settings: None,
            chrome: Chrome::default(),
            outline: Outline::default(),
            search: Search::default(),
            quick: QuickOpen::default(),
            ctx: crate::view::ctx_menu::CtxMenu::default(),
            writing: WritingState::default(),
            tables: TableView::default(),
            focused: true,
            hover_link: None,
            hover_link_is_link: false,
            history: History::default(),
            image_preview: None,
            expanded_details: std::collections::HashSet::new(),
            expanded_inline_details: std::collections::HashSet::new(),
            frontmatter_revealed: false,
            focus_return: None,
        }
    }
}

/// 表格视图态（B2）：列宽覆盖 + 拖动会话 + 可读宽表平移。键为块 id，文档切换即清空。
/// 覆盖只在视图层生效：不写回 Markdown，不进入撤销栈。
#[derive(Default)]
pub(crate) struct TableView {
    /// 块 id → 各列宽（物理像素）；长度必须等于该表列数才被采纳。
    pub(crate) widths: HashMap<veil_core::BlockId, Vec<f32>>,
    /// 拖动会话：(块 id, 列下标, 起始鼠标 x, 起始列宽)。
    pub(crate) drag: Option<(veil_core::BlockId, usize, f32, f32)>,
    /// 可读宽表平移：块 id → 横向平移量（物理像素）。出现即表示该表进入
    /// 「不压缩列宽 + 横向平移」模式；值为 `[0, 表宽 - 可用宽]`。
    pub(crate) pan: HashMap<veil_core::BlockId, f32>,
    /// 横向滚动条拖动会话：(块 id, 指针相对滑块左沿的偏移)。
    pub(crate) scroll_drag: Option<(veil_core::BlockId, f32)>,
}

impl TableView {
    /// 覆盖内容的 FNV-1a 指纹（0 = 无覆盖）：作为表格缓存键的一部分。
    pub(crate) fn fingerprint(&self, id: veil_core::BlockId) -> u64 {
        match self.widths.get(&id) {
            None => 0,
            Some(ws) => {
                let mut h: u64 = 0xcbf2_9ce4_8422_2325;
                for w in ws {
                    for b in w.to_bits().to_le_bytes() {
                        h ^= b as u64;
                        h = h.wrapping_mul(0x1000_0000_01b3);
                    }
                }
                h
            }
        }
    }
}

/// 写作模式与全文统计（阶段 1）：纯视图开关 + 状态栏派生数字。
#[derive(Default)]
pub(crate) struct WritingState {
    /// 专注模式：非光标所在块整体压暗，仅视觉，不改真值。
    pub(crate) focus: bool,
    /// 打字机模式：光标行中心固定在视口高度 42% 处（仅 `scroll_to_caret` 生效）。
    /// 纯视图开关，不进配置文件，重启后回到默认关闭。
    pub(crate) typewriter: bool,
    /// 全文字数（中文口径），随 `refresh_index` 重算。
    pub(crate) words: usize,
}

/// 外部输入状态（ADR-009 S6 C4）：全部从系统/用户注入的输入信号。
/// 字段间无复杂借用冲突，主题代次（revs.theme）与 theme/system_dark 的耦合
/// 由 set_theme_mode / refresh_theme_visuals 统一处理，不跨子结构散落。
pub(crate) struct InputState {
    pub(crate) revs: Revs,
    pub(crate) mouse: PhysicalPosition<f64>,
    /// 是否已收到过真实指针事件（`CursorMoved`）。
    /// 初值 `(0,0)` 是 `PhysicalPosition` 的占位，不能当作"指针在左上角"参与命中带判定；
    /// 未收到指针事件前，chrome 一律视为不在带内（契约 §十一 第 4 条）。
    pub(crate) pointer_known: bool,
    pub(crate) mods: Mods,
    /// 有效缩放 = dpi_scale × user_zoom（一切排版/命中/光栅的唯一基准）。
    /// 打印期间被页帧 DPI 整体覆写（PrintState 保存/恢复）。
    pub(crate) scale: f32,
    /// winit 报告的 DPI 缩放原值；用户缩放不改变它，二者乘积写入 scale。
    pub(crate) dpi_scale: f32,
    /// 用户缩放因子（3c-2）：Ctrl+滚轮/捏合、Ctrl+=/-/0 与视图菜单；0.1 步进。
    /// 纸张打印不随它变（打印按页帧 DPI 覆写 scale）。
    pub(crate) user_zoom: f32,
    /// 高精度滚轮/触控板捏合的缩放累积量（像素）：每满一档阈值触发一次 0.1 步进。
    pub(crate) zoom_accum: f32,
    pub(crate) theme: Theme,
    pub(crate) system_dark: bool,
    /// 系统高对比度模式（跟随系统时覆盖 light/dark 外观）。
    pub(crate) high_contrast: bool,
    pub(crate) last_theme_check: Option<Instant>,
    /// 拖拽悬停文件（阶段 1）：仅驱动落点提示叠层；松开/离开窗口即清空。
    pub(crate) drop_file: Option<PathBuf>,
    /// 源码模式（Ctrl+/）：全文按 Markdown 源码排版。打印/导出恒按渲染态（见 `App::source_mode`）。
    pub(crate) source_mode: bool,
}

impl InputState {
    /// DPI 输入（窗口创建 / ScaleFactorChanged）：有效缩放随用户因子重算。
    pub(crate) fn set_dpi(&mut self, dpi: f32) {
        self.dpi_scale = dpi;
        self.scale = dpi * self.user_zoom;
    }
}

/// 持久化策略状态（ADR-009 S6 C3）：外部变更事实 + 自动保存调度 + 恢复/会话。
/// 两者总被同一路径访问（保存/外部变更轮询/自动保存到期检查），合并无借用冲突。
pub(crate) struct PersistState {
    /// 持久化事实（外部变更/冲突备份/自动保存挂起/活动时刻）：单一结构承载，
    /// 提示优先级只在 `Persist::status` 实现一次。
    pub(crate) persist: Persist,
    pub(crate) autosave: Autosave,
    /// 已写入恢复文件的快照哈希（0b）：内容未变不重复落盘；None = 磁盘无恢复副本。
    pub(crate) recovery_hash: Option<u64>,
    /// 恢复写盘上次失败时刻（0b）：退避重试的调度输入；成功/干净时归零。
    pub(crate) recovery_failed_at: Option<Instant>,
    /// 最近文件（0b）：首元素即会话恢复目标；打开/另存为成功时更新并落盘。
    pub(crate) recent: Vec<PathBuf>,
    /// 本会话最近一次成功保存的本地时间（`HH:MM`）：状态栏「已保存」文本的唯一来源。
    /// 只在落盘成功时刷新；失败/打开新文档（None）不得沿用旧值。
    pub(crate) last_saved_hhmm: Option<String>,
    /// 下次定时快照的最早时刻；None = 尚未开始计时（首次 dirty 即触发）。
    /// 节流窗口 30 min；保存成功后立即触发一次快照并重置 deadline。
    pub(crate) snapshot_deadline: Option<Instant>,
}

/// 快照节流间隔：默认 30 分钟（Autosave 2s 是"即时落盘"，快照是"版本历史"，
/// 两者职责不同；节流避免每次 keystroke 写盘）。
pub(crate) const SNAPSHOT_INTERVAL_MIN: u64 = 30;

/// 文档真值状态（ADR-009 S6 C2）：路径/编码标记/基线字节。
pub(crate) struct DocState {
    /// 关联文件路径（None = 草稿）；标题由此派生。
    pub(crate) path: Option<PathBuf>,
    /// 版本历史的稳定文档身份键（N1/B8a）：路径派生或未命名草稿会话 id。
    pub(crate) history_key: u64,
    /// 读入时的 BOM 标记，保存时还原。
    pub(crate) bom: bool,
    /// 上次保存的磁盘字节（或新建时的初始字节）：冲突检测的基线。
    pub(crate) baseline: Vec<u8>,
    /// 当前主题的导出样式快照（Ctrl+E 导出用）：在主题初始化/切换点同步更新，
    /// 使导出与屏幕配色一致；放在文档真值旁是因为导出对象就是当前文档。
    pub(crate) export_style: ExportStyle,
}

/// 未绘制区域的擦除色：取当前主题底色的 RGB（丢弃 alpha），
/// 由窗口类背景画刷在首帧覆盖前兜底，避免露出系统默认黑色。
#[cfg(any(windows, test))]
pub(crate) fn window_erase_rgb(bg: [u8; 4]) -> [u8; 3] {
    [bg[0], bg[1], bg[2]]
}

/// 首帧显示保护时限：呈现失败/无事件唤醒时也必须显示窗口，杜绝永久不可见。
const FIRST_FRAME_TIMEOUT: Duration = Duration::from_secs(1);

/// 首帧显示状态机（Task 5）：窗口以隐藏状态创建，首帧 `present` 成功后一次性显示；
/// 失败时由保护时限兜底显示。纯状态（无 winit/GUI），可独立单测。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct StartupGate {
    /// 隐藏起点：保护时限从此刻起算。
    started: Instant,
    revealed: bool,
}

impl StartupGate {
    pub(crate) fn new(now: Instant) -> Self {
        Self {
            started: now,
            revealed: false,
        }
    }

    /// 保护时限到期点（`next_wake` 据此登记唯一一次唤醒）。
    pub(crate) fn deadline(&self) -> Instant {
        self.started + FIRST_FRAME_TIMEOUT
    }

    #[cfg(test)]
    pub(crate) fn revealed(&self) -> bool {
        self.revealed
    }

    /// 首帧呈现结果：成功且尚未显示时返回 true（调用方执行一次显示）。
    /// 之后再次成功（尺寸变化触发的重复首帧）不再重复显示。
    pub(crate) fn on_present(&mut self, ok: bool) -> bool {
        if ok && !self.revealed {
            self.revealed = true;
            return true;
        }
        false
    }

    /// 保护时限到达：无论首帧是否成功都显示。已显示则返回 false。
    pub(crate) fn on_timeout(&mut self, now: Instant) -> bool {
        if !self.revealed && now >= self.deadline() {
            self.revealed = true;
            return true;
        }
        false
    }
}

/// 瞬态窗口/呈现状态（ADR-009 S6 C1）：6 个字段无交叉借用风险，单独子结构。
pub(crate) struct WindowState {
    pub(crate) window: Option<Arc<Window>>,
    pub(crate) surface: Option<Surface<Arc<Window>, Arc<Window>>>,
    /// softbuffer 已设置的 surface 尺寸。softbuffer 0.4 不暴露 `size()`，
    /// 因此由本状态跟踪；`present` 必须在 `buffer_mut()` 之前用它判断是否先 resize。
    pub(crate) surface_size: Option<(u32, u32)>,
    /// 跨帧复用的像素缓冲（P2）：尺寸不变时零分配，绘制结束整块拷入 surface。
    pub(crate) frame: Option<Frame>,
    pub(crate) scroll_y: f32,
    /// 滚动目标：on_wheel/PageUp/PageDown/Home/End/拖拽滚动条写 goal_y；
    /// 产品定位为「瞬时」，写入后立即同步 scroll_y，无插值。
    pub(crate) goal_y: f32,
    /// 垂直移动的目标列（goal column），上下移动时保持。
    pub(crate) goal_x: Option<f32>,
    /// 左键按住中：CursorMoved 转化为拖选（扩选）。
    pub(crate) dragging: bool,
    /// 最近一次正文左键：(时刻, 位置, 连续点击数 1..=3)，双击/三击判定依据。
    pub(crate) last_click: Option<(Instant, PhysicalPosition<f64>, u8)>,
    /// 打印会话态（3b）：Some 期间 win_size/viewport/绘制全部切换到打印页帧语义。
    pub(crate) print: Option<PrintState>,
    /// 无边框全屏（3c-3）：F11/视图菜单切换；Esc 不退出（Esc 只关菜单）。
    pub(crate) fullscreen: bool,
    /// 尺寸待处理（3e R2）：Resized 只置位，索引重建/重排合并到下一帧一次执行，
    /// 避免拖拽窗口时逐事件全量重建造成键盘输入积压。
    pub(crate) resize_pending: bool,
    /// 窗口可见性（3g）：最小化/失焦/Occluded 时置 false，阻止 RedrawRequested → render → paint 路径。
    pub(crate) visible: bool,
    /// 首帧守卫：Some 期间窗口仍隐藏，首帧成功/兜底超时后置 None 并显示（Task 5）。
    pub(crate) startup: Option<StartupGate>,
    /// 窗口外观效果（深色标题栏 + 擦除色 + 动效开关）已下发。
    /// 推迟到首帧呈现之后执行以缩短窗口创建段；擦除色必须在 `set_visible(true)`
    /// 之前落地，因此由显示前的唯一入口下发，该标记保证 present 重试/超时兜底只执行一次。
    pub(crate) effects_applied: bool,
    /// 已获准退出：仅当「关闭意图」真正执行后置 true，由 Shell 只移除当前窗口。
    pub(crate) exit_requested: bool,
    /// 用户请求新建独立窗口；Shell 消费后在主事件循环中创建另一个 App。
    pub(crate) new_window_requested: bool,
    /// 窗口几何有变更待落盘（3d）：移动/缩放期间只置位不写盘（避免拖动窗口时反复 IO），
    /// 退出出口统一保存一次后清零。
    pub(crate) geom_dirty: bool,
    /// 本次会话的实时几何：与 `config.window` 分开存放，最大化/最小化期间不写入，
    /// 避免把最大化尺寸覆盖成「上次常规尺寸」。
    pub(crate) geom: Option<WindowGeom>,
    /// 悬停过渡上一帧时刻（S6）：按 ~60fps 限频重绘，避免窗口空转。
    pub(crate) anim_last_frame: Option<Instant>,
    /// 最近一次绘制时编辑器光标位置：`tick` 用它判断「光标移动」是否已被
    /// 编辑路径自带的重绘覆盖，避免同一击键再补画一帧完全相同的画面。
    pub(crate) last_painted_caret: Option<usize>,
    /// 已写入窗口的标题缓存：脏标只在首次编辑翻转，后续击键跳过 SetWindowText。
    pub(crate) last_title: Option<String>,
    /// 状态栏提示的可见起点：(文本, 首次见到它的 tick 时刻)。同一条提示展示满
    /// `NOTICE_TTL` 后自动消退；换文本即重新计时。
    pub(crate) notice_seen: Option<(String, Instant)>,
    /// 已写入窗口的指针形状：变化时才调用 `set_cursor`，避免每次鼠标移动都下发。
    pub(crate) pointer: Option<winit::window::CursorIcon>,
    /// 代码块复制按钮的就地成功反馈：指向最近复制的块（按钮标签临时显示「已复制」）。
    pub(crate) code_copied: Option<BlockId>,
    /// 测试专用窗口尺寸覆盖：headless 测试无 winit 窗口，需要验证超宽窗口排版时注入。
    #[cfg(test)]
    pub(crate) test_size: Option<(u32, u32)>,
    /// 测试专用原生句柄：headless 无 winit 窗口时验证外观效果（擦除色）下发内容与时机。
    #[cfg(test)]
    pub(crate) test_native: Option<crate::theme::NativeWindow>,
    /// 测试 hook：`set_ime_area` 每次被调时的 (x, y, h) 坐标入栈。
    /// 无窗口（headless 单测）时同样记录——用于锁定候选窗锚点正确性。
    #[cfg(test)]
    pub(crate) ime_area_calls: Vec<(f32, f32, f32)>,
    /// 启动失败的可读详情：文档打开错误在 `App::new` 预置，窗口/呈现上下文创建失败时追加原始诊断。
    /// 仅在「首窗创建失败」时由 Shell 取走并作为致命错误上报；正常启动路径不消费。
    pub(crate) startup_error: Option<String>,
}
impl Default for WindowState {
    fn default() -> Self {
        Self {
            window: None,
            surface: None,
            surface_size: None,
            frame: None,
            scroll_y: 0.0,
            goal_y: 0.0,
            goal_x: None,
            dragging: false,
            last_click: None,
            print: None,
            fullscreen: false,
            resize_pending: false,
            visible: true,
            startup: None,
            effects_applied: false,
            exit_requested: false,
            new_window_requested: false,
            geom_dirty: false,
            geom: None,
            anim_last_frame: None,
            last_painted_caret: None,
            last_title: None,
            notice_seen: None,
            pointer: None,
            code_copied: None,
            #[cfg(test)]
            test_size: None,
            #[cfg(test)]
            test_native: None,
            #[cfg(test)]
            ime_area_calls: Vec::new(),
            startup_error: None,
        }
    }
}

impl WindowState {
    /// 取走启动失败详情（一次性）：Shell 只在首窗创建失败时消费。
    pub(crate) fn take_startup_error(&mut self) -> Option<String> {
        self.startup_error.take()
    }
}

/// 首帧呈现后才执行的非关键启动工作：不影响首帧内容，但必须保留语义
/// （最近文件仍会登记、文件监听仍会启动，只是晚到首帧之后）。
#[derive(Default)]
pub(crate) struct DeferredStartup {
    /// 待登记并落盘的最近文件路径（`App::new` 时的当前文档）。
    pub(crate) note_opened: Option<PathBuf>,
    /// 是否需要在首帧后启动文件监听。
    pub(crate) watch: bool,
}
