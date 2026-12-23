//! The stage where the original puts the first fight between two players, Blanka's: three
//! layers of tiles, sprites in front of and behind the players, and people that move.
//!
//! Nothing here changes the fight. The stage goes on with it: it has one step for each step
//! of the fight, and it starts again on every round.

use crate::{
    DataError,
    animation::Pose,
    fight::Quake,
    palette::{self, Rgb},
    rom::Program,
    sprite::{Placement, Sprite},
    video::{Object, SCREEN, SCREEN_ORIGIN, Tile, TileLayer, WIDE_SCREEN},
};
use alloc::vec::Vec;

/// Number of the stage in the tables of the ROM.
pub const NUMBER: u32 = 2;

/// For each layer, pointers to the numbers of its pages, by stage.
const PAGES: [u32; 3] = [0x8_A2CA, 0x8_A31A, 0x8_A36A];
/// Pages of the first layer: 8x8 numbers of blocks. Each block is 4x4 tiles.
const SKY_PAGES: u32 = 0xD_6800;
const SKY_BLOCKS: u32 = 0xD_0000;
const SKY_BLOCK_BYTES: u32 = 48;
/// Pages of the other layers: codes and attributes of 16x16 and 8x8 tiles.
const NEAR_PAGES: u32 = 0xE_0000;
const FAR_PAGES: u32 = 0xD_8000;

/// Where the camera and the sky are when the round starts, by stage (`0x83C3A`).
const STARTS: u32 = 0x8_3DDA;
/// The sky moves on its own a quarter of a pixel on each step (`0x83918`), and once before the
/// first one of the fight. In the rounds that follow, it starts after some of them.
const WIND: i32 = 0x4000;
const CALM: u8 = 3;
/// Steps of a round before the props are seen.
const HIDDEN: u8 = 2;

/// Position of the camera in which every line of the second layer is in its place, and how
/// much each line moves more than the one above it, by stage (`0x8485A`).
const LINE_CENTERS: u32 = 0x8_48B0;
const LINE_SLOPES: u32 = 0x8_48D0;
/// Lines of the floor, counted down from the top of the layer (`0x84AE8`). The one in the
/// middle moves with the camera. Those above the floor move like the last of a few more.
const FLOOR: (i32, i32) = (960, 1008);
const FLOOR_MIDDLE: i32 = 984;
const LINES_TO_FAR: i32 = 24;
const LINES_TO_WALL: i32 = 40;
/// Columns of the second layer with floor, by stage: from the first one, up to the last one after
/// going around. The original camera never shows the others. Measured in the pages.
const FLOOR_ENDS: (i32, i32) = (192, 1024 + 64);
/// The tables of the original have this added to each line.
const LINE_ORIGIN: i32 = 0xC0;

/// Lists of the objects of each stage (`0x826A6`).
const OBJECTS: u32 = 0x8_2664;
const OBJECT_BYTES: u32 = 12;
/// Animations of the people, before and after somebody wins (`0xE1EE`).
const PEOPLE: u32 = 0xE20A;
const PEOPLE_CHEERING: u32 = 0xE23C;
const PERSON: u8 = 8;
/// Poses of the other kinds of object: the kind and the table.
const PROPS: [(u8, u32); 3] = [(0, 0x2_4E3A), (1, 0xFAE6), (0x33, 0x1_E0E6)];
/// Set in the last pose of an animation. The address of the next one follows.
const LAST: u16 = 0x8000;

/// Codes in the animations of the people start from here, in the second and third layers.
const NEAR_CODES: u16 = 0x2800;
const FAR_CODES: u16 = 0x400;

fn word(program: &Program, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

fn long(program: &Program, address: u32) -> Result<u32, DataError> {
    program.u32(address).ok_or(DataError { address })
}

/// Entry of a table of offsets from its own start.
fn entry(program: &Program, table: u32, index: u8) -> Result<u32, DataError> {
    Ok(table + u32::from(word(program, table + 2 * u32::from(index))?))
}

/// A sprite that stays in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prop {
    pose: Pose,
    position: (i16, i16),
    /// Moves with the third layer.
    far: bool,
    /// Moves with this line of the second layer, counted from the bottom. Zero for none.
    line: u16,
    in_front: bool,
    /// Near enough to the screen to be drawn.
    near: bool,
}

