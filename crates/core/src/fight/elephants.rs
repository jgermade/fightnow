//! The elephants of Dhalsim's stage (`0xD886`), and who chooses the one that trumpets (`0xD780`).

use super::{
    effects::{Effects, STAGE_END},
    scenery::Performer,
};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
    sound::orders::{self, Asked},
    stage::Animation,
};
use alloc::vec::Vec;

/// Which layer they are in, where, and their
/// animations, when they trumpet and when a round is won.
const ELEPHANTS: usize = 4;
const ELEPHANT_LAYERS: Table = Table(0xD8C2);
const ELEPHANT_PLACES: Table = Table(0xD8C6);
const TRUMPETING: Table = Table(0xD976);
const CHEERING: Table = Table(0xDA2E);
const TRUMPET_STEPS: u8 = 0x70;
const TRUMPET: u16 = 0x39;
/// In *Super Street Fighter II* (`0x242A0` there), and that of the winner.
const SUPER_TRUMPETS: [u16; 4] = [0x135, 0x135, 0x134, 0x134];
const SUPER_CHEER: u16 = 0x5F;
/// Steps until the next one trumpets, one of 8 at random (`0xD7FC`).
const TRUMPET_WAITS: Table = Table(0xD7FC);
/// The place in memory of who chooses it, the first of the list of the stage.
const KEEPER_PLACE: u8 = STAGE_END - 1;
/// Where the first layer is in each pose of the one that is in it.
const SKY_HEIGHTS: [i16; 2] = [0, 0xF8];
/// In *Super Street Fighter II* (`0x24104` there), the place of the keeper, that height, and the random numbers
/// with which there is a sound in the poses that may have it.
const SUPER_KEEPER_PLACE: u8 = STAGE_END - 2;
const SUPER_SKY_HEIGHT: i16 = 0x100;
const SOUNDS: u16 = 0xAAAA;

/// See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Elephants {
    keeper: Keeper,
    pub performers: Vec<Performer>,
    phases: [Phase; ELEPHANTS],
    /// Asked to trumpet.
    asked: [bool; ELEPHANTS],
    /// Their pose may have a sound.
    noted: [bool; ELEPHANTS],
}

/// Who chooses the one that trumpets (`0xD780`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Keeper {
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Quiet,
    /// Steps left.
    Trumpeting(u8),
    /// Told to cheer.
    Told,
    Cheering,
}

impl Elephants {
    pub(super) fn new(program: &Program) -> Result<Self, DataError> {
        let performer = |i: usize| {
            let word = |at| program.i16(at).ok_or(DataError { address: at });
            let at = program.at(ELEPHANT_PLACES) + 4 * i as u32;
            let address = program.at(ELEPHANT_LAYERS) + i as u32;
            let far = program.u8(address).ok_or(DataError { address })? != 0;
            Ok(Performer { position: (word(at)?, word(at + 2)?), far, ..Performer::default() })
        };
        let performers = (0..ELEPHANTS).map(performer).collect::<Result<_, _>>()?;
        Ok(Self {
            keeper: Keeper::New,
            performers,
            phases: [Phase::New; ELEPHANTS],
            asked: [false; ELEPHANTS],
            noted: [false; ELEPHANTS],
        })
    }

    /// Advances one step. `cheering` says if somebody is in the pose of the winner.
    pub(super) fn step(
        &mut self,
        program: &Program,
        cheering: bool,
        (rng, effects, sounds): (&mut Rng, &mut Effects, &mut Asked),
    ) -> Result<(), DataError> {
        // They start one step after who chooses, who is the last one.
        if self.keeper != Keeper::New {
            for i in 0..ELEPHANTS {
                self.step_elephant(program, i, rng, sounds)?;
            }
        }
        self.step_keeper(program, cheering, rng, effects)
    }

