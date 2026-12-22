//! Drawing of CPS1 sprites: tile decoding and the hardware object list.

use alloc::{vec, vec::Vec};

/// Side of a sprite tile in pixels.
pub const TILE: usize = 16;

/// The pen that is not drawn.
pub const TRANSPARENT_PEN: u8 = 15;

/// Sprite tile codes from this one on are not connected to any ROM on the `sf2` board.
const SPRITE_TILE_COUNT: u16 = 0x9000;

const TILE_BYTES: usize = 128;

/// Decodes a 16x16 sprite tile to pens (0-15), row by row.
///
/// Each row takes 8 bytes: four bit planes for the left half and four for the right one,
/// least significant plane first, leftmost pixel in the top bit. Returns `None` for codes
/// without graphics.
pub fn sprite_tile(graphics: &[u8], code: u16) -> Option<[u8; TILE * TILE]> {
    if code >= SPRITE_TILE_COUNT {
        return None;
    }
    let data = graphics.get(usize::from(code) * TILE_BYTES..)?.get(..TILE_BYTES)?;
    let mut pens = [0; TILE * TILE];
    for (half, planes) in data.chunks_exact(4).enumerate() {
        for x in 0..8 {
            let bit = |plane: usize| (planes[plane] >> (7 - x) & 1) << plane;
            pens[half * 8 + x] = bit(0) | bit(1) | bit(2) | bit(3);
        }
    }
    Some(pens)
}

/// One entry of the hardware object list.
///
/// Positions are 9 bits wide. The visible picture starts at (64, 16).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Object {
    /// Left edge.
    pub x: u16,
    /// Top edge.
    pub y: u16,
    /// Code of the first tile.
    pub code: u16,
    /// Bits 0-4 palette, 5 horizontal flip, 6 vertical flip, 8-11 width in tiles minus one,
    /// 12-15 height in tiles minus one.
    pub attributes: u16,
}

/// Horizontal flip, in [`Object::attributes`].
pub const FLIP_X: u16 = 0x20;
/// Vertical flip, in [`Object::attributes`].
pub const FLIP_Y: u16 = 0x40;

impl Object {
    /// Width in tiles.
    pub fn columns(self) -> u16 {
        (self.attributes >> 8 & 0xF) + 1
    }

    /// Height in tiles.
    pub fn rows(self) -> u16 {
        (self.attributes >> 12) + 1
    }
}

/// The 512x512 area that objects are drawn on.
pub struct ObjectLayer {
    pixels: Vec<u16>,
}

impl ObjectLayer {
    /// Side in pixels.
    pub const SIZE: usize = 512;
    const EMPTY: u16 = u16::MAX;

    /// Draws a list of objects. The first ones end up in front.
    pub fn new(graphics: &[u8], objects: &[Object]) -> Self {
        let mut layer = Self { pixels: vec![Self::EMPTY; Self::SIZE * Self::SIZE] };
        for &object in objects.iter().rev() {
            layer.draw(graphics, object);
        }
        layer
    }

    /// Palette and pen of a pixel, or `None` where nothing was drawn.
    pub fn get(&self, x: usize, y: usize) -> Option<(u8, u8)> {
        let value = self.pixels[y * Self::SIZE + x];
        (value != Self::EMPTY).then_some(((value >> 4) as u8, (value & 0xF) as u8))
    }

    fn draw(&mut self, graphics: &[u8], object: Object) {
        let (columns, rows) = (object.columns(), object.rows());
        for row in 0..rows {
            for column in 0..columns {
                let (flip_x, flip_y) =
                    (object.attributes & FLIP_X != 0, object.attributes & FLIP_Y != 0);
                let source_column = if flip_x { columns - 1 - column } else { column };
                let source_row = if flip_y { rows - 1 - row } else { row };
                // Tiles are arranged in the ROM as pages 16 tiles wide; columns wrap around.
                let code = (object.code & !0xF | (object.code + source_column) & 0xF)
                    .wrapping_add(source_row << 4);
                if let Some(pens) = sprite_tile(graphics, code) {
                    let x = usize::from(object.x.wrapping_add(column * 16) & 0x1FF);
                    let y = usize::from(object.y.wrapping_add(row * 16) & 0x1FF);
                    self.draw_tile(&pens, (x, y), object.attributes);
                }
            }
        }
    }

