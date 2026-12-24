//! What the stages have that uses the random numbers of the fight, or its sounds, or the places of the
//! [effects](super::effects). It does nothing to the players, but without it the fight would not be the
//! same.
//!
//! In the original it goes with the effects, after them.

use super::{
    bath::{Bath, Droplet, Water},
    bats::Bats,
    casino::{Casino, Walker},
    effects::Effects,
    elephants::Elephants,
    scenes::{Actor, Castle, Fireflies, Flyer, Lights, Lurker, Plaza, Scene, Seller},
    ship::Ship,
    street::{self, Street},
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
    /// Those who are among the other people of the stage.
    pub driven: &'a [Animation],
    /// Sprites that move.
    pub actors: &'a [Actor],
    /// How many times some colors of the second layer have gone around.
    pub colors_turn: Option<u8>,
    /// The palette of the sign of the casino, and which colors it has now.
    pub sprite_colors: Option<(u8, u8)>,
    /// How far to the right the first props with a place at random are.
    pub shifts: &'a [i16],
    /// The ship. The one of the original goes up and down as much as the flags of its pose.
    pub ship: Option<&'a Pose>,
    /// The one of the bath.
    pub water: Option<&'a Water>,
    /// What falls.
    pub drops: &'a [Droplet],
    /// Those who go from side to side.
    pub walkers: &'a [Walker],
    /// The lamps that are broken.
    pub broken: [bool; 2],
    /// Those that who waits for them has seen broken, which can be one step later.
    pub noticed: [bool; 2],
    /// How high the camera was in the turn of the stage.
    pub camera_y: i16,
    /// The car is a wreck, and the first layer shows what is left of it.
    pub wreck: bool,
    /// For the board of the barrels.
    pub broken_barrels: Option<BrokenBarrels>,
    /// The drums that are on the floor.
    pub drums: [Option<DrumPose>; 3],
}

/// How one of the drums that are part of the drawing of the stage is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrumPose {
    /// How broken.
    pub mark: u8,
    /// It is seen from the other side.
    pub faces_right: bool,
}

/// What the board of the barrels shows.
#[derive(Debug, Clone, Copy)]
pub struct BrokenBarrels {
    /// Those that each player has broken.
    pub broken: [u8; 2],
    /// One has jumped from the shelf.
    pub jumped: bool,
    /// The digits blink with it.
    pub clock: u8,
    /// The stage has ended.
    pub ended: bool,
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
    Casino(Casino),
    /// One of *Super Street Fighter II*.
    Scene(Scene),
    /// Things that are not always in the same place, once it is known where.
    Shifted(Option<[i16; 2]>),
}

impl Scenery {
    /// That of a stage.
    pub fn new(program: &Program, number: u32) -> Result<Self, DataError> {
        if program.is_super() {
            let scene = match number {
                stage::RYU => Some(Scene::Fireflies(Fireflies::default())),
                stage::BLANKA => Some(Scene::Jungle(Lurker::default())),
                stage::CHUN_LI => Some(Scene::Street(Street::new(), Seller::default())),
                stage::BALROG => Some(Scene::Casino(Lights::default(), Casino::new())),
                stage::CAMMY => Some(Scene::Castle(Castle::new())),
                stage::HAWK => Some(Scene::Plaza(Plaza::default())),
                stage::DEE_JAY => Some(Scene::Beach(Flyer::of_the_beach())),
                _ => None,
            };
            if let Some(scene) = scene {
                return Ok(Self::Scene(scene));
            }
        }
        Ok(match number {
            stage::RYU => Self::Bats(Bats::New),
            stage::HONDA => Self::Bath(Bath::new(program, number)?),
            stage::DHALSIM => Self::Elephants(Elephants::new(program)?),
            stage::SAGAT => Self::Shifted(None),
            stage::BALROG => Self::Casino(Casino::new()),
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
            Self::Casino(casino) => casino.step(program, cheering, (rng, effects)),
            Self::Shifted(Some(_)) => Ok(()),
            Self::Shifted(shifts) => {
                *shifts = Some(street::draw_shifts(program, rng)?);
                Ok(())
            }
            Self::Ship(ship) => ship.step(program, rng),
            Self::Scene(scene) => scene.step(program, cheering, (rng, effects)),
        }
    }

    pub fn shown(&self) -> Shown<'_> {
        match self {
            Self::Nothing | Self::Bats(_) | Self::Shifted(None) => Shown::default(),
            Self::Shifted(Some(shifts)) => Shown { shifts, ..Shown::default() },
            Self::Casino(casino) => Shown { walkers: &casino.walkers, ..Shown::default() },
            Self::Elephants(all) => Shown { performers: &all.performers, ..Shown::default() },
            Self::Street(street) => Shown { shifts: &street.shifts, ..Shown::default() },
            Self::Bath(bath) => {
                Shown { water: Some(&bath.water), drops: &bath.drops, ..Shown::default() }
            }
            Self::Scene(scene) => scene.shown(),
            Self::Ship(ship) => Shown { ship: ship.pose(), ..Shown::default() },
        }
    }
}
