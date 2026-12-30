//! What falls from *Sodom*, *Dan* and *Sakura* when they win or lose (`0xA3FB4`), and what *Sodom* leaves while he drags
//! somebody (`0x93752`).

use super::super::FRACTION;
use super::{Effect, Extra, What, World, extra};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sodom {
    Falls(Thing),
    Chip,
}

/// Which one, as the game counts them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::alpha::fight) enum Thing {
    /// These two go up and down.
    Floats = 0,
    FloatsToo = 1,
    /// These two bounce once and stay there.
    Bounces = 2,
    BouncesToo = 3,
    /// It falls and goes.
    Drops = 5,
    Stays = 6,
    /// The one of *Dan* and *Sakura*.
    Other = 7,
    Once = 8,
}

pub(in crate::alpha::fight) fn falls_off(by: &Player, thing: Thing) -> Effect {
    /// How far behind and up.
    const PLACES: [[i32; 2]; 9] = [
        [-0x2D, 0x7E],
        [-0x32, 0x82],
        [0x44, 0x2C],
        [-0x30, 0x60],
        [0x30, 0x70],
        [-0x32, 0x1E],
        [-0x2F, 0x77],
        [-0x1A, 0x22],
        [-0x17, 0x5E],
    ];
    let mut effect = extra(What::Sodom(Sodom::Falls(thing)), by);
    let [behind, up] = PLACES[thing as usize];
    effect.x -= by.ahead(behind << 16);
    effect.y += up << 16;
    effect
}

/// `0x937B4`.
pub(in crate::alpha::fight) fn chip(by: &Player, luck: [u8; 2]) -> Effect {
    let mut effect = extra(What::Sodom(Sodom::Chip), by);
    let [ahead, up] = luck.map(|one| i32::from(one & 0xF));
    effect.x += by.ahead((0x5C + ahead) << 16);
    effect.y += up << 16;
    effect
}

impl Sodom {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const ANIMATIONS: u32 = 0x19_6FB6;
        /// Those of whom is not him.
        const OTHERS: u32 = 0x19_716E;
        let program = world.program;
        effect.is_seen = !is_new;
        let by = world.owner(effect);
        let Self::Falls(thing) = self else {
            const SHOW: u8 = 0x23;
            if is_new {
                effect.row = 0;
                extra.speed = [0, 4 << 16];
                effect.animation = Animation::of(program, super::super::ANIMATIONS, SHOW)?;
                return Ok(());
            }
            extra.go(effect);
            extra.ends = effect.animation.is_over();
            effect.animation.step(program)?;
            return Ok(());
        };
        let behind = |size: i32| -by.ahead(size);
        if is_new {
            const SODOM: u8 = 6;
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            effect.row = if thing == Thing::Once { 2 } else { 6 };
            extra.floor = FLOOR;
            [extra.speed, extra.faster] = match thing {
                Thing::Bounces => [[behind(0xC000), 2 << 16], [0, -0x1800]],
                Thing::BouncesToo => [[behind(-0xC000), 2 << 16], [0, -0x1800]],
                Thing::Drops => [[0, -0x2_8000], [0; 2]],
                _ => [[0; 2]; 2],
            };
            let show = match thing {
                Thing::Other => 0x16,
                Thing::Once => 0x1A,
                _ => 0x11 + thing as u8,
            };
            let list = if by.character.index == SODOM { ANIMATIONS } else { OTHERS };
            effect.animation = Animation::of(program, list, show)?;
            return Ok(());
        }
        if world.around.is_still {
            extra.end(effect);
            return Ok(());
        }
        let has_landed = |effect: &Effect| effect.y >> 16 <= FLOOR >> 16;
        match (thing, extra.part) {
            (Thing::Floats | Thing::FloatsToo, _) => {
                const TIMES: i16 = 0x20;
                extra.count = (extra.count + 1) % TIMES;
                // The second one starts by going down.
                let goes_down = (extra.count >= TIMES / 2) != (thing == Thing::FloatsToo);
                effect.y += if goes_down { -1 << 16 } else { 1 << 16 };
            }
            (Thing::Bounces | Thing::BouncesToo, 0) => {
                extra.go(effect);
                if has_landed(effect) {
                    extra.next();
                    effect.y = FLOOR | effect.y & FRACTION;
                    let is_odd = thing == Thing::BouncesToo;
                    let to_right = is_odd == effect.turns[0];
                    extra.speed = [if to_right { 0x2000 } else { -0x2000 }, 0x1_C000];
                    extra.faster = [0, -0x1800];
                }
            }
            (Thing::Bounces | Thing::BouncesToo, 1) => {
                extra.go(effect);
                if has_landed(effect) {
                    extra.next();
                    effect.y = FLOOR | effect.y & FRACTION;
                    let show = 0x18 + u8::from(thing == Thing::BouncesToo);
                    effect.animation = Animation::of(program, ANIMATIONS, show)?;
                }
            }
            (Thing::Bounces | Thing::BouncesToo, _) => return Ok(()),
            (Thing::Drops | Thing::Other, 0) => {
                extra.go(effect);
                if !has_landed(effect) {
                    return Ok(());
                }
                extra.next();
                effect.y = FLOOR | effect.y & FRACTION;
                extra.count = 8;
            }
            (Thing::Drops | Thing::Other, _) => {
                extra.count -= 1;
                extra.ends = extra.count < 0;
                return Ok(());
            }
            (Thing::Stays, _) => {}
            (Thing::Once, _) => {
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
            }
        }
        effect.animation.step(program)?;
        Ok(())
    }
}
