//! How the layers of each stage move: all of them follow the view, and each one goes at its own pace.

use super::{Around, MIDDLE, Mode, Stage, word};
use crate::{
    DataError,
    alpha::fight::{Random, View},
    rom::Memory,
};

/// The stage whose second layer has two pictures.
pub(super) const TWO_PICTURES: u8 = 22;

/// One of the layers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Layer {
    /// Where it is when the view is at the start.
    start: [i16; 2],
    /// The first column that is seen, and how far up it is, before what comes next.
    pub x: i16,
    /// How far up it is.
    pub y: i16,
    /// How far it has gone by itself, with 16 bits of fraction.
    own: [i32; 2],
    /// Where the picture that is seen now is among those that the layer has.
    page: [i16; 2],
    /// Which one of its [maps](Stage::map) it is.
    pub(super) map: usize,
    /// The picture that is seen, or where it is in what it does. Things of the stage can depend on it.
    pub(super) phase: u8,
    /// How many steps it lasts.
    timer: i16,
    speed: i32,
}

impl Layer {
    /// What is seen of it: the first column, and how far up it is. The game adds how far the picture is because of something
    /// that shakes it.
    pub fn place(&self, shaken: i16) -> (i16, i16) {
        (self.x + self.page[0], self.y - shaken + self.page[1])
    }

    /// How far up it is at first.
    pub(super) fn start_height(&self) -> i16 {
        self.start[1]
    }

    /// The height of the picture that is seen now.
    pub(super) fn page_height(&self) -> i16 {
        self.page[1]
    }

    /// How far it has gone by itself to the side.
    pub(super) fn own_x(&self) -> i16 {
        (self.own[0] >> 16) as i16
    }
}

/// What a layer moves for each thing that the view does.
#[derive(Clone, Copy)]
enum Pace {
    Eighth,
    Quarter,
    ThreeEighths,
    Half,
    FiveEighths,
    ThreeQuarters,
    SevenEighths,
    /// The same.
    Full,
    /// As one of the lines of the floor.
    Line(i32),
}

impl Pace {
    fn of(self, distance: i16) -> i16 {
        match self {
            Self::Eighth => distance >> 3,
            Self::Quarter => distance >> 2,
            Self::ThreeEighths => (3 * distance) >> 3,
            Self::Half => distance >> 1,
            Self::FiveEighths => (5 * distance) >> 3,
            Self::ThreeQuarters => distance - (distance >> 2),
            Self::SevenEighths => distance - (distance >> 3),
            Self::Full | Self::Line(_) => distance,
        }
    }
}

/// How a layer of a stage goes: where it starts, and its pace to the side and upwards.
struct Course {
    start: [i16; 2],
    pace: [Pace; 2],
}

/// Those of the first layer (`0x17532`).
fn first(number: u8, mode: Mode) -> Course {
    use Pace::*;
    let is_other = mode == Mode::Other;
    let start = match number {
        0 | 2 | 11 | 22 | 23 => [0x40, 0],
        12 => [MIDDLE, -4],
        14 => [0xA0, 0],
        15 => [0x48, 0],
        6 | 13 | 20 | 24 | 26 | 29 if is_other => [MIDDLE, 0x100],
        _ => [MIDDLE, 0],
    };
    let pace = match number {
        0 | 2 | 11 | 22 | 23 | 25 => [Quarter; 2],
        1 | 3 | 8 | 12 | 26 => [SevenEighths; 2],
        4 | 18 => [FiveEighths; 2],
        7 => [SevenEighths, Full],
        15 => [Eighth; 2],
        28 => [Line(7), Full],
        _ => [Full; 2],
    };
    Course { start, pace }
}

/// Those of the third one (`0x18000`).
fn third(number: u8, mode: Mode) -> Course {
    use Pace::*;
    let start = match number {
        8 | 15 => [MIDDLE, -0x10],
        9 => [0x120, 0],
        12 => [MIDDLE, -4],
        24 => [MIDDLE + 2, 0],
        28 => [0x140, 0],
        6 | 20 if mode == Mode::Other => [MIDDLE, 0x100],
        _ => [MIDDLE, 0],
    };
    let pace = match number {
        0 | 23 => [ThreeQuarters, Quarter],
        2 | 9 | 22 | 25 | 28 => [Half; 2],
        4 | 18 => [Line(9), Full],
        5 | 14 | 24 | 27 => [SevenEighths; 2],
        7 | 13 | 17 | 19 | 26 | 29 => [ThreeQuarters; 2],
        8 => [ThreeEighths; 2],
        12 => [ThreeEighths, ThreeQuarters],
        15 => [ThreeQuarters, Full],
        _ => [Full; 2],
    };
    Course { start, pace }
}

/// The pictures that a layer shows one after the other: how many steps, and where each one is.
struct Pages {
    list: u32,
    count: u8,
}

fn pages(layer: usize, number: u8) -> Option<Pages> {
    let encrypted = |list, count| Some(Pages { list: Memory::encrypted(list), count });
    match (layer, number) {
        (0, 10 | 21 | 30 | 31) => encrypted(0x1_770C, 2),
        (1, TWO_PICTURES) => encrypted(0x1_7D5E, 8),
        (2, 10 | 21 | 30 | 31) => encrypted(0x1_81E0, 16),
        (2, 16) => encrypted(0x1_836C, 4),
        _ => None,
    }
}

