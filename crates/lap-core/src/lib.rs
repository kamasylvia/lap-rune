//! UI-agnostic Lap service API.
//!
//! This crate has no Tauri or Rune dependencies. Shells (Tauri today, Rune
//! next) are adapters over these DTOs and traits; the implementations live in
//! the host crate and wrap the existing `t_*` modules.

use std::{
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use serde::{Deserialize, Serialize};
mod schema;

/// Create an empty Lap-compatible catalog for Lap Rune's own isolated default library.
pub fn initialize_empty_library_db(db_path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = db_path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create library dir {}: {e}", parent.display()))?;
    }
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {e}", db_path.display()))?;
    conn.execute_batch(schema::EMPTY_LIBRARY_SCHEMA)
        .map_err(|e| format!("initialize schema {}: {e}", db_path.display()))?;
    Ok(())
}

/// Copy a library database without opening the source for writing (used for explicit
/// import/copy of an official Lap catalog into Lap Rune's own data directory).
pub fn copy_library_db_readonly(
    source: &std::path::Path,
    dest: &std::path::Path,
) -> Result<(), String> {
    if !source.is_file() {
        return Err(format!("source library not found: {}", source.display()));
    }
    if let Some(parent) = dest.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create copy dir {}: {e}", parent.display()))?;
    }
    let tmp = dest.with_extension(format!("db.tmp-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let src_conn = rusqlite::Connection::open_with_flags(
        source,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open source readonly {}: {e}", source.display()))?;
    let mut dst_conn = rusqlite::Connection::open(&tmp)
        .map_err(|e| format!("open copy {}: {e}", tmp.display()))?;
    let backup = rusqlite::backup::Backup::new(&src_conn, &mut dst_conn)
        .map_err(|e| format!("start backup: {e}"))?;
    backup
        .run_to_completion(256, std::time::Duration::from_millis(5), None)
        .map_err(|e| format!("backup library: {e}"))?;
    drop(backup);
    drop(dst_conn);
    drop(src_conn);
    std::fs::rename(&tmp, dest).map_err(|e| format!("install library copy: {e}"))?;
    Ok(())
}

/// Cooperative cancellation token shared by jobs and their callers.
#[derive(Debug, Clone)]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

impl CancellationToken {
    pub fn new() -> Self {
        Self {
            cancelled: Arc::new(AtomicBool::new(false)),
        }
    }

    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err("cancelled".to_string())
        } else {
            Ok(())
        }
    }
}

/// Package/build identity shown in Settings → About. Field names mirror the
/// existing Tauri `PackageInfo` JSON exactly (snake_case, no renaming).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PackageInfo {
    pub name: String,
    pub version: String,
    pub commit_hash: Option<String>,
    pub description: String,
    pub authors: Vec<String>,
    pub repository: Option<String>,
    pub license: Option<String>,
    pub homepage: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialLibraryInfo {
    pub id: String,
    pub name: String,
    pub db_file_size: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialImportInfo {
    pub running: bool,
    pub source_dir: Option<String>,
    pub libraries: Vec<OfficialLibraryInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct OfficialImportResult {
    pub imported_count: usize,
    pub imported_names: Vec<String>,
    pub cache_files_copied: u64,
    pub cache_warnings: Vec<String>,
}

/// Narrow POC read query: one page of the current library's files.
/// Full `QueryParams` parity lands with the browse slice (R2).
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FilesQuery {
    pub offset: i64,
    pub limit: i64,
    #[serde(default)]
    pub name_contains: Option<String>,
    #[serde(default)]
    pub filter: FileFilter,
    #[serde(default)]
    pub sort: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileFilter {
    #[serde(default)]
    pub min_rating: Option<i64>,
    #[serde(default)]
    pub favorites_only: bool,
    #[serde(default)]
    pub culling_flag: Option<i64>,
    #[serde(default)]
    pub date_from: Option<i64>,
    #[serde(default)]
    pub date_to: Option<i64>,
    #[serde(default)]
    pub tag: Option<String>,
    #[serde(default)]
    pub collection_id: Option<i64>,
    #[serde(default)]
    pub album_id: Option<i64>,
    #[serde(default)]
    pub folder_id: Option<i64>,
    /// Folder subtree filter (folder itself + descendants), used by `show_subfolder_files`.
    #[serde(default)]
    pub folder_ids: Option<Vec<i64>>,
    /// Lap filter panel file type: 1 images (incl. RAW), 2 RAW only, 3 videos; `None`/0 = all.
    #[serde(default)]
    pub file_kind: Option<i64>,
    #[serde(default)]
    pub taken_date: Option<String>,
    #[serde(default)]
    pub file_ids: Option<Vec<i64>>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub id: i64,
    pub name: String,
    pub folder_id: i64,
    #[serde(default)]
    pub album_id: Option<i64>,
    #[serde(default)]
    pub thumb_key: Option<String>,
    pub file_type: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub taken_date: Option<i64>,
    #[serde(default)]
    pub rating: Option<i64>,
    #[serde(default)]
    pub is_favorite: bool,
    #[serde(default)]
    pub culling_flag: Option<i64>,
    /// Capture-setting strings read as text from `afiles.e_*` (schema-dependent); absent on older schemas.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_iso_speed: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_exposure_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_f_number: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_focal_length: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_exposure_bias: Option<String>,
    /// Status-bar / info fields (Lap `statusBarFields`): file size, camera, lens, colour, place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_make: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub e_lens_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icc_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub color_space: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_depth: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub geo_name: Option<String>,
}

/// Read-only file query backend. Implemented by the host crate over rusqlite.
pub trait FileQueryBackend {
    fn query_files(&self, query: &FilesQuery) -> Result<Vec<FileRecord>, String>;
}

/// Thumbnail maintenance outcomes (cache maintenance/cloud checks).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThumbCacheStats {
    pub files: u64,
    pub bytes: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThumbCleanupOutcome {
    pub removed_cache_files: u64,
    pub removed_cache_bytes: u64,
    pub removed_orphan_rows: u64,
    pub kept_files: u64,
}
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ThumbRegenOutcome {
    pub regenerated: u64,
    pub failed: u64,
}
fn walk_cache_files(dir: &std::path::Path, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
        if meta.is_dir() {
            walk_cache_files(&path, out);
        } else if meta.is_file() {
            out.push((path, meta.len()));
        }
    }
}
pub fn thumbnail_cache_stats(cache_root: &std::path::Path, library_id: &str) -> ThumbCacheStats {
    let mut files = Vec::new();
    walk_cache_files(&cache_root.join(library_id), &mut files);
    ThumbCacheStats { files: files.len() as u64, bytes: files.iter().map(|(_, b)| *b).sum() }
}
pub fn folder_thumb_count(db_path: &std::path::Path, folder_id: i64) -> Result<u64, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let exists: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='athumbs')",
        [], |r| r.get(0),
    ).unwrap_or(false);
    if !exists { return Ok(0); }
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM athumbs t JOIN afiles f ON f.id=t.file_id WHERE f.folder_id=?1",
        [folder_id], |r| r.get(0),
    ).map_err(|e| format!("folder thumb count: {e}"))?;
    Ok(count as u64)
}
#[allow(clippy::type_complexity)]
fn expected_thumb_rows(
    conn: &rusqlite::Connection,
    cache_root: &std::path::Path,
    library_id: &str,
    album_filter: Option<i64>,
) -> Result<Vec<(i64, i64, String, String, PathBuf)>, String> {
    let mut stmt = conn.prepare(
        "SELECT t.file_id, fo.album_id, COALESCE(t.thumb_key,''), COALESCE(fo.path,'') || '/' || f.name \
         FROM athumbs t JOIN afiles f ON f.id=t.file_id JOIN afolders fo ON fo.id=f.folder_id \
         WHERE t.thumb_key IS NOT NULL AND t.thumb_key <> '' \
           AND (?1 IS NULL OR fo.album_id = ?1)",
    ).map_err(|e| format!("thumb rows: {e}"))?;
    let rows = stmt.query_map([album_filter], |r| Ok((
        r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, String>(3)?,
    ))).map_err(|e| format!("thumb rows query: {e}"))?
      .collect::<Result<Vec<_>, _>>().map_err(|e| format!("thumb rows decode: {e}"))?;
    let mut out = Vec::new();
    for (file_id, album_id, key, source) in rows {
        let path = thumb_cache_path(cache_root, library_id, album_id, &key, "jpg")?;
        out.push((file_id, album_id, key, source, path));
    }
    Ok(out)
}
pub fn clean_unused_thumbnail_cache(
    db_path: &std::path::Path,
    cache_root: &std::path::Path,
    library_id: &str,
) -> Result<ThumbCleanupOutcome, String> {
    fs_mutation_guard(cache_root)?;
    fs_mutation_guard(&cache_root.join(library_id))?;
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let expected = expected_thumb_rows(&conn, cache_root, library_id, None)?;
    let expected_paths: std::collections::HashSet<PathBuf> = expected.iter().map(|row| row.4.clone()).collect();
    let mut files = Vec::new();
    walk_cache_files(&cache_root.join(library_id), &mut files);
    let mut outcome = ThumbCleanupOutcome::default();
    for (path, bytes) in files {
        if expected_paths.contains(&path) {
            outcome.kept_files += 1;
        } else if std::fs::remove_file(&path).is_ok() {
            outcome.removed_cache_files += 1;
            outcome.removed_cache_bytes += bytes;
        }
    }
    outcome.removed_orphan_rows = conn.execute(
        "DELETE FROM athumbs WHERE file_id NOT IN (SELECT id FROM afiles)", [],
    ).map_err(|e| format!("clean orphan athumbs: {e}"))? as u64;
    Ok(outcome)
}
pub fn regenerate_missing_thumbnails(
    db_path: &std::path::Path,
    cache_root: &std::path::Path,
    library_id: &str,
    album_filter: Option<i64>,
) -> Result<ThumbRegenOutcome, String> {
    fs_mutation_guard(cache_root)?;
    fs_mutation_guard(&cache_root.join(library_id))?;
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let expected = expected_thumb_rows(&conn, cache_root, library_id, album_filter)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    let mut outcome = ThumbRegenOutcome::default();
    for (file_id, _album, _key, source, target) in expected {
        if target.exists() { continue; }
        let Ok(img) = image::open(&source) else { outcome.failed += 1; continue; };
        let scaled = img.thumbnail(256, 256);
        let mut bytes = Vec::new();
        let mut cursor = std::io::Cursor::new(&mut bytes);
        let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 80);
        if scaled.write_with_encoder(encoder).is_err() { outcome.failed += 1; continue; }
        if let Some(parent) = target.parent() { let _ = std::fs::create_dir_all(parent); }
        let tmp = target.with_extension(format!("jpg.tmp-{}", std::process::id()));
        if std::fs::write(&tmp, &bytes).is_err() || std::fs::rename(&tmp, &target).is_err() {
            outcome.failed += 1; continue;
        }
        let _ = conn.execute(
            "UPDATE athumbs SET thumb_size=?1, updated_at=?2 WHERE file_id=?3",
            rusqlite::params![bytes.len() as i64, now, file_id],
        );
        outcome.regenerated += 1;
    }
    Ok(outcome)
}
/// Ensure one thumbnail exists in the active cache. Missing cache entries are generated
/// on demand from the original file (image decode, or one ffmpeg frame for videos), so a
/// fresh/empty or migrated cache becomes visible immediately without `--thumb-maint regen`.
pub fn ensure_thumbnail_for_file(
    cache_root: &std::path::Path,
    library_id: &str,
    album_id: i64,
    thumb_key: &str,
    source_path: &std::path::Path,
    is_video: bool,
    ffmpeg: Option<&std::path::Path>,
) -> Result<Option<PathBuf>, String> {
    if thumb_key.len() < 2 || !source_path.is_file() {
        return Ok(None);
    }
    let target = thumb_cache_path(cache_root, library_id, album_id, thumb_key, "jpg")?;
    if target.is_file() {
        return Ok(Some(target));
    }
    fs_mutation_guard(cache_root)?;
    if let Some(parent) = target.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("create thumb dir: {e}"))?;
    }
    let tmp = target.with_extension(format!("jpg.tmp-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    if is_video {
        let Some(ffmpeg) = ffmpeg else { return Ok(None); };
        let output = std::process::Command::new(ffmpeg)
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(source_path)
            .args([
                "-frames:v",
                "1",
                "-vf",
                "scale=256:256:force_original_aspect_ratio=decrease",
                "-q:v",
                "4",
            ])
            .arg(&tmp)
            .output()
            .map_err(|e| format!("run ffmpeg thumb: {e}"))?;
        if !output.status.success() || !tmp.is_file() {
            let _ = std::fs::remove_file(&tmp);
            return Ok(None);
        }
        std::fs::rename(&tmp, &target).map_err(|e| format!("install video thumb: {e}"))?;
        return Ok(Some(target));
    }
    let Ok(img) = image::open(source_path) else {
        return Ok(None);
    };
    let scaled = img.thumbnail(256, 256);
    let mut bytes = Vec::new();
    let mut cursor = std::io::Cursor::new(&mut bytes);
    let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 80);
    if scaled.write_with_encoder(encoder).is_err() {
        return Ok(None);
    }
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write thumb: {e}"))?;
    std::fs::rename(&tmp, &target).map_err(|e| format!("install thumb: {e}"))?;
    Ok(Some(target))
}

pub fn clear_thumbnail_cache(cache_root: &std::path::Path, library_id: &str) -> ThumbCacheStats {
    let dir = cache_root.join(library_id);
    if let Err(e) = fs_mutation_guard(cache_root).and_then(|_| fs_mutation_guard(&dir)) {
        eprintln!("{e}");
        return ThumbCacheStats::default();
    }
    let mut files = Vec::new();
    walk_cache_files(&dir, &mut files);
    let mut removed = ThumbCacheStats::default();
    for (path, bytes) in files {
        if std::fs::remove_file(&path).is_ok() { removed.files += 1; removed.bytes += bytes; }
    }
    removed
}
pub fn is_cloud_only_file(db_path: &std::path::Path, file_id: i64) -> Result<Option<bool>, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let has_col: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info('afiles') WHERE name='cloud_only')",
        [], |r| r.get(0),
    ).unwrap_or(false);
    if !has_col { return Ok(None); }
    match conn.query_row("SELECT cloud_only FROM afiles WHERE id=?1", [file_id], |r| r.get::<_, i64>(0)) {
        Ok(v) => Ok(Some(v != 0)),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(format!("cloud_only query: {e}")),
    }
}

/// Read-only SQLite backend for the POC page query. Opens the database with
/// `SQLITE_OPEN_READ_ONLY | SQLITE_OPEN_NO_MUTEX` and never writes. Schema
/// mirrors the columns `t_sqlite::AFile::get_query_files` selects; missing
/// tables/columns surface as errors instead of partial results.
pub struct SqliteFileQuery {
    db_path: PathBuf,
}

impl SqliteFileQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

fn map_file_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<FileRecord> {
    Ok(FileRecord {
        id: row.get(0)?,
        name: row.get(1)?,
        folder_id: row.get(2)?,
        album_id: row.get(3)?,
        thumb_key: row.get(4)?,
        file_type: row.get(5)?,
        width: row.get(6)?,
        height: row.get(7)?,
        taken_date: row.get(8)?,
        rating: row.get(9)?,
        is_favorite: row.get::<_, Option<i64>>(10)?.unwrap_or(0) != 0,
        culling_flag: row.get(11)?,
        e_iso_speed: cell_string(row, 12)?,
        e_exposure_time: cell_string(row, 13)?,
        e_f_number: cell_string(row, 14)?,
        e_focal_length: cell_string(row, 15)?,
        e_exposure_bias: cell_string(row, 16)?,
        size: cell_string(row, 17)?.and_then(|v| v.parse::<i64>().ok()),
        e_make: cell_string(row, 18)?,
        e_model: cell_string(row, 19)?,
        e_lens_model: cell_string(row, 20)?,
        icc_profile: cell_string(row, 21)?,
        color_space: cell_string(row, 22)?,
        bit_depth: cell_string(row, 23)?,
        geo_name: cell_string(row, 24)?,
    })
}

/// Text/integer/real cell as an optional string; NULL stays `None`.
fn cell_string(row: &rusqlite::Row<'_>, idx: usize) -> rusqlite::Result<Option<String>> {
    Ok(match row.get_ref(idx)? {
        rusqlite::types::ValueRef::Null => None,
        rusqlite::types::ValueRef::Text(t) => Some(String::from_utf8_lossy(t).into_owned()),
        rusqlite::types::ValueRef::Integer(i) => Some(i.to_string()),
        rusqlite::types::ValueRef::Real(f) => Some(f.to_string()),
        rusqlite::types::ValueRef::Blob(b) => Some(String::from_utf8_lossy(b).into_owned()),
    })
}

/// Filesystem mutation guard. Headless/scripted callers MUST set
/// `LAP_RUNE_FS_SANDBOX_ROOT` to a temp root; the desktop app must opt in
/// explicitly with `LAP_RUNE_ALLOW_LIVE_FS=1`. Every path is canonicalized
/// through its longest existing ancestor and must lie inside the root.
static FS_MUTATION_DENIED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LIVE_FS_ALLOWED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

#[cfg(test)]
thread_local! {
    static TEST_FS_SANDBOX_ROOT: std::cell::RefCell<Option<PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// Unit tests pin their own temp root instead of using the process-wide
/// allow-live escape hatch; the guard still enforces confinement.
#[cfg(test)]
pub(crate) fn set_test_fs_sandbox_root(root: &std::path::Path) {
    TEST_FS_SANDBOX_ROOT.with(|slot| *slot.borrow_mut() = Some(root.to_path_buf()));
}

#[cfg(test)]
fn test_fs_sandbox_root() -> Option<PathBuf> {
    TEST_FS_SANDBOX_ROOT.with(|slot| slot.borrow().clone())
}

#[cfg(not(test))]
fn test_fs_sandbox_root() -> Option<PathBuf> {
    None
}

/// Interactive desktop windows opt in once at startup; sandbox env still wins.
pub fn set_live_fs_allowed(allowed: bool) {
    LIVE_FS_ALLOWED.store(allowed, std::sync::atomic::Ordering::SeqCst);
}

pub fn fs_mutation_denied() -> bool {
    FS_MUTATION_DENIED.load(std::sync::atomic::Ordering::SeqCst)
}

pub fn fs_mutation_guard(path: &std::path::Path) -> Result<(), String> {
    let deny = |message: String| {
        FS_MUTATION_DENIED.store(true, std::sync::atomic::Ordering::SeqCst);
        Err(message)
    };
    let root = if let Some(root) = std::env::var_os("LAP_RUNE_FS_SANDBOX_ROOT") {
        let root = PathBuf::from(root);
        std::fs::canonicalize(&root).map_err(|e| format!("FS sandbox root {} invalid: {e}", root.display()))?
    } else if let Some(root) = test_fs_sandbox_root() {
        std::fs::canonicalize(&root).map_err(|e| format!("FS test sandbox root {} invalid: {e}", root.display()))?
    } else if LIVE_FS_ALLOWED.load(std::sync::atomic::Ordering::SeqCst)
        || std::env::var("LAP_RUNE_ALLOW_LIVE_FS").ok().as_deref() == Some("1")
    {
        return Ok(());
    } else {
        return deny("FS mutation refused: set LAP_RUNE_FS_SANDBOX_ROOT to a temp root (headless/tests) or LAP_RUNE_ALLOW_LIVE_FS=1 (desktop app)".to_string());
    };
    let abs = if path.is_absolute() { path.to_path_buf() } else {
        std::env::current_dir().map_err(|e| format!("cwd: {e}"))?.join(path)
    };
    let mut existing = abs.clone();
    let mut suffix = Vec::new();
    while !existing.exists() {
        let Some(name) = existing.file_name().map(|n| n.to_os_string()) else { break };
        suffix.push(name);
        let Some(parent) = existing.parent() else { break };
        existing = parent.to_path_buf();
    }
    let mut resolved = std::fs::canonicalize(&existing).unwrap_or(existing);
    for part in suffix.into_iter().rev() { resolved.push(part); }
    let mut norm = PathBuf::new();
    for comp in resolved.components() {
        use std::path::Component;
        match comp {
            Component::CurDir => {}
            Component::ParentDir => { norm.pop(); }
            other => norm.push(other.as_os_str()),
        }
    }
    if !norm.starts_with(&root) {
        return deny(format!(
            "FS mutation refused outside sandbox root: path={} resolved={} root={}",
            path.display(), norm.display(), root.display()
        ));
    }
    Ok(())
}

fn table_exists(conn: &rusqlite::Connection, name: &str) -> Result<bool, String> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
        [name],
        |row| row.get::<_, bool>(0),
    )
    .map_err(|e| format!("inspect schema: {}", e))
}

