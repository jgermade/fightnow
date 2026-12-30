//! *Cammy*.

use super::{
    super::{
        Player,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
    },
    ACROSS, CROUCH, END, FINISH, RECOVER, is_down,
};
use crate::DataError;

const CAMMY: u8 = 22;

/// What is done at once when they come to the floor again.
const RECOVER_LOW: Part = &[When(Playing, &[AllowBlows, Step]), SaveOther, Crouch];
const FREEZE: Part = &[SafeFromHolds(2), When(LowMark, &[Step]), Next, Freeze, Step];

pub(super) const PROVOKE: Script = &[&[Next, Bind, Taunt, NotLow, Show(0)], FINISH];

fn has_touched(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit || player.was_guarded
}
fn was_guarded(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.was_guarded
}
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.has_hit, player.was_guarded] = [false; 2];
    Ok(false)
}
fn stop_up(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.motion.y, player.motion.more_y] = [0; 2];
    Ok(false)
}

/// She goes up with her feet ahead, and bounces off the other one.
pub(super) const SPIKE: Script = &[
    &[Next, NotLow, Call(forget_hit), Bind, GainBy(6), ShowBy(3)],
    &[When(NoMark, &[Step]), Next, Fly, Wait(7), SlideBy(0x5_B634), Call(only_them::<0x14>), Step],
    &[When(Is(has_touched), BOUNCE_4), ACROSS, Also(HasWaited, &[Next, Call(rise)]), Step],
    &[
        When(Is(has_touched), BOUNCE_4),
        Move,
        Also(Falling, &[Next, SpeedAcross([0x8000, 0]), ShowBy(6)]),
        Step,
    ],
    &[
        Move,
        When(Is(is_down), &[Next, LandQuietly, StopAttack, Unbind, Show(0xC), Call(stay_longer)]),
        Step,
    ],
    RECOVER,
    &[When(Playing, &[ClearMark, Step]), Part(2), Call(forget_hit), Show(2)],
];
const BOUNCE_4: &[Do] = &[Part(8), All(BOUNCE)];
const BOUNCE: &[Do] = &[Speed([-0xC000, 0xA << 16, 0, -0x8000]), ShowBy(9)];
fn rise(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let speed = [6 << 16, 8 << 16, 0xA << 16][usize::from(player.last_strength / 2).min(2)];
    [player.motion.y, player.motion.more_y] = [speed, -0x6000];
    Ok(false)
}
fn stay_longer(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.character.index == CAMMY {
        player.animation.steps += player.last_strength + 1;
    }
    Ok(false)
}

/// She turns as a drill, close to the floor.
pub(super) const DRILL: Script = &[
    &[
        Next,
        NotLow,
        Call(start_drill),
        Call(forget_hit),
        Bind,
        Gain(6),
        When(Is(started_in_air), &[ShowBy(0x31)]),
        ShowBy(0xD),
    ],
    &[Step, When(Marked, &[]), Next, Fly, Call(wait_in_air), LaunchAllBy(0x5_B88A)],
    &[
        When(Is(bounces_in_air), &[Part(0xA), All(BOUNCE_BACK)]),
        When(Is(ends_in_air), &[Part(0xC), Speed([2 << 16, 0, 0, -0x6000]), Show(0x34)]),
        When(Flies, &[Step]),
        Next,
        LandQuietly,
        Call(stop_up),
        SlideBy(0x5_B910),
        Show(0x10),
    ],
    &[When(HasSlowed, &[Next, StopAcross, Unbind])],
    &[AllowBlows, When(Playing, &[Step]), SaveOther, Crouch],
    &[When(Lands, &[Part(6), LandQuietly, Show(0x2C)]), Step],
    &[When(Lands, &[Part(6), LandQuietly, Slow(-0x4000), Show(0x35)]), Step],
];
const BOUNCE_BACK: &[Do] = &[Speed([-0x8000, 8 << 16, 0, -0x8000]), ShowBy(9)];
/// What she counts in some of her moves.
const COUNT: usize = 0;
/// What only *Juni* and *Juli* say.
fn only_them<const VOICE: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    match player.character.index {
        30 | 31 => player.follow_one(scene, Voice(VOICE)),
        _ => Ok(false),
    }
}
fn start_drill(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COUNT] = player.is_in_air.into();
    only_them::<0x13>(player, scene)
}
fn started_in_air(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] != 0
}
fn wait_in_air(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = [0xC, 0x10, 0x14][usize::from(player.last_strength / 2).min(2)];
    Ok(false)
}
fn bounces_in_air(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] != 0 && player.was_guarded
}
fn ends_in_air(player: &mut Player, _: &mut Scene<'_>) -> bool {
    if player.doing.more[COUNT] == 0 {
        return false;
    }
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.hold.count > 0x7F
}

