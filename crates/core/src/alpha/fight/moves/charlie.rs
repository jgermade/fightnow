//! *Charlie*.

use super::{
    super::{
        Player,
        effects::LOW_DUST,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class},
    },
    CROUCH, END, FINISH, RECOVER, SLIDE,
};
use crate::DataError;

const BOOM: Cast = Cast::new(3, 0, 8);
const SUPER_BOOM: Cast =
    Cast { variant: 1, class: Class::Strong, damage: [0xA, 0xF, 0x14], ..Cast::new(3, 0, 0) };

/// The kick that turns in the air.
const SOMERSAULT: Script = &[
    &[Next, Bind, Gain(9), Speed([0x1_8000, 0, 0, -0x7800]), RiseBy(0x3_AB4A), ShowBy(0xB)],
    &[
        When(Marked, &[Step]),
        Fly,
        GoAcross,
        When(TouchesStraight, &[Next, LandAsIs, Unbind, Show(0xE)]),
        Step,
    ],
    RECOVER,
];

const THROW_BOOM: Script = &[
    &[Next, Bind, Threaten, Gain(2), ShowBy(8)],
    &[Step, When(NoMark, &[]), Next, Cast(&BOOM)],
    &[Also(HasStride, &[ClearStride, Unbind]), When(Over, &[Stand]), AllowBlows, Step],
];

const LAST_KICK: Part = &[When(Over, &[Stand]), Step];
const NEXT_KICK: Part = &[Also(Marked, &[Next, ClearMark]), GoAcross, Step];
/// Kicks going forward, more of them with more strength.
const SUPER_KICKS: Script = &[
    &[Next, Spend, Threaten, ShowBy(0xF)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Step, When(Marked, &[]), Next, ClearMark, Unfreeze, StopOther([0, 2, 5]), Safe([4, 6, 8])],
    &[When(NoMark, &[Step]), Next, ClearMark, SpeedAcross([0x2_2000, 0])],
    NEXT_KICK,
    NEXT_KICK,
    &[When(IsStrength(0), LAST_KICK), All(NEXT_KICK)],
    &[When(IsStrength(2), LAST_KICK), All(NEXT_KICK)],
    LAST_KICK,
];

const COME_DOWN: &[Do] = &[Also(Falling, &[Pull(-0x8000)]), All(SLIDE)];
const LAND_FROM_SOMERSAULTS: Part = &[
    When(Marked, &[Step]),
    Fly,
    All(COME_DOWN),
    When(TouchesStraight, &[LandAsIs, Part(0xC), ShowBy(0x22)]),
    Step,
];
const SUPER_SOMERSAULTS: Script = &[
    &[Next, Spend, Threaten, SpeedAcross([6 << 16, -0x8000]), ShowBy(0x1B)],
    &[Also(HasSomething, &[Next, Freeze]), Step],
    &[
        Step,
        Also(HasStride, &[Next, Unfreeze, StopOther([0, 2, 5]), Safe([5, 0xC, 0x10])]),
        Also(NoMark, COME_DOWN),
    ],
    &[Step, When(Playing, &[Also(NoMark, COME_DOWN)]), Next, LaunchPairsBy(0x3_AF98), ShowBy(0x1E)],
    &[
        When(
            IsStrength(4),
            &[
                Step,
                When(Playing, &[Also(NoMark, COME_DOWN)]),
                Next,
                Speed([0xC << 16, 9 << 16, -0x8000, -0x6000]),
                Show(0x21),
            ],
        ),
        All(LAND_FROM_SOMERSAULTS),
    ],
    LAND_FROM_SOMERSAULTS,
    END,
];

