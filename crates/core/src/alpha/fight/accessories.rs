//! What some characters wear that is drawn apart from them, such as the ribbon of *Ryu*: each frame of theirs says how
//! it is seen with it (`0xB078E` to `0xB22F4`). It only matters for the picture.

use super::{Player, knife::Hand};
use crate::{
    DataError,
    alpha::{
        character::{Style, byte, word},
        scene::{PALETTES, Paint},
        stage::Animation,
    },
    rom::Memory,
};

const AKUMA: u8 = 2;
const CHUN_LI: u8 = 4;
const SODOM: u8 = 6;
const ROSE: u8 = 9;
const BISON: u8 = 10;
const SAGAT: u8 = 11;
const CODY: u8 = 27;
const VEGA: u8 = 28;

/// How many of them a character can have.
const MOST: usize = 2;

/// The animations of the one of each character, or zero.
const LISTS: [u32; 32] = {
    let mut lists = [0; 32];
    let known = [
        (0, 0x14_AE86),
        (1, 0x15_7980),
        (AKUMA, 0x16_19FE),
        (3, 0x16_CB34),
        (CHUN_LI, 0x17_BEFA),
        (5, 0x18_A5D2),
        (SODOM, 0x19_6FB6),
        (7, 0x1A_B486),
        (8, 0x1B_4836),
        (ROSE, 0x1C_0874),
        (BISON, 0x1C_F38A),
        (SAGAT, 0x1E_3CA2),
        (12, 0x1E_DA74),
        (13, 0x1F_6D9A),
        (14, 0x20_44B0),
        (16, 0x22_0FB0),
        (17, 0x23_2030),
        (19, 0x23_2030),
        (25, 0x25_A5C0),
        (CODY, 0x27_6258),
        (VEGA, 0x2B_634E),
    ];
    let mut at = 0;
    while at < known.len() {
        lists[known[at].0 as usize] = known[at].1;
        at += 1;
    }
    lists
};

/// One of them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Accessory {
    /// Which one of its animations is seen, or zero (`$3C`).
    number: u16,
    pub(in crate::alpha) animation: Animation,
    pub(in crate::alpha) x: i16,
    pub(in crate::alpha) y: i16,
    pub(in crate::alpha) looks_right: bool,
    /// Whether it is seen behind them.
    pub(in crate::alpha) is_behind: bool,
    /// It has now the other palette.
    is_other: bool,
    /// It has it in turns, and there are so many steps left with this one.
    is_odd: bool,
    left: u8,
}

/// Those of a player. The last one is the nearest.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Accessories([Accessory; MOST]);

impl Accessories {
    /// Goes on for a step. The other one may have stopped everything.
    pub(super) fn step(
        &mut self,
        program: &Memory,
        player: &Player,
        is_stopped: bool,
    ) -> Result<(), DataError> {
        for (index, one) in self.0.iter_mut().enumerate() {
            one.step(program, player, index, is_stopped)?;
        }
        Ok(())
    }

    /// Those that are seen, from back to front.
    pub(in crate::alpha) fn iter(&self) -> impl Iterator<Item = &Accessory> {
        self.0.iter().filter(|one| one.number != 0)
    }
}

impl Accessory {
    fn step(
        &mut self,
        program: &Memory,
        player: &Player,
        index: usize,
        is_stopped: bool,
    ) -> Result<(), DataError> {
        let character = player.character.index;
        let (list, number) = seen(program, player, index)?;
        if number == 0 {
            self.number = 0;
            return Ok(());
        }
        [self.x, self.y] = [player.column(), player.row()];
        self.looks_right = player.looks_right;
        self.go_with(program, player, number)?;
        if number != self.number {
            self.number = number;
            self.animation = Animation::from(program, list, number.into())?;
            self.is_other = false;
            self.is_odd &= character == ROSE;
            self.left = 3;
        } else {
            self.blink(character);
            // What *Vega* wears is always the same picture.
            if character != VEGA && (character != CODY || !is_stopped) {
                self.animation.step(program)?;
            }
        }
        let [turns, is_behind] = self.animation.mark.map(|one| one != 0);
        if character == ROSE && turns {
            self.looks_right = false;
        }
        self.is_behind = character == CODY && is_behind;
        Ok(())
    }

