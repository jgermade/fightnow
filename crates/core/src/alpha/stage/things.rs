//! The things of the stages: whoever looks at the fight, birds, lights, water... Each kind goes in its own way (`0x3360E`).

use super::{Around, Ending, MIDDLE, Mode, Stage, byte, long, word};
use crate::{DataError, alpha::fight::Random, rom::Memory};
use alloc::vec::Vec;

/// Which things each stage has (`0x1A5E8`).
const LISTS: u32 = 0x1_A644;
/// Bytes of each one.
const RECORD: u32 = 16;
/// The animations of each stage (`0xAD566`).
const ANIMATIONS: u32 = 0x2E_D7AE;
/// Those of tiles, for each layer.
const TILE_ANIMATIONS: [u32; 3] = [0x3B_2E54, 0x3B_3344, 0x3C_7624];
/// Where the tables with palettes for the animations are (`0x1B788`), and how many of the first ones have an offset for each
/// stage.
const PALETTES: u32 = Memory::encrypted(0x1_B788);
const BY_STAGE: u16 = 0x10;
/// The animations with the colors of each side of a stage.
const COLORS_OF_SIDES: u32 = 0xA_F3E0;
/// How far the second one is of the things that are twice.
const AWAY: i32 = 0x200 << 16;

/// The kinds of thing, as the ROM numbers them.
mod kind {
    /// It has an animation, and nothing else.
    pub const PLAIN: u8 = 0x00;
    /// The same, but it changes with [`Mode::Other`](super::Mode::Other).
    pub const CHANGING: u8 = 0x01;
    /// It is nearer or farther than the layers.
    pub const AT_ITS_PACE: u8 = 0x02;
    /// There is something else when the other side is seen.
    pub const TWO_SIDES: u8 = 0x03;
    /// An animation of colors.
    pub const COLORS: u8 = 0x04;
    /// One of tiles.
    pub const TILES: u8 = 0x05;
    /// It goes up and down with the third layer.
    pub const HALF: u8 = 0x06;
    /// It minds who comes near.
    pub const WATCHER: u8 = 0x07;
    /// Tiles that repeat all along the third layer.
    pub const REPEATED: u8 = 0x08;
    pub const FAR: u8 = 0x09;
    /// It goes by from time to time.
    pub const PASSER: u8 = 0x0A;
    pub const SELDOM: u8 = 0x0B;
    /// Eight lights that go on their own.
    pub const LIGHTS: u8 = 0x0C;
    pub const UNLESS_ALONE: u8 = 0x0D;
    /// It stops for a while, or does something else now and then.
    pub const RANDOM: u8 = 0x0E;
    /// It blinks.
    pub const BLINKING: u8 = 0x0F;
    pub const WITH_COLORS: u8 = 0x10;
    /// Something shines here and there, and leaves fall.
    pub const SPARKS: u8 = 0x11;
    pub const LEAF: u8 = 0x12;
    /// The same one is at both sides.
    pub const TWICE: u8 = 0x13;
    /// It looks at who is nearest.
    pub const LOOKING: u8 = 0x14;
    pub const FLASH: u8 = 0x15;
    /// The colors of the first layer depend on where it is.
    pub const LAYER_COLORS: u8 = 0x16;
    /// Colors that stop for a while.
    pub const RANDOM_COLORS: u8 = 0x17;
    /// The colors depend on which side is seen.
    pub const SIDE_COLORS: u8 = 0x18;
    pub const TURNS: u8 = 0x19;
    pub const WATER: u8 = 0x1A;
    pub const BIRD: u8 = 0x1B;
    pub const CLOUD: u8 = 0x1C;
    pub const FLYER: u8 = 0x1D;
    pub const AT_THE_END: u8 = 0x1E;
    pub const FAN: u8 = 0x1F;
}

/// What is shown of an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Animation {
    /// Where its picture is in the ROM.
    pub frame: u32,
    /// How many steps are left.
    pub left: u8,
    /// The top bit: it goes to another picture after it, and so what decides by that takes it as the end. The next one: the
    /// animation ends.
    pub flags: u8,
    /// Something that depends on the thing, such as how long it stops.
    pub mark: [u8; 2],
}

impl Animation {
    const JUMPS: u8 = 0x80;
    const ENDS: u8 = 0x40;
    /// Bytes of a picture.
    pub(in crate::alpha) const FRAME: u32 = 8;

    pub(in crate::alpha) fn at(program: &Memory, frame: u32) -> Result<Self, DataError> {
        let address = frame;
        let [left, flags, a, b] = program.bytes(address).ok_or(DataError { address })?;
        Ok(Self { frame, left, flags, mark: [a, b] })
    }

    /// The first picture of one of a list, which can be before the list itself.
    pub(in crate::alpha) fn of(program: &Memory, list: u32, index: u8) -> Result<Self, DataError> {
        Self::from(program, list, index.into())
    }

    pub(in crate::alpha) fn from(
        program: &Memory,
        list: u32,
        index: u32,
    ) -> Result<Self, DataError> {
        Self::row(program, list, index, 0)
    }

    /// One of the pictures of a list, which can be the parts of a strip.
    pub(in crate::alpha) fn row(
        program: &Memory,
        list: u32,
        index: u32,
        row: u32,
    ) -> Result<Self, DataError> {
        let own = word(program, list + 2 * index)?.cast_signed();
        Self::at(program, list.wrapping_add_signed(own.into()) + Self::FRAME * row)
    }

    pub(in crate::alpha) fn is_over(&self) -> bool {
        self.flags & Self::JUMPS != 0
    }

    /// Goes on for a step (`0x1B6B6`). It says whether there is another picture.
    pub(in crate::alpha) fn step(&mut self, program: &Memory) -> Result<bool, DataError> {
        self.step_by(program, Self::FRAME)
    }

    /// The same with pictures that have more bytes (`0x1B692`).
    pub(in crate::alpha) fn step_by(
        &mut self,
        program: &Memory,
        bytes: u32,
    ) -> Result<bool, DataError> {
        self.left = self.left.wrapping_sub(1);
        if self.left != 0 {
            return Ok(false);
        }
        let next = self.frame + bytes;
        // What it has now can say that it is over.
        let flags = Self::at(program, self.frame)?.flags;
        if flags & Self::JUMPS != 0 {
            *self = Self::at(program, long(program, next)?)?;
        } else if flags & Self::ENDS != 0 {
            self.flags = 0xFF;
            return Ok(false);
        } else {
            *self = Self::at(program, next)?;
        }
        Ok(true)
    }

    /// What it shows: a [sprite](crate::alpha::sprite::Sprite), some tiles or a list of palettes.
    pub(in crate::alpha) fn content(&self, program: &Memory) -> Result<u32, DataError> {
        long(program, self.frame + 4)
    }
}