impl FileQueryBackend for SqliteFileQuery {
    fn query_files(&self, query: &FilesQuery) -> Result<Vec<FileRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        let search = query
            .name_contains
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let has_folders = table_exists(&conn, "afolders")?;
        let has_thumbs = table_exists(&conn, "athumbs")?;
        let album_join = if has_folders {
            "LEFT JOIN afolders f ON f.id = a.folder_id".to_string()
        } else {
            "LEFT JOIN (SELECT NULL AS album_id, NULL AS id WHERE 0) f ON f.id = a.folder_id"
                .to_string()
        };
        let thumb_join = if has_thumbs {
            "LEFT JOIN athumbs t ON t.file_id = a.id".to_string()
        } else {
            "LEFT JOIN (SELECT NULL AS thumb_key, NULL AS file_id WHERE 0) t ON t.file_id = a.id"
                .to_string()
        };
        let a_cols = table_columns(&conn, "afiles");
        let col_or = |name: &str, fallback: &str| if a_cols.iter().any(|c| c == name) { format!("a.{name}") } else { fallback.to_string() };
        let rating_expr = col_or("rating", "NULL");
        let favorite_expr = col_or("is_favorite", "NULL");
        let culling_expr = col_or("culling_flag", "NULL");
        let iso_expr = col_or("e_iso_speed", "NULL");
        let exposure_expr = col_or("e_exposure_time", "NULL");
        let fnumber_expr = col_or("e_f_number", "NULL");
        let focal_expr = col_or("e_focal_length", "NULL");
        let bias_expr = col_or("e_exposure_bias", "NULL");
        let size_expr = col_or("size", "NULL");
        let make_expr = col_or("e_make", "NULL");
        let model_expr = col_or("e_model", "NULL");
        let lens_expr = col_or("e_lens_model", "NULL");
        let icc_expr = col_or("icc_profile", "NULL");
        let cs_expr = col_or("color_space", "NULL");
        let depth_expr = col_or("bit_depth", "NULL");
        let geo_expr = col_or("geo_name", "NULL");
        let columns = format!(
            "SELECT a.id, a.name, a.folder_id, f.album_id, t.thumb_key, a.file_type, a.width, a.height, a.taken_date, {rating_expr}, {favorite_expr}, {culling_expr}, {iso_expr}, {exposure_expr}, {fnumber_expr}, {focal_expr}, {bias_expr}, {size_expr}, {make_expr}, {model_expr}, {lens_expr}, {icc_expr}, {cs_expr}, {depth_expr}, {geo_expr}"
        );
        let mut clauses: Vec<String> = Vec::new();
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = Vec::new();
        if let Some(pattern) = search {
            clauses.push("a.name LIKE ?".to_string());
            params.push(Box::new(format!("%{}%", pattern)));
        }
        let f = &query.filter;
        if let Some(min_rating) = f.min_rating {
            if a_cols.iter().any(|c| c == "rating") {
                clauses.push("COALESCE(a.rating,0) >= ?".to_string());
                params.push(Box::new(min_rating));
            } else {
                clauses.push("0".to_string());
            }
        }
        if f.favorites_only {
            if a_cols.iter().any(|c| c == "is_favorite") {
                clauses.push("COALESCE(a.is_favorite,0) != 0".to_string());
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(flag) = f.culling_flag {
            if a_cols.iter().any(|c| c == "culling_flag") {
                clauses.push("a.culling_flag = ?".to_string());
                params.push(Box::new(flag));
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(from) = f.date_from {
            clauses.push("a.taken_date >= ?".to_string());
            params.push(Box::new(from));
        }
        if let Some(to) = f.date_to {
            clauses.push("a.taken_date <= ?".to_string());
            params.push(Box::new(to));
        }
        if let Some(tag) = f.tag.as_deref().map(str::trim).filter(|v| !v.is_empty()) {
            if table_exists(&conn, "afile_tags")? && table_exists(&conn, "atags")? {
                clauses.push("EXISTS (SELECT 1 FROM afile_tags ft JOIN atags ta ON ta.id = ft.tag_id WHERE ft.file_id = a.id AND ta.name LIKE ?)".to_string());
                params.push(Box::new(format!("%{tag}%")));
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(collection_id) = f.collection_id {
            if table_exists(&conn, "acollections_files")? {
                clauses.push("EXISTS (SELECT 1 FROM acollections_files cf WHERE cf.file_id = a.id AND cf.collection_id = ?)".to_string());
                params.push(Box::new(collection_id));
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(album_id) = f.album_id {
            if has_folders {
                clauses.push("f.album_id = ?".to_string());
                params.push(Box::new(album_id));
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(folder_id) = f.folder_id {
            if has_folders {
                clauses.push("a.folder_id = ?".to_string());
                params.push(Box::new(folder_id));
            } else {
                clauses.push("0".to_string());
            }
        }
        if let Some(ids) = &f.folder_ids {
            if has_folders && !ids.is_empty() {
                let marks = (0..ids.len()).map(|_| "?").collect::<Vec<_>>().join(",");
                clauses.push(format!("a.folder_id IN ({marks})"));
                for id in ids { params.push(Box::new(*id)); }
            } else {
                clauses.push("0".to_string());
            }
        }
        match f.file_kind {
            Some(1) => clauses.push("a.file_type IS NOT 2".to_string()),
            Some(2) => clauses.push("a.file_type = 3".to_string()),
            Some(3) => clauses.push("a.file_type = 2".to_string()),
            _ => {}
        }
        if let Some(day) = &f.taken_date {
            clauses.push("strftime('%Y-%m-%d', a.taken_date, 'unixepoch') = ?".to_string());
            params.push(Box::new(day.clone()));
        }
        if let Some(ids) = &f.file_ids {
            if ids.is_empty() {
                clauses.push("0".to_string());
            } else {
                let marks = (0..ids.len()).map(|_| "?").collect::<Vec<_>>().join(",");
                clauses.push(format!("a.id IN ({marks})"));
                for id in ids { params.push(Box::new(*id)); }
            }
        }
        let where_clause = if clauses.is_empty() { String::new() } else { format!("WHERE {}", clauses.join(" AND ")) };
        let size_expr = col_or("size", "0");
        let created_expr = col_or("created_at", "0");
        let modified_expr = col_or("modified_at", "0");
        let duration_expr = col_or("duration", "0");
        let order = match query.sort.as_deref().unwrap_or("name") {
            "date" | "date_desc" => "a.taken_date DESC, a.id".to_string(),
            "date_asc" => "a.taken_date ASC, a.id".to_string(),
            "rating" => format!("{rating_expr} DESC, a.id"),
            "name_desc" => "a.name COLLATE NOCASE DESC, a.id DESC".to_string(),
            "id" => "a.id".to_string(),
            "id_desc" => "a.id DESC".to_string(),
            "size_desc" => format!("{size_expr} DESC, a.id"),
            "size_asc" => format!("{size_expr} ASC, a.id"),
            "created_desc" => format!("{created_expr} DESC, a.id"),
            "created_asc" => format!("{created_expr} ASC, a.id"),
            "modified_desc" => format!("{modified_expr} DESC, a.id"),
            "modified_asc" => format!("{modified_expr} ASC, a.id"),
            "dimension_desc" => "(a.width * a.height) DESC, a.id".to_string(),
            "dimension_asc" => "(a.width * a.height) ASC, a.id".to_string(),
            "duration_desc" => format!("{duration_expr} DESC, a.id"),
            "duration_asc" => format!("{duration_expr} ASC, a.id"),
            "random" => "RANDOM()".to_string(),
            _ => "a.name COLLATE NOCASE, a.id".to_string(),
        };
        params.push(Box::new(query.limit));
        params.push(Box::new(query.offset));
        let sql = format!(
            "{columns} FROM afiles a {album_join} {thumb_join} {where_clause} ORDER BY {order} LIMIT ? OFFSET ?"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare query: {}", e))?;
        let rows = stmt
            .query_map(rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())), map_file_row)
            .map_err(|e| format!("run query: {}", e))?;
        let mut records = Vec::new();
        for record in rows {
            records.push(record.map_err(|e| format!("read row: {}", e))?);
        }
        Ok(records)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QueryStats {
    pub count: u64,
    pub size_bytes: i64,
}

/// Read-only count/size aggregate for the basic name filter (R2 query stats).
pub fn query_count_and_sum(
    db_path: &std::path::Path,
    name_contains: Option<&str>,
) -> Result<QueryStats, String> {
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
        | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = rusqlite::Connection::open_with_flags(db_path, flags)
        .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let has_size: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('afiles') WHERE name='size')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    let search = name_contains.map(str::trim).filter(|s| !s.is_empty());
    let size_expr = if has_size { "COALESCE(SUM(size),0)" } else { "0" };
    let sql = if search.is_some() {
        format!("SELECT COUNT(*), {size_expr} FROM afiles WHERE name LIKE ?1")
    } else {
        format!("SELECT COUNT(*), {size_expr} FROM afiles")
    };
    let params: Vec<Box<dyn rusqlite::ToSql>> = search
        .map(|s| vec![Box::new(format!("%{s}%")) as Box<dyn rusqlite::ToSql>])
        .unwrap_or_default();
    conn.query_row(
        &sql,
        rusqlite::params_from_iter(params.iter().map(|p| p.as_ref())),
        |r| {
            Ok(QueryStats {
                count: r.get::<_, i64>(0)? as u64,
                size_bytes: r.get::<_, i64>(1)?,
            })
        },
    )
    .map_err(|e| format!("query stats: {e}"))
}

/// Basic grouped counts by an optional integer/rating column.
pub fn query_group_counts(
    db_path: &std::path::Path,
    column: &str,
) -> Result<Vec<(String, u64)>, String> {
    if !matches!(column, "file_type" | "rating" | "folder_id") {
        return Err(format!("unsupported group column: {column}"));
    }
    let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
        | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let conn = rusqlite::Connection::open_with_flags(db_path, flags)
        .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let has_col: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('afiles') WHERE name=?1)",
            [column],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !has_col {
        return Err(format!("column not found: {column}"));
    }
    let mut stmt = conn
        .prepare(&format!(
            "SELECT COALESCE(CAST({column} AS TEXT),'null'), COUNT(*) FROM afiles GROUP BY {column} ORDER BY 1"
        ))
        .map_err(|e| format!("group query: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)? as u64)))
        .map_err(|e| format!("group rows: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("group decode: {e}"))
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ThumbnailMigrationRequest {
    pub dest_dir: Option<PathBuf>,
    pub allow_missing_source: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MigrationProgress {
    pub phase: String,
    pub completed: u64,
    pub total: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AlbumRecord {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub total: Option<u64>,
}

/// Album list read backend (R2 sidebar).
pub trait AlbumQueryBackend {
    fn list_albums(&self) -> Result<Vec<AlbumRecord>, String>;
}

/// Read-only album list over rusqlite (sidebar POC; tolerant of missing
/// optional columns such as `total`).
pub struct SqliteAlbumQuery {
    db_path: PathBuf,
}

impl SqliteAlbumQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl AlbumQueryBackend for SqliteAlbumQuery {
    fn list_albums(&self) -> Result<Vec<AlbumRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        let mut stmt = conn
            .prepare("SELECT id, name, path, total FROM albums ORDER BY display_order_id ASC")
            .map_err(|e| format!("prepare album query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(AlbumRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    total: row.get(3)?,
                })
            })
            .map_err(|e| format!("run album query: {}", e))?;
        let mut albums = Vec::new();
        for album in rows {
            albums.push(album.map_err(|e| format!("read album row: {}", e))?);
        }
        Ok(albums)
    }
}

/// Read-only file-info detail (R4 metadata panel POC).
pub trait FileInfoBackend {
    fn file_info(&self, file_id: i64) -> Result<Option<FileRecord>, String>;
}

/// Read-only file-info over rusqlite; mirrors `AFile::get_file_info` with a
/// plain `WHERE id = ?` on the POC column set.
pub struct SqliteFileInfo {
    db_path: PathBuf,
}

impl SqliteFileInfo {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl FileInfoBackend for SqliteFileInfo {
    fn file_info(&self, file_id: i64) -> Result<Option<FileRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        let cols = table_columns(&conn, "afiles");
        let rating = if cols.iter().any(|c| c == "rating") { "COALESCE(a.rating,0)" } else { "0" };
        let favorite = if cols.iter().any(|c| c == "is_favorite") { "CASE WHEN COALESCE(a.is_favorite,0) != 0 THEN 1 ELSE 0 END" } else { "0" };
        let culling = if cols.iter().any(|c| c == "culling_flag") { "a.culling_flag" } else { "NULL" };
        let exif = |name: &str| if cols.iter().any(|c| c == name) { format!("a.{name}") } else { "NULL".to_string() };
        let (iso, exposure, fnumber, focal, bias) = (exif("e_iso_speed"), exif("e_exposure_time"), exif("e_f_number"), exif("e_focal_length"), exif("e_exposure_bias"));
        let (size, make, model, lens, icc, cs, depth, geo) = (exif("size"), exif("e_make"), exif("e_model"), exif("e_lens_model"), exif("icc_profile"), exif("color_space"), exif("bit_depth"), exif("geo_name"));
        let sql = format!(
            "SELECT a.id, a.name, a.folder_id, f.album_id, t.thumb_key, \
                    a.file_type, a.width, a.height, a.taken_date, \
                    {rating}, {favorite}, {culling}, {iso}, {exposure}, {fnumber}, {focal}, {bias}, \
                    {size}, {make}, {model}, {lens}, {icc}, {cs}, {depth}, {geo} \
             FROM afiles a \
             LEFT JOIN afolders f ON f.id = a.folder_id \
             LEFT JOIN athumbs t ON t.file_id = a.id \
             WHERE a.id = ?1"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare file-info query: {}", e))?;
        let mut rows = stmt
            .query_map(rusqlite::params![file_id], map_file_row)
            .map_err(|e| format!("run file-info query: {}", e))?;
        match rows.next() {
            Some(record) => record.map(Some).map_err(|e| format!("read file-info row: {}", e)),
            None => Ok(None),
        }
    }
}

/// Advanced-tool status snapshot (R5 POC seam).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct AdvancedStatus {
    pub face_file_count: i64,
    pub person_count: i64,
    pub duplicate_group_count: i64,
    pub duplicate_file_count: i64,
    pub similar_group_count: i64,
    pub ai_indexed_count: i64,
}

/// Advanced-backend status read (face/dedup/similar seam proof).
pub trait AdvancedStatusBackend {
    fn advanced_status(&self) -> Result<AdvancedStatus, String>;
}

/// Motion-photo probe: embedded video metadata (R3 playback seam).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MotionInfo {
    pub has_motion: bool,
    pub video_offset: u64,
    pub video_len: u64,
}

/// Motion Photo reader over a JPEG byte buffer.
pub trait MotionPhotoBackend {
    fn motion_info(&self, jpeg_bytes: &[u8]) -> MotionInfo;
}

pub struct MotionPhotoReader;

impl MotionPhotoReader {
    /// Extract the embedded MP4 to a new file (refuses to overwrite).
    /// Returns the video byte length written.
    pub fn extract_to_file(
        &self,
        jpeg_bytes: &[u8],
        out: &std::path::Path,
    ) -> Result<u64, String> {
        let video = embedded_mp4(jpeg_bytes).ok_or("no embedded motion video")?;
        if out.exists() {
            return Err(format!("destination exists: {}", out.display()));
        }
        if let Some(parent) = out.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {}", parent.display(), e))?;
        }
        let file_name = out
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "video.mp4".to_string());
        let tmp = out.with_file_name(format!(".{}.tmp-{}", file_name, std::process::id()));
        std::fs::write(&tmp, video)
            .map_err(|e| format!("write {}: {}", tmp.display(), e))?;
        std::fs::rename(&tmp, out)
            .map_err(|e| format!("install {}: {}", out.display(), e))?;
        Ok(video.len() as u64)
    }
}

impl MotionPhotoBackend for MotionPhotoReader {
    fn motion_info(&self, jpeg_bytes: &[u8]) -> MotionInfo {
        match embedded_mp4(jpeg_bytes) {
            Some(video) => MotionInfo {
                has_motion: true,
                video_offset: (jpeg_bytes.len() - video.len()) as u64,
                video_len: video.len() as u64,
            },
            None => MotionInfo {
                has_motion: false,
                video_offset: 0,
                video_len: 0,
            },
        }
    }
}

/// Read-only advanced status over rusqlite. Tolerates missing optional
/// tables by reporting zeroes (fresh libraries before AI indexing).
pub struct SqliteAdvancedStatus {
    db_path: PathBuf,
}

impl SqliteAdvancedStatus {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl AdvancedStatusBackend for SqliteAdvancedStatus {
    fn advanced_status(&self) -> Result<AdvancedStatus, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        let face_file_count: i64 = conn
            .query_row(
                "SELECT COUNT(DISTINCT file_id) FROM faces WHERE file_id IS NOT NULL",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let person_count: i64 = conn
            .query_row("SELECT COUNT(*) FROM persons", [], |row| row.get(0))
            .unwrap_or(0);
        let duplicate_group_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (SELECT hash FROM afiles \
                 WHERE hash IS NOT NULL AND hash<>'' GROUP BY hash HAVING COUNT(*)>1)",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let duplicate_file_count: i64 = conn
            .query_row(
                "SELECT COALESCE(SUM(n),0) FROM (SELECT COUNT(*) AS n FROM afiles \
                 WHERE hash IS NOT NULL AND hash<>'' GROUP BY hash HAVING COUNT(*)>1)",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let similar_group_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM (SELECT similarity_group_id FROM afiles \
                 WHERE similarity_group_id IS NOT NULL GROUP BY similarity_group_id HAVING COUNT(*)>1)",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        let ai_indexed_count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM afiles WHERE embedding IS NOT NULL AND length(CAST(embedding AS BLOB))>0",
                [],
                |row| row.get(0),
            )
            .unwrap_or(0);
        Ok(AdvancedStatus {
            face_file_count,
            person_count,
            duplicate_group_count,
            duplicate_file_count,
            similar_group_count,
            ai_indexed_count,
        })
    }
}

/// Resolve a cached thumbnail path using Lap's layout:
/// `<cache_root>/<library_id>/<album_id>/<thumb_key[0..2]>/<thumb_key>.<ext>`.
/// Pure path logic (no I/O); validates the key length first.
pub fn thumb_cache_path(
    cache_root: &std::path::Path,
    library_id: &str,
    album_id: i64,
    thumb_key: &str,
    extension: &str,
) -> Result<PathBuf, String> {
    if thumb_key.len() < 2 {
        return Err("Invalid thumbnail cache key".to_string());
    }
    Ok(cache_root
        .join(library_id)
        .join(album_id.to_string())
        .join(&thumb_key[0..2])
        .join(format!("{}.{}", thumb_key, extension)))
}

/// Web-mercator slippy-map tile coordinates for a lat/lon (R3 native map seam).
pub fn latlon_to_tile(lat: f64, lon: f64, zoom: u32) -> (u32, u32) {
    let n = 2f64.powi(zoom.min(30) as i32);
    let lat = lat.clamp(-85.05112878, 85.05112878);
    let lon = lon.clamp(-180.0, 180.0);
    let x = ((lon + 180.0) / 360.0 * n).floor().clamp(0.0, n - 1.0);
    let lat_rad = lat.to_radians();
    let y = ((1.0 - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI)
        / 2.0
        * n)
        .floor()
        .clamp(0.0, n - 1.0);
    (x as u32, y as u32)
}

/// Slippy-map tile URL from a `{z}/{x}/{y}` template (R3 map fetch seam).
pub fn tile_url(template: &str, zoom: u32, x: u32, y: u32) -> Result<String, String> {
    if zoom > 22 {
        return Err(format!("invalid zoom: {zoom}"));
    }
    let n = 1u32 << zoom;
    if x >= n || y >= n {
        return Err(format!("tile {x},{y} out of range for zoom {zoom}"));
    }
    if !template.contains("{z}") || !template.contains("{x}") || !template.contains("{y}") {
        return Err("template must contain {z}, {x} and {y}".to_string());
    }
    Ok(template
        .replace("{z}", &zoom.to_string())
        .replace("{x}", &x.to_string())
        .replace("{y}", &y.to_string()))
}

/// Cached tile path: `<root>/<zoom>/<x>/<y>.png` (validated like `tile_url`).
pub fn tile_cache_path(
    cache_root: &std::path::Path,
    zoom: u32,
    x: u32,
    y: u32,
) -> Result<PathBuf, String> {
    if zoom > 22 {
        return Err(format!("invalid zoom: {zoom}"));
    }
    let n = 1u32 << zoom;
    if x >= n || y >= n {
        return Err(format!("tile {x},{y} out of range for zoom {zoom}"));
    }
    Ok(cache_root
        .join(zoom.to_string())
        .join(x.to_string())
        .join(format!("{y}.png")))
}

#[derive(Debug)]
pub struct TileFetch {
    pub url: String,
    pub path: PathBuf,
    pub bytes: Vec<u8>,
    pub cache_hit: bool,
}

/// Fetch a tile through the on-disk cache; `fetcher` runs only on a miss.
/// Writes via same-directory temp file + rename; empty responses are errors.
pub fn fetch_tile_cached<F>(
    template: &str,
    cache_root: &std::path::Path,
    zoom: u32,
    x: u32,
    y: u32,
    fetcher: F,
) -> Result<TileFetch, String>
where
    F: FnOnce(&str) -> Result<Vec<u8>, String>,
{
    let url = tile_url(template, zoom, x, y)?;
    let path = tile_cache_path(cache_root, zoom, x, y)?;
    if let Ok(bytes) = std::fs::read(&path)
        && !bytes.is_empty()
    {
        return Ok(TileFetch {
            url,
            path,
            bytes,
            cache_hit: true,
        });
    }
    let bytes = fetcher(&url)?;
    if bytes.is_empty() {
        return Err(format!("empty tile response from {url}"));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create {}: {}", parent.display(), e))?;
    }
    let file_name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "tile.png".to_string());
    let tmp = path.with_file_name(format!(".{}.tmp-{}", file_name, std::process::id()));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
    std::fs::rename(&tmp, &path).map_err(|e| format!("install {}: {}", path.display(), e))?;
    Ok(TileFetch {
        url,
        path,
        bytes,
        cache_hit: false,
    })
}

/// Inverse slippy projection: tile `(x, y)` at `zoom` -> NW-corner lat/lng.
pub fn tile_to_latlon(x: u32, y: u32, zoom: u32) -> (f64, f64) {
    tile_frac_to_latlon(x as f64, y as f64, zoom)
}

fn tile_frac_to_latlon(x: f64, y: f64, zoom: u32) -> (f64, f64) {
    let n = (1u32 << zoom) as f64;
    let lng = x / n * 360.0 - 180.0;
    let lat = (std::f64::consts::PI * (1.0 - 2.0 * y / n))
        .sinh()
        .atan()
        .to_degrees();
    (lat, lng)
}

/// Pan a map center by whole tiles (clamped to the valid tile range).
/// Returns the center of the target tile so repeated pans are reversible
/// and `latlon_to_tile` round-trips exactly.
pub fn pan_center(lat: f64, lng: f64, zoom: u32, dx: i32, dy: i32) -> (f64, f64) {
    let (cx, cy) = latlon_to_tile(lat, lng, zoom);
    let max = (1i64 << zoom.min(31)) - 1;
    let x = (cx as i64 + dx as i64).clamp(0, max) as u32;
    let y = (cy as i64 + dy as i64).clamp(0, max) as u32;
    tile_frac_to_latlon(x as f64 + 0.5, y as f64 + 0.5, zoom)
}

/// Tiles in a `cols`x`rows` viewport centered on a lat/lng (row-major,
/// clamped to the valid tile range at the chosen zoom).
pub fn viewport_tiles(
    center_lat: f64,
    center_lng: f64,
    zoom: u32,
    cols: u32,
    rows: u32,
) -> Result<Vec<(u32, u32)>, String> {
    if zoom > 22 {
        return Err(format!("invalid zoom: {zoom}"));
    }
    if cols == 0 || rows == 0 {
        return Ok(Vec::new());
    }
    let (cx, cy) = latlon_to_tile(center_lat, center_lng, zoom);
    let max = (1u32 << zoom) - 1;
    let mut tiles = Vec::with_capacity((cols * rows) as usize);
    for dy in 0..rows {
        for dx in 0..cols {
            let x = (cx as i64 - cols as i64 / 2 + dx as i64).clamp(0, max as i64) as u32;
            let y = (cy as i64 - rows as i64 / 2 + dy as i64).clamp(0, max as i64) as u32;
            tiles.push((x, y));
        }
    }
    Ok(tiles)
}

/// Project marker lat/lngs to slippy tiles at `zoom` (order preserved).
pub fn project_markers(markers: &[(f64, f64)], zoom: u32) -> Vec<(u32, u32)> {
    markers
        .iter()
        .map(|&(lat, lng)| latlon_to_tile(lat, lng, zoom))
        .collect()
}

/// Stateful map viewport (R3 interaction seam): center + zoom with
/// whole-tile pan and clamped zoom steps.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MapViewport {
    pub center_lat: f64,
    pub center_lng: f64,
    pub zoom: u32,
}

impl MapViewport {
    pub fn new(center_lat: f64, center_lng: f64, zoom: u32) -> Self {
        Self {
            center_lat,
            center_lng,
            zoom: zoom.min(22),
        }
    }

    pub fn pan_by_tiles(&mut self, dx: i32, dy: i32) {
        if dx == 0 && dy == 0 {
            return;
        }
        let (lat, lng) = pan_center(self.center_lat, self.center_lng, self.zoom, dx, dy);
        self.center_lat = lat;
        self.center_lng = lng;
    }

    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom + 1).min(22);
    }

    pub fn zoom_out(&mut self) {
        self.zoom = self.zoom.saturating_sub(1);
    }

    pub fn tiles(&self, cols: u32, rows: u32) -> Result<Vec<(u32, u32)>, String> {
        viewport_tiles(self.center_lat, self.center_lng, self.zoom, cols, rows)
    }

    pub fn center_tile(&self) -> (u32, u32) {
        latlon_to_tile(self.center_lat, self.center_lng, self.zoom)
    }
}

/// Grid-cell clustering of slippy tiles for map markers (R3).
/// Groups tiles by `(x/cell, y/cell)` and returns `(cell, count)` sorted by cell.
pub fn cluster_tiles(tiles: &[(u32, u32)], cell_size: u32) -> Vec<((u32, u32), usize)> {
    let cell = cell_size.max(1);
    let mut counts: std::collections::BTreeMap<(u32, u32), usize> = std::collections::BTreeMap::new();
    for &(x, y) in tiles {
        *counts.entry((x / cell, y / cell)).or_insert(0) += 1;
    }
    counts.into_iter().collect()
}

/// Media inspection result for R3 viewer/video proofs (format sniff only).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct MediaProbe {
    pub path: String,
    pub byte_len: u64,
    pub kind: String,
    pub detail: String,
}

/// Format probe used by viewer/video seams; never decodes pixels.
pub trait MediaProbeBackend {
    fn probe_media(&self, path: &std::path::Path) -> Result<MediaProbe, String>;
}

/// Read-only format sniffer: JPEG SOI/SOF dimensions, MP4 `ftyp` brand.
pub struct FormatSniffer;

impl MediaProbeBackend for FormatSniffer {
    fn probe_media(&self, path: &std::path::Path) -> Result<MediaProbe, String> {
        let bytes = std::fs::read(path)
            .map_err(|e| format!("read {}: {}", path.display(), e))?;
        let byte_len = bytes.len() as u64;
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if bytes.len() >= 2 && bytes[0] == 0xFF && bytes[1] == 0xD8 {
            let (w, h, bits, _components) = jpeg_sof(&bytes).unwrap_or((0, 0, 0, 0));
            let hdr = if bits > 8 {
                format!("+bits={bits}")
            } else {
                String::new()
            };
            let detail = match embedded_mp4_offset(&bytes) {
                Some(offset) => format!("{}x{}{}+motion@{}", w, h, hdr, offset),
                None => format!("{}x{}{}", w, h, hdr),
            };
            return Ok(MediaProbe {
                path: name,
                byte_len,
                kind: "jpeg".to_string(),
                detail,
            });
        }
        if let Some((w, h, bit_depth, color_type)) = png_header(&bytes) {
            return Ok(MediaProbe {
                path: name,
                byte_len,
                kind: "png".to_string(),
                detail: format!("{}x{}+bits={}+color={}", w, h, bit_depth, color_type),
            });
        }
        if bytes.len() >= 12 && &bytes[4..8] == b"ftyp" {
            let brand = String::from_utf8_lossy(&bytes[8..12]).into_owned();
            return Ok(MediaProbe {
                path: name,
                byte_len,
                kind: "mp4".to_string(),
                detail: brand,
            });
        }
        Ok(MediaProbe {
            path: name,
            byte_len,
            kind: "unknown".to_string(),
            detail: String::new(),
        })
    }
}

/// PNG IHDR fields: `(width, height, bit_depth, color_type)` (no pixel decode).
pub fn png_header(bytes: &[u8]) -> Option<(u32, u32, u8, u8)> {
    const SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 26 || &bytes[0..8] != SIG || &bytes[12..16] != b"IHDR" {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    Some((width, height, bytes[24], bytes[25]))
}

/// Linear 10-bit (0..1023) → SDR 8-bit tone-map helper for HDR render path.
pub fn tone_map_10bit(sample: u16) -> u8 {
    let clamped = sample.min(1023) as u32;
    ((clamped * 255 + 511) / 1023) as u8
}

/// Convert little-endian RGB48 (16-bit/channel) frames to RGB8 via
/// top-10-bit extraction + `tone_map_10bit`; trailing partial pixel dropped.
pub fn tone_map_rgb48le(raw: &[u8]) -> Vec<u8> {
    raw.as_chunks::<6>()
        .0
        .iter()
        .flat_map(|px| {
            let r = u16::from_le_bytes([px[0], px[1]]) >> 6;
            let g = u16::from_le_bytes([px[2], px[3]]) >> 6;
            let b = u16::from_le_bytes([px[4], px[5]]) >> 6;
            [
                tone_map_10bit(r),
                tone_map_10bit(g),
                tone_map_10bit(b),
            ]
        })
        .collect()
}

/// Offset of an embedded MP4 (`ftyp` box) appended after JPEG EOI, used by
/// Motion Photo files. Returns `None` for plain JPEGs.
pub fn embedded_mp4_offset(bytes: &[u8]) -> Option<usize> {
    if bytes.len() < 2 || bytes[0] != 0xFF || bytes[1] != 0xD8 {
        return None;
    }
    let eoi = bytes
        .windows(2)
        .position(|pair| pair == [0xFF, 0xD9])
        .map(|pos| pos + 2)?;
    let start = eoi;
    if start + 8 <= bytes.len() && &bytes[start + 4..start + 8] == b"ftyp" {
        return Some(start);
    }
    bytes[start..]
        .windows(4)
        .position(|quad| quad == b"ftyp")
        .map(|pos| start + pos - 4)
        .filter(|offset| *offset >= start)
}

/// Slice of the embedded MP4 in a Motion Photo JPEG, if present.
pub fn embedded_mp4(bytes: &[u8]) -> Option<&[u8]> {
    embedded_mp4_offset(bytes).map(|offset| &bytes[offset..])
}

/// SOF fields: `(width, height, bits_per_sample, components)`; never decodes pixels.
pub fn jpeg_sof(bytes: &[u8]) -> Option<(u32, u32, u8, u8)> {
    let mut i = 2usize;
    while i + 8 < bytes.len() {
        if bytes[i] != 0xFF {
            i += 1;
            continue;
        }
        let marker = bytes[i + 1];
        if marker == 0xD9 {
            break;
        }
        if (0xC0..=0xCF).contains(&marker) && ![0xC4, 0xC8, 0xCC].contains(&marker) {
            let bits = bytes[i + 4];
            let h = u16::from_be_bytes([bytes[i + 5], bytes[i + 6]]) as u32;
            let w = u16::from_be_bytes([bytes[i + 7], bytes[i + 8]]) as u32;
            let components = bytes.get(i + 9).copied().unwrap_or(0);
            return Some((w, h, bits, components));
        }
        if i + 3 >= bytes.len() {
            break;
        }
        let len = u16::from_be_bytes([bytes[i + 2], bytes[i + 3]]) as usize;
        if len < 2 {
            break;
        }
        i += 2 + len;
    }
    None
}

/// Safe single-file rename preview result (R4 destructive-op seam).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct RenamePreview {
    pub from: String,
    pub to: String,
    pub would_overwrite: bool,
}

/// File operations backend (dry-run preview + safe single-file copy).
pub trait FileOpsBackend {
    fn preview_rename(
        &self,
        from: &std::path::Path,
        new_name: &str,
    ) -> Result<RenamePreview, String>;
    fn copy_no_overwrite(
        &self,
        from: &std::path::Path,
        to: &std::path::Path,
    ) -> Result<u64, String>;
    fn preview_batch_rename(
        &self,
        items: &[(std::path::PathBuf, String)],
    ) -> Result<Vec<RenamePreview>, String>;
    /// Apply a single rename without overwriting an existing destination.
    fn rename_no_overwrite(
        &self,
        from: &std::path::Path,
        new_name: &str,
    ) -> Result<String, String>;
}

/// Filesystem-backed rename preview: rejects path separators / traversal,
/// reports whether the target already exists. Never mutates.
pub struct FsFileOps;

impl FileOpsBackend for FsFileOps {
    fn preview_batch_rename(
        &self,
        items: &[(std::path::PathBuf, String)],
    ) -> Result<Vec<RenamePreview>, String> {
        let mut previews = Vec::with_capacity(items.len());
        let mut seen: Vec<String> = Vec::with_capacity(items.len());
        for (from, new_name) in items {
            let mut preview = self.preview_rename(from, new_name)?;
            let target = preview.to.clone();
            if seen.contains(&target) {
                preview.would_overwrite = true;
            }
            seen.push(target);
            previews.push(preview);
        }
        Ok(previews)
    }

    fn copy_no_overwrite(
        &self,
        from: &std::path::Path,
        to: &std::path::Path,
    ) -> Result<u64, String> {
        if to.exists() {
            return Err(format!("destination exists: {}", to.display()));
        }
        if let Some(parent) = to.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {}", parent.display(), e))?;
        }
        let file_name = to
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string());
        let tmp = to.with_file_name(format!(".{}.tmp-{}", file_name, std::process::id()));
        let copied = std::fs::copy(from, &tmp)
            .map_err(|e| format!("copy {} -> {}: {}", from.display(), tmp.display(), e));
        let copied = match copied {
            Ok(copied) => copied,
            Err(error) => {
                let _ = std::fs::remove_file(&tmp);
                return Err(error);
            }
        };
        if let Err(error) = std::fs::rename(&tmp, to) {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("install {}: {}", to.display(), error));
        }
        Ok(copied)
    }

    fn rename_no_overwrite(
        &self,
        from: &std::path::Path,
        new_name: &str,
    ) -> Result<String, String> {
        let preview = self.preview_rename(from, new_name)?;
        let target = std::path::PathBuf::from(&preview.to);
        if preview.would_overwrite {
            return Err(format!("destination exists: {}", target.display()));
        }
        if !from.exists() {
            return Err(format!("source not found: {}", from.display()));
        }
        std::fs::rename(from, &target)
            .map_err(|e| format!("rename {} -> {}: {}", from.display(), target.display(), e))?;
        Ok(preview.to)
    }

    fn preview_rename(
        &self,
        from: &std::path::Path,
        new_name: &str,
    ) -> Result<RenamePreview, String> {
        if new_name.is_empty()
            || new_name.contains('/')
            || new_name.contains('\\')
            || new_name == "."
            || new_name == ".."
        {
            return Err(format!("invalid rename target: {new_name}"));
        }
        let target = from
            .parent()
            .map(|parent| parent.join(new_name))
            .unwrap_or_else(|| std::path::PathBuf::from(new_name));
        Ok(RenamePreview {
            from: from.to_string_lossy().into_owned(),
            to: target.to_string_lossy().into_owned(),
            would_overwrite: target.exists(),
        })
    }
}

/// Declarative image-edit plan (R5 editor seam; no pixel mutation).
#[derive(Debug, Default, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct EditPlan {
    pub rotate_degrees: i32,
    pub flip_horizontal: bool,
    pub flip_vertical: bool,
    pub crop: Option<[u32; 4]>,
}

/// Pure edit-plan normalization for the editor seam.
pub trait EditPlanBackend {
    fn normalize_edit(&self, plan: &EditPlan) -> Result<EditPlan, String>;
}

/// Normalizes rotation into `[0, 360)` and validates crop rectangles.
pub struct BasicEditor;

impl EditPlanBackend for BasicEditor {
    fn normalize_edit(&self, plan: &EditPlan) -> Result<EditPlan, String> {
        let rotate_degrees = plan.rotate_degrees.rem_euclid(360);
        if let Some([_x, _y, w, h]) = plan.crop
            && (w == 0 || h == 0)
        {
            return Err("invalid crop: zero width/height".to_string());
        }
        Ok(EditPlan {
            rotate_degrees,
            flip_horizontal: plan.flip_horizontal,
            flip_vertical: plan.flip_vertical,
            crop: plan.crop,
        })
    }
}

/// One release asset descriptor for the `gh release` manifest (R6).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseAsset {
    pub name: String,
    pub platform: String,
    pub size_bytes: u64,
}

/// Ordered release asset list (builds the `gh release` upload manifest).
pub trait ReleaseManifestBackend {
    fn release_assets(&self) -> Vec<ReleaseAsset>;
}

/// Static `gh release` manifest: one asset per target.
pub struct StaticReleaseManifest {
    assets: Vec<ReleaseAsset>,
}

impl StaticReleaseManifest {
    pub fn new(assets: Vec<ReleaseAsset>) -> Self {
        Self { assets }
    }

    /// Current lap-rune release targets (Tauri reference bundles until the
    /// Rune bundle replaces them; no notarization per owner decision).
    pub fn lap_rune_v1() -> Self {
        Self::new(vec![
            ReleaseAsset {
                name: "LapRune-macOS-arm64.dmg".to_string(),
                platform: "macos-aarch64".to_string(),
                size_bytes: 0,
            },
            ReleaseAsset {
                name: "LapRune-macOS-x64.dmg".to_string(),
                platform: "macos-x86_64".to_string(),
                size_bytes: 0,
            },
            ReleaseAsset {
                name: "LapRune-Windows-arm64.msi".to_string(),
                platform: "windows-aarch64".to_string(),
                size_bytes: 0,
            },
            ReleaseAsset {
                name: "LapRune-Windows-x64.msi".to_string(),
                platform: "windows-x86_64".to_string(),
                size_bytes: 0,
            },
            ReleaseAsset {
                name: "LapRune-Linux-arm64.deb".to_string(),
                platform: "linux-aarch64".to_string(),
                size_bytes: 0,
            },
            ReleaseAsset {
                name: "LapRune-Linux-x64.deb".to_string(),
                platform: "linux-x86_64".to_string(),
                size_bytes: 0,
            },
        ])
    }
}

impl ReleaseManifestBackend for StaticReleaseManifest {
    fn release_assets(&self) -> Vec<ReleaseAsset> {
        self.assets.clone()
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FolderRecord {
    pub id: i64,
    pub album_id: i64,
    pub name: String,
    pub path: String,
    pub file_count: Option<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SidebarFolderRow {
    pub id: i64,
    pub name: String,
    pub depth: usize,
    pub count: i64,
    pub created_at: Option<i64>,
    pub modified_at: Option<i64>,
}

/// Lap-like nested folder rows for one album: path depth relative to album root, direct file counts,
/// capped to top levels so the sidebar remains readable; read-only.
pub fn sidebar_folder_rows(db_path: &std::path::Path, album_id: i64, max_depth: usize, limit: usize) -> Result<Vec<SidebarFolderRow>, String> {
    let conn = read_only_conn(db_path)?;
    let base: String = conn
        .query_row("SELECT COALESCE(path, '') FROM albums WHERE id = ?1", [album_id], |r| r.get(0))
        .unwrap_or_default();
    let base = base.trim_end_matches('/').to_string();
    let mut stmt = conn.prepare(
        "SELECT f.id, f.name, f.path, (SELECT COUNT(*) FROM afiles a WHERE a.folder_id = f.id), f.created_at, f.modified_at \
         FROM afolders f WHERE f.album_id = ?1 ORDER BY f.path COLLATE NOCASE",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([album_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?, r.get::<_, Option<i64>>(4)?, r.get::<_, Option<i64>>(5)?)))
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for row in rows {
        let (id, name, path, count, created_at, modified_at) = row.map_err(|e| e.to_string())?;
        let rel = if !base.is_empty() && path.starts_with(&base) {
            path[base.len()..].trim_matches('/')
        } else {
            path.trim_matches('/')
        };
        let depth = rel.split('/').filter(|s| !s.is_empty()).count().saturating_sub(1);
        if depth <= max_depth {
            out.push(SidebarFolderRow { id, name, depth, count, created_at, modified_at });
            if limit > 0 && out.len() >= limit { break; }
        }
    }
    Ok(out)
}

/// Folder subtree for `show_subfolder_files`: the folder itself plus every folder of the same
/// album whose path is under it (path prefix). Read-only.
pub fn folder_subtree_ids(db_path: &std::path::Path, album_id: i64, folder_id: i64) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let base: Option<String> = conn.query_row("SELECT path FROM afolders WHERE id = ?1", [folder_id], |r| r.get(0)).ok();
    let Some(base) = base else { return Ok(vec![folder_id]); };
    let base = base.trim_end_matches('/').to_string();
    let prefix = format!("{base}/");
    let mut stmt = conn.prepare("SELECT id, path FROM afolders WHERE album_id = ?1").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([album_id], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(|e| e.to_string())?;
    let mut ids = Vec::new();
    for row in rows {
        let (id, path) = row.map_err(|e| e.to_string())?;
        let path = path.trim_end_matches('/');
        if id == folder_id || path == base || path.starts_with(&prefix) {
            ids.push(id);
        }
    }
    if !ids.contains(&folder_id) { ids.push(folder_id); }
    Ok(ids)
}

/// Folder tree read backend (R2 navigation pane).
pub trait FolderQueryBackend {
    fn list_folders(&self, album_id: i64) -> Result<Vec<FolderRecord>, String>;
}

/// Read-only folder list over rusqlite; reports zeroes when `afolders` is absent.
pub struct SqliteFolderQuery {
    db_path: PathBuf,
}

impl SqliteFolderQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl FolderQueryBackend for SqliteFolderQuery {
    fn list_folders(&self, album_id: i64) -> Result<Vec<FolderRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, album_id, name, path FROM afolders WHERE album_id=?1 ORDER BY path ASC",
            )
            .map_err(|e| format!("prepare folder query: {}", e))?;
        let rows = stmt
            .query_map(rusqlite::params![album_id], |row| {
                Ok(FolderRecord {
                    id: row.get(0)?,
                    album_id: row.get(1)?,
                    name: row.get(2)?,
                    path: row.get(3)?,
                    file_count: None,
                })
            })
            .map_err(|e| format!("run folder query: {}", e))?;
        let mut folders = Vec::new();
        for folder in rows {
            folders.push(folder.map_err(|e| format!("read folder row: {}", e))?);
        }
        Ok(folders)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CollectionRecord {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

/// Collections read backend (R2 navigation pane).
pub trait CollectionQueryBackend {
    fn list_collections(&self) -> Result<Vec<CollectionRecord>, String>;
}

/// Read-only collections list with member counts (0 when tables are absent).
pub struct SqliteCollectionQuery {
    db_path: PathBuf,
}

impl SqliteCollectionQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl CollectionQueryBackend for SqliteCollectionQuery {
    fn list_collections(&self) -> Result<Vec<CollectionRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        if !table_exists(&conn, "acollections")? {
            return Ok(Vec::new());
        }
        let has_files = table_exists(&conn, "acollections_files")?;
        let count_expr = if has_files {
            "(SELECT COUNT(*) FROM acollections_files cf WHERE cf.collection_id = c.id)"
        } else {
            "0"
        };
        let sql = format!(
            "SELECT c.id, c.name, {count_expr} FROM acollections c ORDER BY c.sort_order ASC, c.id ASC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare collection query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(CollectionRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    count: row.get(2)?,
                })
            })
            .map_err(|e| format!("run collection query: {}", e))?;
        let mut collections = Vec::new();
        for collection in rows {
            collections.push(collection.map_err(|e| format!("read collection row: {}", e))?);
        }
        Ok(collections)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct TagRecord {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

/// Tags read backend (R2 navigation pane).
pub trait TagQueryBackend {
    fn list_tags(&self) -> Result<Vec<TagRecord>, String>;
}

/// Read-only tags list with file counts (0 when tables are absent).
pub struct SqliteTagQuery {
    db_path: PathBuf,
}

impl SqliteTagQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl TagQueryBackend for SqliteTagQuery {
    fn list_tags(&self) -> Result<Vec<TagRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        if !table_exists(&conn, "atags")? {
            return Ok(Vec::new());
        }
        let has_links = table_exists(&conn, "afile_tags")?;
        let count_expr = if has_links {
            "(SELECT COUNT(*) FROM afile_tags ft WHERE ft.tag_id = t.id)"
        } else {
            "0"
        };
        let sql = format!(
            "SELECT t.id, t.name, {count_expr} FROM atags t ORDER BY t.name ASC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare tag query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(TagRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    count: row.get(2)?,
                })
            })
            .map_err(|e| format!("run tag query: {}", e))?;
        let mut tags = Vec::new();
        for tag in rows {
            tags.push(tag.map_err(|e| format!("read tag row: {}", e))?);
        }
        Ok(tags)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PersonRecord {
    pub id: i64,
    pub name: String,
    pub count: i64,
}

/// People read backend (R2 navigation pane).
pub trait PersonQueryBackend {
    fn list_people(&self) -> Result<Vec<PersonRecord>, String>;
}

fn table_has_column(
    conn: &rusqlite::Connection,
    table: &str,
    column: &str,
) -> Result<bool, String> {
    let mut stmt = conn
        .prepare(&format!("PRAGMA table_info({table})"))
        .map_err(|e| format!("inspect {table}: {}", e))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|e| format!("inspect {table} columns: {}", e))?;
    for name in rows {
        if name.map_err(|e| e.to_string())? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Read-only people list with face counts (0 when tables are absent).
pub struct SqlitePersonQuery {
    db_path: PathBuf,
}

impl SqlitePersonQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl PersonQueryBackend for SqlitePersonQuery {
    fn list_people(&self) -> Result<Vec<PersonRecord>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        if !table_exists(&conn, "persons")? {
            return Ok(Vec::new());
        }
        let count_expr = if table_exists(&conn, "faces")?
            && table_has_column(&conn, "faces", "person_id")?
        {
            "(SELECT COUNT(*) FROM faces f WHERE f.person_id = p.id)"
        } else {
            "0"
        };
        let sql = format!(
            "SELECT p.id, COALESCE(p.name,''), {count_expr} FROM persons p ORDER BY p.name ASC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare person query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(PersonRecord {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    count: row.get(2)?,
                })
            })
            .map_err(|e| format!("run person query: {}", e))?;
        let mut people = Vec::new();
        for person in rows {
            people.push(person.map_err(|e| format!("read person row: {}", e))?);
        }
        Ok(people)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct CalendarMonth {
    pub ym: String,
    pub count: i64,
}

/// Calendar months read backend (R2 navigation pane).
pub trait CalendarQueryBackend {
    fn list_calendar_months(&self) -> Result<Vec<CalendarMonth>, String>;
}

/// Read-only capture-month histogram over `afiles.taken_date`.
pub struct SqliteCalendarQuery {
    db_path: PathBuf,
}

impl SqliteCalendarQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl CalendarQueryBackend for SqliteCalendarQuery {
    fn list_calendar_months(&self) -> Result<Vec<CalendarMonth>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        if !table_exists(&conn, "afiles")? || !table_has_column(&conn, "afiles", "taken_date")? {
            return Ok(Vec::new());
        }
        let mut stmt = conn
            .prepare(
                "SELECT strftime('%Y-%m', taken_date, 'unixepoch') AS ym, COUNT(*) \
                 FROM afiles WHERE taken_date IS NOT NULL AND taken_date>0 \
                 GROUP BY ym ORDER BY ym ASC",
            )
            .map_err(|e| format!("prepare calendar query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(CalendarMonth {
                    ym: row.get(0)?,
                    count: row.get(1)?,
                })
            })
            .map_err(|e| format!("run calendar query: {}", e))?;
        let mut months = Vec::new();
        for month in rows {
            months.push(month.map_err(|e| format!("read calendar row: {}", e))?);
        }
        Ok(months)
    }
}

/// Viewer playback timeline state (R3 controls seam; pure, no media I/O).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct PlaybackState {
    pub duration_ms: u64,
    pub position_ms: u64,
    pub playing: bool,
}

impl PlaybackState {
    pub fn new(duration_ms: u64) -> Self {
        Self {
            duration_ms,
            position_ms: 0,
            playing: false,
        }
    }

    pub fn play(&mut self) {
        self.playing = true;
    }

    pub fn pause(&mut self) {
        self.playing = false;
    }

    pub fn toggle(&mut self) {
        self.playing = !self.playing;
    }

    pub fn seek_ms(&mut self, position_ms: u64) {
        self.position_ms = position_ms.min(self.duration_ms);
    }

    pub fn seek_fraction(&mut self, fraction: f64) {
        let clamped = fraction.clamp(0.0, 1.0);
        self.position_ms = (self.duration_ms as f64 * clamped).round() as u64;
    }

    pub fn advance(&mut self, elapsed_ms: u64) {
        if !self.playing {
            return;
        }
        self.position_ms = self.position_ms.saturating_add(elapsed_ms);
        if self.position_ms >= self.duration_ms {
            self.position_ms = self.duration_ms;
            self.playing = false;
        }
    }

    pub fn skip_forward(&mut self, delta_ms: u64) {
        self.seek_ms(self.position_ms.saturating_add(delta_ms));
    }

    pub fn skip_back(&mut self, delta_ms: u64) {
        self.seek_ms(self.position_ms.saturating_sub(delta_ms));
    }

    pub fn restart(&mut self) {
        self.position_ms = 0;
    }

    pub fn progress(&self) -> f64 {
        if self.duration_ms == 0 {
            0.0
        } else {
            self.position_ms as f64 / self.duration_ms as f64
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LivePair {
    pub image_id: i64,
    pub video_id: i64,
    pub content_id: Option<String>,
}

/// Live Photo pairing read backend (R3): still image -> paired MOV.
pub trait LivePhotoBackend {
    fn live_photo_pairs(&self) -> Result<Vec<LivePair>, String>;
}

/// Read-only Live Photo pairs from `afiles.live_photo_video_id`.
pub struct SqliteLivePhotoQuery {
    db_path: PathBuf,
}

impl SqliteLivePhotoQuery {
    pub fn new(db_path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: db_path.into(),
        }
    }
}

impl LivePhotoBackend for SqliteLivePhotoQuery {
    fn live_photo_pairs(&self) -> Result<Vec<LivePair>, String> {
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY
            | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX;
        let conn = rusqlite::Connection::open_with_flags(&self.db_path, flags)
            .map_err(|e| format!("open read-only {}: {}", self.db_path.display(), e))?;
        if !table_exists(&conn, "afiles")?
            || !table_has_column(&conn, "afiles", "live_photo_video_id")?
        {
            return Ok(Vec::new());
        }
        let cid_expr = if table_has_column(&conn, "afiles", "content_identifier")? {
            "content_identifier"
        } else {
            "NULL"
        };
        let sql = format!(
            "SELECT id, live_photo_video_id, {cid_expr} FROM afiles \
             WHERE live_photo_video_id IS NOT NULL ORDER BY id ASC"
        );
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare live-photo query: {}", e))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(LivePair {
                    image_id: row.get(0)?,
                    video_id: row.get(1)?,
                    content_id: row.get(2)?,
                })
            })
            .map_err(|e| format!("run live-photo query: {}", e))?;
        let mut pairs = Vec::new();
        for pair in rows {
            pairs.push(pair.map_err(|e| format!("read live-photo row: {}", e))?);
        }
        Ok(pairs)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenameConflictPolicy {
    Skip,
    Reject,
    Suffix,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BatchRenameOutcome {
    pub file_id: i64,
    pub from: String,
    pub to: Option<String>,
    pub skipped: bool,
}

/// Apply batch rename across filesystem + sidecars + `afiles.name`.
/// `Reject` validates everything first and returns Err without changes.
pub fn apply_batch_rename(
    db_path: &std::path::Path,
    items: &[(i64, PathBuf, String)],
    policy: RenameConflictPolicy,
) -> Result<Vec<BatchRenameOutcome>, String> {
    if items.is_empty() {
        return Ok(Vec::new());
    }
    let ops = FsFileOps;
    let mut planned: Vec<(i64, PathBuf, PathBuf, bool)> = Vec::with_capacity(items.len());
    let mut reserved: Vec<PathBuf> = Vec::new();
    for (file_id, from, new_name) in items {
        let preview = ops.preview_rename(from, new_name)?;
        let mut target = PathBuf::from(&preview.to);
        let mut skipped = false;
        let conflict = preview.would_overwrite || reserved.contains(&target);
        match (conflict, policy) {
            (false, _) => {}
            (true, RenameConflictPolicy::Reject) => {
                return Err(format!("rename conflict: {}", target.display()));
            }
            (true, RenameConflictPolicy::Skip) => {
                skipped = true;
            }
            (true, RenameConflictPolicy::Suffix) => {
                let parent = target
                    .parent()
                    .map(|p| p.to_path_buf())
                    .unwrap_or_default();
                let stem = target
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".to_string());
                let ext = target
                    .extension()
                    .map(|s| s.to_string_lossy().into_owned());
                let mut index = 1usize;
                loop {
                    let candidate_name = match &ext {
                        Some(ext) => format!("{stem} ({index}).{ext}"),
                        None => format!("{stem} ({index})"),
                    };
                    let candidate = parent.join(candidate_name);
                    if !candidate.exists() && !reserved.contains(&candidate) {
                        target = candidate;
                        break;
                    }
                    index += 1;
                }
            }
        }
        if !skipped {
            reserved.push(target.clone());
        }
        planned.push((*file_id, from.clone(), target, skipped));
    }
    for (_, from, target, skipped) in &planned {
        if !skipped {
            fs_mutation_guard(from)?;
            fs_mutation_guard(target)?;
        }
    }
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("begin rename tx: {e}"))?;
    let mut outcomes = Vec::with_capacity(planned.len());
    for (file_id, from, target, skipped) in planned {
        if skipped {
            outcomes.push(BatchRenameOutcome {
                file_id,
                from: from.to_string_lossy().into_owned(),
                to: None,
                skipped: true,
            });
            continue;
        }
        if target.exists() {
            return Err(format!("rename conflict: {}", target.display()));
        }
        std::fs::rename(&from, &target)
            .map_err(|e| format!("rename {} -> {}: {}", from.display(), target.display(), e))?;
        if let Some(from_sidecar) = XmpSidecar::read_path(&from) {
            // Preserve the source sidecar's naming style: file-specific
            // `a.jpg.xmp` stays file-specific, legacy stem-only `a.xmp` stays
            // stem-only for the renamed image.
            let to_sidecar = if from_sidecar == from.with_extension("xmp")
                && from_sidecar != XmpSidecar::path_for(&from)
            {
                target.with_extension("xmp")
            } else {
                XmpSidecar::path_for(&target)
            };
            std::fs::rename(&from_sidecar, &to_sidecar).map_err(|e| {
                let _ = std::fs::rename(&target, &from);
                format!("rename sidecar {}: {}", from_sidecar.display(), e)
            })?;
        }
        let new_name = target
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        if let Err(error) = tx.execute(
            "UPDATE afiles SET name = ?1 WHERE id = ?2",
            rusqlite::params![new_name, file_id],
        ) {
            let _ = std::fs::rename(&target, &from);
            return Err(format!("update file {file_id} name: {error}"));
        }
        outcomes.push(BatchRenameOutcome {
            file_id,
            from: from.to_string_lossy().into_owned(),
            to: Some(target.to_string_lossy().into_owned()),
            skipped: false,
        });
    }
    tx.commit().map_err(|e| format!("commit rename tx: {e}"))?;
    Ok(outcomes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportMode {
    Copy,
    Move,
}

/// What to do when the destination already holds different bytes under the same name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportConflictPolicy {
    /// Skip the source (reported as `skipped_duplicate`, source untouched).
    Skip,
    /// Replace the existing destination file.
    Overwrite,
    /// Write the source under a ` (n)` suffix, leaving the existing file untouched.
    KeepBoth,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportOutcome {
    pub source: String,
    pub dest: String,
    pub skipped_duplicate: bool,
}

fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = y + i64::from(m <= 2);
    (y as i32, m as u32, d as u32)
}

/// `YYYY-MM-DD`/date folder components from Unix seconds (UTC).
pub fn date_folder_for_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}/{m:02}/{d:02}")
}

