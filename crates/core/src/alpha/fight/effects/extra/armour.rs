//! What *Guy* and *Cody* come in with when they meet (`0x902DE`): the pieces of each one fall while the other one hits
//! them, wait until enough blows have been given, and jump away in two halves.

use super::super::place_at;
use super::{COMMON, Effect, Extra, Half, What, World, change, extra};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        fight::{FLOOR, Player},
        scene::{PALETTES, Paint},
        stage::Animation,
    },
    rom::Memory,
};

const PIECES: u32 = 0x1A_B486;
const SMOKE: u32 = 0x9_0D08;
const LANDS: u16 = 0x258;
const PIECE: u8 = 3;
/// They share the last one of the table.
const HALVES: [u8; 2] = [5, 6];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Armour {
    /// Two leaves that fall when *Guy* jumps in.
    Leaves,
    /// How he was some steps ago.
    Image,
    /// A piece that falls. It is its place in the tables, for how many blows it shows itself, and for how many it goes away.
    Falls {
        place: u8,
        shows: u8,
        leaves: u8,
    },
    /// The same, but it is on the floor and *Cody* goes after it.
    Waits {
        place: u8,
        shows: u8,
        leaves: u8,
    },
    /// Both halves of one of them jump away. There are several ways.
    Breaks(u8),
    /// What is left of one of them, and what comes out of it.
    Cloud,
    Light,
}
use Armour::*;

fn armour(what: Armour, by: &Player) -> Effect {
    extra(What::Armour(what), by)
}

/// How *Guy* has been, one after the other (`0x42FA2`).
pub(in crate::alpha::fight) fn images(by: &Player) -> [Effect; 4] {
    [0x10, 0xC, 8, 4].map(|steps| {
        let mut image = armour(Image, by);
        change(&mut image, |one| one.count = steps);
        image
    })
}

/// What falls when he jumps in (`0x42FC4`).
pub(in crate::alpha::fight) fn leaves(by: &Player) -> [Effect; 3] {
    [Leaves; 3].map(|one| armour(one, by))
}

fn pieces<const COUNT: usize>(
    by: &Player,
    in_order: u8,
    pieces: [(Armour, u8, bool); COUNT],
) -> [Effect; COUNT] {
    let mut pieces = pieces.map(|(what, row, turns)| {
        let mut piece = armour(what, by);
        (piece.row, piece.turns) = (row, [turns, false]);
        piece
    });
    change(&mut pieces[0], |one| one.group = [in_order, COUNT as u8]);
    pieces
}

/// The pieces of *Guy* (`0x42FE2`).
pub(in crate::alpha::fight) fn armour_of_guy(by: &Player) -> [Effect; 7] {
    const NEVER: u8 = 0xFF;
    let falls = |place, shows| Falls { place, shows, leaves: NEVER };
    pieces(
        by,
        4,
        [
            (falls(4, 3), 2, true),
            (falls(5, 4), 2, false),
            (falls(0, 2), 2, true),
            (falls(1, 1), 2, true),
            (falls(2, 2), 4, false),
            (falls(3, 3), 4, false),
            (falls(6, 5), 4, false),
        ],
    )
}

/// Those of *Cody* (`0x6753E`).
pub(in crate::alpha::fight) fn armour_of_cody(by: &Player) -> [Effect; 5] {
    let waits = |place, shows, leaves| Waits { place, shows, leaves };
    pieces(
        by,
        3,
        [
            (waits(4, 2, 3), 4, true),
            (waits(0, 3, 4), 4, true),
            (waits(1, 6, 8), 4, true),
            (waits(2, 1, 1), 6, true),
            (waits(3, 4, 5), 6, true),
        ],
    )
}

impl Armour {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        match self {
            Leaves => step_leaves(extra, effect, world, is_new)?,
            Image => step_image(extra, effect, world, is_new),
            Falls { place, shows, leaves } => {
                if is_new {
                    return start_fall(extra, effect, world, place);
                }
                step_fall(extra, effect, world, [shows, leaves])?;
            }
            Waits { place, .. } if is_new => start_waiting(extra, effect, world, place)?,
            Waits { place, shows, leaves } => {
                wait(extra, effect, world, [place, shows, leaves])?;
            }
            Breaks(way) => step_break(extra, effect, world, is_new, way)?,
            Cloud => step_cloud(extra, effect, world, is_new)?,
            Light => {
                if is_new {
                    effect.row = 0;
                    effect.is_seen = false;
                    effect.turns = [false; 2];
                    effect.layer = None;
                    (effect.of, effect.part) = (None, COMMON);
                    effect.animation = Animation::of(world.program, SMOKE, effect.side)?;
                } else {
                    extra.ends = extra.has_counted();
                }
            }
        }
        Ok(())
    }
}

/// With the graphics and the colors of a player.
fn paint(effect: &mut Effect, side: u8) {
    effect.of = Some(side);
    effect.palette = Some(Paint::Further(PALETTES * side));
}

