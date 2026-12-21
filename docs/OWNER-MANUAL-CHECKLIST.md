# Lap Rune — owner manual checklist (installed app)

Run on `/Applications/Lap Rune.app` (`0.5.0-r0`) with your own photo library.
Manual boxes stay unchecked until the owner runs them on the installed app;
automated evidence lives in `/tmp/lr/installed-retest-r3close.md` and #13.

## Launch and isolation

- [ ] Launch with no arguments: the window opens with Lap Rune's own library
      (`~/Library/Application Support/com.kamasylvia.lap-rune/libraries/default.db`)
      and never touches official Lap's DB/cache/settings.
- [ ] First run shows the isolated empty-library guide (no crash, no official
      library import).
- [ ] 设置 → 存储: apply your copied library DB path and cache path; grid loads.
- [ ] With official Lap running: confirm its window, data and cache are unchanged.

## Library browsing

- [ ] Grid/list/map/info panel toggles (`g`/`l`/`i`), thumbnails render on an
      empty cache (no black tiles) and after cache migration without restart.
- [ ] Real library scroll (wheel) has no black flashes; folder tree
      collapse/expand has no ghost rows or overlapping collection tray.
- [ ] Filter (flag/date/tag/collection/search) updates results and map markers.

## Viewer

- [ ] Space opens the viewer; `+`/`-`/wheel zoom, `r`/`[`/`]` rotate, `0` fit,
      `Esc` close, arrows/Home/End navigate, filmstrip selects.
- [ ] Drag pans the zoomed image with bounds clamp; no crash after repeated
      zoom+drag; zoom/rotate/wheel still work.
- [ ] 50MP photo (e.g. 8000×6250) opens from the original decode (caption
      `原图解码(3040px)`), zoom/pan smooth, no crash in repeated use.
- [ ] 16-bit PNG HDR shows `HDR 16-bit tone-map(原图)` and is not a black
      thumbnail.
- [ ] Histogram shows 16 bars and changes per selected photo.
- [ ] AF overlay shows boxes for a camera RAW/JPEG with MakerNote AF data
      (`AF 对焦区 N 个 · exif`); a photo without AF data shows the explicit
      fallback line (`AF: 无自动对焦数据（fallback）`).
- [ ] `1–5`/`0` rating, `f` favorite, `p`/`x`/`u` culling persist to DB and XMP
      sidecar when XMP auto-writeback is on; culling `u` resets to unreviewed.
- [ ] Compare (`c` with multi-selection, up to 4 panes) shows original-decoded
      panes with shared zoom/rotate; slideshow/auto-advance/fullscreen work.

## Video / Motion / Live

- [ ] 4K video (3840×2160) plays, pauses, seeks (controls + `,`/`.`); lsof/time
      state matches the selected file (no shared temp clip).
- [ ] Motion Photo: `▶ 动态照片` plays the embedded clip, `静图` returns; no
      `/tmp/lap-motion-clip.mp4` is created.
- [ ] Live Photo: `▶ Live 视频` plays the paired MOV, `静图` returns; a pair
      without MOV stays on the still.

## Map

- [ ] Map screen (`v` / 地图) shows markers and clusters; changing a filter
      recomputes markers/clusters.
- [ ] With missing tiles/cache the offline banner is visible (`离线模式` /
      `离线降级: n/9`) with placeholder tiles; no crash.

## Remaining known limits (expected, not failures)

- HDR tone-map is 16-bit PNG only; other HDR containers/RAW develop controls
  are not implemented.
- Motion playback writes a per-record temp mp4 under the OS temp dir.
- Live Photo playback is an explicit button switch, not hover autoplay.
- Online tile providers/Tianditu token network tiles are not implemented.
