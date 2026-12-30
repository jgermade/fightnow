//! What is seen when some moves start: the shadows of style V (`0x97C0E`) and the run of *Birdie* (`0x97B3E`).

use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::word,
        fight::{Action, FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
    rom::Memory,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    /// What rises from the floor while all is still.
    Floor { is_second: bool },
    /// What shines on them.
    Shine,
    /// Around the head of *Birdie*, while he runs.
    Streak,
    /// What he leaves behind.
    Puff,
    /// What goes up around *Ryu* (`0x8332E`), until he is in the air, or for as long as his super combo.
    Twister { until_air: bool },
    /// From the fire of *Dhalsim* (`0x9527E`).
    Spark,
}

fn start(what: Start, by: &Player) -> Effect {
    extra(What::Start(what), by)
}

pub(in crate::alpha::fight) fn spark_of_dhalsim(
    by: &Player,
    at: [i32; 2],
    speed: [i32; 2],
) -> Effect {
    let mut spark = start(Start::Spark, by);
    [spark.x, spark.y] = at;
    super::change(&mut spark, |extra| extra.speed = speed);
    spark
}

/// The three of who calls their shadows (`0x97CD6`). In the air there is only the first one.
pub(in crate::alpha::fight) fn calls_shadows(by: &Player) -> impl Iterator<Item = Effect> + use<> {
    /// How far behind and up, on the floor and in the air. They are in the instructions of each one.
    const PLACES: [[[i16; 2]; 2]; 32] = [
        [[0x13, 0x33], [-3, 0x41]],
        [[-0x24, 0x55], [-5, 0x45]],
        [[0xD, 0x39], [1, 0x47]],
        [[-6, 0x4C], [-2, 0x4E]],
        [[-7, 0x47], [-3, 0x50]],
        [[2, 0x50], [-1, 0x50]],
        [[-8, 0x51], [-0xA, 0x6A]],
        [[-0x1B, 0x69], [-2, 0x4A]],
        [[-0xB, 0x6A], [-0xB, 0x6A]],
        [[0xA, 0x50], [-7, 0x50]],
        [[0, 0x59], [-0x1D, 0x56]],
        [[-0x24, 0x64], [-7, 0x5F]],
        [[0, 0x3B], [8, 0x3F]],
        [[1, 0x49], [-5, 0x44]],
        [[-0x3B, 0x51], [-0xF, 0x54]],
        [[2, 0x55], [0, 0x55]],
        [[0, 0x55], [-0x24, 0x53]],
        [[-3, 0x4F], [-0xD, 0x44]],
        [[0x13, 0x33], [-3, 0x41]],
        [[8, 0x47], [-0xE, 0x47]],
        [[0x13, 0x33], [-3, 0x41]],
        [[0x13, 0x33], [-3, 0x41]],
        [[1, 0x49], [-5, 0x44]],
        [[0x13, 0x33], [-3, 0x41]],
        [[1, 0x49], [-5, 0x44]],
        [[1, 0x49], [-5, 0x44]],
        [[0x13, 0x33], [-3, 0x41]],
        [[0x13, 0x33], [-3, 0x41]],
        [[0x13, 0x33], [-3, 0x41]],
        [[0x13, 0x33], [-3, 0x41]],
        [[1, 0x49], [-5, 0x44]],
        [[1, 0x49], [-5, 0x44]],
    ];
    let [ahead, up] =
        PLACES[usize::from(by.character.index) % PLACES.len()][usize::from(by.is_in_air)];
    let mut shine = start(Start::Shine, by);
    shine.x -= by.ahead(i32::from(ahead) << 16);
    shine.y += i32::from(up) << 16;
    let floor =
        [false, true].map(|is_second| Effect { y: FLOOR, ..start(Start::Floor { is_second }, by) });
    core::iter::once(shine).chain(floor.into_iter().filter({
        let is_in_air = by.is_in_air;
        move |_| !is_in_air
    }))
}

/// *Birdie* starts to run.
pub(in crate::alpha::fight) fn streaks(by: &Player) -> [Effect; 2] {
    [puff(by), start(Start::Streak, by)]
}

pub(in crate::alpha::fight) fn puff(by: &Player) -> Effect {
    let puff = start(Start::Puff, by);
    Effect { y: puff.y + (0x6C << 16), ..puff }
}

