//! Who passes in front of the fight in Chun-Li's stage: somebody on a bicycle, made of two sprites, from time
//! to time (`0xF4BA`).

use super::effects::{Effect, Effects};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
};

/// Steps until the next one, one of 8 at random (`0xF4FC`).
const WAITS: Table = Table(0xF4FC);
/// Palettes of the clothes, one of 8 at random.
const PALETTES: Table = Table(0xF5A0);
/// The most at the same time, and in *Champion Edition* (`0x15132` there).
const RIDERS: usize = 4;
const CHAMPION_RIDERS: usize = 3;
/// How far to the right two of the things of the stage are, one of 16 at random (`0x1E0BE`).
const SHIFTS: Table = Table(0x1_E0BE);

/// See the [module](self).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Street {
    phase: Phase,
    pub shifts: [i16; 2],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    New,
    Idle,
    /// Steps left.
    Waiting(u16),
}

fn draw(program: &Program, rng: &mut Rng, table: u32, last: u8) -> Result<u16, DataError> {
    let address = table + u32::from(rng.next() & last);
    program.u16(address).ok_or(DataError { address })
}

/// How far to the right those things are. The last one of the list goes first.
pub(super) fn draw_shifts(program: &Program, rng: &mut Rng) -> Result<[i16; 2], DataError> {
    let second = draw(program, rng, program.at(SHIFTS), 0x1E)? as i16;
    Ok([draw(program, rng, program.at(SHIFTS), 0x1E)? as i16, second])
}

impl Street {
    pub fn new() -> Self {
        Self { phase: Phase::New, shifts: [0; 2] }
    }

    /// Advances one step.
    pub fn step(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        self.phase = match self.phase {
            Phase::New => {
                self.shifts = draw_shifts(program, rng)?;
                Phase::Idle
            }
            Phase::Idle => Phase::Waiting(draw(program, rng, program.at(WAITS), 0xE)?),
            Phase::Waiting(1) => {
                let most = if program.is_champion() { CHAMPION_RIDERS } else { RIDERS };
                if effects.riders() < most && effects.free().len() >= 2 {
                    let places = [effects.take_place(), effects.take_place()];
                    let to_right = rng.next() % 2 == 1;
                    let palette = draw(program, rng, program.at(PALETTES), 0xE)?;
                    if let [Some(rider), Some(bicycle)] = places {
                        effects.put(rider, Effect::rider(None, to_right, palette));
                        effects.put(bicycle, Effect::rider(Some(rider), to_right, palette));
                    }
                }
                Phase::Idle
            }
            Phase::Waiting(left) => Phase::Waiting(left - 1),
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{Fight, effects::Surroundings, fighter},
        sound::orders::Asked,
        stage,
    };
    use alloc::vec;

    /// Everybody waits 3 steps, and the same poses last long.
    fn program() -> Program {
        let mut data = vec![0; 0x2_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(WAITS.0, &[3; 8]);
        put(PALETTES.0, &[0x1D; 8]);
        put(SHIFTS.0, &[0xFFFE; 16]);
        // The bicycle, and who is on it.
        put(0xF6B2, &[2000, 0]);
        put(0xF962, &[0x10; 8]);
        put(0xF962 + 0x10, &[2000, 0]);
        Program::new(data)
    }

    #[test]
    fn a_bicycle_passes_with_somebody_on_it() {
        let program = program();
        let fight = Fight::new([fighter::TEST; 2], stage::CHUN_LI, Rng::POWER_ON);
        let around = |clock| Surroundings {
            program: &program,
            fighters: &fight.fighters,
            camera: &fight.camera,
            clock,
            shaking: false,
            cheering: false,
            is_over: false,
            in_bath: false,
        };
        let (mut street, mut rng, mut effects) =
            (Street::new(), Rng::POWER_ON, Effects::new(11, true));
        let mut step = |clock: u8, effects: &mut Effects| {
            effects.step(0..u8::MAX, &around(clock), (&mut rng, &mut Asked::default())).unwrap();
            street.step(&program, &mut rng, effects).unwrap();
            street.shifts
        };
        // One step to start, another one to know how long to wait, and the wait.
        for clock in 0..4 {
            assert_eq!(step(clock, &mut effects), [-2, -2]);
            assert_eq!(effects.riders(), 0);
        }
        step(4, &mut effects);
        assert_eq!((effects.riders(), effects.iter().count()), (1, 2));
        (5..8).for_each(|clock| _ = step(clock, &mut effects));
        // The last place is the first one to be used, and is for who is on it.
        let [(_, bicycle), (_, rider)] = effects.iter().collect::<vec::Vec<_>>()[..] else {
            panic!("{effects:?}")
        };
        let ahead = if bicycle.faces_right() { 8 } else { -8 };
        assert_eq!(rider.pixel_x() - bicycle.pixel_x(), ahead);
        assert_eq!(rider.pixel_y() - bicycle.pixel_y(), 0x40);
        assert_eq!((rider.palette(), bicycle.palette()), (Some(0x1D), Some(0x1D)));
        // There are never more than 4, and they leave when they are far on the other side.
        let most = (8..=u8::MAX).map(|clock| {
            step(clock, &mut effects);
            effects.riders()
        });
        assert_eq!(most.max(), Some(RIDERS));
        let mut alone = effects;
        let left = (0..400).position(|clock: u16| {
            alone
                .step(0..u8::MAX, &around(clock as u8), (&mut rng.clone(), &mut Asked::default()))
                .unwrap();
            alone.iter().count() == 0
        });
        assert!(left.is_some());
    }
}
