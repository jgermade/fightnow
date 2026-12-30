//! Limbs that turn, for what moves too much to be found by [looking for it](super::motion).
//!
//! Somebody has looked at each of these drawings and said where a limb is and how it is turned. The limb is cut, turned
//! by its joints, and put over the rest, which is moved without it. The drawings come from the ROM: here there are only places
//! in them, counted from the point between the feet.

use super::art::{Art, FINE, LARGER, NOTHING, UNIT, sine};
use crate::checksum::crc32;
use alloc::vec::Vec;

type Point = (i32, i32);

/// A limb of two parts in a drawing.
struct Limb {
    /// Around what is from the body to the joint, and what is after it.
    parts: [&'static [Point]; 2],
    /// Where it is held from the body, and where it is bent.
    joints: [Point; 2],
    /// How both parts are turned, in tenths of a degree.
    angles: [i32; 2],
}

/// What was behind a limb.
struct Mend {
    around: &'static [Point],
    /// It takes what there is at the other side of this line, in halves of a point, and in these columns.
    line: i32,
    columns: Point,
}

/// A drawing whose limb is known.
struct Known {
    /// See [`mark`].
    mark: u32,
    limb: Limb,
    /// What goes away with it.
    gone: &'static [&'static [Point]],
    mend: Option<Mend>,
}

/// *Ryu* and *Ken* raise a leg for a kick: how they start, half of the way and at the top.
const KICK: [Known; 3] = [
    Known {
        mark: 0xE69B_4699,
        limb: Limb {
            parts: [
                &[
                    (-5, -38),
                    (0, -41),
                    (6, -47),
                    (13, -41),
                    (17, -26),
                    (16, -17),
                    (5, -14),
                    (-2, -27),
                ],
                &[
                    (4, -18),
                    (12, -27),
                    (20, -27),
                    (27, -13),
                    (34, -9),
                    (31, 3),
                    (15, 3),
                    (18, -5),
                    (20, -7),
                    (12, -8),
                ],
            ],
            joints: [(-1, -42), (9, -24)],
            angles: [610, 490],
        },
        gone: &[
            &[(-5, -38), (0, -41), (6, -47), (13, -41), (17, -26), (16, -17), (5, -14), (-2, -27)],
            &[
                (4, -18),
                (12, -27),
                (20, -27),
                (27, -13),
                (34, -9),
                (31, 3),
                (15, 3),
                (18, -5),
                (20, -7),
                (12, -8),
            ],
        ],
        mend: None,
    },
    Known {
        mark: 0xD4F2_40D9,
        limb: Limb {
            parts: [
                &[
                    (-25, -39),
                    (-21, -43),
                    (-8, -50),
                    (1, -42),
                    (-2, -37),
                    (-8, -31),
                    (-20, -29),
                    (-24, -23),
                    (-31, -25),
                    (-32, -30),
                ],
                &[
                    (-31, -29),
                    (-21, -31),
                    (-6, -29),
                    (5, -28),
                    (12, -17),
                    (13, -6),
                    (3, -6),
                    (2, -14),
                    (-9, -14),
                    (-20, -19),
                    (-29, -22),
                ],
            ],
            joints: [(-13, -44), (-26, -28)],
            angles: [1330, 220],
        },
        gone: &[&[(-8, -31), (60, -31), (60, -6), (-11, -6)]],
        mend: None,
    },
    Known {
        mark: 0x1DAE_4A9D,
        limb: Limb {
            parts: [KICK_THIGH, KICK_SHIN],
            joints: [(-26, -52), (-53, -61)],
            angles: [1997, 670],
        },
        gone: &[KICK_THIGH, KICK_SHIN],
        mend: Some(Mend {
            around: &[(-33, -58), (-35, -51), (-35, -43), (-18, -43), (-18, -58)],
            line: -87,
            columns: (-34, -20),
        }),
    },
];
const KICK_THIGH: &[Point] = &[
    (-59, -66),
    (-54, -70),
    (-46, -70),
    (-38, -65),
    (-32, -59),
    (-21, -55),
    (-20, -49),
    (-24, -46),
    (-34, -46),
    (-40, -49),
    (-47, -51),
    (-56, -55),
];
const KICK_SHIN: &[Point] = &[
    (-61, -58),
    (-59, -66),
    (-52, -64),
    (-47, -57),
    (-40, -50),
    (-34, -46),
    (-34, -41),
    (-36, -27),
    (-45, -27),
    (-45, -46),
    (-56, -46),
];

