//! What the second board of Capcom has in its memory for the picture: the tiles of the layers, the lines of one of them, and the colors.
//!
//! The scenes come so fast that the game gets one ready while another one is seen, so there are two sets of everything.

use crate::{
    DataError,
    alpha::{
        character::{long, word},
        screens::BRIGHT,
        stage::{GRAPHICS, Stage, page_tile},
    },
    rom::Memory,
    video::{Tile, TileLayer},
};
use alloc::{vec, vec::Vec};

const START: u32 = 0x90_0000;
const WORDS: usize = 0x1_8000;
/// Between a set and the other one.
const SET: u32 = 0x1_0000;
/// The layers of the first one, its colors, and those with the light that changes, which are not so far in the other one.
const LAYERS: [u32; 3] = [START, 0x90_4000, 0x90_8000];
const COLORS: u32 = 0x90_C000;
const LIT: [u32; 2] = [0x91_E000, 0x92_C000];
/// Where the lines of the second layer are.
const LINES: [u32; 2] = [0x90_E000, 0x90_F800];
const LINE_WORDS: usize = 0x400;
/// How far each line is when nothing moves it.
const STILL: u16 = 0xC0;
/// Tiles of each layer, each way, and the side of one.
const TILES: usize = 64;
const SIDES: [usize; 3] = [8, 16, 32];
/// What there is where nothing is drawn.
const EMPTY: [u16; 3] = [0x20, 0x6C20, 0xB00];
/// Words of a palette, and how many each layer has.
const PALETTE: usize = 16;
const GROUP: usize = 32;

/// Colors that are always there, as the registers say where they are.
pub(super) const BLACK: u16 = 0x92A0;
const WHITE: u16 = 0x9280;
const FLASH: u16 = 0x9260;

#[derive(Clone)]
pub(super) struct Board {
    words: Vec<u16>,
}

/// Where the word of an address is.
fn place(address: u32) -> usize {
    (address - START) as usize / 2
}

/// Where a tile is, from the start of its layer: the memory goes down by pages of 256 lines.
fn tile_place(layer: usize, column: usize, row: usize) -> usize {
    let rows = 256 / SIDES[layer];
    let [column, row] = [column % TILES, row % TILES];
    row % rows + column * rows + row / rows * rows * TILES
}

impl Board {
    pub fn new() -> Self {
        const SIZE: usize = 0x1000;
        let mut board = Self { words: vec![0; WORDS] };
        for (register, more) in [(WHITE, [0xFFFF; 2]), (FLASH, [0xFF00; 2]), (BLACK, [0; 2])] {
            for pair in board.words[place(u32::from(register) << 8)..][..SIZE].chunks_mut(2) {
                pair.copy_from_slice(&more);
            }
        }
        for set in 0..2 {
            board.clear(set as usize);
            board.words[place(COLORS + SET * set)..][..4 * GROUP * PALETTE].fill(BRIGHT);
        }
        board
    }

    /// The colors that a register says.
    pub fn colors(&self, register: u16) -> &[u16] {
        const ALL: usize = 0x800;
        &self.words[place(u32::from(register) << 8)..][..ALL]
    }

    /// Those of the first set, to change them.
    pub fn own_colors(&mut self) -> &mut [u16] {
        const ALL: usize = 0x800;
        &mut self.words[place(COLORS)..][..ALL]
    }

    /// Copies some palettes (`0x1B7CE`). In each set there are those of the objects and of the three layers.
    pub fn paint(
        &mut self,
        program: &Memory,
        set: usize,
        to: usize,
        from: u32,
        count: usize,
    ) -> Result<(), DataError> {
        let start = place(COLORS + SET * set as u32) + PALETTE * to;
        for (color, at) in
            self.words[start..][..PALETTE * count].iter_mut().zip((from..).step_by(2))
        {
            *color = word(program, at)? | BRIGHT;
        }
        Ok(())
    }

    /// The palettes that nothing changes are all white.
    pub fn whiten(&mut self, to: usize) {
        self.words[place(COLORS) + PALETTE * to..][..PALETTE].fill(0xFFFF);
    }

