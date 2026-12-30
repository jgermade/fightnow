//! Mods: changes that somebody else makes to the game, each in a zip file. `MODS.md` explains
//! how to write one.
//!
//! A mod changes a copy of the user's ROM set, before the game starts. Without mods nothing of
//! this takes part in the game.

use crate::{
    alpha::{self, character::Style},
    any::AnySet,
    fight::super_colors_at,
    palette::{self, Rgb, decode_color},
    png::Picture,
    rom::{Kind, Memory, Variant},
    sound::{orders, track::Track},
    video::{LAYER_GRAPHICS, SECOND_LAYER_GRAPHICS, SPRITE_TILE_COUNT},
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
/// No file of a mod is larger than this.
const LARGEST_FILE: u32 = 64 << 20;
/// Tiles of a row of the pages of graphics.
const ROW: usize = 16;
/// How loud the tracks are if nobody says it, in 1/100, in the games of the second board: their music is not so loud.
const SECOND_BOARD_VOLUME: u32 = 20;
const COLORS: usize = 16;

/// The characters, by their numbers. The last four are only in *Super Street Fighter II*.
const CHARACTERS: [&str; 16] = [
    "ryu", "honda", "blanka", "guile", "ken", "chun-li", "zangief", "dhalsim", "bison", "sagat",
    "balrog", "vega", "cammy", "hawk", "fei-long", "dee-jay",
];
/// Those of *Street Fighter Alpha 3*, and their numbers there.
const ALPHA_CHARACTERS: [(&str, u8); 28] = [
    ("ryu", 0),
    ("ken", 1),
    ("akuma", 2),
    ("charlie", 3),
    ("chun-li", 4),
    ("adon", 5),
    ("sodom", 6),
    ("guy", 7),
    ("birdie", 8),
    ("rose", 9),
    ("bison", 10),
    ("sagat", 11),
    ("dan", 12),
    ("sakura", 13),
    ("rolento", 14),
    ("dhalsim", 15),
    ("zangief", 16),
    ("gen", 17),
    ("balrog", 21),
    ("cammy", 22),
    ("honda", 24),
    ("blanka", 25),
    ("mika", 26),
    ("cody", 27),
    ("vega", 28),
    ("karin", 29),
    ("juni", 30),
    ("juli", 31),
];
/// The music that has a name, and its order.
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

/// The same in *Super Street Fighter II*. That of the stages is looked for in its program.
const SUPER_MUSIC: [(&str, u8); 5] =
    [("select", 0x34), ("versus", 0x35), ("winner", 0x36), ("continue", 0x37), ("over", 0x39)];

/// The games that a mod can be for. Each one has its data and its graphics in other places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Game {
    /// *Street Fighter II*. In *Champion Edition* the same mods only change graphics and music.
    First,
    /// *Super Street Fighter II*.
    Super,
    /// *Street Fighter Alpha 3*.
    Alpha,
}

impl Game {
    const ALL: [Self; 3] = [Self::First, Self::Super, Self::Alpha];

