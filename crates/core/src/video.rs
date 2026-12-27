//! Drawing of CPS1 sprites and scroll layers: tile decoding and the hardware object list.

use alloc::{vec, vec::Vec};

/// Visible size of the arcade screen.
pub const SCREEN: (usize, usize) = (384, 224);
/// The size of a [wide view](crate::scene::Scene::wide): with the pixels of the arcade monitor,
/// which are not square, it is 16:9.
pub const WIDE_SCREEN: (usize, usize) = (512, 224);
/// Object coordinates of the top left corner of the screen.
pub const SCREEN_ORIGIN: (usize, usize) = (64, 16);
/// Side of a sprite tile in pixels.
pub const TILE: usize = 16;

/// The pen that is not drawn.
pub const TRANSPARENT_PEN: u8 = 15;

/// Sprite tile codes from this one on are not connected to any ROM on the board of `sf2`, which has 6 MiB of them.
pub(crate) const SPRITE_TILE_COUNT: u16 = 0x9000;

/// The graphics that the first board has at most.
const FIRST_BOARD: usize = 0x60_0000;

/// Those of *Super Street Fighter II*, where the position does not say anything else.
const SECOND_BOARD_ALONE: usize = 0xC0_0000;

const TILE_BYTES: usize = 128;

/// Decodes a 16x16 sprite tile to pens (0-15), row by row.
///
/// Each row takes 8 bytes: four bit planes for the left half and four for the right one,
/// least significant plane first, leftmost pixel in the top bit. Returns `None` for codes
/// without graphics.
pub fn sprite_tile(graphics: &[u8], code: u16) -> Option<[u8; TILE * TILE]> {
    if code >= SPRITE_TILE_COUNT && graphics.len() <= FIRST_BOARD {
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
    /// Code of the first tile. In a board with more graphics, the two bits from the 13 of the position say which part
    /// of them it is in.
    pub code: u16,
    /// Bits 0-4 palette, 5 horizontal flip, 6 vertical flip, 8-11 width in tiles minus one,
    /// 12-15 height in tiles minus one.
    pub attributes: u16,
}

/// Horizontal flip, in [`Object::attributes`].
pub const FLIP_X: u16 = 0x20;
/// Vertical flip, in [`Object::attributes`].
pub const FLIP_Y: u16 = 0x40;

/// The part of the graphics whose tiles an object can have, if there are more than what a code can say.
fn part(graphics: &[u8], y: u16) -> &[u8] {
    if graphics.len() <= SECOND_BOARD_ALONE {
        return graphics;
    }
    let start = usize::from(y >> 13 & 3) * 0x1_0000 * TILE_BYTES;
    graphics.get(start..).unwrap_or_default()
}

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
    /// Object coordinate of the first column, if it is not that of the hardware. Then nothing
    /// comes back at the opposite side.
    left: Option<i16>,
}

impl ObjectLayer {
    /// Side in pixels.
    pub const SIZE: usize = 512;
    const EMPTY: u16 = u16::MAX;

    /// Draws a list of objects. The first ones end up in front.
    pub fn new(graphics: &[u8], objects: &[Object]) -> Self {
        Self::with_left(graphics, objects, None)
    }

    /// The same for a wider view, which starts in any object coordinate. Those that do not fit
    /// in the 9 bits of the hardware are negative or go on to the right.
    pub fn wide(graphics: &[u8], objects: &[Object], left: i16) -> Self {
        Self::with_left(graphics, objects, Some(left))
    }

    fn with_left(graphics: &[u8], objects: &[Object], left: Option<i16>) -> Self {
        let mut layer = Self { pixels: vec![Self::EMPTY; Self::SIZE * Self::SIZE], left };
        for &object in objects.iter().rev() {
            layer.draw(graphics, object);
        }
        layer
    }

