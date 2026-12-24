//! The computer as a player (`0x287BA`).
//!
//! It does not press buttons. It follows two scripts of orders (walk, wait, jump, attack), one to
//! wait and one to attack, and drops them to follow a third one when it sees an attack coming.
//! It has its own version of what a player can do from each state.

pub(super) mod attacks;
mod champion;
mod moves;
mod revised;
mod script;
mod sight;

use super::{Fighter, State, World, fighter::Action, word};
use crate::{
    DataError,
    fight::fighter::Grip,
    rng::Rng,
    rom::{Program, Table},
};
pub(super) use champion::Chance;
use champion::{Chances, Turn};
use revised::FollowUp;
use script::{Plan, Progress, Script};
use sight::Sight;

/// Kinds of attacks of *Super Street Fighter II* that it blocks standing, and crouching.
const SUPER_HIGH: u64 = 0x0000_8188_01AA_0040;
const SUPER_LOW: u64 = 0x0180_0840_0014_0030;
/// The least health of each tier, and the most time.
const HEALTH_TIERS: Table = Table(0x9_5B4C);
const TIME_TIERS: [u8; 7] = [10, 30, 40, 50, 60, 70, 80];
/// The one with the most of both, which is always that of who only shows how it plays.
const LAST_TIER: u8 = 7;
/// Steps of the waits, by character: 8 rows of one byte per level, and 8 rows of random changes.
const WAITS: Table = Table(0x9_5BDE);
/// From how near, by height, the computer attacks in the air: by character.
const AIR_REACH: Table = Table(0x9_A0B4);
/// Which random numbers shorten the dizziness, by level, and how much each character does it.
const SHAKE_LUCK: Table = Table(0x9_98C6);
const SHAKES: Table = Table(0x2_C5EE);
/// The same for getting away from a hold, and for keeping it.
const ESCAPES: (Table, Table) = (Table(0x9_9946), Table(0x3C16));
const HOLDS: (Table, Table) = (Table(0x9_99C6), Table(0x3C4C));

/// What the computer knows about how to play.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Cpu {
    /// The computer moves this player.
    pub plays: bool,
    /// From 0 to 31.
    difficulty: u8,
    /// Which of 8 sets of scripts it follows.
    set: u8,
    /// From 0, with little time or health, to 7. It chooses the scripts.
    tier: u8,
    /// Steps of each kind of wait. They change on every step.
    waits: [u8; 8],
    sight: Sight,
    script: Script,
    plan: Plan,
    chances: Chances,
    combination: Option<attacks::combination::Combination>,
    follow_up: FollowUp,
    /// It guarded against the last hit.
    pub has_guarded: bool,
    /// The one that there is after the last hit.
    pub last_chance: Chance,
    /// What it is about to do because of what it sees.
    turn: Option<Turn>,
    /// It changed its mind, so it does something else in the same step.
    thinks_again: bool,
    /// It takes the scripts for after losing a round.
    insists: bool,
    /// It has already chosen a reaction in this step.
    has_reacted: bool,
    /// Nothing hits it nor holds it while it follows an order.
    pub untouchable: bool,
    /// It has attacked in this jump, which makes the rest of it dangerous for another computer.
    pub jump_threatens: bool,
    /// Steps left in which nothing hits it.
    pub unhittable: u8,
}

/// How well the computer plays.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Skill {
    /// From 0 to 31.
    pub difficulty: u8,
    /// Which of 8 sets of scripts it follows.
    pub set: u8,
}

impl Cpu {
    /// To which side it asked to throw.
    pub fn throws_to_right(&self) -> bool {
        self.plan.attack.to_right
    }

    /// Whether it wants to grab who is under its dive, and to which side it drifts after it.
    pub fn asked_dive(&self) -> (bool, u8) {
        (self.plan.attack.kind == 2, self.plan.attack.steps)
    }

    /// Which punches in a row it wants, and how strong they are.
    pub fn asked_punches(&self) -> (u8, u8) {
        (self.plan.attack.steps, self.plan.attack.combination)
    }

