#!/usr/bin/env bash
# Plays random fights of Street Fighter Alpha 3 in MAME, and checks that the sprites and colors that we read
# for what each player is doing are those that the game draws. With `steps`, the players only move, and our own fight
# with the same controls has to be the same after every step. With `blows` they punch and kick too, and it is compared
# until something happens that we do not have yet. With `holds`, one of them tries to hold the other one all the time.
# With `moves`, they do the motions of the special moves. With `asks` it is the same, and the sounds of each step and how many things
# are seen for a while are compared too.
# With `computer`, the second player is the computer, and the seed also says how well it plays.
# With `stage` it is the stage that is compared: its layers, the things that there are in it, its colors and its tiles.
# With `scene`, the players do special moves and the list of objects that our fight would leave for the hardware is looked for, in order,
# in the one of the game after every step. It writes around 90 MB for each fight.
# With `signs`, there are whole matches of three rounds, and the big texts and what the announcer says are compared. In the odd seeds,
# the rounds end by the clock. It writes around 200 MB for each one.
# With `intros`, it is how the players come in, until the first round starts. With 0-10:1:computer, the second one is the computer.
# With `screens`, it is what there is around the fights, of a player against the computer. Something like 5:1 is the character with number 5
# and style V (0 is A, and 255 is X), who lets each screen go on alone, and 5:1:quick goes through them with a button and wins the fights.
# What is pressed to choose depends on them. With 5:1:two, there are two players, and each one is who they choose.
# It writes around 200 MB for each one. With 4:0:quick:foes, the second fight is the last one of the story, and there are guards before it.
# With `endings`, it is how the story of each character ends, one of every 4 steps. The first fight is won and taken as the last
# but one. With 9:4, the seed is 4. It writes around 60 MB for each one.
# With `rankings`, it is one of the six tables with the best players. With 1:3, somebody has just taken the third place.
# With `attract`, it is what is seen while nobody plays: two logos (8 and 12), and what comes before the title the first time, the second one and the
# fourth one (16, 16:1 and 16:3).
# With `talks`, it is what is said before the fight with some opponents and after it, and how the players come in then. 8:9 is the character with
# number 8 before the last one: it can be 4, 8 or 9. It writes around 130 MB for each one.
# With FN_SECRET=12, the first player plays as with LP+LK at the start, and the second one as with MP+MK. 3 is for HP+HK, and 4 for
# the three punches, with which everybody comes one after another. In `screens`, 5 is for the three kicks, with which two fight together against
# one, and with FN_LOSE=1 they lose, so that it is asked whether they go on.
# With FN_POSE=3, the first player wins the first round at once and holds the button 3 (from 1 to 6), to see how they celebrate it. With 0, it is
# the clock that ends the round.
# With FN_LAST=1, the second round of the matches of `signs` is the one that decides, as after some draws.
# With `picture`, some pictures of a fight in each stage are drawn from what the hardware had, and compared pixel by pixel.
#
# Usage: tools/compare_alpha.sh [steps | blows | holds | moves | asks | computer | foes] [SEEDS...]    (default: 1 to 8)
#        tools/compare_alpha.sh stage | picture [STAGES...]                   (default: all of them, 0 to 31)
#        tools/compare_alpha.sh screens [CHARACTERS...]                       (default: some of them)
#        tools/compare_alpha.sh rankings [TABLE | TABLE:NEW...]              (default: all of them)
#        tools/compare_alpha.sh attract [PARTS...]                            (default: all of them)
#        tools/compare_alpha.sh endings [CHARACTERS...]                       (default: some of them)
#        tools/compare_alpha.sh talks [CHARACTER:BEATEN...]                   (default: some of them)
#        tools/compare_alpha.sh scene | signs | intros [SEEDS...]             (default: 1 to 8)
# With 4-30:1:pair, those two are together against one, and the computer moves the second one. With 4-30:1:friends, there are two players.
# With `foes`, the one who plays has *Juni* and *Juli* at once, which only happens to the characters 4, 9, 15, 22 and 29. In the other
# modes with a seed, it is so with 4-30:1:foes. With 4-30:1:weak (or weak:foes), the first player starts with little health, to see how the others win.
# Something like 3-4 instead of a seed is a fight of those two characters, by number, and 3-4:7 is the same with seed 7.
# It needs sfa3.zip, sfa3.key and dl-1425.bin in roms/. What it writes in dumps/ comes from the ROM.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
script=alpha command=alpha
mode= asks= blows= holds= moves= whole= match= arcade= intros= foes=
if [[ ${1:-} == steps || ${1:-} == blows || ${1:-} == holds || ${1:-} == moves || ${1:-} == asks || ${1:-} == computer || ${1:-} == foes ]]; then
  mode=$1
  [[ $mode != blows ]] || blows=1
  [[ $mode != computer ]] || blows=1 arcade=1
  [[ $mode != holds ]] || holds=1
  [[ $mode != foes ]] || moves=1 arcade=1 foes=1
  [[ $mode != moves && $mode != asks ]] || moves=1
  script=alpha_steps command=alpha-steps
  [[ $mode != asks ]] || asks=1 command=alpha-asks
  shift
