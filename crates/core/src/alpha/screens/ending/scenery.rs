//! What is around the people: things that float, the layers that go with them, and light (`0xAAE04`).

use super::{
    actor::{A, Act, Actor, B, D, Done, E, FIRST, LAST, ONE, State, UPWARDS, WHO, high, kind, put},
    colors::PALETTE,
    pictures::{DRAWINGS, PICTURES, PORTRAITS, put_dimmed},
    sparks::{self, OTHERS, OTHERS_PART, PLAIN, SPARKS},
};
use crate::{
    DataError,
    alpha::{
        character::{long, part, word},
        stage::Animation,
    },
};

/// The character whose pictures some of these have, and where they are.
const BODY: u8 = 0xA;
const BODY_LISTS: [u32; 2] = [0x1C_A20E, 0x1C_A3B4];

pub(super) fn step(actor: &mut Actor, act: &mut Act) -> Done {
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        prepare(actor, act)?;
        if actor.state == State::Leaves {
            return Ok(());
        }
    }
    if actor.sub != 0 && actor.has_to_leave(act) {
        return Ok(());
    }
    match actor.sub {
        0x00 => {
            if actor.count_byte(1) {
                actor.leave();
                return Ok(());
            }
            actor.count[0] = (actor.count[0] + 1) & 3;
            if actor.count[0] == 0 {
                let which = if act.roll() & 1 != 0 { 0x69 } else { 0x6A };
                sparks::leave_burst(actor, act, which)?;
            }
            return Ok(());
        }
        0x01 | 0x02 => {
            let world = &mut *act.world;
            if actor.sub == 1 {
                actor.y = actor.y.wrapping_add(actor.speed[1]);
            } else {
                world.places[1][1] = world.places[1][1].wrapping_sub(actor.speed[1]);
                world.views[1][1] = high(world.places[1][1]);
            }
            world.places[2][0] = world.places[2][0].wrapping_add(actor.speed[0]);
            world.views[2][0] = high(world.places[2][0]);
            actor.swing_speed();
            actor.animate(program)?;
        }
        0x03 => appears(actor, act)?,
        0x05 => {
            if actor.count_byte(0) {
                actor.count[0] = actor.args[WHO].wrapping_sub(1);
                actor.count[1] = (actor.count[1] + 1) % actor.views.len() as u8;
                act.world.views[1] = actor.views[usize::from(actor.count[1])];
            }
            return Ok(());
        }
        0x06 => {
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
            }
            if actor.phase == 0 {
                actor.run();
            } else {
                actor.x = actor.x.wrapping_add(actor.speed[0]);
                actor.y = actor.y.wrapping_add(actor.speed[1]);
            }
        }
        0x07 => flies(actor, act),
        0x08 => {
            shake_sparks(actor, act)?;
            return Ok(());
        }
        0x09 => {
            leaves_sparks(actor, act);
            return Ok(());
        }
        0x0A => {
            const POSES: [u8; 8] = [1, 4, 2, 5, 3, 6, 3, 6];
            const STEPS: u8 = 5;
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
            }
            if actor.phase == 1 && actor.count_byte(0) {
                actor.count[0] = STEPS;
                let pose = usize::from(actor.count[1]);
                actor.count[1] += 1;
                match POSES.get(pose) {
                    Some(pose) => actor.show(program, BODY_LISTS[1], *pose)?,
                    None => actor.next(),
                }
            }
            if actor.phase != 0 {
                actor.x = actor.x.wrapping_add(actor.speed[0]);
            }
            actor.animate_body(program)?;
        }
        0x0B => {
            const PLACES: [[i16; 2]; 6] =
                [[-0x2F, 0x1C], [8, 0x34], [0, 0xC], [-0x20, -0xC], [0x38, 4], [0x20, -0x14]];
            const OPTION: u8 = 0x51;
            if actor.phase == 0 && act.cast.free_places() >= PLACES.len() {
                actor.next();
                for place in PLACES {
                    if let Some(spark) = sparks::spawn_spark(actor, act, place) {
                        spark.sub = 1;
                        spark.option = OPTION;
                    }
                }
            }
            return Ok(());
        }
        0x0C => {
            moves_shaking(actor);
        }
        0x0F => {
            const PLACE: i16 = 0x80;
            if actor.phase == 0 {
                actor.y = actor.y.wrapping_add(6 * ONE);
                if high(actor.y) >= PLACE {
                    actor.next();
                } else {
                    act.world.drift = act.world.drift.wrapping_sub(4);
                }
            }
        }
        0x10 => {
            actor.y = actor.y.wrapping_add(actor.speed[1]);
            actor.swing_speed();
        }
        0x11 => {
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
            }
            if actor.phase == 1 {
                if actor.hears(act, B) {
                    actor.next();
                } else {
                    actor.count[0] ^= 1;
                    if actor.count[0] != 0 {
                        return Ok(());
                    }
                }
            }
        }
        0x13 => {
            if actor.phase == 0 && actor.hears(act, A) {
                actor.next();
            }
            if actor.phase == 1 {
                actor.y = actor.y.wrapping_add(actor.speed[1]);
                let world = &mut *act.world;
                world.places[0][1] = world.places[0][1].wrapping_add(actor.speed[0]);
                world.views[0][1] = high(world.places[0][1]);
            }
        }
        0x14 => {
            let leader = act.leader(actor);
            let (x, y) = (high(leader.x), high(leader.y));
            put(&mut actor.x, x.wrapping_add(high(actor.more[1])));
            put(&mut actor.y, y.wrapping_add(high(actor.more[0])));
        }
        0x15 => {
            trails_smoke(actor, act);
            return Ok(());
        }
        0x16 => {
            const FLOOR: i16 = 0x60;
            actor.speed[1] = actor.speed[1].wrapping_add(actor.more[1]);
            actor.y = actor.y.wrapping_add(actor.speed[1]);
            if high(actor.y) < FLOOR {
                actor.leave();
                return Ok(());
            }
        }
        0x17 => rises(actor, act)?,
        0x18 => {
            const COLUMN: i16 = 0x200;
            put(&mut act.world.places[1][0], COLUMN);
            act.world.views[1][0] = COLUMN;
            actor.leave();
            return Ok(());
        }
        _ => {}
    }
    actor.draw_near(act);
    Ok(())
}

