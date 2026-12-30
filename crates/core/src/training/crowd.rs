//! The people who look in the square of the city. Each one goes on by themself: they cheer, clap and jump.

use crate::png::Picture;
use alloc::{vec, vec::Vec};

/// How large each pose is in their picture, which has a row for each person.
const SIZE: [usize; 2] = [72, 88];
const POSES: usize = 6;
/// The poses, in the order of the picture.
const STILL: usize = 0;
const READY: usize = 1;
const CHEER: usize = 2;
const JUMP: usize = 3;
const AGAIN: usize = 4;
const LAST: usize = 5;

/// What somebody does for some steps.
type Part = (usize, u32);
/// Each one does all of one of these, and starts again.
const DOINGS: [&[Part]; 5] = [
    &[(READY, 14), (JUMP, HOP), (READY, 8), (JUMP, HOP), (AGAIN, 16), (CHEER, 40), (STILL, 50)],
    &[(READY, 9), (AGAIN, 7), (READY, 9), (AGAIN, 7), (READY, 9), (AGAIN, 7), (LAST, 44)],
    &[(CHEER, 18), (LAST, 14), (CHEER, 18), (LAST, 14), (READY, 10), (JUMP, HOP), (AGAIN, 30)],
    &[(STILL, 70), (READY, 22), (CHEER, 34), (AGAIN, 18), (LAST, 36), (READY, 12)],
    &[(AGAIN, 12), (JUMP, HOP), (AGAIN, 10), (JUMP, HOP), (AGAIN, 10), (JUMP, HOP), (LAST, 48)],
];
/// Steps in the air.
const HOP: u32 = 24;
/// How high they go, for each two steps. The picture of the jump already has their feet up.
const HEIGHTS: [i32; HOP as usize / 2] = [0, 3, 6, 8, 9, 10, 10, 9, 8, 6, 3, 0];

/// Who is there, by the row of their picture, and the column of their middle. First those who are behind.
const BEHIND: [(usize, i32); 16] = [
    (12, 14),
    (18, 50),
    (3, 88),
    (17, 124),
    (7, 162),
    (13, 200),
    (0, 236),
    (10, 270),
    (16, 624),
    (9, 660),
    (5, 698),
    (2, 734),
    (19, 772),
    (11, 808),
    (15, 846),
    (6, 882),
];
const AHEAD: [(usize, i32); 16] = [
    (1, 32),
    (5, 70),
    (14, 106),
    (8, 143),
    (11, 181),
    (4, 218),
    (19, 253),
    (15, 288),
    (13, 606),
    (3, 642),
    (10, 679),
    (18, 716),
    (0, 753),
    (17, 790),
    (4, 827),
    (8, 864),
];
/// The rows of the room where the feet of each line are.
const FEET: [i32; 2] = [181, 188];

/// All of them, as they are at that time, in a picture of that size.
pub(super) fn draw(people: &Picture, [width, height]: [usize; 2], time: u32) -> Picture {
    let mut pens = vec![0; width * height];
    for (line, feet) in [&BEHIND, &AHEAD].into_iter().zip(FEET) {
        for (place, &(who, middle)) in line.iter().enumerate() {
            let (pose, up) = doing(who, time + 37 * (place as u32 + feet as u32));
            let left = middle - SIZE[0] as i32 / 2;
            let top = feet - up - SIZE[1] as i32;
            for y in 0..SIZE[1] {
                let row = (who * SIZE[1] + y) * people.width + pose * SIZE[0];
                let Some(own) = people.pens.get(row..row + SIZE[0]) else { continue };
                let Some(to) = usize::try_from(top + y as i32).ok().filter(|to| *to < height)
                else {
                    continue;
                };
                for (x, pen) in own.iter().enumerate().filter(|(_, pen)| **pen != 0) {
                    let column = left + x as i32;
                    if (0..width as i32).contains(&column) {
                        pens[to * width + column as usize] = *pen;
                    }
                }
            }
        }
    }
    Picture { width, height, colors: people.colors.clone(), pens }
}

/// The pose of somebody, and how high they are.
fn doing(who: usize, time: u32) -> (usize, i32) {
    let parts: Vec<Part> = DOINGS[(who * 3 + who / 5) % DOINGS.len()].to_vec();
    let mut left = time % parts.iter().map(|(_, steps)| steps).sum::<u32>();
    for (pose, steps) in parts {
        if left < steps {
            // They bend a bit when they change.
            const BENDS: u32 = 3;
            let up = if pose == JUMP {
                HEIGHTS[left as usize / 2]
            } else {
                -i32::from(left < BENDS && pose != STILL)
            };
            return (pose, up);
        }
        left -= steps;
    }
    (STILL, 0)
}

const _: () = assert!(LAST + 1 == POSES);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everybody_moves_and_comes_back_to_the_floor() {
        for who in 0..20 {
            let all: Vec<_> = (0..600).map(|time| doing(who, time)).collect();
            assert!((1..POSES).filter(|pose| all.iter().any(|one| one.0 == *pose)).count() >= 3);
            // Nobody goes up or down more than a bit at once.
            assert!(all.windows(2).all(|two| (two[0].1 - two[1].1).abs() <= 3));
            assert!(all.iter().all(|(pose, up)| *pose == JUMP || *up <= 0));
        }
    }

    #[test]
    fn those_who_are_together_are_not_the_same() {
        for (behind, ahead) in BEHIND.chunks(8).zip(AHEAD.chunks(8)) {
            let mut all: Vec<_> = behind.iter().chain(ahead).map(|(who, _)| *who).collect();
            all.sort_unstable();
            all.dedup();
            assert_eq!(all.len(), 16);
            assert!(all.iter().all(|who| *who < 20));
        }
    }
}
