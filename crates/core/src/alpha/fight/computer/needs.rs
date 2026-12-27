//! What each special move needs so that the computer does it, and the conditions of its scripts.

use super::{Computer, OTHER_GEN, Player, Random, Sight, Style, Way};
use crate::{
    DataError,
    alpha::{
        character::byte,
        fight::moves::{HEALS, SPIN},
    },
    rom::Memory,
};

const ANY: u16 = 0;
/// It never does it, or only with a partner that is not here.
const NEVER: u16 = 1;
/// Styles that can.
const NOT_X: u16 = 1 << 1;
const NOT_V: u16 = 1 << 2;
const NOT_A: u16 = 1 << 3;
const ONLY_A: u16 = NOT_X | NOT_V;
const ONLY_X: u16 = NOT_A | NOT_V;
const ONLY_V: u16 = NOT_X | NOT_A;
/// What there has to be of the meter: a level, more than that, or all of it.
const LEVEL: u16 = 1 << 4;
const MORE: u16 = 1 << 5;
const WHOLE: u16 = 1 << 6;
const HALF: u16 = 1 << 13;
/// Somebody else at their side, who can also do something.
const PARTNER: u16 = 1 << 14;
const FREE: u16 = 1 << 15;
/// Nothing that they have thrown is still there.
const NO_SHOT: u16 = 1 << 7;
const IN_AIR: u16 = 1 << 8;
const ON_FLOOR: u16 = 1 << 9;
/// They can still provoke the other one, or style V is active.
const TAUNTS: u16 = 1 << 10;
const OR_ACTIVE: u16 = 1 << 11;
/// It cannot stop a blow, unless style V is active.
const NOT_STOPS: u16 = 1 << 12;