/// Import files into date-organized folders under `dest_root`.
/// Identical existing destination bytes are skipped; different-content name
/// collisions get a ` (n)` suffix so existing files stay untouched.
pub fn import_and_organize(
    sources: &[PathBuf],
    dest_root: &std::path::Path,
    mode: ImportMode,
) -> Result<Vec<ImportOutcome>, String> {
    import_and_organize_with(sources, dest_root, mode, ImportConflictPolicy::KeepBoth)
}

/// `import_and_organize` with an explicit name-collision policy (Lap conflict choices).
pub fn import_and_organize_with(
    sources: &[PathBuf],
    dest_root: &std::path::Path,
    mode: ImportMode,
    conflict: ImportConflictPolicy,
) -> Result<Vec<ImportOutcome>, String> {
    fs_mutation_guard(dest_root)?;
    let mut outcomes = Vec::with_capacity(sources.len());
    for src in sources {
        if !src.is_file() {
            return Err(format!("source not found: {}", src.display()));
        }
        let modified = std::fs::metadata(src)
            .and_then(|meta| meta.modified())
            .map_err(|e| format!("metadata {}: {}", src.display(), e))?;
        let secs = modified
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let dir = dest_root.join(date_folder_for_unix(secs));
        fs_mutation_guard(&dir)?;
        std::fs::create_dir_all(&dir)
            .map_err(|e| format!("create {}: {}", dir.display(), e))?;
        let file_name = src
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string());
        let src_bytes = std::fs::read(src)
            .map_err(|e| format!("read {}: {}", src.display(), e))?;
        let mut target = dir.join(&file_name);
        let mut skipped_duplicate = false;
        if target.exists() {
            let existing = std::fs::read(&target)
                .map_err(|e| format!("read {}: {}", target.display(), e))?;
            if existing == src_bytes {
                skipped_duplicate = true;
            } else if conflict == ImportConflictPolicy::Skip {
                outcomes.push(ImportOutcome {
                    source: src.to_string_lossy().into_owned(),
                    dest: target.to_string_lossy().into_owned(),
                    skipped_duplicate: true,
                });
                continue;
            } else if conflict == ImportConflictPolicy::KeepBoth {
                let stem = target
                    .file_stem()
                    .map(|s| s.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".to_string());
                let ext = target
                    .extension()
                    .map(|s| s.to_string_lossy().into_owned());
                let mut index = 1usize;
                loop {
                    let candidate_name = match &ext {
                        Some(ext) => format!("{stem} ({index}).{ext}"),
                        None => format!("{stem} ({index})"),
                    };
                    let candidate = dir.join(candidate_name);
                    if !candidate.exists() {
                        target = candidate;
                        break;
                    }
                    index += 1;
                }
            }
        }
        if !skipped_duplicate {
            let tmp = target.with_file_name(format!(
                ".{}.tmp-{}",
                target
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".to_string()),
                std::process::id()
            ));
            std::fs::write(&tmp, &src_bytes)
                .map_err(|e| format!("write {}: {}", tmp.display(), e))?;
            std::fs::rename(&tmp, &target)
                .map_err(|e| format!("install {}: {}", target.display(), e))?;
            if mode == ImportMode::Move {
                std::fs::remove_file(src)
                    .map_err(|e| format!("remove source {}: {}", src.display(), e))?;
            }
        }
        outcomes.push(ImportOutcome {
            source: src.to_string_lossy().into_owned(),
            dest: target.to_string_lossy().into_owned(),
            skipped_duplicate,
        });
    }
    Ok(outcomes)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BackupStats {
    pub db_bytes: u64,
    pub cache_files: u64,
    pub cache_bytes: u64,
}

fn copy_tree_files(
    src_dir: &std::path::Path,
    dest_dir: &std::path::Path,
    skip_existing: bool,
) -> Result<(u64, u64), String> {
    if !src_dir.exists() {
        return Ok((0, 0));
    }
    let mut files = 0u64;
    let mut bytes = 0u64;
    let mut stack = vec![src_dir.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in std::fs::read_dir(&dir)
            .map_err(|e| format!("read dir {}: {}", dir.display(), e))?
        {
            let entry = entry.map_err(|e| format!("dir entry: {e}"))?;
            let path = entry.path();
            let rel = path
                .strip_prefix(src_dir)
                .map_err(|e| format!("strip prefix: {e}"))?;
            let target = dest_dir.join(rel);
            let ty = entry.file_type().map_err(|e| format!("file type: {e}"))?;
            if ty.is_dir() {
                std::fs::create_dir_all(&target)
                    .map_err(|e| format!("create {}: {}", target.display(), e))?;
                stack.push(path);
            } else if ty.is_file() {
                if skip_existing && target.exists() {
                    continue;
                }
                if let Some(parent) = target.parent() {
                    std::fs::create_dir_all(parent)
                        .map_err(|e| format!("create {}: {}", parent.display(), e))?;
                }
                let copied = std::fs::copy(&path, &target)
                    .map_err(|e| format!("copy {} -> {}: {}", path.display(), target.display(), e))?;
                files += 1;
                bytes += copied;
            }
        }
    }
    Ok((files, bytes))
}

/// Snapshot a library DB (read-only source via SQLite backup) + thumbnail cache
/// into a new backup dir. Refuses an existing destination DB.
pub fn backup_library(
    db_path: &std::path::Path,
    thumb_cache_root: &std::path::Path,
    dest_dir: &std::path::Path,
) -> Result<BackupStats, String> {
    let dest_db = dest_dir.join("library.db");
    if dest_db.exists() {
        return Err(format!("backup destination exists: {}", dest_db.display()));
    }
    fs_mutation_guard(dest_dir)?;
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("create {}: {}", dest_dir.display(), e))?;
    let src = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open source {}: {}", db_path.display(), e))?;
    let mut dst = rusqlite::Connection::open(&dest_db)
        .map_err(|e| format!("create backup {}: {}", dest_db.display(), e))?;
    {
        let backup = rusqlite::backup::Backup::new(&src, &mut dst)
            .map_err(|e| format!("backup init: {e}"))?;
        backup
            .run_to_completion(256, std::time::Duration::from_millis(0), None)
            .map_err(|e| format!("backup run: {e}"))?;
    }
    drop(dst);
    let db_bytes = std::fs::metadata(&dest_db).map(|m| m.len()).unwrap_or(0);
    let (cache_files, cache_bytes) = copy_tree_files(
        thumb_cache_root,
        &dest_dir.join("thumbnails"),
        false,
    )?;
    Ok(BackupStats {
        db_bytes,
        cache_files,
        cache_bytes,
    })
}

/// Restore a backup into new DB/thumb locations; refuses existing targets.
pub fn restore_library(
    backup_dir: &std::path::Path,
    dest_db: &std::path::Path,
    dest_thumb_root: &std::path::Path,
) -> Result<BackupStats, String> {
    fs_mutation_guard(dest_db)?;
    fs_mutation_guard(dest_thumb_root)?;
    let src_db = backup_dir.join("library.db");
    if !src_db.is_file() {
        return Err(format!("backup missing: {}", src_db.display()));
    }
    if dest_db.exists() {
        return Err(format!("restore destination exists: {}", dest_db.display()));
    }
    if let Some(parent) = dest_db.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create {}: {}", parent.display(), e))?;
    }
    let tmp = dest_db.with_extension("db.restore-tmp");
    let _ = std::fs::remove_file(&tmp);
    std::fs::copy(&src_db, &tmp)
        .map_err(|e| format!("copy backup {}: {}", src_db.display(), e))?;
    let check = rusqlite::Connection::open_with_flags(
        &tmp,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open backup {}: {}", tmp.display(), e))?;
    let version: i64 = check
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("read backup version: {e}"))?;
    if version > 28 {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("backup schema too new: {version}"));
    }
    drop(check);
    std::fs::rename(&tmp, dest_db)
        .map_err(|e| format!("install restore {}: {}", dest_db.display(), e))?;
    let (cache_files, cache_bytes) =
        copy_tree_files(&backup_dir.join("thumbnails"), dest_thumb_root, true)?;
    let db_bytes = std::fs::metadata(dest_db).map(|m| m.len()).unwrap_or(0);
    Ok(BackupStats {
        db_bytes,
        cache_files,
        cache_bytes,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteDecision {
    Cancel,
    Trash,
    Permanent { confirmed: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DeleteOutcome {
    pub cancelled: bool,
    pub deleted: Vec<String>,
}

/// Delete primary files + companion group (RAW/HEIC/Live sidecars) with an
/// explicit decision seam. Trash failure never falls back to permanent delete;
/// DB rows are removed only after all file operations succeed.
pub fn delete_group<F>(
    db_path: &std::path::Path,
    primaries: &[(i64, PathBuf)],
    companions: &[PathBuf],
    decision: DeleteDecision,
    trash: F,
) -> Result<DeleteOutcome, String>
where
    F: Fn(&std::path::Path) -> Result<(), String>,
{
    if decision == DeleteDecision::Cancel {
        return Ok(DeleteOutcome {
            cancelled: true,
            deleted: Vec::new(),
        });
    }
    if matches!(decision, DeleteDecision::Permanent { confirmed: false }) {
        return Err("permanent delete requires explicit confirmation".to_string());
    }
    let mut paths: Vec<PathBuf> = primaries.iter().map(|(_, path)| path.clone()).collect();
    paths.extend(companions.iter().cloned());
    let mut deleted = Vec::new();
    for path in &paths {
        fs_mutation_guard(path)?;
        if !path.exists() {
            continue;
        }
        match decision {
            DeleteDecision::Trash => trash(path)
                .map_err(|e| format!("trash {}: {e}", path.display()))?,
            DeleteDecision::Permanent { confirmed: true } => {
                std::fs::remove_file(path)
                    .map_err(|e| format!("delete {}: {}", path.display(), e))?;
            }
            _ => unreachable!(),
        }
        deleted.push(path.to_string_lossy().into_owned());
    }
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let tx = conn
        .transaction()
        .map_err(|e| format!("begin delete tx: {e}"))?;
    for (file_id, _) in primaries {
        for table in ["athumbs", "afile_tags"] {
            let exists: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                    [table],
                    |row| row.get(0),
                )
                .map_err(|e| format!("inspect {table}: {e}"))?;
            if exists {
                tx.execute(
                    &format!("DELETE FROM {table} WHERE file_id = ?1"),
                    [file_id],
                )
                .map_err(|e| format!("clean {table}: {e}"))?;
            }
        }
        tx.execute("DELETE FROM afiles WHERE id = ?1", [file_id])
            .map_err(|e| format!("delete afiles {file_id}: {e}"))?;
    }
    tx.commit().map_err(|e| format!("commit delete tx: {e}"))?;
    Ok(DeleteOutcome {
        cancelled: false,
        deleted,
    })
}

pub fn embedding_to_blob(embedding: &[f32]) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(embedding.len() * 4);
    for value in embedding {
        bytes.extend_from_slice(&value.to_le_bytes());
    }
    bytes
}

pub fn embedding_from_blob(bytes: &[u8]) -> Vec<f32> {
    bytes
        .as_chunks::<4>()
        .0
        .iter()
        .map(|chunk| f32::from_le_bytes(*chunk))
        .collect()
}

pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.is_empty() || a.len() != b.len() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na == 0.0 || nb == 0.0 {
        0.0
    } else {
        dot / (na * nb)
    }
}

/// Store a CLIP image embedding in `afiles.embeds` as little-endian f32 bytes
/// (matches Lap `update_embedding`).
pub fn store_file_embedding(
    db_path: &std::path::Path,
    file_id: i64,
    embedding: &[f32],
) -> Result<usize, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    conn.execute(
        "UPDATE afiles SET embeds = ?1 WHERE id = ?2",
        rusqlite::params![embedding_to_blob(embedding), file_id],
    )
    .map_err(|e| format!("store embedding {file_id}: {e}"))
}

/// All-or-nothing batch write for AI embeddings (background jobs commit once).
pub fn store_file_embeddings_batch(
    db_path: &std::path::Path,
    items: &[(i64, Vec<f32>)],
) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let tx = conn.transaction().map_err(|e| format!("begin embedding tx: {e}"))?;
    let mut updated = 0usize;
    for (file_id, embedding) in items {
        updated += tx
            .execute(
                "UPDATE afiles SET embeds = ?1 WHERE id = ?2",
                rusqlite::params![embedding_to_blob(embedding), file_id],
            )
            .map_err(|e| format!("store embedding batch {file_id}: {e}"))?;
    }
    tx.commit().map_err(|e| format!("commit embedding batch: {e}"))?;
    Ok(updated)
}

/// All-or-nothing batch write for face rows (background jobs commit once).
pub fn store_faces_batch(
    db_path: &std::path::Path,
    items: &[(i64, String, Vec<f32>)],
) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let tx = conn.transaction().map_err(|e| format!("begin face tx: {e}"))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let mut inserted = 0usize;
    for (file_id, bbox_json, embedding) in items {
        tx.execute(
            "INSERT INTO faces (file_id, bbox, embedding, created_at) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![file_id, bbox_json, embedding_to_blob(embedding), now],
        )
        .map_err(|e| format!("store face batch {file_id}: {e}"))?;
        inserted += 1;
    }
    tx.commit().map_err(|e| format!("commit face batch: {e}"))?;
    Ok(inserted)
}

pub fn store_face(
    db_path: &std::path::Path,
    file_id: i64,
    bbox_json: &str,
    embedding: &[f32],
) -> Result<i64, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO faces (file_id, bbox, embedding, created_at) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![file_id, bbox_json, embedding_to_blob(embedding), now],
    )
    .map_err(|e| format!("store face for file {file_id}: {e}"))?;
    Ok(conn.last_insert_rowid())
}

pub fn nearest_faces(
    db_path: &std::path::Path,
    query: &[f32],
    limit: usize,
) -> Result<Vec<(i64, i64, f32)>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let mut stmt = conn
        .prepare("SELECT id, file_id, embedding FROM faces WHERE embedding IS NOT NULL")
        .map_err(|e| format!("prepare faces: {e}"))?;
    let rows = stmt
        .query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, Vec<u8>>(2)?))
        })
        .map_err(|e| format!("query faces: {e}"))?;
    let mut scores = Vec::new();
    for row in rows {
        let (face_id, file_id, blob) = row.map_err(|e| format!("face row: {e}"))?;
        scores.push((face_id, file_id, cosine_similarity(query, &embedding_from_blob(&blob))));
    }
    scores.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    scores.truncate(limit);
    Ok(scores)
}

/// Stored `afiles.embeds` for one file; `None` when the file has no embedding yet.
pub fn file_embedding(db_path: &std::path::Path, file_id: i64) -> Result<Option<Vec<f32>>, String> {
    let conn = read_only_conn(db_path)?;
    let row = conn.query_row(
        "SELECT embeds FROM afiles WHERE id = ?1 AND embeds IS NOT NULL",
        [file_id],
        |r| r.get::<_, Vec<u8>>(0),
    );
    match row {
        Ok(blob) => Ok(Some(embedding_from_blob(&blob))),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(format!("load embedding for file {file_id}: {e}")),
    }
}

/// Nearest existing embeddings by cosine similarity (descending).
pub fn nearest_embeddings(
    db_path: &std::path::Path,
    query: &[f32],
    limit: usize,
) -> Result<Vec<(i64, f32)>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let mut stmt = conn
        .prepare("SELECT id, embeds FROM afiles WHERE embeds IS NOT NULL")
        .map_err(|e| format!("prepare nearest: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((id, blob))
        })
        .map_err(|e| format!("query nearest: {e}"))?;
    let mut scores = Vec::new();
    for row in rows {
        let (id, blob) = row.map_err(|e| format!("row: {e}"))?;
        let embed = embedding_from_blob(&blob);
        scores.push((id, cosine_similarity(query, &embed)));
    }
    scores.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    scores.truncate(limit);
    Ok(scores)
}

#[derive(Debug, Clone, PartialEq)]
pub struct SimilarScanOutcome {
    pub pairs: usize,
    pub cancelled: bool,
    pub top: Vec<(i64, i64, f32)>,
}

/// Similar-image scan over stored `afiles.embeds` by pairwise cosine; polls
/// cancellation per loaded row and per outer pair loop.
pub fn scan_similar_images<F>(
    db_path: &std::path::Path,
    threshold: f32,
    should_cancel: F,
) -> Result<SimilarScanOutcome, String>
where
    F: Fn() -> bool,
{
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let mut stmt = conn
        .prepare("SELECT id, embeds FROM afiles WHERE embeds IS NOT NULL")
        .map_err(|e| format!("prepare similar scan: {e}"))?;
    let rows = stmt
        .query_map([], |row| {
            let id: i64 = row.get(0)?;
            let blob: Vec<u8> = row.get(1)?;
            Ok((id, blob))
        })
        .map_err(|e| format!("query similar scan: {e}"))?;
    let mut items: Vec<(i64, Vec<f32>)> = Vec::new();
    for row in rows {
        if should_cancel() {
            return Ok(SimilarScanOutcome {
                pairs: 0,
                cancelled: true,
                top: Vec::new(),
            });
        }
        let (id, blob) = row.map_err(|e| format!("row: {e}"))?;
        items.push((id, embedding_from_blob(&blob)));
    }
    let mut matches: Vec<(i64, i64, f32)> = Vec::new();
    for i in 0..items.len() {
        if should_cancel() {
            return Ok(SimilarScanOutcome {
                pairs: 0,
                cancelled: true,
                top: Vec::new(),
            });
        }
        for j in (i + 1)..items.len() {
            let score = cosine_similarity(&items[i].1, &items[j].1);
            if score >= threshold {
                matches.push((items[i].0, items[j].0, score));
            }
        }
    }
    let pairs = matches.len();
    matches.sort_by(|a, b| b.2.partial_cmp(&a.2).unwrap_or(std::cmp::Ordering::Equal));
    matches.truncate(10);
    Ok(SimilarScanOutcome {
        pairs,
        cancelled: false,
        top: matches,
    })
}

/// Lap `similarPhotoGroupingThresholds` (strictest → loosest cosine similarity).
pub const SIMILAR_GROUP_THRESHOLDS: [f32; 4] = [0.97, 0.93, 0.90, 0.85];

/// Lap `faceClusterThresholds` (cosine distance, strictest → loosest).
pub const FACE_CLUSTER_EPSILONS: [f32; 4] = [0.35, 0.45, 0.55, 0.65];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarGroupOutcome {
    pub groups: usize,
    pub files: usize,
    pub cancelled: bool,
}

/// Group similar images among the first `limit` embedded files (`afiles.embeds`) by cosine
/// similarity ≥ `threshold`, writing Lap's `similarity_scans` / `similarity_groups` /
/// `similarity_group_items` tables. Subset: single-link greedy grouping over the first
/// `limit` embedded files (Lap scans the current query scope with its own graph clustering).
pub fn group_similar_images<F>(
    db_path: &std::path::Path,
    threshold: f32,
    limit: usize,
    should_cancel: F,
) -> Result<SimilarGroupOutcome, String>
where
    F: Fn() -> bool,
{
    fs_mutation_guard(db_path)?;
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let mut items: Vec<(i64, Vec<f32>)> = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, embeds FROM afiles WHERE embeds IS NOT NULL ORDER BY id LIMIT ?1")
            .map_err(|e| format!("prepare similar group: {e}"))?;
        let rows = stmt
            .query_map([limit as i64], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?))
            })
            .map_err(|e| format!("query similar group: {e}"))?;
        for row in rows {
            if should_cancel() {
                return Ok(SimilarGroupOutcome { groups: 0, files: 0, cancelled: true });
            }
            let (id, blob) = row.map_err(|e| format!("similar group row: {e}"))?;
            let mut vec = embedding_from_blob(&blob);
            let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
            if norm > 0.0 {
                for x in &mut vec {
                    *x /= norm;
                }
                items.push((id, vec));
            }
        }
    }
    // Single-link greedy groups: per group keep member vectors + (file_id, score) pairs.
    let mut groups: Vec<(Vec<Vec<f32>>, Vec<(i64, f32)>)> = Vec::new();
    for (i, (id, vec)) in items.iter().enumerate() {
        if i % 16 == 0 && should_cancel() {
            return Ok(SimilarGroupOutcome { groups: 0, files: 0, cancelled: true });
        }
        let mut best: Option<(usize, f32)> = None;
        for (gi, (vecs, _)) in groups.iter().enumerate() {
            for other in vecs {
                let score = cosine_similarity(vec, other);
                if score >= threshold && best.is_none_or(|(_, top)| score > top) {
                    best = Some((gi, score));
                }
            }
        }
        if let Some((gi, score)) = best {
            groups[gi].0.push(vec.clone());
            groups[gi].1.push((*id, score));
        } else {
            groups.push((vec![vec.clone()], vec![(*id, 1.0)]));
        }
    }
    let mut report = SimilarGroupOutcome { groups: 0, files: 0, cancelled: false };
    let tx = conn.transaction().map_err(|e| format!("begin similar group tx: {e}"))?;
    tx.execute_batch(
        "CREATE TABLE IF NOT EXISTS similarity_scans (id INTEGER PRIMARY KEY AUTOINCREMENT, scope_key TEXT NOT NULL UNIQUE, source_version INTEGER NOT NULL, status TEXT NOT NULL, file_count INTEGER NOT NULL DEFAULT 0, group_count INTEGER NOT NULL DEFAULT 0, created_at INTEGER NOT NULL, completed_at INTEGER); \
         CREATE TABLE IF NOT EXISTS similarity_groups (id INTEGER PRIMARY KEY AUTOINCREMENT, scan_id INTEGER NOT NULL, representative_file_id INTEGER NOT NULL, file_count INTEGER NOT NULL, latest_taken_date INTEGER NOT NULL DEFAULT 0, min_score REAL NOT NULL DEFAULT 0, max_score REAL NOT NULL DEFAULT 0); \
         CREATE TABLE IF NOT EXISTS similarity_group_items (group_id INTEGER NOT NULL, file_id INTEGER NOT NULL, score REAL NOT NULL, is_keep INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (group_id, file_id));",
    ).map_err(|e| format!("ensure similarity tables: {e}"))?;
    tx.execute("DELETE FROM similarity_group_items", []).map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM similarity_groups", []).map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM similarity_scans", []).map_err(|e| e.to_string())?;
    let kept: Vec<&(Vec<Vec<f32>>, Vec<(i64, f32)>)> = groups.iter().filter(|g| g.1.len() > 1).collect();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    let scope_key = format!("rune:similar:threshold={threshold:.2}:limit={limit}");
    tx.execute(
        "INSERT INTO similarity_scans (scope_key, source_version, status, file_count, group_count, created_at, completed_at) VALUES (?1, 1, 'completed', ?2, ?3, ?4, ?4)",
        rusqlite::params![scope_key, items.len() as i64, kept.len() as i64, now],
    ).map_err(|e| format!("insert similarity scan: {e}"))?;
    let scan_id = tx.last_insert_rowid();
    for group in &kept {
        let rep_id = group.1[0].0;
        let min_score = group.1.iter().map(|(_, s)| *s).fold(f32::INFINITY, f32::min);
        let max_score = group.1.iter().map(|(_, s)| *s).fold(f32::NEG_INFINITY, f32::max);
        tx.execute(
            "INSERT INTO similarity_groups (scan_id, representative_file_id, file_count, latest_taken_date, min_score, max_score) VALUES (?1, ?2, ?3, 0, ?4, ?5)",
            rusqlite::params![scan_id, rep_id, group.1.len() as i64, min_score, max_score],
        ).map_err(|e| format!("insert similarity group: {e}"))?;
        let group_id = tx.last_insert_rowid();
        for (file_id, score) in &group.1 {
            tx.execute(
                "INSERT OR REPLACE INTO similarity_group_items (group_id, file_id, score, is_keep) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![group_id, file_id, score, i64::from(*file_id == rep_id)],
            ).map_err(|e| format!("insert similarity item: {e}"))?;
        }
        report.groups += 1;
        report.files += group.1.len();
    }
    tx.commit().map_err(|e| format!("commit similar groups: {e}"))?;
    Ok(report)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceClusterOutcome {
    pub clusters: usize,
    pub assigned: usize,
    pub persons_total: usize,
}

/// Cluster stored face embeddings (`faces.embedding`) by cosine distance ≤ `epsilon`
/// (Lap `faceClusterThresholds`) into `persons`, assigning `faces.person_id`.
/// Faces already attached to a non-Rune person are kept; re-running replaces the
/// `人物 N` clusters created here. Subset of Lap's graph clustering (single-link greedy).
pub fn cluster_face_embeddings(
    db_path: &std::path::Path,
    epsilon: f32,
) -> Result<FaceClusterOutcome, String> {
    fs_mutation_guard(db_path)?;
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let mut items: Vec<(i64, Vec<f32>)> = Vec::new();
    {
        let mut stmt = conn
            .prepare("SELECT id, embedding FROM faces WHERE embedding IS NOT NULL AND (person_id IS NULL OR person_id IN (SELECT id FROM persons WHERE name LIKE '人物 %')) ORDER BY id")
            .map_err(|e| format!("prepare face cluster: {e}"))?;
        let rows = stmt
            .query_map([], |row| Ok((row.get::<_, i64>(0)?, row.get::<_, Vec<u8>>(1)?)))
            .map_err(|e| format!("query face cluster: {e}"))?;
        for row in rows {
            let (face_id, blob) = row.map_err(|e| format!("face cluster row: {e}"))?;
            let mut vec = embedding_from_blob(&blob);
            let norm = vec.iter().map(|x| x * x).sum::<f32>().sqrt();
            if norm > 0.0 {
                for x in &mut vec {
                    *x /= norm;
                }
                items.push((face_id, vec));
            }
        }
    }
    let mut clusters: Vec<Vec<Vec<f32>>> = Vec::new();
    let mut assignment: Vec<(i64, usize)> = Vec::new();
    for (face_id, vec) in &items {
        let mut best: Option<(usize, f32)> = None;
        for (ci, vecs) in clusters.iter().enumerate() {
            for other in vecs {
                let distance = 1.0 - cosine_similarity(vec, other);
                if distance <= epsilon && best.is_none_or(|(_, d)| distance < d) {
                    best = Some((ci, distance));
                }
            }
        }
        let ci = match best {
            Some((ci, _)) => {
                clusters[ci].push(vec.clone());
                ci
            }
            None => {
                clusters.push(vec![vec.clone()]);
                clusters.len() - 1
            }
        };
        assignment.push((*face_id, ci));
    }
    let tx = conn.transaction().map_err(|e| format!("begin face cluster tx: {e}"))?;
    tx.execute("UPDATE faces SET person_id = NULL WHERE person_id IN (SELECT id FROM persons WHERE name LIKE '人物 %')", [])
        .map_err(|e| format!("reset rune persons: {e}"))?;
    tx.execute("DELETE FROM persons WHERE name LIKE '人物 %'", [])
        .map_err(|e| format!("delete rune persons: {e}"))?;
    let mut person_ids = Vec::with_capacity(clusters.len());
    for (ci, _) in clusters.iter().enumerate() {
        tx.execute("INSERT INTO persons (name) VALUES (?1)", rusqlite::params![format!("人物 {}", ci + 1)])
            .map_err(|e| format!("insert person: {e}"))?;
        person_ids.push(tx.last_insert_rowid());
    }
    for (face_id, ci) in &assignment {
        tx.execute("UPDATE faces SET person_id = ?1 WHERE id = ?2", rusqlite::params![person_ids[*ci], face_id])
            .map_err(|e| format!("assign face {face_id}: {e}"))?;
    }
    let persons_total: i64 = tx
        .query_row("SELECT COUNT(*) FROM persons", [], |r| r.get(0))
        .map_err(|e| format!("count persons: {e}"))?;
    tx.commit().map_err(|e| format!("commit face clusters: {e}"))?;
    Ok(FaceClusterOutcome {
        clusters: clusters.len(),
        assigned: assignment.len(),
        persons_total: persons_total as usize,
    })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DedupScanOutcome {
    pub groups: usize,
    pub duplicate_files: usize,
    pub cancelled: bool,
}

/// Scan `afiles` for duplicate content groups using stored content hash/id.
/// `should_cancel` is polled per row; cancellation stops early with
/// `cancelled=true` and no partial group counts.
pub fn scan_duplicates<F>(
    db_path: &std::path::Path,
    should_cancel: F,
) -> Result<DedupScanOutcome, String>
where
    F: Fn() -> bool,
{
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let mut cols: Vec<String> = Vec::new();
    {
        let mut stmt = conn
            .prepare("PRAGMA table_info(afiles)")
            .map_err(|e| format!("table_info afiles: {e}"))?;
        let rows = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(|e| format!("table_info rows: {e}"))?;
        for name in rows {
            cols.push(name.map_err(|e| format!("column name: {e}"))?);
        }
    }
    let has_ci = cols.iter().any(|c| c == "content_identifier");
    let has_hash = cols.iter().any(|c| c == "hash");
    let hash_expr = match (has_ci, has_hash) {
        (true, true) => "COALESCE(NULLIF(content_identifier,''), NULLIF(hash,''))",
        (true, false) => "NULLIF(content_identifier,'')",
        (false, true) => "NULLIF(hash,'')",
        (false, false) => {
            return Err("afiles has no content_identifier/hash column".to_string());
        }
    };
    let mut stmt = conn
        .prepare(&format!(
            "SELECT {hash_expr} FROM afiles WHERE {hash_expr} IS NOT NULL"
        ))
        .map_err(|e| format!("prepare dedup scan: {e}"))?;
    let rows = stmt
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(|e| format!("run dedup scan: {e}"))?;
    let mut counts: std::collections::HashMap<String, usize> = std::collections::HashMap::new();
    for row in rows {
        if should_cancel() {
            return Ok(DedupScanOutcome {
                groups: 0,
                duplicate_files: 0,
                cancelled: true,
            });
        }
        let hash = row.map_err(|e| format!("read hash: {e}"))?;
        *counts.entry(hash).or_insert(0) += 1;
    }
    let groups = counts.values().filter(|&&n| n > 1).count();
    let duplicate_files = counts.values().filter(|&&n| n > 1).sum();
    Ok(DedupScanOutcome {
        groups,
        duplicate_files,
        cancelled: false,
    })
}

/// One duplicate-content group: stored hash key plus `(file id, name, size)` members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DuplicateGroup {
    pub key: String,
    pub files: Vec<(i64, String, i64)>,
}

/// List duplicate groups (same stored content hash, more than one member), largest group first.
pub fn duplicate_groups(db_path: &std::path::Path, limit: usize) -> Result<Vec<DuplicateGroup>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let has_ci = table_exists(&conn, "afiles")? && table_has_column(&conn, "afiles", "content_identifier")?;
    let has_hash = table_has_column(&conn, "afiles", "hash")?;
    let hash_expr = match (has_ci, has_hash) {
        (true, true) => "COALESCE(NULLIF(content_identifier,''), NULLIF(hash,''))",
        (true, false) => "NULLIF(content_identifier,'')",
        (false, true) => "NULLIF(hash,'')",
        (false, false) => return Err("afiles has no content_identifier/hash column".to_string()),
    };
    let has_size = table_has_column(&conn, "afiles", "size")?;
    let size_expr = if has_size { "COALESCE(size, 0)" } else { "0" };
    let mut stmt = conn
        .prepare(&format!("SELECT {hash_expr}, id, COALESCE(name, ''), {size_expr} FROM afiles WHERE {hash_expr} IS NOT NULL ORDER BY {hash_expr}, id"))
        .map_err(|e| format!("prepare dedup list: {e}"))?;
    let rows = stmt
        .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?, r.get::<_, i64>(3)?)))
        .map_err(|e| format!("run dedup list: {e}"))?;
    let mut groups: Vec<DuplicateGroup> = Vec::new();
    for row in rows {
        let (key, id, name, size) = row.map_err(|e| format!("read dedup row: {e}"))?;
        match groups.last_mut() {
            Some(g) if g.key == key => g.files.push((id, name, size)),
            _ => groups.push(DuplicateGroup { key, files: vec![(id, name, size)] }),
        }
    }
    groups.retain(|g| g.files.len() > 1);
    groups.sort_by(|a, b| b.files.len().cmp(&a.files.len()).then_with(|| a.key.cmp(&b.key)));
    groups.truncate(limit);
    Ok(groups)
}

/// File ids of one persisted similar-photo group (empty when the group or table is missing).
pub fn similarity_group_file_ids(db_path: &std::path::Path, group_id: i64) -> Result<Vec<i64>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    if !table_exists(&conn, "similarity_group_items")? {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT file_id FROM similarity_group_items WHERE group_id = ?1 ORDER BY score DESC, file_id")
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([group_id], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// One persisted similar-photo group from `similarity_groups` (written by `group_similar_images`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SimilarGroupRow {
    pub group_id: i64,
    pub representative: String,
    pub count: i64,
}

/// Similar groups, largest first; empty when the similarity tables do not exist yet.
pub fn similar_groups_list(db_path: &std::path::Path, limit: usize) -> Result<Vec<SimilarGroupRow>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    if !table_exists(&conn, "similarity_groups")? {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT g.id, COALESCE(a.name, ''), g.file_count FROM similarity_groups g LEFT JOIN afiles a ON a.id = g.representative_file_id ORDER BY g.file_count DESC, g.id LIMIT ?1")
        .map_err(|e| format!("prepare similar list: {e}"))?;
    let rows = stmt
        .query_map([limit as i64], |r| Ok(SimilarGroupRow { group_id: r.get(0)?, representative: r.get(1)?, count: r.get(2)? }))
        .map_err(|e| format!("run similar list: {e}"))?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn folder_album_id(db_path: &std::path::Path, folder_id: i64) -> Result<i64, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    conn.query_row("SELECT album_id FROM afolders WHERE id = ?1", [folder_id], |r| r.get(0))
        .map_err(|e| format!("folder album {folder_id}: {e}"))
}

pub fn album_set_cover(db_path: &std::path::Path, album_id: i64, file_id: i64) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute(
        "UPDATE albums SET cover_file_id=?1 WHERE id=?2",
        rusqlite::params![file_id, album_id],
    ).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn album_cover(db_path: &std::path::Path, album_id: i64) -> Result<Option<i64>, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT cover_file_id FROM albums WHERE id=?1", [album_id], |r| r.get(0))
        .map_err(|e| format!("album cover {album_id}: {e}"))
}

