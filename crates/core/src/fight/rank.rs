//! How well the computer plays changes during the game: it gets better with the time and with what the
//! player does well, and worse when the player loses (`0x413C`).

use super::{Fight, Fighter, Outcome, Skill, cpu::byte, input, word};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
};

/// Limits, by the setting of the machine and the opponents that have been beaten.
const LIMITS: Table = Table(0x9_9A48);
/// The difficulty of the scripts for each rank.
const DIFFICULTIES: Table = Table(0x4652);
/// It goes up with the time (`0x419E`).
const STEPS: u8 = 0xF0;
const BY_TIME: u16 = 3;
const BY_THROW: u16 = 2;
const HIGHEST: u16 = 0xFF;
/// The highest difficulty.
const BEST: u8 = 31;
/// For breaking everything in a bonus stage.
const PRAISE: u16 = 8;

/// What is looked at after a round: how much each count is worth, up to a number of them.
const PRESSES: (Table, u32, u16) = (Table(0x4220), 0x3D, 4);
const WEAK_HITS: (Table, u32, u16) = (Table(0x440A), 9, 0x20);
/// By the time left, as two decimal digits, if the player wins and if they do not.
const TIMES: [Table; 2] = [Table(0x4512), Table(0x45B2)];
/// By the health of the winner: from how much, and what it is worth for each one.
const HEALTHS: [(i16, u16, u16); 4] = [(0x71, 4, 12), (0x51, 3, 9), (0x11, 1, 3), (i16::MIN, 3, 6)];
/// After several draws.
const DRAWS: (Table, u32, u16) = (Table(0x43B0), 9, 0x30);
/// When an opponent is beaten, one of these is taken away (`0x4414`).
const RELIEF: Table = Table(0x4442);
/// When the player continues after losing, the next one of these is (`0x4266`). There are 16.
const RELIEFS: Table = Table(0x428A);
const LAST_RELIEF: u8 = 15;

/// What a player has done that counts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Tally {
    /// What the rank goes up.
    raise: u16,
    attacks: u16,
    /// Hits taken by the computer.
    hits: u16,
    /// Hits on the weak box of somebody.
    weak_hits: u16,
}

impl Tally {
    /// A hit was blocked by the pose.
    pub fn block(&mut self) {
        self.raise += 1;
    }

    pub fn throw(&mut self) {
        self.raise += BY_THROW;
    }

    pub fn weak_hit(&mut self) {
        self.weak_hits += 1;
    }

    pub fn hit(&mut self) {
        self.hits += 1;
    }

    /// The computer also does some with the code of the players.
    pub fn special(&mut self) {
        self.raise += 1;
    }

    fn add(&mut self, other: Self) {
        self.attacks = self.attacks.saturating_add(other.attacks);
        self.hits = self.hits.saturating_add(other.hits);
        self.weak_hits = self.weak_hits.saturating_add(other.weak_hits);
    }
}

impl Fighter {
    /// A player attacks.
    pub(super) fn count_attack(&mut self) {
        if !self.cpu.plays {
            self.tally.attacks += 1;
        }
    }

    /// A player does a special move.
    pub(super) fn count_special(&mut self) {
        if !self.cpu.plays {
            self.tally.special();
        }
    }
}

/// How the machine is set, and what has happened until now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    /// From 0 to 7. The machine comes with 3.
    setting: u8,
    /// Opponents beaten.
    beaten: u8,
    points: u16,
    steps: u8,
    draws: u8,
    /// Times that the player has continued.
    continues: u8,
    presses: u16,
    tally: Tally,
}

impl Rank {
    /// What the machine comes with.
    pub const USUAL: u8 = 3;

    /// The start of a game, with a setting from 0 to 7.
    pub fn new(program: &Program, setting: u8) -> Result<Self, DataError> {
        Self::resume(program, setting, 0, 0)
    }

    /// Continues with some points and steps, as the original has them.
    pub fn resume(
        program: &Program,
        setting: u8,
        points: u16,
        steps: u8,
    ) -> Result<Self, DataError> {
        let mut rank = Self {
            setting: setting.min(7),
            beaten: 0,
            points,
            steps,
            draws: 0,
            continues: 0,
            presses: 0,
            tally: Tally::default(),
        };
        rank.change(program, 0)?;
        Ok(rank)
    }

    /// The steps that count for the time, up to 240.
    pub fn steps(&self) -> u8 {
        self.steps
    }

