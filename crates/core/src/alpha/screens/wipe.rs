//! Some strips come from everywhere, cover a screen and take away the next one with the name of the game (`0x3376C`).

use super::{darken, paint, piece::COMMON};
use crate::{
    DataError,
    alpha::{
        character::{Style, word},
        scene::OVER_ALL,
        sound::orders::announcer,
        sprite::Sprite,
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::vec::Vec;

/// How the colors of the picture are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tint {
    /// All of it is white.
    White,
    /// All is darker but the strips.
    Dark,
    /// As they are.
    None,
}

/// How many strips there are. The first half of them go up or down, and the rest across.
const STRIPS: usize = 6;
const HALF: usize = STRIPS / 2;
/// The one that becomes the name of the game.
const NAME: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Strip {
    animation: Animation,
    x: i16,
    y: i16,
    /// It goes to the left, or up.
    is_back: bool,
    speed: i16,
    /// It is still far away.
    comes: bool,
    is_there: bool,
}

/// What covers a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wipe {
    strips: [Strip; STRIPS],
    state: State,
    style: Style,
    left: i16,
    /// Where it is in the list of what goes on.
    index: usize,
    is_covered: bool,
    /// The colors, now and in the next picture.
    tint: Tint,
    flashes: bool,
    /// Something for the sound board.
    says: Option<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    /// It starts in the next step.
    Fresh,
    /// Each one of the first strips comes, and stays for some steps.
    Comes {
        strip: usize,
        stays: i16,
    },
    /// The others do, all at once.
    Cross,
    Stay,
    Turn,
    Back,
    /// All is covered.
    Covers,
    Lights,
    /// All shakes.
    Shakes,
    Waits,
    /// The next screen is seen.
    Opens,
    Over,
}

const POSITION: i16 = 0x3FF;

/// What some objects take of what the hardware can draw.
pub(in crate::alpha) fn tiles(objects: &[Object]) -> usize {
    objects.iter().map(|one| usize::from(one.columns() * one.rows())).sum()
}

impl Strip {
    fn draw(
        &self,
        program: &Memory,
        objects: &mut Vec<Object>,
        room: &mut usize,
    ) -> Result<(), DataError> {
        /// Pictures that are a rectangle of tiles, row by row or column by column (`0x228DE` and `0x2293A`).
        const ROWS: u16 = 0x14;
        const COLUMNS: u16 = 0x16;
        /// One of the tiles, and the part of the graphics where they are.
        const TILE: i16 = 0x10;
        const PART: u16 = 0x2000;
        const FIRST: u16 = 0x6C00;
        /// Where the ones that go round start again.
        const BOTTOM: i16 = 0xF0;
        const RIGHT: i16 = 0x1C0;
        const LEFT: i16 = 0x30;
        let picture = self.animation.content(program)?;
        let kind = word(program, picture)?;
        if kind != ROWS && kind != COLUMNS {
            let mut all = Sprite::read(program, picture)?.compose((self.x, self.y), 0, COMMON);
            all.iter_mut().for_each(|one| one.x |= OVER_ALL);
            if let Some(left) = room.checked_sub(tiles(&all)) {
                *room = left;
                objects.extend(all);
            }
            return Ok(());
        }
        // The empty ones count too.
        let Some(left) = room.checked_sub(word(program, picture + 2)?.into()) else {
            return Ok(());
        };
        *room = left;
        let [inside, outside] = [word(program, picture + 4)?, word(program, picture + 6)?];
        let mut at = picture + 8;
        let [mut x, mut y] = [self.x, self.y];
        for _ in 0..=outside {
            if kind == ROWS {
                x = self.x;
                if y >= BOTTOM && !self.comes {
                    y %= TILE;
                }
                y &= POSITION;
            } else {
                y = self.y;
                if x >= RIGHT && !self.comes {
                    x = x % TILE + LEFT;
                }
                x &= POSITION;
            }
            for _ in 0..=inside {
                let [attributes, code] = [word(program, at)?, word(program, at + 2)?];
                at += 4;
                if code != 0 {
                    let [x, y] = [x as u16 | OVER_ALL, y as u16 | PART];
                    objects.push(Object { x, y, code: code + FIRST, attributes });
                }
                if kind == ROWS {
                    x += TILE;
                } else {
                    y += TILE;
                }
            }
            if kind == ROWS {
                y += TILE;
            } else {
                x += TILE;
            }
        }
        Ok(())
    }
}

