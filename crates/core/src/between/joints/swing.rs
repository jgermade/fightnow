//! Arms that do not go by the short way from a drawing to the next one.
//!
//! In a kick, the arm of the same side has to go over the leg to the other side of it, and the other arm opens to the back for the
//! balance. By the short way they would go through the leg, or stay where they are. So somebody has said how they are at some
//! points of the way. An arm that is out is not in any of the two drawings: it is taken from another one of the same fighter, which
//! comes from the ROM too. The arm that opens leaves the chest and the coat to be seen, which were under it in both drawings:
//! somebody has drawn them for here.
//!
//! In [some blows](super::turns) the whole body turns too, and goes through other drawings of the fighter.

use super::{Area, Bone, Limb, Part, Point, Side, clean, is_inside, mark, only, turned};
use crate::between::{
    art::{Art, FINE, NOTHING},
    body::{Body, Rig, Source},
};
use alloc::vec::Vec;

/// Another drawing of the fighter, which has something that is not in the two that are known.
pub(in crate::between) struct Borrowed {
    /// The place of its action in the table of the fighter, and its variant.
    pub(in crate::between) action: u16,
    pub(in crate::between) variant: u8,
    /// Its [mark](super::mark), for *Ryu* and for *Ken*.
    pub(super) marks: [u32; 2],
}

impl Borrowed {
    pub(in crate::between) fn is(&self, art: &Art) -> bool {
        self.marks.contains(&mark(art))
    }
}

/// What was under an arm. Each point is a pen, and there is nothing where there is a dot.
pub(super) struct Coat {
    /// The place of the first point.
    pub(super) start: Point,
    pub(super) rows: &'static [&'static [u8]],
}

/// How an arm is at a point of the way.
pub(super) struct Step {
    /// In hundredths of the way.
    at: i32,
    /// How each part is turned, in degrees. They can be more than a whole turn, to say to which side they go.
    angles: [i32; 2],
    /// The length of each part in tenths of a point, or [`AS_DRAWN`].
    lengths: [i32; 2],
}

pub(super) const AS_DRAWN: [i32; 2] = [0, 0];

/// Up to which hundredth of the way a limb is taken from somewhere: from which of the [sleeves](Swing::sleeves) each part is.
/// It can be from none, because it is drawn with the body.
pub(super) struct Look {
    pub(super) until: i32,
    pub(super) sleeves: Option<[usize; 2]>,
}

/// An arm, or a leg.
pub(super) struct Arm {
    /// The sleeves of both drawings, which say where it is held from the body.
    pub(super) held: [usize; 2],
    pub(super) steps: &'static [Step],
    pub(super) looks: &'static [Look],
}

/// A drawing through which a body goes.
pub(super) struct Turn {
    /// Up to which hundredth of the way it is this one.
    pub(super) until: i32,
    /// Which one: the two of the pair and then the borrowed ones.
    pub(super) drawing: usize,
    pub(super) joints: &'static [Point],
    /// What is not taken from it.
    pub(super) gone: &'static [Area],
}

/// How the whole body goes from a drawing to another one.
pub(super) struct Turns {
    pub(super) rig: &'static Rig,
    /// Where the joints are, in hundredths of the way.
    pub(super) poses: &'static [(i32, &'static [Point])],
    pub(super) through: &'static [Turn],
}

/// How the arms go from a drawing to another one, or back.
pub(super) struct Swing {
    pub(super) pair: [u32; 2],
    /// The same ones of *Ken*.
    pub(super) ken: [u32; 2],
    /// Which one of both *Ken* has a row higher.
    pub(super) higher: Option<usize>,
    pub(super) borrowed: &'static [Borrowed],
    /// Which drawing has what under an arm.
    pub(super) coats: &'static [(usize, Coat)],
    /// Which drawing each one is in, the two of the pair and then the borrowed ones, and where.
    pub(super) sleeves: &'static [(usize, Limb)],
    pub(super) arms: &'static [Arm],
    /// If it is not there, the body goes as is [known](super::known).
    pub(super) turns: Option<Turns>,
}

/// Without the clothes, not even their shades.
pub(super) const BARE: u16 = !(0x3F << 8);
/// The same, with the shade that the skin has too.
pub(super) const SHADED: u16 = BARE | 1 << 12;

pub(super) const fn sleeve(
    parts: [Area; 2],
    joints: [Point; 3],
    side: Side,
    (pens, thick): (u16, i32),
) -> Limb {
    Limb { parts: Some(parts), joints, side, pens, thick, front: 1, foot: None, is_cloth: false }
}

