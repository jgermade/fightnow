//! The points of who plays against the computer (`$110`). All the tables of the original have them as decimal digits.

use super::{
    character::{byte, long, word},
    fight::{HEALTH, Player, Random, Round},
    hud::won,
};
use crate::{DataError, rom::Memory};

/// It does not go over this.
pub const LARGEST: u32 = 9_999_999;

/// The points that the others are chosen from (`0x1BB6E`).
const POINTS: u32 = 0x1_BBF8;
/// Which of them each amount of damage gives, and up to which one there are (`0x257B8`).
const OF_DAMAGE: u32 = 0x2_57B8;
const OF_CLASSIC_DAMAGE: u32 = 0x2_57F8;
const MOST_DAMAGE: u8 = 0x3F;
/// For the blows of a combo, when it ends (`0x2F490`).
const OF_COMBO: u32 = 0x2_FD5A;
const LONGEST_COMBO: u8 = 99;
/// For what the signs say (`0x7EA1A`, `0x7EB4C`).
const OF_CALL: u32 = 0x7_EE1C;
const OF_VICTORY: u32 = 0x7_ED9C;
/// For a sign that tells a combo (`0x7EAA4`).
const OF_TOLD_COMBO: u32 = Memory::encrypted(0x7_EAD6);

/// Reads the digits of a number.
fn decimal(program: &Memory, address: u32) -> Result<u32, DataError> {
    Ok(number_of(long(program, address)?))
}

pub(super) fn add(score: &mut u32, points: u32) {
    *score = (*score + points).min(LARGEST);
}

/// Of a blow that is not guarded (`0x2469E`).
pub(super) fn of_blow(program: &Memory, damage: u8, is_classic: bool) -> Result<u32, DataError> {
    let table = if is_classic { OF_CLASSIC_DAMAGE } else { OF_DAMAGE };
    let index = byte(program, table + u32::from(damage.min(MOST_DAMAGE)))?;
    decimal(program, POINTS + 4 * u32::from(index))
}

pub(super) fn of_combo(program: &Memory, blows: u8) -> Result<u32, DataError> {
    decimal(program, OF_COMBO + 4 * u32::from(blows.min(LONGEST_COMBO)))
}

/// Of one of the calls, from its number.
pub(super) fn of_call(program: &Memory, call: u8) -> Result<u32, DataError> {
    decimal(program, OF_CALL + 2 * u32::from(call))
}

/// Of a combo that has been told. The long ones have a thousand more for each blow.
pub(super) fn of_told_combo(program: &Memory, blows: u8) -> Result<u32, DataError> {
    const LAST: u8 = 0xF;
    const EACH: u32 = 1000;
    let more = EACH * u32::from(blows.saturating_sub(LAST));
    Ok(decimal(program, OF_TOLD_COMBO + 4 * u32::from(blows.min(LAST)))? + more)
}

/// Of winning a round, as in [`won`](super::hud::won).
pub(super) fn of_victory(program: &Memory, kind: u8) -> Result<u32, DataError> {
    let index = (kind & 0xF) + if kind & won::COVERED == 0 { 0 } else { 0x10 };
    decimal(program, OF_VICTORY + 4 * u32::from(index))
}

/// How much health who has won a round recovers before the next opponent, when there is only one with each (`0xB180`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rest {
    /// For the time that was left, for how they won, and for their longest combo. They are decimal digits, as the original has them.
    pub time: u8,
    /// And which kind of victory it was.
    pub victory: u8,
    /// (`$-7082`)
    pub kind: u8,
    /// (`$-7081`)
    pub combo: u8,
    /// All together.
    pub total: u16,
}

