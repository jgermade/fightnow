//! Reader for the traces that `tools/mame/dump.lua` writes when `FN_TRACE` is set.

use fightnow_core::{
    palette::{Rgb, SPRITE_PALETTES, decode_color},
    video::Object,
};
use std::ops::Range;

pub use fightnow_core::video::{SCREEN, SCREEN_ORIGIN};

const RAM_START: u32 = 0xFF_8000;
const RAM: Range<usize> = 8..0x6008;
const LISTS: [Range<usize>; 2] = [0x6008..0x6808, 0x6808..0x7008];
const PALETTES: Range<usize> = 0x7008..0x7408;
const PICTURE: Range<usize> = 0x7408..0x7408 + SCREEN.0 * SCREEN.1 * 4;
const RECORD: usize = PICTURE.end;

/// State of the machine at the end of a frame.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    data: &'a [u8],
    champion: bool,
}

/// In *Champion Edition* what the game keeps in the work RAM is a bit before. From each of these addresses of *The World
/// Warrior* on, by how much. `tools/mame/dump.lua` has the same.
const MOVED: [(u32, u32); 8] = [
    (0xFF_802A, 4),
    (0xFF_83C6, 8),
    (0xFF_89CA, 0xC),
    (0xFF_8ACE, 0x10),
    (0xFF_8B52, 0x14),
    (0xFF_D30A, 0x18),
    (0xFF_DD3A, 0x1C),
    (0xFF_DD7E, 0x20),
];

/// Splits a trace into frames. `champion` says if it is of *Champion Edition*.
pub fn frames(data: &[u8], champion: bool) -> Result<Vec<Frame<'_>>, String> {
    if data.is_empty() || !data.len().is_multiple_of(RECORD) {
        return Err(format!("not a trace: {} bytes is not a multiple of {RECORD}", data.len()));
    }
    Ok(data.chunks_exact(RECORD).map(|data| Frame { data, champion }).collect())
}

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

impl Frame<'_> {
    /// Frames since power-on.
    pub fn number(&self) -> u32 {
        u32::from(word(self.data, 0)) << 16 | u32::from(word(self.data, 2))
    }

    /// Which of the two object lists the video hardware was told to show.
    pub fn shown_list(&self) -> usize {
        usize::from(word(self.data, 4) & 0x80 != 0)
    }

    /// Which list the game wrote last. It will be shown from the next frame on.
    ///
    /// It is not always the other one: while a hit freezes the game nothing is drawn.
    pub fn written_list(&self) -> usize {
        usize::from(self.u16(0xFF_802A) & 0x80 != 0)
    }

    /// Where something is in the work RAM, from its address in *The World Warrior*.
    fn place(&self, address: u32) -> usize {
        let moved = MOVED.iter().rfind(|(from, _)| self.champion && address >= *from);
        (address - moved.map_or(0, |(_, less)| *less) - RAM_START) as usize
    }

    /// A byte of work RAM, by address.
    pub fn u8(&self, address: u32) -> u8 {
        self.data[RAM][self.place(address)]
    }

    /// A word of work RAM, by address.
    pub fn u16(&self, address: u32) -> u16 {
        word(&self.data[RAM], self.place(address))
    }

    /// A signed word of work RAM, by address.
    pub fn i16(&self, address: u32) -> i16 {
        self.u16(address) as i16
    }

    /// A long word of work RAM, by address.
    pub fn u32(&self, address: u32) -> u32 {
        u32::from(self.u16(address)) << 16 | u32::from(self.u16(address + 2))
    }

    /// The objects of one of the lists, up to its end mark.
    pub fn objects(&self, list: usize) -> Vec<Object> {
        self.data[LISTS[list].clone()]
            .chunks_exact(8)
            .map(|raw| Object {
                x: word(raw, 0),
                y: word(raw, 2),
                code: word(raw, 4),
                attributes: word(raw, 6),
            })
            .take_while(|object| object.attributes & 0xFF00 != 0xFF00)
            .collect()
    }

    /// The sprite palettes in video RAM.
    pub fn palettes(&self) -> [[Rgb; 16]; SPRITE_PALETTES] {
        let raw = &self.data[PALETTES];
        std::array::from_fn(|palette| {
            std::array::from_fn(|pen| decode_color(word(raw, 32 * palette + 2 * pen)))
        })
    }

    /// Color of a pixel of the picture.
    pub fn pixel(&self, x: usize, y: usize) -> Rgb {
        let at = PICTURE.start + 4 * (y * SCREEN.0 + x);
        [self.data[at + 2], self.data[at + 1], self.data[at]]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_each_part_of_a_record() {
        let mut data = vec![0; 2 * RECORD];
        assert!(frames(&data[1..], false).is_err());
        assert!(frames(&[], false).is_err());
        let record = &mut data[RECORD..];
        record[..8].copy_from_slice(&[0, 0, 7, 0x30, 0x91, 0x80, 0x90, 0]);
        record[RAM][0x3C6 + 6..][..4].copy_from_slice(&[0xFF, 0xFE, 0x12, 0x34]);
        record[RAM][0x2B] = 0x80;
        record[LISTS[1].clone()][..16]
            .copy_from_slice(&[0, 1, 0, 2, 0, 3, 0, 4, 9, 9, 9, 9, 9, 9, 0xFF, 0]);
        record[PALETTES][32 + 2..][..2].copy_from_slice(&[0xFF, 0x00]);
        record[PICTURE][4 * SCREEN.0..][..4].copy_from_slice(&[3, 2, 1, 0]);

        let frame = frames(&data, false).unwrap()[1];
        assert_eq!((frame.number(), frame.shown_list(), frame.written_list()), (1840, 1, 1));
        assert_eq!((frame.i16(0xFF_83CC), frame.u32(0xFF_83CC)), (-2, 0xFFFE_1234));
        assert_eq!(frame.objects(1), [Object { x: 1, y: 2, code: 3, attributes: 4 }]);
        assert_eq!(frame.palettes()[1][1], [255, 0, 0]);
        assert_eq!((frame.pixel(0, 1), frame.pixel(1, 1)), ([1, 2, 3], [0, 0, 0]));
    }

    #[test]
    fn everything_is_a_bit_before_in_champion_edition() {
        let mut data = vec![0; RECORD];
        data[RAM][0x3BE + 6..][..4].copy_from_slice(&[0xFF, 0xFE, 0x12, 0x34]);
        data[RAM][0x26..][..2].copy_from_slice(&[0, 0x80]);
        let frame = frames(&data, true).unwrap()[0];
        assert_eq!((frame.u32(0xFF_83CC), frame.written_list()), (0xFFFE_1234, 1));
    }
}