pub fn first_viewable_file_path(db_path: &std::path::Path) -> Result<Option<std::path::PathBuf>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare(
        "SELECT f.path, a.name FROM afiles a JOIN afolders f ON f.id = a.folder_id \
         WHERE lower(a.name) LIKE '%.jpg' OR lower(a.name) LIKE '%.jpeg' OR lower(a.name) LIKE '%.png' \
            OR lower(a.name) LIKE '%.webp' OR lower(a.name) LIKE '%.tif' OR lower(a.name) LIKE '%.tiff' \
         ORDER BY a.id LIMIT 20",
    ).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (dir, name) = row.map_err(|e| e.to_string())?;
        let path = std::path::Path::new(&dir).join(name);
        if path.is_file() { return Ok(Some(path)); }
    }
    Ok(None)
}

pub fn folder_path(db_path: &std::path::Path, folder_id: i64) -> Result<String, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT path FROM afolders WHERE id = ?1", [folder_id], |r| r.get(0))
        .map_err(|e| format!("folder path {folder_id}: {e}"))
}

/// Relocate thumbnail cache files from old album dir to new album dir.
pub fn relocate_thumb_files(
    cache_root: &std::path::Path,
    library_id: &str,
    old_album_id: i64,
    new_album_id: i64,
    thumb_keys: &[String],
    extension: &str,
) -> Result<usize, String> {
    if old_album_id == new_album_id {
        return Ok(0);
    }
    let mut moved = 0usize;
    for key in thumb_keys {
        let old_path = thumb_cache_path(cache_root, library_id, old_album_id, key, extension)?;
        if !old_path.exists() {
            continue;
        }
        let new_path = thumb_cache_path(cache_root, library_id, new_album_id, key, extension)?;
        if new_path.exists() {
            continue;
        }
        if let Some(parent) = new_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {}", parent.display(), e))?;
        }
        std::fs::rename(&old_path, &new_path)
            .map_err(|e| format!("relocate {} -> {}: {}", old_path.display(), new_path.display(), e))?;
        moved += 1;
    }
    Ok(moved)
}

/// Relocate all athumbs keys referenced by a moved folder subtree.
pub fn relocate_folder_thumbs(
    db_path: &std::path::Path,
    folder_id: i64,
    old_album_id: i64,
    new_album_id: i64,
    cache_root: &std::path::Path,
    library_id: &str,
    extension: &str,
) -> Result<usize, String> {
    if old_album_id == new_album_id {
        return Ok(0);
    }
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("open read-only {}: {}", db_path.display(), e))?;
    let has_thumbs: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='athumbs')",
            [],
            |r| r.get(0),
        )
        .map_err(|e| format!("inspect athumbs: {e}"))?;
    if !has_thumbs {
        return Ok(0);
    }
    let mut stmt = conn
        .prepare(
             "SELECT DISTINCT t.thumb_key FROM athumbs t JOIN afiles f ON f.id = t.file_id \
             JOIN afolders fo ON fo.id = f.folder_id \
             WHERE t.thumb_key IS NOT NULL AND (fo.id = ?1 OR fo.path LIKE (SELECT path FROM afolders WHERE id = ?1) || '/%' OR fo.path LIKE (SELECT path FROM afolders WHERE id = ?1) || '\\%')",
        )
        .map_err(|e| format!("prepare thumb keys: {e}"))?;
    let rows = stmt
        .query_map([folder_id], |r| r.get::<_, String>(0))
        .map_err(|e| format!("query thumb keys: {e}"))?;
    let mut keys = Vec::new();
    for row in rows {
        keys.push(row.map_err(|e| format!("thumb key row: {e}"))?);
    }
    relocate_thumb_files(cache_root, library_id, old_album_id, new_album_id, &keys, extension)
}

pub struct FolderOps;

impl FolderOps {
    fn now_secs() -> i64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0)
    }

    fn validate_name(name: &str) -> Result<&str, String> {
        let trimmed = name.trim();
        if trimmed.is_empty() || trimmed == "." || trimmed == ".." || trimmed.contains('/') || trimmed.contains('\\') {
            return Err(format!("invalid folder name: {name}"));
        }
        Ok(trimmed)
    }

    pub fn create(
        db_path: &std::path::Path,
        album_id: i64,
        parent_path: &str,
        name: &str,
    ) -> Result<i64, String> {
        let name = Self::validate_name(name)?;
        let path = PathBuf::from(parent_path).join(name);
        fs_mutation_guard(std::path::Path::new(parent_path))?;
        fs_mutation_guard(&path)?;
        std::fs::create_dir(&path)
            .map_err(|e| format!("create folder {}: {}", path.display(), e))?;
        let now = Self::now_secs();
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        let album_exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM albums WHERE id = ?1)",
                [album_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("check album: {e}"))?;
        if !album_exists {
            let _ = std::fs::remove_dir(&path);
            return Err(format!("album not found: {album_id}"));
        }
        conn.execute(
            "INSERT INTO afolders(album_id, name, path, created_at, modified_at, is_favorite, is_excluded_from_search, has_subfolders) \
             VALUES(?1, ?2, ?3, ?4, ?4, 0, 0, 0)",
            rusqlite::params![album_id, name, path.to_string_lossy(), now],
        )
        .map_err(|e| format!("insert afolder: {e}"))?;
        Ok(conn.last_insert_rowid())
    }

    fn recount_albums(conn: &rusqlite::Connection) -> Result<(), String> {
        conn.execute(
            "UPDATE albums SET total = (SELECT COUNT(*) FROM afiles f JOIN afolders fo ON fo.id = f.folder_id WHERE fo.album_id = albums.id)",
            [],
        )
        .map_err(|e| format!("recount albums.total: {e}"))?;
        Ok(())
    }

    fn update_subtree_paths(
        tx: &rusqlite::Transaction<'_>,
        old_prefix: &str,
        new_prefix: &str,
    ) -> Result<(), String> {
        // Prefix match must accept both '/' and Windows '\' separators.
        tx.execute(
            "UPDATE afolders SET path = ?1 || substr(path, length(?2) + 1) \
             WHERE path = ?2 OR path LIKE ?2 || '/%' OR path LIKE ?2 || '\\%'",
            rusqlite::params![new_prefix, old_prefix],
        )
        .map_err(|e| format!("update subtree paths: {e}"))?;
        Ok(())
    }

    pub fn rename(db_path: &std::path::Path, folder_id: i64, new_name: &str) -> Result<String, String> {
        let new_name = Self::validate_name(new_name)?;
        let old_path: String = {
            let conn = rusqlite::Connection::open(db_path)
                .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
            conn.query_row("SELECT path FROM afolders WHERE id = ?1", [folder_id], |r| r.get(0))
                .map_err(|e| format!("folder not found {folder_id}: {e}"))?
        };
        let old_path_buf = PathBuf::from(&old_path);
        let parent = old_path_buf.parent().ok_or_else(|| "folder has no parent".to_string())?;
        let new_path = parent.join(new_name);
        fs_mutation_guard(&old_path_buf)?;
        fs_mutation_guard(&new_path)?;
        if new_path.exists() {
            return Err(format!("destination exists: {}", new_path.display()));
        }
        std::fs::rename(&old_path_buf, &new_path)
            .map_err(|e| format!("rename folder: {e}"))?;
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        let tx = conn.transaction().map_err(|e| format!("begin folder tx: {e}"))?;
        let new_path_s = new_path.to_string_lossy().into_owned();
        if let Err(error) = Self::update_subtree_paths(&tx, &old_path, &new_path_s) {
            drop(tx);
            let _ = std::fs::rename(&new_path, &old_path_buf);
            return Err(error);
        }
        tx.execute(
            "UPDATE afolders SET name = ?1, modified_at = ?2 WHERE id = ?3",
            rusqlite::params![new_name, Self::now_secs(), folder_id],
        )
        .map_err(|e| format!("update folder name: {e}"))?;
        tx.commit().map_err(|e| format!("commit folder tx: {e}"))?;
        Ok(new_path_s)
    }

    pub fn move_to(
        db_path: &std::path::Path,
        folder_id: i64,
        new_album_id: i64,
        new_parent_path: &str,
    ) -> Result<String, String> {
        let (old_path, album_name): (String, String) = {
            let conn = rusqlite::Connection::open(db_path)
                .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
            conn.query_row(
                "SELECT f.path, f.name FROM afolders f WHERE f.id = ?1",
                [folder_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(|e| format!("folder not found {folder_id}: {e}"))?
        };
        let old_path_buf = PathBuf::from(&old_path);
        let new_path = PathBuf::from(new_parent_path).join(&album_name);
        fs_mutation_guard(&old_path_buf)?;
        fs_mutation_guard(&new_path)?;
        if new_path.starts_with(&old_path_buf) {
            return Err("cannot move folder into itself".to_string());
        }
        if new_path.exists() {
            return Err(format!("destination exists: {}", new_path.display()));
        }
        std::fs::rename(&old_path_buf, &new_path)
            .map_err(|e| format!("move folder: {e}"))?;
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        let tx = conn.transaction().map_err(|e| format!("begin folder tx: {e}"))?;
        let new_path_s = new_path.to_string_lossy().into_owned();
        if let Err(error) = Self::update_subtree_paths(&tx, &old_path, &new_path_s) {
            drop(tx);
            let _ = std::fs::rename(&new_path, &old_path_buf);
            return Err(error);
        }
        tx.execute(
            "UPDATE afolders SET album_id = ?1, modified_at = ?2 WHERE id = ?3 OR path LIKE ?4 || '/%' OR path LIKE ?4 || '\\%'",
            rusqlite::params![new_album_id, Self::now_secs(), folder_id, new_path_s],
        )
        .map_err(|e| format!("update folder album: {e}"))?;
        Self::recount_albums(&tx)?;
        tx.commit().map_err(|e| format!("commit folder tx: {e}"))?;
        Ok(new_path_s)
    }

    /// Delete a folder. `Trash`/`Permanent` both apply recursively (matching
    /// Lap); `Cancel` is a no-op. DB rows for descendants + files are removed
    /// only after the directory operation succeeds.
    pub fn delete<F>(
        db_path: &std::path::Path,
        folder_id: i64,
        decision: DeleteDecision,
        trash_dir: &std::path::Path,
        mut trash: F,
    ) -> Result<usize, String>
    where
        F: FnMut(&std::path::Path, &std::path::Path) -> Result<(), String>,
    {
        if decision == DeleteDecision::Cancel {
            return Ok(0);
        }
        if matches!(decision, DeleteDecision::Permanent { confirmed: false }) {
            return Err("permanent folder delete requires explicit confirmation".to_string());
        }
        let path: String = {
            let conn = rusqlite::Connection::open(db_path)
                .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
            conn.query_row("SELECT path FROM afolders WHERE id = ?1", [folder_id], |r| r.get(0))
                .map_err(|e| format!("folder not found {folder_id}: {e}"))?
        };
        let path_buf = PathBuf::from(&path);
        fs_mutation_guard(&path_buf)?;
        fs_mutation_guard(trash_dir)?;
        let non_empty = std::fs::read_dir(&path_buf)
            .map_err(|e| format!("read folder: {e}"))?
            .next()
            .is_some();
        if non_empty && matches!(decision, DeleteDecision::Trash) {
            match trash(&path_buf, trash_dir) {
                Ok(()) => {}
                Err(error) => return Err(format!("trash folder failed: {error}")),
            }
        } else if matches!(decision, DeleteDecision::Permanent { confirmed: true }) {
            std::fs::remove_dir_all(&path_buf)
                .map_err(|e| format!("delete folder {}: {}", path_buf.display(), e))?;
        } else {
            std::fs::remove_dir(&path_buf)
                .map_err(|e| format!("delete folder {}: {}", path_buf.display(), e))?;
        }
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        let mut ids = vec![folder_id];
        {
            let mut stmt = conn
                .prepare("SELECT id FROM afolders WHERE path LIKE ?1 || '/%' OR path LIKE ?1 || '\\%'")
                .map_err(|e| format!("prepare descendants: {e}"))?;
            let rows = stmt
                .query_map([&path], |r| r.get::<_, i64>(0))
                .map_err(|e| format!("query descendants: {e}"))?;
            for id in rows {
                ids.push(id.map_err(|e| format!("row: {e}"))?);
            }
        }
        let mut deleted = 0usize;
        for id in ids {
            deleted += conn
                .execute("DELETE FROM afiles WHERE folder_id = ?1", [id])
                .map_err(|e| format!("delete files for folder {id}: {e}"))?;
            conn.execute("DELETE FROM afolders WHERE id = ?1", [id])
                .map_err(|e| format!("delete folder {id}: {e}"))?;
        }
        Self::recount_albums(&conn)?;
        Ok(deleted)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MetadataPatch {
    pub rating: Option<i64>,
    pub title: Option<String>,
    pub description: Option<String>,
}

/// Batch metadata update: DB columns (`rating`, `e_title`, `e_description`)
/// plus XMP sidecar rating when present, all file paths explicit.
pub fn update_metadata_batch(
    db_path: &std::path::Path,
    items: &[(i64, PathBuf)],
    patch: &MetadataPatch,
) -> Result<usize, String> {
    if let Some(rating) = patch.rating
        && !(0..=5).contains(&rating)
    {
        return Err(format!("invalid rating: {rating}"));
    }
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let mut cols: Vec<String> = Vec::new();
    {
        let mut stmt = conn
            .prepare("PRAGMA table_info(afiles)")
            .map_err(|e| format!("table_info afiles: {e}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(1))
            .map_err(|e| format!("table_info rows: {e}"))?;
        for name in rows {
            cols.push(name.map_err(|e| format!("column name: {e}"))?);
        }
    }
    let wants = [
        ("rating", patch.rating.is_some()),
        ("e_title", patch.title.is_some()),
        ("e_description", patch.description.is_some()),
    ];
    for (col, wanted) in wants {
        if wanted && !cols.iter().any(|c| c == col) {
            return Err(format!("afiles missing column: {col}"));
        }
    }
    if let Some(rating) = patch.rating {
        let rating = rating as u8;
        for (_, path) in items {
            XmpSidecar::write_rating(path, rating)?;
        }
    }
    let tx = conn
        .transaction()
        .map_err(|e| format!("begin metadata tx: {e}"))?;
    let mut updated = 0usize;
    for (id, _) in items {
        let mut sets: Vec<&str> = Vec::new();
        let mut values: Vec<rusqlite::types::Value> = Vec::new();
        if let Some(rating) = patch.rating {
            sets.push("rating = ?");
            values.push(rating.into());
        }
        if let Some(title) = &patch.title {
            sets.push("e_title = ?");
            values.push(title.clone().into());
        }
        if let Some(description) = &patch.description {
            sets.push("e_description = ?");
            values.push(description.clone().into());
        }
        if sets.is_empty() {
            continue;
        }
        values.push((*id).into());
        let sql = format!("UPDATE afiles SET {} WHERE id = ?", sets.join(", "));
        updated += tx
            .execute(&sql, rusqlite::params_from_iter(values))
            .map_err(|e| format!("update metadata {id}: {e}"))?;
    }
    tx.commit().map_err(|e| format!("commit metadata tx: {e}"))?;
    Ok(updated)
}

/// Parse a `sha256sums.txt` manifest (`<64hex>  [*]models/name`) and select
/// the checksum whose basename/name matches the requested model file.
pub fn manifest_checksum_for_name(manifest: &str, name: &str) -> Option<String> {
    for line in manifest.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') { continue; }
        let mut parts = line.split_whitespace();
        let sum = parts.next()?;
        let file = parts.next()?.trim_start_matches('*');
        let base = file.rsplit('/').next().unwrap_or(file);
        if base == name && sum.len() == 64 && sum.chars().all(|c| c.is_ascii_hexdigit()) {
            return Some(sum.to_ascii_lowercase());
        }
    }
    None
}

/// 16-bin luminance histogram from packed RGB8 bytes (R5 viewer histogram).
pub fn luminance_histogram(rgb: &[u8]) -> [u32; 16] {
    let mut bins = [0u32; 16];
    for pixel in rgb.as_chunks::<3>().0 {
        let luma = (77u32 * pixel[0] as u32 + 150u32 * pixel[1] as u32 + 29u32 * pixel[2] as u32) >> 8;
        bins[(luma.min(255) as usize) * 16 / 256] += 1;
    }
    bins
}

/// Spawn an external opener program for a file path (injected program enables tests).
pub fn spawn_external_open(program: &str, path: &std::path::Path) -> Result<(), String> {
    if program.trim().is_empty() {
        return Err("external open program is empty".to_string());
    }
    let status = std::process::Command::new(program)
        .arg(path)
        .status()
        .map_err(|e| format!("spawn external open: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("external open program exited with {status}"))
    }
}

/// `file.reveal`: select `path` in Finder (macOS `open -R`), or open its folder elsewhere.
/// `LAP_RUNE_REVEAL_PROGRAM` swaps the opener so tests never touch Finder.
pub fn reveal_path(path: &std::path::Path) -> Result<(), String> {
    let env = std::env::var("LAP_RUNE_REVEAL_PROGRAM").unwrap_or_default();
    if !env.trim().is_empty() {
        return spawn_external_open(&env, path);
    }
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut c = std::process::Command::new("open");
        c.arg("-R").arg(path);
        c
    };
    #[cfg(not(target_os = "macos"))]
    let mut cmd = {
        let folder = path.parent().ok_or_else(|| format!("no parent folder for {}", path.display()))?;
        let mut c = std::process::Command::new("xdg-open");
        c.arg(folder);
        c
    };
    let status = cmd.status().map_err(|e| format!("spawn reveal: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("reveal program exited with {status}"))
    }
}

/// Supplemental sidebar entries (R4/R5 GUI shell): collections, people, calendar
/// Supplemental sidebar entries (R4/R5 GUI shell): collections, people, calendar
/// months as (label, file_ids), tolerating absent optional tables.
fn read_only_conn(db_path: &std::path::Path) -> Result<rusqlite::Connection, String> {
    rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ).map_err(|e| format!("open db: {e}"))
}

pub fn query_file_ids(
    db_path: &std::path::Path,
    search: Option<&str>,
    limit: i64,
    offset: i64,
) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let pattern = search.filter(|s| !s.is_empty()).map(|s| format!("%{s}%"));
    let mut stmt = conn.prepare(
        "SELECT id FROM afiles WHERE (?1 IS NULL OR name LIKE ?1) ORDER BY name COLLATE NOCASE, id LIMIT ?2 OFFSET ?3",
    ).map_err(|e| e.to_string())?;
    let ids = stmt.query_map(rusqlite::params![pattern, limit, offset], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    Ok(ids)
}

/// (0-based position, total matching) for a file in the name-sorted query.
pub fn query_file_position(
    db_path: &std::path::Path,
    file_id: i64,
    search: Option<&str>,
) -> Result<Option<(u64, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    let pattern = search.filter(|s| !s.is_empty()).map(|s| format!("%{s}%"));
    let name: Option<String> = match conn.query_row("SELECT name FROM afiles WHERE id=?1", [file_id], |r| r.get(0)) {
        Ok(v) => Some(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(e.to_string()),
    };
    let Some(name) = name else { return Ok(None) };
    let total: i64 = conn.query_row(
        "SELECT COUNT(*) FROM afiles WHERE (?1 IS NULL OR name LIKE ?1)",
        [&pattern], |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    let before: i64 = conn.query_row(
        "SELECT COUNT(*) FROM afiles WHERE (?1 IS NULL OR name LIKE ?1) AND (name < ?2 COLLATE NOCASE OR (name = ?2 COLLATE NOCASE AND id < ?3))",
        rusqlite::params![pattern, name, file_id], |r| r.get(0),
    ).map_err(|e| e.to_string())?;
    Ok(Some((before.max(0) as u64, total.max(0) as u64)))
}

pub fn query_group_file_ids(db_path: &std::path::Path, column: &str, value: &str) -> Result<Vec<i64>, String> {
    if !matches!(column, "rating" | "file_type" | "folder_id" | "is_favorite") {
        return Err(format!("unsupported group column: {column}"));
    }
    let val: i64 = value.parse().map_err(|_| format!("bad group value: {value}"))?;
    let conn = read_only_conn(db_path)?;
    let sql = format!("SELECT id FROM afiles WHERE {column}=?1 ORDER BY id");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let ids = stmt.query_map([val], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    Ok(ids)
}

fn albums_has_display_order(conn: &rusqlite::Connection) -> bool {
    conn.prepare("PRAGMA table_info(albums)")
        .ok()
        .and_then(|mut st| st.query_map([], |r| r.get::<_, String>(1)).ok()
            .map(|rows| rows.flatten().any(|c| c == "display_order_id")))
        .unwrap_or(false)
}

fn album_columns(conn: &rusqlite::Connection) -> Vec<String> {
    conn.prepare("PRAGMA table_info(albums)").ok()
        .and_then(|mut st| st.query_map([], |r| r.get::<_, String>(1)).ok()
            .map(|rows| rows.flatten().collect()))
        .unwrap_or_default()
}

pub fn album_create(db_path: &std::path::Path, name: &str, path: &str) -> Result<i64, String> {
    if name.trim().is_empty() || path.trim().is_empty() {
        return Err("album name and path are required".to_string());
    }
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let cols = album_columns(&conn);
    let order: i64 = if cols.iter().any(|c| c == "display_order_id") {
        conn.query_row("SELECT COALESCE(MAX(display_order_id),0)+1 FROM albums", [], |r| r.get(0)).unwrap_or(1)
    } else { 0 };
    let exists: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM albums WHERE name=?1)", [name], |r| r.get(0))
        .map_err(|e| e.to_string())?;
    if exists { return Err(format!("album already exists: {name}")); }
    let mut names = vec!["name", "path"];
    let mut vals: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(name.to_string()), Box::new(path.to_string())];
    if cols.iter().any(|c| c == "total") { names.push("total"); vals.push(Box::new(0i64)); }
    if cols.iter().any(|c| c == "display_order_id") { names.push("display_order_id"); vals.push(Box::new(order)); }
    let placeholders = (1..=names.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
    let sql = format!("INSERT INTO albums({}) VALUES({placeholders})", names.join(","));
    let refs: Vec<&dyn rusqlite::ToSql> = vals.iter().map(|b| b.as_ref()).collect();
    conn.execute(&sql, refs.as_slice()).map_err(|e| format!("create album: {e}"))?;
    Ok(conn.last_insert_rowid())
}

pub fn album_rename(db_path: &std::path::Path, album_id: i64, name: &str) -> Result<bool, String> {
    if name.trim().is_empty() { return Err("album name is required".to_string()); }
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let changed = conn.execute("UPDATE albums SET name=?1 WHERE id=?2", rusqlite::params![name, album_id])
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

/// Remove one album's thumbnail cache directory (`<root>/<library>/<album>`).
pub fn remove_album_cache(
    cache_root: &std::path::Path,
    library_id: &str,
    album_id: i64,
) -> Result<(u64, u64), String> {
    fs_mutation_guard(cache_root)?;
    let dir = cache_root.join(library_id).join(album_id.to_string());
    fs_mutation_guard(&dir)?;
    if !dir.exists() { return Ok((0, 0)); }
    let mut files = Vec::new();
    walk_cache_files(&dir, &mut files);
    let mut removed = 0u64;
    let mut bytes = 0u64;
    for (path, size) in files {
        std::fs::remove_file(&path).map_err(|e| format!("remove album cache {}: {e}", path.display()))?;
        removed += 1;
        bytes += size;
    }
    fn remove_empty_dirs(dir: &std::path::Path) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() { remove_empty_dirs(&p); }
        }
        let _ = std::fs::remove_dir(dir);
    }
    remove_empty_dirs(&dir);
    Ok((removed, bytes))
}

/// Lap `Album::delete_from_db` semantics: delete the album row only and let
/// FK cascades remove afolders -> afiles (disk files are NOT touched).
pub fn album_delete(db_path: &std::path::Path, album_id: i64) -> Result<bool, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let changed = tx.execute("DELETE FROM albums WHERE id=?1", [album_id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn album_reorder(db_path: &std::path::Path, ids: &[i64]) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    if !albums_has_display_order(&conn) { return Err("albums.display_order_id missing".to_string()); }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut changed = 0usize;
    for (i, id) in ids.iter().enumerate() {
        changed += tx.execute("UPDATE albums SET display_order_id=?1 WHERE id=?2", rusqlite::params![(i as i64) + 1, id])
            .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed)
}

fn table_columns(conn: &rusqlite::Connection, table: &str) -> Vec<String> {
    conn.prepare(&format!("PRAGMA table_info({table})")).ok()
        .and_then(|mut st| st.query_map([], |r| r.get::<_, String>(1)).ok()
            .map(|rows| rows.flatten().collect()))
        .unwrap_or_default()
}

fn now_unix_secs() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

fn collection_name_valid(name: &str) -> bool {
    !name.trim().is_empty()
}

pub fn collection_create(db_path: &std::path::Path, name: &str) -> Result<i64, String> {
    if !collection_name_valid(name) { return Err("collection name is required".to_string()); }
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let cols = table_columns(&conn, "acollections");
    let duplicate: bool = conn.query_row("SELECT EXISTS(SELECT 1 FROM acollections WHERE name=?1 COLLATE NOCASE)", [name], |r| r.get(0))
        .map_err(|e| format!("check collection: {e}"))?;
    if duplicate { return Err(format!("collection already exists: {name}")); }
    let mut names = vec!["name"];
    let mut vals: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(name.to_string())];
    if cols.iter().any(|c| c == "sort_order") {
        names.push("sort_order");
        let next: i64 = conn.query_row("SELECT COALESCE(MAX(sort_order),0)+1 FROM acollections", [], |r| r.get(0)).unwrap_or(1);
        vals.push(Box::new(next));
    }
    let now = now_unix_secs();
    if cols.iter().any(|c| c == "created_at") { names.push("created_at"); vals.push(Box::new(now)); }
    if cols.iter().any(|c| c == "updated_at") { names.push("updated_at"); vals.push(Box::new(now)); }
    let placeholders = (1..=names.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
    let sql = format!("INSERT INTO acollections({}) VALUES({placeholders})", names.join(","));
    let refs: Vec<&dyn rusqlite::ToSql> = vals.iter().map(|b| b.as_ref()).collect();
    conn.execute(&sql, refs.as_slice()).map_err(|e| format!("create collection: {e}"))?;
    Ok(conn.last_insert_rowid())
}

pub fn collection_rename(db_path: &std::path::Path, id: i64, name: &str) -> Result<bool, String> {
    if !collection_name_valid(name) { return Err("collection name is required".to_string()); }
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let cols = table_columns(&conn, "acollections");
    let changed = if cols.iter().any(|c| c == "updated_at") {
        conn.execute("UPDATE acollections SET name=?1, updated_at=?2 WHERE id=?3", rusqlite::params![name, now_unix_secs(), id])
    } else {
        conn.execute("UPDATE acollections SET name=?1 WHERE id=?2", rusqlite::params![name, id])
    }.map_err(|e| e.to_string())?;
    if changed == 0 { return Err(format!("collection not found: {id}")); }
    Ok(true)
}

pub fn collection_delete(db_path: &std::path::Path, id: i64) -> Result<bool, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(|e| e.to_string())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    tx.execute("DELETE FROM acollections_files WHERE collection_id=?1", [id]).map_err(|e| e.to_string())?;
    let changed = tx.execute("DELETE FROM acollections WHERE id=?1", [id]).map_err(|e| e.to_string())?;
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn collection_reorder(db_path: &std::path::Path, ids: &[i64]) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let cols = table_columns(&conn, "acollections");
    if !cols.iter().any(|c| c == "sort_order") { return Err("acollections.sort_order missing".to_string()); }
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut changed = 0usize;
    for (i, id) in ids.iter().enumerate() {
        changed += tx.execute("UPDATE acollections SET sort_order=?1 WHERE id=?2", rusqlite::params![(i as i64) + 1, id])
            .map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(changed)
}

pub fn collection_add_files(db_path: &std::path::Path, collection_id: i64, file_ids: &[i64]) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    conn.execute_batch("PRAGMA foreign_keys = ON;").map_err(|e| e.to_string())?;
    let cols = table_columns(&conn, "acollections_files");
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM acollections WHERE id=?1)", [collection_id], |r| r.get(0)).map_err(|e| e.to_string())?;
    if !exists { return Err(format!("collection not found: {collection_id}")); }
    let now = now_unix_secs();
    let mut added = 0usize;
    for file_id in file_ids {
        let file_exists: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM afiles WHERE id=?1)", [file_id], |r| r.get(0)).map_err(|e| e.to_string())?;
        if !file_exists { continue; }
        if cols.iter().any(|c| c == "added_at") {
            added += tx.execute("INSERT OR IGNORE INTO acollections_files(collection_id,file_id,added_at) VALUES(?1,?2,?3)", rusqlite::params![collection_id, file_id, now]).map_err(|e| e.to_string())?;
        } else {
            added += tx.execute("INSERT OR IGNORE INTO acollections_files(collection_id,file_id) VALUES(?1,?2)", rusqlite::params![collection_id, file_id]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(added)
}

pub fn collection_remove_files(db_path: &std::path::Path, collection_id: i64, file_ids: &[i64]) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    let mut removed = 0usize;
    for file_id in file_ids {
        removed += tx.execute("DELETE FROM acollections_files WHERE collection_id=?1 AND file_id=?2", rusqlite::params![collection_id, file_id]).map_err(|e| e.to_string())?;
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(removed)
}

pub fn collection_clear(db_path: &std::path::Path, collection_id: i64) -> Result<usize, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open db: {e}"))?;
    conn.execute("DELETE FROM acollections_files WHERE collection_id=?1", [collection_id]).map_err(|e| e.to_string())
}

pub fn collection_stats(db_path: &std::path::Path, collection_id: i64) -> Result<(u64, i64), String> {
    let conn = read_only_conn(db_path)?;
    let (files, size): (i64, i64) = conn.query_row(
        "SELECT COUNT(*), COALESCE(SUM(COALESCE(f.size,0)),0) FROM acollections_files cf LEFT JOIN afiles f ON f.id=cf.file_id WHERE cf.collection_id=?1",
        [collection_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
    Ok((files.max(0) as u64, size))
}

pub fn geo_markers(db_path: &std::path::Path, limit: usize) -> Result<Vec<(f64, f64, Option<i64>)>, String> {
    let conn = read_only_conn(db_path)?;
    let cols = table_columns(&conn, "afiles");
    if !cols.iter().any(|c| c == "gps_latitude") || !cols.iter().any(|c| c == "gps_longitude") {
        return Ok(Vec::new());
    }
    let sql = format!("SELECT gps_latitude, gps_longitude, id FROM afiles WHERE gps_latitude IS NOT NULL AND gps_longitude IS NOT NULL AND NOT (gps_latitude = 0 AND gps_longitude = 0) ORDER BY id LIMIT {limit}");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, f64>(0)?, r.get::<_, f64>(1)?, Some(r.get::<_, i64>(2)?)))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn search_file_ids(db_path: &std::path::Path, query: &str) -> Result<Vec<i64>, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let conn = read_only_conn(db_path)?;
    let cols = table_columns(&conn, "afiles");
    let mut clauses = vec!["lower(a.name) LIKE ?1".to_string()];
    for col in ["e_title", "e_description", "comments"] {
        if cols.iter().any(|c| c == col) {
            clauses.push(format!("lower(COALESCE(a.{col}, '')) LIKE ?1"));
        }
    }
    if table_exists(&conn, "afile_tags")? && table_exists(&conn, "atags")? {
        clauses.push("EXISTS (SELECT 1 FROM afile_tags ft JOIN atags ta ON ta.id = ft.tag_id WHERE ft.file_id = a.id AND lower(COALESCE(ta.name, '')) LIKE ?1)".to_string());
    }
    let sql = format!("SELECT a.id FROM afiles a WHERE {} ORDER BY a.id", clauses.join(" OR "));
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let like = format!("%{q}%");
    let rows = stmt.query_map([like], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn tag_file_ids(db_path: &std::path::Path, tag_id: i64) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT file_id FROM afile_tags WHERE tag_id=?1 ORDER BY file_id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([tag_id], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn file_metadata_fields(db_path: &std::path::Path, file_id: i64) -> Option<(String, String, i64)> {
    let conn = read_only_conn(db_path).ok()?;
    conn.query_row(
        "SELECT COALESCE(e_title, ''), COALESCE(e_description, ''), COALESCE(rating, 0) FROM afiles WHERE id = ?1",
        [file_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, i64>(2)?)),
    ).ok()
}

/// Album display name; `None` when the row is missing (read-only).
pub fn album_title(db_path: &std::path::Path, album_id: i64) -> Option<String> {
    let conn = read_only_conn(db_path).ok()?;
    conn.query_row("SELECT name FROM albums WHERE id = ?1", [album_id], |r| r.get(0)).ok()
}

pub fn album_root_path(db_path: &std::path::Path, album_id: i64) -> Result<String, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT COALESCE(path, '') FROM albums WHERE id = ?1", [album_id], |r| r.get::<_, String>(0)).map_err(|e| e.to_string())
}

pub fn person_thumbnail(db_path: &std::path::Path, person_id: i64) -> Result<Option<Vec<u8>>, String> {
    let conn = read_only_conn(db_path)?;
    match conn.query_row("SELECT thumbnail FROM persons WHERE id=?1", [person_id], |r| r.get::<_, Option<Vec<u8>>>(0)) {
        Ok(v) => Ok(v),
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

pub fn person_file_ids(db_path: &std::path::Path, person_id: i64) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT DISTINCT file_id FROM faces WHERE person_id=?1 ORDER BY file_id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([person_id], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn collection_file_ids(db_path: &std::path::Path, collection_id: i64) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT file_id FROM acollections_files WHERE collection_id=?1 ORDER BY file_id").map_err(|e| e.to_string())?;
    let ids = stmt.query_map([collection_id], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    Ok(ids)
}

pub fn date_string_from_unix(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!("{y:04}-{m:02}-{d:02}")
}

pub fn taken_dates(db_path: &std::path::Path) -> Result<Vec<(String, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT taken_date FROM afiles WHERE taken_date IS NOT NULL ORDER BY taken_date").map_err(|e| e.to_string())?;
    let secs = stmt.query_map([], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?
        .collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?;
    let mut counts: std::collections::BTreeMap<String, u64> = std::collections::BTreeMap::new();
    for s in secs { *counts.entry(date_string_from_unix(s)).or_default() += 1; }
    Ok(counts.into_iter().collect())
}

fn grouped_text_counts(conn: &rusqlite::Connection, table: &str, expr: &str) -> Result<Vec<(String, u64)>, String> {
    let cols = table_columns(conn, table);
    let needed_ok = !expr.is_empty();
    if !needed_ok { return Ok(Vec::new()); }
    let sql = format!("SELECT {expr} AS v, COUNT(*) FROM afiles WHERE {expr} IS NOT NULL AND {expr} != '' GROUP BY v ORDER BY COUNT(*) DESC LIMIT 50");
    // Verify every referenced column exists.
    for col in ["e_make", "e_model", "e_lens_make", "e_lens_model", "geo_name", "geo_admin1", "geo_cc"] {
        if expr.contains(col) && !cols.iter().any(|c| c == col) { return Ok(Vec::new()); }
    }
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?.max(0) as u64))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn album_file_ids(db_path: &std::path::Path, album_id: i64) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT id FROM afiles WHERE album_id=?1 ORDER BY name COLLATE NOCASE, id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([album_id], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn camera_file_ids(db_path: &std::path::Path, camera: &str) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT id FROM afiles WHERE trim(COALESCE(e_make,'') || ' ' || COALESCE(e_model,'')) = ?1 ORDER BY name COLLATE NOCASE, id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([camera], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn lens_file_ids(db_path: &std::path::Path, lens: &str) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT id FROM afiles WHERE trim(COALESCE(e_lens_make,'') || ' ' || COALESCE(e_lens_model,'')) = ?1 ORDER BY name COLLATE NOCASE, id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([lens], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn camera_info(db_path: &std::path::Path) -> Result<Vec<(String, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    grouped_text_counts(&conn, "afiles", "COALESCE(NULLIF(e_make,''),'') || ' ' || COALESCE(NULLIF(e_model,''),'')")
}

pub fn lens_info(db_path: &std::path::Path) -> Result<Vec<(String, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    grouped_text_counts(&conn, "afiles", "COALESCE(NULLIF(e_lens_make,''),'') || ' ' || COALESCE(NULLIF(e_lens_model,''),'')")
}

pub fn location_info(db_path: &std::path::Path) -> Result<Vec<(String, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    grouped_text_counts(&conn, "afiles", "COALESCE(NULLIF(geo_name,''), geo_admin1 || ', ' || geo_cc)")
}

/// File ids whose grouped location string (see [`location_info`]) equals `location`.
pub fn location_file_ids(db_path: &std::path::Path, location: &str) -> Result<Vec<i64>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn
        .prepare("SELECT id FROM afiles WHERE COALESCE(NULLIF(geo_name,''), geo_admin1 || ', ' || geo_cc) = ?1 ORDER BY name, id")
        .map_err(|e| e.to_string())?;
    let rows = stmt.query_map([location], |r| r.get::<_, i64>(0)).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

/// DLG-15: write the editable capture fields (camera model, lens model) stored in the DB only.
pub fn set_file_camera(db_path: &std::path::Path, file_id: i64, model: &str, lens: &str) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let has_model = table_has_column(&conn, "afiles", "e_model")?;
    let has_lens = table_has_column(&conn, "afiles", "e_lens_model")?;
    let mut changed = 0usize;
    if has_model {
        changed += conn.execute("UPDATE afiles SET e_model = ?1 WHERE id = ?2", rusqlite::params![model, file_id]).map_err(|e| e.to_string())?;
    }
    if has_lens {
        changed += conn.execute("UPDATE afiles SET e_lens_model = ?1 WHERE id = ?2", rusqlite::params![lens, file_id]).map_err(|e| e.to_string())?;
    }
    Ok(changed > 0)
}

/// DLG-03 editable text columns (Lap `editableMetadataFields` subset backed by this schema).
pub const FILE_TEXT_FIELDS: [&str; 7] = ["e_headline", "comments", "e_sublocation", "e_city", "e_state", "e_country", "e_country_code"];

/// DLG-03: current values of [`FILE_TEXT_FIELDS`] (missing columns read as empty).
pub fn file_text_fields(db_path: &std::path::Path, file_id: i64) -> Result<Vec<(String, String)>, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| e.to_string())?;
    let cols = table_columns(&conn, "afiles");
    let mut out = Vec::new();
    for col in FILE_TEXT_FIELDS {
        if !cols.iter().any(|c| c == col) {
            out.push((col.to_string(), String::new()));
            continue;
        }
        let value: Option<String> = conn
            .query_row(&format!("SELECT COALESCE({col}, '') FROM afiles WHERE id = ?1"), [file_id], |r| r.get(0))
            .map_err(|e| e.to_string())?;
        out.push((col.to_string(), value.unwrap_or_default()));
    }
    Ok(out)
}

/// DLG-03: write editable text fields; columns absent in this schema version are skipped (Lap `IPTC_LOCATION_COLUMNS` guard).
pub fn set_file_text_fields(db_path: &std::path::Path, file_id: i64, fields: &[(String, String)]) -> Result<usize, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let cols = table_columns(&conn, "afiles");
    let mut updated = 0;
    for (col, value) in fields {
        if !cols.iter().any(|c| c == col) {
            continue;
        }
        let changed = conn
            .execute(&format!("UPDATE afiles SET {col} = NULLIF(?1, '') WHERE id = ?2"), rusqlite::params![value, file_id])
            .map_err(|e| e.to_string())?;
        updated += changed.min(1);
    }
    Ok(updated)
}

/// AI-07: (files with embeddings, total files, faces with embeddings, total faces).
pub fn embedding_counts(db_path: &std::path::Path) -> Result<(i64, i64, i64, i64), String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| e.to_string())?;
    let cols = table_columns(&conn, "afiles");
    let has_embeds = cols.iter().any(|c| c == "embeds");
    let files_total: i64 = conn.query_row("SELECT COUNT(*) FROM afiles", [], |r| r.get(0)).map_err(|e| e.to_string())?;
    let files_with: i64 = if has_embeds {
        conn.query_row("SELECT COUNT(*) FROM afiles WHERE embeds IS NOT NULL", [], |r| r.get(0)).map_err(|e| e.to_string())?
    } else {
        0
    };
    let faces_total: i64 = conn.query_row("SELECT COUNT(*) FROM faces", [], |r| r.get(0)).unwrap_or(0);
    let faces_with: i64 = conn.query_row("SELECT COUNT(*) FROM faces WHERE embedding IS NOT NULL", [], |r| r.get(0)).unwrap_or(0);
    Ok((files_with, files_total, faces_with, faces_total))
}

/// AI-07: files missing semantic embeddings (id + absolute path), oldest first, capped at `limit`.
pub fn files_without_embeddings(db_path: &std::path::Path, limit: usize) -> Result<Vec<(i64, std::path::PathBuf)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn
        .prepare("SELECT a.id, f.path, a.name FROM afiles a JOIN afolders f ON f.id = a.folder_id WHERE a.embeds IS NULL ORDER BY a.id LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([limit as i64], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
        .map_err(|e| e.to_string())?;
    rows.map(|row| row.map(|(id, dir, name)| (id, std::path::PathBuf::from(dir).join(name))).map_err(|e| e.to_string()))
        .collect()
}

/// AI-07: image files for the face-index job (`file_type` 2 = video excluded), oldest first, capped at `limit`.
pub fn image_file_items(db_path: &std::path::Path, limit: usize) -> Result<Vec<(i64, std::path::PathBuf)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn
        .prepare("SELECT a.id, f.path, a.name FROM afiles a JOIN afolders f ON f.id = a.folder_id WHERE COALESCE(a.file_type, 0) != 2 ORDER BY a.id LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([limit as i64], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?)))
        .map_err(|e| e.to_string())?;
    rows.map(|row| row.map(|(id, dir, name)| (id, std::path::PathBuf::from(dir).join(name))).map_err(|e| e.to_string()))
        .collect()
}

/// DLG-15: set (`Some` unix seconds) or clear (`None`) a file's taken date.
pub fn set_file_taken_date(db_path: &std::path::Path, file_id: i64, taken: Option<i64>) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn
        .execute("UPDATE afiles SET taken_date = ?1 WHERE id = ?2", rusqlite::params![taken, file_id])
        .map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn fold_favorite(db_path: &std::path::Path, folder_id: i64) -> Result<bool, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT COALESCE(is_favorite,0) != 0 FROM afolders WHERE id=?1", [folder_id], |r| r.get(0))
        .map_err(|e| format!("folder favorite: {e}"))
}

pub fn favorite_folders(db_path: &std::path::Path) -> Result<Vec<(i64, String, String)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT id, name, path FROM afolders WHERE COALESCE(is_favorite,0) != 0 ORDER BY id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn set_fold_favorite(db_path: &std::path::Path, folder_id: i64, fav: bool) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE afolders SET is_favorite=?1 WHERE id=?2", rusqlite::params![fav as i64, folder_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn fold_search_excluded(db_path: &std::path::Path, folder_id: i64) -> Result<bool, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT COALESCE(is_excluded_from_search,0) != 0 FROM afolders WHERE id=?1", [folder_id], |r| r.get(0))
        .map_err(|e| format!("folder search excluded: {e}"))
}

pub fn set_fold_search_excluded(db_path: &std::path::Path, folder_id: i64, excluded: bool) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE afolders SET is_excluded_from_search=?1 WHERE id=?2", rusqlite::params![excluded as i64, folder_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn set_file_rating(db_path: &std::path::Path, file_id: i64, rating: i64) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE afiles SET rating=?1 WHERE id=?2", rusqlite::params![rating, file_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

#[derive(Debug, Clone, Default)]
pub struct FileDetailInfo {
    pub format: String,
    pub file_size: u64,
    pub camera: String,
    pub lens: String,
    pub taken: String,
}

pub fn file_detail_info(db_path: &std::path::Path, file_id: i64) -> Result<FileDetailInfo, String> {
    let conn = read_only_conn(db_path)?;
    let cols = table_columns(&conn, "afiles");
    let expr = |name: &str| if cols.iter().any(|c| c == name) { format!("a.{name}") } else { "''".to_string() };
    let sql = format!(
        "SELECT COALESCE({},''), COALESCE({},''), COALESCE({},''), COALESCE({},''), a.taken_date FROM afiles a WHERE a.id=?1",
        expr("e_make"), expr("e_model"), expr("e_lens_make"), expr("e_lens_model")
    );
    let (make, model, lmake, lmodel, taken): (String, String, String, String, Option<i64>) = conn
        .query_row(&sql, [file_id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)))
        .unwrap_or_default();
    let path = original_file_path(db_path, file_id).ok().flatten();
    let format = path
        .as_ref()
        .and_then(|p| p.extension())
        .and_then(|e| e.to_str())
        .map(|e| e.to_ascii_uppercase())
        .unwrap_or_default();
    let file_size = path.as_ref().and_then(|p| std::fs::metadata(p).ok()).map(|m| m.len()).unwrap_or(0);
    let camera = format!("{make} {model}").trim().to_string();
    let lens = format!("{lmake} {lmodel}").trim().to_string();
    let taken = taken.map(date_string_from_unix).unwrap_or_default();
    Ok(FileDetailInfo { format, file_size, camera, lens, taken })
}

pub fn original_file_path(db_path: &std::path::Path, file_id: i64) -> Result<Option<std::path::PathBuf>, String> {
    let conn = read_only_conn(db_path)?;
    let row = conn.query_row(
        "SELECT f.path, a.name FROM afiles a JOIN afolders f ON f.id = a.folder_id WHERE a.id = ?1",
        [file_id],
        |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
    );
    match row {
        Ok((dir, name)) => {
            let path = std::path::Path::new(&dir).join(name);
            Ok(path.is_file().then_some(path))
        }
        Err(_) => Ok(None),
    }
}

/// Outcome of [`refresh_file_info`]: ids visited, rows whose on-disk metadata changed, files missing on disk.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RefreshInfoOutcome {
    pub files: usize,
    pub updated: usize,
    pub missing: usize,
}

/// Lap `RefreshFileInfoDialog` backend: re-read on-disk metadata for known file ids
/// (size, mtime, dimensions, EXIF make/model/taken date, sidecar rating) and update
/// `afiles` rows that changed. Files missing on disk are counted, never removed.
pub fn refresh_file_info(db_path: &std::path::Path, file_ids: &[i64]) -> Result<RefreshInfoOutcome, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open writable {}: {e}", db_path.display()))?;
    let mut outcome = RefreshInfoOutcome::default();
    let now = now_unix_secs();
    for &file_id in file_ids {
        let row = conn.query_row(
            "SELECT f.path, a.name FROM afiles a JOIN afolders f ON f.id = a.folder_id WHERE a.id = ?1",
            [file_id],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)),
        );
        let Ok((dir, name)) = row else { continue };
        let path = std::path::Path::new(&dir).join(&name);
        outcome.files += 1;
        let Ok(meta) = std::fs::metadata(&path) else {
            outcome.missing += 1;
            continue;
        };
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        let is_video = matches!(ext.as_str(), "mp4" | "mov" | "m4v" | "avi" | "mkv" | "mts" | "m2ts");
        let (width, height) = if is_video {
            (None, None)
        } else {
            image::image_dimensions(&path).map(|(w, h)| (Some(w as i64), Some(h as i64))).unwrap_or((None, None))
        };
        let (e_make, e_model, _e_date_time, taken_date) = probe_exif_basic(&path, is_video);
        let modified = meta
            .modified()
            .ok()
            .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let size = meta.len() as i64;
        let (old_size, old_modified, old_w, old_h, old_taken): (Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>) = conn
            .query_row(
                "SELECT size, modified_at, width, height, taken_date FROM afiles WHERE id = ?1",
                [file_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?)),
            )
            .map_err(|e| format!("file {file_id}: {e}"))?;
        if old_size == Some(size) && old_modified == Some(modified) && old_w == width && old_h == height && old_taken == taken_date {
            continue;
        }
        let mut sets = vec!["size = ?1".to_string(), "modified_at = ?2".to_string(), "width = ?3".to_string(), "height = ?4".to_string(), "taken_date = ?5".to_string()];
        let mut params: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(size), Box::new(modified), Box::new(width), Box::new(height), Box::new(taken_date)];
        let mut next = 6;
        for (col, val) in [("e_make", e_make), ("e_model", e_model)] {
            if has_column(&conn, "afiles", col) {
                sets.push(format!("{col} = ?{next}"));
                params.push(Box::new(val));
                next += 1;
            }
        }
        if has_column(&conn, "afiles", "last_scan_time") {
            sets.push(format!("last_scan_time = ?{next}"));
            params.push(Box::new(Some(now)));
            next += 1;
        }
        sets.push(format!("id = ?{next}"));
        params.push(Box::new(file_id));
        let sql = format!("UPDATE afiles SET {} WHERE {}", sets[..sets.len() - 1].join(", "), sets[sets.len() - 1]);
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let changed = stmt
            .execute(rusqlite::params_from_iter(params.iter().map(|b| b.as_ref())))
            .map_err(|e| format!("file {file_id}: {e}"))?;
        drop(stmt);
        if changed == 0 {
            return Err(format!("file {file_id}: update matched no row"));
        }
        outcome.updated += 1;
    }
    Ok(outcome)
}

