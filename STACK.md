# STACK.md

Project-specific rules. Generic rules live in [`AGENTS.md`](./AGENTS.md); this file wins
on conflicts. The plan is in the latest directory under [`ROADMAP/`](./ROADMAP/).

## Project

A moddable reimplementation of the *Street Fighter II: The World Warrior* engine
(MAME set `sf2`, World 910522). The user supplies their own CPS1 ROM set.
Its second variant, *Champion Edition* (MAME set `sf2ceea`), is also there, and so is *Super Street Fighter II* (`ssf2r1`).
*Street Fighter Alpha 3* has its own engine in `crates/core/src/alpha/`. Its set is `sfa3.zip`, and `sfa3.key` can be next to it. All of them can be
played from the title to the endings, on the desktop and the web.

## Stack

| Piece | Choice |
|---|---|
| Core simulation | Rust, no platform dependencies |
| Desktop | SDL3, with the crate `sdl3`, which compiles SDL and leaves it inside of the program. `LICENSE-sdl3.txt` goes with it |
| Letters of the desktop menu | Inter (OFL 1.1), drawn with the crate `fontdue`. `LICENSE-inter.txt` goes with it |
| Web | WebAssembly and browser APIs, without SDL3 or Emscripten |
| FM synthesis (YM2151) | The part of [ymfm](https://github.com/aaronsgiles/ymfm) (BSD-3-Clause) that it needs, translated to Rust. `LICENSE-ymfm.txt` goes with every package |
| Decryption of the CPS2 sets that bring a key | The code of [MAME](https://github.com/mamedev/mame) for it (BSD-3-Clause), translated to Rust. `LICENSE-cps2crypt.txt` goes with every package |
| Sound boards (Z80 with OKI MSM6295, and Z80 with QSound) | Emulated |

## Verification commands

`make install` prepares the toolchain and `make test` runs what follows under *Rust* and *Web*
(the latter only with the user's set). `make build` leaves everything in `dist/`.

SDL3 is compiled from source, which needs CMake and a C compiler. On Linux it also needs the
headers of X11, Wayland, ALSA and others: `make install-sdl` installs them on Debian and Ubuntu.

### Rust

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests that need the user's set are reported as *ignored*, with the reason, when
`roms/sf2.zip`, `roms/sf2ce.zip`, `roms/ssf2.zip`, `roms/sfa3.zip` or `roms/sfa3.key` is missing; `FIGHTNOW_ROM`, `FIGHTNOW_CHAMPION_ROM`, `FIGHTNOW_SUPER_ROM`,
`FIGHTNOW_ALPHA_ROM` and `FIGHTNOW_ALPHA_KEY` point them to other files. All other tests use synthetic data.

### Against MAME

These need MAME (0.264 was used so far; Ubuntu package `mame`) and the user's set in
`roms/sf2.zip`. Neither is available in hosted CI.

```bash
tools/compare_steps.sh
tools/compare_graphics.sh
tools/compare_random.sh
tools/compare_sound.sh
```

`compare_graphics.sh` replays every script in `tools/mame/inputs`, but `rounds-*` and `cpu-*`, and compares
the stage, sprites, boxes and whole pictures frame by frame. It needs up to 500 MB in `dumps/` per script while it runs.

`compare_steps.sh` checks which frames advance the game and that the simulation goes through
the same states on every step, from the wait before a round to the pose of the winner. See
`RECORD/2026-12-22.step-comparison`, `RECORD/2026-12-22.phase-2-movement`,
`RECORD/2026-12-22.phase-2-attacks`, `RECORD/2026-12-22.phase-2-specials`,
`RECORD/2026-12-22.phase-2-knockout`, `RECORD/2026-12-22.phase-2-clock` and
`RECORD/2026-12-22.stage`. The stage is compared too, and so is the whole list of sprites that
the game draws (`RECORD/2026-12-22.hud`).

With `SET=sf2ceea` in the environment, those two compare *Champion Edition*, with `roms/sf2ce.zip`.
`SET=ssf2r1` is for *Super Street Fighter II*: `tools/mame/dump.sh` works with it, and also needs
`roms/ssf2.key` and `roms/dl-1425.bin`.

`tools/compare_alpha.sh` plays random fights of *Street Fighter Alpha 3* and checks the sprites and colors of the players. It needs
`roms/sfa3.zip`, `roms/sfa3.key` and `roms/dl-1425.bin`. See `RECORD/2026-12-25.alpha-3-characters`.
With `steps` first, the players only move, and our own fight has to be the same after every step. With `blows`, they
punch and kick too, until something that we do not have yet happens. With `holds`, one of them tries to hold the
other one again and again. With `moves`, they do the motions of the special moves, with the meter full (`FN_MOTIONS` chooses some of them).
See `RECORD/2026-12-25.alpha-3-engine`.
With `scene`, the objects that our fight would leave for the hardware have to be in the list of the game. With `signs`, whole matches are
compared: the big texts, what the announcer says, and the bars (`RECORD/2026-12-25.alpha-3-engine`). With FN_LAST=1, their second round is
the one that decides, as after some draws.
With FN_POSE from 1 to 6, `scene` fights end soon, with the first one as the winner and holding that button for a pose; with 0, the clock ends
the round, and with FN_LAST=1 it is the last one of the match, which the winner wins (`RECORD/2026-12-27.alpha-3-fight-effects`).
With `computer`, the original plays against somebody at random (`RECORD/2026-12-26.alpha-3-computer`). With `intros`, how the characters
come in is compared, as `intros 0-3:1`, or `0-10:1:computer` with the second one played by the computer (`RECORD/2026-12-26.alpha-3-intros`).
`fightnow-viewer alpha-play ROM FIRST SECOND STAGE PICTURES OUT.ppm` plays a match with inputs at random; with `OUT.wav`, it writes its sound.
`alpha-arcade ROM PLAYERS PICTURES EVERY LUCK OUT.ppm` does it with the game of the arcade, and writes small pictures of all of it.
`arcade`, with the same arguments, does it with the other three games. With 3 players, nobody plays.
`alpha-wide ROM FIRST LAST OUT.ppm [SMOOTH]` writes the wide view of some stages, at both ends and in the middle. From 5 to 9, SMOOTH is
as from 0 to 4 with what is transparent (`RECORD/2026-12-27.transparency`).
`alpha-epilogue ROM WHO EVERY OUT.ppm [SMOOTH]` writes that of how the story of a character ends
(WHO 100 is the end of the survival mode, and 101 that of two against one), and
`tools/compare_alpha.sh endings` compares it with MAME.
`alpha-dialogue ROM WHO BEATEN COUNT EVERY OUT.ppm` writes that of the start of the fight that comes after having beaten so many, and
`tools/compare_alpha.sh screens` compares the screens around the fights, and the sounds that they ask for
(`RECORD/2026-12-26.alpha-3-screens`, `RECORD/2026-12-27.alpha-3-screen-sounds`).
`tools/compare_alpha.sh talks` compares with MAME what is said before some fights and after them (`RECORD/2026-12-27.alpha-3-dialogues`).
`tools/compare_alpha.sh foes 4-30:2` compares a fight against *Juni* and *Juli* at once, and `scene 4-30:2:foes` also what is seen of it
(`RECORD/2026-12-27.alpha-3-fight-of-three`).
`tools/compare_alpha.sh asks A-B:SEED…` compares each step of a fight in which the players do things all the time: the sounds
that are asked for and how many effects there are (`RECORD/2026-12-27.alpha-3-fight-effects`). `alpha-asks` of the viewer
compares those dumps again.
`24-24:5` instead of a seed is a fight of number 24 against itself, with seed 5.

`tools/alpha/` has what helps to read the program of *Street Fighter Alpha 3*, and is not one of the checks. `listing.py` lists the code
of a move, from what `fightnow-viewer program` writes, and needs Python's `capstone`. `moves_in.py` says which special moves some dumps
have, and `player.py` what a player had in some steps. What they write comes from the ROM: it goes in `dumps/` or `.tmp/`.

`compare_random.sh` checks every random number of the same scripts, from power-on.

`compare_sound.sh` checks what the program of the sound board writes to its chips, and when. The
orders that the fight sends to the board are checked by `compare_steps.sh`, step by step. See
`RECORD/2026-12-23.sound`. It can fail once in many scripts without an error of ours: when an
order comes a few microseconds before a write of the board, MAME can run its processors in
another order than its log says. Then the write that differs is next to an order in the log.

### Desktop

```bash
make play                                                  # with roms/sf2.zip
cargo run --release -p fightnow-desktop -- path/to/sf2.zip
```

The game starts with the title of the arcade, which waits for `1` or Enter (`2` for the second player) or the
start button. With the controls of two players, who does not play can come at any time with theirs. Escape or that button, when the game does not wait for it, open the menu. The settings are in `settings.txt`, in the folder that
the system has for them: on Linux, `~/.local/share/fightnow/fightnow`. There are no automatic
tests of the window; `RECORD/2026-12-23.desktop-and-controls` says how it was tried without one.

### Viewer

```bash
cargo run --release -p fightnow-viewer -- html roms/sf2.zip dumps/ryu.html
```

Writes a page with Ryu's animations and boxes, to open in a browser. It contains graphics
from the ROM: keep it in `dumps/`. With `roms/sfa3.zip`, and its key next to it, a last argument says whose page it is: `"R. Mika"`.

```bash
FN_SOUND=1 tools/mame/dump.sh tools/mame/inputs/ryu-ko.txt 3250 dumps/ko.csv
cargo run --release -p fightnow-viewer -- sound roms/sf2.zip dumps/ko.csv.sound dumps/ko.wav
```

Plays on our sound board what the game asked for in MAME, compares it, and writes what is heard.

```bash
cargo run --release -p fightnow-viewer -- tiles roms/sf2.zip sprites 0x0 16x16 dumps/ryu.png ryu
```

Writes graphics as a picture that a mod can bring back with changes. [`MODS.md`](./MODS.md) explains the
mods. The examples in `examples/mods/` must not have anything from the ROM.

### Web

```bash
tools/check_web.sh    # needs Node.js and the user's set. With another one: roms/sfa3.zip roms/sfa3.key
make up               # to try it, at http://localhost:8000
```

`crates/web/engine/` turns the same page into an engine for launchers, with the contract of `@wasm-gaming/engine-specs`
(`RECORD/2026-12-31.engine-for-launchers`). `engine-specs.js` is that package as it is published, and is not edited here.

```bash
make build-engine                                                             # dist/engine
node tools/check_engine.cjs sfa3=roms/sfa3.zip key=roms/sfa3.key              # needs Playwright
```

## Releases

- `.github/workflows/build.yml` tests and builds every commit to `main`, without the ROM.
- `.github/workflows/release.yml` is started by hand on `main`, choosing which part of the
  version to increase. It runs the build, publishes a GitHub release with the packages and
  deploys the web version to GitHub Pages.
- One of its packages is `fightnow.tar.gz`, the engine for launchers, which is the web version again with its version written in it.
  [play.germade](https://github.com/jgermade/play.germade) downloads it by its version: its name and its folders cannot change.
- If the macOS build does not finish, the release goes on without it and says so in the
  summary of the run, which GitHub marks as failed. Everything else is required.
- Its pre-release option publishes `v1.2.3-rc.1`, `-rc.2`... of the chosen version, marked as
  a pre-release. It also updates GitHub Pages, which shows the last release of any kind.
- Git tags (`v1.2.3`) are the only record of the version; the crates stay at `0.0.0`.
- The Rust version is fixed in `rust-toolchain.toml`.

## Boundaries and invariants

- **No Capcom assets in the repository**: no ROMs, no extracted data, no captures, no
  memory dumps, and no such data embedded in tests or documentation. Local copies go in
  the git-ignored `roms/` and `dumps/`.
- **The rooms of the training** (`crates/core/assets/rooms`) are art of the owner of the project. `tools/make_rooms.py` makes them from the
  originals, which are not here. It needs Python with Pillow, and only has to be used to change them.
- **The project is MIT (`LICENSE`), so no GPL code.** SF2Recomp is GPL-2.0: do not copy or
  translate its code. Facts learned from its documentation must be cited and then checked
  against the ROM or MAME before the code relies on them.
- **The core has no platform dependencies**: `crates/core` is `no_std` and does no I/O.
- **The core is deterministic**: integer or fixed-point arithmetic, fixed time step, no
  clock and no I/O inside the simulation.
- **MAME is the oracle**: behavior is not called faithful until compared with it.
- **Mods can be turned off**, and with all of them off the game behaves like the original.
- **Games are closed one at a time**, in the order of the plan. Work on the next one can start
  before when it is convenient, for example because they share logic: say why in the record.
- **One character at a time**, each compared with MAME before the next. Phase 4 is closed with
  Ryu and Ken. Guile, Blanka, E. Honda, Chun-Li, Zangief and Dhalsim came next.