elif [[ ${1:-} == stage || ${1:-} == picture ]]; then
  mode=$1 script=alpha_$1 command=alpha-$1
  shift
  [[ $# -gt 0 ]] || set -- {0..31}
elif [[ ${1:-} == scene ]]; then
  mode=scene script=alpha_steps command=alpha-scene moves=1 whole=1
  shift
elif [[ ${1:-} == signs ]]; then
  mode=signs script=alpha_steps command=alpha-signs blows=1 whole=1 match=1
  shift
elif [[ ${1:-} == intros ]]; then
  mode=intros script=alpha_steps command=alpha-intros whole=1 intros=1
  shift
elif [[ ${1:-} == screens ]]; then
  mode=screens script=alpha_screens command=alpha-screens
  shift
  [[ $# -gt 0 ]] || set -- 0:0:quick 5:1 21:0 28:1 30:1 2:1:two
elif [[ ${1:-} == rankings ]]; then
  mode=rankings script=alpha_screens command=alpha-ranking
  shift
  [[ $# -gt 0 ]] || set -- 0 1:3 2:10 3 4:2 5
elif [[ ${1:-} == attract ]]; then
  mode=attract script=alpha_screens command=alpha-attract
  shift
  [[ $# -gt 0 ]] || set -- 8 12 16 16:1 16:3
elif [[ ${1:-} == endings ]]; then
  mode=endings script=alpha_screens command=alpha-ending
  shift
  [[ $# -gt 0 ]] || set -- 0 3 14 16
elif [[ ${1:-} == talks ]]; then
  mode=talks script=alpha_screens command=alpha-talk
  shift
  [[ $# -gt 0 ]] || set -- 0:4 1:8 0:9 8:9
fi
[[ $# -gt 0 ]] || set -- 1 2 3 4 5 6 7 8
# With FN_VIEWER, that one is used and nothing is built, so that many can go at the same time.
viewer=${FN_VIEWER:-$root/target/release/fightnow-viewer}
[[ -n ${FN_VIEWER:-} ]] || cargo build --quiet --release --manifest-path "$root/Cargo.toml" -p fightnow-viewer
mkdir -p "$root/dumps"

compare() {
  local attract= table= new= out=$root/dumps/$command-$mode-${1//:/-}.bin secret=${FN_SECRET:+-secret$FN_SECRET} work result who= seed level= life= style=${FN_STYLE:-} quiet= two= pair= ending= talk= seconds=85
  if [[ $1 == *:computer ]]; then
    arcade=1
    set -- "${1%:computer}"
  fi
  if [[ $1 == *:weak ]]; then
    life=4
    set -- "${1%:weak}"
  fi
  if [[ $1 == *:foes ]]; then
    arcade=1 foes=1
    set -- "${1%:foes}"
  fi
  if [[ $1 == *:pair ]]; then
    arcade=1 pair=1
    set -- "${1%:pair}"
  fi
  if [[ $1 == *:friends ]]; then
    arcade=1 pair=two
    set -- "${1%:friends}"
  fi
  [[ -z ${FN_POSE:-} ]] || seconds=62
  out=${out%.bin}$secret${FN_POSE:+-pose$FN_POSE}.bin
  seed=${1##*:}
  [[ $mode != scene ]] || seconds=62
  [[ $mode != signs ]] || seconds=120
  # In the odd ones, the clock ends them.
  [[ $mode != signs || $((${seed%-*} % 2)) == 0 ]] || match=time
  [[ $1 != *-* ]] || who=${1%:*}
  [[ -z $arcade ]] || level=$((${seed%-*} * 7 % 32))
  # With little health, so that there is time to see how the first round ends.
  [[ $mode != stage ]] || life=1
  if [[ $mode == screens ]]; then
    seconds=90
    [[ -z $foes ]] || seconds=130
    [[ $1 == *:quick ]] || quiet=1
    IFS=: read -r who style _ <<< "$1:0"
    seed=$((who * 3 + style))
    [[ $1 != *:two ]] || two=1 who= style=
  fi
  if [[ $mode == rankings ]]; then
    # Which one, and a place that is new.
    seconds=60 table=${1%:*} attract=24 new=
    [[ $1 != *:* ]] || new=${1#*:}
  fi
  if [[ $mode == attract ]]; then
    # One of the parts of what is seen before somebody starts.
    seconds=60 attract=${1%:*}
    [[ $1 != *:* ]] || table=${1#*:}
  fi
  if [[ $mode == endings ]]; then
    seconds=800 ending=4 style=0 who=${1%:*}
    [[ $1 == *:* ]] || seed=1
  fi
  if [[ $mode == talks ]]; then
    seconds=800 seed=1 style=0 who=${1%:*} talk=${1##*:}
  fi
  work=$(mktemp -d)
  trap 'rm -rf "$work"' EXIT
  mkdir -p "$work/roms/sfa3" "$work/roms/qsound_hle" "$work/home"
  ln -s "$(realpath "$root/roms/sfa3.zip")" "$work/roms/sfa3.zip"
  ln -s "$(realpath "$root/roms/sfa3.key")" "$work/roms/sfa3/sfa3.key"
  ln -s "$(realpath "$root/roms/dl-1425.bin")" "$work/roms/qsound_hle/dl-1425.bin"
  cd "$work"
  HOME=$work/home XDG_RUNTIME_DIR=$work FN_SEED=${seed%-*} FN_WHO=$who FN_BLOWS=$blows FN_HOLDS=$holds FN_MOVES=$moves FN_ASKS=$asks \
    FN_STAGE=$1 FN_LIFE=$life FN_WHOLE=$whole FN_ARCADE=$arcade FN_FOES=$foes FN_PAIR=$pair FN_LEVEL=$level FN_MATCH=$match FN_INTROS=$intros FN_STYLE=$style FN_QUIET=$quiet FN_TWO=$two FN_ENDING=$ending FN_TALK=$talk FN_ATTRACT=$attract FN_TABLE=$table FN_NEW=$new FN_OUT=$out \
    "${MAME:-$(command -v mame || echo /usr/games/mame)}" sfa3 -rompath "$work/roms" \
    -video none -sound none -nothrottle -skip_gameinfo -seconds_to_run $seconds \
    -keyboardprovider none -mouseprovider none -joystickprovider none -lightgunprovider none \
    -cfg_directory "$work/cfg" -nvram_directory "$work/nvram" \
    -autoboot_delay 0 -autoboot_script "$root/tools/mame/$script.lua" > "$work/log" 2>&1 || true
  [[ -s $out ]] || { cat "$work/log" >&2; exit 1; }
  result=$("$viewer" "$command" "$root/roms/sfa3.zip" "$out") ||
    { echo "$1: $result"; exit 1; }
  echo "$1: $result"
  # The bars are in the same dump.
  [[ $mode == signs ]] || return 0
  result=$("$viewer" alpha-hud "$root/roms/sfa3.zip" "$out") ||
    { echo "$1, bars: $result"; exit 1; }
  echo "$1, bars: $result"
}

# One MAME per processor.
export viewer root script command mode asks blows holds moves whole match arcade intros foes
export -f compare
printf '%s\0' "$@" | xargs -0 -P "$(nproc)" -I{} bash -c 'set -eo pipefail; compare "$1"' _ {}
