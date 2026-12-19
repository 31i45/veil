//! 极简 TOML 子集解析：容错读取、严格 AST 回退与配置解码。

use std::str::FromStr;

use crate::error::{TextTarget, UiError};

use super::config::{
    clamp_doc_margin_px, clamp_font_size, clamp_line_height, Config, DocFontFamily, DocMargin,
    ThemeMode, UiLanguage, WindowGeom, DEFAULT_DOC_FONT_SIZE, DEFAULT_DOC_LINE_HEIGHT,
    DOC_FONT_FACE_MAX_LEN, DOC_FONT_FAMILY_MAX_LEN, EXPORT_MARGIN_MM_MAX, EXPORT_MARGIN_MM_MIN,
};

/// 解析结果：`ignored` 为无法识别的条目数（调用方提示后忽略）。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct ConfigParse {
    pub config: Config,
    pub ignored: usize,
}

/// 极简配置解析：识别顶层 `mode`/`export_*`、正文排版键
/// `doc_font_family`/`doc_font_face`/`doc_font_size`/`doc_line_height`/
/// `doc_margin`/`doc_margin_px`/`allow_remote_images`/`source_plain_lines`
/// 与成组的窗口键 `window_width`/`window_height`/`window_x`/`window_y`，其余条目计数忽略。
/// 排版数值越界按夹取处理（不计数），类型/字面量非法才计入 ignored；
/// 字号先夹 10..=32，行高再按「字号..=字号×3」夹取（与键出现顺序无关）。
/// 窗口键必须四个齐全且宽 ≥480、高 ≥360（均 ≤8192）才产出几何；只出现一部分或值非法时不产出，
/// 已出现（含非法）的窗口键各计一次 `ignored`（完全不含窗口键的旧配置不计数）。
/// 段标题行（如历史格式 `[theme]`）不承载配置项，直接跳过；
/// 同一键重复出现时后者生效（无歧义地覆盖）。
pub fn parse_config(text: &str) -> ConfigParse {
    let mut out = ConfigParse::default();
    let mut font_size: Option<f32> = None;
    let mut line_height: Option<f32> = None;
    let mut win_seen = [false; 4];
    let mut win_w = None;
    let mut win_h = None;
    let mut win_x = None;
    let mut win_y = None;

    // 从 toml_edit AST 或 fallback 中拉平所有 key → Value 对（段标题下的键也归入顶层）。
    let pairs = collect_entries(text, &mut out.ignored);

    for (key, value) in pairs {
        match key.as_str() {
            "mode" => match value.as_str().and_then(ThemeMode::parse) {
                Some(m) => out.config.mode = m,
                None => out.ignored += 1,
            },
            // 界面语言：旧配置无此键 → Auto（跟随系统，行为与改造前一致）。
            "ui_language" => match value.as_str().and_then(UiLanguage::parse) {
                Some(l) => out.config.ui_language = l,
                None => out.ignored += 1,
            },
            "export_margin_mm" => {
                let v = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|i| i as f64));
                match v {
                    Some(v) if v.is_finite() && v >= 0.0 => {
                        out.config.export_margin_mm =
                            (v as f32).clamp(EXPORT_MARGIN_MM_MIN, EXPORT_MARGIN_MM_MAX)
                    }
                    _ => out.ignored += 1,
                }
            }
            "export_page_numbers" => match value.as_bool() {
                Some(v) => out.config.export_page_numbers = v,
                None => out.ignored += 1,
            },
            "export_toc" => match value.as_bool() {
                Some(v) => out.config.export_toc = v,
                None => out.ignored += 1,
            },
            "doc_font_family" => match value
                .as_str()
                .filter(|s| s.len() <= DOC_FONT_FAMILY_MAX_LEN)
                .and_then(DocFontFamily::parse)
            {
                Some(f) => out.config.doc_font_family = f,
                None => out.ignored += 1,
            },
            "doc_font_face" => match value.as_str() {
                Some(s) if !s.is_empty() && s.len() <= DOC_FONT_FACE_MAX_LEN => {
                    out.config.doc_font_face = Some(s.to_string());
                }
                _ => out.ignored += 1,
            },
            "doc_font_size" => {
                let v = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|i| i as f64));
                match v {
                    Some(v) if v.is_finite() => font_size = Some(v as f32),
                    _ => out.ignored += 1,
                }
            }
            "doc_line_height" => {
                let v = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|i| i as f64));
                match v {
                    Some(v) if v.is_finite() => line_height = Some(v as f32),
                    _ => out.ignored += 1,
                }
            }
            // 屏幕版心档位：旧配置无此键时保持 Standard（16px，行为不变）。
            "doc_margin" => match value.as_str().and_then(DocMargin::parse) {
                Some(m) => out.config.doc_margin = m,
                None => out.ignored += 1,
            },
            "doc_margin_px" => {
                let v = value
                    .as_float()
                    .or_else(|| value.as_integer().map(|i| i as f64));
                match v {
                    Some(v) if v.is_finite() => {
                        out.config.doc_margin_px = clamp_doc_margin_px(v as f32)
                    }
                    _ => out.ignored += 1,
                }
            }
            // 已移除的旧键（平滑滚动开关）：滚动固定为瞬时，静默忽略且不提示未知键。
            "smooth_scroll" => {}
            "allow_remote_images" => match value.as_bool() {
                Some(v) => out.config.allow_remote_images = v,
                None => out.ignored += 1,
            },
            "source_plain_lines" => match value.as_bool() {
                Some(v) => out.config.source_plain_lines = v,
                None => out.ignored += 1,
            },
            // 已移除的旧键（Mermaid 插入策略）：静默忽略，快照动作永远落盘本地资产。
            "mermaid_insert_url" => {}
            // 已移除的旧键（进程内 Mermaid 渲染开关）：静默忽略，不产生「无法识别」提示。
            "mermaid_render" => {}
            "tab_width" => match value.as_integer() {
                Some(v) if v == 2 || v == 4 => out.config.tab_width = v as u8,
                _ => out.ignored += 1,
            },
            // 焦点压暗档位（契约 §十二）：只接受闭集 28/40/48，其它值视为无法识别。
            "focus_dim_percent" => match value.as_integer() {
                Some(v) if (0..=255).contains(&v) => {
                    let p = v as u8;
                    if crate::tokens::alpha::is_focus_dim_percent(p) {
                        out.config.focus_dim_percent = p;
                    } else {
                        out.ignored += 1;
                    }
                }
                _ => out.ignored += 1,
            },
            // 已移除的旧键（图片缓存上限）：已固化为常量 DEFAULT_IMAGE_CACHE_LIMIT_MB，
            // 任何值静默忽略，不改变行为、不产生「无法识别」提示。
            "image_cache_limit_mb" => {}
            "window_width" => {
                win_seen[0] = true;
                win_w = value
                    .as_integer()
                    .and_then(|n| (480..=8192).contains(&(n as u32)).then_some(n as u32));
            }
            "window_height" => {
                win_seen[1] = true;
                win_h = value
                    .as_integer()
                    .and_then(|n| (360..=8192).contains(&(n as u32)).then_some(n as u32));
            }
            "window_x" => {
                win_seen[2] = true;
                win_x = value.as_integer().map(|n| n as i32);
            }
            "window_y" => {
                win_seen[3] = true;
                win_y = value.as_integer().map(|n| n as i32);
            }
            _ => out.ignored += 1,
        }
    }
    let size = clamp_font_size(font_size.unwrap_or(DEFAULT_DOC_FONT_SIZE));
    out.config.doc_font_size = size;
    out.config.doc_line_height =
        clamp_line_height(line_height.unwrap_or(DEFAULT_DOC_LINE_HEIGHT), size);
    out.config.window = match (win_w, win_h, win_x, win_y) {
        (Some(width), Some(height), Some(x), Some(y)) => Some(WindowGeom {
            width,
            height,
            x,
            y,
        }),
        _ => {
            out.ignored += win_seen.iter().filter(|seen| **seen).count();
            None
        }
    };
    out
}