/// Each drawing is next to those that it can come from or go to.
const ALL: [&[Known]; 1] = [&KICK];

/// What a drawing is known by, in any palette and wherever its tiles are.
pub(super) fn mark(art: &Art) -> u32 {
    let points = art.dots.iter().enumerate().filter(|(_, dot)| **dot != NOTHING);
    let bytes: Vec<u8> = points
        .flat_map(|(i, dot)| {
            let (x, y) = ((i % art.width) as i32 + art.left, (i / art.width) as i32 + art.top);
            [x as u8, y as u8, (*dot & 0xF) as u8]
        })
        .collect();
    crc32(&bytes)
}

/// Whether the middle of a point is inside.
fn is_inside(around: &[Point], (x, y): Point) -> bool {
    let (x, y) = (2 * x + 1, 2 * y + 1);
    let mut is_inside = false;
    let mut last = around[around.len() - 1];
    for &one in around {
        let ((ax, ay), (bx, by)) = ((2 * last.0, 2 * last.1), (2 * one.0, 2 * one.1));
        if (ay > y) != (by > y) {
            // On which side of the edge it is, without dividing.
            let side = (x - ax) * (by - ay) - (bx - ax) * (y - ay);
            is_inside ^= (side < 0) == (by > ay);
        }
        last = one;
    }
    is_inside
}

/// Keeps the points that something is true for.
fn only(art: &Art, is_kept: impl Fn(Point) -> bool) -> Art {
    let point = |(i, dot): (usize, &u16)| {
        let place = ((i % art.width) as i32 + art.left, (i / art.width) as i32 + art.top);
        if is_kept(place) { *dot } else { NOTHING }
    };
    Art { dots: art.dots.iter().enumerate().map(point).collect(), ..*art }
}

impl Known {
    fn body(&self, art: &Art) -> Art {
        let is_gone = |place| self.gone.iter().any(|around| is_inside(around, place));
        let mut body = only(art, |place| !is_gone(place));
        let Some(mend) = &self.mend else { return body };
        for i in 0..body.dots.len() {
            let (x, y) = ((i % art.width) as i32 + art.left, (i / art.width) as i32 + art.top);
            if body.dots[i] == NOTHING && is_inside(mend.around, (x, y)) {
                body.dots[i] = art.get(x.clamp(mend.columns.0, mend.columns.1), mend.line - 1 - y);
            }
        }
        body
    }
}

/// The limb of two drawings.
pub(super) struct Limbs {
    known: [&'static Known; 2],
    /// Both parts, from each drawing.
    parts: [[Art; 2]; 2],
}

impl Limbs {
    /// If both drawings are known, their limbs and what there is without them.
    pub(super) fn find(drawings: &[Art; 2]) -> Option<(Self, [Art; 2])> {
        let marks = [0, 1].map(|i| mark(&drawings[i]));
        let known = ALL.iter().find_map(|all| {
            let place = |mark: u32| all.iter().position(|known| known.mark == mark);
            let (one, other) = (place(marks[0])?, place(marks[1])?);
            (one.abs_diff(other) == 1).then(|| [&all[one], &all[other]])
        })?;
        let part = |i: usize, j: usize| {
            let around = known[i].limb.parts[j];
            only(&drawings[i], |place| is_inside(around, place))
        };
        let parts = [0, 1].map(|i| [0, 1].map(|j| part(i, j)));
        Some((Self { known, parts }, [0, 1].map(|i| known[i].body(&drawings[i]))))
    }

