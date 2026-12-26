//! *Ryu*, and what others have from him.

use super::{
    super::{
        script::{Do::*, If::*, Part, Script},
        shot::{Cast, Class},
    },
    END, FALLS, FINISH, RECOVER,
};

/// A wave, which goes slower with a weak punch.
const WAVE: Cast = Cast::new(0, 0, 0xC);
const RED_WAVE: Cast = Cast::new(0, 0x16, 0xC);
const SUPER_WAVE: Cast = Cast {
    variant: 2,
    hits: [2, 3, 4],
    class: Class::Strong,
    damage: [0xC, 0xE, 0x10],
    ..Cast::new(0, 6, 0)
};

const LAND_FROM_PUNCH: Part = &[Next, LandAsIs, StopAttack, Unbind, Step];

/// The punch that goes up.
const RISING_PUNCH: Script = &[
    &[Next, Bind, GainBy(7), Slow(-0x8000), Pull(FALLS), LaunchBy(0x3_4BE2), ShowBy(4)],
    &[Also(NoMark, &[Next, Fly]), Step],
    &[When(TouchesStraight, LAND_FROM_PUNCH), Also(HasSlowed, &[Next]), Step],
    &[When(TouchesStraight, LAND_FROM_PUNCH), When(Marked, &[]), Step],
    RECOVER,
    &[
        When(Over, &[Part(2), Speed([8 << 16, 9 << 16, -0x8000, FALLS]), Show(0x17)]),
        Also(Marked, &[ClearMark, Shine]),
        Step,
    ],
];

pub(super) const THROW: Part = &[When(Over, &[Stand]), Also(WaitEnds, &[Unbind]), AllowBlows, Step];
const THROW_WAVE: Script = &[
    &[Next, Bind, GainBy(3), ShowBy(0x10)],
    &[Step, When(NoMark, &[]), Next, Wait(3), Cast(&WAVE)],
    THROW,
];
const THROW_RED_WAVE: Script = &[
    &[Next, Bind, GainBy(3), ShowBy(0x11)],
    &[Step, When(NoMark, &[]), Next, Wait(3), Cast(&RED_WAVE)],
    THROW,
];

/// The kick that turns.
const TURNING_KICK: Script = &[
    &[Next, Bind, GainBy(5), Land, Rise(4 << 16), Fly, Pull(FALLS), GoBy(0x3_4F22), Show(7)],
    &[GoAcross, When(RisesStraight, &[Step]), Next, TimesBy(0), ShowBy(9)],
    &[When(HasRunOut, &[Next, Show(8)]), GoAcross, Step],
    &[GoAcross, When(TouchesStraight, &[Land, Next, ShowUsual(0x11)]), Step],
    END,
];
const LAND_FROM_KICK: Part = &[Part(8), Land, StopAttack, ShowUsual(0x11)];
const TURNING_KICK_IN_AIR: Script = &[
    &[Next, Bind, Gain(6), SpinInAir(0x3_5068), Voice(9), Times(2), Show(0xD)],
    &[
        GoAcross,
        When(TouchesStraight, LAND_FROM_KICK),
        When(Playing, &[Step]),
        When(IsLeft, &[Step]),
        Next,
        Show(0xF),
    ],
    &[
        GoAcross,
        When(TouchesStraight, LAND_FROM_KICK),
        When(Playing, &[Step]),
        Next,
        ShowUsual(0x21),
    ],
    &[GoAcross, When(TouchesStraight, LAND_FROM_KICK), Step],
    END,
];

const SUPER_WAVES: Script = &[
    &[Next, Spend, Threaten, ShowBy(0x27)],
    &[Also(HasStride, &[Next, Freeze]), Step],
    &[Step, When(HasStride, &[]), Next, Unfreeze, Safe([2, 4, 6])],
    &[
        Step,
        When(Over, &[Stand]),
        When(HasFlags, &[]),
        When(NoMark, &[]),
        ClearStride,
        ClearMark,
        Cast(&SUPER_WAVE),
    ],
];

const SUPER_KICK: Script = &[
    &[Next, Rise(4 << 16), Pull(FALLS), StopAcross, Spend, Threaten, Show(0x1C)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Step, When(Marked, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([0xB, 0xF, 0x13])],
    &[
        When(Marked, &[Step]),
        Fly,
        When(RisesStraight, &[Step]),
        Next,
        TimesByLevel(1),
        ShowBy(0x1D),
    ],
    &[When(IsLast, &[Next, ShowBy(0x20)]), Sink(-0x2000), Step],
    &[GoAcross, When(TouchesStraight, &[Next, ShowBy(0x2E)]), Step],
    END,
];

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, StopAttack, NotLow, When(GoesForward, &[Show(0x25)]), Show(0x24)],
    FINISH,
];

/// After guarding.
const ANSWER: Script =
    &[&[When(Over, &[Next, Show(0x18)]), Also(Marked, &[ClearMark, Shine]), Step], FINISH];

/// A wave that is not there.
const FAKE: Script = &[&[Next, StopAttack, Bind, Weaken(2), Show(0x26)], FINISH];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_PUNCH,
        2 => THROW_WAVE,
        4 => TURNING_KICK,
        6 => TURNING_KICK_IN_AIR,
        8 => SUPER_WAVES,
        0xA => SUPER_KICK,
        0xC => PROVOKE,
        0xE => ANSWER,
        0x12 => FAKE,
        0x14 => THROW_RED_WAVE,
        _ => return None,
    })
}
