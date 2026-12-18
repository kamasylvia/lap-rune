//! UI-agnostic service boundary for Lap.
//!
//! This module intentionally has no `tauri::*` types. Tauri commands and the
//! future Rune shell are adapters over these methods; domain logic stays in
//! the existing `t_*` modules until it is extracted into a standalone crate.

use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};

use crate::{t_storage, t_utils};

#[derive(Debug, Clone, Copy)]
pub struct LapService;

impl LapService {
    pub fn package_info(&self, git_commit_hash: &str) -> t_utils::PackageInfo {
        t_utils::PackageInfo::new(git_commit_hash)
    }

    pub fn is_official_lap_running(&self) -> Result<bool, String> {
        t_storage::is_official_lap_running()
    }

    pub fn get_official_lap_import_info(&self) -> Result<t_storage::OfficialLapImportInfo, String> {
        t_storage::get_official_lap_import_info()
    }

    pub fn import_official_lap_libraries(
        &self,
        library_ids: &[String],
    ) -> Result<t_storage::OfficialLapImportResult, String> {
        t_storage::import_official_lap_libraries(library_ids)
    }

    /// Run blocking work cooperatively: fail fast when already cancelled and
    /// re-check after the work returns so late cancellation is reported.
    #[cfg_attr(not(test), expect(
        dead_code,
        reason = "R1 first slice: job callers land in the next slice; covered by unit tests"
    ))]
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

#[derive(Debug, Clone)]
#[cfg_attr(not(test), expect(
    dead_code,
    reason = "R1 first slice: job callers land in the next slice; covered by unit tests"
))]
pub struct CancellationToken {
    cancelled: Arc<AtomicBool>,
}

impl Default for CancellationToken {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg_attr(not(test), expect(
    dead_code,
    reason = "R1 first slice: job callers land in the next slice; covered by unit tests"
))]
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;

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
