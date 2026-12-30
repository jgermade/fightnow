//! What is written in the endings: what they say, and who made the game.

use super::super::text::Text;
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        scene::OVER_ALL,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// One that waits for its turn, and then is seen for some steps (`$-5064`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Line {
    is_there: bool,
    wait: i16,
    lasts: i16,
    text: u16,
}

/// What has one of the places for texts of the machine (`$5000`).
#[derive(Debug, Clone, PartialEq, Eq)]
enum Piece {
    /// It has just come.
    New(Text),
    Seen(Text),
    /// It is not seen any longer.
    Leaves,
    Names,
    Works,
}

/// All that is written. What is in the first places is behind the rest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Texts {
    lines: [Line; 4],
    /// Where the next one goes.
    next: usize,
    places: [Option<Piece>; Self::PLACES as usize],
    /// The last one is the next to be taken.
    free: Vec<u8>,
    /// All of what they say has to go (`$160`).
    is_over: bool,
    credits: Option<Credits>,
}

impl Texts {
    const PLACES: u8 = 7;

    pub fn new() -> Self {
        Self {
            lines: [Line::default(); 4],
            next: 0,
            places: [const { None }; Self::PLACES as usize],
            free: (0..Self::PLACES).collect(),
            is_over: false,
            credits: None,
        }
    }

    /// It is said after some steps, for some others.
    pub fn say(&mut self, [wait, lasts, text]: [u16; 3]) {
        let line = Line { is_there: true, wait: wait as i16, lasts: lasts as i16, text };
        self.lines[self.next] = line;
        self.next = (self.next + 1) % self.lines.len();
    }

    /// The names of who made the game come, if there is room.
    pub fn bring_credits(&mut self, ending: u8) {
        if self.free.len() < 2 {
            return;
        }
        self.credits = Some(Credits::new(ending));
        self.put(Piece::Works);
        self.put(Piece::Names);
    }

    /// What is written goes, but not what is about to be.
    pub fn clear(&mut self) {
        let Self { lines, next, is_over, .. } = *self;
        *self = Self { lines, next, is_over, ..Self::new() };
    }

    fn put(&mut self, piece: Piece) {
        if let Some(place) = self.free.pop() {
            self.places[usize::from(place)] = Some(piece);
        }
    }

    /// Those that wait come, and those that have been seen for long enough go (`0x265AE`).
    pub fn time(&mut self, program: &Memory) -> Result<(), DataError> {
        const LISTS: u32 = 0xD_5C4C;
        const PLACE: [i16; 2] = [0, 0x58];
        const PACE: [i8; 2] = [0, 1];
        for at in 0..self.lines.len() {
            let line = &mut self.lines[at];
            if !line.is_there {
                continue;
            }
            if line.wait >= 0 {
                line.wait -= 1;
                if line.wait < 0 {
                    let from = LISTS + 2 * u32::from(line.text);
                    let from = LISTS + u32::from(word(program, from)?);
                    self.is_over = false;
                    self.put(Piece::New(Text::new(program, from, PLACE, PACE)?));
                }
                continue;
            }
            if line.lasts >= 0 {
                line.lasts -= 1;
                if line.lasts >= 0 {
                    continue;
                }
            }
            line.is_there = false;
            self.is_over = true;
        }
        Ok(())
    }

    /// `0x336D6`.
    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        for (place, piece) in self.places.iter_mut().enumerate() {
            *piece = match piece.take() {
                Some(Piece::New(text)) => {
                    self.is_over = false;
                    Some(Piece::Seen(text))
                }
                Some(Piece::Seen(_)) if self.is_over => Some(Piece::Leaves),
                Some(Piece::Seen(mut text)) => {
                    text.step(false);
                    Some(Piece::Seen(text))
                }
                Some(Piece::Leaves) => {
                    self.free.push(place as u8);
                    None
                }
                other => other,
            };
        }
        if let Some(credits) = &mut self.credits {
            credits.step(program)?;
        }
        Ok(())
    }

    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for piece in self.places.iter().flatten() {
            objects.extend(match (piece, &self.credits) {
                (Piece::Seen(text), _) => text.list(),
                (Piece::Names, Some(credits)) => {
                    lines(program, credits.place, credits.names, NAMES)?
                }
                (Piece::Works, Some(credits)) => {
                    lines(program, credits.place, credits.works, WORKS)?
                }
                _ => Vec::new(),
            });
        }
        Ok(objects)
    }
}

/// Who made the game, and what they did, which go together from a corner to the other one (`0xB3014`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::alpha::screens) struct Credits {
    /// Where the first line of both is, with 16 bits of fraction.
    place: [i32; 2],
    names: u32,
    works: u32,
    speed: i32,
    is_ready: bool,
}

