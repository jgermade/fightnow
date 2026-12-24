//! What Balrog (`0x4AB60`) and Sagat (`0x4A662`) do in another way when the computer of *Champion
//! Edition* plays with them. See [`tyrants`](super::tyrants) for the others.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, Effect, State, ThrowPhase, attack::Area, fighter::Action, projectile::Shot},
    rom::Table,
    sound::orders,
};

/// Actions of Balrog.
const TURN: u16 = 0x48;
const RUSHES: [u16; 2] = [0x4A, 0x4C];
/// Distances from which the attacks of each strength are the far ones.
const FAR: [u16; 3] = [0, 0x1F, 0x29];
const HEADBUTT_AREA: Area = [-32, 53, 32, 16];
/// The most steps that he holds, how hard he tries, and what each headbutt does.
const HOLD_STEPS: u16 = 300;
const HOLD_EFFORT: i16 = 0x12;
const PLAYED_EFFORT: i16 = 0x0C;
const HOLD_DAMAGE: [u8; 2] = [8, 10];
const HOLD_SPARK: (i16, i16) = (-0x17, 0x54);
const HOLD_SOUND: u16 = 0x2C;
/// Steps with his back turned, one of 32, and the speed of the punch after it.
const TURN_WAITS: Table = Table::champion(0x4_AF94);
/// The same when a person plays.
const PLAYED_WAIT: u8 = 6;
const TURN_SPEED: (i16, i16) = (0xA00, 0x60);
/// See `balrog.rs`.
const RUSH_SPEED: i16 = 0x800;
const RUSH_REACH: [u16; 3] = [0x40, 0x80, 0xC0];
const RUSH_NEAR: u16 = 0x50;
const RUSH_BRAKE: i16 = 0xA0;
/// Steps between two clouds of dust.
const DUST_STEPS: u8 = 4;

/// Actions of Sagat.
const SAGAT_KICK: u16 = 0x44;
const SAGAT_LOW_PUNCH: u16 = 0x46;
const SAGAT_LOW_KICK: u16 = 0x4E;
pub(in crate::fight) const TIGER: u16 = 0x4A;
pub(in crate::fight) const UPPERCUT: u16 = 0x4C;
pub(in crate::fight) const KNEE: u16 = 0x50;
/// The kinds of attack that are the uppercut and the knee. The first two are the projectiles.
const UPPERCUT_KIND: u8 = 4;
const KNEE_KIND: u8 = 6;
pub(in crate::fight) const SHOUT: u16 = 0x76;
/// Steps after the projectile leaves.
const TIGER_STEPS: u8 = 0x26;
pub(in crate::fight) const UPPERCUT_SPEEDS: [(i32, i32); 3] =
    [(0x4_0000, 0x5_0000), (0x6_0000, 0x7_0000), (0x8_0000, 0x9_0000)];
/// By strength, and how he goes on from the highest part.
const KNEE_SPEEDS: [(i16, i16); 3] = [(0x480, 0xA00), (0x600, 0xC00), (0x700, 0xD00)];
const KNEE_GRAVITY: i16 = 0x100;
const KNEE_FALL: (i16, i16) = (0x100, 0x60);

impl Fighter {
    /// Ends an attack as its last pose is, standing or crouching.
    pub(in crate::fight) fn end_as_posed(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.forget_attack();
        if !self.cpu.plays {
            return if self.pose.crouched {
                self.stay_down(world, opponent)
            } else {
                self.start_standing(world, opponent)
            };
        }
        if self.pose.crouched {
            self.crouch_again(world, opponent)
        } else {
            self.stand_again(world, opponent)
        }
    }

