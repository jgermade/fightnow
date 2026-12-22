//! Keeps the players from overlapping (`0x7E516`).

use super::{Fighter, fighter::Wall};
use crate::{
    DataError,
    boxes::{BoxKind, BoxTable, CollisionBox},
    rom::Program,
};

/// How far the first player has to go to the left, or to the right if negative, for the
/// boxes to stop overlapping. They also touch when only their edges do.
fn overlap(fighters: &[Fighter; 2], boxes: [CollisionBox; 2]) -> Option<i16> {
    let [one, two] = fighters;
    let center = |fighter: &Fighter, own: CollisionBox| {
        (fighter.pixel_x() + fighter.mirrored(own.x), fighter.pixel_y() + own.y)
    };
    let (a, b) = (center(one, boxes[0]), center(two, boxes[1]));
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    let width = boxes[0].half_width + boxes[1].half_width;
    let height = boxes[0].half_height + boxes[1].half_height;
    if dx.abs() > width || dy.abs() > height {
        return None;
    }
    Some(if dx < 0 { dx + width } else { dx - width })
}

/// Moves the players apart. `moved` is how many pixels each one moved in this step.
pub(super) fn separate(
    program: &Program,
    fighters: &mut [Fighter; 2],
    moved: [i16; 2],
) -> Result<(), DataError> {
    let mut boxes = [None; 2];
    for (found, fighter) in boxes.iter_mut().zip(&*fighters) {
        let index = fighter.pose.boxes[BoxKind::Push as usize];
        *found = BoxTable::for_character(program, fighter.character.index)?.get(
            program,
            BoxKind::Push,
            index,
        )?;
    }
    let [Some(one), Some(two)] = boxes else { return Ok(()) };
    let Some(overlap) = overlap(fighters, [one, two]) else { return Ok(()) };
    let [one, two] = fighters;
    let both_move = one.velocity.0 != 0 && two.velocity.0 != 0;
    match (one.wall, two.wall) {
        _ if !one.airborne && !two.airborne => share(one, two, overlap, moved),
        (None, None) if one.airborne && two.airborne && both_move => {
            share(one, two, overlap, moved);
        }
        // In the air the correction is gradual, but only in one direction.
        (one_wall, two_wall) => {
            let distance = overlap.max(-8);
            let away = |wall| if wall == Wall::Left { distance.abs() } else { -distance.abs() };
            match (one_wall, two_wall) {
                (None, None) => {
                    two.move_pixels(distance >> 1);
                    one.move_pixels(-(distance >> 1));
                }
                (Some(wall), None) => two.move_pixels(away(wall)),
                (None, Some(wall)) => one.move_pixels(away(wall)),
                // Both in the same corner: the one above leaves it.
                (Some(a), Some(b)) if a == b => {
                    if one.pixel_y() >= two.pixel_y() { one } else { two }.move_pixels(away(a));
                }
                _ => {}
            }
        }
    }
    Ok(())
}

/// Moves each player half of the way. If it is odd, the last pixel is for the one that moved
/// less.
fn share(one: &mut Fighter, two: &mut Fighter, overlap: i16, moved: [i16; 2]) {
    let half = overlap / 2;
    let rest = overlap % 2;
    if moved[1].abs() >= moved[0].abs() {
        two.move_pixels(half + rest);
        one.move_pixels(-half);
    } else {
        one.move_pixels(-half - rest);
        two.move_pixels(half);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{KEN, RYU};

    fn pair(one: i16, two: i16) -> [Fighter; 2] {
        [Fighter::ready(RYU, one, true), Fighter::ready(KEN, two, false)]
    }

    #[test]
    fn measures_the_overlap() {
        let own = CollisionBox { x: 4, y: 30, half_width: 20, half_height: 30 };
        // Facing each other, the boxes are 4 pixels behind each center.
        let overlap = |one, two| overlap(&pair(one, two), [own, own]);
        assert_eq!(overlap(100, 131), Some(1));
        assert_eq!(overlap(100, 132), Some(0));
        assert_eq!(overlap(100, 133), None);
        assert_eq!(overlap(110, 100), Some(-38));
    }

    #[test]
    fn the_odd_pixel_is_for_the_one_that_moved_less() {
        let result = |overlap, moved| {
            let [mut one, mut two] = pair(100, 130);
            share(&mut one, &mut two, overlap, moved);
            (one.pixel_x(), two.pixel_x())
        };
        assert_eq!(result(5, [3, 0]), (97, 132));
        assert_eq!(result(5, [0, -3]), (98, 133));
        assert_eq!(result(-5, [3, 0]), (103, 128));
    }
}
