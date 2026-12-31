//! Which blow comes out of each button.
//!
//! Nearly all of them follow the same rule. The blows that some characters have with the stick at a side, or in their own
//! way, are not here yet.

use crate::{
    DataError,
    alpha::character::{Character, Style, word},
    rom::Memory,
};

/// The buttons of a player: from the least significant bit, three punches, and from the fifth one, three kicks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Buttons(pub u8);

impl Buttons {
    const ALL: u8 = 0x77;
    pub(super) const WEAK_PUNCH: u8 = 1;
    const STRONG_PUNCH: u8 = 4;
    const WEAK: u8 = 0x11;
    pub(super) const MEDIUM_KICK: u8 = 0x20;
    pub(super) const STRONG_KICK: u8 = 0x40;

    /// The blow that comes out of them. A punch goes before a kick, and a weak one before a strong one (`0x2B216`).
    pub(super) fn blow(self, is_low: bool) -> Option<Blow> {
        let bit = (self.0 & Self::ALL).trailing_zeros() as u8;
        (bit < 8).then_some(Blow { is_low, is_kick: bit >= 4, strength: bit % 4 })
    }

    /// Changes a weak blow into another one, before it ends (`0x2EC28`).
    pub(super) fn repeat(self, blow: Blow, style: Style, is_low: bool) -> Option<Blow> {
        if self.0 & Self::WEAK == 0 {
            return None;
        }
        let is_kick = self.0 & Self::WEAK_PUNCH == 0;
        Some(if style == Style::X && is_kick && self.0 & Self::STRONG_PUNCH != 0 {
            Blow { is_low, is_kick: false, strength: 2 }
        } else {
            Blow { is_low, is_kick, ..blow }
        })
    }
}

/// A punch or a kick.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Blow {
    /// Crouched.
    pub is_low: bool,
    /// A kick, and not a punch.
    pub is_kick: bool,
    /// 0 is the weakest one, and 2 the strongest one.
    pub strength: u8,
}

/// How a character of style V chooses between the two blows that a button has. The others do it with the distance.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Choice {
    /// With the stick: the near one when it is at the back.
    Back,
    /// The near one unless it is at the back.
    NotBack,
    /// The near one when it is at the front.
    Forward,
    /// As with [`Back`](Self::Back), but the kicks are always the near ones.
    BackAndNearKicks,
    /// With the distance too.
    Distance,
}

/// The blows of a character that are not the same for all of them.
struct Normals {
    /// Where the distances for the three punches and the three kicks are. Zero is for those who have only the near ones.
    near: [u32; 2],
    choice: Choice,
    /// The blows without a far one: a bit for each punch, and then for each kick.
    single: u8,
}

const fn normals(punches: u32, kicks: u32, choice: Choice, single: u8) -> Normals {
    Normals { near: [punches, kicks], choice, single }
}

const RYU: Normals = normals(0x3_446C, 0x3_4588, Choice::Back, 0);

/// They are inside of the program of each one (`0xDCB92`).
const NORMALS: [Normals; 32] = [
    RYU,
    normals(0x3_5D88, 0x3_5E5E, Choice::Back, 0b001_000),
    normals(0x3_798E, 0x3_7A8A, Choice::Back, 0),
    normals(0x3_A40A, 0x3_A4C6, Choice::BackAndNearKicks, 0),
    normals(0x3_BF9C, 0x3_BFA2, Choice::Back, 0),
    normals(0, 0x3_DE4A, Choice::Back, 0b000_111),
    normals(0x3_F3A2, 0x3_F42A, Choice::Back, 0b100_000),
    normals(0x4_1744, 0x4_192C, Choice::Back, 0),
    normals(0x4_3302, 0x4_3448, Choice::Back, 0),
    normals(0x4_4FB8, 0x4_5068, Choice::Back, 0),
    normals(0x4_734A, 0x4_73CA, Choice::Back, 0),
    normals(0x4_8FF4, 0x4_907C, Choice::Back, 0b010_000),
    normals(0, 0, Choice::Back, 0b111_111),
    normals(0x4_D4F2, 0x4_D5A8, Choice::Back, 0),
    normals(0x4_F68C, 0x4_F722, Choice::Back, 0),
    // Dhalsim has another rule.
    normals(0, 0, Choice::Back, 0b111_111),
    normals(0x5_4260, 0x5_4382, Choice::NotBack, 0),
    normals(0x5_6E2A, 0x5_6E30, Choice::Back, 0),
    RYU,
    normals(0x5_6FF8, 0x5_6FFE, Choice::Back, 0),
    RYU,
    normals(0, 0, Choice::Back, 0b111_111),
    normals(0x5_AED6, 0x5_AF4C, Choice::Back, 0),
    RYU,
    normals(0x5_DEDE, 0x5_DF94, Choice::Forward, 0),
    normals(0x5_FFDE, 0x6_005C, Choice::Back, 0),
    normals(0x6_1FBA, 0x6_20BE, Choice::Back, 0),
    normals(0x6_5404, 0x6_552C, Choice::Distance, 0),
    normals(0x6_79D6, 0, Choice::Back, 0b111_000),
    normals(0x6_9ECE, 0x6_9F5A, Choice::Distance, 0),
    normals(0x6_B8E0, 0x6_B966, Choice::Distance, 0),
    normals(0x6_F31C, 0x6_F3A2, Choice::Distance, 0),
];

