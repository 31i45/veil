//! 非 Windows 位图解码（LW-06）：`image` crate，纯 Rust，不依赖系统编解码器。
//!
//! 契约与 WIC 实现一致：输出 RGBA8、自顶向下、100 M 像素上限；失败一律映射到
//! 既有 [`ImageError`] 变体，调用方（`FsImages`）据此降级为 alt 文案，PNG 不走这里。

use std::io::Cursor;
use std::path::Path;

use veil_ui::ImageData;

use crate::error::ImageError;

/// 与 WIC 实现同一像素上限（防解压炸弹把进程撑爆）。
const MAX_PIXELS: u64 = 100_000_000;

/// 解码 JPEG / WebP / BMP / GIF / TIFF 等非 PNG 位图。
pub fn decode_image(path: &Path) -> Result<ImageData, ImageError> {
    let bytes = std::fs::read(path).map_err(|_| ImageError::Unsupported)?;

    // 先只解析文件头拿尺寸：超限在分配像素缓冲之前就拒绝，避免解码期 OOM。
    let reader = image::ImageReader::new(Cursor::new(&bytes))
        .with_guessed_format()
        .map_err(|_| ImageError::Unsupported)?;
    let (width, height) = reader
        .into_dimensions()
        .map_err(|_| ImageError::Unsupported)?;
    validate_size(width, height)?;

    let decoded = image::load_from_memory(&bytes).map_err(|_| ImageError::Unsupported)?;
    let rgba = decoded.to_rgba8();
    let (w, h) = rgba.dimensions();
    validate_size(w, h)?;
    Ok(ImageData {
        pixels: rgba.into_raw(),
        width: w,
        height: h,
    })
}

/// 尺寸校验：零尺寸与超限给出与 WIC 实现相同的错误分类。
fn validate_size(width: u32, height: u32) -> Result<(), ImageError> {
    if width == 0 || height == 0 {
        return Err(ImageError::SizeInvalid { width, height });
    }
    if width as u64 * height as u64 > MAX_PIXELS {
        return Err(ImageError::TooLarge { width, height });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::decode_image;
    use crate::error::ImageError;
    use std::path::PathBuf;

    fn fixture(name: &str) -> PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/fixtures")
            .join(name)
    }

    #[test]
    fn decodes_jpeg_fixture_to_rgba8() {
        let img = decode_image(&fixture("red.jpg")).expect("JPEG 必须可解码（LW-06）");
        assert_eq!((img.width, img.height), (1, 1), "red.jpg 为 1×1");
        assert_eq!(img.pixels.len(), 4, "RGBA8 = 4 字节/像素");
        assert!(img.pixels[0] > 200, "红色通道保留: {:?}", &img.pixels[..4]);
        assert!(img.pixels[3] > 0, "alpha 不透明");
    }

    #[test]
    fn decodes_webp_and_bmp_fixtures() {
        for name in ["red.webp", "red.bmp"] {
            let img =
                decode_image(&fixture(name)).unwrap_or_else(|e| panic!("{name} 必须可解码：{e}"));
            assert_eq!((img.width, img.height), (2, 2), "{name} 尺寸");
            assert_eq!(img.pixels.len(), 16, "{name} RGBA8");
            assert!(
                img.pixels[0] > 200,
                "{name} 红色通道: {:?}",
                &img.pixels[..4]
            );
        }
    }

    #[test]
    fn corrupt_bytes_map_to_readable_error() {
        let path = std::env::temp_dir().join(format!("veil-broken-{}.jpg", std::process::id()));
        std::fs::write(&path, b"definitely not an image").unwrap();
        let err = match decode_image(&path) {
            Ok(_) => panic!("损坏字节不应解码成功"),
            Err(e) => e,
        };
        std::fs::remove_file(&path).ok();
        assert!(
            matches!(err, ImageError::Unsupported),
            "损坏文件必须降级为可读错误（视图转 alt），实际：{err:?}"
        );
    }
}
