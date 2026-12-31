//! The middle and the hard punch, crouching. In the first one the fighter turns, and in the other one stands up too.

use super::super::{
    Area, Limb, Point, Side,
    swing::{Arm, BARE, Coat, Look, SHADED, Swing, Turn, Turns, sleeve, step},
};
use crate::between::body::WHOLE;

/// The guard, crouching.
#[rustfmt::skip]
const GUARD: &[Point] = &[
    (-17, -6), (-27, 1), (-32, -21), (-8, -18), (8, -18), (2, -23), (-7, -46), (-15, -58), (8, -45), (6, -28), (-6, -36), (-14, -41),
    (20, -6), (17, 1), (-8, -4), (-20, -42), (-24, -32), (-26, -44),
];
/// The arms are ready for the middle punch.
#[rustfmt::skip]
const ARMED: &[Point] = &[
    (-17, -6), (-27, 1), (-32, -22), (-8, -18), (8, -18), (1, -23), (-12, -46), (-21, -58), (5, -45), (10, -29), (4, -35), (3, -41),
    (20, -6), (17, 1), (-8, -4), (-24, -42), (-33, -30), (-34, -46),
];
/// The elbow comes to the front.
#[rustfmt::skip]
const ELBOW: &[Point] = &[
    (-17, -6), (-27, 1), (-36, -20), (-10, -18), (5, -18), (-2, -23), (-13, -46), (-22, -58), (3, -45), (5, -36), (-7, -38), (-17, -42),
    (18, -6), (15, 1), (-10, -4), (-23, -41), (-26, -29), (-30, -39),
];
/// Then the shoulder.
#[rustfmt::skip]
const SHOULDER: &[Point] = &[
    (-17, -6), (-27, 1), (-36, -20), (-10, -18), (5, -18), (-3, -23), (-14, -47), (-22, -58), (0, -45), (0, -36), (-12, -39), (-22, -42),
    (18, -6), (15, 1), (-10, -4), (-22, -41), (-23, -30), (-26, -39),
];
/// From behind, with the arm out, which is apart.
#[rustfmt::skip]
const TURNED: &[Point] = &[
    (-17, -6), (-26, 1), (-35, -19), (-9, -18), (6, -18), (-3, -23), (-14, -48), (-21, -59), (-18, -42), (-18, -42), (-18, -42), (-18, -42),
    (18, -6), (15, 1), (-10, -4), (3, -46), (5, -41), (5, -35),
];
#[rustfmt::skip]
const OUT: &[Point] = &[
    (-17, -6), (-26, 1), (-34, -19), (-8, -18), (6, -18), (-3, -23), (-13, -48), (-19, -59), (-20, -42), (-20, -42), (-20, -42), (-20, -42),
    (18, -6), (15, 1), (-10, -4), (4, -46), (9, -37), (6, -30),
];
/// The beginning of the hard punch, from behind.
#[rustfmt::skip]
const LOW: &[Point] = &[
    (-14, -8), (-24, 0), (-28, -24), (-7, -23), (9, -24), (3, -30), (-2, -57), (-8, -68), (-10, -48), (-20, -33), (-29, -41), (-30, -49),
    (19, -6), (16, 1), (-2, -8), (15, -52), (22, -46), (16, -40),
];
#[rustfmt::skip]
const LOW_ALONE: &[Point] = &[
    (-14, -8), (-24, 0), (-28, -24), (-7, -23), (9, -24), (3, -30), (-2, -57), (-8, -68), (-10, -48), (-10, -48), (-10, -48), (-10, -48),
    (19, -6), (16, 1), (-2, -8), (15, -52), (22, -46), (16, -40),
];
/// Standing up.
#[rustfmt::skip]
const UP: &[Point] = &[
    (-14, -7), (-25, -1), (-19, -24), (-16, -42), (-3, -42), (-9, -46), (-14, -75), (-16, -88), (-24, -69), (-45, -67), (-43, -80), (-40, -86),
    (18, -9), (15, 0), (5, -22), (7, -67), (13, -57), (6, -54),
];
/// The same with the arm that hits apart.
#[rustfmt::skip]
const UP_ALONE: &[Point] = &[
    (-14, -7), (-25, -1), (-19, -24), (-16, -42), (-3, -42), (-9, -46), (-14, -75), (-16, -88), (-24, -69), (-24, -69), (-24, -69), (-24, -69),
    (18, -9), (15, 0), (5, -22), (7, -67), (13, -57), (13, -57),
];
/// The other arm goes up on its side.
#[rustfmt::skip]
const RAISING: &[Point] = &[
    (-14, -7), (-24, 0), (-21, -25), (-20, -45), (-8, -45), (-15, -50), (-17, -78), (-18, -92), (-26, -76), (-26, -76), (-26, -76), (-26, -76),
    (16, -10), (12, 0), (2, -24), (2, -70), (9, -60), (13, -76),
];
#[rustfmt::skip]
const HIGH: &[Point] = &[
    (-14, -7), (-24, 0), (-23, -26), (-25, -48), (-13, -48), (-21, -55), (-20, -81), (-19, -96), (-29, -84), (-29, -84), (-29, -84), (-29, -84),
    (14, -10), (10, 0), (-1, -27), (-4, -71), (5, -60), (7, -76),
];
/// Going back to the guard, first as from behind and then as from the front.
#[rustfmt::skip]
const LOWER: &[Point] = &[
    (-15, -7), (-25, 0), (-30, -22), (-8, -20), (8, -21), (2, -26), (-5, -51), (-12, -63), (-3, -46), (-10, -31), (-21, -39), (-24, -46),
    (19, -6), (16, 1), (-5, -6), (10, -48), (15, -43), (11, -38),
];
#[rustfmt::skip]
const FRONT: &[Point] = &[
    (-15, -7), (-25, 0), (-30, -22), (-8, -20), (8, -21), (2, -26), (-5, -51), (-12, -63), (3, -48), (0, -32), (-12, -39), (-20, -45),
    (19, -6), (16, 1), (-5, -6), (-17, -46), (-20, -36), (-23, -46),
];

