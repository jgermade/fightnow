//! Pictures that move, portraits, and colors that change by themselves.

use super::{
    actor::{A, ACROSS, Act, Actor, B, BOTH, D, Done, E, FIRST, LAST, State, high, put, scaled},
    colors::{GROUP, PALETTE},
    sparks::{PLAIN, SPARKS},
};
use crate::{
    alpha::{
        character::{long, word},
        stage::{Animation, change_colors},
    },
    rom::Memory,
};

/// The lists of the pictures of the endings, and of the portraits.
pub(super) const PICTURES: u32 = 0x2F_4284;
pub(super) const PORTRAITS: u32 = 0x30_1FA2;
/// Others.
pub(super) const DRAWINGS: u32 = 0x2F_2DE8;

/// Palettes that change (`0xA5AB8`).
pub(super) fn colors(actor: &mut Actor, act: &mut Act) -> Done {
    const LISTS: [u32; 2] = [0xA_5D0A, 0x8_1522];
    let program = act.program;
    let is_stage = actor.sub != 0;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        if is_stage && actor.args[super::actor::WHO] != 0 {
            actor.leave();
            return Ok(());
        }
        let changing = Animation::of(program, LISTS[usize::from(is_stage)], actor.option)?;
        *hue(actor, is_stage) = changing;
        return change(actor, act, is_stage);
    }
    if actor.has_to_leave(act) || act.world.colors.is_changing() {
        return Ok(());
    }
    if hue(actor, is_stage).step(program)? { change(actor, act, is_stage) } else { Ok(()) }
}

fn hue(actor: &mut Actor, is_stage: bool) -> &mut Animation {
    if is_stage { &mut actor.hue } else { &mut actor.animation }
}

fn change(actor: &mut Actor, act: &mut Act, is_stage: bool) -> Done {
    const TABLES: u32 = Memory::encrypted(0xA_5C90);
    let list = hue(actor, is_stage).content(act.program)?;
    let farther = if is_stage { 0 } else { actor.args[E].into() };
    let stage = act.world.stage.number;
    let Some(colors) = act.world.colors.current() else { return Ok(()) };
    change_colors(act.program, colors, list, (TABLES, stage), farther)
}

