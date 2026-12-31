//! Blows in which the whole body turns, and what is seen of it is not the same in both drawings.
//!
//! Somebody has looked for other drawings of the same fighter that are as in the middle of the way, and has said where the
//! joints are in all of them. A leg or an arm that goes behind the body, or too far, is apart.

use super::{
    Point, Side,
    swing::{Arm, Borrowed, Coat, Look, SHADED, Swing, Turn, Turns, sleeve, step},
};
use crate::between::body::{CROUCHED, Rig, WHOLE};

mod crouching;
mod jumping;
mod near;
mod roundhouse;
mod sweep;

pub(super) const TURNS: &[Swing] = &[
    STEP,
    PUNCH,
    LEG_OUT,
    LEG_FAR,
    roundhouse::UP,
    roundhouse::FAR,
    roundhouse::DOWN,
    roundhouse::ROUND,
    sweep::OUT,
    sweep::ROUND,
    sweep::FRONT,
    sweep::GUARD,
    crouching::READY,
    crouching::PUNCH,
    crouching::REST,
    crouching::RISE,
    crouching::UPPERCUT,
    crouching::SIT,
    jumping::TUCKED_JAB,
    jumping::TUCKED_COCKED,
    jumping::COCKED_PUNCH,
    jumping::PUNCH_TUCKED,
    jumping::TUCKED_FALLING,
    jumping::FALLING_OPENING,
    jumping::OPENING_DOWN,
    jumping::KNEE_KICK,
    jumping::KICK_FALLING,
    jumping::GATHERED_KNEE_OUT,
    jumping::KNEE_OUT_KNEE_HIT,
    jumping::GATHERED_FEET_IN,
    jumping::FEET_IN_SIDE_KICK,
    jumping::FEET_IN_FALLING,
    jumping::BEHIND_FOLDED,
    jumping::FOLDED_ROUNDHOUSE,
    jumping::ROUNDHOUSE_BACK,
    jumping::BACK_CLOSED,
    jumping::CLOSED_OPENING,
    near::GUARD_ELBOW_UP,
    near::GUARD_ARMED,
    near::ARMED_ELBOW,
    near::ELBOW_HOOKED,
    near::LOW_OPEN,
    near::OPEN_UPPERCUT,
    near::OPEN_GUARD,
    near::GUARD_KNEE,
    near::KNEE_KICK_LOW,
    near::LEANING_LEG_BACK,
    near::LEANING_IDLE,
    near::GUARD_KNEE_UP,
    near::KNEE_UP_KICK_HIGH,
    near::KICK_HIGH_KICK_DOWN,
    near::KICK_DOWN_KNEE,
    near::GUARD_IDLE,
];

/// Between two drawings that are bent whole, with nothing apart.
const fn between(
    rig: &'static Rig,
    pair: [u32; 2],
    ken: [u32; 2],
    poses: &'static [(i32, &'static [Point])],
    through: &'static [Turn],
) -> Swing {
    Swing {
        pair,
        ken,
        higher: None,
        borrowed: &[],
        coats: &[],
        sleeves: &[],
        arms: &[],
        turns: Some(Turns { rig, poses, through }),
    }
}

/// A drawing that is all there, until a point of the way.
const fn until(until: i32, drawing: usize, joints: &'static [Point]) -> Turn {
    Turn { until, drawing, joints, gone: &[] }
}

