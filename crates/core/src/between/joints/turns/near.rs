//! The blows from near.

use super::super::{
    Point,
    swing::{Borrowed, Swing},
};
use super::{between, until};
use crate::between::body::{GROUNDED, LIFTED};

/// The guard, before most of the blows.
#[rustfmt::skip]
const GUARD: &[Point] = &[
    (5, -52), (15, -47), (20, -27), (17, -9), (24, -1), (-5, -47), (-12, -26), (-18, -9), (-24, -1),
    (0, -78), (-6, -90), (20, -73), (20, -60), (10, -67), (5, -73), (-15, -70), (-20, -60), (-26, -66), (-26, -74),
];

/// The light punch, which is an elbow.
#[rustfmt::skip]
const ELBOW_UP: &[Point] = &[
    (-5, -52), (5, -46), (12, -26), (18, -8), (20, 0), (-14, -47), (-20, -27), (-18, -8), (-24, 0),
    (-5, -77), (-8, -90), (10, -74), (15, -64), (15, -59), (14, -57), (-22, -75), (-35, -83), (-24, -91), (-17, -92),
];

/// The arms in, before the elbow. The one in front is not seen.
#[rustfmt::skip]
const ARMED: &[Point] = &[
    (-3, -52), (7, -46), (12, -27), (17, -9), (19, 0), (-11, -47), (-17, -27), (-17, -9), (-24, -1),
    (-4, -78), (-15, -89), (5, -75), (8, -60), (-3, -62), (-12, -63), (-20, -72), (-21, -64), (-21, -64), (-21, -64),
];

/// The elbow out, from behind, before the middle punch and after it.
#[rustfmt::skip]
const ELBOW: &[Point] = &[
    (-12, -52), (-4, -46), (8, -26), (22, -12), (16, -1), (-19, -47), (-33, -30), (-24, -9), (-35, -1),
    (-14, -78), (-22, -89), (4, -74), (13, -69), (6, -63), (4, -62), (-32, -70), (-50, -68), (-50, -68), (-50, -68),
];

/// The middle punch, at its end.
#[rustfmt::skip]
const HOOKED: &[Point] = &[
    (-7, -52), (0, -46), (10, -26), (22, -12), (21, -1), (-16, -47), (-30, -30), (-23, -9), (-33, -1),
    (-13, -79), (-20, -90), (3, -78), (18, -74), (9, -69), (9, -69), (-26, -66), (-31, -58), (-31, -58), (-31, -58),
];

/// Standing.
#[rustfmt::skip]
const IDLE: &[Point] = &[
    (8, -53), (18, -48), (27, -28), (14, -10), (20, -2), (0, -48), (-12, -27), (-15, -9), (-22, -1),
    (4, -78), (-5, -88), (20, -72), (12, -66), (2, -69), (-4, -73), (-10, -72), (-10, -62), (-9, -57), (-13, -54),
];

/// The fist low, before the hard punch.
#[rustfmt::skip]
const LOW: &[Point] = &[
    (-12, -52), (-4, -47), (9, -26), (22, -11), (15, -1), (-19, -47), (-29, -27), (-17, -9), (-29, -1),
    (-18, -78), (-28, -90), (0, -76), (7, -66), (7, -66), (7, -66), (-28, -72), (-10, -60), (-20, -54), (-29, -52),
];

/// From the front, with the fist out.
#[rustfmt::skip]
const OPEN: &[Point] = &[
    (-16, -52), (-6, -47), (6, -25), (18, -9), (14, 0), (-25, -46), (-34, -26), (-18, -9), (-29, -1),
    (-23, -79), (-26, -91), (0, -76), (8, -66), (4, -62), (-4, -63), (-40, -74), (-50, -62), (-56, -68), (-60, -74),
];

/// The hard punch, which is an uppercut.
#[rustfmt::skip]
const UPPERCUT: &[Point] = &[
    (-20, -53), (-10, -48), (4, -26), (16, -9), (13, 0), (-28, -46), (-36, -26), (-24, -9), (-36, -1),
    (-24, -80), (-25, -94), (-13, -75), (-8, -66), (-5, -65), (-6, -61), (-44, -80), (-54, -92), (-52, -102), (-47, -108),
];

