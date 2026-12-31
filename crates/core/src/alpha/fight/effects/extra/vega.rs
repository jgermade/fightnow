//! What *Vega* does with his mask when he taunts, or in one of his poses (`0x939A6`).

use super::{Effect, Extra, What, World, extra};
use crate::{
    DataError,
    alpha::{
        fight::{Player, player::Action},
        scene::Paint,
        stage::Animation,
    },
};

pub(in crate::alpha::fight) fn unmasks(by: &Player) -> Effect {
    extra(What::Unmasks, by)
}

pub(super) fn step(
    extra: &mut Extra,
    effect: &mut Effect,
    world: &World<'_>,
    is_new: bool,
) -> Result<(), DataError> {
    const LIST: u32 = 0x28_2F36;
    const FIRST: u8 = 2;
    let by = world.owner(effect);
    let mut show = FIRST;
    if is_new {
        effect.of = Some(effect.side);
        effect.palette = Some(Paint::of(effect.side));
        effect.row = 0;
        effect.turns = [by.looks_right, false];
        [effect.x, effect.y] = [by.x, by.y];
    } else if matches!(by.action, Action::Special { .. } | Action::End(_)) {
        show += by.animation.frame.mark;
    } else {
        extra.vanishes = true;
        return Ok(());
    }
    effect.animation = Animation::of(world.program, LIST, show)?;
    effect.see(world.around.view);
    Ok(())
}
