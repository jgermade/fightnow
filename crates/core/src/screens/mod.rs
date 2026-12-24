//! What there is around the fights: the title, the choice of the characters, the map and what is said
//! before and after each fight. They are made of the same things: texts and sprites, a layer with the
//! portraits, and another one behind it.

mod cast;
mod ending;
mod map;
mod masters;
mod over;
mod prologue;
mod select;
mod staff;
mod title;
mod versus;

pub(crate) use ending::Ending;
pub(crate) use map::{Beaten, Map};
pub(crate) use over::{Continue, Decision, Quote};
pub(crate) use select::{Event, Select};
pub(crate) use title::Title;
pub(crate) use versus::Versus;

use crate::{
    DataError,
    animation::Pose,
    hud::Board,
    palette::{self, Rgb, SPRITE_PALETTES},
    rom::{Program, Table},
    sprite::{Placement, Sprite},
    video::{FLIP_X, Object, ObjectLayer, SCREEN, SCREEN_ORIGIN, Tile, TileLayer},
};
use alloc::vec::Vec;

/// Number of the palettes and the layers of the screens with portraits. They go after those of the stages.
const PORTRAITS: u32 = 0x11;
/// Side of the tiles of the layer of the portraits, and how many it has in each direction.
const SIDE: usize = 16;
const TILES: usize = 64;
/// The first code of the tiles of that layer, which is empty.
const EMPTY: u16 = 0x2800;
/// The names of the players in large letters, 16 bytes each (`0x153EC`).
const NAMES: Table = Table(0x1_53EC);

/// Fixed places of the object list. They are more than in the fights.
const PLACES: usize = 88;
/// The palette of the shadows of the portraits, their place in the list and their tiles.
const SHADOW: u16 = 0x1F;
const SHADOW_PLACES: [usize; 2] = [14, 16];

fn word(program: &Program, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

fn long(program: &Program, address: u32) -> Result<u32, DataError> {
    program.u32(address).ok_or(DataError { address })
}

/// Entry of a table of offsets from its own start.
fn entry(program: &Program, table: u32, index: u32) -> Result<u32, DataError> {
    Ok(table + u32::from(word(program, table + 2 * index)?))
}

/// A sprite that moves.
#[derive(Debug, Clone, Copy)]
struct Moving {
    pose: Pose,
    timer: u16,
}

impl Moving {
    fn new(program: &Program, address: u32) -> Result<Self, DataError> {
        let pose = Pose::read(program, address)?;
        Ok(Self { pose, timer: pose.duration })
    }

    /// One of the entries of a table.
    fn of(program: &Program, table: u32, index: u8) -> Result<Self, DataError> {
        Self::new(program, entry(program, table, index.into())?)
    }

    /// `0x276E`.
    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            *self = Self::new(program, self.pose.next(program)?)?;
        }
        Ok(())
    }

    fn draw(&self, program: &Program, at: (i16, i16)) -> Result<Vec<Object>, DataError> {
        let sprite = Sprite::read(program, self.pose.sprite)?;
        Ok(sprite.compose(&self.pose, &Placement::screen(at, (0, 0))))
    }
}

/// The colors of everything.
#[derive(Clone)]
pub(crate) struct Colors {
    sprites: [[Rgb; 16]; SPRITE_PALETTES],
    portraits: Vec<[Rgb; 16]>,
    back: Vec<[Rgb; 16]>,
}

/// Somebody that a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shown {
    pub character: u8,
    /// With the other colors, which only *Champion Edition* has.
    pub other_colors: bool,
}

impl Shown {
    /// Their portrait: the first table has the usual ones, and the second one those with the other colors.
    fn portrait(self, program: &Program, tables: [Table; 2], index: u32) -> Result<u32, DataError> {
        entry(program, program.at(tables[self.table(program)]), index)
    }

    /// Which of those tables has theirs.
    fn table(self, program: &Program) -> usize {
        usize::from(self.other_colors && program.is_champion())
    }
}

impl Colors {
    fn new(program: &Program, number: u32) -> Result<Self, DataError> {
        Ok(Self {
            sprites: palette::screen(program, number)?,
            portraits: palette::stage_layer(program, number, 1)?,
            back: palette::stage_layer(program, number, 2)?,
        })
    }
}

/// The layer of the portraits, without them.
fn no_portraits() -> TileLayer {
    let empty = |_, _| Ok::<_, core::convert::Infallible>(Tile { code: EMPTY, attributes: 0 });
    match TileLayer::new(SIDE, (TILES, TILES), 0, empty) {
        Ok(layer) => layer,
        Err(never) => match never {},
    }
}

