//! Where the limbs are in some drawings of *Ryu* and *Ken*. Somebody has measured it: nothing here comes from the ROM but the
//! marks by which the drawings are known. Except for the head, those of both fighters are the same.

use super::{Foot, Known, Limb, Mend, Side};

/// Which drawings go to which others, both ways, by the mark of *Ryu*.
#[rustfmt::skip]
pub(super) const PAIRS: &[[u32; 2]] = &[
    // Middle kick from near.
    [0xE69B_4699, 0xD4F2_40D9],
    [0xD4F2_40D9, 0x1DAE_4A9D],
    // Light and middle kick from far.
    [0x26C4_871C, 0xED2C_1FB6],
    [0xED2C_1FB6, 0x288B_7130],
    // Light kick from near.
    [0x86F4_C721, 0xE188_1E8B],
    // Light punch from far.
    [0xD4D1_D096, 0xE92F_6C2A],
    // Light punch, crouching.
    [0x94DD_9A52, 0xB2EE_1A63],
    // Light kick, crouching.
    [0x64A5_8C12, 0x6DA4_08E4],
    // Middle kick, crouching.
    [0x64A5_8C12, 0xEA79_FE5E],
    // Middle and hard kick, jumping to a side.
    [0x0EFF_557C, 0x297D_0938],
    // Hard kick, jumping up.
    [0xBCC2_7F81, 0xFFA7_E78D],
    // Hard kick from far.
    [0x1D65_CE96, 0x364E_42AF],
    // Ribbon, walking.
    [0xAEF3_F3E1, 0xD6DC_0350],
    [0xD6DC_0350, 0xD6D3_BF65],
    [0xD6D3_BF65, 0xBD12_AE81],
    [0x4BCF_3887, 0x39B3_3E79],
    [0x39B3_3E79, 0xAEF3_F3E1],
    // Ribbon, falling.
    [0x49A4_B861, 0x85D7_58C9],
    [0x85D7_58C9, 0xD784_A19A],
];