/// 提取所有 key → Value 对。优先用 toml_edit 严格解析（合法 TOML）；
/// 若失败（重复键等宽容场景）则 fallback 到手动逐行 key=value 提取，
/// 值类型由 toml_edit::Value::from_str 解析（自动处理引号/布尔/数字）。
fn collect_entries(text: &str, ignored: &mut usize) -> Vec<(String, toml_edit::Value)> {
    match toml_edit::DocumentMut::from_str(text) {
        Ok(doc) => {
            let mut out = Vec::new();
            flatten_table(doc.as_table(), &mut out);
            out
        }
        Err(_) => {
            let mut out = Vec::new();
            for raw in text.lines() {
                let line = strip_comment_fallback(raw).trim();
                if line.is_empty() || line.starts_with('[') {
                    continue;
                }
                let Some((key, val_str)) = line.split_once('=') else {
                    *ignored += 1;
                    continue;
                };
                let key = key.trim().to_string();
                let val_str = val_str.trim();
                match toml_edit::Value::from_str(val_str) {
                    Ok(v) => out.push((key, v)),
                    Err(_) => *ignored += 1,
                }
            }
            out
        }
    }
}

/// 把 toml_edit 解析成功的 Table 里所有条目拉平，包括嵌套表（旧格式 [theme] 段下的键）。
fn flatten_table(t: &toml_edit::Table, out: &mut Vec<(String, toml_edit::Value)>) {
    for (k, item) in t.iter() {
        match item {
            toml_edit::Item::Value(v) => out.push((k.to_string(), v.clone())),
            toml_edit::Item::Table(sub) => flatten_table(sub, out),
            _ => {}
        }
    }
}

/// 宽容解析 fallback 用的极简注释剥离。引号内 `#` 不计；不处理转义。
fn strip_comment_fallback(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (i, c) in line.char_indices() {
        match quote {
            Some(q) if c == q => quote = None,
            Some(_) => {}
            None => match c {
                '"' | '\'' => quote = Some(c),
                '#' => return &line[..i],
                _ => {}
            },
        }
    }
    line
}

