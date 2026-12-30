//! What there is around the fights: the title, the choice of the characters, the map and what is said
//! before and after each fight. They are made of the same things: texts and sprites, a layer with the
//! portraits, and another one behind it.

mod cast;
mod ending;
mod map;
mod masters;
mod names;
mod over;
mod pictures;
mod prologue;
mod roll;
mod select;
mod shimmer;
mod staff;
mod story;
mod title;
mod versus;

pub(crate) use ending::Ending;
pub(crate) use map::{Beaten, Map};
pub(crate) use over::{Continue, Decision, Quote};
pub(crate) use select::{Event, Select};
pub(crate) use story::{Best, Story};
pub(crate) use title::Title;
pub(crate) use versus::Versus;

use crate::{
    DataError,
    animation::Pose,
    hud::Board,
    palette::{self, Rgb, SPRITE_PALETTES, decode_color},
    rom::{Program, Table},
    sprite::{Placement, Sprite},
    stage,
    video::{FLIP_X, Object, ObjectLayer, SCREEN, SCREEN_ORIGIN, Tile, TileLayer},
};
use alloc::vec::Vec;

/// Number of the palettes and the layers of the screens with portraits. They go after those of the stages.
const PORTRAITS: u32 = 0x11;
const SUPER_PORTRAITS: u32 = 0x15;
/// Side of the tiles of the layer of the portraits, and how many it has in each direction.
const SIDE: usize = 16;
const TILES: usize = 64;
/// The first code of the tiles of that layer, which is empty.
const EMPTY: u16 = 0x2800;
/// The names of the players in large letters, 16 bytes each (`0x153EC`).
const NAMES: Table = Table(0x1_53EC);

/// Where the third layer usually starts.
const BACK_TOP: i32 = 0x700;
const PORTRAITS_TOP: i32 = 0x300;

/// Fixed places of the object list. They are more than in the fights.
const PLACES: usize = 88;
const SUPER_PLACES: usize = 192;
/// The palette of the shadows of the portraits, their place in the list and their tiles.
const SHADOW: u16 = 0x1F;
const SHADOW_PLACES: [usize; 2] = [14, 16];
/// In *Super Street Fighter II* the shadows have another palette, whose last color is that of what is behind.
const SUPER_SHADOW: u16 = 0xA;
const SUPER_SHADOW_PENS: [usize; 2] = [6, 7];
const BLACK: u16 = 0xF000;
/// What covers the corners of the small portraits, and of the large ones, by character.
const SMALL_CORNERS: Table = Table::only_super(0x3_6CBE);
const PORTRAIT_CORNERS: Table = Table::only_super(0x3_6EBE);
/// Each one has four places.
const CORNER_PLACES: [usize; 2] = [84, 88];
/// The colors of the portraits there, for each set of each character: four palettes (`0x2E338` there). Each player
/// has a place for theirs.
const PORTRAIT_COLORS: Table = Table::only_super(0x2_E372);
const PORTRAIT_PALETTES: usize = 4;
const PORTRAIT_SETS: u32 = 8;
const SECOND_PORTRAIT: usize = 16;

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

/// Something drawn with the tiles of a layer that changes, in *Super Street Fighter II* (`0x4E84` there).
struct Painted {
    frame: u32,
    timer: u16,
}

impl Painted {
    const FRAME: u32 = 8;

    fn new(
        program: &Program,
        frame: u32,
        at: (i16, i16),
        layer: &mut TileLayer,
    ) -> Result<Self, DataError> {
        let tiles = long(program, frame + 4)?;
        let sides = (word(program, tiles)?, word(program, tiles + 2)?);
        let own_attributes = word(program, tiles + 4)? != 0;
        stage::put_tiles(program, layer, 0, at, (tiles + 6, sides, own_attributes))?;
        Ok(Self { frame, timer: word(program, frame)? })
    }

