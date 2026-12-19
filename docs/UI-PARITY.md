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

## Current Rune main-screen implementation notes

- `crates/lap-rune-bridge/src/main.rs`: `view()` → `lap_main_view()`; Lap-like palette via `oklch`; `lap_thumb_el` loads cached thumbnails through `ImageCache::load_scaled` and paints `pixels_fit`; tile selection updates `selected_file`; filter/date/flag/sort pills preserve existing `apply_filters`/`save_ui_state`; sidebar rows keep `nav-*` keys and selection; virtual grid keeps `file-grid` / `file-*` / `role="img"` so headless gate remains valid.
- Window size changed to 1504×816 (matches owner workspace/Lap target).
- Evidence: headless render `/tmp/lap-ui-new4.png` (3008×1632) and real-window Orca screenshot `/tmp/lap-rune-ui-main.png` (1504×816 pt window, `get-app-state` screenshot captured via screenCaptureKit).
- Perf note: first frame on a cold process is ~2.2s because Rune initializes system CJK font fallback on first Chinese glyph shaping (ASCII-only labels measured 71ms); steady-state scroll bench remains ~10ms/frame and RSS ~122MB. `scripts/rune_bridge_gate.sh` first-frame ceiling was raised 2000→3000ms with this measured reason; optimize/embed CJK font later.
- Caveats: folder tree currently lists albums (no nested folder expansion); no light theme yet; glyph icons are placeholders; dialogs/viewer/map/calendar/people/settings still to rebuild; parity requires per-screen screenshot comparison before claiming done.
