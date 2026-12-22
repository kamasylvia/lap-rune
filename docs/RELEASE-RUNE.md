# Lap Rune release and migration notes (draft, not published)

Status: local macOS arm64 draft only. No GitHub Release has been published, no
notarization is performed, and no fork updater channel exists yet. Official Lap
remains the shipping app until R6 sign-off.

## Separate app and data

- Bundle: `Lap Rune.app`, bundle id `com.kamasylvia.lap-rune`.
- Settings: `~/Library/Application Support/com.kamasylvia.lap-rune/settings.json`.
- Official Lap data/cache (`com.julyx10.lap`, `/Volumes/UNITEK/app-data/lap`) is
  never modified in place. Lap Rune never falls back to official app-config, DB
  or `lap-thumbnail-cache`; first launch creates and uses its own
  `~/Library/Application Support/com.kamasylvia.lap-rune/libraries/default.db`
  and `.../thumbnail-cache`, and settings are seeded with those paths.
- Selecting an explicit official DB path copies it read-only into Lap Rune's own
  `libraries/official-import.db` before opening; official-library import is an
  explicit copy (quit official Lap first) and never writes the official file.

## Install (local draft)

1. Build (artifacts on the external volume, repo-relative, gitignored): `CARGO_TARGET_DIR=build/target cargo build --release --manifest-path crates/lap-rune-bridge/Cargo.toml`, then `scripts/rune_bundle_app.sh build/target/release/lap-rune-bridge build/lap-rune-manual 0.5.0-r0`. Owner policy (2026-12-22): development never writes build output to the internal disk.
2. Copy `build/lap-rune-manual/Lap Rune.app` to `/Applications/Lap Rune.app`.
3. Launch from Finder or `open "/Applications/Lap Rune.app"`. On first launch of
   a removable-volume library, allow the macOS TCC prompt.
4. Details and current caveats: README section “Lap Rune — local macOS app
   install and first-run checklist” and `docs/UI-PARITY.md`.

## Uninstall / rollback

1. Quit Lap Rune (Cmd+Q).
2. Delete `/Applications/Lap Rune.app`.
3. Optional: delete `~/Library/Application Support/com.kamasylvia.lap-rune/`.
   Original photos and official Lap data/cache are untouched either way.
4. Rollback to official Lap: quit Lap Rune, launch `/Applications/Lap.app`; no
   database conversion is required for official Lap data.

## Release checklist still open (R6, owner-gated)

- CI package build on GitHub-hosted macOS (capacity blocker recorded), plus
  Windows/Linux package targets.
- Signing/notarization decision, fork updater endpoint/key and relaunch flow.
- Parity matrix sign-off, real-window/device walkthrough, three-platform install.
- Tauri/Vue retirement only after explicit owner approval; see
  `docs/tauri-retirement-plan.md` for rollback tag procedure.
- No telemetry (`Aptabase` removed) and no upstream updater endpoint/channel.