/// 配置文件字节 → 解析结果：剥 BOM、要求合法 UTF-8（非法编码整体拒绝，用默认主题）。
/// 启动前读取配置里的界面语言（供产品层在 `i18n::init_locale` 之前决策）。
///
/// 只关心 `ui_language` 这一个键，故对非 UTF-8/缺失/非法值一律返回 `None`
/// （等同 `auto`：交给 `VEIL_UI_LANG` 或系统 UI 语言），不因配置损坏而拒绝启动。
pub fn ui_language_from_config_bytes(bytes: &[u8]) -> Option<&'static str> {
    let text = std::str::from_utf8(bytes).ok()?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    parse_config(text).config.ui_language.code()
}

pub fn decode_config(bytes: &[u8]) -> Result<ConfigParse, UiError> {
    let text = std::str::from_utf8(bytes).map_err(|_| UiError::not_utf8(TextTarget::Config))?;
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    Ok(parse_config(text))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::config::{env_force_source_plain, DEFAULT_IMAGE_CACHE_LIMIT_MB};

    fn parse(text: &str) -> ConfigParse {
        parse_config(text)
    }

    #[test]
    fn empty_config_defaults_to_system_without_notice() {
        let p = parse("");
        assert_eq!(p.config.mode, ThemeMode::System);
        assert_eq!(p.ignored, 0);
        assert_eq!(parse("# 只有注释\n\n").ignored, 0);
    }

    #[test]
    fn reads_mode_key_plain_and_legacy_section() {
        assert_eq!(parse("mode = \"dark\"").config.mode, ThemeMode::Dark);
        assert_eq!(parse("mode = 'light'").config.mode, ThemeMode::Light);
        assert_eq!(parse("mode = \"system\"").config.mode, ThemeMode::System);
        // 历史格式段标题行跳过，不产生 ignored
        let p = parse("[theme]\nmode = \"dark\"");
        assert_eq!((p.config.mode, p.ignored), (ThemeMode::Dark, 0));
    }

    #[test]
    fn ignores_unknown_keys_sections_and_bare_values() {
        // 裸值不是 TOML 字符串；未知键/无等号行均计入 ignored；段标题行静默跳过
        let p = parse("mode = dark\n[theme]\nfoo = \"x\"\nmode = \"light\"\nbar = 1\n");
        assert_eq!(p.config.mode, ThemeMode::Light);
        assert_eq!(p.ignored, 3, "顶层裸值 mode + foo + bar");
        assert_eq!(parse("[other]\nmode = \"dark\"\n").ignored, 0);
    }

    #[test]
    fn invalid_mode_value_is_ignored_and_keeps_default() {
        let p = parse("[theme]\nmode = \"auto\"");
        assert_eq!(p.config.mode, ThemeMode::System);
        assert_eq!(p.ignored, 1);
    }

    #[test]
    fn comments_respect_quotes_and_crlf() {
        let p = parse("[theme] # 段注释\r\nmode = \"dark\" # 行尾注释\r\n");
        assert_eq!(p.config.mode, ThemeMode::Dark);
        assert_eq!(p.ignored, 0);
        // 引号内的 # 属于值；该值非法 → 忽略而非误切
        assert_eq!(parse("[theme]\nmode = \"da#rk\"").ignored, 1);
    }

    #[test]
    fn duplicate_mode_last_wins() {
        let p = parse("[theme]\nmode = \"light\"\nmode = \"dark\"");
        assert_eq!(p.config.mode, ThemeMode::Dark);
        assert_eq!(p.ignored, 0);
    }

    #[test]
    fn decode_rejects_invalid_utf8_and_strips_bom() {
        assert!(decode_config(&[0xff, 0xfe, 0x00]).is_err());
        let bytes = b"\xef\xbb\xbf[theme]\nmode = \"dark\"\n";
        assert_eq!(decode_config(bytes).unwrap().config.mode, ThemeMode::Dark);
    }

    #[test]
    fn config_round_trips_through_toml() {
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            let cfg = Config {
                mode,
                export_margin_mm: 12.5,
                export_page_numbers: false,
                export_toc: true,
                ..Config::default()
            };
            let text = cfg.to_toml();
            assert!(!text.contains("[theme]"), "新版配置不再写段标题");
            assert!(!text.contains("window_"), "无几何时不写窗口键");
            let p = parse(&text);
            assert_eq!(p.config, cfg);
            assert_eq!(p.ignored, 0, "自产配置不得含无法识别条目");
        }
    }

    #[test]
    fn doc_font_face_round_trips_and_old_config_keeps_presets() {
        // 自定义字族（含需转义字符）必须严格往返；四档预置语义不受影响。
        let cfg = Config {
            doc_font_family: DocFontFamily::Serif,
            doc_font_face: Some("Noto Serif CJK SC".to_string()),
            ..Config::default()
        };
        let p = parse(&cfg.to_toml());
        assert_eq!(p.config, cfg);
        assert_eq!(p.ignored, 0);
        assert!(cfg
            .to_toml()
            .contains("doc_font_face = \"Noto Serif CJK SC\""));

        let escaped = Config {
            doc_font_face: Some("Quote\"Back\\slash".to_string()),
            ..Config::default()
        };
        assert_eq!(parse(&escaped.to_toml()).config, escaped);

        // 旧配置没有该键 → None，其余字段照旧（视觉行为完全不变）。
        let legacy = parse("mode = \"dark\"\ndoc_font_family = \"serif\"\n");
        assert_eq!(legacy.config.doc_font_face, None);
        assert_eq!(legacy.config.doc_font_family, DocFontFamily::Serif);
        assert_eq!(legacy.config.mode, ThemeMode::Dark);
        assert_eq!(legacy.ignored, 0);
    }

    /// 版心档位：TOML 往返严格互逆；旧配置无键 → Standard + 16（行为不变）。
    #[test]
    fn doc_margin_round_trips_and_legacy_defaults_to_standard() {
        for mode in [
            DocMargin::Compact,
            DocMargin::Standard,
            DocMargin::Relaxed,
            DocMargin::Full,
            DocMargin::Custom,
        ] {
            let cfg = Config {
                doc_margin: mode,
                doc_margin_px: 28.5,
                ..Config::default()
            };
            let text = cfg.to_toml();
            assert!(
                text.contains(&format!("doc_margin = \"{}\"", mode.as_str())),
                "{text}"
            );
            assert!(text.contains("doc_margin_px = 28.5"), "{text}");
            let p = parse(&text);
            assert_eq!(p.config, cfg, "往返必须恒等：{mode:?}");
            assert_eq!(p.ignored, 0);
        }
        let legacy = parse("mode = \"dark\"\n");
        assert_eq!(legacy.config.doc_margin, DocMargin::Standard);
        assert_eq!(legacy.config.doc_margin_px, 16.0);
        assert_eq!(legacy.config.doc_margin.margin_px(16.0), 16.0);
        assert_eq!(legacy.ignored, 0);
    }

    /// 档位字符串严格小写互逆；自定义像素值夹取 4..=200，非法字面量计数忽略。
    #[test]
    fn doc_margin_values_are_strict_and_clamped() {
        for mode in [
            DocMargin::Compact,
            DocMargin::Standard,
            DocMargin::Relaxed,
            DocMargin::Full,
            DocMargin::Custom,
        ] {
            assert_eq!(DocMargin::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(DocMargin::parse("Wide"), None, "严格小写");
        assert_eq!(parse("doc_margin = \"wide\"").ignored, 1);
        assert_eq!(
            parse("doc_margin = \"full\"").config.doc_margin,
            DocMargin::Full
        );

        assert_eq!(parse("doc_margin_px = 1").config.doc_margin_px, 4.0);
        assert_eq!(parse("doc_margin_px = 999").config.doc_margin_px, 200.0);
        assert_eq!(parse("doc_margin_px = 32.5").config.doc_margin_px, 32.5);
        assert_eq!(parse("doc_margin_px = abc").ignored, 1);
        assert_eq!(parse("doc_margin_px = inf").ignored, 1);

        // 档位解析出的实际边距：Full 忽略自定义值，Custom 用夹取后的值。
        assert_eq!(DocMargin::Full.margin_px(120.0), 16.0);
        assert_eq!(DocMargin::Custom.margin_px(0.0), 4.0);
        assert_eq!(DocMargin::Custom.margin_px(999.0), 200.0);
    }

    /// 界面语言：三值 TOML 严格互逆；旧配置无键 → auto（行为与改造前一致）。
    #[test]
    fn ui_language_round_trips_and_legacy_defaults_to_auto() {
        for lang in [UiLanguage::Auto, UiLanguage::ZhCn, UiLanguage::EnUs] {
            assert_eq!(UiLanguage::parse(lang.as_str()), Some(lang));
            let cfg = Config {
                ui_language: lang,
                ..Config::default()
            };
            let text = cfg.to_toml();
            assert!(
                text.contains(&format!("ui_language = \"{}\"", lang.as_str())),
                "{text}"
            );
            let p = parse(&text);
            assert_eq!(p.config, cfg, "往返必须恒等：{lang:?}");
            assert_eq!(p.ignored, 0);
        }
        assert_eq!(UiLanguage::parse("Auto"), None, "严格大小写");

        let legacy = parse("mode = \"dark\"\n");
        assert_eq!(legacy.config.ui_language, UiLanguage::Auto);
        assert_eq!(legacy.ignored, 0);
        // 非法值：按 auto 处理并计入 ignored，不影响启动。
        let bad = parse("ui_language = \"fr-FR\"\n");
        assert_eq!(bad.config.ui_language, UiLanguage::Auto);
        assert_eq!(bad.ignored, 1);

        // 启动前读取：BOM/非法 UTF-8/auto 都返回 None（交给环境变量/系统语言）。
        assert_eq!(
            ui_language_from_config_bytes("\u{feff}ui_language = \"en-US\"\n".as_bytes()),
            Some("en-US")
        );
        assert_eq!(
            ui_language_from_config_bytes(b"ui_language = \"zh-CN\"\n"),
            Some("zh-CN")
        );
        assert_eq!(
            ui_language_from_config_bytes(b"ui_language = \"auto\"\n"),
            None
        );
        assert_eq!(ui_language_from_config_bytes(b"mode = \"dark\"\n"), None);
        assert_eq!(ui_language_from_config_bytes(&[0xff, 0xfe]), None);
    }

    /// PDF 页边距（`export_margin_mm`）与屏幕版心互不影响：解析、序列化、取值都独立。
    #[test]
    fn pdf_margin_is_independent_of_doc_margin() {
        let cfg = Config {
            doc_margin: DocMargin::Full,
            doc_margin_px: 120.0,
            export_margin_mm: 12.5,
            ..Config::default()
        };
        let p = parse(&cfg.to_toml());
        assert_eq!(p.config.export_margin_mm, 12.5, "PDF 边距必须原样保留");
        assert_eq!(p.config.doc_margin, DocMargin::Full);
        assert_eq!(p.config.doc_margin_px, 120.0);

        // 只给 PDF 边距：屏幕版心保持默认 Standard + 16。
        let p = parse("export_margin_mm = 30\n");
        assert_eq!(p.config.export_margin_mm, 30.0);
        assert_eq!(p.config.doc_margin, DocMargin::Standard);
        assert_eq!(p.config.doc_margin_px, 16.0);

        // 只给屏幕版心：PDF 边距保持默认 20mm，运行时边距只读档位。
        let p = parse("doc_margin = \"relaxed\"\ndoc_margin_px = 48\n");
        assert_eq!(p.config.export_margin_mm, 20.0);
        assert_eq!(p.config.doc_margin.margin_px(p.config.doc_margin_px), 32.0);
    }

    /// 配置解析、设置 UI 与 PDF 排版共用同一区间：0–5 → 5，>50 → 50。
    #[test]
    fn export_margin_clamps_to_shared_pdf_interval() {
        assert_eq!(parse("export_margin_mm = 0\n").config.export_margin_mm, 5.0);
        assert_eq!(
            parse("export_margin_mm = 2.5\n").config.export_margin_mm,
            5.0
        );
        assert_eq!(parse("export_margin_mm = 5\n").config.export_margin_mm, 5.0);
        assert_eq!(
            parse("export_margin_mm = 50\n").config.export_margin_mm,
            50.0
        );
        assert_eq!(
            parse("export_margin_mm = 60\n").config.export_margin_mm,
            50.0
        );
    }

    #[test]
    fn doc_font_face_rejects_overlong_and_empty_values() {
        let long = "字".repeat(22); // 66 字节 > 64
        let p = parse(&format!("doc_font_face = \"{long}\"\n"));
        assert_eq!(p.config.doc_font_face, None);
        assert_eq!(p.ignored, 1, "超长字族视为无法识别");

        let p = parse("doc_font_face = \"\"\n");
        assert_eq!(p.config.doc_font_face, None);
        assert_eq!(p.ignored, 1, "空字族视为无法识别");
    }

    #[test]
    fn preserving_save_writes_and_removes_doc_font_face() {
        let original = "# 顶部注释\nmode = \"light\"\n";
        let with_face = Config {
            doc_font_face: Some("SimSun".to_string()),
            ..Config::default()
        };
        let saved = with_face.to_toml_preserving(Some(original));
        assert!(saved.contains("doc_font_face = \"SimSun\""), "{saved}");
        assert_eq!(parse(&saved).config, with_face);

        // 改回四档预置：旧键必须移除，重启后不得读回旧字族。
        let back_to_preset = Config {
            doc_font_family: DocFontFamily::Sans,
            ..Config::default()
        };
        let saved_again = back_to_preset.to_toml_preserving(Some(&saved));
        assert!(!saved_again.contains("doc_font_face"), "{saved_again}");
        assert_eq!(parse(&saved_again).config, back_to_preset);
    }

    #[test]
    fn save_preserves_comments_unknown_keys_and_order() {
        let original =
            "# 手写注释\nmode = \"light\" # 行尾注释\nmy_unknown = 123\ninline = { a = 1 }\n";
        let cfg = Config {
            mode: ThemeMode::Dark,
            export_toc: false,
            ..Config::default()
        };
        let out = cfg.to_toml_preserving(Some(original));
        assert!(out.contains("# 手写注释"), "{out}");
        assert!(out.contains("my_unknown = 123"), "{out}");
        assert!(out.contains("inline = { a = 1 }"), "{out}");
        assert!(out.contains("mode = \"dark\""), "{out}");
        let p = parse(&out);
        assert_eq!(p.config, cfg, "保存后重新加载必须等价");
        assert_eq!(p.ignored, 2, "未知键与内联表仍按既有口径计数");
    }

    /// 配置兼容（Task 6.1）：未知键不崩溃且不影响已知键解析；保存时保留未知键与注释
    /// 并更新已知键；保存后再次解析，已知键值不变（往返）。
    #[test]
    fn unknown_keys_ignored_then_preserved_on_save_roundtrip() {
        let original = "# 顶部注释\nmode = \"light\" # 行尾注释\nfuture_flag = true\nfuture_table = { a = 1 }\n";
        // 读取：未知键计 ignored，已知键照常解析。
        let parsed = parse(original);
        assert_eq!(parsed.config.mode, ThemeMode::Light);
        assert_eq!(parsed.ignored, 2, "未知键只计数，不影响已知键");

        // 保存：注释、未知键、键顺序保留，已知键被更新。
        let updated = Config {
            mode: ThemeMode::Dark,
            tab_width: 2,
            ..Config::default()
        };
        let saved = updated.to_toml_preserving(Some(original));
        assert!(saved.contains("# 顶部注释"), "{saved}");
        assert!(saved.contains("# 行尾注释"), "{saved}");
        assert!(saved.contains("future_flag = true"), "{saved}");
        assert!(saved.contains("future_table = { a = 1 }"), "{saved}");
        assert!(saved.contains("mode = \"dark\""), "{saved}");

        // 往返：再次解析得到更新后的已知键；再次保存不改变已知键值。
        let reloaded = parse(&saved);
        assert_eq!(reloaded.config.mode, ThemeMode::Dark);
        assert_eq!(reloaded.config.tab_width, 2);
        let saved_again = reloaded.config.to_toml_preserving(Some(&saved));
        assert_eq!(parse(&saved_again).config, reloaded.config);
    }

    #[test]
    fn save_falls_back_to_regeneration_for_non_strict_input() {
        let cfg = Config {
            mode: ThemeMode::Dark,
            ..Config::default()
        };
        // 非法值、重复键、任何表段（含历史 [theme]）都必须回退整文件重生成。
        for original in [
            "mode = \nexport_toc = true\n",
            "mode = \"dark\"\nmode = \"light\"\n",
            "[theme]\nmode = \"dark\"\n",
            "[other]\nfoo = 1\n",
        ] {
            assert_eq!(
                cfg.to_toml_preserving(Some(original)),
                cfg.to_toml(),
                "应回退：{original:?}"
            );
        }
        assert_eq!(cfg.to_toml_preserving(None), cfg.to_toml());
    }

    #[test]
    fn config_round_trips_window_geometry() {
        let cfg = Config {
            mode: ThemeMode::Dark,
            export_margin_mm: 15.0,
            export_page_numbers: false,
            export_toc: true,
            window: Some(WindowGeom {
                width: 1200,
                height: 800,
                x: -40,
                y: 60,
            }),
            ..Config::default()
        };
        let p = parse(&cfg.to_toml());
        assert_eq!(p.config, cfg);
        assert_eq!(p.ignored, 0);
    }

    #[test]
    fn legacy_config_without_window_keys_has_no_geometry() {
        let p = parse(
            "mode = \"light\"\nexport_margin_mm = 10\nexport_page_numbers = false\nexport_toc = false\n",
        );
        assert_eq!(p.config.window, None);
        assert_eq!(p.ignored, 0);
    }

    #[test]
    fn partial_window_keys_are_ignored_as_a_group() {
        let p = parse("window_width = 1200\nwindow_height = 800\n");
        assert_eq!(p.config.window, None);
        assert_eq!(p.ignored, 2, "已出现的两个窗口键各计一次");
    }

    #[test]
    fn out_of_range_window_width_is_ignored() {
        let p = parse("window_width = 0\n");
        assert_eq!(p.config.window, None);
        assert_eq!(p.ignored, 1, "只出现 width：非法值计一次");
    }

    #[test]
    fn minimum_window_size_is_480_by_360() {
        let ok = parse("window_width = 480\nwindow_height = 360\nwindow_x = 0\nwindow_y = 0\n");
        assert_eq!(
            ok.config.window,
            Some(WindowGeom {
                width: 480,
                height: 360,
                x: 0,
                y: 0
            })
        );
        let bad = parse("window_width = 480\nwindow_height = 359\nwindow_x = 0\nwindow_y = 0\n");
        assert_eq!(bad.config.window, None);
        assert_eq!(bad.ignored, 4, "四键齐全但 height 越界：整组计四次");
    }

    #[test]
    fn missing_export_keys_use_defaults() {
        let p = parse("mode = \"dark\"\n");
        assert_eq!(p.ignored, 0);
        assert_eq!(p.config.export_margin_mm, 20.0);
        assert!(p.config.export_page_numbers);
        assert!(p.config.export_toc);
        assert_eq!(p.config.mode, ThemeMode::Dark);
    }

    #[test]
    fn invalid_export_values_are_ignored_and_keep_defaults() {
        let p = parse("export_margin_mm = abc\nexport_page_numbers = \"true\"\nexport_toc = yes\n");
        assert_eq!(p.ignored, 3);
        assert_eq!(p.config, Config::default());
        // 负/非有限边距同样拒绝
        assert_eq!(parse("export_margin_mm = -1").ignored, 1);
        assert_eq!(
            parse("export_margin_mm = inf").config.export_margin_mm,
            20.0
        );
    }

    #[test]
    fn doc_typography_keys_round_trip_and_default_when_missing() {
        // 三键齐全往返
        let cfg = Config {
            doc_font_family: DocFontFamily::Serif,
            doc_font_size: 18.0,
            doc_line_height: 27.0,
            ..Config::default()
        };
        let text = cfg.to_toml();
        for key in ["doc_font_family", "doc_font_size", "doc_line_height"] {
            assert!(text.contains(key), "序列化必须包含 {key}");
        }
        let p = parse(&text);
        assert_eq!(p.config, cfg);
        assert_eq!(p.ignored, 0);
        // 旧配置缺三键 → 全部取默认值且不产生 ignored
        let p = parse("mode = \"dark\"\n");
        assert_eq!(p.config.doc_font_family, DocFontFamily::System);
        assert_eq!(p.config.doc_font_size, 16.0);
        assert_eq!(p.config.doc_line_height, 26.0);
        assert_eq!(p.ignored, 0);
        // 字体族四值严格互逆
        for f in [
            DocFontFamily::System,
            DocFontFamily::Sans,
            DocFontFamily::Serif,
            DocFontFamily::Mono,
        ] {
            assert_eq!(DocFontFamily::parse(f.as_str()), Some(f));
        }
    }

    #[test]
    fn doc_typography_values_are_clamped_never_panic() {
        // 字号下限/上限
        let p = parse("doc_font_size = 0\ndoc_line_height = 0\n");
        assert_eq!(
            (p.config.doc_font_size, p.config.doc_line_height),
            (10.0, 10.0)
        );
        assert_eq!(p.ignored, 0, "越界是夹取而非忽略");
        let p = parse("doc_font_size = 999\ndoc_line_height = 99999\n");
        assert_eq!(
            (p.config.doc_font_size, p.config.doc_line_height),
            (32.0, 96.0)
        );
        assert_eq!(p.ignored, 0);
        // 行高小于字号 → 抬到字号；超过 3×字号 → 压到 3×
        assert_eq!(
            parse("doc_font_size = 20\ndoc_line_height = 5")
                .config
                .doc_line_height,
            20.0
        );
        assert_eq!(
            parse("doc_font_size = 20\ndoc_line_height = 100")
                .config
                .doc_line_height,
            60.0
        );
        // 与键出现顺序无关（行高先出现也按最终字号夹取）
        let p = parse("doc_line_height = 100\ndoc_font_size = 20\n");
        assert_eq!(
            (p.config.doc_font_size, p.config.doc_line_height),
            (20.0, 60.0)
        );
        // 非数值：忽略并回落默认
        let p = parse("doc_font_size = abc\ndoc_line_height = inf\n");
        assert_eq!(
            (p.config.doc_font_size, p.config.doc_line_height),
            (16.0, 26.0)
        );
        assert_eq!(p.ignored, 2);
    }

    #[test]
    fn unknown_or_overlong_font_family_is_ignored() {
        // 未知值 / 超长值 / 裸值均不可识别，回落默认且计数
        let overlong = format!("doc_font_family = \"{}\"", "x".repeat(65));
        for text in [
            "doc_font_family = \"fantasy\"".to_string(),
            overlong,
            "doc_font_family = system".to_string(),
        ] {
            let p = parse(&text);
            assert_eq!(p.config.doc_font_family, DocFontFamily::System, "{text}");
            assert_eq!(p.ignored, 1, "{text}");
        }
        // 合法值（含 64 长度内的已知值）正常读取
        let p = parse("doc_font_family = \"mono\"");
        assert_eq!(p.config.doc_font_family, DocFontFamily::Mono);
        assert_eq!(p.ignored, 0);
    }

    /// 旧配置 `smooth_scroll` 已删除：任何值都静默忽略（不改变行为、不产生「无法识别」提示）。
    #[test]
    fn legacy_smooth_scroll_key_is_silently_ignored() {
        for text in [
            "smooth_scroll = true\n",
            "smooth_scroll = false\n",
            "smooth_scroll = \"yes\"\n",
        ] {
            let p = parse(text);
            assert_eq!(p.ignored, 0, "旧键不得产生无法识别提示：{text}");
            assert_eq!(p.config, Config::default(), "旧键不得改变任何行为：{text}");
        }
        // 新序列化不再写出该键
        assert!(!Config::default().to_toml().contains("smooth_scroll"));
    }

    #[test]
    fn allow_remote_images_defaults_false_and_parses_explicit_bool() {
        // 空配置 / 旧配置缺键：默认阻止，且不产生 ignored
        let p = parse("");
        assert!(!p.config.allow_remote_images);
        assert_eq!(p.ignored, 0);
        assert!(!parse("mode = \"dark\"\n").config.allow_remote_images);
        // 用户显式关闭 / 打开的既有配置均保留原语义
        assert!(
            !parse("allow_remote_images = false")
                .config
                .allow_remote_images
        );
        assert!(
            parse("allow_remote_images = true")
                .config
                .allow_remote_images
        );
        // 非法字面量：回落安全默认并计数
        let p = parse("allow_remote_images = \"false\"");
        assert!(!p.config.allow_remote_images);
        assert_eq!(p.ignored, 1);
    }

    /// 图片缓存上限已固化为常量 DEFAULT_IMAGE_CACHE_LIMIT_MB：旧配置中的
    /// `image_cache_limit_mb` 键（任何值，含非法字面量）一律静默忽略，
    /// 不改变行为、不产生「无法识别」提示。
    #[test]
    fn image_cache_limit_defaults_and_parses_integer() {
        // 固化常量仍为 200 MiB（运行时图片缓存限额的单一来源）
        assert_eq!(DEFAULT_IMAGE_CACHE_LIMIT_MB, 200);
        // 空配置不产生 ignored
        let p = parse("");
        assert_eq!(p.ignored, 0);
        // 旧键任何值都不得改变配置、不得计数
        for text in [
            "image_cache_limit_mb = 512\n",
            "image_cache_limit_mb = 0\n",
            "image_cache_limit_mb = -1",
            "image_cache_limit_mb = 4097",
            "image_cache_limit_mb = \"200\"",
            "image_cache_limit_mb = 1.5",
        ] {
            let p = parse(text);
            assert_eq!(p.ignored, 0, "旧键不得产生无法识别提示：{text}");
            assert_eq!(p.config, Config::default(), "旧键不得改变任何行为：{text}");
        }
    }

    /// 新序列化不再写出 `image_cache_limit_mb`；含旧键的配置在保留式保存时被剥离，
    /// 往返解析恒等（旧键不回流为配置项）。
    #[test]
    fn image_cache_limit_round_trips_through_toml() {
        // 全新序列化不得包含该键
        assert!(
            !Config::default().to_toml().contains("image_cache_limit_mb"),
            "序列化不应再写出 image_cache_limit_mb"
        );
        // 含旧键的配置：解析不受影响（ignored 为 0、配置为默认）
        let legacy = "mode = \"dark\"\nimage_cache_limit_mb = 512\n";
        let p = parse(legacy);
        assert_eq!(p.ignored, 0);
        let expected = Config {
            mode: ThemeMode::Dark,
            ..Config::default()
        };
        assert_eq!(p.config, expected);
        // 保留式保存后旧键被剥离，重新解析仍恒等
        let saved = expected.to_toml_preserving(Some(legacy));
        assert!(!saved.contains("image_cache_limit_mb"), "保存应剥离旧键");
        let p2 = parse(&saved);
        assert_eq!(p2.config, expected);
        assert_eq!(p2.ignored, 0);
    }

    #[test]
    fn allow_remote_images_round_trips_through_toml() {
        for allow in [true, false] {
            let cfg = Config {
                allow_remote_images: allow,
                ..Config::default()
            };
            let text = cfg.to_toml();
            assert!(
                text.contains(&format!("allow_remote_images = {allow}")),
                "序列化必须写 {allow}: {text}"
            );
            let p = parse(&text);
            assert_eq!(p.config, cfg, "往返恒等");
            assert_eq!(p.ignored, 0);
        }
    }

    #[test]
    fn source_plain_lines_defaults_true_and_parses_bool() {
        assert!(Config::default().source_plain_lines);
        assert!(parse("mode = \"dark\"\n").config.source_plain_lines);
        assert!(
            parse("source_plain_lines = \"true\"")
                .config
                .source_plain_lines,
            "非法类型保留默认（开）并计入忽略"
        );
        assert!(
            !parse("source_plain_lines = false")
                .config
                .source_plain_lines
        );
        assert!(parse("source_plain_lines = true").config.source_plain_lines);
        let p = parse("source_plain_lines = \"yes\"");
        assert!(p.config.source_plain_lines);
        assert_eq!(p.ignored, 1, "非法字面量计入忽略");
    }

    #[test]
    fn source_plain_lines_round_trips_through_toml() {
        for enabled in [true, false] {
            let cfg = Config {
                source_plain_lines: enabled,
                ..Config::default()
            };
            let text = cfg.to_toml();
            assert!(
                text.contains(&format!("source_plain_lines = {enabled}")),
                "序列化必须写 {enabled}: {text}"
            );
            let p = parse(&text);
            assert_eq!(p.config, cfg, "往返恒等");
            assert_eq!(p.ignored, 0);
        }
    }

    #[test]
    fn source_plain_env_override_only_accepts_one() {
        assert!(env_force_source_plain(Some("1")));
        for other in [Some("0"), Some(""), Some("true"), Some("yes"), None] {
            assert!(!env_force_source_plain(other), "只认 1: {other:?}");
        }
        // 配置为 true 时即便环境变量非 1 也保持开启。
        let cfg = Config {
            source_plain_lines: true,
            ..Config::default()
        };
        assert!(cfg.source_plain_lines_enabled());
        let off = Config {
            source_plain_lines: false,
            ..Config::default()
        };
        // 测试环境默认不设置 VEIL_SOURCE_PLAIN；若被外部设置也不应与 false 配置冲突。
        if std::env::var("VEIL_SOURCE_PLAIN").ok().as_deref() != Some("1") {
            assert!(!off.source_plain_lines_enabled());
        }
    }

    /// 旧配置 `mermaid_insert_url` 已删除：无论 true/false/非法类型都静默忽略，
    /// 不计入 ignored（不打扰用户），也不再写回配置文件。
    #[test]
    fn legacy_mermaid_insert_url_key_is_silently_ignored() {
        for text in [
            "mermaid_insert_url = true\n",
            "mermaid_insert_url = false\n",
            "mermaid_insert_url = \"yes\"\n",
        ] {
            let p = parse(text);
            assert_eq!(p.ignored, 0, "旧键不得产生无法识别提示：{text}");
            assert_eq!(p.config, Config::default(), "旧键不得改变任何行为：{text}");
        }
        let out = Config::default().to_toml();
        assert!(!out.contains("mermaid_insert_url"), "{out}");
        assert_eq!(parse(&out).ignored, 0);
    }

    #[test]
    fn mode_str_round_trips() {
        for mode in [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark] {
            assert_eq!(ThemeMode::parse(mode.as_str()), Some(mode));
        }
        assert_eq!(ThemeMode::parse("Dark"), None, "严格小写");
    }
}