    /// Another count of the buttons, for the comparison with the original: a dump does not have
    /// the frames without a step.
    #[doc(hidden)]
    pub fn set_presses(&mut self, presses: u16) {
        self.presses = presses;
    }

    /// Continues after having beaten some opponents, which allows more points, for the comparison with the original.
    #[doc(hidden)]
    pub fn with_beaten(self, beaten: u8, points: u16) -> Self {
        Self { beaten, points, ..self }
    }

    /// From 0 to 255.
    pub fn points(&self) -> u16 {
        self.points
    }

    /// The one of the computer, from 0 to 31.
    pub fn difficulty(&self, program: &Program) -> Result<u8, DataError> {
        byte(program, program.at(DIFFICULTIES) + u32::from(self.points))
    }

    fn change(&mut self, program: &Program, change: i16) -> Result<(), DataError> {
        let limits = program.at(LIMITS) + 64 * u32::from(self.setting) + 4 * u32::from(self.beaten);
        let (least, most) = (word(program, limits)?, word(program, limits + 2)?);
        let points = self.points.saturating_add_signed(change).min(HIGHEST);
        self.points = points.max(least).min(most);
        Ok(())
    }

    fn up(&mut self, program: &Program, change: u16) -> Result<(), DataError> {
        self.change(program, change as i16)
    }

    /// One more frame of the fight.
    fn advance(&mut self, program: &Program) -> Result<(), DataError> {
        self.steps += 1;
        if self.steps < STEPS {
            return Ok(());
        }
        self.steps = 0;
        self.up(program, BY_TIME)
    }

    /// Adds what somebody has done.
    fn collect(&mut self, program: &Program, fighter: &mut Fighter) -> Result<(), DataError> {
        let tally = core::mem::take(&mut fighter.tally);
        self.tally.add(tally);
        self.up(program, tally.raise)
    }

    /// Looks at how a round went (`0x80A2`).
    fn end_round(
        &mut self,
        program: &Program,
        fight: &Fight,
        outcome: Outcome,
    ) -> Result<(), DataError> {
        let look = |(table, number, most): (Table, u32, u16), count: u16| {
            let count = u32::from(count);
            if count < number {
                byte(program, program.at(table) + count).map(u16::from)
            } else {
                Ok(most)
            }
        };
        let Tally { attacks, hits, weak_hits, .. } = core::mem::take(&mut self.tally);
        let presses = core::mem::take(&mut self.presses);
        self.up(program, look(PRESSES, presses)?)?;
        self.up(program, look(WEAK_HITS, weak_hits)?)?;
        let hits = (100 * u32::from(hits)).checked_div(attacks.into()).unwrap_or(0);
        self.up(
            program,
            match hits {
                0..=60 => 0,
                61..=80 => 1,
                81..=90 => 2,
                _ => 3,
            },
        )?;
        let Outcome::Winner(winner) = outcome else {
            self.draws = self.draws.saturating_add(1);
            return self.up(program, look(DRAWS, u16::from(self.draws) - 1)?);
        };
        let winner = &fight.fighters[usize::from(winner)];
        let wins = !winner.cpu.plays;
        let sign = if wins { 1 } else { -1 };
        let left = u32::from(fight.time_left());
        let time =
            byte(program, program.at(TIMES[usize::from(!wins)]) + 16 * (left / 10) + left % 10)?;
        self.change(program, sign * i16::from(time))?;
        let found = HEALTHS.iter().find(|(least, ..)| winner.health >= *least);
        let (_, up, down) = found.copied().unwrap_or(HEALTHS[3]);
        self.change(program, sign * if wins { up } else { down } as i16)
    }

    /// An opponent was beaten.
    fn beat(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let relief = word(program, program.at(RELIEF) + u32::from(rng.next() & 0x3E))?;
        self.beaten = (self.beaten + 1).min(15);
        self.change(program, -(relief as i16))
    }

    /// Another player was beaten, which only counts as an opponent.
    pub(crate) fn count_win(&mut self) {
        self.beaten = (self.beaten + 1).min(15);
    }

    /// The player lost, and tries again.
    fn go_on(&mut self, program: &Program) -> Result<(), DataError> {
        // After the last one the original takes away whatever was left in a register.
        let relief = byte(program, program.at(RELIEFS) + u32::from(self.continues))?;
        self.continues = (self.continues + 1).min(LAST_RELIEF);
        self.change(program, -i16::from(relief))
    }
}

impl Fight {
    /// Lets the computer move the second player, as well as the [rank](Rank) says. The first one
    /// starts without points.
    pub fn play_alone(&mut self, rank: Rank, set: u8) {
        self.play_with_computer(1, rank, set);
    }

