//! The four characters that *Super Street Fighter II* added. Here is what they share: starting a
//! special move, and which routine advances each attack.

mod cammy;
mod dee_jay;
mod fei_long;
mod hawk;

use super::moves::Leap;
use crate::{
    DataError,
    fight::{
        AirThrowPhase, Attack, Fighter, Special, SpecialPhase, State, World, attack::holds,
        effects::HIT_STRONG, fighter::Style, hurt::Toss, input, motion::Shape,
    },
    rom::Table,
    sound::orders,
};

const THROW_DAMAGE: u8 = 0x0B;
/// Offsets of their actions.
const PUNCH: u16 = 0x42;
const KICK: u16 = 0x44;
const CROUCHING_KICK: u16 = 0x48;
const AIR_PUNCH: u16 = 0x4A;
const AIR_KICK: u16 = 0x4C;
const MARACAS: (u16, u16) = (0x1B5, 0x1B7);
const DEE_JAY_SPEAKS: u16 = 0x1FD;
const VICTORY: u16 = 0x40;
/// Poses after winning one and two rounds: which of 16 random numbers choose the second one.
const SECOND_POSE: [u16; 2] = [0x1044, 0xEFBB];
const SECOND_POSE_IN_BONUS: u16 = 0xAAAA;

/// What the original keeps for these moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::fight) struct Own {
    /// Part of the attack or of the special move, and part of that part.
    phase: u8,
    step: u8,
    /// Strength of the special move.
    strength: u8,
    timer: u8,
    /// It has hit, or it has been guarded.
    has_hit: bool,
    /// Steps until the next cloud of dust.
    dust: u8,
    /// Which one of the two that he raises in turns.
    is_other_dust: bool,
    /// The weak attacks of Fei Long do not say how they repeat when he crouches, so what he did
    /// standing stays.
    pub(super) last_far: (u16, u8),
    fists: fei_long::Fists,
    upper: dee_jay::Upper,
}

impl Style {
    /// One of the four that came with *Super Street Fighter II*.
    pub(in crate::fight) fn is_challenger(self) -> bool {
        matches!(self, Self::Cammy | Self::Hawk | Self::FeiLong | Self::DeeJay)
    }
}

/// The movements of the stick of who has them only of this kind.
pub(super) fn motions(style: Style) -> Option<&'static [Shape]> {
    match style {
        Style::Cammy => Some(&cammy::MOTIONS),
        Style::Hawk => Some(&hawk::SPIRE_MOTION),
        Style::FeiLong => Some(&fei_long::MOTIONS),
        _ => None,
    }
}

const fn motion(special: Special, directions: &'static [u16], buttons: u16, waits: u32) -> Shape {
    Shape { special, directions, buttons, waits: Table::encrypted(waits), fixed_end: true }
}

impl Fighter {
    /// Follows the stick and the buttons (`0x7D9D2`, `0x7EF38`, `0x7FF9E` and `0x81256`).
    pub(in crate::fight) fn follow_challenger(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.character.style {
            Style::Cammy => self.follow_motions(world, &cammy::MOTIONS, None),
            Style::Hawk => self.follow_hawk(world, opponent),
            Style::FeiLong => self.follow_fei_long(world),
            _ => self.follow_dee_jay(world),
        }
    }

    pub(in crate::fight) fn start_challenger_special(&mut self, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.attacking = true;
        self.count_attack();
        self.count_special();
        self.revised.own = Own { strength, last_far: self.revised.own.last_far, ..Own::default() };
        if let Some(slot) = dee_jay::charge_of(kind) {
            self.charges[slot] = Default::default();
        }
    }

