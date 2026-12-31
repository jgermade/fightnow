//! The blows in a jump, and the way down after them.

use super::super::{
    Point,
    swing::{Borrowed, Swing},
};
use super::{between, until};
use crate::between::body::FLYING;

/// Going up, with the legs and the arms in.
#[rustfmt::skip]
const TUCKED: &[Point] = &[
    (12, -64), (16, -60), (-3, -61), (16, -46), (17, -36), (8, -60), (-20, -54), (5, -44), (9, -36),
    (0, -90), (-15, -99), (8, -84), (13, -71), (-2, -76), (-8, -78), (-16, -84), (-14, -69), (-18, -74), (-23, -77),
];

/// The light punch.
#[rustfmt::skip]
const JAB: &[Point] = &[
    (12, -65), (17, -60), (3, -62), (18, -48), (15, -38), (7, -60), (-12, -50), (3, -42), (5, -33),
    (-2, -92), (-14, -99), (12, -87), (26, -78), (10, -78), (3, -80), (-18, -83), (-31, -73), (-37, -68), (-45, -62),
];

/// Before the punch, from the front.
#[rustfmt::skip]
const COCKED: &[Point] = &[
    (9, -66), (15, -62), (6, -60), (10, -46), (10, -33), (5, -62), (-20, -54), (2, -46), (5, -40),
    (5, -92), (0, -104), (16, -95), (34, -98), (23, -91), (18, -87), (-17, -85), (-27, -75), (-23, -66), (-17, -62),
];

/// The middle and the hard punch, from behind.
#[rustfmt::skip]
const PUNCH: &[Point] = &[
    (13, -64), (18, -60), (-6, -48), (17, -50), (16, -42), (8, -62), (-14, -62), (-4, -52), (-2, -50),
    (-6, -90), (-16, -96), (12, -91), (32, -91), (20, -85), (16, -84), (-15, -82), (-27, -76), (-40, -71), (-50, -67),
];

/// The arms down, after a blow.
#[rustfmt::skip]
const FALLING: &[Point] = &[
    (14, -62), (18, -58), (0, -60), (19, -45), (20, -34), (10, -58), (-17, -51), (9, -42), (12, -33),
    (3, -89), (-12, -98), (10, -82), (18, -68), (13, -60), (8, -56), (-13, -82), (-11, -67), (-14, -61), (-17, -58),
];

/// The legs begin to open.
#[rustfmt::skip]
const OPENING: &[Point] = &[
    (12, -63), (16, -58), (-6, -57), (10, -42), (10, -29), (6, -58), (-14, -46), (3, -30), (3, -20),
    (6, -88), (-6, -99), (15, -83), (16, -69), (0, -71), (-8, -73), (-12, -82), (-20, -75), (-15, -72), (-17, -68),
];

/// Before the ground, with the arms up.
#[rustfmt::skip]
const DOWN: &[Point] = &[
    (10, -66), (17, -62), (17, -53), (3, -42), (1, -27), (0, -62), (-4, -45), (8, -20), (6, -6),
    (5, -88), (5, -101), (24, -85), (10, -80), (10, -92), (14, -97), (-8, -82), (-18, -82), (-13, -98), (-6, -103),
];

/// The knee up, before the kick.
#[rustfmt::skip]
const KNEE: &[Point] = &[
    (12, -63), (18, -56), (0, -50), (10, -30), (9, -17), (6, -60), (-21, -56), (-6, -44), (-2, -41),
    (6, -89), (-4, -100), (16, -83), (16, -69), (-1, -71), (-8, -73), (-12, -82), (-20, -75), (-16, -72), (-18, -68),
];

/// The light and the middle kick, jumping up.
#[rustfmt::skip]
const KICK: &[Point] = &[
    (16, -58), (8, -50), (-5, -38), (6, -19), (1, -7), (14, -55), (-8, -68), (-29, -79), (-34, -93),
    (7, -88), (-5, -97), (18, -82), (27, -69), (13, -67), (8, -71), (-9, -84), (-12, -76), (-12, -76), (-12, -76),
];

/// Jumping to a side, with the legs and the arms in.
#[rustfmt::skip]
const GATHERED: &[Point] = &[
    (12, -72), (18, -66), (0, -64), (11, -48), (10, -31), (10, -66), (-12, -52), (21, -45), (24, -32),
    (-2, -96), (-16, -101), (4, -92), (6, -81), (-5, -71), (-8, -62), (-17, -86), (-17, -80), (-13, -74), (-10, -72),
];

