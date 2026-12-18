# Lap Rune parity / benchmark matrix

Side-by-side record of measured numbers vs Lap baseline. Cells marked
`MISSING` have not been measured; no number is invented.

## Performance / budget

| Metric | Lap baseline (this machine) | Lap Rune measured | Status / note |
|---|---:|---:|---|
| Shelf bench release hot p50 | MISSING (no Lap run recorded) | 3.725 ms (release `--db`) | R2; quiet 0.552 ms, p99 9.865 ms, RSS 192905216 |
| Shelf bench release default hot p50 | MISSING | 3.333 ms | quiet 0.508 ms, RSS 184680448 |
| Shelf bench debug hot p50 | MISSING | 20.927 ms | high variance |
| Bridge first frame (release) | MISSING | 6.57 ms | mounted 63, scrolled 42 |
| Bridge scroll bench (release) | MISSING | 14 frames max 83.46 ms | RSS 107200512 |
| Bridge scroll bench (debug, early) | MISSING | max 64.88/93.69 ms | RSS 140132352 |
| Bridge gate latest debug | MISSING | 14 frames max 122.84 ms | RSS 135413760; gate PASS |
| Release budget binary | MISSING | 60493936 bytes | sha256 40a21779… (release boundary before free-text input batch) |
| Release bridge zip | MISSING | 23933851 bytes | sha256 d60ac2b3… |
| Rune `.app` bundle zip (dry-run) | MISSING | 206013077 bytes | sha256 286ea0f2…, models=5 ffmpeg_files=2, plutil OK |
| Official Lap DB backup/restore | MISSING | db_bytes 76816384, rows 15678 | user_version 24; source sha unchanged; cache_files 0 in smoke (empty cache) |
| 50MP soak (synthetic JPEG 8000x6250) | MISSING (real 50MP Lap run not recorded) | p50 8.72 ms / max 9.65 ms (8 frames) | synthetic fixture only |
| 96MP RAW proxy soak (synthetic JPEG 12000x8000) | MISSING | p50 16.64 ms / max 16.79 ms (6 frames) | labelled proxy, not real camera RAW |
| 16-bit HDR tone-map | MISSING | png 200x120+bits=16 color=2 → rgb8 first=(0,0,128) | CPU tone-map path |
| CLIP image embedding | MISSING | dims 512, norms 11.7189 / 10.7260 | vision_model.onnx; latency MISSING |
| CLIP text query | MISSING | dims 512, norm 10.5870; top 2:0.2819 | text_model.onnx + tokenizer; latency MISSING |
| Face detector + embedding | MISSING | detected 1 stored 1, blur 3432.98, dims 512; match self 1.0000 | det_500m + w600k_mbf; latency MISSING |
| Similar-image scan | MISSING | pairs=1 top 1-2:0.9987 (threshold 0.95) | fixture vectors; latency MISSING |
| macOS hosted CI gate | N/A | MISSING (runner never acquired) | ubuntu/windows lap-core green on last checked run |

## GUI / workflow parity

| Surface | Lap baseline | Lap Rune |
|---|---|---|
| Sidebar album/collection/person/calendar filtering | reference | positive fixture proofs: album 1000, collection 1, person 2/1, calendar 10000 |
| Search text input | reference | real `text_input`; typed `00002` → Results 1 |
| Metadata save | reference | DB `(4, 'TypedTitle', 'Test')` + XMP rating |
| Batch rename | reference | typed target `typed-name.jpg` → file + DB renamed |
| Import/delete dialogs | reference | script/tree fixture proofs; real-window/manual steps MISSING |
| Viewer zoom/rotate/prev-next | reference | tree state + `--snap` PNG hash changes; AVFoundation real window MISSING |
| Owner-machine checklist | reference | real-window AVFoundation, drag/drop, IME, real RAW/HEIC/Live/50MP, 3-platform walkthrough, GitHub Release publish — MISSING |

## Baseline gap policy

Lap baseline runs on this machine are not recorded in the repo; every such
cell is `MISSING`. R6 parity sign-off requires measuring official Lap with the
same fixtures, then replacing `MISSING` with observed numbers.

## R0 / per-phase budget comparison (verified values)

| Budget item | Target / baseline | Measured Rune | Status |
|---|---|---|---|
| 10k library browse frame gate | interactive 60fps target (R0 budget) | debug gate 14 frames max 122-138ms, RSS ~135-152MB; release recorded 100.6MB | PASS local provisional; cold real window not measured |
| R2 shelf-bench | Lap baseline MISSING | release hot p50 3.725ms, quiet 0.552ms, p99 9.865ms, RSS 192.9MB; default 3.333/0.508, RSS 184.7MB | local only; Lap baseline missing |
| Release artifact size | no formal cap; budget script MAX_BINARY_BYTES 256MiB | before strip 92631088 bytes (61.4MB prior to AF parser); strip release measured in #8/#13 | monitor exiftool_rs link cost |
| Official DB backup/restore | preserve DB size/rows/version | 76816384 bytes, 15678 rows, user_version 24; cache empty smoke | PASS copy-only |
| Synthetic 50MP / 96MP soak | decode within 2s memory budget | p50 8.72ms / 16.64ms; RSS ~17MB | synthetic only; real RAW/50MP viewer OWNER ONLY |
| AI/face latency/RSS | not yet budgeted | face job debug: 44 faces in 2223ms (~50ms/file), RSS 151748608; cancel leaves DB untouched | background jobs landed; real-window responsiveness owner-only |
| Lap Tauri baseline | 0.8GB RSS / 1.3GB physical / 2.6GB peak (investigation narrative) | not re-measured on this machine | MISSING; needs legacy app run |
