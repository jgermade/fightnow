//! The colors of the players in *Champion Edition* (`0x96630` there), where everybody has two sets of them.

use super::Fight;
use crate::{
    DataError,
    palette::{Rgb, SPRITE_PALETTES, read},
    rom::{Program, Table},
};

/// The palettes of the characters: the usual ones, and the others.
const COLORS: [Table; 2] = [Table::champion(0x9_6810), Table::champion(0x9_67F8)];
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

impl Fight {
    /// The first palette of each player, if it is not the one that their sprites say.
    pub fn other_palettes(&self) -> [Option<u16>; 2] {
        let characters = [0, 1].map(|index| self.fighters[index].character.index);
        let mut palettes = [None; 2];
        let nobody = self.fighters.iter().all(|fighter| !fighter.other_colors);
        if self.is_bonus() || characters[0] == characters[1] && nobody {
        } else if characters[0] == characters[1] {
            let palette = if is_boss(characters[0]) {
                SECOND_BOSS
            } else {
                // That of the next character.
                usual((characters[0] + 1) % 8)
            };
            palettes[usize::from(!self.fighters[0].other_colors)] = Some(palette);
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
        let other = self.other_palettes();
        let same = self.fighters[0].character == self.fighters[1].character;
        for (fighter, other) in self.fighters.iter().zip(other) {
            let character = fighter.character.index;
            let has_others =
                if same && !self.is_bonus() { other.is_some() } else { fighter.other_colors };
            // The usual ones of who is not a boss are already there.
            if fighter.absent || !has_others && !is_boss(character) {
                continue;
            }
            let place = if is_boss(character) { BOSS } else { usual(character) };
            let place = usize::from(other.unwrap_or(place));
            let table = program.at(COLORS[usize::from(has_others)]);
            let word = |address| program.u16(address).ok_or(DataError { address });
            let list = table + u32::from(word(table + 2 * u32::from(character))?);
            let count = usize::from(word(list)?);
            let places = palettes[place..].iter_mut().take(count);
            for (palette, address) in places.zip((list + 2..).step_by(32)) {
                *palette = read(program, address)?;
            }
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
        fight.fighters.iter_mut().zip(other).for_each(|(one, other)| one.other_colors = other);
        fight.other_palettes()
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
}
