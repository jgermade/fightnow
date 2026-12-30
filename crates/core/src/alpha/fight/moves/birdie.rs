//! *Birdie*.

use super::{
    super::{
        Edge, Player, effects,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        special::KEPT,
    },
    ACROSS, FINISH,
};
use crate::DataError;

/// To where he goes.
const GOAL: usize = 1;
/// How many blows there have been.
const COUNT: usize = 2;
/// For how many steps he has run.
const STEPS: usize = 4;

/// How far he is from where he goes, less than zero when it is ahead.
fn is_at_goal(player: &Player) -> bool {
    const NEAR: core::ops::Range<i16> = -0x10..0x10;
    NEAR.contains(&(player.column() - player.doing.more[GOAL]))
}
fn sees_edge(player: &Player) -> bool {
    player.edge == Some(if player.looks_right { Edge::Right } else { Edge::Left })
}
fn set_goal(player: &mut Player, columns: i16) {
    let ahead = if player.looks_right { columns } else { -columns };
    player.doing.more[GOAL] = player.column() + ahead;
}
fn strength(player: &Player) -> usize {
    usize::from(player.last_strength / 2)
}

/// Runs with his fist or his head ahead, until the other one is near or there is nowhere to go.
const RUN: Script = &[
    &[Next, Bind, Gain(9), Call(aim), GoBy(0x4_3B04), Slow(-0xC000), ShowBy(5), GlowByStride],
    WAIT_TO_RUN,
    &[
        Call(leave_puff),
        GoAcross,
        When(Is(has_arrived), &[Next, Wait(8), Call(keep_speed), ShowBy(8), GlowByStride]),
        Step,
        GlowByStride,
    ],
    SLOW_DOWN,
    LAST_STEPS,
];
const KEPT_RUN: Script = &[
    &[Next, Bind, Gain(2), Call(aim_kept), SpeedAcross([8 << 16, -0xC000]), ShowBy(0xB)],
    &[Also(Marked, &[Next, Call(forget_steps), Smoke(-0x20)]), Step],
    &[Call(raise_dust), GoAcross, When(Is(has_arrived), &[Next, Wait(8), ShowBy(0x11)]), Step],
    SLOW_DOWN,
    LAST_STEPS,
];
const WAIT_TO_RUN: Part =
    &[Also(Marked, &[Next, Call(forget_steps), Call(streak)]), Step, GlowByStride];
const SLOW_DOWN: Part = &[Also(HasWaited, &[Unbind]), Also(HasSlowed, &[Next]), Step, GlowByStride];
const LAST_STEPS: Part =
    &[Also(HasWaited, &[Unbind]), When(Over, &[Stand]), AllowBlows, Step, GlowByStride];
fn aim(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set_goal(player, [0x18, 0x80, 0x110][strength(player)]);
    Ok(false)
}
/// It depends on the buttons that were kept.
fn aim_kept(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let which = if player.is_alone() {
        usize::from(player.asked_stick() / 2 % 4)
    } else {
        player.doing.more[KEPT] as usize
    };
    set_goal(player, [0x18, 0x60, 0x90, 0x110][which]);
    Ok(false)
}
fn forget_steps(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[STEPS] = 0;
    Ok(false)
}
fn streak(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let streaks = effects::streaks(player);
    player.made.extend(streaks);
    Ok(false)
}
fn leave_puff(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const EACH: i16 = 8;
    let more = &mut player.doing.more[STEPS];
    *more += 1;
    if *more % EACH == 0 {
        player.made.push(effects::puff(player));
    }
    Ok(false)
}
/// It is only seen, but it takes random numbers.
fn raise_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const EACH: i16 = 8;
    let more = &mut player.doing.more[STEPS];
    *more += 1;
    if *more % EACH != 0 {
        return Ok(false);
    }
    player.follow_one(scene, Smoke(-0x20))
}
/// He goes on as fast as he can.
fn keep_speed(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead(8 << 16);
    Ok(false)
}
fn has_arrived(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const NEAR: u16 = 0x30;
    is_at_goal(player) || sees_edge(player) || player.distance as u16 <= NEAR
}

const JUMP_BACK: &[Do] =
    &[Next, Turn, Throw(0x44), Speed([-0x1_8000, 5 << 16, 0, -0x5000]), ShowUsual(0x30)];
const COME_DOWN: Part = &[When(Sinks, &[Next, Land, ShowUsual(0x11)]), Step];