/// What it shows, or what else it needs (`0xAAE38`).
fn prepare(actor: &mut Actor, act: &mut Act) -> Done {
    const LETTERS: u32 = 0x9_87AA;
    const LETTERS_PART: u16 = 0x2000;
    const SIGNS: u32 = 0x2E_D7AE;
    const BEAMS: u32 = 0x2F_40CE;
    let program = act.program;
    let option = actor.option;
    match actor.sub {
        0x00 => actor.count = [0, 0x60],
        0x01 | 0x02 => {
            const SECOND: u8 = 8;
            actor.scale();
            actor.float();
            let world = &mut *act.world;
            if actor.sub == 2 {
                actor.layer = SECOND;
                world.places[1] = world.views[1].map(|place| i32::from(place) << 16);
            }
            world.places[2] = world.views[2].map(|place| i32::from(place) << 16);
            actor.x &= !0xFFFF;
            actor.y &= !0xFFFF;
            actor.part = PLAIN;
            actor.show(program, PICTURES, option)?;
        }
        0x03 => {
            const LIST: u32 = 0xC;
            const COLORS: u32 = 0x35_1F14;
            if let Some(colors) = act.world.colors.current() {
                colors[SHADED].fill(0xFFFF);
            }
            actor.shade = [high(actor.speed[0]) as u16, 0xFFF, 0];
            let table = long(program, COLORS + 4 * u32::from(actor.args[WHO]))?;
            actor.shade_from = table + 0x100 * u32::from(actor.args[E]);
            actor.animation = Animation::row(program, PORTRAITS, LIST, option.into())?;
        }
        0x04 => {
            actor.part = LETTERS_PART;
            actor.show(program, LETTERS, option)?;
        }
        0x05 => {
            let [x, y] = [high(actor.x), high(actor.y)];
            let [u, v] = [high(actor.speed[0]), high(actor.speed[1])];
            let pairs = [x, y, actor.goal[0], actor.goal[1], u, v];
            actor.views = pairs.map(|pair| pair.to_be_bytes().map(|one| i16::from(one) << 4));
            actor.count[0] = actor.args[WHO].wrapping_sub(1);
        }
        0x06 | 0x13 => {
            actor.scale();
            actor.part = PLAIN;
            actor.show(program, PICTURES, option)?;
        }
        0x07 => {
            actor.scale();
            actor.ends[1] = actor.more[0].wrapping_neg();
            actor.part = PLAIN;
            actor.show(program, PICTURES, option)?;
        }
        0x08 | 0x15 => actor.count[0] = actor.args[WHO].wrapping_sub(1),
        0x09 => actor.count = [actor.args[WHO].wrapping_sub(1), 0],
        0x0A => {
            actor.scale();
            actor.part = part(program, BODY)?;
            actor.show(program, BODY_LISTS[0], 0)?;
            actor.count = [7, 0];
        }
        0x0C | 0x14 => {
            const OTHER: u8 = 0x14;
            if actor.sub == 0x0C && actor.args[E] == 0 {
                for side in 0..2 {
                    let leader = act.place;
                    let Some(other) = act.cast.take(kind::SCENERY, OTHER) else { break };
                    other.leader = leader;
                    other.args[WHO] = actor.args[WHO];
                    other.args[FIRST] = actor.args[FIRST];
                    other.args[LAST] = actor.args[LAST];
                    other.option = option;
                    (other.paint, other.palette) = (actor.paint, actor.palette);
                    other.row = actor.row;
                    other.args[D] = side;
                    other.args[E] = 0;
                }
            }
            const FAR: [[i16; 2]; 8] =
                [[0, 2], [2, 1], [2, 0], [2, -1], [0, -2], [-2, -1], [-2, 0], [-2, 1]];
            const FARTHER: [[i16; 2]; 8] =
                [[0, 4], [4, 0], [4, 0], [4, 0], [0, -4], [-4, 0], [-4, 0], [-4, 0]];
            actor.speed = actor.speed.map(super::actor::scaled);
            actor.part = PLAIN;
            let is_beam = actor.args[E] == 0;
            actor.show(program, if is_beam { BEAMS } else { SPARKS }, option)?;
            actor.ends = [actor.y, actor.x];
            let way = usize::from(actor.args[WHO]) % FAR.len();
            let mut far = FAR[way];
            if actor.sub == OTHER && is_beam {
                far = FARTHER[way];
                if actor.args[D] != 0 {
                    far = far.map(|one| -one);
                }
            }
            put(&mut actor.more[0], far[0]);
            put(&mut actor.more[1], far[1]);
        }
        0x0D => {
            // Everything is white from now on.
            act.world.colors.fill_front(program)?;
            actor.leave();
        }
        0x0E => {
            actor.part = PLAIN;
            actor.show(program, DRAWINGS, option)?;
        }
        0x0F => {
            actor.line = 0;
            actor.layer = 0;
            actor.part = PLAIN;
            put(&mut actor.x, 0xC0);
            put(&mut actor.y, 0x20);
            actor.show(program, PICTURES, option)?;
        }
        0x10 => {
            const LISTS: u32 = 0xD_D412;
            const COLORS: u32 = 0x32_C094;
            const FIRST: u32 = 0x140;
            const POSE: u8 = 0x24;
            actor.scale();
            actor.float();
            let who = u32::from(act.world.beaten);
            actor.part = part(program, act.world.beaten)?;
            let from = COLORS + u32::from(word(program, COLORS + 2 * who)?) + FIRST;
            let to = PALETTE * usize::from(actor.palette);
            if let Some(colors) = act.world.colors.current() {
                put_dimmed(program, &mut colors[to..to + PALETTE], from)?;
            }
            let list = long(program, long(program, LISTS + 4 * who)? + 4)?;
            actor.show(program, list, POSE)?;
        }
        0x11 => {
            actor.line = 0;
            actor.layer = 0;
            actor.part = PLAIN;
            actor.show(program, PICTURES, option)?;
        }
        0x12 => {
            actor.part = PLAIN;
            let list = SIGNS + u32::from(word(program, SIGNS)?);
            actor.show(program, list, option)?;
        }
        0x16 => {
            actor.part = part(program, OTHERS_PART)?;
            actor.show(program, OTHERS, option)?;
        }
        0x17 => {
            const LOSER: u8 = 2;
            actor.scale();
            let (row, palette) = (high(actor.y), actor.palette);
            actor.source = LOSER;
            act.world.take_player(actor);
            // The game keeps the row in the fraction.
            actor.y = i32::from(row) << 16 | i32::from(row as u16);
            actor.is_turned = actor.other;
            actor.palette = palette;
            actor.part = part(program, BODY)?;
            actor.show(program, BODY_LISTS[0], option)?;
        }
        _ => {}
    }
    Ok(())
}

