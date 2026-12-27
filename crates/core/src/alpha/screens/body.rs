//! A character as in the fights, on a screen.

use super::piece::Piece;
use crate::{
    DataError,
    alpha::{
        character::{Character, Frame, List},
        sprite::Sprite,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Body {
    frame: Frame,
    left: u8,
    part: u16,
}

impl Body {
    /// The start of one of the animations that all of them have.
    pub fn new(program: &Memory, character: Character, animation: u8) -> Result<Self, DataError> {
        let frame = character.first_frame(program, List::Common, animation)?;
        Ok(Self { frame, left: frame.steps, part: character.part(program)? })
    }

    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.left = self.left.wrapping_sub(1);
        if self.left == 0
            && let Some(next) = self.frame.next(program)?
        {
            self.frame = Frame::read(program, next)?;
            self.left = self.frame.steps;
        }
        Ok(())
    }

    /// It goes where a piece is, and like it.
    pub fn list(&self, program: &Memory, piece: &Piece) -> Result<Vec<Object>, DataError> {
        let piece = Piece { part: self.part, ..piece.clone() };
        Ok(piece.draw(&Sprite::read(program, self.frame.sprite)?))
    }
}
