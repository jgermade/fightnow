//! Recognizes the stick movements of the special moves (`0x32AC6`).
//!
//! Every direction that fits draws a random number: how long the next one can take.

use super::{input, special::Special};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
};

/// Directions of a movement, its buttons, and where its waiting times are.
pub(super) struct Shape {
    pub special: Special,
    /// Low bits of the input words, for a fighter that faces left.
    pub directions: &'static [u16],
    pub buttons: u16,
    /// Address of 32 waiting times.
    pub waits: Table,
    /// The button always has the same steps to come. If not, they are one of the waiting times too.
    pub fixed_end: bool,
}

/// In the order in which they are checked: hurricane kick, dragon punch and fireball.
pub(super) const SHAPES: [Shape; 3] = [
    Shape {
        special: Special::HurricaneKick,
        directions: &[4, 5, 1],
        buttons: input::KICKS,
        waits: Table(0x3_2C58),
        fixed_end: true,
    },
    Shape {
        special: Special::DragonPunch,
        directions: &[2, 4, 6],
        buttons: input::PUNCHES,
        waits: Table(0x3_2C7A),
        fixed_end: true,
    },
    Shape {
        special: Special::Fireball,
        directions: &[4, 6, 2],
        buttons: input::PUNCHES,
        waits: Table(0x3_2C38),
        fixed_end: true,
    },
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
    /// The same for the last step, as seen from where the player is now.
    pub mirrored_last: u16,
}

/// What the stick movements give in a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Followed {
    /// The move that starts.
    pub special: Option<Special>,
    /// The button that ended a movement, even if it was too late for the move.
    pub button: Option<u16>,
    /// The move that starts if the player can move in this same step, and its button. Only in
    /// *Champion Edition*.
    pub later: Option<(Special, u16)>,
}

/// Whether a player can do a special move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Readiness {
    Free,
    /// Not yet, but maybe at the end of the step: something hurts them.
    Hurt,
    Busy,
}

