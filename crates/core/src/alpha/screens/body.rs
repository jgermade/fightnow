//! A character as in the fights, on a screen.

use super::piece::{COMMON, Piece};
use crate::{
    DataError,
    alpha::{
        character::{Character, Frame, List, word},
        scene::{self, Paint},
        sprite::Sprite,
        stage::Animation,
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
    who: u8,
    /// It is *Vega*, who has a mask and a claw.
    is_masked: bool,
}

impl Body {
    /// The start of one of the animations that all of them have.
    pub fn new(program: &Memory, character: Character, animation: u8) -> Result<Self, DataError> {
        let frame = character.first_frame(program, List::Common, animation)?;
        const VEGA: u8 = 28;
        let is_masked = character.index == VEGA;
        let part = character.part(program)?;
        Ok(Self { frame, left: frame.steps, part, who: character.index, is_masked })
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

    /// What is on the floor under them.
    pub fn shadow(&self, program: &Memory, piece: &Piece) -> Result<Vec<Object>, DataError> {
        let found = scene::shadow(program, self.who, self.frame.address)?;
        let Some((sprite, away)) = found else { return Ok(Vec::new()) };
        const PALETTE: u8 = 0x13;
        let paint = Paint::Only(PALETTE);
        let piece = Piece { part: COMMON, paint, ..piece.away(away, !piece.looks_right) };
        Ok(piece.draw(&Sprite::read(program, sprite)?))
    }

    /// It goes where a piece is, and like it. The claw of *Vega* is in front of the mask, or behind it.
    pub fn list(
        &self,
        program: &Memory,
        piece: &Piece,
        is_claw_ahead: bool,
    ) -> Result<Vec<Object>, DataError> {
        let mut piece = Piece { part: self.part, ..piece.clone() };
        let mut objects = piece.draw(&Sprite::read(program, self.frame.sprite)?);
        if self.is_masked {
            // Which ones, for each pair of them (`0xB2786`).
            const PAIR: u32 = 0x12;
            const PAIRS: u32 = 0xB_1910;
            const LISTS: [u32; 2] = [0x2B_55B0, 0x2B_634E];
            let pair = PAIRS + 4 * u32::from(word(program, self.frame.address + PAIR)?);
            let mut both = [0, 1].map(|one| (pair + 2 * one, LISTS[one as usize]));
            if is_claw_ahead {
                both.reverse();
            }
            for (at, list) in both {
                let number = word(program, at)?;
                if pair != PAIRS && number != 0 {
                    piece.animation = Animation::row(program, list, number.into(), 0)?;
                    objects.extend(piece.list(program)?);
                }
            }
        }
        Ok(objects)
    }
}