const ZANGIEF: u8 = 16;
const GEN: u8 = 17;
/// The other way of fighting of the same one.
const OTHER_GEN: u8 = 19;
const KARIN: u8 = 29;

/// What somebody does with what their frames say of how far they step.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Steps {
    /// Nothing.
    Never,
    /// They step that far when the frame starts.
    Once,
    /// They go on at another speed while there is one.
    Always,
}

/// Where the stick is when a blow starts.
#[derive(Clone, Copy)]
pub(super) struct Side {
    pub(super) is_forward: bool,
    pub(super) is_back: bool,
    /// The computer always chooses with the distance.
    pub(super) is_ignored: bool,
}

impl Blow {
    /// The animation of the fourth list for somebody who is on the floor, and this far from the other one.
    pub(super) fn animation(
        self,
        program: &Memory,
        character: Character,
        side: Side,
        distance: i16,
    ) -> Result<u8, DataError> {
        const LOW: u8 = 0xC;
        if self.is_low {
            return Ok(LOW + self.number());
        }
        const GEN_IN_STYLE_X: Normals = normals(0x5_6F22, 0x5_6F28, Choice::Back, 0);
        let normals = if (character.index, character.style) == (GEN, Style::X) {
            &GEN_IN_STYLE_X
        } else {
            &NORMALS[usize::from(character.index % 32)]
        };
        let choice = if character.style == Style::V && !side.is_ignored {
            normals.choice
        } else {
            Choice::Distance
        };
        let is_near = normals.single >> self.number() & 1 != 0
            || match choice {
                Choice::Back => side.is_back,
                Choice::BackAndNearKicks => side.is_back || self.is_kick,
                Choice::NotBack => !side.is_back,
                Choice::Forward => side.is_forward,
                Choice::Distance => {
                    let table = normals.near[usize::from(self.is_kick)];
                    let at = table + 2 * u32::from(self.strength);
                    distance as u16 <= word(program, Memory::encrypted(at))?
                }
            };
        Ok(2 * self.number() + u8::from(!is_near))
    }

    /// How far *Ken* steps when this one starts.
    pub(super) fn first_step(self, character: Character, animation: u8) -> i16 {
        const KEN: u8 = 1;
        const FAR_STRONG_KICK: u8 = 0xB;
        if character.index == KEN && !self.is_low && animation == FAR_STRONG_KICK { 16 } else { 0 }
    }

    /// Whether their frames say how far they step with this blow.
    pub(super) fn steps(self, character: Character) -> Steps {
        match (character.index, character.style) {
            (KARIN, _) | (GEN, Style::X) if !self.is_low => Steps::Once,
            (OTHER_GEN, _) => Steps::Once,
            (ZANGIEF, _) if !self.is_low && !self.is_kick => Steps::Always,
            _ => Steps::Never,
        }
    }

    /// The one for somebody in the air, who jumped to a side or not.
    pub(super) fn animation_in_air(self, is_to_a_side: bool) -> u8 {
        (if is_to_a_side { 0x18 } else { 0x12 }) + self.number()
    }

    /// From 0 to 5.
    pub(super) fn number(self) -> u8 {
        self.strength + if self.is_kick { 3 } else { 0 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_punch_goes_before_a_kick_and_a_weak_one_before_a_strong_one() {
        let blow = |bits| Buttons(bits).blow(false).map(|one| (one.is_kick, one.strength));
        assert_eq!(blow(0), None);
        assert_eq!(blow(0b0110_0100), Some((false, 2)));
        assert_eq!(blow(0b0110_0000), Some((true, 1)));
        assert_eq!(blow(0b1000_1000), None, "they are not buttons");
    }

    #[test]
    fn a_weak_blow_can_become_another_one() {
        let blow = Blow { is_low: false, is_kick: false, strength: 0 };
        let repeat = |bits, style| Buttons(bits).repeat(blow, style, true);
        assert_eq!(repeat(0b10, Style::A), None);
        assert_eq!(repeat(0b1_0000, Style::A), Some(Blow { is_low: true, is_kick: true, ..blow }));
        assert_eq!(
            repeat(0b1_0100, Style::X),
            Some(Blow { is_low: true, is_kick: false, strength: 2 })
        );
    }

    #[test]
    fn style_v_chooses_with_the_stick() {
        let program = Memory::plain(alloc::vec![0; 0x7_0000]);
        let blow = Blow { is_low: false, is_kick: true, strength: 1 };
        let animation = |index, is_back, is_forward| {
            let character = Character { index, style: Style::V, is_bare: false };
            blow.animation(&program, character, Side { is_forward, is_back, is_ignored: false }, 50)
                .unwrap()
        };
        assert_eq!([animation(0, true, false), animation(0, false, false)], [8, 9]);
        assert_eq!([animation(16, true, false), animation(16, false, true)], [9, 8]);
        assert_eq!([animation(24, false, true), animation(24, false, false)], [8, 9]);
        // Nobody is so near, as the table is empty.
        assert_eq!([animation(27, true, false), animation(12, false, true)], [9, 8]);
    }
}