/// The joints of the guard, and of the step before a punch.
#[rustfmt::skip]
const GUARD: &[Point] = &[
    (-18, -8), (-23, -1), (-11, -26), (-5, -45), (13, -45), (5, -52), (0, -76), (-7, -90), (20, -73), (20, -60), (10, -67), (4, -73),
    (17, -8), (24, -1), (19, -26), (-15, -70), (-20, -60), (-26, -73),
];
#[rustfmt::skip]
const STEPPED: &[Point] = &[
    (-29, -8), (-41, -1), (-31, -27), (-20, -45), (3, -45), (-7, -51), (-12, -76), (-19, -90), (6, -71), (9, -60), (-4, -64), (-13, -68),
    (22, -10), (17, -1), (11, -26), (-26, -69), (-27, -57), (-32, -67),
];
/// A little after it, when the shoulder begins to come.
#[rustfmt::skip]
const COMING: &[Point] = &[
    (-29, -8), (-42, -1), (-33, -27), (-22, -45), (1, -45), (-9, -51), (-14, -77), (-21, -90), (2, -71), (4, -60), (-9, -64), (-18, -67),
    (21, -10), (16, -1), (9, -26), (-27, -69), (-28, -57), (-33, -67),
];
/// The last one that is still seen from the front.
#[rustfmt::skip]
const NEARLY: &[Point] = &[
    (-29, -8), (-42, -1), (-33, -27), (-23, -45), (0, -45), (-10, -51), (-15, -77), (-23, -90), (-1, -71), (0, -60), (-13, -63), (-22, -66),
    (21, -10), (15, -1), (8, -26), (-27, -69), (-28, -57), (-33, -67),
];
/// From the side, in its drawing, whose arms do not move it, and where it is here.
#[rustfmt::skip]
const ASIDE: &[Point] = &[
    (-12, -8), (-25, -1), (-20, -27), (-14, -44), (5, -44), (-4, -49), (-13, -78), (-23, -87), (-14, -71), (-14, -71), (-14, -71), (-14, -71),
    (26, -10), (20, -1), (11, -26), (-13, -70), (-13, -70), (-13, -70),
];
#[rustfmt::skip]
const TURNED: &[Point] = &[
    (-30, -8), (-43, -1), (-35, -27), (-25, -45), (-3, -45), (-13, -51), (-18, -79), (-26, -90), (-19, -71), (-33, -63), (-45, -63), (-53, -64),
    (20, -11), (13, -1), (6, -26), (-18, -70), (-20, -68), (-22, -66),
];
/// Then its back begins to be seen, with the other elbow.
#[rustfmt::skip]
const TURNING: &[Point] = &[
    (-30, -8), (-43, -1), (-36, -27), (-26, -45), (-5, -45), (-13, -51), (-18, -79), (-27, -91), (-24, -71), (-26, -71), (-28, -71), (-30, -71),
    (19, -11), (11, -1), (4, -26), (0, -73), (3, -65), (4, -59),
];
/// From behind, with the arm out.
#[rustfmt::skip]
const BEHIND: &[Point] = &[
    (-30, -8), (-43, -1), (-37, -27), (-28, -45), (-8, -45), (-14, -51), (-19, -79), (-28, -91), (-29, -71), (-31, -71), (-33, -71), (-35, -71),
    (18, -11), (9, -1), (2, -26), (1, -73), (5, -65), (7, -58),
];

/// From the guard to the step.
const STEP: Swing = Swing {
    pair: [0x26C4_871C, 0x06C3_B96B],
    ken: [0x5C20_9FDE, 0x1E8D_C9B9],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[],
    arms: &[],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, GUARD), (100, STEPPED)],
        through: &[
            Turn { until: 50, drawing: 0, joints: GUARD, gone: &[] },
            Turn { until: 100, drawing: 1, joints: STEPPED, gone: &[] },
        ],
    }),
};

/// The middle and the hard punch from far.
#[rustfmt::skip]
const PUNCH: Swing = Swing {
    pair: [0x06C3_B96B, 0x5DC3_7975],
    ken: [0x1E8D_C9B9, 0xF0C1_627A],
    higher: None,
    borrowed: &[
        // The beginning of a kick from near.
        Borrowed { action: 33, variant: 2, marks: [0xE69B_4699, 0x5C27_FE78] },
    ],
    coats: &[(2, ASIDE_COAT)],
    sleeves: &[
        // Only where it is held, because the arm goes with the body.
        (0, sleeve(
            [&[(-3, -78), (12, -78), (12, -58), (0, -58)], &[(-14, -70), (0, -70), (0, -58), (-14, -60)]],
            [(6, -71), (9, -60), (-13, -68)], Side::Front, (SHADED, 5),
        )),
        (2, sleeve(
            [
                &[(-20, -79), (-10, -79), (-6, -73), (-7, -66), (-12, -61), (-24, -60), (-33, -59), (-37, -62), (-30, -69), (-27, -74)],
                &[(-28, -66), (-31, -73), (-36, -75), (-38, -81), (-41, -86), (-51, -86), (-51, -77), (-44, -76), (-41, -72), (-41, -66), (-37, -61), (-30, -58), (-25, -59)],
            ],
            [(-14, -71), (-32, -64), (-43, -80)], Side::Front, (SHADED, 5),
        )),
        (1, sleeve(
            [
                &[(-24, -78), (-38, -78), (-52, -76), (-52, -65), (-36, -64), (-30, -61), (-22, -64)],
                &[(-49, -77), (-86, -77), (-86, -65), (-49, -65)],
            ],
            [(-29, -71), (-50, -71), (-78, -71)], Side::Front, (SHADED, 6),
        )),
    ],
    arms: &[
        Arm {
            held: [0, 2],
            steps: &[
                step(0, [79, 208], [110, 230]),
                step(33, [132, 190], [160, 190]),
                step(50, [150, 180], [170, 210]),
                step(66, [152, 184], [185, 235]),
                step(83, [168, 182], [200, 265]),
                step(100, [180, 180], [210, 280]),
            ],
            looks: &[
                Look { until: 28, sleeves: None },
                Look { until: 58, sleeves: Some([1, 1]) },
                Look { until: 100, sleeves: Some([2, 2]) },
            ],
        },
    ],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, STEPPED), (17, COMING), (28, NEARLY), (50, TURNED), (62, TURNING), (100, BEHIND)],
        through: &[
            Turn { until: 28, drawing: 0, joints: STEPPED, gone: &[] },
            Turn { until: 58, drawing: 2, joints: ASIDE, gone: &[
                &[(-52, -87), (-36, -87), (-36, -76), (-21, -76), (-24, -72), (-25, -70), (-25, -64), (-23, -60), (-24, -58), (-52, -58)],
            ] },
            Turn { until: 100, drawing: 1, joints: BEHIND, gone: &[&[(-90, -80), (-39, -80), (-37, -76), (-37, -64), (-90, -62)]] },
        ],
    }),
};

