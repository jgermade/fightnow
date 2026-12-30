//! The scenes: what each one has behind, and how it moves.

use super::{Side, World, board::BLACK, scene, thing::Pool};
use crate::{
    DataError,
    alpha::{
        character::{long, word},
        fight::View,
        sound::orders,
        stage::{Mode, Stage},
    },
    rom::Memory,
};
use core::array;

/// Where the colors that change with the light are, as the register says it, and the usual ones.
const LIT: [u16; 2] = [0x91E0, 0x92C0];
const USUAL: [u16; 2] = [0x90C0, 0x91C0];
const WHITE: u16 = 0x9280;
const FLASH: u16 = 0x9260;
/// Palettes of the layers.
const FIRST: usize = 32;
const SECOND: usize = 64;
const THIRD: usize = 96;
const LAST: usize = 127;
const LAST_OF_THINGS: usize = 31;
/// Colors of the portraits of each character.
const PORTRAITS: u32 = 0x34_CDD4;
const DRAWINGS: u32 = 0x35_1F14;

/// What the machine needs to get a scene ready, in pictures, for each one. The first one of those with fire needs one more, and so does one
/// of the stages.
const BUSY: [u8; 9] = [2, 3, 4, 2, 2, 2, 5, 2, 4];
const LONG: [(u8, u8); 2] = [(scene::FIRE, 0), (scene::FIGURES, 4)];

type Done = Result<(), DataError>;
/// Where the palettes go, where they are in the program and how many there are.
type Paints<'a> = &'a [(usize, u32, usize)];

/// A step of the one of a set. It says how many pictures the machine loses.
pub(super) fn step(
    world: &mut World,
    pool: &mut Pool,
    program: &Memory,
    set: usize,
) -> Result<u8, DataError> {
    let side = &mut world.sides[set];
    if side.is_ready {
        go(world, pool, program, set)?;
        return Ok(0);
    }
    if side.step == 0 {
        side.step = 1;
        side.colors = BLACK;
        return Ok(0);
    }
    (side.is_ready, side.step) = (true, 0);
    let (scene, arg) = (side.scene, side.arg);
    pool.clear();
    world.board.clear(set);
    world.signals[set] = [0; 4];
    get_ready(world, pool, program, (set, scene, arg))?;
    let is_long = LONG.contains(&(scene, arg));
    Ok(BUSY[usize::from(scene)] + u8::from(is_long))
}

fn paint(world: &mut World, program: &Memory, set: usize, paints: Paints) -> Done {
    for (to, from, count) in paints {
        world.board.paint(program, set, *to, *from, *count)?;
    }
    Ok(())
}

/// The last palette of the layers changes all the time (`0x78A4` and `0x79B6`).
fn cycle(world: &mut World, program: &Memory, set: usize, is_new: bool) -> Done {
    const LISTS: [u32; 2] = [Memory::encrypted(0x78D6), Memory::encrypted(0x79E8)];
    const COLORS: u32 = 0x36_4D14;
    let [left, next] = &mut world.sides[set].cycle;
    *left = left.wrapping_sub(1);
    if !is_new && *left != 0 {
        return Ok(());
    }
    let at = LISTS[set] + 4 * u32::from(*next);
    [*left, *next] = word(program, at)?.to_be_bytes();
    let from = COLORS + u32::from(word(program, at + 2)?);
    world.board.paint(program, set, LAST, from, 1)
}

/// One of the big pictures with its colors: which one, of whom, the palette, whether it is turned, and where.
struct Portrait {
    image: u8,
    who: u8,
    palette: u8,
    is_turned: bool,
    at: u32,
    /// It is not a portrait but a drawing.
    is_drawing: bool,
}

impl Portrait {
    /// `0x737E` and `0x739C`.
    fn put(self, world: &mut World, program: &Memory, set: usize) -> Done {
        /// Those of this version come after those of the first one.
        const MORE: u8 = 1;
        let image = self.image + u8::from(!self.is_drawing) * MORE;
        let look = (self.palette, self.is_turned);
        world.board.put_picture(program, (image, self.who), look, self.at)?;
        let who = u32::from(self.who);
        let (from, count) = if self.is_drawing {
            (long(program, DRAWINGS + 4 * who)? + 0x200, 8)
        } else {
            (PORTRAITS + u32::from(word(program, PORTRAITS + 2 * who)?) + 0x100, 4)
        };
        world.board.paint(program, set, SECOND + usize::from(self.palette), from, count)
    }
}

