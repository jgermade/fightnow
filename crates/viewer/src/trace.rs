//! Reader for the traces that `tools/mame/dump.lua` writes when `FN_TRACE` is set.

use fightnow_core::{
    palette::{Rgb, SPRITE_PALETTES, decode_color},
    video::Object,
};
use std::ops::Range;

/// Visible size of the arcade screen.
pub const SCREEN: (usize, usize) = (384, 224);
/// Object coordinates of the top left corner of the screen.
pub const SCREEN_ORIGIN: (usize, usize) = (64, 16);

const RAM_START: u32 = 0xFF_8000;
const RAM: Range<usize> = 8..0x4008;
const LISTS: [Range<usize>; 2] = [0x4008..0x4808, 0x4808..0x5008];
const PALETTES: Range<usize> = 0x5008..0x5408;
const PICTURE: Range<usize> = 0x5408..0x5408 + SCREEN.0 * SCREEN.1 * 4;
const RECORD: usize = PICTURE.end;

/// State of the machine at the end of a frame.
#[derive(Clone, Copy)]
pub struct Frame<'a>(&'a [u8]);

/// Splits a trace into frames.
pub fn frames(data: &[u8]) -> Result<Vec<Frame<'_>>, String> {
    if data.is_empty() || !data.len().is_multiple_of(RECORD) {
        return Err(format!("not a trace: {} bytes is not a multiple of {RECORD}", data.len()));
    }
    Ok(data.chunks_exact(RECORD).map(Frame).collect())
}

fn word(data: &[u8], at: usize) -> u16 {
    u16::from_be_bytes([data[at], data[at + 1]])
}

impl Frame<'_> {
    /// Frames since power-on.
    pub fn number(&self) -> u32 {
        u32::from(word(self.0, 0)) << 16 | u32::from(word(self.0, 2))
    }

    /// Which of the two object lists the video hardware was told to show.
    pub fn shown_list(&self) -> usize {
        usize::from(word(self.0, 4) & 0x80 != 0)
    }

    /// Which list the game wrote last. It will be shown from the next frame on.
    ///
    /// It is not always the other one: while a hit freezes the game nothing is drawn.
    pub fn written_list(&self) -> usize {
        usize::from(self.u16(0xFF_802A) & 0x80 != 0)
    }

    /// A byte of work RAM, by address.
    pub fn u8(&self, address: u32) -> u8 {
        self.0[RAM][(address - RAM_START) as usize]
    }

    /// A word of work RAM, by address.
    pub fn u16(&self, address: u32) -> u16 {
        word(&self.0[RAM], (address - RAM_START) as usize)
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
        self.0[LISTS[list].clone()]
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
        let raw = &self.0[PALETTES];
        std::array::from_fn(|palette| {
            std::array::from_fn(|pen| decode_color(word(raw, 32 * palette + 2 * pen)))
        })
    }

    /// Color of a pixel of the picture.
    pub fn pixel(&self, x: usize, y: usize) -> Rgb {
        let at = PICTURE.start + 4 * (y * SCREEN.0 + x);
        [self.0[at + 2], self.0[at + 1], self.0[at]]
    }
}
