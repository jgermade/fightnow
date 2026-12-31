# Plan: moddable engine for three Street Fighter games

Replaces the plan of [2026-12-30](../2026-12-30/overview.md). What changed: *Street Fighter Alpha 3* is closed, and by decision of the user the
games are published before going on with the drawings in between, one fighter at a time. There is a new phase for that, with the launcher of the user.

## Goal

Reimplement the engines of three arcade games with faithful behavior, and open them to mods
(widescreen among others). The user supplies their ROM sets; graphics, music and game data are
read from them. The repository contains nothing from Capcom.

| Order | Game | Variant | MAME set | Board |
|---|---|---|---|---|
| 1 | *Street Fighter II* | *The World Warrior* | `sf2` (World 910522) | CPS1 |
| 1 | *Street Fighter II* | *Champion Edition* | `sf2ceea` (World 920313), which is the one that the user has | CPS1 |
| 2 | *Super Street Fighter II* | | `ssf2r1` (World 930911), which is the one that the user has | CPS2 |
| 3 | *Street Fighter Alpha 3* | | `sfa3`, `sfa3u` | CPS2 |

**Three games, one with two variants:** decided by the user on 2026-12-23. *Champion Edition* is not another game but a variant of
the first one: the same engine, which gets from each variant its data and the few things that it does in another way. The set
that the user supplies tells which one is played. It is done right after *The World Warrior*.

**Closed one at a time:** decided by the user on 2026-12-23. Work on the next game can start before
when it is convenient, for example because they share some logic; the record of that work says why.
That *Super* goes before *Alpha 3* is a proposal, because it is much closer to
what is already done; the user has not chosen the order of those two.

## Principles

1. **Deterministic core:** integers or fixed point, fixed step (~59.64 Hz), no clock or
   I/O inside the simulation.
2. **MAME as the oracle:** nothing counts as faithful until compared frame by frame.
3. **Mods can be disabled:** with all of them off, the game behaves like the original.
4. **Zero assets of the games in the repository:** no ROMs, extracted data or captures. The stages of the training are of this project.

The planned stack is in [`STACK.md`](../../STACK.md).

## Architecture

```text
user's ROM set
  └─ loader (CRC32 validation)
       ├─ graphics: tiles, palettes, sprite composition
       ├─ data: animations, hitboxes, frame data, speeds
       └─ audio: Z80 program and samples

inputs ─> core (simulation) ─> state ─┬─> renderer
                                      └─> sound commands ─> audio subsystem
```

## Schedule

**The bars show order and dependencies only; the dates are placeholders, not estimates.**
Phases 1 to 4, 7 and 9 are done. Phase 10 is the one that goes on.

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
    Training mode               :t6, after p6, 5d
    Phase 7 Champion Edition         :p7, after p6, 14d
    section Other games
    Phase 8 Super Street Fighter II  :p8, after p7, 14d
    Phase 9 Street Fighter Alpha 3   :p9, after p8, 14d
    section Publishing
    Phase 10 Release and launcher    :p10, after p9, 5d
    Drawings in between, by fighter  :d10, after p10, 14d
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

- [x] **Visual:** wider field of view, original game limits. (See the
      [record](../../RECORD/2026-12-23.wide-view.completed.md).)
- [x] Smooth edges, as an option. (See the [record](../../RECORD/2026-12-24.smooth-edges.completed.md).)
- [x] Transparency, as an option, in place of the meshes of the arcade. (See the `2026-12-27.transparency` record.)
- [x] Drawings between those of the fighters, as an option that is off by default. More limbs that turn can be added one
      by one, and *Street Fighter Alpha 3* does not have it. (See the `2026-12-30.drawings-in-between` record.)
- [x] A mod that comes with the game and corrects the known mistakes of the original, off by default. (See the
      `2026-12-30.bug-fixes-mod` record.)
- [x] **Wide logic:** walls and distances change, as an option that is off by default. (See the
      [record](../../RECORD/2026-12-30.wide-walls.completed.md).)
- [x] Review stage edges, HUD and transitions. (See the `2026-12-31.wide-view-review` record, and `2026-12-31.super-wide-view` for
      *Champion Edition* and *Super*.)
- [x] Define the mod format and, optionally, user-supplied audio tracks. (See [`MODS.md`](../../MODS.md) and
      the [record](../../RECORD/2026-12-23.mods.completed.md). Those of the other two games have
      [another one](../../RECORD/2026-12-26.mods-other-games.completed.md).)

### 6. Content and extras

- [x] Remaining characters, one at a time, each validated, with their stages and music. (Guile and
      Blanka are done, and their stages. Zangief and Dhalsim are done, and their stages. Chun-Li is done, and her
      stage. E. Honda is done, and his stage, and those of Ryu and Ken.)
