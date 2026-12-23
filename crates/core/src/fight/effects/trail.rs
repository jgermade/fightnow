//! What follows E. Honda in *Champion Edition* from the start of the round (`0x2FAD6`). It is only seen when he
//! slaps, and there it raises dust if he moves.

use super::{Effect, Fighter, Kind, Layer, Phase, place};
use crate::{DataError, rom::Program};

/// These addresses are of *Champion Edition*, because the other variant does not have them.
const POSES: u32 = 0x2_FC54;
const DUST_POSES: u32 = 0x2_E71A;
/// Between which poses he slaps.
const SLAPS: core::ops::RangeInclusive<u32> = 0x5_2B1E..=0x5_2D6A;
/// Steps between two clouds of dust, where they start, ahead of him, and their speed.
const STEPS: u8 = 16;
const DUST_START: (i16, i16) = (0x2A, -0xA);
const DUST_SPEED: (i16, i16) = (0xA0, 0x100);
/// The same for the clouds of a rush.
const LOW_DUST_START: (i16, i16) = (0, -0x12);
const LOW_DUST_SPEED: (i16, i16) = (0xA0, 0x180);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Trail {
    /// Steps until the next cloud.
    steps: u8,
    /// He went ahead the last time that he moved, or back.
    ahead: Option<bool>,
}

fn slaps(fighter: &Fighter) -> bool {
    SLAPS.contains(&fighter.pose.address) && fighter.pose.flags != 0
}

impl Effect {
    pub(in crate::fight) fn trail(owner: usize) -> Self {
        let kind = Kind::Trail(Trail { steps: STEPS, ahead: None });
        Self { layer: Layer::Player(owner), ..Self::hidden(kind, owner) }
    }

    pub(super) fn step_trail(
        &mut self,
        mut trail: Trail,
        program: &Program,
        fighter: &Fighter,
    ) -> Result<(), DataError> {
        self.place_at(place(fighter));
        self.faces_right = fighter.faces_right;
        self.visible = slaps(fighter);
        if !self.visible {
            return Ok(());
        }
        let Some(to_right) = fighter.numbered.slides else {
            return self.show(program, POSES, 0);
        };
        let ahead = to_right == fighter.faces_right;
        if trail.ahead != Some(ahead) {
            self.show(program, POSES, (!ahead).into())?;
        }
        trail.ahead = Some(ahead);
        trail.steps = if trail.steps == 0 { STEPS - 1 } else { trail.steps - 1 };
        self.kind = Kind::Trail(trail);
        // Raising a cloud, the original forgets whose pause it was looking at.
        if fighter.hitstop == 0 || trail.steps == 0 {
            self.animate(program)?;
        }
        Ok(())
    }

    /// A cloud behind somebody who runs. All of them go to the same side.
    pub(in crate::fight) fn rush_dust(owner: usize, at: (i16, i16), faces_right: bool) -> Self {
        Self::new(Kind::TrailDust { to_right: true, low: true }, owner, at, faces_right)
    }

    /// The cloud that starts in this step.
    pub(super) fn raises_dust(&self, fighter: &Fighter) -> Option<Self> {
        let Kind::Trail(Trail { steps: 0, .. }) = self.kind else { return None };
        let to_right = fighter.numbered.slides.filter(|_| slaps(fighter))?;
        let at = (self.pixel_x(), self.pixel_y());
        Some(Self::new(Kind::TrailDust { to_right, low: false }, self.owner, at, self.faces_right))
    }

    pub(super) fn step_trail_dust(
        &mut self,
        program: &Program,
        (to_right, low): (bool, bool),
        seen: bool,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            self.phase = Phase::Moving;
            let (ahead, up) = if low { LOW_DUST_START } else { DUST_START };
            self.move_pixels((if self.faces_right { ahead } else { -ahead }, up));
            return self.show(program, DUST_POSES, low.into());
        } else if self.pose.flags & 0xFF != 0 {
            self.phase = Phase::Ending;
            return Ok(());
        }
        let (x, y) = if low { LOW_DUST_SPEED } else { DUST_SPEED };
        self.x += i32::from(if to_right { -x } else { x }) << 8;
        self.y += i32::from(y) << 8;
        self.visible = seen;
        self.animate(program)
    }
}