/// Somebody who watches the fight, made of tiles of a layer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Person {
    index: u8,
    position: (i16, i16),
    far: bool,
    /// Address of the current pose.
    pose: u32,
    /// Steps until the next one.
    timer: u16,
}

/// What a step of the comparison with the original looks at.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct State {
    /// Horizontal position of the sky, with 16 bits of fraction.
    pub sky_x: i32,
    /// Vertical position of the sky.
    pub sky_y: i16,
    /// Position of the third layer.
    pub far: (i16, i16),
    /// Address of the pose of each person, and steps left in it.
    pub people: Vec<(u32, u16)>,
}

/// The stage of a round.
#[derive(Clone)]
pub struct Stage {
    /// From the back to the front.
    layers: [TileLayer; 3],
    palettes: [Vec<[Rgb; 16]>; 3],
    props: Vec<Prop>,
    people: Vec<Person>,
    cheering: bool,
    camera: (i16, i16),
    /// Where the camera is for the lines of the second layer.
    line_camera: i16,
    /// Both with 16 fractional bits.
    sky: (i32, i32),
    /// Height of the camera without the earthquake.
    level: i16,
    /// Steps of the earthquake, and where the sky and the camera were in the last step that it
    /// moved them.
    quake: u8,
    before_quake: (i32, i16),
    /// Steps before the sky starts to move.
    calm: u8,
    /// Steps before the props are seen.
    hidden: u8,
    far: (i16, i16),
    /// The original keeps the lines of the last steps, with the position of the camera of each
    /// one, to use them in turns. If the position is still good it calculates nothing, and the
    /// third layer keeps the distance of the last calculation (`0x84938`).
    turns: [i16; 4],
    turn: usize,
    far_shift: i16,
    line_center: i16,
    line_slope: i16,
}

impl Stage {
    /// The stage at the start of a round.
    pub fn new(program: &Program, first_round: bool) -> Result<Self, DataError> {
        let start = |at| word(program, STARTS + 12 * NUMBER + at).map(|value| value as i16);
        let camera = (start(4)?, start(6)?);
        let mut stage = Self {
            layers: [sky(program)?, near(program)?, far(program)?],
            palettes: [
                palette::stage_layer(program, NUMBER, 0)?,
                palette::stage_layer(program, NUMBER, 1)?,
                palette::stage_layer(program, NUMBER, 2)?,
            ],
            props: Vec::new(),
            people: Vec::new(),
            cheering: false,
            camera,
            line_camera: camera.0,
            sky: (
                (i32::from(start(0)?) << 16) + i32::from(first_round) * WIND,
                i32::from(start(2)?) << 16,
            ),
            level: camera.1,
            quake: 0,
            before_quake: (0, 0),
            calm: if first_round { 0 } else { CALM },
            hidden: HIDDEN,
            far: (start(8)?, start(10)?),
            turns: [0; 4],
            turn: 0,
            far_shift: 0,
            line_center: word(program, LINE_CENTERS + 2 * NUMBER)? as i16,
            line_slope: word(program, LINE_SLOPES + 2 * NUMBER)? as i16,
        };
        stage.read_objects(program)?;
        for i in 0..stage.people.len() {
            let first = entry(program, PEOPLE, stage.people[i].index)?;
            stage.pose(program, i, first)?;
            // The time starts to count after the first step.
            stage.people[i].timer += 1;
        }
        Ok(stage)
    }

    fn read_objects(&mut self, program: &Program) -> Result<(), DataError> {
        let list = long(program, OBJECTS + 4 * NUMBER)?;
        let count = u32::from(word(program, list)?) + 1;
        for at in (list + 2..).step_by(OBJECT_BYTES as usize).take(count as usize) {
            let raw = program.bytes::<12>(at).ok_or(DataError { address: at })?;
            let word = |i: usize| i16::from_be_bytes([raw[i], raw[i + 1]]);
            let (index, kind, position) = (raw[1], raw[2], (word(8), word(10)));
            let far = raw[4] == 4;
            if kind == PERSON {
                self.people.push(Person { index, position, far, pose: 0, timer: 0 });
            } else if let Some((_, table)) = PROPS.iter().find(|(known, _)| *known == kind) {
                let pose = Pose::read(program, entry(program, *table, index)?)?;
                let line = word(6) as u16;
                self.props.push(Prop {
                    pose,
                    position,
                    far,
                    line,
                    in_front: raw[5] == 2,
                    near: true,
                });
            } else {
                return Err(DataError { address: at });
            }
        }
        Ok(())
    }