/// Follows some movements. They end pressing or releasing a button while the player is free.
/// Without
/// `fireball`, those that throw something do not start. `skipped` is one that this player does not have.
pub(super) fn follow(
    program: &Program,
    (motions, shapes): (&mut [Motion], &[Shape]),
    buttons: Buttons,
    ready: impl Fn(Special) -> Readiness,
    (fireball, skipped): (bool, Option<Special>),
    rng: &mut Rng,
) -> Result<Followed, DataError> {
    let mut followed = Followed::default();
    let shapes = motions.iter_mut().zip(shapes);
    for (motion, shape) in shapes.filter(|(_, shape)| Some(shape.special) != skipped) {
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
        let last = shape.directions.len() as u8;
        let mut draw = || {
            let address = program.at(shape.waits) + u32::from(rng.next() % 32);
            program.u8(address).ok_or(DataError { address })
        };
        if motion.done < last - 1 {
            *motion = Motion { done: motion.done + 1, wait: draw()? };
            continue;
        }
        if next.is_some() && program.is_super() {
            // Here the movement has ended even if it is too soon for the move.
            *motion = Motion { done: last, wait: BUTTON_WAIT };
        }
        let used = match buttons.pressed & shape.buttons {
            0 => buttons.released & shape.buttons,
            pressed => pressed,
        };
        if used == 0 {
            if next.is_some() {
                let wait = if shape.fixed_end { BUTTON_WAIT } else { draw()? };
                *motion = Motion { done: last, wait };
            }
        } else if ready(shape.special) == Readiness::Free || program.is_champion() {
            let ready = ready(shape.special);
            // Stronger buttons have to come sooner.
            let limit = input::strength(used) * 2;
            if program.is_super() {
                // A late one does not end the movement, and the others go on after a good one.
                let blocked = shape.special.shoots() && !fireball || followed.special.is_some();
                if limit > motion.wait || blocked {
                } else if ready == Readiness::Hurt {
                    followed.later = followed.later.or(Some((shape.special, used)));
                } else if ready == Readiness::Free {
                    (followed.button, followed.special) = (Some(used), Some(shape.special));
                    motion.done = 0;
                }
                continue;
            }
            let late = limit >= motion.wait;
            if !program.is_champion() {
                followed.button = Some(used);
            }
            if late {
                motion.done = 0;
            } else if shape.special.shoots() && !fireball {
            } else if ready == Readiness::Hurt {
                followed.later = followed.later.or(Some((shape.special, used)));
            } else if ready == Readiness::Free {
                followed.button = Some(used);
                followed.special = Some(shape.special);
                break;
            }
        }
    }
    Ok(followed)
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
                follow(
                    &program,
                    (&mut motions, &SHAPES),
                    buttons,
                    |_| Readiness::Free,
                    (true, None),
                    &mut rng,
                )
                .unwrap();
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
        let end = |pressed, free, fireball, wait| {
            let mut motions = [Motion::default(), Motion::default(), Motion { done: 3, wait }];
            let buttons = Buttons { held: pressed, pressed, ..Buttons::default() };
            let mut rng = Rng::POWER_ON;
            let free = if free { Readiness::Free } else { Readiness::Busy };
            let ends = follow(
                &program,
                (&mut motions, &SHAPES),
                buttons,
                |_| free,
                (fireball, None),
                &mut rng,
            )
            .unwrap();
            (ends.special, ends.button, motions[2].done)
        };
        let (high, low) = (input::HIGH_PUNCH, input::LOW_PUNCH);
        assert_eq!(end(high, true, true, 6), (Some(Special::Fireball), Some(high), 3));
        assert_eq!(end(high, true, true, 5), (None, Some(high), 0));
        assert_eq!(end(low, true, true, 2), (Some(Special::Fireball), Some(low), 3));
        assert_eq!(end(low, true, false, 2), (None, Some(low), 3));
        assert_eq!(end(low, false, true, 6), (None, None, 3));
        assert_eq!(end(input::LOW_KICK, true, true, 6), (None, None, 3));
    }

    #[test]
    fn in_super_a_movement_can_still_be_used_after_a_button_that_came_late() {
        let program = Program::super_game(vec![5; 0x7_3000]);
        let end = |pressed, ready, fireball, wait| {
            let mut motions = [Motion::default(), Motion::default(), Motion { done: 3, wait }];
            let buttons = Buttons { held: pressed, pressed, ..Buttons::default() };
            let ends = follow(
                &program,
                (&mut motions, &SHAPES),
                buttons,
                |_| ready,
                (fireball, None),
                &mut Rng::POWER_ON.clone(),
            )
            .unwrap();
            (ends.special, ends.later.is_some(), motions[2].done)
        };
        let high = input::HIGH_PUNCH;
        assert_eq!(end(high, Readiness::Free, true, 5), (Some(Special::Fireball), false, 0));
        assert_eq!(end(high, Readiness::Free, true, 4), (None, false, 3));
        assert_eq!(end(high, Readiness::Free, false, 9), (None, false, 3));
        assert_eq!(end(high, Readiness::Busy, true, 9), (None, false, 3));
        assert_eq!(end(high, Readiness::Hurt, true, 9), (None, true, 3));
    }

    #[test]
    fn one_player_does_not_have_all_the_movements() {
        let program = Program::super_game(vec![5; 0x7_3000]);
        let mut motions = [Motion::default(); 3];
        let buttons = Buttons { held: 4, mirrored: 4, ..Buttons::default() };
        let skipped = Some(SHAPES[2].special);
        let state = (&mut motions[..], &SHAPES[..]);
        let mut rng = Rng::POWER_ON;
        follow(&program, state, buttons, |_| Readiness::Free, (true, skipped), &mut rng).unwrap();
        assert_eq!(motions.map(|m| m.done), [1, 0, 0]);
    }
}
