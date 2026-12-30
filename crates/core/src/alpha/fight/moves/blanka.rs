//! *Blanka*.

use super::{
    super::{
        FLOOR, Player, effects,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, FRUIT},
    },
    CROUCH, FINISH, RECOVER, forget_hit, has_hit, is_at_edge, touches,
};
use crate::{DataError, alpha::character::Style};

/// He ends crouched, and the other one cannot be held at once.
const RECOVER_LOW: Part = &[When(Playing, &[AllowBlows, Step]), SaveOther, Crouch];

/// He jumps forward, or back, without attacking.
const JUMP_FORWARD: Script = &[
    &[Next, Weaken(3), Bind, NotLow, StopAttack, Show(2)],
    &[Step, When(NoMark, &[]), Next, Fly, Speed([7 << 16, 4 << 16, -0x1000, -0x7000])],
    &[Move, When(Rises, &[Step]), Next, Show(3)],
    &[When(Stays, &[]), Next, LandQuietly, Hurry, Step],
    RECOVER_LOW,
];
const JUMP_BACK: Script = &[
    &[Next, Weaken(3), Bind, SafeFromHolds(8), NotLow, StopAttack, Show(4)],
    &[Step, When(NoMark, &[]), Next, Fly, Speed([-9 << 16, 4 << 16, 0x2000, -0x7000])],
    &[Move, When(Rises, &[Step]), Next, SpeedAcross([-1 << 16, 0x1000]), Show(5)],
    &[Also(NoStride, &[Step]), When(Stays, &[]), Next, Land, Unbind, Hurry, Step],
    RECOVER_LOW,
];

/// Electricity around him, for as long as he presses buttons for it.
const ELECTRICITY: Script = &[
    &[Next, Bind, Gain(7), ShowBy(0xC)],
    &[When(NoMark, &[Step]), Next, Wait(TIME), Glow(0x3A), Call(go_on)],
    &[Call(go_on)],
    RECOVER,
];
/// For how many steps each press counts.
const TIME: u8 = 0xF;
fn go_on(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// To change to a stronger one he has to be faster: how many steps are left at least.
    const SOONER: [u8; 3] = [0, 3, 6];
    const PUNCHES: u16 = 7;
    const END: &[Do] = &[Part(6), Glow(0), Unbind, ShowBy(0x12)];
    if player.is_beaten() || scene.other.is_beaten() {
        return player.follow(scene, END);
    }
    if player.is_alone() {
        return go_on_alone(player, scene, END);
    }
    let strength = (player.input().pressed >> 8 & PUNCHES).trailing_zeros() as usize;
    if strength < SOONER.len() && SOONER[strength] < player.hold.count {
        player.hold.count = TIME;
        let strength = 2 * strength as u8;
        if strength != player.last_strength {
            player.last_strength = strength;
            return show_same(player, scene, ShowBy(0xF));
        }
    } else {
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count == 0 {
            return player.follow(scene, END);
        }
    }
    player.follow(scene, &[Weaken(0), Step])
}
const DARES: u32 = 0x6_199E;
/// The computer does it for some turns of the animation, or until it does not dare to.
fn go_on_alone(player: &mut Player, scene: &mut Scene<'_>, end: &[Do]) -> Result<bool, DataError> {
    if player.hold.count == TIME {
        player.hold.count = if player.doing.is_other_way { 3 } else { 0 };
    }
    if !player.animation.has_flags() {
        return player.follow_one(scene, Step);
    }
    player.doing.weakness = 0;
    player.doing.is_chained = true;
    let ends = if player.doing.is_other_way {
        player.hold.count = player.hold.count.wrapping_sub(1);
        player.hold.count == 0
    } else {
        player.dares(scene, DARES)?
    };
    player.follow(scene, if ends { end } else { &[Step] })
}
/// Another animation, from the frame that matches this one, which says it with its stride and its mark.
fn show_same(player: &mut Player, scene: &mut Scene<'_>, show: Do) -> Result<bool, DataError> {
    let frame = player.animation.frame;
    let same = u16::from_be_bytes([frame.stride as u8, frame.mark]);
    player.follow_one(scene, show)?;
    player.show_frame_at(scene.program, same.into())
}