    /// Goes on, after a step of the fight that left the camera there. `quake` says if there is an
    /// [earthquake](crate::fight::Fight::has_quake). People cheer from the pose of the winner on.
    pub fn step(
        &mut self,
        program: &Program,
        camera: (i16, i16),
        quake: bool,
        cheering: bool,
    ) -> Result<(), DataError> {
        // They are looked for before the camera moves.
        for i in 0..self.props.len() {
            let ((x, _), camera) = self.place(&self.props[i]);
            self.props[i].near = (-0x40..=0x1C0).contains(&(x - camera.0));
        }
        self.camera = camera;
        self.line_camera = camera.0;
        let wind = if self.calm == 0 { WIND } else { 0 };
        self.calm = self.calm.saturating_sub(1);
        self.hidden = self.hidden.saturating_sub(1);
        self.sky.0 = self.sky.0.wrapping_add(wind);
        self.raise_sky(camera.1, quake);
        if self.turns[self.turn] != camera.0 {
            self.turns[self.turn] = camera.0;
            self.far_shift = ((self.line_shift(LINES_TO_FAR) >> 16) - LINE_ORIGIN) as i16;
        }
        self.turn = (self.turn + 1) % self.turns.len();
        self.far = (camera.0 + self.far_shift, camera.1);
        let starts = cheering && !self.cheering;
        self.cheering |= cheering;
        for i in 0..self.people.len() {
            let Person { index, pose, timer, .. } = self.people[i];
            if starts {
                let first = entry(program, PEOPLE_CHEERING, index)?;
                self.pose(program, i, first)?;
            } else if timer > 1 {
                self.people[i].timer -= 1;
            } else {
                let mut next = pose + 8;
                if word(program, pose + 2)? & LAST != 0 {
                    next = long(program, next)?;
                }
                self.pose(program, i, next)?;
            }
        }
        Ok(())
    }

    /// Changes the pose of somebody (`0x4850`). It is not drawn if they are far from the
    /// screen, so they can come in with an older one.
    fn pose(&mut self, program: &Program, index: usize, address: u32) -> Result<(), DataError> {
        let person = &mut self.people[index];
        person.pose = address;
        person.timer = word(program, address)?;
        let camera = if person.far { self.far } else { self.camera };
        let from_edge = |at: i16, camera: i16| at.wrapping_sub(camera).wrapping_add(0x80) as u16;
        if from_edge(person.position.0, camera.0) > 0x280
            || from_edge(person.position.1, camera.1) > 0x200
        {
            return Ok(());
        }
        let (layer, codes) = if person.far {
            (&mut self.layers[2], FAR_CODES)
        } else {
            (&mut self.layers[1], NEAR_CODES)
        };
        // In the layers, y grows downwards.
        let column = person.position.0 as u16 as usize / layer.side();
        let row = usize::from(!(person.position.1 as u16)) % layer.height() / layer.side();
        let mut at = long(program, address + 4)?;
        let (columns, rows) = (word(program, at)?, word(program, at + 2)?);
        let own_attributes = word(program, at + 4)? != 0;
        at += 6;
        for x in 0..usize::from(columns) {
            for y in 0..usize::from(rows) {
                let code = word(program, at)?;
                let attributes = if own_attributes { Some(word(program, at + 2)?) } else { None };
                at += if own_attributes { 4 } else { 2 };
                let Some(tile) = layer.tile_mut(column + x, row + y) else { continue };
                if code < 0x8000 {
                    tile.code = code + codes;
                    tile.attributes = attributes.unwrap_or(tile.attributes);
                }
            }
        }
        Ok(())
    }

    /// Position of a line some lines above the middle of the floor, with 16 bits of fraction.
    fn line_shift(&self, lines: i32) -> i32 {
        let distance = i32::from(self.line_center - self.line_camera);
        (LINE_ORIGIN << 16) + lines * distance * i32::from(self.line_slope)
    }

    /// How much a line of the second layer is moved.
    fn line(&self, line: i32) -> i32 {
        let lines =
            if line < FLOOR.0 { LINES_TO_WALL } else { FLOOR_MIDDLE - line.min(FLOOR.1 - 1) };
        (self.line_shift(lines) >> 16) - LINE_ORIGIN
    }

