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
| `get_official_lap_import_info` | `LapService::get_official_lap_import_info()` | mapped |
| `import_official_lap_libraries` | `LapService::import_official_lap_libraries(ids)` | mapped |
| indexing / import-organize / album relink / face / similar / dedup / thumbnail-migration / model-download jobs | `CancellationToken` + future `JobHandle` | follow-up: wrap each job's existing cancel flag |
| `get_all_albums`, `get_query_*`, counts, tags, persons, gps points | read-query service methods | follow-up: DB read layer (no schema change) |
| thumbs, metadata, video, `t_http`/`t_protocol` | media/probe service + resource resolver | follow-up |
| dialogs/fs/shell/window/menu/drag | platform bridge traits per shell | follow-up: Tauri adapter now, Rune bridge later |

## Boundaries

- `src-tauri/src/service.rs` is UI-agnostic (no `tauri::*` types). The Tauri
  command layer is an adapter; the Rune shell will call the same service.
- No database or config schema changes in R1. Existing Lap data
  (`user_version` 28 on main, 24 in official 0.4.1) keeps migrating through
  the current `PRAGMA user_version` path.
- Next slices: (1) extract `lap-core` crate when the service surface covers
  storage + read queries; (2) job handles for indexing/import/thumbnail
  migration; (3) Rune bridge proof: one read query + one cancellable job.
