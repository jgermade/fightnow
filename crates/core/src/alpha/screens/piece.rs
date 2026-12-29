//! Something that is drawn on a screen, with no stage around it.

use super::BRIGHT;
use crate::{
    DataError,
    alpha::{
        character::word,
        scene::{OVER_ALL, Paint},
        sprite::Sprite,
        stage::Animation,
    },
    rom::Memory,
    video::{FLIP_X, FLIP_Y, Object},
};
use alloc::vec::Vec;

/// Where the graphics of what is not a character are.
pub(super) const COMMON: u16 = 0x6000;
/// Those of the portraits.
pub(super) const PORTRAITS: u16 = 0x2000;
/// What goes behind the rest.
pub(super) const BEHIND: u8 = 2;
pub(super) const FRONT: u8 = 0;

/// A place, with a fraction.
pub(super) const ONE: i32 = 1 << 16;

/// One of the things of a screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Piece {
    pub animation: Animation,
    /// From the left, and upwards from the bottom.
    pub x: i32,
    pub y: i32,
    pub looks_right: bool,
    pub is_upside_down: bool,
    pub part: u16,
    pub paint: Paint,
    /// Those with a higher one are farther.
    pub row: u8,
    /// For the hardware, before or after which layers it goes.
    pub priority: u16,
    /// Where the layer that it moves with is, if any.
    pub origin: [i16; 2],
}

impl Piece {
    pub fn new(animation: Animation, [x, y]: [i16; 2], part: u16) -> Self {
        let [x, y] = [x, y].map(|at| i32::from(at) * ONE);
        Self {
            animation,
            x,
            y,
            looks_right: false,
            is_upside_down: false,
            part,
            paint: Paint::Own,
            row: FRONT,
            priority: OVER_ALL,
            origin: [0; 2],
        }
    }

    /// Where the hardware has it.
    pub fn place(&self) -> (i16, i16) {
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        let [x, y] = [self.x, self.y].map(|at| (at >> 16) as i16);
        (x - self.origin[0] + LEFT, self.origin[1] - y + BOTTOM)
    }

    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        Ok(self.draw(&Sprite::read(program, self.animation.content(program)?)?))
    }

    /// The same so many columns away from the middle, at the left side or at the right one.
    pub fn away(&self, columns: i16, is_right: bool) -> Self {
        let columns = if is_right { columns } else { -columns };
        Self { x: self.x + i32::from(columns) * ONE, ..self.clone() }
    }

    /// The same with another picture.
    pub fn draw(&self, picture: &Sprite) -> Vec<Object> {
        let mut flip = if self.looks_right { FLIP_X } else { 0 };
        flip |= if self.is_upside_down { FLIP_Y } else { 0 };
        let mut objects = picture.compose(self.place(), flip, self.part);
        for one in &mut objects {
            one.x |= self.priority;
            one.attributes = self.paint.apply(one.attributes);
        }
        objects
    }
}

/// How something gets to its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Trip {
    pub is_across: bool,
    /// Of 256 parts.
    pub speed: i16,
    /// What it loses.
    pub more: i16,
    pub stops: i16,
}

/// One that goes across (where it starts, where it stops, the speed and what is added to it), or up and down (where it is across, where
/// it starts, and the same).
pub(super) type Path = [i16; 4];

impl Trip {
    pub fn across([from, stops, speed, more]: Path, y: i16) -> ([i16; 2], Self) {
        ([from, y], Self { is_across: true, speed, more, stops })
    }

    pub fn upright([x, from, speed, more]: Path, stops: i16) -> ([i16; 2], Self) {
        ([x, from], Self { is_across: false, speed, more, stops })
    }

    /// It says whether it has got there (`0x84BD2` and `0x84C00`).
    pub fn step(&mut self, piece: &mut Piece) -> bool {
        let at = if self.is_across { &mut piece.x } else { &mut piece.y };
        *at += i32::from(self.speed) << 8;
        self.speed = self.speed.wrapping_add(self.more);
        let left = ((*at >> 16) as i16).wrapping_sub(self.stops);
        left == 0 || left ^ self.speed >= 0
    }

    pub fn end(&self, piece: &mut Piece) {
        let at = if self.is_across { &mut piece.x } else { &mut piece.y };
        *at = i32::from(self.stops) * ONE;
    }
}

/// All of them, from back to front. The first ones to come are in front of those of their row.
pub(super) fn list<'a>(
    program: &Memory,
    pieces: impl DoubleEndedIterator<Item = &'a Piece> + Clone,
) -> Result<Vec<Object>, DataError> {
    const ROWS: [u8; 4] = [6, 4, BEHIND, FRONT];
    let mut objects = Vec::new();
    for row in ROWS {
        for piece in pieces.clone().rev().filter(|one| one.row == row) {
            objects.extend(piece.list(program)?);
        }
    }
    Ok(objects)
}

/// Eight palettes for a portrait, or some others.
pub(super) fn put_colors(
    program: &Memory,
    colors: &mut [u16],
    to: usize,
    from: u32,
    count: usize,
) -> Result<(), DataError> {
    for (color, at) in colors[16 * to..][..16 * count].iter_mut().zip((from..).step_by(2)) {
        *color = word(program, at)? & !BRIGHT | *color & BRIGHT;
    }
    Ok(())
}

/// The colors of the bands and of what goes around, which depend on the character (`0x8BD6A`).
pub(super) fn put_look(program: &Memory, colors: &mut [u16], look: u8) -> Result<(), DataError> {
    const LOOKS: u32 = 0x35_FB34;
    const LOOK: usize = 27;
    put_colors(program, colors, LOOK, LOOKS + 0x80 * u32::from(look), 4)
}