/// The stages where the first layer goes up and down.
const FLOATING: [u8; 2] = [17, 19];
/// Where it goes by itself to the side.
const PASSING: u8 = 14;
/// Where it falls at first.
const FALLING: u8 = 28;
/// The sound of what falls there.
const LANDS: u16 = 0xE3;

impl Layer {
    fn turn_page(&mut self, program: &Memory, pages: &Pages) -> Result<(), DataError> {
        let at = pages.list + 8 * u32::from(self.phase);
        self.timer = word(program, at)? as i16;
        self.page = [word(program, at + 2)? as i16, word(program, at + 4)? as i16];
        Ok(())
    }

    /// The next height of a layer that floats (`0x17854`).
    fn float(
        &mut self,
        program: &Memory,
        around: &Around,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const HEIGHTS: u32 = Memory::encrypted(0x1_7876);
        let at = HEIGHTS + 4 * u32::from(self.phase);
        let more = random.roll().wrapping_add(around.view.steps) & 0xF;
        self.own[1] = i32::from(word(program, at)? as i16) << 16;
        self.timer = word(program, at + 2)? as i16 + i16::from(more);
        Ok(())
    }
}

/// The three of them when a fight starts.
pub(super) fn start(
    program: &Memory,
    number: u8,
    mode: Mode,
    is_first: bool,
    view: &View,
    random: &mut Random,
) -> Result<[Layer; 3], DataError> {
    let courses = [first(number, mode).start, [MIDDLE, 0], third(number, mode).start];
    let mut layers = courses.map(|start| Layer { start, ..Layer::default() });
    for (index, layer) in layers.iter_mut().enumerate() {
        if let Some(pages) = pages(index, number) {
            layer.turn_page(program, &pages)?;
        }
    }
    let [floating, second, _] = &mut layers;
    if matches!(number, 4 | 17 | 18 | 19 | 26) && mode == Mode::Other {
        second.page[1] = 0x100;
    }
    if FLOATING.contains(&number) {
        floating.float(program, &Around { view: *view, ..Around::default() }, random)?;
    }
    if number == FALLING && is_first {
        floating.own[1] = -0x100 << 16;
    }
    for layer in &mut layers {
        let [x, y] = layer.start;
        (layer.x, layer.y) = (x, y + (layer.own[1] >> 16) as i16);
    }
    Ok(layers)
}

/// The first layer goes on up and down from where it was in the last stage. It says whether it does.
pub(super) fn go_on(
    stage: &mut Stage,
    last: &Stage,
    program: &Memory,
    view: &View,
    random: &mut Random,
) -> Result<bool, DataError> {
    if !FLOATING.contains(&stage.number) {
        return Ok(false);
    }
    let [old, ..] = &last.layers;
    // The place in the list of the pictures is counted by eights, and in that of the heights, by fours.
    let is_paged = pages(0, last.number).is_some();
    let layer = &mut stage.layers[0];
    layer.phase = if is_paged { 2 * old.phase } else { old.phase };
    layer.float(program, &Around { view: *view, ..Around::default() }, random)?;
    layer.y = layer.start[1] + (layer.own[1] >> 16) as i16;
    Ok(true)
}

/// Moves them for a step.
pub(super) fn step(
    stage: &mut Stage,
    program: &Memory,
    around: &Around,
    random: &mut Random,
) -> Result<(), DataError> {
    let number = stage.number;
    let is_still = around.is_still();
    for (index, layer) in stage.layers.iter_mut().enumerate() {
        if let Some(pages) = pages(index, number)
            && !is_still
        {
            layer.timer -= 1;
            if layer.timer == 0 {
                layer.phase = (layer.phase + 1) % pages.count;
                layer.turn_page(program, &pages)?;
                if index == 1 {
                    layer.map = usize::from(layer.phase / 4);
                }
            }
        }
    }
    if !around.is_unseen {
        stage.floor.step(number, around.view.x - MIDDLE, is_still);
    }

    let layer = &mut stage.layers[0];
    if FLOATING.contains(&number) && !is_still {
        layer.timer -= 1;
        if layer.timer == 0 {
            layer.phase = (layer.phase + 1) % 8;
            layer.float(program, around, random)?;
        }
    }
    if number == PASSING && !is_still {
        layer.own[0] = (layer.own[0] - 0x2_0000) & 0x1FF_FFFF;
    }
    if number == FALLING && layer.own[1] < 0 && !around.is_hidden {
        layer.speed += 0x8000;
        layer.own[1] += layer.speed;
        if layer.own[1] >= 0 {
            layer.own[1] = 0;
            stage.shake = 0x40;
            stage.sound = Some(LANDS);
        }
    }

    (stage.layers[1].x, stage.layers[1].y) = (around.view.x, around.view.y);
    // What the wall has moved with the floor.
    let distance = around.view.x - MIDDLE + (stage.floor.wall() >> 16) as i16;
    let courses = [(0, first(number, stage.mode)), (2, third(number, stage.mode))];
    for (index, Course { pace: [to_side, up], .. }) in courses {
        let layer = &mut stage.layers[index];
        let distance = match to_side {
            Pace::Line(line) => around.view.x - MIDDLE + stage.floor.shift(program, line)?,
            _ => distance,
        };
        layer.x = layer.start[0] + to_side.of(distance) + (layer.own[0] >> 16) as i16;
        layer.y = layer.start[1] + up.of(around.view.y) + (layer.own[1] >> 16) as i16;
    }
    Ok(())
}
