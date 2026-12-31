//! The hard kick from far. The fighter is seen from behind, and the leg goes up, far, down, and then behind the other one.

use super::super::{
    Area, Limb, Point, Side,
    swing::{Arm, Borrowed, Look, Swing, Turn, Turns, sleeve, step},
};
use crate::between::body::KICKING;

/// Bent over, with the leg behind the other one.
#[rustfmt::skip]
const BENT: &[Point] = &[
    (-14, -8), (-3, -1), (-14, -30), (-14, -48), (-14, -52), (-7, -54), (18, -58), (34, -60), (12, -68), (3, -81), (15, -87), (26, -86),
    (-14, -52), (-14, -52), (-14, -52), (12, -46), (24, -37), (29, -50),
];
/// With the leg up, which is apart until it is there.
#[rustfmt::skip]
const RISEN: &[Point] = &[
    (-15, -8), (-5, -1), (-16, -30), (-13, -49), (-12, -56), (-6, -53), (24, -57), (39, -60), (12, -66), (0, -78), (-3, -84), (-1, -91),
    (-12, -56), (-12, -56), (-12, -56), (18, -48), (31, -39), (30, -51),
];
#[rustfmt::skip]
const RISEN_WHOLE: &[Point] = &[
    (-15, -8), (-5, -1), (-16, -30), (-13, -49), (-12, -56), (-6, -53), (24, -57), (39, -60), (12, -66), (0, -78), (-3, -84), (-1, -91),
    (-43, -82), (-48, -92), (-31, -70), (18, -48), (31, -39), (30, -51),
];
/// With the leg far.
#[rustfmt::skip]
const LEG_FAR: &[Point] = &[
    (-15, -8), (-24, -1), (-17, -30), (-14, -48), (-14, -57), (-6, -53), (24, -61), (39, -69), (17, -69), (2, -75), (-13, -81), (-27, -81),
    (-70, -81), (-76, -91), (-45, -69), (18, -48), (22, -45), (24, -46),
];
#[rustfmt::skip]
const FAR_ALONE: &[Point] = &[
    (-15, -8), (-24, -1), (-17, -30), (-14, -48), (-14, -57), (-6, -53), (24, -61), (39, -69), (17, -69), (2, -75), (-13, -81), (-27, -81),
    (-14, -57), (-14, -57), (-14, -57), (24, -61), (24, -61), (24, -61),
];
/// With the leg bent, going down.
#[rustfmt::skip]
const LOWER: &[Point] = &[
    (-15, -8), (-28, -1), (-15, -28), (-9, -46), (-10, -54), (0, -53), (26, -61), (38, -68), (16, -70), (4, -66), (-9, -69), (-21, -69),
    (-10, -54), (-10, -54), (-10, -54), (26, -61), (26, -61), (26, -61),
];
/// With the leg behind the other one.
#[rustfmt::skip]
const PASSED: &[Point] = &[
    (-14, -8), (-25, -1), (-9, -29), (0, -47), (4, -48), (9, -52), (25, -68), (34, -75), (17, -71), (9, -64), (0, -65), (-10, -64),
    (4, -48), (4, -48), (4, -48), (25, -68), (25, -68), (25, -68),
];

const ALL: (u16, i32) = (Limb::ALL, 6);
/// The leg in each drawing: up, far, bent, and behind the other one.
#[rustfmt::skip]
const UP_LEG: [Area; 2] = [
    &[(-4, -62), (-14, -67), (-28, -80), (-40, -82), (-44, -75), (-38, -66), (-30, -60), (-27, -48), (-14, -46), (-8, -54)],
    &[(-27, -80), (-34, -83), (-34, -88), (-42, -95), (-54, -95), (-52, -86), (-45, -74), (-39, -66), (-31, -62), (-25, -70)],
];
#[rustfmt::skip]
const FAR_LEG: [Area; 2] = [
    &[(-10, -63), (-9, -50), (-14, -47), (-27, -49), (-30, -52), (-31, -67)],
    &[(-28, -68), (-27, -50), (-37, -55), (-55, -63), (-57, -68), (-68, -74), (-77, -76), (-80, -91), (-72, -92), (-66, -82), (-50, -80), (-46, -80), (-40, -72)],
];
#[rustfmt::skip]
const BENT_LEG: [Area; 2] = [
    &[(-5, -58), (-12, -62), (-30, -67), (-38, -67), (-45, -60), (-36, -58), (-34, -56), (-34, -52), (-36, -48), (-36, -45), (-30, -45), (-22, -49), (-16, -45), (-5, -47)],
    &[(-48, -60), (-40, -59), (-36, -58), (-34, -56), (-34, -52), (-36, -48), (-36, -46), (-41, -37), (-48, -36), (-60, -39), (-64, -50), (-60, -51), (-55, -48), (-47, -50)],
];
#[rustfmt::skip]
const LOW_LEG: [Area; 2] = [
    &[(2, -36), (12, -36), (20, -31), (20, -25), (15, -18), (8, -18), (1, -25), (-1, -30)],
    &[(16, -28), (22, -23), (32, -22), (33, -4), (21, -4), (20, -13), (11, -20)],
];
/// Where the leg was in the drawing in which it is behind.
const BEHIND: Area =
    &[(2, -36), (12, -37), (22, -31), (34, -22), (34, -3), (20, -3), (8, -17), (-1, -25), (0, -30)];

