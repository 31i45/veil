//! 字体发现、TrueType 度量、子集化，以及 Type0/CIDFontType2 + ToUnicode CMap 写入。

use std::collections::{BTreeSet, HashMap};
use std::path::Path;

use pdf_writer::types::{CidFontType, FontFlags};
use pdf_writer::{Name, Pdf, Rect, Ref, Str};

use crate::error::PdfError;
/// 字体链候选（Windows 字体，按优先级）。
/// 优先 msyh（微软雅黑）：与应用预览的中文 UI 字体一致，且拉丁字母为比例宽度；
/// simhei 仅作兜底——它的拉丁字母是半角等宽（全 500），会让 i/l 显空、W/m 显挤。
#[cfg(windows)]
const FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\msyh.ttc",   // 微软雅黑
    r"C:\Windows\Fonts\Deng.ttf",   // 等线
    r"C:\Windows\Fonts\simhei.ttf", // 黑体（兜底）
    r"C:\Windows\Fonts\simsun.ttc",
];

/// 非 Windows（Linux）CJK 字体候选：发行版把 CJK 字体放在固定目录，
/// 直接按路径探测即可，不引入 fontconfig/freetype 依赖（V-4）。
/// 顺序：Noto Sans CJK（Debian/Ubuntu/Fedora 通用）→ 文泉驿 → Droid → 文鼎。
#[cfg(not(windows))]
const FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJKsc-Regular.otf",
    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-microhei.ttc",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf",
    "/usr/share/fonts/truetype/arphic/uming.ttc",
    "/usr/share/fonts/truetype/arphic/ukai.ttc",
];

/// inline code 的真实等宽字体；找不到时保留主字体，不用比例字体伪装等宽。
#[cfg(windows)]
const MONOSPACE_FONT_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\consola.ttf",      // Consolas
    r"C:\Windows\Fonts\CascadiaMono.ttf", // Cascadia Mono
    r"C:\Windows\Fonts\CascadiaCode.ttf", // Cascadia Code
    r"C:\Windows\Fonts\cour.ttf",         // Courier New
];

/// Linux 等宽字体候选（代码块 / 行内代码）：DejaVu 几乎必装，其余作后备。
#[cfg(not(windows))]
const MONOSPACE_FONT_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationMono-Regular.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansMono-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
];

/// 找一个可用的 Windows CJK 字体路径。
#[cfg(windows)]
pub fn find_cjk_font() -> Option<&'static str> {
    for p in FONT_CANDIDATES {
        if Path::new(p).exists() {
            return Some(p);
        }
    }
    None
}

#[cfg(not(windows))]
pub fn find_cjk_font() -> Option<&'static str> {
    FONT_CANDIDATES
        .iter()
        .copied()
        .find(|p| Path::new(p).exists())
}

pub(super) fn find_monospace_font() -> Option<&'static str> {
    MONOSPACE_FONT_CANDIDATES
        .iter()
        .copied()
        .find(|p| Path::new(p).exists())
}

/// 字符回退字体候选：CJK 主字体缺字（emoji / 非 BMP 符号 / CJK 扩展 B 等）时按序尝试。
///
/// 这里只代表「可能可用」；真正是否覆盖某码点必须由 `ttf_parser` 查字形，
/// 不能按文件名猜测——例如 Segoe UI Emoji 有 emoji 但无 `𠮷`（U+20BB7），
/// 而 SimSun-ExtB 恰恰只覆盖 CJK 扩展区。
#[cfg(windows)]
const FALLBACK_CANDIDATES: &[&str] = &[
    r"C:\Windows\Fonts\seguiemj.ttf",              // Segoe UI Emoji
    r"C:\Windows\Fonts\seguisym.ttf",              // Segoe UI Symbol
    r"C:\Windows\Fonts\simsunb.ttf",               // SimSun-ExtB（CJK 扩展 B/C/D）
    r"C:\Windows\Fonts\SimsunExtG.ttf",            // SimSun-ExtG（CJK 扩展 G）
    r"C:\Windows\Fonts\msyh.ttc",                  // 微软雅黑
    r"C:\Windows\Fonts\msyhbd.ttc",                // 微软雅黑 Bold
    r"C:\Windows\Fonts\simsun.ttc",                // 宋体
    r"C:\Windows\Fonts\NotoSansSC-VF.ttf",         // Noto Sans SC
    r"C:\Windows\Fonts\NotoSansCJK-Regular.ttc",   // Noto Sans CJK（部分系统安装）
    r"C:\Windows\Fonts\NotoSansCJKsc-Regular.otf", // Noto Sans CJK SC
];

