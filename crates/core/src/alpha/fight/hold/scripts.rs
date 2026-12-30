//! What each character does while they hold the other one: a list of things for each part.
//!
//! The first part starts it. In the second one, with the animation at its end, they try to hold the other one. If they
//! cannot, they go to the third one.

use super::{
    super::{
        effects,
        script::{
            Do::*,
            If::*,
            Part,
            Place::{self, ByMark, ByStride, Held, Holder, Nothing, SameFrame, Still},
            Scene, Script,
        },
    },
    From, Player,
};
use crate::{DataError, alpha::sound::common};

/// How much is added to their speed up in each step.
const FALLS: i32 = -0x6000;
const FALLS_SLOWLY: i32 = -0x5000;

/// They have not held anybody.
const MISSED: Part = &[When(Playing, &[Step]), Stand];
const MISSED_IN_AIR: Part = &[When(Flies, &[Step]), Stand];
/// The same for some who can be heard.
const MISSED_ALOUD: Part = &[When(Flies, &[Step]), Land, Stand];
/// The other one has gone, and they look at them again.
const TURNED: Part = &[When(Playing, &[Step]), Turn, Stand];
/// They go through the air until the floor.
const COME_DOWN: Part = &[When(Flies, &[Step]), LandQuietlyWhole, ShowUsual(0x11), Next];
const COME_DOWN_TO_THIRD: Part =
    &[When(Flies, &[Step]), LandQuietlyWhole, ShowUsual(0x11), Part(4)];

/// The start: what it adds to the meter, and the animation.
macro_rules! start {
    ($gain:expr, $show:expr $(, $more:expr)*) => {
        &[Next, Gain($gain), $($more,)* Show($show)]
    };
}

/// Tries it with a blow, and shows an animation if it is not possible.
macro_rules! hold {
    ($blow:expr, $miss:expr, [$($then:expr),*]) => {
        &[When(Playing, &[Step]), Grab($blow, &[$($then),*]), Next, Show($miss)]
    };
}

/// The same, in the first step of a jump.
macro_rules! hold_in_air {
    ($gain:expr, $blow:expr, $miss:expr, [$($then:expr),*]) => {
        &[Gain($gain), GrabInAir($blow, &[$($then),*]), Next, Show($miss)]
    };
}

/// The same, for those who start as on the floor.
macro_rules! hold_while_falling {
    ($blow:expr, $miss:expr, [$($then:expr),*]) => {
        &[
            When(Falls, &[Stand]),
            When(Playing, &[Step]),
            GrabInAir($blow, &[$($then),*]),
            Next,
            Show($miss),
        ]
    };
}

/// Waits for a mark of the animation.
macro_rules! marked {
    ($($then:expr),*) => {
        &[When(NoMark, &[Step]), $($then),*]
    };
}

/// *Ryu*, and those who are like him.
macro_rules! ryu {
    ($blow:expr, $show:expr) => {
        &[
            start!(1, 2),
            hold!($blow, 3, [Part(6), Away, Show($show)]),
            MISSED,
            marked!(Next, Throw($blow), Step),
            TURNED,
        ]
    };
}
const RYU: [Script; 3] = [
    ryu!(0x4D, 0),
    ryu!(0x4E, 1),
    &[
        hold_in_air!(3, 0x50, 0x1A, [Part(4), Show(0)]),
        MISSED_IN_AIR,
        marked!(Part(2), Throw(0x50), Step),
    ],
];

/// *Ken* and *Akuma* turn in the air.
macro_rules! roll_in_air {
    ($blow:expr, $miss:expr, $show:expr, [$($floor:expr),*]) => {
        &[
            hold_in_air!(3, $blow, $miss, [Part(4)]),
            MISSED_IN_AIR,
            &[Next, Wait(0xA), Gain(4), FaceAgainst, Steady, Show($show)],
            &[Also(HasWaited, &[Next]), Step],
            &[
                Also(Touches, &[$($floor,)* Next, Shake(0x18), Speed([-6 << 16, 0, 0, FALLS])]),
                Step,
            ],
            &[GoAcross, When(NoMark, &[Step]), Next, Throw($blow), Step],
            TURNED,
        ]
    };
}
const KEN: [Script; 3] = [
    &[
        start!(3, 0x29),
        &[
            When(Playing, &[Step]),
            Next,
            Grab(0x6A, &[Away, Speed([-0x4_8000, 2 << 16, 0, -0x2000]), Show(1)]),
            Part(8),
            Show(0x2A),
        ],
        &[When(Marked, &[Step]), Next, Fly, Step],
        &[Also(Lands, &[LandQuietly]), When(NoMark, &[Step]), Next, Shake(0x18), Throw(0x6A), Step],
        TURNED,
    ],
    &[
        start!(3, 0x29),
        &[
            When(Playing, &[Step]),
            Next,
            Grab(0x6B, &[Toward, Resist(0xB4), Show(0)]),
            Part(6),
            Show(0x2A),
        ],
        &[Squeeze(0x80, 0x80), Light(0x81), Next, Throw(0x6D), Show(0x17)],
        MISSED,
    ],
    roll_in_air!(0x6C, 0x2C, 2, [Lower]),
];
macro_rules! akuma {
    ($blow:expr, $show:expr) => {
        &[
            start!(3, 0, Face),
            hold!($blow, 1, [Part(6), AwayOrLeft, Show($show)]),
            MISSED,
            marked!(Next, Throw(0x5B), Step),
            TURNED,
        ]
    };
}
const AKUMA: [Script; 3] =
    [akuma!(0x5B, 4), akuma!(0x5C, 5), roll_in_air!(0x5C, 3, 6, [LowerTo(0)])];

