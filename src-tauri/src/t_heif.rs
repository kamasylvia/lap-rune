//! HEIF decoding helpers live in the Tauri-free `lap-native` crate.
//! The Tauri shell keeps its FFmpeg-sidecar fallback hook so legacy behavior is unchanged.
pub use lap_native::heif::get_heif_dimensions;

fn tauri_ffmpeg_thumbnail(file_path: &str, max_size: u32) -> Result<Option<Vec<u8>>, String> {
    crate::t_video::get_video_thumbnail_sync(file_path, max_size, None, None)
}

pub fn get_heif_thumbnail(
    file_path: &str,
    orientation: i32,
    thumbnail_size: u32,
) -> Result<Option<Vec<u8>>, String> {
    lap_native::heif::get_heif_thumbnail_with(
        file_path,
        orientation,
        thumbnail_size,
        Some(tauri_ffmpeg_thumbnail),
    )
}

pub fn get_heif_preview(
    file_path: &str,
    orientation: i32,
    max_size: u32,
) -> Result<Option<Vec<u8>>, String> {
    lap_native::heif::get_heif_preview_with(
        file_path,
        orientation,
        max_size,
        Some(tauri_ffmpeg_thumbnail),
    )
}
