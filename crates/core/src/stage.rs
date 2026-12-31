//! The stages. Each one has three layers of tiles, sprites in front of and behind the players, and
//! people that move.
//!
//! Nothing here changes the fight. The stage goes on with it: it has one step for each step
//! of the fight, and it starts again on every round.

use crate::{
    DataError,
    animation::Pose,
    fight::{BrokenBarrels, Droplet, DrumPose, Fighter, Performer, Quake, Seen, Shown, Water},
    palette::{self, Rgb},
    rom::{Program, Table},
    sprite::{Drawn, Placement, Sprite},
    video::{Object, SCREEN, SCREEN_ORIGIN, Tile, TileLayer, WIDE_SCREEN},
};
use alloc::vec::Vec;

/// Numbers of the stages in the tables of the ROM.
pub const RYU: u32 = 0;
/// See [`RYU`].
pub const HONDA: u32 = 1;
/// See [`RYU`].
pub const BLANKA: u32 = 2;
/// See [`BLANKA`].
pub const GUILE: u32 = 3;
/// See [`BLANKA`].
pub const KEN: u32 = 4;
/// See [`BLANKA`].
pub const CHUN_LI: u32 = 5;
/// See [`BLANKA`].
pub const ZANGIEF: u32 = 6;
/// See [`BLANKA`].
pub const DHALSIM: u32 = 7;
/// See [`BLANKA`].
pub const BISON: u32 = 8;
/// See [`BLANKA`].
pub const SAGAT: u32 = 9;
/// The bonus stage of the car.
pub const CAR: u32 = 12;
/// The one of the barrels that fall.
pub const BARRELS: u32 = 13;
/// The one of the drums in flames.
pub const DRUMS: u32 = 14;
/// See [`BLANKA`].
pub const BALROG: u32 = 10;
/// See [`BLANKA`].
pub const VEGA: u32 = 11;

/// Those of the new characters of *Super Street Fighter II*.
pub const CAMMY: u32 = 16;
/// See [`CAMMY`].
pub const HAWK: u32 = 17;
/// See [`CAMMY`].
pub const FEI_LONG: u32 = 18;
/// See [`CAMMY`].
pub const DEE_JAY: u32 = 19;

/// Our number for a stage of *Super Street Fighter II*, where those of the four new characters go before the bonus ones.
pub fn from_super(number: u32) -> u32 {
    match number {
        12..=15 => number + 4,
        16..=18 => number - 4,
        _ => number,
    }
}

/// And the other way around, to look for what the program has for a stage.
pub(crate) fn number_in(program: &Program, stage: u32) -> u32 {
    match stage {
        _ if !program.is_super() => stage,
        12..=14 => stage + 4,
        CAMMY..=DEE_JAY => stage - 4,
        _ => stage,
    }
}

/// For each layer, pointers to the numbers of its pages, by stage.
const PAGES: [Table; 3] = [Table(0x8_A2CA), Table(0x8_A31A), Table(0x8_A36A)];
/// Pages of the first layer: 8x8 numbers of blocks. Each block is 4x4 tiles.
const SKY_PAGES: Table = Table(0xD_6800);
const SKY_BLOCKS: Table = Table(0xD_0000);
const SKY_BLOCK_BYTES: u32 = 48;
/// Pages of the other layers: codes and attributes of 16x16 and 8x8 tiles.
const NEAR_PAGES: Table = Table(0xE_0000);
const FAR_PAGES: Table = Table(0xD_8000);

/// Where the camera and the sky are when the round starts, by stage (`0x83C3A`).
const STARTS: Table = Table(0x8_3DDA);
/// Pixels that the camera moves in one step, at most.
const CAMERA_SPEED: u16 = 6;
/// The sky moves on its own a quarter of a pixel on each step (`0x83918`), and once before the
/// first one of the fight. In the rounds that follow, it starts after some of them.
const WIND: i32 = 0x4000;
const CALM: u8 = 3;
/// Where the sky of Ryu goes on from.
const RISEN: i32 = 0x100;
/// Before this column there is nothing in it. The original never gets there, and a wide view has a
/// reflection of the rest.
const SKY_START: i32 = 0x60;
/// Steps of a round before the props are seen.
const HIDDEN: u8 = 2;

/// Position of the camera in which every line of the second layer is in its place, and how
/// much each line moves more than the one above it, by stage (`0x8485A`).
const LINE_CENTERS: Table = Table(0x8_48B0);
const LINE_SLOPES: Table = Table(0x8_48D0);
/// Lines of the floor, counted down from the top of the layer (`0x84AE8`). The one in the
/// middle moves with the camera. Those above the floor move like the last of a few more.
const FLOOR_MIDDLE: i32 = 984;
const FLOOR_END: i32 = 1008;
/// Some line of the wall in every stage, counted up.
const WALL: i32 = 90;
/// Some line of the step in that of Vega.
const STEP: i32 = 20;
/// The tables of the original have this added to each line.
const LINE_ORIGIN: i32 = 0xC0;

/// Lists of the objects of each stage (`0x826A6`).
pub(crate) const OBJECTS: Table = Table(0x8_2664);
const OBJECT_BYTES: u32 = 12;
/// Animations of the people, before and after somebody wins (`0xE1EE`).
const PEOPLE: Table = Table(0xE20A);
const PEOPLE_CHEERING: Table = Table(0xE23C);
/// Animations of some props, and the order in which they are drawn: up to 2, over the players
/// (`0xFA98`).
pub(crate) const PROPS: Table = Table(0xFAE6);
const PROP_ORDERS: Table = Table(0xFACE);
/// The one that goes up with the camera (`0xFB8C`).
const PROP_RISES: u8 = 1;
/// The one whose palette changes.
const PROP_LIGHTS: u8 = 0;
/// In *Super Street Fighter II*, the one that moves (`0x21CDC` there).
const PROP_MOVES: u8 = 9;
/// Who appears from time to time in the stage of Blanka there.
const APPEARS: u8 = 5;
/// Those who [walk](crate::fight::Shown::walkers). The second one has other clothes.
pub(crate) const PROP_WALKS: u8 = 4;
const WALKER_PALETTE: u16 = 0x1D;
/// The colors of the sign of the bath in *Super Street Fighter II*, in which order, and where they go.
const LIGHTS_COLORS: Table = Table::only_super(0x2_1C30);
const SUPER_LIGHTS: [u32; 4] = [2, 1, 2, 0];
const LIGHTS_PALETTE: usize = 0x1F;
/// Those of the sign of the casino.
const SIGN_COLORS: Table = Table::only_super(0x4_F4CE);
const FRONT: u8 = 2;
const EFFECTS: u8 = 0;
/// Animations in the stage of Chun-Li, where the clouds are one more of the people. Those with a number here are
/// drawn even if they are far from the screen (`0x48C2`).
pub(crate) const STREET_PEOPLE: Table = Table(0x1_1C94);
pub(crate) const STREET_CHEERING: Table = Table(0x1_1CD4);
/// In *Super Street Fighter II*, the one who makes some noise (`0x27940` there).
pub(crate) const STREET_SELLER: u8 = 2;
const STREET_ALWAYS: Table = Table(0x1_1CA4);
/// Animations of others. One of them is not always in the same place (`0x1E096`).
const THINGS: Table = Table(0x1_E0E6);
const THING_AT_RANDOM: u8 = 5;
/// What each kind of object is. The first number is the list where the original keeps it.
const KINDS: [((u8, u8), Kind); 29] = [
    ((8, 0x08), Kind::Person { poses: PEOPLE, cheering: Cheering::Poses(PEOPLE_CHEERING, 9) }),
    (
        (8, 0x15),
        Kind::Person { poses: STREET_PEOPLE, cheering: Cheering::Poses(Table(0x1_1CD4), 4) },
    ),
    ((8, 0x00), Kind::Person { poses: Table(0x1_0330), cheering: Cheering::Never }),
    ((8, 0x04), Kind::Alone(Table(0xE7F4))),
    ((6, 0x00), Kind::Prop(Table(0x2_4E3A))),
    ((8, 0x01), Kind::Prop(PROPS)),
    ((8, 0x19), Kind::Prop(Table(0x1_A88C))),
    ((8, 0x05), Kind::Person { poses: Table(0xE6BC), cheering: Cheering::Poses(Table(0xE6EC), 8) }),
    ((8, 0x33), Kind::Prop(THINGS)),
    ((8, 0x06), Kind::Person { poses: CASINO_PEOPLE, cheering: Cheering::Poses(Table(0xE77E), 9) }),
    ((8, 0x0C), Kind::Person { poses: Table(0xC8CC), cheering: Cheering::Poses(Table(0xC8EC), 8) }),
    (
        (8, 0x0D),
        Kind::Person { poses: TEMPLE_PEOPLE, cheering: Cheering::Poses(Table(0x1_056A), 5) },
    ),
    ((8, 0x14), Kind::Torch(Table(0x1_27BC))),
    ((6, 0x03), Kind::Breakable(Breakable::Lamp(0))),
    ((0xC, 0x00), Kind::Colors),
    ((8, 0x02), Kind::Fight),
    ((8, 0x07), Kind::Fight),
    ((8, 0x11), Kind::Fight),
    ((8, 0x03), Kind::Ship),
    ((8, 0x0A), Kind::Cheerer(Table(0xD3D6))),
    ((8, 0x0B), Kind::Drop),
    ((8, 0x09), Kind::Water),
    ((6, 0x02), Kind::Breakable(Breakable::Sign)),
    ((6, 0x01), Kind::Breakable(Breakable::Barrels)),
    ((6, 0x07), Kind::Breakable(Breakable::Crate)),
    // Those of the bonus stages.
    ((6, 0x06), Kind::Fight),
    ((4, 0x05), Kind::Fight),
    ((8, 0x16), Kind::Board),
    ((8, 0x42), Kind::Fight),
];
/// Those of *Super Street Fighter II* that are not the same.
const SUPER_KINDS: [((u8, u8), Kind); 12] = [
    ((0xA, 0x00), Kind::Colors),
    ((0xA, 0x01), Kind::MoreColors),
    ((8, 0x08), Kind::Person { poses: PEOPLE, cheering: Cheering::Poses(PEOPLE_CHEERING, ALL) }),
    ((8, 0x05), Kind::Person { poses: Table(0xE6BC), cheering: CHEERING_KEN }),
    ((8, 0x06), Kind::Person { poses: CASINO_PEOPLE, cheering: CHEERING_CASINO }),
    ((8, 0x47), Kind::Actor),
    ((8, 0x55), Kind::Prop(SCENES)),
    ((8, 0x56), Kind::Person { poses: CROWD, cheering: Cheering::Never }),
    ((8, 0x5A), Kind::Person { poses: PLAZA, cheering: Cheering::Never }),
    ((8, 0x27), Kind::Person { poses: Table::only_super(0x5_057C), cheering: Cheering::Never }),
    ((8, 0x15), Kind::Person { poses: STREET_PEOPLE, cheering: CHEERING_STREET }),
    ((8, 0x0D), Kind::Person { poses: TEMPLE_PEOPLE, cheering: CHEERING_TEMPLE }),
];
const ALL: u8 = u8::MAX;
const CHEERING_KEN: Cheering = Cheering::Poses(Table(0xE6EC), ALL);
const CHEERING_CASINO: Cheering = Cheering::Poses(Table(0xE77E), ALL);
const CHEERING_STREET: Cheering = Cheering::Poses(STREET_CHEERING, 4);
const CHEERING_TEMPLE: Cheering = Cheering::Poses(Table(0x1_056A), ALL);
/// Props that move, and the people of the stages of Cammy and Fei Long (`0x4C1F8` and `0x4D836` there).
pub(crate) const SCENES: Table = Table::only_super(0x4_C63C);
pub(crate) const CROWD: Table = Table::only_super(0x4_D8E8);
/// Those of T. Hawk.
pub(crate) const PLAZA: Table = Table::only_super(0x4_E794);
/// The one who feeds the birds.
pub(crate) const PLAZA_FEEDS: u8 = 2;
/// Those who wait for somebody to win.
const CROWD_WAITS: [u8; 2] = [1, 2];
/// Those that the [fight](crate::fight::scenes) moves.
const SCENES_IN_FIGHT: [u8; 3] = [0xD, 0xE, 0x10];
/// The one that only moves after somebody wins.
const SCENE_WAITS: u8 = 3;
const SCENE_OF_COLORS: u8 = 7;
/// Those in the stage of Balrog, where two of them go somewhere else when somebody wins (`0xE732`).
pub(crate) const CASINO_PEOPLE: Table = Table(0xE720);
const CASINO_MOVES: [(u8, (i16, i16)); 2] = [(1, (0x1D0, 0x90)), (5, (0x310, 0x90))];
/// And in that of M. Bison. Some only move when their lamp breaks (`0x10574`).
const TEMPLE_PEOPLE: Table = Table(0x1_0536);
const TEMPLE_SCARED: (u8, Table) = (3, Table(0x1_06CC));
/// What is drawn where a lamp was (`0x1A9EA`): its place, and the tiles of the first layer, with their
/// columns and rows.
const BROKEN_LAMPS: Table = Table(0x1_A95E);
const BROKEN_LAMP: (Table, (u16, u16), bool) = (Table(0x1_AA3A), (8, 17), true);
/// The drums that are on the floor of the last bonus stage (`0x26DFE`): where they are, their tiles by how they are,
/// from each side, and the columns and rows of each one.
const DRUM_PLACES: Table = Table(0x2_6DFE);
const DRUM_TILES: [Table; 2] = [Table(0x2_6E0A), Table(0x2_6E12)];
const DRUM_SIDES: (u16, u16) = (2, 3);
/// The people who are there.
const LAST_CROWD: Table = Table(0xE810);
/// The prop with an animation in the stage of Sagat.
const TORCH: Table = Table(0x1_2450);
/// Set in the last pose of an animation. The address of the next one follows.
const LAST: u16 = 0x8000;

/// How far from the camera are the columns that are written when it goes right, and when it goes
/// left, for the second and the third layers.
const LOADED_RIGHT: i16 = 0x200;
const LOADED_LEFT: [i16; 2] = [-0x90, -0xA0];
/// Tiles of the water in E. Honda's stage, for each drawing, and its columns and rows (`0xD062`).
const WATER: Table = Table(0xD2CA);
const WATER_SIDES: (u16, u16) = (21, 1);
/// Codes in the animations of the people start from here, in the second and third layers.
const SKY_CODES: u16 = 0x4000;
const NEAR_CODES: u16 = 0x2800;
const FAR_CODES: u16 = 0x400;