/// For each character, each of its moves in the order of its numbers, which are even (`0xDF412`).
#[rustfmt::skip]
const NEEDS: [&[u16]; 32] = [
    &[ANY, NO_SHOT, ANY, IN_AIR, LEVEL | NO_SHOT, ONLY_A | LEVEL, TAUNTS, ANY, ANY, NOT_X, NO_SHOT, ONLY_A | WHOLE],
    &[ANY, NO_SHOT, ANY, IN_AIR, ONLY_A | LEVEL, LEVEL, NOT_X | NOT_STOPS, TAUNTS | NOT_X | NOT_STOPS, ANY, ANY, NOT_X | NOT_STOPS, ONLY_A | WHOLE],
    &[ANY, NO_SHOT, ANY, IN_AIR, NO_SHOT | IN_AIR, ONLY_A | LEVEL | NO_SHOT, ANY, ONLY_A | LEVEL, ANY, ONLY_A | LEVEL | IN_AIR | NO_SHOT, NO_SHOT, NOT_V | WHOLE, TAUNTS | NOT_X | NOT_STOPS, NOT_X | NOT_STOPS, ANY, WHOLE],
    &[ANY, NO_SHOT, ONLY_A | LEVEL, LEVEL, ONLY_A | NO_SHOT | LEVEL, ANY, TAUNTS, ANY, ANY, NOT_X | NOT_STOPS],
    &[ANY, NOT_X, ONLY_X, ONLY_X, NOT_X | NO_SHOT, ANY, NOT_V | LEVEL, ONLY_A | LEVEL, ONLY_A | LEVEL, TAUNTS],
    &[NOT_X, ANY, ANY, ANY, ONLY_A | LEVEL, LEVEL, LEVEL, TAUNTS, ANY, HALF],
    &[ANY, NOT_V | LEVEL, ANY, ONLY_A | LEVEL, NOT_X, ANY, ON_FLOOR, TAUNTS, NOT_X, ONLY_V | HALF, ANY, ANY, ANY, ANY],
    &[ANY, ANY, ONLY_A | LEVEL, ANY, ANY, ONLY_A | LEVEL, ANY, TAUNTS, ANY, ANY, NOT_V | WHOLE],
    &[ANY, ANY, ANY, ONLY_A | MORE, NOT_V | MORE, NOT_X, ANY, NOT_X, ANY, ANY],
    &[NO_SHOT, ANY, ANY, NOT_X, NOT_V | LEVEL, ONLY_A | LEVEL | NO_SHOT, ONLY_A | LEVEL, TAUNTS | OR_ACTIVE, NOT_X, ANY, ANY],
    &[ANY, ANY, NOT_X | NO_SHOT, NOT_X, ONLY_A | LEVEL, NOT_V | LEVEL, ANY, NOT_X, NOT_X, NOT_X, ANY],
    &[ANY, NO_SHOT, NO_SHOT, ANY, ONLY_A | LEVEL, LEVEL, ONLY_A | LEVEL | NO_SHOT, ANY, ANY, TAUNTS, ANY],
    &[ANY, NO_SHOT, ANY, ANY, ONLY_A | NO_SHOT | LEVEL, LEVEL, ONLY_A | LEVEL, ANY, ANY, ANY, ANY, LEVEL, ANY, ANY, NEVER],
    &[NO_SHOT, ANY, ANY, ANY, ANY, ANY, ONLY_A | LEVEL, LEVEL, ONLY_A | LEVEL, TAUNTS, ANY, IN_AIR],
    &[NO_SHOT, ANY, NEVER, NOT_X | NOT_STOPS, NEVER, ONLY_A | LEVEL, NOT_V | LEVEL, ANY, NOT_X | TAUNTS | OR_ACTIVE, NOT_X, NOT_X, ANY, ANY, ANY, NEVER],
    &[NOT_X, NO_SHOT, NO_SHOT, NO_SHOT, ANY, LEVEL, NOT_X | ON_FLOOR, ONLY_A | LEVEL | NO_SHOT, ONLY_A | LEVEL, LEVEL, NOT_X | TAUNTS, NOT_X | TAUNTS, LEVEL | NO_SHOT, ONLY_A | LEVEL | NO_SHOT],
    &[ANY, TAUNTS, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ONLY_A | LEVEL, LEVEL],
    &[ANY, ANY, ANY, NOT_X, ONLY_A | LEVEL, NOT_V | LEVEL, NOT_V | LEVEL, ONLY_A, NOT_X, TAUNTS, ANY, ANY, ANY],
    &[],
    &[ANY, ANY, ANY, NOT_X, ONLY_A | LEVEL, NOT_V | LEVEL, NOT_V | LEVEL, ONLY_A, NOT_X, TAUNTS, ANY, ANY, ANY],
    &[],
    &[ANY, ANY, ANY, ANY, ANY, ANY, TAUNTS, ANY, ANY, LEVEL, ONLY_A | WHOLE, LEVEL],
    &[TAUNTS | OR_ACTIVE, ANY, ANY, ANY, ANY, ANY, LEVEL, ANY, ONLY_A | LEVEL, IN_AIR, ONLY_A | LEVEL, ONLY_A | LEVEL, ONLY_V],
    &[],
    &[ANY, LEVEL, ONLY_A | LEVEL, ANY, ANY, ANY, ANY, ANY, ANY, ONLY_A | WHOLE],
    &[NOT_STOPS, NOT_STOPS, ANY, ANY, ANY, LEVEL, ANY, ANY, ONLY_A | LEVEL, TAUNTS, ANY, ANY],
    &[ANY, ANY, ANY, ANY, LEVEL, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ONLY_A | LEVEL, ONLY_A | LEVEL, ANY],
    &[NEVER, NEVER, NEVER, NEVER, ANY, ON_FLOOR, ANY, ANY, ANY, ANY, NOT_X | LEVEL, NOT_X | LEVEL, ONLY_A | LEVEL, ONLY_A | LEVEL, ANY, ONLY_X | WHOLE],
    &[ANY, ANY, ANY, ANY, ANY, ANY, ANY, ANY, ANY, NOT_V | LEVEL, NOT_V | LEVEL, ANY, ONLY_V, ONLY_A | LEVEL, ONLY_A | WHOLE, ANY],
    &[LEVEL, ANY, ANY, ANY, ANY, ANY, TAUNTS | OR_ACTIVE, ANY, LEVEL, LEVEL, ANY, ANY, ANY],
    &[ANY, ANY, ANY, NEVER, ANY, NEVER, ONLY_A | LEVEL, FREE, NEVER, NEVER, NEVER, NEVER, ANY, NEVER, PARTNER | ONLY_A | WHOLE, NOT_V | LEVEL, NEVER, FREE | ONLY_A | LEVEL, NEVER, NEVER, NEVER, TAUNTS],
    &[ANY, ANY, ANY, ON_FLOOR, NEVER, ANY, ONLY_A | LEVEL, ANY, ANY, IN_AIR, NEVER, ANY, NEVER, NEVER, PARTNER | ONLY_A | WHOLE, NEVER, NEVER, FREE | ONLY_A | LEVEL, NEVER, NOT_V | LEVEL, NEVER, TAUNTS],
];