/// The knee up, before the light kick and after the hard one.
#[rustfmt::skip]
const KNEE: &[Point] = &[
    (-5, -52), (-2, -45), (-28, -34), (-12, -22), (-5, -11), (-14, -44), (-22, -25), (-16, -9), (-27, -1),
    (-12, -78), (-20, -90), (-14, -70), (-2, -60), (-18, -53), (-29, -51), (-25, -68), (-28, -66), (-34, -67), (-39, -70),
];

/// The light kick.
#[rustfmt::skip]
const KICK_LOW: &[Point] = &[
    (-26, -54), (-28, -47), (-52, -46), (-62, -35), (-79, -27), (-27, -42), (-31, -25), (-18, -10), (-28, -1),
    (-22, -78), (-30, -91), (-32, -68), (-22, -55), (-17, -43), (-18, -37), (-38, -70), (-40, -72), (-42, -74), (-45, -75),
];

/// The knee up, with the hands up too.
#[rustfmt::skip]
const KNEE_UP: &[Point] = &[
    (-5, -52), (-2, -45), (-28, -34), (-12, -22), (-5, -11), (-14, -44), (-22, -25), (-16, -9), (-27, -1),
    (-10, -78), (-18, -90), (-12, -70), (-29, -63), (-36, -75), (-38, -83), (-28, -66), (-30, -66), (-37, -68), (-44, -70),
];

/// The hard kick, as high as it goes.
#[rustfmt::skip]
const KICK_HIGH: &[Point] = &[
    (-14, -58), (-12, -55), (-28, -80), (-40, -98), (-42, -115), (-22, -48), (-26, -28), (-19, -12), (-28, -1),
    (-11, -88), (-13, -102), (-12, -81), (-21, -93), (-30, -105), (-31, -112), (-22, -84), (-22, -84), (-22, -84), (-22, -84),
];

/// The middle kick, which is a knee.
#[rustfmt::skip]
const THIGH_UP: &[Point] = &[
    (-22, -58), (-20, -52), (-50, -64), (-41, -48), (-41, -33), (-22, -44), (-24, -27), (-19, -13), (-27, -1),
    (-25, -86), (-30, -98), (-34, -76), (-52, -72), (-53, -86), (-50, -95), (-40, -70), (-40, -70), (-40, -70), (-40, -70),
];

/// The hard kick, going down.
#[rustfmt::skip]
const KICK_DOWN: &[Point] = &[
    (-20, -60), (-20, -58), (-50, -64), (-78, -78), (-92, -90), (-24, -48), (-27, -30), (-21, -14), (-12, -1),
    (-20, -89), (-26, -101), (-32, -82), (-45, -76), (-58, -72), (-70, -72), (-36, -84), (-40, -84), (-43, -85), (-46, -85),
];

/// Leaning, before the middle kick.
#[rustfmt::skip]
const LEANING: &[Point] = &[
    (-2, -51), (6, -46), (15, -26), (25, -11), (20, -1), (-10, -46), (-23, -27), (-14, -9), (-26, -1),
    (-8, -79), (-20, -89), (-14, -72), (-30, -62), (-37, -74), (-43, -81), (-30, -66), (-32, -66), (-38, -67), (-46, -67),
];

/// The leg behind, before the knee.
#[rustfmt::skip]
const LEG_BACK: &[Point] = &[
    (-12, -53), (-8, -46), (-26, -29), (0, -22), (9, -10), (-14, -44), (-25, -26), (-15, -9), (-26, -1),
    (-16, -79), (-24, -91), (-24, -72), (-44, -66), (-46, -80), (-44, -87), (-32, -70), (-32, -70), (-32, -70), (-32, -70),
];

/// The elbow begins to go up.
#[rustfmt::skip]
const ELBOW_LOW: &[Point] = &[
    (2, -52), (12, -47), (18, -27), (17, -9), (23, -1), (-7, -47), (-14, -26), (-18, -9), (-24, -1),
    (-1, -78), (-6, -90), (18, -73), (19, -60), (9, -66), (3, -71), (-17, -71), (-25, -63), (-29, -71), (-26, -78),
];