fn word(program: &Program, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

fn long(program: &Program, address: u32) -> Result<u32, DataError> {
    program.u32(address).ok_or(DataError { address })
}

/// Entry of a table of offsets from its own start.
pub(crate) fn entry(program: &Program, table: u32, index: u8) -> Result<u32, DataError> {
    // What an encrypted table points at is not encrypted.
    Ok((table & 0xFF_FFFF) + u32::from(word(program, table + 2 * u32::from(index))?))
}

/// What people do after somebody wins.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Cheering {
    Never,
    /// Other poses, from this table. It has this many, and the next ones never do.
    Poses(Table, u8),
    /// The same ones, twice as fast.
    Faster,
}

/// A kind of object, with the tables of its poses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Person {
        poses: Table,
        cheering: Cheering,
    },
    /// Somebody who has no table, but only these poses.
    Alone(Table),
    Prop(Table),
    /// Somebody who is only there after somebody wins.
    Cheerer(Table),
    /// What there is around the barrels: the first two are [people](BARREL_PEOPLE), and the others are props.
    Board,
    /// The first one of these is somebody with only these poses, and the next one is a [prop](TORCH)
    /// that moves.
    Torch(Table),
    /// Some palettes that change. See [`Cycle`].
    Colors,
    /// The same for several of them at once, some of sprites. See [`Flicker`].
    MoreColors,
    /// A prop that falls. The fight moves it.
    Drop,
    /// The same, with something in a layer too.
    Water,
    /// They can be broken, so they are part of the fight.
    Breakable(Breakable),
    /// A [prop](Kind::Prop) that the fight moves.
    Ship,
    /// The same for each one of [these](crate::fight::Shown::actors).
    Actor,
    /// They are part of the fight too, for their random numbers or their sounds. See
    /// [`Scenery`](crate::fight::Scenery).
    Fight,
}

/// Those who are with the barrels, and the one who throws them, who starts again with each one that jumps
/// (`0x12828`).
const BARREL_PEOPLE: Table = Table(0x1_29A6);
const THROWER: (u8, Table) = (2, Table(0x1_2C44));
/// The digits of what each player has broken: their index, their poses, where they are and their palette.
const DIGIT: u8 = 3;
const DIGITS: Table = Table(0x1_2D34);
const DIGITS_X: [i16; 4] = [0x30, 0x50, 0x138, 0x158];
const DIGITS_Y: i16 = 0xA4;
const DIGIT_PALETTE: u16 = 0x1D;
/// They blink with this one after a change, and for how long. Each digit takes one.
const DIGIT_BLINK: u16 = 6;
const DIGIT_STEPS: u8 = 0x3C;
/// The board.
const BOARD: Table = Table(0x1_2F64);

/// How the first layer moves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sky {
    /// It does not move.
    Still,
    /// On its own.
    Wind,
    /// The same, and when it gets there it starts again from the bottom.
    Rising(i16),
    /// With the camera, like this line above the middle of the floor.
    Line(i32),
    /// The same, but in the first round it falls from above, and the ground shakes when it gets there.
    Cage(i32),
}

/// How the cage of Vega falls in *Super Street Fighter II* (`0x9C054` there), which waits before.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Cage {
    waits: u8,
    speed: i32,
    /// With 16 fractional bits, and more when it is lower.
    height: i32,
}

impl Cage {
    pub const START: Self = Self { waits: 30, speed: 0, height: 0x100 << 16 };
    /// In the other rounds it is down as soon as the stage moves.
    const DOWN: Self = Self { waits: CALM, speed: Self::LOWEST, height: 0x100 << 16 };
    const FASTER: i32 = 0x30 << 8;
    const LOWEST: i32 = 0x200 << 16;

    /// Returns true when it gets to the ground.
    pub fn falls(&mut self) -> bool {
        if self.waits > 0 {
            self.waits -= 1;
            return false;
        }
        self.speed += Self::FASTER;
        self.height += self.speed;
        self.height >= Self::LOWEST
    }
}

/// What changes from a line of the screen down in some stages of *Super Street Fighter II* (`0x2142` there).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Split {
    /// The first layer goes on like the third one, this much lower.
    SkyAsFar(i32),
    /// The first layer goes on like the wall of the second one.
    SkyAsWall,
    /// The layers are in another order, and above it the second one shows the northern lights, which stay
    /// where they are.
    Aurora([usize; 3]),
}

/// See [`Layout::ends`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The second layer.
    Floor,
    /// What the second layer has above the floor.
    Wall,
    /// A step between the floor and the wall.
    Step,
    /// The third layer.
    Far,
    /// The first one.
    Sky,
}

/// Some lines, one over the other, that do not move the same. In the middle of the floor they
/// move with the camera, and each number is one more [slope](LINE_SLOPES).
#[derive(Debug, Clone, Copy)]
struct Run {
    lines: i32,
    /// The number of the lowest one, and how much the next ones change.
    first: i32,
    change: i32,
}

/// Lines that move less and less.
const fn floor(lines: i32) -> Run {
    Run { lines, first: 1, change: 1 }
}

/// Lines that move together.
const fn wall(first: i32) -> Run {
    Run { lines: i32::MAX, first, change: 0 }
}

/// What the code of the original has for each stage.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Layout {
    /// How many of the places of the effects the stage takes.
    pub places: u8,
    /// The line that the third layer moves like, counted like those of a [`Run`].
    far: i32,
    /// It does not move to the sides.
    far_is_still: bool,
    sky: Sky,
    /// How much the first layer goes up with the camera, in eighths.
    rise: i32,
    /// The same for the third one. Without it, that layer is where the camera is.
    far_rise: Option<i32>,
    /// Lines of the second layer, from the middle of the floor up. The last ones have no end.
    lines: &'static [Run],
    /// How many of them move more and more under the middle of the floor. The rest go together.
    below: i32,
    /// The number of the line that some sprites under the floor follow.
    edge: i32,
    /// Columns with something to see: from the first one, up to the last one, which can be after
    /// going around. The original camera never shows the others. Measured in the pages.
    ends: (i32, i32),
    /// What ends there, at each side. The rest goes on.
    ending: (Ending, Ending),
    /// A layer that is only as wide as what the original shows, and its columns. At the sides of that, a wide view has a
    /// reflection of it.
    reflected: Option<(usize, (i32, i32))>,
    /// Which layer is drawn over the others, from the back to the front (`0x83E9A`).
    order: [usize; 3],
    /// The last one of them is also over the sprites.
    covers: bool,
    /// What changes in the middle of the screen.
    split: Option<(usize, Split)>,
    /// The third layer changes its colors after somebody wins.
    shines: bool,
    /// Whether the first and the third layers also shake in an earthquake (`0x1DBEE`).
    shakes: (bool, bool),
}

impl Layout {
    /// How many slopes a line of the second layer is moved.
    fn number(&self, line: i32) -> i32 {
        let mut above = FLOOR_MIDDLE - 1 - line.min(FLOOR_END - 1);
        let mut number = (above + 1).max(-self.below);
        for run in self.lines {
            if above < 0 {
                break;
            }
            number = run.first + run.change * above.min(run.lines - 1);
            above -= run.lines;
        }
        number
    }
}

/// Farther than any view, where there is floor everywhere.
const NO_ENDS: (i32, i32) = (0, 1024 + 256);
/// The bonus stages are only as wide as the screen of the original.
const BONUS_ENDS: (i32, i32) = (0, SCREEN.0 as i32);

/// A stage that is only a picture, and where it is seen from.
const STILL_LAYOUT: Layout = Layout {
    places: 0,
    far: 0,
    far_is_still: false,
    sky: Sky::Still,
    rise: 0,
    far_rise: None,
    lines: &[wall(0)],
    below: 0,
    edge: 0,
    ends: NO_ENDS,
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [2, 2, 1],
    covers: false,
    split: None,
    shines: false,
    shakes: (false, false),
};
const STILL_AT: (i16, i16) = (0x1C0, 0);

