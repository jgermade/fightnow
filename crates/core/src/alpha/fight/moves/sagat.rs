//! *Sagat*.

use super::{
    super::{
        Player,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, TIGER},
    },
    ACROSS, END, FALLS, FINISH, is_down,
};
use crate::{DataError, alpha::character::Style};

const STOPS: &[Do] = &[Next, StopAcross, Step];
/// Up, until they do not go forward any more.
const RISE: Part = &[When(GoesBack, STOPS), MoveStraight, ACROSS, Step];
const RECOVER_LOW: Part = &[When(Playing, &[AllowBlows, Step]), SaveOther, Crouch];
const CROUCH_AND_SAVE: Part = &[When(Playing, &[Step]), SaveOther, Crouch];

/// The punch that goes up. After losing his temper it is another one.
const RISING_PUNCH: Script = &[
    &[
        Next,
        Bind,
        Gain(7),
        Slow(-0x8000),
        Pull(FALLS),
        LaunchBy(0x4_9612),
        When(Is(is_angry), &[ShowBy(0x2C)]),
        ShowBy(0xE),
    ],
    &[Also(NoMark, &[Next, Fly]), Step],
    RISE,
    &[
        When(
            TouchesStraight,
            &[Next, Land, Unbind, When(IsStrength(0), &[Show(0x11)]), Show(0x12)],
        ),
        Step,
    ],
    RECOVER_LOW,
];
/// How many times he has lost his temper without using it.
const ANGER: usize = 1;
fn is_angry(player: &mut Player, _: &mut Scene<'_>) -> bool {
    core::mem::take(&mut player.counts[ANGER]) != 0
}
const RISING_KNEE: Script = &[
    &[Next, Bind, Gain(7), Slow(-0x8000), Pull(FALLS), LaunchBy(0x4_976C), ShowBy(0x2F)],
    &[Step, When(NoMark, &[]), Next, Dash(0xA), Fly],
    &[Also(NoMark, &[Next, Fly]), Step],
    RISE,
    &[When(TouchesStraight, &[Next, Land, Unbind, Show(0x12)]), Step],
    RECOVER_LOW,
];

const SHOT: Cast = Cast { damage: [9, 0xA, 0xB], fades: [8, 0], ..Cast::new(TIGER, 0, 0) };
const LOW_SHOT: Cast = Cast { number: 6, ..SHOT };
const SUPER_SHOT: Cast = Cast {
    number: 0xC,
    hits: [3, 4, 5],
    class: Class::Strong,
    damage: [8, 0xA, 0xC],
    fades: [2, 8],
    ..SHOT
};
const PREPARE: Part = &[When(NotMark(1), &[Step]), Next, Step];
const WAIT_TO_END: &[Do] = &[Also(WaitEnds, &[Unbind]), AllowBlows];
const THROW: Script = &[
    &[Next, Bind, Gain(4), ShowBy(2)],
    PREPARE,
    &[Step, When(NotMark(2), &[]), Next, Wait(6), Cast(&SHOT)],
    &[All(WAIT_TO_END), When(Playing, &[Step]), Stand],
];
const THROW_LOW: Script = &[
    &[Next, Bind, Gain(4), Low, ShowBy(5)],
    PREPARE,
    &[Step, When(NotMark(2), &[]), Next, Wait(6), Cast(&LOW_SHOT)],
    &[All(WAIT_TO_END), When(Playing, &[Step]), Crouch],
];

const KNEE: Script = &[
    &[Next, Bind, Gain(6), Slow(0), Pull(-0x1_A000), LaunchBy(0x4_9C54), ShowBy(8)],
    &[Step, When(NoMark, &[]), Next, Fly, Dash(0x28)],
    &[Move, When(Falling, &[Next, Speed([1 << 16, 0, 0, -0x1_0000]), Show(0xB)]), Step],
    &[Move, When(Is(is_down), &[Next, Land, Unbind, Step]), When(NoMark, &[Step])],
    RECOVER_LOW,
];

