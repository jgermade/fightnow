//! What *Balrog* runs through when he comes in, and the dust that he raises (`0x94C78`).

use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player},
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
            if self != Dust {
                effect.turns = [by.looks_right, false];
                effect.of = Some(effect.side);
                effect.palette = Some(Paint::of(effect.side));
                effect.y = near(by.row());
            }
            match self {
                Bag => {
                    effect.x = world.view() + MIDDLE + ahead(by, 8);
                    effect.animation = Animation::of(program, ANIMATIONS, 2)?;
                }
                Chain => {
                    effect.x = world.view() + MIDDLE - ahead(by, 0x40);
                    effect.animation = Animation::of(program, ANIMATIONS, 3)?;
                }
                Dust => {
                    const SHOW: u8 = 0x15;
                    effect.row = 2;
                    effect.turns = [false; 2];
                    effect.x = near(by.column()) - ahead(by, 0x30);
                    effect.y = FLOOR;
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
