//! UI-agnostic service boundary for Lap.
//!
//! DTOs and traits come from the standalone `lap-core` crate (no Tauri/Rune
//! deps). This module implements them over the existing `t_*` modules so the
//! Tauri shell and the future Rune shell share one behavior layer. No
//! `tauri::*` types appear here.

use crate::{t_cache_storage, t_sqlite, t_storage, t_utils};

pub use lap_core::CancellationToken;

#[derive(Debug, Clone, Copy)]
pub struct LapService;

impl LapService {
    pub fn package_info(&self, git_commit_hash: &str) -> lap_core::PackageInfo {
        let info = t_utils::PackageInfo::new(git_commit_hash);
        lap_core::PackageInfo {
            name: info.name,
            version: info.version,
            commit_hash: info.commit_hash,
            description: info.description,
            authors: info.authors,
            repository: info.repository,
            license: info.license,
            homepage: info.homepage,
        }
    }

    pub fn is_official_lap_running(&self) -> Result<bool, String> {
        t_storage::is_official_lap_running()
    }

    pub fn get_official_lap_import_info(&self) -> Result<lap_core::OfficialImportInfo, String> {
        let info = t_storage::get_official_lap_import_info()?;
        Ok(lap_core::OfficialImportInfo {
            running: info.running,
            source_dir: info.source_dir,
            libraries: info
                .libraries
                .into_iter()
                .map(|library| lap_core::OfficialLibraryInfo {
                    id: library.id,
                    name: library.name,
                    db_file_size: library.db_file_size,
                })
                .collect(),
        })
    }

    pub fn import_official_lap_libraries(
        &self,
        library_ids: &[String],
    ) -> Result<lap_core::OfficialImportResult, String> {
        let result = t_storage::import_official_lap_libraries(library_ids)?;
        Ok(lap_core::OfficialImportResult {
            imported_count: result.imported_count,
            imported_names: result.imported_names,
            cache_files_copied: result.cache_files_copied,
            cache_warnings: result.cache_warnings,
        })
    }

    pub fn list_albums(&self) -> Result<Vec<lap_core::AlbumRecord>, String> {
        let albums = t_sqlite::Album::get_all_albums()
            .map_err(|e| format!("Error while getting all albums: {}", e))?;
        Ok(albums
            .into_iter()
            .map(|album| lap_core::AlbumRecord {
                id: album.id.unwrap_or(0),
                name: album.name,
                path: album.path,
                total: album.total,
            })
            .collect())
    }

    /// POC read query (R1 bridge): one page of the current library's files
    /// with default filters. Full `QueryParams` parity lands with R2 browse.
    pub fn query_files_page(
        &self,
        query: &lap_core::FilesQuery,
    ) -> Result<Vec<lap_core::FileRecord>, String> {
        let params = default_query_params();
        let files = t_sqlite::AFile::get_query_files(&params, query.offset, query.limit)
            .map_err(|e| format!("Error while getting query files: {}", e))?;
        Ok(files
            .into_iter()
            .map(|file| lap_core::FileRecord {
                id: file.id.unwrap_or(0),
                name: file.name,
                folder_id: file.folder_id,
                album_id: file.album_id,
                thumb_key: None,
                file_type: file.file_type,
                width: file.width,
                height: file.height,
                taken_date: file.taken_date,
                ..Default::default()
            })
            .collect())
    }

    pub fn thumbnail_cache_migration_count(&self) -> Result<u64, String> {
        t_cache_storage::migration_file_count().map_err(|e| e.to_string())
    }

    pub fn cancel_thumbnail_cache_migration(&self, operation_id: &str) -> Result<bool, String> {
        t_cache_storage::cancel_migration(operation_id)
    }

