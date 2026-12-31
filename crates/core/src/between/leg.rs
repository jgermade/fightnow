//! A leg in trousers that bends at the knee as one piece of cloth, with the folds that it makes.

use super::{
    art::{Art, FINE, LARGER, NOTHING, UNIT, most_common, sine},
    joints::{Bone, Part, Point},
};
use alloc::{vec, vec::Vec};

/// How far from the knee the leg begins to bend, to each side.
const SOFT: i32 = 7 * FINE / 2;
/// Nothing in a leg is so far from its middle.
const WIDE: i32 = 16 * FINE;
/// How far from the middle of the leg the back of the knee is.
const DEEP: i32 = 13 * FINE / 2;

/// The pens of the clothes, from light to dark.
const LIGHT: u16 = 8;
const SHADE: u16 = 10;
const DARK: u16 = 11;

/// The folds go out from the back of the knee: the angle of each one from the way to the front of it, in tenths of a degree, and its
/// length in points.
const FOLDS: [(i32, i32); 5] = [(-680, 17), (-340, 11), (80, 8), (400, 11), (700, 17)];
/// With so much of an angle, in tenths of a degree, they are as long as they can be.
const FOLDED: i32 = 500;

/// From so much of an angle the cloth around the knee is not that of the drawing: a leg that is almost straight has none of its folds.
/// It is [made](Leg::make_knee).
const MADE_FROM: i32 = 300;
/// How far the knee is from the end of the cloth, and where the cloth of the thigh begins again. In between it goes from one to the other.
const HEM: i32 = 17 * FINE;
const MADE: [i32; 2] = [-17 * FINE, -10 * FINE];
/// How far the front of the cloth is from the middle of the leg, and then the back, in tenths of a point: at so many points from the knee.
const FRONT: [Point; 7] =
    [(-22, -72), (-14, -80), (-6, -88), (0, -90), (5, -82), (10, -70), (20, -64)];
const BACK: [Point; 8] =
    [(-22, 80), (-14, 78), (-6, 68), (-2, 58), (1, 58), (5, 70), (9, 78), (20, 82)];
/// The pens of the cloth, from light to dark, with that of its edges.
const LEVELS: [u16; 5] = [8, 9, 10, 11, 13];
/// The shade between the last ones, which is the same as that of the skin.
const BROWN: u16 = 12;
/// The folds of that cloth: angle, how wide in tenths of a point, length and which of the pens.
const WEDGES: [(i32, i32, i32, usize); 5] =
    [(-720, 12, 17, 2), (-300, 12, 11, 2), (80, 10, 8, 2), (400, 15, 13, 3), (660, 12, 17, 2)];

/// How a place is from the joint of a bone: how far along it, and how far from its middle.
fn from_joint((x, y): Point, at: Point, [cos, sin]: [i32; 2]) -> Point {
    let (x, y) = (x - at.0, y - at.1);
    ((x * cos + y * sin) / UNIT, (y * cos - x * sin) / UNIT)
}

/// The other way around.
fn to_place((along, side): Point, at: Point, [cos, sin]: [i32; 2]) -> Point {
    (at.0 + (along * cos - side * sin) / UNIT, at.1 + (along * sin + side * cos) / UNIT)
}

/// How far an edge of the cloth is from the middle, so far along the leg from the knee.
fn edge(points: &[Point], along: i32) -> i32 {
    let next = points.iter().position(|point| point.0 * FINE >= along);
    let next = next.unwrap_or(points.len() - 1).max(1);
    let [one, other] = [points[next - 1], points[next]];
    let far = one.1 * FINE
        + (other.1 - one.1) * (along - one.0 * FINE).clamp(0, (other.0 - one.0) * FINE)
            / (other.0 - one.0);
    far / 10
}

/// Where the two bones of a leg are.
pub(super) struct Leg {
    knee: Point,
    bones: [Bone; 2],
    turns: [[i32; 2]; 2],
}

/// The middle of a leg, which goes around the knee as a part of a circle.
struct Around {
    /// How far from the knee it begins, to each side.
    soft: i32,
    middle: Point,
    radius: i32,
    /// To which side it bends.
    side: i32,
    /// How much, in tenths of a degree.
    bent: i32,
}