const RYU_LAYOUT: Layout = Layout {
    places: 3,
    far: 56,
    far_is_still: false,
    sky: Sky::Rising(0x200),
    rise: 4,
    far_rise: Some(6),
    lines: &[floor(24), wall(40)],
    below: 12,
    edge: 64,
    ends: (304, 976),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [0, 2, 1],
    covers: false,
    split: None,
    shakes: (false, true),
    shines: false,
};
const HONDA_LAYOUT: Layout = Layout {
    places: 11,
    far: 40,
    far_is_still: false,
    sky: Sky::Line(24),
    rise: 8,
    far_rise: None,
    lines: &[
        floor(24),
        Run { lines: 16, first: 25, change: 1 },
        Run { lines: 16, first: 40, change: 0 },
        Run { lines: 5, first: 24, change: 0 },
        Run { lines: 15, first: 25, change: 1 },
        Run { lines: 92, first: 40, change: 0 },
        Run { lines: i32::MAX, first: 39, change: -1 },
    ],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    // On the right the floor ends a bit before, in the corner that the original shows too.
    ends: (328, 950),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [2, 1, 0],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: true,
};
const GUILE_LAYOUT: Layout = Layout {
    places: 6,
    far: 8,
    far_is_still: false,
    sky: Sky::Line(42),
    rise: 4,
    far_rise: None,
    lines: &[
        floor(26),
        Run { lines: 126, first: 26, change: 0 },
        Run { lines: i32::MAX, first: 25, change: -1 },
    ],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: NO_ENDS,
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [0, 1, 2],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};
const ZANGIEF_LAYOUT: Layout = Layout {
    places: 3,
    far: 66,
    far_is_still: false,
    sky: Sky::Line(-24),
    rise: 8,
    far_rise: None,
    lines: &[floor(34), wall(34)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (256, 967),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [2, 1, 0],
    covers: true,
    split: None,
    shakes: (true, false),
    shines: false,
};
const BLANKA_LAYOUT: Layout = Layout {
    places: 17,
    far: 24,
    far_is_still: false,
    sky: Sky::Wind,
    rise: 4,
    far_rise: None,
    lines: &[floor(24), wall(40)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (192, 1024 + 64),
    ending: (Ending::Floor, Ending::Floor),
    reflected: None,
    order: [0, 1, 2],
    covers: false,
    split: None,
    shakes: (false, true),
    shines: false,
};

const KEN_LAYOUT: Layout = Layout {
    places: 13,
    far: 40,
    far_is_still: false,
    sky: Sky::Still,
    rise: 10,
    far_rise: None,
    lines: &[floor(40), wall(56)],
    below: 16,
    edge: 0,
    ends: (320, 1024 + 64),
    ending: (Ending::Far, Ending::Floor),
    reflected: None,
    order: [0, 1, 2],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};
const CHUN_LI_LAYOUT: Layout = Layout {
    places: 11,
    far: 40,
    far_is_still: false,
    sky: Sky::Still,
    rise: 10,
    far_rise: None,
    lines: &[floor(40), wall(40)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (320, 1024),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [0, 2, 1],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};
const DHALSIM_LAYOUT: Layout = Layout {
    places: 3,
    far: 24,
    far_is_still: false,
    sky: Sky::Line(0),
    rise: 8,
    far_rise: None,
    lines: &[floor(40), wall(40)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    // Of the nearest elephants, only what the original shows is drawn.
    ends: (300, 979),
    ending: (Ending::Far, Ending::Far),
    reflected: None,
    order: [1, 2, 0],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};

const BISON_LAYOUT: Layout = Layout {
    places: 6,
    far: 24,
    far_is_still: false,
    sky: Sky::Line(8),
    rise: 8,
    far_rise: None,
    lines: &[
        floor(40),
        Run { lines: 128, first: 72, change: 0 },
        Run { lines: i32::MAX, first: 39, change: -1 },
    ],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (192, 1024 + 64),
    ending: (Ending::Floor, Ending::Floor),
    reflected: None,
    order: [1, 2, 0],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};
const SAGAT_LAYOUT: Layout = Layout {
    places: 4,
    far: -24,
    far_is_still: false,
    sky: Sky::Line(40),
    rise: 4,
    far_rise: Some(10),
    lines: &[floor(24), wall(24)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (NO_ENDS.0, 992),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [0, 1, 2],
    covers: true,
    split: None,
    shakes: (true, true),
    shines: false,
};
/// *Champion Edition* does not have the palm tree of the third layer, and leaves it behind the rest, with other
/// things in its place (`0x9CFAC` there).
const CHAMPION_SAGAT_LAYOUT: Layout = Layout { order: [2, 0, 1], covers: false, ..SAGAT_LAYOUT };
const BALROG_LAYOUT: Layout = Layout {
    places: 11,
    far: 35,
    far_is_still: false,
    sky: Sky::Line(93),
    rise: 4,
    far_rise: None,
    lines: &[floor(13), Run { lines: 11, first: 13, change: 0 }, wall(57)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (352, 928),
    ending: (Ending::Wall, Ending::Wall),
    reflected: None,
    order: [0, 1, 2],
    covers: false,
    split: None,
    shakes: (false, true),
    shines: false,
};
const VEGA_LAYOUT: Layout = Layout {
    places: 14,
    far: 32,
    far_is_still: false,
    sky: Sky::Line(4),
    rise: 8,
    far_rise: None,
    lines: &[floor(16), Run { lines: 59, first: 16, change: 0 }, wall(48)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    edge: 0,
    ends: (256, 1024),
    ending: (Ending::Step, Ending::Step),
    reflected: None,
    order: [1, 2, 0],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};

// Some drawings of *Super Street Fighter II* end before the others.
const SUPER_RYU_LAYOUT: Layout =
    Layout { ends: (320, 928), ending: (Ending::Wall, Ending::Far), ..RYU_LAYOUT };
const SUPER_KEN_LAYOUT: Layout =
    Layout { ends: (320, 928), ending: (Ending::Far, Ending::Wall), ..KEN_LAYOUT };
const SUPER_BISON_LAYOUT: Layout =
    Layout { ends: (192, 896), ending: (Ending::Floor, Ending::Wall), ..BISON_LAYOUT };
const SUPER_BLANKA_LAYOUT: Layout = Layout {
    sky: Sky::Still,
    rise: 0,
    ends: (192, 992),
    ending: (Ending::Floor, Ending::Far),
    ..BLANKA_LAYOUT
};
const SUPER_SAGAT_LAYOUT: Layout = Layout {
    ends: (288, 992),
    shakes: (true, true),
    far_is_still: true,
    sky: Sky::Line(24),
    rise: 8,
    far_rise: Some(2),
    ..CHAMPION_SAGAT_LAYOUT
};
const SUPER_BALROG_LAYOUT: Layout =
    Layout { split: Some((112, Split::SkyAsFar(0))), ..BALROG_LAYOUT };
const SUPER_VEGA_LAYOUT: Layout =
    Layout { sky: Sky::Cage(4), ending: (Ending::Sky, Ending::Sky), ..VEGA_LAYOUT };

/// The stages of the new characters of *Super Street Fighter II* (`0x9D9EA` there, and what follows). Their
/// places are counted in the program.
const CAMMY_LAYOUT: Layout = Layout {
    shakes: (true, false),
    places: 0,
    far: 69,
    far_is_still: false,
    sky: Sky::Line(37),
    rise: 5,
    far_rise: Some(2),
    lines: &[floor(9), wall(9)],
    below: 9,
    ends: (320, 960),
    ending: (Ending::Sky, Ending::Sky),
    reflected: Some((2, (448, 832))),
    order: [2, 1, 0],
    split: Some((112, Split::Aurora([2, 0, 1]))),
    ..STILL_LAYOUT
};
const HAWK_LAYOUT: Layout = Layout {
    shakes: (false, true),
    places: 0,
    far: 36,
    far_is_still: false,
    sky: Sky::Line(59),
    rise: 2,
    far_rise: Some(6),
    lines: &[floor(20), wall(20)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    ends: (288, 992),
    ending: (Ending::Wall, Ending::Wall),
    order: [0, 2, 1],
    split: Some((121, Split::SkyAsFar(0x10))),
    ..STILL_LAYOUT
};
const FEI_LONG_LAYOUT: Layout = Layout {
    shakes: (true, true),
    places: 0,
    far: 72,
    far_is_still: false,
    sky: Sky::Line(69),
    rise: 4,
    far_rise: Some(2),
    lines: &[floor(20), wall(20)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    ends: (352, 896),
    ending: (Ending::Far, Ending::Sky),
    order: [2, 0, 1],
    ..STILL_LAYOUT
};
const DEE_JAY_LAYOUT: Layout = Layout {
    shakes: (true, true),
    places: 0,
    far: 57,
    far_is_still: false,
    sky: Sky::Still,
    rise: 0,
    far_rise: Some(4),
    lines: &[floor(24), wall(24)],
    below: FLOOR_END - 1 - FLOOR_MIDDLE,
    ends: (296, 984),
    ending: (Ending::Wall, Ending::Wall),
    reflected: Some((0, (448, 832))),
    order: [0, 2, 1],
    split: Some((132, Split::SkyAsWall)),
    ..STILL_LAYOUT
};

/// The camera does not move to the sides in these.
const CAR_LAYOUT: Layout = Layout {
    places: 0,
    far: 0,
    far_is_still: false,
    sky: Sky::Still,
    rise: 8,
    far_rise: None,
    lines: &[wall(0)],
    below: 0,
    edge: 0,
    ends: BONUS_ENDS,
    ending: (Ending::Floor, Ending::Floor),
    reflected: None,
    order: [2, 1, 0],
    covers: false,
    split: None,
    shakes: (true, true),
    shines: false,
};
const BARRELS_LAYOUT: Layout = Layout {
    places: 8,
    far: 0,
    far_is_still: false,
    sky: Sky::Still,
    rise: 8,
    far_rise: None,
    lines: &[wall(0)],
    below: 0,
    edge: 0,
    ends: BONUS_ENDS,
    ending: (Ending::Floor, Ending::Floor),
    reflected: None,
    order: [2, 1, 0],
    covers: false,
    split: None,
    shakes: (false, true),
    shines: false,
};
const DRUMS_LAYOUT: Layout = Layout {
    places: 2,
    far: 0,
    far_is_still: false,
    sky: Sky::Wind,
    rise: 8,
    far_rise: None,
    lines: &[wall(0)],
    below: 0,
    edge: 0,
    ends: BONUS_ENDS,
    ending: (Ending::Floor, Ending::Floor),
    reflected: None,
    order: [0, 1, 2],
    covers: false,
    split: None,
    shakes: (false, true),
    shines: false,
};

/// How much something that goes with a line of the second layer, counted like that of a [`Prop`], is moved to
/// the left of its place. The fight only needs it for what can be hit.
pub(crate) fn line_of(
    program: &Program,
    stage: u32,
    line: u16,
    camera: i16,
) -> Result<i16, DataError> {
    let own = number_in(program, stage);
    let center = word(program, program.at(LINE_CENTERS) + 2 * own)? as i16;
    let slope = word(program, program.at(LINE_SLOPES) + 2 * own)? as i16;
    let number = layout(stage).number(1023 - i32::from(line));
    Ok(((number * i32::from(center - camera) * i32::from(slope)) >> 16) as i16)
}

/// See [`Layout`].
pub(crate) fn layout(number: u32) -> &'static Layout {
    match number {
        RYU => &RYU_LAYOUT,
        HONDA => &HONDA_LAYOUT,
        GUILE => &GUILE_LAYOUT,
        KEN => &KEN_LAYOUT,
        CHUN_LI => &CHUN_LI_LAYOUT,
        ZANGIEF => &ZANGIEF_LAYOUT,
        DHALSIM => &DHALSIM_LAYOUT,
        BISON => &BISON_LAYOUT,
        SAGAT => &SAGAT_LAYOUT,
        BALROG => &BALROG_LAYOUT,
        VEGA => &VEGA_LAYOUT,
        CAR => &CAR_LAYOUT,
        BARRELS => &BARRELS_LAYOUT,
        DRUMS => &DRUMS_LAYOUT,
        CAMMY => &CAMMY_LAYOUT,
        HAWK => &HAWK_LAYOUT,
        FEI_LONG => &FEI_LONG_LAYOUT,
        DEE_JAY => &DEE_JAY_LAYOUT,
        _ => &BLANKA_LAYOUT,
    }
}

/// The same, with what each variant changes.
fn layout_of(program: &Program, number: u32) -> &'static Layout {
    match number {
        RYU if program.is_super() => &SUPER_RYU_LAYOUT,
        KEN if program.is_super() => &SUPER_KEN_LAYOUT,
        BISON if program.is_super() => &SUPER_BISON_LAYOUT,
        BLANKA if program.is_super() => &SUPER_BLANKA_LAYOUT,
        BALROG if program.is_super() => &SUPER_BALROG_LAYOUT,
        SAGAT if program.is_super() => &SUPER_SAGAT_LAYOUT,
        VEGA if program.is_super() => &SUPER_VEGA_LAYOUT,
        SAGAT if program.is_champion() => &CHAMPION_SAGAT_LAYOUT,
        _ => layout(number),
    }
}

/// An object of the list of a stage.
struct Placed {
    index: u8,
    kind: Kind,
    /// Looking to the right, except in those that fall, where it is how much.
    flipped: u8,
    /// Which of the layers it goes with.
    layer: usize,
    depth: Depth,
    line: u16,
    position: (i16, i16),
    /// Which one of those with the same index it is, in some of them.
    number: u8,
}

/// How many places of the effects a stage of *Super Street Fighter II* takes.
pub(crate) fn places(program: &Program, number: u32) -> u8 {
    let list = program.at(OBJECTS) + 4 * number_in(program, number);
    let objects = program.u32(list).and_then(|list| Some((list, program.u16(list)?)));
    let Some((list, last)) = objects else { return 0 };
    let is_there = |i| program.u8(list + 2 + OBJECT_BYTES * i) == Some(8);
    (0..=u32::from(last)).filter(|&i| is_there(i)).count() as u8
}

fn placed(program: &Program, number: u32) -> Result<Vec<Placed>, DataError> {
    let own: &[_] = if program.is_super() { &SUPER_KINDS } else { &[] };
    let list = long(program, program.at(OBJECTS) + 4 * number_in(program, number))?;
    let count = usize::from(word(program, list)?) + 1;
    let read = |at| {
        let raw = program.bytes::<12>(at).ok_or(DataError { address: at })?;
        let word = |i: usize| i16::from_be_bytes([raw[i], raw[i + 1]]);
        let (_, kind) = *own
            .iter()
            .chain(&KINDS)
            .find(|(known, _)| *known == (raw[0], raw[2]))
            .ok_or(DataError { address: at })?;
        let order = if matches!(kind, Kind::Prop(PROPS)) {
            let address = program.at(PROP_ORDERS) + u32::from(raw[1]);
            program.u8(address).ok_or(DataError { address })?
        } else {
            raw[5]
        };
        Ok(Placed {
            index: raw[1],
            kind,
            flipped: raw[3],
            layer: match raw[4] {
                0 => 1,
                2 => 0,
                _ => 2,
            },
            depth: match order {
                _ if kind == Kind::Board && raw[1] == THROWER.0 => Depth::Thrower,
                _ if kind == Kind::Board => Depth::Back,
                EFFECTS if matches!(kind, Kind::Prop(PROPS) | Kind::Torch(_)) => Depth::Effects,
                // It falls in front of the players if it breaks nearer than they are.
                EFFECTS if kind == Kind::Drop && word(10) - i16::from(raw[3]) < Fighter::GROUND => {
                    Depth::Effects
                }
                FRONT => Depth::Front,
                _ => Depth::Back,
            },
            line: word(6) as u16,
            position: match kind {
                Kind::Board if raw[1] == DIGIT => (DIGITS_X[usize::from(raw[5] % 4)], DIGITS_Y),
                _ => (word(8), word(10)),
            },
            number: raw[5],
        })
    };
    (list + 2..).step_by(OBJECT_BYTES as usize).take(count).map(read).collect()
}

/// Something that falls: which of its kind it is, how much, and from how high.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DropPlace {
    pub index: u8,
    pub falls: i16,
    pub height: i16,
}

/// Where the water of a stage is, and what falls in it.
pub(crate) fn bath(
    program: &Program,
    number: u32,
) -> Result<((i16, i16), Vec<DropPlace>), DataError> {
    let mut water = (0, 0);
    let mut drops = Vec::new();
    for Placed { index, kind, flipped, position, .. } in placed(program, number)? {
        match kind {
            Kind::Water => water = position,
            Kind::Drop => {
                drops.push(DropPlace { index, falls: flipped.into(), height: position.1 });
            }
            _ => {}
        }
    }
    Ok((water, drops))
}

/// What breaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Breakable {
    Crate,
    Barrels,
    Sign,
    /// With its number.
    Lamp(u8),
}

/// What it is, where, whether it looks to the right, and the line that it moves with, if any.
pub(crate) type CratePlace = (Breakable, (i16, i16), bool, u16);

/// The crates of a stage.
pub(crate) fn crates(program: &Program, number: u32) -> Result<Vec<CratePlace>, DataError> {
    let objects = placed(program, number)?.into_iter();
    let crates = objects.filter_map(|object| match object.kind {
        Kind::Breakable(Breakable::Lamp(_)) => {
            Some((Breakable::Lamp(object.index), object.position, false, object.line))
        }
        Kind::Breakable(kind) => Some((kind, object.position, object.flipped != 0, object.line)),
        _ => None,
    });
    Ok(crates.collect())
}

/// Which things a sprite of the stage is drawn over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// The players, and what is in front of them.
    Front,
    /// The players, among what is in front of them.
    Effects,
    /// Those barrels that have not jumped.
    Thrower,
    /// Only the layers.
    Back,
}

/// A sprite that stays in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Prop {
    pose: Pose,
    position: (i16, i16),
    /// Which of the layers it goes with.
    layer: usize,
    /// Moves with this line of the second layer, counted from the bottom. Zero for none.
    line: u16,
    depth: Depth,
    /// Something with a pose of the fight.
    other: Option<Other>,
    /// Which one of the [drops](crate::fight::Shown::drops) it is.
    drop: Option<usize>,
    /// Its palette changes after somebody wins: the steps left, and which one it has.
    lights: Option<Lights>,
    /// It starts a bit to a side, at random, and how much.
    at_random: bool,
    shift: i16,
    /// It goes up half as much as the camera, and how much.
    rises: bool,
    lift: i16,
    /// Near enough to the screen to be drawn.
    near: bool,
    /// Looking to the right.
    faces_right: bool,
    /// It has its other palette.
    blinks: bool,
    /// It does not move until somebody wins.
    waits: bool,
    /// Steps until its next pose, if it moves.
    timer: Option<u16>,
}

impl Prop {
    /// In *Champion Edition*, the digits of each player are seen in half of the steps until the end (`0x1A420`
    /// there). Whether this one is not seen now.
    fn is_other_digit(&self, program: &Program, barrels: Option<BrokenBarrels>) -> bool {
        let (Some(Other::Digit(number)), Some(barrels)) = (self.other, barrels) else {
            return false;
        };
        program.is_champion() && !barrels.ended && barrels.clock % 2 != number / 2 % 2
    }
}

/// A palette of a layer that takes the colors of others of the same one in turns (`0x82F78`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Cycle {
    layer: usize,
    to: usize,
    /// The numbers of those palettes, up to a negative one, and the next of them.
    list: u32,
    next: u32,
    /// Steps between them, and until the next one.
    every: u8,
    wait: u8,
}

/// For each cycle, its layer, its palette, its steps and its list.
const CYCLES: [Table; 4] = [Table(0x8_2EA6), Table(0x8_2ECE), Table(0x8_2EBA), Table(0x8_2EE2)];
/// Those of the stage of E. Honda, where the sun shines after somebody wins.
const SHINES: [u8; 2] = [14, 15];

impl Cycle {
    /// One that changes in the step after `wait` minus one.
    fn new(program: &Program, number: u8, wait: u8) -> Result<Self, DataError> {
        let [layer, to, every, _] = CYCLES.map(|table| {
            let address = program.at(table) + u32::from(number);
            program.u8(address).ok_or(DataError { address })
        });
        // The first ones are those of the sprites.
        let layer = usize::from(layer?.saturating_sub(1));
        let list = entry(program, program.at(CYCLES[3]), number)?;
        Ok(Self { layer, to: usize::from(to? % 32), list, next: 0, every: every?, wait })
    }

    fn step(
        &mut self,
        program: &Program,
        stage: u32,
        palettes: &mut [Vec<[Rgb; 16]>; 3],
    ) -> Result<(), DataError> {
        self.wait -= 1;
        if self.wait > 0 {
            return Ok(());
        }
        self.wait = self.every;
        let read = |next| program.u8(self.list + next).ok_or(DataError { address: self.list });
        let mut from = read(self.next)?;
        if from >= 0x80 {
            self.next = 0;
            from = read(0)?;
        }
        self.next += 1;
        palettes[self.layer][self.to] = palette::stage_layer_one(program, stage, self.layer, from)?;
        Ok(())
    }
}

/// Several palettes that change together (`0x98EAC` in *Super Street Fighter II*). Each entry of its list has
/// its steps and where the colors are, and after the last one comes where to go on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Flicker {
    entry: u32,
    wait: u16,
}

impl Flicker {
    const LISTS: Table = Table::only_super(0x9_8F4A);
    const ENTRY_BYTES: u32 = 6;

    fn new(program: &Program, number: u8) -> Result<Self, DataError> {
        let entry = entry(program, program.at(Self::LISTS), number)?;
        Ok(Self { entry, wait: word(program, entry)? })
    }

    /// What changes: the layer, starting after the sprites, the palette and its colors.
    fn step(&mut self, program: &Program) -> Result<Vec<(usize, usize, [Rgb; 16])>, DataError> {
        let mut changed = Vec::new();
        self.wait -= 1;
        if self.wait > 0 {
            return Ok(changed);
        }
        self.entry += Self::ENTRY_BYTES;
        self.wait = word(program, self.entry)?;
        if self.wait == 0 {
            self.entry = long(program, self.entry + 2)?;
            self.wait = word(program, self.entry)?;
        }
        let mut at = long(program, self.entry + 2)?;
        while let [kind @ 0..0x80, number] = word(program, at)?.to_be_bytes() {
            changed.push((kind.into(), number.into(), palette::read(program, at + 2)?));
            at += 2 + 32;
        }
        Ok(changed)
    }
}

/// The northern lights of the stage of Cammy (`0x9DA6C` in *Super Street Fighter II*): the lists of how much
/// each line moves, how many there are, how many lines they have, how far they are from the middle of the
/// floor, and where they start.
const AURORA: Table = Table::only_super(0xA_CEFE);
const AURORA_TURNS: u8 = 64;
const AURORA_START: u8 = 4;
const AURORA_LINES: usize = 97;
const AURORA_HEIGHT: i32 = 120;
const AURORA_LEFT: i32 = 0x1BC;

/// Changes one of the palettes of the sprites.
fn dye(all: &mut Vec<(usize, [Rgb; 16])>, number: usize, colors: [Rgb; 16]) {
    match all.iter_mut().find(|(one, _)| *one == number) {
        Some((_, old)) => *old = colors,
        None => all.push((number, colors)),
    }
}

/// See [`Prop::other`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Other {
    Ship,
    Water,
    /// One of the [walkers](crate::fight::Shown::walkers).
    Walker(usize),
    /// One of the [actors](crate::fight::Shown::actors).
    Actor(usize),
    /// Who throws the barrels.
    Thrower,
    /// A digit of the board of the barrels.
    Digit(u8),
}

