#!/usr/bin/env bash
# R6 .app bundle dry-run (no signing/notarization): bundles a release Rune binary,
# Info.plist with com.kamasylvia.lap-rune, models and ffmpeg resources, zips it,
# and prints sizes/sha256.
set -euo pipefail

if [ "$#" -lt 3 ]; then
  echo "usage: $0 <rune-binary> <output-dir> <version>" >&2
  exit 2
fi
BIN="$1"
OUT="$2"
VERSION="${3#v}"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
APP="$OUT/Lap Rune.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/lap-rune"
chmod +x "$APP/Contents/MacOS/lap-rune"
cat > "$APP/Contents/Info.plist" <<EOF
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
  <key>CFBundleName</key><string>Lap Rune</string>
  <key>CFBundleDisplayName</key><string>Lap Rune</string>
  <key>CFBundleIdentifier</key><string>com.kamasylvia.lap-rune</string>
  <key>CFBundleExecutable</key><string>lap-rune</string>
  <key>CFBundleShortVersionString</key><string>${VERSION}</string>
  <key>CFBundleVersion</key><string>${VERSION}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>CFBundleIconFile</key><string>LapRune</string>
  <key>NSHighResolutionCapable</key><true/>
</dict>
</plist>
EOF
mkdir -p "$APP/Contents/Resources"
cp "$ROOT/crates/lap-rune-bridge/assets/lap-rune.icns" "$APP/Contents/Resources/LapRune.icns"
if [ -d "$ROOT/src-tauri/resources/models" ]; then
  mkdir -p "$APP/Contents/Resources/models"
  cp -R "$ROOT/src-tauri/resources/models/." "$APP/Contents/Resources/models/"
fi
if [ -d "$ROOT/src-tauri/resources/ffmpeg" ]; then
  mkdir -p "$APP/Contents/Resources/ffmpeg"
  cp -R "$ROOT/src-tauri/resources/ffmpeg/." "$APP/Contents/Resources/ffmpeg/"
fi
ZIP="$OUT/LapRune-macOS-arm64-app.zip"
rm -f "$ZIP"
( cd "$OUT" && zip -qry "$(basename "$ZIP")" "Lap Rune.app" )
BIN_BYTES="$(stat -f %z "$APP/Contents/MacOS/lap-rune" 2>/dev/null || stat -c %s "$APP/Contents/MacOS/lap-rune")"
ZIP_BYTES="$(stat -f %z "$ZIP" 2>/dev/null || stat -c %s "$ZIP")"
BIN_SHA="$(shasum -a 256 "$BIN" | awk '{print $1}')"
ZIP_SHA="$(shasum -a 256 "$ZIP" | awk '{print $1}')"
MODELS="$(find "$APP/Contents/Resources/models" -type f 2>/dev/null | wc -l | tr -d ' ')"
FFMPEG="$(find "$APP/Contents/Resources/ffmpeg" -type f 2>/dev/null | wc -l | tr -d ' ')"
echo "APP-BUNDLE PASS identifier=com.kamasylvia.lap-rune version=$VERSION binary_bytes=$BIN_BYTES sha256=$BIN_SHA zip=$ZIP zip_bytes=$ZIP_BYTES zip_sha256=$ZIP_SHA models=$MODELS ffmpeg_files=$FFMPEG"
