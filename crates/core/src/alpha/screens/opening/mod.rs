//! What is seen before the title (`0x4C9A`): scenes of the characters that follow the music, or only the title that gets to its place, in one
//! of three ways.

mod board;
mod chains;
mod letters;
mod scenes;
mod thing;

use crate::{
    DataError,
    alpha::{
        AlphaSet,
        fight::Random,
        picture::{Frame, Picture, Seen},
        screens::{ending::Middle, title::text},
        sound::orders,
        stage::Stage,
    },
    rom::Memory,
    smooth::Canvas,
    sound::second::Order,
    video::{Object, SCREEN, TileLayer},
};
use alloc::{vec, vec::Vec};
use board::{BLACK, Board};
use thing::Pool;

/// What is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tale {
    /// All the scenes, and the title at the end, whose parts appear one by one.
    Whole,
    /// Only the title, whose parts go from an edge to another one until they stop.
    Paths,
    /// The same, but its parts come in columns.
    Columns,
}

/// The scenes. The ones that use the second set go on at the same time as the others.
mod scene {
    pub const BANDS: u8 = 0;
    pub const LINES: u8 = 1;
    pub const FIGURES: u8 = 2;
    pub const SIGNS: u8 = 3;
    pub const FIRE: u8 = 4;
    pub const CHAINS: u8 = 5;
    pub const RIVALS: u8 = 6;
    pub const NAME: u8 = 7;
    pub const TITLE: u8 = 8;
}

/// How far a scene is, and how its set is seen.
#[derive(Clone, Default)]
struct Side {
    scene: u8,
    arg: u8,
    /// It has got ready, and what it does then.
    is_ready: bool,
    step: u8,
    /// Numbers that each one counts in its own way.
    counts: [u8; 4],
    /// Where the layers are, with 16 bits of fraction, and how much farther they are seen.
    places: [[i32; 2]; 3],
    more: [[i16; 2]; 3],
    /// How they go down: the speed, and what is added to it.
    falls: [[i16; 2]; 3],
    /// Which one is over which one.
    order: [u16; 2],
    /// Where its colors are, as the register says it.
    colors: u16,
    /// Steps until the last palette changes, and which one comes then.
    cycle: [u8; 2],
    /// Which palettes change with the light, how much light there is, and its speed.
    lit: [u32; 4],
    light: u16,
    light_speed: i16,
}

/// What the scenes and the things in them share.
struct World {
    board: Board,
    sides: [Side; 2],
    /// Which set is seen.
    seen: usize,
    /// Where the layers that are seen are.
    origins: [[i16; 2]; 3],
    /// What the scenes and the things tell each other, for each set (`$14` and `$10`).
    signals: [[u8; 4]; 2],
    /// Who is in the scene (`$DC`).
    who: [u8; 2],
    /// Where the music is (`$B`).
    beat: u8,
    /// Pictures since the machine started (`$81`).
    clock: u8,
    random: Random,
    stage: Option<Stage>,
    says: Vec<Order>,
    /// Since when what the title has under it is there, in steps.
    asks: Option<u8>,
    is_over: bool,
}

/// The first things that nobody can see before all of it.
pub struct Opening {
    tale: Tale,
    world: World,
    pools: [Pool; 2],
    /// Which scene comes now, and how many pictures and steps there have been.
    entry: u32,
    pictures: u16,
    steps: u16,
    /// Pictures that the machine still needs for what it is getting ready.
    busy: u8,
}

impl Opening {
    /// Nothing of it is seen until a scene gets ready.
    pub fn new(tale: Tale, random: Random) -> Self {
        let side = Side { colors: BLACK, ..Side::default() };
        Self {
            tale,
            world: World {
                board: Board::new(),
                sides: [side.clone(), side],
                seen: 0,
                origins: [[0; 2]; 3],
                signals: [[0; 4]; 2],
                who: [0; 2],
                beat: 0,
                clock: 0,
                random,
                stage: None,
                says: vec![orders::STOP_ALL],
                asks: None,
                is_over: false,
            },
            pools: [Pool::new(32), Pool::new(16)],
            entry: 0,
            pictures: 0,
            steps: 0,
            busy: 0,
        }
    }