    /// Its name in MAME.
    const fn name(self) -> &'static str {
        match self {
            Self::First => "sf2",
            Self::Super => "ssf2",
            Self::Alpha => "sfa3",
        }
    }

    /// Its name.
    const fn title(self) -> &'static str {
        match self {
            Self::First => "Street Fighter II",
            Self::Super => "Super Street Fighter II",
            Self::Alpha => "Street Fighter Alpha 3",
        }
    }

    const fn of(kind: Kind) -> Self {
        match kind {
            Kind::Street(Variant::Super) => Self::Super,
            Kind::Street(_) => Self::First,
            Kind::Alpha(_) => Self::Alpha,
        }
    }

    const fn bytes(self, region: Region) -> usize {
        match (region, self) {
            (Region::Program, Self::First) => 0x10_0000,
            (Region::Program, Self::Super) => 0x28_0000,
            (Region::Program, Self::Alpha) => 0x40_0000,
            (Region::Graphics, Self::First) => 0x60_0000,
            (Region::Graphics, Self::Super) => 0xC0_0000,
            (Region::Graphics, Self::Alpha) => 0x200_0000,
        }
    }

    /// The number of a character.
    fn character(self, name: &str) -> Option<u8> {
        let count = match self {
            Self::First => 12,
            Self::Super => CHARACTERS.len(),
            Self::Alpha => {
                return ALPHA_CHARACTERS.iter().find(|one| one.0 == name).map(|one| one.1);
            }
        };
        CHARACTERS[..count].iter().position(|one| *one == name).map(|index| index as u8)
    }

    /// How many sets of colors each character has, and how many lists there are in each set.
    const fn sets(self) -> [u8; 2] {
        match self {
            Self::First => [1, 1],
            // Not all of the characters have so many lists.
            Self::Super => [8, 15],
            Self::Alpha => [6, 5],
        }
    }

    /// Whether an order is for music.
    fn has_music(self, order: u8) -> bool {
        match self {
            Self::First => crate::sound::track::is_music(order),
            Self::Super => (1..=0x43).contains(&order) && u16::from(order) != orders::POINTS,
            Self::Alpha => (1..=0x2F).contains(&order),
        }
    }
}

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

/// Some place of the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    At(usize),
    /// The colors of a character: their number, the set, and the list of it. Where they are is in the program.
    Colors([u8; 3]),
}

impl Place {
    /// The colors of a character, as in `ryu`, `ryu/2` or `ryu/2/3`, or an address.
    fn of_colors(game: Game, place: &str) -> Result<Self, String> {
        let mut parts = place.split('/');
        let Some(character) = parts.next().and_then(|name| game.character(name)) else {
            return number(place).map(Self::At);
        };
        let mut chosen = [0; 2];
        for ((one, most), part) in chosen.iter_mut().zip(game.sets()).zip(parts.by_ref()) {
            let number = number(part)?;
            if !(1..=usize::from(most)).contains(&number) {
                return Err(format!("`{place}`: it goes from 1 to {most}, and not to {number}"));
            }
            *one = number as u8 - 1;
        }
        if parts.next().is_some() {
            return Err(format!("`{place}` has something left over"));
        }
        Ok(Self::Colors([character, chosen[0], chosen[1]]))
    }

    /// Its address, if there is something there.
    fn find(self, game: Game, program: &Memory) -> Option<usize> {
        let [character, set, list] = match self {
            Self::At(at) => return Some(at),
            Self::Colors(colors) => colors,
        };
        let at = match game {
            Game::First => {
                let (table, offset) = palette::of_character(character.into());
                table.0 + offset
            }
            Game::Super => super_colors_at(program, character, set, list).ok()??,
            Game::Alpha => {
                let style = Style::ALL[usize::from(set / 2)];
                let owner = alpha::character::Character { index: character, style, is_bare: false };
                owner.colors_at(program, set % 2 == 1).ok()? + 32 * u32::from(list)
            }
        };
        Some(at as usize)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    region: Region,
    place: Place,
    /// How far from there.
    skipped: usize,
    bytes: Vec<u8>,
}

/// Some music of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Music {
    Order(u8),
    /// That of the stage of a character, which is in the program.
    Of(u8),
}

impl Music {
    fn named(game: Game, name: &str) -> Result<Self, String> {
        let list = match game {
            Game::First => &MUSIC[..],
            Game::Super => &SUPER_MUSIC,
            Game::Alpha => &[],
        };
        if let Some((_, order)) = list.iter().find(|one| one.0 == name) {
            return Ok(Self::Order(*order));
        }
        if let Some(character) = game.character(name) {
            return Ok(Self::Of(character));
        }
        let order = u8::try_from(number(name)?).ok().filter(|order| game.has_music(*order));
        order.map(Self::Order).ok_or_else(|| format!("`{name}` is not music of the game"))
    }