    /// Draws a list where the last ones end up in front, and the three highest bits of the column are a priority, as in the
    /// second board. `left` is how far from the usual place the first column is.
    pub fn with_priorities(graphics: &[u8], objects: &[Object], left: i16) -> Self {
        let left = Some(left).filter(|left| *left != 0);
        let mut layer = Self { pixels: vec![Self::EMPTY; Self::SIZE * Self::SIZE], left };
        for &object in objects {
            layer.draw_with(graphics, object, (object.x >> 13) << 9);
        }
        layer
    }

    /// Palette and pen of a pixel, or `None` where nothing was drawn.
    pub fn get(&self, x: usize, y: usize) -> Option<(u8, u8)> {
        self.get_with_priority(x, y).map(|(palette, pen, _)| (palette, pen))
    }

    /// The same with the priority.
    pub fn get_with_priority(&self, x: usize, y: usize) -> Option<(u8, u8, u8)> {
        let value = self.pixels[y * Self::SIZE + x];
        let get = |bit: u16, mask: u16| (value >> bit & mask) as u8;
        (value != Self::EMPTY).then(|| (get(4, 0x1F), get(0, 0xF), get(9, 7)))
    }

    fn draw(&mut self, graphics: &[u8], object: Object) {
        self.draw_with(graphics, object, 0);
    }

    /// `mark` is added to each pixel.
    fn draw_with(&mut self, graphics: &[u8], object: Object, mark: u16) {
        let graphics = part(graphics, object.y);
        let (columns, rows) = (object.columns(), object.rows());
        // The second board has twice the room, and only half of it can be seen.
        let mask = if graphics.len() > FIRST_BOARD { 0x3FF } else { 0x1FF };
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
                    let x = object.x.wrapping_add(column * 16);
                    let x = match self.left {
                        // Its columns come back, and half of a tile can be before the first one.
                        Some(left) if mask > 0x1FF => {
                            i32::from(x.wrapping_add_signed(TILE as i16 - left) & mask)
                                - TILE as i32
                        }
                        Some(left) => i32::from(x as i16) - i32::from(left),
                        None => i32::from(x & mask),
                    };
                    let y = usize::from(object.y.wrapping_add(row * 16) & mask);
                    self.draw_tile(&pens, (x, y), object.attributes, mark);
                }
            }
        }
    }

    fn draw_tile(
        &mut self,
        pens: &[u8; TILE * TILE],
        (left, top): (i32, usize),
        attributes: u16,
        mark: u16,
    ) {
        for (i, &pen) in pens.iter().enumerate().filter(|&(_, &pen)| pen != TRANSPARENT_PEN) {
            let (mut x, mut y) = (i % TILE, i / TILE);
            if attributes & FLIP_X != 0 {
                x = TILE - 1 - x;
            }
            if attributes & FLIP_Y != 0 {
                y = TILE - 1 - y;
            }
            let Ok(x) = usize::try_from(left + x as i32) else { continue };
            let y = top + y;
            if x < Self::SIZE && y < Self::SIZE {
                self.pixels[y * Self::SIZE + x] = mark | (attributes & 0x1F) << 4 | u16::from(pen);
            }
        }
    }
}

/// Graphics of the scroll layers on the `sf2` board.
pub(crate) const LAYER_GRAPHICS: usize = 0x40_0000;
/// The same for the tiles of 8, 16 and 32 pixels of *Super Street Fighter II*, which adds it to the codes.
pub(crate) const SECOND_LAYER_GRAPHICS: [usize; 3] = [0x80_0000, 0x90_0000, 0xAC_0000];

/// One tile of a [`TileLayer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Tile {
    /// Its number, among those of the same size.
    pub code: u16,
    /// Bits 0-4 palette, 5 horizontal flip, 6 vertical flip.
    pub attributes: u16,
}

/// A scroll layer: tiles of 8, 16 or 32 pixels that repeat sideways.
#[derive(Clone, PartialEq, Eq)]
pub struct TileLayer {
    side: usize,
    columns: usize,
    rows: usize,
    top: i32,
    /// Column by column.
    tiles: Vec<Tile>,
    /// Where the graphics start, if it is not where the rest of the layers have them.
    graphics: Option<usize>,
}