/// What only some kinds have.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum More {
    #[default]
    Nothing,
    /// What is at the other side.
    Side { from: i16, sides: [Side; 2] },
    /// How many steps are left of each light, and where it is in its list.
    Lights([[u8; 2]; 8]),
    /// Where two colors that go on are, which colors it has, and which ones it will have.
    Water { cycles: [Cycle; 2], phase: u8, next_phase: u8 },
    /// The sprite of a thing whose animation is of colors.
    Sprite(u32),
    /// How many steps are left until the next leaf.
    Leaves(u8),
    /// A leaf goes to one side and to the other.
    Swing(i32),
    /// How far a cloud has gone, how many steps it waits, and whether it is a bit lower.
    Cloud { gone: i32, wait: i16, is_low: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Side {
    place: (i16, i16),
    is_behind: bool,
    layer: u8,
    priority: u16,
    line: i16,
    animation: Animation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct Cycle {
    list: u16,
    left: i16,
    place: u16,
}

/// One of the things of a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Thing {
    /// What it does.
    pub kind: u8,
    /// Which one it is of its kind.
    pub index: u8,
    /// Where it is, with 16 bits of fraction. What is in no layer counts from the corner of the picture.
    pub x: i32,
    /// How far up.
    pub y: i32,
    /// Where it was put.
    home: (i32, i32),
    /// It goes behind the players.
    pub is_behind: bool,
    /// The layer that it moves with, if any: 0 for the one with the smallest tiles.
    pub layer: Option<u8>,
    /// How far over the floor it is, if it moves with it.
    pub line: i16,
    /// It shakes when everything does.
    pub shakes: bool,
    /// Before or after which layers it goes, for the hardware.
    pub priority: u16,
    /// The part of the graphics.
    pub part: u16,
    /// What it shows.
    pub animation: Animation,
    /// It has already been in a step.
    is_ready: bool,
    /// It is going to vanish.
    is_done: bool,
    /// What it is doing.
    phase: u8,
    act: u8,
    /// Numbers that only have a meaning for its kind.
    option: u8,
    pace: u8,
    timer: i16,
    speed: (i32, i32),
    faster: (i32, i32),
    more: More,
    /// Whether it is seen at all.
    pub is_seen: bool,
}

/// The things that a stage has when it starts.
pub(super) fn read(program: &Memory, number: u8) -> Result<Vec<Thing>, DataError> {
    let list = Memory::encrypted(LISTS) + 2 * u32::from(number);
    let first = LISTS + u32::from(word(program, list)?);
    let mut things = Vec::new();
    for address in (first..).step_by(RECORD as usize) {
        let word = |at| word(program, address + at);
        let [kind, index] = word(0)?.to_be_bytes();
        if kind & 0x80 != 0 {
            break;
        }
        let [behind, option] = word(6)?.to_be_bytes();
        let [layer, pace] = word(8)?.to_be_bytes();
        let place = (i32::from(word(2)?) << 16, i32::from(word(4)?) << 16);
        things.push(Thing {
            kind,
            index,
            x: place.0,
            y: place.1,
            home: place,
            is_behind: behind != 0,
            option,
            pace,
            layer: layer_of(layer),
            shakes: true,
            part: word(10)?,
            priority: word(12)?,
            line: word(14)? as i16,
            ..Thing::default()
        });
    }
    Ok(things)
}

/// The game counts them by four, and 0 is none.
fn layer_of(number: u8) -> Option<u8> {
    (number / 4).checked_sub(1)
}

/// The high word of a place.
fn high(place: i32) -> i16 {
    (place >> 16) as i16
}

fn low(number: u8) -> i16 {
    i16::from(number)
}

/// What a step needs.
struct Scene<'a> {
    stage: &'a mut Stage,
    program: &'a Memory,
    around: &'a Around,
    random: &'a mut Random,
}

impl Scene<'_> {
    /// A random number that also depends on how many steps there have been.
    fn roll_with_steps(&mut self) -> u8 {
        self.random.roll().wrapping_add(self.around.view.steps)
    }

    /// Shows an animation of the stage (`0xAD566`).
    fn show(&self, thing: &mut Thing, index: u8) -> Result<(), DataError> {
        let offset = word(self.program, ANIMATIONS + 2 * u32::from(self.stage.number))?;
        thing.animation = Animation::of(self.program, ANIMATIONS + u32::from(offset), index)?;
        thing.is_seen = true;
        Ok(())
    }

    /// Goes on with it (`0xAD57E`).
    fn go_on(&self, thing: &mut Thing) -> Result<(), DataError> {
        if !self.around.is_frozen {
            thing.animation.step(self.program)?;
        }
        Ok(())
    }

    /// Changes the palettes that a picture of an animation says (`0x1B730`).
    fn color(&mut self, animation: &Animation) -> Result<(), DataError> {
        let list = animation.content(self.program)?;
        change_colors(self.program, &mut self.stage.colors, list, (PALETTES, self.stage.number), 0)
    }

    /// Starts an animation of colors.
    fn start_colors(&mut self, thing: &mut Thing, list: u32, index: u8) -> Result<(), DataError> {
        thing.animation = Animation::of(self.program, list, index)?;
        self.color(&thing.animation)
    }

    /// Goes on with it.
    fn go_on_with_colors(&mut self, thing: &mut Thing) -> Result<(), DataError> {
        if thing.animation.step(self.program)? {
            self.color(&thing.animation)?;
        }
        Ok(())
    }

    fn put(&mut self, thing: &Thing) -> Result<(), DataError> {
        let tiles = thing.animation.content(self.program)?;
        let layer = usize::from(thing.layer.unwrap_or(2));
        self.stage.put_tiles(self.program, layer, (high(thing.x), high(thing.y)), tiles)
    }

    fn start_tiles(&mut self, thing: &mut Thing, index: u8) -> Result<(), DataError> {
        let layer = usize::from(thing.layer.unwrap_or(2));
        thing.animation = Animation::of(self.program, TILE_ANIMATIONS[layer], index)?;
        self.put(thing)
    }

    fn go_on_with_tiles(&mut self, thing: &mut Thing) -> Result<(), DataError> {
        if thing.animation.step(self.program)? {
            self.put(thing)?;
        }
        Ok(())
    }

    /// How far the view is from the start, without what the wall moves with the floor, and how far down.
    fn distance(&self) -> (i32, i32) {
        let x = i32::from(MIDDLE - self.around.view.x) << 16;
        (x - self.stage.floor.wall(), -(i32::from(self.around.view.y) << 16))
    }
}

