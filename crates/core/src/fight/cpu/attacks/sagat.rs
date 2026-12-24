//! The attacks of Sagat (`0x36FD4`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, State, projectile::Shot},
    sound::orders,
};

/// Offsets in the table of animations.
const PUNCH: u16 = 0x42;
const KICK: u16 = 0x44;
const LOW: u16 = 0x46;
const JUMP: u16 = 0x48;
const TIGER: u16 = 0x4A;
const UPPERCUT: u16 = 0x4C;
/// The kind of attack that is the uppercut. The first two are the projectiles.
const UPPERCUT_KIND: u8 = 4;

const SHOUT: u16 = 0x76;
const SECOND_SHOUT: u16 = 0x77;
/// Steps after the projectile leaves.
const TIGER_STEPS: u8 = 0x19;
/// Speeds of the uppercuts, and what is added to them on every step.
const UPPERCUT_SPEEDS: [(i32, i32); 3] =
    [(0x4_0000, 0x5_0000), (0x6_0000, 0x7_0000), (0x8_0000, 0x9_0000)];
const UPPERCUT_CHANGE: (i32, i32) = (-0x8000, -0x6000);

impl Fighter {
    pub(super) fn sagat_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            return self.start_sagat(world, kind);
        } else if self.boss.special {
            return if self.cpu.plan.attack.kind == UPPERCUT_KIND {
                self.advance_uppercut(world, opponent)
            } else {
                self.advance_tiger(world, opponent)
            };
        } else if self.animation_ended() {
            return self.end_cpu_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    fn start_sagat(&mut self, world: &mut World, kind: Attack) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        let uppercut = asked.kind == UPPERCUT_KIND;
        self.boss.special =
            asked.is_special && (uppercut || world.projectiles.of(self.player).is_none());
        (self.boss.phase, self.boss.step) = (0, 0);
        let (action, variant) = match (self.boss.special, kind) {
            (true, _) if uppercut => {
                world.sounds.push(SHOUT);
                self.boss.timer = 1;
                self.boss.speed = UPPERCUT_SPEEDS[usize::from(self.strength)];
                (UPPERCUT, self.strength)
            }
            (true, _) => (TIGER, self.kick.into()),
            (_, Attack::Crouching) => (LOW, 0),
            _ => (if self.kick { KICK } else { PUNCH }, self.strength),
        };
        self.show_entry(program, action, variant).map(drop)
    }

    /// `0x370E2`
    fn advance_tiger(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            if self.animation_ended() {
                self.boss.phase = 2;
                self.boss.timer = TIGER_STEPS;
                world.projectiles.shoot(self, Shot::Tiger { low: self.kick }, self.strength);
                world.sounds.push(SHOUT);
            }
        } else {
            self.boss.timer -= 1;
            if self.boss.timer == 0 {
                return self.end_special(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }

    /// `0x3718A`
    pub(in crate::fight) fn advance_uppercut(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase != 0 {
            return self.end_special(world, opponent);
        }
        match self.boss.step {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 2;
                    self.airborne = true;
                }
            }
            2 if self.boss.speed.0 < 0 => self.boss.step = 4,
            2 => {
                self.rise_with_uppercut();
                self.x += if self.faces_right { self.boss.speed.0 } else { -self.boss.speed.0 };
                self.boss.speed.0 += UPPERCUT_CHANGE.0;
                self.boss.timer = self.boss.timer.wrapping_sub(1);
                if self.boss.timer == 0 {
                    world.sounds.push(SECOND_SHOUT);
                }
            }
            4 => {
                self.rise_with_uppercut();
                if self.boss.speed.1 < 0 && self.touches_ground() {
                    self.boss.step = 6;
                    self.airborne = false;
                    world.sounds.push(orders::LAND);
                } else if self.pose_mark() != 0 {
                    return Ok(());
                }
            }
            _ if self.animation_ended() => {
                self.boss.phase = 2;
                return Ok(());
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    fn rise_with_uppercut(&mut self) {
        self.y += self.boss.speed.1;
        self.boss.speed.1 += UPPERCUT_CHANGE.1;
    }

    /// `0x37086`
    pub(super) fn sagat_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let strength = self.cpu.plan.attack.strength;
        world.sounds.push(orders::SWING + u16::from(strength / 2));
        let variant = strength + u8::from(self.velocity.0 != 0);
        self.show_entry(world.program, JUMP, variant).map(drop)
    }
}