pub(super) const fn step(at: i32, angles: [i32; 2], lengths: [i32; 2]) -> Step {
    Step { at, angles, lengths }
}

/// The light and the middle kick from far, from the knee up to the leg up.
#[rustfmt::skip]
pub(super) const KICK: Swing = Swing {
    pair: [0xED2C_1FB6, 0x288B_7130],
    ken: [0xB8B8_FF15, 0xE845_618D],
    higher: None,
    borrowed: &[
        // A punch from far.
        Borrowed { action: 32, variant: 1, marks: [0xE92F_6C2A, 0x20A1_66EA] },
        // The end of a throw, crouching.
        Borrowed { action: 42, variant: 1, marks: [0xAC55_FAA6, 0xAF27_1A93] },
    ],
    coats: &[(0, KNEE_UP), (1, LEG_UP)],
    sleeves: &[
        // The arm that goes over the leg: in both drawings, and out.
        (0, sleeve(
            [
                &[(7, -85), (3, -85), (-9, -70), (-9, -62), (-4, -62), (1, -70), (4, -75), (6, -79)],
                &[(-9, -71), (-4, -71), (1, -70), (5, -70), (9, -67), (9, -62), (6, -60), (1, -60), (-3, -62), (-8, -63)],
            ],
            [(5, -80), (-4, -68), (6, -64)], Side::Front, (BARE, 4),
        )),
        (1, sleeve(
            [
                &[(33, -85), (20, -81), (8, -73), (8, -68), (24, -71), (32, -73), (35, -78)],
                &[(-10, -66), (4, -66), (4, -53), (-10, -53)],
            ],
            [(32, -79), (8, -69), (-3, -60)], Side::Back, (Limb::SKIN, 5),
        )),
        (2, sleeve(
            [
                &[(-15, -76), (-15, -62), (-31, -62), (-31, -76)],
                &[(-30, -74), (-30, -62), (-62, -62), (-62, -74)],
            ],
            [(-15, -70), (-30, -68), (-59, -68)], Side::Behind, (BARE, 4),
        )),
        // The one that opens.
        (0, sleeve(
            [
                &[(31, -74), (35, -78), (43, -78), (47, -72), (45, -63), (39, -56), (33, -56), (29, -60), (30, -68)],
                &[(14, -73), (16, -76), (20, -77), (25, -74), (29, -70), (29, -67), (33, -66), (38, -62), (38, -55), (31, -55), (25, -59), (21, -63), (19, -69)],
            ],
            [(39, -72), (35, -60), (23, -70)], Side::Front, (SHADED, 6),
        )),
        (1, sleeve(
            [
                &[(51, -69), (58, -70), (68, -68), (68, -57), (61, -53), (54, -51), (49, -53), (50, -62)],
                &[(38, -80), (43, -80), (45, -78), (47, -76), (51, -71), (51, -68), (56, -66), (57, -58), (55, -51), (49, -51), (45, -55), (42, -60), (42, -67), (42, -71), (38, -76)],
            ],
            [(60, -66), (51, -56), (46, -69)], Side::Front, (SHADED, 6),
        )),
        (3, sleeve(
            [
                &[(31, -52), (37, -52), (41, -40), (41, -32), (33, -28), (28, -32), (30, -42)],
                &[(41, -33), (46, -24), (50, -14), (48, -5), (40, -9), (38, -17), (32, -24), (32, -30)],
            ],
            [(34, -47), (37, -31), (44, -9)], Side::Front, (BARE, 4),
        )),
    ],
    arms: &[
        Arm {
            held: [0, 1],
            steps: &[
                step(0, [127, 382], [150, 108]),
                step(16, [152, 285], [160, 115]),
                step(25, [158, 235], [160, 115]),
                step(33, [166, 168], [150, 240]),
                step(50, [163, 164], [150, 230]),
                step(66, [131, 152], [270, 140]),
                step(83, [142, 150], [260, 140]),
                step(100, [157, 141], [260, 140]),
            ],
            looks: &[
                Look { until: 28, sleeves: Some([0, 0]) },
                Look { until: 55, sleeves: Some([2, 2]) },
                Look { until: 100, sleeves: Some([1, 1]) },
            ],
        },
        Arm {
            held: [3, 4],
            steps: &[
                step(0, [108, 220], AS_DRAWN),
                step(16, [96, 195], AS_DRAWN),
                step(33, [84, 152], AS_DRAWN),
                step(50, [78, 122], AS_DRAWN),
                step(66, [82, 136], AS_DRAWN),
                step(83, [104, 188], AS_DRAWN),
                step(100, [132, 251], AS_DRAWN),
            ],
            looks: &[
                Look { until: 20, sleeves: Some([3, 3]) },
                Look { until: 50, sleeves: Some([3, 5]) },
                Look { until: 80, sleeves: Some([4, 5]) },
                Look { until: 100, sleeves: Some([4, 4]) },
            ],
        },
    ],
    turns: None,
};