fn start_light(world: &mut World, set: usize, which: [u32; 4]) {
    let side = &mut world.sides[set];
    side.lit = which;
    side.light = if set == 0 { 0xFFF } else { 0 };
    world.board.start_light(set, which);
}

/// It says whether all of the light is there, or none of it.
fn step_light(world: &mut World, set: usize) -> bool {
    let side = &mut world.sides[set];
    side.light = side.light.wrapping_add_signed(side.light_speed);
    let [light, _] = side.light.to_be_bytes();
    world.board.step_light(set, side.lit, light, side.light_speed >= 0);
    light == if set == 0 { 0 } else { 0xF }
}

/// `0x7B40`: what all of them have.
fn put_common(world: &mut World, program: &Memory, set: usize) -> Done {
    const COLORS: u32 = 0x33_BC54;
    world.board.paint(program, set, LAST_OF_THINGS, COLORS, 1)
}

/// What a scene has before anything moves.
fn get_ready(
    world: &mut World,
    pool: &mut Pool,
    program: &Memory,
    (set, scene, arg): (usize, u8, u8),
) -> Done {
    let who = world.who[0];
    let pages = |world: &mut World, lists: [Option<u32>; 3]| {
        for (layer, list) in lists.into_iter().enumerate() {
            if let Some(list) = list {
                world.board.put_pages(program, set, layer, list)?;
            }
        }
        Ok::<_, DataError>(())
    };
    match (scene, arg) {
        (scene::BANDS, _) => {
            let is_second = arg != 0;
            let places = if is_second {
                [[0, 0], [0, 0x40], [0x680, 0]]
            } else {
                [[0, 0], [0x140, 0], [0x500, 0]]
            };
            world.sides[set].put(places);
            pool.add_bands(program, is_second)?;
            let (image, at) = if is_second { (0x12, 0x90_700C) } else { (0x10, 0x90_7700) };
            let is_drawing = is_second;
            Portrait { image, who, palette: 0, is_turned: false, at, is_drawing }
                .put(world, program, set)?;
            pages(world, [None, None, Some(0)])?;
            let own = if is_second { 0x35_C254 } else { 0x35_C214 };
            paint(world, program, set, &[(0, 0x35_BE14, 1), (1, own, 2)])?;
            put_common(world, program, set)?;
            world.sides[set].cycle[1] = if is_second { 0x1D } else { 0 };
            cycle(world, program, set, true)?;
            let portrait = if is_second { 0xFF } else { 0xF };
            start_light(world, set, [0, 0, portrait, 1 << 31]);
        }
        (scene::LINES, _) => {
            world.sides[set].put([[0, 0], [0, 0], [0, 0x200]]);
            pool.add(0x31, 0, 0);
            pages(world, [Some(2), None, Some(0)])?;
            paint(world, program, set, &[(1, 0x35_C294, 2)])?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(LAST, 0x36_4914, 1)])?;
        }
        (scene::FIGURES, _) => put_figures(world, pool, program)?,
        (scene::SIGNS, _) => {
            world.sides[set].put([[0, 0], [0x40, 0], [0, 0x200]]);
            world.signals[set][2..].copy_from_slice(&[who & 6, who & 1]);
            for way in [0, 1] {
                for sub in 0..3 {
                    pool.add(0x33, sub, way);
                }
            }
            put_signs(world, program, (who & 6) >> 1)?;
            pages(world, [None, None, Some(0)])?;
            paint(world, program, set, &[(0, 0x35_C3D4, 2), (2, 0x35_FA74, 1)])?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(LAST, 0x36_4954, 1)])?;
        }
        (scene::FIRE, 0) => {
            world.sides[set].put([[0, 0], [0, 0], [0, 0x200]]);
            world.signals[set][3] = 0x1F;
            (0..6).for_each(|sub| pool.add(0x34, sub, 0));
            const EDGE: usize = 8;
            world.board.fill(0x10, |_, row| !(EDGE..3 * EDGE).contains(&row));
            pages(world, [None, Some(1), Some(0)])?;
            let ken = long(program, 0x33_9838)? + 0x20;
            let bison = long(program, 0x33_979C)? + 0xE0;
            paint(world, program, set, &[(1, ken, 1), (7, bison, 6)])?;
            put_common(world, program, set)?;
            let of_stage = |list: u32| Ok::<_, DataError>(list + u32::from(word(program, list)?));
            let paints = [
                (FIRST, 0x36_29F4, 1),
                (SECOND, of_stage(0x34_5BD4)?, 1),
                (LAST, of_stage(0x34_9CB4)?, 1),
            ];
            paint(world, program, set, &paints)?;
        }
        (scene::FIRE, 1) => {
            world.sides[set].put([[0, 0], [0, 0], [0x300, 0x100]]);
            world.signals[set][3] = 0xC0;
            (6..8).for_each(|sub| pool.add(0x34, sub, 0));
            const EDGE: usize = 8;
            world.board.fill(0x11, |_, row| !(EDGE..3 * EDGE).contains(&row));
            pages(world, [None, None, Some(0)])?;
            let akuma = long(program, 0x33_977C)? + 0xA0;
            let paints = [(5, akuma, 1), (6, 0x36_0774, 1), (15, 0x36_6B14, 1)];
            paint(world, program, set, &paints)?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(FIRST, 0x36_29F4, 1), (LAST, 0x36_6594, 1)])?;
        }
        (scene::FIRE, _) => {
            world.sides[set].put([[0, 0], [0, 0], [0x500, 0]]);
            pool.add(0x34, 8, 0);
            const HALF: usize = 16;
            world.board.fill(0x10, |column, _| column / HALF != 1);
            pages(world, [None, None, Some(0)])?;
            let ryu = long(program, 0x33_9774)? + 0x100;
            paint(world, program, set, &[(0, ryu, 1)])?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(FIRST, 0x36_29F4, 1)])?;
            world.sides[set].cycle[1] = 0;
            cycle(world, program, set, true)?;
        }
        (scene::CHAINS, _) => {
            world.sides[set].put([[0, 0], [0, 0], [0, 0x200]]);
            pool.add_chains(arg != 0);
            for (who, palette, is_turned, at) in [
                (4, 0, true, 0x91_7004),
                (3, 4, false, 0x91_7184),
                (0xF, 8, true, 0x91_7304),
                (0x10, 0xC, false, 0x91_7484),
            ] {
                Portrait { image: 0x16, who, palette, is_turned, at, is_drawing: false }
                    .put(world, program, set)?;
            }
            pages(world, [None, None, Some(0)])?;
            paint(world, program, set, &[(0, 0x35_FA94, 1)])?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(LAST, 0x36_4974, 1)])?;
        }
        (scene::RIVALS, _) => {
            world.sides[set].put([[0, 0], [0x210, 0x100], [0x680, 0]]);
            pool.add_rivals();
            pages(world, [Some(1), Some(0), Some(0)])?;
            let paints = [(0, 0x35_BE74, 4), (4, 0x35_C314, 6), (10, 0x35_BE54, 1)];
            paint(world, program, set, &paints)?;
            put_common(world, program, set)?;
            let paints = [(36, 0x34_01D4, 10), (SECOND, 0x36_3C54, 4), (THIRD + 4, 0x34_A034, 2)];
            paint(world, program, set, &paints)?;
            world.sides[set].cycle[1] = 1;
            cycle(world, program, set, true)?;
            start_light(world, set, [0, 0, 0, 0x8000_0030]);
        }
        (scene::NAME, _) => {
            const COLORS: u32 = 0x35_F114;
            world.sides[set].put([[0, 0], [0, 0], [0, 0x200]]);
            pool.add(0x35, arg, 0);
            pages(world, [None, None, Some(0)])?;
            let own = COLORS + 0x20 * (0x4E + u32::from(arg));
            paint(world, program, set, &[(0, own, 1)])?;
            put_common(world, program, set)?;
            paint(world, program, set, &[(LAST, 0x35_FA94, 1)])?;
        }
        _ => {
            const PARTS: [usize; 5] = [1, 2, 3, 4, 8];
            /// Each one has its colors, and before them those that it has until it is seen.
            const COLORS: [u32; 5] = [0x35_BB94, 0x35_BC14, 0x35_BC94, 0x35_BD14, 0x35_BD94];
            const LATER: [u32; 5] = [0x35_FA54, 0x35_BC74, 0x35_BCF4, 0x35_BD74, 0x35_BDF4];
            world.sides[set].put([[0; 2]; 3]);
            pool.add_title(arg);
            pages(world, [Some(0), Some(0), Some(0)])?;
            let colors = if arg == 0 { LATER } else { COLORS };
            for (to, from) in PARTS.into_iter().zip(colors) {
                paint(world, program, set, &[(to, from, 1)])?;
            }
            put_common(world, program, set)?;
            let paints = [
                (FIRST, 0x36_2854, 1),
                (SECOND, 0x36_3B34, 1),
                (SECOND + 1, 0x36_3BB4, 1),
                (THIRD, 0x36_4894, 1),
            ];
            paint(world, program, set, &paints)?;
            world.sides[set].lit = [0x11E, 1, 3, 1];
        }
    }
    Ok(())
}

