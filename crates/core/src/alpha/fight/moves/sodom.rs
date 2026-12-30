//! *Sodom*.

use super::{
    super::{
        Action, Player, effects,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Scene, Script,
        },
    },
    ACROSS, END, FINISH, is_down, rises,
};
use crate::DataError;

/// Thrown, he jumps back from there.
const JUMP_BACK: &[Do] = &[Next, Speed([-0x2_0000, 0x4_4000, 0, -0x4800]), Fly, Show(0xD)];

fn strength(player: &Player) -> usize {
    usize::from(player.last_strength / 2)
}

// He runs to the other one, takes them up and comes down with them. What both moves of this kind have in common.
const HOP: &[Do] = &[Speed([4 << 16, 0x2_8000, 0, -0xA000]), Fly];
const GO_AT_THEM: &[Do] = &[When(NoMark, &[Step]), Next, Wait(0xA)];
const HOPS: &[Do] = &[ACROSS, MoveStraight, When(WaitEnds, HOP_ENDS), When(Is(is_down), HOP_ENDS)];
const HOP_ENDS: &[Do] = &[Next, NotInAir, SafeFromHolds(5), SayLand, Step];
const TAKE: &[Do] = &[Part(0xC), Call(remember_wait), Lower, Attack, Show(6)];
const LEAVE_FLOOR: &[Do] = &[Also(Marked, &[Next, Fly, Call(will_fall)]), Step];

/// Taking the other one clears it.
fn keep_wait(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WAIT] = player.hold.count.into();
    Ok(false)
}
fn remember_wait(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.doing.more[WAIT] as u8;
    Ok(false)
}
const WAIT: usize = 0;
/// Whether he has been seen changing before he falls.
const HAS_CHANGED: usize = 1;

fn will_fall(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_CHANGED] = 0;
    Ok(false)
}
fn changes_before_falling(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const SLOW: i32 = 2 << 16;
    player.motion.y < SLOW && core::mem::replace(&mut player.doing.more[HAS_CHANGED], 1) == 0
}

const TAKE_UP: Script = &[
    &[Next, Bind, Gain(5), Show(5)],
    &[Next, All(HOP)],
    GO_AT_THEM,
    HOPS,
    &[GrabWith(Reach::Floor, 0x41, TAKE), Next, Show(0xE)],
    END,
    &[Next, Gain(0xF), LaunchAllBy(0x3_FBDC)],
    LEAVE_FLOOR,
    &[
        MoveStraight,
        When(Is(changes_before_falling), &[Show(0xF)]),
        When(Falling, &[Next, Jump([0x1_8000, -8 << 16]), Voice(0xA), Show(7)]),
        ACROSS,
        Step,
    ],
    &[
        MoveStraight,
        When(
            Is(is_down),
            &[
                Next,
                Shakes([0x10, 0x15, 0x1A]),
                HurtWith(0x4E),
                NotInAir,
                Lower,
                Wait(0x11),
                Show(8),
            ],
        ),
        ACROSS,
        Step,
    ],
    &[Also(HasWaited, &[Next]), Step],
    &[When(Playing, &[Step]), ThrowWith(0x41), All(JUMP_BACK)],
    &[MoveStraight, When(Is(is_down), &[NotInAir, Unbind, SayLand, Lower, Stand]), ACROSS],
];

/// How he comes down after his super combos.
const COME_BACK: &[Do] =
    &[MoveStraight, When(Is(is_down), &[NotInAir, SayLand, Lower, Stand]), ACROSS];