    /// Its order.
    fn find(self, set: &AnySet) -> Option<u8> {
        let character = match self {
            Self::Order(order) => return Some(order),
            Self::Of(character) => character,
        };
        match set {
            AnySet::Street(rom) => orders::music(&rom.program, character.into()).ok()?,
            AnySet::Alpha(rom) => alpha::music(&rom.program, character).ok()?,
        }
        .try_into()
        .ok()
    }
}

/// Changes to a game. They have been checked, and can be made in any ROM set: in those of the other games, they do
/// nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mod {
    /// Its name.
    pub name: String,
    /// Who made it, or nothing.
    pub author: String,
    /// What it does, or nothing.
    pub about: String,
    game: Game,
    changes: Vec<Change>,
    tracks: Vec<(Music, Arc<Track>)>,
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
    const fn sprites(game: Game) -> Self {
        let count = match game {
            Game::First => SPRITE_TILE_COUNT as usize,
            Game::Super => 0x1_0000,
            // Four times what their numbers can say. The position of each sprite has the rest.
            Game::Alpha => 0x4_0000,
        };
        Self { start: 0, width: 16, height: 16, count }
    }

    /// Those of the stage. The smallest ones go in pairs.
    const fn layer(game: Game, width: usize, height: usize) -> Self {
        let start = match game {
            Game::First => LAYER_GRAPHICS,
            Game::Super => SECOND_LAYER_GRAPHICS[if width == height { width / 16 } else { 0 }],
            Game::Alpha => alpha::stage::GRAPHICS,
        };
        let count = (game.bytes(Region::Graphics) - start) / (width * height / 2);
        // Their numbers have 16 bits.
        let count = if count > 0x1_0000 { 0x1_0000 } else { count };
        Self { start, width, height, count }
    }

    fn named(game: Game, name: &str) -> Option<Self> {
        Some(match name {
            "sprites" => Self::sprites(game),
            "tiles8" => Self::layer(game, 16, 8),
            "tiles16" => Self::layer(game, 16, 16),
            "tiles32" => Self::layer(game, 32, 32),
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
                let place = Place::At(at);
                changes.push(Change { region: Region::Graphics, place, skipped: 0, bytes });
            }
        }
        Ok(changes)
    }
}

/// The picture of some tiles as a mod can bring it, to change it. `kind` and `code` are those of
/// the line of the mod: `sprites`, `tiles8`, `tiles16` or `tiles32`, and the number of the first
/// tile. `None` if there are not so many.
pub fn picture(
    set: &AnySet,
    kind: &str,
    code: usize,
    (columns, rows): (usize, usize),
) -> Option<Picture> {
    let tiles = Tiles::named(Game::of(set.kind()), kind)?;
    let graphics = match set {
        AnySet::Street(rom) => &rom.graphics,
        AnySet::Alpha(rom) => &rom.graphics,
    };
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
    Some(Picture { width, height, pens, colors: Vec::new() })
}

/// The colors of a character in the fights, or those of an address, as a line of a mod names them.
pub fn palette(set: &AnySet, place: &str) -> Option<[Rgb; 16]> {
    let game = Game::of(set.kind());
    let program = program(set);
    let at: u32 = Place::of_colors(game, place).ok()?.find(game, program)?.try_into().ok()?;
    let mut colors = [[0; 3]; COLORS];
    for (color, at) in colors.iter_mut().zip((at..).step_by(2)) {
        *color = decode_color(program.u16(at)? | 0xF000);
    }
    Some(colors)
}

fn program(set: &AnySet) -> &Memory {
    match set {
        AnySet::Street(rom) => &rom.program,
        AnySet::Alpha(rom) => &rom.program,
    }
}

fn number(text: &str) -> Result<usize, String> {
    let digits = text.strip_prefix("0x").map(|digits| usize::from_str_radix(digits, 16));
    digits.unwrap_or_else(|| text.parse()).map_err(|_| format!("`{text}` is not a number"))
}

