//! The small stars of a dizzy player in *Super Street Fighter II* (`0x57A82`): they go around
//! the head in the same circle.

use super::{Effect, Fighter, Kind, Layer, Phase, place};
use crate::{
    DataError,
    fight::State,
    rom::{Program, Table},
};

/// Where the head of each character is, facing left, and the poses.
const HEADS: Table = Table::encrypted(0x5_7BE4);
const POSES: u32 = 0x5_7C24;
/// The points of the circle, and how many they are.
const CIRCLE: u32 = 0x21_8F74;
const POINTS: u8 = 64;
/// How far from each other the stars are.
const GAP: u8 = 0x15;
const PALETTES: [u16; 3] = [0xE, 0xB, 0xE];

impl Effect {
    pub(in crate::fight) fn small_star(number: u8, fighter: &Fighter) -> Self {
        let kind = Kind::SmallStar { number, angle: number * GAP };
        Self::new(kind, fighter.player.into(), place(fighter), fighter.faces_right)
    }

    pub(super) fn step_small_star(
        &mut self,
        (number, angle): (u8, u8),
        program: &Program,
        fighter: &Fighter,
        clock: u8,
    ) -> Result<(), DataError> {
        let read = |address: u32| program.i16(address).ok_or(DataError { address });
        let ends = !fighter.dizzy || !matches!(fighter.state, State::Hurt(_) | State::Thrown(_));
        self.phase = if ends { Phase::Ending } else { Phase::Moving };
        let angle = (angle + 1) % POINTS;
        self.kind = Kind::SmallStar { number, angle };
        let head = program.at(HEADS) + 4 * u32::from(fighter.character.index);
        let point = CIRCLE + 4 * u32::from(angle);
        let ahead = read(head)?;
        self.place_at(place(fighter));
        self.move_pixels((
            if fighter.faces_right { -ahead } else { ahead } + (read(point)? >> 6),
            read(head + 2)? + (read(point + 2)? >> 8),
        ));
        self.show(program, POSES, 8 * number + angle / 8)?;
        self.faces_right = false;
        self.palette = (clock & 2 != 0).then_some(PALETTES[usize::from(number.min(2))]);
        let near = (angle + 0x10) % POINTS >= POINTS / 2;
        self.layer = if near { Layer::Front } else { Layer::Back };
        self.visible = true;
        Ok(())
    }
}
