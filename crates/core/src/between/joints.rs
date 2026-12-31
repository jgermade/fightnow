//! Limbs that turn, for what moves too much to be found by [looking for it](super::motion).
//!
//! Somebody has looked at each of these drawings and said where a limb is and how it is turned. The limb is cut, turned
//! by its joints, and put over the rest, which is moved without it. The drawings come from the ROM: here there are only places
//! in them, counted from the point between the feet.

use super::{
    art::{Art, FINE, LARGER, NOTHING, UNIT, most_common, sine},
    body::{Body, Skeleton},
    leg::Leg,
    motion::around,
};
use crate::checksum::crc32;
use alloc::{boxed::Box, vec, vec::Vec};
use core::ops::Range;

mod cast;
mod known;
mod side;
mod swing;
mod turns;

pub(super) use swing::Borrowed;
use swing::{INSTEAD, KICK, Swinging};
use turns::TURNS;

pub(super) type Point = (i32, i32);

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
    /// What is so near to its joints goes with both sides of them. Without it there would be a cut.
    thick: i32,
    /// Which part is in front of the other one.
    front: usize,
    foot: Option<Foot>,
    /// If it is a leg in trousers that is almost straight in the drawing. It is one piece, which [bends](Leg) at the knee.
    is_cloth: bool,
}

/// A foot that does not go as it is with the leg.
struct Foot {
    around: Area,
    ankle: Point,
    /// How much it is turned to be in line with the leg, in tenths of a degree. It is so while the leg goes from a place to another one:
    /// an ankle does not bend more than that to the side of the sole.
    bend: i32,
    /// How much it would roll around the leg on all the way to the other drawing, in tenths of a degree. In a real kick the instep is
    /// towards the opponent, and only near the end of the way up the leg turns and it goes towards the camera. In a drawing the front
    /// is at the left or at the top.
    roll: i32,
    /// If it points down in the drawing, and not to the left.
    is_down: bool,
}

/// From so much of a roll, in tenths of a degree, a foot is seen from the side.
const SIDE_FROM: i32 = 400;

impl Foot {
    /// Whether a point goes with the foot and with the leg.
    fn is_ankle(&self, (x, y): Point) -> bool {
        const THICK: i32 = 4;
        let (x, y) = (x - self.ankle.0, y - self.ankle.1);
        x * x + y * y <= THICK * THICK
    }

    /// How much it is bent after a part of the way from its drawing: soon it is in line.
    fn bend_at(&self, (part, all): (i32, i32)) -> i32 {
        self.bend * (4 * part).min(all) / all
    }
}