/// The palettes of what appears little by little.
const SHADED: core::ops::Range<usize> = 16 * PALETTE..24 * PALETTE;

/// Its colors come from white, and later they go back.
fn appears(actor: &mut Actor, act: &mut Act) -> Done {
    if actor.phase == 0 && actor.hears(act, A) {
        actor.next();
    }
    if actor.phase == 1 {
        let [pace, level, _] = actor.shade;
        let level = level.wrapping_add(pace);
        actor.shade[1] = level;
        let is_falling = pace & 0x8000 != 0;
        let level = level >> 8;
        if let Some(colors) = act.world.colors.current() {
            let from = actor.shade_from;
            for (color, at) in colors[SHADED].iter_mut().zip((from..).step_by(2)) {
                let target = word(act.program, at)?;
                let mix = |shift: u32| {
                    let (goal, level) = (target & 0xF << shift, level << shift);
                    if is_falling { goal.max(level) } else { goal.min(level) }
                };
                *color = *color & 0xF000 | mix(0) | mix(4) | mix(8);
            }
        }
        if level != 0 {
            actor.draw_near(act);
            return Ok(());
        }
        actor.next();
    }
    if actor.phase == 2 && actor.hears(act, B) {
        actor.next();
    }
    if actor.phase == 3 {
        if let Some(colors) = act.world.colors.current() {
            for color in &mut colors[SHADED] {
                for shift in [0, 4, 8, 12] {
                    if *color >> shift & 0xF != 0xF {
                        *color += 1 << shift;
                    }
                }
            }
        }
        actor.shade[0] = actor.shade[0].wrapping_sub(1);
        if actor.shade[0] == 0 {
            actor.next();
        }
    }
    Ok(())
}