/// The knee begins to come out.
#[rustfmt::skip]
const KNEE_OUT: &[Point] = &[
    (6, -73), (16, -72), (15, -66), (14, -50), (13, -35), (2, -70), (-17, -54), (8, -53), (19, -45),
    (-4, -96), (-16, -101), (9, -96), (18, -86), (12, -79), (7, -77), (-20, -86), (-12, -75), (-21, -70), (-27, -66),
];

/// The light kick to a side, which is a knee.
#[rustfmt::skip]
const KNEE_HIT: &[Point] = &[
    (4, -72), (16, -73), (30, -70), (17, -54), (10, -42), (-2, -68), (-24, -48), (0, -54), (3, -45),
    (-6, -95), (-18, -102), (14, -96), (22, -88), (22, -84), (20, -80), (-20, -82), (-28, -66), (-34, -56), (-34, -51),
];

/// The feet in front, before the kick and after it.
#[rustfmt::skip]
const FEET_IN: &[Point] = &[
    (10, -74), (20, -70), (1, -55), (-5, -44), (-9, -38), (2, -70), (-14, -62), (-12, -48), (-16, -35),
    (0, -95), (-12, -101), (10, -94), (17, -82), (7, -79), (1, -77), (-15, -84), (-9, -79), (-21, -79), (-27, -79),
];

/// The middle and the hard kick to a side.
#[rustfmt::skip]
const SIDE_KICK: &[Point] = &[
    (12, -70), (16, -64), (22, -53), (-5, -55), (-24, -62), (0, -66), (-25, -62), (-54, -56), (-68, -63),
    (3, -95), (-6, -101), (22, -95), (29, -81), (16, -83), (10, -87), (-14, -87), (-26, -79), (-36, -73), (-43, -69),
];

/// From behind, before the hard kick.
#[rustfmt::skip]
const BEHIND: &[Point] = &[
    (4, -64), (-4, -62), (-27, -57), (-5, -41), (-5, -27), (11, -60), (9, -40), (13, -18), (11, -5),
    (3, -92), (4, -103), (-9, -87), (-28, -87), (-21, -95), (-17, -100), (22, -87), (34, -87), (34, -87), (34, -87),
];

/// The leg is folded over itself.
#[rustfmt::skip]
const FOLDED: &[Point] = &[
    (4, -64), (2, -58), (-22, -66), (-25, -70), (-24, -74), (0, -55), (-10, -39), (9, -32), (15, -21),
    (3, -88), (-2, -98), (0, -88), (-15, -87), (-25, -98), (-29, -106), (12, -84), (12, -84), (12, -84), (12, -84),
];

/// The hard kick, jumping up.
#[rustfmt::skip]
const ROUNDHOUSE: &[Point] = &[
    (6, -63), (5, -59), (-22, -60), (-51, -57), (-67, -62), (2, -54), (-5, -38), (4, -22), (7, -7),
    (2, -86), (-6, -97), (-1, -86), (-18, -86), (-29, -94), (-33, -103), (-10, -80), (-10, -80), (-10, -80), (-10, -80),
];

/// The leg comes back.
#[rustfmt::skip]
const BACK: &[Point] = &[
    (6, -62), (3, -62), (-12, -70), (-12, -60), (-24, -62), (0, -58), (-17, -42), (-5, -24), (-10, -11),
    (3, -88), (-4, -98), (5, -86), (-14, -86), (-28, -93), (-35, -99), (-8, -82), (-10, -80), (-15, -79), (-25, -80),
];

/// It is down again.
#[rustfmt::skip]
const CLOSED: &[Point] = &[
    (14, -62), (18, -58), (2, -67), (3, -60), (6, -45), (5, -62), (-12, -45), (-16, -28), (-27, -19),
    (8, -89), (8, -100), (15, -84), (4, -84), (-3, -95), (-5, -101), (-8, -80), (-20, -77), (-17, -83), (-12, -88),
];

