#!/usr/bin/env bash
# Replays input scripts in MAME and checks that our random number generator gives the same
# numbers from power-on, and that nothing else changes its state.
#
# Usage: tools/compare_random.sh [INPUTS...]    (default: every script in tools/mame/inputs)
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
[[ $# -gt 0 ]] || set -- "$root"/tools/mame/inputs/*.txt
cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p fightnow-viewer

compare() {
  local inputs=$1 frames out result
  # Each script says in its header how many frames it needs.
  frames=$(sed -n 's/.*un at least \([0-9]*\) frames.*/\1/p' "$inputs")
  out=$root/dumps/random-$(basename "$inputs" .txt).csv
  FN_RNG=1 "$root/tools/mame/dump.sh" "$inputs" "$frames" "$out"
  result=$("$root/target/release/fightnow-viewer" random "$out.rng")
  echo "$(basename "$inputs"): $result"
}

# One MAME per processor.
export root
export -f compare
printf '%s\0' "$@" | xargs -0 -P "$(nproc)" -I{} bash -c 'set -eo pipefail; compare "$1"' _ {}
