//! Dee Jay.

use super::{CROUCHING_KICK, KICK, PUNCH, THROW_DAMAGE};
use crate::{
    DataError,
    fight::{
        Fighter, Special, World,
        hurt::Toss,
        input,
        projectile::Shot,
        revised::moves::{Leap, WindowedMove, away},
    },
    rom::Table,
    sound::orders,
};

const KICKS: WindowedMove = charge(0, input::KICKS, 0x8_12FE, Special::DreadKicks);
const UPPER: WindowedMove = charge(1, input::PUNCHES, 0x8_1460, Special::MachineGun);
const MAX_OUT: WindowedMove = charge(2, input::PUNCHES, 0x8_15CA, Special::MaxOut);

const fn charge(slot: usize, buttons: u16, waits: u32, kind: Special) -> WindowedMove {
    WindowedMove {
        slot,
        steps: 60,
        buttons,
        waits: Table::encrypted(waits),
        kind,
        waits_for_it: true,
        restarts: false,
    }
}

/// Which of the [charges](Fighter::charges) a move forgets when it starts.
pub(super) fn charge_of(kind: Special) -> Option<usize> {
    [&KICKS, &UPPER, &MAX_OUT].iter().find(|one| one.kind == kind).map(|one| one.slot)
}

const DREAD: u16 = 0x50;
const FIRST_KICKS: [Leap; 3] =
    [[0x500, 0x12, 0x400, 0xA0], [0x400, 0x10, 0x300, 0xA0], [0x600, 0x10, 0x300, 0xA0]];
const SECOND_KICKS: [Leap; 3] =
    [[0x300, 0x10, 0x300, 0xA0], [0x400, 0x10, 0x300, 0xA0], [0x400, 0x10, 0x300, 0xA0]];

const GUN: u16 = 0x4E;
/// Presses that make each part stronger, steps that they can take, and how many times each part is
/// repeated without them.
const PRESSES: u8 = 5;
const PRESS_STEPS: u8 = 10;
const REPEATS: u8 = 2;
const PARTS: u8 = 3;
/// The last punch, which starts in one of its poses.
const LAST_PUNCH: u8 = 12;

const MAX_OUT_ACTION: u16 = 0x52;
const MAX_OUT_STEPS: u8 = 37;
const KICKS_SHOUT: u16 = 0x1BC;
const KICK_SHOUT: u16 = 0x1BE;
const GUN_SHOUT: u16 = 0x1B8;
const LAST_SHOUT: u16 = 0x1BA;
const MAX_OUT_SHOUT: u16 = 0x1C2;
const THROW_SHOUT: u16 = 0x1B2;
const SLIDE: (i16, i16) = (0x700, 0x80);
/// Part of that of the computer.
const SHOWS_SLIDE: u8 = 3;

/// The punches of the machine gun.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Upper {
    presses: u8,
    /// Steps left for the next press.
    left: u8,
    repeats: u8,
    part: u8,
    /// The next part will be a stronger one.
    grows: bool,
}

impl Fighter {
    /// `0x81256`
    pub(super) fn follow_dee_jay(&mut self, world: &mut World) -> Result<(), DataError> {
        self.follow_window(world, away(world), &KICKS)?;
        let down = world.buttons.held & input::DOWN != 0;
        let up = world.buttons.mirrored & input::UP != 0;
        self.follow_window(world, (down, up), &UPPER)?;
        self.follow_window(world, away(world), &MAX_OUT)
    }