/// A picture that is somewhere, and how it moves (`0xA6284`).
pub(super) fn step(actor: &mut Actor, act: &mut Act) -> Done {
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.line = 0;
        actor.layer = 0;
        actor.scale();
        prepare(actor, act)?;
    }
    if actor.state == State::Leaves || actor.has_to_leave(act) {
        return Ok(());
    }
    match actor.sub {
        0x01 => {
            let is_over = match actor.phase {
                0 => actor.hears(act, A),
                1 => actor.travels(),
                _ => false,
            };
            if is_over {
                actor.next();
            }
            actor.draw();
        }
        0x02 => {
            if actor.hears(act, A) && i16::from(actor.args[A]) != act.world.cue {
                actor.animate(program)?;
                actor.draw();
            }
        }
        0x03 => {
            if actor.phase == 0 {
                actor.next();
                actor.float();
            } else {
                actor.swing();
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x0C => {
            comes_and_stays(actor, act);
            actor.draw();
        }
        0x0F => {
            let is_moving = actor.phase != 0;
            passes_by(actor, act);
            if is_moving {
                actor.animate(program)?;
            }
            actor.draw();
        }
        0x11 => {
            match actor.phase {
                0 if actor.hears(act, A) => {
                    actor.next();
                    actor.aim = BOTH;
                }
                1 => arrives(actor),
                _ => {}
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x12 => {
            match actor.phase {
                0 if actor.hears(act, A) => {
                    actor.next();
                    actor.aim = ACROSS;
                }
                1 => {
                    actor.x = actor.x.wrapping_add(actor.speed[0]);
                    if actor.arrives_across() {
                        actor.next();
                        actor.float();
                    }
                }
                2 => actor.swing(),
                _ => {}
            }
            actor.draw();
        }
        0x13 => {
            // The layers shake.
            actor.count[0] = actor.count[0].wrapping_add(1);
            let is_back = actor.count[0] & 1 == 0;
            for (layer, argument) in [(1, D), (2, E)] {
                let far = i16::from(actor.args[argument] as i8);
                let view = &mut act.world.views[layer][1];
                *view = view.wrapping_add(if is_back { -far } else { far });
            }
        }
        0x14 => {
            darkens(actor, act)?;
            actor.draw();
        }
        0x15 => {
            if actor.animation.is_over() {
                actor.leave();
                return Ok(());
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x16 => {
            if actor.phase == 0 {
                actor.next();
                actor.aim = BOTH;
            }
            if actor.phase == 1 {
                arrives(actor);
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x17 | 0x23 => {
            // More red, or more blue, in everything.
            let shift = if actor.sub == 0x17 { 8 } else { 0 };
            let more = u16::from(actor.option);
            for group in groups(act).into_iter().flatten() {
                for color in group {
                    let free = 0xF - (*color >> shift & 0xF);
                    *color += free.min(more) << shift;
                }
            }
            actor.leave();
        }
        0x18 => {
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
                actor.float();
            }
            if actor.phase == 1 {
                actor.swing();
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x19 => fades(actor, act, 0xF000, 0),
        0x1A => fades(actor, act, 0x1000, 0xF000),
        0x1D => {
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
            } else if actor.phase == 1 {
                actor.x = actor.x.wrapping_add(actor.speed[0]);
                let far = high(actor.x);
                let column = &mut act.world.floor_view[0];
                *column = column.wrapping_add(high(actor.speed[0]));
                let _ = far;
                if actor.arrives_across() {
                    actor.next();
                }
            }
            let [x, y] = act.world.floor_view;
            put(&mut act.world.places[1][0], x);
            put(&mut act.world.places[1][1], y);
        }
        0x1F => {
            if actor.phase == 0 {
                actor.next();
                other_colors(actor, act)?;
            }
            actor.draw();
        }
        0x20 => {
            if actor.phase == 0 {
                actor.next();
                let [x, y] = actor.goal;
                put(&mut actor.x, x);
                put(&mut actor.y, y);
            }
            actor.animate(program)?;
            actor.draw();
        }
        0x21 => {
            actor.phase = 1;
            actor.draw();
        }
        _ => {
            actor.animate(program)?;
            actor.draw();
        }
    }
    Ok(())
}

/// What it shows, or what else it needs (`0xA62D2`).
fn prepare(actor: &mut Actor, act: &mut Act) -> Done {
    const BLINKING: [u32; 2] = [0xA_7276, 0xA_72B4];
    const SIGNS: u32 = 0x2E_D818;
    let program = act.program;
    let list = match actor.sub {
        0x0F | 0x15 | 0x16 => SPARKS,
        0x13 => {
            actor.wait(0);
            return Ok(());
        }
        0x17 | 0x23 => return Ok(()),
        0x19 | 0x1A => {
            actor.lefts.copy_from_slice(&actor.args[B..=E]);
            let bits = actor.lefts.iter().enumerate();
            actor.aim = bits.fold(0, |all, (bit, left)| all | u8::from(*left != 0) << bit);
            return Ok(());
        }
        0x1B | 0x1C => {
            actor.part = PLAIN;
            let which = usize::from(actor.sub - 0x1B);
            actor.animation = Animation::at(program, BLINKING[which])?;
            return Ok(());
        }
        0x1D => {
            actor.aim = ACROSS;
            return Ok(());
        }
        0x1E => {
            // Only in some other countries.
            actor.leave();
            return Ok(());
        }
        0x21 => SIGNS,
        _ => PICTURES,
    };
    actor.part = PLAIN;
    actor.show(program, list, actor.option)
}

fn arrives(actor: &mut Actor) {
    actor.run();
    actor.arrives_across();
    actor.arrives_upwards();
    if actor.aim == 0 {
        actor.next();
    }
}

/// It goes away and comes back to where it stays floating.
fn comes_and_stays(actor: &mut Actor, act: &Act) {
    match actor.phase {
        0 if actor.hears(act, A) => {
            actor.next();
            actor.count[0] = actor.args[E];
        }
        1 => {
            actor.run();
            if actor.count_byte(0) {
                actor.next();
                actor.aim = BOTH;
                actor.more = actor.more.map(i32::wrapping_neg);
            }
        }
        2 => {
            arrives(actor);
            if actor.phase == 3 {
                actor.speed[1] = 0x4000;
                actor.more[1] = -0x200;
                actor.float();
            }
        }
        3 => actor.swing(),
        _ => {}
    }
}

fn passes_by(actor: &mut Actor, act: &Act) {
    const NEAR: u16 = 0x30;
    match actor.phase {
        0 if actor.hears(act, A) => actor.next(),
        1 => {
            actor.x = actor.x.wrapping_add(actor.speed[0]);
            if high(actor.x).abs_diff(actor.goal[0]) <= NEAR {
                actor.next();
                actor.aim = ACROSS;
            }
        }
        2 => {
            actor.slide();
            actor.arrives_across();
            if actor.aim == 0 {
                actor.next();
            }
        }
        3 if actor.hears(act, B) => {
            actor.next();
            actor.speed[0] = 0;
            actor.more[0] = 0;
        }
        4 => actor.run(),
        _ => {}
    }
}

/// Its palette goes darker, until some brightness.
fn darkens(actor: &mut Actor, act: &mut Act) -> Done {
    const NUMBER: u8 = 0xF;
    const LIGHT: u16 = super::super::BRIGHT;
    match actor.phase {
        0 => {
            actor.next();
            actor.show(act.program, DRAWINGS, NUMBER)?;
        }
        1 if actor.hears(act, A) => {
            actor.next();
            actor.goal[0] = (actor.goal[0] as u16 & LIGHT) as i16;
        }
        2 => {
            let Some(colors) = act.world.colors.current() else { return Ok(()) };
            let palette = &mut colors[PALETTE * usize::from(actor.palette)..][..PALETTE];
            if palette[0] & LIGHT == actor.goal[0] as u16 {
                actor.next();
            } else {
                palette.iter_mut().for_each(|color| *color = color.wrapping_sub(0x1000));
            }
        }
        _ => {}
    }
    Ok(())
}

/// The groups of the colors that are seen, without those of the texts.
fn groups<'a>(act: &'a mut Act) -> Option<impl Iterator<Item = &'a mut [u16]> + use<'a>> {
    const OF_ENDING: usize = 28;
    let colors = act.world.colors.current()?;
    Some(colors.chunks_exact_mut(GROUP * PALETTE).enumerate().map(|(at, group)| {
        let count = if at == 0 { OF_ENDING } else { GROUP };
        &mut group[..count * PALETTE]
    }))
}

/// Each group goes darker or brighter at its own pace.
fn fades(actor: &mut Actor, act: &mut Act, more: u16, until: u16) {
    const LIGHT: u16 = super::super::BRIGHT;
    let mut aim = actor.aim;
    // It counts even while they cannot be seen.
    let mut groups = groups(act).into_iter().flatten();
    for bit in 0..actor.lefts.len() {
        let group = groups.next();
        if aim & 1 << bit == 0 {
            continue;
        }
        let left = &mut actor.lefts[bit];
        *left = left.wrapping_sub(1);
        if *left as i8 > 0 {
            continue;
        }
        *left = actor.args[B + bit];
        let Some(group) = group else { continue };
        if group[0] & LIGHT == until {
            aim &= !(1 << bit);
        } else {
            group.iter_mut().for_each(|color| *color = color.wrapping_add(more));
        }
    }
    drop(groups);
    actor.aim = aim;
    if aim == 0 {
        actor.leave();
    }
}

/// Four palettes of its portrait are others.
fn other_colors(actor: &Actor, act: &mut Act) -> Done {
    const TABLE: u32 = 0x33_9774 + 0x28;
    const FROM: u32 = 0x220;
    const FARTHER: u8 = 0xB;
    let program = act.program;
    let from = long(program, TABLE)? + FROM;
    let to = PALETTE * usize::from(actor.palette.wrapping_add(FARTHER));
    let Some(colors) = act.world.colors.current() else { return Ok(()) };
    put_dimmed(program, &mut colors[to..to + 4 * PALETTE], from)
}

/// Copies some colors with the brightness that there is.
pub(super) fn put_dimmed(program: &Memory, colors: &mut [u16], from: u32) -> Done {
    const LIGHT: u16 = super::super::BRIGHT;
    let light = colors[0] & LIGHT;
    for (color, at) in colors.iter_mut().zip((from..).step_by(2)) {
        *color = word(program, at)? | light;
    }
    Ok(())
}

/// Somebody's portrait, that comes from one side (`0xA7464`).
pub(super) fn portrait(actor: &mut Actor, act: &mut Act) -> Done {
    /// Which of the lists, and the bytes of the four palettes of each look.
    const LIST: u32 = 3;
    const COLORS: u32 = 0x34_CDD4;
    const LOOK: u32 = 0x100;
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.wait(6);
        let row = u32::from(actor.option);
        actor.animation = Animation::row(program, PORTRAITS, LIST, row)?;
        return Ok(());
    }
    if actor.phase == 0 {
        if actor.args[FIRST] != 0 && (act.world.cue as u8) < actor.args[FIRST] {
            return Ok(());
        }
        actor.next();
        let own = COLORS + u32::from(word(program, COLORS + 2 * u32::from(actor.option))?);
        let to = PALETTE * usize::from(actor.palette);
        put_dimmed(program, &mut act.world.colors.live()[to..to + 4 * PALETTE], own + LOOK)?;
    }
    if actor.phase == 1 {
        let speed = scaled(actor.speed[0]);
        actor.x = actor.x.wrapping_add(speed);
        let (at, goal) = (high(actor.x), actor.goal[0]);
        if if speed < 0 { at <= goal } else { at >= goal } {
            actor.next();
            put(&mut actor.x, goal);
        }
    } else if actor.args[LAST] != 0 && act.world.cue as u8 >= actor.args[LAST] {
        actor.leave();
    }
    actor.draw();
    Ok(())
}

/// A part of somebody's portrait (`0xAACAC`).
pub(super) fn part(actor: &mut Actor, act: &mut Act) -> Done {
    const LIST: u32 = 0xE;
    const PART: u16 = 0x2000;
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.is_turned = false;
        actor.line = 0;
        actor.layer = 0;
        actor.part = PART;
        actor.animation = Animation::row(program, PORTRAITS, LIST, actor.option.into())?;
    }
    actor.draw();
    if actor.has_to_leave(act) {
        return Ok(());
    }
    match actor.phase {
        0 if actor.hears(act, A) => {
            actor.next();
            actor.speed = [scaled(actor.speed[0]), 0];
            actor.more = [scaled(actor.more[0]), 0];
            actor.aim = ACROSS;
        }
        1 => {
            actor.run();
            if actor.arrives_across() {
                actor.next();
            }
        }
        _ => {}
    }
    Ok(())
}

impl Actor {
    /// It goes to its goals, each way on its own (`0xA649A`). It says whether it is over.
    pub fn travels(&mut self) -> bool {
        self.run();
        let mut is_over = true;
        for way in 0..2 {
            if self.speed[way].wrapping_add(self.more[way]) == 0 {
                continue;
            }
            is_over = false;
            let place = if way == 0 { &mut self.x } else { &mut self.y };
            let (at, goal) = (high(*place), self.goal[way]);
            if if self.speed[way] >= 0 { goal <= at } else { at <= goal } {
                put(place, goal);
                self.speed[way] = 0;
                self.more[way] = 0;
            }
        }
        is_over
    }
}
