//! *Rose*.

use super::{
    super::{
        Player, effects,
        glow::glows,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, REFLECT, SPARK},
    },
    CROUCH,
};
use crate::DataError;

const THROW: Script = &[
    &[Next, Bind, Gain(4), ShowBy(0xD)],
    &[Also(Marked, &[Next, ClearMark, Call(throw_usual), Call(wait_to_be_free)]), Step],
    &[
        When(Over, &[Stand]),
        When(IsWaiting, &[Also(HasWaited, &[Unbind, AllowBlows]), Step]),
        AllowBlows,
        Step,
    ],
];
const SUPER_SPARK: Cast =
    Cast { class: Class::Strong, hits: [2; 3], damage: [0xA, 0xA, 0x14], ..Cast::new(SPARK, 0, 0) };
/// It is stronger for each projectile that she has taken before.
fn throw_usual(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const WEAKEST: u8 = 9;
    let damage = [WEAKEST + player.charge; 3];
    scene.shots.add(player, &Cast { damage, ..Cast::new(SPARK, 0, 0) });
    player.charge = 0;
    Ok(false)
}
fn wait_to_be_free(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = [0xD, 0x11, 0x15][usize::from(player.last_strength / 2)];
    Ok(false)
}
fn forget_charge(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.charge = 0;
    Ok(false)
}

/// With her scarf she takes projectiles, or sends them back.
const STOP_SHOTS: Script = &[
    &[Next, Bind, Gain(4), ShowBy(4)],
    &[Step, When(NoMark, &[]), Next, Cast(&TAKE)],
    &[When(Over, &[Stand]), Also(Is(is_late), &[Unbind, AllowBlows]), Step],
];
const TAKE: Cast = Cast { class: Class::Returns, ..Cast::new(REFLECT, 0, 0) };
fn is_late(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & 1 != 0
}

// She jumps, holds the other one in the air and throws them. What all the moves like this have in common.
const FLIES: &[Do] = &[Also(GoesBack, &[StopAcross]), Move, Call(sparkle)];
const MISSES: &[Do] = &[StopAcross, Show(0xB)];
/// Slowly up, without a whole row in a step, or down.
fn is_at_top(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y >> 16 == 0
}
const TAKEN: Part = &[Call(sparkle), When(HasWaited, &[Halve, Next, Step])];
const TURNS: Part =
    &[All(FLIES), When(Over, &[Next, Show(0xA)]), When(Falling, &[Next, Show(0xA)]), Step];
const THROW_THEM: &[Do] = &[Speed([2 << 16, 4 << 16, 0, -0x4000])];
const GOES_AWAY: Part = &[Call(shake_once), Move, When(Falling, &[Next, Turn, Show(0xB)])];

/// The picture will shake when who she has thrown comes to the floor (`$1E6`).
const WILL_SHAKE: usize = 2;
fn will_shake(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WILL_SHAKE] = 1;
    Ok(false)
}
fn shake_once(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[WILL_SHAKE] == 0 || scene.other.is_in_air {
        return Ok(false);
    }
    player.doing.more[WILL_SHAKE] = 0;
    player.follow_one(scene, Shake(0x18))
}

const HOLD_IN_AIR: Script = &[
    &[Next, Bind, Fly, Gain(5), Show(7)],
    &[When(Playing, &[Step]), Next, LaunchAllBy(0x4_5808), Show(8)],
    &[
        All(FLIES),
        When(Falling, &[Part(0xE), All(MISSES)]),
        When(Is(is_at_top), &[Step]),
        When(Marked, &[Step]),
        GrabInAir(0x37, &[Next, Call(will_shake), Wait(5), Gain(7), Show(9)]),
        Step,
    ],
    TAKEN,
    TURNS,
    &[All(FLIES), When(NoMark, &[Step]), Next, ClearMark, ThrowWith(0x37), All(THROW_THEM)],
    &[Call(shake_once), Move, When(Falling, &[Next, Turn, Show(0xB)]), Step],
    &[Call(shake_once), When(Sinks, &[Next, Land, Unbind, AllowBlows, Show(0xC)]), Step],
    &[When(Over, &[Crouch]), Unbind, AllowBlows, Step],
];