impl TileLayer {
    /// Makes a layer of some columns and rows with the tile of each place. `top` is the
    /// height of the first row, in pixels: there is nothing above it nor below the last one.
    pub fn new<E>(
        side: usize,
        (columns, rows): (usize, usize),
        top: i32,
        mut tile: impl FnMut(usize, usize) -> Result<Tile, E>,
    ) -> Result<Self, E> {
        let places = (0..columns).flat_map(|column| (0..rows).map(move |row| (column, row)));
        let tiles = places.map(|(column, row)| tile(column, row)).collect::<Result<_, E>>()?;
        Ok(Self { side, columns, rows, top, tiles, graphics: None })
    }

    /// The same with the graphics from another place.
    pub fn with_graphics(self, start: usize) -> Self {
        Self { graphics: Some(start), ..self }
    }

    /// Width in pixels, after which it repeats.
    pub fn width(&self) -> usize {
        self.columns * self.side
    }

    /// Side of a tile in pixels.
    pub fn side(&self) -> usize {
        self.side
    }

    /// Height in pixels.
    pub fn height(&self) -> usize {
        self.rows * self.side
    }

    /// The tile of a place, counted from the first row.
    pub fn tile_mut(&mut self, column: usize, row: usize) -> Option<&mut Tile> {
        let place = column % self.columns * self.rows + row;
        if row < self.rows { self.tiles.get_mut(place) } else { None }
    }

    /// The tile of a place, counted from the first row.
    pub fn tile(&self, column: usize, row: usize) -> Option<Tile> {
        let place = column % self.columns * self.rows + row;
        if row < self.rows { self.tiles.get(place).copied() } else { None }
    }

    /// Palette and pen of a pixel, or `None` where nothing is drawn.
    pub fn get(&self, graphics: &[u8], x: i32, y: i32) -> Option<(u8, u8)> {
        let x = x.rem_euclid((self.columns * self.side) as i32) as usize;
        let (palette, planes) = self.eight(graphics, x, y)?;
        let pen = pen(planes, x);
        (pen != TRANSPARENT_PEN).then_some((palette, pen))
    }

    /// Says the place, the palette and the pen of every pixel with something in a line that starts there.
    pub fn read_line(
        &self,
        graphics: &[u8],
        (x, y): (i32, i32),
        count: usize,
        mut put: impl FnMut(usize, u8, u8),
    ) {
        const NOTHING: [u8; 4] = [0xFF; 4];
        let width = self.columns * self.side;
        let mut x = x.rem_euclid(width as i32) as usize;
        let mut place = 0;
        while place < count {
            let together = (8 - x % 8).min(count - place);
            if let Some((palette, planes)) = self.eight(graphics, x, y)
                && planes != NOTHING
            {
                for at in 0..together {
                    let pen = pen(planes, x + at);
                    if pen != TRANSPARENT_PEN {
                        put(place + at, palette, pen);
                    }
                }
            }
            place += together;
            x = (x + together) % width;
        }
    }

    /// The palette and the four planes of the eight pixels around one of the columns that there are, from left to right.
    fn eight(&self, graphics: &[u8], x: usize, y: i32) -> Option<(u8, [u8; 4])> {
        let y = usize::try_from(y - self.top).ok()?;
        let (column, row) = (x / self.side, y / self.side);
        if row >= self.rows {
            return None;
        }
        let Tile { code, attributes } = self.tiles[column * self.rows + row];
        let flip = |at: usize, bit| if attributes & bit != 0 { self.side - 1 - at } else { at };
        let (x, y) = (flip(x % self.side, FLIP_X), flip(y % self.side, FLIP_Y));
        // The smallest tiles share the rows of the graphics in pairs: one for the even columns
        // and one for the odd ones.
        let (width, half) = if self.side == 8 { (16, column % 2) } else { (self.side, 0) };
        let tile_bytes = width * self.side / 2;
        let start = if let Some(start) = self.graphics {
            start
        } else if graphics.len() <= FIRST_BOARD {
            LAYER_GRAPHICS
        } else {
            SECOND_LAYER_GRAPHICS[self.side / 16]
        };
        let at = start + usize::from(code) * tile_bytes;
        let at = at + y * width / 2 + 4 * (half + x / 8);
        let planes: [u8; 4] = *graphics.get(at..)?.first_chunk()?;
        let is_flipped = attributes & FLIP_X != 0;
        let planes = if is_flipped { planes.map(u8::reverse_bits) } else { planes };
        Some(((attributes & 0x1F) as u8, planes))
    }
}