macro_rules! charlie {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x27),
            hold!($blow, 0x28, [Toward, $($then),*]),
            MISSED,
            &[Also(Marked, &[Next]), Squeeze(0x5A, 0x5A), Part(0xA), Show(4)],
            &[Squeeze(0x5A, 0x5A), Part(0xA), Show(4)],
            &[When(Over, &[Stand]), When(NoMark, &[Step]), Light(0x5B), ClearMark, Throw(0x59), Step],
            marked!(Next, Shake(0x30), Hurt(0x5C), Step),
            &[When(LowMark, &[Step]), Next, Throw(0x58), Step],
            MISSED,
        ]
    };
}
const CHARLIE_DOWN: Part = &[When(Touches, &[Next, Lower, Shake(0x30), Hurt(0x5D), Show(2)]), Step];
macro_rules! charlie_in_air {
    ($blow:expr, $part:expr) => {
        &[
            &[Gain(3), GrabInAir($blow, &[Part($part), Wait(0xC)]), Part(2), Show(0x2A)],
            MISSED_IN_AIR,
            &[Next, Wait(0xC), Gain(4), Show(1)],
            &[
                When(Waits, &[Step]),
                Next,
                When(Touches, &[Next, Lower, Shake(0x30), Hurt(0x5D), Show(2)]),
                Step,
            ],
            CHARLIE_DOWN,
            marked!(Next, Throw(0x52), Step),
            MISSED,
            &[Next, Gain(4), Show(0x30)],
            marked!(
                Next,
                ClearMark,
                Speed([-2 << 16, 0x4_A000, 0, FALLS]),
                Light(0x54),
                Throw(0x53),
                Step
            ),
            marked!(When(Touches, &[Next, Lower, Crouch]), Step),
        ]
    };
}
const CHARLIE: [Script; 4] = [
    charlie!(0x58, [Part(0xC), Show(0)]),
    charlie!(0x59, [Part(6), Resist(0xB4), Show(3)]),
    charlie_in_air!(0x52, 4),
    charlie_in_air!(0x53, 0xE),
];

const CHUN_LI: [Script; 2] = [
    &[
        start!(1, 0),
        &[When(Playing, &[Step]), Next, Grab(0x91, &[Toward, Show(3)]), Next, Show(1)],
        marked!(Next, Throw(0x91), Step),
        MISSED,
    ],
    &[
        &[
            Next,
            Gain(1),
            GrabInAir(0x92, &[Toward, Wait(0xC), Show(4)]),
            When(Lands, &[LandReady]),
            Part(6),
            Show(2),
        ],
        &[Also(HasWaited, &[Next])],
        &[When(Lands, &[Part(8), Land, Show(5)]), When(NoMark, &[Step]), Next, Throw(0x92), Step],
        &[When(Lands, &[LandReady]), Step],
        &[Next, Throw(0x93), Step],
        MISSED,
    ],
];

macro_rules! adon {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x1E),
            hold!($blow, 0x1F, [$($then),*]),
            MISSED,
            ADON_UP[0],
            ADON_UP[1],
            MISSED,
            &[Step, When(NoMark, &[]), Next],
            &[
                When(NotMark(2), &[Step]),
                Next,
                Fly,
                Speed([-3 << 16, 4 << 16, 0, -0xE000]),
                Step,
            ],
            &[Also(Touches, &[Next, Land]), When(NotMark(3), &[Step])],
            &[Step, When(NotMark(4), &[]), Next, PutNow, Throw(0x5C)],
            TURNED,
        ]
    };
}
const ADON_UP: [Part; 2] = [
    &[
        Step,
        When(NoMark, &[Put(Holder)]),
        Next,
        Fly,
        Speed([-2 << 16, 6 << 16, 0, FALLS]),
        PutNow,
        Throw(0x5B),
    ],
    ADON_LANDS,
];
const ADON_LANDS: Part = &[Also(Touches, &[Next, Land]), When(NotMark(2), &[Step])];
macro_rules! adon_in_air {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            hold_in_air!(3, $blow, 0x21, [Toward, $($then),*]),
            MISSED_ALOUD,
            &[Step, When(NoMark, &[]), Next, StopRise],
            &[When(TouchesStraight, &[Next, Land, Hurt(0x5E)])],
            &[Step, When(LowMark, &[]), Next, Throw(0x5D)],
            MISSED,
            &[
                Step,
                When(NoMark, &[Put(Holder)]),
                Next,
                Fly,
                Speed([-2 << 16, 6 << 16, 0, FALLS]),
                PutNow,
                Throw(0x5F),
            ],
            ADON_LANDS,
            MISSED,
        ]
    };
}
const ADON: [Script; 4] = [
    adon!(0x5B, [Toward, Part(6), Show(0x1C), Put(Holder)]),
    adon!(0x5C, [TurnUnlessBack, Part(0xC), Show(0x1D)]),
    adon_in_air!(0x5D, [Part(4), Show(0x22)]),
    adon_in_air!(0x5F, [Part(0xC), Show(0x23), Put(Holder)]),
];

macro_rules! sodom {
    ($blow:expr) => {
        &[
            start!(3, 0x2F),
            hold!($blow, 0x30, [Toward, Part(6), Show(0)]),
            MISSED,
            marked!(Part(4), Throw($blow), Step),
        ]
    };
}
const JUMP_BACK: [i32; 4] = [-2 << 16, 4 << 16, 0x500, FALLS_SLOWLY];
const SODOM: [Script; 3] = [
    sodom!(0x3F),
    sodom!(0x40),
    &[
        start!(3, 0x31),
        hold_while_falling!(0x52, 0x32, [Toward, Part(6), Show(0x33)]),
        MISSED_ALOUD,
        &[
            When(Marked, &[Step]),
            Also(ComesNear(0x10), &[Show(0x34)]),
            When(Flies, &[Step]),
            Next,
            Wait(0x18),
            LandQuietly,
            ClearMark,
            Show(0x35),
            PutNow,
            Hurt(0x55),
        ],
        &[When(Waits, &[Step]), Next, Fly, Throw(0x52), Speed(JUMP_BACK), ShowUsual(0x14)],
        COME_DOWN,
        MISSED,
    ],
];

