#!/usr/bin/env bash
# Headless Rune bridge performance/virtualization gate (R6).
# Usage: scripts/rune_bridge_gate.sh <lap-rune-bridge> <library.db> [thumb-dir]
set -euo pipefail

BIN=${1:?usage: rune_bridge_gate.sh <binary> <library.db> [thumb-dir]}
DB=${2:?usage: rune_bridge_gate.sh <binary> <library.db> [thumb-dir]}
THUMB_DIR=${3:-}
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT

# Per-invocation hard timeout (perl alarm; macOS runners lack GNU timeout).
run_timed() {
  perl -e 'alarm shift; exec @ARGV' -- "$@"
}

common=(--db "$DB")
if [ -n "$THUMB_DIR" ]; then
  common+=(--thumb-dir "$THUMB_DIR")
fi

probe=$(run_timed 180 "$BIN" "${common[@]}" --probe)
printf '%s\n' "$probe"
printf '%s\n' "$probe" | head -1 | jq -e '.status == "ok" and .files > 0' >/dev/null

run_timed 180 "$BIN" "${common[@]}" --snap "$TMP/frame.png" >"$TMP/snap.log" 2>&1
cat "$TMP/snap.log"
first_frame_ms=$(grep -o 'first frame [0-9.]* ms' "$TMP/snap.log" | awk '{print $3}')
if [ -z "$first_frame_ms" ]; then
  echo "gate: missing first-frame timing" >&2
  exit 1
fi
# Real CJK Lap-like UI pays one-time system-font fallback initialization on the first frame
# (~2.2s cold process); steady-state bench frames stay under 20ms. Keep a 3000ms ceiling.
awk -v t="$first_frame_ms" 'BEGIN { exit !(t <= 3000) }' || {
  echo "gate: first frame ${first_frame_ms}ms exceeds 3000ms" >&2
  exit 1
}

run_timed 180 "$BIN" "${common[@]}" --tree "$TMP/tree.txt" >/dev/null 2>&1
img_count=$(grep -c '"role": "img"' "$TMP/tree.txt" || true)
echo "gate: first_frame_ms=$first_frame_ms mounted_img=$img_count"
awk -v c="$img_count" 'BEGIN { exit !(c > 0 && c <= 500) }' || {
  echo "gate: mounted image count ${img_count} outside 1..500 (virtualization regression)" >&2
  exit 1
}

# Scrolled window must stay virtualized too (programmatic scroll proof).
run_timed 180 "$BIN" "${common[@]}" --scroll-y 50000 --tree "$TMP/scrolled.txt" >/dev/null 2>&1
scrolled_img=$(grep -c '"role": "img"' "$TMP/scrolled.txt" || true)
echo "gate: scrolled_mounted_img=$scrolled_img"
awk -v c="$scrolled_img" 'BEGIN { exit !(c > 0 && c <= 500) }' || {
  echo "gate: scrolled mounted image count ${scrolled_img} outside 1..500 (virtualization regression)" >&2
  exit 1
}
# Scripted wheel events must advance the native scroll viewport (not --scroll-y).
cat >"$TMP/wheel.json" <<'JSON'
[
  {"t": 0.05, "type": "wheel", "key": "file-scroll", "dy": -120, "wait_s": 0.2},
  {"t": 0.25, "type": "wheel", "key": "file-scroll", "dy": -120, "wait_s": 0.2},
  {"t": 0.45, "type": "wheel", "key": "file-scroll", "dy": -120, "wait_s": 1.0}
]
JSON
run_timed 180 env LAP_RUNE_SCROLL_TRACE=1 "$BIN" "${common[@]}" --script "$TMP/wheel.json" --tree "$TMP/wheel.txt" >/dev/null 2>"$TMP/wheel.err"
wheel_offset=$(grep -o 'scroll_offset_px=[-0-9.]*' "$TMP/wheel.err" | tail -1 | cut -d= -f2 || true)
wheel_img=$(grep -c '"role": "img"' "$TMP/wheel.txt" || true)
echo "gate: wheel_scroll_offset_px=${wheel_offset:-none} wheel_mounted_img=$wheel_img"
awk -v v="${wheel_offset:-0}" 'BEGIN { exit !(v > 0) }' || {
  echo "gate: scripted wheel did not move the native scroll viewport" >&2
  exit 1
}
awk -v c="$wheel_img" 'BEGIN { exit !(c > 0 && c <= 500) }' || {
  echo "gate: wheel mounted image count ${wheel_img} outside 1..500" >&2
  exit 1
}
if [ -x /usr/bin/time ]; then
  run_timed 180 /usr/bin/time -l "$BIN" "${common[@]}" --bench-scroll >"$TMP/bench.out" 2>"$TMP/bench.err" || true
  bench_json=$(cat "$TMP/bench.out")
  bench_rss=$(awk '/maximum resident set size/ {print $1}' "$TMP/bench.err")
else
  bench_json=$(run_timed 180 "$BIN" "${common[@]}" --bench-scroll)
  bench_rss=""
fi
bench_line=$(printf '%s\n' "$bench_json" | grep '"bench_frames"' | tail -1)
frames=$(printf '%s' "$bench_line" | jq -r '.bench_frames')
max_ms=$(printf '%s' "$bench_line" | jq -r '.max_ms')
echo "gate: bench_frames=$frames bench_max_ms=$max_ms bench_rss_bytes=${bench_rss:-n/a}"
awk -v f="$frames" -v t="$max_ms" 'BEGIN { exit !(f >= 6 && t <= 2000) }' || {
  echo "gate: bench frames/max ${frames}/${max_ms} outside frames>=6 max<=2000ms" >&2
  exit 1
}
if [ -n "$bench_rss" ]; then
  awk -v r="$bench_rss" 'BEGIN { exit !(r > 0 && r <= 536870912) }' || {
    echo "gate: bench RSS ${bench_rss} bytes exceeds 512MiB" >&2
    exit 1
  }
fi
echo "gate: PASS"