    /// Some of them are not exactly where the character is.
    fn go_with(&mut self, program: &Memory, player: &Player, number: u16) -> Result<(), DataError> {
        let ahead = |far: i16| if player.looks_right { far } else { -far };
        match player.character.index {
            AKUMA => {
                self.looks_right = false;
                self.x -= if player.looks_right { 5 } else { 0 };
            }
            ROSE => {
                const PLACES: u32 = Memory::encrypted(0xB_0EE6);
                let place = PLACES + 4 * u32::from(number);
                self.x += ahead(word(program, place)? as i16) + player.trembles;
                self.y += word(program, place + 2)? as i16;
            }
            SAGAT if number == 0x10 => self.x -= ahead(0x30),
            CODY | VEGA => self.x += player.trembles,
            _ => {}
        }
        Ok(())
    }

    /// Two of them change of palette all the time.
    fn blink(&mut self, character: u8) {
        match character {
            ROSE => self.is_odd = !self.is_odd,
            BISON if self.animation.mark[1] != 0 => {
                self.is_other = false;
                return;
            }
            BISON => {
                self.left -= 1;
                if self.left == 0 {
                    self.left = 3;
                    self.is_odd = !self.is_odd;
                }
            }
            _ => return,
        }
        self.is_other = self.is_odd;
    }

    pub(in crate::alpha) fn paint(&self, player: &Player) -> Paint {
        Paint::Further(PALETTES * player.side() + u8::from(self.is_other))
    }
}

/// The animations of one of them, and which one is seen now, or zero.
fn seen(program: &Memory, player: &Player, index: usize) -> Result<(u32, u16), DataError> {
    /// In each frame of theirs.
    const FIRST: u32 = 0x12;
    const SECOND: u32 = 0x13;
    const NONE: (u32, u16) = (0, 0);
    let character = player.character.index;
    let list = LISTS.get(usize::from(character)).copied().unwrap_or_default();
    let frame = player.animation.frame.address;
    let is_x = player.character.style == Style::X;
    if list == 0 {
        return Ok(NONE);
    }
    if character == VEGA {
        // Which mask and which claw, for each pair of them.
        const PAIRS: u32 = 0xB_1910;
        const CLAW: u32 = 0x2B_55B0;
        let pair = PAIRS + 4 * u32::from(word(program, frame + FIRST)?);
        let (list, at, is_worn) = match index {
            0 => (list, pair + 2, player.has_mask),
            _ => (CLAW, pair, !player.character.is_bare),
        };
        let number = if pair == PAIRS || !is_worn { 0 } else { word(program, at)? };
        return Ok((list, number));
    }
    let first = u16::from(byte(program, frame + FIRST)?);
    Ok(match (character, index) {
        (CHUN_LI, 1) => (0x17_BF7E, byte(program, frame + SECOND)?.into()),
        (_, 1) => NONE,
        (CHUN_LI, _) if is_x => (0x17_BF3C, first),
        (SODOM, _) if is_x => (0x19_716E, first),
        (BISON, _) if first >= 0x80 => NONE,
        // The knife is not seen if he does not have it.
        (CODY, _) if first < 0xA0 && player.hand != Hand::Holds => NONE,
        _ => (list, first),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_some_characters_wear_something() {
        let with = (0..32).filter(|one| LISTS[*one as usize] != 0);
        assert_eq!(with.count(), 21);
        // *Dhalsim*, *Balrog*, *Cammy*, *Honda*, *Mika* and *Karin* have nothing.
        assert!([15, 21, 22, 24, 26, 29].iter().all(|one| LISTS[*one] == 0));
    }

    #[test]
    fn that_of_rose_changes_in_each_step() {
        let mut one = Accessory::default();
        let seen = [(); 4].map(|()| {
            one.blink(ROSE);
            one.is_other
        });
        assert_eq!(seen, [true, false, true, false]);
    }

    #[test]
    fn that_of_bison_changes_every_three_steps_unless_its_frame_says_no() {
        let mut one = Accessory { left: 3, ..Accessory::default() };
        let seen = [(); 7].map(|()| {
            one.blink(BISON);
            one.is_other
        });
        assert_eq!(seen, [false, false, true, true, true, false, false]);
        one.is_odd = true;
        one.animation.mark[1] = 1;
        one.blink(BISON);
        assert!(!one.is_other);
    }
}