pub fn set_file_favorite(db_path: &std::path::Path, file_id: i64, fav: bool) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE afiles SET is_favorite=?1 WHERE id=?2", rusqlite::params![fav as i64, file_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn set_file_culling_flag(db_path: &std::path::Path, file_id: i64, flag: Option<i64>) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    // Lap's schema declares `culling_flag INTEGER NOT NULL DEFAULT 0`, so the
    // unreviewed state is 0 rather than NULL (writing NULL failed the constraint).
    let value = flag.unwrap_or(0);
    let changed = conn.execute("UPDATE afiles SET culling_flag=?1 WHERE id=?2", rusqlite::params![value, file_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn set_file_rotate(db_path: &std::path::Path, file_id: i64, rotate: i64) -> Result<bool, String> {
    let conn = rusqlite::Connection::open(db_path).map_err(|e| e.to_string())?;
    let changed = conn.execute("UPDATE afiles SET rotate=?1 WHERE id=?2", rusqlite::params![rotate, file_id]).map_err(|e| e.to_string())?;
    Ok(changed > 0)
}

pub fn file_collections(db_path: &std::path::Path, file_id: i64) -> Result<Vec<(i64, String)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT c.id, c.name FROM acollections c JOIN acollections_files cf ON cf.collection_id=c.id WHERE cf.file_id=?1 ORDER BY c.id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([file_id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn collection_counts(db_path: &std::path::Path) -> Result<Vec<(i64, String, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt = conn.prepare("SELECT c.id, c.name, COUNT(cf.file_id) FROM acollections c LEFT JOIN acollections_files cf ON cf.collection_id=c.id GROUP BY c.id ORDER BY c.id").map_err(|e| e.to_string())?;
    let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?.max(0) as u64))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn file_has_tags(db_path: &std::path::Path, file_id: i64) -> Result<u64, String> {
    let conn = read_only_conn(db_path)?;
    conn.query_row("SELECT COUNT(*) FROM afile_tags WHERE file_id=?1", [file_id], |r| r.get::<_, i64>(0))
        .map(|n| n.max(0) as u64).map_err(|e| e.to_string())
}

pub fn tag_selection_counts(db_path: &std::path::Path, file_ids: &[i64]) -> Result<Vec<(i64, String, u64)>, String> {
    if file_ids.is_empty() { return Ok(Vec::new()); }
    let conn = read_only_conn(db_path)?;
    let placeholders = std::iter::repeat_n("?", file_ids.len()).collect::<Vec<_>>().join(",");
    let sql = format!("SELECT t.id, t.name, COUNT(*) FROM afile_tags ft JOIN atags t ON t.id=ft.tag_id WHERE ft.file_id IN ({placeholders}) GROUP BY t.id ORDER BY COUNT(*) DESC, t.id");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let rows = stmt.query_map(rusqlite::params_from_iter(file_ids.iter()), |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, i64>(2)?.max(0) as u64))).map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

pub fn storage_file_info(db_path: &std::path::Path) -> Result<(u64, String, i64), String> {
    let bytes = std::fs::metadata(db_path).map_err(|e| format!("stat db: {e}"))?.len();
    let health = database_health(db_path)?;
    Ok((bytes, health.quick_check, health.user_version))
}

pub fn collection_selection_counts(db_path: &std::path::Path, file_ids: &[i64]) -> Result<Vec<(i64, u64)>, String> {
    let conn = read_only_conn(db_path)?;
    let mut stmt_colls = conn.prepare("SELECT id FROM acollections ORDER BY id").map_err(|e| e.to_string())?;
    let ids: Vec<i64> = stmt_colls.query_map([], |r| r.get(0)).map_err(|e| e.to_string())?.collect::<Result<_, _>>().map_err(|e| e.to_string())?;
    if file_ids.is_empty() {
        return Ok(ids.into_iter().map(|id| (id, 0)).collect());
    }
    let placeholders = std::iter::repeat_n("?", file_ids.len()).collect::<Vec<_>>().join(",");
    let sql = format!("SELECT COUNT(*) FROM acollections_files WHERE collection_id=?1 AND file_id IN ({placeholders})");
    let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for id in ids {
        let mut params: Vec<i64> = Vec::with_capacity(file_ids.len() + 1);
        params.push(id);
        params.extend_from_slice(file_ids);
        let n: i64 = stmt.query_row(rusqlite::params_from_iter(params.iter()), |r| r.get(0)).map_err(|e| e.to_string())?;
        out.push((id, n.max(0) as u64));
    }
    Ok(out)
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct GroupedQueryRow {
    pub group: String,
    pub count: u64,
    pub size: i64,
    pub ids: Vec<i64>,
}

fn query_smart_records(
    db_path: &std::path::Path,
    filter: &FileFilter,
    sort: Option<&str>,
) -> Result<Vec<FileRecord>, String> {
    let query = FilesQuery {
        offset: 0,
        limit: -1,
        name_contains: None,
        filter: filter.clone(),
        sort: sort.map(str::to_string),
    };
    SqliteFileQuery::new(db_path).query_files(&query)
}

fn sizes_for_ids(db_path: &std::path::Path, ids: &[i64]) -> Result<i64, String> {
    if ids.is_empty() { return Ok(0); }
    let conn = read_only_conn(db_path)?;
    let mut total = 0i64;
    for chunk in ids.chunks(500) {
        let ph = std::iter::repeat_n("?", chunk.len()).collect::<Vec<_>>().join(",");
        let sql = format!("SELECT COALESCE(SUM(size),0) FROM afiles WHERE id IN ({ph})");
        let mut stmt = conn.prepare(&sql).map_err(|e| e.to_string())?;
        let sum: i64 = stmt.query_row(rusqlite::params_from_iter(chunk.iter()), |r| r.get(0)).map_err(|e| e.to_string())?;
        total += sum.max(0);
    }
    Ok(total)
}

fn grouped_key(r: &FileRecord, prefix: &str, group_by: &str) -> String {
    match group_by {
        "rating" => r.rating.unwrap_or(0).to_string(),
        "date" => r.taken_date.map(date_string_from_unix).unwrap_or_else(|| "unlabeled".to_string()),
        "month" => r.taken_date.map(|s| date_string_from_unix(s)[..7].to_string()).unwrap_or_else(|| "unlabeled".to_string()),
        "year" => r.taken_date.map(|s| date_string_from_unix(s)[..4].to_string()).unwrap_or_else(|| "unlabeled".to_string()),
        "folder" => format!("{prefix}{}", r.folder_id),
        "album" => r.album_id.map(|v| v.to_string()).unwrap_or_else(|| "none".to_string()),
        "file_type" => r.file_type.map(|v| v.to_string()).unwrap_or_else(|| "none".to_string()),
        _ => "all".to_string(),
    }
}

fn grouped_rows_from_records(
    db_path: &std::path::Path,
    records: &[FileRecord],
    prefix: &str,
    group_by: &str,
) -> Result<Vec<GroupedQueryRow>, String> {
    let mut buckets: std::collections::BTreeMap<String, Vec<i64>> = std::collections::BTreeMap::new();
    for r in records {
        buckets.entry(grouped_key(r, prefix, group_by)).or_default().push(r.id);
    }
    let mut out = Vec::with_capacity(buckets.len());
    for (group, ids) in buckets {
        let size = sizes_for_ids(db_path, &ids)?;
        out.push(GroupedQueryRow { group, count: ids.len() as u64, size, ids });
    }
    Ok(out)
}

pub fn smart_query_records(
    db_path: &std::path::Path,
    filter: &FileFilter,
    sort: Option<&str>,
) -> Result<Vec<FileRecord>, String> {
    query_smart_records(db_path, filter, sort)
}

pub fn smart_query_count_and_sum(db_path: &std::path::Path, filter: &FileFilter) -> Result<(u64, i64), String> {
    let records = query_smart_records(db_path, filter, None)?;
    let ids: Vec<i64> = records.iter().map(|r| r.id).collect();
    let size = sizes_for_ids(db_path, &ids)?;
    Ok((records.len() as u64, size))
}

pub fn smart_query_file_position(
    db_path: &std::path::Path,
    filter: &FileFilter,
    sort: Option<&str>,
    file_id: i64,
) -> Result<Option<(u64, u64)>, String> {
    let records = query_smart_records(db_path, filter, sort)?;
    let pos = records.iter().position(|r| r.id == file_id);
    Ok(pos.map(|i| (i as u64, records.len() as u64)))
}

pub fn smart_grouped_query_rows(
    db_path: &std::path::Path,
    filter: &FileFilter,
    group_by: &str,
    prefix: &str,
) -> Result<Vec<GroupedQueryRow>, String> {
    let records = query_smart_records(db_path, filter, None)?;
    grouped_rows_from_records(db_path, &records, prefix, group_by)
}

pub fn smart_grouped_file_position(
    db_path: &std::path::Path,
    filter: &FileFilter,
    group_by: &str,
    prefix: &str,
    file_id: i64,
) -> Result<Option<(u64, u64)>, String> {
    let records = query_smart_records(db_path, filter, None)?;
    let groups = grouped_rows_from_records(db_path, &records, prefix, group_by)?;
    let mut flat = Vec::new();
    for g in &groups { flat.extend_from_slice(&g.ids); }
    let pos = flat.iter().position(|id| *id == file_id);
    Ok(pos.map(|i| (i as u64, flat.len() as u64)))
}

/// Sidebar snapshot for switching the active library at runtime:
/// album lines and supplemental filter lists rebuilt from a newly selected DB.
pub fn sqlite_sidebar_snapshot(db_path: &std::path::Path) -> (String, Vec<Option<Vec<i64>>>) {
    let album_lines = match SqliteAlbumQuery::new(db_path).list_albums() {
        Ok(albums) => albums.iter().map(|album| {
            format!("Album [{}] {} — {}", album.id, album.name,
                album.total.map(|t| t.to_string()).unwrap_or_else(|| "?".to_string()))
        }).collect::<Vec<_>>().join("\n"),
        Err(error) => format!("Albums unavailable: {error}"),
    };
    let mut filters: Vec<Option<Vec<i64>>> = album_lines.lines().map(|_| None).collect();
    let mut text = album_lines;
    for (label, ids) in sqlite_sidebar_filters(db_path) {
        if !text.is_empty() { text.push('\n'); }
        text.push_str(&label);
        filters.push(Some(ids));
    }
    (text, filters)
}

#[allow(clippy::collapsible_if)]
pub fn sqlite_sidebar_filters(db_path: &std::path::Path) -> Vec<(String, Vec<i64>)> {
    let Ok(conn) = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ) else {
        return Vec::new();
    };
    let has_table = |name: &str| -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
            [name],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    };
    let mut out = Vec::new();
    if has_table("acollections") && has_table("acollections_files") {
        if let Ok(mut stmt) = conn.prepare("SELECT id, name FROM acollections ORDER BY id") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() {
                    let mut ids = Vec::new();
                    if let Ok(mut fs) = conn.prepare("SELECT file_id FROM acollections_files WHERE collection_id=?1 ORDER BY file_id") {
                        if let Ok(frows) = fs.query_map([row.0], |r| r.get::<_, i64>(0)) {
                            ids = frows.flatten().collect();
                        }
                    }
                    out.push((format!("Collection [{}] {}", row.0, row.1), ids));
                }
            }
        }
    }
    if has_table("persons") && has_table("faces") {
        if let Ok(mut stmt) = conn.prepare("SELECT id, name FROM persons ORDER BY id") {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))) {
                for row in rows.flatten() {
                    let mut ids = Vec::new();
                    if let Ok(mut fs) = conn.prepare("SELECT DISTINCT file_id FROM faces WHERE person_id=?1 ORDER BY file_id") {
                        if let Ok(frows) = fs.query_map([row.0], |r| r.get::<_, i64>(0)) {
                            ids = frows.flatten().collect();
                        }
                    }
                    out.push((format!("Person [{}] {}", row.0, row.1), ids));
                }
            }
        }
    }
    let has_col = |table: &str, col: &str| -> bool {
        conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
            [table, col],
            |r| r.get::<_, bool>(0),
        )
        .unwrap_or(false)
    };
    if has_table("afiles") && has_col("afiles", "rating") {
        if let Ok(mut stmt) = conn.prepare("SELECT id FROM afiles WHERE rating >= 4 ORDER BY id") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i64>(0)) {
                out.push(("Smart [rated >= 4]".to_string(), rows.flatten().collect()));
            }
        }
    }
    if has_table("afiles") && has_col("afiles", "is_favorite") {
        if let Ok(mut stmt) = conn.prepare("SELECT id FROM afiles WHERE is_favorite = 1 ORDER BY id") {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i64>(0)) {
                out.push(("Smart [favorites]".to_string(), rows.flatten().collect()));
            }
        }
    }
    if has_table("afiles") && has_col("afiles", "gps_latitude") && has_col("afiles", "gps_longitude") {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT id FROM afiles WHERE gps_latitude IS NOT NULL AND gps_longitude IS NOT NULL ORDER BY id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| r.get::<_, i64>(0)) {
                out.push(("Smart [with location]".to_string(), rows.flatten().collect()));
            }
        }
    }
    if has_table("afiles") {
        if let Ok(mut stmt) = conn.prepare(
            "SELECT strftime('%Y-%m', taken_date, 'unixepoch') AS m, file_id FROM (SELECT id AS file_id, taken_date FROM afiles WHERE taken_date IS NOT NULL) WHERE m IS NOT NULL GROUP BY m, file_id ORDER BY m, file_id",
        ) {
            if let Ok(rows) = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))) {
                let mut grouped: Vec<(String, Vec<i64>)> = Vec::new();
                for (month, id) in rows.flatten() {
                    if let Some(last) = grouped.last_mut().filter(|(m, _)| *m == month) {
                        last.1.push(id);
                    } else {
                        grouped.push((month, vec![id]));
                    }
                }
                for (month, ids) in grouped {
                    out.push((format!("Calendar [{}] {}", month, ids.len()), ids));
                }
            }
        }
    }
    out
}

/// Move one file into a destination folder directory and update afiles.folder_id/name.
pub fn move_file_to_folder(
    db_path: &std::path::Path,
    file_id: i64,
    source: &std::path::Path,
    dest_folder_id: i64,
    dest_dir: &std::path::Path,
) -> Result<PathBuf, String> {
    if !source.is_file() {
        return Err(format!("source not a file: {}", source.display()));
    }
    fs_mutation_guard(source)?;
    fs_mutation_guard(dest_dir)?;
    std::fs::create_dir_all(dest_dir)
        .map_err(|e| format!("create folder {}: {e}", dest_dir.display()))?;
    let name = source
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("invalid file name: {}", source.display()))?;
    let dest = dest_dir.join(name);
    fs_mutation_guard(&dest)?;
    if dest.exists() {
        return Err(format!("destination exists: {}", dest.display()));
    }
    std::fs::rename(source, &dest)
        .map_err(|e| format!("move {} -> {}: {e}", source.display(), dest.display()))?;
    let conn = rusqlite::Connection::open(db_path).map_err(|e| format!("open {}: {e}", db_path.display()))?;
    let changed = conn
        .execute(
            "UPDATE afiles SET folder_id = ?1, name = ?2 WHERE id = ?3",
            rusqlite::params![dest_folder_id, name, file_id],
        )
        .map_err(|e| format!("update afiles {file_id}: {e}"))?;
    if changed == 0 {
        let _ = std::fs::rename(&dest, source);
        return Err(format!("file row not found: {file_id}"));
    }
    Ok(dest)
}

/// Fork updater/relaunch seam (R6): parse semver-like versions, compare
/// against fork releases only, and build relaunch argv without upstream URLs.
pub struct UpdateSeam;

impl UpdateSeam {
    pub fn parse_version(version: &str) -> Result<[u32; 3], String> {
        let trimmed = version.trim().trim_start_matches('v');
        let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
        let mut parts = core.split('.');
        let mut out = [0u32; 3];
        for (i, slot) in out.iter_mut().enumerate() {
            let Some(part) = parts.next() else {
                return Err(format!("invalid version: {version}"));
            };
            *slot = part
                .parse::<u32>()
                .map_err(|_| format!("invalid version: {version}"))?;
            let _ = i;
        }
        if parts.next().is_some() {
            return Err(format!("invalid version: {version}"));
        }
        Ok(out)
    }

    pub fn is_update_available(current: &str, latest: &str) -> Result<bool, String> {
        Ok(Self::parse_version(latest)? > Self::parse_version(current)?)
    }

    pub fn release_url(version: &str) -> Result<String, String> {
        let _ = Self::parse_version(version)?;
        let tag = format!("v{}", version.trim().trim_start_matches('v'));
        Ok(format!(
            "https://github.com/kamasylvia/lap-rune/releases/tag/{tag}"
        ))
    }

    pub fn relaunch_plan(executable: &str, args: &[String]) -> Vec<String> {
        let mut plan = Vec::with_capacity(args.len() + 1);
        plan.push(executable.to_string());
        plan.extend(args.iter().cloned());
        plan
    }
}

/// XMP sidecar writeback (R4 metadata seam): `<image>.xmp`, atomic write.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct XmpFields {
    pub favorite: Option<bool>,
    pub rating: Option<u8>,
    pub culling_flag: Option<u8>,
    pub tags: Vec<String>,
    pub description: Option<String>,
    pub creator: Option<String>,
    pub rights: Option<String>,
}

pub struct XmpSidecar;

impl XmpSidecar {
    pub fn path_for(image: &std::path::Path) -> PathBuf {
        let parent = image.parent().unwrap_or_else(|| std::path::Path::new(""));
        let file = image.file_name().and_then(|n| n.to_str()).unwrap_or("");
        parent.join(format!("{file}.xmp"))
    }

    pub fn read_path(image: &std::path::Path) -> Option<PathBuf> {
        let canonical = Self::path_for(image);
        if canonical.is_file() {
            return Some(canonical);
        }
        let stem = image.with_extension("xmp");
        if stem.is_file() { Some(stem) } else { None }
    }

    fn shared_stem_media(image: &std::path::Path) -> bool {
        let Some(parent) = image.parent() else { return false; };
        let Some(stem) = image.file_stem() else { return false; };
        let count = std::fs::read_dir(parent).ok().map(|dir| {
            dir.flatten().filter(|entry| {
                let path = entry.path();
                path.is_file()
                    && path.extension().is_some()
                    && !path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xmp"))
                    && path.file_stem() == Some(stem)
            }).count()
        }).unwrap_or(0);
        count > 1
    }

    pub fn write_path(image: &std::path::Path) -> Result<PathBuf, String> {
        let canonical = Self::path_for(image);
        if canonical.is_file() {
            return Ok(canonical);
        }
        let stem = image.with_extension("xmp");
        if stem.is_file() {
            if Self::shared_stem_media(image) {
                return Err("The stem-only XMP is shared by multiple files; use a file-specific sidecar before saving".to_string());
            }
            return Ok(stem);
        }
        Ok(canonical)
    }

    pub fn read(image: &std::path::Path) -> Result<Option<String>, String> {
        let Some(path) = Self::read_path(image) else { return Ok(None); };
        match std::fs::read_to_string(&path) {
            Ok(text) => Ok(Some(text)),
            Err(error) => Err(format!("read {}: {}", path.display(), error)),
        }
    }

    /// Full Lap-mapped XMP fields: favorite, rating, culling flag, tags, description.
    pub fn read_fields(image: &std::path::Path) -> Result<Option<XmpFields>, String> {
        let Some(xml) = Self::read(image)? else { return Ok(None) };
        let attr = |name: &str| -> Option<String> {
            let needle = format!("{name}=\"");
            let start = xml.find(&needle)? + needle.len();
            let rest = &xml[start..];
            Some(rest[..rest.find('"').unwrap_or(rest.len())].to_string())
        };
        let mut out = XmpFields::default();
        if let Some(v) = attr("lap:Favorite") {
            out.favorite = Some(matches!(v.to_ascii_lowercase().as_str(), "true" | "1"));
        }
        if let Some(v) = attr("xmp:Rating") {
            let n = v.parse::<i32>().ok();
            out.rating = n.map(|n| if n < 0 { 0 } else { n.min(5) as u8 });
            if n == Some(-1) && out.culling_flag.is_none() { out.culling_flag = Some(2); }
        }
        if let Some(v) = attr("xmpDM:pick") {
            out.culling_flag = match v.as_str() {
                "1" => Some(1),
                "-1" => Some(2),
                "0" => Some(0),
                _ => None,
            };
        }
        let unescape = |text: &str| -> String {
            text.replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"")
                .replace("&apos;", "'").replace("&amp;", "&")
        };
        if let Some(start) = xml.find("<dc:description>") {
            let rest = &xml[start + "<dc:description>".len()..];
            if let Some(end) = rest.find("</dc:description>") {
                let body = &rest[..end];
                if let Some(li) = body.find("<rdf:li") {
                    let after = &body[li..];
                    if let (Some(gt), Some(close)) = (after.find('>'), after.find("</rdf:li>")) {
                        out.description = Some(unescape(after[gt + 1..close].trim()));
                    }
                }
            }
        }
        let tagged = |tag: &str| -> Option<String> {
            let open = format!("<{tag}>");
            let close_tag = format!("</{tag}>");
            let start = xml.find(&open)? + open.len();
            let rest = &xml[start..];
            let end = rest.find(&close_tag)?;
            let body = &rest[..end];
            let li = body.find("<rdf:li")?;
            let after = &body[li..];
            let gt = after.find('>')?;
            let close = after.find("</rdf:li>")?;
            Some(unescape(after[gt + 1..close].trim()))
        };
        out.creator = tagged("dc:creator");
        out.rights = tagged("dc:rights");
        if let Some(start) = xml.find("<dc:subject>") {
            let rest = &xml[start + "<dc:subject>".len()..];
            if let Some(end) = rest.find("</dc:subject>") {
                let mut body = &rest[..end];
                while let Some(li) = body.find("<rdf:li>") {
                    let after = &body[li + "<rdf:li>".len()..];
                    if let Some(close) = after.find("</rdf:li>") {
                        out.tags.push(unescape(after[..close].trim()));
                        body = &after[close + "</rdf:li>".len()..];
                    } else { break; }
                }
            }
        }
        Ok(Some(out))
    }

    pub fn write_fields(image: &std::path::Path, fields: &XmpFields) -> Result<String, String> {
        if fields.rating.is_some_and(|v| v > 5) {
            return Err("invalid rating".to_string());
        }
        if fields.culling_flag.is_some_and(|v| v > 2) {
            return Err("invalid culling_flag".to_string());
        }
        let escape = |text: &str| -> String {
            text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;")
                .replace('"', "&quot;").replace('\'', "&apos;")
        };
        let mut attrs = String::new();
        if let Some(v) = fields.favorite {
            attrs.push_str(&format!(" lap:Favorite=\"{}\"", if v { "True" } else { "False" }));
        }
        if let Some(v) = fields.rating {
            let exported = if v == 0 && fields.culling_flag == Some(2) { "-1".to_string() } else { v.to_string() };
            attrs.push_str(&format!(" xmp:Rating=\"{exported}\""));
        }
        if let Some(v) = fields.culling_flag {
            let pick = match v { 1 => "1", 2 => "-1", _ => "0" };
            attrs.push_str(&format!(" xmpDM:pick=\"{pick}\""));
            if v == 1 || v == 2 {
                attrs.push_str(&format!(" xmpDM:good=\"{}\"", if v == 1 { "True" } else { "False" }));
            }
            attrs.push_str(&format!(" darktable:rejected=\"{}\"", if v == 2 { "1" } else { "0" }));
        }
        let mut body = String::new();
        if let Some(description) = &fields.description {
            body.push_str(&format!(
                "<dc:description><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:description>",
                escape(description)
            ));
        }
        if let Some(creator) = &fields.creator {
            if !creator.trim().is_empty() {
                body.push_str(&format!("<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>", escape(creator)));
            }
        }
        if let Some(rights) = &fields.rights {
            if !rights.trim().is_empty() {
                body.push_str(&format!("<dc:rights><rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt></dc:rights>", escape(rights)));
            }
        }
        if !fields.tags.is_empty() {
            body.push_str("<dc:subject><rdf:Bag>");
            for tag in &fields.tags {
                body.push_str(&format!("<rdf:li>{}</rdf:li>", escape(tag)));
            }
            body.push_str("</rdf:Bag></dc:subject>");
        }
        let xml = format!(
            "<?xpacket begin=\"\u{feff}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
<x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
 <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
  <rdf:Description xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" xmlns:xmpDM=\"http://ns.adobe.com/xmp/1.0/DynamicMedia/\" xmlns:dc=\"http://purl.org/dc/elements/1.1/\" xmlns:lap=\"https://github.com/julyx10/lap/ns/1.0/\" xmlns:darktable=\"http://darktable.sf.net/\"{attrs}>{body}</rdf:Description>\n\
 </rdf:RDF>\n\
</x:xmpmeta>\n\
<?xpacket end=\"w\"?>"
        );
        let path = Self::write_path(image)?;
        fs_mutation_guard(&path)?;
        let tmp = path.with_file_name(format!(
            ".{}.tmp-{}",
            path.file_name().map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "sidecar.xmp".to_string()),
            std::process::id()
        ));
        std::fs::write(&tmp, xml.as_bytes()).map_err(|e| format!("write {}: {}", tmp.display(), e))?;
        std::fs::rename(&tmp, &path).map_err(|e| format!("install {}: {}", path.display(), e))?;
        Ok(path.to_string_lossy().into_owned())
    }

    /// Write/update `xmp:Rating` (0..=5) in the sidecar; returns sidecar path.
    pub fn write_rating(image: &std::path::Path, rating: u8) -> Result<String, String> {
        if rating > 5 {
            return Err(format!("invalid rating: {rating}"));
        }
        let mut fields = Self::read_fields(image).ok().flatten().unwrap_or_default();
        fields.rating = Some(rating);
        Self::write_fields(image, &fields)
    }
}

