//! Recognizes the stick movements of the special moves (`0x32AC6`).
//!
//! The button that ends them is not handled yet. They are followed anyway because every
//! direction that fits draws a random number: how long the next one can take.

use crate::{DataError, rng::Rng, rom::Program};

/// Directions of a movement and where its waiting times are.
struct Shape {
    /// Low bits of the input words, for a fighter that faces left.
    directions: [u16; 3],
    /// Address of 32 waiting times.
    waits: u32,
}

/// In the order in which they are checked: hurricane kick, dragon punch and fireball.
const SHAPES: [Shape; 3] = [
    Shape { directions: [4, 5, 1], waits: 0x3_2C58 },
    Shape { directions: [2, 4, 6], waits: 0x3_2C7A },
    Shape { directions: [4, 6, 2], waits: 0x3_2C38 },
];
/// Steps in which the button can come after the last direction.
const BUTTON_WAIT: u8 = 12;

/// How far a player is in one stick movement.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Motion {
    /// Directions done.
    pub done: u8,
    /// Steps left for the next one.
    pub wait: u8,
}

/// Follows the three movements. `direction` is mirrored if the fighter faces right.
pub(super) fn follow(
    program: &Program,
    motions: &mut [Motion; 3],
    direction: u16,
    rng: &mut Rng,
) -> Result<(), DataError> {
    for (motion, shape) in motions.iter_mut().zip(&SHAPES) {
        if motion.done > 0 {
            motion.wait = motion.wait.wrapping_sub(1);
            if motion.wait == 0 {
                motion.done = 0;
                continue;
            }
        }
        if shape.directions.get(usize::from(motion.done)) != Some(&direction) {
            continue;
        }
        motion.done += 1;
        motion.wait = if usize::from(motion.done) == shape.directions.len() {
            BUTTON_WAIT
        } else {
            let address = shape.waits + u32::from(rng.next() % 32);
            program.u8(address).ok_or(DataError { address })?
        };
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn each_direction_must_come_in_time() {
        let program = Program::new(vec![5; 0x3_3000]);
        let mut rng = Rng::POWER_ON;
        let mut motions = [Motion::default(); 3];
        let mut hold = |direction, steps| {
            for _ in 0..steps {
                follow(&program, &mut motions, direction, &mut rng).unwrap();
            }
            motions.map(|m| (m.done, m.wait))
        };
        // Down starts the kick and the fireball; then only the fireball goes on.
        assert_eq!(hold(4, 1), [(1, 5), (0, 0), (1, 5)]);
        assert_eq!(hold(4, 2), [(1, 3), (0, 0), (1, 3)]);
        assert_eq!(hold(6, 1), [(1, 2), (0, 0), (2, 5)]);
        // Forward ends the fireball and starts the dragon punch.
        assert_eq!(hold(2, 1), [(1, 1), (1, 5), (3, 12)]);
        assert_eq!(hold(0, 1), [(0, 0), (1, 4), (3, 11)]);
        assert_eq!(hold(0, 11), [(0, 0), (0, 0), (0, 0)]);
    }
}