/// The arm begins to come out.
#[rustfmt::skip]
const JABBING: &[Point] = &[
    (12, -64), (16, -60), (0, -61), (17, -47), (16, -37), (8, -60), (-16, -52), (4, -43), (7, -35),
    (-1, -91), (-15, -99), (11, -86), (22, -75), (6, -77), (-1, -79), (-17, -84), (-24, -71), (-32, -71), (-38, -71),
];

/// The arms open.
#[rustfmt::skip]
const COCKING: &[Point] = &[
    (10, -65), (16, -61), (2, -60), (13, -46), (14, -34), (6, -61), (-20, -54), (4, -45), (7, -38),
    (2, -91), (-8, -102), (12, -90), (29, -84), (16, -83), (10, -82), (-16, -84), (-25, -73), (-20, -64), (-14, -61),
];

/// From behind, before the arm is out.
#[rustfmt::skip]
const SWINGING: &[Point] = &[
    (12, -65), (17, -61), (-3, -52), (17, -49), (16, -40), (7, -62), (-15, -60), (-4, -51), (-2, -49),
    (-3, -91), (-11, -98), (13, -92), (33, -93), (21, -87), (17, -85), (-15, -83), (-23, -71), (-34, -67), (-43, -64),
];

/// The arm comes back.
#[rustfmt::skip]
const PULLING: &[Point] = &[
    (13, -64), (17, -60), (-5, -51), (17, -49), (16, -41), (8, -61), (-15, -60), (-4, -51), (-2, -49),
    (-3, -90), (-16, -97), (10, -89), (26, -79), (14, -77), (10, -77), (-15, -83), (-21, -70), (-32, -69), (-41, -68),
];

/// From the front again.
#[rustfmt::skip]
const PULLED: &[Point] = &[
    (12, -64), (17, -60), (0, -61), (17, -47), (16, -37), (8, -60), (-17, -52), (3, -43), (7, -34),
    (-2, -90), (-15, -98), (10, -86), (20, -74), (4, -76), (-3, -78), (-17, -84), (-22, -70), (-30, -71), (-36, -71),
];

/// The arms begin to go down.
#[rustfmt::skip]
const LOWERING: &[Point] = &[
    (13, -63), (17, -59), (-2, -61), (17, -46), (18, -35), (9, -59), (-19, -53), (7, -43), (10, -35),
    (1, -90), (-14, -99), (9, -83), (16, -71), (0, -74), (-6, -75), (-15, -83), (-10, -69), (-15, -73), (-20, -75),
];

/// They are almost down.
#[rustfmt::skip]
const LOWERED: &[Point] = &[
    (13, -63), (17, -59), (-1, -60), (18, -45), (19, -35), (9, -59), (-18, -52), (7, -43), (11, -34),
    (2, -89), (-13, -98), (9, -83), (13, -67), (7, -61), (1, -58), (-14, -83), (-15, -68), (-19, -63), (-23, -60),
];

/// The legs begin to go down.
#[rustfmt::skip]
const LOOSE: &[Point] = &[
    (13, -62), (17, -58), (-2, -59), (16, -44), (16, -32), (9, -58), (-16, -49), (7, -38), (9, -28),
    (4, -89), (-10, -98), (12, -82), (17, -67), (10, -60), (5, -57), (-13, -82), (-14, -67), (-18, -61), (-21, -59),
];

/// The arms come up.
#[rustfmt::skip]
const LOOSER: &[Point] = &[
    (13, -62), (17, -58), (-3, -58), (14, -44), (15, -32), (8, -58), (-16, -48), (6, -36), (8, -26),
    (4, -88), (-9, -98), (12, -82), (16, -69), (0, -67), (-8, -67), (-12, -82), (-19, -74), (-13, -72), (-14, -67),
];

/// The arms begin to go up.
#[rustfmt::skip]
const ARMS_LOW: &[Point] = &[
    (11, -64), (16, -60), (1, -55), (8, -42), (8, -29), (3, -60), (-10, -46), (5, -26), (4, -14),
    (6, -88), (-1, -100), (19, -84), (17, -70), (2, -75), (-6, -79), (-10, -82), (-20, -79), (-17, -74), (-20, -71),
];

/// They are almost up.
#[rustfmt::skip]
const ARMS_UP: &[Point] = &[
    (11, -65), (17, -60), (12, -54), (5, -42), (4, -28), (3, -60), (-8, -45), (6, -24), (5, -12),
    (5, -88), (0, -100), (20, -84), (9, -74), (4, -84), (6, -91), (-10, -82), (-19, -78), (-21, -95), (-16, -102),
];