/// How the palette of a sign changes (`0xFB38`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Lights {
    /// Nothing before it starts.
    palette: Option<u16>,
    steps: u8,
    next: usize,
}

impl Lights {
    const STEPS: u8 = 10;
    const PALETTES: [u16; 8] = [0x1F, 0x1E, 0x1F, 0x1D, 0x1F, 0x1E, 0x1F, 0x1D];

    fn step(&mut self) {
        if self.palette.is_none() {
            (self.palette, self.steps) = (Some(Self::PALETTES[0]), Self::STEPS);
            return;
        }
        self.steps -= 1;
        if self.steps == 0 {
            self.steps = Self::STEPS;
            self.palette = Some(Self::PALETTES[self.next]);
            self.next = (self.next + 1) % Self::PALETTES.len();
        }
    }
}

/// Somebody who watches the fight, made of tiles of a layer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Person {
    /// Its first pose after somebody wins, if it changes.
    cheering: Option<u32>,
    /// Whether it goes twice as fast then.
    faster: bool,
    /// Where they are then, if it is another place.
    moves: Option<(i16, i16)>,
    /// The lamp that they wait for.
    lamp: Option<usize>,
    position: (i16, i16),
    far: bool,
    /// Drawn even if it is far from the screen.
    always: bool,
    /// The fight moves it, and which one of [those](crate::fight::Shown::driven) it is.
    driven: Option<usize>,
    /// It does not move until somebody wins.
    waits: bool,
    animation: Animation,
}

/// The poses of somebody drawn with the tiles of a layer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Animation {
    /// Address of the current pose. Zero if it has not started.
    pub pose: u32,
    /// Steps until the next one.
    pub timer: u16,
    /// The pose is new, so it has to be drawn.
    pub changed: bool,
}

impl Animation {
    /// The pose of somebody who is no longer there.
    pub(crate) const GONE: u32 = u32::MAX;

    /// Starts from a pose (`0x4860`).
    pub(crate) fn start(program: &Program, pose: u32) -> Result<Self, DataError> {
        Ok(Self { pose, timer: word(program, pose)?, changed: true })
    }

    /// Starts one of a table (`0x4850`).
    pub(crate) fn entry(program: &Program, table: u32, index: u8) -> Result<Self, DataError> {
        Self::start(program, entry(program, table, index)?)
    }

    /// Goes on with it (`0x4872`).
    pub(crate) fn step(&mut self, program: &Program) -> Result<(), DataError> {
        if self.timer > 1 {
            self.timer -= 1;
            self.changed = false;
            return Ok(());
        }
        let mut next = self.pose + 8;
        if word(program, self.pose + 2)? & LAST != 0 {
            next = long(program, next)?;
        }
        *self = Self::start(program, next)?;
        Ok(())
    }

    /// Whether another animation goes after this pose.
    pub(crate) fn is_last(&self, program: &Program) -> Result<bool, DataError> {
        Ok(word(program, self.pose + 2)? & LAST != 0)
    }

    /// What the code looks at in the current pose, without [`LAST`].
    pub(crate) fn flags(&self, program: &Program) -> Result<u16, DataError> {
        Ok(word(program, self.pose + 2)? & !LAST)
    }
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
    /// Something else is seen instead of it, so nothing of it is drawn: a [room](crate::training::Room).
    pub(crate) is_bare: bool,
    layout: &'static Layout,
    layers: [TileLayer; 3],
    /// The second and the third one without people.
    empty: [TileLayer; 2],
    /// Half of a pair of columns where each of them is, to tell when it changes.
    halves: [bool; 2],
    goes_right: bool,
    palettes: [Vec<[Rgb; 16]>; 3],
    props: Vec<Prop>,
    people: Vec<Person>,
    /// Those of the last step.
    performers: Vec<Performer>,
    cheering: bool,
    number: u32,
    /// The palettes that change.
    cycles: Vec<Cycle>,
    flickers: Vec<Flicker>,
    /// How the lines of the northern lights move, from below, and the number of the next time.
    aurora: Vec<i32>,
    aurora_turn: u8,
    /// The palettes of sprites that it has changed.
    sprite_colors: Vec<(usize, [Rgb; 16])>,
    /// See [`Shown::colors_turn`].
    colors_turn: u8,
    /// The lamps that have been drawn broken.
    broken: [bool; 2],
    camera: (i16, i16),
    /// Where the camera is for the lines of the second layer.
    line_camera: i16,
    /// Both with 16 fractional bits.
    sky: (i32, i32),
    /// Where the cameras of the layers were before the last step.
    before: [(i16, i16); 3],
    /// Height of the camera without the earthquake.
    level: i16,
    /// Steps of the earthquake, and where the sky and the camera were in the last step that it
    /// moved them.
    quake: u8,
    /// How long it is.
    quake_steps: u8,
    /// While it falls.
    cage: Option<Cage>,
    before_quake: ([i32; 2], i16),
    /// See [`Shown::wreck`].
    wrecked: bool,
    /// See [`Shown::drums`].
    drums: [Option<DrumPose>; 3],
    /// The barrels that each player had broken, and how long that blinks.
    barrels: ([u8; 2], [u8; 2]),
    /// Steps before the sky starts to move.
    calm: u8,
    /// The sky of [`Sky::Rising`] has got there.
    risen: bool,
    /// Steps before the props are seen.
    hidden: u8,
    /// The first layer is seen.
    has_sky: bool,
    /// Where the third layer always is.
    fixed_far: Option<(i16, i16)>,
    far: (i16, i16),
    /// Height of the third layer if it does not go with the camera, with 16 fractional bits.
    far_height: i32,
    /// The original keeps the lines of the last steps, with the position of the camera of each
    /// one, to use them in turns. If the position is still good it calculates nothing, and the
    /// third layer keeps the distance of the last calculation (`0x84938`).
    turns: [i16; 4],
    turn: usize,
    far_shift: i16,
    sky_shift: i16,
    line_center: i16,
    line_slope: i16,
}

impl Stage {
    /// A stage at the start of a round, with the camera already in its place.
    pub fn new(
        program: &Program,
        number: u32,
        first_round: bool,
        camera_x: i16,
    ) -> Result<Self, DataError> {
        let own = number_in(program, number);
        let start =
            |at| word(program, program.at(STARTS) + 12 * own + at).map(|value| value as i16);
        let camera = (start(4)?, start(6)?);
        let layout = layout_of(program, number);
        // The wind already blows while the camera goes from the middle of the stage to its place.
        let steps = if first_round && matches!(layout.sky, Sky::Wind | Sky::Rising(_)) {
            1 + (camera_x - camera.0).unsigned_abs().div_ceil(CAMERA_SPEED)
        } else {
            0
        };
        let empty = [near(program, number)?, far(program, number, 1)?];
        let [near, far] = empty.clone();
        let mut stage = Self {
            is_bare: false,
            layout,
            layers: [sky(program, number)?, near, far],
            empty,
            halves: [false; 2],
            goes_right: false,
            palettes: [
                palette::stage_layer(program, number, 0)?,
                palette::stage_layer(program, number, 1)?,
                palette::stage_layer(program, number, 2)?,
            ],
            props: Vec::new(),
            people: Vec::new(),
            performers: Vec::new(),
            cheering: false,
            number,
            cycles: Vec::new(),
            has_sky: true,
            fixed_far: None,
            flickers: Vec::new(),
            aurora: Vec::new(),
            aurora_turn: AURORA_START,
            sprite_colors: Vec::new(),
            colors_turn: 0,
            broken: [false; 2],
            camera,
            line_camera: camera.0,
            sky: (
                (i32::from(start(0)?) << 16) + i32::from(steps) * WIND,
                i32::from(start(2)?) << 16,
            ),
            before: [(0, 0); 3],
            level: camera.1,
            quake: 0,
            quake_steps: Quake::STEPS,
            cage: matches!(layout.sky, Sky::Cage(_)).then_some(if first_round {
                Cage::START
            } else {
                Cage::DOWN
            }),
            before_quake: ([0; 2], 0),
            wrecked: false,
            drums: [None; 3],
            barrels: ([0; 2], [0; 2]),
            calm: if first_round { 0 } else { CALM },
            risen: false,
            hidden: HIDDEN,
            far: (start(8)?, start(10)?),
            far_height: i32::from(start(10)?) << 16,
            turns: [0; 4],
            turn: 0,
            far_shift: 0,
            sky_shift: 0,
            line_center: word(program, program.at(LINE_CENTERS) + 2 * own)? as i16,
            line_slope: word(program, program.at(LINE_SLOPES) + 2 * own)? as i16,
        };
        stage.read_objects(program, number)?;
        for i in (0..stage.people.len()).rev() {
            if stage.people[i].animation.pose == 0 {
                continue;
            }
            stage.draw_person(program, i)?;
            // The time starts to count after the first step, except for those who wait for something.
            let waits_lamp = stage.people[i].lamp.is_some() && !program.is_super();
            if !waits_lamp && !stage.people[i].waits {
                stage.people[i].animation.timer += 1;
            }
        }
        Ok(stage)
    }

    /// Only its drawings, which do not move.
    pub(crate) fn still(program: &Program, number: u32) -> Result<Self, DataError> {
        let mut stage = Self::new(program, number, false, STILL_AT.0)?;
        stage.layout = &STILL_LAYOUT;
        for (layer, empty) in stage.layers[1..].iter_mut().zip(&stage.empty) {
            layer.clone_from(empty);
        }
        stage.props.clear();
        stage.people.clear();
        stage.cycles.clear();
        stage.flickers.clear();
        (stage.camera, stage.line_camera, stage.far) = (STILL_AT, STILL_AT.0, STILL_AT);
        Ok(stage)
    }

    /// Without the first layer and the things in it, for the names of who made *Super Street Fighter II*. The third
    /// layer does not go with the camera.
    pub(crate) fn behind_names(
        program: &Program,
        number: u32,
        camera: i16,
        far: i16,
    ) -> Result<Self, DataError> {
        let mut stage = Self::new(program, number, false, camera)?;
        stage.props.clear();
        (stage.cage, stage.has_sky, stage.fixed_far) = (None, false, Some((far, 0)));
        stage.far = (far, 0);
        Ok(stage)
    }