/// It is almost up.
#[rustfmt::skip]
const ELBOW_COMING: &[Point] = &[
    (-2, -52), (8, -46), (14, -26), (18, -8), (21, 0), (-12, -47), (-18, -27), (-18, -8), (-24, 0),
    (-4, -77), (-8, -90), (12, -74), (19, -66), (20, -61), (20, -58), (-20, -74), (-35, -79), (-26, -89), (-19, -92),
];

/// The same with the arm that is not seen.
#[rustfmt::skip]
const ARMED_WHOLE: &[Point] = &[
    (-3, -52), (7, -46), (12, -27), (17, -9), (19, 0), (-11, -47), (-17, -27), (-17, -9), (-24, -1),
    (-4, -78), (-15, -89), (5, -75), (8, -60), (-3, -62), (-12, -63), (-20, -72), (-21, -64), (-28, -66), (-28, -73),
];

/// The shoulders begin to turn.
#[rustfmt::skip]
const SHOULDER_BACK: &[Point] = &[
    (-5, -52), (4, -46), (11, -27), (18, -10), (18, 0), (-13, -47), (-21, -28), (-19, -9), (-27, -1),
    (-6, -78), (-17, -89), (5, -75), (9, -61), (-1, -62), (-10, -63), (-21, -72), (-22, -64), (-22, -64), (-22, -64),
];

/// From behind, before the elbow is out.
#[rustfmt::skip]
const ELBOW_BENT: &[Point] = &[
    (-9, -52), (0, -46), (9, -26), (20, -11), (17, -1), (-16, -47), (-27, -29), (-22, -9), (-31, -1),
    (-10, -78), (-20, -89), (3, -74), (11, -68), (5, -62), (3, -61), (-29, -71), (-41, -66), (-41, -66), (-41, -66),
];

/// The body begins to turn.
#[rustfmt::skip]
const LOW_STILL: &[Point] = &[
    (-13, -52), (-4, -47), (8, -26), (21, -11), (15, -1), (-20, -47), (-30, -27), (-17, -9), (-29, -1),
    (-19, -78), (-28, -90), (0, -76), (7, -66), (6, -65), (5, -65), (-30, -72), (-13, -59), (-23, -53), (-32, -52),
];

/// From the front, with the fist still low.
#[rustfmt::skip]
const OPENING: &[Point] = &[
    (-14, -52), (-5, -47), (7, -25), (20, -10), (14, 0), (-22, -46), (-32, -26), (-18, -9), (-29, -1),
    (-21, -79), (-27, -91), (0, -76), (8, -66), (5, -64), (1, -64), (-36, -73), (-41, -59), (-46, -60), (-51, -64),
];

/// The arms begin to come back.
#[rustfmt::skip]
const HANDS_BACK: &[Point] = &[
    (2, -52), (11, -47), (20, -27), (20, -11), (20, -1), (-6, -47), (-18, -27), (-14, -9), (-24, -1),
    (-6, -79), (-18, -89), (-9, -72), (-23, -60), (-32, -71), (-39, -77), (-27, -67), (-29, -67), (-35, -67), (-43, -66),
];

/// They are almost there.
#[rustfmt::skip]
const HANDS_CLOSE: &[Point] = &[
    (4, -52), (13, -47), (22, -27), (19, -10), (20, -2), (-4, -47), (-17, -27), (-15, -9), (-24, -1),
    (2, -78), (-8, -88), (13, -72), (4, -67), (-5, -72), (-11, -76), (-14, -71), (-15, -61), (-15, -56), (-19, -54),
];

/// The foot leaves the ground.
#[rustfmt::skip]
const FOOT_OFF: &[Point] = &[
    (2, -52), (10, -46), (9, -28), (10, -12), (16, -3), (-8, -46), (-15, -26), (-17, -9), (-25, -1),
    (-1, -78), (-8, -90), (16, -73), (16, -60), (6, -67), (1, -73), (-16, -70), (-21, -60), (-27, -66), (-27, -74),
];