/// How far a line is from the one before, across and down.
const LINE: i16 = 0x10;
const NEXT: u8 = 0x7F;
/// The palettes of the names, and of what they did.
const NAMES: u16 = 0x1F;
const WORKS: u16 = 0x1D;

impl Credits {
    /// Those of some characters are shorter.
    fn new(ending: u8) -> Self {
        const QUICK: [u8; 3] = [2, 0x11, 0x13];
        Self {
            place: [0x180 << 16, 0xC0 << 16],
            names: 0xB_30B8,
            works: 0xB_3675,
            speed: if QUICK.contains(&ending) { 0x2_0000 } else { 0x1_0000 },
            is_ready: false,
        }
    }

    /// Those that go straight up (`0xB3064`).
    pub(in crate::alpha::screens) fn upright() -> Self {
        Self {
            place: [0x70 << 16, 0xF0 << 16],
            names: 0xB_30B4,
            works: 0xB_3671,
            speed: 0x1_0000,
            is_ready: true,
        }
    }

    /// Goes on for a step (`0xB2FB0`).
    pub(in crate::alpha::screens) fn step_upright(
        &mut self,
        program: &Memory,
    ) -> Result<(), DataError> {
        const TOP: i32 = 0x100;
        self.place[1] += self.speed;
        if self.place[1] >> 16 > TOP {
            self.place[1] -= i32::from(LINE) << 16;
            for text in [&mut self.names, &mut self.works] {
                *text = next_line(program, *text)?;
            }
        }
        Ok(())
    }

    /// Those that go straight up, one line under the other one (`0x21A90`). The names are a bit farther to the right.
    pub(in crate::alpha::screens) fn list_upright(
        &self,
        program: &Memory,
    ) -> Result<Vec<Object>, DataError> {
        const APART: i32 = 0x10 << 16;
        const COUNT: i16 = 15;
        const LAST: u16 = 0xF0;
        let [x, y] = self.place;
        let mut objects = Vec::new();
        for (x, text, palette) in [(x + APART, self.names, NAMES), (x, self.works, WORKS)] {
            let place = |line| [(x >> 16) as i16, (y >> 16) as i16 - LINE * line];
            let is_seen = |[_, y]: [u16; 2]| y < LAST;
            objects.extend(write(program, (text, palette), COUNT, place, is_seen)?);
        }
        Ok(objects)
    }

    fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        const RIGHT: i32 = 0x190;
        if !core::mem::replace(&mut self.is_ready, true) {
            return Ok(());
        }
        self.place = self.place.map(|at| at + self.speed);
        if self.place[0] >> 16 > RIGHT {
            self.place = self.place.map(|at| at - (i32::from(LINE) << 16));
            for text in [&mut self.names, &mut self.works] {
                *text = next_line(program, *text)?;
            }
        }
        Ok(())
    }
}

/// Where the next line of a text is, if there is another one.
fn next_line(program: &Memory, mut text: u32) -> Result<u32, DataError> {
    if byte(program, text)? == 0 {
        return Ok(text);
    }
    while byte(program, text)? != NEXT {
        text += 1;
    }
    Ok(text + 1)
}

/// Some lines, each one farther down and to the left than the one before (`0x219C2`).
fn lines(
    program: &Memory,
    [x, y]: [i32; 2],
    text: u32,
    palette: u16,
) -> Result<Vec<Object>, DataError> {
    const COUNT: i16 = 12;
    /// Farther than this it cannot be seen.
    const EDGE: u16 = 0x1C0;
    let place = |line| [(x >> 16) as i16 - LINE * line, (y >> 16) as i16 - LINE * line];
    write(program, (text, palette), COUNT, place, |[x, _]| x < EDGE)
}

/// So many lines, each one in its place, as far as the hardware can see them.
fn write(
    program: &Memory,
    (mut text, palette): (u32, u16),
    count: i16,
    place: impl Fn(i16) -> [i16; 2],
    is_seen: impl Fn([u16; 2]) -> bool,
) -> Result<Vec<Object>, DataError> {
    const FIRST: u16 = 0x6E80;
    const PART: u16 = 0x2000;
    const LEFT: i16 = 0x40;
    const BOTTOM: i16 = 0x100;
    const WIDTH: i16 = 8;
    const POSITION: u16 = 0x3FF;
    let mut objects = Vec::new();
    for line in 0..count {
        let [x, y] = place(line);
        let (mut x, y) = (LEFT + x, BOTTOM - y);
        loop {
            let letter = byte(program, text)?;
            text += 1;
            match letter {
                0 => return Ok(objects),
                NEXT => break,
                _ => {}
            }
            if is_seen([x as u16, y as u16]) {
                objects.push(Object {
                    x: x as u16 & POSITION | OVER_ALL,
                    y: y as u16 & POSITION | PART,
                    code: FIRST + u16::from(letter),
                    attributes: palette,
                });
            }
            x += WIDTH;
        }
    }
    Ok(objects)
}
