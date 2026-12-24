#!/usr/bin/env bash
# Replays an input script in MAME and writes a per-frame CSV dump.
#
# Usage: tools/mame/dump.sh INPUTS FRAMES OUT.csv
# Optional environment: FN_FROM, FN_SNAPS, FN_WRAM, FN_TRACE, FN_SPRITES, FN_BOXES,
# FN_RNG, FN_STEPS (see dump.lua), MAME, ROM_DIR, and SET: sf2, the default one, sf2ceea,
# for which ROM_DIR can also have sf2ce.zip, or ssf2r1, which needs ssf2.zip, ssf2.key and dl-1425.bin.
# Captures go next to OUT.csv, in OUT.csv.snap/. Everything written is derived from the
# ROM: keep it under dumps/ or .tmp/, never in git.
set -euo pipefail

[[ $# -eq 3 ]] || { sed -n '2,11s/^# \{0,1\}//p' "$0" >&2; exit 2; }
root=$(cd "$(dirname "$0")/../.." && pwd)
rom_dir=${ROM_DIR:-$root/roms}
mame=${MAME:-$(command -v mame || echo /usr/games/mame)}
set=${SET:-sf2}
inputs=$(realpath "$1") frames=$2 out=$(realpath -m "$3")
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$(dirname "$out")"
rm -f "$out"

# MAME insists on the stf29.1a PLD dump, which older sets lack. It is not emulated, so a
# blank file is enough, and the same goes for that of sf2ceea. The user's own set is searched first.
mkdir -p "$work/stub/$set" "$work/home"
head -c 279 /dev/zero > "$work/stub/$set/$([[ $set == sf2 ]] && echo stf29.1a || echo s9263b.1a)"
if [[ $set == sf2ceea && ! -e $rom_dir/$set.zip ]]; then
  # MAME looks for the files by their names, unless it knows them by their contents.
  ln -s "$(realpath "$rom_dir/sf2ce.zip")" "$work/stub/$set.zip"
fi
if [[ $set == ssf2r1 ]]; then
  ln -s "$(realpath "$rom_dir/ssf2.zip")" "$work/stub/$set.zip"
  ln -s "$(realpath "$rom_dir/ssf2.key")" "$work/stub/$set/ssf2.key"
  mkdir "$work/stub/qsound_hle"
  ln -s "$(realpath "$rom_dir/dl-1425.bin")" "$work/stub/qsound_hle/dl-1425.bin"
fi

# A fresh, empty state directory on every run keeps dumps reproducible.
cd "$work"
HOME=$work/home XDG_RUNTIME_DIR=$work FN_INPUTS=$inputs FN_FRAMES=$frames FN_OUT=$out \
  "$mame" "$set" -rompath "$rom_dir;$work/stub" \
  -video none -sound none -nothrottle -skip_gameinfo \
  -seconds_to_run $((frames / 59 + 5)) \
  -keyboardprovider none -mouseprovider none -joystickprovider none -lightgunprovider none \
  -cfg_directory "$work/cfg" -nvram_directory "$work/nvram" -snapshot_directory "$out.snap" \
  -autoboot_delay 0 -autoboot_script "$root/tools/mame/dump.lua" > "$work/log" 2>&1 || true

if grep -q '^dump.lua:' "$work/log" || [[ $(tail -n +2 "$out" 2>/dev/null | tail -1 | cut -d, -f1) != "$frames" ]]; then
  cat "$work/log" >&2
  exit 1
fi