/// Between two drawings that are almost the same.
const fn between(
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
        turns: Some(Turns { rig: &WHOLE, poses, through }),
    }
}

pub(super) const READY: Swing = between(
    [0x8354_ED3B, 0x2D0D_55D9],
    [0x585F_4663, 0xC0DB_A414],
    &[(0, ARMED), (100, ELBOW)],
    &[
        Turn { until: 50, drawing: 0, joints: ARMED, gone: &[] },
        Turn { until: 100, drawing: 1, joints: ELBOW, gone: &[] },
    ],
);

pub(super) const REST: Swing = between(
    [0x8354_ED3B, 0x2075_C6DA],
    [0x585F_4663, 0xBA39_0798],
    &[(0, ARMED), (100, GUARD)],
    &[
        Turn { until: 50, drawing: 0, joints: ARMED, gone: &[] },
        Turn { until: 100, drawing: 1, joints: GUARD, gone: &[] },
    ],
);

#[rustfmt::skip]
pub(super) const PUNCH: Swing = Swing {
    pair: [0x2D0D_55D9, 0x9FC4_3115],
    ken: [0xC0DB_A414, 0x2580_428A],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        // Only where it is held, because the arm goes with the body.
        (0, sleeve([&[(3, -45), (5, -36), (0, -36)], &[(5, -36), (0, -36), (-7, -38)]], [(3, -45), (5, -36), (-7, -38)], Side::Front, (SHADED, 4))),
        (1, sleeve(
            [
                &[(-15, -49), (-24, -47), (-44, -48), (-44, -37), (-30, -38), (-24, -35), (-15, -36)],
                &[(-41, -48), (-70, -48), (-70, -38), (-41, -37)],
            ],
            [(-20, -42), (-42, -42), (-64, -43)], Side::Front, (SHADED, 5),
        )),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [120, 190], [120, 230]),
            step(50, [155, 186], [130, 210]),
            step(75, [172, 182], [180, 220]),
            step(100, [180, 181], [220, 220]),
        ],
        looks: &[Look { until: 30, sleeves: None }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, ELBOW), (25, SHOULDER), (50, TURNED), (100, OUT)],
        through: &[
            Turn { until: 30, drawing: 0, joints: ELBOW, gone: &[] },
            Turn { until: 100, drawing: 1, joints: OUT, gone: &[&[(-29, -50), (-29, -35), (-90, -35), (-90, -50)]] },
        ],
    }),
};

/// The arm that hits, bent.
#[rustfmt::skip]
const LOW_ARM: [Area; 2] = [
    &[(-16, -53), (-8, -53), (-1, -47), (-2, -42), (-5, -37), (-8, -33), (-14, -30), (-20, -30), (-19, -38), (-20, -42)],
    &[(-14, -31), (-21, -28), (-28, -32), (-34, -40), (-36, -50), (-25, -52), (-23, -45), (-22, -40), (-18, -38)],
];
/// Where it goes out of the body.
const OUTSIDE: Area =
    &[(-40, -55), (-17, -52), (-18, -50), (-10, -34), (-8, -32), (-9, -31), (-12, -30), (-40, -30)];

