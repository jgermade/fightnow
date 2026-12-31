//! The stages: three layers of tiles that follow what is seen of the fight at their own pace, the things in them, and their colors.
//!
//! A step has two parts, because the players and what they throw go between them: [`Stage::move_layers`] and then
//! [`Stage::move_things`].

mod floor;
mod layers;
mod things;

use super::{
    character::{byte, long, word},
    fight::{Random, View},
    picture::Beside,
};
use crate::{
    DataError,
    rom::Memory,
    video::{SCREEN, Tile, TileLayer},
};
use alloc::{vec, vec::Vec};
pub use floor::Floor;
pub use layers::Layer;
pub use things::Thing;
pub(super) use things::{Animation, change_colors};

/// How many stages there are. Some of them are another one with something changed.
pub const STAGES: u8 = 32;
/// The colors of all the palettes: 32 for the sprites, and as many for each layer.
const COLORS: usize = 4 * 32 * 16;
/// The things that there can be at once.
const PLACES: usize = 16;
/// Where the view starts, which is also from where the layers count.
const MIDDLE: i16 = 0x1C0;

/// The way of playing (`$90`). Some of the stages are different with some of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mode {
    /// One player against the computer (0).
    Alone,
    /// The one with 8, where some of the stages have another look.
    Other,
    /// Two players (10).
    #[default]
    Versus,
}

/// How the fight goes, as some of the things mind it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ending {
    /// Nobody has won.
    #[default]
    None,
    /// Somebody has just won, and the picture goes slowly (`$107` and `$11C`).
    Slow,
    /// Somebody has won.
    Over,
}

/// What a stage has to know of the rest of the fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Around {
    /// What is seen.
    pub view: View,
    /// Where the players are, to the side.
    pub players: [i16; 2],
    /// Everything is stopped (`$125`).
    pub is_frozen: bool,
    /// It is one of the steps without a picture of their own (`$134`), in which most of the stage does not move.
    pub is_extra: bool,
    /// The first of two steps in the same picture (`$118`), in which the floor does not move either.
    pub is_unseen: bool,
    /// It cannot be seen yet (`$8C`).
    pub is_hidden: bool,
    /// How the fight goes.
    pub ending: Ending,
}

impl Around {
    fn is_still(&self) -> bool {
        self.is_frozen || self.is_extra
    }
}

/// A stage.
#[derive(Clone, PartialEq, Eq)]
pub struct Stage {
    /// Something else is seen instead of it, so nothing of it is drawn: a [room](crate::training::Room).
    pub(in crate::alpha) is_bare: bool,
    /// Which one it is, of [`STAGES`].
    pub number: u8,
    mode: Mode,
    /// The ones of 8, 16 and 32 pixels.
    pub layers: [Layer; 3],
    /// How the second layer is in perspective.
    pub floor: Floor,
    /// How much the picture shakes (`$123`).
    pub shake: u8,
    /// And how far down it is because of that (`$14E`).
    pub shaken: i16,
    /// What something of it has just made sound.
    pub sound: Option<u16>,
    /// The game goes through them in this order.
    pub things: [Option<Thing>; PLACES],
    /// The free places among them, and what is left in each one of who was there: the fraction of its column. The last one is
    /// the next to be taken.
    free: Vec<(u8, u16)>,
    /// Those of the hardware, as it has them.
    pub colors: Vec<u16>,
    /// The tiles of each layer. The second one can have two different pictures.
    maps: [Vec<TileLayer>; 3],
}

impl Stage {
    /// One as it is when a fight starts. In the first one of a match something else can happen.
    pub fn new(
        program: &Memory,
        number: u8,
        mode: Mode,
        is_first: bool,
        view: &View,
        random: &mut Random,
    ) -> Result<Self, DataError> {
        let mut stage = Self {
            is_bare: false,
            number,
            mode,
            layers: layers::start(program, number, mode, is_first, view, random)?,
            floor: Floor::default(),
            shake: 0,
            shaken: 0,
            sound: None,
            things: Default::default(),
            free: (0..PLACES as u8).map(|place| (place, 0)).collect(),
            colors: vec![0; COLORS],
            maps: read_maps(program, number)?,
        };
        stage.floor.step(number, view.x - MIDDLE, is_first);
        for thing in things::read(program, number)? {
            stage.add(thing);
        }
        for (to, from, count) in PALETTES {
            let offset = u32::from(word(program, from + 2 * u32::from(number))?);
            stage.paint(program, to, from + offset, count)?;
        }
        // The third layer has one less.
        stage.colors[COLORS - 16..].fill(0xFFFF);
        Ok(stage)
    }

    /// The second layer goes to where the view is, with its floor. It is for comparisons.
    pub fn place_floor(&mut self, number: u8, x: i16, y: i16) {
        [self.layers[1].x, self.layers[1].y] = [x, y];
        self.floor.step(number, x - MIDDLE, true);
    }

