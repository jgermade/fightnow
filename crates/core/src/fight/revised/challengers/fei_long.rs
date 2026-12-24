//! Fei Long.

use super::{KICK, PUNCH, THROW_DAMAGE, motion};
use crate::{
    DataError,
    fight::{
        Effect, Fighter, Special, World,
        hurt::Toss,
        input,
        motion::{Motion, Readiness, Shape},
        revised::moves::Leap,
    },
    rng::Rng,
    rom::Program,
    sound::orders,
};

pub(super) const MOTIONS: [Shape; 2] = [
    motion(Special::RekkaKen, &[4, 6, 2], input::PUNCHES, 0x8_00DA),
    motion(Special::FlameKick, &[1, 4, 5], input::KICKS, 0x8_0242),
];
/// The same as the first one, for the punches that follow.
const NEXT_MOTION: Shape = motion(Special::RekkaKen, &[4, 6, 2], input::PUNCHES, 0x8_0BAA);

/// Variants of the kicks that move him.
pub(super) const HOP: u8 = 7;
const HOP_LEAP: Leap = [0, 0, 0x300, 0x38];
const HOP_STEP: i16 = 8;
const KICKS_LEAP: Leap = [0x400, 0x18, 0x200, 0x44];
/// Mark of the poses of a throw that is only heard.
const SHOUT_MARK: u8 = 0x21;

/// Steps for the button after the last direction.
const BUTTON_WAIT: u8 = 12;

const REKKA_SHOUT: u16 = 0x9E;
const LAST_REKKA_SHOUT: u16 = 0x9F;
const REKKA: u16 = 0x52;
/// Speed of each punch, and what it loses. The three are the same.
const REKKA_SPEEDS: [(i16, i16); 3] = [(0x380, 0x18), (0x500, 0x20), (0x700, 0x30)];
/// The original looks for those of the computer in the wrong places of its lists, and so are its distances
/// (`0x8B9E6`).
const COMPUTER_REKKA_SPEEDS: [(i16, i16); 3] = [(0x380, 0x18), (0x380, 0x18), (0x680, 0x2C)];
const COMPUTER_REKKA_REACH: [[u16; 4]; 3] = [[16, 20, 12, 0], [12, 0, 16, 20], [16, 20, 12, 0]];
/// How far he goes until each of the parts of a punch, by strength: for the first two and the third.
const REKKA_REACH: [[[u16; 4]; 2]; 3] = [
    [[16, 20, 12, 0], [16, 16, 16, 12]],
    [[22, 26, 12, 0], [22, 22, 22, 22]],
    [[32, 40, 16, 0], [24, 24, 32, 32]],
];
const REKKA_ENDS: [u8; 3] = [4, 5, 6];
/// Steps that a punch that came early waits.
const EARLY: u8 = 10;
/// The clouds of dust, in turns.
const CLOUDS: [u8; 2] = [4, 3];
const DUST_WAIT: u8 = 5;

const FLAME_SHOUT: u16 = 0xA0;
const FLAME: u16 = 0x50;
const FLAMES: [Leap; 3] =
    [[0, 0, 0x500, 0x58], [0x320, 0x80, 0x680, 0x58], [0x5E0, 0x80, 0x800, 0x58]];

/// The punches in a row.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Fists {
    motion: Motion,
    phase: NextFist,
    /// Another one will follow, and its strength.
    follows: bool,
    strength: u8,
    /// How many have been done.
    done: u8,
    /// Pixels gone in this part.
    gone: u16,
}

/// What the button for the next punch waits for, once the stick has done its movement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum NextFist {
    #[default]
    Motion,
    /// The button came at the same time as the last direction, and can come again.
    Again,
    Done,
}

