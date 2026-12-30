//! *Ken*.

use super::{
    super::{
        FLOOR, Player,
        effects::{DUST, flame_of_ken},
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::Cast,
    },
    END, FALLS, FINISH, RECOVER, SLIDE, ryu,
};
use crate::{
    DataError,
    alpha::{character::Style, sound::common},
};

const WAVE: Cast = Cast { fades: [2, 8], ..Cast::new(1, 0, 0xB) };

const LAND: Part = &[Next, LandAsIs, StopAttack, Unbind, Step];

const FLAME: Do = Also(IsStrength(4), &[Call(leave_flame)]);
fn leave_flame(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(flame_of_ken(player));
    Ok(false)
}

/// The punch that goes up.
const RISING_PUNCH: Script = &[
    &[
        Next,
        Bind,
        Gain(9),
        Slow(-0x8000),
        Pull(FALLS),
        LaunchBy(0x3_6464),
        Also(IsStyle(Style::X), &[LaunchBy(0x3_644C)]),
        ShowBy(5),
    ],
    &[Also(NoMark, &[Next, Fly]), Step],
    &[MoveStraight, Also(HasSlowed, &[Next]), FLAME, Step],
    &[FLAME, When(TouchesStraight, LAND), When(Marked, &[]), Step],
    RECOVER,
    &[
        When(Over, &[Part(2), Speed([0xB << 16, 0xA << 16, -0x8000, FALLS]), Show(0x18)]),
        Also(Marked, &[ClearMark, Shine]),
        Step,
    ],
];

const THROW_WAVE: Script = &[
    &[Next, Bind, Gain(4), ShowBy(0x14)],
    &[Step, When(NoMark, &[]), Next, Wait(3), Cast(&WAVE)],
    ryu::THROW,
];

/// The kick that turns.
const TURNING_KICK: Script = &[
    &[Next, Bind, Gain(6), WholeRow, Rise(4 << 16), Fly, Pull(FALLS), GoBy(0x3_678E), ShowBy(0x19)],
    &[GoAcross, When(RisesStraight, &[Step]), Next, TimesBy(1), ShowBy(0xA)],
    &[When(HasRunOut, &[Next, Show(9)]), GoAcross, Step],
    &[When(Stays, &[Step]), Land, Next, ShowUsual(0x11)],
    END,
];
const LAND_FROM_KICK: Part = &[Next, Land, StopAttack, ShowUsual(0x11)];
const TURNING_KICK_IN_AIR: Script = &[
    &[Next, Bind, Gain(6), SpinInAir(0x3_68D8), Voice(9), Times(3), Show(0xE)],
    &[
        GoAcross,
        When(TouchesStraight, LAND_FROM_KICK),
        When(Playing, &[Step]),
        When(IsLeft, &[Step]),
        Next,
        Show(9),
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

/// Where they are, while they turn on the floor.
fn turn(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ROWS: [i32; 4] = [0, -0x15, -0x2E, -0x23];
    let frame = player.animation.frame;
    player.y = (FLOOR + (ROWS[usize::from(frame.mark >> 1 & 3)] << 16)) | player.y & 0xFFFF;
    if frame.stride == 2 {
        player.follow(scene, &[Unfreeze, StopOther([0, 2, 5]), Safe([4, 0xC, 0x10])])?;
    }
    if frame.stride == 1 {
        player.follow_one(scene, Flash)?;
    }
    if matches!(frame.stride, 1 | 2) {
        player.follow(scene, &[ClearStride])?;
    }
    Ok(false)
}
fn turn_faster_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.dares(scene, 0x3_7570)? { player.follow_one(scene, Hurry) } else { Ok(false) }
}
const SUPER_KICK: Script = &[
    &[Next, Spend, Threaten, Pull(FALLS), RiseBy(0x3_6A00), ShowBy(0x1F)],
    &[Step, When(NoMark, &[]), Next, FreezeQuietly, Call(turn)],
    &[Step, Also(Over, &[Next, Fly, ShowBy(0x22)]), Call(turn)],
    &[
        MoveStraight,
        When(Falling, &[Next, ShowBy(0x34)]),
        // It turns faster if they press things.
        Also(Is(|player, _| player.pressed & 0x770F != 0), &[Hurry]),
        Call(turn_faster_alone),
        Step,
    ],
    &[When(TouchesStraight, &[Next, LandAsIs, StopAttack, Step]), When(Marked, &[]), Step],
    END,
];

const SUPER_PUNCH: Script = &[
    &[Next, Speed([8 << 16, 0, -0x8000, 0]), Spend, Threaten, ShowBy(0x10)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[
        Step,
        When(HighMark, &[Next, Slow(-0x8000), Pull(FALLS), SafeFromHolds(2), LaunchBy(0x3_6C0E)]),
        Also(Mark(2), &[ClearMark, SpeedAcross([8 << 16, -0x8000])]),
        Also(
            NoMark,
            &[
                Also(IsFreezing, &[Unfreeze, StopOther([0, 2, 5]), Safe([5, 0xC, 0x1F])]),
                All(SLIDE),
            ],
        ),
        SafeFromHolds(2),
    ],
    &[
        SafeFromHolds(2),
        When(GoesBack, &[Next, Step]),
        Also(NoMark, &[Fly, MoveStraight]),
        Also(HasSlowed, &[]),
        Step,
    ],
    &[MoveStraight, Also(Falling, &[Next]), Step],
    &[When(TouchesStraight, &[Next, LandAsIs, StopAttack, Step]), When(Marked, &[]), Step],
    END,
];

const ROLL: Script = &[
    &[
        Next,
        Bind,
        Weaken(2),
        SafeFromHolds(2),
        StopAttack,
        Fly,
        SpeedAcross([4 << 16, 0]),
        ShowBy(0x1C),
    ],
    &[When(Over, &[SaveOther, Crouch]), Also(NoMark, &[GoAcross]), Step],
];

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, StopAttack, NotLow, When(GoesForward, &[Show(0x26)]), Show(0x25)],
    FINISH,
];

