//! The attacks of Balrog (`0x372EA`).

use super::{Fighter, World};
use crate::rom::Table;
use crate::{
    DataError,
    fight::{Attack, State},
    sound::orders,
};

/// Offsets in the table of animations.
const PUNCH: u16 = 0x40;
const KICK: u16 = 0x42;
const LOW_PUNCH: u16 = 0x44;
const JUMP_PUNCH: u16 = 0x46;
const TURN: u16 = 0x48;
const RUSHES: [u16; 2] = [0x4A, 0x4C];
/// Distances from which the attacks of each strength are the far ones.
const FAR: [u16; 3] = [0, 0x1F, 0x29];
/// Steps with his back turned, one of 32.
const TURN_WAITS: Table = Table(0x3_7642);
/// Speed of a rush, how far it goes by strength, how near it stops, and how it does it.
const RUSH_SPEED: i16 = 0x800;
const RUSH_REACH: [u16; 3] = [0x40, 0x80, 0xC0];
const RUSH_NEAR: u16 = 0x50;
const RUSH_BRAKE: i16 = 0xA0;

impl Fighter {
    pub(super) fn balrog_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            return self.start_balrog(world, kind);
        } else if self.boss.special {
            return if self.cpu.plan.attack.kind == 0 {
                self.advance_turn_punch(world, opponent)
            } else {
                self.advance_rush(world, opponent)
            };
        } else if self.animation_ended() {
            return self.end_cpu_attack(world, opponent);
        } else if self.variant == 0 && self.pose_mark() != 0 && self.repeats(world, opponent)? {
            if self.leave_repeated(world, opponent)? {
                return Ok(());
            }
            self.state = State::Attack { kind, started: false };
        }
        self.advance_pose(world.program)
    }

    fn start_balrog(&mut self, world: &mut World, kind: Attack) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        (self.boss.special, self.boss.phase) = (asked.is_special, 0);
        if asked.is_special && !self.kick {
            self.boss.timer = super::super::draw(program, world.rng, program.at(TURN_WAITS))?;
            self.show_entry(program, TURN, 0)?;
        } else if asked.is_special {
            self.velocity = (self.towards(RUSH_SPEED), 0);
            self.deceleration = (0, 0);
            self.boss.start = self.pixel_x();
            let rush = RUSHES[usize::from(asked.kind == 4)];
            self.swing_with(world, rush, self.strength, 2)?;
            self.move_in_air();
            return Ok(());
        } else if kind == Attack::Crouching {
            self.variant = self.strength.min(1);
            world.sounds.push(orders::SWING + u16::from(self.variant));
            self.show_entry(program, LOW_PUNCH, self.variant)?;
        } else {
            let strength = self.strength;
            let far = world.distance as u16 >= FAR[usize::from(strength)];
            self.variant = if strength == 0 { 0 } else { 2 * strength - 1 + u8::from(far) };
            world.sounds.push(orders::SWING + u16::from(strength));
            self.show_entry(program, if self.kick { KICK } else { PUNCH }, self.variant)?;
        }
        self.advance_pose(program)
    }

    /// Turns his back, waits, and turns again with a punch (`0x37612`).
    fn advance_turn_punch(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            if self.pose_mark() != 0 {
                if self.boss.timer > 0 {
                    self.boss.timer -= 1;
                    return Ok(());
                }
                self.boss.phase = 2;
                world.sounds.push(orders::SWING + 2);
            }
        } else if self.animation_ended() {
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Runs until he is near, and hits (`0x37696`).
    fn advance_rush(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            let gone = self.towards(self.pixel_x() - self.boss.start) as u16;
            if self.wall.is_none()
                && gone < RUSH_REACH[usize::from(self.strength)]
                && world.distance as u16 > RUSH_NEAR
            {
                self.move_in_air();
                return Ok(());
            }
            self.boss.phase = 2;
            self.deceleration.0 = self.towards(RUSH_BRAKE);
            self.move_in_air();
        } else if self.velocity.0 != 0 && (self.velocity.0 > 0) == self.faces_right
            || self.velocity.0 == 0 && self.faces_right
        {
            self.move_in_air();
        } else if self.animation_ended() {
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Only the punches do something (`0x37572`).
    pub(super) fn balrog_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        if asked.kind != 0 {
            return Ok(());
        }
        let strength = (asked.strength / 2).min(1);
        world.sounds.push(orders::SWING + u16::from(strength));
        let variant = strength + if self.velocity.0 == 0 { 0 } else { 2 };
        self.show_entry(world.program, JUMP_PUNCH, variant).map(drop)
    }
}
