//! Mods: changes that somebody else makes to the game, each in a zip file. `MODS.md` explains
//! how to write one.
//!
//! A mod changes a copy of the user's ROM set, before the game starts. Without mods nothing of
//! this takes part in the game.

use crate::{
    palette::{self, Rgb},
    png::Picture,
    rom::{Program, RomSet, Variant},
    sound::track::{self, Track},
    video::{LAYER_GRAPHICS, SPRITE_TILE_COUNT},
    zip::{Zip, ZipError},
};
use alloc::{
    format,
    string::{String, ToString},
    sync::Arc,
    vec,
    vec::Vec,
};
use core::fmt;

/// The file of the zip that says what changes. It can be inside a folder.
const LIST: &str = "mod.txt";
/// The first line of the list. A mod for a later format has another number.
const FORMAT: (&str, &str) = ("fightnow-mod", "1");
/// The game it is for, by its name in MAME.
const GAME: &str = "sf2";
/// No file of a mod is larger than this.
const LARGEST_FILE: u32 = 64 << 20;
const PROGRAM_BYTES: usize = 0x10_0000;
const GRAPHICS_BYTES: usize = 0x60_0000;
/// Tiles of a row of the pages of graphics.
const ROW: usize = 16;
const COLORS: usize = 16;

/// The characters, by their numbers.
const CHARACTERS: [&str; 12] = [
    "ryu", "honda", "blanka", "guile", "ken", "chun-li", "zangief", "dhalsim", "bison", "sagat",
    "balrog", "vega",
];
/// The music that has a name, besides that of the stages of the characters, and its order.
const MUSIC: [(&str, u8); 18] = [
    ("ryu", 0x01),
    ("honda", 0x02),
    ("blanka", 0x03),
    ("ken", 0x04),
    ("guile", 0x05),
    ("chun-li", 0x06),
    ("zangief", 0x07),
    ("dhalsim", 0x08),
    ("balrog", 0x09),
    ("vega", 0x0A),
    ("sagat", 0x0B),
    ("bison", 0x0C),
    ("bonus", 0x0D),
    ("select", 0x0E),
    ("versus", 0x0F),
    ("winner", 0x10),
    ("continue", 0x11),
    ("over", 0x13),
];

/// Why a mod was rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModError {
    /// The zip file cannot be read.
    Zip(ZipError),
    /// There is no list of changes in it.
    NoList,
    /// Something is wrong in this line of the list.
    Line(usize, String),
}

impl fmt::Display for ModError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Zip(error) => write!(f, "{error}"),
            Self::NoList => write!(f, "this is not a mod: there is no {LIST} in the zip file"),
            Self::Line(line, what) => write!(f, "{LIST}, line {line}: {what}"),
        }
    }
}

impl core::error::Error for ModError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Region {
    Program,
    Graphics,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    region: Region,
    at: usize,
    bytes: Vec<u8>,
}

/// Changes to the game. They have been checked, and can be made in any ROM set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mod {
    /// Its name.
    pub name: String,
    /// Who made it, or nothing.
    pub author: String,
    /// What it does, or nothing.
    pub about: String,
    changes: Vec<Change>,
    tracks: Vec<(u8, Arc<Track>)>,
}

/// Which of the graphics a picture changes, by the size of their tiles.
#[derive(Clone, Copy)]
struct Tiles {
    /// Where the first one is.
    start: usize,
    width: usize,
    height: usize,
    count: usize,
}

impl Tiles {
    const fn sprites() -> Self {
        Self { start: 0, width: 16, height: 16, count: SPRITE_TILE_COUNT as usize }
    }

    /// Those of the stage. The smallest ones go in pairs.
    const fn layer(width: usize, height: usize) -> Self {
        let bytes = width * height / 2;
        let count = (GRAPHICS_BYTES - LAYER_GRAPHICS) / bytes;
        // Their numbers have 16 bits.
        let count = if count > 0x1_0000 { 0x1_0000 } else { count };
        Self { start: LAYER_GRAPHICS, width, height, count }
    }

    fn named(name: &str) -> Option<Self> {
        Some(match name {
            "sprites" => Self::sprites(),
            "tiles8" => Self::layer(16, 8),
            "tiles16" => Self::layer(16, 16),
            "tiles32" => Self::layer(32, 32),
            _ => return None,
        })
    }

