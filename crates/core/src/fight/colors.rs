//! The colors of the players in *Champion Edition* (`0x96630` there), where everybody has two sets of them.

use super::Fight;
use crate::{
    DataError,
    palette::{Rgb, SPRITE_PALETTES, read},
    rom::{Memory, Program, Table},
};

/// The palettes of the characters: the usual ones, and the others.
const COLORS: [Table; 2] = [Table::champion(0x9_6810), Table::champion(0x9_67F8)];
/// In *Super Street Fighter II* everybody has eight sets, and each player has a place for theirs
/// (`0x93C76` and `0x93CDC` there).
const SUPER_COLORS_AT: u32 = 0x9_3CDC;
const SUPER_COLORS: Table = Table::only_super(SUPER_COLORS_AT);
const SUPER_PLACES: [u16; 2] = [1, 0x10];
/// Where those of a boss are, and those of the second one.
const BOSS: u16 = 0x10;
const SECOND_BOSS: u16 = 1;

fn is_boss(character: u8) -> bool {
    character >= 8
}

/// Where the colors of a character are, if they are not of a boss.
fn usual(character: u8) -> u16 {
    u16::from(character) + 1
}

/// One of the lists of a set of a character in *Super Street Fighter II*, if there are so many.
pub(crate) fn super_colors_at(
    program: &Memory,
    character: u8,
    set: u8,
    list: u8,
) -> Result<Option<u32>, DataError> {
    let word = |address| program.u16(address).ok_or(DataError { address });
    let mut at = SUPER_COLORS_AT;
    for index in [character, set] {
        at += u32::from(word(at + 2 * u32::from(index))?);
    }
    Ok((u16::from(list) < word(at)?).then_some(at + 2 + 32 * u32::from(list)))
}

impl Fight {
    /// The first palette of each player, if it is not the one that their sprites say.
    pub fn other_palettes(&self, program: &Program) -> [Option<u16>; 2] {
        if program.is_super() {
            return SUPER_PLACES.map(Some);
        }
        let characters = [0, 1].map(|index| self.fighters[index].character.index);
        let mut palettes = [None; 2];
        let nobody = self.fighters.iter().all(|fighter| fighter.outfit == 0);
        if self.is_bonus() || characters[0] == characters[1] && nobody {
        } else if characters[0] == characters[1] {
            let palette = if is_boss(characters[0]) {
                SECOND_BOSS
            } else {
                // That of the next character.
                usual((characters[0] + 1) % 8)
            };
            palettes[usize::from(self.fighters[0].outfit == 0)] = Some(palette);
        } else if characters.into_iter().all(is_boss) {
            palettes[1] = Some(SECOND_BOSS);
        }
        palettes
    }

    /// Puts the colors of the players among the palettes of the sprites.
    pub fn dress(
        &self,
        program: &Program,
        palettes: &mut [[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<(), DataError> {
        if !program.is_champion() {
            return Ok(());
        }
        let other = self.other_palettes(program);
        let word = |address| program.u16(address).ok_or(DataError { address });
        let mut load = |list: u32, place: usize| {
            let count = usize::from(word(list)?);
            let places = palettes[place..].iter_mut().take(count);
            for (palette, address) in places.zip((list + 2..).step_by(32)) {
                *palette = read(program, address)?;
            }
            Ok(())
        };
        if program.is_super() {
            for (fighter, place) in self.fighters.iter().zip(SUPER_PLACES) {
                let mut list = program.at(SUPER_COLORS);
                for index in [fighter.character.index, fighter.outfit] {
                    list += u32::from(word(list + 2 * u32::from(index))?);
                }
                load(list, usize::from(place))?;
            }
            return Ok(());
        }
        let same = self.fighters[0].character == self.fighters[1].character;
        for (fighter, other) in self.fighters.iter().zip(other) {
            let character = fighter.character.index;
            let has_others =
                if same && !self.is_bonus() { other.is_some() } else { fighter.outfit != 0 };
            // The usual ones of who is not a boss are already there.
            if fighter.absent || !has_others && !is_boss(character) {
                continue;
            }
            let place = if is_boss(character) { BOSS } else { usual(character) };
            let place = usize::from(other.unwrap_or(place));
            let table = program.at(COLORS[usize::from(has_others)]);
            let list = table + u32::from(word(table + 2 * u32::from(character))?);
            load(list, place)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{BALROG, KEN, RYU, SAGAT, stage},
        rng::Rng,
    };

    fn palettes(characters: [crate::fight::Character; 2], other: [bool; 2]) -> [Option<u16>; 2] {
        let mut fight = Fight::new(characters, stage::BLANKA, Rng::POWER_ON);
        fight.fighters.iter_mut().zip(other).for_each(|(one, other)| one.outfit = other.into());
        fight.other_palettes(&Program::new(alloc::vec::Vec::new()))
    }

    #[test]
    fn only_who_would_share_a_place_goes_to_another() {
        assert_eq!(palettes([RYU, KEN], [false, true]), [None, None]);
        assert_eq!(palettes([RYU, SAGAT], [false, true]), [None, None]);
        assert_eq!(palettes([BALROG, SAGAT], [false, false]), [None, Some(SECOND_BOSS)]);
        // With the same character, who has the other colors goes to those of the next one.
        assert_eq!(palettes([KEN, KEN], [false, true]), [None, Some(6)]);
        assert_eq!(palettes([KEN, KEN], [true, false]), [Some(6), None]);
        assert_eq!(palettes([SAGAT, SAGAT], [true, false]), [Some(SECOND_BOSS), None]);
        // In the first variant nobody has others.
        assert_eq!(palettes([RYU, RYU], [false, false]), [None, None]);
    }

    #[test]
    fn super_has_a_list_of_colors_for_each_of_the_sets_of_everybody() {
        let mut data = alloc::vec![0; 0x10_0000];
        let mut put = |at: u32, value: u16| {
            data[at as usize..][..2].copy_from_slice(&value.to_be_bytes());
        };
        let table = SUPER_COLORS.0 & 0xFF_FFFF;
        // Ryu's own list has two palettes in its second set, and Ken's one in the first one.
        for (at, value) in [(0, 0x40), (0x42, 0x20), (0x60, 2), (0x62, 0x0F00), (0x82, 0x00F0)] {
            put(table + at, value);
        }
        for (at, value) in [(8, 0x100), (0x100, 0x10), (0x110, 1), (0x112, 0x000F)] {
            put(table + at, value);
        }
        let program = Program::super_game(data);
        let mut fight = Fight::new([RYU, KEN], stage::RYU, Rng::POWER_ON);
        fight.fighters[0].outfit = 1;
        let mut palettes = [[[1; 3]; 16]; SPRITE_PALETTES];
        fight.dress(&program, &mut palettes).unwrap();
        let first = |palette: usize| palettes[palette][0];
        assert_eq!((first(1), first(2), first(3)), ([255, 0, 0], [0, 255, 0], [1; 3]));
        assert_eq!((first(0x10), first(0x11)), ([0, 0, 255], [1; 3]));
        assert_eq!(fight.other_palettes(&program), [Some(1), Some(0x10)]);
    }
}