/// After guarding, she goes through the other one, unless it was a projectile.
const GO_THROUGH: Script = &[
    &[Next, NotLow, Shine, Show(0x17)],
    &[
        Step,
        When(NoMark, &[]),
        When(Is(was_shot), LETS_GO),
        Next,
        Wait(9),
        ClearMark,
        Speed([0x9_8000, 0, 0, 0]),
    ],
    &[
        When(HasWaited, LETS_GO),
        Call(stop_other),
        GrabAs(
            Reach::Anywhere,
            0x3A,
            &[Next, Fly, Speed([2 << 16, 6 << 16, 0, -0x6000]), Show(0x18)],
        ),
        Move,
    ],
    &[
        Call(shine_other),
        Move,
        When(NoMark, &[Step]),
        Next,
        Throw(0x3A),
        Call(jump_away),
        Show(0xB),
    ],
    &[Call(shine_other), When(Sinks, &[Next, LandQuietly, Call(land_somehow)])],
    &[When(Playing, &[Step]), GlowOther(0), StopAttack, Stand],
    &[When(Over, &[StopAttack, Stand]), Step],
];
const LETS_GO: &[Do] = &[Part(0xC), Call(free_other), Show(0x19)];
/// Two steps yes and two no (`0x45C28`).
fn shine_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let shines = scene.asked.view.pictures & 2 != 0;
    scene.other.glow.kind = if shines { glows::GUARDS_WELL } else { glows::NONE };
    Ok(false)
}
fn was_shot(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.harm.is_by_shot
}
fn stop_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.stop = 8;
    Ok(false)
}
fn free_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.stop = 0;
    Ok(false)
}
fn jump_away(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.y += 0x3_C000;
    player.motion.x *= 2;
    scene.other.y = super::FLOOR | scene.other.y & 0xFFFF;
    free_other(player, scene)
}
fn land_somehow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let show = 0x1B - (scene.random.roll() & 1);
    player.follow_one(scene, Show(show))
}
/// For a while two doubles do what she does, some steps after her (`0x465F4`).
const CALL_DOUBLES: Script = &[
    &[Next, Spend, Threaten, Call(add_doubles), Show(0x24)],
    &[Step, When(NoMark, &[Next, Unfreeze, Stand]), All(FREEZE_ONCE)],
];
fn add_doubles(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.shots.add_doubles(player);
    Ok(false)
}

const LOW_AFTER_GUARD: Script = &[&[Next, NotLow, Shine, Show(0x1C)], CROUCH];

const PROVOKE: Script = &[
    &[Next, NotLow, Bind, Taunt, Call(say_one), Show(0x16)],
    &[When(Playing, &[Step]), Unbind, Stand],
];
/// One of two, as it happens to be.
fn say_one(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let voice = if scene.asked.view.pictures & 1 == 0 { 0x13 } else { 0x1C };
    player.follow_one(scene, Voice(voice))?;
    Ok(false)
}

const SLIDE_AWAY: Script = &[
    &[Next, Bind, Gain(6), Call(start_to_slide), ShowBy(0x10)],
    &[
        Call(count_step),
        Step,
        Call(sparkle_behind),
        Also(HighMark, &[Next]),
        When(NoMark, &[]),
        Call(go_by_mark),
    ],
    &[
        Call(count_step),
        When(Is(is_too_late), &[Next, ShowBy(0x13)]),
        Move,
        Also(Is(has_nearly_stopped), &[StopAcross]),
        Also(Marked, &[Unbind, AllowBlows]),
        Also(NoMark, &[Call(sparkle_behind)]),
        Step,
    ],
    &[When(Playing, &[Step]), LandQuietlyWhole, Stand],
];
fn sparkle(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    sparkle_from(player, scene, effects::From::Body)
}
fn sparkle_behind(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    sparkle_from(player, scene, effects::From::Behind)
}
fn sparkle_from(
    player: &mut Player,
    scene: &mut Scene<'_>,
    from: effects::From,
) -> Result<bool, DataError> {
    let sparks = effects::sparks(player, from, scene.asked.view.pictures);
    player.made.extend(sparks);
    Ok(false)
}
fn start_to_slide(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = usize::from(player.last_strength / 2);
    let (x, slows, steps) =
        [(2 << 16, -0x2000, 0x1E), (3 << 16, -0x3000, 0x28), (5 << 16, -0x5000, 0x32)][index];
    player.follow(scene, &[Speed([0; 4])])?;
    player.follow_one(scene, SpeedAcross([x, slows]))?;
    player.hold.count = steps;
    Ok(false)
}
fn has_nearly_stopped(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.x >> 16 == 0
}
fn count_step(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.hold.count.wrapping_sub(1);
    Ok(false)
}
fn is_too_late(player: &mut Player, _: &mut Scene<'_>) -> bool {
    (player.hold.count as i8) < 0
}
/// The rest of the mark is how far she goes.
fn go_by_mark(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let columns = player.animation.frame.mark & 0x7F;
    player.follow(scene, &[ClearMark])?;
    player.follow_one(scene, Dash(columns.into()))
}

