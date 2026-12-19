//! 界面文案 key 化（N7/B8c）：默认 zh-CN 词条表 + `t()` 取词。
//!
//! 设计取舍：
//! - `Key` 枚举（`key.rs`）与 zh-CN 表（`zh_cn.rs`）由同一份条目清单维护，穷举性由测试守护
//!   （不会出现「有 key 无词条」）；
//! - 词条按语言分表（`zh-CN` / `en-US`），`t()` 按 `LOCALES` 顺序回退；两张表均全量，
//!   新增 key 时需同时补齐英文（只需填表，不改调用点）；
//! - 运行时语言由产品层在启动时经 `init_locale()` 确定（未初始化时默认 zh-CN）；
//!   `t()` / `missing()` 读运行时语言，英文覆盖一律走纯函数 `translate()` 测试，
//!   不在测试里改写全局语言（避免并发用例串扰）；
//! - 缺失 key 回退显示 key 的稳定 id（如 `menu.file.new`），debug 构建断言提示；
//!   测试构建跳过断言，保证「回退不 panic」可被单测覆盖。
//!
//! 显示等价是硬约束：所有 zh-CN 词条与 key 化前的字面量逐字一致，包括空格与全角标点。

use std::sync::OnceLock;

mod en_us;
mod key;
mod zh_cn;

pub use en_us::EN_US;
pub use key::Key;
pub use zh_cn::ZH_CN;

/// 语言表：`code` 为 BCP 47 风格标签；`entries` 为空表示尚未翻译，回退到下一份表。
pub struct Locale {
    pub code: &'static str,
    pub entries: &'static [(Key, &'static str)],
}

/// 默认 zh-CN；en-US 已翻译条目优先，未翻译条目回退 zh-CN。
pub const LOCALES: &[Locale] = &[
    Locale {
        code: "zh-CN",
        entries: ZH_CN,
    },
    Locale {
        code: "en-US",
        entries: EN_US,
    },
];

/// 未初始化时的默认语言。
const DEFAULT_LOCALE: &str = "zh-CN";

/// 进程级运行时语言；只在启动时初始化一次（`init_locale`），之后只读。
static CURRENT_LOCALE: OnceLock<&'static str> = OnceLock::new();

/// 当前运行时语言：未初始化（库调用方/单测）时默认 zh-CN。
pub fn current_locale() -> &'static str {
    CURRENT_LOCALE.get().copied().unwrap_or(DEFAULT_LOCALE)
}

/// 初始化运行时语言。只接受已支持的语言码（`zh-CN` / `en-US`），其他值忽略；
/// 重复调用不生效（首次成功者胜），保证启动后语言稳定。
///
/// 成功后同步设置 veil-core 层 `<img>` 无 alt 时的降级占位文本——这是 UI 层
/// 唯一的「反向注入」：core 是纯策略层，不持有语言状态，需要上层在启动时
/// 把和当前 UI 语言对应的占位字符串（如 `[Image]`）传进去。OnceLock 保证两边
/// 都只设一次，不会因重试而错乱。
pub fn init_locale(code: &'static str) {
    if matches!(code, "zh-CN" | "en-US") && CURRENT_LOCALE.set(code).is_ok() {
        veil_core::set_image_alt_fallback(t(Key::ImageAltFallback).to_string());
    }
}

/// 词条查找：命中返回词条，缺失返回 None（纯函数，便于单测缺失回退）。
pub fn lookup(entries: &'static [(Key, &'static str)], key: Key) -> Option<&'static str> {
    entries
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, text)| *text)
}

/// 缺失 key 的 debug 断言：测试构建跳过，保证「回退不 panic」可被单测覆盖。
fn missing(key: Key) -> &'static str {
    #[cfg(not(test))]
    debug_assert!(false, "i18n 缺失词条: {} ({})", key.id(), current_locale());
    key.id()
}

/// 当前语言优先；当前语言缺失词条或未配置时，按语言表顺序回退。
pub(crate) fn translate(locales: &[Locale], current: &str, key: Key) -> Option<&'static str> {
    if let Some(text) = locales
        .iter()
        .find(|locale| locale.code == current)
        .and_then(|locale| lookup(locale.entries, key))
    {
        return Some(text);
    }
    locales
        .iter()
        .filter(|locale| locale.code != current)
        .find_map(|locale| lookup(locale.entries, key))
}

/// 取当前语言词条；所有语言均缺失时回退显示 key id（不 panic）。
pub fn t(key: Key) -> &'static str {
    translate(LOCALES, current_locale(), key).unwrap_or_else(|| missing(key))
}

/// 按 `{}` 占位符顺序填充参数；参数不足时返回词条原文（占位符原样保留），
/// 绝不静默吞成空串，也绝不 panic。多余参数忽略。
/// 模板本身来自词条表，调用点只负责提供动态值。
pub fn tf(key: Key, args: &[&str]) -> String {
    let template = t(key);
    let needed = template.matches("{}").count();
    if args.len() < needed {
        return template.to_string();
    }
    let mut out = String::with_capacity(template.len() + 16);
    let mut rest = template;
    let mut i = 0usize;
    while let Some(pos) = rest.find("{}") {
        out.push_str(&rest[..pos]);
        if let Some(arg) = args.get(i) {
            out.push_str(arg);
        }
        i += 1;
        rest = &rest[pos + 2..];
    }
    out.push_str(rest);
    out
}

