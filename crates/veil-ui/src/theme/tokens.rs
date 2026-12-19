//! 调色板与主题判定：语法色板、共享灰阶、亮/暗/高对比度主题与导出快照。

use std::io::Cursor;
use std::sync::OnceLock;

use super::config::ThemeMode;

/// 代码块语法高亮色板。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct SyntaxColors {
    pub keyword: [u8; 3],
    pub string: [u8; 3],
    pub comment: [u8; 3],
    pub number: [u8; 3],
    pub function: [u8; 3],
    pub type_name: [u8; 3],
    pub punctuation: [u8; 3],
}

/// plist 解析失败时的兜底色板：与 `nord_light.tmTheme` 的浅色取值逐 token 同源，
/// 避免兜底路径与正常路径出现两套色（一致性由测试锁定）。
const SYNTAX_FALLBACK: SyntaxColors = SyntaxColors {
    keyword: [47, 107, 138],
    string: [76, 122, 79],
    comment: [97, 110, 136],
    number: [122, 90, 140],
    function: [44, 122, 134],
    type_name: [44, 122, 112],
    punctuation: [59, 66, 82],
};

impl SyntaxColors {
    /// 默认色板（LayoutEngine 无主题时的兜底）。
    /// 与 Theme::light().syntax 同源：都从 nord_light.tmTheme 加载，保证一致。
    pub fn default_light() -> Self {
        static CACHE: OnceLock<SyntaxColors> = OnceLock::new();
        *CACHE.get_or_init(|| {
            Self::from_tmtheme_bytes(include_bytes!("../../assets/themes/nord_light.tmTheme"))
        })
    }

    /// 从 .tmTheme plist 字节直接解析出 Veil 的 7 字段色板。
    /// syntect 5.x 的 ScopeSelector 没有 Display，无法可靠提取 scope 字符串做前缀匹配，
    /// 所以这里绕开 syntect Theme 遍历，直接用 plist crate 按 "<scope> → <fg color>" 解析。
    ///
    /// 我们的 tmTheme 只包含恰好 7 条规则（keyword/comment/string/constant.numeric/
    /// entity.name.function/entity.name.type/punctuation），所以用 plist 匹配 key 前缀即可。
    /// 未匹配到的字段保留兜底值（与浅色 tmTheme 取值一致的常量）。
    pub(crate) fn from_tmtheme_bytes(bytes: &[u8]) -> Self {
        let mut out = SYNTAX_FALLBACK;

        let cursor = Cursor::new(bytes);
        let root = match plist::Value::from_reader_xml(cursor) {
            Ok(v) => v,
            Err(e) => {
                eprintln!("[theme] plist 解析失败: {e}");
                return out;
            }
        };

        // tmTheme 顶层是 dict → "settings" 数组 → 跳过第一个全局 settings dict → 遍历 scope rule dicts
        let Some(root_dict) = root.as_dictionary() else {
            return out;
        };
        let Some(settings_arr) = root_dict.get("settings").and_then(|v| v.as_array()) else {
            return out;
        };

        for dict in settings_arr.iter().skip(1) {
            let Some(d) = dict.as_dictionary() else {
                continue;
            };
            // scope 字符串
            let Some(scope_str) = d.get("scope").and_then(|v| v.as_string()) else {
                continue;
            };
            // foreground 颜色 "#RRGGBB"
            let Some(style) = d.get("settings").and_then(|v| v.as_dictionary()) else {
                continue;
            };
            let Some(fg_hex) = style.get("foreground").and_then(|v| v.as_string()) else {
                continue;
            };

            let rgb = match parse_hex_color(fg_hex) {
                Some(c) => c,
                None => continue,
            };

            if scope_str.starts_with("keyword") {
                out.keyword = rgb;
            } else if scope_str.starts_with("comment") {
                out.comment = rgb;
            } else if scope_str.starts_with("string") {
                out.string = rgb;
            } else if scope_str.starts_with("constant.numeric")
                || scope_str.starts_with("constant.language")
                || scope_str.starts_with("constant.character")
            {
                out.number = rgb;
            } else if scope_str.starts_with("entity.name.function")
                || scope_str.starts_with("support.function")
            {
                out.function = rgb;
            } else if scope_str.starts_with("entity.name.type")
                || scope_str.starts_with("storage.type")
                || scope_str.starts_with("support.type")
                || scope_str.starts_with("entity.name.class")
            {
                out.type_name = rgb;
            } else if scope_str.starts_with("punctuation") {
                out.punctuation = rgb;
            }
        }
        out
    }
}

fn parse_hex_color(hex: &str) -> Option<[u8; 3]> {
    // "#RRGGBB" 或 "RRGGBB" 或 "#RRGGBBAA"
    let hex = hex.trim_start_matches('#');
    if hex.len() < 6 {
        return None;
    }
    let r = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let g = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let b = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some([r, g, b])
}

/// 共享调色板：三主题共用的中性灰阶登记表与色相锚点（唯一来源）。
///
/// 高对比度主题不再手写第二套色值：中性槽位取自 [`NEUTRAL_REGISTRY`]，彩色槽位由
/// [`LINK`] / [`DANGER`] / [`ACCENT`] / [`MARK`] 等锚点按 WCAG 对比度门禁确定性派生。
/// 亮度/对比度函数同样放在此处，测试直接复用，避免测试与实现各写一套公式。
mod shared_palette {
    /// 中性灰阶（R=G=B）登记表：三主题出现的每个纯中性值都在此逐字节登记。
    pub(super) const GRAY_0: [u8; 3] = [0, 0, 0];
    pub(super) const GRAY_10: [u8; 3] = [10, 10, 10];
    pub(super) const GRAY_15: [u8; 3] = [15, 15, 15];
    pub(super) const GRAY_20: [u8; 3] = [20, 20, 20];
    pub(super) const GRAY_25: [u8; 3] = [25, 25, 25];
    pub(super) const GRAY_30: [u8; 3] = [30, 30, 30];
    pub(super) const GRAY_38: [u8; 3] = [38, 38, 38];
    pub(super) const GRAY_40: [u8; 3] = [40, 40, 40];
    pub(super) const GRAY_42: [u8; 3] = [42, 42, 42];
    pub(super) const GRAY_45: [u8; 3] = [45, 45, 45];
    pub(super) const GRAY_49: [u8; 3] = [49, 49, 49];
    pub(super) const GRAY_50: [u8; 3] = [50, 50, 50];
    pub(super) const GRAY_58: [u8; 3] = [58, 58, 58];
    pub(super) const GRAY_110: [u8; 3] = [110, 110, 110];
    pub(super) const GRAY_130: [u8; 3] = [130, 130, 130];
    pub(super) const GRAY_160: [u8; 3] = [160, 160, 160];
    pub(super) const GRAY_180: [u8; 3] = [180, 180, 180];
    pub(super) const GRAY_190: [u8; 3] = [190, 190, 190];
    pub(super) const GRAY_200: [u8; 3] = [200, 200, 200];
    pub(super) const GRAY_220: [u8; 3] = [220, 220, 220];
    pub(super) const GRAY_225: [u8; 3] = [225, 225, 225];
    pub(super) const GRAY_245: [u8; 3] = [245, 245, 245];
    pub(super) const GRAY_248: [u8; 3] = [248, 248, 248];
    pub(super) const GRAY_255: [u8; 3] = [255, 255, 255];