/// The knee goes up.
#[rustfmt::skip]
const KNEE_HIGHER: &[Point] = &[
    (13, -62), (16, -55), (-1, -48), (9, -28), (7, -15), (8, -59), (-20, -61), (-8, -46), (-3, -43),
    (6, -89), (-4, -99), (16, -83), (17, -69), (0, -70), (-7, -71), (-11, -82), (-19, -75), (-15, -72), (-17, -68),
];

/// The leg goes out.
#[rustfmt::skip]
const LEG_BENT: &[Point] = &[
    (14, -60), (12, -53), (-3, -43), (8, -24), (5, -12), (11, -57), (-14, -63), (-34, -51), (-46, -60),
    (7, -88), (-5, -98), (17, -82), (24, -68), (9, -68), (4, -72), (-10, -83), (-12, -76), (-12, -76), (-12, -76),
];

/// It is almost out.
#[rustfmt::skip]
const LEG_ALMOST: &[Point] = &[
    (15, -59), (10, -51), (-4, -40), (7, -21), (3, -9), (13, -56), (-10, -67), (-33, -68), (-42, -80),
    (7, -88), (-5, -98), (18, -82), (25, -69), (10, -68), (5, -71), (-9, -84), (-12, -76), (-12, -76), (-12, -76),
];

/// The leg is bent again.
#[rustfmt::skip]
const LEG_BACK_IN: &[Point] = &[
    (13, -63), (18, -57), (0, -52), (12, -34), (11, -21), (7, -59), (-20, -56), (-4, -44), (0, -40),
    (5, -89), (-7, -99), (14, -83), (15, -69), (-2, -69), (-9, -71), (-12, -82), (-19, -74), (-15, -72), (-17, -67),
];

/// Both feet go together.
#[rustfmt::skip]
const LEGS_TOGETHER: &[Point] = &[
    (14, -62), (18, -58), (0, -58), (17, -43), (18, -31), (9, -58), (-18, -52), (5, -42), (8, -35),
    (4, -89), (-10, -98), (12, -82), (17, -67), (11, -60), (6, -57), (-13, -82), (-13, -67), (-16, -61), (-19, -59),
];

/// The arms go apart.
#[rustfmt::skip]
const ARMS_APART: &[Point] = &[
    (9, -72), (17, -69), (12, -65), (13, -50), (12, -35), (6, -68), (-15, -54), (9, -53), (19, -44),
    (-3, -96), (-16, -101), (6, -94), (13, -83), (6, -77), (1, -76), (-18, -86), (-13, -76), (-18, -68), (-22, -63),
];

/// The knee goes forward.
#[rustfmt::skip]
const KNEE_COMING: &[Point] = &[
    (5, -72), (16, -73), (24, -68), (16, -52), (11, -39), (0, -69), (-21, -50), (3, -54), (7, -45),
    (-5, -95), (-17, -102), (12, -96), (20, -87), (18, -82), (15, -79), (-20, -84), (-22, -70), (-29, -62), (-31, -57),
];

/// The feet go down.
#[rustfmt::skip]
const FEET_APART: &[Point] = &[
    (11, -73), (19, -67), (-1, -61), (6, -46), (4, -31), (8, -67), (-13, -55), (14, -45), (18, -33),
    (-1, -96), (-15, -101), (6, -93), (10, -82), (0, -71), (-2, -62), (-16, -85), (-18, -79), (-16, -72), (-14, -69),
];

/// Both are together.
#[rustfmt::skip]
const FEET_TOGETHER: &[Point] = &[
    (11, -73), (19, -69), (2, -52), (-2, -40), (-5, -33), (4, -69), (-11, -59), (-8, -46), (-10, -32),
    (-1, -95), (-13, -101), (8, -93), (17, -82), (8, -78), (2, -75), (-16, -85), (-9, -82), (-21, -79), (-26, -77),
];

/// The leg goes out.
#[rustfmt::skip]
const LEG_GOING: &[Point] = &[
    (11, -73), (19, -68), (5, -54), (-3, -45), (-8, -40), (1, -69), (-18, -62), (-20, -47), (-26, -35),
    (1, -95), (-10, -101), (14, -94), (21, -82), (10, -80), (4, -80), (-15, -85), (-13, -77), (-24, -75), (-30, -74),
];