    /// Sprites of the stage, in drawing order: those in front of the players or those behind.
    pub fn objects(&self, program: &Program, in_front: bool) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for prop in self.props.iter().filter(|prop| prop.in_front == in_front && prop.near) {
            self.draw_prop(program, prop, false, &mut objects)?;
        }
        Ok(objects)
    }

    /// The same for a wide view, with those that the original does not draw because they are out
    /// of its screen.
    pub fn wide_objects(
        &self,
        program: &Program,
        in_front: bool,
    ) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for prop in self.props.iter().filter(|prop| prop.in_front == in_front) {
            self.draw_prop(program, prop, true, &mut objects)?;
        }
        Ok(objects)
    }

    fn draw_prop(
        &self,
        program: &Program,
        prop: &Prop,
        wide: bool,
        list: &mut Vec<Object>,
    ) -> Result<(), DataError> {
        if self.hidden == 0 {
            let (at, camera) = self.place(prop);
            let sprite = Sprite::read(program, prop.pose.sprite)?;
            list.extend(
                sprite.compose(&prop.pose, &Placement { wide, ..Placement::screen(at, camera) }),
            );
        }
        Ok(())
    }

    /// Column of the original screen where a wide view starts, which is negative. The original
    /// screen is in the middle, except near the ends of the stage: there the view stops where
    /// the floor ends.
    pub fn wide_left(&self) -> i32 {
        let camera = i32::from(self.camera.0);
        let ends = [FLOOR.0, FLOOR.1 - 1].map(|line| self.line(line));
        let first = FLOOR_ENDS.0 - camera - ends[0].min(ends[1]);
        let last = FLOOR_ENDS.1 - camera - ends[0].max(ends[1]);
        let (extra, wide) = ((WIDE_SCREEN.0 - SCREEN.0) as i32, WIDE_SCREEN.0 as i32);
        (-extra / 2).min(last - wide).max(first)
    }

    /// The sky goes up half as much as the camera (`0x83932`). An earthquake (`0x1DB56`) moves the
    /// camera in one of every two steps, and then puts back what it moved. When it starts and
    /// when it ends it does so without need, and the sky loses its fraction.
    fn raise_sky(&mut self, camera_y: i16, quake: bool) {
        self.quake = if quake { self.quake + 1 } else { 0 };
        let last = Quake::STEPS + 1;
        let raised = self.quake > 2 && self.quake < last && self.quake % 2 == 1;
        if self.quake == 1 || raised {
            self.before_quake = (self.sky.1 >> 16, self.level);
        }
        if raised {
            return;
        }
        if self.quake == 2 || self.quake == last {
            self.sky.1 = self.before_quake.0 << 16 | self.sky.1 & 0xFFFF;
            self.level = self.before_quake.1;
        }
        self.sky.1 += i32::from(camera_y - self.level) << 15;
        self.level = camera_y;
    }

    /// Position of something in the stage, and that of the camera for its layer.
    fn place(&self, prop: &Prop) -> ((i16, i16), (i16, i16)) {
        let (mut x, y) = prop.position;
        if prop.line != 0 {
            x -= self.line(1023 - i32::from(prop.line)) as i16;
        }
        ((x, y), if prop.far { self.far } else { self.camera })
    }

    /// Color of a pixel of the screen, without the sprites. `None` where nothing is drawn. The
    /// columns out of the screen are those of a wider view.
    pub fn pixel(&self, graphics: &[u8], x: i32, y: usize) -> Option<Rgb> {
        let (column, row) = (x, (y + SCREEN_ORIGIN.1) as i32);
        let [sky, near, far] = &self.layers;
        let at = |layer: usize, (palette, pen): (u8, u8)| {
            self.palettes[layer][usize::from(palette)][usize::from(pen)]
        };
        // Heights are measured from different places in each layer (`0x1736`).
        let far_row = 0x700 - i32::from(self.far.1) + row;
        if let Some(found) = far.get(graphics, i32::from(self.far.0) + column, far_row) {
            return Some(at(2, found));
        }
        let line = 0x300 - i32::from(self.camera.1) + row;
        let near_column = i32::from(self.camera.0) + self.line(line) + column;
        if let Some(found) = near.get(graphics, near_column, line) {
            return Some(at(1, found));
        }
        let sky_row = 0x100 - (self.sky.1 >> 16) + row;
        sky.get(graphics, (self.sky.0 >> 16) + column, sky_row).map(|found| at(0, found))
    }

    /// Shows the people and the lines of the floor as the original does, with a different delay
    /// from the rest: the people as in `people`, and the lines as one step before `lines`. It
    /// is only seen in slow motion, and only the comparison with the original needs it.
    pub fn show_later(&mut self, people: &Self, lines: &Self) {
        self.layers.clone_from(&people.layers);
        self.line_camera = lines.turns[(lines.turn + 2) % 4];
    }

    /// See [`State`].
    pub fn state(&self) -> State {
        State {
            sky_x: self.sky.0,
            sky_y: (self.sky.1 >> 16) as i16,
            far: self.far,
            people: self.people.iter().map(|person| (person.pose, person.timer)).collect(),
        }
    }
}

