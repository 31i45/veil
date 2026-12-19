//! Linux 打印与 PDF 导出（LW-09）。
//!
//! - PDF：与 Windows 共用 `pdf_layout`（分页/书签同源）与 `pdf`（Type0/CIDFontType2 +
//!   ToUnicode），字体由 [`find_cjk_font`] 在 Linux 字体目录中发现（V-4）。
//!   本波 `media` 传 `None`：图片/公式解码仍走 `pdf_media`（Windows WIC），Linux 版另立包。
//! - 打印：把同一份矢量 PDF 写到临时文件后经 CUPS 命令 `lp` 提交。不绑定 libcups
//!   （零新增依赖），无 `lp` 时给出可操作错误，不产生半成品文件。

use std::path::{Path, PathBuf};

use veil_ui::i18n::{t, tf, Key};
use veil_ui::{path_label, Print, PrintSession};

use super::pdf::{find_cjk_font, render_pages, FontMetrics};
use super::pdf_layout::{layout_document, LayoutOpts, PageGeom};

use crate::error::PrintError;

/// Linux 打印端口：CUPS 命令行提交（`lp`）。
pub struct CupsPrint;

/// 一份已渲染的 PDF 及其版面统计（提示文案用）。
pub(super) struct BuiltPdf {
    pub(super) bytes: Vec<u8>,
    pub(super) pages: usize,
    pub(super) outline: usize,
    pub(super) images: usize,
}

impl Print for CupsPrint {
    fn print(&mut self, session: &mut PrintSession) {
        // 先补齐 light Mermaid（与导出同一预算），再一次性排版出 PDF。
        session.prepare_mermaid();
        let built = match build_pdf(session) {
            Ok(v) => v,
            Err(e) => {
                session.print_error(&e.to_string());
                return;
            }
        };
        let tmp = std::env::temp_dir().join(format!("veil-print-{}.pdf", std::process::id()));
        if let Err(source) = std::fs::write(&tmp, &built.bytes) {
            session.print_error(&PrintError::WriteTemp { source }.to_string());
            return;
        }
        let submitted = submit_to_cups(&tmp);
        let _ = std::fs::remove_file(&tmp);
        match submitted {
            Ok(()) => session.notice(&tf(Key::PrintSentPagesUnified, &[&built.pages.to_string()])),
            Err(reason) => session.print_error(&reason.to_string()),
        }
    }

    fn export_pdf(&mut self, session: &mut PrintSession) {
        // 与 Windows 同一交互：先确认输出位置（取消即中止，不写盘），再补齐 Mermaid。
        let suggested = session.export_suggestion();
        let Some(target) = session.choose_export_path(&suggested, "pdf") else {
            session.notice(t(Key::PrintExportCancelled));
            return;
        };
        let target = crate::export::unique_file_path(&target);
        session.prepare_mermaid();
        let built = match build_pdf(session) {
            Ok(v) => v,
            Err(e) => {
                session.export_pdf_error(&e.to_string());
                return;
            }
        };
        if let Err(e) = write_atomic(&target, &built.bytes) {
            session.export_pdf_error(&e.to_string());
            return;
        }
        session.notice(&tf(
            Key::PrintExportedPdf,
            &[
                &path_label(Some(&target)),
                &built.bytes.len().to_string(),
                &built.pages.to_string(),
                &built.outline.to_string(),
                &built.images.to_string(),
            ],
        ));
    }
}