    fn bytes(self) -> usize {
        self.width * self.height / 2
    }

    /// The changes that put a picture from this tile on.
    fn draw(self, code: usize, picture: &Picture) -> Result<Vec<Change>, String> {
        let Self { width, height, .. } = self;
        let (columns, rows) = (picture.width / width, picture.height / height);
        if !picture.width.is_multiple_of(width) || !picture.height.is_multiple_of(height) {
            return Err(format!("the sides of the picture are not multiples of {width}x{height}"));
        }
        if code % ROW + columns > ROW {
            return Err(format!("the picture goes past the end of its row of {ROW} tiles"));
        }
        if code + (rows - 1) * ROW + columns > self.count {
            return Err(format!("there are only {:#x} tiles", self.count));
        }
        let mut changes = Vec::new();
        for row in 0..rows {
            for column in 0..columns {
                let mut bytes = vec![0; self.bytes()];
                for y in 0..height {
                    let start = (row * height + y) * picture.width + column * width;
                    for (x, pen) in picture.pens[start..start + width].iter().enumerate() {
                        for plane in 0..4 {
                            let bit = pen >> plane & 1;
                            bytes[y * width / 2 + x / 8 * 4 + plane] |= bit << (7 - x % 8);
                        }
                    }
                }
                let at = self.start + (code + row * ROW + column) * self.bytes();
                changes.push(Change { region: Region::Graphics, at, bytes });
            }
        }
        Ok(changes)
    }
}

/// The picture of some tiles as a mod can bring it, to change it. `kind` and `code` are those of
/// the line of the mod: `sprites`, `tiles8`, `tiles16` or `tiles32`, and the number of the first
/// tile. `None` if there are not so many.
pub fn picture(
    graphics: &[u8],
    kind: &str,
    code: usize,
    (columns, rows): (usize, usize),
) -> Option<Picture> {
    let tiles = Tiles::named(kind)?;
    let (width, height) = (columns * tiles.width, rows * tiles.height);
    if columns == 0 || rows == 0 || code % ROW + columns > ROW {
        return None;
    }
    if code + (rows - 1) * ROW + columns > tiles.count {
        return None;
    }
    let mut pens = Vec::with_capacity(width * height);
    for y in 0..height {
        for x in 0..width {
            let tile = code + y / tiles.height * ROW + x / tiles.width;
            let (x, y) = (x % tiles.width, y % tiles.height);
            let at = tiles.start + tile * tiles.bytes() + y * tiles.width / 2 + x / 8 * 4;
            let planes: [u8; 4] = *graphics.get(at..)?.first_chunk()?;
            pens.push((0..4).fold(0, |pen, i| pen | (planes[i] >> (7 - x % 8) & 1) << i));
        }
    }
    Some(Picture { width, height, pens })
}

/// The colors of a character in the fights, or those of an address, as a line of a mod names them.
pub fn palette(program: &Program, place: &str) -> Option<[Rgb; 16]> {
    palette::read(program, colors_at(place).ok()?.try_into().ok()?).ok()
}

fn number(text: &str) -> Result<usize, String> {
    let digits = text.strip_prefix("0x").map(|digits| usize::from_str_radix(digits, 16));
    digits.unwrap_or_else(|| text.parse()).map_err(|_| format!("`{text}` is not a number"))
}

/// Where the colors of a character are in the fights, or those of an address.
fn colors_at(place: &str) -> Result<usize, String> {
    match CHARACTERS.iter().position(|name| *name == place) {
        Some(character) => {
            let (table, offset) = palette::of_character(character as u32);
            Ok((table.0 + offset) as usize)
        }
        None => number(place),
    }
}

/// The colors of a line. `-` leaves one as it was.
fn colors(at: usize, colors: &[&str]) -> Result<Vec<Change>, String> {
    if colors.is_empty() || colors.len() > COLORS {
        return Err(format!("there have to be from 1 to {COLORS} colors"));
    }
    let mut changes = Vec::new();
    for (i, color) in colors.iter().enumerate().filter(|(_, color)| **color != "-") {
        let value = u16::from_str_radix(color, 16).ok().filter(|_| color.len() == 3);
        let value = value.ok_or_else(|| {
            format!("`{color}` is not a color: red, green and blue from 0 to f, as in f80")
        })?;
        let bytes = value.to_be_bytes().to_vec();
        changes.push(Change { region: Region::Program, at: at + 2 * i, bytes });
    }
    Ok(changes)
}