/// Changes the palettes that a list says. The tables have some of them for each stage. Those of the objects can be some palettes
/// farther.
pub(in crate::alpha) fn change_colors(
    program: &Memory,
    colors: &mut [u16],
    mut list: u32,
    (tables, stage): (u32, u8),
    farther: u16,
) -> Result<(), DataError> {
    /// The colors of the objects, in bytes.
    const OBJECTS: u16 = 0x400;
    loop {
        let [to, table, from] = [0, 2, 4].map(|at| word(program, list + at));
        let (to, table, from) = (to?, table?, from?);
        let mut start = long(program, tables + u32::from(table))?;
        if table < BY_STAGE {
            start += u32::from(word(program, start + 2 * u32::from(stage))?);
        }
        let to = if to < OBJECTS { to + 0x20 * farther } else { to };
        repaint(program, colors, usize::from(to / 2), start + u32::from(from & !0x1F))?;
        if from & 1 != 0 {
            return Ok(());
        }
        list += 6;
    }
}

/// Copies one with the brightness that there was (`0x1B730`).
fn repaint(program: &Memory, colors: &mut [u16], to: usize, from: u32) -> Result<(), DataError> {
    let colors = colors.get_mut(to..to + 16).ok_or(DataError { address: from })?;
    let brightness = colors[0] & 0xF000;
    for (color, address) in colors.iter_mut().zip((from..).step_by(2)) {
        *color = word(program, address)? & 0xFFF | brightness;
    }
    Ok(())
}

/// Part of a distance (`0xAD6AC`), in sixteenths. Those that the game subtracts are rounded in another way.
fn paced(distance: i32, pace: u8) -> i32 {
    let d = distance;
    match pace {
        0 => 0,
        1 => d >> 4,
        2 => d >> 3,
        3 => (3 * d) >> 4,
        4 => d >> 2,
        5 => (5 * d) >> 4,
        6 => (3 * d) >> 3,
        7 => d - (d >> 1) - (d >> 4),
        8 => d >> 1,
        9 => (d >> 1) + (d >> 4),
        10 => (5 * d) >> 3,
        11 => d - (d >> 2) - (d >> 4),
        12 => d - (d >> 2),
        13 => d - (d >> 3) - (d >> 4),
        14 => d - (d >> 3),
        15 => d - (d >> 4),
        16 => d,
        17 => d + (d >> 4),
        18 => d + (d >> 3),
        19 => d + (d >> 3) + (d >> 4),
        _ => d + (d >> 2),
    }
}

impl Thing {
    /// Goes on for a step. It says whether it is still there.
    pub(super) fn step(
        &mut self,
        stage: &mut Stage,
        program: &Memory,
        around: &Around,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        if self.is_done {
            return Ok(false);
        }
        let mut scene = Scene { stage, program, around, random };
        let is_first = !self.is_ready;
        self.is_ready = true;
        self.act(&mut scene, is_first)?;
        Ok(true)
    }

    fn act(&mut self, scene: &mut Scene, is_first: bool) -> Result<(), DataError> {
        let is_still = scene.around.is_still();
        let mode = scene.stage.mode;
        match self.kind {
            kind::PLAIN if is_first => scene.show(self, self.index),
            kind::PLAIN => scene.go_on(self),
            kind::CHANGING if is_first => {
                let is_other = mode == Mode::Other;
                let is_of_floor = self.layer == Some(1);
                scene.show(self, self.index + u8::from(is_other && is_of_floor))?;
                if is_other && !is_of_floor {
                    self.y += 0x100 << 16;
                }
                Ok(())
            }
            kind::CHANGING => scene.go_on(self),
            kind::AT_ITS_PACE if is_first => scene.show(self, self.index),
            kind::AT_ITS_PACE => {
                let (x, y) = scene.distance();
                let pace = self.pace & 0x7F;
                self.x = self.home.0 + paced(x, pace);
                self.y = self.home.1 + if self.pace & 0x80 != 0 { y } else { paced(y, pace) };
                scene.go_on(self)
            }
            kind::TWO_SIDES => {
                if is_first {
                    self.read_sides(scene)?;
                }
                let More::Side { from, sides } = self.more else { return Ok(()) };
                let side = u8::from(scene.around.view.x > from);
                if side == self.phase {
                    return scene.go_on(self);
                }
                self.phase = side;
                self.take_side(sides[usize::from(side)]);
                Ok(())
            }
            kind::COLORS => {
                const LIST: u32 = 0xA_DB02;
                if is_first {
                    scene.start_colors(self, LIST, self.index)
                } else if is_still {
                    Ok(())
                } else {
                    scene.go_on_with_colors(self)
                }
            }
            kind::TILES if is_first => {
                if self.option != 0 && mode == Mode::Other {
                    self.y += 0x100 << 16;
                }
                scene.start_tiles(self, self.index)
            }
            kind::TILES if is_still => Ok(()),
            kind::TILES => scene.go_on_with_tiles(self),
            kind::HALF if is_first => scene.show(self, self.index),
            kind::HALF => {
                self.x = self.home.0 + (scene.distance().0 >> 1);
                self.y = self.home.1 + self.with_third_layer(scene);
                Ok(())
            }
            kind::FAR if is_first => scene.show(self, self.index),
            kind::FAR => {
                let (x, y) = (scene.distance().0, self.with_third_layer(scene));
                self.x = self.home.0 + x - (x >> 3);
                self.y = self.home.1 + y - (y >> 4);
                Ok(())
            }
            kind::WATCHER => self.watch(scene, is_first, is_still),
            kind::REPEATED => self.repeat(scene, is_first, is_still),
            kind::PASSER => self.pass(scene, is_first, is_still),
            kind::SELDOM => self.act_seldom(scene, is_first, is_still),
            kind::LIGHTS => self.light(scene, is_first, is_still),
            kind::UNLESS_ALONE if is_first => {
                scene.show(self, self.index + u8::from(mode != Mode::Alone))
            }
            kind::RANDOM => self.act_at_random(scene, is_first),
            kind::BLINKING if is_first => scene.show(self, self.index),
            kind::WITH_COLORS => self.act_with_colors(scene, is_first, is_still),
            kind::SPARKS => self.spark(scene, is_first, is_still),
            kind::LEAF => self.fall(scene, is_first, is_still),
            kind::TWICE => {
                if is_first {
                    scene.show(self, self.index)?;
                }
                let is_near = self.home.0 >> 16 > i32::from(scene.around.view.x) - 0x40;
                self.x = self.home.0 + if is_near { 0 } else { AWAY };
                scene.go_on(self)
            }
            kind::LOOKING => self.look(scene, is_first, is_still),
            kind::FLASH => self.flash(scene, is_first),
            kind::LAYER_COLORS => Self::color_layer(scene),
            kind::RANDOM_COLORS => {
                const FIRST: u32 = 0xA_F364;
                if is_first {
                    self.animation = Animation::at(scene.program, FIRST)?;
                    return scene.color(&self.animation);
                }
                if is_still {
                    // Without looking at whether it was already waiting, so now it can wait for much longer.
                    self.timer = self.timer.wrapping_sub(1);
                    return Ok(());
                }
                if let Some(mark) = self.take_mark() {
                    let number = scene.roll_with_steps();
                    if number.is_multiple_of(2) {
                        self.timer = low(number) + mark;
                    }
                }
                if self.timer != 0 {
                    self.timer = self.timer.wrapping_sub(1);
                    return Ok(());
                }
                scene.go_on_with_colors(self)
            }
            kind::SIDE_COLORS => {
                let side = u8::from(scene.around.view.x >= MIDDLE);
                if is_first || self.phase != side {
                    self.phase = side;
                    scene.start_colors(self, COLORS_OF_SIDES, side)?;
                }
                Ok(())
            }
            kind::TURNS => self.turn(scene, is_first),
            kind::WATER => self.flow(scene, is_first, is_still),
            kind::BIRD => self.fly(scene, is_first, is_still),
            kind::CLOUD => self.float(scene, is_first, is_still),
            kind::FLYER => self.cross(scene, is_first, is_still),
            kind::AT_THE_END => self.wait_for_the_end(scene, is_still),
            kind::FAN => self.cheer(scene),
            _ => Ok(()),
        }
    }