/// The knee comes forward.
#[rustfmt::skip]
const KNEE_COMING: &[Point] = &[
    (0, -52), (8, -46), (0, -30), (6, -15), (11, -5), (-10, -46), (-17, -26), (-17, -9), (-26, -1),
    (-2, -78), (-9, -90), (13, -72), (12, -59), (3, -67), (-2, -73), (-17, -70), (-22, -60), (-28, -66), (-28, -74),
];

/// It is almost up.
#[rustfmt::skip]
const KNEE_ALMOST: &[Point] = &[
    (-2, -52), (0, -45), (-24, -30), (-7, -21), (2, -11), (-13, -44), (-21, -25), (-16, -9), (-27, -1),
    (-11, -78), (-18, -90), (-10, -70), (3, -61), (-12, -53), (-23, -50), (-24, -68), (-27, -66), (-33, -67), (-38, -70),
];

/// The foot leaves the ground.
#[rustfmt::skip]
const FOOT_OFF_2: &[Point] = &[
    (2, -52), (10, -46), (9, -28), (10, -12), (16, -3), (-8, -46), (-15, -26), (-17, -9), (-25, -1),
    (-1, -78), (-7, -90), (16, -73), (16, -60), (6, -67), (1, -73), (-17, -70), (-22, -60), (-28, -66), (-28, -74),
];

/// The knee comes forward.
#[rustfmt::skip]
const KNEE_COMING_2: &[Point] = &[
    (0, -52), (8, -46), (0, -30), (6, -15), (11, -5), (-10, -46), (-17, -26), (-17, -9), (-26, -1),
    (-2, -78), (-8, -90), (14, -72), (13, -59), (4, -67), (-1, -73), (-18, -69), (-23, -59), (-29, -65), (-29, -73),
];

/// It is almost up.
#[rustfmt::skip]
const KNEE_ALMOST_2: &[Point] = &[
    (-2, -52), (0, -45), (-24, -30), (-7, -21), (2, -11), (-13, -44), (-21, -25), (-16, -9), (-27, -1),
    (-9, -78), (-17, -90), (-8, -70), (-24, -61), (-32, -72), (-35, -80), (-26, -66), (-28, -66), (-35, -68), (-42, -70),
];

/// The foot comes from behind.
#[rustfmt::skip]
const KNEE_FORWARD: &[Point] = &[
    (-7, -52), (-5, -45), (-33, -40), (-20, -25), (-15, -12), (-15, -44), (-23, -25), (-16, -9), (-27, -1),
    (-13, -78), (-21, -90), (-16, -70), (-4, -60), (-18, -52), (-28, -50), (-26, -68), (-29, -67), (-35, -68), (-40, -70),
];

/// The leg hangs from the knee.
#[rustfmt::skip]
const LEG_HANGS: &[Point] = &[
    (-14, -53), (-15, -46), (-40, -43), (-41, -27), (-49, -13), (-20, -43), (-26, -25), (-17, -9), (-27, -1),
    (-16, -78), (-24, -90), (-24, -69), (-13, -57), (-11, -45), (-14, -39), (-31, -69), (-33, -69), (-38, -70), (-42, -72),
];

/// The foot leaves the ground.
#[rustfmt::skip]
const LEG_COMING: &[Point] = &[
    (-6, -52), (1, -46), (2, -27), (18, -13), (17, -2), (-11, -45), (-24, -27), (-14, -9), (-26, -1),
    (-11, -79), (-21, -90), (-18, -72), (-35, -63), (-40, -76), (-43, -83), (-31, -67), (-32, -67), (-36, -68), (-41, -68),
];

/// The leg bends.
#[rustfmt::skip]
const LEG_IN: &[Point] = &[
    (-10, -52), (-4, -46), (-24, -31), (1, -21), (9, -8), (-13, -44), (-24, -26), (-15, -9), (-26, -1),
    (-14, -79), (-23, -90), (-22, -72), (-40, -65), (-44, -78), (-44, -86), (-32, -69), (-32, -69), (-34, -69), (-36, -69),
];

