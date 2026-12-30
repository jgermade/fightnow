//! *Sakura*.

use super::{
    super::{
        Player,
        script::{
            Do::{self, *},
            If::*,
            Scene, Script,
        },
        shot::{Cast, Class, GROWING},
    },
    ACROSS, END, FALLS, FINISH, RECOVER, SLIDE,
};
use crate::DataError;

/// She comes down slower than she went up.
const FALL: Do = Also(Falling, &[Pull(-0x5000)]);

/// Whether she has pressed the same punch again, and how many times she has made it bigger.
const PRESSED: usize = 1;
const BIGGER: usize = 2;
const MOST: u8 = 2;
/// A ball that goes less far when it is bigger.
const THROW: Script = &[
    &[Next, Bind, Gain(4), Call(start_small), Show(0xE)],
    &[
        Step,
        When(Playing, &[Call(look_at_buttons)]),
        When(Is(gets_bigger), &[Gain(1), Call(show_bigger)]),
        Next,
        Call(end_growing),
        Threaten,
        ShowBy(0x12),
    ],
    &[Step, When(NoMark, &[]), Next, Wait(5), Call(say_size), Cast(&BALL)],
    &[
        When(Over, &[Stand]),
        When(IsWaiting, &[Also(HasWaited, &[Unbind, AllowBlows]), Step]),
        AllowBlows,
        Step,
    ],
];
const BALL: Cast = Cast { damage: [0xA, 0xE, 0x12], ..Cast::new(GROWING, 0, 0) };
const SUPER_BALL: Cast = Cast {
    variant: 2,
    number: 6,
    hits: [2, 3, 4],
    class: Class::Strong,
    damage: [0xB, 0xD, 0xF],
    ..BALL
};
fn start_small(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.counts[PRESSED], player.counts[BIGGER]] = [0; 2];
    Ok(false)
}
fn look_at_buttons(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let asks = if player.is_alone() {
        player.last_strength != 0
    } else {
        player.pressed & 0x100 << (player.last_strength / 2) != 0
    };
    if asks {
        player.counts[PRESSED] = 1;
    }
    Ok(false)
}
fn gets_bigger(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let is_asked = core::mem::take(&mut player.counts[PRESSED]) != 0;
    let is_bigger = is_asked && player.counts[BIGGER] < MOST;
    player.counts[BIGGER] += u8::from(is_bigger);
    if is_bigger && player.is_alone() {
        player.last_strength -= 1;
    }
    is_bigger
}
fn show_bigger(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Show(0xF + player.counts[BIGGER]))
}
fn say_size(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Voice(if player.last_strength == 0 { 0x17 } else { 0x18 }))
}
fn end_growing(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.last_strength = 2 * player.counts[BIGGER];
    Ok(false)
}

/// After guarding.
const ANSWER: Script = &[
    &[When(Over, &[Next, Show(0x1A)]), Also(Marked, &[ClearMark, Shine]), Step],
    &[Step, When(NoMark, &[]), Next, Fly, Speed([0x1_8000, 0x7_8000, 0, FALLS])],
    &[FALL, When(TouchesStraight, &[Next, Land, Show(0xD)]), ACROSS, Step],
    END,
];
const OTHER_ANSWER: Script =
    &[&[When(Over, &[Next, Show(0x1B)]), Also(Marked, &[ClearMark, Shine]), Step], FINISH];

/// She runs and goes up with a punch.
const RISING_PUNCH: Script = &[
    &[Next, Bind, Gain(7), SpeedAcross([6 << 16, 0]), ShowBy(0xA)],
    &[
        Step,
        When(HighMark, &[GoAcross]),
        When(NoMark, &[]),
        ClearMark,
        Next,
        Fly,
        Slow(0),
        Pull(FALLS),
        LaunchBy(0x4_DF76),
    ],
    &[FALL, When(TouchesStraight, &[Next, Land, Unbind, Show(0xD)]), ACROSS, Step],
    RECOVER,
];

const TURNING_KICK: Script = &[
    &[Next, Bind, Fly, Gain(6), NotLow, ShowBy(0x15)],
    &[Step, When(NoMark, &[]), Next, ClearMark, LaunchAllBy(0x4_E0B4)],
    &[When(TouchesStraight, LANDS), ACROSS, Step],
    RECOVER,
];
const LANDS: &[Do] = &[Next, Land, Unbind, Show(0x18)];
const TURNING_KICK_IN_AIR: Script = &[
    &[Next, Bind, Gain(6), NotLow, SpinInAir(0x4_E93E), Show(0x2F)],
    &[GoAcross, When(TouchesStraight, LANDS), Step],
    RECOVER,
];