macro_rules! guy {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x2D),
            hold!($blow, 0x2E, [Away, $($then),*]),
            MISSED,
            marked!(Next, Throw(0x5E), Step),
            TURNED,
            &[Secret(&[Next, Show(0)]), SqueezeWeakly(0x60), Part(0xE), Show(2)],
            marked!(Part(8), Throw(0x5F), Step),
            &[Next, Throw(0x60), Step],
            MISSED,
        ]
    };
}
const GUY: [Script; 3] = [
    guy!(0x5E, [Part(6), Show(0)]),
    guy!(0x5F, [Resist(0x78), Part(0xA), Turn, Show(1)]),
    &[
        hold_in_air!(3, 0x61, 0x30, [Away, Part(4), Wait(0xC), Show(3)]),
        MISSED_IN_AIR,
        &[When(Waits, &[]), Next, StopAcross],
        &[When(LandsStraight, &[Next, LandQuietly, Shake(0x40), Hurt(0x61), Show(4)]), Step],
        marked!(Next, Throw(0x65), Rise(4 << 16), When(LandsStraight, &[LandReady]), Step),
        &[When(LandsStraight, &[LandReady]), Step],
    ],
];

macro_rules! birdie {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x43),
            hold!($blow, 0x44, [$($then),*]),
            MISSED,
            &[Next, Resist(0x60), Squeeze(0x42, 0x42), Throw(0x41), Part(4), Show(2)],
            &[Squeeze(0x42, 0x42), Throw(0x41), Part(4), Show(2)],
            marked!(Part(4), Throw(0x43)),
        ]
    };
}
const BIRDIE: [Script; 3] = [
    birdie!(0x41, [Toward, Part(6), Show(1)]),
    birdie!(0x43, [Away, Part(0xA), Show(0)]),
    &[
        start!(3, 0x45),
        hold_while_falling!(0x5A, 0x46, [TurnRight, Part(6), Show(0x47)]),
        MISSED_ALOUD,
        &[When(Marked, &[Step]), When(Flies, &[Step]), Next, LandQuietly, ClearMark, Show(0x48)],
        &[
            Also(Marked, &[ClearMark, Shake(0x18), Hurt(0x5B)]),
            When(Playing, &[Step]),
            Next,
            Fly,
            Throw(0x5A),
            Speed(JUMP_BACK),
            ShowUsual(0x14),
        ],
        COME_DOWN,
        MISSED,
    ],
];

fn show_orb(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::orb(player));
    Ok(false)
}
const ROSE: [Script; 2] = [
    &[
        start!(3, 0x25),
        hold!(0x34, 0x26, [Part(6), Away, Say(0x23F), Show(0)]),
        MISSED,
        &[When(Playing, &[Step]), Next, Call(show_orb), Resist(0x3C), Show(1)],
        &[Orb, ThrowBy(0x34, 0x35), Next, Fly, Speed([4 << 16, 0, 0, FALLS]), TurnOther, Show(2)],
        &[When(Sinks, &[Next, LandQuietlyAsIs, Show(3)]), Step],
        TURNED,
    ],
    &[
        start!(3, 0x27),
        hold_while_falling!(0x3F, 0x28, [Part(6), Away, Resist(0x3C), Show(0x29)]),
        MISSED_ALOUD,
        &[OrbInAir, Next, Wait(5), Show(0x2A)],
        &[When(Waits, &[]), Next, Halve, Step],
        &[StopBack, Move, Also(Rises, &[When(Playing, &[Step])]), Next, Show(0xA)],
        &[
            StopBack,
            Move,
            When(Playing, &[Step]),
            Next,
            ThrowBy(0x40, 0x3F),
            Speed([2 << 16, 4 << 16, 0, -0x4000]),
        ],
        &[StopBack, Move, When(Rises, &[Step]), Next, Turn, Show(0xB)],
        MISSED_ALOUD,
    ],
];

const BISON: [Script; 2] = [
    &[
        start!(3, 0x33),
        hold!(0x4B, 0x34, [Part(6), Away, Show(0)]),
        MISSED,
        marked!(Next, Throw(0x4B), Step),
        TURNED,
    ],
    &[
        start!(4, 0x35),
        hold_while_falling!(0x4C, 0x34, [Part(6), Toward, StopUp, Show(1)]),
        MISSED_ALOUD,
        &[
            Also(NotMark(2), &[Move]),
            When(NotMark(1), &[Step]),
            Next,
            ThrowBy(0x4C, 0x4D),
            StopUp,
            SpeedAcross([-1 << 16, 0x500]),
            Step,
        ],
        MISSED_IN_AIR,
    ],
];

macro_rules! sagat {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x1B),
            hold!($blow, 0x1C, [Toward, Resist(0x64), $($then),*]),
            MISSED,
            &[
                When(NotMark(2), &[Step]),
                Next,
                Squeeze(0x84, 0x85),
                Part(0xA),
                Show(1),
            ],
            &[Squeeze(0x84, 0x85), Part(0xA), Show(1)],
            &[When(NotMark(1), &[Step]), Part(4), Throw(0x83), Step],
            marked!(Part(4), Throw(0x87), Step),
        ]
    };
}
const SAGAT: [Script; 3] = [
    sagat!(0x87, [Part(0xC), Show(0x32)]),
    sagat!(0x83, [Part(6), Show(0)]),
    &[
        hold_in_air!(3, 0x88, 0x1E, [Part(4), Show(0x33)]),
        MISSED_IN_AIR,
        marked!(Part(2), Throw(0x88), Step),
    ],
];

const DAN: [Script; 2] = [
    &[
        start!(1, 0x18, Face),
        hold!(0x57, 0x19, [Part(6), Away, Show(0)]),
        MISSED,
        marked!(Next, Throw(0x57), Step),
        TURNED,
    ],
    &[
        &[Next, Gain(1), GrabInAir(0x58, &[Part(4), Show(0x26)]), Show(0x22)],
        MISSED_IN_AIR,
        marked!(Next, Throw(0x58), Step),
        &[When(Flies, &[Step]), Turn, Stand],
    ],
];