/// 渲染原生矢量 PDF（可搜索/可复制/CJK 子集），与 Windows `try_native_pdf` 同一管线。
pub(super) fn build_pdf(session: &mut PrintSession) -> Result<BuiltPdf, PrintError> {
    let font_path = find_cjk_font().ok_or(PrintError::NoCjkFont)?;
    let font_path = Path::new(font_path);

    let markdown = session.markdown_text();
    if markdown.trim().is_empty() {
        return Err(PrintError::DocEmpty);
    }

    let metrics = FontMetrics::load(font_path, markdown.chars())?;
    let cfg = session.export_options();
    let geom = PageGeom::a4(session.export_margin_mm());
    let opts = LayoutOpts {
        toc: cfg.toc,
        page_numbers: cfg.page_numbers,
    };
    let mermaids = session.mermaid_images();
    // media = None：Linux 首版不内嵌本地图片与公式（pdf_media 为 WIC 实现）。
    let layout = layout_document(session.session(), &metrics, geom, opts, None, &mermaids);

    if layout.pages.is_empty() {
        return Err(PrintError::NoExportPages);
    }
    let bytes = render_pages(
        &layout.pages,
        &layout.images,
        &layout.outline,
        &layout.links,
        font_path,
    )?;
    if bytes.len() > 40 * 1024 * 1024 {
        return Err(PrintError::TooLarge {
            megabytes: bytes.len() / 1_000_000,
        });
    }
    Ok(BuiltPdf {
        bytes,
        pages: layout.pages.len(),
        outline: layout.outline.len(),
        images: layout.images.len(),
    })
}

/// 写盘：临时文件与目标同目录，成功后 `rename` 原子替换（失败不破坏既有目标）。
fn write_atomic(target: &Path, bytes: &[u8]) -> Result<(), PrintError> {
    let tmp = temp_pdf_path(target);
    if let Err(source) = std::fs::write(&tmp, bytes) {
        let _ = std::fs::remove_file(&tmp);
        return Err(PrintError::WriteTemp { source });
    }
    if let Err(e) = std::fs::rename(&tmp, target) {
        let _ = std::fs::remove_file(&tmp);
        return Err(PrintError::ReplaceTarget {
            detail: e.to_string(),
        });
    }
    Ok(())
}

/// 同目录临时文件名（保留 `.pdf` 后缀：`lp` 按扩展名判类型）。
fn temp_pdf_path(target: &Path) -> PathBuf {
    let name = target
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "veil.pdf".to_string());
    target.with_file_name(format!(".{name}.{}.tmp.pdf", std::process::id()))
}

/// 经 `lp` 提交到默认 CUPS 队列；失败给出可操作原因（不静默、不用字符串兜底）。
fn submit_to_cups(pdf: &Path) -> Result<(), PrintError> {
    match std::process::Command::new("lp").arg(pdf).output() {
        Ok(out) if out.status.success() => Ok(()),
        Ok(out) => Err(PrintError::CupsRejected {
            exit_code: out.status.code().unwrap_or(-1),
        }),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err(PrintError::CupsUnavailable),
        Err(source) => Err(PrintError::CupsSpawn { source }),
    }
}

#[cfg(test)]
mod tests {
    use super::{temp_pdf_path, write_atomic};
    use crate::error::PrintError;
    use std::path::PathBuf;

    /// CUPS 失败必须是具名变体且文案可操作（D3.1 类型化错误；不返回 `String`）。
    #[test]
    fn cups_failures_are_typed_and_readable() {
        let missing = PrintError::CupsUnavailable.to_string();
        assert!(missing.contains("lp"), "文案需指出缺少 lp：{missing}");
        let rejected = PrintError::CupsRejected { exit_code: 7 }.to_string();
        assert!(rejected.contains('7'), "文案需带 lp 退出码：{rejected}");
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "veil_print_linux_{tag}_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn temp_pdf_path_stays_next_to_target_with_pdf_suffix() {
        let target = PathBuf::from("dir/doc.pdf");
        let tmp = temp_pdf_path(&target);
        assert_eq!(tmp.parent(), target.parent());
        let name = tmp.file_name().unwrap().to_string_lossy();
        assert!(name.starts_with(".doc."), "实际: {name}");
        assert!(name.ends_with(".tmp.pdf"), "实际: {name}");
    }

    #[test]
    fn write_atomic_replaces_target_and_leaves_no_temp() {
        let dir = temp_dir("atomic");
        let target = dir.join("a.pdf");
        std::fs::write(&target, b"old").unwrap();
        write_atomic(&target, b"new-bytes").unwrap();
        assert_eq!(std::fs::read(&target).unwrap(), b"new-bytes");
        let leftovers: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp.pdf"))
            .collect();
        assert!(leftovers.is_empty(), "临时文件必须清理：{leftovers:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
