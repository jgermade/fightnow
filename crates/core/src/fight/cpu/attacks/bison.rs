//! The attacks of M. Bison (`0x36662`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, State, ThrowPhase, Wall,
        attack::Area,
        bosses::{Leap, Stomp},
        hurt::Toss,
        word,
    },
    rom::{Program, Table},
    sound::orders,
};

/// Offsets in the table of animations.
const PUNCH: u16 = 0x44;
const KICK: u16 = 0x46;
const LOW_PUNCH: u16 = 0x48;
const JUMP: u16 = 0x4E;
const CRUSHERS: [u16; 3] = [0x50, 0x52, 0x54];
const STOMP: u16 = 0x56;

const THROW_AREA: Area = [-29, 53, 44, 16];
const THROW_POSE: u8 = 3;
const THROW_DAMAGE: u8 = 0x0E;
/// Speeds and accelerations of the sliding kicks.
const SLIDE: (i16, i16) = (0xC00, 0x80);
const HOP: ((i16, i16), (i16, i16)) = ((0x800, 0x200), (-0x10, 0x30));

const CRUSHER_SHOUT: u16 = 0x3D;
/// Speeds of the psycho crushers, and how far they go.
const CRUSHER_SPEEDS: [(i16, u16); 3] = [(0x500, 0xA0), (0x700, 0xF0), (0x900, 0x140)];
const CRUSHER_FALL: i16 = 0xC0;

/// How high the head of each character is: standing, crouching and in the air.
const HEADS: [Table; 3] = [Table(0x3_6BC2), Table(0x3_6BD2), Table(0x3_6BE2)];
const STOMP_PULL: i16 = 0x400;
const STOMP_PULL_CHANGE: i16 = 0x40;
/// Lower than this he only falls on his feet.
const LOWEST_LEAP: u16 = 0x40;
/// Up to here his next jump is a short one.
const LOW_LEAP: u16 = 0x70;
/// Far from both edges of the screen, he chooses the side with these random numbers.
const EDGES: (i16, i16) = (0x60, 0x120);
const FORWARD: u16 = 0xAAAA;