const SUPER_TAKE_UP: Script = &[
    &[Next, FreezeQuietly, Wait(0x32), Spend, Threaten, Show(9)],
    &[Next, All(HOP)],
    &[
        Also(Is(has_just_waited), &[Flash]),
        When(IsWaiting, &[When(Waits, &[]), Unfreeze, StopOther([0, 2, 5]), Safe([0; 3])]),
        All(GO_AT_THEM),
    ],
    HOPS,
    &[Call(keep_wait), Grab(0x44, TAKE), Next, Show(0xE)],
    END,
    &[Next, Speed([2 << 16, 0x7_8000, 0, -0x6000])],
    &[When(IsWaiting, &[Tick]), All(LEAVE_FLOOR)],
    &[
        MoveStraight,
        When(Is(changes_before_falling), &[Show(0xF)]),
        When(Falling, &[Next, Rise(-8 << 16), Voice(0xE), Show(7)]),
        ACROSS,
        Step,
    ],
    &[
        MoveStraight,
        When(Is(is_down), &[Next, NotInAir, Lower, Wait(0xB), Shake(0xA), Show(8)]),
        ACROSS,
    ],
    &[When(Waits, &[Step]), Next, Speed([0x1_8000, 0x8_A000, 0, -0x6000]), Hurt(0x45), Show(0xA)],
    LEAVE_FLOOR,
    &[
        MoveStraight,
        When(Is(changes_before_falling), &[Show(0x10)]),
        When(
            Falling,
            &[Next, Wait(0xB), When(IsStrength(0), &[Part(0x1E), StopAcross, Show(0xB)])],
        ),
        ACROSS,
        Step,
    ],
    &[Also(HasWaited, &[Next, Wait(0x29)]), Call(float_up), Step],
    &[When(HasWaited, &[Next, Rise(-0x10 << 16), StopAcross, Show(0xB)]), Call(float), Step],
    &[
        MoveStraight,
        When(Is(is_down), &[Next, NotInAir, Lower, HurtWith(0x46), Call(wait_on_floor), Show(0xC)]),
        ACROSS,
    ],
    &[Also(HasWaited, &[Next]), Step],
    &[
        When(Playing, &[Step]),
        When(IsStrength(4), &[Part(0x26), SpeedAcross([8 << 16, 0]), Say(0x20C), Show(0x2E)]),
        Throw(0x44),
        All(JUMP_BACK),
    ],
    COME_BACK,
    &[When(Playing, &[ACROSS, Step]), Next, Say(0x20C), Show(0x14)],
    &[When(Playing, &[Step]), Throw(0x49), All(JUMP_BACK)],
    COME_BACK,
];
fn float(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.ahead(0x4000);
    player.y += 0x4000;
    Ok(false)
}
fn float_up(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.ahead(0x4000);
    player.y += 1 << 16;
    Ok(false)
}
fn wait_on_floor(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_strongest = player.last_strength == 4;
    // It is stronger when the other one can go on.
    player.shakes = if is_strongest || scene.other.is_beaten() { 0x1C } else { 0x20 };
    player.hold.count = match scene.other.is_beaten() {
        _ if is_strongest => 0xD,
        true => 0x31,
        false => 0x1D,
    };
    Ok(false)
}

/// Runs with his weapons ahead. With all the meter, it ends with a jump.
const SUPER_RUN: Script = &[
    &[Next, Wait(0x32), Spend, Threaten, SpeedAcross([0, -0x6000]), GoBy(RUNS), ShowBy(0x29)],
    &[
        When(
            IsWaiting,
            &[
                Also(Is(has_to_freeze), &[Freeze]),
                When(Waits, &[]),
                Unfreeze,
                StopOther([0, 2, 5]),
                Safe([4, 8, 0x13]),
                All(RUN),
            ],
        ),
        All(RUN),
    ],
    &[Move, When(Is(is_down), &[Next, Lower, NotInAir, Show(0x2D)]), All(FALL_AFTER_A_WHILE)],
    &[When(Playing, FALL_AFTER_A_WHILE), Crouch],
];
const RUNS: u32 = 0x4_0370;
const RUN: &[Do] = &[
    When(
        Over,
        &[
            When(
                IsStrength(4),
                &[
                    Next,
                    Fly,
                    Speed([4 << 16, 0xB_0000, -0x500, -0xE000]),
                    Call(will_fall),
                    Show(0x2C),
                ],
            ),
            Stand,
        ],
    ),
    Also(Marked, &[ClearMark, GoBy(RUNS)]),
    When(GoesBack, &[Step]),
    ACROSS,
    Step,
];
const FALL_AFTER_A_WHILE: &[Do] =
    &[When(Is(has_stopped), &[Step]), When(Is(rises), &[]), Call(stop_in_air), Step];