- [x] Bosses, AI and bonus stages. (The bosses and the AI are done, and one player can choose an opponent. See
      the [record](../../RECORD/2026-12-23.one-player.completed.md). The list of opponents is done too, see its
      [record](../../RECORD/2026-12-23.opponents.completed.md). And so are the bonus stages, see
      theirs: [record](../../RECORD/2026-12-23.bonus-stages.completed.md).)
- [x] Title, character select, map, what the winner says, continue and game over. (See the
      [record](../../RECORD/2026-12-23.screens.completed.md).)
- [x] Endings. (In the same record.)
- [x] The ranking and the demonstration of *The World Warrior*, with the story before the title. (See the
      `2026-12-29.world-warrior-ranking-and-attract` record.)
- [x] Training mode, as the one of *Street Fighter 6*, with three stages of its own. (See the `2026-12-30.training-mode` record.)
- [ ] Rollback netcode. (Paused by the user on 2026-12-30.)

**Done when:** the first variant of the first game is closed: everything that the arcade has can be played, from the
title to the endings. (Training mode and netcode are not in the arcade; whether they are needed
to close it is open decision 5.)

### 7. *Champion Edition*, the second variant

- [x] Read its set, and tell which variant a set is.
- [x] Separate what is common to both variants from what is only of one: above all the addresses of the tables,
      which change, and what the program does in another way.
- [x] Balrog, Vega, Sagat and M. Bison as characters of the players, and both players with the same character.
- [x] What it changes in the attacks, the computer, the stages, the music and the screens, compared with MAME as in the
      first variant.

**Needs:** the set of the user, which is there. MAME calls it `sf2ceea`, although the file is called `sf2ce.zip`. First measurements of what it shares with the first game are in the
[record](../../RECORD/2026-12-23.champion-edition.completed.md).

### 8. *Super Street Fighter II*

- [x] CPS2: decrypt the program with the files that the set of the user brings, and read its graphics.
- [x] Decrypt it with a key, for the sets that bring that instead.
- [x] QSound: the sound chip of the board, which is not that of CPS1, and what the game asks it for.
- [ ] Separate what is common to the games from what is only of the first one.
- [x] What the game changes and adds in the fights: characters, stages, board and computer, compared
  with MAME as in the first one.
- [x] The same for its screens from the title to the end of the game: characters, trip, versus, what the winner
  says, and going on.
- [x] The same for the bosses and the bonus stages.
- [x] The same for the endings.
- [x] In the arcade of the three games, another player can come at any time and fight for the place.
- [x] Play it in the desktop and the web, also with mods that change its colors, data or music.

**Needs:** the set and the key that the user has. It is the revision that MAME calls `ssf2r1`,
although the file is called `ssf2.zip`.

### 9. *Street Fighter Alpha 3*

- [x] Read its two sets, and the animations, sprites, boxes and colors of its characters, compared with MAME.
- [x] Its engine, which is another one: meters, air blocking, the three styles, and more.
  - [x] Moving, the view, and the usual punches and kicks, compared step by step.
  - [x] Hits, damage, guarding and falls.
  - [x] The blows that only some characters have.
  - [x] Throws.
  - [x] The motions of the special moves, and when each one can start.
  - [x] What the special moves do. (28 of 28 characters, each one compared: Ryu, Ken, Akuma, Charlie, Chun-Li, Adon, Sodom, Guy, Birdie, Rose, Sagat, Dan, Sakura, Dhalsim, Zangief,
        Balrog, Cammy, E. Honda, Blanka, R. Mika, Cody, Vega, Karin, Juni, Juli, Rolento, Gen and M. Bison.)
  - [x] What everybody has with style V: starting it, the shadows, and how the meter goes down.
- [x] Its stages, its bars and signs, and the accessories of the characters.
- [x] The computer as a player, one fight or the ten opponents one after another. (See the
  `2026-12-26.alpha-3-computer` record.)
- [x] The points against the computer, in the bars and at the end of each round.
- [x] Its screens, from the title to the endings: choosing, versus, what the winner says and going on. (See the
  `2026-12-26.alpha-3-screens` record.)
  - [x] What the winner says, the versus, and what covers a screen before the next one, still out of the game.
  - [x] The prologue, the map, going on, and the end when nobody does, still out of the game too.
  - [x] Choosing the character, the style and the speed, still out of the game too.
  - [x] The backdrop of those that are not over a stage.
  - [x] The title, and all of them in the game, with a challenger and two speeds.
  - [x] The endings. (See the `2026-12-27.alpha-3-endings` record.)
  - [x] The dialogues before and after some fights, and *Balrog* before the last one. (See the `2026-12-27.alpha-3-dialogues` record.)
  - [x] *Juni* and *Juli* together before the last fight of some characters: a fight of three. (See the
    `2026-12-27.alpha-3-fight-of-three` record.)
  - [x] What is seen while nobody plays: the logos, the animated intro, the title, a fight of two computers and the best players, who write
    their initials. (See the `2026-12-29.alpha-3-ranking-and-attract` record.)
