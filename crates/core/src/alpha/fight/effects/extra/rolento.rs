//! What *Rolento* leaves around: his wire, his bombs and what explodes (`0xA42FA`).

use super::super::place_at;
use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        fight::{Action, FLOOR, Player, Random, View},
        scene::Paint,
        sound::{Said, common},
        stage::Animation,
    },
    rom::Memory,
};
use alloc::vec::Vec;

/// Another list of his, apart from the usual one.
const ANIMATIONS: u32 = 0x20_44B0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Rolento {
    /// Where his wire ends, while he pulls from it.
    Pole,
    /// It is only seen once.
    Flash,
    /// A picture on what is seen, not on the stage, while he wins. Some change when he ends (`0xA4592`).
    Strip {
        changes: bool,
    },
    Bomb(Falls),
    /// One of the three grenades that he leaves on who he throws, so far from them.
    Grenade([i16; 2]),
}

/// Why a bomb falls, which is also how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::alpha::fight) enum Falls {
    /// He provokes. What it hits is a projectile.
    Bounces,
    /// He wins, and it goes to the other one.
    OnThem,
    /// He wins, and it goes up and comes back to him.
    OnHim,
}

fn rolento(what: Rolento, by: &Player) -> Effect {
    extra(What::Rolento(what), by)
}

fn flash(by: &Player, show: u8, at: [i32; 2]) -> Effect {
    let [x, y] = at;
    Effect { x, y, show, ..rolento(Rolento::Flash, by) }
}

/// The wire goes along the floor, and there is one now and then so far from him (`0x50C5E`).
pub(in crate::alpha::fight) fn wire(by: &Player, column: i16, pictures: u8) -> Option<Effect> {
    (pictures & 7 == 0).then(|| flash(by, 0x4E, [near(column), FLOOR]))
}

/// It has not taken anybody (`0x5095C`).
pub(in crate::alpha::fight) fn wire_ends(by: &Player, column: i16) -> Effect {
    flash(by, 0x4B, [near(column), FLOOR])
}

/// `0x50C9A`.
pub(in crate::alpha::fight) fn pole(by: &Player) -> Effect {
    const RIGHT: i16 = View::RIGHT + 0x160;
    const LEFT: i16 = View::LEFT + 0x20;
    let column = by.column();
    let column =
        if by.looks_right { (column + 0x40).min(RIGHT) } else { (column - 0x40).max(LEFT) };
    Effect { x: near(column), y: FLOOR + (0xD8 << 16), ..rolento(Rolento::Pole, by) }
}

pub(in crate::alpha::fight) fn bomb(by: &Player, falls: Falls) -> Effect {
    Effect {
        x: near(by.column()) + by.ahead(0x33 << 16),
        y: FLOOR + (0x3B << 16),
        ..rolento(Rolento::Bomb(falls), by)
    }
}

/// `0x51892`.
pub(in crate::alpha::fight) fn grenades(by: &Player) -> [Effect; 3] {
    [[0, 0], [-7, -2], [-0x11, -3]].map(|away| rolento(Rolento::Grenade(away), by))
}

/// Something explodes there (`0x797D8` and `0x79816`).
pub(in crate::alpha::fight) fn explosion(
    program: &Memory,
    by: &Player,
    [x, y]: [i32; 2],
    random: &mut Random,
) -> Result<[Effect; 3], DataError> {
    const AWAY: u32 = Memory::encrypted(0x7_9864);
    let [x, y] = [x, y].map(|at| (at >> 16) as i16);
    let mut more = || {
        let place = AWAY + u32::from(random.roll() & 0x3C);
        let away = [word(program, place)? as i16, word(program, place + 2)? as i16];
        Ok::<_, DataError>(flash(by, 0x52, [near(x + away[0]), near(y + away[1])]))
    };
    Ok([flash(by, 0x51, [near(x), near(y + 0x10)]), more()?, more()?])
}

/// There is one for each number that his frames have (`0x4F218`).
pub(in crate::alpha::fight) fn strip(program: &Memory, by: &Player) -> Result<Effect, DataError> {
    const PLACES: u32 = Memory::encrypted(0x4_F27C);
    const UP: i16 = 0xF0;
    let place = PLACES + 4 * u32::from(by.animation.frame.stride as u8 & 0xF);
    let changes = byte(program, place + 3)? == 3;
    Ok(Effect {
        x: near(word(program, place)? as i16),
        y: near(UP),
        show: byte(program, place + 2)?,
        layer: None,
        ..rolento(Rolento::Strip { changes }, by)
    })
}

