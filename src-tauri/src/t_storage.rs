/**
 * Database storage, backup, and restore operations.
 * Handles custom DB storage directory, migration, backup/restore of library databases.
 * project: Lap
 * author:  julyx10
 * date:    2026-01-15
 */
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use uuid::Uuid;
use zip::ZipWriter;
use zip::read::ZipArchive;
use zip::write::FileOptions;

use crate::t_cache_storage;
use crate::t_config::{self, AppConfig, Library, LibraryState};

static DB_MIGRATION_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

// Admission and draining share one lock so a connection cannot slip past migration.
static ACTIVE_CONNECTIONS: Mutex<usize> = Mutex::new(0);
static CONNECTIONS_RETURNED: Condvar = Condvar::new();

pub(crate) struct DbConnectionLease;

impl DbConnectionLease {
    pub(crate) fn acquire() -> Result<Self, String> {
        let mut active = ACTIVE_CONNECTIONS.lock().map_err(|e| e.to_string())?;
        if is_db_migration_in_progress() {
            return Err("Database storage migration is in progress.".into());
        }
        *active += 1;
        Ok(Self)
    }
}

impl Drop for DbConnectionLease {
    fn drop(&mut self) {
        let mut active = ACTIVE_CONNECTIONS.lock().unwrap_or_else(|e| e.into_inner());
        *active -= 1;
        CONNECTIONS_RETURNED.notify_all();
    }
}

struct DbMigrationGuard;

impl DbMigrationGuard {
    fn acquire() -> Result<Self, String> {
        DB_MIGRATION_IN_PROGRESS
            .compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst)
            .map_err(|_| "Database storage migration is already in progress.".to_string())?;
        let guard = Self;
        let active = ACTIVE_CONNECTIONS.lock().map_err(|e| e.to_string())?;
        let (active, _) = CONNECTIONS_RETURNED
            .wait_timeout_while(active, Duration::from_secs(5), |count| *count > 0)
            .map_err(|e| e.to_string())?;
        if *active > 0 {
            return Err("Database is busy. Please retry after current operations finish.".into());
        }
        crate::t_sqlite::clear_conn_pool();
        Ok(guard)
    }
}

impl Drop for DbMigrationGuard {
    fn drop(&mut self) {
        DB_MIGRATION_IN_PROGRESS.store(false, Ordering::SeqCst);
    }
}

fn get_db_storage_dir_from_config(config: &AppConfig) -> Result<PathBuf, String> {
    if let Some(dir) = config.db_storage_dir.as_deref() {
        let path = PathBuf::from(dir);
        fs::create_dir_all(&path)
            .map_err(|e| format!("Failed to create database storage directory: {}", e))?;
        Ok(path)
    } else {
        t_config::get_libraries_dir()
    }
}

pub(crate) fn get_library_db_path_from_config(config: &AppConfig, library_id: &str) -> Result<String, String> {
    let db_dir = get_db_storage_dir_from_config(config)?;
    Ok(db_dir
        .join(format!("{}.db", library_id))
        .to_string_lossy()
        .into_owned())
}

pub fn get_db_storage_dir() -> Result<String, String> {
    let config = t_config::load_app_config()?;
    get_db_storage_dir_from_config(&config).map(|p| p.to_string_lossy().into_owned())
}

pub fn is_using_custom_db_storage() -> Result<bool, String> {
    let config = t_config::load_app_config()?;
    Ok(config.db_storage_dir.is_some())
}

pub fn is_db_migration_in_progress() -> bool {
    DB_MIGRATION_IN_PROGRESS.load(Ordering::SeqCst)
}

/// Get the database file path for a library
pub fn get_library_db_path(library_id: &str) -> Result<String, String> {
    if is_db_migration_in_progress() {
        return Err("Database storage migration is in progress.".to_string());
    }
    let config = t_config::load_app_config()?;
    get_library_db_path_from_config(&config, library_id)
}

/// Get the current library's database file path
pub fn get_current_db_path() -> Result<String, String> {
    if is_db_migration_in_progress() {
        return Err("Database storage migration is in progress.".to_string());
    }
    let config = t_config::load_app_config()?;
    get_library_db_path_from_config(&config, &config.current_library_id)
}