fn data(bytes: &[&str]) -> Result<Vec<u8>, String> {
    let digits = bytes.concat();
    let digits = digits.as_bytes();
    if digits.is_empty() || digits.len() % 2 != 0 {
        return Err("the data has to be pairs of hexadecimal digits".into());
    }
    let pairs = digits.chunks_exact(2).map(|pair| {
        let [high, low] = [pair[0], pair[1]].map(|digit| char::from(digit).to_digit(16));
        Some((high? << 4 | low?) as u8)
    });
    pairs.collect::<Option<_>>().ok_or_else(|| "the data has to be hexadecimal".into())
}

/// The seconds of a track, in its samples.
fn seconds(text: &str, track: &Track) -> Result<usize, String> {
    let time: f64 = text.parse().map_err(|_| format!("`{text}` is not a time in seconds"))?;
    let at = (time * f64::from(track.rate)) as usize;
    if !time.is_finite() || time < 0.0 || at >= track.samples.len() {
        return Err(format!("`{text}` is not inside of the sound"));
    }
    Ok(at)
}

impl Mod {
    /// Whether a zip file is a mod, even if there is something wrong in it.
    pub fn is_one(data: &[u8]) -> bool {
        Zip::new(data).is_ok_and(|zip| list_folder(&zip).is_some())
    }

    /// Reads a mod from the bytes of its zip file.
    pub fn from_zip(data: &[u8]) -> Result<Self, ModError> {
        let zip = Zip::new(data).map_err(ModError::Zip)?;
        let folder = list_folder(&zip).ok_or(ModError::NoList)?;
        let read = |name: &str| {
            let entry = zip.entries().iter().find(|entry| {
                entry.name.strip_prefix(&folder).is_some_and(|rest| rest.replace('\\', "/") == name)
            });
            let entry = entry.ok_or_else(|| format!("there is no {name} in the zip file"))?;
            if entry.size > LARGEST_FILE {
                return Err(format!("{name}: it is too large"));
            }
            zip.read(entry).map_err(|error| format!("{name}: {error}"))
        };
        let list = read(LIST).map_err(|what| ModError::Line(1, what))?;
        let list = String::from_utf8_lossy(&list);
        Self::from_list(&list, &read)
    }

