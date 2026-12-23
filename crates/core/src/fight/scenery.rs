//! What the stages have that uses the random numbers of the fight, or its sounds. It does nothing to
//! the players, but without it the fight would not be the same.
//!
//! In the original it goes with the [effects](super::effects), after them.

use super::effects::{Effects, STAGE_END};
use crate::{
    DataError,
    rng::Rng,
    rom::Program,
    sound::orders::Asked,
    stage::{self, Animation},
};
use alloc::vec::Vec;

/// The elephants of Dhalsim's stage (`0xD886`): which layer they are in, where, and their
/// animations, when they trumpet and when a round is won.
const ELEPHANTS: usize = 4;
const ELEPHANT_LAYERS: u32 = 0xD8C2;
const ELEPHANT_PLACES: u32 = 0xD8C6;
const TRUMPETING: u32 = 0xD976;
const CHEERING: u32 = 0xDA2E;
const TRUMPET_STEPS: u8 = 0x70;
const TRUMPET: u16 = 0x39;
/// Steps until the next one trumpets, one of 8 at random (`0xD7FC`).
const TRUMPET_WAITS: u32 = 0xD7FC;
/// The place in memory of who chooses it, the first of the list of the stage.
const KEEPER_PLACE: u8 = STAGE_END - 1;
/// Where the first layer is in each pose of the one that is in it.
const SKY_HEIGHTS: [i16; 2] = [0, 0xF8];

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

/// See the [module](self).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Scenery {
    keeper: Keeper,
    performers: Vec<Performer>,
    phases: [Phase; ELEPHANTS],
    /// Asked to trumpet.
    asked: [bool; ELEPHANTS],
}

/// Who chooses the one that trumpets (`0xD780`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Keeper {
    #[default]
    New,
    Idle,
    /// Steps left.
    Waiting(u16),
    /// Somebody has won. Waits until all of them are quiet.
    Ending,
    /// Tells them to cheer.
    Telling,
    /// Leaves its place.
    Leaving,
    Ended,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Phase {
    #[default]
    New,
    Quiet,
    /// Steps left.
    Trumpeting(u8),
    /// Told to cheer.
    Told,
    Cheering,
}

impl Scenery {
    /// Those of a stage.
    pub(super) fn all(program: &Program, number: u32) -> Result<Self, DataError> {
        if number != stage::DHALSIM {
            return Ok(Self::default());
        }
        let performer = |i: usize| {
            let word = |at| program.i16(at).ok_or(DataError { address: at });
            let at = ELEPHANT_PLACES + 4 * i as u32;
            let address = ELEPHANT_LAYERS + i as u32;
            let far = program.u8(address).ok_or(DataError { address })? != 0;
            Ok(Performer { position: (word(at)?, word(at + 2)?), far, ..Performer::default() })
        };
        let performers = (0..ELEPHANTS).map(performer).collect::<Result<_, _>>()?;
        Ok(Self { performers, ..Self::default() })
    }

    /// Who the stage has to draw.
    pub fn performers(&self) -> &[Performer] {
        &self.performers
    }