    fn read_objects(&mut self, program: &Program, number: u32) -> Result<(), DataError> {
        let (mut drops, mut actors, mut driven) = (0, 0, 0);
        for object in placed(program, number)? {
            let Placed { index, position, layer, line, depth, .. } = object;
            let person = |pose, cheering, faster| {
                let (far, animation) = (layer == 2, Animation::start(program, pose)?);
                let (always, moves, lamp) = (false, None, None);
                Ok::<_, DataError>(Person {
                    cheering,
                    faster,
                    moves,
                    lamp,
                    position,
                    far,
                    always,
                    driven: None,
                    waits: false,
                    animation,
                })
            };
            match object.kind {
                Kind::Board if index < THROWER.0 => {
                    self.people.push(person(
                        entry(program, program.at(BARREL_PEOPLE), index)?,
                        None,
                        false,
                    )?);
                }
                Kind::Person { poses, cheering } => {
                    let first = match cheering {
                        Cheering::Poses(table, count) if index < count => {
                            Some(entry(program, program.at(table), index)?)
                        }
                        _ => None,
                    };
                    let faster = cheering == Cheering::Faster;
                    let mut one = person(entry(program, program.at(poses), index)?, first, faster)?;
                    if poses == STREET_PEOPLE {
                        if program.is_super() && index == STREET_SELLER {
                            one.driven = Some(driven);
                            driven += 1;
                        }
                        let address = program.at(STREET_ALWAYS) + u32::from(index);
                        one.always = program.u8(address).ok_or(DataError { address })? != 0;
                    }
                    if program.is_super() {
                        if poses == CROWD && index == 0
                            || poses == PEOPLE && index == APPEARS
                            || poses == PLAZA && index == PLAZA_FEEDS
                        {
                            one.driven = Some(driven);
                            driven += 1;
                            // The fight has their first pose.
                            one.animation = Animation::default();
                        }
                        one.waits = poses == CROWD && CROWD_WAITS.contains(&index);
                    }
                    if poses == CASINO_PEOPLE && !program.is_super() {
                        let to = CASINO_MOVES.iter().find(|(who, _)| *who == index);
                        one.moves = to.map(|(_, place)| *place);
                    }
                    if poses == TEMPLE_PEOPLE && index == TEMPLE_SCARED.0 {
                        one.lamp = Some(object.flipped.into());
                        one.cheering =
                            Some(entry(program, program.at(TEMPLE_SCARED.1), object.flipped)?);
                    }
                    self.people.push(one);
                }
                Kind::Torch(pose) if index == 0 => {
                    self.people.push(person(program.at(pose), None, false)?)
                }
                Kind::Colors => self.cycles.push(Cycle::new(program, index, 2)?),
                Kind::MoreColors => self.flickers.push(Flicker::new(program, index)?),
                Kind::Cheerer(pose) => {
                    let pose = program.at(pose);
                    let mut one = person(pose, Some(pose), false)?;
                    one.animation = Animation::default();
                    self.people.push(one);
                }
                Kind::Alone(poses) => {
                    let pose = if index == 0 { poses } else { LAST_CROWD };
                    // In *Super Street Fighter II* nobody makes them go faster.
                    self.people.push(person(program.at(pose), None, !program.is_super())?);
                }
                Kind::Prop(SCENES) if index == SCENE_OF_COLORS => {}
                Kind::Prop(_)
                | Kind::Actor
                | Kind::Board
                | Kind::Ship
                | Kind::Drop
                | Kind::Water
                | Kind::Torch(_) => {
                    let walks = object.kind == Kind::Prop(PROPS) && index == PROP_WALKS;
                    let (pose, other) = match object.kind {
                        Kind::Prop(poses) if walks => {
                            let pose =
                                Pose::read(program, entry(program, program.at(poses), index)?)?;
                            (pose, Some(Other::Walker(object.flipped.into())))
                        }
                        Kind::Actor => (Pose::default(), Some(Other::Actor(actors))),
                        Kind::Prop(SCENES) if SCENES_IN_FIGHT.contains(&index) => {
                            (Pose::default(), Some(Other::Actor(actors)))
                        }
                        Kind::Torch(_) => (Pose::read(program, program.at(TORCH))?, None),
                        Kind::Board if index == THROWER.0 => {
                            (Pose::read(program, program.at(THROWER.1))?, Some(Other::Thrower))
                        }
                        Kind::Board if index == DIGIT => {
                            let pose = Pose::read(program, entry(program, program.at(DIGITS), 0)?)?;
                            (pose, Some(Other::Digit(object.number)))
                        }
                        Kind::Board => (Pose::read(program, program.at(BOARD))?, None),
                        Kind::Prop(poses) => {
                            (Pose::read(program, entry(program, program.at(poses), index)?)?, None)
                        }
                        Kind::Ship => (Pose::default(), Some(Other::Ship)),
                        Kind::Water => (Pose::default(), Some(Other::Water)),
                        _ => (Pose::default(), None),
                    };
                    actors += usize::from(matches!(other, Some(Other::Actor(_))));
                    // They fall on the line where they start.
                    let line = if object.kind == Kind::Drop { position.1 as u16 } else { line };
                    let at_random = object.kind == Kind::Prop(THINGS) && index == THING_AT_RANDOM;
                    let drop = (object.kind == Kind::Drop).then_some(drops);
                    drops += usize::from(drop.is_some());
                    let waits = object.kind == Kind::Prop(SCENES) && index == SCENE_WAITS;
                    self.props.push(Prop {
                        pose,
                        position,
                        layer,
                        line,
                        depth,
                        other,
                        drop,
                        lights: (object.kind == Kind::Prop(PROPS) && index == PROP_LIGHTS)
                            .then(Lights::default),
                        at_random,
                        shift: 0,
                        rises: object.kind == Kind::Prop(PROPS) && index == PROP_RISES,
                        lift: 0,
                        near: true,
                        faces_right: false,
                        blinks: false,
                        waits,
                        timer: (matches!(object.kind, Kind::Torch(_))
                            || object.kind == Kind::Prop(SCENES) && other.is_none()
                            || program.is_super()
                                && object.kind == Kind::Prop(PROPS)
                                && index == PROP_MOVES
                            || other == Some(Other::Thrower))
                        // One that waits does not count the step in which it comes.
                        .then(|| pose.duration.saturating_add((!waits).into())),
                    });
                }
                Kind::Breakable(_) | Kind::Fight => {}
            }
        }
        Ok(())
    }

    /// One of the props that depend on the barrels.
    fn follow_barrels(
        &mut self,
        program: &Program,
        i: usize,
        barrels: BrokenBarrels,
    ) -> Result<(), DataError> {
        let (before, blink) = &mut self.barrels;
        let prop = &mut self.props[i];
        match prop.other {
            Some(Other::Thrower) if barrels.jumped => {
                prop.pose = Pose::read(program, program.at(THROWER.1))?;
                prop.timer = Some(prop.pose.duration);
            }
            Some(Other::Digit(number)) => {
                let player = usize::from(number / 2 % 2);
                let count = barrels.broken[player];
                if before[player] != count {
                    (before[player], blink[player]) = (count, DIGIT_STEPS);
                }
                prop.blinks = blink[player] > 0 && barrels.clock & 2 == 0;
                blink[player] = blink[player].saturating_sub(1);
                let digit = if number.is_multiple_of(2) { count / 10 } else { count % 10 };
                prop.pose = Pose::read(program, entry(program, program.at(DIGITS), digit)?)?;
            }
            _ => {}
        }
        Ok(())
    }

    /// Goes on, after a step of the fight that left the camera there. `quake` says if there is an
    /// [earthquake](crate::fight::Fight::has_quake). People cheer from the pose of the winner on.
    /// The last ones are those of the [fight](crate::fight::Fight::shown).
    pub fn step(
        &mut self,
        program: &Program,
        camera: (i16, i16),
        quake: bool,
        cheering: bool,
        Shown {
            sprite_colors,
            performers,
            driven,
            actors,
            colors_turn,
            shifts,
            ship,
            water,
            drops,
            walkers,
            broken,
            noticed,
            camera_y,
            wreck,
            broken_barrels,
            drums,
        }: Shown,
    ) -> Result<(), DataError> {
        self.before = [0, 1, 2].map(|layer| self.camera_of(layer));
        let starts = cheering && !self.cheering;
        self.cheering |= cheering;
        if starts && self.layout.shines {
            for number in SHINES {
                // In *Champion Edition* they start one step later.
                let wait = if program.is_champion() { 2 } else { 1 };
                self.cycles.push(Cycle::new(program, number, wait)?);
            }
        }
        for cycle in &mut self.cycles {
            cycle.step(program, self.number, &mut self.palettes)?;
        }
        if self.number == CAMMY {
            let first = entry(program, program.at(AURORA), self.aurora_turn)?;
            let lines = (first..).step_by(2).take(AURORA_LINES);
            self.aurora =
                lines.map(|at| word(program, at).map(i32::from)).collect::<Result<_, _>>()?;
            self.aurora_turn = (self.aurora_turn + 1) % AURORA_TURNS;
        }
        for flicker in &mut self.flickers {
            for (kind, number, colors) in flicker.step(program)? {
                match kind.checked_sub(1) {
                    Some(layer) => self.palettes[layer][number] = colors,
                    None => dye(&mut self.sprite_colors, number, colors),
                }
            }
        }
        if let Some((number, colors)) = sprite_colors {
            let address = program.at(SIGN_COLORS) + 32 * u32::from(colors);
            let colors = palette::read(program, address)?;
            dye(&mut self.sprite_colors, number.into(), colors);
        }
        if let Some(turn) = colors_turn.filter(|&turn| turn != self.colors_turn) {
            self.colors_turn = turn;
            for number in 0..16 {
                self.palettes[1][16 + usize::from(number)] =
                    palette::stage_layer_one(program, self.number, 1, 16 + (number + turn) % 16)?;
            }
        }
        for (at, now) in (program.at(BROKEN_LAMPS)..).step_by(4).zip(broken) {
            let lamp = ((at - program.at(BROKEN_LAMPS)) / 4) as usize;
            if now && !self.broken[lamp] {
                self.broken[lamp] = true;
                let position = (word(program, at)? as i16, word(program, at + 2)? as i16);
                let (table, size, own) = BROKEN_LAMP;
                self.draw_tiles(program, position, 0, (program.at(table), size, own))?;
            }
        }
        // The last ones go first, and some share a piece of the drawing.
        for i in (0..self.people.len()).rev() {
            let Person { cheering, faster, moves, lamp, position, driven: number, waits, .. } =
                self.people[i];
            if let Some(animation) = number.and_then(|number| driven.get(number)) {
                self.people[i].animation = *animation;
                self.draw_person(program, i)?;
                continue;
            }
            // It sees who wins one step later.
            if waits && (starts || !self.cheering) {
                continue;
            }
            let starts = match lamp {
                Some(lamp) if noticed[lamp] => {
                    (self.people[i].lamp, self.people[i].cheering) = (None, None);
                    true
                }
                Some(_) if program.is_super() => false,
                Some(_) => continue,
                None => starts,
            };
            if starts && let Some(first) = cheering {
                self.people[i].animation = Animation::start(program, first)?;
                self.people[i].position = moves.unwrap_or(position);
                self.draw_person(program, i)?;
                continue;
            }
            if self.people[i].animation.pose == 0 {
                continue;
            }
            for _ in 0..if faster && self.cheering { 2 } else { 1 } {
                self.people[i].animation.step(program)?;
                self.draw_person(program, i)?;
            }
        }
        for one in performers {
            if one.animation.changed {
                self.draw_pose(program, one.position, one.far, one.animation.pose)?;
            }
            if let Some(y) = one.sky_y {
                self.sky.1 = i32::from(y) << 16;
            }
        }
        for (number, now) in drums.into_iter().enumerate() {
            if let Some(now) = now
                && self.drums[number] != Some(now)
            {
                self.drums[number] = Some(now);
                self.draw_drum(program, number, now)?;
            }
        }
        if wreck && !self.wrecked {
            self.wrecked = true;
            self.sky.1 = WRECK << 16;
        }
        self.performers.clear();
        self.performers.extend_from_slice(performers);
        for (prop, shift) in self.props.iter_mut().filter(|prop| prop.at_random).zip(shifts) {
            prop.shift = *shift;
        }
        // They, like the people, are looked for before the camera moves.
        for i in 0..self.props.len() {
            if self.props[i].rises {
                self.props[i].lift = (camera_y + i16::from(program.is_super())) / 2;
            }
            if let Some(Other::Walker(number)) = self.props[i].other
                && let Some(walker) = walkers.get(number)
            {
                self.props[i].pose = walker.pose;
                self.props[i].position.0 = walker.pixel_x();
                self.props[i].faces_right = walker.faces_right;
            }
            if let Some(Other::Actor(number)) = self.props[i].other
                && let Some(actor) = actors.get(number)
            {
                self.props[i].pose = actor.pose;
                if let Some(at) = actor.position {
                    self.props[i].position = at;
                }
                self.props[i].faces_right = actor.faces_right;
            }
            if let Some(barrels) = broken_barrels {
                self.follow_barrels(program, i, barrels)?;
            }
            let ((x, y), camera) = self.place(&self.props[i]);
            let near = (-0x40..=0x1C0).contains(&(x - camera.0))
                && (-0x40..=0x140).contains(&(y - camera.1));
            // The ship and the water, if they are there, are always drawn.
            let still = self.props[i].waits && !self.cheering;
            if let Some(timer) = self.props[i].timer.as_mut().filter(|_| !still) {
                *timer -= 1;
                if *timer == 0 {
                    let pose = Pose::read(program, self.props[i].pose.next(program)?)?;
                    (self.props[i].timer, self.props[i].pose) = (Some(pose.duration), pose);
                }
            }
            let pose = match self.props[i].other {
                None
                | Some(Other::Walker(_) | Other::Thrower | Other::Digit(_) | Other::Actor(_)) => {
                    None
                }
                Some(Other::Ship) => Some(ship),
                Some(Other::Water) => Some(water.and_then(Water::pose)),
            };
            self.props[i].near = match pose {
                None => near && !self.props[i].is_other_digit(program, broken_barrels),
                Some(None) => false,
                Some(Some(pose)) => {
                    self.props[i].pose = *pose;
                    true
                }
            };
            if let Some(drop) = self.props[i].drop {
                match drops.get(drop).and_then(Droplet::shown) {
                    Some((pose, height)) => {
                        self.props[i].pose = *pose;
                        self.props[i].position.1 = height;
                    }
                    None => self.props[i].near = false,
                }
            }
            if self.cheering
                && let Some(lights) = &mut self.props[i].lights
            {
                let number = lights.next;
                lights.step();
                if program.is_super() && lights.next != number {
                    let at = program.at(LIGHTS_COLORS) + 32 * SUPER_LIGHTS[number % 4];
                    dye(&mut self.sprite_colors, LIGHTS_PALETTE, palette::read(program, at)?);
                }
            }
        }
        let water = water.and_then(Water::drawn);
        let bath = self.props.iter().find(|prop| prop.other == Some(Other::Water));
        if let (Some(drawing), Some(&Prop { position, .. })) = (water, bath)
            && self.is_near(position, false)
        {
            let at = program.at(WATER)
                + u32::from(word(program, program.at(WATER) + u32::from(drawing))?);
            self.draw_tiles(program, position, 1, (at, WATER_SIDES, false))?;
        }
        let height = ship.map_or(0, |pose| (pose.flags & 0xF) as i16);
        self.follow(camera, quake, height);
        Ok(())
    }