    /// What there is at the other side, if it is one of those that are only at the side that is seen. A wide view can show both.
    pub(in crate::alpha) fn beside(&self) -> Option<Self> {
        let mut other = *self;
        match (self.kind, self.more) {
            (kind::TWO_SIDES, More::Side { sides, .. }) => {
                other.take_side(sides[usize::from(self.phase ^ 1)]);
            }
            (kind::TWICE, _) => {
                let is_first = self.x == self.home.0;
                other.x = self.home.0 + if is_first { AWAY } else { 0 };
            }
            _ => return None,
        }
        Some(other)
    }

    /// It is behind the stage and only as large as what the original can show of it.
    pub(in crate::alpha) fn is_far(&self) -> bool {
        self.kind == kind::FAR
    }

    /// The colors of the other side of the stage, if it is what this one decides.
    pub(super) fn color_beside(
        &self,
        program: &Memory,
        colors: &mut [u16],
        stage: u8,
    ) -> Result<bool, DataError> {
        if self.kind != kind::SIDE_COLORS {
            return Ok(false);
        }
        let animation = Animation::of(program, COLORS_OF_SIDES, self.phase ^ 1)?;
        change_colors(program, colors, animation.content(program)?, (PALETTES, stage), 0)?;
        Ok(true)
    }

    /// How far the third layer is from where it started, upwards.
    fn with_third_layer(&self, scene: &Scene) -> i32 {
        let layer = &scene.stage.layers[2];
        i32::from(layer.start_height() - layer.y) << 16
    }

    /// Takes what the picture says that has to be done when it appears.
    fn take_mark(&mut self) -> Option<i16> {
        let mark = i16::from_be_bytes(core::mem::take(&mut self.animation.mark));
        (mark != 0).then_some(mark)
    }

    /// Reads what there is at the other side (`0xAD8E6`).
    fn read_sides(&mut self, scene: &Scene) -> Result<(), DataError> {
        const SIDES: u32 = Memory::encrypted(0xA_D95E);
        let at = SIDES + 16 * u32::from(self.index);
        let word = |offset| word(scene.program, at + offset);
        let [behind, second] = word(6)?.to_be_bytes();
        let [layer, _] = word(8)?.to_be_bytes();
        scene.show(self, second)?;
        let other = Side {
            place: (word(2)? as i16, word(4)? as i16),
            is_behind: behind != 0,
            layer: layer / 4,
            priority: word(10)?,
            line: word(12)? as i16,
            animation: self.animation,
        };
        let is_changed = self.index == 5 && scene.stage.mode == Mode::Other;
        scene.show(self, self.option + u8::from(is_changed))?;
        let own = Side {
            place: (high(self.x), high(self.y)),
            is_behind: self.is_behind,
            layer: self.layer.map_or(0, |layer| layer + 1),
            priority: self.priority,
            line: self.line,
            animation: self.animation,
        };
        self.more = More::Side { from: word(0)? as i16, sides: [own, other] };
        Ok(())
    }

    fn take_side(&mut self, side: Side) {
        (self.x, self.y) = (i32::from(side.place.0) << 16, i32::from(side.place.1) << 16);
        self.is_behind = side.is_behind;
        self.layer = side.layer.checked_sub(1);
        self.priority = side.priority;
        self.line = side.line;
        self.animation = side.animation;
    }

    /// `0xADE5C`.
    fn watch(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        if is_first {
            self.option = 0xFF;
            self.animation.left = 0;
        }
        self.layer = None;
        if is_still {
            return Ok(());
        }
        if self.animation.left != 0 {
            self.animation.left -= 1;
            return Ok(());
        }
        let [a, b] = scene.around.players;
        let is_near = u8::from(a.min(b) - high(self.x) < 0x30);
        if is_near != self.option {
            self.option = is_near;
            scene.start_tiles(self, is_near)?;
        }
        Ok(())
    }

    /// `0xADED8`.
    fn repeat(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        let is_new = if is_first {
            self.animation = Animation::of(scene.program, TILE_ANIMATIONS[2], 2)?;
            true
        } else {
            !is_still && self.animation.step(scene.program)?
        };
        if is_new {
            // It is in the row 60 of the layer.
            const HEIGHT: i16 = -0x780;
            const EVERY: i16 = 0x80;
            let tiles = self.animation.content(scene.program)?;
            for x in (0..0x800).step_by(EVERY as usize) {
                scene.stage.put_tiles(scene.program, 2, (x, HEIGHT), tiles)?;
            }
        }
        Ok(())
    }

    /// `0xAE020`.
    fn pass(&mut self, scene: &mut Scene, is_first: bool, is_still: bool) -> Result<(), DataError> {
        const LIST: u32 = 0xA_E156;
        const SPEED: i32 = 0x8_0000;
        const FASTER: i32 = 0x800;
        const MIDDLE: i16 = 0x280;
        let mode = scene.stage.mode;
        if is_first {
            if self.index == 0 {
                self.is_done = true;
                if mode != Mode::Alone {
                    scene.start_colors(self, LIST, 0)?;
                }
                return Ok(());
            }
            self.wait_to_pass(scene)?;
            self.timer = (self.timer as u16 >> 3) as i16;
            self.is_done = mode == Mode::Other;
            scene.show(self, self.index)?;
            self.is_seen = false;
            return Ok(());
        }
        if is_still {
            return Ok(());
        }
        match self.phase {
            0 => {
                self.timer -= 1;
                if self.timer == 0 {
                    self.phase = 1;
                }
            }
            1 => {
                self.phase = 2;
                let way = if (high(self.x) as u16) < MIDDLE as u16 { 1 } else { -1 };
                (self.speed.0, self.faster.0) = (way * SPEED, way * FASTER);
            }
            _ => {
                self.x += self.speed.0;
                self.speed.0 += self.faster.0;
                self.is_seen = ((high(self.x) - 0x30) as u16) < 0x5A0;
                if !self.is_seen {
                    self.phase = 0;
                    self.wait_to_pass(scene)?;
                }
            }
        }
        Ok(())
    }