impl Leg {
    pub(super) fn new(hip: Point, bones: [Bone; 2]) -> Self {
        Self { knee: bones[0].end(hip), bones, turns: bones.map(Bone::turn) }
    }

    fn around(&self, soft: i32) -> Around {
        let bent = self.bones[0].turn_to(self.bones[1]);
        let side = if bent < 0 { -1 } else { 1 };
        // A leg that is almost straight has its middle very far.
        let bent = bent.abs().clamp(20, 1700);
        let radius = soft * sine(bent / 2 + 900) / sine(bent / 2);
        let middle = to_place((-soft, side * radius), self.knee, self.turns[0]);
        Around { soft, middle, radius, side, bent }
    }

    /// How far a place is along the leg from the knee, and from its middle. Nothing if it is far from the leg.
    fn find(&self, around: &Around, place: Point) -> Option<Point> {
        let [thigh, shin] = self.turns.map(|turn| from_joint(place, self.knee, turn));
        let soft = around.soft;
        let (before, after) = (thigh.0 + soft, soft - shin.0);
        let (along, side) = if before > 0 && after > 0 {
            let (x, y) = (place.0 - around.middle.0, place.1 - around.middle.1);
            let far = (x * x + y * y).isqrt();
            (2 * soft * before / (before + after) - soft, around.side * (around.radius - far))
        } else if before <= 0 && (after > 0 || -thigh.0 > shin.0) {
            thigh
        } else {
            shin
        };
        let [first, last] = self.bones.map(|bone| bone.length + WIDE);
        (side.abs() < WIDE && -first < along && along < last).then_some((along, side))
    }

    /// The place that is so far along the leg and from its middle. It is for the leg of a drawing, which is almost straight.
    fn place(&self, (along, side): Point) -> Point {
        let [thigh, shin] = self.turns.map(|turn| to_place((along, side), self.knee, turn));
        let part = (along + SOFT).clamp(0, 2 * SOFT);
        let between = |a: i32, b: i32| a + (b - a) * part / (2 * SOFT);
        (between(thigh.0, shin.0), between(thigh.1, shin.1))
    }

    /// Draws a leg, which is so in its drawing, as this one.
    pub(super) fn drawn(&self, like: &Art, part: &Part, drawing: &Self) -> Vec<u16> {
        const PART: i32 = FINE / LARGER as i32;
        let around = self.around(SOFT);
        let from = |place: Point| {
            let (along, side) = self.find(&around, place)?;
            let which = usize::from(along > 0);
            let along = along * drawing.bones[which].length / self.bones[which].length;
            Some(part.get(drawing.place((along, side))))
        };
        let point = |i: usize| {
            let (x, y) = like.place(i);
            let (x, y) = (x * FINE, y * FINE);
            if self.find(&around, (x + FINE / 2, y + FINE / 2)).is_none() {
                return NOTHING;
            }
            let inside = |at: usize| at as i32 * PART + PART / 2;
            let parts = core::array::from_fn(|i| {
                from((x + inside(i % LARGER), y + inside(i / LARGER))).unwrap_or(NOTHING)
            });
            most_common(&parts)
        };
        let mut dots: Vec<u16> = (0..like.width * like.height).map(point).collect();
        if around.bent < MADE_FROM {
            self.fold(&around, like, &mut dots);
        } else {
            self.make_knee(like, &mut dots);
        }
        dots
    }