fn has_just_waited(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count == 0x31
}
fn has_to_freeze(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count == 0x2F
}
fn has_stopped(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_CHANGED] != 0
}
fn stop_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_CHANGED] = 1;
    player.stop = 0xA;
    [player.motion.y, player.motion.more_y] = [0, -0x6000];
    if matches!(scene.other.action, Action::Hurt(_)) {
        scene.other.motion.y += 3 << 16;
    }
    Ok(false)
}

const WEAPONS: Script = &[
    &[Next, Bind, Gain(7), Threaten, SlideBy(0x4_03D0), ShowBy(2)],
    &[Also(Marked, &[ClearMark, Next]), Step],
    &[
        When(Over, &[SaveOther, Stand]),
        Also(Marked, &[ClearMark, Unbind]),
        Also(Is(goes_on), &[ACROSS]),
        AllowBlows,
        Step,
    ],
];
fn goes_on(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.x == 0 || (player.motion.x > 0) == player.looks_right
}

const STEP_THROUGH: Script = &[
    &[Also(Marked, &[Next]), Step],
    &[When(Playing, &[Step]), Next, SpeedAcross([0xC_0000, -0x1_0000]), Show(0x1B)],
    &[When(NoMark, &[Step]), When(Mark(2), SLOW_DOWN), When(GoesBack, SLOW_DOWN), ACROSS, Step],
    &[When(GoesBack, &[Next, Step]), ACROSS, Step],
    FINISH,
];
const SLOW_DOWN: &[Do] = &[Next, Slow(-0x6000), Step];
const STEP_BACK: Script = &[
    &[Also(Marked, &[Next]), Step],
    &[When(Playing, &[Step]), Next, SpeedAcross([0xA_0000, -0xC000]), Show(0x1C)],
    &[When(Over, &[Crouch]), When(NoMark, &[Step]), Also(Is(goes_on), &[ACROSS]), Step],
];

/// Takes them by the neck and runs with them.
const RUN_WITH_THEM: Script = &[
    &[Next, Bind, Gain(8), All(HOP), Attack, Show(0x11)],
    GO_AT_THEM,
    &[ACROSS, MoveStraight, When(WaitEnds, RUN_STARTS), When(Is(is_down), RUN_STARTS)],
    &[Next, Call(forget_hit), Puff(0xF, [-0x1B, 0]), SlideBy(0x4_051C), Show(0x12)],
    &[When(GoesBack, SLOW_DOWN), ACROSS, Call(look_at_hit), Step],
    &[When(GoesBack, MISS), ACROSS, Step],
    END,
    &[GrabAs(Reach::Unguarded, 0x4B, &[Next, DRAG, TimesBy(4), Show(0x13)]), All(MISS)],
    &[
        When(Mark(2), &[Shake(0x18), Call(turn_to_middle), Step]),
        When(NoMark, &[Step]),
        When(
            GoesBack,
            &[When(IsLastTime, &[Next, Show(0x14)]), Hurt(0x4A), Shake(8), Call(drag_again)],
        ),
        ACROSS,
        Call(raise_dust),
        Step,
    ],
    &[When(Playing, &[Step]), Throw(0x4C), All(JUMP_BACK)],
    &[
        MoveStraight,
        When(Is(is_down), &[Lower, WholeRow, NotInAir, Unbind, SayLand, Stand]),
        ACROSS,
    ],
];
const RUN_STARTS: &[Do] = &[Next, NotInAir, Lower, Step];
const MISS: &[Do] = &[Part(0xC), ShowBy(0x17)];
const DRAG: Do = SpeedAcross([0xA_0000, -0xE000]);
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
/// He takes them after it hits, if they were on the floor and did not guard.
fn look_at_hit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !core::mem::take(&mut player.has_hit) || scene.other.is_in_air || player.was_guarded {
        return Ok(false);
    }
    if scene.other.is_beaten() {
        return player.follow(scene, SLOW_DOWN).map(|_| true);
    }
    player.follow(scene, &[Part(0xE), Attack])
}
fn turn_to_middle(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const MIDDLE: core::ops::RangeInclusive<i16> = 0x201..=0x300;
    if !MIDDLE.contains(&player.column()) {
        let looks_right = player.column() < 0x280;
        if looks_right != player.looks_right {
            player.looks_right = looks_right;
            player.motion.x = -player.motion.x;
            player.motion.more_x = -player.motion.more_x;
        }
    }
    Ok(false)
}
fn drag_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_odd = player.doing.times & 1;
    player.follow(scene, &[DRAG, Show(0x15 + is_odd)])?;
    Ok(true)
}
fn raise_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let times = player.doing.times;
    if scene.view.all_pictures & 1 == 0 && player.last_strength / 2 + 3 > times {
        let luck = [scene.random.roll(), scene.random.roll()];
        player.made.push(effects::chip(player, luck));
    }
    if scene.view.all_pictures & 3 == 0 {
        let [ahead, up] = [(); 2].map(|()| i16::from(scene.random.roll() & 0xF));
        let show = match times {
            1 => 0x30,
            _ if scene.random.roll() & 0xF == 0 => effects::DUST,
            _ => effects::LOW_DUST,
        };
        player.made.push(effects::puff_at(player, show, [0x68 + ahead, up]));
    }
    Ok(false)
}

