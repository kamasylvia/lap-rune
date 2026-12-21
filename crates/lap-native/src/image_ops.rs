//! Image orientation/resize/JPEG thumbnail helpers (moved from src-tauri t_image).
use fast_image_resize as fir;
use image::DynamicImage;

/// Minimum short edge as a fraction of `thumbnail_size` (1/4).
const MIN_SHORT_EDGE_DIVISOR: u32 = 4;

pub fn apply_orientation(img: DynamicImage, orientation: i32) -> DynamicImage {
    match orientation {
        2 => img.fliph(),
        3 => img.rotate180(),
        4 => img.flipv(),
        5 => img.rotate90().fliph(),
        6 => img.rotate90(),
        7 => img.rotate270().fliph(),
        8 => img.rotate270(),
        _ => img,
    }
}

/// Computes thumbnail dimensions, keeping the short edge >= `thumbnail_size / 4`
/// (never upscaling); the long edge may exceed `thumbnail_size`.
pub fn compute_thumbnail_dimensions(width: u32, height: u32, thumbnail_size: u32) -> (u32, u32) {
    if width == 0 || height == 0 || thumbnail_size == 0 {
        return (1, 1);
    }

    if width <= thumbnail_size && height <= thumbnail_size {
        return (width.max(1), height.max(1));
    }

    let long = width.max(height) as f32;
    let short = width.min(height) as f32;
    let min_short_edge = (thumbnail_size / MIN_SHORT_EDGE_DIVISOR).max(1) as f32;
    let fit_scale = thumbnail_size as f32 / long;
    let fit_short = short * fit_scale;
    // Keep the short edge at least min_short_edge, but never upscale it.
    let scale = if fit_short < min_short_edge {
        (short.min(min_short_edge)) / short
    } else {
        fit_scale
    };
    let dst_w = ((width as f32) * scale).round().max(1.0) as u32;
    let dst_h = ((height as f32) * scale).round().max(1.0) as u32;
    (dst_w, dst_h)
}

fn encode_jpeg_rgb8(rgb: &image::RgbImage) -> Result<Vec<u8>, String> {
    crate::jpeg::encode_rgb8(rgb, 85)
        .map_err(|e| format!("Failed to encode JPEG thumbnail: {}", e))
}

fn resize_rgb_image_to_jpeg(rgb: image::RgbImage, thumbnail_size: u32) -> Result<Vec<u8>, String> {
    let (src_w, src_h) = rgb.dimensions();
    let (dst_w, dst_h) = compute_thumbnail_dimensions(src_w, src_h, thumbnail_size);

    if src_w == dst_w && src_h == dst_h {
        return encode_jpeg_rgb8(&rgb);
    }

    let src_image =
        fir::images::Image::from_vec_u8(src_w, src_h, rgb.into_raw(), fir::PixelType::U8x3)
            .map_err(|e| format!("Failed to prepare RGB source image for resize: {}", e))?;
    let mut dst_image = fir::images::Image::new(dst_w, dst_h, fir::PixelType::U8x3);
    let mut resizer = fir::Resizer::new();
    let options = fir::ResizeOptions::new()
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Bilinear));

    resizer
        .resize(&src_image, &mut dst_image, &options)
        .map_err(|e| format!("Failed to resize RGB thumbnail: {}", e))?;

    let resized = image::RgbImage::from_raw(dst_w, dst_h, dst_image.into_vec())
        .ok_or_else(|| "Failed to build resized RGB image".to_string())?;
    encode_jpeg_rgb8(&resized)
}
pub fn resize_dynamic_image_to_jpeg(
    img: DynamicImage,
    orientation: i32,
    thumbnail_size: u32,
) -> Result<Vec<u8>, String> {
    let adjusted = apply_orientation(img, orientation);

    if !adjusted.color().has_alpha() {
        return resize_rgb_image_to_jpeg(adjusted.to_rgb8(), thumbnail_size);
    }

    let rgba = adjusted.to_rgba8();
    let (src_w, src_h) = rgba.dimensions();
    let (dst_w, dst_h) = compute_thumbnail_dimensions(src_w, src_h, thumbnail_size);

    if src_w == dst_w && src_h == dst_h {
        return encode_jpeg_rgb8(&DynamicImage::ImageRgba8(rgba).to_rgb8());
    }

    let src_image =
        fir::images::Image::from_vec_u8(src_w, src_h, rgba.into_raw(), fir::PixelType::U8x4)
            .map_err(|e| format!("Failed to prepare source image for resize: {}", e))?;
    let mut dst_image = fir::images::Image::new(dst_w, dst_h, fir::PixelType::U8x4);
    let mut resizer = fir::Resizer::new();
    let options = fir::ResizeOptions::new()
        .resize_alg(fir::ResizeAlg::Convolution(fir::FilterType::Bilinear));

    resizer
        .resize(&src_image, &mut dst_image, &options)
        .map_err(|e| format!("Failed to resize thumbnail: {}", e))?;

    let resized = image::RgbaImage::from_raw(dst_w, dst_h, dst_image.into_vec())
        .ok_or_else(|| "Failed to build resized RGBA image".to_string())?;
    encode_jpeg_rgb8(&DynamicImage::ImageRgba8(resized).to_rgb8())
}
#[cfg(target_os = "macos")]
pub fn get_thumbnail_with_sips(
    file_path: &str,
    thumbnail_size: u32,
) -> Result<Option<Vec<u8>>, String> {
    use std::fs;
    use std::process::Command;
    use std::time::{SystemTime, UNIX_EPOCH};

    let temp_dir = std::env::temp_dir();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|e| format!("System clock error: {}", e))?
        .subsec_nanos();
    let temp_file = temp_dir.join(format!("thumb_{}.jpg", nanos));
    let temp_output = temp_file.to_str().ok_or("Invalid temp path")?;

    let output = Command::new("sips")
        .arg("--resampleHeight")
        .arg(thumbnail_size.to_string())
        .arg("-s")
        .arg("format")
        .arg("jpeg")
        .arg(file_path)
        .arg("--out")
        .arg(temp_output)
        .output()
        .map_err(|e| format!("Failed to run sips: {}", e))?;

    if !output.status.success() {
        return Err(format!(
            "sips failed: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }

    let data = fs::read(&temp_file).map_err(|e| format!("Failed to read temp file: {}", e))?;
    let _ = fs::remove_file(temp_file);

    Ok(Some(data))
}
