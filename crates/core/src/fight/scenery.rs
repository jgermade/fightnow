//! What the stages have that uses the random numbers of the fight, or its sounds, or the places of the
//! [effects](super::effects). It does nothing to the players, but without it the fight would not be the
//! same.
//!
//! In the original it goes with the effects, after them.

use super::{
    bath::{Bath, Droplet, Water},
    bats::Bats,
    effects::Effects,
    elephants::Elephants,
    ship::Ship,
    street::Street,
};
use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::Program,
    sound::orders::Asked,
    stage::{self, Animation},
};

/// Somebody drawn with the tiles of a layer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Performer {
    /// Where the drawing starts.
    pub position: (i16, i16),
    /// It is in the third layer, and not in the second one.
    pub far: bool,
    /// What it does. Nothing yet if there is no pose.
    pub animation: Animation,
    /// Where it leaves the first layer.
    pub sky_y: Option<i16>,
}

/// What the stage has to draw of all this.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shown<'a> {
    /// Those who move.
    pub performers: &'a [Performer],
    /// How far to the right the first props with a place at random are.
    pub shifts: &'a [i16],
    /// The ship. The one of the original goes up and down as much as the flags of its pose.
    pub ship: Option<&'a Pose>,
    /// The one of the bath.
    pub water: Option<&'a Water>,
    /// What falls.
    pub drops: &'a [Droplet],
    /// How high the camera was in the turn of the stage.
    pub camera_y: i16,
}

/// See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Scenery {
    Nothing,
    Elephants(Elephants),
    Street(Street),
    Ship(Ship),
    Bats(Bats),
    Bath(Bath),
}

impl Scenery {
    /// That of a stage.
    pub fn new(program: &Program, number: u32) -> Result<Self, DataError> {
        Ok(match number {
            stage::RYU => Self::Bats(Bats::New),
            stage::HONDA => Self::Bath(Bath::new(program, number)?),
            stage::DHALSIM => Self::Elephants(Elephants::new(program)?),
            stage::KEN => Self::Ship(Ship::default()),
            stage::CHUN_LI => Self::Street(Street::new()),
            _ => Self::Nothing,
        })
    }

    /// Advances one step. `cheering` says if somebody is in the pose of the winner.
    pub fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        match self {
            Self::Nothing => Ok(()),
            Self::Elephants(all) => all.step(program, cheering, (rng, effects, sounds)),
            Self::Street(street) => street.step(program, rng, effects),
            Self::Bats(bats) => {
                bats.step(rng, effects);
                Ok(())
            }
            Self::Bath(bath) => bath.step(program, rng, effects),
            Self::Ship(ship) => ship.step(program, rng),
        }
    }

    pub fn shown(&self) -> Shown<'_> {
        match self {
            Self::Nothing | Self::Bats(_) => Shown::default(),
            Self::Elephants(all) => Shown { performers: &all.performers, ..Shown::default() },
            Self::Street(street) => Shown { shifts: &street.shifts, ..Shown::default() },
            Self::Bath(bath) => {
                Shown { water: Some(&bath.water), drops: &bath.drops, ..Shown::default() }
            }
            Self::Ship(ship) => Shown { ship: ship.pose(), ..Shown::default() },
        }
    }
}