const THROW_SUPER_BOOM: Part = &[Step, When(NoMark, &[]), Next, Cast(&SUPER_BOOM)];
/// It goes on if they press a punch meanwhile.
fn has_pressed(player: &mut Player, _: &mut Scene<'_>) -> bool {
    match &mut player.computer {
        Some(computer) => computer.asks_again(),
        None => player.pressed >> 8 & 7 != 0,
    }
}
/// The computer knows from the start how many it is going to throw.
fn has_thrown_all(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_alone() && player.asked_stick() == 0
}
const SUPER_BOOMS: Script = &[
    &[Next, Wait(6), Spend, Threaten, ShowBy(0x12)],
    &[Step, When(HasSomething, &[Next, Freeze])],
    &[Step, When(HasStride, &[Next, Unfreeze, Safe([2, 4, 6])])],
    THROW_SUPER_BOOM,
    &[
        When(Over, &[Part(0x16), Show(0x18)]),
        When(HasSomething, &[Step]),
        When(Is(has_thrown_all), &[Part(0x16), Show(0x18)]),
        When(Is(has_pressed), &[Next, Show(0x15)]),
        Step,
    ],
    THROW_SUPER_BOOM,
    &[
        When(Over, &[Part(0x16), Show(0x19)]),
        When(HasSomething, &[Step]),
        When(IsStrength(0), &[Part(0x16), Show(0x19)]),
        When(Is(has_thrown_all), &[Part(0x16), Show(0x19)]),
        When(Is(has_pressed), &[Next, Show(0x16)]),
        Step,
    ],
    THROW_SUPER_BOOM,
    &[
        When(Over, &[Part(0x16), Show(0x1A)]),
        When(HasSomething, &[Step]),
        When(IsStrength(0), &[Part(0x16), Show(0x1A)]),
        When(IsStrength(2), &[Part(0x16), Show(0x1A)]),
        When(Is(has_thrown_all), &[Part(0x16), Show(0x1A)]),
        When(Is(has_pressed), &[Next, Show(0x17)]),
        Step,
    ],
    THROW_SUPER_BOOM,
    CROUCH,
    FINISH,
];

/// After guarding.
const ANSWER: Script =
    &[&[Also(Marked, &[Next, Shine]), Step], &[When(Playing, &[Step]), Next, Show(6)], FINISH];
const OTHER_ANSWER: Script =
    &[&[Also(Marked, &[Next, Shine]), Step], &[When(Playing, &[Step]), Next, Show(7)], FINISH];

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, StopAttack, NotLow, When(GoesForward, &[Show(0x26)]), Show(0x25)],
    FINISH,
];

/// A kick while they run says how fast they jump.
fn looks_for_kick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = match player.pressed >> 12 & 7 {
        0 => return Ok(false),
        kicks if kicks & 1 != 0 => 0,
        kicks if kicks & 2 != 0 => 1,
        _ => 2,
    };
    player.follow_one(scene, Next)
}
fn leap(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SPEEDS: [i32; 3] = [6 << 16, 0x6_8000, 7 << 16];
    let speed = SPEEDS[usize::from(player.hold.count.min(2))];
    player.follow_one(scene, Speed([speed, 3 << 16, 0, -0x4000]))
}
const RUN: Script = &[
    &[Next, Bind, SpeedAcross([0x8_8000, -0x4000]), Show(0x2F)],
    &[
        When(Marked, &[Part(0xE), Dust(LOW_DUST, 0), Say(0x22E), Step]),
        Also(HasSlowed, &[]),
        Call(looks_for_kick),
        Step,
    ],
    &[Next, Bind, Gain(6), Call(leap), Show(0x2B)],
    &[Step, When(NoMark, &[]), Next, Fly],
    &[
        GoAcross,
        MoveStraight,
        When(Falling, &[Next, Speed([1 << 16, 0, 0, -0x1_0000]), Show(0x2E)]),
        Step,
    ],
    &[GoAcross, When(TouchesStraight, &[Next, Land, Unbind, Show(0x31)]), Step],
    &[When(Playing, &[Step]), SaveOther, Crouch],
    &[
        When(Over, &[SaveOther, Stand]),
        Also(Marked, &[ClearMark, Dust(LOW_DUST, 0)]),
        Also(HasSlowed, &[]),
        AllowBlows,
        Step,
    ],
];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => SOMERSAULT,
        2 => THROW_BOOM,
        4 => SUPER_KICKS,
        6 => SUPER_SOMERSAULTS,
        8 => SUPER_BOOMS,
        0xA => ANSWER,
        0xC => PROVOKE,
        0xE => OTHER_ANSWER,
        0x12 => RUN,
        _ => return None,
    })
}