    fn wait_to_pass(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const WAITS: u32 = Memory::encrypted(0xA_E146);
        let number = scene.random.roll();
        let wait = word(scene.program, WAITS + u32::from(number & 0xE))?;
        self.timer = wait as i16 + low(number & 0x3F);
        Ok(())
    }

    /// `0xAE166`.
    fn act_seldom(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const WAIT: i16 = 0x140;
        if self.index != 0 {
            return if is_first && scene.stage.mode != Mode::Alone {
                scene.show(self, 5)
            } else {
                Ok(())
            };
        }
        if is_first {
            self.timer = WAIT;
            return scene.show(self, 0);
        }
        if is_still {
            return Ok(());
        }
        // Only the second byte of what the picture says is looked at.
        if self.animation.mark[1] != 0 {
            self.timer -= 1;
        }
        if !self.animation.is_over() {
            return scene.go_on(self);
        }
        let is_time = self.timer <= 0;
        if is_time {
            self.timer = WAIT;
        }
        scene.show(self, self.index + u8::from(is_time))
    }

    /// `0xAE230`.
    fn light(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0xA_E3DE;
        const ORDERS: u32 = Memory::encrypted(0xA_E2D8);
        if is_first {
            let mut lights = [[0; 2]; 8];
            for (index, light) in lights.iter_mut().enumerate().rev() {
                scene.start_colors(self, LIST, index as u8)?;
                light[0] = self.animation.left;
            }
            if scene.stage.mode == Mode::Other {
                scene.start_colors(self, LIST, 8)?;
            }
            self.more = More::Lights(lights);
            return Ok(());
        }
        let More::Lights(mut lights) = self.more else { return Ok(()) };
        if is_still {
            return Ok(());
        }
        for (index, [left, place]) in lights.iter_mut().enumerate().rev() {
            *left = left.wrapping_sub(1);
            if *left != 0 {
                continue;
            }
            let order =
                |place: u8| byte(scene.program, ORDERS + 32 * index as u32 + u32::from(place));
            *place = (*place + 1) % 32;
            // The list starts again when there is no more.
            if order(*place)? & 0x80 != 0 {
                *place = 0;
            }
            let first = Animation::of(scene.program, LIST, index as u8)?.frame;
            let frame = first + Animation::FRAME * u32::from(order(*place)?);
            self.animation = Animation::at(scene.program, frame)?;
            scene.color(&self.animation)?;
            *left = self.animation.left;
        }
        self.more = More::Lights(lights);
        Ok(())
    }

    /// `0xAE764`.
    fn act_at_random(&mut self, scene: &mut Scene, is_first: bool) -> Result<(), DataError> {
        const OTHERS: u32 = Memory::encrypted(0xA_E81C);
        if is_first {
            return scene.show(self, self.index);
        }
        if self.pace == 0 {
            if let Some(mark) = self.take_mark() {
                self.timer = low(scene.roll_with_steps()) + mark;
            }
            if self.timer != 0 {
                self.timer -= 1;
                return Ok(());
            }
        } else if self.animation.is_over() {
            let which = OTHERS + u32::from(scene.random.roll() & 0xF);
            return scene.show(self, self.index + byte(scene.program, which)?);
        }
        scene.go_on(self)
    }

    /// `0xAE880`.
    fn act_with_colors(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0xA_E94A;
        if is_first {
            return scene.show(self, 0);
        }
        if is_still {
            return Ok(());
        }
        let start = |thing: &mut Self, scene: &mut Scene| scene.start_colors(thing, LIST, 0);
        if self.phase == 0 {
            if !self.animation.is_over() {
                return scene.go_on(self);
            }
            if scene.random.roll() & 8 != 0 {
                return scene.show(self, 0);
            }
            self.phase = 1;
            self.more = More::Sprite(self.animation.frame);
            return start(self, scene);
        }
        if !self.animation.is_over() {
            return scene.go_on_with_colors(self);
        }
        if scene.random.roll() & 0x20 != 0 {
            return start(self, scene);
        }
        self.phase = 0;
        self.more = More::Nothing;
        scene.show(self, 0)
    }

    /// `0xAE9AA`.
    fn spark(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0xA_EB42;
        let until_leaf = |scene: &mut Scene| (scene.random.roll() & 0x1F) + 8;
        if is_first {
            self.more = More::Leaves(until_leaf(scene));
            return self.wait_to_spark(scene);
        }
        self.is_seen = false;
        match self.phase {
            0 if is_still => {}
            0 => {
                self.timer -= 1;
                if self.timer == 0 {
                    self.phase = 1;
                    self.place_spark(scene)?;
                }
            }
            1 if self.animation.is_over() => {
                self.phase = 2;
                let which = scene.roll_with_steps() & 1;
                scene.start_colors(self, LIST, which)?;
            }
            1 => {
                self.is_seen = true;
                scene.go_on(self)?;
            }
            _ if self.animation.is_over() => {
                self.phase = 0;
                self.wait_to_spark(scene)?;
            }
            _ if is_still => {}
            _ => scene.go_on_with_colors(self)?,
        }
        let More::Leaves(left) = self.more else { return Ok(()) };
        if is_still {
            return Ok(());
        }
        self.more = More::Leaves(left - 1);
        if left == 1 {
            self.more = More::Leaves(until_leaf(scene));
            let leaf = Self { kind: kind::LEAF, part: self.part, ..Self::default() };
            scene.stage.add(leaf);
        }
        Ok(())
    }

    fn wait_to_spark(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const WAITS: u32 = Memory::encrypted(0xA_EB32);
        let number = scene.random.roll();
        let wait = word(scene.program, WAITS + u32::from(number & 0xE))?;
        self.timer = wait as i16 + low(number & 0x1F);
        Ok(())
    }

    fn place_spark(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const WAYS: u32 = Memory::encrypted(0xA_EAFC);
        const PLACES: u32 = Memory::encrypted(0xA_EB0C);
        let which = scene.around.view.steps & 0xF;
        let way = byte(scene.program, WAYS + u32::from(which))?;
        let at = PLACES + 4 * u32::from(way);
        self.y = i32::from(word(scene.program, at)?) << 16;
        self.priority = word(scene.program, at + 2)?;
        let number = low(scene.random.roll());
        let x = if way == 0 { 2 * number - 0x40 + scene.around.view.x } else { number + 0x200 };
        self.x = i32::from(x) << 16;
        scene.show(self, way)?;
        self.is_seen = false;
        Ok(())
    }

