//! Limbs that turn, for what moves too much to be found by [looking for it](super::motion).
//!
//! Somebody has looked at each of these drawings and said where a limb is and how it is turned. The limb is cut, turned
//! by its joints, and put over the rest, which is moved without it. The drawings come from the ROM: here there are only places
//! in them, counted from the point between the feet.

use super::{
    art::{Art, FINE, LARGER, NOTHING, UNIT, most_common, sine},
    motion::around,
};
use crate::checksum::crc32;
use alloc::{vec, vec::Vec};
use core::ops::Range;

mod known;

type Point = (i32, i32);

/// The points inside a line that goes through these ones.
type Area = &'static [Point];

/// A limb of two parts in a drawing, or a ribbon.
struct Limb {
    /// Around what is from the body to the joint, and what is after it. A ribbon can be too short to be seen.
    parts: Option<[Area; 2]>,
    /// Where it is held from the body, where it is bent, and its end.
    joints: [Point; 3],
    side: Side,
    /// Which pens are part of it, one in each bit.
    pens: u16,
}

impl Limb {
    const ALL: u16 = u16::MAX;
    /// The headband of *Ryu*. *Ken* does not have it.
    const RIBBON: u16 = 1 << 7 | 1 << 14;
    const BELT: u16 = 1;
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// In front of the body.
    Front,
    Behind,
    /// In front of the body, which keeps what there is in its place.
    Over,
}

/// What was behind a limb: the empty points take what there is in these columns and rows, from side to side.
struct Mend {
    around: Area,
    columns: Point,
    rows: Point,
}

/// A drawing whose limbs are known.
struct Known {
    /// See [`mark`].
    mark: u32,
    /// The same one with the head of *Ken*.
    ken: Option<u32>,
    limbs: &'static [Limb],
    /// What goes away with them.
    gone: &'static [Area],
    mends: &'static [Mend],
}