    fn step(
        &mut self,
        program: &Program,
        at: (i16, i16),
        layer: &mut TileLayer,
    ) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            let is_last = word(program, self.frame + 2)? & 0x8000 != 0;
            let next = self.frame + Self::FRAME;
            let next = if is_last { long(program, next)? } else { next };
            *self = Self::new(program, next, at, layer)?;
        }
        Ok(())
    }
}

/// What burns behind M. Bison when he loses in *Super Street Fighter II* (`0x564AC` there), in the first layer.
struct Flames {
    layer: TileLayer,
    painted: Painted,
    at: (i16, i16),
}

impl Flames {
    const FIRST: Table = Table::only_super(0x5_6528);
    /// Where the layer starts.
    const TOP: i32 = 0x100;
    const PALETTE: usize = 31;

    /// Only he has them.
    fn of(program: &Program, character: u8, at: (i16, i16)) -> Result<Option<Self>, DataError> {
        const BISON: u8 = 8;
        const SIDE: usize = 64;
        const NOTHING: Tile = Tile { code: 32, attributes: 0 };
        if !program.is_super() || character != BISON {
            return Ok(None);
        }
        let mut layer = TileLayer::new(8, (SIDE, SIDE), 0, |_, _| Ok(NOTHING))?;
        let painted = Painted::new(program, program.at(Self::FIRST), at, &mut layer)?;
        Ok(Some(Self { layer, painted, at }))
    }

    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.painted.step(program, self.at, &mut self.layer)
    }
}

/// The colors of everything.
#[derive(Clone)]
pub(crate) struct Colors {
    sprites: [[Rgb; 16]; SPRITE_PALETTES],
    portraits: Vec<[Rgb; 16]>,
    back: Vec<[Rgb; 16]>,
    /// Those of the layer of the smallest tiles, which only *Super Street Fighter II* uses.
    front: Vec<[Rgb; 16]>,
}

/// Somebody that a screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shown {
    pub character: u8,
    /// Which of their sets of colors they wear: the usual one is the first, *Champion Edition* has two, and *Super
    /// Street Fighter II* eight.
    pub outfit: u8,
}

impl Shown {
    /// Their portrait: the first table has the usual ones, and the second one those with the other colors.
    fn portrait(self, program: &Program, tables: [Table; 2], index: u32) -> Result<u32, DataError> {
        entry(program, program.at(tables[self.table(program)]), index)
    }

    /// Which of those tables has theirs.
    fn table(self, program: &Program) -> usize {
        usize::from(self.outfit != 0 && program.is_champion())
    }
}

impl Colors {
    fn new(program: &Program, number: u32) -> Result<Self, DataError> {
        Ok(Self {
            sprites: palette::screen(program, number)?,
            portraits: palette::stage_layer(program, number, 1)?,
            back: palette::stage_layer(program, number, 2)?,
            front: if program.is_super() {
                palette::stage_layer(program, number, 0)?
            } else {
                Vec::new()
            },
        })
    }

    /// Those of a screen with portraits.
    fn of_portraits(program: &Program) -> Result<Self, DataError> {
        let mut colors = Self::new(program, portraits(program))?;
        if program.is_super() {
            colors.shade(BLACK);
        }
        Ok(colors)
    }

    /// Where those of a portrait start in *Super Street Fighter II*.
    fn own(program: &Program, shown: Shown) -> u32 {
        let set = PORTRAIT_SETS * u32::from(shown.character) + u32::from(shown.outfit);
        program.at(PORTRAIT_COLORS) + 32 * PORTRAIT_PALETTES as u32 * set
    }

    /// Gives the portrait of a player the colors that it has in *Super Street Fighter II*.
    fn dress(&mut self, program: &Program, player: usize, shown: Shown) -> Result<(), DataError> {
        if !program.is_super() {
            return Ok(());
        }
        let first = Self::own(program, shown);
        let places = self.portraits.iter_mut().skip(SECOND_PORTRAIT * player);
        for (palette, address) in places.take(PORTRAIT_PALETTES).zip((first..).step_by(32)) {
            *palette = palette::read(program, address)?;
        }
        Ok(())
    }