impl Player {
    /// Whether the special move that has been asked for can be done. Some of them change it (`0x3289C`).
    pub(super) fn prepare(
        &mut self,
        program: &Memory,
        computer: &mut Computer,
    ) -> Result<bool, DataError> {
        const A_LEVEL: u8 = 0x30;
        const ALL: u8 = 0x90;
        /// The *M. Bison* of the computer is always the last one of the game.
        const LAST_BISON: u8 = 10;
        let who = self.character.index;
        let id = computer.blow.special;
        let needs = NEEDS[usize::from(who % 32)].get(usize::from(id / 2)).copied();
        let Some(needs) = needs else { return Ok(false) };
        if who == LAST_BISON && matches!(id, 8 | 0xA) {
            return Ok(self.meter >= ALL);
        }
        let has = |bit: u16| needs & bit != 0;
        let style = self.character.style;
        let is_active = self.shadows.is_some();
        let fails = has(NEVER)
            || has(NOT_X) && style == Style::X
            || has(NOT_V) && style == Style::V
            || has(NOT_A) && style == Style::A
            || has(LEVEL) && self.meter < A_LEVEL
            || has(HALF) && self.meter < super::HALF
            || has(MORE) && self.meter <= A_LEVEL
            || has(WHOLE) && self.meter < ALL
            || has(NO_SHOT) && self.shots != 0
            || has(IN_AIR) && !self.is_in_air
            || has(ON_FLOOR) && self.is_in_air
            || has(TAUNTS) && self.taunts == 0 && !(has(OR_ACTIVE) && is_active)
            || has(NOT_STOPS) && self.stops_for[0] != 0 && !is_active
            || has(PARTNER) && self.partner.is_none()
            || has(FREE) && !self.has_free_partner(program)?;
        Ok(!fails && self.prepare_own(computer, who, id))
    }