    /// `0x81DDE`
    pub(super) fn advance_dread_kicks(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.revised.own.strength;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.jump_with(FIRST_KICKS[usize::from(strength)]);
                if strength > 0 {
                    self.say(world, orders::OWN | KICKS_SHOUT);
                }
                return self.show_entry(program, DREAD, strength).map(drop);
            }
            phase @ (1 | 3) => {
                self.move_in_air();
                if self.lands_on_floor() {
                    self.revised.own.phase = if phase == 1 { 2 } else { 5 };
                    self.say(world, orders::OWN | KICK_SHOUT);
                    self.airborne = false;
                    self.timer = 1;
                } else if self.pose_mark() >= 0x80 {
                    return Ok(());
                }
                return self.advance_pose(program);
            }
            2 if strength > 0 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.next_own_part();
                    self.jump_with(SECOND_KICKS[usize::from(strength)]);
                }
                return Ok(());
            }
            2 => self.revised.own.phase = 4,
            _ => {}
        }
        self.advance_pose(program)?;
        if !self.animation_ended() {
            return Ok(());
        } else if self.revised.own.phase == 4 {
            self.next_own_part();
            let down = world.buttons.mirrored & input::DOWN != 0;
            return self.show_entry(program, DREAD, 3 + u8::from(down)).map(drop);
        }
        self.end_revised(world, opponent)
    }

    /// `0x81F80`
    pub(super) fn advance_machine_gun(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.revised.own.upper =
                    Upper { left: PRESS_STEPS, repeats: REPEATS, ..Upper::default() };
                return self.show_entry(program, GUN, self.revised.own.strength).map(drop);
            }
            1 => {}
            _ => return self.end_own(world, opponent),
        }
        if world.outcome.is_some() {
            return self.throw_last_punch(world);
        }
        if self.loses_floor() {
            return self.drop_down(world);
        }
        let upper = &mut self.revised.own.upper;
        if !upper.grows && upper.left > 0 {
            upper.left -= 1;
            if world.buttons.pressed & input::PUNCHES != 0 {
                upper.presses += 1;
                upper.grows = upper.presses == PRESSES;
                upper.left = PRESS_STEPS;
            }
        }
        self.advance_pose(program)?;
        if !self.animation_ended() {
            return Ok(());
        }
        self.say(world, orders::OWN | GUN_SHOUT);
        let upper = &mut self.revised.own.upper;
        upper.repeats -= 1;
        if upper.repeats > 0 {
            return Ok(());
        }
        if upper.grows {
            let part = upper.part + 1;
            if part == PARTS {
                return self.throw_last_punch(world);
            }
            *upper = Upper { left: PRESS_STEPS, repeats: REPEATS, part, ..Upper::default() };
            return self.show_entry(program, GUN, 4 * part + self.revised.own.strength).map(drop);
        } else if upper.left == 0 {
            return self.throw_last_punch(world);
        }
        upper.repeats = 1;
        Ok(())
    }

    /// It starts in the pose that goes on with this one.
    fn throw_last_punch(&mut self, world: &mut World) -> Result<(), DataError> {
        self.next_own_part();
        self.say(world, orders::OWN | LAST_SHOUT);
        let pose = u32::from(self.pose_mark()) / 2;
        self.show_entry_from(world.program, GUN, LAST_PUNCH, pose * crate::animation::POSE_SIZE)
    }

    /// `0x82116`
    pub(super) fn advance_max_out(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 | 1 => {
                if self.revised.own.phase == 0 {
                    self.next_own_part();
                    self.show_entry(program, MAX_OUT_ACTION, 0)?;
                    self.say(world, orders::OWN | orders::ASIDE | MAX_OUT_SHOUT);
                }
                self.advance_pose(program)?;
                if self.pose_mark() == 0 {
                    return Ok(());
                }
                self.next_own_part();
                world.projectiles.shoot(self, Shot::MaxOut, self.revised.own.strength);
                self.say(world, orders::FIREBALL);
                self.revised.own.timer = MAX_OUT_STEPS;
            }
            _ => {
                self.revised.own.timer -= 1;
                if self.revised.own.timer == 0 {
                    return self.end_revised(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// The strong low kick (`0x81B2E`).
    pub(super) fn slide_as_dee_jay(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 if self.cpu.plays => {
                // The computer only makes the sound, and shows it in the next step.
                self.say(world, orders::SLIDE);
                self.revised.own.phase = SHOWS_SLIDE;
                Ok(())
            }
            0 | SHOWS_SLIDE => {
                self.revised.own.phase = 1;
                if !self.cpu.plays {
                    self.say(world, orders::SLIDE);
                }
                let (speed, brake) = SLIDE;
                self.velocity.0 = self.towards(speed);
                self.deceleration.0 = self.towards(brake);
                self.show_entry(program, CROUCHING_KICK, self.variant).map(drop)
            }
            1 => {
                self.velocity.0 -= self.deceleration.0;
                if self.has_turned_back() {
                    self.velocity.0 = 0;
                }
                self.x += i32::from(self.velocity.0) << 8;
                if self.loses_floor() {
                    self.drop_down(world)
                } else if self.velocity.0 == 0 {
                    self.next_own_pose(world)
                } else {
                    self.advance_until_mark(world)
                }
            }
            _ if self.animation_ended() => self.stay_down(world, opponent),
            _ => self.advance_pose(program),
        }
    }

    /// `0x81C74` and `0x81CE6`
    pub(super) fn throw_as_dee_jay(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let starts = self.revised.own.phase == 0;
        if starts {
            self.next_own_part();
            self.turn_with_opponent(world, false);
            let action = if self.kick { KICK } else { PUNCH };
            self.show_entry(program, action, self.variant)?;
            if !self.kick || self.cpu.plays {
                return Ok(());
            }
        }
        match self.revised.own.phase {
            1 if self.kick => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    return self.stay_with_opponent(world, opponent);
                }
                self.next_own_part();
                self.set_pixel_y(Self::GROUND);
                self.say(world, orders::OWN | THROW_SHOUT);
                Ok(())
            }
            1 | 2 if self.kick || self.revised.own.phase == 1 => {
                if self.pose_mark() == 0 {
                    return self.advance_pose(program);
                }
                self.next_own_part();
                if !self.kick {
                    self.say(world, orders::OWN | THROW_SHOUT);
                }
                self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)
            }
            _ => {
                if self.animation_ended() && !self.kick {
                    self.faces_right = !self.faces_right;
                }
                self.end_own(world, opponent)
            }
        }
    }
}
