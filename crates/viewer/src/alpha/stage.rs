//! Compares the stages of *Street Fighter Alpha 3* with a dump of every step.

use fightnow_core::alpha::{
    AlphaSet,
    fight::{Random, View},
    stage::{Around, Ending, Mode, Stage},
};

/// What `tools/mame/alpha_stage.lua` writes for each step, after its size: the picture and some words...
const WORDS: usize = 4;
const LOW: usize = WORDS + 2 * 8;
/// ...the memory from `0xFF8000`, the things of the stage, the colors and, in some of the steps, the tiles.
const THINGS: usize = LOW + 0x400;
const COLORS: usize = THINGS + 0x800;
const TILES: usize = COLORS + 0x1000;
const LINES: usize = TILES + 0xC000;
const SECOND_PICTURE: usize = LINES + 0x2000;
const END: usize = SECOND_PICTURE + 0x4000;
/// Where the layers are in the memory, and how many bytes each one takes.
const LAYERS: usize = 0x200;
const LAYER: usize = 0x80;
const THING: usize = 0x80;
/// The first color that is of the stage.
const OWN_COLORS: usize = 15 * 16;
/// The ones of what is thrown and of the rest of the fight.
const OTHER_COLORS: std::ops::Range<usize> = 21 * 16..32 * 16;

/// At least so many pictures go by without a step when a round starts.
const LOADING: u32 = 3;
/// Of the steps that are counted, how many there are from when the stage is made until its first step ends.
const STEPS_BEFORE: u8 = 2;
/// All of a color but its brightness, which changes when the picture comes and goes.
const HUE: u16 = 0xFFF;

struct Seen<'a>(&'a [u8]);

impl Seen<'_> {
    fn word_at(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.0[at], self.0[at + 1]])
    }

    fn long_at(&self, at: usize) -> u32 {
        u32::from(self.word_at(at)) << 16 | u32::from(self.word_at(at + 2))
    }

    /// One of the first words.
    fn word(&self, index: usize) -> u16 {
        self.word_at(WORDS + 2 * index)
    }

    fn byte(&self, at: usize) -> u8 {
        self.0[LOW + at]
    }

    fn low(&self, at: usize) -> u16 {
        self.word_at(LOW + at)
    }

    /// What the step that ended here had to know.
    fn around(&self) -> Around {
        let [_, steps] = self.word(2).to_be_bytes();
        let ending = match self.word(4).to_be_bytes() {
            [0, _] => Ending::None,
            [_, 0] => Ending::Over,
            _ => Ending::Slow,
        };
        Around {
            view: View {
                x: self.low(0x290) as i16,
                y: self.low(0x294) as i16,
                steps,
                ..View::default()
            },
            players: [self.word(5) as i16, self.word(6) as i16],
            is_frozen: self.word(3) >> 8 != 0,
            is_extra: self.word(3) & 0xFF != 0,
            ending,
            ..Around::default()
        }
    }
}

fn records(dump: &[u8]) -> Option<Vec<Seen<'_>>> {
    let mut rest = dump;
    let mut records = Vec::new();
    while let Some((size, after)) = rest.split_first_chunk() {
        let (record, after) = after.split_at_checked(u32::from_be_bytes(*size) as usize)?;
        if record.len() != TILES && record.len() != END {
            return None;
        }
        records.push(Seen(record));
        rest = after;
    }
    Some(records)
}

