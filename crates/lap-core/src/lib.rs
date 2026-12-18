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
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FilesQuery {
    pub offset: i64,
    pub limit: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct FileRecord {
    pub id: i64,
    pub name: String,
    pub folder_id: i64,
    pub file_type: Option<i64>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub taken_date: Option<i64>,
}

/// Read-only file query backend. Implemented by the host crate over rusqlite.
pub trait FileQueryBackend {
    fn query_files(&self, query: &FilesQuery) -> Result<Vec<FileRecord>, String>;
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
                    file_type: Some(1),
                    width: Some(800),
                    height: Some(600),
                    taken_date: Some(123),
                }])
            }
        }
        let records = Fake
            .query_files(&FilesQuery {
                offset: 0,
                limit: 2,
            })
            .unwrap();
        assert_eq!(records[0].name, "a.jpg");
    }
}
