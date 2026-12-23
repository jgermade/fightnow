//! What only Honda does. See [`numbered`](super::numbered) for the rest.

use super::{
    Attack, Fighter, State, ThrowPhase, Wall, World,
    attack::Area,
    hurt::Toss,
    input,
    numbered::{Kit, RAPID_STEPS, Repeat},
};
use crate::rom::Table;
use crate::{DataError, sound::orders};

pub(super) const KIT: Kit = Kit {
    animations: Table(0x7_3022),
    attacks: Table(0x3_23E4),
    rush: [0x3A, 0x3C, 0x3E],
    rapid: [0x34, 0x36, 0x38],
    charge_again: 60,
    release_waits: Table(0x3_209A),
    presses: 8,
    hold_damage: [8, 10],
    victories: [0x6C, 0x88],
};
/// Numbers of the other moves with something more than an animation.
pub(super) const LOW_PUNCHES: [u16; 2] = [0x00, 0x02];
pub(super) const CROUCHED_PUNCHES: [u16; 2] = [0x1C, 0x1E];
const KNEE: u16 = 0x0C;
const KNEE_HOLD: u16 = 0x0E;
pub(super) const OICHO: u16 = 0x32;
const HUG: u16 = 0x40;
pub(super) const SLAPS_END: u16 = 0x6E;

const KNEE_DISTANCE: u16 = 0x60;
/// The same for everything that he holds with.
const AREA: Area = [-32, 53, 32, 16];
const CPU_AREA: Area = [0, 80, 64, 64];
/// The spark of each hold, from his feet.
pub(super) const HUG_SPARK: (i16, i16) = (-0x28, 0x4D);
pub(super) const KNEE_SPARK: (i16, i16) = (-0x39, 0x40);
pub(super) const OICHO_DAMAGE: u8 = 14;
/// How far he goes when he gets up from it.
pub(super) const OICHO_STEP: i16 = 0x28;

/// Steps of the headbutt before it can stop, and after that.
const HEADBUTT_STEPS: [u8; 2] = [10, 40];
/// Steps to have away held again after it.
const CHARGE: u8 = 45;
const REBOUND: i16 = 0x400;
/// Not mirrored: to the right he goes faster and faster.
const REBOUND_SLOWDOWN: i16 = -0x20;

pub(super) const HEADBUTT_SOUND: u16 = 0x6C;
/// Of the slaps and the holds.
pub(super) const SLAP_SOUND: u16 = 0x47;
/// The pose of the slaps with it.
pub(super) const SLAP_MARK: u16 = 0x60;

impl Fighter {
    /// Starts what he does from near with the stick and a button (`0x32212`), if there is something.
    pub(super) fn start_honda_near(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        button: Option<u32>,
    ) -> Result<Option<Attack>, DataError> {
        let program = world.program;
        let number = match button {
            Some(1) => OICHO,
            Some(2) => HUG,
            Some(4) if world.distance as u16 <= KNEE_DISTANCE => {
                world.sounds.push(orders::SWING + 1);
                self.start_move(program, KNEE)?;
                return Ok(Some(Attack::Standing));
            }
            Some(5) => KNEE_HOLD,
            _ => return Ok(None),
        };
        let area = if self.cpu.plays { CPU_AREA } else { AREA };
        if !self.grab(opponent, program, area, false)? {
            return Ok(None);
        }
        self.start_move(program, number)?;
        Ok(Some(Attack::Throw(ThrowPhase::Hold)))
    }

