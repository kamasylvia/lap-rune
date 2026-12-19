# Lap Rune UI Design Guide

Source of truth for visual and interaction parity is official Lap (`src-vite` + the rendered `/tmp/lap-ui-parity/lap-main.png` target). Local skills guide quality; they do not justify restyling Lap. Derived from `ui-ux-pro-max` (scrolling/accessibility/performance), `design-taste-frontend` (hierarchy, restraint, native interaction), `oil-ui` (one visual north star, screenshot review), and `impeccable` (mode/craft/operate precision).

## Visual system

- **Mode**: Operate — the work surface (photos, folders, viewer, settings) leads; chrome recedes. One visual direction: quiet dark/light photo-library shell matching Lap, not a redesign.
- **Tokens**: use the palette helpers (`ui_bg`, `ui_rail`, `ui_side`, `ui_main`, `ui_tile`, `ui_control`, `ui_text`, `ui_muted`, `ui_accent`, `ui_border`, `ui_stage`, `ui_overlay`, `ui_shadow`) for every surface/text/border. No hardcoded per-screen theme colors or raw hex. Both light and dark values are required.
- **Contrast**: body and normal secondary text >= 4.5:1 against its surface; meaningful icons/borders/bounds >= 3:1. Dividers remain visible in both themes; pressed/selected/disabled states remain distinguishable in both themes. Modal scrim must be measured against the real stage, not assumed.
- **Typography**: keep Lap’s scale (10.5–12px metadata/status, 12–13px labels, 16px+ headings/viewer title where Lap uses it); never add text below 10px. Long paths/names wrap or clip inside a bounded column (sidebar folders/tile names/file info), never push counts or neighbouring rows. Keep one font family; avoid emoji as structural icons.
- **Spacing/layout**: 4/8px rhythm at component level (4px gaps inside pills, 8–10px card gaps, 12–14px panel insets) with clear section tiers. Keep fixed window geometry predictable; content widths match Lap’s rail/sidebar/main/info columns. Scroll content must not hide under top bar/status bar.
- **Surfaces**: every scroll container, row, tile and thumbnail clips to its rounded rect and paints an opaque theme background before any async image. An image node belongs to exactly one keyed tile/gallery slot; no image is reused as a background. This prevents photo bleed/flash during scroll or remount.

## Interaction

- **Hit targets**: desktop controls retain Lap density but icon buttons get at least 28–34px logical hit area; rows/pills >= 28px high. Every actionable element is a real button role with label/description/help; active/selected state exposed via `checked`/accent fill, not color alone.
- **Feedback**: pointer press uses opacity/accent/background change within 80–150ms without layout geometry changes. State changes (filter, selection, dialog open, tag/rating/favorite) re-read from DB/UI state immediately and update status/grid/info.
- **Keyboard/focus**: Escape closes the topmost viewer/menu/dialog; arrows navigate viewer files; Space toggles playback; zoom/rotate/favorite/rating shortcuts match Lap. Hidden title/label text is not acceptable; controls must be reachable by keyboard where Lap provides a shortcut. Disabled controls are visibly muted and non-interactive.
- **Loading/empty/error**: initial loading may show a spinner; **scrolling or pulling more rows must never blank the main area or show a spinner**. Empty states explain the state and next action (e.g. 合集为空 / 将文件拖放到这里). Errors appear near the offending control/dialog result and retain user input. Unknown-length downloads show bytes + “总大小未知”, not a fake percentage.
- **Motion**: native scroll inertia/rubber-band and wheel glide are preferred; no per-wheel-event full view rebuild. Any custom motion must be short, interruptible, and must not shift layout under the pointer. Honor reduced-motion where the platform exposes it (no decorative animation when reduced motion is requested).

## Performance budgets (scroll/photo grid)

- **Wheel frame budget**: during real wheel/trackpad scrolling, p95 presented-frame interval < 20ms (target 60fps), no frame with perceptible stall; wheel response begins on the first event.
- **Mounted DOM/images**: keep a bounded window of rows (current target 48 rows / <= 500 mounted images) with stable keys (`file-row-{row}`, `file-tile-{file_id}`, `file-thumb-{file_id}`); row window shifts only near buffer edges, never on every wheel event.
- **Main thread**: no synchronous filesystem read, hash, decode, or `wait()` in render paths. Thumbnail decode uses async `ImageCache::file_scaled`/`file_scaled` cached workers; decode completions wake redraw through the stored waker. Scroll offset updates use the native scroll viewport + `on_scroll_offset` observer; view rebuilds happen only when the mounted window must shift or state changes.
- **Layout stability (CLS ~0)**: fixed tile dimensions from `grid_size`; tile img reserves its box; placeholder/pending state paints the tile background, not a zero-size image. No image loading may cause row heights or column count to jump mid-scroll.
- **Verification**: gate includes scripted headless wheel offset regression + mounted image bound; real-window proof uses CGEvent wheel (small pixel and line notch) with frame capture checking top-row movement, p95 frame interval, and zero black/blank background frames. `--scroll-y` is bench/CLI only and is never accepted as wheel proof.

## Checklist applied per UI batch

- [ ] Rendered screenshot compared with official Lap reference (not text tree alone)
- [ ] Light **and** dark surfaces checked; contrast and borders verified
- [ ] Real pointer/keyboard interaction verified where changed (wheel uses CGEvent, not `--scroll-y`)
- [ ] Mounted rows/images bounded; scroll/selection state stable; no per-event full rebuild
- [ ] Tile/thumb/panel clipping + opaque background; no photo bleed/flash
- [ ] Empty/loading/error states legible; no scroll spinner/blank
- [ ] Accessibility roles/labels/selected state present; Escape/back behavior preserved
- [ ] `clippy -D warnings`, gate PASS, and real-window frame evidence recorded before reporting