    fn from_list(
        list: &str,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<Self, ModError> {
        let mut new = Self {
            name: String::new(),
            author: String::new(),
            about: String::new(),
            changes: Vec::new(),
            tracks: Vec::new(),
        };
        let (mut has_format, mut has_game) = (false, false);
        let mut end = 1;
        for (i, line) in list.trim_start_matches('\u{FEFF}').lines().enumerate() {
            end = i + 1;
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let (word, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let rest = rest.trim();
            let wrong = |what| ModError::Line(end, what);
            if !has_format {
                if word != FORMAT.0 {
                    return Err(wrong(format!("the first line has to be `{} 1`", FORMAT.0)));
                }
                if rest != FORMAT.1 {
                    return Err(wrong("this mod is for another version of fightnow".into()));
                }
                has_format = true;
                continue;
            }
            match word {
                "name" => new.name = rest.into(),
                "author" => new.author = rest.into(),
                "about" => new.about = rest.into(),
                "game" if rest == GAME => has_game = true,
                "game" => return Err(wrong(format!("this mod is for `{rest}`, not for `{GAME}`"))),
                _ => new.change(word, rest, read).map_err(wrong)?,
            }
        }
        let missing = |what: &str| Err(ModError::Line(end, format!("there is no line for {what}")));
        match () {
            () if !has_format => missing(FORMAT.0),
            () if !has_game => missing("the `game`"),
            () if new.name.is_empty() => missing("the `name`"),
            () => Ok(new),
        }
    }

    /// Adds the change of a line.
    fn change(
        &mut self,
        word: &str,
        rest: &str,
        read: &dyn Fn(&str) -> Result<Vec<u8>, String>,
    ) -> Result<(), String> {
        let words: Vec<_> = rest.split_whitespace().collect();
        let changes = match (word, words.as_slice()) {
            ("data", [at, bytes @ ..]) => {
                vec![Change { region: Region::Program, at: number(at)?, bytes: data(bytes)? }]
            }
            ("colors", [at, list @ ..]) => colors(colors_at(at)?, list)?,
            ("sprites" | "tiles8" | "tiles16" | "tiles32", [code, file]) => {
                let picture = Picture::read(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
                let tiles = Tiles::named(word).ok_or("there are no such tiles")?;
                tiles.draw(number(code)?, &picture).map_err(|e| format!("{file}: {e}"))?
            }
            ("music", [place, file, options @ ..]) => {
                let named = MUSIC.iter().find(|(name, _)| name == place);
                let order = named.map_or_else(|| number(place), |(_, order)| Ok((*order).into()));
                let order = order?.try_into().ok().filter(|order| track::is_music(*order));
                let order = order.ok_or_else(|| format!("`{place}` is not music of the game"))?;
                let mut track =
                    Track::read_wav(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
                for option in options {
                    match option.split_once('=') {
                        None if *option == "once" => track.again = None,
                        Some(("loop", time)) => track.again = Some(seconds(time, &track)?),
                        Some(("volume", volume)) => {
                            let volume = number(volume)?;
                            track.volume = volume.min(400) as u32;
                        }
                        _ => return Err(format!("`{option}` is not known")),
                    }
                }
                self.tracks.push((order, Arc::new(track)));
                return Ok(());
            }
            ("data" | "colors" | "sprites" | "tiles8" | "tiles16" | "tiles32" | "music", _) => {
                return Err(format!("something is missing or left over after `{word}`"));
            }
            _ => return Err(format!("`{word}` is not known")),
        };
        for Change { region, at, bytes } in &changes {
            let size = if *region == Region::Program { PROGRAM_BYTES } else { GRAPHICS_BYTES };
            if at.checked_add(bytes.len()).is_none_or(|end| end > size) {
                return Err(format!("{at:#x} is out of the ROM"));
            }
        }
        self.changes.extend(changes);
        Ok(())
    }

    /// Makes the changes. After several mods, what more than one of them changes is as the last
    /// one says.
    pub fn apply(&self, rom: &mut RomSet) {
        // The other games have their data in other places. *Champion Edition* still shares graphics and music.
        let variant = rom.program.variant();
        if variant == Variant::Super {
            return;
        }
        let is_there = |region| variant == Variant::WorldWarrior || region == Region::Graphics;
        for Change { region, at, bytes } in self.changes.iter().filter(|one| is_there(one.region)) {
            let all = match region {
                Region::Program => rom.program.all_mut(),
                Region::Graphics => &mut rom.graphics,
            };
            if let Some(place) = all.get_mut(*at..*at + bytes.len()) {
                place.copy_from_slice(bytes);
            }
        }
        for (order, track) in &self.tracks {
            rom.tracks.retain(|(place, _)| place != order);
            rom.tracks.push((*order, track.clone()));
        }
    }
}

/// The folder of the list of a mod inside its zip, with its last slash. The nearest one to the
/// root counts.
fn list_folder(zip: &Zip) -> Option<String> {
    let folders = zip.entries().iter().filter_map(|entry| {
        let folder = entry.name.strip_suffix(LIST)?;
        // The Mac adds a hidden copy of each file.
        let is_folder = folder.is_empty() || folder.ends_with(['/', '\\']);
        (is_folder && !folder.starts_with("__MACOSX")).then(|| folder.to_string())
    });
    folders.min_by_key(String::len)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        palette::common_sprite_palette, png::tests::png, sound::track::tests::wav,
        video::sprite_tile, zip::tests::stored_zip,
    };

    const START: &str = "fightnow-mod 1\ngame sf2\nname One\n";

    fn blank() -> RomSet {
        RomSet {
            program: Program::new(vec![0; PROGRAM_BYTES]),
            graphics: vec![0; GRAPHICS_BYTES],
            sound_program: Vec::new(),
            samples: Vec::new(),
            tracks: Vec::new(),
        }
    }

    fn read(lines: &str, files: &[(&str, &[u8])]) -> Result<Mod, ModError> {
        let list = [START, lines].concat();
        let files = [&[(LIST, list.as_bytes())], files].concat();
        Mod::from_zip(&stored_zip(&files))
    }

    #[test]
    fn a_mod_says_what_it_is() {
        let list = "\u{FEFF}# Mine\r\n\r\nfightnow-mod 1\r\ngame sf2\r\nname  Two words \r\n\
                    author Me\r\nabout It does nothing\r\n";
        let data = stored_zip(&[
            ("__MACOSX/mine/mod.txt", b"?"),
            ("mine/other/mod.txt", b"?"),
            ("mine/mod.txt", list.as_bytes()),
        ]);
        assert!(Mod::is_one(&data));
        let one = Mod::from_zip(&data).unwrap();
        assert_eq!([one.name, one.author, one.about], ["Two words", "Me", "It does nothing"]);
        let other = stored_zip(&[("notmod.txt", b""), ("sf2e_30g.11e", b"")]);
        assert!(!Mod::is_one(&other) && !Mod::is_one(b"no"));
        assert_eq!(Mod::from_zip(&other), Err(ModError::NoList));
    }

    #[test]
    fn data_and_colors_change_the_program() {
        let lines = "data 0x100 01 0203 fF\ndata 512 0A\ncolors ken f80 - 123\ncolors 0x300 fff\n\
                     colors sagat 00f\n";
        let mut rom = blank();
        rom.program.all_mut()[0x8_AD5C] = 7;
        read(lines, &[]).unwrap().apply(&mut rom);
        let program = &rom.program;
        assert_eq!(program.bytes(0x100), Some([1, 2, 3, 0xFF, 0]));
        assert_eq!((program.u8(0x200), program.u16(0x300)), (Some(10), Some(0xFFF)));
        let colors = common_sprite_palette(program, 5).unwrap();
        assert_eq!(colors[..4], [0xFF80, 0xF700, 0xF123, 0xF000]);
        assert_eq!(palette::sprites(program, 9).unwrap()[16][0], [0, 0, 255]);
        assert_eq!(super::palette(program, "sagat").unwrap()[0], [0, 0, 255]);
        assert_eq!(super::palette(program, "0xFFFF0"), None);
    }

    #[test]
    fn the_other_games_keep_their_program() {
        let mut rom = blank();
        rom.program = Program::champion(vec![0; 0x1000]);
        read("data 0x100 01", &[]).unwrap().apply(&mut rom);
        assert_eq!(rom.program.u8(0x100), Some(0));
        rom.program = Program::super_game(vec![0; 0x1000]);
        read("music 1 a.wav", &[("a.wav", &wav(1, 16, 8000, &[1]))]).unwrap().apply(&mut rom);
        assert!(rom.tracks.is_empty());
    }

    #[test]
    fn the_example_is_right() {
        let list = include_bytes!("../../../examples/mods/green-ryu/mod.txt");
        let one = Mod::from_zip(&stored_zip(&[("green-ryu/mod.txt", list)])).unwrap();
        assert!(!one.changes.is_empty() && !one.author.is_empty() && !one.about.is_empty());
    }

    #[test]
    fn the_last_mod_wins() {
        let one = read("data 0 01 01\nmusic ryu a.wav", &[("a.wav", &wav(1, 16, 8000, &[1]))]);
        let two = read("data 1 02\nmusic 1 a.wav once", &[("a.wav", &wav(1, 16, 8000, &[2]))]);
        let mut rom = blank();
        one.unwrap().apply(&mut rom);
        two.unwrap().apply(&mut rom);
        assert_eq!(rom.program.bytes(0), Some([1, 2, 0]));
        let tracks: Vec<_> = rom.tracks.iter().map(|(at, one)| (*at, one.samples[0])).collect();
        assert_eq!(tracks, [(1, 2)]);
    }

    #[test]
    fn pictures_change_the_tiles() {
        // Two sprites, one over the other. The second one has a point in its last corner.
        let mut rows = vec![0; 32 * 17];
        rows[1] = 9;
        rows[32 * 17 - 1] = 5;
        let sprites = png(16, 8, 3, &rows, 32);
        let small = png(16, 8, 3, &rows[..17 * 8], 8);
        let mut rom = blank();
        let lines = "sprites 0x23 a/s.png\ntiles8 0x11 a/t.png";
        read(lines, &[("a/s.png", &sprites), ("a/t.png", &small)]).unwrap().apply(&mut rom);
        let tile = |code| sprite_tile(&rom.graphics, code).unwrap();
        assert_eq!((tile(0x23)[0], tile(0x33)[255]), (9, 5));
        let changed = |range: core::ops::Range<usize>| {
            rom.graphics[range].iter().filter(|byte| **byte != 0).count()
        };
        // Each point has two bits.
        assert_eq!((changed(0..LAYER_GRAPHICS), changed(0..GRAPHICS_BYTES)), (4, 6));
        assert_eq!(rom.graphics[LAYER_GRAPHICS + 0x11 * 64], 0x80);
        // And back.
        let again = picture(&rom.graphics, "sprites", 0x23, (1, 2)).unwrap();
        assert_eq!(again, Picture::read(&sprites).unwrap());
        assert_eq!(picture(&rom.graphics, "tiles8", 0x11, (1, 1)).unwrap().pens[0], 9);
        assert_eq!(picture(&rom.graphics, "sprites", 0x2F, (2, 1)), None);
        assert_eq!(picture(&rom.graphics, "tiles32", 0xFFF, (1, 2)), None);
        assert!(picture(&rom.graphics, "tiles32", 0xFFF, (1, 1)).is_some());
    }

    #[test]
    fn music_has_options() {
        let file = wav(1, 16, 8000, &[5; 8000]);
        let lines = "music bison a.wav loop=0.5 volume=80\nmusic over a.wav once";
        let tracks = read(lines, &[("a.wav", &file)]).unwrap().tracks;
        let [(12, one), (0x13, two)] = &tracks[..] else { panic!("{tracks:?}") };
        assert_eq!((one.again, one.volume, two.again, two.volume), (Some(4000), 80, None, 50));
    }

    #[test]
    fn errors_say_the_line_and_what_is_wrong() {
        let sound = wav(1, 16, 8000, &[5; 8000]);
        let wide = png(32, 8, 3, &[0; 33 * 16], 16);
        let odd = png(15, 8, 3, &[0; 16 * 16], 16);
        let files: &[(&str, &[u8])] =
            &[("a.wav", &sound), ("wide.png", &wide), ("odd.png", &odd), ("bad.png", b"?")];
        for (line, part) in [
            ("jump 1", "`jump` is not known"),
            ("data 5", "pairs"),
            ("data 5 123", "pairs"),
            ("data 5 zz", "hexadecimal"),
            ("data five 01", "`five` is not a number"),
            ("data 0xFFFFF 0102", "0xfffff is out of the ROM"),
            ("data 0xFFFFFFFFFFFFFFFF 01", "out of the ROM"),
            ("colors ryu", "from 1 to 16"),
            ("colors akuma fff", "`akuma` is not a number"),
            ("colors ryu fffff", "is not a color"),
            ("colors 0xFFFFF fff", "out of the ROM"),
            ("sprites 0", "something is missing"),
            ("sprites 0 no.png", "there is no no.png in the zip file"),
            ("sprites 0 bad.png", "bad.png: it is not a PNG file"),
            ("sprites 0 odd.png", "multiples of 16x16"),
            ("sprites 0xF wide.png", "past the end of its row"),
            ("sprites 0x9000 wide.png", "only 0x9000 tiles"),
            ("tiles32 0 wide.png", "multiples of 32x32"),
            ("music 0x24 a.wav", "is not music"),
            ("music 300 a.wav", "is not music"),
            ("music ryu odd.png", "odd.png: it is not a WAV file"),
            ("music ryu a.wav loop=1", "not inside"),
            ("music ryu a.wav loop=-1", "not inside"),
            ("music ryu a.wav loop=NaN", "not inside"),
            ("music ryu a.wav slow", "`slow` is not known"),
            ("game ssf2", "this mod is for `ssf2`"),
        ] {
            let error = read(line, files).unwrap_err().to_string();
            assert!(error.starts_with("mod.txt, line 4: ") && error.contains(part), "{error}");
        }
        let whole = |list: &str| {
            Mod::from_zip(&stored_zip(&[(LIST, list.as_bytes())])).unwrap_err().to_string()
        };
        assert!(whole("name One").contains("the first line has to be `fightnow-mod 1`"));
        assert!(whole("fightnow-mod 2").contains("another version"));
        assert!(whole("").contains("no line for fightnow-mod"));
        assert!(whole("fightnow-mod 1\nname One").contains("no line for the `game`"));
        assert!(whole("fightnow-mod 1\ngame sf2").contains("no line for the `name`"));
    }
}
