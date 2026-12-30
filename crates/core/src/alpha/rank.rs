//! How well the computer plays, which goes up and down with how well the person does (`0x202F6`).

use super::{
    character::{byte, word},
    fight::{HEALTH, Random, Round, Winner},
};
use crate::{DataError, rom::Memory};

/// The hardest setting of the machine.
pub const HARDEST: u8 = 7;
/// The one that it comes with.
pub const USUAL: u8 = 3;
/// Opponents that the tables have.
const OPPONENTS: u32 = 16;

/// What the original thinks of the person, and how the machine is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rank {
    /// From 0 to 7 (`$BE`).
    setting: u8,
    /// Eight for each level (`$-5D14`).
    points: i16,
    /// Steps until the time that they play makes it harder (`$-5D12`).
    wait: u16,
    /// The person has just lost, so it does not go back to what is usual for the next opponent (`$-5D10`).
    is_spared: bool,
}

/// The row of orders for those who come two at once.
pub(super) const HARDEST_ROW: u8 = 0x40;

impl Rank {
    const LARGEST: i16 = 0xFF;
    const PER_LEVEL: i16 = 8;
    /// Steps that make it a level harder.
    const LONG: u16 = 0x780;

    /// The start of a game.
    pub fn new(program: &Memory, setting: u8) -> Result<Self, DataError> {
        const FIRST: u32 = 0x2_0866;
        let setting = setting.min(HARDEST);
        let level = word(program, FIRST + 2 * u32::from(setting))?;
        let points = level as i16 * Self::PER_LEVEL;
        Ok(Self { setting, points, wait: Self::LONG, is_spared: false })
    }

    /// The one that the original could have in the middle of a fight. It is for comparisons.
    #[doc(hidden)]
    pub fn resume(setting: u8, points: i16, wait: u16) -> Self {
        Self { setting, points, wait, is_spared: false }
    }

    /// Steps until the time makes it harder.
    #[doc(hidden)]
    pub const LONGEST: u16 = Self::LONG;

    /// From 0 to 31 (`0x20458`).
    pub fn level(&self) -> u8 {
        (self.points / Self::PER_LEVEL) as u8
    }

    /// (`0x2055C`)
    fn change(&mut self, points: i16) {
        self.points = (self.points + points).clamp(0, Self::LARGEST);
    }

    /// How many of the usual opponents are like having beaten so many in a row with a round for each one (`0x20976`).
    pub fn of_survival(program: &Memory, beaten: usize) -> Result<usize, DataError> {
        const PLACES: u32 = 0x2_0976;
        Ok(byte(program, PLACES + beaten as u32)?.into())
    }

    /// A match starts, after having beaten some opponents: it cannot be harder than usual, or in some of them easier
    /// (`0x204A4`).
    pub fn meet(&mut self, program: &Memory, beaten: usize) -> Result<(), DataError> {
        const USUAL: u32 = 0x2_0876;
        /// Settings with which it is never easier than usual.
        const HARD: u8 = 4;
        if core::mem::take(&mut self.is_spared) {
            return Ok(());
        }
        let place = (beaten as u32).min(OPPONENTS - 1);
        let row = USUAL + 2 * OPPONENTS * u32::from(self.setting);
        let usual = word(program, row + 2 * place)? as i16 * Self::PER_LEVEL;
        if self.setting < HARD {
            self.points = self.points.min(usual);
        }
        if self.setting >= HARD || matches!(place, 2 | 5 | 7..) {
            self.points = self.points.max(usual);
        }
        Ok(())
    }

    /// Which of its rows of orders the computer has in a round, by chance (`0x20770`).
    pub fn row(
        &self,
        program: &Memory,
        beaten: usize,
        round: u8,
        random: &mut Random,
    ) -> Result<u8, DataError> {
        /// For each setting, round and opponent: how many times of 32 it is each of the first two.
        const TIMES: u32 = 0x2_0A4A;
        const LAST_ROUND: u8 = 3;
        const LAST_OPPONENT: u32 = 7;
        const ROW: u8 = 0x20;
        let round = 0x40 * u32::from(self.setting) + 0x10 * u32::from(round.min(LAST_ROUND));
        let [first, second] =
            word(program, TIMES + round + 2 * (beaten as u32).min(LAST_OPPONENT))?.to_be_bytes();
        let one = random.roll() & 0x1F;
        Ok(ROW * (u8::from(one >= first) + u8::from(one >= first + second)))
    }