    /// Chun-Li jumps again after her stomp, and waits before the next one.
    pub fn wait_for_stomp(&mut self) {
        (self.plan.air_attack, self.plan.air_wait) = (false, attacks::chun_li::STOMP_WAIT);
    }

    pub fn stop_jumping(&mut self) {
        self.plan.jumps = false;
    }

    fn new(skill: Skill) -> Self {
        Self {
            plays: true,
            difficulty: skill.difficulty.min(31),
            set: skill.set % 8,
            ..Self::default()
        }
    }

    /// The same one, before a round.
    pub fn for_next_round(&self) -> Self {
        Self { plays: self.plays, difficulty: self.difficulty, set: self.set, ..Self::default() }
    }

    /// How the last rounds went. It matters since it first moves.
    pub fn remember(&mut self, round: u8, won: bool) {
        self.insists = champion::insists(round, won);
    }
}

pub(super) fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

fn long(program: &Program, address: u32) -> Result<u32, DataError> {
    program.u32(address).ok_or(DataError { address })
}

/// Follows one of the offsets that the tables have, which start from the table.
fn follow(program: &Program, table: u32, index: u32) -> Result<u32, DataError> {
    let offset = word(program, table + 2 * index)? as i16;
    Ok(table.wrapping_add_signed(offset.into()))
}

/// One of 32 random bytes.
fn draw(program: &Program, rng: &mut Rng, table: u32) -> Result<u8, DataError> {
    byte(program, table + u32::from(rng.next() % 32))
}

/// Whether a random number is one of those that a list has for a level.
fn draw_luck(program: &Program, rng: &mut Rng, list: u32, level: u8) -> Result<bool, DataError> {
    Ok(long(program, list + 4 * u32::from(level))? >> (rng.next() % 32) & 1 != 0)
}

impl Fighter {
    /// Lets the computer move this player.
    pub fn give_to_computer(&mut self, skill: Skill) {
        self.cpu = Cpu::new(skill);
        self.level = self.cpu.difficulty;
    }

    /// The original changes it during the fight.
    pub fn set_difficulty(&mut self, difficulty: u8) {
        self.cpu.difficulty = difficulty.min(31);
    }

    /// How well the computer plays, if it moves this player.
    pub fn computer(&self) -> Option<Skill> {
        let Cpu { plays, difficulty, set, .. } = self.cpu;
        plays.then_some(Skill { difficulty, set })
    }

