//! Whether who has lost goes on (`0xAC18`): the seconds that they have, over the fight, which is gray. And that it is over (`0xAE1E`).

use super::{
    Contender,
    piece::{self, COMMON, ONE, PORTRAITS, Piece, put_colors, put_look},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, byte, long, word},
        sound::orders::{self, announcer},
        sprite::{ADDED_PART, ADDED_TILES, Block, Sprite},
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::vec::Vec;

/// What there is in both.
const LETTERS: u32 = 0x2F_3A88;
const SEEN_FOR_A_WHILE: u8 = 0x20;

/// How something trembles when it gets to its place (`0x84D50`), from the last step: 0, 1, -1, 2, -2...
fn trembles(left: u8) -> i32 {
    let far = i32::from(left);
    if left & 1 == 0 { -(far / 2) } else { (far + 1) / 2 }
}

/// The screen where somebody is asked whether they go on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoingOn {
    winner: Contender,
    /// Its background.
    look: u8,
    things: Vec<Thing>,
    /// The number that is seen, how long it still trembles, and where its parts are.
    number: u8,
    left: u8,
    rolls: i32,
    tenths: u8,
    /// Steps until it starts to count.
    waits: u8,
    /// Seconds, their parts, and one step of each two (`$10C`, `$10A` and `$10E`).
    seconds: i8,
    parts: u8,
    is_odd: bool,
    is_white: bool,
    says: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// It comes from the right, stops at a place, and then goes up for ever.
    Column {
        stops: i16,
        climbs: i32,
        left: Option<u8>,
    },
    /// Who counts.
    Crossing,
    Number,
    Tenths,
    Still,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thing {
    kind: Kind,
    piece: Piece,
}

/// Parts of each second.
const PARTS: u8 = 0x7F;

impl GoingOn {
    /// Over a portrait of who has won.
    pub fn new(program: &Memory, winner: Contender, look: u8) -> Result<Self, DataError> {
        const MUSIC: u16 = 5;
        const WAITS: u8 = 4;
        const SECONDS: i8 = 9;
        const LISTS: u32 = 0x30_1FA2;
        const FRAMES: u32 = 0x2F_407C;
        const RIGHT: i16 = 0x190;
        const COLUMNS: [(u8, i16, i32); 3] =
            [(0, 0xA0, ONE), (7, 0x88, 0x1_4000), (8, 0x78, 0x1_8000)];
        const HEIGHTS: [i16; 2] = [0x80, -0x60];
        const FAR: u8 = 6;
        const MIDDLE: u8 = 4;
        const NEAR: u8 = 2;
        let mut things = Vec::new();
        let mut add = |kind, animation, place, part, row| {
            let piece = Piece { row, ..Piece::new(animation, place, part) };
            things.push(Thing { kind, piece });
        };
        for (index, stops, climbs) in COLUMNS {
            let animation = Animation::of(program, LETTERS, index)?;
            for height in HEIGHTS {
                let kind = Kind::Column { stops, climbs, left: None };
                add(kind, animation, [RIGHT, height], COMMON, 0);
            }
        }
        let empty = Animation::default();
        add(Kind::Number, empty, [0xE0, 0x80], PORTRAITS, 0);
        add(Kind::Crossing, Animation::of(program, LETTERS, 4)?, [-0xC8, 0x80], COMMON, MIDDLE);
        add(Kind::Tenths, empty, [0, 0x8C], COMMON, NEAR);
        for height in [0xF0, 0x20] {
            add(Kind::Still, Animation::of(program, FRAMES, 0)?, [0xC0, height], COMMON, 0);
        }
        let Character { index, style, .. } = winner.character;
        let list = 0xC + 2 * style.colors();
        let animation = Animation::row(program, LISTS, list, index.into())?;
        add(Kind::Still, animation, [0xC0, 0x88], PORTRAITS, FAR);
        Ok(Self {
            winner,
            look,
            things,
            number: SECONDS as u8,
            left: SEEN_FOR_A_WHILE,
            rolls: 0,
            tenths: tenths(program, PARTS)?,
            waits: WAITS,
            seconds: SECONDS,
            parts: PARTS,
            is_odd: true,
            is_white: false,
            says: alloc::vec![orders::STOP_MUSIC, orders::track(MUSIC), says(SECONDS as u8)],
        })
    }

