//! The bonus stages: the car, the barrels and the drums. There is no opponent in them.

use super::{
    Buttons, Camera, Car, Character, Fight, Fighter, Outcome, RYU,
    barrel::{self, Barrel, Barrels},
    car::Around,
    drums::{self, Drums},
    input, score,
};
use crate::{DataError, rng::Rng, rom::Program, sound::orders, stage};
use alloc::{string::String, vec::Vec};

/// What an absent opponent counts from (`0x28708`): both sides of the car.
const CAR_SIDES: (i16, i16) = (0x90, 0xF0);
const CAR_MIDDLE: i16 = 0xB0;
/// And in the others, when there is nothing near (`0x286FA`).
const FAR: i16 = 0x200;

/// The room that each character takes with the car and the drums, which is less than usual (`0x341E`).
const NARROW: [i16; 12] = [0x18, 0x2B, 0x21, 0x1C, 0x18, 0x20, 0x20, 0x1C, 0x20, 0x20, 0x1E, 0x23];

/// Where the player starts, and the place of the opponent, who is not there (`0x3378`).
const STARTS: (i16, i16) = (0x68, 0x118);

/// A bonus stage that is going on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bonus {
    /// Everything was broken.
    pub perfect: bool,
    /// What each player has scored by breaking.
    points: [u32; 2],
    /// Read in the first step.
    car: Option<Car>,
    pub barrels: Option<Barrels>,
    pub drums: Option<Drums>,
}

/// Whether a stage is one of these.
pub fn is_bonus(number: u32) -> bool {
    matches!(number, stage::CAR | stage::BARRELS | stage::DRUMS)
}

impl Bonus {
    pub fn new(stage: u32) -> Self {
        let barrels = (stage == stage::BARRELS).then(Barrels::new);
        let drums = (stage == stage::DRUMS).then(Drums::new);
        Self { perfect: false, points: [0; 2], car: None, barrels, drums }
    }
}

impl Fight {
    /// The car, in its stage.
    pub fn car(&self) -> Option<&Car> {
        self.bonus.as_ref()?.car.as_ref()
    }

    /// The barrels, in theirs.
    pub fn barrels(&self) -> impl DoubleEndedIterator<Item = &Barrel> {
        self.bonus.iter().filter_map(|bonus| bonus.barrels.as_ref()).flat_map(Barrels::iter)
    }