/// The pen of one of the eight pixels.
fn pen(planes: [u8; 4], x: usize) -> u8 {
    let bit = 7 - x % 8;
    (0..4).fold(0, |pen, plane| pen | (planes[plane] >> bit & 1) << plane)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_draw_tiles_of_each_size() {
        let mut graphics = vec![0xFF; LAYER_GRAPHICS + 0x400];
        // Plane 0 only, in the pixel (9, 1) of the second tile of 16 pixels.
        graphics[LAYER_GRAPHICS + 0x80 + 8 + 4..][..4].copy_from_slice(&[0x40, 0, 0, 0]);
        let layer = |side, attributes| {
            let tile = |column, _| Ok::<_, ()>(Tile { code: column as u16 % 2, attributes });
            TileLayer::new(side, (4, 2), 100, tile).unwrap()
        };
        let medium = layer(16, 3);
        assert_eq!(medium.get(&graphics, 16 + 9, 101), Some((3, 1)));
        assert_eq!(medium.get(&graphics, 16 + 9 - 64, 101 + 16), Some((3, 1)));
        assert_eq!(medium.get(&graphics, 16 + 9, 102), None, "transparent");
        assert_eq!(medium.get(&graphics, 16 + 9, 99), None);
        assert_eq!(medium.get(&graphics, 16 + 9, 132), None);
        assert_eq!(layer(16, FLIP_X | FLIP_Y).get(&graphics, 16 + 6, 100 + 14), Some((0, 1)));
        // The same bytes are in the first 32 pixels tile, and in the third 8 pixels one.
        assert_eq!(layer(32, 0).get(&graphics, 25, 108), Some((0, 1)));
        let mut small = layer(8, 0);
        *small.tile_mut(1, 0).unwrap() = Tile { code: 2, attributes: 0 };
        assert_eq!(small.get(&graphics, 9, 101), Some((0, 1)));
        *small.tile_mut(0, 0).unwrap() = Tile { code: 2, attributes: 0 };
        assert_eq!(small.get(&graphics, 1, 101), None, "the other half");
        assert!(small.tile_mut(0, 2).is_none());
    }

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
    fn nothing_wraps_in_a_wide_view() {
        let objects = [object(0xFFF8, 0, 0, 0x100), object(516, 0, 0, 0)];
        let layer = ObjectLayer::wide(&flat_tiles(&[1, 1]), &objects, -4);
        // From -8 to 24, cut at -4, and from 516 on, which is out.
        assert!(layer.get(0, 0).is_some() && layer.get(27, 0).is_some());
        assert!(layer.get(28, 0).is_none() && layer.get(511, 0).is_none());
        let layer = ObjectLayer::wide(&flat_tiles(&[1, 1]), &objects, 10);
        assert!(layer.get(505, 0).is_none() && layer.get(506, 0).is_some());
    }

    #[test]
    fn positions_wrap_at_512() {
        let layer = ObjectLayer::new(&flat_tiles(&[1, 1]), &[object(500, 0, 0, 0x100)]);
        assert!(layer.get(511, 0).is_some());
        assert!(layer.get(3, 0).is_none(), "a tile is cut at the edge");
        assert!(layer.get(4, 0).is_some(), "the next one wraps around");
    }
}