    /// Whether they have no time left.
    pub fn is_over(&self) -> bool {
        self.seconds < 0
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Whether the picture is all white.
    pub fn is_white(&self) -> bool {
        self.is_white
    }

    /// Goes on for a step. A button takes them to the next second.
    pub fn step(&mut self, program: &Memory, is_pressed: bool) -> Result<(), DataError> {
        if self.waits > 0 {
            self.waits -= 1;
        } else {
            self.count(is_pressed);
        }
        self.is_white = false;
        if self.is_over() {
            return Ok(());
        }
        if self.number != self.seconds as u8 {
            self.number = self.seconds as u8;
            self.left = SEEN_FOR_A_WHILE;
            self.is_white = true;
            self.says.push(says(self.number));
        }
        self.left = self.left.saturating_sub(2);
        for thing in &mut self.things {
            thing.step(program)?;
            if thing.kind == Kind::Number {
                const HEIGHT: i32 = 0x80;
                let far = i32::from(self.left / 2);
                let far = if far & 1 == 0 { -far } else { far };
                thing.piece.y = (HEIGHT + far) * ONE;
            }
        }
        const ROLLS: i32 = 0xA000;
        self.rolls += ROLLS;
        let now = tenths(program, self.parts)?;
        if now != self.tenths || self.is_white {
            self.tenths = now;
            self.rolls = 0;
        }
        Ok(())
    }

    fn count(&mut self, is_pressed: bool) {
        if is_pressed {
            (self.is_odd, self.parts) = if self.seconds == 0 {
                (false, 1)
            } else {
                self.seconds -= 1;
                (true, PARTS)
            };
        }
        if self.is_odd {
            self.is_odd = false;
            return;
        }
        self.is_odd = true;
        self.parts -= 1;
        if self.parts == 0 {
            self.parts = PARTS;
            self.seconds -= 1;
        }
    }

    /// The objects that go behind what the stage has in front, and those that go before it.
    pub fn lists(&self, program: &Memory) -> Result<[Vec<Object>; 2], DataError> {
        // What the stage has in front is over all but the first row.
        let list = |is_behind| {
            let things = self.things.iter().filter(|one| (one.piece.row > 0) == is_behind);
            let mut things: Vec<_> = things.collect();
            things.sort_by_key(|one| one.piece.row);
            let mut objects = Vec::new();
            for thing in things.into_iter().rev() {
                match self.picture(program, thing)? {
                    Some(picture) => objects.extend(thing.piece.draw(&picture)),
                    None => objects.extend(thing.piece.list(program)?),
                }
            }
            Ok(objects)
        };
        Ok([list(true)?, list(false)?])
    }

    /// The numbers are made here.
    fn picture(&self, program: &Memory, thing: &Thing) -> Result<Option<Sprite>, DataError> {
        let mut blocks = Vec::new();
        let mut add = |x, y, code: u16, attributes| {
            blocks.push(Block { x, y, code: code + ADDED_TILES, attributes });
        };
        let number = u32::from(self.number);
        match thing.kind {
            Kind::Number => {
                const CODES: u32 = Memory::encrypted(0x8_4E02);
                const BIG: u16 = 0x331E;
                add(-0x20, -0x20, word(program, CODES + 2 * number)?, BIG);
            }
            Kind::Tenths => {
                const PLACES: u32 = 0x8_5764;
                /// Of the seconds, for each number of them, and of their parts.
                const SECONDS: [u32; 3] = [0x8_5906, 0x8_58DA, 0x8_58AE];
                const TENTHS: u32 = 0x8_57CC;
                const TENTHS_BYTES: u32 = 0x14;
                const PALETTE: u16 = 0x1E;
                const DIGITS: u32 = 13;
                let own = 2 * u32::from(self.tenths);
                let seconds = SECONDS[self.number.min(2) as usize] + own;
                let tenths = TENTHS + TENTHS_BYTES * number + own;
                for at in 0..2 * DIGITS {
                    let from = if at < DIGITS { seconds } else { tenths };
                    let place = PLACES + 4 * at;
                    let [x, y] = [word(program, place)? as i16, word(program, place + 2)? as i16];
                    add(
                        x + (self.rolls >> 16) as i16,
                        y,
                        word(program, from + 2 * (at % DIGITS))?,
                        PALETTE,
                    );
                }
            }
            _ => return Ok(None),
        }
        Ok(Some(Sprite { x: 0, y: 0, part: Some(ADDED_PART), blocks }))
    }

    /// The colors that it puts at the start: the fight and the portrait are gray, and only what it has is not (`0x855FC`).
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const PORTRAIT: usize = 8;
        const COLORS: u32 = 0x35_1F14;
        const GRAY: [u32; 4] = [0x101F_80FF, 0xFFFF_FFFF, 0xFFFF_FFFF, 0x7FFF_FFFF];
        let Contender { character: Character { index, style, .. }, has_kick_colors, .. } =
            self.winner;
        let look = 2 * style.colors() + u32::from(has_kick_colors);
        let own = long(program, COLORS + 4 * u32::from(index))? + (look << 8);
        put_colors(program, colors, 0, own, PORTRAIT)?;
        put_look(program, colors, self.look)?;
        let palettes = colors.chunks_exact_mut(16).take(32 * GRAY.len()).enumerate();
        for (_, palette) in palettes.filter(|(at, _)| GRAY[at / 32] >> (at % 32) & 1 != 0) {
            palette.iter_mut().for_each(|color| *color = gray(*color));
        }
        Ok(())
    }
}