    /// `0xAEC4E`.
    fn fall(&mut self, scene: &mut Scene, is_first: bool, is_still: bool) -> Result<(), DataError> {
        const PRIORITIES: u32 = Memory::encrypted(0xA_ED66);
        const SPEEDS: u32 = Memory::encrypted(0xA_ED6A);
        const WIDEST: i32 = 0x2_4000;
        const FLOOR: i16 = 0x108;
        if is_first {
            (self.is_behind, self.layer) = (true, Some(1));
            self.more = More::Swing(-0x4000);
            let x = 2 * low(scene.random.roll()) - 0x40 + scene.around.view.x;
            let y = low(scene.random.roll() & 0x1F) + 0x60;
            // What there was here before leaves its fraction.
            self.x = i32::from(x) << 16 | self.x & 0xFFFF;
            self.y = i32::from(y) << 16;
            let number = scene.random.roll();
            let is_other = scene.around.view.steps & 3 == 0;
            let place = if is_other { 0 } else { number & 2 };
            self.priority = word(scene.program, PRIORITIES + u32::from(place))?;
            let speed = SPEEDS + u32::from(number & 0x18);
            let speed = |at| word(scene.program, speed + at).map(|speed| i32::from(speed) << 16);
            self.speed = (speed(0)?, speed(4)?);
            scene.show(self, 3 + u8::from(is_other))?;
            // Not yet.
            self.is_seen = false;
            return Ok(());
        }
        let More::Swing(mut swing) = self.more else { return Ok(()) };
        if is_still {
            return Ok(());
        }
        self.x += self.speed.0 + self.faster.0;
        self.y += self.speed.1;
        if self.faster.0.abs() >= WIDEST {
            swing = -swing;
        }
        self.faster.0 += swing;
        self.more = More::Swing(swing);
        scene.go_on(self)?;
        self.is_seen = true;
        self.is_done = high(self.y) > FLOOR;
        Ok(())
    }

    /// `0xAEDF2`.
    fn look(&mut self, scene: &mut Scene, is_first: bool, is_still: bool) -> Result<(), DataError> {
        // The pictures that look to each side come one after the other.
        let show = |thing: &mut Self, scene: &Scene| {
            let frame = thing.home.0 as u32 + u32::from(thing.option);
            Animation::at(scene.program, frame).map(|one| thing.animation = one)
        };
        if is_first {
            self.option = 8;
            scene.show(self, self.index)?;
            // It does not go anywhere, so its place is free for this.
            self.home.0 = self.animation.frame as i32;
            show(self, scene)?;
            self.wait_to_look(scene);
            return Ok(());
        }
        if is_still {
            return Ok(());
        }
        if self.timer == 0 {
            if !self.animation.is_over() {
                return scene.go_on(self);
            }
            self.option = 8;
            show(self, scene)?;
            self.wait_to_look(scene);
            return Ok(());
        }
        self.timer -= 1;
        if self.timer == 0 {
            return scene.show(self, self.index + 1);
        }
        if self.animation.left != 0 {
            self.animation.left -= 1;
            return Ok(());
        }
        let from = |player: i16| player.wrapping_sub(high(self.x));
        let [a, b] = scene.around.players.map(from);
        let distance = if (a.unsigned_abs()) < b.unsigned_abs() { a } else { b };
        let wanted = match distance {
            ..-0x80 => 0,
            -0x80..0 => 8,
            0..0x80 => 0x10,
            _ => 0x18,
        };
        if wanted != self.option {
            self.option = if wanted > self.option { self.option + 8 } else { self.option - 8 };
            show(self, scene)?;
        }
        Ok(())
    }

    fn wait_to_look(&mut self, scene: &mut Scene) {
        let number = scene.random.roll();
        self.timer = low(number) + 0x40;
    }

    /// `0xAEF0A`.
    fn flash(&mut self, scene: &mut Scene, is_first: bool) -> Result<(), DataError> {
        if is_first {
            self.y = 0x43 << 16;
            return self.wait_to_flash(scene);
        }
        if self.phase == 0 {
            self.is_seen = false;
            self.timer -= 1;
            if self.timer == 0 {
                self.phase = 1;
                self.place_flash(scene)?;
                scene.show(self, 5)?;
            }
            return Ok(());
        }
        if self.animation.is_over() {
            self.phase = 0;
            return self.wait_to_flash(scene);
        }
        scene.go_on(self)
    }

    fn wait_to_flash(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const WAITS: u32 = Memory::encrypted(0xA_EF98);
        let number = scene.random.roll() & 0xF;
        let more = byte(scene.program, WAITS + u32::from(scene.around.view.steps & 3))?;
        self.timer = low(number + more);
        Ok(())
    }

    /// Where it is seen, which depends on where the first layer is.
    fn place_flash(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const PLACES: u32 = Memory::encrypted(0xA_EFBA);
        let (seen, _) = scene.stage.layers[0].place(0);
        let which = u32::from(scene.random.roll() & 2) + (seen as u32 & 0x1E0) / 8;
        self.x = i32::from(word(scene.program, PLACES + which)?) << 16;
        Ok(())
    }

    /// `0xAEFFA`: which palettes each one of the first layer has is in a list.
    fn color_layer(scene: &mut Scene) -> Result<(), DataError> {
        const COLORS: u32 = 0x36_1354;
        const LISTS: u32 = Memory::encrypted(0xA_F0B2);
        /// The first palette that changes, and how many pairs of them there are.
        const FIRST: usize = 32;
        const PAIRS: u32 = 13;
        let offset = word(scene.program, COLORS + 2 * u32::from(scene.stage.number))?;
        let colors = COLORS + u32::from(offset);
        let list = LISTS + (scene.stage.layers[0].own_x() as u32 & 0x1F0);
        for pair in 0..PAIRS {
            let both = byte(scene.program, list + pair)?;
            for (index, which) in [both >> 4, both & 0xF].into_iter().enumerate() {
                if which != 0xF {
                    let to = 16 * (FIRST + 2 * pair as usize + index);
                    repaint(
                        scene.program,
                        &mut scene.stage.colors,
                        to,
                        colors + 32 * u32::from(which),
                    )?;
                }
            }
        }
        Ok(())
    }

    /// `0xAF40C`.
    fn turn(&mut self, scene: &mut Scene, is_first: bool) -> Result<(), DataError> {
        const FIRST: u8 = 6;
        if is_first {
            self.option = 0;
            self.wait_to_turn(scene)?;
            scene.show(self, FIRST)?;
            // Not yet.
            self.is_seen = false;
            return Ok(());
        }
        self.is_seen = true;
        if !self.animation.is_over() {
            return scene.go_on(self);
        }
        if self.phase == 0 {
            self.timer -= 1;
            if self.timer == 0 {
                self.phase = 1;
                self.option += 1;
            }
        } else {
            self.phase = 0;
            self.option = (self.option + 1) % 4;
            self.wait_to_turn(scene)?;
        }
        scene.show(self, FIRST + self.option)
    }

    fn wait_to_turn(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const TIMES: u32 = Memory::encrypted(0xA_F4AA);
        let which = TIMES + u32::from(scene.random.roll() & 7);
        self.timer = low(byte(scene.program, which)?);
        Ok(())
    }