/// Which limb of both drawings goes so in [`KICK`], in place of the usual way.
pub(super) const INSTEAD: usize = 1;

/// The chest and the coat with the knee up.
#[rustfmt::skip]
const KNEE_UP: Coat = Coat {
    start: (14, -77),
    rows: &[
        b"......................AAAAAAA..",
        b"..666663............99AAAAAAAA.",
        b".222222223.........999AAAAAAAAA",
        b"32111222239........999AAAAAAAAA",
        b".2122122339.......9999AAAAAAAAA",
        b"..221122399.8.....9999AAAAAAAAA",
        b"..222223398.8A...99999AAAAABBBB",
        b"...222429988.D9.999999AAAAABBBB",
        b"....22229888A.99999899AAAAABBBB",
        b".....888889AD9999988999AAAABBB.",
        b".....88889AD99999888999AAAABBB.",
        b"......88AAD999988888999AAAABB..",
        b"......889D9999888888899AAABB...",
        b".......9D9998888888889AAAAB....",
        b"........9998888888888AAAABB....",
        b".........9888888AA89AAAAAB.....",
        b"..........8888AA99AAAAAAB......",
        b"...........8AA99AA9AAABB.......",
        b"............99AA9AAABBB........",
        b"..............99AABBBBB........",
        b"...............ABBBBBB.........",
    ],
};

/// The chest and the coat with the leg up.
#[rustfmt::skip]
const LEG_UP: Coat = Coat {
    start: (38, -80),
    rows: &[
        b".....66......................",
        b"....6666.....................",
        b"3444466......................",
        b"33333666.....................",
        b"333333333....................",
        b".333333322...................",
        b"..333222221..................",
        b"...221111112.................",
        b"....211111222................",
        b"....211111223................",
        b"....21111122.................",
        b"....212222339.8..............",
        b"....2222443998.....889AAAA...",
        b"....32443999888.AD8889AAAAB..",
        b"....4439998888A8D888899AAABB.",
        b"....999388888ADD8888889AAABBB",
        b".....888889AAD888888889AAABBB",
        b".....8889AA8D8888888889AAABBB",
        b".....AAAA9DD8888888888AAAABBB",
        b".....9DDDD88888AA8889AAAABBBB",
        b".....D99888AAAA889AA9AAABBBB.",
        b"......99AAA9998AAA99AAAABBB..",
        b"......AA99999AA9999BBAABBB...",
        b".......999AAA999BBBAAABBB....",
        b"........AA9999BBAAAABBBB.....",
        b".........999BBAAAABBBB.......",
        b"..........99AAAABBB..........",
        b"............DDDDD............",
    ],
};

impl Coat {
    /// The drawing with this over the arm that was there.
    fn put(&self, art: &Art) -> Art {
        let mut art = art.clone();
        for (y, row) in (self.start.1..).zip(self.rows) {
            for (x, pen) in (self.start.0..).zip(*row) {
                let Some(pen) = char::from(*pen).to_digit(16) else { continue };
                let (column, row) = ((x - art.left) as usize, (y - art.top) as usize);
                if x < art.left || y < art.top || column >= art.width || row >= art.height {
                    continue;
                }
                let dot = &mut art.dots[row * art.width + column];
                if *dot != NOTHING {
                    *dot = *dot & !0xF | pen as u16;
                }
            }
        }
        art
    }
}

impl Arm {
    /// How each part is turned and its length, which is zero if it is as in its drawing.
    fn bones(&self, at: i32) -> [Bone; 2] {
        let next = self.steps.iter().position(|step| step.at >= at).unwrap_or(0).max(1);
        let [one, other] = [&self.steps[next - 1], &self.steps[next]];
        let (part, all) = (at - one.at, other.at - one.at);
        [0, 1].map(|i| {
            let between = |a: i32, b: i32| a + (b - a) * part / all;
            Bone {
                angle: between(10 * one.angles[i], 10 * other.angles[i]),
                length: between(one.lengths[i], other.lengths[i]) * FINE / 10,
            }
        })
    }

    fn look(&self, at: i32) -> Option<[usize; 2]> {
        self.looks.iter().find(|look| at <= look.until)?.sleeves
    }
}

