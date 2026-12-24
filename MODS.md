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

## Making one

A mod is a zip file with a text file called `mod.txt`, and the files that it names. They can be
inside a folder. [`examples/mods/green-ryu`](examples/mods/green-ryu/mod.txt) is a whole one:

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

The first line has the version of this format. `game` is the ROM set that the mod is for, by its
name in MAME; now it can only be `sf2`. `name` is needed too, and `author` and `about` are not. In *Champion Edition*
these mods only change the graphics and the music, since its colors and data are in other places, and in *Super Street
Fighter II* they do nothing.

The numbers can be decimal, or hexadecimal after `0x`. The names of files have no spaces, and
folders are separated with `/`.

**Do not put in a mod anything taken from the ROM set, or music or drawings that are not yours to
share.**

### `colors PLACE COLOR...`

Up to 16 colors, one after another. Each one is red, green and blue, from `0` to `f`, as in `f80`:
the machine has no more shades. `-` leaves a color as it was. The place is one of these:

- A character, in the fights: `ryu`, `honda`, `blanka`, `guile`, `ken`, `chun-li`, `zangief`,
  `dhalsim`, `balrog`, `vega`, `sagat` or `bison`. The names are those outside of Japan.
- The address of 16 colors in the program. Those of the sprites that all the stages share start at
  `0x8acba`, with 32 bytes for each 16 colors. Those of the stages start at `0xc0000`, `0xc5000` and
  `0xca000`, one for each layer, with 32 lists for each stage.

The last of the 16 colors is not drawn: it is where the picture lets see what is behind.

### `sprites CODE FILE`, `tiles8`, `tiles16` and `tiles32`

A picture that takes the place of some graphics, in PNG, with a list of colors (*indexed*) of which
it uses the first 16. Only the places in that list count, and not its colors: those are changed with
`colors`. Point 15 is not drawn.

The graphics are pages of 16 tiles across, and `CODE` is the number of the first tile that changes.
The next one down is 16 more. The sides of the picture are whole tiles:

| Line      | What it changes                         | Size of a tile | Codes            |
| --------- | --------------------------------------- | -------------- | ---------------- |
| `sprites` | Characters, projectiles, most letters   | 16x16          | up to `0x8fff`   |
| `tiles8`  | The front layer. The tiles go in pairs  | 16x8           | up to `0x7fff`   |
| `tiles16` | The stages                              | 16x16          | up to `0x3fff`   |
| `tiles32` | The background of the stages            | 32x32          | up to `0xfff`    |

`fightnow-viewer`, in this repository, takes the graphics out to draw over them. This writes the
first 256 tiles of the sprites, with the colors of Ryu:

```sh
cargo run --release -p fightnow-viewer -- tiles roms/sf2.zip sprites 0x0 16x16 dumps/ryu.png ryu
```

### `music PLACE FILE [loop=SECONDS] [once] [volume=PERCENT]`

A WAV file of 16 bits, with one channel or two, that plays instead of some music. The two channels
are played together: the machine has only one. The sounds of the fight go over it, and it stops and
fades when the original would.

- `loop=SECONDS`: where it goes on after its end. If it is not said, from the start.
- `once`: it does not start again.
- `volume=PERCENT`: 50 if it is not said, which is about as loud as the original.

The place is the stage of a character, with the names of above, or `bonus`, `select` (choosing the
character), `versus`, `winner` (after a fight), `continue`, `over`, or the number of any other music
of the game, from `0x01` to `0x1f`.

### `data ADDRESS BYTES...`

Hexadecimal bytes that change those of the program from that address on, as the main processor sees
them. This game does not run the program of the ROM: only the tables of data that it reads make a
difference, such as animations, boxes, damage and texts. The documentation of the source code says
where many of them are.

### What cannot be changed yet

The recorded voices and sounds, the program of the sound board, and the rules that are not in the
tables.