/// Follows a movement of the stick of Fei Long, which does not end when the button is too early.
/// Returns the button that ends it.
fn follow_strict(
    program: &Program,
    motion: &mut Motion,
    shape: &Shape,
    (mirrored, button): (u16, u16),
    rng: &mut Rng,
) -> Result<Option<u8>, DataError> {
    let last = shape.directions.len() as u8;
    if motion.done > 0 {
        motion.wait = motion.wait.wrapping_sub(1);
        if motion.wait == 0 {
            motion.done = 0;
            return Ok(None);
        }
    }
    if shape.directions.get(usize::from(motion.done)).is_some_and(|&next| next != mirrored) {
        return Ok(None);
    }
    if motion.done + 1 < last {
        let address = program.at(shape.waits) + u32::from(rng.next() % 32);
        let wait = program.u8(address).ok_or(DataError { address })?;
        *motion = Motion { done: motion.done + 1, wait };
        return Ok(None);
    }
    if button == 0 {
        if motion.done < last {
            *motion = Motion { done: last, wait: BUTTON_WAIT };
        }
        return Ok(None);
    }
    let strength = input::strength(button);
    Ok((2 * strength <= motion.wait).then_some(strength))
}

impl Fighter {
    /// `0x7FF9E`
    pub(super) fn follow_fei_long(&mut self, world: &mut World) -> Result<(), DataError> {
        for (index, shape) in MOTIONS.iter().enumerate() {
            let button = world.pressed_or_released(shape.buttons);
            let input = (world.buttons.mirrored & input::DIRECTIONS, button);
            let motion = &mut self.motions[index];
            let ended = follow_strict(world.program, motion, shape, input, world.rng)?;
            let Some(strength) = ended else { continue };
            match self.readiness(world) {
                Readiness::Free => {
                    self.motions[index] = Motion::default();
                    self.start_challenger_special(shape.special, strength);
                }
                Readiness::Hurt => {
                    let kick = shape.buttons == input::KICKS;
                    let waiting = (shape.special, input::attack(kick, strength));
                    self.waiting_special = self.waiting_special.or(Some(waiting));
                }
                Readiness::Busy => {}
            }
        }
        Ok(())
    }

    /// Looks for the movement of the next punch while he does one (`0x80AB0`).
    pub(super) fn follow_next_fist(&mut self, world: &mut World) -> Result<(), DataError> {
        let button = world.pressed_or_released(input::PUNCHES);
        let stick = world.buttons.mirrored & input::DIRECTIONS;
        let fists = &mut self.revised.own.fists;
        if fists.phase == NextFist::Done {
            fists.motion.wait -= 1;
            if fists.motion.wait == 0 {
                (fists.phase, fists.follows) = (NextFist::Motion, false);
                fists.motion = Motion::default();
            }
            return Ok(());
        }
        let last = NEXT_MOTION.directions.len() as u8;
        let was_waiting = fists.motion.done == last;
        let ended = follow_strict(
            world.program,
            &mut fists.motion,
            &NEXT_MOTION,
            (stick, button),
            world.rng,
        )?;
        if fists.motion.done == 0 {
            fists.phase = NextFist::Motion;
        }
        let Some(strength) = ended else { return Ok(()) };
        (fists.follows, fists.strength) = (true, strength);
        fists.motion = Motion { done: last, wait: EARLY };
        fists.phase = if was_waiting { NextFist::Done } else { NextFist::Again };
        Ok(())
    }

    /// Starts a punch. The first of them comes after a pose.
    fn throw_fist(&mut self) {
        let own = &mut self.revised.own;
        (own.step, own.fists.gone) = (0, 0);
        let speeds = if self.cpu.plays { &COMPUTER_REKKA_SPEEDS } else { &REKKA_SPEEDS };
        let (speed, brake) = speeds[usize::from(own.strength)];
        self.velocity.0 = self.towards(speed);
        self.deceleration.0 = self.towards(brake);
    }

    fn move_with_fist(&mut self) {
        let before = self.pixel_x();
        self.move_in_air();
        let gone = self.towards(self.pixel_x() - before);
        let fists = &mut self.revised.own.fists;
        fists.gone = fists.gone.wrapping_add(gone as u16);
    }