    /// What the computer is thinking, only to look for differences with the original.
    #[doc(hidden)]
    pub fn computer_state(&self) -> impl core::fmt::Debug + '_ {
        &self.cpu
    }

    /// The same as [`draw_luck`], with a list for each character (`0x29B6E`).
    fn is_lucky(&self, world: &mut World, lists: u32) -> Result<bool, DataError> {
        let list = follow(world.program, lists, self.character.index.into())?;
        draw_luck(world.program, world.rng, list, self.level)
    }

    /// Advances one step (`0x287BA`).
    pub(super) fn step_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let result = self.think_and_move(world, opponent);
        self.cpu.unhittable = self.cpu.unhittable.saturating_sub(1);
        result
    }

    fn think_and_move(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.level = self.cpu.difficulty;
        self.choose_tier(world)?;
        self.cpu.has_reacted = false;
        if let State::Defeated(phase) = self.state {
            return self.advance_defeat(world, opponent, phase);
        }
        if world.waiting {
            if self.pose != Default::default() {
                return self.wait_as_boss(world);
            }
            self.cpu.sight.attention = sight::Attention::Slow;
            if world.program.is_champion() {
                let insists = core::mem::take(&mut self.cpu.insists);
                self.read_own_scripts(world)?;
                self.cpu.insists = insists;
            } else {
                self.read_scripts(world)?;
            }
            let reach = world.program.at(AIR_REACH) + 4 * u32::from(self.character.index);
            self.cpu.plan.air_reach =
                (word(world.program, reach)?, word(world.program, reach + 2)?);
            return self.show(world.program, Action::Won, 0);
        }
        self.shock_wait = self.shock_wait.saturating_sub(1);
        self.unthrowable = self.unthrowable.saturating_sub(1);
        if self.grip == Grip::Held {
            self.forget_stun();
            return self.follow_holder(world, opponent);
        }
        if world.program.is_champion() {
            self.look_around(world, opponent)?;
            return self.think_and_act_as_champion(world, opponent);
        }
        self.look(world, opponent)?;
        if !matches!(self.state, State::Hurt(_) | State::Thrown(_)) {
            self.think(world, opponent)?;
        }
        self.act(world, opponent)
    }

    /// The less time or health, the lower the tier (`0x2C40`). The waits change with it
    /// (`0x2BE4`).
    fn choose_tier(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let time = TIME_TIERS.iter().filter(|&&time| world.time_left >= time).count() as u8;
        let health = match self.health {
            health @ 0.. => {
                byte(program, program.at(HEALTH_TIERS) + u32::from(health.min(0x90) as u16))?
            }
            _ => 0,
        };
        self.cpu.tier = if world.is_show { LAST_TIER } else { time.min(health) };
        let table = follow(program, program.at(WAITS), self.character.index.into())?;
        for (wait, row) in self.cpu.waits.iter_mut().zip(0..) {
            *wait = byte(program, table + 32 * row + u32::from(self.level))?;
        }
        for (wait, row) in self.cpu.waits.iter_mut().zip(8..) {
            let steps = wait.wrapping_add(draw(program, world.rng, table + 32 * row)?);
            *wait = if (steps as i8) > 0 { steps } else { 1 };
        }
        Ok(())
    }

    /// How much it shakes the stick while it is dizzy (`0x2C5C2`).
    pub(super) fn shake_off(&self, world: &mut World) -> Result<u8, DataError> {
        self.draw_effort(world, (SHAKE_LUCK, SHAKES))
    }

    /// How much it tries to get away from a hold (`0x3BEC`), or to keep its own (`0x3C22`).
    pub(super) fn draw_hold_effort(&self, world: &mut World, own: bool) -> Result<u8, DataError> {
        self.draw_effort(world, if own { HOLDS } else { ESCAPES })
    }

    fn draw_effort(
        &self,
        world: &mut World,
        (luck, efforts): (Table, Table),
    ) -> Result<u8, DataError> {
        if !draw_luck(world.program, world.rng, world.program.at(luck), self.level)? {
            return Ok(0);
        }
        byte(world.program, world.program.at(efforts) + u32::from(self.character.index))
    }

    /// Something else cut what it was doing (`0x292EC`).
    fn drop_order(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        if world.program.is_champion() {
            return self.drop_own_order(world, opponent);
        }
        self.cpu.sight.stop_waiting();
        self.cpu.plan.stop();
        self.cpu.plan.air_attack = false;
        self.cpu.plan.is_busy = false;
        let again = match self.cpu.script.after_a_cut() {
            0 => true,
            2 => false,
            _ => self.is_lucky(world, world.program.at(script::START_AGAIN))?,
        };
        self.cpu.script.go_on(again, self.cpu.tier);
        Ok(())
    }

    /// Goes on standing after something else (`0x2A06C`).
    pub(super) fn resume_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.cpu.follow_up = FollowUp::default();
        self.drop_order(world, opponent)?;
        self.prepare_standing(world, opponent)?;
        self.go_on(world, opponent)
    }

    /// Goes on crouching after something else (`0x2A0D0`).
    pub(super) fn resume_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.cpu.follow_up = FollowUp::default();
        self.drop_order(world, opponent)?;
        self.prepare_crouching(world, opponent)?;
        self.go_on(world, opponent)
    }

    /// Goes on after falling on its feet (`0x2A1BC`).
    pub(super) fn resume_landing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.cpu.follow_up = FollowUp::default();
        self.drop_order(world, opponent)?;
        self.prepare_landing(world, opponent)?;
        self.go_on(world, opponent)
    }

    /// Goes on guarding after a blocked hit (`0x2A154`).
    pub(super) fn resume_guard(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.cpu.follow_up = FollowUp::default();
        self.cpu.has_guarded = true;
        self.drop_order(world, opponent)?;
        self.state = State::Guard { crouching: self.pose.crouched, ending: false };
        if world.program.is_champion() {
            world.contact.face(world.program, self, opponent);
            self.cpu.thinks_again = true;
            return self.takes_last_chance(world).map(drop);
        }
        self.think_and_act(world, opponent)
    }

    /// Thinks after something else, and moves.
    fn go_on(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if !world.program.is_champion() {
            return self.think_and_act(world, opponent);
        }
        self.cpu.thinks_again = true;
        if self.takes_last_chance(world)? {
            return Ok(());
        }
        self.move_cpu(world, opponent)
    }

    fn think_and_act(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.look(world, opponent)?;
        self.think(world, opponent)?;
        self.act(world, opponent)
    }

    /// Does what its state asks for (`0x29E78`).
    fn act(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.act_once(world, opponent)?;
        self.finish_act(world, opponent)
    }

    fn act_once(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if matches!(self.state, State::Attack { .. } | State::Special { .. }) {
            self.hold_stick(world);
        }
        match self.state {
            State::Hurt(phase) => self.advance_hurt(world, opponent, phase)?,
            State::Thrown(phase) => self.advance_thrown(world, opponent, phase)?,
            State::Victory(phase) | State::Regret(phase) => {
                self.advance_victory(world, opponent, phase)?;
            }
            State::Attack { kind, started } => {
                self.advance_cpu_attack(world, opponent, kind, started)?;
            }
            State::Special { kind, phase } => {
                self.advance_special(world, opponent, kind, phase)?;
            }
            _ => self.move_cpu(world, opponent)?,
        }
        Ok(())
    }

    fn finish_act(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if matches!(self.state, State::Defeated(_)) {
            return Ok(());
        }
        self.forget_stun();
        self.settle(world, opponent)
    }

    /// Which guard it shows when a hit is blocked, against each kind of attack (`0x2B62E`).
    pub(super) fn choose_guard(&self, program: &Program, opponent: &Fighter) -> Option<Action> {
        let threat = opponent.pose.threat;
        if program.is_super() {
            // It has more kinds of attacks, and not in the same lists (`0x70E5A`).
            let (list, action) = if self.pose.crouched {
                (SUPER_HIGH, Action::GuardHit)
            } else {
                (SUPER_LOW, Action::GuardLowHit)
            };
            return (threat < 64 && list >> threat & 1 != 0).then_some(action);
        }
        if self.pose.crouched {
            matches!(threat, 6 | 0x11 | 0x15 | 0x17 | 0x18).then_some(Action::GuardHit)
        } else {
            matches!(threat, 4 | 5 | 0x10 | 0x12..=0x14 | 0x16).then_some(Action::GuardLowHit)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn the_offsets_of_the_tables_have_a_sign() {
        let mut data = vec![0; 16];
        data[8..12].copy_from_slice(&[0x00, 0x04, 0xFF, 0xFA]);
        let program = Program::new(data);
        assert_eq!(follow(&program, 8, 0), Ok(12));
        assert_eq!(follow(&program, 8, 1), Ok(2));
        assert_eq!(follow(&program, 16, 0), Err(DataError { address: 16 }));
    }

    #[test]
    fn it_only_remembers_its_skill_for_the_next_round() {
        let mut cpu = Cpu::new(Skill { difficulty: 40, set: 9 });
        assert_eq!((cpu.difficulty, cpu.set), (31, 1));
        let new = cpu.clone();
        (cpu.tier, cpu.unhittable, cpu.waits[3]) = (5, 2, 7);
        assert_eq!(cpu.for_next_round(), new);
        assert!(!Cpu::default().for_next_round().plays);
    }

    #[test]
    fn it_waits_before_another_stomp() {
        let mut cpu = Cpu::new(Skill { difficulty: 5, set: 0 });
        cpu.plan.air_attack = true;
        cpu.wait_for_stomp();
        assert!(!cpu.plan.air_attack && cpu.plan.air_wait > 0);
        (cpu.plan.attack.kind, cpu.plan.attack.steps) = (2, 1);
        assert_eq!(cpu.asked_dive(), (true, 1));
    }
}
