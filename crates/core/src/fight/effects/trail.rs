//! What follows E. Honda in *Champion Edition* from the start of the round (`0x2FAD6`). It is only seen when he
//! slaps, and there it raises dust if he moves.

use super::{Effect, Fighter, Kind, Layer, Phase, place};
use crate::{
    DataError,
    rom::{Program, Table},
};

const POSES: Table = Table::champion(0x2_FC54);
const DUST_POSES: Table = Table::champion(0x2_E71A);
/// Between which poses he slaps in *Champion Edition*, and what the flags of those poses have in *Super Street
/// Fighter II*.
const SLAPS: core::ops::RangeInclusive<u32> = 0x5_2B1E..=0x5_2D6A;
const SLAP_FLAGS: u16 = 0x7000;
/// Steps between two clouds of dust.
const STEPS: u8 = 16;
/// The clouds of dust (`0x4BD9C` in *Super Street Fighter II*). The first one is his, the next one that of a rush, and
/// the others those of the new characters.
const CLOUDS: [Cloud; 10] = [
    Cloud { from: (0x2A, -0xA), speed: 0x100, pose: 0 },
    Cloud { from: (0, -0x12), speed: 0x180, pose: 1 },
    Cloud { from: (0x18, -0x12), speed: 0x180, pose: 0 },
    Cloud { from: (-0x25, -0x12), speed: 0x180, pose: 1 },
    Cloud { from: (0x25, -0x12), speed: 0x120, pose: 1 },
    Cloud { from: (-0x18, -0x12), speed: 0x180, pose: 0 },
    Cloud { from: (0x18, -0x12), speed: 0x180, pose: 0 },
    Cloud { from: (-0x1C, -0x12), speed: 0x120, pose: 0 },
    Cloud { from: (0, -0x12), speed: 0x140, pose: 0 },
    Cloud { from: (-8, -0x12), speed: 0x160, pose: 0 },
];
/// How fast they go to the side, and their pose over water in *Super Street Fighter II*.
const CLOUD_SPEED: i16 = 0xA0;
const SPRAY: u8 = 2;

/// Where a cloud starts, ahead of who raises it, how fast it goes up, and its pose.
struct Cloud {
    from: (i16, i16),
    speed: i16,
    pose: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Trail {
    /// Steps until the next cloud.
    steps: u8,
    /// He went ahead the last time that he moved, or back.
    ahead: Option<bool>,
    /// It has the colors of the player, as in *Super Street Fighter II*.
    dyed: bool,
}

impl Trail {
    /// Its palette from the first one of the player.
    pub(super) fn palette(self) -> Option<u16> {
        self.dyed.then_some(0)
    }
}

fn slaps(program: &Program, fighter: &Fighter) -> bool {
    if program.is_super() {
        return fighter.pose.flags & SLAP_FLAGS == SLAP_FLAGS;
    }
    SLAPS.contains(&fighter.pose.address) && fighter.pose.flags != 0
}

impl Effect {
    pub(in crate::fight) fn trail(owner: usize) -> Self {
        let kind = Kind::Trail(Trail { steps: STEPS, ahead: None, dyed: false });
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
        trail.dyed = program.is_super();
        self.kind = Kind::Trail(trail);
        self.visible = slaps(program, fighter);
        if !self.visible {
            return Ok(());
        }
        let Some(to_right) = fighter.numbered.slides else {
            return self.show(program, program.at(POSES), 0);
        };
        let ahead = to_right == fighter.faces_right;
        if trail.ahead != Some(ahead) {
            self.show(program, program.at(POSES), (!ahead).into())?;
        }
        trail.ahead = Some(ahead);
        trail.steps = if trail.steps == 0 { STEPS - 1 } else { trail.steps - 1 };
        self.kind = Kind::Trail(trail);
        // Raising a cloud, the original forgets whose pause it was looking at.
        if fighter.hitstop == 0 || trail.steps == 0 && !program.fixes() {
            self.animate(program)?;
        }
        Ok(())
    }

    /// A cloud behind somebody who runs. All of them go to the same side.
    pub(in crate::fight) fn rush_dust(owner: usize, at: (i16, i16), faces_right: bool) -> Self {
        Self::special_dust(1, owner, at, faces_right)
    }

    /// That of the special moves of the new characters, which is one of [`CLOUDS`].
    pub(in crate::fight) fn special_dust(
        cloud: u8,
        owner: usize,
        at: (i16, i16),
        faces_right: bool,
    ) -> Self {
        Self::new(Kind::TrailDust { to_right: true, cloud }, owner, at, faces_right)
    }

    /// The cloud that starts in this step.
    pub(super) fn raises_dust(&self, program: &Program, fighter: &Fighter) -> Option<Self> {
        let Kind::Trail(Trail { steps: 0, .. }) = self.kind else { return None };
        let to_right = fighter.numbered.slides.filter(|_| slaps(program, fighter))?;
        let at = (self.pixel_x(), self.pixel_y());
        Some(Self::new(Kind::TrailDust { to_right, cloud: 0 }, self.owner, at, self.faces_right))
    }

    pub(super) fn step_trail_dust(
        &mut self,
        program: &Program,
        (to_right, cloud): (bool, u8),
        (odd, in_bath): (bool, bool),
    ) -> Result<(), DataError> {
        let Cloud { from: (ahead, up), speed, pose } = CLOUDS[usize::from(cloud)];
        if self.phase == Phase::New {
            self.phase = Phase::Moving;
            self.move_pixels((if self.faces_right { ahead } else { -ahead }, up));
            let pose = if in_bath && program.is_super() { SPRAY } else { pose };
            return self.show(program, program.at(DUST_POSES), pose);
        } else if self.pose.flags & 0xFF != 0 {
            self.phase = Phase::Ending;
            return Ok(());
        }
        self.x += i32::from(if to_right { -CLOUD_SPEED } else { CLOUD_SPEED }) << 8;
        self.y += i32::from(speed) << 8;
        // The water would not blink, but the original looks for the stage in the wrong byte.
        self.visible = odd || in_bath && program.fixes();
        self.animate(program)
    }
}
