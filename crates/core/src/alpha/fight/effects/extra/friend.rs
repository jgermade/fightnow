//! Who is with *Dhalsim* in his own stage, and looks at the fight (`0xA57F6`).

use super::{Effect, Extra, What, World, extra, karin, near};
use crate::{
    DataError,
    alpha::{
        fight::{Player, hurt::End, player::Action},
        scene::Paint,
        stage::Animation,
    },
};

/// What they do.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Looks {
    /// They look at him.
    At,
    /// It is the other one who is hit, or him.
    Hit { is_him: bool, has_started: bool },
    /// The round has ended.
    Ends { has_started: bool },
}

/// He fights in his stage.
pub(in crate::alpha::fight) fn looks_at(by: &Player) -> Effect {
    extra(What::Friend(Looks::At), by)
}

/// Hit or held. Who guards is not.
fn suffers(player: &Player) -> bool {
    match player.action {
        Action::Hurt(_) => !matches!(player.harm.end, End::Guarding | End::GuardingInAir),
        Action::Held { .. } => true,
        _ => false,
    }
}

impl Looks {
    pub(super) fn step(
        self,
        extra: &mut Extra,
        effect: &mut Effect,
        world: &mut World<'_>,
        is_new: bool,
    ) -> Result<(), DataError> {
        const LIST: u32 = 0x21_2EF6;
        let program = world.program;
        if world.around.is_still {
            extra.end(effect);
            return Ok(());
        }
        let around = world.around;
        let by = &around.players[usize::from(effect.side)];
        let other = &around.players[usize::from(1 - effect.side)];
        if is_new {
            const BEHIND: i16 = 0x30;
            const ABOVE: i16 = 6;
            effect.row = 6;
            effect.of = Some(effect.side);
            effect.palette = Some(Paint::of(effect.side));
            effect.turns = [false; 2];
            effect.x = near(by.column() + if by.looks_right { BEHIND } else { -BEHIND });
            effect.y = near(by.row() + ABOVE);
            effect.animation = Animation::of(program, LIST, 0)?;
            world.more.push(karin::shadow(effect.place, by));
            effect.see(around.view);
            return Ok(());
        }
        if around.is_frozen {
            effect.see(around.view);
            return Ok(());
        }
        let is_over = effect.animation.is_over();
        let has_ended = by.ending.is_near();
        let hits = [suffers(other) || matches!(other.action, Action::Hurt(_)), suffers(by)];
        let mut next = None;
        match self {
            Self::At => {
                if has_ended {
                    next = Some(Self::Ends { has_started: false });
                } else if let Some(which) = hits.iter().position(|is_hit| *is_hit) {
                    next = Some(Self::Hit { is_him: which == 1, has_started: false });
                } else {
                    let show = u8::from(by.column() < (effect.x >> 16) as i16);
                    if effect.show != show {
                        effect.show = show;
                        effect.animation = Animation::of(program, LIST, show)?;
                    }
                    // Not in the first step.
                    if extra.part == 0 {
                        extra.next();
                    } else {
                        effect.animation.step(program)?;
                    }
                }
            }
            Self::Hit { is_him, has_started: false } => {
                if extra.has_counted() {
                    extra.what = What::Friend(Self::Hit { is_him, has_started: true });
                    effect.animation = Animation::of(program, LIST, 2 + u8::from(is_him))?;
                } else {
                    effect.animation.step(program)?;
                }
            }
            Self::Hit { is_him, has_started: true } => {
                if is_over {
                    next = Some(Self::At);
                } else if has_ended {
                    next = Some(Self::Ends { has_started: false });
                } else if hits[usize::from(!is_him)] && !hits[usize::from(is_him)] {
                    next = Some(Self::Hit { is_him: !is_him, has_started: false });
                } else {
                    effect.animation.step(program)?;
                }
            }
            Self::Ends { has_started: false } if !by.ending.is_slow => {
                const CHEERS: u8 = 0x1F;
                extra.what = What::Friend(Self::Ends { has_started: true });
                let has_won = by.ending.has_won && !by.ending.is_draw;
                if has_won && let Some(sound) = by.character.voice(program, CHEERS)? {
                    world.say(effect, sound);
                }
                let show = if has_won { 4 } else { 5 };
                effect.animation = Animation::of(program, LIST, show)?;
            }
            Self::Ends { .. } => {
                effect.animation.step(program)?;
            }
        }
        if let Some(next) = next {
            extra.what = What::Friend(next);
            extra.part = 0;
            if !matches!(next, Self::Ends { .. }) {
                extra.count = i16::from(world.random.roll() & 0x3C);
            }
        }
        effect.see(around.view);
        Ok(())
    }
}