pub fn import_xmp_fields(
    db_path: &std::path::Path,
    file_id: i64,
    fields: &XmpFields,
) -> Result<usize, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let mut updates: Vec<(&str, Box<dyn rusqlite::ToSql>)> = Vec::new();
    if let Some(v) = fields.favorite {
        updates.push(("is_favorite", Box::new(if v { 1i64 } else { 0i64 })));
    }
    if let Some(v) = fields.rating {
        updates.push(("rating", Box::new(v as i64)));
    }
    if let Some(v) = fields.culling_flag {
        updates.push(("culling_flag", Box::new(v as i64)));
    }
    if let Some(v) = &fields.description {
        updates.push(("comments", Box::new(v.clone())));
        updates.push(("e_description", Box::new(v.clone())));
    }
    let mut changed = 0usize;
    if !updates.is_empty() {
        let sets = updates.iter().enumerate()
            .map(|(i, (col, _))| format!("{col}=?{}", i + 1)).collect::<Vec<_>>().join(",");
        let mut params: Vec<&dyn rusqlite::ToSql> = updates.iter().map(|(_, v)| v.as_ref()).collect();
        let file = file_id;
        params.push(&file);
        changed = conn.execute(
            &format!("UPDATE afiles SET {sets} WHERE id=?{}", updates.len() + 1),
            rusqlite::params_from_iter(params),
        ).map_err(|e| format!("update xmp metadata: {e}"))?;
    }
    for tag in &fields.tags {
        TagStore::attach(db_path, file_id, tag)?;
    }
    Ok(changed)
}

/// Tag writeback persistence (R4 tags) aligned with Lap schema v24/v28:
/// `atags(id, name, parent_id, source)` + `afile_tags(file_id, tag_id)` with
/// Lap's indexes/unique constraints. Hierarchical names use `/` components.
/// Album index scan outcome (R4 core scan runner).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumIndexOutcome {
    pub album_id: i64,
    pub scanned: u64,
    pub files_added: u64,
    pub files_skipped: u64,
    pub folders_added: u64,
    pub sidecars_seen: u64,
    pub raw_jpeg_pairs: u64,
    pub thumbs_generated: u64,
    pub thumbs_pending: u64,
    pub cancelled: bool,
}

fn sha256_hex(path: &std::path::Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let bytes = std::fs::read(path).map_err(|e| format!("hash read {}: {e}", path.display()))?;
    let digest = Sha256::digest(&bytes);
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

pub fn parse_exif_datetime(text: &str) -> Option<i64> {
    let (date, time) = text.split_once(' ')?;
    let date = date.replace('-', ":");
    let mut d = date.split(':');
    let mut t = time.split(':');
    let (y, mo, da) = (d.next()?.parse::<i64>().ok()?, d.next()?.parse::<u32>().ok()?, d.next()?.parse::<u32>().ok()?);
    let (hh, mm, ss) = (t.next()?.parse::<u32>().ok()?, t.next()?.parse::<u32>().ok()?, t.next()?.parse::<u32>().ok()?);
    if !(1..=12).contains(&mo) || !(1..=31).contains(&da) {
        return None;
    }
    let y2 = y - if mo <= 2 { 1 } else { 0 };
    let era = if y2 >= 0 { y2 } else { y2 - 399 } / 400;
    let yoe = y2 - era * 400;
    let doy = (153 * (if mo > 2 { mo as i64 - 3 } else { mo as i64 + 9 }) + 2) / 5 + da as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + hh as i64 * 3600 + mm as i64 * 60 + ss as i64)
}

/// Make / model / raw EXIF date string / parsed taken date from the container EXIF
/// (`None`s for videos or unreadable files).
fn probe_exif_basic(path: &std::path::Path, is_video: bool) -> (Option<String>, Option<String>, Option<String>, Option<i64>) {
    let mut e_make: Option<String> = None;
    let mut e_model: Option<String> = None;
    let mut e_date_time: Option<String> = None;
    let mut taken_date: Option<i64> = None;
    if is_video {
        return (e_make, e_model, e_date_time, taken_date);
    }
    let Ok(file) = std::fs::File::open(path) else {
        return (e_make, e_model, e_date_time, taken_date);
    };
    let mut reader = std::io::BufReader::new(file);
    let Ok(exif_data) = exif::Reader::new().read_from_container(&mut reader) else {
        return (e_make, e_model, e_date_time, taken_date);
    };
    for field in exif_data.fields() {
        let value = field.display_value().to_string();
        match field.tag {
            exif::Tag::Make => e_make = Some(value.trim_matches('"').to_string()),
            exif::Tag::Model => e_model = Some(value.trim_matches('"').to_string()),
            exif::Tag::DateTimeOriginal | exif::Tag::DateTime => {
                if e_date_time.is_none() {
                    e_date_time = Some(value.trim_matches('"').to_string());
                    taken_date = parse_exif_datetime(e_date_time.as_deref().unwrap_or(""));
                }
            }
            _ => {}
        }
    }
    (e_make, e_model, e_date_time, taken_date)
}

fn sidecar_rating(image: &std::path::Path) -> Option<i64> {
    let body = std::fs::read_to_string(image.with_extension("xmp")).ok()?;
    let start = body.find("xmp:Rating=\"")? + "xmp:Rating=\"".len();
    let rest = &body[start..];
    let end = rest.find('"').unwrap_or(rest.len());
    let rating = rest[..end].parse::<i64>().ok()?;
    (0..=5).contains(&rating).then_some(rating)
}

fn has_column(conn: &rusqlite::Connection, table: &str, col: &str) -> bool {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name=?2)",
        rusqlite::params![table, col],
        |r| r.get::<_, bool>(0),
    )
    .unwrap_or(false)
}

fn ensure_afolder(
    conn: &rusqlite::Connection,
    album_id: i64,
    dir: &std::path::Path,
) -> Result<i64, String> {
    let path = dir.to_string_lossy().into_owned();
    let existing: Option<i64> = match conn.query_row(
        "SELECT id FROM afolders WHERE album_id=?1 AND path=?2 ORDER BY id LIMIT 1",
        rusqlite::params![album_id, path],
        |r| r.get(0),
    ) {
        Ok(id) => Some(id),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(format!("find folder {path}: {e}")),
    };
    if let Some(id) = existing {
        return Ok(id);
    }
    let name = dir.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let meta = std::fs::metadata(dir).ok();
    let created = meta.as_ref().and_then(|m| m.created().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
    let modified = meta.as_ref().and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
    let mut cols = vec!["album_id", "name", "path"];
    let mut vals: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(album_id), Box::new(name), Box::new(path.clone())];
    for (col, val) in [("created_at", created), ("modified_at", modified)] {
        if has_column(conn, "afolders", col) {
            cols.push(col);
            vals.push(Box::new(val));
        }
    }
    let placeholders = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
    conn.execute(
        &format!("INSERT INTO afolders({}) VALUES({placeholders})", cols.join(",")),
        rusqlite::params_from_iter(vals.iter().map(|v| v.as_ref())),
    )
    .map_err(|e| format!("insert folder {path}: {e}"))?;
    Ok(conn.last_insert_rowid())
}

fn scan_tree(dir: &std::path::Path, files: &mut Vec<PathBuf>, dirs: &mut Vec<PathBuf>) -> Result<(), String> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .map_err(|e| format!("read dir {}: {e}", dir.display()))?
        .filter_map(|e| e.ok())
        .collect();
    entries.sort_by_key(|e| e.file_name());
    for entry in entries {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "@eaDir" {
            continue;
        }
        let path = entry.path();
        let meta = match std::fs::symlink_metadata(&path) {
            Ok(meta) => meta,
            Err(_) => continue,
        };
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            dirs.push(path.clone());
            scan_tree(&path, files, dirs)?;
        } else if meta.is_file() {
            files.push(path);
        }
    }
    Ok(())
}

/// Recursive album scan: inserts afolders/afiles rows incrementally (one file per
/// transaction), skips duplicates, reports sidecars/pairs, defers thumbnails
/// honestly (no athumbs rows are fabricated; thumbs_pending counts new files).
pub fn index_album<F, G>(
    db_path: &std::path::Path,
    album_id: i64,
    cancel: F,
    progress: G,
) -> Result<AlbumIndexOutcome, String>
where
    F: Fn() -> bool,
    G: FnMut(u64, u64),
{
    index_album_cached(db_path, album_id, None, "", None, cancel, progress)
}

#[allow(clippy::collapsible_if, clippy::collapsible_match, clippy::type_complexity)]
pub fn index_album_cached<F, G>(
    db_path: &std::path::Path,
    album_id: i64,
    cache_root: Option<&std::path::Path>,
    library_id: &str,
    mut fallback_thumb: Option<&mut dyn FnMut(&std::path::Path, &std::path::Path) -> Result<u64, String>>,
    cancel: F,
    mut progress: G,
) -> Result<AlbumIndexOutcome, String>
where
    F: Fn() -> bool,
    G: FnMut(u64, u64),
{
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let root_string: String = conn
        .query_row("SELECT path FROM albums WHERE id = ?1", [album_id], |r| r.get(0))
        .map_err(|e| format!("album {album_id}: {e}"))?;
    let root = PathBuf::from(&root_string);
    if !root.is_dir() {
        return Err(format!("album root missing: {}", root.display()));
    }
    let mut dirs = Vec::new();
    let mut files = Vec::new();
    scan_tree(&root, &mut files, &mut dirs)?;
    let mut sidecars_seen = 0u64;
    let mut media = Vec::new();
    for path in files {
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if ext == "xmp" {
            sidecars_seen += 1;
            continue;
        }
        if matches!(
            ext.as_str(),
            "jpg" | "jpeg" | "png" | "gif" | "bmp" | "tif" | "tiff" | "webp" | "heic"
                | "heif" | "avif" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf"
                | "rw2" | "pef" | "srw" | "mp4" | "mov" | "m4v" | "avi" | "mkv" | "mts" | "m2ts"
        ) {
            media.push((path, ext));
        }
    }
    let mut stems: std::collections::HashMap<(PathBuf, String), Vec<String>> = std::collections::HashMap::new();
    for (path, ext) in &media {
        if let (Some(stem), Some(parent)) = (path.file_stem(), path.parent()) {
            stems
                .entry((parent.to_path_buf(), stem.to_string_lossy().to_ascii_lowercase()))
                .or_default()
                .push(ext.clone());
        }
    }
    let raw_jpeg_pairs = stems
        .values()
        .filter(|exts| {
            let raw = exts.iter().any(|e| matches!(e.as_str(), "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw"));
            let jpeg = exts.iter().any(|e| matches!(e.as_str(), "jpg" | "jpeg"));
            raw && jpeg
        })
        .count() as u64;
    let total = media.len() as u64;
    let mut outcome = AlbumIndexOutcome {
        album_id,
        scanned: 0,
        files_added: 0,
        files_skipped: 0,
        folders_added: 0,
        sidecars_seen,
        raw_jpeg_pairs,
        thumbs_generated: 0,
        thumbs_pending: 0,
        cancelled: false,
    };
    let existing_folders: u64 = conn
        .query_row("SELECT COUNT(*) FROM afolders WHERE album_id=?1", [album_id], |r| r.get::<_, i64>(0))
        .unwrap_or(0) as u64;
    for dir in std::iter::once(&root).chain(dirs.iter()) {
        if cancel() {
            outcome.cancelled = true;
            return Ok(outcome);
        }
        ensure_afolder(&conn, album_id, dir)?;
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    for (path, ext) in media {
        if cancel() {
            outcome.cancelled = true;
            break;
        }
        outcome.scanned += 1;
        progress(outcome.scanned, total);
        let parent = path.parent().unwrap_or(&root);
        let folder_id = ensure_afolder(&conn, album_id, parent)?;
        let name = path.file_name().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let duplicate: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM afiles WHERE folder_id=?1 AND name=?2)",
                rusqlite::params![folder_id, name],
                |r| r.get(0),
            )
            .map_err(|e| format!("check duplicate {name}: {e}"))?;
        if duplicate {
            outcome.files_skipped += 1;
            continue;
        }
        let meta = std::fs::metadata(&path).map_err(|e| format!("stat {}: {e}", path.display()))?;
        let modified = meta.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_secs() as i64);
        let is_video = matches!(ext.as_str(), "mp4" | "mov" | "m4v" | "avi" | "mkv" | "mts" | "m2ts");
        let content_hash = sha256_hex(&path).unwrap_or_default();
        let thumb_key = if content_hash.len() >= 2 { content_hash.clone() } else { String::new() };
        let (width, height) = if is_video {
            (None, None)
        } else {
            match image::image_dimensions(&path) {
                Ok((w, h)) => (Some(w), Some(h)),
                Err(_) => (None, None),
            }
        };
        let (e_make, e_model, e_date_time, taken_date) = probe_exif_basic(&path, is_video);
        let rating = sidecar_rating(&path);
        let mut cols = vec!["folder_id", "name", "size"];
        let mut vals: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(folder_id), Box::new(name.clone()), Box::new(meta.len() as i64)];
        for (col, val) in [
            ("file_type", Some(if is_video { 2i64 } else { 1i64 })),
            ("modified_at", modified),
            ("created_at", modified),
            ("last_scan_time", Some(now)),
            ("width", width.map(|v| v as i64)),
            ("height", height.map(|v| v as i64)),
            ("taken_date", taken_date),
            ("rating", Some(rating.unwrap_or(0))),
        ] {
            if has_column(&conn, "afiles", col) {
                cols.push(col);
                vals.push(Box::new(val));
            }
        }
        for (col, val) in [
            ("format_label", Some(ext.to_ascii_uppercase())),
            ("content_identifier", (!content_hash.is_empty()).then_some(content_hash.clone())),
            ("e_make", e_make),
            ("e_model", e_model),
            ("e_date_time", e_date_time),
        ] {
            if has_column(&conn, "afiles", col) {
                cols.push(col);
                vals.push(Box::new(val));
            }
        }
        // Fill any other NOT NULL columns with declared defaults if they have one.
        let required: Vec<(String, Option<String>)> = {
            let mut stmt = conn
                .prepare("SELECT name, dflt_value FROM pragma_table_info('afiles') WHERE \"notnull\"=1 AND dflt_value IS NULL")
                .map_err(|e| format!("afiles required cols: {e}"))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?)))
                .map_err(|e| format!("required rows: {e}"))?;
            rows.filter_map(|r| r.ok()).collect()
        };
        for (col, _) in required {
            if col != "id" && !cols.contains(&col.as_str()) {
                return Err(format!("afiles required column without scan value: {col}"));
            }
        }
        let placeholders = (1..=cols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
        conn.execute(
            &format!("INSERT INTO afiles({}) VALUES({placeholders})", cols.join(",")),
            rusqlite::params_from_iter(vals.iter().map(|v| v.as_ref())),
        )
        .map_err(|e| format!("insert file {name}: {e}"))?;
        outcome.files_added += 1;
        let file_id = conn.last_insert_rowid();
        let mut thumb_done = false;
        if let Some(root) = cache_root {
            if thumb_key.len() >= 2 {
                if let Ok(thumb_path) = thumb_cache_path(root, library_id, album_id, &thumb_key, "jpg") {
                    let mut thumb_size_res: Option<u64> = None;
                    if !is_video {
                        let result = (|| -> Result<u64, String> {
                            if let Some(parent) = thumb_path.parent() {
                                std::fs::create_dir_all(parent).map_err(|e| format!("thumb dir: {e}"))?;
                            }
                            let img = image::open(&path).map_err(|e| format!("decode thumb: {e}"))?;
                            let scaled = img.thumbnail(256, 256);
                            let mut bytes = Vec::new();
                            let mut cursor = std::io::Cursor::new(&mut bytes);
                            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 80);
                            scaled.write_with_encoder(encoder).map_err(|e| format!("encode thumb: {e}"))?;
                            let tmp = thumb_path.with_extension(format!("jpg.tmp-{}", std::process::id()));
                            std::fs::write(&tmp, &bytes).map_err(|e| format!("write thumb: {e}"))?;
                            std::fs::rename(&tmp, &thumb_path).map_err(|e| format!("install thumb: {e}"))?;
                            Ok(bytes.len() as u64)
                        })();
                        if let Ok(size) = result {
                            thumb_size_res = Some(size);
                        }
                    }
                    if thumb_size_res.is_none() {
                        if let Some(callback) = fallback_thumb.as_deref_mut() {
                            if let Some(parent) = thumb_path.parent() {
                                let _ = std::fs::create_dir_all(parent);
                            }
                            if let Ok(size) = callback(&path, &thumb_path) {
                                thumb_size_res = Some(size);
                            }
                        }
                    }
                    if let Some(thumb_size) = thumb_size_res {
                        if has_column(&conn, "athumbs", "file_id") {
                            let mut tcols = vec!["file_id"];
                            let mut tvals: Vec<Box<dyn rusqlite::ToSql>> = vec![Box::new(file_id)];
                            if has_column(&conn, "athumbs", "thumb_key") {
                                tcols.push("thumb_key");
                                tvals.push(Box::new(thumb_key.clone()));
                            }
                            for (col, val) in [
                                ("error_code", 0i64),
                                ("thumb_mtime", modified.unwrap_or(0)),
                                ("thumb_size", thumb_size as i64),
                                ("updated_at", now),
                            ] {
                                if has_column(&conn, "athumbs", col) {
                                    tcols.push(col);
                                    tvals.push(Box::new(val));
                                }
                            }
                            let ph = (1..=tcols.len()).map(|i| format!("?{i}")).collect::<Vec<_>>().join(",");
                            if conn
                                .execute(
                                    &format!("INSERT INTO athumbs({}) VALUES({ph})", tcols.join(",")),
                                    rusqlite::params_from_iter(tvals.iter().map(|v| v.as_ref())),
                                )
                                .is_ok()
                            {
                                thumb_done = true;
                            }
                        }
                    }
                }
            }
        }
        if thumb_done {
            outcome.thumbs_generated += 1;
        } else {
            outcome.thumbs_pending += 1;
        }
    }
    if has_column(&conn, "albums", "total") {
        let _ = conn.execute(
            "UPDATE albums SET total=(SELECT COUNT(*) FROM afiles f JOIN afolders fo ON fo.id=f.folder_id WHERE fo.album_id=?1) WHERE id=?1",
            [album_id],
        );
    }
    let folders_now: u64 = conn
        .query_row("SELECT COUNT(*) FROM afolders WHERE album_id=?1", [album_id], |r| r.get::<_, i64>(0))
        .unwrap_or(existing_folders as i64) as u64;
    outcome.folders_added = folders_now.saturating_sub(existing_folders);
    Ok(outcome)
}

/// Album relink seam: remap an album root path and its folder subtree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AlbumRelinkPreview {
    pub album_id: i64,
    pub old_path: String,
    pub new_path: String,
    pub folder_count: u64,
    pub root_exists: bool,
}

pub fn album_accessibility(
    db_path: &std::path::Path,
    album_id: i64,
) -> Result<Option<(String, bool)>, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let row: Option<String> = match conn.query_row(
        "SELECT path FROM albums WHERE id = ?1",
        [album_id],
        |r| r.get(0),
    ) {
        Ok(path) => Some(path),
        Err(rusqlite::Error::QueryReturnedNoRows) => None,
        Err(e) => return Err(format!("album path: {e}")),
    };
    Ok(row.map(|path| {
        let exists = std::path::Path::new(&path).exists();
        (path, exists)
    }))
}

pub fn preview_album_relink(
    db_path: &std::path::Path,
    album_id: i64,
    new_root: &std::path::Path,
) -> Result<AlbumRelinkPreview, String> {
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
    let old_path: String = conn
        .query_row("SELECT path FROM albums WHERE id = ?1", [album_id], |r| r.get(0))
        .map_err(|e| format!("album {album_id}: {e}"))?;
    let folder_count: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM afolders WHERE album_id = ?1",
            [album_id],
            |r| r.get(0),
        )
        .map_err(|e| format!("album folders: {e}"))?;
    let new_path = new_root.to_string_lossy().into_owned();
    Ok(AlbumRelinkPreview {
        album_id,
        old_path,
        root_exists: new_root.exists(),
        new_path,
        folder_count: folder_count as u64,
    })
}

pub fn relink_album(
    db_path: &std::path::Path,
    album_id: i64,
    new_root: &std::path::Path,
) -> Result<usize, String> {
    let mut conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let tx = conn.transaction().map_err(|e| format!("begin relink: {e}"))?;
    let old_path: String = tx
        .query_row("SELECT path FROM albums WHERE id = ?1", [album_id], |r| r.get(0))
        .map_err(|e| format!("album {album_id}: {e}"))?;
    let new_path = new_root.to_string_lossy().into_owned();
    if old_path == new_path {
        return Ok(0);
    }
    let mut stmt = tx
        .prepare("SELECT id, path FROM afolders WHERE album_id = ?1")
        .map_err(|e| format!("select folders: {e}"))?;
    let folders: Vec<(i64, String)> = stmt
        .query_map([album_id], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|e| format!("folders rows: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("folders decode: {e}"))?;
    drop(stmt);
    let mut updated = 0usize;
    for (folder_id, path) in folders {
        let suffix = path
            .strip_prefix(&old_path)
            .unwrap_or("")
            .trim_start_matches('/');
        let mapped = if suffix.is_empty() {
            new_path.clone()
        } else {
            format!("{}/{}", new_path.trim_end_matches('/'), suffix)
        };
        updated += tx
            .execute(
                "UPDATE afolders SET path = ?1 WHERE id = ?2",
                rusqlite::params![mapped, folder_id],
            )
            .map_err(|e| format!("update folder {folder_id}: {e}"))?;
    }
    tx.execute(
        "UPDATE albums SET path = ?1 WHERE id = ?2",
        rusqlite::params![new_path, album_id],
    )
    .map_err(|e| format!("update album: {e}"))?;
    tx.commit().map_err(|e| format!("commit relink: {e}"))?;
    Ok(updated)
}

/// Minimal file-backed library registry for Rune library management.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryEntry {
    pub id: i64,
    pub name: String,
    pub path: String,
    pub hidden: bool,
    pub order: i64,
}

pub struct LibraryStore;

impl LibraryStore {
    fn load(path: &std::path::Path) -> Result<Vec<LibraryEntry>, String> {
        let Ok(body) = std::fs::read_to_string(path) else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for line in body.lines().filter(|line| !line.trim().is_empty()) {
            let cols: Vec<&str> = line.split('\t').collect();
            if cols.len() != 5 {
                return Err(format!("bad library line: {line}"));
            }
            out.push(LibraryEntry {
                id: cols[0].parse().map_err(|_| format!("bad library id: {}", cols[0]))?,
                name: cols[1].to_string(),
                path: cols[2].to_string(),
                hidden: cols[3] == "1",
                order: cols[4].parse().map_err(|_| format!("bad library order: {}", cols[4]))?,
            });
        }
        Ok(out)
    }

    fn save(path: &std::path::Path, entries: &[LibraryEntry]) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("create {}: {}", parent.display(), e))?;
        }
        let mut body = String::new();
        for e in entries {
            body.push_str(&format!(
                "{}\t{}\t{}\t{}\t{}\n",
                e.id, e.name, e.path, if e.hidden { 1 } else { 0 }, e.order
            ));
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, body).map_err(|e| format!("write libraries: {e}"))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("install libraries: {e}"))
    }

    pub fn list(path: &std::path::Path) -> Result<Vec<LibraryEntry>, String> {
        let mut entries = Self::load(path)?;
        entries.sort_by_key(|e| (e.order, e.id));
        Ok(entries)
    }

    pub fn add(path: &std::path::Path, name: &str, root: &str) -> Result<i64, String> {
        if name.trim().is_empty() || root.trim().is_empty() {
            return Err("library name and path are required".to_string());
        }
        let mut entries = Self::load(path)?;
        let id = entries.iter().map(|e| e.id).max().unwrap_or(0) + 1;
        let order = entries.iter().map(|e| e.order).max().unwrap_or(0) + 1;
        entries.push(LibraryEntry {
            id,
            name: name.to_string(),
            path: root.to_string(),
            hidden: false,
            order,
        });
        Self::save(path, &entries)?;
        Ok(id)
    }

    pub fn edit(
        path: &std::path::Path,
        id: i64,
        name: &str,
        root: &str,
    ) -> Result<bool, String> {
        let mut entries = Self::load(path)?;
        let Some(entry) = entries.iter_mut().find(|e| e.id == id) else {
            return Ok(false);
        };
        if name.trim().is_empty() || root.trim().is_empty() {
            return Err("library name and path are required".to_string());
        }
        entry.name = name.to_string();
        entry.path = root.to_string();
        Self::save(path, &entries)?;
        Ok(true)
    }

    pub fn remove(path: &std::path::Path, id: i64) -> Result<bool, String> {
        let mut entries = Self::load(path)?;
        let before = entries.len();
        entries.retain(|e| e.id != id);
        let changed = entries.len() != before;
        if changed {
            Self::save(path, &entries)?;
        }
        Ok(changed)
    }

    pub fn set_hidden(path: &std::path::Path, id: i64, hidden: bool) -> Result<bool, String> {
        let mut entries = Self::load(path)?;
        let Some(entry) = entries.iter_mut().find(|e| e.id == id) else {
            return Ok(false);
        };
        entry.hidden = hidden;
        Self::save(path, &entries)?;
        Ok(true)
    }

    pub fn reorder(path: &std::path::Path, id: i64, order: i64) -> Result<bool, String> {
        let mut entries = Self::load(path)?;
        let Some(entry) = entries.iter_mut().find(|e| e.id == id) else {
            return Ok(false);
        };
        entry.order = order;
        Self::save(path, &entries)?;
        Ok(true)
    }
}

/// Import XMP rating from a sidecar and optionally update afiles.rating.
pub fn import_xmp_rating(
    db_path: &std::path::Path,
    file_id: i64,
    image: &std::path::Path,
) -> Result<Option<u8>, String> {
    let Some(body) = XmpSidecar::read(image)? else {
        return Ok(None);
    };
    let start = body.find("xmp:Rating=\"").map(|i| i + "xmp:Rating=\"".len());
    let Some(start) = start else {
        return Ok(None);
    };
    let rest = &body[start..];
    let end = rest.find('"').unwrap_or(rest.len());
    let rating: u8 = rest[..end]
        .parse()
        .map_err(|_| "invalid xmp:Rating".to_string())?;
    if rating > 5 {
        return Err(format!("invalid xmp rating: {rating}"));
    }
    let conn = rusqlite::Connection::open(db_path)
        .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
    let has_rating: bool = conn
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('afiles') WHERE name='rating')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(false);
    if !has_rating {
        return Err("afiles.rating column missing".to_string());
    }
    conn.execute(
        "UPDATE afiles SET rating = ?1 WHERE id = ?2",
        rusqlite::params![rating as i64, file_id],
    )
    .map_err(|e| format!("update rating {file_id}: {e}"))?;
    Ok(Some(rating))
}

/// Read/write XMP import/auto-write settings in a simple two-line file.
pub fn xmp_settings(path: &std::path::Path) -> (bool, bool) {
    let Ok(body) = std::fs::read_to_string(path) else {
        return (false, false);
    };
    let flag = |key: &str| {
        body.lines().any(|line| {
            let mut parts = line.split('=');
            parts.next() == Some(key) && matches!(parts.next().map(str::trim), Some("1" | "true" | "on"))
        })
    };
    (flag("auto_import"), flag("auto_write"))
}

pub fn save_xmp_settings(
    path: &std::path::Path,
    auto_import: bool,
    auto_write: bool,
) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("create {}: {}", parent.display(), e))?;
    }
    let body = format!(
        "auto_import={}\nauto_write={}\n",
        if auto_import { 1 } else { 0 },
        if auto_write { 1 } else { 0 }
    );
    std::fs::write(path, body).map_err(|e| format!("write xmp settings: {e}"))
}

/// Person/face administration seam (R5 person list/rename/delete/faces).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonSummary {
    pub id: i64,
    pub name: String,
    pub face_count: u64,
    pub file_count: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FaceRecord {
    pub id: i64,
    pub file_id: i64,
    pub bbox: String,
    pub person_id: Option<i64>,
}

pub struct PersonStore;

impl PersonStore {
    fn ensure(conn: &rusqlite::Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS persons (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL); \
             CREATE TABLE IF NOT EXISTS faces (id INTEGER PRIMARY KEY AUTOINCREMENT, file_id INTEGER NOT NULL, bbox TEXT, embedding BLOB, created_at INTEGER, person_id INTEGER);",
        )
        .map_err(|e| format!("ensure person tables: {e}"))
    }

    pub fn list(db_path: &std::path::Path) -> Result<Vec<PersonSummary>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let mut stmt = conn
            .prepare("SELECT p.id, p.name, COUNT(f.id), COUNT(DISTINCT f.file_id) FROM persons p LEFT JOIN faces f ON f.person_id = p.id GROUP BY p.id ORDER BY p.id")
            .map_err(|e| format!("person list: {e}"))?;
        stmt.query_map([], |r| {
            Ok(PersonSummary {
                id: r.get(0)?,
                name: r.get(1)?,
                face_count: r.get::<_, i64>(2)? as u64,
                file_count: r.get::<_, i64>(3)? as u64,
            })
        })
        .map_err(|e| format!("person rows: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("person decode: {e}"))
    }

    pub fn rename(db_path: &std::path::Path, person_id: i64, name: &str) -> Result<bool, String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("person name is required".to_string());
        }
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let changed = conn
            .execute("UPDATE persons SET name = ?1 WHERE id = ?2", rusqlite::params![name, person_id])
            .map_err(|e| format!("rename person {person_id}: {e}"))?;
        Ok(changed > 0)
    }

    pub fn delete(db_path: &std::path::Path, person_id: i64) -> Result<bool, String> {
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let tx = conn.transaction().map_err(|e| format!("begin person delete: {e}"))?;
        tx.execute("UPDATE faces SET person_id = NULL WHERE person_id = ?1", [person_id])
            .map_err(|e| format!("unassign faces: {e}"))?;
        let changed = tx
            .execute("DELETE FROM persons WHERE id = ?1", [person_id])
            .map_err(|e| format!("delete person {person_id}: {e}"))?;
        tx.commit().map_err(|e| format!("commit person delete: {e}"))?;
        Ok(changed > 0)
    }

    pub fn merge(
        db_path: &std::path::Path,
        source_id: i64,
        target_id: i64,
    ) -> Result<u64, String> {
        if source_id == target_id {
            return Err("cannot merge a person into itself".to_string());
        }
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let tx = conn.transaction().map_err(|e| format!("begin merge: {e}"))?;
        for id in [source_id, target_id] {
            let exists: bool = tx
                .query_row("SELECT EXISTS(SELECT 1 FROM persons WHERE id=?1)", [id], |r| r.get(0))
                .map_err(|e| format!("check person {id}: {e}"))?;
            if !exists {
                return Err(format!("person not found: {id}"));
            }
        }
        let moved = tx
            .execute(
                "UPDATE faces SET person_id = ?1 WHERE person_id = ?2",
                rusqlite::params![target_id, source_id],
            )
            .map_err(|e| format!("move faces: {e}"))?;
        tx.execute("DELETE FROM persons WHERE id = ?1", [source_id])
            .map_err(|e| format!("delete merged person: {e}"))?;
        tx.commit().map_err(|e| format!("commit merge: {e}"))?;
        Ok(moved as u64)
    }

    pub fn faces_for_person(
        db_path: &std::path::Path,
        person_id: i64,
    ) -> Result<Vec<FaceRecord>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let mut stmt = conn
            .prepare("SELECT id, file_id, COALESCE(bbox,''), person_id FROM faces WHERE person_id = ?1 ORDER BY id")
            .map_err(|e| format!("person faces query: {e}"))?;
        stmt.query_map([person_id], |r| {
            Ok(FaceRecord {
                id: r.get(0)?,
                file_id: r.get(1)?,
                bbox: r.get(2)?,
                person_id: r.get(3)?,
            })
        })
        .map_err(|e| format!("person faces rows: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("person faces decode: {e}"))
    }

    pub fn faces_for_file(
        db_path: &std::path::Path,
        file_id: i64,
    ) -> Result<Vec<FaceRecord>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let mut stmt = conn
            .prepare("SELECT id, file_id, COALESCE(bbox,''), person_id FROM faces WHERE file_id = ?1 ORDER BY id")
            .map_err(|e| format!("faces query: {e}"))?;
        stmt.query_map([file_id], |r| {
            Ok(FaceRecord {
                id: r.get(0)?,
                file_id: r.get(1)?,
                bbox: r.get(2)?,
                person_id: r.get(3)?,
            })
        })
        .map_err(|e| format!("faces rows: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("faces decode: {e}"))
    }

    pub fn stats(db_path: &std::path::Path) -> Result<(u64, u64, u64), String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open {}: {}", db_path.display(), e))?;
        Self::ensure(&conn)?;
        let persons: i64 = conn
            .query_row("SELECT COUNT(*) FROM persons", [], |r| r.get(0))
            .map_err(|e| format!("person count: {e}"))?;
        let faces: i64 = conn
            .query_row("SELECT COUNT(*) FROM faces", [], |r| r.get(0))
            .map_err(|e| format!("face count: {e}"))?;
        let assigned: i64 = conn
            .query_row("SELECT COUNT(*) FROM faces WHERE person_id IS NOT NULL", [], |r| r.get(0))
            .map_err(|e| format!("assigned face count: {e}"))?;
        Ok((persons as u64, faces as u64, assigned as u64))
    }
}

/// AI model status (local files only; downloader remains explicit/not wired).
pub fn ai_model_status(model_dir: &std::path::Path) -> Vec<(String, Option<u64>)> {
    ["vision_model.onnx", "text_model.onnx", "tokenizer.json", "det_500m.onnx", "w600k_mbf.onnx"]
        .into_iter()
        .map(|name| {
            let size = std::fs::metadata(model_dir.join(name)).ok().map(|m| m.len());
            (name.to_string(), size)
        })
        .collect()
}

/// Injected local model installer (test hook for the download seam; copy only).
pub fn ai_install_model(
    source: &std::path::Path,
    model_dir: &std::path::Path,
    name: &str,
) -> Result<u64, String> {
    if !matches!(
        name,
        "vision_model.onnx" | "text_model.onnx" | "tokenizer.json" | "det_500m.onnx" | "w600k_mbf.onnx"
    ) {
        return Err(format!("unsupported model file: {name}"));
    }
    fs_mutation_guard(model_dir)?;
    fs_mutation_guard(&model_dir.join(name))?;
    std::fs::create_dir_all(model_dir)
        .map_err(|e| format!("create model dir {}: {e}", model_dir.display()))?;
    let bytes = std::fs::read(source)
        .map_err(|e| format!("read model source {}: {e}", source.display()))?;
    let dest = model_dir.join(name);
    let tmp = model_dir.join(format!(".{name}.tmp-{}", std::process::id()));
    std::fs::write(&tmp, &bytes).map_err(|e| format!("write model temp: {e}"))?;
    std::fs::rename(&tmp, &dest).map_err(|e| format!("install model: {e}"))?;
    Ok(bytes.len() as u64)
}

/// Download an AI model over an injectable HTTP (or file://) URL seam.
/// Saves to `model_dir/name` atomically; cancellation or validation failure
/// removes the temp file and leaves any existing destination untouched.
pub fn ai_model_total_size(base_or_url: &str, name: &str) -> Option<u64> {
    let suffix = format!("/{name}");
    let is_full = (base_or_url.starts_with("http://")
        || base_or_url.starts_with("https://")
        || base_or_url.starts_with("file://"))
        && base_or_url.ends_with(&suffix);
    let url = if is_full { base_or_url.to_string() } else { format!("{}/{}", base_or_url.trim_end_matches('/'), name) };
    if let Some(path) = url.strip_prefix("file://") {
        return std::fs::metadata(path).ok().map(|m| m.len());
    }
    ureq::head(&url).call().ok()
        .and_then(|r| r.headers().get("content-length").and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok()))
}

