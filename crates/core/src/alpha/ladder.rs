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
    /// The last two are in a stage that is not their own.
    are_special: [bool; OPPONENTS],
    beaten: usize,
    /// Which of the lists it has, and which one of the styles.
    lists: [u8; 2],
    /// Everybody who has been beaten, as a bit for each one (`$140`).
    defeated: u32,
}

impl Ladder {
    /// In whose stage somebody fights: usually it is their own.
    pub fn home(program: &Memory, character: u8) -> Result<u8, DataError> {
        const STAGES: u32 = Memory::encrypted(0xBBA8);
        byte(program, STAGES + u32::from(character))
    }

    /// The list for a new game with a character.
    pub fn new(program: &Memory, character: u8, random: &mut Random) -> Result<Self, DataError> {
        const LISTS: u8 = 0xF;
        let lists = [0; 2].map(|_| random.roll() & LISTS);
        Self::of(program, character, lists, 0)
    }

    /// Those of another character after having lost with this one: who was beaten does not come again.
    pub fn with(self, program: &Memory, character: u8) -> Result<Self, DataError> {
        Self::of(program, character, self.lists, self.defeated)
    }

    fn of(
        program: &Memory,
        character: u8,
        lists: [u8; 2],
        defeated: u32,
    ) -> Result<Self, DataError> {
        const LISTS: u32 = 0xC09E;
        const STYLES: u32 = 0xBFFE;
        /// The last two are in another one for some of them, or this for none.
        const LAST_STAGES: u32 = Memory::encrypted(0xB86E);
        const NONE: u8 = 0xFF;
        const CHARACTERS: u32 = 0x20;
        let who = u32::from(character);
        let own = LISTS + u32::from(word(program, LISTS + 2 * who)?);
        let [list, styles] = lists.map(|one| OPPONENTS as u32 * u32::from(one));
        let (list, styles) = (own + list, STYLES + styles);
        let mut ladder = Self {
            opponents: [(0, Style::A); OPPONENTS],
            stages: [0; OPPONENTS],
            are_special: [false; OPPONENTS],
            beaten: 0,
            lists,
            defeated,
        };
        for place in 0..OPPONENTS {
            let index = byte(program, list + place as u32)?;
            let style = match byte(program, styles + place as u32)? {
                0 => Style::A,
                1 => Style::V,
                _ => Style::X,
            };
            ladder.opponents[place] = (index, style);
            let usual = Self::home(program, index)?;
            let other = match place.checked_sub(OPPONENTS - 2) {
                Some(last) => byte(program, LAST_STAGES + CHARACTERS * last as u32 + who)?,
                None => NONE,
            };
            ladder.stages[place] = if other == NONE { usual } else { other };
            ladder.are_special[place] = other != NONE;
        }
        ladder.beaten = ladder.first();
        Ok(ladder)
    }

    /// The first one who has not been beaten. The last one always comes.
    fn first(&self) -> usize {
        let is_left = |(who, _): &(u8, Style)| self.defeated >> who & 1 == 0;
        self.opponents[..OPPONENTS - 1].iter().position(is_left).unwrap_or(OPPONENTS - 1)
    }

    /// Who comes now, and how they fight.
    pub fn opponent(&self) -> (u8, Style) {
        self.opponents[self.beaten]
    }

    /// Where they fight.
    pub fn stage(&self) -> u8 {
        self.stages[self.beaten]
    }

    /// They are in a stage that is not their own, to which there is no way on the map (`$111`).
    pub fn is_special(&self) -> bool {
        self.are_special[self.beaten]
    }

    /// Nobody comes after the current one.
    pub fn is_last(&self) -> bool {
        self.beaten + 1 == OPPONENTS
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
        // The bosses with another number are the same ones (`0xBBC8`).
        const SAME: [(u8, u8); 4] = [(0x12, 0), (0x13, 0x11), (0x14, 0), (0x17, 0)];
        let who = self.opponent().0;
        let who = SAME.iter().find(|one| one.0 == who).map_or(who, |one| one.1);
        let next = Self { defeated: self.defeated | 1 << who, ..self };
        (!self.is_last()).then(|| Self { beaten: next.first(), ..next })
    }
}
