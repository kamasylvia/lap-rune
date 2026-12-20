# Lap → Lap Rune Migration Completeness Checklist

Status legend: **DONE** = implemented and verified with a real screenshot/headless proof listed; **PARTIAL** = partially implemented, missing bits listed; **MISSING** = not implemented; **INTENTIONAL-DROP** = fork decision with reason. Source refs are upstream Lap files (`src-vite/src/...`, `src-tauri/src/...`) present in this fork; Lap Rune refs are `crates/lap-rune-bridge/src/main.rs` (UI) or `crates/lap-core/src/lib.rs` (backend). Never flip a row to DONE without a real-window screenshot + observed verification in the same/previous recorded batch.

## Summary counts

| Group | DONE | PARTIAL | MISSING | INTENTIONAL-DROP |
|---|---:|---:|---:|---:|
| 1. 主壳 / 侧栏 / rail | 6 | 6 | 0 | 0 |
| 2. 图库网格 / 浏览 | 2 | 11 | 0 | 0 |
| 3. 查看器 | 6 | 9 | 0 | 0 |
| 4. 搜索 | 4 | 2 | 0 | 0 |
| 5. 相册 / 文件夹 / 合集 / 标签 / 日期 / 人物 / 地图 / 相机 | 0 | 8 | 0 | 0 |
| 6. 设置（exhaustive from Lap `src-vite/src/views/Settings.vue` + `stores/configStore.js:152-243`） | 37 | 34 | 0 | 0 |
| 7. 导入 / 元数据 / 删除 / 重命名 / 库切换 / 对话框 | 5 | 15 | 0 | 0 |
| 8. 快捷键与鼠标交互（Lap `common/shortcuts.ts` / Settings.vue shortcutSections） | 28 | 9 | 0 | 1 |
| 9. 拖放 / 原生集成 | 2 | 4 | 0 | 0 |
| 10. AI 模型 / 搜索 / 人物 / 相似 | 5 | 2 | 0 | 0 |
| 11. 缩略图 / 缓存 / 维护 / 导入 / 备份 | 6 | 4 | 0 | 0 |
| 12. 关于 / 更新 / 发布 | 2 | 2 | 0 | 2 |
| **Total** | **103** | **106** | **0** | **3** |

## Per-batch gate (mandatory)

Every UI/parity batch must: (1) update the affected rows in this file with current status + missing bits; (2) attach/record real-window screenshot path(s) or observed headless proof; (3) run `clippy --all-targets -- -D warnings` and `scripts/rune_bridge_gate.sh` (provisional local evidence, not CI green); (4) update `docs/UI-PARITY.md`, `#5/#8/#13`; (5) rebuild `/tmp/lap-rune-manual/Lap Rune.app` and report binary/zip sha256 when user-visible UI changed. A row may not flip to DONE from code inspection alone. Owner-reported defects stay tracked as open rows until fixed and freshly verified.

