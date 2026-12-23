//! The attacks of E. Honda when the computer plays with him (`0x35C50`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, State, ThrowPhase, Wall,
        honda::{
            CROUCHED_PUNCHES, HEADBUTT_SOUND, KIT, LOW_PUNCHES, OICHO, OICHO_DAMAGE, OICHO_STEP,
            SLAP_MARK, SLAP_SOUND, SLAPS_END,
        },
        hurt::Toss,
    },
    sound::orders,
};

/// Steps of a headbutt.
const HEADBUTT_STEPS: u8 = 40;

impl Fighter {
    pub(super) fn honda_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let number = self.numbered.number;
        if !started {
            self.start_numbered_cpu(world, opponent, kind)
        } else if let Attack::Throw(phase) = kind {
            if number == OICHO {
                self.oicho_cpu(world, opponent, phase)
            } else {
                self.advance_hug(world, opponent, self.numbered.phase != 0)
            }
        } else if KIT.rapid.contains(&number) {
            self.slaps_cpu(world, opponent)
        } else if KIT.rush.contains(&number) {
            self.headbutt_cpu(world, opponent)
        } else {
            let can_repeat = LOW_PUNCHES.contains(&number) || CROUCHED_PUNCHES.contains(&number);
            self.advance_button_cpu(world, opponent, can_repeat)
        }
    }

    /// The hundred slaps (`0x35D6A`).
    fn slaps_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.numbered.phase != 0 {
            if self.pose.flags >> 8 == 0x80 {
                self.forget_attack();
                return self.stand_again(world, opponent);
            }
            return self.advance_pose(world.program);
        }
        if world.outcome.is_none() {
            self.numbered.timer = self.numbered.timer.wrapping_sub(1);
        }
        if world.outcome.is_some() || self.numbered.timer == 0 {
            self.numbered.phase = 2;
            return self.show_move(world.program, SLAPS_END, 0);
        } else if self.pose.flags == SLAP_MARK && self.timer == 1 {
            world.sounds.push(SLAP_SOUND);
        }
        self.advance_pose(world.program)
    }

    /// The headbutt (`0x35DC0`).
    fn headbutt_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        match self.numbered.phase {
            0 if self.numbered.has_hit => {
                self.numbered.phase = 8;
                self.numbered.has_hit = false;
                return Ok(());
            }
            0 => {
                if self.pose_mark() != 0 {
                    (self.numbered.phase, self.numbered.timer) = (2, HEADBUTT_STEPS);
                    self.velocity.1 = 0;
                    self.airborne = true;
                    world.sounds.push(HEADBUTT_SOUND);
                }
            }
            2 => {
                if world.contact.touching || self.numbered.has_hit {
                    self.rebound_from_headbutt();
                    return Ok(());
                }
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                let stops = self.wall == Some(edge) || {
                    self.numbered.timer -= 1;
                    self.numbered.timer == 0
                };
                if stops {
                    self.numbered.phase = 8;
                    self.velocity.0 = 0;
                }
                self.keep_moving();
                return Ok(());
            }
            6 => {
                self.move_in_air();
                if self.pose_mark() == 2 {
                    self.numbered.phase = 8;
                    world.sounds.push(orders::LAND);
                }
            }
            _ => {
                self.airborne = false;
                if self.animation_ended() {
                    self.velocity.0 = 0;
                    self.forget_attack();
                    return self.stand_again(world, opponent);
                }
            }
        }
        self.advance_pose(world.program)
    }

    /// The throw that ends with him over the opponent (`0x35F50`).
    fn oicho_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
    ) -> Result<(), DataError> {
        if self.numbered.phase == 0 {
            self.numbered.phase = 2;
            self.faces_right = !self.cpu.plan.attack.to_right;
            self.opponent_at_right = self.faces_right;
            return Ok(());
        } else if phase == ThrowPhase::Hold && self.pose_mark() != 0 {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
            self.release(world, opponent, !self.faces_right, OICHO_DAMAGE, Toss::Normal)?;
        } else if phase != ThrowPhase::Hold && self.pose.flags == 0x8000 {
            self.faces_right = !self.faces_right;
            self.opponent_at_right = !self.opponent_at_right;
            self.move_pixels(self.mirrored(-OICHO_STEP));
            return self.end_cpu_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }
}