/// The knee goes up.
#[rustfmt::skip]
const KNEE_RISING: &[Point] = &[
    (-6, -53), (-4, -46), (-31, -38), (-16, -24), (-11, -12), (-15, -45), (-23, -25), (-16, -9), (-27, -1),
    (-10, -80), (-17, -92), (-12, -72), (-29, -66), (-36, -79), (-37, -87), (-27, -69), (-29, -69), (-36, -71), (-43, -73),
];

/// The leg is bent in front of the body.
#[rustfmt::skip]
const KNEE_HIGH: &[Point] = &[
    (-22, -58), (-20, -52), (-50, -64), (-41, -48), (-41, -33), (-22, -44), (-24, -27), (-19, -13), (-27, -1),
    (-22, -86), (-27, -98), (-31, -76), (-49, -72), (-50, -86), (-47, -95), (-37, -70), (-37, -70), (-37, -70), (-37, -70),
];

/// The leg is almost up.
#[rustfmt::skip]
const KICK_COMING: &[Point] = &[
    (-16, -58), (-14, -55), (-36, -75), (-52, -90), (-58, -106), (-22, -48), (-26, -28), (-19, -12), (-28, -1),
    (-13, -88), (-15, -102), (-14, -81), (-26, -90), (-37, -100), (-40, -106), (-24, -84), (-24, -84), (-24, -84), (-24, -84),
];

/// The leg and the hand come down together.
#[rustfmt::skip]
const KICK_LEANING: &[Point] = &[
    (-16, -59), (-15, -56), (-38, -74), (-55, -88), (-63, -103), (-23, -48), (-26, -29), (-20, -13), (-22, -1),
    (-12, -88), (-15, -102), (-14, -81), (-26, -89), (-39, -98), (-42, -104), (-24, -84), (-24, -84), (-25, -84), (-25, -84),
];

/// From behind.
#[rustfmt::skip]
const KICK_LOWER: &[Point] = &[
    (-18, -59), (-17, -57), (-45, -70), (-68, -90), (-79, -105), (-23, -48), (-27, -29), (-20, -13), (-18, -1),
    (-19, -89), (-24, -101), (-29, -82), (-43, -79), (-57, -79), (-68, -81), (-34, -84), (-37, -84), (-40, -85), (-42, -85),
];

/// The leg comes down with the hand.
#[rustfmt::skip]
const KICK_FALLING: &[Point] = &[
    (-18, -59), (-18, -57), (-49, -56), (-79, -63), (-95, -72), (-24, -48), (-27, -30), (-21, -14), (-12, -1),
    (-18, -88), (-24, -100), (-30, -81), (-41, -72), (-53, -65), (-65, -63), (-34, -83), (-38, -83), (-41, -84), (-44, -84),
];

/// The leg is bent.
#[rustfmt::skip]
const LEG_LOW: &[Point] = &[
    (-23, -55), (-25, -48), (-47, -45), (-53, -31), (-67, -20), (-27, -42), (-31, -25), (-18, -10), (-28, -1),
    (-19, -79), (-27, -92), (-29, -69), (-19, -56), (-14, -44), (-15, -38), (-35, -71), (-37, -73), (-39, -75), (-42, -76),
];

/// The foot goes back.
#[rustfmt::skip]
const KNEE_FALLING: &[Point] = &[
    (-7, -53), (-5, -47), (-32, -40), (-18, -26), (-13, -14), (-15, -44), (-22, -25), (-16, -9), (-27, -1),
    (-13, -80), (-21, -92), (-17, -72), (-6, -61), (-23, -56), (-34, -55), (-27, -70), (-30, -68), (-36, -69), (-41, -72),
];

/// The hand in front goes down.
#[rustfmt::skip]
const HAND_DOWN: &[Point] = &[
    (6, -52), (16, -47), (23, -27), (16, -9), (22, -1), (-3, -47), (-12, -26), (-17, -9), (-23, -1),
    (1, -78), (-6, -90), (20, -73), (19, -60), (10, -68), (5, -74), (-14, -70), (-15, -59), (-22, -62), (-26, -69),
];