/// Number of a page of a layer. Each one has two rows of four.
fn page(program: &Program, layer: usize, index: usize) -> Result<u32, DataError> {
    let list = long(program, PAGES[layer] + 4 * NUMBER)?;
    word(program, list + 2 * index as u32).map(u32::from)
}

/// The first layer (`0x84236`).
fn sky(program: &Program) -> Result<TileLayer, DataError> {
    TileLayer::new(8, (128, 64), 0, |column, row| {
        let page = page(program, 0, row / 32 * 4 + column / 32)?;
        let block = (column % 32 / 4 * 8 + row % 32 / 4) as u32;
        let block = u32::from(word(program, SKY_PAGES + 0x80 * page + 2 * block)?);
        let tile = (column % 4 * 4 + row % 4) as u32;
        let address = SKY_BLOCKS + SKY_BLOCK_BYTES * block + 3 * tile;
        let raw = program.bytes::<3>(address).ok_or(DataError { address })?;
        Ok(Tile { code: u16::from_be_bytes([raw[0], raw[1]]), attributes: raw[2].into() })
    })
}

/// The second layer (`0x83ECC`), whose pages are in its lower half.
fn near(program: &Program) -> Result<TileLayer, DataError> {
    TileLayer::new(16, (64, 32), 0x200, |column, row| {
        let page = page(program, 1, row / 16 * 4 + column / 16)?;
        let tile = (column % 16 * 16 + row % 16) as u32;
        let address = NEAR_PAGES + 0x400 * page + 4 * tile;
        Ok(Tile { code: word(program, address)?, attributes: word(program, address + 2)? })
    })
}

