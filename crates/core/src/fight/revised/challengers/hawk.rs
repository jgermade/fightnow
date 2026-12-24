//! T. Hawk.

use super::{KICK, PUNCH, THROW_DAMAGE, motion};
use crate::{
    DataError,
    fight::{
        Effect, Fighter, Special, World,
        effects::HIT_STRONG,
        hurt::Toss,
        input,
        motion::{Readiness, Shape},
        revised::{blows::throw_area, moves::Leap},
    },
    sound::orders,
};

pub(super) const SPIRE_MOTION: [Shape; 1] =
    [motion(Special::CondorSpire, &[2, 4, 6], input::PUNCHES, 0x7_F0A0)];
/// Variant of the only throw that lets the opponent go at once.
pub(super) const THROW: u8 = 6;

const HAMMER_AREA: u8 = 3;
/// Steps after the turn of the stick in which each button counts, and all of them.
const TURN_LEFT: [u8; 3] = [u8::MAX, 10, 8];
const TURN_STEPS: u8 = 14;
/// Height from which he can dive.
const DIVE_HEIGHT: i16 = 0x38;

/// How he squeezes the head of the opponent: with a punch and with a kick.
const SQUEEZE_STEPS: u16 = 0x78;
const SQUEEZE_EFFORT: i16 = 0x0C;
const SQUEEZE_DAMAGE: [u8; 2] = [7, 10];
const SQUEEZE_PLACES: [(i16, i16); 2] = [(-0x1B, 0x7A), (-0x36, 0x4C)];
const SQUEEZE_SOUND: u16 = 0x4D;
/// Letting go, with a punch.
const LET_GO: u8 = 8;

const SPIRE: u16 = 0x4E;
const SPIRES: [Leap; 3] =
    [[0x580, 0x50, 0x580, 0x50], [0x780, 0x68, 0x680, 0x58], [0xA00, 0x80, 0x800, 0x60]];
const SPIRE_FALL: Leap = [0, 0, -0x180, 0x4C];

const DIVE: u16 = 0x50;
const DIVE_LEAP: Leap = [0xB00, 0, -0x300, 8];
const DIVE_SLOWEST: i16 = -0x40;
const DIVE_ON_FLOOR: Leap = [0x300, 0x20, 0, 0];
const DIVE_REBOUND: Leap = [-0x200, 0, 0x5C0, 0x48];
/// The clouds of dust, in turns.
const CLOUDS: [u8; 2] = [2, 5];
const DUST_WAIT: u8 = 13;
const FIRST_DUST: u8 = 3;

const HAMMER: u16 = 0x52;
const HAMMERS: [Leap; 3] =
    [[0x100, 0, 0x500, 0x28], [0x100, 0, 0x600, 0x28], [0x100, 0, 0x700, 0x28]];
const FLIGHT_SHOUT: u16 = 0x9A;
const HAMMER_SHOUT: u16 = 0x9B;
const HAMMER_SOUND: u16 = 0x59;
const HAMMER_FALLS: [i16; 3] = [0x70, 0x80, 0x90];
const HAMMER_DAMAGE: [u8; 3] = [13, 14, 15];
const HAMMER_REBOUND: Leap = [-0x380, 0, 0x500, 0x48];

impl Fighter {
    /// `0x7EF38`
    pub(super) fn follow_hawk(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let later = self.follow_hammer(world, opponent)?;
        if world.perfect.is_none() {
            self.follow_motions(world, &SPIRE_MOTION, None)?;
        }
        self.waiting_special = later.or(self.waiting_special);
        let buttons = world.buttons;
        let all_at_once = buttons.pressed & input::ATTACKS == input::PUNCHES
            || buttons.released & input::ATTACKS == input::PUNCHES;
        if self.airborne
            && self.pixel_y() >= DIVE_HEIGHT
            && self.velocity.1 >= 0
            && all_at_once
            && self.is_free_in_air(world) == Readiness::Free
        {
            self.start_challenger_special(Special::CondorDive, 0);
        }
        Ok(())
    }

