//! What *Blanka* breaks when he comes in (`0x964FE`).

use super::super::place_at;
use super::{Effect, Extra, What, World, extra};
use crate::{
    DataError,
    alpha::{
        character::{Style, byte, word},
        fight::{FLOOR, Player, Random},
        scene::Paint,
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

const ANIMATIONS: u32 = 0x25_A5C0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Blanka {
    /// A splinter of what he hangs from.
    Splinter,
    /// Something that falls near him.
    Falls,
    /// The dust in front of him and behind.
    Dust(u8),
    /// What his roll raises while he waits.
    Raised,
    /// Around who he holds in the air.
    Around,
    /// The shadow of one of his fruits, by its place (`0x96D24`).
    Shadow(u8),
}
use Blanka::*;

fn blanka(what: Blanka, by: &Player) -> Effect {
    extra(What::Blanka(what), by)
}

/// What he hangs from breaks there (`0x96DE6`).
pub(in crate::alpha::fight::effects) fn splinters(
    program: &Memory,
    by: &Player,
    rope: i32,
    random: &mut Random,
) -> Result<Vec<Effect>, DataError> {
    const ACROSS: u32 = Memory::encrypted(0x9_6E42);
    const UP: u32 = Memory::encrypted(0x9_6E6A);
    let mut all = Vec::new();
    for number in (0..4).rev() {
        let mut read = |table: u32| -> Result<i32, DataError> {
            let at = table + 8 * number + u32::from(random.roll() & 6);
            Ok(i32::from(word(program, at)? as i16) << 16)
        };
        let speed = [read(ACROSS)?, read(UP)?];
        let mut splinter = Effect { x: rope, ..blanka(Splinter, by) };
        super::change(&mut splinter, |one| one.speed = speed);
        all.push(splinter);
    }
    Ok(all)
}

/// He falls from above, and more things do (`0x61820`).
pub(in crate::alpha::fight) fn falls(by: &Player) -> [Effect; 6] {
    [Falls; 6].map(|one| blanka(one, by))
}

/// He has hit the floor (`0x6187C`).
pub(in crate::alpha::fight) fn dusts(by: &Player) -> [Effect; 2] {
    [2, 4].map(|row| Effect { row, y: FLOOR, ..blanka(Dust(row / 4), by) })
}

/// He rolls without going anywhere yet (`0x61868`).
pub(in crate::alpha::fight) fn raises(by: &Player) -> Effect {
    Effect { row: 2, y: FLOOR, ..blanka(Raised, by) }
}

/// The other one is between his hands (`0x618D2`).
pub(in crate::alpha::fight) fn surrounds(by: &Player) -> Effect {
    Effect { row: 4, ..blanka(Around, by) }
}

/// A fruit falls, and its shadow goes with it.
pub(in crate::alpha::fight) fn shadow_of_fruit(by: &Player, place: u8) -> Effect {
    Effect { row: 6, y: FLOOR, ..blanka(Shadow(place), by) }
}

impl Blanka {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if let Shadow(place) = self {
            const SHADOWS: u32 = 0x2E_514C;
            const SHOWS: u8 = 0x16;
            if is_new {
                effect.is_seen = false;
                effect.animation = Animation::of(program, SHADOWS, SHOWS)?;
                return Ok(());
            }
            let fruit = world.around.shots.iter().find(|one| one.place == [effect.side, place]);
            match fruit {
                Some(fruit) => effect.x = fruit.x,
                None => extra.end(effect),
            }
            return Ok(());
        }
        if is_new {
            effect.is_seen = false;
            effect.turns = [world.owner(effect).looks_right, false];
            if !matches!(self, Dust(_) | Raised) {
                effect.row = if self == Around { 4 } else { 2 };
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
            }
            match self {
                Shadow(_) => {}
                Splinter => start_splinter(extra, effect, world)?,
                Falls => {
                    let wait = world.random.roll() & 0x1F;
                    let away = world.random.roll() as i8;
                    let by = world.owner(effect);
                    effect.x = by.x + (i32::from(away) << 16);
                    place_at(&mut effect.y, FLOOR + (0xE8 << 16));
                    extra.floor = FLOOR;
                    extra.count = wait.into();
                    effect.animation = Animation::of(program, ANIMATIONS, 0x11)?;
                }
                Raised => {
                    let ahead = |speed: i32| if effect.turns[0] { speed } else { -speed };
                    let more = i32::from(world.random.roll() & 0xF) << 8;
                    extra.speed = [ahead(4 << 16), -0x8000];
                    extra.faster = [ahead(-0x1300 + more), 0x1800 + more];
                    effect.animation = Animation::of(program, super::super::ANIMATIONS, 0x16)?;
                }
                Around => effect.animation = Animation::of(program, ANIMATIONS, 0x88)?,
                Dust(which) => {
                    const SHOWS: u8 = 0x1E;
                    effect.animation =
                        Animation::of(program, super::super::ANIMATIONS, SHOWS + which)?;
                }
            }
            return Ok(());
        }
        match (self, extra.part) {
            (Raised, _) => {
                extra.go(effect);
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
                effect.is_seen = world.is_turn(effect);
                if !effect.is_seen {
                    return Ok(());
                }
            }
            (Around, part) => {
                let by = world.owner(effect);
                let mark = by.animation.frame.mark as i8;
                effect.is_seen = mark > 0;
                effect.go_to([by.column(), by.row()].map(super::near));
                effect.turns = [by.looks_right, false];
                if mark != 0 && part == 0 {
                    extra.next();
                }
                if mark <= 0 && (part != 0 || mark < 0) {
                    extra.end(effect);
                }
                return Ok(());
            }
            (Dust(_), _) => {
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
            }
            (Shadow(_), _) => return Ok(()),
            (Falls, 0) => {
                if extra.has_counted() {
                    extra.next();
                    extra.count = 0x78;
                    extra.speed = [0; 2];
                    extra.faster = [0, -0x5800];
                }
                effect.is_seen = false;
                return Ok(());
            }
            (Splinter | Falls, part) => {
                if extra.has_counted() {
                    extra.end(effect);
                    return Ok(());
                }
                extra.go(effect);
                let bounces = part >= if self == Falls { 2 } else { 1 };
                if extra.lands(effect) {
                    if bounces {
                        extra.bounces = extra.bounces.wrapping_sub(1);
                        if extra.bounces > 0x7F {
                            extra.end(effect);
                            return Ok(());
                        }
                    } else {
                        extra.next();
                    }
                    extra.speed[1] = -extra.speed[1] / 2;
                }
                effect.animation.step(program)?;
                effect.is_seen = !bounces || world.is_turn(effect);
                return Ok(());
            }
        }
        effect.animation.step(program)?;
        Ok(())
    }
}

fn start_splinter(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
) -> Result<(), DataError> {
    /// Which ones there are, by style and color.
    const WHICH: u32 = Memory::encrypted(0x9_6DDE);
    let program = world.program;
    extra.faster = [0, -0x4000];
    let by = world.owner(effect);
    let sign = if effect.turns[0] { 1 } else { -1 };
    effect.x += (sign * 0x28) << 16;
    extra.speed[0] *= sign;
    let style = match by.character.style {
        Style::X => 0,
        Style::A => 2,
        Style::V => 4,
    };
    let which = byte(program, WHICH + style + u32::from(by.has_kick_colors))?;
    let up = (world.random.roll() & 0x3F) + 0x60;
    effect.y = i32::from(up) << 16 | effect.y & super::super::FRACTION;
    extra.bounces = up & 3;
    extra.floor = FLOOR;
    extra.count = 0x78;
    let show = which + (world.random.roll() & 7);
    effect.animation = Animation::of(program, ANIMATIONS, show)?;
    Ok(())
}
