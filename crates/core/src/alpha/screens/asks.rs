//! What is seen at the side of who does not play (`0x1FFC8`).

use crate::{
    DataError, alpha::character::word, alpha::scene::OVER_ALL, rom::Memory, video::Object,
};
use alloc::vec::Vec;

/// The words that ask a player to start.
pub fn ask(program: &Memory, side: usize) -> Result<Vec<Object>, DataError> {
    /// All the words that there are, and which ones these are.
    const LIST: u32 = 0x2_0038;
    const START: u32 = 0xC;
    const SIDES: [u16; 2] = [0x70, 0x148];
    const TOP: u16 = 0x2010;
    const FIRST_CODE: u16 = 0x6C00;
    let from = LIST + u32::from(word(program, LIST + 2 * START)?);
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