fn step_leaves(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    is_new: bool,
) -> Result<(), DataError> {
    /// Where each half stops.
    const FLOORS: [i32; 2] = [4 << 16, 0x28 << 16];
    if is_new {
        const WAYS: u32 = Memory::encrypted(0x9_0C88);
        let is_second = effect.side != 0;
        effect.row = 4;
        effect.turns = [is_second, false];
        paint(effect, effect.side);
        let from = if is_second { 0x1B0 } else { -0x30 };
        let across = i32::from(world.random.roll() & 0x1F) - 0x10 + from;
        let up = i32::from(world.random.roll() & 0x3F) + 0x48;
        let way = WAYS + u32::from(world.random.roll() & 0x70);
        let read = |at: u32| -> Result<i32, DataError> {
            Ok(i32::from(word(world.program, way + 2 * at)? as i16) << 8)
        };
        for (half, at) in extra.halves.iter_mut().zip([0, 4]) {
            half.at = [world.view() + (across << 16), up << 16];
            half.speed = [read(at)?, read(at + 2)?];
            half.faster = [read(at + 1)?, read(at + 3)?];
            if is_second {
                (half.speed[0], half.faster[0]) = (-half.speed[0], -half.faster[0]);
            }
        }
        for (half, index) in extra.halves.iter_mut().zip(HALVES) {
            half.animation = Animation::of(world.program, PIECES, index)?;
        }
        effect.is_seen = false;
        return Ok(());
    }
    for (half, floor) in extra.halves.iter_mut().zip(FLOORS) {
        if half.is_gone {
            continue;
        }
        half.go();
        half.is_gone = half.at[1] >> 16 <= floor >> 16;
    }
    let view = world.around.view;
    let is_first = effect.is_turn(view.all_pictures);
    extra.halves[usize::from(!is_first)].show(effect);
    if effect.is_seen {
        effect.see(view);
    }
    if extra.halves.iter().all(|one| one.is_gone) {
        extra.ends = true;
    }
    Ok(())
}

fn step_image(extra: &mut Extra, effect: &mut Effect, world: &World<'_>, is_new: bool) {
    let by = world.owner(effect);
    if is_new {
        effect.row = 4;
        effect.turns = [by.looks_right, false];
        paint(effect, effect.side);
    }
    effect.is_seen = false;
    if !extra.has_counted() {
        if extra.part == 1 {
            effect.see(world.around.view);
        }
    } else if extra.part == 0 {
        extra.next();
        extra.count = 0x10;
        effect.go_to([by.column(), by.row()].map(super::near));
        extra.picture = Some(by.animation.frame.sprite);
    } else {
        extra.ends = true;
    }
}

fn start_fall(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    place: u8,
) -> Result<(), DataError> {
    const WAITS: u32 = Memory::encrypted(0x9_0530);
    const COLUMNS: u32 = Memory::encrypted(0x9_0538);
    const ROWS: u32 = Memory::encrypted(0x9_0548);
    const TOP: i32 = 0x100 << 16;
    let program = world.program;
    let by = world.owner(effect);
    effect.turns[0] ^= by.looks_right;
    paint(effect, effect.side);
    extra.count = byte(program, WAITS + u32::from(place))?.into();
    let across = i32::from(word(program, COLUMNS + 2 * u32::from(place))? as i16) << 16;
    let up = i32::from(word(program, ROWS + 2 * u32::from(place))? as i16) << 16;
    effect.x = by.x + if effect.side == 0 { across } else { -across };
    place_at(&mut effect.y, TOP);
    extra.floor = FLOOR + up;
    extra.faster = [0, -0x5800];
    effect.animation = Animation::of(program, PIECES, PIECE)?;
    Ok(())
}

fn step_fall(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    [shows, leaves]: [u8; 2],
) -> Result<(), DataError> {
    const SHAKES: u8 = 8;
    let told = world.owner(effect).marks_told();
    if extra.part == 0 {
        if !extra.has_counted() {
            return Ok(());
        }
        extra.next();
    }
    match extra.part {
        1 => {
            if extra.fall(effect) {
                extra.next();
                *world.shakes += SHAKES;
            }
            return Ok(());
        }
        2 if told == shows => {
            extra.next();
            effect.animation.left = 1;
            effect.animation.step(world.program)?;
        }
        _ => {}
    }
    if told > 0x7F || told == leaves {
        break_it(extra, effect, world);
    }
    Ok(())
}

fn start_waiting(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    place: u8,
) -> Result<(), DataError> {
    const ROWS: u32 = Memory::encrypted(0x9_08BE);
    const COLUMNS: u32 = Memory::encrypted(0x9_08AE);
    const SECOND: i32 = 0x180 << 16;
    let program = world.program;
    effect.turns[0] ^= world.owner(effect).looks_right;
    paint(effect, world.around.players.against(effect.side).side);
    let from = |table: u32| -> Result<i32, DataError> {
        Ok(i32::from(word(program, table + 2 * u32::from(place))? as i16) << 16)
    };
    let across = from(COLUMNS)?;
    place_at(&mut effect.x, world.view() + if effect.side == 0 { across } else { SECOND - across });
    place_at(&mut effect.y, FLOOR + from(ROWS)?);
    effect.animation = Animation::of(program, PIECES, PIECE)?;
    let _ = extra;
    Ok(())
}