/// From the air, he goes on running.
const LAND_AND_RUN: Script = &[
    &[
        MoveStraight,
        When(Is(is_down), &[Next, Lower, NotInAir, Shake(0xA), Voice(0x10), Call(start_again)]),
        ACROSS,
    ],
    &[Next, Gain(7), Face, Show(0x22)],
    &[When(Playing, &[Step]), Next, Times(0x1F), Attack, Show(0x23)],
    &[When(IsLastTime, &[Next, Show(0x24)]), Call(run), Step],
    END,
];
const RUN_AGAIN: Script = &[
    &[Next, Lower, WholeRow, Shake(0xA), Gain(7), Face, Show(0x25)],
    &[When(Playing, &[Step]), Next, TimesBy(2), Attack, ShowBy(0x26)],
    &[Also(Marked, &[ClearMark, When(IsLastTime, &[Next, Show(0x24)])]), Call(run), Step],
    END,
];
/// What others did to him before does not count for their combo any more.
fn start_again(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.combo = 0;
    Ok(false)
}
fn run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.ahead(8 << 16);
    Ok(false)
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, NotLow, Show(0x21)], END];

/// He sits down, and gets up again.
const SIT: Script = &[
    &[Next, StopAttack, NotLow, Bind, Weaken(3), Gain(4), Show(0x1D), Call(stay_a_bit)],
    &[Also(Marked, &[ClearMark, Call(stay)]), When(Playing, &[Step]), Next, ShowBy(0x1E)],
    GET_UP,
];
const GET_UP: &[Do] = &[When(Playing, &[Step]), Unbind, Stand];
fn stay_a_bit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.steps = [6, 7, 8][strength(player)];
    Ok(false)
}
fn stay(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.steps = [0x18, 0x1A, 0x1C][strength(player)];
    Ok(false)
}

const HOLD: Script = &[
    &[Next, Bind, Gain(6), GrabWith(Reach::Anywhere, 0x56, &[Show(1)]), Part(4), Show(0x30)],
    &[When(NoMark, &[Step]), Next, ThrowWith(0x56), Step],
    GET_UP,
];

const LAST: Script = &[&[Next, Bind, Face, Gain(1), Show(0x36)], FINISH];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => TAKE_UP,
        2 => SUPER_RUN,
        4 => WEAPONS,
        6 => SUPER_TAKE_UP,
        8 => STEP_THROUGH,
        0xA => RUN_WITH_THEM,
        0xC => LAND_AND_RUN,
        0xE => PROVOKE,
        0x10 => STEP_BACK,
        0x14 => SIT,
        0x16 => HOLD,
        0x18 => RUN_AGAIN,
        0x1A => LAST,
        _ => return None,
    })
}