/// Follows the stage of a dump from its start.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    let program = &set.program;
    let error = |e: fightnow_core::DataError| e.to_string();
    let records = records(dump).ok_or("not a dump made with tools/mame/alpha_stage.lua")?;
    let [first, steps @ ..] = &records[..] else { return Err("it is empty".into()) };
    let number = (first.low(0x100) / 2) as u8;
    let mode = match first.word(7) {
        0 => Mode::Alone,
        8 => Mode::Other,
        _ => Mode::Versus,
    };
    let mut random = Random(first.word(0));
    let start = |record: &Seen, is_first, random: &mut Random| {
        let around = record.around();
        let before = if is_first { 0 } else { STEPS_BEFORE };
        let view = View { steps: around.view.steps.wrapping_sub(before), ..around.view };
        let mut stage =
            Stage::new(program, number, mode, is_first, &view, random).map_err(error)?;
        if !is_first {
            // There has already been a step.
            *random = Random(record.word(0));
            stage.move_layers(program, &around, random).map_err(error)?;
            *random = Random(record.word(1));
            stage.move_things(program, &around, random).map_err(error)?;
        }

        let found = differences(set, &stage, record)?;
        if found.is_empty() {
            return Ok(stage);
        }
        let picture = record.long_at(0);
        Err(format!(
            "stage {number}, at the start, in picture {picture}:\n  {}",
            found.join("\n  ")
        ))
    };
    let mut stage = start(first, true, &mut random)?;
    let mut pictures = 0;
    let mut rounds = 1;
    for (index, record) in steps.iter().enumerate() {
        // Between two rounds there are some pictures without steps, and what is there at the end of the first one is already gone.
        if steps.get(index + 1).is_some_and(|next| next.long_at(0) > record.long_at(0) + LOADING) {
            continue;
        }
        if record.long_at(0) > records[index].long_at(0) + LOADING {
            // What there was when the first one ended.
            random = Random(records[index].low(0xAE));
            stage = start(record, false, &mut random)?;
            rounds += 1;
            continue;
        }
        // It was looked at when the step started.
        let [is_hidden, is_unseen] = [0x8C, 0x118].map(|at| records[index].byte(at) != 0);
        let around = Around { is_hidden, is_unseen, ..record.around() };
        // The players go first, and some of their blows shake everything. The dump has already counted this step.
        match records[index].byte(0x123) {
            0 => {}
            left => stage.shake = left + 1,
        }
        random = Random(record.word(0));
        stage.move_layers(program, &around, &mut random).map_err(error)?;
        random = Random(record.word(1));
        stage.move_things(program, &around, &mut random).map_err(error)?;
        let found = differences(set, &stage, record)?;
        if !found.is_empty() {
            let picture = record.long_at(0);
            return Err(format!(
                "stage {number}, step {}, in picture {picture}:\n  {}",
                index + 1,
                found.join("\n  ")
            ));
        }
        pictures += usize::from(record.0.len() == END);
    }
    Ok(format!(
        "OK: stage {number}, {} steps in {rounds} rounds, and {pictures} times all of its tiles",
        steps.len()
    ))
}