    /// There is nothing in any layer (`0x7AE4` and `0x7B02`).
    pub fn clear(&mut self, set: usize) {
        for (start, code) in LAYERS.into_iter().zip(EMPTY) {
            let start = place(start + SET * set as u32);
            for tile in self.words[start..][..2 * TILES * TILES].chunks_mut(2) {
                tile.copy_from_slice(&[code, 0]);
            }
        }
        self.words[place(LINES[set])..][..LINE_WORDS].fill(STILL);
    }

    /// Some lines of the first set go farther.
    pub fn move_lines(&mut self, from: usize, far: impl IntoIterator<Item = u16>) {
        for (line, far) in self.words[place(LINES[0]) + from..].iter_mut().zip(far) {
            *line = far;
        }
    }

    /// Fills a layer with the pages of one of its lists (`0x73C0`, `0x7414` and `0x7478`).
    pub fn put_pages(
        &mut self,
        program: &Memory,
        set: usize,
        layer: usize,
        list: u32,
    ) -> Result<(), DataError> {
        const LISTS: [u32; 3] = [0x7404, 0x7458, 0x74BC];
        const COUNTS: [u32; 3] = [4, 16, 64];
        let start = place(LAYERS[layer] + SET * set as u32);
        let list = LISTS[layer] + COUNTS[layer] * list;
        let (rows, across) = (256 / SIDES[layer], TILES / (256 / SIDES[layer]));
        for page in 0..COUNTS[layer] {
            let address = list + page;
            let number = program.u8(address).ok_or(DataError { address })?;
            let [left, top] = [page as usize % across * rows, page as usize / across * rows];
            for column in 0..rows {
                for row in 0..rows {
                    let at = [column as u32, row as u32];
                    let tile = page_tile(program, layer, number.into(), at)?;
                    let to = start + 2 * tile_place(layer, left + column, top + row);
                    self.words[to..][..2].copy_from_slice(&[tile.code, tile.attributes]);
                }
            }
        }
        Ok(())
    }

    /// Fills the layers with those of a stage, as they are around a column.
    pub fn put_stage(&mut self, stage: &Stage, x: i32) {
        for layer in 0..3 {
            let map = stage.map(layer);
            let first = x / SIDES[layer] as i32 - (TILES as i32 - 384 / SIDES[layer] as i32) / 2;
            for column in first..first + TILES as i32 {
                let columns = map.width() / SIDES[layer];
                for row in 0..TILES {
                    let from = column.rem_euclid(columns as i32) as usize;
                    let Some(tile) = map.tile(from, row) else { continue };
                    let to = tile_place(layer, column.rem_euclid(TILES as i32) as usize, row);
                    let to = place(LAYERS[layer]) + 2 * to;
                    self.words[to..][..2].copy_from_slice(&[tile.code, tile.attributes]);
                }
            }
        }
    }

    /// Fills some places of the lower half of the first layer of the first set with a tile (`0x7590` and `0x75BE`).
    pub fn fill(&mut self, code: u16, is_in: impl Fn(usize, usize) -> bool) {
        const COLUMNS: usize = 48;
        const ROWS: usize = 32;
        for (column, row) in (0..COLUMNS).flat_map(|column| (0..ROWS).map(move |row| (column, row)))
        {
            if is_in(column, row) {
                let to = place(LAYERS[0]) + 2 * tile_place(0, column, ROWS + row);
                self.words[to..][..2].copy_from_slice(&[code, 0]);
            }
        }
    }