const HOLD: Script = &[
    &[Next, Bind, Gain(5), ShowBy(0x1C)],
    &[
        When(Over, &[Stand]),
        When(NoMark, &[Step]),
        GrabWith(Reach::Floor, 0x44, &[Next, Gain(0x14), Show(0x1A)]),
        Step,
    ],
    &[Also(Marked, &[Next, ClearMark, Shake(0x18), HurtWith(0x47)]), Step],
    &[When(Playing, &[Step]), Next, Turn, Show(0x1F)],
    &[Also(Marked, &[Next, ClearMark, Shake(0x18), HurtWith(0x5C), Wait(0x19)]), Step],
    &[When(HasWaited, JUMP_BACK)],
    COME_DOWN,
    FINISH,
];

const SUPER_HOLD: Script = &[
    &[
        When(Is(is_starting), &[Spend, Threaten, Show(0x23)]),
        Step,
        When(
            Over,
            &[
                Next,
                Fly,
                Unfreeze,
                StopOther([0, 2, 5]),
                Safe([0x16; 3]),
                Speed([4 << 16, 0xC_0000, 0, -0x1_2000]),
                Also(Is(is_with_kick), &[SpeedAcross([0xA_8000, 0])]),
            ],
        ),
        Also(Marked, &[ClearMark, Freeze]),
    ],
    &[
        When(
            Sinks,
            &[Land, GrabAs(Reach::Floor, 0x4A, &[Next, Call(next_blow)]), Part(0x10), Show(0x1B)],
        ),
        Step,
    ],
    &[Also(Marked, &[Next, ClearMark, Shake(0x18), Call(hurt_again), Wait(0x11)]), Step],
    &[When(HasWaited, &[Call(next_blow)])],
    &[Next, Turn, When(IsStrength(0), &[Show(0x28)]), Show(0x2A)],
    &[Also(Marked, &[Next, ClearMark, Shake(0x18), Call(hurt_last), Wait(0x11)]), Step],
    &[When(
        HasWaited,
        &[Next, Turn, Throw(0x4A), Fly, Speed([-0x1_8000, 5 << 16, 0, -0x5000]), ShowUsual(0x30)],
    )],
    COME_DOWN,
    FINISH,
];
/// Only the first step of a move.
const HAS_STARTED: usize = 3;
fn is_starting(player: &mut Player, _: &mut Scene<'_>) -> bool {
    core::mem::replace(&mut player.doing.more[HAS_STARTED], 1) == 0
}
fn is_with_kick(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.is_kick
}
fn next_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SHOWN: [&[u8]; 3] = [&[0x25], &[0x25, 0x29], &[0x25, 0x26, 0x29]];
    let count = player.doing.more[COUNT] as usize;
    let Some(show) = SHOWN[strength(player)].get(count) else {
        return player.follow(scene, &[Next]);
    };
    player.doing.more[COUNT] += 1;
    player.follow(scene, &[Part(4), Show(*show)])
}
fn hurt(player: &mut Player, scene: &mut Scene<'_>, count: i16) -> Result<bool, DataError> {
    const FIRST: [i16; 3] = [0x4B, 0x4D, 0x50];
    let index = (FIRST[strength(player)] + count) as u8;
    player.follow_one(scene, Hurt(index))
}
fn hurt_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    hurt(player, scene, player.doing.more[COUNT] - 1)
}
fn hurt_last(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    hurt(player, scene, player.doing.more[COUNT])
}

