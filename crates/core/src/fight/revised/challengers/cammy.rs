//! Cammy.

use super::{KICK, PUNCH, THROW_DAMAGE, motion};
use crate::{
    DataError,
    fight::{
        Effect, Fighter, Special, World, hurt::Toss, input, motion::Shape, revised::moves::Leap,
    },
    sound::orders,
};

pub(super) const MOTIONS: [Shape; 3] = [
    motion(Special::CannonSpike, &[2, 4, 6], input::KICKS, 0x7_DB1A),
    motion(Special::CannonDrill, &[4, 6, 2], input::KICKS, 0x7_DC7E),
    motion(Special::SpinKnuckle, &[1, 5, 2], input::PUNCHES, 0x7_DDD8),
];

const SPIKE: u16 = 0x4E;
const SPIKE_SPEEDS: [i16; 3] = [0x500, 0x600, 0x700];
const SPIKE_STEPS: u8 = 7;
const SPIKE_BRAKE: i16 = 0x30;
const SPIKE_SHOUT: u16 = 0xA6;
const DRILL_SHOUT: u16 = 0xA4;
/// With a punch, and with a kick.
const THROW_SHOUTS: [u16; 2] = [0xA8, 0xA9];
const SPIKE_RISES: [(i16, i16); 3] = [(0x600, 0x60), (0x800, 0x60), (0xA00, 0x60)];
const SPIKE_FALL: i16 = 0x80;
const SPIKE_REBOUND: Leap = [-0xC0, 0, 0xA00, 0x80];

const DRILL: u16 = 0x50;
const DRILLS: [Leap; 3] =
    [[0x500, -0x20, 0x160, 0x30], [0x580, -0x20, 0x200, 0x30], [0x680, -0x20, 0x200, 0x30]];
const DRILL_ON_FLOOR: [(i16, i16); 3] = [(0x300, 0x2A), (0x300, 0x26), (0x300, 0x22)];
/// The clouds of dust that she raises, at random, and the steps between two of them.
const CLOUDS: [u8; 8] = [6, 8, 8, 6, 9, 7, 7, 9];
const DUST_STEPS: [u8; 8] = [5, 1, 2, 4, 4, 3, 3, 6];

const KNUCKLE: u16 = 0x54;
const KNUCKLES: [Leap; 3] =
    [[0x300, 0x12, 0x400, 0x70], [0x400, 0x18, 0x480, 0x74], [0x500, 0x1C, 0x5C0, 0x80]];
/// How far the end of the knuckle takes her.
const KNUCKLE_STEP: i16 = 0x18;

const NECK_LEAP: Leap = [-0x100, 0, 0x400, 0x70];
const NECK_REBOUND: Leap = [0x130, 0, 0x800, 0xB0];
const NECK_GRAVITY: i16 = 0x40;
const AIR_REBOUND: Leap = [0x200, 0, 0x800, 0x60];
const DOWN_DAMAGE: u8 = 0x0E;
const AIR_DAMAGE: u8 = 0x0C;
const AIR_PAUSE: u8 = 8;
const SLAM_PAUSE: u8 = 16;
const ON_FLOOR: u8 = 2;