/// The arms, cut from their drawings.
pub(super) struct Swinging {
    swing: &'static Swing,
    /// If it goes from the last drawing to the first one.
    is_back: bool,
    sleeves: Vec<[Part; 2]>,
}

/// One of the drawings of a swing: the two of the pair, which are in the order in which they are shown, and then the borrowed ones.
fn drawing<'a>(
    which: usize,
    is_back: bool,
    drawings: &'a [Art; 2],
    borrowed: &'a [Art],
) -> &'a Art {
    match which {
        0 | 1 => &drawings[which ^ usize::from(is_back)],
        _ => &borrowed[which - 2],
    }
}

impl Swing {
    /// One of its drawings with what was under the arms.
    fn bare(&self, which: usize, art: &Art) -> Art {
        let coats = self.coats.iter().filter(|(one, _)| *one == which);
        coats.fold(art.clone(), |art, (_, coat)| coat.put(&art))
    }

    /// The drawings of the pair, in the order in which they are shown, with the chest instead of the arm that opens.
    pub(super) fn both_bare(&self, is_back: bool, drawings: &[Art; 2]) -> [Art; 2] {
        [0, 1].map(|i| self.bare(i ^ usize::from(is_back), &drawings[i]))
    }

    /// The whole body, if it goes through some drawings.
    pub(super) fn body(
        &self,
        is_back: bool,
        drawings: &[Art; 2],
        borrowed: &[Art],
    ) -> Option<Body> {
        let turns = self.turns.as_ref()?;
        let source = |turn: &Turn| {
            let art = self.bare(turn.drawing, drawing(turn.drawing, is_back, drawings, borrowed));
            let is_gone = |place| turn.gone.iter().any(|around| is_inside(around, place));
            let mut body = only(&art, |place, _| !is_gone(place));
            clean(&mut body, &art);
            Source { until: turn.until, joints: turn.joints.to_vec(), drawing: body }
        };
        let poses = turns.poses.iter().map(|(at, joints)| (*at, joints.to_vec())).collect();
        let sources = turns.through.iter().map(source).collect();
        Some(Body::through(turns.rig, poses, sources, is_back, &drawings[0].with_room()))
    }
}

impl Swinging {
    /// The drawings are in the order in which they are shown.
    pub(super) fn new(
        swing: &'static Swing,
        is_back: bool,
        drawings: &[Art; 2],
        borrowed: &[Art],
    ) -> Self {
        let cut = |(from, limb): &(usize, Limb)| {
            let art = drawing(*from, is_back, drawings, borrowed);
            [0, 1].map(|i| {
                Part::new(&only(art, |place, pen| {
                    let is_in = limb.parts.is_some_and(|parts| is_inside(parts[i], place));
                    limb.has(place, pen) && (is_in || limb.is_next_to(1, place))
                }))
            })
        };
        Self { swing, is_back, sleeves: swing.sleeves.iter().map(cut).collect() }
    }

