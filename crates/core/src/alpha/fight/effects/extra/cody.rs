//! What goes with *Cody* and his stones (`0x931C4`).

use super::super::place_at;
use super::{super::FRACTION, Effect, Extra, What, World, extra, karin::shadow, near};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player, shot::Flight},
        scene::Paint,
        stage::Animation,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cody {
    /// Around him, when he starts to kick (`0x9337C`).
    Glow,
    /// One of the two that go with the stone until it hits something, and whether they already fall (`0x933A6`).
    Pebble { is_small: bool, falls: bool },
    /// It takes him away after he has won, and maybe it comes back (`0x92F0E` and `0x93046`).
    Car { comes_back: bool },
}
use Cody::*;

pub(in crate::alpha::fight) fn glow_of_cody(by: &Player) -> Effect {
    extra(What::Cody(Glow), by)
}

pub(in crate::alpha::fight) fn pebbles(by: &Player) -> [Effect; 2] {
    [true, false].map(|is_small| extra(What::Cody(Pebble { is_small, falls: false }), by))
}

pub(in crate::alpha::fight) fn car(by: &Player) -> Effect {
    extra(What::Cody(Car { comes_back: false }), by)
}

pub(in crate::alpha::fight) fn car_that_comes_back(by: &Player) -> Effect {
    extra(What::Cody(Car { comes_back: true }), by)
}

const LIST: u32 = 0x27_6258;

impl Cody {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        if let Car { comes_back } = self {
            return step_car(extra, effect, world, is_new, comes_back);
        }
        const LATER: [i32; 2] = [2 << 16, -0x4000];
        let program = world.program;
        if is_new {
            let by = world.owner(effect);
            effect.is_seen = false;
            effect.row = 2;
            effect.turns = [by.looks_right, false];
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            put(effect, by.x, by.y);
            extra.floor = FLOOR;
            let show = match self {
                Glow => 0xAB,
                Pebble { is_small: true, .. } => {
                    extra.speed = [by.ahead(-4 << 16), 9 << 16];
                    extra.faster = [by.ahead(0x500), -0x1_8000];
                    0xA8
                }
                Pebble { .. } => {
                    extra.speed = [by.ahead(-0x2_8000), 6 << 16];
                    extra.faster = [by.ahead(0x500), -0xE000];
                    0xA9
                }
                Car { .. } => return Ok(()),
            };
            effect.animation = Animation::of(program, LIST, show)?;
            return Ok(());
        }
        match self {
            Glow => {
                if !world.around.is_frozen {
                    if effect.animation.is_over() {
                        extra.end(effect);
                        return Ok(());
                    }
                    effect.animation.step(program)?;
                }
                effect.see(world.around.view);
            }
            Pebble { is_small, falls: false } => {
                let Some(stone) = world.around.shots.stone_of(effect.side) else {
                    extra.end(effect);
                    return Ok(());
                };
                let [ahead, up] = if is_small { [-0xA, 3] } else { [6, 6] };
                let ahead = if effect.turns[0] { ahead } else { -ahead };
                put(effect, stone.x + (ahead << 16), stone.y + (up << 16));
                if matches!(stone.flight, Flight::End(_)) {
                    extra.what = What::Cody(Pebble { is_small, falls: true });
                }
                effect.animation.step(program)?;
            }
            Pebble { falls: true, .. } => {
                extra.go(effect);
                if extra.lands(effect) {
                    [extra.speed[1], extra.faster[1]] = LATER;
                    extra.part += 1;
                    extra.ends = extra.part > 1;
                }
                effect.animation.step(program)?;
                effect.is_seen = world.around.view.pictures & 1 != 0;
            }
            Car { .. } => {}
        }
        Ok(())
    }
}

/// It goes there, with the fractions that it already has.
fn put(effect: &mut Effect, x: i32, y: i32) {
    effect.x = x & !FRACTION | effect.x & FRACTION;
    effect.y = y & !FRACTION | effect.y & FRACTION;
}

/// It stops for him and leaves. When it comes back, it flies away as soon as he hits it.
fn step_car(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    is_new: bool,
    comes_back: bool,
) -> Result<(), DataError> {
    const BRAKES: u8 = 0x24;
    const RUNS: u8 = 0x25;
    let program = world.program;
    let show = |index: u8| Animation::of(program, LIST, index);
    let by = world.owner(effect);
    if is_new {
        effect.row = 4;
        effect.turns = [by.looks_right, false];
        effect.of = Some(effect.side);
        effect.palette = Some(Paint::of(effect.side));
        // What was in its place before leaves what is after the point.
        let rest = effect.x & FRACTION;
        effect.y = FLOOR | effect.y & FRACTION;
        effect.is_seen = false;
        if comes_back {
            place_at(
                &mut effect.x,
                rest + world.view() + (if by.looks_right { -0x160 } else { 0x2E0 } << 16),
            );
            extra.speed = [by.ahead(0xC << 16), 0];
            effect.animation = show(0xAC)?;
        } else {
            place_at(&mut effect.x, rest + near(by.column()) - by.ahead(0x180 << 16));
            extra.speed = [by.ahead(4 << 16), 0];
            effect.animation = show(0xA3)?;
            world.more.push(shadow(effect.place, by));
        }
        return Ok(());
    }
    let sign = if effect.turns[0] { 1 } else { -1 };
    let mut sound = None;
    let is_marked = effect.animation.mark[1] != 0;
    let is_leaving = extra.part == if comes_back { 1 } else { 2 };
    if is_marked && (comes_back != is_leaving) {
        effect.animation.mark[1] = 0;
        sound = Some(RUNS);
    }
    if comes_back && !is_leaving && by.animation.frame.attack != 0 {
        extra.next();
        extra.speed = [sign * (-0xA << 16), 6 << 16];
        extra.faster = [0, -0x4800];
        effect.animation = show(0xA5)?;
    }
    if comes_back || extra.part != 1 {
        extra.go(effect);
    }
    let column = (effect.x.wrapping_sub(world.view()) >> 16) as i16;
    if is_leaving {
        extra.ends = !(-0x50..=0x1D0).contains(&column);
    }
    if !comes_back && extra.part == 0 && (0x40..=0x140).contains(&column) {
        extra.next();
        extra.faster = [sign * 0x4000, 0];
        sound = Some(BRAKES);
        effect.animation = show(0xA4)?;
    } else {
        effect.animation.step(program)?;
        if !comes_back && extra.part == 1 && effect.animation.mark[1] != 0 {
            extra.next();
        }
    }
    if let Some(sound) = sound
        && let Some(sound) = world.owner(effect).character.voice(program, sound)?
    {
        world.say(effect, sound);
    }
    effect.see(world.around.view);
    Ok(())
}