    /// The same, with the number of the player that the computer moves.
    pub(crate) fn play_with_computer(&mut self, computer: usize, rank: Rank, set: u8) {
        self.fighters.iter_mut().for_each(|fighter| fighter.score = 0);
        self.fighters[computer].give_to_computer(Skill { difficulty: 0, set });
        self.rank = Some(rank);
    }

    /// Tells the computer how the last round went, in a fight that did not go through it.
    #[doc(hidden)]
    pub fn remember_last_round(&mut self, round: u8) {
        for (fighter, wins) in self.fighters.iter_mut().zip(self.wins) {
            fighter.cpu.remember(round, wins > 0);
        }
    }

    /// See [`Rank`]. There is none if two people play.
    pub fn rank(&self) -> Option<Rank> {
        self.rank
    }

    /// Who breaks everything in a bonus stage plays well (`0x4482`).
    pub(crate) fn praise(&mut self, program: &Program) -> Result<(), DataError> {
        self.rank.as_mut().map_or(Ok(()), |rank| rank.up(program, PRAISE))
    }

    /// To go on from another round, or for the comparison with the original.
    pub fn rank_mut(&mut self) -> Option<&mut Rank> {
        self.rank.as_mut()
    }

    /// The rank after this round, which has to be over. If the whole fight is, `won` tells if who plays alone
    /// has won it.
    pub fn next_rank(
        &mut self,
        program: &Program,
        won: Option<bool>,
    ) -> Result<Option<Rank>, DataError> {
        let (Some(mut rank), Some(outcome)) = (self.rank, self.outcome) else {
            return Ok(self.rank);
        };
        // The bonus stages do not say how well anybody fights (`0x42B2`).
        if self.bonus.is_some() {
            return Ok(Some(rank));
        }
        rank.end_round(program, self, outcome)?;
        match won {
            Some(true) => rank.beat(program, &mut self.rng)?,
            Some(false) => rank.go_on(program)?,
            None => {}
        }
        Ok(Some(rank))
    }

    /// One more frame of the fight, before [looking for its step](Self::starts_step).
    pub fn advance_rank(&mut self, program: &Program) -> Result<(), DataError> {
        if let Some(rank) = &mut self.rank
            && !self.ended
            && !self.waiting
            && !self.is_show
            && self.bonus.is_none()
        {
            rank.advance(program)?;
        }
        Ok(())
    }

    /// Looks for buttons that are pressed in this frame, which has just been
    /// [advanced](Self::advance_rank).
    pub fn count_presses(&mut self, inputs: [u16; 2]) {
        let pressed = self.fighters.iter().zip(inputs).any(|(fighter, input)| {
            !fighter.cpu.plays && input & !fighter.last_input & input::ATTACKS != 0
        });
        if let Some(rank) = &mut self.rank
            && !self.ended
            && !self.waiting
            && self.bonus.is_none()
        {
            rank.presses = rank.presses.saturating_add(pressed.into());
        }
    }

