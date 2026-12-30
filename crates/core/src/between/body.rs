//! Bodies that bend by their bones, for what changes too much from one drawing to the next one.
//!
//! Somebody has said where the bones are in both drawings. In between, each bone is turned and as long as it has to be, and the
//! nearest drawing is bent to be in the same place as they are: each point goes with the bones that are near it.

use super::{
    art::{Art, FINE, LARGER, NOTHING, UNIT, most_common},
    joints::{Bone, Part, Point},
};
use alloc::vec::Vec;
use core::cmp::Ordering;

/// Where the joints of a body are: the ankle that is on the ground, its toe, knee and hip, the other hip, the middle of both, the
/// neck, the top of the head, and the shoulder, elbow, wrist and fist of the arm that is nearer.
pub(super) type Skeleton = [Point; 12];

/// From which joint each one is held, but for the first one.
const HELD_FROM: [usize; 12] = [0, 0, 0, 2, 3, 3, 5, 6, 6, 8, 9, 10];
/// The joints at the ends of each bone.
const BONES: [[usize; 2]; 9] =
    [[3, 2], [2, 0], [0, 1], [5, 6], [6, 7], [8, 9], [9, 10], [10, 11], [4, 3]];

/// Two drawings of a body, with its bones.
pub(super) struct Body {
    /// The joints are in parts of a point.
    bones: [Skeleton; 2],
    parts: [Part; 2],
    /// Something with the place and size of the drawings.
    like: Art,
    /// Which drawing it is bent from in the middle of the way.
    middle: usize,
}

impl Body {
    pub(super) fn new(bones: [Skeleton; 2], drawings: [Art; 2], middle: usize) -> Self {
        let bones = bones.map(|all| all.map(|(x, y)| (x * FINE, y * FINE)));
        let parts = drawings.each_ref().map(Part::new);
        let [like, _] = drawings;
        Self { bones, parts, like, middle }
    }

    /// Where the bones are after a part of the way.
    fn bones_at(&self, (part, all): (i32, i32)) -> Skeleton {
        let [one, other] = &self.bones;
        let between = |a: i32, b: i32| a + (b - a) * part / all;
        let mut now = *one;
        now[0] = (between(one[0].0, other[0].0), between(one[0].1, other[0].1));
        for i in 1..now.len() {
            let from = HELD_FROM[i];
            let bones = [one, other].map(|joints| Bone::new(joints[from], joints[i]));
            now[i] = bones[0].between(bones[1], (part, all)).end(now[from]);
        }
        now
    }

    /// What there is after a part of the way.
    pub(super) fn at(&self, progress: (i32, i32)) -> Art {
        let nearest = match (2 * progress.0).cmp(&progress.1) {
            Ordering::Less => 0,
            Ordering::Equal => self.middle,
            Ordering::Greater => 1,
        };
        let bend = Bend::new(&self.bones_at(progress), &self.bones[nearest]);
        Art { dots: bent(&self.like, &self.parts[nearest], &bend), ..self.like }
    }

    /// Where something goes after a part of the way, from its place in each drawing.
    pub(super) fn held(&self, places: [Point; 2], (part, all): (i32, i32)) -> Point {
        let now = self.bones_at((part, all));
        let [one, other] = [0, 1].map(|i| Bend::new(&self.bones[i], &now).to(places[i]));
        let between = |a: i32, b: i32| a + (b - a) * part / all;
        (between(one.0, other.0), between(one.1, other.1))
    }
}

/// How each bone goes from a place to another one.
struct Bend([[(Point, Bone, [i32; 2]); 2]; BONES.len()]);

impl Bend {
    fn new(from: &Skeleton, to: &Skeleton) -> Self {
        Self(BONES.map(|[first, last]| {
            [from, to].map(|joints| {
                let bone = Bone::new(joints[first], joints[last]);
                (joints[first], bone, bone.turn())
            })
        }))
    }

    /// Where a place goes: with all the bones, and much more with the nearest ones.
    fn to(&self, (x, y): Point) -> Point {
        const NEAR: i64 = 4 * (FINE * FINE) as i64;
        let (mut all, mut x_all, mut y_all) = (0, 0, 0);
        for [(from, bone, [cos, sin]), (to, other, [cos_to, sin_to])] in &self.0 {
            let (x, y) = (x - from.0, y - from.1);
            let along = (x * cos + y * sin) / UNIT;
            let side = (y * cos - x * sin) / UNIT;
            let inside = along.clamp(0, bone.length);
            let out = along - inside;
            let far = i64::from(out) * i64::from(out) + i64::from(side) * i64::from(side) + NEAR;
            let weight = (1 << 62) / (far * far);
            // It is stretched only between its ends.
            let along = inside * other.length / bone.length + out;
            let x = to.0 + (along * cos_to - side * sin_to) / UNIT;
            let y = to.1 + (along * sin_to + side * cos_to) / UNIT;
            all += weight;
            x_all += weight * i64::from(x);
            y_all += weight * i64::from(y);
        }
        ((x_all / all) as i32, (y_all / all) as i32)
    }
}

