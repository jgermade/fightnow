//! The secret ways of playing: those that are chosen with some buttons and the one of the start (`0x8018`).

/// What changes for who has chosen it. The original only lets them do it when the machine has been on for many days (`$EE`);
/// here they always can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Secret {
    /// The fights are more like those of the first games: the blows cannot be stopped with a special move, they do not reach so far,
    /// and the guard and the head resist less (`$EB`).
    Classic,
    /// Their blows hurt more, but they also hurt them more, and they lose the fight with the first round (`$EC`).
    Mazi,
    /// Style X with less: there is no meter, and they cannot recover in the air, but their guard does not break (`$F0`).
    Saikyo,
    /// The computer plays as well as it can (`$F1`).
    Hardest,
    /// Everybody comes one after another, with only a round for each one and the health that is left (`$14B`).
    Survival,
}

const BUTTONS: u16 = 0x7700;

impl Secret {
    /// The one of the buttons that are held when the start button is pressed.
    pub(super) fn of(held: u16) -> Option<Self> {
        Some(match held & BUTTONS {
            0x0700 => Self::Survival,
            0x1100 => Self::Classic,
            0x2200 => Self::Mazi,
            0x4400 => Self::Saikyo,
            BUTTONS => Self::Hardest,
            _ => return None,
        })
    }

    /// Whether these ones, held with the start when the choice ends, go straight to the last fight (`0x1E54E`). There can be nothing else.
    pub(super) fn is_straight(held: u16) -> bool {
        held == 0xA500
    }

    /// Whether these buttons, held when somebody starts at the title, are for the way where two fight together against each opponent
    /// (`0x8F1E`). It counts for the whole game, and nobody has another one then.
    pub(super) fn is_together(held: u16) -> bool {
        held & BUTTONS == 0x7000
    }
}
