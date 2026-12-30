//! Blows and other signs that shake, and what falls or bursts around (`0xAC15E`).

use super::{
    actor::{A, Act, Actor, BOTH, Done, LAST, ONE, State, WHO, high, kind, put, scaled, wide},
    pictures::PICTURES,
    sparks::{OTHERS, OTHERS_PART, PLAIN, SPARKS},
};
use crate::{
    alpha::character::{long, part},
    rom::Memory,
};

/// The ones that a source leaves, one after another.
#[derive(Clone, Copy)]
struct Source {
    /// Steps between two of them.
    steps: u8,
    sub: u8,
    places: [[i16; 2]; 8],
}

/// Where most of them are.
const AROUND: [[i16; 2]; 8] = [
    [0x50, 0xC0],
    [0x100, 0x90],
    [0x80, 0xA0],
    [0x140, 0xB0],
    [0xA0, 0x90],
    [0x150, 0xA0],
    [0x60, 0xC8],
    [0x120, 0xA8],
];

const fn source(sub: u8) -> Option<Source> {
    let mut lights = AROUND;
    lights[0][0] = 0xC0;
    Some(match sub {
        0x08 => Source { steps: 0xC, sub: 0x07, places: AROUND },
        0x0A => Source { steps: 0xC, sub: 0x0B, places: lights },
        0x0C => Source {
            steps: 1,
            sub: 0x07,
            places: [
                [0x40, 0xB0],
                [0x50, 0xD0],
                [0x60, 0x90],
                [0x70, 0xF0],
                [0x70, 0x80],
                [0x80, 0xE0],
                [0x90, 0xA0],
                [0xA0, 0xC0],
            ],
        },
        0x0F => Source {
            steps: 0x10,
            sub: 0x15,
            places: [
                [0xC0, 0xC0],
                [0x80, 0xA0],
                [0x120, 0xB0],
                [0xA0, 0xD0],
                [0x100, 0x90],
                [0xF0, 0xC8],
                [0xE0, 0xA8],
                [0xB0, 0xB8],
            ],
        },
        0x11 => Source {
            steps: 0x1E,
            sub: FALLING,
            places: [
                [0xC0, 0x100],
                [0x60, 0x100],
                [0xA0, 0x100],
                [0x80, 0x100],
                [0x120, 0x100],
                [0x20, 0x100],
                [0x100, 0x100],
                [0x40, 0x100],
            ],
        },
        _ => return None,
    })
}

/// Those that fall from above.
const FALLING: u8 = 0x12;

pub(super) fn step(actor: &mut Actor, act: &mut Act) -> Done {
    let program = act.program;
    let is_odd = act.world.pictures & 1 != 0;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.line = 0;
        actor.count = if source(actor.sub).is_some() { [0; 2] } else { actor.count };
        prepare(actor, program)?;
        if matches!(actor.sub, 0x02 | 0x0B | 0x13) {
            return Ok(());
        }
    }
    if actor.has_to_leave(act) {
        return Ok(());
    }
    if let Some(source) = source(actor.sub) {
        gives(actor, act, &source);
        return Ok(());
    }
    if actor.phase == 0 {
        match actor.sub {
            // These do not wait.
            0x07 | 0x10 | 0x15 | FALLING => actor.next(),
            _ => {
                if actor.hears(act, A) {
                    actor.next();
                }
                if actor.sub != 0x14 {
                    actor.draw();
                }
                return finishes(actor, act);
            }
        }
    }
    match actor.sub {
        0x00 | 0x01 if actor.phase == 1 => {
            actor.run();
            actor.aim = BOTH;
            actor.arrives_across();
            actor.arrives_upwards();
            if actor.aim == 0 {
                actor.next();
            } else {
                let far = if is_odd { -8 } else { 8 };
                if actor.sub == 1 {
                    actor.x = actor.x.wrapping_add(far * ONE);
                }
                actor.y = actor.y.wrapping_add(far * ONE);
            }
        }
        0x02 | 0x05 | 0x06 | 0x0E | 0x16 if actor.phase == 1 => {
            if actor.travels() {
                actor.next();
            }
        }
        0x03 | 0x04 if actor.phase == 1 => {
            actor.run();
            let (at, goal) = (high(actor.x), actor.goal[0]);
            if if actor.speed[0] >= 0 { goal <= at } else { at <= goal } {
                let [x, y] = actor.goal;
                put(&mut actor.x, x);
                put(&mut actor.y, y);
                actor.speed[0] = 0;
                actor.more[0] = 0;
                actor.next();
            }
        }
        0x07 | 0x0B | 0x10 | 0x13 | 0x15 if actor.phase == 1 => {
            if actor.sub == 0x13 {
                actor.x = actor.x.wrapping_add(ONE);
                actor.y = actor.y.wrapping_add(ONE / 2);
            }
            if actor.animation.is_over() {
                actor.leave();
            }
        }
        0x0D => {
            if actor.phase == 1 {
                actor.run();
                let (at, goal) = (high(actor.y), actor.goal[1]);
                if if actor.speed[1] >= 0 { goal <= at } else { at <= goal } {
                    put(&mut actor.y, goal);
                    actor.speed[1] = 0;
                    actor.more[1] = 0;
                    actor.next();
                }
            } else {
                let far = if act.world.pictures & 2 != 0 { -2 } else { 2 };
                actor.y = actor.y.wrapping_add(far * ONE);
            }
        }
        FALLING if actor.phase == 1 => {
            const FLOOR: i16 = 0x60;
            actor.run();
            if high(actor.y) <= FLOOR {
                actor.leave();
            }
        }
        0x14 => {
            actor.run();
            actor.aim = BOTH;
            actor.arrives_across();
            actor.arrives_upwards();
            if is_odd {
                actor.draw();
            }
            return Ok(());
        }
        _ => {}
    }
    actor.draw();
    finishes(actor, act)
}