#[rustfmt::skip]
pub(super) const RISE: Swing = Swing {
    pair: [0x283F_9F6A, 0xACCF_F4B1],
    ken: [0x337C_5974, 0x6B9A_F3D0],
    higher: None,
    borrowed: &[],
    coats: &[(0, SIDE_COAT), (0, KNEE_COAT)],
    sleeves: &[
        (0, sleeve(LOW_ARM, [(-9, -47), (-19, -33), (-30, -47)], Side::Front, (BARE, 4))),
        // Only where it is held, because the arm goes with the body.
        (1, sleeve(LOW_ARM, [(-24, -69), (-44, -67), (-42, -83)], Side::Front, (BARE, 4))),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[step(0, [126, 232], [172, 178]), step(100, [174, 277], [201, 161])],
        looks: &[Look { until: 49, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: None }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, LOW), (100, UP)],
        through: &[
            Turn { until: 49, drawing: 0, joints: LOW_ALONE, gone: &[OUTSIDE] },
            Turn { until: 100, drawing: 1, joints: UP, gone: &[] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const UPPERCUT: Swing = Swing {
    pair: [0xACCF_F4B1, 0x238D_939D],
    ken: [0x6B9A_F3D0, 0xFAE2_745E],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        (0, sleeve(
            [
                &[(-17, -72), (-22, -76), (-30, -75), (-38, -74), (-46, -73), (-50, -68), (-50, -61), (-30, -62), (-26, -60), (-19, -63)],
                &[(-50, -60), (-50, -78), (-48, -90), (-34, -90), (-34, -78), (-39, -76), (-39, -70), (-38, -61)],
            ],
            [(-24, -69), (-44, -67), (-42, -83)], Side::Front, (SHADED, 5),
        )),
        (1, sleeve(
            [
                &[(-38, -82), (-38, -102), (-24, -102), (-25, -97), (-29, -94), (-29, -87), (-27, -80), (-34, -80)],
                &[(-38, -98), (-38, -120), (-18, -120), (-18, -110), (-24, -98)],
            ],
            [(-30, -84), (-32, -99), (-28, -114)], Side::Behind, (Limb::ALL, 5),
        )),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [174, 277], [201, 161]),
            step(33, [200, 285], [190, 161]),
            step(66, [238, 284], [160, 155]),
            step(100, [262, 285], [151, 155]),
        ],
        looks: &[Look { until: 50, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, UP_ALONE), (50, RAISING), (100, HIGH)],
        through: &[
            Turn { until: 50, drawing: 0, joints: UP_ALONE, gone: &[&[(-30, -95), (-30, -60), (-70, -60), (-70, -95)]] },
            Turn { until: 100, drawing: 1, joints: HIGH, gone: &[&[(-24, -125), (-24, -97), (-28, -93), (-29, -87), (-33, -84), (-60, -84), (-60, -125)]] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const SIT: Swing = Swing {
    pair: [0x283F_9F6A, 0x2075_C6DA],
    ken: [0x337C_5974, 0xBA39_0798],
    higher: None,
    borrowed: &[],
    coats: &[(0, SIDE_COAT), (0, KNEE_COAT)],
    sleeves: &[
        (0, sleeve(LOW_ARM, [(-9, -47), (-19, -33), (-30, -47)], Side::Front, (BARE, 4))),
        // Only where it is held, because the arm goes with the body.
        (1, sleeve(LOW_ARM, [(8, -45), (6, -28), (-14, -41)], Side::Front, (BARE, 4))),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[step(0, [126, 232], [172, 178]), step(100, [97, 213], [171, 200])],
        looks: &[Look { until: 50, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: None }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, LOW), (50, LOWER), (51, FRONT), (100, GUARD)],
        through: &[
            Turn { until: 50, drawing: 0, joints: LOW_ALONE, gone: &[OUTSIDE] },
            Turn { until: 100, drawing: 1, joints: GUARD, gone: &[] },
        ],
    }),
};

/// The coat and the knee under the arm that hits.
const SIDE_COAT: Coat = Coat {
    start: (-18, -51),
    rows: &[
        b"ba99aaaaaaaaaaa",
        b"ba99aaaaaaaaaaa",
        b"ba99aaaaaaaaaaa",
        b".ba99aaaaaaaaaa",
        b"..ba99aaaaaaaaa",
        b"..ba99aaaaaaaaa",
        b"..ba99aaaaaaaaa",
        b"...ba99aaaaaaaa",
        b"....ba99aaaaaaa",
        b"....ba99aaaaaaa",
        b"....ba99aaaaaaa",
        b".....ba99aaaaaa",
        b"......ba99aaaaa",
        b"......ba99aaaaa",
        b"......ba99aaaaa",
        b".......ba99aaaa",
        b"........ba99aaa",
        b"........ba99aaa",
        b"........ba99aaa",
    ],
};
const KNEE_COAT: Coat =
    Coat { start: (-26, -30), rows: &[b"bba9998888899abc", b"9888888888888889"] };
