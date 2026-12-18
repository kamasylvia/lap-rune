# R1 parity manifest (first slice)

Generated from the Tauri tree at `15b83fc6` (P0 commit). This manifest is the
starting inventory for the service-layer extraction; counts are point-in-time
and must be regenerated when handlers change.

## Counts

| Surface | Count | Source |
|---|---:|---|
| Unique Tauri handler functions | **244** | `generate_handler!` in `src-tauri/src/main.rs` (233 `t_cmds`, 3 `t_video`, 3 `t_startup`, 2 `t_drag`, 1 `t_http`, 1 `t_af_area`) |
| Frontend `invoke(...)` names | **232** | `invoke('name')` literals in `src-vite/src` |
| Frontend `listen/once(...)` event names | **99** | literals in `src-vite/src` |
| Rust `emit("name")` literals | 18 | direct literals only; many events go through `Channel`/constants |

## Mapping (first slice)

| Existing command | Service API | Status |
|---|---|---|
| `get_package_info` | `LapService::package_info(commit)` | mapped |
| `is_official_lap_running` | `LapService::is_official_lap_running()` | mapped |
| `get_official_lap_import_info` | `LapService::get_official_lap_import_info()` (returns `lap_core` DTO) | mapped |
| `import_official_lap_libraries` | `LapService::import_official_lap_libraries(ids)` (returns `lap_core` DTO) | mapped |
| `get_query_files` (POC) | `FileQueryBackend::query_files` / `LapService::query_files_page` (narrow default page) | POC mapped; full `QueryParams` parity in R2 |
| thumbnail-cache migration (POC) | `ThumbnailMigrationBackend` / `LapService::change_thumbnail_cache_blocking` | POC mapped; Tauri `Channel` routing follows |
| indexing / import-organize / album relink / face / similar / dedup / model-download jobs | `CancellationToken` + future `JobHandle` | follow-up: wrap each job's existing cancel flag |
| `get_all_albums`, other `get_query_*`, counts, tags, persons, gps points | read-query service methods | follow-up: DB read layer (no schema change) |
| thumbs, metadata, video, `t_http`/`t_protocol` | media/probe service + resource resolver | follow-up |
| dialogs/fs/shell/window/menu/drag | platform bridge traits per shell | follow-up: Tauri adapter now, Rune bridge later |

## Boundaries

- `crates/lap-core` is a standalone crate (DTOs, traits, `CancellationToken`;
  serde only, no Tauri/Rune deps). `src-tauri` depends on it by path; the
  workspace root remains `src-tauri`, so `Cargo.lock` stays in place.
- `src-tauri/src/service.rs` implements the `lap-core` traits over the `t_*`
  modules (no `tauri::*` types). The Tauri command layer is an adapter; the
  Rune shell will call the same service.
- No database or config schema changes in R1. Existing Lap data
  (`user_version` 28 on main, 24 in official 0.4.1) keeps migrating through
  the current `PRAGMA user_version` path.
- Next slices: (1) Rune bridge POC app calling `query_files` + thumbnail
  migration at the re-pinned rev; (2) job handles for indexing/import;
  (3) full `QueryParams` parity in R2 browse.