/// The third layer (`0x83F10`). Only its second row of pages can be seen.
fn far(program: &Program) -> Result<TileLayer, DataError> {
    TileLayer::new(32, (32, 8), 0x700, |column, row| {
        let page = page(program, 2, 4 + column / 8)?;
        let tile = (column % 8 * 8 + row) as u32;
        let address = FAR_PAGES + 0x100 * page + 4 * tile;
        Ok(Tile { code: word(program, address)?, attributes: word(program, address + 2)? })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Somebody of the second layer, and a post on the line 100 of the floor.
    fn program() -> Program {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(STARTS + 12 * NUMBER, &[0x100, 0, 0x1C0, 0, 0x1C0, 0]);
        put(LINE_CENTERS + 2 * NUMBER, &[0x1C0]);
        put(LINE_SLOPES + 2 * NUMBER, &[0x100]);
        put(OBJECTS + 4 * NUMBER, &[0, 0x4000]);
        put(0x4000, &[1]);
        put(0x4002, &[0x0800, 0x0800, 0, 0, 0x200, 0x80]);
        put(0x400E, &[0x0803, 0x3300, 0x0002, 100, 0x1F0, 0]);
        // Two poses that repeat, of 1x1 tiles, and one to cheer.
        put(PEOPLE, &[0x100]);
        put(PEOPLE + 0x100, &[2, 0, 0, 0x5000, 1, LAST, 0, 0x5010, 0, PEOPLE as u16 + 0x100]);
        put(PEOPLE_CHEERING, &[0x200]);
        put(PEOPLE_CHEERING + 0x200, &[9, LAST, 0, 0x5000]);
        put(0x5000, &[1, 1, 0, 5]);
        put(0x5010, &[1, 1, 1, 6, 3]);
        // The post: a sprite with a single tile.
        put(0x1_E0E6 + 6, &[0x100]);
        put(0x1_E1E6, &[0xFFFF, LAST, 0, 0x5020]);
        put(0x5020, &[1, 0, 0, 0, 0, 0x123]);
        put(0x7_F622, &[0, 0x6000]);
        Program::new(data)
    }

    fn person(stage: &mut Stage) -> Tile {
        *stage.layers[1].tile_mut(0x20, (0x37F - 0x200) / 16).unwrap()
    }

    #[test]
    fn people_move_and_then_cheer() {
        let program = program();
        let mut stage = Stage::new(&program, true).unwrap();
        let mut codes = Vec::new();
        for _ in 0..6 {
            codes.push((person(&mut stage).code - NEAR_CODES, stage.state().people[0].1));
            stage.step(&program, (0x1C0, 0), false, false).unwrap();
        }
        assert_eq!(codes, [(5, 3), (5, 2), (5, 1), (6, 1), (5, 2), (5, 1)]);
        assert_eq!(person(&mut stage).attributes, 3);
        stage.step(&program, (0x1C0, 0), false, true).unwrap();
        assert_eq!(stage.state().people, [(PEOPLE_CHEERING + 0x200, 9)]);
        stage.step(&program, (0x1C0, 0), false, false).unwrap();
        assert_eq!(stage.state().people[0].1, 8, "they do not stop");
    }

    #[test]
    fn people_far_from_the_screen_are_not_drawn() {
        let program = program();
        let mut stage = Stage::new(&program, true).unwrap();
        for _ in 0..3 {
            stage.step(&program, (0x300, 0), false, false).unwrap();
        }
        assert_eq!((stage.state().people[0].1, person(&mut stage).code), (1, NEAR_CODES + 5));
    }

    #[test]
    fn each_part_moves_at_its_own_pace() {
        let program = program();
        let mut stage = Stage::new(&program, true).unwrap();
        let post = |stage: &Stage| stage.objects(&program, true).unwrap()[0].x;
        // It is not seen at once.
        for _ in 0..2 {
            assert!(stage.objects(&program, true).unwrap().is_empty());
            stage.step(&program, (0x1C0, 0), false, false).unwrap();
        }
        assert!(stage.objects(&program, false).unwrap().is_empty());
        assert_eq!((stage.state().sky_x, post(&stage)), (0x100_C000, 0x1F0 - 0x1C0 + 0x40));
        // 64 pixels to the left. A line moves 1/256 more than the next one: the middle does
        // not, the third layer is 24 lines above it, and the post 61.
        stage.step(&program, (0x180, 13), false, false).unwrap();
        assert_eq!((stage.line(FLOOR_MIDDLE), stage.line(FLOOR_MIDDLE - 8)), (0, 2));
        assert_eq!((stage.line(FLOOR_MIDDLE + 8), stage.line(0)), (-2, 10));
        let state = stage.state();
        assert_eq!((state.far, state.sky_y), ((0x180 + 6, 13), 6));
        assert_eq!(post(&stage), 0x1F0 - 0x180 + 0x40 - 10);
        // When the camera comes back from far, it appears one step later.
        for (camera, seen) in [(0x260, 0), (0x1C0, 0), (0x1C0, 1)] {
            stage.step(&program, (camera, 0), false, false).unwrap();
            assert_eq!(stage.objects(&program, true).unwrap().len(), seen);
        }
    }

    #[test]
    fn the_sky_loses_its_fraction_when_the_ground_shakes() {
        let program = program();
        let mut stage = Stage::new(&program, true).unwrap();
        let mut step = |height, quake| {
            stage.step(&program, (0x1C0, height), quake, false).unwrap();
            stage.state().sky_y
        };
        // Half a pixel, and another one when the earthquake starts. The camera goes back.
        assert_eq!([step(1, false), step(2, true), step(2, true)], [0, 1, 0]);
        for _ in 0..31 {
            assert_eq!([step(5, true), step(2, true)], [0, 0]);
        }
        assert_eq!([step(2, true), step(2, false), step(4, false)], [0, 0, 1]);
    }

    #[test]
    fn the_sky_waits_in_the_next_rounds() {
        let program = program();
        let mut stage = Stage::new(&program, false).unwrap();
        let mut sky = Vec::new();
        for _ in 0..5 {
            stage.step(&program, (0x1C0, 0), false, false).unwrap();
            sky.push(stage.state().sky_x - 0x100_0000);
        }
        assert_eq!(sky, [0, 0, 0, WIND, 2 * WIND]);
    }
}
