//! What *Rose* waves when she comes in, and what she throws away in front of *M. Bison* (`0x972E4`).

use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        fight::{Action, FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
    rom::Memory,
};

const ANIMATIONS: u32 = 0x1C_0978;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rose {
    /// One of the two ends of what she waves.
    Waves { is_second: bool, blinks: u8, is_bright: bool },
    /// What falls from it.
    Sparks([Spark; 4], u8, From),
    /// It flies over the other one, and falls.
    Thrown,
}

/// Where they fall from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::alpha::fight) enum From {
    /// Around her, while she holds.
    Body,
    /// What she waves.
    Waves,
    /// From behind, while she slides.
    Behind,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Spark {
    animation: Animation,
    speed: [i16; 2],
    at: [i16; 2],
}

/// Both ends (`0x9784C`).
pub(in crate::alpha::fight) fn waves(by: &Player) -> [Effect; 2] {
    [false, true].map(|is_second| {
        let what = Rose::Waves { is_second, blinks: 0, is_bright: false };
        let mut wave = extra(What::Rose(what), by);
        let away = if is_second { 0x32 } else { -0x32 } << 16;
        wave.x += by.ahead(away);
        wave.y += 0x54 << 16;
        wave
    })
}

/// They fall now and then (`0x9723C`, `0x97274` and `0x972AC`).
pub(in crate::alpha::fight) fn sparks(by: &Player, from: From, pictures: u8) -> Option<Effect> {
    let every = if from == From::Waves { 8 } else { 4 };
    let what = Rose::Sparks([Spark::default(); 4], 0, from);
    pictures.is_multiple_of(every).then(|| extra(What::Rose(what), by))
}

/// What she throws (`0x97AFE`).
pub(in crate::alpha::fight) fn thrown(by: &Player) -> [Effect; 1] {
    [extra(What::Rose(Rose::Thrown), by)]
}

impl Rose {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        match self {
            Self::Waves { is_second, .. } if is_new => {
                const SPEEDS: [i32; 2] = [0x8000, 0x5000];
                const FASTER: [i32; 2] = [-0x800, -0x500];
                effect.row = 4;
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                let by = world.owner(effect);
                let sign = by.ahead(if is_second { -1 } else { 1 });
                extra.speed = [sign * SPEEDS[0], SPEEDS[1]];
                extra.faster = [sign * FASTER[0], FASTER[1]];
                effect.animation = Animation::of(world.program, ANIMATIONS, 2)?;
                extra.what = What::Rose(Self::Waves { is_second, blinks: 2, is_bright: false });
                effect.is_seen = false;
            }
            Self::Waves { is_second, blinks, is_bright } => {
                return wave(extra, effect, world, [is_second, is_bright], blinks);
            }
            Self::Sparks(sparks, turn, from) => {
                spark(extra, effect, world, is_new, (sparks, turn, from))?;
            }
            Self::Thrown if is_new => {
                effect.row = 2;
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                effect.turns = [world.owner(effect).looks_right, false];
                let other = &world.around.players[usize::from(1 - effect.side)];
                effect.x = other.x + other.ahead(0x40 << 16);
                effect.y = FLOOR + (0x40 << 16);
                extra.speed = [other.ahead(2 << 16), 8 << 16];
                extra.faster = [0, -0x8000];
                extra.floor = FLOOR;
                effect.animation = Animation::of(world.program, ANIMATIONS, 0xC)?;
                effect.is_seen = false;
            }
            Self::Thrown if extra.part == 0 => {
                extra.go(effect);
                if extra.lands(effect) {
                    extra.next();
                    extra.count = 0x17;
                }
                effect.animation.step(world.program)?;
            }
            Self::Thrown => {
                if extra.has_counted() {
                    extra.end(effect);
                } else {
                    // It has its own way to count the pictures.
                    effect.is_seen = world.around.view.pictures & 1 == 0;
                }
            }
        }
        Ok(())
    }
}

/// Every so many steps it changes its colors.
const BLINKS: u8 = 2;