impl Fighter {
    pub(super) fn bison_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let stomps = asked.is_special && asked.kind != 0;
        if !stomps && self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        } else if let Attack::Throw(phase) = kind {
            return self.advance_bison_throw(world, opponent, phase);
        } else if !started {
            return self.start_bison(world, opponent, kind);
        } else if stomps {
            return self.advance_bison_stomp(world, opponent);
        } else if asked.is_special {
            return self.advance_crusher(world, opponent);
        } else if self.boss.special {
            return self.advance_bison_kick(world, opponent);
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

    fn start_bison(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        (self.boss.special, self.boss.phase) = (false, 0);
        let strength = self.strength;
        let swing = orders::SWING + u16::from(strength);
        if asked.is_special {
            if self.kick {
                return self.start_bison_stomp(program, opponent);
            }
            self.show_entry(program, CRUSHERS[usize::from(strength)], 0)?;
            world.sounds.push(CRUSHER_SHOUT);
            return Ok(());
        }
        let (action, variant) = match (kind, self.kick) {
            (Attack::Crouching, false) => {
                world.sounds.push(orders::SWING);
                (LOW_PUNCH, 0)
            }
            (Attack::Crouching, true) => {
                self.boss.special = true;
                world.sounds.push(orders::SWING);
                (KICK, 0)
            }
            (_, false) => {
                if strength == 1 && asked.near && self.grab(opponent, program, THROW_AREA, false)? {
                    self.state =
                        State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
                    self.faces_right = !asked.to_right;
                    return self.show_entry(program, PUNCH, THROW_POSE).map(drop);
                }
                world.sounds.push(swing);
                (PUNCH, strength)
            }
            (_, true) => {
                self.boss.special = strength != 1;
                // The strong one sounds later.
                if strength != 2 {
                    world.sounds.push(swing);
                }
                (KICK, strength)
            }
        };
        self.variant = variant;
        self.show_entry(program, action, variant).map(drop)
    }

    pub(in crate::fight) fn advance_bison_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
    ) -> Result<(), DataError> {
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        match phase {
            ThrowPhase::Hold if self.pose_mark() != 0 => {
                self.state = state(ThrowPhase::Fall);
                let damage = if world.program.is_super() {
                    0x0B
                } else if world.program.is_champion() {
                    0x0D
                } else {
                    THROW_DAMAGE
                };
                self.release(world, opponent, !self.faces_right, damage, Toss::Normal)
            }
            ThrowPhase::End if self.animation_ended() => self.end_special(world, opponent),
            ThrowPhase::Hold | ThrowPhase::End => self.advance_pose(world.program),
            _ => {
                self.advance_pose(world.program)?;
                if self.pose_mark() == 2 {
                    self.state = state(ThrowPhase::End);
                    self.faces_right = !self.faces_right;
                    self.opponent_at_right = self.faces_right;
                }
                Ok(())
            }
        }
    }

    /// The kicks that slide (`0x367F6`), or that almost do (`0x3688E`).
    fn advance_bison_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let hops = self.variant == 2;
        if self.boss.phase == 0 {
            if self.pose_mark() == 0 {
                self.boss.phase = 2;
                let (speed, brake) = if hops { (HOP.0.0, HOP.1.0) } else { SLIDE };
                self.velocity.0 = self.towards(speed);
                self.deceleration.0 = self.towards(brake);
                if hops {
                    (self.velocity.1, self.deceleration.1) = (HOP.0.1, HOP.1.1);
                }
            }
            self.advance_pose(world.program)?;
            if hops {
                self.airborne = true;
                world.sounds.push(orders::SWING + 2);
            }
            return Ok(());
        }
        if hops {
            if self.velocity.1 < 0 && self.touches_ground() {
                return self.land_from_attack(world, opponent);
            }
            self.advance_pose(world.program)?;
            self.move_in_air();
            return Ok(());
        }
        // Until it would go back (`0x2D74`).
        let slower = self.velocity.0.wrapping_sub(self.deceleration.0);
        self.velocity.0 = if (slower < 0) == (self.velocity.0 < 0) { slower } else { 0 };
        self.x += i32::from(self.velocity.0) << 8;
        if self.velocity.0 == 0 {
            return self.land_from_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// The psycho crusher (`0x36A2C`).
    fn advance_crusher(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let (speed, reach) = CRUSHER_SPEEDS[usize::from(self.strength)];
        let action = CRUSHERS[usize::from(self.strength)];
        match self.boss.phase {
            0 if !self.animation_ended() => return self.advance_pose(program),
            0 => {
                self.boss.phase = 2;
                self.velocity = (self.towards(speed), 0x400);
                self.deceleration = (0, CRUSHER_FALL);
                self.airborne = true;
                self.boss.start = self.pixel_x();
                self.show_entry(program, action, 1)?;
                return Ok(());
            }
            2 => {
                if self.velocity.1 < 0 {
                    self.boss.phase = 4;
                    (self.velocity.1, self.deceleration.1) = (0, 0);
                    self.show_entry(program, action, 2)?;
                }
            }
            4 => {
                let gone = (self.pixel_x() - self.boss.start).unsigned_abs();
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if gone >= reach || self.wall == Some(edge) {
                    self.boss.phase = 6;
                    self.deceleration.1 = CRUSHER_FALL;
                    self.show_entry(program, action, 1)?;
                }
                self.advance_pose(program)?;
            }
            _ => {
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                }
            }
        }
        self.move_in_air();
        Ok(())
    }

    /// Jumps on the head of the opponent (`0x36B58`).
    fn start_bison_stomp(
        &mut self,
        program: &Program,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        let heads = if opponent.airborne {
            program.at(HEADS[2])
        } else if opponent.pose.crouched {
            program.at(HEADS[1])
        } else {
            program.at(HEADS[0])
        };
        let head = word(program, heads + 2 * u32::from(opponent.character.index))? as i16;
        self.velocity = (
            (opponent.pixel_x() - self.pixel_x()) << 3,
            (opponent.pixel_y() + head - self.pixel_y()) << 3,
        );
        (self.boss.pull, self.boss.falls) = (STOMP_PULL, false);
        (self.boss.stomp, self.boss.leap) = (Stomp::Missed, Leap::Away);
        self.show_entry(program, STOMP, 0).map(drop)
    }

    fn advance_bison_stomp(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                    self.airborne = true;
                }
            }
            phase @ (2 | 4) => {
                self.fly_to_stomp();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                }
                self.stop_at_wall();
                if phase == 2 {
                    if self.pose_mark() != 0 {
                        self.boss.phase = 4;
                        return Ok(());
                    }
                } else if self.boss.stomp == Stomp::Missed {
                    return Ok(());
                } else {
                    self.boss.phase = 6;
                    (self.timer, self.hitstop) = (1, 0);
                }
            }
            6 => {
                if self.animation_ended() {
                    (self.boss.phase, self.boss.step) = (8, 0);
                    return self.leave_stomp(world, opponent);
                }
            }
            _ => return self.advance_leap(world, opponent),
        }
        self.advance_pose(program)
    }

    /// `0x36EBC`
    pub(in crate::fight) fn fly_to_stomp(&mut self) {
        self.keep_moving();
        let pull = i32::from(self.boss.pull) << 8;
        if self.boss.falls {
            self.y -= pull;
            self.boss.pull += STOMP_PULL_CHANGE;
        } else {
            self.y += pull;
            self.boss.pull -= STOMP_PULL_CHANGE;
            if self.boss.pull < 0 {
                (self.boss.pull, self.boss.falls) = (0, true);
            }
        }
    }

    pub(in crate::fight) fn stop_at_wall(&mut self) {
        if self.wall.is_some() {
            self.velocity.0 = 0;
        }
    }

    /// Decides what to do after touching somebody (`0x36C58`).
    fn leave_stomp(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        // The side with more room, if he is near an edge.
        let place = self.pixel_x() - world.camera_x;
        let to_right = if place < EDGES.0 {
            Some(true)
        } else if place > EDGES.1 {
            Some(false)
        } else {
            None
        };
        let high = self.pixel_y() as u16;
        if self.boss.stomp == Stomp::Other || high < LOWEST_LEAP || opponent.stunned {
            self.faces_right = to_right.unwrap_or(self.faces_right);
            self.boss.leap = Leap::Away;
            self.velocity = (self.towards(0x380), 0x500);
            self.deceleration = (5, 0x48);
            return self.show_entry(world.program, STOMP, 1).map(drop);
        }
        let forward = match to_right {
            Some(to_right) => to_right == self.faces_right,
            None => FORWARD >> (world.rng.next() % 16) & 1 != 0,
        };
        let speed = if high < LOW_LEAP { 0x500 } else { 0x700 };
        let (leap, brake, variant) =
            if forward { (Leap::Over, 0x2C, 3) } else { (Leap::Back, 0x50, 2) };
        self.boss.leap = leap;
        self.velocity = (self.towards(speed), 0x800);
        self.deceleration = (self.towards(brake), 0x80);
        if !forward {
            (self.velocity.0, self.deceleration.0) = (-self.velocity.0, -self.deceleration.0);
        }
        self.show_entry(world.program, STOMP, variant).map(drop)
    }

    /// `0x36DB6`
    fn advance_leap(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        let leap = self.boss.leap;
        if leap == Leap::Away {
            self.move_in_air();
            self.stop_at_wall();
            if self.velocity.1 < 0 && self.touches_ground() {
                return self.land_from_attack(world, opponent);
            }
            return self.advance_pose(program);
        } else if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        match self.boss.step {
            0 => {
                if (self.pose_mark() != 0) == (leap == Leap::Back) {
                    self.boss.step = 2;
                }
            }
            2 => {
                self.move_in_air();
                self.stop_at_wall();
                if self.touches_ground() {
                    if leap == Leap::Back {
                        return self.land_from_attack(world, opponent);
                    }
                    self.boss.step = 4;
                    self.faces_right = !self.opponent_at_right;
                    self.airborne = false;
                    world.sounds.push(orders::LAND);
                    return self.show_entry(program, STOMP, 4).map(drop);
                } else if leap == Leap::Over && self.pose_mark() != 0 {
                    return Ok(());
                }
            }
            _ if self.animation_ended() => {
                self.faces_right = !self.faces_right;
                self.opponent_at_right = self.faces_right;
                self.forget_attack();
                return self.stand_again(world, opponent);
            }
            _ => {}
        }
        self.advance_pose(program)
    }

    /// `0x36640`
    pub(super) fn bison_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let strength = self.cpu.plan.attack.strength / 2;
        self.show_entry(world.program, JUMP, (self.velocity.0 != 0).into())?;
        world.sounds.push(orders::SWING + u16::from(strength));
        Ok(())
    }
}