/// She turns over the other one with her fist.
pub(super) const KNUCKLE: Script = &[
    &[Next, NotLow, Bind, Gain(7), ShowBy(0x14)],
    &[When(Marked, &[Step]), Next, Fly, LaunchAllBy(0x5_BA9C), Step],
    &[Also(NoMark, &[Step]), When(Lands, &[Next, Land, Speed([0; 4]), Dash(0x18), Hurry, Step])],
    &[When(Over, &[Stand]), Also(HighMark, &[Unbind]), AllowBlows, Step],
];
/// *Juni* and *Juli* land without a sound.
pub(super) const QUIET_KNUCKLE: Script = &[
    KNUCKLE[0],
    KNUCKLE[1],
    &[
        Also(NoMark, &[Step]),
        When(Lands, &[Next, LandQuietly, Speed([0; 4]), Dash(0x18), Hurry, Step]),
    ],
    KNUCKLE[3],
];

/// She jumps as a ball, and can hold the other one in two ways, or slide when she comes down.
pub(super) const COMBINATION: Script = &[
    &[Next, Times(0), NotLow, StopAttack, Bind, Also(IsFreely, &[Threaten]), Gain(2), Show(0x17)],
    &[Step, When(Marked, &[]), Next, Fly, LaunchAllBy(0x5_BC2A)],
    &[Step, When(NoMark, &[]), Next, Raise(0x28)],
    &[
        Move,
        When(Is(comes_down), &[Part(0xC), LandQuietly, Gain(3), Show(0x1A)]),
        When(Is(is_too_soon), &[Step]),
        When(Is(is_near_floor), &[Step]),
        When(Is(Player::is_alone_in), &[HOLD, Step]),
        When(Is(has_not_kicked), &[Step]),
        Call(grab_by_stick),
        Part(0xE),
        Gain(4),
        Show(0x1B),
    ],
    &[Call(throw_down)],
    &[Call(throw_with_legs)],
    &[Call(slide)],
    &[Call(kick_down)],
];
fn comes_down(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && player.row() <= 0x28
}
fn is_too_soon(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y >= 0
}
fn is_near_floor(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() <= 0x28 + 0x10
}
fn has_not_kicked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.pressed >> 8 & 0x70 == 0
}
/// With the stick to a side she can hold the other one. If not, she goes on with a kick.
fn grab_by_stick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !(scene.asked.stick.left || scene.asked.stick.right) {
        return Ok(false);
    }
    player.follow_one(scene, HOLD)
}
const HOLD: Do = GrabAs(Reach::Anywhere, 0x59, &[Call(choose_throw)]);
/// It depends on how high the other one is.
fn choose_throw(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const HERS: [i16; 32] = [
        0x36, 0x36, 0x3A, 0x3C, 0x2B, 0x3C, 0x44, 0x39, 0x4C, 0x3B, 0x33, 0x4F, 0x39, 0x31, 0x39,
        0x3A, 0x43, 0x31, 0x2B, 0x31, 0x44, 0x3D, 0x36, 0x36, 0x30, 0x34, 0x31, 0x40, 0x42, 0x2E,
        0x36, 0x36,
    ];
    /// Those of *Juli*.
    const JULI: [i16; 32] = [
        0x35, 0x35, 0x35, 0x3E, 0x33, 0x3E, 0x40, 0x3B, 0x3E, 0x3C, 0x36, 0x41, 0x35, 0x37, 0x3B,
        0x3C, 0x3E, 0x32, 0x33, 0x3C, 0x35, 0x3E, 0x3C, 0x35, 0x36, 0x41, 0x35, 0x35, 0x33, 0x37,
        0x36, 0,
    ];
    let heights = if player.character.index == CAMMY { HERS } else { JULI };
    let other = &*scene.other;
    let height = heights[usize::from(other.character.index) % heights.len()];
    let over = player.row().wrapping_sub(other.row());
    let is_high = other.is_in_air || !other.is_low && over < height;
    player.follow(scene, if is_high { &[Part(0xA), Show(0x19)] } else { &[Part(8), Show(0x18)] })
}
/// Goes on with one of these, by how many of them have been done.
fn follow_times(
    player: &mut Player,
    scene: &mut Scene<'_>,
    lists: Script,
) -> Result<bool, DataError> {
    match lists.get(usize::from(player.doing.times)) {
        Some(list) => player.follow(scene, list),
        None => Ok(true),
    }
}
fn go_on(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times += 1;
    Ok(false)
}
const MORE: Do = Call(go_on);