    /// Whether the title has already been seen for a while.
    pub fn is_over(&self) -> bool {
        self.world.is_over
    }

    /// The scene, the step of all of it, and where the music is, to compare them.
    pub fn progress(&self) -> (u16, u8) {
        (self.steps, self.world.beat)
    }

    /// The number that says what is random.
    pub fn random(&self) -> Random {
        self.world.random
    }

    /// What the machine has from before.
    pub fn set_luck(&mut self, random: Random, clock: u8) {
        (self.world.random, self.world.clock) = (random, clock);
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.world.says)
    }

    /// Goes on for a picture. The original does nothing in some of them, while it gets a scene ready, but the music goes on.
    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.pictures = self.pictures.saturating_add(1);
        self.world.clock = self.world.clock.wrapping_add(1);
        if self.busy != 0 {
            self.busy -= 1;
            return Ok(());
        }
        self.steps = self.steps.saturating_add(1);
        // Without the scenes there is no music.
        if self.tale == Tale::Whole {
            self.world.beat = beat(self.pictures);
        }
        // The game does it in every step.
        self.world.random.roll();
        self.choose(program)?;
        let last = if self.tale == Tale::Whole { 2 } else { 1 };
        for set in 0..last {
            self.busy += scenes::step(&mut self.world, &mut self.pools[set], program, set)?;
        }
        self.world.asks = self.world.asks.map(|steps| steps.wrapping_add(1));
        let side = &self.world.sides[self.world.seen];
        self.world.origins = side.places.map(|place| place.map(|at| (at >> 16) as i16));
        for (set, pool) in self.pools.iter_mut().enumerate() {
            pool.step(program, &mut self.world, set)?;
        }
        Ok(())
    }

    /// The scenes that come now (`0x4D98` and `0x5062`).
    fn choose(&mut self, program: &Memory) -> Result<(), DataError> {
        const ENTRIES: u32 = Memory::encrypted(0x4DFE);
        const ENTRY: u32 = 12;
        const MUSIC: u16 = 1;
        /// The step where the music starts.
        const STARTS: u16 = 0x1F;
        let world = &mut self.world;
        if self.tale != Tale::Whole {
            if self.steps == 1 {
                let arg = if self.tale == Tale::Paths { 1 } else { 2 };
                world.sides[0].start(scene::TITLE, arg);
            }
            return Ok(());
        }
        let address = ENTRIES + ENTRY * self.entry;
        // Each number of a scene has a word, which is negative if there is not a new one.
        let [beat, seen, none, scene, _, arg, one, other, no_other, second, _, second_arg] =
            program.bytes(address).ok_or(DataError { address })?;
        if beat <= world.beat {
            self.entry += 1;
            world.seen = usize::from(seen / 2);
            if none == 0 {
                // They are counted by two, but for the names.
                let scene = scene / 2;
                let arg = if scene == scene::NAME { arg } else { arg / 2 };
                world.sides[0].start(scene, arg);
                world.who = [one, other];
            }
            if no_other == 0 {
                world.sides[1].start(second / 2, second_arg / 2);
            }
        }
        if self.steps == STARTS {
            world.says.extend([orders::STOP_MUSIC, orders::track(MUSIC)]);
        }
        Ok(())
    }

    /// The objects that draw it, from back to front.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        const ROWS: [(usize, u8); 6] = [(1, 1), (0, 3), (0, 2), (0, 1), (1, 0), (0, 0)];
        let mut objects = Vec::new();
        for (set, row) in ROWS {
            objects.extend(self.pools[set].list(program, &self.world, row)?);
        }
        if let Some(steps) = self.world.asks {
            /// It asks for the start in half of them.
            const BLINKS: u8 = 0x10;
            let asks = (steps & BLINKS == 0).then_some(0x11);
            for number in asks.into_iter().chain([0x63, 0x62]) {
                objects.extend(text(program, number)?);
            }
        }
        Ok(objects)
    }

    /// The colors that are seen.
    pub fn colors(&self) -> &[u16] {
        self.world.board.colors(self.world.sides[self.world.seen].colors)
    }

    /// Which layer is over which one.
    pub fn order(&self) -> [u16; 2] {
        self.world.sides[self.world.seen].order
    }

    /// The tiles of the layers that are seen.
    pub fn layers(&self) -> [TileLayer; 3] {
        core::array::from_fn(|layer| self.world.board.layer(self.world.seen, layer))
    }

    /// How they are seen.
    pub fn seen<'a>(
        &self,
        program: &Memory,
        layers: &'a [TileLayer; 3],
    ) -> Result<[Seen<'a>; 3], DataError> {
        /// How far down the hardware has each layer when it is at the start.
        const HEIGHTS: [i32; 3] = [0x100, 0x300, 0x700];
        const TOP: i32 = 16;
        /// The line of the floor of a stage that is at the top then.
        const HIGHEST: i32 = 0x3D8;
        let side = &self.world.sides[self.world.seen];
        let place = |layer: usize| {
            let at = |way: usize| {
                let place = (side.places[layer][way] >> 16) as i16;
                // Each layer goes round.
                const FIRST: i32 = 0x1FF;
                i32::from(place.wrapping_add(side.more[layer][way])) & (((FIRST + 1) << layer) - 1)
            };
            (at(0), HEIGHTS[layer] - at(1) + TOP)
        };
        let stage = self.world.stage.as_ref().filter(|_| self.world.seen == 0);
        let lines = match stage {
            Some(stage) => {
                let row = |line| HIGHEST - ((place(1).1 + line) & 0x3FF);
                let shift = |line| stage.floor.shift(program, row(line));
                (0..SCREEN.1 as i32).map(shift).collect::<Result<_, _>>()?
            }
            None => self.world.board.lines(self.world.seen, place(1).1, SCREEN.1),
        };
        let mut lines = Some(lines);
        Ok(core::array::from_fn(|layer| {
            let (x, y) = place(layer);
            let shifts = if layer == 1 { lines.take() } else { None };
            Seen { map: &layers[layer], x, y, shifts: shifts.unwrap_or_default(), ends: None }
        }))
    }

    /// The picture. The title is on a plain color, but there is nothing at the sides of the scenes, so they are in the middle of a wide view.
    pub(crate) fn paint(
        &self,
        set: &AlphaSet,
        frame: Frame,
        canvas: &mut impl Canvas,
    ) -> Result<(), DataError> {
        let program = &set.program;
        let layers = self.layers();
        let picture = Picture {
            layers: self.seen(program, &layers)?,
            order: self.order(),
            objects: &self.list(program)?,
            colors: self.colors(),
            room: None,
            beside: None,
        };
        if frame.width == SCREEN.0 || self.world.sides[self.world.seen].scene == scene::TITLE {
            picture.paint(&set.graphics, frame, &[], canvas);
            return Ok(());
        }
        let canvas = &mut Middle::new(canvas, frame.width);
        picture.paint(&set.graphics, Frame { width: SCREEN.0, left: 0, ..frame }, &[], canvas);
        Ok(())
    }
}