/// What a drawing is known by, in any palette and wherever its tiles are.
pub(super) fn mark(art: &Art) -> u32 {
    let bytes = art.dots().flat_map(|(x, y, dot)| [x as u8, y as u8, (dot & 0xF) as u8]);
    crc32(&bytes.collect::<Vec<u8>>())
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
fn only(art: &Art, is_kept: impl Fn(Point, u16) -> bool) -> Art {
    let point = |(i, dot): (usize, &u16)| {
        if *dot != NOTHING && is_kept(art.place(i), *dot & 0xF) { *dot } else { NOTHING }
    };
    Art { dots: art.dots.iter().enumerate().map(point).collect(), ..*art }
}

impl Known {
    /// What there is without the limbs.
    fn body(&self, art: &Art, limbs: &[&Limb]) -> Art {
        let is_gone = |place, pen| {
            self.gone.iter().any(|around| is_inside(around, place))
                || limbs
                    .iter()
                    .filter(|limb| limb.side != Side::Over)
                    .any(|limb| limb.has(place, pen))
        };
        let mut body = only(art, |place, pen| !is_gone(place, pen));
        clean(&mut body, art);
        for mend in self.mends {
            let before = body.clone();
            for (i, dot) in body.dots.iter_mut().enumerate().filter(|(_, dot)| **dot == NOTHING) {
                let (x, y) = before.place(i);
                if is_inside(mend.around, (x, y)) {
                    let x = x.clamp(mend.columns.0, mend.columns.1);
                    *dot = before.get(x, folded(y, mend.rows));
                }
            }
        }
        body
    }
}

impl Limb {
    fn has(&self, place: Point, pen: u16) -> bool {
        let is_in = |parts: &[Area; 2]| parts.iter().any(|around| is_inside(around, place));
        self.pens >> pen & 1 != 0 && self.parts.as_ref().is_some_and(is_in)
    }

    /// Whether a point is so near to where a limb is bent that it goes with both parts. Without it there would be a cut.
    fn is_bent_at(&self, (x, y): Point) -> bool {
        const AROUND: i32 = 7;
        let (x, y) = (x - self.joints[1].0, y - self.joints[1].1);
        self.pens == Self::ALL && x * x + y * y <= AROUND * AROUND
    }

    /// Where a joint is, in parts of a point.
    fn joint(&self, i: usize) -> Point {
        (self.joints[i].0 * FINE, self.joints[i].1 * FINE)
    }

    fn bone(&self, i: usize) -> Bone {
        Bone::new(self.joint(i), self.joint(i + 1))
    }
}

/// Goes from the first row to the last one and back, again and again.
fn folded(y: i32, (first, last): Point) -> i32 {
    let count = last - first;
    let at = (y - first).rem_euclid(2 * count);
    first + if at < count { at } else { 2 * count - 1 - at }
}

/// Takes away the few points that are left alone next to where a limb was.
fn clean(body: &mut Art, whole: &Art) {
    const FEW: usize = 40;
    let (width, count) = (body.width, body.dots.len());
    let mut is_seen = vec![false; count];
    for start in 0..count {
        if body.dots[start] == NOTHING || is_seen[start] {
            continue;
        }
        is_seen[start] = true;
        let mut piece = vec![start];
        let (mut next, mut is_cut) = (0, false);
        while next < piece.len() {
            for place in around(piece[next], width, count) {
                if body.dots[place] == NOTHING {
                    is_cut |= whole.dots[place] != NOTHING;
                } else if !is_seen[place] {
                    is_seen[place] = true;
                    piece.push(place);
                }
            }
            next += 1;
        }
        if is_cut && piece.len() < FEW {
            piece.iter().for_each(|place| body.dots[*place] = NOTHING);
        }
    }
}

/// How a part of a limb is turned, in tenths of a degree, and its length in parts of a point.
#[derive(Clone, Copy)]
struct Bone {
    angle: i32,
    length: i32,
}

impl Bone {
    fn new(from: Point, to: Point) -> Self {
        let (x, y) = (to.0 - from.0, to.1 - from.1);
        let to_side = |angle: &i32| (y * sine(angle + 900) - x * sine(*angle)).abs();
        let is_ahead = |angle: &i32| x * sine(angle + 900) + y * sine(*angle) > 0;
        // First from far, and then around the best one.
        let find = |all: Range<i32>, step| {
            all.step_by(step).filter(is_ahead).min_by_key(to_side).unwrap_or(0)
        };
        let near = find(0..3600, 60);
        let angle = find(near - 60..near + 61, 1).rem_euclid(3600);
        Self { angle, length: (x * x + y * y).isqrt().max(1) }
    }

    /// Where it ends.
    fn end(self, from: Point) -> Point {
        let along = |sine: i32| self.length * sine / UNIT;
        (from.0 + along(sine(self.angle + 900)), from.1 + along(sine(self.angle)))
    }
}

/// What is cut from a drawing.
struct Part {
    art: Art,
    /// The same points, four times larger.
    larger: Vec<u16>,
}

impl Part {
    fn new(whole: &Art) -> Self {
        // Only the place where there is something.
        let art = Art::together(whole, whole).map_or_else(|| whole.clone(), |[art, _]| art);
        Self { larger: art.larger(), art }
    }
}

/// A limb in one of the two drawings.
struct Held {
    limb: &'static Limb,
    bones: [Bone; 2],
    parts: Option<[Part; 2]>,
}

/// The limbs of two drawings.
pub(super) struct Limbs {
    all: Vec<[Held; 2]>,
}

impl Limbs {
    /// If both drawings are known, their limbs and what there is without them.
    pub(super) fn find(drawings: &[Art; 2]) -> Option<(Self, [Art; 2])> {
        let marks = [0, 1].map(|i| mark(&drawings[i]));
        let find =
            |mark: u32| known::ALL.iter().find(|one| one.mark == mark || one.ken == Some(mark));
        let known = [find(marks[0])?, find(marks[1])?];
        let pair = [known[0].mark, known[1].mark];
        if !known::PAIRS.iter().any(|one| *one == pair || [one[1], one[0]] == pair) {
            return None;
        }
        let is_ryu = known[0].mark == marks[0];
        let limbs = [0, 1].map(|i| {
            let limbs = known[i].limbs.iter();
            limbs.filter(|limb| is_ryu || limb.pens != Limb::RIBBON).collect::<Vec<_>>()
        });
        let held = |i: usize, limb: &'static Limb| {
            let part = |around: Area| {
                let is_part = |place, pen| {
                    limb.has(place, pen) && (is_inside(around, place) || limb.is_bent_at(place))
                };
                Part::new(&only(&drawings[i], is_part))
            };
            Held {
                limb,
                bones: [0, 1].map(|j| limb.bone(j)),
                parts: limb.parts.map(|parts| parts.map(part)),
            }
        };
        let pairs = limbs[0].iter().zip(&limbs[1]);
        let all = pairs.map(|(one, other)| [held(0, one), held(1, other)]).collect();
        Some((Self { all }, [0, 1].map(|i| known[i].body(&drawings[i], &limbs[i]))))
    }

    /// Puts the limbs with the rest after a part of the way. If the rest does not move, they are held where it is.
    pub(super) fn put(&self, over: &mut Art, (part, all): (i32, i32), is_moving: bool) {
        let nearest = usize::from(2 * part > all);
        let between = |one: i32, other: i32| one + (other - one) * part / all;
        for both in &self.all {
            let joint = |i: usize| both.each_ref().map(|held| held.limb.joint(i));
            let [one, other] = joint(0);
            let hip = if is_moving {
                (between(one.0, other.0), between(one.1, other.1))
            } else {
                [one, other][nearest]
            };
            let mut bones = [0, 1].map(|i| {
                let [one, other] = both.each_ref().map(|held| held.bones[i]);
                // The short way around.
                let turn = (other.angle - one.angle + 1800).rem_euclid(3600) - 1800;
                Bone {
                    angle: one.angle + turn * part / all,
                    length: between(one.length, other.length),
                }
            });
            let mut knee = bones[0].end(hip);
            // A foot that is on the ground does not go into it.
            let ground = joint(2).map(|foot| foot.1);
            let below = bones[1].end(knee).1 - ground[0].max(ground[1]);
            if below > 0 && ground.iter().all(|foot| *foot > -8 * FINE) {
                knee.1 -= below;
                bones[0] = Bone::new(hip, knee);
            }
            let Some(from) = from(both, &bones, nearest) else { continue };
            let Some(parts) = &both[from].parts else { continue };
            let (held, is_behind) = (&both[from], both[from].limb.side == Side::Behind);
            // What is held from the body is in front of what is after it.
            for i in if is_behind { [0, 1] } else { [1, 0] } {
                let at = (held.limb.joint(i), held.bones[i]);
                let turned = turned(over, &parts[i], at, ([hip, knee][i], bones[i]));
                for (dot, part) in over.dots.iter_mut().zip(turned) {
                    if part != NOTHING && !(is_behind && *dot != NOTHING) {
                        *dot = part;
                    }
                }
            }
        }
    }
}

