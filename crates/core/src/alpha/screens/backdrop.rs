//! What is behind the screens where nobody fights (`0x1E256`): the same two pictures in all of them, and the map in one.

use super::{logo::Whose, piece::put_colors};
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
    /// The first one can have the two pictures of the map, that are seen in turns.
    first: Vec<TileLayer>,
    others: [TileLayer; 2],
    /// Where they are, across.
    places: [i32; 2],
    /// Which layer is over which one, for the [`Picture`](crate::alpha::picture::Picture).
    pub order: [u16; 2],
}

/// The pages of a layer, from the left, and how far down they are.
type Pages<'a> = (&'a [u32], usize);

/// The layer with the name of who made the game, from a tile (`0x4914`).
fn name(from: [usize; 2]) -> Result<TileLayer, DataError> {
    /// The first one, and how many there are.
    const NAME: u16 = 0x150;
    const SIZE: [usize; 2] = [16, 3];
    const TILES: usize = 64;
    let tile = |column: usize, row: usize| {
        let at = [column.wrapping_sub(from[0]), row.wrapping_sub(from[1])];
        let is_in = at[0] < SIZE[0] && at[1] < SIZE[1];
        let code = NAME + (at[0] + SIZE[0] * at[1]) as u16;
        Ok::<_, DataError>(if is_in {
            Tile { code, attributes: 1 }
        } else {
            Tile { code: EMPTY[0], attributes: 0 }
        })
    };
    Ok(TileLayer::new(8, (TILES, TILES), 0, tile)?.with_graphics(GRAPHICS))
}

impl Backdrop {
    /// The one of the map, or the one of the others.
    pub fn new(program: &Memory, has_map: bool) -> Result<Self, DataError> {
        /// The map goes on at the right.
        const MAPS: [Pages; 2] = [(&[0x50, 0x50], 1), (&[0x51, 0x51], 1)];
        let first: &[Pages] = if has_map { &MAPS } else { &[(&[], 0)] };
        let order = [0x1B0E, 0x2461];
        Self::of(program, first, [&[0x86, 0x87], &[0x81, 0x82]], [-0x80, 0x40], order)
    }

    /// The one of the best players, without what is behind the first one, and with it.
    pub(super) fn ranking(program: &Memory) -> Result<Self, DataError> {
        let mut own = Self::new(program, false)?;
        // It is a page and the same one again, some rows farther down, and what does not fit in a column goes to the next one.
        const PAGE: u32 = 0x55;
        const DOWN: u32 = 6;
        const SIDE: usize = 32;
        const TILES: usize = 64;
        let tile = |column: usize, row: usize| {
            let at = (column as u32 * SIDE as u32 + row as u32).checked_sub(DOWN);
            match at.filter(|_| row < SIDE) {
                Some(at) => {
                    let [column, row] = [at / SIDE as u32 % SIDE as u32, at % SIDE as u32];
                    page_tile(program, 0, PAGE, [column, row])
                }
                None => Ok(Tile { code: EMPTY[0], attributes: 0 }),
            }
        };
        let map = TileLayer::new(8, (TILES, TILES), 0, tile)?.with_graphics(GRAPHICS);
        own.first.insert(0, map);
        Ok(own)
    }

    /// There is nothing.
    pub fn empty(program: &Memory) -> Result<Self, DataError> {
        Self::of(program, &[(&[], 0)], [&[], &[]], [0, 0], [0x1B0E, 0x2461])
    }

    /// One of the logos.
    pub(super) fn logo(program: &Memory, whose: Whose) -> Result<Self, DataError> {
        const TILES: usize = 64;
        let (pages, from): (&[u32], _) = match whose {
            Whose::Sound => (&[0x4F, 0x50], [16, 25]),
            Whose::Makers => (&[], [15, 15]),
        };
        let mut own = Self::of(program, &[], [&[], pages], [-0xC0, 0], [0x1E0E, 0x4261])?;
        if whose == Whose::Makers {
            // All of it is of only one color.
            const PLAIN: Tile = Tile { code: 0xB01, attributes: 0 };
            const COLUMNS: usize = 12;
            const ROWS: usize = 8;
            let nothing = Tile { code: EMPTY[2], attributes: 0 };
            let tile = |column, row| {
                Ok::<_, DataError>(if column < COLUMNS && row < ROWS { PLAIN } else { nothing })
            };
            own.others[1] = TileLayer::new(32, (TILES, TILES), 0, tile)?.with_graphics(GRAPHICS);
        }
        own.first.push(name(from)?);
        Ok(own)
    }

    /// The one of who made the game, with the globe in the middle.
    pub(super) fn credits(program: &Memory) -> Result<Self, DataError> {
        Ok(Self { places: [0x40; 2], ..Self::new(program, false)? })
    }