    /// One that comes after another one that has not been a fight's. Some of what the last one had is still there.
    pub(super) fn after(
        &self,
        program: &Memory,
        number: u8,
        view: &View,
        random: &mut Random,
    ) -> Result<Self, DataError> {
        // The number that it takes when it starts is taken again if it depends on that.
        let mut other = *random;
        let mut stage = Self::new(program, number, Mode::Versus, false, view, &mut other)?;
        stage.floor.keep(&self.floor);
        if !layers::go_on(&mut stage, self, program, view, random)? {
            *random = other;
        }
        Ok(stage)
    }

    fn add(&mut self, mut thing: Thing) {
        if let Some((place, fraction)) = self.free.pop() {
            thing.x |= i32::from(fraction);
            self.things[usize::from(place)] = Some(thing);
        }
    }

    /// Copies some palettes, with all of their brightness (`0x1FD9C`).
    fn paint(
        &mut self,
        program: &Memory,
        to: usize,
        from: u32,
        palettes: usize,
    ) -> Result<(), DataError> {
        let colors = &mut self.colors[16 * to..16 * (to + palettes)];
        for (color, address) in colors.iter_mut().zip((from..).step_by(2)) {
            *color = word(program, address)? | 0xF000;
        }
        Ok(())
    }

    /// The first half of a step: the layers follow the view (`0x17462`).
    pub fn move_layers(
        &mut self,
        program: &Memory,
        around: &Around,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.shaken = 0;
        if self.shake != 0 {
            if !self.shake.is_multiple_of(2) {
                self.shaken = i16::from(self.shake >> 2);
            }
            self.shake -= 1;
        }
        layers::step(self, program, around, random)
    }

    /// The second half: the things of the stage go on (`0x335E0`).
    pub fn move_things(
        &mut self,
        program: &Memory,
        around: &Around,
        random: &mut Random,
    ) -> Result<(), DataError> {
        for place in 0..PLACES {
            let Some(mut thing) = self.things[place].take() else { continue };
            if thing.step(self, program, around, random)? {
                self.things[place] = Some(thing);
            } else {
                self.free.push((place as u8, thing.x as u16));
            }
        }
        Ok(())
    }

    /// All of its things go away.
    pub(super) fn clear(&mut self) {
        self.things = Default::default();
        self.free = (0..PLACES as u8).map(|place| (place, 0)).collect();
    }

    /// The tiles of a layer that can be seen now: 0 for the one of 8 pixels, 1 for that of 16, and 2 for that of 32.
    pub fn map(&self, layer: usize) -> &TileLayer {
        &self.maps[layer][self.layers[layer].map]
    }

    /// The first column of the picture of a layer and the one after the last one, when it is so narrow that a wide view would
    /// show it again.
    pub(super) fn ends(&self, layer: usize) -> Option<[i32; 2]> {
        match (layer, self.number) {
            (0, 0 | 23) => Some([8, 512]),
            (0, 2) => Some([24, 512]),
            (0, 11) => Some([32, 480]),
            (0, 15) => Some([48, 480]),
            (0, 22) => Some([16, 496]),
            _ => None,
        }
    }

    /// If the colors depend on which side is seen, the columns of the picture that a wide view shows of the other one, and its colors.
    pub(super) fn beside(&self, program: &Memory) -> Result<Option<Beside>, DataError> {
        // The layer of the players goes with the view.
        let view = self.layers[1].x;
        for thing in self.things.iter().flatten() {
            let mut colors = self.colors.clone();
            if thing.color_beside(program, &mut colors, self.number)? {
                // The first column that is never seen with the colors of this side.
                let columns = if view < MIDDLE {
                    i32::from(MIDDLE - view) + SCREEN.0 as i32 - 1..i32::MAX
                } else {
                    i32::MIN..i32::from(MIDDLE - view)
                };
                return Ok(Some(Beside { columns, colors }));
            }
        }
        Ok(None)
    }

    /// The order of the layers (`0x18876`), as the hardware takes it.
    pub fn order(&self, program: &Memory) -> Result<[u16; 2], DataError> {
        const ORDERS: u32 = Memory::encrypted(0x1_8876);
        let at = ORDERS + 4 * u32::from(self.number);
        Ok([word(program, at)?, word(program, at + 2)?])
    }

