//! Drawing of CPS1 sprites and scroll layers: tile decoding and the hardware object list.

use crate::{between::Art, mesh};
use alloc::{vec, vec::Vec};
use core::ops::Range;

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

/// Gives the tiles of an object with their places, which have more bits than those of the hardware.
pub(crate) fn each_tile(
    graphics: &[u8],
    object: Object,
    mut give: impl FnMut([u8; TILE * TILE], u16, u16),
) {
    let graphics = part(graphics, object.y);
    let (columns, rows) = (object.columns(), object.rows());
    let (flip_x, flip_y) = (object.attributes & FLIP_X != 0, object.attributes & FLIP_Y != 0);
    for row in 0..rows {
        for column in 0..columns {
            let source_column = if flip_x { columns - 1 - column } else { column };
            let source_row = if flip_y { rows - 1 - row } else { row };
            // Tiles are arranged in the ROM as pages 16 tiles wide; columns wrap around.
            let code = (object.code & !0xF | (object.code + source_column) & 0xF)
                .wrapping_add(source_row << 4);
            if let Some(pens) = sprite_tile(graphics, code) {
                give(pens, object.x.wrapping_add(column * 16), object.y.wrapping_add(row * 16));
            }
        }
    }
}

/// Something that is drawn in the place of some objects.
pub(crate) struct Stamp<'a> {
    /// Their places in the list.
    pub objects: Range<usize>,
    pub art: &'a Art,
    /// Where the point that the drawing is placed from is, in object coordinates.
    pub at: (u16, u16),
    pub is_mirrored: bool,
}

/// The 512x512 area that objects are drawn on.
pub struct ObjectLayer {
    pixels: Vec<u16>,
    /// Object coordinate of the first column, if it is not that of the hardware. Then nothing
    /// comes back at the opposite side.
    left: Option<i16>,
    /// What is transparent over each pixel, the nearest one last, if it has to be.
    veils: Vec<[u16; VEILS]>,
    /// The palette and the pen of the shadows, which are transparent too: tiles with nothing else.
    shadow: Option<(u8, u8)>,
    /// What can be a point of the mesh of the tile beside it, and what was there before.
    doubts: Vec<Doubt>,
}

/// A pixel alone in the edge of a tile.
struct Doubt {
    place: usize,
    value: u16,
    before: u16,
    veils: [u16; VEILS],
}

/// How many transparent things can be seen one over another.
pub(crate) const VEILS: usize = 2;

impl ObjectLayer {
    /// Side in pixels.
    pub const SIZE: usize = 512;
    const EMPTY: u16 = u16::MAX;

    /// Draws a list of objects. The first ones end up in front.
    pub fn new(graphics: &[u8], objects: &[Object]) -> Self {
        Self::with_left(graphics, objects, None)
    }

    /// Draws a list with other drawings in the place of some objects. If there is a `left`, the view is a [wide](Self::wide)
    /// one. If there is a shadow, its palette and pen, it and the [meshes](crate::mesh) are transparent, and are said by
    /// [`veils`](Self::veils).
    pub(crate) fn with_stamps(
        graphics: &[u8],
        objects: &[Object],
        left: Option<i16>,
        shadow: Option<(u8, u8)>,
        stamps: &[Stamp],
    ) -> Self {
        let mut layer = Self::empty(left, shadow.is_some());
        layer.shadow = shadow;
        for (place, &object) in objects.iter().enumerate().rev() {
            match stamps.iter().find(|stamp| stamp.objects.contains(&place)) {
                Some(stamp) if place + 1 == stamp.objects.end => layer.stamp(graphics, stamp),
                Some(_) => {}
                None => layer.draw(graphics, object),
            }
        }
        layer.solve_doubts();
        layer
    }

    fn stamp(&mut self, graphics: &[u8], stamp: &Stamp) {
        let mask = if graphics.len() > FIRST_BOARD { 0x3FF } else { 0x1FF };
        let left = i32::from(stamp.at.0 as i16) - self.left.map_or(0, i32::from);
        for (x, y, dot) in stamp.art.dots() {
            let x = left + if stamp.is_mirrored { -1 - x } else { x };
            let y = usize::from(stamp.at.1.wrapping_add_signed(y as i16) & mask);
            if (0..Self::SIZE as i32).contains(&x) && y < Self::SIZE {
                let place = y * Self::SIZE + x as usize;
                self.pixels[place] = dot;
                if let Some(veils) = self.veils.get_mut(place) {
                    *veils = [Self::EMPTY; VEILS];
                }
            }
        }
    }

    fn empty(left: Option<i16>, blends: bool) -> Self {
        let veils =
            if blends { vec![[Self::EMPTY; VEILS]; Self::SIZE * Self::SIZE] } else { Vec::new() };
        Self {
            pixels: vec![Self::EMPTY; Self::SIZE * Self::SIZE],
            left,
            veils,
            shadow: None,
            doubts: Vec::new(),
        }
    }