/// 磁盘上真实存在的回退字体，按优先级排列。
/// 是否用于某个字符仍须经 `FontResource::covers` / `Face::glyph_index` 探测。
#[cfg(windows)]
pub fn fallback_font_candidates() -> Vec<&'static str> {
    FALLBACK_CANDIDATES
        .iter()
        .copied()
        .filter(|p| Path::new(p).exists())
        .collect()
}

/// 非 Windows（Linux）回退字体候选：只列常见安装路径，是否覆盖某码点仍由
/// `ttf_parser` 查字形决定（与 Windows 分支同一口径）。
#[cfg(not(windows))]
const FALLBACK_CANDIDATES: &[&str] = &[
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
];

#[cfg(not(windows))]
pub fn fallback_font_candidates() -> Vec<&'static str> {
    FALLBACK_CANDIDATES
        .iter()
        .copied()
        .filter(|p| Path::new(p).exists())
        .collect()
}

/// 首个可用回退字体（emoji 等通用场景）；逐字符选择请用 `fallback_font_candidates`。
#[cfg(all(test, windows))]
pub(super) fn find_fallback_font() -> Option<&'static str> {
    fallback_font_candidates().into_iter().next()
}

#[cfg(all(test, not(windows)))]
pub(super) fn find_fallback_font() -> Option<&'static str> {
    None
}
// =============================================================================
// 度量
// =============================================================================

/// 版面度量接口：换行与列宽只依赖这三个量，单测可注入假实现。
pub trait TextMetrics {
    /// 单字宽度（pt）。
    fn width_of(&self, c: char, size: f32) -> f32;

    /// 等宽字体实际覆盖该字符时返回其宽度；缺字由调用方走普通字体回退。
    fn width_of_monospace(&self, c: char, size: f32) -> Option<f32> {
        let _ = (c, size);
        None
    }

    fn width_of_style(&self, c: char, size: f32, monospace: bool) -> f32 {
        if monospace {
            if let Some(w) = self.width_of_monospace(c, size) {
                return w;
            }
        }
        self.width_of(c, size)
    }

    fn text_width(&self, s: &str, size: f32) -> f32 {
        s.chars().map(|c| self.width_of(c, size)).sum()
    }

    fn text_width_styled(&self, s: &str, size: f32, monospace: bool) -> f32 {
        s.chars()
            .map(|c| self.width_of_style(c, size, monospace))
            .sum()
    }

    /// 单行行高（含行距）。
    fn line_height(&self, size: f32) -> f32 {
        size * 1.55
    }

    /// 基线距行顶距离。
    fn ascent(&self, size: f32) -> f32 {
        size * 0.88
    }
}

/// 只读字体度量（不子集化）：版面阶段用，避免为测宽而子集化整篇字符。
pub struct FontMetrics {
    widths: HashMap<char, f32>,
    monospace_widths: Option<HashMap<char, f32>>,
    /// 缺字回退宽度（em 比例）。
    fallback: f32,
    pub ascent_ratio: f32,
}