    /// Writes some tiles in a layer (`0x1B978`): `from` has a word that is not used, the rows and the columns minus one,
    /// and the code and the attributes of each tile, column by column.
    fn put_tiles(
        &mut self,
        program: &Memory,
        layer: usize,
        (x, y): (i16, i16),
        from: u32,
    ) -> Result<(), DataError> {
        let side = SIDES[layer];
        // What the hardware has of each one: 64 by 64 tiles.
        let size = 64 * side as i16;
        let across = (x.rem_euclid(size) as usize) / side;
        let y = if layer == 0 { !y } else { y.wrapping_neg() };
        let down = (y.rem_euclid(size) as usize) / side;
        let (rows, columns) = (word(program, from + 2)?, word(program, from + 4)?);
        let mut address = from + 6;
        for column in 0..=usize::from(columns) {
            for row in 0..=usize::from(rows) {
                let tile = Tile {
                    code: word(program, address)?.wrapping_add(FIRST_CODES[layer]),
                    attributes: word(program, address + 2)?,
                };
                address += 4;
                let map = &mut self.maps[layer][self.layers[layer].map];
                // The first layer can be wider than what the hardware has of it.
                for page in 0..map.width() / size as usize {
                    let column = (across + column) % 64 + 64 * page;
                    if let Some(place) = map.tile_mut(column, (down + row) % 64) {
                        *place = tile;
                    }
                }
            }
        }
        Ok(())
    }
}

/// The palettes of a stage: the first one that they go to, the table with an offset for each stage, and how many there are.
/// They are those of its things (`0x1FBE4`), and those of each layer (`0x1FC38`).
const PALETTES: [(usize, u32, usize); 4] =
    [(15, 0x33_83B4, 6), (32, 0x33_C474, 32), (64, 0x34_0954, 32), (96, 0x34_77B4, 31)];

/// Of the tiles of each layer.
const SIDES: [usize; 3] = [8, 16, 32];
/// What is added to their codes.
const FIRST_CODES: [u16; 3] = [0, 0x6C00, 0xB00];
/// Where the graphics of all of them start.
pub(crate) const GRAPHICS: usize = 0x80_0000;

/// A tile of one of the pages of 256 pixels of a layer (`0x18CDC`, `0x18F20` and `0x190D2`), which repeats.
pub(super) fn page_tile(
    program: &Memory,
    layer: usize,
    page: u32,
    [column, row]: [u32; 2],
) -> Result<Tile, DataError> {
    // The attributes come after all the codes, but in the first layer.
    let big = |at: u32, side: u32| {
        let place = column % side * side + row % side;
        let attributes = at + 2 * side * side + place;
        Ok(Tile {
            code: word(program, at + 2 * place)?.wrapping_add(FIRST_CODES[layer]),
            attributes: u16::from(byte(program, attributes)?),
        })
    };
    match layer {
        0 => {
            // Each one has blocks of 4 by 4 tiles.
            let blocks = 0x36_7494 + 0x80 * page;
            let block = word(program, blocks + 2 * (column / 4 % 8 * 8 + row / 4 % 8))?;
            let at = 0x36_A394 + 0x40 * u32::from(block) + 4 * (column % 4 * 4 + row % 4);
            Ok(Tile { code: word(program, at)?, attributes: word(program, at + 2)? })
        }
        1 => big(0x39_1014 + 0x300 * page, 16),
        _ => big(0x3A_C614 + 0xC0 * page, 8),
    }
}

/// Reads the tiles of the layers, which are made of pages (`0x188F6`, `0x18DA4` and `0x18F56`).
fn read_maps(program: &Memory, number: u8) -> Result<[Vec<TileLayer>; 3], DataError> {
    const WIDE: u32 = 0x1_9106;
    const PAGES: [u32; 3] = [0x1_9146, 0x1_9272, 0x1_94A2];
    let entry = 2 * u32::from(number);
    let is_wide = word(program, WIDE + entry)? != 0;
    let pages = |layer: usize| -> Result<u32, DataError> {
        Ok(PAGES[layer] + u32::from(word(program, PAGES[layer] + entry)?))
    };
    let [first, second, third] = [pages(0)?, pages(1)?, pages(2)?];
    let page = |address: u32| byte(program, address).map(u32::from);
    let new = |side, size, tile: &dyn Fn(u32, u32) -> Result<Tile, DataError>| {
        TileLayer::new(side, size, 0, |column, row| tile(column as u32, row as u32))
            .map(|layer| layer.with_graphics(GRAPHICS))
    };
    // The pages go row by row, and everything inside of them column by column.
    let pages_wide = if is_wide { 4 } else { 2 };
    let small = new(8, (32 * pages_wide as usize, 64), &|column, row| {
        let page = page(first + row / 32 * pages_wide + column / 32)?;
        page_tile(program, 0, page, [column, row])
    })?;
    let medium = |start: u32| {
        new(16, (64, 64), &|column, row| {
            let page = page(start + row / 16 * 4 + column / 16)?;
            page_tile(program, 1, page, [column, row])
        })
    };
    let large = new(32, (64, 64), &|column, row| {
        let page = page(third + row / 8 * 8 + column / 8)?;
        page_tile(program, 2, page, [column, row])
    })?;
    // Only one of the stages has two pictures in the second layer.
    let mut mediums = vec![medium(second)?];
    if number == layers::TWO_PICTURES {
        mediums.push(medium(second + 16)?);
    }
    Ok([vec![small], mediums, vec![large]])
}
