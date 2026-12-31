//! What *Rose* waves when she comes in, and what she throws away in front of *M. Bison* (`0x972E4`).

use super::super::FRACTION;
use super::super::place_at;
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
    Waves {
        is_second: bool,
        blinks: u8,
        is_bright: bool,
    },
    /// What falls from it.
    Sparks([Spark; 4], u8, From),
    /// It flies over the other one, and falls.
    Thrown,
    Once(Once),
    /// The orb with which she holds somebody, and what goes around it.
    Orb,
    /// What she waves in a pose, and how many steps it is until its row changes.
    Turns {
        blinks: u8,
        is_bright: bool,
        counts: [u8; 3],
    },
    /// She throws it in a pose, and it stays on the floor.
    Falls,
    /// What goes away from her in her last super combo.
    Leaves,
}

/// What is only seen once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Once {
    /// A projectile has gone into her.
    Absorbed,
    /// Her projectile, while she still has it.
    Held,
    /// A projectile has been sent back.
    Returned,
    /// Around the orb.
    Around,
    /// In a pose.
    Posing,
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

fn once(by: &Player, what: Once, [x, y]: [i32; 2]) -> Effect {
    let [x, y] = [x, y].map(|at| near((at >> 16) as i16));
    Effect { x, y, ..extra(What::Rose(Rose::Once(what)), by) }
}

/// A projectile goes back, or into her (`0x979FA` and `0x792BE`).
pub(in crate::alpha::fight) fn returned(by: &Player, at: [i32; 2], is_absorbed: bool) -> Effect {
    once(by, if is_absorbed { Once::Absorbed } else { Once::Returned }, at)
}

/// Around her projectile, each time in another place (`0x97982`).
pub(in crate::alpha::fight) fn held(by: &Player, [x, y]: [i32; 2], turn: u8) -> Effect {
    const PLACES: [[i32; 2]; 8] = [
        [0x11, -0xE],
        [0xF, -4],
        [0x22, 0xF],
        [0x18, 0],
        [0x12, 0xF],
        [0xE, 5],
        [0x29, -0xC],
        [0x1F, 4],
    ];
    let [behind, up] = PLACES[usize::from(turn) % PLACES.len()];
    once(by, Once::Held, [x - by.ahead(behind << 16), y + (up << 16)])
}

/// `0x46948`.
pub(in crate::alpha::fight) fn orb(by: &Player) -> Effect {
    extra(What::Rose(Rose::Orb), by)
}

/// `0x97A3E`.
pub(in crate::alpha::fight) fn leaves_her(by: &Player) -> Effect {
    extra(What::Rose(Rose::Leaves), by)
}

/// What there is in her poses, if any.
pub(in crate::alpha::fight) fn pose_of_rose(by: &Player, pose: u8) -> Option<Effect> {
    let what = match pose {
        0x24 => Rose::Turns { blinks: 2, is_bright: false, counts: [0; 3] },
        0x27 => Rose::Once(Once::Posing),
        0x33 => Rose::Falls,
        _ => return None,
    };
    Some(extra(What::Rose(what), by))
}

