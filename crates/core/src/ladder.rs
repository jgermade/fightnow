//! The opponents that the computer plays with, one after another (`0x403A`).

use crate::{
    DataError,
    fight::Character,
    rng::Rng,
    rom::{Program, Table},
};

/// Which list is used: one of 16 numbers, from a place that depends on the character. All of them are
/// even: the odd lists are the second halves of the others.
const CHOICES: Table = Table(0x9_56CC);
const LISTS: Table = Table(0x9_574C);
/// Bytes that the lists of a character take, and each one of them. In *Super Street Fighter II* they are twice as long.
const PER_CHARACTER: u32 = 128;
const PER_LIST: u32 = 16;

/// The other seven players, in one of four orders, and the four bosses, always in the same one. Each
/// one is in their own stage. In *Champion Edition* the character of the player is also one of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ladder {
    opponents: [u8; Self::LONGEST],
    length: usize,
    /// The place of the current one.
    beaten: usize,
    /// How many the players have beaten, with those that were other players.
    wins: usize,
    /// The places of those that nobody has to beat any more, as bits.
    gone: u16,
}

impl Ladder {
    /// How many opponents there can be.
    const LONGEST: usize = 12;

    /// The list for a new game with a character.
    pub fn new(program: &Program, character: Character, rng: &mut Rng) -> Result<Self, DataError> {
        let byte = |address| {
            program.bytes(address).map(|[byte]: [u8; 1]| byte).ok_or(DataError { address })
        };
        let index = u32::from(character.index);
        // It counts the character twice, probably by mistake: it does not change the chances.
        let size = if program.is_super() { 2 } else { 1 };
        let choices = program.at(CHOICES) + if program.is_champion() { 16 } else { 2 } * index;
        let choice = byte(choices + u32::from(rng.next() % 16))?;
        let list =
            program.at(LISTS) + size * (PER_CHARACTER * index + PER_LIST * u32::from(choice));
        let mut opponents = [0; Self::LONGEST];
        let length = if program.is_champion() { Self::LONGEST } else { Self::LONGEST - 1 };
        for (opponent, at) in opponents.iter_mut().take(length).zip((list + 1..).step_by(2)) {
            *opponent = byte(at)?;
        }
        Ok(Self { opponents, length, beaten: 0, wins: 0, gone: 0 })
    }

    /// The number of the current opponent.
    pub fn opponent(&self) -> u8 {
        self.opponents[self.beaten]
    }

    /// All of them, in order.
    pub fn opponents(&self) -> &[u8] {
        &self.opponents[..self.length]
    }

    /// How many opponents there are.
    pub fn length(&self) -> usize {
        self.length
    }

    /// How many have been left behind.
    pub fn beaten(&self) -> usize {
        self.beaten
    }

    /// How many the players have beaten. Another player also counts.
    pub(crate) fn wins(&self) -> usize {
        self.wins
    }

    /// Counts a victory over another player.
    pub(crate) fn count_win(&mut self) {
        self.wins += 1;
    }

    /// Nobody will fight against this one (`0x4002`). The last one always stays.
    pub(crate) fn remove(&mut self, character: u8) {
        let last = self.length - 1;
        if let Some(place) = self.opponents[..last].iter().position(|one| *one == character) {
            self.gone |= 1 << place;
        }
        self.skip();
    }

    /// Whether this one is still to come.
    pub(crate) fn is_left(&self, character: u8) -> bool {
        (self.beaten..self.length)
            .any(|place| self.opponents[place] == character && !self.is_past(place))
    }

    /// Whether nobody has to beat the one of this place any more.
    pub(crate) fn is_past(&self, place: usize) -> bool {
        place < self.beaten || self.gone >> place & 1 != 0
    }

    fn skip(&mut self) {
        while self.is_past(self.beaten) {
            self.beaten += 1;
        }
    }

    /// The same after beating the current one. Nothing after the last one.
    pub fn next(self) -> Option<Self> {
        let beaten = self.beaten + 1;
        let mut next = Self { beaten, wins: self.wins + 1, ..self };
        (beaten < self.length).then(|| {
            next.skip();
            next
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::KEN;
    use alloc::{vec, vec::Vec};

    #[test]
    fn in_champion_edition_there_is_one_more() {
        let program = Program::champion(vec![0; 0xB_0000]);
        let ladder = Ladder::new(&program, KEN, &mut Rng::after(0)).unwrap();
        assert_eq!(ladder.length(), 12);
        assert_eq!(core::iter::successors(Some(ladder), |ladder| ladder.next()).count(), 12);
    }

    #[test]
    fn who_loses_against_another_player_is_not_an_opponent_any_more() {
        let mut ladder = Ladder {
            opponents: [3, 5, 6, 7, 8, 0, 0, 0, 0, 0, 0, 0],
            length: 5,
            beaten: 0,
            wins: 0,
            gone: 0,
        };
        ladder.remove(5);
        ladder.count_win();
        assert_eq!((ladder.opponent(), ladder.beaten(), ladder.wins()), (3, 0, 1));
        assert!(ladder.is_left(6) && !ladder.is_left(5));
        let mut ladder = ladder.next().unwrap();
        assert_eq!((ladder.opponent(), ladder.beaten(), ladder.wins()), (6, 2, 2));
        // The current one can be the one that goes away.
        ladder.remove(6);
        assert_eq!((ladder.opponent(), ladder.wins()), (7, 2));
        ladder.remove(7);
        ladder.remove(8);
        assert_eq!(ladder.opponent(), 8);
        assert_eq!(ladder.next(), None);
    }

    #[test]
    fn follows_the_list_until_the_end() {
        let mut data = vec![0; 0xA_0000];
        // The first random number is 0xC8, and Ken is the number 4: it looks at the entry 16.
        data[CHOICES.0 as usize + 16] = 2;
        let list = LISTS.0 as usize + 4 * 128 + 2 * 16;
        (0..12).for_each(|i| data[list + 2 * i + 1] = 20 + i as u8);
        let ladder = Ladder::new(&Program::new(data), KEN, &mut Rng::after(0)).unwrap();
        let all: Vec<_> = core::iter::successors(Some(ladder), |ladder| ladder.next()).collect();
        assert_eq!(all.len(), 11);
        for (i, ladder) in all.iter().enumerate() {
            assert_eq!((ladder.beaten(), ladder.opponent()), (i, 20 + i as u8));
        }
    }
}