    /// 登记表全集：测试据它校验「任何中性色都必须登记过」。
    #[allow(dead_code)] // 运行时按名取常量，本表只服务于登记校验
    pub(super) const NEUTRAL_REGISTRY: &[[u8; 3]] = &[
        GRAY_0, GRAY_10, GRAY_15, GRAY_20, GRAY_25, GRAY_30, GRAY_38, GRAY_40, GRAY_42, GRAY_45,
        GRAY_49, GRAY_50, GRAY_58, GRAY_110, GRAY_130, GRAY_160, GRAY_180, GRAY_190, GRAY_200,
        GRAY_220, GRAY_225, GRAY_245, GRAY_248, GRAY_255,
    ];

    /// 功能边界专用档（L* 55.19）：输入框/按钮/滚动条可操作态的强描边。
    /// 不在既有灰阶登记表内，也不是新色相——沿用冷调偏移族（B−R = 18 ≤ 19）。
    pub(super) const BORDER_STRONG_LIGHT: [u8; 3] = [125, 133, 143];
    /// 功能边界专用档（L* 52.61）：深色主题的同一语义槽位（B−R = 16）。
    pub(super) const BORDER_STRONG_DARK: [u8; 3] = [120, 126, 136];

    /// 共享色相锚点（均取自浅色主题既有值）。
    pub(super) const LINK: [u8; 3] = [43, 108, 176];
    pub(super) const DANGER: [u8; 3] = [178, 34, 34];
    pub(super) const ACCENT: [u8; 3] = [43, 108, 176];
    pub(super) const SELECTION: [u8; 3] = [40, 110, 210];
    pub(super) const MARK: [u8; 3] = [255, 247, 153];

    /// 三字节色 → 四字节（含 alpha）。
    pub(super) const fn rgba(rgb: [u8; 3], alpha: u8) -> [u8; 4] {
        [rgb[0], rgb[1], rgb[2], alpha]
    }

    /// 三字节色 → 不透明四字节色。
    pub(super) const fn opaque(rgb: [u8; 3]) -> [u8; 4] {
        rgba(rgb, 255)
    }