    /// The color of the shadows of the portraits in *Super Street Fighter II*, which is that of what is behind.
    fn shade(&mut self, color: u16) {
        let palette = &mut self.sprites[usize::from(SUPER_SHADOW)];
        SUPER_SHADOW_PENS.iter().for_each(|pen| palette[*pen] = decode_color(color));
    }

    /// Hides a part of the sprites and of the flames of the faces that should not be seen, as from the first flash on.
    fn hide(&mut self) {
        self.sprites[usize::from(SUPER_SHADOW)][0] = decode_color(BLACK);
        self.front[Flames::PALETTE][2] = decode_color(BLACK);
    }
}

/// Which are the palettes and the layers of the screens with portraits.
fn portraits(program: &Program) -> u32 {
    if program.is_super() { SUPER_PORTRAITS } else { PORTRAITS }
}

/// The first code of the tiles of the layer of the portraits.
fn first_code(program: &Program) -> u16 {
    if program.is_super() { 0 } else { EMPTY }
}

/// The layer of the portraits, without them.
fn no_portraits(program: &Program) -> TileLayer {
    let code = first_code(program);
    let empty = |_, _| Ok::<_, core::convert::Infallible>(Tile { code, attributes: 0 });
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
                *tile = Tile { code: first_code(program) + code, attributes };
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
    /// Something else in the place of the portraits, and where its first column and its first line are.
    middle: Option<(&'a TileLayer, (i32, i32))>,
    /// Behind the portraits.
    flames: Option<&'a Flames>,
    /// What is behind, and where its first column and its first line are.
    back: Option<(&'a TileLayer, (i32, i32))>,
    /// The layer of the smallest tiles, and its first line. It goes over the portraits.
    front: Option<(&'a TileLayer, i32)>,
    /// A color that covers what is behind the portraits.
    flash: Option<Rgb>,
    /// How much everything goes down, while it shakes.
    drop: usize,
    /// Out of the screen, the layers are seen as in a mirror.
    is_mirrored: bool,
}

impl<'a> Canvas<'a> {
    fn new(colors: &'a Colors) -> Self {
        Self {
            colors,
            board: if colors.front.is_empty() {
                Board::new(PLACES)
            } else {
                Board::backwards(SUPER_PLACES)
            },
            objects: Vec::new(),
            portraits: None,
            middle: None,
            flames: None,
            back: None,
            front: None,
            flash: None,
            drop: 0,
            is_mirrored: false,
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
        let layer = self.portraits.get_or_insert_with(|| no_portraits(program));
        put_portrait(program, layer, address, (x, y), flipped)
    }

    /// The shadows at both ends of a portrait (`0x1534A` and `0x15392`).
    fn shadows(&mut self, place: usize, (x, y): (u16, u16), width: u16, code: u16) {
        self.board.put(place, (x, y), code, SHADOW | FLIP_X);
        self.board.put(place + 1, (x + width, y), code, SHADOW);
    }

    /// What covers the corners of a portrait in *Super Street Fighter II*, which depends on whose it is (`0x36C1E`
    /// there). Those that look to the right have it the other way round.
    fn corners(
        &mut self,
        program: &Program,
        table: Table,
        place: usize,
        (x, y): (u16, u16),
        character: u8,
        flipped: bool,
    ) -> Result<(), DataError> {
        const EACH: u32 = 8;
        let corners = program.at(table) + 4 * EACH * u32::from(character);
        for corner in 0..4 {
            let part = |corner, at| word(program, corners + EACH * corner + at);
            let (code, attributes) = (part(corner, 4)?, part(corner, 6)?);
            // The other one of its row has the other side.
            let (side, flip) = if flipped { (corner ^ 1, FLIP_X) } else { (corner, 0) };
            let at = (x + part(side, 0)?, y.wrapping_sub(part(corner, 2)?));
            if code != 0 {
                self.board.put(place + corner as usize, at, code, attributes ^ flip);
            }
        }
        Ok(())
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

    /// Where the texts are.
    pub fn board_mut(&mut self) -> &mut Board {
        &mut self.board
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
        let last = SCREEN.0 as i32 - 1;
        for i in 0..width * SCREEN.1 {
            let (x, y) = ((i % width) as i32 - left as i32, i / width);
            // There is room over the screen for this.
            let y = y + SCREEN_ORIGIN.1 - self.drop;
            let line = y as i32;
            let mirrored = if x < 0 { -1 - x } else { x.min(2 * last + 1 - x) };
            let seen = usize::try_from(x).ok().filter(|x| *x < SCREEN.0);
            let sprite = seen.and_then(|x| layer.get(x + SCREEN_ORIGIN.0, y));
            let color = sprite
                .map(|(palette, pen)| self.colors.sprites[usize::from(palette)][usize::from(pen)])
                .or_else(|| {
                    let (front, first) = self.front.filter(|_| seen.is_some())?;
                    let (palette, pen) = front.get(graphics, x, first + line)?;
                    Some(self.colors.front[usize::from(palette)][usize::from(pen)])
                })
                .or_else(|| {
                    let portraits =
                        self.portraits.as_ref().map(|layer| (layer, (0, PORTRAITS_TOP)));
                    let shown =
                        portraits.or(self.middle).filter(|_| seen.is_some() || self.is_mirrored);
                    let (layer, (left, top)) = shown?;
                    let (palette, pen) = layer.get(graphics, left + mirrored, top + line)?;
                    Some(self.colors.portraits[usize::from(palette)][usize::from(pen)])
                })
                .or_else(|| {
                    let flames = self.flames.filter(|_| seen.is_some())?;
                    let (palette, pen) = flames.layer.get(graphics, x, Flames::TOP + line)?;
                    Some(self.colors.front[usize::from(palette)][usize::from(pen)])
                })
                .or(self.flash)
                .or_else(|| {
                    let (back, (left, top)) = self.back?;
                    // The sea goes on at both sides, and the layer does not.
                    let inside = x.clamp(0, last);
                    let column = left + if self.is_mirrored { mirrored } else { inside };
                    let (palette, pen) = back.get(graphics, column, top + line)?;
                    Some(self.colors.back[usize::from(palette)][usize::from(pen)])
                });
            put(i, color.unwrap_or_default());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn only_the_last_boss_of_super_burns() {
        const FIRST: usize = 0x5_6528;
        const TILES: usize = FIRST + 0x100;
        let mut data = vec![0; TILES + 0x100];
        let mut put = |at: usize, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        let long = |address: usize| [(address >> 16) as u16, address as u16];
        // Two frames of one tile, with its attributes, and again.
        let [first, second] = [TILES, TILES + 0x10].map(long);
        put(FIRST, &[2, 0, first[0], first[1], 1, 0x8000, second[0], second[1]]);
        put(FIRST + 16, &long(FIRST));
        put(TILES, &[1, 1, 0x8000, 0x123, 31]);
        put(TILES + 0x10, &[1, 1, 0x8000, 0x456, 31]);
        let program = Program::super_game(data);
        assert!(Flames::of(&program, 9, (8, -9)).unwrap().is_none());
        let mut flames = Flames::of(&program, 8, (8, -9)).unwrap().unwrap();
        let mut codes = Vec::new();
        for _ in 0..4 {
            let tile = *flames.layer.tile_mut(1, 1).unwrap();
            assert_eq!(tile.attributes, 31);
            codes.push(tile.code);
            flames.step(&program).unwrap();
        }
        assert_eq!(codes, [0x123, 0x123, 0x456, 0x123]);
    }
}
