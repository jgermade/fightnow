//! What comes in with *M. Bison* (`0x9380E`), and what *Sagat* wears when he waits for *Ryu* (`0x91866`).

use super::super::place_at;
use super::{Effect, Extra, Half, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{Frame, List, long, word},
        fight::{Action, FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
    rom::Memory,
};

const BISON: u32 = 0x1C_F38A;
const CAPE: u32 = 0x1E_95D2;
const TORN: u32 = 0x1E_DA74;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Boss {
    /// The light around the last *M. Bison* while he comes down.
    Falls,
    /// When he gets near to the floor.
    Glows(bool),
    /// What *M. Bison* raises just before he lands.
    Lands,
    /// *Sagat* is still below his cape.
    Waits,
    /// He takes it off, and it flies away.
    Cape,
    /// Two pieces of something else.
    Torn,
    /// *M. Bison* appears in front of those who were his when they win, and floats there (`0xA3D0A`).
    Floats,
    /// He comes also inside of the ball of *Juni* and *Juli*, once behind another, and this is the place of the ball
    /// (`0xA3F10`).
    Follows(u8),
}
use Boss::*;

fn boss(what: Boss, by: &Player) -> [Effect; 1] {
    [extra(What::Boss(what), by)]
}

pub(in crate::alpha::fight) fn falling_bison(by: &Player) -> [Effect; 1] {
    boss(Falls, by)
}

pub(in crate::alpha::fight) fn glowing_bison(by: &Player) -> [Effect; 1] {
    boss(Glows(false), by)
}

pub(in crate::alpha::fight) fn landing_bison(by: &Player) -> [Effect; 1] {
    boss(Lands, by)
}

/// (`0x4A91A`)
pub(in crate::alpha::fight) fn cape(by: &Player) -> [Effect; 2] {
    [Waits, Cape].map(|one| extra(What::Boss(one), by))
}

pub(in crate::alpha::fight) fn floating_bison(by: &Player) -> Effect {
    extra(What::Boss(Floats), by)
}

/// The two that go after a ball, with its speed.
pub(in crate::alpha::fight) fn inside_the_ball(
    by: &Player,
    place: u8,
    at: [i32; 2],
    speed: i32,
) -> [Effect; 2] {
    [0xC, 0x18].map(|wait| {
        let mut one = extra(What::Boss(Follows(place)), by);
        [one.x, one.y] = at;
        super::change(&mut one, |extra| {
            extra.count = wait;
            extra.speed = [speed, 0];
        });
        one
    })
}

impl Boss {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let by = world.owner(effect);
        if let Follows(place) = self {
            const HIM: u8 = 10;
            const COLORS: u8 = 4;
            if is_new {
                (effect.of, effect.whose) = (None, Some(HIM));
                effect.palette = Some(Paint::of(effect.side).and(COLORS));
                effect.row = 4;
                effect.turns = [by.looks_right, false];
                effect.animation = Animation::of(program, BISON, 0x49)?;
                effect.is_seen = false;
                return Ok(());
            }
            if !world.around.shots.iter().any(|one| one.place == [effect.side, place]) {
                extra.end(effect);
                return Ok(());
            }
            if (!world.around.is_frozen || by.doing.is_freezing) && extra.has_counted() {
                extra.count = -1;
                if effect.animation.mark[1] & 0x80 == 0 {
                    extra.go(effect);
                }
                effect.animation.step(program)?;
                let color = COLORS.wrapping_add(effect.animation.mark[0]);
                effect.palette = Some(Paint::of(effect.side).and(color));
            }
            effect.is_seen = extra.count < 0;
            if effect.is_seen {
                effect.see(world.around.view);
            }
            return Ok(());
        }
        if is_new {
            effect.turns = [by.looks_right, false];
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            effect.row = 2;
            effect.go_to([by.column(), by.row()].map(near));
            match self {
                Follows(_) => {}
                Falls => {
                    effect.row = 4;
                    place_at(&mut effect.y, FLOOR);
                    (effect.of, effect.palette) = (None, None);
                    effect.animation = Animation::of(program, super::super::ANIMATIONS, 0x47)?;
                }
                Glows(_) => effect.animation = Animation::of(program, BISON, 0x43)?,
                Lands => {
                    place_at(&mut effect.y, FLOOR);
                    effect.animation = Animation::of(program, BISON, 0x15)?;
                }
                Waits => {
                    effect.row = 6;
                    let looks = by.character.animations(program, List::Common)?;
                    if let Some(Some(first)) = looks.get(0x31) {
                        extra.picture = Some(Frame::read(program, *first)?.sprite);
                    }
                }
                Floats => {
                    const HIM: u8 = 10;
                    const AHEAD: [i16; 2] = [0x80, 0x20];
                    (effect.of, effect.whose) = (None, Some(HIM));
                    effect.palette = Some(Paint::of(effect.side).and(4));
                    put(effect, by, AHEAD);
                    place_at(&mut effect.y, FLOOR + near(AHEAD[1]));
                    effect.turns[0] = !by.looks_right;
                    effect.animation = Animation::of(program, BISON, 0x42)?;
                    effect.is_seen = false;
                    return Ok(());
                }
                Cape | Torn => {
                    effect.row = 6;
                    // They have the graphics of somebody else.
                    (effect.of, effect.part) = (None, 0);
                    effect.palette = Some(Paint::of(effect.side).and(1));
                    let (away, picture) = if self == Cape {
                        ([6, 0], piece(program, 0x244)?)
                    } else {
                        ([0xE, 0xE], Animation::of(program, TORN, 3)?)
                    };
                    put(effect, by, away);
                    effect.animation = picture;
                }
            }
        }
        match self {
            Follows(_) => {}
            Falls | Lands => {
                // Until his part of coming in says so.
                let last = if self == Falls { 4 } else { 8 };
                if !matches!(by.action, Action::Intro { part } if part < last) {
                    extra.end(effect);
                    return Ok(());
                }
                effect.animation.step(program)?;
            }
            Glows(is_on) => {
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
                effect.palette = Some(Paint::of(effect.side).and((!is_on).into()));
                extra.what = What::Boss(Glows(!is_on));
                effect.animation.step(program)?;
            }
            Waits | Cape | Torn | Floats if is_new => {}
            Waits => {
                if by.animation.frame.mark & 1 != 0 {
                    extra.end(effect);
                    return Ok(());
                }
            }
            Floats => return step_floats(extra, effect, world),
            Cape => return step_cape(extra, effect, world),
            Torn => return step_torn(extra, effect, world),
        }
        effect.see(world.around.view);
        Ok(())
    }
}