#[rustfmt::skip]
pub(super) const UP: Swing = Swing {
    pair: [0x5C48_0D1C, 0x94B3_9CFF],
    ken: [0x0ABF_A5C7, 0x55CA_E02B],
    higher: None,
    borrowed: &[Borrowed { action: 33, variant: 5, marks: [0x364E_42AF, 0x1849_A39C] }],
    coats: &[],
    sleeves: &[
        // Only where it is held, because it is not seen.
        (0, sleeve(LOW_LEG, [(-14, -52), (-14, -30), (-14, -8)], Side::Behind, ALL)),
        (1, sleeve(UP_LEG, [(-12, -56), (-31, -70), (-45, -85)], Side::Behind, ALL)),
        (2, sleeve(BENT_LEG, [(-10, -54), (-38, -59), (-46, -42)], Side::Behind, ALL)),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [100, 90], [220, 220]),
            step(33, [150, 80], [250, 170]),
            step(66, [188, 178], [265, 230]),
            step(100, [216, 227], [236, 205]),
        ],
        looks: &[
            Look { until: 10, sleeves: None },
            Look { until: 50, sleeves: Some([2, 2]) },
            Look { until: 100, sleeves: Some([1, 1]) },
        ],
    }],
    turns: Some(Turns {
        rig: &KICKING,
        poses: &[(0, BENT), (100, RISEN)],
        through: &[
            Turn { until: 50, drawing: 0, joints: BENT, gone: &[] },
            Turn { until: 100, drawing: 1, joints: RISEN, gone: &[
                &[(-6, -67), (-26, -86), (-34, -98), (-60, -98), (-46, -70), (-28, -50), (-22, -58), (-12, -63)],
            ] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const FAR: Swing = Swing {
    pair: [0x94B3_9CFF, 0x1D65_CE96],
    ken: [0x55CA_E02B, 0xEB9F_8E71],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[],
    arms: &[],
    turns: Some(Turns {
        rig: &KICKING,
        poses: &[(0, RISEN_WHOLE), (100, LEG_FAR)],
        through: &[
            Turn { until: 49, drawing: 0, joints: RISEN_WHOLE, gone: &[] },
            Turn { until: 100, drawing: 1, joints: LEG_FAR, gone: &[] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const DOWN: Swing = Swing {
    pair: [0x1D65_CE96, 0x364E_42AF],
    ken: [0xEB9F_8E71, 0x1849_A39C],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        (0, sleeve(FAR_LEG, [(-12, -55), (-40, -65), (-70, -81)], Side::Front, ALL)),
        (1, sleeve(BENT_LEG, [(-10, -54), (-38, -59), (-46, -42)], Side::Front, ALL)),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [200, 208], [297, 340]),
            step(50, [190, 160], [297, 250]),
            step(100, [190, 115], [285, 188]),
        ],
        looks: &[Look { until: 49, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &KICKING,
        poses: &[(0, FAR_ALONE), (100, LOWER)],
        through: &[
            Turn { until: 49, drawing: 0, joints: FAR_ALONE, gone: &[&[(-28, -72), (-28, -50), (-90, -60), (-90, -98)]] },
            Turn { until: 100, drawing: 1, joints: LOWER, gone: &[&[(-28, -70), (-28, -47), (-70, -30), (-70, -70)]] },
        ],
    }),
};

#[rustfmt::skip]
pub(super) const ROUND: Swing = Swing {
    pair: [0x364E_42AF, 0xE682_99E4],
    ken: [0x1849_A39C, 0x1262_9F41],
    higher: None,
    borrowed: &[],
    coats: &[],
    sleeves: &[
        (0, sleeve(BENT_LEG, [(-10, -54), (-38, -59), (-46, -42)], Side::Behind, ALL)),
        (1, sleeve(LOW_LEG, [(4, -48), (12, -28), (25, -14)], Side::Behind, ALL)),
    ],
    arms: &[Arm {
        held: [0, 1],
        steps: &[
            step(0, [190, 115], [285, 188]),
            step(16, [176, 105], [280, 188]),
            step(50, [128, 75], [250, 188]),
            step(100, [68, 47], [215, 190]),
        ],
        looks: &[Look { until: 50, sleeves: Some([0, 0]) }, Look { until: 100, sleeves: Some([1, 1]) }],
    }],
    turns: Some(Turns {
        rig: &KICKING,
        poses: &[(0, LOWER), (100, PASSED)],
        through: &[
            Turn { until: 10, drawing: 0, joints: LOWER, gone: &[&[(-28, -70), (-28, -47), (-70, -30), (-70, -70)]] },
            Turn { until: 100, drawing: 1, joints: PASSED, gone: &[BEHIND] },
        ],
    }),
};
