//! Any of the games, for those who show them and give them the inputs.

use crate::{
    DataError,
    alpha::{self, AlphaSet},
    game::{self, View},
    rom::{Kind, RomError, RomSet},
    smooth::{Look, Smoother},
    sound::Format,
    training::{Options, Order},
};
use alloc::{boxed::Box, vec::Vec};

/// The ROM set of a game.
pub enum AnySet {
    /// *Street Fighter II*, or what came from it.
    Street(Box<RomSet>),
    /// *Street Fighter Alpha 3*.
    Alpha(Box<AlphaSet>),
}

impl AnySet {
    /// Reads a set from the bytes of a zip file. The keys are those that could be missing in it.
    pub fn from_zip(data: &[u8], keys: &[Vec<u8>]) -> Result<Self, RomError> {
        match RomSet::from_zip_with(data, keys) {
            Ok(set) => Ok(Self::Street(Box::new(set))),
            Err(RomError::Another(Kind::Alpha(_))) => {
                Ok(Self::Alpha(Box::new(AlphaSet::from_zip_with(data, keys)?)))
            }
            Err(error) => Err(error),
        }
    }

    /// Corrects the known mistakes of the original, as a mod does with its changes. `MODS.md` says which ones they are.
    pub fn fix_bugs(&mut self) {
        match self {
            Self::Street(set) => set.program.fix(),
            Self::Alpha(set) => set.program.fix(),
        }
    }

    /// Which one it is.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Street(set) => Kind::Street(set.program.variant()),
            Self::Alpha(set) => Kind::Alpha(set.version),
        }
    }
}

/// What is chosen to play.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnyMatch {
    /// In *Street Fighter II*, or what came from it.
    Street(game::Match),
    /// In *Street Fighter Alpha 3*.
    Alpha(alpha::game::Match),
}

/// A game that goes on.
pub enum AnyGame {
    /// *Street Fighter II*, or what came from it.
    Street(Box<game::Game>),
    /// *Street Fighter Alpha 3*.
    Alpha(Box<alpha::game::Game>),
}

impl AnyGame {
    /// Starts a game, as was chosen, or as is usual if it was for another game. The random numbers depend on the `luck`.
    pub fn new(set: AnySet, playing: AnyMatch, luck: u16) -> Result<Self, DataError> {
        Ok(match set {
            AnySet::Street(set) => {
                let playing = match playing {
                    AnyMatch::Street(playing) => playing,
                    AnyMatch::Alpha(_) => game::Match::default(),
                };
                Self::Street(Box::new(game::Game::with_luck(*set, playing, luck)?))
            }
            AnySet::Alpha(set) => {
                let playing = match playing {
                    AnyMatch::Alpha(playing) => playing,
                    AnyMatch::Street(_) => alpha::game::Match::default(),
                };
                Self::Alpha(Box::new(alpha::game::Game::new(*set, playing, luck)?))
            }
        })
    }

    /// Which one it is.
    pub fn kind(&self) -> Kind {
        match self {
            Self::Street(game) => Kind::Street(game.variant()),
            Self::Alpha(game) => Kind::Alpha(game.version()),
        }
    }

    /// What was chosen.
    pub fn playing(&self) -> AnyMatch {
        match self {
            Self::Street(game) => AnyMatch::Street(game.playing()),
            Self::Alpha(game) => AnyMatch::Alpha(game.playing()),
        }
    }

    /// Starts again with another match. One of another game does nothing.
    pub fn set_match(&mut self, playing: AnyMatch) -> Result<(), DataError> {
        match (self, playing) {
            (Self::Street(game), AnyMatch::Street(playing)) => game.set_match(playing),
            (Self::Alpha(game), AnyMatch::Alpha(playing)) => game.set_match(playing),
            _ => Ok(()),
        }
    }

    /// Lets the players go as far as a wide view shows, or only as far as in the original. What there is in a wide view changes
    /// how the game is played, so it is for who asks for it.
    pub fn widen_walls(&mut self, are_wide: bool) {
        match self {
            Self::Street(game) => game.widen_walls(are_wide),
            Self::Alpha(game) => game.widen_walls(are_wide),
        }
    }

    /// Trains against somebody who does what is asked, or not any more. It is only for fights between two: the game of the
    /// arcade and that of all the opponents go on as they are. It can change while the fight goes on.
    pub fn set_training(&mut self, options: Option<Options>) {
        match self {
            Self::Street(game) => game.set_training(options),
            Self::Alpha(game) => game.set_training(options),
        }
    }

    /// Asks for something of the training, if there is one.
    pub fn train(&mut self, order: Order) {
        match self {
            Self::Street(game) => game.train(order),
            Self::Alpha(game) => game.train(order),
        }
    }

    /// Goes on for a picture. The inputs are those of [`crate::fight::input`], with the second player over the first one.
    pub fn step(&mut self, inputs: u32) -> Result<(), DataError> {
        match self {
            Self::Street(game) => game.step(inputs),
            Self::Alpha(game) => game.step(inputs),
        }
    }

    /// Draws the picture as RGBA, with its edges smoothed. It has the size of the view, as many times as the
    /// [scale](Smoothing::scale) to each side.
    pub fn draw_smooth(
        &self,
        view: View,
        look: impl Into<Look>,
        smoother: &mut Smoother,
        picture: &mut [u8],
    ) -> Result<(), DataError> {
        match self {
            Self::Street(game) => game.draw_smooth(view, look, smoother, picture),
            Self::Alpha(game) => game.draw_smooth(view, look, smoother, picture),
        }
    }

    /// How the samples of [`take_samples`](Self::take_samples) are.
    pub fn sound_format(&self) -> Format {
        match self {
            Self::Street(game) => game.sound_format(),
            Self::Alpha(game) => game.sound_format(),
        }
    }

    /// The sound since the last call.
    pub fn take_samples(&mut self) -> Vec<i16> {
        match self {
            Self::Street(game) => game.take_samples(),
            Self::Alpha(game) => game.take_samples(),
        }
    }

    /// How many opponents have been left behind, and how many there are, while somebody plays against them.
    pub fn opponents(&self) -> Option<(usize, usize)> {
        match self {
            Self::Street(game) => game.ladder().map(|ladder| (ladder.beaten(), ladder.length())),
            Self::Alpha(game) => game.ladder().map(|ladder| (ladder.beaten(), ladder.length())),
        }
    }

    /// It waits for somebody to press [`START`](crate::fight::input::START).
    pub fn waits_for_start(&self) -> bool {
        match self {
            Self::Street(game) => game.waits_for_start(),
            Self::Alpha(game) => game.waits_for_start(),
        }
    }

    /// This player does not play, and can come to fight with [`START`](crate::fight::input::START).
    pub fn is_invited(&self, player: usize) -> bool {
        match self {
            Self::Street(game) => game.is_invited(player),
            Self::Alpha(game) => game.is_invited(player),
        }
    }

    /// Checksum of the pictures and the sound of a fixed sequence of inputs, to compare the web build with the native
    /// one.
    pub fn self_check(&mut self) -> Result<u32, DataError> {
        match self {
            Self::Street(game) => game.self_check(),
            Self::Alpha(game) => game.self_check(),
        }
    }
}