/// The chest from the side.
#[rustfmt::skip]
const ASIDE_COAT: Coat = Coat {
    start: (-25, -75),
    rows: &[
        b"....D889DBA99",
        b"...DB889D9988",
        b"..DB889D99888",
        b".DA888BD98888",
        b".DA889D998888",
        b"DA8889D988888",
        b"DA888BD988888",
        b"DA889D9988888",
        b"DA889D9888888",
        b"DA889D9888889",
        b"DBA89D9888899",
        b"DBA9BD9988999",
        b".DBA9D9999999",
        b".DBAAD9999999",
        b"..DBAA9999999",
    ],
};

/// Crouching, with the leg in front bent, out, and as far as it goes. The arms are apart in the first two.
#[rustfmt::skip]
const CROUCHING: &[Point] = &[
    (20, -9), (20, -1), (-3, -3), (-2, -17), (-14, -16), (-6, -23), (-5, -45), (-14, -58), (14, -44), (14, -44), (14, -44), (14, -44),
    (-38, -14), (-33, -4), (-41, 0), (-22, -42), (-22, -42), (-22, -42),
];
#[rustfmt::skip]
const OUT: &[Point] = &[
    (-21, -6), (-24, -1), (1, -4), (-14, -15), (-28, -16), (-20, -22), (-12, -42), (-13, -54), (6, -38), (6, -38), (6, -38), (6, -38),
    (-50, -12), (-66, -3), (-78, 0), (-30, -42), (-30, -42), (-30, -42),
];
#[rustfmt::skip]
const OUT_WITH_ARM: &[Point] = &[
    (-21, -6), (-24, -1), (1, -4), (-14, -15), (-28, -16), (-20, -22), (-12, -42), (-13, -54), (6, -38), (6, -38), (6, -38), (6, -38),
    (-50, -12), (-66, -3), (-78, 0), (-30, -43), (-42, -35), (-19, -40),
];
#[rustfmt::skip]
const FAR: &[Point] = &[
    (-14, -3), (-33, -1), (0, -5), (-14, -11), (-31, -12), (-25, -17), (-10, -34), (-10, -47), (5, -29), (11, -16), (17, -4), (24, 1),
    (-60, -9), (-87, -5), (-102, 0), (-27, -42), (-45, -36), (-18, -33),
];

/// The arm that goes to the ground, and what is not of the body when it is not there.
#[rustfmt::skip]
const LEANING: [&[Point]; 2] = [
    &[(4, -42), (8, -41), (14, -31), (15, -23), (2, -23), (2, -28), (5, -33)],
    &[(2, -27), (15, -27), (15, -14), (13, -9), (13, -2), (5, -2), (-3, -8), (-3, -12), (2, -12)],
];
#[rustfmt::skip]
const BEHIND_THE_KNEE: &[Point] = &[
    (7, -42), (15, -31), (16, -14), (13, -1), (6, -1), (6, -6), (4, -9), (1, -13), (2, -15), (3, -28), (6, -33),
];

