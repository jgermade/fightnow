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
    video::{FLIP_X, Object},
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
    pub part: u16,
    pub paint: Paint,
    /// Those with a higher one are farther.
    pub row: u8,
}

impl Piece {
    pub fn new(animation: Animation, [x, y]: [i16; 2], part: u16) -> Self {
        let [x, y] = [x, y].map(|at| i32::from(at) * ONE);
        Self { animation, x, y, looks_right: false, part, paint: Paint::Own, row: FRONT }
    }

    /// Where the hardware has it.
    pub fn place(&self) -> (i16, i16) {
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        let [x, y] = [self.x, self.y].map(|at| (at >> 16) as i16);
        (x + LEFT, BOTTOM - y)
    }

    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let flip = if self.looks_right { FLIP_X } else { 0 };
        let picture = Sprite::read(program, self.animation.content(program)?)?;
        let mut objects = picture.compose(self.place(), flip, self.part);
        for one in &mut objects {
            one.x |= OVER_ALL;
            one.attributes = self.paint.apply(one.attributes);
        }
        Ok(objects)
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