/// What each of the scenes with two characters has: who they are, the side, the stage and how far down it is.
fn put_figures(world: &mut World, pool: &mut Pool, program: &Memory) -> Done {
    const WHAT: u32 = Memory::encrypted(0x5ACC);
    const DOWN: u32 = Memory::encrypted(0x5AEC);
    let arg = u32::from(world.sides[0].arg);
    let address = WHAT + 4 * arg;
    let [one, other, way, stage] = program.bytes(address).ok_or(DataError { address })?;
    let down = word(program, DOWN + 2 * arg)? as i16;
    world.who = [one, other];
    world.signals[0] = [0, 0, 2 * arg as u8, way];
    let number = stage / 2;
    let mut random = world.random;
    let view = View::default();
    let stage = Stage::new(program, number, Mode::Versus, false, &view, &mut random)?;
    let place = |layer: usize| {
        let (x, y) = stage.layers[layer].place(0);
        [x, y + down]
    };
    /// All the layers are seen.
    const ALL: u16 = 0xE;
    let [first, second] = stage.order(program)?;
    let side = &mut world.sides[0];
    side.put(array::from_fn(place));
    side.order = [first | ALL, second];
    world.board.put_stage(&stage, view.x.into());
    // Its colors (`0x1FBE4` and those after it).
    const OF_STAGES: [(usize, u32, usize); 4] =
        [(15, 0x33_83B4, 6), (32, 0x33_C474, 32), (64, 0x34_0954, 32), (96, 0x34_77B4, 31)];
    for (to, list, count) in OF_STAGES {
        let from = list + u32::from(word(program, list + 2 * u32::from(number))?);
        world.board.paint(program, 0, to, from, count)?;
    }
    paint(world, program, 0, &[(21, 0x33_BB14, 9), (30, 0x33_C034, 2)])?;
    world.board.whiten(LAST);
    // Two of them are not those of the fights.
    const CHANGED: usize = 25 * 16 + 13;
    world.board.own_colors()[CHANGED..][..2].copy_from_slice(&[0xFFFF, 0xFCCC]);
    world.stage = Some(stage);
    pool.add_figures();
    paint(world, program, 0, &[(6, 0x35_BE34, 1), (7, 0x35_C2D4, 2)])?;
    put_common(world, program, 0)?;
    paint(world, program, 0, &[(LAST, 0x36_4934, 1)])
}