/// It is half out.
#[rustfmt::skip]
const LEG_GONE: &[Point] = &[
    (11, -72), (17, -66), (21, -54), (-4, -52), (-21, -56), (1, -68), (-20, -59), (-38, -47), (-50, -48),
    (2, -95), (-9, -101), (17, -95), (24, -81), (12, -81), (6, -82), (-14, -86), (-20, -77), (-30, -73), (-37, -71),
];

/// It is almost out.
#[rustfmt::skip]
const LEG_STRAIGHT: &[Point] = &[
    (12, -71), (16, -65), (22, -53), (-5, -54), (-23, -60), (0, -67), (-23, -61), (-48, -53), (-61, -58),
    (2, -95), (-7, -101), (20, -95), (27, -81), (14, -82), (8, -85), (-14, -87), (-24, -78), (-34, -73), (-41, -70),
];

/// The legs go under the body.
#[rustfmt::skip]
const FEET_DOWN: &[Point] = &[
    (11, -70), (19, -66), (1, -56), (2, -44), (0, -37), (4, -66), (-15, -59), (-6, -46), (-8, -34),
    (1, -93), (-12, -100), (10, -90), (16, -78), (6, -75), (0, -74), (-14, -83), (-7, -79), (-19, -77), (-25, -76),
];

/// They are there.
#[rustfmt::skip]
const FEET_UNDER: &[Point] = &[
    (13, -65), (18, -61), (0, -59), (13, -45), (13, -35), (8, -61), (-16, -54), (4, -44), (5, -34),
    (2, -90), (-12, -99), (10, -85), (17, -70), (11, -63), (6, -59), (-14, -82), (-15, -67), (-19, -61), (-22, -59),
];

/// The body begins to turn.
#[rustfmt::skip]
const TURNING: &[Point] = &[
    (4, -64), (-3, -61), (-26, -58), (-6, -40), (-8, -26), (9, -59), (5, -40), (12, -21), (12, -8),
    (3, -91), (3, -102), (-7, -87), (-26, -90), (-18, -97), (-13, -101), (20, -86), (32, -85), (32, -85), (32, -85),
];

/// It is seen from the side.
#[rustfmt::skip]
const TURNED: &[Point] = &[
    (4, -64), (0, -59), (-25, -60), (-29, -63), (-29, -67), (3, -56), (-5, -39), (10, -28), (14, -17),
    (3, -89), (0, -99), (-2, -88), (-18, -87), (-24, -97), (-26, -104), (14, -85), (14, -85), (14, -85), (14, -85),
];

/// The foot begins to go down.
#[rustfmt::skip]
const FOOT_IN: &[Point] = &[
    (8, -62), (8, -61), (-7, -69), (-7, -59), (-19, -61), (2, -59), (-16, -43), (-8, -25), (-15, -13),
    (4, -88), (0, -99), (8, -85), (-11, -87), (-24, -95), (-30, -102), (-8, -81), (-10, -79), (-15, -79), (-25, -82),
];

/// It is under the knee.
#[rustfmt::skip]
const FOOT_DOWN: &[Point] = &[
    (11, -62), (12, -60), (-2, -72), (-2, -65), (-2, -49), (3, -60), (-14, -44), (-12, -26), (-20, -16),
    (6, -89), (3, -99), (11, -85), (0, -83), (-9, -92), (-12, -97), (-8, -81), (-19, -76), (-17, -82), (-13, -88),
];

/// The knee bends.
#[rustfmt::skip]
const FOOT_BACK: &[Point] = &[
    (6, -63), (4, -60), (-20, -64), (-38, -53), (-53, -58), (1, -56), (-10, -40), (0, -23), (0, -9),
    (2, -87), (-5, -97), (2, -86), (-16, -86), (-29, -94), (-34, -101), (-9, -81), (-10, -80), (-12, -80), (-16, -80),
];

/// The foot is almost under the knee.
#[rustfmt::skip]
const FOOT_CLOSE: &[Point] = &[
    (6, -62), (4, -61), (-11, -70), (-11, -60), (-23, -62), (0, -57), (-14, -41), (-3, -24), (-6, -10),
    (3, -88), (-4, -98), (4, -86), (-15, -86), (-28, -93), (-34, -100), (-8, -82), (-10, -80), (-15, -79), (-25, -80),
];

