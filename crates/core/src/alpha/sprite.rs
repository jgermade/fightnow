//! The sprites of the characters, which are lists of blocks of tiles.

use crate::{
    DataError,
    rom::Memory,
    video::{FLIP_X, FLIP_Y, Object},
};
use alloc::vec::Vec;

/// The usual places of the blocks, as an horizontal and a vertical word (`0x229AE`). The sprites only have where they
/// are in this list.
const PLACES: u32 = 0x2_29AE;
/// The ways of writing a sprite that the characters use, of ten that there are (`0x20F84`): this one...
const USUAL: u16 = 6;
/// ...one of single tiles, all with the same attributes...
const SINGLE: u16 = 0;
/// ...one with its own places...
const OWN_PLACES: u16 = 2;
/// ...and one that is not seen.
const UNSEEN: u16 = 0x12;
/// What an object can say with its position.
const POSITION: u16 = 0x3FF;

/// A block of tiles.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Block {
    /// From the sprite.
    pub x: i16,
    /// From the sprite, downwards.
    pub y: i16,
    /// The first tile.
    pub code: u16,
    /// As in [`Object::attributes`]. The palette is one of the five of the character.
    pub attributes: u16,
}

/// The picture of a [frame](super::character::Frame).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sprite {
    /// From the feet.
    pub x: i16,
    /// From the feet, downwards.
    pub y: i16,
    /// The ones in front come first.
    pub blocks: Vec<Block>,
}

impl Sprite {
    /// Reads the one that is at an address (`0x2113A`, `0x20F9A` and `0x21012`).
    pub fn read(program: &Memory, address: u32) -> Result<Self, DataError> {
        let word = |address| program.u16(address).ok_or(DataError { address });
        let kind = match word(address)? {
            kind @ (USUAL | SINGLE | OWN_PLACES) => kind,
            UNSEEN => return Ok(Self { x: 0, y: 0, blocks: Vec::new() }),
            _ => return Err(DataError { address }),
        };
        // The tiles that it takes in all, and how many blocks there are after the first one.
        let (tiles, last) = (u32::from(word(address + 2)?), u32::from(word(address + 4)?));
        let [a, b] = [word(address + 6)?, word(address + 8)?];
        let [x, y] = if kind == USUAL { [a as i16, b as i16] } else { [0; 2] };
        let own = u32::from(a) << 16 | u32::from(b);
        let block = |i| {
            let start = address + 10;
            let (place, code, attributes) = match kind {
                USUAL => {
                    let at = start + 6 * i;
                    (PLACES + u32::from(word(at)?), at + 2, at + 4)
                }
                OWN_PLACES => (own + 4 * i, start + 4 * i, start + 4 * i + 2),
                _ => (own + 4 * i, start + 2 * i, address + 4),
            };
            Ok(Block {
                x: word(place)? as i16,
                y: word(place + 2)? as i16,
                code: word(code)?,
                attributes: word(attributes)?,
            })
        };
        let count = if kind == SINGLE { tiles } else { last + 1 };
        Ok(Self { x, y, blocks: (0..count).map(block).collect::<Result<_, _>>()? })
    }

    /// The objects that draw it with the feet at a place. `flip` has [`FLIP_X`], [`FLIP_Y`], or both, and `part` is that of
    /// the [character](super::character::Character::part).
    pub fn compose(&self, (x, y): (i16, i16), flip: u16, part: u16) -> Vec<Object> {
        // A block that is turned goes to the other side, and its position is still that of its first corner.
        let turn = |own: i16, at: i16, tiles: u16, is_turned: bool| {
            if is_turned { -own - at - 16 * tiles as i16 } else { own + at }
        };
        let compose = |block: &Block| {
            let mut object =
                Object { x: 0, y: 0, code: block.code, attributes: block.attributes ^ flip };
            let left = turn(self.x, block.x, object.columns(), flip & FLIP_X != 0);
            let top = turn(self.y, block.y, object.rows(), flip & FLIP_Y != 0);
            object.x = x.wrapping_add(left) as u16 & POSITION;
            object.y = y.wrapping_add(top) as u16 & POSITION | part;
            object
        };
        self.blocks.iter().map(compose).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn a_sprite_turns_around_the_feet() {
        let mut data = vec![0; PLACES as usize + 8];
        let words = [6_u16, 3, 1, 0xFFD1, 0xFFA2, 4, 0x14, 0, 0, 0x20, 0x0123];
        for (at, word) in data.chunks_exact_mut(2).zip(words) {
            at.copy_from_slice(&word.to_be_bytes());
        }
        data[PLACES as usize + 4..].copy_from_slice(&[0, 0x10, 0, 0x20]);
        let program = Memory::plain(data);
        let sprite = Sprite::read(&program, 0).unwrap();
        assert_eq!(sprite.blocks[0], Block { x: 0x10, y: 0x20, code: 0x14, attributes: 0 });
        let objects = sprite.compose((0x100, 0x100), 0, 0x4000);
        assert_eq!(objects[0], Object { x: 0xE1, y: 0x40C2, code: 0x14, attributes: 0 });
        let objects = sprite.compose((0x100, 0x100), FLIP_X, 0);
        assert_eq!(objects[0], Object { x: 0x10F, y: 0xC2, code: 0x14, attributes: FLIP_X });
        // Two tiles wide.
        let second = Object { x: 0x10F, y: 0xA2, code: 0x20, attributes: 0x0103 };
        assert_eq!(objects[1], second);
        assert_eq!(Sprite::read(&program, 2), Err(DataError { address: 2 }));
    }

    #[test]
    fn a_sprite_can_have_its_own_places() {
        let words =
            [2_u16, 1, 0, 0, 14, 0x14, 0x1000, 0xFFF0, 0xFFE0, UNSEEN, SINGLE, 1, 3, 0, 14, 0x15];
        let data = words.into_iter().flat_map(u16::to_be_bytes).collect();
        let program = Memory::plain(data);
        let sprite = Sprite::read(&program, 0).unwrap();
        let block = Block { x: -0x10, y: -0x20, code: 0x14, attributes: 0x1000 };
        assert_eq!(sprite, Sprite { x: 0, y: 0, blocks: vec![block] });
        assert_eq!(Sprite::read(&program, 18).unwrap().blocks, []);
        let block = Block { x: -0x10, y: -0x20, code: 0x15, attributes: 3 };
        assert_eq!(Sprite::read(&program, 20).unwrap().blocks, [block]);
    }
}
