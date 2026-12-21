//! Tauri-free native helper layer for Lap.
//!
//! Shared by the legacy Tauri shell (`src-tauri`) and the Rune bridge
//! (`crates/lap-rune-bridge`) so both use one implementation of MakerNote AF
//! areas, LibRaw/HEIF decoding, EXIF orientation and JPEG thumbnail encoding.

pub mod af_area;
pub mod exif;
pub mod fs_util;
pub mod heif;
pub mod image_ops;
pub mod jpeg;
pub mod libraw;
pub mod raw_display;
