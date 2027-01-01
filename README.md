# fightnow

Three arcade fighting games on new engines, written from scratch in Rust: *Street Fighter II* (*The World Warrior* and *Champion Edition*),
*Super Street Fighter II* and *Street Fighter Alpha 3*. They play in the browser and on the desktop, and behave like the originals, step by
step: [MAME](https://www.mamedev.org/) is what they are compared with.

**There is nothing of the games here.** No ROMs, graphics or music: you bring your own copy of each ROM set, and everything is read from it. The
files never leave your computer. This project has nothing to do with Capcom, to whom the games and their names belong.

## Play

- **In the browser:** <https://jgermade.github.io/fightnow/>. It keeps your files for the next time, and has controls on the screen for phones.
- **On the desktop:** download the package of your system from the [releases](https://github.com/jgermade/fightnow/releases), and give it the
  file: `fightnow path/to/sf2.zip`.

| Game | File | MAME set |
|---|---|---|
| *Street Fighter II: The World Warrior* | `sf2.zip` | `sf2` (World 910522) |
| *Street Fighter II: Champion Edition* | `sf2ce.zip` | `sf2ceea` (World 920313) |
| *Super Street Fighter II* | `ssf2.zip`, and `ssf2.key` if the key is not inside | `ssf2r1` (World 930911) |
| *Street Fighter Alpha 3* | `sfa3.zip`, and `sfa3.key` if the key is not inside | `sfa3` |

The arrows move, A S D are the punches, Z X C the kicks, and Enter starts. The menu (Escape, or the button of the page) shows all the controls, and any
of them can be changed. Gamepads work too.

## What the arcade did not have

All of it can be turned off, and most of it is off until you choose it in the menu:

- **Widescreen**, with more of the stage at both sides, and walls as far as it shows if you want them there.
- **Soft edges**, **transparency** instead of the meshes of the arcade, and **interpolation**: drawings made between those of the fighters, for now
  of *Ryu*, *Ken* and *E. Honda* above all, and not in *Alpha 3*.
- **Training**, in all the games.
- **Mods**: a zip file with changes to the game. [`MODS.md`](MODS.md) tells how to make one. One that comes with the games corrects known mistakes of
  the arcade.

## Secret ways of Street Fighter Alpha 3

In the arcade mode, hold these buttons and press start at the title, or when joining. The original only has them after the machine has
been on for some days; here they always work.

| Buttons | What it is |
|---|---|
| Three kicks | Two fight together against each of six opponents: two people, or one with the computer. Only at the title. |
| Three punches | Survival: 27 opponents, with one round for each one and the health that is left |
| Light punch and light kick | Classic: blows cannot be stopped with a special move, and guards resist less |
| Medium punch and medium kick | Mazi: all blows hurt more, and the fight is lost with the first round |
| Heavy punch and heavy kick | Saikyo: style X without its meter, but the guard does not break |
| All six | The computer plays as well as it can |

To go straight to the last fight, hold start, light punch, heavy punch and medium kick until the choice of the character ends.

## Training

In any of the games, choose *Training* in the page of the fight of the menu. The partner stands, crouches or jumps, and never guards, guards after
the first blow, or always does. The computer or a second player can also move it. Nobody loses, and the time does not go on.

| Key | Gamepad | What it does |
|---|---|---|
| 1 | Left stick, pressed | Records: you move the partner. Again, to end |
| 2 | Right stick, pressed | The partner repeats what was recorded, until it is pressed again |
| 3 | Back | Both go back to where they started |

The boxes show where somebody can be hit (blue) and what hits (red). The numbers are those of the last blow, in frames: until it hits, while it hits,
and until who did it can move; and the advantage, which is for who did it when it is positive. It can be in any stage, or in one of its three
rooms: a dojo, a gym and the square of a city.

## For launchers

Each release has `fightnow.tar.gz`: the games as an engine with the contract of
[@wasm-gaming/engine-specs](https://github.com/wasm-gaming/engine-specs). `fightnow.sdk.js` tells how to use it.

## Build it

```bash
make install       # the Rust toolchain
make up            # the web version, at http://localhost:8000
make play          # the desktop version, with roms/sf2.zip
make test
```

`make` alone lists everything else. On Linux, the desktop version also needs `make install-sdl`.

- [`STACK.md`](STACK.md): how it is made, and how it is compared with MAME.
- [`AGENTS.md`](AGENTS.md): the rules of the repository, for agents and people.
- [`ROADMAP/`](ROADMAP/) has the plan by date, and [`RECORD/`](RECORD/) what was found and decided.

## Licenses

MIT ([`LICENSE`](LICENSE)). Inside there are translations of parts of [ymfm](LICENSE-ymfm.txt) and of [MAME](LICENSE-cps2crypt.txt), both under BSD-3-Clause,
and the desktop version has [SDL](https://www.libsdl.org/) and the letters of [Inter](crates/desktop/LICENSE-inter.txt) (OFL 1.1).
