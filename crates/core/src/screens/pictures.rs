//! The pictures of the end of each character: what is seen, what is said and what else happens (`0x98EA`).

/// What the small tiles cover, which are black.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mask {
    /// All of the screen but a window.
    Window,
    /// The same, but what moves is also hidden over the window.
    Front,
    /// Only what is over and under the window. What moves is hidden over it.
    Band,
}

/// What else happens in a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Event {
    Nothing,
    /// The picture rises before something is said.
    Rises,
    /// It goes sideways, and nothing is said.
    Walk,
    Sunset,
    /// Nobody else is in this one, which is only a text.
    Dark,
    /// The clothes change, and then all the colors.
    Wedding,
    /// It takes longer to disappear, with another music.
    March,
    /// Something is heard at the start.
    Sound(u16),
    /// The second layer comes later than the rest.
    Dawn,
    /// The player says which of the next pictures is seen.
    Choice,
}

/// How the layers go somewhere.
#[derive(Debug, Clone, Copy)]
pub(super) struct Travel {
    /// Frames until they start.
    pub wait: u32,
    /// How much each one moves in a frame, in 65536ths of a pixel.
    pub speeds: [(i32, i32); 2],
    /// The layer that says when they stop, and where.
    pub end: (usize, (i16, i16)),
    /// Something else starts to move when the second layer is there.
    pub wakes: Option<i16>,
}

/// What comes later in the same picture, when everything has been said.
#[derive(Debug, Clone, Copy)]
pub(super) struct Part {
    pub texts: u32,
    pub objects: Option<u32>,
    pub travel: Option<Travel>,
    /// What was still starts to move.
    pub wakes: bool,
}

const LATER: Part = Part { texts: 0, objects: None, travel: None, wakes: false };

/// A picture.
#[derive(Debug, Clone, Copy)]
pub(super) struct Scene {
    /// Its number in the list of objects.
    pub objects: Option<u32>,
    /// What is seen of each layer: the lowest corner, with a height that grows upwards.
    pub near: Option<(i16, i16)>,
    pub far: Option<(i16, i16)>,
    /// The third layer covers the second one.
    pub is_far_in_front: bool,
    pub mask: Mask,
    pub texts: Option<u32>,
    pub event: Event,
    pub travel: Option<Travel>,
    pub parts: &'static [Part],
}

const PLAIN: Scene = Scene::PLAIN;

impl Scene {
    pub const PLAIN: Self = Self {
        objects: None,
        near: None,
        far: None,
        is_far_in_front: false,
        mask: Mask::Window,
        texts: None,
        event: Event::Nothing,
        travel: None,
        parts: &[],
    };
}