/// Where the music is in a picture, as its program says it to the game: in pictures, since the first step.
fn beat(picture: u16) -> u8 {
    const BEATS: [u16; 59] = [
        41, 110, 130, 151, 192, 213, 233, 261, 275, 303, 344, 372, 385, 413, 454, 481, 495, 522,
        564, 591, 599, 605, 612, 619, 633, 640, 647, 653, 661, 702, 730, 784, 798, 812, 839, 853,
        880, 908, 922, 963, 977, 1004, 1032, 1060, 1073, 1101, 1114, 1142, 1225, 1231, 1238, 1252,
        1334, 1341, 1349, 1362, 1418, 1438, 1459,
    ];
    /// The music is over.
    const END: u16 = 1639;
    if picture < END { BEATS.partition_point(|at| *at < picture) as u8 } else { 0 }
}

impl Side {
    fn start(&mut self, scene: u8, arg: u8) {
        (self.scene, self.arg) = (scene, arg);
        (self.is_ready, self.step, self.counts) = (false, 0, [0; 4]);
    }

    /// The high words of where the layers are.
    fn put(&mut self, places: [[i16; 2]; 3]) {
        self.places = places.map(|place| place.map(|at| i32::from(at) << 16));
        self.more = [[0; 2]; 3];
    }
}
