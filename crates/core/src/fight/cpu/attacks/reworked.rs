//! The attacks of Blanka (`0x46F04`) and E. Honda (`0x46988`) when the computer of *Champion
//! Edition* plays with them.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, State, ThrowPhase, Wall,
        fighter::Action,
        honda::OICHO_STEP,
        hurt::Toss,
        reworked::{
            AREA, BITE, HEADBUTT_SOUND, OICHO, OICHO_DAMAGE, ROLL_SOUND, ROLL_STEPS, RUSH_SPEEDS,
            ReworkedAction, SLAPS,
        },
    },
    sound::orders,
};

const ELECTRICITY_START: u16 = 0x37;
const HEADBUTT_STEPS: u8 = 40;
/// The pose of the slaps that sounds.
const SLAP_MARK: u16 = 0x60;
const SLAP_SOUND: u16 = 0x47;

impl Fighter {
    pub(super) fn reworked_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let blanka = self.is_blanka();
        self.state = State::Attack { kind, started: true };
        if let Attack::Throw(phase) = kind {
            return if blanka {
                self.advance_new_bite(world, opponent, phase, started)
            } else if !self.kick && self.variant == OICHO {
                self.new_oicho_cpu(world, opponent, phase)
            } else {
                self.advance_new_hug(world, opponent, started)
            };
        }
        let asked = self.cpu.plan.attack;
        if asked.is_special {
            return match (asked.kind != 0, blanka) {
                (true, true) => self.new_roll_cpu(world, opponent, started),
                (true, false) => self.new_headbutt_cpu(world, opponent, started),
                (false, true) if started => self.electricity_cpu(world, opponent),
                (false, true) => {
                    self.numbered.phase = 0;
                    self.numbered.timer = asked.steps;
                    world.sounds.push(ELECTRICITY_START);
                    self.show_reworked(world, ReworkedAction::Electricity, asked.strength / 2)
                }
                (false, false) => self.new_slaps_cpu(world, opponent, started),
            };
        }
        if !started {
            return self.start_reworked_cpu(world, opponent, kind);
        } else if self.animation_ended() {
            self.forget_attack();
            return if self.pose.crouched {
                self.crouch_again(world, opponent)
            } else {
                self.stand_again(world, opponent)
            };
        }
        self.advance_pose(world.program)
    }

    fn start_reworked_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let blanka = self.is_blanka();
        let action = match (kind, self.kick) {
            (Attack::Crouching, false) if blanka => Action::CrouchPunch,
            (Attack::Crouching, true) if blanka => Action::CrouchKick,
            // Honda does his standing ones, probably by mistake.
            (_, false) => Action::Punch,
            (_, true) => Action::Kick,
        };
        let distance = world.distance as u16;
        let mut sound = self.strength;
        let (variant, holds) = if kind == Attack::Crouching {
            (self.strength, None)
        } else if blanka {
            match (self.kick, self.strength) {
                (false, 0) => (if distance < 0x28 { 0 } else { 3 }, None),
                (false, 1) if distance < 0x28 => (if asked.near { 6 } else { 1 }, None),
                (false, 1) => (4, None),
                (false, _) => (5, Some(BITE)),
                (true, 0) => (if distance < 0x2B { 0 } else { 3 }, None),
                (true, 1) => (if distance < 0x2E { 1 } else { 4 }, None),
                (true, _) => (5, None),
            }
        } else {
            match (self.kick, self.strength) {
                (false, 0) => (0, None),
                (false, strength) => (strength, Some(OICHO - 1 + strength)),
                (true, 0) => (if distance < 0x39 { 0 } else { 3 }, None),
                (true, 1) if distance < 0x46 => (if asked.near { 6 } else { 1 }, None),
                (true, _) if distance < 0x46 => (2, Some(7)),
                (true, strength) => (3 + strength, None),
            }
        };
        if let Some(variant) = holds
            && asked.near
            && self.grab(opponent, world.program, AREA, false)?
        {
            self.variant = variant;
            let oicho = !blanka && !self.kick && variant == OICHO;
            self.faces_right = asked.to_right != oicho;
            // The others start on the next step.
            let kind = Attack::Throw(ThrowPhase::Hold);
            self.state = State::Attack { kind, started: oicho };
            return if oicho { self.show(world.program, action, variant) } else { Ok(()) };
        }
        if !blanka && kind == Attack::Standing && self.kick && self.strength == 2 {
            sound = 0;
        }
        self.variant = variant;
        world.sounds.push(orders::SWING + u16::from(sound));
        self.show(world.program, action, variant)
    }

    /// The throw of Honda that ends with him over the opponent (`0x46A56`).
    fn new_oicho_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
    ) -> Result<(), DataError> {
        if phase == ThrowPhase::Hold && self.pose_mark() != 0 {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
            self.release(world, opponent, !self.faces_right, OICHO_DAMAGE, Toss::Normal)?;
            world.sounds.push(SLAP_SOUND);
        } else if phase != ThrowPhase::Hold && self.pose.flags == 0x8000 {
            self.faces_right = !self.faces_right;
            self.move_pixels(self.mirrored(-OICHO_STEP));
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// The slaps of Honda (`0x46D3E`).
    fn new_slaps_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        if !started {
            (self.numbered.phase, self.numbered.timer) = (2, asked.steps);
            self.show_reworked(world, SLAPS, asked.strength / 2)?;
        } else if self.numbered.phase != 2 {
            if self.pose.flags >> 8 == 0x80 {
                return self.end_special(world, opponent);
            }
            return self.advance_pose(world.program);
        }
        if world.outcome.is_none() {
            self.numbered.timer = self.numbered.timer.wrapping_sub(1);
        }
        if world.outcome.is_some() || self.numbered.timer == 0 {
            self.numbered.phase = 4;
            return self.show_reworked(world, SLAPS, 3 + asked.strength / 2);
        } else if self.pose.flags == SLAP_MARK && self.timer == 1 {
            world.sounds.push(SLAP_SOUND);
        }
        self.advance_pose(world.program)
    }

    /// Starts to rush, always in the same step.
    fn start_rush_cpu(&mut self, world: &World) -> Result<(), DataError> {
        let strength = self.cpu.plan.attack.strength / 2;
        (self.numbered.phase, self.numbered.has_hit) = (0, false);
        self.velocity.0 = self.mirrored(-RUSH_SPEEDS[usize::from(strength)]);
        self.show_reworked(world, ReworkedAction::Rush, strength)
    }

    /// The headbutt of Honda (`0x46DB6`).
    fn new_headbutt_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.start_rush_cpu(world)?;
        }
        match self.numbered.phase {
            0 if core::mem::take(&mut self.numbered.has_hit) => {
                self.numbered.phase = 8;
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
                    return self.end_special(world, opponent);
                }
            }
        }
        self.advance_pose(world.program)
    }

    /// The roll of Blanka (`0x471B6`).
    fn new_roll_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let strength = self.cpu.plan.attack.strength / 2;
        let flies = started && self.numbered.phase == 6;
        if !started {
            self.start_rush_cpu(world)?;
            if strength == 2 {
                world.sounds.push(ROLL_SOUND);
            }
            self.y &= !0xFFFF;
            (self.airborne, self.velocity.1) = (true, 0);
            self.numbered.timer = ROLL_STEPS[usize::from(strength)];
        } else if flies {
            self.move_in_air();
            if self.touches_ground() {
                return self.end_new_roll_cpu(world, opponent);
            }
        } else if self.numbered.has_hit {
            // The rest of a pixel is lost.
            (self.x, self.y) = (self.x & !0xFFFF, self.y & !0xFFFF);
            self.rebound();
            self.numbered.phase = 6;
            return Ok(());
        } else {
            let edge = if self.faces_right { Wall::Right } else { Wall::Left };
            self.numbered.timer = self.numbered.timer.wrapping_sub(1);
            if self.edge() == Some(edge) || world.contact.touching || self.numbered.timer == 0 {
                return self.end_new_roll_cpu(world, opponent);
            }
        }
        if self.pose_mark() != 0 && self.timer == 1 {
            world.sounds.push(orders::SWING + 1);
        }
        self.advance_pose(world.program)?;
        if !flies {
            self.keep_moving();
        }
        Ok(())
    }

    fn end_new_roll_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        world.sounds.push(orders::LAND);
        self.velocity.0 = 0;
        self.land_from_attack(world, opponent)
    }

    /// In the air (`0x46956`, `0x46ED4`).
    pub(super) fn reworked_cpu_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
        world.sounds.push(orders::SWING + u16::from(self.strength));
        let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
        self.show(world.program, action, self.variant)
    }
}