/// See [`Canvas::portrait`].
fn put_portrait(
    program: &Program,
    layer: &mut TileLayer,
    address: u32,
    (x, y): (i16, i16),
    flipped: bool,
) -> Result<(), DataError> {
    let (columns, rows) = (word(program, address)?, word(program, address + 2)?);
    let (left, top) = (x.div_euclid(SIDE as i16), (!y & 0x3FF) / SIDE as i16);
    let mut at = address + 6;
    for column in 0..columns {
        for row in 0..rows {
            let (code, attributes) = (word(program, at)?, word(program, at + 2)?);
            at += 4;
            // Nothing goes there.
            if code & 0x8000 != 0 {
                continue;
            }
            let (column, attributes) = if flipped {
                (columns - 1 - column, attributes ^ FLIP_X)
            } else {
                (column, attributes)
            };
            let column = (left + column as i16).rem_euclid(TILES as i16) as usize;
            let row = usize::from(top as u16 + row) % TILES;
            if let Some(tile) = layer.tile_mut(column, row) {
                *tile = Tile { code: EMPTY + code, attributes };
            }
        }
    }
    Ok(())
}

/// A picture that is made again in each frame.
pub(crate) struct Canvas<'a> {
    colors: &'a Colors,
    /// The texts, which go in front of everything.
    board: Board,
    /// From front to back.
    objects: Vec<Object>,
    portraits: Option<TileLayer>,
    /// What is behind, and its first column.
    back: Option<(&'a TileLayer, i32)>,
    /// A color that covers what is behind the portraits.
    flash: Option<Rgb>,
    /// How much everything goes down, while it shakes.
    drop: usize,
}

impl<'a> Canvas<'a> {
    fn new(colors: &'a Colors) -> Self {
        Self {
            colors,
            board: Board::new(PLACES),
            objects: Vec::new(),
            portraits: None,
            back: None,
            flash: None,
            drop: 0,
        }
    }

    /// Draws a portrait, or something made as one, in this position of the screen (`0x4786`). They
    /// look to the left, unless they are `flipped`.
    fn portrait(
        &mut self,
        program: &Program,
        address: u32,
        (x, y): (i16, i16),
        flipped: bool,
    ) -> Result<(), DataError> {
        let layer = self.portraits.get_or_insert_with(no_portraits);
        put_portrait(program, layer, address, (x, y), flipped)
    }

    /// The shadows at both ends of a portrait (`0x1534A` and `0x15392`).
    fn shadows(&mut self, place: usize, (x, y): (u16, u16), width: u16, code: u16) {
        self.board.put(place, (x, y), code, SHADOW | FLIP_X);
        self.board.put(place + 1, (x + width, y), code, SHADOW);
    }

    /// Writes the name of a player from this place of the list (`0x153DA`).
    fn name(
        &mut self,
        program: &Program,
        character: u8,
        mut place: usize,
        at: (u16, u16),
    ) -> Result<(), DataError> {
        let address = program.at(NAMES) + 16 * u32::from(character);
        self.board.codes(program, &mut place, address + 2, at, word(program, address)?).map(|_| ())
    }

    fn sprite(
        &mut self,
        program: &Program,
        moving: &Moving,
        at: (i16, i16),
    ) -> Result<(), DataError> {
        self.objects.extend(moving.draw(program, at)?);
        Ok(())
    }

    /// Everything that is drawn with sprites.
    pub fn list(&self) -> Vec<Object> {
        self.board.objects().chain(self.objects.iter().copied()).collect()
    }

    /// Gives the color of each pixel to this function, with its position in the screen. The columns out
    /// of the screen, as many at each side, are those of a wider view: they only have what is behind.
    pub fn draw(&self, graphics: &[u8], width: usize, mut put: impl FnMut(usize, Rgb)) {
        let layer = ObjectLayer::new(graphics, &self.list());
        let left = (width - SCREEN.0) / 2;
        for i in 0..width * SCREEN.1 {
            let (x, y) = ((i % width) as i32 - left as i32, i / width);
            // There is room over the screen for this.
            let y = y + SCREEN_ORIGIN.1 - self.drop;
            let line = y as i32;
            let seen = usize::try_from(x).ok().filter(|x| *x < SCREEN.0);
            let sprite = seen.and_then(|x| layer.get(x + SCREEN_ORIGIN.0, y));
            let color = sprite
                .map(|(palette, pen)| self.colors.sprites[usize::from(palette)][usize::from(pen)])
                .or_else(|| {
                    let portraits = self.portraits.as_ref().filter(|_| seen.is_some())?;
                    let (palette, pen) = portraits.get(graphics, x, 0x300 + line)?;
                    Some(self.colors.portraits[usize::from(palette)][usize::from(pen)])
                })
                .or(self.flash)
                .or_else(|| {
                    let (back, first) = self.back?;
                    // The sea goes on at both sides, and the layer does not.
                    let column = first + x.clamp(0, SCREEN.0 as i32 - 1);
                    let (palette, pen) = back.get(graphics, column, 0x700 + line)?;
                    Some(self.colors.back[usize::from(palette)][usize::from(pen)])
                });
            put(i, color.unwrap_or_default());
        }
    }
}