/// The three ways that the signs have something behind (`0x5CCE`).
fn put_signs(world: &mut World, program: &Memory, way: u8) -> Done {
    const IMAGE: u8 = 0x1A;
    let mut put = |part, at| world.board.put_picture(program, (IMAGE, part), (0, false), at);
    match way {
        0 => {
            put(0, 0x90_7108)?;
            world.sides[0].cycle[1] = 0;
            change_signs(world, program, way)
        }
        1 => {
            put(1, 0x90_7008)?;
            paint(world, program, 0, &[(SECOND, 0x36_3C34, 1)])
        }
        _ => {
            for (part, at) in [(2, 0x90_7108), (3, 0x90_6108), (4, 0x90_5108), (5, 0x90_4108)] {
                put(part, at)?;
            }
            paint(world, program, 0, &[(SECOND + 2, 0x34_6FF4, 30)])?;
            world.sides[0].cycle[1] = 0;
            change_signs(world, program, way)
        }
    }
}

/// Its colors change, or what is seen of it (`0x5DA4` and `0x5E02`).
fn change_signs(world: &mut World, program: &Memory, way: u8) -> Done {
    const COLORS: u32 = 0x36_3574;
    const LISTS: [u32; 2] = [Memory::encrypted(0x5DCE), Memory::encrypted(0x5E1A)];
    let list = LISTS[usize::from(way != 0)];
    let side = &mut world.sides[0];
    let at = list + u32::from(side.cycle[1]);
    side.cycle = word(program, at)?.to_be_bytes();
    let what = word(program, at + 2)?;
    if way == 0 {
        return world.board.paint(program, 0, SECOND, COLORS + u32::from(what), 1);
    }
    side.more[1][1] = what as i16;
    Ok(())
}