pub fn ai_download_model_url<F>(
    base_or_url: &str,
    model_dir: &std::path::Path,
    name: &str,
    expected_sha256: Option<&str>,
    cancel: F,
) -> Result<u64, String>
where
    F: Fn(u64) -> bool,
{
    if !matches!(
        name,
        "vision_model.onnx" | "text_model.onnx" | "tokenizer.json" | "det_500m.onnx" | "w600k_mbf.onnx"
    ) {
        return Err(format!("unsupported model file: {name}"));
    }
    fs_mutation_guard(model_dir)?;
    fs_mutation_guard(&model_dir.join(name))?;
    std::fs::create_dir_all(model_dir)
        .map_err(|e| format!("create model dir {}: {e}", model_dir.display()))?;
    let suffix = format!("/{name}");
    let is_full = (base_or_url.starts_with("http://")
        || base_or_url.starts_with("https://")
        || base_or_url.starts_with("file://"))
        && base_or_url.ends_with(&suffix);
    let url = if is_full {
        base_or_url.to_string()
    } else {
        format!("{}/{}", base_or_url.trim_end_matches('/'), name)
    };
    let tmp = model_dir.join(format!(".{name}.tmp-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut written = 0u64;
    let write_chunk = |file: &mut std::fs::File, bytes: &[u8], written: &mut u64| -> Result<(), String> {
        use std::io::Write;
        if cancel(*written) {
            return Err(format!("cancelled after {written} bytes"));
        }
        file.write_all(bytes).map_err(|e| format!("write model temp: {e}"))?;
        *written += bytes.len() as u64;
        if cancel(*written) {
            return Err(format!("cancelled after {written} bytes"));
        }
        Ok(())
    };
    let result: Result<(), String> = (|| {
        use std::io::{Read, Write};
        let mut file = std::fs::File::create(&tmp).map_err(|e| format!("create model temp: {e}"))?;
        if let Some(path) = url.strip_prefix("file://") {
            let mut src = std::fs::File::open(path).map_err(|e| format!("open file url {path}: {e}"))?;
            let mut buf = [0u8; 8192];
            loop {
                let n = src.read(&mut buf).map_err(|e| format!("read file url: {e}"))?;
                if n == 0 { break; }
                write_chunk(&mut file, &buf[..n], &mut written)?;
            }
        } else if url.starts_with("http://") || url.starts_with("https://") {
            let mut response = ureq::get(&url)
                .call()
                .map_err(|e| format!("HTTP request {url}: {e}"))?;
            let expected_len = response
                .headers()
                .get("content-length")
                .and_then(|v| v.to_str().ok())
                .and_then(|v| v.parse::<u64>().ok());
            let mut reader = response.body_mut().as_reader();
            let mut buf = [0u8; 8192];
            loop {
                let n = reader.read(&mut buf).map_err(|e| format!("read HTTP body: {e}"))?;
                if n == 0 { break; }
                write_chunk(&mut file, &buf[..n], &mut written)?;
            }
            if let Some(len) = expected_len
                && len != written
            {
                return Err(format!("size mismatch: expected {len}, got {written}"));
            }
        } else {
            return Err(format!("unsupported model URL for {name}; use https://, http:// or file://"));
        }
        file.flush().map_err(|e| format!("flush model temp: {e}"))?;
        if written == 0 {
            return Err("empty model download".to_string());
        }
        if let Some(expected) = expected_sha256 {
            use sha2::{Digest, Sha256};
            let bytes = std::fs::read(&tmp).map_err(|e| format!("hash model temp: {e}"))?;
            let got: String = Sha256::digest(&bytes).iter().map(|b| format!("{b:02x}")).collect();
            if got != expected.to_ascii_lowercase() {
                return Err(format!("sha256 mismatch: expected {expected}, got {got}"));
            }
        }
        std::fs::rename(&tmp, model_dir.join(name)).map_err(|e| format!("install model: {e}"))?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&tmp);
        return Err(error);
    }
    Ok(written)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoProbeInfo {
    pub width: u32,
    pub height: u32,
    pub duration_ms: u64,
    pub codec: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoPrepareOutcome {
    pub cache_path: PathBuf,
    pub bytes: u64,
    pub valid: bool,
    pub reused: bool,
    pub transcoded: bool,
    pub probe: VideoProbeInfo,
}

/// Lap video cache filename: FNV-1a of source path + size + mtime seconds.
pub fn video_cache_name(path: &std::path::Path) -> String {
    let meta = std::fs::metadata(path).ok();
    let size = meta.as_ref().map(|m| m.len()).unwrap_or(0);
    let mtime = meta
        .as_ref()
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut h: u64 = 0xcbf29ce484222325;
    for b in path.to_string_lossy().as_bytes() {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    format!("{h:x}_{size}_{mtime}.mp4")
}

pub fn probe_video_basic(
    ffprobe: &std::path::Path,
    input: &std::path::Path,
) -> Result<VideoProbeInfo, String> {
    let out = std::process::Command::new(ffprobe)
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries",
               "stream=width,height,codec_name:format=duration", "-of",
               "default=noprint_wrappers=1"])
        .arg(input)
        .output()
        .map_err(|e| format!("ffprobe: {e}"))?;
    if !out.status.success() {
        return Err(format!("ffprobe failed for {}", input.display()));
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut width = 0u32;
    let mut height = 0u32;
    let mut codec = String::new();
    let mut duration_ms = 0u64;
    for line in text.lines() {
        if let Some(v) = line.strip_prefix("width=") { width = v.parse().unwrap_or(0); }
        if let Some(v) = line.strip_prefix("height=") { height = v.parse().unwrap_or(0); }
        if let Some(v) = line.strip_prefix("codec_name=") { codec = v.to_string(); }
        if let Some(v) = line.strip_prefix("duration=") {
            duration_ms = v.parse::<f64>().map(|s| (s * 1000.0) as u64).unwrap_or(0);
        }
    }
    if width == 0 || height == 0 {
        return Err("ffprobe returned no video stream dimensions".to_string());
    }
    Ok(VideoProbeInfo { width, height, duration_ms, codec })
}

/// Prepare/remux a video into Lap's video cache semantics: prepared MP4 must
/// exceed 32KB to be considered valid; existing valid cache is reused.
pub fn prepare_video_cache<F>(
    ffmpeg: &std::path::Path,
    ffprobe: &std::path::Path,
    input: &std::path::Path,
    cache_dir: &std::path::Path,
    cancel: F,
) -> Result<VideoPrepareOutcome, String>
where
    F: Fn() -> bool,
{
    if !input.is_file() {
        return Err(format!("video input not found: {}", input.display()));
    }
    if cancel() {
        return Err("cancelled before prepare".to_string());
    }
    fs_mutation_guard(cache_dir)?;
    std::fs::create_dir_all(cache_dir)
        .map_err(|e| format!("create video cache {}: {e}", cache_dir.display()))?;
    let name = video_cache_name(input);
    let dest = cache_dir.join(&name);
    let probe = probe_video_basic(ffprobe, input)?;
    if let Ok(meta) = std::fs::metadata(&dest) {
        if meta.len() > 32 * 1024 {
            return Ok(VideoPrepareOutcome {
                cache_path: dest, bytes: meta.len(), valid: true, reused: true, transcoded: false, probe,
            });
        }
        let _ = std::fs::remove_file(&dest);
    }
    let tmp = cache_dir.join(format!("{name}.{}.tmp", std::process::id()));
    let mut transcoded = false;
    let remux = std::process::Command::new(ffmpeg)
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(input)
        .args(["-map", "0:v:0", "-map", "0:a:0?", "-c:v", "copy", "-c:a", "copy", "-movflags", "+faststart", "-f", "mp4"])
        .arg(&tmp)
        .status()
        .map_err(|e| format!("ffmpeg prepare: {e}"))?;
    let mut bytes = if remux.success() { std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0) } else { 0 };
    if !remux.success() || bytes <= 32 * 1024 {
        let _ = std::fs::remove_file(&tmp);
        if cancel() {
            return Err("cancelled before transcode".to_string());
        }
        let transcode = std::process::Command::new(ffmpeg)
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(input)
            .args(["-map", "0:v:0", "-map", "0:a:0?", "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-movflags", "+faststart", "-f", "mp4"])
            .arg(&tmp)
            .status()
            .map_err(|e| format!("ffmpeg transcode: {e}"))?;
        if !transcode.success() {
            let _ = std::fs::remove_file(&tmp);
            return Err(format!("ffmpeg prepare/transcode failed for {}", input.display()));
        }
        transcoded = true;
        bytes = std::fs::metadata(&tmp).map(|m| m.len()).unwrap_or(0);
    }
    if cancel() {
        let _ = std::fs::remove_file(&tmp);
        return Err("cancelled during prepare".to_string());
    }
    if bytes <= 32 * 1024 {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("prepared video below 32KB validation after transcode: {bytes} bytes"));
    }
    std::fs::rename(&tmp, &dest).map_err(|e| format!("install video cache: {e}"))?;
    Ok(VideoPrepareOutcome { cache_path: dest, bytes, valid: true, reused: false, transcoded, probe })
}

pub fn clear_video_cache(cache_dir: &std::path::Path) -> (u64, u64) {
    if let Err(e) = fs_mutation_guard(cache_dir) {
        eprintln!("{e}");
        return (0, 0);
    }
    let mut files = Vec::new();
    walk_cache_files(cache_dir, &mut files);
    let mut removed = 0u64;
    let mut bytes = 0u64;
    for (path, size) in files {
        if std::fs::remove_file(&path).is_ok() {
            removed += 1;
            bytes += size;
        }
    }
    (removed, bytes)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DirThumbStats {
    pub visited: u64,
    pub written: u64,
    pub skipped: u64,
}

/// Recursive visible-image directory thumbnail generation (Lap semantics:
/// preserve relative path with `.jpg` extension under output_dir).
#[allow(clippy::type_complexity)]
pub fn generate_directory_thumbnails(
    dir: &std::path::Path,
    output_dir: &std::path::Path,
    size: u32,
    mut fallback: Option<&mut dyn FnMut(&std::path::Path, &std::path::Path, &str) -> Result<u64, String>>,
) -> Result<DirThumbStats, String> {
    if !dir.is_dir() {
        return Err(format!("directory not found: {}", dir.display()));
    }
    fs_mutation_guard(output_dir)?;
    std::fs::create_dir_all(output_dir).map_err(|e| format!("create dir thumbs: {e}"))?;
    #[allow(clippy::type_complexity)]
    fn walk(src: &std::path::Path, root: &std::path::Path, out_root: &std::path::Path, size: u32, stats: &mut DirThumbStats, fallback: &mut Option<&mut dyn FnMut(&std::path::Path, &std::path::Path, &str) -> Result<u64, String>>) -> Result<(), String> {
        let entries = std::fs::read_dir(src).map_err(|e| format!("read dir {}: {e}", src.display()))?;
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            if name.starts_with('.') { continue; }
            let Ok(meta) = std::fs::symlink_metadata(&path) else { continue };
            if meta.is_dir() {
                walk(&path, root, out_root, size, stats, fallback)?;
                continue;
            }
            if !meta.is_file() { continue; }
            let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
            if !matches!(ext.as_str(), "jpg" | "jpeg" | "png" | "webp" | "gif" | "bmp" | "tif" | "tiff" | "heic" | "heif" | "avif" | "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw") {
                continue;
            }
            stats.visited += 1;
            let rel = path.strip_prefix(root).unwrap_or(&path);
            let target = out_root.join(rel).with_extension("jpg");
            let Ok(img) = image::open(&path) else {
                if let Some(cb) = fallback.as_deref_mut() {
                    if cb(&path, &target, &ext).is_ok() { stats.written += 1; } else { stats.skipped += 1; }
                } else { stats.skipped += 1; }
                continue;
            };
            let scaled = img.thumbnail(size, size);
            if let Some(parent) = target.parent() { let _ = std::fs::create_dir_all(parent); }
            let tmp = target.with_extension(format!("jpg.tmp-{}", std::process::id()));
            let mut bytes = Vec::new();
            let mut cursor = std::io::Cursor::new(&mut bytes);
            let encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(&mut cursor, 80);
            if scaled.write_with_encoder(encoder).is_err() || std::fs::write(&tmp, &bytes).is_err() || std::fs::rename(&tmp, &target).is_err() {
                stats.skipped += 1;
                continue;
            }
            stats.written += 1;
        }
        Ok(())
    }
    let mut stats = DirThumbStats::default();
    walk(dir, dir, output_dir, size, &mut stats, &mut fallback)?;
    Ok(stats)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CacheMigrationOutcome {
    pub files: u64,
    pub bytes: u64,
    pub copied: u64,
    pub cancelled: bool,
    pub source_missing_allowed: bool,
}

pub fn cache_migration_count(root: &std::path::Path) -> (u64, u64) {
    let mut files = Vec::new();
    walk_cache_files(root, &mut files);
    (files.len() as u64, files.iter().map(|(_, s)| *s).sum())
}

/// Move a thumbnail cache tree into target_dir, preserving relative paths.
/// Cancellation or errors leave source intact; target overlap/symlink rejected.
pub fn migrate_cache_dir<F>(
    source: &std::path::Path,
    target: &std::path::Path,
    allow_missing_source: bool,
    cancel: F,
) -> Result<CacheMigrationOutcome, String>
where
    F: Fn() -> bool,
{
    if source == target || source.starts_with(target) || target.starts_with(source) {
        return Err("cache migration target overlaps source".to_string());
    }
    fs_mutation_guard(source)?;
    fs_mutation_guard(target)?;
    if !source.exists() {
        if allow_missing_source {
            std::fs::create_dir_all(target).map_err(|e| format!("create target: {e}"))?;
            return Ok(CacheMigrationOutcome { source_missing_allowed: true, ..Default::default() });
        }
        return Err(format!("cache source unavailable: {}", source.display()));
    }
    if std::fs::symlink_metadata(target).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err("cache target must not be a symlink".to_string());
    }
    let (total_files, total_bytes) = cache_migration_count(source);
    let mut files = Vec::new();
    walk_cache_files(source, &mut files);
    std::fs::create_dir_all(target).map_err(|e| format!("create target: {e}"))?;
    let mut copied = 0u64;
    let mut bytes = 0u64;
    for (path, size) in &files {
        if cancel() {
            return Ok(CacheMigrationOutcome { files: total_files, bytes: total_bytes, copied, cancelled: true, source_missing_allowed: false });
        }
        let rel = path.strip_prefix(source).map_err(|e| format!("relative cache path: {e}"))?;
        let dest = target.join(rel);
        if let Some(parent) = dest.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("create cache dir: {e}"))?; }
        let tmp = dest.with_extension(format!("tmp-{}", std::process::id()));
        std::fs::copy(path, &tmp).map_err(|e| format!("copy cache {}: {e}", path.display()))?;
        std::fs::rename(&tmp, &dest).map_err(|e| format!("install cache {}: {e}", dest.display()))?;
        copied += 1;
        bytes += *size;
    }
    for (path, _) in &files {
        std::fs::remove_file(path).map_err(|e| format!("remove migrated source {}: {e}", path.display()))?;
    }
    let mut dirs = Vec::new();
    fn collect_dirs(dir: &std::path::Path, out: &mut Vec<std::path::PathBuf>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() { collect_dirs(&p, out); out.push(p); }
        }
    }
    collect_dirs(source, &mut dirs);
    for d in dirs { let _ = std::fs::remove_dir(d); }
    Ok(CacheMigrationOutcome { files: total_files, bytes, copied, cancelled: false, source_missing_allowed: false })
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DbHealth {
    pub quick_check: String,
    pub corrupted: bool,
    pub user_version: i64,
    pub files: u64,
    pub bytes: u64,
}

pub fn database_health(db_path: &std::path::Path) -> Result<DbHealth, String> {
    let conn = rusqlite::Connection::open_with_flags(
        db_path,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    ).map_err(|e| format!("open db: {e}"))?;
    let quick_check: String = conn.query_row("PRAGMA quick_check", [], |r| r.get(0))
        .map_err(|e| format!("quick_check: {e}"))?;
    let user_version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap_or(0);
    let files: i64 = conn.query_row("SELECT COUNT(*) FROM afiles", [], |r| r.get(0)).unwrap_or(0);
    let bytes = std::fs::metadata(db_path).map(|m| m.len()).unwrap_or(0);
    Ok(DbHealth {
        corrupted: !quick_check.eq_ignore_ascii_case("ok"),
        quick_check, user_version, files: files.max(0) as u64, bytes,
    })
}

pub fn path_accessibility(path: &std::path::Path) -> Result<(bool, bool, bool, bool), String> {
    let meta = std::fs::metadata(path).map_err(|e| format!("stat {}: {e}", path.display()))?;
    let is_dir = meta.is_dir();
    let readable = std::fs::File::open(path).is_ok();
    let writable = if is_dir {
        std::fs::metadata(path).map(|m| !m.permissions().readonly()).unwrap_or(false)
    } else {
        std::fs::OpenOptions::new().write(true).open(path).is_ok()
    };
    Ok((true, is_dir, readable, writable))
}

pub struct TagStore;

impl TagStore {
    fn validate_tag(tag: &str) -> Result<Vec<String>, String> {
        let trimmed = tag.trim();
        if trimmed.is_empty() || trimmed.contains('\\') {
            return Err(format!("invalid tag: {tag}"));
        }
        let parts: Vec<String> = trimmed
            .split('/')
            .map(|part| part.trim().to_string())
            .collect();
        if parts.iter().any(|part| part.is_empty()) {
            return Err(format!("invalid tag: {tag}"));
        }
        Ok(parts)
    }

    fn find_or_create_tag(
        tx: &rusqlite::Transaction<'_>,
        parts: &[String],
    ) -> Result<i64, String> {
        let mut parent: Option<i64> = None;
        for part in parts {
            let existing: Option<i64> = match tx.query_row(
                "SELECT id FROM atags WHERE name = ?1 COLLATE NOCASE AND parent_id IS ?2",
                rusqlite::params![part, parent],
                |row| row.get(0),
            ) {
                Ok(id) => Some(id),
                Err(rusqlite::Error::QueryReturnedNoRows) => None,
                Err(error) => return Err(format!("find tag {part}: {error}")),
            };
            let id = match existing {
                Some(id) => id,
                None => {
                    tx.execute(
                        "INSERT INTO atags(name, parent_id) VALUES(?1, ?2)",
                        rusqlite::params![part, parent],
                    )
                    .map_err(|e| format!("insert tag {part}: {e}"))?;
                    tx.last_insert_rowid()
                }
            };
            parent = Some(id);
        }
        parent.ok_or_else(|| "invalid tag path".to_string())
    }

    fn find_tag(
        conn: &rusqlite::Connection,
        parts: &[String],
    ) -> Result<Option<i64>, String> {
        let mut parent: Option<i64> = None;
        for part in parts {
            let found: Option<i64> = match conn.query_row(
                "SELECT id FROM atags WHERE name = ?1 COLLATE NOCASE AND parent_id IS ?2",
                rusqlite::params![part, parent],
                |row| row.get(0),
            ) {
                Ok(id) => Some(id),
                Err(rusqlite::Error::QueryReturnedNoRows) => None,
                Err(error) => return Err(format!("find tag {part}: {error}")),
            };
            match found {
                Some(id) => parent = Some(id),
                None => return Ok(None),
            }
        }
        Ok(parent)
    }

    pub fn attach(db_path: &std::path::Path, file_id: i64, tag: &str) -> Result<bool, String> {
        let parts = Self::validate_tag(tag)?;
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS atags (\
               id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, \
               parent_id INTEGER REFERENCES atags(id) ON DELETE CASCADE, source TEXT); \
             CREATE TABLE IF NOT EXISTS afile_tags (\
               file_id INTEGER NOT NULL, tag_id INTEGER NOT NULL, \
               PRIMARY KEY (file_id, tag_id), \
               FOREIGN KEY (file_id) REFERENCES afiles(id) ON DELETE CASCADE, \
               FOREIGN KEY (tag_id) REFERENCES atags(id) ON DELETE CASCADE); \
             CREATE INDEX IF NOT EXISTS idx_afile_tags_file_id ON afile_tags(file_id); \
             CREATE INDEX IF NOT EXISTS idx_afile_tags_tag_id ON afile_tags(tag_id); \
             CREATE INDEX IF NOT EXISTS idx_atags_parent ON atags(parent_id); \
             CREATE UNIQUE INDEX IF NOT EXISTS uidx_atags_roots ON atags(name COLLATE NOCASE) WHERE parent_id IS NULL; \
             CREATE UNIQUE INDEX IF NOT EXISTS uidx_atags_siblings ON atags(parent_id, name COLLATE NOCASE) WHERE parent_id IS NOT NULL; \
             CREATE INDEX IF NOT EXISTS idx_atags_name_nocase ON atags(name COLLATE NOCASE);",
        )
        .map_err(|e| format!("ensure tag tables: {e}"))?;
        let tx = conn
            .transaction()
            .map_err(|e| format!("begin tag tx: {e}"))?;
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM afiles WHERE id = ?1)",
                [file_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("check file {file_id}: {e}"))?;
        if !exists {
            return Err(format!("file not found: {file_id}"));
        }
        let tag_id = Self::find_or_create_tag(&tx, &parts)?;
        let already: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM afile_tags WHERE file_id = ?1 AND tag_id = ?2)",
                rusqlite::params![file_id, tag_id],
                |row| row.get(0),
            )
            .map_err(|e| format!("check existing tag link: {e}"))?;
        if !already {
            tx.execute(
                "INSERT INTO afile_tags(file_id, tag_id) VALUES(?1, ?2)",
                rusqlite::params![file_id, tag_id],
            )
            .map_err(|e| format!("attach tag: {e}"))?;
        }
        tx.commit().map_err(|e| format!("commit tag tx: {e}"))?;
        Ok(!already)
    }

    fn ensure_schema(conn: &rusqlite::Connection) -> Result<(), String> {
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS atags (\
               id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL, \
               parent_id INTEGER REFERENCES atags(id) ON DELETE CASCADE, source TEXT); \
             CREATE TABLE IF NOT EXISTS afile_tags (\
               file_id INTEGER NOT NULL, tag_id INTEGER NOT NULL, \
               PRIMARY KEY (file_id, tag_id), \
               FOREIGN KEY (file_id) REFERENCES afiles(id) ON DELETE CASCADE, \
               FOREIGN KEY (tag_id) REFERENCES atags(id) ON DELETE CASCADE); \
             CREATE INDEX IF NOT EXISTS idx_afile_tags_file_id ON afile_tags(file_id); \
             CREATE INDEX IF NOT EXISTS idx_afile_tags_tag_id ON afile_tags(tag_id); \
             CREATE INDEX IF NOT EXISTS idx_atags_parent ON atags(parent_id); \
             CREATE UNIQUE INDEX IF NOT EXISTS uidx_atags_roots ON atags(name COLLATE NOCASE) WHERE parent_id IS NULL; \
             CREATE UNIQUE INDEX IF NOT EXISTS uidx_atags_siblings ON atags(parent_id, name COLLATE NOCASE) WHERE parent_id IS NOT NULL; \
             CREATE INDEX IF NOT EXISTS idx_atags_name_nocase ON atags(name COLLATE NOCASE);",
        )
        .map_err(|e| format!("ensure tag tables: {e}"))
    }

    fn tag_path(conn: &rusqlite::Connection, id: i64) -> Result<String, String> {
        let mut parts = Vec::new();
        let mut current = Some(id);
        let mut guard = 0;
        while let Some(tag_id) = current {
            guard += 1;
            if guard > 64 {
                return Err("tag hierarchy too deep".to_string());
            }
            let (name, parent): (String, Option<i64>) = conn
                .query_row(
                    "SELECT name, parent_id FROM atags WHERE id = ?1",
                    [tag_id],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .map_err(|e| format!("read tag {tag_id}: {e}"))?;
            parts.push(name);
            current = parent;
        }
        parts.reverse();
        Ok(parts.join("/"))
    }

    pub fn list(db_path: &std::path::Path, with_counts: bool) -> Result<Vec<(i64, String, u64)>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let mut stmt = conn
            .prepare("SELECT id FROM atags ORDER BY id")
            .map_err(|e| format!("list tags: {e}"))?;
        let ids: Vec<i64> = stmt
            .query_map([], |r| r.get(0))
            .map_err(|e| format!("list tags rows: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("list tags decode: {e}"))?;
        let mut out = Vec::new();
        for id in ids {
            let path = Self::tag_path(&conn, id)?;
            let count = if with_counts {
                conn.query_row(
                    "SELECT COUNT(*) FROM afile_tags WHERE tag_id = ?1",
                    [id],
                    |r| r.get::<_, i64>(0),
                )
                .map_err(|e| format!("tag count {id}: {e}"))? as u64
            } else {
                0
            };
            out.push((id, path, count));
        }
        Ok(out)
    }

    pub fn create(db_path: &std::path::Path, tag: &str) -> Result<i64, String> {
        let parts = Self::validate_tag(tag)?;
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let tx = conn.transaction().map_err(|e| format!("begin create tag: {e}"))?;
        let id = Self::find_or_create_tag(&tx, &parts)?;
        tx.commit().map_err(|e| format!("commit create tag: {e}"))?;
        Ok(id)
    }

    pub fn rename(db_path: &std::path::Path, tag_id: i64, new_name: &str) -> Result<bool, String> {
        let name = new_name.trim();
        if name.is_empty() || name.contains('/') || name.contains('\\') {
            return Err(format!("invalid tag name: {new_name}"));
        }
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let changed = conn
            .execute("UPDATE atags SET name = ?1 WHERE id = ?2", rusqlite::params![name, tag_id])
            .map_err(|e| format!("rename tag {tag_id}: {e}"))?;
        Ok(changed > 0)
    }

    pub fn delete(db_path: &std::path::Path, tag_id: i64) -> Result<bool, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        conn.execute_batch("PRAGMA foreign_keys = ON")
            .map_err(|e| format!("enable foreign keys: {e}"))?;
        let changed = conn
            .execute("DELETE FROM atags WHERE id = ?1", [tag_id])
            .map_err(|e| format!("delete tag {tag_id}: {e}"))?;
        Ok(changed > 0)
    }

    pub fn for_file(db_path: &std::path::Path, file_id: i64) -> Result<Vec<String>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let mut stmt = conn
            .prepare("SELECT tag_id FROM afile_tags WHERE file_id = ?1 ORDER BY tag_id")
            .map_err(|e| format!("file tags: {e}"))?;
        let ids: Vec<i64> = stmt
            .query_map([file_id], |r| r.get(0))
            .map_err(|e| format!("file tags rows: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("file tags decode: {e}"))?;
        ids.into_iter().map(|id| Self::tag_path(&conn, id)).collect()
    }

    pub fn name(db_path: &std::path::Path, tag_id: i64) -> Result<Option<String>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM atags WHERE id = ?1)",
                [tag_id],
                |r| r.get(0),
            )
            .map_err(|e| format!("check tag {tag_id}: {e}"))?;
        if !exists {
            return Ok(None);
        }
        Self::tag_path(&conn, tag_id).map(Some)
    }

    pub fn subtree(
        db_path: &std::path::Path,
        tag_id: i64,
    ) -> Result<Vec<(i64, String, u64)>, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let mut stmt = conn
            .prepare(
                "WITH RECURSIVE sub(id) AS (\
                   SELECT id FROM atags WHERE id = ?1 \
                   UNION ALL SELECT t.id FROM atags t JOIN sub ON t.parent_id = sub.id\
                 ) SELECT id FROM sub ORDER BY id",
            )
            .map_err(|e| format!("subtree prepare: {e}"))?;
        let ids: Vec<i64> = stmt
            .query_map([tag_id], |r| r.get(0))
            .map_err(|e| format!("subtree query: {e}"))?
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("subtree decode: {e}"))?;
        let mut out = Vec::new();
        for id in ids {
            let path = Self::tag_path(&conn, id)?;
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM afile_tags WHERE tag_id = ?1",
                    [id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("tag count {id}: {e}"))?;
            out.push((id, path, count as u64));
        }
        Ok(out)
    }

    pub fn move_to(
        db_path: &std::path::Path,
        tag_id: i64,
        new_parent: Option<i64>,
    ) -> Result<bool, String> {
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        if new_parent == Some(tag_id) {
            return Err("cannot move tag under itself".to_string());
        }
        if let Some(parent_id) = new_parent {
            let parent_exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM atags WHERE id = ?1)",
                    [parent_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("check parent {parent_id}: {e}"))?;
            if !parent_exists {
                return Err(format!("parent tag not found: {parent_id}"));
            }
            let descendant: bool = conn
                .query_row(
                    "WITH RECURSIVE sub(id) AS (\
                       SELECT id FROM atags WHERE id = ?1 \
                       UNION ALL SELECT t.id FROM atags t JOIN sub ON t.parent_id = sub.id\
                     ) SELECT EXISTS(SELECT 1 FROM sub WHERE id = ?2)",
                    rusqlite::params![tag_id, parent_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("check tag cycle: {e}"))?;
            if descendant {
                return Err("cannot move tag under its descendant".to_string());
            }
        }
        let changed = conn
            .execute(
                "UPDATE atags SET parent_id = ?1 WHERE id = ?2",
                rusqlite::params![new_parent, tag_id],
            )
            .map_err(|e| format!("move tag {tag_id}: {e}"))?;
        Ok(changed > 0)
    }

    pub fn delete_many(db_path: &std::path::Path, ids: &[i64]) -> Result<usize, String> {
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        conn.execute_batch("PRAGMA foreign_keys = ON")
            .map_err(|e| format!("enable foreign keys: {e}"))?;
        let tx = conn.transaction().map_err(|e| format!("begin delete tags: {e}"))?;
        let mut removed = 0usize;
        for id in ids {
            removed += tx
                .execute("DELETE FROM atags WHERE id = ?1", [id])
                .map_err(|e| format!("delete tag {id}: {e}"))?;
        }
        tx.commit().map_err(|e| format!("commit delete tags: {e}"))?;
        Ok(removed)
    }

    pub fn apply_to_files(
        db_path: &std::path::Path,
        file_ids: &[i64],
        tag: &str,
    ) -> Result<usize, String> {
        let parts = Self::validate_tag(tag)?;
        let mut conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        Self::ensure_schema(&conn)?;
        let tx = conn.transaction().map_err(|e| format!("begin apply tags: {e}"))?;
        let tag_id = Self::find_or_create_tag(&tx, &parts)?;
        let mut added = 0usize;
        for file_id in file_ids {
            let exists: bool = tx
                .query_row("SELECT EXISTS(SELECT 1 FROM afiles WHERE id = ?1)", [file_id], |r| r.get(0))
                .map_err(|e| format!("check file {file_id}: {e}"))?;
            if !exists {
                return Err(format!("file not found: {file_id}"));
            }
            let already: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM afile_tags WHERE file_id=?1 AND tag_id=?2)",
                    rusqlite::params![file_id, tag_id],
                    |r| r.get(0),
                )
                .map_err(|e| format!("check tag link: {e}"))?;
            if !already {
                tx.execute(
                    "INSERT INTO afile_tags(file_id, tag_id) VALUES(?1, ?2)",
                    rusqlite::params![file_id, tag_id],
                )
                .map_err(|e| format!("apply tag: {e}"))?;
                added += 1;
            }
        }
        tx.commit().map_err(|e| format!("commit apply tags: {e}"))?;
        Ok(added)
    }

    pub fn detach(db_path: &std::path::Path, file_id: i64, tag: &str) -> Result<bool, String> {
        let parts = Self::validate_tag(tag)?;
        let conn = rusqlite::Connection::open(db_path)
            .map_err(|e| format!("open writable {}: {}", db_path.display(), e))?;
        let has_tables: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name='afile_tags')",
                [],
                |row| row.get(0),
            )
            .map_err(|e| format!("inspect tag tables: {e}"))?;
        if !has_tables {
            return Ok(false);
        }
        let Some(tag_id) = Self::find_tag(&conn, &parts)? else {
            return Ok(false);
        };
        let changed = conn
            .execute(
                "DELETE FROM afile_tags WHERE file_id = ?1 AND tag_id = ?2",
                rusqlite::params![file_id, tag_id],
            )
            .map_err(|e| format!("detach tag: {e}"))?;
        Ok(changed > 0)
    }
}

/// Long-running thumbnail-cache migration backend (cancellable by operation id).
pub trait ThumbnailMigrationBackend {
    fn thumbnail_cache_migration_count(&self) -> Result<u64, String>;
    fn change_thumbnail_cache(
        &self,
        request: &ThumbnailMigrationRequest,
        operation_id: &str,
        progress: &mut dyn FnMut(MigrationProgress),
    ) -> Result<(), String>;
    fn cancel_thumbnail_cache_migration(&self, operation_id: &str) -> Result<bool, String>;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cancellation_token_propagates_to_clones() {
        let token = CancellationToken::new();
        let clone = token.clone();
        clone.cancel();
        assert!(token.is_cancelled());
        assert!(token.check().is_err());
    }

    #[test]
    fn official_import_info_serializes_with_frontend_keys() {
        let info = OfficialImportInfo {
            running: false,
            source_dir: Some("/tmp/official".to_string()),
            libraries: vec![OfficialLibraryInfo {
                id: "default".to_string(),
                name: "Default".to_string(),
                db_file_size: 42,
            }],
        };
        let json = serde_json::to_string(&info).unwrap();
        assert!(json.contains("\"sourceDir\""));
        assert!(json.contains("\"dbFileSize\":42"));
    }