    /// Adds what both have done to the rank, and tells it to the computer.
    pub(super) fn update_rank(&mut self, program: &Program) -> Result<(), DataError> {
        let Some(rank) = self.rank.as_mut().filter(|_| self.bonus.is_none()) else {
            self.fighters.iter_mut().for_each(|fighter| fighter.tally = Tally::default());
            return Ok(());
        };
        for fighter in &mut self.fighters {
            rank.collect(program, fighter)?;
        }
        // Both play as well as they can behind the names in *Super Street Fighter II* (`0x38A6` there).
        let is_best = self.is_show && program.is_super();
        let difficulty = if is_best { BEST } else { rank.difficulty(program)? };
        for fighter in &mut self.fighters {
            fighter.set_difficulty(difficulty);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{CHUN_LI, RYU};
    use alloc::vec;

    /// Limits of the setting 3, with a step of difficulty every 8 points.
    fn program() -> Program {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, bytes: &[u8]| {
            data[at as usize..][..bytes.len()].copy_from_slice(bytes);
        };
        for (beaten, limits) in [[0, 56, 0, 80], [0, 60, 0, 90]].iter().enumerate() {
            put(LIMITS.0 + 3 * 64 + 4 * beaten as u32, limits);
        }
        (0..=255).for_each(|points| put(DIFFICULTIES.0 + points, &[points as u8 / 8]));
        put(PRESSES.0.0 + 2, &[1]);
        put(TIMES[0].0 + 0x50, &[5]);
        put(TIMES[1].0 + 0x50, &[7]);
        (0..32).for_each(|entry| put(RELIEF.0 + 2 * entry, &[0, 2]));
        put(RELIEFS.0, &[4, 6]);
        Program::new(data)
    }

    fn fight(points: u16) -> Fight {
        let mut fight = Fight::new([RYU, CHUN_LI], 0, Rng::POWER_ON);
        fight.play_alone(Rank::resume(&program(), 3, points, 0).unwrap(), 0);
        fight
    }

    #[test]
    fn it_grows_with_the_time_up_to_a_limit() {
        let program = program();
        let mut rank = Rank::new(&program, 3).unwrap();
        assert_eq!((rank.points(), rank.difficulty(&program).unwrap()), (56, 7));
        (0..STEPS - 1).for_each(|_| rank.advance(&program).unwrap());
        assert_eq!((rank.points(), rank.steps()), (56, STEPS - 1));
        rank.advance(&program).unwrap();
        assert_eq!((rank.points(), rank.steps()), (59, 0));
        (0..20 * u32::from(STEPS)).for_each(|_| rank.advance(&program).unwrap());
        assert_eq!(rank.points(), 80);
    }

    #[test]
    fn it_does_not_grow_while_the_computer_plays_with_both() {
        let program = program();
        let last = fight(60);
        let mut show = Fight::show([RYU, CHUN_LI], 0, last.rank().unwrap(), &last);
        assert!(show.fighters.iter().all(|fighter| fighter.cpu.plays && fighter.health == 1));
        show.waiting = false;
        for _ in 0..2 * u32::from(STEPS) {
            assert!(show.starts_step(&program));
            show.advance_rank(&program).unwrap();
        }
        assert_eq!(show.rank(), last.rank());
    }

    #[test]
    fn only_what_the_player_does_counts() {
        let program = program();
        let mut fight = fight(60);
        fight.fighters[0].count_special();
        fight.fighters[1].count_special();
        fight.fighters[0].tally.throw();
        fight.fighters[1].tally.block();
        fight.update_rank(&program).unwrap();
        assert_eq!(fight.rank().unwrap().points(), 64);
        // What was counted does not count again.
        fight.update_rank(&program).unwrap();
        assert_eq!(fight.rank().unwrap().points(), 64);
        let skill = fight.fighters[1].computer().unwrap();
        assert_eq!(skill.difficulty, 8);
    }

    #[test]
    fn it_follows_who_wins_the_round() {
        let program = program();
        // The presses, the time and the health of the winner.
        let cases = [(0, Fighter::HEALTH, 60, 60 + 1 + 5 + 4), (1, 0x10, 75, 75 + 1 - 7 - 6)];
        for (winner, health, points, expected) in cases {
            let mut fight = fight(points);
            fight.rank_mut().unwrap().presses = 2;
            fight.fighters[winner].health = health;
            fight.time.seconds = 50;
            fight.outcome = Some(Outcome::Winner(winner as u8));
            let next = fight.next_rank(&program, None).unwrap().unwrap();
            assert_eq!(next.points(), expected);
        }
    }

    #[test]
    fn the_next_opponent_has_other_limits() {
        let program = program();
        let mut fight = fight(80);
        fight.time.seconds = 50;
        fight.outcome = Some(Outcome::Draw);
        assert_eq!(fight.next_rank(&program, None).unwrap().unwrap().points(), 80);
        let next = fight.next_rank(&program, Some(true)).unwrap().unwrap();
        assert_eq!((next.points(), next.beaten), (78, 1));
    }

    #[test]
    fn it_goes_down_more_each_time_that_the_player_continues() {
        let program = program();
        let mut rank = Rank::resume(&program, 3, 80, 0).unwrap();
        rank.go_on(&program).unwrap();
        assert_eq!((rank.points(), rank.beaten), (76, 0));
        rank.go_on(&program).unwrap();
        assert_eq!(rank.points(), 70);
        (0..20).for_each(|_| rank.go_on(&program).unwrap());
        assert_eq!(rank.continues, LAST_RELIEF);
    }

    #[test]
    fn two_people_do_not_have_it() {
        let program = program();
        let mut fight = Fight::new([RYU, CHUN_LI], 0, Rng::POWER_ON);
        fight.advance_rank(&program).unwrap();
        fight.outcome = Some(Outcome::Draw);
        assert_eq!(fight.next_rank(&program, Some(true)), Ok(None));
    }
}