    /// Changes the cloth around the knee, up to its end, for that of a leg that is bent: wider, with its lights and its folds.
    fn make_knee(&self, like: &Art, dots: &mut [u16]) {
        const PART: i32 = FINE / LARGER as i32;
        let around = self.around(11 * FINE / 5);
        let how = around.bent.min(FOLDED);
        let front = self.bones[0].angle + around.side * (around.bent / 2 - 900);
        let turn = |angle: i32| [sine(angle + 900), sine(angle)];
        let deep = (28 * FINE / 5).min(around.radius * 49 / 50);
        let back = to_place((around.radius - deep, 0), around.middle, turn(front));
        let find =
            |place| self.find(&around, place).map(|(along, side)| (along, around.side * side));
        let level = |place: Point| {
            let (along, side) = find(place)?;
            let (first, last) = (edge(&FRONT, along), edge(&BACK, along));
            let to_hem = HEM + side / 10 - along;
            if along <= MADE[0] || to_hem <= 0 || side <= first || side >= last {
                return None;
            }
            // From the front to the back: an edge, the light, and the shade.
            let mut level = match 100 * (side - first) / (last - first) {
                ..9 | 72.. => 2,
                20..52 => 0,
                52..62 if along > FINE => 0,
                _ => 1,
            };
            let (x, y) = (place.0 - back.0, place.1 - back.1);
            let far = (x * x + y * y).isqrt();
            for (angle, wide, length, dark) in WEDGES {
                let length = length * FINE * (55 * FOLDED + 45 * how) / (100 * FOLDED);
                let angle = angle + angle.signum() * 13 * far / FINE;
                let (along, side) = from_joint(place, back, turn(front + around.side * angle));
                // They are thin at both ends.
                let wide = wide * FINE / 10 * sine((360 + 1440 * far / length).min(1800)) / UNIT;
                if along > 0 && far < length && side.abs() < wide {
                    level = level.max(if 10 * far < 7 * length { dark } else { dark - 1 });
                }
            }
            if last - side < FINE {
                level = if (-7 * FINE..5 * FINE).contains(&along) { 4 } else { 3 };
            }
            if to_hem < FINE && side > -2 * FINE {
                level = level.max(3);
            }
            Some(LEVELS[level])
        };
        let palette = dots.iter().find(|dot| **dot != NOTHING).map_or(0, |dot| dot & !0xF);
        for (i, dot) in dots.iter_mut().enumerate() {
            let (x, y) = like.place(i);
            let (x, y) = (x * FINE, y * FINE);
            let Some((along, _)) = find((x + FINE / 2, y + FINE / 2)) else { continue };
            if along <= MADE[0] || along > HEM + 4 * FINE {
                continue;
            }
            let pen = *dot & 0xF;
            let is_cloth = *dot != NOTHING && (LEVELS.contains(&pen) || pen == BROWN);
            let inside = |at: usize| at as i32 * PART + PART / 2;
            let parts = core::array::from_fn(|i| {
                level((x + inside(i % LARGER), y + inside(i / LARGER))).unwrap_or(NOTHING)
            });
            let place = |pen: u16| LEVELS.iter().position(|one| *one == pen);
            *dot = match (most_common(&parts), place(pen).filter(|_| is_cloth)) {
                (NOTHING, _) if is_cloth => NOTHING,
                (NOTHING, _) => *dot,
                // Far from the knee, little by little it is as in the drawing.
                (made, Some(drawn)) if along < MADE[1] => {
                    let made = place(made).unwrap_or(0) as i32;
                    let all = MADE[1] - MADE[0];
                    let far = MADE[1] - along;
                    let level = (drawn as i32 * far + made * (all - far) + all / 2) / all;
                    palette | LEVELS[level as usize]
                }
                (made, _) => palette | made,
            };
        }
    }

