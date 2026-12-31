//! What *Vega* has lost, while it falls and on the floor (`0x7FFBE` and `0x80186`). [`Worn`](crate::alpha::fight::Worn)
//! says where it is.

use super::{Effect, Extra, What, World, extra};
use crate::{
    DataError,
    alpha::{
        fight::Player,
        scene::{PALETTES, Paint},
        stage::Animation,
    },
};

/// His claw or his mask, by its place among them, and how it is seen now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Dropped {
    which: usize,
    show: u8,
}

pub(in crate::alpha::fight) fn dropped(by: &Player, which: usize) -> Effect {
    extra(What::Dropped(Dropped { which, show: 0 }), by)
}

impl Dropped {
    pub(super) fn is(&self, which: usize) -> bool {
        self.which == which
    }

    pub(super) fn step(
        mut self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0x2B_54F8;
        let loose = world.around.loose[usize::from(effect.side)][self.which];
        let Some(loose) = loose.filter(|one| one.is_there()) else {
            extra.end(effect);
            return Ok(());
        };
        [effect.x, effect.y] = [loose.x, loose.y];
        if is_new {
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::Further(PALETTES * effect.side));
            effect.turns = [loose.looks_right, false];
        }
        if is_new || loose.show != self.show {
            self.show = loose.show;
            effect.animation = Animation::of(world.program, LIST, self.show)?;
        }
        effect.animation.step(world.program)?;
        effect.see(world.around.view);
        extra.what = What::Dropped(self);
        Ok(())
    }
}