- [x] The secret ways of playing, with the start button. (See the `2026-12-27.alpha-3-fight-of-three` record.)
  - [x] *Classic*, *Mazi*, *Saikyo* and the strongest computer.
  - [x] Survival, with its end. (See the `2026-12-30.alpha-3-survival-and-rays` record.)
  - [x] Two against one. (See the `2026-12-30.alpha-3-two-against-one` record.)
- [x] The intros of the characters. (See the `2026-12-26.alpha-3-intros` record.)
- [x] The blows that shake the picture. (See the `2026-12-27.alpha-3-shakes` record.)
- [x] The effects that are still missing in the intros. (See the `2026-12-27.alpha-3-intro-effects` record.)
- [x] The effects and voices of the fights. (Three of them are a step or a row away at times, and it is not known why: see the
  `2026-12-27.alpha-3-fight-effects` record.)
- [x] Its sound: which commands the screens ask for. (See the `2026-12-27.alpha-3-screen-sounds` record.)
- [x] *Vega* climbs the cage of his stage. (See the `2026-12-27.alpha-3-vega-cage` record.)
- [x] Play it in the desktop and the web, also with mods.
- [x] The list of moves in the web page, with what each style has.
- [x] The wide view, and smooth edges by elements. (See the [record](../../RECORD/2026-12-27.wide-and-soft-alpha-3.completed.md).)

**Needs:** the sets and keys that the user has, which MAME recognizes. To compare with MAME, the
two CPS2 games also need `dl-1425.bin`, the program inside of the QSound chip.

### 10. Publishing

- [x] The games as an engine for launchers. (See the `2026-12-31.engine-for-launchers` record.)
- [x] The first release, v0.1.0, with the web version in GitHub Pages. It has no macOS package: GitHub had no machine free.
- [ ] The cards of the games in [play.germade](https://github.com/jgermade/play.germade), the launcher of the user, ready to play.
- [x] Try *Champion Edition* and *Super Street Fighter II* again with their sets: the wide view, the mod that corrects mistakes, and the training. (See the `2026-12-31.super-wide-view` record.)
- [ ] Try a real gamepad, and the window of the desktop on a real computer.

## Risks

| Risk | Mitigation |
|---|---|
| Locating and understanding the ROM tables | Phases 0 and 1 before writing physics |
| Subtle behavior divergences | Comparator in local CI, with the ROM outside the repository |
| CPU AI is a lot of work | Prioritize player versus player |
| Excessive scope | Games are closed one at a time, and so are characters. Starting the next game early needs a reason |
| *Added:* the keys of the CPS2 sets are data of the user, like the ROM | Read them from the set. They never go in the repository |
| Capcom claim | Own name, no assets or logos, no monetization (reduces the risk, does not remove it) |
| *Added:* the original slows down with 68000 load, which a reimplementation does not model | Compare step by step (open decision 2, closed). No slowdown seen so far in Ryu vs. Ken |
| *Added:* linking ymfm (C++) and SDL3 with Rust for the web may not work on the usual Rust WebAssembly target | Prototyped on 2026-12-22 (`2026-12-22.web-prototype` record): core and ymfm work there; SDL3 was not tried and is not needed on the web. ymfm was then translated to Rust, which avoids the C++ |

## Open decisions

Added on 2026-12-22 from the first research pass
(`2026-12-22.phase-0-research` record).

1. **Reimplement, or build on SF2Recomp?** Closed on 2026-12-22 by the user: reimplement
   from scratch. SF2Recomp is a reference only.
2. **How is slowdown compared?** Closed on 2026-12-22 by the user: compare per game-logic
   step and take the original's skipped steps from the MAME dump, instead of modeling 68000
   timing. See the [record](../../RECORD/2026-12-22.step-comparison.completed.md).
3. **SDL3 only on the desktop?** Closed on 2026-12-22 by the user: yes, with a thin page over
   browser APIs on the web.
4. **Project license.** Closed on 2026-12-29 by the user, who left the choice to the agent: MIT, as it goes with what is
   already inside (BSD and zlib) and with the launcher where the games will be. So no GPL-2.0 code is accepted.
5. **What closes the first variant?** Whether it needs the training mode and the netcode, or they
   can wait until the three games are done. Closed on 2026-12-29 by the user: the training mode was for the future. On
   2026-12-30 the user asked for it, and it is done. The netcode is paused.

## Next step

The cards of the launcher (phase 10). After them, the drawings in between of the other fighters, one at a time, which the user reviews
in their sprite editor: *Ryu*, *Ken* and *E. Honda* are done, and *Blanka* is next (`2026-12-30.drawings-in-between`). Later, and without a date: what phase 8 has
open, which is only internal, and the netcode, which is paused by the user.