    /// A step of a fight, with what the person has done in it (`0x20490`).
    pub fn step(&mut self, done: u8) {
        self.change(done.into());
        self.wait -= 1;
        if self.wait == 0 {
            self.wait = Self::LONG;
            self.change(Self::PER_LEVEL);
        }
    }

    /// A round has ended, with the health that the `person` has if they have won it (`0x205BE`).
    pub fn end_round(
        &mut self,
        program: &Memory,
        round: &Round,
        person: usize,
        health: i16,
        random: &mut Random,
    ) -> Result<(), DataError> {
        /// What is taken with each setting, and at random.
        const TAKEN: u32 = 0x2_09FA;
        const LUCK: u32 = 0x2_0A0A;
        self.change(match round.time {
            0x50.. => 0x10,
            0x3C.. => 6,
            0x28.. => 4,
            0x14.. => 6,
            _ => 0xA,
        });
        let has_won = round.winner == Some(Winner::Player(person as u8));
        if has_won {
            self.change(match health {
                0x70.. => 0x10,
                0x50.. => 0xA,
                0x30.. => 8,
                0x10.. => 0,
                _ => -8,
            });
        }
        if round.is_time_over {
            let has_lost = matches!(round.winner, Some(Winner::Player(_))) && !has_won;
            self.change(if has_lost { -8 } else { 2 });
        }
        // They are taken together, without looking at the limits.
        let taken = word(program, TAKEN + 2 * u32::from(self.setting))? as i16;
        let luck = word(program, LUCK + u32::from(random.roll() & 0x3E))? as i16;
        self.change(-taken - luck);
        Ok(())
    }

    /// The person has lost the match, and goes on after having done it some times (`0x2057C`).
    pub fn go_on(
        &mut self,
        program: &Memory,
        beaten: usize,
        times: u8,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const LESS: u32 = 0x2_099A;
        const LUCK: u32 = 0x2_09BA;
        const MOST: u16 = 0x48;
        self.meet(program, beaten)?;
        self.is_spared = true;
        let less = if times < 0x10 { word(program, LESS + 2 * u32::from(times))? } else { MOST };
        let luck = word(program, LUCK + u32::from(random.roll() & 0x3E))? as i16;
        self.change(luck - less as i16);
        Ok(())
    }
}

/// The full health, as the original has it.
const _: () = assert!(HEALTH == 0x90);

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn program() -> Memory {
        let mut data = vec![0; 0x2_1000];
        let mut put =
            |at: usize, value: u16| data[at..at + 2].copy_from_slice(&value.to_be_bytes());
        for setting in 0..8 {
            put(0x2_0866 + 2 * setting, 2 * setting as u16 + 2);
            for place in 0..16 {
                put(0x2_0876 + 32 * setting + 2 * place, (setting + place) as u16);
            }
        }
        put(0x2_099A, 0x18);
        Memory::plain(data)
    }

    #[test]
    fn it_grows_with_what_the_person_does_and_with_the_time() {
        let program = program();
        let mut rank = Rank::new(&program, 3).unwrap();
        assert_eq!(rank.level(), 8);
        for _ in 0..8 {
            rank.step(1);
        }
        assert_eq!(rank.level(), 9);
        for _ in 0..Rank::LONG {
            rank.step(0);
        }
        assert_eq!(rank.level(), 10);
    }

    #[test]
    fn each_opponent_has_a_limit_but_not_after_losing() {
        let program = program();
        let mut rank = Rank::new(&program, 3).unwrap();
        rank.go_on(&program, 0, 0, &mut Random(1)).unwrap();
        assert_eq!(rank.level(), 0);
        rank.meet(&program, 2).unwrap();
        assert_eq!(rank.level(), 0, "the first time after losing it stays");
        rank.meet(&program, 2).unwrap();
        assert_eq!(rank.level(), 5);
        // With the hard settings it is never easier than usual, and can be harder.
        let mut rank = Rank::new(&program, 7).unwrap();
        rank.meet(&program, 0).unwrap();
        assert_eq!(rank.level(), 16);
    }
}