    /// WCAG 2.x 相对亮度（sRGB → 线性）。
    pub(super) fn luminance(rgb: [u8; 3]) -> f32 {
        let ch = |v: u8| {
            let u = v as f32 / 255.0;
            if u <= 0.039_28 {
                u / 12.92
            } else {
                ((u + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * ch(rgb[0]) + 0.7152 * ch(rgb[1]) + 0.0722 * ch(rgb[2])
    }

    /// WCAG 对比度 `(L1+0.05)/(L2+0.05)`，1.0（同色）~ 21.0（黑白）。
    pub(super) fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        let (l1, l2) = (luminance(a), luminance(b));
        let (hi, lo) = if l1 > l2 { (l1, l2) } else { (l2, l1) };
        (hi + 0.05) / (lo + 0.05)
    }

    /// 把 `fg` 按整数通道向白色混合 `step/255`：`step=0` 为原色，`step=255` 为纯白。
    /// 全程整数运算（四舍五入），无浮点累积，跨平台逐字节一致。
    pub(super) fn mix_toward_white(fg: [u8; 3], step: u32) -> [u8; 3] {
        let blend = |v: u8| (((v as u32) * (255 - step) + 255 * step + 127) / 255) as u8;
        [blend(fg[0]), blend(fg[1]), blend(fg[2])]
    }

    /// 向白色逐档提亮，返回第一个在 `bg` 上达到 `min_ratio` 的颜色。
    ///
    /// 按 `1/255` 步进，命中即返回，因此既确定性又「刚好够」——不会越过门禁太多。
    pub(super) fn lift_on(fg: [u8; 3], bg: [u8; 3], min_ratio: f32) -> [u8; 3] {
        (0..=255u32)
            .map(|step| mix_toward_white(fg, step))
            .find(|c| contrast(*c, bg) >= min_ratio)
            .unwrap_or([255, 255, 255])
    }

    /// 由 [`MARK`] 向黑色等比压暗，返回白色前景压在其上 ≥ `white_ratio` 的最亮颜色。
    pub(super) fn shade_mark_to(white_ratio: f32) -> [u8; 3] {
        (0..=255u32)
            .rev()
            .map(|step| {
                let dark = |v: u8| (((v as u32) * step + 127) / 255) as u8;
                [dark(MARK[0]), dark(MARK[1]), dark(MARK[2])]
            })
            .find(|c| contrast([255, 255, 255], *c) >= white_ratio)
            .unwrap_or([0, 0, 0])
    }
}

/// WCAG 对比度（供视觉门禁共用，避免各写一套公式）。
#[cfg(test)]
pub(crate) fn contrast_ratio(a: [u8; 3], b: [u8; 3]) -> f32 {
    shared_palette::contrast(a, b)
}

/// 把 `fg` 向白色逐档提亮到在 `bg` 上 ≥ `min_ratio` 的最小命中色（确定性、无浮点累积）。
pub(crate) fn lift_to_contrast(fg: [u8; 3], bg: [u8; 3], min_ratio: f32) -> [u8; 3] {
    shared_palette::lift_on(fg, bg, min_ratio)
}

/// 调色板：正文/ chrome / 交互态全套颜色。浅色值与原硬编码常量逐字节一致（视觉不回退）。
///
/// **约束**：本结构体所有字段必须为颜色值（[u8; 3] / [u8; 4]）。几何令牌归 `tokens::surface`；
/// 新增字段必须是颜色，不得引入 `corner_radius`、`shadow_offset` 等几何量。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Theme {
    pub mode: ThemeMode,
    pub dark: bool,
    pub bg: [u8; 4],
    pub fg: [u8; 3],
    pub code_bg: [u8; 4],
    pub sel: [u8; 4],
    pub table_head_bg: [u8; 4],
    pub grid: [u8; 4],
    pub chrome_bg: [u8; 4],
    /// 装饰性边界（分隔线/浮层卡片边/图片占位），可见性按 ≥1.4:1 验收；
    /// 功能控件请用 `border_strong`。
    pub chrome_border: [u8; 4],
    /// 功能边界强描边（输入框、按钮、复制按钮、滚动条可操作态）。
    /// 与 `chrome_border`（装饰边界：分隔线、浮层卡片边、图片占位）语义分离；
    /// 对 `popup_bg` / `modal_bg` / `chrome_bg` ≥3:1，登记在 §2 的 L*48–56 区间。
    pub border_strong: [u8; 4],
    pub hover: [u8; 4],
    pub popup_bg: [u8; 4],
    pub modal_bg: [u8; 4],
    pub thumb: [u8; 4],
    pub muted: [u8; 3],
    pub text: [u8; 3],
    /// `<kbd>` 按键底色。深色下必须是暗底：若沿用浅色 [245,245,245]，字色（fg）
    /// 也是浅色，会形成近乎全白的眩光块，整段文字失去可读性。
    pub kbd_bg: [u8; 4],
    /// `<kbd>` 按键描边色（1px）。
    pub kbd_border: [u8; 3],
    /// `<mark>` 高亮底色（带 alpha）。浅色用黄，深色用暗琥珀，
    /// 保证与 `fg` 的对比度 ≥ 4.5。
    pub mark_bg: [u8; 4],
    /// 链接前景色（渲染态链接与正文的视觉区分）。
    pub link: [u8; 3],
    /// 危险操作前景/描边色（删除确认等模态按钮）：在各自 bg 上满足 ≥4.5:1。
    pub danger: [u8; 3],
    /// 主操作强调色（主按钮填充、滑块填充）：与 `link` 分开，因为链接色要浅到能读，
    /// 而填充底色要深到能承载反色文字——两者不可复用同一值。前景/描边请用 `accent_fg`。
    pub accent: [u8; 3],
    /// 强调色作为**前景文字/描边**时的专用色：三主题均保证在
    /// `bg` / `chrome_bg` / `popup_bg` / `hover` / 合成后的 `sel` 上 ≥4.5:1。
    /// 不得用 `accent` 直接写字（深色对 bg 仅 2.607:1、对 popup 2.153:1）。
    pub accent_fg: [u8; 3],
    /// 强调色上的文字色（主按钮文字）。
    pub accent_text: [u8; 3],
    pub syntax: SyntaxColors,
}

/// Surface 底色四档语义（S5）：Theme 的底色字段按层级归为 Base / Card / Popup / Modal。
///
/// | 档 | Theme 字段 | 含义 |
/// |---|---|---|
/// | Base | bg | 页面/窗口底层背景 |
/// | Card | chrome_bg | chrome 区条带、表头（不弹起） |
/// | Popup | popup_bg | 浮层、弹出（带 Low 档阴影弹起） |
/// | Modal | modal_bg | 模态对话框（带 High 档阴影弹起，最深一层弹起） |
///
/// 代码块底色（code_bg）与表头底色（table_head_bg）是 Card 档的特化，
/// 不归本枚举直接映射——调用方按需经 `tokens::palette::code_bg` / `table_head_bg` 取。
///
/// 层级约束：card 与 popup 的 OKLab 色差 ΔE_OK ≥ 0.02（≈ CIELAB ΔE 2），modal 与
/// popup/card 之一 ≥ 0.01，且 modal_bg ≠ popup_bg；门禁见 `tokens` 的
/// `surface_hierarchy_is_perceptually_separated`。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[allow(dead_code)] // API 预留：paint 层仍经 palette 模块消费，SurfaceLevel 后续批次会有更多使用点（当前仅测试锁定四档映射）
pub enum SurfaceLevel {
    Base,
    Card,
    Popup,
    Modal,
}

impl Theme {
    /// 按档取 surface 底色。
    #[allow(dead_code)] // 同 SurfaceLevel：后续批次消费（当前仅测试锁定四档映射）
    pub fn surface(&self, level: SurfaceLevel) -> [u8; 4] {
        match level {
            SurfaceLevel::Base => self.bg,
            SurfaceLevel::Card => self.chrome_bg,
            SurfaceLevel::Popup => self.popup_bg,
            SurfaceLevel::Modal => self.modal_bg,
        }
    }
    /// 按模式与系统外观解析出最终调色板（System 跟随传入的系统态）。
    pub fn of(mode: ThemeMode, system_dark: bool) -> Self {
        let dark = match mode {
            ThemeMode::System => system_dark,
            ThemeMode::Light => false,
            ThemeMode::Dark => true,
        };
        let mut t = if dark { Self::dark() } else { Self::light() };
        t.mode = mode;
        t
    }

    pub fn light() -> Self {
        use shared_palette as sp;
        Theme {
            mode: ThemeMode::System,
            dark: false,
            bg: sp::opaque(sp::GRAY_255),
            fg: sp::GRAY_30,
            code_bg: sp::opaque(sp::GRAY_245),
            // 原 alpha 80（31.4%）→ 契约 §5 的 28% 档。
            sel: sp::rgba(sp::SELECTION, crate::tokens::alpha::SELECT),
            table_head_bg: [246, 248, 250, 255],
            grid: [136, 141, 148, 255],
            chrome_bg: sp::opaque(sp::GRAY_248),
            chrome_border: [208, 213, 221, 255],
            border_strong: sp::opaque(sp::BORDER_STRONG_LIGHT),
            // hover 提亮到 muted 在其上 ≥4.5:1（原 [228,236,246] 仅 4.28）。
            hover: [236, 242, 250, 255],
            popup_bg: sp::opaque(sp::GRAY_255),
            // modal_bg 必须与 popup_bg 有可感知色差（OKLab ΔE_OK ≈ 0.015，≈ CIELAB ΔE 1.5）：
            // 冷调灰 [249,250,252] 提供明度差 + 蓝调偏移，靠色彩差异增强弹起层级，
            // 又不过度偏离低干扰基调。
            modal_bg: [249, 250, 252, 255],
            thumb: [176, 184, 195, 255],
            muted: sp::GRAY_110,
            text: sp::GRAY_45,
            kbd_bg: sp::opaque(sp::GRAY_245),
            kbd_border: sp::GRAY_160,
            // 原 alpha 180（70.6%）→ 契约 §5 的 70% 档；已复核 fg 在合成底上 ≥ 4.5:1。
            mark_bg: sp::rgba(sp::MARK, crate::tokens::alpha::MARK),
            link: sp::LINK,
            danger: sp::DANGER,
            accent: sp::ACCENT,
            // 用户指定 [36,95,155]；实测在合成 sel 上 4.497（<4.5），
            // 按门禁微调 G/B 各 −2/−3，色相不变，sel 上 4.63。
            accent_fg: [36, 93, 152],
            accent_text: sp::GRAY_255,
            syntax: light_syntax(),
        }
    }

    pub fn dark() -> Self {
        use shared_palette as sp;
        Theme {
            mode: ThemeMode::System,
            dark: true,
            bg: sp::opaque(sp::GRAY_30),
            fg: sp::GRAY_220,
            code_bg: sp::opaque(sp::GRAY_40),
            // 原 alpha 110（43.1%）→ 契约 §5 的 40% 档。
            sel: [70, 130, 220, crate::tokens::alpha::SCRIM],
            table_head_bg: sp::opaque(sp::GRAY_42),
            grid: [112, 116, 122, 255],
            chrome_bg: sp::opaque(sp::GRAY_38),
            // 深色浮层底比页面底亮（popup 45 / modal 49），装饰边会被「吃掉」：
            // 原 [60,64,70] 在 popup 上仅 1.32:1（< §7 的 1.4 门禁）。提到 [70,74,80]
            // 后 bg 1.87 / chrome_bg 1.70 / popup 1.54 / modal 1.46，冷调 B−R=10 不变。
            chrome_border: [70, 74, 80, 255],
            border_strong: sp::opaque(sp::BORDER_STRONG_DARK),
            // hover 压暗到 muted 在其上 ≥4.5:1（原 [55,65,80] 仅 3.95）。
            hover: [46, 55, 68, 255],
            popup_bg: sp::opaque(sp::GRAY_45),
            // 深主题靠明度差：modal 比 popup 再亮 3 级，与 popup 有 ΔL ≈ 3.5。
            modal_bg: sp::opaque(sp::GRAY_49),
            thumb: [96, 102, 110, 255],
            muted: sp::GRAY_160,
            text: sp::GRAY_225,
            kbd_bg: sp::opaque(sp::GRAY_58),
            kbd_border: sp::GRAY_110,
            // 暗琥珀底：与 fg [220,220,220] 对比度 ≈ 5:1；黄底浅字会糊成一片。
            // 原 alpha 210（82.4%）→ 契约 §5 的 70% 档；已复核 fg 在合成底上 ≥ 4.5:1。
            mark_bg: [122, 96, 0, crate::tokens::alpha::MARK],
            link: [127, 180, 245],
            danger: [255, 130, 130],
            accent: [14, 99, 156],
            accent_fg: [135, 186, 248],
            accent_text: sp::GRAY_255,
            syntax: dark_syntax(),
        }
    }

    /// 高对比度主题（veil-ui 内部预设，覆盖系统 light/dark 外观）。
    /// 遵循 WCAG AAA：前景/底色对比度 ≥ 7:1，按钮/链接强调色对比度 ≥ 7:1。
    ///
    /// 不手写第二套色值：中性槽位全部取自 `shared_palette` 的统一灰阶登记表；
    /// `link` / `danger` / `accent` 由共享色相锚点向白色提亮至纯黑底 7:1；
    /// `mark_bg` 由 mark 色相压暗至白字 7:1；语法色由深色色板按 `code_bg` 4.5:1 提亮。
    pub fn high_contrast() -> Self {
        use shared_palette as sp;
        Theme {
            mode: ThemeMode::System,
            dark: true,
            // 纯黑底 + 纯白前景（21:1 对比度，远高于 AAA 7:1）
            bg: sp::opaque(sp::GRAY_0),
            fg: sp::GRAY_255,
            code_bg: sp::opaque(sp::GRAY_20),
            // 原 alpha 180（70.6%）→ 契约 §5 的 70% 档；共享选择色相 + 70% 档。
            sel: sp::rgba(sp::SELECTION, crate::tokens::alpha::MARK),
            table_head_bg: sp::opaque(sp::GRAY_30),
            grid: sp::opaque(sp::GRAY_180),
            chrome_bg: sp::opaque(sp::GRAY_15),
            chrome_border: sp::opaque(sp::GRAY_255),
            border_strong: sp::opaque(sp::GRAY_130),
            hover: sp::opaque(sp::GRAY_50),
            popup_bg: sp::opaque(sp::GRAY_10),
            modal_bg: sp::opaque(sp::GRAY_20),
            thumb: sp::opaque(sp::GRAY_200),
            // 禁用态：中性灰但按登记档取，黑底上仍有足够对比度。
            muted: sp::GRAY_190,
            text: sp::GRAY_255,
            kbd_bg: sp::opaque(sp::GRAY_25),
            kbd_border: sp::GRAY_255,
            // mark 色相压暗至白字 ≥ 7:1（AAA），保持不透明。
            mark_bg: sp::rgba(sp::shade_mark_to(7.0), crate::tokens::alpha::OPAQUE),
            link: sp::lift_on(sp::LINK, sp::GRAY_0, 7.0),
            danger: sp::lift_on(sp::DANGER, sp::GRAY_0, 7.0),
            accent: sp::lift_on(sp::ACCENT, sp::GRAY_0, 7.0),
            accent_fg: [190, 215, 240],
            accent_text: sp::GRAY_0,
            syntax: high_contrast_syntax(),
        }
    }
}

/// 浅色语法色板：从 embed 的 nord_light.tmTheme 加载（OnceLock 缓存，进程内只 parse 一次）。
///
/// 该 asset 不是 Nord 原版：Nord 的极光色是为深底（#2E3440）设计的前景色，直接搬到
/// 近白代码块底（#F5F5F5）上只有 1.83~2.60:1。浅色色板因此在保持色相族不变的前提下
/// 只降明度，从深底方案重推导为浅底可读方案（7 个 token 对 code_bg 全部 ≥ 4.5:1）。
fn light_syntax() -> SyntaxColors {
    static CACHE: OnceLock<SyntaxColors> = OnceLock::new();
    *CACHE.get_or_init(|| {
        let bytes = include_bytes!("../../assets/themes/nord_light.tmTheme");
        SyntaxColors::from_tmtheme_bytes(bytes)
    })
}

/// 深色语法色板：从 embed 的 one_dark.tmTheme 加载（OnceLock 缓存）。
fn dark_syntax() -> SyntaxColors {
    static CACHE: OnceLock<SyntaxColors> = OnceLock::new();
    *CACHE.get_or_init(|| {
        let bytes = include_bytes!("../../assets/themes/one_dark.tmTheme");
        SyntaxColors::from_tmtheme_bytes(bytes)
    })
}

/// 高对比度语法色板：取深色色板的 7 个 token，按高对比度代码块底（`code_bg`，
/// 即统一灰阶 `[20,20,20]`）逐个向白色提亮至 ≥ 4.5:1。
///
/// 不再手写第二套高饱和十六进制/十进制色值——色相沿自深色色板，只按对比度门禁
/// 提亮，因此既保证可读又保持各 token 的原色相族。
fn high_contrast_syntax() -> SyntaxColors {
    use shared_palette as sp;
    let base = dark_syntax();
    let bg = sp::GRAY_20;
    let lift = |c: [u8; 3]| sp::lift_on(c, bg, 4.5);
    SyntaxColors {
        keyword: lift(base.keyword),
        string: lift(base.string),
        comment: lift(base.comment),
        number: lift(base.number),
        function: lift(base.function),
        type_name: lift(base.type_name),
        punctuation: lift(base.punctuation),
    }
}

/// HTML 导出样式快照：把「当前主题」压缩为导出所需的最小颜色集合。
///
/// 为什么单独一个结构：`Theme` 是渲染内部细节（含 chrome/选区/滚动条等导出用不到的色），
/// 产品层（veil）只应拿到不可变的值语义快照，故只导出具名字段的全 `Copy` 结构，
/// 导出端不依赖任何 GUI/主题模块即可生成样式。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ExportStyle {
    pub dark: bool,
    pub bg: [u8; 3],
    pub text: [u8; 3],
    pub muted: [u8; 3],
    pub link: [u8; 3],
    pub code_bg: [u8; 3],
    pub border: [u8; 3],
    /// 表头底色：`theme.table_head_bg` 的不透明呈现色。屏幕表头填充与导出一致
    /// （旧导出只有 1px 网格、没有表头底，表头与正文分不开）。
    pub table_head: [u8; 3],
    /// 表格/代码网格线：`theme.grid`。屏幕网格用 grid（对 bg/表头底 ≥3:1），
    /// 旧导出复用 `chrome_border` 会与屏幕色不一致。
    pub grid: [u8; 3],
    /// Callout 五色闭集（Note / Tip / Important / Warning / Caution 固定顺序）。
    /// 与屏幕 `CalloutPalette::for_theme` 同源：深色/HC 按对比度门禁提亮，
    /// 导出件不得再用浅色锚点原值（深底上 2.9:1）。
    pub callouts: [[u8; 3]; 5],
    /// `<mark>` 底色：`theme.mark_bg`（带 alpha）src-over 到 `theme.bg` 后的
    /// 不透明呈现色。导出 CSS 不保留 alpha，必须在快照里先合成。
    pub mark_bg: [u8; 3],
    /// 危险/失败前景色（公式渲染失败源码等）：取 `theme.danger`。
    pub danger: [u8; 3],
    /// 正文字族名（`None` = 导出沿用浏览器默认 `system-ui`）。
    /// 指向排版引擎内驻留的 `'static` 名字，避免导出端口持有所有权或复制。
    pub font_family: Option<&'static str>,
}

/// 半透明色 `top` src-over 到不透明底 `bottom` 的实际呈现色。
///
/// 导出 CSS 的底色必须是可独立渲染的不透明值（浏览器不会替我们合成到页底），
/// 所以带 alpha 的主题色（如 `mark_bg`）要先在这里按主题底色算出 RGB。
/// 主题底色恒为不透明（alpha = 255），故只取 `bottom` 的 RGB 分量。
fn src_over(top: [u8; 4], bottom: [u8; 4]) -> [u8; 3] {
    let a = top[3] as f32 / 255.0;
    let ch = |t: u8, b: u8| (t as f32 * a + b as f32 * (1.0 - a)).round() as u8;
    [
        ch(top[0], bottom[0]),
        ch(top[1], bottom[1]),
        ch(top[2], bottom[2]),
    ]
}

/// 主题色 4 字节（含 alpha）→ 导出 CSS 需要的 RGB。
fn rgb_of(c: [u8; 4]) -> [u8; 3] {
    [c[0], c[1], c[2]]
}

impl Default for ExportStyle {
    /// 浅色默认：固定色与改造前硬编码的导出样式逐色一致；`mark_bg` / `danger`
    /// 从浅色主题派生（颜色不再在导出侧另起一套）。
    fn default() -> Self {
        ExportStyle {
            dark: false,
            bg: [0xff, 0xff, 0xff],
            text: [0x1e, 0x1e, 0x1e],
            muted: [0x66, 0x66, 0x66],
            link: [0x2b, 0x6c, 0xb0],
            code_bg: [0xf5, 0xf5, 0xf5],
            border: [0xdd, 0xdd, 0xdd],
            table_head: rgb_of(Theme::light().table_head_bg),
            grid: rgb_of(Theme::light().grid),
            callouts: super::callouts::CALLOUT_ANCHORS,
            mark_bg: src_over(Theme::light().mark_bg, Theme::light().bg),
            danger: Theme::light().danger,
            font_family: None,
        }
    }
}

impl ExportStyle {
    /// 主题 → 导出样式。字段映射：
    /// - `bg`/`text`/`muted`/`link` 直接取同名主题字段（`text` 取 `fg`，正文前景）；
    /// - `code_bg` 复用主题 `code_bg`（编辑器代码块底色，导出与屏幕一致）；
    /// - `border` 复用 `chrome_border`（主题里唯一通用的分界色，引用/分隔线共用）；
    /// - `grid` / `table_head` 复用主题的表格网格与表头底色（屏幕表格同源）；
    /// - `callouts` 取 `CalloutPalette::for_theme` 的五色（与屏幕 callout 同源）；
    /// - `mark_bg` 把主题 `mark_bg`（带 alpha）src-over 到 `bg`，得到不透明呈现色；
    /// - `danger` 复用主题 `danger`（公式渲染失败等失败态前景）。
    ///
    /// 为什么 `pub(crate)`：产品层只消费导出的快照，不需要自己从 `Theme` 推颜色；
    /// 保持 `Theme` 不进入公共 API（ADR-009 S5 按实际使用收窄导出面）。
    pub(crate) fn from_theme(t: &Theme) -> Self {
        ExportStyle {
            dark: t.dark,
            bg: rgb_of(t.bg),
            text: t.fg,
            muted: t.muted,
            link: t.link,
            code_bg: rgb_of(t.code_bg),
            border: rgb_of(t.chrome_border),
            table_head: rgb_of(t.table_head_bg),
            grid: rgb_of(t.grid),
            callouts: super::callouts::CalloutPalette::for_theme(t).colors(),
            mark_bg: src_over(t.mark_bg, t.bg),
            danger: t.danger,
            font_family: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tokens::surface;

    #[test]
    fn light_palette_keeps_legacy_colors() {
        let t = Theme::light();
        assert!(!t.dark);
        assert_eq!(t.bg, [255, 255, 255, 255]);
        assert_eq!(t.fg, [30, 30, 30]);
        assert_eq!(t.chrome_bg, [248, 248, 248, 255]);
        assert_eq!(t.chrome_border, [208, 213, 221, 255]);
        assert_eq!(t.border_strong, [125, 133, 143, 255]);
        assert_eq!(t.hover, [236, 242, 250, 255]);
        assert_eq!(t.popup_bg, [255, 255, 255, 255]);
        assert_eq!(t.modal_bg, [249, 250, 252, 255]);
        assert_eq!(t.thumb, [176, 184, 195, 255]);
        assert_eq!(t.muted, [110, 110, 110]);
        assert_eq!(t.text, [45, 45, 45]);
        assert_eq!(t.link, [43, 108, 176]);
    }

    #[test]
    fn link_colors_are_distinct_from_body_text() {
        assert_eq!(Theme::dark().link, [127, 180, 245]);
        for t in [Theme::light(), Theme::dark()] {
            assert_ne!(t.link, t.text, "链接色必须与菜单/正文文字色不同");
            assert_ne!(t.link, t.fg, "链接色必须与正文前景色不同");
        }
    }

    #[test]
    fn mode_resolution_follows_system_only_when_asked() {
        assert!(Theme::of(ThemeMode::System, true).dark);
        assert!(!Theme::of(ThemeMode::System, false).dark);
        assert!(!Theme::of(ThemeMode::Light, true).dark);
        assert!(Theme::of(ThemeMode::Dark, false).dark);
        assert_eq!(Theme::of(ThemeMode::Dark, false).mode, ThemeMode::Dark);
    }

    /// WCAG 对比度：复用实现侧公式，测试与派生同一口径。
    fn contrast(a: [u8; 3], b: [u8; 3]) -> f32 {
        shared_palette::contrast(a, b)
    }

    /// 4 字节色（含 alpha）→ 不透明 RGB：绘制底均为不透明色，对比度只取决于 RGB。
    fn rgb(c: [u8; 4]) -> [u8; 3] {
        [c[0], c[1], c[2]]
    }

    #[test]
    fn palettes_meet_text_contrast_targets() {
        for t in [Theme::light(), Theme::dark()] {
            let bg = [t.bg[0], t.bg[1], t.bg[2]];
            let chrome = [t.chrome_bg[0], t.chrome_bg[1], t.chrome_bg[2]];
            let popup = [t.popup_bg[0], t.popup_bg[1], t.popup_bg[2]];
            assert!(
                contrast(t.fg, bg) >= 7.0,
                "正文对比度不足: {:?} on {:?}",
                t.fg,
                bg
            );
            assert!(
                contrast(t.text, popup) >= 7.0,
                "菜单文字对比度不足: dark={}",
                t.dark
            );
            assert!(
                contrast(t.muted, chrome) >= 4.5,
                "状态栏次要文字对比度不足: dark={}",
                t.dark
            );
        }
    }

    #[test]
    fn syntax_and_grid_meet_contrast_targets() {
        // spec「对比度达标」：正文 ≥7:1、次要文本/语法注释 ≥4.5:1、非文本装饰线 ≥3:1，
        // 明暗两主题同时达标。语法注释出现在代码块（code_bg），也可能落在正文底（bg）；
        // grid 画表格线/引用竖条/分隔线，均直接叠在 bg 上。
        for t in [Theme::light(), Theme::dark()] {
            let bg = rgb(t.bg);
            let code_bg = rgb(t.code_bg);
            let grid = rgb(t.grid);
            let comment = t.syntax.comment;

            let c_fg = contrast(t.fg, bg);
            assert!(
                c_fg >= 7.0,
                "正文/背景对比度不足: dark={} {c_fg:.2}",
                t.dark
            );

            let c_muted = contrast(t.muted, bg);
            assert!(
                c_muted >= 4.5,
                "次要文本/背景对比度不足: dark={} {c_muted:.2}",
                t.dark
            );

            let c_comment_code = contrast(comment, code_bg);
            assert!(
                c_comment_code >= 4.5,
                "语法注释/code_bg 对比度不足: dark={} {c_comment_code:.2}",
                t.dark
            );

            let c_comment_bg = contrast(comment, bg);
            assert!(
                c_comment_bg >= 4.5,
                "语法注释/背景对比度不足: dark={} {c_comment_bg:.2}",
                t.dark
            );

            let c_grid = contrast(grid, bg);
            assert!(
                c_grid >= 3.0,
                "grid/背景对比度不足: dark={} {c_grid:.2}",
                t.dark
            );

            // 表格线同时压在表头底色上，同样按非文本装饰线门禁校核。
            let c_grid_head = contrast(grid, rgb(t.table_head_bg));
            assert!(
                c_grid_head >= 3.0,
                "grid/table_head_bg 对比度不足: dark={} {c_grid_head:.2}",
                t.dark
            );
        }
        // 兜底色板必须与浅色 tmTheme 解析结果逐 token 一致：plist 解析失败时会直接用
        // SYNTAX_FALLBACK，若两者漂移就会出现两套浅色语法色。
        assert_eq!(
            SyntaxColors::default_light(),
            SYNTAX_FALLBACK,
            "SYNTAX_FALLBACK 必须与 nord_light.tmTheme 的浅色取值一致"
        );
    }

    #[test]
    fn danger_colors_meet_contrast_targets() {
        // 危险操作文字/描边必须在各自底上可读（模态删除按钮的可用性门禁）。
        for t in [Theme::light(), Theme::dark()] {
            let bg = [t.bg[0], t.bg[1], t.bg[2]];
            let c = contrast(t.danger, bg);
            assert!(c >= 4.5, "danger/bg 对比度不足: dark={} {c:.2}", t.dark);
        }
    }

    #[test]
    fn accent_colors_carry_label_text() {
        // 主按钮是「accent 填充 + accent_text 文字」：两者对比度必须达标，
        // 且填充色在卡片底上要能看出边界（否则白卡上的主按钮会「消失」）。
        for t in [Theme::light(), Theme::dark()] {
            let c = contrast(t.accent_text, t.accent);
            assert!(
                c >= 4.5,
                "accent_text/accent 对比度不足: dark={} {c:.2}",
                t.dark
            );
            let popup = [t.popup_bg[0], t.popup_bg[1], t.popup_bg[2]];
            let edge = contrast(t.accent, popup);
            assert!(
                edge >= 2.0,
                "accent/popup 边界对比不足: dark={} {edge:.2}",
                t.dark
            );
        }
    }

    /// `lift_on` 必须「刚好够」：返回色达到门禁，且往回退一档就低于门禁
    /// （证明没有越过阈值太多，派生是确定性的最小命中档）。
    #[test]
    fn lift_on_hits_threshold_without_overshoot() {
        use shared_palette as sp;
        for (name, anchor) in [
            ("link", sp::LINK),
            ("danger", sp::DANGER),
            ("accent", sp::ACCENT),
        ] {
            let lifted = sp::lift_on(anchor, sp::GRAY_0, 7.0);
            assert!(
                sp::contrast(lifted, sp::GRAY_0) >= 7.0,
                "{name}: lift_on 未达到 7:1（{:.3}）",
                sp::contrast(lifted, sp::GRAY_0)
            );
            let step = (0..=255u32)
                .find(|&k| sp::contrast(sp::mix_toward_white(anchor, k), sp::GRAY_0) >= 7.0)
                .expect("一定存在满足门禁的提亮档");
            if step > 0 {
                let prev = sp::mix_toward_white(anchor, step - 1);
                assert!(
                    sp::contrast(prev, sp::GRAY_0) < 7.0,
                    "{name}: 上一步已达标，lift_on 越过阈值（step={step}）"
                );
            }
            assert_eq!(lifted, sp::mix_toward_white(anchor, step));
        }
    }

    /// 高对比度全部中性槽位必须是严格中性（R=G=B）且逐字节登记在统一灰阶表中。
    #[test]
    fn high_contrast_neutrals_come_from_gray_registry() {
        use shared_palette as sp;
        let hc = Theme::high_contrast();
        let opaque_fields: [(&str, [u8; 4]); 12] = [
            ("bg", hc.bg),
            ("popup_bg", hc.popup_bg),
            ("chrome_bg", hc.chrome_bg),
            ("code_bg", hc.code_bg),
            ("modal_bg", hc.modal_bg),
            ("table_head_bg", hc.table_head_bg),
            ("hover", hc.hover),
            ("grid", hc.grid),
            ("thumb", hc.thumb),
            ("kbd_bg", hc.kbd_bg),
            ("chrome_border", hc.chrome_border),
            ("border_strong", hc.border_strong),
        ];
        let rgb_fields: [(&str, [u8; 3]); 5] = [
            ("kbd_border", hc.kbd_border),
            ("fg", hc.fg),
            ("muted", hc.muted),
            ("text", hc.text),
            ("accent_text", hc.accent_text),
        ];
        let check = |name: &str, rgb: [u8; 3]| {
            assert!(
                rgb[0] == rgb[1] && rgb[1] == rgb[2],
                "HC {name} 必须严格中性（R=G=B），实际 {rgb:?}"
            );
            assert!(
                sp::NEUTRAL_REGISTRY.contains(&rgb),
                "HC {name} {rgb:?} 未登记在灰阶表中"
            );
        };
        for (name, c) in opaque_fields {
            check(name, [c[0], c[1], c[2]]);
        }
        for (name, c) in rgb_fields {
            check(name, c);
        }
    }

    /// 高对比度语法色必须逐 token 等于「深色色板 token 在 HC code_bg 上提亮到 4.5:1」，
    /// 证明语法色确实由深色色板派生，而不是另留一套手写色值。
    #[test]
    fn high_contrast_syntax_is_lifted_from_dark_palette() {
        use shared_palette as sp;
        let hc = Theme::high_contrast();
        let dark = Theme::dark();
        let bg = [hc.code_bg[0], hc.code_bg[1], hc.code_bg[2]];
        let pairs: [(&str, [u8; 3], [u8; 3]); 7] = [
            ("keyword", hc.syntax.keyword, dark.syntax.keyword),
            ("string", hc.syntax.string, dark.syntax.string),
            ("comment", hc.syntax.comment, dark.syntax.comment),
            ("number", hc.syntax.number, dark.syntax.number),
            ("function", hc.syntax.function, dark.syntax.function),
            ("type_name", hc.syntax.type_name, dark.syntax.type_name),
            (
                "punctuation",
                hc.syntax.punctuation,
                dark.syntax.punctuation,
            ),
        ];
        for (name, actual, base) in pairs {
            assert_eq!(
                actual,
                sp::lift_on(base, bg, 4.5),
                "HC 语法 token {name} 未按深色色板派生"
            );
        }
    }

    #[test]
    fn surface_pairs_meet_contrast_targets() {
        // 浮层（surface）三组关键配色的 WCAG 对比度门禁：
        // 正文级文字（text / muted 在 popup_bg 上）≥ 4.5；
        // 模态底色（text 在 modal_bg 上）≥ 4.5（模态弹起最深，前景必须可读）；
        // 悬停态（text 在 hover 上，短暂交互态，按大字级放宽）≥ 3.0。
        // 若调整 muted / hover / modal_bg 取值，必须保持本断言成立。
        for t in [Theme::light(), Theme::dark()] {
            let popup = [t.popup_bg[0], t.popup_bg[1], t.popup_bg[2]];
            let modal = [t.modal_bg[0], t.modal_bg[1], t.modal_bg[2]];
            let hover = [t.hover[0], t.hover[1], t.hover[2]];
            let c_text_popup = contrast(t.text, popup);
            let c_muted_popup = contrast(t.muted, popup);
            let c_text_modal = contrast(t.text, modal);
            let c_text_hover = contrast(t.text, hover);
            assert!(
                c_text_popup >= 4.5,
                "text/popup_bg 对比度不足: dark={} {c_text_popup:.2}",
                t.dark
            );
            assert!(
                c_muted_popup >= 4.5,
                "muted/popup_bg 对比度不足: dark={} {c_muted_popup:.2}",
                t.dark
            );
            assert!(
                c_text_modal >= 4.5,
                "text/modal_bg 对比度不足: dark={} {c_text_modal:.2}",
                t.dark
            );
            assert!(
                c_text_hover >= 3.0,
                "text/hover 对比度不足: dark={} {c_text_hover:.2}",
                t.dark
            );
            // modal ≠ popup：弹起层级必须分离
            assert_ne!(
                t.modal_bg, t.popup_bg,
                "modal_bg 必须与 popup_bg 不同才能建立模态弹起层级（dark={}）",
                t.dark
            );
        }
    }

    #[test]
    fn surface_levels_map_to_correct_fields() {
        // S5 语义层门禁：SurfaceLevel 四档必须精确映射到 Theme 字段。
        for t in [Theme::light(), Theme::dark()] {
            assert_eq!(t.surface(SurfaceLevel::Base), t.bg);
            assert_eq!(t.surface(SurfaceLevel::Card), t.chrome_bg);
            assert_eq!(t.surface(SurfaceLevel::Popup), t.popup_bg);
            assert_eq!(t.surface(SurfaceLevel::Modal), t.modal_bg);
            // Card 档对比度门禁：text/muted 必须在 chrome_bg 上 ≥4.5
            let card = [t.chrome_bg[0], t.chrome_bg[1], t.chrome_bg[2]];
            let c_text = contrast(t.text, card);
            let c_muted = contrast(t.muted, card);
            assert!(
                c_text >= 4.5,
                "Card text/chrome_bg 对比度不足: dark={} {c_text:.2}",
                t.dark
            );
            assert!(
                c_muted >= 4.5,
                "Card muted/chrome_bg 对比度不足: dark={} {c_muted:.2}",
                t.dark
            );
        }
    }

    #[test]
    fn surface_tokens_scale_linearly() {
        // 2.0× 时几何令牌数值翻倍
        assert_eq!(surface::corner_radius(2.0), 12.0);
        assert_eq!(surface::row_height(2.0), 56.0);
        assert_eq!(surface::padding(2.0), 24.0);
        assert_eq!(surface::hover_inset(2.0), 6.0);
        assert_eq!(surface::shadow_offset_y(2.0), 4.0);
        assert_eq!(surface::panel_margin(2.0), 16.0);
        assert_eq!(surface::control_gap(2.0), 16.0);
        assert_eq!(surface::caret_width(2.0), 4.0);
        assert_eq!(surface::caret_height(2.0), 32.0);
        assert_eq!(surface::scrollbar_min_thumb(2.0), 48.0);
        // 1.0× 即基准常量本身
        assert_eq!(surface::corner_radius(1.0), surface::CORNER_RADIUS);
        // 阴影 alpha：浅色不变，深色按增益放大并钳制
        assert_eq!(surface::shadow_alpha(20, false), 20);
        assert_eq!(surface::shadow_alpha(20, true), 25); // 20 × 1.25
    }

    #[test]
    fn export_style_maps_theme_colors() {
        let light = ExportStyle::from_theme(&Theme::light());
        assert!(!light.dark);
        assert_eq!(light.bg, [255, 255, 255]);
        assert_eq!(light.text, [30, 30, 30]);
        assert_eq!(light.muted, Theme::light().muted);
        assert_eq!(light.link, Theme::light().link);
        // code_bg / border 有对应主题字段：必须逐字节复用，不在导出侧另起一套色
        assert_eq!(light.code_bg, [245, 245, 245]);
        assert_eq!(light.border, [208, 213, 221]);
        // mark 底与 danger 从主题派生：mark 先与页面底合成（导出 CSS 不留 alpha）
        assert_eq!(light.mark_bg, [255, 249, 183]);
        assert_eq!(light.danger, [178, 34, 34]);
        // 表格网格/表头与 callout 五色也必须来自主题（屏幕同源）
        assert_eq!(light.table_head, [246, 248, 250]);
        assert_eq!(light.grid, [136, 141, 148]);
        assert_eq!(light.callouts, crate::theme::callouts::CALLOUT_ANCHORS);
        let dark = ExportStyle::from_theme(&Theme::dark());
        assert!(dark.dark);
        assert_eq!(dark.bg, [30, 30, 30]);
        assert_eq!(dark.text, [220, 220, 220]); // 取 fg（正文前景），非菜单文字色
        assert_eq!(dark.code_bg, [40, 40, 40]);
        assert_eq!(dark.border, [70, 74, 80]);
        assert_eq!(dark.table_head, [42, 42, 42]);
        assert_eq!(dark.grid, [112, 116, 122]);
        // 深色 callout 必须按对比度门禁提亮，不能沿用浅色锚点
        assert_ne!(
            dark.callouts,
            crate::theme::callouts::CALLOUT_ANCHORS,
            "深色导出的 callout 色必须提亮（浅色锚点在深底上不足 3:1）"
        );
        // 深色 mark 的 alpha 由 210 收敛到 70% 档（179），合成呈现色随之变暗一档。
        assert_eq!(dark.mark_bg, [95, 76, 9]);
        assert_eq!(dark.danger, [255, 130, 130]);
        // Default 与主题无关：浅色兜底值固定，供未注入主题的调用方使用
        assert_eq!(ExportStyle::default().bg, [255, 255, 255]);
        assert_eq!(ExportStyle::default().mark_bg, [255, 249, 183]);
        assert_eq!(ExportStyle::default().danger, [178, 34, 34]);
        assert!(!ExportStyle::default().dark);
    }
}