/// The middle kick, crouching.
#[rustfmt::skip]
const LEG_OUT: Swing = Swing {
    pair: [0x64A5_8C12, 0xEA79_FE5E],
    ken: [0x2F0F_9766, 0x089F_F9B8],
    higher: Some(1),
    borrowed: &[],
    coats: &[(0, CROUCHING_COAT), (0, CROUCHING_SIDE), (1, OUT_COAT), (1, KNEE_COAT)],
    sleeves: &[
        // The arm in front.
        (0, sleeve(
            [
                &[(-28, -42), (-24, -44), (-18, -43), (-16, -38), (-16, -33), (-20, -31), (-24, -28), (-27, -32)],
                &[(-24, -30), (-18, -34), (-17, -36), (-15, -41), (-8, -42), (-6, -37), (-9, -29), (-10, -22), (-21, -21), (-24, -25)],
            ],
            [(-22, -40), (-19, -27), (-11, -37)], Side::Front, (SHADED, 5),
        )),
        (1, sleeve(
            [
                &[(-28, -46), (-33, -46), (-40, -42), (-46, -36), (-45, -31), (-38, -33), (-29, -37), (-28, -41)],
                &[(-46, -36), (-44, -31), (-36, -31), (-30, -36), (-22, -36), (-15, -38), (-16, -43), (-29, -43), (-38, -40)],
            ],
            [(-30, -43), (-42, -35), (-19, -40)], Side::Front, (SHADED, 5),
        )),
        // The other one.
        (0, sleeve(
            [
                &[(12, -47), (16, -47), (20, -36), (20, -32), (11, -33), (12, -38)],
                &[(20, -34), (20, -22), (9, -22), (7, -28), (2, -28), (1, -38), (8, -38), (12, -34)],
            ],
            [(14, -44), (15, -28), (5, -34)], Side::Front, (SHADED, 5),
        )),
        (1, sleeve(
            LEANING,
            [(6, -38), (9, -25), (8, -6)], Side::Front, (SHADED, 5),
        )),
    ],
    arms: &[
        Arm {
            held: [0, 1],
            steps: &[step(0, [77, 309], [133, 128]), step(100, [146, 348], [144, 235])],
            looks: &[
                Look { until: 49, sleeves: Some([0, 0]) },
                Look { until: 100, sleeves: Some([1, 1]) },
            ],
        },
        Arm {
            held: [2, 3],
            steps: &[step(0, [86, 211], [160, 117]), step(100, [77, 93], [133, 190])],
            looks: &[
                Look { until: 49, sleeves: Some([2, 2]) },
                Look { until: 100, sleeves: Some([3, 3]) },
            ],
        },
    ],
    turns: Some(Turns {
        rig: &CROUCHED,
        poses: &[(0, CROUCHING), (100, OUT)],
        through: &[
            Turn { until: 49, drawing: 0, joints: CROUCHING, gone: &[
                &[(-29, -45), (-24, -44), (-26, -42), (-26, -36), (-22, -27), (-19, -22), (-22, -21), (-29, -28)],
                &[(13, -48), (17, -47), (21, -36), (21, -22), (9, -22), (10, -33), (13, -38)],
            ] },
            Turn { until: 100, drawing: 1, joints: OUT, gone: &[
                &[(-29, -47), (-34, -47), (-47, -36), (-46, -30), (-32, -30), (-30, -36)],
                BEHIND_THE_KNEE,
            ] },
        ],
    }),
};

#[rustfmt::skip]
const LEG_FAR: Swing = Swing {
    pair: [0xEA79_FE5E, 0x8E91_E263],
    ken: [0x089F_F9B8, 0x5D21_D3BB],
    higher: Some(0),
    borrowed: &[],
    coats: &[(0, KNEE_COAT)],
    sleeves: &[
        (0, sleeve(LEANING, [(6, -38), (9, -25), (8, -6)], Side::Front, (SHADED, 5))),
        // Only where it is held, because the arm goes with the body.
        (1, sleeve(LEANING, [(5, -29), (11, -16), (24, 1)], Side::Front, (SHADED, 5))),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[step(0, [77, 93], [133, 190]), step(100, [65, 53], [143, 214])],
        looks: &[Look { until: 50, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: None }],
    }],
    turns: Some(Turns {
        rig: &CROUCHED,
        poses: &[(0, OUT_WITH_ARM), (100, FAR)],
        through: &[
            Turn { until: 50, drawing: 0, joints: OUT_WITH_ARM, gone: &[BEHIND_THE_KNEE] },
            Turn { until: 100, drawing: 1, joints: FAR, gone: &[] },
        ],
    }),
};

