//! Those who come to see *R. Mika* win, who carry something and may let it fall (`0x91032`, `0x912C4` and `0x9140A`).

use super::super::place_at;
use super::{Effect, Extra, What, World, change, extra, near};
use crate::{
    DataError,
    alpha::{
        fight::{FLOOR, Player},
        scene::Paint,
        stage::Animation,
    },
};
use alloc::vec::Vec;

const ANIMATIONS: u32 = 0x26_889C;

/// What they come for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Visit {
    /// She only goes past.
    Passes,
    /// She stops next to her.
    Stays,
    /// She goes past, and gives her something.
    Gives,
}

/// Each piece follows the same motion by itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Piece {
    /// Who comes.
    Friend,
    /// What goes with her.
    Behind,
    /// What she carries, until it falls.
    Carried,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mika {
    visit: Visit,
    piece: Piece,
    has_fallen: bool,
}

/// Those of one of her poses, if any: all of them or none (`0x64B06` and `0x64BB6`).
pub(in crate::alpha::fight) fn helpers(by: &Player, pose: u8) -> Vec<Effect> {
    let (visit, pieces): (_, &[Piece]) = match pose {
        0x25 => (Visit::Passes, &[Piece::Friend, Piece::Behind]),
        0x26 => (Visit::Stays, &[Piece::Friend, Piece::Behind]),
        0x27 => (Visit::Gives, &[Piece::Carried, Piece::Friend, Piece::Behind]),
        _ => (Visit::Passes, &[]),
    };
    let count = pieces.len() as u8;
    let all = pieces.iter().enumerate().map(|(at, piece)| {
        let mika = Mika { visit, piece: *piece, has_fallen: false };
        let mut effect = Effect { x: 0, y: FLOOR, ..extra(What::Mika(mika), by) };
        if at == 0 {
            change(&mut effect, |one| one.group = [count; 2]);
        }
        effect
    });
    all.collect()
}

impl Mika {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const COMES: u8 = 0x30;
        const FALLS: u8 = 0x3B;
        let program = world.program;
        let show = |index: u8| Animation::of(program, ANIMATIONS, index);
        if is_new {
            effect.is_seen = false;
            effect.row = 6;
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            extra.floor = FLOOR;
            effect.animation = show(COMES)?;
            return Ok(());
        }
        if self.has_fallen {
            return self.fall(extra, effect, world);
        }
        // What is behind her is only told where she is after it has been seen.
        effect.see(world.around.view);
        let was_seen = effect.is_seen;
        self.come(extra, effect, world)?;
        let [stride, mark] = effect.animation.mark;
        match self.piece {
            Piece::Friend => {}
            Piece::Behind => {
                effect.is_seen = was_seen;
                extra.picture = Some(show(0x37 + mark)?.content(program)?);
                return Ok(());
            }
            Piece::Carried if stride != 0 => {
                let by = world.owner(effect);
                extra.what = What::Mika(Self { has_fallen: true, ..self });
                extra.picture = None;
                extra.part = 0;
                extra.speed = [0; 2];
                extra.faster = [0, -0x8000];
                place_at(&mut effect.x, near(by.column()));
                effect.y += 0x10 << 16;
                effect.turns = [by.looks_right, false];
                effect.animation = show(FALLS)?;
            }
            Piece::Carried => {
                let index = if mark != 0 { 0x3A } else { 0x39 };
                extra.picture = Some(show(index)?.content(program)?);
            }
        }
        effect.see(world.around.view);
        Ok(())
    }

    /// How who comes does it.
    fn come(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        let program = world.program;
        let by = world.owner(effect);
        let show = |index: u8| Animation::of(program, ANIMATIONS, index);
        if extra.part == 0 {
            let (from, speed) = if by.looks_right { (0x240, -5) } else { (-0x60, 5) };
            extra.next();
            extra.count = 0x78;
            extra.speed = [speed << 16, 0];
            place_at(&mut effect.x, world.view() + (from << 16));
            effect.turns = [!by.looks_right, false];
            effect.animation = show(if self.visit == Visit::Gives { 0x3D } else { 0x30 })?;
            return Ok(());
        }
        if self.visit != Visit::Stays || extra.part == 1 {
            effect.x += extra.speed[0];
        }
        let away = ((effect.x >> 16) as i16).wrapping_sub(by.column());
        let is_near = |far: i16| away.wrapping_add(far) as u16 <= 2 * far as u16;
        let next = match (self.visit, extra.part) {
            (Visit::Passes, _) => {
                extra.count -= 1;
                extra.ends = extra.count == 0;
                None
            }
            (Visit::Stays, 1) if is_near(0x50) => Some(0x31),
            (Visit::Stays, 2) if effect.animation.is_over() => Some(0x33),
            (Visit::Gives, 1) if is_near(0x20) => Some(0x36),
            (Visit::Gives, 2) if effect.animation.is_over() => Some(0x30),
            _ => None,
        };
        if let Some(index) = next {
            extra.next();
            effect.animation = show(index)?;
        } else {
            effect.animation.step(program)?;
        }
        Ok(())
    }

    /// What she carried is now by itself.
    fn fall(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
    ) -> Result<(), DataError> {
        const LIES: u8 = 0x3C;
        let program = world.program;
        match extra.part {
            0 => {
                extra.go(effect);
                if effect.y >> 16 <= FLOOR >> 16 {
                    extra.next();
                    place_at(&mut effect.y, FLOOR);
                    effect.animation = Animation::of(program, ANIMATIONS, LIES)?;
                }
            }
            1 => {
                if effect.animation.is_over() {
                    extra.next();
                }
                effect.animation.step(program)?;
            }
            _ => {
                extra.ends = world.owner(effect).animation.frame.stride != 0;
                effect.animation.step(program)?;
            }
        }
        effect.see(world.around.view);
        Ok(())
    }
}