impl FontMetrics {
    /// `chars` 应覆盖文档全部字符（含书签标题），未覆盖字符走回退宽度。
    pub fn load(font_path: &Path, chars: impl IntoIterator<Item = char>) -> Result<Self, PdfError> {
        let bytes = std::fs::read(font_path).map_err(|source| PdfError::FontRead {
            path: font_path.to_path_buf(),
            source,
        })?;
        let face = ttf_parser::Face::parse(&bytes, 0).map_err(|e| PdfError::FontParse {
            detail: e.to_string(),
        })?;
        let upem = face.units_per_em().max(1) as f32;
        let scale = 1000.0 / upem;

        let chars: BTreeSet<char> = chars.into_iter().collect();
        let mut widths = HashMap::new();
        let mut missing: Vec<char> = Vec::new();
        for c in chars.iter().copied() {
            if widths.contains_key(&c) {
                continue;
            }
            match face
                .glyph_index(c)
                .and_then(|gid| face.glyph_hor_advance(gid))
            {
                Some(a) => {
                    widths.insert(c, a as f32 * scale);
                }
                None => missing.push(c),
            }
        }
        // 主字体缺字（emoji / 非 BMP / CJK 扩展区）：逐个候选回退字体按真实
        // 字形覆盖测宽。不能按文件名假设覆盖范围，也不能把所有缺字记成同一宽度，
        // 否则换行位置与最终嵌入字体的步进不一致。
        if !missing.is_empty() {
            for path in fallback_font_candidates() {
                if missing.is_empty() {
                    break;
                }
                let Ok(bytes) = std::fs::read(path) else {
                    continue;
                };
                let Ok(fb) = ttf_parser::Face::parse(&bytes, 0) else {
                    continue;
                };
                let fb_scale = 1000.0 / fb.units_per_em().max(1) as f32;
                missing.retain(|&c| {
                    match fb.glyph_index(c).and_then(|gid| fb.glyph_hor_advance(gid)) {
                        Some(a) => {
                            widths.insert(c, a as f32 * fb_scale);
                            false
                        }
                        None => true,
                    }
                });
            }
        }

        let monospace_widths = find_monospace_font().and_then(|path| {
            let bytes = std::fs::read(path).ok()?;
            let mono = ttf_parser::Face::parse(&bytes, 0).ok()?;
            let mono_scale = 1000.0 / mono.units_per_em().max(1) as f32;
            let mut widths = HashMap::new();
            let mono_chars: BTreeSet<char> = chars.iter().copied().chain(' '..='~').collect();
            for c in mono_chars {
                if let Some(a) = mono
                    .glyph_index(c)
                    .and_then(|gid| mono.glyph_hor_advance(gid))
                {
                    widths.insert(c, a as f32 * mono_scale);
                }
            }
            Some(widths)
        });

        Ok(Self {
            widths,
            monospace_widths,
            fallback: 600.0,
            // YaHei 的 ascender 含大量上行留白（2167/2048≈1.06），直接使用会把基线压低；
            // 钳到 0.72–0.92 与常见排版基线一致。
            ascent_ratio: (face.ascender() as f32 * scale / 1000.0).clamp(0.72, 0.92),
        })
    }
}

impl TextMetrics for FontMetrics {
    fn width_of(&self, c: char, size: f32) -> f32 {
        let units = self.widths.get(&c).copied().unwrap_or(self.fallback);
        units * size / 1000.0
    }

    fn width_of_monospace(&self, c: char, size: f32) -> Option<f32> {
        self.monospace_widths
            .as_ref()?
            .get(&c)
            .map(|units| units * size / 1000.0)
    }

    fn ascent(&self, size: f32) -> f32 {
        self.ascent_ratio * size
    }
}
// =============================================================================
// ToUnicode CMap
// =============================================================================

/// 构建 ToUnicode CMap（CMapType 2，bfchar 格式）。
/// UTF-16 代理对（Emoji U+1F600+）用 4 字节 dest 编码。
pub(super) fn build_to_unicode_cmap(cid_to_char: &[char]) -> Vec<u8> {
    let mut out = String::new();

    let mut bmp: Vec<(u16, u16)> = Vec::new();
    let mut astral: Vec<(u16, String)> = Vec::new();

    for (cid, &c) in cid_to_char.iter().enumerate() {
        if c == '\0' {
            continue;
        }
        let code = c as u32;
        if code <= 0xFFFF {
            bmp.push((cid as u16, code as u16));
        } else {
            let hi = 0xD800u32 + ((code - 0x10000) >> 10);
            let lo = 0xDC00u32 + ((code - 0x10000) & 0x3FF);
            astral.push((cid as u16, format!("{hi:04X}{lo:04X}")));
        }
    }

    out.push_str("/CIDInit /ProcSet findresource begin\n");
    out.push_str("12 dict begin begincmap\n");
    out.push_str("/CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n");
    out.push_str("/CMapName /Adobe-Identity-UCS def /CMapType 2 def\n");
    out.push_str("1 begincodespacerange <0000> <FFFF> endcodespacerange\n");

    // 规范限制：单个 beginbfchar 块最多 100 条映射。
    for chunk in bmp.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (cid, code) in chunk {
            out.push_str(&format!("<{cid:04X}> <{code:04X}>\n"));
        }
        out.push_str("endbfchar\n");
    }

    for chunk in astral.chunks(100) {
        out.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (cid, hex_pair) in chunk {
            out.push_str(&format!("<{cid:04X}> <{hex_pair}>\n"));
        }
        out.push_str("endbfchar\n");
    }

    out.push_str("endcmap CMapName currentdict /CMap defineresource pop end end\n");
    out.into_bytes()
}
// =============================================================================
// 字体资源
// =============================================================================