/// He bounces away from the other one.
const BOUNCE: &[Do] = &[Call(bounce), Speed([-2 << 16, 0xA << 16, 0, -0x8000])];
fn bounce(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.is_bouncing = true;
    player.x &= !0xFFFF;
    player.y &= !0xFFFF;
    Ok(false)
}
const FALLS_ROLLING: Part =
    &[Move, When(Rises, &[Step]), When(IsUp, &[Step]), Next, LandQuietly, ShowByLevel(7)];

/// He rolls forward.
const ROLL: Script = &[
    &[
        Next,
        Bind,
        Fly,
        Gain(6),
        Call(forget_hit),
        WholeRow,
        Speed([0; 4]),
        GoBy(0x6_096A),
        Call(count_steps),
        ShowByLevel(6),
    ],
    &[Step, When(NoMark, &[]), Next, Hurry, Step],
    &[
        When(Is(has_hit), &[Part(6), All(BOUNCE)]),
        When(Is(is_at_edge), ROLL_ENDS),
        When(Is(touches), ROLL_ENDS),
        When(IsLastTime, ROLL_ENDS),
        Call(roll),
        Step,
    ],
    FALLS_ROLLING,
    CROUCH,
];
const ROLL_ENDS: &[Do] = &[Part(8), LandQuietly, ShowByLevel(7)];
fn count_steps(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = [0x19, 0x19, 0x3C][usize::from(player.last_strength / 2).min(2)];
    Ok(false)
}
/// Only to the side.
fn roll(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = player.x.wrapping_add(player.motion.x);
    player.motion.x = player.motion.x.wrapping_add(player.motion.more_x);
    Ok(false)
}

/// He goes back, and then rolls over the other one.
const ROLL_BACK: Script = &[
    &[Next, Bind, Gain(6), Call(forget_hit), WholeRow, LaunchPairsBy(0x6_0D9C), ShowByLevel(0x15)],
    &[Step, When(NoMark, &[]), Next, Fly, ClearMark],
    &[Also(NoMark, &[Step]), When(Lands, &[Next, Land, Hurry])],
    &[Step, When(NoMark, &[]), Next, Fly, ClearMark, Raise(0x28), LaunchPairsBy(0x6_0E68)],
    &[
        When(
            Is(has_hit),
            &[Next, Speed([-2 << 16, 0x4_8000, 0x400, -0x5000]), WholeRow, Call(whole_column)],
        ),
        All(COMES_DOWN),
    ],
    COMES_DOWN,
    &[When(Playing, &[Step]), When(TimeIsOut, &[Stand]), Step],
];
const COMES_DOWN: Part =
    &[Step, When(Lands, &[Part(0xC), LandQuietly, Hurry, Call(wait_on_floor), ShowByLevel(0x16)])];
fn whole_column(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x &= !0xFFFF;
    Ok(false)
}
fn wait_on_floor(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.last_strength / 2 + 1;
    Ok(false)
}

/// He rolls up.
const ROLL_UP: Script = &[
    &[Next, Bind, Fly, Gain(6), Call(forget_hit), WholeRow, Call(launch_up), ShowByLevel(0x1B)],
    ROLLS_UP,
    ROLL_FALLS,
    CROUCH,
];
const ROLLS_UP: Part = &[
    When(Is(has_hit), HITS_UP),
    Move,
    When(
        IsStyle(Style::X),
        &[When(Rises, &[Step]), Next, Speed([0, 0, 0, -0x7000]), ShowByLevel(0x1C)],
    ),
    When(GoesBack, &[Next, Speed([-0x3_8000, 0, 0x1800, -0x7000]), ShowByLevel(0x1C)]),
    Step,
];
const HITS_UP: &[Do] = &[Part(4), All(BOUNCE)];
const ROLL_FALLS: Part = &[
    When(NoMark, &[Step]),
    Move,
    Also(Is(goes_forward), &[StopAcross]),
    When(IsUp, &[Step]),
    Next,
    LandQuietly,
    ShowBy(0x21),
];
fn launch_up(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_x = player.character.style == Style::X;
    player.follow_one(scene, LaunchPairsBy(if is_x { 0x6_1052 } else { 0x6_1022 }))
}
/// At least a column in each step.
fn goes_forward(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.ahead(player.motion.x) >> 16 > 0
}

