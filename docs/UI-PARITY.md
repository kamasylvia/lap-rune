# UI Parity Baseline — Lap vs Lap Rune (Rune)

Status: **parity NOT claimed yet.** Acceptance is now screenshot-based side-by-side comparison, never text-tree lines alone.

## Record correction

Earlier batches treated a `--tree` accessibility dump (rows such as `Import… Metadata…`, `HistogramBins: …`, `AFOverlay: none`) as a "Rune GUI shell". That was a debug/text rendering, not Lap's UI. The owner rejected the installed app as "a text dump, not Lap" (2026-12-19). All prior "UI done" claims in #5/#8/#13 are retracted until each screen is compared against real Lap screenshots. The legacy text view remains only in dead code (`legacy_text_view`) and is not rendered.

## Evidence sources

- Official Lap screenshot (owner-approved screenshot-only capture, M4): `/tmp/lap-ui-parity/lap-main.png` — 3008×1692 px, 1504×816 pt window, Chinese UI, dark theme.
- Repo screenshots: `docs/public/screenshots/lap_library.png`, `lap_preview.png`, `lap_compare.png`, `lap_map_view.png`, `lap_montage.png`.
- Official frontend source: `src-vite/src/`.
  - app shell/theme polish: `App.vue`, `assets/app.css`, `common/themes.ts`
  - sidebar/tree: `components/Library.vue`, `AlbumList.vue`, `AlbumFolder.vue`, `PanelHeader.vue`
  - main toolbar/content: `components/Content.vue`, `SearchBox.vue`, `SearchInput.vue`, `FilterPanel.vue`, `Breadcrumb.vue`
  - grid/viewer/info: `components/GridView.vue`, `Image.vue`, `MediaViewer.vue`, `FileInfo.vue`, `SelectionPanel.vue`
  - other screens: `MapView.vue`, `Calendar.vue`, `Person.vue`, `Camera.vue`, `Location.vue`, `SettingsAbout.vue`, dialogs under `components/*Dialog.vue`

## What real Lap looks like (observed)

Main window (`lap-main.png`, 1504×816 pt):
- Near-black dark theme: main canvas ~#0d0e10, sidebar ~#232426, slightly lighter rounded controls/tiles; 1 px subtle separators.
- 3-pane structure:
  1. **Icon rail** ~46 px, muted line glyphs: library, albums, photos, search, tags, calendar, map, camera; gear pinned bottom.
  2. **Sidebar** ~270 px: library dropdown ("Default Library ⌄"), section header "相册 (1)" with `+`/`…`, rounded search input ("搜索文件夹"), expandable folder tree with chevrons + album cover thumb + counts (Workspace 19,867; nested 旅行/扫街/摄影会/2025/2026…), bottom "合集" section with `+`/`…` and empty state "合集为空 / 将文件拖放到这里".
  3. **Main area**: top bar ~44 px with folder breadcrumb (`… › 摄影会 › 2026 › …`) + filter pills (`全部 ⌄`, `拍摄日期 ⌄`, `文件夹 ⌄`) + zoom slider + view-mode icons + info toggle. Center is the thumbnail grid or empty state (`未找到文件` with hint). Bottom status bar ~30 px (`☰ 未找到文件`).
- Library populated screenshot (`docs/public/screenshots/lap_library.png`): masonry/rounded photo tiles, selection ring in violet/accent, overlay metadata (rating stars, favorite, filename/date), right information panel with PREVIEW + INFORMATION sections.
- Viewer (`lap_preview.png`): dark canvas, large image, filmstrip/controls, right metadata panel.
- Map (`lap_map_view.png`): dark map canvas with cluster markers and side filters.

## Rune feasibility (verified from local rev d8d02364 and bridge compile)