macro_rules! sakura_jumps {
    ($blow:expr) => {
        &[
            Step,
            When(NoMark, &[]),
            Next,
            ClearMark,
            Fly,
            Light(0x06),
            Speed([-0x3_6000, 4 << 16, 0, FALLS]),
            Throw($blow),
        ]
    };
}
const SAKURA_FALLS: [Part; 3] = [
    &[When(IsNear(0x50), &[Next, Show(7)]), Step],
    &[When(Touches, &[Next, Lower, NotInAir, Say(common::LAND), Show(8)]), Step],
    MISSED,
];
const SAKURA: [Script; 3] = [
    &[
        start!(1, 0, Face),
        &[
            When(Playing, &[Step]),
            Grab(1, &[Next, Resist(0xB4), Gain(3), Show(2)]),
            Part(0x10),
            Show(1),
        ],
        &[
            SqueezeFast(
                2,
                3,
                &[Part(0xE), Turn, Speed([-4 << 16, 4 << 16, 0, FALLS]), Throw(4), ShowUsual(0x14)],
            ),
            Next,
            Show(3),
        ],
        &[When(Playing, &[Step]), Next, Light(0x6C), Show(4)],
        &[
            Step,
            When(NoMark, &[]),
            Next,
            StopAcross,
            StopUp,
            Pull(FALLS),
            Throw(1),
            Also(IsFree, &[Forget]),
            Also(HasFallen, &[Voice(0xE)]),
        ],
        &[When(Touches, &[Next, Lower, NotInAir, Say(common::LAND), Show(5)]), Step],
        TURNED,
        &[When(Lands, &[Stand]), Step, Step],
        MISSED,
    ],
    &[
        start!(3, 0, Face),
        &[When(Playing, &[Step]), Grab(5, &[Toward, Next, Show(6)]), Part(0xA), Show(1)],
        sakura_jumps!(5),
        SAKURA_FALLS[0],
        SAKURA_FALLS[1],
        SAKURA_FALLS[2],
    ],
    &[
        &[Next, Gain(3), GrabInAir(0x1F, &[Part(4), Show(6)]), Show(0x2E)],
        MISSED_IN_AIR,
        sakura_jumps!(0x1F),
        SAKURA_FALLS[0],
        SAKURA_FALLS[1],
        SAKURA_FALLS[2],
    ],
];

fn leave_grenades(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.extend(effects::grenades(player));
    Ok(false)
}
const ROLENTO_KICK: [Part; 4] = [
    &[Step, When(Marked, &[Put(Holder)]), Next, LookAtBoth, Call(leave_grenades), Put(Nothing)],
    &[
        Put(Still),
        Step,
        When(NoMark, &[]),
        Next,
        Fly,
        ClearMark,
        Speed([0xA << 16, 0x2_8000, -0x2000, -0x4000]),
    ],
    &[
        Put(Still),
        Move,
        Step,
        When(NoMark, &[]),
        Next,
        ClearMark,
        Also(HasFallen, &[Glow(0x2E), Voice(0xD)]),
    ],
    &[When(Sinks, &[Next, NotInAir, LandWhole, Glow(0), Hurry, Step]), Put(Still)],
];
const ROLENTO: [Script; 3] = [
    &[
        start!(3, 0x3A),
        hold!(0x26, 0x3B, [Part(6), Away, Show(0)]),
        MISSED,
        marked!(Next, Throw(0x26), Step),
        TURNED,
    ],
    &[
        start!(3, 0x3A),
        hold!(0x27, 0x3B, [Part(6), Away, Show(1), Put(Holder)]),
        MISSED,
        ROLENTO_KICK[0],
        ROLENTO_KICK[1],
        ROLENTO_KICK[2],
        &[
            Put(Still),
            Move,
            Step,
            When(NoMark, &[]),
            Next,
            ClearMark,
            WholeOther,
            ThrowBy(0x27, 0x28),
        ],
        ROLENTO_KICK[3],
        TURNED,
    ],
    &[
        start!(3, 0x3C),
        hold_while_falling!(0x29, 0x3D, [Part(6), Away, Show(0x40), Put(Holder)]),
        MISSED_ALOUD,
        ROLENTO_KICK[0],
        ROLENTO_KICK[1],
        ROLENTO_KICK[2],
        &[
            Put(Still),
            Move,
            Step,
            When(NoMark, &[]),
            Next,
            ClearMark,
            WholeOther,
            ThrowBy(0x29, 0x28),
        ],
        ROLENTO_KICK[3],
        TURNED,
    ],
];

macro_rules! dhalsim_holds {
    ([$($then:expr),*]) => {
        &[
            When(Playing, &[Step]),
            Also(WasWeak, &[Grab(1, &[Part(6), Gain(3), Away, $($then),*])]),
            Also(WasStrong, &[Grab(4, &[Part(6), Gain(3), Away, $($then),*])]),
            Next,
            Show(1),
        ]
    };
}
const DHALSIM: [Script; 3] = [
    &[
        start!(1, 0),
        dhalsim_holds!([Turn, Show(4)]),
        MISSED,
        &[Next, Resist(0xB4), Squeeze(2, 3), Throw(1), Call(Player::let_recover), Next, Show(5)],
        &[Squeeze(2, 3), Throw(1), Call(Player::let_recover), Next, Show(5)],
        &[Step, When(NoMark, &[]), Next, JumpIfAlive],
        MISSED,
    ],
    &[
        start!(1, 0),
        dhalsim_holds!([Show(6)]),
        MISSED,
        &[Next, When(NoMark, &[Step]), Next, Throw(4), Step],
        marked!(Next, Throw(4), Step),
        TURNED,
    ],
    &[
        &[Next, Gain(3), GrabInAir(0x5E, &[Part(4), Show(6)]), Show(3)],
        MISSED_ALOUD,
        marked!(Next, Throw(0x5E), Step),
        MISSED_ALOUD,
    ],
];

