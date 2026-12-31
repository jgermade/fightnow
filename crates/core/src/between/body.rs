//! Bodies that bend by their bones, for what changes too much from one drawing to the next one.
//!
//! Somebody has said where the bones are in both drawings. In between, each bone is turned and as long as it has to be, and the
//! nearest drawing is bent to be in the same place as they are: each point goes with the bones that are near it.

use super::{
    art::{Art, FINE, LARGER, NOTHING, UNIT, most_common},
    joints::{Bone, Part, Point},
};
use alloc::vec::Vec;

/// Where the joints of a body are: the ankle that is on the ground, its toe, knee and hip, the other hip, the middle of both, the
/// neck, the top of the head, and the shoulder, elbow, wrist and fist of the arm that is nearer.
pub(super) type Skeleton = [Point; 12];

/// How the joints of a body go one with the other.
pub(super) struct Rig {
    /// From which joint each one is held. It is itself for those that go on their own.
    pub(super) held_from: &'static [usize],
    /// The joints at the ends of each bone.
    bones: &'static [[usize; 2]],
    /// Those that are, from the joint that holds them, where the drawing has them: a foot does not turn while it is on the ground.
    kept: &'static [usize],
}

/// The joints of a [`Skeleton`]. The other leg and the other arm are apart.
const HALF: Rig = Rig {
    held_from: &[0, 0, 0, 2, 3, 3, 5, 6, 6, 8, 9, 10],
    bones: &[[3, 2], [2, 0], [0, 1], [5, 6], [6, 7], [8, 9], [9, 10], [10, 11], [4, 3]],
    kept: &[],
};

/// A whole body: after those of a [`Skeleton`], the ankle, the toe and the knee of the other leg, and the shoulder, the elbow and the
/// fist of the other arm.
pub(super) const WHOLE: Rig = Rig {
    held_from: &[0, 0, 0, 2, 3, 3, 5, 6, 6, 8, 9, 10, 12, 12, 12, 6, 15, 16],
    bones: &[
        [3, 2],
        [2, 0],
        [0, 1],
        [5, 6],
        [6, 7],
        [8, 9],
        [9, 10],
        [10, 11],
        [4, 3],
        [4, 14],
        [14, 12],
        [12, 13],
        [15, 16],
        [16, 17],
    ],
    kept: &[1, 13],
};

/// A whole body, with a leg that goes from the hip because it is in the air.
pub(super) const KICKING: Rig = Rig {
    held_from: &[0, 0, 0, 2, 3, 3, 5, 6, 6, 8, 9, 10, 14, 12, 4, 6, 15, 16],
    bones: WHOLE.bones,
    kept: &[1],
};

/// One that is crouching over a leg, and has the other one in front: the ankle and the toe of the first one, which stay on the ground,
/// its knee and hip, and the same as in the others up to the fist of the nearer arm. Then the knee, the ankle and the toe of the other
/// leg, and the shoulder, the elbow and the fist of the other arm.
pub(super) const CROUCHED: Rig = Rig {
    held_from: &[0, 1, 2, 2, 3, 3, 5, 6, 6, 8, 9, 10, 4, 13, 13, 6, 15, 16],
    bones: &[
        [3, 2],
        [2, 0],
        [0, 1],
        [5, 6],
        [6, 7],
        [8, 9],
        [9, 10],
        [10, 11],
        [4, 3],
        [4, 12],
        [12, 13],
        [13, 14],
        [15, 16],
        [16, 17],
    ],
    kept: &[0, 1, 14],
};

/// The bones of a body that is held from the middle: it is followed by the hip, the knee, the ankle and the toe of a leg, the same of the
/// other one, the neck, the top of the head, and the shoulder, the elbow, the wrist and the fist of each arm.
const FROM_MIDDLE: &[[usize; 2]] = &[
    [1, 2],
    [2, 3],
    [3, 4],
    [5, 6],
    [6, 7],
    [7, 8],
    [1, 5],
    [0, 9],
    [9, 10],
    [11, 12],
    [12, 13],
    [13, 14],
    [15, 16],
    [16, 17],
    [17, 18],
];

/// A whole body in the air.
pub(super) const FLYING: Rig = Rig {
    held_from: &[0, 0, 1, 2, 3, 0, 5, 6, 7, 0, 9, 9, 11, 12, 13, 9, 15, 16, 17],
    bones: FROM_MIDDLE,
    kept: &[],
};

/// The same with both feet on the ground.
pub(super) const GROUNDED: Rig = Rig {
    held_from: &[0, 1, 2, 3, 3, 5, 6, 7, 7, 0, 9, 9, 11, 12, 13, 9, 15, 16, 17],
    bones: FROM_MIDDLE,
    kept: &[4, 8],
};