/// Those that have an animation go on with it.
fn finishes(actor: &mut Actor, act: &Act) -> Done {
    match actor.sub {
        0x00 | 0x01 | 0x06 | 0x0D | 0x14 => Ok(()),
        0x03 | 0x04 => actor.animate_body(act.program),
        _ => actor.animate(act.program),
    }
}

/// What it shows (`0xAC192`).
fn prepare(actor: &mut Actor, program: &Memory) -> Done {
    const OWN_LISTS: u32 = Memory::encrypted(0xA_CDE0);
    const HITS: (u8, u32) = (0x1A, 0x26_889C);
    const BURSTS: (u8, u32) = (6, 0x19_6FB6);
    const BLOWS: (u8, u32) = (0x1D, 0x29_0590);
    if source(actor.sub).is_some() {
        return Ok(());
    }
    actor.layer = 0;
    if actor.sub != FALLING {
        actor.speed = actor.speed.map(scaled);
        // The game does the third one twice, and forgets the last one.
        actor.more[0] = scaled(scaled(actor.more[0]));
    }
    let own = |more: u32| {
        long(program, long(program, OWN_LISTS + 4 * u32::from(actor.args[WHO]))? + more)
    };
    let (from, list) = match actor.sub {
        0x02 | 0x0B | 0x13 => (None, SPARKS),
        0x03 => (Some(actor.args[WHO]), own(4)?),
        0x04 => (Some(actor.args[WHO]), own(0xC)?),
        0x07 => (Some(OTHERS_PART), OTHERS),
        0x0E | 0x10 => (Some(HITS.0), HITS.1),
        FALLING => (Some(HITS.0), PICTURES),
        0x15 => (Some(BURSTS.0), BURSTS.1),
        0x16 => (Some(BLOWS.0), BLOWS.1),
        _ => (None, PICTURES),
    };
    actor.part = match from {
        Some(from) => part(program, from)?,
        None => PLAIN,
    };
    actor.show(program, list, actor.option)
}

/// Another one now and then.
fn gives(actor: &mut Actor, act: &mut Act, source: &Source) {
    if actor.phase == 0 {
        actor.wait(0);
        actor.next();
    }
    actor.count[0] += 1;
    if actor.count[0] != source.steps {
        return;
    }
    actor.count[0] = 0;
    let [x, y] = source.places[usize::from(actor.count[1])];
    actor.count[1] = (actor.count[1] + 1) & 7;
    let is_falling = source.sub == FALLING;
    let is_still = actor.sub == 0x0C;
    let Some(_) = act.cast.free_places().checked_sub(1) else { return };
    let x = if is_still { x } else { x + (act.roll() & 0x1F) };
    let y = if is_still || is_falling { y } else { y + (act.roll() & 0x1F) };
    let speed = if is_falling && act.roll() & 1 == 0 { -4 } else { -6 };
    let Some(other) = act.cast.take(kind::SIGN, source.sub) else { return };
    other.is_turned = actor.is_turned;
    other.option = actor.option;
    other.priority = actor.priority & 0xFF00 | other.priority & 0xFF;
    (other.row, other.paint, other.palette) = (actor.row, 0xFF, actor.palette);
    put(&mut other.x, x);
    put(&mut other.y, y);
    other.args = actor.args;
    if is_still {
        other.args[LAST] = 0xFF;
    }
    if is_falling {
        other.speed[0] &= 0xFFFF;
        other.speed[1] = wide(speed) | other.speed[1] & 0xFFFF;
        other.more = other.more.map(|one| one & 0xFFFF);
    }
}