fn differences(set: &AlphaSet, stage: &Stage, seen: &Seen) -> Result<Vec<String>, String> {
    let error = |e: fightnow_core::DataError| e.to_string();
    let mut found = Vec::new();
    for (index, layer) in stage.layers.iter().enumerate() {
        let at = LAYERS + LAYER * index;
        let place = [0x10, 0x14].map(|field| seen.low(at + field) as i16);
        if [layer.x, layer.y] != place {
            found.push(format!("layer {index}: at {}, {} and not {place:?}", layer.x, layer.y));
        }
        // What the hardware takes.
        let mask = [0x1FF, 0x3FF, 0x7FF][index];
        let place = [0x22, 0x24].map(|field| seen.low(field + 4 * index));
        let (x, y) = layer.place(stage.shaken);
        let own = [x as u16 & mask, y as u16 & mask];
        if own != place {
            found.push(format!("layer {index}: seen at {own:x?} and not {place:x?}"));
        }
    }
    let wall = seen.long_at(LOW + 0x398) as i32;
    if stage.floor.wall() != wall {
        found.push(format!("the wall: {:x} and not {wall:x}", stage.floor.wall()));
    }
    for (place, thing) in stage.things.iter().enumerate() {
        let at = THINGS + THING * place;
        let byte = |field: usize| seen.0[at + field];
        let is_there = byte(0) != 0;
        let Some(thing) = thing else {
            if is_there {
                found.push(format!("thing {place}: there should be one"));
            }
            continue;
        };
        let what = format!("thing {place}, of kind {:x} ({})", thing.kind, thing.index);
        if !is_there {
            found.push(format!("{what}: it should not be"));
            continue;
        }
        if thing.frame() == 0 {
            // What has just been put has what there was in its place.
            continue;
        }
        let mut compare = |name: &str, own: u32, wanted: u32| {
            if own != wanted {
                found.push(format!("{what}: {name} {own:x} and not {wanted:x}"));
            }
        };
        let long = |field| seen.long_at(at + field);
        // Those with two sides have something else in the fraction.
        let shift = if thing.kind == 3 { 16 } else { 0 };
        compare("x", thing.x as u32 >> shift, long(0x10) >> shift);
        compare("y", thing.y as u32 >> shift, long(0x14) >> shift);
        compare("priority", thing.priority.into(), seen.word_at(at + 0x18).into());
        compare("picture", thing.frame(), long(0x1C));
        compare("steps", thing.animation.left.into(), byte(0x32).into());
    }
    let colors = stage.colors.iter().enumerate().skip(OWN_COLORS);
    let wrong: Vec<_> = colors
        .filter(|(index, _)| !OTHER_COLORS.contains(index))
        .filter(|(index, color)| (**color ^ seen.word_at(COLORS + 2 * index)) & HUE != 0)
        .map(|(index, _)| index)
        .collect();
    if let Some(index) = wrong.first() {
        let (own, wanted) = (stage.colors[*index], seen.word_at(COLORS + 2 * index));
        let count = wrong.len();
        found.push(format!(
            "{count} colors; {} of palette {}: {own:x} and not {wanted:x}",
            index % 16,
            index / 16
        ));
    }
    if seen.0.len() != END {
        return Ok(found);
    }
    for (layer, side) in [8, 16, 32].into_iter().enumerate() {
        // What there is out of the picture may be from before.
        let (x, y) = stage.layers[layer].place(stage.shaken);
        let map = stage.map(layer);
        let start = match layer {
            0 => TILES,
            1 if seen.low(0x1A) == 0x9140 => SECOND_PICTURE,
            1 => TILES + 0x4000,
            _ => TILES + 0x8000,
        };
        let mut wrong = 0;
        let mut first = None;
        for down in (0..224 + side).step_by(side as usize) {
            for across in (0..384 + side).step_by(side as usize) {
                let column = (i32::from(x) + across).div_euclid(side) as usize;
                let height = [0x100, 0x300, 0x700][layer] - i32::from(y) + 16;
                let row = (height + down).div_euclid(side) as usize % 64;
                let low = column % 64;
                let place = match layer {
                    0 => (row & 0x1F) + low * 32 + (row & 0x20) * 64,
                    1 => (row & 0xF) + low * 16 + (row & 0x30) * 64,
                    _ => (row & 0x7) + low * 8 + (row & 0x38) * 64,
                };
                let wanted = [0, 2].map(|at| seen.word_at(start + 4 * place + at));
                let tile = map.tile(column, row).unwrap_or_default();
                if [tile.code, tile.attributes] != wanted {
                    wrong += 1;
                    first.get_or_insert((column, row, tile, wanted));
                }
            }
        }
        if let Some((column, row, tile, wanted)) = first {
            found.push(format!(
                "layer {layer}: {wrong} tiles; in {column}, {row}: {tile:x?} and not {wanted:x?}"
            ));
        }
    }
    // The lines of the second layer that are seen.
    let table = LINES + 0x100 * usize::from(seen.low(0x1E) - 0x90E0);
    let mut wrong = Vec::new();
    for line in 0..224 {
        let index = (0x300 - i32::from(seen.low(0x2E)) + 16 + line) & 0x3FF;
        let above = 0x3D8 - index;
        let own = stage.floor.shift(&set.program, above).map_err(error)?;
        let wanted = seen.word_at(table + 2 * index as usize).wrapping_sub(0xC0) as i16;
        if own != wanted {
            wrong.push((above, own, wanted));
        }
    }
    if let Some((above, own, wanted)) = wrong.first() {
        found.push(format!("{} lines; {above}: {own} and not {wanted}", wrong.len()));
    }
    Ok(found)
}
