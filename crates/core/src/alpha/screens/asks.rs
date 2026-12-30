//! What is seen at the side of who does not play (`0x1FFC8`).

use crate::{
    DataError, alpha::character::word, alpha::scene::OVER_ALL, rom::Memory, video::Object,
};
use alloc::vec::Vec;

/// Those that ask a player to start.
pub const STARTS: u32 = 0xC;
/// Those that say that who plays has only a round with each opponent.
pub const SURVIVES: u32 = 0x23;
/// Those that ask whether they go on, and those that say that it is over.
pub(super) const GOES_ON: u32 = 0xE;
pub(super) const OVER: u32 = 0xF;

/// Some words, at the side of a player.
pub fn words(program: &Memory, side: usize, number: u32) -> Result<Vec<Object>, DataError> {
    const LIST: u32 = 0x2_0038;
    const SIDES: [u16; 2] = [0x70, 0x148];
    const TOP: u16 = 0x2010;
    const FIRST_CODE: u16 = 0x6C00;
    let from = LIST + u32::from(word(program, LIST + 2 * number)?);
    (0..word(program, from)?.into())
        .map(|number: u32| {
            let at = |place: u32| word(program, from + 4 + 6 * number + 2 * place);
            Ok(Object {
                x: (SIDES[side] + at(2)?) | OVER_ALL,
                y: TOP,
                code: FIRST_CODE + at(0)?,
                attributes: at(1)?,
            })
        })
        .collect()
}