const ZANGIEF_HURTS: Part = &[
    When(Mark(2), &[ClearMark, Shake(0x3C), Step, Hurt(0x6C)]),
    When(NotMark(1), &[Step]),
    Part(4),
    Throw(0x46),
    Step,
];
const ZANGIEF: [Script; 5] = [
    &[start!(3, 0x3A), hold!(0x46, 0x3B, [Part(6), TowardOrRight, Show(4)]), MISSED, ZANGIEF_HURTS],
    &[
        start!(3, 0x3A),
        hold!(0x47, 0x3B, [Part(6), TowardOrRight, Show(4)]),
        MISSED,
        &[Next, Gain(3), Resist(0x64), Show(0)],
        &[Squeeze(0x6D, 0x6E), Part(0xA), Show(1)],
        &[Step, When(Mark(1), &[Throw(0x47), Part(4)])],
    ],
    &[
        start!(3, 0x3E),
        hold!(0x48, 0x3F, [Part(6), Gain(3), Resist(0x64), TowardOrRight, Show(2)]),
        &[When(Playing, &[Step]), Crouch],
        &[Squeeze(0x6F, 0x70), Part(8), Show(3)],
        &[Step, When(Mark(1), &[Throw(0x48), Part(4)])],
    ],
    &[
        start!(3, 0x3A),
        hold!(0x46, 0x3B, [Part(6), TowardOrRight, Show(4)]),
        MISSED,
        &[Next, Gain(3), Leap, Show(0x39)],
        marked!(Next, Fly, Step),
        &[When(Flies, &[Step]), Next, LandQuietly, Show(6)],
        &[
            When(Mark(0xF), &[ClearMark, Shake(0x3C), Step, Hurt(0x72)]),
            When(NotMark(1), &[Step]),
            Next,
            Throw(0x71),
            Speed([-0x2_8000, 4 << 16, 0, -0x4000]),
            Fly,
            Step,
        ],
        MISSED_IN_AIR,
    ],
    &[
        &[
            Gain(1),
            GrabInAir(
                0x3A,
                &[Part(4), Gain(3), Speed([0, 1 << 16, 0, FALLS]), Voice(0xB), Show(0x1C)],
            ),
            Next,
            Show(0x3D),
        ],
        MISSED_IN_AIR,
        &[When(Playing, &[Step]), Next],
        &[When(Flies, &[Step]), Next, LandQuietly, Hurt(0x3B), Voice(0xD), Show(0x1D)],
        &[
            When(NotMark(1), &[Step]),
            Next,
            Throw(0x3A),
            Fly,
            Jump([2 << 16, 6 << 16]),
            Pull(-0x8800),
            Step,
        ],
        &[When(Flies, &[Step]), Next, LandQuietly, Show(0x1E)],
        &[When(Playing, &[Step]), Turn, Crouch],
    ],
];

const GEN: [Script; 3] = [
    &[
        start!(1, 0),
        &[When(Playing, &[Step]), Next, Grab(0xC0, &[Toward, Show(3)]), Next, Show(1)],
        &[
            Also(
                NoStride,
                &[
                    When(NoMark, &[Step]),
                    HurtByMark(0xC0),
                    ClearMark,
                    Also(IsAlive, &[When(HasFallen, &[Step])]),
                ],
            ),
            Next,
            Throw(0xC0),
            Step,
        ],
        &[When(Playing, &[Step]), StandOrCrouch],
    ],
    &[
        start!(1, 0),
        &[
            When(Playing, &[Step, Put(ByMark)]),
            Next,
            Grab(0xC3, &[Away, Turn, Show(4), Put(Holder)]),
            Next,
            Show(1),
        ],
        &[
            Put(ByMark),
            When(NoStride, &[Step]),
            When(NegativeStride, &[ClearStride, Light(0xC4), Step]),
            Next,
            Throw(0xC3),
            Step,
        ],
        &[When(Playing, &[Step]), StandOrCrouch],
    ],
    &[
        &[
            Next,
            Gain(1),
            GrabInAir(0xDB, &[StopAcross, Pull(-0x4800), StopRise, Away, Show(5), Put(Holder)]),
            When(Lands, &[LandReady]),
            Part(6),
            Show(2),
        ],
        &[When(NoStride, &[When(IsNear(8), &[Next, LowerTo(8), Turn, Show(6)]), Step]), Step],
        &[
            Put(Holder),
            Also(Marked, &[HurtByMark(0xDB), ClearMark, Shake(0x18)]),
            When(NoStride, &[Step]),
            Next,
            Throw(0xDB),
            Speed([-4 << 16, 6 << 16, 0, FALLS]),
            Step,
        ],
        &[When(Lands, &[LandReady]), Step],
    ],
];

const BALROG_FALLS: Part = MISSED_ALOUD;
const BALROG: [Script; 2] = [
    &[
        start!(3, 0),
        &[When(NoMark, &[Step]), Grab(0x29, &[Toward, Resist(0x3C), Part(6), Show(1)]), Next, Step],
        MISSED,
        &[SqueezeWeakly(0x2A), Next, Show(5)],
        marked!(Next, Hurt(0x2A), Throw(0x29), Step),
        MISSED,
    ],
    &[
        &[GrabInAir(0x2B, &[Toward, Part(4), Show(2)]), Next, Show(8)],
        BALROG_FALLS,
        &[When(LowMark, &[Step]), Next, Hurt(0x2C), Step],
        &[When(NoMark, &[Step]), When(HighMark, &[Step]), Next, Throw(0x2B), Step],
        BALROG_FALLS,
    ],
];