/// After guarding.
const ANSWER: Script =
    &[&[When(Over, &[Next, Show(8)]), Also(Marked, &[ClearMark, Shine]), Step], FINISH];

/// Goes over the other one.
const LEAP: Script = &[
    &[Next, Bind, Weaken(2), WholeRow, Fly, SpeedAcross([4 << 16, 0]), Show(0x2D)],
    &[
        Step,
        When(Marked, &[GoAcross]),
        Next,
        Dash(0x14),
        Dust(DUST, -0x18),
        Dust(DUST, -0xC),
        Dust(DUST, 0),
        Dust(DUST, 0xC),
        Say(common::FALL),
        GoAcross,
    ],
    &[Step, When(NoMark, &[]), Next, SpeedAcross([-0x3_8000, 0]), Rise(3 << 16), Pull(FALLS)],
    &[GoAcross, PullFirst, When(IsUp, &[Step]), Next, Land, ShowUsual(0x11)],
    FINISH,
];

const LONG_SUPER_KICK: Script = &[
    &[Next, Spend, Threaten, Show(0x30)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Also(NoMark, &[Next, Unfreeze, StopOther([0, 2, 5]), Safe([0xC; 3])]), Step],
    &[Step, When(NoMark, &[]), Also(HighMark, &[Next]), ClearMark, DashByStride],
    &[Next, WholeRow, Fly, Speed([6 << 16, 8 << 16, -0x5000, -0x3000]), Show(0x31)],
    &[DashByStride, When(Playing, &[Step]), Move, Next, Times(4), Show(0x32)],
    &[Move, When(GoesBack, &[Next, StopAcross, Pull(-0x3800), Show(0x33)]), Step],
    &[When(Stays, &[Step]), Land, Next, Show(0x13)],
    END,
];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_PUNCH,
        2 => THROW_WAVE,
        4 => TURNING_KICK,
        6 => TURNING_KICK_IN_AIR,
        8 => SUPER_KICK,
        0xA => SUPER_PUNCH,
        0xC => ROLL,
        0xE => PROVOKE,
        0x10 => ANSWER,
        0x14 => LEAP,
        0x16 => LONG_SUPER_KICK,
        _ => return None,
    })
}