    /// `0xAF4B2`.
    fn flow(&mut self, scene: &mut Scene, is_first: bool, is_still: bool) -> Result<(), DataError> {
        const FIRST_CYCLES: u32 = Memory::encrypted(0xA_F5A0);
        if is_first {
            scene.start_tiles(self, 3)?;
            let mut cycles = [Cycle::default(); 2];
            for (cycle, at) in cycles.iter_mut().zip([0, 2]) {
                cycle.list = word(scene.program, FIRST_CYCLES + at)?;
                cycle.show(scene)?;
            }
            let phase = scene.stage.layers[2].phase;
            Self::color_water(scene, phase)?;
            self.more = More::Water { cycles, phase, next_phase: phase };
            return Ok(());
        }
        let More::Water { mut cycles, mut phase, next_phase } = self.more else {
            return Ok(());
        };
        if is_still {
            return Ok(());
        }
        let layer = scene.stage.layers[2];
        let [now, _] = layer.page_height().to_be_bytes();
        let [before, in_page] = high(self.y).to_be_bytes();
        if now != before {
            self.y = i32::from(i16::from_be_bytes([now, in_page])) << 16;
            scene.put(self)?;
        } else {
            scene.go_on_with_tiles(self)?;
        }
        for cycle in &mut cycles {
            cycle.left -= 1;
            if cycle.left == 0 {
                cycle.show(scene)?;
            }
        }
        if next_phase != phase {
            phase = next_phase;
            Self::color_water(scene, phase)?;
        }
        self.more = More::Water { cycles, phase, next_phase: layer.phase };
        Ok(())
    }

    /// The colors of each picture of the third layer (`0xAF600`).
    fn color_water(scene: &mut Scene, phase: u8) -> Result<(), DataError> {
        const LISTS: u32 = Memory::encrypted(0xA_F646);
        const TABLES: u32 = Memory::encrypted(0xA_F636);
        let at = LISTS + 2 * u32::from(phase);
        // What the list says is not encrypted.
        let mut list = (LISTS ^ Memory::encrypted(0)) + u32::from(word(scene.program, at)?);
        for _ in 0..3 {
            let [to, table, from, last] = [0, 2, 4, 6].map(|at| word(scene.program, list + at));
            let (to, table, from, last) = (to?, table?, from?, last?);
            let table = long(scene.program, TABLES + u32::from(table))?;
            let offset = word(scene.program, table + 2 * u32::from(scene.stage.number))?;
            let from = table + u32::from(offset) + u32::from(from);
            for palette in 0..=last {
                let to = usize::from(to / 2 + 16 * palette);
                let from = from + 32 * u32::from(palette);
                repaint(scene.program, &mut scene.stage.colors, to, from)?;
            }
            list += 8;
        }
        Ok(())
    }

    /// `0xAF696`.
    fn fly(&mut self, scene: &mut Scene, is_first: bool, is_still: bool) -> Result<(), DataError> {
        const EVERY: u8 = 3;
        let wait = |thing: &mut Self, scene: &mut Scene| {
            thing.timer = low(scene.random.roll()) + 0x7F;
        };
        let choose = |thing: &mut Self, scene: &mut Scene| {
            thing.option = scene.random.roll() & 0xF;
        };
        if is_first {
            self.act = EVERY;
            wait(self, scene);
            choose(self, scene);
            scene.show(self, 8)?;
        }
        if is_still {
            return Ok(());
        }
        self.timer -= 1;
        let is_time = self.timer < 0;
        if self.phase != 0 {
            if is_time {
                self.phase = 0;
                wait(self, scene);
                choose(self, scene);
            }
            return Ok(());
        }
        if is_time {
            self.phase = 1;
            wait(self, scene);
        }
        self.act = self.act.wrapping_sub(1);
        if self.act & 0x80 != 0 {
            self.act = EVERY;
            choose(self, scene);
        }
        self.hover(scene)
    }

    /// Goes to one of 16 sides, around a place (`0xAF75E`).
    fn hover(&mut self, scene: &Scene) -> Result<(), DataError> {
        const SPEEDS: u32 = Memory::encrypted(0xA_F798);
        let at = SPEEDS + 8 * u32::from(self.option);
        let [mut x, mut y] = [long(scene.program, at)? as i32, long(scene.program, at + 4)? as i32];
        if (high(self.x) - 0x3B0) as u16 <= 0x50 {
            x = -x;
        }
        if (high(self.y) - 0x40) as u16 <= 0x80 {
            y = -y;
        }
        self.x += x;
        self.y += y;
        Ok(())
    }

    /// `0xAF818`.
    fn float(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const COURSES: u32 = Memory::encrypted(0xA_F886);
        const FARTHEST: u16 = 0x1E0;
        /// Where the last one stops at times.
        const STOP: u16 = 0xD0;
        if is_first {
            let at = COURSES + 8 * u32::from(self.index);
            let gone = long(scene.program, at)? as i32;
            self.speed.0 = long(scene.program, at + 4)? as i32;
            let is_low = scene.random.roll() & 1 != 0;
            self.more = More::Cloud { gone, wait: 0, is_low };
            self.wait_to_float(scene)?;
            self.show_cloud(scene)?;
        }
        let More::Cloud { mut gone, mut wait, mut is_low } = self.more else { return Ok(()) };
        if is_still {
            return Ok(());
        }
        let stop = |scene: &mut Scene| -> Result<i16, DataError> {
            const STOPS: u32 = Memory::encrypted(0xA_F990);
            let number = scene.random.roll();
            let stop = word(scene.program, STOPS + u32::from(number & 0xE))?;
            Ok(stop as i16 + low(number & 0x3F))
        };
        if self.index < 2 {
            if self.timer == 0 {
                is_low = !is_low;
                self.wait_to_float(scene)?;
            } else {
                self.timer -= 1;
            }
        } else if wait != 0 {
            wait -= 1;
        } else {
            gone += self.speed.0;
            let place = high(gone) as u16;
            if self.index == 3 && place == STOP && scene.random.roll() & 7 == 0 {
                wait = stop(scene)?;
            } else if place > FARTHEST {
                self.speed.0 = -self.speed.0;
                self.show_cloud(scene)?;
                wait = stop(scene)?;
            }
        }
        self.more = More::Cloud { gone, wait, is_low };
        let (x, y) = scene.distance();
        let (x, y) = if self.index == 3 {
            (x - (x >> 3) - (x >> 3 >> 1), y - (y >> 3) - (y >> 3 >> 2))
        } else {
            (x - (x >> 3), y - (y >> 3))
        };
        self.x = self.home.0 + x + gone;
        self.y = self.home.1 + y - (i32::from(is_low) << 16);
        Ok(())
    }

