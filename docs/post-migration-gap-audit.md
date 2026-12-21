# Fresh gap audit against acceptance checkboxes (#3 #4 #5 #6 #7 #14)

Date: 2026-12-18. Code HEAD `c616d9d0` (pre-release rebuild). Labels: **DONE**
(verified in this repo with command/fixture), **LOCAL GAP** (verifiable
headlessly), **OWNER ONLY** (real window / platform / credentials).

## #3 R1 — decouple backend from Tauri

- Command/event inventory: **LOCAL GAP** (historical P0 notes; no single
  checked-in command->service matrix yet).
- Service layer compiles/tests without Tauri: **DONE** for `lap-core` (rusqlite
  backends, 5 unit tests, clippy clean); host `lap-rune` still carries legacy
  Tauri app deps.
- Existing Tauri app tests/uses same service: **OWNER/LOCAL GAP** (P0 serial
  suite 474 passed; not re-run after recent `lap-rune` module edit; legacy
  binary build not re-verified).
- Rune POC representative read + cancellable job: **DONE** (`lap-rune-bridge`
  `FileQueryBackend` + migration job; fixture proofs in #13).
- No schema break + migration documented: **DONE** (#6 schema check user_version
  24→28, official copy smoke; no schema change made).

## #4 R2 — Rune shell / library browsing

- 10k interactive brows/ memory budget: **DONE local provisional** (10k bench
  gate PASS, 14 frames max ~127ms, RSS ~151.8MB; headless intervals, not cold
  manual window; R0 budget comparison final sign-off **LOCAL GAP**).
- Album/folder/collection/smart nav + grid actions: **DONE** (album filter
  1000 proof; folder/collection/people/calendar results; smart rated>=4 2 /
  favorites 1 / location 1 fixture; grid/list, zoom/rotate, prev/next).
- Thumbnail cache/protocol from service not Tauri: **DONE** (`thumb_cache_path`
  + bridge cache path, cached tiles; no Tauri API in bridge path).
- Headless snapshots/tree/script + manual checklist: **DONE headless / OWNER
  ONLY manual** (real-window checklist in #8/#13).
- Existing Tauri app buildable reference: **LOCAL GAP** (not rebuilt after
  recent changes; `ln -s` allowed during phase).

## #5 R3 — viewer/culling/video/motion/map

- 50MP zoom/pan + 4K seek/playback budgets: **LOCAL GAP/OWNER ONLY** —
  synthetic 50MP soak p50 8.72ms and 96MP proxy p50 16.64ms measured; real
  50MP viewer pan/zoom and real 4K playback/seek in window not measured.
  No real 4K fixture tested.
- Viewer/culling/compare/histogram/autofocus parity: **PARTIAL** — histogram
  16 bins rich fixture, compare 4 panes, AF overlay parser wired (repo fixture
  has no AF tags → fallback), raters/culling? rating/favorite state only;
  EXIF AF real fixture **LOCAL GAP**.
- Live/Motion playback macOS + scope Win/Linux: **PARTIAL/OWNER ONLY** —
  motion MP4 extraction/pairing + Player surface exists; real-window AVFoundation
  playback checklist not run; Windows/Linux explicitly not covered.
- Map clusters/current filters + offline failure: **PARTIAL** — tiles,
  markers, 2×2 cluster fixture; clusters are not recomputed from current
  filter selection; offline tile failure skips silently (no visible banner);
  **LOCAL GAP** (visible offline degradation + filter-aware clusters).
- Headless viewer states/actions + manual checklist: **DONE headless / OWNER
  ONLY manual**.
- All paths use R1 service; no WebView/video.js/Leaflet: **DONE** for bridge
  media/map paths (lap-core map/thumb, Rune media surface, Tauri-free
  `lap-native` AF/RAW/HEIF/EXIF helpers; bridge Cargo graph has no
  tauri/wry/tao/webkit2gtk); legacy Vue still in repo as reference.

## #6 R4 — file ops/import/metadata/XMP/tags

- File/sidecar/group/DB/XMP sync: **DONE fixture scope** (rename+sidecar,
  delete+companion, metadata+XMP, move-to-folder, backup/restore; existing
  collision cases covered in unit tests).
- Import/organize/duplicate-skip/batch-rename; native dialogs/dragdrop: **DONE
  headless fixture / OWNER ONLY native**.
- Backup/restore + migration vs official Lap copy: **DONE** (76816384 bytes,
  15678 rows, user_version 24, duplicate conflicts explicit).
- Headless destructive/conflict dialogs + manual 3 OS: **DONE headless /
  OWNER ONLY** (macOS/Windows/Linux manual not run).
- No Tauri plugin calls in paths: **DONE** (lap-core pure rusqlite/fs/ffmpeg).

## #7 R5 — advanced tools / parity

- Headless safety: **DONE** — `--probe` direct lap-core query no App; `--bench-scroll` injects Rune `--max-duration` headless host (16 frames/0.27s offscreen, gate PASS bench 14 max 17.33ms RSS 97812480); mode guard refuses windowed runs without headless tool or `--window`; gate output no windowed `first frame took` warning.
- Tag admin slice: **DONE fixture** — `TagStore::{list,for_file,name,create,rename,delete,apply_to_files,subtree,move_to,delete_many}` + bridge flags; fixture create/apply/file/name/subtree (family rows 12,14,15)/move root↔family/delete_batch; collection/tag selection counts remain GAP.
- Advanced query basic stats: **PARTIAL** — official `count=15678 size_bytes=1020784785643`; group buckets basic file_type/rating; query ids; smart/collection query sums/grouped positions still GAP.
- Album relink/accessibility: **DONE fixture** — official copy album 1 access exists=true; preview folders=351; relink updates album + 351 afolder paths under new root. Album index scan/cancel_indexing engine still GAP.
- Library management: **PARTIAL** — file-backed `LibraryStore` add/edit/remove/hide/reorder fixture; switch/open library UI + config migration GAP.
- XMP import/settings: **PARTIAL** — sidecar rating import DB rating=4; import/auto-write settings persisted/shown; full XMP metadata import/writeback GAP.
- Person management: **DONE fixture** — PersonStore list/stats/rename/delete/merge/faces_for_person/faces_for_file; fixture Alice/Bob (2/1 faces) list, stats 2/3/3, rename Alicia, merge 2->1 moved=1 -> 3 faces/2 files, delete -> 0 persons/3 faces/0 assigned. Paging/thumbnail GAP.
- AI model status/install seam: **PARTIAL** — default five models present with observed sizes; injected local-copy install tokenizer 2224041; HTTP download/cancel not wired.
- Album index scan engine: **PARTIAL/DONE core** — `index_album_cached` inserts afolders/afiles incrementally, skips duplicates/hidden/symlinks, counts XMP sidecars + RAW/JPEG pairs, progress + cancel; extracts width/height, basic EXIF Make/Model/DateTimeOriginal -> taken_date, sidecar rating, SHA-256 content_identifier/thumb_key; generates 256px thumbnails into Lap layout `thumb_cache_path` + athumbs rows with fallback callback. Fallback wired in bridge: MP4 poster via bundled ffmpeg (first frame frame-1 scale 256), HEIC via exposed `lap_rune::t_heif::get_heif_thumbnail` (libheif), RAW via exposed `lap_rune::t_libraw::get_raw_thumbnail`. Fixture album 905 (6 media jpg/png/mp4/heic/exif): `scanned=6 added=6 folders=2 sidecars=1 raw_jpeg_pairs=0 thumbs_generated=6 thumbs_pending=0`; athumbs rows=6; thumb files 256x192 jpg/mp4, 256x154 png, 256x171 heic; EXIF taken=1714979289. Cancel-after=2 consistent. Still GAP: real RAW fixture (libraw path unexercised), full EXIF set, video source dims (poster dims measured), RAW+JPEG DB link (no column in Lap afiles; pair count only).
- Thumbnail maintenance/cloud checks: **PARTIAL/DONE fixtures** — `thumbnail_cache_stats`, `clean_unused_thumbnail_cache`, `regenerate_missing_thumbnails(album_filter)`, `clear_thumbnail_cache`, `folder_thumb_count`, `is_cloud_only_file`; bridge `--thumb-maint`. Album 906 fixture: deleted png thumb + orphan cache file + orphan athumbs row(999999) → clean removed 1 file/7B + 1 orphan row, kept 4; regen:906 regenerated=1 failed=0 missing file restored; clear removed 5 files/29042B → size 0/0; folder rows 3; cloud:1 Some(false). Regen currently image decode only (video/HEIC missing regeneration not retried); thumbnail cache location migration engine remains existing trait/unwired.
- XMP full metadata: **PARTIAL/DONE fields** — `XmpFields {favorite,rating,culling_flag,tags,description}` deterministic full sidecar write + read; `import_xmp_fields` maps to afiles.is_favorite/rating/culling_flag/comments/e_description + TagStore tags. Fixture write bytes=691 sha 06d95356… roundtrip_equal=true; import fields → DB `(1,4,1,'Caption <roundtrip>','Caption <roundtrip>')`, tags `Family`,`Trip & Fun`. Existing rating-only import retained; culling label/lightroom hierarchy/preserve unknown XMP props beyond modeled fields not implemented; title/date not XMP model fields.
- AI HTTP model download/cancel: **PARTIAL/DONE seam** — `ai_download_model_url` supports configurable http:// (and file://) base/URL; streaming chunk cancel closure; Content-Length/size + optional SHA-256 validation; atomic temp+rename; cancels/fail removes temp and preserves existing dest. Local Python HTTP server fixture: success tokenizer.json bytes=2224041 matching sha; cancel-after 1024 -> cancelled after 8192 bytes, temp removed, sentinel preserved. Lap t_ai URLs recorded in #7 (julyx10/lap-binaries models release text_model.onnx/tokenizer.json/sha256sums.txt; SHA-256 verification); no dead endpoint hardcoded, HTTPS fetch via full Lap runtime/downloader remains GAP.
- Native drag/URL/clipboard seams: **PARTIAL/DONE headless** — DropImport uses import_and_organize (fixture dropped2 accepted1 rejected1 imported1); HandleArg file/dir/url classification (URL validation only); PastePath validates pasted newline/semicolon list (accepted1 rejected1); OpenUrl scheme validation only, no browser spawn; real GUI drag/drop/IME/clipboard owner-at-machine remains.
- Video prepare/cache: **PARTIAL/DONE core** — `video_cache_name` FNV-1a path + size + mtime `.mp4` matches Lap naming; `probe_video_basic` ffprobe width/height/duration/codec; `prepare_video_cache` validates >32KB, reuses valid cache, remux copy `-c copy -movflags +faststart -f mp4` atomic temp+rename. Fixture 320x240 h264 3000ms MP4 52995B: `valid=true reused=false`, rerun `reused=true`; small d.mp4 10984B rejected below 32KB. Cancel-video/clear-video-cache/transcode fallback GAP; poster layout remains scan thumb_cache_path.
- Diagnostics/access checks: **PARTIAL/DONE** — `database_health` PRAGMA quick_check + user_version + files + bytes (official copy ok/corrupted=false/24/15678/76816384); `path_accessibility` file/dir/read/writable (motion-photo.jpg true/false/true/true); bridge `--diagnostics`, `--check-access`. Build-time/full app config/log diagnostics GAP.
- Video cancel/clear/transcode: **PARTIAL/DONE** — prepare remux fallback to libx264/aac transcode when remux fails or <=32KB; clear_video_cache fixture removed 1/52995B; small d.mp4 remux 10875B? transcode produced 10875B still rejected <32KB (fallback exercised); mid-ffmpeg cancel still only pre/post; no persistent cancel op id.
- Directory thumbnails + cache migration: **PARTIAL/DONE fixtures** — `generate_directory_thumbnails` recursive visible images 256px preserving relative .jpg; HEIC/RAW callback wired to `lap_rune::t_heif`/`t_libraw`; fixture visited5 written5 skipped0 (HEIC written via libheif; RAW callback compiled, no RAW fixture); `cache_migration_count` files2 bytes8; `migrate_cache_dir` rejects overlap/symlink, copies temp+rename then removes source, cancel-after1 copied1 cancelled=true leaves source 2; full copied2 source0 target2. Missing source allow_missing seam; config pointer/update + persistent operation registry GAP.
- HTTPS AI downloader/manifest: **PARTIAL/DONE kernel** — lap-core uses ureq 3.3 rustls for http/https (and file:// seam); `manifest_checksum_for_name` parses `<hex> [*]models/name`; bridge `--ai-manifest`. Local http manifest good tokenizer 2224041; bad checksum rejected preserving existing OLD; HTTPS compiled, no live GitHub/TLS fetch observed.
- Shared storage config + cache pointer: **PARTIAL/DONE headless** — bridge `--config-op show|resolve-db|resolve-cache|set-db:<dir>|set-cache:<dir>|clear-db|clear-cache` persists `db_storage_dir`/`thumbnail_cache_dir` in `LAP_RUNE_SETTINGS_FILE` shared with Rune UI state (`save_ui_state` preserves both keys). Fixture set-db /tmp, set-cache /tmp/lap-tile-cache, resolve-cache Some path, UI nav save retained config keys. Lap cache migration operation registry inspected: `MIGRATION` is an in-memory `Mutex` only (no disk persistence), so cancel-after-reload is N/A; record in #7/#13. Automatic cache migration config-pointer update remains GAP (config op separate).
- GUI wires for built service ops: **DONE headless** — toolbar/dialog keys for library switch (LibraryStore list/selection), album relink (preview/confirm via preview_album_relink/relink_album), AI model dialog (ai_model_status; download uses LAP_RUNE_AI_DOWNLOAD_URL or disabled note), thumbnails dialog (thumbnail_cache_stats/clean_unused_thumbnail_cache); scripts observed `relink ok id=1 updated_folders=351` and DB album1 path -> /tmp/gui-relink-root; library selected Family /tmp/fam; model present=5 missing=0; thumbs files=1 bytes=6 then clean removed 1/6. New dialogs placed top of column (offscreen bug fixed). Library selection does not yet switch DB path automatically; GUI model download requires env URL note.
- Real library switch: **DONE headless** — quick dialog library-switch resolves LibraryStore entry path -> path/library.db, reloads records via SqliteFileQuery and sidebar via lap_core::sqlite_sidebar_snapshot (RefCell db/sidebar/filter state), persists library_path in settings and startup auto-applies saved db. Fixture official copy (15678 files) -> /tmp/lap-bench-lib (10000 files): `library switched id=2 name=Bench ... files=10000`, UI `Results: 10000`, restart with saved settings shows Results 10000. Legacy dead dialog branches 8-11 removed; only quick_new_dialog remains for those.
- Multi-criteria search/filter + folder UI: **DONE headless** — SQL FileFilter combines rating/favorites/flag/date/tag/collection/album/file_ids + sort; toolbar bar filter/flag/date/tag/collection controls run DB query; fixture combined criteria `Results: 5`; album/file_ids now in SQL (fixes album subsets past LIMIT). Folder admin dialog 15 real inputs create/rename/move selected record folder; safe `/tmp` fixture folder352 Sub -> RenamedSub -> moved/RenamedSub verified DB+FS. Tag/collection rename selection from typed existing name without env ID; fixture typedTagRenamed->typedBySel, typedCollRenamed->typedCollBySel. Incident: initial mixed-path fixture renamed real official `Samples` folder; restored to Samples verified before cleanup; only /tmp fixture paths used thereafter.
- Admin dialog real text-edit forms: **DONE headless** — env-spec primary UX replaced by Rune text_input fields + buttons (album name/path create, rename selected album, two-press delete + cache cleanup; tag name create/attach selected, rename input with env tag id; collection name create, rename input with env collection id, add selected). Fixture official copy: album typed FormAlbum + /tmp/form-album -> DB id2 /tmp/form-album then typed RenamedByForm -> id2 renamed; tag typedTag -> id12 then typedTagRenamed -> id12 renamed and attached file714 link; collection typedColl -> id1 then typedCollRenamed -> id1 renamed; add selected -> (1,1). Script type events need ~2s delay before click.
- Album/tag/collection GUI admin wiring: **DONE headless** — toolbar triggers open-album-admin/open-tag-admin/open-collection-admin use quick panel dialogs 12/13/14 with single apply buttons driven by env ops (`LAP_RUNE_ALBUM_OP`, `LAP_RUNE_TAG_OP`, `LAP_RUNE_COLLECTION_OP`); album/tag/collection mutations refresh sidebar snapshot. Fixture official copy: album create GUIAlbum id3 + list; delete TempAlbum id2 with cache root `/tmp/gui-admin-cache/default/2` removed_files=1 bytes=11 dir gone; tag create guiTag id12; collection create GuiColl id1 shown sidebar Collection [1] GuiColl.
- Album thumbnail cache cleanup: **DONE** — `remove_album_cache(cache_root, library_id, album_id)` removes `<root>/<lib>/<album>` files + empty dirs; wired into CLI --album-admin delete (when --cache-root) and GUI album-apply delete; fixture removed 1 file/11B and album dir 2 gone.
- Collections management: **PARTIAL/DONE** — collection_create/rename/delete/reorder/add_files/remove_files/clear/stats/file_ids with acollections schema alignment (timestamps optional); fixture official copy: create BestShots id1; add [1,2,999999] changed2; count files2 bytes154128384; files [1,2]; rename Favorites2; remove id2 changed1; count 1/77193216; reorder [1] changed1; clear changed1; count 0/0; delete true links44->0. Smart-album definitions beyond manual membership tables not implemented (no Lap smart rule table found in schema inspected).
- Album delete semantics corrected: **DONE** — matches Lap `Album::delete_from_db` simple DELETE albums row with `PRAGMA foreign_keys=ON`; FK cascade removes afolders->afiles (official copy album1: files 15678/folders351 -> 0/0, albums row gone; disk files untouched). Previous empty-only rejection removed.
- Album admin + query position/group ids: **PARTIAL/DONE** — `--album-admin add|rename|delete|reorder` fixture official copy: add TestAlbum id2, rename album1 Renamed changed, reorder [2,1] changed2 display_order swapped, delete empty id2 true, nonempty album1 rejected 351 folders; `query_file_ids` search IMG_00001 count1 id1; `query_file_position` file1 pos0 total1; `query_group_file_ids` rating4 count94; `--ignore-saved-library` true bypass verified album Workspace vs saved bench Trip (explicit --db previously overridden when saved exists; now opt-out flag).
- Remaining GAP classification (103 by keyword inspect): config/library/state 13, albums/folders/collections/tags 27, query/search/group/position 19, file ops/import/external 19, people/AI/dedup/similar 11, video/thumbs/diagnostics 5, misc 9. New service ops not yet wired to AppSpec dialogs/buttons (relink dialog, library switch, model download trigger/status, thumb maintenance action); noted in #4/#5 checklist, not claimed.
- Legacy totals 112 COVERED/13 DROP/118 GAP; next GAP groups (albums/folders/collections/tags, query/search/group/position, config/library state).
- Full legacy Tauri command inventory: **DONE table / GAP work remains** - `docs/legacy-command-inventory.md` (generated from live `generate_handler!`,
  243 commands: 127 COVERED, 13 DROP, 103 GAP; no GAP claimed complete).
  Top GAP groups: albums/folders/collections/tags, query/search/group/position,
  config/library state, file ops/import/external, people/AI/dedup/similar,
  native GUI action wires for new service ops.
- Real AF fixture: **LOCAL GAP** — parser wired and unit tests cover mocked
  MakerNote tags; repo fixtures have no AF tags; no exiftool binary installed
  to synthesize vendor MakerNotes. Need a real camera JPEG/NEF with Nikon/
  Canon/Sony/Panasonic/Fuji AF tags (e.g. Nikon DSC_0028.JPG per host test).
- Broader all-screens a11y scan: **DONE headless on main fixture** — dialogs
  import/metadata/delete/rename/tag/move/settings + compare + map runs all rc=0,
  zero screen-reader warnings. Real-window screen-reader audit still OWNER ONLY.
- Complete feature parity matrix ported/dropped: **LOCAL GAP** — `docs/parity-matrix.md`
  exists but Lap baseline cells remain `MISSING`; full command/UI flow inventory
  not signed off.
- AI/face/dedup/similar jobs cancel/progress/non-blocking UI: **PARTIAL/DONE
  headless** — dedup/similar cancellation proved; new `jobs.rs` background
  worker for face indexing + AI embed reports `JobProgress` via poll wake 50ms,
  `job-cancel` button cancels between per-file ONNX inferences, stages rows and
  commits all-or-nothing (`store_faces_batch`/`store_file_embeddings_batch`).
  Observed cancel: done=44/100, stored=0, discarded=44, cancelled=true,
  elapsed_ms=2223, DB faces unchanged 3; mid-run capture done=90/100
  finished=false (frames presented while job runs); debug RSS 151748608.
  ONNX inference mid-call is not preempted; legacy one-shot CLI paths remain
  synchronous; real training/face-cluster person cleanup still open.
- Editor/montage output + metadata + large batch memory: **DONE fixture**
  (edit rotate/flip PNG, horizontal + freeform montage dims/pixels, batch
  rename/montage; large-batch memory budget not measured).
- Headless regression + real manual 3 platforms: **DONE headless / OWNER ONLY
  manual** (3-platform walkthrough outstanding).

## #14 OPT — resource footprint budgets

- Reproducible Tauri vs Rune baseline measurements: **PARTIAL** — Rune numbers
  recorded in `docs/parity-matrix.md` (R2 bench, gate, release sizes, synthetic
  soaks); Lap 0.4.1 Tauri baseline from issue narrative (0.8GB RSS, 1.3GB
  physical, import/index) not re-measured on this machine; **LOCAL GAP**.
- Candidates benefit/risk/effort/phase: **PARTIAL** — issue text lists
  candidates (AI lazy load, indexing budget, cache LRU, ffmpeg concurrency);
  no scored table with measurements.
- Budgets linked from #12/#phases: **LOCAL GAP**.
- Owner decides optimizations; no code changes: **DONE** (no OPT code written).

## Next local slices (cheap / verifiable now)

1. Command/event inventory table checked into docs.
2. Map visible offline-degrade banner + filter-aware clustering.
3. AI/face indexing off-main-thread + cancellation/progress instrumentation —
   DONE headless in `jobs.rs` (see #7 above); owner real-window responsiveness
   confirmation still optional.
4. R0/phase budget comparison table + #14 scoring table; re-measure Lap Tauri
   baseline only when legacy app can be built/run (owner/machine capacity).
5. Re-run legacy Tauri cargo test/check before marking #3/#4 reference build.

- **2026-12-19 INCIDENT (dated, not minimized):** previous batch renamed real official folder `.../Workspace/摄影会/2025/2025-07-07 老陈 永嘉新村 粥粥/Samples` to `RenamedSub` twice (03:36 first, 03:56 second after my non-durable revert). M4 manually restored `RenamedSub` -> `Samples` at 03:57 (34 files, names match official DB folder_id=2, mtime preserved); official DB untouched. Post-check 04:02 Samples=34 entries, no RenamedSub/Blocked dirs, no QSync conflict/version copies found under album maxdepth 3. Fixes: sanitizer script rewrites all paths embedded in DB to temp root and verifies zero outside (`SANITIZE PASS rewritten=16029`); runtime `fs_mutation_guard` default refuses headless fs ops unless `LAP_RUNE_FS_SANDBOX_ROOT` set (desktop live opt-in only), wired to folder/file/cache/backup/xmp/video/model/thumb mutations and bridge exits 2 on denial; dry guard tests blocked Samples path with zero filesystem/DB change.

- DB helper/filter setters batch: --db-helper covers taken-dates/camera/lens/location buckets, storage file info, favorite folders, folder favorite/search-excluded get/set, file favorite/culling/rotate setters, file collections, collection counts/selection counts/sum, tag selection counts/file-has-tags. 19 legacy commands moved GAP->COVERED (legacy 127 -> 146 COVERED, 84 GAP remaining); DB fixture sanitized /tmp, DB rows verified (file1 fav=1 cull=1 rotate=90; folder1 fav=1 excluded=1; tag12 count2), no FS mutation.

- Smart/grouped query batch: --smart-helper supports count-sum/files/ids/position/grouped/grouped-position/timeline using FileFilter (rating/favorite/flag/tag/collection/album/name) + sorting/grouping rating/date/month/year/folder/album/file_type; fixture rating>=5 count29 bytes1094769109, collection1 2/154128384, grouped rating 6 groups, grouped-position (15502,15678), timeline 48 buckets, collection grouped folder (0,2). 8 legacy commands -> COVERED (154 total, 76 GAP); full Lap SmartRule DSL unmatched rules remains explicit caveat.

- Persistence + selection context batch: filter-bar flag/date/tag/collection saved/loaded in settings JSON (script persisted `flag=1 date=1 tag_filter=format collection_filter=1`; restart restored controls; positive tag-only reload Results 4162). Tag/collection rename now resolves selected file/tag/collection context (selected file first tag id1 -> SelTag; selected collection1 -> SelColl DB) before typed/env fallback. Folder create empty parent derives selected record folder path via `folder_path` (sanitized under /tmp root; created id352 `.../Samples/ChildByCtx`, DB+FS verified). No official-path mutation.

- Final local wrap-up 2026-12-19: legacy inventory 243 = 171 COVERED / 72 DROP / 0 GAP with per-item DROP reasons; grouped-ids + album-cover fixtures recorded. Release gate PASS: `RELEASE-BUDGET PASS binary_bytes=60767632 sha256=2f4a5826a1823060d48449126e70020e3611aaefdfffc893f4843e9215e6258e artifact_bytes=29211726 artifact_sha256=4c47be797df75d3dd19e7a584cf43cfa8db553b2bd14e648473f7205391c3341`; gate `bench_frames=14 bench_max_ms=4.16 bench_rss_bytes=58834944`. Bundle PASS: `APP-BUNDLE PASS identifier=com.kamasylvia.lap-rune version=0.5.0-r0 binary_bytes=60767632 zip_bytes=211290952 zip_sha256=6995fa5240e3cb4a8701144b92b36fc5f561622b1877af76a554d52022128823 models=5 ffmpeg_files=2`. R1-R5 local seams/tests done (R3 Rune bridge perf provisional not raw parity; R4 wired import/organize/duplicate/backup/XMP/rename + guards; R5 ONNX/text/faces/dedup/similar/scan jobs with UI limits); R6 local perf/bundle gate PASS but CI packaging/updater/retire Tauri remain owner-confirmation/open. Full arbitrary SmartRule DSL not ported (FileFilter subset); manual real-window checklist, GitHub Release enable/publish, Tauri retirement confirmation and optional F1/F2/S1/MCP/Opt (#9/#10/#11/#15/#14) are owner-only.

- 2026-12-19 real-window fix (`--window` watchdog + video loading): AppState.window_mode skips headless 20s auto-quit and after_presented polling; window stayed alive 45s in packaged `/tmp/lap-rune-manual/Lap Rune.app`. AVFoundation stuck `Loading` root cause: `motion-video` appeared below 640px because top toolbar uses col() and long diagnostics preceded it, so native surface never drew; moved poster+video+PlaybackState above toolbar. Packaged fixture at 15s/45s showed `Video: Ready t=0.00s dur=1.00s muted=true poster=true`; real-library copy showed Video Ready + `Results: 10000`. Fresh build sha256 37c220d5... zip 8a908b9c...; headless gate PASS retained.

- 2026-12-19 manual pass result: PASS AVFoundation ready/play/ended/seek (`Video: Playing/Ended t=1.00s`, pixels advance), literal CJK text `老陈` updates Search, real-library lookup LTM03180 -> File ID 84 ARW row; window stays alive >3min under real use. Bugs fixed: file-info column mismatch; old dialogs unreachable (now top_dialog + Escape, Import->Cancel clickable verified); PlaybackState pos stuck 0 (now derived from video.time; ended pos=1000/playing=false); video controls not exposed (visible row added, tree Muted/Vol/Fullscreen true); RAW selected viewer still known caveat. Real Pinyin IME composition not tested (owner declined switching input source); drag/drop and NSOpenPanel not wired.

- Record correction (2026-12-19): previous #12/#13 claim Import verified on packaged 152bfc21 at 960x640 was false; M4 recheck showed element 19 out of view. Root: vertical toolbar below media/viewer; Orca scroll no-op without scroll container. Fix: compact search row + absolute 3-row accessible action bar at top, media row 160x90 poster+video. Fresh package 960x640 real-window Orca verified: Import… element 13 click True -> DialogState active=1 Import & organize; Cancel element click True -> active=0; reopen Import + Escape True -> active=0. Video Ready, Info fixed, video controls row present. Warning: old layout debug verification did not represent packaged 960x640.

- Installability batch (2026-12-19): defaults/resolvers/settings/fs-live wiring landed; bundled resource layout verified (`Contents/Resources/ffmpeg/{ffmpeg,ffprobe}-aarch64-apple-darwin`, 5 models). Verified packaged from cwd `/` with `open ... --args --window --db /private/tmp/lap-official-copy.db --thumb /private/tmp/motion-photo.jpg --cache-root /private/tmp/lap-tile-cache`: Results 10000, Video Ready true, AI models dialog `present=5 missing=0` pointing to bundle Resources/models, Metadata dialog active=2 with title entry, Info # present/no Info unavailable. Clean no-args `open` resolves official config DB but macOS TCC blocks first removable-volume open until user clicks Allow (observed tccd AUTHREQ_SUBJECT com.kamasylvia.lap-rune; process waits, not crash); documented in README. Headless guard refusal still rc=2 (`FS mutation refused...`); fake HOME test wrote Application Support settings.json. App icon skipped (not trivial).

## 2026-12-22 R3 closeout audit (code `50e3dfe2` + this batch)

- #5 viewer/culling/compare/histogram/autofocus: **DONE on fixture media** — active viewer now renders a per-record 16-bin histogram (`record_histogram`, 512px source) and MakerNote AF overlay (`record_af_areas`: real owner ARW copy `LTM09170.ARW` → `AF 对焦区 1 个 · exif`; JPEG without MakerNote AF → explicit `AF: 无自动对焦数据（fallback）`; env seam `LAP_RUNE_AF_POINT` → 2 areas); compare panes now original decode via `viewer_image_el` (4 panes verified); culling `x/p/u` fixed to write `culling_flag=0` on Lap's `NOT NULL DEFAULT 0` schema (was silently failing with NULL; DB 2→1→0 + XMP sidecar); rating/favorite/slideshow/fullscreen keys verified. Evidence `/tmp/lr/r3/shots/r3-viewer-results.json` (16/16), `r3-headless-results.json` (10/10). Remaining: no per-pane independent compare zoom; histogram/other HDR containers not done.
- #5 map clusters/filter + offline: **DONE local** — `map_visible_markers` filters `geo_markers` by current `s.records`, `map_cluster_pins` uses `lap_core::cluster_tiles` (4 markers/2 clusters → rated 2/1 → favorites 1/0 real-window + headless); visible `map-offline` banner for 0/9 and partial `离线降级：1/9` with placeholders; startup map diagnostic no longer runs blocking curl/`img.wait()` tile fetch (cached tiles previously hung window startup), tile load is lazy on first map render. Evidence `/tmp/lr/r3/shots/r3-map-results.json` (8/8), `r3-seam-results.json` (6/6). Remaining: online providers/Tianditu network tiles/map theme/marker size (RAIL-07 still PARTIAL).
- #5 R1 service layer audit: **DONE** — all bridge data/query paths go through `lap-core` (sqlite/fs/ffmpeg/ureq) and the new Tauri-free `crates/lap-native` crate (`af_area`/`libraw`/`heif`/`raw_display`/`exif`/`image_ops`/`jpeg`/`fs_util`), shared with the legacy Tauri shell via thin re-export wrappers so legacy behavior is unchanged. `crates/lap-rune-bridge/Cargo.toml` no longer depends on `lap-rune` (`src-tauri`); `cargo tree -i tauri` reports no matching package and `crates/lap-rune-bridge/Cargo.lock` has 0 entries for `tauri`/`tauri-utils`/`tauri-build`/`wry`/`tao`/`webkit2gtk` (was 836 packages, now only lap-core/lap-native/rune/ort/tokenizers graph). Rune `.app` bundle still ships only `LapRune.icns`, `models/` (5) and `ffmpeg/` (2), no frontend dist/video.js/Leaflet. Evidence: `/tmp/lr/native-*.log`, installed release retest P0 4/4 + P1 5/5 + R3 viewer 16/16/map 8/8/seam 6/6/headless 10/10 PASS; legacy `src-tauri` `cargo check --tests` RC=0; lap-native 25 unit tests PASS; bridge `default_isolation` 1 PASS; lap-core 9 PASS.
- #5 headless + manual checklist: **headless DONE / manual OWNER ONLY** — `--script` + `--tree` now covers viewer open/zoom/rotate/culling/favorite/rating, 4-pane compare, map clusters/offline banner, Motion/Live active toggle (`r3-headless-results.json` 10/10); owner checklist added at `docs/OWNER-MANUAL-CHECKLIST.md`; manual boxes stay unchecked until owner runs them on the installed app.
- CI: lap-core unit tests now self-pin temp sandbox roots via a thread-local test override in `fs_mutation_guard` (no global `LAP_RUNE_ALLOW_LIVE_FS`), stem-only sidecar rename fix (`taken (1).xmp`), cross-platform Windows spawn/path assertions. Run `50862936642` (13929c86): ubuntu lap-core green; windows failed 2 assertions fixed in this batch; macOS `lap-core (macos-15)` and `bridge-headless` queued 17:53:50Z→18:08:51Z then cancelled by GitHub runner capacity (same pattern on run 50860785107: bridge-headless queued 17:42:23Z→17:57:23Z then cancelled; lap-core macos ran after ~5 min queue and failed only on the test assertions). macOS CI capacity block recorded in #13/#5.
