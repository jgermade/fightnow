//! What a fight asks the sound board for (`0x3470`), which is the same board of *Super Street Fighter II*.

use super::{
    character::{Character, byte, long, word},
    fight::{Players, View},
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

/// What is not of the fight itself: the music, the announcer, and what goes for all of the board.
pub(super) mod orders {
    use super::{Character, DataError, Memory, Order, byte};
    use crate::alpha::character::Style;

    /// All starts again, in silence.
    pub const START: Order = order([0, 0xFF00]);
    pub const STOP_MUSIC: Order = order([0xFFFF, 0xFF07]);
    pub const STOP_ALL: Order = order([0, 0xFF05]);
    pub const FADE_MUSIC: Order = order([0xDA, 0xFF07]);
    /// A talk ends, before the fight or after it.
    pub const TALK_ENDS: Order = order([0x1B4, 0xFF07]);
    pub const LAST_TALK_ENDS: Order = order([0x222, 0xFF07]);
    /// What is heard with the picture that covers the stage after the last blow, and when it ends (`0xAB9A`).
    pub const FINISH: Order =
        Order { sounds: [0, 0xE1], more: 0, group: 7, pan: 0x10, kind: 0x10, detail: [0, 0xC0] };
    pub const FINISH_ENDS: Order = Order { more: 0xFF, ..order([0x200, 0xFF06]) };
    /// The music fades before a fight.
    pub const FADE_SCREEN: Order = order([0xCC, 0xFF07]);
    /// The best players have been seen.
    pub const FADE_RANKING: Order = order([0x444, 0xFF07]);
    /// They have chosen, and their story starts.
    pub const FADE_CHOICE: Order = order([0x888, 0xFF07]);
    /// The music of the round that decides after a draw (`0x96E4`).
    pub const FINAL_MUSIC: Order = track(0x29);

    const fn order(sounds: [u16; 2]) -> Order {
        Order { sounds, more: 0, group: 0, pan: 0, kind: 0, detail: [0; 2] }
    }

    /// The music of a character (`0x3A30`).
    pub fn music(program: &Memory, owner: Character) -> Result<Order, DataError> {
        const MUSIC: u32 = 0x3ABA;
        const SODOM: u8 = 6;
        const OLD_SODOM: u8 = 0x20;
        let is_old = owner.index == SODOM && owner.style == Style::X;
        let index = if is_old { OLD_SODOM } else { owner.index };
        // It is in the program, among the code.
        let number = byte(program, Memory::encrypted(MUSIC + u32::from(index)))?;
        Ok(track(number.into()))
    }

    /// That of the last ones, by their place and their stage, if they have one (`0x3A74`).
    pub fn last_music(
        program: &Memory,
        place: usize,
        stage: u8,
        opponent: u8,
    ) -> Result<Option<Order>, DataError> {
        const MUSIC: u32 = 0x3ABA;
        let number = match (place, stage, opponent) {
            (9, _, 0) => 0x22,
            (8, 0xA, _) => 0x23,
            (8, 2, _) => 0x24,
            _ => return Ok(None),
        };
        let number = byte(program, Memory::encrypted(MUSIC + number))?;
        Ok(Some(track(number.into())))
    }

    /// That of the last *M. Bison*, whom the computer moves (`0x3A64`).
    pub fn bison_music(program: &Memory) -> Result<Order, DataError> {
        const MUSIC: u32 = Memory::encrypted(0x3ADB);
        Ok(track(byte(program, MUSIC)?.into()))
    }

    /// A piece of music by its number.
    pub const fn track(number: u16) -> Order {
        order([0, number])
    }

    /// The announcer.
    pub const fn announcer(number: u16) -> Order {
        Order { pan: 0x10, ..order([0, number]) }
    }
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
        /// That of *Vega* without his claw, whose blows sound like those of the others (`0xB1874`).
        const BARE: u32 = 0x14_1764;
        let list =
            if self.is_bare { BARE } else { long(program, VOICES + 4 * u32::from(self.index))? };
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
    players: &mut Players,
    view: &View,
    orders: &mut Vec<Order>,
) -> Result<(), DataError> {
    for player in players.all_mut() {
        player.say_frame(program)?;
        ask(program, core::mem::take(&mut player.said), view, orders)?;
    }
    Ok(())
}

/// A sound that comes from a column of the picture.
pub(super) fn at_column(program: &Memory, sound: u16, column: i16) -> Result<Order, DataError> {
    let column = column.clamp(0, View::WIDTH - 1);
    let pan = byte(program, Memory::encrypted(PANS + column as u32))?;
    Ok(Order { sounds: [0, sound], pan, ..Order::default() })
}

/// A sound that comes from the middle.
pub(super) fn from_middle(sound: u16) -> Order {
    const MIDDLE: u8 = 0x10;
    Order { sounds: [0, sound], pan: MIDDLE, ..Order::default() }
}

/// Leaves in `orders` some sounds.
pub(super) fn ask(
    program: &Memory,
    said: Vec<Said>,
    view: &View,
    orders: &mut Vec<Order>,
) -> Result<(), DataError> {
    for Said { sound, x, side } in said {
        let sound = sound + if side == 0 { 0 } else { SECOND };
        orders.push(at_column(program, sound, view.place(x))?);
    }
    Ok(())
}