fn wave(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    [is_second, is_bright]: [bool; 2],
    blinks: u8,
) -> Result<(), DataError> {
    let by = world.owner(effect);
    if by.is_unseen {
        effect.is_seen = false;
        return Ok(());
    }
    let (blinks, is_bright) =
        if blinks == 0 { (BLINKS, !is_bright) } else { (blinks - 1, is_bright) };
    effect.palette = Some(Paint::of(effect.side).and(is_bright.into()));
    extra.what = What::Rose(Rose::Waves { is_second, blinks, is_bright });
    const TURNS: i16 = 0x1F;
    match extra.part {
        0 => {
            extra.next();
            extra.count = TURNS;
        }
        1 if matches!(by.action, Action::Intro { .. }) && by.animation.frame.mark == 0 => {
            extra.go(effect);
            // It comes and goes.
            if extra.has_counted() {
                extra.count = TURNS;
                extra.faster = extra.faster.map(|one| -one);
            }
            if let Some(mut sparks) = sparks(by, From::Waves, world.around.view.pictures) {
                [sparks.x, sparks.y] = [effect.x, effect.y];
                sparks.turns = effect.turns;
                world.more.push(sparks);
            }
        }
        1 => {
            extra.next();
            effect.animation = Animation::of(world.program, ANIMATIONS, 8)?;
            return Ok(());
        }
        // It is still seen in this step.
        _ => extra.ends = effect.animation.is_over(),
    }
    effect.animation.step(world.program)?;
    Ok(())
}

/// Only one of the four moves and is seen in each step.
fn spark(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    is_new: bool,
    (mut sparks, turn, from): ([Spark; 4], u8, From),
) -> Result<(), DataError> {
    const SHOWS: u32 = Memory::encrypted(0x9_7138);
    const SPEEDS: u32 = Memory::encrypted(0x9_7190);
    const AWAY: u32 = Memory::encrypted(0x9_7202);
    let program = world.program;
    if is_new {
        effect.row = 2;
        effect.palette = Some(Paint::Further(2));
        let [x, y] = [effect.x, effect.y].map(|at| (at >> 16) as i16);
        for spark in &mut sparks {
            let show = byte(program, SHOWS + u32::from(world.random.roll() & 0xF))?;
            spark.animation = Animation::of(program, super::super::ANIMATIONS, show)?;
            let number = world.random.roll();
            let speed = |place: u32| Ok(word(program, place)? as i16);
            let turned = |speed: i16| if effect.turns[0] { -speed } else { speed };
            let place = SPEEDS + u32::from(number & 0x1C);
            [spark.speed, spark.at] = match from {
                From::Body => [
                    [turned(speed(place)?), speed(place + 2)?],
                    [x + i16::from(number & 0xF), y + 0x30],
                ],
                From::Waves => [[0, speed(place + 2)?], [x + i16::from(number & 7), y]],
                From::Behind => [
                    [turned(speed(AWAY + u32::from(number & 0xE))?), 0],
                    [x, y + 0x40 + i16::from(number & 0xF)],
                ],
            };
        }
        effect.rest = sparks[0].animation.frame as i32 & super::super::FRACTION;
        extra.what = What::Rose(Rose::Sparks(sparks, 3, from));
        effect.is_seen = false;
        return Ok(());
    }
    let turn = (turn + 1) & 3;
    let spark = &mut sparks[usize::from(turn)];
    // Their pictures last for one of their turns.
    spark.animation.left = 1;
    spark.animation.step(program)?;
    if spark.animation.is_over() {
        extra.end(effect);
        return Ok(());
    }
    spark.at = [0, 1].map(|one| spark.at[one] + spark.speed[one]);
    [effect.x, effect.y] = spark.at.map(near);
    effect.animation = spark.animation;
    effect.rest = sparks[0].animation.frame as i32 & super::super::FRACTION;
    extra.what = What::Rose(Rose::Sparks(sparks, turn, from));
    Ok(())
}
