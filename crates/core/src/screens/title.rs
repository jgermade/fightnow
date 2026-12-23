//! The title (`0x6B98`).

use super::{Canvas, Colors, Moving};
use crate::{
    DataError,
    rom::{Program, Table},
};

/// Number of its palettes.
const COLORS: u32 = 0x10;
/// The three sprites, and where they are: the large letters, the small ones and who made it.
const LETTERS: (Table, (i16, i16)) = (Table(0x1_16D6), (0xC0, 0x98));
const SUBTITLE: (Table, (i16, i16)) = (Table(0x2_1098), (0xC0, 0x50));
const AUTHOR: (Table, (i16, i16)) = (Table(0x2_10FA), (0xC0, 0x20));
/// Which one of the texts asks to start.
const PUSH_START: u32 = 0xC;

/// Waits for somebody to start.
pub(crate) struct Title {
    colors: Colors,
    sprites: [(Moving, (i16, i16)); 3],
}

impl Title {
    pub fn new(program: &Program) -> Result<Self, DataError> {
        let sprites = [
            (Moving::of(program, program.at(LETTERS.0), 1)?, LETTERS.1),
            (Moving::new(program, program.at(SUBTITLE.0))?, SUBTITLE.1),
            (Moving::of(program, program.at(AUTHOR.0), 0)?, AUTHOR.1),
        ];
        Ok(Self { colors: Colors::new(program, COLORS)?, sprites })
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.board.small_text(program, PUSH_START)?;
        for (sprite, at) in &self.sprites {
            canvas.sprite(program, sprite, *at)?;
        }
        Ok(canvas)
    }
}
