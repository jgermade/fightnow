//! The hard kick, crouching. The fighter turns all around: is seen from the side, from behind, from the other side, and from the front.

use super::super::{
    Limb, Point, Side,
    swing::{AS_DRAWN, Arm, Coat, Look, SHADED, Swing, Turn, Turns, sleeve, step},
};
use crate::between::body::WHOLE;

const ALL: (u16, i32) = (Limb::ALL, 5);
/// Without the clothes, nor the hair of *Ken*, which has the pens of the ribbon of *Ryu*.
const NOT_HAIR: u16 = SHADED & !Limb::RIBBON;

/// With the leg bent under the body.
#[rustfmt::skip]
const FOLDED: &[Point] = &[
    (-14, -4), (-12, 1), (2, -9), (5, -14), (4, -17), (1, -24), (-7, -47), (-17, -58), (-9, -41), (-11, -28), (-28, -27), (-37, -26),
    (-20, -7), (-24, -2), (-34, -11), (-7, -47), (-7, -47), (-7, -47),
];
/// Beginning to go out.
#[rustfmt::skip]
const LOOSE: &[Point] = &[
    (-14, -4), (-12, 1), (2, -9), (4, -14), (3, -17), (2, -23), (-7, -47), (-16, -58), (-12, -41), (-16, -28), (-31, -25), (-39, -24),
    (-23, -7), (-27, -2), (-37, -11), (4, -42), (8, -30), (10, -18),
];
/// With the leg out, seen from behind.
#[rustfmt::skip]
const SPREAD: &[Point] = &[
    (-14, -4), (-12, 1), (2, -9), (4, -15), (0, -16), (4, -22), (-7, -46), (-14, -57), (-20, -39), (-30, -27), (-36, -21), (-39, -19),
    (-75, -7), (-86, -12), (-45, -12), (9, -37), (17, -24), (26, -12),
];
/// The same without the leg.
#[rustfmt::skip]
const SPREAD_ALONE: &[Point] = &[
    (-14, -4), (-12, 1), (2, -9), (4, -15), (4, -15), (4, -22), (-7, -46), (-14, -57), (-20, -39), (-30, -27), (-36, -21), (-39, -19),
    (4, -15), (4, -15), (4, -15), (9, -37), (17, -24), (26, -12),
];
/// The hand goes to the ground before the rest.
#[rustfmt::skip]
const TURNING: &[Point] = &[
    (-14, -4), (-12, 1), (5, -11), (2, -16), (-7, -17), (-1, -23), (-6, -46), (-11, -57), (-17, -40), (-25, -28), (-31, -22), (-34, -20),
    (-64, -6), (-73, -8), (-41, -14), (6, -39), (12, -25), (16, -12),
];
#[rustfmt::skip]
const HALF: &[Point] = &[
    (-14, -4), (-12, 1), (6, -11), (1, -16), (-10, -18), (-4, -24), (-5, -46), (-10, -57), (-14, -41), (-20, -30), (-26, -24), (-28, -22),
    (-58, -5), (-66, -4), (-39, -15), (2, -41), (4, -27), (-5, -8),
];
/// Around, with a hand on the ground.
#[rustfmt::skip]
const AROUND: &[Point] = &[
    (-14, -4), (-12, 1), (11, -14), (-2, -18), (-20, -20), (-12, -26), (-3, -46), (-5, -56), (-3, -46), (-3, -46), (-3, -46), (-3, -46),
    (-42, -3), (-47, 1), (-33, -19), (-3, -42), (-3, -28), (-14, -8),
];
#[rustfmt::skip]
const AROUND_ALONE: &[Point] = &[
    (-14, -4), (-12, 1), (11, -14), (-2, -18), (-2, -18), (-12, -26), (-3, -46), (-5, -56), (-3, -46), (-3, -46), (-3, -46), (-3, -46),
    (-2, -18), (-2, -18), (-2, -18), (-3, -42), (-3, -28), (-14, -8),
];
/// The same, with the other arm, which is not seen.
#[rustfmt::skip]
const AROUND_ARMS: &[Point] = &[
    (-14, -4), (-12, 1), (11, -14), (-2, -18), (-2, -18), (-12, -26), (-3, -46), (-5, -56), (12, -43), (17, -33), (18, -25), (15, -17),
    (-2, -18), (-2, -18), (-2, -18), (-3, -42), (-3, -28), (-14, -8),
];
/// The last one that is seen from behind.
#[rustfmt::skip]
const STILL: &[Point] = &[
    (-14, -4), (-12, 1), (12, -11), (-2, -17), (-2, -17), (-7, -25), (0, -46), (0, -56), (13, -42), (18, -33), (19, -25), (16, -17),
    (-2, -17), (-2, -17), (-2, -17), (-4, -42), (-6, -28), (-14, -9),
];
/// Half of the way to be on a knee.
#[rustfmt::skip]
const RISING: &[Point] = &[
    (-14, -4), (-12, 1), (13, -9), (-1, -17), (-1, -17), (-3, -24), (2, -46), (3, -57), (15, -42), (20, -32), (21, -24), (18, -16),
    (-1, -17), (-1, -17), (-1, -17), (-8, -39), (-14, -26), (-15, -10),
];
/// On a knee, seen from the front, looking to the other side.
#[rustfmt::skip]
const KNEELING: &[Point] = &[
    (-13, -4), (-11, 1), (14, -5), (0, -16), (0, -16), (5, -22), (7, -45), (10, -57), (19, -42), (22, -32), (23, -24), (20, -16),
    (0, -16), (0, -16), (0, -16), (-11, -37), (-20, -25), (-18, -10),
];
#[rustfmt::skip]
const KNEELING_WHOLE: &[Point] = &[
    (-13, -4), (-11, 1), (14, -5), (0, -16), (12, -18), (5, -22), (7, -45), (10, -57), (7, -45), (7, -45), (7, -45), (7, -45),
    (33, -2), (37, 1), (28, -9), (7, -45), (7, -45), (7, -45),
];
/// The middle of the way to the guard, first as in the drawing before it and then as in the one after it.
#[rustfmt::skip]
const COMING: &[Point] = &[
    (-13, -4), (-11, 1), (10, -7), (-1, -17), (10, -18), (3, -22), (3, -45), (3, -57), (3, -45), (3, -45), (3, -45), (3, -45),
    (27, -3), (31, 0), (20, -9), (3, -45), (3, -45), (3, -45),
];
#[rustfmt::skip]
const COME: &[Point] = &[
    (-12, -5), (-20, 1), (-13, -16), (-6, -18), (9, -18), (2, -22), (1, -44), (-1, -57), (1, -44), (1, -44), (1, -44), (1, -44),
    (25, -4), (23, 1), (14, -9), (1, -44), (1, -44), (1, -44),
];
/// Crouching again.
#[rustfmt::skip]
const CROUCHED: &[Point] = &[
    (-12, -5), (-20, 1), (-20, -17), (-8, -18), (8, -18), (0, -22), (-3, -44), (-6, -57), (-3, -44), (-3, -44), (-3, -44), (-3, -44),
    (22, -5), (20, 1), (9, -9), (-3, -44), (-3, -44), (-3, -44),
];