fn step_floats(extra: &mut Extra, effect: &mut Effect, world: &World<'_>) -> Result<(), DataError> {
    /// How fast he goes up and down.
    const SPEEDS: u32 = Memory::encrypted(0xA_3D7C);
    const TIMES: i16 = 0x20;
    let program = world.program;
    match extra.part {
        0 => {
            effect.animation.step(program)?;
            if effect.animation.mark[1] != 0 {
                extra.next();
                effect.palette = Some(Paint::of(effect.side).and(3));
            }
            return Ok(());
        }
        1 if effect.animation.is_over() => {
            extra.next();
            extra.count = 1;
            extra.floor = 0;
        }
        1 => {}
        _ => {
            if extra.has_counted() {
                extra.count = 1;
                extra.floor = (extra.floor + 1) % i32::from(TIMES);
                effect.y += long(program, SPEEDS + 4 * extra.floor as u32)? as i32;
            }
        }
    }
    effect.animation.step(program)?;
    Ok(())
}

/// One of the pictures of the cape, by its place in the list.
fn piece(program: &Memory, at: u32) -> Result<Animation, DataError> {
    Animation::at(program, CAPE + at + u32::from(word(program, CAPE)?))
}

/// So far ahead of who wears it, and up.
fn put(effect: &mut Effect, by: &Player, [ahead, up]: [i16; 2]) {
    let ahead = if effect.turns[0] { ahead } else { -ahead };
    place_at(&mut effect.x, near(by.column() + ahead));
    place_at(&mut effect.y, near(by.row() + up));
}

fn step_cape(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &mut World<'_>,
) -> Result<(), DataError> {
    let program = world.program;
    let by = world.owner(effect);
    let is_marked = by.animation.frame.mark & 1 != 0;
    match extra.part {
        0 if is_marked => {
            extra.next();
            put(effect, by, [-0x19, -3]);
            effect.animation = piece(program, 0xA0)?;
            let torn = super::extra(What::Boss(Torn), by);
            world.more.push(torn);
        }
        1 if !is_marked => {
            extra.next();
            put(effect, by, [-0x44, 0x38]);
            extra.speed = [if effect.turns[0] { -8 << 16 } else { 8 << 16 }, 2 << 16];
            extra.faster = [0, -0x4000];
            extra.floor = FLOOR;
            effect.animation = piece(program, 0xC8)?;
        }
        2 => {
            extra.go(effect);
            extra.ends = extra.speed[1] < 0 && effect.y >> 16 <= extra.floor >> 16;
            effect.is_seen = world.is_turn(effect);
        }
        _ => {}
    }
    if effect.is_seen {
        effect.see(world.around.view);
    }
    Ok(())
}

/// It starts as a piece, and then both halves go away.
fn step_torn(extra: &mut Extra, effect: &mut Effect, world: &World<'_>) -> Result<(), DataError> {
    if extra.part == 0 {
        if world.owner(effect).animation.frame.mark != 0 {
            effect.see(world.around.view);
            return Ok(());
        }
        extra.next();
        const PLACES: [[i32; 2]; 2] = [[0x4_0000, 0x34_0000], [0x11_0000, 0x4D_0000]];
        const SPEEDS: [[i32; 2]; 2] = [[0x340, 0x500], [0x2C0, 0x400]];
        const FALLS: i32 = -0xA0 << 8;
        let sign = if effect.turns[0] { 1 } else { -1 };
        for ((half, [x, y]), speed) in extra.halves.iter_mut().zip(PLACES).zip(SPEEDS) {
            *half = Half {
                at: [effect.x + sign * x, effect.y + y],
                speed: [sign * (speed[0] << 8), speed[1] << 8],
                faster: [0, FALLS],
                ..Half::default()
            };
        }
    }
    effect.animation.step(world.program)?;
    for half in &mut extra.halves {
        if !half.is_gone {
            half.go();
            half.is_gone = half.at[1] >> 16 <= FLOOR >> 16;
        }
    }
    let half = &extra.halves[usize::from(world.is_turn(effect))];
    [effect.x, effect.y] = half.at;
    effect.is_seen = !half.is_gone;
    if effect.is_seen {
        effect.see(world.around.view);
    }
    extra.ends = extra.halves.iter().all(|one| one.is_gone);
    Ok(())
}