/// Something that flies to somewhere, going up and down, and then breaks.
fn flies(actor: &mut Actor, act: &mut Act) {
    let float = |actor: &mut Actor| {
        actor.y = actor.y.wrapping_add(actor.more[0]);
        let [speed, more] = &mut actor.more;
        super::actor::turn_back(speed, more, &mut actor.ends[1]);
    };
    if actor.phase == 0 {
        let (at, goal) = (high(actor.x), actor.goal[0]);
        let is_there = if actor.speed[0] >= 0 { goal <= at } else { at <= goal };
        if is_there {
            actor.next();
        } else {
            actor.x = actor.x.wrapping_add(actor.speed[0]);
            actor.y = actor.y.wrapping_add(actor.speed[1]);
        }
    }
    if actor.phase == 1 && actor.hears(act, A) {
        const TIMES: i16 = 0xB;
        actor.next();
        actor.wait(TIMES);
    }
    if actor.phase == 2 && actor.count_byte(0) {
        const STEPS: u8 = 4;
        actor.count[0] = STEPS;
        if actor.count_byte(1) {
            actor.next();
        } else {
            const PLACES: [[i16; 2]; 2] = [[-0x15, -0x16], [0x15, -0x16]];
            const OPTION: u8 = 0x50;
            for place in PLACES {
                let Some(spark) = sparks::spawn_spark(actor, act, place) else { break };
                spark.args[FIRST] = actor.args[FIRST];
                spark.option = OPTION;
                spark.palette = 0;
                spark.is_turned = actor.is_turned;
            }
        }
    }
    float(actor);
}

/// A spark somewhere around it now and then.
fn shake_sparks(actor: &mut Actor, act: &mut Act) -> Done {
    /// The sines and cosines of the game.
    const TURNS: u32 = 0x5_DBB4;
    if !actor.count_byte(0) {
        return Ok(());
    }
    actor.count[0] = actor.args[WHO].wrapping_sub(1);
    let less = 4 + u32::from(actor.args[E]);
    let mut far = |more: u32| {
        let turn = act.random.roll() & 0x3F;
        let far = word(act.program, TURNS + 4 * u32::from(turn) + more)? as i16;
        Ok::<_, DataError>((turn, far >> less))
    };
    let (one, x) = far(0)?;
    let (other, y) = far(2)?;
    if let Some(spark) = sparks::spawn_spark(actor, act, [x, y]) {
        spark.sub = 1;
        spark.option = (one + other) & 1;
    }
    Ok(())
}

