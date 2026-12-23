# Plan: moddable Street Fighter II engine

## Goal

Reimplement the SF2 engine with arcade-faithful behavior and open it to mods (widescreen
among others). The user supplies their CPS1 ROM; graphics, music and game data are read
from it. The repository contains nothing from Capcom.

**Starting assumption:** *The World Warrior*, MAME set `sf2` (World 910522). Other
revisions come later.

## Principles

1. **Deterministic core:** integers or fixed point, fixed step (~59.64 Hz), no clock or
   I/O inside the simulation.
2. **MAME as the oracle:** nothing counts as faithful until compared frame by frame.
3. **Mods can be disabled:** with all of them off, the game behaves like the original.
4. **Zero assets in the repository:** no ROMs, extracted data or captures.

The planned stack is in [`STACK.md`](../../STACK.md).

## Architecture

```text
user's ROM
  └─ loader (CRC32 validation)
       ├─ graphics: tiles, palettes, sprite composition
       ├─ data: animations, hitboxes, frame data, speeds
       └─ audio: Z80 program and samples

inputs ─> core (simulation) ─> state ─┬─> renderer
                                      └─> sound commands ─> audio subsystem
```

## Schedule

The original plan gives no durations. **The bars show order and dependencies only; the
dates are placeholders, not estimates.** Replace them when Phase 0 closes.

```mermaid
gantt
    title Order of phases (placeholder dates)
    dateFormat YYYY-MM-DD
    section Foundations
    Phase 0 Research            :p0, 2026-12-22, 14d
    Phase 1 Graphics            :p1, after p0, 14d
    section Engine
    Phase 2 Simulation          :p2, after p1, 14d
    Phase 3 Audio               :p3, after p2, 14d
    section Product
    Phase 4 Minimal game        :p4, after p3, 14d
    Phase 5 Widescreen and mods :p5, after p4, 14d
    Phase 6 Content and extras  :p6, after p5, 14d
```

## Phases

### 0. Research