    /// Blocking thumbnail-cache migration with operation-id cancellation.
    /// Callers that need async execution spawn this on a blocking pool
    /// (the Tauri adapter does; the Rune bridge will do the same).
    pub fn change_thumbnail_cache_blocking(
        &self,
        request: &lap_core::ThumbnailMigrationRequest,
        operation_id: &str,
        progress: &mut dyn FnMut(lap_core::MigrationProgress),
    ) -> Result<(), String> {
        let operation =
            t_cache_storage::MigrationOperation::begin(operation_id.to_string())
                .map_err(|e| e.to_string())?;
        let _guard = {
            loop {
                operation.cancellation.check().map_err(|e| e.to_string())?;
                match crate::t_cmds::FILE_REFRESH_LIBRARY_LOCK.try_write() {
                    Ok(guard) => break guard,
                    Err(std::sync::TryLockError::WouldBlock) => {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    Err(error) => return Err(error.to_string()),
                }
            }
        };
        let dest_dir = match request.dest_dir.as_deref() {
            None => None,
            Some(path) => Some(
                path.to_str()
                    .ok_or_else(|| {
                        "thumbnail cache destination is not valid UTF-8".to_string()
                    })?
                    .to_owned(),
            ),
        };
        t_cache_storage::change(
            dest_dir,
            request.allow_missing_source,
            &operation.cancellation,
            |progress_event| {
                progress(lap_core::MigrationProgress {
                    phase: progress_event.phase.to_string(),
                    completed: progress_event.completed,
                    total: progress_event.total,
                });
            },
        )
        .map(|_| ())
        .map_err(|e| e.to_string())
    }

    /// Run blocking work cooperatively: fail fast when already cancelled and
    /// re-check after the work returns so late cancellation is reported.
    pub fn run_cancellable<T>(
        &self,
        token: &CancellationToken,
        work: impl FnOnce(&CancellationToken) -> Result<T, String>,
    ) -> Result<T, String> {
        token.check()?;
        let value = work(token)?;
        token.check()?;
        Ok(value)
    }
}

impl lap_core::AlbumQueryBackend for LapService {
    fn list_albums(&self) -> Result<Vec<lap_core::AlbumRecord>, String> {
        self.list_albums()
    }
}

impl lap_core::FileQueryBackend for LapService {
    fn query_files(&self, query: &lap_core::FilesQuery) -> Result<Vec<lap_core::FileRecord>, String> {
        self.query_files_page(query)
    }
}

impl lap_core::ThumbnailMigrationBackend for LapService {
    fn thumbnail_cache_migration_count(&self) -> Result<u64, String> {
        self.thumbnail_cache_migration_count()
    }

    fn change_thumbnail_cache(
        &self,
        request: &lap_core::ThumbnailMigrationRequest,
        operation_id: &str,
        progress: &mut dyn FnMut(lap_core::MigrationProgress),
    ) -> Result<(), String> {
        self.change_thumbnail_cache_blocking(request, operation_id, progress)
    }

    fn cancel_thumbnail_cache_migration(&self, operation_id: &str) -> Result<bool, String> {
        self.cancel_thumbnail_cache_migration(operation_id)
    }
}

fn default_query_params() -> t_sqlite::QueryParams {
    t_sqlite::QueryParams {
        browser_filters: t_sqlite::BrowserFilters::default(),
        search_file_name: String::new(),
        search_file_type: 0,
        sort_type: 0,
        sort_order: 0,
        random_seed: 0,
        search_all_subfolders: String::new(),
        search_folder: String::new(),
        start_date: 0,
        end_date: 0,
        added_since: 0,
        calendar_sort: 0,
        folder_sort: 0,
        category_sort: 0,
        make: String::new(),
        model: String::new(),
        lens_make: String::new(),
        lens_model: String::new(),
        location_cc: None,
        location_depth: 0,
        location_admin1: String::new(),
        location_name: String::new(),
        is_favorite: false,
        rating: 0,
        culling_flag: -1,
        tag_id: 0,
        tag_filter: None,
        person_id: 0,
        gps_min_lat: None,
        gps_max_lat: None,
        gps_min_lon: None,
        gps_max_lon: None,
        group_by: 0,
    }
}

#[cfg(test)]
mod tests {
    use std::cell::Cell;

    use super::*;

    #[test]
    fn run_cancellable_skips_work_when_pre_cancelled() {
        let token = CancellationToken::new();
        token.cancel();
        let ran = Cell::new(false);
        let error = LapService
            .run_cancellable(&token, |_| {
                ran.set(true);
                Ok(())
            })
            .unwrap_err();
        assert!(!ran.get());
        assert!(error.contains("cancelled"));
    }
}
