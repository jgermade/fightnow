//! CPS1 colors and the sprite palettes stored in the ROM.

use crate::{
    DataError,
    rom::{Program, Table},
    stage::number_in,
};
use alloc::vec::Vec;

/// A color as red, green and blue.
pub type Rgb = [u8; 3];

/// Palettes available to sprites, of 16 colors each.
pub const SPRITE_PALETTES: usize = 32;

/// ROM address of the palettes the program copies to the sprite page. The second half is
/// replaced by the stage's own palettes.
const COMMON_SPRITE_PALETTES: Table = Table(0x8_ACBA);

/// ROM addresses of the 32 palettes of each scroll layer of the first stage. Those of the
/// other stages follow (`0x1CC8`).
const LAYER_PALETTES: [Table; 3] = [Table(0xC_0000), Table(0xC_5000), Table(0xC_A000)];
/// Palettes 16-31 of the sprites, which are those of the stage.
const STAGE_SPRITE_PALETTES: Table = Table(0x8_AEBA);
/// The color of the shadows by stage, and the palette where it goes, as its pen 0 (`0x2052`).
const SHADOW_COLORS: Table = Table(0x2066);
pub(crate) const SHADOW_PALETTE: usize = 10;

/// See [`blue_flames`].
pub const BLUE_FLAMES: usize = 17;
const BLUE_FLAMES_COLORS: Table = Table(0x2_089C);

/// Converts a hardware color: four bits each of brightness, red, green and blue.
///
/// Brightness 0 still shows the color at a third of its strength. The formula is the one
/// MAME uses (`cps1_v.cpp`).
pub fn decode_color(raw: u16) -> Rgb {
    let brightness = 0x0F + (u32::from(raw >> 12) << 1);
    let channel = |shift: u16| (u32::from(raw >> shift & 0xF) * 0x11 * brightness / 0x2D) as u8;
    [channel(8), channel(4), channel(0)]
}

/// Levels of the light of the screen. The lowest one is not black.
pub(crate) const FULL_LIGHT: u32 = 15;

/// A color with less light.
pub(crate) fn faded(color: Rgb, light: u32) -> Rgb {
    color.map(|channel| (u32::from(channel) * (15 + 2 * light) / 45) as u8)
}

/// Reads one of the palettes shared by all stages, as raw hardware colors.
///
/// The ROM stores them without brightness, and the code at `0x1DA2` adds the maximum. In *Champion Edition* a few have
/// it, and there the code sets it.
pub fn common_sprite_palette(program: &Program, index: u8) -> Result<[u16; 16], DataError> {
    let address = program.at(COMMON_SPRITE_PALETTES) + 32 * u32::from(index);
    let mut colors = [0; 16];
    for (color, at) in colors.iter_mut().zip((address..).step_by(2)) {
        *color = program.u16(at).ok_or(DataError { address: at })? | 0xF000;
    }
    Ok(colors)
}

pub(crate) fn read(program: &Program, address: u32) -> Result<[Rgb; 16], DataError> {
    read_with(program, address, 0xF000)
}

/// The same with some brightness, for what is stored without any.
pub(crate) fn read_with(
    program: &Program,
    address: u32,
    brightness: u16,
) -> Result<[Rgb; 16], DataError> {
    let mut colors = [[0; 3]; 16];
    for (color, at) in colors.iter_mut().zip((address..).step_by(2)) {
        let raw = program.u16(at).ok_or(DataError { address: at })?;
        *color = decode_color(raw | brightness);
    }
    Ok(colors)
}

/// Where the palette of a character in the fights is, from the start of a table. The bosses have theirs with those of their stage.
pub(crate) fn of_character(character: u32) -> (Table, u32) {
    if character < 8 {
        (COMMON_SPRITE_PALETTES, 32 * (character + 1))
    } else {
        (STAGE_SPRITE_PALETTES, 0x200 * character)
    }
}

/// Where the palettes of a layer are.
pub(crate) fn layer_address(program: &Program, stage: u32, layer: usize) -> u32 {
    program.at(LAYER_PALETTES[layer]) + 0x400 * number_in(program, stage)
}