/// The same with the first leg up.
pub(super) const LIFTED: Rig = Rig {
    held_from: &[0, 0, 1, 2, 3, 5, 6, 7, 7, 0, 9, 9, 11, 12, 13, 9, 15, 16, 17],
    bones: FROM_MIDDLE,
    kept: &[8],
};

/// Where the joints are at a point of the way, in hundredths of it.
pub(super) type Pose = (i32, Vec<Point>);

/// A drawing that is bent, with its joints.
pub(super) struct Source {
    /// Up to which hundredth of the way it is this one.
    pub(super) until: i32,
    pub(super) joints: Vec<Point>,
    pub(super) drawing: Art,
}

/// Some drawings of a body, with its bones.
pub(super) struct Body {
    rig: &'static Rig,
    /// The joints are in parts of a point.
    poses: Vec<Pose>,
    sources: Vec<(i32, Vec<Point>, Part)>,
    /// If the way goes from the last pose to the first one.
    is_back: bool,
    /// Something with the place and size of the drawings.
    like: Art,
    /// How far each drawing is bent, in hundredths of the way. What is between both is not seen.
    leap: [i32; 2],
}

impl Body {
    /// One that goes from a drawing to another one. `middle` is which of them it is bent from in the middle of the way.
    pub(super) fn new(bones: [Skeleton; 2], drawings: [Art; 2], middle: usize) -> Self {
        let like = Art { dots: Vec::new(), ..drawings[0] };
        let mut until = [if middle == 0 { 50 } else { 49 }, 100].into_iter();
        let source = |(joints, drawing): (&Skeleton, Art)| Source {
            until: until.next().unwrap_or(100),
            joints: joints.to_vec(),
            drawing,
        };
        let sources = bones.iter().zip(drawings).map(source).collect();
        let poses = [0, 100].into_iter().zip(bones.iter().map(|joints| joints.to_vec()));
        Self::through(&HALF, poses.collect(), sources, false, &like)
    }

    /// One that goes through some poses, from some drawings. It has the place and the size of `like`.
    pub(super) fn through(
        rig: &'static Rig,
        poses: Vec<Pose>,
        sources: Vec<Source>,
        is_back: bool,
        like: &Art,
    ) -> Self {
        let fine = |all: Vec<Point>| {
            all.into_iter().map(|(x, y)| (x * FINE, y * FINE)).collect::<Vec<_>>()
        };
        let source = |one: Source| (one.until, fine(one.joints), Part::new(&one.drawing));
        Self {
            rig,
            poses: poses.into_iter().map(|(at, joints)| (at, fine(joints))).collect(),
            sources: sources.into_iter().map(source).collect(),
            is_back,
            like: Art { dots: Vec::new(), ..*like },
            leap: [100, 0],
        }
    }

    /// The same without the middle of the way, for what turns too much to be bent so far: the first drawing goes as far as the first
    /// hundredth, and the other one comes from the second one.
    pub(super) fn leaping(self, leap: [i32; 2]) -> Self {
        Self { leap, ..self }
    }

    /// The same part of the way, from the first pose.
    fn in_order(&self, (part, all): (i32, i32)) -> (i32, i32) {
        (if self.is_back { all - part } else { part }, all)
    }

    /// The same part without what is not seen.
    fn leapt(&self, (part, all): (i32, i32)) -> (i32, i32) {
        let [last, first] = self.leap;
        let until = self.sources[0].0;
        if last > first {
            (part, all)
        } else if 100 * part <= until * all {
            (1000 * part * last / (until * all), 1000)
        } else {
            let after = 100 * part - until * all;
            (10 * after * (100 - first) / ((100 - until) * all) + 10 * first, 1000)
        }
    }

    /// Where the bones are after a part of the way from the first pose.
    fn bones_at(&self, (part, all): (i32, i32)) -> Vec<Point> {
        let (part, all) = self.leapt((part, all));
        let next = self.poses.iter().position(|pose| pose.0 * all >= 100 * part);
        let next = next.unwrap_or(self.poses.len() - 1).max(1);
        let [(first, one), (last, other)] = [&self.poses[next - 1], &self.poses[next]];
        let (part, all) = (100 * part - first * all, (last - first) * all);
        let between = |a: i32, b: i32| a + (b - a) * part / all;
        let mut now = one.clone();
        for (i, &from) in self.rig.held_from.iter().enumerate() {
            now[i] = if from == i {
                (between(one[i].0, other[i].0), between(one[i].1, other[i].1))
            } else {
                let bones = [one, other].map(|joints| Bone::new(joints[from], joints[i]));
                bones[0].between(bones[1], (part, all)).end(now[from])
            };
        }
        now
    }