/// What a scene does once it is ready.
fn go(world: &mut World, pool: &mut Pool, program: &Memory, set: usize) -> Done {
    let step = world.sides[set].step;
    match (world.sides[set].scene, world.sides[set].arg) {
        (scene::BANDS, arg) => {
            const ALL: u8 = 0x3F;
            cycle(world, program, set, false)?;
            let is_there = world.signals[set][3] == ALL;
            let side = &mut world.sides[set];
            if step == 0 {
                side.step = 1;
                (side.order, side.colors) = ([0x1B0E, 0x2461], LIT[0]);
                side.light_speed = if arg == 0 { -0x100 } else { -0x80 };
            }
            // One waits for all the bands to have less light.
            if arg == 0 {
                match step {
                    0 | 1 if is_there => side.step = 2,
                    2 if step_light(world, set) => world.sides[set].step = 3,
                    _ => {}
                }
            } else if side.step == 1 && step_light(world, set) {
                let side = &mut world.sides[set];
                (side.step, side.colors) = (2, USUAL[0]);
            }
            let way = usize::from(arg != 0);
            world.sides[set].places[1][way] -= 2 << 16;
        }
        (scene::LINES, _) => step_lines(world, pool, program)?,
        (scene::FIGURES, _) => step_figures(world, program)?,
        (scene::SIGNS, _) => step_signs(world, program)?,
        (scene::FIRE, 0) => {
            let side = &mut world.sides[set];
            let [_, wait, count, frame] = &mut side.counts;
            let mut is_new = false;
            match step {
                0 => {
                    [*wait, *count, *frame] = [0x2A, 4, 0];
                    (side.step, side.colors, side.order) = (1, USUAL[0], [0x1B0E, 0x2461]);
                    is_new = true;
                }
                1 => {
                    *wait -= 1;
                    if *wait == 0 {
                        side.step = 2;
                        side.places[1] = [0, 0x200 << 16];
                        side.more[1] = [0; 2];
                        world.signals[set][3] = 0x20;
                        return Ok(());
                    }
                    *count -= 1;
                    if *count == 0 {
                        (*count, *frame) = (4, (*frame + 1) % 6);
                        is_new = true;
                    }
                }
                _ => {}
            }
            if is_new {
                const FRAMES: u32 = Memory::encrypted(0x604A);
                let at = FRAMES + 4 * u32::from(*frame);
                side.more[1] = [word(program, at)? as i16, word(program, at + 2)? as i16];
            }
        }
        (scene::FIRE, 1) => {
            const PLACES: [[[i32; 2]; 2]; 2] = [[[0, 0], [0x300, 0x100]], [[0, 0x100], [0x200, 0]]];
            let side = &mut world.sides[set];
            let wait = &mut side.counts[1];
            let which = match step {
                0 => {
                    *wait = 0x2E;
                    (side.step, side.colors, side.order) = (1, USUAL[0], [0x1E0E, 0x4261]);
                    0
                }
                1 => {
                    *wait -= 1;
                    match *wait {
                        0 => {
                            side.step = 2;
                            1
                        }
                        8.. => return Ok(()),
                        left => usize::from(left & 1),
                    }
                }
                _ => return Ok(()),
            };
            for (layer, place) in [0, 2].into_iter().zip(PLACES[which]) {
                for (to, at) in side.places[layer].iter_mut().zip(place) {
                    *to = at << 16 | *to & 0xFFFF;
                }
            }
        }
        (scene::FIRE, _) => {
            show(&mut world.sides[set], [0x1E0E, 0x4261]);
            cycle(world, program, set, false)?;
        }
        (scene::NAME, _) => show(&mut world.sides[set], [0x1E0E, 0x4261]),
        (scene::CHAINS, _) => {
            if step == 0 {
                world.sides[set].step = 1;
                (world.sides[set].order, world.sides[set].colors) = ([0x2D0E, 0x4621], USUAL[1]);
            }
        }
        (scene::RIVALS, _) => step_rivals(world, program)?,
        (_, arg) => match arg {
            0 => step_parts(world, program)?,
            1 => step_paths(world),
            _ => step_columns(world, pool),
        },
    }
    Ok(())
}