    fn step_elephant(
        &mut self,
        program: &Program,
        i: usize,
        rng: &mut Rng,
        sounds: &mut Asked,
    ) -> Result<(), DataError> {
        let animation = &mut self.performers[i].animation;
        animation.changed = false;
        match self.phases[i] {
            Phase::New => self.phases[i] = Phase::Quiet,
            Phase::Quiet if self.asked[i] => {
                self.asked[i] = false;
                self.phases[i] = Phase::Trumpeting(TRUMPET_STEPS);
                *animation = Animation::entry(program, program.at(TRUMPETING), i as u8)?;
                self.noted[i] = program.is_super() && animation.flags(program)? as u8 != 0;
                if !program.is_super() {
                    sounds.push(TRUMPET);
                }
            }
            Phase::Quiet => {}
            Phase::Trumpeting(left) => {
                self.phases[i] = if left > 1 { Phase::Trumpeting(left - 1) } else { Phase::Quiet };
                animation.step(program)?;
                if program.is_super() {
                    if animation.changed {
                        self.noted[i] = animation.flags(program)? as u8 != 0;
                    }
                    if core::mem::take(&mut self.noted[i]) && SOUNDS >> (rng.next() % 16) & 1 != 0 {
                        let side = if i.is_multiple_of(2) { 0 } else { orders::AT_RIGHT };
                        sounds.push(orders::OWN | side | SUPER_TRUMPETS[i]);
                    }
                }
            }
            Phase::Told => {
                self.phases[i] = Phase::Cheering;
                *animation = Animation::entry(program, program.at(CHEERING), i as u8)?;
                if i == 0 && !program.is_super() {
                    sounds.push(TRUMPET);
                }
            }
            Phase::Cheering => {
                animation.step(program)?;
                if program.is_super()
                    && i == 0
                    && animation.changed
                    && animation.flags(program)? as u8 != 0
                {
                    sounds.push(orders::OWN | orders::AT_CENTER | SUPER_CHEER);
                }
                if i == 0 {
                    let flags = animation.flags(program)?;
                    self.performers[i].sky_y = Some(match flags >> 8 & 1 {
                        _ if !program.is_super() => SKY_HEIGHTS[usize::from(flags & 1)],
                        0 => 0,
                        _ => SUPER_SKY_HEIGHT,
                    });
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
                (0..ELEPHANTS).for_each(|_| _ = effects.take_place());
                self.keeper = Keeper::Idle;
                return Ok(());
            }
            Keeper::Idle => {
                let address = program.at(TRUMPET_WAITS) + u32::from(rng.next() & 0xE);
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
                effects.leave_place(if program.is_super() {
                    SUPER_KEEPER_PLACE
                } else {
                    KEEPER_PLACE
                });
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
        put(TRUMPET_WAITS.0, &[2; 8]);
        put(ELEPHANT_LAYERS.0, &[0, 0x0404]);
        put(ELEPHANT_PLACES.0, &[1, 2, 3, 4, 5, 6, 7, 8]);
        put(TRUMPETING.0, &[8; 4]);
        put(TRUMPETING.0 + 8, &[200, 0]);
        put(CHEERING.0, &[8; 4]);
        put(CHEERING.0 + 8, &[2, 0, 0, 0, 9, 1]);
        Program::new(data)
    }

    #[test]
    fn the_elephants_trumpet_at_random_and_then_cheer() {
        let program = program();
        let mut elephants = Elephants::new(&program).unwrap();
        let (mut rng, mut effects) = (Rng::POWER_ON, Effects::new(3, true));
        let mut sounds = Asked::default();
        let mut step = |elephants: &mut Elephants, cheering| {
            let shown = (&mut rng, &mut effects, &mut sounds);
            elephants.step(&program, cheering, shown).unwrap();
            (
                elephants.performers.iter().filter(|one| one.animation.pose != 0).count(),
                sounds.take(),
            )
        };
        let places: Vec<_> =
            elephants.performers.iter().map(|one| (one.position, one.far)).collect();
        assert_eq!(places, [((1, 2), false), ((3, 4), false), ((5, 6), true), ((7, 8), true)]);
        // It is chosen in the step 4, after a wait.
        for _ in 0..4 {
            assert_eq!(step(&mut elephants, false), (0, vec![]));
        }
        assert_eq!(step(&mut elephants, false), (1, vec![TRUMPET.into()]));
        let waiting = Elephants { keeper: Keeper::Waiting(9), ..elephants };
        let mut elephants = waiting;
        // They do not cheer until it ends.
        let quiet = (0..200).position(|_| step(&mut elephants, true).1 == [TRUMPET.into()]);
        assert_eq!(quiet, Some(usize::from(TRUMPET_STEPS) + 1));
        assert!(elephants.performers.iter().all(|one| one.animation.pose == CHEERING.0 + 8));
        // The first one moves the first layer.
        assert_eq!(elephants.performers[0].sky_y, None);
        let heights = [(); 3].map(|()| {
            step(&mut elephants, true);
            elephants.performers[0].sky_y.unwrap()
        });
        assert_eq!(heights, [0, 0xF8, 0xF8]);
        assert_eq!(effects.free().last(), Some(&KEEPER_PLACE));
    }
}
