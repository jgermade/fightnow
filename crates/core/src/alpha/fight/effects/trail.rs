//! The images that somebody leaves behind during a super combo (`0x803C0`): how they were some steps before.

use super::{Around, Effect, Kind, Player};
use crate::alpha::{fight::Action, stage::Animation};

/// One of the three images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Image {
    /// Of whom it is, by side.
    who: u8,
    /// Steps that it waits at the start, and so how far behind them it is.
    wait: u8,
    /// Where it is in what they have done.
    at: Option<u8>,
    /// It stays while the other one holds them, and not while they do the super combo.
    is_held: bool,
}

/// What they have to be doing.
fn goes_on(player: &Player, is_held: bool) -> bool {
    match player.action {
        Action::Special { special, .. } => special.is_super && !is_held,
        Action::Held { .. } => is_held,
        _ => false,
    }
}

/// The three images of a player, the last one first. For some they are close to each other.
pub(in crate::alpha::fight) fn trail(of: &Player, is_held: bool, is_close: bool) -> [Effect; 3] {
    const LATE: [[u8; 3]; 2] = [[8, 0x10, 0x18], [2, 4, 6]];
    /// Palettes after the first one of the player.
    const PALETTES: [u8; 3] = [3, 4, 4];
    const ROW: u8 = 4;
    [0, 1, 2].map(|index| {
        let image =
            Image { who: of.side, wait: LATE[usize::from(is_close)][index], at: None, is_held };
        Effect {
            row: ROW,
            palette: Some(PALETTES[index] + super::super::super::scene::PALETTES * of.side),
            of: Some(of.side),
            ..Effect::new(Kind::Trail(image), of)
        }
    })
}

impl Image {
    pub(super) fn step(mut self, effect: &mut Effect, around: &Around<'_>, starts: bool) -> bool {
        let who = usize::from(self.who);
        let trail = &around.trails[who];
        if effect.is_last {
            return false;
        }
        effect.is_seen = false;
        if !starts {
            if self.wait != 0 {
                self.wait -= 1;
                effect.kind = Kind::Trail(self);
                return true;
            }
            effect.is_last = !goes_on(&around.players[who], self.is_held);
            effect.is_seen = !around.players[who].is_unseen;
        }
        let at = trail.next(self.at);
        self.at = Some(at);
        effect.kind = Kind::Trail(self);
        let seen = trail.get(at);
        effect.animation = Animation { frame: seen.frame, ..effect.animation };
        effect.turns[0] = seen.looks_right;
        effect.x = i32::from(seen.x) << 16;
        effect.y = i32::from(seen.y) << 16;
        true
    }
}
