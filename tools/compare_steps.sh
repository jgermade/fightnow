#!/usr/bin/env bash
# Replays input scripts in MAME and checks how the game advances: which frames have a step,
# and that the simulation goes through the same states.
#
# Usage: tools/compare_steps.sh [INPUTS...]    (default: every script in tools/mame/inputs)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
rom=$(realpath "${ROM_DIR:-$root/roms}/sf2.zip")
[[ $# -gt 0 ]] || set -- "$root"/tools/mame/inputs/*.txt

cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p fightnow-viewer
viewer=$root/target/release/fightnow-viewer

compare() {
  local inputs=$1 name frames out
  name=$(basename "$inputs" .txt)
  # Each script says in its header how many frames it needs.
  frames=$(sed -n 's/.*un at least \([0-9]*\) frames.*/\1/p' "$inputs")
  out=$root/dumps/steps-$name.csv
  FN_STEPS=1 "$root/tools/mame/dump.sh" "$inputs" "$frames" "$out"
  "$root/tools/check_steps.py" "$out"
  case $name in
    cpu-* | ryu-* | ken-* | guile-* | blanka-* | honda-* | chun-li-* | zangief-* | dhalsim-* |\
      move-* | fight-* | special-* | rounds-*) "$viewer" steps "$rom" "$out.steps" ;;
    *) echo "The simulation is not compared with scripts of this name." && return 1 ;;
  esac
  if [[ $name == ryu-jump-hadouken ]]; then
    "$root/tools/check_motion.py" "$rom" "$out.steps"
  fi
}

# One MAME per processor, so that each has one for itself.
logs=$(mktemp -d)
trap 'rm -rf "$logs"' EXIT
export root rom logs viewer
export -f compare
status=0
printf '%s\0' "$@" | xargs -0 -P "$(nproc)" -I{} bash -c \
  'set -e; compare "$1" > "$logs/$(basename "$1")" 2>&1' _ {} || status=1
tail -n +1 "$logs"/*
exit $status