/// The 32 palettes of one of the three scroll layers of a stage.
pub fn stage_layer(
    program: &Program,
    stage: u32,
    layer: usize,
) -> Result<Vec<[Rgb; 16]>, DataError> {
    let first = layer_address(program, stage, layer);
    (first..).step_by(32).take(32).map(|address| read(program, address)).collect()
}

/// A palette stored with its brightness.
pub(crate) fn read_exact(program: &Program, address: u32) -> Result<[Rgb; 16], DataError> {
    let mut colors = [[0; 3]; 16];
    for (color, at) in colors.iter_mut().zip((address..).step_by(2)) {
        *color = decode_color(program.u16(at).ok_or(DataError { address: at })?);
    }
    Ok(colors)
}

/// The colors of the blue flames, and the palette of the sprites where they go (`0x207EE`).
pub fn blue_flames(program: &Program) -> Result<[Rgb; 16], DataError> {
    read_exact(program, program.at(BLUE_FLAMES_COLORS))
}

/// Only one of them.
pub(crate) fn stage_layer_one(
    program: &Program,
    stage: u32,
    layer: usize,
    index: u8,
) -> Result<[Rgb; 16], DataError> {
    read(program, layer_address(program, stage, layer) + 32 * u32::from(index))
}

/// The palettes of the sprites in a screen that is not a fight, which are after those of the stages.
pub(crate) fn screen(
    program: &Program,
    number: u32,
) -> Result<[[Rgb; 16]; SPRITE_PALETTES], DataError> {
    let mut palettes = [[[0; 3]; 16]; SPRITE_PALETTES];
    let (common, own) = palettes.split_at_mut(SPRITE_PALETTES / 2);
    for (index, palette) in common.iter_mut().enumerate() {
        *palette = common_sprite_palette(program, index as u8)?.map(decode_color);
    }
    // In *Super Street Fighter II* the common ones are again with those of each stage.
    let size = if program.is_super() { 0x400 } else { 0x200 };
    let first = program.at(STAGE_SPRITE_PALETTES) + size * number;
    for (palette, address) in own.iter_mut().zip((first..).step_by(32)) {
        *palette = read(program, address)?;
    }
    Ok(palettes)
}

/// All the palettes of the sprites in a stage.
pub fn sprites(program: &Program, stage: u32) -> Result<[[Rgb; 16]; SPRITE_PALETTES], DataError> {
    let stage = number_in(program, stage);
    let mut palettes = screen(program, stage)?;
    let address = program.at(SHADOW_COLORS) + 2 * stage;
    let shadow = program.u16(address).ok_or(DataError { address })?;
    palettes[SHADOW_PALETTE][0] = decode_color(shadow | 0xF000);
    Ok(palettes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_color_stored_with_its_brightness_keeps_the_maximum() {
        let program = Program::new([0x08, 0x54, 0xF8, 0x54].repeat(8));
        let colors = read(&program, 0).unwrap();
        assert_eq!(colors[0], colors[1]);
        assert_eq!(colors[0], decode_color(0xF854));
    }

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

    #[test]
    fn a_stage_has_its_own_palettes_and_color_of_the_shadows() {
        let mut data = alloc::vec![0; 0x9_0000];
        data[0x2066 + 2..][..2].copy_from_slice(&[0x08, 0x40]);
        data[0x8_ACBA..][..2].copy_from_slice(&[0x0F, 0x00]);
        data[0x8_AEBA + 0x200 + 32..][..2].copy_from_slice(&[0x00, 0x0F]);
        let palettes = sprites(&Program::new(data), 1).unwrap();
        assert_eq!((palettes[0][0], palettes[17][0]), ([255, 0, 0], [0, 0, 255]));
        assert_eq!((palettes[10][0], palettes[10][1]), ([136, 68, 0], [0, 0, 0]));
    }

    #[test]
    fn in_super_each_stage_has_the_common_palettes_too() {
        let mut data = alloc::vec![0; 0xB_0000];
        data[0xA_2A6E..][..2].copy_from_slice(&[0x0F, 0x00]);
        data[0xA_2A6E + 0x400 * 12 + 0x200..][..2].copy_from_slice(&[0x00, 0x0F]);
        let palettes = sprites(&Program::super_game(data), crate::stage::CAMMY).unwrap();
        assert_eq!((palettes[0][0], palettes[16][0]), ([255, 0, 0], [0, 0, 255]));
    }
}
