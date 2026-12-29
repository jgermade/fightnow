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
    /// Who comes before the last one for some characters, if nobody has beaten them yet (`0xD254`).
    guard: Option<u8>,
    /// Which of the lists it has, and which one of the styles.
    lists: [u8; 2],
    /// Everybody who has been beaten, as a bit for each one (`$140`).
    defeated: u32,
}

/// Who can come before the last one, and where they fight: *Balrog*, or *Juni* and *Juli* at once.
const BALROG_STAGE: u8 = 0xA;
const JUNI: u8 = 0x1E;
const JULI: u8 = 0x1F;
const THEIR_STAGE: u8 = 0x15;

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
        const GUARDS: u32 = Memory::encrypted(0xD254);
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
            guard: Some(byte(program, GUARDS + who)?).filter(|guard| *guard != NONE),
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
        self.guard().map_or(self.opponents[self.beaten], |guard| (guard, Style::A))
    }

    /// Who they expect to find, when they do not know yet that somebody else comes before.
    pub fn expected(&self) -> (u8, Style) {
        self.opponents[self.beaten]
    }

    /// Who comes with them at the same time.
    pub fn partner(&self) -> Option<(u8, Style)> {
        self.guard().filter(|guard| *guard == JUNI).map(|_| (JULI, Style::A))
    }

    /// Where they fight.
    pub fn stage(&self) -> u8 {
        match self.guard() {
            Some(JUNI) => THEIR_STAGE,
            Some(_) => BALROG_STAGE,
            None => self.stages[self.beaten],
        }
    }

    /// It is one of the fights that are not like the others (`$13F`).
    pub fn is_against_other(&self) -> bool {
        matches!(self.beaten(), 4 | 8 | 9)
    }

    /// They are in a stage that is not their own, to which there is no way on the map (`$111`).
    pub fn is_special(&self) -> bool {
        self.are_special[self.beaten]
    }

    /// It is the turn of the last one, but somebody else comes before.
    pub fn is_guarded(&self) -> bool {
        self.guard().is_some()
    }

    fn guard(&self) -> Option<u8> {
        self.guard.filter(|one| self.beaten + 1 == OPPONENTS && self.defeated >> one & 1 == 0)
    }

    /// Nobody comes after the current one.
    pub fn is_last(&self) -> bool {
        self.beaten + 1 == OPPONENTS && !self.is_guarded()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::AlphaSet;
    extern crate std;

    #[test]
    #[cfg_attr(
        not(all(has_alpha, has_alpha_key)),
        ignore = "needs the user's ROM set in roms/sfa3.zip"
    )]
    fn somebody_comes_before_the_last_one_only_for_some() {
        const BIRDIE: u8 = 8;
        const KEN: u8 = 1;
        const BALROG: u8 = 0x15;
        const ROSE: u8 = 9;
        let read = |path| std::fs::read(path).unwrap();
        let data = read(env!("FIGHTNOW_ALPHA_ROM_PATH"));
        let keys = [read(env!("FIGHTNOW_ALPHA_KEY_PATH"))];
        let set = AlphaSet::from_zip_with(&data, &keys).unwrap_or_else(|e| panic!("{e}"));
        let count = |who| {
            let mut ladder = Ladder::new(&set.program, who, &mut Random(1)).unwrap();
            let mut fights = 1;
            let mut guard = None;
            while let Some(next) = ladder.next() {
                ladder = next;
                fights += 1;
                if ladder.is_guarded() {
                    assert!(!ladder.is_last());
                    guard = Some((ladder.opponent(), ladder.partner(), ladder.stage()));
                }
            }
            (fights, guard)
        };
        assert_eq!(count(KEN), (OPPONENTS, None));
        assert_eq!(count(BIRDIE), (OPPONENTS + 1, Some(((BALROG, Style::A), None, BALROG_STAGE))));
        let both = ((JUNI, Style::A), Some((JULI, Style::A)), THEIR_STAGE);
        assert_eq!(count(ROSE), (OPPONENTS + 1, Some(both)));
    }
}