/// After guarding he rolls up too, with style A.
const ANSWER: Script = &[
    &[
        When(Playing, &[Also(Marked, &[ClearMark, Shine]), Step]),
        Next,
        Bind,
        Fly,
        Call(forget_hit),
        WholeRow,
        Speed([0xA << 16, 0xE << 16, -0x7000, -0xC000]),
        Show(0x3C),
    ],
    ROLLS_UP,
    ROLL_FALLS,
    CROUCH,
];
const ANSWER_V: Script =
    &[&[When(Playing, &[Also(Marked, &[ClearMark, Shine]), Step]), Next, Show(0x3D)], FINISH];

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, StopAttack, NotLow, Wait(2), Show(0x32)],
    &[Also(Marked, &[ClearMark, When(TimeIsOut, &[Stand])]), Step],
];

const START: &[Do] = &[Next, Spend, Threaten];
const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// He rolls in his place for as long as the button is kept, and then forward.
const SUPER_ROLL: Script = &[
    &[All(START), SafeFromHolds(2), NotLow, Call(forget_hit), Call(keep_button), ShowByLevel(0x33)],
    &[SafeFromHolds(2), When(LowMark, &[Step]), Next, Freeze, Step],
    &[SafeFromHolds(2), Step, When(HighMark, &[]), Next, All(GO), Safe([4, 0x10, 0x23])],
    &[When(HasStride, &[Step]), Next, Fly, LaunchPairsBy(0x6_0B1C), Step],
    &[When(Stays, &[Step]), Next, Land, Wait(0x5A), Step],
    &[Step, Call(charge)],
    &[
        When(Is(is_at_edge), SUPER_ENDS),
        When(TimeIsOut, SUPER_ENDS),
        When(Is(has_hit_enough), &[Next, Fly, Call(stop_hitting), All(BOUNCE), Step]),
        Call(roll),
        Step,
    ],
    &[When(Stays, &[Step]), Next, LandQuietly, Wait(0), ShowByLevel(7)],
    &[When(Playing, &[Step]), When(TimeIsOut, &[Crouch]), Step],
];
const SUPER_ENDS: &[Do] = &[Part(0x10), Wait(0xE), ShowByLevel(7)];
const KEPT: usize = 0;
/// The strongest punch that he did it with.
fn keep_button(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[KEPT] = match player.input().moved() >> 8 & 7 {
        4.. => 4,
        2 | 3 => 2,
        _ => 1,
    };
    Ok(false)
}
fn charge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The longer he waits, the faster he goes.
    const SPEEDS: u32 = 0x6_0C42;
    const MORE: u32 = 0x18;
    let is_kept = player.held >> 8 & player.doing.more[KEPT] as u16 != 0;
    if !scene.other.is_beaten() && !player.touches && is_kept {
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count != 0 {
            if player.hold.count & 0xF == 0 {
                // Dust around him.
                player.made.push(effects::raises(player));
            }
            return Ok(true);
        }
    }
    player.follow_one(scene, Next)?;
    if player.character.style == Style::X {
        player.follow_one(scene, Face)?;
    }
    // The frame that he leaves now may have been seen in this same step.
    player.say_frame(scene.program)?;
    player.has_hit = false;
    [player.motion.y, player.motion.more_y] = [0; 2];
    let steps = player.animation.steps;
    show_same(player, scene, ShowByLevel(0x34))?;
    player.animation.steps = steps;
    let speeds = match player.hold.count {
        0x3C.. => 0,
        0x1E..0x3C => MORE,
        _ => 2 * MORE,
    };
    player.doing.times = player.last_strength / 2 + 1;
    player.follow(scene, &[SlideBy(SPEEDS + speeds), Wait(0x1E), Voice(0x13)])
}
/// He goes through the other one some times.
fn has_hit_enough(player: &mut Player, _: &mut Scene<'_>) -> bool {
    if !core::mem::take(&mut player.has_hit) {
        return false;
    }
    player.doing.times = player.doing.times.wrapping_sub(1);
    (player.doing.times as i8) < 0
}
fn stop_hitting(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.misses = 1;
    Ok(false)
}