const THROW_DOWN: Script = &[
    &[Step, When(HighMark, &[Put(Place::Holder)]), MORE, Gain(7)],
    &[Step, Also(Marked, &[MORE, Speed([1 << 16, 4 << 16, 0, -0x7000])])],
    &[Also(NotMark(2), &[Step]), When(Lands, &[MORE, LowerTo(0), Call(hurt_down), Hurry, Step])],
    &[
        MORE,
        Call(free_other),
        Call(throw_from_floor),
        Speed([0x1_3000, 8 << 16, 0, -0xB000]),
        Put(Place::Nothing),
    ],
    &[Put(Place::Nothing), Also(NoMark, &[Hurry, Step]), When(Lands, &[MORE, Hurry, Step])],
    CROUCH,
];
// *Juli* does the same with other blows.
fn hurt_down(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.character.index == CAMMY { player.follow_one(scene, Hurt(0x5B)) } else { Ok(false) }
}
fn throw_from_floor(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.character.index == CAMMY {
        player.follow_one(scene, Throw(0x60))
    } else {
        player.follow(scene, &[Light(0x5B), Throw(0x59)])
    }
}
fn hurt_with_legs(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blow = if player.character.index == CAMMY { 0x5A } else { 0x5B };
    player.follow(scene, &[Shake(0x16), Hurt(blow)])
}
fn throw_far(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blow = if player.character.index == CAMMY { 0x61 } else { 0x5A };
    player.follow_one(scene, Throw(blow))
}
fn throw_down(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    follow_times(player, scene, THROW_DOWN)
}
fn free_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    Ok(false)
}
fn has_come_down(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && player.row() <= 0x28
}
const THROW_WITH_LEGS: Script = &[
    &[
        Step,
        When(Marked, &[Step, Put(Place::Holder)]),
        MORE,
        Fly,
        Speed([4 << 16, 0x4_8000, -0x800, -0x3800]),
        Gain(5),
    ],
    &[When(Is(has_come_down), &[MORE, LandQuietly, Hurry, Step]), Move, Also(NoMark, &[Step])],
    &[MORE, Wait(0x10), Call(hurt_with_legs)],
    &[When(
        HasWaited,
        &[
            MORE,
            Call(free_other),
            Call(throw_far),
            Speed([-2 << 16, 5 << 16, 0, -0x3C00]),
            Put(Place::Nothing),
        ],
    )],
    &[Put(Place::Nothing), Also(Marked, &[Hurry, Step]), When(Lands, &[Crouch]), Step],
];
fn throw_with_legs(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    follow_times(player, scene, THROW_WITH_LEGS)
}
const SLIDE_DOWN: Script = &[
    &[MORE, Low, Attack, Call(slow_slide), Call(stop_up), Gain(3)],
    &[ACROSS, When(Is(has_stopped), &[StopAcross, MORE, Hurry, Step]), When(Marked, &[]), Step],
    RECOVER,
];
fn slide(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    follow_times(player, scene, SLIDE_DOWN)
}
fn has_stopped(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.ahead(player.motion.x) <= 0
}
fn slow_slide(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let slow = [-0x3800, -0x4800, -0x5800][usize::from(player.last_strength / 2).min(2)];
    player.follow_one(scene, Slow(slow))
}
const KICK_DOWN: Script =
    &[&[Move, When(Is(is_down), &[MORE, LandQuietly, Show(0x1C)]), Step], RECOVER_LOW];
