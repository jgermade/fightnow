//! What *Balrog* runs through when he comes in, and the dust that he raises (`0x94C78`).

use super::super::place_at;
use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        fight::{Action, FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};

const ANIMATIONS: u32 = 0x23_CD80;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Balrog {
    /// What he hits, which flies away.
    Bag,
    /// What it hung from.
    Chain,
    Dust,
    /// The fists of his last super combo.
    Fist {
        is_second: bool,
    },
    /// What goes behind him in it.
    Wave,
}
use Balrog::*;

/// What is in his way (`0x59990`).
pub(in crate::alpha::fight) fn bag(by: &Player) -> [Effect; 2] {
    [Bag, Chain].map(|one| extra(What::Balrog(one), by))
}

/// What he raises while he runs (`0x5AC38`).
pub(in crate::alpha::fight) fn raised(by: &Player) -> [Effect; 1] {
    [extra(What::Balrog(Dust), by)]
}

/// They are there from when he starts his last super combo (`0x5A8F0`).
pub(in crate::alpha::fight) fn fists(by: &Player) -> [Effect; 2] {
    [false, true].map(|is_second| extra(What::Balrog(Fist { is_second }), by))
}

pub(in crate::alpha::fight) fn wave(by: &Player) -> Effect {
    extra(What::Balrog(Wave), by)
}

/// He is still in it.
fn goes_on(by: &Player) -> bool {
    matches!(by.action, Action::Special { special, .. } if special.is_super)
}

impl Balrog {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const MIDDLE: i32 = 0xC0 << 16;
        let program = world.program;
        let by = world.owner(effect);
        let ahead = |by: &Player, size: i32| by.ahead(size << 16);
        if is_new {
            effect.is_seen = false;
            effect.row = 4;
            if matches!(self, Bag | Chain) {
                effect.turns = [by.looks_right, false];
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                place_at(&mut effect.y, near(by.row()));
            }
            match self {
                Bag => {
                    place_at(&mut effect.x, world.view() + MIDDLE + ahead(by, 8));
                    effect.animation = Animation::of(program, ANIMATIONS, 2)?;
                }
                Chain => {
                    place_at(&mut effect.x, world.view() + MIDDLE - ahead(by, 0x40));
                    effect.animation = Animation::of(program, ANIMATIONS, 3)?;
                }
                Fist { is_second } => {
                    effect.row = 2;
                    effect.turns = [false; 2];
                    let show = 0x48 + u8::from(is_second);
                    effect.animation = Animation::of(program, super::super::ANIMATIONS, show)?;
                }
                Wave => {
                    effect.row = 0;
                    effect.animation = Animation::of(program, super::super::ANIMATIONS, 0xF)?;
                }
                Dust => {
                    const SHOW: u8 = 0x15;
                    effect.row = 2;
                    effect.turns = [false; 2];
                    place_at(&mut effect.x, near(by.column()) - ahead(by, 0x30));
                    place_at(&mut effect.y, FLOOR);
                    extra.faster = [0, 0x3000];
                    effect.animation = Animation::of(program, super::super::ANIMATIONS, SHOW)?;
                }
            }
            return Ok(());
        }
        let is_hit = (by.animation.frame.mark as i8) < 0;
        let away = by.column().wrapping_sub((effect.x >> 16) as i16);
        match (self, extra.part) {
            (Bag, 0) => {
                if is_hit && away.wrapping_add(0xB0) as u16 <= 0x160 {
                    extra.next();
                }
                effect.is_seen = false;
                return Ok(());
            }
            (Bag, 1) => {
                extra.next();
                extra.speed = [if effect.turns[0] { 0xC << 16 } else { -0xC << 16 }, 0];
            }
            (Bag, _) => {
                extra.go(effect);
                let column = ((effect.x - world.view()) >> 16) as i16;
                if column.wrapping_add(0x40) as u16 > 0x200 {
                    extra.end(effect);
                    return Ok(());
                }
            }
            (Chain, 0) => {
                if !(is_hit && away.wrapping_add(0x70) as u16 <= 0xE0) {
                    return Ok(());
                }
                extra.next();
            }
            (Chain, 1) => {
                if effect.animation.is_over() {
                    extra.next();
                    extra.count = 0x20;
                }
            }
            (Chain, _) => {
                if extra.has_counted() {
                    extra.end(effect);
                } else {
                    effect.is_seen = world.is_turn(effect);
                }
                return Ok(());
            }
            (Fist { .. }, _) => {
                let frame = &by.animation.frame;
                if extra.part == 0 {
                    if frame.stride == 0 {
                        return Ok(());
                    }
                    extra.next();
                    extra.count = 0x3C;
                }
                if frame.stride < 0 || !goes_on(by) || extra.has_counted() {
                    extra.end(effect);
                    return Ok(());
                }
                effect.animation.step(program)?;
                let [turn, mark] = effect.animation.mark;
                /// Behind and up, for each mark of its own animation (`0x9512C`).
                const PLACES: [[i16; 2]; 5] =
                    [[-0x70, 0x37], [-0x67, 0x56], [-0x51, 0x38], [-0x3F, 0x4C], [-0x24, 0x3F]];
                let [x, y] = PLACES[usize::from(mark / 4).min(PLACES.len() - 1)];
                effect.is_seen = true;
                effect.turns[0] = (turn & 1 != 0) != by.looks_right;
                place_at(&mut effect.x, near(by.column() + if by.looks_right { -x } else { x }));
                place_at(&mut effect.y, near(by.row() + y));
                return Ok(());
            }
            (Wave, _) => {
                if by.motion.x < 0 || !goes_on(by) {
                    extra.end(effect);
                    return Ok(());
                }
                place_at(&mut effect.x, near(by.column()) - ahead(by, 0x50));
                effect.is_seen = world.is_turn(effect);
            }
            (Dust, _) => {
                extra.go(effect);
                if effect.animation.is_over() {
                    extra.end(effect);
                    return Ok(());
                }
            }
        }
        effect.animation.step(program)?;
        if self == Bag {
            effect.see(world.around.view);
        }
        Ok(())
    }
}