    /// Puts what does not turn as it is in a drawing.
    fn keep(&self, now: &mut [Point], drawn: &[Point]) {
        for &joint in self.rig.kept {
            let from = self.rig.held_from[joint];
            now[joint] = if from == joint {
                drawn[joint]
            } else {
                let (at, held) = (drawn[joint], drawn[from]);
                (now[from].0 + at.0 - held.0, now[from].1 + at.1 - held.1)
            };
        }
    }

    /// What there is after a part of the way.
    pub(super) fn at(&self, progress: (i32, i32)) -> Art {
        let (part, all) = self.in_order(progress);
        // In the middle of the way the hundredths have to be right.
        let source = self.sources.iter().find(|one| 100 * part <= one.0 * all);
        let (_, joints, drawing) = source.unwrap_or(&self.sources[self.sources.len() - 1]);
        let mut now = self.bones_at((part, all));
        self.keep(&mut now, joints);
        let bend = Bend::new(self.rig, &now, joints);
        Art { dots: bent(&self.like, drawing, &bend), ..self.like }
    }

    /// Where something goes after a part of the way, from its place in each drawing.
    pub(super) fn held(&self, places: [Point; 2], progress: (i32, i32)) -> Point {
        let (part, all) = self.in_order(progress);
        let now = self.bones_at((part, all));
        let ends = [&self.poses[0].1, &self.poses[self.poses.len() - 1].1];
        let places = if self.is_back { [places[1], places[0]] } else { places };
        let [one, other] = [0, 1].map(|i| Bend::new(self.rig, ends[i], &now).to(places[i]));
        let between = |a: i32, b: i32| a + (b - a) * part / all;
        (between(one.0, other.0), between(one.1, other.1))
    }
}

/// How each bone goes from a place to another one.
struct Bend(Vec<[(Point, Bone, [i32; 2]); 2]>);

impl Bend {
    /// A bone without any length in one of them does not move anything.
    fn new(rig: &Rig, from: &[Point], to: &[Point]) -> Self {
        let is_there = |[first, last]: &&[usize; 2]| {
            [from, to].iter().all(|joints| joints[*first] != joints[*last])
        };
        let both = |[first, last]: &[usize; 2]| {
            [from, to].map(|joints| {
                let bone = Bone::new(joints[*first], joints[*last]);
                (joints[*first], bone, bone.turn())
            })
        };
        Self(rig.bones.iter().filter(is_there).map(both).collect())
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
    (0..like.width * like.height).map(point).collect()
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
    fn a_body_goes_through_a_pose_in_both_ways_and_its_toe_does_not_turn() {
        let [one, last] = [bones(4), bones(8)].map(|joints| joints.to_vec());
        // In between, all of it but the ankle is much more to the right.
        let away = one.iter().enumerate().map(|(i, at)| (at.0 + 9 * i32::from(i > 0), at.1));
        let away: Vec<Point> = away.collect();
        let rig: &Rig = &Rig { kept: &[1], ..HALF };
        let body = |is_back| {
            let sources = [(50, 46), (100, 56)].map(|(until, right)| Source {
                until,
                joints: if until == 50 { one.clone() } else { last.clone() },
                drawing: drawing(right),
            });
            let poses = vec![(0, one.clone()), (50, away.clone()), (100, last.clone())];
            Body::through(rig, poses, sources.into(), is_back, &drawing(46))
        };
        let top = |art: &Art| art.dots().filter(|dot| dot.1 < -36).map(|dot| dot.0).min().unwrap();
        let tops = [0, 2, 4].map(|part| top(&body(false).at((part, 4))));
        assert!(tops[1] >= tops[0] + 7 && tops[2] == tops[0], "{tops:?}");
        for part in 0..=6 {
            assert!(body(false).at((part, 6)).dots == body(true).at((6 - part, 6)).dots);
        }
        // The toe is as far from the ankle as in its drawing.
        let mut now = body(false).bones_at((2, 4));
        assert_ne!(now[1], (5 * FINE, 0));
        body(false).keep(&mut now, &body(false).sources[0].1);
        assert_eq!(now[1], (5 * FINE, 0));
    }

    #[test]
    fn a_bone_without_length_does_not_move_anything() {
        let mut from = bones(4).map(|(x, y)| (x * FINE, y * FINE));
        (9..12).for_each(|i| from[i] = from[8]);
        let mut to = from;
        (9..12).for_each(|i| to[i].0 += 40 * FINE);
        let place = (5 * FINE, -33 * FINE);
        let moved = Bend::new(&HALF, &from, &to).to(place);
        assert!((moved.0 - place.0).abs() < 4 && (moved.1 - place.1).abs() < 4, "{moved:?}");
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
