//! What is behind the screens where nobody fights (`0x1E256`): the same two pictures in all of them, and the map in one.

use super::piece::put_colors;
use crate::{
    DataError,
    alpha::{
        picture::Seen,
        stage::{GRAPHICS, page_tile},
    },
    rom::Memory,
    video::{Tile, TileLayer},
};
use alloc::vec::Vec;

/// Its layers.
#[derive(Clone)]
pub struct Backdrop {
    /// The first one is empty, or has the two pictures of the map that are seen in turns.
    first: Vec<TileLayer>,
    others: [TileLayer; 2],
}

impl Backdrop {
    /// Which layer is over which one, for the [`Picture`](crate::alpha::picture::Picture).
    pub const ORDER: [u16; 2] = [0x1B0E, 0x2461];

    /// The one of the map, or the one of the others.
    pub fn new(program: &Memory, has_map: bool) -> Result<Self, DataError> {
        /// What there is where nothing is drawn.
        const EMPTY: [u16; 3] = [0x20, 0x6C20, 0xB00];
        const MAPS: [u32; 2] = [0x50, 0x51];
        const PAGES: [[u32; 2]; 2] = [[0x86, 0x87], [0x81, 0x82]];
        const TILES: usize = 64;
        let layer = |layer: usize, page: &dyn Fn(usize, usize) -> Option<u32>| {
            let side = 8 << layer;
            let tile = |column: usize, row: usize| {
                let in_page = 256 / side;
                match page(column / in_page, row / in_page) {
                    Some(page) => page_tile(program, layer, page, [column as u32, row as u32]),
                    None => Ok(Tile { code: EMPTY[layer], attributes: 0 }),
                }
            };
            Ok(TileLayer::new(side, (TILES, TILES), 0, tile)?.with_graphics(GRAPHICS))
        };
        let other = |index: usize| {
            layer(index + 1, &|x, y| PAGES[index].get(x).copied().filter(|_| y == 0))
        };
        let first = if has_map {
            let map = |page: u32| layer(0, &|_, y| (y == 1).then_some(page));
            MAPS.into_iter().map(map).collect::<Result<_, _>>()?
        } else {
            alloc::vec![layer(0, &|_, _| None)?]
        };
        Ok(Self { first, others: [other(0)?, other(1)?] })
    }

    /// How its layers are seen. On the map, how high it is, and whether it is the turn of the other picture.
    pub fn seen(&self, height: i16, is_other: bool) -> [Seen<'_>; 3] {
        const TOP: i32 = 16;
        const SECOND: i32 = -0x80;
        const THIRD: i32 = 0x40;
        const MAP: i32 = 0x100;
        let seen = |map, x, y| Seen { map, x, y, shifts: Vec::new() };
        let first = &self.first[usize::from(is_other) % self.first.len()];
        let [second, third] = &self.others;
        [
            seen(first, 0, MAP - i32::from(height) + TOP),
            seen(second, SECOND, TOP),
            seen(third, THIRD, TOP),
        ]
    }
}

/// Every color while somebody is chosen (`0x1FA5E`), with the ones of a look (`0x1E1F4`).
pub(super) fn put_choosing_colors(
    program: &Memory,
    colors: &mut [u16],
    look: u8,
) -> Result<(), DataError> {
    const PALETTES: usize = 32;
    const ALL: [u32; 4] = [0x33_C074, 0x34_0554, 0x34_73B4, 0x34_A3B4];
    for (at, from) in ALL.into_iter().enumerate() {
        put_colors(program, colors, PALETTES * at, from, PALETTES)?;
    }
    let look = u32::from(look);
    put_colors(program, colors, 20, 0x35_E854 + 0x160 * look, 11)?;
    put_colors(program, colors, 64, 0x36_3CF4 + 0x60 * look, 1)?;
    put_colors(program, colors, 96, 0x36_4B34 + 0x60 * look, 1)
}

/// Those that change for the versus and the prologue (`0x1F3C6`).
pub(super) fn put_fight_colors(
    program: &Memory,
    colors: &mut [u16],
    look: u8,
) -> Result<(), DataError> {
    let look = u32::from(look);
    put_colors(program, colors, 20, 0x35_E854 + 0x160 * look, 10)?;
    put_colors(program, colors, 64, 0x36_3D14 + 0x60 * look, 1)?;
    put_colors(program, colors, 96, 0x36_4B54 + 0x60 * look, 1)
}