    /// Puts the limb over the rest after a part of the way.
    pub(super) fn put(&self, over: &mut Art, (part, all): (i32, i32)) {
        let nearest = usize::from(2 * part > all);
        let limb = &self.known[nearest].limb;
        let limbs = [&self.known[0].limb, &self.known[1].limb];
        let between = |one: i32, other: i32| one + (other - one) * part / all;
        let angle = |i: usize| between(limbs[0].angles[i], limbs[1].angles[i]) - limb.angles[i];
        // The joints are in parts of a point.
        let hip = |get: fn(Point) -> i32| {
            between(get(limbs[0].joints[0]) * FINE, get(limbs[1].joints[0]) * FINE)
        };
        let hip = (hip(|one| one.0), hip(|one| one.1));
        let [held, bent] = limb.joints;
        let (x, y) = ((bent.0 - held.0) * FINE, (bent.1 - held.1) * FINE);
        let (cos, sin) = (sine(angle(0) + 900), sine(angle(0)));
        let knee = (hip.0 + (x * cos - y * sin) / UNIT, hip.1 + (x * sin + y * cos) / UNIT);
        for (i, to) in [(1, knee), (0, hip)] {
            let art = &self.parts[nearest][i];
            let turned = turned(art, limb.joints[i], to, angle(i));
            for (dot, part) in over.dots.iter_mut().zip(turned) {
                if part != NOTHING {
                    *dot = part;
                }
            }
        }
    }
}

/// Turns a drawing around a point, which goes to another place, in parts of a point.
fn turned(art: &Art, at: Point, to: Point, angle: i32) -> Vec<u16> {
    let (cos, sin) = (sine(angle + 900), sine(angle));
    const HALF: i32 = FINE / LARGER as i32 / 2;
    art.sampled(&art.larger(), |place| {
        let from = |at: usize, start: i32| (at as i32 + start) * FINE + HALF;
        let x = from(place % art.width, art.left) - to.0;
        let y = from(place / art.width, art.top) - to.1;
        let x_from = (at.0 - art.left) * FINE + (x * cos + y * sin) / UNIT;
        let y_from = (at.1 - art.top) * FINE + (y * cos - x * sin) / UNIT;
        // Nothing comes from so far.
        let is_in =
            |from: i32, size: usize| (-2 * FINE..size as i32 * FINE + 2 * FINE).contains(&from);
        (is_in(x_from, art.width) && is_in(y_from, art.height)).then_some([x_from, y_from, angle])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn a_point_is_inside_or_outside() {
        let around = [(0, 0), (4, 0), (4, 4), (0, 4)];
        let count =
            (-2..6).flat_map(|x| (-2..6).map(move |y| (x, y))).filter(|at| is_inside(&around, *at));
        assert_eq!(count.count(), 16);
        // The other way around it is the same.
        assert!(is_inside(&[(0, 4), (4, 4), (4, 0), (0, 0)], (1, 2)));
    }

    #[test]
    fn a_quarter_of_a_turn_changes_the_sides() {
        let mut dots = vec![NOTHING; 16 * 16];
        // A bar to the right of its joint, which is in the middle.
        (7..9).for_each(|y| (8..14).for_each(|x| dots[y * 16 + x] = 3));
        let art = Art { left: -8, top: -8, width: 16, height: 16, dots };
        let turned = Art { dots: turned(&art, (0, 0), (0, 0), 900), ..art };
        // It goes down from it.
        assert_eq!(
            [(-1, 0), (0, 5), (0, 6), (3, 0)].map(|(x, y)| turned.get(x, y)),
            [3, 3, NOTHING, NOTHING]
        );
    }

    #[test]
    fn a_limb_ends_as_in_each_drawing() {
        for known in ALL.iter().flat_map(|all| all.iter()) {
            assert!(known.gone.iter().chain(&known.limb.parts).all(|around| around.len() > 2));
            // Its joints are in it, or in its edge.
            for (part, (x, y)) in known.limb.parts.iter().zip(known.limb.joints) {
                let near = [(-2, 0), (2, 0), (0, -2), (0, 2), (0, 0)];
                assert!(near.iter().any(|(i, j)| is_inside(part, (x + i, y + j))), "{x} {y}");
            }
        }
    }
}