/// 字体资源：CID 映射 + 子集化字节 + 度量。
pub struct FontResource {
    pub char_to_cid: HashMap<char, u16>,
    pub cid_to_char: Vec<char>,
    pub subset_bytes: Vec<u8>,
    pub font_bbox: [f32; 4],
    pub ascent: f32,
    pub descent: f32,
    pub base_name: String,
    pub(super) widths: HashMap<char, f32>,
}

impl FontResource {
    /// 从字体文件加载并子集化。`required_chars` = 所有页面与书签用到的字符。
    pub fn load_and_subset(
        font_path: &Path,
        required_chars: impl IntoIterator<Item = char>,
        no_subset: bool,
    ) -> Result<Self, PdfError> {
        let font_bytes = std::fs::read(font_path).map_err(|source| PdfError::FontRead {
            path: font_path.to_path_buf(),
            source,
        })?;
        let face = ttf_parser::Face::parse(&font_bytes, 0).map_err(|e| PdfError::FontParse {
            detail: e.to_string(),
        })?;

        let mut all_chars: BTreeSet<char> = BTreeSet::new();
        all_chars.insert(' ');
        for c in ' '..='~' {
            all_chars.insert(c);
        }
        for c in required_chars {
            all_chars.insert(c);
        }

        // 单一策略：subsetter remap + CID = remap 后编号 + Identity CIDToGIDMap
        let mut remapper = subsetter::GlyphRemapper::new();
        remapper.remap(0);
        let mut gid_to_cid: HashMap<u16, u16> = HashMap::new();
        gid_to_cid.insert(0, 0);
        let mut char_to_cid: HashMap<char, u16> = HashMap::new();
        char_to_cid.insert('\0', 0);

        for &c in &all_chars {
            if let Some(gid) = face.glyph_index(c) {
                let old = gid.0;
                let cid = if let Some(&existing) = gid_to_cid.get(&old) {
                    existing
                } else {
                    let new_cid = remapper.remap(old);
                    gid_to_cid.insert(old, new_cid);
                    new_cid
                };
                char_to_cid.insert(c, cid);
            }
        }

        let subset_bytes = if no_subset {
            font_bytes.clone()
        } else {
            subsetter::subset(&font_bytes, 0, &remapper).map_err(|e| PdfError::FontSubset {
                detail: e.to_string(),
            })?
        };

        let max_cid = char_to_cid.values().copied().max().unwrap_or(0);
        let mut cid_to_char: Vec<char> = vec!['\0'];
        cid_to_char.resize(max_cid as usize + 1, '\0');
        for (&c, &cid) in &char_to_cid {
            let idx = cid as usize;
            if idx < cid_to_char.len() {
                cid_to_char[idx] = c;
            }
        }

        let units_per_em = face.units_per_em() as f32;
        let scale = 1000.0 / units_per_em;
        let bb = face.global_bounding_box();

        // 度量：CID 字体用同一份字符集
        let mut widths = HashMap::new();
        for &c in char_to_cid.keys() {
            if c == '\0' {
                continue;
            }
            let w = face
                .glyph_index(c)
                .and_then(|gid| face.glyph_hor_advance(gid))
                .map(|a| a as f32 * scale)
                .unwrap_or(600.0);
            widths.insert(c, w);
        }

        let base_name = font_path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("CJKFont")
            .to_string();

        Ok(Self {
            char_to_cid,
            cid_to_char,
            subset_bytes,
            font_bbox: [
                bb.x_min as f32 * scale,
                bb.y_min as f32 * scale,
                bb.x_max as f32 * scale,
                bb.y_max as f32 * scale,
            ],
            ascent: face.ascender() as f32 * scale,
            descent: face.descender() as f32 * scale,
            base_name,
            widths,
        })
    }

    /// 把字符串编码成 Identity-H 的 hex CID 串 `<CID1CID2...>`。
    pub fn encode_cid_hex(&self, text: &str) -> String {
        let hex: String = text
            .chars()
            .map(|c| {
                let cid = self.cid_of(c);
                format!("{cid:04X}")
            })
            .collect();
        format!("<{hex}>")
    }

    /// 字体是否覆盖该字符（有可写出的 CID）。
    pub fn covers(&self, c: char) -> bool {
        self.char_to_cid.contains_key(&c)
    }

    /// 字符 → CID。字体无该字形时回退到 `?`（仍有 ToUnicode 与正确步进），
    /// 避免落到 CID 0/.notdef 造成「无字 + 宽度按 1em」的静默错位。
    pub fn cid_of(&self, c: char) -> u16 {
        if let Some(&cid) = self.char_to_cid.get(&c) {
            return cid;
        }
        self.char_to_cid.get(&'?').copied().unwrap_or(0)
    }