impl Fighter {
    /// `0x7EAB6`
    pub(super) fn advance_cannon_spike(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.revised.own.strength);
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.revised.own.has_hit = false;
                self.say(world, orders::OWN | SPIKE_SHOUT);
                return self.show_entry(program, SPIKE, strength as u8).map(drop);
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.jump_with([SPIKE_SPEEDS[strength], 0, 0, 0]);
                    self.revised.own.timer = SPIKE_STEPS;
                }
                return self.advance_pose(program);
            }
            5 => return self.end_own(world, opponent),
            _ => {}
        }
        self.advance_until_mark(world)?;
        match self.revised.own.phase {
            2 | 3 if self.revised.own.has_hit => {
                self.revised.own.phase = 4;
                self.take_leap(SPIKE_REBOUND);
                (self.x, self.y) = (self.x & !0xFFFF, self.y & !0xFFFF);
                return self.show_entry(program, SPIKE, strength as u8 + 3).map(drop);
            }
            2 => {
                self.move_in_air();
                self.revised.own.timer -= 1;
                if self.revised.own.timer == 0 {
                    self.next_own_part();
                    let (speed, gravity) = SPIKE_RISES[strength];
                    self.deceleration = (self.towards(SPIKE_BRAKE), gravity);
                    self.velocity.1 = speed;
                }
            }
            3 => {
                if self.has_turned_back() {
                    (self.velocity.0, self.deceleration.0) = (0, 0);
                }
                if self.velocity.1 < 0 {
                    self.next_own_part();
                    self.forget_mark();
                    (self.velocity.0, self.deceleration.0) = (self.towards(SPIKE_FALL), 0);
                }
                self.move_in_air();
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    self.land_with_sound(world);
                    if self.cpu.plays {
                        self.next_own_part();
                        return Ok(());
                    }
                    return self.next_own_pose(world);
                }
            }
        }
        Ok(())
    }

    /// `0x7E8F0`
    pub(super) fn advance_cannon_drill(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.revised.own.strength);
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.say(world, orders::OWN | orders::ASIDE | DRILL_SHOUT);
                return self.show_entry(program, DRILL, strength as u8).map(drop);
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.jump_with(DRILLS[strength]);
                    if self.cpu.plays {
                        return Ok(());
                    }
                }
            }
            2 => {
                self.move_in_air();
                if self.lands_on_floor() {
                    self.next_own_part();
                    self.revised.own.dust = 0;
                    self.say(world, orders::SLIDE);
                    let (speed, brake) = DRILL_ON_FLOOR[strength];
                    self.take_leap([speed, brake, 0, 0]);
                    return self.show_entry(program, DRILL, 3).map(drop);
                }
            }
            3 => {
                self.move_in_air();
                if self.pose_mark() != 0 {
                    self.airborne = false;
                }
                let ended =
                    if self.faces_right { self.velocity.0 < 0 } else { self.velocity.0 >= 0 };
                if ended {
                    self.next_own_part();
                    self.stop_moving();
                    return self.show_entry(program, DRILL, 4 + strength as u8).map(drop);
                }
                if self.pose.crouched {
                    if self.revised.own.dust == 0 {
                        let cloud = CLOUDS[usize::from(world.rng.next() / 2 % 8)];
                        let at = (self.pixel_x(), self.pixel_y());
                        world.effects.push(Effect::special_dust(
                            cloud,
                            self.player.into(),
                            at,
                            self.faces_right,
                        ));
                        self.revised.own.dust = DUST_STEPS[usize::from(world.rng.next() % 8)];
                    }
                    self.revised.own.dust -= 1;
                }
            }
            _ => return self.end_own(world, opponent),
        }
        self.advance_pose(program)
    }

    /// `0x7EC98`
    pub(super) fn advance_spin_knuckle(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.revised.own.strength);
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                return self.show_entry(program, KNUCKLE, strength as u8).map(drop);
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.jump_with(KNUCKLES[strength]);
                }
            }
            2 => {
                self.move_in_air();
                self.advance_until_mark(world)?;
                if self.lands_on_floor() {
                    self.say(world, orders::LAND);
                    self.say(world, orders::OWN | THROW_SHOUTS[0]);
                    self.stop_moving();
                    self.move_pixels(self.towards(KNUCKLE_STEP));
                    return self.next_own_pose(world);
                }
                return Ok(());
            }
            _ if self.animation_ended() => return self.end_revised(world, opponent),
            _ if self.pose.flags != 0 => {
                self.airborne = false;
                self.pose.flags = 0;
            }
            _ => {}
        }
        self.advance_pose(program)
    }

    /// The marks of some poses take her ahead (`0x7E580`).
    fn step_with_pose(&mut self) {
        let step = self.pose.flags >> 8;
        self.move_pixels(self.towards(step as i16));
        self.pose.flags &= 0xFF;
    }

    /// With a punch (`0x7E4D4`).
    pub(super) fn throw_over_shoulder(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(world.program, PUNCH, self.variant).map(drop)
            }
            1 => {
                self.advance_pose(world.program)?;
                self.step_with_pose();
                if self.pose_mark() == 0 {
                    return self.stay_with_opponent(world, opponent);
                }
                self.next_own_part();
                self.forget_mark();
                self.set_pixel_y(Self::GROUND);
                self.say(world, orders::OWN | THROW_SHOUTS[0]);
                Ok(())
            }
            2 if self.pose_mark() != 0 => {
                self.next_own_part();
                self.slam_to(world, opponent, THROW_DAMAGE, false, (-0x32, 8))
            }
            2 => {
                self.advance_pose(world.program)?;
                self.step_with_pose();
                Ok(())
            }
            _ => self.end_own(world, opponent),
        }
    }

    /// With a kick (`0x7E59E`).
    pub(super) fn throw_with_legs(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(world.program, KICK, self.variant).map(drop)
            }
            1 => {
                self.advance_pose(world.program)?;
                if self.pose_mark() == 0 {
                    return self.stay_with_opponent(world, opponent);
                }
                self.next_own_part();
                self.take_leap(NECK_LEAP);
                self.say(world, orders::OWN | THROW_SHOUTS[1]);
                Ok(())
            }
            2 => {
                if self.pose_mark() != ON_FLOOR {
                    self.advance_pose(world.program)?;
                }
                self.move_in_air();
                if self.lands_on_floor() { self.next_own_pose(world) } else { Ok(()) }
            }
            3 => {
                self.next_own_part();
                self.slam_to(world, opponent, THROW_DAMAGE, true, (0x16, 0xB))?;
                self.take_leap(NECK_REBOUND);
                Ok(())
            }
            4 => {
                if self.pose_mark() == 0 {
                    self.timer = 1;
                    self.advance_pose(world.program)?;
                }
                self.move_in_air();
                if self.lands_on_floor() {
                    self.say(world, orders::LAND);
                    return self.next_own_pose(world);
                }
                Ok(())
            }
            _ => self.end_own(world, opponent),
        }
    }

    /// In the air, with a punch (`0x7E6E6`).
    pub(super) fn throw_from_air_as_cammy(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.faces_right = world.buttons.held & input::LEFT == 0;
                self.hitstop = AIR_PAUSE;
                self.say(world, orders::OWN | THROW_SHOUTS[0]);
                return Ok(());
            }
            1 => {
                self.move_in_air();
                let on_floor = self.lands_on_floor();
                if on_floor && self.airborne {
                    self.land_with_sound(world);
                }
                if self.pose_mark() != 0 {
                    let (damage, toss, next) = if on_floor {
                        (AIR_DAMAGE, Toss::Far, 3)
                    } else {
                        (DOWN_DAMAGE, Toss::Down, 2)
                    };
                    self.revised.own.phase = next;
                    self.opponent_at_right = self.faces_right;
                    return self.release(world, opponent, self.faces_right, damage, toss);
                }
            }
            2 => {
                self.move_in_air();
                if self.lands_on_floor() {
                    self.next_own_part();
                    self.say(world, orders::LAND);
                }
            }
            _ => return self.end_revised(world, opponent),
        }
        self.advance_pose(world.program)
    }

    /// In the air, with a kick (`0x7E7A2`).
    pub(super) fn drop_from_neck(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.faces_right = world.buttons.held & input::LEFT != 0;
                self.velocity = (0, 0);
                self.deceleration = (0, NECK_GRAVITY);
                (self.hitstop, opponent.hitstop) = (AIR_PAUSE, AIR_PAUSE);
                self.say(world, orders::OWN | THROW_SHOUTS[1]);
                Ok(())
            }
            1 => {
                self.advance_until_mark(world)?;
                self.move_in_air();
                if self.touches_ground() && self.pose_mark() != 0 {
                    self.next_own_part();
                    self.attacking = false;
                    self.forget_mark();
                    self.jump_with(AIR_REBOUND);
                    self.slam_to(world, opponent, AIR_DAMAGE, true, (0x16, 0xB))?;
                    self.hitstop = SLAM_PAUSE;
                }
                Ok(())
            }
            2 => {
                self.advance_until_mark(world)?;
                self.move_in_air();
                if self.velocity.1 <= 0 && self.touches_ground() {
                    self.next_own_part();
                    self.land_with_sound(world);
                }
                Ok(())
            }
            _ => {
                self.advance_pose(world.program)?;
                if self.animation_ended() { self.end_revised(world, opponent) } else { Ok(()) }
            }
        }
    }
}