- [ ] Try [SF2Recomp](https://github.com/Xalcker/SF2Recomp) and review its widescreen
      documentation. (Documentation reviewed; not built or run, which needs the ROM.)
- [ ] Find disassemblies and documentation of the data structures. (Started.)
- [ ] Set up MAME with Lua scripts that dump positions, states, health and RNG. (Done for
      position, pose, health and RNG; states are missing.)
- [ ] Settle the open decisions below.

**Done when:** there is a reproducible dump of a fight with recorded inputs. *(A first
scripted dump is reproducible; a full fight is still to be recorded.)*

### 1. Graphics

- [x] ROM loader and validation.
- [x] Decode tiles and palettes.
- [x] Locate the composition and animation tables.
- [x] Viewer for Ryu with all his animations and boxes.

**Done when:** the viewer visually matches MAME. *(Met on 2026-12-22: no different pixel in
4,822 frames. See the [record](../../RECORD/2026-12-22.phase-1-graphics.completed.md). The web
build prototype that the risk table placed in this phase was also done.)*

### 2. Simulation

- [x] Walking, crouching, jumping and pushing. (See the
      [record](../../RECORD/2026-12-22.phase-2-movement.completed.md).)
- [x] Normal attacks, throws, hitboxes, hitstun, blocking and dizziness. (See the
      [record](../../RECORD/2026-12-22.phase-2-attacks.completed.md).)
- [x] Specials with their input windows; projectiles. (See the
      [record](../../RECORD/2026-12-22.phase-2-specials.completed.md).)
- [ ] RNG and the quirks that affect combos. (Generator done; each use comes with the move or
      effect that makes it, see the [record](../../RECORD/2026-12-22.rng.completed.md).)
- [x] Automatic comparator against the MAME dumps. (`tools/compare_steps.sh`.)

**Done when:** Ryu vs. Ken matches step by step in several recorded matches. *(Changed
from Ryu vs. Ryu: the `sf2` set does not let both players pick the same character. Ken is
therefore needed from this phase on, as the only exception to "Ryu first".)*

### 3. Audio

- [x] Emulate the Z80, YM2151 and OKI.
- [x] Send from the core the same commands as the 68000. (Those of a fight. The other screens
      are not in the game yet.) See the [record](../../RECORD/2026-12-23.sound.completed.md).

**Done when:** the command sequence matches MAME's.

### 4. Minimal game

- [x] One stage, HUD, rounds and two players. (See the records of the
      [stage](../../RECORD/2026-12-22.stage.completed.md) and the
      [HUD](../../RECORD/2026-12-22.hud.completed.md).)
- [x] Controllers, remapping, web build with controls on the screen for phones, and desktop
      version ([record](../../RECORD/2026-12-23.desktop-and-controls.completed.md)).

**Done when:** a full match can be played on desktop and in the browser. *(Met on 2026-12-23,
with Ryu against Ken.)*

### 5. Widescreen and mods

- [ ] **Visual:** wider field of view, original game limits.
- [ ] **Wide logic:** walls and distances change; flagged as a different mode.
- [ ] Review stage edges, HUD and transitions.
- [ ] Define the mod format and, optionally, user-supplied audio tracks.

### 6. Content and extras

- [ ] Remaining characters, one at a time, each validated.
- [ ] Bosses, AI and bonus stages.
- [ ] Training mode and rollback netcode.

## Risks

| Risk | Mitigation |
|---|---|
| Locating and understanding the ROM tables | Phases 0 and 1 before writing physics |
| Subtle behavior divergences | Comparator in local CI, with the ROM outside the repository |
| CPU AI is a lot of work | Prioritize player versus player |
| Excessive scope | Do not go beyond Ryu until Phase 4 is closed |
| Capcom claim | Own name, no assets or logos, no monetization (reduces the risk, does not remove it) |
| *Added:* the original slows down with 68000 load, which a reimplementation does not model | Compare step by step (open decision 2, closed). No slowdown seen so far in Ryu vs. Ken |
| *Added:* linking ymfm (C++) and SDL3 with Rust for the web may not work on the usual Rust WebAssembly target | Prototyped on 2026-12-22 ([record](../../RECORD/2026-12-22.web-prototype.WIP.md)): core and ymfm work there; SDL3 was not tried and is not needed on the web. ymfm was then translated to Rust, which avoids the C++ |

## Open decisions

Added on 2026-12-22 from the first research pass
([record](../../RECORD/2026-12-22.phase-0-research.WIP.md)).

1. **Reimplement, or build on SF2Recomp?** Closed on 2026-12-22 by the user: reimplement
   from scratch. SF2Recomp is a reference only.
2. **How is slowdown compared?** Closed on 2026-12-22 by the user: compare per game-logic
   step and take the original's skipped steps from the MAME dump, instead of modeling 68000
   timing. See the [record](../../RECORD/2026-12-22.step-comparison.completed.md).
3. **SDL3 only on the desktop?** Closed on 2026-12-22 by the user: yes, with a thin page over
   browser APIs on the web.
4. **Project license.** Needed before accepting any GPL-2.0 code.

## First step

Done on 2026-12-22: recorded jumps, a hadouken and walking by Ryu in MAME, and located the
ROM tables that produce the movement and the animation. See the record.

**Next:** phase 5, with the wider field of view first. The [desktop version and the
controls](../../RECORD/2026-12-23.desktop-and-controls.completed.md), the
[sound](../../RECORD/2026-12-23.sound.completed.md), the
[HUD](../../RECORD/2026-12-22.hud.completed.md), the
[stage](../../RECORD/2026-12-22.stage.completed.md), what follows a knockout and the clock are
done: see also the records of the
[knockout](../../RECORD/2026-12-22.phase-2-knockout.completed.md) and the
[clock](../../RECORD/2026-12-22.phase-2-clock.completed.md).