/// The coat under the arm in front, and next to the other hand.
#[rustfmt::skip]
const CROUCHING_COAT: Coat = Coat {
    start: (-26, -43),
    rows: &[
        b"DB9988888999.......",
        b"DB9988888999A......",
        b"DB9988888999AAA....",
        b"DB9988888999AAABBBB",
        b"DB988888999AAABBBBB",
        b"DB988888999AAABBBBB",
        b"DB988888999AAABBBBB",
        b"DB988888999AAABBBBB",
        b".DB88888999AAABBBBB",
        b".DB88888999AAABBBBB",
        b".DB88888999AAABBBBB",
        b"..DB88888999AAABBBB",
        b"..DB8888999AAABBBBB",
        b"...DB8888999AAABBBB",
        b"...DB8888999AAABB..",
        b"....DB8888999AAAB..",
        b"....DB888999AAABB..",
        b".....DB888999AAAB..",
        b"......DB888999AA...",
        b"......DBBBBBBBBB...",
        b"......DBBBBBBBBB...",
        b".......DBDDDDDDD...",
    ],
};
#[rustfmt::skip]
const CROUCHING_SIDE: Coat = Coat {
    start: (2, -38),
    rows: &[
        b"..A999AAA",
        b"..A999AAA",
        b".AA999AAA",
        b".AA999AAA",
        b".AA999AAA",
        b".AA999AAA",
        b".AA999AA.",
        b".AA999AA.",
        b".AA999AA.",
        b".AA999AA.",
        b".AA999AA.",
    ],
};
/// The coat and the neck under the hand.
#[rustfmt::skip]
const OUT_COAT: Coat = Coat {
    start: (-29, -43),
    rows: &[
        b"B98888A......",
        b"B988889D88D54",
        b"B988889D89D43",
        b"B988889D89D43",
        b"A988889D88D43",
        b"9888889D88D43",
        b"9888889D88643",
        b"9888889D88643",
    ],
};
/// The trousers under the other hand.
#[rustfmt::skip]
const KNEE_COAT: Coat = Coat {
    start: (-3, -13),
    rows: &[
        b"99AB....",
        b"899AB...",
        b"8899AB..",
        b"88899AB.",
        b"888899AB",
        b"888899AB",
        b"8888999A",
        b"8888999A",
    ],
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everything_in_the_table_can_be_used() {
        for swing in TURNS {
            let turns = swing.turns.as_ref().unwrap();
            let count = turns.rig.held_from.len();
            let drawings = 2 + swing.borrowed.len();
            assert!(turns.poses.is_sorted_by_key(|pose| pose.0));
            assert!([turns.poses[0].0, turns.poses[turns.poses.len() - 1].0] == [0, 100]);
            assert!(turns.poses.iter().all(|pose| pose.1.len() == count));
            assert!(turns.through.is_sorted_by_key(|turn| turn.until));
            assert_eq!(turns.through[turns.through.len() - 1].until, 100);
            for turn in turns.through {
                assert!(turn.joints.len() == count && turn.drawing < drawings);
                assert!(turn.gone.iter().all(|around| around.len() > 2));
            }
            for (drawing, coat) in swing.coats {
                assert!(*drawing < drawings);
                assert!(coat.rows.iter().all(|row| row.len() == coat.rows[0].len()));
            }
            assert!(swing.sleeves.iter().all(|sleeve| sleeve.0 < drawings));
            for arm in swing.arms {
                let sleeves = arm.looks.iter().filter_map(|look| look.sleeves).flatten();
                assert!(sleeves.chain(arm.held).all(|sleeve| sleeve < swing.sleeves.len()));
                assert_eq!(arm.looks[arm.looks.len() - 1].until, 100);
            }
        }
    }

    #[test]
    fn a_way_begins_and_ends_in_its_drawings() {
        for swing in TURNS {
            let turns = swing.turns.as_ref().unwrap();
            let [first, last] = [&turns.through[0], &turns.through[turns.through.len() - 1]];
            assert_eq!([first.drawing, last.drawing], [0, 1]);
            // An arm or a leg that is apart has no length in the drawing.
            let is_same = |drawn: &[Point], pose: &[Point]| {
                let mut both = drawn.iter().zip(pose).enumerate();
                both.all(|(i, (at, now))| at == now || *at == drawn[turns.rig.held_from[i]])
            };
            assert!(is_same(first.joints, turns.poses[0].1), "{:x?}", swing.pair);
            assert!(
                is_same(last.joints, turns.poses[turns.poses.len() - 1].1),
                "{:x?}",
                swing.pair
            );
        }
    }
}
