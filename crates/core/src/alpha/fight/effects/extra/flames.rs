//! The flames and sparks around who burns or gets a shock (`0x838C2`).

use super::super::place_at;
use super::{Effect, Extra, What, World, extra, near};
use crate::{
    DataError,
    alpha::{
        character::{byte, long, word},
        fight::Player,
        stage::Animation,
    },
    rom::Memory,
};

/// What it is because of, which is also how it is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::alpha::fight) enum Cause {
    Fire = 0,
    Shock = 2,
    /// They are thrown up with one.
    Launch = 4,
    /// In a pose of *Rolento*.
    Wire = 6,
}

/// Which one of them it is, as the places in its list go, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Flame(u8, Cause);

/// All those of somebody.
pub(in crate::alpha::fight) fn flames(of: &Player, cause: Cause) -> alloc::vec::Vec<Effect> {
    let last = if cause == Cause::Launch { 8 } else { 4 };
    (0..=last).step_by(4).map(move |which| extra(What::Flame(Flame(which, cause)), of)).collect()
}

impl Flame {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let Self(which, cause) = self;
        let by = world.owner(effect);
        let show = |index: u8| Animation::of(program, super::super::ANIMATIONS, index);
        if is_new {
            effect.row = 2;
        }
        if cause == Cause::Launch {
            /// Those of each character.
            const SHOWS: u32 = Memory::encrypted(0x8_39AC);
            const PLACES: u32 = 0xD_F792;
            if !by.harm.is_burning {
                extra.end(effect);
                return Ok(());
            }
            if is_new {
                let first = byte(program, SHOWS + u32::from(by.character.index))?;
                effect.animation = show(first + which / 4)?;
            } else {
                effect.animation.step(program)?;
            }
            return put(effect, by, program, PLACES, (1, which));
        }
        let kind = cause as u8;
        if is_new {
            /// The first one of each three.
            const FIRST: u8 = 0x30;
            let luck = world.random.roll() & 0xF;
            let luck = if luck == 0xF { 0 } else { luck % 3 };
            // Those of the wire are the ones of the fire.
            let kind = if cause == Cause::Wire { 0 } else { 2 * kind };
            effect.animation = show(FIRST + kind + luck)?;
        } else if extra.part == 0 {
            let has_ended = if cause == Cause::Wire { !by.is_in_air } else { !by.harm.is_burning };
            if has_ended {
                const LAST: u8 = 0x33;
                extra.next();
                let kind = if cause == Cause::Wire { 0 } else { 2 * kind };
                effect.animation = show(LAST + kind)?;
            }
        } else {
            if effect.animation.is_over() {
                extra.ends = true;
            } else {
                effect.animation.step(program)?;
            }
            return Ok(());
        }
        const PLACES: u32 = 0xD_F712;
        let is_odd = world.around.view.pictures & 1 != 0;
        let by = world.owner(effect);
        put(effect, by, program, PLACES, (0x1F, which + if is_odd { 8 } else { 0 }))?;
        effect.turns[0] = !by.looks_right;
        if !is_new {
            effect.animation.step(program)?;
        }
        Ok(())
    }
}

/// On the part of the body that the frame says, in the list of the character.
fn put(
    effect: &mut Effect,
    by: &Player,
    program: &Memory,
    places: u32,
    (parts, which): (u8, u8),
) -> Result<(), DataError> {
    const PART: u32 = 0x11;
    let part = byte(program, by.animation.frame.address + PART)? & parts;
    let list = long(program, places + 4 * u32::from(by.character.index))?;
    let at = list + 0x10 * u32::from(part) + u32::from(which);
    let [x, y] = [word(program, at)? as i16, word(program, at + 2)? as i16];
    place_at(&mut effect.x, near(by.column() + if by.looks_right { -x } else { x }));
    place_at(&mut effect.y, near(by.row() + y));
    effect.turns = [by.looks_right, false];
    Ok(())
}