fn checkpoint_db(path: &Path) -> Result<(), String> {
    if !path
        .try_exists()
        .map_err(|e| format!("Failed to inspect database '{}': {}", path.display(), e))?
    {
        return Ok(());
    }

    let conn = rusqlite::Connection::open(path)
        .map_err(|e| format!("Failed to open database for checkpoint: {}", e))?;
    conn.busy_timeout(Duration::from_secs(5))
        .map_err(|e| format!("Failed to set SQLite busy timeout: {}", e))?;

    let run_checkpoint = |mode: &str| -> Result<(), String> {
        let pragma = format!("PRAGMA wal_checkpoint({})", mode);
        conn.query_row(&pragma, [], |row| row.get::<_, i64>(0))
            .map_err(|e| format!("Failed to checkpoint database with mode {}: {}", mode, e))
            .and_then(|busy| {
                if busy == 0 {
                    Ok(())
                } else {
                    Err("Database checkpoint is busy. Please retry later.".into())
                }
            })
    };

    if let Err(truncate_err) = run_checkpoint("TRUNCATE") {
        eprintln!("{}", truncate_err);
        run_checkpoint("RESTART")?;
    }

    Ok(())
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStorageChangeResult {
    pub path: String,
    pub cleanup_warnings: Vec<String>,
}

pub fn change_db_storage_dir(new_dir: &str) -> Result<DbStorageChangeResult, String> {
    migrate_db_storage(Some(new_dir))
}

pub fn reset_db_storage_dir() -> Result<DbStorageChangeResult, String> {
    migrate_db_storage(None)
}

fn migrate_db_storage(new_dir: Option<&str>) -> Result<DbStorageChangeResult, String> {
    let _migration_guard = DbMigrationGuard::acquire()?;
    let config = t_config::load_app_config()?;
    let target_dir = match new_dir {
        Some(dir) => PathBuf::from(dir),
        None => t_config::get_libraries_dir()?,
    };
    fs::create_dir_all(&target_dir)
        .map_err(|e| format!("Failed to create target database directory: {}", e))?;
    let current_dir = get_db_storage_dir_from_config(&config)?;
    let current_dir = fs::canonicalize(&current_dir).map_err(|e| e.to_string())?;
    let target_dir = fs::canonicalize(&target_dir).map_err(|e| e.to_string())?;
    let path = target_dir.to_string_lossy().into_owned();

    let mut migrated_libraries = Vec::new();
    if current_dir != target_dir {
        for library in &config.libraries {
            let source = current_dir.join(format!("{}.db", library.id));
            if !source
                .try_exists()
                .map_err(|e| format!("Failed to inspect database '{}': {}", source.display(), e))?
            {
                continue;
            }
            checkpoint_db(&source)?;
            copy_library_database(&source, &target_dir, &library.id)?;
            migrated_libraries.push(library.clone());
        }
    }
    t_config::update_app_config(|config| {
        config.db_storage_dir = new_dir.map(|_| path.clone());
        Ok(())
    })?;

    let cleanup_warnings = if current_dir != target_dir {
        cleanup_old_databases(&current_dir, &migrated_libraries)
    } else {
        Vec::new()
    };
    Ok(DbStorageChangeResult {
        path,
        cleanup_warnings,
    })
}

fn copy_library_database(source: &Path, target_dir: &Path, library_id: &str) -> Result<(), String> {
    let target = target_dir.join(format!("{}.db", library_id));
    // Finish copying before replacing the destination; keep the source on every failure.
    let staged = target_dir.join(format!(".{}-{}.tmp", library_id, Uuid::new_v4()));
    let result = (|| {
        fs::copy(source, &staged)
            .map_err(|e| format!("Failed to copy database '{}': {}", source.display(), e))?;
        fs::OpenOptions::new()
            .write(true)
            .open(&staged)
            .and_then(|file| file.sync_all())
            .map_err(|e| format!("Failed to flush database copy: {}", e))?;
        for suffix in [".db-wal", ".db-shm", ".db"] {
            let stale = target_dir.join(format!("{}{}", library_id, suffix));
            match fs::remove_file(&stale) {
                Ok(()) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(format!("Failed to replace '{}': {}", stale.display(), e)),
            }
        }
        fs::rename(&staged, &target)
            .map_err(|e| format!("Failed to install database '{}': {}", target.display(), e))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&staged);
    }
    result
}

fn cleanup_old_databases(directory: &Path, libraries: &[Library]) -> Vec<String> {
    let mut warnings = Vec::new();
    for library in libraries {
        for suffix in [".db", ".db-wal", ".db-shm"] {
            let source = directory.join(format!("{}{}", library.id, suffix));
            if let Err(e) = fs::remove_file(&source) {
                if e.kind() != std::io::ErrorKind::NotFound {
                    let warning = format!("{}: {}", source.display(), e);
                    eprintln!(
                        "Database migrated, but old file cleanup failed: {}",
                        warning
                    );
                    warnings.push(warning);
                }
            }
        }
    }
    warnings
}

// ============================================================================
// Backup / Restore
// ============================================================================

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DbStorageInfo {
    pub library_id: String,
    pub library_name: String,
    pub db_file_size: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupResult {
    pub file_path: String,
    pub file_size: i64,
    pub library_count: usize,
    pub library_names: Vec<String>,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMetaLibrary {
    pub name: String,
    pub db_size: i64,
}

#[derive(Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupMetaData {
    pub created_at: i64,
    pub libraries: Vec<BackupMetaLibrary>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreSelection {
    pub library_name: String,
    pub should_rename: bool,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestoreResult {
    pub restored_count: usize,
    pub restored_names: Vec<String>,
}

pub fn get_db_storage_info() -> Result<Vec<DbStorageInfo>, String> {
    let config = t_config::load_app_config()?;

    let mut results = Vec::new();
    for lib in &config.libraries {
        let db_path = get_library_db_path_from_config(&config, &lib.id)?;
        let db_file_size = {
            let p = Path::new(&db_path);
            if p.exists() {
                fs::metadata(p).ok().map(|m| m.len() as i64).unwrap_or(0)
            } else {
                0
            }
        };

        results.push(DbStorageInfo {
            library_id: lib.id.clone(),
            library_name: lib.name.clone(),
            db_file_size,
        });
    }

    Ok(results)
}

pub fn backup_databases(library_ids: &[String], dest_path: &str) -> Result<BackupResult, String> {
    let _migration_guard = DbMigrationGuard::acquire()?;
    let config = t_config::load_app_config()?;

    let selected: Vec<&Library> = library_ids
        .iter()
        .filter_map(|id| config.libraries.iter().find(|l| l.id == *id))
        .collect();

    if selected.is_empty() {
        return Err("No libraries selected for backup.".to_string());
    }

    for lib in &selected {
        let db_path = get_library_db_path_from_config(&config, &lib.id)?;
        checkpoint_db(Path::new(&db_path))?;
    }

    let file =
        fs::File::create(dest_path).map_err(|e| format!("Failed to create backup file: {}", e))?;
    let mut zip = ZipWriter::new(file);

    let backup_info = serde_json::json!({
        "createdAt": SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0),
        "libraries": selected.iter().map(|lib| {
            let db_path = get_library_db_path_from_config(&config, &lib.id).ok();
            let size = db_path.as_ref()
                .and_then(|p| fs::metadata(p).ok())
                .map(|m| m.len() as i64)
                .unwrap_or(0);
            serde_json::json!({ "name": lib.name, "dbSize": size })
        }).collect::<Vec<_>>()
    });

    let info_json = serde_json::to_string_pretty(&backup_info)
        .map_err(|e| format!("Failed to serialize backup info: {}", e))?;

    let options =
        FileOptions::<'_, ()>::default().compression_method(zip::CompressionMethod::Deflated);
    zip.start_file("backup-info.json", options)
        .map_err(|e| format!("Failed to write backup-info.json to zip: {}", e))?;
    zip.write_all(info_json.as_bytes())
        .map_err(|e| format!("Failed to write backup-info.json content: {}", e))?;

    let app_config_path = t_config::get_config_file_path()?;
    if app_config_path.exists() {
        let mut config_content = String::new();
        fs::File::open(&app_config_path)
            .map_err(|e| format!("Failed to read config file: {}", e))?
            .read_to_string(&mut config_content)
            .map_err(|e| format!("Failed to read config file: {}", e))?;

        let options =
            FileOptions::<'_, ()>::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file("app-config.json", options)
            .map_err(|e| format!("Failed to write app-config.json to zip: {}", e))?;
        zip.write_all(config_content.as_bytes())
            .map_err(|e| format!("Failed to write app-config.json content: {}", e))?;
    }

    let mut library_names = Vec::new();
    for lib in &selected {
        let db_path = get_library_db_path_from_config(&config, &lib.id)?;
        let path = Path::new(&db_path);
        if !path.exists() {
            continue;
        }

        let mut db_content = Vec::new();
        fs::File::open(path)
            .map_err(|e| format!("Failed to read database '{}': {}", lib.name, e))?
            .read_to_end(&mut db_content)
            .map_err(|e| format!("Failed to read database '{}': {}", lib.name, e))?;

        let safe_name = sanitize_filename(&lib.name);
        let zip_path = format!("{}.db", safe_name);

        let options =
            FileOptions::<'_, ()>::default().compression_method(zip::CompressionMethod::Deflated);
        zip.start_file(&zip_path, options)
            .map_err(|e| format!("Failed to write {} to zip: {}", zip_path, e))?;
        zip.write_all(&db_content)
            .map_err(|e| format!("Failed to write {} content: {}", zip_path, e))?;

        library_names.push(lib.name.clone());
    }

    let file = zip
        .finish()
        .map_err(|e| format!("Failed to finalize backup zip: {}", e))?;
    let final_size = file.metadata().map(|m| m.len() as i64).unwrap_or(0);

    Ok(BackupResult {
        file_path: dest_path.to_string(),
        file_size: final_size,
        library_count: library_names.len(),
        library_names,
    })
}

pub fn parse_backup_file(path: &str) -> Result<BackupMetaData, String> {
    let file = fs::File::open(path).map_err(|e| format!("Failed to open backup file: {}", e))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Failed to read backup zip: {}", e))?;

    let info_index = archive
        .index_for_name("backup-info.json")
        .ok_or_else(|| "Invalid backup file: missing backup-info.json".to_string())?;
    let mut info_file = archive
        .by_index(info_index)
        .map_err(|e| format!("Failed to read backup-info.json: {}", e))?;
    let mut info_content = String::new();
    info_file
        .read_to_string(&mut info_content)
        .map_err(|e| format!("Failed to read backup-info.json: {}", e))?;

    let info: BackupMetaData = serde_json::from_str(&info_content)
        .map_err(|e| format!("Failed to parse backup-info.json: {}", e))?;

    Ok(info)
}

pub fn restore_databases(
    backup_path: &str,
    selections: &[RestoreSelection],
) -> Result<RestoreResult, String> {
    let _migration_guard = DbMigrationGuard::acquire()?;
    let config = t_config::load_app_config()?;

    let file =
        fs::File::open(backup_path).map_err(|e| format!("Failed to open backup file: {}", e))?;
    let mut archive =
        ZipArchive::new(file).map_err(|e| format!("Failed to read backup zip: {}", e))?;

    let mut db_entries: std::collections::HashMap<String, Vec<u8>> =
        std::collections::HashMap::new();
    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed to read zip entry: {}", e))?;
        let entry_name = entry.name().to_string();
        if !entry_name.ends_with(".db") {
            continue;
        }
        let lib_name = entry_name.trim_end_matches(".db").to_string();
        let mut content = Vec::new();
        entry
            .read_to_end(&mut content)
            .map_err(|e| format!("Failed to read zip entry '{}': {}", entry_name, e))?;
        db_entries.insert(lib_name, content);
    }

    let mut restored_names = Vec::new();
    let mut restored_libraries = Vec::new();
    let mut existing_names: std::collections::HashSet<String> =
        config.libraries.iter().map(|l| l.name.clone()).collect();

    for selection in selections {
        let zip_lib_name = sanitize_filename(&selection.library_name);
        let Some(db_content) = db_entries.remove(&zip_lib_name) else {
            continue;
        };

        let final_lib_name = if selection.should_rename {
            resolve_unique_name(&selection.library_name, &existing_names)
        } else {
            selection.library_name.clone()
        };

        let lib_id = Uuid::new_v4().to_string();
        let now = chrono::Utc::now().timestamp();
        let new_lib = Library {
            id: lib_id.clone(),
            name: final_lib_name.clone(),
            created_at: now,
            state: LibraryState::default(),
            hidden: false,
        };

        let db_path = get_library_db_path_from_config(&config, &lib_id)?;
        let db_path_obj = Path::new(&db_path);
        if let Some(parent) = db_path_obj.parent() {
            fs::create_dir_all(parent)
                .map_err(|e| format!("Failed to create directory for library: {}", e))?;
        }
        fs::write(db_path_obj, &db_content).map_err(|e| {
            format!(
                "Failed to write database file for '{}': {}",
                final_lib_name, e
            )
        })?;

        restored_libraries.push(new_lib);
        existing_names.insert(final_lib_name.clone());
        restored_names.push(final_lib_name);
    }

    t_config::update_app_config(|config| {
        config.libraries.extend(restored_libraries);
        Ok(())
    })?;
    Ok(RestoreResult {
        restored_count: restored_names.len(),
        restored_names,
    })
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == ' ' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect::<String>()
        .trim()
        .to_string()
}

fn resolve_unique_name(name: &str, existing: &std::collections::HashSet<String>) -> String {
    if !existing.contains(name) {
        return name.to_string();
    }
    for i in 1..=999 {
        let candidate = format!("{} ({})", name, i);
        if !existing.contains(&candidate) {
            return candidate;
        }
    }
    format!("{} ({})", name, rand::random::<u16>())
}

// ============================================================================
// Official Lap library import
// ============================================================================

const OFFICIAL_LAP_IDENTIFIER: &str = "com.julyx10.lap";
const MAX_SUPPORTED_SCHEMA_VERSION: i64 = 28;
const OFFICIAL_LAP_RUNNING_ERROR: &str =
    "Official Lap is running. Quit official Lap before importing its library.";

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialLapLibraryInfo {
    pub id: String,
    pub name: String,
    pub db_file_size: i64,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialLapImportInfo {
    pub running: bool,
    pub source_dir: Option<String>,
    pub libraries: Vec<OfficialLapLibraryInfo>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OfficialLapImportResult {
    pub imported_count: usize,
    pub imported_names: Vec<String>,
    pub cache_files_copied: u64,
    pub cache_warnings: Vec<String>,
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
struct OfficialAppConfig {
    #[serde(default)]
    db_storage_dir: Option<String>,
    #[serde(default)]
    thumbnail_cache_dir: Option<String>,
    #[serde(default)]
    libraries: Vec<OfficialLibraryEntry>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
struct OfficialLibraryEntry {
    id: String,
    name: String,
}

struct OfficialLapLibrary {
    id: String,
    name: String,
    db_path: PathBuf,
    db_file_size: i64,
}

struct OfficialLapSource {
    data_dir: PathBuf,
    cache_dir: PathBuf,
    config: OfficialAppConfig,
    libraries: Vec<OfficialLapLibrary>,
}

fn official_lap_storage_roots() -> Result<Vec<(PathBuf, PathBuf)>, String> {
    let data_root = dirs::data_local_dir()
        .ok_or_else(|| "Failed to locate the local AppData directory".to_string())?;
    let cache_root =
        dirs::cache_dir().ok_or_else(|| "Failed to locate the local cache directory".to_string())?;
    Ok(vec![
        (
            data_root.join(OFFICIAL_LAP_IDENTIFIER),
            cache_root.join(OFFICIAL_LAP_IDENTIFIER),
        ),
        (
            data_root.join(format!("{}.debug", OFFICIAL_LAP_IDENTIFIER)),
            cache_root.join(format!("{}.debug", OFFICIAL_LAP_IDENTIFIER)),
        ),
    ])
}

fn valid_official_library_id(id: &str) -> bool {
    !id.is_empty()
        && !id.contains('/')
        && !id.contains('\\')
        && id != "."
        && id != ".."
        && !id.contains("..")
}

fn resolve_official_libraries(
    data_dir: &Path,
    config: &OfficialAppConfig,
) -> Vec<OfficialLapLibrary> {
    let mut entries = config.libraries.clone();
    if entries.is_empty() {
        let libraries_dir = data_dir.join("libraries");
        if let Ok(read_dir) = fs::read_dir(&libraries_dir) {
            for entry in read_dir.flatten() {
                let path = entry.path();
                if path.extension().and_then(|ext| ext.to_str()) != Some("db") {
                    continue;
                }
                if let Some(stem) = path.file_stem().and_then(|name| name.to_str())
                    && valid_official_library_id(stem)
                {
                    entries.push(OfficialLibraryEntry {
                        id: stem.to_string(),
                        name: stem.to_string(),
                    });
                }
            }
        }
        entries.sort_by_cached_key(|entry| entry.name.to_lowercase());
    }

    let db_dir = config
        .db_storage_dir
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| data_dir.join("libraries"));

    entries
        .into_iter()
        .filter(|entry| valid_official_library_id(&entry.id))
        .filter_map(|entry| {
            let db_path = db_dir.join(format!("{}.db", entry.id));
            let metadata = fs::metadata(&db_path).ok()?;
            if !metadata.is_file() {
                return None;
            }
            Some(OfficialLapLibrary {
                id: entry.id,
                name: entry.name,
                db_path,
                db_file_size: metadata.len() as i64,
            })
        })
        .collect()
}

fn load_official_lap_source() -> Result<Option<OfficialLapSource>, String> {
    let Some((data_dir, cache_dir)) = official_lap_storage_roots()?
        .into_iter()
        .find(|(data_dir, _)| data_dir.is_dir())
    else {
        return Ok(None);
    };

    let config_path = data_dir.join("app-config.json");
    let config = if config_path.is_file() {
        let content = fs::read_to_string(&config_path)
            .map_err(|e| format!("Failed to read official Lap config: {}", e))?;
        serde_json::from_str(&content)
            .map_err(|e| format!("Failed to parse official Lap config: {}", e))?
    } else {
        OfficialAppConfig::default()
    };
    let libraries = resolve_official_libraries(&data_dir, &config);
    Ok(Some(OfficialLapSource {
        data_dir,
        cache_dir,
        config,
        libraries,
    }))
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
        return Err(format!(
            "Failed to inspect running processes: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut processes = Vec::new();
    for line in text.lines() {
        let mut fields = line.split(',');
        let name = fields.next().unwrap_or("").trim().trim_matches('"');
        let Some(pid) = fields
            .next()
            .and_then(|value| value.trim().trim_matches('"').parse::<u32>().ok())
        else {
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

/// Return whether an official Lap process is currently running.
pub fn is_official_lap_running() -> Result<bool, String> {
    let self_pid = std::process::id();
    Ok(list_processes()?
        .into_iter()
        .any(|(pid, comm)| official_lap_process_matches(pid, &comm, self_pid)))
}

pub fn get_official_lap_import_info() -> Result<OfficialLapImportInfo, String> {
    let running = is_official_lap_running()?;
    let source = load_official_lap_source()?;
    let (source_dir, libraries) = match source {
        Some(source) => (
            Some(source.data_dir.to_string_lossy().into_owned()),
            source
                .libraries
                .into_iter()
                .map(|library| OfficialLapLibraryInfo {
                    id: library.id,
                    name: library.name,
                    db_file_size: library.db_file_size,
                })
                .collect(),
        ),
        None => (None, Vec::new()),
    };
    Ok(OfficialLapImportInfo {
        running,
        source_dir,
        libraries,
    })
}

fn snapshot_official_library_db(source: &Path, dest: &Path) -> Result<i64, String> {
    let source_conn = rusqlite::Connection::open_with_flags(
        source,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| {
        format!(
            "Failed to open official Lap database '{}' read-only: {}",
            source.display(),
            e
        )
    })?;
    let version: i64 = source_conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("Failed to read official database schema version: {}", e))?;
    if version > MAX_SUPPORTED_SCHEMA_VERSION {
        return Err(format!(
            "Official Lap database schema {} is newer than this build supports ({})",
            version, MAX_SUPPORTED_SCHEMA_VERSION
        ));
    }

    let mut dest_conn = rusqlite::Connection::open(dest)
        .map_err(|e| format!("Failed to create staged database '{}': {}", dest.display(), e))?;
    {
        let backup = rusqlite::backup::Backup::new(&source_conn, &mut dest_conn)
            .map_err(|e| format!("Failed to start SQLite snapshot: {}", e))?;
        backup
            .run_to_completion(256, Duration::from_millis(0), None)
            .map_err(|e| format!("Failed to snapshot official Lap database: {}", e))?;
    }
    drop(dest_conn);

    let staged_conn = rusqlite::Connection::open_with_flags(
        dest,
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .map_err(|e| format!("Failed to verify staged database: {}", e))?;
    let staged_version: i64 = staged_conn
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .map_err(|e| format!("Failed to verify staged database schema: {}", e))?;
    if staged_version != version {
        return Err("Staged database schema version changed during snapshot".to_string());
    }
    Ok(version)
}

fn copy_cache_dir_merge(
    source: &Path,
    dest: &Path,
    skip_top_level_motion: bool,
    copied: &mut u64,
) -> Result<(), String> {
    if !source.exists() {
        return Ok(());
    }
    copy_cache_dir_recursive(source, dest, skip_top_level_motion, true, copied)
}

fn copy_cache_dir_recursive(
    source: &Path,
    dest: &Path,
    skip_top_level_motion: bool,
    is_top_level: bool,
    copied: &mut u64,
) -> Result<(), String> {
    fs::create_dir_all(dest)
        .map_err(|e| format!("Failed to create cache directory '{}': {}", dest.display(), e))?;
    let entries = fs::read_dir(source)
        .map_err(|e| format!("Failed to read cache directory '{}': {}", source.display(), e))?;
    for entry in entries {
        let entry = entry
            .map_err(|e| format!("Failed to inspect cache directory '{}': {}", source.display(), e))?;
        let name = entry.file_name();
        if is_top_level && skip_top_level_motion && name == "motion" {
            continue;
        }
        let file_type = entry
            .file_type()
            .map_err(|e| format!("Failed to inspect cache entry '{}': {}", entry.path().display(), e))?;
        let destination = dest.join(&name);
        if file_type.is_dir() {
            copy_cache_dir_recursive(&entry.path(), &destination, false, false, copied)?;
        } else if file_type.is_file() {
            if destination.exists() {
                continue;
            }
            fs::copy(entry.path(), &destination).map_err(|e| {
                format!(
                    "Failed to copy cache file '{}' to '{}': {}",
                    entry.path().display(),
                    destination.display(),
                    e
                )
            })?;
            *copied += 1;
        }
    }
    Ok(())
}

fn paths_refer_to_same_dir(a: &Path, b: &Path) -> bool {
    match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

fn official_thumbnail_cache_root(source: &OfficialLapSource) -> PathBuf {
    source
        .config
        .thumbnail_cache_dir
        .as_deref()
        .map(PathBuf::from)
        .unwrap_or_else(|| source.cache_dir.clone())
}

fn remove_file_best_effort(path: &Path) {
    let _ = fs::remove_file(path);
}

fn remove_dir_best_effort(path: &Path) {
    let _ = fs::remove_dir_all(path);
}

fn remove_library_files_best_effort(
    dest_db_dir: &Path,
    dest_thumb_root: Option<&Path>,
    dest_app_cache_dir: &Path,
    library_ids: &[String],
) {
    for library_id in library_ids {
        for suffix in [".db", ".db-wal", ".db-shm"] {
            remove_file_best_effort(&dest_db_dir.join(format!("{}{}", library_id, suffix)));
        }
        if let Some(root) = dest_thumb_root {
            remove_dir_best_effort(&root.join(library_id));
        }
        remove_dir_best_effort(&dest_app_cache_dir.join(library_id));
    }
}

fn import_official_lap_libraries_impl(
    source: &OfficialLapSource,
    library_ids: &[String],
    dest_db_dir: &Path,
    dest_thumb_root: Option<&Path>,
    dest_app_cache_dir: &Path,
    existing_names: &HashSet<String>,
    is_running: impl Fn() -> Result<bool, String>,
) -> Result<(Vec<Library>, OfficialLapImportResult), String> {
    if library_ids.is_empty() {
        return Err("No libraries selected for import.".to_string());
    }
    if is_running()? {
        return Err(OFFICIAL_LAP_RUNNING_ERROR.to_string());
    }

    let mut selected: Vec<&OfficialLapLibrary> = Vec::with_capacity(library_ids.len());
    for library_id in library_ids {
        let Some(library) = source.libraries.iter().find(|library| library.id == *library_id) else {
            return Err(format!(
                "Official Lap library '{}' is no longer available.",
                library_id
            ));
        };
        selected.push(library);
    }

    fs::create_dir_all(dest_db_dir)
        .map_err(|e| format!("Failed to create database directory: {}", e))?;

    let mut names = existing_names.clone();
    let mut staged: Vec<(Library, String, PathBuf)> = Vec::with_capacity(selected.len());
    let mut stage_paths: Vec<PathBuf> = Vec::with_capacity(selected.len());

    for library in &selected {
        if !valid_official_library_id(&library.id) {
            return Err(format!("Invalid official Lap library id '{}'.", library.id));
        }
        let new_id = Uuid::new_v4().to_string();
        let name = resolve_unique_name(&library.name, &names);
        names.insert(name.clone());
        let staged_path = dest_db_dir.join(format!(".{}.tmp", new_id));
        stage_paths.push(staged_path.clone());
        if let Err(error) = snapshot_official_library_db(&library.db_path, &staged_path) {
            for path in &stage_paths {
                remove_file_best_effort(path);
            }
            return Err(error);
        }
        let now = chrono::Utc::now().timestamp();
        let new_library = Library {
            id: new_id,
            name,
            created_at: now,
            state: LibraryState::default(),
            hidden: false,
        };
        staged.push((new_library, library.id.clone(), staged_path));
    }

    let mut cache_files_copied = 0u64;
    let mut cache_warnings = Vec::new();
    let source_thumb_root = official_thumbnail_cache_root(source);
    let source_app_cache = &source.cache_dir;

    for (new_library, old_id, _) in &staged {
        match dest_thumb_root {
            Some(root) => {
                if let Err(error) = copy_cache_dir_merge(
                    &source_thumb_root.join(old_id),
                    &root.join(&new_library.id),
                    true,
                    &mut cache_files_copied,
                ) {
                    cache_warnings.push(error);
                }
            }
            None => {
                cache_warnings.push(
                    "Thumbnail cache unavailable; thumbnails will regenerate.".to_string(),
                );
            }
        }

        if let Err(error) = copy_cache_dir_merge(
            &source_app_cache.join(old_id).join("motion"),
            &dest_app_cache_dir.join(&new_library.id).join("motion"),
            false,
            &mut cache_files_copied,
        ) {
            cache_warnings.push(error);
        }
    }

    if !paths_refer_to_same_dir(source_app_cache, dest_app_cache_dir) {
        for relative in ["raw-previews", "video_cache"] {
            if let Err(error) = copy_cache_dir_merge(
                &source_app_cache.join(relative),
                &dest_app_cache_dir.join(relative),
                false,
                &mut cache_files_copied,
            ) {
                cache_warnings.push(error);
            }
        }
    }

    let still_running = match is_running() {
        Ok(running) => running,
        Err(error) => {
            for path in &stage_paths {
                remove_file_best_effort(path);
            }
            let new_ids: Vec<String> = staged
                .iter()
                .map(|(library, _, _)| library.id.clone())
                .collect();
            remove_library_files_best_effort(
                dest_db_dir,
                dest_thumb_root,
                dest_app_cache_dir,
                &new_ids,
            );
            return Err(error);
        }
    };
    if still_running {
        for path in &stage_paths {
            remove_file_best_effort(path);
        }
        let new_ids: Vec<String> = staged
            .iter()
            .map(|(library, _, _)| library.id.clone())
            .collect();
        remove_library_files_best_effort(
            dest_db_dir,
            dest_thumb_root,
            dest_app_cache_dir,
            &new_ids,
        );
        return Err(OFFICIAL_LAP_RUNNING_ERROR.to_string());
    }

    let mut new_libraries = Vec::with_capacity(staged.len());
    for (new_library, _, staged_path) in staged {
        let final_path = dest_db_dir.join(format!("{}.db", new_library.id));
        if let Err(error) = fs::rename(&staged_path, &final_path) {
            remove_file_best_effort(&staged_path);
            let mut ids: Vec<String> = new_libraries
                .iter()
                .map(|library: &Library| library.id.clone())
                .collect();
            ids.push(new_library.id.clone());
            remove_library_files_best_effort(
                dest_db_dir,
                dest_thumb_root,
                dest_app_cache_dir,
                &ids,
            );
            return Err(format!(
                "Failed to install imported database '{}': {}",
                final_path.display(),
                error
            ));
        }
        new_libraries.push(new_library);
    }

    let result = OfficialLapImportResult {
        imported_count: new_libraries.len(),
        imported_names: new_libraries
            .iter()
            .map(|library| library.name.clone())
            .collect(),
        cache_files_copied,
        cache_warnings,
    };

    Ok((new_libraries, result))
}

pub fn import_official_lap_libraries(
    library_ids: &[String],
) -> Result<OfficialLapImportResult, String> {
    if library_ids.is_empty() {
        return Err("No libraries selected for import.".to_string());
    }
    let _migration_guard = DbMigrationGuard::acquire()?;
    let Some(source) = load_official_lap_source()? else {
        return Err("No official Lap library was found.".to_string());
    };
    let config = t_config::load_app_config()?;
    let dest_db_dir = get_db_storage_dir_from_config(&config)?;
    let dest_app_cache_dir = t_config::get_app_cache_dir()?;
    let cache_access = t_cache_storage::access();
    let (dest_thumb_root, mut cache_warnings) = match &cache_access {
        Ok(_) => match t_cache_storage::root() {
            Ok(root) => (Some(root), Vec::new()),
            Err(error) => (
                None,
                vec![format!("Thumbnail cache unavailable: {}", error)],
            ),
        },
        Err(error) => (
            None,
            vec![format!("Thumbnail cache unavailable: {}", error)],
        ),
    };

    let existing_names: HashSet<String> = config.libraries.iter().map(|library| library.name.clone()).collect();
    let (new_libraries, mut result) = import_official_lap_libraries_impl(
        &source,
        library_ids,
        &dest_db_dir,
        dest_thumb_root.as_deref(),
        &dest_app_cache_dir,
        &existing_names,
        is_official_lap_running,
    )?;

    let new_ids: Vec<String> = new_libraries
        .iter()
        .map(|library| library.id.clone())
        .collect();
    if let Err(error) = t_config::update_app_config(|config| {
        config.libraries.extend(new_libraries);
        Ok(())
    }) {
        remove_library_files_best_effort(
            &dest_db_dir,
            dest_thumb_root.as_deref(),
            &dest_app_cache_dir,
            &new_ids,
        );
        return Err(error);
    }

    result.cache_warnings.splice(0..0, cache_warnings.drain(..));
    Ok(result)
}

#[cfg(test)]
mod migration_tests {
    use super::*;

    struct TestDir(PathBuf);
    impl TestDir {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("lap-storage-test-{}", Uuid::new_v4()));
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn migration_waits_for_connections_and_reopens_admission() {
        let lease = DbConnectionLease::acquire().unwrap();
        let (ready_tx, ready_rx) = std::sync::mpsc::channel();
        let (finish_tx, finish_rx) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let _guard = DbMigrationGuard::acquire().unwrap();
            ready_tx.send(()).unwrap();
            finish_rx.recv().unwrap();
        });
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        while !is_db_migration_in_progress() {
            assert!(std::time::Instant::now() < deadline);
            std::thread::yield_now();
        }
        assert!(DbConnectionLease::acquire().is_err());
        assert!(ready_rx.recv_timeout(Duration::from_millis(50)).is_err());
        drop(lease);
        ready_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(DbConnectionLease::acquire().is_err());
        finish_tx.send(()).unwrap();
        worker.join().unwrap();
        let lease = DbConnectionLease::acquire().unwrap();
        // A timed-out migration must also reopen admission without touching storage.
        assert!(DbMigrationGuard::acquire().is_err());
        assert!(!is_db_migration_in_progress());
        drop(lease);
        assert!(DbConnectionLease::acquire().is_ok());
    }

    #[test]
    fn checkpoint_rejects_busy_database_then_copies_committed_data() {
        let source_dir = TestDir::new();
        let target_dir = TestDir::new();
        let source = source_dir.0.join("default.db");
        let writer = rusqlite::Connection::open(&source).unwrap();
        writer
            .execute_batch(
                "PRAGMA journal_mode=WAL; CREATE TABLE test(value); INSERT INTO test VALUES (1);",
            )
            .unwrap();
        let reader = rusqlite::Connection::open(&source).unwrap();
        reader.execute_batch("BEGIN; SELECT * FROM test;").unwrap();
        writer.execute("INSERT INTO test VALUES (2)", []).unwrap();
        assert!(checkpoint_db(&source).is_err());
        reader.execute_batch("ROLLBACK").unwrap();
        checkpoint_db(&source).unwrap();
        fs::write(target_dir.0.join("default.db-wal"), "stale").unwrap();
        copy_library_database(&source, &target_dir.0, "default").unwrap();
        assert!(source.exists());
        assert!(!target_dir.0.join("default.db-wal").exists());
        let copy = rusqlite::Connection::open(target_dir.0.join("default.db")).unwrap();
        assert_eq!(
            copy.query_row("SELECT COUNT(*) FROM test", [], |row| row.get::<_, i64>(0))
                .unwrap(),
            2
        );
    }

    #[test]
    fn copy_failure_keeps_source_and_cleanup_failure_is_reported() {
        let source_dir = TestDir::new();
        let target_dir = TestDir::new();
        let source = source_dir.0.join("default.db");
        fs::write(&source, "source data").unwrap();
        // A metadata error (a file used as a directory) must not mean "missing".
        assert!(checkpoint_db(&source.join("default.db")).is_err());
        fs::create_dir(target_dir.0.join("default.db-wal")).unwrap();
        assert!(copy_library_database(&source, &target_dir.0, "default").is_err());
        assert_eq!(fs::read_to_string(&source).unwrap(), "source data");
        assert_eq!(fs::read_dir(&target_dir.0).unwrap().count(), 1);
        let libraries = AppConfig::default().libraries;
        let warnings = cleanup_old_databases(&target_dir.0, &libraries);
        assert_eq!(warnings.len(), 1);
        assert!(warnings[0].contains("default.db-wal"));
        assert!(cleanup_old_databases(&source_dir.0, &libraries).is_empty());
        assert!(!source.exists());
    }

    fn make_official_library(root: &Path) -> (OfficialLapSource, PathBuf) {
        let db_path = root.join("official.db");
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA user_version=24;
             CREATE TABLE afiles(id INTEGER PRIMARY KEY, name TEXT);
             INSERT INTO afiles VALUES(1, 'original');",
        )
        .unwrap();
        drop(conn);
        let source = OfficialLapSource {
            data_dir: root.to_path_buf(),
            cache_dir: root.join("cache"),
            config: OfficialAppConfig::default(),
            libraries: vec![OfficialLapLibrary {
                id: "default".to_string(),
                name: "Default Library".to_string(),
                db_path: db_path.clone(),
                db_file_size: fs::metadata(&db_path).unwrap().len() as i64,
            }],
        };
        (source, db_path)
    }

    fn write_test_file(path: &Path, content: &[u8]) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, content).unwrap();
    }

    #[test]
    fn official_lap_process_matching_ignores_fork_and_self() {
        assert!(official_lap_process_matches(10, "Lap", 1));
        assert!(official_lap_process_matches(
            10,
            "/Applications/Lap.app/Contents/MacOS/Lap",
            1
        ));
        assert!(official_lap_process_matches(10, "lap.exe", 1));
        assert!(!official_lap_process_matches(10, "Lap", 10));
        assert!(!official_lap_process_matches(10, "lap-rune", 1));
        assert!(!official_lap_process_matches(
            10,
            "/Volumes/disk/lap-rune/src-tauri/target/debug/Lap",
            1
        ));
        assert!(!official_lap_process_matches(10, "Lap Rune", 1));
        assert!(!official_lap_process_matches(10, "LapHelper", 1));
    }

    #[test]
    fn official_import_snapshots_database_and_copies_matching_cache() {
        let source_dir = TestDir::new();
        let dest_db_dir = TestDir::new();
        let dest_thumb_dir = TestDir::new();
        let dest_app_cache_dir = TestDir::new();
        let (source, source_db) = make_official_library(&source_dir.0);

        write_test_file(
            &source.cache_dir.join("default/3/ab/abcdef.jpg"),
            b"thumbnail",
        );
        write_test_file(
            &source.cache_dir.join("default/motion/1-2-3-0.mp4"),
            b"motion",
        );
        write_test_file(&source.cache_dir.join("raw-previews/raw-key"), b"raw");
        write_test_file(&source.cache_dir.join("video_cache/video-key"), b"video");
        let source_db_before = fs::read(&source_db).unwrap();

        let existing_names: HashSet<String> =
            ["Default Library".to_string()].into_iter().collect();
        let (new_libraries, result) = import_official_lap_libraries_impl(
            &source,
            &["default".to_string()],
            &dest_db_dir.0,
            Some(&dest_thumb_dir.0),
            &dest_app_cache_dir.0,
            &existing_names,
            || Ok(false),
        )
        .unwrap();

        assert_eq!(result.imported_count, 1);
        assert_eq!(result.imported_names, vec!["Default Library (1)".to_string()]);
        assert_eq!(result.cache_files_copied, 4);
        assert!(result.cache_warnings.is_empty());
        assert_eq!(new_libraries.len(), 1);
        let new_id = &new_libraries[0].id;
        assert_ne!(new_id, "default");

        let imported = rusqlite::Connection::open(dest_db_dir.0.join(format!("{}.db", new_id))).unwrap();
        assert_eq!(
            imported
                .query_row("SELECT name FROM afiles WHERE id=1", [], |row| row.get::<_, String>(0))
                .unwrap(),
            "original"
        );
        assert_eq!(
            fs::read(dest_thumb_dir.0.join(new_id).join("3/ab/abcdef.jpg")).unwrap(),
            b"thumbnail"
        );
        assert_eq!(
            fs::read(dest_app_cache_dir.0.join(new_id).join("motion/1-2-3-0.mp4")).unwrap(),
            b"motion"
        );
        assert_eq!(
            fs::read(dest_app_cache_dir.0.join("raw-previews/raw-key")).unwrap(),
            b"raw"
        );
        assert_eq!(
            fs::read(dest_app_cache_dir.0.join("video_cache/video-key")).unwrap(),
            b"video"
        );
        assert_eq!(fs::read(&source_db).unwrap(), source_db_before);
    }

    #[test]
    fn official_import_aborts_if_official_lap_starts_during_import() {
        let source_dir = TestDir::new();
        let dest_db_dir = TestDir::new();
        let dest_thumb_dir = TestDir::new();
        let dest_app_cache_dir = TestDir::new();
        let (source, _) = make_official_library(&source_dir.0);
        let checks = std::cell::Cell::new(0);
        let result = import_official_lap_libraries_impl(
            &source,
            &["default".to_string()],
            &dest_db_dir.0,
            Some(&dest_thumb_dir.0),
            &dest_app_cache_dir.0,
            &HashSet::new(),
            || {
                checks.set(checks.get() + 1);
                Ok(checks.get() > 1)
            },
        );
        assert!(result.unwrap_err().contains("Official Lap is running"));
        assert_eq!(fs::read_dir(&dest_db_dir.0).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&dest_thumb_dir.0).unwrap().count(), 0);
        assert_eq!(fs::read_dir(&dest_app_cache_dir.0).unwrap().count(), 0);
    }

    #[test]
    fn official_import_rejects_newer_schema() {
        let source_dir = TestDir::new();
        let dest_db_dir = TestDir::new();
        let (source, db_path) = make_official_library(&source_dir.0);
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch("PRAGMA user_version=29;").unwrap();
        drop(conn);
        let error = import_official_lap_libraries_impl(
            &source,
            &["default".to_string()],
            &dest_db_dir.0,
            None,
            &dest_db_dir.0.join("cache"),
            &HashSet::new(),
            || Ok(false),
        )
        .unwrap_err();
        assert!(error.contains("newer than this build supports"));
        assert_eq!(fs::read_dir(&dest_db_dir.0).unwrap().count(), 0);
    }
}
