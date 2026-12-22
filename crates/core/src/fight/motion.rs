//! Recognizes the stick movements of the special moves (`0x32AC6`).
//!
//! Every direction that fits draws a random number: how long the next one can take.

use super::input;
use crate::{DataError, rng::Rng, rom::Program};

/// Directions of a movement, its buttons, and where its waiting times are.
struct Shape {
    /// Low bits of the input words, for a fighter that faces left.
    directions: [u16; 3],
    buttons: u16,
    /// Address of 32 waiting times.
    waits: u32,
}

/// In the order in which they are checked: hurricane kick, dragon punch and fireball.
const SHAPES: [Shape; 3] = [
    Shape { directions: [4, 5, 1], buttons: input::KICKS, waits: 0x3_2C58 },
    Shape { directions: [2, 4, 6], buttons: input::PUNCHES, waits: 0x3_2C7A },
    Shape { directions: [4, 6, 2], buttons: input::PUNCHES, waits: 0x3_2C38 },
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

/// Input of a player in one step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Buttons {
    pub held: u16,
    /// Held now and not in the last step.
    pub pressed: u16,
    /// The opposite.
    pub released: u16,
    /// The direction, as if the player faced left. It does not change during the step, even if
    /// the player turns.
    pub mirrored: u16,
}

/// Follows the three movements. Returns true if one of them ends: pressing or releasing its
/// button while `free`, which means that the player can do a special move.
pub(super) fn follow(
    program: &Program,
    motions: &mut [Motion; 3],
    buttons: Buttons,
    free: bool,
    rng: &mut Rng,
) -> Result<bool, DataError> {
    for (motion, shape) in motions.iter_mut().zip(&SHAPES) {
        if motion.done > 0 {
            motion.wait = motion.wait.wrapping_sub(1);
            if motion.wait == 0 {
                motion.done = 0;
                continue;
            }
        }
        let next = shape.directions.get(usize::from(motion.done));
        if next.is_some_and(|&next| next != buttons.mirrored) {
            continue;
        }
        if motion.done < 2 {
            motion.done += 1;
            let address = shape.waits + u32::from(rng.next() % 32);
            motion.wait = program.u8(address).ok_or(DataError { address })?;
            continue;
        }
        let used = match buttons.pressed & shape.buttons {
            0 => buttons.released & shape.buttons,
            pressed => pressed,
        };
        if used == 0 {
            if next.is_some() {
                *motion = Motion { done: 3, wait: BUTTON_WAIT };
            }
        } else if free {
            // Stronger buttons have to come sooner.
            let in_time = input::strength(used) * 2 < motion.wait;
            motion.done = 0;
            if in_time {
                return Ok(true);
            }
        }
    }
    Ok(false)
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
        let mut hold = |held, steps| {
            let buttons = Buttons { held, mirrored: held, ..Buttons::default() };
            for _ in 0..steps {
                follow(&program, &mut motions, buttons, true, &mut rng).unwrap();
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

    #[test]
    fn a_button_ends_the_movement() {
        let program = Program::new(vec![5; 0x3_3000]);
        let end = |pressed, free, wait| {
            let mut motions = [Motion::default(), Motion::default(), Motion { done: 3, wait }];
            let buttons = Buttons { held: pressed, pressed, ..Buttons::default() };
            let mut rng = Rng::POWER_ON;
            let ends = follow(&program, &mut motions, buttons, free, &mut rng).unwrap();
            (ends, motions[2].done)
        };
        assert_eq!(end(input::HIGH_PUNCH, true, 6), (true, 0));
        assert_eq!(end(input::HIGH_PUNCH, true, 5), (false, 0));
        assert_eq!(end(input::LOW_PUNCH, true, 2), (true, 0));
        assert_eq!(end(input::LOW_PUNCH, false, 6), (false, 3));
        assert_eq!(end(input::LOW_KICK, true, 6), (false, 3));
    }
}