    fn wait_to_float(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const WAITS: u32 = Memory::encrypted(0xA_F9BC);
        let number = u16::from(scene.random.roll());
        let at = WAITS + 4 * u32::from(self.index);
        let wait = number & word(scene.program, at)?;
        self.timer = (wait + word(scene.program, at + 2)?) as i16;
        Ok(())
    }

    fn show_cloud(&mut self, scene: &Scene) -> Result<(), DataError> {
        const LOOKS: u32 = Memory::encrypted(0xA_F96E);
        let to_right = u32::from(self.speed.0 >= 0);
        let which = byte(scene.program, LOOKS + 2 * u32::from(self.index) + to_right)?;
        scene.show(self, which)
    }

    /// `0xAFA48`.
    fn cross(
        &mut self,
        scene: &mut Scene,
        is_first: bool,
        is_still: bool,
    ) -> Result<(), DataError> {
        const SPEED: (i32, i32) = (0xA000, 0x1200);
        /// From where to where it goes: far, and then back and nearer.
        const FROM: (i32, i32) = (0x300 << 16, 0xF0 << 16);
        const BACK_FROM: (i32, i32) = (0x40 << 16, 0xA1 << 16);
        if is_first {
            scene.show(self, 11)?;
        }
        if is_still {
            return Ok(());
        }
        match self.phase {
            0 => {
                (self.phase, (self.x, self.y)) = (1, FROM);
                self.speed = (-SPEED.0, -SPEED.1);
                self.change_colors(scene)?;
                return scene.show(self, 9);
            }
            1 if high(self.x) as u16 >= 0x40 => {}
            2 => {
                (self.phase, (self.x, self.y)) = (3, BACK_FROM);
                self.speed = SPEED;
                self.change_colors(scene)?;
                return scene.show(self, 10);
            }
            3 if (high(self.x) as u16) < 0x300 => {}
            _ => self.phase = (self.phase + 1) % 4,
        }
        self.x += self.speed.0;
        self.y += self.speed.1;
        self.animation.step(scene.program)?;
        Ok(())
    }

    /// It is of one color each time (`0xAFB4A`).
    fn change_colors(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const COLORS: u32 = 0x34_C514;
        /// The one that changes.
        const PALETTE: usize = 17;
        const STAGE: u32 = 17;
        self.option = (self.option + 1) % 4;
        let offset = word(scene.program, COLORS + 2 * STAGE)?;
        let from = COLORS + u32::from(offset) + 32 * u32::from(self.option);
        repaint(scene.program, &mut scene.stage.colors, 16 * PALETTE, from)
    }

    /// `0xAFB78`.
    fn wait_for_the_end(&mut self, scene: &mut Scene, is_still: bool) -> Result<(), DataError> {
        const LIST: u32 = 0xA_FBF0;
        if self.phase == 0 {
            self.is_ready = false;
            if scene.around.ending != Ending::Over {
                return Ok(());
            }
            (self.is_ready, self.phase) = (true, 1);
            if scene.stage.mode == Mode::Other {
                self.y += 0x100 << 16;
            }
            return scene.start_colors(self, LIST, self.index);
        }
        if is_still {
            return Ok(());
        }
        scene.go_on_with_colors(self)?;
        if core::mem::take(&mut self.animation.mark[1]) != 0 {
            let tiles = Animation::of(scene.program, TILE_ANIMATIONS[0], 0)?;
            let tiles = tiles.content(scene.program)?;
            let place = (high(self.x), high(self.y));
            scene.stage.put_tiles(scene.program, 0, place, tiles)?;
        }
        Ok(())
    }

    /// `0xAFE38`.
    fn cheer(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const LIST: u32 = 0xA_FF78;
        /// Where each one of the two is, and its animation.
        const LOOKS: [(i32, i32, u8); 2] = [(0x160, 0x30, 4), (0x390, 0x80, 7)];
        const HAPPY: u8 = 6;
        let side = u8::from(scene.around.view.x > MIDDLE);
        if side != self.phase {
            (self.phase, self.act) = (side, 0);
        }
        if self.act == 0 {
            self.act = 1;
            let (x, y, look) = LOOKS[usize::from(side)];
            (self.x, self.y) = (x << 16, y << 16);
            scene.start_colors(self, LIST, side)?;
            self.option = look;
            return scene.show(self, look);
        }
        if side != 0 {
            return scene.go_on(self);
        }
        match (self.act, scene.around.ending) {
            (1, Ending::None) => {
                if core::mem::take(&mut self.animation.mark[1]) != 0 {
                    let more = scene.random.roll() & 0x1F;
                    self.animation.left = self.animation.left.wrapping_add(more);
                }
                if self.animation.is_over() && scene.random.roll() & 3 == 0 {
                    self.option ^= 1;
                    return scene.show(self, self.option);
                }
                scene.go_on(self)
            }
            (1 | 2, Ending::Slow | Ending::None) => {
                self.act = 2;
                scene.go_on(self)
            }
            (1 | 2, Ending::Over) => {
                self.act = 3;
                scene.show(self, HAPPY)
            }
            _ => scene.go_on(self),
        }
    }

    /// The address of the picture that it shows.
    pub fn frame(&self) -> u32 {
        if let More::Sprite(frame) = self.more { frame } else { self.animation.frame }
    }

    /// The address of its [sprite](crate::alpha::sprite::Sprite), if it has one.
    pub fn sprite(&self, program: &Memory) -> Result<Option<u32>, DataError> {
        if self.is_seen { long(program, self.frame() + 4).map(Some) } else { Ok(None) }
    }
}

impl Cycle {
    /// Copies the next color of a list (`0xAF55E`).
    fn show(&mut self, scene: &mut Scene) -> Result<(), DataError> {
        const LISTS: u32 = Memory::encrypted(0xA_F5A0);
        const COLORS: u32 = 0x36_3EF4;
        const STAGE: u32 = 16;
        /// The first one of the third layer.
        const FIRST: u16 = 96;
        let list = LISTS + u32::from(self.list);
        self.left = word(scene.program, list)? as i16;
        let to = word(scene.program, list + 2)?;
        let mut from = word(scene.program, list + 4 + u32::from(self.place))?;
        if from & 0x8000 != 0 {
            self.place = 0;
            from = word(scene.program, list + 4)?;
        }
        self.place += 2;
        let offset = word(scene.program, COLORS + 2 * STAGE)?;
        let from = COLORS + u32::from(offset) + u32::from(from);
        repaint(scene.program, &mut scene.stage.colors, 16 * usize::from(FIRST + to / 32), from)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_animation_can_be_before_its_list() {
        const LIST: u32 = 0x100;
        let mut data = alloc::vec![0; 0x200];
        data[LIST as usize..][..4].copy_from_slice(&[0, 0x40, 0xFF, 0xC0]);
        let program = Memory::plain(data);
        let frame = |index| Animation::of(&program, LIST, index).unwrap().frame;
        assert_eq!([0, 1].map(frame), [0x140, 0xC0]);
    }
}