/// The other one comes to the chest.
#[rustfmt::skip]
const HAND_LOW: &[Point] = &[
    (7, -53), (17, -48), (24, -28), (15, -10), (22, -2), (-2, -48), (-12, -27), (-16, -9), (-23, -1),
    (3, -78), (-5, -88), (20, -72), (11, -67), (2, -72), (-3, -77), (-11, -72), (-13, -62), (-13, -57), (-17, -55),
];

/// The light punch.
pub(super) const GUARD_ELBOW_UP: Swing = between(
    &GROUNDED,
    [0x26C4_871C, 0x81B9_9376],
    [0x5C20_9FDE, 0x5192_C2F5],
    &[(0, GUARD), (50, ELBOW_LOW), (51, ELBOW_COMING), (100, ELBOW_UP)],
    &[until(50, 0, GUARD), until(100, 1, ELBOW_UP)],
);

/// The middle punch: the arms come in.
pub(super) const GUARD_ARMED: Swing = between(
    &GROUNDED,
    [0x26C4_871C, 0x4E8B_2D67],
    [0x5C20_9FDE, 0x3E27_79F5],
    &[(0, GUARD), (100, ARMED_WHOLE)],
    &[until(50, 0, GUARD), until(100, 1, ARMED)],
);

/// The fighter turns, and the elbow goes out.
pub(super) const ARMED_ELBOW: Swing = between(
    &GROUNDED,
    [0x4E8B_2D67, 0xE91F_279C],
    [0x3E27_79F5, 0xBCC5_CE6C],
    &[(0, ARMED), (40, SHOULDER_BACK), (50, ELBOW_BENT), (100, ELBOW)],
    &[until(40, 0, ARMED), until(100, 1, ELBOW)],
);

/// The shoulder goes after it.
pub(super) const ELBOW_HOOKED: Swing = between(
    &GROUNDED,
    [0xE91F_279C, 0x0095_0351],
    [0xBCC5_CE6C, 0xC1B7_8E82],
    &[(0, ELBOW), (100, HOOKED)],
    &[until(50, 0, ELBOW), until(100, 1, HOOKED)],
);

/// The hard punch: the fighter turns to the front.
pub(super) const LOW_OPEN: Swing = between(
    &GROUNDED,
    [0x953B_E89D, 0x7F58_A72D],
    [0x4C73_5D6B, 0x4036_C274],
    &[(0, LOW), (40, LOW_STILL), (50, OPENING), (100, OPEN)],
    &[until(40, 0, LOW), until(100, 1, OPEN)],
);

/// The fist goes up.
pub(super) const OPEN_UPPERCUT: Swing = between(
    &GROUNDED,
    [0x7F58_A72D, 0xE04C_3D37],
    [0x4036_C274, 0x81E3_7DC3],
    &[(0, OPEN), (100, UPPERCUT)],
    &[until(50, 0, OPEN), until(100, 1, UPPERCUT)],
);

/// The guard again.
pub(super) const OPEN_GUARD: Swing = between(
    &GROUNDED,
    [0x7F58_A72D, 0x26C4_871C],
    [0x4036_C274, 0x5C20_9FDE],
    &[(0, OPEN), (100, GUARD)],
    &[until(50, 0, OPEN), until(100, 1, GUARD)],
);

/// The light kick: the foot leaves the ground.
pub(super) const GUARD_KNEE: Swing = between(
    &LIFTED,
    [0x26C4_871C, 0x86F4_C721],
    [0x5C20_9FDE, 0xDC64_5DFF],
    &[(0, GUARD), (33, FOOT_OFF), (50, KNEE_COMING), (66, KNEE_ALMOST), (100, KNEE)],
    &[until(50, 0, GUARD), until(100, 1, KNEE)],
);

