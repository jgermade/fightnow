//! Keeps the players from overlapping (`0x7E516`).

use super::{Fighter, HurtPhase, State, fighter::Wall, hit};
use crate::{DataError, boxes::BoxKind, rom::Program};

/// What the players know about how they touch each other.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Contact {
    /// They were touching the last time that it was looked at.
    pub touching: bool,
    /// Somebody has been hit or held in this round.
    pub attacked: bool,
    /// Pixels that each one moved in the last step. In *Champion Edition*, 256 times them.
    pub moved: [i16; 2],
    /// The last time that they moved apart, the first one went to the right.
    first_at_right: bool,
}

/// Closer than this, who is at which side does not change.
const CLOSE: i16 = 0x18;

impl Contact {
    /// Moves the players apart, if they touch.
    pub fn separate(
        &mut self,
        program: &Program,
        one: &mut Fighter,
        two: &mut Fighter,
    ) -> Result<(), DataError> {
        self.touching = separate(program, (one, two), self)?;
        Ok(())
    }

    /// The computer does the same in the middle of a step, for one of them (`0x7E50A`).
    pub fn separate_from(
        &mut self,
        program: &Program,
        fighter: &mut Fighter,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if fighter.player == 0 {
            self.separate(program, fighter, opponent)
        } else {
            self.separate(program, opponent, fighter)
        }
    }

    /// Decides which way each player should face (`0x285C0`). Too close, nothing changes.
    pub fn update_sides(&self, one: &mut Fighter, two: &mut Fighter) {
        let distance = two.pixel_x() - one.pixel_x();
        if !(-CLOSE..=CLOSE).contains(&distance) {
            one.opponent_at_right = distance > 0;
            two.opponent_at_right = distance < 0;
        }
    }

    /// The same when the computer needs it, which decides it always (`0x2AF0`). In *Super Street Fighter II*
    /// it does not, too close (`0x3E56` there).
    pub fn face(&self, program: &Program, fighter: &mut Fighter, opponent: &mut Fighter) {
        let distance = opponent.pixel_x() - fighter.pixel_x();
        let far = !(-CLOSE..=CLOSE).contains(&distance);
        if program.is_super() && !far {
            return;
        }
        let first = fighter.player == 0;
        let at_right = if far || !self.touching {
            if first { distance >= 0 } else { distance > 0 }
        } else {
            first != self.first_at_right
        };
        (fighter.opponent_at_right, opponent.opponent_at_right) = (at_right, !at_right);
    }
}

fn separate(
    program: &Program,
    (one, two): (&mut Fighter, &mut Fighter),
    contact: &mut Contact,
) -> Result<bool, DataError> {
    let mut boxes = [None; 2];
    for (found, fighter) in boxes.iter_mut().zip([&*one, &*two]) {
        let index = fighter.pose.boxes[BoxKind::Push as usize];
        *found = fighter.boxes(program)?.get(program, BoxKind::Push, index)?;
    }
    let [Some(first), Some(second)] = boxes else { return Ok(false) };
    // How far the first player has to go to the left, or to the right if negative.
    let Some((overlap, _)) = hit::overlap((one.anchor(), first), (two.anchor(), second)) else {
        return Ok(false);
    };
    // The original keeps in the same byte that they are in the air and why. Its bits make the
    // first flight after a throw go only with other falls.
    let together = one.air_bits() & two.air_bits() != 0;
    let both_move = one.velocity.0 != 0 && two.velocity.0 != 0;
    match (one.wall, two.wall) {
        _ if !one.airborne && !two.airborne => {
            contact.share(one, two, overlap, program.is_champion())
        }
        (None, None) if together && both_move => {
            contact.share(one, two, overlap, program.is_champion());
        }
        // In the air the correction is gradual, but only in one direction.
        (one_wall, two_wall) => {
            let distance = overlap.max(-8);
            let away = |wall| if wall == Wall::Left { distance.abs() } else { -distance.abs() };
            // Which one goes, or both, and how far to the right the second one does, or to the left
            // the first one.
            let (goes, distance) = match (one_wall, two_wall) {
                (None, None) => (None, distance >> 1),
                (Some(wall), None) => (Some(1), away(wall)),
                (None, Some(wall)) => (Some(0), -away(wall)),
                // Both in the same corner: the one above leaves it.
                (Some(a), Some(b)) if a == b => {
                    let first = one.pixel_y() >= two.pixel_y();
                    if first { (Some(0), -away(a)) } else { (Some(1), away(a)) }
                }
                _ => return Ok(overlap != 0),
            };
            if goes != Some(0) {
                two.move_pixels(distance);
            }
            if goes != Some(1) {
                one.move_pixels(-distance);
            }
            contact.first_at_right = goes_to_right(goes, overlap, distance);
        }
    }
    Ok(overlap != 0)
}

