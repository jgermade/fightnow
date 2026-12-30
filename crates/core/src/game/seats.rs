//! Who sits at each side of the machine. In the place of who does not play, the machine asks for somebody (`0x6EEA`),
//! or counts the seconds that who has lost against another player has to come back.

use crate::{
    DataError,
    fight::input,
    hud::Board,
    ranking::{Naming, Ranking},
    rom::Program,
};

/// The texts of each case, as entries of the large ones. The next one is that of the second player.
const PUSH_START: u32 = 4;
const GAME_OVER: u32 = 8;
const CONTINUE: u32 = 0xC;
/// Frames that the first one is seen, and as many without it.
const BLINK: u8 = 16;
/// Seconds to come back, the frames of each one, and from which one on a button makes them shorter.
const SECONDS: u8 = 9;
const SECOND: u8 = 0x50;
const CAN_HURRY: u8 = 7;
const OVER_WAIT: u8 = 0x80;
/// Where the digit is: its place of the list, its position and its tile.
const DIGITS: [(usize, (u16, u16)); 2] = [(6, (0x68, 0xF0)), (13, (0x168, 0xF0))];
const DIGIT: u16 = 0x8100;
const SUPER_DIGIT: u16 = 0x8080;
/// Places of the list that each side has for these texts.
const PLACES: usize = 7;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Seat {
    Playing,
    /// Anybody can come. With the frames of the text.
    Free(u8),
    /// Seconds and frames that are left to come back.
    Leaving(u8, u8),
    /// Somebody with one of the best scores.
    Writing(Naming),
    Over(u8),
}

impl Seat {
    /// Who has just lost against another player. The original starts a bit before, while the fight fades.
    pub const LOSER: Self = Self::Leaving(SECONDS, SECOND / 2);

    pub fn is_playing(self) -> bool {
        self == Self::Playing
    }

    pub fn is_writing(self) -> bool {
        matches!(self, Self::Writing(_))
    }

    /// There is no more time to go on, with this score and that of the other player.
    pub fn leaving(ranking: &Ranking, [score, other]: [u32; 2]) -> Self {
        if ranking.is_open(score, other) {
            Self::Writing(Naming::START)
        } else {
            Self::Over(OVER_WAIT)
        }
    }

    /// One more frame, with the buttons that are held and those that have just been pressed. If there is a table of the
    /// best scores, who leaves can write their name.
    pub fn step(
        &mut self,
        [held, pressed]: [u16; 2],
        ranking: Option<&mut Ranking>,
        scores: [u32; 2],
    ) {
        *self = match *self {
            Self::Writing(mut naming) => {
                let is_done = ranking.is_none_or(|ranking| naming.step(ranking, held, scores));
                if is_done { Self::Over(OVER_WAIT) } else { Self::Writing(naming) }
            }
            Self::Playing => Self::Playing,
            Self::Free(frames) => Self::Free((frames + 1) % (2 * BLINK)),
            Self::Leaving(seconds, frames) => {
                let hurries = seconds < CAN_HURRY && pressed & input::ATTACKS != 0;
                match (seconds, if hurries { 1 } else { frames }) {
                    (0, ..=1) => ranking
                        .map_or(Self::Over(OVER_WAIT), |ranking| Self::leaving(ranking, scores)),
                    (_, ..=1) => Self::Leaving(seconds - 1, SECOND),
                    (_, frames) => Self::Leaving(seconds, frames - 1),
                }
            }
            Self::Over(1) => Self::Free(0),
            Self::Over(frames) => Self::Over(frames - 1),
        };
    }

    /// Somebody is coming, and nothing is written.
    pub fn hide(player: usize, board: &mut Board) {
        board.clear(PLACES * player..PLACES * (player + 1));
    }

    /// Writes its text, in the place of the points of a player.
    pub fn write(
        self,
        program: &Program,
        player: usize,
        board: &mut Board,
    ) -> Result<(), DataError> {
        let text = match self {
            Self::Playing => return Ok(()),
            Self::Writing(naming) => {
                Self::hide(player, board);
                return naming.write(program, player, board);
            }
            Self::Free(..BLINK) => Some(PUSH_START),
            Self::Free(_) => None,
            Self::Leaving(..) => Some(CONTINUE),
            Self::Over(_) => Some(GAME_OVER),
        };
        Self::hide(player, board);
        if let Some(text) = text {
            board.large_text(program, text + player as u32)?;
        }
        if let Self::Leaving(seconds, _) = self {
            let (place, at) = DIGITS[player];
            let digit = if program.is_super() { SUPER_DIGIT } else { DIGIT };
            board.put(place, at, digit + u16::from(seconds), 0);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_loses_has_ten_seconds_to_come_back() {
        let mut seat = Seat::LOSER;
        let mut frames = 0;
        while matches!(seat, Seat::Leaving(..)) {
            seat.step([0; 2], None, [0; 2]);
            frames += 1;
        }
        assert_eq!((seat, frames), (Seat::Over(OVER_WAIT), 760));
        (0..OVER_WAIT).for_each(|_| seat.step([0; 2], None, [0; 2]));
        assert_eq!(seat, Seat::Free(0));
        (0..2 * BLINK).for_each(|_| seat.step([0; 2], None, [0; 2]));
        assert_eq!(seat, Seat::Free(0));
    }

    #[test]
    fn a_button_makes_the_last_seconds_shorter() {
        for (seconds, expected) in [(7, Seat::Leaving(7, 29)), (6, Seat::Leaving(5, SECOND))] {
            let mut seat = Seat::Leaving(seconds, 30);
            seat.step([input::HIGH_PUNCH; 2], None, [0; 2]);
            assert_eq!(seat, expected);
        }
    }
}