    pub(super) fn advance_honda_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let number = self.numbered.number;
        if let Attack::Throw(phase) = kind {
            return if number == OICHO {
                self.advance_oicho(world, opponent, phase, started)
            } else {
                self.advance_hug(world, opponent, started)
            };
        }
        if KIT.rapid.contains(&number) {
            return self.advance_slaps(world, opponent, kind);
        } else if KIT.rush.contains(&number) {
            return self.advance_headbutt(world, opponent);
        }
        let low_punch = LOW_PUNCHES.contains(&number);
        if low_punch && self.repeat_punch(world)? {
            return Ok(());
        }
        self.advance_button(world, opponent, kind, low_punch || CROUCHED_PUNCHES.contains(&number))
    }

    /// The hundred slaps (`0x31D00`).
    fn advance_slaps(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let ends = self.pose.flags >> 8 == 0x80;
        let phase = self.numbered.phase;
        if phase == 4 || (phase == 2 && world.time_over) {
            if !ends {
                return self.advance_pose(program);
            }
            let kind = if world.down() { kind } else { Attack::Standing };
            return self.end_numbered_attack(world, opponent, kind);
        } else if phase == 0 {
            if ends {
                (self.numbered.phase, self.numbered.timer) = (2, RAPID_STEPS);
                self.count_special();
            }
            return self.advance_pose(program);
        }
        if self.pose.flags == SLAP_MARK && self.timer == 1 {
            world.sounds.push(SLAP_SOUND);
        }
        if world.outcome.is_none() {
            if self.loses_floor() {
                return self.drop_down(world);
            }
            match self.go_on_repeating(world, self.pose.flags & 0xFF)? {
                Repeat::Same => return self.advance_pose(program),
                Repeat::Other => return Ok(()),
                Repeat::Ended => {}
            }
        }
        self.numbered.phase = 4;
        self.show_move(program, SLAPS_END, 0)
    }

    /// The headbutt (`0x31BEE`).
    fn advance_headbutt(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let has_hit = self.numbered.has_hit;
        match self.numbered.phase {
            0 | 4 if has_hit => self.rebound_from_headbutt(),
            0 => {
                if self.pose_mark() == 1 {
                    (self.numbered.phase, self.numbered.timer) = (2, HEADBUTT_STEPS[0]);
                    self.numbered.charge_again(CHARGE);
                    self.count_special();
                    self.velocity.1 = 0;
                    self.airborne = true;
                    world.sounds.push(HEADBUTT_SOUND);
                }
                return self.advance_pose(program);
            }
            2 if has_hit => self.numbered.phase = 4,
            2 => {
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    (self.numbered.phase, self.numbered.timer) = (4, HEADBUTT_STEPS[1]);
                }
                self.keep_moving();
            }
            4 => {
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if self.edge() == Some(edge) {
                    self.numbered.phase = 8;
                } else if world.contact.touching {
                    self.rebound_from_headbutt();
                    return Ok(());
                } else {
                    self.numbered.timer -= 1;
                    if self.numbered.timer == 0 {
                        self.numbered.phase = 8;
                    }
                }
                self.keep_moving();
            }
            6 => {
                self.move_in_air();
                if self.pose_mark() == 2 {
                    self.numbered.phase = 8;
                    world.sounds.push(orders::LAND);
                }
                return self.advance_pose(program);
            }
            _ => {
                self.airborne = false;
                if !self.animation_ended() {
                    return self.advance_pose(program);
                }
                self.velocity.0 = 0;
                self.numbered.has_hit = false;
                return self.start_standing(world, opponent);
            }
        }
        Ok(())
    }

    pub(super) fn rebound_from_headbutt(&mut self) {
        self.numbered.phase = 6;
        self.velocity = (self.mirrored(REBOUND), 0);
        self.deceleration = (REBOUND_SLOWDOWN, 0);
    }

    /// The hug and the knees (`0x31DCE`), which go on until the opponent gets away.
    pub(super) fn advance_hug(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.numbered.phase = 2;
            self.start_hold(world)?;
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
        } else {
            let (x, y) = if self.pose_mark() == 2 { HUG_SPARK } else { KNEE_SPARK };
            let spark = (2, (self.mirrored(x), y), SLAP_SOUND);
            if self.pose_mark() == 0 || !self.hurt_held(world, opponent, spark, KIT.hold_damage)? {
                return self.advance_pose(world.program);
            }
        }
        self.numbered.has_hit = false;
        self.finish_attack(world, opponent)
    }

    /// The throw that ends with him over the opponent (`0x31E72`).
    fn advance_oicho(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            // Holding away, the opponent goes to the other side.
            if world.buttons.mirrored & input::RIGHT == 0 {
                self.opponent_at_right = !self.opponent_at_right;
                self.faces_right = !self.faces_right;
            }
            return Ok(());
        }
        if phase == ThrowPhase::Hold && self.pose_mark() != 0 {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
            self.release(world, opponent, !self.faces_right, OICHO_DAMAGE, Toss::Normal)?;
            world.sounds.push(SLAP_SOUND);
        } else if phase != ThrowPhase::Hold && self.pose.flags == 0x8000 {
            self.faces_right = !self.faces_right;
            self.move_pixels(self.mirrored(-OICHO_STEP));
            self.numbered.has_hit = false;
            return self.start_standing(world, opponent);
        }
        self.advance_pose(world.program)
    }
}