/// Whether the first player ends at the right. If only that one goes, the original looks at the
/// overlap, and the other way around (`0x7E712`).
fn goes_to_right(goes: Option<usize>, overlap: i16, distance: i16) -> bool {
    if goes == Some(0) { overlap as i8 >= 0 } else { distance < 0 }
}

impl Fighter {
    /// In the first flight after a throw or a knockdown.
    pub(super) fn is_thrown_away(&self) -> bool {
        self.air_bits() & 0x80 != 0
    }

    fn air_bits(&self) -> u8 {
        match self.state {
            _ if !self.airborne => 0,
            State::Thrown(_) if self.tumble_phase <= 2 => 0xFE,
            State::Hurt(HurtPhase::Recoil) if self.tumble_phase <= 2 => 0xFF,
            // Not until the fall starts, one step after the hit.
            State::Defeated(_) if matches!(self.tumble_phase, 1 | 2) => 0xFF,
            _ => 1,
        }
    }
}

impl Contact {
    /// Moves each player half of the way. If it is odd, the last pixel is for the one that moved
    /// less. In *Champion Edition*, for nobody if they moved the same (`0x96350` there).
    fn share(&mut self, one: &mut Fighter, two: &mut Fighter, overlap: i16, champion: bool) {
        let half = overlap / 2;
        let rest = overlap % 2;
        self.first_at_right = half < 0;
        let same = self.moved[1].abs() == self.moved[0].abs();
        let rest = if champion && same { 0 } else { rest };
        if self.moved[1].abs() >= self.moved[0].abs() {
            two.move_pixels(half + rest);
            one.move_pixels(-half);
        } else {
            one.move_pixels(-half - rest);
            two.move_pixels(half);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        boxes::CollisionBox,
        fight::{KEN, RYU},
    };

    fn pair(one: i16, two: i16) -> [Fighter; 2] {
        [Fighter::ready(RYU, one, true), Fighter::ready(KEN, two, false)]
    }

    #[test]
    fn measures_the_overlap() {
        let own = CollisionBox { x: 4, y: 30, half_width: 20, half_height: 30 };
        // Facing each other, the boxes are 4 pixels behind each center.
        let overlap = |one, two| {
            let [one, two] = &pair(one, two);
            hit::overlap((one.anchor(), own), (two.anchor(), own)).map(|(x, _)| x)
        };
        assert_eq!(overlap(100, 131), Some(1));
        assert_eq!(overlap(100, 132), Some(0));
        assert_eq!(overlap(100, 133), None);
        assert_eq!(overlap(110, 100), Some(-38));
    }

    #[test]
    fn a_thrown_player_is_not_together_with_a_jumping_one() {
        let [mut jumping, mut thrown] = pair(100, 110);
        (jumping.airborne, thrown.airborne) = (true, true);
        jumping.state = State::Jump(super::super::JumpPhase::Air);
        thrown.state = State::Thrown(super::super::HurtPhase::Start);
        assert_eq!(jumping.air_bits() & thrown.air_bits(), 0);
        thrown.tumble_phase = 3; // after the first fall
        assert_ne!(jumping.air_bits() & thrown.air_bits(), 0);
    }

    #[test]
    fn the_odd_pixel_is_for_the_one_that_moved_less() {
        let result = |overlap, moved, champion| {
            let [mut one, mut two] = pair(100, 130);
            Contact { moved, ..Contact::default() }.share(&mut one, &mut two, overlap, champion);
            (one.pixel_x(), two.pixel_x())
        };
        assert_eq!(result(5, [3, 0], false), (97, 132));
        assert_eq!(result(5, [0, -3], false), (98, 133));
        assert_eq!(result(-5, [3, 0], false), (103, 128));
        // If both moved the same, *Champion Edition* gives it to nobody.
        assert_eq!(result(5, [3, -3], false), (98, 133));
        assert_eq!(result(5, [3, -3], true), (98, 132));
        assert_eq!(result(5, [3, 0], true), (97, 132));
    }

    #[test]
    fn the_side_is_the_other_way_around_if_only_the_first_one_goes() {
        assert!(goes_to_right(Some(0), 20, 20));
        assert!(!goes_to_right(Some(0), -8, 8));
        for goes in [None, Some(1)] {
            assert!(!goes_to_right(goes, 20, 20));
            assert!(goes_to_right(goes, -8, -8));
        }
    }
}