impl Wipe {
    /// One with the colors of a style.
    pub fn new(program: &Memory, style: Style) -> Result<Self, DataError> {
        let mut strips = Vec::with_capacity(STRIPS);
        /// Where each one starts, which way it goes, and its picture. Those of the first ones depend on the style.
        const STARTS: [(i16, i16, bool, u8); STRIPS] = [
            (0x40, 0x300, false, 0),
            (0xC0, 0x100, true, 1),
            (0x140, 0x300, false, 2),
            (0x2D8, 0x48, false, 0xC),
            (0x1C0, 0x70, true, 0xD),
            (0x2D0, 0x98, false, 0xF),
        ];
        let first = match style {
            Style::X => 0,
            Style::V => 6,
            Style::A => 9,
        };
        for (index, (x, y, is_back, picture)) in STARTS.into_iter().enumerate() {
            const PICTURES: u32 = 0x30_975C;
            let picture = if index < HALF { picture + first } else { picture };
            let animation = Animation::of(program, PICTURES, picture)?;
            strips.push(Strip { animation, x, y, is_back, speed: 0, comes: true, is_there: true });
        }
        Ok(Self {
            strips: core::array::from_fn(|index| strips[index]),
            state: State::Fresh,
            style,
            left: 0,
            index: 0,
            is_covered: false,
            tint: Tint::None,
            flashes: false,
            says: None,
        })
    }

    /// Whether nothing is seen of the screen, and so there can already be another one.
    pub fn is_covered(&self) -> bool {
        self.is_covered
    }

    /// Whether it has gone.
    pub fn is_over(&self) -> bool {
        self.state == State::Over
    }

    /// What it has said, once.
    pub fn take_order(&mut self) -> Option<Order> {
        self.says.take()
    }

    /// What it does with the colors.
    pub fn tint(&self) -> Tint {
        if self.flashes { Tint::White } else { self.tint }
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory, is_pressed: bool) -> Result<(), DataError> {
        self.flashes = false;
        let can_skip = matches!(
            self.state,
            State::Comes { .. } | State::Cross | State::Stay | State::Turn | State::Back
        );
        if can_skip && is_pressed {
            // It does not shake then.
            const STILL: usize = 12;
            self.cover();
            self.index = STILL;
            return Ok(());
        }
        match self.state {
            State::Fresh => {
                self.state = State::Comes { strip: 0, stays: 0xA };
                self.tint = Tint::Dark;
            }
            State::Comes { strip, stays } => {
                /// How long each one stays, and the last one does not.
                const STAYS: [i16; HALF] = [1, 0xA, -1];
                let mut next = State::Comes { strip, stays };
                if !self.come(strip) {
                    next = if stays > 0 {
                        State::Comes { strip, stays: stays - 1 }
                    } else if let Some(after) = STAYS.get(strip).filter(|after| **after >= 0) {
                        State::Comes { strip: strip + 1, stays: *after }
                    } else {
                        (self.index, self.left) = (0, 0);
                        State::Cross
                    };
                }
                self.state = next;
                self.drift();
            }
            State::Cross => {
                const SPEEDS: [(i16, i16); 2] = [(1, 0x18), (1, 0x10)];
                const STAYS: i16 = 6;
                self.left -= 1;
                if self.left >= 0 {
                    self.drift();
                } else if let Some((left, speed)) = SPEEDS.get(self.index) {
                    self.index += 1;
                    self.strips[..HALF].iter_mut().for_each(|one| one.speed = *speed);
                    self.left = *left;
                    self.drift();
                } else {
                    self.strips[..HALF].iter_mut().for_each(|one| one.speed = 8);
                    self.state = State::Stay;
                    self.left = STAYS;
                    self.place(0..HALF);
                }
            }
            State::Stay => {
                self.left -= 1;
                if self.left < 0 {
                    self.state = State::Turn;
                }
                self.drift();
            }
            State::Turn => {
                self.state = State::Back;
                self.left = 4;
                for strip in &mut self.strips[..HALF] {
                    strip.speed *= 2;
                    strip.is_back = !strip.is_back;
                }
            }
            State::Back => {
                self.left -= 1;
                if self.left < 0 {
                    self.cover();
                    self.index = 0;
                } else {
                    self.drift();
                }
            }
            State::Covers => {
                const HIT: u16 = 0xE0;
                self.is_covered = true;
                self.state = State::Lights;
                self.left = 1;
                self.says = Some(announcer(HIT));
            }
            State::Lights => {
                self.left -= 1;
                if self.left < 0 {
                    self.state = State::Shakes;
                    self.tint = Tint::Dark;
                    self.flashes = true;
                }
            }
            State::Shakes => {
                const SHAKES: [i16; 12] = [-8, 8, -4, 4, -4, 4, -2, 2, -2, 2, -2, 2];
                const WAITS: i16 = 0x17;
                let by = SHAKES.get(self.index).copied();
                self.index += 1;
                if by.is_none() {
                    self.state = State::Waits;
                    self.left = WAITS;
                }
                self.strips.iter_mut().for_each(|one| one.y += by.unwrap_or(0));
            }
            State::Waits => {
                const LASTS: i16 = 0x13;
                self.left -= 1;
                if is_pressed || self.left < 0 {
                    const PICTURES: u32 = 0x2F_3B20;
                    const PICTURE: u8 = 0x1B;
                    self.state = State::Opens;
                    self.left = LASTS;
                    self.strips[NAME + 1..].iter_mut().for_each(|one| one.is_there = false);
                    let name = &mut self.strips[NAME];
                    (name.x, name.y) = (0x100, 0x80);
                    name.animation = Animation::of(program, PICTURES, PICTURE)?;
                    self.tint = Tint::None;
                }
            }
            State::Opens => {
                for strip in self.strips[..=NAME].iter_mut().filter(|one| one.is_there) {
                    strip.animation.step(program)?;
                    if strip.animation.flags >= 0x80 {
                        strip.is_there = false;
                    }
                }
                self.left -= 1;
                if self.left < 0 {
                    self.state = State::Over;
                }
            }
            State::Over => {}
        }
        Ok(())
    }