## 1. 主壳 / 侧栏 / rail

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| SHELL-01 | `App.vue`, `components/Content.vue` 3-pane shell | DONE | Dark/light 3-pane shell; screenshots `/tmp/lap-rune-light-main.png` (avg lum 178.6), `/tmp/nat-release-smooth.png`; clippy/gate recorded. |
| SHELL-02 | `components/Library.vue` icon rail | DONE | `rail-0..7` 库/相册/合集/日历/标签/人物/地图/相机 + bottom `rail-8` settings gear; screenshots `/tmp/lap-rune-rail-{库,相册,合集,日历,标签,人物,地图,相机}.png`, `/tmp/lap-rune-rail-settings.png`. |
| SHELL-03 | `Library.vue` nested folder sidebar | PARTIAL | Nested folder tree, collapse/expand, clipped rows, `合集` fixed; screenshots `/tmp/tree-frames2/sheet.png`, `/tmp/tree-collapse-test.png`, `/tmp/tree-frames3/sheet.png`. Missing: Lap folder sort/date sorting, showSubfolderFiles setting, full drag/drop into folders. |
| SHELL-04 | `Library.vue` sidebar search/filter | PARTIAL | Folder name filter + search field `q`/toolbar; no Lap per-view category sort/filter parity. |
| SHELL-05 | `Content.vue` top toolbar actions | DONE | Compact action toolbar Import/Metadata/Delete/Settings/Rename/Tags/Move/Libraries/Relink/AI/Thumbs/Albums/Tags admin/Collections/Folders/Compare/Slideshow/Auto-advance/Open external; packaged click Import/Cancel/Escape verified (`/tmp` tree evidence in #5); reset/toolbar keys in `main.rs:3419`. |
| SHELL-06 | `Breadcrumb.vue` folder/album breadcrumb | DONE | Folder scope breadcrumb; `/tmp/lap-rune-folder-scope.png`; filter/sort selected scope resets scroll (`apply_filters`). |
| SHELL-07 | `StatusBar.vue` status bar | PARTIAL | File count + selected filename; setting `show_status_bar` toggles bar (this batch, verified below). Missing: Lap configurable statusBarFields / customize dialog. |
| SHELL-08 | `InfoTooltip.vue`, hover info tooltip | DONE (subset) | `hover_info_tooltip` toggle + tile `on_hover_change` + `tx.wake_after(ZERO)` + `grid-hover-tooltip` overlay (name·W×H·type); observed tree `1961751965990_.pic_hd.jpg · 3500×2333 · 图像` and `/tmp/settings-behavior-hover2.png`; fixed top-left overlay, not pointer-following. |
| SHELL-09 | `ContextMenu.vue` context menu | PARTIAL | Right-click grid selection + context actions incl. rating/favorite/delete verified `/tmp/lap-rune-context-menu.png`; no full Lap menu entries (move/copy/paste/reveal/refresh). |
| SHELL-10 | `SmartAlbumList.vue` smart albums | PARTIAL | Collections/label rail views exist; arbitrary SmartQueryParams rule DSL not migrated (FileFilter subset only; see `command-inventory.md`). |
| SHELL-11 | `SelectionPanel.vue` selection panel | PARTIAL | Multi-select Cmd/Shift/Cmd+A + bulk favorite/rating/tag/trash; screenshot `/tmp/lap-rune-bulk-select.png`; no Lap selection-chunk panel details. |
| SHELL-12 | `Image.vue` / lazy image render | DONE | Async `ImageCache::file_scaled` with stored `IMAGE_WAKER`, keyed/clipped tiles, no sync `.wait()` in render; native scroll frames 45/45 no black. |

## 2. 图库网格 / 浏览

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| GRID-01 | `GridView.vue`, `Content.vue` card/grid view | PARTIAL | Manual mounted window 12 rows/48 tiles + native scrolling; screenshots `/tmp/qp-final-scroll.png`, `/tmp/nat-release-smooth.png`; missing card/tile/justified/masonry styles + labelSecondary. |
| GRID-02 | `GridView.vue` list/filmstrip/map modes | PARTIAL | grid/list/map toolbar toggle; screenshots `/tmp/lap-rune-rail-map.png`; list is simple list, not Lap filmstrip; no previewPosition. |
| GRID-03 | `GridView.vue` zoom (`view.zoomIn/Out`), grid size | PARTIAL | toolbar `grid-smaller/grid-larger`, persisted `grid_size` 150–330; no Lap fine slider / 256-512-1024 quality setting. |
| GRID-04 | `GridView.vue` thumbnail scaling | PARTIAL | `settings_grid_scaling` cycle Fit/Fill/Stretch wired + persisted (this batch); verify screenshot below. |
| GRID-05 | `GridView.vue` thumbnail corners | PARTIAL | `settings-grid-corners` cycle 跟随主题/直角 wired + persisted (this batch); verify below. |
| GRID-06 | `GridView.vue` spacing | PARTIAL | `settings-grid-spacing` 紧凑/舒适/宽松 changes grid gap 6/10/14 and layout stride (this batch); verify below. |
| GRID-07 | `GridView.vue` labels/badges | PARTIAL | filename + star/favorite badges; no Lap labelPrimary/labelSecondary/thumbnailBadge selectors (format/ISO/shutter/aperture/focal/exposure). |
| GRID-08 | `GridView.vue` hover preview/tooltip | DONE (subset) | same `grid-hover-tooltip` overlay from tile hover (`/tmp/settings-behavior-hover2.png`); text-only badge (no image thumbnail preview), fixed position. |
| GRID-09 | `GridView.vue` selection/click/double-click | DONE | click/double-click viewer, Cmd/Shift selection, `/tmp/scroll-selection-viewer.png`; viewer opened index 53/10000. |
| GRID-10 | `FilterPanel.vue` multi-criteria filter | PARTIAL | rating/favorite/culling/date/tag/collection SQL filters; `/tmp/filter-test.db` results=5; no full Lap filter panel UI. |
| GRID-11 | `SortMenuButton.vue` sorting | PARTIAL | name/date/rating sort cycles + SQL sort; no full Lap sort menu fields. |
| GRID-12 | `GridView.vue` empty/loading/error states | PARTIAL | empty label/loading placeholders exist; no full Lap error/retry state. |
| GRID-13 | Native wheel/trackpad + smooth scroll | PARTIAL | Native scroll viewport + on_scroll_offset + 12-row fixed window; gate scripted wheel offset 360; release notch recording `/tmp/natrec3.mov` 37/39 intervals one 60fps frame; 45 rig scroll frames min lum 20.6/0 black, gutter photo pixels 0 (`/tmp/qp-final-scroll.png`). Honest: rubber-band not automated; scroll offset not persisted. |

## 3. 查看器

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| VIEW-01 | `MediaViewer.vue` viewer open/close/navigation | DONE | viewer opens selected record, filmstrip/keys, Escape; `/tmp/scroll-selection-viewer.png`; native scroll selection verified. |
| VIEW-02 | `MediaViewer.vue` image fit/zoom/rotate | PARTIAL | zoom/rotate buttons + keys, `.scale/.rotate`, clipped canvas; `/tmp/lap-rune-viewer-zoom.png`; imageFitMode setting missing (fit fixed). |
| VIEW-03 | `MediaViewer.vue` caption/status bar | DONE | Dedicated opaque `viewer-caption-strip` sits below clipped `viewer-canvas`; name·dims·scale·angle primary, middle-ellipsized source path. Verified real-window screenshots: photo `/tmp/caption-photo.png`, 125%+90° `/tmp/caption-zoom-rotate.png`, fullscreen `/tmp/caption-fullscreen.png`, video `/tmp/caption-video.png`; caption strip never intersects image/video pixels (strip boundaries below canvas). Owner bug fixed. |
| VIEW-04 | `MediaViewer.vue` EXIF/file info | DONE | EXIF/file info panel + `Info #`; `/tmp/lap-rune-viewer-filmstrip-exif.png`; dynamic SELECT fixed `Invalid column index: 9`. |
| VIEW-05 | `MediaViewer.vue` filmstrip | DONE | 9-thumb filmstrip under viewer, selected highlight; `/tmp/lap-rune-viewer-filmstrip-exif.png`. |
| VIEW-06 | `MediaViewer.vue` rating/favorite/culling | DONE | keys 1–5/0/f/p/x/u + buttons; XMP auto-writeback verified (`/tmp/settings-fixture.db` id 694 DB/sidecar; off unchanged sha). |
| VIEW-07 | `MediaViewer.vue` video controls | PARTIAL | poster/video surface, play/pause/seek/step/volume/mute controls + keys; `/tmp/lap-rune-video-seek-dragged.png`; real-window AVFoundation readiness caveat remains (headless `Video: Loading` vs packaged Ready earlier). |
| VIEW-08 | `MediaViewer.vue` slideshow/compare | PARTIAL | slideshow + compare seams/buttons and CLI env interval; no Lap interval/transition settings UI. |
| VIEW-09 | `MediaViewer.vue` fullscreen | PARTIAL | fullscreen hides rail/sidebar/info; keys Escape exits; screenshot evidence limited; caption strip must stay outside image in fullscreen (verify below). |
| VIEW-10 | `MediaViewer.vue` background | PARTIAL | `settings-viewer-bg` cycles 主题/黑/深灰/中灰/浅灰/白 and applies to canvas (this batch); verify below. |
| VIEW-11 | `MediaViewer.vue` auto-play/loop video | DONE | `settings-video-loop` toggles Player looping + persists; `auto_play_video` auto-plays a video record once when the viewer opens (Space still pauses): real-window tree on `1.0s / 1.0s` after 1.6s (`/tmp/lr/shots/p1-autoplay-on.png`) vs off `0.0s / 1.0s` (`/tmp/lr/shots/p1-autoplay-off.png`); fixture `/tmp/lr/video-fixture.db`. |
| VIEW-12 | `MediaViewer.vue` image navigator/histogram/sharpness grid | PARTIAL | histogram + AF overlay/fallback exist; navigator view modes/size/sharpness grid MISSING. |
| VIEW-13 | `MediaViewer.vue` original preview/RAW | PARTIAL | cached ffmpeg 1600px original preview toggle; RAW decoded proxy + 50MP soak (`/tmp/lap-50mp.jpg`, `image_soak_frames=8 p50 8.72ms max 9.65`); real camera RAW fixture absent. |
| VIEW-14 | `MediaViewer.vue` compare | PARTIAL | compare mode seam/toggle; screenshot `/tmp/lap-rune-viewer-filmstrip-exif.png` shows chrome; no full side-by-side/zoom-sync verification. |
| VIEW-15 | `ImageView` keyboard shortcuts | PARTIAL | Escape/arrows/Space/./,/,± zoom/rotate? subset verified; full Lap shortcut matrix in §14. |

## 4. 搜索

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| SEARCH-01 | `Search` view / `search` command | DONE | real text input + `search_file_ids` LIKE name/title/desc/tags; scripted `00002` → `Results: 1`; `/tmp/lap-rune-search.png`. |
| SEARCH-02 | Semantic/CLIP search | DONE | async `SemanticSearchJob` worker, progress/cancel controls; verified `搜索中…`/`取消`, done 200 results `#1 0.307 LTM03190.ARW`; `/tmp/lap-rune-semantic-search.png`. Caveat: cancel only discards after inference returns. |
| SEARCH-03 | `settings.imageSearch.model/thresholdIndex` | PARTIAL | 搜索 tab model selector (English/multilingual-unavailable) + threshold selector persist; threshold now filters semantic results: strict threshold 0 → `语义搜索: 0 个结果` (`/tmp/settings-search-threshold-0.png`), standard 2 → `语义搜索: 93 个结果` (`/tmp/settings-search-threshold-2.png`) on official-copy fixture; multilingual download/search still missing. |
| SEARCH-04 | `similarPhotos` grouping threshold | DONE (subset) | 搜索 tab `similar_group_threshold` + `扫描相似` runs `lap_core::group_similar_images` over the first 400 embedded files with Lap thresholds `[0.97,0.93,0.90,0.85]`, writing `similarity_scans/groups/group_items`; real-window results 0.93 → `80 组 / 209 个文件`, 0.90 → `67 组 / 332 个文件`, 0.85 → `22 组 / 396 个文件` (`/tmp/lr/shots/p1-similar-{093,090,085}.png`; matches numpy ground truth); subset: single-link grouping over first 400 embedded files, Lap's similar-view/graph clustering not ported. |
| SEARCH-05 | face recognition toggle/threshold | DONE (subset) | face detection/embedding/scan jobs + `face_enabled` gating (false → `人脸识别已关闭...` `/tmp/settings-face-off.png`; true → `人物 2 Alice/Bob` `/tmp/settings-face-on.png`); `face_cluster_threshold` + `运行聚类` runs `lap_core::cluster_face_embeddings` (Lap epsilons `[0.35,0.45,0.55,0.65]`, single-link greedy) assigning `faces.person_id` / `人物 N` persons; real-window 0.55 → `2 组 · 分配 8 张脸 · 共 4 人`, 0.35 → `4 组 · 分配 8 张脸 · 共 6 人` (`/tmp/lr/shots/p1-face-{055,035}.png`, DB `/tmp/lr/face-fixture.db` persons 人物 1–4); subset of Lap's graph clustering. |
| SEARCH-06 | Smart/arbitrary query rules | PARTIAL | FileFilter subset; arbitrary `SmartQueryParams` rule DSL documented gap (`#4/#5`, `command-inventory.md`). |

## 5. 相册 / 文件夹 / 合集 / 标签 / 日期 / 人物 / 地图 / 相机

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| RAIL-01 | `AlbumList.vue`, `AlbumFolder.vue`, `AlbumEdit.vue` | PARTIAL | album rail view filters files (`album_file_ids`); album admin dialog create/rename/delete/reorder/cache cleanup via real forms verified prior (`#5`), GUI typed proof; missing full Lap album edit/cover UI. |
| RAIL-02 | `AlbumFolder.vue` folder create/rename/move/delete | PARTIAL | quick/admin forms + backend ops wired; verified folder create/rename/move on `/tmp/folder-safe.db`; missing drag/drop folder tree and full dialog flows. |
| RAIL-03 | `CollectionTray.vue`, `AddToCollectionDialog.vue` | PARTIAL | collections rail view + admin create/rename/delete/add/remove/clear/reorder and typed form proof; missing dedicated multi-select add-to-collection dialog UX? backend op exists; mark PARTIAL until dialog parity. |
| RAIL-04 | `Calendar.vue`, `CalendarMonthly.vue`, `CalendarDaily.vue` | PARTIAL | calendar rail view months/day navigation + screenshots `/tmp/lap-rune-calendar.png`; missing year view/range picker parity and calendarSort setting. |
| RAIL-05 | Tag rail / tag editor | PARTIAL | tags rail view, tag admin create/rename/move/delete/attach, typed forms, XMP tag writeback; screenshot `/tmp/lap-rune-tags.png`; missing full drag/tag edit dialog and tagSort setting. |
| RAIL-06 | `Person.vue` people view | PARTIAL | people rail list/counts + backend rename/merge/delete/faces; screenshot `/tmp/lap-rune-people.png`; no face cluster UI/management beyond backend. |
| RAIL-07 | `MapView.vue`, `PhotoMapView.vue` | PARTIAL | map view pan/zoom/pins/tiles offline; screenshots `/tmp/lap-rune-map-pins.png`, `/tmp/lap-rune-light-map.png` (avg lum 223.9); missing online providers (global/Tianditu), token setting, map theme, marker size setting. |
| RAIL-08 | `Camera.vue`, `Location.vue` | PARTIAL | camera/lens filter rail view (`ILCE-7RM5` → 4000 files, `/tmp/lap-rune-rail-camera-filtered.png`); Location view and cameraSort/locationSort settings missing. |

## 6. 设置（exhaustive from Lap `src-vite/src/views/Settings.vue` + `stores/configStore.js:152-243`）

Lap settings tabs: General 0, Grid 2, Viewer 3, RAW 4, Metadata 9, Search 5, Advanced 6, Shortcuts 7, About 8. Lap Rune now renders Lap's 9 real tabs (`settings-tab-0..8`: 通用/浏览/查看器/RAW/元数据/搜索/高级/快捷键/关于) inside the scrollable settings dialog; active tab persisted as `settings_tab`. Real-window screenshots: `/tmp/settings-tab-{0-general,1-grid,2-viewer,3-raw,4-metadata,5-search,6-advanced,7-shortcuts,8-about}.png`, light `/tmp/settings-tab-general-light-font.png`, advanced map token `/tmp/settings-tab-advanced-token.png`. Persistence fixture `/tmp/settings-tabs.json` verified `appearance:light`, `font_scale:1.10`, `face_enabled:"true"`, `default_creator:"Rune Author"`, `map_token:"tok-test"`, `settings_tab:6`. Stored-only rows (marked PARTIAL) have real selectors/inputs persisted in `settings_extra` and explanatory labels where network/model/UI effect is not wired; no fake behavior claimed.

| ID | Lap setting / label | Default | Persistence key | Effect | Lap Rune status / evidence |
|---|---|---|---|---|---|
| SET-01 | Settings tabs (General/Grid/Viewer/RAW/Metadata/Search/Advanced/Shortcuts/About) | tabIndex 0 | `settings_tab` (Rune) | tab navigation | DONE: 9 real Lap tabs (`settings-tab-0..8`) rendered with active highlight; tab persisted (`settings_tab`) and restored on restart; screenshots `/tmp/settings-tab-0-general.png` .. `/tmp/settings-tab-8-about.png`. |
| SET-02 | Language (`language`) | `en` | `language` (Rune) | UI locale | PARTIAL: `settings-language` selector persists 8 locale choices; UI strings remain Chinese (explanatory label); no locale catalog migration. |
| SET-03 | `languageInitialized` | false | `language_initialized` (Rune) | first-run language init | PARTIAL: key stored in settings_extra; language selection exists; no system-language first-run init. |
| SET-04 | Date/time format (`dateTimeFormat`) | 0 follow system | `date_time_format` (Rune) | date formatting locale | PARTIAL: `settings-date_time_format` selector persists follow-system/follow-language; fixed date_string formatter still used. |
| SET-05 | Appearance (`appearance`) | 1 dark | `appearance` (Rune) | light/dark/system | PARTIAL: light/dark pill persisted (`settings-theme`); follow-system missing; light screenshots `/tmp/lap-rune-light-*.png`. |
| SET-06 | Light theme (`lightThemeId`) | `light` | `light_theme_id` (Rune) | theme selection | PARTIAL: selector stores `Lap 默认` only; no additional light theme catalog. |
| SET-07 | Dark theme (`darkThemeId`) | `dark` | `dark_theme_id` (Rune) | theme selection | PARTIAL: selector stores `Lap 默认` only; no additional dark theme catalog. |
| SET-08 | `customThemes` / ThemeEditor | `{}` | `custom_themes` (Rune) | per-theme color overrides | PARTIAL: selector present + key stored (`未编辑`); no theme editor dialog. |
| SET-09 | Font scale (`scale`) | 1 | `font_scale` (Rune) | root font-size scale | DONE: `settings-font-scale` cycles 0.8..1.2, updates `FONT_SCALE_BITS` applied to `ui_label` (observable 1.1×); persisted `font_scale:1.10`, restart label `1.1×`; light screenshot `/tmp/settings-tab-general-light-font.png`. Labels only (text inputs fixed size) noted. |
| SET-10 | Show tooltips (`showToolTip`) | true | `show_tool_tip` (Rune) | hover tooltip | PARTIAL: toggle persists in settings_extra; hover tooltip layer not implemented. |
| SET-11 | Display status bar (`showStatusBar`) | true | `show_status_bar` (Rune) | hides/shows status bar | DONE: `settings-status-bar` toggle persists (`show_status_bar:false`), restart hides status line (`START_HAS_STATUS False`); `/tmp/settings-grid-effect.png` no bottom status bar. |
| SET-12 | Status bar fields (`statusBarFields`) | null | `status_bar_fields` (Rune) | customize fields | DONE (migrated subset): selector persists 默认/详细; detail mode observed in tree `☰ 10000 个文件 172... ★0 6336×8974` and screenshot `/tmp/settings-behavior-grid.png`; custom field picker dialog still absent. |
| SET-13 | File delete behavior (`fileDeleteBehavior`) | `trash` | `file_delete_behavior` (Rune) | trash vs permanent | PARTIAL: selector persists 移到回收站/永久删除; dialog-confirm label+decision now follows setting (code, unobserved dialog screenshot); persistent-delete still requires explicit confirmation flow polish. |
| SET-14 | `debugMode` | false | `debug_mode` (Rune) | debug diagnostics | PARTIAL: toggle persists; diagnostics UI not wired (CLI `--diagnostics`). |
| SET-15 | Folder sort (`folderSort`) | 0 name asc | `folder_sort` (Rune) | folder tree order | PARTIAL: selector persists 4 modes; folder tree order still fixed. |
| SET-16 | Calendar sort (`calendarSort`) | 0 taken asc | `calendar_sort` (Rune) | calendar grouping sort | DONE (subset): real-window calendar rail asc header `2025 年 4 月` (`/tmp/settings-sort-calendar-asc.png`) vs desc `2026 年 12 月` (`/tmp/settings-sort-calendar-desc.png`); created/modified sort modes still unavailable (odd modes reverse taken). |
| SET-17 | Tag sort (`tagSort`) | 0 name asc | `tag_sort` (Rune) | tag order | DONE: selector persists 4 modes; tag rail sorts by chosen mode (name asc/desc, count asc/desc); mode 1 real-window tree `酸奶 选中 小小张 媛媛 出片 tif` matches DB name-desc query; screenshot `/tmp/settings-behavior-tags-sorted.png`; fixture `/tmp/b2.json`. |
| SET-18 | Location sort (`locationSort`) | 0 | `location_sort` (Rune) | location order | PARTIAL: selector persists 4 modes; Location view not migrated. |
| SET-19 | Person sort (`personSort`) | 0 | `person_sort` (Rune) | person order | DONE: real-window people rail asc `Alice 2 个文件 · Bob 1 个文件` (`/tmp/settings-sort-people-asc.png`) vs desc `Bob 1 个文件 · Alice 2 个文件` (`/tmp/settings-sort-people-desc.png`); fixture `/private/tmp/settings-fixture.db`. |
| SET-20 | Camera/lens sort (`cameraSort`) | 0 | `camera_sort` (Rune) | camera order | DONE: real-window screenshots parsed — asc `/tmp/settings-sort-camera-asc.png`: camera cards `未知相机 34, Insta360 ONER.FixFrame 2, SONY 1, SONY ILCE-7CR 11641, SONY ILCE-7RM5 4000`; count-desc `/tmp/settings-sort-camera-count.png`: `SONY ILCE-7CR 11641, SONY ILCE-7RM5 4000, 未知相机 34, Insta360 2, SONY 1` and lenses `28-45mm 4833, Sony FE 24mm 2655, ----- 2326, 16-28mm 2010, 50mm 1626`; fixture `/private/tmp/lap-official-copy.db`. |
| SET-21 | Show subfolder files (`showSubfolderFiles`) | false | `show_subfolder_files` (Rune) | include subfolder files | PARTIAL: toggle persists; subfolder file inclusion behavior not wired. |
| SET-22 | Group RAW+JPEG (`groupRawJpegPairs`) | false | `group_raw_pairs` (Rune) | raw pairing display | DONE (subset): `apply_filters` collapses same-folder same-stem RAW+JPEG pairs into one tile when on — fixture `/tmp/lr/rawpair-fixture.db`: off `☰  24 个文件`, on `☰  21 个文件` (`/tmp/lr/shots/p2-pair-off.png`, `p2-pair-on-jpeg.png`); subset: display-level pairing within loaded records (no DB group writes; ops act on the surviving record). |
| SET-23 | RAW pair display source (`rawPairDisplaySource`) | `jpeg` | `raw_pair_display_source` (Rune) | jpeg/raw when grouped | DONE (subset): 0 JPEG / 1 RAW picks the surviving record of a grouped pair — status bar `0000pair.jpg` vs `0000pair.ARW` (`/tmp/lr/shots/p2-pair-on-jpeg.png`, `p2-pair-on-raw.png`). |
| SET-24 | RAW preview source (`rawPreviewSource`) | `embedded` | `raw_preview_source` (Rune) | embedded/rendered/brightened | PARTIAL: selector persists 嵌入/渲染/提亮; decoder path still embedded/proxy. |
| SET-25 | Thumbnail quality (`thumbnailSize`) | 512 | `thumbnail_quality` + `grid_size` (Rune) | 256/512/1024 quality | DONE (subset): `thumbnail_quality` is the longest side the grid decodes cache thumbnails at (Lap `thumbnailSize` → `get_file_thumb` size); real window, 1024 px cache thumbs in 472 pt tiles at 2x: Laplacian variance 256 px → 158.8, 512 px → 614.0, 1024 px → 1826.6 (`/tmp/lr/rect/tq-{256,512,1024}.png`, `tq-results.json`); in-UI pill cycle 1024→256 re-renders at 158.8 (`缩略图清晰度: 256 px 已保存`, `tq-ui-cycle.png`). Subset: Lap regenerates the thumbnail cache at that size, Rune only decodes existing cache thumbs (1024 shows once the cache holds larger thumbs). |
| SET-26 | Map provider (`mapProvider`) | `global` | `map_provider` (Rune) | global/Tianditu | PARTIAL: selector persists 全局(离线)/天地图(未联网)+explanatory label; provider tile network not implemented. |
| SET-27 | Tianditu token (`tiandituToken`) | `''` | `map_token` (Rune) | map auth token | PARTIAL: `settings-map-token-apply` TextEdit+apply persists non-empty `map_token` verified (`/tmp/settings-tab-advanced-token.png`); network tiles not implemented. |
| SET-28 | Map marker size (`mapMarkerSize`) | 64 | `map_marker_size` (Rune) | map pin size | PARTIAL: selector persists 4 presets; map pin size not applied yet. |
| SET-29 | Map theme (`mapTheme`) | 0 standard | `map_theme` (Rune) | standard/satellite | PARTIAL: selector persists 标准/卫星(离线); no satellite tiles. |
| SET-30 | Grid size position (`grid.sizePosition`) | 0 | `settings.grid.sizePosition` | zoom slider | PARTIAL: toolbar +/- grid size 150–330 persisted (`grid_size`); no slider. |
| SET-31 | Grid style (`grid.style`) | 0 card | `grid_style` (Rune) | card/tile/justified/masonry | PARTIAL: selector persists 4 styles; grid still renders standard grid (list is separate view toggle). |
| SET-32 | Grid view mode (`grid.viewMode`) | `grid` | `settings.grid.viewMode` | grid/filmstrip/map | PARTIAL: grid/list/map toggle; list is not Lap filmstrip. |
| SET-33 | Grid scaling (`grid.scaling`) | 1 Crop to Fill | `grid_scaling` (Rune) | Fit/Fill/Stretch | DONE: same 1504×816 window, first tile rect [302,62,472,410] pt (headless tree) and real window `screencapture -l` at 2x — Fit image rect 472×354 pt at (302,90) (28 pt letterbox top/bottom), Fill 472×410 at (302,62) with corr 0.9998 vs centre-crop / 0.9382 vs stretch, Stretch 472×410 at (302,62) with corr 0.9997 vs stretch / 0.9375 vs centre-crop (`/tmp/lr/rect/grid-{fit,fill,stretch}-real.png`, `results.json`). |
| SET-34 | Thumbnail corners (`grid.thumbnailCorners`) | 0 follow theme | `grid_square_corners` (Rune) | square vs rounded corners | DONE: `settings-grid-corners` wired + persists (`grid_square_corners:true`), restart label `直角`; `/tmp/settings-grid-effect.png` shows square tile corners. |
| SET-35 | Grid spacing (`grid.spacing`) | 1 Comfortable | `grid_spacing` (Rune) | 6/10/14 gap + stride | DONE: `settings-grid-spacing` wired + persists (`grid_spacing:2`), restart label `宽松`; `/tmp/settings-grid-effect.png` shows wide 14px gaps/stride. |
| SET-36 | Primary grid label (`grid.labelPrimary`) | 1 Name | `grid_label_primary` (Rune) | card label | PARTIAL: selector persists 无/文件名; tile still always shows name. |
| SET-37 | Secondary grid label (`grid.labelSecondary`) | 3 Dimension | `grid_label_secondary` (Rune) | secondary label | DONE (migrated subset): selector persists 无/名称/尺寸; dimension mode observed in tile tree `JPG 172...jpg 6336×8974` + screenshot `/tmp/settings-behavior-grid.png`. |
| SET-38 | Thumbnail badge (`grid.thumbnailBadge`) | 0 empty | `thumbnail_badge` (Rune) | format/ISO/shutter/etc badge | PARTIAL: selector persists 7 choices; file-format mode observed (`JPG` badge in tile tree + `/tmp/settings-behavior-grid.png`); ISO/shutter/aperture/focal/exposure badge data not wired yet. |
| SET-39 | Hover info tooltip (`grid.hoverInfoTooltip`) | false | `hover_info_tooltip` (Rune) | tooltip on grid hover | DONE (subset): tile `on_hover_change` + `tx.wake_after(ZERO)` updates `grid-hover-tooltip` overlay (name·W×H·type); real-window tree `95 text 1961751965990_.pic_hd.jpg · 3500×2333 · 图像`, screenshot `/tmp/settings-behavior-hover2.png`; fixture `/tmp/b3.json`. Position fixed near grid top-left, not pointer-following. |
| SET-40 | Filmstrip preview position (`grid.previewPosition`) | 1 bottom | `preview_position` (Rune) | viewer preview placement | PARTIAL: selector persists 顶部/底部/左侧/右侧; preview stays bottom. |
| SET-41 | Viewer fit mode (`imageFitMode`) | `fit` | `image_fit_mode` (Rune) | fit/shrink | DONE (subset): `viewer_fit_box` applies Lap `shrink` (never enlarge past actual pixels, 1 image px per device px): a.jpg 1000×750 in a 760×520 box — fit renders 693.5×519.5 pt at (404.5,107.5), shrink 500×374.5 pt at (501,180) (headless layout rect 500×375, `/tmp/lr/rect/viewer-{fit,shrink}-real.png`, `results.json`). Subset: shrink uses record pixel dimensions and a fixed 2 device px per point, not the decoded preview size. |
| SET-42 | Mouse wheel mode (`mouseWheelMode`) | 1 zoom | `mouse_wheel_mode` (Rune) | wheel prev/next vs zoom | DONE: viewer canvas `on_wheel` honors mode; zoom mode real-window 100%→133% (`/tmp/settings-behavior-viewer-zoom.png`), prev/next mode record 5/10000→9/10000 (`/tmp/settings-behavior-wheel-prevnext.png`); fixture `/tmp/b2w.json`. |
| SET-43 | Slideshow interval (`slideShowInterval`) | 1s | `slideshow_interval_ms` (Rune) | 1/3/5/10/30/60s | DONE (subset): viewer `s` toggles slideshow; `poll_slideshow` now returns redraw on tick; real-window 1000 ms interval advanced `5/10000` → `8/10000` in 2.4s with status `幻灯片: 播放中 · 1000 ms` (`/tmp/settings-slideshow.png`); transition animation still not wired. |
| SET-44 | Slideshow transition (`slideShowTransition`) | 0 Slide | `slideshow_transition` (Rune) | Slide/Fade/None | PARTIAL: selector persists 3 modes; transition animation not wired. |
| SET-45 | Navigator view mode (`navigatorViewMode`) | 0 Auto | `navigator_view_mode` (Rune) | Auto/Always/Hide | PARTIAL: selector persists 3 modes; navigator panel not wired. |
| SET-46 | Navigator view size (`navigatorViewSize`) | 240 | `navigator_view_size` (Rune) | 160/240/320/400 | PARTIAL: selector persists 4 sizes; navigator panel not wired. |
| SET-47 | Navigator sharpness grid (`navigatorSharpnessGrid`) | false | `navigator_sharpness_grid` (Rune) | grid overlay | PARTIAL: toggle persists; navigator panel not wired. |
| SET-48 | Viewer background (`viewBackground`) | 0 default | `view_background` (Rune) | theme/black/grays/white | DONE: `settings-viewer-bg` wired + persists (`view_background:1`), restart label `黑色`; `/tmp/caption-bg-black.png` shows black canvas while caption strip stays outside image area. |
| SET-49 | Auto-play video (`autoPlayVideo`) | true | `auto_play_video` (Rune) | auto play on open | DONE: toggle persists; viewer auto-plays video record on open — real-window `1.0s / 1.0s` (on) vs `0.0s / 1.0s` (off), `/tmp/lr/shots/p1-autoplay-{on,off}.png`. |
| SET-50 | Loop video (`loopVideo`) | false | `video_loop` (Rune) | Player looping | PARTIAL: `settings-video-loop` wired + persists (`video_loop:true`), restart label `开`; `Player::set_looping` initialized/toggled; live looping playback frame not separately observed. |
| SET-51 | External apps image/video (`externalApps`) | empty | `external_apps` (Rune) | default app mapping | DONE (subset): advanced editor TextEdit/添加/清空/list; add persisted `/usr/bin/true` (`/tmp/b3.json`, `/tmp/settings-advanced-behavior.png`); `configured_external_program` used by viewer `e` shortcut and external-open actions; real-window viewer `e` produced `ExternalOpen: spawned ...` in info panel (`/tmp/settings-external-open.png`); shared image/video list, env override first. |
| SET-52 | Image search model (`imageSearch.model`) | 0 English | `image_search_model` (Rune) | default/multilingual model | PARTIAL: selector persists 默认(英文)/多语言(未下载)+explanatory label; multilingual model download/search not wired. |
| SET-53 | Image search threshold (`imageSearch.thresholdIndex`) | 2 Standard | `image_search_threshold` (Rune) | similarity cutoff | DONE: selector persists 4 cutoffs and filters semantic results (`>= [0.32,0.29,0.26,0.255]`); real-window fixture query 人像: strict 0 → `语义搜索: 0 个结果` (`/tmp/settings-search-threshold-0.png`), standard 2 → `语义搜索: 93 个结果` (`/tmp/settings-search-threshold-2.png`). |
| SET-54 | Similar-photo grouping threshold (`similarPhotos.groupingThresholdIndex`) | 1 Strict | `similar_group_threshold` (Rune) | grouping strictness | DONE: selector persists 4 levels; `扫描相似` runs `group_similar_images` with `[0.97,0.93,0.90,0.85]` → real-window 0.93 `80 组 / 209 文件`, 0.90 `67 / 332`, 0.85 `22 / 396` (`/tmp/lr/shots/p1-similar-*.png`). |
| SET-55 | Face recognition enabled (`face.enabled`) | false | `face_enabled` (Rune) | enable face search | DONE (subset): toggle persists and gates people view; false shows `人脸识别已关闭（搜索设置中开启「启用人脸识别」）` (`/tmp/settings-face-off.png`), true shows `人物 2 Alice/Bob` (`/tmp/settings-face-on.png`); cluster threshold effect still PARTIAL. |
| SET-56 | Face cluster threshold (`face.clusterThresholdIndex`) | 2 Medium | `face_cluster_threshold` (Rune) | cluster cutoff | DONE: selector persists 4 levels; `运行聚类` runs `cluster_face_embeddings` with `[0.35,0.45,0.55,0.65]` → real-window 0.55 `2 组 · 共 4 人`, 0.35 `4 组 · 共 6 人` (`/tmp/lr/shots/p1-face-*.png`). |
| SET-57 | Import XMP sidecars (`importXmpSidecars`) | true | `import_xmp_sidecars` (Rune) | sidecar import | PARTIAL: toggle persists (`import_xmp_sidecars`); import pipeline still always-on; no gating wired. |
| SET-58 | Default creator (`defaultCreator`) | `''` | `default_creator` (Rune) | metadata default | DONE: settings value prefills metadata dialog (`输入作者 Default Author`, `/tmp/settings-metadata-defaults.png`) and save writes XMP `<dc:creator><rdf:Seq><rdf:li>Default Author</rdf:li></rdf:Seq></dc:creator>` to sidecar (fixture `/tmp/b9.db`, file 694 stem sidecar). |
| SET-59 | Default copyright (`defaultCopyright`) | `''` | `default_copyright` (Rune) | metadata default | DONE: settings value prefills metadata dialog (`输入版权 Copyright Default`, `/tmp/settings-metadata-defaults.png`) and save writes XMP `<dc:rights><rdf:Alt><rdf:li xml:lang="x-default">Copyright Default</rdf:li></rdf:Alt></dc:rights>` to sidecar. |
| SET-60 | XMP auto-write (Lap runtime `set_xmp_auto_write`) | false | `xmp_auto_writeback` (Rune) | write sidecar on edits | DONE: `settings-xmp`, fixture proof DB/sidecar + off unchanged. |
| SET-61 | Viewer original preview (Rune-specific seam) | true | `viewer_original` | ffmpeg 1600px original preview | DONE: `settings-viewer-original`; `/tmp/lap-rune-viewer-zoom.png`. |
| SET-62 | Storage DB path (`advanced.data_storage`) | app default | `db_storage_dir`, `library_path` | live DB switch | DONE: `settings-db-apply` live switch `/tmp/five-db-new/library.db` → 3 files; invalid path rejected; `/tmp/lap-rune-live-storage-switch.png`. |
| SET-63 | Thumbnail cache path (`advanced.thumbnail_cache`) | app default | `thumbnail_cache_dir` | live cache switch | DONE: `settings-cache-apply` label/persistence verified `缓存已切换: /tmp/settings-cache-new`; invalid path rejected; honest: state/persistence proof, not pixel diff. |
| SET-64 | Thumbnail cache cleanup (`advanced.thumbnail_cache.cleanup`) | — | — | remove unused cache | DONE: advanced `settings-cache-clean` opens Lap-style confirmation modal (`确认清理缓存`, target cache path, `/tmp/settings-cache-confirm.png`), confirm runs cleanup and returns to settings with result; fixture `/tmp/settings-cache-new` `缓存清理: removed_files=0 bytes=0 orphan_rows=0 kept=0` (`/tmp/settings-cache-clean-result.png`). |
| SET-65 | Database backup/restore (`BackupDialog`, `RestoreDialog`) | — | — | DB backup/restore | DONE (inline subset): advanced tab backup/restore path fields + 备份/恢复 buttons; real-window fixture: `备份完成: db=78151680 bytes cache_files=0 cache_bytes=0 -> /tmp/lap-rune-backup` (`/tmp/settings-backup-result.png`), `恢复完成: db=78151680 ... -> /tmp/lap-rune-restore` (`/tmp/settings-restore-result.png`), files exist; no separate Lap-style modal dialogs and empty-cache fixture (cache_files=0). |
| SET-66 | One-click official Lap import (`ImportOfficialLapDialog`) | — | `libraries-changed` | import official library copy | DONE: settings row polls official Lap process, disabled while running; backend copy/DB snapshot/cache merge verified prior; owner use pending. |
| SET-67 | AI required models status/download/cancel | 5 bundled models | — | model status + download progress | DONE: `present=5/5`, in-flight progress screenshot `/tmp/lap-rune-ai-progress.png` (`0.1/1.0 MB 14%`), cancel `/tmp/lap-rune-ai-cancelled.png`, done `/tmp/lap-rune-ai-progress-done.png`, unknown length `/tmp/lap-rune-ai-indeterminate.png`. |
| SET-68 | Map provider settings UI | — | same as SET-26/27 | provider/token | PARTIAL: 浏览 tab provider/marker/theme selectors + 高级 tab token TextEdit/apply all wired/persisted with offline explanatory labels. |
| SET-69 | Diagnostics/debug mode | — | same as SET-14 | debug info | PARTIAL: 高级 tab debug toggle persists; diagnostics UI still CLI `--diagnostics` only. |
| SET-70 | Shortcuts viewer page (`SHORTCUTS`) | — | — | shortcut reference | DONE: 快捷键 tab renders Lap reference sections (global/browse/viewer/file/metadata) with key rows; screenshot `/tmp/settings-tab-7-shortcuts.png`; honest note marks partially unwired combos. |
| SET-71 | About page (`SettingsAbout.vue`) | — | — | version/commit/license/links | PARTIAL: 关于 tab shows version/commit/models/DB/updater-disabled + repo/issues/privacy text; missing build time/license clickable links; screenshot `/tmp/settings-tab-8-about.png`. |

## 7. 导入 / 元数据 / 删除 / 重命名 / 库切换 / 对话框

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| DLG-01 | `ImportOrganizeDialog.vue` | PARTIAL | quick dialog 1 import copy/move destination fields + `run_import_dialog`; script/tree evidence; missing full organize preview/conflict choices. |
| DLG-02 | `FileConflictDialog.vue` | PARTIAL | backend no-overwrite safe copy seam; no full conflict dialog UI. |
| DLG-03 | `EditMetadataDialog.vue` / `FileInfoFieldsDialog.vue` | PARTIAL | metadata title/description/rating dialog save + DB proof `(4,'TypedTitle','Test')`; missing full Lap fields/custom field toggles. |
| DLG-04 | `FileDeleteDialog.vue` | PARTIAL | delete confirm + permanent two-step + trash + XMP sidecar move; sidecar trash proof `/tmp/trash-xmp-out/...jpg.xmp`; no configurable fileDeleteBehavior setting. |
| DLG-05 | `BatchRenameDialog.vue` | PARTIAL | rename preview dry-run / batch rename backend + `apply_batch_rename`; no full batch-rename dialog UI. |
| DLG-06 | `AddToCollectionDialog.vue` | PARTIAL | collection admin add/remove files; no dedicated multi-select dialog. |
| DLG-07 | `AlbumRelinkDialog.vue` | DONE | relink preview + confirm wired; official-copy fixture `updated_folders=351`; quick dialog 8 rows verified. |
| DLG-08 | `ExternalAppsDialog.vue` | PARTIAL | inline Advanced-tab editor (TextEdit + 添加/清空 + configured list) replaces standalone dialog; add `/usr/bin/true` persisted `/tmp/b3.json`; viewer `e` runtime `ExternalOpen: spawned ...` (`/tmp/settings-external-open.png`); single shared list, no per-type picker. |
| DLG-09 | `DedupSettings.vue` / `DedupPane.vue` | PARTIAL | duplicate counts + similar scan backend; no dedup pane/settings UI. |
| DLG-10 | `BackupDialog.vue`, `RestoreDialog.vue` | PARTIAL | backend backup/restore seam; no dialogs. |
| DLG-11 | `ChangeLocationDialog.vue` | PARTIAL | no dedicated dialog; Advanced tab DB/cache path live apply verified (`/tmp/settings-cache-new`) + backend cache migration count/migrate/reject overlap-symlink/cancel; no migration preview/cancel UI. |
| DLG-12 | `StatusBarFieldsDialog.vue` | PARTIAL | no field-picker modal; `status_bar_fields` selector persists default/detailed, detail mode observed tree `☰ 10000 个文件 ... ★0 6336×8974` (`/tmp/settings-behavior-grid.png`); custom per-field toggles missing. |
| DLG-13 | Theme editor dialog | DONE (subset): light/dark selectors + theme IDs persist; added `theme_accent` 5-color palette (紫/蓝/绿/橙/红) applied live through `ACCENT_HUE_BITS` and persisted; real-window click changed label 紫→蓝, JSON `theme_accent:1`, screenshots `/tmp/settings-theme-before.png` → `/tmp/settings-theme-accent.png` (15,218 px diff); full custom multicolor editor still not built. |
| DLG-14 | `RefreshFileInfoDialog.vue` | PARTIAL | backend refresh info seam; no dialog UI. |
| DLG-15 | `EditCaptureMetadataDialog.vue` | PARTIAL | metadata dialog edits title/description/rating + creator/copyright written to XMP (`/tmp/settings-metadata-defaults.png`); capture EXIF fields (camera/lens/date) are read-only, not edited in dialog. |
| DLG-16 | `IndexRecoveryDialog.vue` | PARTIAL | corrupt/unreadable DB in window startup sets dialog 17 索引恢复 with `数据库无法读取或 quick_check 未通过…`, health check `失败 / 不可读`, buttons `高级备份/恢复` (opens Advanced tab) and `重新检查`; fixture `/tmp/corrupt.db` screenshot `/tmp/settings-recovery-dialog.png`. Automatic repair (Lap reindex/fix path) is not implemented — recovery stays manual via backup/restore; kept PARTIAL per owner/coordinator. |
| DLG-17 | ImportOfficialLapDialog | DONE | Settings import row + backend copy/snapshot/collision/abort verified; quick dialog UI present. |
| DLG-18 | Library switch / add / edit / remove dialog | PARTIAL | library list/switch/relink + `LibraryStore` backend; settings row; no full Lap library manager UI? switch dialog rows verified with fixture; mark PARTIAL for add/edit/hide/reorder UI. |
| DLG-19 | Confirm / two-step delete | DONE | dangerous permanent two-click confirm + backdrop dim; tree proof in #5. |
| DLG-20 | Generic dialog keyboard Escape/cancel | DONE | Escape closes top dialog + viewer/menu; verified import cancel/Escape packaged. |

## 8. 快捷键与鼠标交互（Lap `common/shortcuts.ts` / Settings.vue shortcutSections）

| ID | Lap action(s) | Default Lap shortcut | Lap Rune status / missing |
|---|---|---|---|
| SC-01 | `app.sidebar.toggle` | ⌘B | DONE: ⌘B toggles left sidebar (`sidebar_hidden` persisted, default false); real-window CGEvent ⌘B hides (no `搜索文件夹`/`Default Library`) and shows, JSON true/false (`/tmp/lr/shots/sc2-01-sidebar-hidden.png`). |
| SC-02 | `app.scale.increase/decrease/reset` | ⌘=/⌘-/⌘0 | DONE: `on_key` handles command `=`/`+`, `-`, `0` cycling font_scale 0.8..1.2 / reset 1.0 and persists; real-window CGEvent cmd+= → font_scale 1.1, cmd+- → 1.0, cmd+0 → 1.0 (`/tmp/b11.json`). |
| SC-03 | `app.preferences` | ⌘, | DONE: ⌘, opens settings dialog (通用/主题强调色), Escape closes; real-window CGEvent (`/tmp/lr/shots/sc2-03-prefs.png`). |
| SC-04 | `app.search` | ⌘/ | DONE: ⌘/ opens search screen (`搜索文件名、标题、描述或标签` input), Escape returns to grid; real-window CGEvent (`/tmp/lr/shots/sc2-04-search.png`). |
| SC-05 | `view.zoomIn/zoomOut` (thumbnails) | arrows/± | PARTIAL: grid size toolbar buttons, no full wheel/key matrix parity. |
| SC-06 | `view.previous/next/first/last/pageUp/pageDown` | arrows/Home/End/Page | DONE: viewer ←/→, PageUp/PageDown ±10, Home/End, ⌘↑/⌘↓ first/last; real-window CGEvent `1 / 10000` → `10000 / 10000` → `11 / 10000` (`/tmp/lr/shots/sc2-06-*.png`, `sc2-viewer-0.png`). |
| SC-07 | `view.quickPreview` | Space (content) | DONE (subset): Space in grid (dialog 0, viewer closed) opens selected file in viewer; real-window screenshot `/tmp/settings-quick-preview.png` shows viewer for file 694 at 100%; video Space playback remains. Uses full viewer rather than separate quick-preview overlay. |
| SC-08 | `file.openNewWindow` | ⌘⏎ | INTENTIONAL-DROP (single-window): Rune bridge has one window; multi-window open-new-window shortcut not wired; owner-gated if multi-window is required later. |
| SC-09 | `file.openExternalApp` | ⇧⌘E | DONE: ⇧⌘E opens selected grid/viewer file in configured external program, resolving the on-disk path from the selected record (`original_file_path`, no stale `op_path`); real-window info line `ExternalOpen: spawned pro…` (`/tmp/lr/shots/sc2-09-external-open.png` + `-info-crop.png`). |
| SC-10 | `file.editImage` | ⌘E | DONE: ⌘E follows Lap `file.editImage` — opens selected file in the configured external program (same handler as ⇧⌘E); metadata edit moved to M (`meta.edit`, SC-33) — real-window M opens `编辑元数据` (`/tmp/lr/shots/sc2-33-m-metadata.png`), Escape closes it before the viewer (`sc2-results.json`). |
| SC-11 | `file.searchSimilar` | shortcut from Lap | PARTIAL: similar backend only; UI/hotkey missing. |
| SC-12 | `meta.info` | shortcut from Lap | PARTIAL: info panel toggle button; hotkey not verified. |
| SC-13 | `view.zoomFit`, `meta.rotate`, `meta.rotateCounterclockwise` | viewer keys | DONE: `r`/`]` +90°, `⇧R`/`[` −90°, `0` reset zoom+rotate, `=` zoom in, `z` zoom fit; real-window CGEvent pixel diffs: rotate 90° 948 px changed / back to 0° 0 px / `r` matches 90° 0 px; `=` 958 px / `z` back 0 px (`/tmp/lr/shots/sc2-rotate-*.png`, `sc2-zoom-*.png`). |
| SC-14 | `view.toggleAfAreas` | viewer key | PARTIAL: AF overlay/seam present; toggle key not verified. |
| SC-15 | `view.togglePlayback` | Space | DONE: Space toggles PlaybackState + Player; headless verified `playing=true`. |
| SC-16 | `view.seekBackward/seekForward` | ,/. | DONE: `.`/`,` ±250ms verified `pos=500→0`. |
| SC-17 | `view.cycleBackground` / `view.background*` | viewer keys | DONE: ⇧B cycles `view_background` 0..5 in grid and viewer, persisted (real-window JSON 0→1 grid, 1→2 viewer, `/tmp/lr/shots/sc2-17-grid-bg-1.png`, `sc2-17-viewer-bg.png`); screenshot pixel diff confirms the canvas background change. |
| SC-18 | `view.cycleRawPreview` | viewer key | DONE (subset): viewer `y` cycles/persists `raw_preview_source` 0→1→2 and now changes preview decode: 0 embedded thumbnail, 1 ffmpeg original 1600px preview, 2 brightened eq preview (`-bright` cache); real-window screenshots `/tmp/raw-preview-{0,1,2}.png` crop mean luminance 6.00 → 82.51 → 107.58; video unaffected. |
| SC-19 | `view.toggleFullscreen` | viewer key | DONE: ⌃⌘F toggles viewer fullscreen (hides rail/sidebar/info, caption strip kept), ⌃⌘F again or Escape exits; real-window tree/JSON toggle (`/tmp/lr/shots/sc2-19-fullscreen.png`, `sc2-19-unfullscreen.png`, `sc2-19-fullscreen-tree.txt`). |
| SC-20 | `file.rename` | F2 / Enter | DONE: rename dialog + typed rename proof DB/file updated. |
| SC-21 | `file.moveTo` | ⇧⌘M | PARTIAL: toolbar Move + dialog; hotkey not verified. |
| SC-22 | `file.copy/copyPath/paste` | ⌘C/⌥⌘C/⌘V | PARTIAL: clipboard/paste seam `--paste-text`; file copy/copyPath hotkeys missing. |
| SC-23 | `file.reveal` | ⌘R | DONE: ⌘R runs `lap_core::reveal_path` (macOS `open -R`; `LAP_RUNE_REVEAL_PROGRAM` test seam) on the selected record's path; real-window info line `Reveal: spawned path=/pri…` (`/tmp/lr/shots/sc2-23-reveal.png` + `-info-crop.png`). |
| SC-24 | `file.refreshInfo` | ⇧⌘R | DONE (subset): ⇧⌘R (Lap `file.refreshInfo` default) reloads filters + info line `Refresh: 已重新加载 10000` (`/tmp/lr/shots/sc2-24-refresh.png` + `-info-crop.png`); per-file EXIF refresh (DLG-14) still missing; ⌘R is reveal (SC-23). |
| SC-25 | `file.trash` | ⌘⌫/Del | DONE: Delete opens trash/delete flow; sidecar move verified. |
| SC-26 | `file.deletePermanently` | Lap shortcut | PARTIAL: permanent confirm button; dedicated hotkey not verified. |
| SC-27 | `file.selectAll/selectNone/invertSelection` | ⌘A/⌘D/⌘I | DONE: ⌘A all (已选 10000 项), ⌘D none, ⌘I invert; real-window CGEvent (`/tmp/lr/shots/sc2-27-select-all.png`, `sc2-27-invert.png`, `sc2-results.json`). |
| SC-28 | `meta.favorite` / `+next` | `f` | DONE: `f` favorite + DB/XMP verified (with auto-writeback); Shift variant not verified. |
| SC-29 | `meta.rating.clear` and `meta.rating.one..five` | `0..5` | DONE: keys 1–5/0 rating + DB/XMP verified; Shift advance variant not verified. |
| SC-30 | `meta.culling.pick/reject/unreviewed` | `p/x/u` | DONE: keys P/X/U + DB/sidecar pick/reject verified. |
| SC-31 | `meta.tag` | `t` | DONE: `t` attaches tag; typed fixture `选中` in XMP; full tag edit dialog partial. |
| SC-32 | `meta.collection` | shortcut from Lap | PARTIAL: collection admin dialog; hotkey missing. |
| SC-33 | `meta.edit` | shortcut from Lap | DONE: metadata dialog shortcut/button verified DB `(4,'TypedTitle','Test')`. |
| SC-34 | Grid context menu | right-click | DONE: context menu verified `/tmp/lap-rune-context-menu.png` (subset actions). |
| SC-35 | Multi-select Cmd/Shift, drag/drop | mouse | PARTIAL: Cmd/Shift selection verified `/tmp/lap-rune-bulk-select.png`; real OS drag/drop unverified (`--drop-paths` seam only). |
| SC-36 | Wheel/trackpad scrolling | native wheel | DONE: native scroll viewport, real CGEvent + gate proof (`dcf7b9784d`); rubber-band not automated. |
| SC-37 | Viewer Escape / arrows / filmstrip click | keys/click | DONE: Escape/arrows/filmstrip selection wired; `/tmp/lap-rune-viewer-filmstrip-exif.png`. |
| SC-38 | Shortcut reference UI | Settings Shortcuts tab | DONE: 快捷键 tab renders Lap reference sections as static rows (`/tmp/settings-tab-7-shortcuts.png`); editing/rebinding combos not wired (tracked under SC combos). |

## 9. 拖放 / 原生集成

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| DND-01 | Drag files into app | PARTIAL | `--drop-paths` seam verified dropped=2 accepted=1 rejected=1 imported=1; real Rune window drag/drop not verified. |
| DND-02 | Drag out / drag to folder/sidebar | DONE (subset) | grid tiles carry `El::drag_out` with a `DragItem` of the selected record(s) original paths (all multi-selected records when the tile is in the selection); real CGEvent drag from the Rune window into a Finder window at `/tmp/lr/drop-target`: single tile → `a.jpg` copied, Escape mid-drag → no file, ⌘A (3 selected) → `a.jpg`+`b.jpg`+`small.jpg` copied; info panel `DragOut: 已复制到目标` / `DragOut: 已取消` (`/tmp/lr/rect/dnd-{single,escape,multi}-status.png`, `dnd-results.json`). Subset: copy-only (no move offer), viewer image and sidebar/folder drop targets not wired (in-app drop stays the import handler). |
| DND-03 | Paste file path (`--paste-text`) | PARTIAL | text path classification accepted/rejected verified; GUI paste into app not verified. |
| DND-04 | Launch args / URL handler | DONE | `--handle-arg`, `--open-url` validation verified; no browser spawn. |
| DND-05 | macOS NSOpenPanel / IME | PARTIAL / owner-gated | Rune TextEdit handles text input; native macOS NSOpenPanel not wired (drop-path seam exists); real Pinyin IME remains untested on owner machine. |
| DND-06 | Single-instance / OS file associations | PARTIAL | Finder `-psn_` arg stripped and `--open-url` validation seam exists; single-instance lock and OS file associations not wired (owner-gated packaging). |

## 10. AI 模型 / 搜索 / 人物 / 相似

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| AI-01 | Five required ONNX models status | DONE | `ai_model_status` present=5/5, settings list; packaged probe verified from bundle `Contents/Resources/models`. |
| AI-02 | Model download progress/cancel/atomic | DONE | streaming chunk progress, cancel leaves no temp/dest, SHA-256/manifest parser; `/tmp/lap-rune-ai-progress*.png`, `/tmp/lap-rune-ai-cancelled.png`. No live HTTPS GitHub fetch observed (local HTTP + compiled rustls path verified). |
| AI-03 | CLIP image/text embed + nearest search + similar scan | DONE | `ort` CLIP 512 dims, similar top `1-2:0.9987`, nearest search results verified; async semantic UI `/tmp/lap-rune-semantic-search.png`. |
| AI-04 | Face detect/embed (RetinaFace + MobileFaceNet) + storage | DONE | face self-match 1.0000 vs other 0.7638; `embeds`/`faces` storage; background job + cancel seams. |
| AI-05 | Multilingual image-search model download | PARTIAL: search tab now shows selector + model presence status (`多语言模型状态: 未下载，语义搜索会报模型错误`, `/tmp/settings-multilingual-model.png`); semantic search honors `image_search_model=1` by loading text_model_multilingual.onnx/tokenizer_multilingual.json and produces real error when missing (`/tmp/settings-multilingual-search-error.png`); model not bundled, no download UI/live proof. |
| AI-06 | Image search / similar / face threshold settings UI | DONE (subset) | 搜索 tab selectors persist all; image similarity threshold filters semantic results (strict 0 vs standard 93, `/tmp/settings-search-threshold-{0,2}.png`); face_enabled gates people view (`/tmp/settings-face-{off,on}.png`); similar-group threshold drives real grouping (0.93 → 80 groups/209 files …) and face-cluster threshold drives real clustering (0.55 → 2 groups, 0.35 → 4 groups) (`/tmp/lr/shots/p1-*.png`); multilingual model still unbundled (AI-05). |
| AI-07 | AI indexing counts / background jobs | PARTIAL | AI-indexed counts + jobs (`--job-ai-embed`/`--job-face-index`) wired; full job center/cancel progress UI minimal. |

## 11. 缩略图 / 缓存 / 维护 / 导入 / 备份

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| CACHE-01 | `t_thumbnails` / thumbnail cache | DONE | stats/clean/regen/clear/folder-count/cloud; album 906 proof clean removed 1 file/7B+orphan, regen restored 1, clear 5/29042B; 256px JPEG cache layout. |
| CACHE-02 | Thumbnail cache migration | PARTIAL | backend count/migrate/reject overlap/symlink/cancel; settings has path apply live; no full migration preview/cancel dialog. |
| CACHE-03 | Album/directory indexing | DONE | `index_album_cached` recursive scan + EXIF + thumbs + cancellation; fixture 6 files/6 thumbs; real camera RAW fixture absent (libraw callback compiled). |
| CACHE-04 | Directory thumbnails | PARTIAL | `generate_directory_thumbnails` 5/5 with HEIC callback; no UI trigger/settings row. |
| CACHE-05 | Video cache prepare/clear | PARTIAL | Lap FNV cache path >32KB remux/transcode fallback verified (`prepare_video_cache`); cleanup button only, no cache management UI/setting. |
| CACHE-06 | Database health/access diagnostics | PARTIAL | CLI `--diagnostics` official copy quick_check ok user_version 24 15678 files; no GUI diagnostics page. |
| CACHE-07 | XMP sidecars | DONE | deterministic read/write/import, canonical `<file>.xmp`, shared-stem rejection, RAW+JPEG pair test, trash/rename move, non-ASCII read/import; embedded JPEG/PNG XMP not rewritten (documented limit). |
| CACHE-08 | Backup / restore | DONE | backend `backup_library`/`restore_library` + settings 高级 buttons/fields; temp fixture backup/restore DB 78,151,680 B each, outputs `/tmp/lap-rune-backup/library.db` and `/tmp/lap-rune-restore/library.db` (`/tmp/settings-backup-result.png`, `/tmp/settings-restore-result.png`); restore sets DB/cache edit fields for manual apply; empty-cache fixture (cache_files=0). |
| CACHE-09 | Library switch/import official | DONE | live switch fixture official→bench 10000; settings import official row disabled while official runs; backend snapshot/copy/abort cleanup verified. |
| CACHE-10 | Thumbnail cleanup confirmation dialog | DONE | settings 高级 `settings-cache-clean` opens `dialog 16` confirmation (`确认清理缓存`, shows cache path, Cancel/清理; `/tmp/settings-cache-confirm.png`); confirm runs `clean_unused_thumbnail_cache` and returns to settings with inline result (`removed_files=0 bytes=0 orphan_rows=0 kept=0`, `/tmp/settings-cache-clean-result.png`); CLI `--thumb-maint` remains. |

## 12. 关于 / 更新 / 发布

| ID | Lap source ref | Lap Rune status | Missing bits / verification |
|---|---|---|---|
| META-01 | SettingsAbout product/version/commit | PARTIAL | version 0.5.0-r0 + short commit + models/DB user_version; missing build time/license/links. |
| META-02 | GitHub issues/privacy/sponsor links | DONE (subset): About tab has clickable 仓库/Issues/Privacy buttons (`about-repo/about-issues/about-privacy`) calling `spawn_external_open`; real-window click with LAP_RUNE_OPEN_PROGRAM=/usr/bin/true showed `链接已打开: https://github.com/kamasylvia/lap-rune` (`/tmp/settings-about-links.png`); sponsor link still omitted. |
| META-03 | Updater / update channel | INTENTIONAL-DROP (until R6) | Tauri updater removed; no upstream endpoint/pubkey; fork updater deferred to R6 owner-gated. |
| META-04 | Telemetry | INTENTIONAL-DROP | Aptabase removed; no telemetry. |
| META-05 | Release automation | PARTIAL | `.github/workflows/release-rune.yml` draft workflow_dispatch builds macOS bridge zip draft release; not executed; raw binary placeholder must be real `.app`; owner-gated R6. |
| META-06 | Local bundle / release budget | DONE | `/tmp/lap-rune-manual/Lap Rune.app` rebuilt; `scripts/rune_release_budget.sh` provisional PASS; hashes recorded `#8/#13`; CI green not claimed. |

## Open owner-reported rows

- Behavior pass 17 (2026-12-21): **thumbnail decode size, grid scaling rects, viewer shrink, OS drag-out** — SET-25 `thumbnail_quality` decodes cache thumbnails at 256/512/1024 (Laplacian variance 158.8/614.0/1826.6 at 472 pt tiles); SET-33 Fit/Fill/Stretch exact rects measured in the same window (Fit 472×354 pt letterboxed, Fill/Stretch 472×410, correlation 0.9998/0.9997); SET-41 viewer `shrink` (693.5×519.5 → 500×374.5 pt); DND-02 grid tiles drag out to Finder via Rune `El::drag_out` (single copy, Escape cancel, ⌘A multi 3 files, `DragOut` status). DLG-16 moved back to PARTIAL (automatic repair not implemented). Evidence `/tmp/lr/rect/{tq-,grid-,viewer-,dnd-}*`, `results.json`, `tq-results.json`, `dnd-results.json`; fixtures `/tmp/lr/drag-fixture.db`, `/tmp/lr/drag-src`, `/tmp/lr/thumb-cache`. Counts **103 DONE / 106 PARTIAL / 0 MISSING / 3 INTENTIONAL-DROP** (212).
- Behavior pass 16 (2026-12-21): **Lap shortcut parity + threshold/RAW-pair effects** — SC-01 ⌘B sidebar, SC-03 ⌘,, SC-04 ⌘/, SC-06 Home/End/PageUp/PageDown/⌘↑↓, SC-09 ⇧⌘E external open (fresh path resolve), SC-10 ⌘E editImage external editor (+ M metadata), SC-13 r/⇧R/0/z zoomFit+rotate, SC-17 ⇧B background cycle, SC-19 ⌃⌘F fullscreen, SC-23 ⌘R reveal (`lap_core::reveal_path`), SC-24 ⇧⌘R refresh, SC-27 ⌘A/⌘D/⌘I; Escape now closes a dialog before the viewer. VIEW-11/SET-49 `auto_play_video` auto-plays video on open (real-window `1.0s / 1.0s` on vs `0.0s / 1.0s` off). SEARCH-04/SET-54 similar grouping (`扫描相似`: 0.93 → 80 组/209 文件, 0.90 → 67/332, 0.85 → 22/396), SEARCH-05/SET-56 face clustering (`运行聚类`: 0.55 → 2 组/4 人, 0.35 → 4 组/6 人), AI-06 subset. SET-22/23 RAW+JPEG grid pairing (off 24 文件 → on 21 文件, display source JPEG/RAW picks `0000pair.jpg`/`0000pair.ARW`). Evidence `/tmp/lr/shots/sc2-*.png`, `p1-*.png`, `p2-*.png`; fixtures `/tmp/lr/{sim,face,video,rawpair}-fixture.db`. Counts **100 DONE / 109 PARTIAL / 0 MISSING / 3 INTENTIONAL-DROP** (212).
- `VIEW-03` — viewer caption bar previously sliced through image; fixed by dedicated opaque `viewer-caption-strip` outside clipped `viewer-canvas`; verified fresh photo/zoom+rotate/fullscreen/video screenshots; row flips to DONE this batch.
- Behavior pass 15: DLG-16 recovery dialog — window DB query failure no longer exits; sets dialog 17 索引恢复 (`/tmp/corrupt.db` tree: 索引恢复, 数据库无法读取或 quick_check 未通过, 数据库健康检查: 失败 / 不可读, 高级备份/恢复, 重新检查; `/tmp/settings-recovery-dialog.png`). Counts **81 DONE / 128 PARTIAL / 0 MISSING / 3 DROP** (dialogs 6/14/0/0).
- Behavior pass 14: SC-18 DONE subset — `viewer_image_el` honors `raw_preview_source`: 0 embedded thumb, 1 rendered 1600px, 2 brightened ffmpeg eq preview with separate cache key; screenshots `/tmp/raw-preview-{0,1,2}.png` mean luminance 6.00/82.51/107.58. Counts **80 DONE / 129 PARTIAL / 0 MISSING / 3 DROP** (shortcuts 17/20/0/1).
- Behavior pass 13: AI-05 PARTIAL — `image_search_model` selector + model file presence status; semantic worker loads multilingual model when selected and reports missing tokenizer error (`/tmp/settings-multilingual-model.png`, `/tmp/settings-multilingual-search-error.png`); SC-18 PARTIAL — viewer `y` cycles/persists `raw_preview_source` (JSON 2, `/tmp/settings-raw-preview-cycle.png`), image pixels still use same preview path. Counts **79 DONE / 130 PARTIAL / 0 MISSING / 3 DROP** (AI group 4/3/0/0).
- Behavior pass 12: DLG-13 custom accent live effect — `theme_accent` row in 通用 (`settings-theme_accent`) cycles 5 accent hues, updates `ui_accent()` live and persists (`/tmp/b13.json` `theme_accent:1`, label 紫→蓝, `/tmp/settings-theme-accent.png`, 15,218 px diff vs before); DLG-13 DONE subset (full multicolor editor still limited). Counts **79 DONE / 129 PARTIAL / 1 MISSING / 3 DROP** (dialogs 5/15/0/0).
- Behavior pass 11 / MISSING sweep: 8 remaining MISSING rows reclassified with exact blockers — DLG-13/15/16 PARTIAL (stored settings/no visual theme editor; metadata EXIF read-only; no startup recovery dialog), SC-18 PARTIAL (raw preview selector persists, cycle key unwired), SC-08 INTENTIONAL-DROP (Rune single-window), DND-02/05/06 PARTIAL (drop-in only; NSOpenPanel/IME owner manual; single-instance/OS associations owner-gated); AI-05 remains MISSING (no multilingual model/download). Counts **78 DONE / 130 PARTIAL / 1 MISSING / 3 INTENTIONAL-DROP** (212).
- Behavior pass 10: SC-07 Space grid opens viewer for selected file (`/tmp/settings-quick-preview.png`), SC-10 cmd+E opens metadata editor (`/tmp/settings-cmd-e-metadata.png`), SC-24 cmd+R calls apply_filters (kept PARTIAL, no visible proof). Counts **78 DONE / 123 PARTIAL / 9 MISSING / 2 DROP** (shortcuts 16/20/2/0).
- Behavior pass 9: About links clickable (`about-repo` click → `链接状态: 链接已打开: https://github.com/kamasylvia/lap-rune (/usr/bin/true)`, `/tmp/settings-about-links.png`; Issues/Privacy same handler) and SC-02 font-scale shortcuts via on_key cmd+=/cmd-/cmd0 observed persisted 1.1→1.0→1.0 (`/tmp/b11.json`); META-02 + SC-02 updated (META-02 DONE subset, SC-02 DONE). Counts **76 DONE / 122 PARTIAL / 12 MISSING / 2 DROP** (shortcuts 14/19/5, about 2/2/0).
- Behavior pass 8: metadata defaults wired — `XmpFields` gained `creator`/`rights` read/write (`dc:creator` Seq, `dc:rights` Alt); metadata dialog prefilled from XMP or settings `default_creator`/`default_copyright` (`/tmp/settings-metadata-defaults.png`), save through `--xmp` auto writeback wrote both tags into the canonical/stem sidecar (verified file 694 on `/tmp/b9.db`); SET-58/SET-59 DONE. Counts **74 DONE / 123 PARTIAL / 13 MISSING / 2 DROP** (settings 30/41/0/0).
- Behavior pass 7: camera sort order parsed from screenshots (SET-20 DONE): asc vs count-desc card sequences above; counts **72 DONE / 125 PARTIAL / 13 MISSING / 2 DROP** (settings 28/43/0/0). No code change; binary remains `97605524ef` (bundle `c1141656`).
- Behavior pass 6: semantic threshold applied to `nearest_embeddings` results (strict 0 / standard 93 results observed, `/tmp/settings-search-threshold-{0,2}.png`); `face_enabled` gates people view (off notice `/tmp/settings-face-off.png`, on `人物 2 Alice/Bob` `/tmp/settings-face-on.png`); SET-53 + SET-55 flip DONE, SEARCH-03/05 + AI-06 evidence updated. Counts **71 DONE / 126 PARTIAL / 13 MISSING / 2 DROP** (settings 27/44/0/0).
- Checklist reconciliation (no code change): stale MISSING rows updated from prior implemented evidence: SHELL-08/GRID-08/SC-38 flip DONE; SEARCH-03/SEARCH-04/DLG-08/DLG-11/DLG-12/AI-06/META-02 flip PARTIAL; counts **69 DONE / 128 PARTIAL / 13 MISSING / 2 DROP** (212). Binary/code remains `8f9e001b46` (bundle sha `a2aeaf20...`).
- Behavior pass 5: viewer `e` external-open runtime proof (`/tmp/settings-external-open.png`, status `ExternalOpen: spawned ...` via `/usr/bin/true`); slideshow `s` + interval fix: real-window 1000 ms advanced `5/10000` → `8/10000` (`/tmp/settings-slideshow.png`, `幻灯片: 播放中 · 1000 ms · 8/10000`); SET-43/SET-51 flip DONE (subsets). Counts **66 DONE / 121 PARTIAL / 23 MISSING / 2 DROP** (settings 25/46/0/0).
- Behavior pass 4: calendar/person sort proven with asc/desc real-window screenshots (`/tmp/settings-sort-calendar-{asc,desc}.png`, `/tmp/settings-sort-people-{asc,desc}.png`); camera sort screenshots captured but card order not parsed (PARTIAL); grid fit modes captured (`/tmp/fit-{0,1,2}.png`, pixel diff counts above, kept PARTIAL); cache cleanup confirmation modal implemented/verified (`/tmp/settings-cache-confirm.png` → result `/tmp/settings-cache-clean-result.png`), SET-64 and CACHE-10 flip DONE. Counts **64 DONE / 123 PARTIAL / 23 MISSING / 2 DROP** (settings 23/48/0/0; cache 6/4/0).
- `SET-*` — behavior pass 3: hover tooltip now observed (`/tmp/settings-behavior-hover2.png`; tree `1961751965990_.pic_hd.jpg · 3500×2333 · 图像`); advanced tab gained external-apps editor (add verified `/usr/bin/true`), cache clean button (`removed_files=0 kept=0`), backup/restore buttons (DB 78,151,680 B each, `/tmp/settings-backup-result.png`, `/tmp/settings-restore-result.png`). Counts **60 DONE / 127 PARTIAL / 23 MISSING / 2 DROP** (settings 20/51/0/0; cache 5/5/0).

## Verification evidence index

- Existing UI/feature evidence paths were recorded in `docs/UI-PARITY.md` and issues `#5/#8/#13` (search screen, folder scope, viewer filmstrip/EXIF, calendar, people, tags, collections, map pins, bulk select, context menu, scroll selection, viewer zoom).
- Scroll P0 batch: `/tmp/scroll-frames10/f01..f45.png`, `/tmp/qp-final-scroll.png`, `/tmp/natrec3.mov`, `/tmp/nat-release-smooth.png`, gate `mounted_img=49 scrolled_mounted_img=49 wheel_scroll_offset_px=360.0`.
- Caption/settings batch: `/tmp/caption-photo.png`, `/tmp/caption-zoom-rotate.png`, `/tmp/caption-fullscreen.png`, `/tmp/caption-video.png`, `/tmp/caption-bg-black.png`, `/tmp/settings-expanded.png`, `/tmp/settings-expanded-toggled.png`, `/tmp/settings-grid-effect.png`; persistence fixture `/tmp/settings-rows-test.json` recorded `grid_spacing:2, grid_scaling:2, grid_square_corners:true, show_status_bar:false, view_background:1, video_loop:true` and restart labels `宽松/拉伸/直角/黑色/开/关`.
- New settings/caption batch: screenshots and fixture results are recorded in the batch report and `docs/UI-PARITY.md`; use those paths in #5/#8/#13.