/// The light punch.
pub(super) const TUCKED_JAB: Swing = between(
    &FLYING,
    [0xA07B_6610, 0x960E_5DF6],
    [0x7EFC_ABF2, 0xE089_1E22],
    &[(0, TUCKED), (33, JABBING), (100, JAB)],
    &[until(10, 0, TUCKED), until(100, 1, JAB)],
);

/// The middle and the hard punch: the arms open.
pub(super) const TUCKED_COCKED: Swing = between(
    &FLYING,
    [0xA07B_6610, 0xC147_5A0A],
    [0x7EFC_ABF2, 0x29AD_128D],
    &[(0, TUCKED), (33, COCKING), (100, COCKED)],
    &[until(10, 0, TUCKED), until(100, 1, COCKED)],
);

/// The fighter turns and hits.
pub(super) const COCKED_PUNCH: Swing = between(
    &FLYING,
    [0xC147_5A0A, 0x6012_34E7],
    [0x29AD_128D, 0x32DF_5CEC],
    &[(0, COCKED), (50, SWINGING), (100, PUNCH)],
    &[until(40, 0, COCKED), until(100, 1, PUNCH)],
);

/// Then turns back. The light punch is as in the middle of the way.
pub(super) const PUNCH_TUCKED: Swing = Swing {
    borrowed: &[Borrowed { action: 36, variant: 0, marks: [0x960E_5DF6, 0xE089_1E22] }],
    ..between(
        &FLYING,
        [0x6012_34E7, 0xA07B_6610],
        [0x32DF_5CEC, 0x7EFC_ABF2],
        &[(0, PUNCH), (50, PULLING), (67, PULLED), (100, TUCKED)],
        &[until(55, 0, PUNCH), until(75, 2, JAB), until(100, 1, TUCKED)],
    )
};

/// The arms go down.
pub(super) const TUCKED_FALLING: Swing = between(
    &FLYING,
    [0xA07B_6610, 0x49A4_B861],
    [0x7EFC_ABF2, 0x9147_2677],
    &[(0, TUCKED), (50, LOWERING), (51, LOWERED), (100, FALLING)],
    &[until(50, 0, TUCKED), until(100, 1, FALLING)],
);

/// After any of the blows, the legs open.
pub(super) const FALLING_OPENING: Swing = between(
    &FLYING,
    [0x49A4_B861, 0x85D7_58C9],
    [0x9147_2677, 0xCC58_9221],
    &[(0, FALLING), (49, LOOSE), (50, LOOSER), (100, OPENING)],
    &[until(49, 0, FALLING), until(100, 1, OPENING)],
);

/// Before the ground, the arms go up.
pub(super) const OPENING_DOWN: Swing = between(
    &FLYING,
    [0x85D7_58C9, 0xD784_A19A],
    [0xCC58_9221, 0x7FDE_7283],
    &[(0, OPENING), (50, ARMS_LOW), (51, ARMS_UP), (100, DOWN)],
    &[until(50, 0, OPENING), until(100, 1, DOWN)],
);

/// The light and the middle kick, jumping up.
pub(super) const KNEE_KICK: Swing = between(
    &FLYING,
    [0xD7FC_965B, 0xC000_1208],
    [0x0000_0D4A, 0x6A01_FE8A],
    &[(0, KNEE), (30, KNEE_HIGHER), (50, LEG_BENT), (75, LEG_ALMOST), (100, KICK)],
    &[until(40, 0, KNEE), until(100, 1, KICK)],
);

/// The leg goes back through the same place.
pub(super) const KICK_FALLING: Swing = Swing {
    borrowed: &[Borrowed { action: 37, variant: 0, marks: [0xD7FC_965B, 0x0000_0D4A] }],
    ..between(
        &FLYING,
        [0xC000_1208, 0x49A4_B861],
        [0x6A01_FE8A, 0x9147_2677],
        &[
            (0, KICK),
            (17, LEG_ALMOST),
            (34, LEG_BENT),
            (50, LEG_BACK_IN),
            (67, LEGS_TOGETHER),
            (100, FALLING),
        ],
        &[until(40, 0, KICK), until(60, 2, KNEE), until(100, 1, FALLING)],
    )
};