    /// `0x80BCA`
    pub(super) fn advance_rekka(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                (self.velocity.1, self.deceleration.1) = (0, 0);
                self.revised.own.is_other_dust = false;
                self.revised.own.dust = DUST_WAIT;
                self.say(world, orders::OWN | REKKA_SHOUT);
                return self.show_entry(program, REKKA, self.revised.own.strength).map(drop);
            }
            1 => {
                if self.pose.flags >> 8 == 0 {
                    self.next_own_part();
                    self.throw_fist();
                    return Ok(());
                }
                return self.advance_pose(program);
            }
            _ => {}
        }
        let own = self.revised.own;
        let is_last = own.fists.done == 2;
        let strength = usize::from(own.strength);
        let reach = if self.cpu.plays {
            COMPUTER_REKKA_REACH[strength]
        } else {
            REKKA_REACH[strength][usize::from(is_last)]
        };
        let step = own.step;
        match step {
            0 | 1 => {
                self.move_with_fist();
                if self.revised.own.fists.gone >= reach[usize::from(step)] {
                    self.revised.own.step += 1;
                    self.revised.own.fists.gone = 0;
                    self.timer = 1;
                    self.advance_pose(program)?;
                }
            }
            2 if !is_last && world.outcome.is_none() && self.has_next_fist() => {
                return self.throw_next_fist(world);
            }
            2 => {
                self.move_with_fist();
                if self.revised.own.fists.gone >= reach[2] {
                    self.revised.own.step += 1;
                    if !is_last {
                        return Ok(());
                    }
                    // As the first two parts do.
                    self.revised.own.fists.gone = 0;
                    self.timer = 1;
                    self.advance_pose(program)?;
                }
            }
            3 if is_last => {
                self.move_with_fist();
                if self.revised.own.fists.gone >= reach[3] {
                    self.revised.own.step += 1;
                    self.revised.own.timer = REKKA_ENDS[usize::from(own.strength)];
                    self.timer = 1;
                    return self.advance_pose(program);
                }
            }
            3 => {
                let follows = own.fists.follows && world.outcome.is_none();
                if self.pose_mark() == 0 && follows && !self.cpu.plays {
                    return self.throw_next_fist(world);
                }
                return self.end_own(world, opponent);
            }
            _ => {
                if self.pose_mark() != 0 {
                    self.forget_mark();
                    self.revised.own.timer -= 1;
                    if self.revised.own.timer == 0 {
                        return self.end_revised(world, opponent);
                    }
                }
                return self.advance_pose(program);
            }
        }
        if self.loses_floor() {
            return self.drop_down(world);
        }
        self.raise_dust_with_fist(world);
        Ok(())
    }

    /// The computer decides all of them when it starts (`0x8B7FC`).
    fn has_next_fist(&mut self) -> bool {
        let (steps, combination) = self.cpu.asked_punches();
        let fists = &mut self.revised.own.fists;
        if self.cpu.plays {
            let (needs, strength) = match fists.done {
                0 => (1, combination >> 4),
                _ => (3, combination & 0xF),
            };
            fists.follows = steps & needs == needs;
            fists.strength = if strength < 3 { strength } else { 0 };
        }
        fists.follows
    }

    fn throw_next_fist(&mut self, world: &mut World) -> Result<(), DataError> {
        let own = &mut self.revised.own;
        own.phase += 1;
        own.strength = own.fists.strength;
        own.fists.follows = false;
        (own.fists.phase, own.fists.motion.done) = (NextFist::Motion, 0);
        own.fists.done += 1;
        let variant = 3 * own.fists.done + own.strength;
        let own_done = self.revised.own.fists.done;
        self.throw_fist();
        let shout = if own_done == 1 { REKKA_SHOUT } else { LAST_REKKA_SHOUT };
        self.say(world, orders::OWN | shout);
        self.show_entry(world.program, REKKA, variant).map(drop)
    }

    fn raise_dust_with_fist(&mut self, world: &mut World) {
        if self.revised.own.dust > 0 {
            self.revised.own.dust -= 1;
            return;
        }
        self.revised.own.dust = DUST_WAIT;
        let cloud = CLOUDS[usize::from(self.revised.own.is_other_dust)];
        self.revised.own.is_other_dust ^= true;
        let at = (self.pixel_x(), self.pixel_y());
        world.effects.push(Effect::special_dust(cloud, self.player.into(), at, self.faces_right));
    }

    /// `0x80EDE`
    pub(super) fn advance_flame_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.revised.own.strength;
        let burns = world.clock.wrapping_add(self.player).is_multiple_of(4);
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.take_leap(FLAMES[usize::from(strength)]);
                self.say(world, orders::OWN | FLAME_SHOUT);
                self.show_entry(program, FLAME, strength).map(drop)
            }
            1 | 2 => {
                self.advance_pose(program)?;
                if burns {
                    world.effects.push(Effect::flame(self));
                }
                if self.revised.own.phase == 1 {
                    if self.pose_mark() != 0 {
                        self.next_own_part();
                        self.forget_mark();
                        self.airborne = true;
                    }
                    return Ok(());
                }
                if self.velocity.1 <= 0 && self.pose_mark() != 0 {
                    self.next_own_part();
                    self.move_in_air();
                    // The computer always shows the first one.
                    let variant = 3 + if self.cpu.plays { 0 } else { strength };
                    return self.show_entry(program, FLAME, variant).map(drop);
                }
                if self.towards(self.velocity.0) <= 0 {
                    (self.velocity.0, self.deceleration.0) = (0, 0);
                }
                self.move_in_air();
                Ok(())
            }
            3 => {
                self.advance_until_mark(world)?;
                self.move_in_air();
                if self.touches_ground() {
                    self.next_own_part();
                    self.land_with_sound(world);
                }
                Ok(())
            }
            _ => self.end_own(world, opponent),
        }
    }

    /// `0x80944` and `0x809C6`
    pub(super) fn throw_as_fei_long(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.turn_with_opponent(world, true);
                let action = if self.kick { KICK } else { PUNCH };
                self.show_entry(world.program, action, self.variant).map(drop)
            }
            1 if self.kick => {
                self.advance_pose(world.program)?;
                if self.pose_mark() != 0 {
                    self.next_own_part();
                    self.forget_mark();
                    self.say(world, orders::THROW);
                }
                self.stay_with_opponent(world, opponent)
            }
            1 => {
                self.advance_pose(world.program)?;
                match self.pose_mark() {
                    0 => Ok(()),
                    0x80.. => {
                        self.next_own_part();
                        self.toss(world, opponent)
                    }
                    SHOUT_MARK => {
                        self.forget_mark();
                        self.say(world, orders::THROW);
                        Ok(())
                    }
                    _ => {
                        self.stay_with_opponent(world, opponent)?;
                        self.set_pixel_y(Self::GROUND);
                        Ok(())
                    }
                }
            }
            2 if self.kick => {
                self.set_pixel_y(Self::GROUND);
                if self.pose_mark() == 0 {
                    return self.advance_pose(world.program);
                }
                self.next_own_part();
                self.toss(world, opponent)
            }
            _ if self.pose.flags >> 8 != 0 => self.end_revised(world, opponent),
            _ => self.advance_pose(world.program),
        }
    }

    fn toss(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.release(world, opponent, self.faces_right, THROW_DAMAGE, Toss::Normal)
    }

    /// The medium kick with the stick to a side (`0x807AC`).
    pub(super) fn hop_with_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 => {
                self.next_own_part();
                self.show_entry(program, KICK, self.variant).map(drop)
            }
            1 => {
                if self.pose_mark() != 0 {
                    self.next_own_part();
                    self.jump_with(HOP_LEAP);
                    self.forget_mark();
                    self.say(world, orders::SWING + 1);
                }
                self.advance_pose(program)
            }
            2 => {
                self.move_in_air();
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.next_own_part();
                    self.y += i32::from(HOP_STEP) << 16;
                }
                Ok(())
            }
            3 => {
                self.move_in_air();
                if self.lands_on_floor() {
                    (self.velocity.1, self.deceleration.1) = (0, 0);
                    self.land_with_sound(world);
                    return self.next_own_pose(world);
                }
                Ok(())
            }
            _ => self.end_own(world, opponent),
        }
    }

    /// The marks of the poses are steps ahead.
    fn walk_with_pose(&mut self) {
        self.move_pixels(self.towards(self.pose.flags as i16));
    }

    /// The strong kick with the stick ahead (`0x8085A`).
    pub(super) fn walk_with_kicks(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.revised.own.phase {
            0 | 1 => {
                if self.revised.own.phase == 0 {
                    self.next_own_part();
                    self.show_entry(program, KICK, self.variant)?;
                }
                self.advance_pose(program)?;
                if self.pose.flags >> 8 != 0 {
                    self.next_own_part();
                    self.jump_with(KICKS_LEAP);
                    self.pose.flags &= 0xFF;
                } else {
                    self.walk_with_pose();
                    self.pose.flags = 0;
                }
                Ok(())
            }
            2 => {
                if self.pose.flags >> 8 == 0 {
                    self.advance_pose(program)?;
                }
                self.move_in_air();
                if self.lands_on_floor() {
                    self.airborne = false;
                    self.pose.flags &= 0xFF;
                    self.stop_moving();
                    self.say(world, orders::SWING + 2);
                    return self.next_own_pose(world);
                }
                Ok(())
            }
            _ => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    return self.end_revised(world, opponent);
                }
                self.walk_with_pose();
                self.forget_mark();
                Ok(())
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Follows the punches, whose steps to do each direction are always 5.
    fn follow(steps: &[(u16, u16)]) -> (Motion, Option<u8>) {
        let program = Program::super_game(vec![5; 0x8_1000]);
        let (mut motion, mut ended) = (Motion::default(), None);
        for &step in steps {
            let mut rng = Rng::POWER_ON;
            ended = follow_strict(&program, &mut motion, &NEXT_MOTION, step, &mut rng).unwrap();
        }
        (motion, ended)
    }

    #[test]
    fn the_button_counts_with_the_last_direction_or_later() {
        assert_eq!(follow(&[(4, 0), (6, 0), (2, 0x10)]).1, Some(0));
        assert_eq!(follow(&[(4, 0), (6, 0), (2, 0), (2, 0x40)]).1, Some(2));
        // The button of before is not enough, nor another direction.
        assert_eq!(follow(&[(4, 0), (6, 0x10), (2, 0)]), (Motion { done: 3, wait: 12 }, None));
        assert_eq!(follow(&[(4, 0), (6, 0), (4, 0x10)]).1, None);
    }

    #[test]
    fn a_strong_button_has_to_come_sooner() {
        let late = [(4, 0), (6, 0), (2, 0x40)];
        let steps = |waits: usize, button| {
            let mut steps = vec![(4, 0), (6, 0), (2, 0)];
            steps.extend(vec![(2, 0); waits]);
            steps.push((2, button));
            follow(&steps).1
        };
        assert_eq!(follow(&late).1, Some(2));
        assert_eq!([steps(7, 0x40), steps(8, 0x40), steps(8, 0x10)], [Some(2), None, Some(0)]);
        assert_eq!(steps(11, 0x10), None);
    }

    #[test]
    fn a_direction_that_takes_too_long_starts_again() {
        let mut steps = vec![(4, 0); 6];
        assert_eq!(follow(&steps).0.done, 0);
        steps.truncate(5);
        assert_eq!(follow(&steps).0, Motion { done: 1, wait: 1 });
    }
}