    /// Draws one of the big pictures (`0x74FC`), which are in the second layer or in another one, from an address.
    pub fn put_picture(
        &mut self,
        program: &Memory,
        (image, part): (u8, u8),
        (palette, is_turned): (u8, bool),
        address: u32,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0x3B_3344;
        const CODES: u16 = 0x6C00;
        const TURNS: u16 = 0x20;
        const WAYS: u16 = 0x60;
        /// Bytes of a column of a page, and of a row of pages.
        const COLUMN: u32 = 0x40;
        const PAGES: u32 = 0x1000;
        let own = u32::from(word(program, LIST + 2 * u32::from(image))?) + 8 * u32::from(part);
        let mut from = long(program, LIST + own + 4)?;
        let [rows, columns] = [word(program, from + 2)?, word(program, from + 4)?];
        from += 6;
        // It goes on at the other side of the layer.
        let across = |at: u32, far: u32| at & !0xFFF | at.wrapping_add(far) & 0xFFC;
        let mut start = address;
        if is_turned {
            start = across(start, COLUMN * u32::from(columns));
        }
        for _ in 0..=columns {
            let mut to = start;
            for _ in 0..=rows {
                let [code, attributes] = [word(program, from)?, word(program, from + 2)?];
                from += 4;
                let turn = if is_turned { TURNS } else { 0 };
                let ways = (attributes ^ turn) & WAYS;
                let attributes =
                    attributes & 0xFF00 | attributes.wrapping_add(palette.into()) & 0x1F | ways;
                self.words[place(to)..][..2]
                    .copy_from_slice(&[code.wrapping_add(CODES), attributes]);
                to += 4;
                if to.is_multiple_of(COLUMN) {
                    // The next page down.
                    let last = to - 4;
                    to = last & 0xFFFF_CFC0 | (last + PAGES) & 0x3000;
                }
            }
            start = across(start, if is_turned { COLUMN.wrapping_neg() } else { COLUMN });
        }
        Ok(())
    }

    /// Makes the copy of the colors of a set whose light changes (`0x7602` and `0x7668`). Each bit is one of the palettes that change, which
    /// start in white, or in black in the other set.
    pub fn start_light(&mut self, set: usize, which: [u32; 4]) {
        let first = if set == 0 { 0xFFFF } else { BRIGHT };
        for palette in 0..4 * GROUP {
            let to = place(LIT[set]) + PALETTE * palette;
            let after = which[palette / GROUP] >> (palette % GROUP);
            // It goes from the last one to the first one, and takes the next color for those that do not change, even if it has skipped some.
            let from = palette + (after >> 1).count_ones() as usize;
            let from = place(COLORS + SET * set as u32) + PALETTE * from;
            if after & 1 != 0 {
                self.words[to..to + PALETTE].fill(first);
            } else {
                self.words.copy_within(from..from + PALETTE, to);
            }
        }
    }

    /// Goes on with it (`0x76E2` and `0x7748`): it can be at most as dark as this, or at most as bright.
    pub fn step_light(&mut self, set: usize, which: [u32; 4], light: u8, is_brighter: bool) {
        let limit = |channel: u16| {
            if is_brighter { channel.min(light.into()) } else { channel.max(light.into()) }
        };
        for palette in (0..4 * GROUP).filter(|one| which[one / GROUP] >> (one % GROUP) & 1 != 0) {
            for color in PALETTE * palette..PALETTE * (palette + 1) {
                let own = self.words[place(COLORS + SET * set as u32) + color];
                let seen = &mut self.words[place(LIT[set]) + color];
                let channels = [8, 4, 0].map(|shift| limit(own >> shift & 0xF) << shift);
                *seen = *seen & BRIGHT | channels.into_iter().sum::<u16>();
            }
        }
    }

    /// One of the layers of a set.
    pub fn layer(&self, set: usize, layer: usize) -> TileLayer {
        let start = place(LAYERS[layer] + SET * set as u32);
        let tile = |column, row| {
            let at = start + 2 * tile_place(layer, column, row);
            Ok::<_, DataError>(Tile { code: self.words[at], attributes: self.words[at + 1] })
        };
        let layer = TileLayer::new(SIDES[layer], (TILES, TILES), 0, tile);
        layer.expect("there is a tile in every place").with_graphics(GRAPHICS)
    }

    /// How far each line of the second one goes, from one of them.
    pub fn lines(&self, set: usize, from: i32, count: usize) -> Vec<i16> {
        let lines = &self.words[place(LINES[set])..][..LINE_WORDS];
        let line = |at: i32| lines[(from + at).rem_euclid(LINE_WORDS as i32) as usize];
        (0..count as i32).map(|at| line(at).wrapping_sub(STILL) as i16).collect()
    }
}