/// Everything stops while the frame has a mark, which is seen only once.
const FREEZE_ONCE: &[Do] = &[When(Mark(2), &[]), Call(set_mark), Freeze];
fn set_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.frame.mark = 2;
    Ok(false)
}
const START: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];
/// Only the first step of a move.
const HAS_STARTED: usize = 0;
/// She has already hit the other one, without a guard.
const HAS_TOUCHED: usize = 1;
fn is_starting(player: &mut Player, _: &mut Scene<'_>) -> bool {
    core::mem::replace(&mut player.doing.more[HAS_STARTED], 1) == 0
}

/// The same hold after some blows, which are more for each level.
const SUPER_HOLD: Script = &[
    &[
        When(Is(is_starting), &[Spend, Threaten, Call(forget_hit), ShowBy(0x20)]),
        When(
            IsStrength(0),
            &[
                Step,
                When(
                    NoMark,
                    &[
                        Next,
                        Fly,
                        All(START),
                        Safe([4; 3]),
                        Speed([8 << 16, 8 << 16, -0x8000, -0x6000]),
                        Show(0x23),
                    ],
                ),
                All(FREEZE_ONCE),
            ],
        ),
        When(
            IsStrength(2),
            &[Step, When(NoMark, &[Next, All(START), Safe([8; 3])]), All(FREEZE_ONCE)],
        ),
        Next,
        Speed([4 << 16, 0, 0xA000, 0]),
        All(STAND_STILL),
    ],
    &[
        When(IsStrength(0), &[Next, All(FLIES), Step]),
        When(
            IsStrength(2),
            &[
                Also(Is(touches), &[Call(remember_touch)]),
                When(Playing, &[Step]),
                Next,
                Fly,
                Speed([0xC_0000, 0x8_8000, -0x8000, -0x6000]),
                Call(go_to_other),
                Show(0x23),
            ],
        ),
        All(STAND_STILL),
    ],
    &[
        When(
            IsStrength(0),
            &[
                All(FLIES),
                When(Falling, &[Part(0xE), All(MISSES)]),
                When(Is(cannot_hold), &[Step]),
                GrabAs(Reach::SurelyInAir, 0x3B, HOLDS),
                Step,
            ],
        ),
        When(
            IsStrength(2),
            &[
                All(FLIES),
                When(Falling, &[Part(0xE), All(MISSES)]),
                When(Is(cannot_catch), &[Step]),
                When(Is(has_touched), &[GrabAs(Reach::EverInAir, 0x3C, HOLDS), Step]),
                When(Is(cannot_reach), &[Step]),
                GrabInAir(0x3C, HOLDS),
                Step,
            ],
        ),
        Move,
        Step,
        Also(
            Marked,
            &[Next, When(Is(misses), &[StopAcross]), Call(remember_touch), Call(forget_hit)],
        ),
        Also(Is(is_beside), &[StopAcross]),
    ],
    &[
        When(
            IsStrength(4),
            &[
                Move,
                When(
                    Over,
                    &[
                        Next,
                        Fly,
                        Speed([0xE_0000, 9 << 16, -0x8000, -0x6000]),
                        Call(go_to_other),
                        Show(0x23),
                    ],
                ),
                Also(Is(touches), &[Call(remember_touch), Call(forget_hit)]),
                Also(Is(is_beside), &[StopAcross]),
                Step,
            ],
        ),
        All(TAKEN),
    ],
    &[
        When(
            IsStrength(4),
            &[
                All(FLIES),
                When(Falling, &[Part(0x12), All(MISSES)]),
                When(Is(cannot_catch), &[Step]),
                When(Is(has_touched), &[GrabAs(Reach::EverInAir, 0x3D, HOLDS), Step]),
                When(Is(cannot_reach), &[Step]),
                GrabInAir(0x3D, HOLDS),
                Step,
            ],
        ),
        All(TURNS),
    ],
    &[When(IsStrength(4), TAKEN), All(LET_GO)],
    &[When(IsStrength(4), TURNS), All(GOES_AWAY)],
    &[When(IsStrength(4), LET_GO), All(COME_DOWN)],
    &[When(IsStrength(4), GOES_AWAY), All(LAST)],
    COME_DOWN,
    LAST,
];
const HOLDS: &[Do] = &[Next, Call(will_shake), Wait(5), Call(keep_going), Show(9)];
const LET_GO: Part =
    &[All(FLIES), When(NoMark, &[Step]), Next, ClearMark, ThrowWith(0x3B), All(THROW_THEM)];