/// The announcer counts.
fn says(number: u8) -> Order {
    const NUMBERS: u16 = 0x130;
    announcer(NUMBERS + u16::from(number))
}

/// Which digits are seen, by the parts that are left.
fn tenths(program: &Memory, parts: u8) -> Result<u8, DataError> {
    const TENTHS: u32 = 0x8_5932;
    byte(program, TENTHS + u32::from(parts))
}

/// A color without its color.
fn gray(color: u16) -> u16 {
    const LIGHTER: u16 = 8;
    let parts = [color >> 8, color >> 4, color].map(|part| part & 0xF);
    let most = parts.into_iter().max().unwrap_or_default();
    let light = (parts.iter().sum::<u16>() + most) / 4 / 2 + LIGHTER;
    color & 0xF000 | light << 8 | light << 4 | light
}

impl Thing {
    fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        let piece = &mut self.piece;
        match &mut self.kind {
            Kind::Column { stops, climbs, left } => {
                const SPEED: i32 = 0x10 * ONE;
                const TOP: i32 = 0x160 * ONE;
                const AGAIN: i32 = 0x1C0 * ONE;
                let place = i32::from(*stops) * ONE;
                match left {
                    None => {
                        piece.x -= SPEED;
                        if piece.x < place {
                            piece.x = place;
                            *left = Some(SEEN_FOR_A_WHILE);
                        }
                    }
                    Some(left) => {
                        *left = left.saturating_sub(2);
                        piece.x = place + trembles(*left / 2) * ONE;
                    }
                }
                piece.y += *climbs;
                if piece.y >> 16 > TOP >> 16 {
                    piece.y -= AGAIN;
                }
            }
            Kind::Crossing => {
                const SPEED: i32 = 0x10 * ONE;
                const STOPS: i32 = 0xB8 * ONE;
                if piece.x < STOPS {
                    piece.x += SPEED;
                    if piece.x >= 0 {
                        piece.x = STOPS;
                    }
                }
                piece.animation.step(program)?;
            }
            _ => {}
        }
        Ok(())
    }
}