    /// Advances one step. `cheering` says if somebody is in the pose of the winner.
    pub(super) fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        if self.performers.is_empty() {
            return Ok(());
        }
        // They start one step after who chooses, who is the last one.
        if self.keeper != Keeper::New {
            for i in 0..ELEPHANTS {
                self.step_elephant(program, i, sounds)?;
            }
        }
        self.step_keeper(program, cheering, rng, effects)
    }

    fn step_elephant(
        &mut self,
        program: &Program,
        i: usize,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        let animation = &mut self.performers[i].animation;
        animation.changed = false;
        match self.phases[i] {
            Phase::New => self.phases[i] = Phase::Quiet,
            Phase::Quiet if self.asked[i] => {
                self.asked[i] = false;
                self.phases[i] = Phase::Trumpeting(TRUMPET_STEPS);
                *animation = Animation::entry(program, TRUMPETING, i as u8)?;
                sounds.push(TRUMPET);
            }
            Phase::Quiet => {}
            Phase::Trumpeting(left) => {
                self.phases[i] = if left > 1 { Phase::Trumpeting(left - 1) } else { Phase::Quiet };
                animation.step(program)?;
            }
            Phase::Told => {
                self.phases[i] = Phase::Cheering;
                *animation = Animation::entry(program, CHEERING, i as u8)?;
                if i == 0 {
                    sounds.push(TRUMPET);
                }
            }
            Phase::Cheering => {
                animation.step(program)?;
                if i == 0 {
                    let flags = animation.flags(program)?;
                    self.performers[i].sky_y = Some(SKY_HEIGHTS[usize::from(flags & 1)]);
                }
            }
        }
        Ok(())
    }

    fn is_trumpeting(&self, i: usize) -> bool {
        matches!(self.phases[i], Phase::Trumpeting(_))
    }

    fn step_keeper(
        &mut self,
        program: &Program,
        cheering: bool,
        rng: &mut Rng,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        match self.keeper {
            Keeper::New => {
                self.keeper = Keeper::Idle;
                return Ok(());
            }
            Keeper::Idle => {
                let address = TRUMPET_WAITS + u32::from(rng.next() & 0xE);
                let wait = program.u16(address).ok_or(DataError { address })?;
                self.keeper = Keeper::Waiting(wait);
            }
            Keeper::Waiting(1) => {
                self.keeper = Keeper::Idle;
                // They were made from the last one to the first one.
                let i = ELEPHANTS - 1 - usize::from(rng.next() % 4);
                if !self.is_trumpeting(i) {
                    self.asked[i] = true;
                }
            }
            Keeper::Waiting(left) => self.keeper = Keeper::Waiting(left - 1),
            Keeper::Ending => {
                if !(0..ELEPHANTS).any(|i| self.is_trumpeting(i)) {
                    self.keeper = Keeper::Telling;
                }
                return Ok(());
            }
            Keeper::Telling => {
                self.phases = [Phase::Told; ELEPHANTS];
                self.keeper = Keeper::Leaving;
                return Ok(());
            }
            Keeper::Leaving => {
                effects.leave_place(KEEPER_PLACE);
                self.keeper = Keeper::Ended;
                return Ok(());
            }
            Keeper::Ended => return Ok(()),
        }
        if cheering {
            self.keeper = Keeper::Ending;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// The waits are of 2 steps, and each elephant has one pose for trumpeting and two for cheering.
    fn program() -> Program {
        let mut data = vec![0; 0x1_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(TRUMPET_WAITS, &[2; 8]);
        put(ELEPHANT_LAYERS, &[0, 0x0404]);
        put(ELEPHANT_PLACES, &[1, 2, 3, 4, 5, 6, 7, 8]);
        put(TRUMPETING, &[8; 4]);
        put(TRUMPETING + 8, &[200, 0]);
        put(CHEERING, &[8; 4]);
        put(CHEERING + 8, &[2, 0, 0, 0, 9, 1]);
        Program::new(data)
    }

    #[test]
    fn the_elephants_trumpet_at_random_and_then_cheer() {
        let program = program();
        let mut scenery = Scenery::all(&program, stage::DHALSIM).unwrap();
        let (mut rng, mut effects) = (Rng::POWER_ON, Effects::new(7));
        let mut sounds = Asked::default();
        let mut step = |scenery: &mut Scenery, cheering| {
            let shown = (&mut rng, &mut effects, &mut sounds);
            scenery.step(&program, cheering, shown).unwrap();
            (scenery.performers.iter().filter(|one| one.animation.pose != 0).count(), sounds.take())
        };
        let places: Vec<_> =
            scenery.performers().iter().map(|one| (one.position, one.far)).collect();
        assert_eq!(places, [((1, 2), false), ((3, 4), false), ((5, 6), true), ((7, 8), true)]);
        // It is chosen in the step 4, after a wait.
        for _ in 0..4 {
            assert_eq!(step(&mut scenery, false), (0, vec![]));
        }
        assert_eq!(step(&mut scenery, false), (1, vec![TRUMPET]));
        let waiting = Scenery { keeper: Keeper::Waiting(9), ..scenery };
        let mut scenery = waiting;
        // They do not cheer until it ends.
        let quiet = (0..200).position(|_| step(&mut scenery, true).1 == [TRUMPET]);
        assert_eq!(quiet, Some(usize::from(TRUMPET_STEPS) + 1));
        assert!(scenery.performers.iter().all(|one| one.animation.pose == CHEERING + 8));
        // The first one moves the first layer.
        assert_eq!(scenery.performers[0].sky_y, None);
        let heights = [(); 3].map(|()| {
            step(&mut scenery, true);
            scenery.performers[0].sky_y.unwrap()
        });
        assert_eq!(heights, [0, 0xF8, 0xF8]);
        assert_eq!(effects.free().last(), Some(&KEEPER_PLACE));
    }

    #[test]
    fn the_others_have_nothing_to_do_with_the_random_numbers() {
        let program = program();
        let mut scenery = Scenery::all(&program, stage::BLANKA).unwrap();
        let mut rng = Rng::POWER_ON;
        let shown = (&mut rng, &mut Effects::new(17), &mut Asked::default());
        scenery.step(&program, true, shown).unwrap();
        assert_eq!((scenery.performers().len(), rng), (0, Rng::POWER_ON));
    }
}
