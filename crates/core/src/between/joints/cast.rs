//! The other fighters. Their drawings are bent whole, as those of [the blows that turn](super::turns).
//!
//! Each drawing is measured once, and each pair only says until where of the way the first one is seen, and how far each one can be
//! bent before what turns is not where it should.

use super::Point;
use crate::between::{
    art::Art,
    body::{Body, GROUNDED, Source},
};
use alloc::{boxed::Box, vec, vec::Vec};

mod blanka;
mod honda;

/// The joints of a drawing: the middle of the body, the hip, the knee, the ankle and the toe of the nearer leg and of the other one,
/// the neck, the top of the head, and the shoulder, the elbow, the wrist and the fist of the nearer arm and of the other one. A limb that
/// is not seen has all of them in the same place.
type Joints = [(i16, i16); 19];

/// Where the middle of the body and the neck are in them.
const MIDDLE: usize = 0;
const NECK: usize = 9;
/// Where each limb begins in them, and where it is held.
const LIMBS: [(usize, usize); 4] = [(1, MIDDLE), (5, MIDDLE), (11, NECK), (15, NECK)];

/// The way between two drawings, which is the same back.
struct Way {
    pair: [u32; 2],
    /// Until which hundredth of the way it is the first one.
    until: i32,
    /// How far each one is bent, as in [`Body::leaping`].
    leap: [i32; 2],
    /// Where the joints are at some hundredths, if they do not go by the short way.
    poses: &'static [(i32, Joints)],
}

struct Fighter {
    drawings: &'static [(u32, Joints)],
    ways: &'static [Way],
}

const CAST: &[Fighter] = &[blanka::BLANKA, honda::HONDA];

/// From a drawing to another one, bent all the way until the same place.
const fn way(from: u32, to: u32, until: i32) -> Way {
    Way { pair: [from, to], until, leap: [100, 0], poses: &[] }
}

/// The same without the middle of the way.
const fn leap(from: u32, to: u32, until: i32, last: i32, first: i32) -> Way {
    Way { pair: [from, to], until, leap: [last, first], poses: &[] }
}

/// The body that goes from a drawing to another one, if both are known.
pub(super) fn find(marks: [u32; 2], drawings: &[Art; 2]) -> Option<Box<Body>> {
    let back = [marks[1], marks[0]];
    let is_way = |way: &&Way| way.pair == marks || way.pair == back;
    let (fighter, way) =
        CAST.iter().find_map(|one| one.ways.iter().find(is_way).map(|way| (one, way)))?;
    let is_back = way.pair != marks;
    let joints = |mark: u32| {
        let drawing = fighter.drawings.iter().find(|drawing| drawing.0 == mark);
        drawing.map(|drawing| points(&drawing.1))
    };
    let [first, last] = [joints(way.pair[0])?, joints(way.pair[1])?];
    let mut poses = vec![(0, folded(&last, &first))];
    poses.extend(way.poses.iter().map(|(at, joints)| (*at, points(joints))));
    poses.push((100, folded(&first, &last)));
    let source = |until, joints, which: usize| {
        let drawing = drawings[which ^ usize::from(is_back)].clone();
        Source { until, joints, drawing }
    };
    let sources = vec![source(way.until, first, 0), source(100, last, 1)];
    let like = drawings[0].with_room();
    Some(Box::new(Body::through(&GROUNDED, poses, sources, is_back, &like).leaping(way.leap)))
}

fn points(joints: &Joints) -> Vec<Point> {
    joints.iter().map(|(x, y)| (i32::from(*x), i32::from(*y))).collect()
}

/// The joints of a drawing, with each limb that is not seen there but is seen in the other one inside of the body: it goes behind it.
fn folded(other: &[Point], joints: &[Point]) -> Vec<Point> {
    let mut all = joints.to_vec();
    let is_seen = |joints: &[Point], first: usize| {
        joints[first..first + 4].iter().any(|joint| *joint != joints[first])
    };
    let middle = |a: Point, b: Point| ((a.0 + b.0).div_euclid(2), (a.1 + b.1).div_euclid(2));
    let inside = middle(joints[MIDDLE], joints[NECK]);
    for (first, held) in LIMBS {
        if is_seen(other, first) && !is_seen(joints, first) {
            let (at, from, to) = (other[first], other[held], joints[held]);
            let start = (at.0 + to.0 - from.0, at.1 + to.1 - from.1);
            let limb = [start, middle(start, inside), inside, (inside.0 + 4, inside.1 + 4)];
            all[first..first + 4].copy_from_slice(&limb);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_in_the_tables_can_be_used() {
        for fighter in CAST {
            let count = |mark: u32| fighter.drawings.iter().filter(|one| one.0 == mark).count();
            for (mark, _) in fighter.drawings {
                assert_eq!(count(*mark), 1, "{mark:x}");
                assert!(fighter.ways.iter().any(|way| way.pair.contains(mark)), "{mark:x}");
            }
            for (i, way) in fighter.ways.iter().enumerate() {
                assert!(way.pair.iter().all(|mark| count(*mark) == 1), "{:x?}", way.pair);
                let back = [way.pair[1], way.pair[0]];
                let is_again = |one: &Way| one.pair == way.pair || one.pair == back;
                assert!(!fighter.ways[..i].iter().any(is_again), "{:x?}", way.pair);
                assert!((1..100).contains(&way.until));
                assert!(way.leap.iter().all(|at| (0..=100).contains(at)));
                let inside = way.poses.iter().all(|pose| (1..100).contains(&pose.0));
                assert!(inside && way.poses.is_sorted_by_key(|pose| pose.0));
            }
        }
    }

    #[test]
    fn a_limb_that_is_not_seen_goes_inside_of_the_body() {
        let mut one: Vec<Point> = (0..19).map(|i| (3 * i, -5 * i)).collect();
        let mut other = one.clone();
        assert_eq!(folded(&one, &other), other);
        other[15..].fill((7, 7));
        other[NECK].0 += 10;
        let all = folded(&one, &other);
        assert_eq!(all[..15], other[..15]);
        // The shoulder is as far from the neck as in the other drawing.
        assert_eq!(all[15], (one[15].0 + 10, one[15].1));
        assert_eq!(all[17], (other[NECK].0.div_euclid(2), other[NECK].1.div_euclid(2)));
        // If it is in none of them, it stays there.
        one[15..].fill((1, 1));
        assert_eq!(folded(&one, &other), other);
    }

    #[test]
    fn a_way_is_the_same_back() {
        for fighter in CAST {
            for way in fighter.ways.iter().step_by(16) {
                let art = |pen: u16| Art {
                    left: -50,
                    top: -90,
                    width: 100,
                    dots: vec![pen; 100 * 90],
                    height: 90,
                };
                let both = [art(1), art(2)];
                let there = find(way.pair, &both).unwrap();
                let again =
                    find([way.pair[1], way.pair[0]], &[both[1].clone(), both[0].clone()]).unwrap();
                assert!(there.at((1, 4)).dots == again.at((3, 4)).dots);
                assert!(there.at((3, 4)).dots == again.at((1, 4)).dots);
            }
        }
    }
}
