//! What shines: around somebody, or in some place for a while. And what *Vega* wears.

use super::actor::{Act, Actor, Done, LAST, State, high, kind, put, wide};
use crate::{
    DataError,
    alpha::{
        character::{long, part, word},
        stage::Animation,
    },
};

/// The part of the graphics of what is of nobody.
pub(super) const PLAIN: u16 = 0x6000;
/// The sparks that are of nobody.
pub(super) const SPARKS: u32 = 0x2E_50A0;
/// Those of a character that has more.
pub(super) const OTHERS: u32 = 0x20_44B0;
pub(super) const OTHERS_PART: u8 = 0xE;

/// Three glows start around somebody (`0x82F20`).
pub(super) fn shine(actor: &Actor, act: &mut Act, away: [i16; 2]) {
    const SUB: u8 = 4;
    const PALETTES: u8 = 0x1F;
    for number in (0..3).rev() {
        let leader = act.place;
        let Some(glow) = act.cast.take(kind::GLOW, SUB) else { return };
        glow.mark = 0;
        glow.aim = number;
        glow.layer = actor.layer;
        glow.priority = actor.priority;
        glow.paint = 1;
        glow.palette = actor.args[super::actor::E] & PALETTES;
        glow.leader = leader;
        glow.goal = away;
    }
}

/// One of them (`0x82A60`).
pub(super) fn glow(actor: &mut Actor, act: &mut Act) -> Done {
    const FAR: [u8; 3] = [0x15, 0x1A, 0x20];
    const GROWS: u8 = 0x13;
    const FADES: u8 = 0x14;
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.part = PLAIN;
        actor.count[1] = FAR[usize::from(actor.aim)];
        return actor.show(program, SPARKS, GROWS);
    }
    actor.draw();
    match actor.phase {
        0 => {
            actor.next();
            actor.count[0] = 5;
            come(actor, act)?;
        }
        1 => {
            if actor.count_byte(0) {
                actor.next();
                actor.count[0] = 0x17;
            }
        }
        2 => {
            if actor.count_byte(0) {
                actor.next();
                return actor.show(program, SPARKS, FADES);
            }
            if actor.count[1] != 0 || actor.aim != 0 {
                return come(actor, act);
            }
        }
        _ => {
            if actor.animation.is_over() {
                actor.leave();
                return Ok(());
            }
            come(actor, act)?;
        }
    }
    actor.animate(program)
}

/// Nearer to the one that shines (`0x82D9A`).
fn come(actor: &mut Actor, act: &mut Act) -> Done {
    const WAYS: u32 = 0x8_31A6;
    actor.count[1] = actor.count[1].saturating_sub(1);
    let at = WAYS + 8 * u32::from(actor.count[1]);
    let [x, y] = [long(act.program, at)? as i32, long(act.program, at + 4)? as i32];
    let leader = act.leader(actor);
    actor.is_turned = leader.is_turned;
    let across = if leader.is_turned { -actor.goal[0] } else { actor.goal[0] };
    actor.x = (i32::from(high(leader.x).wrapping_add(across)) << 16).wrapping_add(x);
    actor.y = (i32::from(high(leader.y).wrapping_add(actor.goal[1])) << 16).wrapping_add(y);
    Ok(())
}

/// One that is seen until it is over (`0xAAA14`).
pub(super) fn step(actor: &mut Actor, act: &mut Act) -> Done {
    /// With others from this one on.
    const FIRST: u8 = 0x51;
    /// Those of what somebody throws.
    const KINDS: [u8; 12] = [1, 2, 3, 5, 5, 5, 0xA, 0x24, 0x10, 0x15, 0x16, 0x1E];
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.priority = crate::alpha::scene::OVER_ALL;
        if matches!(actor.sub, 1 | 2) {
            let leader = act.leader(actor);
            actor.x = actor.x.wrapping_add(wide(high(leader.x)));
            actor.y = actor.y.wrapping_add(wide(high(leader.y)));
        }
        if actor.sub < 2 {
            actor.is_turned = false;
            actor.part = part(program, OTHERS_PART)?;
            return actor.show(program, OTHERS, FIRST + (actor.option & 1));
        }
        actor.part = PLAIN;
        let number = if actor.sub == 2 {
            actor.is_turned = false;
            actor.option
        } else {
            KINDS[usize::from(actor.option / 2) % KINDS.len()]
        };
        return actor.show(program, SPARKS, number);
    }
    if actor.has_to_leave(act) {
        return Ok(());
    }
    if actor.animation.is_over() {
        actor.leave();
        return Ok(());
    }
    actor.draw();
    actor.animate(program)
}

/// The mask, or the claw, where whoever wears it says (`0xAA90C`).
pub(super) fn worn(actor: &mut Actor, act: &mut Act) -> Done {
    const WHO: u8 = 0x1C;
    /// The pair of pictures of each number.
    const PAIRS: u32 = 0xB_1910;
    const LISTS: [u32; 2] = [0x2B_55B0, 0x2B_634E];
    let program = act.program;
    if actor.state == State::Waits {
        actor.state = State::Acts;
        actor.layer = 0;
        actor.held[0] = 0;
        actor.part = part(program, WHO)?;
    }
    if actor.has_to_leave(act) {
        return Ok(());
    }
    let from = &act.world.worn;
    if from.pair == 0 {
        actor.held[0] = 0;
        return Ok(());
    }
    put(&mut actor.x, from.x);
    put(&mut actor.y, from.y);
    actor.is_turned = from.is_turned;
    let which = usize::from(actor.sub & 1);
    let pair = PAIRS + 4 * u32::from(from.pair) + 2 * which as u32;
    let number = u32::from(word(program, pair)?);
    if number != actor.held[0] {
        actor.held[0] = number;
        actor.animation = Animation::row(program, LISTS[which], number, 0)?;
    }
    actor.draw();
    Ok(())
}

/// A burst that another thing leaves, where a table says (`0xAC008`).
pub(super) fn leave_burst(actor: &Actor, act: &mut Act, number: u8) -> Done {
    const LIST: u32 = 0x10_4AAA;
    let program = act.program;
    if act.cast.free_places() == 0 {
        return Ok(());
    }
    let at = LIST + u32::from(word(program, LIST + 8)?) + 0x20 * u32::from(number);
    let mut near = |middle: u32, around: u32| {
        let around = word(program, at + around)? as i16;
        let more = (around >> 1) - (act.roll() & around);
        Ok::<_, DataError>(more.wrapping_add(word(program, at + middle)? as i16))
    };
    let y = near(2, 6)?;
    let x = near(0, 4)?;
    if let Some(spark) = spawn_spark(actor, act, [x, y]) {
        spark.is_turned = actor.is_turned;
        spark.option = actor.option;
        spark.args[..2].copy_from_slice(&actor.args[..2]);
    }
    Ok(())
}

/// One that goes with another thing, which decides the rest.
pub(super) fn spawn_spark<'a>(
    actor: &Actor,
    act: &'a mut Act,
    [x, y]: [i16; 2],
) -> Option<&'a mut Actor> {
    let leader = act.place;
    let spark = act.cast.take(kind::SPARK, 2)?;
    put(&mut spark.x, x);
    put(&mut spark.y, y);
    spark.leader = leader;
    spark.paint = 0xFF;
    spark.palette = actor.palette;
    spark.args[LAST] = actor.args[LAST];
    Some(spark)
}