/// Draws a part bent. Where each point comes from is known in the corners of some cells, and what is in them is in between.
fn bent(like: &Art, part: &Part, bend: &Bend) -> Vec<u16> {
    /// The side of a cell.
    const SIDE: usize = 4;
    /// Half of the size of each part of a point.
    const ALL: i32 = 2 * (SIDE * LARGER) as i32;
    let across = like.width.div_ceil(SIDE) + 1;
    let down = like.height.div_ceil(SIDE) + 1;
    let corners: Vec<Point> = (0..across * down)
        .map(|i| {
            let at = |i: usize, start: i32| ((i * SIDE) as i32 + start) * FINE;
            bend.to((at(i % across, like.left), at(i / across, like.top)))
        })
        .collect();
    let frame = part.frame();
    let point = |place: usize| {
        let (column, row) = (place % like.width, place / like.width);
        let first = row / SIDE * across + column / SIDE;
        let around = [first, first + 1, first + across, first + across + 1].map(|i| corners[i]);
        let is_out = |get: fn(Point) -> i32, [least, most]: [i32; 2]| {
            around.iter().all(|at| get(*at) < least) || around.iter().all(|at| get(*at) > most)
        };
        if is_out(|at| at.0, frame[0]) || is_out(|at| at.1, frame[1]) {
            return NOTHING;
        }
        let mut parts = [NOTHING; LARGER * LARGER];
        for (i, dot) in parts.iter_mut().enumerate() {
            let inside = |at: usize, i: usize| (2 * (at % SIDE * LARGER + i) + 1) as i32;
            let (x, y) = (inside(column, i % LARGER), inside(row, i / LARGER));
            let between = |get: fn(Point) -> i32| {
                let [a, b, c, d] = around.map(get);
                let (up, low) = (a * (ALL - x) + b * x, c * (ALL - x) + d * x);
                (up * (ALL - y) + low * y).div_euclid(ALL * ALL)
            };
            *dot = part.get((between(|at| at.0), between(|at| at.1)));
        }
        most_common(&parts)
    };
    (0..like.dots.len()).map(point).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Somebody who stands with an arm to a side, whose length is given.
    fn bones(arm: i32) -> Skeleton {
        let body = [(0, 0), (5, 0), (0, -10), (0, -20), (-4, -20), (0, -21), (0, -35), (0, -45)];
        let arm = [(4, -34), (4 + arm, -34), (4 + 2 * arm, -34), (6 + 2 * arm, -34)];
        core::array::from_fn(|i| if i < 8 { body[i] } else { arm[i - 8] })
    }

    fn drawing(right: usize) -> Art {
        let mut dots = vec![NOTHING; 64 * 64];
        (12..56).for_each(|y| (28..36).for_each(|x| dots[y * 64 + x] = 1));
        (20..24).for_each(|y| (36..right).for_each(|x| dots[y * 64 + x] = 2));
        Art { left: -32, top: -55, width: 64, height: 64, dots }
    }

    #[test]
    fn a_body_is_the_same_at_both_ends() {
        let drawings = [drawing(46), drawing(56)];
        let body = Body::new([bones(4), bones(8)], drawings.clone(), 0);
        for (part, drawing) in [(0, &drawings[0]), (4, &drawings[1])] {
            let art = body.at((part, 4));
            let others = art.dots.iter().zip(&drawing.dots).filter(|(a, b)| a != b).count();
            assert!(others < 8, "{others}");
        }
    }

    #[test]
    fn an_arm_is_half_as_long_in_the_middle() {
        let body = Body::new([bones(4), bones(8)], [drawing(46), drawing(56)], 0);
        let right = |art: Art| art.dots().filter(|dot| dot.2 == 2).map(|dot| dot.0).max();
        let ends = [0, 2, 4].map(|part| right(body.at((part, 4))).unwrap());
        assert!((ends[0] + 3..=ends[0] + 7).contains(&ends[1]), "{ends:?}");
        assert!(ends[1] + 3 <= ends[2], "{ends:?}");
        // What is in the hand goes with it.
        let hand = body.held([(14 * FINE, -34 * FINE), (22 * FINE, -34 * FINE)], (2, 4));
        assert!((hand.0 - 18 * FINE).abs() < FINE, "{hand:?}");
    }
}