/// *Cammy*, *Juli* and *Juni* are the same on the floor.
macro_rules! cammy {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0x2D),
            &[
                When(NoMark, &[Step]),
                Grab($blow, &[Toward, $($then,)* Put(Holder)]),
                Next,
                Step,
            ],
            MISSED,
            &[
                Step,
                When(NoMark, &[Put(Nothing)]),
                When(HighMark, &[Put(Holder)]),
                Next,
                ClearMark,
                Put(Nothing),
            ],
            &[Also(Marked, &[Next, Shake(0x30), Hurt(0x5C)]), Step],
            &[When(LowMark, &[Step]), Next, Step, PutNow, Throw(0x55)],
            &[When(Playing, &[Step]), Crouch],
            &[
                Step,
                When(NoMark, &[Put(Holder)]),
                Next,
                Speed([-1 << 16, 4 << 16, 0, -0x7000]),
            ],
            &[
                Also(NotMark(2), &[Step]),
                When(Lands, &[Next, LowerTo(0), Hurry, Step]),
            ],
            &[Next, Hurt(0x5D)],
            &[
                Step,
                When(LowMark, &[]),
                Next,
                ClearMark,
                Speed([0x1_3000, 8 << 16, 0, -0xB000]),
                PutNow,
                Throw(0x56),
            ],
            &[
                Also(NoMark, &[Hurry, Step]),
                When(Lands, &[Next, LandQuietly, Hurry, Step]),
            ],
            MISSED,
        ]
    };
}
const CAMMY_PUNCH: Script = cammy!(0x55, [Part(6), Show(0x1E)]);
const CAMMY_KICK: Script = cammy!(0x56, [Part(0xE), Turn, Show(0x1D)]);
const CAMMY_AWAY: [i32; 4] = [2 << 16, 8 << 16, 0, FALLS];
const CAMMY_STAYS: Part = &[When(LandsStraight, &[LandQuietly, Stand]), Step];
macro_rules! cammy_in_air {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            hold_in_air!(3, $blow, 0x2E, [Toward, $($then),*]),
            MISSED_IN_AIR,
            &[When(Waits, &[]), Next],
            &[Also(Marked, &[Next, Throw(0x57)]), Step],
            CAMMY_STAYS,
            CAMMY_STAYS,
            CAMMY_STAYS,
            &[Put(Holder), When(Waits, &[]), Next],
            &[
                Also(NoMark, &[Step]),
                When(Stays, &[]),
                LandQuietly,
                When(NoMark, &[]),
                Next,
                Speed(CAMMY_AWAY),
                Hurt(0x5E),
            ],
            &[Step, When(LowMark, &[]), Next, ClearMark, Fly, Throw(0x58)],
            &[Also(NoMark, &[Step]), When(Lands, &[Next, LandQuietly])],
            &[Step, When(Over, &[Crouch])],
        ]
    };
}
const CAMMY: [Script; 4] = [
    CAMMY_PUNCH,
    CAMMY_KICK,
    cammy_in_air!(0x71, [Part(4), Wait(0xD), StopUp, Show(0x20)]),
    cammy_in_air!(
        0x72,
        [Part(0xE), Turn, Speed([0, 0, 0, -0x4000]), Wait(0xD), Show(0x1F), Put(Holder)]
    ),
];
macro_rules! juli_in_air {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            hold_in_air!(3, $blow, 0x2E, [Toward, $($then),*]),
            MISSED_ALOUD,
            &[When(Waits, &[]), Next],
            &[
                When(IsNear(0x20), &[LowerTo(0x20), Part(0xA), Say(common::LAND), Show(0x2F)]),
                When(NoMark, &[Step]),
                Next,
                Throw(0x57),
            ],
            &[When(Lands, &[Land, Stand]), Step],
            &[Step, When(Marked, &[Put(Nothing)]), Next, LowerTo(8), Throw(0x57)],
            &[Step, Also(Marked, &[Lower]), When(Over, &[Crouch])],
            &[Put(Holder), When(Waits, &[]), Next],
            &[
                Also(NoMark, &[Step]),
                When(Stays, &[]),
                LowerTo(0),
                When(NoMark, &[]),
                Next,
                Speed(CAMMY_AWAY),
                Hurt(0x5E),
            ],
            &[Step, When(LowMark, &[]), Next, ClearMark, Throw(0x58)],
            &[Also(NoMark, &[Step]), When(Lands, &[Next, Land])],
            &[Step, When(Over, &[Crouch])],
        ]
    };
}
const JULI: [Script; 4] = [
    CAMMY_PUNCH,
    CAMMY_KICK,
    juli_in_air!(0x71, [Part(4), Wait(0xD), Show(0x20)]),
    juli_in_air!(
        0x72,
        [Part(0xE), Turn, Speed([0, 0, 0, -0x4000]), Wait(0xD), Show(0x1F), Put(Holder)]
    ),
];

macro_rules! honda {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 3),
            hold!($blow, 4, [Away, $($then),*]),
            MISSED,
            marked!(Next, Throw(0x4C)),
            &[Step, When(Over, &[Stand]), Also(Mark(2), &[ClearMark, Turn])],
            &[Squeeze(0x59, 0x5E), Next, Throw(0x4D), Call(Player::let_recover), GoThrough, Show(2)],
            MISSED,
        ]
    };
}
const HONDA: [Script; 3] = [
    honda!(0x4C, [Part(6), Show(0)]),
    honda!(0x4D, [Resist(0xB4), Turn, Part(0xA), Show(1)]),
    &[
        hold_in_air!(3, 0x60, 6, [Part(4), Show(0x2C)]),
        MISSED_ALOUD,
        marked!(Part(2), Throw(0x60), Step),
    ],
];