fn kick_down(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    follow_times(player, scene, KICK_DOWN)
}

/// The drill, and then the spike.
pub(super) const SUPER_DRILL: Script = &[
    &[Next, NotLow, SafeFromHolds(2), Spend, Threaten, ShowBy(0x21)],
    FREEZE,
    &[
        SafeFromHolds(2),
        Step,
        When(HighMark, &[]),
        Next,
        Unfreeze,
        StopOther([0, 2, 5]),
        Call(stay_safe),
        Fly,
        LaunchPairsBy(0x5_C1CA),
    ],
    &[When(Lands, &[Next, LowerTo(0), LaunchPairsBy(0x5_C242), Show(0x24)]), Step],
    &[Move, Also(Is(lands_with_mark), &[NotInAir]), When(GoesBack, &[Next, ShowBy(0x25)]), Step],
    &[When(Marked, &[Step]), Next, Fly, Wait(5), Call(forget_hit), LaunchPairsBy(0x5_C2E0), Step],
    &[
        Move,
        When(Is(hits_with_mark), BOUNCE_10),
        Call(forget_hit),
        Also(HasWaited, &[Next, LaunchPairsBy(0x5_C356)]),
        Step,
    ],
    &[
        When(Is(hits_with_mark), BOUNCE_10),
        Call(forget_hit),
        Also(GoesBack, &[StopAcross]),
        Also(Falling, &[Next, ClearMark, SpeedAcross([0x8000, 0]), ShowBy(6)]),
        Move,
        Step,
    ],
    &[Also(NoMark, &[Step]), Move, When(Is(is_down), &[Next, LandQuietly, ShowBy(0x4A)])],
    &[When(Over, &[Stand]), Step],
];
const BOUNCE_10: &[Do] = &[Part(0x10), All(BOUNCE)];
fn stay_safe(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let first = if player.character.index == CAMMY { 5 } else { 4 };
    player.follow_one(scene, Safe([first, 0xA, 0x21]))
}
fn lands_with_mark(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_in_air && player.animation.frame.mark != 0
}
fn hits_with_mark(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark != 0 && (player.has_hit || player.was_guarded)
}

pub(super) const ANSWER: Script = &[
    &[When(Over, &[Next, NotLow, Show(1)]), Also(Marked, &[ClearMark, Shine]), Step],
    &[When(Over, &[Stand]), Step],
];

/// She jumps straight up with her feet.
pub(super) const SUPER_SPIKE: Script = &[
    &[Next, Low, SafeFromHolds(2), Spend, Threaten, ShowByLevel(0x36)],
    &[Step, When(LowMark, &[]), Next, Freeze],
    &[Step, When(HighMark, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([4, 8, 0xC])],
    &[Step, When(NoMark, &[]), Next, Fly, Call(rise_more)],
    &[
        MoveStraight,
        When(Is(is_highest), &[Next, Pull(-0x800), Call(stop_hitting), Step]),
        Also(Is(has_pressed), &[Hurry]),
        Call(turn_faster_alone),
        Step,
    ],
    &[
        MoveStraight,
        When(Falling, &[Next, Pull(-0x5800), ShowByLevel(0x37)]),
        When(Is(is_odd), &[]),
        Step,
    ],
    &[
        MoveStraight,
        When(Is(is_down), &[Next, Call(lose_fraction), LandAsIs, StopAttack, Call(show_landing)]),
        Step,
    ],
    END,
];
fn show_landing(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let show = if player.character.index == CAMMY { 0x63 } else { 0x75 };
    player.follow_one(scene, ShowBy(show))
}
fn rise_more(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let speed = [7 << 16, 8 << 16, 9 << 16][usize::from(player.last_strength / 2).min(2)];
    [player.motion.y, player.motion.more_y] = [speed, -0x5800];
    Ok(false)
}
fn is_highest(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y >> 16 == 0
}
fn stop_hitting(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.misses = 1;
    player.doing.more[COUNT] = 0;
    Ok(false)
}
fn has_pressed(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.pressed & 0x770F != 0
}
fn turn_faster_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.dares(scene, 0x5_DCB4)? { player.follow_one(scene, Hurry) } else { Ok(false) }
}
fn is_odd(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] ^= 1;
    player.doing.more[COUNT] != 0
}
fn lose_fraction(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x &= !0xFFFF;
    Ok(false)
}

