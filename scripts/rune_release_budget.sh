#!/usr/bin/env bash
# Headless R6 packaging + perf-budget gate: packages the Rune bridge binary,
# records digests/sizes, and runs the existing bridge perf gate.
set -euo pipefail

if [ "$#" -lt 4 ]; then
  echo "usage: $0 <bridge-binary> <library.db> <thumb-dir> <output-dir>" >&2
  exit 2
fi
BIN="$1"
DB="$2"
THUMBS="$3"
OUT="$4"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
MAX_BINARY_BYTES="${MAX_BINARY_BYTES:-268435456}"

if [ ! -x "$BIN" ]; then
  echo "binary not executable: $BIN" >&2
  exit 2
fi

GATE_OUT="$("$ROOT/scripts/rune_bridge_gate.sh" "$BIN" "$DB" "$THUMBS")"
echo "$GATE_OUT"
echo "$GATE_OUT" | grep -q 'gate: PASS' || { echo "gate did not PASS" >&2; exit 1; }

mkdir -p "$OUT"
cp "$BIN" "$OUT/lap-rune-bridge"
chmod +x "$OUT/lap-rune-bridge"
BIN_BYTES="$(stat -f %z "$BIN" 2>/dev/null || stat -c %s "$BIN")"
if [ "$BIN_BYTES" -gt "$MAX_BINARY_BYTES" ]; then
  echo "binary exceeds budget: $BIN_BYTES > $MAX_BINARY_BYTES" >&2
  exit 1
fi
( cd "$OUT" && rm -f LapRune-macOS-arm64-bridge.zip && zip -q -r LapRune-macOS-arm64-bridge.zip lap-rune-bridge )
BIN_SHA="$(shasum -a 256 "$BIN" | awk '{print $1}')"
ART="$OUT/LapRune-macOS-arm64-bridge.zip"
ART_SHA="$(shasum -a 256 "$ART" | awk '{print $1}')"
ART_BYTES="$(stat -f %z "$ART" 2>/dev/null || stat -c %s "$ART")"
printf '%s  %s\n' "$BIN_SHA" "lap-rune-bridge" > "$OUT/SHA256SUMS"
echo "RELEASE-BUDGET PASS binary_bytes=$BIN_BYTES sha256=$BIN_SHA artifact=$ART artifact_bytes=$ART_BYTES artifact_sha256=$ART_SHA"