    /// The layers go with the camera. In the stage of Cammy it also happens in the frames of a slow motion without
    /// a step (`0xC310` in *Super Street Fighter II*). `height` is that of the ship.
    pub fn follow(&mut self, camera: (i16, i16), quake: bool, height: i16) {
        if camera.0 != self.camera.0 {
            self.goes_right = camera.0 > self.camera.0;
        }
        self.camera = camera;
        self.line_camera = camera.0;
        self.hidden = self.hidden.saturating_sub(1);
        // For the stage of Cammy it always does.
        if self.turns[self.turn] != camera.0 || self.number == CAMMY {
            self.turns[self.turn] = camera.0;
            self.far_shift =
                ((self.line_shift(self.layout.far, camera.0) >> 16) - LINE_ORIGIN) as i16;
            if let Sky::Line(lines) | Sky::Cage(lines) = self.layout.sky {
                self.sky_shift = ((self.line_shift(lines, camera.0) >> 16) - LINE_ORIGIN) as i16;
            }
        }
        match self.layout.sky {
            Sky::Line(_) | Sky::Cage(_) => self.sky.0 = i32::from(camera.0 + self.sky_shift) << 16,
            Sky::Wind | Sky::Rising(_) if self.calm == 0 => {
                self.sky.0 = self.sky.0.wrapping_add(WIND);
                if let Sky::Rising(end) = self.layout.sky
                    && !self.risen
                    && self.sky.0 >> 16 >= i32::from(end)
                {
                    self.risen = true;
                    self.sky.1 = RISEN << 16 | self.sky.1 & 0xFFFF;
                }
            }
            Sky::Wind | Sky::Rising(_) | Sky::Still => {}
        }
        if self.cage.as_mut().is_some_and(Cage::falls) {
            if self.cage.take().is_some_and(|cage| cage.speed < Cage::LOWEST) {
                self.quake_steps = Quake::CAGE_STEPS;
            }
            self.sky.1 = i32::from(self.level) << 16;
        }
        self.raise_sky(camera.1, quake);
        if let Some(cage) = &self.cage {
            self.sky.1 = cage.height;
        }
        self.calm = self.calm.saturating_sub(1);
        self.turn = (self.turn + 1) % self.turns.len();
        // The original moves the layer when the ground does, and does not look at the ship then.
        let far_y = if self.is_shaken() && self.layout.far_rise.is_none() {
            self.far.1 + if self.layout.shakes.1 { Quake::HEIGHT } else { 0 }
        } else if self.layout.far_rise.is_some() {
            (self.far_height >> 16) as i16
        } else {
            camera.1 - height
        };
        let far_x = if self.layout.far_is_still { self.far.0 } else { camera.0 + self.far_shift };
        self.far = self.fixed_far.unwrap_or((far_x, far_y));
        self.load_columns();
    }

    /// Follows the camera in a frame without a step of the fight. An earthquake does not go on in it.
    pub fn wait(&mut self, camera: (i16, i16)) {
        if self.quake == 0 {
            self.follow(camera, false, 0);
        }
    }

    /// The original has room for less than a stage, and writes again a column that is far from the
    /// screen every time that the camera reaches another one (`0x8404A`). If there was somebody
    /// there, their tiles are lost until their next pose.
    fn load_columns(&mut self) {
        for (i, x) in [self.camera.0, self.far.0].into_iter().enumerate() {
            let side = self.empty[i].side();
            let half = x as usize & side != 0;
            if half == self.halves[i] {
                continue;
            }
            self.halves[i] = half;
            let column = x + if self.goes_right { LOADED_RIGHT } else { LOADED_LEFT[i] };
            let column = column as u16 as usize / side;
            for row in 0..self.empty[i].height() / side {
                let empty = self.empty[i].tile_mut(column, row).copied();
                if let (Some(tile), Some(empty)) = (self.layers[i + 1].tile_mut(column, row), empty)
                {
                    *tile = empty;
                }
            }
        }
    }

    /// Whether something is near enough to the screen to draw its tiles (`0x47FC`).
    fn is_near(&self, position: (i16, i16), far: bool) -> bool {
        let camera = if far { self.far } else { self.camera };
        let from_edge = |at: i16, camera: i16| at.wrapping_sub(camera).wrapping_add(0x80) as u16;
        from_edge(position.0, camera.0) <= 0x280 && from_edge(position.1, camera.1) <= 0x200
    }

    /// Draws the new pose of somebody, unless they are far from the screen, so they can come in with
    /// an older one.
    fn draw_person(&mut self, program: &Program, index: usize) -> Result<(), DataError> {
        let Person { position, far, always, animation, .. } = self.people[index];
        if animation.changed && (always || self.is_near(position, far)) {
            self.draw_pose(program, position, far, animation.pose)?;
        }
        Ok(())
    }

    /// Draws a pose with the tiles of a layer (`0x489E`).
    fn draw_pose(
        &mut self,
        program: &Program,
        position: (i16, i16),
        far: bool,
        address: u32,
    ) -> Result<(), DataError> {
        let at = long(program, address + 4)?;
        let sides = (word(program, at)?, word(program, at + 2)?);
        let own_attributes = word(program, at + 4)? != 0;
        self.draw_tiles(program, position, 1 + usize::from(far), (at + 6, sides, own_attributes))
    }

    /// Draws one of the drums that are on the floor (`0x26DBA`).
    fn draw_drum(
        &mut self,
        program: &Program,
        number: usize,
        pose: DrumPose,
    ) -> Result<(), DataError> {
        let place = program.at(DRUM_PLACES) + 4 * number as u32;
        let position = (word(program, place)? as i16, word(program, place + 2)? as i16);
        let table = program.at(DRUM_TILES[usize::from(pose.faces_right)]);
        let tiles = entry(program, table, pose.mark)?;
        self.draw_tiles(program, position, 2, (tiles, DRUM_SIDES, true))
    }

    /// Draws a list of tiles, with so many columns and rows, and with its attributes or with those that
    /// are there.
    fn draw_tiles(
        &mut self,
        program: &Program,
        position: (i16, i16),
        layer: usize,
        (at, sides, own_attributes): (u32, (u16, u16), bool),
    ) -> Result<(), DataError> {
        let codes = if program.is_super() { 0 } else { [SKY_CODES, NEAR_CODES, FAR_CODES][layer] };
        put_tiles(program, &mut self.layers[layer], codes, position, (at, sides, own_attributes))
    }

    /// Position of a line some lines above the middle of the floor, with 16 bits of fraction.
    fn line_shift(&self, lines: i32, camera: i16) -> i32 {
        let distance = i32::from(self.line_center - camera);
        (LINE_ORIGIN << 16) + lines * distance * i32::from(self.line_slope)
    }

    /// Where something that moves with a line, counted like that of a [`Prop`], is now. Nothing if it was
    /// far from the screen when it was `seen`, unless the view is wide.
    pub(crate) fn on_line(&self, x: i16, line: u16, seen: Seen, wide: bool) -> Option<i16> {
        let line = 1023 - i32::from(line);
        let from_edge = seen.x - self.line_from(line, seen.camera) as i16 - seen.camera;
        let near = wide || (-0x40..=0x1C0).contains(&from_edge);
        near.then(|| x - self.line(line) as i16)
    }

    /// How much a line of the second layer is moved.
    fn line(&self, line: i32) -> i32 {
        self.line_from(line, self.line_camera)
    }

    /// The same with the camera there.
    fn line_from(&self, line: i32, camera: i16) -> i32 {
        if line == FLOOR_END {
            return (self.line_shift(self.layout.edge, camera) >> 16) - LINE_ORIGIN;
        }
        (self.line_shift(self.layout.number(line), camera) >> 16) - LINE_ORIGIN
    }

    /// Sprites of the stage, in drawing order: those in front of the players or those behind.
    pub fn objects(&self, program: &Program, depth: Depth) -> Result<Vec<Object>, DataError> {
        let all = self.sprites(program, depth, false)?;
        Ok(all.into_iter().flat_map(|sprite| sprite.objects).collect())
    }

    /// The same, one by one. A wide view has also those that the original does not draw because they are
    /// out of its screen.
    pub fn sprites(
        &self,
        program: &Program,
        depth: Depth,
        wide: bool,
    ) -> Result<Vec<Drawn>, DataError> {
        let mut sprites = Vec::new();
        if self.is_bare {
            return Ok(sprites);
        }
        for prop in self.props.iter().filter(|prop| prop.depth == depth && (wide || prop.near)) {
            self.draw_prop(program, prop, wide, &mut sprites)?;
        }
        Ok(sprites)
    }

    fn draw_prop(
        &self,
        program: &Program,
        prop: &Prop,
        wide: bool,
        list: &mut Vec<Drawn>,
    ) -> Result<(), DataError> {
        // Around the barrels, only the digits wait.
        let waits = match prop.other {
            Some(Other::Digit(_)) => true,
            // The signs of the casino do not.
            Some(Other::Actor(_)) if self.number == BALROG => false,
            _ => self.number != BARRELS,
        };
        // Some have no pose before the first step.
        if (self.hidden == 0 || !waits) && prop.pose.sprite != 0 {
            let (at, camera) = self.place(prop);
            let sprite = Sprite::read(program, prop.pose.sprite)?;
            let second = match prop.other {
                Some(Other::Walker(1)) => Some(WALKER_PALETTE),
                Some(Other::Digit(_)) if prop.blinks => Some(DIGIT_BLINK),
                Some(Other::Digit(_)) => Some(DIGIT_PALETTE),
                _ => None,
            };
            // In *Super Street Fighter II* what changes are the colors.
            let lights = prop.lights.filter(|_| !program.is_super());
            let lights = lights.and_then(|lights| lights.palette);
            let placement = Placement {
                wide,
                palette: lights.or(second),
                flip: prop.faces_right.into(),
                ..Placement::screen(at, camera)
            };
            list.push(sprite.draw(&prop.pose, &placement));
        }
        Ok(())
    }

    /// Column of the original screen where a wide view starts, which is negative. The original
    /// screen is in the middle, except near the ends of the stage: there the view stops where
    /// the drawing ends.
    pub fn wide_left(&self) -> i32 {
        if self.is_narrow() || self.is_bare {
            return (SCREEN.0 as i32 - WIDE_SCREEN.0 as i32) / 2;
        }
        let camera = i32::from(self.camera.0);
        let wall = FLOOR_MIDDLE - WALL;
        let moves = |ending| match ending {
            Ending::Floor => [self.line(wall), self.line(FLOOR_END - 1)],
            Ending::Wall => [self.line(wall); 2],
            Ending::Step => [self.line(FLOOR_MIDDLE - STEP); 2],
            Ending::Far => [i32::from(self.far.0 - self.camera.0); 2],
            Ending::Sky => [(self.sky.0 >> 16) - camera; 2],
        };
        let (left, right) = (moves(self.layout.ending.0), moves(self.layout.ending.1));
        let first = self.layout.ends.0 - camera - left[0].min(left[1]);
        let last = self.layout.ends.1 - camera - right[0].max(right[1]);
        let (extra, wide) = ((WIDE_SCREEN.0 - SCREEN.0) as i32, WIDE_SCREEN.0 as i32);
        (-extra / 2).min(last - wide).max(first)
    }

    /// Whether there is nothing at the sides of what the original shows.
    pub fn is_narrow(&self) -> bool {
        self.layout.ends == BONUS_ENDS
    }

    /// Whether the earthquake has the ground out of its place.
    fn is_shaken(&self) -> bool {
        self.quake > 2 && self.quake <= self.quake_steps && self.quake % 2 == 1
    }

    /// The sky goes up less than the camera, or the same (`0x83932`). An earthquake (`0x1DB56`)
    /// moves the camera in one of every two steps, and then puts back what it moved. When it
    /// starts and when it ends it does so without need, and the sky loses its fraction.
    fn raise_sky(&mut self, camera_y: i16, quake: bool) {
        if !quake && self.quake > 0 {
            self.quake_steps = Quake::STEPS;
        }
        self.quake = if quake { self.quake + 1 } else { 0 };
        let last = self.quake_steps + 1;
        let raised = self.is_shaken();
        if self.quake == 1 || raised {
            self.before_quake = ([self.sky.1 >> 16, self.far_height >> 16], self.level);
        }
        if raised && self.risen {
            self.before_quake.0[0] = RISEN;
        }
        let Layout { shakes, rise, far_rise, .. } = *self.layout;
        let rises = [Some(rise), far_rise];
        let heights = [&mut self.sky.1, &mut self.far_height];
        for (i, (height, rise)) in heights.into_iter().zip(rises).enumerate() {
            let shakes = if i == 0 { shakes.0 } else { shakes.1 };
            if raised {
                *height += if shakes { i32::from(Quake::HEIGHT) << 16 } else { 0 };
                continue;
            }
            let mut level = self.level;
            let shakes = shakes || i == 0 && self.risen;
            if self.quake == 2 || self.quake == last || shakes && (2..last).contains(&self.quake) {
                *height = self.before_quake.0[i] << 16 | *height & 0xFFFF;
                level = self.before_quake.1;
            }
            *height += (i32::from(camera_y - level) << 13) * rise.unwrap_or(0);
        }
        if !raised {
            self.level = camera_y;
        }
    }

    /// Position of something in the stage, and that of the camera for its layer.
    fn place(&self, prop: &Prop) -> ((i16, i16), (i16, i16)) {
        let (mut x, mut y) = prop.position;
        x += prop.shift;
        y += prop.lift;
        if prop.rises && self.is_shaken() {
            y += Quake::HEIGHT;
        }
        if prop.line != 0 && prop.layer == 1 {
            x -= self.line(1023 - i32::from(prop.line)) as i16;
        }
        ((x, y), self.camera_of(prop.layer))
    }

