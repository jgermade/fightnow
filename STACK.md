# STACK.md

Project-specific rules. Generic rules live in [`AGENTS.md`](./AGENTS.md); this file wins
on conflicts. The plan is in the latest directory under [`ROADMAP/`](./ROADMAP/).

## Project

A moddable reimplementation of the *Street Fighter II: The World Warrior* engine
(MAME set `sf2`, World 910522). The user supplies their own CPS1 ROM set.

## Stack (planned, nothing is implemented yet)

| Piece | Choice |
|---|---|
| Core simulation | Rust, no platform dependencies |
| Desktop | SDL3 |
| Web | WebAssembly |
| FM synthesis (YM2151) | [ymfm](https://github.com/aaronsgiles/ymfm) (BSD-3-Clause) over FFI |
| Sound board (Z80, OKI MSM6295) | Emulated |

## Verification commands

None yet: there is no code. Add them here together with the first crate.

## Boundaries and invariants

- **No Capcom assets in the repository**: no ROMs, no extracted data, no captures, no
  memory dumps, and no such data embedded in tests or documentation. Local copies go in
  the git-ignored `roms/` and `dumps/`.
- **No GPL code without a license decision.** SF2Recomp is GPL-2.0: do not copy or
  translate its code. Facts learned from its documentation must be cited and then checked
  against the ROM or MAME before the code relies on them.
- **The core is deterministic**: integer or fixed-point arithmetic, fixed time step, no
  clock and no I/O inside the simulation.
- **MAME is the oracle**: behavior is not called faithful until compared with it.
- **Mods can be turned off**, and with all of them off the game behaves like the original.
- **Do not start other characters** until Phase 4 is closed with Ryu.
