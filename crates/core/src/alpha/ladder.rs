//! The opponents of who plays alone, one after another (`0xB7B4`).

use super::{
    character::{Style, byte, word},
    fight::Random,
};
use crate::{DataError, rom::Memory};

/// How many there are.
pub const OPPONENTS: usize = 10;

/// Those of a character. The first ones are at random, with who they have something to settle with in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ladder {
    opponents: [(u8, Style); OPPONENTS],
    /// In whose stage each one of them is.
    stages: [u8; OPPONENTS],
    beaten: usize,
}

impl Ladder {
    /// The list for a new game with a character.
    pub fn new(program: &Memory, character: u8, random: &mut Random) -> Result<Self, DataError> {
        const LISTS: u32 = 0xC09E;
        const STYLES: u32 = 0xBFFE;
        /// Where each character fights.
        const STAGES: u32 = Memory::encrypted(0xBBA8);
        /// The last two are in another one for some of them, or this for none.
        const LAST_STAGES: u32 = Memory::encrypted(0xB86E);
        const NONE: u8 = 0xFF;
        const CHARACTERS: u32 = 0x20;
        let who = u32::from(character);
        let own = LISTS + u32::from(word(program, LISTS + 2 * who)?);
        let mut choose = || OPPONENTS as u32 * u32::from(random.roll() & 0xF);
        let (list, styles) = (own + choose(), STYLES + choose());
        let mut ladder =
            Self { opponents: [(0, Style::A); OPPONENTS], stages: [0; OPPONENTS], beaten: 0 };
        for place in 0..OPPONENTS {
            let index = byte(program, list + place as u32)?;
            let style = match byte(program, styles + place as u32)? {
                0 => Style::A,
                1 => Style::V,
                _ => Style::X,
            };
            ladder.opponents[place] = (index, style);
            let usual = byte(program, STAGES + u32::from(index))?;
            let other = match place.checked_sub(OPPONENTS - 2) {
                Some(last) => byte(program, LAST_STAGES + CHARACTERS * last as u32 + who)?,
                None => NONE,
            };
            ladder.stages[place] = if other == NONE { usual } else { other };
        }
        Ok(ladder)
    }

    /// Who comes now, and how they fight.
    pub fn opponent(&self) -> (u8, Style) {
        self.opponents[self.beaten]
    }

    /// Where they fight.
    pub fn stage(&self) -> u8 {
        self.stages[self.beaten]
    }

    /// All of them, in order.
    pub fn opponents(&self) -> [u8; OPPONENTS] {
        self.opponents.map(|(index, _)| index)
    }

    /// How many have been left behind.
    pub fn beaten(&self) -> usize {
        self.beaten
    }

    /// The same after beating the current one. Nothing after the last one.
    pub fn next(self) -> Option<Self> {
        let beaten = self.beaten + 1;
        (beaten < OPPONENTS).then_some(Self { beaten, ..self })
    }
}