/// The colors of a line. `-` leaves one as it was.
fn colors(place: Place, colors: &[&str]) -> Result<Vec<Change>, String> {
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
        changes.push(Change { region: Region::Program, place, skipped: 2 * i, bytes });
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
        let list = list.trim_start_matches('\u{FEFF}');
        // What the other lines mean depends on it, wherever it is.
        let game = list.lines().find_map(|line| {
            let (word, name) = line.trim().split_once(char::is_whitespace)?;
            Game::ALL.into_iter().find(|game| word == "game" && game.name() == name.trim())
        });
        let mut new = Self {
            game: game.unwrap_or(Game::First),
            name: String::new(),
            author: String::new(),
            about: String::new(),
            changes: Vec::new(),
            tracks: Vec::new(),
        };
        let (mut has_format, mut has_game) = (false, false);
        let mut end = 1;
        for (i, line) in list.lines().enumerate() {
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
                "game" if rest == new.game.name() => has_game = true,
                "game" => {
                    let names = Game::ALL.map(Game::name).join("`, `");
                    return Err(wrong(format!("this mod is for `{rest}`, and not for `{names}`")));
                }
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
                let place = Place::At(number(at)?);
                vec![Change { region: Region::Program, place, skipped: 0, bytes: data(bytes)? }]
            }
            ("colors", [at, list @ ..]) => colors(Place::of_colors(self.game, at)?, list)?,
            ("sprites" | "tiles8" | "tiles16" | "tiles32", [code, file]) => {
                let picture = Picture::read(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
                let tiles = Tiles::named(self.game, word).ok_or("there are no such tiles")?;
                tiles.draw(number(code)?, &picture).map_err(|e| format!("{file}: {e}"))?
            }
            ("music", [place, file, options @ ..]) => {
                let music = Music::named(self.game, place)?;
                let mut track =
                    Track::read_wav(&read(file)?).map_err(|e| format!("{file}: {e}"))?;
                if self.game != Game::First {
                    track.volume = SECOND_BOARD_VOLUME;
                }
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
                self.tracks.push((music, Arc::new(track)));
                return Ok(());
            }
            ("data" | "colors" | "sprites" | "tiles8" | "tiles16" | "tiles32" | "music", _) => {
                return Err(format!("something is missing or left over after `{word}`"));
            }
            _ => return Err(format!("`{word}` is not known")),
        };
        for Change { region, place, skipped, bytes } in &changes {
            let Place::At(at) = place else { continue };
            let at = at.saturating_add(*skipped);
            let size = self.game.bytes(*region);
            if at.checked_add(bytes.len()).is_none_or(|end| end > size) {
                return Err(format!("{at:#x} is out of the ROM"));
            }
        }
        self.changes.extend(changes);
        Ok(())
    }

    /// The name of the game that it is for.
    pub fn game(&self) -> &'static str {
        self.game.title()
    }

    /// Whether it changes something in a game.
    pub fn is_for(&self, kind: Kind) -> bool {
        self.game == Game::of(kind)
    }

    /// Makes the changes, if it is for this game. After several mods, what more than one of them changes is as the
    /// last one says.
    pub fn apply(&self, set: &mut AnySet) {
        if !self.is_for(set.kind()) {
            return;
        }
        // It has its data in other places, and still shares graphics and music.
        let keeps_program = set.kind() == Kind::Street(Variant::ChampionEdition);
        for Change { region, place, skipped, bytes } in &self.changes {
            let Some(at) = place.find(self.game, program(set)) else { continue };
            let at = at + skipped;
            if *region == Region::Graphics {
                let graphics = match set {
                    AnySet::Street(rom) => &mut rom.graphics,
                    AnySet::Alpha(rom) => &mut rom.graphics,
                };
                if let Some(place) = graphics.get_mut(at..at + bytes.len()) {
                    place.copy_from_slice(bytes);
                }
            } else if !keeps_program {
                match set {
                    AnySet::Street(rom) => rom.program.change(at, bytes),
                    AnySet::Alpha(rom) => rom.program.change(at, bytes),
                }
            }
        }
        for (music, track) in &self.tracks {
            let Some(order) = music.find(set) else { continue };
            let tracks = match set {
                AnySet::Street(rom) => &mut rom.tracks,
                AnySet::Alpha(rom) => &mut rom.tracks,
            };
            tracks.retain(|(place, _)| *place != order);
            tracks.push((order, track.clone()));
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
        alpha::{AlphaSet, Version},
        palette::common_sprite_palette,
        png::tests::png,
        rom::{Program, RomSet},
        sound::track::tests::wav,
        video::sprite_tile,
        zip::tests::stored_zip,
    };
    use alloc::boxed::Box;

    const START: &str = "fightnow-mod 1\ngame sf2\nname One\n";

    fn street(program: Program, graphics: usize) -> AnySet {
        AnySet::Street(Box::new(RomSet {
            program,
            graphics: vec![0; graphics],
            sound_program: Vec::new(),
            samples: Vec::new(),
            tracks: Vec::new(),
        }))
    }

    fn blank() -> AnySet {
        street(Program::new(vec![0; 0x10_0000]), 0x60_0000)
    }

    fn alpha(program: Vec<u8>) -> AnySet {
        AnySet::Alpha(Box::new(AlphaSet {
            version: Version::World,
            program: Memory::plain(program),
            graphics: vec![0; 0x200_0000],
            sound_program: Vec::new(),
            samples: Vec::new(),
            tracks: Vec::new(),
        }))
    }

    fn rom(set: &AnySet) -> &RomSet {
        let AnySet::Street(rom) = set else { panic!("it is another game") };
        rom
    }

    fn tracks(set: &AnySet) -> &[(u8, Arc<Track>)] {
        match set {
            AnySet::Street(rom) => &rom.tracks,
            AnySet::Alpha(rom) => &rom.tracks,
        }
    }

    /// One for another game.
    fn read_for(game: &str, lines: &str) -> Result<Mod, ModError> {
        let list = format!("fightnow-mod 1\n{lines}\ngame {game}\nname One");
        let sound = wav(1, 16, 8000, &[1]);
        let picture = png(16, 8, 3, &[&[0][..], &[1; 16]].concat().repeat(16), 16);
        let files = [(LIST, list.as_bytes()), ("a.wav", &sound), ("a.png", &picture)];
        Mod::from_zip(&stored_zip(&files))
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
        if let AnySet::Street(rom) = &mut rom {
            rom.program.change(0x8_AD5C, &[7]);
        }
        read(lines, &[]).unwrap().apply(&mut rom);
        let program = &self::rom(&rom).program;
        assert_eq!(program.bytes(0x100), Some([1, 2, 3, 0xFF, 0]));
        assert_eq!((program.u8(0x200), program.u16(0x300)), (Some(10), Some(0xFFF)));
        let colors = common_sprite_palette(program, 5).unwrap();
        assert_eq!(colors[..4], [0xFF80, 0xF700, 0xF123, 0xF000]);
        assert_eq!(palette::sprites(program, 9).unwrap()[16][0], [0, 0, 255]);
        assert_eq!(super::palette(&rom, "sagat").unwrap()[0], [0, 0, 255]);
        assert_eq!(super::palette(&rom, "0xFFFF0"), None);
    }

    #[test]
    fn a_mod_only_changes_its_game() {
        let mut champion = street(Program::champion(vec![0; 0x1000]), 0x60_0000);
        read_for("sf2", "data 0x100 01\nmusic 1 a.wav").unwrap().apply(&mut champion);
        assert_eq!((rom(&champion).program.u8(0x100), tracks(&champion).len()), (Some(0), 1));
        let mut all = [
            blank(),
            street(Program::super_game(vec![0; 0x200]), 0xC0_0000),
            alpha(vec![0; 0x200]),
        ];
        for (i, game) in ["sf2", "ssf2", "sfa3"].into_iter().enumerate() {
            let one = read_for(game, "data 0x100 01\nmusic 1 a.wav").unwrap();
            for (j, set) in all.iter_mut().enumerate() {
                assert_eq!(one.is_for(set.kind()), i == j);
                one.apply(set);
                let expected = usize::from(j <= i);
                assert_eq!(program(set).u8(0x100), Some(expected as u8), "{game} {j}");
                assert_eq!(tracks(set).len(), expected, "{game} {j}");
            }
        }
    }

    #[test]
    fn what_is_read_as_program_changes_too() {
        let mut set = alpha(vec![0; 0x200]);
        read_for("sfa3", "data 0x100 0203").unwrap().apply(&mut set);
        let read = |at| program(&set).u16(at);
        assert_eq!([read(0x100), read(Memory::encrypted(0x100))], [Some(0x203); 2]);
    }

    #[test]
    fn the_colors_of_the_other_games_are_looked_for() {
        // The second set of Honda is at 0x40 from the start of his, and has two lists.
        let mut data = vec![0; 0x9_4000];
        let mut put = |at: usize, word: u16| data[at..at + 2].copy_from_slice(&word.to_be_bytes());
        put(0x9_3CDC + 2, 0x100);
        put(0x9_3DDC + 2, 0x40);
        put(0x9_3E1C, 2);
        let mut set = street(Program::super_game(data), 0xC0_0000);
        let one =
            read_for("ssf2", "colors honda/2/2 - 123\ncolors honda/2/3 456\ncolors dee-jay/8 789");
        let before = rom(&set).program.clone();
        one.unwrap().apply(&mut set);
        assert_eq!(program(&set).u16(0x9_3E1E + 34), Some(0x123));
        assert_eq!(super::palette(&set, "honda/2/2").unwrap()[1], decode_color(0xF123));
        assert_eq!(super::palette(&set, "honda/2/3"), None);
        // The last one is not there: its set starts with a zero.
        let differ = |at: &u32| program(&set).u8(*at) != before.u8(*at);
        assert_eq!((0..0x9_4000).filter(differ).count(), 2);

        // Ken in style X with a kick is the second set of all of them, because that style is the first one.
        let mut data = vec![0; 0x32_D000];
        data[0x32_C096..0x32_C098].copy_from_slice(&[0, 0x80]);
        let mut set = alpha(data);
        read_for("sfa3", "colors ken/4/5 fff").unwrap().apply(&mut set);
        assert_eq!(program(&set).u16(0x32_C114 + (5 + 4) * 32), Some(0xFFF));
    }

    #[test]
    fn the_graphics_of_the_other_games_are_in_other_places() {
        let mut set = alpha(Vec::new());
        read_for("sfa3", "sprites 0x3FFF0 a.png\ntiles16 0x11 a.png").unwrap().apply(&mut set);
        let AnySet::Alpha(rom) = &set else { panic!() };
        assert_eq!(rom.graphics[0x3_FFF0 * 128], 0xFF);
        assert_eq!(rom.graphics[0x80_0000 + 0x11 * 128], 0xFF);
        assert_eq!(picture(&set, "sprites", 0x3_FFF0, (1, 1)).unwrap().pens[..2], [1, 1]);
        let mut set = street(Program::super_game(Vec::new()), 0xC0_0000);
        read_for("ssf2", "sprites 0xFFFF a.png\ntiles16 0 a.png").unwrap().apply(&mut set);
        let changed = |at: usize| self::rom(&set).graphics[at] != 0;
        assert!(changed(0xFFFF * 128) && changed(0x90_0000));
    }

    #[test]
    fn the_music_of_the_other_games_has_names() {
        // The list of the music by character is in the program.
        let mut data = vec![0; 0x4000];
        data[0x3ABA + 11] = 0x14;
        let mut set = alpha(data);
        read_for("sfa3", "music sagat a.wav").unwrap().apply(&mut set);
        assert_eq!((tracks(&set)[0].0, tracks(&set)[0].1.volume), (0x14, SECOND_BOARD_VOLUME));
        let mut set = street(Program::super_game(Vec::new()), 0);
        read_for("ssf2", "music select a.wav").unwrap().apply(&mut set);
        assert_eq!(tracks(&set)[0].0, 0x34);
    }

    #[test]
    fn each_game_has_its_own_names() {
        for (game, line, part) in [
            ("sf2", "colors cammy fff", "`cammy` is not a number"),
            ("sf2", "colors ryu/2 fff", "from 1 to 1"),
            ("ssf2", "colors akuma fff", "`akuma` is not a number"),
            ("ssf2", "colors ryu/9 fff", "from 1 to 8"),
            ("ssf2", "music 0x24 a.wav", "is not music"),
            ("sfa3", "colors guile fff", "`guile` is not a number"),
            ("sfa3", "colors ryu/0 fff", "from 1 to 6"),
            ("sfa3", "colors ryu/1/1/1 fff", "left over"),
            ("sfa3", "music select a.wav", "is not a number"),
            ("sfa3", "music 0x30 a.wav", "is not music"),
            ("sfa3", "data 0x3FFFFF 0102", "out of the ROM"),
        ] {
            let error = read_for(game, line).unwrap_err().to_string();
            assert!(error.starts_with("mod.txt, line 2: ") && error.contains(part), "{error}");
        }
    }

    #[test]
    fn the_examples_are_right() {
        for (list, game) in [
            (&include_bytes!("../../../examples/mods/green-ryu/mod.txt")[..], Game::First),
            (include_bytes!("../../../examples/mods/green-ryu-alpha/mod.txt"), Game::Alpha),
        ] {
            let one = Mod::from_zip(&stored_zip(&[("green-ryu/mod.txt", list)])).unwrap();
            assert_eq!(one.game, game);
            assert!(!one.changes.is_empty() && !one.author.is_empty() && !one.about.is_empty());
        }
    }

    #[test]
    fn the_last_mod_wins() {
        let one = read("data 0 01 01\nmusic ryu a.wav", &[("a.wav", &wav(1, 16, 8000, &[1]))]);
        let two = read("data 1 02\nmusic 1 a.wav once", &[("a.wav", &wav(1, 16, 8000, &[2]))]);
        let mut rom = blank();
        one.unwrap().apply(&mut rom);
        two.unwrap().apply(&mut rom);
        assert_eq!(program(&rom).bytes(0), Some([1, 2, 0]));
        let tracks: Vec<_> = tracks(&rom).iter().map(|(at, one)| (*at, one.samples[0])).collect();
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
        let graphics = &self::rom(&rom).graphics;
        let tile = |code| sprite_tile(graphics, code).unwrap();
        assert_eq!((tile(0x23)[0], tile(0x33)[255]), (9, 5));
        let changed = |range: core::ops::Range<usize>| {
            graphics[range].iter().filter(|byte| **byte != 0).count()
        };
        // Each point has two bits.
        assert_eq!((changed(0..LAYER_GRAPHICS), changed(0..0x60_0000)), (4, 6));
        assert_eq!(graphics[LAYER_GRAPHICS + 0x11 * 64], 0x80);
        // And back.
        let again = picture(&rom, "sprites", 0x23, (1, 2)).unwrap();
        assert_eq!(again, Picture::read(&sprites).unwrap());
        assert_eq!(picture(&rom, "tiles8", 0x11, (1, 1)).unwrap().pens[0], 9);
        assert_eq!(picture(&rom, "sprites", 0x2F, (2, 1)), None);
        assert_eq!(picture(&rom, "tiles32", 0xFFF, (1, 2)), None);
        assert!(picture(&rom, "tiles32", 0xFFF, (1, 1)).is_some());
    }

    #[test]
    fn music_has_options() {
        let file = wav(1, 16, 8000, &[5; 8000]);
        let lines = "music bison a.wav loop=0.5 volume=80\nmusic over a.wav once";
        let tracks = read(lines, &[("a.wav", &file)]).unwrap().tracks;
        let [(Music::Order(12), one), (Music::Order(0x13), two)] = &tracks[..] else {
            panic!("{tracks:?}")
        };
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
            ("game sf3", "`sf2`, `ssf2`, `sfa3`"),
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
