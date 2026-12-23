#!/usr/bin/env bash
# Replays input scripts in MAME and checks that our sound board, given the same orders, writes
# the same to its chips and at the same time.
#
# Usage: tools/compare_sound.sh [INPUTS...]    (default: every script in tools/mame/inputs)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
rom=$(realpath "${ROM_DIR:-$root/roms}/sf2.zip")
[[ $# -gt 0 ]] || set -- "$root"/tools/mame/inputs/*.txt
cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p fightnow-viewer

compare() {
  local inputs=$1 frames out result
  # Each script says in its header how many frames it needs.
  frames=$(sed -n 's/.*un at least \([0-9]*\) frames.*/\1/p' "$inputs")
  out=$root/dumps/sound-$(basename "$inputs" .txt).csv
  FN_SOUND=1 "$root/tools/mame/dump.sh" "$inputs" "$frames" "$out" > /dev/null
  result=$("$root/target/release/fightnow-viewer" sound "$rom" "$out.sound")
  # The lists are long.
  rm "$out.sound"
  echo "$(basename "$inputs"): $result"
}

# One MAME per processor.
export root rom
export -f compare
printf '%s\0' "$@" | xargs -0 -P "$(nproc)" -I{} bash -c 'set -eo pipefail; compare "$1"' _ {}
