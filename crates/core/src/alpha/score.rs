//! The points of who plays against the computer (`$110`). All the tables of the original have them as decimal digits.

use super::{
    character::{byte, long, word},
    fight::{Player, Round},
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
    let digits = long(program, address)?;
    Ok((0..8).rev().fold(0, |sum, place| 10 * sum + (digits >> (4 * place) & 0xF)))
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
    pub(super) fn new(program: &Memory, winner: &Player, round: &Round) -> Result<Self, DataError> {
        const FULL: u16 = 0x90;
        const FOR_FULL: u16 = 300;
        const OF_TIME: u32 = Memory::encrypted(0xB0A2);
        const TIMES: [u16; 12] = [1, 2, 3, 4, 5, 8, 10, 15, 20, 25, 30, 50];
        let kind = byte(program, OF_TIME + u32::from(round.time))?;
        let mut tally = Self {
            health: match winner.health.max(0) as u16 {
                FULL => FOR_FULL,
                health => health,
            },
            times: TIMES.get(usize::from(kind / 2)).copied().unwrap_or(1),
            bonus: round.is_clean().then(|| Self::bonus_of(program, round.clean)).transpose()?,
            combo: winner.longest_combo,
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