    /// Puts the arms that are on a side of the body. `held` says from where, by the place in each drawing.
    pub(super) fn put(
        &self,
        over: &mut Art,
        (part, all): (i32, i32),
        is_side: impl Fn(Side) -> bool,
        held: impl Fn([Point; 2]) -> Point,
    ) {
        let at = 100 * part / all;
        let at = if self.is_back { 100 - at } else { at };
        for arm in self.swing.arms {
            let Some(look) = arm.look(at) else { continue };
            let limbs = look.map(|sleeve| &self.swing.sleeves[sleeve].1);
            if !is_side(limbs[0].side) {
                continue;
            }
            let shoulders = arm.held.map(|sleeve| self.swing.sleeves[sleeve].1.joint(0));
            let mut from =
                held(if self.is_back { [shoulders[1], shoulders[0]] } else { shoulders });
            let put = |i: usize, bone: Bone, from: Point| {
                let drawn = limbs[i].bone(i);
                let bone =
                    if bone.length == 0 { Bone { length: drawn.length, ..bone } } else { bone };
                let like = Art { dots: Vec::new(), ..*over };
                let place = (limbs[i].joint(i), drawn);
                let dots = turned(&like, &self.sleeves[look[i]][i], place, (from, bone));
                (dots, bone.end(from))
            };
            let bones = arm.bones(at);
            let (upper, elbow) = put(0, bones[0], from);
            from = elbow;
            let (lower, _) = put(1, bones[1], from);
            let is_behind = limbs[0].side == Side::Behind;
            let is_lower_first = is_behind == (limbs[0].front == 1);
            for dots in if is_lower_first { [lower, upper] } else { [upper, lower] } {
                for (dot, part) in over.dots.iter_mut().zip(dots) {
                    if part != NOTHING && !(is_behind && *dot != NOTHING) {
                        *dot = part;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arms_begin_and_end_as_in_the_drawings() {
        for arm in KICK.arms {
            for (at, held) in [(0, 0), (100, 1)] {
                let limb = &KICK.sleeves[arm.held[held]].1;
                assert_eq!(arm.look(at), Some([arm.held[held]; 2]));
                for (i, bone) in arm.bones(at).into_iter().enumerate() {
                    let drawn = limb.bone(i);
                    assert!(drawn.turn_to(bone).abs() < 30, "{at} {i}: {}", drawn.turn_to(bone));
                    let length = (bone.length - drawn.length).abs();
                    assert!(bone.length == 0 || length < 2 * FINE, "{at} {i}: {length}");
                }
            }
        }
    }

    #[test]
    fn a_leg_can_go_out_of_the_place_of_both_drawings() {
        let dots = alloc::vec![0x32; 32 * 64];
        let art = Art { left: -16, top: -64, width: 32, height: 64, dots };
        let drawings = [art.clone(), art.clone()];
        let swing = super::super::turns::TURNS.iter().find(|swing| swing.borrowed.is_empty());
        let body = swing.unwrap().body(false, &drawings, &[]).unwrap().at((1, 2));
        assert_eq!(body.dots.len(), body.width * body.height);
        assert!(body.left < art.left && body.top < art.top);
        assert!(body.left + body.width as i32 > art.left + art.width as i32);
    }

    #[test]
    fn an_arm_has_steps_from_the_beginning_to_the_end() {
        let swings = super::super::turns::TURNS.iter().chain([&KICK]);
        for arm in swings.flat_map(|swing| swing.arms) {
            assert!(arm.steps.is_sorted_by_key(|step| step.at));
            assert_eq!([arm.steps[0].at, arm.steps[arm.steps.len() - 1].at], [0, 100]);
        }
    }

    #[test]
    fn everything_in_the_table_can_be_used() {
        for arm in KICK.arms {
            assert!(arm.looks.is_sorted_by_key(|look| look.until));
            let sleeves =
                arm.looks.iter().filter_map(|look| look.sleeves).flatten().chain(arm.held);
            assert!(sleeves.into_iter().all(|sleeve| sleeve < KICK.sleeves.len()));
        }
        for (_, coat) in KICK.coats {
            assert!(coat.rows.iter().all(|row| row.len() == coat.rows[0].len()));
        }
    }

    #[test]
    fn the_arms_are_put_on_their_side_and_the_same_in_both_ways() {
        let (width, height) = (192, 160);
        let dots = alloc::vec![0x32; width * height];
        let full = Art { left: -96, top: -120, width, height, dots };
        let drawings = [full.clone(), full.clone()];
        let borrowed = [full.clone(), full.clone()];
        let count = |is_back: bool, part: i32, side: fn(Side) -> bool| {
            let swinging = Swinging::new(&KICK, is_back, &drawings, &borrowed);
            let mut art = Art { dots: alloc::vec![NOTHING; width * height], ..full.clone() };
            swinging.put(&mut art, (part, 6), side, |[one, _]| one);
            art.dots().count()
        };
        // With the knee up both arms are in front, and with the leg up one of them is behind it.
        assert!(count(false, 0, |side| side == Side::Back) == 0);
        assert!(count(false, 6, |side| side == Side::Back) > 100);
        assert!(count(false, 3, |side| side == Side::Behind) > 100);
        for part in 0..=6 {
            assert!(count(false, part, |side| side == Side::Front) > 100, "{part}");
        }
        for (part, back) in [(0, 6), (6, 0)] {
            let front = |side| side == Side::Front;
            assert_eq!(count(false, part, front) > 900, count(true, back, front) > 900);
        }
    }

    #[test]
    fn a_coat_is_only_where_the_drawing_is_and_in_its_palette() {
        let mut dots = alloc::vec![NOTHING; 64 * 64];
        // Only half of the place is drawn.
        dots.iter_mut().enumerate().filter(|(i, _)| i % 64 < 40).for_each(|(_, dot)| *dot = 0x31);
        let art = Art { left: 10, top: -90, width: 64, height: 64, dots };
        for (_, coat) in KICK.coats {
            let bare = coat.put(&art);
            assert!(bare.dots().count() == art.dots().count() && bare != art);
            assert!(bare.dots().all(|dot| dot.2 >> 4 == 3));
        }
    }
}