fn surround(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::surrounds(player));
    Ok(false)
}
const BLANKA_FALLS: Part = &[When(Lands, &[LandQuietly, LandReady]), Step];
macro_rules! blanka_in_air {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            &[GrabInAir($blow, &[Toward, $($then),*]), Next, Show(0x3A)],
            MISSED_ALOUD,
            &[
                When(NoMark, &[Step]),
                When(HighMark, &[Step]),
                Next,
                Jump([-2 << 16, 6 << 16]),
                Light(0x56),
                Throw(0x3B),
                Step,
            ],
            BLANKA_FALLS,
            &[When(LowMark, &[Step]), Next, Jump([-1 << 16, 0x5_8000]), Throw(0x46), Step],
            BLANKA_FALLS,
        ]
    };
}
const BLANKA: [Script; 3] = [
    &[
        start!(3, 0x39),
        &[
            When(NoMark, &[Step]),
            Grab(0x27, &[Toward, Fly, Resist(0x78), Part(6), Show(0)]),
            Next,
            Step,
        ],
        MISSED,
        &[SqueezeWeakly(0x53), Next, Show(1)],
        marked!(
            Next,
            ClearMark,
            Hurt(0x54),
            Throw(0x27),
            Speed([-0x1_8000, 6 << 16, 0, -0xA000]),
            Step
        ),
        &[Also(Touches, &[Next, Land]), When(NoMark, &[Step])],
        MISSED,
    ],
    blanka_in_air!(0x46, [Call(surround), Part(8), Show(0x3E)]),
    blanka_in_air!(0x3B, [Part(4), Show(0x3B)]),
];

const MIKA_MISSED: Part = &[When(Playing, &[Step]), Stand];
const MIKA: [Script; 5] = [
    &[
        start!(1, 0),
        hold!(0x24, 1, [Part(6), Show(0x1C)]),
        MIKA_MISSED,
        &[
            When(Over, &[Crouch]),
            When(NoMark, &[Step]),
            When(HighMark, &[ClearMark, Shake(0x1E), Light(0x35)]),
            ClearMark,
            Throw(0x24),
            Step,
        ],
    ],
    &[
        start!(3, 0),
        hold!(0x25, 1, [Part(6), Show(0x1B)]),
        MIKA_MISSED,
        &[
            When(Over, &[Crouch]),
            When(NoMark, &[Step]),
            ClearMark,
            Light(0x33),
            Throw(0x25),
            Shake(0x1E),
            Step,
        ],
    ],
    &[
        start!(3, 0),
        hold!(0x26, 1, [Part(6), Resist(0x78), Show(0x16)]),
        MIKA_MISSED,
        &[
            Also(
                Marked,
                &[
                    ClearMark,
                    Next,
                    Hurt(0x27),
                    When(IsBeaten, &[Part(4), Throw(0x26), Step]),
                    When(IsFree, &[Part(4), Throw(0x26), Step]),
                ],
            ),
            Struggle,
            Step,
        ],
        &[
            Also(Over, &[When(NoTime, &[Next, Show(0x17)])]),
            Also(Marked, &[ClearMark, Hurt(0x28), When(IsBeaten, &[Part(4), Throw(0x26), Step])]),
            Struggle,
            Step,
        ],
        &[
            When(Over, &[Stand]),
            When(NoMark, &[Step]),
            ClearMark,
            Light(0x5A),
            Throw(0x26),
            Part(0xC),
            Step,
        ],
        &[When(Playing, &[Step]), Part(4), Show(0x1D)],
    ],
    &[
        hold_in_air!(3, 0x2A, 0x2C, [Part(4), FaceAlong, Show(0x2D), Put(Holder)]),
        MISSED_IN_AIR,
        &[Put(Held), When(NoStride, &[Step]), Next, StopUp, Pull(-0x8000), Step],
        &[
            Put(Held),
            Also(Falls, &[Next, LandQuietly, Shake(0x1E), Hurt(0x36)]),
            When(NoMark, &[Step]),
        ],
        &[When(Over, &[Crouch]), When(NoMark, &[Step]), ClearMark, Throw(0x2A), Step],
    ],
    &[
        &[
            Gain(3),
            GrabInAir(0x2B, &[Part(4), Rise(-1 << 16), Pull(-0x8000), FaceAgainst, Show(0x2B)]),
            Next,
            Show(0x2C),
        ],
        MISSED_IN_AIR,
        &[
            When(Playing, &[Step]),
            When(Flies, &[Step]),
            Next,
            LandQuietly,
            Shake(0x1E),
            Light(0x5B),
            Show(0x1A),
        ],
        &[When(Over, &[Crouch]), When(NoMark, &[Step]), ClearMark, Throw(0x2B), Step],
    ],
];

const CODY_LIFTS: Part = &[
    Step,
    Put(Holder),
    When(NoMark, &[]),
    Next,
    ClearMark,
    PutNow,
    Raise(0x1A),
    Speed([0, 0, 0, FALLS_SLOWLY]),
    Put(SameFrame),
    PutNow,
    ShowOther(0x2E),
    Put(Nothing),
];
macro_rules! cody_falls {
    ($blow:expr) => {
        &[
            Move,
            Put(SameFrame),
            When(OtherIsHigh, &[Step]),
            Next,
            Hurry,
            LandQuietlyWhole,
            LowerTo(0),
            Shake(0x10),
            Hurt($blow),
            Step,
        ]
    };
}
macro_rules! cody_throws {
    ($blow:expr) => {
        &[
            When(NoMark, &[Step, StepOther, Put(SameFrame)]),
            Next,
            ClearMark,
            Throw($blow),
            GoThrough,
            Speed(JUMP_BACK),
            ShowUsual(0x14),
        ]
    };
}
macro_rules! cody {
    ($blow:expr, [$($then:expr),*]) => {
        &[
            start!(3, 0),
            hold!($blow, 1, [$($then),*]),
            MISSED,
            &[Put(Held), When(NoMark, &[Step]), Next, ClearMark, Throw(0x21)],
            &[Step, When(Marked, &[Part(4), ClearMark, Turn])],
            CODY_LIFTS,
            cody_falls!(0x29),
            cody_throws!(0x22),
            &[When(Flies, &[Step]), LandWhole, ShowUsual(0x11), Part(4)],
        ]
    };
}
const CODY: [Script; 3] = [
    cody!(0x21, [Away, Part(6), Show(0x1D)]),
    cody!(0x22, [Toward, Part(0xA), Show(0x1E)]),
    &[
        start!(3, 2),
        hold_while_falling!(0x23, 3, [Toward, Part(6), Show(0x1E)]),
        MISSED_IN_AIR,
        CODY_LIFTS,
        cody_falls!(0x2B),
        cody_throws!(0x23),
        COME_DOWN_TO_THIRD,
    ],
];

