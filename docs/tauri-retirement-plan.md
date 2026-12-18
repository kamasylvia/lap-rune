# Tauri retirement plan (prepared, NOT executed)

Status: written plan only. Do **not** delete `src-tauri/`, `src-vite/`, or
the legacy Tauri app until the owner explicitly approves retirement after
R6 parity and manual walkthrough.

## Preconditions (all must be true)

1. CI green on macOS (hosted runner acquired), Windows, Linux for the Rune
   release workflows (currently macOS hosted runner unavailable / queued).
2. `scripts/rune_release_budget.sh` PASS on release binary + bench fixture,
   plus `scripts/rune_bundle_app.sh` PASS (`plutil -lint` OK).
3. Fresh gap audit (`docs/post-migration-gap-audit.md`) has no unowned local
   gap; remaining items are owner-at-machine only.
4. Owner runs the manual checklist in issue #8/#13: real-window AVFoundation
   playback/poster, video controls, histogram/compare/AF/slideshow, zoom/
   rotate/prev-next, dialogs/import/move/delete, Finder drag/drop, real IME,
   real RAW/HEIC/Live/50MP files, three-platform walkthrough.
5. Migration of official Lap data remains copy-only; backup/restore smoke on
   official DB copy green; no telemetry/upstream updater channel.

## Rollback tag / branch

- Tag the last known-good Rune + Tauri build before deletion, e.g.
  `pre-tauri-retirement-YYYYMMDD` (annotated tag) and push it.
- Record `git rev-parse HEAD` and release asset SHA256SUMS in #13.
- Rollback = `git checkout pre-tauri-retirement-YYYYMMDD -- src-tauri src-vite`
  (or revert the retirement commit); no database migration is performed by
  retirement itself, schema stays at Lap user_version 28/24 compatibility.

## Retirement checklist (owner-approved only)

- [ ] Tag + record rollback SHA and release hashes.
- [ ] Confirm no `lap-rune`/`lap-core`/`lap-rune-bridge` crate imports Tauri
      APIs (`cargo tree -i tauri` / grep); only legacy app depends on Tauri.
- [ ] Remove legacy `src-tauri/tauri.*`, `src-vite/`, Tauri-only workflows,
      capabilities/plugins, and stale updater/telemetry references in a
      dedicated commit; keep `src-tauri` library crate only if still used by
      bridge, otherwise move shared code into `crates/` first.
- [ ] Update AGENTS.md, README, issue #12/#13, and CI workflows to Rune-only.
- [ ] `cargo test`, `cargo clippy --all-targets -- -D warnings`, bridge gate,
      release budget + bundle PASS after removal.
- [ ] Verify rollback checkout builds legacy app and official Lap data/cache
      untouched.

## Explicit current state

No deletion performed. `src-tauri/` remains the host service library + legacy
Tauri app; `src-vite/` remains untouched. Retirement is gated on owner
approval, CI runner availability, and manual real-window sign-off.