/// Runs three times. When it is not the weakest one, something else comes after.
const SUPER_RUN: Script = &[
    &[
        When(Is(is_starting), &[Spend, Threaten, ShowBy(0x2B)]),
        Step,
        Also(Marked, &[ClearMark, Freeze]),
        When(
            HasFlags,
            &[
                Next,
                Unfreeze,
                StopOther([0, 2, 5]),
                Safe([4, 0xA, 0x10]),
                ShowBy(0x40),
                All(START_TO_RUN),
            ],
        ),
    ],
    START_TO_RUN,
    &[Call(raise_dust), GoAcross, When(Is(reaches_after_hit), &[Next, Call(show_blow)]), Step],
    &[
        Also(Is(goes_on), &[ACROSS]),
        When(Playing, &[Step]),
        Call(count_blow),
        When(
            Is(was_last_blow),
            &[
                When(IsStrength(0), &[Stand]),
                When(IsStrength(2), &[Part(8), Show(0x3A)]),
                When(Is(other_is_steady), &[Stand]),
                Part(8),
                Show(0x3B),
            ],
        ),
        Part(2),
        ShowBy(0x2E),
    ],
    &[Also(Over, RUN_FAR), Step],
    &[
        GoAcross,
        When(Is(reaches_next), &[Next, When(IsStrength(4), &[Show(0x3D)]), Show(0x3C)]),
        Step,
    ],
    &[
        When(IsStrength(4), &[ACROSS, When(Playing, &[Step]), Next, Show(0x3E)]),
        When(Playing, &[Step]),
        Stand,
    ],
    &[Also(Over, &[Call(forget_hit), All(RUN_FAR), Smoke(-0x20)]), Step],
    &[GoAcross, When(Is(reaches_last), &[Next, Show(0x3F)]), Step],
    FINISH,
];
const START_TO_RUN: Part = &[
    Also(
        Marked,
        &[
            Next,
            Call(forget_hit),
            SpeedAcross([9 << 16, -0x4000]),
            Call(aim_at_first),
            Call(forget_steps),
            Smoke(-0x20),
        ],
    ),
    Step,
];
const RUN_FAR: &[Do] = &[Next, Call(aim_far), SpeedAcross([8 << 16, -0xC000])];
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
fn aim_at_first(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set_goal(player, 0xC0);
    Ok(false)
}
fn aim_far(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    set_goal(player, 0x160);
    Ok(false)
}
/// He has come to where he goes, to an edge, or the other one is this near of a place ahead.
fn reaches(player: &Player, scene: &Scene<'_>, ahead: i16, near: u16) -> bool {
    let left = player.doing.more[GOAL] - player.column();
    let has_passed = if player.looks_right { left < 0 } else { left > 0 };
    let edge = if player.motion.x < 0 { Edge::Left } else { Edge::Right };
    let ahead = if player.looks_right { ahead } else { -ahead };
    has_passed
        || player.edge == Some(edge)
        || (player.column() + ahead - scene.other.column()).unsigned_abs() <= near
}
fn reaches_after_hit(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.has_hit || reaches(player, scene, 0x20, 0x40)
}
fn reaches_next(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    reaches(player, scene, 0x14, 0x32)
}
fn reaches_last(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    reaches(player, scene, 0x20, 0x50)
}
fn show_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FIRST: u8 = 0x31;
    let show = FIRST + 3 * strength(player) as u8 + player.doing.more[COUNT] as u8;
    player.follow_one(scene, Show(show))
}
const LAST: i16 = 2;
fn goes_on(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] != LAST
}
fn count_blow(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COUNT] += 1;
    Ok(false)
}
fn was_last_blow(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] > LAST
}
fn other_is_steady(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    !scene.other.stun.is_dizzy
}

/// Holds them, and hits them with his head some times.
const HEAD: Script = &[
    &[Next, Gain(5), Bind, ShowBy(0x1C)],
    &[
        When(Over, &[Stand]),
        When(NoMark, &[Step]),
        GrabWith(Reach::Floor, 0x54, &[Next, TimesBy(1), Gain(0xF), Show(0x20)]),
        Step,
    ],
    &[
        When(Over, &[When(IsLastTime, &[Next, Show(0x22)]), Show(0x21)]),
        Also(Marked, &[ClearMark, Shake(0x18), HurtWith(0x57)]),
        Step,
    ],
    &[When(Over, &[Unbind, Stand]), Also(Marked, &[ClearMark, ThrowWith(0x54)]), Step],
];

/// It depends on where the stick is.
const PROVOKE: Script = &[&[Next, Bind, Attack, Taunt, Call(choose_taunt)], FINISH];
fn choose_taunt(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BACK: u16 = 1;
    const FORWARD: u16 = 2;
    let stick = player.input().held_by_look;
    let mut show = 0x17;
    if stick & FORWARD != 0 {
        show += 1;
        player.is_attacking = false;
    }
    if stick & BACK != 0 {
        show += 2;
        player.is_attacking = false;
    }
    player.follow_one(scene, Show(show))
}
const AFTER_GUARD: Script = &[&[Next, Shine, Smoke(-0x20)], FINISH];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RUN,
        2 => KEPT_RUN,
        4 => HOLD,
        6 => SUPER_HOLD,
        8 => SUPER_RUN,
        0xA | 0xE => AFTER_GUARD,
        0xC => PROVOKE,
        0x12 => HEAD,
        _ => return None,
    })
}
