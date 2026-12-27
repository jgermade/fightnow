//! Those who carry *Karin* when she comes from the sky (`0xA4B90`), with their shadows (`0xA510C`).

use super::{Effect, Extra, Kind, Said, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};

const ANIMATIONS: u32 = 0x29_0590;
const SHADOWS: u32 = 0x2E_514C;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Karin {
    /// Who waits for her on the floor.
    Waits,
    /// What she comes in.
    Passes,
    /// What the one who waits says, over his head.
    Speaks,
    /// The shadow of one of them, by its place.
    Shadow(u8, u8),
}
use Karin::*;

/// All of it (`0x69D86`).
pub(in crate::alpha::fight) fn servants(by: &Player) -> [Effect; 2] {
    [Waits, Passes].map(|one| extra(What::Karin(one), by))
}

/// The shadow of the one in a place (`0xA510C`).
pub(super) fn shadow(of: u8, by: &Player) -> Effect {
    extra(What::Karin(Shadow(of, 0)), by)
}

impl Karin {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let show = |index: u8| Animation::of(program, ANIMATIONS, index);
        if is_new && self != Speaks && !matches!(self, Shadow(..)) {
            effect.turns = [world.owner(effect).looks_right, false];
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            effect.y = FLOOR;
            effect.is_seen = false;
        }
        // Those that wait count in every step.
        let is_time = !is_new && matches!(self, Waits | Passes) && extra.has_counted();
        match self {
            Waits if is_new => {
                effect.row = 4;
                effect.x = near(world.owner(effect).column());
                extra.count = 0x60;
                effect.animation = show(8)?;
                world.more.push(shadow(effect.place, world.owner(effect)));
                return Ok(());
            }
            Passes if is_new => {
                const FROM: i32 = 0x160 << 16;
                effect.row = 2;
                extra.count = 0x40;
                let sign = if effect.turns[0] { 1 } else { -1 };
                extra.speed = [sign * (8 << 16), 3 << 16];
                extra.faster = [0, -0x2000];
                effect.x = world.view() + (0xC0 << 16) - sign * FROM;
                effect.y = FLOOR + (0x38 << 16);
                effect.animation = show(0xB)?;
                return Ok(());
            }
            Speaks if is_new => {
                const UP: i32 = 0x60 << 16;
                effect.row = 0;
                effect.palette = Some(Paint::Further(2 * effect.side));
                effect.y += UP;
                let voice = world.owner(effect).character.voice(program, 0x1E)?;
                if let Some(sound) = voice {
                    // It comes from the other side.
                    let side = world.around.players.against(effect.side).side;
                    world.said.push(Said { sound, x: (effect.x >> 16) as i16, side });
                }
                effect.animation = Animation::of(program, super::super::ANIMATIONS, 1)?;
                effect.is_seen = false;
                return Ok(());
            }
            Waits => match extra.part {
                0 if is_time => {
                    extra.next();
                    extra.count = 0x30;
                    let mut sign = super::extra(What::Karin(Speaks), world.owner(effect));
                    [sign.x, sign.y] = [effect.x, effect.y];
                    world.more.push(sign);
                    effect.animation = show(9)?;
                }
                1 if is_time => {
                    extra.next();
                    extra.count = 0x30;
                    extra.speed = [if effect.turns[0] { -4 << 16 } else { 4 << 16 }, 0];
                    effect.animation = show(0xA)?;
                }
                2 => {
                    extra.go(effect);
                    extra.ends = is_time;
                }
                _ => {}
            },
            Passes => match extra.part {
                0 if is_time => {
                    extra.next();
                    extra.count = 0x1F;
                }
                0 => {}
                _ => {
                    if is_time {
                        if extra.part == 2 {
                            extra.ends = true;
                            effect.animation.step(program)?;
                            return Ok(());
                        }
                        extra.next();
                        extra.count = 0x30;
                        extra.speed = [if effect.turns[0] { 1 << 16 } else { -1 << 16 }, 6 << 16];
                        extra.faster = [0, -0x4000];
                    }
                    extra.go(effect);
                }
            },
            Speaks => extra.ends = effect.animation.is_over(),
            Shadow(of, shows) => return step_shadow(extra, effect, world, is_new, [of, shows]),
        }
        effect.animation.step(program)?;
        Ok(())
    }
}

fn step_shadow(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    is_new: bool,
    [of, shows]: [u8; 2],
) -> Result<(), DataError> {
    let Some(of_whom) = world.parent else {
        extra.end(effect);
        return Ok(());
    };
    if matches!(of_whom.kind, Kind::Extra(Extra { ends: true, .. })) {
        extra.ends = true;
    }
    let which = of_whom.animation.mark[0];
    if is_new {
        effect.row = 6;
        effect.y = of_whom.y;
        effect.turns = [false; 2];
    } else if which == 0 {
        effect.is_seen = false;
        return Ok(());
    }
    if is_new || which != shows {
        extra.what = What::Karin(Shadow(of, which));
        effect.animation = Animation::of(world.program, SHADOWS, which)?;
    }
    effect.x = of_whom.x;
    effect.is_seen = of_whom.is_seen;
    if effect.is_seen {
        effect.see(world.around.view);
    }
    Ok(())
}
