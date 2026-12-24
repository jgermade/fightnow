//! The bats that come down from the roof in Ryu's stage, from time to time (`0x110C8`).

use super::effects::{Effect, Effects};
use crate::rng::Rng;

/// The most at the same time.
const MOST: usize = 3;
/// Steps between two tries. One of every four gets it.
const WAIT: u8 = 30;

/// Who decides when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bats {
    New,
    /// Steps left until the next try.
    Waiting(u8),
}

impl Bats {
    /// Advances one step.
    pub fn step(&mut self, rng: &mut Rng, effects: &mut Effects) {
        *self = match *self {
            Self::Waiting(1) => {
                if effects.bats() < MOST && rng.next().is_multiple_of(4) {
                    effects.push(Effect::bat());
                }
                Self::Waiting(WAIT)
            }
            Self::Waiting(left) => Self::Waiting(left - 1),
            Self::New => Self::Waiting(WAIT),
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{Fight, effects::Surroundings, fighter},
        rom::Program,
        sound::orders::Asked,
        stage,
    };
    use alloc::{vec, vec::Vec};

    /// The poses last long, and they all start in the same place.
    fn program() -> Program {
        let mut data = vec![0; 0x2_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(0x1_1122, &[0x200; 8]);
        put(0x1_1132, &[0xA0; 16]);
        put(0x1_12BA, &[8; 4]);
        put(0x1_12C2, &[2000, 0]);
        Program::new(data)
    }

    #[test]
    fn some_bats_come_down_and_go_back() {
        let program = program();
        let fight = Fight::new([fighter::TEST; 2], stage::RYU, Rng::POWER_ON);
        let around = Surroundings {
            program: &program,
            fighters: &fight.fighters,
            camera: &fight.camera,
            clock: 0,
            shaking: false,
            cheering: false,
            is_over: false,
            in_bath: false,
        };
        let (mut bats, mut effects, mut rng) = (Bats::New, Effects::new(3, true), Rng::POWER_ON);
        let mut heights = Vec::new();
        let mut most = 0;
        for _ in 0..3000 {
            effects.step(0..u8::MAX, &around, (&mut rng, &mut Asked::default())).unwrap();
            bats.step(&mut rng, &mut effects);
            most = most.max(effects.bats());
            if heights.last() != Some(&0) {
                let height = effects.iter().next_back().map(|(_, bat)| bat.pixel_y());
                let height = height.filter(|height| *height > 0);
                heights.extend(height.or_else(|| (!heights.is_empty()).then_some(0)));
            }
        }
        assert!((2..=MOST).contains(&most), "{most}");
        let lowest = heights.iter().filter(|height| **height > 0).min();
        assert_eq!((heights[0], *lowest.unwrap()), (0xA0, 0xA0 - 8 - 8 - 23));
    }
}