    /// The one of the last words, with the name of who made the game (`0xAD3A0`).
    pub(super) fn thanks(program: &Memory) -> Result<Self, DataError> {
        let mut own = Self::of(program, &[], [&[], &[0x81, 0x82]], [0x40, 0x40], [0x1B0E, 0x2461])?;
        own.first.push(name([16, 20])?);
        Ok(own)
    }

    /// The one of the title.
    pub(super) fn title(program: &Memory) -> Result<Self, DataError> {
        let others: [&[u32]; 2] = [&[0x80, 0x81], &[0x52, 0x53]];
        Self::of(program, &[(&[0x52, 0x53], 0)], others, [-0xC0, 0], [0x1E0E, 0x4261])
    }

    fn of(
        program: &Memory,
        first: &[Pages],
        others: [&[u32]; 2],
        places: [i32; 2],
        order: [u16; 2],
    ) -> Result<Self, DataError> {
        let first = first.iter().map(|pages| read(program, 0, *pages));
        Ok(Self {
            first: first.collect::<Result<_, _>>()?,
            others: [read(program, 1, (others[0], 0))?, read(program, 2, (others[1], 0))?],
            places,
            order,
        })
    }

    /// How its layers are seen. On the map, how high it is, and whether it is the turn of the other picture.
    pub fn seen(&self, height: i16, is_other: bool) -> [Seen<'_>; 3] {
        const TOP: i32 = 16;
        const MAP: i32 = 0x100;
        let seen = |map, x, y| Seen { map, x, y, shifts: Vec::new() };
        let first = &self.first[usize::from(is_other) % self.first.len()];
        let [second, third] = &self.others;
        [
            seen(first, 0, MAP - i32::from(height) + TOP),
            seen(second, self.places[0], TOP),
            seen(third, self.places[1], TOP),
        ]
    }
}

/// What there is where nothing is drawn.
const EMPTY: [u16; 3] = [0x20, 0x6C20, 0xB00];

/// A layer with some pages.
fn read(program: &Memory, layer: usize, (pages, down): Pages) -> Result<TileLayer, DataError> {
    const TILES: usize = 64;
    let side = 8 << layer;
    let tile = |column: usize, row: usize| {
        let in_page = 256 / side;
        let page = pages.get(column / in_page).filter(|_| row / in_page == down);
        match page {
            Some(page) => page_tile(program, layer, *page, [column as u32, row as u32]),
            None => Ok(Tile { code: EMPTY[layer], attributes: 0 }),
        }
    };
    Ok(TileLayer::new(side, (TILES, TILES), 0, tile)?.with_graphics(GRAPHICS))
}

/// Copies the colors of the objects and of each layer (`0x1FCAA`).
fn put_all(program: &Memory, colors: &mut [u16], all: [u32; 4]) -> Result<(), DataError> {
    const PALETTES: usize = 32;
    all.into_iter()
        .enumerate()
        .try_for_each(|(at, from)| put_colors(program, colors, PALETTES * at, from, PALETTES))
}

/// Every color that is not of a fight.
pub(in crate::alpha) fn put_plain_colors(
    program: &Memory,
    colors: &mut [u16],
) -> Result<(), DataError> {
    put_all(program, colors, [0x33_BC74, 0x34_0154, 0x34_6FB4, 0x34_9FB4])
}

/// Every color while somebody is chosen (`0x1FA5E`), with the ones of a look (`0x1E1F4`).
pub(super) fn put_choosing_colors(
    program: &Memory,
    colors: &mut [u16],
    look: u8,
) -> Result<(), DataError> {
    put_all(program, colors, [0x33_C074, 0x34_0554, 0x34_73B4, 0x34_A3B4])?;
    let look = u32::from(look);
    put_colors(program, colors, 20, 0x35_E854 + 0x160 * look, 11)?;
    put_colors(program, colors, 64, 0x36_3CF4 + 0x60 * look, 1)?;
    put_colors(program, colors, 96, 0x36_4B34 + 0x60 * look, 1)
}

/// Those of the map, and of what there is behind other things (`0x1F07A`).
pub(super) fn put_colors_of(
    program: &Memory,
    colors: &mut [u16],
    look: u8,
) -> Result<(), DataError> {
    const COLORS: [(usize, u32, usize, u32); 4] = [
        (10, 0x35_E354, 8, 256),
        (32, 0x36_2954, 1, 32),
        (64, 0x36_3CD4, 1, 96),
        (96, 0x36_4B14, 1, 96),
    ];
    for (to, from, count, size) in COLORS {
        put_colors(program, colors, to, from + size * u32::from(look), count)?;
    }
    Ok(())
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
