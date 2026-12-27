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
}

fn start(what: Start, by: &Player) -> Effect {
    extra(What::Start(what), by)
}

/// The three of who calls their shadows (`0x97CD6`). In the air there is only the first one.
pub(in crate::alpha::fight) fn calls_shadows(by: &Player) -> impl Iterator<Item = Effect> + use<> {
    /// How far ahead and up, on the floor and in the air. They are in the instructions of each one.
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
    shine.x += by.ahead(i32::from(ahead) << 16);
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

impl Start {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const BIRDIE: u32 = 0x1B_4836;
        let program = world.program;
        let by = world.owner(effect);
        if is_new {
            let (list, show) = match self {
                Self::Floor { is_second } => {
                    /// How far each one is from the middle of who calls them.
                    const AWAY: u32 = Memory::encrypted(0x9_7DC6);
                    let away = word(program, AWAY + 2 * u32::from(by.character.index))? as i16;
                    effect.x += by.ahead(i32::from(away) << 16);
                    effect.row = if is_second { 4 } else { 2 };
                    (super::super::ANIMATIONS, 0x25 + u8::from(is_second))
                }
                Self::Shine => {
                    effect.row = 2;
                    (super::super::ANIMATIONS, 0x27)
                }
                Self::Streak | Self::Puff => {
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
            Self::Shine | Self::Puff => effect.animation.is_over(),
        };
        match self {
            Self::Floor { .. } | Self::Shine if has_ended => extra.next(),
            _ => extra.ends = has_ended,
        }
        effect.animation.step(program)?;
        Ok(())
    }
}
