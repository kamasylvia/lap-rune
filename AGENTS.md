# AGENTS.md — lap-rune

## Fork policy

- `kamasylvia/lap-rune` is a fork of `julyx10/lap`. Upstream is a read-only reference; never open upstream issues/PRs or push there unless the owner explicitly asks.
- Planning, progress, and lessons live in this repo's GitHub issues: master plan `#12`, ledger `#13`. Read `#13` first; it is the source of truth for the current phase, next action, and any gate (including plan-only).
- Work only inside the current phase. Do not add local `TODO.md` / `LESSONS.md` ledgers.

## Fork identity and safety rules

- Product name: **Lap Rune**; bundle identifier: `com.kamasylvia.lap-rune`; data/cache directories are isolated from official Lap (`com.julyx10.lap`).
- Never modify official Lap data/cache in place by default. Importing an official library is an explicit copy action and requires official Lap not to be running (UI disabled + backend re-check).
- All user-facing default settings follow official Lap (no fork-specific theme/default overrides).
- No telemetry (Aptabase removed).
- No upstream updater endpoint/pubkey and no upstream release/package channels. Only `pr-build.yml` and `test-downloaders.yml` are kept; no fork updater channel until R6.
- Rune is very new: track upstream Rune updates and changelogs; keep the verified rev pinned in R0 and re-check/record the pin at phase boundaries.

## Build and test

- Frontend (`src-vite`): `pnpm install --frozen-lockfile`; build `pnpm build`; tests are the `test:*` scripts in `src-vite/package.json` (there is no aggregate `pnpm test`).
- Rust (`src-tauri`): `cargo test`; `cargo check`. DB schema `user_version` is 28 on main (24 in released 0.4.1).
- Python scripts: use `uv` (`uv run python3 -m unittest discover -s scripts/tests -v`).
- Models/ffmpeg are not checked in: `scripts/download_models.sh`, `scripts/download_ffmpeg_sidecar.sh` (Windows `.ps1` counterparts).
- UI verification: observe headlessly first to avoid computer-use occupying the machine (`--snap` / `--tree` / `--script` for Rune; direct source/snapshot reads otherwise). When headless cannot cover something (real drag/drop, NSOpenPanel, IME, GPU/video timing), use computer use instead of asking the owner to inspect.
