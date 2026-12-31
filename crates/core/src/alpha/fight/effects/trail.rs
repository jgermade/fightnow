//! The images that somebody leaves behind during a super combo (`0x803C0`): how they were some steps before.

use super::{Around, Effect, Kind, Player};
use crate::alpha::{
    character::Style,
    fight::Action,
    scene::{PALETTES, Paint},
    stage::Animation,
};

/// One of the three images.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Image {
    /// Of whom it is, by side.
    who: u8,
    /// Steps that it waits at the start, and so how far behind them it is.
    wait: u8,
    /// Where it is in what they have done.
    at: Option<u8>,
    /// For how long it stays.
    until: Until,
}

/// What the images are for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Until {
    /// They do a super combo.
    Super,
    /// The other one holds them.
    Free,
    /// Their style V is active.
    Used,
    /// They run while they come in.
    Runs,
    /// *Akuma* slides.
    Slides,
}

/// What they have to be doing.
fn goes_on(player: &Player, until: Until) -> bool {
    match until {
        Until::Super => {
            matches!(player.action, Action::Special { special, .. } if special.is_super)
        }
        Until::Free => matches!(player.action, Action::Held { .. }),
        Until::Used => player.shadows.is_some(),
        Until::Runs => player.is_running_in(),
        Until::Slides => matches!(player.action, Action::Special { .. } | Action::Intro { .. }),
    }
}

/// The three images of a player, the last one first. For some they are close to each other.
pub(in crate::alpha::fight) fn trail(of: &Player, is_held: bool, is_close: bool) -> [Effect; 3] {
    const LATE: [[u8; 3]; 2] = [[8, 0x10, 0x18], [2, 4, 6]];
    /// Palettes after the first one of the player.
    const PALETTES: [u8; 3] = [3, 4, 4];
    const SODOM: u8 = 6;
    let has_less = of.character.index == SODOM && of.character.style == Style::X;
    let until = if is_held { Until::Free } else { Until::Super };
    [0, 1, 2].map(|index| {
        let image =
            Image { who: of.side, wait: LATE[usize::from(is_close)][index], at: None, until };
        let palette = if has_less { 3 } else { PALETTES[index] };
        image.of(of, palette).with_one_palette(of)
    })
}

/// The same while they come in (`0x83E72`).
pub(in crate::alpha::fight) fn run(of: &Player) -> [Effect; 3] {
    const LATE: [u8; 3] = [5, 0xA, 0xF];
    const PALETTES: [u8; 3] = [3, 4, 4];
    [0, 1, 2].map(|index| {
        let image = Image { who: of.side, wait: LATE[index], at: None, until: Until::Runs };
        image.of(of, PALETTES[index])
    })
}

/// Those of *Akuma* while he slides (`0x83DDA`).
pub(in crate::alpha::fight) fn slides(of: &Player) -> [Effect; 3] {
    const LATE: [u8; 3] = [5, 0xA, 0xF];
    const PALETTES: [u8; 3] = [0, 3, 4];
    [0, 1, 2].map(|index| {
        let image = Image { who: of.side, wait: LATE[index], at: None, until: Until::Slides };
        image.of(of, PALETTES[index])
    })
}

/// The two that go after them while style V is active, so many steps one after the other (`0x90266`).
pub(in crate::alpha::fight) fn shadows(of: &Player, steps: u8) -> [Effect; 2] {
    const PALETTE: u8 = 3;
    [steps, 2 * steps]
        .map(|wait| Image { who: of.side, wait, at: None, until: Until::Used }.of(of, PALETTE))
        .map(|image| image.with_one_palette(of))
}

impl Effect {
    /// Some have more palettes in their pictures, and their images are seen with only one (`0x805AC`).
    fn with_one_palette(self, of: &Player) -> Self {
        const PARTNERS: [u8; 2] = [30, 31];
        match self.palette {
            Some(Paint::Further(palette)) if PARTNERS.contains(&of.character.index) => {
                Self { palette: Some(Paint::Only(palette)), ..self }
            }
            _ => self,
        }
    }
}

impl Image {
    /// How many there are together.
    pub(super) fn count(self) -> usize {
        if self.until == Until::Used { 2 } else { 3 }
    }

    /// The palette is so many after the first one of the player.
    fn of(self, player: &Player, palette: u8) -> Effect {
        const ROW: u8 = 4;
        Effect {
            row: ROW,
            palette: Some(Paint::Further(palette + PALETTES * player.side)),
            of: Some(player.side),
            ..Effect::new(Kind::Trail(self), player)
        }
    }

    pub(super) fn step(mut self, effect: &mut Effect, around: &Around<'_>, starts: bool) -> bool {
        let who = usize::from(self.who);
        let trail = &around.trails[who];
        if effect.is_last {
            return false;
        }
        let player = &around.players[who];
        // These stay where they were while the other one does a super combo with them.
        if !starts && self.until == Until::Used && player.is_followed() {
            effect.is_seen = false;
            return true;
        }
        effect.is_seen = false;
        if !starts {
            if self.wait != 0 {
                self.wait -= 1;
                effect.is_seen = self.until == Until::Used && goes_on(player, self.until);
                effect.is_last = self.until == Until::Used && !effect.is_seen;
                effect.kind = Kind::Trail(self);
                return true;
            }
            effect.is_last = !goes_on(player, self.until);
            effect.is_seen = !player.is_unseen;
            if effect.is_last && matches!(self.until, Until::Used | Until::Slides) {
                effect.is_seen = false;
                return true;
            }
        }
        let at = trail.next(self.at);
        self.at = Some(at);
        effect.kind = Kind::Trail(self);
        let seen = trail.get(at);
        effect.animation = Animation { frame: seen.frame, ..effect.animation };
        effect.turns[0] = seen.looks_right;
        super::place_at(&mut effect.x, i32::from(seen.x) << 16);
        super::place_at(&mut effect.y, i32::from(seen.y) << 16);
        true
    }
}
