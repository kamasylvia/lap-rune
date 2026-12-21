//! RAW display policy lives in the Tauri-free `lap-native` crate.
pub use lap_native::raw_display::{RawDisplayOptions, RawPreviewMode};

pub fn paired_file(file_id: i64, options: RawDisplayOptions) -> Option<crate::t_sqlite::AFile> {
    if !options.prefer_pair { return None; }
    let file = crate::t_sqlite::AFile::get_file_info(file_id).ok()??;
    if file.media_subtype.as_deref() != Some("raw_jpeg_pair") { return None; }
    let companion = crate::t_sqlite::AFile::get_file_info(file.live_photo_video_id?).ok()??;
    if companion.file_type != Some(1) || !std::path::Path::new(companion.file_path.as_deref()?).is_file() { return None; }
    Some(companion)
}