/// He jumps out of the view, fruit falls, and he comes down on the other one.
const SUPER_FRUIT: Script = &[
    &[Next, Show(0x24)],
    &[Step, When(Marked, &[]), Next, Raise(0x40), Fly, Speed([0, 0x8_8000, 0, -0x6000])],
    &[Move, When(Is(is_low), &[]), Next, LowerTo(0x80), All(FREEZE)],
    FREEZE,
    &[
        Also(TimeIsOut, &[Next, All(GO), Safe([0; 3]), Call(count_fruit), Hurry]),
        When(LowMark, &[Step]),
    ],
    &[Call(shake), When(Playing, &[Step]), Call(throw_fruit)],
    &[When(Playing, &[Step]), Next, Call(fly_to_other)],
    &[
        When(Is(is_at_edge), FRUIT_ENDS),
        When(Is(has_hit_now), &[When(TimeIsOut, FRUIT_ENDS), Step]),
        When(Stays, &[Step]),
        Lower,
        Shake(0x10),
        Slam,
        All(FRUIT_ENDS),
    ],
    FALLS_AFTER_FRUIT,
    CROUCH,
];
const FREEZE: Part = &[All(START), Wait(0x3C), Freeze, Step];
const FALLS_AFTER_FRUIT: Part =
    &[Move, When(Rises, &[Step]), When(IsUp, &[Step]), Next, LandQuietly, Show(0x30)];
const FRUIT_ENDS: &[Do] = &[Part(0x10), All(BOUNCE), Show(0x2F)];
fn is_low(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() <= (FLOOR >> 16) as i16 + 0x80
}
/// How many of them have been thrown.
const THROWN: usize = 1;
fn count_fruit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let strength = player.last_strength;
    player.hold.count = strength + 2;
    player.doing.times = if strength == 0 { 2 } else { 0 };
    player.doing.more[THROWN] = 0;
    Ok(false)
}
/// There is more of it if he presses often enough.
fn shake(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const ANY: u16 = 0x770F;
    if player.pressed & ANY != 0 {
        player.doing.times = player.doing.times.wrapping_sub(1);
    }
    Ok(false)
}
/// One where he shakes, and another one that stays on the floor for anybody to hit it.
fn throw_fruit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const LOOSE: u8 = 2;
    player.follow_one(scene, Shake(0x18))?;
    for variant in [0, LOOSE] {
        let number = player.doing.more[THROWN] as u8;
        if scene.shots.add_numbered(player, &Cast { variant, ..FALLING }, number) {
            player.doing.more[THROWN] += 1;
        }
    }
    let is_enough = scene.other.is_beaten()
        || if player.is_alone() {
            !player.dares(scene, DARES)?
        } else {
            player.doing.times <= 0x7F
        };
    if !is_enough {
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count != 0 {
            player.doing.times = match (player.last_strength, player.hold.count) {
                (4, 2) => 8,
                (2, 2) | (4, 3) => 5,
                (2, 3) | (4, 4) => 2,
                (4, 5) => 0,
                _ => 0x7F,
            };
            return player.follow_one(scene, Step);
        }
    }
    player.follow(scene, &[Next, Show(0x25)])
}
const FALLING: Cast = Cast { class: Class::Heavy, ..Cast::new(FRUIT, 0, 0) };
fn fly_to_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ROWS: i32 = 0x10 << 16;
    player.hold.count = player.last_strength / 2 + 2;
    player.follow(scene, &[Raise(0x30), Face])?;
    let away = scene.other.x.wrapping_sub(player.x).wrapping_abs();
    let up = (FLOOR + ROWS - player.y) >> 6;
    let speed = [3 * (away >> 6), 3 * up, 0, 0];
    player.has_hit = false;
    player.doing.hits_all = true;
    let more = match away >> 16 {
        ..=0x20 => 0,
        0x21..=0xB0 => 3,
        _ => 6,
    };
    player.follow(scene, &[Speed(speed), ShowBy(0x26 + more)])
}
fn has_hit_now(player: &mut Player, _: &mut Scene<'_>) -> bool {
    core::mem::take(&mut player.has_hit)
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => JUMP_FORWARD,
        2 => JUMP_BACK,
        6 => ELECTRICITY,
        8 => ROLL,
        0xA => SUPER_ROLL,
        0xC => ROLL_BACK,
        0xE => ROLL_UP,
        0x10 => SUPER_FRUIT,
        0x12 => PROVOKE,
        0x14 => ANSWER_V,
        0x16 => ANSWER,
        _ => return None,
    })
}