    /// The turn of the stick (`0x7F130`). Returns the move if it has to wait.
    fn follow_hammer(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Option<(Special, u16)>, DataError> {
        let turn = self.zangief.turn_of(false);
        if !turn.follow(world.program, world.buttons.held, world.rng)? {
            return Ok(None);
        }
        let button = world.pressed_or_released(input::PUNCHES);
        let since = turn.wait;
        if button != 0 {
            let counts = |&strength: &u8| {
                since <= TURN_LEFT[usize::from(strength)]
                    && button & input::attack(false, strength) != 0
            };
            let Some(strength) = (0..3).find(counts) else { return Ok(None) };
            match self.readiness(world) {
                Readiness::Free => {
                    if self.start_hammer(world, opponent, strength)? {
                        return Ok(None);
                    }
                }
                ready => {
                    let waits = ready == Readiness::Hurt;
                    let waiting = (Special::StormHammer, input::attack(false, strength));
                    return Ok(waits.then_some(waiting));
                }
            }
        }
        let turn = self.zangief.turn_of(false);
        turn.wait += 1;
        if turn.wait >= TURN_STEPS {
            turn.forget();
        }
        Ok(None)
    }

    /// Only somebody near can be held.
    pub(in crate::fight) fn start_hammer(
        &mut self,
        world: &World,
        opponent: &mut Fighter,
        strength: u8,
    ) -> Result<bool, DataError> {
        let area = throw_area(world.program, self.character.index, HAMMER_AREA)?;
        if !self.grab(opponent, world.program, area, false)? {
            return Ok(false);
        }
        self.zangief.turn_of(false).forget();
        self.start_challenger_special(Special::StormHammer, strength);
        opponent.revised.loose = true;
        Ok(true)
    }

    /// `0x7F946`
    pub(super) fn advance_condor_spire(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.revised.own.strength;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(program, SPIRE, strength)?;
                self.say(world, orders::OWN | FLIGHT_SHOUT);
                // That of the computer goes on in the same step.
                if self.cpu.plays { self.advance_condor_spire(world, opponent) } else { Ok(()) }
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.jump_with(SPIRES[usize::from(strength)]);
                }
                self.advance_pose(program)
            }
            2 if self.has_turned_back() => {
                self.next_own_part();
                self.show_entry(program, SPIRE, 3).map(drop)
            }
            2 => {
                self.move_and_slow();
                self.advance_pose(program)
            }
            3 => {
                self.advance_pose(program)?;
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.take_leap(SPIRE_FALL);
                }
                Ok(())
            }
            4 => {
                self.advance_until_mark(world)?;
                self.move_in_air();
                if self.touches_ground() {
                    self.next_own_part();
                    self.land_with_sound(world);
                    return self.advance_pose(program);
                }
                Ok(())
            }
            _ => self.end_own(world, opponent),
        }
    }

    /// `0x7FAB4`
    pub(super) fn advance_condor_dive(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.revised.own.has_hit = false;
                self.take_leap(DIVE_LEAP);
                self.say(world, orders::OWN | FLIGHT_SHOUT);
                return self.show_entry(program, DIVE, 0).map(drop);
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                }
            }
            2 => {
                self.move_in_air();
                if self.revised.own.has_hit {
                    self.revised.own.phase = 4;
                    self.take_leap(DIVE_REBOUND);
                    return self.show_entry(program, DIVE, 2).map(drop);
                }
                if self.velocity.1 > DIVE_SLOWEST {
                    (self.velocity.1, self.deceleration.1) = (DIVE_SLOWEST, 0);
                }
                self.advance_pose(program)?;
                if self.touches_ground() {
                    self.next_own_part();
                    self.say(world, orders::SLIDE);
                    self.airborne = false;
                    self.take_leap(DIVE_ON_FLOOR);
                    self.revised.own.is_other_dust = false;
                    self.revised.own.dust = FIRST_DUST;
                    return self.show_entry(program, DIVE, 1).map(drop);
                }
                return Ok(());
            }
            3 => {
                self.move_in_air();
                let ended =
                    if self.faces_right { self.velocity.0 < 0 } else { self.velocity.0 >= 0 };
                if ended {
                    return self.end_revised(world, opponent);
                }
                if self.revised.own.dust == 0 {
                    self.revised.own.dust = DUST_WAIT;
                    let cloud = CLOUDS[usize::from(self.revised.own.is_other_dust)];
                    self.revised.own.is_other_dust ^= true;
                    let at = (self.pixel_x(), self.pixel_y());
                    let dust =
                        Effect::special_dust(cloud, self.player.into(), at, self.faces_right);
                    world.effects.push(dust);
                    return Ok(());
                }
                self.revised.own.dust -= 1;
            }
            _ => {
                self.move_in_air();
                if self.lands_on_floor() {
                    return self.finish_on_feet(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// The pose of the hammer, whose marks are heard.
    fn turn_with_hammer(&mut self, world: &mut World) -> Result<(), DataError> {
        self.advance_pose(world.program)?;
        if self.pose.flags & 0x7F00 != 0 {
            self.pose.flags &= 0xFF;
            self.say(world, orders::OWN | HAMMER_SOUND);
        }
        Ok(())
    }

    /// `0x7FC36`
    pub(super) fn advance_storm_hammer(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.revised.own.strength);
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(program, HAMMER, 0).map(drop)
            }
            1 => {
                if self.pose_mark() == 0 {
                    self.next_own_part();
                    self.say(world, orders::OWN | HAMMER_SHOUT);
                    self.jump_with(HAMMERS[strength]);
                }
                self.advance_pose(program)
            }
            2 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.next_own_part();
                    self.revised.own.step = 0;
                    self.take_leap([0, 0, 0, HAMMER_FALLS[strength]]);
                    return Ok(());
                }
                self.turn_with_hammer(world)
            }
            3 => {
                self.move_in_air();
                self.turn_with_hammer(world)?;
                if self.revised.own.step == 0 && self.pose_mark() != 0 {
                    self.revised.own.step = 1;
                    self.show_entry(program, HAMMER, 1)?;
                }
                if self.touches_ground() {
                    self.next_own_part();
                    return self.show_entry(program, HAMMER, 2).map(drop);
                }
                Ok(())
            }
            4 => {
                self.next_own_part();
                let spark = (HIT_STRONG, (-0x26, 0));
                self.slam(world, opponent, HAMMER_DAMAGE[strength], Toss::Highest, spark)?;
                self.take_leap(HAMMER_REBOUND);
                self.pose.flags = 0;
                Ok(())
            }
            5 | 6 => {
                if self.revised.own.phase == 5 {
                    self.next_own_part();
                    opponent.revised.loose = false;
                    self.show_entry(program, HAMMER, 3)?;
                }
                self.advance_until_mark(world)?;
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

    /// `0x7F78A`
    pub(super) fn throw_as_hawk(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.kick {
            return self.squeeze_as_hawk(world, opponent);
        }
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.turn_with_opponent(world, true);
                self.show_entry(world.program, PUNCH, self.variant).map(drop)
            }
            1 if self.pose_mark() != 0 => {
                self.next_own_part();
                self.say(world, orders::THROW);
                self.release(world, opponent, self.faces_right, THROW_DAMAGE, Toss::Normal)
            }
            1 => self.advance_pose(world.program),
            _ if self.pose.flags >> 8 != 0 => self.end_revised(world, opponent),
            _ => self.advance_pose(world.program),
        }
    }

    /// `0x7F7F2`
    pub(super) fn squeeze_as_hawk(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(program, if self.kick { KICK } else { PUNCH }, self.variant)?;
                self.start_hold_for(world, SQUEEZE_EFFORT, SQUEEZE_STEPS)?;
            }
            1 => {}
            2 if self.pose_mark() != 0 => {
                self.next_own_part();
                self.drop_held(world, opponent);
                return Ok(());
            }
            2 => return self.advance_pose(program),
            _ => return self.end_own(world, opponent),
        }
        if !self.keeps_holding(world, opponent)? {
            if self.kick {
                self.drop_held(world, opponent);
                return self.end_revised(world, opponent);
            }
            self.next_own_part();
            return self.show_entry(program, PUNCH, LET_GO).map(drop);
        }
        if self.pose_mark() != 0 {
            self.forget_mark();
            let (x, y) = SQUEEZE_PLACES[usize::from(self.kick)];
            let spark = (HIT_STRONG, (self.mirrored(x), y), SQUEEZE_SOUND);
            if self.hurt_held(world, opponent, spark, SQUEEZE_DAMAGE)? {
                return self.end_revised(world, opponent);
            }
        }
        self.advance_pose(program)
    }
}