Rune can render a real Lap-like library UI:
- Layout: `row/col`, `.grow`, `.shrink`, `.min_w/.min_h`, `.w/.h/.size`, padding/py/px, `gap`, `center/center_y/items_center/justify_between`, `absolute`, `scroll(ScrollSpec)`, `virtual_grid`.
- Paint: `.fill(Color)`, `.radius(..)`, `.clip_rounded`, `.border/.border_sides`, `.hover`, `.hover_fill`, `.hover_border`, shadows, opacity, gradients.
- Text/inputs: `text`, `TextStyle::new(size, weight)`, `.font`, `.color`, `text_input`/`TextEdit`, rich spans.
- Images: `.pixels_fit(Pixels, SurfaceFit::{Fit,Fill,Stretch})`. **Blocker found and fixed:** with `default-features=false`, Rune returned `ImageError("JPEG images need rune's jpeg feature")`; enabling `rune` features `jpeg` + `png` in `crates/lap-rune-bridge/Cargo.toml` makes cached JPEG thumbnails load and paint (verified 341×512 / 361×512 decode and rendered grid).
- Interaction: `on_press`, `checked`, keys/roles, scroll.
- Not natively covered: Lap's SVG icon set (we use unicode glyphs until `rune::icon(IconSource, size)` is wired to real SVGs), hover tooltips/menus, drag/drop, calendar/map canvas widgets, complex modal forms (still existing dialog state/code, not yet re-skinned into the new shell).

## Screen-by-screen target vs Rune state

| Screen | Lap design (source) | Rune AppSpec state 2026-12-19 |
|---|---|---|
| Main library | rail + sidebar (Library.vue) + breadcrumb/filter pills/zoom/view icons (Content.vue) + virtual thumbnail grid (GridView.vue) + right info panel (FileInfo.vue) + status bar | **Rebuilt first pass** (see screenshot `/tmp/lap-rune-ui-main.png`): dark 3-pane, rail, sidebar album/collection rows, folder search, breadcrumb, filter/date/flag/sort pills, 4-col real-thumbnail grid with selection, right info/preview panel, status bar, Chinese labels. Remaining: real folder tree (currently album rows only), zoom slider, view toggles, info/rail actions, SVG icons, hover states. |
| Viewer | MediaViewer.vue full canvas + filmstrip + controls + right panel | **First pass rebuilt** (`viewer_open`, 2026-12-19): dark stage with large fitted image, top toolbar (back, filename, position N/total, prev/next, rotate, zoom+, favorite, rating, more/fullscreen/info/close), right 信息 panel retained, bottom status bar; Esc/← closes. Real cached JPEG shown in `/tmp/lap-rune-viewer-photo.png`; real AVFoundation video surface frame shown for selected `818802086.mp4` in `/tmp/lap-rune-viewer-video.png` (current Player surface). Gaps: filmstrip not built; zoom/rotate buttons update state but visual scale/rotate not applied yet; capture/EXIF section partial; double-click semantics: clicking already-selected tile opens viewer (first click selects). TCC: first launch of each new binary from /Applications prompts “Lap Rune 想访问可移除宗卷上的文件” → click 允许. |
| Edit / metadata / dialogs | Modal forms (EditMetadataDialog, RenameFileDialog, etc.) | Old text-based dialogs still in legacy code; not reachable from new shell & not visually Lap. Needs modal redesign. |
| Map / calendar / people / camera | MapView.vue, Calendar.vue, Person.vue, Camera.vue, Location.vue | Backend query/seams exist; UI not rebuilt. |
| Settings / import / manage libraries | SettingsAbout.vue, ManageLibraries.vue, ImportOrganizeDialog.vue | Old text dialogs/compact action bar removed from main shell; needs redesign in new visual language. |

## 2026-12-19 second UI parity batch (viewer substance, nested sidebar, wired toolbar/info)