    fn draw_tile(
        &mut self,
        pens: &[u8; TILE * TILE],
        (left, top): (usize, usize),
        attributes: u16,
    ) {
        for (i, &pen) in pens.iter().enumerate().filter(|&(_, &pen)| pen != TRANSPARENT_PEN) {
            let (mut x, mut y) = (i % TILE, i / TILE);
            if attributes & FLIP_X != 0 {
                x = TILE - 1 - x;
            }
            if attributes & FLIP_Y != 0 {
                y = TILE - 1 - y;
            }
            let (x, y) = (left + x, top + y);
            if x < Self::SIZE && y < Self::SIZE {
                self.pixels[y * Self::SIZE + x] = (attributes & 0x1F) << 4 | u16::from(pen);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Graphics where every pixel of tile `n` has pen `pens[n]`.
    fn flat_tiles(pens: &[u8]) -> Vec<u8> {
        pens.iter()
            .flat_map(|pen| {
                (0..TILE_BYTES).map(move |i| if pen >> (i % 4) & 1 != 0 { 0xFF } else { 0 })
            })
            .collect()
    }

    fn object(x: u16, y: u16, code: u16, attributes: u16) -> Object {
        Object { x, y, code, attributes }
    }

    #[test]
    fn tile_bits_map_to_pixels() {
        let mut data = vec![0; TILE_BYTES * 2];
        let tile = &mut data[TILE_BYTES..];
        tile[0] = 0x80; // plane 0, leftmost pixel of the first row
        tile[3] = 0x81; // plane 3, pixels 0 and 7
        tile[8 * 15 + 4 + 2] = 0x01; // plane 2, rightmost pixel of the last row
        let pens = sprite_tile(&data, 1).unwrap();
        assert_eq!((pens[0], pens[7], pens[255]), (9, 8, 4));
        assert_eq!(pens.iter().filter(|&&pen| pen != 0).count(), 3);
        assert_eq!(sprite_tile(&data, 2), None);
        assert_eq!(sprite_tile(&vec![0; 0x60_0000], 0x9000), None);
    }

    #[test]
    fn first_objects_are_in_front() {
        let graphics = flat_tiles(&[1, 2, 15]);
        let layer = ObjectLayer::new(
            &graphics,
            &[object(8, 0, 2, 5), object(8, 0, 1, 3), object(0, 0, 0, 4)],
        );
        assert_eq!(layer.get(0, 0), Some((4, 1)));
        assert_eq!(layer.get(8, 0), Some((3, 2)));
        assert_eq!(layer.get(23, 15), Some((3, 2)));
        assert_eq!(layer.get(24, 0), None);
        assert_eq!(layer.get(0, 16), None);
    }

    #[test]
    fn blocks_wrap_columns_and_flip_as_a_whole() {
        let mut pens = vec![0; 0x20];
        (pens[0xF], pens[0x0], pens[0x1F], pens[0x10]) = (1, 2, 3, 4);
        let graphics = flat_tiles(&pens);
        let corners = |attributes| {
            let layer = ObjectLayer::new(&graphics, &[object(32, 32, 0xF, attributes)]);
            [(32, 32), (48, 32), (32, 48), (48, 48)].map(|(x, y)| layer.get(x, y).unwrap().1)
        };
        assert_eq!(corners(0x1100), [1, 2, 3, 4]);
        assert_eq!(corners(0x1100 | FLIP_X), [2, 1, 4, 3]);
        assert_eq!(corners(0x1100 | FLIP_Y), [3, 4, 1, 2]);
    }

    #[test]
    fn positions_wrap_at_512() {
        let layer = ObjectLayer::new(&flat_tiles(&[1, 1]), &[object(500, 0, 0, 0x100)]);
        assert!(layer.get(511, 0).is_some());
        assert!(layer.get(3, 0).is_none(), "a tile is cut at the edge");
        assert!(layer.get(4, 0).is_some(), "the next one wraps around");
    }
}