/// The palettes and the layers of each character, and the pictures (`0x98EA`).
pub(super) const SCENES: [(u32, &[Scene]); 8] = [
    (0x12, &RYU),
    (0x12, &HONDA),
    (0x12, &BLANKA),
    (0x12, &GUILE),
    (0x13, &KEN),
    (0x13, &CHUN_LI),
    (0x13, &ZANGIEF),
    (0x13, &DHALSIM),
];
const RYU: [Scene; 3] = [
    Scene {
        objects: Some(16),
        near: Some((0, 0x618)),
        far: Some((0, 0x600)),
        mask: Mask::Band,
        texts: Some(0),
        event: Event::Rises,
        ..PLAIN
    },
    Scene { near: Some((0x200, 0x700)), far: Some((0x200, 0x700)), event: Event::Walk, ..PLAIN },
    Scene {
        objects: Some(9),
        near: Some((0x200, 0x600)),
        far: Some((0x400, 0x700)),
        texts: Some(2),
        event: Event::Sunset,
        ..PLAIN
    },
];
const HONDA: [Scene; 2] = [
    Scene {
        objects: Some(5),
        far: Some((0, 0x500)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene {
        objects: Some(4),
        near: Some((0, 0x500)),
        far: Some((0x200, 0x500)),
        texts: Some(1),
        ..PLAIN
    },
];
const BLANKA: [Scene; 2] = [
    Scene {
        objects: Some(7),
        near: Some((0, 0x300)),
        far: Some((-0x20, 0x300)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(1),
        ..PLAIN
    },
    Scene {
        objects: Some(8),
        near: Some((0x200, 0x300)),
        far: Some((0x200, 0x300)),
        is_far_in_front: true,
        texts: Some(2),
        ..PLAIN
    },
];
const GUILE: [Scene; 2] = [
    Scene {
        objects: Some(6),
        near: Some((0x200, 0x100)),
        far: Some((0x200, 0x100)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(1),
        ..PLAIN
    },
    Scene {
        objects: Some(10),
        near: Some((0, 0x100)),
        far: Some((0, 0x100)),
        texts: Some(2),
        ..PLAIN
    },
];
const KEN: [Scene; 1] = [Scene {
    objects: Some(3),
    near: Some((0x400, 0x700)),
    far: Some((0x420, 0x700)),
    is_far_in_front: true,
    texts: Some(1),
    event: Event::Wedding,
    ..PLAIN
}];
const CHUN_LI: [Scene; 2] = [
    Scene {
        near: Some((0, 0x500)),
        far: Some((0, 0x500)),
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene {
        near: Some((0x200, 0x500)),
        far: Some((0x600, 0x600)),
        is_far_in_front: true,
        texts: Some(1),
        event: Event::Sound(0x35),
        ..PLAIN
    },
];
const ZANGIEF: [Scene; 2] = [
    Scene {
        near: Some((0, 0x300)),
        far: Some((0x20, 0x300)),
        mask: Mask::Front,
        texts: Some(1),
        event: Event::March,
        ..PLAIN
    },
    Scene {
        objects: Some(11),
        near: Some((0x200, 0x300)),
        far: Some((0x200, 0x300)),
        texts: Some(2),
        ..PLAIN
    },
];
const DHALSIM: [Scene; 3] = [
    Scene {
        objects: Some(2),
        near: Some((0, 0x700)),
        far: Some((0, 0x710)),
        is_far_in_front: true,
        mask: Mask::Front,
        texts: Some(0),
        ..PLAIN
    },
    Scene { texts: Some(1), event: Event::Dark, ..PLAIN },
    Scene {
        near: Some((0x200, 0x700)),
        far: Some((0x200, 0x700)),
        is_far_in_front: true,
        texts: Some(2),
        ..PLAIN
    },
];

/// The same in *Super Street Fighter II* (`0x112C8` there).
pub(super) const SUPER_SCENES: [(u32, &[Scene]); 16] = [
    (0x16, &RYU),
    (0x16, &HONDA),
    (0x16, &BLANKA),
    (0x16, &GUILE),
    (0x17, &KEN),
    (0x18, &SUPER_CHUN_LI),
    (0x17, &ZANGIEF),
    (0x17, &DHALSIM),
    (0x19, &BISON),
    (0x19, &SAGAT),
    (0x19, &BALROG),
    (0x19, &VEGA),
    (0x18, &CAMMY),
    (0x18, &HAWK),
    (0x18, &FEI_LONG),
    (0x18, &DEE_JAY),
];
/// Most of the new ones.
const NEW: Scene = Scene { mask: Mask::Front, ..PLAIN };
/// The last two are never seen together.
const SUPER_CHUN_LI: [Scene; 3] = [
    Scene {
        objects: Some(0x28),
        near: Some((0, 0x700)),
        far: Some((0, 0x700)),
        texts: Some(0),
        event: Event::Choice,
        ..NEW
    },
    Scene {
        objects: Some(0x24),
        near: Some((0x200, 0x700)),
        far: Some((0x200, 0x700)),
        texts: Some(1),
        event: Event::Sound(0x26),
        ..NEW
    },
    Scene {
        objects: Some(0x25),
        near: Some((0x400, 0x700)),
        far: Some((0x200, 0x700)),
        texts: Some(2),
        event: Event::Sound(0x3E),
        ..NEW
    },
];
const BISON: [Scene; 1] = [Scene {
    objects: Some(0x14),
    near: Some((0x200, 0x100)),
    far: Some((0x200, 0x160)),
    is_far_in_front: true,
    texts: Some(0),
    parts: &[
        Part {
            texts: 1,
            objects: Some(0x22),
            travel: Some(Travel {
                wait: 0,
                speeds: [(0, -0x3000), (0, -0x8000)],
                end: (1, (0x200, 0x100)),
                wakes: None,
            }),
            ..LATER
        },
        Part { texts: 2, ..LATER },
    ],
    ..NEW
}];
const SAGAT: [Scene; 1] = [Scene {
    objects: Some(0x21),
    near: Some((0, 0x100)),
    far: Some((0, 0x100)),
    is_far_in_front: true,
    texts: Some(0),
    event: Event::Dawn,
    parts: &[Part { texts: 1, ..LATER }, Part { texts: 2, wakes: true, ..LATER }],
    ..NEW
}];
const BALROG: [Scene; 2] = [
    Scene { near: Some((0x400, 0x100)), far: Some((0x400, 0x100)), texts: Some(0), ..NEW },
    Scene {
        objects: Some(0x1E),
        near: Some((0x400, 0x200)),
        far: Some((0x400, 0x200)),
        texts: Some(1),
        ..NEW
    },
];
const VEGA: [Scene; 2] = [
    Scene {
        objects: Some(0x1F),
        near: Some((0x600, 0x100)),
        far: Some((0x600, 0x100)),
        is_far_in_front: true,
        texts: Some(0),
        ..NEW
    },
    Scene {
        objects: Some(0x20),
        near: Some((0x600, 0x200)),
        far: Some((0x600, 0x200)),
        is_far_in_front: true,
        texts: Some(1),
        parts: &[Part { texts: 2, objects: Some(0x2B), ..LATER }],
        ..NEW
    },
];
const CAMMY: [Scene; 2] = [
    Scene {
        objects: Some(0x1A),
        near: Some((0, 0)),
        far: Some((0, 0x300)),
        texts: Some(1),
        parts: &[Part {
            texts: 2,
            travel: Some(Travel {
                wait: 0,
                speeds: [(4 << 16, 0), (0x7_CA1A, 0)],
                end: (0, (0x130, 0)),
                wakes: None,
            }),
            wakes: true,
            ..LATER
        }],
        ..NEW
    },
    Scene { objects: Some(0x1B), far: Some((0, 0x200)), texts: Some(3), ..NEW },
];
const HAWK: [Scene; 1] = [Scene {
    near: Some((0, 0x400)),
    far: Some((0, 0x400)),
    texts: Some(1),
    parts: &[
        Part { texts: 2, objects: Some(0x1C), ..LATER },
        Part { texts: 3, objects: Some(0x29), ..LATER },
    ],
    ..NEW
}];
/// The only picture of Fei Long out of Japan.
const FEI_LONG: [Scene; 1] = [Scene {
    objects: Some(0x26),
    near: Some((0, 0x540)),
    far: Some((0, 0x540)),
    texts: Some(1),
    travel: Some(Travel {
        wait: 0x168,
        speeds: [(0, -1 << 16); 2],
        end: (1, (0, 0x4C0)),
        wakes: None,
    }),
    ..PLAIN
}];
const DEE_JAY: [Scene; 3] = [
    Scene {
        objects: Some(0x15),
        near: Some((0, 0x100)),
        far: Some((0, 0x100)),
        texts: Some(0),
        travel: Some(Travel {
            wait: 0x28,
            speeds: [(4 << 16, 0), (0, 0)],
            end: (0, (0x210, 0x100)),
            wakes: Some(0x194),
        }),
        ..NEW
    },
    Scene {
        objects: Some(0x1D),
        near: Some((0, 0x200)),
        far: Some((0x200, 0x100)),
        texts: Some(1),
        ..NEW
    },
    Scene {
        objects: Some(0x27),
        near: Some((0x10, 0x314)),
        far: Some((0x400, 0x100)),
        texts: Some(2),
        ..NEW
    },
];
