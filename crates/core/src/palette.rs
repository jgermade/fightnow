//! CPS1 colors and the sprite palettes stored in the ROM.

use crate::{DataError, rom::Program};

/// A color as red, green and blue.
pub type Rgb = [u8; 3];

/// Palettes available to sprites, of 16 colors each.
pub const SPRITE_PALETTES: usize = 32;

/// ROM address of the palettes the program copies to the sprite page. The second half is
/// replaced by the stage's own palettes.
const COMMON_SPRITE_PALETTES: u32 = 0x8_ACBA;

/// Converts a hardware color: four bits each of brightness, red, green and blue.
///
/// Brightness 0 still shows the color at a third of its strength. The formula is the one
/// MAME uses (`cps1_v.cpp`).
pub fn decode_color(raw: u16) -> Rgb {
    let brightness = 0x0F + (u32::from(raw >> 12) << 1);
    let channel = |shift: u16| (u32::from(raw >> shift & 0xF) * 0x11 * brightness / 0x2D) as u8;
    [channel(8), channel(4), channel(0)]
}

/// Reads one of the palettes shared by all stages, as raw hardware colors.
///
/// The ROM stores them without brightness, and the code at `0x1DA2` adds the maximum.
pub fn common_sprite_palette(program: &Program, index: u8) -> Result<[u16; 16], DataError> {
    let address = COMMON_SPRITE_PALETTES + 32 * u32::from(index);
    let mut colors = [0; 16];
    for (color, at) in colors.iter_mut().zip((address..).step_by(2)) {
        *color = program.u16(at).ok_or(DataError { address: at })?.wrapping_add(0xF000);
    }
    Ok(colors)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_scales_every_channel() {
        assert_eq!(decode_color(0xFFFF), [255, 255, 255]);
        assert_eq!(decode_color(0x0FFF), [85, 85, 85]);
        assert_eq!(decode_color(0xF000), [0, 0, 0]);
        assert_eq!(decode_color(0xF840), [136, 68, 0]);
    }

    #[test]
    fn reads_the_requested_palette() {
        let mut data = alloc::vec![0; 0x8_ACBA + 64];
        data[0x8_ACBA + 32..][..4].copy_from_slice(&[0x01, 0x23, 0x04, 0x56]);
        let program = Program::new(data);
        assert_eq!(common_sprite_palette(&program, 1).unwrap()[..3], [0xF123, 0xF456, 0xF000]);
        assert_eq!(common_sprite_palette(&program, 2), Err(DataError { address: 0x8_ACFA }));
    }
}