    /// 按 CID 顺序的宽度数组（1000 单位），供 CIDFont 的 `/W` 使用。
    pub fn widths_by_cid(&self) -> Vec<f32> {
        self.cid_to_char
            .iter()
            .map(|&c| {
                if c == '\0' {
                    1000.0
                } else {
                    self.widths.get(&c).copied().unwrap_or(1000.0)
                }
            })
            .collect()
    }
}

impl TextMetrics for FontResource {
    fn width_of(&self, c: char, size: f32) -> f32 {
        self.widths.get(&c).copied().unwrap_or(600.0) * size / 1000.0
    }
}
/// 写入一套 Type0/CIDFontType2 字体对象（主字体与回退字体共用）。
pub(super) fn write_type0_font(
    pdf: &mut Pdf,
    font: &FontResource,
    font_desc_ref: Ref,
    cid_font_ref: Ref,
    type0_ref: Ref,
    tu_cmap_ref: Ref,
    font_stream_ref: Ref,
) {
    let base_name_bytes = font.base_name.as_bytes();
    pdf.font_descriptor(font_desc_ref)
        .name(Name(base_name_bytes))
        .flags(FontFlags::NON_SYMBOLIC)
        .bbox(Rect::new(
            font.font_bbox[0],
            font.font_bbox[1],
            font.font_bbox[2],
            font.font_bbox[3],
        ))
        .italic_angle(0.0)
        .ascent(font.ascent)
        .descent(font.descent)
        .stem_v(80.0)
        .font_file2(font_stream_ref);

    let widths = font.widths_by_cid();
    let mut cid = pdf.cid_font(cid_font_ref);
    cid.subtype(CidFontType::Type2)
        .base_font(Name(base_name_bytes))
        .system_info(pdf_writer::types::SystemInfo {
            registry: Str(b"Adobe"),
            ordering: Str(b"Identity"),
            supplement: 0,
        })
        .font_descriptor(font_desc_ref)
        .default_width(1000.0)
        .cid_to_gid_map_predefined(Name(b"Identity"));
    // 不写 /W 时所有字形按 /DW=1000 步进，ASCII 会整体越出版心。
    cid.widths().consecutive(0, widths.iter().copied());
    drop(cid);

    pdf.stream(font_stream_ref, &font.subset_bytes);

    let cmap = build_to_unicode_cmap(&font.cid_to_char);
    pdf.stream(tu_cmap_ref, &cmap);

    let mut d = pdf.indirect(type0_ref).dict();
    d.pair(Name(b"Type"), Name(b"Font"));
    d.pair(Name(b"Subtype"), Name(b"Type0"));
    d.pair(Name(b"BaseFont"), Name(base_name_bytes));
    d.pair(Name(b"Encoding"), Name(b"Identity-H"));
    d.insert(Name(b"DescendantFonts"))
        .array()
        .push()
        .primitive(cid_font_ref);
    d.pair(Name(b"ToUnicode"), tu_cmap_ref);
    drop(d);
}
/// 为主字体缺字选择回退字体：按候选顺序逐个探测字形覆盖，把字符分配给
/// 第一个真正覆盖它的字体，并只为该字体子集化这些字符。
/// 返回顺序即 PDF 资源名顺序（/F2、/F3…）。
pub(super) fn load_fallback_fonts(missing: &[char]) -> Vec<FontResource> {
    let mut remaining: BTreeSet<char> = missing.iter().copied().filter(|c| *c != '\0').collect();
    let mut fonts: Vec<FontResource> = Vec::new();
    for path in fallback_font_candidates() {
        if remaining.is_empty() {
            break;
        }
        let Ok(bytes) = std::fs::read(path) else {
            continue;
        };
        let Ok(face) = ttf_parser::Face::parse(&bytes, 0) else {
            continue;
        };
        let covered: Vec<char> = remaining
            .iter()
            .copied()
            .filter(|c| face.glyph_index(*c).is_some())
            .collect();
        if covered.is_empty() {
            continue;
        }
        let Ok(f) = FontResource::load_and_subset(Path::new(path), covered.iter().copied(), false)
        else {
            continue;
        };
        // 子集化后仍以实际可写出的 CID 为准（防御 ttf-parser 与 subsetter 的口径差异）。
        let actually: Vec<char> = covered.iter().copied().filter(|c| f.covers(*c)).collect();
        if actually.is_empty() {
            continue;
        }
        for c in &actually {
            remaining.remove(c);
        }
        fonts.push(f);
    }
    fonts
}