impl Limb {
    const ALL: u16 = u16::MAX;
    /// The headband of *Ryu*. *Ken* does not have it.
    const RIBBON: u16 = 1 << 7 | 1 << 14;
    const BELT: u16 = 1;
    const NOT_BELT: u16 = !Self::BELT;
    /// Without the clothes.
    const SKIN: u16 = !(0xF << 8);
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    /// In front of the body.
    Front,
    Behind,
    /// In front of the body, but behind the other limbs.
    Back,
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
    /// If the whole body bends.
    bones: Option<Skeleton>,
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
        // A body that bends keeps what is next to it.
        let is_cut = |limb: &Limb, place, pen| {
            let is_kept = self.bones.is_some() && limb.is_next_to(0, place);
            limb.side != Side::Over && limb.has(place, pen) && !is_kept
        };
        let is_gone = |place, pen| {
            self.gone.iter().any(|around| is_inside(around, place))
                || limbs.iter().any(|limb| is_cut(limb, place, pen))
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

    /// Whether a point goes with both sides of a joint.
    fn is_next_to(&self, joint: usize, (x, y): Point) -> bool {
        let (x, y) = (x - self.joints[joint].0, y - self.joints[joint].1);
        x * x + y * y <= self.thick * self.thick && self.thick > 0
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
pub(super) struct Bone {
    pub(super) angle: i32,
    pub(super) length: i32,
}

impl Bone {
    pub(super) fn new(from: Point, to: Point) -> Self {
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

    /// How much it turns to be as another one, by the short way around.
    pub(super) fn turn_to(self, other: Self) -> i32 {
        (other.angle - self.angle + 1800).rem_euclid(3600) - 1800
    }

    /// How it is after a part of the way to another one, by the short way around.
    pub(super) fn between(self, other: Self, (part, all): (i32, i32)) -> Self {
        let turn = self.turn_to(other);
        let length = self.length + (other.length - self.length) * part / all;
        Self { angle: self.angle + turn * part / all, length: length.max(1) }
    }

    /// Where a place next to it goes when it is in another place.
    fn moved(self, from: Point, (x, y): Point, (to, now): (Point, Self)) -> Point {
        let ([cos, sin], [cos_to, sin_to]) = (self.turn(), now.turn());
        let (x, y) = (x - from.0, y - from.1);
        let along = (x * cos + y * sin) / UNIT * now.length / self.length;
        let side = (y * cos - x * sin) / UNIT;
        let x = to.0 + (along * cos_to - side * sin_to) / UNIT;
        (x, to.1 + (along * sin_to + side * cos_to) / UNIT)
    }

    /// The cosine and the sine of its angle.
    pub(super) fn turn(self) -> [i32; 2] {
        [sine(self.angle + 900), sine(self.angle)]
    }

    /// Where it ends.
    pub(super) fn end(self, from: Point) -> Point {
        let along = |sine: i32| self.length * sine / UNIT;
        (from.0 + along(sine(self.angle + 900)), from.1 + along(sine(self.angle)))
    }
}

/// What is cut from a drawing.
pub(super) struct Part {
    art: Art,
    /// The same points, four times larger.
    larger: Vec<u16>,
}

impl Part {
    pub(super) fn new(whole: &Art) -> Self {
        // Only the place where there is something.
        let art = Art::together(whole, whole).map_or_else(|| whole.clone(), |[art, _]| art);
        Self { larger: art.larger(), art }
    }

    /// A [foot from the side](side) in the palette of this one. The ankle is where the places start.
    fn seen_from_side(&self) -> Self {
        let palette = self.art.dots().next().map_or(0, |dot| dot.2 & !0xF);
        let dot = |pen: &u8| if *pen == b'.' { NOTHING } else { palette | u16::from(*pen - b'0') };
        let [width, height] = [side::ROWS[0].len(), side::ROWS.len()];
        let dots = side::ROWS.iter().flat_map(|row| row.iter()).map(dot).collect();
        Self::new(&Art { left: side::START.0, top: side::START.1, width, height, dots })
    }

    /// What is seen when it rolls around itself to the front, as if it were round. It goes down or to the left.
    fn rolled(&self, is_down: bool, angle: i32) -> Self {
        /// The side of the foot, which was not seen, and its edge.
        const SIDE: u16 = 3;
        const EDGE: u16 = 5;
        let (width, height) = (self.art.width * LARGER, self.art.height * LARGER);
        let (lines, count) = if is_down { (height, width) } else { (width, height) };
        let (cos, sin) = (sine(angle + 900), sine(angle));
        let mut larger = self.larger.clone();
        for line in (0..lines).filter(|_| angle > 0) {
            // From the front to the back.
            let place = |i: usize| if is_down { line * width + i } else { i * width + line };
            let is_there = |i: &usize| self.larger[place(*i)] != NOTHING;
            let ends = ((0..count).find(is_there), (0..count).rev().find(is_there));
            let (Some(first), Some(last)) = ends else { continue };
            // Everything is twice as large, to have a middle.
            let (middle, half) = ((first + last) as i32, (last - first + 1) as i32);
            for i in first..=last {
                let side = (2 * i as i32 - middle) * UNIT / half;
                let near = (UNIT * UNIT - side * side).max(0).isqrt();
                let from = (side * cos + near * sin) / UNIT;
                let from = (middle + (from * half).div_euclid(UNIT) + 1).div_euclid(2);
                let from = from.clamp(first as i32, last as i32) as usize;
                // Past its edge it was not seen.
                let is_new = side * sin > near * cos || from + LARGER > last;
                larger[place(i)] = match self.larger[place(from)] {
                    NOTHING => self.larger[place(i)],
                    dot if is_new => dot & !0xF | if i + LARGER > last { EDGE } else { SIDE },
                    dot => dot,
                };
            }
        }
        Self { art: self.art.clone(), larger }
    }

    /// The first and the last places from side to side and from top to bottom, in parts of a point.
    pub(super) fn frame(&self) -> [[i32; 2]; 2] {
        let sides = |start: i32, size: usize| [start * FINE, (start + size as i32) * FINE];
        [sides(self.art.left, self.art.width), sides(self.art.top, self.art.height)]
    }

    /// What there is in a place, in parts of a point.
    pub(super) fn get(&self, (x, y): Point) -> u16 {
        const PART: i32 = FINE / LARGER as i32;
        let x = (x - self.art.left * FINE).div_euclid(PART);
        let y = (y - self.art.top * FINE).div_euclid(PART);
        let (width, height) = ((self.art.width * LARGER) as i32, (self.art.height * LARGER) as i32);
        let is_in = (0..width).contains(&x) && (0..height).contains(&y);
        if is_in { self.larger[(y * width + x) as usize] } else { NOTHING }
    }
}

/// A limb in one of the two drawings.
struct Held {
    limb: &'static Limb,
    bones: [Bone; 2],
    parts: Option<Cut>,
    foot: Option<Part>,
}

/// How a limb is cut from its drawing.
enum Cut {
    Two([Part; 2]),
    /// It bends as cloth.
    One(Part),
}

/// What there is in two drawings without the limbs.
pub(super) enum Rest {
    /// Its way has to be found.
    Moves([Art; 2]),
    Bends(Box<Body>),
}

/// The limbs of two drawings.
pub(super) struct Limbs {
    all: Vec<[Held; 2]>,
    /// The arms, if they do not go by the short way.
    arms: Option<Swinging>,
}

impl Limbs {
    /// If both drawings are known, their limbs and what there is without them. `borrow` looks for another drawing of the same
    /// fighter.
    pub(super) fn find(
        drawings: &[Art; 2],
        borrow: impl Fn(&Borrowed) -> Option<Art>,
    ) -> Option<(Self, Rest)> {
        let marks = [0, 1].map(|i| mark(&drawings[i]));
        let borrow = |all: &[Borrowed]| all.iter().map(&borrow).collect::<Option<Vec<Art>>>();
        for swing in TURNS {
            let back = [marks[1], marks[0]];
            let is_back = swing.pair == back || swing.ken == back;
            if (is_back || swing.pair == marks || swing.ken == marks)
                && let Some(others) = borrow(swing.borrowed)
            {
                let mut drawings = drawings.clone();
                if let Some(which) =
                    swing.higher.filter(|_| swing.pair != marks && swing.pair != back)
                {
                    drawings[which ^ usize::from(is_back)].top += 1;
                }
                let drawings = &drawings;
                let body = swing.body(is_back, drawings, &others)?;
                let arms = Swinging::new(swing, is_back, drawings, &others);
                let limbs = Self { all: Vec::new(), arms: Some(arms) };
                return Some((limbs, Rest::Bends(Box::new(body))));
            }
        }
        if let Some(body) = cast::find(marks, drawings) {
            return Some((Self { all: Vec::new(), arms: None }, Rest::Bends(body)));
        }
        let find =
            |mark: u32| known::ALL.iter().find(|one| one.mark == mark || one.ken == Some(mark));
        let known = [find(marks[0])?, find(marks[1])?];
        let pair = [known[0].mark, known[1].mark];
        if !known::PAIRS.iter().any(|one| *one == pair || [one[1], one[0]] == pair) {
            return None;
        }
        let is_ryu = known[0].mark == marks[0];
        let is_back = pair != KICK.pair;
        let mut arms = None;
        let mut bare = None;
        if (!is_back || [pair[1], pair[0]] == KICK.pair)
            && let Some(others) = borrow(KICK.borrowed)
        {
            arms = Some(Swinging::new(&KICK, is_back, drawings, &others));
            bare = Some(KICK.both_bare(is_back, drawings));
        }
        let limbs = [0, 1].map(|i| {
            let limbs = known[i].limbs.iter();
            limbs.filter(|limb| is_ryu || limb.pens != Limb::RIBBON).collect::<Vec<_>>()
        });
        let held = |i: usize, limb: &'static Limb| {
            let cut = |is_part: &dyn Fn(Point) -> bool| {
                let is_part = |place, pen| limb.has(place, pen) && is_part(place);
                Part::new(&only(&drawings[i], is_part))
            };
            let is_foot = |place| {
                let foot = limb.foot.as_ref();
                foot.is_some_and(|foot| is_inside(foot.around, place) && !foot.is_ankle(place))
            };
            let part = |around: Area| {
                let is_in = |place| is_inside(around, place) && !is_foot(place);
                cut(&|place| is_in(place) || limb.is_next_to(1, place))
            };
            let parts = |parts: [Area; 2]| {
                if limb.is_cloth {
                    Cut::One(cut(&|place| !is_foot(place)))
                } else {
                    Cut::Two(parts.map(part))
                }
            };
            let foot = |foot: &Foot| cut(&|place| is_foot(place) || foot.is_ankle(place));
            Held {
                limb,
                bones: [0, 1].map(|j| limb.bone(j)),
                parts: limb.parts.map(parts),
                foot: limb.foot.as_ref().map(foot),
            }
        };
        let bodies = bare.as_ref().unwrap_or(drawings);
        let bodies = [0, 1].map(|i| known[i].body(&bodies[i], &limbs[i]));
        let pairs = limbs[0].iter().zip(&limbs[1]).enumerate();
        // The arm that goes in another way is not needed twice.
        let pairs = pairs.filter(|(i, _)| arms.is_none() || *i != INSTEAD);
        let all = pairs.map(|(_, (one, other))| [held(0, one), held(1, other)]).collect();
        let rest = match (known[0].bones, known[1].bones) {
            (Some(one), Some(other)) => {
                // In the middle it is the same one in both ways.
                let middle = usize::from(!known::PAIRS.contains(&pair));
                Rest::Bends(Box::new(Body::new([one, other], bodies, middle)))
            }
            _ => Rest::Moves(bodies),
        };
        Some((Self { all, arms }, rest))
    }

    /// Puts the limbs with the rest after a part of the way. `held` says from where, by the place in each drawing.
    pub(super) fn put(
        &self,
        over: &mut Art,
        (part, all): (i32, i32),
        held: impl Fn([Point; 2]) -> Point,
    ) {
        let nearest = usize::from(2 * part > all);
        if let Some(arms) = &self.arms {
            arms.put(over, (part, all), |side| side == Side::Back, &held);
        }
        let is_back = |both: &&[Held; 2]| both[nearest].limb.side == Side::Back;
        let others = self.all.iter().filter(|both| !is_back(both));
        for both in self.all.iter().filter(is_back).chain(others) {
            let joint = |i: usize| both.each_ref().map(|held| held.limb.joint(i));
            let hip = held(joint(0));
            let mut bones = [0, 1].map(|i| both[0].bones[i].between(both[1].bones[i], (part, all)));
            let mut knee = bones[0].end(hip);
            // A foot that is on the ground does not go into it.
            let ground = joint(2).map(|foot| foot.1);
            let below = bones[1].end(knee).1 - ground[0].max(ground[1]);
            if below > 0 && ground.iter().all(|foot| *foot > -8 * FINE) {
                knee.1 -= below;
                bones[0] = Bone::new(hip, knee);
            }
            // In the middle, what bends as cloth is better.
            let is_cloth = both.iter().position(|held| held.limb.is_cloth);
            let nearest = is_cloth.filter(|_| 2 * part == all).unwrap_or(nearest);
            let Some(from) = from(both, &bones, nearest) else { continue };
            let Some(parts) = &both[from].parts else { continue };
            let (held, is_behind) = (&both[from], both[from].limb.side == Side::Behind);
            let front = held.limb.front;
            let mut put = |turned: Vec<u16>| {
                for (dot, part) in over.dots.iter_mut().zip(turned) {
                    if part != NOTHING && !(is_behind && *dot != NOTHING) {
                        *dot = part;
                    }
                }
            };
            let like = Art { dots: Vec::new(), ..*over };
            let place = |i: usize| ([hip, knee][i], bones[i]);
            let drawing = |i: usize| (held.limb.joint(i), held.bones[i]);
            // The leg is over the foot.
            if let (Some(foot), Some(toes)) = (&held.limb.foot, &held.foot) {
                let gone = if from == 0 { part } else { all - part };
                let ((knee, shin), now) = (drawing(1), place(1));
                let ankle = (foot.ankle.0 * FINE, foot.ankle.1 * FINE);
                let to = shin.moved(knee, ankle, now);
                let turn = Bone { angle: now.1.angle + foot.bend_at((gone, all)), ..shin };
                let at = ((ankle, shin), (to, turn));
                if both.iter().all(|held| held.foot.is_some()) {
                    let roll = foot.roll * gone / all;
                    if roll > SIDE_FROM {
                        // Its toes are to the left.
                        let side = Bone { angle: 1800, ..shin };
                        let to = (to, Bone { angle: now.1.angle, ..shin });
                        put(turned(&like, &toes.seen_from_side(), ((0, 0), side), to));
                    } else {
                        let toes = toes.rolled(foot.is_down, roll);
                        put(turned(&like, &toes, at.0, at.1));
                    }
                } else {
                    put(turned(&like, toes, at.0, at.1));
                }
            }
            match parts {
                Cut::One(leg) => {
                    let drawing = Leg::new(drawing(0).0, held.bones);
                    put(Leg::new(hip, bones).drawn(&like, leg, &drawing));
                }
                Cut::Two(parts) => {
                    for i in if is_behind { [front, 1 - front] } else { [1 - front, front] } {
                        put(turned(&like, &parts[i], drawing(i), place(i)));
                    }
                }
            }
        }
        if let Some(arms) = &self.arms {
            arms.put(over, (part, all), |side| side != Side::Back, &held);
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
    part: &Part,
    (at, bone): (Point, Bone),
    (to, now): (Point, Bone),
) -> Vec<u16> {
    const PART: i32 = FINE / LARGER as i32;
    let ([cos, sin], [cos_from, sin_from]) = (now.turn(), bone.turn());
    let from = |x: i32, y: i32| {
        // How far along the part it is, and how far from its middle.
        let along = (x * cos + y * sin) / UNIT * bone.length / now.length;
        let side = (y * cos - x * sin) / UNIT;
        let x = at.0 + (along * cos_from - side * sin_from) / UNIT;
        (x, at.1 + (along * sin_from + side * cos_from) / UNIT)
    };
    let point = |x: i32, y: i32| {
        let inside = |at: usize| at as i32 * PART + PART / 2;
        let parts = core::array::from_fn(|i| {
            part.get(from(x + inside(i % LARGER), y + inside(i / LARGER)))
        });
        most_common(&parts)
    };
    // Only where its corners go there can be something.
    let art = &part.art;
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
    let mut dots = vec![NOTHING; like.width * like.height];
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
        let (side, pens) = (Side::Front, Limb::ALL);
        let limb = Limb {
            parts: None,
            joints,
            side,
            pens,
            thick: 0,
            front: 0,
            foot: None,
            is_cloth: false,
        };
        let [one, other] = [limb.bone(0), limb.bone(1)];
        assert_eq!((one.angle, one.length), (1800, 10 * FINE));
        assert!((other.angle - 531).abs() < 5, "{}", other.angle);
        assert_eq!(other.length, 5 * FINE);
    }

    #[test]
    fn an_ankle_goes_with_the_leg_and_the_foot_turns_in_it() {
        let bone = |angle, length| Bone { angle, length: length * FINE };
        // The leg points to the left, and then down and half as long.
        let (from, to) = ((0, 0), (5 * FINE, 0));
        let ankle = bone(1800, 20).moved(from, (-10 * FINE, 0), (to, bone(900, 10)));
        assert!((ankle.0 - 5 * FINE).abs() < 2 && (ankle.1 - 5 * FINE).abs() < 2, "{ankle:?}");
        // As it is in its drawing, and in line from a quarter of the way.
        let around = &[(0, 0), (4, 0), (4, 4)];
        let foot = Foot { around, ankle: (0, 0), bend: 300, roll: 0, is_down: false };
        let bends = [0, 1, 2, 4, 8].map(|part| foot.bend_at((part, 8)));
        assert_eq!(bends, [0, 150, 300, 300, 300]);
    }

    #[test]
    fn a_foot_that_rolls_shows_its_side() {
        // Its toes are one after another from side to side.
        let mut dots = vec![NOTHING; 16 * 16];
        (2..14).for_each(|y| (4..12).for_each(|x| dots[y * 16 + x] = 0x20 | (x as u16 / 2 + 6)));
        let part = Part::new(&Art { left: 0, top: 0, width: 16, height: 16, dots });
        let row = |angle| {
            let rolled = part.rolled(true, angle);
            (4..12).map(|x| rolled.get((x * FINE + 8, 6 * FINE + 8))).collect::<Vec<_>>()
        };
        assert_eq!(row(0), [0x28, 0x28, 0x29, 0x29, 0x2A, 0x2A, 0x2B, 0x2B]);
        // The side comes from the back, and the first toe is hardly there.
        let turned = row(300);
        assert_eq!((turned[7], turned[6]), (0x25, 0x23), "{turned:X?}");
        assert!(
            turned[2] >= 0x2A && turned[..6].is_sorted_by_key(|dot| dot & 8 == 0),
            "{turned:X?}"
        );
    }

    #[test]
    fn a_foot_from_the_side_is_in_the_same_palette() {
        let part = Part::new(&Art { left: 5, top: 5, width: 1, height: 1, dots: vec![0x51] });
        let foot = part.seen_from_side().art;
        assert!(foot.dots().all(|dot| dot.2 >> 4 == 5 && (1..=5).contains(&(dot.2 & 0xF))));
        // The ankle is in it, and the toes are far to the left.
        assert!(foot.get(0, 0) != NOTHING);
        assert!((-19..-15).contains(&foot.dots().map(|dot| dot.0).min().unwrap()));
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
            assert_eq!(known[0].bones.is_some(), known[1].bones.is_some());
            assert_eq!(known[0].limbs.len(), known[1].limbs.len());
            for (one, other) in known[0].limbs.iter().zip(known[1].limbs) {
                let is_ribbon = |limb: &Limb| limb.pens == Limb::RIBBON;
                assert_eq!(is_ribbon(one), is_ribbon(other));
                assert!(one.parts.is_some() || other.parts.is_some());
            }
        }
        for known in known::ALL {
            assert!(known::PAIRS.iter().flatten().any(|mark| *mark == known.mark));
            let parts = known.limbs.iter().filter_map(|limb| limb.parts).flatten();
            let mends = known.mends.iter().map(|mend| mend.around);
            assert!(parts.chain(mends).chain(known.gone.iter().copied()).all(|one| one.len() > 2));
            assert!(known.mends.iter().all(|mend| mend.rows.0 < mend.rows.1));
            let feet = known.limbs.iter().filter_map(|limb| limb.foot.as_ref());
            assert!(feet.into_iter().all(|foot| foot.around.len() > 2));
        }
    }
}