    /// What is drawn of the drums and of their flames, in theirs.
    pub(crate) fn drums(&self) -> impl Iterator<Item = drums::Shown<'_>> {
        self.bonus.iter().filter_map(|bonus| bonus.drums.as_ref()).flat_map(Drums::shown)
    }

    /// The state of the drums, for the checks.
    pub fn describe_drums(&self) -> Vec<String> {
        let drums = self.bonus.as_ref().and_then(|bonus| bonus.drums.as_ref());
        drums.map(Drums::describe).unwrap_or_default()
    }

    /// What is different in the players.
    pub(super) fn prepare_bonus(&mut self) {
        for fighter in &mut self.fighters {
            if self.stage != stage::BARRELS {
                fighter.narrow = Some(NARROW[usize::from(fighter.character.index)]);
            }
        }
        self.fighters[1].absent = true;
        // Nobody counts it (`0x346E`).
        let one = &mut self.fighters[0];
        (one.health, one.settled_health) = (1, 1);
        self.measure_bonus();
    }

    /// Advances one step what has to be broken.
    pub(super) fn step_bonus(&mut self, program: &Program) -> Result<(), DataError> {
        let Some(bonus) = &mut self.bonus else { return Ok(()) };
        for fighter in &mut self.fighters {
            fighter.shadow_x = fighter.pixel_x();
        }
        if self.stage == stage::CAR && bonus.car.is_none() {
            bonus.car = Some(Car::new(program, &mut self.rng)?);
            return Ok(());
        }
        let push = self.effects.take_push();
        let last = self.time.seconds == 0 && self.time.frames == 1;
        let mut around = Around {
            program,
            rng: &mut self.rng,
            effects: &mut self.effects,
            sounds: &mut self.sounds,
            points: &mut bonus.points,
            push,
            over: last || self.time.ended,
        };
        let (fighters, projectiles) = (&mut self.fighters, &mut self.projectiles);
        let perfect = if let Some(car) = &mut bonus.car {
            car.step(fighters, projectiles, around)?
        } else if let Some(barrels) = &mut bonus.barrels {
            if !self.waiting || barrels.has_started() {
                barrels.step(fighters, projectiles, &mut around)?;
            }
            // The clock counts them here.
            self.time.seconds = barrels.count;
            let ends = barrels.count == 0 && !self.time.ended;
            self.time.ended |= ends;
            ends && barrels.broken.iter().sum::<u8>() == barrel::ALL
        } else if let Some(drums) = &mut bonus.drums {
            drums.step(fighters, projectiles, &mut self.distance, &mut around)?
        } else {
            false
        };
        if perfect {
            bonus.perfect = true;
            // The barrels are only counted.
            if self.stage != stage::BARRELS {
                self.sounds.push(orders::PERFECT);
            }
            // Only the car falls.
            if self.stage == stage::CAR {
                super::start_quake(&mut self.quake, &mut self.effects);
            }
        }
        Ok(())
    }

    /// The start of a bonus stage.
    pub fn new_bonus(character: Character, number: u32, rng: Rng) -> Self {
        let one = Fighter::ready(character, STARTS.0, true);
        // Nobody sees them, but some random numbers are for them.
        let two = Fighter::ready(RYU, STARTS.1, false);
        let camera = Camera { x: 0, y: 0, x_range: (0, 0), y_range: (0, 16) };
        Self::resume([one, two], camera, number, rng)
    }

    /// Whether this is a bonus stage.
    pub fn is_bonus(&self) -> bool {
        self.bonus.is_some()
    }

    /// Whether everything was broken in a bonus stage.
    pub fn is_perfect(&self) -> bool {
        self.bonus.as_ref().is_some_and(|bonus| bonus.perfect)
    }

    /// What a player has scored by breaking, which is not in the score yet.
    pub fn bonus_points(&self, player: usize) -> u32 {
        self.bonus.as_ref().map_or(0, |bonus| bonus.points[player])
    }

    pub(crate) fn add_bonus_points(&mut self, player: usize, points: u32) {
        if let Some(bonus) = &mut self.bonus {
            score::add(&mut bonus.points[player], points);
        }
    }

    /// Moves some points to the score, unless there are no more.
    pub(crate) fn score_bonus_points(&mut self, player: usize, points: u32) -> bool {
        let Some(bonus) = &mut self.bonus else { return false };
        let Some(left) = bonus.points[player].checked_sub(points) else { return false };
        bonus.points[player] = left;
        score::add(&mut self.fighters[player].score, points);
        true
    }

    /// Takes one of the seconds left. Returns whether there was one.
    pub(crate) fn take_second(&mut self) -> bool {
        let left = self.time.seconds > 0;
        self.time.seconds -= u8::from(left);
        left
    }

    /// Distances to what there is instead of an opponent (`0x286A8`).
    pub(super) fn measure_bonus(&mut self) {
        for i in 0..2 {
            let fighter = &self.fighters[i];
            self.distance[i] = match self.stage {
                stage::CAR => {
                    let x = fighter.pixel_x();
                    let side = if x < CAR_MIDDLE { CAR_SIDES.0 } else { CAR_SIDES.1 };
                    ((side - x).abs() - fighter.half_width()).max(0)
                }
                stage::BARRELS => self
                    .bonus
                    .as_ref()
                    .and_then(|bonus| bonus.barrels.as_ref())
                    .map_or(FAR, |all| all.distance(i)),
                // Each one that is near changes it later.
                _ => FAR,
            };
        }
        let [one, two] = &self.fighters;
        self.height = (one.pixel_y() - two.pixel_y()).abs();
    }

    /// With nobody to look at, the stick decides (`0x28638`).
    pub(super) fn face_stick(&mut self, buttons: [Buttons; 2]) {
        for (fighter, Buttons { held, .. }) in self.fighters.iter_mut().zip(buttons) {
            if fighter.airborne {
                continue;
            }
            if held & input::LEFT != 0 {
                fighter.opponent_at_right = false;
            } else if held & input::RIGHT != 0 {
                fighter.opponent_at_right = true;
            }
        }
    }

    /// The end of a bonus stage: whoever has more points wins (`0x91DC`).
    pub(super) fn decide_bonus(&mut self) {
        let Some(bonus) = &self.bonus else { return };
        if self.time.ended || bonus.perfect {
            let [one, two] = bonus.points;
            self.outcome = Some(match one.cmp(&two) {
                core::cmp::Ordering::Greater => Outcome::Winner(0),
                core::cmp::Ordering::Less => Outcome::Winner(1),
                core::cmp::Ordering::Equal => Outcome::Draw,
            });
        }
    }
}