/// She jumps, and can kick again and again.
const FALLING_KICKS: Script = &[
    &[Next, Bind, Call(start_kicks), Gain(7), ShowBy(0x24)],
    &[
        Step,
        When(NoMark, &[]),
        ClearMark,
        Next,
        Fly,
        Call(forget_hit),
        Slow(0),
        Pull(FALLS),
        LaunchBy(0x4_E6A4),
    ],
    &[
        Also(Is(kicks), &[Part(8), Call(say_kick)]),
        FALL,
        When(TouchesStraight, LANDS_FROM_KICKS),
        ACROSS,
    ],
    &[Step, When(Playing, &[]), SaveOther, Stand],
    &[
        Step,
        Also(Is(hits), &[Part(0x10), Call(bounce)]),
        FALL,
        When(TouchesStraight, LANDS_FROM_KICKS),
        ACROSS,
    ],
    &[],
    &[Step, When(Marked, &[]), When(HasSlowed, &[Call(slides)]), Next, Show(0x2A)],
    &[Step, When(Playing, &[]), SaveOther, Turn, Stand],
    &[
        Step,
        FALL,
        When(TouchesStraight, LANDS_FROM_KICKS),
        ACROSS,
        When(Falling, &[Also(Is(can_kick), &[Part(4), Call(forget_hit), ShowBy(0x2B)])]),
    ],
];
fn slides(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.raise_as_slides(scene)?;
    Ok(false)
}
const LANDS_FROM_KICKS: &[Do] = &[
    When(Is(has_kicked), &[Land, Part(6), Show(0x27)]),
    LandQuietly,
    Part(0xC),
    Turn,
    SpeedAcross([-2 << 16, 0x2000]),
    Show(0x28),
];
/// Whether she has kicked, and how many times she still can.
const HAS_KICKED: usize = 0;
const KICKS: usize = 1;
fn start_kicks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_KICKED] = 0;
    player.doing.more[KICKS] = 3;
    Ok(false)
}
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
fn kicks(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    let is_asked = can_kick(player, scene) && player.pressed >> 8 & 7 != 0;
    if is_asked {
        player.doing.more[HAS_KICKED] = 1;
        player.doing.more[KICKS] -= 1;
    }
    is_asked
}
/// The first one is another one, and so is the last one (`0x4E6BC`).
fn say_kick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const VOICES: [u8; 4] = [0xF, 0xD, 0xC, 0xC];
    let left = player.doing.more[KICKS] as usize;
    player.follow_one(scene, Voice(VOICES[left.min(VOICES.len() - 1)]))
}
fn can_kick(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[KICKS] != 0
}
fn has_kicked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_KICKED] != 0
}
fn hits(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit
}
fn bounce(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.y = 0x5_8000;
    player.motion.x += player.ahead(2 << 16);
    Ok(false)
}

const SUPER_THROW: Script = &[
    &[Next, Wait(0x33), Spend, Threaten, Show(0x1C)],
    &[Tick, Also(Marked, &[Next, ClearMark, Freeze]), Step],
    &[When(HasWaited, &[Next, Unfreeze, Safe([2, 4, 6]), Show(0x1D)]), Step],
    &[Step, When(NoMark, &[]), Next, Cast(&SUPER_BALL)],
    FINISH,
];

const FAST: Do = SpeedAcross([8 << 16, -0x8000]);
const SUPER_PUNCH: Script = &[
    &[Next, SafeFromHolds(2), FAST, Spend, Threaten, ShowBy(0x1E)],
    &[SafeFromHolds(2), Also(Marked, &[Next, Freeze]), Step],
    &[
        SafeFromHolds(2),
        Step,
        When(HighMark, &[Next, Slow(-0x8000), Pull(FALLS), LaunchBy(0x4_E378)]),
        Also(Mark(2), &[ClearMark, FAST]),
        When(Marked, &[]),
        Also(IsFreezing, &[Unfreeze, StopOther([0, 2, 5]), Safe([5, 0xE, 0x15])]),
        All(SLIDE),
    ],
    &[
        SafeFromHolds(2),
        When(GoesBack, &[Next, Step]),
        Also(NoMark, &[Fly, MoveStraight]),
        ACROSS,
        Step,
    ],
    &[When(RisesStraight, &[Step]), Next, Step],
    &[When(TouchesStraight, &[Next, Land, StopAttack, Step]), When(Marked, &[]), Step],
    END,
];

const SUPER_KICKS: Script = &[
    &[Next, Low, ThreatenLow, Spend, Threaten, ShowBy(0x21)],
    &[Step, When(NoMark, &[]), Next, Freeze],
    &[
        Step,
        When(Marked, &[]),
        Next,
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 8, 0xC]),
        SpeedAcross([3 << 16, 0]),
    ],
    &[Step, Also(Marked, &[ClearMark, Next, Slow(-0x4000)]), All(SLOWER)],
    &[Step, When(Playing, SLOWER), SaveOther, Stand],
];
const SLOWER: &[Do] = &[When(GoesBack, &[]), ACROSS];

const PROVOKE: Script = &[&[Next, Bind, Taunt, NotLow, Show(9)], FINISH];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => THROW,
        4 => ANSWER,
        6 => OTHER_ANSWER,
        8 => RISING_PUNCH,
        0xA => TURNING_KICK,
        0xC => SUPER_THROW,
        0xE => SUPER_PUNCH,
        0x10 => SUPER_KICKS,
        0x12 => PROVOKE,
        0x14 => FALLING_KICKS,
        0x16 => TURNING_KICK_IN_AIR,
        _ => return None,
    })
}