    /// Puts the folds that the cloth makes when it is bent.
    fn fold(&self, around: &Around, like: &Art, dots: &mut [u16]) {
        const NEAR: i32 = 3 * FINE / 2;
        let how = around.bent.min(FOLDED);
        // From the middle of the circle to the front of the knee.
        let front = self.bones[0].angle + around.side * (around.bent / 2 - 900);
        let turn = |angle: i32| [sine(angle + 900), sine(angle)];
        let deep = DEEP.min(around.radius * 9 / 10);
        let back = to_place((around.radius - deep, 0), around.middle, turn(front));
        let mut shades = vec![0; dots.len()];
        for (i, shade) in shades.iter_mut().enumerate().filter(|(i, _)| dots[*i] != NOTHING) {
            let (x, y) = like.place(i);
            let place = (x * FINE + FINE / 2, y * FINE + FINE / 2);
            let (x, y) = (place.0 - back.0, place.1 - back.1);
            let far = (x * x + y * y).isqrt();
            for (angle, length) in FOLDS {
                let length = length * FINE * how / FOLDED;
                if !(NEAR..length).contains(&far) {
                    continue;
                }
                // They go a little to the sides, and are thinner at the end.
                let angle = angle + angle.signum() * 17 * far / FINE;
                let (along, side) = from_joint(place, back, turn(front + around.side * angle));
                if along > 0 && side.abs() < FINE - FINE * 3 * far / (5 * length) {
                    let dark = if 10 * far < 7 * length { DARK } else { SHADE };
                    *shade = dark.max(*shade);
                }
            }
            // The edge is dark at the back.
            let (row, column) = (i / like.width, i % like.width);
            let is_out = (row > 0 && dots[i - like.width] == NOTHING)
                || (row + 1 < like.height && dots[i + like.width] == NOTHING)
                || (column > 0 && dots[i - 1] == NOTHING)
                || (column + 1 < like.width && dots[i + 1] == NOTHING);
            if is_out && far < 9 * FINE * how / FOLDED {
                *shade = DARK;
            }
        }
        for (dot, shade) in dots.iter_mut().zip(shades) {
            if *dot != NOTHING && (LIGHT..=DARK).contains(&(*dot & 0xF)) {
                *dot = *dot & !0xF | shade.max(*dot & 0xF);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A leg from the middle to the right, whose shin is turned.
    fn leg(turn: i32) -> Leg {
        let bone = |angle| Bone { angle, length: 20 * FINE };
        Leg::new((-20 * FINE, 0), [bone(0), bone(turn)])
    }

    fn drawing() -> Art {
        let mut dots = vec![NOTHING; 64 * 64];
        (26..38).for_each(|y| (12..52).for_each(|x| dots[y * 64 + x] = 0x20 | LIGHT));
        Art { left: -32, top: -32, width: 64, height: 64, dots }
    }

    fn drawn(turn: i32) -> Art {
        let art = drawing();
        let dots = leg(turn).drawn(&art, &Part::new(&art), &leg(0));
        Art { dots, ..art }
    }

    #[test]
    fn a_straight_leg_is_as_in_its_drawing() {
        assert!(drawn(0).dots == drawing().dots);
    }

    #[test]
    fn a_bent_leg_is_one_piece_without_holes() {
        // Its cloth is wider when it is made.
        for (turn, size) in [(200, 400..500), (300, 480..620), (600, 480..620), (-600, 480..620)] {
            let art = drawn(turn);
            // All along the middle there is cloth, and it is as thick at the knee as in the drawing.
            for along in -18..18 {
                let bone = leg(turn).turns[usize::from(along > 0)];
                let (x, y) = to_place((along * FINE, 0), leg(turn).knee, bone);
                let dot = art.get(x.div_euclid(FINE), y.div_euclid(FINE));
                assert!(dot != NOTHING, "{turn} {along}");
            }
            let count = art.dots().count();
            assert!(size.contains(&count), "{turn}: {count}");
        }
    }

    #[test]
    fn folds_are_at_the_back_of_the_knee_and_in_the_same_palette() {
        for (turn, side) in [(290, 1), (-290, -1)] {
            let art = drawn(turn);
            let dark: Vec<_> = art.dots().filter(|dot| dot.2 & 0xF > LIGHT).collect();
            assert!((15..150).contains(&dark.len()), "{}", dark.len());
            assert!(
                dark.iter().all(|dot| dot.2 >> 4 == 2 && (SHADE..=DARK).contains(&(dot.2 & 0xF)))
            );
            let sides: i32 = dark.iter().map(|dot| dot.1 * side).sum();
            assert!(sides > 0, "{sides}");
        }
    }

    #[test]
    fn a_knee_that_is_made_has_lights_and_folds_in_the_same_palette() {
        for turn in [600, -600] {
            let art = drawn(turn);
            let count = |pen| art.dots().filter(|dot| dot.2 == 0x20 | pen).count();
            let counts = LEVELS.map(count);
            assert!(counts.iter().sum::<usize>() == art.dots().count(), "{counts:?}");
            // There is something of everything, and few dark points.
            assert!(counts.iter().all(|one| *one > 0), "{counts:?}");
            assert!(4 * (counts[3] + counts[4]) < counts.iter().sum(), "{counts:?}");
        }
    }

    #[test]
    fn an_edge_goes_from_a_point_to_the_next_one() {
        let points = [(-10, 20), (0, 40), (10, 10)];
        let edges = [-20, -10, -5, 0, 5, 10, 30].map(|along| edge(&points, along * FINE));
        assert_eq!(edges.map(|edge| edge * 10 / FINE), [20, 20, 30, 40, 25, 10, 10]);
    }
}