    /// One of the first strips comes, faster and faster (`0x338D0`). It says whether it is still coming.
    fn come(&mut self, strip: usize) -> bool {
        /// How long it goes with each speed.
        const SPEEDS: [(i16, i16); 4] = [(1, 8), (2, 0x10), (2, 0x20), (2, 0x30)];
        const LAST: i16 = 0x1E;
        let one = &mut self.strips[strip];
        if !one.comes {
            return false;
        }
        self.left -= 1;
        if self.left >= 0 {
            return true;
        }
        if let Some((left, speed)) = SPEEDS.get(self.index) {
            (self.left, one.speed) = (*left, *speed);
            self.index += 1;
            return true;
        }
        one.speed = LAST;
        one.comes = false;
        (self.index, self.left) = (0, -1);
        self.flashes = true;
        true
    }

    /// All of them go on. Those that have come go round.
    fn drift(&mut self) {
        const HEIGHT: i16 = 0xF0;
        const WIDTH: i16 = 0x190;
        const LEFT: i16 = 0x40;
        for (index, one) in self.strips.iter_mut().enumerate() {
            let by = if one.is_back { -one.speed } else { one.speed };
            let (at, from, size) =
                if index < HALF { (&mut one.y, 0, HEIGHT) } else { (&mut one.x, LEFT, WIDTH) };
            *at += by;
            if !one.comes {
                if *at < from {
                    *at += size;
                }
                if *at >= from + size {
                    *at -= size;
                }
            }
            *at &= POSITION;
        }
    }

    /// Where some strips end.
    fn place(&mut self, which: core::ops::Range<usize>) {
        const PLACES: [(i16, i16); STRIPS] =
            [(0x40, 0), (0xC0, 0), (0x140, 0), (0x58, 0x48), (0x40, 0x70), (0x50, 0x98)];
        for (one, (x, y)) in self.strips[which.clone()].iter_mut().zip(&PLACES[which]) {
            (one.x, one.y) = (*x, *y);
        }
    }

    fn cover(&mut self) {
        self.place(0..STRIPS);
        self.strips.iter_mut().for_each(|one| one.comes = true);
        self.state = State::Covers;
        self.tint = Tint::White;
    }

    /// The objects that draw it, from back to front, when the others already have so many tiles. The original leaves out the strips
    /// that do not fit.
    pub fn list(&self, program: &Memory, others: usize) -> Result<Vec<Object>, DataError> {
        const MOST: usize = 0x380;
        let mut room = MOST.saturating_sub(others);
        let mut objects = Vec::new();
        if self.state == State::Fresh {
            return Ok(objects);
        }
        for strip in self.strips.iter().filter(|one| one.is_there) {
            strip.draw(program, &mut objects, &mut room)?;
        }
        Ok(objects)
    }

    /// Changes the colors of what is behind it, and puts its own.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        if self.state == State::Fresh {
            return Ok(());
        }
        const OWN: usize = 30;
        const COLORS: u32 = 0x35_F114;
        const LAYERS: core::ops::Range<usize> = 32..128;
        match self.tint {
            Tint::Dark | Tint::White => {
                darken(colors, 0..OWN);
                darken(colors, LAYERS);
            }
            Tint::None => {}
        }
        let palette = match self.style {
            Style::X => 0x4E,
            Style::A => 0x4F,
            Style::V => 0x50,
        };
        paint(program, colors, OWN, COLORS + 32 * palette, 1)?;
        Ok(())
    }
}
