//! What a fight asks the sound board for (`0x3470`), which is the same board of *Super Street Fighter II*.

use super::{
    character::{Character, byte, long, word},
    fight::{Player, View},
};
use crate::{DataError, rom::Memory, sound::second::Order};
use alloc::vec::Vec;

/// The voices of each character: a list with a sound for each language, in eight bytes.
const VOICES: u32 = 0xD_F812;
/// From the left to the right, for each column of the picture (`0x32F0`).
const PANS: u32 = 0x32F0;
/// The other sounds of a character start here (`0x3E7A`).
const OWN: u32 = 0x3E7A;
/// The second player has the same sounds in another place, so that both can be heard at once.
const SECOND: u16 = 0x500;

/// Sounds that everybody has.
pub(super) mod common {
    /// They come to the floor. The heavy ones have the next number.
    pub const LAND: u16 = 0x230;
    /// They stay on it.
    pub const LIE: u16 = 0x232;
    /// They fall on it.
    pub const FALL: u16 = 0x233;
    /// Those who have been beaten have others.
    pub const BEATEN: u16 = 3;
    pub const SHINE: u16 = 0x23C;
    pub const HOLD: u16 = 0x23E;
    pub const DIZZY: u16 = 0x241;
    /// They burn, or something like that.
    pub const BURN: u16 = 0x242;
    /// All stops because of a super combo: this one is for style A, and those around it for the others.
    pub const FREEZE: u16 = 0x24E;
    pub const EXPLODES: u16 = 0x264;
    /// The meter is full.
    pub const FULL: u16 = 0x24C;
}

impl Character {
    /// Whether it sounds when they walk or fall.
    pub(super) fn is_heavy(self) -> bool {
        const HEAVY: u32 = 0x321_0D40;
        HEAVY >> self.index & 1 != 0
    }

    /// One of the sounds of their voice list, if there is one.
    pub(super) fn voice(self, program: &Memory, number: u8) -> Result<Option<u16>, DataError> {
        const BYTES: u32 = 8;
        let list = long(program, VOICES + 4 * u32::from(self.index))?;
        Ok(Some(word(program, list + BYTES * u32::from(number))?).filter(|sound| *sound != 0))
    }

    /// One of the voices that all of them have: see [`voices`].
    pub(super) fn own_voice(self, program: &Memory, number: u16) -> Result<u16, DataError> {
        // It is in the program, among the code.
        let at = Memory::encrypted(OWN + 2 * u32::from(self.index));
        Ok(word(program, at)? + number)
    }
}

/// The voices that all of the characters have.
pub(super) mod voices {
    pub const BEATEN: u16 = 0;
    /// One of two.
    pub const HURT: u16 = 1;
    pub const THROWN: u16 = 3;
    /// They have been beaten, and the round goes on.
    pub const BEATEN_BEFORE: u16 = 4;
    pub const GUARD_BREAKS: u16 = 5;
    pub const RECOVERS: u16 = 6;
}

/// Something that a player makes sound where they are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Said {
    /// Its number.
    pub sound: u16,
    /// The column.
    pub x: i16,
    /// Who makes it.
    pub side: u8,
}

/// Leaves in `orders` what the players have made sound.
pub(super) fn collect(
    program: &Memory,
    players: &mut [Player; 2],
    view: &View,
    orders: &mut Vec<Order>,
) -> Result<(), DataError> {
    for player in players {
        player.say_frame(program)?;
        ask(program, core::mem::take(&mut player.said), view, orders)?;
    }
    Ok(())
}

/// Leaves in `orders` some sounds.
pub(super) fn ask(
    program: &Memory,
    said: Vec<Said>,
    view: &View,
    orders: &mut Vec<Order>,
) -> Result<(), DataError> {
    for Said { sound, x, side } in said {
        let column = (x - view.x).clamp(0, View::WIDTH - 1);
        let pan = byte(program, Memory::encrypted(PANS + column as u32))?;
        let sound = sound + if side == 0 { 0 } else { SECOND };
        orders.push(Order { sounds: [0, sound], pan, ..Order::default() });
    }
    Ok(())
}
