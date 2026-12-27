//! *Ryu*, and what others have from him.

use super::{
    super::{
        FLOOR, effects,
        player::Player,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class},
    },
    END, FALLS, FINISH, RECOVER,
};
use crate::DataError;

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
    &[Next, Bind, GainBy(5), LandQuietly, Rise(4 << 16), Fly, Pull(FALLS), GoBy(0x3_4F22), Show(7)],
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

fn raise_twisters(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.extend(effects::twisters(player, false));
    Ok(false)
}
const SUPER_KICK: Script = &[
    &[Next, Rise(4 << 16), Pull(FALLS), StopAcross, Spend, Threaten, Show(0x1C)],
    &[Also(Marked, &[Next, Call(raise_twisters), Freeze]), Step],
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
    &[GoAcross, When(TouchesStraight, &[Next, SayLand, ShowBy(0x2E)]), Step],
    END,
];

/// Two blows and the punch that goes up, with all of the meter. If the first one hits from near, it is another one (`0x35522`).
const SUPER_PUNCH: Script = &[
    &[Next, Spend, Threaten, Show(0x2A)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[
        When(Marked, &[Step]),
        Next,
        Unfreeze,
        Call(forget_hit),
        Damage(6),
        StopOther([0, 2, 5]),
        SpeedAcross([8 << 16, -0x8000]),
        Step,
    ],
    &[
        When(Over, &[Stand]),
        When(Is(has_connected), &[ClearMark, Part(0x10), TWISTER, Show(0x2C)]),
        When(Is(has_only_touched), &[ClearMark, Part(8), TWISTER, Show(0x2B)]),
        When(HighMark, &[ClearMark, Part(0xE), Call(slide), Step]),
        Call(hurt_more_each_time),
        Call(slide),
        Step,
    ],
    &[
        When(HighMark, &[Step]),
        When(Marked, &[Call(go_ahead), Step]),
        Next,
        Fly,
        Speed([4 << 16, 0xA << 16, -0x8000, -0x6000]),
        Step,
    ],
    &[
        Call(slide),
        MoveStraight,
        Also(Is(is_under_floor), &[Next, LandQuietly]),
        When(Marked, &[]),
        Step,
    ],
    &[When(Playing, &[Step]), Call(remember_it), Stand],
    &[When(Over, &[Stand]), When(Is(is_sliding), &[Call(slide)]), Step],
    &[
        Step,
        When(HighMark, &[]),
        When(Marked, &[Call(go_ahead)]),
        Part(0xA),
        Fly,
        Speed([0, 0xA << 16, 0, -0x6000]),
        Dash(0x18),
    ],
];
const HITS: usize = 0;
const TWISTER: Do = Call(raise_twister);
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    player.doing.more[HITS] = 0;
    Ok(false)
}
/// What goes up around him, a bit ahead.
fn raise_twister(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.damage = 0;
    player.x += player.ahead(0x20 << 16);
    player.made.extend(effects::twisters(player, true));
    Ok(false)
}
/// The end of the first blow, if it has hit, and as well as it can.
fn has_connected(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    /// How much the last blow takes, which is the one that has to hit.
    const ALL: u8 = 0x30;
    const NEAR: i16 = 0x60;
    const IS_LOW: u32 = 0xD;
    let other = &scene.other;
    player.animation.frame.mark & 0x80 != 0
        && player.has_hit
        && player.doing.damage == ALL
        && player.distance < NEAR
        && !player.is_in_air
        && scene.program.u8(other.animation.frame.address + IS_LOW) == Some(0)
        && !other.is_beaten()
}
fn has_only_touched(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & 0x80 != 0 && player.has_hit
}
fn is_under_floor(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.y >> 16 < FLOOR >> 16
}
/// The later it hits, the more it takes.
fn hurt_more_each_time(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const DAMAGE: [u8; 8] = [6, 8, 0xC, 0x10, 0x14, 0x18, 0x20, 0x30];
    if player.animation.frame.attack != 0 && !player.has_hit {
        player.doing.more[HITS] = (player.doing.more[HITS] + 1).min(DAMAGE.len() as i16 - 1);
        player.doing.damage = DAMAGE[player.doing.more[HITS] as usize];
    }
    Ok(false)
}
/// Until he would go back.
fn slide(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = player.x.wrapping_add(player.motion.x);
    player.motion.x = player.motion.x.wrapping_add(player.motion.more_x);
    if player.ahead(player.motion.x) < 0 {
        [player.motion.x, player.motion.more_x] = [0; 2];
    }
    Ok(false)
}
fn is_sliding(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.ahead(player.motion.x) >> 16 != 0
}
fn go_ahead(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.ahead(3 << 16);
    Ok(false)
}
/// If they have lost with this, he does something else at the end.
fn remember_it(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if scene.other.is_beaten() {
        player.counts[HITS] = 1;
    }
    Ok(false)
}

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, StopAttack, NotLow, When(GoesForward, &[Show(0x25)]), Show(0x24)],
    FINISH,
];

/// After guarding.
const ANSWER: Script =
    &[&[When(Over, &[Next, Show(0x18)]), Also(Marked, &[ClearMark, Shine]), Step], FINISH];

/// A wave that is not there.
const FAKE: Script = &[&[Next, Bind, Weaken(2), Show(0x26)], FINISH];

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
        0x16 => SUPER_PUNCH,
        _ => return None,
    })
}
