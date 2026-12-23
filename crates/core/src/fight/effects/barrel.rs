//! The pieces that jump from the barrels of the bonus stage (`0x20A0E`).

use super::{Effect, Kind, Phase};
use crate::{
    DataError,
    fight::Camera,
    rng::Rng,
    rom::{Program, Table},
};

/// The poses of the largest piece, and of the others, which are chosen by a random number.
const LID: Table = Table(0x2_0B1E);
const PIECES: Table = Table(0x2_0B22);
const PIECE_KINDS: Table = Table(0x2_0ADA);
/// Their speeds, to the side and upwards, by random numbers.
const SIDE_SPEEDS: Table = Table(0x2_0ABA);
const UP_SPEEDS: Table = Table(0x2_0A9A);
const LID_SPEED: (i32, i32) = (0x3_0000, 0x3_0000);
const GRAVITY: i32 = 0x4000;
/// How high the small ones start.
const HEIGHT: i16 = 0x28;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct BarrelPiece {
    small: bool,
    velocity: (i32, i32),
    /// It was near the screen when it was last drawn.
    near: bool,
}

impl Effect {
    pub(in crate::fight) fn barrel_piece(small: bool, at: (i16, i16), to_right: bool) -> Self {
        let piece = BarrelPiece { small, velocity: LID_SPEED, near: true };
        Self::new(Kind::BarrelPiece(piece), 0, at, to_right)
    }

    pub(super) fn step_barrel_piece(
        &mut self,
        mut one: BarrelPiece,
        program: &Program,
        (clock, camera): (u8, &Camera),
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            if one.small {
                let number = u32::from(rng.next() & 0x1C);
                let speed = |table: u32| {
                    let address = table + number;
                    program.u32(address).map(|speed| speed as i32).ok_or(DataError { address })
                };
                one.velocity = (speed(program.at(SIDE_SPEEDS))?, speed(program.at(UP_SPEEDS))?);
            }
            if !self.faces_right {
                one.velocity.0 = -one.velocity.0;
            }
            if one.small {
                self.move_pixels((0, HEIGHT));
                let address = program.at(PIECE_KINDS) + u32::from(rng.next() % 16);
                let kind = program.u8(address).ok_or(DataError { address })?;
                self.show(program, program.at(PIECES), kind)?;
            } else {
                self.show(program, program.at(LID), rng.next() % 2)?;
            }
            self.phase = Phase::Moving;
            self.visible = true;
        } else if !one.near {
            self.phase = Phase::Ending;
        } else {
            // Only the whole pixels count to the side.
            self.move_pixels(((one.velocity.0 >> 16) as i16, 0));
            self.y += one.velocity.1;
            one.velocity.1 -= GRAVITY;
            self.visible = !clock.is_multiple_of(2);
        }
        if self.visible {
            one.near = self.is_near(camera);
        }
        self.kind = Kind::BarrelPiece(one);
        Ok(())
    }
}
