# Mods

A mod is a zip file with changes to the game: colors, graphics, music and data. The game makes the
changes in memory each time it starts, over the ROM set of the player, whose file is never touched.
With all the mods off, the game is the original one.

## Using them

Open the menu, then **Mods**, then **Add a mod**, or drop the zip file on the game. Each mod can be
turned on and off there. The game starts again with the changes when the menu is closed.

- In the web page, the mods stay in the browser, as the ROM set does. They change the game in the
  order in which they were added.
- In the desktop game, they are the zip files of the folder `mods`, next to its settings:
  `~/.local/share/fightnow/fightnow/mods` in Linux, `~/Library/Application Support/fightnow/fightnow/mods`
  in macOS and `%APPDATA%\fightnow\fightnow\mods` in Windows. They change the game in the order of
  their names. To remove one, delete its file.

If two mods change the same thing, the last one wins. If a mod breaks the game, all of them are
turned off.

### Bug fixes

The first of the list comes with the game, for all the games. It corrects mistakes of the original, which are there as in the arcade while
it is off. Mistakes that people play with, such as the combos, stay. So do those whose right behavior is not known.

*The World Warrior* and *Champion Edition*:

- The camera does not go up when a player is under the floor.
- *The World Warrior*: who wins the last round wins the match, also if the other one had won one before. *Chun-Li*'s spinning kick
  that comes by luck is as strong as its button. *E. Honda* can charge from the first step of a round. A strong hit no longer takes for
  the rest of the round a place for objects that it does not use, and the pieces of the car last what they should.
- *Champion Edition*: after a turn punch with the kicks, *Balrog* no longer does another one. His dash punch waits, as his other moves do, if
  somebody is hitting him. The computer sees that *Sagat* attacks with his special moves. The psycho crusher of *M. Bison* lasts 32, 34 or
  36 steps, and not 32, 36 or 62. The dust of *E. Honda* stops when he does.

*Super Street Fighter II*:

- The camera, the dust and the psycho crusher, as above.
- *Vega* can dive from the wall with a kick that comes after the stick.
- *Ryu*'s weak punch from near can be repeated, and his weak kick from near is the near one again.
- The computer: the legs of *E. Honda* go to the side to which he moves, and *Guile*'s low kick is repeated as a kick.
- The water of the bath of *E. Honda* does not blink, and the end of the first health bar is always drawn.

*Street Fighter Alpha 3*:

- *Cammy*'s move that waits for a blow no longer makes the game believe that it is the other one who stops attacking.
- What *Blanka* juggles with after winning is seen from the start, also when it goes to the left.

## Making one

A mod is a zip file with a text file called `mod.txt`, and the files that it names. They can be
inside a folder. [`examples/mods/green-ryu`](examples/mods/green-ryu/mod.txt) is a whole one, and
[`green-ryu-alpha`](examples/mods/green-ryu-alpha/mod.txt) is another one for *Alpha 3*:

```sh
cd examples/mods && zip -r green-ryu.zip green-ryu
```

`mod.txt` has a line for each thing. Empty lines, and those that start with `#`, do nothing.

```
fightnow-mod 1
game sf2
name Green Ryu
author Somebody
about Ryu wears green in the fights

colors ryu - - - - - - - - beb 9d9 7b7 5a5 484 363
sprites 0x0000 stand.png
music ryu theme.wav loop=12.5
data 0x6378 00 02
```

The first line has the version of this format. `name` is needed too, and `author` and `about` are
not. `game` is the game that the mod is for, by its name in MAME. In the other games it does nothing:

| `game` | What it is                                                                                 |
| ------ | ------------------------------------------------------------------------------------------ |
| `sf2`  | *Street Fighter II*. In *Champion Edition* only its graphics and its music change, since the colors and the data are in other places there |
| `ssf2` | *Super Street Fighter II*                                                                  |
| `sfa3` | *Street Fighter Alpha 3*                                                                   |

The numbers can be decimal, or hexadecimal after `0x`. The names of files have no spaces, and
folders are separated with `/`.

**Do not put in a mod anything taken from the ROM set, or music or drawings that are not yours to
share.**

### `colors PLACE COLOR...`

Up to 16 colors, one after another. Each one is red, green and blue, from `0` to `f`, as in `f80`:
the machine has no more shades. `-` leaves a color as it was. The place is one of these:

- A character, in the fights. The names are those outside of Japan:
  - `ryu`, `honda`, `blanka`, `guile`, `ken`, `chun-li`, `zangief`, `dhalsim`, `balrog`, `vega`,
    `sagat` or `bison`.
  - `ssf2` also has `cammy`, `hawk`, `fei-long` and `dee-jay`.
  - `sfa3` has `ryu`, `ken`, `akuma`, `charlie`, `chun-li`, `adon`, `sodom`, `guy`, `birdie`, `rose`,
    `bison`, `sagat`, `dan`, `sakura`, `rolento`, `dhalsim`, `zangief`, `gen`, `balrog`, `cammy`,
    `honda`, `blanka`, `mika`, `cody`, `vega`, `karin`, `juni` and `juli`.
- `NAME/SET`, as in `ryu/2`, in the games where each character has several sets of colors. `ryu` is
  the first one. `ssf2` has 8, and `sfa3` has 6: style A chosen with a punch and with a kick, then
  the same for X, and for V.
- `NAME/SET/LIST`, as in `ryu/2/3`: some sets have more than one list of 16 colors. Those of `sfa3`
  have 5. The first one is that of the character, and the others are those of the lights and of what
  they throw.
- The address of 16 colors in the program. In `sf2`, those of the sprites that all the stages share
  start at `0x8acba`, with 32 bytes for each 16 colors. Those of the stages start at `0xc0000`,
  `0xc5000` and `0xca000`, one for each layer, with 32 lists for each stage.

The last of the 16 colors is not drawn: it is where the picture lets see what is behind.

### `sprites CODE FILE`, `tiles8`, `tiles16` and `tiles32`

A picture that takes the place of some graphics, in PNG, with a list of colors (*indexed*) of which
it uses the first 16. Only the places in that list count, and not its colors: those are changed with
`colors`. Point 15 is not drawn.

The graphics are pages of 16 tiles across, and `CODE` is the number of the first tile that changes.
The next one down is 16 more. The sides of the picture are whole tiles:

| Line      | What it changes                        | Size  | Last in `sf2` | In `ssf2` | In `sfa3` |
| --------- | -------------------------------------- | ----- | ------------- | --------- | --------- |
| `sprites` | Characters, projectiles, most letters  | 16x16 | `0x8fff`      | `0xffff`  | `0x3ffff` |
| `tiles8`  | The front layer. The tiles go in pairs | 16x8  | `0x7fff`      | `0xffff`  | `0xffff`  |
| `tiles16` | The stages                             | 16x16 | `0x3fff`      | `0x5fff`  | `0xffff`  |
| `tiles32` | The background of the stages           | 32x32 | `0xfff`       | `0x9ff`   | `0xbfff`  |

`fightnow-viewer`, in this repository, takes the graphics out to draw over them. This writes the
first 256 tiles of the sprites, with the colors of Ryu:

```sh
cargo run --release -p fightnow-viewer -- tiles roms/sf2.zip sprites 0x0 16x16 dumps/ryu.png ryu
```

### `music PLACE FILE [loop=SECONDS] [once] [volume=PERCENT]`

A WAV file of 16 bits, with one channel or two, that plays instead of some music. The two channels
are played together, as in the first machine, which has only one. The sounds of the fight go over it, and it stops and
fades when the original would.

- `loop=SECONDS`: where it goes on after its end. If it is not said, from the start.
- `once`: it does not start again.
- `volume=PERCENT`: 50 if it is not said, or 20 in `ssf2` and `sfa3`, which is about as loud as the
  original.

The place is the stage of a character, with the names of above, or the number of some music of the
game: up to `0x1f` in `sf2`, `0x43` in `ssf2` and `0x2f` in `sfa3`. Besides, `sf2` and `ssf2` have
`select` (choosing the character), `versus`, `winner` (after a fight), `continue` and `over`, and
`sf2` has `bonus`. Some characters share their music, and then it changes for all of them.

### `data ADDRESS BYTES...`

Hexadecimal bytes that change those of the program from that address on, as the main processor sees
them. In `ssf2` and `sfa3` that is without its encryption. This game does not run the program of the ROM: only the tables of data that it reads make a
difference, such as animations, boxes, damage and texts. The documentation of the source code says
where many of them are.

### What cannot be changed yet

The recorded voices and sounds, the program of the sound board, and the rules that are not in the
tables.