    /// The same for a wider view, which starts in any object coordinate. Those that do not fit
    /// in the 9 bits of the hardware are negative or go on to the right.
    pub fn wide(graphics: &[u8], objects: &[Object], left: i16) -> Self {
        Self::with_left(graphics, objects, Some(left))
    }

    fn with_left(graphics: &[u8], objects: &[Object], left: Option<i16>) -> Self {
        let mut layer = Self::empty(left, false);
        for &object in objects.iter().rev() {
            layer.draw(graphics, object);
        }
        layer
    }

    /// Draws a list where the last ones end up in front, and the three highest bits of the column are a priority, as in the
    /// second board. `left` is how far from the usual place the first column is. With the palette and
    /// the pen of the shadows, they and the [meshes](crate::mesh) are transparent.
    pub(crate) fn with_priorities(
        graphics: &[u8],
        objects: &[Object],
        left: i16,
        shadow: Option<(u8, u8)>,
    ) -> Self {
        let left = Some(left).filter(|left| *left != 0);
        let mut layer = Self::empty(left, shadow.is_some());
        layer.shadow = shadow;
        for &object in objects {
            layer.draw_with(graphics, object, (object.x >> 13) << 9);
        }
        layer.solve_doubts();
        layer
    }

    /// Palette and pen of a pixel, or `None` where nothing was drawn.
    pub fn get(&self, x: usize, y: usize) -> Option<(u8, u8)> {
        self.get_with_priority(x, y).map(|(palette, pen, _)| (palette, pen))
    }

    /// The same with the priority.
    pub fn get_with_priority(&self, x: usize, y: usize) -> Option<(u8, u8, u8)> {
        Self::read(self.pixels[y * Self::SIZE + x])
    }

    fn read(value: u16) -> Option<(u8, u8, u8)> {
        let get = |bit: u16, mask: u16| (value >> bit & mask) as u8;
        (value != Self::EMPTY).then(|| (get(4, 0x1F), get(0, 0xF), get(9, 7)))
    }

    /// The same for what is transparent over it, from back to front.
    pub(crate) fn veils(&self, x: usize, y: usize) -> impl Iterator<Item = (u8, u8, u8)> {
        let all = self.veils.get(y * Self::SIZE + x).copied().unwrap_or([Self::EMPTY; VEILS]);
        all.into_iter().filter_map(Self::read)
    }

    /// A pixel alone is of a mesh if there is one of the same colors around it.
    fn solve_doubts(&mut self) {
        const COLORS: u16 = !0xF;
        for Doubt { place, value, before, veils } in core::mem::take(&mut self.doubts) {
            let sides = [
                place.wrapping_sub(1),
                place + 1,
                place.wrapping_sub(Self::SIZE),
                place + Self::SIZE,
            ];
            let is_same = |side: &&usize| {
                let veil = self.veils.get(**side).map(|veils| veils[VEILS - 1]);
                veil.is_some_and(|veil| veil != Self::EMPTY && (veil ^ value) & COLORS == 0)
            };
            if self.pixels[place] == value && sides.iter().any(|side| is_same(&side)) {
                self.pixels[place] = before;
                self.veils[place] = [veils[VEILS - 1], value];
            }
        }
    }

    fn draw(&mut self, graphics: &[u8], object: Object) {
        self.draw_with(graphics, object, 0);
    }

    /// `mark` is added to each pixel.
    fn draw_with(&mut self, graphics: &[u8], object: Object, mark: u16) {
        // The second board has twice the room, and only half of it can be seen.
        let mask = if part(graphics, object.y).len() > FIRST_BOARD { 0x3FF } else { 0x1FF };
        each_tile(graphics, object, |pens, x, y| {
            let x = match self.left {
                // Its columns come back, and half of a tile can be before the first one.
                Some(left) if mask > 0x1FF => {
                    i32::from(x.wrapping_add_signed(TILE as i16 - left) & mask) - TILE as i32
                }
                Some(left) => i32::from(x as i16) - i32::from(left),
                None => i32::from(x & mask),
            };
            self.draw_tile(&pens, (x, usize::from(y & mask)), object.attributes, mark);
        });
    }