const COME_DOWN: Part = &[Call(shake_once), When(Sinks, &[Next, Land, Show(0xC)]), Step];
const LAST: Part = &[When(Playing, &[Step]), StopAttack, Crouch];
const STAND_STILL: &[Do] =
    &[Step, When(NoMark, &[Next, All(START), Safe([0xC; 3])]), All(FREEZE_ONCE)];
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
fn touches(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit && !player.was_guarded
}
fn misses(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    !touches(player, scene)
}
fn remember_touch(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_TOUCHED] = 1;
    Ok(false)
}
fn has_touched(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_TOUCHED] != 0
}
/// After touching them, she goes to where they are.
fn go_to_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if has_touched(player, scene) {
        player.motion.x = i32::from((scene.other.column() - player.column()) >> 4) << 16;
        player.motion.more_x = 0;
    }
    Ok(false)
}
fn is_beside(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    const NEAR: u16 = 0x24;
    (scene.other.column() - player.column()).unsigned_abs() <= NEAR
}
fn cannot_catch(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    is_at_top(player, scene) || !scene.other.is_in_air
}
fn cannot_hold(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    cannot_catch(player, scene) || scene.other.stun.is_dizzy
}
/// Her frame has nothing to touch.
fn cannot_reach(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.boxes == 0
}
fn keep_going(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = if player.motion.x >> 16 >= 0 { 8 << 16 } else { -8 << 16 };
    Ok(false)
}

const SUPER_THROW: Script = &[
    &[
        When(Is(is_starting), &[Call(forget_hit), Spend, Threaten, ShowBy(0x1D)]),
        When(
            IsStrength(0),
            &[
                Step,
                When(NoMark, &[Next, All(START), Safe([4; 3]), Cast(&SUPER_SPARK)]),
                All(FREEZE_ONCE),
            ],
        ),
        When(IsStrength(2), &[Next, Speed([3 << 16, 0, 0x2000, 0]), All(STEP_AHEAD)]),
        Step,
        When(HighMark, &[Next, All(START), Safe([0xE; 3]), Call(take_strongly)]),
        All(FREEZE_ONCE),
    ],
    &[
        When(IsStrength(0), AFTER_SPARK),
        When(IsStrength(2), STEP_AHEAD),
        Also(Is(hits), &[Call(forget_hit), Call(stop_a_bit)]),
        Also(Is(has_low_mark), &[Next, ClearMark]),
        Step,
    ],
    &[
        When(IsStrength(2), &[Move, Also(Marked, &[Next, ClearMark]), Step]),
        Also(Is(has_low_mark), &[Next, Cast(&SUPER_SPARK)]),
        Step,
    ],
    &[
        When(IsStrength(2), &[Move, Also(Marked, &[Next, Cast(&SUPER_SPARK)]), Step]),
        All(AFTER_SPARK),
    ],
    AFTER_SPARK,
];
/// It sends them back as the medium one does.
fn take_strongly(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const MEDIUM: u8 = 2;
    let strength = core::mem::replace(&mut player.last_strength, MEDIUM);
    let cast = Cast { class: Class::ReturnsStrong, ..Cast::new(REFLECT, 0, 0) };
    scene.shots.add(player, &cast);
    player.made.push(effects::leaves_her(player));
    player.last_strength = strength;
    Ok(false)
}
const STEP_AHEAD: &[Do] =
    &[Step, When(NoMark, &[Next, ClearMark, All(START), Safe([8; 3])]), All(FREEZE_ONCE)];
const AFTER_SPARK: Part = &[When(Playing, &[Step]), Call(forget_charge), Stand];
fn hits(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit
}
fn stop_a_bit(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.stop = 4;
    Ok(false)
}
fn has_low_mark(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & 0xF != 0
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => THROW,
        2 => STOP_SHOTS,
        4 => HOLD_IN_AIR,
        6 => GO_THROUGH,
        8 => SUPER_HOLD,
        0xA => SUPER_THROW,
        0xC => CALL_DOUBLES,
        0xE => PROVOKE,
        0x10 => LOW_AFTER_GUARD,
        0x14 => SLIDE_AWAY,
        _ => return None,
    })
}