impl Rolento {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let show = |index: u8| Animation::of(program, ANIMATIONS, index);
        let players = world.around.players;
        let [by, other] = [&players[usize::from(effect.side)], players.against(effect.side)];
        // Part of how far the other one is.
        let away = |shift: u8| other.x.wrapping_sub(by.x) >> shift;
        if is_new {
            effect.is_seen = false;
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            effect.row = match self {
                Self::Pole | Self::Strip { .. } => 0,
                Self::Flash | Self::Bomb(Falls::OnThem | Falls::OnHim) => 6,
                Self::Bomb(Falls::Bounces) | Self::Grenade(_) => 2,
            };
            let index = match self {
                Self::Pole => 0x56,
                Self::Flash | Self::Strip { .. } => effect.show,
                Self::Bomb(falls) => {
                    [extra.speed, extra.faster] = match falls {
                        Falls::Bounces => [[away(7), 3 << 16], [0, -0xA000]],
                        Falls::OnThem => [[away(6), 3 << 16], [0, -0xA000]],
                        Falls::OnHim => [[0, 6 << 16], [0, -0xA000]],
                    };
                    0x4F
                }
                Self::Grenade([behind, _]) => {
                    extra.count = 0x28;
                    match behind {
                        0 => 0x53,
                        -7 => 0x54,
                        _ => 0x55,
                    }
                }
            };
            effect.animation = show(index)?;
            return Ok(());
        }
        if let Self::Strip { changes } = self {
            if world.around.is_frozen {
            } else if changes && extra.part == 0 && by.animation.is_over() {
                extra.next();
                effect.show += 2;
                effect.animation = show(effect.show)?;
            } else {
                effect.animation.step(program)?;
            }
            return Ok(());
        }
        if world.around.is_frozen {
            return Ok(());
        }
        match (self, extra.part) {
            (Self::Pole, 0) => {
                if matches!(by.action, Action::Special { .. }) && by.doing.more[1] != 0 {
                    effect.animation.step(program)?;
                } else {
                    extra.next();
                    effect.animation = show(0x57)?;
                }
            }
            (Self::Strip { .. }, _) => {}
            (Self::Pole | Self::Flash, _) => {
                extra.ends = effect.animation.is_over();
                effect.animation.step(program)?;
            }
            (Self::Bomb(falls), part) => {
                if falls == Falls::Bounces && part == 3 {
                    extra.ends = effect.animation.is_over();
                    effect.animation.step(program)?;
                    return Ok(());
                }
                extra.go(effect);
                extra.floor = FLOOR;
                if effect.y >> 16 < FLOOR >> 16 {
                    place_at(&mut effect.y, FLOOR);
                    let bounce = match (falls, part) {
                        (Falls::Bounces, 0) => Some([away(7), 4 << 16, -0x8000]),
                        (Falls::Bounces, 1) => Some([away(8), 2 << 16, -0x4000]),
                        (Falls::OnThem, 0) => Some([away(6), 4 << 16, -0x8000]),
                        (Falls::OnThem, 1) => Some([away(7), 2 << 16, -0x4000]),
                        _ => None,
                    };
                    extra.next();
                    if let Some([x, y, more]) = bounce {
                        [extra.speed, extra.faster] = [[x, y], [0, more]];
                    } else if falls == Falls::Bounces {
                        effect.of = None;
                        effect.palette = None;
                        effect.animation = Animation::of(program, super::super::ANIMATIONS, 0x16)?;
                        world.say(effect, common::EXPLODES);
                        return Ok(());
                    } else {
                        let at = [effect.x, effect.y];
                        let all = explosion(program, by, at, world.random)?;
                        for one in &all {
                            world.say(one, common::EXPLODES);
                        }
                        world.more.extend(all);
                        extra.ends = true;
                        return Ok(());
                    }
                }
                effect.animation.step(program)?;
            }
            (Self::Grenade(away), 0) => {
                if extra.has_counted() {
                    if !other.harm.has_fallen {
                        // They fall by themselves.
                        const GOES: [[[i32; 2]; 2]; 4] = [
                            [[3 << 16, 0xA_0000], [-0x1000, -0x8000]],
                            [[6 << 16, 0xB_0000], [0x2000, -0x8000]],
                            [[-3 << 16, 0xC_0000], [-0x3000, -0x8000]],
                            [[-6 << 16, 8 << 16], [0x1000, -0x8000]],
                        ];
                        let which = super::super::PLACES as u8 - effect.place;
                        [extra.speed, extra.faster] = GOES[usize::from(which & 3)];
                        extra.part = 2;
                        extra.count = 0x18;
                        return Ok(());
                    }
                    let mut luck = || (i32::from(world.random.roll() & 0x3F) - 0x20) << 16;
                    let [x, y] = [luck(), luck()];
                    effect.x = effect.x.wrapping_add(x);
                    effect.y = effect.y.wrapping_add(y);
                    let which = super::super::PLACES as u8 - effect.place;
                    effect.animation = show(0x51 + (which & 1))?;
                    extra.next();
                    world.say(effect, common::EXPLODES);
                    return Ok(());
                }
                /// For each character, and each frame of his.
                const PLACES: u32 = 0x12_00D4;
                const PLACE: u32 = 0x10;
                let frame = byte(program, by.animation.frame.address + PLACE)?;
                let list = PLACES
                    + u32::from(word(program, PLACES + 2 * u32::from(other.character.index))?);
                let at = list + 8 * u32::from(frame);
                let [x, y] = [word(program, at)? as i16, word(program, at + 2)? as i16];
                let x = x.wrapping_add(away[0]);
                effect.turns = [other.looks_right, false];
                place_at(
                    &mut effect.x,
                    near(other.column() + if other.looks_right { -x } else { x }),
                );
                place_at(&mut effect.y, near(other.row() + y + away[1]));
                effect.animation.step(program)?;
            }
            (Self::Grenade(_), 1) => {
                if effect.animation.is_over() {
                    extra.end(effect);
                } else {
                    effect.animation.step(program)?;
                }
            }
            (Self::Grenade(_), _) => {
                if extra.has_counted() {
                    extra.end(effect);
                } else {
                    extra.go(effect);
                    effect.animation.step(program)?;
                }
            }
        }
        Ok(())
    }
}

/// Those of a grenade that he had thrown.
pub(in crate::alpha::fight) fn explodes(
    program: &Memory,
    by: &mut Player,
    at: [i32; 2],
    random: &mut Random,
) -> Result<(), DataError> {
    let all: Vec<_> = explosion(program, by, at, random)?.into();
    // All of them are heard where it was.
    let said = Said { sound: common::EXPLODES, x: (at[0] >> 16) as i16, side: by.side };
    by.said.extend([said; 3]);
    by.made.extend(all);
    Ok(())
}