/// She comes down from a jump with one foot ahead, and bounces off the other one if they guard.
pub(super) const DIVE: Script = &[
    &[Next, Fly, Bind, Call(forget_hit), LaunchPairsBy(0x5_C6B6), Gain(6), ShowBy(0x29)],
    &[Step, When(Marked, &[]), Next],
    &[
        When(Is(was_guarded), &[Also(Is(is_down), &[LowerTo(0)]), Part(6), All(BOUNCE_BACK)]),
        When(Flies, &[Step]),
        Part(8),
        LandQuietly,
        Unbind,
        Show(0x2C),
    ],
    &[Move, When(Is(is_down), &[Part(8), LandQuietly, Unbind, Show(0x2C)]), Step],
    CROUCH,
];

/// She waits for a blow to answer to it. Somebody who hits her sends her to the fourth part.
const REVENGE: Script = &[
    &[Next, Bind, Call(wait_for_blow), ShowByLevel(0x5C)],
    &[When(HasWaited, &[Next, Call(wait_to_end), Show(0x62)]), Step],
    &[When(HasWaited, &[SaveOther, Stand]), AllowBlows, Step],
    &[Call(answer_blow)],
    &[Step, Also(Marked, &[ClearMark, ACROSS]), When(Playing, &[]), Stand],
    &[When(Marked, &[Step]), Next, Fly, Step],
    &[
        When(Is(has_touched), &[Part(0xE), All(BOUNCE)]),
        Move,
        Also(Falling, &[StopAcross]),
        When(Falling, &[Next, SpeedAcross([0x8000, 0]), Show(6)]),
        Step,
    ],
    &[Move, When(Is(is_down), &[Next, Land, StopAttack, Unbind, Show(0xC)]), Step],
    RECOVER,
];
fn wait_for_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    // The original makes a mistake with who is attacking.
    if scene.program.fixes() {
        player.is_attacking = false;
    } else {
        scene.other.is_attacking &= player.is_of_three;
    }
    player.hold.count = [0x20, 0x28, 0x30][usize::from(player.last_strength / 2).min(2)] + 1;
    Ok(false)
}
fn wait_to_end(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = [0x30, 0x34, 0x38][usize::from(player.last_strength / 2).min(2)] + 1;
    Ok(false)
}
fn answer_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const STOP: u8 = 0xE;
    const IN_AIR: u8 = 7;
    player.stop = STOP;
    scene.other.stop = STOP + if scene.other.is_in_air { IN_AIR } else { 0 };
    let part = if player.last_strength == 0 { 0xA } else { 8 };
    player.follow_one(scene, Part(part))?;
    player.follow(
        scene,
        &[NotLow, Call(forget_hit), Bind, Attack, LaunchPairsBy(0x5_D3A0), ShowByLevel(0x5D)],
    )
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => PROVOKE,
        4 => SPIKE,
        6 => DRILL,
        8 => KNUCKLE,
        0xA => COMBINATION,
        0xC => SUPER_DRILL,
        0xE => ANSWER,
        0x10 => SUPER_SPIKE,
        0x12 => DIVE,
        0x14 => super::cammy_dives::DIVES,
        0x18 => REVENGE,
        _ => return None,
    })
}