/// The leg goes out.
pub(super) const KNEE_KICK_LOW: Swing = between(
    &LIFTED,
    [0x86F4_C721, 0xE188_1E8B],
    [0xDC64_5DFF, 0xAC10_82BD],
    &[(0, KNEE), (17, KNEE_FORWARD), (33, LEG_HANGS), (100, KICK_LOW)],
    &[until(25, 0, KNEE), until(100, 1, KICK_LOW)],
);

/// The middle kick: the leg comes from behind.
pub(super) const LEANING_LEG_BACK: Swing = between(
    &LIFTED,
    [0xE69B_4699, 0xD4F2_40D9],
    [0x5C27_FE78, 0xAF1D_3E25],
    &[(0, LEANING), (33, LEG_COMING), (66, LEG_IN), (100, LEG_BACK)],
    &[until(50, 0, LEANING), until(100, 1, LEG_BACK)],
);

/// After it, the arms come back.
pub(super) const LEANING_IDLE: Swing = between(
    &GROUNDED,
    [0xE69B_4699, 0xF469_BE20],
    [0x5C27_FE78, 0x5939_93B6],
    &[(0, LEANING), (49, HANDS_BACK), (50, HANDS_CLOSE), (100, IDLE)],
    &[until(49, 0, LEANING), until(100, 1, IDLE)],
);

/// The hard kick: the foot leaves the ground.
pub(super) const GUARD_KNEE_UP: Swing = between(
    &LIFTED,
    [0x26C4_871C, 0xA515_4254],
    [0x5C20_9FDE, 0x45F4_BABE],
    &[(0, GUARD), (33, FOOT_OFF_2), (50, KNEE_COMING_2), (66, KNEE_ALMOST_2), (100, KNEE_UP)],
    &[until(50, 0, GUARD), until(100, 1, KNEE_UP)],
);

/// The leg goes up. The middle kick is as in the middle of the way.
pub(super) const KNEE_UP_KICK_HIGH: Swing = Swing {
    borrowed: &[Borrowed { action: 33, variant: 2, marks: [0x1DAE_4A9D, 0x8809_74DB] }],
    ..between(
        &LIFTED,
        [0xA515_4254, 0xEF89_2287],
        [0x45F4_BABE, 0x0A8D_FEB0],
        &[(0, KNEE_UP), (25, KNEE_RISING), (50, KNEE_HIGH), (75, KICK_COMING), (100, KICK_HIGH)],
        &[until(35, 0, KNEE_UP), until(60, 2, THIGH_UP), until(100, 1, KICK_HIGH)],
    )
};

/// The leg and the hand go down together.
pub(super) const KICK_HIGH_KICK_DOWN: Swing = between(
    &LIFTED,
    [0xEF89_2287, 0x409B_B366],
    [0x0A8D_FEB0, 0x6E99_19E3],
    &[(0, KICK_HIGH), (49, KICK_LEANING), (50, KICK_LOWER), (100, KICK_DOWN)],
    &[until(49, 0, KICK_HIGH), until(100, 1, KICK_DOWN)],
);

/// The leg bends. The light kick is as in the middle of the way.
pub(super) const KICK_DOWN_KNEE: Swing = Swing {
    borrowed: &[Borrowed { action: 33, variant: 0, marks: [0xE188_1E8B, 0xAC10_82BD] }],
    ..between(
        &LIFTED,
        [0x409B_B366, 0x86F4_C721],
        [0x6E99_19E3, 0xDC64_5DFF],
        &[(0, KICK_DOWN), (25, KICK_FALLING), (50, LEG_LOW), (75, KNEE_FALLING), (100, KNEE)],
        &[until(35, 0, KICK_DOWN), until(60, 2, KICK_LOW), until(100, 1, KNEE)],
    )
};

/// After most of the blows.
pub(super) const GUARD_IDLE: Swing = between(
    &GROUNDED,
    [0x26C4_871C, 0xF469_BE20],
    [0x5C20_9FDE, 0x5939_93B6],
    &[(0, GUARD), (50, HAND_DOWN), (51, HAND_LOW), (100, IDLE)],
    &[until(50, 0, GUARD), until(100, 1, IDLE)],
);