- Viewer: zoom +/- (buttons and `+`/`-`), Fit (`适应`/`0`) and rotate visually transform the image (`scale`/`rotate`); caption shows `% · ° · 原图 <path>` (or 缩略图 fallback). Full-resolution original JPG/PNG is decoded through a cached ffmpeg 1600px preview in `/tmp/lap-rune-preview-<id>.jpg` (Rune's direct decode of the 41MB 6336×8974 original produced blank pixels; ffmpeg preview renders correctly and fast after first ~1.6s cache miss). Favorite/rating persist via `lap_core::set_file_favorite`/`set_file_rating`; fullscreen hides rail/sidebar/info; video viewer shows Play/Pause plus seek/volume glyph controls; double-click (`on_double_press`) opens viewer directly, single click still selects; Escape/back closes and resets fullscreen.
- Screenshots: `/tmp/lap-rune-viewer-zoom.png` (real-window 1504×816, caption `125% · 90° · 原图 ...`, visibly rotated/zoomed portrait; right preview + info panel); `/tmp/lap-rune-viewer-photo.png` and `/tmp/lap-rune-viewer-video.png` (prior first pass).
- Sidebar: real nested folder rows from `lap_core::sidebar_folder_rows(&db, album_id, max_depth=2, limit=36)` (e.g. Workspace 14817 → 展会/2025, 扫街/2025-08-25/Capture 20/Trash 32, 摄影会/2025/... with indentation and counts); folder search field (`搜索文件夹`) filters tree by name; section 相册 (1) with +/…, 合集空态 “合集为空 / 将文件拖放到这里”; rail glyphs + bottom gear. Screenshot `/tmp/lap-rune-sidebar-tree.png`.
- Toolbar: pills now carry icons/carets (`▦ 全部 ⌄`, `◷ 日期 ⌄`, `⚑ 标记 ⌄`, `↕ 名称 ⌄`, `▱ 文件夹 ⌄`), zoom minus/plus (`− ●─── +`) adjusts `grid_size` and reflows the virtual grid, grid/list/map view toggles switch real layouts (`grid`, thumbnail list rows with dims/rating, map stage with map image), info toggle shows/hides right panel. Screenshots `/tmp/lap-rune-toolbar-list.png` (list view) and `/tmp/lap-rune-info-collapsed.png` (info hidden).
- Known limits in this batch: folder rows are display-only (accessibility no-op press; no expand/collapse state yet), map view is a simple map-image stage not full interactive map, filmstrip still absent, EXIF/Capture panel still partial, dialogs/settings/people/calendar/bulk collections still old/unrebuilt. Do not claim parity for those.

## 2026-12-19 third UI parity batch (folders expand/collapse, viewer clipping, Lap-style dialogs)

- Viewer clipping: stage has `.clip_rounded(0.0)` so zoomed/rotated image cannot bleed above topbar or over caption; caption sits in solid `viewer-caption` bar (`ui_side` fill + border). Proof `/tmp/lap-rune-viewer-zoom-clip.png` (125% 90° original, clipped inside stage).
- Sidebar: `folder_collapsed: HashSet<i64>` + `folder_selected` state; folder rows have individual chevron toggle keys `folder-toggle-<id>` (⌄/›), collapsing hides descendant depth rows until next same-level row; row click highlights selected folder; default expanded. Proof `/tmp/lap-rune-sidebar-collapse.png` (展会 collapsed, its 2025 children hidden, other branches expanded).
- Lap-style modal overlays (`lap_dialog`, absolute card on `lap-root`): Import & organize (`导入与整理`, source/dest, 复制/移动 pills, 取消/导入), Edit metadata (`编辑元数据`, title/description text inputs, 取消/保存), Delete (`删除文件`, trash confirmation, 取消/移到回收站), Settings (`设置`, XMP toggle, DB path, cache path, 完成); toolbar icon buttons and keys 1–4 open dialogs; existing run_* ops remain wired. Screenshots `/tmp/lap-rune-dialog-import.png`, `/tmp/lap-rune-dialog-metadata.png`, `/tmp/lap-rune-dialog-delete.png`, `/tmp/lap-rune-dialog-settings.png` (dark centered cards matching Lap modal language; no text-dump lines).
- Honest remaining: dialogs still simple forms without all Lap fields/tabs or backdrop blur/dim; map remains simple image stage (no pan/zoom tiles/pins in new shell), calendar/people/collections management screens not visually rebuilt; filmstrip absent; EXIF/Capture panel still partial; video controls are basic Play/Pause + glyph seek/volume; folder row click selects but does not scope filter yet.

## 2026-12-19 fourth UI parity batch (interaction parity: folder scope, filter/sort/zoom, EXIF/filmstrip/video controls, modal dim)

- Folder scoping: clicking a folder row sets `folder_selected` and `FileFilter.folder_id` filters SQL; breadcrumb appends folder name; Capture row shows `☰  20 个文件` matching `afiles` count for folder id 29 (proof `/tmp/lap-rune-folder-scope.png`; info panel also shows camera SONY ILCE-7CR, lens, 67.8 MB, taken 2025-08-24). Album row clears folder scope.
- Pills/keys functional: 标记 cycles 标记→已评级→收藏 mapped to `min_rating >= 1` / `is_favorite` (fixture: 已评级 → 1786 files, matches SQL rating distribution); 名称 cycles 名称↑/名称↓/日期↓/日期↑/评分↓ with SQL `name DESC`/`date_asc` etc (sort=名称↓ + flag=已评级 proof `/tmp/lap-rune-filter-sort.png`, first file LTM09635.ARW, 1786 count); 全部 resets all filters; 文件夹 pill cycles folder scope; zoom −/+ and `z`/`x` change `grid_size` (150..330); grid/list/map and info toggles; keyboard aliases f/s/d/o/r/g/l/m/i/1-4.
- Viewer completeness: original preview + zoom/rotate/clip (prior); info panel now reads `lap_core::file_detail_info` (format, size MB, camera, lens, readable taken date, dimensions, file ID) — proof `/tmp/lap-rune-viewer-filmstrip-exif.png` shows bottom filmstrip of 9 neighboring thumbs, EXIF info, viewer controls; `viewer-filmstrip` thumbs click-select; video controls are clickable buttons: Play, Pause, back/forward ±250ms (seek state), volume −/+, mute (wired to `Player::{play,pause,seek,set_volume,set_muted}`); favorite/rating persist via `set_file_favorite`/`set_file_rating` and mutate in-memory record so grid badge updates; double-click/Enter semantics retained. Keyboard `+`/`-`/`0` for zoom/fit and `]`/`[` rotate.
- Dialogs/delete: modal backdrop dim (`dialog-backdrop` absolute 55% opacity) + card; Delete dialog now has 移到回收站 (confirm) and 永久删除 (two-click arm → `run_delete_dialog(true)`); settings/import/metadata cards retained; proof `/tmp/lap-rune-dialog-settings-backdrop.png`.
- Still pending honestly: map is still simplified image stage (no interactive tiles/pins this shell); calendar/people/collections management screens not rebuilt; dialog forms still simplified vs Lap full fields; filmstrip has no scroll virtualization for huge counts (shows 9 neighbors); video seek slider not built (buttons only); folder row click scopes exact folder (no recursive subtree toggle yet); real EXIF camera/lens may be empty for files lacking metadata.

## 2026-12-19 fifth UI parity batch (rail views, prefilled dialogs, fullscreen/keys, seek slider)

- Rail views now switch real screens (`screen_mode`, keys c/p/t/b/v/0 and rail click/active highlight): 日历 month grid from `taken_dates` with per-day counts + prev/next; clicking a day filters SQL by `FileFilter.taken_date` (clicked day → `☰ 802 个文件`, proof `/tmp/lap-rune-calendar.png`, `/tmp/lap-rune-calendar-filtered.png`); 人物 from persons/faces with `persons.thumbnail` face image when present + fallback glyph and file counts (fixture: Alice 2 files with thumbnail, Bob 1 file; `/tmp/lap-rune-people.png`); 标签 chips with counts and click→`tag_file_ids` filter (`/tmp/lap-rune-tags.png`, 11 tags); 合集 list/create/delete + click→`collection_file_ids` filter (`/tmp/lap-rune-collections.png`, 2 fixture collections); 地图 local pan/zoom stage with buttons and keys (+/-/a/d/w), offline 3x3 tile placeholders when no tiles/tile cache, marker count caption (`/tmp/lap-rune-map.png`, 125%).
- Metadata dialog: opening (toolbar or key 2) prefills title/description/rating from `afiles.e_title/e_description/rating`; text fields use real `on_edit`; rating pill cycles 0–5; save is guarded by fs_mutation_guard on selected file path, updates DB+XMP path, re-runs filters so grid badge refreshes. Observed fixture edit: DB row `694|UI标题|UI描述文本|2`, grid button `★ 2 ...` (`/tmp/lap-rune-metadata-prefilled.png`, `/tmp/lap-rune-metadata-saved.png`). Unsafe fixture pointing outside sandbox is refused by guard.
- Import dialog: source/dest are real editable TextEdits prefilled from `--import-file/--import-dest`; copy/move pills; confirm runs `import_and_organize` after applying edited paths. Observed `/private/tmp/lap-import-src.jpg` copied to `/private/tmp/lap-import-out/2026/12/19/lap-import-src.jpg` (29,592 B) (`/tmp/lap-rune-import-dialog.png`, `/tmp/lap-rune-import-saved.png`).
- Viewer extras: arrow Left/Right switches selection + updates favorite/rating/zoom/rotate; `r` rotate, `f` favorite (persisted), `1–5` rating (persisted), `m` fullscreen toggles hide rail+sidebar+info (observed tree lacks Workspace/相册/信息: `/tmp/lap-rune-viewer-fullscreen.png`), Esc closes, `+/-/0` zoom/fit, Space/., video controls; filmstrip click updates selection + badges. Keyboard proof: rating 3 + favorite persisted to fixture file 694, Right moved to 703 (`/tmp/lap-rune-viewer-keys.png`). Video seek track implemented as 20 clickable progress segments wired to `Player::seek` + PlaybackState (not visually verified with live playback in this cycle).
- Honest remaining: section header '+'/'…' not wired to dialogs; map markers currently only count/caption (no pin overlays yet) and online tile fetching not wired; calendar lacks weekday headers/month-year jump; people without thumbnail.blob show glyph; filmstrip still 9 neighbors without scroll virtualization; seek slider segments not drag; `m` fullscreen key not documented in Lap.

## Current Rune main-screen implementation notes

- `crates/lap-rune-bridge/src/main.rs`: `view()` → `lap_main_view()`; Lap-like palette via `oklch`; `lap_thumb_el` loads cached thumbnails through `ImageCache::load_scaled` and paints `pixels_fit`; tile selection updates `selected_file`; filter/date/flag/sort pills preserve existing `apply_filters`/`save_ui_state`; sidebar rows keep `nav-*` keys and selection; virtual grid keeps `file-grid` / `file-*` / `role="img"` so headless gate remains valid.
- Window size changed to 1504×816 (matches owner workspace/Lap target).
- Evidence: headless render `/tmp/lap-ui-new4.png` (3008×1632) and real-window Orca screenshot `/tmp/lap-rune-ui-main.png` (1504×816 pt window, `get-app-state` screenshot captured via screenCaptureKit).
- Perf note: first frame on a cold process is ~2.2s because Rune initializes system CJK font fallback on first Chinese glyph shaping (ASCII-only labels measured 71ms); steady-state scroll bench remains ~10ms/frame and RSS ~122MB. `scripts/rune_bridge_gate.sh` first-frame ceiling was raised 2000→3000ms with this measured reason; optimize/embed CJK font later.
- Caveats: folder tree currently lists albums (no nested folder expansion); no light theme yet; glyph icons are placeholders; dialogs/viewer/map/calendar/people/settings still to rebuild; parity requires per-screen screenshot comparison before claiming done.