/// It is seen from now on.
fn show(side: &mut Side, order: [u16; 2]) {
    if side.step == 0 {
        (side.step, side.order, side.colors) = (1, order, USUAL[0]);
    }
}

/// Some characters go by, and their names behind them (`0x564A`).
fn step_lines(world: &mut World, pool: &mut Pool, program: &Memory) -> Done {
    const NAMES: u32 = Memory::encrypted(0x5766);
    let own = &mut world.sides[0].counts;
    own[0] = own[0].wrapping_add(1) & 7;
    if own[0] == 0 && pool.has_place() {
        let name = own[1];
        let address = NAMES + u32::from(name);
        own[1] = program.u8(address).ok_or(DataError { address })?;
        pool.add(0x31, 1, name);
    }
    let side = &mut world.sides[0];
    let [_, y] = &mut side.places[0];
    let mut is_new = false;
    match side.step {
        0 => {
            side.step = 1;
            (side.order, side.colors) = ([0x270E, 0x2641], USUAL[0]);
            is_new = true;
        }
        1 => is_new = true,
        2 => {
            let [speed, more] = &mut side.falls[0];
            *y -= i32::from(*speed) << 8;
            *speed = speed.wrapping_add(*more);
            if (*y >> 16) as i16 <= -0xC0 {
                side.step = 3;
                side.counts[2] = 0xB;
                *y = -0xC0 << 16 | *y & 0xFFFF;
            }
        }
        3 => {
            side.counts[2] = side.counts[2].wrapping_sub(1);
            if side.counts[2] == 0 {
                side.step = 4;
                *y = -0x180 << 16 | *y & 0xFFFF;
            }
        }
        _ => side.step = 1,
    }
    if is_new {
        side.step = 2;
        *y = 0;
        side.falls[0] = [0x22E8, 0xFC83_u16 as i16];
        let who = world.who[0];
        world.who[0] = world.who[1];
        side.counts[1] = who;
        world.signals[0][3] = who;
        let at = 0x90_6000;
        Portrait { image: 0x14, who, palette: 0, is_turned: false, at, is_drawing: true }
            .put(world, program, 0)?;
    }
    let side = &mut world.sides[0];
    let y = (side.places[0][1] >> 16) & 0x1FF;
    side.places[1][1] = y << 16 | side.places[1][1] & 0xFFFF;
    Ok(())
}

/// One comes in front of the stage and the portrait of who is with them (`0x5966`).
fn step_figures(world: &mut World, program: &Memory) -> Done {
    const COLUMNS: [i32; 2] = [0x90, 0x170];
    let side = &mut world.sides[0];
    if side.step == 0 {
        (side.step, side.counts[1], side.colors) = (1, 2, USUAL[0]);
    }
    if !matches!(side.step, 1 | 2) {
        return Ok(());
    }
    side.counts[1] -= 1;
    if side.counts[1] != 0 {
        return Ok(());
    }
    if side.step == 1 {
        (side.step, side.counts[1]) = (2, 4);
        side.order = [0x2D0A, 0x4621];
        world.signals[0][1] = 1;
        let [x, y] = &mut side.places[2];
        (*x, *y) = (0x600 << 16 | *x & 0xFFFF, 0x700 << 16 | *y & 0xFFFF);
        side.more[1] = [0, 0x200];
        side.more[2] = [0; 2];
        return Ok(());
    }
    side.step = 3;
    side.order[0] |= 4;
    world.signals[0][1] = 2;
    let way = world.signals[0][3];
    side.places[1] = [COLUMNS[usize::from(way)] << 16, 0x300 << 16];
    side.more[1][1] = 0;
    let (who, at) = (world.who[0], 0x90_4600);
    let is_turned = way & 1 != 0;
    Portrait { image: 0x10, who, palette: 0, is_turned, at, is_drawing: false }
        .put(world, program, 0)
}