impl Rest {
    pub(super) fn new(
        program: &Memory,
        winner: &Player,
        round: &Round,
        random: &mut Random,
    ) -> Result<Self, DataError> {
        /// Which list each opponent has, and how much more there is by chance.
        const LISTS: u32 = 0xBF22;
        const LUCK: u32 = 0xBF3E;
        const LUCKS: u32 = 0x20;
        /// For each opponent, by the time.
        const OF_TIME: u32 = 0xBDC8;
        const OF_VICTORY: u32 = 0xBF02;
        const OF_COMBO: u32 = 0xBF12;
        const LAST: u8 = 0xF;
        let place = u32::from(round.survived.unwrap_or(0));
        let list = LUCK + LUCKS * u32::from(byte(program, LISTS + place)?);
        let luck = byte(program, list + u32::from(random.roll()) % LUCKS)?;
        let from = OF_TIME + u32::from(word(program, OF_TIME + 2 * place)?);
        let time = byte(program, from + u32::from(round.time))?;
        let kind = if round.is_time_over { won::BY_TIME } else { winner.victory & LAST };
        let mut rest = Self {
            // What does not fit in two digits is lost.
            time: digits_of((number_of(time.into()) + number_of(luck.into())) % 100) as u8,
            victory: byte(program, OF_VICTORY + u32::from(kind))?,
            kind,
            combo: byte(program, OF_COMBO + u32::from(winner.longest_combo.min(LAST)))?,
            total: 0,
        };
        let all = [rest.time, rest.victory, rest.combo].map(|one| number_of(one.into()));
        rest.total = digits_of(all.iter().sum()) as u16;
        Ok(rest)
    }

    /// The health that they have then. The original takes the hundreds as sixteen tens.
    pub fn health(&self, before: i16) -> i16 {
        let more = 10 * (self.total >> 4) + (self.total & 0xF);
        (before + more as i16).min(HEALTH)
    }
}

/// What some decimal digits say, and the other way round.
fn number_of(digits: u32) -> u32 {
    (0..8).rev().fold(0, |sum, place| 10 * sum + (digits >> (4 * place) & 0xF))
}

fn digits_of(number: u32) -> u32 {
    (0..8).fold(0, |all, place| all | (number / 10_u32.pow(place) % 10) << (4 * place))
}

/// What a round gives to who has won it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tally {
    /// Their health, which is more if they have not lost any.
    pub health: u16,
    /// And how many times it counts, which the clock says.
    pub times: u16,
    /// For winning the match without losing a round, and more for each one of those.
    pub bonus: Option<u16>,
    /// Their longest combo.
    pub combo: u8,
    /// All that they have won in the round, with this.
    pub total: u32,
    /// The match is over too.
    pub is_last: bool,
}

impl Tally {
    pub(super) fn new(
        program: &Memory,
        winner: &Player,
        friend: Option<&Player>,
        round: &Round,
    ) -> Result<Self, DataError> {
        const FULL: u16 = 0x90;
        const FOR_FULL: u16 = 300;
        const OF_TIME: u32 = Memory::encrypted(0xB0A2);
        const TIMES: [u16; 12] = [1, 2, 3, 4, 5, 8, 10, 15, 20, 25, 30, 50];
        let kind = byte(program, OF_TIME + u32::from(round.time))?;
        // With a friend, it is what both have, by half.
        let left = friend.map_or(winner.health, |one| (winner.health + one.health) >> 1);
        let mut tally = Self {
            health: match left.max(0) as u16 {
                FULL => FOR_FULL,
                health => health,
            },
            times: TIMES.get(usize::from(kind / 2)).copied().unwrap_or(1),
            bonus: round.is_clean().then(|| Self::bonus_of(program, round.clean)).transpose()?,
            combo: friend.map_or(0, |one| one.longest_combo).max(winner.longest_combo),
            total: 0,
            is_last: round.is_last(),
        };
        tally.total = winner.score.saturating_sub(winner.score_before) + tally.points();
        Ok(tally)
    }

    /// For so many matches without losing a round (`0xBB2A`).
    pub fn bonus_of(program: &Memory, matches: u8) -> Result<u16, DataError> {
        const LIST: u32 = Memory::encrypted(0xBB44);
        const MOST: u8 = 8;
        word(program, LIST + 4 * u32::from(matches.min(MOST)))
    }

    /// All together.
    pub fn points(&self) -> u32 {
        const EACH: u32 = 100;
        EACH * (u32::from(self.health) * u32::from(self.times) + u32::from(self.bonus.unwrap_or(0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_round_gives_points_for_the_health_and_the_clock() {
        let tally =
            Tally { health: 300, times: 50, bonus: Some(400), combo: 0, total: 0, is_last: true };
        assert_eq!(tally.points(), 1_540_000);
        let mut score = LARGEST - 100;
        add(&mut score, tally.points());
        assert_eq!(score, LARGEST);
    }
}