const FREEZE: Part = &[Also(HasStride, &[Next, Freeze]), Step];
const SUPER_KICKS: Script = &[
    &[Next, Speed([2 << 16, 0, 0, 0]), Spend, Threaten, ShowBy(0x15)],
    FREEZE,
    &[Step, When(HasStride, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([4, 6, 0x10])],
    &[Step, When(NotMark(3), &[GoAcross]), Next, Fly, Speed([0xA << 16, 0, 0, 0])],
    &[GoAcross, Also(Mark(4), &[ClearMark]), When(NotMark(0x16), &[Step]), Part(0xA), Step],
    &[When(Playing, &[Step]), Next, NotInAir, SayLand, ShowBy(0x36)],
    CROUCH_AND_SAVE,
];

/// A knee, and then one or more punches that go up.
const SUPER_PUNCHES: Script = &[
    &[Next, Speed([8 << 16, 2 << 16, 0, -0x3000]), Spend, Threaten, ShowBy(0x20)],
    FREEZE,
    &[Step, When(HasStride, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([5, 0x14, 0x1E])],
    &[Step, When(NotMark(2), &[]), Next, Fly, Dash(0x28)],
    &[Move, When(Falling, &[Next, StopAcross, Pull(-0x8000), ShowBy(0x23)]), Step],
    &[
        Move,
        When(
            Is(is_down),
            &[
                Next,
                Land,
                Call(start_punches),
                When(IsStyle(Style::X), &[Show(0x34)]),
                ShowBy(0x26),
            ],
        ),
        When(Mark(4), &[Step]),
    ],
    &[When(NotMark(6), &[Step]), Next, Call(launch), Fly, Step],
    RISE,
    &[
        Move,
        When(
            Is(is_down),
            &[
                When(
                    Is(goes_again),
                    &[Part(0xC), When(IsStyle(Style::X), &[Show(0x35)]), Show(0x29)],
                ),
                Next,
                LandAsIs,
                Show(0x12),
            ],
        ),
        Step,
    ],
    CROUCH_AND_SAVE,
];
/// How many of them there have been.
const PUNCHES: usize = 0;
fn start_punches(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[PUNCHES] = 0;
    Ok(false)
}
fn goes_again(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let punches = &mut player.doing.more[PUNCHES];
    let is_last = player.last_strength != 4 || *punches != 0;
    if !is_last {
        *punches += 1;
    }
    !is_last
}
fn launch(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let strength = player.last_strength;
    player.last_strength += 2 * player.doing.more[PUNCHES] as u8;
    let ends = player.follow_one(scene, LaunchAllBy(0x4_A046));
    player.last_strength = strength;
    ends
}

const SUPER_THROW: Script = &[
    &[Next, Spend, Threaten, Show(0x14)],
    FREEZE,
    &[Step, When(HasStride, &[]), Next, Unfreeze, Safe([2, 4, 6])],
    &[Step, When(NotMark(2), &[]), ClearMark, Next, Cast(&SUPER_SHOT)],
    FINISH,
];

/// After guarding.
const ANSWER: Script = &[
    &[Next, Speed([0x9_8000, 9 << 16, -0x8000, FALLS])],
    &[ClearStride, Also(NoMark, &[Next, Fly]), Step],
    RISE,
    &[Move, When(Is(is_down), &[Next, Land, Show(0x12)]), Step],
    CROUCH_AND_SAVE,
];

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x19)], FINISH];

/// It takes a level, and his next punch that goes up is stronger.
const LOSE_TEMPER: Script = &[
    &[Next, Call(pay), Threaten, StopAttack, NotLow, Show(0x2A)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[When(Playing, &[Step]), Next, Call(get_angry), Unfreeze, Safe([0x10; 3]), Show(0x2B)],
    FINISH,
];
fn pay(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const LEVEL: u8 = 0x30;
    player.meter = player.meter.saturating_sub(LEVEL);
    player.last_strength = 0;
    Ok(false)
}
fn get_angry(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.counts[ANGER] = player.counts[ANGER].wrapping_add(1);
    Ok(false)
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_PUNCH,
        2 => THROW,
        4 => THROW_LOW,
        6 => KNEE,
        8 => SUPER_KICKS,
        0xA => SUPER_PUNCHES,
        0xC => SUPER_THROW,
        0xE => &[END],
        0x10 => ANSWER,
        0x12 => PROVOKE,
        0x16 => LOSE_TEMPER,
        0x18 => RISING_KNEE,
        _ => return None,
    })
}