/// `0x834A2` and `0x83428`.
pub(in crate::alpha::fight) fn twisters(by: &Player, until_air: bool) -> [Effect; 2] {
    const APART: i32 = 0x20 << 16;
    [false, true].map(|is_second| {
        let twister = start(Start::Twister { until_air }, by);
        let x = twister.x + if is_second { -APART } else { APART };
        Effect { x, turns: [is_second, false], ..twister }
    })
}

fn fly(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    is_new: bool,
) -> Result<(), DataError> {
    const LIST: u32 = 0x21_2EAE;
    const STEPS: i16 = 0x20;
    let by = world.owner(effect);
    if is_new {
        effect.row = 2;
        effect.of = Some(effect.side);
        effect.palette = Some(Paint::of(effect.side));
        effect.turns = [by.looks_right, false];
        extra.count = STEPS;
        effect.animation = Animation::of(world.program, LIST, 0xC)?;
        // It starts some steps away, and does the first one at once.
        effect.x += extra.speed[0] << 3;
        effect.y += extra.speed[1] << 4;
    }
    if !world.around.is_frozen && by.stop == 0 {
        let is_ending = extra.part != 0;
        if !is_ending {
            extra.count -= 1;
            if extra.count == 0 {
                extra.next();
                effect.animation = Animation::of(world.program, LIST, 0x11)?;
            }
        }
        extra.go(effect);
        effect.animation.step_by(world.program, 0x14)?;
        extra.ends = is_ending && effect.animation.is_over();
    }
    effect.see(world.around.view);
    Ok(())
}

/// It waits a step more to start, and it stops with everything.
fn twist(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    is_new: bool,
    until_air: bool,
) -> Result<(), DataError> {
    let by = world.owner(effect);
    effect.row = 2;
    effect.is_seen = false;
    if is_new {
        return Ok(());
    }
    if extra.part == 0 {
        if until_air || by.is_in_air {
            extra.next();
            effect.animation = Animation::of(world.program, super::super::ANIMATIONS, 0xF)?;
        }
        return Ok(());
    }
    if !world.around.is_frozen {
        let has_ended = if until_air {
            by.is_in_air || matches!(by.action, Action::Hurt(_) | Action::Held { .. })
        } else {
            !matches!(by.action, Action::Special { special, .. } if special.is_super)
        };
        if has_ended {
            extra.end(effect);
            return Ok(());
        }
        effect.animation.step(world.program)?;
    }
    effect.see(world.around.view);
    Ok(())
}

impl Start {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const BIRDIE: u32 = 0x1B_4836;
        if let Self::Twister { until_air } = self {
            return twist(extra, effect, world, is_new, until_air);
        }
        if self == Self::Spark {
            return fly(extra, effect, world, is_new);
        }
        let program = world.program;
        let by = world.owner(effect);
        if is_new {
            let (list, show) = match self {
                Self::Floor { is_second } => {
                    /// How far each one is from the middle of who calls them.
                    const AWAY: u32 = Memory::encrypted(0x9_7DC6);
                    let away = word(program, AWAY + 2 * u32::from(by.character.index))? as i16;
                    effect.x -= by.ahead(i32::from(away) << 16);
                    effect.row = if is_second { 4 } else { 2 };
                    (super::super::ANIMATIONS, 0x25 + u8::from(is_second))
                }
                Self::Shine => {
                    effect.row = 2;
                    (super::super::ANIMATIONS, 0x27)
                }
                Self::Streak | Self::Puff | Self::Twister { .. } | Self::Spark => {
                    effect.row = 6;
                    effect.of = Some(effect.side);
                    effect.palette = Some(Paint::of(effect.side));
                    (BIRDIE, 8 + u8::from(self == Self::Puff))
                }
            };
            effect.animation = Animation::of(program, list, show)?;
            return Ok(());
        }
        if extra.part != 0 {
            extra.end(effect);
            return Ok(());
        }
        let has_ended = match self {
            Self::Floor { .. } => !by.doing.is_freezing,
            Self::Streak => {
                effect.x = near(by.column()) | effect.x & super::super::FRACTION;
                // It is seen in one of every two steps.
                extra.count ^= 1;
                effect.is_seen = extra.count != 0;
                !matches!(by.action, Action::Special { special, part: ..8 }
                    if special.id == 0 && !special.is_super)
            }
            Self::Shine | Self::Puff | Self::Twister { .. } | Self::Spark => {
                effect.animation.is_over()
            }
        };
        match self {
            Self::Floor { .. } | Self::Shine if has_ended => extra.next(),
            _ => extra.ends = has_ended,
        }
        effect.animation.step(program)?;
        Ok(())
    }
}