#[rustfmt::skip]
pub(super) const ALL: &[Known] = &[
    // Middle kick from near.
    Known {
        mark: 0xE69B_4699,
        ken: Some(0x5C27_FE78),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-5, -38), (0, -41), (6, -47), (13, -41), (17, -26), (16, -17), (5, -14), (-2, -27)],
                    &[(4, -18), (12, -27), (20, -27), (27, -13), (34, -9), (31, 3), (15, 3), (18, -5), (20, -7), (12, -8)],
                ]),
                joints: [(-1, -42), (9, -24), (33, 3)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Middle kick from near.
    Known {
        mark: 0xD4F2_40D9,
        ken: Some(0xAF1D_3E25),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-25, -39), (-21, -43), (-8, -50), (1, -42), (-2, -37), (-8, -31), (-20, -29), (-24, -23), (-31, -25), (-32, -30)],
                    &[(-31, -29), (-21, -31), (-6, -29), (5, -28), (12, -17), (13, -6), (3, -6), (2, -14), (-9, -14), (-20, -19), (-29, -22)],
                ]),
                joints: [(-13, -44), (-26, -28), (7, -15)],
                side: Side::Over,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[&[(-8, -31), (60, -31), (60, -6), (-11, -6)]],
        mends: &[],
        bones: None,
    },
    // Middle kick from near.
    Known {
        mark: 0x1DAE_4A9D,
        ken: Some(0x8809_74DB),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-59, -66), (-54, -70), (-46, -70), (-38, -65), (-32, -59), (-21, -55), (-20, -49), (-24, -46), (-34, -46), (-40, -49), (-47, -51), (-56, -55)],
                    &[(-61, -58), (-59, -66), (-52, -64), (-47, -57), (-40, -50), (-34, -46), (-34, -41), (-36, -27), (-45, -27), (-45, -46), (-56, -46)],
                ]),
                joints: [(-26, -52), (-53, -61), (-39, -28)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-33, -58), (-35, -51), (-35, -43), (-18, -43), (-18, -58)], columns: (-34, -20), rows: (-44, -29) },
        ],
        bones: None,
    },
    // Light and middle kick from far.
    Known {
        mark: 0x26C4_871C,
        ken: Some(0x5C20_9FDE),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-13, -41), (-2, -41), (7, -40), (7, -34), (3, -28), (-1, -24), (-17, -25), (-15, -34)],
                    &[(-18, -30), (6, -33), (1, -22), (-4, -12), (-8, -6), (-13, -5), (-13, 4), (-28, 4), (-28, -2), (-22, -8), (-24, -16)],
                ]),
                joints: [(-4, -46), (-10, -27), (-19, -5)],
                side: Side::Front,
                pens: Limb::NOT_BELT,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(-13, -77), (-19, -77), (-20, -66), (-21, -55), (-13, -56), (-13, -62)],
                    &[(-33, -78), (-20, -78), (-20, -66), (-13, -60), (-14, -54), (-22, -54), (-30, -60), (-32, -68)],
                ]),
                joints: [(-13, -72), (-18, -60), (-26, -74)],
                side: Side::Front,
                pens: Limb::SKIN,
                thick: 5,
                front: 1,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: None,
                joints: [(3, -86), (5, -85), (7, -82)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(-1, -51), (9, -51), (9, -44), (-1, -44)],
                    &[(-1, -45), (9, -45), (9, -33), (-1, -33)],
                ]),
                joints: [(4, -51), (4, -44), (5, -35)],
                side: Side::Front,
                pens: Limb::BELT,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-1, -51), (9, -51), (9, -41), (-1, -41)], columns: (-5, -3), rows: (-70, -30) },
            Mend { around: &[(1, -43), (9, -43), (9, -34), (1, -34)], columns: (9, 12), rows: (-70, -30) },
        ],
        bones: Some([(17, -8), (25, -1), (19, -26), (12, -46), (-8, -50), (5, -52), (1, -76), (-6, -90), (20, -76), (19, -60), (9, -67), (5, -73)]),
    },
    // Light and middle kick from far.
    Known {
        mark: 0xED2C_1FB6,
        ken: Some(0xB8B8_FF15),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-20, -60), (-15, -65), (-5, -65), (-4, -62), (1, -60), (9, -57), (11, -53), (11, -42), (8, -41), (4, -44), (-3, -46), (-6, -52), (-12, -56), (-19, -52)],
                    &[(-21, -61), (-6, -61), (-2, -52), (-2, -42), (-4, -41), (-1, -36), (-1, -22), (-14, -22), (-13, -36), (-15, -42), (-21, -43)],
                ]),
                joints: [(10, -51), (-12, -56), (-7, -24)],
                side: Side::Front,
                pens: Limb::NOT_BELT,
                thick: 7,
                front: 0,
                foot: Some(Foot { around: &[(-16, -38), (1, -38), (1, -20), (-16, -20)], ankle: (-8, -38), bend: 0, roll: 900, is_down: true }),
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(7, -85), (2, -85), (-9, -70), (-9, -62), (0, -66), (4, -72), (7, -79)],
                    &[(-10, -72), (0, -71), (8, -68), (10, -60), (2, -58), (-10, -61)],
                ]),
                joints: [(5, -80), (-4, -68), (6, -64)],
                side: Side::Front,
                pens: Limb::SKIN,
                thick: 5,
                front: 1,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(22, -93), (28, -93), (28, -89), (22, -89)],
                    &[(27, -92), (32, -92), (32, -85), (27, -85)],
                ]),
                joints: [(22, -91), (27, -91), (30, -87)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(10, -57), (18, -57), (18, -48), (10, -48)],
                    &[(10, -49), (18, -49), (18, -39), (10, -39)],
                ]),
                joints: [(13, -58), (13, -49), (14, -40)],
                side: Side::Front,
                pens: Limb::BELT,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(10, -57), (18, -57), (18, -39), (10, -39)], columns: (18, 22), rows: (-70, -38) },
            Mend { around: &[(5, -72), (12, -72), (12, -56), (7, -56)], columns: (12, 15), rows: (-90, -38) },
        ],
        bones: Some([(16, -8), (26, -2), (20, -26), (20, -47), (9, -55), (17, -54), (21, -78), (16, -92), (38, -76), (35, -60), (23, -66), (18, -73)]),
    },
    // Light and middle kick from far.
    Known {
        mark: 0x288B_7130,
        ken: Some(0xE845_618D),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-12, -82), (0, -77), (9, -72), (17, -69), (18, -60), (17, -52), (10, -51), (2, -60), (-5, -65), (-12, -68)],
                    &[(-47, -94), (-30, -94), (-19, -87), (-8, -81), (-8, -66), (-16, -70), (-26, -74), (-25, -79), (-40, -84), (-42, -82), (-47, -82)],
                ]),
                joints: [(13, -60), (-9, -73), (-45, -88)],
                side: Side::Front,
                pens: Limb::NOT_BELT,
                thick: 7,
                front: 0,
                foot: Some(Foot { around: &[(-50, -98), (-30, -98), (-30, -82), (-50, -78)], ankle: (-30, -87), bend: 220, roll: 1500, is_down: false }),
                is_cloth: true,
            },
            Limb {
                parts: Some([
                    &[(33, -85), (20, -81), (8, -73), (8, -68), (24, -71), (32, -73), (35, -78)],
                    &[(-10, -66), (4, -66), (4, -53), (-10, -53)],
                ]),
                joints: [(32, -79), (8, -69), (-3, -60)],
                side: Side::Back,
                pens: Limb::SKIN,
                thick: 5,
                front: 1,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(51, -91), (58, -91), (58, -86), (51, -86)],
                    &[(57, -96), (67, -96), (67, -86), (57, -86)],
                ]),
                joints: [(51, -89), (57, -89), (63, -92)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(23, -67), (30, -62), (33, -50), (24, -50)],
                    &[(23, -52), (34, -52), (34, -39), (23, -39)],
                ]),
                joints: [(24, -66), (28, -52), (31, -41)],
                side: Side::Front,
                pens: Limb::BELT,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(28, -66), (34, -63), (34, -55), (29, -53)], columns: (34, 36), rows: (-80, -38) },
            Mend { around: &[(8, -64), (20, -64), (20, -48), (10, -48)], columns: (11, 24), rows: (-48, -36) },
            Mend { around: &[(23, -67), (27, -64), (28, -51), (26, -39), (23, -50)], columns: (18, 22), rows: (-70, -38) },
        ],
        bones: Some([(15, -10), (26, -2), (18, -28), (18, -48), (19, -64), (25, -57), (47, -76), (47, -91), (61, -71), (51, -56), (46, -67), (43, -76)]),
    },
    // Light kick from near.
    Known {
        mark: 0x86F4_C721,
        ken: Some(0xDC64_5DFF),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-32, -41), (-19, -48), (-8, -48), (-6, -42), (0, -41), (-6, -34), (-14, -30), (-27, -34), (-34, -32), (-35, -38)],
                    &[(-35, -34), (-26, -35), (-14, -32), (-10, -28), (-5, -26), (-2, -14), (-2, -7), (-9, -7), (-8, -14), (-14, -21), (-20, -19), (-23, -18), (-29, -22), (-35, -30)],
                ]),
                joints: [(-6, -43), (-30, -35), (-6, -10)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-24, -46), (-4, -44), (-6, -36), (-10, -17), (-27, -17)], columns: (-25, -16), rows: (-17, -10) },
        ],
        bones: None,
    },
    // Light kick from near.
    Known {
        mark: 0xE188_1E8B,
        ken: Some(0xAC10_82BD),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-59, -49), (-48, -54), (-35, -53), (-30, -50), (-26, -47), (-23, -41), (-29, -38), (-49, -39), (-54, -46)],
                    &[(-70, -39), (-60, -48), (-55, -47), (-50, -41), (-50, -37), (-58, -28), (-61, -30), (-67, -29), (-78, -21), (-85, -25), (-84, -30)],
                ]),
                joints: [(-28, -46), (-55, -45), (-82, -26)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-37, -53), (-24, -48), (-22, -38), (-37, -38)], columns: (-35, -20), rows: (-38, -28) },
        ],
        bones: None,
    },
    // Light punch from far.
    Known {
        mark: 0xD4D1_D096,
        ken: Some(0xDBBE_F688),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-20, -62), (-20, -70), (-13, -75), (-14, -61), (-10, -58), (-10, -56), (-17, -50), (-24, -52), (-22, -58)],
                    &[(-34, -75), (-21, -75), (-21, -60), (-15, -55), (-15, -50), (-22, -50), (-29, -55), (-31, -62)],
                ]),
                joints: [(-12, -67), (-20, -56), (-27, -73)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Light punch from far.
    Known {
        mark: 0xE92F_6C2A,
        ken: Some(0x20A1_66EA),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-34, -73), (-30, -73), (-20, -76), (-15, -76), (-15, -64), (-33, -62)],
                    &[(-62, -74), (-30, -74), (-30, -62), (-62, -62)],
                ]),
                joints: [(-13, -69), (-32, -68), (-60, -68)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Light punch, crouching.
    Known {
        mark: 0x94DD_9A52,
        ken: Some(0xF563_99DC),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-30, -43), (-24, -43), (-22, -32), (-17, -29), (-18, -26), (-31, -26), (-31, -36)],
                    &[(-46, -48), (-33, -48), (-31, -36), (-25, -32), (-24, -26), (-31, -25), (-38, -30), (-42, -35), (-46, -40)],
                ]),
                joints: [(-22, -35), (-31, -30), (-38, -42)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Light punch, crouching.
    Known {
        mark: 0xB2EE_1A63,
        ken: Some(0xE963_3CE9),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-41, -46), (-27, -47), (-26, -36), (-41, -35)],
                    &[(-72, -46), (-39, -46), (-39, -35), (-72, -35)],
                ]),
                joints: [(-27, -41), (-40, -41), (-67, -41)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Light kick, crouching.
    Known {
        mark: 0x64A5_8C12,
        ken: Some(0x2F0F_9766),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-43, -23), (-30, -23), (-20, -24), (-11, -18), (-12, -10), (-30, -10), (-38, -10), (-45, -12)],
                    &[(-41, -11), (-26, -11), (-23, -5), (-23, 4), (-45, 4), (-45, -2), (-39, -6)],
                ]),
                joints: [(-14, -16), (-35, -14), (-35, -1)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Light kick, crouching.
    Known {
        mark: 0x6DA4_08E4,
        ken: Some(0x864E_91BA),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-38, -17), (-24, -24), (-18, -27), (-16, -17), (-14, -10), (-25, -5), (-38, -3)],
                    &[(-36, -18), (-36, -3), (-57, -1), (-70, -3), (-74, 4), (-90, 4), (-90, -3), (-70, -11), (-62, -13), (-61, -18)],
                ]),
                joints: [(-16, -16), (-37, -10), (-82, -1)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Middle kick, crouching.
    Known {
        mark: 0xEA79_FE5E,
        ken: None,
        limbs: &[
            Limb {
                parts: Some([
                    &[(-34, -21), (-30, -23), (-25, -12), (-26, -6), (-45, -4), (-45, -20)],
                    &[(-44, -20), (-44, -4), (-52, -1), (-62, 1), (-68, 6), (-78, 6), (-84, 0), (-84, -4), (-70, -5), (-70, -12), (-62, -17)],
                ]),
                joints: [(-29, -14), (-46, -12), (-73, 1)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Middle and hard kick, jumping to a side.
    Known {
        mark: 0x0EFF_557C,
        ken: Some(0xBD85_913E),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-4, -70), (-16, -66), (-18, -58), (-12, -54), (-4, -55), (2, -62), (6, -70)],
                    &[(-19, -60), (-6, -58), (-5, -52), (0, -47), (-1, -32), (-23, -32), (-16, -44), (-19, -48)],
                ]),
                joints: [(2, -67), (-12, -61), (-9, -36)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: None,
                joints: [(-4, -102), (-3, -101), (-2, -100)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Middle and hard kick, jumping to a side.
    Known {
        mark: 0x297D_0938,
        ken: Some(0xFFDB_9535),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-8, -73), (-2, -70), (-2, -64), (-18, -63), (-22, -66), (-28, -65), (-32, -58), (-32, -70)],
                    &[(-30, -70), (-28, -64), (-27, -60), (-20, -54), (-20, -51), (-50, -49), (-66, -49), (-76, -60), (-72, -69), (-66, -69), (-62, -60), (-54, -62)],
                ]),
                joints: [(2, -66), (-28, -61), (-62, -55)],
                side: Side::Behind,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
            Limb {
                parts: Some([
                    &[(0, -106), (7, -106), (7, -101), (0, -101)],
                    &[(6, -109), (13, -109), (13, -102), (6, -102)],
                ]),
                joints: [(0, -103), (6, -104), (12, -107)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Hard kick, jumping up.
    Known {
        mark: 0xBCC2_7F81,
        ken: Some(0x7D77_C174),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-12, -71), (-7, -67), (4, -60), (10, -58), (9, -50), (0, -48), (-9, -51), (-15, -56), (-17, -71)],
                    &[(-20, -76), (-20, -71), (-14, -71), (-13, -55), (-18, -60), (-26, -62), (-29, -66), (-27, -75)],
                ]),
                joints: [(5, -56), (-13, -63), (-27, -70)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-10, -64), (10, -58), (9, -48), (-9, -50)], columns: (-10, 6), rows: (-48, -40) },
        ],
        bones: None,
    },
    // Hard kick, jumping up.
    Known {
        mark: 0xFFA7_E78D,
        ken: Some(0xDF3C_2533),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-28, -66), (-8, -66), (0, -62), (12, -60), (12, -51), (-28, -53)],
                    &[(-26, -67), (-26, -53), (-45, -49), (-62, -49), (-72, -62), (-66, -67), (-60, -60), (-52, -61), (-36, -67)],
                ]),
                joints: [(5, -57), (-26, -58), (-62, -57)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-10, -66), (12, -60), (12, -50), (-9, -50)], columns: (-8, 8), rows: (-50, -38) },
        ],
        bones: None,
    },
    // Hard kick from far.
    Known {
        mark: 0x1D65_CE96,
        ken: Some(0xEB9F_8E71),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-10, -63), (-9, -50), (-14, -47), (-27, -49), (-30, -52), (-31, -67)],
                    &[(-28, -68), (-27, -50), (-37, -55), (-55, -63), (-57, -68), (-68, -74), (-77, -76), (-80, -91), (-72, -92), (-66, -82), (-50, -80), (-46, -80), (-40, -72)],
                ]),
                joints: [(-12, -55), (-30, -59), (-72, -80)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-10, -63), (-9, -46), (-27, -47), (-27, -60)], columns: (-24, -10), rows: (-46, -30) },
        ],
        bones: None,
    },
    // Hard kick from far.
    Known {
        mark: 0x364E_42AF,
        ken: Some(0x1849_A39C),
        limbs: &[
            Limb {
                parts: Some([
                    &[(-5, -58), (-12, -62), (-30, -67), (-38, -67), (-45, -60), (-34, -57), (-30, -49), (-22, -49), (-16, -45), (-5, -47)],
                    &[(-48, -60), (-40, -59), (-33, -58), (-31, -46), (-38, -46), (-41, -37), (-48, -36), (-60, -39), (-64, -50), (-60, -51), (-55, -48), (-47, -50)],
                ]),
                joints: [(-10, -54), (-38, -59), (-58, -44)],
                side: Side::Front,
                pens: Limb::ALL,
                thick: 7,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[
            Mend { around: &[(-20, -62), (-4, -58), (-4, -42), (-20, -42)], columns: (-18, -6), rows: (-42, -28) },
        ],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0xAEF3_F3E1,
        ken: Some(0xC136_2849),
        limbs: &[
            Limb {
                parts: None,
                joints: [(-1, -79), (0, -78), (2, -76)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0xD6DC_0350,
        ken: Some(0x3694_278B),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -85), (6, -85), (6, -81), (0, -81)],
                    &[(5, -85), (12, -85), (12, -81), (5, -81)],
                ]),
                joints: [(0, -84), (5, -83), (11, -82)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0xD6D3_BF65,
        ken: Some(0x47F4_2A66),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -90), (5, -90), (5, -83), (0, -83)],
                    &[(5, -90), (12, -90), (12, -83), (5, -83)],
                ]),
                joints: [(0, -86), (5, -87), (10, -86)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0xBD12_AE81,
        ken: Some(0x8DA8_9667),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -89), (5, -89), (5, -85), (0, -85)],
                    &[(5, -90), (12, -90), (12, -85), (5, -85)],
                ]),
                joints: [(0, -86), (5, -87), (10, -87)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0x4BCF_3887,
        ken: Some(0xC10F_43CA),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -90), (5, -90), (5, -83), (0, -83)],
                    &[(5, -90), (12, -90), (12, -83), (5, -83)],
                ]),
                joints: [(0, -86), (5, -87), (10, -86)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, walking.
    Known {
        mark: 0x39B3_3E79,
        ken: Some(0x6E2C_BE45),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -85), (6, -85), (6, -81), (0, -81)],
                    &[(5, -85), (12, -85), (12, -81), (5, -81)],
                ]),
                joints: [(0, -84), (5, -83), (11, -82)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, falling.
    Known {
        mark: 0x49A4_B861,
        ken: Some(0x9147_2677),
        limbs: &[
            Limb {
                parts: Some([
                    &[(0, -100), (5, -100), (5, -95), (0, -95)],
                    &[(2, -97), (6, -97), (6, -91), (2, -91)],
                ]),
                joints: [(0, -98), (4, -96), (5, -92)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, falling.
    Known {
        mark: 0x85D7_58C9,
        ken: Some(0xCC58_9221),
        limbs: &[
            Limb {
                parts: Some([
                    &[(4, -107), (9, -107), (9, -104), (6, -104), (6, -100), (4, -100)],
                    &[(8, -107), (15, -107), (15, -98), (11, -98), (11, -104), (8, -104)],
                ]),
                joints: [(4, -101), (8, -106), (13, -100)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
    // Ribbon, falling.
    Known {
        mark: 0xD784_A19A,
        ken: Some(0x7FDE_7283),
        limbs: &[
            Limb {
                parts: Some([
                    &[(11, -108), (17, -108), (17, -100), (11, -100)],
                    &[(9, -115), (17, -115), (17, -107), (9, -107)],
                ]),
                joints: [(13, -101), (13, -107), (13, -113)],
                side: Side::Front,
                pens: Limb::RIBBON,
                thick: 0,
                front: 0,
                foot: None,
                is_cloth: false,
            },
        ],
        gone: &[],
        mends: &[],
        bones: None,
    },
];
