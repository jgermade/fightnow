//! The opponents of who plays alone, one after another (`0xB7B4`).

use super::{
    character::{Style, byte, word},
    fight::Random,
};
use crate::{DataError, rom::Memory};
use alloc::vec::Vec;

/// How many there are in a story.
pub const OPPONENTS: usize = 10;
/// The most that there can be in the other ways.
const MOST: usize = 27;

/// Which opponents they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Way {
    /// Those of the story of a character.
    #[default]
    Story,
    /// Everybody, with a round for each one and the health that is left (`$15D`).
    Survival,
    /// Some of them, each one alone against two (`$168`).
    Together,
}

/// Those of a character. The first ones are at random, with who they have something to settle with in the middle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Ladder {
    opponents: [(u8, Style); MOST],
    /// In whose stage each one of them is.
    stages: [u8; MOST],
    /// The last two are in a stage that is not their own.
    are_special: [bool; MOST],
    /// How many there are.
    length: usize,
    way: Way,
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

/// As the lists have it.
fn style(number: u8) -> Style {
    match number {
        0 => Style::A,
        1 => Style::V,
        _ => Style::X,
    }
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
        Self::of(program, character, lists)
    }

    /// Those of another character after having lost with this one. The lists are the same ones, but everybody comes again (`0x1E77C`).
    pub fn with(self, program: &Memory, character: u8) -> Result<Self, DataError> {
        if self.way != Way::Story {
            return Ok(Self { beaten: 0, defeated: 0, ..self });
        }
        Self::of(program, character, self.lists)
    }

    /// Straight to the last one, as if everybody had been beaten.
    pub fn to_last(self) -> Self {
        Self { beaten: self.length - 1, defeated: !0, ..self }
    }

    /// Everybody, one after another (`0xB914`). Their styles are one of four lists.
    pub fn survival(program: &Memory, random: &mut Random) -> Result<Self, DataError> {
        const LIST: u32 = 0xBD3C;
        const STYLES: u32 = 0xBD58;
        const EACH: u32 = MOST as u32 + 1;
        const LAST_STAGE: u8 = 0xA;
        let styles = STYLES + EACH * u32::from(random.roll() & 3);
        let mut ladder = Self::empty(Way::Survival, MOST, [0; 2]);
        for place in 0..MOST {
            let index = byte(program, LIST + place as u32)?;
            ladder.opponents[place] = (index, style(byte(program, styles + place as u32)?));
            ladder.stages[place] = match index {
                JUNI => THEIR_STAGE,
                _ if place + 1 == MOST => LAST_STAGE,
                _ => Self::home(program, index)?,
            };
        }
        Ok(ladder)
    }

    /// Those who fight alone against two (`0xB9DE`).
    pub fn together(program: &Memory) -> Result<Self, DataError> {
        const LENGTH: usize = 6;
        /// They are written by the program itself, four at once.
        const LIST: [u32; 2] = [0xB9E0, 0xB9E8];
        const STYLES: [u32; 2] = [0xB9F0, 0xB9F8];
        const LAST_STAGE: u8 = 0xA;
        let mut ladder = Self::empty(Way::Together, LENGTH, [0; 2]);
        for place in 0..LENGTH {
            let at = |from: [u32; 2]| {
                byte(program, Memory::encrypted(from[place / 4] + place as u32 % 4))
            };
            let index = at(LIST)?;
            ladder.opponents[place] = (index, style(at(STYLES)?));
            let is_last = place + 1 == LENGTH;
            ladder.stages[place] = if is_last { LAST_STAGE } else { Self::home(program, index)? };
        }
        Ok(ladder)
    }

    fn empty(way: Way, length: usize, lists: [u8; 2]) -> Self {
        Self {
            opponents: [(0, Style::A); MOST],
            stages: [0; MOST],
            are_special: [false; MOST],
            length,
            way,
            beaten: 0,
            guard: None,
            lists,
            defeated: 0,
        }
    }

    fn of(program: &Memory, character: u8, lists: [u8; 2]) -> Result<Self, DataError> {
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
        let mut ladder = Self::empty(Way::Story, OPPONENTS, lists);
        ladder.guard = Some(byte(program, GUARDS + who)?).filter(|guard| *guard != NONE);
        for place in 0..OPPONENTS {
            let index = byte(program, list + place as u32)?;
            let style = style(byte(program, styles + place as u32)?);
            ladder.opponents[place] = (index, style);
            let usual = Self::home(program, index)?;
            let other = match place.checked_sub(OPPONENTS - 2) {
                Some(last) => byte(program, LAST_STAGES + CHARACTERS * last as u32 + who)?,
                None => NONE,
            };
            ladder.stages[place] = if other == NONE { usual } else { other };
            ladder.are_special[place] = other != NONE;
        }
        Ok(ladder)
    }

    /// The first one who has not been beaten. The last one always comes.
    fn first(&self) -> usize {
        let is_left = |(who, _): &(u8, Style)| self.defeated >> who & 1 == 0;
        let last = self.length - 1;
        self.opponents[..last].iter().position(is_left).unwrap_or(last)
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
        let has_both = self.guard() == Some(JUNI)
            || self.way == Way::Survival && self.opponents[self.beaten].0 == JUNI;
        has_both.then_some((JULI, Style::A))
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
        self.way == Way::Story && matches!(self.beaten(), 4 | 8 | 9)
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
        self.guard.filter(|one| self.beaten + 1 == self.length && self.defeated >> one & 1 == 0)
    }

    /// Nobody comes after the current one.
    pub fn is_last(&self) -> bool {
        self.beaten + 1 == self.length && !self.is_guarded()
    }

    /// All of them, in order.
    pub fn opponents(&self) -> Vec<u8> {
        self.opponents[..self.length].iter().map(|(index, _)| *index).collect()
    }

    /// How many there are.
    pub fn length(&self) -> usize {
        self.length
    }

    /// Which ones they are.
    pub fn way(&self) -> Way {
        self.way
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

        // Everybody comes once in the other way, and those two are together.
        let mut ladder = Ladder::survival(&set.program, &mut Random(1)).unwrap();
        let mut seen = std::vec![ladder.opponent().0];
        while let Some(next) = ladder.next() {
            ladder = next;
            seen.push(ladder.opponent().0);
            assert_eq!(ladder.partner().is_some(), seen.last() == Some(&JUNI));
        }
        assert_eq!((seen.len(), seen.last()), (MOST, Some(&10)));
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), MOST);

        // Two have fewer opponents, and only one of them at once.
        let mut ladder = Ladder::together(&set.program).unwrap();
        assert_eq!((ladder.opponent(), ladder.length()), ((5, Style::V), 6));
        while let Some(next) = ladder.next() {
            ladder = next;
            assert!(ladder.partner().is_none() && !ladder.is_special());
        }
        assert_eq!((ladder.beaten(), ladder.opponent(), ladder.stage()), (5, (10, Style::A), 0xA));
    }
}