    #[test]
    fn fake_backend_answers_files_query() {
        struct Fake;
        impl FileQueryBackend for Fake {
            fn query_files(&self, query: &FilesQuery) -> Result<Vec<FileRecord>, String> {
                assert_eq!(query.limit, 2);
                Ok(vec![FileRecord {
                    id: 7,
                    name: "a.jpg".to_string(),
                    folder_id: 1,
                    album_id: Some(3),
                    thumb_key: Some("abcdef".to_string()),
                    file_type: Some(1),
                    width: Some(800),
                    height: Some(600),
                    taken_date: Some(123),
                    ..Default::default()
                }])
            }
        }
        let records = Fake
            .query_files(&FilesQuery {
                offset: 0,
                limit: 2,
                name_contains: None,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(records[0].name, "a.jpg");
    }

    #[test]
    fn sqlite_backend_reads_paged_rows_without_writing() {
        let dir = std::env::temp_dir().join(format!(
            "lap-core-sqlite-test-{}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        set_test_fs_sandbox_root(&dir);
        let db_path = dir.join("probe.db");
        let _ = std::fs::remove_file(&db_path);
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE afiles(id INTEGER PRIMARY KEY, name TEXT, folder_id INTEGER, \
                 file_type INTEGER, width INTEGER, height INTEGER, taken_date INTEGER, hash TEXT); \
             CREATE TABLE afolders(id INTEGER PRIMARY KEY, album_id INTEGER, name TEXT, path TEXT); \
             CREATE TABLE athumbs(file_id INTEGER, thumb_key TEXT); \
             INSERT INTO afolders VALUES(10,3,'Photos','/photos'); \
             INSERT INTO athumbs VALUES(1,'aabbcc'),(2,'ddeeff'); \
                INSERT INTO afiles VALUES(1,'a.jpg',10,1,800,600,111,'h1'),(2,'b.jpg',10,1,1024,768,222,'h1');",
        )
            .unwrap();
        }
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "CREATE TABLE albums(id INTEGER PRIMARY KEY, name TEXT, path TEXT, total INTEGER, display_order_id INTEGER); \
             INSERT INTO albums VALUES(1,'Trip','/photos/trip',1200,0);",
        )
        .unwrap();
        drop(conn);
        let albums = SqliteAlbumQuery::new(&db_path).list_albums().unwrap();
        assert_eq!(albums.len(), 1);
        assert_eq!(albums[0].name, "Trip");
        assert_eq!(albums[0].total, Some(1200));
        let backend = SqliteFileQuery::new(&db_path);
        let page = backend
            .query_files(&FilesQuery {
                offset: 1,
                limit: 1,
                name_contains: None,
                ..Default::default()
            })
            .unwrap();
        assert_eq!(page.len(), 1);
        assert_eq!(page[0].name, "b.jpg");
        let filtered = backend
            .query_files(&FilesQuery {
                offset: 0,
                limit: 10,
                name_contains: Some("a.".to_string()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(filtered.len(), 1);
        assert_eq!(filtered[0].name, "a.jpg");
        assert_eq!(filtered[0].album_id, Some(3));
        assert_eq!(filtered[0].thumb_key.as_deref(), Some("aabbcc"));
        assert_eq!(page[0].width, Some(1024));
        let info = SqliteFileInfo::new(&db_path).file_info(1).unwrap().unwrap();
        assert_eq!(info.name, "a.jpg");
        assert_eq!(info.thumb_key.as_deref(), Some("aabbcc"));
        assert!(SqliteFileInfo::new(&db_path)
            .file_info(999)
            .unwrap()
            .is_none());
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE acollections(id INTEGER PRIMARY KEY, name TEXT, sort_order INTEGER); \
                 CREATE TABLE acollections_files(collection_id INTEGER, file_id INTEGER); \
                 INSERT INTO acollections VALUES(1,'Favs',0),(2,'Trips',1); \
                 INSERT INTO acollections_files VALUES(1,1),(1,2),(2,2);",
            )
            .unwrap();
        }
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE atags(id INTEGER PRIMARY KEY, name TEXT, parent_id INTEGER, source TEXT); \
                 CREATE TABLE afile_tags(file_id INTEGER, tag_id INTEGER, PRIMARY KEY(file_id, tag_id)); \
                 INSERT INTO atags VALUES(1,'sunset',NULL,NULL),(2,'family',NULL,NULL); \
                 INSERT INTO afile_tags VALUES(1,1),(2,1),(2,2);",
            )
            .unwrap();
        }
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            conn.execute_batch(
                "CREATE TABLE IF NOT EXISTS faces(id INTEGER PRIMARY KEY, file_id INTEGER); \
                 CREATE TABLE persons(id INTEGER PRIMARY KEY, name TEXT); \
                 INSERT INTO persons VALUES(1,'Alice'),(2,'Bob');",
            )
            .unwrap();
            let has_person_id = conn
                .query_row(
                    "SELECT COUNT(*) FROM pragma_table_info('faces') WHERE name='person_id'",
                    [],
                    |row| row.get::<_, i64>(0),
                )
                .unwrap_or(0);
            if has_person_id == 0 {
                conn.execute("ALTER TABLE faces ADD COLUMN person_id INTEGER", [])
                    .unwrap();
            }
            conn.execute_batch(
                "INSERT INTO faces(file_id, person_id) VALUES(1,1),(2,1),(2,2);",
            )
            .unwrap();
        }
        let mut playback = PlaybackState::new(10_000);
        assert_eq!(playback.progress(), 0.0);
        playback.play();
        playback.advance(250);
        assert_eq!(playback.position_ms, 250);
        playback.seek_fraction(0.5);
        assert_eq!(playback.position_ms, 5_000);
        playback.advance(99_999);
        assert_eq!(playback.position_ms, 10_000);
        assert!(!playback.playing);
        playback.toggle();
        playback.pause();
        assert!(!playback.playing);
        playback.play();
        playback.skip_forward(2_500);
        assert_eq!(playback.position_ms, 10_000);
        playback.skip_back(4_000);
        assert_eq!(playback.position_ms, 6_000);
        playback.restart();
        assert_eq!(playback.position_ms, 0);
        let tile_root = dir.join("tiles");
        let fetch_calls = std::cell::Cell::new(0usize);
        let fetched = fetch_tile_cached(
            "https://tile.example/{z}/{x}/{y}.png",
            &tile_root,
            12,
            2074,
            1409,
            |url| {
                fetch_calls.set(fetch_calls.get() + 1);
                assert!(url.contains("/12/2074/1409.png"));
                Ok(b"png-bytes".to_vec())
            },
        )
        .unwrap();
        assert!(!fetched.cache_hit);
        assert_eq!(fetched.bytes.len(), 9);
        assert_eq!(fetch_calls.get(), 1);
        let cached = fetch_tile_cached(
            "https://tile.example/{z}/{x}/{y}.png",
            &tile_root,
            12,
            2074,
            1409,
            |_| {
                fetch_calls.set(fetch_calls.get() + 1);
                Ok(Vec::new())
            },
        )
        .unwrap();
        assert!(cached.cache_hit);
        assert_eq!(fetch_calls.get(), 1);
        assert!(tile_cache_path(&tile_root, 23, 0, 0).is_err());
        {
            let conn = rusqlite::Connection::open(&db_path).unwrap();
            let _ = conn.execute("ALTER TABLE afiles ADD COLUMN content_identifier TEXT", []);
            let _ = conn.execute("ALTER TABLE afiles ADD COLUMN live_photo_video_id INTEGER", []);
            conn.execute(
                "UPDATE afiles SET content_identifier='cid-1', live_photo_video_id=2 WHERE id=1",
                [],
            )
            .unwrap();
        }
        let live_pairs = SqliteLivePhotoQuery::new(&db_path)
            .live_photo_pairs()
            .unwrap();
        assert_eq!(live_pairs.len(), 1);
        assert_eq!(live_pairs[0].image_id, 1);
        assert_eq!(live_pairs[0].video_id, 2);
        assert_eq!(live_pairs[0].content_id.as_deref(), Some("cid-1"));
        let calendar = SqliteCalendarQuery::new(&db_path)
            .list_calendar_months()
            .unwrap();
        assert_eq!(calendar.len(), 1);
        assert_eq!(calendar[0].ym, "1970-01");
        assert_eq!(calendar[0].count, 2);
        let people = SqlitePersonQuery::new(&db_path).list_people().unwrap();
        assert_eq!(people.len(), 2);
        assert_eq!(people[0].name, "Alice");
        assert_eq!(people[0].count, 2);
        assert_eq!(people[1].count, 1);
        let tags = SqliteTagQuery::new(&db_path).list_tags().unwrap();
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].count, 1);
        assert_eq!(tags[1].count, 2);
        let collections = SqliteCollectionQuery::new(&db_path)
            .list_collections()
            .unwrap();
        assert_eq!(collections.len(), 2);
        assert_eq!(collections[0].count, 2);
        assert_eq!(collections[1].count, 1);
        let folders = SqliteFolderQuery::new(&db_path).list_folders(3).unwrap();
        assert_eq!(folders.len(), 1);
        assert_eq!(folders[0].path, "/photos");
        assert!(SqliteFolderQuery::new(&db_path)
            .list_folders(99)
            .unwrap()
            .is_empty());
        let manifest = StaticReleaseManifest::lap_rune_v1().release_assets();
        assert_eq!(manifest.len(), 6);
        assert!(manifest.iter().all(|asset| asset.name.starts_with("LapRune-")));
        let jpeg = FormatSniffer
            .probe_media(&dir.join("thumb.png"))
            .ok();
        let _ = jpeg;
        let manifest_probe_dir = dir.join("probe.bin");
        std::fs::write(&manifest_probe_dir, [0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0x40, 0x00, 0x30, 0x00]).unwrap();
        let probe = FormatSniffer.probe_media(&manifest_probe_dir).unwrap();
        assert_eq!(probe.kind, "jpeg");
        assert_eq!(probe.detail, "12288x16384");
        let hdr_sof = [0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 10, 0x40, 0x00, 0x30, 0x00, 3];
        assert_eq!(jpeg_sof(&hdr_sof), Some((12288, 16384, 10, 3)));
        let png_hdr = [
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R',
            0, 0, 0x20, 0, 0, 0, 0x10, 0, 16, 2, 0, 0, 0,
        ];
        assert_eq!(png_header(&png_hdr), Some((8192, 4096, 16, 2)));
        assert_eq!(tone_map_10bit(0), 0);
        assert_eq!(tone_map_10bit(1023), 255);
        assert_eq!(tone_map_10bit(1024), 255);
        assert_eq!(tone_map_10bit(512), 128);
        let rgb48 = [0xFF, 0xFF, 0x00, 0x00, 0xC0, 0xFF];
        assert_eq!(tone_map_rgb48le(&rgb48), vec![255, 0, 255]);
        let motion_path = dir.join("motion.jpg");
        let mut motion_bytes = vec![
            0xFF, 0xD8, 0xFF, 0xC0, 0, 17, 8, 0x40, 0x00, 0x30, 0x00,
        ];
        motion_bytes.extend_from_slice(&[0xFF, 0xD9]);
        motion_bytes.extend_from_slice(&[0, 0, 0, 24]);
        motion_bytes.extend_from_slice(b"ftyp");
        motion_bytes.extend_from_slice(b"isom");
        std::fs::write(&motion_path, &motion_bytes).unwrap();
        let motion_probe = FormatSniffer.probe_media(&motion_path).unwrap();
        assert!(motion_probe.detail.contains("+motion@"));
        let video = embedded_mp4(&motion_bytes).unwrap();
        assert_eq!(&video[4..8], b"ftyp");
        let motion = MotionPhotoReader.motion_info(&motion_bytes);
        assert!(motion.has_motion);
        assert_eq!(motion.video_len, video.len() as u64);
        let plain =
            MotionPhotoReader.motion_info(&std::fs::read(dir.join("thumb.png")).unwrap_or_default());
        assert!(!plain.has_motion);
        let clip_path = dir.join("clip.mp4");
        let written = MotionPhotoReader
            .extract_to_file(&motion_bytes, &clip_path)
            .unwrap();
        assert_eq!(written, video.len() as u64);
        assert_eq!(&std::fs::read(&clip_path).unwrap()[4..8], b"ftyp");
        assert!(MotionPhotoReader
            .extract_to_file(&motion_bytes, &clip_path)
            .is_err());
        assert!(MotionPhotoReader
            .extract_to_file(&[], &dir.join("none.mp4"))
            .is_err());
        let rename_dir = dir.join("rename-fixtures");
        std::fs::create_dir_all(&rename_dir).unwrap();
        let from = rename_dir.join("old.jpg");
        std::fs::write(&from, b"x").unwrap();
        std::fs::write(rename_dir.join("taken.jpg"), b"y").unwrap();
        let preview = FsFileOps.preview_rename(&from, "fresh.jpg").unwrap();
        assert!(!preview.would_overwrite);
        let clash = FsFileOps.preview_rename(&from, "taken.jpg").unwrap();
        assert!(clash.would_overwrite);
        assert!(FsFileOps.preview_rename(&from, "../evil.jpg").is_err());
        let dest = rename_dir.join("copied.jpg");
        let copied = FsFileOps.copy_no_overwrite(&from, &dest).unwrap();
        assert_eq!(copied, 1);
        assert_eq!(std::fs::read(&dest).unwrap(), b"x");
        assert!(FsFileOps.copy_no_overwrite(&from, &dest).is_err());
        let batch = FsFileOps
            .preview_batch_rename(&[
                (from.clone(), "fresh.jpg".to_string()),
                (from.clone(), "fresh.jpg".to_string()),
            ])
            .unwrap();
        assert!(!batch[0].would_overwrite);
        assert!(batch[1].would_overwrite);
        assert!(FsFileOps
            .preview_batch_rename(&[(from.clone(), "../evil.jpg".to_string())])
            .is_err());
        assert!(FsFileOps.rename_no_overwrite(&from, "taken.jpg").is_err());
        assert!(FsFileOps.rename_no_overwrite(&from, "../evil.jpg").is_err());
        let applied = FsFileOps
            .rename_no_overwrite(&from, "applied.jpg")
            .unwrap();
        assert!(applied.ends_with("applied.jpg"));
        assert!(!from.exists());
        assert_eq!(std::fs::read(rename_dir.join("applied.jpg")).unwrap(), b"x");
        let normalized = BasicEditor
            .normalize_edit(&EditPlan {
                rotate_degrees: -90,
                flip_horizontal: true,
                flip_vertical: false,
                crop: Some([0, 0, 100, 50]),
            })
            .unwrap();
        assert_eq!(normalized.rotate_degrees, 270);
        assert!(normalized.flip_horizontal);
        assert!(BasicEditor
            .normalize_edit(&EditPlan {
                crop: Some([0, 0, 0, 10]),
                ..EditPlan::default()
            })
            .is_err());
        let thumb_path = thumb_cache_path(
            std::path::Path::new("/cache"),
            "default",
            3,
            " abcdef",
            "jpg",
        )
        .unwrap();
        assert!(
            thumb_path.ends_with(
                std::path::Path::new("default")
                    .join("3")
                    .join(" a")
                    .join(" abcdef.jpg")
            ),
            "unexpected thumb path: {}",
            thumb_path.display()
        );
        assert!(thumb_cache_path(std::path::Path::new("/cache"), "default", 3, "x", "jpg").is_err());
        assert_eq!(latlon_to_tile(0.0, 0.0, 1), (1, 1));
        assert_eq!(latlon_to_tile(85.05112878, -180.0, 10), (0, 0));
        assert_eq!(latlon_to_tile(-85.05112878, 179.999, 10), (1023, 1023));
        assert_eq!(latlon_to_tile(48.8566, 2.3522, 10).0, 518);
        assert_eq!(
            tile_url("https://tile.openstreetmap.org/{z}/{x}/{y}.png", 1, 1, 1).unwrap(),
            "https://tile.openstreetmap.org/1/1/1.png"
        );
        assert!(tile_url("https://example.com/{z}/{x}.png", 1, 0, 0).is_err());
        assert!(tile_url("https://example.com/{z}/{x}/{y}.png", 1, 2, 0).is_err());
        assert!(tile_url("https://example.com/{z}/{x}/{y}.png", 23, 0, 0).is_err());
        let (pan_lat, pan_lng) = pan_center(48.8566, 2.3522, 12, 1, 0);
        assert_eq!(latlon_to_tile(pan_lat, pan_lng, 12).0, 2075);
        let (edge_lat, edge_lng) = pan_center(85.05112878, -180.0, 2, -5, -5);
        assert_eq!(latlon_to_tile(edge_lat, edge_lng, 2), (0, 0));
        let viewport = viewport_tiles(48.8566, 2.3522, 12, 3, 3).unwrap();
        assert_eq!(viewport.len(), 9);
        assert!(viewport.contains(&(2074, 1409)));
        assert_eq!(viewport[4], (2074, 1409));
        let pole = viewport_tiles(85.05112878, -180.0, 2, 3, 3).unwrap();
        assert!(pole.iter().all(|&(x, y)| x < 4 && y < 4));
        assert!(viewport_tiles(0.0, 0.0, 23, 3, 3).is_err());
        assert!(viewport_tiles(0.0, 0.0, 12, 0, 3).unwrap().is_empty());
        let projected = project_markers(&[(48.8566, 2.3522), (48.86, 2.35)], 12);
        assert_eq!(projected[0], (2074, 1409));
        assert_eq!(cluster_tiles(&projected, 2).len(), 1);
        let mut viewport_state = MapViewport::new(48.8566, 2.3522, 12);
        assert_eq!(viewport_state.center_tile(), (2074, 1409));
        viewport_state.pan_by_tiles(0, 0);
        assert_eq!(viewport_state.center_tile(), (2074, 1409));
        viewport_state.pan_by_tiles(1, 0);
        assert_eq!(viewport_state.center_tile(), (2075, 1409));
        viewport_state.pan_by_tiles(-1, 0);
        assert_eq!(viewport_state.center_tile(), (2074, 1409));
        viewport_state.zoom_in();
        assert_eq!(viewport_state.zoom, 13);
        assert!(viewport_state.tiles(3, 3).unwrap().len() == 9);
        viewport_state.zoom_out();
        viewport_state.zoom_out();
        assert_eq!(viewport_state.zoom, 11);
        let mut max_zoom = MapViewport::new(0.0, 0.0, 99);
        assert_eq!(max_zoom.zoom, 22);
        max_zoom.zoom_in();
        assert_eq!(max_zoom.zoom, 22);
        let clusters = cluster_tiles(&[(0, 0), (1, 1), (9, 9), (10, 10)], 8);
        assert_eq!(clusters, vec![((0, 0), 2), ((1, 1), 2)]);
        assert!(cluster_tiles(&[], 8).is_empty());
        let status = SqliteAdvancedStatus::new(&db_path).advanced_status().unwrap();
        assert_eq!(status.face_file_count, 2);
        assert_eq!(status.person_count, 2);
        assert_eq!(status.duplicate_group_count, 1);
        assert_eq!(status.duplicate_file_count, 2);
        assert_eq!(status.similar_group_count, 0);
        assert_eq!(status.ai_indexed_count, 0);
        let xmp_image = dir.join("sidecar.jpg");
        std::fs::write(&xmp_image, b"jpeg").unwrap();
        assert!(XmpSidecar::read(&xmp_image).unwrap().is_none());
        let xmp_path = XmpSidecar::write_rating(&xmp_image, 4).unwrap();
        assert!(xmp_path.ends_with("sidecar.jpg.xmp"));
        let xmp = XmpSidecar::read(&xmp_image).unwrap().unwrap();
        assert!(xmp.contains("xmp:Rating=\"4\""));
        assert!(XmpSidecar::write_rating(&xmp_image, 6).is_err());
        assert_eq!(std::fs::read(&xmp_image).unwrap(), b"jpeg");
        assert!(TagStore::attach(&db_path, 1, "family/trip").unwrap());
        assert!(!TagStore::attach(&db_path, 1, "family/trip").unwrap());
        assert!(TagStore::attach(&db_path, 1, "Fav").unwrap());
        assert!(!TagStore::attach(&db_path, 1, "Fav").unwrap());
        assert!(TagStore::attach(&db_path, 999, "Fav").is_err());
        assert!(TagStore::detach(&db_path, 1, "family/trip").unwrap());
        assert!(!TagStore::detach(&db_path, 1, "family/trip").unwrap());
        assert!(TagStore::detach(&db_path, 1, "Fav").unwrap());
        assert!(!TagStore::detach(&db_path, 1, "Fav").unwrap());
        let batch_dir = dir.join("batch-rename");
        std::fs::create_dir_all(&batch_dir).unwrap();
        let src_a = batch_dir.join("a.jpg");
        let src_b = batch_dir.join("b.jpg");
        std::fs::write(&src_a, b"a").unwrap();
        std::fs::write(&src_b, b"b").unwrap();
        std::fs::write(batch_dir.join("a.xmp"), b"xmp").unwrap();
        std::fs::write(batch_dir.join("taken.jpg"), b"t").unwrap();
        let rejected = apply_batch_rename(
            &db_path,
            &[(1, src_a.clone(), "taken.jpg".to_string())],
            RenameConflictPolicy::Reject,
        );
        assert!(rejected.is_err());
        assert!(src_a.exists());
        let skipped = apply_batch_rename(
            &db_path,
            &[
                (1, src_a.clone(), "taken.jpg".to_string()),
                (2, src_b.clone(), "b-new.jpg".to_string()),
            ],
            RenameConflictPolicy::Skip,
        )
        .unwrap();
        assert!(skipped[0].skipped);
        assert!(!src_a.exists() || skipped[0].to.is_none());
        assert!(batch_dir.join("b-new.jpg").exists());
        let suffixed = apply_batch_rename(
            &db_path,
            &[(1, src_a.clone(), "taken.jpg".to_string())],
            RenameConflictPolicy::Suffix,
        )
        .unwrap();
        assert!(suffixed[0].to.as_deref().unwrap_or("").ends_with("taken (1).jpg"));
        assert!(batch_dir.join("taken (1).jpg").exists());
        assert!(batch_dir.join("taken (1).xmp").exists());
        let renamed_conn = rusqlite::Connection::open(&db_path).unwrap();
        let name: String = renamed_conn
            .query_row("SELECT name FROM afiles WHERE id = 1", [], |row| row.get(0))
            .unwrap();
        assert_eq!(name, "taken (1).jpg");
        assert_eq!(date_folder_for_unix(0), "1970/01/01");
        let import_src = dir.join("import-src");
        let import_dest = dir.join("import-dest");
        std::fs::create_dir_all(&import_src).unwrap();
        let f1 = import_src.join("one.jpg");
        let f2 = import_src.join("two.jpg");
        std::fs::write(&f1, b"one").unwrap();
        std::fs::write(&f2, b"two").unwrap();
        let first = import_and_organize(
            &[f1.clone(), f2.clone()],
            &import_dest,
            ImportMode::Copy,
        )
        .unwrap();
        assert!(!first[0].skipped_duplicate);
        let dest_norm = first[0].dest.replace('\\', "/");
        assert!(dest_norm.contains("/1970/") || dest_norm.contains("/202"), "{dest_norm}");
        assert!(std::path::Path::new(&first[0].dest).exists());
        assert!(f1.exists());
        let again = import_and_organize(std::slice::from_ref(&f1), &import_dest, ImportMode::Copy).unwrap();
        assert!(again[0].skipped_duplicate);
        let collide = import_src.join("collide");
        std::fs::create_dir_all(&collide).unwrap();
        std::fs::write(collide.join("one.jpg"), b"different").unwrap();
        let target_parent = std::path::Path::new(&first[0].dest)
            .parent()
            .unwrap()
            .to_path_buf();
        let existing_target = target_parent.join("one.jpg");
        std::fs::write(&existing_target, b"existing").unwrap();
        // collide has a different mtime folder in general; write under same folder directly:
        std::fs::write(collide.join("one.jpg"), b"different").unwrap();
        let f3 = import_src.join("three.jpg");
        std::fs::write(&f3, b"three").unwrap();
        let moved =
            import_and_organize(std::slice::from_ref(&f3), &import_dest, ImportMode::Move)
                .unwrap();
        assert!(!moved[0].skipped_duplicate);
        assert!(!f3.exists());
        assert!(std::path::Path::new(&moved[0].dest).exists());
        let backup_dir = dir.join("backup");
        let stats = backup_library(&db_path, &rename_dir, &backup_dir).unwrap();
        assert!(stats.db_bytes > 0);
        assert!(stats.cache_files >= 1);
        assert!(backup_library(&db_path, &rename_dir, &backup_dir).is_err());
        let restored_db = dir.join("restored").join("library.db");
        let restored_thumbs = dir.join("restored-thumbs");
        let restored = restore_library(&backup_dir, &restored_db, &restored_thumbs).unwrap();
        assert!(restored.db_bytes > 0);
        assert!(restored_db.exists());
        assert!(restore_library(&backup_dir, &restored_db, &restored_thumbs).is_err());
        let missing = restore_library(&dir.join("missing-backup"), &dir.join("x.db"), &dir.join("x-thumbs"));
        assert!(missing.is_err());
        let delete_dir = dir.join("delete-fixtures");
        std::fs::create_dir_all(&delete_dir).unwrap();
        let primary = delete_dir.join("delete-me.jpg");
        let raw = delete_dir.join("delete-me.dng");
        std::fs::write(&primary, b"p").unwrap();
        std::fs::write(&raw, b"r").unwrap();
        let canc = delete_group(
            &db_path,
            &[(2, primary.clone())],
            std::slice::from_ref(&raw),
            DeleteDecision::Cancel,
            |_| Ok(()),
        )
        .unwrap();
        assert!(canc.cancelled);
        assert!(primary.exists());
        assert!(delete_group(
            &db_path,
            &[(2, primary.clone())],
            std::slice::from_ref(&raw),
            DeleteDecision::Permanent { confirmed: false },
            |_| Ok(()),
        )
        .is_err());
        let trash_fail = delete_group(
            &db_path,
            &[(2, primary.clone())],
            std::slice::from_ref(&raw),
            DeleteDecision::Trash,
            |path| {
                if path == primary {
                    Ok(())
                } else {
                    Err("trash unavailable".to_string())
                }
            },
        );
        assert!(trash_fail.is_err());
        assert!(primary.exists() && raw.exists());
        let trashed = delete_group(
            &db_path,
            &[(2, primary.clone())],
            std::slice::from_ref(&raw),
            DeleteDecision::Trash,
            |path| std::fs::remove_file(path).map_err(|e| e.to_string()),
        )
        .unwrap();
        assert_eq!(trashed.deleted.len(), 2);
        assert!(!primary.exists() && !raw.exists());
        let conn_after = rusqlite::Connection::open(&db_path).unwrap();
        let remaining: i64 = conn_after
            .query_row("SELECT count(*) FROM afiles WHERE id = 2", [], |r| r.get(0))
            .unwrap();
        assert_eq!(remaining, 0);
        let meta_db = dir.join("meta.db");
        {
            let conn = rusqlite::Connection::open(&meta_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE afiles(id INTEGER PRIMARY KEY, name TEXT, rating INTEGER DEFAULT 0, e_title TEXT, e_description TEXT); \
                 INSERT INTO afiles(id, name) VALUES(1,'meta.jpg');",
            )
            .unwrap();
        }
        let meta_file = dir.join("meta.jpg");
        std::fs::write(&meta_file, b"img").unwrap();
        let updated = update_metadata_batch(
            &meta_db,
            &[(1, meta_file.clone())],
            &MetadataPatch {
                rating: Some(5),
                title: Some("Trip".to_string()),
                description: Some("desc".to_string()),
            },
        )
        .unwrap();
        assert_eq!(updated, 1);
        let conn_meta = rusqlite::Connection::open(&meta_db).unwrap();
        let row: (i64, String, String) = conn_meta
            .query_row(
                "SELECT rating, e_title, e_description FROM afiles WHERE id=1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .unwrap();
        assert_eq!(row, (5, "Trip".to_string(), "desc".to_string()));
        let xmp = XmpSidecar::read(&meta_file).unwrap().unwrap();
        assert!(xmp.contains("xmp:Rating=\"5\""));
        assert!(update_metadata_batch(
            &meta_db,
            &[(1, meta_file.clone())],
            &MetadataPatch {
                rating: Some(6),
                ..Default::default()
            }
        )
        .is_err());
        let folder_db = dir.join("folders.db");
        {
            let conn = rusqlite::Connection::open(&folder_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE albums(id INTEGER PRIMARY KEY, name TEXT, path TEXT, total INTEGER DEFAULT 0); \
                 CREATE TABLE afolders(id INTEGER PRIMARY KEY AUTOINCREMENT, album_id INTEGER NOT NULL, name TEXT NOT NULL, path TEXT NOT NULL, created_at INTEGER, modified_at INTEGER, is_favorite INTEGER, is_excluded_from_search INTEGER DEFAULT 0, has_subfolders INTEGER); \
                 CREATE TABLE afiles(id INTEGER PRIMARY KEY, folder_id INTEGER, name TEXT); \
                 INSERT INTO albums VALUES(1,'A','/tmp/a',0),(2,'B','/tmp/b',0);",
            )
            .unwrap();
        }
        let fld_root = dir.join("folders-fs");
        std::fs::create_dir_all(&fld_root).unwrap();
        let fid = FolderOps::create(&folder_db, 1, &fld_root.to_string_lossy(), "Kids").unwrap();
        let fpath = fld_root.join("Kids");
        assert!(fpath.is_dir());
        let sub_id = {
            let conn = rusqlite::Connection::open(&folder_db).unwrap();
            conn.execute(
                "INSERT INTO afolders(album_id, name, path, created_at, modified_at, is_favorite, is_excluded_from_search, has_subfolders) VALUES(1,'Sub',?,0,0,0,0,0)",
                [fpath.join("Sub").to_string_lossy().as_ref()],
            )
            .unwrap();
            conn.last_insert_rowid()
        };
        std::fs::create_dir_all(fpath.join("Sub")).unwrap();
        {
            let conn = rusqlite::Connection::open(&folder_db).unwrap();
            conn.execute("INSERT INTO afiles(id, folder_id, name) VALUES(10, ?1, 'a.jpg')", [sub_id])
                .unwrap();
        }
        let renamed = FolderOps::rename(&folder_db, fid, "Family").unwrap();
        assert!(renamed.ends_with("Family"));
        let conn_f = rusqlite::Connection::open(&folder_db).unwrap();
        let sub_path: String = conn_f
            .query_row("SELECT path FROM afolders WHERE id=?1", [sub_id], |r| r.get(0))
            .unwrap();
        assert!(sub_path.replace('\\', "/").ends_with("Family/Sub"), "{sub_path}");
        drop(conn_f);
        let moved_parent = fld_root.join("moved");
        std::fs::create_dir_all(&moved_parent).unwrap();
        let moved = FolderOps::move_to(&folder_db, fid, 2, &moved_parent.to_string_lossy()).unwrap();
        assert!(moved.replace('\\', "/").ends_with("moved/Family"), "{moved}");
        assert!(moved_parent.join("Family/Sub").is_dir());
        {
            let conn_t = rusqlite::Connection::open(&folder_db).unwrap();
            let total2: i64 = conn_t
                .query_row("SELECT total FROM albums WHERE id=2", [], |r| r.get(0))
                .unwrap();
            assert_eq!(total2, 1);
        }
        let trash_dir = dir.join("folder-trash");
        let err = FolderOps::delete(
            &folder_db,
            fid,
            DeleteDecision::Permanent { confirmed: false },
            &trash_dir,
            |_, _| Ok(()),
        );
        assert!(err.is_err());
        let deleted_files = FolderOps::delete(
            &folder_db,
            fid,
            DeleteDecision::Trash,
            &trash_dir,
            |path, trash_dir| {
                std::fs::create_dir_all(trash_dir).map_err(|e| e.to_string())?;
                std::fs::rename(path, trash_dir.join("moved-family")).map_err(|e| e.to_string())
            },
        )
        .unwrap();
        assert_eq!(deleted_files, 1);
        assert!(!moved_parent.join("Family").exists());
        assert!(trash_dir.join("moved-family/Sub").is_dir());
        let conn_f = rusqlite::Connection::open(&folder_db).unwrap();
        assert_eq!(
            conn_f
                .query_row("SELECT count(*) FROM afolders", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        assert_eq!(
            conn_f
                .query_row("SELECT count(*) FROM afiles", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            0
        );
        let total_after: i64 = conn_f
            .query_row("SELECT total FROM albums WHERE id=2", [], |r| r.get(0))
            .unwrap();
        assert_eq!(total_after, 0);
        drop(conn_f);
        assert_eq!(UpdateSeam::parse_version("v0.4.1").unwrap(), [0, 4, 1]);
        assert!(UpdateSeam::is_update_available("0.4.1", "0.5.0").unwrap());
        assert!(!UpdateSeam::is_update_available("0.4.1", "0.4.1").unwrap());
        assert!(UpdateSeam::parse_version("0.4").is_err());
        assert_eq!(
            UpdateSeam::release_url("0.5.0").unwrap(),
            "https://github.com/kamasylvia/lap-rune/releases/tag/v0.5.0"
        );
        assert_eq!(
            UpdateSeam::relaunch_plan("/Applications/Lap Rune.app/bin/lap-rune", &["--x".to_string()]),
            vec!["/Applications/Lap Rune.app/bin/lap-rune".to_string(), "--x".to_string()]
        );
        let mv_src = dir.join("mv-src.jpg");
        std::fs::write(&mv_src, b"move").unwrap();
        let mv_dest_dir = dir.join("moved");
        let mv_db = dir.join("mv.db");
        {
            let c = rusqlite::Connection::open(&mv_db).unwrap();
            c.execute_batch(
                "CREATE TABLE afiles(id INTEGER PRIMARY KEY, name TEXT, folder_id INTEGER); INSERT INTO afiles VALUES(1,'mv-src.jpg',10);",
            ).unwrap();
        }
        let moved = move_file_to_folder(&mv_db, 1, &mv_src, 11, &mv_dest_dir).unwrap();
        assert_eq!(moved, mv_dest_dir.join("mv-src.jpg"));
        assert!(!mv_src.exists() && moved.exists());
        let c = rusqlite::Connection::open(&mv_db).unwrap();
        let (fid, nm): (i64, String) = c
            .query_row("SELECT folder_id, name FROM afiles WHERE id=1", [], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap();
        assert_eq!((fid, nm.as_str()), (11, "mv-src.jpg"));
        let dup_db = dir.join("dups.db");
        {
            let conn = rusqlite::Connection::open(&dup_db).unwrap();
            conn.execute_batch(
                "CREATE TABLE afiles(id INTEGER PRIMARY KEY, content_identifier TEXT); \
                 INSERT INTO afiles VALUES(1,'abc'),(2,'abc'),(3,'xyz'),(4,'abc'),(5,'qq');",
            )
            .unwrap();
        }
        let scan = scan_duplicates(&dup_db, || false).unwrap();
        assert_eq!(scan.groups, 1);
        assert_eq!(scan.duplicate_files, 3);
        assert!(!scan.cancelled);
        let cancelled = scan_duplicates(&dup_db, || true).unwrap();
        assert!(cancelled.cancelled);
        let embed_db = dir.join("embeds.db");
        {
            let conn = rusqlite::Connection::open(&embed_db).unwrap();
            conn.execute_batch(
                 "CREATE TABLE afiles(id INTEGER PRIMARY KEY, embeds BLOB); \
                 INSERT INTO afiles(id) VALUES(1),(2),(3);",
            )
            .unwrap();
        }
        assert_eq!(store_file_embedding(&embed_db, 1, &[1.0, 0.0]).unwrap(), 1);
        assert_eq!(store_file_embedding(&embed_db, 2, &[0.0, 1.0]).unwrap(), 1);
        assert!((cosine_similarity(&[1.0, 0.0], &[1.0, 0.0]) - 1.0).abs() < 1e-6);
        let near = nearest_embeddings(&embed_db, &[0.9, 0.1], 2).unwrap();
        assert_eq!(near[0].0, 1);
        assert!(near[0].1 > near[1].1);
        assert_eq!(store_file_embedding(&embed_db, 3, &[0.99, 0.05]).unwrap(), 1);
        let similar = scan_similar_images(&embed_db, 0.95, || false).unwrap();
        assert!(!similar.cancelled);
        assert_eq!(similar.pairs, 1);
        assert_eq!((similar.top[0].0, similar.top[0].1), (1, 3));
        assert!(similar.top[0].2 > 0.99);
        let cancelled_similar = scan_similar_images(&embed_db, 0.95, || true).unwrap();
        assert!(cancelled_similar.cancelled);
        let old_album = folder_album_id(&folder_db, fid).unwrap_or(2);
        assert_eq!(old_album, 2);
        let thumb_keys = vec!["aabbcc".to_string(), "ddeeff".to_string()];
        for key in &thumb_keys {
            let p = thumb_cache_path(&fld_root.join("cache"), "default", 1, key, "jpg").unwrap();
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"thumb").unwrap();
        }
        let moved_thumbs =
            relocate_thumb_files(&fld_root.join("cache"), "default", 1, 2, &thumb_keys, "jpg")
                .unwrap();
        assert_eq!(moved_thumbs, 2);
        assert!(thumb_cache_path(&fld_root.join("cache"), "default", 2, "aabbcc", "jpg")
            .unwrap()
            .exists());
        assert_eq!(
            relocate_thumb_files(&fld_root.join("cache"), "default", 1, 2, &thumb_keys, "jpg")
                .unwrap(),
            0
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn external_open_spawn_harmless_program() {
        // `--list` makes the libtest binary print tests and exit 0 without running any.
        let exe = std::env::current_exe().unwrap();
        spawn_external_open(exe.to_string_lossy().as_ref(), std::path::Path::new("--list")).unwrap();
    }

    #[test]
    fn xmp_sidecar_raw_jpeg_pair_unicode_and_shared_stem() {
        let dir = std::env::temp_dir().join(format!("lap-rune-xmp-edge-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_test_fs_sandbox_root(&dir);
        let arw = dir.join("PAIR.ARW");
        let jpg = dir.join("PAIR.JPG");
        std::fs::write(&arw, b"arw").unwrap();
        std::fs::write(&jpg, b"jpg").unwrap();
        let fields = XmpFields {
            favorite: Some(true),
            rating: Some(5),
            culling_flag: Some(1),
            tags: vec!["旅行 & 美食".into(), "Trip & Fun".into()],
            description: Some("标题 <&>".into()),
            creator: Some("Author".into()),
            rights: Some("Copyright".into()),
        };
        let p1 = XmpSidecar::write_fields(&arw, &fields).unwrap();
        let p2 = XmpSidecar::write_fields(&jpg, &fields).unwrap();
        assert!(p1.ends_with("PAIR.ARW.xmp"));
        assert!(p2.ends_with("PAIR.JPG.xmp"));
        assert_ne!(p1, p2);
        assert_eq!(XmpSidecar::read_fields(&arw).unwrap(), Some(fields.clone()));
        let _ = std::fs::remove_file(&p1);
        let _ = std::fs::remove_file(&p2);
        std::fs::write(dir.join("PAIR.xmp"), b"<legacy/>").unwrap();
        let error = XmpSidecar::write_fields(&arw, &fields).unwrap_err();
        assert!(error.contains("stem-only XMP is shared by multiple files"), "{error}");
        assert_eq!(std::fs::read(dir.join("PAIR.xmp")).unwrap(), b"<legacy/>");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_library_schema_is_queryable() {
        let dir = std::env::temp_dir().join(format!("lap-rune-empty-lib-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let db = dir.join("library.db");
        initialize_empty_library_db(&db).unwrap();
        let records = SqliteFileQuery::new(&db)
            .query_files(&FilesQuery::default())
            .unwrap();
        assert!(records.is_empty());
        let conn = rusqlite::Connection::open(&db).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 28);
        for table in ["afiles", "afolders", "albums", "atags", "afile_tags", "athumbs"] {
            let exists: bool = conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                    [table],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(exists, "missing table {table}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn folder_subtree_paths_update_backslash_separator() {
        let dir = std::env::temp_dir().join(format!("lap-core-folder-subtree-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_test_fs_sandbox_root(&dir);
        let db = dir.join("folders.db");
        {
            let mut conn = rusqlite::Connection::open(&db).unwrap();
            conn.execute_batch("CREATE TABLE afolders(id INTEGER PRIMARY KEY, path TEXT)").unwrap();
            for (id, path) in [
                (1, "C:\\lib\\Kids"),
                (2, "C:\\lib\\Kids\\Sub"),
                (3, "C:\\lib\\KidsOther"),
            ] {
                conn.execute("INSERT INTO afolders VALUES(?1, ?2)", rusqlite::params![id, path]).unwrap();
            }
            let tx = conn.transaction().unwrap();
            FolderOps::update_subtree_paths(&tx, "C:\\lib\\Kids", "C:\\lib\\Family").unwrap();
            tx.commit().unwrap();
        }
        let conn = rusqlite::Connection::open(&db).unwrap();
        let paths: Vec<String> = conn
            .prepare("SELECT path FROM afolders ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(
            paths,
            vec!["C:\\lib\\Family", "C:\\lib\\Family\\Sub", "C:\\lib\\KidsOther"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ensure_thumbnail_generates_missing_cache_and_readonly_copy_preserves_source() {
        let dir = std::env::temp_dir().join(format!("lap-rune-thumb-gen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        set_test_fs_sandbox_root(&dir);
        let source = dir.join("photo.jpg");
        let img = image::DynamicImage::new_rgb8(1200, 800);
        img.save_with_format(&source, image::ImageFormat::Jpeg).unwrap();
        let cache = dir.join("cache");
        let thumb = ensure_thumbnail_for_file(&cache, "default", 2, "aabbccdd", &source, false, None)
            .unwrap()
            .expect("thumbnail generated");
        assert!(thumb.is_file());
        let dims = image::image_dimensions(&thumb).unwrap();
        assert_eq!(dims, (256, 171));
        let again = ensure_thumbnail_for_file(&cache, "default", 2, "aabbccdd", &source, false, None)
            .unwrap()
            .unwrap();
        assert_eq!(again, thumb);

        let src_db = dir.join("source.db");
        initialize_empty_library_db(&src_db).unwrap();
        let dest_db = dir.join("copied.db");
        copy_library_db_readonly(&src_db, &dest_db).unwrap();
        assert!(dest_db.is_file());
        let conn = rusqlite::Connection::open(&dest_db).unwrap();
        let version: i64 = conn.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap();
        assert_eq!(version, 28);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