    pub(super) fn end_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.forget_attack();
        if !self.cpu.plays {
            return self.stay_down(world, opponent);
        }
        self.crouch_again(world, opponent)
    }

    fn read_asked(&mut self, kind: Attack) {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        (self.boss.phase, self.boss.step, self.boss.special) = (0, 0, asked.is_special);
    }

    pub(super) fn new_sagat_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        if !started {
            self.read_asked(kind);
            let strength = usize::from(self.strength);
            let (action, variant) = match (asked.is_special, asked.kind, kind) {
                (true, UPPERCUT_KIND, _) => {
                    world.sounds.push(SHOUT);
                    self.boss.timer = 1;
                    self.boss.speed = UPPERCUT_SPEEDS[strength];
                    (UPPERCUT, self.strength)
                }
                (true, KNEE_KIND, _) => {
                    world.sounds.push(SHOUT);
                    let (ahead, up) = KNEE_SPEEDS[strength];
                    self.velocity = (self.towards(ahead), up);
                    self.deceleration = (0, KNEE_GRAVITY);
                    (KNEE, self.strength)
                }
                (true, ..) => (TIGER, self.kick.into()),
                (_, _, Attack::Crouching) => {
                    (if self.kick { SAGAT_LOW_KICK } else { SAGAT_LOW_PUNCH }, self.strength)
                }
                // Standing he only kicks: the original looks at the wrong place.
                _ => (SAGAT_KICK, self.strength),
            };
            self.variant = variant;
            return self.show_entry(program, action, variant).map(drop);
        } else if !asked.is_special {
            if self.animation_ended() {
                return self.end_cpu_attack(world, opponent);
            }
            return self.advance_pose(program);
        }
        match asked.kind {
            UPPERCUT_KIND => self.advance_uppercut(world, opponent),
            KNEE_KIND => self.advance_knee(world, opponent),
            _ => self.advance_new_tiger(world, opponent),
        }
    }

    /// `0x4A8D4`
    pub(in crate::fight) fn advance_new_tiger(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            if self.animation_ended() {
                (self.boss.phase, self.boss.timer) = (2, TIGER_STEPS);
                if world.projectiles.of(self.player).is_none() {
                    world.projectiles.shoot(self, Shot::Tiger { low: self.kick }, self.strength);
                    world.sounds.push(SHOUT);
                }
            }
        } else {
            self.boss.timer -= 1;
            if self.boss.timer == 0 {
                return self.end_special(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }

    /// The jump with the knee ahead (`0x4A7D6`).
    pub(in crate::fight) fn advance_knee(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                    self.airborne = true;
                }
            }
            2 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.boss.phase = 4;
                    self.velocity = (self.towards(KNEE_FALL.0), 0);
                    self.deceleration = (0, KNEE_FALL.1);
                    return self.show_entry(world.program, KNEE, 3).map(drop);
                }
            }
            4 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.boss.phase = 6;
                    self.airborne = false;
                    world.sounds.push(orders::LAND);
                } else if self.pose_mark() != 0 {
                    return Ok(());
                }
            }
            6 => {
                if self.animation_ended() {
                    self.boss.phase = 8;
                    return Ok(());
                }
            }
            _ => return self.end_special(world, opponent),
        }
        self.advance_pose(world.program)
    }

    /// What Sagat (`0x4A796`) and Balrog (`0x4AECE`) do in the air, with the sound of each strength.
    fn show_boss_jump(&mut self, world: &mut World, sounds: [u16; 3]) -> Result<(), DataError> {
        self.strength = self.cpu.plan.attack.strength / 2;
        self.variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
        world.sounds.push(orders::SWING + sounds[usize::from(self.strength)]);
        Ok(())
    }

    pub(super) fn new_sagat_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        self.show_boss_jump(world, [0, 1, 2])?;
        self.show(world.program, Action::JumpPunch, self.variant)
    }

    pub(super) fn new_balrog_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        const JUMP_PUNCH: u16 = 0x46;
        self.show_boss_jump(world, [0, 1, 1])?;
        self.show_entry(world.program, JUMP_PUNCH, self.variant).map(drop)
    }

    pub(super) fn new_balrog_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        if !started && !matches!(kind, Attack::Throw(_)) {
            return self.start_new_balrog(world, opponent, kind);
        } else if matches!(kind, Attack::Throw(_)) {
            return self.hold_with_headbutts(world, opponent, started);
        } else if asked.is_special {
            return if asked.kind == 0 {
                self.advance_new_turn_punch(world, opponent)
            } else {
                self.advance_new_rush(world, opponent)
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

    fn start_new_balrog(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        self.read_asked(kind);
        let strength = self.strength;
        if asked.is_special && !self.kick {
            return self.start_new_turn_punch(world);
        } else if asked.is_special {
            return self.start_new_rush(world, asked.kind == 4);
        } else if kind == Attack::Crouching {
            self.variant = strength + u8::from(self.kick && strength == 2);
            world.sounds.push(orders::SWING + u16::from(strength));
            // There is only one table for both.
            const LOW: u16 = 0x44;
            self.show_entry(program, LOW, self.variant)?;
            return self.advance_pose(program);
        }
        let near = (world.distance as u16) < FAR[usize::from(strength)];
        let mut sound = Some(strength);
        self.variant = match (self.kick, strength) {
            (_, 0) => 0,
            (true, _) => [[3, 1], [4, 2]][usize::from(strength) - 1][usize::from(near)],
            (false, 1) if !near => 3,
            (false, _) if !near => 2,
            (false, _) => {
                sound = Some(1);
                if asked.near && self.grab(opponent, program, HEADBUTT_AREA, false)? {
                    sound = None;
                    let kind = Attack::Throw(ThrowPhase::Hold);
                    self.state = State::Attack { kind, started: false };
                    4 + strength
                } else {
                    2 * strength - 1
                }
            }
        };
        if let Some(sound) = sound {
            world.sounds.push(orders::SWING + u16::from(sound));
        }
        const PUNCH: u16 = 0x40;
        const KICK: u16 = 0x42;
        self.show_entry(program, if self.kick { KICK } else { PUNCH }, self.variant)?;
        self.advance_pose(program)
    }

    /// `0x454A0`
    pub(in crate::fight) fn start_new_turn_punch(
        &mut self,
        world: &mut World,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.boss.timer = if self.cpu.plays {
            super::super::draw(program, world.rng, program.at(TURN_WAITS))?
        } else {
            // All the numbers of its list are the same one.
            world.rng.next();
            self.boss.dust = 0;
            PLAYED_WAIT
        };
        self.show_entry(program, TURN, 0)?;
        self.advance_pose(program)
    }

    /// Starts to run, with a punch or with an uppercut (`0x4539A`).
    pub(in crate::fight) fn start_new_rush(
        &mut self,
        world: &mut World,
        uppercut: bool,
    ) -> Result<(), DataError> {
        self.velocity = (self.towards(RUSH_SPEED), 0);
        self.deceleration = (0, 0);
        self.boss.start = self.pixel_x();
        if !self.cpu.plays {
            self.boss.dust = 0;
        }
        self.swing_with(world, RUSHES[usize::from(uppercut)], self.strength, 2)?;
        self.move_in_air();
        Ok(())
    }

    /// Holds the opponent and hits with his head (`0x4AC9E`).
    pub(in crate::fight) fn hold_with_headbutts(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
            let effort = if self.cpu.plays { HOLD_EFFORT } else { PLAYED_EFFORT };
            return self.start_hold_for(world, effort, HOLD_STEPS);
        }
        if !self.keeps_holding(world, opponent)? {
            self.opponent_at_right = self.faces_right;
            self.drop_held(world, opponent);
            return self.end_special(world, opponent);
        } else if self.pose_mark() == 0 {
            return self.advance_pose(world.program);
        }
        self.pose.flags &= 0xFF00;
        let (x, y) = HOLD_SPARK;
        let spark = (self.strength, (self.mirrored(x), y), HOLD_SOUND);
        if self.hurt_held(world, opponent, spark, HOLD_DAMAGE)? {
            self.opponent_at_right = self.faces_right;
            return self.end_special(world, opponent);
        }
        Ok(())
    }

    /// Raises dust while he goes ahead (`0x4554A`).
    pub(in crate::fight) fn raise_dust(&mut self, world: &mut World) {
        if self.boss.dust == 0 {
            let at = (self.pixel_x(), self.pixel_y());
            world.effects.push(Effect::rush_dust(self.player.into(), at, self.faces_right));
            self.boss.dust = DUST_STEPS;
        }
        self.boss.dust -= 1;
    }

    /// Turns his back, waits, and runs ahead with a punch (`0x4AF60`).
    pub(in crate::fight) fn advance_new_turn_punch(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 && self.pose_mark() != 0 {
            self.boss.phase = 2;
        }
        match self.boss.phase {
            0 => {}
            2 if self.boss.timer > 0 => {
                self.boss.timer -= 1;
                return Ok(());
            }
            2 => {
                self.boss.phase = 4;
                self.velocity = (self.towards(TURN_SPEED.0), 0);
                self.deceleration = (self.towards(TURN_SPEED.1), 0);
                world.sounds.push(orders::SWING + 2);
            }
            _ if self.animation_ended() => return self.end_special(world, opponent),
            _ => {
                if !self.cpu.plays {
                    self.raise_dust(world);
                }
                self.move_in_air();
                if self.cpu.plays {
                    self.raise_dust(world);
                }
            }
        }
        self.advance_pose(world.program)
    }

    /// Runs until he is near, and hits (`0x4B018`).
    pub(in crate::fight) fn advance_new_rush(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            let gone = self.towards(self.pixel_x() - self.boss.start) as u16;
            let goes_on = self.wall.is_none()
                && gone < RUSH_REACH[usize::from(self.strength)]
                && world.distance as u16 > RUSH_NEAR;
            if !goes_on {
                self.boss.phase = 2;
                self.deceleration.0 = self.towards(RUSH_BRAKE);
            }
            if goes_on || self.cpu.plays {
                self.raise_dust(world);
            }
            self.move_in_air();
            if goes_on {
                return Ok(());
            }
        } else if self.velocity.0 != 0 && (self.velocity.0 > 0) == self.faces_right
            || self.velocity.0 == 0 && self.faces_right
        {
            if self.cpu.plays {
                self.raise_dust(world);
            }
            self.move_in_air();
        } else if self.animation_ended() {
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }
}
