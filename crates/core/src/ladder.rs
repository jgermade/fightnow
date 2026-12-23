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
/// Bytes that the lists of a character take, and each one of them.
const PER_CHARACTER: u32 = 128;
const PER_LIST: u32 = 16;

/// The other seven players, in one of four orders, and the four bosses, always in the same one. Each
/// one is in their own stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ladder {
    opponents: [u8; Self::LENGTH],
    beaten: usize,
}

impl Ladder {
    /// How many opponents there are.
    pub const LENGTH: usize = 11;

    /// The list for a new game with a character.
    pub fn new(program: &Program, character: Character, rng: &mut Rng) -> Result<Self, DataError> {
        let byte = |address| {
            program.bytes(address).map(|[byte]: [u8; 1]| byte).ok_or(DataError { address })
        };
        let index = u32::from(character.index);
        // It counts the character twice, probably by mistake: it does not change the chances.
        let choice = byte(program.at(CHOICES) + 2 * index + u32::from(rng.next() % 16))?;
        let list = program.at(LISTS) + PER_CHARACTER * index + PER_LIST * u32::from(choice);
        let mut opponents = [0; Self::LENGTH];
        for (opponent, at) in opponents.iter_mut().zip((list + 1..).step_by(2)) {
            *opponent = byte(at)?;
        }
        Ok(Self { opponents, beaten: 0 })
    }

    /// The number of the current opponent.
    pub fn opponent(&self) -> u8 {
        self.opponents[self.beaten]
    }

    /// How many have been beaten.
    pub fn beaten(&self) -> usize {
        self.beaten
    }

    /// The same after beating the current one. Nothing after the last one.
    pub fn next(self) -> Option<Self> {
        let beaten = self.beaten + 1;
        (beaten < Self::LENGTH).then_some(Self { beaten, ..self })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::KEN;
    use alloc::{vec, vec::Vec};

    #[test]
    fn follows_the_list_until_the_end() {
        let mut data = vec![0; 0xA_0000];
        // The first random number is 0xC8, and Ken is the number 4: it looks at the entry 16.
        data[CHOICES.0 as usize + 16] = 2;
        let list = LISTS.0 as usize + 4 * 128 + 2 * 16;
        (0..12).for_each(|i| data[list + 2 * i + 1] = 20 + i as u8);
        let ladder = Ladder::new(&Program::new(data), KEN, &mut Rng::after(0)).unwrap();
        let all: Vec<_> = core::iter::successors(Some(ladder), |ladder| ladder.next()).collect();
        assert_eq!(all.len(), Ladder::LENGTH);
        for (i, ladder) in all.iter().enumerate() {
            assert_eq!((ladder.beaten(), ladder.opponent()), (i, 20 + i as u8));
        }
    }
}
