//! What goes with *Cody* and his stones (`0x931C4`).

use super::{Effect, Extra, What, World, extra};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player, shot::Flight},
        scene::Paint,
        stage::Animation,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Cody {
    /// Around him, when he starts to kick (`0x9337C`).
    Glow,
    /// One of the two that go with the stone until it hits something, and whether they already fall (`0x933A6`).
    Pebble { is_small: bool, falls: bool },
}
use Cody::*;

pub(in crate::alpha::fight) fn glow_of_cody(by: &Player) -> Effect {
    extra(What::Cody(Glow), by)
}

pub(in crate::alpha::fight) fn pebbles(by: &Player) -> [Effect; 2] {
    [true, false].map(|is_small| extra(What::Cody(Pebble { is_small, falls: false }), by))
}

impl Cody {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0x27_6258;
        const LATER: [i32; 2] = [2 << 16, -0x4000];
        let program = world.program;
        if is_new {
            let by = world.owner(effect);
            effect.is_seen = false;
            effect.row = 2;
            effect.turns = [by.looks_right, false];
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            [effect.x, effect.y] = [by.x, by.y];
            extra.floor = FLOOR;
            let show = match self {
                Glow => 0xAB,
                Pebble { is_small: true, .. } => {
                    extra.speed = [by.ahead(-4 << 16), 9 << 16];
                    extra.faster = [by.ahead(0x500), -0x1_8000];
                    0xA8
                }
                Pebble { .. } => {
                    extra.speed = [by.ahead(-0x2_8000), 6 << 16];
                    extra.faster = [by.ahead(0x500), -0xE000];
                    0xA9
                }
            };
            effect.animation = Animation::of(program, LIST, show)?;
            return Ok(());
        }
        match self {
            Glow => {
                if !world.around.is_frozen {
                    if effect.animation.is_over() {
                        extra.end(effect);
                        return Ok(());
                    }
                    effect.animation.step(program)?;
                }
                effect.see(world.around.view);
            }
            Pebble { is_small, falls: false } => {
                let stone = world.around.shots.last_of(effect.side);
                let Some(stone) = stone.filter(|one| one.flight != Flight::Gone) else {
                    extra.end(effect);
                    return Ok(());
                };
                let [ahead, up] = if is_small { [-0xA, 3] } else { [6, 6] };
                let ahead = if effect.turns[0] { ahead } else { -ahead };
                effect.x = stone.x + (ahead << 16);
                effect.y = stone.y + (up << 16);
                if matches!(stone.flight, Flight::End(_)) {
                    extra.what = What::Cody(Pebble { is_small, falls: true });
                }
                effect.animation.step(program)?;
            }
            Pebble { falls: true, .. } => {
                extra.go(effect);
                if extra.lands(effect) {
                    [extra.speed[1], extra.faster[1]] = LATER;
                    extra.part += 1;
                    extra.ends = extra.part > 1;
                }
                effect.animation.step(program)?;
                effect.is_seen = world.around.view.pictures & 1 != 0;
            }
        }
        Ok(())
    }
}