/// The screen that says that it is over.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Over {
    words: Vec<Word>,
    behind: Piece,
    look: u8,
    /// Steps that it is still seen, and whether it can already be left.
    left: u16,
    says: Vec<Order>,
}

/// One of the two words, that come from above and from below.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Word {
    piece: Piece,
    /// What it is written on.
    behind: Piece,
    state: WordState,
    is_below: bool,
    /// It has already started to move.
    has_moved: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WordState {
    Waits(u8),
    Comes,
    Trembles(u8),
    Stays,
}

/// How long each word waits, and when it has just started.
const WAITS: u8 = 0x20;
const FIRST: u8 = WAITS - 1;
/// Those that cannot be skipped are gone when so many are left.
const SKIPPED: u16 = 0x79;

impl Over {
    /// With a background.
    pub fn new(program: &Memory, look: u8) -> Result<Self, DataError> {
        const MUSIC: u16 = 6;
        const LASTS: u16 = 3 * 0x20 + SKIPPED;
        const WORDS: u32 = 0x8_5682;
        let word = |is_below: bool| {
            let own = Animation::of(program, LETTERS, 2 + u8::from(is_below))?;
            let place = [0xC0, if is_below { 0 } else { 0x100 }];
            Ok(Word {
                piece: Piece::new(own, place, COMMON),
                behind: Piece::new(
                    Animation::of(program, WORDS, is_below.into())?,
                    place,
                    PORTRAITS,
                ),
                state: WordState::Waits(WAITS),
                is_below,
                has_moved: false,
            })
        };
        let behind = Piece::new(Animation::of(program, LETTERS, 1)?, [0xB0, 0x88], COMMON);
        Ok(Self {
            words: [word(false)?, word(true)?].into(),
            behind,
            look,
            left: LASTS,
            says: alloc::vec![orders::STOP_MUSIC, orders::track(MUSIC)],
        })
    }

    /// Whether it has ended.
    pub fn is_over(&self) -> bool {
        self.left == 0
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step.
    pub fn step(&mut self, is_pressed: bool) {
        self.left = self.left.saturating_sub(1);
        if is_pressed && self.left < SKIPPED {
            self.left = 0;
        }
        self.words.iter_mut().for_each(Word::step);
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        // Once they move they are drawn twice.
        let words = self
            .words
            .iter()
            .flat_map(|one| core::iter::repeat_n(&one.piece, if one.has_moved { 2 } else { 1 }));
        // What is behind them comes a step later.
        let is_new = |one: &&Word| matches!(one.state, WordState::Waits(FIRST..));
        let behind = self.words.iter().rev().filter(|one| !is_new(one)).map(|one| &one.behind);
        let pieces: Vec<_> = core::iter::once(&self.behind).chain(words).chain(behind).collect();
        piece::list(program, pieces.into_iter())
    }

    /// Puts its colors over the ones that there are.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        put_look(program, colors, self.look)
    }
}

impl Word {
    fn step(&mut self) {
        const HEIGHT: i32 = 0x80 * ONE;
        const SPEED: i32 = 0x10 * ONE;
        const TREMBLES: u8 = 0x10;
        let side = if self.is_below { 1 } else { -1 };
        self.has_moved = !matches!(self.state, WordState::Waits(_));
        match &mut self.state {
            WordState::Waits(left) => {
                if *left == 0 {
                    self.state = WordState::Comes;
                } else {
                    *left -= 1;
                }
            }
            WordState::Comes => {
                self.piece.y += side * SPEED;
                if self.piece.y == HEIGHT {
                    self.state = WordState::Trembles(TREMBLES);
                }
            }
            WordState::Trembles(left) => {
                *left -= 1;
                self.piece.y = HEIGHT - side * trembles(*left) * ONE;
                if *left == 0 {
                    self.state = WordState::Stays;
                }
            }
            WordState::Stays => {}
        }
        self.behind.y = self.piece.y;
    }
}
