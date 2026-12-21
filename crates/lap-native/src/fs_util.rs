//! Filesystem placeholder helpers (moved from src-tauri t_utils).

/// True on Windows for a cloud-only placeholder (OneDrive Files On-Demand):
/// reading its content downloads it, reading this attribute does not.
#[cfg(target_os = "windows")]
pub fn is_cloud_only(metadata: &std::fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    windows_content_is_offline(metadata.file_attributes())
}

pub fn windows_content_is_offline(attributes: u32) -> bool {
    const OFFLINE: u32 = 0x1000;
    const RECALL_ON_OPEN: u32 = 0x4_0000;
    const RECALL_ON_DATA_ACCESS: u32 = 0x40_0000;
    attributes & (OFFLINE | RECALL_ON_OPEN | RECALL_ON_DATA_ACCESS) != 0
}

#[cfg(target_os = "macos")]
pub fn is_cloud_only(metadata: &std::fs::Metadata) -> bool {
    use std::os::macos::fs::MetadataExt;
    const SF_DATALESS: u32 = 0x4000_0000;
    (metadata.st_flags() & SF_DATALESS) != 0
}

// Other platforms have no supported placeholder detection yet.
#[cfg(not(any(target_os = "windows", target_os = "macos")))]
pub fn is_cloud_only(_metadata: &std::fs::Metadata) -> bool {
    false
}

/// True when reading the file's content cannot trigger a cloud download.
/// Reads the live attributes, never the catalog's stored state.
pub fn content_readable(path: &str) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.is_file() && !is_cloud_only(&m))
}
