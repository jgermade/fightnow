//! *Juni* and *Juli*, who do most of what *Cammy* does.

use super::{
    super::{
        Player,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{BALL, Cast, Class},
    },
    ACROSS, FINISH, RECOVER, cammy, is_at_edge, partners,
};
use crate::DataError;

const PROVOKE: Script = &[&[Next, Bind, Taunt, NotLow, Show(0x4D)], FINISH];

/// She runs until the edge of the view or for some time, and stops with a blow.
const RUN: Script = &[
    &[Next, Bind, NotLow, Voice(0x13), Gain(6), STARTS],
    &[
        Also(NoMark, &[ACROSS]),
        When(Is(goes_on), &[Step]),
        Next,
        SpeedAcross([3 << 16, 0x3000]),
        Show(0x59),
    ],
    &[Also(Marked, &[ACROSS]), When(Playing, &[Step]), Stand],
    // The same after guarding.
    &[When(Playing, &[Also(Marked, &[ClearMark, Shine]), Step]), Part(2), Bind, NotLow, STARTS],
];
const STARTS: Do = All(&[Call(wait_to_run), SlideBy(0x6_D22E), Show(0x58)]);
fn wait_to_run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = [0xC, 0x17, 0x27][usize::from(player.last_strength / 2).min(2)];
    Ok(false)
}
fn goes_on(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    if is_at_edge(player, scene) {
        return false;
    }
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.hold.count <= 0x7F
}

/// She jumps with the other one, and throws them when both come down.
const THROW: Script = &[
    &[Next, Bind, NotLow, Gain(6), Show(0x2D)],
    &[When(NoMark, &[Step]), Call(grab), Next, Step],
    FINISH,
    &[
        Also(
            NoMark,
            &[When(
                Falls,
                &[
                    Next,
                    Wait(0x19),
                    LandQuietly,
                    Call(hurt),
                    Show(0x56),
                    Put(Place::SameFrame),
                    PutNow,
                    ShowOther(0x2E),
                    Put(Place::Nothing),
                ],
            )],
        ),
        Step,
    ],
    &[
        When(
            HasWaited,
            &[
                Next,
                Fly,
                GoThrough,
                Call(throw),
                Speed([-2 << 16, 6 << 16, 0, -0x5800]),
                ShowUsual(0x14),
            ],
        ),
        Step,
        Put(Place::Nothing),
        StepOther,
    ],
    &[When(Falls, &[Next, LandQuietly, Unbind, Show(0x57)]), Step],
    FINISH,
];
// The numbers go two by two here.
fn grab(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const THEN: &[Do] = &[Part(6), Fly, LaunchPairsBy(0x6_D5D4), Show(0x55)];
    let blow = 0xBB + player.last_strength;
    player.follow_one(scene, GrabAs(Reach::Floor, blow, THEN))
}
fn hurt(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blow = 0xBC + player.last_strength;
    player.follow(scene, &[Shake(0x30), Hurt(blow)])
}
fn throw(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blow = 0xBB + player.last_strength;
    player.follow_one(scene, Throw(blow))
}

/// Many kicks while she goes ahead.
const KICKS: Script = &[
    &[Next, Bind, NotLow, Gain(6), LaunchPairsBy(0x6_D78C), ShowBy(0x5A)],
    &[Step, Also(HasStride, &[DashByStride, ClearStride]), Also(NoMark, &[Next, Fly])],
    &[When(Falls, &[Next, LandQuietly, Unbind, ShowBy(0x5D)]), Step],
    RECOVER,
];

/// *Juli* stands while a ball goes ahead.
const SUPER_BALL: Script = &[
    &[Next, SAFE, NotLow, Glow(0x44), Spend, Threaten, Show(0x30)],
    &[SAFE, Also(HighMark, &[Next, Freeze, Cast(&BALLS)]), Step],
    &[SAFE, Step, When(HighMark, &[]), Next, Times(0x5A), Unfreeze, Safe([6, 8, 0xA])],
    LASTS,
];
const LASTS: Part = &[When(IsLastTime, &[Stand]), Step];
const SAFE: Do = SafeFromHolds(2);
const BALLS: Cast =
    Cast { hits: [2, 3, 4], class: Class::Heavy, fades: [0, 0], ..Cast::new(BALL, 0, 0) };

pub(super) fn script(who: u8, id: u8) -> Option<Script> {
    const JUNI: u8 = 30;
    Some(match id {
        0 => partners::CHARGE,
        0xE if who == JUNI => partners::HEALING,
        0xE => partners::HEALING_ALONE,
        0x1C => partners::CRASHES,
        0x22 => partners::SPINS,
        4 => cammy::SPIKE,
        6 => cammy::DRILL,
        8 => cammy::QUIET_KNUCKLE,
        0xA => cammy::COMBINATION,
        0xC => cammy::SUPER_DRILL,
        0x10 => RUN,
        0x12 => cammy::DIVE,
        0x16 => THROW,
        0x18 => KICKS,
        0x1E => cammy::SUPER_SPIKE,
        0x26 => SUPER_BALL,
        0x2A => PROVOKE,
        _ => return None,
    })
}
