//! What is seen when *Juni* and *Juli* get some strength together, or do something at once (`0xA39D2`).

use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        fight::{Action, FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Partner {
    /// What goes around who gets some of the meter, at both sides of them.
    Around { is_behind: bool },
    /// The balls that come down on who gets some health, each one in another column.
    Ball(u8),
    /// The light at their feet.
    Feet,
    /// Those of a blow of both, on who gets it.
    Blow { is_behind: bool },
    /// The parts that come down with *Juli* when both come in.
    Falls { number: u8, part: u8 },
}

fn partner(what: Partner, by: &Player) -> Effect {
    extra(What::Partner(what), by)
}

pub(in crate::alpha::fight) fn gets_meter(by: &Player) -> [Effect; 2] {
    [false, true].map(|is_behind| partner(Partner::Around { is_behind }, by))
}

pub(in crate::alpha::fight) fn gets_health(by: &Player, number: u8) -> Effect {
    partner(Partner::Ball(number), by)
}

pub(in crate::alpha::fight) fn lights_feet(by: &Player) -> Effect {
    partner(Partner::Feet, by)
}

pub(in crate::alpha::fight) fn blow_of_both(by: &Player, other: &Player) -> [Effect; 2] {
    const UP: i32 = 0x40 << 16;
    [false, true].map(|is_behind| Effect {
        x: other.x,
        y: other.y + UP,
        ..partner(Partner::Blow { is_behind }, by)
    })
}

pub(in crate::alpha::fight) fn falls_with(by: &Player, number: u8) -> Effect {
    partner(Partner::Falls { number, part: 0 }, by)
}

/// The parts that come down with *Juli* (`0xA3EA8`): each one waits, falls, and ends once she has got up.
fn fall(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
    [number, part]: [u8; 2],
) -> Result<(), DataError> {
    let mark = world.owner(effect).animation.frame.mark;
    let mut goes_on = part;
    match part {
        0 => {
            if !extra.has_counted() {
                return Ok(());
            }
            effect.y += extra.speed[1];
            extra.speed[1] += extra.faster[1];
            effect.is_seen = true;
            if effect.y >> 16 <= FLOOR >> 16 {
                effect.y = FLOOR | effect.y & 0xFFFF;
                goes_on = 1;
            }
        }
        1 => {
            if mark == 1 {
                effect.animation.left = 1;
                goes_on = 2;
            }
            effect.animation.step(world.program)?;
        }
        _ if effect.animation.is_over() => {
            extra.end(effect);
            return Ok(());
        }
        _ => {
            effect.animation.step(world.program)?;
        }
    }
    extra.what = What::Partner(Partner::Falls { number, part: goes_on });
    Ok(())
}

impl Partner {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let by = world.owner(effect);
        if is_new {
            return self.start(extra, effect, world);
        }
        if let Self::Falls { number, part } = self {
            return fall(extra, effect, world, [number, part]);
        }
        let goes_on = matches!(by.action, Action::Special { special, .. } if !special.is_super);
        let is_blow = matches!(self, Self::Blow { .. });
        if !is_blow && !goes_on {
            extra.end(effect);
            return Ok(());
        }
        if matches!(self, Self::Feet) && extra.has_counted() {
            extra.end(effect);
            return Ok(());
        }
        if matches!(self, Self::Ball(_)) {
            effect.y += extra.speed[1];
            extra.speed[1] += extra.faster[1];
        }
        if matches!(self, Self::Ball(_) | Self::Blow { .. }) && effect.animation.is_over() {
            extra.end(effect);
            return Ok(());
        }
        effect.animation.step(world.program)?;
        if matches!(self, Self::Around { .. })
            && core::mem::take(&mut effect.animation.mark[0]) != 0
        {
            const STEP: i16 = 0xC;
            effect.x += near(if effect.turns[0] { STEP } else { -STEP });
        }
        Ok(())
    }

    fn start(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        const COMMON_LIST: u32 = 0x2E_50A0;
        const LIST: u32 = 0x29_EF6C;
        let by = world.owner(effect);
        effect.turns = [by.looks_right, false];
        effect.row = 2;
        if !matches!(self, Self::Blow { .. }) {
            // Only the whole numbers change. The fractions are still those of the last one in its place.
            let whole = |place: i32, last: i32| place & !0xFFFF | last & 0xFFFF;
            [effect.x, effect.y] = [whole(by.x, effect.x), whole(FLOOR, effect.y)];
        }
        let (list, show) = match self {
            Self::Around { is_behind } => (COMMON_LIST, 0x25 + u8::from(is_behind)),
            Self::Ball(_) => (LIST, 1),
            Self::Feet => (LIST, 2),
            Self::Blow { is_behind } => (LIST, 3 + u8::from(is_behind)),
            Self::Falls { number, .. } => (LIST, 5 + number),
        };
        match self {
            Self::Around { is_behind } => effect.row = if is_behind { 4 } else { 2 },
            Self::Blow { is_behind } => effect.row = if is_behind { 2 } else { 4 },
            Self::Ball(number) => {
                const COLUMNS: [i16; 4] = [7, 0x2A, 0x1D, 0x36];
                const UP: i16 = 0x70;
                let column = COLUMNS[usize::from(number / 2 % 4)];
                effect.x += near(if by.looks_right { -column } else { column });
                effect.y += near(UP);
                (extra.speed, extra.faster) = ([0, -0x2_0000], [0, -0x1000]);
            }
            Self::Feet => extra.count = 0x40,
            Self::Falls { number, .. } => {
                /// How long each one waits, and its column.
                const PARTS: [(u8, i16); 8] = [
                    (0x1C, -0x40),
                    (0x18, -0x30),
                    (0x10, -0x20),
                    (4, -0x10),
                    (8, 0x10),
                    (0x14, 0x20),
                    (0, 0x30),
                    (0xC, 0x40),
                ];
                const UP: i16 = 0xE0;
                let (waits, column) = PARTS[usize::from(number & 7)];
                effect.x += near(if by.looks_right { -column } else { column });
                effect.y += near(UP);
                effect.row = if number < 4 { 2 } else { 4 };
                extra.count = waits.into();
                (extra.speed, extra.faster) = ([0, -0x2_0000], [0, -0x6000]);
            }
        }
        if !matches!(self, Self::Around { .. }) {
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
        }
        effect.animation = Animation::of(world.program, list, show)?;
        effect.is_seen = false;
        Ok(())
    }
}
