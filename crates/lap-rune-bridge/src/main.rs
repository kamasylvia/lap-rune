//! Rune bridge POC (R1 acceptance): a Rune window that lists real Lap files
//! through `lap_core::FileQueryBackend` and runs the thumbnail-cache
//! migration job through `lap_core::ThumbnailMigrationBackend` with
//! operation-id cancellation.
//!
//! The read path uses the standalone `SqliteFileQuery` backend (read-only
//! rusqlite, no Tauri). The job path uses the host `LapService`
//! (`lap_native` helpers + `lap_core` service traits) so the Rune shell has no Tauri dependency.
//!
//! Run headlessly:
//!   lap-rune-bridge --db <library.db> --snap out.png
//!   lap-rune-bridge --db <library.db> --probe   (prints one JSON line, exits)

#![forbid(unsafe_code)]

mod ai;
mod jobs;

use std::cell::{Cell, RefCell};
use std::io::{Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use lap_core::{
    AdvancedStatusBackend, AlbumQueryBackend, BasicEditor, EditPlan, EditPlanBackend,
    FileInfoBackend, FileQueryBackend, FileRecord, FilesQuery, FileOpsBackend, FolderQueryBackend,
    FormatSniffer, FsFileOps, MediaProbeBackend, MotionPhotoBackend, MotionPhotoReader,
    ReleaseManifestBackend,
    CollectionQueryBackend, SqliteAdvancedStatus, SqliteAlbumQuery, SqliteCollectionQuery,
    SqliteTagQuery, TagQueryBackend,
    CalendarQueryBackend, PersonQueryBackend, SqliteCalendarQuery, SqliteFileInfo,
    SqliteFileQuery, SqliteFolderQuery, SqlitePersonQuery,
    StaticReleaseManifest,
};
/// Bridge-local `ThumbnailMigrationBackend` (POC): counts files under the active
/// cache root and reports no in-flight cancellation. Replaces the legacy
/// `lap_rune::service::LapService` so the bridge graph has no Tauri crates.
#[derive(Debug, Clone)]
struct LapService {
    cache_root: PathBuf,
}

impl lap_core::ThumbnailMigrationBackend for LapService {
    fn thumbnail_cache_migration_count(&self) -> Result<u64, String> {
        let (files, _bytes) = lap_core::cache_migration_count(&self.cache_root);
        Ok(files)
    }

    fn change_thumbnail_cache(
        &self,
        _request: &lap_core::ThumbnailMigrationRequest,
        _operation_id: &str,
        _progress: &mut dyn FnMut(lap_core::MigrationProgress),
    ) -> Result<(), String> {
        Err("thumbnail cache migration is not implemented in the bridge POC".to_string())
    }

    fn cancel_thumbnail_cache_migration(&self, _operation_id: &str) -> Result<bool, String> {
        Ok(false)
    }
}
use rune::{
    App, AppSpec, ColorScheme, Cx, El, FileDialogOptions, Image, ImageCache, Key, KeyEvent, MediaSource,
    PlayerState, PopupMenu, PresentedOutcome, Player, ScrollPos, ScrollSpec, SurfaceFit, TextEdit, TextStyle, Tx, Waker,
    col, row, text, text_input,
};

struct Cli {
    db_path: PathBuf,
    thumb_path: PathBuf,
    thumb_dir: Option<PathBuf>,
    cache_root: Option<PathBuf>,
    library_id: String,
    search: Option<String>,
    scroll_y: f32,
    map_lat: Option<f64>,
    map_lon: Option<f64>,
    map_zoom: u32,
    map_pan_x: i32,
    map_pan_y: i32,
    markers: Vec<(f64, f64, Option<i64>)>,
    events: Vec<String>,
    tile_cache_dir: Option<PathBuf>,
    image_soak: Option<PathBuf>,
    image_soak_frames: usize,
    apply_rename: Option<String>,
    xmp_rating: Option<u8>,
    attach_tag: Option<String>,
    detach_tag: Option<String>,
    tag_list: bool,
    tag_for_file: Option<i64>,
    tag_create: Option<String>,
    tag_rename: Option<String>,
    tag_delete: Option<i64>,
    tag_apply: Option<String>,
    tag_subtree: Option<i64>,
    tag_move: Option<String>,
    tag_delete_batch: Option<String>,
    tag_name: Option<i64>,
    query_stats: bool,
    query_group: Option<String>,
    query_ids: bool,
    album_op: Option<String>,
    library_file: Option<PathBuf>,
    library_op: Option<String>,
    xmp_op: Option<String>,
    xmp_settings_file: Option<PathBuf>,
    person_op: Option<String>,
    ai_status: bool,
    model_dir: Option<PathBuf>,
    ai_install: Option<String>,
    ai_download: Option<String>,
    ai_base_url: Option<String>,
    ai_cancel_after: Option<u64>,
    ai_manifest: Option<PathBuf>,
    drop_paths: Option<String>,
    drop_dest: Option<PathBuf>,
    handle_arg: Option<String>,
    paste_text: Option<String>,
    open_url: Option<String>,
    video_prepare: Option<PathBuf>,
    video_cache_dir: Option<PathBuf>,
    clear_video_cache: Option<PathBuf>,
    dir_thumbs: Option<String>,
    cache_migration: Option<String>,
    cache_migration_count: Option<PathBuf>,
    cache_migration_cancel_after: Option<u64>,
    cache_migration_allow_missing: bool,
    diagnostics: bool,
    check_access: Option<PathBuf>,
    index_album: Option<i64>,
    index_cancel_after: Option<u64>,
    config_op: Option<String>,
    query_file_ids: Option<String>,
    query_position: Option<i64>,
    query_group_ids: Option<String>,
    album_admin: Option<String>,
    collection_admin: Option<String>,
    db_helper: Option<String>,
    smart_helper: Option<String>,
    thumb_maint: Option<String>,
    import_files: Vec<PathBuf>,
    import_dest: Option<PathBuf>,
    import_move: bool,
    db_rename: Option<String>,
    rename_policy: String,
    backup_to: Option<PathBuf>,
    backup_cache_root: Option<PathBuf>,
    restore_from: Option<PathBuf>,
    restore_db_dest: Option<PathBuf>,
    restore_thumb_dest: Option<PathBuf>,
    edit_output: Option<PathBuf>,
    edit_rotate: i32,
    edit_hflip: bool,
    delete_files: Vec<String>,
    delete_companions: Vec<PathBuf>,
    trash_dir: Option<PathBuf>,
    delete_permanent: bool,
    meta_files: Vec<String>,
    meta_rating: Option<i64>,
    meta_title: Option<String>,
    meta_description: Option<String>,
    folder_create: Option<String>,
    folder_rename: Option<String>,
    folder_move: Option<String>,
    folder_delete: Option<i64>,
    folder_trash_dir: Option<PathBuf>,
    folder_permanent: bool,
    thumb_cache_root: Option<PathBuf>,
    montage_output: Option<PathBuf>,
    montage_files: Vec<PathBuf>,
    montage_border: u32,
    montage_spacing: u32,
    montage_color: String,
    dedup_scan: bool,
    dedup_cancel_after: Option<usize>,
    freeform_output: Option<PathBuf>,
    freeform_page: String,
    freeform_background: String,
    freeform_border_color: String,
    freeform_items: Vec<String>,
    ai_embed: Option<String>,
    ai_nearest: Option<PathBuf>,
    ai_text: Option<String>,
    ai_model: Option<PathBuf>,
    ai_text_model: Option<PathBuf>,
    ai_tokenizer: Option<PathBuf>,
    ai_limit: usize,
    similar_scan: bool,
    similar_threshold: f32,
    similar_cancel_after: Option<usize>,
    face_index: Option<String>,
    face_match: Option<PathBuf>,
    job_ai_embed: Vec<String>,
    job_face_index: Vec<String>,
    job_cancel_after: Option<usize>,
    det_model: Option<PathBuf>,
    emb_model: Option<PathBuf>,
    bench_scroll: bool,
    probe: bool,
    window: bool,
    demo_migration_count: bool,
    passthrough: Vec<String>,
}

fn resource_root() -> PathBuf {
    if let Some(dir) = std::env::var_os("LAP_RUNE_RESOURCES_DIR") {
        let p = PathBuf::from(dir);
        if p.join("ffmpeg").is_dir() || p.join("models").is_dir() { return p; }
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(contents) = exe.parent().and_then(|p| p.parent())
    {
        let bundle_resources = contents.join("Resources");
        if bundle_resources.join("ffmpeg").is_dir() || bundle_resources.join("models").is_dir() {
            return bundle_resources;
        }
    }
    PathBuf::from("src-tauri/resources")
}

fn resource_path(rel: &str) -> PathBuf {
    resource_root().join(rel)
}

fn resource_models_dir() -> PathBuf {
    resource_path("models")
}

fn resource_ffmpeg(probe: bool) -> PathBuf {
    let arch = if cfg!(target_arch = "aarch64") { "aarch64" } else { "x86_64" };
    let name = if probe { "ffprobe" } else { "ffmpeg" };
    resource_path(&format!("ffmpeg/{name}-{arch}-apple-darwin"))
}

fn app_support_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    home.join("Library/Application Support/com.kamasylvia.lap-rune")
}

fn resolve_settings_path() -> PathBuf {
    std::env::var_os("LAP_RUNE_SETTINGS_FILE")
        .map(PathBuf::from)
        .unwrap_or_else(|| app_support_dir().join("settings.json"))
}

fn json_string_field(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\"");
    let start = body.find(&needle)? + needle.len();
    let rest = body[start..].trim_start();
    let rest = rest.strip_prefix(':')?.trim_start();
    if !rest.starts_with('"') { return None; }
    let mut out = String::new();
    let mut chars = rest[1..].chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => match chars.next()? {
                'n' => out.push('\n'),
                'r' => out.push('\r'),
                't' => out.push('\t'),
                '"' => out.push('"'),
                '\\' => out.push('\\'),
                '/' => out.push('/'),
                other => out.push(other),
            },
            '"' => return Some(out),
            other => out.push(other),
        }
    }
    None
}

fn official_lap_config_path() -> Option<PathBuf> {
    let home = std::env::var_os("HOME").map(PathBuf::from)?;
    Some(home.join("Library/Application Support/com.julyx10.lap/app-config.json"))
}

fn rune_libraries_dir() -> PathBuf {
    app_support_dir().join("libraries")
}

fn rune_default_db_path() -> PathBuf {
    rune_libraries_dir().join("default.db")
}

fn rune_default_cache_dir() -> PathBuf {
    app_support_dir().join("thumbnail-cache")
}

fn same_path(a: &std::path::Path, b: &std::path::Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

/// Official Lap paths that Lap Rune must never open read-write by default: the active
/// app-config database, its configured cache root/data dir, and the official app-support dir.
fn official_lap_owned_roots() -> (Option<PathBuf>, Vec<PathBuf>) {
    let Some(cfg_path) = official_lap_config_path() else { return (None, Vec::new()); };
    let mut roots = Vec::new();
    if let Some(parent) = cfg_path.parent() { roots.push(parent.to_path_buf()); }
    let Ok(body) = std::fs::read_to_string(&cfg_path) else { return (None, roots); };
    let current = json_string_field(&body, "current_library_id").unwrap_or_else(|| "default".to_string());
    let base = json_string_field(&body, "db_storage_dir")
        .map(PathBuf::from)
        .unwrap_or_else(|| cfg_path.parent().unwrap_or(Path::new(".")).join("libraries"));
    roots.push(base.clone());
    let db = base.join(format!("{current}.db"));
    let db = db.is_file().then_some(db);
    if let Some(cache) = json_string_field(&body, "thumbnail_cache_dir").map(PathBuf::from) {
        roots.push(cache);
    }
    (db, roots)
}

fn is_inside_fork_app_support(path: &std::path::Path) -> bool {
    let root = app_support_dir();
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let root_abs = std::fs::canonicalize(&root).unwrap_or(root);
    abs.starts_with(root_abs)
}

fn is_official_lap_db_path(path: &std::path::Path) -> bool {
    if is_inside_fork_app_support(path) {
        return false;
    }
    let (db, _) = official_lap_owned_roots();
    db.is_some_and(|db| same_path(&db, path))
}

fn is_official_lap_owned_path(path: &std::path::Path) -> bool {
    if is_inside_fork_app_support(path) {
        return false;
    }
    let (db, roots) = official_lap_owned_roots();
    if db.as_ref().is_some_and(|db| same_path(db, path)) {
        return true;
    }
    let abs = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    roots.iter().any(|root| {
        let root_abs = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        abs.starts_with(root_abs)
    })
}

/// Explicit selection of the official Lap database is allowed, but only by copying it
/// read-only into Lap Rune's own library directory first; the official file is never written.
fn isolate_official_db_path(path: PathBuf) -> Result<PathBuf, String> {
    if is_inside_fork_app_support(&path) || !is_official_lap_db_path(&path) {
        return Ok(path);
    }
    let dest = rune_libraries_dir().join("official-import.db");
    lap_core::copy_library_db_readonly(&path, &dest)?;
    eprintln!(
        "lap-rune-bridge: copied official Lap library read-only -> {}",
        dest.display()
    );
    Ok(dest)
}

#[derive(Debug, Clone)]
struct OfficialLapLibrary {
    id: String,
    name: String,
    db_path: PathBuf,
    db_file_size: i64,
}

#[derive(Debug, Clone)]
struct OfficialImportInfo {
    running: bool,
    source_dir: Option<String>,
    db_dir: Option<PathBuf>,
    thumbnail_root: Option<PathBuf>,
    app_cache_dir: Option<PathBuf>,
    libraries: Vec<OfficialLapLibrary>,
    error: Option<String>,
}

fn official_lap_storage_roots(home: &std::path::Path) -> Vec<(PathBuf, PathBuf)> {
    vec![
        (
            home.join("Library/Application Support/com.julyx10.lap"),
            home.join("Library/Caches/com.julyx10.lap"),
        ),
        (
            home.join("Library/Application Support/com.julyx10.lap.debug"),
            home.join("Library/Caches/com.julyx10.lap.debug"),
        ),
    ]
}

fn valid_official_library_id(id: &str) -> bool {
    !id.is_empty() && !id.contains('/') && !id.contains('\\') && id != "." && id != ".." && !id.contains("..")
}

fn official_lap_process_matches(pid: u32, comm: &str, self_pid: u32) -> bool {
    if pid == self_pid {
        return false;
    }
    let lower = comm.trim().to_ascii_lowercase();
    if lower.contains("lap-rune") || lower.contains("lap rune") {
        return false;
    }
    let basename = lower.rsplit(['/', '\\']).next().unwrap_or(&lower);
    matches!(basename, "lap" | "lap.exe")
}

#[cfg(unix)]
fn list_processes() -> Result<Vec<(u32, String)>, String> {
    let output = std::process::Command::new("ps")
        .args(["-ax", "-o", "pid=,comm="])
        .output()
        .map_err(|e| format!("Failed to inspect running processes: {}", e))?;
    if !output.status.success() {
        return Err(format!(
            "Failed to inspect running processes: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut processes = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.splitn(2, char::is_whitespace);
        let Some(pid) = parts.next().and_then(|value| value.parse::<u32>().ok()) else {
            continue;
        };
        let Some(comm) = parts.next() else {
            continue;
        };
        processes.push((pid, comm.trim().to_string()));
    }
    Ok(processes)
}

#[cfg(windows)]
fn list_processes() -> Result<Vec<(u32, String)>, String> {
    let output = std::process::Command::new("tasklist")
        .args(["/FO", "CSV", "/NH"])
        .output()
        .map_err(|e| format!("Failed to inspect running processes: {}", e))?;
    if !output.status.success() {
        return Err("tasklist failed".to_string());
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut processes = Vec::new();
    for line in text.lines() {
        let mut fields = line.split(',');
        let name = fields.next().unwrap_or("").trim().trim_matches('"');
        let Some(pid) = fields.next().and_then(|value| value.trim().trim_matches('"').parse::<u32>().ok()) else {
            continue;
        };
        if !name.is_empty() {
            processes.push((pid, name.to_string()));
        }
    }
    Ok(processes)
}

#[cfg(not(any(unix, windows)))]
fn list_processes() -> Result<Vec<(u32, String)>, String> {
    Err("Official Lap process detection is unsupported on this platform.".to_string())
}

fn is_official_lap_running() -> Result<bool, String> {
    let self_pid = std::process::id();
    Ok(list_processes()?
        .into_iter()
        .any(|(pid, comm)| official_lap_process_matches(pid, &comm, self_pid)))
}

/// Parse the top-level "libraries" array of official Lap app-config.json without a JSON
/// crate dependency. Each entry only needs its id/name pair.
fn parse_official_libraries(body: &str) -> Vec<(String, String)> {
    let needle = "\"libraries\"";
    let Some(key_pos) = body.find(needle) else { return Vec::new(); };
    let rest = &body[key_pos + needle.len()..];
    let Some(colon) = rest.find(':') else { return Vec::new(); };
    let rest = &rest[colon + 1..];
    let Some(arr_start) = rest.find('[') else { return Vec::new(); };
    let chars: Vec<(usize, char)> = rest[arr_start..].char_indices().collect();
    let mut brace_depth = 0i32;
    let mut bracket_depth = 0i32;
    let mut in_string = false;
    let mut escaped = false;
    let mut obj_start: Option<usize> = None;
    let mut entries = Vec::new();
    for (idx, ch) in chars {
        let byte = arr_start + idx;
        if in_string {
            if escaped { escaped = false; }
            else if ch == '\\' { escaped = true; }
            else if ch == '"' { in_string = false; }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '[' => bracket_depth += 1,
            ']' => {
                bracket_depth -= 1;
                if bracket_depth == 0 { break; }
            }
            '{' => {
                if bracket_depth == 1 && brace_depth == 0 { obj_start = Some(byte); }
                brace_depth += 1;
            }
            '}' => {
                brace_depth -= 1;
                if brace_depth == 0 && bracket_depth == 1 && let Some(start) = obj_start.take() {
                    let obj = &rest[start..=byte];
                    if let (Some(id), Some(name)) = (json_string_field(obj, "id"), json_string_field(obj, "name")) {
                        entries.push((id, name));
                    }
                }
            }
            _ => {}
        }
    }
    entries
}

fn official_lap_import_info() -> OfficialImportInfo {
    official_lap_import_info_from(None)
}

fn sibling_cache_dir(data_dir: &std::path::Path) -> PathBuf {
    let name = data_dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "com.julyx10.lap".to_string());
    match data_dir.parent() {
        Some(parent) => parent.join("..").join("Caches").join(name),
        None => PathBuf::from("Caches"),
    }
}

/// Import info for the default official roots, or for a user-chosen source:
/// a data directory holding app-config.json, an app-config.json file, or a
/// directory holding the library .db files directly (db_storage_dir).
fn official_lap_import_info_from(source: Option<&std::path::Path>) -> OfficialImportInfo {
    let running = is_official_lap_running().unwrap_or(true);
    let empty = |error: Option<String>| OfficialImportInfo { running, source_dir: None, db_dir: None, thumbnail_root: None, app_cache_dir: None, libraries: Vec::new(), error };
    let (data_dir, cache_dir, config_path): (PathBuf, PathBuf, PathBuf) = match source {
        Some(p) if p.is_file() => {
            let dir = p.parent().map(|d| d.to_path_buf()).unwrap_or_else(|| PathBuf::from("."));
            let cache = sibling_cache_dir(&dir);
            (dir, cache, p.to_path_buf())
        }
        Some(p) => {
            if !p.is_dir() {
                let mut info = empty(Some(format!("来源不存在: {}", p.display())));
                info.source_dir = Some(p.to_string_lossy().into_owned());
                return info;
            }
            let cache = sibling_cache_dir(p);
            (p.to_path_buf(), cache, p.join("app-config.json"))
        }
        None => {
            let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
                return empty(Some("HOME is not set".to_string()));
            };
            let Some((data, cache)) = official_lap_storage_roots(&home).into_iter().find(|(data, _)| data.is_dir()) else {
                return empty(None);
            };
            let config = data.join("app-config.json");
            (data, cache, config)
        }
    };
    let body = std::fs::read_to_string(&config_path).unwrap_or_default();
    let db_dir = json_string_field(&body, "db_storage_dir").map(PathBuf::from).unwrap_or_else(|| {
        let holds_dbs = source.is_some_and(|p| p.is_dir())
            && std::fs::read_dir(&data_dir).is_ok_and(|mut rd| rd.any(|e| e.is_ok_and(|e| e.path().extension().is_some_and(|x| x == "db"))));
        if holds_dbs { data_dir.clone() } else { data_dir.join("libraries") }
    });
    let thumbnail_root = json_string_field(&body, "thumbnail_cache_dir").map(PathBuf::from).unwrap_or_else(|| {
        [data_dir.join("lap-thumbnail-cache"), data_dir.join("..").join("lap-thumbnail-cache")]
            .into_iter()
            .find(|p| p.is_dir())
            .unwrap_or_else(|| cache_dir.clone())
    });
    let mut entries = parse_official_libraries(&body);
    if entries.is_empty() && let Ok(read_dir) = std::fs::read_dir(&db_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().and_then(|ext| ext.to_str()) != Some("db") { continue; }
            if let Some(stem) = path.file_stem().and_then(|name| name.to_str())
                && valid_official_library_id(stem)
            {
                entries.push((stem.to_string(), stem.to_string()));
            }
        }
        entries.sort_by_cached_key(|(_, name)| name.to_lowercase());
    }
    let libraries = entries
        .into_iter()
        .filter(|(id, _)| valid_official_library_id(id))
        .filter_map(|(id, name)| {
            let db_path = db_dir.join(format!("{id}.db"));
            let metadata = std::fs::metadata(&db_path).ok()?;
            metadata.is_file().then_some(OfficialLapLibrary {
                id,
                name,
                db_path,
                db_file_size: metadata.len() as i64,
            })
        })
        .collect();
    OfficialImportInfo {
        running,
        source_dir: Some(data_dir.to_string_lossy().into_owned()),
        db_dir: Some(db_dir.clone()),
        thumbnail_root: Some(thumbnail_root),
        app_cache_dir: Some(cache_dir),
        libraries,
        error: None,
    }
}

fn copy_cache_dir_merge(source: &std::path::Path, dest: &std::path::Path, copied: &mut u64, warnings: &mut Vec<String>) {
    if !source.is_dir() || same_path(source, dest) {
        return;
    }
    let mut stack = vec![(source.to_path_buf(), dest.to_path_buf())];
    while let Some((src, dst)) = stack.pop() {
        if let Err(error) = std::fs::create_dir_all(&dst) {
            warnings.push(format!("create cache dir {}: {error}", dst.display()));
            continue;
        }
        let Ok(read_dir) = std::fs::read_dir(&src) else {
            warnings.push(format!("read cache dir {}: failed", src.display()));
            continue;
        };
        for entry in read_dir.flatten() {
            let name = entry.file_name();
            if name == ".DS_Store" { continue; }
            let Ok(ft) = entry.file_type() else { continue; };
            let target = dst.join(&name);
            if ft.is_dir() {
                stack.push((entry.path(), target));
            } else if ft.is_file() {
                if target.exists() { continue; }
                match std::fs::copy(entry.path(), &target) {
                    Ok(_) => *copied += 1,
                    Err(error) => warnings.push(format!("copy cache {}: {error}", entry.path().display())),
                }
            }
        }
    }
}

fn official_import_info_for(s: &AppState) -> OfficialImportInfo {
    official_lap_import_info_from(s.official_import_source.borrow().as_deref())
}

fn open_official_import_dialog(st: &mut AppState) {
    let info = official_import_info_for(st);
    *st.official_import_selected.borrow_mut() = info.libraries.iter().map(|lib| lib.id.clone()).collect();
    *st.dialog_result.borrow_mut() = String::new();
    *st.official_import_info.borrow_mut() = Some(info);
    st.dialog.set(28);
}

fn official_import_browse_pill(dir: Option<PathBuf>) -> El {
    lap_pill("official-import-browse", "选择来源…".to_string(), false, move |_st: &mut AppState, tx: &mut Tx| {
        tx.open_folder(FileDialogOptions { title: "选择官方 Lap 来源（数据目录或 DB 目录）".to_string(), directory: dir.clone(), ..Default::default() }, |st: &mut AppState, result, _| {
            match result {
                Ok(Some(p)) => {
                    let info = official_lap_import_info_from(Some(&p));
                    *st.official_import_selected.borrow_mut() = info.libraries.iter().map(|l| l.id.clone()).collect();
                    *st.official_import_info.borrow_mut() = Some(info);
                    *st.official_import_source.borrow_mut() = Some(p.clone());
                    *st.dialog_result.borrow_mut() = format!("已切换来源: {}", p.display());
                }
                Ok(None) => {}
                Err(e) => *st.dialog_result.borrow_mut() = format!("无法打开来源选择: {e}"),
            }
        });
    })
}

fn run_official_import(st: &mut AppState) {
    let selected = st.official_import_selected.borrow().clone();
    let Some(info) = st.official_import_info.borrow().clone() else {
        *st.dialog_result.borrow_mut() = "官方 Lap 导入信息尚未加载".to_string();
        return;
    };
    if info.running {
        *st.dialog_result.borrow_mut() = "官方 Lap 正在运行，退出后才能导入".to_string();
        return;
    }
    if let Some(error) = &info.error {
        *st.dialog_result.borrow_mut() = format!("官方 Lap 导入信息不可用: {error}");
        return;
    }
    if selected.is_empty() {
        *st.dialog_result.borrow_mut() = "请选择要导入的资料库".to_string();
        return;
    }
    let dest_dir = rune_libraries_dir();
    if let Err(error) = std::fs::create_dir_all(&dest_dir) {
        *st.dialog_result.borrow_mut() = format!("创建资料库目录失败: {error}");
        return;
    }
    let cache_root = state_cache_root(st).unwrap_or_else(rune_default_cache_dir);
    if let Err(error) = std::fs::create_dir_all(&cache_root) {
        *st.dialog_result.borrow_mut() = format!("创建缓存目录失败: {error}");
        return;
    }
    let current_db = st.db_path.borrow().clone();
    let mut imported: Vec<(String, PathBuf)> = Vec::new();
    let mut cache_files = 0u64;
    let mut warnings: Vec<String> = Vec::new();
    for lib in info.libraries.iter().filter(|lib| selected.contains(&lib.id)) {
        let safe: String = lib.id.chars().map(|ch| if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' { ch } else { '_' }).collect();
        let mut dest_db = dest_dir.join(format!("official-{safe}.db"));
        let mut suffix = 2;
        while same_path(&dest_db, &current_db) {
            dest_db = dest_dir.join(format!("official-{safe}-{suffix}.db"));
            suffix += 1;
        }
        match lap_core::copy_library_db_readonly(&lib.db_path, &dest_db) {
            Ok(()) => {
                if let Some(thumb_root) = &info.thumbnail_root {
                    let src_cache = thumb_root.join(&lib.id);
                    if src_cache.is_dir() {
                        let dest_cache = cache_root.join(st.library_id.as_ref());
                        copy_cache_dir_merge(&src_cache, &dest_cache, &mut cache_files, &mut warnings);
                    }
                }
                imported.push((lib.name.clone(), dest_db));
            }
            Err(error) => warnings.push(format!("{}: {error}", lib.name)),
        }
    }
    if let (Some(app_cache), false) = (&info.app_cache_dir, imported.is_empty()) {
        for relative in ["raw-previews", "video_cache"] {
            copy_cache_dir_merge(&app_cache.join(relative), &cache_root.join(relative), &mut cache_files, &mut warnings);
        }
    }
    if imported.is_empty() {
        *st.dialog_result.borrow_mut() = format!("导入失败: {}", warnings.join("; "));
        return;
    }
    if let Some(lf) = st.library_file.as_ref() {
        for (name, db) in &imported {
            let _ = lap_core::LibraryStore::add(lf, name, &db.to_string_lossy());
        }
        let _ = reload_library_entries(st);
    }
    let first_db = imported[0].1.clone();
    let names: Vec<&str> = imported.iter().map(|(name, _)| name.as_str()).collect();
    let mut message = format!("已导入 {} 个资料库：{}", imported.len(), names.join(", "));
    if cache_files > 0 { message.push_str(&format!(" · 拷贝缓存 {cache_files} 个文件")); }
    if !warnings.is_empty() { message.push_str(&format!(" · 警告: {}", warnings.join("; "))); }
    match apply_db_path_live(st, &first_db.to_string_lossy()) {
        Ok(()) => {
            refresh_ui_sidebar(st);
            apply_filters(st);
            message.push_str(&format!(" · 已切换到 {}", imported[0].0));
        }
        Err(error) => message.push_str(&format!(" · 切换资料库失败: {error}")),
    }
    *st.dialog_result.borrow_mut() = message;
    st.dialog.set(4);
}

fn format_bytes_short(bytes: i64) -> String {
    let bytes = bytes.max(0) as f64;
    if bytes >= 1024.0 * 1024.0 * 1024.0 { format!("{:.1} GB", bytes / 1024.0 / 1024.0 / 1024.0) }
    else if bytes >= 1024.0 * 1024.0 { format!("{:.1} MB", bytes / 1024.0 / 1024.0) }
    else if bytes >= 1024.0 { format!("{:.1} KB", bytes / 1024.0) }
    else { format!("{bytes:.0} B") }
}

fn resolve_default_db(
    settings_path: &std::path::Path,
    library_file: Option<&std::path::Path>,
    ignore_saved: bool,
) -> Result<PathBuf, String> {
    if !ignore_saved
        && let Ok(body) = std::fs::read_to_string(settings_path)
        && let Some(saved) = config_get(&body, "library_path")
        && Path::new(&saved).is_file()
    {
        return isolate_official_db_path(PathBuf::from(saved));
    }
    if let Some(lf) = library_file
        && let Ok(entries) = lap_core::LibraryStore::list(lf)
    {
        for e in entries {
            let p = PathBuf::from(&e.path);
            let db = if p.is_dir() { p.join("library.db") } else { p };
            if db.is_file() { return isolate_official_db_path(db); }
        }
    }
    Ok(rune_default_db_path())
}

/// First-run settings must point at Lap Rune's own isolated DB/cache; never seed official
/// Lap paths (or leave them null so a later run could fall back to official config).
fn seed_isolated_settings(settings_path: &std::path::Path, db_path: &std::path::Path, cache_root: &std::path::Path) {
    let mut body = std::fs::read_to_string(settings_path).unwrap_or_default();
    if body.trim().is_empty() {
        body = "{}\n".to_string();
    }
    let needs_db = config_get(&body, "library_path")
        .is_none_or(|p| is_official_lap_owned_path(Path::new(&p)));
    if needs_db {
        body = config_set(&body, "library_path", Some(&db_path.to_string_lossy()));
    }
    let needs_db_dir = config_get(&body, "db_storage_dir")
        .is_none_or(|p| is_official_lap_owned_path(Path::new(&p)));
    if needs_db_dir {
        body = config_set(&body, "db_storage_dir", Some(&db_path.to_string_lossy()));
    }
    let needs_cache = config_get(&body, "thumbnail_cache_dir")
        .is_none_or(|p| is_official_lap_owned_path(Path::new(&p)));
    if needs_cache {
        body = config_set(&body, "thumbnail_cache_dir", Some(&cache_root.to_string_lossy()));
    }
    if needs_db || needs_db_dir || needs_cache {
        if let Some(parent) = settings_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Err(error) = std::fs::write(settings_path, body) {
            eprintln!("lap-rune-bridge: seed settings {}: {error}", settings_path.display());
        }
    }
}

fn parse_args() -> Result<Cli, String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut db_path: Option<PathBuf> = None;
    let mut probe = false;
    let mut demo_migration_count = false;
    let mut search: Option<String> = None;
    let mut scroll_y = 0.0_f32;
    let mut cache_root: Option<PathBuf> = None;
    let mut library_id = "default".to_string();
    let mut bench_scroll = false;
    let mut window = false;
    let mut map_lat: Option<f64> = None;
    let mut map_lon: Option<f64> = None;
    let mut map_zoom: u32 = 12;
    let mut map_pan_x: i32 = 0;
    let mut map_pan_y: i32 = 0;
    let mut markers: Vec<(f64, f64, Option<i64>)> = Vec::new();
    let mut events: Vec<String> = Vec::new();
    let mut tile_cache_dir: Option<PathBuf> = None;
    let mut image_soak: Option<PathBuf> = None;
    let mut image_soak_frames: usize = 8;
    let mut apply_rename: Option<String> = None;
    let mut xmp_rating: Option<u8> = None;
    let mut attach_tag: Option<String> = None;
    let mut detach_tag: Option<String> = None;
    let mut tag_list = false;
    let mut tag_for_file: Option<i64> = None;
    let mut tag_create: Option<String> = None;
    let mut tag_rename: Option<String> = None;
    let mut tag_delete: Option<i64> = None;
    let mut tag_apply: Option<String> = None;
    let mut tag_subtree: Option<i64> = None;
    let mut tag_move: Option<String> = None;
    let mut tag_delete_batch: Option<String> = None;
    let mut tag_name: Option<i64> = None;
    let mut query_stats = false;
    let mut query_group: Option<String> = None;
    let mut query_ids = false;
    let mut album_op: Option<String> = None;
    let mut library_file: Option<PathBuf> = None;
    let mut library_op: Option<String> = None;
    let mut xmp_op: Option<String> = None;
    let mut xmp_settings_file: Option<PathBuf> = None;
    let mut person_op: Option<String> = None;
    let mut ai_status = false;
    let mut model_dir: Option<PathBuf> = None;
    let mut ai_install: Option<String> = None;
    let mut ai_download: Option<String> = None;
    let mut ai_base_url: Option<String> = None;
    let mut ai_cancel_after: Option<u64> = None;
    let mut ai_manifest: Option<PathBuf> = None;
    let mut drop_paths: Option<String> = None;
    let mut drop_dest: Option<PathBuf> = None;
    let mut handle_arg: Option<String> = None;
    let mut paste_text: Option<String> = None;
    let mut open_url: Option<String> = None;
    let mut video_prepare: Option<PathBuf> = None;
    let mut video_cache_dir: Option<PathBuf> = None;
    let mut clear_video_cache: Option<PathBuf> = None;
    let mut dir_thumbs: Option<String> = None;
    let mut cache_migration: Option<String> = None;
    let mut cache_migration_count: Option<PathBuf> = None;
    let mut cache_migration_cancel_after: Option<u64> = None;
    let mut cache_migration_allow_missing = false;
    let mut diagnostics = false;
    let mut check_access: Option<PathBuf> = None;
    let mut index_album: Option<i64> = None;
    let mut index_cancel_after: Option<u64> = None;
    let mut config_op: Option<String> = None;
    let mut ignore_saved_library = false;
    let mut query_file_ids: Option<String> = None;
    let mut query_position: Option<i64> = None;
    let mut query_group_ids: Option<String> = None;
    let mut album_admin: Option<String> = None;
    let mut collection_admin: Option<String> = None;
    let mut db_helper: Option<String> = None;
    let mut smart_helper: Option<String> = None;
    let mut thumb_maint: Option<String> = None;
    let mut import_files: Vec<PathBuf> = Vec::new();
    let mut import_dest: Option<PathBuf> = None;
    let mut import_move = false;
    let mut db_rename: Option<String> = None;
    let mut rename_policy = "suffix".to_string();
    let mut backup_to: Option<PathBuf> = None;
    let mut backup_cache_root: Option<PathBuf> = None;
    let mut restore_from: Option<PathBuf> = None;
    let mut restore_db_dest: Option<PathBuf> = None;
    let mut restore_thumb_dest: Option<PathBuf> = None;
    let mut edit_output: Option<PathBuf> = None;
    let mut edit_rotate: i32 = -90;
    let mut edit_hflip = false;
    let mut delete_files: Vec<String> = Vec::new();
    let mut delete_companions: Vec<PathBuf> = Vec::new();
    let mut trash_dir: Option<PathBuf> = None;
    let mut delete_permanent = false;
    let mut meta_files: Vec<String> = Vec::new();
    let mut meta_rating: Option<i64> = None;
    let mut meta_title: Option<String> = None;
    let mut meta_description: Option<String> = None;
    let mut folder_create: Option<String> = None;
    let mut folder_rename: Option<String> = None;
    let mut folder_move: Option<String> = None;
    let mut folder_delete: Option<i64> = None;
    let mut folder_trash_dir: Option<PathBuf> = None;
    let mut folder_permanent = false;
    let mut thumb_cache_root: Option<PathBuf> = None;
    let mut montage_output: Option<PathBuf> = None;
    let mut montage_files: Vec<PathBuf> = Vec::new();
    let mut montage_border: u32 = 0;
    let mut montage_spacing: u32 = 0;
    let mut montage_color = "white".to_string();
    let mut dedup_scan = false;
    let mut dedup_cancel_after: Option<usize> = None;
    let mut freeform_output: Option<PathBuf> = None;
    let mut freeform_page = "800x500".to_string();
    let mut freeform_background = "black".to_string();
    let mut freeform_border_color = "white".to_string();
    let mut freeform_items: Vec<String> = Vec::new();
    let mut ai_embed: Option<String> = None;
    let mut ai_nearest: Option<PathBuf> = None;
    let mut ai_text: Option<String> = None;
    let mut ai_model: Option<PathBuf> = None;
    let mut ai_text_model: Option<PathBuf> = None;
    let mut ai_tokenizer: Option<PathBuf> = None;
    let mut ai_limit: usize = 5;
    let mut similar_scan = false;
    let mut similar_threshold: f32 = 0.9;
    let mut similar_cancel_after: Option<usize> = None;
    let mut face_index: Option<String> = None;
    let mut face_match: Option<PathBuf> = None;
    let mut job_ai_embed: Vec<String> = Vec::new();
    let mut job_face_index: Vec<String> = Vec::new();
    let mut job_cancel_after: Option<usize> = None;
    let mut det_model: Option<PathBuf> = None;
    let mut emb_model: Option<PathBuf> = None;
    let mut passthrough: Vec<String> = Vec::new();
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--db" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--db requires a path".to_string())?;
                db_path = Some(PathBuf::from(value));
                i += 1;
            }
            "--probe" => probe = true,
            "--window" => window = true,
            "--thumb" => {
                i += 1;
            }
            "--thumb-dir" => {
                i += 1;
            }
            "--cache-root" => {
                if let Some(value) = args.get(i + 1) {
                    cache_root = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--library-id" => {
                if let Some(value) = args.get(i + 1) {
                    library_id = value.clone();
                    i += 1;
                }
            }
            "--search" => {
                if let Some(value) = args.get(i + 1) {
                    search = Some(value.clone());
                    i += 1;
                }
            }
            "--scroll-y" => {
                if let Some(value) = args.get(i + 1) {
                    scroll_y = value.parse().unwrap_or(0.0);
                    i += 1;
                }
            }
            "--map-lat" => {
                if let Some(value) = args.get(i + 1) {
                    map_lat = value.parse().ok();
                    i += 1;
                }
            }
            "--map-lon" => {
                if let Some(value) = args.get(i + 1) {
                    map_lon = value.parse().ok();
                    i += 1;
                }
            }
            "--import-file" => {
                if let Some(value) = args.get(i + 1) {
                    import_files.push(PathBuf::from(value));
                    i += 1;
                }
            }
            "--import-dest" => {
                if let Some(value) = args.get(i + 1) {
                    import_dest = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--import-move" => {
                import_move = true;
            }
            "--face-index" => {
                if let Some(value) = args.get(i + 1) {
                    face_index = Some(value.clone());
                    i += 1;
                }
            }
            "--face-match" => {
                if let Some(value) = args.get(i + 1) {
                    face_match = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--job-ai-embed" => {
                if let Some(value) = args.get(i + 1) {
                    job_ai_embed.push(value.clone());
                    i += 1;
                }
            }
            "--job-face-index" => {
                if let Some(value) = args.get(i + 1) {
                    job_face_index.push(value.clone());
                    i += 1;
                }
            }
            "--job-cancel-after" => {
                if let Some(value) = args.get(i + 1) {
                    job_cancel_after = value.parse().ok();
                    i += 1;
                }
            }
            "--det-model" => {
                if let Some(value) = args.get(i + 1) {
                    det_model = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--emb-model" => {
                if let Some(value) = args.get(i + 1) {
                    emb_model = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--similar-scan" => {
                similar_scan = true;
            }
            "--similar-threshold" => {
                if let Some(value) = args.get(i + 1) {
                    similar_threshold = value.parse().unwrap_or(0.9);
                    i += 1;
                }
            }
            "--similar-cancel-after" => {
                if let Some(value) = args.get(i + 1) {
                    similar_cancel_after = value.parse().ok();
                    i += 1;
                }
            }
            "--ai-embed" => {
                if let Some(value) = args.get(i + 1) {
                    ai_embed = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-text" => {
                if let Some(value) = args.get(i + 1) {
                    ai_text = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-text-model" => {
                if let Some(value) = args.get(i + 1) {
                    ai_text_model = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--ai-tokenizer" => {
                if let Some(value) = args.get(i + 1) {
                    ai_tokenizer = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--ai-nearest" => {
                if let Some(value) = args.get(i + 1) {
                    ai_nearest = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--ai-model" => {
                if let Some(value) = args.get(i + 1) {
                    ai_model = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--ai-limit" => {
                if let Some(value) = args.get(i + 1) {
                    ai_limit = value.parse().unwrap_or(5);
                    i += 1;
                }
            }
            "--freeform-montage-output" => {
                if let Some(value) = args.get(i + 1) {
                    freeform_output = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--freeform-page" => {
                if let Some(value) = args.get(i + 1) {
                    freeform_page = value.clone();
                    i += 1;
                }
            }
            "--freeform-background" => {
                if let Some(value) = args.get(i + 1) {
                    freeform_background = value.clone();
                    i += 1;
                }
            }
            "--freeform-border-color" => {
                if let Some(value) = args.get(i + 1) {
                    freeform_border_color = value.clone();
                    i += 1;
                }
            }
            "--freeform-item" => {
                if let Some(value) = args.get(i + 1) {
                    freeform_items.push(value.clone());
                    i += 1;
                }
            }
            "--dedup-scan" => {
                dedup_scan = true;
            }
            "--dedup-cancel-after" => {
                if let Some(value) = args.get(i + 1) {
                    dedup_cancel_after = value.parse().ok();
                    i += 1;
                }
            }
            "--montage-output" => {
                if let Some(value) = args.get(i + 1) {
                    montage_output = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--montage-file" => {
                if let Some(value) = args.get(i + 1) {
                    montage_files.push(PathBuf::from(value));
                    i += 1;
                }
            }
            "--montage-border" => {
                if let Some(value) = args.get(i + 1) {
                    montage_border = value.parse().unwrap_or(0);
                    i += 1;
                }
            }
            "--montage-spacing" => {
                if let Some(value) = args.get(i + 1) {
                    montage_spacing = value.parse().unwrap_or(0);
                    i += 1;
                }
            }
            "--montage-color" => {
                if let Some(value) = args.get(i + 1) {
                    montage_color = value.clone();
                    i += 1;
                }
            }
            "--folder-create" => {
                if let Some(value) = args.get(i + 1) {
                    folder_create = Some(value.clone());
                    i += 1;
                }
            }
            "--folder-rename" => {
                if let Some(value) = args.get(i + 1) {
                    folder_rename = Some(value.clone());
                    i += 1;
                }
            }
            "--folder-move" => {
                if let Some(value) = args.get(i + 1) {
                    folder_move = Some(value.clone());
                    i += 1;
                }
            }
            "--folder-delete" => {
                if let Some(value) = args.get(i + 1) {
                    folder_delete = value.parse().ok();
                    i += 1;
                }
            }
            "--thumb-cache-root" => {
                if let Some(value) = args.get(i + 1) {
                    thumb_cache_root = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--folder-trash-dir" => {
                if let Some(value) = args.get(i + 1) {
                    folder_trash_dir = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--folder-permanent" => {
                folder_permanent = true;
            }
            "--meta-file" => {
                if let Some(value) = args.get(i + 1) {
                    meta_files.push(value.clone());
                    i += 1;
                }
            }
            "--meta-rating" => {
                if let Some(value) = args.get(i + 1) {
                    meta_rating = value.parse().ok();
                    i += 1;
                }
            }
            "--meta-title" => {
                if let Some(value) = args.get(i + 1) {
                    meta_title = Some(value.clone());
                    i += 1;
                }
            }
            "--meta-description" => {
                if let Some(value) = args.get(i + 1) {
                    meta_description = Some(value.clone());
                    i += 1;
                }
            }
            "--delete-file" => {
                if let Some(value) = args.get(i + 1) {
                    delete_files.push(value.clone());
                    i += 1;
                }
            }
            "--delete-companion" => {
                if let Some(value) = args.get(i + 1) {
                    delete_companions.push(PathBuf::from(value));
                    i += 1;
                }
            }
            "--trash-dir" => {
                if let Some(value) = args.get(i + 1) {
                    trash_dir = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--delete-permanent" => {
                delete_permanent = true;
            }
            "--edit-output" => {
                if let Some(value) = args.get(i + 1) {
                    edit_output = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--edit-rotate" => {
                if let Some(value) = args.get(i + 1) {
                    edit_rotate = value.parse().unwrap_or(-90);
                    i += 1;
                }
            }
            "--edit-hflip" => {
                edit_hflip = true;
            }
            "--backup-to" => {
                if let Some(value) = args.get(i + 1) {
                    backup_to = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--backup-cache-root" => {
                if let Some(value) = args.get(i + 1) {
                    backup_cache_root = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--restore-from" => {
                if let Some(value) = args.get(i + 1) {
                    restore_from = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--restore-db-dest" => {
                if let Some(value) = args.get(i + 1) {
                    restore_db_dest = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--restore-thumb-dest" => {
                if let Some(value) = args.get(i + 1) {
                    restore_thumb_dest = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--db-rename" => {
                if let Some(value) = args.get(i + 1) {
                    db_rename = Some(value.clone());
                    i += 1;
                }
            }
            "--rename-policy" => {
                if let Some(value) = args.get(i + 1) {
                    rename_policy = value.clone();
                    i += 1;
                }
            }
            "--attach-tag" => {
                if let Some(value) = args.get(i + 1) {
                    attach_tag = Some(value.clone());
                    i += 1;
                }
            }
            "--detach-tag" => {
                if let Some(value) = args.get(i + 1) {
                    detach_tag = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-list" => tag_list = true,
            "--tag-for-file" => {
                if let Some(value) = args.get(i + 1) {
                    tag_for_file = value.parse().ok();
                    i += 1;
                }
            }
            "--tag-create" => {
                if let Some(value) = args.get(i + 1) {
                    tag_create = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-rename" => {
                if let Some(value) = args.get(i + 1) {
                    tag_rename = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-delete" => {
                if let Some(value) = args.get(i + 1) {
                    tag_delete = value.parse().ok();
                    i += 1;
                }
            }
            "--tag-apply" => {
                if let Some(value) = args.get(i + 1) {
                    tag_apply = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-subtree" => {
                if let Some(value) = args.get(i + 1) {
                    tag_subtree = value.parse().ok();
                    i += 1;
                }
            }
            "--tag-move" => {
                if let Some(value) = args.get(i + 1) {
                    tag_move = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-delete-batch" => {
                if let Some(value) = args.get(i + 1) {
                    tag_delete_batch = Some(value.clone());
                    i += 1;
                }
            }
            "--tag-name" => {
                if let Some(value) = args.get(i + 1) {
                    tag_name = value.parse().ok();
                    i += 1;
                }
            }
            "--query-stats" => query_stats = true,
            "--query-group" => {
                if let Some(value) = args.get(i + 1) {
                    query_group = Some(value.clone());
                    i += 1;
                }
            }
            "--query-ids" => query_ids = true,
            "--album-op" => {
                if let Some(value) = args.get(i + 1) {
                    album_op = Some(value.clone());
                    i += 1;
                }
            }
            "--library-file" => {
                if let Some(value) = args.get(i + 1) {
                    library_file = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--library-op" => {
                if let Some(value) = args.get(i + 1) {
                    library_op = Some(value.clone());
                    i += 1;
                }
            }
            "--xmp-op" => {
                if let Some(value) = args.get(i + 1) {
                    xmp_op = Some(value.clone());
                    i += 1;
                }
            }
            "--xmp-settings-file" => {
                if let Some(value) = args.get(i + 1) {
                    xmp_settings_file = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--person-op" => {
                if let Some(value) = args.get(i + 1) {
                    person_op = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-status" => ai_status = true,
            "--model-dir" => {
                if let Some(value) = args.get(i + 1) {
                    model_dir = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--ai-install" => {
                if let Some(value) = args.get(i + 1) {
                    ai_install = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-download" => {
                if let Some(value) = args.get(i + 1) {
                    ai_download = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-base-url" => {
                if let Some(value) = args.get(i + 1) {
                    ai_base_url = Some(value.clone());
                    i += 1;
                }
            }
            "--ai-manifest" => {
                if let Some(value) = args.get(i + 1) { ai_manifest = Some(PathBuf::from(value)); i += 1; }
            }
            "--ai-cancel-after" => {
                if let Some(value) = args.get(i + 1) {
                    ai_cancel_after = value.parse().ok();
                    i += 1;
                }
            }
            "--thumb-maint" => {
                if let Some(value) = args.get(i + 1) {
                    thumb_maint = Some(value.clone());
                    i += 1;
                }
            }
            "--drop-paths" => {
                if let Some(value) = args.get(i + 1) { drop_paths = Some(value.clone()); i += 1; }
            }
            "--drop-dest" => {
                if let Some(value) = args.get(i + 1) { drop_dest = Some(PathBuf::from(value)); i += 1; }
            }
            "--handle-arg" => {
                if let Some(value) = args.get(i + 1) { handle_arg = Some(value.clone()); i += 1; }
            }
            "--paste-text" => {
                if let Some(value) = args.get(i + 1) { paste_text = Some(value.clone()); i += 1; }
            }
            "--open-url" => {
                if let Some(value) = args.get(i + 1) { open_url = Some(value.clone()); i += 1; }
            }
            "--video-prepare" => {
                if let Some(value) = args.get(i + 1) { video_prepare = Some(PathBuf::from(value)); i += 1; }
            }
            "--video-cache-dir" => {
                if let Some(value) = args.get(i + 1) { video_cache_dir = Some(PathBuf::from(value)); i += 1; }
            }
            "--clear-video-cache" => {
                if let Some(value) = args.get(i + 1) { clear_video_cache = Some(PathBuf::from(value)); i += 1; }
            }
            "--dir-thumbs" => {
                if let Some(value) = args.get(i + 1) { dir_thumbs = Some(value.clone()); i += 1; }
            }
            "--cache-migration" => {
                if let Some(value) = args.get(i + 1) { cache_migration = Some(value.clone()); i += 1; }
            }
            "--cache-migration-count" => {
                if let Some(value) = args.get(i + 1) { cache_migration_count = Some(PathBuf::from(value)); i += 1; }
            }
            "--cache-migration-cancel-after" => {
                if let Some(value) = args.get(i + 1) { cache_migration_cancel_after = value.parse().ok(); i += 1; }
            }
            "--cache-migration-allow-missing" => cache_migration_allow_missing = true,
            "--diagnostics" => diagnostics = true,
            "--check-access" => {
                if let Some(value) = args.get(i + 1) { check_access = Some(PathBuf::from(value)); i += 1; }
            }
            "--config-op" => {
                if let Some(value) = args.get(i + 1) { config_op = Some(value.clone()); i += 1; }
            }
            "--ignore-saved-library" => ignore_saved_library = true,
            "--query-file-ids" => {
                if let Some(value) = args.get(i + 1) { query_file_ids = Some(value.clone()); i += 1; }
            }
            "--query-position" => {
                if let Some(value) = args.get(i + 1) { query_position = value.parse().ok(); i += 1; }
            }
            "--query-group-ids" => {
                if let Some(value) = args.get(i + 1) { query_group_ids = Some(value.clone()); i += 1; }
            }
            "--album-admin" => {
                if let Some(value) = args.get(i + 1) { album_admin = Some(value.clone()); i += 1; }
            }
            "--collection-admin" => {
                if let Some(value) = args.get(i + 1) { collection_admin = Some(value.clone()); i += 1; }
            }
            "--db-helper" => {
                if let Some(value) = args.get(i + 1) { db_helper = Some(value.clone()); i += 1; }
            }
            "--smart-helper" => {
                if let Some(value) = args.get(i + 1) { smart_helper = Some(value.clone()); i += 1; }
            }
            "--index-album" => {
                if let Some(value) = args.get(i + 1) {
                    index_album = value.parse().ok();
                    i += 1;
                }
            }
            "--index-cancel-after" => {
                if let Some(value) = args.get(i + 1) {
                    index_cancel_after = value.parse().ok();
                    i += 1;
                }
            }
            "--xmp-rating" => {
                if let Some(value) = args.get(i + 1) {
                    xmp_rating = value.parse().ok();
                    i += 1;
                }
            }
            "--apply-rename" => {
                if let Some(value) = args.get(i + 1) {
                    apply_rename = Some(value.clone());
                    i += 1;
                }
            }
            "--image-soak" => {
                if let Some(value) = args.get(i + 1) {
                    image_soak = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--image-soak-frames" => {
                if let Some(value) = args.get(i + 1) {
                    image_soak_frames = value.parse().unwrap_or(8);
                    i += 1;
                }
            }
            "--tile-cache-dir" => {
                if let Some(value) = args.get(i + 1) {
                    tile_cache_dir = Some(PathBuf::from(value));
                    i += 1;
                }
            }
            "--map-pan-x" => {
                if let Some(value) = args.get(i + 1) {
                    map_pan_x = value.parse().unwrap_or(0);
                    i += 1;
                }
            }
            "--map-pan-y" => {
                if let Some(value) = args.get(i + 1) {
                    map_pan_y = value.parse().unwrap_or(0);
                    i += 1;
                }
            }
            "--marker" => {
                if let Some(value) = args.get(i + 1) {
                    let mut parts = value.split(',');
                    if let (Some(a), Some(b)) = (parts.next(), parts.next())
                        && let (Ok(lat), Ok(lon)) = (a.parse::<f64>(), b.parse::<f64>())
                    {
                        markers.push((lat, lon, parts.next().and_then(|v| v.parse().ok())));
                    }
                    i += 1;
                }
            }
            "--events" => {
                if let Some(value) = args.get(i + 1) {
                    events = value.split(',').map(|s| s.trim().to_string()).collect();
                    i += 1;
                }
            }
            "--keys" => {
                if let Some(value) = args.get(i + 1) {
                    events = value
                        .split(',')
                        .map(normalize_map_key)
                        .collect();
                    i += 1;
                }
            }
            "--map-zoom" => {
                if let Some(value) = args.get(i + 1) {
                    map_zoom = value.parse().unwrap_or(12);
                    i += 1;
                }
            }
            "--bench-scroll" => bench_scroll = true,
            "--demo-migration-count" => demo_migration_count = true,
            other => {
                passthrough.push(other.to_string());
                if (other.starts_with("--snap") || other.starts_with("--tree"))
                    && let Some(next) = args.get(i + 1)
                    && !next.starts_with("--")
                {
                    passthrough.push(next.clone());
                    i += 1;
                }
            }
        }
        i += 1;
    }
    let default_settings = resolve_settings_path();
    let db_path = match db_path {
        Some(path) => isolate_official_db_path(path)?,
        None => resolve_default_db(&default_settings, library_file.as_deref(), ignore_saved_library)?,
    };
    if cache_root.is_none() {
        cache_root = std::fs::read_to_string(&default_settings)
            .ok()
            .and_then(|body| config_get(&body, "thumbnail_cache_dir"))
            .map(PathBuf::from)
            .filter(|p| !p.as_os_str().is_empty() && !is_official_lap_owned_path(p));
    }
    if cache_root.is_none() {
        cache_root = Some(rune_default_cache_dir());
    }
    let thumb_path = args
        .iter()
        .position(|arg| arg == "--thumb")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            lap_core::first_viewable_file_path(&db_path)
                .ok()
                .flatten()
                .unwrap_or_else(|| PathBuf::from("/tmp/lap-thumb-test.png"))
        });
    let thumb_dir = args
        .iter()
        .position(|arg| arg == "--thumb-dir")
        .and_then(|index| args.get(index + 1))
        .map(PathBuf::from);
    Ok(Cli {
        db_path,
        thumb_path,
        thumb_dir,
        cache_root,
        library_id,
        search,
        scroll_y,
        map_lat,
        map_lon,
        map_zoom,
        map_pan_x,
        map_pan_y,
        markers,
        events,
        tile_cache_dir,
        image_soak,
        image_soak_frames,
        apply_rename,
        xmp_rating,
        attach_tag,
        detach_tag,
        tag_list,
        tag_for_file,
        tag_create,
        tag_rename,
        tag_delete,
        tag_apply,
        tag_subtree,
        tag_move,
        tag_delete_batch,
        tag_name,
        query_stats,
        query_group,
        query_ids,
        album_op,
        library_file,
        library_op,
        xmp_op,
        xmp_settings_file,
        person_op,
        ai_status,
        model_dir,
        ai_install,
        ai_download,
        ai_base_url,
        ai_cancel_after,
        ai_manifest,
        drop_paths,
        drop_dest,
        handle_arg,
        paste_text,
        open_url,
        video_prepare,
        video_cache_dir,
        clear_video_cache,
        dir_thumbs,
        cache_migration,
        cache_migration_count,
        cache_migration_cancel_after,
        cache_migration_allow_missing,
        diagnostics,
        check_access,
        index_album,
        index_cancel_after,
        config_op,
        query_file_ids,
        query_position,
        query_group_ids,
        album_admin,
        collection_admin,
        db_helper,
        smart_helper,
        thumb_maint,
        import_files,
        import_dest,
        import_move,
        db_rename,
        rename_policy,
        backup_to,
        backup_cache_root,
        restore_from,
        restore_db_dest,
        restore_thumb_dest,
        edit_output,
        edit_rotate,
        edit_hflip,
        delete_files,
        delete_companions,
        trash_dir,
        delete_permanent,
        meta_files,
        meta_rating,
        meta_title,
        meta_description,
        folder_create,
        folder_rename,
        folder_move,
        folder_delete,
        folder_trash_dir,
        folder_permanent,
        thumb_cache_root,
        montage_output,
        montage_files,
        montage_border,
        montage_spacing,
        montage_color,
        dedup_scan,
        dedup_cancel_after,
        freeform_output,
        freeform_page,
        freeform_background,
        freeform_border_color,
        freeform_items,
        ai_embed,
        ai_nearest,
        ai_text,
        ai_model,
        ai_text_model,
        ai_tokenizer,
        ai_limit,
        similar_scan,
        similar_threshold,
        similar_cancel_after,
        face_index,
        face_match,
        job_ai_embed,
        job_face_index,
        job_cancel_after,
        det_model,
        emb_model,
        bench_scroll,
        probe,
        window,
        demo_migration_count,
        passthrough,
    })
}

/// Apply synthetic headless input events to a map viewport (R3 seam):
/// right/left/up/down pan one tile; zoomin/zoomout step zoom (clamped).
fn normalize_map_key(key: &str) -> String {
    match key.trim() {
        "ArrowRight" | "Right" | "right" => "right".to_string(),
        "ArrowLeft" | "Left" | "left" => "left".to_string(),
        "ArrowUp" | "Up" | "up" => "up".to_string(),
        "ArrowDown" | "Down" | "down" => "down".to_string(),
        "Equal" | "Plus" | "=" | "+" | "zoomin" | "zoom-in" => "zoomin".to_string(),
        "Minus" | "-" | "zoomout" | "zoom-out" => "zoomout".to_string(),
        other => other.to_string(),
    }
}

/// Shared key/event handler for the map surface (on_key and --keys/--events
/// both route through here): pan one tile, zoom step, identity no-op.
fn apply_map_events(vp: &mut lap_core::MapViewport, events: &[String]) {
    for event in events {
        match event.as_str() {
            "right" => vp.pan_by_tiles(1, 0),
            "left" => vp.pan_by_tiles(-1, 0),
            "up" => vp.pan_by_tiles(0, -1),
            "down" => vp.pan_by_tiles(0, 1),
            "zoomin" | "zoom-in" => vp.zoom_in(),
            "zoomout" | "zoom-out" => vp.zoom_out(),
            "identity" | "none" => vp.pan_by_tiles(0, 0),
            _ => {}
        }
    }
}

static IMAGE_WAKER: std::sync::OnceLock<Waker> = std::sync::OnceLock::new();

const GRID_WINDOW_ROWS: usize = 12;
static GRID_SCROLL_OFFSET_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

fn grid_scroll_offset_px() -> f32 {
    f32::from_bits(GRID_SCROLL_OFFSET_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

fn grid_window_start_for(offset: f32, stride: f32, total_rows: usize) -> usize {
    if total_rows <= GRID_WINDOW_ROWS {
        return 0;
    }
    let row = ((offset.max(0.0) / stride.max(1.0)).floor() as usize).min(total_rows - 1);
    row.saturating_sub(GRID_WINDOW_ROWS / 2).min(total_rows - GRID_WINDOW_ROWS)
}

fn setup(s: &mut AppState, waker: Waker) {
    apply_filters(s);
    let _ = IMAGE_WAKER.set(waker.clone());
    if let Some(video) = &s.video {
        video.set_waker(waker);
    }
}

struct ViewerVideo {
    key: String,
    player: Player,
}

fn live_video_id_for(s: &AppState, image_id: i64) -> Option<i64> {
    s.live_pairs
        .iter()
        .find(|(img_id, _)| *img_id == image_id)
        .map(|(_, video_id)| *video_id)
}

fn motion_clip_path(record_id: i64, source: &Path) -> PathBuf {
    let mut hash: u64 = 0xcbf29ce484222325;
    for byte in source.to_string_lossy().as_bytes() {
        hash ^= *byte as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    if let Ok(meta) = std::fs::metadata(source) {
        hash ^= meta.len();
        hash = hash.wrapping_mul(0x100000001b3);
    }
    std::env::temp_dir().join(format!("lap-rune-motion-{record_id}-{hash:x}.mp4"))
}

fn motion_video_len(s: &AppState, record: &FileRecord) -> Option<u64> {
    if record.file_type != Some(0) && record.file_type != Some(1) {
        return None;
    }
    if let Some(cached) = s.motion_probe.borrow().get(&record.id).copied() {
        return cached;
    }
    let db = s.db_path.borrow().clone();
    let info = lap_core::original_file_path(&db, record.id)
        .ok()
        .flatten()
        .and_then(|path| {
            let ext = path.extension()?.to_string_lossy().to_ascii_lowercase();
            if ext != "jpg" && ext != "jpeg" {
                return None;
            }
            let bytes = std::fs::read(&path).ok()?;
            let info = MotionPhotoReader.motion_info(&bytes);
            info.has_motion.then_some(info.video_len)
        });
    s.motion_probe.borrow_mut().insert(record.id, info);
    info
}

fn clamp_viewer_pan(pan: (f32, f32), zoom: f32, rotate: i32, box_w: f32, box_h: f32) -> (f32, f32) {
    let z = zoom.max(1.0);
    let (rw, rh) = if rotate.rem_euclid(180) == 90 {
        (box_h, box_w)
    } else {
        (box_w, box_h)
    };
    let max_x = ((rw * z - box_w) * 0.5).max(0.0);
    let max_y = ((rh * z - box_h) * 0.5).max(0.0);
    (pan.0.clamp(-max_x, max_x), pan.1.clamp(-max_y, max_y))
}

fn probe_video_duration_ms(path: &Path) -> u64 {
    let ffprobe = resource_ffmpeg(true);
    let output = std::process::Command::new(ffprobe)
        .args(["-v", "error", "-show_entries", "format=duration", "-of", "csv=p=0"])
        .arg(path)
        .output();
    match output {
        Ok(out) if out.status.success() => {
            let text = String::from_utf8_lossy(&out.stdout);
            text.trim()
                .parse::<f64>()
                .ok()
                .filter(|seconds| *seconds >= 0.0)
                .map(|seconds| (seconds * 1000.0).round() as u64)
                .unwrap_or(0)
        }
        _ => 0,
    }
}

fn viewer_video_player(s: &AppState) -> Option<Player> {
    s.viewer_video.borrow().as_ref().map(|v| v.player.clone())
}

fn viewer_video_play(s: &AppState) {
    if let Some(video) = viewer_video_player(s) {
        video.play();
        s.playback.borrow_mut().play();
    }
}

fn viewer_video_pause(s: &AppState) {
    if let Some(video) = viewer_video_player(s) {
        let duration_s = s.playback.borrow().duration_ms as f64 / 1000.0;
        let t = if duration_s > 0.0 { video.time().clamp(0.0, duration_s) } else { video.time().max(0.0) };
        let mut playback = s.playback.borrow_mut();
        playback.position_ms = (t * 1000.0).round() as u64;
        playback.pause();
        video.pause();
    }
}

/// Bind the active viewer's video player to the selected record: a real video file, an
/// embedded Motion Photo clip extracted to a per-record temp path, or the paired Live Photo
/// MOV. Switching sources creates a new Player and resets playback; closing/switching back
/// to a still drops the previous player so no stale asset stays bound.
fn sync_viewer_video(s: &AppState, record: Option<&FileRecord>) -> Option<Player> {
    if s.viewer_open.get()
        && let Some(rec) = record
    {
        let db = s.db_path.borrow().clone();
        let request: Option<(String, PathBuf)> = if rec.file_type == Some(2) {
            lap_core::original_file_path(&db, rec.id)
                .ok()
                .flatten()
                .filter(|p| p.is_file())
                .map(|source| (format!("file:{}", source.display()), source))
        } else if s.viewer_motion_active.get() && motion_video_len(s, rec).is_some() {
            lap_core::original_file_path(&db, rec.id)
                .ok()
                .flatten()
                .filter(|p| p.is_file())
                .and_then(|source| {
                    let clip = motion_clip_path(rec.id, &source);
                    if !clip.is_file() {
                        let bytes = std::fs::read(&source).ok()?;
                        MotionPhotoReader.extract_to_file(&bytes, &clip).ok()?;
                    }
                    Some((format!("motion:{}", rec.id), clip))
                })
        } else if s.viewer_live_mode.get()
            && let Some(video_id) = live_video_id_for(s, rec.id)
        {
            lap_core::original_file_path(&db, video_id)
                .ok()
                .flatten()
                .filter(|p| p.is_file())
                .map(|source| (format!("live:{}:{}", rec.id, video_id), source))
        } else {
            None
        };
        if let Some((key, source)) = request {
            let mut slot = s.viewer_video.borrow_mut();
            let changed = slot.as_ref().is_none_or(|v| v.key != key);
            if changed {
                let source_text = source.to_string_lossy().into_owned();
                let player = Player::new(MediaSource::from(source_text.as_str()));
                player.set_muted(s.video_muted.get());
                player.set_volume(s.video_volume.get());
                player.set_looping(s.video_loop.get());
                if let Some(waker) = IMAGE_WAKER.get() {
                    player.set_waker(waker.clone());
                }
                let duration_ms = probe_video_duration_ms(&source);
                *s.playback.borrow_mut() = lap_core::PlaybackState::new(duration_ms);
                *slot = Some(ViewerVideo { key, player });
            }
            return slot.as_ref().map(|v| v.player.clone());
        }
        *s.viewer_video.borrow_mut() = None;
        *s.playback.borrow_mut() = lap_core::PlaybackState::new(0);
        return None;
    }
    if s.viewer_video.borrow().is_some() {
        *s.viewer_video.borrow_mut() = None;
        *s.playback.borrow_mut() = lap_core::PlaybackState::new(0);
    }
    None
}

fn json_quoted(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    out.push('"');
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Decode one JSON string literal starting at the opening quote. Returns the decoded
/// value and the number of bytes consumed (including both quotes).
fn json_unescape_string(input: &str) -> Option<(String, usize)> {
    let mut chars = input.char_indices();
    let (_, first) = chars.next()?;
    if first != '"' {
        return None;
    }
    let mut out = String::new();
    while let Some((idx, ch)) = chars.next() {
        match ch {
            '"' => return Some((out, idx + ch.len_utf8())),
            '\\' => {
                let (_, esc) = chars.next()?;
                match esc {
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    '/' => out.push('/'),
                    'b' => out.push('\u{08}'),
                    'f' => out.push('\u{0c}'),
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    'u' => {
                        let mut code = 0u32;
                        for _ in 0..4 {
                            let (_, hex) = chars.next()?;
                            code = code * 16 + hex.to_digit(16)?;
                        }
                        if (0xD800..=0xDBFF).contains(&code) {
                            let mut lookahead = chars.clone();
                            let (_, slash) = lookahead.next()?;
                            let (_, u) = lookahead.next()?;
                            if slash == '\\' && u == 'u' {
                                let mut low = 0u32;
                                for _ in 0..4 {
                                    let (_, hex) = lookahead.next()?;
                                    low = low * 16 + hex.to_digit(16)?;
                                }
                                if (0xDC00..=0xDFFF).contains(&low) {
                                    chars = lookahead;
                                    let combined = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                    out.push(char::from_u32(combined)?);
                                    continue;
                                }
                            }
                        }
                        out.push(char::from_u32(code)?);
                    }
                    _ => return None,
                }
            }
            c if (c as u32) < 0x20 => return None,
            c => out.push(c),
        }
    }
    None
}

/// Byte length of one JSON value starting at `input`, used to replace or read a single
/// top-level-ish value without being confused by commas/braces inside string literals.
fn json_value_len(input: &str) -> usize {
    let bytes = input.as_bytes();
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace()).unwrap_or(bytes.len());
    if bytes.get(start) == Some(&b'"') {
        let mut i = start + 1;
        let mut escaped = false;
        while i < bytes.len() {
            let b = bytes[i];
            if escaped {
                escaped = false;
            } else if b == b'\\' {
                escaped = true;
            } else if b == b'"' {
                return i + 1;
            }
            i += 1;
        }
        return bytes.len();
    }
    input.find([',', '}', ']']).unwrap_or(input.len())
}

fn config_get(body: &str, key: &str) -> Option<String> {
    let v = saved_value(body, key)?;
    if v.is_empty() || v == "null" { None } else { Some(v) }
}
fn persist_setting_key(state: &AppState, key: &str, value: Option<&str>) -> bool {
    let Some(path) = state.settings_file.as_ref() else { return false; };
    let body = std::fs::read_to_string(path.as_ref()).unwrap_or_default();
    let next = config_set(&body, key, value);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path.as_ref(), next).is_ok()
}
#[derive(Debug, Clone, Default)]
struct SemanticSearchJob {
    running: bool,
    cancelled: bool,
    query: String,
    results: Vec<(i64, f32)>,
    message: String,
    version: u64,
}

#[derive(Debug, Clone, Default)]
struct AiDownloadProgress {
    running: bool,
    finished: bool,
    cancelled: bool,
    current: String,
    done_models: usize,
    total_models: usize,
    written: u64,
    total: Option<u64>,
    message: String,
    version: u64,
    cancel_requested: bool,
}

fn xmp_sync(state: &mut AppState, file_id: i64, favorite: Option<bool>, rating: Option<u8>, description: Option<String>) {
    if !state.xmp_auto_writeback.get() {
        return;
    }
    let db = state.db_path.borrow().clone();
    let Ok(Some(path)) = lap_core::original_file_path(&db, file_id) else {
        return;
    };
    let mut fields = lap_core::XmpSidecar::read_fields(&path).ok().flatten().unwrap_or_default();
    if let Some(value) = favorite {
        fields.favorite = Some(value);
    }
    if let Some(value) = rating {
        fields.rating = Some(value);
    }
    if let Some(value) = description {
        fields.description = Some(value);
    }
    if let Err(error) = lap_core::XmpSidecar::write_fields(&path, &fields) {
        *state.dialog_result.borrow_mut() = format!("XMP 写回失败: {error}");
    }
}

fn xmp_sync_culling(state: &mut AppState, file_id: i64, culling: Option<u8>) {
    if !state.xmp_auto_writeback.get() {
        return;
    }
    let db = state.db_path.borrow().clone();
    let Ok(Some(path)) = lap_core::original_file_path(&db, file_id) else {
        return;
    };
    let mut fields = lap_core::XmpSidecar::read_fields(&path).ok().flatten().unwrap_or_default();
    fields.culling_flag = culling;
    if let Err(error) = lap_core::XmpSidecar::write_fields(&path, &fields) {
        *state.dialog_result.borrow_mut() = format!("XMP 写回失败: {error}");
    }
}

fn state_cache_root(s: &AppState) -> Option<PathBuf> {
    s.cache_root.borrow().clone()
}

fn rebuild_thumb_paths(s: &AppState, root: Option<&Path>) {
    let recs = s.all_records.borrow();
    let paths: Vec<Option<PathBuf>> = recs.iter().map(|record| {
        match (root, record.thumb_key.as_ref(), record.album_id) {
            (Some(root), Some(key), Some(album_id)) => lap_core::thumb_cache_path(root, &s.library_id, album_id, key, "jpg").ok(),
            _ => None,
        }
    }).collect();
    *s.thumb_paths.borrow_mut() = paths;
    s.thumb_cache.borrow_mut().clear();
    s.thumb_gen_attempted.borrow_mut().clear();
}

fn apply_db_path_live(state: &mut AppState, entered: &str) -> Result<(), String> {
    let value = entered.trim();
    if value.is_empty() {
        return Err("数据库路径不能为空".to_string());
    }
    let raw = PathBuf::from(value);
    let target = if raw.is_file() {
        raw
    } else if raw.is_dir() && raw.join("library.db").is_file() {
        raw.join("library.db")
    } else {
        return Err(format!("数据库路径无效（找不到 .db 文件）: {value}"));
    };
    let query = FilesQuery { offset: 0, limit: 10_000, name_contains: None, ..Default::default() };
    let records = SqliteFileQuery::new(&target).query_files(&query).map_err(|e| format!("打开数据库失败: {e}"))?;
    let snapshot = lap_core::sqlite_sidebar_snapshot(&target);
    *state.db_path.borrow_mut() = target.clone();
    *state.sidebar.borrow_mut() = snapshot.0;
    *state.sidebar_filter_ids.borrow_mut() = snapshot.1;
    *state.all_records.borrow_mut() = records.clone();
    *state.records.borrow_mut() = records;
    state.selected_nav.set(0);
    state.selected_file.set(0);
    state.folder_selected.set(None);
    state.multi_selected.borrow_mut().clear();
    state.custom_filter_ids.replace(None);
    state.calendar_day.replace(None);
    state.filter_index.set(0);
    state.flag_index.set(0);
    state.date_index.set(0);
    state.tag_filter_edit.text.clear();
    state.collection_filter_edit.text.clear();
    state.search_edit.text.clear();
    state.context_file.set(None);
    let root = state_cache_root(state);
    rebuild_thumb_paths(state, root.as_deref());
    state.db_storage_dir.replace(Some(value.to_string()));
    *state.library_path.borrow_mut() = Some(target.to_string_lossy().into_owned());
    let _ = persist_setting_key(state, "db_storage_dir", Some(value));
    let _ = persist_setting_key(state, "library_path", Some(&target.to_string_lossy()));
    Ok(())
}

fn apply_cache_path_live(state: &mut AppState, entered: &str) -> Result<(), String> {
    let value = entered.trim();
    if value.is_empty() {
        return Err("缓存路径不能为空".to_string());
    }
    let raw = PathBuf::from(value);
    if !raw.is_dir() {
        return Err(format!("缓存路径无效（目录不存在）: {value}"));
    }
    *state.cache_root.borrow_mut() = Some(raw.clone());
    rebuild_thumb_paths(state, Some(&raw));
    state.thumbnail_cache_dir.replace(Some(value.to_string()));
    let _ = persist_setting_key(state, "thumbnail_cache_dir", Some(value));
    Ok(())
}

fn start_ai_download(state: &mut AppState, missing: Vec<String>, base: String) {
    let progress = std::sync::Arc::new(std::sync::Mutex::new(AiDownloadProgress {
        running: true,
        current: missing.first().cloned().unwrap_or_default(),
        total_models: missing.len(),
        message: "下载中…".to_string(),
        version: 1,
        ..Default::default()
    }));
    *state.ai_progress.borrow_mut() = Some(progress.clone());
    let model_dir = state.model_dir.as_ref().clone();
    std::thread::spawn(move || {
        let mut ok_count = 0usize;
        let mut error = String::new();
        let mut cancelled = false;
        for (idx, name) in missing.iter().enumerate() {
            let total = lap_core::ai_model_total_size(&base, name);
            {
                let mut p = progress.lock().unwrap();
                if p.cancel_requested {
                    cancelled = true;
                    break;
                }
                p.current = name.clone();
                p.done_models = idx;
                p.written = 0;
                p.total = total;
                p.version += 1;
            }
            let res = lap_core::ai_download_model_url(&base, &model_dir, name, None, |written| {
                let mut p = progress.lock().unwrap();
                p.written = written;
                if p.total.is_none() { p.total = total; }
                p.version += 1;
                p.cancel_requested
            });
            match res {
                Ok(_) => ok_count += 1,
                Err(e) => {
                    if e.contains("cancelled") || progress.lock().unwrap().cancel_requested {
                        cancelled = true;
                    } else {
                        error = e;
                    }
                    break;
                }
            }
        }
        let mut p = progress.lock().unwrap();
        p.running = false;
        p.finished = true;
        p.cancelled = cancelled;
        p.done_models = ok_count;
        p.message = if cancelled {
            format!("已取消（完成 {ok_count} 个）")
        } else if error.is_empty() {
            format!("模型下载完成 {ok_count} 个")
        } else {
            format!("模型下载 {ok_count} 个，错误: {error}")
        };
        p.version += 1;
    });
}

fn xmp_sync_tags(state: &mut AppState, file_id: i64) {
    if !state.xmp_auto_writeback.get() {
        return;
    }
    let db = state.db_path.borrow().clone();
    let Ok(Some(path)) = lap_core::original_file_path(&db, file_id) else {
        return;
    };
    let Ok(tags) = lap_core::TagStore::for_file(&db, file_id) else {
        return;
    };
    let mut fields = lap_core::XmpSidecar::read_fields(&path).ok().flatten().unwrap_or_default();
    fields.tags = tags;
    if let Err(error) = lap_core::XmpSidecar::write_fields(&path, &fields) {
        *state.dialog_result.borrow_mut() = format!("XMP 写回失败: {error}");
    }
}

fn app_commit_short() -> String {
    std::process::Command::new("git")
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .args(["rev-parse", "--short", "HEAD"])
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}
fn config_set(body: &str, key: &str, value: Option<&str>) -> String {
    let encoded = value.map(json_quoted).unwrap_or_else(|| "null".to_string());
    let needle = format!("\"{key}\":");
    if let Some(start) = body.find(&needle) {
        let rest_start = start + needle.len();
        let rest = &body[rest_start..];
        let end_rel = json_value_len(rest);
        let end = rest_start + end_rel;
        return format!("{}{}{}", &body[..rest_start], encoded, &body[end..]);
    }
    let trimmed = body.trim_end();
    let insert_at = trimmed.rfind('}').unwrap_or(trimmed.len());
    let prefix = &trimmed[..insert_at];
    let sep = if prefix.trim().trim_end_matches('{').trim().is_empty() { "" } else { "," };
    format!("{prefix}{sep}\"{key}\":{encoded}}}{}", if trimmed.ends_with('\n') { "\n" } else { "" })
}
fn handle_config_op(op: &str, settings_path: Option<&PathBuf>, default_cache: Option<&PathBuf>) -> Result<String, String> {
    let body = settings_path.and_then(|p| std::fs::read_to_string(p).ok()).unwrap_or_else(|| "{}\n".to_string());
    if op == "show" || op == "resolve-db" || op == "resolve-cache" {
        let db = config_get(&body, "db_storage_dir");
        let cache = config_get(&body, "thumbnail_cache_dir");
        let resolved_cache = cache.clone().or_else(|| default_cache.map(|p| p.to_string_lossy().into_owned()));
        return Ok(format!(
            "StorageConfig: db={:?} custom_db={} cache={:?} custom_cache={} resolved_cache={:?}",
            db, db.is_some(), cache, cache.is_some(), resolved_cache
        ));
    }
    let (key, value) = if let Some(dir) = op.strip_prefix("set-db:") {
        let path = Path::new(dir);
        if !path.is_dir() { return Err(format!("db storage dir does not exist: {dir}")); }
        ("db_storage_dir", Some(dir))
    } else if let Some(dir) = op.strip_prefix("set-cache:") {
        let path = Path::new(dir);
        if !path.is_dir() { return Err(format!("thumbnail cache dir does not exist: {dir}")); }
        ("thumbnail_cache_dir", Some(dir))
    } else if op == "clear-db" {
        ("db_storage_dir", None)
    } else if op == "clear-cache" {
        ("thumbnail_cache_dir", None)
    } else {
        return Err("expected show|resolve-db|resolve-cache|set-db:<dir>|set-cache:<dir>|clear-db|clear-cache".to_string());
    };
    let path = settings_path.ok_or_else(|| "missing settings file: set LAP_RUNE_SETTINGS_FILE".to_string())?;
    let updated = config_set(&body, key, value);
    if let Some(parent) = path.parent() { let _ = std::fs::create_dir_all(parent); }
    let tmp = path.with_extension(format!("json.tmp-{}", std::process::id()));
    std::fs::write(&tmp, &updated).map_err(|e| format!("write config temp: {e}"))?;
    std::fs::rename(&tmp, path).map_err(|e| format!("install config: {e}"))?;
    let db = config_get(&updated, "db_storage_dir");
    let cache = config_get(&updated, "thumbnail_cache_dir");
    Ok(format!(
        "StorageConfig: db={:?} custom_db={} cache={:?} custom_cache={}",
        db, db.is_some(), cache, cache.is_some()
    ))
}

fn saved_value(body: &str, key: &str) -> Option<String> {
    let needle = format!("\"{key}\":");
    let start = body.find(&needle)? + needle.len();
    let rest = body[start..].trim_start();
    if rest.starts_with('"') {
        let (value, _) = json_unescape_string(rest)?;
        Some(value)
    } else {
        let end = rest.find([',', '}', ']']).unwrap_or(rest.len());
        let literal = rest[..end].trim();
        if literal.is_empty() || literal == "null" {
            None
        } else {
            Some(literal.to_string())
        }
    }
}

fn saved_usize(body: &str, key: &str) -> Option<usize> {
    saved_value(body, key)?.parse().ok()
}

fn poll_slideshow(s: &mut AppState, clock: f64, tx: &mut Tx) {
    if !s.slideshow_playing.get() || s.finished.get() {
        return;
    }
    let next = s.slideshow_next.get();
    if next == 0.0 {
        s.slideshow_next.set(clock + s.slideshow_interval_ms.get() as f64 / 1000.0);
        tx.wake_after(Duration::from_millis(s.slideshow_interval_ms.get()));
        return;
    }
    if clock >= next {
        s.slideshow_ticks.set(s.slideshow_ticks.get() + 1);
        if s.auto_advance.get() {
            let count = s.records.borrow().len();
            if count > 0 {
                s.selected_file.set((s.selected_file.get() + 1) % count);
                s.slide_anim_at.set(clock);
            }
        }
        s.slideshow_next
            .set(clock + s.slideshow_interval_ms.get() as f64 / 1000.0);
    }
    tx.wake_after(Duration::from_millis(s.slideshow_interval_ms.get()));
}

fn on_key(s: &mut AppState, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if ev.is_command('=') || ev.is_command('+') {
        let steps = [0.8_f32, 0.9, 1.0, 1.1, 1.2];
        let cur = s.font_scale.get();
        let idx = steps.iter().position(|v| (*v - cur).abs() < 0.01).unwrap_or(2);
        let next = steps[(idx + 1).min(steps.len() - 1)];
        s.font_scale.set(next);
        FONT_SCALE_BITS.store(next.to_bits(), std::sync::atomic::Ordering::Relaxed);
        let _ = save_ui_state(s);
        return true;
    }
    if ev.is_command('-') {
        let steps = [0.8_f32, 0.9, 1.0, 1.1, 1.2];
        let cur = s.font_scale.get();
        let idx = steps.iter().position(|v| (*v - cur).abs() < 0.01).unwrap_or(2);
        let next = steps[idx.saturating_sub(1)];
        s.font_scale.set(next);
        FONT_SCALE_BITS.store(next.to_bits(), std::sync::atomic::Ordering::Relaxed);
        let _ = save_ui_state(s);
        return true;
    }
    if ev.is_command('0') {
        s.font_scale.set(1.0);
        FONT_SCALE_BITS.store(1.0_f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
        let _ = save_ui_state(s);
        return true;
    }
    if ev.is_command('b') {
        let hidden = settings_extra_value(s, "sidebar_hidden") != "true";
        s.settings_values.borrow_mut().insert("sidebar_hidden".to_string(), hidden.to_string());
        let _ = save_ui_state(s);
        return true;
    }
    if ev.is_command(',') {
        s.dialog.set(4);
        return true;
    }
    if ev.is_command('/') {
        s.screen_mode.set(6);
        return true;
    }
    if ev.is_command('f') && ev.mods.ctrl && s.viewer_open.get() {
        s.viewer_fullscreen.set(!s.viewer_fullscreen.get());
        return true;
    }
    if matches!(ev.key, Key::Escape) {
        // Close the topmost layer first: dialog over viewer, then viewer, then selection/menu.
        if s.sort_menu_open.replace(false) | s.filter_panel_open.replace(false) {
            return true;
        }
        if s.dialog.get() != 0 {
            let next = if s.dialog.get() == 28 { 4 } else { 0 };
            s.dialog.set(next);
            s.dialog_permanent_armed.set(false);
            if next == 4 {
                *s.official_import_info.borrow_mut() = Some(official_import_info_for(s));
            }
            return true;
        }
        if s.viewer_open.get() {
            s.viewer_open.set(false);
            s.viewer_fullscreen.set(false);
            return true;
        }
        if s.context_file.get().is_some() {
            s.context_file.set(None);
            return true;
        }
        if !s.multi_selected.borrow().is_empty() {
            s.multi_selected.borrow_mut().clear();
            return true;
        }
        if s.screen_mode.get() != 0 {
            s.screen_mode.set(0);
            return true;
        }
        return true;
    }
    if ev.is_command('e') {
        external_open_selected(s);
        return true;
    }
    if ev.is_command('r') {
        if ev.mods.shift {
            apply_filters(s);
            *s.external_open_status.borrow_mut() = format!("Refresh: 已重新加载 {} 个文件", s.records.borrow().len());
        } else {
            reveal_selected(s);
        }
        return true;
    }
    if !s.viewer_open.get() && s.dialog.get() == 0
        && matches!(&ev.key, Key::Text(t) if t == " ")
    {
        s.viewer_open.set(true);
        return true;
    }
    if !s.viewer_open.get() && s.dialog.get() == 0 && !s.multi_selected.borrow().is_empty() {
        match &ev.key {
            Key::Delete | Key::Backspace => { lap_bulk_run(s, 4); return true; }
            Key::Text(t) if t == "t" => { lap_bulk_run(s, 3); return true; }
            Key::Text(t) if t == "f" => { lap_bulk_run(s, 1); return true; }
            Key::Text(t) if t == "5" => { lap_bulk_run(s, 2); return true; }
            _ => {}
        }
    }
    if matches!(ev.key, Key::ContextMenu | Key::Function(10)) && !s.viewer_open.get() {
        if let Some(rec) = s.records.borrow().get(s.selected_file.get()) {
            let id = rec.id;
            s.context_file.set(Some(id));
            return true;
        }
        return false;
    }
    // Lap file.copy / file.copyPath / file.paste: ⌘C copies the selection, ⌥⌘C puts its paths on the
    // system clipboard, ⌘V pastes (imports a copy) into the current folder.
    if ev.is_command('c') && !s.viewer_open.get() && s.dialog.get() == 0 {
        let ids = lap_bulk_ids(s);
        if ev.mods.alt {
            let db = s.db_path.borrow().clone();
            let text = ids.iter().filter_map(|id| lap_core::original_file_path(&db, *id).ok().flatten())
                .map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
            tx.copy(text);
            *s.external_open_status.borrow_mut() = format!("CopyPath: 已复制 {} 个路径", ids.len());
        } else {
            *s.clipboard_file_ids.borrow_mut() = ids.clone();
            *s.external_open_status.borrow_mut() = format!("Copy: 已复制 {} 个文件", ids.len());
        }
        return true;
    }
    if ev.is_command('v') && !s.viewer_open.get() && s.dialog.get() == 0 && s.clipboard_file_ids.borrow().is_empty() {
        // DND-03: nothing copied inside the app → paste file paths from the OS clipboard text (one per line).
        tx.read_clipboard(|st: &mut AppState, content: &rune::ClipboardContent, _tx: &mut Tx| {
            let sources: Vec<PathBuf> = content.text().lines().map(|l| l.trim().trim_start_matches("file://")).filter(|l| !l.is_empty()).map(PathBuf::from).filter(|p| p.is_file()).collect();
            let db = st.db_path.borrow().clone();
            let album = st.sidebar.borrow().lines().nth(st.selected_nav.get()).and_then(album_id_from_sidebar_line).unwrap_or(1);
            let dest = match st.folder_selected.get() {
                Some(fid) => lap_core::folder_path(&db, fid).unwrap_or_default(),
                None => lap_core::album_root_path(&db, album).unwrap_or_default(),
            };
            let status = if sources.is_empty() {
                "Paste: 剪贴板中没有可粘贴的文件路径".to_string()
            } else {
                match lap_core::import_and_organize(&sources, std::path::Path::new(&dest), lap_core::ImportMode::Copy) {
                    Ok(outcomes) => format!("Paste: 已从剪贴板粘贴 {} 个文件 → {dest}", outcomes.iter().filter(|o| !o.skipped_duplicate).count()),
                    Err(error) => format!("Paste error: {error}"),
                }
            };
            *st.external_open_status.borrow_mut() = status.clone();
            *st.search_status.borrow_mut() = status;
            apply_filters(st);
        });
        return true;
    }
    if ev.is_command('v') && !s.viewer_open.get() && s.dialog.get() == 0 {
        let ids = s.clipboard_file_ids.borrow().clone();
        let db = s.db_path.borrow().clone();
        let sources: Vec<PathBuf> = ids.iter().filter_map(|id| lap_core::original_file_path(&db, *id).ok().flatten()).collect();
        let album = s.sidebar.borrow().lines().nth(s.selected_nav.get()).and_then(album_id_from_sidebar_line).unwrap_or(1);
        let dest = match s.folder_selected.get() {
            Some(fid) => lap_core::folder_path(&db, fid).unwrap_or_default(),
            None => lap_core::album_root_path(&db, album).unwrap_or_default(),
        };
        let status = if sources.is_empty() {
            "Paste: 剪贴板为空".to_string()
        } else if dest.is_empty() {
            "Paste: 未找到目标文件夹".to_string()
        } else {
            match lap_core::import_and_organize(&sources, std::path::Path::new(&dest), lap_core::ImportMode::Copy) {
                Ok(outcomes) => {
                    let imported = outcomes.iter().filter(|o| !o.skipped_duplicate).count();
                    format!("Paste: 已粘贴 {imported} 个文件 → {dest}")
                }
                Err(error) => format!("Paste error: {error}"),
            }
        };
        *s.external_open_status.borrow_mut() = status.clone();
        *s.search_status.borrow_mut() = status;
        apply_filters(s);
        return true;
    }
    // Lap file.moveTo ⇧⌘M: import dialog in move mode seeded with the selection.
    if ev.is_command('m') && !s.viewer_open.get() && s.dialog.get() == 0 {
        let db = s.db_path.borrow().clone();
        let paths: Vec<PathBuf> = lap_bulk_ids(s).iter().filter_map(|id| lap_core::original_file_path(&db, *id).ok().flatten()).collect();
        *s.pending_import.borrow_mut() = paths;
        s.import_move.set(true);
        s.dialog.set(1);
        return true;
    }
    // Lap file.deletePermanently ⌘⌥⌫ / file.delete ⌫ (single): delete dialog; the chord forces the
    // permanent path regardless of `file_delete_behavior`.
    if !s.viewer_open.get() && s.dialog.get() == 0 && s.multi_selected.borrow().is_empty()
        && matches!(ev.key, Key::Delete | Key::Backspace)
    {
        s.dialog_force_permanent.set(ev.mods.cmd && ev.mods.alt);
        s.dialog_permanent_armed.set(false);
        s.dialog.set(3);
        return true;
    }
    // Lap view.zoomIn/zoomOut (thumbnails) ↑/↓ in the grid.
    if !s.viewer_open.get() && s.dialog.get() == 0 && s.screen_mode.get() == 0 && matches!(ev.key, Key::Up | Key::Down) {
        let delta = if matches!(ev.key, Key::Up) { 20.0 } else { -20.0 };
        s.grid_size.set((s.grid_size.get() + delta).clamp(150.0, 330.0));
        let _ = save_ui_state(s);
        return true;
    }
    if ev.is_command('a') && !s.viewer_open.get() && s.dialog.get() == 0 {
        let mut set = s.multi_selected.borrow_mut();
        set.clear();
        for rec in s.records.borrow().iter() { set.insert(rec.id); }
        return true;
    }
    if ev.is_command('d') && !s.viewer_open.get() && s.dialog.get() == 0 {
        s.multi_selected.borrow_mut().clear();
        return true;
    }
    if ev.is_command('i') && !s.viewer_open.get() && s.dialog.get() == 0 {
        let selected: std::collections::HashSet<i64> = s.multi_selected.borrow().iter().copied().collect();
        let inverted = s.records.borrow().iter().map(|r| r.id).filter(|id| !selected.contains(id)).collect();
        *s.multi_selected.borrow_mut() = inverted;
        return true;
    }
    if s.screen_mode.get() == 6 && matches!(ev.key, Key::Enter) {
        let q = s.search_edit.text.trim().to_lowercase();
        let db = s.db_path.borrow().clone();
        let ids = if q.is_empty() { Vec::new() } else { lap_core::search_file_ids(&db, &q).unwrap_or_default() };
        s.custom_filter_ids.replace(Some(ids));
        s.calendar_day.replace(None);
        s.screen_mode.set(0);
        apply_filters(s);
        return true;
    }
    if !s.viewer_open.get()
        && let Key::Text(t) = &ev.key
    {
        match t.as_str() {
            "g" => {
                s.view_mode.set(0);
                s.list_view.set(false);
                return true;
            }
            "l" => {
                s.view_mode.set(1);
                s.list_view.set(true);
                return true;
            }
            "m" => {
                open_metadata_dialog(s);
                return true;
            }
            "i" => {
                s.info_open.set(!s.info_open.get());
                return true;
            }
            "B" => {
                s.view_background.set((s.view_background.get() + 1) % 6);
                let _ = save_ui_state(s);
                return true;
            }
            "z" => {
                s.grid_size.set(210.0);
                let _ = save_ui_state(s);
                return true;
            }
            "1" | "2" | "3" | "4" | "5" => {
                apply_rating_selected(s, t.parse::<u8>().unwrap_or(0));
                return true;
            }
            "f" => {
                let next = !s.records.borrow().get(s.selected_file.get()).is_some_and(|r| r.is_favorite);
                apply_favorite_selected(s, next);
                return true;
            }
            "s" => {
                apply_similar_filter(s);
                return true;
            }
            "=" | "+" => {
                s.grid_size.set((s.grid_size.get() + 20.0).clamp(150.0, 330.0));
                let _ = save_ui_state(s);
                return true;
            }
            "-" => {
                s.grid_size.set((s.grid_size.get() - 20.0).clamp(150.0, 330.0));
                let _ = save_ui_state(s);
                return true;
            }
            "d" => {
                s.date_index.set((s.date_index.get() + 1) % 3);
                apply_filters(s);
                let _ = save_ui_state(s);
                return true;
            }
            "o" => {
                let ids: Vec<i64> = s.folder_rows.iter().map(|r| r.id).collect();
                let next = match s.folder_selected.get() {
                    None => ids.first().copied(),
                    Some(cur) => ids.iter().position(|&x| x == cur).and_then(|i| ids.get(i + 1).copied()),
                };
                s.folder_selected.set(next);
                apply_filters(s);
                let _ = save_ui_state(s);
                return true;
            }
            "r" => {
                s.filter_index.set(0);
                s.flag_index.set(0);
                s.date_index.set(0);
                s.folder_selected.set(None);
                s.custom_filter_ids.replace(None);
                s.calendar_day.replace(None);
                s.tag_filter_edit.text.clear();
                s.collection_filter_edit.text.clear();
                apply_filters(s);
                let _ = save_ui_state(s);
                return true;
            }
            "c" => { s.screen_mode.set(1); return true; }
            "b" => { add_selected_to_collection(s); return true; }
            "v" => { s.screen_mode.set(5); return true; }
            "q" => { s.screen_mode.set(6); return true; }
            "n" => { s.screen_mode.set(8); return true; }
            "e" => { s.dialog.set(4); return true; }
            "p" => { apply_culling_selected(s, 1); return true; }
            "x" => { apply_culling_selected(s, 2); return true; }
            "u" => { apply_culling_selected(s, 0); return true; }
            "t" => {
                let tag = { let t = s.tag_filter_edit.text.trim().to_string(); if t.is_empty() { "选中".to_string() } else { t } };
                apply_tag_selected(s, &tag);
                return true;
            }
            "k" => {
                if let Some((_, id)) = selected_record_id(s) { s.context_file.set(Some(id)); return true; }
            }
            "0" => { apply_rating_selected(s, 0); return true; }
            _ => {}
        }
    }
    if !s.viewer_open.get() && s.screen_mode.get() == 5
        && let Key::Text(t) = &ev.key
    {
        match t.as_str() {
            "+" => { s.map_zoom_ui.set((s.map_zoom_ui.get() * 1.25).min(4.0)); return true; }
            "-" => { s.map_zoom_ui.set((s.map_zoom_ui.get() / 1.25).max(0.5)); return true; }
            "a" => { let (x, y) = s.map_pan_ui.get(); s.map_pan_ui.set((x + 60.0, y)); return true; }
            "d" => { let (x, y) = s.map_pan_ui.get(); s.map_pan_ui.set((x - 60.0, y)); return true; }
            "w" => { let (x, y) = s.map_pan_ui.get(); s.map_pan_ui.set((x, y + 50.0)); return true; }
            "s" => { let (x, y) = s.map_pan_ui.get(); s.map_pan_ui.set((x, y - 50.0)); return true; }
            _ => {}
        }
    }
    if s.viewer_open.get()
        && let Key::Text(t) = &ev.key
    {
        match t.as_str() {
            "+" | "=" => {
                s.viewer_zoom.set((s.viewer_zoom.get() * 1.25).min(8.0));
                return true;
            }
            "-" => {
                s.viewer_zoom.set((s.viewer_zoom.get() / 1.25).max(0.25));
                return true;
            }
            "0" => {
                s.viewer_zoom.set(1.0);
                s.viewer_rotate.set(0);
                return true;
            }
            "z" => {
                s.viewer_zoom.set(1.0);
                return true;
            }
            "c" => {
                s.compare_mode.set(!s.compare_mode.get());
                return true;
            }
            "e" => {
                external_open_selected(s);
                return true;
            }
            "s" => {
                let next = !s.slideshow_playing.get();
                s.slideshow_playing.set(next);
                s.slideshow_next.set(0.0);
                if next {
                    tx.wake_after(Duration::from_millis(s.slideshow_interval_ms.get()));
                }
                return true;
            }
            "B" => {
                s.view_background.set((s.view_background.get() + 1) % 6);
                let _ = save_ui_state(s);
                return true;
            }
            _ => {}
        }
    }
    if let Some(video) = viewer_video_player(s) {
        match &ev.key {
            Key::Text(t) if t == " " => {
                if s.playback.borrow().playing {
                    viewer_video_pause(s);
                } else {
                    viewer_video_play(s);
                }
                return true;
            }
            Key::Text(t) if t == "." => {
                let mut playback = s.playback.borrow_mut();
                playback.skip_forward(250);
                video.seek(playback.position_ms as f64 / 1000.0);
                return true;
            }
            Key::Text(t) if t == "," => {
                let mut playback = s.playback.borrow_mut();
                playback.skip_back(250);
                video.seek(playback.position_ms as f64 / 1000.0);
                return true;
            }
            _ => {}
        }
    }
    if s.viewer_open.get()
        && let Some((id, _)) = selected_dialog_record(s)
    {
        let db = s.db_path.borrow().clone();
            if let Key::Text(t) = &ev.key {
                match t.as_str() {
                    "f" => {
                        let next = !s.viewer_favorite.get();
                        if lap_core::set_file_favorite(&db, id, next).is_ok() {
                            s.viewer_favorite.set(next);
                            if let Some(rec) = s.records.borrow_mut().get_mut(s.selected_file.get()) { rec.is_favorite = next; }
                            xmp_sync(s, id, Some(next), None, None);
                        }
                        return true;
                    }
                    "r" => {
                        s.viewer_rotate.set(s.viewer_rotate.get() + 90);
                        return true;
                    }
                    "m" => {
                        open_metadata_dialog(s);
                        return true;
                    }
                    "y" => {
                        let cur = settings_extra_value(s, "raw_preview_source").parse::<usize>().unwrap_or(0);
                        s.settings_values.borrow_mut().insert("raw_preview_source".to_string(), ((cur + 1) % 3).to_string());
                        let _ = save_ui_state(s);
                        return true;
                    }
                    "R" => { s.viewer_rotate.set(s.viewer_rotate.get() - 90); return true; }
                    "p" => { apply_culling_selected(s, 1); return true; }
                    "x" => { apply_culling_selected(s, 2); return true; }
                    "u" => { apply_culling_selected(s, 0); return true; }
                    "t" => {
                        let tag = { let t = s.tag_filter_edit.text.trim().to_string(); if t.is_empty() { "选中".to_string() } else { t } };
                        apply_tag_selected(s, &tag);
                        return true;
                    }
                    "1" | "2" | "3" | "4" | "5" => {
                        let rating = t.parse::<i64>().unwrap_or(0);
                        if lap_core::set_file_rating(&db, id, rating).is_ok() {
                            s.viewer_rating.set(rating as u8);
                            if let Some(rec) = s.records.borrow_mut().get_mut(s.selected_file.get()) { rec.rating = Some(rating); }
                            xmp_sync(s, id, None, Some(rating as u8), None);
                        }
                        return true;
                    }
                    "[" => { s.viewer_rotate.set(s.viewer_rotate.get() - 90); return true; }
                    "]" => { s.viewer_rotate.set(s.viewer_rotate.get() + 90); return true; }
                    _ => {}
                }
            }
            // Lap `view.previous/next/pageUp/pageDown/first/last` (←/→/PgUp/PgDn, ⌘↑/⌘↓ and Home/End).
            let n = s.records.borrow().len();
            let last = n.saturating_sub(1);
            let cur = s.selected_file.get();
            let page = |delta: i64| Some((cur as i64 + delta).clamp(0, last as i64) as usize);
            let next = match (&ev.key, ev.mods.cmd) {
                (Key::Left, false) => page(-1),
                (Key::Right, false) => page(1),
                (Key::PageUp, false) => page(-10),
                (Key::PageDown, false) => page(10),
                (Key::Home, _) | (Key::Up, true) => Some(0),
                (Key::End, _) | (Key::Down, true) => Some(last),
                (Key::Left | Key::Right | Key::PageUp | Key::PageDown | Key::Up | Key::Down, _) => Some(cur),
                _ => None,
            };
            if let Some(next) = next {
                if let Some(rec) = s.records.borrow().get(next) {
                    s.viewer_favorite.set(rec.is_favorite);
                    s.viewer_rating.set(rec.rating.unwrap_or(0).clamp(0, 5) as u8);
                    s.viewer_culling.set(rec.culling_flag.unwrap_or(0).clamp(0, 2) as u8);
                }
                s.selected_file.set(next);
                s.viewer_zoom.set(1.0);
                s.viewer_rotate.set(0);
                return true;
            }
    }
    let token = match &ev.key {
        Key::Right => "right",
        Key::Left => "left",
        Key::Up => "up",
        Key::Down => "down",
        Key::Text(t) if t == "+" || t == "=" => "zoomin",
        Key::Text(t) if t == "-" => "zoomout",
        Key::Text(t) if t == "0" => "identity",
        _ => return false,
    };
    if let Some(vp) = s.map_vp.borrow_mut().as_mut() {
        apply_map_events(vp, &[token.to_string()]);
        true
    } else {
        false
    }
}

struct AppState {
    lines: Rc<str>,
    job_status: Rc<RefCell<String>>,
    finished: Cell<bool>,
    script_mode: bool,
    window_mode: bool,
    images: Rc<Vec<Image>>,
    video: Option<Player>,
    video_poster: Option<Image>,
    playback: RefCell<lap_core::PlaybackState>,
    viewer_video: RefCell<Option<ViewerVideo>>,
    live_pairs: Rc<Vec<(i64, i64)>>,
    map_images: RefCell<Rc<Vec<Image>>>,
    map_tiles_loaded: Cell<bool>,
    tile_cache_dir: Option<PathBuf>,
    map_vp: RefCell<Option<lap_core::MapViewport>>,
    map_markers: Rc<Vec<(f64, f64, Option<i64>)>>,
    map_offline_msg: Rc<str>,
    job: Option<jobs::JobHandle>,
    selected_nav: Cell<usize>,
    selected_file: Cell<usize>,
    filter_index: Cell<u8>,
    sort_index: Cell<u8>,
    flag_index: Cell<u8>,
    date_index: Cell<u8>,
    tag_filter_edit: TextEdit,
    collection_filter_edit: TextEdit,
    list_view: Cell<bool>,
    viewer_fit: Cell<bool>,
    viewer_open: Cell<bool>,
    viewer_fullscreen: Cell<bool>,
    original_cache: Rc<RefCell<std::collections::HashMap<i64, Option<Image>>>>,
    folder_rows: Rc<Vec<lap_core::SidebarFolderRow>>,
    folder_collapsed: Rc<RefCell<std::collections::HashSet<i64>>>,
    folder_selected: Cell<Option<i64>>,
    folder_search_edit: TextEdit,
    grid_size: Cell<f32>,
    grid_spacing: Cell<i64>,
    grid_scaling: Cell<i64>,
    grid_square_corners: Cell<bool>,
    show_status_bar: Cell<bool>,
    view_background: Cell<u8>,
    video_loop: Cell<bool>,
    grid_top_row: Cell<usize>,
    grid_scroll_gen: Cell<u64>,
    grid_scroll_seeked: Cell<bool>,
    grid_trace_last: Cell<f32>,
    trace_scheduled: Cell<bool>,
    trace_last_frame: Cell<Option<std::time::Instant>>,
    bench_render: Cell<bool>,
    view_mode: Cell<u8>,
    info_open: Cell<bool>,
    screen_mode: Cell<u8>,
    calendar_month_index: Cell<usize>,
    calendar_day: RefCell<Option<String>>,
    custom_filter_ids: RefCell<Option<Vec<i64>>>,
    map_zoom_ui: Cell<f32>,
    map_pan_ui: Cell<(f32, f32)>,
    import_source_edit: TextEdit,
    import_dest_edit: TextEdit,
    new_folder_edit: TextEdit,
    multi_selected: RefCell<std::collections::HashSet<i64>>,
    last_clicked: Cell<Option<usize>>,
    context_file: Cell<Option<i64>>,
    search_status: RefCell<String>,
    semantic_job: RefCell<Option<std::sync::Arc<std::sync::Mutex<SemanticSearchJob>>>>,
    semantic_seen_version: Cell<u64>,
    pending_import: RefCell<Vec<PathBuf>>,
    light_theme: Cell<bool>,
    appearance_system: Cell<bool>,
    dialog_force_permanent: Cell<bool>,
    clipboard_file_ids: RefCell<Vec<i64>>,
    viewer_original_preview: Cell<bool>,
    viewer_pan: Cell<(f32, f32)>,
    viewer_pan_drag_start: Cell<(f32, f32)>,
    viewer_motion_active: Cell<bool>,
    viewer_live_mode: Cell<bool>,
    viewer_record_id: Cell<i64>,
    motion_probe: RefCell<std::collections::HashMap<i64, Option<u64>>>,
    hdr_cache: RefCell<std::collections::HashMap<i64, Option<rune::Pixels>>>,
    settings_db_edit: TextEdit,
    settings_cache_edit: TextEdit,
    viewer_zoom: Cell<f32>,
    viewer_rotate: Cell<i32>,
    viewer_culling: Cell<u8>,
    ai_progress: RefCell<Option<std::sync::Arc<std::sync::Mutex<AiDownloadProgress>>>>,
    ai_seen_version: Cell<u64>,
    viewer_rating: Cell<u8>,
    viewer_favorite: Cell<bool>,
    dialog: Cell<u8>,
    dialog_result: RefCell<String>,
    official_import_info: RefCell<Option<OfficialImportInfo>>,
    official_import_selected: RefCell<std::collections::HashSet<String>>,
    official_import_source: RefCell<Option<PathBuf>>,
    dialog_permanent_armed: Cell<bool>,
    db_path: Rc<RefCell<PathBuf>>,
    op_path: Rc<PathBuf>,
    import_dest: Rc<PathBuf>,
    import_move: Cell<bool>,
    /// Import name-collision policy (0 跳过 / 1 覆盖 / 2 保留两者), toolbar sort menu + filter panel
    /// overlays, filter panel criteria and the debounced grid-size slider save.
    import_conflict: Cell<u8>,
    sort_menu_open: Cell<bool>,
    filter_panel_open: Cell<bool>,
    file_kind: Cell<usize>,
    rating_min: Cell<i64>,
    fav_only: Cell<bool>,
    grid_size_save_at: Cell<f64>,
    trash_dir: Rc<PathBuf>,
    meta_rating: Cell<i64>,
    meta_title_edit: TextEdit,
    meta_description_edit: TextEdit,
    meta_creator_edit: TextEdit,
    meta_copyright_edit: TextEdit,
    /// DLG-15 taken-date edit (`YYYY:MM:DD HH:MM:SS`, empty = keep).
    meta_taken_edit: TextEdit,
    /// DLG-18 library manager forms.
    lib_name_edit: TextEdit,
    lib_path_edit: TextEdit,
    lib_edit_id: Cell<i64>,
    /// SHELL-10 name for the next saved smart album.
    smart_album_name_edit: TextEdit,
    /// DLG-03 extended text fields in `FILE_TEXT_FIELDS` order (headline/comments/location).
    meta_fields_edit: Vec<TextEdit>,
    /// AI-07 job center: running background job handle + stats text.
    ai_job: RefCell<Option<jobs::JobHandle>>,
    ai_stats_text: RefCell<String>,
    /// CACHE-02 migration: target path form, cancel flag, worker handle.
    cache_migrate_target_edit: TextEdit,
    cache_migrate_cancel: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cache_migrate_job: RefCell<Option<std::thread::JoinHandle<Result<lap_core::CacheMigrationOutcome, String>>>>,
    /// DLG-15 editable capture fields (DB only).
    meta_camera_edit: TextEdit,
    meta_lens_edit: TextEdit,
    /// RAIL-02 in-app folder-row drag (row id + pointer travel).
    folder_drag_id: Cell<Option<i64>>,
    folder_drag_dy: Cell<f32>,
    /// GRID-12: last filter query error (non-empty shows the grid error/retry panel).
    filter_error: RefCell<String>,
    /// DLG-09 dedup dialog data.
    dedup_groups: RefCell<Vec<lap_core::DuplicateGroup>>,
    similar_groups: RefCell<Vec<lap_core::SimilarGroupRow>>,
    xmp_auto_writeback: Cell<bool>,
    db_storage_dir: RefCell<Option<String>>,
    thumbnail_cache_dir: RefCell<Option<String>>,
    settings_file: Option<Rc<PathBuf>>,
    library_file: Rc<Option<PathBuf>>,
    library_entries: RefCell<Vec<lap_core::LibraryEntry>>,
    library_index: Cell<usize>,
    relink_album: Cell<i64>,
    relink_root: Rc<String>,
    model_dir: Rc<PathBuf>,
    model_status: RefCell<String>,
    thumb_status: RefCell<String>,
    cache_root: Rc<RefCell<Option<PathBuf>>>,
    library_id: Rc<str>,
    thumb_size: Cell<u8>,
    histogram: Rc<[u32; 16]>,
    compare_mode: Cell<bool>,
    af_points: Rc<Vec<(f32, f32)>>,
    af_areas: Rc<Vec<AfBox>>,
    af_source: Rc<str>,
    af_record_cache: RefCell<std::collections::HashMap<i64, Option<Vec<AfBox>>>>,
    hist_cache: RefCell<std::collections::HashMap<i64, [u32; 16]>>,
    settings_tab: Cell<u8>,
    font_scale: Cell<f32>,
    settings_values: RefCell<std::collections::HashMap<String, String>>,
    settings_creator_edit: TextEdit,
    settings_copyright_edit: TextEdit,
    settings_map_token_edit: TextEdit,
    settings_ext_app_edit: TextEdit,
    settings_backup_edit: TextEdit,
    settings_restore_edit: TextEdit,
    /// Lap `statusBarFields`: folder/album name lookups for the custom status bar, the field list,
    /// and the batch-rename dialog state (prefix/suffix/numbering/policy + dry-run preview).
    status_name_cache: RefCell<std::collections::HashMap<(u8, i64), String>>,
    batch_prefix_edit: TextEdit,
    batch_suffix_edit: TextEdit,
    batch_numbering: Cell<bool>,
    batch_policy_index: Cell<u8>,
    batch_preview: RefCell<Vec<(i64, String, String, bool)>>,
    /// DLG-14 refresh job: re-reads on-disk metadata off the UI thread.
    refresh_job: RefCell<Option<std::thread::JoinHandle<Result<lap_core::RefreshInfoOutcome, String>>>>,
    /// CACHE-04 directory-thumbnail generation job (Lap 生成目录缩略图).
    dir_thumb_job: RefCell<Option<std::thread::JoinHandle<Result<lap_core::DirThumbStats, String>>>>,
    /// CACHE-05/06 computed on dialog open: diagnostics text and cache stats text.
    diag_text: RefCell<String>,
    cache_stats_text: RefCell<String>,
    hover_file: Cell<Option<i64>>,
    grid_layout_cache: RefCell<Option<(u64, GridLayout)>>,
    viewer_wheel_accum: Cell<f32>,
    slideshow_playing: Cell<bool>,
    auto_advance: Cell<bool>,
    slideshow_interval_ms: Cell<u64>,
    slideshow_next: Cell<f64>,
    /// Wall clock of the last slideshow auto-advance (slide/fade transition start) and the latest poll clock.
    slide_anim_at: Cell<f64>,
    clock_now: Cell<f64>,
    slideshow_ticks: Cell<u32>,
    video_muted: Cell<bool>,
    video_volume: Cell<f32>,
    fullscreen: Cell<bool>,
    external_open_status: RefCell<String>,
    video_autoplay_id: Cell<i64>,
    rename_policy_index: Cell<u8>,
    rename_target_edit: TextEdit,
    tag_mode: Cell<u8>,
    tag_name: Rc<String>,
    move_folder_id: Cell<i64>,
    move_folder_path: Rc<PathBuf>,
    thumb_paths: Rc<RefCell<Vec<Option<PathBuf>>>>,
    thumb_cache: Rc<RefCell<std::collections::HashMap<PathBuf, Option<Image>>>>,
    thumb_gen_attempted: RefCell<std::collections::HashSet<PathBuf>>,
    image_cache: Rc<ImageCache>,
    sidebar: Rc<RefCell<String>>,
    sidebar_filter_ids: Rc<RefCell<Vec<Option<Vec<i64>>>>>,
    library_path: RefCell<Option<String>>,
    album_name_edit: TextEdit,
    album_path_edit: TextEdit,
    album_rename_edit: TextEdit,
    album_delete_armed: Cell<bool>,
    tag_name_edit: TextEdit,
    tag_rename_edit: TextEdit,
    collection_name_edit: TextEdit,
    collection_rename_edit: TextEdit,
    folder_name_edit: TextEdit,
    folder_parent_edit: TextEdit,
    folder_rename_edit: TextEdit,
    records: Rc<RefCell<Vec<FileRecord>>>,
    all_records: Rc<RefCell<Vec<FileRecord>>>,
    search_edit: TextEdit,
    scroll_y: f32,
    bench_scroll: bool,
    bench_step: Cell<usize>,
    bench_waiting: Cell<bool>,
    bench_last: Cell<Option<std::time::Instant>>,
    bench_ms: Rc<RefCell<Vec<f64>>>,
}

fn status_payload(s: &AppState) -> String {
    let mut payload = String::new();
    payload.push_str(&format!(
        "{{\"status\":\"ok\",\"lines\":{},\"albums\":{},\"files\":{},\"thumbs\":{}}}\n",
        s.lines.lines().count(),
        s.lines
            .lines()
            .filter(|line| line.starts_with("Album "))
            .count(),
        s.records.borrow().len(),
        s.thumb_cache
            .borrow()
            .values()
            .filter(|image| image.is_some())
            .count()
    ));
    payload.push_str(&format!(
        "{{\"job\":\"{}\"}}\n",
        s.job_status.borrow().replace('"', "'")
    ));
    payload
}

fn on_presented(s: &mut AppState, outcome: PresentedOutcome, tx: &mut Tx) {
    if s.finished.get() || s.script_mode {
        return;
    }
    if outcome.is_discarded() {
        tx.after_presented(on_presented);
        tx.wake_after(Duration::ZERO);
        return;
    }
    if s.video
        .as_ref()
        .is_some_and(|video| matches!(video.state(), PlayerState::Loading))
    {
        tx.after_presented(on_presented);
        tx.wake_after(Duration::from_millis(80));
        return;
    }
    s.finished.set(true);
    print!("{}", status_payload(s));
    let _ = std::io::stdout().flush();
    tx.quit();
}

fn trace_presented(s: &mut AppState, _outcome: PresentedOutcome, tx: &mut Tx) {
    s.trace_scheduled.set(false);
    let now = std::time::Instant::now();
    if let Some(last) = s.trace_last_frame.take() {
        eprintln!("frame_ms={:.2}", now.duration_since(last).as_secs_f64() * 1000.0);
    }
    s.trace_last_frame.set(Some(now));
    tx.wake_after(Duration::ZERO);
}

fn on_bench_presented(s: &mut AppState, _outcome: PresentedOutcome, tx: &mut Tx) {
    s.bench_waiting.set(false);
    if s.finished.get() {
        return;
    }
    let now = std::time::Instant::now();
    if let Some(last) = s.bench_last.take() {
        s.bench_ms
            .borrow_mut()
            .push(now.duration_since(last).as_secs_f64() * 1000.0);
    }
    s.bench_last.set(Some(now));
    const POSITIONS: &[f32] = &[
        0.0, 25_000.0, 50_000.0, 90_000.0, 120_000.0, 170_000.0, 200_000.0, 250_000.0, 320_000.0,
        200_000.0, 120_000.0, 50_000.0, 25_000.0, 0.0,
    ];
    let step = s.bench_step.get();
    if step < POSITIONS.len() {
        s.bench_step.set(step + 1);
        let stride = s.grid_size.get() - 26.0 + grid_gap(s);
        let total_rows = s.records.borrow().len().div_ceil(lap_grid_cols(s));
        s.grid_top_row.set(grid_window_start_for(POSITIONS[step], stride, total_rows));
        tx.scroll_to_instant("file-scroll", 0.0, POSITIONS[step]);
        s.bench_render.set(true);
        s.bench_waiting.set(true);
        tx.after_presented(on_bench_presented);
        tx.wake_after(Duration::ZERO);
        return;
    }
    s.finished.set(true);
    let mut times = s.bench_ms.borrow().clone();
    times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let max_ms = times.last().copied().unwrap_or(0.0);
    let p50_ms = if times.is_empty() {
        0.0
    } else {
        times[times.len() / 2]
    };
    let thumbs = s
        .thumb_cache
        .borrow()
        .values()
        .filter(|image| image.is_some())
        .count();
    println!(
        "{{\"bench_frames\":{},\"max_ms\":{:.2},\"p50_ms\":{:.2},\"files\":{},\"thumbs\":{}}}",
        times.len(),
        max_ms,
        p50_ms,
        s.records.borrow().len(),
        thumbs
    );
    let _ = std::io::stdout().flush();
    tx.quit();
}

fn album_id_from_sidebar_line(line: &str) -> Option<i64> {
    let rest = line.strip_prefix("Album [")?;
    rest.split(']').next()?.trim().parse().ok()
}

fn apply_filters(s: &AppState) {
    let all = s.all_records.borrow();
    let nav = s.selected_nav.get();
    let album = s
        .sidebar
        .borrow()
        .lines()
        .nth(nav)
        .and_then(album_id_from_sidebar_line);
    // SEARCH-06: limited Lap `SmartQueryParams` rule DSL — `rule: rating>=3 type=raw tag=旅行 folder=Alpha name~LTM flag` (AND only).
    let (mut query, rule) = parse_rule_query(&s.search_edit.text);
    let selected_ids_ref = s.sidebar_filter_ids.borrow();
    let selected_ids = selected_ids_ref.get(nav).and_then(|ids| ids.as_ref());
    let mut filter = lap_core::FileFilter::default();
    if let Some(conds) = &rule {
        match apply_rule_query(s, &mut filter, conds) {
            Ok(name_filter) => {
                if let Some(name) = name_filter {
                    query = name.to_lowercase();
                }
                let note = format!("规则: {} 个条件 (AND)", conds.len());
                *s.external_open_status.borrow_mut() = note.clone();
                *s.search_status.borrow_mut() = note;
            }
            Err(error) => {
                let note = format!("规则错误: {error}");
                filter.file_ids = Some(Vec::new());
                *s.external_open_status.borrow_mut() = note.clone();
                *s.search_status.borrow_mut() = note;
            }
        }
    }
    match s.flag_index.get() % 3 {
        1 => filter.min_rating = Some(1),
        2 => filter.favorites_only = true,
        _ => {}
    }
    if s.rating_min.get() > 0 {
        filter.min_rating = Some(s.rating_min.get());
    }
    if s.fav_only.get() {
        filter.favorites_only = true;
    }
    if s.file_kind.get() > 0 {
        filter.file_kind = Some(s.file_kind.get() as i64);
    }
    if let Some(folder_id) = s.folder_selected.get() {
        if settings_extra_value(s, "show_subfolder_files") == "true" {
            let ids = lap_core::folder_subtree_ids(s.db_path.borrow().as_path(), 1, folder_id).unwrap_or_else(|_| vec![folder_id]);
            filter.folder_ids = Some(ids);
        } else {
            filter.folder_id = Some(folder_id);
        }
    }
    match s.date_index.get() % 3 {
        1 => filter.date_from = Some(1_704_067_200), // 2024-01-01 UTC
        2 => filter.date_to = Some(1_704_067_199),
        _ => {}
    }
    let tag = s.tag_filter_edit.text.trim().to_string();
    if !tag.is_empty() { filter.tag = Some(tag); }
    if let Ok(id) = s.collection_filter_edit.text.trim().parse::<i64>() { filter.collection_id = Some(id); }
    if let Some(ids) = selected_ids {
        filter.file_ids = Some(ids.clone());
    } else if let Some(id) = album {
        filter.album_id = Some(id);
    }
    if let Some(ids) = s.custom_filter_ids.borrow().as_ref() {
        filter.file_ids = Some(ids.clone());
    }
    if let Some(day) = s.calendar_day.borrow().as_ref() {
        filter.taken_date = Some(day.clone());
    }
    let sort = sort_sql_for(s.sort_index.get() as usize);
    let q = FilesQuery {
        offset: 0,
        limit: 10_000,
        name_contains: if query.is_empty() { None } else { Some(query) },
        filter,
        sort: Some(sort.to_string()),
    };
    let db = s.db_path.borrow().clone();
    let queried = match SqliteFileQuery::new(&db).query_files(&q) {
        Ok(records) => {
            s.filter_error.borrow_mut().clear();
            records
        }
        Err(error) => {
            // GRID-12: keep the last good list on screen and surface the failure with a retry.
            *s.filter_error.borrow_mut() = error;
            all.clone()
        }
    };
    let visible: Vec<FileRecord> = queried
        .iter()
        .filter(|record| match selected_ids {
            Some(ids) => ids.contains(&record.id),
            None => album.is_none_or(|id| record.album_id == Some(id)),
        })
        .cloned()
        .collect();
    // Lap `groupRawJpegPairs` + `rawPairDisplaySource`: collapse a same-folder same-stem
    // RAW + JPEG pair into one tile, keeping JPEG (0) or RAW (1); other files untouched.
    let visible: Vec<FileRecord> = if settings_extra_value(s, "group_raw_pairs") == "true" {
        let prefer_raw = settings_extra_value(s, "raw_pair_display_source") == "1";
        let mut pairs: std::collections::HashMap<(i64, String), (Option<usize>, Option<usize>)> = std::collections::HashMap::new();
        for (i, rec) in visible.iter().enumerate() {
            if let Some((is_raw, stem)) = raw_pair_kind(&rec.name) {
                let entry = pairs.entry((rec.folder_id, stem)).or_insert((None, None));
                if is_raw { entry.0 = Some(i); } else { entry.1 = Some(i); }
            }
        }
        let mut dropped = vec![false; visible.len()];
        for (raw, jpeg) in pairs.values() {
            if let (Some(raw_index), Some(jpeg_index)) = (raw, jpeg) {
                if prefer_raw { dropped[*jpeg_index] = true; } else { dropped[*raw_index] = true; }
            }
        }
        visible.iter().enumerate().filter(|(i, _)| !dropped[*i]).map(|(_, rec)| rec.clone()).collect()
    } else {
        visible
    };
    *s.records.borrow_mut() = visible;
    s.selected_file.set(0);
    s.grid_top_row.set(0);
    s.grid_scroll_gen.set(s.grid_scroll_gen.get().wrapping_add(1));
}

/// Classify a file name for Lap `groupRawJpegPairs`: `(true, stem)` for RAW, `(false, stem)` for
/// JPEG, `None` otherwise. Stem is lower-cased so `LTM001.ARW` pairs with `ltm001.jpg`.
fn raw_pair_kind(name: &str) -> Option<(bool, String)> {
    let (stem, ext) = name.rsplit_once('.')?;
    let ext = ext.to_ascii_lowercase();
    let is_raw = matches!(ext.as_str(), "arw" | "cr2" | "cr3" | "nef" | "nrw" | "raf" | "dng" | "orf" | "rw2" | "pef" | "srw" | "x3f" | "3fr" | "iiq" | "erf" | "mrw" | "kdc" | "dcr" | "mef" | "mos" | "rwl");
    let is_jpeg = matches!(ext.as_str(), "jpg" | "jpeg");
    (is_raw || is_jpeg).then(|| (is_raw, stem.to_ascii_lowercase()))
}

fn selected_dialog_record(s: &AppState) -> Option<(i64, String)> {
    let records = s.records.borrow();
    if records.is_empty() {
        return None;
    }
    let index = s.selected_file.get() % records.len();
    let record = &records[index];
    Some((record.id, record.name.clone()))
}

fn switch_library(state: &mut AppState, idx: usize) {
    let entries = state.library_entries.borrow().clone();
    let Some(e) = entries.get(idx) else {
        *state.dialog_result.borrow_mut() = "library switch: no libraries".to_string();
        return;
    };
    let root = PathBuf::from(&e.path);
    let db = if root.is_file() { root } else { root.join("library.db") };
    if !db.is_file() {
        *state.dialog_result.borrow_mut() = format!("library switch error: no library.db at {}", db.display());
        return;
    }
    let query = FilesQuery { offset: 0, limit: 10_000, name_contains: None, ..Default::default() };
    match SqliteFileQuery::new(&db).query_files(&query) {
        Ok(records) => {
            let snapshot = lap_core::sqlite_sidebar_snapshot(&db);
            let count = records.len();
            *state.db_path.borrow_mut() = db.clone();
            *state.sidebar.borrow_mut() = snapshot.0;
            *state.sidebar_filter_ids.borrow_mut() = snapshot.1;
            *state.all_records.borrow_mut() = records.clone();
            *state.records.borrow_mut() = records;
            state.selected_nav.set(0);
            state.selected_file.set(0);
            state.multi_selected.borrow_mut().clear();
            *state.library_path.borrow_mut() = Some(db.to_string_lossy().into_owned());
            *state.search_status.borrow_mut() = format!("已切换到 {} ({count} 个文件)", e.name);
            let _ = save_ui_state(state);
        }
        Err(error) => *state.dialog_result.borrow_mut() = format!("library switch error: {error}"),
    }
}

fn run_import_dialog(state: &mut AppState) {
    let src_text = state.import_source_edit.text.trim().to_string();
    let dest_text = state.import_dest_edit.text.trim().to_string();
    let mut sources: Vec<PathBuf> = Vec::new();
    if !src_text.is_empty() {
        sources.push(PathBuf::from(src_text));
    }
    sources.extend(state.pending_import.borrow_mut().drain(..));
    if sources.is_empty() {
        *state.dialog_result.borrow_mut() = "import error: no source".to_string();
        state.dialog.set(0);
        return;
    }
    state.op_path = Rc::new(sources[0].clone());
    if !dest_text.is_empty() {
        state.import_dest = Rc::new(PathBuf::from(dest_text));
    }
    let dest = state.import_dest.as_ref();
    let mode = if state.import_move.get() {
        lap_core::ImportMode::Move
    } else {
        lap_core::ImportMode::Copy
    };
    let conflict = match state.import_conflict.get() % 3 {
        0 => lap_core::ImportConflictPolicy::Skip,
        1 => lap_core::ImportConflictPolicy::Overwrite,
        _ => lap_core::ImportConflictPolicy::KeepBoth,
    };
    let result = lap_core::import_and_organize_with(&sources, dest, mode, conflict);
    *state.dialog_result.borrow_mut() = match result {
        Ok(outcomes) => {
            let imported = outcomes.iter().filter(|o| !o.skipped_duplicate).count();
            let skipped = outcomes.iter().filter(|o| o.skipped_duplicate).count();
            format!("import ok imported={imported} skipped={skipped}")
        }
        Err(error) => format!("import error: {error}"),
    };
    state.dialog.set(0);
}

fn open_metadata_dialog(state: &mut AppState) {
    if let Some((file_id, name)) = selected_dialog_record(state) {
        let db = state.db_path.borrow().clone();
        state.meta_title_edit.text = name;
        state.meta_description_edit.text.clear();
        let (db_title, db_description, db_rating) = lap_core::file_metadata_fields(&db, file_id).unwrap_or_default();
        if !db_title.is_empty() {
            state.meta_title_edit.text = db_title;
        }
        state.meta_description_edit.text = db_description;
        state.meta_creator_edit.text = settings_extra_value(state, "default_creator");
        state.meta_copyright_edit.text = settings_extra_value(state, "default_copyright");
        if let Some(r) = state.records.borrow().get(state.selected_file.get()).cloned() {
            state.meta_camera_edit.text = r.e_model.clone().unwrap_or_default();
            state.meta_lens_edit.text = r.e_lens_model.clone().unwrap_or_default();
            if let Ok(values) = lap_core::file_text_fields(state.db_path.borrow().as_path(), r.id) {
                for (edit, (_, value)) in state.meta_fields_edit.iter_mut().zip(values.iter()) {
                    edit.text = value.clone();
                }
            }
        }
        state.meta_taken_edit.text = state.records.borrow().get(state.selected_file.get()).and_then(|r| r.taken_date).and_then(format_taken_date).unwrap_or_default();
        let rating = if db_rating > 0 { db_rating } else { state.records.borrow().get(state.selected_file.get()).and_then(|r| r.rating).unwrap_or(0) };
        state.meta_rating.set(rating);
        if let Ok(Some(path)) = lap_core::original_file_path(&db, file_id) {
            // SET-57 `importXmpSidecars`: sidecar creator/rights prefill only when enabled.
            if settings_extra_value(state, "import_xmp_sidecars") == "true"
                && let Ok(Some(fields)) = lap_core::XmpSidecar::read_fields(&path)
            {
                if let Some(creator) = fields.creator.filter(|v| !v.trim().is_empty()) {
                    state.meta_creator_edit.text = creator;
                }
                if let Some(rights) = fields.rights.filter(|v| !v.trim().is_empty()) {
                    state.meta_copyright_edit.text = rights;
                }
            }
            state.op_path = Rc::new(path);
        }
    }
    *state.dialog_result.borrow_mut() = String::new();
    state.dialog.set(2);
}

/// `YYYY:MM:DD HH:MM:SS` (EXIF layout) for a unix timestamp, or `None` when absent.
fn format_taken_date(secs: i64) -> Option<String> {
    let (y, m, d) = civil_from_days(secs.div_euclid(86_400));
    let rem = secs.rem_euclid(86_400);
    Some(format!("{y:04}:{m:02}:{d:02} {:02}:{:02}:{:02}", rem / 3600, (rem % 3600) / 60, rem % 60))
}

/// Reload the configured library list from `--library-file` (DLG-18 manager + switch dialog).
fn reload_library_entries(st: &mut AppState) -> Result<(), String> {
    let Some(path) = st.library_file.as_ref().as_ref() else {
        return Err("未配置图库文件（启动时传 --library-file）".to_string());
    };
    let entries = lap_core::LibraryStore::list(path)?;
    *st.library_entries.borrow_mut() = entries;
    Ok(())
}

fn run_metadata_dialog(state: &mut AppState) {
    let Some((file_id, _)) = selected_dialog_record(state) else {
        *state.dialog_result.borrow_mut() = "metadata error: no record".to_string();
        state.dialog.set(0);
        return;
    };
    let patch = lap_core::MetadataPatch {
        rating: Some(state.meta_rating.get()),
        title: Some(state.meta_title_edit.text.clone()),
        description: Some(state.meta_description_edit.text.clone()),
    };
    if let Err(error) = lap_core::fs_mutation_guard(state.op_path.as_ref()) {
        *state.dialog_result.borrow_mut() = format!("metadata error: {error}");
        state.dialog.set(0);
        return;
    }
    match lap_core::update_metadata_batch(
        state.db_path.borrow().as_path(),
        &[(file_id, state.op_path.as_ref().clone())],
        &patch,
    ) {
        Ok(updated) => {
            let mut xmp_note = String::new();
            let taken_text = state.meta_taken_edit.text.trim().to_string();
            if !taken_text.is_empty() {
                xmp_note = match lap_core::parse_exif_datetime(&taken_text) {
                    Some(secs) => match lap_core::set_file_taken_date(state.db_path.borrow().as_path(), file_id, Some(secs)) {
                        Ok(true) => " · 拍摄时间已更新".to_string(),
                        Ok(false) => " · 拍摄时间未更新（记录不存在）".to_string(),
                        Err(error) => format!(" · 拍摄时间错误: {error}"),
                    },
                    None => " · 拍摄时间格式无效（需 YYYY:MM:DD HH:MM:SS）".to_string(),
                };
            }
            if let Some(r) = state.records.borrow().get(state.selected_file.get())
                && (r.e_model.as_deref().unwrap_or("") != state.meta_camera_edit.text || r.e_lens_model.as_deref().unwrap_or("") != state.meta_lens_edit.text)
            {
                let model = state.meta_camera_edit.text.clone();
                let lens = state.meta_lens_edit.text.clone();
                xmp_note.push_str(&match lap_core::set_file_camera(state.db_path.borrow().as_path(), file_id, &model, &lens) {
                    Ok(true) => " · 相机/镜头已更新".to_string(),
                    Ok(false) => " · 相机/镜头未更新（记录不存在）".to_string(),
                    Err(error) => format!(" · 相机/镜头错误: {error}"),
                });
            }
            {
                let fields: Vec<(String, String)> = lap_core::FILE_TEXT_FIELDS
                    .iter()
                    .zip(state.meta_fields_edit.iter().map(|e| e.text.clone()))
                    .map(|(c, v)| (c.to_string(), v))
                    .collect();
                match lap_core::set_file_text_fields(state.db_path.borrow().as_path(), file_id, &fields) {
                    Ok(n) if n > 0 => xmp_note.push_str(&format!(" · 扩展字段已更新 {n} 项")),
                    Ok(_) => xmp_note.push_str(" · 扩展字段列缺失（旧库，已跳过）"),
                    Err(error) => xmp_note.push_str(&format!(" · 扩展字段错误: {error}")),
                }
            }
            if state.xmp_auto_writeback.get() {
                let image = state.op_path.as_ref().clone();
                let mut fields = lap_core::XmpSidecar::read_fields(&image).ok().flatten().unwrap_or_default();
                fields.rating = Some(state.meta_rating.get().clamp(0, 5) as u8);
                fields.description = Some(state.meta_description_edit.text.clone());
                fields.creator = Some(state.meta_creator_edit.text.clone()).filter(|v| !v.trim().is_empty());
                fields.rights = Some(state.meta_copyright_edit.text.clone()).filter(|v| !v.trim().is_empty());
                xmp_note.push_str(&match lap_core::XmpSidecar::write_fields(&image, &fields) {
                    Ok(path) => format!(" xmp={path}"),
                    Err(error) => format!(" xmp_error={error}"),
                });
            }
            *state.dialog_result.borrow_mut() = format!("metadata ok file={file_id} updated={updated}{xmp_note}");
            apply_filters(state);
        }
        Err(error) => {
            *state.dialog_result.borrow_mut() = format!("metadata error: {error}");
        }
    }
    state.dialog.set(0);
}

fn run_delete_dialog(state: &mut AppState, permanent: bool) {
    let Some((file_id, name)) = selected_dialog_record(state) else {
        *state.dialog_result.borrow_mut() = "delete error: no record".to_string();
        state.dialog.set(0);
        return;
    };
    let decision = if permanent {
        if !state.dialog_permanent_armed.get() {
            *state.dialog_result.borrow_mut() =
                "delete blocked: permanent requires explicit confirmation".to_string();
            return;
        }
        lap_core::DeleteDecision::Permanent { confirmed: true }
    } else {
        lap_core::DeleteDecision::Trash
    };
    let trash_dir = state.trash_dir.as_ref().clone();
    let path = state.op_path.as_ref().clone();
    let result = lap_core::delete_group(
        state.db_path.borrow().as_path(),
        &[(file_id, path.clone())],
        &[],
        decision,
        |src| {
            std::fs::create_dir_all(&trash_dir)
                .map_err(|e| format!("create trash {}: {e}", trash_dir.display()))?;
            let base = src
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or("deleted");
            let mut dest = trash_dir.join(base);
            let mut suffix = 1u32;
            while dest.exists() {
                dest = trash_dir.join(format!("{suffix}-{base}"));
                suffix += 1;
            }
            std::fs::rename(src, &dest)
                .map_err(|e| format!("trash {} -> {}: {e}", src.display(), dest.display()))?;
            if let Some(sidecar) = lap_core::XmpSidecar::read_path(src) {
                let _ = std::fs::rename(&sidecar, lap_core::XmpSidecar::path_for(&dest));
            }
            Ok(())
        },
    );
    *state.dialog_result.borrow_mut() = match result {
        Ok(outcome) => format!("delete ok file={file_id} name={name} deleted={}", outcome.deleted.len()),
        Err(error) => format!("delete error: {error}"),
    };
    state.dialog_permanent_armed.set(false);
    state.dialog_force_permanent.set(false);
    state.dialog.set(0);
}

/// Lap `toolbar.filter.sort_type_options` dimensions; `sort_index` = 100 + dim*2 + dir (dir 1 = descending).
const SORT_DIM_LABELS: [&str; 10] = ["拍摄日期", "创建日期", "修改日期", "名称", "大小", "尺寸", "时长", "随机", "添加顺序", "评分"];
const SORT_MENU_PRIMARY: [usize; 3] = [0, 3, 4];
const SORT_MENU_MORE: [usize; 7] = [1, 2, 5, 6, 7, 8, 9];

fn sort_dim_of(index: usize) -> usize {
    if index >= 100 { (index - 100) / 2 } else { 3 }
}

fn sort_dir_of(index: usize) -> usize {
    if index >= 100 { (index - 100) % 2 } else { 0 }
}

fn sort_sql_for(index: usize) -> &'static str {
    match (sort_dim_of(index), sort_dir_of(index)) {
        (0, 1) => "date_desc",
        (0, _) => "date_asc",
        (1, 1) => "created_desc",
        (1, _) => "created_asc",
        (2, 1) => "modified_desc",
        (2, _) => "modified_asc",
        (3, 1) => "name_desc",
        (3, _) => "name",
        (4, 1) => "size_desc",
        (4, _) => "size_asc",
        (5, 1) => "dimension_desc",
        (5, _) => "dimension_asc",
        (6, 1) => "duration_desc",
        (6, _) => "duration_asc",
        (7, _) => "random",
        (8, 1) => "id_desc",
        (8, _) => "id",
        _ => "rating",
    }
}

fn lap_sort_menu(s: &AppState) -> El {
    let index = s.sort_index.get() as usize;
    let (dim, dir) = (sort_dim_of(index), sort_dir_of(index));
    let mut menu = col().key("sort-menu").role("menu").absolute(560.0, 58.0).w(200.0).px(8.0).py(8.0).gap(2.0).radius(12.0)
        .fill(ui_side()).border(1.0, ui_accent()).shadow(10.0, 24.0, ui_shadow())
        .child(ui_label("排序字段", 10.5, 700.0, ui_muted()));
    let section = |dims: &[usize], menu: El| {
        let mut menu = menu;
        for &d in dims {
            let label: &'static str = SORT_DIM_LABELS[d];
            let active = d == dim;
            menu = menu.child(
                row().key(format!("sort-dim-{d}")).role("button").w_full().h(26.0).px(8.0).center_y().radius(6.0)
                    .fill(if active { ui_control() } else { ui_side() }).hover(ui_control())
                    .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                        st.sort_index.set((100 + d * 2 + sort_dir_of(st.sort_index.get() as usize)) as u8);
                        st.sort_menu_open.set(false);
                        apply_filters(st);
                        let _ = save_ui_state(st);
                    })
                    .child(ui_label(if active { "✓ " } else { "   " }, 11.0, 500.0, ui_accent()))
                    .child(ui_label(label, 11.5, 500.0, ui_text())),
            );
        }
        menu
    };
    menu = section(&SORT_MENU_PRIMARY, menu);
    menu = menu.child(ui_label("更多", 10.5, 700.0, ui_muted()));
    menu = section(&SORT_MENU_MORE, menu);
    menu.child(ui_label("方向", 10.5, 700.0, ui_muted()))
        .child(row().gap(6.0)
            .child(lap_pill("sort-dir-asc", "↑ 升序".to_string(), dir == 0, |st: &mut AppState, _tx| {
                st.sort_index.set((100 + sort_dim_of(st.sort_index.get() as usize) * 2) as u8);
                apply_filters(st);
                let _ = save_ui_state(st);
            }))
            .child(lap_pill("sort-dir-desc", "↓ 降序".to_string(), dir == 1, |st: &mut AppState, _tx| {
                st.sort_index.set((100 + sort_dim_of(st.sort_index.get() as usize) * 2 + 1) as u8);
                apply_filters(st);
                let _ = save_ui_state(st);
            })))
}

fn lap_filter_panel(s: &AppState) -> El {
    let kind = s.file_kind.get();
    let rating = s.rating_min.get();
    let fav = s.fav_only.get();
    col().key("filter-panel").role("panel").absolute(700.0, 58.0).w(250.0).px(10.0).py(8.0).gap(8.0).radius(12.0)
        .fill(ui_side()).border(1.0, ui_accent()).shadow(10.0, 24.0, ui_shadow())
        .child(ui_label("文件类型", 10.5, 700.0, ui_muted()))
        .child(row().gap(6.0)
            .child(lap_pill("filter-kind-0", "全部".to_string(), kind == 0, |st: &mut AppState, _| { st.file_kind.set(0); apply_filters(st); }))
            .child(lap_pill("filter-kind-1", "图像".to_string(), kind == 1, |st: &mut AppState, _| { st.file_kind.set(1); apply_filters(st); }))
            .child(lap_pill("filter-kind-2", "仅 RAW".to_string(), kind == 2, |st: &mut AppState, _| { st.file_kind.set(2); apply_filters(st); }))
            .child(lap_pill("filter-kind-3", "视频".to_string(), kind == 3, |st: &mut AppState, _| { st.file_kind.set(3); apply_filters(st); })))
        .child(ui_label("最低评分", 10.5, 700.0, ui_muted()))
        .child(row().gap(6.0)
            .child(lap_pill("filter-rating-0", "不限".to_string(), rating == 0, |st: &mut AppState, _| { st.rating_min.set(0); apply_filters(st); }))
            .child(lap_pill("filter-rating-1", "★1+".to_string(), rating == 1, |st: &mut AppState, _| { st.rating_min.set(1); apply_filters(st); }))
            .child(lap_pill("filter-rating-3", "★3+".to_string(), rating == 3, |st: &mut AppState, _| { st.rating_min.set(3); apply_filters(st); }))
            .child(lap_pill("filter-rating-5", "★5".to_string(), rating == 5, |st: &mut AppState, _| { st.rating_min.set(5); apply_filters(st); })))
        .child(row().gap(6.0)
            .child(lap_pill("filter-fav", "♥ 仅收藏".to_string(), fav, |st: &mut AppState, _| { st.fav_only.set(!st.fav_only.get()); apply_filters(st); }))
            .child(lap_pill("filter-clear", "清除筛选".to_string(), false, |st: &mut AppState, _| {
                st.file_kind.set(0);
                st.rating_min.set(0);
                st.fav_only.set(false);
                st.flag_index.set(0);
                st.date_index.set(0);
                st.tag_filter_edit.text.clear();
                st.collection_filter_edit.text.clear();
                st.folder_selected.set(None);
                st.calendar_day.replace(None);
                apply_filters(st);
            })))
}

fn context_ids(st: &AppState, cid: i64) -> Vec<i64> {
    if st.multi_selected.borrow().contains(&cid) { lap_bulk_ids(st) } else { vec![cid] }
}

/// ⌘C / ⌥⌘C semantics for an explicit id list (context menu and keyboard share it).
fn copy_ids_to_clipboard(s: &mut AppState, tx: &mut Tx, ids: &[i64], copy_path: bool) {
    if ids.is_empty() {
        *s.external_open_status.borrow_mut() = if copy_path { "CopyPath: 未选择文件".to_string() } else { "Copy: 未选择文件".to_string() };
        return;
    }
    if copy_path {
        let db = s.db_path.borrow().clone();
        let text = ids.iter().filter_map(|id| lap_core::original_file_path(&db, *id).ok().flatten())
            .map(|p| p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n");
        tx.copy(text);
        *s.external_open_status.borrow_mut() = format!("CopyPath: 已复制 {} 个路径", ids.len());
    } else {
        *s.clipboard_file_ids.borrow_mut() = ids.to_vec();
        *s.external_open_status.borrow_mut() = format!("Copy: 已复制 {} 个文件", ids.len());
    }
}

/// Lap `statusBarFields` keys (label shown in the picker). Order = status bar order.
const STATUS_FIELD_KEYS: [(&str, &str); 10] = [
    ("name", "名称与大小"),
    ("folder", "文件夹"),
    ("dimension", "尺寸"),
    ("album_name", "相册"),
    ("colorInfo", "色彩"),
    ("takenDate", "拍摄日期"),
    ("camera", "相机"),
    ("lens", "镜头"),
    ("exposure", "拍摄参数"),
    ("location", "地点"),
];

fn human_bytes(bytes: i64) -> String {
    let b = bytes as f64;
    if b >= 1_073_741_824.0 {
        format!("{:.1} GB", b / 1_073_741_824.0)
    } else if b >= 1_048_576.0 {
        format!("{:.1} MB", b / 1_048_576.0)
    } else {
        format!("{:.0} KB", b / 1024.0)
    }
}

/// Days since 1970-01-01 -> (year, month, day) (Howard Hinnant's civil calendar algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Folder (`album == false`) or album name for the status bar, memoised per session.
fn status_name_lookup(s: &AppState, album: bool, id: i64) -> String {
    if let Some(v) = s.status_name_cache.borrow().get(&(album as u8, id)) {
        return v.clone();
    }
    let db = s.db_path.borrow().clone();
    let name = if album {
        lap_core::album_title(&db, id).unwrap_or_default()
    } else {
        lap_core::folder_path(&db, id)
            .ok()
            .and_then(|p| std::path::PathBuf::from(p).file_name().map(|n| n.to_string_lossy().into_owned()))
            .unwrap_or_default()
    };
    s.status_name_cache.borrow_mut().insert((album as u8, id), name.clone());
    name
}

fn status_field_enabled(s: &AppState, key: &str) -> bool {
    settings_extra_value(s, "status_bar_custom").split(',').any(|k| k.trim() == key)
}

/// Set `key` on/off in `status_bar_custom`, keeping the canonical field order.
fn set_status_field(st: &mut AppState, key: &str, on: bool) {
    let current = settings_extra_value(st, "status_bar_custom");
    let mut keys: Vec<&str> = current.split(',').map(|k| k.trim()).filter(|k| !k.is_empty()).collect();
    if on {
        if !keys.contains(&key) { keys.push(key); }
    } else {
        keys.retain(|k| *k != key);
    }
    let ordered: Vec<&str> = STATUS_FIELD_KEYS.iter().map(|(k, _)| *k).filter(|k| keys.contains(k)).collect();
    st.settings_values.borrow_mut().insert("status_bar_custom".to_string(), ordered.join(","));
}

/// Right-hand status bar text for the custom field list (Lap `statusBarFields`).
fn status_field_text(s: &AppState, r: &FileRecord) -> String {
    let mut parts: Vec<String> = Vec::new();
    for (key, _) in STATUS_FIELD_KEYS {
        if !status_field_enabled(s, key) {
            continue;
        }
        let value = match key {
            "name" => Some(match r.size {
                Some(b) => format!("{} ({})", r.name, human_bytes(b)),
                None => r.name.clone(),
            }),
            "dimension" => Some(format!("{}×{}", r.width.unwrap_or(0), r.height.unwrap_or(0))),
            "folder" => Some(status_name_lookup(s, false, r.folder_id)),
            "album_name" => r.album_id.map(|id| status_name_lookup(s, true, id)),
            "colorInfo" => {
                let mut v: Vec<String> = [&r.icc_profile, &r.color_space]
                    .iter()
                    .filter_map(|c| c.as_deref())
                    .filter(|c| !c.is_empty())
                    .map(|c| c.to_string())
                    .collect();
                if let Some(d) = &r.bit_depth
                    && !d.is_empty()
                {
                    v.push(format!("{d} bit"));
                }
                Some(v.join(" "))
            }
            "takenDate" => r.taken_date.map(|t| {
                let (y, m, d) = civil_from_days((t.clamp(0, 253_402_300_799)) / 86_400);
                format!("{y:04}-{m:02}-{d:02}")
            }),
            "camera" => Some([r.e_make.as_deref(), r.e_model.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ")),
            "lens" => r.e_lens_model.clone().filter(|v| v != "----"),
            "exposure" => Some(
                [
                    r.e_iso_speed.as_deref().map(|v| format!("ISO {}", format_capture_value(v))),
                    r.e_exposure_time.as_deref().map(format_capture_value),
                    r.e_f_number.as_deref().map(|v| {
                        let f = format_capture_value(v);
                        if f.to_ascii_lowercase().starts_with("f/") { f } else { format!("f/{f}") }
                    }),
                    r.e_focal_length.as_deref().map(format_capture_value),
                ]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" · "),
            ),
            "location" => r.geo_name.clone(),
            _ => None,
        };
        if let Some(v) = value
            && !v.trim().is_empty()
        {
            parts.push(v);
        }
    }
    parts.join(" · ")
}

/// Records the batch rename acts on: the multi-selection, else the current record.
fn batch_rename_targets(state: &AppState) -> Vec<FileRecord> {
    let multi = state.multi_selected.borrow();
    let recs = state.records.borrow();
    let mut out: Vec<FileRecord> = recs.iter().filter(|r| multi.contains(&r.id)).cloned().collect();
    if out.is_empty()
        && let Some(rec) = recs.get(state.selected_file.get())
    {
        out.push(rec.clone());
    }
    out.sort_by_key(|r| r.id);
    out
}

fn batch_new_name(state: &AppState, rec: &FileRecord, index: usize, total: usize) -> String {
    let prefix = state.batch_prefix_edit.text.trim();
    let suffix = state.batch_suffix_edit.text.trim();
    let (stem, ext) = match rec.name.rsplit_once('.') {
        Some((stem, ext)) => (stem.to_string(), ext.to_string()),
        None => (rec.name.clone(), String::new()),
    };
    let core = if state.batch_numbering.get() {
        let width = total.to_string().len();
        format!("{:0width$}", index + 1, width = width)
    } else {
        stem
    };
    let name = format!("{prefix}{core}{suffix}");
    if ext.is_empty() { name } else { format!("{name}.{ext}") }
}

/// Dry run: fill the preview list (id, from, to, target exists) and summarise it.
fn run_batch_preview(state: &mut AppState) {
    let targets = batch_rename_targets(state);
    let db = state.db_path.borrow().clone();
    let total = targets.len();
    let mut preview = Vec::with_capacity(total);
    for (index, rec) in targets.iter().enumerate() {
        let new_name = batch_new_name(state, rec, index, total);
        let exists = lap_core::original_file_path(&db, rec.id)
            .ok()
            .flatten()
            .and_then(|p| p.parent().map(|dir| dir.join(&new_name).exists()))
            .unwrap_or(false);
        preview.push((rec.id, rec.name.clone(), new_name, exists));
    }
    let conflicts = preview.iter().filter(|(_, from, to, exists)| *exists && from != to).count();
    let unchanged = preview.iter().filter(|(_, from, to, _)| from == to).count();
    *state.dialog_result.borrow_mut() = format!("预览: {total} 个文件 · {unchanged} 个不变 · {conflicts} 个目标已存在");
    *state.batch_preview.borrow_mut() = preview;
}

fn run_batch_rename(state: &mut AppState) {
    if state.batch_preview.borrow().is_empty() {
        run_batch_preview(state);
    }
    let db = state.db_path.borrow().clone();
    let items: Vec<(i64, PathBuf, String)> = state
        .batch_preview
        .borrow()
        .iter()
        .filter(|(_, from, to, _)| from != to)
        .filter_map(|(id, _, to, _)| lap_core::original_file_path(&db, *id).ok().flatten().map(|p| (*id, p, to.clone())))
        .collect();
    let policy = match state.batch_policy_index.get() % 3 {
        1 => lap_core::RenameConflictPolicy::Reject,
        2 => lap_core::RenameConflictPolicy::Suffix,
        _ => lap_core::RenameConflictPolicy::Skip,
    };
    *state.dialog_result.borrow_mut() = match lap_core::apply_batch_rename(state.db_path.borrow().as_path(), &items, policy) {
        Ok(outcomes) => {
            let skipped = outcomes.iter().filter(|o| o.skipped).count();
            format!("批量重命名: {} 个已改名 · {skipped} 个跳过（策略 {}）", outcomes.len() - skipped, ["跳过", "拒绝", "后缀"][state.batch_policy_index.get() as usize % 3])
        }
        Err(error) => format!("批量重命名错误: {error}"),
    };
    state.status_name_cache.borrow_mut().clear();
    apply_filters(state);
    state.batch_preview.borrow_mut().clear();
}

fn open_batch_rename_dialog(state: &mut AppState) {
    state.batch_preview.borrow_mut().clear();
    state.batch_prefix_edit.text.clear();
    state.batch_suffix_edit.text.clear();
    state.batch_numbering.set(false);
    state.dialog_permanent_armed.set(false);
    *state.dialog_result.borrow_mut() = String::new();
    state.dialog.set(19);
}

fn run_rename_dialog(state: &mut AppState) {
    let Some((file_id, _)) = selected_dialog_record(state) else {
        *state.dialog_result.borrow_mut() = "rename error: no record".to_string();
        state.dialog.set(0);
        return;
    };
    let policy = match state.rename_policy_index.get() % 3 {
        1 => lap_core::RenameConflictPolicy::Reject,
        2 => lap_core::RenameConflictPolicy::Suffix,
        _ => lap_core::RenameConflictPolicy::Skip,
    };
    let target = state.rename_target_edit.text.clone();
    let items = [(file_id, state.op_path.as_ref().clone(), target.clone())];
    *state.dialog_result.borrow_mut() = match lap_core::apply_batch_rename(
        state.db_path.borrow().as_path(),
        &items,
        policy,
    ) {
        Ok(outcomes) => {
            let first = outcomes.first();
            format!(
                "rename ok file={file_id} target={target} policy={} skipped={} to={:?}",
                state.rename_policy_index.get() % 3,
                first.is_some_and(|o| o.skipped),
                first.and_then(|o| o.to.clone())
            )
        }
        Err(error) => format!("rename error: {error}"),
    };
    state.dialog.set(0);
}

fn run_tag_dialog(state: &mut AppState) {
    let Some((file_id, _)) = selected_dialog_record(state) else {
        *state.dialog_result.borrow_mut() = "tag error: no record".to_string();
        state.dialog.set(0);
        return;
    };
    let tag = state.tag_name.as_ref().clone();
    let attach = state.tag_mode.get() == 0;
    let result = if attach {
        lap_core::TagStore::attach(state.db_path.borrow().as_path(), file_id, &tag)
    } else {
        lap_core::TagStore::detach(state.db_path.borrow().as_path(), file_id, &tag)
    };
    *state.dialog_result.borrow_mut() = match result {
        Ok(changed) => {
            if changed {
                xmp_sync_tags(state, file_id);
            }
            format!(
                "tag ok {} file={file_id} tag={tag} changed={changed}",
                if attach { "attach" } else { "detach" }
            )
        }
        Err(error) => format!("tag error: {error}"),
    };
    state.dialog.set(0);
}

fn run_move_dialog(state: &mut AppState) {
    let Some((file_id, _)) = selected_dialog_record(state) else {
        *state.dialog_result.borrow_mut() = "move error: no record".to_string();
        state.dialog.set(0);
        return;
    };
    let folder_id = state.move_folder_id.get();
    let dest_dir = state.move_folder_path.as_ref().clone();
    match lap_core::move_file_to_folder(
        state.db_path.borrow().as_path(),
        file_id,
        state.op_path.as_ref(),
        folder_id,
        &dest_dir,
    ) {
        Ok(dest) => {
            let album = lap_core::folder_album_id(state.db_path.borrow().as_path(), folder_id).ok();
            let mut all = state.all_records.borrow_mut();
            if let Some(record) = all.iter_mut().find(|record| record.id == file_id) {
                record.folder_id = folder_id;
                record.album_id = album;
                let new_name = dest
                    .file_name()
                    .and_then(|n| n.to_str())
                    .map(str::to_string)
                    .unwrap_or_else(|| record.name.clone());
                record.name = new_name;
            }
            drop(all);
            apply_filters(state);
            *state.dialog_result.borrow_mut() =
                format!("move ok file={file_id} folder={folder_id} dest={}", dest.display());
        }
        Err(error) => *state.dialog_result.borrow_mut() = format!("move error: {error}"),
    }
    state.dialog.set(0);
}

/// Lap appearance setting (0 light / 1 dark / 2 follow system) as a pill label.
fn appearance_label(s: &AppState) -> String {
    if s.appearance_system.get() { "跟随系统".to_string() } else if s.light_theme.get() { "明亮".to_string() } else { "暗黑".to_string() }
}

/// macOS system light/dark (`AppleInterfaceStyle` = Dark when dark).
fn system_prefers_dark() -> bool {
    std::process::Command::new("defaults")
        .args(["read", "-g", "AppleInterfaceStyle"])
        .output()
        .map(|o| o.status.success() && String::from_utf8_lossy(&o.stdout).to_ascii_lowercase().contains("dark"))
        .unwrap_or(false)
}

fn save_ui_state(state: &AppState) -> bool {
    let Some(path) = state.settings_file.as_ref() else {
        return false;
    };
    let db_json = state.db_storage_dir.borrow().as_ref().map(|v| json_quoted(v)).unwrap_or_else(|| "null".to_string());
    let cache_json = state.thumbnail_cache_dir.borrow().as_ref().map(|v| json_quoted(v)).unwrap_or_else(|| "null".to_string());
    let library_json = state.library_path.borrow().as_ref().map(|v| json_quoted(v)).unwrap_or_else(|| "null".to_string());
    let mut extra_json = String::new();
    for (k, _) in SETTINGS_EXTRA_DEFAULTS {
        if !extra_json.is_empty() { extra_json.push(','); }
        extra_json.push_str(&format!("\"{k}\":{}", json_quoted(&settings_extra_value(state, k))));
    }
    let body = format!(
        "{{\"xmp_auto_writeback\":{},\"theme\":\"official-default\",\"appearance\":\"{}\",\"view\":\"{}\",\"sidebar\":{},\"filter\":{},\"sort\":{},\"flag\":{},\"date\":{},\"tag_filter\":{},\"collection_filter\":{},\"selected\":{},\"zoom\":{:.2},\"rotate\":{},\"compare\":{},\"viewer_original\":{},\"grid_size\":{:.0},\"grid_spacing\":{},\"grid_scaling\":{},\"grid_square_corners\":{},\"show_status_bar\":{},\"view_background\":{},\"video_loop\":{},\"settings_tab\":{},\"font_scale\":{:.2},\"slideshow_interval_ms\":{},\"db_storage_dir\":{},\"thumbnail_cache_dir\":{},\"library_path\":{},{} }}\n",
        state.xmp_auto_writeback.get(),
        if state.appearance_system.get() { "system" } else if state.light_theme.get() { "light" } else { "dark" },
        if state.list_view.get() { "list" } else { "grid" },
        state.selected_nav.get(),
        state.filter_index.get(),
        state.sort_index.get(),
        state.flag_index.get(),
        state.date_index.get(),
        json_quoted(state.tag_filter_edit.text.trim()),
        json_quoted(state.collection_filter_edit.text.trim()),
        state.selected_file.get(),
        state.viewer_zoom.get(),
        state.viewer_rotate.get(),
        state.compare_mode.get(),
        state.viewer_original_preview.get(),
        state.grid_size.get(),
        state.grid_spacing.get(),
        state.grid_scaling.get(),
        state.grid_square_corners.get(),
        state.show_status_bar.get(),
        state.view_background.get(),
        state.video_loop.get(),
        state.settings_tab.get(),
        state.font_scale.get(),
        state.slideshow_interval_ms.get(),
        db_json,
        cache_json,
        library_json,
        extra_json.trim_end()
    );
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    std::fs::write(path.as_ref(), body).is_ok()
}

fn persist_settings(state: &AppState) {
    let ok = save_ui_state(state);
    *state.dialog_result.borrow_mut() = format!(
        "settings xmp_auto_writeback={} persisted={}",
        if state.xmp_auto_writeback.get() { "on" } else { "off" },
        if ok { "yes" } else { "no" }
    );
}

fn refresh_ui_sidebar(state: &mut AppState) {
    let db = state.db_path.borrow().clone();
    let snapshot = lap_core::sqlite_sidebar_snapshot(&db);
    *state.sidebar.borrow_mut() = snapshot.0;
    *state.sidebar_filter_ids.borrow_mut() = snapshot.1;
}

fn selected_album_id(s: &AppState) -> i64 {
    let nav = s.selected_nav.get();
    let text = s.sidebar.borrow();
    let from_nav = text.lines().nth(nav).and_then(album_id_from_sidebar_line);
    from_nav.or_else(|| std::env::var("LAP_RUNE_ALBUM_ID").ok().and_then(|v| v.parse().ok())).unwrap_or(1)
}

fn selected_file_id(s: &AppState) -> Option<i64> {
    let records = s.records.borrow();
    if !records.is_empty() { return Some(records[s.selected_file.get() % records.len()].id); }
    let all = s.all_records.borrow();
    if all.is_empty() { None } else { Some(all[s.selected_file.get() % all.len()].id) }
}

fn env_id(name: &str, default: i64) -> i64 {
    std::env::var(name).ok().and_then(|v| v.parse().ok()).unwrap_or(default)
}

fn selected_file_tag_id(state: &AppState, db: &std::path::Path) -> Option<i64> {
    let file_id = selected_file_id(state)?;
    lap_core::TagStore::for_file(db, file_id).ok()?.into_iter().next()?.parse::<i64>().ok()
}

fn typed_tag_id(state: &AppState, db: &std::path::Path) -> i64 {
    if let Some(id) = selected_file_tag_id(state, db) {
        return id;
    }
    let typed = state.tag_name_edit.text.trim();
    if !typed.is_empty()
        && let Ok(list) = lap_core::TagStore::list(db, false)
        && let Some((id, _, _)) = list.into_iter().find(|(_, name, _)| name == typed || name.ends_with(&format!("/{typed}")))
    {
        return id;
    }
    env_id("LAP_RUNE_TAG_ID", 1)
}

fn selected_record_for_ui(s: &AppState) -> Option<FileRecord> {
    let records = s.records.borrow();
    if !records.is_empty() { return Some(records[s.selected_file.get() % records.len()].clone()); }
    let all = s.all_records.borrow();
    if all.is_empty() { None } else { Some(all[s.selected_file.get() % all.len()].clone()) }
}

fn selected_album_or_env(s: &AppState) -> Option<i64> {
    let nav = s.selected_nav.get();
    let text = s.sidebar.borrow();
    text.lines().nth(nav).and_then(album_id_from_sidebar_line)
}

fn typed_collection_id(state: &AppState, db: &std::path::Path) -> i64 {
    let nav = state.selected_nav.get();
    if let Some(id) = state.sidebar.borrow().lines().nth(nav)
        .and_then(|line| line.strip_prefix("Collection ["))
        .and_then(|rest| rest.split_once(']'))
        .and_then(|(id, _)| id.parse::<i64>().ok())
    {
        return id;
    }
    if let Some(file_id) = selected_file_id(state)
        && let Ok(rows) = lap_core::file_collections(db, file_id)
        && let Some((id, _)) = rows.first()
    {
        return *id;
    }
    let typed = state.collection_name_edit.text.trim();
    if !typed.is_empty() {
        for line in state.sidebar.borrow().lines() {
            if let Some(rest) = line.strip_prefix("Collection [")
                && let Some((id, name)) = rest.split_once(']')
                && name.trim() == typed
                && let Ok(id) = id.parse::<i64>()
            {
                return id;
            }
        }
    }
    env_id("LAP_RUNE_COLLECTION_ID", 1)
}

fn compact_action(state: &mut AppState, tx: &mut Tx, key: &str) {
    state.dialog_permanent_armed.set(false);
    match key {
        "open-import" => state.dialog.set(1),
        "open-metadata" => open_metadata_dialog(state),
        "open-delete" => { state.dialog_force_permanent.set(false); state.dialog.set(3); }
        "open-settings" => state.dialog.set(4),
        "open-rename" => state.dialog.set(5),
        "open-batch-rename" => open_batch_rename_dialog(state),
        "open-tag" => state.dialog.set(6),
        "open-move" => state.dialog.set(7),
        "open-library" => {
            if let Some(path) = state.library_file.as_ref().as_ref()
                && let Ok(entries) = lap_core::LibraryStore::list(path)
            {
                *state.library_entries.borrow_mut() = entries;
            }
            state.dialog.set(9);
        }
        "open-relink" => state.dialog.set(8),
        "open-models" => {
            let status = lap_core::ai_model_status(&state.model_dir);
            let present = status.iter().filter(|(_, size)| size.is_some()).count();
            *state.model_status.borrow_mut() =
                format!("present={} missing={}", present, status.len().saturating_sub(present));
            state.dialog.set(10);
        }
        "open-thumbs" => {
            *state.thumb_status.borrow_mut() = match state_cache_root(state).as_ref() {
                Some(root) => {
                    let s = lap_core::thumbnail_cache_stats(root, "default");
                    format!("files={} bytes={}", s.files, s.bytes)
                }
                None => "no --cache-root".to_string(),
            };
            state.dialog.set(11);
        }
        "open-album-admin" => state.dialog.set(12),
        "open-tag-admin" => state.dialog.set(13),
        "open-collection-admin" => state.dialog.set(14),
        "open-folder-admin" => state.dialog.set(15),
        "compare-toggle" => state.compare_mode.set(!state.compare_mode.get()),
        "slideshow-toggle" => {
            let next = !state.slideshow_playing.get();
            state.slideshow_playing.set(next);
            state.slideshow_next.set(0.0);
            if next {
                tx.wake_after(Duration::from_millis(state.slideshow_interval_ms.get()));
            }
        }
        "auto-advance-toggle" => state.auto_advance.set(!state.auto_advance.get()),
        "job-cancel" => {
            if let Some(job) = &state.job { job.cancel(); }
        }
        "external-open" => {
            let program = configured_external_program(state);
            let result = if program.trim().is_empty() {
                format!("ExternalOpen: planned program=open path={}", state.op_path.display())
            } else {
                match lap_core::spawn_external_open(&program, &state.op_path) {
                    Ok(()) => format!("ExternalOpen: spawned program={program} path={}", state.op_path.display()),
                    Err(error) => format!("ExternalOpen: error={error}"),
                }
            };
            *state.external_open_status.borrow_mut() = result;
        }
        _ => {}
    }
}

fn action_button(key: &'static str, label: &'static str, checked: bool) -> El {
    rune::el()
        .key(key)
        .role(if key.starts_with("open-") { "dialog-trigger" } else { "viewer-button" })
        .checked(checked)
        .on_press(move |state: &mut AppState, tx: &mut Tx| compact_action(state, tx, key))
        .child(text(label))
}

fn quick_new_dialog(s: &AppState) -> El {
    let active = s.dialog.get();
    let title = match active {
        8 => "Album relink",
        9 => "Libraries",
        10 => "AI models",
        11 => "Thumbnail maintenance",
        12 => "Album admin",
        13 => "Tag admin",
        14 => "Collection admin",
        _ => "Folder admin",
    };
    let detail = match active {
        8 => format!("album={} root={} db={}", s.relink_album.get(), s.relink_root, s.db_path.borrow().display()),
        9 => format!("index={} entries=[{}]", s.library_index.get(), s.library_entries.borrow().iter().map(|e| format!("{}:{}:{}", e.id, e.name, e.path)).collect::<Vec<_>>().join(", ")),
        10 => format!("dir={} status={}", s.model_dir.display(), s.model_status.borrow()),
        11 => format!("root={} status={}", state_cache_root(s).as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "none".to_string()), s.thumb_status.borrow()),
        12 => format!("selected_album={} name_input={} path_input={}", selected_album_id(s), s.album_name_edit.text, s.album_path_edit.text),
        13 => format!("tag_id={} name_input={} rename_input={}", env_id("LAP_RUNE_TAG_ID", 1), s.tag_name_edit.text, s.tag_rename_edit.text),
        14 => format!("collection_id={} name_input={} rename_input={}", env_id("LAP_RUNE_COLLECTION_ID", 1), s.collection_name_edit.text, s.collection_rename_edit.text),
        _ => format!("selected_folder={:?} name_input={} parent_input={} rename_input={}", selected_record_for_ui(s).map(|r| r.folder_id), s.folder_name_edit.text, s.folder_parent_edit.text, s.folder_rename_edit.text),
    };
    let mut d = col().key("new-dialog").role("dialog").gap(4.0).w(600.0)
        .child(rune::el().key("new-dialog-title").role("dialog-title").child(text(title)))
        .child(rune::el().key("new-dialog-detail").role("dialog-detail").child(text(detail)));
    if active == 8 {
        d = d.child(rune::el().key("relink-preview").role("dialog-action").on_press(|state: &mut AppState| {
            *state.dialog_result.borrow_mut() = match lap_core::preview_album_relink(state.db_path.borrow().as_path(), state.relink_album.get(), Path::new(&*state.relink_root)) {
                Ok(p) => format!("relink preview id={} old={} new={} folders={} root_exists={}", p.album_id, p.old_path, p.new_path, p.folder_count, p.root_exists),
                Err(e) => format!("relink preview error: {e}"),
            };
        }).child(text("Preview"))).child(rune::el().key("relink-confirm").role("dialog-action").on_press(|state: &mut AppState| {
            *state.dialog_result.borrow_mut() = match lap_core::relink_album(state.db_path.borrow().as_path(), state.relink_album.get(), Path::new(&*state.relink_root)) {
                Ok(n) => format!("relink ok id={} updated_folders={n}", state.relink_album.get()),
                Err(e) => format!("relink error: {e}"),
            };
            state.dialog.set(0);
        }).child(text("Relink")));
    } else if active == 9 {
        d = d.child(rune::el().key("library-switch").role("dialog-action").on_press(|state: &mut AppState| {
            let entries = state.library_entries.borrow().clone();
            if entries.is_empty() {
                *state.dialog_result.borrow_mut() = "library switch: no libraries".to_string();
            } else {
                let idx = state.library_index.get() % entries.len();
                let e = entries[idx].clone();
                let root = PathBuf::from(&e.path);
                let db = if root.is_file() { root } else { root.join("library.db") };
                if !db.is_file() {
                    *state.dialog_result.borrow_mut() = format!("library switch error: no library.db at {}", db.display());
                } else {
                    let query = FilesQuery { offset: 0, limit: 10_000, name_contains: None, ..Default::default() };
                    match SqliteFileQuery::new(&db).query_files(&query) {
                        Ok(records) => {
                            let snapshot = lap_core::sqlite_sidebar_snapshot(&db);
                            let count = records.len();
                            *state.db_path.borrow_mut() = db.clone();
                            *state.sidebar.borrow_mut() = snapshot.0;
                            *state.sidebar_filter_ids.borrow_mut() = snapshot.1;
                            *state.all_records.borrow_mut() = records.clone();
                            *state.records.borrow_mut() = records;
                            state.selected_nav.set(0);
                            state.selected_file.set(0);
                            *state.library_path.borrow_mut() = Some(db.to_string_lossy().into_owned());
                            *state.dialog_result.borrow_mut() = format!(
                                "library switched id={} name={} path={} db={} files={count}",
                                e.id, e.name, e.path, db.display()
                            );
                            state.library_index.set((idx + 1) % entries.len());
                            let _ = save_ui_state(state);
                        }
                        Err(error) => {
                            *state.dialog_result.borrow_mut() = format!("library switch error: {error}");
                        }
                    }
                }
            }
        }).child(text("Switch library")));
    } else if active == 10 {
        d = d.child(rune::el().key("model-status").role("dialog-action").on_press(|state: &mut AppState| {
            let status = lap_core::ai_model_status(&state.model_dir);
            let present = status.iter().filter(|(_, size)| size.is_some()).count();
            *state.model_status.borrow_mut() = format!("present={} missing={}", present, status.len().saturating_sub(present));
            *state.dialog_result.borrow_mut() = state.model_status.borrow().clone();
        }).child(text("Refresh status"))).child(rune::el().key("model-download").role("dialog-action").on_press(|state: &mut AppState| {
            match std::env::var("LAP_RUNE_AI_DOWNLOAD_URL").ok().and_then(|v| v.split_once(':').map(|(n, u)| (n.to_string(), u.to_string()))) {
                Some((name, url)) => {
                    *state.dialog_result.borrow_mut() = match lap_core::ai_download_model_url(&url, &state.model_dir, &name, None, |_| false) {
                        Ok(bytes) => format!("model download ok name={name} bytes={bytes}"),
                        Err(e) => format!("model download error: {e}"),
                    };
                }
                None => *state.dialog_result.borrow_mut() = "model download disabled in headless: set LAP_RUNE_AI_DOWNLOAD_URL <name>:<url>".to_string(),
            }
        }).child(text("Download model")));
    } else if active == 12 {
        d = d
            .child(text_input(&s.album_name_edit, TextStyle::new(14.0, 400.0)).key("album-name-input").label("Album name").w(300.0).on_edit(|state: &mut AppState| &mut state.album_name_edit))
            .child(text_input(&s.album_path_edit, TextStyle::new(14.0, 400.0)).key("album-path-input").label("Album path").w(300.0).on_edit(|state: &mut AppState| &mut state.album_path_edit))
            .child(rune::el().key("album-create-form").role("dialog-action").on_press(|state: &mut AppState| {
                state.album_delete_armed.set(false);
                let name = state.album_name_edit.text.trim().to_string();
                let path = state.album_path_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let result = lap_core::album_create(&db, &name, &path);
                if result.is_ok() { refresh_ui_sidebar(state); }
                *state.dialog_result.borrow_mut() = match result {
                    Ok(id) => format!("album form create id={id} name={name} path={path}"),
                    Err(e) => format!("album form create error: {e}"),
                };
            }).child(text("Create album")))
            .child(text_input(&s.album_rename_edit, TextStyle::new(14.0, 400.0)).key("album-rename-input").label("Album new name").w(300.0).on_edit(|state: &mut AppState| &mut state.album_rename_edit))
            .child(rune::el().key("album-rename-form").role("dialog-action").on_press(|state: &mut AppState| {
                state.album_delete_armed.set(false);
                let name = state.album_rename_edit.text.trim().to_string();
                let id = selected_album_id(state);
                let db = state.db_path.borrow().clone();
                let result = lap_core::album_rename(&db, id, &name);
                if result.is_ok() { refresh_ui_sidebar(state); }
                *state.dialog_result.borrow_mut() = match result {
                    Ok(changed) => format!("album form rename id={id} name={name} changed={changed}"),
                    Err(e) => format!("album form rename error: {e}"),
                };
            }).child(text("Rename album")))
            .child(rune::el().key("album-delete-selected").role("dialog-action").on_press(|state: &mut AppState| {
                let id = selected_album_id(state);
                if !state.album_delete_armed.get() {
                    state.album_delete_armed.set(true);
                    *state.dialog_result.borrow_mut() = format!("album delete confirm required: press again to delete id={id}");
                } else {
                    state.album_delete_armed.set(false);
                    let db = state.db_path.borrow().clone();
                    let result = lap_core::album_delete(&db, id);
                    *state.dialog_result.borrow_mut() = match result {
                        Ok(changed) => {
                            refresh_ui_sidebar(state);
                            let cache = match state_cache_root(state).as_ref() {
                                Some(root) => match lap_core::remove_album_cache(root, "default", id) {
                                    Ok((files, bytes)) => format!(" cache_removed_files={files} cache_removed_bytes={bytes}"),
                                    Err(e) => format!(" cache_error={e}"),
                                },
                                None => String::new(),
                            };
                            format!("album form delete id={id} changed={changed}{cache}")
                        }
                        Err(e) => format!("album form delete error: {e}"),
                    };
                }
            }).child(text("Delete selected album")));
    } else if active == 13 {
        d = d
            .child(text_input(&s.tag_name_edit, TextStyle::new(14.0, 400.0)).key("tag-name-input").label("Tag name").w(300.0).on_edit(|state: &mut AppState| &mut state.tag_name_edit))
            .child(rune::el().key("tag-create-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.tag_name_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                *state.dialog_result.borrow_mut() = match lap_core::TagStore::create(&db, &name) {
                    Ok(id) => format!("tag form create id={id} name={name}"),
                    Err(e) => format!("tag form create error: {e}"),
                };
            }).child(text("Create tag")))
            .child(rune::el().key("tag-attach-selected").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.tag_name_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let file_id = selected_file_id(state);
                *state.dialog_result.borrow_mut() = match file_id {
                    Some(file_id) => match lap_core::TagStore::attach(&db, file_id, &name) {
                        Ok(changed) => {
                            if changed {
                                xmp_sync_tags(state, file_id);
                            }
                            format!("tag form attach file={file_id} tag={name} changed={changed}")
                        }
                        Err(e) => format!("tag form attach error: {e}"),
                    },
                    None => "tag form attach error: no file selected".to_string(),
                };
            }).child(text("Attach typed tag to selected")))
            .child(text_input(&s.tag_rename_edit, TextStyle::new(14.0, 400.0)).key("tag-rename-input").label("Tag new name").w(300.0).on_edit(|state: &mut AppState| &mut state.tag_rename_edit))
            .child(rune::el().key("tag-rename-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.tag_rename_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let tag_id = typed_tag_id(state, &db);
                *state.dialog_result.borrow_mut() = match lap_core::TagStore::rename(&db, tag_id, &name) {
                    Ok(changed) => format!("tag form rename id={tag_id} name={name} changed={changed}"),
                    Err(e) => format!("tag form rename error: {e}"),
                };
            }).child(text("Rename tag")));
    } else if active == 14 {
        d = d
            .child(text_input(&s.collection_name_edit, TextStyle::new(14.0, 400.0)).key("collection-name-input").label("Collection name").w(300.0).on_edit(|state: &mut AppState| &mut state.collection_name_edit))
            .child(rune::el().key("collection-create-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.collection_name_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let result = lap_core::collection_create(&db, &name);
                if result.is_ok() { refresh_ui_sidebar(state); }
                *state.dialog_result.borrow_mut() = match result {
                    Ok(id) => format!("collection form create id={id} name={name}"),
                    Err(e) => format!("collection form create error: {e}"),
                };
            }).child(text("Create collection")))
            .child(rune::el().key("collection-add-selected").role("dialog-action").on_press(|state: &mut AppState| {
                let db = state.db_path.borrow().clone();
                let file_id = selected_file_id(state);
                let collection_id = typed_collection_id(state, &db);
                *state.dialog_result.borrow_mut() = match file_id {
                    Some(file_id) => match lap_core::collection_add_files(&db, collection_id, &[file_id]) {
                        Ok(n) => format!("collection form add id={collection_id} file={file_id} changed={n}"),
                        Err(e) => format!("collection form add error: {e}"),
                    },
                    None => "collection form add error: no file selected".to_string(),
                };
            }).child(text("Add selected file")))
            .child(text_input(&s.collection_rename_edit, TextStyle::new(14.0, 400.0)).key("collection-rename-input").label("Collection new name").w(300.0).on_edit(|state: &mut AppState| &mut state.collection_rename_edit))
            .child(rune::el().key("collection-rename-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.collection_rename_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let collection_id = typed_collection_id(state, &db);
                let result = lap_core::collection_rename(&db, collection_id, &name);
                if result.is_ok() { refresh_ui_sidebar(state); }
                *state.dialog_result.borrow_mut() = match result {
                    Ok(changed) => format!("collection form rename id={collection_id} name={name} changed={changed}"),
                    Err(e) => format!("collection form rename error: {e}"),
                };
            }).child(text("Rename collection")));
    } else if active == 15 {
        d = d
            .child(text_input(&s.folder_name_edit, TextStyle::new(14.0, 400.0)).key("folder-name-input").label("Folder name").w(300.0).on_edit(|state: &mut AppState| &mut state.folder_name_edit))
            .child(text_input(&s.folder_parent_edit, TextStyle::new(14.0, 400.0)).key("folder-parent-input").label("Folder parent path").w(300.0).on_edit(|state: &mut AppState| &mut state.folder_parent_edit))
            .child(rune::el().key("folder-create-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.folder_name_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let selected = selected_record_for_ui(state);
                let parent = if state.folder_parent_edit.text.trim().is_empty() {
                    selected.as_ref().and_then(|r| lap_core::folder_path(&db, r.folder_id).ok()).unwrap_or_default()
                } else {
                    state.folder_parent_edit.text.trim().to_string()
                };
                let album_id = match selected_album_or_env(state) {
                    Some(id) => id,
                    None => selected.and_then(|r| r.album_id).unwrap_or(1),
                };
                *state.dialog_result.borrow_mut() = match lap_core::FolderOps::create(&db, album_id, &parent, &name) {
                    Ok(id) => format!("folder form create id={id} album={album_id} parent={parent} name={name}"),
                    Err(e) => format!("folder form create error: {e}"),
                };
            }).child(text("Create folder")))
            .child(text_input(&s.folder_rename_edit, TextStyle::new(14.0, 400.0)).key("folder-rename-input").label("Folder new name").w(300.0).on_edit(|state: &mut AppState| &mut state.folder_rename_edit))
            .child(rune::el().key("folder-rename-form").role("dialog-action").on_press(|state: &mut AppState| {
                let name = state.folder_rename_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let Some(record) = selected_record_for_ui(state) else {
                    *state.dialog_result.borrow_mut() = "folder form rename error: no file selected".to_string();
                    return;
                };
                *state.dialog_result.borrow_mut() = match lap_core::FolderOps::rename(&db, record.folder_id, &name) {
                    Ok(path) => format!("folder form rename id={} path={path}", record.folder_id),
                    Err(e) => format!("folder form rename error: {e}"),
                };
            }).child(text("Rename selected folder")))
            .child(rune::el().key("folder-move-form").role("dialog-action").on_press(|state: &mut AppState| {
                let parent = state.folder_parent_edit.text.trim().to_string();
                let db = state.db_path.borrow().clone();
                let Some(record) = selected_record_for_ui(state) else {
                    *state.dialog_result.borrow_mut() = "folder form move error: no file selected".to_string();
                    return;
                };
                let target_album = selected_album_or_env(state)
                    .or_else(|| lap_core::folder_album_id(&db, record.folder_id).ok())
                    .unwrap_or(1);
                *state.dialog_result.borrow_mut() = match lap_core::FolderOps::move_to(&db, record.folder_id, target_album, &parent) {
                    Ok(path) => format!("folder form move id={} album={target_album} path={path}", record.folder_id),
                    Err(e) => format!("folder form move error: {e}"),
                };
            }).child(text("Move selected folder")));
    } else {
        d = d.child(rune::el().key("thumbs-size").role("dialog-action").on_press(|state: &mut AppState| {
            *state.thumb_status.borrow_mut() = match state_cache_root(state).as_ref() {
                Some(root) => { let st = lap_core::thumbnail_cache_stats(root, "default"); format!("files={} bytes={}", st.files, st.bytes) }
                None => "no --cache-root".to_string(),
            };
            *state.dialog_result.borrow_mut() = state.thumb_status.borrow().clone();
        }).child(text("Cache size"))).child(rune::el().key("thumbs-clean").role("dialog-action").on_press(|state: &mut AppState| {
            *state.dialog_result.borrow_mut() = match state_cache_root(state).as_ref() {
                Some(root) => match lap_core::clean_unused_thumbnail_cache(state.db_path.borrow().as_path(), root, "default") {
                    Ok(o) => format!("thumbs clean removed_files={} removed_bytes={} orphan_rows={} kept={}", o.removed_cache_files, o.removed_cache_bytes, o.removed_orphan_rows, o.kept_files),
                    Err(e) => format!("thumbs clean error: {e}"),
                },
                None => "thumbs clean skipped: no --cache-root".to_string(),
            };
        }).child(text("Clean unused")));
    }
    d.child(rune::el().key("dialog-cancel").role("dialog-action").on_press(|state: &mut AppState| {
        state.dialog_permanent_armed.set(false);
        state.dialog.set(0);
    }).child(text("Cancel")))
}

static LIGHT_THEME: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
fn ui_light() -> bool { LIGHT_THEME.load(std::sync::atomic::Ordering::Relaxed) }
fn ui_bg() -> rune::Color { if ui_light() { rune::oklch(0.975, 0.002, 270.0) } else { rune::oklch(0.145, 0.004, 270.0) } }
fn ui_rail() -> rune::Color { if ui_light() { rune::oklch(0.94, 0.003, 270.0) } else { rune::oklch(0.125, 0.004, 270.0) } }
fn ui_side() -> rune::Color { if ui_light() { rune::oklch(0.955, 0.003, 270.0) } else { rune::oklch(0.175, 0.004, 270.0) } }
fn ui_main() -> rune::Color { if ui_light() { rune::oklch(0.985, 0.002, 270.0) } else { rune::oklch(0.135, 0.004, 270.0) } }
fn ui_tile() -> rune::Color { if ui_light() { rune::oklch(0.995, 0.002, 270.0) } else { rune::oklch(0.19, 0.004, 270.0) } }
fn ui_control() -> rune::Color { if ui_light() { rune::oklch(0.905, 0.004, 270.0) } else { rune::oklch(0.215, 0.005, 270.0) } }
fn ui_border() -> rune::Color { if ui_light() { rune::oklch(0.80, 0.005, 270.0) } else { rune::oklch(0.29, 0.005, 270.0) } }
fn ui_text() -> rune::Color { if ui_light() { rune::oklch(0.20, 0.004, 270.0) } else { rune::oklch(0.93, 0.003, 270.0) } }
fn ui_muted() -> rune::Color { if ui_light() { rune::oklch(0.46, 0.005, 270.0) } else { rune::oklch(0.63, 0.005, 270.0) } }
fn ui_accent() -> rune::Color { rune::oklch(0.68, 0.16, f32::from_bits(ACCENT_HUE_BITS.load(std::sync::atomic::Ordering::Relaxed))) }
fn ui_stage() -> rune::Color { if ui_light() { rune::oklch(0.90, 0.004, 270.0) } else { rune::oklch(0.095, 0.003, 270.0) } }
fn ui_video_bg() -> rune::Color { if ui_light() { rune::oklch(0.84, 0.004, 270.0) } else { rune::oklch(0.06, 0.0, 0.0) } }
fn ui_map_bg() -> rune::Color { if ui_light() { rune::oklch(0.89, 0.006, 250.0) } else { rune::oklch(0.11, 0.01, 240.0) } }
fn ui_overlay() -> rune::Color { if ui_light() { rune::oklch(0.20, 0.004, 270.0) } else { rune::oklch(0.02, 0.0, 0.0) } }
fn ui_shadow() -> rune::Color { if ui_light() { rune::oklch(0.55, 0.006, 270.0) } else { rune::oklch(0.02, 0.0, 0.0) } }
fn ui_on_accent() -> rune::Color { rune::oklch(0.985, 0.002, 270.0) }
fn ui_map_tile(shade: f32) -> rune::Color {
    if ui_light() { rune::oklch(0.86 + (shade - 0.11).clamp(0.0, 0.2) * 0.2, 0.004, 240.0) } else { rune::oklch(shade, 0.01, 230.0) }
}

static FONT_SCALE_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f800000);
static ACCENT_HUE_BITS: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x43900000);
fn apply_theme_accent(values: &std::collections::HashMap<String, String>) {
    let idx = values.get("theme_accent").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0).min(4);
    let hue = [285.0_f32, 250.0, 150.0, 65.0, 25.0][idx];
    ACCENT_HUE_BITS.store(hue.to_bits(), std::sync::atomic::Ordering::Relaxed);
}
fn ui_font_scale() -> f32 {
    f32::from_bits(FONT_SCALE_BITS.load(std::sync::atomic::Ordering::Relaxed))
}

fn ui_label(content: impl Into<String>, size: f32, weight: f32, color: rune::Color) -> El {
    text(content.into()).font(TextStyle::new(size * ui_font_scale(), weight)).color(color)
}

fn lap_icon_btn(key: &'static str, glyph: &'static str, active: bool, on: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
    rune::el()
        .key(key)
        .role("viewer-button")
        .h(26.0)
        .px(7.0)
        .center_y()
        .radius(7.0)
        .fill(if active { ui_control() } else { rune::Color::TRANSPARENT })
        .border(1.0, if active { ui_accent() } else { rune::Color::TRANSPARENT })
        .on_press(on)
        .child(ui_label(glyph, 12.5, 500.0, if active { ui_text() } else { ui_muted() }))
}

fn lap_pill(key: impl rune::IntoMemoKey, label: String, active: bool, on: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
    row()
        .key(key)
        .role("button")
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(13.0)
        .fill(if active { ui_control() } else { ui_side() })
        .border(1.0, if active { ui_accent() } else { ui_border() })
        .on_press(on)
        .child(ui_label(label, 11.5, 500.0, if active { ui_text() } else { ui_muted() }))
}

/// Lap `select.select-bordered.select-sm` equivalent: a closed control showing
/// the current choice; pressing opens a native popup menu (PopupMenu::picker)
/// anchored at this control, and `on_pick` receives the picked option id.
type SelectPickFn = Rc<dyn Fn(&mut AppState, &str)>;

fn lap_select(
    key: String,
    label: String,
    active: bool,
    options: Vec<(String, String)>,
    selected: String,
    on_pick: impl Fn(&mut AppState, &str) + 'static,
) -> El {
    let anchor = key.clone();
    let on_pick: SelectPickFn = Rc::new(on_pick);
    row()
        .key(key)
        .role("button")
        .h(26.0)
        .px(10.0)
        .center_y()
        .gap(6.0)
        .radius(8.0)
        .fill(if active { ui_control() } else { ui_side() })
        .border(1.0, if active { ui_accent() } else { ui_border() })
        .on_press(move |_st: &mut AppState, tx: &mut Tx| {
            let menu = PopupMenu::picker(options.iter().cloned(), &selected);
            let on_pick = on_pick.clone();
            tx.popup_menu(menu, anchor.clone(), move |st: &mut AppState, picked: Option<&str>, _tx: &mut Tx| {
                if let Some(id) = picked {
                    on_pick(st, id);
                }
            });
        })
        .child(ui_label(label, 11.5, 500.0, if active { ui_text() } else { ui_muted() }))
        .child(ui_label("▾", 11.5, 500.0, ui_muted()))
}

const SETTINGS_EXTRA_DEFAULTS: &[(&str, &str)] = &[
    ("language", "0"), ("language_initialized", "false"), ("date_time_format", "0"),
    ("light_theme_id", "0"), ("dark_theme_id", "0"), ("custom_themes", "0"),
    ("show_tool_tip", "true"), ("status_bar_fields", "0"), ("file_delete_behavior", "0"),
    ("debug_mode", "false"), ("folder_sort", "0"), ("calendar_sort", "0"),
    ("tag_sort", "0"), ("location_sort", "0"), ("person_sort", "0"), ("camera_sort", "0"),
    ("show_subfolder_files", "false"), ("group_raw_pairs", "false"),
    ("raw_pair_display_source", "0"), ("raw_preview_source", "0"),
    ("thumbnail_quality", "1"), ("map_provider", "0"), ("map_token", ""),
    ("map_marker_size", "1"), ("map_theme", "0"),     ("grid_style", "0"), ("theme_accent", "0"),
    ("grid_label_primary", "1"), ("grid_label_secondary", "3"), ("thumbnail_badge", "0"),
    ("hover_info_tooltip", "true"), ("preview_position", "1"), ("image_fit_mode", "0"),
    ("status_bar_custom", "name,folder,dimension"),
    ("mouse_wheel_mode", "1"), ("slideshow_transition", "0"), ("navigator_view_mode", "0"),
    ("navigator_view_size", "1"), ("navigator_sharpness_grid", "false"),
    ("auto_play_video", "true"),     ("external_apps", ""), ("image_search_model", "0"),
    ("sidebar_hidden", "false"),
    ("image_search_threshold", "2"), ("similar_group_threshold", "1"),
    ("face_enabled", "false"), ("face_cluster_threshold", "2"),
    // SHELL-10 saved smart albums: `name\trule` per line (rule must start with `rule:`).
    ("saved_smart_albums", ""),
    ("import_xmp_sidecars", "true"), ("default_creator", ""), ("default_copyright", ""),
];

fn configured_external_program(state: &AppState) -> String {
    let env = std::env::var("LAP_RUNE_OPEN_PROGRAM").unwrap_or_default();
    if !env.trim().is_empty() {
        return env;
    }
    settings_extra_value(state, "external_apps")
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && *l != "0")
        .unwrap_or("")
        .to_string()
}

/// On-disk path of the selected record (viewer record when open, else the grid selection).
fn selected_disk_path(s: &AppState) -> Option<std::path::PathBuf> {
    let (_, id) = selected_record_id(s)?;
    let db = s.db_path.borrow().clone();
    lap_core::original_file_path(&db, id).ok().flatten()
}

/// `file.openExternalApp` / `file.editImage`: hand the selected file to the configured external program.
fn external_open_selected(s: &mut AppState) {
    let program = configured_external_program(s);
    let result = match selected_disk_path(s) {
        None => "ExternalOpen: 未选中文件或原文件不存在".to_string(),
        Some(path) if program.trim().is_empty() => format!("ExternalOpen: 未配置外部程序 path={}", path.display()),
        Some(path) => match lap_core::spawn_external_open(&program, &path) {
            Ok(()) => format!("ExternalOpen: spawned program={program} path={}", path.display()),
            Err(error) => format!("ExternalOpen: error={error}"),
        },
    };
    *s.external_open_status.borrow_mut() = result;
}

/// `file.reveal`: show the selected file in Finder / the file manager.
fn reveal_selected(s: &mut AppState) {
    let result = match selected_disk_path(s) {
        None => "Reveal: 未选中文件或原文件不存在".to_string(),
        Some(path) => match lap_core::reveal_path(&path) {
            Ok(()) => format!("Reveal: spawned path={}", path.display()),
            Err(error) => format!("Reveal: error={error}"),
        },
    };
    *s.external_open_status.borrow_mut() = result;
}

/// Sort the nested folder rows sibling-wise like Lap `sortFolderTree`:
/// 0 name asc, 1 name desc, 2 time asc, 3 time desc (`modified_at ?? created_at`).
fn sort_folder_rows(rows: Vec<lap_core::SidebarFolderRow>, mode: usize) -> Vec<lap_core::SidebarFolderRow> {
    if rows.len() < 2 {
        return rows;
    }
    let mut nodes: Vec<(lap_core::SidebarFolderRow, Vec<usize>)> = Vec::with_capacity(rows.len());
    let mut roots: Vec<usize> = Vec::new();
    let mut path: Vec<usize> = Vec::new();
    for row in rows {
        let depth = row.depth;
        path.truncate(depth);
        let idx = nodes.len();
        let parent = if depth == 0 { None } else { path.last().copied() };
        nodes.push((row, Vec::new()));
        if let Some(parent) = parent {
            nodes[parent].1.push(idx);
        } else {
            roots.push(idx);
        }
        path.push(idx);
    }
    fn cmp(a: &lap_core::SidebarFolderRow, b: &lap_core::SidebarFolderRow, mode: usize) -> std::cmp::Ordering {
        let by_name = || a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name));
        let t = |r: &lap_core::SidebarFolderRow| r.modified_at.or(r.created_at).unwrap_or(0);
        match mode % 4 {
            1 => by_name().reverse(),
            2 => t(a).cmp(&t(b)).then_with(by_name),
            3 => t(b).cmp(&t(a)).then_with(by_name),
            _ => by_name(),
        }
    }
    fn sort_lists(idx: usize, nodes: &mut Vec<(lap_core::SidebarFolderRow, Vec<usize>)>, mode: usize) {
        let mut children = std::mem::take(&mut nodes[idx].1);
        children.sort_by(|&a, &b| cmp(&nodes[a].0, &nodes[b].0, mode));
        for &c in &children {
            sort_lists(c, nodes, mode);
        }
        nodes[idx].1 = children;
    }
    roots.sort_by(|&a, &b| cmp(&nodes[a].0, &nodes[b].0, mode));
    for &r in &roots {
        sort_lists(r, &mut nodes, mode);
    }
    fn emit(idx: usize, nodes: &[(lap_core::SidebarFolderRow, Vec<usize>)], out: &mut Vec<lap_core::SidebarFolderRow>) {
        out.push(nodes[idx].0.clone());
        for &c in &nodes[idx].1 {
            emit(c, nodes, out);
        }
    }
    let mut out = Vec::with_capacity(nodes.len());
    for &r in &roots {
        emit(r, &nodes, &mut out);
    }
    out
}

fn settings_extra_value(s: &AppState, key: &str) -> String {
    s.settings_values.borrow().get(key).cloned().unwrap_or_else(|| {
        SETTINGS_EXTRA_DEFAULTS.iter().find(|(k, _)| *k == key).map(|(_, v)| (*v).to_string()).unwrap_or_default()
    })
}

fn settings_row_el(label: &'static str, control: El) -> El {
    row().w_full().h(36.0).px(8.0).center_y().gap(8.0)
        .child(ui_label(label, 13.0, 400.0, ui_text()))
        .child(rune::el().grow(1.0))
        .child(control)
}

fn settings_section_header(title: &'static str) -> El {
    row().w_full().h(38.0).py(6.0).center_y()
        .border_sides([0.0, 0.0, 1.0, 0.0], ui_border())
        .child(ui_label(title, 12.0, 400.0, ui_muted()))
}

fn settings_disabled_pill(key: &'static str, label: &'static str) -> El {
    row()
        .key(key)
        .role("button")
        .h(26.0)
        .px(10.0)
        .center_y()
        .radius(8.0)
        .fill(ui_side())
        .border(1.0, ui_border())
        .opacity(0.55)
        .child(ui_label(label, 11.5, 500.0, ui_muted()))
}

fn apply_settings_choice(st: &mut AppState, label: &str, key: &str, options: &[&str], next: usize) {
    st.settings_values.borrow_mut().insert(key.to_string(), next.to_string());
    if key == "theme_accent" {
        apply_theme_accent(&st.settings_values.borrow());
    }
    *st.dialog_result.borrow_mut() = format!("{label}: {} 已保存", options[next]);
    let _ = save_ui_state(st);
    if matches!(key, "raw_pair_display_source") {
        apply_filters(st);
    }
    if key == "folder_sort" {
        let rows = lap_core::sidebar_folder_rows(st.db_path.borrow().as_path(), 1, 2, 36).unwrap_or_default();
        st.folder_rows = Rc::new(sort_folder_rows(rows, next));
    }
}

fn settings_select_row(s: &AppState, label: &'static str, key: &'static str, options: &'static [&'static str], suffix: &'static str) -> El {
    let cur = settings_extra_value(s, key).parse::<usize>().unwrap_or(0).min(options.len().saturating_sub(1));
    let picker_options: Vec<(String, String)> = options.iter().enumerate().map(|(i, l)| (i.to_string(), (*l).to_string())).collect();
    settings_row_el(label, lap_select(
        format!("settings-{key}"),
        format!("{}{}", options[cur], suffix),
        cur != 0,
        picker_options,
        cur.to_string(),
        move |st: &mut AppState, id: &str| {
            if let Ok(next) = id.parse::<usize>() {
                apply_settings_choice(st, label, key, options, next.min(options.len().saturating_sub(1)));
            }
        },
    ))
}

fn settings_toggle_row(s: &AppState, label: &'static str, key: &'static str, suffix: &'static str) -> El {
    let on = settings_extra_value(s, key) == "true";
    settings_row_el(label, lap_pill(format!("settings-{key}"), format!("{}{}", if on { "开" } else { "关" }, suffix), on, move |st: &mut AppState, _| {
        let next = settings_extra_value(st, key) != "true";
        st.settings_values.borrow_mut().insert(key.to_string(), next.to_string());
        *st.dialog_result.borrow_mut() = format!("{label}: {} 已保存", if next { "开" } else { "关" });
        let _ = save_ui_state(st);
        if matches!(key, "group_raw_pairs" | "show_subfolder_files") {
            apply_filters(st);
        }
    }))
}

fn settings_tab_button(s: &AppState, idx: u8, label: &'static str) -> El {
    let active = s.settings_tab.get() == idx;
    row()
        .key(format!("settings-tab-{idx}"))
        .role("button")
        .w_full()
        .h(34.0)
        .px(12.0)
        .gap(8.0)
        .center_y()
        .radius(8.0)
        .fill(if active { ui_control() } else { rune::Color::TRANSPARENT })
        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
            st.settings_tab.set(idx);
            if idx == 6 {
                *st.official_import_info.borrow_mut() = Some(official_import_info_for(st));
            }
            let _ = save_ui_state(st);
        })
        .child(if active {
            rune::el().w(3.0).h(16.0).radius(1.5).fill(ui_accent())
        } else {
            rune::el().w(3.0).h(16.0)
        })
        .child(ui_label(label, 13.0, if active { 600.0 } else { 400.0 }, if active { ui_text() } else { ui_muted() }))
}

fn sort_name_count(items: &mut [(String, u64)], mode: usize) {
    match mode {
        1 => items.sort_by(|a, b| b.0.to_lowercase().cmp(&a.0.to_lowercase()).then_with(|| a.1.cmp(&b.1))),
        2 => items.sort_by_key(|x| x.1),
        3 => items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.to_lowercase().cmp(&b.0.to_lowercase()))),
        _ => items.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()).then_with(|| a.1.cmp(&b.1))),
    }
}

fn ellipsize_middle(input: &str, max_chars: usize) -> String {
    let chars: Vec<char> = input.chars().collect();
    if chars.len() <= max_chars {
        return input.to_string();
    }
    if max_chars <= 1 {
        return "…".to_string();
    }
    let head = max_chars / 2 - 1;
    let tail = max_chars - head - 1;
    format!(
        "{}…{}",
        chars[..head].iter().collect::<String>(),
        chars[chars.len() - tail..].iter().collect::<String>()
    )
}

fn lap_thumb_el(s: &AppState, index: usize, record_id: i64, w: f32, h: f32, fit: SurfaceFit) -> El {
    let mut e = rune::el().key(format!("file-thumb-{record_id}")).w(w).h(h).role("img").clip_rounded(if s.grid_square_corners.get() { 0.0 } else { 8.0 });
    let record = s
        .all_records
        .borrow()
        .iter()
        .find(|r| r.id == record_id)
        .cloned()
        .or_else(|| s.records.borrow().iter().find(|r| r.id == record_id).cloned());
    let mut candidate = s.thumb_paths.borrow().get(index).and_then(|path| {
        let path = path.as_ref()?;
        if path.is_file() {
            Some(path.clone())
        } else {
            let png = path.with_extension("png");
            png.is_file().then_some(png)
        }
    });
    // Fresh/migrated caches may not contain this record yet: generate it on demand once,
    // rather than rendering a blank tile forever until CLI `--thumb-maint regen` runs.
    if candidate.is_none()
        && let (Some(root), Some(rec)) = (state_cache_root(s), record.as_ref())
        && let (Some(key), Some(album_id)) = (rec.thumb_key.as_deref(), rec.album_id)
        && let Ok(target) = lap_core::thumb_cache_path(&root, &s.library_id, album_id, key, "jpg")
    {
        if target.is_file() {
            candidate = Some(target);
        } else if !s.thumb_gen_attempted.borrow().contains(&target) {
            s.thumb_gen_attempted.borrow_mut().insert(target.clone());
            let db = s.db_path.borrow().clone();
            if let Ok(Some(source)) = lap_core::original_file_path(&db, record_id) {
                let is_video = rec.file_type == Some(2);
                let ffmpeg = is_video.then(|| resource_ffmpeg(false));
                if let Ok(Some(generated)) = lap_core::ensure_thumbnail_for_file(
                    &root,
                    &s.library_id,
                    album_id,
                    key,
                    &source,
                    is_video,
                    ffmpeg.as_deref(),
                ) {
                    candidate = Some(generated);
                }
            }
        }
    }
    // Lap `thumbnailSize`: the longest side the grid asks the thumbnail cache for (256/512/1024).
    let quality_px = thumbnail_quality_px(s);
    if let Some(candidate) = candidate {
        let image = s.image_cache.file_scaled(&candidate, quality_px / 2.0, 2.0);
        return e.pixels_fit(image.pixels(), fit);
    }
    if let Some(rec) = record.as_ref()
        && rec.file_type != Some(2)
    {
        let db = s.db_path.borrow().clone();
        if let Ok(Some(source)) = lap_core::original_file_path(&db, record_id)
            && source.is_file()
        {
            let image = s.image_cache.file_scaled(&source, quality_px / 2.0, 2.0);
            let (pw, ph) = image.pixels().size();
            if pw > 0 && ph > 0 {
                return e.pixels_fit(image.pixels(), fit);
            }
        }
    }
    if !s.images.is_empty() {
        let image = &s.images[(record_id.max(0) as usize) % s.images.len()];
        return e.pixels_fit(image.pixels(), fit);
    }
    e = e.center().child(ui_label("▨", 28.0, 400.0, ui_muted()));
    e
}

/// Lap `thumbnailSize` → longest decoded side in device px (default 512). Rasters are never
/// upscaled, so 1024 only shows once the cache holds larger thumbnails.
fn thumbnail_quality_px(s: &AppState) -> f32 {
    match settings_extra_value(s, "thumbnail_quality").as_str() {
        "0" => 256.0,
        "1" => 512.0,
        _ => 1024.0,
    }
}

/// Lap `imageFitMode` `shrink`: fit the viewer box but never enlarge past actual pixels
/// (1 image px per device px, 2 device px per point); `fit` keeps the full `w`×`h` box.
fn viewer_fit_box(s: &AppState, record: &FileRecord, w: f32, h: f32) -> (f32, f32) {
    if settings_extra_value(s, "image_fit_mode") != "1" {
        return (w, h);
    }
    let (Some(nw), Some(nh)) = (record.width, record.height) else { return (w, h) };
    if nw == 0 || nh == 0 {
        return (w, h);
    }
    let scale = (w / nw as f32).min(h / nh as f32).min(0.5);
    (nw as f32 * scale, nh as f32 * scale)
}

/// OS drag-out payload for a grid tile (Lap DND drag-out): every multi-selected record when the
/// tile is part of the selection, else that record; `None` when no file resolves on disk.
fn drag_out_end(state: &mut AppState, outcome: rune::DragOutcome, _tx: &mut Tx) {
    *state.external_open_status.borrow_mut() = match outcome {
        rune::DragOutcome::Copied => "DragOut: 已复制到目标".to_string(),
        rune::DragOutcome::Moved => "DragOut: 已移动到目标".to_string(),
        rune::DragOutcome::Linked => "DragOut: 已创建替身".to_string(),
        rune::DragOutcome::Escaped => "DragOut: 已取消 (Esc)".to_string(),
        rune::DragOutcome::NotAccepted => "DragOut: 目标不接受".to_string(),
        _ => "DragOut: 已取消".to_string(),
    };
}

fn album_drag_out_item(state: &AppState, album_id: i64) -> Option<rune::DragItem> {
    let db = state.db_path.borrow().clone();
    let root = PathBuf::from(lap_core::album_root_path(&db, album_id).ok()?);
    root.is_dir().then(|| rune::DragItem::new().file(root))
}

fn folder_drag_out_item(state: &AppState, folder_id: i64) -> Option<rune::DragItem> {
    let db = state.db_path.borrow().clone();
    let path = PathBuf::from(lap_core::folder_path(&db, folder_id).ok()?);
    path.is_dir().then(|| rune::DragItem::new().file(path))
}

/// Lap `file.searchSimilar` (S): grid filtered to the selected file's near embeddings at the
/// current `similar_group_threshold`.
fn apply_similar_filter(s: &mut AppState) {
    let Some((_, file_id)) = selected_record_id(s) else { return; };
    let db = s.db_path.borrow().clone();
    let idx = settings_extra_value(s, "similar_group_threshold").parse::<usize>().unwrap_or(1).min(lap_core::SIMILAR_GROUP_THRESHOLDS.len() - 1);
    let threshold = lap_core::SIMILAR_GROUP_THRESHOLDS[idx];
    let status = match lap_core::file_embedding(&db, file_id) {
        Ok(Some(embedding)) => {
            let ids: Vec<i64> = lap_core::nearest_embeddings(&db, &embedding, 500).unwrap_or_default().into_iter()
                .filter(|(id, score)| *id != file_id && *score >= threshold).map(|(id, _)| id).collect();
            let n = ids.len();
            s.custom_filter_ids.replace(Some(ids));
            s.calendar_day.replace(None);
            s.screen_mode.set(0);
            apply_filters(s);
            format!("相似文件: {n} 个 (阈值 {threshold:.2})")
        }
        Ok(None) => "相似文件: 所选文件尚无嵌入".to_string(),
        Err(error) => format!("相似文件错误: {error}"),
    };
    *s.external_open_status.borrow_mut() = status.clone();
    *s.search_status.borrow_mut() = status;
}

/// Lap `meta.collection` (B): add the selection to the collection named in the collection filter,
/// else open the 合集 dialog.
fn add_selected_to_collection(s: &mut AppState) {
    let ids = lap_bulk_ids(s);
    if ids.is_empty() { return; }
    let db = s.db_path.borrow().clone();
    let needle = s.collection_filter_edit.text.trim().to_string();
    if needle.is_empty() {
        // Lap `AddToCollectionDialog` (DLG-06): no collection typed -> dedicated picker dialog.
        *s.dialog_result.borrow_mut() = String::new();
        s.dialog.set(20);
        return;
    }
    let mut target: Option<(i64, String)> = None;
    for line in s.sidebar.borrow().lines() {
        if let Some(rest) = line.strip_prefix("Collection [")
            && let Some((id, tail)) = rest.split_once(']')
        {
            let name = tail.split(" — ").next().unwrap_or(tail).trim().to_string();
            if let Ok(cid) = id.trim().parse::<i64>()
                && name == needle
            {
                target = Some((cid, name));
                break;
            }
        }
    }
    match target {
        Some((cid, name)) => {
            let status = match lap_core::collection_add_files(&db, cid, &ids) {
                Ok(n) => format!("已加入合集 {name}: {n} 个文件"),
                Err(error) => format!("合集错误: {error}"),
            };
            *s.external_open_status.borrow_mut() = status.clone();
            *s.search_status.borrow_mut() = status;
        }
        None => {
            *s.dialog_result.borrow_mut() = String::new();
            s.dialog.set(20);
        }
    }
}

/// Per-view sort pill for a rail header (SHELL-04): cycles `key` in the settings and persists.
fn rail_sort_pill(s: &AppState, key: &'static str, title: &'static str, options: [&'static str; 4]) -> El {
    let cur = settings_extra_value(s, key).parse::<usize>().unwrap_or(0).min(3);
    lap_pill(format!("rail-sort-{key}"), format!("↕ {title}: {}", options[cur]), cur != 0, move |st: &mut AppState, _| {
        let next = (st.settings_values.borrow().get(key).and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) + 1) % 4;
        st.settings_values.borrow_mut().insert(key.to_string(), next.to_string());
        let _ = save_ui_state(st);
    })
}

/// DLG-09: load duplicate + similar groups and open the dedup dialog.
fn open_dedup_dialog(st: &mut AppState) {
    let db = st.db_path.borrow().clone();
    *st.dedup_groups.borrow_mut() = lap_core::duplicate_groups(&db, 50).unwrap_or_default();
    *st.similar_groups.borrow_mut() = lap_core::similar_groups_list(&db, 50).unwrap_or_default();
    let summary = lap_core::scan_duplicates(&db, || false)
        .map(|o| format!("重复: {} 组 / {} 个文件", o.groups, o.duplicate_files))
        .unwrap_or_else(|e| format!("重复扫描错误: {e}"));
    *st.dialog_result.borrow_mut() = summary;
    st.dialog.set(23);
}

/// Configured library file path (None when started without `--library-file`).
fn library_file_of(st: &AppState) -> Option<PathBuf> {
    st.library_file.as_ref().clone()
}

/// Swap a library's `order` with its neighbour so the switch list keeps the chosen order.
fn swap_library_order(st: &mut AppState, id: i64, other: Option<(i64, i64)>, order: i64) {
    let Some((other_id, other_order)) = other else { return };
    if other_order == order {
        // Equal orders: give the moved entry a distinct slot first.
        if let Some(file) = library_file_of(st) {
            let _ = lap_core::LibraryStore::reorder(&file, id, order + if other_order >= order { 1 } else { -1 });
        }
    }
    *st.dialog_result.borrow_mut() = match library_file_of(st) {
        None => "未配置图库文件".to_string(),
        Some(file) => match lap_core::LibraryStore::reorder(&file, id, other_order).and_then(|_| lap_core::LibraryStore::reorder(&file, other_id, order)) {
            Ok(true) => { let _ = reload_library_entries(st); "已调整图库顺序".to_string() }
            Ok(false) => "图库不存在".to_string(),
            Err(error) => format!("图库错误: {error}"),
        },
    };
}

/// Files a refresh covers: the multi-selection, else the current record, else every visible record.
fn refresh_info_ids(s: &AppState) -> Vec<i64> {
    let mut ids = lap_bulk_ids(s);
    if ids.is_empty() {
        ids = s.records.borrow().iter().map(|r| r.id).collect();
    }
    ids
}

/// DLG-14: start the off-thread metadata refresh for [`refresh_info_ids`].
#[derive(Clone, Copy)]
enum CacheCategory {
    Thumbs,
    Previews,
}

fn cache_root_of(st: &AppState) -> PathBuf {
    state_cache_root(st).unwrap_or_else(|| std::env::temp_dir().join("lap-rune-cache"))
}

/// (files, bytes) under `root` recursively.
fn dir_file_stats(root: &std::path::Path) -> (u64, u64) {
    let (mut files, mut bytes) = (0u64, 0u64);
    if let Ok(entries) = std::fs::read_dir(root) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let (f, b) = dir_file_stats(&path);
                files += f;
                bytes += b;
            } else if let Ok(meta) = entry.metadata() {
                files += 1;
                bytes += meta.len();
            }
        }
    }
    (files, bytes)
}

fn preview_files() -> Vec<PathBuf> {
    std::env::temp_dir()
        .read_dir()
        .map(|entries| entries.flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("lap-rune-preview-"))).collect())
        .unwrap_or_default()
}

/// CACHE-05: open the cache management dialog with fresh per-category stats.
fn open_cache_dialog(st: &mut AppState) {
    let root = cache_root_of(st);
    let (tf, tb) = dir_file_stats(&root);
    let previews = preview_files();
    let pb: u64 = previews.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    let dir_thumbs = root.join("dir-thumbs");
    let (df, db) = dir_file_stats(&dir_thumbs);
    *st.cache_stats_text.borrow_mut() = format!(
        "缩略图缓存 {} · {} 个文件 · {}\n目录缩略图 {} · {} 个文件 · {}\n预览缓存（临时目录）· {} 个文件 · {}",
        root.display(),
        tf.saturating_sub(df),
        human_bytes(tb.saturating_sub(db) as i64),
        dir_thumbs.display(),
        df,
        human_bytes(db as i64),
        previews.len(),
        human_bytes(pb as i64),
    );
    st.dialog.set(25);
}

fn clear_cache_category(st: &mut AppState, category: CacheCategory) {
    let mut removed = 0usize;
    match category {
        CacheCategory::Thumbs => {
            fn remove_files(dir: &std::path::Path, removed: &mut usize) {
                if let Ok(entries) = std::fs::read_dir(dir) {
                    for entry in entries.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            remove_files(&path, removed);
                        } else if std::fs::remove_file(&path).is_ok() {
                            *removed += 1;
                        }
                    }
                }
            }
            let root = cache_root_of(st);
            if lap_core::fs_mutation_guard(&root).is_ok() {
                remove_files(&root, &mut removed);
            }
        }
        CacheCategory::Previews => {
            // App-generated temp preview files (`lap-rune-preview-*`) live in the OS temp dir, outside the
            // library sandbox, so they are removed without the library guard.
            for path in preview_files() {
                if std::fs::remove_file(&path).is_ok() {
                    removed += 1;
                }
            }
        }
    }
    *st.external_open_status.borrow_mut() = format!("缓存清理: 已删除 {removed} 个文件");
    rebuild_thumb_paths(st, None);
    open_cache_dialog(st);
}

/// CACHE-06: open the read-only diagnostics dialog (version/commit, DB health, cache, models).
fn open_diagnostics_dialog(st: &mut AppState) {
    let db = st.db_path.borrow().clone();
    let health = lap_core::database_health(&db);
    let root = cache_root_of(st);
    let (cf, cb) = dir_file_stats(&root);
    let models = lap_core::ai_model_status(&st.model_dir);
    let present = models.iter().filter(|(_, size)| size.is_some()).count();
    let text = format!(
        "版本 0.5.0-r0 · commit {} · 构建 {}\n数据库 {} · quick_check {} · user_version {} · 文件 {} · {}\n缓存 {} · {} 个文件 · {}\n模型 {}/{} 已就绪 · ffmpeg {}",
        app_commit_short(),
        if cfg!(debug_assertions) { "debug" } else { "release" },
        db.display(),
        health.as_ref().map(|h| h.quick_check.as_str()).unwrap_or("不可读"),
        health.as_ref().map(|h| h.user_version).unwrap_or(0),
        health.as_ref().map(|h| h.files).unwrap_or(0),
        human_bytes(health.as_ref().map(|h| h.bytes).unwrap_or(0) as i64),
        root.display(),
        cf,
        human_bytes(cb as i64),
        present,
        models.len(),
        if resource_ffmpeg(false).is_file() { "已就绪" } else { "缺失" },
    );
    *st.diag_text.borrow_mut() = text;
    st.dialog.set(24);
}

/// CACHE-04: generate directory thumbnails (Lap 生成目录缩略图) for the selected folder / album root.
fn start_dir_thumbs(st: &mut AppState) {
    if st.dir_thumb_job.borrow().is_some() {
        *st.external_open_status.borrow_mut() = "目录缩略图: 正在生成…".to_string();
        return;
    }
    let db = st.db_path.borrow().clone();
    let dir = match st.folder_selected.get() {
        Some(fid) => lap_core::folder_path(&db, fid).unwrap_or_default(),
        None => lap_core::album_root_path(&db, 1).unwrap_or_default(),
    };
    let output = cache_root_of(st).join("dir-thumbs");
    let (dir, output) = (PathBuf::from(dir), output);
    *st.external_open_status.borrow_mut() = "目录缩略图: 正在生成…".to_string();
    *st.dir_thumb_job.borrow_mut() = Some(std::thread::spawn(move || {
        lap_core::generate_directory_thumbnails(&dir, &output, 256, None)
    }));
}

/// SHELL-10: persisted saved smart albums (`name\trule` per line in the `saved_smart_albums`
/// setting; the settings JSON layer now escapes control characters, so tab/newline work again).
fn saved_smart_albums(s: &AppState) -> Vec<(String, String)> {
    let raw = settings_extra_value(s, "saved_smart_albums");
    let mut entries: Vec<(String, String)> = Vec::new();
    if !raw.contains('\t') && raw.contains('|') && raw.contains('=') {
        // Backward-compatible read of the temporary ASCII `name=rule|...` format.
        for line in raw.split('|') {
            if let Some((n, r)) = line.split_once('=') {
                entries.push((n.trim().to_string(), r.trim().to_string()));
            }
        }
    } else {
        for line in raw.lines() {
            if let Some((n, r)) = line.split_once('\t') {
                entries.push((n.trim().to_string(), r.trim().to_string()));
            }
        }
    }
    entries
        .into_iter()
        .filter(|(n, r)| !n.is_empty() && r.starts_with("rule:"))
        .collect()
}

fn save_smart_albums(s: &mut AppState, entries: &[(String, String)]) {
    let value = entries.iter().map(|(n, r)| format!("{n}\t{r}")).collect::<Vec<_>>().join("\n");
    s.settings_values.borrow_mut().insert("saved_smart_albums".to_string(), value);
    let _ = save_ui_state(s);
}

/// SHELL-10: save the current `rule:` search text under the typed name.
fn save_current_smart_album(st: &mut AppState) {
    let name = st.smart_album_name_edit.text.trim().to_string();
    let rule = st.search_edit.text.trim().to_string();
    if name.is_empty() || name.contains('\t') || name.contains('\n') || name.contains('\r') {
        *st.dialog_result.borrow_mut() = "智能相册错误: 名称不能为空且不能含制表符或换行".to_string();
        return;
    }
    if !rule.starts_with("rule:") {
        *st.dialog_result.borrow_mut() = format!("智能相册错误: 当前搜索不是 rule: 规则（{rule}）");
        return;
    }
    let mut entries = saved_smart_albums(st);
    if let Some(slot) = entries.iter_mut().find(|(n, _)| n == &name) {
        slot.1 = rule;
    } else {
        entries.push((name.clone(), rule));
    }
    save_smart_albums(st, &entries);
    st.smart_album_name_edit.text.clear();
    *st.dialog_result.borrow_mut() = format!("已保存智能相册「{name}」");
}

/// AI-07: job center dialog (counts + start/cancel for embed & face jobs).
fn open_ai_job_dialog(st: &mut AppState) {
    let db = st.db_path.borrow().clone();
    let (with_emb, total, faces_with, faces_total) = lap_core::embedding_counts(&db).unwrap_or((0, 0, 0, 0));
    let models = lap_core::ai_model_status(&st.model_dir);
    let present = models.iter().filter(|(_, size)| size.is_some()).count();
    let running = st.ai_job.borrow().as_ref().map(|h| h.summary()).unwrap_or_else(|| "无运行任务".to_string());
    *st.ai_stats_text.borrow_mut() = format!(
        "语义嵌入 {with_emb}/{total} 个文件 · 人脸嵌入 {faces_with}/{faces_total} 张脸\n模型 {present}/{} · ffmpeg {}\n运行中: {running}",
        models.len(),
        if resource_ffmpeg(false).is_file() { "已就绪" } else { "缺失" },
    );
    *st.dialog_result.borrow_mut() = String::new();
    st.dialog.set(26);
}

fn start_ai_job(st: &mut AppState, kind: jobs::JobKind) {
    if st.ai_job.borrow().is_some() {
        *st.dialog_result.borrow_mut() = "AI 任务错误: 已有任务在运行".to_string();
        return;
    }
    let db = st.db_path.borrow().clone();
    let items = match kind {
        jobs::JobKind::AiEmbed => lap_core::files_without_embeddings(&db, 500),
        jobs::JobKind::FaceIndex => lap_core::image_file_items(&db, 500),
    };
    let items = match items {
        Ok(v) if !v.is_empty() => v,
        Ok(_) => {
            *st.dialog_result.borrow_mut() = "没有待处理的图片文件".to_string();
            return;
        }
        Err(error) => {
            *st.dialog_result.borrow_mut() = format!("AI 任务错误: {error}");
            return;
        }
    };
    let handle = jobs::spawn(jobs::JobSpec {
        kind,
        db_path: db,
        items,
        cancel_after: None,
        vision_model: resource_models_dir().join("vision_model.onnx"),
        det_model: resource_models_dir().join("det_500m.onnx"),
        emb_model: resource_models_dir().join("w600k_mbf.onnx"),
    });
    *st.dialog_result.borrow_mut() = format!("AI 任务已启动: {}", handle.summary());
    *st.ai_job.borrow_mut() = Some(handle);
}

/// CACHE-02: cache migration dialog (preview + cancellable migrate).
fn open_cache_migration_dialog(st: &mut AppState) {
    let root = cache_root_of(st);
    if st.cache_migrate_target_edit.text.trim().is_empty() {
        st.cache_migrate_target_edit.text = format!("{}-migrated", root.display());
    }
    *st.dialog_result.borrow_mut() = String::new();
    st.dialog.set(27);
}

fn cache_migrate_paths(st: &AppState) -> (PathBuf, PathBuf) {
    let source = cache_root_of(st);
    let typed = st.cache_migrate_target_edit.text.trim().to_string();
    let target = if typed.is_empty() { PathBuf::from(format!("{}-migrated", source.display())) } else { PathBuf::from(typed) };
    (source, target)
}

fn preview_cache_migration(st: &mut AppState) {
    let (source, target) = cache_migrate_paths(st);
    if source == target || source.starts_with(&target) || target.starts_with(&source) {
        *st.dialog_result.borrow_mut() = "缓存迁移预览: 目标与源重叠，已拒绝".to_string();
        return;
    }
    let (files, bytes) = lap_core::cache_migration_count(&source);
    *st.dialog_result.borrow_mut() = format!("缓存迁移预览: {} 个文件 · {} → {}", files, human_bytes(bytes as i64), target.display());
}

fn start_cache_migration(st: &mut AppState) {
    if st.cache_migrate_job.borrow().is_some() {
        *st.dialog_result.borrow_mut() = "缓存迁移错误: 已有迁移在运行".to_string();
        return;
    }
    let (source, target) = cache_migrate_paths(st);
    st.cache_migrate_cancel.store(false, std::sync::atomic::Ordering::SeqCst);
    let cancel = st.cache_migrate_cancel.clone();
    *st.dialog_result.borrow_mut() = format!("缓存迁移已启动: {} → {}", source.display(), target.display());
    *st.cache_migrate_job.borrow_mut() = Some(std::thread::spawn(move || {
        lap_core::migrate_cache_dir(&source, &target, false, move || cancel.load(std::sync::atomic::Ordering::SeqCst))
    }));
}

fn start_refresh_info(state: &mut AppState) {
    if state.refresh_job.borrow().is_some() {
        return;
    }
    let ids = refresh_info_ids(state);
    if ids.is_empty() {
        *state.dialog_result.borrow_mut() = "没有可刷新的文件".to_string();
        return;
    }
    let db = state.db_path.borrow().clone();
    *state.dialog_result.borrow_mut() = format!("正在刷新 {} 个文件…", ids.len());
    *state.refresh_job.borrow_mut() = Some(std::thread::spawn(move || lap_core::refresh_file_info(&db, &ids)));
}

/// SEARCH-06: `rule: <cond> <cond> …` → rule conditions; anything else is a plain name search.
fn parse_rule_query(text: &str) -> (String, Option<Vec<String>>) {
    let trimmed = text.trim();
    match trimmed.strip_prefix("rule:") {
        Some(rule) => (String::new(), Some(rule.split_whitespace().map(str::to_string).collect())),
        None => (trimmed.to_lowercase(), None),
    }
}

/// SEARCH-06: map the rule conditions onto `FileFilter` (AND only); returns an optional `name~` substring.
fn apply_rule_query(s: &AppState, filter: &mut lap_core::FileFilter, conds: &[String]) -> Result<Option<String>, String> {
    let mut name_filter = None;
    for cond in conds {
        let cond = cond.as_str();
        if cond == "flag" || cond == "favorite" {
            filter.favorites_only = true;
        } else if let Some(v) = cond.strip_prefix("rating>=") {
            let n = v.parse::<i64>().map_err(|_| format!("rating 阈值无效: {v}"))?;
            filter.min_rating = Some(filter.min_rating.unwrap_or(0).max(n));
        } else if let Some(v) = cond.strip_prefix("rating=") {
            filter.min_rating = Some(v.parse::<i64>().map_err(|_| format!("rating 阈值无效: {v}"))?);
        } else if cond.starts_with("rating<=") || cond.starts_with("rating<") || cond.starts_with("rating>") {
            return Err("rating 仅支持 >= 与 =（下限）".to_string());
        } else if let Some(v) = cond.strip_prefix("type=") {
            match v {
                "image" | "images" => filter.file_kind = Some(1),
                "raw" => filter.file_kind = Some(2),
                "video" | "videos" => filter.file_kind = Some(3),
                other => return Err(format!("type 无效: {other}（image/raw/video）")),
            }
        } else if let Some(v) = cond.strip_prefix("tag=") {
            filter.tag = Some(v.to_string());
        } else if let Some(v) = cond.strip_prefix("folder=") {
            let ids: Vec<i64> = s.folder_rows.iter().filter(|r| r.name.eq_ignore_ascii_case(v)).map(|r| r.id).collect();
            if ids.is_empty() {
                return Err(format!("未找到文件夹: {v}"));
            }
            filter.folder_ids = Some(ids);
        } else if let Some(v) = cond.strip_prefix("name~") {
            name_filter = Some(v.to_string());
        } else if cond.starts_with("name=") {
            return Err("name 仅支持 name~子串".to_string());
        } else {
            return Err(format!("未知条件: {cond}"));
        }
    }
    Ok(name_filter)
}

fn drag_out_item(state: &AppState, rec_id: i64) -> Option<rune::DragItem> {
    let multi = state.multi_selected.borrow();
    let ids: Vec<i64> = if multi.contains(&rec_id) && multi.len() > 1 {
        state.records.borrow().iter().filter(|r| multi.contains(&r.id)).map(|r| r.id).collect()
    } else {
        vec![rec_id]
    };
    drop(multi);
    let db = state.db_path.borrow().clone();
    let mut item = rune::DragItem::new();
    let mut count = 0usize;
    for id in ids {
        if let Ok(Some(path)) = lap_core::original_file_path(&db, id) {
            item = item.file(path);
            count += 1;
        }
    }
    (count > 0).then_some(item)
}

/// Lap `formatCaptureSettingValue`: every number in the text is rounded to 2 decimals without
/// trailing zeros (`1/50 s` stays `1/50 s`, `f/2.80` -> `f/2.8`, `35.0 mm` -> `35 mm`).
fn format_capture_value(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = String::with_capacity(value.len());
    let mut i = 0;
    while i < bytes.len() {
        let start_num = bytes[i].is_ascii_digit() || (bytes[i] == b'-' && i + 1 < bytes.len() && bytes[i + 1].is_ascii_digit());
        if !start_num {
            out.push(value[i..].chars().next().unwrap_or_default());
            i += value[i..].chars().next().map_or(1, |c| c.len_utf8());
            continue;
        }
        let start = i;
        i += 1;
        let mut seen_dot = false;
        while i < bytes.len() && (bytes[i].is_ascii_digit() || (bytes[i] == b'.' && !seen_dot)) {
            if bytes[i] == b'.' { seen_dot = true; }
            i += 1;
        }
        let token = &value[start..i];
        match token.parse::<f64>() {
            Ok(n) if n.is_finite() => out.push_str(format!("{n:.2}").trim_end_matches('0').trim_end_matches('.')),
            _ => out.push_str(token),
        }
    }
    out
}

fn grid_gap(s: &AppState) -> f32 {
    match s.grid_spacing.get() { 0 => 6.0, 2 => 14.0, _ => 10.0 }
}

fn lap_grid_fit(s: &AppState) -> SurfaceFit {
    match s.grid_scaling.get() { 0 => SurfaceFit::Fit, 2 => SurfaceFit::Stretch, _ => SurfaceFit::Fill }
}

fn viewer_bg(s: &AppState) -> rune::Color {
    match s.view_background.get() {
        1 => rune::oklch(0.05, 0.0, 0.0),
        2 => rune::oklch(0.22, 0.0, 0.0),
        3 => rune::oklch(0.45, 0.0, 0.0),
        4 => rune::oklch(0.72, 0.0, 0.0),
        5 => rune::oklch(0.97, 0.0, 0.0),
        _ => ui_stage(),
    }
}

fn lap_grid_cols(s: &AppState) -> usize {
    let cell_w = s.grid_size.get();
    let gap = grid_gap(s);
    let info_w: f32 = if s.info_open.get() { 286.0 } else { 0.0 };
    let sidebar_w = if settings_extra_value(s, "sidebar_hidden") == "true" { 0.0 } else { 236.0 };
    let avail = (1504.0 - 48.0 - sidebar_w - info_w - 28.0).max(cell_w + gap);
    (((avail + gap) / (cell_w + gap)).floor() as usize).max(1)
}

/// Lap `grid.style`: 0 card (label row below), 1 tile (label strip overlaid), 2 justified
/// (uniform-height rows packed by aspect), 3 masonry (shortest-column packing, y-windowed).
fn grid_style(s: &AppState) -> usize {
    settings_extra_value(s, "grid_style").parse::<usize>().unwrap_or(0).min(3)
}

fn grid_cell_h(s: &AppState) -> f32 {
    match grid_style(s) {
        0 | 2 => s.grid_size.get() - 26.0,
        _ => s.grid_size.get(),
    }
}

#[derive(Clone)]
enum GridLayout {
    /// Justified: (start index, len) per row.
    Rows(Vec<(usize, usize)>),
    /// Masonry: [x, y, w, h] per record plus total content height.
    Masonry(Vec<[f32; 4]>, f32),
}

fn record_aspect(record: &FileRecord) -> f32 {
    match (record.width, record.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => (w as f32 / h as f32).clamp(0.5, 2.0),
        _ => 1.0,
    }
}

/// Layout for justified/masonry, cached per (style, size, cols, record span) so views reuse it.
fn grid_layout(s: &AppState) -> GridLayout {
    let style = grid_style(s);
    let cols = lap_grid_cols(s);
    let size = s.grid_size.get();
    let gap = grid_gap(s);
    let records = s.records.borrow();
    let total = records.len();
    let (first, last) = (records.first().map(|r| r.id), records.last().map(|r| r.id));
    let mut key = style as u64 | ((size.to_bits() as u64) << 2) | ((cols as u64) << 40) | ((total as u64) << 48);
    key ^= first.unwrap_or(0) as u64 ^ ((last.unwrap_or(0) as u64) << 16);
    drop(records);
    if let Some((cached_key, layout)) = s.grid_layout_cache.borrow().as_ref()
        && *cached_key == key
    {
        return layout.clone();
    }
    let cell_h = grid_cell_h(s);
    let layout = match style {
        2 => {
            let content_w = cols as f32 * size + (cols.saturating_sub(1)) as f32 * gap;
            let mut rows: Vec<(usize, usize)> = Vec::new();
            let mut start = 0;
            let mut row_w = 0.0;
            for (i, record) in s.records.borrow().iter().enumerate() {
                let w = (cell_h * record_aspect(record)).clamp(cell_h * 0.6, cell_h * 2.2);
                if i > start && row_w + gap + w > content_w {
                    rows.push((start, i - start));
                    start = i;
                    row_w = 0.0;
                }
                row_w += if row_w > 0.0 { gap + w } else { w };
            }
            if start < total {
                rows.push((start, total - start));
            }
            GridLayout::Rows(rows)
        }
        3 => {
            let col_w = size;
            let mut col_y = vec![0.0f32; cols.max(1)];
            let mut placed = Vec::with_capacity(total);
            for record in s.records.borrow().iter() {
                let (c, y) = col_y
                    .iter()
                    .enumerate()
                    .min_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)))
                    .map(|(c, y)| (c, *y))
                    .unwrap_or((0, 0.0));
                let h = (col_w / record_aspect(record)).clamp(col_w * 0.5, col_w * 1.5);
                placed.push([c as f32 * (col_w + gap), y, col_w, h]);
                col_y[c] = y + h + gap;
            }
            let total_h = col_y.iter().cloned().fold(0.0, f32::max) - gap;
            GridLayout::Masonry(placed, total_h.max(0.0))
        }
        _ => GridLayout::Rows(Vec::new()),
    };
    *s.grid_layout_cache.borrow_mut() = Some((key, layout.clone()));
    layout
}

/// (cols, row_stride, total_rows) for the active style; scroll math shares these with the view.
fn grid_metrics(s: &AppState) -> (usize, f32, usize) {
    let cols = lap_grid_cols(s);
    let stride = grid_cell_h(s) + grid_gap(s);
    let total = s.records.borrow().len();
    let total_rows = match grid_style(s) {
        2 => match grid_layout(s) {
            GridLayout::Rows(rows) => rows.len(),
            _ => total.div_ceil(cols),
        },
        3 => match grid_layout(s) {
            GridLayout::Masonry(_, total_h) => (total_h / stride).ceil() as usize,
            _ => total.div_ceil(cols),
        },
        _ => total.div_ceil(cols),
    };
    (cols, stride, total_rows)
}

/// One grid tile at an explicit size; card keeps the label row under the thumbnail, the other
/// styles fill the tile and overlay the label strip at the bottom.
fn lap_grid_tile_sized(s: &AppState, i: usize, cw: f32, ch: f32, style: usize) -> El {
    let tile_radius = if s.grid_square_corners.get() { 0.0 } else { 12.0 };
    let records = s.records.borrow();
    let record = &records[i];
    let selected = i == s.selected_file.get();
    let rec_rating = record.rating.unwrap_or(0).clamp(0, 5) as u8;
    let rec_fav = record.is_favorite;
    let rec_culling = record.culling_flag.unwrap_or(0).clamp(0, 2) as u8;
    let rec_id = record.id;
    let multi_on = s.multi_selected.borrow().contains(&rec_id);
    let mut tile = col()
        .key(format!("file-tile-{}", record.id))
        .size(cw, ch)
        .padding(if style == 0 { 4.0 } else { 0.0 })
        .gap(4.0)
        .radius(tile_radius)
        .clip_rounded(tile_radius)
        .fill(if multi_on { ui_control() } else { ui_tile() })
        .border(if selected || multi_on { 2.0 } else { 1.0 }, if selected || multi_on { ui_accent() } else { ui_border() })
        .on_press(move |state: &mut AppState, _tx: &mut Tx| {
            state.context_file.set(None);
            state.last_clicked.set(Some(i));
            if state.selected_file.get() == i {
                state.viewer_open.set(true);
                state.viewer_zoom.set(1.0);
                state.viewer_rotate.set(0);
                state.viewer_favorite.set(rec_fav);
                state.viewer_rating.set(rec_rating);
                state.viewer_culling.set(rec_culling);
            } else {
                state.selected_file.set(i);
            }
            state.dialog.set(0);
        })
        .on_press_with(rune::Mods::CMD, move |state: &mut AppState, _tx: &mut Tx| {
            let mut set = state.multi_selected.borrow_mut();
            if !set.remove(&rec_id) { set.insert(rec_id); }
            state.last_clicked.set(Some(i));
            state.context_file.set(None);
        })
        .on_press_with(rune::Mods::SHIFT, move |state: &mut AppState, _tx: &mut Tx| {
            let anchor = state.last_clicked.get().unwrap_or(i);
            let (lo, hi) = if anchor <= i { (anchor, i) } else { (i, anchor) };
            let ids: Vec<i64> = state.records.borrow().iter().skip(lo).take(hi.saturating_sub(lo) + 1).map(|r| r.id).collect();
            let mut set = state.multi_selected.borrow_mut();
            for id in ids { set.insert(id); }
            state.last_clicked.set(Some(i));
        })
        .on_secondary_press(move |state: &mut AppState, _press, _tx: &mut Tx| {
            state.selected_file.set(i);
            state.last_clicked.set(Some(i));
            state.context_file.set(Some(rec_id));
        })
        .on_hover_change(move |state: &mut AppState, inside: bool, tx: &mut Tx| {
            if inside {
                state.hover_file.set(Some(rec_id));
            } else if state.hover_file.get() == Some(rec_id) {
                state.hover_file.set(None);
            }
            tx.wake_after(Duration::ZERO);
        })
        .on_double_press(move |state: &mut AppState| {
            state.selected_file.set(i);
            state.viewer_open.set(true);
            state.viewer_zoom.set(1.0);
            state.viewer_rotate.set(0);
            state.viewer_favorite.set(rec_fav);
            state.viewer_rating.set(rec_rating);
            state.viewer_culling.set(rec_culling);
        })
        .drag_out(move |state: &AppState| drag_out_item(state, rec_id))
        .on_drag_end(drag_out_end);
    let (thumb_w, thumb_h) = if style == 0 { (cw - 8.0, ch - 44.0) } else { (cw, ch) };
    tile = tile.child(lap_thumb_el(s, i, record.id, thumb_w, thumb_h, lap_grid_fit(s)).on_secondary_press(move |state: &mut AppState, _press, _tx: &mut Tx| {
        state.selected_file.set(i);
        state.last_clicked.set(Some(i));
        state.context_file.set(Some(rec_id));
    }));
    let primary_mode = settings_extra_value(s, "grid_label_primary").parse::<usize>().unwrap_or(1);
    let secondary_mode = settings_extra_value(s, "grid_label_secondary").parse::<usize>().unwrap_or(2).min(2);
    let badge_mode = settings_extra_value(s, "thumbnail_badge").parse::<usize>().unwrap_or(0);
    let ext = record.name.rsplit_once('.').map(|(_, e)| e.to_ascii_uppercase()).unwrap_or_default();
    let mut meta = row().gap(4.0).center_y().px(2.0).clip_rounded(0.0);
    let badge_text = match badge_mode {
        1 if !ext.is_empty() => ext.clone(),
        2 => record.e_iso_speed.as_deref().map(|v| format!("ISO {}", format_capture_value(v))).unwrap_or_default(),
        3 => record.e_exposure_time.as_deref().map(format_capture_value).unwrap_or_default(),
        4 => {
            let f = record.e_f_number.as_deref().map(format_capture_value).unwrap_or_default();
            if f.is_empty() { String::new() } else if f.to_ascii_lowercase().starts_with("f/") { f } else { format!("f/{f}") }
        }
        5 => record.e_focal_length.as_deref().map(format_capture_value).unwrap_or_default(),
        6 => record.e_exposure_bias.as_deref().map(format_capture_value).unwrap_or_default(),
        _ => String::new(),
    };
    if !badge_text.is_empty() {
        meta = meta.child(ui_label(badge_text, 9.5, 600.0, ui_muted()));
    }
    if record.rating.unwrap_or(0) > 0 {
        meta = meta.child(ui_label(format!("★ {}", record.rating.unwrap_or(0)), 10.5, 500.0, ui_accent()));
    }
    if record.is_favorite {
        meta = meta.child(ui_label("♥", 10.5, 400.0, ui_accent()));
    }
    let primary_text = if primary_mode == 0 { String::new() } else { record.name.clone() };
    if !primary_text.is_empty() {
        meta = meta.child(ui_label(primary_text, 11.5, 500.0, ui_text()));
    }
    let secondary_text = match secondary_mode {
        2 => format!("{}×{}", record.width.unwrap_or(0), record.height.unwrap_or(0)),
        1 if primary_mode == 0 => record.name.clone(),
        _ => String::new(),
    };
    if !secondary_text.is_empty() {
        meta = meta.child(ui_label(secondary_text, 10.0, 400.0, ui_muted()));
    }
    if style == 0 {
        tile = tile.child(meta);
    } else {
        tile = tile.child(
            row()
                .absolute(0.0, (ch - 16.0).max(0.0))
                .w(cw)
                .h(16.0)
                .px(4.0)
                .fill(ui_side())
                .child(meta),
        );
    }
    tile
}

/// VIEW-12: Lap navigator visibility — Auto (zoomed in only), Always, Hide.
fn navigator_visible(s: &AppState) -> bool {
    match settings_extra_value(s, "navigator_view_mode").parse::<usize>().unwrap_or(0) {
        1 => true,
        2 => false,
        _ => s.viewer_zoom.get() > 1.01,
    }
}

/// Overview thumbnail with the zoomed viewport rectangle and the optional sharpness grid,
/// pinned to the bottom-right of the viewer stage (window content 1504×816).
fn lap_navigator(s: &AppState, index: usize, record: &FileRecord) -> El {
    let size = match settings_extra_value(s, "navigator_view_size").parse::<usize>().unwrap_or(1) {
        0 => 160.0,
        2 => 320.0,
        3 => 400.0,
        _ => 240.0,
    };
    let info_w = if s.info_open.get() { 286.0 } else { 0.0 };
    // `main_col` starts at x = 284 in window content coordinates (sidebar 236 + content inset 48).
    let x = 1504.0 - 12.0 - info_w - size - 16.0 - 284.0;
    let y = 788.0 - size - 16.0;
    let mut panel = rune::el()
        .key("viewer-navigator")
        .role("navigator")
        .absolute(x, y)
        .w(size)
        .h(size)
        .radius(8.0)
        .clip_rounded(8.0)
        .fill(viewer_bg(s))
        .border(1.0, ui_border())
        .child(lap_thumb_el(s, index, record.id, size, size, SurfaceFit::Fit).key(format!("navigator-thumb-{}", record.id)));
    if let (Some(iw), Some(ih)) = (record.width, record.height)
        && iw > 0
        && ih > 0
    {
        let scale = (size / iw as f32).min(size / ih as f32);
        let (dw, dh) = (iw as f32 * scale, ih as f32 * scale);
        let (ox, oy) = ((size - dw) / 2.0, (size - dh) / 2.0);
        let z = s.viewer_zoom.get().max(1.0);
        let (vw, vh) = (dw / z, dh / z);
        panel = panel.child(
            rune::el().key("navigator-viewport").absolute(ox + (dw - vw) / 2.0, oy + (dh - vh) / 2.0).w(vw).h(vh).border(1.0, ui_accent()),
        );
        if settings_extra_value(s, "navigator_sharpness_grid") == "true" {
            for i in 1..3 {
                let (fx, fy) = (dw * i as f32 / 3.0, dh * i as f32 / 3.0);
                panel = panel
                    .child(rune::el().key(format!("navigator-grid-v{i}")).absolute(ox + fx, oy).w(1.0).h(dh).fill(ui_accent()))
                    .child(rune::el().key(format!("navigator-grid-h{i}")).absolute(ox, oy + fy).w(dw).h(1.0).fill(ui_accent()));
            }
        }
    }
    panel
}

fn image_hdr_bits(path: &Path) -> Option<u8> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 32];
    let read = file.read(&mut header).ok()?;
    let (_, _, bits, _) = lap_core::png_header(&header[..read])?;
    (bits > 8).then_some(bits)
}

fn viewer_decode_limits() -> rune::ImageLimits {
    rune::ImageLimits::new()
        .with_max_source_side(16_384)
        .with_max_source_pixels(200_000_000)
        .with_max_source_alloc(256 * 1024 * 1024)
}

fn hdr_tone_map_pixels(path: &Path) -> Option<rune::Pixels> {
    let mut file = std::fs::File::open(path).ok()?;
    let mut header = [0u8; 32];
    let read = file.read(&mut header).ok()?;
    let (width, height, bits, _) = lap_core::png_header(&header[..read])?;
    if bits <= 8 || width == 0 || height == 0 {
        return None;
    }
    let ffmpeg = resource_ffmpeg(false);
    let output = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-i"])
        .arg(path)
        .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb48le", "pipe:1"])
        .output()
        .ok()?;
    if !output.status.success() || output.stdout.len() < 6 {
        return None;
    }
    let rgb = lap_core::tone_map_rgb48le(&output.stdout);
    let pixels = width as usize * height as usize;
    if rgb.len() != pixels * 3 {
        return None;
    }
    let mut rgba = Vec::with_capacity(pixels * 4);
    for px in rgb.as_chunks::<3>().0 {
        rgba.extend_from_slice(px);
        rgba.push(255);
    }
    Some(rune::Pixels::from_rgba(width, height, rgba))
}

/// Normalized AF area box `(x, y, width, height)` in 0..1 image coordinates.
type AfBox = (f32, f32, f32, f32);

/// Histogram from a 512px ffmpeg-scaled RGB frame. Keeps 50MP originals off the
/// CPU heap (full decode spiked RSS ~150MB) and works for GPU-only ImageCache
/// entries whose pixels are not readable on the CPU.
fn ffmpeg_histogram(path: &Path) -> Option<[u32; 16]> {
    let ffmpeg = resource_ffmpeg(false);
    let out = std::process::Command::new(&ffmpeg)
        .args(["-v", "error", "-i"])
        .arg(path)
        .args([
            "-vf",
            "scale=512:512:force_original_aspect_ratio=decrease",
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgb24",
            "pipe:1",
        ])
        .output()
        .ok()?;
    if !out.status.success() || out.stdout.is_empty() {
        return None;
    }
    Some(lap_core::luminance_histogram(&out.stdout))
}

fn record_histogram(s: &AppState, record: &FileRecord) -> [u32; 16] {
    if let Some(cached) = s.hist_cache.borrow().get(&record.id) {
        return *cached;
    }
    let db = s.db_path.borrow().clone();
    let computed = lap_core::original_file_path(&db, record.id)
        .ok()
        .flatten()
        .and_then(|path| ffmpeg_histogram(&path));
    let value = computed.unwrap_or(*s.histogram);
    s.hist_cache.borrow_mut().insert(record.id, value);
    value
}

/// MakerNote AF areas for the selected record (normalized 0..1 boxes).
/// Falls back to the startup fixture/env seam when the record has no AF tags,
/// and to an explicit no-overlay fallback otherwise.
fn record_af_areas(s: &AppState, record: &FileRecord) -> (Vec<AfBox>, String) {
    if let Some(cached) = s.af_record_cache.borrow().get(&record.id) {
        return match cached {
            Some(areas) => (areas.clone(), "exif".to_string()),
            None if &*s.af_source == "env-seam" => ((*s.af_areas).clone(), "env-seam".to_string()),
            None => (Vec::new(), "exif-none/fallback".to_string()),
        };
    }
    let db = s.db_path.borrow().clone();
    let areas: Vec<AfBox> = lap_core::original_file_path(&db, record.id)
        .ok()
        .flatten()
        .map(|path| lap_native::af_area::read_af_areas(path.to_string_lossy().as_ref()))
        .unwrap_or_default()
        .into_iter()
        .map(|area| (area.x as f32, area.y as f32, area.width as f32, area.height as f32))
        .collect();
    let stored = if areas.is_empty() { None } else { Some(areas.clone()) };
    s.af_record_cache.borrow_mut().insert(record.id, stored);
    if areas.is_empty() {
        if &*s.af_source == "env-seam" {
            ((*s.af_areas).clone(), "env-seam".to_string())
        } else {
            (Vec::new(), "exif-none/fallback".to_string())
        }
    } else {
        (areas, "exif".to_string())
    }
}

fn viewer_image_el(s: &AppState, record: &FileRecord, index: usize, w: f32, h: f32) -> (El, String) {
    let db = s.db_path.borrow().clone();
    let raw_source = settings_extra_value(s, "raw_preview_source").parse::<usize>().unwrap_or(0).min(2);
    if record.file_type == Some(3) {
        if !s.viewer_original_preview.get() || raw_source == 0 {
            return (lap_thumb_el(s, index, record.id, w, h, SurfaceFit::Fit), "缩略图(嵌入预览)".to_string());
        }
        // VIEW-13: real camera RAW (file_type 3) decodes through lap-rune's LibRaw proxy, cached per record.
        if let Ok(Some(path)) = lap_core::original_file_path(&db, record.id) {
            let mut cache = s.original_cache.borrow_mut();
            let loaded = cache.entry(record.id + 20_000_000).or_insert_with(|| {
                let bytes = lap_native::libraw::get_raw_thumbnail(
                    &path.to_string_lossy(),
                    1600,
                    lap_native::raw_display::RawDisplayOptions::rendered_bright(),
                )
                .ok()
                .flatten()?;
                let bytes: std::sync::Arc<[u8]> = bytes.into();
                Some(s.image_cache.load_scaled(bytes, 1600.0, 2.0))
            });
            if let Some(image) = loaded {
                let mut e = rune::el().w(w).h(h).role("img");
                e = e.pixels_fit(image.pixels(), SurfaceFit::Fit);
                return (e, format!("RAW 解码预览(1600px) ← {}", path.display()));
            }
        }
        return (lap_thumb_el(s, index, record.id, w, h, SurfaceFit::Fit), "缩略图(RAW解码失败)".to_string());
    }
    if !s.viewer_original_preview.get() {
        return (lap_thumb_el(s, index, record.id, w, h, SurfaceFit::Fit), "缩略图(原图预览已关闭)".to_string());
    }
    if record.file_type != Some(2)
        && let Ok(Some(path)) = lap_core::original_file_path(&db, record.id)
    {
        if let Some(bits) = image_hdr_bits(&path) {
            let mut cache = s.hdr_cache.borrow_mut();
            let loaded = cache.entry(record.id).or_insert_with(|| hdr_tone_map_pixels(&path));
            if let Some(pixels) = loaded {
                let mut e = rune::el().w(w).h(h).role("img");
                e = e.pixels_fit(pixels, SurfaceFit::Fit);
                return (e, format!("HDR {bits}-bit tone-map(原图) ← {}", path.display()));
            }
        }
        let image = s.image_cache.file_scaled_with_limits(&path, 1520.0, 2.0, viewer_decode_limits());
        let mut e = rune::el().w(w).h(h).role("img");
        e = e.pixels_fit(image.pixels(), SurfaceFit::Fit);
        let source_side = record.width.unwrap_or(0).max(record.height.unwrap_or(0));
        let px = if source_side > 0 { source_side.min(3040) } else { 3040 };
        return (e, format!("原图解码({px}px) ← {}", path.display()));
    }
    let label = if s.viewer_original_preview.get() { "缩略图(原图解码失败)" } else { "缩略图(原图预览已关闭)" }.to_string();
    (lap_thumb_el(s, index, record.id, w, h, SurfaceFit::Fit), label)
}

fn lap_sidebar_parts(line: &str) -> (&'static str, String, String) {
    if let Some(rest) = line.strip_prefix("Album [")
        && let Some((id, tail)) = rest.split_once(']')
    {
        let tail = tail.trim();
        let mut parts = tail.splitn(2, " — ");
        let name = parts.next().unwrap_or(tail).trim().to_string();
        let count = parts.next().unwrap_or("").trim().to_string();
        if !id.is_empty() {
            return ("album", name, count);
        }
    }
    if let Some(rest) = line.strip_prefix("Collection [")
        && let Some((_id, tail)) = rest.split_once(']')
    {
        let tail = tail.trim();
        let mut parts = tail.splitn(2, " — ");
        let name = parts.next().unwrap_or(tail).trim().to_string();
        let count = parts.next().unwrap_or("").trim().to_string();
        return ("collection", name, count);
    }
    (if line.contains("Person") || line.contains("Calendar") { "smart" } else { "other" }, line.to_string(), String::new())
}

fn lap_sidebar_row(index: usize, line: &str, selected_nav: usize) -> El {
    let (kind, name, count) = lap_sidebar_parts(line);
    let album_id = line.strip_prefix("Album [").and_then(|rest| rest.split(']').next()).and_then(|id| id.trim().parse::<i64>().ok());
    let selected = index == selected_nav;
    let glyph = match kind {
        "album" => "▾  ▱",
        "collection" => "◈",
        "smart" => "▸",
        _ => "·",
    };
    row()
        .key(format!("nav-{index}"))
        .role("nav-row")
        .checked(selected)
        .h(30.0)
        .px(6.0)
        .gap(6.0)
        .center_y()
        .radius(7.0)
        .fill(if selected { ui_control() } else { ui_side() })
        .hover(ui_control())
        .on_press(move |state: &mut AppState, _tx: &mut Tx| {
            state.selected_nav.set(index);
            state.folder_selected.set(None);
            apply_filters(state);
            let _ = save_ui_state(state);
        })
        .drag_out(move |state: &AppState| album_id.and_then(|id| album_drag_out_item(state, id)))
        .on_drag_end(drag_out_end)
        .child(ui_label(glyph, 10.5, 400.0, if selected { ui_accent() } else { ui_muted() }))
        .child(ui_label(name, 12.5, if selected { 600.0 } else { 400.0 }, ui_text()))
        .child(rune::el().grow(1.0))
        .child(ui_label(count, 10.5, 400.0, ui_muted()))
}

fn lap_icon_rail(s: &AppState) -> El {
    let mut rail = col()
        .key("icon-rail")
        .w(48.0)
        .h_full()
        .py(10.0)
        .gap(4.0)
        .items_center()
        .fill(ui_rail())
        .border_sides([0.0, 1.0, 0.0, 0.0], ui_border());
    let views: [(&str, &str, u8); 8] = [
        ("▦", "库", 0),
        ("▣", "相册", 7),
        ("◈", "合集", 4),
        ("▤", "日历", 1),
        ("◇", "标签", 3),
        ("◎", "人物", 2),
        ("◉", "地图", 5),
        ("◐", "相机", 8),
    ];
    for (i, (glyph, label, mode)) in views.iter().enumerate() {
        let mode = *mode;
        let active = s.screen_mode.get() == mode && s.dialog.get() == 0;
        rail = rail.child(
            rune::el()
                .key(format!("rail-{i}"))
                .role("button")
                .label(*label)
                .description_static(label)
                .size(34.0, 34.0)
                .center()
                .radius(8.0)
                .fill(if active { ui_control() } else { rune::Color::TRANSPARENT })
                .border(if active { 1.0 } else { 0.0 }, if active { ui_accent() } else { rune::Color::TRANSPARENT })
                .on_press(move |state: &mut AppState, _tx: &mut Tx| {
                    state.screen_mode.set(mode);
                    if mode == 0 || mode == 7 || mode == 8 {
                        state.custom_filter_ids.replace(None);
                        state.calendar_day.replace(None);
                        apply_filters(state);
                    }
                })
                .child(ui_label(*glyph, 16.0, 400.0, if active { ui_text() } else { ui_muted() })),
        );
    }
    rail = rail.child(rune::el().grow(1.0));
    let settings_active = s.dialog.get() == 4;
    rail = rail.child(
        rune::el()
            .key("rail-8")
            .role("button")
            .label("设置")
            .description_static("设置")
            .size(34.0, 34.0)
            .center()
            .radius(8.0)
            .fill(if settings_active { ui_control() } else { rune::Color::TRANSPARENT })
            .border(if settings_active { 1.0 } else { 0.0 }, if settings_active { ui_accent() } else { rune::Color::TRANSPARENT })
            .on_press(|state: &mut AppState, _tx: &mut Tx| {
                *state.official_import_info.borrow_mut() = Some(official_import_info_for(state));
                state.dialog.set(4);
            })
            .child(ui_label("⚙", 16.0, 400.0, if settings_active { ui_text() } else { ui_muted() })),
    );
    rail
}

fn lap_dialog_button(key: &'static str, label: &'static str, primary: bool, on: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
    rune::el()
        .key(key)
        .role("button")
        .h(32.0)
        .px(14.0)
        .center_y()
        .radius(8.0)
        .fill(if primary { ui_accent() } else { ui_control() })
        .border(1.0, if primary { ui_accent() } else { ui_border() })
        .on_press(on)
        .child(ui_label(label, 12.0, 600.0, ui_text()))
}

fn lap_dialog_disabled_button(key: &'static str, label: &'static str) -> El {
    rune::el()
        .key(key)
        .role("button")
        .h(32.0)
        .px(14.0)
        .center_y()
        .radius(8.0)
        .fill(ui_side())
        .border(1.0, ui_border())
        .opacity(0.55)
        .child(ui_label(label, 12.0, 600.0, ui_muted()))
}

fn lap_dialog(s: &AppState) -> El {
    let dlg = s.dialog.get();
    let (title, body): (&str, El) = match dlg {
        1 => (
            "导入与整理",
            col().gap(10.0)
                .child(ui_label("源文件", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.import_source_edit, TextStyle::new(12.0, 400.0)).w_full().label("源文件路径").color(ui_text()).on_edit(|st: &mut AppState| &mut st.import_source_edit)),
                )
                .child(ui_label("目标文件夹", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.import_dest_edit, TextStyle::new(12.0, 400.0)).w_full().label("目标文件夹路径").color(ui_text()).on_edit(|st: &mut AppState| &mut st.import_dest_edit)),
                )
                .child(
                    row().gap(8.0)
                        .child(lap_pill("import-copy", "复制".to_string(), !s.import_move.get(), |st: &mut AppState, _| st.import_move.set(false)))
                        .child(lap_pill("import-move", "移动".to_string(), s.import_move.get(), |st: &mut AppState, _| st.import_move.set(true)))
                        .child(lap_pill("import-conflict", format!("冲突: {}", ["跳过", "覆盖", "保留两者"][s.import_conflict.get() as usize % 3]), s.import_conflict.get() != 2, |st: &mut AppState, _| st.import_conflict.set((st.import_conflict.get() + 1) % 3))),
                ),
        ),
        2 => (
            "编辑元数据",
            col().gap(10.0)
                .child(ui_label("标题", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_title_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入标题").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_title_edit)),
                )
                .child(ui_label("作者（默认值来自搜索/元数据设置）", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_creator_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入作者").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_creator_edit)),
                )
                .child(ui_label("版权", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_copyright_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入版权").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_copyright_edit)),
                )
                .child(ui_label("拍摄时间（YYYY:MM:DD HH:MM:SS，留空保持不变）", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_taken_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入拍摄时间").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_taken_edit).key("meta-taken-input").role("dialog-field")),
                )
                .child(row().w_full().gap(8.0).center_y()
                    .child(ui_label("相机型号", 11.0, 500.0, ui_muted()))
                    .child(row().w(180.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_camera_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入相机型号").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_camera_edit).key("meta-camera-input").role("dialog-field")))
                    .child(ui_label("镜头型号", 11.0, 500.0, ui_muted()))
                    .child(row().w(200.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_lens_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入镜头型号").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_lens_edit).key("meta-lens-input").role("dialog-field")))
                )
                .child(row().w_full().gap(8.0).center_y()
                    .child(ui_label("标题行", 11.0, 500.0, ui_muted()))
                    .child(row().w(220.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[0], TextStyle::new(12.0, 400.0)).w_full().label("输入标题行").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[0]).key("meta-headline-input").role("dialog-field")))
                    .child(ui_label("备注", 11.0, 500.0, ui_muted()))
                    .child(row().w(220.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[1], TextStyle::new(12.0, 400.0)).w_full().label("输入备注").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[1]).key("meta-comments-input").role("dialog-field")))
                )
                .child(row().w_full().gap(8.0).center_y()
                    .child(ui_label("子地点", 11.0, 500.0, ui_muted()))
                    .child(row().w(140.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[2], TextStyle::new(12.0, 400.0)).w_full().label("输入子地点").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[2]).key("meta-subloc-input").role("dialog-field")))
                    .child(ui_label("城市", 11.0, 500.0, ui_muted()))
                    .child(row().w(140.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[3], TextStyle::new(12.0, 400.0)).w_full().label("输入城市").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[3]).key("meta-city-input").role("dialog-field")))
                    .child(ui_label("省份", 11.0, 500.0, ui_muted()))
                    .child(row().w(140.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[4], TextStyle::new(12.0, 400.0)).w_full().label("输入省份").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[4]).key("meta-state-input").role("dialog-field")))
                )
                .child(row().w_full().gap(8.0).center_y()
                    .child(ui_label("国家", 11.0, 500.0, ui_muted()))
                    .child(row().w(180.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[5], TextStyle::new(12.0, 400.0)).w_full().label("输入国家").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[5]).key("meta-country-input").role("dialog-field")))
                    .child(ui_label("国家代码", 11.0, 500.0, ui_muted()))
                    .child(row().w(180.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_fields_edit[6], TextStyle::new(12.0, 400.0)).w_full().label("输入国家代码").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_fields_edit[6]).key("meta-cc-input").role("dialog-field")))
                )
                .child(ui_label("描述", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.meta_description_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入描述").color(ui_text()).on_edit(|st: &mut AppState| &mut st.meta_description_edit)),
                )
                .child(
                    row().w_full().gap(8.0).center_y()
                        .child(ui_label("评分", 11.0, 500.0, ui_muted()))
                        .child(lap_pill("dialog-rating", format!("★ {}", s.meta_rating.get()), s.meta_rating.get() > 0, |st: &mut AppState, _| {
                            st.meta_rating.set((st.meta_rating.get() + 1) % 6);
                        })),
                ),
        ),
        3 => {
            let name = selected_dialog_record(s).map(|(_, n)| n).unwrap_or_else(|| "未选择文件".to_string());
            (
                "删除文件",
                col().gap(10.0)
                    .child(ui_label(format!("将删除  {name}"), 12.0, 500.0, ui_text()))
                    .child(ui_label("删除后文件将进入回收站；永久删除不可恢复。", 11.0, 400.0, ui_muted())),
            )
        }
        5 => (
            "新建合集",
            col().gap(10.0)
                .child(ui_label("合集名称", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.collection_name_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入合集名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.collection_name_edit)),
                ),
        ),
        6 => (
            "新建文件夹",
            col().gap(10.0)
                .child(ui_label("文件夹名称（创建在当前相册根目录）", 11.0, 500.0, ui_muted()))
                .child(
                    row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.new_folder_edit, TextStyle::new(12.0, 400.0)).w_full().label("输入文件夹名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.new_folder_edit)),
                ),
        ),
        7 => (
            "切换图库",
            col().gap(8.0)
                .child(ui_label(format!("已配置 {} 个图库", s.library_entries.borrow().len()), 11.0, 400.0, ui_muted()))
                .child({
                    let mut list = col().w_full().gap(4.0);
                    let entries = s.library_entries.borrow();
                    if entries.is_empty() {
                        list = list.child(ui_label("未配置图库（启动时传 --library-file）", 12.0, 400.0, ui_muted()));
                    }
                    for (idx, entry) in entries.iter().enumerate() {
                        list = list.child(
                            row().key(format!("library-entry-{idx}")).role("library-entry").w_full().h(38.0).px(10.0).gap(8.0).center_y().radius(8.0).fill(ui_tile()).border(1.0, ui_border())
                                .on_press(move |st: &mut AppState, _tx: &mut Tx| { switch_library(st, idx); st.dialog.set(0); })
                                .child(ui_label(entry.name.clone(), 12.0, 600.0, ui_text()))
                                .child(rune::el().grow(1.0))
                                .child(ui_label(entry.path.clone(), 10.5, 400.0, ui_muted())),
                        );
                    }
                    list
                })
                .child(lap_pill("library-manage", "管理图库".to_string(), false, |st: &mut AppState, _| {
                    st.lib_edit_id.set(0);
                    st.lib_name_edit.text.clear();
                    st.lib_path_edit.text.clear();
                    *st.dialog_result.borrow_mut() = String::new();
                    let _ = reload_library_entries(st);
                    st.dialog.set(22);
                })),
        ),
        4 => {
            let models = lap_core::ai_model_status(&s.model_dir);
            let present_count = models.iter().filter(|(_, size)| size.is_some()).count();
            let missing: Vec<String> = models.iter().filter(|(_, size)| size.is_none()).map(|(name, _)| name.clone()).collect();
            let db_version = lap_core::database_health(s.db_path.borrow().as_path()).map(|h| h.user_version).unwrap_or(0);
            let mut model_rows = col().w_full().gap(2.0);
            for (name, size) in &models {
                model_rows = model_rows.child(
                    row().w_full().gap(8.0).center_y()
                        .child(ui_label(name.clone(), 10.5, 400.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(ui_label(match size { Some(bytes) => format!("存在 {} B", bytes), None => "缺失".to_string() }, 10.0, 500.0, if size.is_some() { ui_muted() } else { ui_accent() })),
                );
            }
            let ai_running = s.ai_progress.borrow().as_ref().map(|p| p.lock().unwrap().running).unwrap_or(false);
            let mut download_row = row().w_full().gap(8.0).center_y();
            if s.script_mode {
                download_row = download_row.child(ui_label("headless 模式：下载按钮禁用", 10.5, 400.0, ui_muted()));
            } else {
                download_row = download_row.child(lap_pill("settings-ai-download", if ai_running { "下载中…".to_string() } else { format!("下载缺失模型 ({})", missing.len()) }, !missing.is_empty() && !ai_running, |st: &mut AppState, tx: &mut Tx| {
                    let status = lap_core::ai_model_status(&st.model_dir);
                    let missing: Vec<String> = status.iter().filter(|(_, size)| size.is_none()).map(|(name, _)| name.clone()).collect();
                    if missing.is_empty() {
                        *st.dialog_result.borrow_mut() = "全部模型已存在".to_string();
                        return;
                    }
                    let Ok(base) = std::env::var("LAP_RUNE_AI_MODEL_URL") else {
                        *st.dialog_result.borrow_mut() = format!("未配置 LAP_RUNE_AI_MODEL_URL，缺失 {} 个模型", missing.len());
                        return;
                    };
                    *st.dialog_result.borrow_mut() = format!("开始下载 {} 个模型…", missing.len());
                    st.model_status.replace("downloading".to_string());
                    start_ai_download(st, missing, base);
                    tx.wake_after(Duration::from_millis(100));
                }));
            }
            if let Some(progress) = s.ai_progress.borrow().clone() {
                let p = progress.lock().unwrap().clone();
                let known = p.total.unwrap_or(0) > 0;
                let total = p.total.unwrap_or(0).max(1);
                let pct = if known { (p.written as f64 / total as f64 * 100.0).clamp(0.0, 100.0) } else { 0.0 };
                let mut bar = row().key("settings-ai-progress-bar").role("progressbar").w_full().h(10.0).radius(5.0).fill(ui_control());
                let bar_width = if known {
                    (640.0 * pct as f32 / 100.0).max(2.0)
                } else if p.running {
                    let phase = ((p.version % 24) as f32 / 24.0 * std::f32::consts::TAU).sin() * 0.5 + 0.5;
                    160.0 + phase * 320.0
                } else { 2.0 };
                bar = bar.child(rune::el().h(10.0).w(bar_width).radius(5.0).fill(ui_accent()));
                let label = if p.running {
                    if known {
                        format!("{} ({}/{})  {:.1}/{:.1} MB  {:.0}%", p.current, p.done_models + 1, p.total_models.max(1), p.written as f64 / 1_048_576.0, p.total.unwrap_or(0) as f64 / 1_048_576.0, pct)
                    } else {
                        format!("{} ({}/{})  {:.1} MB  总大小未知", p.current, p.done_models + 1, p.total_models.max(1), p.written as f64 / 1_048_576.0)
                    }
                } else {
                    p.message.clone()
                };
                let mut prog_col = col().key("settings-ai-progress").w_full().gap(4.0)
                    .child(ui_label(label, 10.5, 500.0, ui_text()))
                    .child(bar);
                if p.running {
                    prog_col = prog_col.child(lap_pill("settings-ai-cancel", "取消".to_string(), false, move |st: &mut AppState, _| {
                        if let Some(active) = st.ai_progress.borrow().clone() {
                            let mut p = active.lock().unwrap();
                            p.cancel_requested = true;
                            p.message = "取消中…".to_string();
                            p.version += 1;
                        }
                    }));
                }
                download_row = download_row.child(ui_label(format!("{} 个模型", models.len()), 10.5, 400.0, ui_muted()));
                model_rows = model_rows.child(prog_col);
            }
            let settings_row = settings_row_el;
            let tabs = col().key("settings-tabs").w_full().gap(2.0)
                .child(settings_tab_button(s, 0, "通用"))
                .child(settings_tab_button(s, 1, "浏览"))
                .child(settings_tab_button(s, 2, "查看器"))
                .child(settings_tab_button(s, 3, "RAW"))
                .child(settings_tab_button(s, 4, "元数据"))
                .child(settings_tab_button(s, 5, "搜索"))
                .child(settings_tab_button(s, 6, "高级"))
                .child(settings_tab_button(s, 7, "快捷键"))
                .child(settings_tab_button(s, 8, "关于"));
            let mut body = col().w_full().gap(4.0);
            match s.settings_tab.get() {
                0 => {
                    body = body
                        .child(settings_section_header("语言与地区"))
                        .child(settings_select_row(s, "语言", "language", &["中文简体", "English", "日本語", "한국어", "Deutsch", "Français", "Русский", "中文繁體"], ""))
                        .child(settings_select_row(s, "日期时间格式", "date_time_format", &["跟随系统", "跟随应用语言"], ""))
                        .child(ui_label("语言/日期格式已存储；界面文案当前仍为中文，日期格式化沿用系统。", 10.0, 400.0, ui_muted()))
                        .child(settings_section_header("外观"))
                        .child(settings_row("配色模式", lap_select("settings-theme".to_string(), appearance_label(s), s.light_theme.get() || s.appearance_system.get(),
                            vec![("light".to_string(), "明亮".to_string()), ("dark".to_string(), "暗黑".to_string()), ("system".to_string(), "跟随系统".to_string())],
                            if s.appearance_system.get() { "system" } else if s.light_theme.get() { "light" } else { "dark" }.to_string(),
                            |st: &mut AppState, id: &str| {
                                let (system, light) = match id {
                                    "light" => (false, true),
                                    "dark" => (false, false),
                                    _ => (true, !system_prefers_dark()),
                                };
                                st.appearance_system.set(system);
                                st.light_theme.set(light);
                                LIGHT_THEME.store(light, std::sync::atomic::Ordering::Relaxed);
                                *st.dialog_result.borrow_mut() = format!("外观: {} 已保存", appearance_label(st));
                                let _ = save_ui_state(st);
                            })))
                        .child(settings_select_row(s, "浅色主题", "light_theme_id", &["Lap 默认"], ""))
                        .child(settings_select_row(s, "深色主题", "dark_theme_id", &["Lap 默认"], ""))
                        .child(settings_select_row(s, "自定义主题", "custom_themes", &["未编辑"], ""))
                        .child(settings_select_row(s, "主题强调色", "theme_accent", &["紫", "蓝", "绿", "橙", "红"], ""))
                        .child(ui_label("强调色实时应用并持久化（自定义配色编辑器/跟随系统外观仍未迁移）；其余为 Lap 默认亮/暗两套。", 10.0, 400.0, ui_muted()))
                        .child(settings_row("字体大小", lap_select("settings-font-scale".to_string(), ["更小", "小", "默认", "大", "更大"][[0.8f32, 0.9, 1.0, 1.1, 1.2].iter().position(|v| (*v - s.font_scale.get()).abs() < 0.01).unwrap_or(2)].to_string(), s.font_scale.get() != 1.0,
                            ["更小", "小", "默认", "大", "更大"].iter().enumerate().map(|(i, l)| (i.to_string(), (*l).to_string())).collect(),
                            [0.8f32, 0.9, 1.0, 1.1, 1.2].iter().position(|v| (*v - s.font_scale.get()).abs() < 0.01).unwrap_or(2).to_string(),
                            |st: &mut AppState, id: &str| {
                                let vals = [0.8f32, 0.9, 1.0, 1.1, 1.2];
                                let Some(&next) = id.parse::<usize>().ok().and_then(|i| vals.get(i)) else { return };
                                st.font_scale.set(next);
                                FONT_SCALE_BITS.store(next.to_bits(), std::sync::atomic::Ordering::Relaxed);
                                *st.dialog_result.borrow_mut() = format!("字体大小: {next:.1}× 已保存");
                                let _ = save_ui_state(st);
                            })))
                        .child(settings_section_header("显示"))
                        .child(settings_row("显示状态栏", lap_pill("settings-status-bar", if s.show_status_bar.get() { "开".to_string() } else { "关".to_string() }, s.show_status_bar.get(), |st: &mut AppState, _| {
                            st.show_status_bar.set(!st.show_status_bar.get());
                            *st.dialog_result.borrow_mut() = format!("状态栏: {} 已保存", if st.show_status_bar.get() { "开" } else { "关" });
                            let _ = save_ui_state(st);
                        })))
                        .child(settings_toggle_row(s, "显示工具提示", "show_tool_tip", "（已存储，提示层未接入）"))
                        .child(settings_row("状态栏字段", row().gap(6.0).center_y()
                            .child(lap_pill("settings-status-bar-fields", ["默认", "详细", "自定义"][settings_extra_value(s, "status_bar_fields").parse::<usize>().unwrap_or(0).min(2)].to_string(), settings_extra_value(s, "status_bar_fields").parse::<usize>().unwrap_or(0) != 0, |st: &mut AppState, _| {
                                let next = (st.settings_values.borrow().get("status_bar_fields").cloned().unwrap_or_else(|| "0".to_string()).parse::<usize>().unwrap_or(0) + 1) % 3;
                                st.settings_values.borrow_mut().insert("status_bar_fields".to_string(), next.to_string());
                                *st.dialog_result.borrow_mut() = format!("状态栏字段: {} 已保存", ["默认", "详细", "自定义"][next]);
                                let _ = save_ui_state(st);
                            }))
                            .child(lap_pill("settings-status-custom", "自定义字段".to_string(), false, |st: &mut AppState, _| {
                                st.settings_values.borrow_mut().insert("status_bar_fields".to_string(), "2".to_string());
                                *st.dialog_result.borrow_mut() = String::new();
                                st.dialog.set(18);
                            }))))
                        .child(settings_select_row(s, "删除行为", "file_delete_behavior", &["移到废纸篓", "永久删除"], "（对话框仍提供两种确认）"))
                        .child(settings_section_header("导航排序"))
                        .child(settings_select_row(s, "文件夹排序", "folder_sort", &["名称升序", "名称降序", "日期升序", "日期降序"], ""))
                        .child(settings_select_row(s, "日历排序", "calendar_sort", &["拍摄升序", "拍摄降序", "创建升序", "创建降序", "修改升序", "修改降序"], ""))
                        .child(settings_select_row(s, "标签排序", "tag_sort", &["名称升序", "名称降序", "数量升序", "数量降序"], ""))
                        .child(settings_select_row(s, "人物排序", "person_sort", &["名称升序", "名称降序", "数量升序", "数量降序"], ""))
                        .child(settings_select_row(s, "相机排序", "camera_sort", &["名称升序", "名称降序", "数量升序", "数量降序"], ""))
                        .child(settings_select_row(s, "地点排序", "location_sort", &["名称升序", "名称降序", "数量升序", "数量降序"], ""))
                        .child(settings_toggle_row(s, "显示子文件夹文件", "show_subfolder_files", ""));
                }
                1 => {
                    body = body
                        .child(settings_section_header("缩略图"))
                        .child(settings_select_row(s, "缩略图清晰度", "thumbnail_quality", &["低 (256 px)", "标准 (512 px)", "高 (1024 px)"], "（按此最长边解码缓存缩略图）"))
                        .child(settings_row("缩略图大小", lap_select("settings-thumb-size".to_string(), format!("{:.0} px", s.grid_size.get()), s.grid_size.get() > 210.0,
                            [150.0f32, 210.0, 270.0, 330.0].iter().enumerate().map(|(i, v)| (i.to_string(), format!("{v:.0} px"))).collect(),
                            [150.0f32, 210.0, 270.0, 330.0].iter().position(|v| (*v - s.grid_size.get()).abs() < 1.0).unwrap_or(1).to_string(),
                            |st: &mut AppState, id: &str| {
                                let sizes = [150.0f32, 210.0, 270.0, 330.0];
                                let Some(&next) = id.parse::<usize>().ok().and_then(|i| sizes.get(i)) else { return };
                                st.grid_size.set(next);
                                *st.dialog_result.borrow_mut() = format!("缩略图大小: {next:.0} px 已保存");
                                let _ = save_ui_state(st);
                            })))
                        .child(settings_row("网格间距", lap_select("settings-grid-spacing".to_string(), ["紧凑", "舒适", "宽松"][s.grid_spacing.get().clamp(0, 2) as usize].to_string(), s.grid_spacing.get() != 1,
                            ["紧凑", "舒适", "宽松"].iter().enumerate().map(|(i, l)| (i.to_string(), (*l).to_string())).collect(),
                            s.grid_spacing.get().clamp(0, 2).to_string(),
                            |st: &mut AppState, id: &str| {
                                if let Ok(v) = id.parse::<i64>() {
                                    st.grid_spacing.set(v.clamp(0, 2));
                                    *st.dialog_result.borrow_mut() = format!("网格间距: {} 已保存", ["紧凑", "舒适", "宽松"][st.grid_spacing.get().clamp(0, 2) as usize]);
                                    let _ = save_ui_state(st);
                                }
                            })))
                        .child(settings_row("缩略图缩放", lap_select("settings-grid-scaling".to_string(), ["适应整张照片", "裁剪填充", "拉伸填充"][s.grid_scaling.get().clamp(0, 2) as usize].to_string(), s.grid_scaling.get() != 1,
                            ["适应整张照片", "裁剪填充", "拉伸填充"].iter().enumerate().map(|(i, l)| (i.to_string(), (*l).to_string())).collect(),
                            s.grid_scaling.get().clamp(0, 2).to_string(),
                            |st: &mut AppState, id: &str| {
                                if let Ok(v) = id.parse::<i64>() {
                                    st.grid_scaling.set(v.clamp(0, 2));
                                    *st.dialog_result.borrow_mut() = format!("缩略图缩放: {} 已保存", ["适应整张照片", "裁剪填充", "拉伸填充"][st.grid_scaling.get().clamp(0, 2) as usize]);
                                    let _ = save_ui_state(st);
                                }
                            })))
                        .child(settings_row("缩略图圆角", lap_select("settings-grid-corners".to_string(), if s.grid_square_corners.get() { "直角".to_string() } else { "跟随主题".to_string() }, s.grid_square_corners.get(),
                            vec![("theme".to_string(), "跟随主题".to_string()), ("square".to_string(), "直角".to_string())],
                            if s.grid_square_corners.get() { "square" } else { "theme" }.to_string(),
                            |st: &mut AppState, id: &str| {
                                st.grid_square_corners.set(id == "square");
                                *st.dialog_result.borrow_mut() = format!("缩略图圆角: {} 已保存", if st.grid_square_corners.get() { "直角" } else { "跟随主题" });
                                let _ = save_ui_state(st);
                            })))
                        .child(settings_select_row(s, "网格样式", "grid_style", &["卡片", "平铺", "并排", "瀑布流"], ""))
                        .child(settings_select_row(s, "主标签", "grid_label_primary", &["无", "文件名"], ""))
                        .child(settings_select_row(s, "次标签", "grid_label_secondary", &["无", "名称", "尺寸"], ""))
                        .child(settings_select_row(s, "缩略图徽标", "thumbnail_badge", &["无", "文件格式", "ISO", "快门", "光圈", "焦距", "曝光"], "（当前仅星标/收藏徽标）"))
                        .child(settings_toggle_row(s, "悬停信息提示", "hover_info_tooltip", ""))
                        .child(settings_select_row(s, "预览位置", "preview_position", &["顶部", "底部", "左侧", "右侧"], ""))
                        .child(settings_section_header("地图"))
                        .child(settings_select_row(s, "地图提供方", "map_provider", &["全球（默认）", "中国（天地图）"], ""))
                        .child(settings_select_row(s, "地图标记大小", "map_marker_size", &["小", "中", "大", "特大"], ""))
                        .child(settings_select_row(s, "地图主题", "map_theme", &["标准", "卫星"], "（离线）"));
                }
                2 => {
                    body = body
                        .child(settings_section_header("导航"))
                        .child(settings_select_row(s, "鼠标滚轮", "mouse_wheel_mode", &["上一张/下一张照片 (Ctrl 缩放)", "放大/缩小"], ""))
                        .child(settings_row("幻灯片间隔", lap_select("settings-slideshow-interval".to_string(), format!("{} 秒", s.slideshow_interval_ms.get() / 1000), s.slideshow_interval_ms.get() != 1000,
                            [1000u64, 3000, 5000, 10000, 30000, 60000].iter().enumerate().map(|(i, v)| (i.to_string(), format!("{} 秒", v / 1000))).collect(),
                            [1000u64, 3000, 5000, 10000, 30000, 60000].iter().position(|v| *v == s.slideshow_interval_ms.get()).unwrap_or(0).to_string(),
                            |st: &mut AppState, id: &str| {
                                let values = [1000u64, 3000, 5000, 10000, 30000, 60000];
                                let Some(&next) = id.parse::<usize>().ok().and_then(|i| values.get(i)) else { return };
                                st.slideshow_interval_ms.set(next);
                                st.slideshow_next.set(0.0);
                                *st.dialog_result.borrow_mut() = format!("幻灯片间隔: {} 秒 已保存", next / 1000);
                                let _ = save_ui_state(st);
                            })))
                        .child(settings_select_row(s, "幻灯片过渡", "slideshow_transition", &["滑动", "淡入淡出", "无"], ""))
                        .child(settings_select_row(s, "图像适应", "image_fit_mode", &["适应窗口", "仅缩小"], ""))
                        .child(settings_section_header("显示"))
                        .child(settings_row("查看器背景", lap_select("settings-viewer-bg".to_string(), ["跟随主题", "黑色", "深灰色", "中灰色", "浅灰色", "白色"][s.view_background.get() as usize].to_string(), s.view_background.get() != 0,
                            ["跟随主题", "黑色", "深灰色", "中灰色", "浅灰色", "白色"].iter().enumerate().map(|(i, l)| (i.to_string(), (*l).to_string())).collect(),
                            (s.view_background.get() as usize).min(5).to_string(),
                            |st: &mut AppState, id: &str| {
                                if let Ok(v) = id.parse::<usize>() {
                                    st.view_background.set((v.min(5)) as u8);
                                    *st.dialog_result.borrow_mut() = format!("查看器背景: {} 已保存", ["跟随主题", "黑色", "深灰色", "中灰色", "浅灰色", "白色"][st.view_background.get() as usize]);
                                    let _ = save_ui_state(st);
                                }
                            })))
                        .child(settings_row("原图预览", lap_pill("settings-viewer-original", if s.viewer_original_preview.get() { "开".to_string() } else { "关".to_string() }, s.viewer_original_preview.get(), |st: &mut AppState, _| {
                            st.viewer_original_preview.set(!st.viewer_original_preview.get());
                            *st.dialog_result.borrow_mut() = format!("原图预览: {} 已保存", if st.viewer_original_preview.get() { "开" } else { "关" });
                            let _ = save_ui_state(st);
                        })))
                        .child(settings_select_row(s, "导航器显示", "navigator_view_mode", &["自动", "总是显示", "总是隐藏"], ""))
                        .child(settings_select_row(s, "导航器大小", "navigator_view_size", &["小 (160 px)", "中 (240 px)", "大 (320 px)", "特大 (400 px)"], ""))
                        .child(settings_toggle_row(s, "导航器清晰度网格", "navigator_sharpness_grid", ""))
                        .child(settings_section_header("视频"))
                        .child(settings_toggle_row(s, "自动播放视频", "auto_play_video", ""))
                        .child(settings_row("循环播放视频", lap_pill("settings-video-loop", if s.video_loop.get() { "开".to_string() } else { "关".to_string() }, s.video_loop.get(), |st: &mut AppState, _| {
                            let next = !st.video_loop.get();
                            st.video_loop.set(next);
                            if let Some(v) = &st.video { v.set_looping(next); }
                            *st.dialog_result.borrow_mut() = format!("视频循环: {} 已保存", if next { "开" } else { "关" });
                            let _ = save_ui_state(st);
                        })));
                }
                3 => {
                    body = body
                        .child(settings_section_header("配对文件"))
                        .child(settings_toggle_row(s, "分组 RAW+JPEG 配对", "group_raw_pairs", ""))
                        .child(settings_select_row(s, "分组显示源", "raw_pair_display_source", &["JPEG", "RAW"], ""))
                        .child(settings_section_header("预览源"))
                        .child(settings_select_row(s, "RAW 预览来源", "raw_preview_source", &["嵌入预览", "渲染预览", "提亮预览"], ""))
                        .child(ui_label("RAW 解码/渲染设置仅持久化；真实相机 RAW 夹具尚未入库，当前走已提取预览/代理路径。", 10.0, 400.0, ui_muted()));
                }
                4 => {
                    body = body
                        .child(settings_section_header("XMP 附属文件"))
                        .child(settings_toggle_row(s, "导入 XMP 附属文件", "import_xmp_sidecars", "（关闭后编辑元数据不预填侧车作者/版权）"))
                        .child(settings_row("XMP 自动写回", lap_pill("settings-xmp", if s.xmp_auto_writeback.get() { "开".to_string() } else { "关".to_string() }, s.xmp_auto_writeback.get(), |st: &mut AppState, _| {
                            st.xmp_auto_writeback.set(!st.xmp_auto_writeback.get());
                            *st.dialog_result.borrow_mut() = format!("XMP 自动写回: {} 已保存", if st.xmp_auto_writeback.get() { "开" } else { "关" });
                            let _ = save_ui_state(st);
                        })))
                        .child(settings_section_header("默认值"))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(ui_label("默认作者", 11.5, 400.0, ui_text()))
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_creator_edit, TextStyle::new(10.5, 400.0)).w_full().label("默认作者").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_creator_edit)))
                            .child(lap_pill("settings-creator-apply", "应用".to_string(), false, |st: &mut AppState, _| {
                                let v = st.settings_creator_edit.text.trim().to_string();
                                st.settings_values.borrow_mut().insert("default_creator".to_string(), v.clone());
                                *st.dialog_result.borrow_mut() = "默认作者已保存".to_string();
                                let _ = save_ui_state(st);
                            })))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(ui_label("默认版权", 11.5, 400.0, ui_text()))
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_copyright_edit, TextStyle::new(10.5, 400.0)).w_full().label("默认版权").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_copyright_edit)))
                            .child(lap_pill("settings-copyright-apply", "应用".to_string(), false, |st: &mut AppState, _| {
                                let v = st.settings_copyright_edit.text.trim().to_string();
                                st.settings_values.borrow_mut().insert("default_copyright".to_string(), v.clone());
                                *st.dialog_result.borrow_mut() = "默认版权已保存".to_string();
                                let _ = save_ui_state(st);
                            })))
                        .child(ui_label("默认作者/版权已持久化；元数据对话框暂未预填这些字段。", 10.0, 400.0, ui_muted()));
                }
                5 => {
                    body = body
                        .child(settings_section_header("搜索模型"))
                        .child(settings_select_row(s, "图像搜索模型", "image_search_model", &["默认（英文）", "多语言"], ""))
                        .child(ui_label(format!("多语言模型状态: {} (text_model_multilingual.onnx / tokenizer_multilingual.json)", if resource_models_dir().join("text_model_multilingual.onnx").is_file() && resource_models_dir().join("tokenizer_multilingual.json").is_file() { "已找到" } else { "未下载，语义搜索会报模型错误" }), 10.0, 400.0, ui_muted()))
                        .child(settings_select_row(s, "相似阈值", "image_search_threshold", &["严格", "聚焦", "标准", "宽松"], ""))
                        .child(settings_section_header("相似图片"))
                        .child(settings_select_row(s, "相似分组严格度", "similar_group_threshold", &["极严格", "严格", "适中", "宽松"], ""))
                        .child(settings_row_el("相似扫描（前 400 个已嵌入文件）", lap_pill("similar-scan-run", "扫描相似".to_string(), false, |st: &mut AppState, _| {
                            let db = st.db_path.borrow().clone();
                            let idx = settings_extra_value(st, "similar_group_threshold").parse::<usize>().unwrap_or(1).min(lap_core::SIMILAR_GROUP_THRESHOLDS.len() - 1);
                            let threshold = lap_core::SIMILAR_GROUP_THRESHOLDS[idx];
                            *st.dialog_result.borrow_mut() = match lap_core::group_similar_images(&db, threshold, 400, || false) {
                                Ok(outcome) => format!("相似扫描: 阈值 {:.2} · {} 组 / {} 个文件", threshold, outcome.groups, outcome.files),
                                Err(error) => format!("相似扫描错误: {error}"),
                            };
                        })))
                        .child(settings_section_header("人物搜索"))
                        .child(settings_toggle_row(s, "启用人脸识别", "face_enabled", "（检测/嵌入后端已存在）"))
                        .child(settings_select_row(s, "人脸聚类阈值", "face_cluster_threshold", &["极高 (严格)", "高", "中 (推荐)", "低 (宽松)"], ""))
                        .child(settings_row_el("重复与相似（内容哈希分组 + 相似组）", lap_pill("settings-dedup-open", "重复与相似".to_string(), false, |st: &mut AppState, _| open_dedup_dialog(st))))
                        .child(settings_section_header("智能相册（SHELL-10）：当前搜索必须是 `rule:` 规则"))
                        .child(row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                            .child(text_input(&s.smart_album_name_edit, TextStyle::new(12.0, 400.0)).w_full().label("智能相册名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.smart_album_name_edit).key("smart-album-name-input").role("dialog-field")))
                        .child(lap_pill("smart-album-save", "保存智能相册".to_string(), false, |st: &mut AppState, _| save_current_smart_album(st)))
                        .child({
                            let mut list = col().w_full().gap(4.0);
                            let entries = saved_smart_albums(s);
                            if entries.is_empty() {
                                list = list.child(ui_label("尚无智能相册", 11.0, 400.0, ui_muted()));
                            }
                            for (idx, (name, rule)) in entries.iter().enumerate() {
                                let name = name.clone();
                                let rule = rule.clone();
                                list = list.child(
                                    row().key(format!("smart-album-row-{idx}")).w_full().h(34.0).px(10.0).gap(8.0).center_y().radius(8.0).fill(ui_tile())
                                        .child(ui_label(name.clone(), 12.0, 600.0, ui_text()))
                                        .child(ui_label(rule.clone(), 10.5, 400.0, ui_muted()))
                                        .child(rune::el().grow(1.0))
                                        .child(lap_pill(format!("smart-album-apply-{idx}"), "应用".to_string(), false, {
                                            let rule = rule.clone();
                                            move |st: &mut AppState, _| {
                                                st.search_edit.text = rule.clone();
                                                st.screen_mode.set(6);
                                                st.dialog.set(0);
                                            }
                                        }))
                                        .child(lap_pill(format!("smart-album-del-{idx}"), "删除".to_string(), false, {
                                            let name = name.clone();
                                            move |st: &mut AppState, _| {
                                                let entries: Vec<(String, String)> = saved_smart_albums(st).into_iter().filter(|(n, _)| n != &name).collect();
                                                save_smart_albums(st, &entries);
                                                *st.dialog_result.borrow_mut() = format!("已删除智能相册「{name}」");
                                            }
                                        })),
                                );
                            }
                            list
                        })
                        .child(settings_row_el("AI 任务（语义嵌入 / 人脸索引后台作业）", lap_pill("settings-ai-jobs", "AI 任务".to_string(), false, |st: &mut AppState, _| open_ai_job_dialog(st))))
                        .child(settings_row_el("人脸聚类（按阈值分组已嵌入的人脸）", lap_pill("face-cluster-run", "运行聚类".to_string(), false, |st: &mut AppState, _| {
                            let db = st.db_path.borrow().clone();
                            let idx = settings_extra_value(st, "face_cluster_threshold").parse::<usize>().unwrap_or(2).min(lap_core::FACE_CLUSTER_EPSILONS.len() - 1);
                            let epsilon = lap_core::FACE_CLUSTER_EPSILONS[idx];
                            *st.dialog_result.borrow_mut() = match lap_core::cluster_face_embeddings(&db, epsilon) {
                                Ok(outcome) => format!("人脸聚类: 阈值 {:.2} · {} 组 · 分配 {} 张脸 · 共 {} 人", epsilon, outcome.clusters, outcome.assigned, outcome.persons_total),
                                Err(error) => format!("人脸聚类错误: {error}"),
                            };
                        })))
                        .child(ui_label("语义搜索按“图像搜索模型”选择英文 text_model.onnx 或多语言 text_model_multilingual.onnx/tokenizer_multilingual.json；多语言模型未随包发布，下载 UI 未接入。", 10.0, 400.0, ui_muted()));
                }
                6 => {
                    body = body
                        .child(settings_section_header("存储"))
                    .child(
                        row().w_full().gap(6.0).center_y()
                            .child(ui_label("DB 路径", 13.0, 400.0, ui_text()))
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_db_edit, TextStyle::new(10.5, 400.0)).w_full().label("数据库路径").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_db_edit)))
                            .child(lap_pill("settings-db-browse", "选择…".to_string(), false, |st: &mut AppState, tx: &mut Tx| {
                                let dir = st.db_path.borrow().parent().map(|p| p.to_path_buf());
                                tx.open_folder(FileDialogOptions { title: "选择资料库所在文件夹".to_string(), directory: dir, ..Default::default() }, |st: &mut AppState, result, _| {
                                    match result {
                                        Ok(Some(p)) => {
                                            let file_name = st.db_path.borrow().file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "default.db".to_string());
                                            st.settings_db_edit.text = p.join(file_name).to_string_lossy().into_owned();
                                            *st.dialog_result.borrow_mut() = "已选择 DB 路径，点击应用切换".to_string();
                                        }
                                        Ok(None) => {}
                                        Err(e) => *st.dialog_result.borrow_mut() = format!("无法打开目录选择: {e}"),
                                    }
                                });
                            }))
                            .child(lap_pill("settings-db-apply", "应用".to_string(), false, |st: &mut AppState, _| {
                                let value = st.settings_db_edit.text.trim().to_string();
                                *st.dialog_result.borrow_mut() = match apply_db_path_live(st, &value) {
                                    Ok(()) => format!("DB 已切换: {} · {} 个文件", st.db_path.borrow().display(), st.records.borrow().len()),
                                    Err(e) => e,
                                };
                            })),
                    )
                    .child(ui_label(format!("当前 DB  {}", s.db_path.borrow().display()), 10.0, 400.0, ui_muted()))
                    .child(
                        row().w_full().gap(6.0).center_y()
                            .child(ui_label("缓存路径", 13.0, 400.0, ui_text()))
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_cache_edit, TextStyle::new(10.5, 400.0)).w_full().label("缩略图缓存路径").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_cache_edit)))
                            .child(lap_pill("settings-cache-browse", "选择…".to_string(), false, |st: &mut AppState, tx: &mut Tx| {
                                let dir = state_cache_root(st).or_else(|| Some(rune_default_cache_dir()));
                                tx.open_folder(FileDialogOptions { title: "选择缩略图缓存文件夹".to_string(), directory: dir, ..Default::default() }, |st: &mut AppState, result, _| {
                                    match result {
                                        Ok(Some(p)) => {
                                            st.settings_cache_edit.text = p.to_string_lossy().into_owned();
                                            *st.dialog_result.borrow_mut() = "已选择缓存路径，点击应用切换".to_string();
                                        }
                                        Ok(None) => {}
                                        Err(e) => *st.dialog_result.borrow_mut() = format!("无法打开目录选择: {e}"),
                                    }
                                });
                            }))
                            .child(lap_pill("settings-cache-apply", "应用".to_string(), false, |st: &mut AppState, _| {
                                let value = st.settings_cache_edit.text.trim().to_string();
                                *st.dialog_result.borrow_mut() = match apply_cache_path_live(st, &value) {
                                    Ok(()) => format!("缓存已切换: {}", value),
                                    Err(e) => e,
                                };
                            })),
                    )
                    .child(ui_label(format!("当前缓存  {}", match state_cache_root(s) { Some(p) => p.display().to_string(), None => "未设置".to_string() }), 10.0, 400.0, ui_muted()))
                        .child(settings_section_header("资料库数据维护"))
                        .child({
                            let running = s.official_import_info.borrow().as_ref().map(|info| info.running).unwrap_or(true);
                            row().w_full().gap(8.0).center_y()
                                .child(col().gap(1.0)
                                    .child(ui_label("从 Lap 导入", 13.0, 400.0, ui_text()))
                                    .child(ui_label(if running { "官方 Lap 正在运行，退出后才能导入" } else { "拷贝官方 Lap 的资料库（需先退出官方 Lap）" }, 11.0, 400.0, ui_muted())))
                                .child(rune::el().grow(1.0))
                                .child(if running {
                                    settings_disabled_pill("settings-import-official", "导入...")
                                } else {
                                    lap_pill("settings-import-official", "导入...".to_string(), false, |st: &mut AppState, _| open_official_import_dialog(st))
                                })
                        })
                        .child(settings_section_header("地图"))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(ui_label("天地图 Token", 13.0, 400.0, ui_text()))
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_map_token_edit, TextStyle::new(10.5, 400.0)).w_full().label("天地图 Token").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_map_token_edit)))
                            .child(lap_pill("settings-map-token-apply", "应用".to_string(), false, |st: &mut AppState, _| {
                                let v = st.settings_map_token_edit.text.trim().to_string();
                                st.settings_values.borrow_mut().insert("map_token".to_string(), v);
                                *st.dialog_result.borrow_mut() = "地图 Token 已保存（瓦片联网未接入）".to_string();
                                let _ = save_ui_state(st);
                            })))
                        .child(ui_label("地图瓦片联网（全局/天地图）尚未接入；提供方/Token 仅持久化占位。", 10.0, 400.0, ui_muted()))
                        .child(settings_section_header("外部应用（打开方式）"))
                        .child(ui_label(format!("已配置: {}", {
                            let apps = settings_extra_value(s, "external_apps");
                            if apps.trim().is_empty() || apps == "0" { "无".to_string() } else { apps.replace('\n', " · ") }
                        }), 10.5, 400.0, ui_text()))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_ext_app_edit, TextStyle::new(10.5, 400.0)).w_full().label("应用路径（如 /usr/bin/true）").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_ext_app_edit)))
                            .child(lap_pill("settings-ext-app-add", "添加".to_string(), false, |st: &mut AppState, _| {
                                let v = st.settings_ext_app_edit.text.trim().to_string();
                                if v.is_empty() { *st.dialog_result.borrow_mut() = "应用路径为空".to_string(); return; }
                                let mut apps = settings_extra_value(st, "external_apps");
                                if apps == "0" { apps.clear(); }
                                if !apps.lines().any(|l| l.trim() == v) {
                                    if !apps.is_empty() { apps.push('\n'); }
                                    apps.push_str(&v);
                                }
                                st.settings_values.borrow_mut().insert("external_apps".to_string(), apps.clone());
                                *st.dialog_result.borrow_mut() = format!("外部应用已添加: {v}");
                                let _ = save_ui_state(st);
                            }))
                            .child(lap_pill("settings-ext-app-clear", "清空".to_string(), false, |st: &mut AppState, _| {
                                st.settings_values.borrow_mut().insert("external_apps".to_string(), String::new());
                                st.settings_ext_app_edit.text.clear();
                                *st.dialog_result.borrow_mut() = "外部应用列表已清空".to_string();
                                let _ = save_ui_state(st);
                            })))
                        .child(ui_label("打开方式使用列表首个应用（或 LAP_RUNE_OPEN_PROGRAM 覆盖）。", 10.0, 400.0, ui_muted()))
                        .child(settings_section_header("缩略图缓存维护"))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(lap_pill("settings-cache-clean", "清理未使用缓存".to_string(), false, |st: &mut AppState, _| {
                                st.dialog.set(16);
                            }))
                            .child(lap_pill("settings-refresh-info", "刷新文件信息".to_string(), false, |st: &mut AppState, _| {
                                st.multi_selected.borrow_mut().clear();
                                *st.dialog_result.borrow_mut() = String::new();
                                st.dialog.set(21);
                            }))
                            .child(lap_pill("settings-cache-manage", "缓存管理".to_string(), false, |st: &mut AppState, _| open_cache_dialog(st)))
                            .child(lap_pill("settings-diagnostics", "诊断".to_string(), false, |st: &mut AppState, _| open_diagnostics_dialog(st)))
                            .child(lap_pill("settings-cache-migrate", "缓存迁移".to_string(), false, |st: &mut AppState, _| open_cache_migration_dialog(st))))
                        .child(settings_section_header("目录缩略图（Lap 生成目录缩略图：选中文件夹或相册根，输出到缓存 dir-thumbs，256 px）"))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(lap_pill("settings-dir-thumbs", "生成目录缩略图".to_string(), false, |st: &mut AppState, tx: &mut Tx| {
                                start_dir_thumbs(st);
                                tx.wake_after(Duration::from_millis(300));
                            })))
                        .child(settings_section_header("数据备份 / 恢复（目录操作，沙箱内执行）"))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_backup_edit, TextStyle::new(10.5, 400.0)).w_full().label("备份目录").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_backup_edit)))
                            .child(lap_pill("settings-backup-run", "备份".to_string(), false, |st: &mut AppState, _| {
                                let dest = std::path::PathBuf::from(st.settings_backup_edit.text.trim());
                                let db = st.db_path.borrow().clone();
                                let cache = state_cache_root(st).unwrap_or_default();
                                *st.dialog_result.borrow_mut() = match lap_core::backup_library(&db, &cache, &dest) {
                                    Ok(s) => format!("备份完成: db={} bytes cache_files={} cache_bytes={} -> {}", s.db_bytes, s.cache_files, s.cache_bytes, dest.display()),
                                    Err(e) => format!("备份错误: {e}"),
                                };
                            })))
                        .child(row().w_full().gap(6.0).center_y()
                            .child(row().h(30.0).grow(1.0).px(8.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.settings_restore_edit, TextStyle::new(10.5, 400.0)).w_full().label("恢复备份目录").color(ui_text()).on_edit(|st: &mut AppState| &mut st.settings_restore_edit)))
                            .child(lap_pill("settings-restore-run", "恢复".to_string(), false, |st: &mut AppState, _| {
                                let backup = std::path::PathBuf::from(st.settings_restore_edit.text.trim());
                                let dest_db = std::path::PathBuf::from("/tmp/lap-rune-restore/library.db");
                                let dest_thumbs = std::path::PathBuf::from("/tmp/lap-rune-restore/thumbs");
                                *st.dialog_result.borrow_mut() = match lap_core::restore_library(&backup, &dest_db, &dest_thumbs) {
                                    Ok(s) => {
                                        st.settings_db_edit.text = dest_db.display().to_string();
                                        st.settings_cache_edit.text = dest_thumbs.display().to_string();
                                        format!("恢复完成: db={} bytes cache_files={} cache_bytes={} -> /tmp/lap-rune-restore", s.db_bytes, s.cache_files, s.cache_bytes)
                                    }
                                    Err(e) => format!("恢复错误: {e}"),
                                };
                            })))
                        .child(ui_label("备份/恢复结果记录在对话框；恢复后需点击 DB/缓存路径应用切换。清理/重建/缩略图 regenerate 仍通过工具条或 CLI。", 10.0, 400.0, ui_muted()))
                        .child(settings_toggle_row(s, "调试模式", "debug_mode", "（诊断 UI 未接入）"))
                        .child(settings_section_header("AI 模型"))
                        .child(ui_label(format!("已存在 {present_count}/{}，缺失 {}", models.len(), missing.len()), 11.0, 500.0, ui_text()))
                        .child(model_rows)
                        .child(download_row);
                }
                7 => {
                    body = body
                        .child(settings_section_header("全局"))
                        .child(ui_label("⌘B 切换侧栏 · ⌘, 设置 · ⌘/ 搜索 · ⌘= / ⌘- 字号 · ⌘0 字号重置", 10.5, 400.0, ui_text()))
                        .child(settings_section_header("图像浏览"))
                        .child(ui_label("⌘+ / ⌘- 缩略图缩放 · ←/→ 上一张/下一张 · Home/End 首尾 · PageUp/PageDown 翻页", 10.5, 400.0, ui_text()))
                        .child(ui_label("Space 快速预览 · ⇧⌘E 外部应用 · ⌘E 外部编辑器 · I 信息 · ⌃⌘F 全屏", 10.5, 400.0, ui_text()))
                        .child(settings_section_header("查看器"))
                        .child(ui_label("⌘+ / ⌘- 缩放 · ⌘0 适应 · ⌘] / ⌘[ 旋转 · Space 播放/暂停 · . / , 步进", 10.5, 400.0, ui_text()))
                        .child(ui_label("R / ⇧R 旋转 · Z 适应 · ⇧B 背景循环 · Y 原始预览循环（⌥ 组合键未接线）", 10.5, 400.0, ui_text()))
                        .child(settings_section_header("文件操作"))
                        .child(ui_label("Enter/F2 重命名 · ⇧⌘M 移动 · ⌘C/⌘V 复制粘贴 · ⌥⌘C 复制路径 · ⌘A 全选 · ⌘D 取消选择 · ⌘I 反选", 10.5, 400.0, ui_text()))
                        .child(ui_label("⌘⌫ / Delete 移到回收站 · ⇧⌫ 永久删除 · ⌘R 在 Finder 中显示 · ⇧⌘R 刷新信息", 10.5, 400.0, ui_text()))
                        .child(settings_section_header("元数据"))
                        .child(ui_label("F 收藏 · 0–5 评分 · P 留用 · X 拒绝 · U 未审 · T 标签 · M 编辑元数据", 10.5, 400.0, ui_text()))
                        .child(ui_label("↑/↓ 相反方向快捷键省略；完整默认键位以 Lap shortcuts.ts 为准（本页仅展示参考）。", 10.5, 400.0, ui_muted()));
                }
                _ => {
                    body = body
                        .child(ui_label("Lap Rune", 16.0, 700.0, ui_text()))
                        .child(ui_label(format!("版本 0.5.0-r0 · commit {}", app_commit_short()), 11.0, 500.0, ui_text()))
                        .child(ui_label(format!("模型 {present_count}/{} · DB user_version {}", models.len(), db_version), 10.5, 400.0, ui_muted()))
                        .child(ui_label("更新：R6 前禁用（无上游 updater endpoint / 签名）", 10.5, 400.0, ui_muted()))
                        .child(row().gap(8.0)
                            .child(lap_pill("about-repo", "仓库".to_string(), false, |st: &mut AppState, _| {
                                let program = std::env::var("LAP_RUNE_OPEN_PROGRAM").unwrap_or_else(|_| "open".to_string());
                                *st.external_open_status.borrow_mut() = match lap_core::spawn_external_open(&program, Path::new("https://github.com/kamasylvia/lap-rune")) {
                                    Ok(()) => format!("链接已打开: https://github.com/kamasylvia/lap-rune ({program})"),
                                    Err(e) => format!("链接错误: {e}"),
                                };
                            }))
                            .child(lap_pill("about-issues", "Issues".to_string(), false, |st: &mut AppState, _| {
                                let program = std::env::var("LAP_RUNE_OPEN_PROGRAM").unwrap_or_else(|_| "open".to_string());
                                *st.external_open_status.borrow_mut() = match lap_core::spawn_external_open(&program, Path::new("https://github.com/kamasylvia/lap-rune/issues")) {
                                    Ok(()) => format!("链接已打开: https://github.com/kamasylvia/lap-rune/issues ({program})"),
                                    Err(e) => format!("链接错误: {e}"),
                                };
                            }))
                            .child(lap_pill("about-privacy", "Privacy".to_string(), false, |st: &mut AppState, _| {
                                let program = std::env::var("LAP_RUNE_OPEN_PROGRAM").unwrap_or_else(|_| "open".to_string());
                                *st.external_open_status.borrow_mut() = match lap_core::spawn_external_open(&program, Path::new("https://github.com/kamasylvia/lap-rune/blob/main/PRIVACY.md")) {
                                    Ok(()) => format!("链接已打开: https://github.com/kamasylvia/lap-rune/blob/main/PRIVACY.md ({program})"),
                                    Err(e) => format!("链接错误: {e}"),
                                };
                            })))
                        .child(row().gap(8.0)
                            .child(lap_pill("about-license", "许可 GPL-3.0".to_string(), false, |st: &mut AppState, _| {
                                let program = std::env::var("LAP_RUNE_OPEN_PROGRAM").unwrap_or_else(|_| "open".to_string());
                                *st.external_open_status.borrow_mut() = match lap_core::spawn_external_open(&program, Path::new("https://github.com/kamasylvia/lap-rune/blob/main/LICENSE")) {
                                    Ok(()) => format!("链接已打开: https://github.com/kamasylvia/lap-rune/blob/main/LICENSE ({program})"),
                                    Err(e) => format!("链接错误: {e}"),
                                };
                            })))
                        .child(ui_label(format!("链接状态: {}", s.external_open_status.borrow()), 10.0, 400.0, ui_muted()))
                        .child(ui_label(format!("许可: GPL-3.0 · 构建配置: {}（构建时间戳未写入，commit 见上）", if cfg!(debug_assertions) { "debug" } else { "release" }), 10.5, 400.0, ui_muted()));
                }
            }
            let layout = row().key("settings-layout").w_full().grow(1.0).gap(0.0)
                .child(row().w(168.0).h_full().px(4.0).py(4.0).child(col().key("settings-sidebar").w_full().h_full().px(8.0).py(8.0).gap(2.0).radius(12.0).fill(ui_tile()).child(tabs)))
                .child(col().key("settings-body-scroll").grow(1.0).h_full().px(16.0).py(6.0).scroll(ScrollSpec { stick_bottom: false })
                    .child(col().key("dialog-body").w_full().gap(4.0).child(body)));
            ("设置", layout)
        }
        18 => {
            let mut list = col().w_full().gap(6.0);
            for (key, label) in STATUS_FIELD_KEYS {
                let on = status_field_enabled(s, key);
                list = list.child(
                    row().key(format!("status-field-{key}")).w_full().h(30.0).px(8.0).center_y().radius(8.0).fill(ui_control())
                        .child(ui_label(label, 11.5, 400.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(lap_pill(format!("status-field-toggle-{key}"), if on { "显示".to_string() } else { "隐藏".to_string() }, on, move |st: &mut AppState, _| {
                            set_status_field(st, key, !status_field_enabled(st, key));
                            *st.dialog_result.borrow_mut() = format!("状态栏字段: {label} {}", if status_field_enabled(st, key) { "显示" } else { "隐藏" });
                            let _ = save_ui_state(st);
                        })),
                );
            }
            (
                "状态栏字段",
                col().gap(10.0)
                    .child(ui_label("选择状态栏右侧显示的字段（按列表顺序拼接）", 11.0, 500.0, ui_muted()))
                    .child(list)
                    .child(row().gap(8.0)
                        .child(lap_pill("status-field-defaults", "恢复默认（名称、文件夹、尺寸）".to_string(), false, |st: &mut AppState, _| {
                            st.settings_values.borrow_mut().insert("status_bar_custom".to_string(), "name,folder,dimension".to_string());
                            *st.dialog_result.borrow_mut() = "状态栏字段: 已恢复默认".to_string();
                            let _ = save_ui_state(st);
                        }))),
            )
        }
        20 => {
            let ids = lap_bulk_ids(s);
            let db = s.db_path.borrow().clone();
            let selected_in: std::collections::HashMap<i64, u64> =
                lap_core::collection_selection_counts(&db, &ids).unwrap_or_default().into_iter().collect();
            let mut list = col().w_full().gap(4.0);
            let collections = lap_core::collection_counts(&db).unwrap_or_default();
            if collections.is_empty() {
                list = list.child(ui_label("还没有合集：输入名称后点「新建并添加」。", 11.5, 400.0, ui_muted()));
            }
            for (cid, name, count) in collections {
                let inside = selected_in.get(&cid).copied().unwrap_or(0);
                let label: &'static str = if inside == 0 { "添加" } else if inside == ids.len() as u64 { "移除" } else { "补齐" };
                list = list.child(
                    row().key(format!("collection-row-{cid}")).w_full().h(30.0).px(8.0).center_y().gap(8.0).radius(8.0).fill(ui_control())
                        .child(ui_label(format!("{name} · {count} 个文件{}", if inside > 0 { format!(" · 已含 {inside}") } else { String::new() }), 11.5, 400.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(lap_pill(format!("collection-toggle-{cid}"), label.to_string(), inside > 0, move |st: &mut AppState, _| {
                            let ids = lap_bulk_ids(st);
                            let db = st.db_path.borrow().clone();
                            let removing = label == "移除";
                            let result = if removing { lap_core::collection_remove_files(&db, cid, &ids) } else { lap_core::collection_add_files(&db, cid, &ids) };
                            *st.dialog_result.borrow_mut() = match result {
                                Ok(n) => format!("{}「{name}」: {n} 个文件", if removing { "已移出" } else { "已加入" }),
                                Err(error) => format!("合集错误: {error}"),
                            };
                        })),
                );
            }
            (
                "添加到合集",
                col().gap(10.0)
                    .child(ui_label(format!("已选 {} 个文件（多选 ⌘A / ⇧点选；未多选时为当前文件）", ids.len()), 11.0, 500.0, ui_muted()))
                    .child(list)
                    .child(ui_label("新合集", 11.0, 500.0, ui_muted()))
                    .child(
                        row().w_full().gap(8.0).center_y()
                            .child(row().grow(1.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                                .child(text_input(&s.collection_name_edit, TextStyle::new(12.0, 400.0)).w_full().label("新合集名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.collection_name_edit).key("collection-name-input").role("dialog-field")))
                            .child(lap_pill("collection-create-add", "新建并添加".to_string(), false, |st: &mut AppState, _| {
                                let name = st.collection_name_edit.text.trim().to_string();
                                let ids = lap_bulk_ids(st);
                                let db = st.db_path.borrow().clone();
                                *st.dialog_result.borrow_mut() = if name.is_empty() {
                                    "请输入合集名称".to_string()
                                } else {
                                    match lap_core::collection_create(&db, &name).and_then(|cid| lap_core::collection_add_files(&db, cid, &ids).map(|n| (cid, n))) {
                                        Ok((cid, n)) => format!("已新建合集「{name}」(id={cid}) 并加入 {n} 个文件"),
                                        Err(error) => format!("合集错误: {error}"),
                                    }
                                };
                            })),
                    ),
            )
        }
        21 => {
            let ids = refresh_info_ids(s);
            (
                "刷新文件信息",
                col().gap(10.0)
                    .child(ui_label("重新读取磁盘上的文件元数据（大小、修改时间、尺寸、EXIF 相机/日期、侧车评分）并更新数据库；磁盘上已不存在的文件只计数，不删除。", 11.5, 400.0, ui_text()))
                    .child(ui_label(format!("范围：{} 个文件（多选或当前文件；无选择时为当前列表全部）", ids.len()), 11.0, 500.0, ui_muted()))
                    .child(ui_label(if s.refresh_job.borrow().is_some() { "正在刷新…" } else { "" }, 11.0, 400.0, ui_muted())),
            )
        }
        24 => (
            "诊断",
            col().gap(8.0)
                .child(ui_label("只读诊断（Lap 诊断页）", 11.0, 400.0, ui_muted()))
                .child(col().w_full().gap(4.0).px(10.0).py(8.0).radius(8.0).fill(ui_control()).border(1.0, ui_border())
                    .child(ui_label(s.diag_text.borrow().clone(), 11.0, 400.0, ui_text())))
                .child(lap_pill("diag-copy", "复制诊断信息".to_string(), false, |st: &mut AppState, tx: &mut Tx| {
                    tx.copy(st.diag_text.borrow().clone());
                    *st.dialog_result.borrow_mut() = "诊断信息已复制".to_string();
                })),
        ),
        25 => (
            "缓存管理",
            col().gap(8.0)
                .child(ui_label("按类别查看并清理缓存；清理后网格缩略图按需重新生成。", 11.0, 400.0, ui_muted()))
                .child(col().w_full().gap(4.0).px(10.0).py(8.0).radius(8.0).fill(ui_control()).border(1.0, ui_border())
                    .child(ui_label(s.cache_stats_text.borrow().clone(), 11.0, 400.0, ui_text())))
                .child(row().w_full().gap(6.0).center_y()
                    .child(lap_pill("cache-clear-thumbs", "清理缩略图缓存".to_string(), false, |st: &mut AppState, _| clear_cache_category(st, CacheCategory::Thumbs)))
                    .child(lap_pill("cache-clear-previews", "清理预览缓存".to_string(), false, |st: &mut AppState, _| clear_cache_category(st, CacheCategory::Previews))))
                .child(lap_pill("cache-refresh-stats", "刷新统计".to_string(), false, |st: &mut AppState, _| open_cache_dialog(st))),
        ),
        26 => (
            "AI 任务",
            col().gap(8.0)
                .child(ui_label("后台作业中心（Lap AI 索引）：语义嵌入 / 人脸检测，可取消", 11.0, 400.0, ui_muted()))
                .child(row().w_full().h(96.0).px(10.0).py(8.0).radius(8.0).fill(ui_control()).border(1.0, ui_border())
                    .child(ui_label(s.ai_stats_text.borrow().clone(), 11.0, 400.0, ui_text())))
                .child(row().w_full().gap(8.0).center_y()
                    .child(lap_pill("ai-job-embed", "开始语义嵌入".to_string(), false, |st: &mut AppState, _| start_ai_job(st, jobs::JobKind::AiEmbed)))
                    .child(lap_pill("ai-job-face", "开始人脸索引".to_string(), false, |st: &mut AppState, _| start_ai_job(st, jobs::JobKind::FaceIndex)))
                    .child(lap_pill("ai-job-cancel", "取消任务".to_string(), false, |st: &mut AppState, _| {
                        if let Some(h) = st.ai_job.borrow().as_ref() { h.cancel(); }
                        *st.dialog_result.borrow_mut() = "AI 任务: 已请求取消".to_string();
                    }))),
        ),
        27 => (
            "缓存迁移",
            col().gap(8.0)
                .child(ui_label(format!("源缓存: {}", cache_root_of(s).display()), 11.0, 400.0, ui_muted()))
                .child(ui_label("目标路径（留空则使用 <源>-migrated）", 11.0, 400.0, ui_muted()))
                .child(row().w_full().h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                    .child(text_input(&s.cache_migrate_target_edit, TextStyle::new(12.0, 400.0)).w_full().label("迁移目标路径").color(ui_text()).on_edit(|st: &mut AppState| &mut st.cache_migrate_target_edit).key("cache-migrate-target").role("dialog-field")))
                .child(row().w_full().gap(8.0).center_y()
                    .child(lap_pill("cache-migrate-preview", "预览".to_string(), false, |st: &mut AppState, _| preview_cache_migration(st)))
                    .child(lap_pill("cache-migrate-start", "开始迁移".to_string(), false, |st: &mut AppState, tx: &mut Tx| { start_cache_migration(st); tx.wake_after(Duration::from_millis(300)); }))
                    .child(lap_pill("cache-migrate-cancel", "取消迁移".to_string(), false, |st: &mut AppState, _| {
                        st.cache_migrate_cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                        *st.dialog_result.borrow_mut() = "缓存迁移: 已请求取消".to_string();
                    }))),
        ),
        23 => {
            let groups = s.dedup_groups.borrow().clone();
            let similar = s.similar_groups.borrow().clone();
            let mut list = col().w_full().gap(4.0);
            if groups.is_empty() {
                list = list.child(ui_label("没有重复内容的文件组（按存储的内容哈希分组）。", 11.5, 400.0, ui_muted()));
            }
            for (idx, group) in groups.iter().enumerate() {
                let names: Vec<String> = group.files.iter().map(|(_, n, _)| n.clone()).collect();
                let total: i64 = group.files.iter().map(|(_, _, sz)| *sz).sum();
                let members: Vec<i64> = group.files.iter().map(|(id, _, _)| *id).collect();
                list = list.child(
                    row().key(format!("dedup-group-{idx}")).w_full().min_h(34.0).px(8.0).gap(6.0).center_y().radius(8.0).fill(ui_control())
                        .child(col().grow(1.0).gap(2.0)
                            .child(ui_label(format!("{}  ·  {} 个文件 · {}", names.join(", "), members.len(), human_bytes(total)), 11.5, 500.0, ui_text()))
                            .child(ui_label(format!("哈希 {}", &group.key[..group.key.len().min(16)]), 10.0, 400.0, ui_muted())))
                        .child(lap_pill(format!("dedup-select-{idx}"), "选中重复项".to_string(), false, {
                            let members = members.clone();
                            move |st: &mut AppState, _| {
                            let extras: std::collections::HashSet<i64> = members.iter().skip(1).copied().collect();
                            *st.multi_selected.borrow_mut() = extras;
                            *st.search_status.borrow_mut() = format!("已选 {} 个重复项（保留每组的第一个）", members.len().saturating_sub(1));
                            st.dialog.set(0);
                            }
                        }))
                        .child(lap_pill(format!("dedup-delete-{idx}"), "删除重复项".to_string(), false, {
                            let members = members.clone();
                            move |st: &mut AppState, _| {
                                let extras: Vec<i64> = members.iter().skip(1).copied().collect();
                                *st.multi_selected.borrow_mut() = extras.into_iter().collect();
                                st.dialog_permanent_armed.set(false);
                                st.dialog.set(3);
                            }
                        }))
                        .child(lap_pill(format!("dedup-show-{idx}"), "显示".to_string(), false, move |st: &mut AppState, _| {
                            st.custom_filter_ids.replace(Some(members.clone()));
                            st.calendar_day.replace(None);
                            st.dialog.set(0);
                            apply_filters(st);
                        })),
                );
            }
            list = list.child(ui_label(format!("相似照片组  {}", similar.len()), 11.0, 700.0, ui_muted()));
            if similar.is_empty() {
                list = list.child(ui_label("尚未生成相似组：在「搜索」设置里点「扫描相似」。", 11.5, 400.0, ui_muted()));
            }
            for (idx, g) in similar.iter().take(30).enumerate() {
                let gid = g.group_id;
                list = list.child(
                    row().key(format!("similar-group-{idx}")).w_full().h(28.0).px(8.0).gap(6.0).center_y().radius(8.0)
                        .child(ui_label(format!("{}  ·  {} 个文件", if g.representative.is_empty() { format!("#{gid}") } else { g.representative.clone() }, g.count), 11.5, 400.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(lap_pill(format!("similar-show-{idx}"), "显示".to_string(), false, move |st: &mut AppState, _| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::similarity_group_file_ids(&db, gid) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.dialog.set(0);
                                apply_filters(st);
                            }
                        })),
                );
            }
            (
                "重复与相似",
                col().gap(10.0)
                    .child(ui_label("按存储的内容哈希分组；「选中重复项」选中每组除第一个之外的文件，关闭后可用删除键处理。", 11.0, 400.0, ui_muted()))
                    .child(col().w_full().h(300.0).gap(4.0).scroll(ScrollSpec { stick_bottom: false }).child(list)),
            )
        }
        22 => {
            let entries = s.library_entries.borrow().clone();
            let has_file = s.library_file.as_ref().is_some();
            let mut list = col().w_full().gap(4.0);
            if !has_file {
                list = list.child(ui_label("未配置图库文件（启动时传 --library-file），无法管理。", 11.5, 400.0, ui_muted()));
            } else if entries.is_empty() {
                list = list.child(ui_label("还没有图库：填写名称与路径后点「添加」。", 11.5, 400.0, ui_muted()));
            }
            for (idx, entry) in entries.iter().enumerate() {
                let id = entry.id;
                let order = entry.order;
                let prev = idx.checked_sub(1).map(|i| entries[i].clone());
                let next = entries.get(idx + 1).cloned();
                let hidden = entry.hidden;
                let (name, path) = (entry.name.clone(), entry.path.clone());
                list = list.child(
                    row().key(format!("lib-row-{id}")).w_full().min_h(34.0).px(8.0).gap(6.0).center_y().radius(8.0).fill(ui_control())
                        .child(col().grow(1.0).gap(2.0)
                            .child(ui_label(format!("{}{}", name, if hidden { "  （已隐藏）" } else { "" }), 12.0, 600.0, ui_text()))
                            .child(ui_label(path.clone(), 10.0, 400.0, ui_muted())))
                        .child(lap_pill(format!("lib-up-{id}"), "↑".to_string(), false, move |st: &mut AppState, _| {
                            swap_library_order(st, id, prev.as_ref().map(|p| (p.id, p.order)), order);
                        }))
                        .child(lap_pill(format!("lib-down-{id}"), "↓".to_string(), false, move |st: &mut AppState, _| {
                            swap_library_order(st, id, next.as_ref().map(|n| (n.id, n.order)), order);
                        }))
                        .child(lap_pill(format!("lib-hide-{id}"), if hidden { "显示".to_string() } else { "隐藏".to_string() }, hidden, move |st: &mut AppState, _| {
                            *st.dialog_result.borrow_mut() = match library_file_of(st).ok_or_else(|| "未配置图库文件".to_string()).and_then(|p| lap_core::LibraryStore::set_hidden(&p, id, !hidden)) {
                                Ok(true) => { let _ = reload_library_entries(st); if hidden { "已显示图库" } else { "已隐藏图库" }.to_string() }
                                Ok(false) => "图库不存在".to_string(),
                                Err(error) => format!("图库错误: {error}"),
                            };
                        }))
                        .child(lap_pill(format!("lib-edit-{id}"), "编辑".to_string(), s.lib_edit_id.get() == id, move |st: &mut AppState, _| {
                            st.lib_edit_id.set(id);
                            st.lib_name_edit.text = name.clone();
                            st.lib_path_edit.text = path.clone();
                            *st.dialog_result.borrow_mut() = "编辑下方名称/路径后点「保存」".to_string();
                        }))
                        .child(lap_pill(format!("lib-remove-{id}"), "移除".to_string(), false, move |st: &mut AppState, _| {
                            *st.dialog_result.borrow_mut() = match library_file_of(st).ok_or_else(|| "未配置图库文件".to_string()).and_then(|p| lap_core::LibraryStore::remove(&p, id)) {
                                Ok(true) => { let _ = reload_library_entries(st); "已移除图库（文件未删除）".to_string() }
                                Ok(false) => "图库不存在".to_string(),
                                Err(error) => format!("图库错误: {error}"),
                            };
                            if st.lib_edit_id.get() == id { st.lib_edit_id.set(0); }
                        })),
                );
            }
            let editing = s.lib_edit_id.get();
            (
                "管理图库",
                col().gap(10.0)
                    .child(ui_label(format!("已配置 {} 个图库（添加 / 编辑 / 隐藏 / 排序 / 移除；移除不删除文件）", entries.len()), 11.0, 500.0, ui_muted()))
                    .child(col().w_full().h(240.0).gap(4.0).scroll(ScrollSpec { stick_bottom: false }).child(list))
                    .child(ui_label(if editing == 0 { "添加图库" } else { "编辑图库" }, 11.0, 700.0, ui_muted()))
                    .child(row().w_full().gap(8.0).center_y()
                        .child(row().grow(1.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                            .child(text_input(&s.lib_name_edit, TextStyle::new(12.0, 400.0)).w_full().label("图库名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.lib_name_edit).key("lib-name-input").role("dialog-field")))
                        .child(row().grow(2.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                            .child(text_input(&s.lib_path_edit, TextStyle::new(12.0, 400.0)).w_full().label("图库路径（目录或 .db 文件）").color(ui_text()).on_edit(|st: &mut AppState| &mut st.lib_path_edit).key("lib-path-input").role("dialog-field"))))
                    .child(row().w_full().gap(8.0).center_y()
                        .child(lap_pill("lib-save", if editing == 0 { "添加".to_string() } else { "保存".to_string() }, false, |st: &mut AppState, _| {
                            let name = st.lib_name_edit.text.trim().to_string();
                            let path = st.lib_path_edit.text.trim().to_string();
                            let id = st.lib_edit_id.get();
                            *st.dialog_result.borrow_mut() = match library_file_of(st) {
                                None => "未配置图库文件".to_string(),
                                Some(file) => {
                                    let result = if id == 0 { lap_core::LibraryStore::add(&file, &name, &path).map(|_| ()) } else { lap_core::LibraryStore::edit(&file, id, &name, &path).map(|_| ()) };
                                    match result {
                                        Ok(()) => { let _ = reload_library_entries(st); st.lib_edit_id.set(0); st.lib_name_edit.text.clear(); st.lib_path_edit.text.clear(); if id == 0 { "已添加图库" } else { "已保存图库" }.to_string() }
                                        Err(error) => format!("图库错误: {error}"),
                                    }
                                }
                            };
                        }))
                        .child(lap_pill("lib-save-cancel", "取消编辑".to_string(), false, |st: &mut AppState, _| {
                            st.lib_edit_id.set(0);
                            st.lib_name_edit.text.clear();
                            st.lib_path_edit.text.clear();
                            *st.dialog_result.borrow_mut() = String::new();
                        }))),
            )
        }
        19 => {
            let mut list = col().w_full().gap(4.0);
            let preview = s.batch_preview.borrow();
            if preview.is_empty() {
                list = list.child(ui_label("尚未预览：填写规则后点击「预览」查看新旧文件名。", 10.5, 400.0, ui_muted()));
            }
            for (id, from, to, exists) in preview.iter().take(60) {
                list = list.child(
                    row().key(format!("batch-rename-row-{id}")).role("batch-rename-row").w_full().h(22.0).px(6.0).center_y().radius(6.0).fill(if *exists { ui_control() } else { ui_side() })
                        .child(ui_label(from, 11.0, 400.0, if *exists { ui_muted() } else { ui_text() }))
                        .child(ui_label(" → ", 11.0, 400.0, ui_muted()))
                        .child(ui_label(format!("{to}{}", if *exists { "  （目标已存在）" } else { "" }), 11.0, 500.0, if *exists { ui_accent() } else { ui_text() })),
                );
            }
            (
                "批量重命名",
                col().gap(10.0)
                    .child(ui_label(format!("已选 {} 个文件（多选 ⌘A / ⇧点选；未多选时为当前文件）", batch_rename_targets(s).len()), 11.0, 500.0, ui_muted()))
                    .child(row().w_full().gap(8.0)
                        .child(row().h(34.0).grow(1.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                            .child(text_input(&s.batch_prefix_edit, TextStyle::new(12.0, 400.0)).w_full().label("前缀").color(ui_text()).on_edit(|state: &mut AppState| &mut state.batch_prefix_edit).key("batch-rename-prefix").role("dialog-field")))
                        .child(row().h(34.0).grow(1.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                            .child(text_input(&s.batch_suffix_edit, TextStyle::new(12.0, 400.0)).w_full().label("后缀").color(ui_text()).on_edit(|state: &mut AppState| &mut state.batch_suffix_edit).key("batch-rename-suffix").role("dialog-field"))))
                    .child(row().gap(8.0)
                        .child(lap_pill("batch-rename-numbering", if s.batch_numbering.get() { "序号: 开（替换原名）".to_string() } else { "序号: 关".to_string() }, s.batch_numbering.get(), |st: &mut AppState, _| st.batch_numbering.set(!st.batch_numbering.get())))
                        .child(lap_pill("batch-rename-policy", format!("冲突: {}", ["跳过", "拒绝", "后缀"][s.batch_policy_index.get() as usize % 3]), s.batch_policy_index.get() != 0, |st: &mut AppState, _| st.batch_policy_index.set((st.batch_policy_index.get() + 1) % 3)))
                        .child(lap_pill("batch-rename-preview", "预览".to_string(), false, |st: &mut AppState, _| run_batch_preview(st))))
                    .child(col().w_full().h(200.0).gap(4.0).px(6.0).radius(8.0).fill(ui_main()).scroll(ScrollSpec { stick_bottom: false }).child(list).key("batch-rename-list")),
            )
        }
        17 => ("索引恢复", col().gap(8.0)
            .child(ui_label("数据库无法读取或 quick_check 未通过。请先备份/恢复数据库，或切换到其他图库。", 11.5, 400.0, ui_text()))
            .child(ui_label(format!("数据库健康检查: {}", if lap_core::database_health(s.db_path.borrow().as_path()).is_ok() { "通过" } else { "失败 / 不可读" }), 10.5, 400.0, ui_muted()))
            .child(row().gap(8.0)
                .child(lap_pill("recovery-open-settings", "高级备份/恢复".to_string(), false, |st: &mut AppState, _| { st.dialog.set(4); st.settings_tab.set(6); }))
                .child(lap_pill("recovery-recheck", "重新检查".to_string(), false, |st: &mut AppState, _| {
                    let ok = lap_core::database_health(st.db_path.borrow().as_path()).is_ok();
                    *st.dialog_result.borrow_mut() = if ok { "数据库检查通过".to_string() } else { "数据库检查失败".to_string() };
                })))),
        16 => ("确认清理缓存", col().gap(8.0)
            .child(ui_label("将删除未使用的缩略图缓存文件与孤立记录，保留仍被引用的缩略图。", 11.5, 400.0, ui_text()))
            .child(ui_label(format!("缓存: {}", match state_cache_root(s) { Some(p) => p.display().to_string(), None => "未设置".to_string() }), 10.5, 400.0, ui_muted()))),
        28 => {
            let info = s.official_import_info.borrow().clone();
            let content = match info {
                None => col().gap(8.0).child(ui_label("导入信息尚未加载", 12.0, 400.0, ui_muted())),
                Some(info) => {
                    if let Some(error) = info.error.clone() {
                        col().gap(8.0)
                            .child(ui_label(format!("加载失败: {error}"), 12.0, 400.0, ui_text()))
                            .child(lap_pill("official-import-retry", "重试".to_string(), false, |st: &mut AppState, _| open_official_import_dialog(st)))
                    } else if info.running {
                        col().gap(8.0)
                            .child(ui_label("官方 Lap 正在运行，退出后才能导入", 12.0, 400.0, ui_text()))
                            .child(ui_label(format!("来源：{}", info.source_dir.clone().unwrap_or_default()), 11.0, 400.0, ui_muted()))
                            .child(ui_label(format!("DB 目录：{}", info.db_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()))
                            .child(ui_label(format!("缓存目录：{}", info.thumbnail_root.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()))
                            .child(official_import_browse_pill(info.source_dir.clone().map(PathBuf::from)))
                    } else if info.libraries.is_empty() {
                        col().gap(8.0)
                            .child(ui_label("本机未找到官方 Lap 资料库", 12.0, 400.0, ui_text()))
                            .child(ui_label(format!("来源：{}", info.source_dir.clone().unwrap_or_default()), 11.0, 400.0, ui_muted()))
                            .child(ui_label(format!("DB 目录：{}", info.db_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()))
                            .child(ui_label(format!("缓存目录：{}", info.thumbnail_root.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()))
                            .child(official_import_browse_pill(info.source_dir.clone().map(PathBuf::from)))
                    } else {
                        let selected = s.official_import_selected.borrow().clone();
                        let all_selected = info.libraries.iter().all(|lib| selected.contains(&lib.id));
                        let mut list = col().w_full().gap(4.0);
                        list = list.child(row().w_full().gap(8.0).center_y()
                            .child(ui_label(format!("来源：{}", info.source_dir.clone().unwrap_or_default()), 11.0, 400.0, ui_muted()))
                            .child(rune::el().grow(1.0))
                            .child(official_import_browse_pill(info.source_dir.clone().map(PathBuf::from)))
                            .child(lap_pill("official-import-select-all", if all_selected { "取消全选".to_string() } else { "全选".to_string() }, false, move |st: &mut AppState, _| {
                                let all_selected = st.official_import_info.borrow().as_ref().is_some_and(|info| {
                                    info.libraries.iter().all(|lib| st.official_import_selected.borrow().contains(&lib.id))
                                });
                                let mut sel = st.official_import_selected.borrow_mut();
                                if all_selected {
                                    sel.clear();
                                } else if let Some(info) = st.official_import_info.borrow().as_ref() {
                                    *sel = info.libraries.iter().map(|lib| lib.id.clone()).collect();
                                }
                            })));
                        list = list.child(ui_label(format!("DB 目录：{}", info.db_dir.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()));
                        list = list.child(ui_label(format!("缓存目录：{}", info.thumbnail_root.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| "未知".to_string())), 11.0, 400.0, ui_muted()));
                        for lib in &info.libraries {
                            let id = lib.id.clone();
                            let checked = selected.contains(&lib.id);
                            let label = format!("{}  ·  {}  ({})", lib.name, format_bytes_short(lib.db_file_size), lib.id);
                            list = list.child(row().key(format!("official-import-lib-{id}")).role("checkbox").w_full().h(34.0).px(10.0).gap(8.0).center_y().radius(8.0)
                                .fill(if checked { ui_control() } else { ui_tile() })
                                .border(1.0, if checked { ui_accent() } else { ui_border() })
                                .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                                    let mut sel = st.official_import_selected.borrow_mut();
                                    if !sel.remove(&id) {
                                        sel.insert(id.clone());
                                    }
                                })
                                .child(ui_label(if checked { "☑" } else { "☐" }, 14.0, 500.0, ui_text()))
                                .child(ui_label(label, 12.5, 400.0, ui_text())));
                        }
                        list.child(ui_label("可用时一并拷贝缩略图和预览缓存；缓存拷贝失败不影响导入", 11.0, 400.0, ui_muted()))
                    }
                }
            };
            (
                "从 Lap 导入",
                col().w_full().gap(8.0)
                    .child(ui_label("选择要拷贝到 Lap Rune 的资料库", 12.0, 500.0, ui_muted()))
                    .child(content),
            )
        }
        _ => ("设置", col().gap(8.0).child(ui_label("未知设置页", 12.0, 400.0, ui_muted()))),
    };
    if dlg == 4 {
        let result = s.dialog_result.borrow().clone();
        let mut screen = col().key("lap-dialog-4").role("dialog").w_full().h_full().fill(ui_bg())
            .child(row().key("settings-titlebar").w_full().h(38.0).px(14.0).center_y()
                .border_sides([0.0, 0.0, 1.0, 0.0], ui_border())
                .child(ui_label(title, 14.0, 600.0, ui_text())))
            .child(row().key("settings-layout-row").w_full().grow(1.0).child(body));
        if !result.is_empty() {
            screen = screen.child(row().key("settings-status-bar").w_full().h(30.0).px(14.0).center_y()
                .fill(ui_side()).border_sides([1.0, 0.0, 0.0, 0.0], ui_border())
                .child(ui_label(result, 11.0, 400.0, ui_muted()).key("dialog-result")));
        }
        return screen;
    }
    let result = s.dialog_result.borrow().clone();
    let mut card = col()
        .key(format!("lap-dialog-{dlg}"))
        .role("dialog")
        .w(if dlg == 28 { 540.0 } else if dlg == 4 { 860.0 } else { 620.0 })
        .px(22.0)
        .py(18.0)
        .gap(12.0)
        .radius(16.0)
        .fill(ui_side())
        .border(1.0, ui_accent())
        .shadow(14.0, 36.0, ui_shadow())
        .child(
            row().key("dialog-header").w_full().center_y()
                .child(ui_label(title, 15.0, 700.0, ui_text()))
                .child(rune::el().grow(1.0))
                .child(
                    rune::el().key("dialog-title-close").role("button").size(24.0, 24.0).center()
                        .on_press(|st: &mut AppState, _tx: &mut Tx| { st.dialog.set(0); st.dialog_permanent_armed.set(false); })
                        .child(ui_label("×", 14.0, 500.0, ui_muted())),
                ),
        )
        .child(if dlg == 4 {
            col().key("settings-body-scroll").w_full().h(440.0).scroll(ScrollSpec { stick_bottom: false })
                .child(col().key("dialog-body").w_full().gap(6.0).child(body))
        } else {
            col().key("dialog-body").w_full().gap(6.0).child(body)
        });
    if !result.is_empty() {
        card = card.child(ui_label(result, 10.5, 400.0, ui_muted()).key("dialog-result"));
    }
    let cancel_target = if dlg == 28 { 4u8 } else { 0u8 };
    let mut footer = row().key("dialog-footer").w_full().justify_end().gap(8.0)
        .child(lap_dialog_button("dialog-cancel", "取消", false, move |st: &mut AppState, _| {
            st.dialog.set(cancel_target);
            st.dialog_permanent_armed.set(false);
            if cancel_target == 4 {
                *st.official_import_info.borrow_mut() = Some(official_import_info_for(st));
            }
        }));
    if dlg == 3 {
        footer = footer.child(lap_dialog_button("dialog-confirm-permanent", if s.dialog_permanent_armed.get() { "确认永久删除" } else { "永久删除" }, false, |st: &mut AppState, _| {
            if st.dialog_permanent_armed.get() {
                run_delete_dialog(st, true);
            } else {
                st.dialog_permanent_armed.set(true);
                *st.dialog_result.borrow_mut() = "再次点击确认永久删除".to_string();
            }
        }));
    }
    footer = footer.child(match dlg {
        1 => lap_dialog_button("dialog-confirm", "导入", true, |st: &mut AppState, _| run_import_dialog(st)),
        2 => lap_dialog_button("dialog-confirm", "保存", true, |st: &mut AppState, _| run_metadata_dialog(st)),
        3 => lap_dialog_button(
            "dialog-confirm",
            if s.dialog_force_permanent.get() || settings_extra_value(s, "file_delete_behavior").parse::<usize>().unwrap_or(0) == 1 { "永久删除" } else { "移到回收站" },
            true,
            |st: &mut AppState, _| {
                let permanent = st.dialog_force_permanent.get()
                    || settings_extra_value(st, "file_delete_behavior").parse::<usize>().unwrap_or(0) == 1;
                if permanent && !st.dialog_permanent_armed.get() {
                    st.dialog_permanent_armed.set(true);
                    *st.dialog_result.borrow_mut() = "再次点击确认永久删除".to_string();
                    return;
                }
                run_delete_dialog(st, permanent);
            },
        ),
        5 => lap_dialog_button("dialog-confirm", "创建合集", true, |st: &mut AppState, _| {
            let name = st.collection_name_edit.text.trim().to_string();
            let db = st.db_path.borrow().clone();
            *st.dialog_result.borrow_mut() = match lap_core::collection_create(&db, &name) {
                Ok(id) => format!("collection created id={id}"),
                Err(error) => format!("collection error: {error}"),
            };
            st.dialog.set(0);
        }),
        6 => lap_dialog_button("dialog-confirm", "创建文件夹", true, |st: &mut AppState, _| {
            let name = st.new_folder_edit.text.trim().to_string();
            let db = st.db_path.borrow().clone();
            let album = 1i64;
            let parent = lap_core::album_root_path(&db, album).unwrap_or_default();
            *st.dialog_result.borrow_mut() = match lap_core::FolderOps::create(&db, album, &parent, &name) {
                Ok(id) => format!("folder created id={id}"),
                Err(error) => format!("folder error: {error}"),
            };
            st.dialog.set(0);
        }),
        18 => lap_dialog_button("dialog-confirm", "完成", true, |st: &mut AppState, _| {
            let _ = save_ui_state(st);
            st.dialog.set(4);
        }),
        19 => lap_dialog_button("dialog-confirm", "应用重命名", true, |st: &mut AppState, _| run_batch_rename(st)),
        20 => lap_dialog_button("dialog-confirm", "完成", true, |st: &mut AppState, _| {
            st.dialog.set(0);
            refresh_ui_sidebar(st);
            apply_filters(st);
        }),
        21 => lap_dialog_button("dialog-confirm", "开始刷新", true, |st: &mut AppState, _| start_refresh_info(st)),
        22 => lap_dialog_button("dialog-confirm", "完成", true, |st: &mut AppState, _| { let _ = reload_library_entries(st); st.dialog.set(7); }),
        23 => lap_dialog_button("dedup-rescan", "重新扫描", true, |st: &mut AppState, _| open_dedup_dialog(st)),
        28 => {
            let info = s.official_import_info.borrow().clone();
            let selected_empty = s.official_import_selected.borrow().is_empty();
            let enabled = info.as_ref().is_some_and(|info| !info.running && info.error.is_none() && !info.libraries.is_empty()) && !selected_empty;
            if enabled {
                lap_dialog_button("dialog-confirm", "导入", true, |st: &mut AppState, _| run_official_import(st))
            } else {
                lap_dialog_disabled_button("dialog-confirm", "导入")
            }
        }
        24..=27 => lap_dialog_button("dialog-confirm", "完成", true, |st: &mut AppState, _| st.dialog.set(0)),
        16 => lap_dialog_button("dialog-confirm", "清理", true, |st: &mut AppState, _| {
            let db = st.db_path.borrow().clone();
            let root = state_cache_root(st);
            *st.dialog_result.borrow_mut() = match root {
                Some(root) => match lap_core::clean_unused_thumbnail_cache(&db, &root, "default") {
                    Ok(o) => format!("缓存清理: removed_files={} bytes={} orphan_rows={} kept={}", o.removed_cache_files, o.removed_cache_bytes, o.removed_orphan_rows, o.kept_files),
                    Err(e) => format!("缓存清理错误: {e}"),
                },
                None => "缓存路径未设置".to_string(),
            };
            st.dialog.set(4);
        }),
        _ => lap_dialog_button("dialog-confirm", "完成", true, |st: &mut AppState, _| st.dialog.set(0)),
    });
    card = card.child(footer);
    card
}

fn lap_screen_title(mode: u8) -> &'static str {
    match mode {
        1 => "日历",
        2 => "人物",
        3 => "标签",
        4 => "合集",
        5 => "地图",
        6 => "搜索",
        7 => "相册",
        8 => "相机",
        _ => "所有文件",
    }
}

fn lap_search_view(s: &AppState) -> El {
    let db = s.db_path.borrow().clone();
    // SEARCH-06: the limited `rule:` DSL applies here too (AND conditions mapped onto FileFilter).
    let (mut q, rule) = parse_rule_query(&s.search_edit.text);
    let mut rule_note: Option<String> = None;
    let ids = if let Some(conds) = &rule {
        let mut filter = lap_core::FileFilter::default();
        match apply_rule_query(s, &mut filter, conds) {
            Ok(name_filter) => {
                if let Some(name) = name_filter { q = name.to_lowercase(); }
                rule_note = Some(format!("规则: {} 个条件 (AND)", conds.len()));
                let query = lap_core::FilesQuery {
                    offset: 0,
                    limit: 10_000,
                    name_contains: if q.is_empty() { None } else { Some(q.clone()) },
                    filter,
                    sort: Some("id".to_string()),
                };
                SqliteFileQuery::new(&db).query_files(&query).map(|recs| recs.iter().map(|r| r.id).collect::<Vec<i64>>()).unwrap_or_default()
            }
            Err(error) => {
                rule_note = Some(format!("规则错误: {error}"));
                Vec::new()
            }
        }
    } else if q.is_empty() { Vec::new() } else { lap_core::search_file_ids(&db, &q).unwrap_or_default() };
    let mut view = col().key("search-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(10.0).fill(ui_main());
    let mut bar = row().w_full().gap(8.0).center_y()
        .child(
            row().w(430.0).h(36.0).px(12.0).center_y().radius(10.0).fill(ui_control()).border(1.0, ui_border())
                .child(text_input(&s.search_edit, TextStyle::new(13.0, 400.0)).w_full().label("搜索文件名、标题、描述或标签").color(ui_text()).on_edit(|st: &mut AppState| &mut st.search_edit)),
        )
        .child({
            let running = s.semantic_job.borrow().as_ref().is_some_and(|j| j.lock().unwrap().running);
            rune::el().key("search-semantic").role("button").h(28.0).px(10.0).center_y().radius(14.0).fill(ui_side()).border(1.0, ui_border()).on_press(|st: &mut AppState, tx: &mut Tx| {
                if st.semantic_job.borrow().as_ref().is_some_and(|j| j.lock().unwrap().running) {
                    return;
                }
                let db = st.db_path.borrow().clone();
                let text = st.search_edit.text.trim().to_string();
                if text.is_empty() {
                    *st.search_status.borrow_mut() = "请输入关键词".to_string();
                    return;
                }
                let use_multilingual = settings_extra_value(st, "image_search_model") == "1";
                let model = resource_models_dir().join(if use_multilingual { "text_model_multilingual.onnx" } else { "text_model.onnx" });
                let tokenizer = resource_models_dir().join(if use_multilingual { "tokenizer_multilingual.json" } else { "tokenizer.json" });
                let threshold = match settings_extra_value(st, "image_search_threshold").parse::<usize>().unwrap_or(2) {
                    0 => 0.32,
                    1 => 0.29,
                    2 => 0.26,
                    _ => 0.255,
                };
                let job = std::sync::Arc::new(std::sync::Mutex::new(SemanticSearchJob {
                    running: true,
                    query: text.clone(),
                    results: Vec::new(),
                    message: "语义搜索编码中…".to_string(),
                    version: 1,
                    ..Default::default()
                }));
                *st.semantic_job.borrow_mut() = Some(job.clone());
                std::thread::spawn(move || {
                    let result = ai::embed_text_clip(&model, &tokenizer, &text)
                        .and_then(|embed| lap_core::nearest_embeddings(&db, &embed, 200).map_err(|e| e.to_string()))
                        .map(|mut scored| {
                            scored.retain(|(_, score)| *score >= threshold);
                            scored
                        });
                    let mut g = job.lock().unwrap();
                    if g.cancelled {
                        g.message = "语义搜索已取消".to_string();
                        g.results.clear();
                    } else {
                        match result {
                            Ok(scored) => {
                                g.message = format!("语义搜索: {} 个结果", scored.len());
                                g.results = scored;
                            }
                            Err(error) => g.message = format!("语义搜索错误: {error}"),
                        }
                    }
                    g.running = false;
                    g.version += 1;
                });
                tx.wake_after(Duration::from_millis(100));
            }).child(ui_label(if running { "搜索中…" } else { "语义搜索" }, 11.5, 500.0, ui_text()))
        })
        .child({
            let running_job = s.semantic_job.borrow().clone().filter(|j| j.lock().unwrap().running);
            if running_job.is_some() {
                rune::el().key("search-semantic-cancel").role("button").h(28.0).px(10.0).center_y().radius(14.0).fill(ui_side()).border(1.0, ui_border()).on_press(move |st: &mut AppState, _tx: &mut Tx| {
                    if let Some(active) = st.semantic_job.borrow().clone() {
                        let mut g = active.lock().unwrap();
                        if g.running {
                            g.cancelled = true;
                            g.message = "取消中…".to_string();
                            g.version += 1;
                        }
                    }
                }).child(ui_label("取消", 11.5, 500.0, ui_text()))
            } else { rune::el() }
        });
    let job_state = s.semantic_job.borrow().clone().map(|j| {
        let g = j.lock().unwrap();
        (g.query.clone(), g.results.clone(), g.running, g.message.clone())
    });
    let semantic_running = job_state.as_ref().is_some_and(|x| x.2);
    let semantic_active = !semantic_running && !q.is_empty() && job_state.as_ref().is_some_and(|x| x.0 == q && !x.1.is_empty());
    let sem = if semantic_active { job_state.as_ref().map(|x| x.1.clone()).unwrap_or_default() } else { Vec::new() };
    let status = if let Some(job) = &job_state {
        job.3.clone()
    } else {
        s.search_status.borrow().clone()
    };
    let result_count = if semantic_active { sem.len() } else { ids.len() };
    if !q.is_empty() {
        bar = bar.child(ui_label(format!("{result_count} 个结果"), 12.0, 600.0, ui_text()));
    }
    if !status.is_empty() {
        bar = bar.child(ui_label(status, 11.0, 400.0, ui_muted()));
    }
    view = view.child(bar);
    if let Some(note) = &rule_note {
        view = view.child(ui_label(note.clone(), 12.0, 500.0, ui_accent()));
    }
    if q.is_empty() && rule.is_none() {
        return view.child(col().w_full().grow(1.0).center().gap(6.0)
            .child(ui_label("⌕", 32.0, 400.0, ui_muted()))
            .child(ui_label("搜索文件名、标题、描述或标签", 14.0, 500.0, ui_muted())));
    }
    if result_count == 0 {
        return view.child(col().w_full().grow(1.0).center().gap(6.0)
            .child(ui_label("未找到匹配文件", 15.0, 500.0, ui_muted()))
            .child(ui_label(format!("没有与“{}”匹配的结果", q), 11.0, 400.0, ui_muted())));
    }
    let (result_ids, score_by_id): (Vec<i64>, std::collections::HashMap<i64, f32>) = if semantic_active {
        (sem.iter().map(|(id, _)| *id).collect(), sem.iter().copied().collect())
    } else {
        (ids.clone(), std::collections::HashMap::new())
    };
    let query = FilesQuery { offset: 0, limit: 80, name_contains: None, filter: lap_core::FileFilter { file_ids: Some(result_ids.clone()), ..Default::default() }, sort: Some("name".to_string()) };
    let found = SqliteFileQuery::new(&db).query_files(&query).unwrap_or_default();
    let mut list = col().key("search-results").w_full().gap(6.0);
    let mut ordered = found;
    if semantic_active {
        ordered.sort_by(|a, b| {
            score_by_id.get(&b.id).copied().unwrap_or(0.0)
                .partial_cmp(&score_by_id.get(&a.id).copied().unwrap_or(0.0))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
    }
    for (rank, rec) in ordered.into_iter().enumerate() {
        let rid = rec.id;
        let mut line = row().key(format!("search-result-{rid}")).role("search-result").w_full().h(40.0).px(12.0).gap(10.0).center_y().radius(8.0).fill(ui_tile()).border(1.0, ui_border())
            .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                st.custom_filter_ids.replace(Some(vec![rid]));
                st.calendar_day.replace(None);
                st.screen_mode.set(0);
                apply_filters(st);
            });
        if let Some(score) = score_by_id.get(&rid) {
            line = line.child(ui_label(format!("#{}  {:.3}", rank + 1, score), 10.5, 600.0, ui_accent()));
        }
        line = line.child(ui_label(format!("▱ {}", rec.name), 12.0, 500.0, ui_text()))
            .child(rune::el().grow(1.0));
        if rec.rating.unwrap_or(0) > 0 {
            line = line.child(ui_label(format!("★ {}", rec.rating.unwrap_or(0)), 11.0, 500.0, ui_accent()));
        }
        line = line.child(ui_label(format!("{} × {}", rec.width.unwrap_or(0), rec.height.unwrap_or(0)), 10.5, 400.0, ui_muted()));
        list = list.child(line);
    }
    view.child(list)
}

fn calendar_weekday(y: i32, m: u32, d: u32) -> u32 {
    let (yy, mm) = if m < 3 { (y - 1, m as i32 + 12) } else { (y, m as i32) };
    let k = yy % 100;
    let j = yy / 100;
    let h = (d as i32 + (13 * (mm + 1)) / 5 + k + k / 4 + j / 4 + 5 * j).rem_euclid(7);
    ((h + 6) % 7) as u32
}

fn map_visible_markers(s: &AppState, db: &Path) -> Vec<(f64, f64, Option<i64>)> {
    let visible_ids: std::collections::HashSet<i64> =
        s.records.borrow().iter().map(|record| record.id).collect();
    let all = if s.map_markers.is_empty() {
        lap_core::geo_markers(db, 5000).unwrap_or_default()
    } else {
        (*s.map_markers).clone()
    };
    all.into_iter()
        .filter(|(_, _, file_id)| file_id.is_none_or(|id| visible_ids.contains(&id)))
        .collect()
}

/// Cluster visible geotagged markers at the current map zoom, following the
/// active filter selection (`s.records`). Returns pins in normalized 0..1
/// stage coordinates with (count, file_id, cell key).
fn map_cluster_pins(
    s: &AppState,
    markers: &[(f64, f64, Option<i64>)],
) -> Vec<(f32, f32, usize, Option<i64>, String)> {
    if markers.is_empty() {
        return Vec::new();
    }
    let zoom = s.map_vp.borrow().as_ref().map(|vp| vp.zoom).unwrap_or(12);
    let coords: Vec<(f64, f64)> = markers.iter().map(|(lat, lon, _)| (*lat, *lon)).collect();
    let projected = lap_core::project_markers(&coords, zoom);
    let min_x = projected.iter().map(|p| p.0).min().unwrap_or(0) as f32;
    let max_x = projected.iter().map(|p| p.0).max().unwrap_or(0) as f32;
    let min_y = projected.iter().map(|p| p.1).min().unwrap_or(0) as f32;
    let max_y = projected.iter().map(|p| p.1).max().unwrap_or(0) as f32;
    let span_x = (max_x - min_x).max(1.0);
    let span_y = (max_y - min_y).max(1.0);
    let clusters = lap_core::cluster_tiles(&projected, 2);
    let mut pins = Vec::with_capacity(clusters.len());
    for ((cx, cy), count) in clusters {
        let rep_x = cx as f32 * 2.0 + 1.0;
        let rep_y = cy as f32 * 2.0 + 1.0;
        let nx = ((rep_x - min_x) / span_x).clamp(0.0, 1.0);
        let ny = ((rep_y - min_y) / span_y).clamp(0.0, 1.0);
        let file_id = if count == 1 {
            projected
                .iter()
                .position(|(tx, ty)| tx / 2 == cx && ty / 2 == cy)
                .and_then(|i| markers[i].2)
        } else {
            None
        };
        pins.push((nx, ny, count, file_id, format!("{cx}-{cy}")));
    }
    pins
}

/// Load cached map tiles lazily on first map render. Eager loading before the
/// Rune event loop is running blocks `Image::wait()` and prevents the window
/// from ever presenting when any cached tile exists.
fn ensure_map_tiles(s: &AppState) {
    if s.map_tiles_loaded.get() {
        return;
    }
    s.map_tiles_loaded.set(true);
    let Some(root) = s.tile_cache_dir.as_ref() else { return; };
    let Some(vp) = s.map_vp.borrow().clone() else { return; };
    let Ok(viewport) = vp.tiles(3, 3) else { return; };
    let mut loaded = Vec::new();
    for (tx, ty) in viewport {
        let Ok(path) = lap_core::tile_cache_path(root, vp.zoom, tx, ty) else { continue; };
        if let Ok(bytes) = std::fs::read(&path) {
            let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
            let image = s.image_cache.load_scaled(bytes, 256.0, 2.0);
            loaded.push(image);
        }
    }
    *s.map_images.borrow_mut() = Rc::new(loaded);
}

fn lap_map_stage(s: &AppState, db: &Path, controls: bool) -> El {
    ensure_map_tiles(s);
    let map_images = s.map_images.borrow().clone();
    let (zoom, (px, py)) = (s.map_zoom_ui.get(), s.map_pan_ui.get());
    let loaded_tiles = map_images.len().min(9);
    let mut stage = col().key("map-stage").w_full().grow(1.0).min_h(0.0).clip_rounded(0.0).fill(ui_map_bg());
    if let Some(image) = map_images.first() {
        let mut image_el = rune::el().key("map-image").role("img").w(900.0).h(650.0).pixels_fit(image.pixels(), SurfaceFit::Fit).scale(zoom);
        if ui_light() {
            image_el = image_el.opacity(0.82);
        }
        stage = stage.child(rune::el().absolute(px, py).child(image_el));
    } else {
        for row_i in 0..3 {
            let mut tiles = row().gap(2.0);
            for col_i in 0..3 {
                let shade = 0.16 + ((row_i + col_i) % 2) as f32 * 0.03;
                tiles = tiles.child(col().key(format!("map-tile-{row_i}-{col_i}")).role("map-tile-placeholder").w(260.0).h(200.0).center().fill(ui_map_tile(shade)).child(ui_label("离线瓦片", 10.0, 400.0, ui_muted())));
            }
            stage = stage.child(rune::el().absolute(px, py).child(tiles));
        }
    }
    let markers = map_visible_markers(s, db);
    let pins = map_cluster_pins(s, &markers);
    let cluster_count = pins.iter().filter(|pin| pin.2 > 1).count();
    for (idx, (nx, ny, count, file_id, cell)) in pins.iter().take(64).enumerate() {
        let mx = 120.0 + nx * 620.0 + px * 0.2;
        let my = 100.0 + ny * 360.0 + py * 0.2;
        let (role, label) = if *count > 1 {
            ("map-cluster", format!("{count}"))
        } else {
            ("map-pin", file_id.map(|id| format!("◉ {id}")).unwrap_or_else(|| "◉".to_string()))
        };
        stage = stage.child(
            row()
                .key(format!("{role}-{idx}-{cell}"))
                .role(role)
                .absolute(mx, my)
                .h(24.0)
                .px(8.0)
                .gap(4.0)
                .center_y()
                .radius(12.0)
                .fill(ui_accent())
                .border(1.0, ui_side())
                .child(ui_label(label, 10.5, 600.0, ui_on_accent())),
        );
    }
    if loaded_tiles < 9 {
        let banner = if loaded_tiles == 0 {
            "离线模式：瓦片不可用（0/9），显示离线占位".to_string()
        } else {
            format!("离线降级：{loaded_tiles}/9 瓦片已加载，缺失瓦片以占位显示")
        };
        stage = stage.child(
            row()
                .key("map-offline-banner")
                .role("map-offline")
                .absolute(14.0, 64.0)
                .h(26.0)
                .px(10.0)
                .center_y()
                .radius(8.0)
                .fill(ui_side())
                .border(1.0, ui_accent())
                .child(ui_label(banner, 11.0, 500.0, ui_text())),
        );
    }
    if controls {
        stage = stage.child(
            row().absolute(14.0, 14.0).gap(6.0).padding(6.0).radius(10.0).fill(ui_side()).border(1.0, ui_border())
                .child(lap_icon_btn("map-zoom-out", "−", false, |st: &mut AppState, _tx| st.map_zoom_ui.set((st.map_zoom_ui.get() / 1.25).max(0.5))))
                .child(lap_icon_btn("map-zoom-in", "＋", false, |st: &mut AppState, _tx| st.map_zoom_ui.set((st.map_zoom_ui.get() * 1.25).min(4.0))))
                .child(lap_icon_btn("map-pan-left", "←", false, |st: &mut AppState, _tx| { let (x, y) = st.map_pan_ui.get(); st.map_pan_ui.set((x + 60.0, y)); }))
                .child(lap_icon_btn("map-pan-right", "→", false, |st: &mut AppState, _tx| { let (x, y) = st.map_pan_ui.get(); st.map_pan_ui.set((x - 60.0, y)); }))
                .child(ui_label(
                    format!(
                        "地图 {:.0}%  ·  {} 个标记  ·  {} 个聚类  ·  pan {:.0}/0{}",
                        zoom * 100.0,
                        markers.len(),
                        cluster_count,
                        px,
                        if loaded_tiles == 0 {
                            "  ·  离线模式(无瓦片)".to_string()
                        } else if loaded_tiles < 9 {
                            format!("  ·  离线 {loaded_tiles}/9")
                        } else {
                            String::new()
                        }
                    ),
                    11.0,
                    400.0,
                    ui_text(),
                )),
        );
    }
    col().key("map-view").w_full().grow(1.0).min_h(0.0).fill(ui_main()).child(stage)
}

fn lap_screen_view(s: &AppState) -> El {
    let db = s.db_path.borrow().clone();
    match s.screen_mode.get() {
        1 => {
            let dates = lap_core::taken_dates(&db).unwrap_or_default();
            let mut months: Vec<String> = dates.iter().map(|(d, _)| d.get(..7).unwrap_or("").to_string()).collect();
            months.sort();
            months.dedup();
            if settings_extra_value(s, "calendar_sort").parse::<usize>().unwrap_or(0) % 2 == 1 {
                months.reverse();
            }
            if months.is_empty() {
                return col().key("calendar-view").w_full().grow(1.0).center().child(ui_label("暂无拍摄日期", 14.0, 500.0, ui_muted()));
            }
            let idx = s.calendar_month_index.get() % months.len();
            let ym = months[idx].clone();
            let (y, m) = (ym[..4].parse::<i32>().unwrap_or(2024), ym[5..7].parse::<u32>().unwrap_or(1));
            let days_in_month = match m { 1|3|5|7|8|10|12 => 31, 4|6|9|11 => 30, _ => if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 { 29 } else { 28 } };
            let counts: std::collections::HashMap<String, u64> = dates.into_iter().collect();
            let month_count = months.len();
            let header = row().w_full().center_y().gap(8.0)
                .child(lap_icon_btn("calendar-prev-year", "«", false, |st: &mut AppState, _tx| {
                    let n = st.calendar_month_index.get();
                    st.calendar_month_index.set(n.saturating_sub(12));
                }))
                .child(lap_icon_btn("calendar-prev", "‹", false, |st: &mut AppState, _tx| {
                    let n = st.calendar_month_index.get();
                    st.calendar_month_index.set(n.saturating_sub(1));
                }))
                .child(ui_label(format!("{} 年 {} 月", y, m), 16.0, 700.0, ui_text()))
                .child(lap_icon_btn("calendar-next", "›", false, |st: &mut AppState, _tx| {
                    st.calendar_month_index.set(st.calendar_month_index.get() + 1);
                }))
                .child(lap_icon_btn("calendar-next-year", "»", false, move |st: &mut AppState, _tx| {
                    let n = st.calendar_month_index.get() + 12;
                    st.calendar_month_index.set(n.min(month_count.saturating_sub(1)));
                }))
                .child(rune::el().grow(1.0))
                .child(rail_sort_pill(s, "calendar_sort", "日历", ["拍摄升序", "拍摄降序", "创建升序", "创建降序"]))
                .child(ui_label(format!("{} 个日期", counts.len()), 11.0, 400.0, ui_muted()));
            let mut weekdays = row().w_full().gap(6.0);
            for label in ["日", "一", "二", "三", "四", "五", "六"] {
                weekdays = weekdays.child(col().grow(1.0).center().child(ui_label(label, 10.5, 500.0, ui_muted())));
            }
            let mut grid = col().key("calendar-grid").w_full().gap(6.0);
            let offset = calendar_weekday(y, m, 1);
            let mut week = row().w_full().gap(6.0);
            let mut col_i = 0u32;
            for _ in 0..offset {
                week = week.child(rune::el().grow(1.0).h(72.0));
                col_i += 1;
            }
            let mut day = 1u32;
            while day <= days_in_month {
                if col_i == 7 {
                    grid = grid.child(week);
                    week = row().w_full().gap(6.0);
                    col_i = 0;
                }
                let date = format!("{ym}-{day:02}");
                let count = counts.get(&date).copied().unwrap_or(0);
                let day_num = day;
                let date_click = date.clone();
                week = week.child(
                    col()
                        .key(format!("calendar-day-{date}"))
                        .role("calendar-day")
                        .grow(1.0)
                        .h(72.0)
                        .px(8.0)
                        .py(8.0)
                        .gap(2.0)
                        .radius(9.0)
                        .fill(if count > 0 { ui_tile() } else { ui_main() })
                        .border(1.0, if count > 0 { ui_border() } else { rune::Color::TRANSPARENT })
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            st.calendar_day.replace(Some(date_click.clone()));
                            st.custom_filter_ids.replace(None);
                            st.screen_mode.set(0);
                            apply_filters(st);
                        })
                        .child(ui_label(format!("{day_num}"), 11.0, 500.0, if count > 0 { ui_text() } else { ui_muted() }))
                        .child(ui_label(if count > 0 { format!("{count} 张") } else { String::new() }, 10.0, 400.0, ui_accent())),
                );
                day += 1;
                col_i += 1;
            }
            while col_i < 7 {
                week = week.child(rune::el().grow(1.0).h(72.0));
                col_i += 1;
            }
            grid = grid.child(week);
            col().key("calendar-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(8.0).fill(ui_main()).child(header).child(weekdays).child(grid)
        }
        2 => {
            if settings_extra_value(s, "face_enabled") != "true" {
                return col().key("people-view").w_full().grow(1.0).center()
                    .child(ui_label("人脸识别已关闭（搜索设置中开启「启用人脸识别」）", 14.0, 500.0, ui_muted()));
            }
            let mut people = lap_core::SqlitePersonQuery::new(&db).list_people().unwrap_or_default();
            let mode = settings_extra_value(s, "person_sort").parse::<usize>().unwrap_or(0);
            people.sort_by(|a, b| match mode {
                1 => b.name.to_lowercase().cmp(&a.name.to_lowercase()),
                2 => a.count.cmp(&b.count),
                3 => b.count.cmp(&a.count),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            });
            let mut view = col().key("people-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(12.0).fill(ui_main());
            view = view.child(row().w_full().center_y().child(ui_label(format!("人物  {}", people.len()), 16.0, 700.0, ui_text())).child(rune::el().grow(1.0)).child(rail_sort_pill(s, "person_sort", "人物", ["名称升序", "名称降序", "数量升序", "数量降序"])));
            if people.is_empty() {
                return view.child(ui_label("暂无人物", 13.0, 400.0, ui_muted()));
            }
            let mut rows = col().w_full().gap(10.0);
            for chunk in people.chunks(5) {
                let mut r = row().w_full().gap(10.0);
                for p in chunk {
                    let pid = p.id;
                    r = r.child(
                        col().key(format!("person-card-{pid}")).role("person-card").w(170.0).h(170.0).px(12.0).py(12.0).gap(6.0).center().radius(12.0).fill(ui_tile()).border(1.0, ui_border())
                            .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                                let db = st.db_path.borrow().clone();
                                if let Ok(ids) = lap_core::person_file_ids(&db, pid) {
                                    st.custom_filter_ids.replace(Some(ids));
                                    st.calendar_day.replace(None);
                                    st.screen_mode.set(0);
                                    apply_filters(st);
                                }
                            })
                            .child({
                                let mut avatar = rune::el().size(70.0, 70.0).radius(35.0).fill(ui_control()).center();
                                if let Some(bytes) = lap_core::person_thumbnail(&db, pid).unwrap_or(None) {
                                    let bytes: std::sync::Arc<[u8]> = bytes.into();
                                    let image = s.image_cache.load_scaled(bytes, 140.0, 2.0);
                                    avatar = avatar.child(rune::el().size(70.0, 70.0).pixels_fit(image.pixels(), SurfaceFit::Fill));
                                } else {
                                    avatar = avatar.child(ui_label("◎", 28.0, 400.0, ui_muted()));
                                }
                                avatar
                            })
                            .child(ui_label(if p.name.is_empty() { format!("人物 {pid}") } else { p.name.clone() }, 12.0, 600.0, ui_text()))
                            .child(ui_label(format!("{} 个文件", p.count), 10.5, 400.0, ui_muted())),
                    );
                }
                rows = rows.child(r);
            }
            view.child(rows)
        }
        3 => {
            let mut tags = lap_core::SqliteTagQuery::new(&db).list_tags().unwrap_or_default();
            let mode = settings_extra_value(s, "tag_sort").parse::<usize>().unwrap_or(0);
            tags.sort_by(|a, b| match mode {
                1 => b.name.to_lowercase().cmp(&a.name.to_lowercase()),
                2 => a.count.cmp(&b.count),
                3 => b.count.cmp(&a.count),
                _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
            });
            let mut view = col().key("tags-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(10.0).fill(ui_main());
            view = view.child(row().w_full().center_y().child(ui_label(format!("标签  {}", tags.len()), 16.0, 700.0, ui_text())).child(rune::el().grow(1.0)).child(rail_sort_pill(s, "tag_sort", "标签", ["名称升序", "名称降序", "数量升序", "数量降序"])));
            let mut wrap = col().w_full().gap(8.0);
            for chunk in tags.chunks(5) {
                let mut r = row().w_full().gap(8.0);
                for t in chunk {
                    let tid = t.id;
                    r = r.child(
                        row().key(format!("tag-row-{tid}")).role("tag-row").h(34.0).px(12.0).gap(6.0).center().radius(17.0).fill(ui_tile()).border(1.0, ui_border())
                            .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                                let db = st.db_path.borrow().clone();
                                if let Ok(ids) = lap_core::tag_file_ids(&db, tid) {
                                    st.custom_filter_ids.replace(Some(ids));
                                    st.calendar_day.replace(None);
                                    st.screen_mode.set(0);
                                    apply_filters(st);
                                }
                            })
                            .child(ui_label("◇", 11.0, 400.0, ui_muted()))
                            .child(ui_label(format!("{}  {}", t.name, t.count), 11.5, 500.0, ui_text())),
                    );
                }
                wrap = wrap.child(r);
            }
            view.child(wrap)
        }
        4 => {
            let cols = lap_core::SqliteCollectionQuery::new(&db).list_collections().unwrap_or_default();
            let mut view = col().key("collections-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(10.0).fill(ui_main());
            view = view.child(ui_label(format!("合集  {}", cols.len()), 16.0, 700.0, ui_text()));
            let create_row = row().w_full().gap(8.0).center_y()
                .child(
                    row().w(300.0).h(34.0).px(10.0).center_y().radius(8.0).fill(ui_control()).border(1.0, ui_border())
                        .child(text_input(&s.collection_name_edit, TextStyle::new(12.0, 400.0)).w_full().label("新合集名称").color(ui_text()).on_edit(|st: &mut AppState| &mut st.collection_name_edit)),
                )
                .child(lap_pill("collection-create", "＋ 新建合集".to_string(), false, |st: &mut AppState, _tx| {
                    let name = st.collection_name_edit.text.trim().to_string();
                    if !name.is_empty() {
                        let db = st.db_path.borrow().clone();
                        let _ = lap_core::collection_create(&db, &name);
                    }
                }));
            view = view.child(create_row);
            for c in cols {
                let cid = c.id;
                view = view.child(
                    row().key(format!("collection-row-{cid}")).role("collection-row").w_full().h(46.0).px(12.0).gap(10.0).center_y().radius(9.0).fill(ui_tile()).border(1.0, ui_border())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::collection_file_ids(&db, cid) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.calendar_day.replace(None);
                                st.screen_mode.set(0);
                                apply_filters(st);
                            }
                        })
                        .child(ui_label("◈", 12.0, 400.0, ui_accent()))
                        .child(ui_label(c.name.clone(), 12.5, 600.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(ui_label(format!("{} 个文件", c.count), 11.0, 400.0, ui_muted()))
                        .child(lap_icon_btn("collection-delete", "×", false, move |st: &mut AppState, _tx| {
                            let db = st.db_path.borrow().clone();
                            let _ = lap_core::collection_delete(&db, cid);
                        })),
                );
            }
            view
        }
        5 => lap_map_stage(s, &db, true),
        7 => {
            let albums = lap_core::SqliteAlbumQuery::new(&db).list_albums().unwrap_or_default();
            let mut view = col().key("albums-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(10.0).fill(ui_main());
            view = view.child(ui_label(format!("相册  {}", albums.len()), 16.0, 700.0, ui_text()));
            if albums.is_empty() {
                return view.child(ui_label("暂无相册", 13.0, 400.0, ui_muted()));
            }
            let mut list = col().w_full().gap(8.0);
            for album in albums.iter().take(60) {
                let aid = album.id;
                let total = album.total.unwrap_or(0);
                list = list.child(
                    row().key(format!("album-card-{aid}")).role("button").w_full().h(56.0).px(14.0).gap(12.0).center_y().radius(12.0).fill(ui_tile()).border(1.0, ui_border())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::album_file_ids(&db, aid) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.calendar_day.replace(None);
                                st.screen_mode.set(0);
                                apply_filters(st);
                            }
                        })
                        .child({
                            // RAIL-01: album cover thumbnail when `albums.cover_file_id` is set (context 设为相册封面).
                            let cover = lap_core::album_cover(&db, aid).ok().flatten()
                                .and_then(|cid| lap_core::original_file_path(&db, cid).ok().flatten())
                                .filter(|path| path.is_file())
                                .map(|path| s.image_cache.file_scaled(&path, 72.0, 2.0));
                            match cover {
                                Some(image) => rune::el().key(format!("album-cover-{aid}")).role("img").size(36.0, 36.0).radius(6.0).clip_rounded(6.0).pixels_fit(image.pixels(), SurfaceFit::Fill),
                                None => rune::el().size(36.0, 36.0).center().child(ui_label("▣", 18.0, 400.0, ui_accent())),
                            }
                        })
                        .child(col().grow(1.0).gap(2.0)
                            .child(ui_label(album.name.clone(), 13.0, 600.0, ui_text()))
                            .child(ui_label(album.path.clone(), 10.0, 400.0, ui_muted())))
                        .child(ui_label(format!("{total} 个文件"), 11.0, 500.0, ui_muted())),
                );
            }
            view.child(col().w_full().grow(1.0).scroll(ScrollSpec { stick_bottom: false }).child(list))
        }
        8 => {
            let mut cameras = lap_core::camera_info(&db).unwrap_or_default();
            let mut lenses = lap_core::lens_info(&db).unwrap_or_default();
            let cam_mode = settings_extra_value(s, "camera_sort").parse::<usize>().unwrap_or(0);
            sort_name_count(&mut cameras, cam_mode);
            sort_name_count(&mut lenses, cam_mode);
            let mut view = col().key("camera-view").w_full().grow(1.0).min_h(0.0).px(18.0).py(14.0).gap(10.0).fill(ui_main());
            view = view.child(row().w_full().center_y().child(ui_label(format!("相机  {}  ·  镜头 {}", cameras.len(), lenses.len()), 16.0, 700.0, ui_text())).child(rune::el().grow(1.0)).child(rail_sort_pill(s, "camera_sort", "相机", ["名称升序", "名称降序", "数量升序", "数量降序"])).child(rail_sort_pill(s, "location_sort", "地点", ["名称升序", "名称降序", "数量升序", "数量降序"])));
            let mut list = col().w_full().gap(8.0);
            list = list.child(ui_label("相机型号", 11.0, 700.0, ui_muted()));
            for (idx, (name, count)) in cameras.iter().take(40).enumerate() {
                let camera = name.clone();
                list = list.child(
                    row().key(format!("camera-card-{idx}")).role("button").w_full().h(40.0).px(12.0).gap(10.0).center_y().radius(9.0).fill(ui_tile()).border(1.0, ui_border())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::camera_file_ids(&db, &camera) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.calendar_day.replace(None);
                                st.screen_mode.set(0);
                                apply_filters(st);
                            }
                        })
                        .child(ui_label("◐", 13.0, 400.0, ui_accent()))
                        .child(ui_label(if name.trim().is_empty() { "未知相机".to_string() } else { name.clone() }, 12.0, 500.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(ui_label(format!("{count} 个文件"), 10.5, 400.0, ui_muted())),
                );
            }
            list = list.child(ui_label("镜头型号", 11.0, 700.0, ui_muted()));
            for (idx, (name, count)) in lenses.iter().take(40).enumerate() {
                let lens = name.clone();
                list = list.child(
                    row().key(format!("lens-card-{idx}")).role("button").w_full().h(40.0).px(12.0).gap(10.0).center_y().radius(9.0).fill(ui_tile()).border(1.0, ui_border())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::lens_file_ids(&db, &lens) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.calendar_day.replace(None);
                                st.screen_mode.set(0);
                                apply_filters(st);
                            }
                        })
                        .child(ui_label("◉", 13.0, 400.0, ui_accent()))
                        .child(ui_label(if name.trim().is_empty() { "未知镜头".to_string() } else { name.clone() }, 12.0, 500.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(ui_label(format!("{count} 个文件"), 10.5, 400.0, ui_muted())),
                );
            }
            // Lap `Location.vue`: grouped location strings (geo_name, else admin1 + cc) filter the grid.
            let mut locations = lap_core::location_info(&db).unwrap_or_default();
            sort_name_count(&mut locations, settings_extra_value(s, "location_sort").parse::<usize>().unwrap_or(0));
            list = list.child(ui_label(format!("地点  {}", locations.len()), 11.0, 700.0, ui_muted()));
            for (idx, (name, count)) in locations.iter().take(40).enumerate() {
                let location = name.clone();
                list = list.child(
                    row().key(format!("location-card-{idx}")).role("button").w_full().h(40.0).px(12.0).gap(10.0).center_y().radius(9.0).fill(ui_tile())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if let Ok(ids) = lap_core::location_file_ids(&db, &location) {
                                st.custom_filter_ids.replace(Some(ids));
                                st.calendar_day.replace(None);
                                st.screen_mode.set(0);
                                apply_filters(st);
                            }
                        })
                        .child(ui_label("⌖", 13.0, 400.0, ui_accent()))
                        .child(ui_label(if name.trim().is_empty() { "未知地点".to_string() } else { name.clone() }, 12.0, 500.0, ui_text()))
                        .child(rune::el().grow(1.0))
                        .child(ui_label(format!("{count} 个文件"), 10.5, 400.0, ui_muted())),
                );
            }
            view.child(col().w_full().grow(1.0).scroll(ScrollSpec { stick_bottom: false }).child(list))
        }
        _ => col().key("screen-empty").w_full().grow(1.0).center().child(ui_label("所有文件", 14.0, 500.0, ui_muted())),
    }
}

fn lap_bulk_ids(s: &AppState) -> Vec<i64> {
    let set = s.multi_selected.borrow();
    if !set.is_empty() {
        let mut ids: Vec<i64> = set.iter().copied().collect();
        ids.sort_unstable();
        ids
    } else {
        s.records.borrow().get(s.selected_file.get()).map(|r| vec![r.id]).unwrap_or_default()
    }
}

fn selected_record_id(s: &AppState) -> Option<(usize, i64)> {
    let idx = s.selected_file.get();
    s.records.borrow().get(idx).map(|r| (idx, r.id))
}

fn apply_favorite_selected(s: &mut AppState, next: bool) {
    let Some((idx, id)) = selected_record_id(s) else { return; };
    let db = s.db_path.borrow().clone();
    if lap_core::set_file_favorite(&db, id, next).is_ok() {
        if let Some(rec) = s.records.borrow_mut().get_mut(idx) { rec.is_favorite = next; }
        if s.viewer_open.get() { s.viewer_favorite.set(next); }
        xmp_sync(s, id, Some(next), None, None);
    }
}

fn apply_rating_selected(s: &mut AppState, rating: u8) {
    let Some((idx, id)) = selected_record_id(s) else { return; };
    let db = s.db_path.borrow().clone();
    if lap_core::set_file_rating(&db, id, rating as i64).is_ok() {
        if let Some(rec) = s.records.borrow_mut().get_mut(idx) { rec.rating = Some(rating as i64); }
        if s.viewer_open.get() { s.viewer_rating.set(rating); }
        xmp_sync(s, id, None, Some(rating), None);
    }
}

fn apply_culling_selected(s: &mut AppState, culling: u8) {
    let Some((idx, id)) = selected_record_id(s) else { return; };
    let db = s.db_path.borrow().clone();
    let db_value = if culling == 0 { None } else { Some(culling as i64) };
    if lap_core::set_file_culling_flag(&db, id, db_value).is_ok() {
        if let Some(rec) = s.records.borrow_mut().get_mut(idx) { rec.culling_flag = db_value; }
        s.viewer_culling.set(culling.min(2));
        xmp_sync_culling(s, id, Some(culling.min(2)));
    }
}

fn apply_tag_selected(s: &mut AppState, tag: &str) {
    let Some((_, id)) = selected_record_id(s) else { return; };
    let db = s.db_path.borrow().clone();
    match lap_core::TagStore::apply_to_files(&db, &[id], tag) {
        Ok(n) => {
            xmp_sync_tags(s, id);
            *s.dialog_result.borrow_mut() = format!("标签 {tag}: {n}");
        }
        Err(e) => *s.dialog_result.borrow_mut() = format!("标签错误: {e}"),
    }
}

fn lap_bulk_run(s: &mut AppState, action: u8) {
    let ids = lap_bulk_ids(s);
    let db = s.db_path.borrow().clone();
    let mut result = String::new();
    match action {
        1 => {
            let mut n = 0;
            for id in &ids { if lap_core::set_file_favorite(&db, *id, true).is_ok() { n += 1; xmp_sync(s, *id, Some(true), None, None); } }
            result = format!("批量收藏 {n} 个文件");
        }
        2 => {
            let mut n = 0;
            for id in &ids { if lap_core::set_file_rating(&db, *id, 5).is_ok() { n += 1; xmp_sync(s, *id, None, Some(5), None); } }
            result = format!("批量评分 ★5：{n} 个文件");
        }
        5 => {
            let mut n = 0;
            for id in &ids { if lap_core::set_file_favorite(&db, *id, false).is_ok() { n += 1; xmp_sync(s, *id, Some(false), None, None); } }
            result = format!("批量取消收藏 {n} 个文件");
        }
        6 | 7 => {
            let ratings: std::collections::HashMap<i64, i64> = s.records.borrow().iter().map(|r| (r.id, r.rating.unwrap_or(0))).collect();
            let mut n = 0;
            for id in &ids {
                let cur = ratings.get(id).copied().unwrap_or(0);
                let next = if action == 6 { (cur + 1).min(5) } else { (cur - 1).max(0) };
                if lap_core::set_file_rating(&db, *id, next).is_ok() { n += 1; xmp_sync(s, *id, None, Some(next as u8), None); }
            }
            result = if action == 6 { format!("批量评分 +1：{n} 个文件") } else { format!("批量评分 -1：{n} 个文件") };
        }
        3 => {
            let tag = { let t = s.tag_filter_edit.text.trim().to_string(); if t.is_empty() { "选中".to_string() } else { t } };
            result = match lap_core::TagStore::apply_to_files(&db, &ids, &tag) {
                Ok(n) => {
                    for id in &ids {
                        xmp_sync_tags(s, *id);
                    }
                    format!("批量加标签 {tag}: {n}")
                }
                Err(e) => format!("批量标签错误: {e}"),
            };
        }
        4 => {
            let mut items: Vec<(i64, PathBuf)> = Vec::new();
            for id in &ids {
                if let Ok(Some(path)) = lap_core::original_file_path(&db, *id) {
                    items.push((*id, path));
                }
            }
            let trash_dir = s.trash_dir.as_ref().clone();
            result = match lap_core::delete_group(&db, &items, &[], lap_core::DeleteDecision::Trash, |src| {
                lap_core::fs_mutation_guard(src)?;
                std::fs::create_dir_all(&trash_dir).map_err(|e| format!("create trash: {e}"))?;
                let base = src.file_name().and_then(|n| n.to_str()).unwrap_or("deleted");
                let mut dest = trash_dir.join(base);
                let mut suffix = 1u32;
                while dest.exists() { dest = trash_dir.join(format!("{suffix}-{base}")); suffix += 1; }
                std::fs::rename(src, &dest).map_err(|e| format!("trash: {e}"))?;
                if let Some(sidecar) = lap_core::XmpSidecar::read_path(src) {
                    let _ = std::fs::rename(&sidecar, lap_core::XmpSidecar::path_for(&dest));
                }
                Ok(())
            }) {
                Ok(out) => format!("批量删除到回收站: {} 个", out.deleted.len()),
                Err(e) => format!("批量删除错误: {e}"),
            };
        }
        _ => {}
    }
    *s.dialog_result.borrow_mut() = result.clone();
    *s.search_status.borrow_mut() = result;
    s.multi_selected.borrow_mut().clear();
    apply_filters(s);
}

fn lap_bulk_bar(s: &AppState) -> El {
    let selected = s.multi_selected.borrow();
    let n = selected.len();
    let total: i64 = s.records.borrow().iter().filter(|r| selected.contains(&r.id)).map(|r| r.size.unwrap_or(0)).sum();
    drop(selected);
    row().key("bulk-bar").role("bulk-bar").absolute(380.0, 52.0).h(40.0).px(12.0).gap(8.0).center_y().radius(10.0).fill(ui_side()).border(1.0, ui_accent()).shadow(12.0, 24.0, ui_shadow())
        .child(ui_label(format!("已选 {n} 项 · 共 {}", human_bytes(total)), 12.0, 600.0, ui_text()))
        .child(lap_pill("bulk-favorite", "♥ 收藏".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 1)))
        .child(lap_pill("bulk-unfavorite", "取消收藏".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 5)))
        .child(lap_pill("bulk-rate-up", "★+1".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 6)))
        .child(lap_pill("bulk-rate-down", "★-1".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 7)))
        .child(lap_pill("bulk-rate5", "★5".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 2)))
        .child(lap_pill("bulk-tag", "标签".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 3)))
        .child(lap_pill("bulk-delete", "移到回收站".to_string(), false, |st: &mut AppState, _| lap_bulk_run(st, 4)))
        .child(lap_pill("bulk-clear", "取消".to_string(), false, |st: &mut AppState, _| st.multi_selected.borrow_mut().clear()))
}

fn lap_context_menu(s: &AppState, cid: i64) -> El {
    let recs = s.records.borrow();
    let Some((idx, rec)) = recs.iter().enumerate().find(|(_, r)| r.id == cid) else { return rune::el(); };
    let name = rec.name.clone();
    let rating = rec.rating.unwrap_or(0);
    let fav = rec.is_favorite;
    drop(recs);
    col().key("context-menu").role("context-menu").absolute(760.0, 120.0).w(210.0).px(8.0).py(8.0).gap(2.0).radius(12.0).fill(ui_side()).border(1.0, ui_accent()).shadow(16.0, 32.0, ui_shadow())
        .child(ui_label(name, 11.5, 600.0, ui_muted()))
        .child(lap_context_item("context-open", "打开查看器", move |st: &mut AppState, _tx| {
            st.selected_file.set(idx);
            if let Some(r) = st.records.borrow().get(idx) {
                st.viewer_favorite.set(r.is_favorite);
                st.viewer_rating.set(r.rating.unwrap_or(0).clamp(0, 5) as u8);
                st.viewer_culling.set(r.culling_flag.unwrap_or(0).clamp(0, 2) as u8);
            }
            st.viewer_open.set(true);
            st.context_file.set(None);
        }))
        .child(lap_context_item("context-favorite", if fav { "取消收藏" } else { "收藏" }, move |st: &mut AppState, _tx| {
            let db = st.db_path.borrow().clone();
            if lap_core::set_file_favorite(&db, cid, !fav).is_ok() {
                if let Some(r) = st.records.borrow_mut().iter_mut().find(|r| r.id == cid) {
                    r.is_favorite = !fav;
                }
                xmp_sync(st, cid, Some(!fav), None, None);
            }
            st.context_file.set(None);
        }))
        .child({
            let mut stars = row().key("context-ratings").w_full().gap(2.0);
            for n in 1..=5i64 {
                stars = stars.child(
                    rune::el().key(format!("context-rating-{n}")).role("button").w(30.0).h(26.0).center().radius(6.0)
                        .fill(if rating == n { ui_control() } else { ui_side() }).border(1.0, ui_border())
                        .on_press(move |st: &mut AppState, _tx: &mut Tx| {
                            let db = st.db_path.borrow().clone();
                            if lap_core::set_file_rating(&db, cid, n).is_ok() {
                                if let Some(r) = st.records.borrow_mut().iter_mut().find(|r| r.id == cid) {
                                    r.rating = Some(n);
                                }
                                xmp_sync(st, cid, None, Some(n as u8), None);
                            }
                            st.context_file.set(None);
                        })
                        .child(ui_label(format!("★{n}"), 11.0, 500.0, if rating == n { ui_accent() } else { ui_text() })),
                );
            }
            stars
        })
        .child(lap_context_item("context-tag", "添加标签", move |st: &mut AppState, _tx| {
            let db = st.db_path.borrow().clone();
            let tag = { let t = st.tag_filter_edit.text.trim().to_string(); if t.is_empty() { "选中".to_string() } else { t } };
            *st.dialog_result.borrow_mut() = match lap_core::TagStore::apply_to_files(&db, &[cid], &tag) {
                Ok(n) => {
                    xmp_sync_tags(st, cid);
                    format!("标签 {tag}: {n}")
                }
                Err(e) => format!("标签错误: {e}"),
            };
            st.context_file.set(None);
        }))
        .child(lap_context_item("context-reveal", "在访达中显示", move |st: &mut AppState, _tx| {
            let db = st.db_path.borrow().clone();
            if let Ok(Some(path)) = lap_core::original_file_path(&db, cid) {
                let _ = std::process::Command::new("open").args(["-R", &path.to_string_lossy()]).status();
            }
            st.context_file.set(None);
        }))
        .child(lap_context_item("context-copy", "复制", move |st: &mut AppState, tx: &mut Tx| {
            let ids = context_ids(st, cid);
            copy_ids_to_clipboard(st, tx, &ids, false);
            st.context_file.set(None);
        }))
        .child(lap_context_item("context-copy-path", "复制路径", move |st: &mut AppState, tx: &mut Tx| {
            let ids = context_ids(st, cid);
            copy_ids_to_clipboard(st, tx, &ids, true);
            st.context_file.set(None);
        }))
        .child(lap_context_item("context-move", "移动到", move |st: &mut AppState, _tx| {
            let db = st.db_path.borrow().clone();
            let ids = context_ids(st, cid);
            *st.pending_import.borrow_mut() = ids.iter().filter_map(|id| lap_core::original_file_path(&db, *id).ok().flatten()).collect();
            st.import_move.set(true);
            st.context_file.set(None);
            st.dialog.set(1);
        }))
        .child(lap_context_item("context-external", "用外部应用打开", move |st: &mut AppState, _tx| {
            st.context_file.set(None);
            external_open_selected(st);
        }))
        .child(lap_context_item("context-refresh", "刷新信息", move |st: &mut AppState, _tx| {
            st.context_file.set(None);
            apply_filters(st);
            *st.external_open_status.borrow_mut() = format!("Refresh: 已重新加载 {} 个文件", st.records.borrow().len());
        }))
        .child(lap_context_item("context-set-cover", "设为相册封面", move |st: &mut AppState, _tx| {
            st.context_file.set(None);
            let db = st.db_path.borrow().clone();
            let record = st.records.borrow().get(st.selected_file.get()).map(|r| (r.id, r.folder_id, r.name.clone()));
            let note = match record {
                Some((fid, folder_id, name)) => match lap_core::folder_album_id(&db, folder_id) {
                    Ok(album_id) => match lap_core::album_set_cover(&db, album_id, fid) {
                        Ok(true) => format!("相册封面: 已设为 {name}"),
                        Ok(false) => "相册封面: 相册不存在".to_string(),
                        Err(error) => format!("相册封面错误: {error}"),
                    },
                    Err(error) => format!("相册封面错误: {error}"),
                },
                None => "相册封面: 未选择文件".to_string(),
            };
            *st.external_open_status.borrow_mut() = note;
            refresh_ui_sidebar(st);
        }))
        .child(lap_context_item("context-add-collection", "添加到合集", move |st: &mut AppState, _tx| {
            st.multi_selected.borrow_mut().clear();
            *st.dialog_result.borrow_mut() = String::new();
            st.dialog.set(20);
        }))
        .child(lap_context_item("context-refresh-info", "刷新文件信息", move |st: &mut AppState, _tx| {
            st.multi_selected.borrow_mut().clear();
            *st.dialog_result.borrow_mut() = String::new();
            st.dialog.set(21);
        }))
        .child(lap_context_item("context-delete", "移到回收站", move |st: &mut AppState, _tx| {
            st.selected_file.set(idx);
            st.dialog_force_permanent.set(false);
            st.dialog.set(3);
            st.context_file.set(None);
        }))
}

fn lap_context_item(key: &'static str, label: &'static str, on: impl Fn(&mut AppState, &mut Tx) + 'static) -> El {
    row().key(key).role("button").w_full().h(28.0).px(8.0).center_y().radius(6.0).hover(ui_control()).on_press(on).child(ui_label(label, 12.0, 500.0, ui_text()))
}

fn lap_main_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let selected_nav = s.selected_nav.get();
    let visible_count = s.records.borrow().len();
    let sidebar_text = s.sidebar.borrow().clone();
    let selected_file = s.selected_file.get();
    let viewer_open = s.viewer_open.get();
    if !viewer_open {
        s.viewer_record_id.set(-1);
        s.viewer_pan.set((0.0, 0.0));
        s.viewer_motion_active.set(false);
        s.viewer_live_mode.set(false);
    }
    if !viewer_open && s.viewer_video.borrow().is_some() {
        *s.viewer_video.borrow_mut() = None;
        s.video_autoplay_id.set(0);
    }
    let selected_name = sidebar_text
        .lines()
        .nth(selected_nav)
        .map(|line| lap_sidebar_parts(line).1)
        .unwrap_or_else(|| "所有文件".to_string());

    // Left sidebar: search, album/folder rows, collections.
    let mut sidebar = col()
        .key("lap-sidebar")
        .w(236.0)
        .h_full()
        .py(12.0)
        .gap(6.0)
        .fill(ui_side())
        .clip_rounded(0.0)
        .border_sides([0.0, 1.0, 0.0, 0.0], ui_border())
        .child(
            row()
                .w_full()
                .px(10.0)
                .h(30.0)
                .center_y()
                .gap(4.0)
                .on_press(|st: &mut AppState, _tx: &mut Tx| st.dialog.set(7))
                .child(ui_label("Default Library ⌄", 13.0, 600.0, ui_text()))
                .child(rune::el().grow(1.0)),
        )
        .child(
            row()
                .w_full()
                .px(12.0)
                .h(24.0)
                .center_y()
                .gap(4.0)
                .child(ui_label("相册 (1)", 11.0, 500.0, ui_muted()))
                .child(rune::el().grow(1.0))
                .child(rune::el().key("sidebar-album-plus").role("button").size(20.0, 20.0).center().radius(5.0)
                    .on_press(|st: &mut AppState, _tx: &mut Tx| st.dialog.set(6))
                    .child(ui_label("+", 13.0, 500.0, ui_muted())))
                .child(rune::el().key("sidebar-album-more").role("button").size(20.0, 20.0).center().radius(5.0)
                    .on_press(|st: &mut AppState, _tx: &mut Tx| st.dialog.set(4))
                    .child(ui_label("…", 12.0, 500.0, ui_muted()))),
        )
        .child(
            row()
                .key("folder-search")
                .mx(10.0)
                .h(30.0)
                .px(9.0)
                .gap(6.0)
                .center_y()
                .radius(15.0)
                .fill(ui_control())
                .border(1.0, ui_border())
                .child(ui_label("⌕", 13.0, 400.0, ui_muted()))
                .child(
                    text_input(&s.folder_search_edit, TextStyle::new(12.0, 400.0))
                        .key("search-field")
                        .role("search-field")
                        .label("搜索文件夹")
                        .color(ui_text())
                        .grow(1.0)
                        .on_edit(|state: &mut AppState| &mut state.folder_search_edit),
                ),
        );

    let mut tree = col().key("lap-folder-tree").w_full().gap(1.0).px(8.0).fill(ui_side());
    let mut collections: Vec<(usize, &str)> = Vec::new();
    for (index, line) in sidebar_text.lines().enumerate() {
        let (kind, _, _) = lap_sidebar_parts(line);
        if kind == "album" {
            tree = tree.child(lap_sidebar_row(index, line, selected_nav));
        } else if kind == "collection" {
            collections.push((index, line));
        }
    }
    let fq = s.folder_search_edit.text.trim().to_lowercase();
    let mut hide_below: Option<usize> = None;
    let mut tree_sig: u64 = 0xcbf29ce484222325;
    for (idx, frow) in s.folder_rows.iter().enumerate() {
        if !fq.is_empty() && !frow.name.to_lowercase().contains(&fq) {
            continue;
        }
        if fq.is_empty()
            && let Some(d) = hide_below
        {
            if frow.depth > d {
                continue;
            }
            hide_below = None;
        }
        let fid = frow.id;
        let has_child = s.folder_rows.get(idx + 1).is_some_and(|n| n.depth > frow.depth);
        let collapsed = fq.is_empty() && s.folder_collapsed.borrow().contains(&fid);
        tree_sig ^= fid as u64;
        tree_sig = tree_sig.wrapping_mul(0x100000001b3);
        tree_sig ^= ((frow.depth as u64) << 1) | collapsed as u64;
        tree_sig = tree_sig.wrapping_mul(0x100000001b3);
        if collapsed {
            hide_below = Some(frow.depth);
        }
        let glyph = if has_child { if collapsed { "›" } else { "⌄" } } else { " " };
        let selected = s.folder_selected.get() == Some(fid);
        tree = tree.child(
            row()
                .key(format!("folder-row-{}", fid))
                .role("folder-row")
                .h(25.0)
                .pl(4.0 + frow.depth as f32 * 14.0)
                .pr(6.0)
                .gap(4.0)
                .center_y()
                .radius(6.0)
                .fill(if selected { ui_control() } else { ui_side() })
                .hover(ui_control())
                .on_drag(move |state: &mut AppState, drag: &mut rune::Drag, _tx: &mut Tx| {
                    match drag.phase {
                        rune::Phase::Down => {
                            state.folder_drag_id.set(Some(fid));
                            state.folder_drag_dy.set(0.0);
                        }
                        rune::Phase::Move => state.folder_drag_dy.set(drag.dy),
                        rune::Phase::Up => {
                            // RAIL-02: drop a folder row onto a neighbour = move it into that folder (Lap folder tree drag/drop).
                            let dy = state.folder_drag_dy.get();
                            if dy.abs() >= 12.0 {
                                let offset = (dy / 25.0).round() as i64;
                                let rows = state.folder_rows.as_ref().clone();
                                if let Some(from) = rows.iter().position(|r| r.id == fid) {
                                    let target = from as i64 + offset;
                                    if target >= 0 && (target as usize) < rows.len() && target as usize != from {
                                        let t = &rows[target as usize];
                                        let db = state.db_path.borrow().clone();
                                        let album = lap_core::folder_album_id(&db, t.id).unwrap_or(1);
                                        let parent = lap_core::folder_path(&db, t.id).unwrap_or_default();
                                        let note = match lap_core::fs_mutation_guard(std::path::Path::new(&parent)) {
                                            Err(error) => format!("文件夹移动被拒绝: {error}"),
                                            Ok(()) => match lap_core::FolderOps::move_to(&db, fid, album, &parent) {
                                                Ok(path) => {
                                                    refresh_ui_sidebar(state);
                                                    apply_filters(state);
                                                    format!("文件夹已移动 → {path}")
                                                }
                                                Err(error) => format!("文件夹移动错误: {error}"),
                                            },
                                        };
                                        *state.external_open_status.borrow_mut() = note;
                                    }
                                }
                            }
                            state.folder_drag_id.set(None);
                        }
                    }
                })
                .on_press(move |state: &mut AppState, _tx: &mut Tx| {
                    if state.folder_drag_dy.get().abs() >= 12.0 {
                        return;
                    }
                    state.folder_selected.set(Some(fid));
                    apply_filters(state);
                    let _ = save_ui_state(state);
                })
                .drag_out(move |state: &AppState| folder_drag_out_item(state, fid))
                .on_drag_end(drag_out_end)
                .child(
                    rune::el()
                        .key(format!("folder-toggle-{fid}"))
                        .role("folder-toggle")
                        .size(15.0, 21.0)
                        .center()
                        .on_press(move |state: &mut AppState, _tx: &mut Tx| {
                            let mut c = state.folder_collapsed.borrow_mut();
                            if !c.remove(&fid) {
                                c.insert(fid);
                            }
                        })
                        .child(ui_label(glyph, 11.0, 500.0, ui_muted())),
                )
                .child(ui_label("▱", 10.0, 400.0, ui_muted()))
                .child(
                    col()
                        .grow(1.0)
                        .min_w(0.0)
                        .clip_rounded(0.0)
                        .child(ui_label(frow.name.clone(), 11.5, 400.0, ui_text())),
                )
                .child(ui_label(if frow.count > 0 { frow.count.to_string() } else { String::new() }, 10.0, 400.0, ui_muted())),
        );
    }
    sidebar = sidebar.child(
        col()
            .key(format!("folder-scroll-{tree_sig:x}"))
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .fill(ui_side())
            .clip_rounded(0.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .gap(0.0)
            .child(tree),
    );
    sidebar = sidebar.child(
        col()
            .key("sidebar-collections")
            .w_full()
            .fill(ui_side())
            .clip_rounded(0.0)
            .gap(2.0)
            .child(
                row()
                    .w_full()
                    .px(10.0)
                    .pt(8.0)
                    .gap(4.0)
                    .center_y()
                    .child(ui_label("合集", 11.0, 500.0, ui_muted()))
                    .child(rune::el().grow(1.0))
                    .child(rune::el().key("sidebar-collection-plus").role("button").size(20.0, 20.0).center().radius(5.0)
                        .on_press(|st: &mut AppState, _tx: &mut Tx| st.dialog.set(5))
                        .child(ui_label("+", 13.0, 500.0, ui_muted())))
                    .child(rune::el().key("sidebar-collection-more").role("button").size(20.0, 20.0).center().radius(5.0)
                        .on_press(|st: &mut AppState, _tx: &mut Tx| st.dialog.set(4))
                        .child(ui_label("…", 12.0, 500.0, ui_muted()))),
            )
            .child({
                let mut list = col().w_full().px(8.0).gap(1.0).fill(ui_side()).clip_rounded(0.0);
                if collections.is_empty() {
                    list = list.child(
                        col()
                            .w_full()
                            .px(8.0)
                            .py(8.0)
                            .gap(2.0)
                            .child(ui_label("合集为空", 10.5, 400.0, ui_muted()))
                            .child(ui_label("将文件拖放到这里", 10.5, 400.0, ui_muted())),
                    );
                } else {
                    for (index, line) in collections {
                        list = list.child(lap_sidebar_row(index, line, selected_nav));
                    }
                }
                list
            }),
    );

    // Main top bar: breadcrumb + Lap-style filter pills + zoom/view glyphs.
    let flag_labels = ["标记", "已评级", "收藏"];
    let date_labels = ["日期", "2024+", "2024前"];
    let selected_folder_name = s
        .folder_selected
        .get()
        .and_then(|id| s.folder_rows.iter().find(|r| r.id == id).map(|r| r.name.clone()));
    let breadcrumb = match &selected_folder_name {
        Some(folder) => format!("…  ›  {selected_name}  ›  {folder}"),
        None => format!("…  ›  {selected_name}"),
    };
    let filter_active = s.flag_index.get() > 0
        || s.file_kind.get() > 0 || s.rating_min.get() > 0 || s.fav_only.get()
        || s.date_index.get() > 0
        || s.folder_selected.get().is_some()
        || !s.tag_filter_edit.text.trim().is_empty()
        || !s.collection_filter_edit.text.trim().is_empty();
    let top_bar = if viewer_open {
        let filename = s.records.borrow().get(selected_file).map(|r| r.name.clone()).unwrap_or_default();
        row()
            .key("viewer-topbar")
            .w_full()
            .h(46.0)
            .px(14.0)
            .gap(10.0)
            .center_y()
            .fill(ui_main())
            .border_sides([0.0, 0.0, 1.0, 0.0], ui_border())
            .child(
                rune::el()
                    .key("viewer-close")
                    .role("viewer-button")
                    .size(28.0, 28.0)
                    .center()
                    .radius(8.0)
                    .fill(ui_control())
                    .on_press(|state: &mut AppState, _tx: &mut Tx| {
                        state.viewer_open.set(false);
                        state.viewer_fullscreen.set(false);
                    })
                    .child(ui_label("←", 15.0, 500.0, ui_text())),
            )
            .child(ui_label(filename, 12.5, 600.0, ui_text()))
            .child(ui_label(format!("{} / {}", selected_file + 1, visible_count), 11.0, 400.0, ui_muted()))
            .child(rune::el().grow(1.0))
            .child(
                rune::el().key("viewer-prev").role("viewer-button").px(8.0).h(28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    let n = state.records.borrow().len();
                    if n > 0 { state.selected_file.set(if state.selected_file.get() == 0 { n - 1 } else { state.selected_file.get() - 1 }); }
                }).child(ui_label("‹", 18.0, 400.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-next").role("viewer-button").px(8.0).h(28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    let n = state.records.borrow().len();
                    if n > 0 { state.selected_file.set((state.selected_file.get() + 1) % n); }
                }).child(ui_label("›", 18.0, 400.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-rotate").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_rotate.set((state.viewer_rotate.get() + 90) % 360);
                }).child(ui_label("↻", 16.0, 400.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-zoom-out").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_zoom.set((state.viewer_zoom.get() / 1.25).max(0.25));
                }).child(ui_label("⌕-", 13.0, 400.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-zoom").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_zoom.set((state.viewer_zoom.get() * 1.25).min(8.0));
                }).child(ui_label("⌕+", 13.0, 400.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-fit").role("viewer-button").px(8.0).h(28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_zoom.set(1.0);
                    state.viewer_rotate.set(0);
                }).child(ui_label("适应", 11.0, 500.0, ui_text())),
            )
            .child(
                rune::el().key("viewer-favorite").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    let next = !state.viewer_favorite.get();
                    state.viewer_favorite.set(next);
                    let idx = state.selected_file.get();
                    let id = state.records.borrow().get(idx).map(|r| r.id);
                    if let Some(id) = id {
                        let db = state.db_path.borrow().clone();
                        let _ = lap_core::set_file_favorite(&db, id, next);
                        if let Some(record) = state.records.borrow_mut().get_mut(idx) { record.is_favorite = next; }
                        xmp_sync(state, id, Some(next), None, None);
                    }
                }).child(ui_label("♡", 16.0, 400.0, if s.viewer_favorite.get() { ui_accent() } else { ui_text() })),
            )
            .child(
                rune::el().key("viewer-rating").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    let next = (state.viewer_rating.get() + 1) % 6;
                    state.viewer_rating.set(next);
                    let idx = state.selected_file.get();
                    let id = state.records.borrow().get(idx).map(|r| r.id);
                    if let Some(id) = id {
                        let db = state.db_path.borrow().clone();
                        let _ = lap_core::set_file_rating(&db, id, next as i64);
                        if let Some(record) = state.records.borrow_mut().get_mut(idx) { record.rating = Some(next as i64); }
                        xmp_sync(state, id, None, Some(next), None);
                    }
                }).child(ui_label("★", 16.0, 400.0, if s.viewer_rating.get() > 0 { ui_accent() } else { ui_text() })),
            )
            .child(
                rune::el().key("viewer-culling").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    let next = (state.viewer_culling.get() + 1) % 3;
                    state.viewer_culling.set(next);
                    let idx = state.selected_file.get();
                    let id = state.records.borrow().get(idx).map(|r| r.id);
                    if let Some(id) = id {
                        let db = state.db_path.borrow().clone();
                        let db_value = if next == 0 { None } else { Some(next as i64) };
                        let _ = lap_core::set_file_culling_flag(&db, id, db_value);
                        if let Some(record) = state.records.borrow_mut().get_mut(idx) { record.culling_flag = db_value; }
                        xmp_sync_culling(state, id, Some(next));
                    }
                }).child(ui_label(match s.viewer_culling.get() { 1 => "⚑", 2 => "⊘", _ => "⚐" }, 16.0, 400.0, if s.viewer_culling.get() > 0 { ui_accent() } else { ui_text() })),
            )
            .child(
                rune::el().key("viewer-fullscreen").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_fullscreen.set(!state.viewer_fullscreen.get());
                }).child(ui_label("⛶", 15.0, 400.0, if s.viewer_fullscreen.get() { ui_accent() } else { ui_text() })),
            )
            .child(
                rune::el().key("viewer-close-x").role("viewer-button").size(28.0, 28.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                    state.viewer_open.set(false);
                    state.viewer_fullscreen.set(false);
                }).child(ui_label("×", 16.0, 400.0, ui_text())),
            )
    } else {
        row()
        .key("lap-topbar")
        .w_full()
        .h(46.0)
        .px(14.0)
        .gap(8.0)
        .center_y()
        .fill(ui_main())
        .child(ui_label("▱  ", 12.0, 400.0, ui_muted()))
        .child(ui_label(if s.screen_mode.get() != 0 { lap_screen_title(s.screen_mode.get()).to_string() } else { breadcrumb }, 12.0, 500.0, ui_text()))
        .child(rune::el().grow(1.0))
        .child(lap_pill("filter-control", "▦ 全部 ⌄".to_string(), filter_active, |state: &mut AppState, _tx| {
            state.filter_index.set(0);
            state.flag_index.set(0);
            state.date_index.set(0);
            state.folder_selected.set(None);
            state.custom_filter_ids.replace(None);
            state.calendar_day.replace(None);
            state.tag_filter_edit.text.clear();
            state.collection_filter_edit.text.clear();
            apply_filters(state);
            let _ = save_ui_state(state);
        }))
        .child(lap_pill("date-filter", format!("◷ {} ⌄", date_labels[s.date_index.get() as usize % 3]), s.date_index.get() > 0, |state: &mut AppState, _tx| {
            state.date_index.set((state.date_index.get() + 1) % 3);
            apply_filters(state);
            let _ = save_ui_state(state);
        }))
        .child(lap_pill("flag-filter", format!("⚑ {} ⌄", flag_labels[s.flag_index.get() as usize % 3]), s.flag_index.get() > 0, |state: &mut AppState, _tx| {
            state.flag_index.set((state.flag_index.get() + 1) % 3);
            apply_filters(state);
            let _ = save_ui_state(state);
        }))
        .child(lap_pill("filter-panel-toggle", format!("⚙ 筛选{} ⌄", if filter_active { " •" } else { "" }), s.filter_panel_open.get() || filter_active, |state: &mut AppState, _tx| {
            let next = !state.filter_panel_open.get();
            state.filter_panel_open.set(next);
            if next { state.sort_menu_open.set(false); }
        }))
        .child(lap_pill("sort-control", format!("↕ {} {} ⌄", SORT_DIM_LABELS[sort_dim_of(s.sort_index.get() as usize)], if sort_dir_of(s.sort_index.get() as usize) == 1 { "↓" } else { "↑" }), s.sort_menu_open.get(), |state: &mut AppState, _tx| {
            let next = !state.sort_menu_open.get();
            state.sort_menu_open.set(next);
            if next { state.filter_panel_open.set(false); }
        }))
        .child(lap_pill("folder-filter", format!("▱ {} ⌄", selected_folder_name.as_deref().unwrap_or("文件夹")), selected_folder_name.is_some(), |state: &mut AppState, _tx| {
            let ids: Vec<i64> = state.folder_rows.iter().map(|r| r.id).collect();
            let next = match state.folder_selected.get() {
                None => ids.first().copied(),
                Some(cur) => ids.iter().position(|&x| x == cur).and_then(|i| ids.get(i + 1).copied()),
            };
            state.folder_selected.set(next);
            apply_filters(state);
            let _ = save_ui_state(state);
        }))
        .child(lap_icon_btn("grid-smaller", "−", false, |state: &mut AppState, _tx| {
            state.grid_size.set((state.grid_size.get() - 30.0).max(150.0));
        }))
        .child(ui_label("●───", 10.0, 400.0, ui_muted()))
        .child(lap_icon_btn("grid-larger", "+", false, |state: &mut AppState, _tx| {
            state.grid_size.set((state.grid_size.get() + 30.0).min(330.0));
        }))
        // Lap grid size slider (`grid.sizePosition`): drag maps 150..=330 pt; saved 400 ms after the last move.
        .child(row().key("grid-size-slider").role("slider").w(110.0).h(16.0).gap(1.0).center_y()
            .on_drag(|state: &mut AppState, drag: &mut rune::Drag, tx: &mut Tx| {
                let f = (drag.x / drag.w.max(1.0)).clamp(0.0, 1.0);
                state.grid_size.set(150.0 + f * 180.0);
                state.grid_size_save_at.set(state.clock_now.get() + 0.4);
                tx.wake_after(Duration::from_millis(450));
            })
            .child(rune::el().key("grid-size-slider-fill").w((((s.grid_size.get() - 150.0) / 180.0).clamp(0.0, 1.0) * 110.0).max(2.0)).h(6.0).radius(3.0).fill(ui_accent()))
            .child(rune::el().key("grid-size-slider-knob").w(12.0).h(12.0).radius(6.0).fill(ui_text()).absolute((((s.grid_size.get() - 150.0) / 180.0).clamp(0.0, 1.0)) * 98.0, 2.0)))
        .child(lap_icon_btn("view-grid", "▦", s.view_mode.get() == 0, |state: &mut AppState, _tx| {
            state.view_mode.set(0);
            state.list_view.set(false);
        }))
        .child(lap_icon_btn("view-list", "☰", s.view_mode.get() == 1, |state: &mut AppState, _tx| {
            state.view_mode.set(1);
            state.list_view.set(true);
        }))
        .child(lap_icon_btn("view-map", "◉", s.view_mode.get() == 2, |state: &mut AppState, _tx| {
            state.view_mode.set(2);
        }))
        .child(lap_icon_btn("toggle-info", "ⓘ", s.info_open.get(), |state: &mut AppState, _tx| {
            state.info_open.set(!state.info_open.get());
        }))
        .child(lap_icon_btn("open-import", "⤓", s.dialog.get() == 1, |state: &mut AppState, _tx| state.dialog.set(1)))
        .child(lap_icon_btn("open-metadata", "✎", s.dialog.get() == 2, |state: &mut AppState, _tx| open_metadata_dialog(state)))
        .child(lap_icon_btn("open-batch-rename", "⇶", s.dialog.get() == 19, |state: &mut AppState, _tx| open_batch_rename_dialog(state)))
        .child(lap_icon_btn("open-delete", "⌦", s.dialog.get() == 3, |state: &mut AppState, _tx| state.dialog.set(3)))
        .child(lap_icon_btn("open-settings", "⚙", s.dialog.get() == 4, |state: &mut AppState, _tx| state.dialog.set(4)))
    };

    // Thumbnail grid with real cached images; rows are uniform-height for every style
    // (masonry packs columns and windows by y band) so the 12-row scroll window stays valid.
    let style = grid_style(s);
    let cell_h = grid_cell_h(s);
    let gap = grid_gap(s);
    let (cols, row_stride, total_rows) = grid_metrics(s);
    let total = s.records.borrow().len();
    let scroll_row = if s.scroll_y > 0.0 && !s.window_mode {
        ((s.scroll_y / row_stride).floor() as usize).min(total_rows.saturating_sub(1))
    } else {
        ((grid_scroll_offset_px() / row_stride).floor() as usize).min(total_rows.saturating_sub(1))
    };
    let mut window_start = if s.scroll_y > 0.0 && !s.window_mode {
        scroll_row.saturating_sub(GRID_WINDOW_ROWS / 2)
    } else {
        s.grid_top_row.get()
    };
    if total_rows > GRID_WINDOW_ROWS {
        window_start = window_start.min(total_rows - GRID_WINDOW_ROWS);
    } else {
        window_start = 0;
    }
    let window_end = (window_start + GRID_WINDOW_ROWS).min(total_rows);
    let mut grid = col().key("grid-content").w_full().gap(gap);
    if window_start > 0 {
        grid = grid.child(
            rune::el()
                .key("grid-spacer-top")
                .w_full()
                .h((window_start as f32 * row_stride - gap).max(0.0)),
        );
    }
    match style {
        2 => {
            let GridLayout::Rows(layout_rows) = grid_layout(s) else { unreachable!("justified layout") };
            let row_h = cell_h;
            for (r, &(start, len)) in layout_rows.iter().enumerate().skip(window_start).take(window_end - window_start) {
                let mut row_el = row().key(format!("file-row-{r}")).w_full().h(row_h).gap(gap);
                for i in start..start + len {
                    let w = (row_h * record_aspect(&s.records.borrow()[i])).clamp(row_h * 0.6, row_h * 2.2);
                    row_el = row_el.child(lap_grid_tile_sized(s, i, w, row_h, style));
                }
                grid = grid.child(row_el);
            }
        }
        3 => {
            let GridLayout::Masonry(placed, _) = grid_layout(s) else { unreachable!("masonry layout") };
            let band_top = window_start as f32 * row_stride;
            let band_h = GRID_WINDOW_ROWS as f32 * row_stride;
            let mut band = rune::el().key(format!("grid-masonry-band-{window_start}")).w_full().h(band_h).clip_rounded(0.0);
            for (i, &[x, y, w, h]) in placed.iter().enumerate() {
                if y + h <= band_top || y >= band_top + band_h {
                    continue;
                }
                band = band.child(lap_grid_tile_sized(s, i, w, h, style).absolute(x, y - band_top));
            }
            grid = grid.child(band);
        }
        _ => {
            for r in window_start..window_end {
                let mut row_el = row().key(format!("file-row-{r}")).w_full().gap(gap);
                for c in 0..cols {
                    let i = r * cols + c;
                    if i >= total {
                        break;
                    }
                    row_el = row_el.child(lap_grid_tile_sized(s, i, s.grid_size.get(), cell_h, style));
                }
                grid = grid.child(row_el);
            }
        }
    }
    if window_end < total_rows {
        grid = grid.child(
            rune::el()
                .key("grid-spacer-bottom")
                .w_full()
                .h(((total_rows - window_end) as f32 * row_stride - gap).max(0.0)),
        );
    }
    let content = if !viewer_open && s.screen_mode.get() == 6 {
        lap_search_view(s)
    } else if !viewer_open && s.screen_mode.get() != 0 {
        lap_screen_view(s)
    } else if viewer_open {
        let selected_record = s.records.borrow().get(selected_file.min(s.records.borrow().len().saturating_sub(1))).cloned();
        let current_record_id = selected_record.as_ref().map(|r| r.id).unwrap_or(-1);
        if s.viewer_record_id.get() != current_record_id {
            s.viewer_record_id.set(current_record_id);
            s.viewer_pan.set((0.0, 0.0));
            s.viewer_motion_active.set(false);
            s.viewer_live_mode.set(false);
            s.video_autoplay_id.set(0);
        }
        let is_video_record = selected_record.as_ref().is_some_and(|r| r.file_type == Some(2));
        let motion_available = selected_record.as_ref().is_some_and(|r| motion_video_len(s, r).is_some());
        let live_video_id = selected_record
            .as_ref()
            .filter(|r| r.file_type != Some(2))
            .and_then(|r| live_video_id_for(s, r.id));
        let show_video = is_video_record
            || (motion_available && s.viewer_motion_active.get())
            || (live_video_id.is_some() && s.viewer_live_mode.get());
        let video_player = sync_viewer_video(s, selected_record.as_ref());
        let mut canvas = col()
            .key("viewer-canvas")
            .w_full().grow(1.0).min_h(0.0).fill(viewer_bg(s)).clip_rounded(0.0).center().gap(10.0).px(12.0).py(10.0)
            .on_wheel(|s: &mut AppState, ev: rune::WheelEvent, _tx: &mut Tx| {
                if !s.viewer_open.get() { return false; }
                let delta = -ev.dy;
                if settings_extra_value(s, "mouse_wheel_mode").parse::<usize>().unwrap_or(1) == 0 {
                    let acc = s.viewer_wheel_accum.get() + delta;
                    let steps = (acc / 40.0).trunc();
                    if steps == 0.0 {
                        s.viewer_wheel_accum.set(acc);
                    } else {
                        let total = s.records.borrow().len();
                        if total > 0 {
                            let next = (s.selected_file.get() as i64 + steps as i64).clamp(0, total as i64 - 1) as usize;
                            s.selected_file.set(next);
                            let rec = s.records.borrow().get(next).cloned();
                            if let Some(rec) = rec {
                                s.viewer_rating.set(rec.rating.unwrap_or(0).clamp(0, 5) as u8);
                                s.viewer_favorite.set(rec.is_favorite);
                                s.viewer_culling.set(rec.culling_flag.unwrap_or(0).clamp(0, 2) as u8);
                            }
                        }
                        s.viewer_wheel_accum.set(acc - steps * 40.0);
                    }
                } else {
                    let factor = if delta > 0.0 { 1.1 } else { 1.0 / 1.1 };
                    s.viewer_zoom.set((s.viewer_zoom.get() * factor).clamp(0.25, 4.0));
                }
                true
            });
        let mut caption_primary = String::new();
        let mut caption_source = String::new();
        if let Some(record) = &selected_record {
            let idx = selected_file.min(s.thumb_paths.borrow().len().saturating_sub(1));
            let source_label: String;
            if show_video {
                source_label = if is_video_record {
                    format!("视频播放 ← {}", record.name)
                } else if motion_available && s.viewer_motion_active.get() {
                    format!("Motion Photo 动态片段 ← {}", record.name)
                } else {
                    format!("Live Photo 动态片段 ← {}", record.name)
                };
                // Lap `autoPlayVideo`: start once per record so Space can still pause it.
                if settings_extra_value(s, "auto_play_video") != "false" && s.video_autoplay_id.get() != record.id {
                    s.video_autoplay_id.set(record.id);
                    if let Some(v) = &video_player { v.play(); s.playback.borrow_mut().play(); }
                }
                if let Some(video) = &video_player {
                    canvas = canvas.child(
                        rune::el()
                            .key("motion-video")
                            .role("video")
                            .w(760.0)
                            .h(520.0)
                            .fill(ui_video_bg())
                            .video(video, SurfaceFit::Fit),
                    );
                    canvas = canvas.child(
                        row().key("video-controls").gap(10.0).center_y()
                            .child({
                                let dur_ms = s.playback.borrow().duration_ms.max(1) as f64;
                                let pos_ms = s.playback.borrow().position_ms as f64;
                                let frac = (pos_ms / dur_ms).clamp(0.0, 1.0);
                                let mut track = row().key("viewer-video-slider").role("slider").w(220.0).h(16.0).gap(1.0).center_y()
                                    .on_drag(|state: &mut AppState, drag: &mut rune::Drag, _tx: &mut Tx| {
                                        let f = (drag.x / drag.w.max(1.0)).clamp(0.0, 1.0) as f64;
                                        let dur = state.playback.borrow().duration_ms as f64 / 1000.0;
                                        let t = dur * f;
                                        if let Some(v) = viewer_video_player(state) { v.seek(t); }
                                        state.playback.borrow_mut().seek_ms((t * 1000.0) as u64);
                                    });
                                for i in 0..20 {
                                    let filled = (i as f64 + 0.5) / 20.0 <= frac;
                                    track = track.child(rune::el().key(format!("viewer-video-seek-{i}")).grow(1.0).h(if filled { 8.0 } else { 4.0 }).radius(2.0).fill(if filled { ui_accent() } else { ui_border() }));
                                }
                                track
                            })
                            .child(ui_label(format!("{:.1}s / {:.1}s", s.playback.borrow().position_ms as f64 / 1000.0, s.playback.borrow().duration_ms as f64 / 1000.0), 10.5, 400.0, ui_muted()))
                            .child(rune::el().key("viewer-video-play").role("viewer-button").px(8.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                viewer_video_play(state);
                            }).child(ui_label("▶", 13.0, 500.0, ui_text())))
                            .child(rune::el().key("viewer-video-pause").role("viewer-button").px(8.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                viewer_video_pause(state);
                            }).child(ui_label("⏸", 13.0, 500.0, ui_text())))
                            .child(rune::el().key("viewer-video-back").role("viewer-button").px(7.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                if let Some(v) = viewer_video_player(state) { let t = (v.time() - 0.25).max(0.0); v.seek(t); state.playback.borrow_mut().seek_ms((t * 1000.0) as u64); }
                            }).child(ui_label("◀◀", 10.0, 400.0, ui_muted())))
                            .child(rune::el().key("viewer-video-forward").role("viewer-button").px(7.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                if let Some(v) = viewer_video_player(state) { let dur = state.playback.borrow().duration_ms as f64 / 1000.0; let t = (v.time() + 0.25).min(dur); v.seek(t); state.playback.borrow_mut().seek_ms((t * 1000.0) as u64); }
                            }).child(ui_label("▶▶", 10.0, 400.0, ui_muted())))
                            .child(rune::el().key("viewer-video-vol-down").role("viewer-button").px(7.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                let next = (state.video_volume.get() - 0.1).max(0.0); state.video_volume.set(next); if let Some(v) = viewer_video_player(state) { v.set_volume(next); }
                            }).child(ui_label("🔉", 11.0, 400.0, ui_muted())))
                            .child(rune::el().key("viewer-video-vol-up").role("viewer-button").px(7.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                let next = (state.video_volume.get() + 0.1).min(1.0); state.video_volume.set(next); if let Some(v) = viewer_video_player(state) { v.set_volume(next); }
                            }).child(ui_label("🔊", 11.0, 400.0, ui_muted())))
                            .child(rune::el().key("viewer-video-mute").role("viewer-button").px(7.0).h(26.0).center().on_press(|state: &mut AppState, _tx: &mut Tx| {
                                let next = !state.video_muted.get(); state.video_muted.set(next); if let Some(v) = viewer_video_player(state) { v.set_muted(next); }
                            }).child(ui_label(if s.video_muted.get() { "静音" } else { "声音" }, 10.0, 400.0, ui_muted()))),
                    );
                } else if let Some(poster) = &s.video_poster {
                    let mut p = rune::el().key("viewer-video-poster").role("img").w(760.0).h(520.0);
                    p = p.pixels_fit(poster.pixels(), SurfaceFit::Fit);
                    canvas = canvas.child(p);
                }
                if !is_video_record {
                    let aux = row().key("viewer-aux-controls").gap(8.0).center_y().px(8.0).py(2.0).radius(8.0).fill(viewer_bg(s))
                        .child(ui_label(if motion_available && s.viewer_motion_active.get() { "Motion Photo" } else { "Live Photo" }, 10.5, 500.0, ui_muted()))
                        .child(lap_pill("viewer-aux-still", "静图".to_string(), false, |st: &mut AppState, _| {
                            st.viewer_motion_active.set(false);
                            st.viewer_live_mode.set(false);
                            st.video_autoplay_id.set(0);
                        }));
                    canvas = canvas.child(aux);
                }
            } else {
                let compare: Vec<(usize, i64)> = {
                    let multi = s.multi_selected.borrow();
                    if s.compare_mode.get() {
                        let mut v: Vec<(usize, i64)> = if multi.len() >= 2 {
                            s.records.borrow().iter().enumerate().filter(|(_, r)| multi.contains(&r.id)).take(4).map(|(i, r)| (i, r.id)).collect()
                        } else {
                            Vec::new()
                        };
                        if v.len() < 2 {
                            v = s.records.borrow().iter().enumerate().skip(selected_file).take(2).map(|(i, r)| (i, r.id)).collect();
                        }
                        v
                    } else {
                        Vec::new()
                    }
                };
                if compare.len() >= 2 {
                    // VIEW-14: side-by-side panes for the multi-selection; zoom/rotate are shared.
                    let n = compare.len() as f32;
                    let pane_w = (760.0 - 6.0 * (n - 1.0)) / n;
                    let mut panes = row().key("compare-view").role("compare-view").gap(6.0);
                    for (cidx, (ridx, rid)) in compare.iter().enumerate() {
                        let pane_el = match s.records.borrow().get(*ridx).cloned() {
                            Some(rec) => {
                                let (pane_img, _label) = viewer_image_el(s, &rec, *ridx, pane_w, 520.0);
                                pane_img
                            }
                            None => lap_thumb_el(s, *ridx, *rid, pane_w, 520.0, SurfaceFit::Fit),
                        };
                        panes = panes.child(
                            col().key(format!("compare-pane-{cidx}")).role("compare-pane").w(pane_w).h(520.0).center()
                                .child(
                                    pane_el
                                        .key(format!("compare-pane-img-{cidx}"))
                                        .scale(s.viewer_zoom.get())
                                        .rotate((s.viewer_rotate.get() as f32).to_radians()),
                                ),
                        );
                    }
                    canvas = canvas.child(panes);
                    source_label = format!("对比 {} 个文件（缩放/旋转同步）", compare.len());
                } else {
                let (box_w, box_h) = viewer_fit_box(s, record, 760.0, 520.0);
                let (mut img, label) = viewer_image_el(s, record, idx, box_w, box_h);
                // Viewer image intentionally has no drag_out: image drags inside the viewer don't
                // have a valid AppKit dragging session source and intermittently panic in rune-objc.
                // Grid tiles keep drag_out for OS export. Pan is handled by the viewport's own
                // on_drag and clamped to the scaled image bounds.
                let zoom = s.viewer_zoom.get();
                let rotate = s.viewer_rotate.get();
                let pan = clamp_viewer_pan(s.viewer_pan.get(), zoom, rotate, box_w, box_h);
                s.viewer_pan.set(pan);
                let rad = (rotate as f32).to_radians();
                img = img.label(label.clone()).on_drag(move |state: &mut AppState, drag: &mut rune::Drag, _tx: &mut Tx| {
                    match drag.phase {
                        rune::Phase::Down => {
                            state.viewer_pan_drag_start.set(state.viewer_pan.get());
                        }
                        rune::Phase::Move => {
                            let start = state.viewer_pan_drag_start.get();
                            let next = (start.0 + drag.dx, start.1 + drag.dy);
                            let clamped = clamp_viewer_pan(next, state.viewer_zoom.get(), state.viewer_rotate.get(), box_w, box_h);
                            state.viewer_pan.set(clamped);
                        }
                        rune::Phase::Up => {}
                    }
                });
                let slide_dx = if let Some((dx, alpha)) = slide_transition_fx(s, box_w) {
                    img = img.group_opacity(alpha, alpha);
                    dx
                } else {
                    0.0
                };
                img = img
                    .scale(zoom)
                    .rotate(rad)
                    .absolute(pan.0 + slide_dx, pan.1);
                let (af_areas, af_source_label) = record_af_areas(s, record);
                let mut viewport = rune::el()
                    .key("viewer-viewport")
                    .role("viewer-viewport")
                    .label(label.clone())
                    .w(box_w)
                    .h(box_h)
                    .clip_rounded(0.0)
                    .child(img);
                if !af_areas.is_empty() {
                    let iw = record.width.unwrap_or(1).max(1) as f32;
                    let ih = record.height.unwrap_or(1).max(1) as f32;
                    let fit = (box_w / iw).min(box_h / ih);
                    let disp_w = iw * fit;
                    let disp_h = ih * fit;
                    let ox = (box_w - disp_w) / 2.0;
                    let oy = (box_h - disp_h) / 2.0;
                    let mut overlay = col().key("af-overlay").role("af-overlay").absolute(0.0, 0.0).w(box_w).h(box_h);
                    for (i, (x, y, aw, ah)) in af_areas.iter().enumerate().take(64) {
                        overlay = overlay.child(
                            rune::el()
                                .key(format!("af-area-{i}"))
                                .role("af-area")
                                .absolute(ox + x * disp_w, oy + y * disp_h)
                                .w((aw * disp_w).max(10.0))
                                .h((ah * disp_h).max(10.0))
                                .border(2.0, ui_accent()),
                        );
                    }
                    viewport = viewport.child(
                        overlay.scale(zoom).rotate(rad).absolute(pan.0 + slide_dx, pan.1),
                    );
                }
                canvas = canvas.child(viewport);
                let hist = record_histogram(s, record);
                let hist_sum: u32 = hist.iter().sum();
                let hist_nonzero = hist.iter().filter(|&&c| c > 0).count();
                let hist_max = hist.iter().copied().max().unwrap_or(1).max(1);
                let mut hist_row = row().key("histogram").role("histogram").gap(2.0).center_y().h(34.0);
                for (bin, count) in hist.iter().enumerate() {
                    let bar_h = 3.0 + 26.0 * (*count as f32 / hist_max as f32);
                    hist_row = hist_row.child(
                        rune::el()
                            .key(format!("hist-bin-{bin}"))
                            .role("histogram-bin")
                            .w(8.0)
                            .h(bar_h)
                            .fill(ui_accent()),
                    );
                }
                let af_summary = if af_areas.is_empty() {
                    "AF: 无自动对焦数据（fallback）".to_string()
                } else {
                    format!("AF 对焦区 {} 个 · {af_source_label}", af_areas.len())
                };
                canvas = canvas.child(
                    row().key("viewer-overlays").gap(12.0).center_y().px(8.0).py(2.0).radius(8.0).fill(viewer_bg(s))
                        .child(hist_row)
                        .child(
                            row().key("histogram-summary").role("histogram-summary")
                                .child(ui_label(format!("直方图 16 档 · 样本 {hist_sum} · 非空 {hist_nonzero} 档"), 10.0, 400.0, ui_muted())),
                        )
                        .child(
                            row()
                                .key(if af_areas.is_empty() { "af-overlay-fallback" } else { "af-overlay-label" })
                                .role(if af_areas.is_empty() { "af-overlay-fallback" } else { "af-overlay-label" })
                                .child(ui_label(af_summary, 10.0, 400.0, ui_muted())),
                        ),
                );
                if motion_available || live_video_id.is_some() {
                    let mut aux = row().key("viewer-aux-controls").gap(8.0).center_y().px(8.0).py(2.0).radius(8.0).fill(viewer_bg(s));
                    if motion_available {
                        aux = aux.child(ui_label("Motion Photo", 10.5, 500.0, ui_muted()));
                        aux = aux.child(lap_pill("viewer-motion-play", "▶ 动态照片".to_string(), false, |st: &mut AppState, _| {
                            st.viewer_motion_active.set(true);
                            st.viewer_live_mode.set(false);
                            st.video_autoplay_id.set(0);
                        }));
                    }
                    if live_video_id.is_some() {
                        aux = aux.child(ui_label("Live Photo", 10.5, 500.0, ui_muted()));
                        aux = aux.child(lap_pill("viewer-live-play", "▶ Live 视频".to_string(), false, |st: &mut AppState, _| {
                            st.viewer_live_mode.set(true);
                            st.viewer_motion_active.set(false);
                            st.video_autoplay_id.set(0);
                        }));
                    }
                    canvas = canvas.child(aux);
                }
                source_label = label;
                }
            }
            caption_primary = format!(
                "{} · {}×{} · {}% · {}°",
                record.name,
                record.width.unwrap_or(0),
                record.height.unwrap_or(0),
                (s.viewer_zoom.get() * 100.0).round() as i32,
                s.viewer_rotate.get()
            );
            caption_source = ellipsize_middle(&source_label, 96);
        } else {
            canvas = canvas.child(ui_label("未选择文件", 14.0, 500.0, ui_muted()));
        }
        let mut stage = col().key("viewer-stage").grow(1.0).min_w(0.0).min_h(0.0).child(canvas);
        if !caption_primary.is_empty() {
            stage = stage.child(
                row()
                    .key("viewer-caption-strip")
                    .role("viewer-caption")
                    .label(format!("{caption_primary} | {caption_source}"))
                    .w_full()
                    .px(14.0)
                    .py(6.0)
                    .gap(12.0)
                    .center_y()
                    .fill(ui_main())
                    .clip_rounded(0.0)
                    .border_sides([1.0, 0.0, 0.0, 0.0], ui_border())
                    .child(ui_label(caption_primary, 11.0, 500.0, ui_text()))
                    .child(
                        row()
                            .grow(1.0)
                            .min_w(0.0)
                            .clip_rounded(0.0)
                            .child(ui_label(caption_source, 10.5, 400.0, ui_muted())),
                    ),
            );
        }
        // Lap `grid.previewPosition`: filmstrip above, below (default), left or right of the stage.
        let position = settings_extra_value(s, "preview_position").parse::<usize>().unwrap_or(1).min(3);
        let recs = s.records.borrow();
        let mut thumbs: Vec<El> = Vec::new();
        if recs.len() > 1 {
            let center = selected_file.min(recs.len() - 1);
            let start = center.saturating_sub(4);
            for i in start..(start + 9).min(recs.len()) {
                let record = &recs[i];
                let selected = i == center;
                let thumb_idx = i;
                thumbs.push(
                    rune::el()
                        .key(format!("viewer-film-{}", record.id))
                        .role("film-thumb")
                        .w(76.0)
                        .h(54.0)
                        .radius(6.0)
                        .border(if selected { 2.0 } else { 1.0 }, if selected { ui_accent() } else { ui_border() })
                        .on_press(move |state: &mut AppState, _tx: &mut Tx| {
                            state.selected_file.set(thumb_idx);
                            if let Some(rec) = state.records.borrow().get(thumb_idx) {
                                state.viewer_favorite.set(rec.is_favorite);
                                state.viewer_rating.set(rec.rating.unwrap_or(0).clamp(0, 5) as u8);
                                state.viewer_culling.set(rec.culling_flag.unwrap_or(0).clamp(0, 2) as u8);
                            }
                            state.viewer_zoom.set(1.0);
                            state.viewer_rotate.set(0);
                        })
                        .child(lap_thumb_el(s, i, record.id, 72.0, 48.0, SurfaceFit::Fill)),
                );
            }
        }
        let strip: Option<El> = if thumbs.is_empty() {
            None
        } else if position >= 2 {
            let mut strip = col().key("viewer-filmstrip").w(92.0).h_full().py(8.0).gap(6.0)
                .scroll(ScrollSpec { stick_bottom: false })
                .fill(ui_main())
                .border_sides(if position == 2 { [0.0, 0.0, 1.0, 0.0] } else { [0.0, 1.0, 0.0, 0.0] }, ui_border());
            for t in thumbs {
                strip = strip.child(t);
            }
            Some(strip)
        } else {
            let mut strip = row().key("viewer-filmstrip").w_full().h(74.0).px(14.0).gap(6.0).center_y()
                .fill(ui_main())
                .border_sides(if position == 0 { [0.0, 0.0, 0.0, 1.0] } else { [1.0, 0.0, 0.0, 0.0] }, ui_border());
            for t in thumbs {
                strip = strip.child(t);
            }
            Some(strip)
        };
        match position {
            0 => {
                let mut v = col().w_full().grow(1.0).min_h(0.0);
                if let Some(strip) = strip {
                    v = v.child(strip);
                }
                v.child(stage.w_full())
            }
            2 | 3 => {
                let mut r = row().key("viewer-stage-row").w_full().grow(1.0).min_h(0.0);
                if position == 2 {
                    if let Some(strip) = strip {
                        r = r.child(strip);
                    }
                    r.child(stage)
                } else {
                    r = r.child(stage);
                    if let Some(strip) = strip {
                        r = r.child(strip);
                    }
                    r
                }
            }
            _ => {
                let mut v = col().w_full().grow(1.0).min_h(0.0).child(stage.w_full());
                if let Some(strip) = strip {
                    v = v.child(strip);
                }
                v
            }
        }
    } else if !s.filter_error.borrow().is_empty() {
        let error = s.filter_error.borrow().clone();
        col()
            .key("grid-error")
            .role("error")
            .w_full()
            .grow(1.0)
            .center()
            .gap(10.0)
            .fill(ui_main())
            .child(ui_label("⚠", 30.0, 400.0, ui_accent()))
            .child(ui_label("加载文件列表失败", 15.0, 700.0, ui_text()))
            .child(ui_label(error, 11.5, 400.0, ui_muted()))
            .child(lap_pill("grid-retry", "重试".to_string(), false, |st: &mut AppState, _| {
                st.filter_error.borrow_mut().clear();
                apply_filters(st);
            }))
    } else if s.records.borrow().is_empty() {
        if s.all_records.borrow().is_empty() {
            col()
                .key("empty-library-guide")
                .w_full()
                .grow(1.0)
                .center()
                .gap(8.0)
                .fill(ui_main())
                .child(ui_label("Lap Rune 独立图库为空", 16.0, 600.0, ui_text()))
                .child(ui_label("当前使用 Lap Rune 自己的数据库与缓存（与官方 Lap 隔离）。", 12.0, 400.0, ui_muted()))
                .child(ui_label("在 设置 → 存储 中填入你复制后的图库 DB 路径并点“应用”即可开始浏览；官方库请先复制再选择。", 12.0, 400.0, ui_muted()))
        } else {
            col()
                .key("empty-state")
                .w_full()
                .grow(1.0)
                .center()
                .gap(8.0)
                .fill(ui_main())
                .child(ui_label("⌕", 34.0, 400.0, ui_muted()))
                .child(ui_label("未找到文件", 15.0, 500.0, ui_muted()))
                .child(ui_label("尝试浏览子文件夹，或在设置中启用显示子文件夹中的文件。", 11.0, 400.0, ui_muted()))
        }
    } else if s.view_mode.get() == 1 {
        let recs = s.records.borrow();
        let mut list = col().key("list-view").w_full().gap(2.0).px(14.0).py(10.0);
        for (i, record) in recs.iter().enumerate().take(120) {
            let selected = i == s.selected_file.get();
            list = list.child(
                row()
                    .key(format!("list-row-{}", record.id))
                    .w_full()
                    .h(64.0)
                    .px(8.0)
                    .gap(10.0)
                    .center_y()
                    .radius(8.0)
                    .fill(if selected { ui_control() } else { rune::Color::TRANSPARENT })
                    .hover(ui_control())
                    .on_press(move |state: &mut AppState, _tx: &mut Tx| {
                        if state.selected_file.get() == i { state.viewer_open.set(true); } else { state.selected_file.set(i); }
                    })
                    .child(lap_thumb_el(s, i, record.id, 96.0, 56.0, SurfaceFit::Fill))
                    .child(ui_label(record.name.clone(), 12.0, 500.0, ui_text()))
                    .child(rune::el().grow(1.0))
                    .child(ui_label(format!("{} × {}", record.width.unwrap_or(0), record.height.unwrap_or(0)), 10.5, 400.0, ui_muted()))
                    .child(ui_label(human_bytes(record.size.unwrap_or(0)), 10.5, 400.0, ui_muted()))
                    .child(ui_label(record.taken_date.and_then(format_taken_date).unwrap_or_default(), 10.5, 400.0, ui_muted()))
                    .child(ui_label(if record.rating.unwrap_or(0) > 0 { format!("★ {}", record.rating.unwrap_or(0)) } else { String::new() }, 10.5, 400.0, ui_accent())),
            );
        }
        col().w_full().grow(1.0).min_h(0.0).scroll(ScrollSpec { stick_bottom: false }).child(list)
    } else if s.view_mode.get() == 2 {
        let db = s.db_path.borrow().clone();
        lap_map_stage(s, &db, true)
    } else {
        let scroll_gen = s.grid_scroll_gen.get();
        let scroll_key = if scroll_gen == 0 { "file-scroll".to_string() } else { format!("file-scroll-{scroll_gen}") };
        row()
            .key("grid-wrap")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .child(
                col()
                    .key(scroll_key)
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .px(14.0)
                    .py(12.0)
                    .fill(ui_main())
                    .clip_rounded(0.0)
                    .scroll(ScrollSpec { stick_bottom: false })
                    .on_scroll_offset(|pos: ScrollPos| {
                        GRID_SCROLL_OFFSET_BITS.store(pos.offset[1].to_bits(), std::sync::atomic::Ordering::Relaxed);
                        if let Some(waker) = IMAGE_WAKER.get() {
                            waker();
                        }
                    })
                    .child(grid),
            )
    };

    // Right information panel for selected thumbnail.
    let recs = s.records.borrow();
    let sel = if recs.is_empty() { None } else { Some(recs[selected_file.min(recs.len() - 1)].clone()) };
    let detail = sel.as_ref().and_then(|r| lap_core::file_detail_info(s.db_path.borrow().as_path(), r.id).ok());
    drop(recs);
    let mut info = col()
        .key("lap-info")
        .w(286.0)
        .h_full()
        .px(14.0)
        .py(12.0)
        .gap(10.0)
        .fill(ui_side())
        .border_sides([1.0, 0.0, 0.0, 0.0], ui_border())
        .child(
            row()
                .w_full()
                .center_y()
                .child(ui_label("信息", 12.0, 600.0, ui_text()))
                .child(rune::el().grow(1.0))
                .child(ui_label("⟳  ☰", 11.0, 400.0, ui_muted()))
                .child(
                    rune::el()
                        .key("info-close")
                        .role("viewer-button")
                        .size(22.0, 22.0)
                        .center()
                        .on_press(|state: &mut AppState, _tx: &mut Tx| state.info_open.set(false))
                        .child(ui_label("×", 13.0, 500.0, ui_muted())),
                ),
        )
        .child(ui_label("预览", 10.5, 500.0, ui_muted()));
    if let Some(record) = &sel {
        let idx = selected_file.min(s.thumb_paths.borrow().len().saturating_sub(1));
        info = info.child(
            col()
                .w_full()
                .h(164.0)
                .radius(10.0)
                .fill(ui_tile())
                .border(1.0, ui_border())
                .child(lap_thumb_el(s, idx, record.id, 256.0, 164.0, SurfaceFit::Fit)),
        );
        info = info.child(ui_label("整理", 10.5, 500.0, ui_muted()));
        info = info.child(
            row()
                .w_full()
                .gap(6.0)
                .center_y()
                .child(ui_label("♥", 13.0, 400.0, if record.is_favorite { ui_accent() } else { ui_muted() }))
                .child(ui_label("★★★★★", 13.0, 400.0, ui_accent()))
                .child(ui_label("◧  ◫  ⚑", 12.0, 400.0, ui_muted())),
        );
        info = info.child(ui_label("文件", 10.5, 500.0, ui_muted()));
        info = info.child(ui_label(record.name.clone(), 12.0, 500.0, ui_text()));
        info = info.child(ui_label(format!(
            "{} × {}   ·   {}",
            record.width.unwrap_or(0),
            record.height.unwrap_or(0),
            detail.as_ref().map(|d| if d.format.is_empty() { format!("类型 {}", record.file_type.unwrap_or(0)) } else { d.format.clone() }).unwrap_or_else(|| "文件".to_string())
        ), 11.0, 400.0, ui_muted()));
        if let Some(d) = &detail {
            if d.file_size > 0 {
                info = info.child(ui_label(format!("文件大小  {:.1} MB", d.file_size as f64 / 1_048_576.0), 11.0, 400.0, ui_muted()));
            }
            if !d.camera.is_empty() {
                info = info.child(ui_label(format!("相机  {}", d.camera), 11.0, 400.0, ui_muted()));
            }
            if !d.lens.is_empty() {
                info = info.child(ui_label(format!("镜头  {}", d.lens), 11.0, 400.0, ui_muted()));
            }
            if !d.taken.is_empty() {
                info = info.child(ui_label(format!("拍摄时间  {}", d.taken), 11.0, 400.0, ui_muted()));
            }
        } else if let Some(t) = record.taken_date {
            info = info.child(ui_label(format!("拍摄时间  {}", lap_core::date_string_from_unix(t)), 11.0, 400.0, ui_muted()));
        }
        info = info.child(ui_label(format!("文件 ID  {}", record.id), 11.0, 400.0, ui_muted()));
        info = info.child(ui_label(format!(
            "幻灯片: {} · {} ms · {}/{} | {} | RAW预览: {}",
            if s.slideshow_playing.get() { "播放中" } else { "停止" },
            s.slideshow_interval_ms.get(),
            s.selected_file.get() + 1,
            s.records.borrow().len(),
            s.external_open_status.borrow(),
            ["嵌入预览", "渲染预览", "提亮预览"][settings_extra_value(s, "raw_preview_source").parse::<usize>().unwrap_or(0).min(2)]
        ), 9.5, 400.0, ui_muted()));
    } else {
        info = info.child(ui_label("未选择文件", 12.0, 400.0, ui_muted()));
    }

        let mut main_col = col()
            .key("lap-main")
            .grow(1.0)
            .min_w(0.0)
            .min_h(0.0)
            .h_full()
            .fill(ui_main())
            .child(top_bar)
            .child(content);
        if settings_extra_value(s, "hover_info_tooltip") == "true"
            && let Some(hid) = s.hover_file.get()
            && let Some(rec) = s.records.borrow().iter().find(|r| r.id == hid)
        {
            main_col = main_col.child(
                row()
                    .key("grid-hover-tooltip")
                    .absolute(420.0, 82.0)
                    .px(10.0)
                    .py(6.0)
                    .radius(8.0)
                    .fill(ui_side())
                    .border(1.0, ui_accent())
                    .shadow(10.0, 24.0, ui_shadow())
                    .child(ui_label(format!("{} · {}×{} · {}", rec.name, rec.width.unwrap_or(0), rec.height.unwrap_or(0), rec.file_type.map(|t| if t == 2 { "视频" } else { "图像" }).unwrap_or("文件")), 11.0, 500.0, ui_text())),
            );
        }
    if viewer_open && navigator_visible(s) && let Some(record) = s.records.borrow().get(selected_file) {
        main_col = main_col.child(lap_navigator(s, selected_file, record));
    }
    if s.sort_menu_open.get() && !viewer_open && s.dialog.get() == 0 {
        main_col = main_col.child(lap_sort_menu(s));
    }
    if s.filter_panel_open.get() && !viewer_open && s.dialog.get() == 0 {
        main_col = main_col.child(lap_filter_panel(s));
    }
    if s.show_status_bar.get() {
        let status_mode = settings_extra_value(s, "status_bar_fields").parse::<usize>().unwrap_or(0);
        let status_right = sel.as_ref().map(|r| match status_mode {
            1 => format!("{}  ★{}  {}×{}", r.name, r.rating.unwrap_or(0), r.width.unwrap_or(0), r.height.unwrap_or(0)),
            2 => {
                let text = status_field_text(s, r);
                if text.is_empty() { r.name.clone() } else { text }
            }
            _ => r.name.clone(),
        }).unwrap_or_else(|| "未找到文件".to_string());
        main_col = main_col.child(
            row()
                .key("lap-status")
                .w_full()
                .h(28.0)
                .px(12.0)
                .gap(8.0)
                .center_y()
                .fill(ui_side())
                .border_sides([1.0, 0.0, 0.0, 0.0], ui_border())
                .child(ui_label(format!("☰  {visible_count} 个文件"), 11.0, 400.0, ui_muted()))
                .child(rune::el().grow(1.0))
                .child(ui_label(status_right, 11.0, 400.0, ui_muted())),
        );
    }

    let fullscreen = viewer_open && s.viewer_fullscreen.get();
    let mut shell = row()
        .key("lap-shell")
        .w_full()
        .h_full()
        .fill(ui_bg());
    if !fullscreen {
        shell = shell.child(lap_icon_rail(s));
        if settings_extra_value(s, "sidebar_hidden") != "true" {
            shell = shell.child(sidebar);
        }
    }
    shell = shell.child(main_col);
    if !fullscreen && s.info_open.get() {
        shell = shell.child(info);
    }
    let dlg = s.dialog.get();
    if dlg == 4 {
        return lap_dialog(s);
    }
    if (1..=7).contains(&dlg) || (16..=28).contains(&dlg) {
        col()
            .key("lap-root")
            .w_full()
            .h_full()
            .fill(ui_bg())
            .child(shell)
            .child(rune::el().key("dialog-backdrop").absolute(0.0, 0.0).w_full().h_full().fill(ui_overlay()).opacity(if ui_light() { 0.35 } else { 0.55 }))
            .child(lap_dialog(s).absolute(if dlg == 4 { 290.0 } else if dlg == 16 || dlg == 17 { 380.0 } else { 430.0 }, if dlg == 4 { 38.0 } else if dlg == 16 || dlg == 17 { 180.0 } else { 130.0 }))
    } else {
        let mut root = col()
            .key("lap-root")
            .w_full()
            .h_full()
            .fill(ui_bg())
            .child(shell);
        if !s.multi_selected.borrow().is_empty() {
            root = root.child(lap_bulk_bar(s));
        }
        if let Some(cid) = s.context_file.get() {
            root = root.child(lap_context_menu(s, cid));
        }
        root
    }
}

fn lap_handle_drop(s: &mut AppState, files: &[PathBuf]) {
    if let Some((first, rest)) = files.split_first() {
        s.import_source_edit.text = first.display().to_string();
        *s.pending_import.borrow_mut() = rest.to_vec();
        if s.import_dest_edit.text.trim().is_empty() {
            s.import_dest_edit.text = s.import_dest.display().to_string();
        }
        *s.dialog_result.borrow_mut() = format!("已接收 {} 个拖入文件（确认导入全部）", files.len());
        s.dialog.set(1);
    }
}

fn view(s: &AppState, cx: &mut Cx<AppState>) -> El {
    lap_main_view(s, cx).on_drop_files(|st: &mut AppState, files, _tx: &mut Tx| lap_handle_drop(st, files))
}

#[allow(dead_code)]
fn legacy_text_view(s: &AppState, _cx: &mut Cx<AppState>) -> El {
    let selected_nav = s.selected_nav.get();
    let visible_count = s.records.borrow().len();
    let mut sidebar = col().px(12.0).py(24.0).gap(8.0).w(220.0).role("sidebar");
    let sidebar_text = s.sidebar.borrow().clone();
    for (index, line) in sidebar_text.lines().enumerate() {
        let row = rune::el()
            .key(format!("nav-{index}"))
            .role("nav-row")
            .checked(index == selected_nav)
            .on_press(move |state: &mut AppState| {
                state.selected_nav.set(index);
                apply_filters(state);
                let _ = save_ui_state(state);
            })
            .child(text(line.to_string()));
        sidebar = sidebar.child(row);
    }
    let selected_file = s.selected_file.get();
    let filter_labels = ["Filter: all", "Filter: rated", "Filter: favorites"];
    let sort_labels = ["Sort: name", "Sort: date", "Sort: rating"];
    let flag_labels = ["Flag: any", "Flag: picked", "Flag: rejected"];
    let date_labels = ["Date: any", "Date: 2024+", "Date: before 2024"];
    let filter_bar = row()
        .key("filter-bar")
        .role("toolbar")
        .gap(4.0)
        .child(
            rune::el().key("flag-filter").role("filter-control")
                .on_press(|state: &mut AppState| {
                    state.flag_index.set((state.flag_index.get() + 1) % 3);
                    apply_filters(state);
                    save_ui_state(state);
                })
                .child(text(flag_labels[s.flag_index.get() as usize % 3])),
        )
        .child(
            rune::el().key("date-filter").role("filter-control")
                .on_press(|state: &mut AppState| {
                    state.date_index.set((state.date_index.get() + 1) % 3);
                    apply_filters(state);
                    save_ui_state(state);
                })
                .child(text(date_labels[s.date_index.get() as usize % 3])),
        )
        .child(
            text_input(&s.tag_filter_edit, TextStyle::new(13.0, 400.0))
                .key("tag-filter-input").label("Tag filter").w(140.0)
                .on_edit(|state: &mut AppState| &mut state.tag_filter_edit)
                .on_input_change(|state: &mut AppState, _tx| { apply_filters(state); save_ui_state(state); }),
        )
        .child(
            text_input(&s.collection_filter_edit, TextStyle::new(13.0, 400.0))
                .key("collection-filter-input").label("Collection ID filter").w(100.0)
                .on_edit(|state: &mut AppState| &mut state.collection_filter_edit)
                .on_input_change(|state: &mut AppState, _tx| { apply_filters(state); save_ui_state(state); }),
        );
    let _legacy_toolbar = col()
        .key("top-toolbar")
        .role("toolbar")
        .gap(4.0)
        .child(
            text_input(&s.search_edit, TextStyle::new(14.0, 400.0))
                .key("search-field")
                .role("search-field")
                .label("Search library")
                .w(220.0)
                .on_edit(|state: &mut AppState| &mut state.search_edit)
                .on_input_change(|state: &mut AppState, _tx| apply_filters(state)),
        )
        .child(
            rune::el()
                .key("filter-control")
                .role("filter-control")
                .on_press(|state: &mut AppState| {
                    state.filter_index.set((state.filter_index.get() + 1) % 3);
                    let _ = save_ui_state(state);
                })
                .child(text(filter_labels[s.filter_index.get() as usize % 3])),
        )
        .child(
            rune::el()
                .key("sort-control")
                .role("sort-control")
                .on_press(|state: &mut AppState| {
                    state.sort_index.set((state.sort_index.get() + 1) % 3);
                    let _ = save_ui_state(state);
                })
                .child(text(sort_labels[s.sort_index.get() as usize % 3])),
        )
        .child(
            rune::el()
                .key("view-grid")
                .role("view-switcher")
                .checked(!s.list_view.get())
                .on_press(|state: &mut AppState| {
                    state.list_view.set(false);
                    let _ = save_ui_state(state);
                })
                .child(text("Grid")),
        )
        .child(
            rune::el()
                .key("view-list")
                .role("view-switcher")
                .checked(s.list_view.get())
                .on_press(|state: &mut AppState| {
                    state.list_view.set(true);
                    let _ = save_ui_state(state);
                })
                .child(text("List")),
        )
        .child(
            rune::el()
                .key("open-import")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(1)
                })
                .child(text("Import…")),
        )
        .child(
            rune::el()
                .key("open-metadata")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(2)
                })
                .child(text("Metadata…")),
        )
        .child(
            rune::el()
                .key("open-delete")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog_force_permanent.set(false);
                    state.dialog.set(3)
                })
                .child(text("Delete…")),
        )
        .child(
            rune::el()
                .key("open-settings")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(4)
                })
                .child(text("Settings…")),
        )
        .child(
            rune::el()
                .key("open-rename")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(5)
                })
                .child(text("Rename…")),
        )
        .child(
            rune::el()
                .key("open-tag")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(6)
                })
                .child(text("Tags…")),
        )
        .child(
            rune::el()
                .key("open-move")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(7)
                })
                .child(text("Move…")),
        )
        .child(
            rune::el()
                .key("open-library")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    if let Some(path) = state.library_file.as_ref().as_ref()
                        && let Ok(entries) = lap_core::LibraryStore::list(path)
                    {
                        *state.library_entries.borrow_mut() = entries;
                    }
                    state.dialog.set(9);
                })
                .child(text("Libraries")),
        )
        .child(
            rune::el()
                .key("open-relink")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| state.dialog.set(8))
                .child(text("Relink album")),
        )
        .child(
            rune::el()
                .key("open-models")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    let status = lap_core::ai_model_status(&state.model_dir);
                    let present = status.iter().filter(|(_, size)| size.is_some()).count();
                    *state.model_status.borrow_mut() = format!("present={} missing={}", present, status.len().saturating_sub(present));
                    state.dialog.set(10);
                })
                .child(text("AI models")),
        )
        .child(
            rune::el()
                .key("open-thumbs")
                .role("dialog-trigger")
                .on_press(|state: &mut AppState| {
                    *state.thumb_status.borrow_mut() = match state_cache_root(state).as_ref() {
                        Some(root) => {
                            let s = lap_core::thumbnail_cache_stats(root, "default");
                            format!("files={} bytes={}", s.files, s.bytes)
                        }
                        None => "no --cache-root".to_string(),
                    };
                    state.dialog.set(11);
                })
                .child(text("Thumbnails")),
        )
        .child(
            rune::el().key("open-album-admin").role("dialog-trigger")
                .on_press(|state: &mut AppState| state.dialog.set(12))
                .child(text("Albums admin")),
        )
        .child(
            rune::el().key("open-tag-admin").role("dialog-trigger")
                .on_press(|state: &mut AppState| state.dialog.set(13))
                .child(text("Tags admin")),
        )
        .child(
            rune::el().key("open-collection-admin").role("dialog-trigger")
                .on_press(|state: &mut AppState| state.dialog.set(14))
                .child(text("Collections admin")),
        )
        .child(
            rune::el().key("open-folder-admin").role("dialog-trigger")
                .on_press(|state: &mut AppState| state.dialog.set(15))
                .child(text("Folders admin")),
        )
        .child(
            rune::el()
                .key("compare-toggle")
                .role("view-switcher")
                .checked(s.compare_mode.get())
                .on_press(|state: &mut AppState| state.compare_mode.set(!state.compare_mode.get()))
                .child(text("Compare")),
        )
        .child(
            rune::el()
                .key("slideshow-toggle")
                .role("viewer-button")
                .checked(s.slideshow_playing.get())
                .on_press(|state: &mut AppState, tx: &mut Tx| {
                    let next = !state.slideshow_playing.get();
                    state.slideshow_playing.set(next);
                    state.slideshow_next.set(0.0);
                    if next {
                        tx.wake_after(Duration::from_millis(state.slideshow_interval_ms.get()));
                    }
                })
                .child(text("Slideshow")),
        )
        .child(
            rune::el()
                .key("auto-advance-toggle")
                .role("viewer-button")
                .checked(s.auto_advance.get())
                .on_press(|state: &mut AppState| state.auto_advance.set(!state.auto_advance.get()))
                .child(text("Auto-advance")),
        )
        .child(
            rune::el()
                .key("job-cancel")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    if let Some(job) = &state.job {
                        job.cancel();
                    }
                })
                .child(text("Cancel job")),
        )
        .child(
            rune::el()
                .key("external-open")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let program = configured_external_program(state);
                    let result = if program.trim().is_empty() {
                        format!(
                            "ExternalOpen: planned program=open path={}",
                            state.op_path.display()
                        )
                    } else {
                        match lap_core::spawn_external_open(&program, &state.op_path) {
                            Ok(()) => format!("ExternalOpen: spawned program={program} path={}", state.op_path.display()),
                            Err(error) => format!("ExternalOpen: error={error}"),
                        }
                    };
                    *state.external_open_status.borrow_mut() = result;
                })
                .child(text("Open external")),
        );
    let viewer = row()
        .key("viewer-chrome")
        .role("viewer-chrome")
        .gap(6.0)
        .child(
            rune::el()
                .key("viewer-prev")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let count = state.records.borrow().len();
                    if count > 0 {
                        let cur = state.selected_file.get();
                        state.selected_file.set(if cur == 0 { count - 1 } else { cur - 1 });
                    }
                })
                .child(text("Prev")),
        )
        .child(
            rune::el()
                .key("viewer-next")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let count = state.records.borrow().len();
                    if count > 0 {
                        state.selected_file.set((state.selected_file.get() + 1) % count);
                    }
                })
                .child(text("Next")),
        )
        .child(
            rune::el()
                .key("viewer-fit")
                .role("viewer-button")
                .checked(s.viewer_fit.get())
                .on_press(|state: &mut AppState| state.viewer_fit.set(!state.viewer_fit.get()))
                .child(text("Fit")),
        )
        .child(
            rune::el()
                .key("viewer-zoom-in")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    state.viewer_zoom.set((state.viewer_zoom.get() * 1.25).min(8.0))
                })
                .child(text("Zoom +")),
        )
        .child(
            rune::el()
                .key("viewer-zoom-out")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    state.viewer_zoom.set((state.viewer_zoom.get() / 1.25).max(0.25))
                })
                .child(text("Zoom -")),
        )
        .child(
            rune::el()
                .key("viewer-rotate")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    state.viewer_rotate.set((state.viewer_rotate.get() + 90) % 360)
                })
                .child(text("Rotate")),
        )
        .child(
            rune::el()
                .key("viewer-rating")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    state.viewer_rating.set((state.viewer_rating.get() + 1) % 6)
                })
                .child(text(format!("Rating {}", s.viewer_rating.get()))),
        )
        .child(
            rune::el()
                .key("viewer-favorite")
                .role("viewer-button")
                .checked(s.viewer_favorite.get())
                .on_press(|state: &mut AppState| {
                    state.viewer_favorite.set(!state.viewer_favorite.get())
                })
                .child(text(if s.viewer_favorite.get() {
                    "Favorite *"
                } else {
                    "Favorite"
                })),
        )
        .child(
            rune::el()
                .key("video-mute-overflow")
                .role("viewer-button")
                .checked(s.video_muted.get())
                .on_press(|state: &mut AppState| {
                    let next = !state.video_muted.get();
                    state.video_muted.set(next);
                    if let Some(video) = &state.video {
                        video.set_muted(next);
                    }
                })
                .child(text(if s.video_muted.get() { "Muted" } else { "Sound on" })),
        )
        .child(
            rune::el()
                .key("video-volume-down-overflow")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let next = (state.video_volume.get() - 0.1).max(0.0);
                    state.video_volume.set(next);
                    if let Some(video) = &state.video {
                        video.set_volume(next);
                    }
                })
                .child(text("Vol -")),
        )
        .child(
            rune::el()
                .key("video-volume-up-overflow")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let next = (state.video_volume.get() + 0.1).min(1.0);
                    state.video_volume.set(next);
                    if let Some(video) = &state.video {
                        video.set_volume(next);
                    }
                })
                .child(text("Vol +")),
        )
        .child(
            rune::el()
                .key("video-fullscreen-overflow")
                .role("viewer-button")
                .checked(s.fullscreen.get())
                .on_press(|state: &mut AppState, tx: &mut Tx| {
                    let next = !state.fullscreen.get();
                    state.fullscreen.set(next);
                    tx.set_full_screen(next);
                })
                .child(text("Fullscreen")),
        );
    let mut top_dialog: Option<El> = None;
    let mut column = col().px(24.0).py(24.0).gap(8.0);
    if s.dialog.get() >= 8 {
        column = column.child(quick_new_dialog(s));
    }
    let compact_search = row().gap(4.0)
                .child(
                    text_input(&s.search_edit, TextStyle::new(13.0, 400.0))
                        .key("search-field")
                        .role("search-field")
                        .label("Search library")
                        .w(150.0)
                        .on_edit(|state: &mut AppState| &mut state.search_edit)
                        .on_input_change(|state: &mut AppState, _tx| apply_filters(state)),
                )
                .child(
                    col().child(rune::el().key("filter-control").role("filter-control")
                        .on_press(|state: &mut AppState| {
                            state.filter_index.set((state.filter_index.get() + 1) % 3);
                            let _ = save_ui_state(state);
                        })
                        .child(text(filter_labels[s.filter_index.get() as usize % 3]))),
                )
                .child(
                    col().child(rune::el().key("sort-control").role("sort-control")
                        .on_press(|state: &mut AppState| {
                            state.sort_index.set((state.sort_index.get() + 1) % 3);
                            let _ = save_ui_state(state);
                        })
                        .child(text(sort_labels[s.sort_index.get() as usize % 3]))),
                )
                .child(
                    col().child(rune::el().key("view-grid").role("view-switcher").checked(!s.list_view.get())
                        .on_press(|state: &mut AppState| {
                            state.list_view.set(false);
                            let _ = save_ui_state(state);
                        })
                        .child(text("Grid"))),
                )
                .child(
                    col().child(rune::el().key("view-list").role("view-switcher").checked(s.list_view.get())
                        .on_press(|state: &mut AppState| {
                            state.list_view.set(true);
                            let _ = save_ui_state(state);
                        })
                        .child(text("List"))),
                )
        ;
    let compact_header = col().key("actions-toolbar").role("toolbar").gap(0.0).w_full().h(78.0)
        .child(action_button("open-import", "Import…", false).absolute(0.0, 0.0))
                .child(action_button("open-metadata", "Metadata…", false).absolute(80.0, 0.0))
                .child(action_button("open-delete", "Delete…", false).absolute(160.0, 0.0))
                .child(action_button("open-settings", "Settings…", false).absolute(230.0, 0.0))
                .child(action_button("open-rename", "Rename…", false).absolute(300.0, 0.0))
                .child(action_button("open-tag", "Tags…", false).absolute(370.0, 0.0))
                .child(action_button("open-move", "Move…", false).absolute(430.0, 0.0))
                .child(action_button("open-library", "Libraries", false).absolute(0.0, 25.0))
                .child(action_button("open-relink", "Relink album", false).absolute(70.0, 25.0))
                .child(action_button("open-models", "AI models", false).absolute(160.0, 25.0))
                .child(action_button("open-thumbs", "Thumbnails", false).absolute(230.0, 25.0))
                .child(action_button("open-album-admin", "Albums admin", false).absolute(310.0, 25.0))
                .child(action_button("open-tag-admin", "Tags admin", false).absolute(400.0, 25.0))
                .child(action_button("open-collection-admin", "Collections admin", false).absolute(0.0, 50.0))
                .child(action_button("open-folder-admin", "Folders admin", false).absolute(115.0, 50.0))
                .child(action_button("compare-toggle", "Compare", s.compare_mode.get()).absolute(205.0, 50.0))
                .child(action_button("slideshow-toggle", "Slideshow", s.slideshow_playing.get()).absolute(275.0, 50.0))
                .child(action_button("auto-advance-toggle", "Auto-advance", s.auto_advance.get()).absolute(345.0, 50.0))
                .child(action_button("job-cancel", "Cancel job", false).absolute(440.0, 50.0))
                .child(action_button("external-open", "Open external", false).absolute(515.0, 50.0));
    column = column.child(filter_bar).child(compact_search).child(compact_header);
    {
        let playback = s.playback.borrow();
        let (pos, playing, progress) = if playback.playing {
            if let Some(video) = &s.video {
                if matches!(video.state(), PlayerState::Ended) {
                    (playback.duration_ms, false, 1.0)
                } else {
                    let dur = playback.duration_ms;
                    let pos = (video.time().max(0.0) * 1000.0).round().min(dur as f64) as u64;
                    let progress = if dur == 0 { 0.0 } else { pos as f64 / dur as f64 };
                    (pos, true, progress)
                }
            } else {
                (playback.position_ms, playback.playing, playback.progress())
            }
        } else {
            (playback.position_ms, playback.playing, playback.progress())
        };
        column = column.child(text(format!(
            "PlaybackState: pos={}/{}ms playing={} progress={:.2}",
            pos,
            playback.duration_ms,
            playing,
            progress
        )));
    }
    if let Some(video) = &s.video {
        let mut media_row = row().key("motion-media").gap(4.0);
        if let Some(poster) = &s.video_poster {
            let mut p = rune::el().w(160.0).h(90.0).role("video-poster");
            p = p.pixels_fit(poster.pixels(), SurfaceFit::Fit);
            media_row = media_row.child(p);
        }
        let media = rune::el()
            .key("motion-video")
            .role("video")
            .w(160.0)
            .h(90.0)
            .video(video, SurfaceFit::Fit);
        media_row = media_row.child(media);
        column = column.child(media_row);
        column = column.child(text(format!(
            "Video: {:?} t={:.2}s dur={:.2}s muted={} poster={}",
            video.state(),
            video.time(),
            video.duration().unwrap_or(0.0),
            video.muted(),
            s.video_poster.is_some()
        )));
    }
    let visible_video_controls = row().key("video-controls").role("video-controls").gap(4.0)
        .child(
            rune::el()
                .key("video-mute")
                .role("viewer-button")
                .checked(s.video_muted.get())
                .on_press(|state: &mut AppState| {
                    let next = !state.video_muted.get();
                    state.video_muted.set(next);
                    if let Some(video) = &state.video { video.set_muted(next); }
                })
                .child(text(if s.video_muted.get() { "Muted" } else { "Sound on" })),
        )
        .child(
            rune::el()
                .key("video-volume-down")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let next = (state.video_volume.get() - 0.1).max(0.0);
                    state.video_volume.set(next);
                    if let Some(video) = &state.video { video.set_volume(next); }
                })
                .child(text("Vol -")),
        )
        .child(
            rune::el()
                .key("video-volume-up")
                .role("viewer-button")
                .on_press(|state: &mut AppState| {
                    let next = (state.video_volume.get() + 0.1).min(1.0);
                    state.video_volume.set(next);
                    if let Some(video) = &state.video { video.set_volume(next); }
                })
                .child(text("Vol +")),
        )
        .child(
            rune::el()
                .key("video-fullscreen")
                .role("viewer-button")
                .checked(s.fullscreen.get())
                .on_press(|state: &mut AppState, tx: &mut Tx| {
                    let next = !state.fullscreen.get();
                    state.fullscreen.set(next);
                    tx.set_full_screen(next);
                })
                .child(text("Fullscreen")),
        );
    column = column
        .child(viewer)
        .child(visible_video_controls)
        .child(text(format!("Results: {visible_count}")));
    if !s.images.is_empty() {
        let image_index = selected_file % s.images.len();
        let viewer_image = rune::el()
            .key("viewer-image")
            .role("viewer-image")
            .w(220.0)
            .h(150.0)
            .scale(s.viewer_zoom.get())
            .rotate((s.viewer_rotate.get() as f32).to_radians())
            .pixels_fit(s.images[image_index].pixels(), SurfaceFit::Fit);
        column = column
            .child(viewer_image)
            .child(text(format!(
                "ViewerImage: index={image_index} scale={:.2} rotate={}",
                s.viewer_zoom.get(),
                s.viewer_rotate.get()
            )));
    }
    column = column
        .child(text(format!(
            "ViewerState: index={} fit={} zoom={:.2} rotate={} rating={} favorite={} view={}",
            selected_file,
            s.viewer_fit.get(),
            s.viewer_zoom.get(),
            s.viewer_rotate.get(),
            s.viewer_rating.get(),
            s.viewer_favorite.get(),
            if s.list_view.get() { "list" } else { "grid" }
        )));
    let hist_sum: u32 = s.histogram.iter().sum();
    let hist_nonzero = s.histogram.iter().filter(|&&c| c > 0).count();
    let hist_max = s.histogram.iter().copied().max().unwrap_or(1).max(1);
    let mut hist_row = row().key("histogram").role("histogram").gap(2.0);
    for (bin, count) in s.histogram.iter().enumerate() {
        let h = 4.0 + 40.0 * (*count as f32 / hist_max as f32);
        hist_row = hist_row.child(
            rune::el()
                .key(format!("hist-bin-{bin}"))
                .role("histogram-bin")
                .w(8.0)
                .h(h),
        );
    }
    column = column
        .child(hist_row)
        .child(text(format!(
            "HistogramBins: total={hist_sum} nonzero={hist_nonzero} bins={:?}",
            s.histogram
        )))
        .child(text(format!(
            "Slideshow: playing={} auto_advance={} ticks={} interval_ms={}",
            s.slideshow_playing.get(),
            s.auto_advance.get(),
            s.slideshow_ticks.get(),
            s.slideshow_interval_ms.get()
        )))
        .child(text(format!(
            "VideoControls: muted={} volume={:.2} fullscreen={} has_video={}",
            s.video_muted.get(),
            s.video_volume.get(),
            s.fullscreen.get(),
            s.video.is_some()
        )))
        .child(text(s.external_open_status.borrow().clone()));
    if let Some(job) = &s.job {
        column = column.child(text(format!("JobProgress: {}", job.summary())));
    }
    if !s.af_points.is_empty() {
        let mut overlay = row().key("af-overlay").role("af-overlay").gap(4.0);
        for (index, (x, y)) in s.af_points.iter().enumerate() {
            overlay = overlay.child(
                rune::el()
                    .key(format!("af-area-{index}"))
                    .role("af-area")
                    .w(36.0)
                    .h(36.0)
                    .child(text(format!("AF {x:.2},{y:.2}"))),
            );
        }
        column = column
            .child(overlay)
            .child(text(format!(
                "AFOverlay: points={} source={}",
                s.af_points.len(),
                s.af_source
            )));
    } else {
        column = column.child(text(
            "AFOverlay: none (Lap fallback: no AF metadata -> no overlay)",
        ));
    }
    if s.compare_mode.get() && s.images.len() >= 4 {
        let mut panes = col().key("compare-view").role("compare-view").gap(4.0);
        for row_index in 0..2 {
            let mut pane_row = row().gap(4.0);
            for col_index in 0..2 {
                let index = row_index * 2 + col_index;
                let pane = rune::el()
                    .key(format!("compare-pane-{index}"))
                    .role("compare-pane")
                    .w(180.0)
                    .h(120.0)
                    .pixels_fit(s.images[index].pixels(), SurfaceFit::Fit);
                pane_row = pane_row.child(pane);
            }
            panes = panes.child(pane_row);
        }
        column = column
            .child(panes)
            .child(text("Compare: active=true panes=4"));
    } else {
        column = column.child(text(format!(
            "Compare: active={} panes={}",
            s.compare_mode.get(),
            if s.compare_mode.get() && s.images.len() >= 4 { 4 } else { 0 }
        )));
    }
    let active_dialog = s.dialog.get();
    column = column.child(text(format!(
        "DialogState: active={active_dialog} result={}",
        s.dialog_result.borrow()
    )));
    if active_dialog != 0 && active_dialog < 8 {
        let record_id = selected_dialog_record(s)
            .map(|(id, name)| format!("file={id} ({name})"))
            .unwrap_or_else(|| "no selection".to_string());
        let mut dialog = col()
            .key("dialog")
            .role("dialog")
            .gap(8.0)
            .w(600.0);
        let (title, detail) = match active_dialog {
            1 => (
                "Import & organize".to_string(),
                format!(
                    "mode={} source={} dest={} (date folders YYYY/MM/DD; duplicates skipped)",
                    if s.import_move.get() { "move" } else { "copy" },
                    s.op_path.display(),
                    s.import_dest.display()
                ),
            ),
            2 => (
                "Metadata edit".to_string(),
                format!(
                    "file={record_id} rating={} title={} description={} (DB rows + XMP sidecar)",
                    s.meta_rating.get(),
                    s.meta_title_edit.text,
                    s.meta_description_edit.text
                ),
            ),
            5 => (
                "Batch rename".to_string(),
                format!(
                    "file={record_id} preview=[{} -> {}] policy={} (DB name + sidecar kept in sync)",
                    s.op_path.display(),
                    s.rename_target_edit.text,
                    ["skip", "reject", "suffix"][s.rename_policy_index.get() as usize % 3]
                ),
            ),
            6 => (
                "Tags".to_string(),
                format!(
                    "file={record_id} action={} tag={} (persisted in atags/afile_tags)",
                    if s.tag_mode.get() == 0 { "attach" } else { "detach" },
                    s.tag_name
                ),
            ),
            7 => (
                "Move to folder".to_string(),
                format!(
                    "file={record_id} dest_folder_id={} dest_dir={} (FolderOps + DB folder_id)",
                    s.move_folder_id.get(),
                    s.move_folder_path.display()
                ),
            ),
            4 => (
                "Settings".to_string(),
                format!(
                    "theme=Official Lap default xmp_auto_writeback={} db={} cache_root={} updater=disabled_until_configured",
                    s.xmp_auto_writeback.get(),
                    s.db_path.borrow().display(),
                    state_cache_root(s)
                        .map(|p| p.display().to_string())
                        .unwrap_or_else(|| "default".to_string())
                ),
            ),
            _ => (
                "Delete confirmation".to_string(),
                format!(
                    "file={record_id} path={} trash={} permanent_armed={} (permanent blocked until armed)",
                    s.op_path.display(),
                    s.trash_dir.display(),
                    s.dialog_permanent_armed.get()
                ),
            ),
        };
        dialog = dialog
            .child(
                rune::el()
                    .key("dialog-title")
                    .role("dialog-title")
                    .child(text(title)),
            )
            .child(
                rune::el()
                    .key("dialog-detail")
                    .role("dialog-detail")
                    .child(text(detail)),
            );
        if active_dialog == 1 {
            dialog = dialog
                .child(
                    rune::el()
                        .key("dialog-import-mode")
                        .role("dialog-field")
                        .checked(s.import_move.get())
                        .on_press(|state: &mut AppState| {
                            state.import_move.set(!state.import_move.get())
                        })
                        .child(text(if s.import_move.get() { "Move" } else { "Copy" })),
                )
                .child(
                    rune::el()
                        .key("dialog-confirm")
                        .role("dialog-action")
                        .on_press(|state: &mut AppState| run_import_dialog(state))
                        .child(text("Import")),
                );
        } else if active_dialog == 2 {
            dialog = dialog
                .child(
                    rune::el()
                        .key("meta-rating")
                        .role("dialog-field")
                        .on_press(|state: &mut AppState| {
                            state.meta_rating.set((state.meta_rating.get() + 1) % 6)
                        })
                        .child(text(format!("Rating {}", s.meta_rating.get()))),
                )
                .child(
                    rune::el()
                        .key("dialog-confirm")
                        .role("dialog-action")
                        .on_press(|state: &mut AppState| run_metadata_dialog(state))
                        .child(text("Save metadata")),
                );
        } else if active_dialog == 3 {
            dialog = dialog
                .child(
                    rune::el()
                        .key("dialog-trash")
                        .role("dialog-action")
                        .on_press(|state: &mut AppState| run_delete_dialog(state, false))
                        .child(text("Move to trash")),
                )
                .child(
                    rune::el()
                        .key("dialog-permanent-arm")
                        .role("dialog-field")
                        .checked(s.dialog_permanent_armed.get())
                        .on_press(|state: &mut AppState| {
                            let next = !state.dialog_permanent_armed.get();
                            state.dialog_permanent_armed.set(next)
                        })
                        .child(text("Confirm permanent delete")),
                )
                .child(
                    rune::el()
                        .key("dialog-permanent")
                        .role("dialog-action")
                        .checked(s.dialog_permanent_armed.get())
                        .on_press(|state: &mut AppState| run_delete_dialog(state, true))
                        .child(text("Permanent delete")),
                );
        }
        if active_dialog == 5 {
            dialog = dialog
                .child(
                    text_input(&s.rename_target_edit, TextStyle::new(14.0, 400.0))
                        .key("dialog-rename-target")
                        .role("dialog-field")
                        .label("Rename target")
                        .on_edit(|state: &mut AppState| &mut state.rename_target_edit),
                )
                .child(
                    rune::el()
                        .key("dialog-rename-policy")
                        .role("dialog-field")
                        .on_press(|state: &mut AppState| {
                            state.rename_policy_index.set((state.rename_policy_index.get() + 1) % 3)
                        })
                        .child(text(format!(
                            "Policy: {}",
                            ["skip", "reject", "suffix"][s.rename_policy_index.get() as usize % 3]
                        ))),
                )
                .child(
                    rune::el()
                        .key("dialog-confirm")
                        .role("dialog-action")
                        .on_press(|state: &mut AppState| run_rename_dialog(state))
                        .child(text("Apply rename")),
                );
        } else if active_dialog == 6 {
            dialog = dialog
                .child(
                    rune::el()
                        .key("dialog-tag-mode")
                        .role("dialog-field")
                        .on_press(|state: &mut AppState| {
                            state.tag_mode.set((state.tag_mode.get() + 1) % 2)
                        })
                        .child(text(if s.tag_mode.get() == 0 { "Action: attach" } else { "Action: detach" })),
                )
                .child(
                    rune::el()
                        .key("dialog-confirm")
                        .role("dialog-action")
                        .on_press(|state: &mut AppState| run_tag_dialog(state))
                        .child(text("Apply tag")),
                );
        } else if active_dialog == 7 {
            dialog = dialog.child(
                rune::el()
                    .key("dialog-confirm")
                    .role("dialog-action")
                    .on_press(|state: &mut AppState| run_move_dialog(state))
                    .child(text("Move file")),
            );
        } else if active_dialog == 4 {
            let thumb_sizes = [128u16, 200, 320];
            dialog = dialog
                .child(
                    rune::el()
                        .key("settings-theme")
                        .role("dialog-field")
                        .child(text("Theme: Official Lap default")),
                )
                .child(
                    rune::el()
                        .key("settings-xmp")
                        .role("dialog-field")
                        .checked(s.xmp_auto_writeback.get())
                        .on_press(|state: &mut AppState| {
                            state.xmp_auto_writeback.set(!state.xmp_auto_writeback.get());
                            persist_settings(state);
                        })
                        .child(text(format!(
                            "XMP auto writeback: {}",
                            if s.xmp_auto_writeback.get() { "on" } else { "off" }
                        ))),
                )
                .child(
                    rune::el()
                        .key("settings-updater")
                        .role("dialog-field")
                        .checked(false)
                        .on_press(|state: &mut AppState| {
                            *state.dialog_result.borrow_mut() =
                                "updater channel disabled until configured".to_string();
                        })
                        .child(text("Updater: disabled (fork channel not configured)")),
                )
                .child(
                    rune::el()
                        .key("settings-thumb-size")
                        .role("dialog-field")
                        .on_press(|state: &mut AppState| {
                            state.thumb_size.set((state.thumb_size.get() + 1) % 3)
                        })
                        .child(text(format!(
                            "Thumbnail size: {}px",
                            thumb_sizes[s.thumb_size.get() as usize % 3]
                        ))),
                );
        }
        dialog = dialog.child(
            rune::el()
                .key("dialog-cancel")
                .role("dialog-action")
                .on_press(|state: &mut AppState| {
                    state.dialog_permanent_armed.set(false);
                    state.dialog.set(0)
                })
                .child(text("Cancel")),
        );
        top_dialog = Some(dialog);
    }
    let mut info_panel = col().key("info-panel").role("info-panel").gap(2.0);
    let records_borrow = s.records.borrow();
    if let Some(record) = records_borrow.get(selected_file % records_borrow.len().max(1)) {
        info_panel = info_panel
            .child(
                rune::el()
                    .key("info-id")
                    .role("info-row")
                    .child(text(format!("File ID: {}", record.id))),
            )
            .child(
                rune::el()
                    .key("info-name")
                    .role("info-row")
                    .child(text(format!("Name: {}", record.name))),
            )
            .child(
                rune::el()
                    .key("info-album")
                    .role("info-row")
                    .child(text(format!("Album: {:?}", record.album_id))),
            )
            .child(
                rune::el()
                    .key("info-folder")
                    .role("info-row")
                    .child(text(format!("Folder: {:?}", record.folder_id))),
            )
            .child(
                rune::el()
                    .key("info-rating")
                    .role("info-field")
                    .on_press(|state: &mut AppState| {
                        state.meta_rating.set((state.meta_rating.get() + 1) % 6)
                    })
                    .child(text(format!("Rating: {}", s.meta_rating.get()))),
            )
            .child(
                text_input(&s.meta_title_edit, TextStyle::new(14.0, 400.0))
                    .key("info-title")
                    .role("info-field")
                    .label("Title")
                    .on_edit(|state: &mut AppState| &mut state.meta_title_edit),
            )
            .child(
                text_input(
                    &s.meta_description_edit,
                    TextStyle::new(14.0, 400.0),
                )
                .key("info-description")
                    .role("info-field")
                    .label("Description")
                    .on_edit(|state: &mut AppState| &mut state.meta_description_edit),
            )
            .child(
                rune::el()
                    .key("info-save")
                    .role("dialog-action")
                    .on_press(|state: &mut AppState| run_metadata_dialog(state))
                    .child(text("Save metadata")),
            );
    }
    drop(records_borrow);
    column = column.child(info_panel);
    for line in s.lines.lines() {
        column = column.child(text(line.to_string()));
    }
    let legacy_map_images = s.map_images.borrow().clone();
    if !legacy_map_images.is_empty() {
        let mut tile_grid = col().gap(2.0);
        for chunk in legacy_map_images.chunks(3) {
            let mut tile_row = row().gap(2.0);
            for image in chunk {
                let mut preview = rune::el().w(120.0).h(120.0).role("map-tile");
                preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
                tile_row = tile_row.child(preview);
            }
            tile_grid = tile_grid.child(tile_row);
        }
        column = column.child(tile_grid);
    }
    if !s.live_pairs.is_empty() {
        let mut live_row = row().gap(4.0);
        for (image_id, video_id) in s.live_pairs.iter() {
            live_row = live_row.child(
                rune::el()
                    .role("live-pair")
                    .child(text(format!("L{image_id}->{video_id}"))),
            );
        }
        column = column.child(live_row);
    }
    if let Some(vp) = s.map_vp.borrow().as_ref() {
        let (cx, cy) = vp.center_tile();
        column = column.child(text(format!(
            "MapState: z{} center {}/{}",
            vp.zoom, cx, cy
        )));
        if !s.map_offline_msg.is_empty() {
            column = column
                .child(
                    rune::el()
                        .key("map-offline")
                        .role("map-offline")
                        .child(text(s.map_offline_msg.clone())),
                );
        }
        let visible_ids: std::collections::HashSet<i64> =
            s.records.borrow().iter().map(|record| record.id).collect();
        let inputs: Vec<(f64, f64)> = if s.map_markers.is_empty() {
            vec![(vp.center_lat, vp.center_lng)]
        } else {
            s.map_markers
                .iter()
                .filter(|(_, _, file_id)| file_id.is_none_or(|id| visible_ids.contains(&id)))
                .map(|(lat, lon, _)| (*lat, *lon))
                .collect()
        };
        let projected = lap_core::project_markers(&inputs, vp.zoom);
        let mut marker_row = row().gap(4.0);
        for (x, y) in &projected {
            marker_row = marker_row.child(
                rune::el()
                    .role("marker")
                    .child(text(format!("M {x}/{y}"))),
            );
        }
        for ((cx, cy), count) in lap_core::cluster_tiles(&projected, 2) {
            if count > 1 {
                marker_row = marker_row.child(
                    rune::el()
                        .role("marker-cluster")
                        .child(text(format!("C {cx}/{cy}x{count}"))),
                );
            }
        }
        column = column.child(marker_row);
    }
    let grid = col()
        .key("file-grid")
        .w_full()
        .gap(8.0)
        .virtual_grid(
            s.records.borrow().len(),
            (160.0, 140.0),
            |s: &AppState, i| std::borrow::Cow::Owned(format!("file-{}", s.records.borrow()[i].id)),
            |s: &AppState, i| {
                let records = s.records.borrow();
                let record = &records[i];
                let mut cell_el = col()
                    .size(160.0, 140.0)
                    .padding(4.0)
                    .gap(4.0)
                    .child(text(format!("#{} {}", record.id, record.name)));
                let mut shown = false;
                let legacy_paths = s.thumb_paths.borrow();
                if let Some(path) = legacy_paths.get(i).and_then(|path| path.as_ref()) {
                    let candidate = if path.is_file() { path.clone() } else { path.with_extension("png") };
                    let image = s.image_cache.file_scaled(&candidate, 200.0, 2.0);
                    let mut preview = rune::el().w(148.0).h(100.0).role("img");
                    preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
                    cell_el = cell_el.child(preview);
                    shown = true;
                }
                if !shown && !s.images.is_empty() {
                    let image = &s.images[(record.id.max(0) as usize) % s.images.len()];
                    let mut preview = rune::el().w(148.0).h(100.0).role("img");
                    preview = preview.pixels_fit(image.pixels(), SurfaceFit::Fit);
                    cell_el = cell_el.child(preview);
                }
                cell_el
            },
        );
    column = column.child(
        col()
            .key("file-scroll")
            .w_full()
            .h(420.0)
            .scroll(ScrollSpec { stick_bottom: false })
            .child(grid),
    );
    column = column.child(text(s.job_status.borrow().clone()));
    let body = if let Some(dialog) = top_dialog {
        col().child(dialog).child(column)
    } else {
        column
    };
    row()
        .child(row().child(sidebar).child(body))
        .w_full()
        .h_full()
}

fn run_migration_job(service: LapService, status: Rc<RefCell<String>>) {
    let operation_id = "rune-bridge-poc".to_string();
    let first_status = status.clone();
    *status.borrow_mut() = "job: start thumbnail-cache migration (count only)".to_string();
    match lap_core::ThumbnailMigrationBackend::thumbnail_cache_migration_count(&service) {
        Ok(count) => {
            *first_status.borrow_mut() =
                format!("job: thumbnail files to migrate = {count} (count-only POC)");
        }
        Err(error) => {
            *first_status.borrow_mut() = format!("job: count failed: {error}");
        }
    }
    // Cancellation path is exercised by the service unit tests; here we only
    // prove the operation registers and cancels cleanly before starting work.
    match lap_core::ThumbnailMigrationBackend::cancel_thumbnail_cache_migration(
        &service,
        &operation_id,
    ) {
        Ok(cancelled) => {
            let current = status.borrow().clone();
            *status.borrow_mut() = format!("{current}; cancel-before-start={cancelled}");
        }
        Err(error) => {
            let current = status.borrow().clone();
            *status.borrow_mut() = format!("{current}; cancel failed: {error}");
        }
    }
}

/// Duration of the slideshow slide/fade transition in seconds.
const SLIDE_ANIM_S: f64 = 0.3;

/// Lap `slideShowTransition` applied when a slideshow auto-advances: 0 slide (new image
/// enters from the right), 1 fade (opacity ramp), 2 none. Returns `(translate_x, alpha)`
/// while the transition is in flight.
fn slide_transition_fx(s: &AppState, box_w: f32) -> Option<(f32, f32)> {
    if !s.slideshow_playing.get() {
        return None;
    }
    let t = ((s.clock_now.get() - s.slide_anim_at.get()) / SLIDE_ANIM_S).clamp(0.0, 1.0);
    if t >= 1.0 {
        return None;
    }
    // Ease-out cubic.
    let e = 1.0 - (1.0 - t) * (1.0 - t) * (1.0 - t);
    match settings_extra_value(s, "slideshow_transition").parse::<usize>().unwrap_or(0) {
        0 => Some(((1.0 - e) as f32 * box_w, 1.0)),
        1 => Some((0.0, e as f32)),
        _ => None,
    }
}

fn poll(s: &mut AppState, clock: f64, tx: &mut Tx) -> bool {
    s.clock_now.set(clock);
    let refresh_done = s.refresh_job.borrow().as_ref().is_some_and(|h| h.is_finished());
    if refresh_done && let Some(handle) = s.refresh_job.borrow_mut().take() {
        let result = handle.join().unwrap_or_else(|_| Err("刷新线程异常退出".to_string()));
        *s.dialog_result.borrow_mut() = match result {
            Ok(o) => format!("刷新完成: {} 个文件 · {} 个已更新 · {} 个缺失", o.files, o.updated, o.missing),
            Err(error) => format!("刷新错误: {error}"),
        };
        apply_filters(s);
        return true;
    }
    let dir_thumb_done = s.dir_thumb_job.borrow().as_ref().is_some_and(|h| h.is_finished());
    if dir_thumb_done && let Some(handle) = s.dir_thumb_job.borrow_mut().take() {
        let result = handle.join().unwrap_or_else(|_| Err("目录缩略图线程异常退出".to_string()));
        let note = match result {
            Ok(o) => format!("目录缩略图: 访问 {} · 生成 {} · 跳过 {}", o.visited, o.written, o.skipped),
            Err(error) => format!("目录缩略图错误: {error}"),
        };
        *s.external_open_status.borrow_mut() = note.clone();
        *s.search_status.borrow_mut() = note;
        return true;
    }
    // AI-07: mirror the running AI job into the dialog/result lines; keep the handle until finished.
    let ai_running = s.ai_job.borrow().as_ref().cloned();
    if let Some(handle) = ai_running {
        let summary = handle.summary();
        *s.dialog_result.borrow_mut() = format!("AI 任务: {summary}");
        if handle.is_finished() {
            *s.external_open_status.borrow_mut() = format!("AI 任务完成: {summary}");
            s.ai_job.borrow_mut().take();
        }
        return true;
    }
    let migrate_finished = s.cache_migrate_job.borrow().as_ref().is_some_and(|job| job.is_finished());
    if migrate_finished {
        let job = s.cache_migrate_job.borrow_mut().take().expect("finished job exists");
        let note = match job.join() {
            Ok(Ok(o)) => format!("缓存迁移完成: {} 个文件 · {} · 复制 {} · 取消 {}", o.files, human_bytes(o.bytes as i64), o.copied, o.cancelled),
            Ok(Err(error)) => format!("缓存迁移错误: {error}"),
            Err(_) => "缓存迁移线程异常退出".to_string(),
        };
        *s.dialog_result.borrow_mut() = note.clone();
        *s.external_open_status.borrow_mut() = note;
        return true;
    }
    if s.grid_size_save_at.get() > 0.0 && clock >= s.grid_size_save_at.get() {
        s.grid_size_save_at.set(0.0);
        let _ = save_ui_state(s);
    }
    if clock - s.slide_anim_at.get() < SLIDE_ANIM_S {
        tx.wake_after(Duration::from_millis(16));
        return true;
    }
    if let Some(job) = &s.job
        && !job.is_finished()
    {
        tx.wake_after(Duration::from_millis(50));
    }
    let slideshow_ticks_before = s.slideshow_ticks.get();
    poll_slideshow(s, clock, tx);
    if s.slideshow_ticks.get() != slideshow_ticks_before {
        return true;
    }
    let offset = grid_scroll_offset_px();
    if std::env::var_os("LAP_RUNE_SCROLL_TRACE").is_some() && (offset - s.grid_trace_last.get()).abs() >= 0.5 {
        s.grid_trace_last.set(offset);
        eprintln!("scroll_offset_px={offset:.1}");
    }
    if s.scroll_y > 0.0 && !s.window_mode && !s.grid_scroll_seeked.get() {
        s.grid_scroll_seeked.set(true);
        tx.scroll_to_instant("file-scroll", 0.0, s.scroll_y);
    }
    if s.window_mode {
        if let Some(job) = s.semantic_job.borrow().clone() {
            let (version, running) = {
                let g = job.lock().unwrap();
                (g.version, g.running)
            };
            if running {
                tx.wake_after(Duration::from_millis(100));
            }
            if version != s.semantic_seen_version.get() {
                s.semantic_seen_version.set(version);
                return true;
            }
        }
        if let Some(progress) = s.ai_progress.borrow().clone() {
            let (version, running) = {
                let p = progress.lock().unwrap();
                (p.version, p.running)
            };
            if running {
                tx.wake_after(Duration::from_millis(100));
            }
            if version != s.ai_seen_version.get() {
                s.ai_seen_version.set(version);
                return true;
            }
        }
        if s.view_mode.get() == 0 && s.screen_mode.get() == 0 && !s.viewer_open.get() {
            let (_, stride, total_rows) = grid_metrics(s);
            let start = s.grid_top_row.get();
            let end = (start + GRID_WINDOW_ROWS).min(total_rows);
            let visible_row = ((offset.max(0.0) / stride.max(1.0)).floor() as usize).min(total_rows.saturating_sub(1));
            if total_rows > GRID_WINDOW_ROWS
                && (visible_row < start + 3 || visible_row + 3 >= end)
            {
                let next_start = grid_window_start_for(offset, stride, total_rows);
                if next_start != start {
                    s.grid_top_row.set(next_start);
                    return true;
                }
            }
        }
        if std::env::var_os("LAP_RUNE_FRAME_TRACE").is_some() && !s.trace_scheduled.get() {
            s.trace_scheduled.set(true);
            tx.after_presented(trace_presented);
            tx.wake_after(Duration::ZERO);
        }
        // Interactive window: Rune's window loop drives video/frames and lifetime;
        // never run the headless 20s/120s watchdogs or continuous after_presented polling.
        // Mirror AVFoundation playhead into PlaybackState while playing, polling at ~10 fps
        // so progress/time controls stay live without burning a full 60 fps redraw loop.
        if let Some(video) = viewer_video_player(s) {
            let (keep_polling, changed) = {
                let mut playback = s.playback.borrow_mut();
                let before = playback.position_ms;
                let was_playing = playback.playing;
                if playback.playing {
                    let duration_s = playback.duration_ms.max(1) as f64 / 1000.0;
                    let t = video.time().clamp(0.0, duration_s);
                    playback.position_ms = (t * 1000.0).round() as u64;
                    if t >= duration_s - 0.005 {
                        if s.video_loop.get() {
                            // Lap loopVideo: AVFoundation wraps to 0; keep mirroring so the wrap shows.
                            playback.position_ms = ((video.time().clamp(0.0, duration_s)) * 1000.0).round() as u64;
                        } else {
                            playback.playing = false;
                            playback.position_ms = playback.duration_ms;
                        }
                    }
                }
                (playback.playing, playback.position_ms != before || playback.playing != was_playing)
            };
            if keep_polling {
                tx.wake_after(Duration::from_millis(100));
            }
            if changed {
                return true;
            }
        }
        return false;
    }
    if s.bench_scroll {
        if s.bench_render.get() {
            s.bench_render.set(false);
            return true;
        }
        if !s.finished.get() && clock > 120.0 {
            s.finished.set(true);
            let mut times = s.bench_ms.borrow().clone();
            times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
            println!(
                "{{\"bench_frames\":{},\"max_ms\":{:.2},\"timeout\":true}}",
                times.len(),
                times.last().copied().unwrap_or(0.0)
            );
            let _ = std::io::stdout().flush();
            tx.quit();
            return false;
        }
        if !s.finished.get() && !s.bench_waiting.get() {
            s.bench_waiting.set(true);
            tx.after_presented(on_bench_presented);
            tx.wake_after(Duration::ZERO);
        }
        return false;
    }
    if !s.finished.get() && clock > 20.0 {
        // Headless runners may only ever discard frames; never hang forever.
        s.finished.set(true);
        print!("{}", status_payload(s));
        let _ = std::io::stdout().flush();
        tx.quit();
        return false;
    }
    if !s.finished.get() {
        tx.after_presented(on_presented);
        tx.wake_after(Duration::ZERO);
        false
    } else {
        false
    }
}

fn main() {
    rune::prewarm_gpu();
    rune::text::prewarm_system_fonts();
    let mut cli = match parse_args() {
        Ok(cli) => cli,
        Err(error) => {
            eprintln!("lap-rune-bridge: {error}");
            std::process::exit(2);
        }
    };
    let launch_args: Vec<String> = std::env::args().skip(1).collect();
    if launch_args.is_empty() || launch_args.iter().all(|arg| arg.starts_with("-psn_")) {
        // Finder/open launch (optionally with the legacy -psn_ process serial arg) is the interactive app.
        cli.window = true;
        cli.passthrough.retain(|arg| !arg.starts_with("-psn_"));
    }
    let mutating_cli = !cli.import_files.is_empty()
        || cli.import_dest.is_some()
        || !cli.delete_files.is_empty()
        || !cli.delete_companions.is_empty()
        || cli.backup_to.is_some()
        || cli.restore_from.is_some()
        || cli.edit_output.is_some()
        || !cli.meta_files.is_empty()
        || cli.folder_create.is_some()
        || cli.folder_rename.is_some()
        || cli.folder_move.is_some()
        || cli.folder_delete.is_some()
        || cli.thumb_cache_root.is_some()
        || cli.cache_migration.is_some()
        || cli.dir_thumbs.is_some()
        || cli.thumb_maint.is_some()
        || cli.montage_output.is_some()
        || cli.freeform_output.is_some()
        || cli.album_admin.as_deref().is_some_and(|v| v.starts_with("delete:"))
        || cli.db_rename.is_some();
    lap_core::set_live_fs_allowed(cli.window);
    if mutating_cli
        && std::env::var_os("LAP_RUNE_FS_SANDBOX_ROOT").is_none()
        && std::env::var("LAP_RUNE_ALLOW_LIVE_FS").ok().as_deref() != Some("1")
        && !cli.window
    {
        eprintln!("FS mutation refused: set LAP_RUNE_FS_SANDBOX_ROOT to a temp root (headless/tests) or LAP_RUNE_ALLOW_LIVE_FS=1 (desktop app)");
        std::process::exit(2);
    }

    let settings_path = resolve_settings_path();
    if !cli.db_path.is_file()
        && cli.db_path == rune_default_db_path()
        && let Err(error) = lap_core::initialize_empty_library_db(&cli.db_path)
    {
        eprintln!("lap-rune-bridge: {error}");
        std::process::exit(2);
    }
    if let Some(cache_root) = cli.cache_root.as_ref() {
        if *cache_root == rune_default_cache_dir()
            && let Err(error) = std::fs::create_dir_all(cache_root)
        {
            eprintln!("lap-rune-bridge: create cache {}: {error}", cache_root.display());
            std::process::exit(2);
        }
        seed_isolated_settings(&settings_path, &cli.db_path, cache_root);
    }
    if let Some(op) = &cli.config_op {
        match handle_config_op(op, Some(&settings_path), cli.cache_root.as_ref()) {
            Ok(line) => println!("{line}"),
            Err(error) => { eprintln!("StorageConfig unavailable: {error}"); std::process::exit(2); }
        }
        return;
    }
    if let Some(album_id) = cli.index_album {
        let count = std::cell::Cell::new(0u64);
        let cancel_after = cli.index_cancel_after;
        let mut last_progress = 0u64;
        let ffmpeg = resource_ffmpeg(false);
        let mut fallback = |src: &Path, out: &Path| -> Result<u64, String> {
            let ext = src
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let is_video = matches!(ext.as_str(), "mp4" | "mov" | "m4v" | "avi" | "mkv" | "mts" | "m2ts");
            let is_heic = matches!(ext.as_str(), "heic" | "heif");
            let is_raw = matches!(ext.as_str(), "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw");
            if is_heic {
                let bytes = lap_native::heif::get_heif_thumbnail(
                    &src.to_string_lossy(),
                    1,
                    256,
                )?
                .ok_or_else(|| format!("heif thumbnail unavailable: {}", src.display()))?;
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("thumb dir: {e}"))?;
                }
                let tmp = out.with_extension(format!("jpg.tmp-{}", std::process::id()));
                std::fs::write(&tmp, &bytes).map_err(|e| format!("write heif thumb: {e}"))?;
                std::fs::rename(&tmp, out).map_err(|e| format!("install heif thumb: {e}"))?;
                return Ok(bytes.len() as u64);
            }
            if is_raw {
                let bytes = lap_native::libraw::get_raw_thumbnail(
                    &src.to_string_lossy(),
                    256,
                    lap_native::raw_display::RawDisplayOptions::rendered_bright(),
                )?
                .ok_or_else(|| format!("raw thumbnail unavailable: {}", src.display()))?;
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("thumb dir: {e}"))?;
                }
                let tmp = out.with_extension(format!("jpg.tmp-{}", std::process::id()));
                std::fs::write(&tmp, &bytes).map_err(|e| format!("write raw thumb: {e}"))?;
                std::fs::rename(&tmp, out).map_err(|e| format!("install raw thumb: {e}"))?;
                return Ok(bytes.len() as u64);
            }
            if is_video {
                if let Some(parent) = out.parent() {
                    std::fs::create_dir_all(parent).map_err(|e| format!("thumb dir: {e}"))?;
                }
                let status = std::process::Command::new(&ffmpeg)
                    .args(["-y", "-loglevel", "error", "-i"])
                    .arg(src)
                    .args(["-frames:v", "1", "-vf", "scale=256:256:force_original_aspect_ratio=decrease"])
                    .arg(out)
                    .status()
                    .map_err(|e| format!("ffmpeg poster: {e}"))?;
                if !status.success() || !out.exists() {
                    return Err(format!("ffmpeg poster failed for {}", src.display()));
                }
                return Ok(std::fs::metadata(out).map(|m| m.len()).unwrap_or(0));
            }
            Err(format!("unsupported fallback thumb: {}", src.display()))
        };
        let result = lap_core::index_album_cached(
            &cli.db_path,
            album_id,
            cli.cache_root.as_deref(),
            &cli.library_id,
            Some(&mut fallback),
            || cancel_after.is_some_and(|limit| count.get() >= limit),
            |scanned, total| {
                count.set(scanned);
                last_progress = total;
            },
        );
        match result {
            Ok(outcome) => {
                println!(
                    "AlbumIndex: album={} scanned={} total={} added={} skipped={} folders_added={} sidecars={} raw_jpeg_pairs={} thumbs_generated={} thumbs_pending={} cancelled={}",
                    outcome.album_id,
                    outcome.scanned,
                    last_progress,
                    outcome.files_added,
                    outcome.files_skipped,
                    outcome.folders_added,
                    outcome.sidecars_seen,
                    outcome.raw_jpeg_pairs,
                    outcome.thumbs_generated,
                    outcome.thumbs_pending,
                    outcome.cancelled
                );
                return;
            }
            Err(error) => {
                eprintln!("AlbumIndex unavailable: {error}");
                std::process::exit(2);
            }
        }
    }
    if cli.probe {
        let records = match SqliteFileQuery::new(&cli.db_path).query_files(&FilesQuery {
            offset: 0,
            limit: 10_000,
            name_contains: cli.search.clone(),
            ..Default::default()
        }) {
            Ok(records) => records,
            Err(error) => {
                eprintln!("lap-rune-bridge: probe query failed: {error}");
                std::process::exit(1);
            }
        };
        let albums = SqliteAlbumQuery::new(&cli.db_path)
            .list_albums()
            .map(|rows| rows.len())
            .unwrap_or(0);
        println!(
            "{{\"status\":\"ok\",\"lines\":{},\"albums\":{albums},\"files\":{},\"thumbs\":0}}",
            albums + 1,
            records.len()
        );
        println!("{{\"job\":\"probe\"}}");
        return;
    }
    if cli.face_index.is_some() || cli.face_match.is_some() {
        let det = cli
            .det_model
            .clone()
            .unwrap_or_else(|| resource_models_dir().join("det_500m.onnx"));
        let emb = cli
            .emb_model
            .clone()
            .unwrap_or_else(|| resource_models_dir().join("w600k_mbf.onnx"));
        if let Some(spec) = &cli.face_index {
            match spec.split_once(':') {
                Some((id, path)) => match id.trim().parse::<i64>() {
                    Ok(file_id) => match ai::detect_faces_retinaface(&det, Path::new(path)) {
                        Ok(faces) => {
                            let image_path = Path::new(path);
                            let mut stored = 0usize;
                            let mut dims = 0usize;
                            let mut rejected = 0usize;
                            let mut blur = 0.0f32;
                            let mut first_bbox = String::new();
                            for face in &faces {
                                let score = match ai::face_blur_score(image_path, face) {
                                    Ok(value) => value,
                                    Err(error) => {
                                        eprintln!("face index unavailable: {error}");
                                        std::process::exit(2);
                                    }
                                };
                                if face.confidence < ai::MIN_FACE_CONFIDENCE
                                    || score < ai::MIN_BLUR_SCORE
                                {
                                    rejected += 1;
                                    continue;
                                }
                                match ai::embed_face_mobilefacenet(&emb, image_path, face) {
                                    Ok(embedding) => {
                                        dims = embedding.len();
                                        if blur == 0.0 {
                                            blur = score;
                                        }
                                        let bbox_json = format!(
                                            "{{\"x\":{:.2},\"y\":{:.2},\"width\":{:.2},\"height\":{:.2},\"confidence\":{:.4}}}",
                                            face.x, face.y, face.width, face.height, face.confidence
                                        );
                                        if first_bbox.is_empty() {
                                            first_bbox = bbox_json.clone();
                                        }
                                        match lap_core::store_face(
                                            &cli.db_path,
                                            file_id,
                                            &bbox_json,
                                            &embedding,
                                        ) {
                                            Ok(_) => stored += 1,
                                            Err(error) => {
                                                eprintln!("face index unavailable: {error}");
                                                std::process::exit(2);
                                            }
                                        }
                                    }
                                    Err(error) => {
                                        eprintln!("face index unavailable: {error}");
                                        std::process::exit(2);
                                    }
                                }
                            }
                            println!(
                                "FaceIndex: file={file_id} detected={} stored={stored} rejected={rejected} blur={blur:.2} dims={dims} bbox={first_bbox}",
                                faces.len()
                            );
                        }
                        Err(error) => {
                            eprintln!("face index unavailable: {error}");
                            std::process::exit(2);
                        }
                    },
                    Err(_) => {
                        eprintln!("face index unavailable: bad file id");
                        std::process::exit(2);
                    }
                },
                None => {
                    eprintln!("face index unavailable: expected <file_id>:<image_path>");
                    std::process::exit(2);
                }
            }
        } else if let Some(query_path) = &cli.face_match {
            match ai::detect_faces_retinaface(&det, query_path) {
                Ok(faces) => match faces.first() {
                    Some(face) => match ai::embed_face_mobilefacenet(&emb, query_path, face) {
                        Ok(embedding) => match lap_core::nearest_faces(&cli.db_path, &embedding, 5) {
                            Ok(scores) => {
                                let items: Vec<String> = scores
                                    .iter()
                                    .map(|(face_id, file_id, score)| {
                                        format!("{face_id}:{file_id}:{score:.4}")
                                    })
                                    .collect();
                                println!(
                                    "FaceMatch: query_faces={} top=[{}]",
                                    faces.len(),
                                    items.join(" ")
                                );
                            }
                            Err(error) => {
                                eprintln!("face match unavailable: {error}");
                                std::process::exit(2);
                            }
                        },
                        Err(error) => {
                            eprintln!("face match unavailable: {error}");
                            std::process::exit(2);
                        }
                    },
                    None => println!("FaceMatch: query_faces=0 top=[]"),
                },
                Err(error) => {
                    eprintln!("face match unavailable: {error}");
                    std::process::exit(2);
                }
            }
        }
        return;
    }
    if cli.ai_embed.is_some() || cli.ai_nearest.is_some() || cli.ai_text.is_some() {
        let model = cli
            .ai_model
            .clone()
            .unwrap_or_else(|| resource_models_dir().join("vision_model.onnx"));
        if let Some(spec) = &cli.ai_embed {
            match spec.split_once(':') {
                Some((id, path)) => match id.trim().parse::<i64>() {
                    Ok(id) => match ai::embed_image_clip(&model, Path::new(path)) {
                        Ok(embedding) => {
                            let norm = embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
                            match lap_core::store_file_embedding(&cli.db_path, id, &embedding) {
                                Ok(updated) => {
                                    let first: Vec<String> = embedding
                                        .iter()
                                        .take(4)
                                        .map(|v| format!("{v:.4}"))
                                        .collect();
                                    println!(
                                        "AiEmbed: file={id} updated={updated} dims={} norm={norm:.4} first4=[{}]",
                                        embedding.len(),
                                        first.join(",")
                                    );
                                }
                                Err(error) => {
                                    eprintln!("ai embed unavailable: {error}");
                                    std::process::exit(2);
                                }
                            }
                        }
                        Err(error) => {
                            eprintln!("ai embed unavailable: {error}");
                            std::process::exit(2);
                        }
                    },
                    Err(_) => {
                        eprintln!("ai embed unavailable: bad file id");
                        std::process::exit(2);
                    }
                },
                None => {
                    eprintln!("ai embed unavailable: expected <file_id>:<image_path>");
                    std::process::exit(2);
                }
            }
        } else if let Some(text) = &cli.ai_text {
            let text_model = cli
                .ai_text_model
                .clone()
                .unwrap_or_else(|| resource_models_dir().join("text_model.onnx"));
            let tokenizer = cli
                .ai_tokenizer
                .clone()
                .unwrap_or_else(|| resource_models_dir().join("tokenizer.json"));
            match ai::embed_text_clip(&text_model, &tokenizer, text) {
                Ok(embedding) => {
                    let norm = embedding.iter().map(|v| v * v).sum::<f32>().sqrt();
                    match lap_core::nearest_embeddings(&cli.db_path, &embedding, cli.ai_limit) {
                        Ok(scores) => {
                            let items: Vec<String> = scores
                                .iter()
                                .map(|(id, score)| format!("{id}:{score:.4}"))
                                .collect();
                            println!(
                                "AiText: dims={} norm={norm:.4} top=[{}]",
                                embedding.len(),
                                items.join(" ")
                            );
                        }
                        Err(error) => {
                            eprintln!("ai text unavailable: {error}");
                            std::process::exit(2);
                        }
                    }
                }
                Err(error) => {
                    eprintln!("ai text unavailable: {error}");
                    std::process::exit(2);
                }
            }
        } else if let Some(query_path) = &cli.ai_nearest {
            match ai::embed_image_clip(&model, query_path) {
                Ok(embedding) => match lap_core::nearest_embeddings(
                    &cli.db_path,
                    &embedding,
                    cli.ai_limit,
                ) {
                    Ok(scores) => {
                        let items: Vec<String> = scores
                            .iter()
                            .map(|(id, score)| format!("{id}:{score:.4}"))
                            .collect();
                        println!("AiNearest: {}", items.join(" "));
                    }
                    Err(error) => {
                        eprintln!("ai nearest unavailable: {error}");
                        std::process::exit(2);
                    }
                },
                Err(error) => {
                    eprintln!("ai nearest unavailable: {error}");
                    std::process::exit(2);
                }
            }
        }
        return;
    }
    if let Some(output) = &cli.freeform_output {
        if output.exists() {
            eprintln!("freeform montage unavailable: destination exists: {}", output.display());
            std::process::exit(2);
        }
        let dims = cli
            .freeform_page
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse::<u32>().ok()?, h.parse::<u32>().ok()?)));
        let (page_w, page_h) = match dims {
            Some((w, h)) if w > 0 && h > 0 => (w, h),
            _ => {
                eprintln!("freeform montage unavailable: bad --freeform-page");
                std::process::exit(2);
            }
        };
        if cli.freeform_items.is_empty() {
            eprintln!("freeform montage unavailable: need --freeform-item");
            std::process::exit(2);
        }
        let mut parsed = Vec::new();
        for spec in &cli.freeform_items {
            let parts: Vec<&str> = spec.split(':').collect();
            if parts.len() != 6 {
                eprintln!("freeform montage unavailable: expected <path>:x:y:w:h:border");
                std::process::exit(2);
            }
            let nums: Vec<f32> = parts[1..6].iter().filter_map(|v| v.parse().ok()).collect();
            if nums.len() != 5 {
                eprintln!("freeform montage unavailable: bad item numbers");
                std::process::exit(2);
            }
            parsed.push((PathBuf::from(parts[0]), nums[0], nums[1], nums[2], nums[3], nums[4]));
        }
        let border_color = cli.freeform_border_color.as_str();
        let mut filters = vec![format!(
            "color=c={}:s={}x{}[base0]",
            cli.freeform_background, page_w, page_h
        )];
        for (i, (_, x, y, w, h, border)) in parsed.iter().enumerate() {
            let fx = (x * page_w as f32).round().max(0.0) as u32;
            let fy = (y * page_h as f32).round().max(0.0) as u32;
            let fw = (w * page_w as f32).round().max(1.0) as u32;
            let fh = (h * page_h as f32).round().max(1.0) as u32;
            let b = (border * page_w as f32).round().max(0.0) as u32;
            let inner_w = fw.saturating_sub(2 * b).max(1);
            let inner_h = fh.saturating_sub(2 * b).max(1);
            filters.push(format!(
                "[{i}:v]scale={inner_w}:{inner_h}:force_original_aspect_ratio=increase,crop={inner_w}:{inner_h},pad={}:{}:{b}:{b}:{border_color}[item{i}]",
                inner_w + 2 * b,
                inner_h + 2 * b
            ));
            filters.push(format!("[base{i}][item{i}]overlay={fx}:{fy}[base{}]", i + 1));
        }
        let ffmpeg = resource_ffmpeg(false);
        let tmp_out = output.with_file_name(format!(
            ".{}.tmp-freeform.png",
            output
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "freeform".to_string())
        ));
        let mut cmd = std::process::Command::new(&ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
        for (path, _, _, _, _, _) in &parsed {
            cmd.arg("-i").arg(path);
        }
        let map = format!("[base{}]", parsed.len());
        cmd.args(["-filter_complex", &filters.join(";"), "-map", &map, "-frames:v", "1"])
            .arg(&tmp_out);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                if let Some(parent) = output.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(error) = std::fs::rename(&tmp_out, output) {
                    let _ = std::fs::remove_file(&tmp_out);
                    eprintln!("freeform montage unavailable: install {}: {error}", output.display());
                    std::process::exit(2);
                }
                let png_dims = std::fs::read(output)
                    .ok()
                    .and_then(|bytes| lap_core::png_header(&bytes))
                    .map(|(w, h, bits, _)| format!("{w}x{h}+bits={bits}"))
                    .unwrap_or_else(|| "unknown".to_string());
                println!(
                    "FreeformMontage: items={} page={}x{} background={} borderColor={} out={} dims={}",
                    parsed.len(),
                    page_w,
                    page_h,
                    cli.freeform_background,
                    border_color,
                    output.display(),
                    png_dims
                );
                return;
            }
            Ok(out) => {
                let _ = std::fs::remove_file(&tmp_out);
                eprintln!(
                    "freeform montage unavailable: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
                std::process::exit(2);
            }
            Err(error) => {
                eprintln!("freeform montage unavailable: {error}");
                std::process::exit(2);
            }
        }
    }
    if let Some(output) = &cli.montage_output {
        if output.exists() {
            eprintln!("montage unavailable: destination exists: {}", output.display());
            std::process::exit(2);
        }
        if cli.montage_files.len() < 2 {
            eprintln!("montage unavailable: need at least 2 --montage-file inputs");
            std::process::exit(2);
        }
        let border = cli.montage_border;
        let spacing = cli.montage_spacing;
        let color = cli.montage_color.as_str();
        let mut filters = Vec::new();
        for i in 0..cli.montage_files.len() {
            filters.push(format!(
                "[{i}:v]pad=iw+{}:ih+{}:{border}:{border}:{color}[v{i}]",
                border.saturating_mul(2).saturating_add(spacing),
                border.saturating_mul(2)
            ));
        }
        let inputs: String = (0..cli.montage_files.len())
            .map(|i| format!("[v{i}]"))
            .collect();
        filters.push(format!(
            "{inputs}hstack=inputs={}[out]",
            cli.montage_files.len()
        ));
        let ffmpeg = resource_ffmpeg(false);
        let tmp_out = output.with_file_name(format!(
            ".{}.tmp-montage.png",
            output
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "montage".to_string())
        ));
        let mut cmd = std::process::Command::new(&ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y"]);
        for file in &cli.montage_files {
            cmd.arg("-i").arg(file);
        }
        cmd.args(["-filter_complex", &filters.join(";"), "-map", "[out]", "-frames:v", "1"])
            .arg(&tmp_out);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                if let Some(parent) = output.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                if let Err(error) = std::fs::rename(&tmp_out, output) {
                    let _ = std::fs::remove_file(&tmp_out);
                    eprintln!("montage unavailable: install {}: {error}", output.display());
                    std::process::exit(2);
                }
                let dims = std::fs::read(output)
                    .ok()
                    .and_then(|bytes| lap_core::png_header(&bytes))
                    .map(|(w, h, bits, _)| format!("{w}x{h}+bits={bits}"))
                    .unwrap_or_else(|| "unknown".to_string());
                println!(
                    "Montage: files={} cols={} border={} spacing={} color={} out={} dims={}",
                    cli.montage_files.len(),
                    cli.montage_files.len(),
                    border,
                    spacing,
                    color,
                    output.display(),
                    dims
                );
                return;
            }
            Ok(out) => {
                let _ = std::fs::remove_file(&tmp_out);
                eprintln!(
                    "montage unavailable: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
                std::process::exit(2);
            }
            Err(error) => {
                eprintln!("montage unavailable: {error}");
                std::process::exit(2);
            }
        }
    }
    if let Some(output) = &cli.edit_output {
        if output.exists() {
            eprintln!("edit apply unavailable: destination exists: {}", output.display());
            std::process::exit(2);
        }
        let plan = BasicEditor.normalize_edit(&EditPlan {
            rotate_degrees: cli.edit_rotate,
            flip_horizontal: cli.edit_hflip,
            flip_vertical: false,
            crop: None,
        });
        let plan = match plan {
            Ok(plan) => plan,
            Err(error) => {
                eprintln!("edit apply unavailable: {error}");
                std::process::exit(2);
            }
        };
        let mut filters: Vec<&str> = Vec::new();
        if plan.flip_horizontal {
            filters.push("hflip");
        }
        if plan.flip_vertical {
            filters.push("vflip");
        }
        match plan.rotate_degrees {
            90 => filters.push("transpose=1"),
            180 => {
                filters.push("hflip");
                filters.push("vflip");
            }
            270 => filters.push("transpose=2"),
            _ => {}
        }
        let ffmpeg = resource_ffmpeg(false);
        let tmp_out = output.with_file_name(format!(
            ".{}.tmp-apply.png",
            output.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "edit".to_string())
        ));
        let mut cmd = std::process::Command::new(&ffmpeg);
        cmd.args(["-hide_banner", "-loglevel", "error", "-y", "-i"]);
        cmd.arg(&cli.thumb_path);
        if !filters.is_empty() {
            cmd.args(["-vf", &filters.join(",")]);
        }
        cmd.args(["-frames:v", "1"]).arg(&tmp_out);
        match cmd.output() {
            Ok(out) if out.status.success() => {
                if let Some(parent) = output.parent() {
                    let _ = std::fs::create_dir_all(parent);
                }
                match std::fs::rename(&tmp_out, output) {
                    Ok(()) => {}
                    Err(error) => {
                        let _ = std::fs::remove_file(&tmp_out);
                        eprintln!("edit apply unavailable: install {}: {error}", output.display());
                        std::process::exit(2);
                    }
                }
                let dims = std::fs::read(output)
                    .ok()
                    .and_then(|bytes| lap_core::png_header(&bytes))
                    .map(|(w, h, bits, _)| format!("{w}x{h}+bits={bits}"))
                    .unwrap_or_else(|| "unknown".to_string());
                println!(
                    "EditApply: rotate={} hflip={} filters=[{}] out={} dims={}",
                    plan.rotate_degrees,
                    plan.flip_horizontal,
                    filters.join(","),
                    output.display(),
                    dims
                );
                return;
            }
            Ok(out) => {
                let _ = std::fs::remove_file(&tmp_out);
                eprintln!(
                    "edit apply unavailable: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                );
                std::process::exit(2);
            }
            Err(error) => {
                eprintln!("edit apply unavailable: {error}");
                std::process::exit(2);
            }
        }
    }
    if let Some(backup_to) = &cli.backup_to {
        let cache_root = cli
            .backup_cache_root
            .clone()
            .or_else(|| cli.db_path.parent().map(|p| p.to_path_buf()))
            .unwrap_or_default();
        match lap_core::backup_library(&cli.db_path, &cache_root, backup_to) {
            Ok(stats) => println!(
                "{{\"backup\":\"ok\",\"db_bytes\":{},\"cache_files\":{},\"cache_bytes\":{}}}",
                stats.db_bytes, stats.cache_files, stats.cache_bytes
            ),
            Err(error) => {
                eprintln!("backup unavailable: {error}");
                std::process::exit(2);
            }
        }
        return;
    }
    if let Some(restore_from) = &cli.restore_from {
        let db_dest = cli.restore_db_dest.clone().unwrap_or_default();
        let thumb_dest = cli.restore_thumb_dest.clone().unwrap_or_default();
        match lap_core::restore_library(restore_from, &db_dest, &thumb_dest) {
            Ok(stats) => println!(
                "{{\"restore\":\"ok\",\"db_bytes\":{},\"cache_files\":{},\"cache_bytes\":{}}}",
                stats.db_bytes, stats.cache_files, stats.cache_bytes
            ),
            Err(error) => {
                eprintln!("restore unavailable: {error}");
                std::process::exit(2);
            }
        }
        return;
    }
    if let Some(path) = &cli.image_soak {
        let bytes = match std::fs::read(path) {
            Ok(bytes) => bytes,
            Err(error) => {
                eprintln!("image soak read {}: {error}", path.display());
                std::process::exit(2);
            }
        };
        let cache = ImageCache::new(Arc::new(|| {}));
        let frames = cli.image_soak_frames.max(1);
        let mut times = Vec::with_capacity(frames);
        for index in 0..frames {
            let target = 256.0 + (index as f32) * 128.0;
            let started = std::time::Instant::now();
            let chunk: Arc<[u8]> = Arc::from(bytes.clone().into_boxed_slice());
            let image = cache.load_scaled(chunk, target, 2.0);
            let _ = image.wait();
            times.push(started.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
        let p50 = times[times.len() / 2];
        let max = times.last().copied().unwrap_or(0.0);
        println!(
            "{{\"image_soak_frames\":{},\"bytes\":{},\"p50_ms\":{:.2},\"max_ms\":{:.2}}}",
            frames,
            bytes.len(),
            p50,
            max
        );
        return;
    }
    let album_lines = match SqliteAlbumQuery::new(&cli.db_path).list_albums() {
        Ok(albums) => albums
            .iter()
            .map(|album| {
                format!(
                    "Album [{}] {} — {}",
                    album.id,
                    album.name,
                    album
                        .total
                        .map(|total| total.to_string())
                        .unwrap_or_else(|| "?".to_string())
                )
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Err(error) => format!("Albums unavailable: {error}"),
    };
    let backend = SqliteFileQuery::new(&cli.db_path);
    let query = FilesQuery {
        offset: 0,
        limit: 10_000,
        name_contains: cli.search.clone(),
        ..Default::default()
    };
    let mut db_recovery = false;
    let records = match backend.query_files(&query) {
        Ok(records) => records,
        Err(error) => {
            eprintln!("lap-rune-bridge: query failed: {error}");
            if cli.window {
                db_recovery = true;
                Vec::new()
            } else {
                std::process::exit(1);
            }
        }
    };

    let info_line = match SqliteFileInfo::new(&cli.db_path).file_info(1) {
        Ok(Some(record)) => format!(
            "Info #{} {} {}x{:?} taken={:?}",
            record.id,
            record.name,
            record.width.map(|w| w.to_string()).unwrap_or_default(),
            record.height.map(|h| h.to_string()).unwrap_or_default(),
            record.taken_date
        ),
        Ok(None) => "Info: none".to_string(),
        Err(error) => format!("Info unavailable: {error}"),
    };
    let advanced_line = match SqliteAdvancedStatus::new(&cli.db_path).advanced_status() {
        Ok(status) => format!(
            "Advanced: faces in {} file(s), {} person(s), duplicates {} group(s)/{} file(s), similar {} group(s), ai-indexed {}",
            status.face_file_count,
            status.person_count,
            status.duplicate_group_count,
            status.duplicate_file_count,
            status.similar_group_count,
            status.ai_indexed_count
        ),
        Err(error) => format!("Advanced unavailable: {error}"),
    };
    let release_line = format!(
        "Release: gh assets [{}]",
        StaticReleaseManifest::lap_rune_v1()
            .release_assets()
            .iter()
            .map(|asset| asset.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );
    let supplemental = lap_core::sqlite_sidebar_filters(&cli.db_path);
    let mut sidebar_filter_ids: Vec<Option<Vec<i64>>> = album_lines
        .lines()
        .map(|_| None)
        .collect();
    let mut sidebar_builder = album_lines.clone();
    for (label, ids) in &supplemental {
        if !sidebar_builder.is_empty() {
            sidebar_builder.push('\n');
        }
        sidebar_builder.push_str(label);
        sidebar_filter_ids.push(Some(ids.clone()));
    }
    let sidebar_lines: Rc<RefCell<String>> = Rc::new(RefCell::new(sidebar_builder));
    let state_sidebar_filter_ids: Rc<RefCell<Vec<Option<Vec<i64>>>>> = Rc::new(RefCell::new(sidebar_filter_ids));
    let media_line = match FormatSniffer.probe_media(&cli.thumb_path) {
        Ok(probe) => format!(
            "Media: {} {} {}B {}",
            probe.kind, probe.path, probe.byte_len, probe.detail
        ),
        Err(error) => format!("Media unavailable: {error}"),
    };
    let ffmpeg_bin = resource_ffmpeg(false);
    let hdr_line = match std::fs::read(&cli.thumb_path)
        .ok()
        .and_then(|bytes| lap_core::png_header(&bytes).map(|(_, _, bits, _)| bits))
    {
        Some(bits) if bits > 8 => {
            match std::process::Command::new(&ffmpeg_bin)
                .args(["-hide_banner", "-loglevel", "error", "-i"])
                .arg(&cli.thumb_path)
                .args(["-frames:v", "1", "-f", "rawvideo", "-pix_fmt", "rgb48le", "pipe:1"])
                .output()
            {
                Ok(out) if out.status.success() && out.stdout.len() >= 6 => {
                    let mapped = lap_core::tone_map_rgb48le(&out.stdout);
                    let first = mapped.get(0..3).unwrap_or(&[0, 0, 0]);
                    format!(
                        "Hdr: {}-bit rgb48le -> rgb8 pixels={} first=({},{},{})",
                        bits,
                        mapped.len() / 3,
                        first[0],
                        first[1],
                        first[2]
                    )
                }
                Ok(out) => format!(
                    "Hdr unavailable: {}",
                    String::from_utf8_lossy(&out.stderr).trim()
                ),
                Err(error) => format!("Hdr unavailable: {error}"),
            }
        }
        _ => "Hdr: sdr".to_string(),
    };
    let motion_line = match std::fs::read(&cli.thumb_path) {
        Ok(bytes) => {
            let info = MotionPhotoReader.motion_info(&bytes);
            if info.has_motion {
                format!("Motion: embedded {} bytes offset={}", info.video_len, info.video_offset)
            } else {
                "Motion: none".to_string()
            }
        }
        Err(error) => format!("Motion unavailable: {error}"),
    };
    let motion_info_line = match std::fs::read(&cli.thumb_path) {
        Ok(bytes) => {
            let info = MotionPhotoReader.motion_info(&bytes);
            format!(
                "MotionInfo: has_motion={} offset={} len={}",
                info.has_motion, info.video_offset, info.video_len
            )
        }
        Err(error) => format!("MotionInfo unavailable: {error}"),
    };
    let clip_duration_ms: u64 = 0;
    let playback_line = "Playback: per-record viewer player (no temp clip)".to_string();
    let (live_pairs, live_line) =
        match lap_core::LivePhotoBackend::live_photo_pairs(&lap_core::SqliteLivePhotoQuery::new(
            &cli.db_path,
        )) {
            Ok(pairs) => {
                let line = match pairs.first() {
                    Some(pair) => format!(
                        "LivePair: {} paired (first image {} -> video {})",
                        pairs.len(),
                        pair.image_id,
                        pair.video_id
                    ),
                    None => "LivePair: 0 paired".to_string(),
                };
                (pairs, line)
            }
            Err(error) => (Vec::new(), format!("LivePair unavailable: {error}")),
        };
    let map_line = match (cli.map_lat, cli.map_lon) {
        (Some(lat), Some(lon)) => {
            let mut vp = lap_core::MapViewport::new(lat, lon, cli.map_zoom);
            vp.pan_by_tiles(cli.map_pan_x, cli.map_pan_y);
            apply_map_events(&mut vp, &cli.events);
            let (x, y) = vp.center_tile();
            format!(
                "Map: z{} center tile {}/{} markers={} tile_cache={}",
                vp.zoom,
                x,
                y,
                cli.markers.len(),
                cli.tile_cache_dir
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| "none".to_string())
            )
        }
        _ => "Map: (no coordinate)".to_string(),
    };
    let similar_line = if cli.similar_scan {
        let polls = std::cell::Cell::new(0usize);
        let cancel_after = cli.similar_cancel_after;
        match lap_core::scan_similar_images(&cli.db_path, cli.similar_threshold, || {
            let seen = polls.get() + 1;
            polls.set(seen);
            cancel_after.is_some_and(|limit| seen > limit)
        }) {
            Ok(outcome) => {
                let top: Vec<String> = outcome
                    .top
                    .iter()
                    .map(|(a, b, s)| format!("{a}-{b}:{s:.4}"))
                    .collect();
                format!(
                    "SimilarScan: pairs={} cancelled={} top=[{}]",
                    outcome.pairs,
                    outcome.cancelled,
                    top.join(" ")
                )
            }
            Err(error) => format!("SimilarScan unavailable: {error}"),
        }
    } else {
        String::new()
    };
    let dedup_line = if cli.dedup_scan {
        let polls = std::cell::Cell::new(0usize);
        let cancel_after = cli.dedup_cancel_after;
        match lap_core::scan_duplicates(&cli.db_path, || {
            let seen = polls.get() + 1;
            polls.set(seen);
            cancel_after.is_some_and(|limit| seen > limit)
        }) {
            Ok(outcome) => format!(
                "DedupScan: groups={} duplicate_files={} cancelled={}",
                outcome.groups, outcome.duplicate_files, outcome.cancelled
            ),
            Err(error) => format!("DedupScan unavailable: {error}"),
        }
    } else {
        String::new()
    };
    let xmp_line = match cli.xmp_rating {
        Some(rating) => match lap_core::XmpSidecar::write_rating(&cli.thumb_path, rating) {
            Ok(path) => format!("Xmp: rating={rating} path={path}"),
            Err(error) => format!("Xmp unavailable: {error}"),
        },
        None => match lap_core::XmpSidecar::read(&cli.thumb_path) {
            Ok(Some(text)) => format!("Xmp: existing {} bytes", text.len()),
            Ok(None) => "Xmp: none".to_string(),
            Err(error) => format!("Xmp unavailable: {error}"),
        },
    };
    let folder_op_line = if let Some(spec) = &cli.folder_create {
        let mut parts = spec.splitn(3, ':');
        let album_id = parts.next().and_then(|v| v.parse::<i64>().ok());
        let name = parts.next();
        let path = parts.next();
        match (album_id, name, path) {
            (Some(album_id), Some(name), Some(path)) => {
                match lap_core::FolderOps::create(&cli.db_path, album_id, path, name) {
                    Ok(id) => format!("FolderOp: create id={id} path={}", PathBuf::from(path).join(name).display()),
                    Err(error) => format!("FolderOp unavailable: {error}"),
                }
            }
            _ => "FolderOp unavailable: expected <album_id>:<name>:<parent_path>".to_string(),
        }
    } else if let Some(spec) = &cli.folder_rename {
        match spec.split_once(':') {
            Some((id, name)) => match id.trim().parse::<i64>() {
                Ok(id) => match lap_core::FolderOps::rename(&cli.db_path, id, name) {
                    Ok(path) => format!("FolderOp: rename id={id} path={path}"),
                    Err(error) => format!("FolderOp unavailable: {error}"),
                },
                Err(_) => "FolderOp unavailable: bad folder id".to_string(),
            },
            None => "FolderOp unavailable: expected <folder_id>:<new_name>".to_string(),
        }
    } else if let Some(spec) = &cli.folder_move {
        let mut parts = spec.splitn(3, ':');
        let id = parts.next().and_then(|v| v.parse::<i64>().ok());
        let album = parts.next().and_then(|v| v.parse::<i64>().ok());
        let parent = parts.next();
        match (id, album, parent) {
            (Some(id), Some(album), Some(parent)) => {
                let old_album = lap_core::folder_album_id(&cli.db_path, id).ok();
                match lap_core::FolderOps::move_to(&cli.db_path, id, album, parent) {
                    Ok(path) => {
                        let mut thumbs_moved = 0usize;
                        let mut thumb_error: Option<String> = None;
                        if let (Some(old), Some(cache_root)) =
                            (old_album, cli.thumb_cache_root.as_ref())
                        {
                            for ext in ["jpg", "webp", "png"] {
                                match lap_core::relocate_folder_thumbs(
                                    &cli.db_path,
                                    id,
                                    old,
                                    album,
                                    cache_root,
                                    &cli.library_id,
                                    ext,
                                ) {
                                    Ok(count) => thumbs_moved += count,
                                    Err(error) => {
                                        thumb_error = Some(error);
                                        break;
                                    }
                                }
                            }
                        }
                        match thumb_error {
                            Some(error) => {
                                format!("FolderOp unavailable: move id={id} thumbs: {error}")
                            }
                            None => format!(
                                "FolderOp: move id={id} album={album} path={path} thumbs_moved={thumbs_moved}"
                            ),
                        }
                    }
                    Err(error) => format!("FolderOp unavailable: {error}"),
                }
            }
            _ => "FolderOp unavailable: expected <folder_id>:<album_id>:<parent_path>".to_string(),
        }
    } else if let Some(folder_id) = cli.folder_delete {
        let decision = if cli.folder_permanent {
            lap_core::DeleteDecision::Permanent { confirmed: true }
        } else {
            lap_core::DeleteDecision::Trash
        };
        let trash_dir = cli
            .folder_trash_dir
            .clone()
            .unwrap_or_else(|| std::env::temp_dir().join("lap-rune-folder-trash"));
        match lap_core::FolderOps::delete(
            &cli.db_path,
            folder_id,
            decision,
            &trash_dir,
            |path, trash_dir| {
                std::fs::create_dir_all(trash_dir).map_err(|e| e.to_string())?;
                let target = trash_dir.join(
                    path.file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| "folder".to_string()),
                );
                std::fs::rename(path, target).map_err(|e| e.to_string())
            },
        ) {
            Ok(files) => format!("FolderOp: delete id={folder_id} files={files}"),
            Err(error) => format!("FolderOp unavailable: {error}"),
        }
    } else {
        String::new()
    };
    let metadata_line = if cli.meta_files.is_empty() {
        String::new()
    } else {
        let mut items = Vec::new();
        let mut parse_err = None;
        for spec in &cli.meta_files {
            match spec.split_once(':') {
                Some((id, path)) => match id.trim().parse::<i64>() {
                    Ok(id) => items.push((id, PathBuf::from(path))),
                    Err(_) => parse_err = Some(format!("bad file id {id}")),
                },
                None => parse_err = Some("expected <file_id>:<path>".to_string()),
            }
        }
        if let Some(error) = parse_err {
            format!("MetadataBatch unavailable: {error}")
        } else {
            let patch = lap_core::MetadataPatch {
                rating: cli.meta_rating,
                title: cli.meta_title.clone(),
                description: cli.meta_description.clone(),
            };
            match lap_core::update_metadata_batch(&cli.db_path, &items, &patch) {
                Ok(updated) => format!("MetadataBatch: updated={updated}"),
                Err(error) => format!("MetadataBatch unavailable: {error}"),
            }
        }
    };
    let delete_line = if cli.delete_files.is_empty() {
        String::new()
    } else {
        let mut primaries = Vec::new();
        let mut parse_err = None;
        for spec in &cli.delete_files {
            match spec.split_once(':') {
                Some((id, path)) => match id.trim().parse::<i64>() {
                    Ok(id) => primaries.push((id, PathBuf::from(path))),
                    Err(_) => parse_err = Some(format!("bad file id {id}")),
                },
                None => parse_err = Some("expected <file_id>:<path>".to_string()),
            }
        }
        if let Some(error) = parse_err {
            format!("DeleteGroup unavailable: {error}")
        } else {
            let trash_dir = cli.trash_dir.clone().unwrap_or_else(|| std::env::temp_dir().join("lap-rune-trash"));
            let decision = if cli.delete_permanent {
                lap_core::DeleteDecision::Permanent { confirmed: true }
            } else {
                lap_core::DeleteDecision::Trash
            };
            let trash = |path: &std::path::Path| -> Result<(), String> {
                std::fs::create_dir_all(&trash_dir)
                    .map_err(|e| format!("create trash dir: {e}"))?;
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| "file".to_string());
                let mut target = trash_dir.join(&name);
                if target.exists() {
                    target = trash_dir.join(format!("{}-{}", name, std::process::id()));
                }
                std::fs::rename(path, &target)
                    .map_err(|e| format!("move to trash {}: {}", target.display(), e))
            };
            match lap_core::delete_group(
                &cli.db_path,
                &primaries,
                &cli.delete_companions,
                decision,
                trash,
            ) {
                Ok(outcome) => format!(
                    "DeleteGroup: cancelled={} deleted={}",
                    outcome.cancelled,
                    outcome.deleted.len()
                ),
                Err(error) => format!("DeleteGroup unavailable: {error}"),
            }
        }
    };
    let import_line = if let Some(dest_root) = &cli.import_dest {
        let mode = if cli.import_move {
            lap_core::ImportMode::Move
        } else {
            lap_core::ImportMode::Copy
        };
        match lap_core::import_and_organize(&cli.import_files, dest_root, mode) {
            Ok(outcomes) => format!(
                "ImportOrganize: imported={} skipped={} dest_root={}",
                outcomes.iter().filter(|o| !o.skipped_duplicate).count(),
                outcomes.iter().filter(|o| o.skipped_duplicate).count(),
                dest_root.display()
            ),
            Err(error) => format!("ImportOrganize unavailable: {error}"),
        }
    } else {
        String::new()
    };
    let db_rename_line = if let Some(spec) = &cli.db_rename {
        let policy = match cli.rename_policy.as_str() {
            "skip" => lap_core::RenameConflictPolicy::Skip,
            "reject" => lap_core::RenameConflictPolicy::Reject,
            _ => lap_core::RenameConflictPolicy::Suffix,
        };
        match spec.split_once(':') {
            Some((file_id, new_name)) => match file_id.trim().parse::<i64>() {
                Ok(id) => match lap_core::apply_batch_rename(
                    &cli.db_path,
                    &[(id, cli.thumb_path.clone(), new_name.to_string())],
                    policy,
                ) {
                    Ok(outcomes) => outcomes
                        .iter()
                        .map(|o| {
                            format!(
                                "DbRename: file={} skipped={} to={}",
                                o.file_id,
                                o.skipped,
                                o.to.as_deref().unwrap_or("-")
                            )
                        })
                        .collect::<Vec<_>>()
                        .join("; "),
                    Err(error) => format!("DbRename unavailable: {error}"),
                },
                Err(_) => format!("DbRename unavailable: bad file id {file_id}"),
            },
            None => "DbRename unavailable: expected <file_id>:<new_name>".to_string(),
        }
    } else {
        String::new()
    };
    let album_op_line = if let Some(spec) = &cli.album_op {
        match spec.splitn(3, ':').collect::<Vec<_>>().as_slice() {
            ["access", id] => match id.parse::<i64>() {
                Ok(album_id) => match lap_core::album_accessibility(&cli.db_path, album_id) {
                    Ok(Some((path, exists))) => {
                        format!("AlbumOp: access id={album_id} path={path} exists={exists}")
                    }
                    Ok(None) => format!("AlbumOp: access id={album_id} missing"),
                    Err(error) => format!("AlbumOp unavailable: {error}"),
                },
                Err(_) => "AlbumOp unavailable: bad album id".to_string(),
            },
            ["preview", id, new_root] => match id.parse::<i64>() {
                Ok(album_id) => match lap_core::preview_album_relink(
                    &cli.db_path,
                    album_id,
                    Path::new(new_root),
                ) {
                    Ok(p) => format!(
                        "AlbumOp: preview id={} old={} new={} folders={} root_exists={}",
                        p.album_id, p.old_path, p.new_path, p.folder_count, p.root_exists
                    ),
                    Err(error) => format!("AlbumOp unavailable: {error}"),
                },
                Err(_) => "AlbumOp unavailable: bad album id".to_string(),
            },
            ["relink", id, new_root] => match id.parse::<i64>() {
                Ok(album_id) => match lap_core::relink_album(
                    &cli.db_path,
                    album_id,
                    Path::new(new_root),
                ) {
                    Ok(updated) => format!("AlbumOp: relink id={album_id} updated_folders={updated}"),
                    Err(error) => format!("AlbumOp unavailable: {error}"),
                },
                Err(_) => "AlbumOp unavailable: bad album id".to_string(),
            },
            _ => "AlbumOp unavailable: expected access:<id>|preview:<id>:<root>|relink:<id>:<root>".to_string(),
        }
    } else {
        "AlbumOp: not requested".to_string()
    };
    let library_op_line = match (&cli.library_file, &cli.library_op) {
        (Some(file), Some(spec)) => {
            let parts = spec.splitn(4, ':').collect::<Vec<_>>();
            let result = match parts.as_slice() {
                ["list"] => lap_core::LibraryStore::list(file).map(|entries| {
                    format!(
                        "LibraryOp: list=[{}]",
                        entries
                            .iter()
                            .map(|e| format!(
                                "{}:{}:{}:hidden={}:order={}",
                                e.id, e.name, e.path, e.hidden, e.order
                            ))
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                }),
                ["add", name, path] => lap_core::LibraryStore::add(file, name, path)
                    .map(|id| format!("LibraryOp: add id={id} name={name} path={path}")),
                ["edit", id, name, path] => id
                    .parse::<i64>()
                    .map_err(|_| "bad library id".to_string())
                    .and_then(|id| {
                        lap_core::LibraryStore::edit(file, id, name, path)
                            .map(|changed| format!("LibraryOp: edit id={id} changed={changed}"))
                    }),
                ["remove", id] => id
                    .parse::<i64>()
                    .map_err(|_| "bad library id".to_string())
                    .and_then(|id| {
                        lap_core::LibraryStore::remove(file, id)
                            .map(|changed| format!("LibraryOp: remove id={id} changed={changed}"))
                    }),
                ["hide", id, flag] => id
                    .parse::<i64>()
                    .map_err(|_| "bad library id".to_string())
                    .and_then(|id| {
                        lap_core::LibraryStore::set_hidden(file, id, *flag == "1" || *flag == "on")
                            .map(|changed| format!("LibraryOp: hide id={id} hidden={flag} changed={changed}"))
                    }),
                ["reorder", id, order] => id
                    .parse::<i64>()
                    .map_err(|_| "bad library id".to_string())
                    .and_then(|id| {
                        order
                            .parse::<i64>()
                            .map_err(|_| "bad library order".to_string())
                            .and_then(|order| {
                                lap_core::LibraryStore::reorder(file, id, order).map(|changed| {
                                    format!("LibraryOp: reorder id={id} order={order} changed={changed}")
                                })
                            })
                    }),
                _ => Err("expected list|add:<name>:<path>|edit:<id>:<name>:<path>|remove:<id>|hide:<id>:<0|1>|reorder:<id>:<order>".to_string()),
            };
            match result {
                Ok(line) => line,
                Err(error) => format!("LibraryOp unavailable: {error}"),
            }
        }
        _ => "LibraryOp: not requested".to_string(),
    };
    let xmp_op_line = if let Some(spec) = &cli.xmp_op {
        match spec.splitn(3, ':').collect::<Vec<_>>().as_slice() {
            ["fields", id, image] => id
                .parse::<i64>()
                .map_err(|_| "bad file id".to_string())
                .and_then(|file_id| {
                    let fields = lap_core::XmpSidecar::read_fields(Path::new(image))?
                        .ok_or_else(|| "no sidecar fields".to_string())?;
                    let changed = lap_core::import_xmp_fields(&cli.db_path, file_id, &fields)?;
                    Ok(format!(
                        "XmpOp: fields file={file_id} favorite={:?} rating={:?} culling={:?} tags={:?} desc={:?} updated={changed}",
                        fields.favorite, fields.rating, fields.culling_flag, fields.tags, fields.description
                    ))
                })
                .unwrap_or_else(|error| format!("XmpOp unavailable: {error}")),
            ["write", id, image] => id
                .parse::<i64>()
                .map_err(|_| "bad file id".to_string())
                .and_then(|file_id| {
                    let expected = lap_core::XmpFields {
                        favorite: Some(true),
                        rating: Some(4),
                        culling_flag: Some(1),
                        tags: vec!["Family".into(), "Trip & Fun".into()],
                        description: Some("Caption <roundtrip>".into()),
                        ..Default::default()
                    };
                    let path = lap_core::XmpSidecar::write_fields(Path::new(image), &expected)?;
                    let reread = lap_core::XmpSidecar::read_fields(Path::new(image))?
                        .ok_or_else(|| "roundtrip read missing".to_string())?;
                    Ok(format!(
                        "XmpOp: write file={file_id} path={path} roundtrip_equal={} bytes={}",
                        reread == expected,
                        std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0)
                    ))
                })
                .unwrap_or_else(|error| format!("XmpOp unavailable: {error}")),
            ["import", id, image] => id
                .parse::<i64>()
                .map_err(|_| "bad file id".to_string())
                .and_then(|file_id| {
                    lap_core::import_xmp_rating(&cli.db_path, file_id, Path::new(image)).map(|rating| {
                        format!("XmpOp: import file={file_id} rating={rating:?} image={image}")
                    })
                })
                .unwrap_or_else(|error| format!("XmpOp unavailable: {error}")),
            ["settings", auto_import, auto_write] => {
                let path = cli
                    .xmp_settings_file
                    .clone()
                    .or_else(|| std::env::var_os("LAP_RUNE_XMP_SETTINGS_FILE").map(PathBuf::from));
                match path {
                    Some(path) => match lap_core::save_xmp_settings(
                        &path,
                        *auto_import == "1" || *auto_import == "on",
                        *auto_write == "1" || *auto_write == "on",
                    ) {
                        Ok(()) => {
                            let (import, write) = lap_core::xmp_settings(&path);
                            format!(
                                "XmpOp: settings auto_import={import} auto_write={write} path={}",
                                path.display()
                            )
                        }
                        Err(error) => format!("XmpOp unavailable: {error}"),
                    },
                    None => "XmpOp unavailable: missing --xmp-settings-file".to_string(),
                }
            }
            ["show"] => {
                let path = cli
                    .xmp_settings_file
                    .clone()
                    .or_else(|| std::env::var_os("LAP_RUNE_XMP_SETTINGS_FILE").map(PathBuf::from));
                match path {
                    Some(path) => {
                        let (import, write) = lap_core::xmp_settings(&path);
                        format!(
                            "XmpOp: settings auto_import={import} auto_write={write} path={}",
                            path.display()
                        )
                    }
                    None => "XmpOp unavailable: missing --xmp-settings-file".to_string(),
                }
            }
            _ => "XmpOp unavailable: expected import:<id>:<image>|settings:<0|1>:<0|1>|show".to_string(),
        }
    } else {
        "XmpOp: not requested".to_string()
    };
    let person_op_line = if let Some(spec) = &cli.person_op {
        let parts = spec.splitn(3, ':').collect::<Vec<_>>();
        let result: Result<String, String> = match parts.as_slice() {
            ["list"] => lap_core::PersonStore::list(&cli.db_path).map(|rows| {
                format!(
                    "PersonOp: list=[{}]",
                    rows.iter()
                        .map(|p| format!("{}:{}:faces={}:files={}", p.id, p.name, p.face_count, p.file_count))
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }),
            ["stats"] => lap_core::PersonStore::stats(&cli.db_path)
                .map(|(p, f, a)| format!("PersonOp: stats persons={p} faces={f} assigned={a}")),
            ["rename", id, name] => id
                .parse::<i64>()
                .map_err(|_| "bad person id".to_string())
                .and_then(|id| {
                    lap_core::PersonStore::rename(&cli.db_path, id, name)
                        .map(|changed| format!("PersonOp: rename id={id} name={name} changed={changed}"))
                }),
            ["delete", id] => id
                .parse::<i64>()
                .map_err(|_| "bad person id".to_string())
                .and_then(|id| {
                    lap_core::PersonStore::delete(&cli.db_path, id)
                        .map(|changed| format!("PersonOp: delete id={id} changed={changed}"))
                }),
            ["merge", source, target] => source
                .parse::<i64>()
                .map_err(|_| "bad source id".to_string())
                .and_then(|source| {
                    target
                        .parse::<i64>()
                        .map_err(|_| "bad target id".to_string())
                        .and_then(|target| {
                            lap_core::PersonStore::merge(&cli.db_path, source, target)
                                .map(|moved| format!("PersonOp: merge {source}->{target} moved={moved}"))
                        })
                }),
            ["faces", id] => id
                .parse::<i64>()
                .map_err(|_| "bad person id".to_string())
                .and_then(|id| {
                    lap_core::PersonStore::faces_for_person(&cli.db_path, id).map(|rows| {
                        format!(
                            "PersonOp: faces person={id} count={} files=[{}]",
                            rows.len(),
                            rows.iter()
                                .map(|f| f.file_id.to_string())
                                .collect::<Vec<_>>()
                                .join(",")
                        )
                    })
                }),
            ["file-faces", id] => id
                .parse::<i64>()
                .map_err(|_| "bad file id".to_string())
                .and_then(|id| {
                    lap_core::PersonStore::faces_for_file(&cli.db_path, id).map(|rows| {
                        format!("PersonOp: file_faces file={id} count={}", rows.len())
                    })
                }),
            _ => Err("expected list|stats|rename:<id>:<name>|delete:<id>|merge:<src>:<dst>|faces:<person_id>|file-faces:<file_id>".to_string()),
        };
        result.unwrap_or_else(|error| format!("PersonOp unavailable: {error}"))
    } else {
        "PersonOp: not requested".to_string()
    };
    let ai_status_line = if cli.ai_status || cli.ai_install.is_some() {
        let dir = cli
            .model_dir
            .clone()
            .unwrap_or_else(resource_models_dir);
        let install = if let Some(spec) = &cli.ai_install {
            match spec.split_once(':') {
                Some((name, source)) => match lap_core::ai_install_model(
                    Path::new(source),
                    &dir,
                    name,
                ) {
                    Ok(bytes) => format!(" install={name}:{bytes}"),
                    Err(error) => format!(" install_error={error:?}"),
                },
                None => " install_error=expected <name:source>".to_string(),
            }
        } else {
            String::new()
        };
        let status = lap_core::ai_model_status(&dir)
            .iter()
            .map(|(name, size)| {
                format!(
                    "{name}={}",
                    size.map(|s| s.to_string()).unwrap_or_else(|| "missing".to_string())
                )
            })
            .collect::<Vec<_>>()
            .join(",");
        format!("AiStatus: dir={} [{status}]{install}", dir.display())
    } else {
        "AiStatus: not requested".to_string()
    };
    let video_prepare_line = if let Some(input) = &cli.video_prepare {
        let ffmpeg = resource_ffmpeg(false).to_string_lossy().into_owned();
        let ffprobe = resource_ffmpeg(true).to_string_lossy().into_owned();
        let cache_dir = cli.video_cache_dir.clone().or_else(|| cli.cache_root.as_ref().map(|r| r.join("video_cache"))).unwrap_or_else(|| PathBuf::from("video_cache"));
        match lap_core::prepare_video_cache(Path::new(&ffmpeg), Path::new(&ffprobe), input, &cache_dir, || false) {
            Ok(o) => format!(
                "VideoPrepare: cache={} bytes={} valid={} reused={} width={} height={} duration_ms={} codec={} poster_layout=thumb_cache_path",
                o.cache_path.display(), o.bytes, o.valid, o.reused, o.probe.width, o.probe.height, o.probe.duration_ms, o.probe.codec
            ),
            Err(error) => format!("VideoPrepare unavailable: {error}"),
        }
    } else { "VideoPrepare: not requested".to_string() };
    let video_extra_line = if let Some(dir) = &cli.clear_video_cache {
        let (files, bytes) = lap_core::clear_video_cache(dir);
        format!("ClearVideoCache: dir={} removed_files={files} removed_bytes={bytes}", dir.display())
    } else if let Some(spec) = &cli.dir_thumbs {
        let parts: Vec<&str> = spec.splitn(3, ':').collect();
        if parts.len() >= 2 {
            let size = parts.get(2).and_then(|v| v.parse::<u32>().ok()).unwrap_or(256);
            let mut dir_fallback = |src: &Path, out: &Path, ext: &str| -> Result<u64, String> {
                let bytes = if matches!(ext, "heic" | "heif") {
                    lap_native::heif::get_heif_thumbnail(&src.to_string_lossy(), 1, size)?
                        .ok_or_else(|| format!("heif thumbnail unavailable: {}", src.display()))?
                } else if matches!(ext, "cr2" | "cr3" | "nef" | "arw" | "dng" | "raf" | "orf" | "rw2" | "pef" | "srw") {
                    lap_native::libraw::get_raw_thumbnail(
                        &src.to_string_lossy(), size,
                        lap_native::raw_display::RawDisplayOptions::rendered_bright(),
                    )?.ok_or_else(|| format!("raw thumbnail unavailable: {}", src.display()))?
                } else {
                    return Err(format!("no directory thumbnail fallback for {ext}"));
                };
                if let Some(parent) = out.parent() { std::fs::create_dir_all(parent).map_err(|e| format!("thumb dir: {e}"))?; }
                let tmp = out.with_extension(format!("jpg.tmp-{}", std::process::id()));
                std::fs::write(&tmp, &bytes).map_err(|e| format!("write dir thumb: {e}"))?;
                std::fs::rename(&tmp, out).map_err(|e| format!("install dir thumb: {e}"))?;
                Ok(bytes.len() as u64)
            };
            match lap_core::generate_directory_thumbnails(Path::new(parts[0]), Path::new(parts[1]), size, Some(&mut dir_fallback)) {
                Ok(s) => format!("DirThumbs: src={} out={} size={size} visited={} written={} skipped={}", parts[0], parts[1], s.visited, s.written, s.skipped),
                Err(error) => format!("DirThumbs unavailable: {error}"),
            }
        } else { "DirThumbs unavailable: expected <src>:<out>[:size]".to_string() }
    } else if let Some(spec) = &cli.cache_migration {
        if let Some((src, dst)) = spec.split_once(':') {
            let cancel_after = cli.cache_migration_cancel_after;
            let seen = std::cell::Cell::new(0u64);
            match lap_core::migrate_cache_dir(Path::new(src), Path::new(dst), cli.cache_migration_allow_missing, || {
                seen.set(seen.get() + 1);
                cancel_after.is_some_and(|limit| seen.get() > limit)
            }) {
                Ok(o) => format!("CacheMigration: files={} bytes={} copied={} cancelled={} allow_missing={}", o.files, o.bytes, o.copied, o.cancelled, o.source_missing_allowed),
                Err(error) => format!("CacheMigration unavailable: {error}"),
            }
        } else {
            "CacheMigration unavailable: expected <src>:<dst>".to_string()
        }
    } else if let Some(dir) = &cli.cache_migration_count {
        let (files, bytes) = lap_core::cache_migration_count(dir);
        format!("CacheMigrationCount: dir={} files={files} bytes={bytes}", dir.display())
    } else {
        "CacheMigration: not requested".to_string()
    };
    let diagnostics_line = if cli.diagnostics {
        match lap_core::database_health(&cli.db_path) {
            Ok(h) => format!(
                "Diagnostics: db_quick_check={} corrupted={} user_version={} files={} bytes={} package={} target={} profile={}",
                h.quick_check, h.corrupted, h.user_version, h.files, h.bytes,
                env!("CARGO_PKG_VERSION"), std::env::consts::ARCH, if cfg!(debug_assertions) { "debug" } else { "release" }
            ),
            Err(error) => format!("Diagnostics unavailable: {error}"),
        }
    } else { "Diagnostics: not requested".to_string() };
    let access_line = if let Some(path) = &cli.check_access {
        match lap_core::path_accessibility(path) {
            Ok((exists, is_dir, readable, writable)) => format!(
                "AccessCheck: path={} exists={exists} dir={is_dir} readable={readable} writable={writable}",
                path.display()
            ),
            Err(error) => format!("AccessCheck: path={} exists=false error={error}", path.display()),
        }
    } else { "AccessCheck: not requested".to_string() };
    let native_line = if let Some(paths) = &cli.drop_paths {
        let list: Vec<PathBuf> = paths.split(';').filter(|p| !p.trim().is_empty()).map(PathBuf::from).collect();
        match &cli.drop_dest {
            Some(dest) => {
                let rejected = list.iter().filter(|p| !p.is_file()).count();
                let valid: Vec<PathBuf> = list.iter().filter(|p| p.is_file()).cloned().collect();
                match lap_core::import_and_organize(&valid, dest, lap_core::ImportMode::Copy) {
                    Ok(out) => format!(
                        "DropImport: dropped={} accepted={} rejected={} imported={} skipped={} dest={}",
                        list.len(), valid.len(), rejected,
                        out.iter().filter(|o| !o.skipped_duplicate).count(),
                        out.iter().filter(|o| o.skipped_duplicate).count(), dest.display()
                    ),
                    Err(error) => format!("DropImport unavailable: {error}"),
                }
            }
            None => "DropImport unavailable: missing --drop-dest".to_string(),
        }
    } else if let Some(arg) = &cli.handle_arg {
        let path = Path::new(arg);
        if path.is_file() {
            format!("HandleArg: kind=file accepted=true value={arg}")
        } else if path.is_dir() {
            format!("HandleArg: kind=directory accepted=true value={arg}")
        } else if arg.starts_with("http://") || arg.starts_with("https://") {
            let rest = arg.split_once("://").map(|(_, r)| r).unwrap_or(arg);
            let host = rest.split('/').next().unwrap_or("");
            format!("HandleArg: kind=url host={host} accepted=true value={arg}")
        } else {
            format!("HandleArg: kind=invalid accepted=false value={arg}")
        }
    } else if let Some(text) = &cli.paste_text {
        let mut accepted = Vec::new();
        let mut rejected = Vec::new();
        for raw in text.split(['\n', ';']) {
            let p = raw.trim().trim_matches('"').trim_matches('\'');
            if p.is_empty() { continue; }
            if Path::new(p).exists() { accepted.push(p.to_string()); } else { rejected.push(p.to_string()); }
        }
        format!(
            "PastePath: accepted={} rejected={} paths=[{}] rejected_paths=[{}]",
            accepted.len(), rejected.len(), accepted.join(","), rejected.join(",")
        )
    } else if let Some(url) = &cli.open_url {
        if let Some(rest) = url.strip_prefix("http://").or_else(|| url.strip_prefix("https://")) {
            let scheme = if url.starts_with("https://") { "https" } else { "http" };
            let host = rest.split('/').next().unwrap_or("");
            format!("OpenUrl: accepted=true scheme={scheme} host={host} value={url}")
        } else {
            format!("OpenUrl: accepted=false reason=unsupported-scheme value={url}")
        }
    } else {
        "NativeSeam: not requested".to_string()
    };
    let ai_download_line = if let Some(spec) = &cli.ai_download {
        let manifest_expected = cli.ai_manifest.as_ref().and_then(|path| {
            std::fs::read_to_string(path).ok()
                .and_then(|text| lap_core::manifest_checksum_for_name(&text, spec.split_once(':').map(|(n, _)| n).unwrap_or(spec.as_str())))
        });
        let (name, url_spec) = match spec.split_once(':') {
            Some((name, rest)) => (name, rest.strip_prefix("//").map(|r| format!("http://{r}")).unwrap_or_else(|| rest.to_string())),
            None => (spec.as_str(), cli.ai_base_url.clone().unwrap_or_default()),
        };
        let model_dir = cli.model_dir.clone().unwrap_or_else(resource_models_dir);
        let cancel_after = cli.ai_cancel_after;
        let expected = manifest_expected.as_deref();
        match lap_core::ai_download_model_url(&url_spec, &model_dir, name, expected, |written| {
            cancel_after.is_some_and(|limit| written >= limit)
        }) {
            Ok(bytes) => format!("AiDownload: name={name} bytes={bytes} dir={}", model_dir.display()),
            Err(error) => format!("AiDownload unavailable: {error}"),
        }
    } else {
        "AiDownload: not requested".to_string()
    };
    let thumb_maint_line = if let Some(spec) = &cli.thumb_maint {
        match spec.as_str() {
            "size" => match &cli.cache_root {
                Some(root) => {
                    let stats = lap_core::thumbnail_cache_stats(root, &cli.library_id);
                    format!("ThumbMaint: size files={} bytes={}", stats.files, stats.bytes)
                }
                None => "ThumbMaint unavailable: missing --cache-root".to_string(),
            },
            "clean" => match &cli.cache_root {
                Some(root) => match lap_core::clean_unused_thumbnail_cache(
                    &cli.db_path, root, &cli.library_id,
                ) {
                    Ok(o) => format!(
                        "ThumbMaint: clean removed_files={} removed_bytes={} removed_orphan_rows={} kept_files={}",
                        o.removed_cache_files, o.removed_cache_bytes, o.removed_orphan_rows, o.kept_files
                    ),
                    Err(error) => format!("ThumbMaint unavailable: {error}"),
                },
                None => "ThumbMaint unavailable: missing --cache-root".to_string(),
            },
            spec if spec == "regen" || spec.starts_with("regen:") => match &cli.cache_root {
                Some(root) => {
                    let album = spec.strip_prefix("regen:").and_then(|v| v.parse::<i64>().ok());
                    match lap_core::regenerate_missing_thumbnails(
                        &cli.db_path, root, &cli.library_id, album,
                    ) {
                        Ok(o) => format!(
                            "ThumbMaint: regen album={album:?} regenerated={} failed={}",
                            o.regenerated, o.failed
                        ),
                        Err(error) => format!("ThumbMaint unavailable: {error}"),
                    }
                }
                None => "ThumbMaint unavailable: missing --cache-root".to_string(),
            },
            "clear" => match &cli.cache_root {
                Some(root) => {
                    let o = lap_core::clear_thumbnail_cache(root, &cli.library_id);
                    format!("ThumbMaint: clear removed_files={} removed_bytes={}", o.files, o.bytes)
                }
                None => "ThumbMaint unavailable: missing --cache-root".to_string(),
            },
            other if other.starts_with("folder-count:") => {
                let id = other.trim_start_matches("folder-count:").parse::<i64>();
                match id {
                    Ok(folder_id) => match lap_core::folder_thumb_count(&cli.db_path, folder_id) {
                        Ok(count) => format!("ThumbMaint: folder={folder_id} thumb_rows={count}"),
                        Err(error) => format!("ThumbMaint unavailable: {error}"),
                    },
                    Err(_) => "ThumbMaint unavailable: bad folder id".to_string(),
                }
            }
            other if other.starts_with("cloud:") => {
                let id = other.trim_start_matches("cloud:").parse::<i64>();
                match id {
                    Ok(file_id) => match lap_core::is_cloud_only_file(&cli.db_path, file_id) {
                        Ok(value) => format!("ThumbMaint: cloud file={file_id} cloud_only={value:?}"),
                        Err(error) => format!("ThumbMaint unavailable: {error}"),
                    },
                    Err(_) => "ThumbMaint unavailable: bad file id".to_string(),
                }
            }
            _ => "ThumbMaint unavailable: expected size|clean|regen|clear|folder-count:<id>|cloud:<id>".to_string(),
        }
    } else {
        "ThumbMaint: not requested".to_string()
    };
    let db_helper_line = if let Some(spec) = &cli.db_helper {
        let parts: Vec<&str> = spec.split(':').collect();
        let parse_ids = |s: &str| s.split(',').filter_map(|v| v.trim().parse::<i64>().ok()).collect::<Vec<i64>>();
        match parts.as_slice() {
            ["taken-dates"] => match lap_core::taken_dates(&cli.db_path) {
                Ok(rows) => format!("DbHelper: taken-dates distinct={} first={:?}", rows.len(), rows.iter().take(5).collect::<Vec<_>>()),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["camera"] => match lap_core::camera_info(&cli.db_path) {
                Ok(rows) => format!("DbHelper: camera distinct={} top={:?}", rows.len(), rows.iter().take(3).collect::<Vec<_>>()),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["lens"] => match lap_core::lens_info(&cli.db_path) {
                Ok(rows) => format!("DbHelper: lens distinct={} top={:?}", rows.len(), rows.iter().take(3).collect::<Vec<_>>()),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["location"] => match lap_core::location_info(&cli.db_path) {
                Ok(rows) => format!("DbHelper: location distinct={} top={:?}", rows.len(), rows.iter().take(3).collect::<Vec<_>>()),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["album-cover", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::album_cover(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |v| format!("DbHelper: album-cover id={id} file={v:?}")),
            ["set-album-cover", id, file] => match (id.parse::<i64>(), file.parse::<i64>()) {
                (Ok(aid), Ok(fid)) => lap_core::album_set_cover(&cli.db_path, aid, fid).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-album-cover id={aid} file={fid} changed={c}")),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            ["storage-info"] => match lap_core::storage_file_info(&cli.db_path) {
                Ok((bytes, quick, ver)) => format!("DbHelper: storage bytes={bytes} quick_check={quick} user_version={ver}"),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["favorite-folders"] => match lap_core::favorite_folders(&cli.db_path) {
                Ok(rows) => format!("DbHelper: favorite-folders count={} rows={:?}", rows.len(), rows.iter().take(3).collect::<Vec<_>>()),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["collection-counts"] => match lap_core::collection_counts(&cli.db_path) {
                Ok(rows) => format!("DbHelper: collection-counts rows={rows:?}"),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["collection-selection-counts", ids] => match lap_core::collection_selection_counts(&cli.db_path, &parse_ids(ids)) {
                Ok(rows) => format!("DbHelper: collection-selection-counts rows={rows:?}"),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["tag-selection-counts", ids] => match lap_core::tag_selection_counts(&cli.db_path, &parse_ids(ids)) {
                Ok(rows) => format!("DbHelper: tag-selection-counts rows={rows:?}"),
                Err(e) => format!("DbHelper unavailable: {e}"),
            },
            ["file-collections", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::file_collections(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |rows| format!("DbHelper: file-collections file={id} rows={rows:?}")),
            ["collection-sum", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::collection_stats(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |(n, bytes)| format!("DbHelper: collection-sum id={id} files={n} bytes={bytes}")),
            ["file-has-tags", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::file_has_tags(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |n| format!("DbHelper: file-has-tags file={id} count={n}")),
            ["folder-favorite", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::fold_favorite(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |v| format!("DbHelper: folder-favorite id={id} value={v}")),
            ["set-folder-favorite", id, val] => match (id.parse::<i64>(), val.parse::<i64>()) {
                (Ok(fid), Ok(v)) => lap_core::set_fold_favorite(&cli.db_path, fid, v != 0).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-folder-favorite id={fid} value={} changed={c}", v != 0)),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            ["folder-excluded", id] => id.parse::<i64>().map_err(|_| "bad id".to_string()).and_then(|v| lap_core::fold_search_excluded(&cli.db_path, v))
                .map_or_else(|e| format!("DbHelper unavailable: {e}"), |v| format!("DbHelper: folder-excluded id={id} value={v}")),
            ["set-folder-excluded", id, val] => match (id.parse::<i64>(), val.parse::<i64>()) {
                (Ok(fid), Ok(v)) => lap_core::set_fold_search_excluded(&cli.db_path, fid, v != 0).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-folder-excluded id={fid} value={} changed={c}", v != 0)),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            ["set-file-favorite", id, val] => match (id.parse::<i64>(), val.parse::<i64>()) {
                (Ok(fid), Ok(v)) => lap_core::set_file_favorite(&cli.db_path, fid, v != 0).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-file-favorite id={fid} value={} changed={c}", v != 0)),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            ["set-file-culling", id, val] => match (id.parse::<i64>(), if *val == "none" { Ok(None) } else { val.parse::<i64>().map(Some) }) {
                (Ok(fid), Ok(v)) => lap_core::set_file_culling_flag(&cli.db_path, fid, v).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-file-culling id={fid} value={v:?} changed={c}")),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            ["set-file-rotate", id, val] => match (id.parse::<i64>(), val.parse::<i64>()) {
                (Ok(fid), Ok(v)) => lap_core::set_file_rotate(&cli.db_path, fid, v).map_or_else(|e| format!("DbHelper unavailable: {e}"), |c| format!("DbHelper: set-file-rotate id={fid} rotate={v} changed={c}")),
                _ => "DbHelper unavailable: bad args".to_string(),
            },
            _ => "DbHelper unavailable: expected taken-dates|camera|lens|location|storage-info|favorite-folders|collection-counts|file-collections:<id>|collection-sum:<id>|collection-selection-counts:<ids>|tag-selection-counts:<ids>|file-has-tags:<id>|folder-favorite:<id>|set-folder-favorite:<id>:<val>|folder-excluded:<id>|set-folder-excluded:<id>:<val>|set-file-favorite:<id>:<val>|set-file-culling:<id>:<val|none>|set-file-rotate:<id>:<deg>".to_string(),
        }
    } else {
        "DbHelper: not requested".to_string()
    };
    let smart_helper_line = if let Some(spec) = &cli.smart_helper {
        let mut op = "";
        let mut filter = lap_core::FileFilter::default();
        let mut group_by = "rating";
        let mut prefix = "";
        let mut sort: Option<&str> = None;
        let mut file_id: Option<i64> = None;
        let mut limit: usize = 5;
        let mut name_contains: Option<String> = None;
        for (idx, token) in spec.split(',').enumerate() {
            let (key, val) = token.split_once('=').unwrap_or(("op", token));
            if idx == 0 && !token.contains('=') { op = token; continue; }
            match key {
                "op" => op = val,
                "rating" => filter.min_rating = val.parse().ok(),
                "favorite" => filter.favorites_only = val == "1" || val == "true",
                "flag" => filter.culling_flag = val.parse().ok(),
                "tag" => filter.tag = Some(val.to_string()),
                "collection" => filter.collection_id = val.parse().ok(),
                "album" => filter.album_id = val.parse().ok(),
                "sort" => sort = Some(if val == "date" { "date" } else if val == "rating" { "rating" } else if val == "id" { "id" } else { "name" }),
                "group" => group_by = val,
                "prefix" => prefix = val,
                "file" => file_id = val.parse().ok(),
                "limit" => limit = val.parse().unwrap_or(5),
                "name" => name_contains = Some(val.to_string()),
                _ => {}
            }
        }
        let mut q_filter = filter.clone();
        q_filter.file_ids = q_filter.file_ids.take();
        let selected = name_contains.as_ref().and_then(|name| {
            if op == "grouped-position" { return None; }
            lap_core::query_file_ids(&cli.db_path, Some(name.as_str()), 0, 50).ok().map(|ids| ids.into_iter().collect::<Vec<i64>>())
        });
        if let Some(ids) = selected {
            q_filter.file_ids = Some(ids);
        }
        if name_contains.is_some() && q_filter.file_ids.is_none() {
            format!("SmartHelper: op={op} count=0")
        } else if op.is_empty() {
            "SmartHelper unavailable: require op".to_string()
        } else {
            match op {
                "count-sum" => match lap_core::smart_query_count_and_sum(&cli.db_path, &q_filter) {
                    Ok((count, bytes)) => format!("SmartHelper: op=count-sum count={count} bytes={bytes}"),
                    Err(e) => format!("SmartHelper unavailable: {e}"),
                },
                "files" => match lap_core::smart_query_records(&cli.db_path, &q_filter, sort.or(Some("name"))) {
                    Ok(rows) => format!("SmartHelper: op=files count={} first_ids={:?}", rows.len(), rows.iter().take(limit).map(|r| r.id).collect::<Vec<_>>()),
                    Err(e) => format!("SmartHelper unavailable: {e}"),
                },
                "ids" => match lap_core::smart_query_records(&cli.db_path, &q_filter, sort.or(Some("id"))) {
                    Ok(rows) => format!("SmartHelper: op=ids count={} ids={:?}", rows.len(), rows.iter().take(limit).map(|r| r.id).collect::<Vec<_>>()),
                    Err(e) => format!("SmartHelper unavailable: {e}"),
                },
                "position" => {
                    let target = file_id.unwrap_or(0);
                    match lap_core::smart_query_file_position(&cli.db_path, &q_filter, sort.or(Some("name")), target) {
                        Ok(p) => format!("SmartHelper: op=position file={target} position={p:?}"),
                        Err(e) => format!("SmartHelper unavailable: {e}"),
                    }
                }
                "grouped" | "timeline" | "collection-grouped" => {
                    let gb = if op == "timeline" { "date" } else { group_by };
                    match lap_core::smart_grouped_query_rows(&cli.db_path, &q_filter, gb, prefix) {
                        Ok(groups) => {
                            let brief: Vec<String> = groups.iter().take(limit).map(|g| format!("{}:{}:{}", g.group, g.count, g.size)).collect();
                            format!("SmartHelper: op={op} group_by={gb} groups={} first={brief:?}", groups.len())
                        }
                        Err(e) => format!("SmartHelper unavailable: {e}"),
                    }
                }
                "group-ids" | "collection-group-ids" => {
                    match lap_core::smart_grouped_query_rows(&cli.db_path, &q_filter, group_by, prefix) {
                        Ok(groups) => {
                            let brief: Vec<String> = groups.iter().take(limit).map(|g| format!("{}:{:?}", g.group, g.ids)).collect();
                            format!("SmartHelper: op={op} group_by={group_by} groups={} first={brief:?}", groups.len())
                        }
                        Err(e) => format!("SmartHelper unavailable: {e}"),
                    }
                }
                "grouped-position" => {
                    let target = file_id.unwrap_or(0);
                    match lap_core::smart_grouped_file_position(&cli.db_path, &q_filter, group_by, prefix, target) {
                        Ok(p) => format!("SmartHelper: op=grouped-position file={target} group_by={group_by} position={p:?}"),
                        Err(e) => format!("SmartHelper unavailable: {e}"),
                    }
                }
                other => format!("SmartHelper unavailable: unknown op {other}"),
            }
        }
    } else {
        "SmartHelper: not requested".to_string()
    };
    let collection_admin_line = if let Some(spec) = &cli.collection_admin {
        let parts: Vec<&str> = spec.splitn(3, ':').collect();
        match parts.as_slice() {
            ["create", name] | ["create", name, ""] => match lap_core::collection_create(&cli.db_path, name) {
                Ok(id) => format!("CollectionAdmin: create id={id} name={name}"),
                Err(e) => format!("CollectionAdmin unavailable: {e}"),
            },
            ["rename", id, name] => match id.parse::<i64>() {
                Ok(cid) => match lap_core::collection_rename(&cli.db_path, cid, name) {
                    Ok(changed) => format!("CollectionAdmin: rename id={cid} name={name} changed={changed}"),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                },
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            ["delete", id] | ["delete", id, ""] => match id.parse::<i64>() {
                Ok(cid) => match lap_core::collection_delete(&cli.db_path, cid) {
                    Ok(changed) => format!("CollectionAdmin: delete id={cid} changed={changed}"),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                },
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            ["reorder", list] | ["reorder", list, ""] => {
                let ids: Vec<i64> = list.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                match lap_core::collection_reorder(&cli.db_path, &ids) {
                    Ok(changed) => format!("CollectionAdmin: reorder ids={ids:?} changed={changed}"),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                }
            }
            ["add", id, list] | ["remove", id, list] => match id.parse::<i64>() {
                Ok(cid) => {
                    let ids: Vec<i64> = list.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                    let result = if parts[0] == "add" { lap_core::collection_add_files(&cli.db_path, cid, &ids) } else { lap_core::collection_remove_files(&cli.db_path, cid, &ids) };
                    match result {
                        Ok(n) => format!("CollectionAdmin: {} id={cid} files={ids:?} changed={n}", parts[0]),
                        Err(e) => format!("CollectionAdmin unavailable: {e}"),
                    }
                }
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            ["count", id] | ["count", id, ""] => match id.parse::<i64>() {
                Ok(cid) => match lap_core::collection_stats(&cli.db_path, cid) {
                    Ok((files, bytes)) => format!("CollectionAdmin: count id={cid} files={files} bytes={bytes}"),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                },
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            ["files", id] | ["files", id, ""] => match id.parse::<i64>() {
                Ok(cid) => match lap_core::collection_file_ids(&cli.db_path, cid) {
                    Ok(ids) => format!("CollectionAdmin: files id={cid} count={} ids={ids:?}", ids.len()),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                },
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            ["clear", id] | ["clear", id, ""] => match id.parse::<i64>() {
                Ok(cid) => match lap_core::collection_clear(&cli.db_path, cid) {
                    Ok(changed) => format!("CollectionAdmin: clear id={cid} changed={changed}"),
                    Err(e) => format!("CollectionAdmin unavailable: {e}"),
                },
                Err(_) => "CollectionAdmin unavailable: bad id".to_string(),
            },
            _ => "CollectionAdmin unavailable: expected create:<name>|rename:<id>:<name>|delete:<id>|reorder:<ids>|add:<id>:<ids>|remove:<id>:<ids>|count:<id>|files:<id>|clear:<id>".to_string(),
        }
    } else {
        "CollectionAdmin: not requested".to_string()
    };
    let query_ext_line = if let Some(search) = &cli.query_file_ids {
        match lap_core::query_file_ids(&cli.db_path, Some(search.as_str()), 100, 0) {
            Ok(ids) => format!("QueryFileIds: count={} ids=[{}]", ids.len(), ids.iter().take(20).map(|i| i.to_string()).collect::<Vec<_>>().join(",")),
            Err(e) => format!("QueryFileIds unavailable: {e}"),
        }
    } else if let Some(file_id) = cli.query_position {
        match lap_core::query_file_position(&cli.db_path, file_id, cli.search.as_deref()) {
            Ok(Some((pos, total))) => format!("QueryPosition: file={file_id} pos={pos} total={total} search={:?}", cli.search),
            Ok(None) => format!("QueryPosition: file={file_id} missing"),
            Err(e) => format!("QueryPosition unavailable: {e}"),
        }
    } else if let Some(spec) = &cli.query_group_ids {
        match spec.split_once(':') {
            Some((column, value)) => match lap_core::query_group_file_ids(&cli.db_path, column, value) {
                Ok(ids) => format!("QueryGroupIds: {column}={value} count={} ids=[{}]", ids.len(), ids.iter().take(30).map(|i| i.to_string()).collect::<Vec<_>>().join(",")),
                Err(e) => format!("QueryGroupIds unavailable: {e}"),
            },
            None => "QueryGroupIds unavailable: expected <column>:<value>".to_string(),
        }
    } else if let Some(spec) = &cli.album_admin {
        match spec.splitn(3, ':').collect::<Vec<_>>().as_slice() {
            ["add", name, path] => match lap_core::album_create(&cli.db_path, name, path) {
                Ok(id) => format!("AlbumAdmin: add id={id} name={name} path={path}"),
                Err(e) => format!("AlbumAdmin unavailable: {e}"),
            },
            ["rename", id, name] => match id.parse::<i64>() {
                Ok(album_id) => match lap_core::album_rename(&cli.db_path, album_id, name) {
                    Ok(changed) => format!("AlbumAdmin: rename id={album_id} name={name} changed={changed}"),
                    Err(e) => format!("AlbumAdmin unavailable: {e}"),
                },
                Err(_) => "AlbumAdmin unavailable: bad id".to_string(),
            },
            ["delete", id] => match id.parse::<i64>() {
                Ok(album_id) => match lap_core::album_delete(&cli.db_path, album_id) {
                    Ok(changed) => {
                        let cache = match &cli.cache_root {
                            Some(root) => match lap_core::remove_album_cache(root, &cli.library_id, album_id) {
                                Ok((files, bytes)) => format!(" cache_removed_files={files} cache_removed_bytes={bytes}"),
                                Err(e) => format!(" cache_error={e}"),
                            },
                            None => " cache_skipped=no-cache-root".to_string(),
                        };
                        format!("AlbumAdmin: delete id={album_id} changed={changed}{cache}")
                    }
                    Err(e) => format!("AlbumAdmin unavailable: {e}"),
                },
                Err(_) => "AlbumAdmin unavailable: bad id".to_string(),
            },
            ["reorder", list] => {
                let ids: Vec<i64> = list.split(',').filter_map(|v| v.trim().parse().ok()).collect();
                match lap_core::album_reorder(&cli.db_path, &ids) {
                    Ok(changed) => format!("AlbumAdmin: reorder ids={ids:?} changed={changed}"),
                    Err(e) => format!("AlbumAdmin unavailable: {e}"),
                }
            }
            _ => "AlbumAdmin unavailable: expected add:<name>:<path>|rename:<id>:<name>|delete:<id>|reorder:<id,id>".to_string(),
        }
    } else {
        "QueryExt: not requested".to_string()
    };
    let query_stats_line = if cli.query_stats {
        match lap_core::query_count_and_sum(&cli.db_path, cli.search.as_deref()) {
            Ok(stats) => format!(
                "QueryStats: count={} size_bytes={} search={:?}",
                stats.count, stats.size_bytes, cli.search
            ),
            Err(error) => format!("QueryStats unavailable: {error}"),
        }
    } else if let Some(column) = &cli.query_group {
        match lap_core::query_group_counts(&cli.db_path, column) {
            Ok(groups) => format!(
                "QueryGroup: column={column} buckets=[{}]",
                groups
                    .iter()
                    .map(|(value, count)| format!("{value}:{count}"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Err(error) => format!("QueryGroup unavailable: {error}"),
        }
    } else if cli.query_ids {
        match SqliteFileQuery::new(&cli.db_path).query_files(&FilesQuery {
            offset: 0,
            limit: 100_000,
            name_contains: cli.search.clone(),
            ..Default::default()
        }) {
            Ok(rows) => format!(
                "QueryIds: count={} first=[{}]",
                rows.len(),
                rows.iter()
                    .take(20)
                    .map(|r| r.id.to_string())
                    .collect::<Vec<_>>()
                    .join(",")
            ),
            Err(error) => format!("QueryIds unavailable: {error}"),
        }
    } else {
        "QueryStats: not requested".to_string()
    };
    let tag_admin_line = if cli.tag_list {
        match lap_core::TagStore::list(&cli.db_path, true) {
            Ok(tags) => format!(
                "TagAdmin: list=[{}]",
                tags.iter()
                    .map(|(id, path, count)| format!("{id}:{path}({count})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(file_id) = cli.tag_for_file {
        match lap_core::TagStore::for_file(&cli.db_path, file_id) {
            Ok(tags) => format!("TagAdmin: file={file_id} tags=[{}]", tags.join(", ")),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(tag) = &cli.tag_create {
        match lap_core::TagStore::create(&cli.db_path, tag) {
            Ok(id) => format!("TagAdmin: create id={id} tag={tag}"),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(spec) = &cli.tag_rename {
        match spec.split_once(':') {
            Some((id, name)) => match id.trim().parse::<i64>() {
                Ok(tag_id) => match lap_core::TagStore::rename(&cli.db_path, tag_id, name) {
                    Ok(changed) => format!("TagAdmin: rename id={tag_id} name={name} changed={changed}"),
                    Err(error) => format!("TagAdmin unavailable: {error}"),
                },
                Err(_) => "TagAdmin unavailable: bad tag id".to_string(),
            },
            None => "TagAdmin unavailable: expected <id:new_name>".to_string(),
        }
    } else if let Some(tag_id) = cli.tag_delete {
        match lap_core::TagStore::delete(&cli.db_path, tag_id) {
            Ok(changed) => format!("TagAdmin: delete id={tag_id} changed={changed}"),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(tag_id) = cli.tag_subtree {
        match lap_core::TagStore::subtree(&cli.db_path, tag_id) {
            Ok(rows) => format!(
                "TagAdmin: subtree id={tag_id} rows=[{}]",
                rows.iter()
                    .map(|(id, path, count)| format!("{id}:{path}({count})"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(spec) = &cli.tag_move {
        match spec.split_once(':') {
            Some((id, parent)) => match id.trim().parse::<i64>() {
                Ok(tag_id) => {
                    let parent_id = if matches!(parent.trim(), "none" | "root" | "0" | "") {
                        None
                    } else {
                        parent.trim().parse::<i64>().ok()
                    };
                    match lap_core::TagStore::move_to(&cli.db_path, tag_id, parent_id) {
                        Ok(changed) => format!(
                            "TagAdmin: move id={tag_id} parent={parent} changed={changed}"
                        ),
                        Err(error) => format!("TagAdmin unavailable: {error}"),
                    }
                }
                Err(_) => "TagAdmin unavailable: bad tag id".to_string(),
            },
            None => "TagAdmin unavailable: expected <id:new_parent|none>".to_string(),
        }
    } else if let Some(spec) = &cli.tag_delete_batch {
        let ids: Vec<i64> = spec.split(',').filter_map(|v| v.trim().parse().ok()).collect();
        match lap_core::TagStore::delete_many(&cli.db_path, &ids) {
            Ok(removed) => format!("TagAdmin: delete_batch requested={} removed={removed}", ids.len()),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(tag_id) = cli.tag_name {
        match lap_core::TagStore::name(&cli.db_path, tag_id) {
            Ok(Some(path)) => format!("TagAdmin: name id={tag_id} path={path}"),
            Ok(None) => format!("TagAdmin: name id={tag_id} missing"),
            Err(error) => format!("TagAdmin unavailable: {error}"),
        }
    } else if let Some(spec) = &cli.tag_apply {
        match spec.split_once(':') {
            Some((ids, tag)) => {
                let parsed: Vec<i64> = ids
                    .split(',')
                    .filter_map(|v| v.trim().parse().ok())
                    .collect();
                match lap_core::TagStore::apply_to_files(&cli.db_path, &parsed, tag) {
                    Ok(added) => format!("TagAdmin: apply files={} tag={tag} added={added}", parsed.len()),
                    Err(error) => format!("TagAdmin unavailable: {error}"),
                }
            }
            None => "TagAdmin unavailable: expected <id,id:tag>".to_string(),
        }
    } else {
        "TagAdmin: not requested".to_string()
    };
    let tag_op_line = if let Some(spec) = &cli.attach_tag {
        match spec.split_once(':') {
            Some((file_id, tag)) => match file_id.trim().parse::<i64>() {
                Ok(id) => match lap_core::TagStore::attach(&cli.db_path, id, tag) {
                    Ok(changed) => format!("TagOp: attach file={id} tag={tag} changed={changed}"),
                    Err(error) => format!("TagOp unavailable: {error}"),
                },
                Err(_) => format!("TagOp unavailable: bad file id {file_id}"),
            },
            None => "TagOp unavailable: expected <file_id>:<tag>".to_string(),
        }
    } else if let Some(spec) = &cli.detach_tag {
        match spec.split_once(':') {
            Some((file_id, tag)) => match file_id.trim().parse::<i64>() {
                Ok(id) => match lap_core::TagStore::detach(&cli.db_path, id, tag) {
                    Ok(changed) => format!("TagOp: detach file={id} tag={tag} changed={changed}"),
                    Err(error) => format!("TagOp unavailable: {error}"),
                },
                Err(_) => format!("TagOp unavailable: bad file id {file_id}"),
            },
            None => "TagOp unavailable: expected <file_id>:<tag>".to_string(),
        }
    } else {
        String::new()
    };
    let rename_apply_line = match &cli.apply_rename {
        Some(new_name) => match FsFileOps.rename_no_overwrite(&cli.thumb_path, new_name) {
            Ok(to) => format!("RenameApply: {} -> {to}", cli.thumb_path.display()),
            Err(error) => format!("RenameApply unavailable: {error}"),
        },
        None => "RenameApply: not requested".to_string(),
    };
    let rename_line = match FsFileOps.preview_rename(&cli.thumb_path, "renamed.jpg") {
        Ok(preview) => format!(
            "Rename: {} -> {} overwrite={}",
            preview.from, preview.to, preview.would_overwrite
        ),
        Err(error) => format!("Rename unavailable: {error}"),
    };
    let edit_line = match BasicEditor.normalize_edit(&EditPlan {
        rotate_degrees: -90,
        flip_horizontal: true,
        flip_vertical: false,
        crop: Some([0, 0, 800, 600]),
    }) {
        Ok(plan) => format!(
            "Edit: rotate={}° flipH={} crop={:?}",
            plan.rotate_degrees, plan.flip_horizontal, plan.crop
        ),
        Err(error) => format!("Edit unavailable: {error}"),
    };
    let collection_line = match SqliteCollectionQuery::new(&cli.db_path).list_collections() {
        Ok(collections) => format!(
            "Collections: {} ({})",
            collections.len(),
            collections
                .iter()
                .map(|collection| format!("{}:{}", collection.name, collection.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Collections unavailable: {error}"),
    };
    let tag_line = match SqliteTagQuery::new(&cli.db_path).list_tags() {
        Ok(tags) => format!(
            "Tags: {} ({})",
            tags.len(),
            tags.iter()
                .map(|tag| format!("{}:{}", tag.name, tag.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Tags unavailable: {error}"),
    };
    let people_line = match SqlitePersonQuery::new(&cli.db_path).list_people() {
        Ok(people) => format!(
            "People: {} ({})",
            people.len(),
            people
                .iter()
                .map(|person| format!("{}:{}", person.name, person.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("People unavailable: {error}"),
    };
    let calendar_line = match SqliteCalendarQuery::new(&cli.db_path).list_calendar_months() {
        Ok(months) => format!(
            "Calendar: {} ({})",
            months.len(),
            months
                .iter()
                .map(|month| format!("{}:{}", month.ym, month.count))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Err(error) => format!("Calendar unavailable: {error}"),
    };
    let folder_line = match SqliteFolderQuery::new(&cli.db_path).list_folders(1) {
        Ok(folders) => format!("Folders: {} album(s) folders", folders.len()),
        Err(error) => format!("Folders unavailable: {error}"),
    };
    let mut lines = format!(
        "Lap Rune bridge POC — {} ({} record(s), offset {}, limit {})",
        cli.db_path.display(),
        records.len(),
        query.offset,
        query.limit
    );
    lines.push_str(&format!(
        "\n{album_lines}\n{info_line}\n{advanced_line}\n{release_line}\n{media_line}\n{hdr_line}\n{motion_line}\n{motion_info_line}\n{playback_line}\n{live_line}\n{map_line}\n{xmp_line}\n{dedup_line}\n{similar_line}\n{metadata_line}\n{tag_op_line}\n{tag_admin_line}\n{album_op_line}\n{library_op_line}\n{xmp_op_line}\n{person_op_line}\n{ai_status_line}\n{ai_download_line}\n{video_prepare_line}\n{video_extra_line}\n{diagnostics_line}\n{access_line}\n{native_line}\n{thumb_maint_line}\n{db_helper_line}\n{smart_helper_line}\n{collection_admin_line}\n{query_ext_line}\n{query_stats_line}\n{import_line}\n{delete_line}\n{db_rename_line}\n{rename_line}\n{rename_apply_line}\n{edit_line}\n{folder_op_line}\n{folder_line}\n{collection_line}\n{tag_line}\n{people_line}\n{calendar_line}"
    ));
    for record in records.iter().take(12) {
        lines.push_str(&format!(
            "\n#{} {} {}x{:?}",
            record.id,
            record.name,
            record.width.map(|w| w.to_string()).unwrap_or_default(),
            record.height.map(|h| h.to_string()).unwrap_or_default()
        ));
    }

    let job_status = Rc::new(RefCell::new("job: idle".to_string()));
    if cli.demo_migration_count {
        run_migration_job(
            LapService {
                cache_root: cli
                    .cache_root
                    .clone()
                    .unwrap_or_else(rune_default_cache_dir),
            },
            Rc::clone(&job_status),
        );
    }

    let mut image_paths = vec![cli.thumb_path.clone()];
    if let Some(dir) = &cli.thumb_dir
        && let Ok(entries) = std::fs::read_dir(dir)
    {
        let mut paths: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|entry| entry.path()))
            .filter(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| matches!(ext.to_ascii_lowercase().as_str(), "png" | "jpg" | "jpeg"))
            })
            .collect();
        paths.sort();
        if !paths.is_empty() {
            image_paths = paths;
        }
    }
    let mut images: Vec<Image> = Vec::new();
    let image_cache = Rc::new(ImageCache::new(Arc::new(|| {
        if let Some(waker) = IMAGE_WAKER.get() {
            waker();
        }
    })));
    for path in image_paths.iter().take(64) {
        if let Ok(bytes) = std::fs::read(path) {
            let bytes: Arc<[u8]> = Arc::from(bytes.into_boxed_slice());
            let image = image_cache.load_scaled(bytes, 200.0, 2.0);
            let _ = image.wait();
            images.push(image);
        }
    }
    let sidebar_lines_init = sidebar_lines.clone();
    let sidebar_filter_ids_init = state_sidebar_filter_ids.clone();
    let state_lines: Rc<str> = Rc::from(lines);
    let state_job_status = job_status.clone();
    let state_images: Rc<Vec<Image>> = Rc::new(images);
    let map_viewport = cli.map_lat.zip(cli.map_lon).map(|(lat, lon)| {
        let mut vp = lap_core::MapViewport::new(lat, lon, cli.map_zoom);
        vp.pan_by_tiles(cli.map_pan_x, cli.map_pan_y);
        apply_map_events(&mut vp, &cli.events);
        vp
    });
    let state_map_images: Rc<Vec<Image>> = Rc::new(Vec::new());
    // Active viewer video is created per selected record in `sync_viewer_video`; no
    // process-wide temp clip or startup poster asset is created here.
    let state_video: Option<Player> = None;
    let state_video_poster: Option<Image> = None;
    let histogram = image::open(&cli.thumb_path)
        .map(|img| lap_core::luminance_histogram(img.into_rgb8().as_raw()))
        .unwrap_or([0u32; 16]);
    let state_histogram = Rc::new(histogram);
    let env_af = std::env::var("LAP_RUNE_AF_POINT").ok();
    let (af_points, af_areas, af_source): (Vec<(f32, f32)>, Vec<AfBox>, &str) = if let Some(spec) = env_af.as_deref() {
        let points: Vec<(f32, f32)> = spec
            .split(';')
            .filter_map(|pair| {
                let (x, y) = pair.split_once(',')?;
                Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
            })
            .collect();
        let areas = points
            .iter()
            .map(|(x, y)| (*x - 0.02, *y - 0.02, 0.04, 0.04))
            .collect();
        (points, areas, "env-seam")
    } else {
        let areas = lap_native::af_area::read_af_areas(
            cli.thumb_path.to_string_lossy().as_ref(),
        );
        let points = areas
            .iter()
            .map(|area| ((area.x + area.width / 2.0) as f32, (area.y + area.height / 2.0) as f32))
            .collect::<Vec<_>>();
        let boxes = areas
            .iter()
            .map(|area| (area.x as f32, area.y as f32, area.width as f32, area.height as f32))
            .collect::<Vec<_>>();
        let source = if points.is_empty() { "exif-none/fallback" } else { "exif" };
        (points, boxes, source)
    };
    let af_points: Rc<Vec<(f32, f32)>> = Rc::new(af_points);
    let af_areas: Rc<Vec<AfBox>> = Rc::new(af_areas);
    let af_source: Rc<str> = Rc::from(af_source);
    let video_muted_init = state_video.as_ref().is_none_or(|v| v.muted());
    let video_volume_init = state_video.as_ref().map_or(1.0, |v| v.volume());
    let state_map_markers: Rc<Vec<(f64, f64, Option<i64>)>> = Rc::new(cli.markers.clone());
    let map_offline_msg: Rc<str> = Rc::from(String::new());
    let state_live_pairs: Rc<Vec<(i64, i64)>> = Rc::new(
        live_pairs
            .iter()
            .map(|pair| (pair.image_id, pair.video_id))
            .collect(),
    );
    let script_mode = cli
        .passthrough
        .iter()
        .any(|arg| arg == "--script" || arg.starts_with("--script="));
    let thumb_paths: Vec<Option<PathBuf>> = records
        .iter()
        .map(|record| {
            let (Some(root), Some(key), Some(album_id)) =
                (&cli.cache_root, &record.thumb_key, record.album_id)
            else {
                return None;
            };
            lap_core::thumb_cache_path(root, &cli.library_id, album_id, key, "jpg").ok()
        })
        .collect();
    let state_thumb_paths: Rc<RefCell<Vec<Option<PathBuf>>>> = Rc::new(RefCell::new(thumb_paths));
    let state_thumb_cache: Rc<RefCell<std::collections::HashMap<PathBuf, Option<Image>>>> =
        Rc::new(RefCell::new(std::collections::HashMap::new()));
    let all_records: Rc<RefCell<Vec<FileRecord>>> = Rc::new(RefCell::new(records.clone()));
    let initial_search = cli.search.clone().unwrap_or_default();
    let state_records: Rc<RefCell<Vec<FileRecord>>> = Rc::new(RefCell::new(records));
    let bench_scroll = cli.bench_scroll;
    let bench_ms: Rc<RefCell<Vec<f64>>> = Rc::new(RefCell::new(Vec::new()));
    let scroll_y = cli.scroll_y;
    let settings_file_path = Some(resolve_settings_path());
    let initial_settings_body = settings_file_path
        .as_ref()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .unwrap_or_default();
    let slideshow_interval_ms = saved_value(&initial_settings_body, "slideshow_interval_ms")
        .and_then(|v| v.parse().ok())
        .or_else(|| std::env::var("LAP_RUNE_SLIDESHOW_MS").ok().and_then(|v| v.parse().ok()))
        .unwrap_or(1000);
    let xmp_default = saved_value(&initial_settings_body, "xmp_auto_writeback").is_some_and(|v| v == "true");
    let saved_view_list = saved_value(&initial_settings_body, "view").is_some_and(|v| v == "list");
    let saved_nav = saved_usize(&initial_settings_body, "sidebar").unwrap_or(0);
    let saved_filter = saved_usize(&initial_settings_body, "filter").unwrap_or(0);
    let saved_sort = saved_usize(&initial_settings_body, "sort").unwrap_or(0);
    // Lap sort encoding (100 + dimension*2 + direction); 0..=4 are the legacy 5-way cycle.
    let sort_index_init: usize = if saved_sort < 100 {
        100 + match saved_sort { 1 => 7, 2 => 1, 3 => 0, 4 => 18, _ => 6 }
    } else {
        saved_sort
    };
    let saved_flag = saved_usize(&initial_settings_body, "flag").unwrap_or(0);
    let saved_date = saved_usize(&initial_settings_body, "date").unwrap_or(0);
    let saved_tag_filter = saved_value(&initial_settings_body, "tag_filter").unwrap_or_default();
    let saved_collection_filter = saved_value(&initial_settings_body, "collection_filter").unwrap_or_default();
    let saved_selected = saved_usize(&initial_settings_body, "selected").unwrap_or(0);
    let saved_zoom = saved_value(&initial_settings_body, "zoom")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1.0);
    let saved_rotate = saved_value(&initial_settings_body, "rotate")
        .and_then(|v| v.parse::<i32>().ok())
        .unwrap_or(0);
    let saved_compare = saved_value(&initial_settings_body, "compare").is_some_and(|v| v == "true");
    let state_settings_file = settings_file_path.clone().map(Rc::new);
    let initial_db_dir = config_get(&initial_settings_body, "db_storage_dir");
    let initial_cache_dir = config_get(&initial_settings_body, "thumbnail_cache_dir");
    let saved_appearance = saved_value(&initial_settings_body, "appearance");
    let appearance_system = saved_appearance.as_deref() == Some("system");
    let light_default = match saved_appearance.as_deref() {
        Some("light") => true,
        Some("system") => !system_prefers_dark(),
        _ => false,
    };
    LIGHT_THEME.store(light_default, std::sync::atomic::Ordering::Relaxed);
    let viewer_original_default = saved_value(&initial_settings_body, "viewer_original").map(|v| v != "false").unwrap_or(true);
    let grid_default = saved_value(&initial_settings_body, "grid_size")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(210.0);
    let grid_spacing_default = saved_usize(&initial_settings_body, "grid_spacing").unwrap_or(1) as i64;
    let grid_scaling_default = saved_usize(&initial_settings_body, "grid_scaling").unwrap_or(1) as i64;
    let grid_square_corners_default = saved_value(&initial_settings_body, "grid_square_corners").is_some_and(|v| v == "true");
    let show_status_bar_default = saved_value(&initial_settings_body, "show_status_bar").map(|v| v != "false").unwrap_or(true);
    let view_background_default = saved_usize(&initial_settings_body, "view_background").unwrap_or(0).min(5) as u8;
    let video_loop_default = saved_value(&initial_settings_body, "video_loop").is_some_and(|v| v == "true");
    let mut settings_values_init = std::collections::HashMap::new();
    for (k, default) in SETTINGS_EXTRA_DEFAULTS {
        let value = saved_value(&initial_settings_body, k).unwrap_or_else(|| (*default).to_string());
        settings_values_init.insert((*k).to_string(), value);
    }
    let settings_tab_default = saved_usize(&initial_settings_body, "settings_tab").unwrap_or(0).min(8) as u8;
    let font_scale_default = saved_value(&initial_settings_body, "font_scale")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(1.0);
    FONT_SCALE_BITS.store(font_scale_default.to_bits(), std::sync::atomic::Ordering::Relaxed);
    apply_theme_accent(&settings_values_init);
    let folder_sort_mode = settings_values_init.get("folder_sort").and_then(|v| v.parse::<usize>().ok()).unwrap_or(0) % 4;
    let settings_db_init = initial_db_dir.clone().unwrap_or_else(|| cli.db_path.display().to_string());
    let settings_cache_init = initial_cache_dir.clone()
        .or_else(|| cli.cache_root.as_ref().map(|p| p.display().to_string()))
        .unwrap_or_default();
    let initial_library_entries = cli.library_file.as_ref()
        .and_then(|p| lap_core::LibraryStore::list(p).ok())
        .unwrap_or_default();
    if let Some(v) = &state_video {
        v.set_looping(video_loop_default);
    }
    let relink_album_init = std::env::var("LAP_RUNE_RELINK_ALBUM").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let relink_root_init = std::env::var("LAP_RUNE_RELINK_ROOT").unwrap_or_default();
    let model_dir_init = Rc::new(cli.model_dir.clone().unwrap_or_else(resource_models_dir));
    fn job_items(specs: &[String]) -> Vec<(i64, PathBuf)> {
        specs
            .iter()
            .filter_map(|spec| {
                let (id, path) = spec.split_once(':')?;
                Some((id.trim().parse().ok()?, PathBuf::from(path)))
            })
            .collect()
    }
    let vision_model = cli
        .ai_model
        .clone()
        .unwrap_or_else(|| resource_models_dir().join("vision_model.onnx"));
    let det_model = cli
        .det_model
        .clone()
        .unwrap_or_else(|| resource_models_dir().join("det_500m.onnx"));
    let emb_model = cli
        .emb_model
        .clone()
        .unwrap_or_else(|| resource_models_dir().join("w600k_mbf.onnx"));
    let job_handle = if !cli.job_ai_embed.is_empty() {
        Some(jobs::spawn(jobs::JobSpec {
            kind: jobs::JobKind::AiEmbed,
            db_path: cli.db_path.clone(),
            items: job_items(&cli.job_ai_embed),
            cancel_after: cli.job_cancel_after,
            vision_model,
            det_model,
            emb_model,
        }))
    } else if !cli.job_face_index.is_empty() {
        Some(jobs::spawn(jobs::JobSpec {
            kind: jobs::JobKind::FaceIndex,
            db_path: cli.db_path.clone(),
            items: job_items(&cli.job_face_index),
            cancel_after: cli.job_cancel_after,
            vision_model,
            det_model,
            emb_model,
        }))
    } else {
        None
    };
    let state_job = job_handle.clone();

    let has_headless_tool = |args: &[String]| {
        args.iter().any(|arg| {
            let flag = arg.split('=').next().unwrap_or(arg);
            matches!(
                flag,
                "--snap"
                    | "--plan"
                    | "--tree"
                    | "--html"
                    | "--script"
                    | "--trace"
                    | "--frames"
                    | "--duration"
                    | "--out"
                    | "--video"
                    | "--strip"
                    | "--list-scenes"
                    | "--list-stories"
                    | "--until-idle"
                    | "--max-duration"
                    | "--clip-out"
                    | "--first-pixels"
                    | "--list-windows"
                    | "--desktop"
                    | "--inspect-socket"
            )
        })
    };
    let mut rune_args = cli.passthrough.clone();
    if cli.bench_scroll && !has_headless_tool(&rune_args) {
        rune_args.push("--max-duration".to_string());
        rune_args.push("30".to_string());
    }
    let tagged_mode = cli.bench_scroll
        || cli.search.is_some()
        || cli.scroll_y != 0.0
        || cli.map_lat.is_some()
        || !cli.markers.is_empty()
        || !cli.events.is_empty()
        || cli.image_soak.is_some()
        || cli.apply_rename.is_some()
        || cli.xmp_rating.is_some()
        || cli.attach_tag.is_some()
        || cli.detach_tag.is_some()
        || cli.tag_list
        || cli.tag_for_file.is_some()
        || cli.tag_create.is_some()
        || cli.tag_rename.is_some()
        || cli.tag_delete.is_some()
        || cli.tag_apply.is_some()
        || cli.tag_subtree.is_some()
        || cli.tag_move.is_some()
        || cli.tag_delete_batch.is_some()
        || cli.tag_name.is_some()
        || cli.query_stats
        || cli.query_group.is_some()
        || cli.query_ids
        || cli.album_op.is_some()
        || cli.library_op.is_some()
        || cli.xmp_op.is_some()
        || cli.person_op.is_some()
        || cli.ai_status
        || cli.ai_install.is_some()
        || cli.ai_download.is_some()
        || cli.ai_manifest.is_some()
        || cli.drop_paths.is_some()
        || cli.handle_arg.is_some()
        || cli.paste_text.is_some()
        || cli.open_url.is_some()
        || cli.video_prepare.is_some()
        || cli.clear_video_cache.is_some()
        || cli.dir_thumbs.is_some()
        || cli.cache_migration.is_some()
        || cli.cache_migration_count.is_some()
        || cli.diagnostics
        || cli.check_access.is_some()
        || cli.thumb_maint.is_some()
        || cli.index_album.is_some()
        || !cli.import_files.is_empty()
        || cli.import_dest.is_some()
        || cli.db_rename.is_some()
        || cli.backup_to.is_some()
        || cli.restore_from.is_some()
        || cli.edit_output.is_some()
        || !cli.delete_files.is_empty()
        || !cli.meta_files.is_empty()
        || cli.folder_create.is_some()
        || cli.folder_rename.is_some()
        || cli.folder_move.is_some()
        || cli.folder_delete.is_some()
        || cli.thumb_cache_root.is_some()
        || cli.montage_output.is_some()
        || cli.freeform_output.is_some()
        || cli.dedup_scan
        || cli.similar_scan
        || cli.ai_embed.is_some()
        || cli.ai_nearest.is_some()
        || cli.ai_text.is_some()
        || cli.face_index.is_some()
        || cli.face_match.is_some()
        || cli.demo_migration_count
        || !cli.job_ai_embed.is_empty()
        || !cli.job_face_index.is_empty();
    if !cli.window && tagged_mode && !has_headless_tool(&rune_args) {
        eprintln!(
            "lap-rune-bridge: mode flags require --window or a Rune headless tool (--tree/--snap/--script/--max-duration); refusing to open a window"
        );
        std::process::exit(2);
    }
    let spec = AppSpec {
        setup: Some(setup),
        poll: Some(poll),
        on_key: Some(on_key),
        ..AppSpec::without_init("Lap Rune", (1504.0, 816.0), view)
    };
    let mut app = App::new(spec).color_scheme(ColorScheme::Dark);
    if cli.window {
        app = app.args(Vec::new());
    } else {
        app = app.args(rune_args);
    }
    app.init_send(
        move || (),
        move |()| AppState {
            lines: state_lines.clone(),
            job_status: state_job_status.clone(),
            finished: Cell::new(false),
            script_mode,
            window_mode: cli.window,
            images: state_images.clone(),
            video: state_video.clone(),
            video_poster: state_video_poster.clone(),
            playback: RefCell::new(lap_core::PlaybackState::new(clip_duration_ms)),
            viewer_video: RefCell::new(None),
            live_pairs: state_live_pairs.clone(),
            map_images: RefCell::new(state_map_images.clone()),
            map_tiles_loaded: Cell::new(false),
            tile_cache_dir: cli.tile_cache_dir.clone(),
            map_vp: RefCell::new(map_viewport.clone()),
            map_markers: state_map_markers.clone(),
            map_offline_msg: map_offline_msg.clone(),
            job: state_job.clone(),
            selected_nav: Cell::new(saved_nav),
            selected_file: Cell::new(saved_selected),
            filter_index: Cell::new(saved_filter as u8),
            sort_index: Cell::new(sort_index_init as u8),
            flag_index: Cell::new(saved_flag as u8),
            date_index: Cell::new(saved_date as u8),
            tag_filter_edit: TextEdit::new(saved_tag_filter),
            collection_filter_edit: TextEdit::new(saved_collection_filter),
            list_view: Cell::new(saved_view_list),
            viewer_fit: Cell::new(true),
            viewer_open: Cell::new(false),
            viewer_fullscreen: Cell::new(false),
            original_cache: Rc::new(RefCell::new(std::collections::HashMap::new())),
            folder_rows: Rc::new(sort_folder_rows(lap_core::sidebar_folder_rows(&cli.db_path, 1, 2, 36).unwrap_or_default(), folder_sort_mode)),
            folder_collapsed: Rc::new(RefCell::new(std::collections::HashSet::new())),
            folder_selected: Cell::new(None),
            folder_search_edit: TextEdit::new(String::new()),
        grid_size: Cell::new(grid_default),
        grid_spacing: Cell::new(grid_spacing_default),
        grid_scaling: Cell::new(grid_scaling_default),
        grid_square_corners: Cell::new(grid_square_corners_default),
        show_status_bar: Cell::new(show_status_bar_default),
        view_background: Cell::new(view_background_default),
        video_loop: Cell::new(video_loop_default),
        grid_top_row: Cell::new(0),
            grid_scroll_gen: Cell::new(u64::MAX),
            grid_scroll_seeked: Cell::new(false),
            grid_trace_last: Cell::new(-1.0),
            trace_scheduled: Cell::new(false),
            trace_last_frame: Cell::new(None),
            bench_render: Cell::new(false),
            view_mode: Cell::new(if saved_view_list { 1 } else { 0 }),
            info_open: Cell::new(true),
            screen_mode: Cell::new(0),
            calendar_month_index: Cell::new(0),
            calendar_day: RefCell::new(None),
            custom_filter_ids: RefCell::new(None),
            map_zoom_ui: Cell::new(1.0),
            map_pan_ui: Cell::new((0.0, 0.0)),
            import_source_edit: TextEdit::new(cli.import_files.first().map(|p| p.display().to_string()).unwrap_or_default()),
            import_dest_edit: TextEdit::new(cli.import_dest.as_ref().map(|p| p.display().to_string()).unwrap_or_default()),
            new_folder_edit: TextEdit::new(String::new()),
            multi_selected: RefCell::new(std::collections::HashSet::new()),
            last_clicked: Cell::new(None),
            context_file: Cell::new(None),
            search_status: RefCell::new(String::new()),
            semantic_job: RefCell::new(None),
            semantic_seen_version: Cell::new(0),
            pending_import: RefCell::new(Vec::new()),
            light_theme: Cell::new(light_default),
            appearance_system: Cell::new(appearance_system),
            dialog_force_permanent: Cell::new(false),
            clipboard_file_ids: RefCell::new(Vec::new()),
            viewer_original_preview: Cell::new(viewer_original_default),
            viewer_pan: Cell::new((0.0, 0.0)),
            viewer_pan_drag_start: Cell::new((0.0, 0.0)),
            viewer_motion_active: Cell::new(false),
            viewer_live_mode: Cell::new(false),
            viewer_record_id: Cell::new(-1),
            motion_probe: RefCell::new(std::collections::HashMap::new()),
            hdr_cache: RefCell::new(std::collections::HashMap::new()),
            settings_db_edit: TextEdit::new(settings_db_init),
            settings_cache_edit: TextEdit::new(settings_cache_init),
            viewer_zoom: Cell::new(saved_zoom),
            viewer_rotate: Cell::new(saved_rotate),
            viewer_rating: Cell::new(0),
            viewer_favorite: Cell::new(false),
            dialog: Cell::new(if db_recovery { 17 } else { 0 }),
            dialog_result: RefCell::new(String::new()),
            official_import_info: RefCell::new(Some(official_lap_import_info())),
            official_import_selected: RefCell::new(std::collections::HashSet::new()),
            official_import_source: RefCell::new(None),
            dialog_permanent_armed: Cell::new(false),
            db_path: Rc::new(RefCell::new(cli.db_path.clone())),
            op_path: Rc::new(cli.thumb_path.clone()),
            import_dest: Rc::new(
                cli.import_dest
                    .clone()
                    .unwrap_or_else(|| PathBuf::from("/tmp/lap-rune-import")),
            ),
            import_move: Cell::new(cli.import_move),
            import_conflict: Cell::new(2),
            sort_menu_open: Cell::new(false),
            filter_panel_open: Cell::new(false),
            file_kind: Cell::new(0),
            rating_min: Cell::new(0),
            fav_only: Cell::new(false),
            grid_size_save_at: Cell::new(0.0),
            trash_dir: Rc::new(
                cli.trash_dir
                    .clone()
                    .unwrap_or_else(|| PathBuf::from("/tmp/lap-rune-trash")),
            ),
            meta_rating: Cell::new(cli.meta_rating.unwrap_or(0)),
            meta_title_edit: TextEdit::new(cli.meta_title.clone().unwrap_or_default()),
            meta_description_edit: TextEdit::new(cli.meta_description.clone().unwrap_or_default()),
            meta_creator_edit: TextEdit::new(String::new()),
            meta_copyright_edit: TextEdit::new(String::new()),
            meta_taken_edit: TextEdit::new(String::new()),
            lib_name_edit: TextEdit::new(String::new()),
            lib_path_edit: TextEdit::new(String::new()),
            lib_edit_id: Cell::new(0),
            smart_album_name_edit: TextEdit::new(String::new()),
            meta_fields_edit: lap_core::FILE_TEXT_FIELDS.iter().map(|_| TextEdit::new(String::new())).collect(),
            ai_job: RefCell::new(None),
            ai_stats_text: RefCell::new(String::new()),
            cache_migrate_target_edit: TextEdit::new(String::new()),
            cache_migrate_cancel: std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false)),
            cache_migrate_job: RefCell::new(None),
            meta_camera_edit: TextEdit::new(String::new()),
            meta_lens_edit: TextEdit::new(String::new()),
            folder_drag_id: Cell::new(None),
            folder_drag_dy: Cell::new(0.0),
            filter_error: RefCell::new(String::new()),
            dedup_groups: RefCell::new(Vec::new()),
            similar_groups: RefCell::new(Vec::new()),
            xmp_auto_writeback: Cell::new(xmp_default),
            db_storage_dir: RefCell::new(initial_db_dir),
            thumbnail_cache_dir: RefCell::new(initial_cache_dir),
            settings_file: state_settings_file.clone(),
            library_file: Rc::new(cli.library_file.clone()),
            library_entries: RefCell::new(initial_library_entries),
            library_index: Cell::new(0),
            relink_album: Cell::new(relink_album_init),
            relink_root: Rc::new(relink_root_init),
            model_dir: model_dir_init,
            model_status: RefCell::new("not refreshed".to_string()),
            thumb_status: RefCell::new("not refreshed".to_string()),
            cache_root: Rc::new(RefCell::new(cli.cache_root.clone())),
            library_id: Rc::from(cli.library_id.clone()),
            thumb_size: Cell::new(1),
            histogram: state_histogram.clone(),
            compare_mode: Cell::new(saved_compare),
            af_points: af_points.clone(),
            af_areas: af_areas.clone(),
            af_source: af_source.clone(),
            af_record_cache: RefCell::new(std::collections::HashMap::new()),
            hist_cache: RefCell::new(std::collections::HashMap::new()),
            settings_tab: Cell::new(settings_tab_default),
            font_scale: Cell::new(font_scale_default),
            settings_values: RefCell::new(settings_values_init.clone()),
            settings_creator_edit: TextEdit::new(settings_values_init.get("default_creator").cloned().unwrap_or_default()),
            settings_copyright_edit: TextEdit::new(settings_values_init.get("default_copyright").cloned().unwrap_or_default()),
            settings_map_token_edit: TextEdit::new(settings_values_init.get("map_token").cloned().unwrap_or_default()),
            settings_ext_app_edit: TextEdit::new(String::new()),
            settings_backup_edit: TextEdit::new("/tmp/lap-rune-backup".to_string()),
            settings_restore_edit: TextEdit::new("/tmp/lap-rune-backup".to_string()),
            status_name_cache: RefCell::new(std::collections::HashMap::new()),
            batch_prefix_edit: TextEdit::new(String::new()),
            batch_suffix_edit: TextEdit::new(String::new()),
            batch_numbering: Cell::new(false),
            batch_policy_index: Cell::new(0),
            batch_preview: RefCell::new(Vec::new()),
            refresh_job: RefCell::new(None),
            dir_thumb_job: RefCell::new(None),
            diag_text: RefCell::new(String::new()),
            cache_stats_text: RefCell::new(String::new()),
            hover_file: Cell::new(None),
            grid_layout_cache: RefCell::new(None),
            viewer_wheel_accum: Cell::new(0.0),
            slideshow_playing: Cell::new(false),
            auto_advance: Cell::new(true),
            slideshow_interval_ms: Cell::new(slideshow_interval_ms),
            slideshow_next: Cell::new(0.0),
            slideshow_ticks: Cell::new(0),
            slide_anim_at: Cell::new(-1.0e9),
            clock_now: Cell::new(0.0),
            video_muted: Cell::new(video_muted_init),
            video_volume: Cell::new(video_volume_init),
            fullscreen: Cell::new(false),
            external_open_status: RefCell::new("ExternalOpen: not requested".to_string()),
            video_autoplay_id: Cell::new(0),
            rename_policy_index: Cell::new(0),
            rename_target_edit: TextEdit::new(
                std::env::var("LAP_RUNE_RENAME_TO").unwrap_or_else(|_| "renamed-dialog.jpg".to_string()),
            ),
            tag_mode: Cell::new(0),
            tag_name: Rc::new(std::env::var("LAP_RUNE_TAG").unwrap_or_else(|_| "family".to_string())),
            move_folder_id: Cell::new(
                std::env::var("LAP_RUNE_MOVE_FOLDER_ID")
                    .ok()
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(11),
            ),
            move_folder_path: Rc::new(
                std::env::var("LAP_RUNE_MOVE_DEST")
                    .map(PathBuf::from)
                    .unwrap_or_else(|_| PathBuf::from("/tmp/lap-rune-move-dest")),
            ),
            thumb_paths: state_thumb_paths.clone(),
            viewer_culling: Cell::new(0),
            ai_progress: RefCell::new(None),
            ai_seen_version: Cell::new(0),
            thumb_cache: state_thumb_cache.clone(),
            thumb_gen_attempted: RefCell::new(std::collections::HashSet::new()),
            image_cache: image_cache.clone(),
            sidebar: sidebar_lines_init.clone(),
            sidebar_filter_ids: sidebar_filter_ids_init.clone(),
            library_path: RefCell::new(config_get(&initial_settings_body, "library_path")),
            album_name_edit: TextEdit::new(String::new()),
            album_path_edit: TextEdit::new(String::new()),
            album_rename_edit: TextEdit::new(String::new()),
            album_delete_armed: Cell::new(false),
            tag_name_edit: TextEdit::new(String::new()),
            tag_rename_edit: TextEdit::new(String::new()),
            collection_name_edit: TextEdit::new(String::new()),
            collection_rename_edit: TextEdit::new(String::new()),
            folder_name_edit: TextEdit::new(String::new()),
            folder_parent_edit: TextEdit::new(String::new()),
            folder_rename_edit: TextEdit::new(String::new()),
            records: state_records.clone(),
            all_records: all_records.clone(),
            search_edit: TextEdit::new(initial_search),
            scroll_y,
            bench_scroll,
            bench_step: Cell::new(0),
            bench_waiting: Cell::new(false),
            bench_last: Cell::new(None),
            bench_ms: bench_ms.clone(),
        },
    )
    .run();
    if lap_core::fs_mutation_denied() {
        eprintln!("FS mutation refused in headless/scripted mode: set LAP_RUNE_FS_SANDBOX_ROOT to a temp root");
        std::process::exit(2);
    }
}

#[cfg(test)]
mod settings_json_tests {
    use super::*;

    #[test]
    fn json_quoted_escapes_control_characters() {
        let value = "a\tb\nc\rd\"e\\f\u{1}g";
        let body = format!("{{\"k\":{},\"n\":1}}", json_quoted(value));
        assert!(!body.contains('\t'), "raw tab left in JSON: {body}");
        assert_eq!(saved_value(&body, "k").as_deref(), Some(value));
        assert_eq!(saved_value(&body, "n").as_deref(), Some("1"));
    }

    #[test]
    fn config_set_replaces_string_with_commas_and_braces() {
        let body = "{\"k\":\"a,b}c\",\"n\":2}\n".to_string();
        let next = config_set(&body, "k", Some("x\ty,z"));
        assert_eq!(saved_value(&next, "k").as_deref(), Some("x\ty,z"));
        assert_eq!(saved_value(&next, "n").as_deref(), Some("2"));
    }

    #[test]
    fn smart_album_format_roundtrips_tab_and_newline() {
        let entries = [("我的相册".to_string(), "rule:x".to_string()), ("第二".to_string(), "rule:y".to_string())];
        let value = entries.iter().map(|(n, r)| format!("{n}\t{r}")).collect::<Vec<_>>().join("\n");
        let body = format!("{{\"saved_smart_albums\":{}}}", json_quoted(&value));
        let decoded = saved_value(&body, "saved_smart_albums").unwrap();
        assert_eq!(decoded, value);
        let parsed: Vec<(String, String)> = decoded.lines().filter_map(|l| l.split_once('\t').map(|(n, r)| (n.to_string(), r.to_string()))).collect();
        assert_eq!(parsed, entries);
    }

    #[test]
    fn smart_album_legacy_ascii_format_still_reads() {
        let value = "我的相册=rule:x|第二=rule:y";
        let body = format!("{{\"saved_smart_albums\":{}}}", json_quoted(value));
        let decoded = saved_value(&body, "saved_smart_albums").unwrap();
        let entries: Vec<(String, String)> = decoded.split('|').filter_map(|l| l.split_once('=').map(|(n, r)| (n.to_string(), r.to_string()))).collect();
        assert_eq!(entries, vec![("我的相册".to_string(), "rule:x".to_string()), ("第二".to_string(), "rule:y".to_string())]);
    }

    #[test]
    fn official_library_parser_reads_id_and_name() {
        let body = r#"{"libraries":[{"id":"default","name":"Default Library","created_at":1797531842,"state":{"smartAlbums":[],"tags":["x"]}},{"id":"b","name":"第二"}]}"#;
        let entries = parse_official_libraries(body);
        assert_eq!(entries, vec![("default".to_string(), "Default Library".to_string()), ("b".to_string(), "第二".to_string())]);
    }

    #[test]
    fn official_process_match_excludes_fork_and_self() {
        assert!(official_lap_process_matches(1, "/Applications/Lap.app/Contents/MacOS/Lap", 999));
        assert!(official_lap_process_matches(1, "lap", 999));
        assert!(official_lap_process_matches(1, "LAP.EXE", 999));
        assert!(!official_lap_process_matches(1, "/Applications/Lap Rune.app/Contents/MacOS/lap-rune", 999));
        assert!(!official_lap_process_matches(1, "lap-rune-bridge", 999));
        assert!(!official_lap_process_matches(1, "Lap", 1), "self pid must never match");
        assert!(!official_lap_process_matches(1, "Lap Helper", 999));
    }

    #[test]
    fn chosen_source_dir_resolves_nondefault_db_and_cache() {
        let root = std::env::temp_dir().join(format!("lap-rune-src-test-a-{}", std::process::id()));
        let data = root.join("data");
        let dbs = root.join("elsewhere/dbs");
        let thumbs = root.join("elsewhere/thumbs");
        std::fs::create_dir_all(&dbs).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(thumbs.join("default")).unwrap();
        std::fs::write(dbs.join("default.db"), b"fixture").unwrap();
        std::fs::write(
            data.join("app-config.json"),
            format!(
                "{{\"db_storage_dir\":{},\"thumbnail_cache_dir\":{},\"libraries\":[{{\"id\":\"default\",\"name\":\"Chosen Library\"}}]}}",
                json_quoted(&dbs.to_string_lossy()),
                json_quoted(&thumbs.to_string_lossy())
            ),
        )
        .unwrap();
        let info = official_lap_import_info_from(Some(&data));
        assert_eq!(info.db_dir.as_deref(), Some(dbs.as_path()));
        assert_eq!(info.thumbnail_root.as_deref(), Some(thumbs.as_path()));
        assert_eq!(info.libraries.len(), 1);
        assert_eq!(info.libraries[0].name, "Chosen Library");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn chosen_db_dir_scans_libraries() {
        let root = std::env::temp_dir().join(format!("lap-rune-src-test-b-{}", std::process::id()));
        let dbs = root.join("dbs");
        std::fs::create_dir_all(&dbs).unwrap();
        std::fs::write(dbs.join("default.db"), b"fixture").unwrap();
        let info = official_lap_import_info_from(Some(&dbs));
        assert_eq!(info.db_dir.as_deref(), Some(dbs.as_path()));
        assert_eq!(info.libraries.len(), 1);
        assert_eq!(info.libraries[0].id, "default");
        let _ = std::fs::remove_dir_all(&root);
    }
}