    /// Where the camera is for one of the layers.
    pub(crate) fn camera_of(&self, layer: usize) -> (i16, i16) {
        match layer {
            0 => ((self.sky.0 >> 16) as i16, (self.sky.1 >> 16) as i16),
            1 => self.camera,
            _ => self.far,
        }
    }

    /// Like [`Self::camera_of`], but before the last step. The effects move before the cameras,
    /// and that is when it is decided if they are seen.
    pub(crate) fn camera_before(&self, layer: usize) -> (i16, i16) {
        self.before[layer]
    }

    /// Color of a pixel of the screen, without the sprites. `None` where nothing is drawn. The
    /// columns out of the screen are those of a wider view.
    pub fn pixel(&self, graphics: &[u8], x: i32, y: usize) -> Option<Rgb> {
        let order = match self.layout.split {
            Some((first, Split::Aurora(order))) if y >= first => order,
            _ => self.layout.order,
        };
        let mut behind = order.iter().rev().skip(self.layout.covers.into());
        behind.find_map(|&layer| self.layer_pixel(graphics, layer, x, y))
    }

    /// The same for what the stage has over the sprites.
    pub fn pixel_in_front(&self, graphics: &[u8], x: i32, y: usize) -> Option<Rgb> {
        if self.layout.covers {
            self.layer_pixel(graphics, self.layout.order[2], x, y)
        } else {
            None
        }
    }

    /// Heights are measured from different places in each layer (`0x1736`).
    fn layer_pixel(&self, graphics: &[u8], layer: usize, x: i32, y: usize) -> Option<Rgb> {
        if layer == 0 && !self.has_sky {
            return None;
        }
        let row = (y + SCREEN_ORIGIN.1) as i32;
        let split = self.layout.split.filter(|(first, _)| y >= *first).map(|(_, split)| split);
        let (column, row) = match (layer, split) {
            (0, Some(Split::SkyAsFar(lower))) => {
                (self.far.0.into(), 0x100 - i32::from(self.far.1) + lower + row)
            }
            (0, Some(Split::SkyAsWall)) => {
                let (x, y) = self.camera;
                let shift = self.line(FLOOR_MIDDLE - WALL);
                (i32::from(x) + shift, 0x100 - i32::from(y) + row)
            }
            (0, _) => (self.sky.0 >> 16, 0x100 - (self.sky.1 >> 16) + row),
            (1, None) if matches!(self.layout.split, Some((_, Split::Aurora(_)))) => {
                let above = FLOOR_MIDDLE - 1 - 0x300 - row - AURORA_HEIGHT;
                let wave = usize::try_from(above).ok().and_then(|above| self.aurora.get(above));
                let still = || self.line(0x300 - i32::from(self.camera.1) + row) + LINE_ORIGIN;
                (AURORA_LEFT + wave.copied().unwrap_or_else(still), 0x300 + row)
            }
            (1, _) => {
                let line = 0x300 - i32::from(self.camera.1) + row;
                (i32::from(self.camera.0) + self.line(line), line)
            }
            _ => (i32::from(self.far.0), 0x700 - i32::from(self.far.1) + row),
        };
        let mut column = column + x;
        if layer == 0 && matches!(self.layout.sky, Sky::Rising(_)) && column < SKY_START {
            column = 2 * SKY_START - 1 - column;
        }
        // What the original shows is never touched.
        let is_aside = !(0..SCREEN.0 as i32).contains(&x) && split.is_none();
        let reflected = self.layout.reflected.filter(|(one, _)| *one == layer && is_aside);
        column = match reflected {
            Some((_, (first, _))) if column < first => 2 * first - 1 - column,
            Some((_, (_, end))) if column >= end => 2 * end - 1 - column,
            _ => column,
        };
        let (palette, pen) = self.layers[layer].get(graphics, column, row)?;
        Some(self.palettes[layer][usize::from(palette)][usize::from(pen)])
    }

    /// Shows the people and the lines of the floor as the original does, with a different delay
    /// from the rest: the people as in `people`, and the lines as one step before `lines`. It
    /// is only seen in slow motion, and only the comparison with the original needs it.
    pub fn show_later(&mut self, people: &Self, lines: &Self) {
        self.layers.clone_from(&people.layers);
        self.layers[0].clone_from(&lines.layers[0]);
        self.palettes.clone_from(&people.palettes);
        self.line_camera = lines.turns[(lines.turn + 2) % 4];
    }

    /// The palettes of the sprites that the stage has changed, by their numbers.
    pub fn sprite_colors(&self) -> &[(usize, [Rgb; 16])] {
        &self.sprite_colors
    }

    /// See [`State`].
    pub fn state(&self) -> State {
        State {
            sky_x: self.sky.0,
            sky_y: (self.sky.1 >> 16) as i16,
            far: self.far,
            people: (self.people.iter().map(|person| &person.animation))
                // As the original has them in memory.
                .chain(self.performers.iter().rev().map(|one| &one.animation))
                .filter(|animation| animation.pose != Animation::GONE)
                .map(|animation| (animation.pose, animation.timer))
                .collect(),
        }
    }
}

/// Number of a page of a layer. Each one has two rows of four.
fn page(program: &Program, number: u32, layer: usize, index: usize) -> Result<u32, DataError> {
    let list = long(program, program.at(PAGES[layer]) + 4 * number_in(program, number))?;
    word(program, list + 2 * index as u32).map(u32::from)
}