#[rustfmt::skip]
pub(super) const OUT: Swing = Swing {
    pair: [0x2CF0_9534, 0xBD3A_3891],
    ken: [0xB1A6_3609, 0xF751_AAD8],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        (0, sleeve([&[(4, -18), (-36, -18), (-36, -6)], &[(-36, -14), (-9, -12), (-9, 2)]], [(3, -17), (-34, -11), (-18, -5)], Side::Front, ALL)),
        (1, sleeve(
            [
                &[(8, -24), (-20, -23), (-47, -20), (-47, -4), (-30, -7), (-4, -8), (0, -5), (8, -12)],
                &[(-43, -19), (-57, -18), (-72, -13), (-80, -10), (-86, -14), (-92, -14), (-90, -6), (-80, 2), (-74, 0), (-70, -4), (-55, -3), (-43, -4)],
            ],
            [(0, -16), (-45, -12), (-75, -7)], Side::Front, ALL,
        )),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [171, 90], [370, 100]),
            step(50, [174, 140], [390, 170]),
            step(75, [175, 163], [425, 250]),
            step(100, [175, 171], [452, 304]),
        ],
        looks: &[Look { until: 40, sleeves: None }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, FOLDED), (25, LOOSE), (100, SPREAD)],
        through: &[
            Turn { until: 40, drawing: 0, joints: FOLDED, gone: &[] },
            Turn { until: 100, drawing: 1, joints: SPREAD_ALONE, gone: &[&[(-26, -24), (-26, -7), (-60, 6), (-96, 6), (-96, -20), (-50, -21)]] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const ROUND: Swing = Swing {
    pair: [0xBD3A_3891, 0x0221_EF52],
    ken: [0xF751_AAD8, 0xC0E2_57E6],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        // The arm that goes away behind the body.
        (0, sleeve(
            [
                &[(-24, -45), (-15, -44), (-13, -30), (-24, -26), (-35, -28)],
                &[(-36, -31), (-24, -28), (-25, -21), (-40, -17), (-42, -24)],
            ],
            [(-20, -39), (-30, -27), (-38, -20)], Side::Behind, ALL,
        )),
        // Only where it is held, because it is not seen.
        (1, sleeve([&[(-12, -42), (-14, -30), (-6, -30)], &[(-14, -30), (-6, -30), (-10, -20)]], [(-12, -42), (-10, -30), (-10, -20)], Side::Behind, ALL)),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[step(0, [130, 139], [156, 106]), step(100, [80, 90], [120, 100])],
        looks: &[Look { until: 40, sleeves: None }, Look { until: 80, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: None }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, SPREAD), (33, TURNING), (50, HALF), (100, AROUND)],
        through: &[
            Turn { until: 40, drawing: 0, joints: SPREAD, gone: &[] },
            Turn { until: 100, drawing: 1, joints: AROUND, gone: &[] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const FRONT: Swing = Swing {
    pair: [0x0221_EF52, 0xBCB9_55FB],
    ken: [0xC0E2_57E6, 0x3775_706C],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        // The leg that goes behind the body, from one side to the other one.
        (0, sleeve(
            [
                &[(-14, -26), (-28, -25), (-38, -20), (-38, -12), (-24, -10), (-14, -12)],
                &[(-24, -14), (-30, -20), (-36, -20), (-44, -8), (-50, -2), (-48, 3), (-32, 3), (-32, -3)],
            ],
            [(-18, -20), (-33, -18), (-42, -3)], Side::Behind, ALL,
        )),
        (1, sleeve(
            [
                &[(18, -20), (25, -18), (32, -14), (32, -4), (20, -2)],
                &[(26, -18), (32, -14), (38, -6), (40, 3), (30, 3), (22, -2)],
            ],
            [(12, -18), (28, -9), (35, -1)], Side::Behind, ALL,
        )),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [172, 121], [151, 175]),
            step(33, [165, 105], [80, 170]),
            step(50, [40, 60], [110, 100]),
            step(100, [29, 49], [184, 106]),
        ],
        looks: &[Look { until: 45, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, AROUND_ARMS), (33, STILL), (50, RISING), (100, KNEELING)],
        through: &[
            Turn { until: 45, drawing: 0, joints: AROUND_ALONE, gone: &[&[(-20, -20), (-30, -23), (-38, -24), (-60, -6), (-60, 6), (-28, 6), (-20, -8)]] },
            Turn { until: 100, drawing: 1, joints: KNEELING, gone: &[&[(15, -16), (24, -13), (26, -18), (50, -6), (50, 6), (18, 6), (20, -4)]] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const GUARD: Swing = Swing {
    pair: [0xBCB9_55FB, 0x6D6B_08A3],
    ken: [0x3775_706C, 0x7E18_9997],
    higher: None,
    borrowed: &[],
    coats: &[(0, SIDE_COAT), (0, THIGH_COAT), (1, ARM_COAT), (1, HAND_COAT)],
    sleeves: &[
        // The arm that was on the ground.
        (0, sleeve(
            [
                &[(-19, -38), (-12, -41), (-6, -39), (-2, -33), (-3, -28), (-10, -24), (-13, -23), (-26, -23), (-26, -30)],
                &[(-26, -29), (-13, -25), (-14, -19), (-10, -11), (-13, -11), (-17, -14), (-16, -5), (-26, -6)],
            ],
            [(-11, -36), (-20, -25), (-20, -10)], Side::Front, (SHADED, 2),
        )),
        (1, sleeve(
            [
                &[(-22, -35), (-11, -35), (-9, -26), (-20, -25)],
                &[(-22, -34), (-21, -41), (-17, -45), (-10, -45), (-9, -38), (-12, -35), (-12, -30), (-10, -25), (-21, -25)],
            ],
            [(-20, -40), (-16, -28), (-13, -42)], Side::Front, (NOT_HAIR, 4),
        )),
        // The other one.
        (0, sleeve(
            [
                &[(15, -48), (22, -44), (23, -29), (16, -29), (17, -38)],
                &[(15, -30), (27, -30), (27, -15), (24, -12), (15, -14), (14, -22)],
            ],
            [(18, -42), (21, -31), (21, -15)], Side::Front, (SHADED, 4),
        )),
        (1, sleeve(
            [
                &[(12, -47), (19, -48), (22, -40), (22, -26), (10, -25), (11, -33), (14, -34), (14, -39), (12, -41)],
                &[(0, -46), (9, -47), (14, -36), (20, -30), (18, -25), (4, -25), (3, -36)],
            ],
            [(15, -42), (14, -29), (5, -41)], Side::Front, (SHADED, 4),
        )),
    ],
    arms: &[
        Arm {
            held: [0, 1],
            steps: &[
                step(0, [129, 90], [142, 150]),
                step(50, [122, 185], [130, 150]),
                step(100, [72, 282], [126, 143]),
            ],
            looks: &[Look { until: 50, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: Some([0, 1]) }],
        },
        Arm {
            held: [2, 3],
            steps: &[
                step(0, [75, 90], AS_DRAWN),
                step(50, [85, 165], AS_DRAWN),
                step(100, [94, 233], AS_DRAWN),
            ],
            looks: &[Look { until: 50, sleeves: Some([2, 2]) }, Look { until: 100, sleeves: Some([3, 3]) }],
        },
    ],
    turns: Some(Turns {
        rig: &WHOLE,
        poses: &[(0, KNEELING_WHOLE), (50, COMING), (51, COME), (100, CROUCHED)],
        through: &[
            Turn { until: 50, drawing: 0, joints: KNEELING_WHOLE, gone: &[
                &[(-13, -42), (-16, -40), (-30, -30), (-30, -5), (-18, -5), (-9, -13), (-13, -20), (-9, -26), (-11, -32)],
                &[(17, -29), (30, -29), (30, -17), (25, -17), (15, -22), (16, -26)],
            ] },
            Turn { until: 100, drawing: 1, joints: CROUCHED, gone: &[
                &[(-30, -50), (-17, -50), (-17, -28), (-12, -26), (-12, -25), (-30, -25)],
            ] },
        ],
    }),
};

/// The coat under the arm that was on the ground, and the leg under the other hand.
const SIDE_COAT: Coat = Coat {
    start: (-15, -40),
    rows: &[
        b".ba9888999999",
        b".ba9888999999",
        b".ba9888999999",
        b"..ba988899999",
        b"..ba988899999",
        b"...ba98889999",
        b"...ba98889999",
        b"...ba98889999",
        b"....ba9888999",
        b".....ba988899",
        b".....ba988899",
        b".....ba988899",
        b".....ba988899",
        b"......ba98889",
    ],
};
const THIGH_COAT: Coat = Coat {
    start: (15, -21),
    rows: &[
        b"ba.........",
        b"aab........",
        b"9aaab......",
        b"a99aaab....",
        b"ba9999aab..",
        b"cba99899aab",
        b"dcba998889a",
        b"dccbaa99889",
    ],
};
/// The coat under the forearm in front, and under the other hand.
const ARM_COAT: Coat = Coat {
    start: (0, -46),
    rows: &[
        b"88888999aaab..",
        b"88888999aaab..",
        b"88888999aaab..",
        b"88888999aaab..",
        b"88888999aaab..",
        b"88888999aaab..",
        b"88888999aaab..",
        b"8888999aaabb55",
        b"8888999aaabb55",
        b"8888999aaabb55",
        b"8888999aaabb55",
        b"8888999aaabb55",
        b"8888999aaabb55",
        b"8888999aaabb..",
        b"888999aaabbb..",
        b"888999aaabbb..",
        b"888999aaabbb..",
        b"888999aaabbb..",
        b"888999aaabbb..",
    ],
};
const HAND_COAT: Coat = Coat {
    start: (-17, -45),
    rows: &[
        b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998",
        b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998", b"db998",
    ],
};
