#!/usr/bin/env bash
# Replays input scripts in MAME and compares the stage, sprites, boxes and pictures with our core.
#
# Usage: tools/compare_graphics.sh [INPUTS...]    (default: every script in tools/mame/inputs
# but rounds-* and cpu-*, which go on after a round: there the game runs late and then does several steps
# in one frame, and between rounds the picture fades)
# The trace of each script takes some hundred MB in dumps/ and is deleted if it matches.
# With SET=sf2ceea in the environment, it is with *Champion Edition*.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
export SET=${SET:-sf2}
rom=$(realpath "${ROM_DIR:-$root/roms}/$([[ $SET == sf2 ]] && echo sf2 || echo sf2ce).zip")
shopt -s extglob
[[ $# -gt 0 ]] || set -- "$root"/tools/mame/inputs/!(rounds-*|cpu-*).txt
cargo build --quiet --release --manifest-path "$root/Cargo.toml"

compare() {
  local inputs=$1 frames out
  # Each script says in its header how many frames it needs.
  frames=$(sed -n 's/.*un at least \([0-9]*\) frames.*/\1/p' "$inputs")
  # After a bonus stage the picture fades.
  [[ $inputs != */bonus-* || $frames -lt 3300 ]] || frames=3300
  out=$root/dumps/graphics-$SET-$(basename "$inputs" .txt).csv
  # The aid that draws the boxes only draws some of them in *Champion Edition*.
  FN_FROM=1811 FN_TRACE=1811-$frames FN_BOXES=$([[ $SET == sf2 ]] && echo 1 || echo 0) \
    "$root/tools/mame/dump.sh" "$inputs" "$frames" "$out" &&
    "$root/target/release/fightnow-viewer" compare "$rom" "$out.trace" && rm "$out.trace"
}

# One MAME per processor, so that each has one for itself.
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
export root rom logs
export -f compare
status=0
printf '%s\0' "$@" | xargs -0 -P "$(nproc)" -I{} bash -c \
  'compare "$1" > "$logs/$(basename "$1")" 2>&1 || { echo FAILED >> "$logs/$(basename "$1")"; exit 1; }' \
  _ {} || status=1
tail -n +1 "$logs"/*
exit $status