macro_rules! vega_in_air {
    ($blow:expr, $show:expr) => {
        &[
            &[Next, Gain(1), GrabInAir($blow, &[Part(4), Show($show)]), Show(3)],
            MISSED_IN_AIR,
            marked!(Next, Throw($blow), Step),
            MISSED_IN_AIR,
        ]
    };
}
const VEGA: [Script; 3] = [
    &[
        start!(1, 0, Face),
        hold!(0x2D, 1, [Part(6), Away, Show(4)]),
        MISSED,
        marked!(Next, ClearMark, Light(0x5F), Throw(0x2D), Step),
        &[Step, When(Over, &[Stand]), Also(Marked, &[ClearMark, Turn])],
    ],
    vega_in_air!(0x2F, 6),
    vega_in_air!(0x40, 5),
];

const KARIN_ENDS: Part = &[Throw(0x69), Part(0xA), Show(0x47)];
macro_rules! karin_in_air {
    ($blow:expr, $hurts:expr, $shows:expr, $ends:expr) => {
        &[
            &[Next, Gain(1), GrabInAir($blow, &[Part(4), Show(4)]), Show(2)],
            MISSED_IN_AIR,
            &[When(Playing, &[Step]), Next, Show($shows[0])],
            &[When(Flies, &[Step]), Next, LandQuietly, Shake(0x1E), Hurt($hurts), Show($shows[1])],
            marked!(Next, Throw($blow), Step),
            $ends,
        ]
    };
}
const KARIN: [Script; 4] = [
    &[
        start!(1, 0, Face),
        &[
            When(Playing, &[Step]),
            Also(NotForward, &[Grab(0x1B, &[Other, Part(6), Show(3)])]),
            Also(Forward, &[Grab(1, &[Part(6), Show(3)])]),
            Next,
            Show(1),
        ],
        MISSED,
        &[When(Playing, &[Step]), Next, When(IsOther, &[Show(8)]), Show(5)],
        &[
            When(Playing, &[Step]),
            Next,
            Shake(0x1E),
            When(IsOther, &[Hurt(0x1C), Show(0xA)]),
            Hurt(2),
            Show(7),
        ],
        marked!(Next, When(IsOther, &[ThrowBy(0x1B, 0x6C), Step]), ThrowBy(1, 0x6B), Step),
        &[When(Playing, &[Step]), Also(IsOther, &[Turn]), Stand],
    ],
    &[
        start!(1, 0, Face),
        hold!(0x69, 1, [Part(6), Resist(0xB4), Show(0x11)]),
        MISSED,
        &[
            Also(Marked, &[Next]),
            SqueezeOr(0x6A, 0x6A, KARIN_ENDS),
            Light(0x6A),
            Throw(0x69),
            Part(0xA),
            Show(0x47),
        ],
        &[Squeeze(0x6A, 0x6A), Light(0x6A), Throw(0x69), Part(0xA), Show(0x47)],
        MISSED,
    ],
    karin_in_air!(0x1D, 0x1E, [5, 7], MISSED),
    karin_in_air!(0x1F, 0x20, [8, 0xA], TURNED),
];

/// What a character does, and how the two of them are placed.
pub(super) fn script(who: u8, from: From, is_kick: bool) -> (Script, Place) {
    let floor = usize::from(is_kick);
    let in_air = from == From::Air;
    // Those who do the same with a punch and with a kick, on the floor or in the air.
    let one = |all: &[Script; 2]| all[usize::from(in_air)];
    let two = |all: &[Script; 3]| if in_air { all[2] } else { all[floor] };
    let all = |all: &[Script; 4]| all[2 * usize::from(in_air) + floor];
    let air = |all: &[Script; 3]| if in_air { all[1 + floor] } else { all[0] };
    let crouched = |all: &[Script; 5]| match from {
        From::Floor => all[floor],
        From::Low => all[2 + floor],
        From::Air => all[4],
    };
    match who {
        1 => (two(&KEN), Held),
        2 => (two(&AKUMA), Held),
        3 => (all(&CHARLIE), Held),
        4 => (one(&CHUN_LI), Held),
        5 => (all(&ADON), Held),
        6 => (two(&SODOM), Held),
        7 => (two(&GUY), Held),
        8 => (two(&BIRDIE), Held),
        9 => (one(&ROSE), if in_air { Held } else { Holder }),
        10 => (one(&BISON), Held),
        11 => (two(&SAGAT), Held),
        12 => (one(&DAN), Held),
        13 => (two(&SAKURA), ByStride),
        14 => (two(&ROLENTO), Held),
        15 => (two(&DHALSIM), Held),
        16 => (crouched(&ZANGIEF), Held),
        17 | 19 => (two(&GEN), Held),
        21 => (one(&BALROG), Held),
        22 => (all(&CAMMY), Held),
        24 => (two(&HONDA), Held),
        25 => (air(&BLANKA), if in_air { Held } else { Holder }),
        26 => match from {
            From::Air => (MIKA[3 + floor], ByStride),
            From::Low => (MIKA[2], ByStride),
            From::Floor => (MIKA[floor], ByStride),
        },
        27 => (two(&CODY), Nothing),
        28 => (air(&VEGA), ByStride),
        29 => (all(&KARIN), ByStride),
        30 | 31 => (all(&JULI), Held),
        _ => (two(&RYU), Held),
    }
}