    /// Advances a special move (`0x7E8CA`, `0x7F91C`, `0x80AA0` and `0x81DC0`).
    pub(in crate::fight) fn advance_challenger_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
    ) -> Result<(), DataError> {
        self.state = State::Special { kind, phase: SpecialPhase::Prepare };
        if kind == Special::RekkaKen {
            self.follow_next_fist(world)?;
        } else if kind == Special::MachineGun && self.health == self.settled_health && !self.blocked
        {
            // Hitting does not stop him.
            self.hitstop = 0;
        }
        if self.hitstop > 0 && kind != Special::MachineGun {
            self.hitstop -= 1;
            self.revised.own.has_hit |= self.hitstop > 0;
            return Ok(());
        }
        match kind {
            Special::CannonSpike => self.advance_cannon_spike(world, opponent),
            Special::CannonDrill => self.advance_cannon_drill(world, opponent),
            Special::SpinKnuckle => self.advance_spin_knuckle(world, opponent),
            Special::CondorSpire => self.advance_condor_spire(world, opponent),
            Special::CondorDive => self.advance_condor_dive(world, opponent),
            Special::StormHammer => self.advance_storm_hammer(world, opponent),
            Special::RekkaKen => self.advance_rekka(world, opponent),
            Special::FlameKick => self.advance_flame_kick(world, opponent),
            Special::DreadKicks => self.advance_dread_kicks(world, opponent),
            Special::MachineGun => self.advance_machine_gun(world, opponent),
            _ => self.advance_max_out(world, opponent),
        }
    }

    /// Whether the attack that has just been chosen has a routine for itself.
    pub(super) fn has_own_routine(&self, kind: Attack) -> bool {
        match (kind, self.character.style) {
            (Attack::Throw(_) | Attack::AirThrow(_), _) => true,
            (Attack::Standing, Style::FeiLong) => self.kick && self.variant >= fei_long::HOP,
            (Attack::Crouching, Style::DeeJay) => self.kick && self.strength == 2,
            _ => false,
        }
    }

    pub(super) fn advance_challenger_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind, started: true };
        if !started {
            (self.revised.own.phase, self.revised.own.step) = (0, 0);
        }
        let kick = self.kick;
        match (self.character.style, kind) {
            (Style::Cammy, Attack::AirThrow(_)) if kick => self.drop_from_neck(world, opponent),
            (Style::Cammy, Attack::AirThrow(_)) => self.throw_from_air_as_cammy(world, opponent),
            (Style::Cammy, _) if kick => self.throw_with_legs(world, opponent),
            (Style::Cammy, _) => self.throw_over_shoulder(world, opponent),
            (Style::Hawk, _) if self.variant == hawk::THROW => self.throw_as_hawk(world, opponent),
            (Style::Hawk, _) => self.squeeze_as_hawk(world, opponent),
            (Style::FeiLong, Attack::Throw(_)) => self.throw_as_fei_long(world, opponent),
            (Style::FeiLong, _) if self.variant == fei_long::HOP => {
                self.hop_with_kick(world, opponent)
            }
            (Style::FeiLong, _) => self.walk_with_kicks(world, opponent),
            (_, Attack::Crouching) => self.slide_as_dee_jay(world, opponent),
            _ => self.throw_as_dee_jay(world, opponent),
        }
    }

    /// Chooses the pose for celebrating (`0x7ED88`, `0x7FE1E`, `0x81000` and `0x821B4`).
    pub(in crate::fight) fn show_challenger_victory(
        &mut self,
        world: &mut World,
        wins: usize,
    ) -> Result<(), DataError> {
        self.faces_right = self.opponent_at_right;
        let second = match SECOND_POSE.get(wins) {
            Some(_) if world.perfect.is_some() => SECOND_POSE_IN_BONUS,
            Some(&second) => second,
            None => SECOND_POSE_IN_BONUS,
        };
        let never = self.character.style == Style::Cammy && world.perfect.is_some();
        let is_second = second >> (world.rng.next() % 16) & 1 != 0 && !never;
        self.revised.own.step = is_second.into();
        self.show_entry(world.program, VICTORY, is_second.into()).map(drop)
    }

    /// Goes on celebrating.
    pub(in crate::fight) fn advance_challenger_victory(
        &mut self,
        world: &mut World,
    ) -> Result<(), DataError> {
        if self.character.style != Style::Cammy {
            if self.character.style == Style::DeeJay {
                // His maracas, and what he says at the end, for which he draws a number that
                // changes nothing (`0x8223A`).
                match self.pose_mark() {
                    0 => {}
                    1 => self.say(world, MARACAS.0),
                    2 => self.say(world, MARACAS.1),
                    _ => {
                        world.rng.next();
                        self.say(world, DEE_JAY_SPEAKS);
                    }
                }
            }
            if self.pose_mark() != 0
                && self.character.style == Style::FeiLong
                && world.program.is_super()
            {
                // What he shouts (`0x81086`).
                self.say(
                    world,
                    orders::OWN
                        | orders::SHARED
                        | match self.pose_mark() {
                            0x45 => 0x46,
                            0x46 => 0x175,
                            _ => 0xA2,
                        },
                );
            }
            if self.pose_mark() != 0 && self.character.style != Style::Hawk {
                self.forget_mark();
            }
            return self.advance_pose(world.program);
        }
        self.advance_pose(world.program)?;
        if self.revised.own.step != 0 {
            // She turns her back while she walks away.
            let step = self.pose_mark() as i8;
            if step < 0 {
                self.move_pixels(self.towards(step.into()));
            }
            self.forget_mark();
        }
        Ok(())
    }

    fn forget_mark(&mut self) {
        self.pose.flags &= 0xFF00;
    }

    /// Goes to the next part.
    fn next_own_part(&mut self) {
        self.revised.own.phase += 1;
    }

    /// Goes to the next part, and to its next pose.
    fn next_own_pose(&mut self, world: &World) -> Result<(), DataError> {
        self.next_own_part();
        self.timer = 1;
        self.advance_pose(world.program)
    }

    /// The pose does not go on once it has a mark.
    fn advance_until_mark(&mut self, world: &World) -> Result<(), DataError> {
        if self.pose_mark() == 0 { self.advance_pose(world.program) } else { Ok(()) }
    }

    fn end_own(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.animation_ended() {
            return self.end_revised(world, opponent);
        }
        self.advance_pose(world.program)
    }

    fn lands_on_floor(&mut self) -> bool {
        self.velocity.1 < 0 && self.touches_ground()
    }

    fn stop_moving(&mut self) {
        (self.velocity, self.deceleration) = ((0, 0), (0, 0));
    }

    /// Its speed is no longer the one that it started with.
    fn has_turned_back(&self) -> bool {
        self.towards(self.velocity.0) < 0
    }

    /// Goes where the opponent is, as the pose holds them.
    fn stay_with_opponent(&mut self, world: &World, opponent: &Fighter) -> Result<(), DataError> {
        let address = holds(world.program, self, opponent)? + 4 * u32::from(self.pose.hold);
        let [x, y] = world.program.bytes::<2>(address).ok_or(DataError { address })?;
        self.set_pixel_x(opponent.pixel_x() - self.mirrored((x as i8).into()));
        self.set_pixel_y(opponent.pixel_y() - i16::from(y as i8));
        Ok(())
    }

    /// Throws the opponent against the floor, to where the player looks or behind.
    fn slam_to(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        damage: u8,
        behind: bool,
        place: (i16, i16),
    ) -> Result<(), DataError> {
        self.slam(world, opponent, damage, Toss::Slam, (HIT_STRONG, place))?;
        opponent.hit_to_right = self.faces_right != behind;
        Ok(())
    }

    /// Turns with the opponent, if the stick is on that side.
    fn turn_with_opponent(&mut self, world: &World, when_back: bool) {
        if (world.buttons.mirrored & input::RIGHT != 0) == when_back {
            self.faces_right = !self.faces_right;
            self.opponent_at_right = !self.opponent_at_right;
        }
    }

    pub(super) fn starts_hold_in_air(&mut self, world: &World) -> Result<(), DataError> {
        self.revised.own.phase = 0;
        self.state = State::Attack { kind: Attack::AirThrow(AirThrowPhase::Hold), started: false };
        let action = if self.kick { AIR_KICK } else { AIR_PUNCH };
        self.show_entry(world.program, action, self.variant).map(drop)
    }

    /// Speeds of the start of a move, and the airborne part begins.
    fn jump_with(&mut self, leap: Leap) {
        self.take_leap(leap);
        self.airborne = true;
    }

    fn land_with_sound(&mut self, world: &mut World) {
        self.airborne = false;
        self.say(world, orders::LAND);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{CAMMY, DEE_JAY, FEI_LONG, HAWK, KEN, Motion};

    #[test]
    fn a_special_move_that_waited_forgets_only_its_own_movement() {
        let mut cammy = Fighter::ready(CAMMY, 100, true);
        cammy.motions = [Motion { done: 3, wait: 9 }; 4];
        cammy.forget_motion(Special::CannonDrill);
        assert_eq!(cammy.motions.map(|motion| motion.done), [3, 0, 3, 3]);
        let mut dee_jay = Fighter::ready(DEE_JAY, 100, true);
        dee_jay.charges[1].hold = 60;
        dee_jay.start_challenger_special(Special::MachineGun, 2);
        assert_eq!(dee_jay.charges[1], Default::default());
        assert_eq!((dee_jay.revised.own.strength, dee_jay.attacking), (2, true));
    }

    #[test]
    fn who_is_in_the_hammer_can_leave_the_screen() {
        let [mut held, mut hawk] = [KEN, HAWK].map(|who| Fighter::ready(who, 5, true));
        held.revised.loose = true;
        held.keep_on_screen(&mut hawk, crate::edges::Edges::original(0));
        assert_eq!(held.pixel_x(), 5);
        held.revised.loose = false;
        held.keep_on_screen(&mut hawk, crate::edges::Edges::original(0));
        assert_eq!(held.pixel_x(), KEN.half_width);
    }

    #[test]
    fn only_some_attacks_have_a_routine_for_themselves() {
        let has = |who, kick, strength, variant, kind| {
            let mut fighter = Fighter::ready(who, 100, true);
            (fighter.kick, fighter.strength, fighter.variant) = (kick, strength, variant);
            fighter.has_own_routine(kind)
        };
        assert!(has(FEI_LONG, true, 1, fei_long::HOP, Attack::Standing));
        assert!(!has(FEI_LONG, true, 1, 3, Attack::Standing));
        assert!(has(DEE_JAY, true, 2, 2, Attack::Crouching));
        assert!(!has(CAMMY, true, 2, 2, Attack::Crouching));
        assert!(has(HAWK, false, 1, hawk::THROW, Attack::Throw(crate::fight::ThrowPhase::Hold)));
    }
}