/// 错误信息单行裁剪：仅取首行，超过 `MAX_ERR_CHARS` 字符时截断并追加省略号。
///
/// 远程渲染/RPC 错误可能携带 URL、SVG 片段或反序列化细节，直接拼进状态栏会撑爆
/// 单行提示。这里按字符（非字节）裁剪，保证 UTF-8 边界安全；完整信息仍由调用点
/// 写 stderr 供排查。
pub fn clip_error(msg: &str) -> String {
    const MAX_ERR_CHARS: usize = 120;
    let first_line = msg.lines().next().unwrap_or("").trim();
    if first_line.chars().count() <= MAX_ERR_CHARS {
        return first_line.to_string();
    }
    let mut out: String = first_line.chars().take(MAX_ERR_CHARS).collect();
    out.push('…');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 穷举：每个 Key 都必须有 zh-CN 词条，且词条非空（含空串 key 的显式例外）。
    #[test]
    fn every_key_has_zh_cn_entry() {
        for &key in Key::ALL {
            let text = lookup(ZH_CN, key)
                .unwrap_or_else(|| panic!("缺少 zh-CN 词条: {:?} ({})", key, key.id()));
            if key != Key::Empty {
                assert!(!text.is_empty(), "词条不得为空: {:?}", key);
            }
        }
    }

    /// 词条表不得含未定义的 key / 重复 key：ALL 与 ZH_CN 一一对应。
    #[test]
    fn key_and_entry_tables_are_in_sync() {
        assert_eq!(ZH_CN.len(), Key::ALL.len(), "词条数与 key 数不一致");
        for (i, &key) in Key::ALL.iter().enumerate() {
            assert_eq!(ZH_CN[i].0, key, "词条顺序/内容与枚举不一致: {:?}", key);
        }
    }

    /// 稳定 id 是日志与后续翻译资产的契约：不得为空或重复。
    #[test]
    fn stable_ids_are_nonempty_and_unique() {
        for (i, &key) in Key::ALL.iter().enumerate() {
            assert!(!key.id().is_empty(), "稳定 id 不得为空: {:?}", key);
            assert!(
                !Key::ALL[..i].iter().any(|other| other.id() == key.id()),
                "稳定 id 重复: {}",
                key.id()
            );
        }
    }

    /// 当前语言优先；空翻译、缺失词条和未知语言均按表顺序回退。
    #[test]
    fn locale_fallback_prefers_current_then_table_order() {
        const ZH: &[(Key, &str)] = &[(Key::MenuFile, "文件")];
        const EN: &[(Key, &str)] = &[(Key::MenuFile, "File")];
        const EMPTY: &[(Key, &str)] = &[];
        const WITH_EN: &[Locale] = &[
            Locale {
                code: "zh-CN",
                entries: ZH,
            },
            Locale {
                code: "en-US",
                entries: EN,
            },
        ];
        const WITH_EMPTY_EN: &[Locale] = &[
            Locale {
                code: "zh-CN",
                entries: ZH,
            },
            Locale {
                code: "en-US",
                entries: EMPTY,
            },
        ];
        assert_eq!(translate(WITH_EN, "en-US", Key::MenuFile), Some("File"));
        assert_eq!(
            translate(WITH_EMPTY_EN, "en-US", Key::MenuFile),
            Some("文件")
        );
        assert_eq!(translate(WITH_EN, "fr-FR", Key::MenuFile), Some("文件"));
        assert_eq!(translate(WITH_EN, "en-US", Key::MenuEdit), None);
    }

    /// 缺失 key：回退显示 id、不 panic（测试构建跳过 debug 断言）。
    #[test]
    fn missing_key_falls_back_to_id_without_panic() {
        let empty: &'static [(Key, &'static str)] = &[];
        assert_eq!(lookup(empty, Key::MenuFile), None);
        assert_eq!(missing(Key::MenuFile), "menu.file");
        // t() 对每个合法 key 恒不 panic。
        for &key in Key::ALL {
            let _ = t(key);
        }
    }

    /// 抽查：菜单 / 错误弹窗 / 空态 / tooltip 的取词与旧字面量逐字一致。
    #[test]
    fn spot_check_matches_legacy_literals() {
        assert_eq!(t(Key::MenuFile), "文件");
        assert_eq!(t(Key::MenuFilePrint), "打印…");
        assert_eq!(t(Key::ShortcutPrint), "Ctrl+Alt+P");
        assert_eq!(t(Key::MenuCurrent), "当前");
        assert_eq!(t(Key::ModalOpenFailedTitle), "打开失败");
        assert_eq!(
            t(Key::ModalOpenFailedBody),
            "{}\n\n原因：{}\n\n下一步：可重试读取同一文件，或重新选择其他文件；当前文档内容未被改动。"
        );
        assert_eq!(t(Key::HistoryEmpty), "暂无版本历史");
        assert_eq!(t(Key::QuickOpenEmptyNoMatch), "无匹配文件");
        assert_eq!(
            t(Key::QuickOpenPlaceholder),
            "快速打开：输入文件名，回车打开"
        );
        assert_eq!(t(Key::StatusExternalChanged), "（外部修改）");
        assert_eq!(t(Key::MermaidEmptyHint), "空 Mermaid 块 — 点击插入模板");
        assert_eq!(
            t(Key::CtxMermaidPreview),
            "在 mermaid.live 打开（复制源码）"
        );
        assert_eq!(t(Key::CalloutNote), "Note");
    }

    /// en-US 覆盖项必须非空（`Empty` 本身即空串），且 `{}` 占位符数量与 zh-CN 一致
    /// （`tf` 才能同参填充）。
    #[test]
    fn en_us_entries_keep_placeholder_parity() {
        for &(key, text) in EN_US {
            let zh = lookup(ZH_CN, key).unwrap_or_else(|| panic!("en-US 词条无 zh 对应: {key:?}"));
            if key != Key::Empty {
                assert!(!text.is_empty(), "en-US 词条不得为空: {:?}", key);
            }
            assert_eq!(
                text.matches("{}").count(),
                zh.matches("{}").count(),
                "en-US 与 zh-CN 占位符数量不一致: {}",
                key.id()
            );
        }
    }

    /// 穷举：每个 Key 都有非空 en-US 词条，占位符数量一致，且无重复/多余词条。
    #[test]
    fn every_key_has_en_us_entry_with_placeholder_parity() {
        assert_eq!(EN_US.len(), Key::ALL.len(), "en-US 词条数与 key 数不一致");
        for &key in Key::ALL {
            let en = lookup(EN_US, key)
                .unwrap_or_else(|| panic!("缺少 en-US 词条: {:?} ({})", key, key.id()));
            let zh = lookup(ZH_CN, key).expect("zh-CN 全量词条");
            if key != Key::Empty {
                assert!(!en.is_empty(), "en-US 词条不得为空: {:?}", key);
            }
            assert_eq!(
                en.matches("{}").count(),
                zh.matches("{}").count(),
                "en-US 与 zh-CN 占位符数量不一致: {}",
                key.id()
            );
            // 占位符相对位置的结构特征：首尾是否为占位符必须与 zh 一致，避免参数语义错位。
            assert_eq!(
                en.starts_with("{}"),
                zh.starts_with("{}"),
                "首部占位符位置与 zh-CN 不一致: {}",
                key.id()
            );
            assert_eq!(
                en.ends_with("{}"),
                zh.ends_with("{}"),
                "尾部占位符位置与 zh-CN 不一致: {}",
                key.id()
            );
        }
        for (i, &(key, _)) in EN_US.iter().enumerate() {
            assert!(
                !EN_US[..i].iter().any(|(other, _)| *other == key),
                "en-US 词条重复: {:?}",
                key
            );
        }
    }

    /// 英文词条不得混入中文或全角标点（`Veil` / `Markdown` 等专名不受影响）。
    #[test]
    fn en_us_entries_use_halfwidth_punctuation_only() {
        for &(key, text) in EN_US {
            for ch in text.chars() {
                let code = ch as u32;
                let is_cjk = (0x3000..=0x303F).contains(&code)
                    || (0x4E00..=0x9FFF).contains(&code)
                    || (0xFF00..=0xFFEF).contains(&code);
                assert!(!is_cjk, "en-US 词条含中文/全角字符 {ch:?}: {}", key.id());
            }
        }
    }

    /// 代表性词条抽查：菜单 / notice / dialog / settings / history / search / outline。
    #[test]
    fn representative_en_us_entries_are_translated() {
        let en = |key| translate(LOCALES, "en-US", key);
        assert_eq!(en(Key::MenuFile), Some("File"));
        assert_eq!(en(Key::MenuViewTypewriter), Some("Typewriter Mode"));
        assert_eq!(en(Key::NoticeSaved), Some("Saved: {}"));
        assert_eq!(en(Key::ModalOpenFailedTitle), Some("Open Failed"));
        assert_eq!(en(Key::SettingsThemeMode), Some("Theme Mode"));
        assert_eq!(en(Key::HistoryTitle), Some("Version History"));
        assert_eq!(en(Key::SearchPlaceholder), Some("Find"));
        assert_eq!(en(Key::OutlineTitle), Some("Outline"));
    }

    #[test]
    fn typewriter_mode_entries_are_localized() {
        assert_eq!(t(Key::MenuViewTypewriter), "打字机模式");
        assert_eq!(t(Key::NoticeTypewriterMode), "打字机模式：{}");
        assert_eq!(
            translate(LOCALES, "en-US", Key::MenuViewTypewriter),
            Some("Typewriter Mode")
        );
        assert_eq!(
            translate(LOCALES, "en-US", Key::NoticeTypewriterMode),
            Some("Typewriter mode: {}")
        );
    }

    #[test]
    fn mermaid_live_wording_is_consistent_in_zh_and_en() {
        assert_eq!(
            translate(LOCALES, "en-US", Key::CtxMermaidPreview),
            Some("Open in mermaid.live (copies source)")
        );
        let en_error = translate(LOCALES, "en-US", Key::NoticeMermaidLiveOpenFailed)
            .expect("英文失败提示已翻译");
        assert!(en_error.contains("Mermaid source copied"));
        assert!(en_error.contains("manually open https://mermaid.live/ and paste the source"));
    }

    /// 运行时语言默认 zh-CN；英文覆盖只经纯函数 translate 验证，不改写全局语言
    /// （改写会让并发用例互相串扰）。
    #[test]
    fn default_runtime_locale_is_zh_cn_and_english_uses_pure_translate() {
        assert_eq!(current_locale(), "zh-CN");
        assert_eq!(t(Key::MenuFile), "文件");
        // en-US 已翻译条目：纯函数路径可见英文
        assert_eq!(
            translate(LOCALES, "en-US", Key::CtxMermaidPreview),
            Some("Open in mermaid.live (copies source)")
        );
        // en-US 全量覆盖后不再回退中文
        assert_eq!(translate(LOCALES, "en-US", Key::MenuFile), Some("File"));
        // 未知语言仍按表顺序回退 zh-CN
        assert_eq!(translate(LOCALES, "fr-FR", Key::MenuFile), Some("文件"));
    }

    /// 参数化模板：顺序填充、缺参不 panic、无占位符原样返回。
    #[test]
    fn format_fills_placeholders_in_order() {
        assert_eq!(
            tf(Key::StatusStats, &["12", "3", "7"]),
            "12 字 · 行 3，列 7"
        );
        assert_eq!(tf(Key::WindowTitle, &["a.md"]), "veil — a.md");
        assert_eq!(tf(Key::StatusSaved, &["09:30"]), " · 已保存 09:30");
        // 缺参：返回词条原文（占位符保留），不静默吞成空串
        assert_eq!(tf(Key::StatusSaved, &[]), " · 已保存 {}");
        assert_eq!(tf(Key::MenuFile, &["多余"]), "文件");
    }

    /// 错误类提示统一「原因 + 下一步」：导出失败必须给出可执行出口。
    #[test]
    fn export_failed_notice_has_actionable_next_step() {
        let notice = tf(Key::NoticeExportFailed, &["磁盘已满"]);
        assert!(notice.contains("磁盘已满"), "须保留原因: {notice}");
        assert!(notice.contains("重试"), "须给重试出口: {notice}");
        assert!(
            notice.contains("目标目录"),
            "须提示检查目标目录是否可写: {notice}"
        );
    }

    /// 打印 / PDF 失败提示：保留原因 + 可执行下一步，且与成功态文案可区分。
    #[test]
    fn print_failures_have_actionable_next_step() {
        let unsupported_print = t(Key::PrintUnsupportedPrint);
        assert!(
            unsupported_print.contains("不支持打印"),
            "须保留原因: {unsupported_print}"
        );
        assert!(
            unsupported_print.contains("导出 PDF") && unsupported_print.contains("打印"),
            "须给出改用导出 PDF 的出口: {unsupported_print}"
        );

        let unsupported_pdf = t(Key::PrintUnsupportedPdf);
        assert!(
            unsupported_pdf.contains("不支持导出 PDF"),
            "须保留原因: {unsupported_pdf}"
        );
        assert!(
            unsupported_pdf.contains("导出 HTML"),
            "须给出改用导出 HTML 的出口: {unsupported_pdf}"
        );

        let print_failed = tf(Key::NoticePrintFailed, &["设备离线"]);
        assert!(
            print_failed.contains("设备离线"),
            "须保留原因: {print_failed}"
        );
        assert!(
            print_failed.contains("打印机") && print_failed.contains("重试"),
            "须提示检查打印机并重试: {print_failed}"
        );

        let pdf_failed = tf(Key::NoticeExportPdfFailed, &["拒绝访问"]);
        assert!(pdf_failed.contains("拒绝访问"), "须保留原因: {pdf_failed}");
        assert!(
            pdf_failed.contains("目标目录") && pdf_failed.contains("重试"),
            "须提示检查目标目录后重试: {pdf_failed}"
        );

        let no_context = t(Key::PrintNoPrinterContext);
        assert!(
            no_context.contains("无法获取打印机上下文"),
            "须保留原因: {no_context}"
        );
        assert!(
            no_context.contains("检查打印机连接") && no_context.contains("重试"),
            "须提示检查打印机并重试: {no_context}"
        );
        assert!(
            no_context.contains("导出 PDF"),
            "须给出改用导出 PDF 的出口: {no_context}"
        );

        // 成功态是「已发送 / 已导出」，失败态不得与其中任一条混同。
        for success in [
            t(Key::PrintSentPagesUnified),
            t(Key::PrintSentPagesScreen),
            t(Key::PrintExportedPdf),
        ] {
            assert!(
                success.starts_with("已"),
                "成功态文案必须以「已」开头: {success}"
            );
            assert!(!print_failed.contains(success), "失败文案混入成功态");
            assert!(!pdf_failed.contains(success), "失败文案混入成功态");
            assert!(!no_context.contains(success), "失败文案混入成功态");
        }
        assert!(
            print_failed.contains("失败")
                && pdf_failed.contains("失败")
                && no_context.contains("失败")
        );
    }

    /// 未保存关闭对话框：正文逐项说明三个按钮各自的后果，缺一不可。
    #[test]
    fn unsaved_body_explains_each_button_consequence() {
        let body = t(Key::ModalUnsavedBody);
        assert!(
            body.contains("「保存」") && body.contains("原文件"),
            "保存=写回原文件: {body}"
        );
        assert!(
            body.contains("「不保存」") && body.contains("丢弃"),
            "不保存=丢弃本次修改: {body}"
        );
        assert!(
            body.contains("「取消」") && body.contains("继续编辑"),
            "取消=返回文档继续编辑: {body}"
        );
    }

    /// 崩溃恢复提示不硬编码文件名：对象、时间、保存去向都由调用点以参数注入。
    #[test]
    fn recovered_notice_renders_object_time_and_save_hint() {
        assert_eq!(
            t(Key::NoticeRecovered).matches("{}").count(),
            3,
            "恢复对象、时间与保存去向必须都是占位符参数"
        );
        let save_hint = tf(Key::RecoveredSaveToDir, &["资料归档"]);
        let notice = tf(Key::NoticeRecovered, &["a.md", "14:32", &save_hint]);
        assert!(notice.contains("崩溃恢复"), "须说明来源: {notice}");
        assert!(notice.contains("「a.md」"), "须含恢复对象: {notice}");
        assert!(notice.contains("14:32"), "须含恢复时间: {notice}");
        assert!(notice.contains("尚未保存"), "须说明当前未保存: {notice}");
        assert!(notice.contains("Ctrl+S"), "须给出保存方式: {notice}");
        assert!(
            notice.contains("原文件所在目录「资料归档」"),
            "有原路径时须说明保存回原位置: {notice}"
        );
        // 无原路径：保存去向应说明可选择新位置，而不是照抄文件名。
        let choose = t(Key::RecoveredSaveChooseLocation);
        let notice = tf(Key::NoticeRecovered, &["未命名草稿", "14:32", choose]);
        assert!(
            notice.contains("选择新的保存位置"),
            "无路径时须说明可选择保存位置: {notice}"
        );
        // 有路径但取不到父目录名（如盘符根目录）：说明写回原文件，不编造位置。
        let file = t(Key::RecoveredSaveToFile);
        let notice = tf(Key::NoticeRecovered, &["a.md", "14:32", file]);
        assert!(
            notice.contains("写回原文件") && !notice.contains("目录"),
            "取不到目录名时只说写回原文件: {notice}"
        );
    }

    /// 快照读写删、清空历史与文件监听失败：保留原因，并给出可执行的下一步。
    #[test]
    fn storage_and_watch_failures_offer_actionable_next_step() {
        let write = tf(Key::NoticeSnapshotFailed, &["磁盘已满"]);
        assert!(write.contains("磁盘已满"), "须保留原因: {write}");
        assert!(
            write.contains("磁盘空间") && write.contains("权限") && write.contains("重试"),
            "写入失败须给可执行出口: {write}"
        );
        let read = tf(Key::NoticeSnapshotReadFailed, &["快照已损坏"]);
        assert!(read.contains("快照已损坏"), "须保留原因: {read}");
        assert!(
            read.contains("重试") && read.contains("关闭版本历史"),
            "读取失败须说明如何重试: {read}"
        );
        for (key, reason) in [
            (Key::NoticeDeleteSnapshotFailed, "拒绝访问"),
            (Key::NoticeClearHistoryFailed, "拒绝访问"),
        ] {
            let text = tf(key, &[reason]);
            assert!(text.contains(reason), "须保留原因: {text}");
            assert!(
                text.contains("磁盘空间") && text.contains("重试"),
                "删除类失败须给可执行出口: {text}"
            );
        }
        let watch = tf(Key::NoticeWatchUnavailable, &["没有权限"]);
        assert!(watch.contains("没有权限"), "须保留原因: {watch}");
        assert!(
            watch.contains("重新打开该文件"),
            "监听失败须说明如何再次尝试: {watch}"
        );
        let recovery = tf(Key::NoticeRecoveryWriteFailed, &["磁盘已满"]);
        assert!(recovery.contains("磁盘已满"), "须保留原因: {recovery}");
        assert!(
            recovery.contains("重试"),
            "恢复写入失败须给可执行出口: {recovery}"
        );
    }

    /// 图片类失败提示：保留原因之外，必须给出用户真能执行的下一步。
    #[test]
    fn image_failures_offer_actionable_next_step() {
        let save = tf(Key::NoticeImageSaveFailed, &["磁盘已满"]);
        assert!(save.contains("磁盘已满"), "须保留原因: {save}");
        assert!(save.contains("下一步"), "须给下一步: {save}");
        assert!(
            save.contains("目标目录是否可写") && save.contains("另存"),
            "保存失败须说明检查目标目录或另存: {save}"
        );

        let read = tf(Key::NoticeImageReadFailed, &["文件不存在"]);
        assert!(read.contains("文件不存在"), "须保留原因: {read}");
        assert!(read.contains("下一步"), "须给下一步: {read}");
        assert!(
            read.contains("读取权限") && read.contains("重新加载图片"),
            "读取失败须说明检查权限并重新加载: {read}"
        );

        let unsupported = t(Key::NoticeUnsupportedImage);
        assert!(
            unsupported.contains("不是支持的图片格式"),
            "须保留原因: {unsupported}"
        );
        assert!(unsupported.contains("下一步"), "须给下一步: {unsupported}");
        assert!(
            unsupported.contains("PNG")
                && unsupported.contains("JPEG")
                && unsupported.contains("WebP"),
            "须说明可改用的格式: {unsupported}"
        );

        let missing = tf(Key::NoticeImageMissing, &["img/a.png"]);
        assert!(missing.contains("img/a.png"), "须保留原因: {missing}");
        assert!(missing.contains("下一步"), "须给下一步: {missing}");
        assert!(
            missing.contains("重新加载图片") && missing.contains("复制图片路径"),
            "须指向真实存在的右键项: {missing}"
        );

        let remote = t(Key::NoticeRemoteImageFailed);
        assert!(remote.contains("远程图片加载失败"), "须保留原因: {remote}");
        assert!(remote.contains("下一步"), "须给下一步: {remote}");
        assert!(
            remote.contains("链接") && remote.contains("重新加载图片"),
            "须说明检查链接或右键重新加载: {remote}"
        );
    }

    /// 错误裁剪：只取首行；超长按字符截断并加省略号；UTF-8 安全。
    #[test]
    fn clip_error_keeps_first_line_and_caps_length() {
        // 多行错误只留首行（去掉尾部空白）
        assert_eq!(
            clip_error("HTTP: connection reset by peer\n  at line 2\n  at line 3"),
            "HTTP: connection reset by peer"
        );
        // 短错误原样保留
        assert_eq!(clip_error("timeout"), "timeout");
        // 超长错误截到 120 字符 + 省略号，且不破坏中文字符边界
        let long = "错".repeat(200);
        let clipped = clip_error(&long);
        assert_eq!(clipped.chars().count(), 121, "120 字符 + 省略号");
        assert!(clipped.ends_with('…'));
        // 恰好 120 字符不加省略号
        let exact = "a".repeat(120);
        assert_eq!(clip_error(&exact), exact);
    }

    /// 参数不足：整体回退为词条原文，不半填、不空串、不 panic。
    #[test]
    fn insufficient_args_return_template_verbatim() {
        // StatusStats 有 3 个占位符，只给 1 个 → 整体回退原文
        assert_eq!(tf(Key::StatusStats, &["1"]), t(Key::StatusStats));
        // 0 参数同理
        assert_eq!(tf(Key::StatusSaved, &[]), t(Key::StatusSaved));
        assert!(
            tf(Key::StatusSaved, &[]).contains("{}"),
            "缺失占位符须原样可见，不能蒸发"
        );
        // 参数恰好/多余时行为不变
        assert_eq!(tf(Key::StatusSaved, &["09:30"]), " · 已保存 09:30");
        assert_eq!(tf(Key::MenuFile, &["多余"]), "文件");
    }

    /// 链接 / 脚注 / 锚点提示：现状之外必须给出用户真能执行的下一步。
    #[test]
    fn link_and_reference_notices_offer_next_step() {
        let unsupported = tf(Key::NoticeLinkUnsupported, &["file:///tmp/a.md"]);
        assert!(
            unsupported.contains("不支持的链接地址") && unsupported.contains("file:///tmp/a.md"),
            "须保留现状与地址: {unsupported}"
        );
        assert!(unsupported.contains("下一步"), "须给下一步: {unsupported}");
        assert!(
            unsupported.contains("http/https") && unsupported.contains("复制到浏览器打开"),
            "须说明改用 http/https 或复制到浏览器: {unsupported}"
        );

        let failed = tf(Key::NoticeLinkFailed, &["未找到可用程序"]);
        assert!(failed.contains("未找到可用程序"), "须保留原因: {failed}");
        assert!(failed.contains("下一步"), "须给下一步: {failed}");
        assert!(
            failed.contains("默认浏览器") && failed.contains("复制链接手动打开"),
            "须说明检查默认浏览器或复制链接: {failed}"
        );

        for (key, current, hint) in [
            (Key::NoticeFootnoteDefMissing, "未找到脚注定义", "引用一致"),
            (Key::NoticeFootnoteRefMissing, "未找到脚注引用", "定义一致"),
            (Key::NoticeAnchorMissing, "未找到锚点", "标题一致"),
        ] {
            let text = t(key);
            assert!(text.contains(current), "须保留现状: {text}");
            assert!(text.contains("下一步"), "须给下一步: {text}");
            assert!(
                text.contains("检查") && text.contains(hint),
                "须说明核对方式: {text}"
            );
        }
    }

    /// 外部文件异常：说明文件现状、编辑器内容仍在，并给出另存为出口。
    #[test]
    fn external_file_notices_state_content_survives() {
        let deleted = t(Key::NoticeExternalDeleted);
        assert!(deleted.contains("已被外部删除"), "须说明现状: {deleted}");
        assert!(
            deleted.contains("内容仍在"),
            "须说明编辑器内容仍在: {deleted}"
        );
        assert!(deleted.contains("另存为"), "须给出另存为出口: {deleted}");
        assert!(
            deleted.contains("新位置"),
            "须说明可保存到新位置: {deleted}"
        );

        let unreadable = t(Key::NoticeExternalUnreadable);
        assert!(unreadable.contains("暂不可读"), "须说明现状: {unreadable}");
        assert!(
            unreadable.contains("内容仍在"),
            "须说明编辑器内容仍在: {unreadable}"
        );
        assert!(
            unreadable.contains("继续编辑") && unreadable.contains("另存为"),
            "须给出继续编辑或另存为出口: {unreadable}"
        );
    }

    /// 失败文案穷举：A 类（可恢复失败）与 D 类（致命启动错误）都必须保留现状，
    /// 并给出用户可执行的下一步；B 类（纯引导）与 C 类（成功/状态）不得混入。
    ///
    /// 清单显式列出，避免按前缀自动分类把内部诊断片段（如 `ErrIoWriteFile`，
    /// 由上层 Notice 附带下一步）误判为面向用户的失败文案。
    #[test]
    fn all_failure_notices_offer_next_step() {
        // A 类可恢复失败 + D 类致命启动错误。
        let failures: &[(Key, &str)] = &[
            (Key::NoticeWatchUnavailable, "文件监听不可用"),
            (Key::NoticeConflictNameExhausted, "冲突副本名已耗尽"),
            (Key::NoticeExternalBackupFailed, "外部版本备份失败"),
            (Key::NoticeSaveFailed, "保存失败"),
            (Key::ModalSaveFailedBody, "当前修改仍保留在编辑器中"),
            (Key::ModalExternalBackupFailBody, "外部版本备份失败"),
            (Key::NoticeRecoveryWriteFailed, "崩溃恢复写入失败"),
            (Key::NoticeExternalDeleted, "已被外部删除"),
            (Key::NoticeExternalUnreadable, "暂不可读"),
            (Key::NoticeExportFailed, "导出失败"),
            (Key::NoticeErrorWhileModalOpen, "请先关闭当前弹窗"),
            (Key::ModalExportFailedBody, "可重试导出"),
            (Key::ModalPrintFailedBody, "重试重新打开打印对话框"),
            (Key::ModalExportPdfFailedBody, "中文字体"),
            (Key::NoticeHistoryMigrationFailed, "版本历史迁移失败"),
            (Key::NoticeSnapshotFailed, "版本历史写入失败"),
            (Key::NoticeAssetsMigrationIncomplete, "未能迁移"),
            (Key::NoticeSaveAsFailed, "另存为失败"),
            (Key::ModalSaveAsFailedBody, "当前修改仍保留在编辑器中"),
            (Key::ModalOpenFailedBody, "当前文档内容未被改动"),
            (Key::NoticeSaveIncomplete, "保存未完成"),
            (Key::NoticeOpenFailed, "打开失败"),
            (Key::NoticeSnapshotReadFailed, "读取快照失败"),
            (Key::NoticeDeleteSnapshotFailed, "删除快照失败"),
            (Key::NoticeClearHistoryFailed, "清空历史失败"),
            (Key::NoticeConfigInvalid, "配置文件无效"),
            (Key::NoticeConfigNotSaved, "配置未保存"),
            (Key::ErrEventLoopCreate, "创建事件循环失败"),
            (Key::ErrEventLoopRun, "事件循环错误"),
            (Key::FatalWindowCreate, "无法创建窗口"),
            (Key::CliUnknownOption, "未知参数"),
            (Key::CliInvalidPath, "文档路径无效"),
            (Key::CliCurrentDir, "无法确定当前目录"),
            (Key::CliPathOutOfBounds, "文档路径越界"),
            (Key::NoticeImageSaveFailed, "图片保存失败"),
            (Key::NoticeMermaidSnapshotSaveFailed, "Mermaid 快照保存失败"),
            (Key::NoticeMermaidSnapshotStale, "快照未插入"),
            (Key::NoticeImageReadFailed, "图片读取失败"),
            (Key::NoticeUnsupportedImage, "不是支持的图片格式"),
            (Key::NoticeFootnoteDefMissing, "未找到脚注定义"),
            (Key::NoticeFootnoteRefMissing, "未找到脚注引用"),
            (Key::NoticeAnchorMissing, "未找到锚点"),
            (Key::NoticeLinkUnsupported, "无法打开链接"),
            (Key::NoticeLinkFailed, "无法打开链接"),
            (Key::NoticeMermaidLiveOpenFailed, "无法打开 mermaid.live"),
            (Key::NoticeImageMissing, "图片文件缺失"),
            (Key::NoticeRemoteImageFailed, "远程图片加载失败"),
            (Key::NoticeMermaidRenderFailed, "图表渲染失败"),
            (Key::NoticePrintFailed, "打印失败"),
            (Key::NoticeExportPdfFailed, "导出 PDF 失败"),
            (Key::NoticeSettingsSaveFailed, "设置保存失败"),
        ];
        for &(key, current) in failures {
            let text = t(key);
            assert!(
                text.contains(current),
                "须保留现状「{current}」({key:?}): {text}"
            );
            assert!(
                text.contains("下一步") || text.contains("重启应用"),
                "失败文案须给出可执行下一步 ({key:?}): {text}"
            );
        }

        // D 类：致命启动错误除重启外，还要说明仍失败时的排查方向。
        for key in [
            Key::ErrEventLoopCreate,
            Key::ErrEventLoopRun,
            Key::FatalWindowCreate,
        ] {
            let text = t(key);
            assert!(
                text.contains("重启应用"),
                "须建议重启应用 ({key:?}): {text}"
            );
            assert!(
                text.contains("检查图形环境") && text.contains("重新安装"),
                "须说明仍失败时的排查方向 ({key:?}): {text}"
            );
        }

        // B 类：纯引导（需先保存、光标不在代码块、全屏/缩放提示等）。
        // C 类：成功/状态（已保存、已复制、主题、字数等）。
        let guidance_or_status = [
            Key::NoticeExternalChanged,
            Key::NoticeOutputEmptyDocument,
            Key::ModalExternalChangedBody,
            Key::ModalUnsavedTitle,
            Key::ModalUnsavedBody,
            Key::NoticeSelectVersion,
            Key::NoticeSelectVersionToDelete,
            Key::NoticeRecovered,
            Key::NoticeFullscreenOn,
            Key::NoticeImagePasteNeedsFile,
            Key::NoticeMermaidSnapshotNeedsFile,
            Key::NoticeInsertImageNeedsFile,
            Key::NoticeCodeBlockRequired,
            Key::NoticeMermaidSourceTooLarge,
            Key::DropImageNeedsDir,
            Key::ErrExportDraftNoPath,
            Key::NoticeSaved,
            Key::NoticeFileRestored,
            Key::NoticeExternalReloaded,
            Key::NoticeExternalKept,
            Key::NoticeExternalDismissed,
            Key::NoticeExportCancelled,
            Key::NoticeExportedHtml,
            Key::NoticeSaveAsCancelled,
            Key::NoticeSavedAs,
            Key::NoticeCancelled,
            Key::NoticeCancelledWhat,
            Key::NoticeCancelDirty,
            Key::NoticeOpened,
            Key::NoticeNewDraft,
            Key::NoticeRestoredVersion,
            Key::NoticeDeletedSnapshot,
            Key::NoticeNoHistory,
            Key::NoticeHistoryCleared,
            Key::NoticeConfigIgnored,
            Key::NoticeTheme,
            Key::CliUsage,
            Key::NoticeFullscreenOff,
            Key::NoticeZoom,
            Key::NoticeCodeCopied,
            Key::NoticeFocusMode,
            Key::NoticeMermaidImageInserted,
            Key::NoticeRemoteImagesBlocked,
            Key::NoticeRemoteImagesAllowed,
            Key::NoticeSettingsSaved,
        ];
        for key in guidance_or_status {
            let text = t(key);
            assert!(
                !text.contains("下一步"),
                "B/C 类不应混入下一步 ({key:?}): {text}"
            );
        }
    }

    /// 双语布局预算门禁：英文词条不得宽于弹窗能提供的单行宽度。
    ///
    /// 预算来源（与 `tokens::surface`、`view/settings.rs::layout` 同源）：
    /// - 弹窗最大宽 `DIALOG_MAX_WIDTH = 760`，左右内边距 `2 × DIALOG_PADDING(20)`
    ///   → 内宽 720px；
    /// - 标签列硬顶 320px（内宽 50%），控件列 380px + 列间距 10px，合计 710 ≤ 720。
    ///
    /// 字宽估算：13px UI 字号（`typography::UI_SIZE`）下，Segoe UI 混合大小写英文的
    /// 平均前进宽度按 0.62 em 计（≈ 8.06px/字符）。系数依据：`view/settings.rs` 实测
    /// 最长英文标签「Include Table of Contents in PDF Export」（39 字符）约占 312px，
    /// 折合 8.0px/字符 ≈ 0.615em；向上取 0.62em 作保守上界，高分屏回退到更宽字体时
    /// 仍不越界。
    #[test]
    fn longest_english_strings_fit_dialog_budget() {
        use crate::tokens::surface;
        use crate::tokens::typography;

        // zh-CN / en-US 的 key 集合一致性由既有穷举用例保证：直接复用，不重复造断言。
        every_key_has_en_us_entry_with_placeholder_parity();

        const AVG_CHAR_EM: f32 = 0.62;
        const LABEL_COL_BUDGET_PX: f32 = 320.0;
        let avg_char_px = typography::UI_SIZE * AVG_CHAR_EM;
        let label_budget: usize = (LABEL_COL_BUDGET_PX / avg_char_px).floor() as usize;
        // 320 / (13 × 0.62) = 39.7 → 39 字符。预算基准变化时必须同步更新
        // docs/design/terminology.md 的「双语布局预算」一节。
        assert_eq!(label_budget, 39, "标签列字符预算基准变化，需同步文档");

        // 设置弹窗标签列的全部字段（与 view/settings.rs::SettingsForm::new 的 label 一一对应）。
        const DIALOG_LABELS: &[Key] = &[
            Key::SettingsThemeMode,
            Key::SettingsUiLanguage,
            Key::SettingsDocFontSize,
            Key::SettingsDocLineHeight,
            Key::SettingsDocFontFamily,
            Key::SettingsDocMargin,
            Key::SettingsDocMarginPx,
            Key::SettingsAllowRemoteImages,
            Key::SettingsSourcePlainLines,
            Key::SettingsFocusDim,
            Key::SettingsWindowGeom,
            Key::SettingsExportPageNumbers,
            Key::SettingsExportToc,
            Key::SettingsExportMarginMm,
            Key::SettingsTabWidth,
        ];
        let mut widest = (0usize, Key::Empty);
        for &key in DIALOG_LABELS {
            let en = lookup(EN_US, key).expect("en-US 全量词条");
            let n = en.chars().count();
            assert!(
                n <= label_budget,
                "英文标签超出弹窗标签列预算（{} 字符 > {}）：{} = {:?}",
                n,
                label_budget,
                key.id(),
                en
            );
            if n > widest.0 {
                widest = (n, key);
            }
        }
        let widest_px = widest.0 as f32 * avg_char_px;
        assert!(
            widest_px <= LABEL_COL_BUDGET_PX,
            "最长英文标签 {} 需 {:.1}px，超出标签列 {}px",
            widest.1.id(),
            widest_px,
            LABEL_COL_BUDGET_PX
        );

        // 单行控件文案（菜单 / 右键菜单 / 按钮 / 历史动作 / 查找 / 大纲 / 开关 / 设置）
        // 允许占满弹窗内宽（720px），同样不得折行；提示与错误正文由绘制层换行，不在本预算内。
        let inner_budget: usize = ((surface::DIALOG_MAX_WIDTH - 2.0 * surface::DIALOG_PADDING)
            / avg_char_px)
            .floor() as usize;
        assert_eq!(inner_budget, 89, "内宽字符预算基准变化，需同步文档");
        const SINGLE_LINE_PREFIXES: &[&str] = &[
            "common.",
            "menu.",
            "button.",
            "ctx.",
            "history.action.",
            "search.",
            "outline.",
            "toggle.",
            "settings.",
            "disabled.",
        ];
        for &(key, en) in EN_US {
            if !SINGLE_LINE_PREFIXES
                .iter()
                .any(|prefix| key.id().starts_with(prefix))
            {
                continue;
            }
            let n = en.chars().count();
            assert!(
                n <= inner_budget,
                "英文单行控件文案超出弹窗内宽预算（{} 字符 > {}）：{} = {:?}",
                n,
                inner_budget,
                key.id(),
                en
            );
        }
    }
}