/// Writes a list of tiles in a layer, with so many columns and rows. This is added to its codes.
pub(crate) fn put_tiles(
    program: &Program,
    layer: &mut TileLayer,
    codes: u16,
    position: (i16, i16),
    (mut at, (columns, rows), own_attributes): (u32, (u16, u16), bool),
) -> Result<(), DataError> {
    // In the layers, y grows downwards.
    let column = position.0 as u16 as usize / layer.side();
    let row = usize::from(!(position.1 as u16)) % layer.height() / layer.side();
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

/// Height of the first layer that shows what is left of the car.
const WRECK: i32 = 0x100;

/// The first layer (`0x84236`).
fn sky(program: &Program, number: u32) -> Result<TileLayer, DataError> {
    sky_pages(program, number, (4, 2))
}

/// The same in the screens of *Super Street Fighter II*, where it has eight rows of eight pages, as the others in
/// [`whole`].
pub(crate) fn whole_sky(program: &Program, number: u32) -> Result<TileLayer, DataError> {
    sky_pages(program, number, (8, 8))
}

fn sky_pages(
    program: &Program,
    number: u32,
    (columns, rows): (usize, usize),
) -> Result<TileLayer, DataError> {
    TileLayer::new(8, (32 * columns, 32 * rows), 0, |column, row| {
        let page = page(program, number, 0, row / 32 * columns + column / 32)?;
        let block = (column % 32 / 4 * 8 + row % 32 / 4) as u32;
        let block = u32::from(word(program, program.at(SKY_PAGES) + 0x80 * page + 2 * block)?);
        let tile = (column % 4 * 4 + row % 4) as u32;
        if program.is_super() {
            // Here the attributes are a whole word.
            let address = program.at(SKY_BLOCKS) + 4 * (16 * block + tile);
            let attributes = word(program, address + 2)?;
            return Ok(Tile { code: word(program, address)?, attributes });
        }
        let address = program.at(SKY_BLOCKS) + SKY_BLOCK_BYTES * block + 3 * tile;
        let raw = program.bytes::<3>(address).ok_or(DataError { address })?;
        Ok(Tile { code: u16::from_be_bytes([raw[0], raw[1]]), attributes: raw[2].into() })
    })
}

/// The second layer (`0x83ECC`), whose pages are in its lower half.
pub(crate) fn near(program: &Program, number: u32) -> Result<TileLayer, DataError> {
    TileLayer::new(16, (64, 32), 0x200, |column, row| {
        let page = page(program, number, 1, row / 16 * 4 + column / 16)?;
        let tile = (column % 16 * 16 + row % 16) as u32;
        let address = program.at(NEAR_PAGES) + 0x400 * page + 4 * tile;
        Ok(Tile { code: word(program, address)?, attributes: word(program, address + 2)? })
    })
}

/// The third layer (`0x83F10`), of which only one of the two rows of pages is seen: the second one in the
/// stages.
pub(crate) fn far(program: &Program, number: u32, pages: usize) -> Result<TileLayer, DataError> {
    TileLayer::new(32, (32, 8), 0x700, |column, row| {
        let page = page(program, number, 2, 4 * pages + column / 8)?;
        let tile = (column % 8 * 8 + row) as u32;
        let address = program.at(FAR_PAGES) + 0x100 * page + 4 * tile;
        Ok(Tile { code: word(program, address)?, attributes: word(program, address + 2)? })
    })
}

/// The second or the third layer of the endings (`0x842F6`), with eight rows of eight pages. What there is at
/// the height `y` is in the row `0x7FF - y`.
pub(crate) fn whole(program: &Program, number: u32, layer: usize) -> Result<TileLayer, DataError> {
    const PAGES_IN_LAYER: usize = 8;
    // Pages of 256 pixels.
    let (side, pages) =
        if layer == 1 { (16, program.at(NEAR_PAGES)) } else { (32, program.at(FAR_PAGES)) };
    let tiles = 256 / side;
    let size = PAGES_IN_LAYER * tiles;
    TileLayer::new(side, (size, size), 0, |column, row| {
        let page = page(program, number, layer, row / tiles * PAGES_IN_LAYER + column / tiles)?;
        let tile = (column % tiles * tiles + row % tiles) as u32;
        let address = pages + 4 * (tiles * tiles) as u32 * page + 4 * tile;
        Ok(Tile { code: word(program, address)?, attributes: word(program, address + 2)? })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stages_of_super_keep_our_numbers() {
        assert_eq!([0, 11, 16, 18, 12, 15].map(from_super), [0, 11, 12, 14, 16, 19]);
        let mut all: Vec<_> = (0..19).map(from_super).collect();
        all.sort_unstable();
        all.dedup();
        assert_eq!(all.len(), 19);
    }
    use alloc::vec;

    /// Somebody of the second layer, and a post on the line 100 of the floor.
    fn program() -> Program {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(STARTS.0 + 12 * BLANKA, &[0x100, 0, 0x1C0, 0, 0x1C0, 0]);
        put(LINE_CENTERS.0 + 2 * BLANKA, &[0x1C0]);
        put(LINE_SLOPES.0 + 2 * BLANKA, &[0x100]);
        put(OBJECTS.0 + 4 * BLANKA, &[0, 0x4000]);
        put(0x4000, &[1]);
        put(0x4002, &[0x0800, 0x0800, 0, 0, 0x200, 0x80]);
        put(0x400E, &[0x0803, 0x3300, 0x0002, 100, 0x1F0, 0]);
        // In Ryu's, nothing.
        put(STARTS.0, &[0, 0, 0x1C0, 0, 0x1C0, 0]);
        put(OBJECTS.0, &[0, 0x4100]);
        put(0x4102, &[0x0800, 0x1100]);
        // Two poses that repeat, of 1x1 tiles, and one to cheer.
        put(PEOPLE.0, &[0x100]);
        put(PEOPLE.0 + 0x100, &[2, 0, 0, 0x5000, 1, LAST, 0, 0x5010, 0, PEOPLE.0 as u16 + 0x100]);
        put(PEOPLE_CHEERING.0, &[0x200]);
        put(PEOPLE_CHEERING.0 + 0x200, &[9, LAST, 0, 0x5000]);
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
    fn a_line_moves_more_the_farther_that_it_is_from_the_middle_of_the_floor() {
        let mut data = vec![0; 0x9_0000];
        let mut put = |at: u32, word: u16| {
            data[at as usize..][..2].copy_from_slice(&word.to_be_bytes());
        };
        put(LINE_CENTERS.0 + 2 * GUILE, 448);
        put(LINE_SLOPES.0 + 2 * GUILE, 0x200);
        let program = Program::new(data);
        let moved = |line: i32, camera| line_of(&program, GUILE, (1023 - line) as u16, camera);
        let line = FLOOR_MIDDLE - 9;
        let expected =
            |camera: i32| ((GUILE_LAYOUT.number(line) * (448 - camera) * 0x200) >> 16) as i16;
        assert_eq!(moved(line, 448), Ok(0));
        for camera in [256, 640] {
            assert_ne!(expected(camera), 0);
            assert_eq!(moved(line, camera as i16), Ok(expected(camera)));
        }
        assert_eq!(moved(line, 256).unwrap().signum(), -moved(line, 640).unwrap().signum());
    }

    #[test]
    fn people_move_and_then_cheer() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        let mut codes = Vec::new();
        for _ in 0..6 {
            codes.push((person(&mut stage).code - NEAR_CODES, stage.state().people[0].1));
            stage.step(&program, (0x1C0, 0), false, false, Shown::default()).unwrap();
        }
        assert_eq!(codes, [(5, 3), (5, 2), (5, 1), (6, 1), (5, 2), (5, 1)]);
        assert_eq!(person(&mut stage).attributes, 3);
        stage.step(&program, (0x1C0, 0), false, true, Shown::default()).unwrap();
        assert_eq!(stage.state().people, [(PEOPLE_CHEERING.0 + 0x200, 9)]);
        stage.step(&program, (0x1C0, 0), false, false, Shown::default()).unwrap();
        assert_eq!(stage.state().people[0].1, 8, "they do not stop");
    }

    #[test]
    fn colors_change_in_turns() {
        // The cycle 2: the palette 15 of the second layer is the 11, the 12 and again, every 2 steps.
        const LAYER: usize = 0xC_5000;
        let mut data = vec![0; 0x10_0000];
        for (table, value) in CYCLES.iter().zip([2, 15, 2, 0]) {
            data[table.0 as usize + 2] = value;
        }
        data[CYCLES[3].0 as usize + 4..][..2].copy_from_slice(&[0, 0x40]);
        data[CYCLES[3].0 as usize + 0x40..][..3].copy_from_slice(&[11, 12, 0xFF]);
        for number in [11, 12] {
            data[LAYER + 0x400 * HONDA as usize + 32 * number + 1] = number as u8;
        }
        let program = Program::new(data);
        let expected = [11, 12].map(|number| crate::palette::decode_color(0xF000 + number));
        let mut palettes = [(); 3].map(|()| vec![[[0; 3]; 16]; 32]);
        let mut cycle = Cycle::new(&program, 2, 1).unwrap();
        let colors: Vec<_> = (0..5)
            .map(|_| {
                cycle.step(&program, HONDA, &mut palettes).unwrap();
                palettes[1][15][0]
            })
            .collect();
        assert_eq!(colors, [0, 0, 1, 1, 0].map(|i| expected[i]));
    }

    #[test]
    fn a_sign_changes_its_colors() {
        let mut lights = Lights::default();
        let palettes: Vec<_> = (0..60)
            .map(|_| {
                lights.step();
                lights.palette.unwrap()
            })
            .collect();
        assert_eq!([0, 10, 20, 30, 40].map(|i| palettes[i]), [0x1F, 0x1F, 0x1E, 0x1F, 0x1D]);
        assert_eq!((palettes[19], palettes[29]), (0x1F, 0x1E));
    }

    #[test]
    fn the_sky_starts_again_from_the_bottom() {
        let mut stage = Stage::new(&program(), RYU, true, 448).unwrap();
        let mut step = |camera, quake| {
            stage.step(&program(), camera, quake, false, Shown::default()).unwrap();
            let State { sky_x, sky_y, far, .. } = stage.state();
            (sky_x >> 16, sky_y, far.1)
        };
        // The first layer goes up half as much as the camera, and the third one three quarters.
        assert_eq!(step((0x1C0, 8), false), (0, 4, 6));
        let steps = (0..).take_while(|_| step((0x1C0, 8), false).0 < 0x1FF).count();
        assert_eq!(steps, 4 * 0x1FF - 3);
        let sky: Vec<_> = (0..5).map(|_| step((0x1C0, 8), false)).collect();
        assert_eq!((sky[2], sky[3]), ((0x1FF, 4, 6), (0x200, 0x100, 6)));
        // An earthquake puts it back there.
        assert_eq!(step((0x1C0, 0), false).1, 0xFC);
        let shaken: Vec<_> = (0..4)
            .map(|i| step((0x1C0, if i == 2 { Quake::HEIGHT } else { 0 }), true))
            .map(|(_, sky, far)| (sky, far))
            .collect();
        assert_eq!(shaken, [(0xFC, 0), (0xFC, 0), (0xFC, 3), (0x100, 0)]);
    }

    #[test]
    fn people_far_from_the_screen_are_not_drawn() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        for _ in 0..3 {
            stage.step(&program, (0x300, 0), false, false, Shown::default()).unwrap();
        }
        assert_eq!((stage.state().people[0].1, person(&mut stage).code), (1, NEAR_CODES + 5));
    }

    #[test]
    fn each_part_moves_at_its_own_pace() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        let post = |stage: &Stage| stage.objects(&program, Depth::Front).unwrap()[0].x;
        // It is not seen at once.
        for _ in 0..2 {
            assert!(stage.objects(&program, Depth::Front).unwrap().is_empty());
            stage.step(&program, (0x1C0, 0), false, false, Shown::default()).unwrap();
        }
        assert!(stage.objects(&program, Depth::Back).unwrap().is_empty());
        assert_eq!((stage.state().sky_x, post(&stage)), (0x100_C000, 0x1F0 - 0x1C0 + 0x40));
        // 64 pixels to the left. A line moves 1/256 more than the next one: the middle does
        // not, the third layer is 24 lines above it, and the post 61.
        stage.step(&program, (0x180, 13), false, false, Shown::default()).unwrap();
        assert_eq!((stage.line(FLOOR_MIDDLE), stage.line(FLOOR_MIDDLE - 8)), (0, 2));
        assert_eq!((stage.line(FLOOR_MIDDLE + 8), stage.line(0)), (-2, 10));
        let state = stage.state();
        assert_eq!((state.far, state.sky_y), ((0x180 + 6, 13), 6));
        assert_eq!(post(&stage), 0x1F0 - 0x180 + 0x40 - 10);
        // When the camera comes back from far, it appears one step later.
        for (camera, seen) in [(0x260, 0), (0x1C0, 0), (0x1C0, 1)] {
            stage.step(&program, (camera, 0), false, false, Shown::default()).unwrap();
            assert_eq!(stage.objects(&program, Depth::Front).unwrap().len(), seen);
        }
    }

    #[test]
    fn the_sky_loses_its_fraction_when_the_ground_shakes() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        let mut step = |height, quake| {
            stage.step(&program, (0x1C0, height), quake, false, Shown::default()).unwrap();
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
    fn an_earthquake_does_not_go_on_without_a_step() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        stage.wait((0x1C0, 5));
        assert_eq!(stage.state().far.1, 5);
        stage.step(&program, (0x1C0, 5), true, false, Shown::default()).unwrap();
        let shaken = stage.quake;
        assert!(shaken > 0);
        stage.wait((0x1C0, 9));
        assert_eq!((stage.quake, stage.state().far.1), (shaken, 5));
    }

    #[test]
    fn the_sky_waits_in_the_next_rounds() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, false, 448).unwrap();
        let mut sky = Vec::new();
        for _ in 0..5 {
            stage.step(&program, (0x1C0, 0), false, false, Shown::default()).unwrap();
            sky.push(stage.state().sky_x - 0x100_0000);
        }
        assert_eq!(sky, [0, 0, 0, WIND, 2 * WIND]);
    }

    #[test]
    fn the_sky_of_guile_moves_with_the_camera() {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(STARTS.0 + 12 * GUILE, &[0x1C0, 0, 0x1C0, 0, 0x1C0, 0]);
        put(LINE_CENTERS.0 + 2 * GUILE, &[0x1C0]);
        put(LINE_SLOPES.0 + 2 * GUILE, &[0x100]);
        // Two crates, which are not of the stage but of the fight.
        put(OBJECTS.0 + 4 * GUILE, &[0, 0x4000]);
        put(0x4000, &[1, 0x0600, 0x0701, 0, 0, 0x3A0, 0x28, 0x0600, 0x0700, 0, 0, 0x160, 0x28]);
        let program = Program::new(data);
        let found = crates(&program, GUILE).unwrap();
        assert_eq!(
            found,
            [
                (Breakable::Crate, (0x3A0, 0x28), true, 0),
                (Breakable::Crate, (0x160, 0x28), false, 0)
            ]
        );
        let mut stage = Stage::new(&program, GUILE, true, 448).unwrap();
        // 64 pixels to the left. The sky is 42 lines above the middle of the floor.
        for _ in 0..4 {
            stage.step(&program, (0x180, 8), false, false, Shown::default()).unwrap();
        }
        let state = stage.state();
        assert_eq!((state.sky_x >> 16, state.sky_y, state.far), (0x180 + 10, 4, (0x180 + 2, 8)));
        // What flies there is seen or not from where they were in the step before.
        stage.step(&program, (0x181, 8), false, false, Shown::default()).unwrap();
        assert_eq!(stage.camera_before(2), (0x180 + 2, 8));
        assert_eq!((stage.camera_before(0).0, stage.camera_before(1)), (0x180 + 10, (0x180, 8)));
        assert_eq!(stage.camera_of(1), (0x181, 8));
        // The wall moves as a block, and the ceiling does not.
        let lines = [FLOOR_MIDDLE - 26, 900, 832, 800].map(|line| stage.line(line));
        assert_eq!(lines, [6, 6, 6, -2]);
        // In an earthquake, all of it goes up and down.
        let mut step = |height| {
            stage.step(&program, (0x180, height), true, false, Shown::default()).unwrap();
            stage.state().sky_y
        };
        assert_eq!([step(8), step(8), step(11), step(8), step(11)], [4, 4, 7, 4, 7]);
    }
    #[test]
    fn champion_edition_hides_what_was_the_palm_tree_of_sagat() {
        let shown = |program: Program| {
            let layout = layout_of(&program, SAGAT);
            (layout.order, layout.covers)
        };
        assert_eq!(shown(Program::new(vec![0; 16])), ([0, 1, 2], true));
        assert_eq!(shown(Program::champion(vec![0; 16])), ([2, 0, 1], false));
    }

    #[test]
    fn the_first_layer_of_zangief_covers_the_rest() {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(STARTS.0 + 12 * ZANGIEF, &[0x1C0, 0, 0x1C0, 0, 0x1C0, 0]);
        put(LINE_CENTERS.0 + 2 * ZANGIEF, &[0x1C0]);
        put(LINE_SLOPES.0 + 2 * ZANGIEF, &[0x100]);
        // Somebody with two poses.
        put(OBJECTS.0 + 4 * ZANGIEF, &[0, 0x4000]);
        put(0x4000, &[0, 0x0800, 0x0400, 0, 0, 0x200, 0x80]);
        put(0xE7F4, &[12, 0, 0, 0x5000, 12, LAST, 0, 0x5000, 0, 0xE7F4]);
        put(0x5000, &[1, 1, 0, 5]);
        let program = Program::new(data);
        let mut stage = Stage::new(&program, ZANGIEF, true, 448).unwrap();
        // Every plane of every tile is full, so all the pixels have the pen 0.
        let graphics = vec![0; crate::video::LAYER_GRAPHICS + 0x1000];
        assert!(stage.pixel_in_front(&graphics, 0, 0).is_some());
        assert!(stage.pixel(&graphics, 0, 0).is_some(), "the others are still behind");
        // It is nearer than the floor, and goes up as much as the camera.
        for _ in 0..4 {
            stage.step(&program, (0x180, 8), false, false, Shown::default()).unwrap();
        }
        assert_eq!((stage.state().sky_x >> 16, stage.state().sky_y), (0x180 - 6, 8));
        // Who watches the fight goes twice as fast when somebody wins.
        assert_eq!(stage.state().people, [(0xE7F4, 9)]);
        for _ in 0..4 {
            stage.step(&program, (0x180, 8), false, true, Shown::default()).unwrap();
        }
        assert_eq!(stage.state().people, [(0xE7F4, 1)]);
    }

    #[test]
    fn people_are_lost_when_the_camera_writes_their_column_again() {
        let program = program();
        let mut stage = Stage::new(&program, BLANKA, true, 448).unwrap();
        // Somebody who does not move for long.
        stage.people[0].animation.timer = 100;
        stage.layers[1].tile_mut(0x20, 23).unwrap().code = 0x1234;
        // Going to the left, the column 0x200 is written at 0x29F.
        for x in (0x290..0x2B0).rev() {
            stage.step(&program, (x, 0), false, false, Shown::default()).unwrap();
        }
        assert_eq!(person(&mut stage).code, 0);
    }

    #[test]
    fn super_has_its_stages_in_another_order() {
        let (old, new) = (Program::new(vec![]), Program::super_game(vec![]));
        let numbers = [VEGA, 12, 14, CAMMY, DEE_JAY];
        assert_eq!(numbers.map(|number| number_in(&old, number)), numbers);
        assert_eq!(numbers.map(|number| number_in(&new, number)), [VEGA, 16, 18, 12, 15]);
    }

    #[test]
    fn super_counts_the_places_that_the_things_of_a_stage_take() {
        let mut data = vec![0; 0x10_0000];
        let list = Program::super_game(vec![]).at(OBJECTS) as usize & 0xFF_FFFF;
        data[list + 4 * 12..][..4].copy_from_slice(&0x4000_u32.to_be_bytes());
        // Three of them, and one is only colors.
        data[0x4001] = 2;
        for (number, kind) in [8, 0xA, 8].into_iter().enumerate() {
            data[0x4002 + OBJECT_BYTES as usize * number] = kind;
        }
        assert_eq!(places(&Program::super_game(data), CAMMY), 2);
    }

    #[test]
    fn some_palettes_flicker_together() {
        const LISTS: usize = 0x9_8F4A;
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: usize, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(LISTS, &[0x10]);
        let again = [(LISTS + 0x10) as u32 >> 16, (LISTS + 0x10) as u32 & 0xFFFF].map(|w| w as u16);
        put(LISTS + 0x10, &[2, 0, 0x5000, 1, 0, 0x6000, 0, again[0], again[1]]);
        // The first palettes are of the sprites, and the others of the second layer.
        put(0x5000, &[0x001C, 0x0F00]);
        put(0x5000 + 34, &[0xFF00]);
        put(0x6000, &[0x0203, 0x000F]);
        put(0x6000 + 34, &[0xFF00]);
        let program = Program::super_game(data);
        let mut flicker = Flicker::new(&program, 0).unwrap();
        let mut step = || {
            let all = flicker.step(&program).unwrap();
            all.into_iter()
                .map(|(kind, number, colors)| (kind, number, colors[0]))
                .collect::<Vec<_>>()
        };
        assert_eq!(step(), []);
        assert_eq!(step(), [(2, 3, [0, 0, 255])]);
        // It starts again, and then it has all its steps.
        assert_eq!(step(), [(0, 0x1C, [255, 0, 0])]);
        assert_eq!(step(), []);
        assert_eq!(step(), [(2, 3, [0, 0, 255])]);
    }

    #[test]
    fn the_cage_waits_and_then_falls_faster_and_faster() {
        let mut cage = Cage::START;
        for _ in 0..30 {
            assert!(!cage.falls());
        }
        assert_eq!(cage.height, 0x100 << 16);
        assert!(!cage.falls());
        let first = cage.height;
        assert!(!cage.falls());
        assert_eq!(cage.height - first, 2 * (first - (0x100 << 16)));
        let steps = 3 + (0..200).take_while(|_| !cage.falls()).count();
        // 0x30 << 8, added more times each step, up to 0x100 pixels.
        assert_eq!(steps, 52);
    }

    #[test]
    fn the_cage_is_down_in_the_other_rounds() {
        let mut cage = Cage::DOWN;
        let steps = (0..200).take_while(|_| !cage.falls()).count();
        assert_eq!((steps, cage.height >= Cage::LOWEST), (usize::from(CALM), true));
        // Unlike the one that falls, it does not shake the ground.
        assert!(cage.speed >= Cage::LOWEST);
        let mut falling = Cage::START;
        while !falling.falls() {}
        assert!(falling.speed < Cage::LOWEST);
    }
}