    fn draw_tile(
        &mut self,
        pens: &[u8; TILE * TILE],
        (left, top): (i32, usize),
        attributes: u16,
        mark: u16,
    ) {
        let palette = (attributes & 0x1F) as u8;
        let mesh = if self.veils.is_empty() { None } else { mesh_of(pens) };
        let is_shadow = self.shadow.is_some_and(|(of_all, shadow)| {
            palette == of_all && pens.iter().all(|pen| [shadow, TRANSPARENT_PEN].contains(pen))
        });
        for (i, &pen) in pens.iter().enumerate() {
            let veil = mesh.as_ref().map_or(TRANSPARENT_PEN, |mesh| mesh[i]);
            let is_veil = veil != TRANSPARENT_PEN;
            let pen = if is_veil { veil } else { pen };
            if pen == TRANSPARENT_PEN {
                continue;
            }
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
                let place = y * Self::SIZE + x;
                let value = mark | u16::from(palette) << 4 | u16::from(pen);
                if is_veil || is_shadow {
                    let [_, last] = self.veils[place];
                    // The same thing twice is only one, as its points are in the same places.
                    if last != value {
                        self.veils[place] = [last, value];
                    }
                    continue;
                }
                let before = core::mem::replace(&mut self.pixels[place], value);
                if let Some(veils) = self.veils.get_mut(place) {
                    if is_alone(pens, i) {
                        self.doubts.push(Doubt { place, value, before, veils: *veils });
                    }
                    *veils = [Self::EMPTY; VEILS];
                }
            }
        }
    }
}

/// Whether a pixel of a tile is in its edge, with nothing at its sides.
fn is_alone(pens: &[u8; TILE * TILE], place: usize) -> bool {
    const LAST: usize = TILE - 1;
    let (x, y) = (place % TILE, place / TILE);
    let has = |x: usize, y: usize| pens[y * TILE + x] != TRANSPARENT_PEN;
    (x == 0 || y == 0 || x == LAST || y == LAST)
        && !(x > 0 && has(x - 1, y) || x < LAST && has(x + 1, y))
        && !(y > 0 && has(x, y - 1) || y < LAST && has(x, y + 1))
}

/// The pen that each pixel of a tile has in a [mesh], and the transparent one where there is none.
fn mesh_of(pens: &[u8; TILE * TILE]) -> Option<[u8; TILE * TILE]> {
    let row = |y: usize| {
        let bit = |x: usize| u64::from(pens[y * TILE + x] != TRANSPARENT_PEN) << x;
        (0..TILE).map(bit).sum()
    };
    if !(0..TILE).any(|y| mesh::may_have(row(y))) {
        return None;
    }
    let place = |x: i32, y: i32| {
        let is_in = |one: i32| (0..TILE as i32).contains(&one);
        (is_in(x) && is_in(y)).then(|| y as usize * TILE + x as usize)
    };
    let at = |x: i32, y: i32| place(x, y).map(|place| pens[place] != TRANSPARENT_PEN);
    Some(core::array::from_fn(|i| {
        let point = mesh::find(at, ((i % TILE) as i32, (i / TILE) as i32));
        point.and_then(|(x, y)| place(x, y)).map_or(TRANSPARENT_PEN, |place| pens[place])
    }))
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

    /// Graphics where the rows of tile `n` are `rows[n]`, one after another: the bits that are set are transparent, and
    /// the rest has pen 0.
    fn striped_tiles(rows: &[[u8; 2]]) -> Vec<u8> {
        rows.iter().flat_map(|two| (0..TILE_BYTES).map(move |i| two[i / 8 % 2])).collect()
    }

    #[test]
    fn meshes_and_shadows_let_see_what_is_behind() {
        const MESH: u16 = 0;
        const FULL: u16 = 1;
        const NOTHING: u16 = 2;
        const SHADOW: (u8, u8) = (5, 0);
        let graphics = striped_tiles(&[[0x55, 0xAA], [0, 0], [0xFF, 0xFF]]);
        let blended = |objects: &[Object]| {
            ObjectLayer::with_stamps(&graphics, objects, None, Some(SHADOW), &[])
        };
        let front = [object(0, 0, MESH, 2), object(32, 0, FULL, 5), object(48, 0, NOTHING, 2)];
        let back = [object(0, 0, FULL, 3), object(32, 0, FULL, 4)];
        let layer = blended(&[&front[..], &back].concat());
        let veils = |x, y| layer.veils(x, y).map(|one| (one.0, one.1)).collect::<Vec<_>>();
        for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1), (7, 8), (15, 15)] {
            assert_eq!((layer.get(x, y), veils(x, y)), (Some((3, 0)), vec![(2, 0)]), "{x} {y}");
        }
        assert_eq!((layer.get(40, 3), veils(40, 3)), (Some((4, 0)), vec![SHADOW]));
        assert_eq!((layer.get(50, 3), veils(50, 3)), (None, vec![]));
        // What goes in front hides them too.
        let hidden = [object(0, 0, FULL, 3), object(0, 0, MESH, 2)];
        let layer = blended(&hidden);
        assert_eq!((layer.get(0, 0), layer.veils(0, 0).count()), (Some((3, 0)), 0));
        // Without it, all is as in the hardware.
        let layer = ObjectLayer::new(&graphics, &front);
        assert_eq!((layer.get(0, 0), layer.get(1, 0)), (Some((2, 0)), None));
        assert_eq!((layer.get(40, 3), layer.veils(40, 3).count()), (Some(SHADOW), 0));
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