/// From which drawing a limb is taken: from the nearest one, but not if it had to be much longer than it is there.
fn from(both: &[Held; 2], bones: &[Bone; 2], nearest: usize) -> Option<usize> {
    let is_long = |which: usize| {
        let mut all = both[which].bones.iter().zip(bones);
        all.any(|(one, now)| 2 * now.length > 3 * one.length)
    };
    let is_there = |which: usize| both[which].parts.is_some();
    let other = 1 - nearest;
    let from = if is_long(nearest) && !is_long(other) { other } else { nearest };
    [from, 1 - from].into_iter().find(|which| is_there(*which))
}

/// Turns a part around a joint, which goes to another place, and makes it as long as it has to be.
fn turned(
    like: &Art,
    Part { art, larger }: &Part,
    (at, bone): (Point, Bone),
    (to, now): (Point, Bone),
) -> Vec<u16> {
    const PART: i32 = FINE / LARGER as i32;
    let (cos, sin) = (sine(now.angle + 900), sine(now.angle));
    let (cos_from, sin_from) = (sine(bone.angle + 900), sine(bone.angle));
    let (width, height) = ((art.width * LARGER) as i32, (art.height * LARGER) as i32);
    let from = |x: i32, y: i32| {
        // How far along the part it is, and how far from its middle.
        let along = (x * cos + y * sin) / UNIT * bone.length / now.length;
        let side = (y * cos - x * sin) / UNIT;
        let x = at.0 + (along * cos_from - side * sin_from) / UNIT - art.left * FINE;
        let y = at.1 + (along * sin_from + side * cos_from) / UNIT - art.top * FINE;
        (x.div_euclid(PART), y.div_euclid(PART))
    };
    let point = |x: i32, y: i32| {
        let mut parts = [NOTHING; LARGER * LARGER];
        for (i, part) in parts.iter_mut().enumerate() {
            let inside = |at: usize| at as i32 * PART + PART / 2;
            let (x, y) = from(x + inside(i % LARGER), y + inside(i / LARGER));
            if (0..width).contains(&x) && (0..height).contains(&y) {
                *part = larger[(y * width + x) as usize];
            }
        }
        most_common(&parts)
    };
    // Only where its corners go there can be something.
    let corner = |i: usize| {
        let x = (art.left + if i & 1 == 0 { 0 } else { art.width as i32 }) * FINE - at.0;
        let y = (art.top + if i & 2 == 0 { 0 } else { art.height as i32 }) * FINE - at.1;
        let along = (x * cos_from + y * sin_from) / UNIT * now.length / bone.length;
        let side = (y * cos_from - x * sin_from) / UNIT;
        [
            (to.0 + (along * cos - side * sin) / UNIT) / FINE - like.left,
            (to.1 + (along * sin + side * cos) / UNIT) / FINE - like.top,
        ]
    };
    let corners = [0, 1, 2, 3].map(corner);
    let reach = |axis: usize, size: usize| {
        let all = corners.map(|corner| corner[axis]);
        let inside = |at: i32| at.clamp(0, size as i32) as usize;
        let least = all.iter().fold(i32::MAX, |least, at| least.min(*at));
        let most = all.iter().fold(i32::MIN, |most, at| most.max(*at));
        inside(least - 2)..inside(most + 3)
    };
    let mut dots = vec![NOTHING; like.dots.len()];
    for row in reach(1, like.height) {
        for column in reach(0, like.width) {
            let (x, y) = (like.left + column as i32, like.top + row as i32);
            dots[row * like.width + column] = point(x * FINE - to.0, y * FINE - to.1);
        }
    }
    dots
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let bone = |angle, length| Bone { angle, length: length * FINE };
        let turn = |now| {
            let dots = turned(&art, &Part::new(&art), ((0, 0), bone(0, 6)), ((0, 0), now));
            Art { dots, ..art.clone() }
        };
        // It goes down from it, and then it is half as long too.
        let points = [(-1, 0), (0, 2), (0, 5), (0, 6), (3, 0)];
        let get = |art: Art| points.map(|(x, y)| art.get(x, y));
        assert_eq!(get(turn(bone(900, 6))), [3, 3, 3, NOTHING, NOTHING]);
        assert_eq!(get(turn(bone(900, 3))), [3, 3, NOTHING, NOTHING, NOTHING]);
    }

    #[test]
    fn the_angle_and_the_length_come_from_the_joints() {
        let joints = [(0, 0), (-10, 0), (-7, 4)];
        let limb = Limb { parts: None, joints, side: Side::Front, pens: Limb::ALL };
        let [one, other] = [limb.bone(0), limb.bone(1)];
        assert_eq!((one.angle, one.length), (1800, 10 * FINE));
        assert!((other.angle - 531).abs() < 5, "{}", other.angle);
        assert_eq!(other.length, 5 * FINE);
    }

    #[test]
    fn rows_are_repeated_from_side_to_side() {
        let rows: Vec<i32> = (-3..7).map(|y| folded(y, (0, 3))).collect();
        assert_eq!(rows, [2, 1, 0, 0, 1, 2, 2, 1, 0, 0]);
    }

    #[test]
    fn what_a_limb_leaves_alone_goes_away() {
        let mut whole = Art { left: 0, top: 0, width: 32, height: 16, dots: vec![NOTHING; 512] };
        // One long line, and something small that was never next to a limb.
        whole.dots[32..64].fill(1);
        whole.dots[320] = 2;
        let mut body = whole.clone();
        body.dots[40] = NOTHING;
        clean(&mut body, &whole);
        assert_eq!(body.dots().map(|dot| dot.2).collect::<Vec<_>>(), [2]);
    }

    #[test]
    fn every_known_limb_can_be_used() {
        for pair in known::PAIRS {
            let known = pair.map(|mark| known::ALL.iter().find(|one| one.mark == mark).unwrap());
            // The same limbs are in both.
            assert_eq!(known[0].limbs.len(), known[1].limbs.len());
            for (one, other) in known[0].limbs.iter().zip(known[1].limbs) {
                assert_eq!(one.pens, other.pens);
                assert!(one.parts.is_some() || other.parts.is_some());
            }
        }
        for known in known::ALL {
            assert!(known::PAIRS.iter().flatten().any(|mark| *mark == known.mark));
            let parts = known.limbs.iter().filter_map(|limb| limb.parts).flatten();
            let mends = known.mends.iter().map(|mend| mend.around);
            assert!(parts.chain(mends).chain(known.gone.iter().copied()).all(|one| one.len() > 2));
            assert!(known.mends.iter().all(|mend| mend.rows.0 < mend.rows.1));
        }
    }
}