/// Three words that come one by one (`0x5C5E`).
fn step_signs(world: &mut World, program: &Memory) -> Done {
    const LASTS: u8 = 7;
    const PAGE: i32 = 0x48;
    let way = world.signals[0][2] >> 1;
    match way {
        1 => {
            const LINES: usize = 0x320;
            const COUNT: usize = 48;
            let mut random = world.random;
            let far = (0..COUNT).map(|_| u16::from(random.roll() & 0x7F) + 0x80);
            world.board.move_lines(LINES, far);
            world.random = random;
        }
        _ => {
            let left = &mut world.sides[0].cycle[0];
            *left = left.wrapping_sub(1);
            if *left == 0 {
                change_signs(world, program, way)?;
            }
        }
    }
    let side = &mut world.sides[0];
    let number = &mut world.signals[0][1];
    let mut is_moving = side.step < 3;
    if side.step == 0 {
        side.step = 1;
        side.counts[0] = LASTS;
        (side.order, side.colors) = ([0x2D0E, 0x4621], USUAL[0]);
        *number = world.who[1];
        if side.arg != 0 {
            side.step = 3;
            is_moving = false;
        }
    }
    if is_moving {
        side.counts[0] -= 1;
        if side.counts[0] == 0 {
            side.step += 1;
            side.counts[0] = LASTS;
            *number += 1;
        }
    }
    side.places[1][1] = (PAGE * i32::from(*number)) << 16 | side.places[1][1] & 0xFFFF;
    Ok(())
}

/// Two of them in front of what falls apart (`0x66B8`).
fn step_rivals(world: &mut World, program: &Memory) -> Done {
    const FIRST_BEAT: u8 = 7;
    const SECOND_BEAT: u8 = 0x18;
    const LAST_COLORS: u8 = 0xFF;
    /// All of the ten stones.
    const STONES: u16 = 0x3FF;
    /// The speed of each layer, and what is added to it.
    const FALLS: [[i16; 2]; 3] =
        [[0x2D2D, 0xFD2E_u16 as i16], [0x12D2, 0xFED3_u16 as i16], [0x2D2D, 0xFD2E_u16 as i16]];
    const ENDS: [i16; 3] = [0x140, 0x1A0, 0x280];
    let set = 1;
    if world.sides[set].step == 0 {
        let side = &mut world.sides[set];
        (side.step, side.order, side.colors) = (1, [0x270E, 0x2641], USUAL[1]);
    }
    let side = &mut world.sides[set];
    let gone = &mut world.signals[set][2..];
    match side.step {
        1 if world.beat >= FIRST_BEAT => side.step = 2,
        1 => {}
        2 => {
            const SPEED: i32 = 0xFE80_u16 as i16 as i32;
            let x = &mut side.places[1][0];
            *x += SPEED << 8;
            let mut more = 0;
            if (*x >> 16) as i16 <= 0 {
                *x = 0;
                side.step = 3;
                more = STONES;
            } else if world.clock & 7 == 0 {
                more = 1 << (world.random.roll() & 0xF) & STONES;
            }
            let [high, low] = more.to_be_bytes();
            gone[0] |= high;
            gone[1] |= low;
        }
        3 if world.beat >= SECOND_BEAT => {
            side.step = 4;
            gone[0] |= 0x80;
            side.cycle[1] = 0x1C;
            return cycle(world, program, set, true);
        }
        3 => {}
        4 if side.cycle[1] == LAST_COLORS => {
            side.step = 5;
            side.places[2] = [0x600 << 16, 0x100 << 16];
            (side.light, side.light_speed) = (0, 0x100);
            side.lit[3] = 0x30;
            side.colors = LIT[set];
        }
        4 => {}
        5 => {
            if step_light(world, set) {
                let side = &mut world.sides[set];
                (side.step, side.counts[0], side.colors) = (6, 0, USUAL[set]);
                side.falls = FALLS;
            }
            return Ok(());
        }
        6 => {
            for (layer, end) in ENDS.into_iter().enumerate() {
                if side.counts[0] >> layer & 1 != 0 {
                    continue;
                }
                let [speed, more] = &mut side.falls[layer];
                let y = &mut side.places[layer][1];
                *y += i32::from(*speed) << 8;
                *speed = speed.wrapping_add(*more);
                // Neither of them has a sign, as the game compares them.
                if end as u16 <= (*y >> 16) as u16 {
                    side.counts[0] |= 1 << layer;
                    *y = i32::from(end) << 16 | *y & 0xFFFF;
                }
            }
            if side.counts[0] == 7 {
                side.step = 7;
            }
            return Ok(());
        }
        _ => return Ok(()),
    }
    cycle(world, program, set, false)
}

