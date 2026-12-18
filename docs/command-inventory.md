# Rune bridge command inventory (verified from source, no fabricated rows)

Source: `crates/lap-rune-bridge/src/main.rs` CLI parser + wired calls.
Rows below are flags/seams actually present and exercised in this repo;
unknown Lap Tauri commands are not invented here.

| Bridge flag / UI key | Backend seam | Evidence |
|---|---|---|
| UI keys `open-library`, `library-switch`, `open-relink`, `relink-preview`, `relink-confirm`, `open-models`, `model-status`, `model-download`, `open-thumbs`, `thumbs-size`, `thumbs-clean` | AppSpec dialogs wired to LibraryStore list/selection, preview_album_relink/relink_album, ai_model_status/ai_download_model_url (env URL), thumbnail_cache_stats/clean_unused_thumbnail_cache | `relink ok id=1 updated_folders=351`, DB album1 path=/tmp/gui-relink-root; library selected id=1 name=Family path=/tmp/fam; model status present=5 missing=0 + download disabled-in-headless note; thumbs size files=1 bytes=6, clean removed_files=1 removed_bytes=6 (top-placed dialog to stay on-screen) |
| `--db`, `--thumb`, `--thumb-dir`, `--cache-root`, `--limit` | `SqliteFileQuery`/`FileQueryBackend`, thumbnail cache path | #13 gate/fixtures |
| `--map-lat/lon/zoom/pan-x/pan-y/marker/events/tile-cache-dir` | `MapViewport`, `tile_cache_path`, `cluster_tiles`, `project_markers` | marker filter proof: 3 markers/1 cluster all; 2/0 with favorites filter; missing tiles `Map offline: 9/9 tiles unavailable` |
| `--image-soak`, `--image-soak-frames`, `--workspace-media` edit/montage flags | image decode soak, `BasicEditor`, ffmpeg montage/freeform | 50MP/96MP synthetic soak, edit/montage PNG proofs |
| `--ai-embed`, `--ai-nearest`, `--ai-text`, `--ai-model`, `--ai-text-model`, `--ai-tokenizer` | `embed_image_clip`, `embed_text_clip`, `nearest_embeddings` | CLIP image/text nearest outputs (#7) |
| `--face-index`, `--face-match`, `--det-model`, `--emb-model` | `detect_faces_retinaface`, `embed_face_mobilefacenet`, `store_face`, `nearest_faces`; host `t_af_area::read_af_areas` | face fixture proofs; AF repo fixtures absent → fallback |
| `--job-ai-embed`, `--job-face-index`, `--job-cancel-after` + `job-cancel` button / `JobProgress:` | background worker thread (`jobs.rs`) computes embeddings/faces; commits via `store_file_embeddings_batch` / `store_faces_batch` all-or-nothing; poll wake 50ms | cancel audit: `done=44/100 stored=0 discarded=44 cancelled=true finished=true elapsed_ms=2223`, DB faces stays 3; running capture `done=90/100 finished=false`; debug RSS 151748608 |
| `--dedup-scan`, `--dedup-cancel-after`, `--similar-scan`, `--similar-cancel-after`, `--similar-threshold` | `scan_duplicates`, `scan_similar_images` | cancel/scan proofs (#7) |
| `--xmp-rating`, `--meta-file/rating/title/description`, `--attach-tag`, `--detach-tag` | `XmpSidecar`, `update_metadata_batch`, `TagStore` | XMP/DB/tag fixtures; typed input save proof |
| `--import-file/dest/move`, `--apply-rename`, `--db-rename`, `--rename-policy` | `import_and_organize`, `apply_batch_rename`, `FileOpsBackend` | copy/move/duplicate skip, typed rename proof |
| `--backup-to/cache-root`, `--restore-from/db-dest/thumb-dest` | `backup_library`, `restore_library` | official DB copy 76816384 bytes/15678 rows |
| `--folder-create/rename/move/delete`, `--folder-trash-dir`, `--folder-permanent` | `FolderOps`, `relocate_folder_thumbs`, `move_file_to_folder` | folder tree/DB/thumbs proofs |
| `--edit-output/rotate/hflip`, `--montage-output`, `--freeform-montage-output` | `BasicEditor.normalize_edit`, ffmpeg filters/overlays | PNG dims/pixel proofs |
| `--script`, `--tree`, `--snap`, `--bench-scroll`, `--events` | Rune headless tooling | every UI fixture script/tree/snapshot proof |
| UI keys: `nav-*`, `search-field`, `filter-control`, `sort-control`, `view-*`, `compare-toggle`, `slideshow-toggle`, `auto-advance-toggle`, `external-open`, `viewer-*`, `video-mute/volume/fullscreen`, `open-import/metadata/delete/rename/tag/move/settings`, `info-*`, `dialog-*`, `settings-xmp/updater/thumb-size` | `apply_filters`, `sqlite_sidebar_filters`, `save_ui_state`, `spawn_external_open`, dialogs wired to lap-core | tree/script proofs in #4/#5/#6/#7 |
| `--tag-list`, `--tag-for-file`, `--tag-create`, `--tag-rename`, `--tag-delete`, `--tag-apply`, `--tag-subtree`, `--tag-move`, `--tag-delete-batch`, `--tag-name` | `TagStore::{list,for_file,name,create,rename,delete,apply_to_files,subtree,move_to,delete_many}` | create family/kids; apply; rename; subtree family rows [12,14,15]; move kids->root->family changed=true; delete_batch removed=1 |
| `--query-stats`, `--query-group <file_type|rating|folder_id>`, `--query-ids` | `query_count_and_sum`, `query_group_counts`, SqliteFileQuery | official `QueryStats: count=15678 size_bytes=1020784785643`; fixture 10000/0; `QueryGroup file_type=[1:10000]`, official rating `[0:13892,1:328,2:719,3:616,4:94,5:29]`; `QueryIds count=1 first=[1]` |
| `--album-op access:<id>|preview:<id>:<root>|relink:<id>:<root>` | `album_accessibility`, `preview_album_relink`, `relink_album` | official copy: access album 1 exists=true; preview folders=351 root_exists=false; relink updated_folders=351, album+all 351 afolder paths now /tmp/relink-root prefix |
| `--library-file <tsv> --library-op list|add|edit|remove|hide|reorder` | `LibraryStore::{list,add,edit,remove,set_hidden,reorder}` | fixture: add Family id=1; add Work id=2; edit Family2; hide+reorder id=2; list `[2:Work...order=0, 1:Family2...order=1]`; remove id=1 |
| `--xmp-op import:<id>:<image>|fields:<id>:<image>|write:<id>:<image>|settings:<0|1>:<0|1>|show [--xmp-settings-file]` | `XmpSidecar::{read_fields,write_fields}`, `import_xmp_fields`, `import_xmp_rating`, `xmp_settings`, `save_xmp_settings` | fixture sidecar rating=4 -> import rating=Some(4), DB rating 4; write deterministic full XMP (lap:Favorite=1, xmp:Rating=4, xmpDM:pick=1, dc:subject tags Family/Trip & Fun escaped, dc:description Caption <roundtrip>) bytes=691 sha 06d95356… roundtrip_equal=true; fields import -> DB is_favorite=1 rating=4 culling_flag=1 comments=e_description='Caption <roundtrip>', atags Family/Trip & Fun attached; settings persisted/show |
| `--person-op list|stats|rename:<id>:<name>|delete:<id>|merge:<src>:<dst>|faces:<person>|file-faces:<file>` | `PersonStore::{list,stats,rename,delete,merge,faces_for_person,faces_for_file}` | fixture persons Alice/Bob faces 2/1: list; stats 2/3/3; rename Alicia; merge 2->1 moved=1 -> faces=3; delete -> persons 0 faces 3 assigned 0 |
| `--thumb-maint size|clean|regen[:album]|clear|folder-count:<id>|cloud:<file>` | `thumbnail_cache_stats`, `clean_unused_thumbnail_cache`, `regenerate_missing_thumbnails`, `clear_thumbnail_cache`, `folder_thumb_count`, `is_cloud_only_file` | album 906 fixture cache: size files=5 bytes=29042; folder=352 rows=3; deleted png thumb + orphan cache file + orphan athumbs row(999999) → clean removed_files=1 bytes=7 orphan_rows=1 kept=4; regen:906 regenerated=1 failed=0 file restored; clear removed_files=5 bytes=29042 size=0/0; cloud:1 Some(false) |
| `--ai-status [--model-dir]`, `--ai-install <name:src>`, `--ai-download <name:url-or-base> [--ai-base-url] [--ai-cancel-after bytes] [--ai-manifest sha256sums.txt]` | `ai_model_status`, `ai_install_model`, `ai_download_model_url` (ureq 3.3 rustls for http/https; file seam), `manifest_checksum_for_name` | default dir five models; injected local install; local http.server 19001/19002: success tokenizer 2224041 sha match; cancel-after1024 stops 8192B temp removed sentinel preserved; manifest fixture `sha256sums.txt` selected matching checksum success, bad manifest -> `sha256 mismatch … got b556ac8c…` preserving existing OLD. HTTPS compiled via rustls; no TLS/local GitHub fetch observed (honest). Lap t_ai URLs recorded #7 |
| `--drop-paths <p;p> --drop-dest DIR`, `--handle-arg <arg>`, `--paste-text <text>`, `--open-url <url>` | native arg/drag/clipboard seams (`import_and_organize`, path validation, URL validation) | fixture: `DropImport: dropped=2 accepted=1 rejected=1 imported=1 skipped=0 dest=/tmp/drop-dest`; `HandleArg kind=url host=example.com accepted=true`; `PastePath accepted=1 rejected=1`; OpenUrl accepted https (validation only, no browser launch) |
| `--video-prepare <file> [--video-cache-dir DIR]`, `--clear-video-cache DIR`, `--diagnostics [--check-access PATH]` | `prepare_video_cache` (Lap fnv_size_mtime.mp4 cache, >32KB validation, remux copy + libx264 transcode fallback), `clear_video_cache`, `probe_video_basic`, `database_health`, `path_accessibility` | /tmp/video-fixture.mp4: `VideoPrepare cache=/tmp/video-cache-test/… bytes=52995 valid=true reused=false width=320 height=240 duration_ms=3000 codec=h264`; rerun reused=true; small mp4 remux <32KB -> transcode fallback ran 10875B still rejected. `ClearVideoCache removed_files=1 removed_bytes=52995`. Diagnostics official copy quick_check=ok corrupted=false user_version=24 files=15678 bytes=76816384 package=0.1.0 target=aarch64 debug; AccessCheck motion-photo.jpg readable/writable true |
| `--dir-thumbs <src>:<out>[:size]`, `--cache-migration <src>:<dst> [--cache-migration-cancel-after N] [--cache-migration-allow-missing]`, `--cache-migration-count <dir>` | `generate_directory_thumbnails` (image + HEIC libheif / RAW libraw callback), `migrate_cache_dir`, `cache_migration_count` | DirThumbs fixture visited=5 written=5 skipped=0 (HEIC via libheif callback written; jpg/png 256px preserving subpaths `.jpg`; RAW libraw callback compiled, no RAW fixture); MigrationCount files=2 bytes=8; cancel-after-1 copied=1 cancelled=true source retained 2; full copied=2 cancelled=false source 0 target 2; overlap/symlink rejected |
| `--config-op show|resolve-db|resolve-cache|set-db:<dir>|set-cache:<dir>|clear-db|clear-cache` | shared settings JSON (`LAP_RUNE_SETTINGS_FILE`) keys db_storage_dir/thumbnail_cache_dir, atomic temp+rename; save_ui_state preserves both keys | fixture: show None/None → set-db:/tmp db=Some(/tmp) custom_db=true → set-cache:/tmp/lap-tile-cache cache=Some(...) → resolve-cache Some path; UI nav script rewrote settings retaining both config keys; clear-cache null. Other settings like view/sidebar preserved by UI save. Lap migration op registry is in-memory Mutex only (no disk persistence; cancel-after-reload N/A) |
| `--index-album <id> [--index-cancel-after N] [--cache-root DIR]` | `index_album_cached` recursive scan (afolders/afiles incremental, cancel closure, progress, metadata+hash + image/HEIC/video-poster thumbs, RAW callback) | album 905 fixture 6 media (`a.jpg,b.jpg,sub/c.png,sub/d.mp4 real MP4,exif.jpg,sub/sample.heic`): `scanned=6 added=6 folders_added=2 sidecars=1 raw_jpeg_pairs=0 thumbs_generated=6 thumbs_pending=0`; DB dims 320x240/200x120; EXIF `TestCam/ModelX/date -> taken_date=1714979289`; athumbs rows=6; thumb files `<cache>/default/905/<2>/<64hex>.jpg` 256x192 (jpg+mp4 poster), 256x154 (png), 256x171 (heic via libheif), identical a/b share hash; RAW callback uses exposed `lap_rune::t_libraw` but no real RAW fixture in repo; RAW+JPEG link column absent in Lap afiles (pair count only). |

## Full legacy command inventory

Generated table of all 243 commands from `src-tauri/src/lib.rs`
`generate_handler!`: `docs/legacy-command-inventory.md`
(`uv run python3 scripts/legacy_command_inventory.py`). Current totals:
COVERED=113, DROP=13, GAP=117. Remaining GAP classification: config/library state 14, albums/folders/collections/tags 39, query/search/group/position 23, file ops/import/external 19, people/AI/dedup/similar 11, video/thumbs/diagnostics 5, misc 11. No GAP claimed done.

## Headless safety (2026-12-19)

- `--probe` queries lap-core directly and exits without constructing Rune App/GPU/window.
- `--bench-scroll` injects `--max-duration 30` so Rune's headless host runs it offscreen; same JSON fields (`bench_frames=14`, `max_ms`, RSS).
- Tagged CLI modes without a headless tool flag require `--window`; otherwise exit 2 with guard message. Plain launch opens the window; `--window` forces interactive launch.
- One-shot early branches (`--face-index`, `--ai-embed`, etc.) exit before App; other modes with `--tree`/`--snap`/`--script` stay headless.

## Known unmapped / gaps (not fabricated)

- Full legacy Tauri command list (`src-tauri/src/lib.rs` `generate_handler!`) has
  not been converted into a complete one-to-one command→service table yet.
- Legacy `t_af_area::get_af_areas` is wrapped synchronously for bridge; real
  non-empty EXIF AF fixture absent in repo.
- Real external-open on macOS uses injected `LAP_RUNE_OPEN_PROGRAM`; default
  headless remains plan-only.
- Legacy one-shot `--face-index`/`--ai-embed` remain synchronous CLI paths; the
  in-app job path is `--job-face-index`/`--job-ai-embed` + `JobProgress`/`job-cancel`.
  ONNX inference itself is not preempted mid-call; cancellation is observed
  between per-file inferences, and cancellation discards staged rows (no partial
  DB writes).

- Real library switch (`bd502fbe` follow-up): GUI library-switch resolves LibraryStore path/library.db, reloads records + sidebar snapshot (`lap_core::sqlite_sidebar_snapshot`), persists `library_path` in settings; fixture official->bench 10000 files, restart auto-applies saved DB.
