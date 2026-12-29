//! The best players (`0x25A60` and `0x8588`): six tables, by points or by how many opponents were beaten, one of each style. Each character
//! is only once in each table.

use super::character::{Character, Style, byte, long};
use crate::{DataError, rom::Memory};

/// How many there are in a table, with one that is never seen.
const ALL: usize = 0x1D;

/// A place of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Record {
    /// Their points.
    pub score: u32,
    /// The letters of the name, as numbers.
    pub name: [u8; 4],
    /// Their character.
    pub who: u8,
    /// Whether they were chosen with a kick.
    pub has_kick_colors: bool,
    /// How many have been beaten, one after the other.
    pub beaten: u8,
    /// Which place it has just taken, from one, until it is seen.
    pub new: u8,
}

/// What is asked for the name first, and what is there until then.
pub const FIRST_NAME: [u8; 4] = [0, 0x30, 0x30, NO_LETTER];
/// It is not a letter, or the end of a name.
pub const NO_LETTER: u8 = 0x2D;
const UNNAMED: [u8; 4] = [2, 0, 0xF, NO_LETTER];

/// One of the tables: by how many were beaten, or by points, and of which style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Which {
    /// By how many were beaten.
    pub is_beaten: bool,
    /// The style of all of them.
    pub style: Style,
}

impl Which {
    /// In the order in which they are seen.
    const STYLES: [Style; 3] = [Style::X, Style::A, Style::V];

    /// The one with a number, in the order in which they are seen.
    pub fn of(number: usize) -> Self {
        Self { is_beaten: number % 6 >= 3, style: Self::STYLES[number % 3] }
    }

    /// Its number.
    pub fn number(self) -> usize {
        let style = Self::STYLES.iter().position(|one| *one == self.style).unwrap_or(0);
        style + if self.is_beaten { 3 } else { 0 }
    }
}

/// All the tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Records([[Record; ALL]; 6]);

impl Records {
    /// How many of each table are seen.
    pub const SEEN: usize = ALL - 1;

    /// Those of a new machine.
    pub fn new(program: &Memory) -> Result<Self, DataError> {
        const FIRST: u32 = 0x2_5BEC;
        const BYTES: u32 = 0x10;
        const A: u8 = 0x41;
        let mut table = [Record::default(); ALL];
        for (one, at) in table.iter_mut().zip((FIRST..).step_by(BYTES as usize)) {
            let [a, b, c, d] = long(program, at + 4)?.to_be_bytes();
            // There is a digit in each four bits.
            let digits = long(program, at)?;
            let score = (0..8).rev().fold(0, |all, digit| 10 * all + (digits >> (4 * digit) & 0xF));
            *one = Record {
                score,
                name: [a.wrapping_sub(A), b.wrapping_sub(A), c.wrapping_sub(A), d],
                who: byte(program, at + 8)?,
                has_kick_colors: byte(program, at + 9)? != 0,
                beaten: byte(program, at + 0xB)?,
                new: 0,
            };
        }
        Ok(Self([table; 6]))
    }

    /// All the places of a table.
    pub fn table(&self, which: Which) -> &[Record] {
        &self.0[which.number()]
    }

    /// The first table with somebody new, if any (`0x25BB8`).
    pub fn new_one(&self) -> Option<Which> {
        let has_new = |table: &[Record; ALL]| table[..Self::SEEN].iter().any(|one| one.new != 0);
        self.0.iter().position(has_new).map(Which::of)
    }

    /// Nobody is new any more.
    pub fn forget_new(&mut self) {
        self.0.iter_mut().flatten().for_each(|one| one.new = 0);
    }

    /// The same for one of the tables, once it has been seen.
    pub fn forget_new_of(&mut self, which: Which) {
        self.0[which.number()].iter_mut().for_each(|one| one.new = 0);
    }

    /// Somebody has ended. It gives their place, from one, in the table of the points and in the other one. If the character was better in
    /// one, the place is after the last one that is seen.
    pub fn add(
        &mut self,
        player: Character,
        has_kick_colors: bool,
        score: u32,
        beaten: u8,
    ) -> [u8; 2] {
        let new =
            Record { score, name: UNNAMED, who: player.index, has_kick_colors, beaten, new: 0 };
        [false, true].map(|is_beaten| {
            let table = &mut self.0[Which { is_beaten, style: player.style }.number()];
            let value = |one: &Record| if is_beaten { one.beaten.into() } else { one.score };
            const LAST: usize = ALL - 1;
            let own = table[..LAST].iter().rposition(|one| one.who == new.who);
            let mut at = own.filter(|at| value(&new) >= value(&table[*at])).unwrap_or(LAST);
            if at < LAST {
                while at > 0 && value(&new) >= value(&table[at - 1]) {
                    table[at] = table[at - 1];
                    at -= 1;
                }
                table[at] = new;
            }
            let place = at as u8 + 1;
            table[at].new = place;
            place
        })
    }

    /// Says that a place of a table is new, or not. It is for comparisons.
    pub fn set_new(&mut self, which: Which, at: usize, new: u8) {
        self.0[which.number()][at].new = new;
    }

    /// Puts a name in a place of a table, from one.
    pub fn write(&mut self, which: Which, place: u8, name: [u8; 4]) {
        let place = usize::from(place).wrapping_sub(1);
        if let Some(one) = self.0[which.number()][..Self::SEEN].get_mut(place) {
            one.name = name;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn records() -> Records {
        let row = |at: usize| Record {
            score: 1000 * (ALL - at) as u32,
            who: at as u8,
            beaten: 5,
            ..Record::default()
        };
        Records([core::array::from_fn(row); 6])
    }

    fn player(index: u8) -> Character {
        Character { index, style: Style::V, is_bare: false }
    }

    #[test]
    fn each_character_is_only_once_in_a_table() {
        let mut all = records();
        assert_eq!(all.add(player(7), false, 27_500, 2), [3, ALL as u8]);
        let points = all.table(Which { is_beaten: false, style: Style::V });
        let who = |at: usize| points[at].who;
        assert_eq!([0, 1, 2, 3, 7, 8].map(who), [0, 1, 7, 2, 6, 8]);
        assert_eq!(points[2].name, UNNAMED);
        // The other styles have their own.
        assert_eq!(all.table(Which::of(0)), records().table(Which::of(0)));
    }

    #[test]
    fn a_worse_game_changes_nothing() {
        let mut all = records();
        assert_eq!(all.add(player(3), false, 10, 1), [ALL as u8; 2]);
        all.forget_new();
        assert_eq!(all, records());
    }

    #[test]
    fn a_new_place_is_known_until_it_is_seen() {
        let mut all = records();
        let which = Which { is_beaten: true, style: Style::V };
        assert_eq!(all.new_one(), None);
        assert_eq!(all.add(player(3), false, 0, 9)[1], 1);
        all.write(which, 1, [1; 4]);
        assert_eq!(all.table(which)[0].name, [1; 4]);
        assert_eq!(all.new_one(), Some(which));
        all.forget_new_of(which);
        assert_eq!(all.new_one(), None);
    }
}