    fn prepare_own(&mut self, computer: &mut Computer, who: u8, id: u8) -> bool {
        let style = self.character.style;
        let up = self.row().wrapping_sub((super::super::FLOOR >> 16) as i16);
        let falls = self.motion.y < 0;
        let blow = &mut computer.blow;
        blow.goes_back = false;
        match (who, id) {
            // Two ways to do it, which are told as the stick is.
            (4 | 17 | 19, 0) | (5, 0xA | 0xC) | (8, 2) if who != OTHER_GEN => {
                blow.is_kick = blow.stick != 0;
            }
            (2, 8) => return up > 0x30,
            // Only while they get up, with style X.
            (4, 0xA) => return style != Style::X,
            (6, 0) => blow.strength = 2,
            // The worst ones climb the cage first.
            (28, 6 | 0x14) if self.has_cage && computer.level < 0x10 => blow.special = 0x1E,
            (6 | 15, 0xC) | (27, 0xA) => return false,
            (2 | 10, 0x10) | (10, 6) | (15, 0) => {
                blow.goes_back = computer.way != 0;
            }
            (11, 0) if style == Style::X => blow.special = 0x18,
            (17, 4) => return style == Style::A,
            (17, 6 | 0xC | 0xE) => return false,
            (OTHER_GEN, 0 | 2 | 8 | 0xA) => return false,
            (OTHER_GEN, 0xE) => return self.meter >= 5,
            (22, 6) => return !self.is_in_air || !falls,
            (22 | 30 | 31, 0x12) => {
                let high = if falls { 0x58 } else { 0x40 };
                return self.way == Way::Forward && up > high;
            }
            (28, 0x1C) => return !self.character.is_bare,
            (30, 0xE) => self.lead(HEALS),
            (30 | 31, 0x22) => self.lead(SPIN),
            _ => {}
        }
        true
    }

    /// Whether one of the conditions of the scripts is so (`0x3140C`).
    pub(super) fn meets(
        &self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        /// What is known of each projectile: how it goes.
        const SHOTS: u32 = 0x3_1804;
        let program = sight.program;
        let which = computer.word(program)? / 2;
        let number = if super::HAS_NUMBER >> which & 1 != 0 { computer.word(program)? } else { 0 };
        let other = sight.other;
        let distance = self.distance as u16;
        let is_rising = sight.is_flying() && other.motion.y >> 16 >= 0;
        let shot = sight.shot();
        let how_it_goes = |shot: &super::Shot| {
            let place = 16 * u32::from(shot.kind[0]) + u32::from(shot.number / 2);
            byte(program, SHOTS + place)
        };
        let style = self.character.style;
        Ok(match which {
            0 => distance <= number,
            1 => distance >= number,
            2 => random.roll() & 1 == 0,
            3 if style == Style::A && !super::has_whole_meter(self.character.index) => {
                u16::from(self.meter) >= number
            }
            3 => self.meter == 0x90,
            4 => sight.is_flying(),
            5 => other.is_low,
            6 => other.harm.has_fallen,
            7 => shot.is_some_and(|shot| shot.numbers()[0] == 2),
            8 => match shot {
                Some(shot) => self.far_from(program, shot)? <= number,
                None => false,
            },
            9 => match shot {
                Some(shot) => self.far_from(program, shot)? >= number,
                None => true,
            },
            10 => self.fears(sight)?,
            11 => sight.is_flying() && other.way == Way::Forward,
            12 => sight.is_flying() && other.way == Way::None,
            13 => sight.is_flying() && other.way == Way::Back,
            14 => other.is_open(program)?,
            15 => computer.level <= (number & 0x1F) as u8,
            16 => computer.level >= (number & 0x1F) as u8,
            17 => self.shots == 0,
            18 => (other.health as u16) < number,
            19 => self.health > other.health,
            20 => is_rising,
            21 => !is_rising,
            22 => sight.rows_up() as u16 <= number,
            23 => sight.rows_up() as u16 >= number,
            24 => match shot {
                Some(shot) => matches!(how_it_goes(shot)?, 0 | 4),
                None => true,
            },
            25 => match shot {
                Some(shot) => how_it_goes(shot)? > 2,
                None => false,
            },
            26 => (self.health as u16) < number,
            27 => random.roll() & 3 == 0,
            28 => u16::from(other.character.index) == number & 0xFF,
            29 => u16::from(self.character.index) == number & 0xFF,
            30 => self.has_hit,
            31 => style == Style::A,
            32 => style != Style::A,
            33 => style == Style::X,
            34 => style != Style::X,
            35 => style == Style::V,
            36 => style != Style::V,
            37 => self.has_hit && !self.was_guarded,
            38 => self.shadows.is_some(),
            _ => return Err(DataError { address: computer.next }),
        })
    }
}
