//! The fire that the strongest dragon punch of Ken leaves behind in *Super Street Fighter II*
//! (`0x574AE`).

use super::{Effect, Fighter, Kind, Phase, place};
use crate::fight::fighter::Style;
use crate::{DataError, rng::Rng, rom::Program};

/// Poses going up and going down.
const POSES: [u32; 2] = [0x5_75B0, 0x5_75B8];
/// Where a flame starts, by the pose of the player, facing left.
const STARTS: [(i16, i16); 12] = [
    (0, 0),
    (-0x20, 0x32),
    (-0x27, 0x38),
    (-0x26, 0x39),
    (-0xE, 0x65),
    (-0xB, 0x66),
    (-3, 0x60),
    (-9, 0x5E),
    (0x16, 0x63),
    (0x12, 0x62),
    (0, 0),
    (0, 0),
];
/// The same for the kicks of Fei Long.
const KICK_STARTS: [(i16, i16); 6] =
    [(0, 0), (-0x40, 0x32), (-0x3C, 0x60), (-0xE, 0x60), (2, 0x60), (-0x24, 0x60)];
/// How far from there, at random.
const JITTER: [i16; 16] = [-1, 7, 0, -6, 2, -3, 5, 1, 4, -7, -2, -5, -4, 3, 6, 8];

impl Effect {
    pub(in crate::fight) fn flame(fighter: &Fighter) -> Self {
        Self::new(Kind::Flame, fighter.player.into(), place(fighter), fighter.faces_right)
    }

    pub(super) fn step_flame(
        &mut self,
        program: &Program,
        fighter: &Fighter,
        seen: bool,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            self.phase = Phase::Ending;
            let pose = usize::from(fighter.pose.flags >> 8 & 0xF);
            if fighter.pose.flags >> 8 == 0 {
                return Ok(());
            }
            self.phase = Phase::Moving;
            self.place_at(place(fighter));
            let is_kick = fighter.character.style == Style::FeiLong;
            let starts: &[_] = if is_kick { &KICK_STARTS } else { &STARTS };
            let (ahead, up) = starts.get(pose).copied().unwrap_or_default();
            let random = rng.next();
            // The original adds the number of the entry to it.
            let number = random & 0x1E;
            let jitter = JITTER[usize::from(number / 2)] + i16::from(number);
            let ahead = if fighter.faces_right { -ahead } else { ahead };
            self.move_pixels((ahead + jitter, up));
            // They are the same to both sides.
            self.faces_right = false;
            let falls = usize::from(fighter.velocity.1 < 0);
            return self.show(program, POSES[falls], random >> 1 & 3);
        }
        self.animate(program)?;
        if self.pose.flags & 0x8000 != 0 {
            self.phase = Phase::Ending;
        } else {
            self.visible = seen;
        }
        Ok(())
    }
}
