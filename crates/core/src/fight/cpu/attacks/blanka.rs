//! The attacks of Blanka when the computer plays with him (`0x356E4`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, ThrowPhase, Wall, attack::Area, blanka::KIT},
    sound::orders,
};

/// Attacks that can start again.
const REPEATED: [u16; 5] = [0x00, 0x04, 0x0A, 0x24, 0x28];
const HEADBUTT: u16 = 0x3C;
const HEADBUTT_DISTANCE: u16 = 0x60;
const BITE: u16 = 0x44;
const BITE_AREA: Area = [0, 80, 64, 64];
/// Steps of a roll on the ground, and from the moment it touches the opponent.
const ROLL_STEPS: [u8; 2] = [40, 2];
const ELECTRICITY_SOUND: u16 = 0x87;
const ELECTRICITY_SOUND_STEPS: u8 = 8;
/// Steps that the electricity goes on after the end of the round.
const LAST_ELECTRICITY: u8 = 20;

impl Fighter {
    pub(super) fn blanka_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            return self.start_numbered_cpu(world, opponent, kind);
        }
        if let Attack::Throw(phase) = kind {
            return self.advance_bite(world, opponent, phase, self.numbered.phase != 0);
        }
        let number = self.numbered.number;
        if KIT.rapid.contains(&number) {
            self.electricity_cpu(world, opponent)
        } else if KIT.rush.contains(&number) {
            self.roll_cpu(world, opponent)
        } else {
            self.advance_button_cpu(world, opponent, REPEATED.contains(&number))
        }
    }

    /// Starts what he does from near, if there is something.
    pub(super) fn start_blanka_near_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        button: u32,
    ) -> Result<Option<Attack>, DataError> {
        match button {
            1 if world.distance as u16 <= HEADBUTT_DISTANCE => {
                // The original does not choose a sound. It takes one from what it used last,
                // which is the level.
                if self.level > 0 {
                    world.sounds.push(orders::SWING + u16::from(self.level) - 1);
                }
                self.start_move(world.program, HEADBUTT)?;
                Ok(Some(Attack::Standing))
            }
            2 if self.grab(opponent, world.program, BITE_AREA, false)? => {
                self.start_move(world.program, BITE)?;
                Ok(Some(Attack::Throw(ThrowPhase::Hold)))
            }
            _ => Ok(None),
        }
    }

    /// The roll (`0x35828`).
    fn roll_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        let phase = self.numbered.phase;
        if phase == 0 {
            self.airborne = true;
        }
        if phase < 6 && self.numbered.has_hit {
            self.rebound();
            return Ok(());
        }
        match phase {
            0 => {
                (self.numbered.phase, self.numbered.timer) = (2, ROLL_STEPS[0]);
                self.velocity.1 = 0;
            }
            2 | 4 => {
                if phase == 2 && world.contact.touching {
                    (self.numbered.phase, self.numbered.timer) = (4, ROLL_STEPS[1]);
                }
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if self.wall == Some(edge) {
                    return self.end_roll_cpu(world, opponent);
                } else if world.contact.touching {
                    self.rebound();
                    return Ok(());
                }
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    return self.end_roll_cpu(world, opponent);
                }
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.end_roll_cpu(world, opponent);
                }
            }
        }
        if self.pose_mark() != 0 && self.timer == 1 {
            world.sounds.push(orders::SWING + 1);
        }
        self.advance_pose(program)?;
        if matches!(phase, 2 | 4) {
            self.keep_moving();
        }
        Ok(())
    }

    fn end_roll_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        world.sounds.push(orders::LAND);
        self.land_from_attack(world, opponent)
    }

    /// The electricity (`0x35916`).
    pub(super) fn electricity_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.numbered.phase == 0 {
            (self.numbered.phase, self.numbered.sound_timer) = (2, 1);
        }
        self.faces_right = self.opponent_at_right;
        self.numbered.timer = self.numbered.timer.wrapping_sub(1);
        if self.numbered.timer == 0 {
            // It stands even if it was crouching.
            self.forget_attack();
            return self.stand_again(world, opponent);
        }
        if self.numbered.phase == 2 && world.outcome.is_some() {
            (self.numbered.phase, self.numbered.timer) = (4, LAST_ELECTRICITY);
        }
        self.numbered.sound_timer -= 1;
        if self.numbered.sound_timer == 0 {
            self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
            world.sounds.push(ELECTRICITY_SOUND);
        }
        self.advance_pose(world.program)
    }
}