/// Some sparks from one side to the other.
fn leaves_sparks(actor: &mut Actor, act: &mut Act) {
    const PLACES: [[i16; 2]; 8] = [
        [0x168, 0xC0],
        [0x14A, 0xBC],
        [0x120, 0xB8],
        [0x104, 0xB0],
        [0xCE, 0xC4],
        [0xA2, 0xC8],
        [0x58, 0xB0],
        [0x28, 0xCC],
    ];
    if actor.phase == 0 && actor.hears(act, A) {
        actor.next();
    }
    if actor.phase == 0 || !actor.count_byte(0) {
        return;
    }
    actor.count[0] = actor.args[WHO].wrapping_sub(1);
    let which = usize::from(actor.count[1]);
    actor.count[1] += 1;
    let Some(place) = PLACES.get(which) else {
        actor.leave();
        return;
    };
    if let Some(spark) = sparks::spawn_spark(actor, act, *place) {
        spark.args[FIRST] = actor.args[FIRST];
        spark.option = actor.option;
        spark.is_turned = actor.is_turned;
    }
}

/// It goes to somewhere, seen in turns at one side and at the other.
fn moves_shaking(actor: &mut Actor) {
    let is_short = |at: i32, goal: i16, speed: i32| {
        if speed >= 0 { high(at) <= goal } else { goal <= high(at) }
    };
    if actor.phase == 0 {
        let [y, x] = actor.ends;
        if is_short(x, actor.goal[0], actor.speed[0]) && is_short(y, actor.goal[1], actor.speed[1])
        {
            actor.ends = [y.wrapping_add(actor.speed[1]), x.wrapping_add(actor.speed[0])];
        } else {
            actor.next();
        }
    }
    actor.count[0] ^= 1;
    let sign = if actor.count[0] == 0 { 1 } else { -1 };
    let [y, x] = actor.ends.map(high);
    put(&mut actor.x, x.wrapping_add(sign * high(actor.more[0])));
    put(&mut actor.y, y.wrapping_add(sign * high(actor.more[1])));
}

/// What falls from something that flies.
fn trails_smoke(actor: &mut Actor, act: &mut Act) {
    const FLYING: u8 = 7;
    const FALLING: u8 = 0x16;
    const OPTION: u8 = 0x53;
    if !actor.count_byte(0) {
        return;
    }
    actor.count[0] = actor.args[WHO].wrapping_sub(1);
    let leader = act.leader(actor);
    if (leader.kind, leader.sub) != (kind::SCENERY, FLYING) {
        actor.leave();
        return;
    }
    let (x, y) = (high(leader.x), high(leader.y));
    for side in [0xC, -0xC] {
        let Some(smoke) = act.cast.take(kind::SCENERY, FALLING) else { return };
        put(&mut smoke.x, x + side);
        put(&mut smoke.y, y - 0x10);
        smoke.option = OPTION;
        smoke.paint = 0xFF;
        smoke.palette = actor.args[E];
        smoke.args[LAST] = actor.args[LAST];
        smoke.row = actor.row;
        smoke.speed = [0, -0x8000];
        smoke.more = [0, -0x4800];
    }
}

/// Who has lost goes up, and stays there floating.
fn rises(actor: &mut Actor, act: &mut Act) -> Done {
    match actor.phase {
        0 => {
            if actor.hears(act, A) {
                actor.next();
                actor.aim = UPWARDS;
            }
            return Ok(());
        }
        1 => {
            actor.y = actor.y.wrapping_add(actor.speed[1]);
            if actor.goal[1] <= high(actor.y) {
                actor.next();
                actor.speed = [0, actor.speed[0]];
                actor.more = [0, actor.more[0]];
                actor.float();
            }
        }
        _ => {
            // Something that the game has at hand comes with it.
            const MORE: i32 = 0x5C;
            actor.y = actor.y.wrapping_add(actor.speed[1]).wrapping_add(MORE);
            actor.swing_speed();
        }
    }
    actor.animate_body(act.program)
}