impl Rose {
    /// It keeps its place for a step more after it has been seen for the last time (`0x977AE`).
    pub(super) fn lingers(self) -> bool {
        !matches!(self, Self::Sparks(..) | Self::Thrown)
    }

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
            Self::Once(what) => {
                if is_new {
                    let (list, show, row) = match what {
                        Once::Absorbed => (0x1C_0994, 4, 4),
                        Once::Held => (ANIMATIONS, 0, 2),
                        Once::Returned => (ANIMATIONS, 1, 2),
                        Once::Around => (ANIMATIONS, 4 + (world.random.roll() & 3), 2),
                        Once::Posing => (ANIMATIONS, 0xB, 2),
                    };
                    effect.row = row;
                    // The one that is sent back can be of anybody.
                    effect.of = (what != Once::Returned).then_some(effect.side);
                    effect.palette = Some(Paint::of(effect.side));
                    effect.animation = Animation::of(world.program, list, show)?;
                    effect.is_seen = false;
                    return Ok(());
                }
                if what == Once::Around {
                    let by = world.owner(effect);
                    effect.go_to([by.column(), by.row()].map(near));
                }
                if what == Once::Posing && effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
                extra.ends = effect.animation.is_over();
                // The pictures of this one have more bytes (`0x97678`).
                let bytes = if what == Once::Absorbed { 0x14 } else { Animation::FRAME };
                effect.animation.step_by(world.program, bytes)?;
            }
            Self::Orb => {
                let program = world.program;
                if is_new {
                    let by = world.owner(effect);
                    effect.row = 2;
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::of(effect.side));
                    place_at(&mut effect.x, near(by.column()) - by.ahead(7 << 16));
                    place_at(&mut effect.y, near(by.row() - 5));
                    extra.count = i16::from(world.random.roll() & 0x1F) + 0x10;
                    effect.animation = Animation::of(program, ANIMATIONS, 3)?;
                    effect.is_seen = false;
                    return Ok(());
                }
                let by = world.owner(effect);
                if by.is_in_air || !matches!(by.action, Action::Throw { .. }) {
                    extra.end(effect);
                    return Ok(());
                }
                if world.around.is_frozen {
                    return Ok(());
                }
                extra.count -= 1;
                if extra.count < 0 {
                    extra.count = i16::from(world.random.roll() & 0x1F) + 8;
                    let by = world.owner(effect);
                    let around = once(by, Once::Around, [effect.x, effect.y]);
                    world.more.push(around);
                }
                fall_from(effect, world);
                effect.animation.step(program)?;
            }
            Self::Turns { blinks, is_bright, counts } => {
                turn(extra, effect, world, is_new, (blinks, is_bright, counts))?;
            }
            Self::Falls => {
                let by = world.owner(effect);
                if is_new {
                    effect.row = 2;
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::of(effect.side));
                    effect.x = (near(by.column()) - by.ahead(0x38 << 16)) | (effect.x & FRACTION);
                    effect.y = near(by.row() + 0x49) | effect.y & FRACTION;
                    extra.speed = [by.ahead(1 << 16), 2 << 16];
                    extra.faster = [0, -0x2000];
                    extra.floor = FLOOR;
                    effect.animation = Animation::of(world.program, ANIMATIONS, 9)?;
                    effect.is_seen = false;
                } else if extra.part == 0 {
                    extra.go(effect);
                    if extra.lands(effect) {
                        extra.next();
                        effect.animation = Animation::of(world.program, ANIMATIONS, 0xA)?;
                    } else {
                        effect.animation.step(world.program)?;
                    }
                }
            }
            Self::Leaves => {
                let by = world.owner(effect);
                if is_new {
                    const RAYS: u32 = 0x17_BEFA;
                    effect.row = 2;
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::of(effect.side));
                    extra.count = 0x10;
                    place_at(&mut effect.x, near(by.column()) - by.ahead(0x60 << 16));
                    extra.speed = [by.ahead(0xC << 16), 0];
                    extra.faster = [by.ahead(-0xC000), 0];
                    effect.animation = Animation::of(world.program, RAYS, 0)?;
                    effect.is_seen = false;
                    return Ok(());
                }
                if world.around.is_frozen {
                    return Ok(());
                }
                if extra.part == 0 {
                    extra.count -= 1;
                    if extra.count < 0 {
                        extra.next();
                        extra.count = 8;
                    }
                    extra.go(effect);
                } else {
                    extra.count -= 1;
                    extra.ends = extra.count < 0;
                    if extra.count & 1 != 0 {
                        effect.is_seen = !effect.is_seen;
                    }
                }
                effect.animation.step(world.program)?;
            }
            Self::Thrown if is_new => {
                effect.row = 2;
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                effect.turns = [world.owner(effect).looks_right, false];
                let other = world.around.players.against(effect.side);
                effect.x = other.x + other.ahead(0x40 << 16);
                place_at(&mut effect.y, FLOOR + (0x40 << 16));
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

/// Now and then there are sparks from where it is.
fn fall_from(effect: &Effect, world: &mut World<'_>) {
    let by = world.owner(effect);
    if let Some(mut sparks) = sparks(by, From::Waves, world.around.view.pictures) {
        [sparks.x, sparks.y] = [effect.x, effect.y];
        sparks.turns = effect.turns;
        world.more.push(sparks);
    }
}

/// `0x975FA`.
fn turn(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    is_new: bool,
    (blinks, is_bright, mut counts): (u8, bool, [u8; 3]),
) -> Result<(), DataError> {
    /// Steps until it changes across, up, and in front or behind.
    const COUNTS: [u8; 3] = [0x13, 0x1F, 0x27];
    let program = world.program;
    if is_new {
        let by = world.owner(effect);
        effect.row = 4;
        effect.of = Some(effect.side);
        effect.palette = Some(Paint::of(effect.side));
        effect.x = (near(by.column()) + by.ahead(0x31 << 16)) | (effect.x & FRACTION);
        effect.y = near(by.row() + 0x52) | effect.y & FRACTION;
        extra.speed = [by.ahead(5 << 16), 0];
        extra.faster = [by.ahead(-0x8000), -0x4000];
        effect.animation = Animation::of(program, ANIMATIONS, 2)?;
        effect.is_seen = false;
        return Ok(());
    }
    let (blinks, is_bright) =
        if blinks == 0 { (BLINKS, !is_bright) } else { (blinks - 1, is_bright) };
    effect.palette = Some(Paint::of(effect.side).and(is_bright.into()));
    match extra.part {
        0 => {
            extra.next();
            extra.count = 0xA;
        }
        1 => {
            extra.count -= 1;
            if extra.count < 0 {
                extra.next();
                counts = [0x13, 0xF, 0x1D];
            }
        }
        _ => {
            extra.go(effect);
            let is_time = core::array::from_fn::<_, 3, _>(|which| {
                let is_time = counts[which] == 0;
                counts[which] = if is_time { COUNTS[which] } else { counts[which] - 1 };
                is_time
            });
            for (faster, is_time) in extra.faster.iter_mut().zip(is_time) {
                *faster = if is_time { -*faster } else { *faster };
            }
            for _ in is_time.into_iter().step_by(2).filter(|is_time| *is_time) {
                effect.row ^= 6;
            }
            fall_from(effect, world);
        }
    }
    extra.what = What::Rose(Rose::Turns { blinks, is_bright, counts });
    effect.animation.step(program)?;
    Ok(())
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
            fall_from(effect, world);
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
    effect.go_to(spark.at.map(near));
    effect.animation = spark.animation;
    effect.rest = sparks[0].animation.frame as i32 & super::super::FRACTION;
    extra.what = What::Rose(Rose::Sparks(sparks, turn, from));
    Ok(())
}