/// The light kick, jumping to a side.
pub(super) const GATHERED_KNEE_OUT: Swing = between(
    &FLYING,
    [0xF324_7C4A, 0x022E_C3FD],
    [0x320B_B1FA, 0x4243_EC8A],
    &[(0, GATHERED), (33, ARMS_APART), (100, KNEE_OUT)],
    &[until(10, 0, GATHERED), until(100, 1, KNEE_OUT)],
);

/// The knee goes to the front.
pub(super) const KNEE_OUT_KNEE_HIT: Swing = between(
    &FLYING,
    [0x022E_C3FD, 0x445E_B5F0],
    [0x4243_EC8A, 0x93ED_0019],
    &[(0, KNEE_OUT), (66, KNEE_COMING), (100, KNEE_HIT)],
    &[until(50, 0, KNEE_OUT), until(100, 1, KNEE_HIT)],
);

/// The middle and the hard kick, jumping to a side.
pub(super) const GATHERED_FEET_IN: Swing = between(
    &FLYING,
    [0xF324_7C4A, 0x0EFF_557C],
    [0x320B_B1FA, 0xBD85_913E],
    &[(0, GATHERED), (33, FEET_APART), (66, FEET_TOGETHER), (100, FEET_IN)],
    &[until(50, 0, GATHERED), until(100, 1, FEET_IN)],
);

/// The leg goes out, and later comes back.
pub(super) const FEET_IN_SIDE_KICK: Swing = between(
    &FLYING,
    [0x0EFF_557C, 0x297D_0938],
    [0xBD85_913E, 0xFFDB_9535],
    &[(0, FEET_IN), (33, LEG_GOING), (50, LEG_GONE), (66, LEG_STRAIGHT), (100, SIDE_KICK)],
    &[until(40, 0, FEET_IN), until(100, 1, SIDE_KICK)],
);

/// The feet go under the body.
pub(super) const FEET_IN_FALLING: Swing = between(
    &FLYING,
    [0x0EFF_557C, 0x49A4_B861],
    [0xBD85_913E, 0x9147_2677],
    &[(0, FEET_IN), (33, FEET_DOWN), (66, FEET_UNDER), (100, FALLING)],
    &[until(50, 0, FEET_IN), until(100, 1, FALLING)],
);

/// The hard kick, jumping up.
pub(super) const BEHIND_FOLDED: Swing = between(
    &FLYING,
    [0xE6F2_615F, 0xBCC2_7F81],
    [0x1EED_E6B7, 0x7D77_C174],
    &[(0, BEHIND), (33, TURNING), (66, TURNED), (100, FOLDED)],
    &[until(50, 0, BEHIND), until(100, 1, FOLDED)],
);

/// The leg unfolds.
pub(super) const FOLDED_ROUNDHOUSE: Swing = between(
    &FLYING,
    [0xBCC2_7F81, 0xFFA7_E78D],
    [0x7D77_C174, 0xDF3C_2533],
    &[(0, FOLDED), (100, ROUNDHOUSE)],
    &[until(50, 0, FOLDED), until(100, 1, ROUNDHOUSE)],
);

/// It bends again.
pub(super) const ROUNDHOUSE_BACK: Swing = between(
    &FLYING,
    [0xFFA7_E78D, 0x8A1D_25C0],
    [0xDF3C_2533, 0xCCF7_AD91],
    &[(0, ROUNDHOUSE), (49, FOOT_BACK), (66, FOOT_CLOSE), (100, BACK)],
    &[until(55, 0, ROUNDHOUSE), until(100, 1, BACK)],
);

/// The foot goes down.
pub(super) const BACK_CLOSED: Swing = between(
    &FLYING,
    [0x8A1D_25C0, 0x2B28_AB76],
    [0xCCF7_AD91, 0xC81D_9E7C],
    &[(0, BACK), (49, FOOT_IN), (50, FOOT_DOWN), (100, CLOSED)],
    &[until(49, 0, BACK), until(100, 1, CLOSED)],
);

/// The fighter turns to the front.
pub(super) const CLOSED_OPENING: Swing = between(
    &FLYING,
    [0x2B28_AB76, 0x85D7_58C9],
    [0xC81D_9E7C, 0xCC58_9221],
    &[(0, CLOSED), (100, OPENING)],
    &[until(50, 0, CLOSED), until(100, 1, OPENING)],
);
