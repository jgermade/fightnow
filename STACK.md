# STACK.md

Project-specific rules. Generic rules live in [`AGENTS.md`](./AGENTS.md); this file wins
on conflicts. The plan is in the latest directory under [`ROADMAP/`](./ROADMAP/).

## Project

A moddable reimplementation of the *Street Fighter II: The World Warrior* engine
(MAME set `sf2`, World 910522). The user supplies their own CPS1 ROM set.

## Stack (planned; so far: MAME tooling, ROM data in the core, a viewer, and a web prototype)

| Piece | Choice |
|---|---|
| Core simulation | Rust, no platform dependencies |
| Desktop | SDL3 |
| Web | WebAssembly |
| FM synthesis (YM2151) | [ymfm](https://github.com/aaronsgiles/ymfm) (BSD-3-Clause) over FFI |
| Sound board (Z80, OKI MSM6295) | Emulated |

## Verification commands

### Rust

```bash
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test
```

Tests that need the user's set are reported as *ignored*, with the reason, when
`roms/sf2.zip` is missing; `FIGHTNOW_ROM` points them to another file. All other tests use
synthetic data.

### Against MAME

These need MAME (0.264 was used so far; Ubuntu package `mame`) and the user's set in
`roms/sf2.zip`. Neither is available in hosted CI.

```bash
FN_FROM=1811 tools/mame/dump.sh tools/mame/inputs/ryu-jump-hadouken.txt 2300 dumps/ryu-jump-hadouken.csv
FN_FROM=1811 tools/mame/dump.sh tools/mame/inputs/ryu-walk.txt 1960 dumps/ryu-walk.csv
tools/check_motion.py roms/sf2.zip dumps/ryu-jump-hadouken.csv
tools/check_motion.py roms/sf2.zip dumps/ryu-walk.csv
tools/compare_graphics.sh
```

`compare_graphics.sh` replays every script in `tools/mame/inputs` and compares sprites,
boxes and pictures frame by frame. It needs up to 500 MB in `dumps/` per script while it runs.

### Viewer

```bash
cargo run --release -p fightnow-viewer -- html roms/sf2.zip dumps/ryu.html
```

Writes a page with Ryu's animations and boxes, to open in a browser. It contains graphics
from the ROM: keep it in `dumps/`.

### Web prototype

```bash
rustup target add wasm32-unknown-unknown    # once
tools/check_web.sh                          # needs Node.js and the user's set
python3 -m http.server -d target/web        # to try it, after the check or build_web.sh
```

## Boundaries and invariants

- **No Capcom assets in the repository**: no ROMs, no extracted data, no captures, no
  memory dumps, and no such data embedded in tests or documentation. Local copies go in
  the git-ignored `roms/` and `dumps/`.
- **No GPL code without a license decision.** SF2Recomp is GPL-2.0: do not copy or
  translate its code. Facts learned from its documentation must be cited and then checked
  against the ROM or MAME before the code relies on them.
- **The core has no platform dependencies**: `crates/core` is `no_std` and does no I/O.
- **The core is deterministic**: integer or fixed-point arithmetic, fixed time step, no
  clock and no I/O inside the simulation.
- **MAME is the oracle**: behavior is not called faithful until compared with it.
- **Mods can be turned off**, and with all of them off the game behaves like the original.
- **Do not start other characters** until Phase 4 is closed with Ryu. Ken is the only
  exception: the game does not allow Ryu vs. Ryu.