/// The parts of the title are seen one by one, with the music (`0x6BD0`).
fn step_parts(world: &mut World, program: &Memory) -> Done {
    const FIRST_BEAT: u8 = 0x39;
    const LAST_PART: u8 = 2;
    let set = 0;
    let side = &mut world.sides[set];
    let part = side.counts[1];
    match side.step {
        0 | 1 => {
            if side.step == 0 {
                (side.order, side.colors) = ([0x1E0E, 0x4261], USUAL[0]);
                (side.step, side.counts[1]) = (1, 0);
            }
            let part = side.counts[1];
            if FIRST_BEAT + part > world.beat {
                return Ok(());
            }
            (side.step, side.colors, side.light_speed) = (2, LIT[0], -0x100);
            world.signals[set][0] |= 1 << part;
            if part == LAST_PART {
                side.light_speed = 0xFFE0_u16 as i16;
                let paints = [
                    (1, 0x35_BBF4, 1),
                    (FIRST, 0x36_28B4, 1),
                    (SECOND, 0x36_3B94, 1),
                    (SECOND + 1, 0x36_3C14, 1),
                    (THIRD, 0x36_4894 + 3 * 0x20, 1),
                ];
                paint(world, program, set, &paints)?;
            }
            let which = world.sides[set].lit;
            start_light(world, set, which);
        }
        2 => {
            if !step_light(world, set) {
                return Ok(());
            }
            let side = &mut world.sides[set];
            side.colors = USUAL[0];
            if part == LAST_PART {
                side.step = 3;
                end(world);
            } else {
                side.step = 1;
                side.counts[1] += 1;
            }
        }
        _ => wait(world),
    }
    Ok(())
}

/// The title is all there.
fn end(world: &mut World) {
    const VOICE: u16 = 0x101;
    world.sides[0].counts[0] = 0xFF;
    world.asks = Some(0);
    world.signals[0][3] = 0xF;
    world.says.push(orders::announcer(VOICE));
}

fn wait(world: &mut World) {
    let left = &mut world.sides[0].counts[0];
    *left = left.saturating_sub(1);
    world.is_over |= *left == 0;
}

/// They come from the edges, and the picture shines when they get to somewhere (`0x6F60`).
fn step_paths(world: &mut World) {
    const ALL: u8 = 0xF;
    const LIGHTS: [u16; 5] = [USUAL[0], WHITE, FLASH, BLACK, WHITE];
    let side = &mut world.sides[0];
    if side.step == 0 {
        (side.step, side.order, side.colors) = (1, [0x1E0E, 0x4261], USUAL[0]);
    }
    if side.step == 2 {
        return wait(world);
    }
    let [all, some, turned, _] = &mut world.signals[0];
    if *all == ALL {
        (side.step, side.colors) = (2, USUAL[0]);
        return end(world);
    }
    if *some == ALL {
        side.counts[1] = LIGHTS.len() as u8;
        *some = 0;
    }
    if *turned == ALL {
        *turned = 0;
    }
    if side.counts[1] != 0 {
        side.counts[1] -= 1;
        side.colors = LIGHTS[usize::from(side.counts[1])];
    }
}

/// They come in columns, and then the letters go away (`0x717A`).
fn step_columns(world: &mut World, pool: &mut Pool) {
    const ALL: [u8; 2] = [7, 0xFF];
    const LIGHTS: [u16; 8] = [USUAL[0], WHITE, FLASH, BLACK, WHITE, FLASH, BLACK, WHITE];
    let side = &mut world.sides[0];
    match side.step {
        0 | 1 => {
            if side.step == 0 {
                (side.step, side.order, side.colors) = (1, [0x1E0E, 0x4261], USUAL[0]);
            }
            let [high, low, ..] = &mut world.signals[0];
            if [*high, *low] == ALL {
                [*high, *low] = [0; 2];
                (side.step, side.counts[1]) = (2, LIGHTS.len() as u8);
                (0..4).for_each(|sub| pool.add_part(sub, 3));
                pool.add(0x37, 0xA, 0);
            }
        }
        2 => {
            side.counts[1] -= 1;
            if side.counts[1] == 0 {
                side.step = 3;
            }
            side.colors = LIGHTS[usize::from(side.counts[1])];
        }
        3 => {
            if world.signals[0][0] != 0 {
                side.step = 4;
                world.signals[0][0] = 0;
                (4..8).for_each(|sub| pool.add_part(sub, 3));
                end(world);
            }
        }
        _ => wait(world),
    }
}