fn wait(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    [place, shows, leaves]: [u8; 3],
) -> Result<(), DataError> {
    /// The one that goes with him, and does not break where it is.
    const STAYS: u8 = 1;
    const SEEN: i32 = 0x180;
    let by = world.owner(effect);
    let told = by.marks_told();
    match extra.part {
        0 if told == shows => {
            extra.next();
            effect.animation.left = 1;
            effect.animation.step(world.program)?;
        }
        1 if told == leaves => {
            extra.next();
            if place != STAYS {
                world.say(effect, LANDS);
                break_it(extra, effect, world);
            }
            effect.row = 0;
        }
        2.. => {
            const WHERE: u32 = Memory::encrypted(0x9_0976);
            /// Which frames have their leg in it.
            const WHICH: u32 = 0x10;
            let which = byte(world.program, by.animation.frame.address + WHICH)?;
            if which != 0 {
                let at = WHERE + 4 * u32::from(which.wrapping_sub(3) & 3);
                let [x, y] = [word(world.program, at)?, word(world.program, at + 2)?]
                    .map(|one| i32::from(one as i16) << 16);
                effect.x = by.x + if effect.side == 0 { -x } else { x };
                effect.y = by.y + y;
            }
            let column = (effect.x >> 16) - (world.view() >> 16);
            if !(0..=SEEN).contains(&column) {
                world.say(effect, LANDS);
                break_it(extra, effect, world);
            }
        }
        _ => {}
    }
    Ok(())
}

/// Its halves start to go away in the next step (`0x90994`).
fn break_it(extra: &mut Extra, effect: &mut Effect, world: &mut World<'_>) {
    let way = match extra.what {
        What::Armour(Falls { place, .. }) => place,
        What::Armour(Waits { place, .. }) => 7 + place,
        _ => return,
    };
    // *Guy* loses the last one of his in a cloud.
    if way == 1 {
        let mut cloud = armour(Cloud, world.owner(effect));
        cloud.side = effect.side;
        world.more.push(cloud);
    }
    extra.what = What::Armour(Breaks(way));
    extra.part = 0;
    effect.is_new = true;
}

fn step_break(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    is_new: bool,
    way: u8,
) -> Result<(), DataError> {
    let program = world.program;
    if is_new {
        const WAYS: u32 = 0x9_0B72;
        const BEHIND: u8 = 6;
        let by = world.owner(effect);
        effect.turns[0] = by.looks_right ^ (effect.row >= BEHIND);
        extra.floor = FLOOR - (0x28 << 16);
        let at = WAYS + 0x10 * u32::from(way);
        let read = |index: u32| -> Result<i32, DataError> {
            Ok(i32::from(word(program, at + 2 * index)? as i16) << 8)
        };
        for (index, half) in (0u32..).zip(&mut extra.halves) {
            let [x, y, more_x, more_y] =
                [read(index)?, read(index + 2)?, read(index + 4)?, read(index + 6)?];
            let sign = if effect.side == 0 { 1 } else { -1 };
            *half = Half {
                at: [effect.x, effect.y],
                speed: [sign * x, y],
                faster: [sign * more_x, more_y],
                animation: Animation::of(program, PIECES, HALVES[index as usize])?,
                ..Half::default()
            };
        }
    } else {
        for half in &mut extra.halves {
            if half.is_gone {
                continue;
            }
            half.go();
            half.is_gone = half.speed[1] < 0 && half.at[1] >> 16 <= extra.floor >> 16;
        }
        extra.ends = extra.halves.iter().all(|one| one.is_gone);
    }
    extra.halves[usize::from(!world.is_turn(effect))].show(effect);
    if effect.is_seen {
        effect.see(world.around.view);
    }
    Ok(())
}

fn step_cloud(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    is_new: bool,
) -> Result<(), DataError> {
    const PALETTE: u8 = 0x16;
    const PICTURE: u8 = 2;
    const WHERE: u32 = Memory::encrypted(0x9_077C);
    let program = world.program;
    if is_new {
        effect.row = 4;
        effect.turns = [world.owner(effect).looks_right, false];
        effect.palette = Some(Paint::Only(PALETTE));
        effect.part = COMMON;
        let from = if effect.side == 0 { 0x5E } else { 0x122 };
        place_at(&mut effect.x, world.view() + (from << 16));
        place_at(&mut effect.y, FLOOR + (4 << 16));
        extra.count = 0x52;
        effect.animation = Animation::of(program, SMOKE, PICTURE)?;
    } else if extra.has_counted() {
        if extra.part == 1 {
            extra.ends = true;
            return Ok(());
        }
        extra.next();
        extra.count = 0x20;
        effect.layer = None;
        let at = WHERE + 4 * u32::from(effect.side);
        effect.go_to(
            [word(program, at)?, word(program, at + 2)?].map(|one| i32::from(one as i16) << 16),
        );
        let mut light = armour(Light, world.owner(effect));
        [light.x, light.y] = [effect.x, effect.y];
        change(&mut light, |one| one.count = 0x20);
        world.more.push(light);
    }
    Ok(())
}
