//! *R. Mika*.

use super::{
    super::{
        Action, FLOOR, Player, View,
        hold::{Link, Reach},
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
    },
    CROUCH, FINISH, forget_hit, has_hit, is_at_edge, touches,
};
use crate::{
    DataError,
    alpha::character::{List, word},
};

/// The numbers of the moves that go on in another one.
const RUN_ID: u8 = 8;
const ROPES_ID: u8 = 0x10;
const LIFT_ID: u8 = 0x12;
const CLIMB_ID: u8 = 0x16;

/// Numbers that are only hers, in [`super::super::player::Doing::more`]: how long she can still run, whether she has
/// pressed a kick, and how much she has shaken the other one, or hurt them.
const TIME: usize = 0;
const HAS_KICKED: usize = 1;
const SHAKEN: usize = 2;

/// Another move, from one of its parts.
fn turn_into(player: &mut Player, id: u8, to: u8) {
    if let Action::Special { special, part } = &mut player.action {
        special.id = id;
        *part = to;
    }
}
/// What her blow takes for each strength.
fn damage<const A: u8, const B: u8, const C: u8>(
    player: &mut Player,
    _: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.doing.damage = [A, B, C][level(player)];
    Ok(false)
}
fn resist<const A: i16, const B: i16, const C: i16>(
    player: &mut Player,
    _: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.hold.left = [A, B, C][level(player)];
    Ok(false)
}
fn level(player: &Player) -> usize {
    usize::from(player.last_strength / 2).min(2)
}
fn is_over(player: &Player, scene: &Scene<'_>) -> bool {
    player.is_beaten() || scene.other.is_beaten()
}
/// Whether the held one gets free in this step.
fn gets_free(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if is_over(player, scene) {
        player.hold.left = 0;
        return Ok(true);
    }
    scene.other.resist(scene.program, scene.random, &mut player.hold.left)
}
fn has_low_mark(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark as i8 > 0
}

/// On the floor, although the other one still goes through her.
const TOUCH_DOWN: &[Do] = &[LowerTo(0), NotInAir];
/// While she holds the other one: her frame says who goes to where the other one is.
const HOLDS_ON: &[Do] = &[Put(Place::ByStride), Step];
const WAITS_FOR_MARK: Do = When(NoMark, HOLDS_ON);
const FLIES_HOLDING: Do = When(Flies, HOLDS_ON);
/// She runs back with them, until she jumps.
const RUNS_BACK: Part = &[WAITS_FOR_MARK, Next, ClearMark, SpeedAcross([-4 << 16, 0]), Step];

/// With style V active she sends the other one back from an edge.
fn bounce_if_active(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.is_bouncing |= player.shadows.is_some();
    Ok(false)
}
/// She jumps twice with her hips ahead.
const PEACH: Script = &[
    &[
        Next,
        Bind,
        Attack,
        Call(bounce_if_active),
        GainBy(5),
        Speed([0, 0, 0, -0x8000]),
        LaunchBy(0x6_28DC),
        ShowBy(0xD),
    ],
    &[
        When(Marked, &[Step]),
        Fly,
        When(Flies, &[Step]),
        Next,
        NotInAir,
        SayLand,
        LaunchBy(0x6_294A),
        ShowBy(0x10),
    ],
    &[When(Marked, &[Step]), Fly, When(Flies, &[Step]), Next, Land, Unbind, ShowBy(0x13)],
    CROUCHES_FREELY,
];
const CROUCHES_FREELY: Part = &[When(Over, &[Crouch]), AllowBlows, Step];

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x1F)], FINISH];

/// After guarding. With style V she slides with a kick.
const ANSWER: Script = &[
    &[
        When(Playing, &[Also(Marked, &[ClearMark, Shine]), Step]),
        When(
            IsStyle(crate::alpha::character::Style::V),
            &[Part(4), SpeedAcross([9 << 16, -0x8000]), Show(0x4A)],
        ),
        Next,
        Show(0x49),
    ],
    FINISH,
    &[When(Marked, &[Step]), When(Is(still_slides), &[Step]), Next],
    CROUCH,
];
fn still_slides(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.x = player.x.wrapping_add(player.motion.x);
    player.motion.x = player.motion.x.wrapping_add(player.motion.more_x);
    player.motion.x == 0 || (player.motion.x > 0) == player.looks_right
}

/// She runs into the other one with her hips, from the air.
const KICK_JUMP: Script = &[
    &[
        Next,
        Bind,
        Attack,
        Call(bounce_if_active),
        GainBy(5),
        Speed([0, 0, 0, -0x8000]),
        LaunchBy(0x6_3B06),
        ShowBy(0x30),
    ],
    &[
        When(Marked, &[Step]),
        Fly,
        When(Flies, &[Step]),
        Next,
        Land,
        Unbind,
        ShowBy(0x33),
        Call(land_slowly),
    ],
    CROUCHES_FREELY,
];
/// It takes longer with more strength.
fn land_slowly(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let steps = &mut player.animation.steps;
    *steps = steps.wrapping_add(player.last_strength / 2).wrapping_sub(1);
    Ok(false)
}

/// In the air she holds them and comes down on them.
const AIR_HOLD: Script = &[
    &[Gain(3), Bind, GrabInAir(0x2A, &[Part(4), Show(0x2A), Put(Place::Holder)]), Next, Show(0x2C)],
    &[When(Flies, &[Step]), Stand],
    &[Also(HasStride, &[Next, Speed([0, -1 << 16, 0, -0x8000])]), Step],
    &[When(Flies, &[]), Next, LandQuietly, Step],
    &[
        When(Over, &[Stand]),
        WAITS_FOR_MARK,
        When(LowMark, &[ClearMark, Throw(0x2A), Step]),
        ClearMark,
        Shake(0x1E),
        Hurt(0x34),
        All(HOLDS_ON),
    ],
];

/// She jumps on their shoulders.
const SHOULDER_HOLD: Script = &[
    &[
        Part(0x10),
        Bind,
        Attack,
        Gain(1),
        Speed([0, 0x3_8000, 0, -0x8000]),
        GoBy(0x6_3BF8),
        Show(0x36),
    ],
    &[
        Also(Is(is_in_air), &[When(Flies, &[When(LowMark, &[Step])]), Lower, NotInAir]),
        When(Is(has_no_low_mark), &[Step]),
        ClearMark,
        GrabAs(Reach::Floor, 0x38, &[Part(8), Step, Put(Place::Holder)]),
        Next,
        Fly,
        Speed([0, 5 << 16, 0, -0x6000]),
        GoBy(0x6_3BF8),
        Step,
    ],
    &[When(Flies, &[Step]), Next, LandQuietly, Show(0x37)],
    FINISH,
    &[
        When(Playing, HOLDS_ON),
        Next,
        LandQuietlyAsIs,
        Dash(0x30),
        Shake(0x1E),
        Light(0x37),
        Show(0x38),
    ],
    &[WAITS_FOR_MARK, Next, Call(turn_longer)],
    &[
        When(HighMark, &[Next, Call(go_back), LowerTo(0), ThrowWith(0x51)]),
        Also(NoMark, &[GoAcross]),
        Also(Mark(1), &[Call(second_mark), Shake(0x1E), Light(0x37)]),
        Step,
    ],
    &[When(Over, &[Crouch]), When(Marked, &[Step]), GoAcross, Step],
    &[When(Marked, &[Step]), Part(2), Fly, Step],
];
fn is_in_air(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_in_air
}
fn has_no_low_mark(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    !has_low_mark(player, scene)
}
fn turn_longer(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let steps = &mut player.animation.steps;
    *steps = steps.wrapping_add(player.last_strength).wrapping_sub(4);
    Ok(false)
}
/// She looks to the other side, with the same speed.
fn go_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = -player.motion.x;
    player.motion.more_x = -player.motion.more_x;
    Ok(false)
}
fn second_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.frame.mark = 2;
    Ok(false)
}

/// She squeezes them, runs with them and falls on their head.
const HEADLOCK: Script = &[
    &[Next, Bind, Gain(3), Show(0)],
    &[
        When(Playing, &[Step]),
        GrabAs(
            Reach::Floor,
            0x29,
            &[Part(6), Call(resist::<0x6E, 0x90, 0xB2>), Show(0x18), Put(Place::Holder)],
        ),
        Next,
        Show(1),
    ],
    FINISH,
    &[Call(squeeze), Next, Show(0x19)],
    RUNS_BACK,
    &[GoAcross, WAITS_FOR_MARK, Next, ClearMark, Fly, LaunchBy(0x6_43E6), Call(jump_back), Step],
    &[FLIES_HOLDING, Next, LandQuietly, Shake(0x2D), Hurt(0x5B), Show(0x1A)],
    &[When(Over, &[Crouch]), WAITS_FOR_MARK, ClearMark, Throw(0x29), Step],
];
fn squeeze(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.press(scene.program, scene.random)?;
    if player.animation.frame.mark != 0 {
        player.follow(scene, &[ClearMark, Hurt(0x59)])?;
    }
    if gets_free(player, scene)? {
        return Ok(false);
    }
    player.follow(scene, HOLDS_ON)?;
    Ok(true)
}
fn jump_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.steps = [0xE, 0x10, 0x12][level(player)];
    player.motion.x = -player.motion.x;
    player.motion.more_y = -0x8000;
    Ok(false)
}

const START: &[Do] = &[Next, Spend, Threaten];
const FREEZE: Part = &[When(NoMark, &[Step]), Next, Freeze, Step];
const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// Many blows with her hips, and a jump at the end.
const SUPER_PEACH: Script = &[
    &[All(START), ShowBy(0x39)],
    FREEZE,
    &[Step, When(Marked, &[]), Next, All(GO), Safe([0xB, 0x13, 0x1F])],
    &[When(Over, &[Next, ShowBy(0x3C)]), Step, Call(dash_by_stride)],
    &[
        When(HighMark, &[Next, Fly, Speed([0, 0, 0, -0x8000]), LaunchBy(0x6_3F14)]),
        When(Marked, &[Step]),
        Dash(3),
        Step,
    ],
    &[When(Flies, &[Step]), Next, LandQuietly, Show(0x3F)],
    CROUCH,
];
fn dash_by_stride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const COLUMNS: [i16; 8] = [0, 0, 0, 0x14, 0, 0xA, 0, 4];
    let which = player.animation.frame.stride as usize & 7;
    if which != 0 {
        player.animation.frame.stride = 0;
        player.dash(COLUMNS[which]);
    }
    Ok(false)
}

/// She squeezes them many times. If they do not get free soon, something else happens for each strength.
const SUPER_HOLD: Script = &[
    &[All(START), Show(0x40)],
    FREEZE,
    &[
        Put(Place::Nothing),
        Step,
        When(Marked, &[]),
        Next,
        Unfreeze,
        GrabAs(Reach::Floor, 0x54, &[Part(8), Call(start_to_squeeze), Show(0x41)]),
    ],
    FINISH,
    &[Step, Call(squeeze_many), Next, Show(0x42)],
    &[WAITS_FOR_MARK, Part(6), Light(0x56), Throw(0x54)],
    &[
        Step,
        When(NoMark, &[]),
        Next,
        Light(0x56),
        Put(Place::Nothing),
        Call(leave_them),
        ShowOther(3),
    ],
    &[Put(Place::Nothing), Also(Marked, &[ClearMark, Call(make_dizzy)]), Call(wait_dizzy)],
    RUNS_BACK,
    &[
        GoAcross,
        WAITS_FOR_MARK,
        Next,
        ClearMark,
        Fly,
        Speed([-5 << 16, 0xA_8000, 0, -0x8000]),
        Call(jump_for_long),
        Step,
    ],
    &[FLIES_HOLDING, Next, LandQuietly, Shake(0x1E), Light(0x37), Show(0x46)],
    &[When(Over, &[Crouch]), WAITS_FOR_MARK, ClearMark, Throw(0x57), Step],
    &[WAITS_FOR_MARK, Part(6), Throw(0x58), Step],
];
fn start_to_squeeze(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[SHAKEN] = 0;
    resist::<0x6E, 0x84, 0x9A>(player, scene)
}
fn squeeze_many(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How many times it has to hurt them.
    const ENOUGH: i16 = 3;
    player.press(scene.program, scene.random)?;
    if player.animation.frame.mark != 0 {
        player.doing.more[SHAKEN] += 1;
        player.follow(scene, &[ClearMark, Hurt(0x55)])?;
    }
    if !gets_free(player, scene)? {
        return Ok(true);
    }
    if player.doing.more[SHAKEN] > ENOUGH + level(player) as i16 {
        player.follow(scene, &[Part(0xC), Show(0x43)])?;
        return Ok(true);
    }
    Ok(false)
}
/// They are in front of her.
fn leave_them(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const COLUMNS: i32 = 0x60 << 16;
    let other = &mut *scene.other;
    other.y = player.y & !0xFFFF | other.y & 0xFFFF;
    other.x = (player.x & !0xFFFF | other.x & 0xFFFF) + player.ahead(COLUMNS);
    Ok(false)
}
fn make_dizzy(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SOUND: u16 = 0x240;
    scene.other.stun.is_dizzy = true;
    scene.other.say(SOUND);
    Ok(false)
}
fn wait_dizzy(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const DIZZY: u8 = 0x1A;
    const HOLD: Do = Put(Place::Holder);
    if !player.animation.is_over() {
        player.follow_one(scene, StepOther)?;
        if scene.other.animation.is_over() {
            player.follow_one(scene, ShowOther(DIZZY))?;
        }
        return player.follow_one(scene, Step);
    }
    scene.other.stun.is_dizzy = false;
    match player.last_strength {
        0 => player.follow(
            scene,
            &[Part(0x10), Show(0x45), HOLD, PutNow, LowerTo(0), Put(Place::Nothing)],
        ),
        2 => player.follow(scene, &[Part(0x18), Show(0x44), HOLD]),
        _ => {
            turn_into(player, CLIMB_ID, 0);
            player.harm.holds_view = true;
            [player.harm.leaves_view, scene.other.harm.leaves_view] = [true; 2];
            player.follow(scene, &[Show(0x18), HOLD])
        }
    }
}
fn jump_for_long(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.steps = 0x16;
    Ok(false)
}

/// With all of the meter, she climbs the ropes with them and falls from there.
const CLIMB: Script = &[
    &[WAITS_FOR_MARK, Next, Show(0x19)],
    RUNS_BACK,
    &[GoAcross, WAITS_FOR_MARK, Next, ClearMark, Fly, Call(jump_to_ropes), Step],
    &[
        When(HasWaited, &[Next, Wait(0x3C), Turn, Call(start_shaking), Show(0x2E)]),
        Sink(2 << 16),
        Also(Falls, &[]),
    ],
    &[Call(shake_on_ropes)],
    &[When(IsWaiting, &[Tick]), Next],
    &[Step, When(NoMark, &[]), Next, Speed([-0x3_C000, 0x7_C000, 0, -0x8000]), Dash(-0x24)],
    &[FLIES_HOLDING, Next, LowerTo(0), Shake(0x2D), Light(0x33), Show(0x2F)],
    &[When(Over, &[Stand]), Also(Marked, &[ClearMark, Throw(0x32)]), Step],
];
fn jump_to_ropes(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The original keeps this from the sign of the number of columns.
    const REST: i32 = 0xFFFF;
    let (columns, rest) = if player.looks_right { (-0x60, REST) } else { (0x1E0, 0) };
    fly_to(player, i32::from(scene.view.column(columns)) << 16 | rest);
    [player.motion.y, player.motion.more_y] = [6 << 16, -0x6000];
    Ok(false)
}
/// She gets there in this many steps.
fn fly_to(player: &mut Player, x: i32) {
    const STEPS: u8 = 0x20;
    player.motion.x = x.wrapping_sub(player.x) >> 5;
    player.motion.more_x = 0;
    player.hold.count = STEPS;
}
fn start_shaking(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[SHAKEN] = 0;
    player.harm.holds_view = true;
    player.doing.rope = Some(Rope::new(true));
    Ok(false)
}
/// She can press the stick to stay longer, and the other one to stay less.
fn shake_on_ropes(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const STICK: u16 = 0xFF;
    player.hold.count -= 1;
    if player.hold.count != 0 {
        player.doing.more[SHAKEN] += i16::from(player.pressed & STICK != 0);
        if scene.other.pressed & STICK == 0 {
            return Ok(true);
        }
        player.hold.count -= 1;
        if player.hold.count != 0 {
            return Ok(true);
        }
    }
    player.hold.count = player.doing.more[SHAKEN] as u8;
    player.follow_one(scene, Next)
}

/// She runs, and what she does then depends on what she presses.
const SUPER_RUN: Script = &[
    &[All(START), SpeedAcross(RUN), GoThrough, Call(run_for), Show(0x20)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Step, When(Marked, &[]), Next, All(GO), Safe([8, 0xC, 0x10])],
    &[Call(run)],
    &[When(Playing, &[Step]), Part(6), Turn, Call(go_back), Show(2)],
    &[Also(HasSlowed, &[StopAcross]), When(Over, &[Stand]), Step],
    RUNS_AGAIN,
    RUNS_AGAIN,
    RUNS_AGAIN,
];
const RUN: [i32; 2] = [6 << 16, -0x8000];
const RUNS_AGAIN: Part = &[When(Playing, &[Step]), Part(6), Call(stop_going_through), Show(2)];
fn stop_going_through(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.goes_through = false;
    Ok(false)
}
fn run_for(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TIME] = [0x5A, 0xB4, 0x12C][level(player)];
    Ok(false)
}
fn take_time(player: &mut Player, steps: i16) {
    let time = &mut player.doing.more[TIME];
    *time = (*time - steps).max(0);
}
fn run(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const TURN_TAKES: i16 = 8;
    const BLOW_TAKES: i16 = 0x1E;
    const BACK: u16 = 1;
    const TURNS: &[Do] = &[Part(8), Show(4)];
    take_time(player, 1);
    if is_over(player, scene) || player.doing.more[TIME] == 0 {
        return player.follow(scene, &[Part(0xA), Show(3)]);
    }
    if is_at_edge(player, scene) {
        take_time(player, TURN_TAKES);
        return player.follow(scene, TURNS);
    }
    let pressed = player.pressed >> 8;
    let blow = if player.is_alone() {
        blow_alone(player, scene.other)
    } else {
        (pressed & 7 != 0).then(|| 0xA + super::super::special::weakest(pressed & 7))
    };
    if let Some(blow) = blow {
        const SLIDES: u8 = 0xE;
        turn_into(player, blow, 0);
        player.goes_through |= blow == SLIDES;
        player.is_attacking = true;
        take_time(player, BLOW_TAKES);
        return Ok(false);
    }
    if pressed & 0x70 != 0 || touches(player, scene) {
        turn_into(player, LIFT_ID, 0);
        take_time(player, BLOW_TAKES);
        return player.follow(scene, &[Fly, Speed([1 << 16, 6 << 16, 0, -0x6000]), Show(5)]);
    }
    player.follow_one(scene, GoAcross)?;
    if player.inputs[0] & BACK != 0 {
        take_time(player, TURN_TAKES);
        return player.follow(scene, TURNS);
    }
    player.follow_one(scene, Step)
}
/// The computer gives one when the other one is near.
fn blow_alone(player: &Player, other: &Player) -> Option<u8> {
    let distance = player.distance as u16;
    if other.is_in_air || distance >= if other.is_low { 0x50 } else { 0x70 } {
        return None;
    }
    Some(match (other.is_low, distance & 1) {
        (true, _) => 0xC,
        (false, 0) => 0xA,
        _ => 0xE,
    })
}
/// She goes on running, as she was.
fn run_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    turn_into(player, RUN_ID, 6);
    player.follow(scene, &[SpeedAcross(RUN), Show(2)])
}

/// The blows while she runs. If they throw the other one up, the ropes come, and she jumps to them.
const RUNNING_BLOW: Script = &[
    &[Next, SpeedAcross([3 << 16, 0]), All(FORGET), Call(damage::<0x14, 0x1A, 0x20>), Show(0x21)],
    &[
        Step,
        Also(Is(has_hit), &[Call(forget_hit), Damage(0), Call(call_ropes)]),
        When(Over, &[Call(after_blow)]),
        When(Marked, &[]),
        GoAcross,
    ],
];
const RUNNING_BLOW_2: Script = &[
    &[Next, SpeedAcross([4 << 16, 0]), All(FORGET), Call(damage::<0x14, 0x1A, 0x20>), Show(0x22)],
    &[
        Step,
        Also(Is(has_hit), &[Call(forget_hit), Call(call_ropes)]),
        When(Over, &[Call(after_blow)]),
        When(Marked, &[]),
        GoAcross,
    ],
];
const RUNNING_BLOW_3: Script = &[
    &[
        Next,
        SpeedAcross([6 << 16, -0x2000]),
        All(FORGET),
        Call(damage::<0x14, 0x1C, 0x24>),
        Show(0x23),
    ],
    &[
        Step,
        Also(Is(has_hit), &[Call(forget_hit), Call(call_ropes)]),
        When(Over, &[Call(after_blow)]),
        Also(HasSlowed, &[StopAcross]),
    ],
];
const FORGET: &[Do] = &[Call(forget_hit), Call(forget_ropes)];
fn forget_ropes(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.rope = None;
    Ok(false)
}
fn call_ropes(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FALLS: u8 = 0xD;
    if scene.other.harm.reaction == FALLS && !scene.other.is_beaten() {
        scene.other.harm.cannot_roll = true;
        if !is_over(player, scene) {
            player.harm.holds_view = true;
            player.doing.rope = Some(Rope::new(false));
        }
    }
    Ok(false)
}
fn after_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let Some(rope) = player.doing.rope else {
        return run_again(player, scene);
    };
    if is_over(player, scene) {
        return player.follow_one(scene, Stand);
    }
    turn_into(player, ROPES_ID, 0);
    player.doing.more[HAS_KICKED] = 0;
    let columns = if rope.is_left { 0x2C } else { 0x154 };
    fly_to(player, i32::from(scene.view.column(columns)) << 16);
    [player.motion.y, player.motion.more_y] = [4 << 16, -0x4000];
    player.looks_right = !rope.is_left;
    player.follow(scene, &[Fly, ShowUsual(0x13)])
}

/// From the ropes, she falls on the other one, or holds them.
const ROPES: Script = &[
    &[
        Also(Falls, &[]),
        Sink(0x2_F000),
        Call(look_for_kick),
        When(HasWaited, &[Next, Call(forget_hit), Call(come_to_rope), Show(0x29)]),
        Step,
    ],
    &[
        When(NoStride, &[Call(look_for_kick), Step, Call(stand_on_rope)]),
        Next,
        Fly,
        Call(leave_rope),
    ],
    &[
        When(
            Falls,
            &[
                All(TOUCH_DOWN),
                When(Is(has_hit), &[Crouch]),
                Part(0x14),
                Fly,
                Call(stop_going_through),
                Call(rebound),
                Show(0x47),
            ],
        ),
        When(Is(has_hit), &[Step]),
        When(Is(has_no_stick), &[Step]),
        When(Is(is_other_lying), &[Step]),
        When(
            Is(has_kicked),
            &[GrabAs(Reach::NotLow, 0x2C, &[Part(6), Show(0xB), Put(Place::Holder)]), Step],
        ),
        GrabAs(Reach::NotLow, 0x2C, &[Part(0xE), Show(0xC), Put(Place::Holder)]),
        Step,
    ],
    &[Put(Place::Holder), Step, When(NoMark, &[]), Next, ClearMark],
    &[
        Lower,
        NotInAir,
        Step,
        Also(HasStride, &[ClearStride, Dash(0x20)]),
        When(NoMark, &[]),
        PutNow,
        Next,
        Light(0x37),
        Call(damage::<0x18, 0x28, 0x38>),
        Throw(0x2C),
        Shake(0x28),
    ],
    FINISH,
    &[Sink(-0x2_F000), When(Falls, &[LandQuietly, Stand]), Step, Also(Marked, &[ClearMark, Turn])],
    &[
        When(NoMark, &[Put(Place::Holder), Step]),
        Next,
        Wait(2),
        Lower,
        NotInAir,
        Shake(0x1E),
        Light(0x37),
        Call(swing),
        Step,
    ],
    &[
        Also(
            Marked,
            &[
                ClearMark,
                Also(
                    HasWaited,
                    &[
                        Next,
                        Wait(0x10),
                        Shake(0x2D),
                        Light(0x37),
                        Call(damage::<0x14, 0x24, 0x34>),
                        Throw(0x2D),
                    ],
                ),
            ],
        ),
        GoAcross,
        Step,
    ],
    &[When(HasWaited, &[Part(0xA), Show(0x1D)])],
    &[When(Marked, &[Step]), When(Flies, &[Step]), Next, LandQuietly, Show(0x48)],
    CROUCH,
];
fn look_for_kick(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let pressed = player.pressed >> 8;
    if pressed != 0 {
        player.doing.more[HAS_KICKED] = (pressed & 0x70 != 0).into();
    }
    Ok(false)
}
fn has_kicked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_KICKED] != 0
}
/// Neither forward nor back.
fn has_no_stick(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.is_alone() && player.inputs[0] & 3 == 0
}
fn is_other_lying(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.harm.is_lying
}
fn come_to_rope(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    be_on_rope(player, 0);
    Ok(false)
}
fn stand_on_rope(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    be_on_rope(player, player.animation.frame.mark);
    Ok(false)
}
fn be_on_rope(player: &mut Player, mark: u8) {
    /// For each mark of the frame.
    const PLACES: [[i32; 2]; 3] = [[-0x2E, 0x5E], [-0x2E, 0x5E], [-0x4F, 0x80]];
    if let Some(rope) = player.doing.rope {
        let [x, y] = PLACES[usize::from(mark).min(2)];
        player.x = (i32::from(rope.x) << 16 | player.x & 0xFFFF) + player.ahead(x << 16);
        player.y = (Rope::Y + (y << 16)) | player.y & 0xFFFF;
    }
}
fn leave_rope(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    let is_kick = has_no_stick(player, scene) && has_kicked(player, scene);
    // With a kick she goes a bit further.
    let from = if is_kick { player.ahead(0x50 << 16) } else { 0 };
    let column = (player.x - from) >> 16;
    let away = i32::from((scene.other.column() as i32 - column) as i16) << 16;
    player.motion =
        crate::alpha::character::Motion { x: away >> 5, y: 6 << 16, more_x: 0, more_y: -0x6000 };
    if is_kick {
        return player.follow(scene, &[Part(0xC), Call(damage::<8, 0x18, 0x28>), Show(0x24)]);
    }
    player.doing.hits_all = true;
    player.follow(scene, &[Call(damage::<0xC, 0x1C, 0x2C>), Step])
}
fn rebound(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.motion.y, player.motion.more_y] = [4 << 16, -0x8000];
    Ok(false)
}
fn swing(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead(4 << 16);
    Ok(false)
}

/// She lifts the other one. While they are dizzy she can do one of four things with them.
const LIFT: Script = &[
    &[
        Also(Falls, &[]),
        When(NoMark, &[Step]),
        When(Falling, &[Part(4), Show(0x28)]),
        Put(Place::Nothing),
        GrabAs(Reach::Floor, 0x2E, &[Part(6), ClearMark, Call(come_to_them)]),
    ],
    &[When(NoMark, &[Step]), Next, Speed([3 << 16, 5 << 16, 0, -0x6000]), Fly, Step],
    &[When(Flies, &[Step]), Part(8), LowerTo(0), Show(6)],
    &[
        Put(Place::Nothing),
        When(Marked, &[Call(let_go), Part(4), Speed([3 << 16, 6 << 16, 0, -0x6000]), Fly, Step]),
        When(Is(has_no_button), &[Step]),
        Part(0xA),
        Show(7),
    ],
    &[When(Playing, &[Step]), Call(run_again)],
    &[
        Put(Place::Nothing),
        When(NoMark, &[Step]),
        Call(leave_dizzy),
        Next,
        Call(stop_going_through),
        Speed([2 << 16, 1 << 16, 0, -0x6000]),
        Fly,
        Step,
    ],
    &[When(Flies, &[Step]), Next, LandQuietly, Show(8)],
    &[When(Playing, &[Step]), Next, Turn, Wait(0x1E), ShowUsual(0)],
    &[When(HasWaited, &[Stand]), Call(choose)],
    &[Also(HasSlowed, &[StopAcross]), When(Over, &[Stand]), Step],
    &[Also(Falls, &[Next, LandQuietly]), When(NoMark, &[Step])],
    FINISH,
    &[
        When(Over, &[Stand]),
        When(HighMark, &[ClearMark, Shake(0x1E), Light(0x35), Put(Place::Nothing)]),
        Also(Marked, &[ClearMark, Call(damage::<0x14, 0x24, 0x34>), Throw(0x2F)]),
        Step,
    ],
    RUNS_BACK,
    &[GoAcross, WAITS_FOR_MARK, Next, ClearMark, Fly, Speed([-3 << 16, 7 << 16, 0, -0x8000]), Step],
    &[FLIES_HOLDING, Next, LandQuietly, Shake(0x1E), Light(0x5B), Show(0x1A)],
    &[
        When(Over, &[Crouch]),
        WAITS_FOR_MARK,
        ClearMark,
        Call(damage::<0x14, 0x24, 0x34>),
        Throw(0x30),
        Step,
    ],
];
/// She goes to where the other one is, and they stand or crouch.
fn come_to_them(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The columns and the rows for each character, if they stand or crouch.
    const PLACES: [u32; 2] = [0x6_4E6A, 0x6_4EEA];
    let (program, other) = (scene.program, &mut *scene.other);
    other.x -= player.ahead(1 << 16);
    let at = PLACES[usize::from(other.is_low)] + 4 * u32::from(other.character.index);
    let [x, y] = [word(program, at)? as i16, word(program, at + 2)? as i16];
    player.x = (other.x & !0xFFFF | player.x & 0xFFFF) + player.ahead(i32::from(x) << 16);
    player.y = (other.y & !0xFFFF | player.y & 0xFFFF) + (i32::from(y) << 16);
    other.show_from(program, List::Common, other.is_low.into())?;
    Ok(false)
}
fn has_no_button(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.pressed >> 8 == 0
}
/// They can do what they want again.
fn let_go(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.free_from_hold(false);
    player.hold.link = Link::None;
    Ok(false)
}
fn leave_dizzy(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.free_from_hold(true);
    player.hold.link = Link::None;
    Ok(false)
}
fn choose(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const HOLD_FAILS: &[Do] = &[Part(0x16), Show(1)];
    let pressed = player.pressed >> 8;
    let is_punch = pressed & 7 != 0 || player.is_alone();
    if pressed & 0x77 == 0 && !player.is_alone() {
        return player.follow_one(scene, Step);
    }
    match (has_no_stick(player, scene), is_punch) {
        (true, true) => player.follow(
            scene,
            &[
                Part(0x12),
                SpeedAcross([8 << 16, -0x8000]),
                GoThrough,
                Call(damage::<0x12, 0x22, 0x32>),
                Show(0x25),
            ],
        ),
        (true, false) => player.follow(
            scene,
            &[
                Part(0x14),
                Fly,
                Rise(4 << 16),
                StopAcross,
                Call(damage::<0x12, 0x22, 0x32>),
                Show(0x26),
            ],
        ),
        (false, true) => player.follow(
            scene,
            &[GrabAs(Reach::Floor, 0x2F, &[Part(0x18), Turn, Show(0x27)]), All(HOLD_FAILS)],
        ),
        (false, false) => player.follow(
            scene,
            &[GrabAs(Reach::Floor, 0x30, &[Part(0x1A), Turn, Show(0x19)]), All(HOLD_FAILS)],
        ),
    }
}

/// The ropes of a ring, which come from a side of the view. She can stand on them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::alpha::fight) struct Rope {
    x: i16,
    /// They are at the left of the view.
    is_left: bool,
    /// They bring who called them.
    brings: bool,
    /// They have just been called.
    is_new: bool,
    /// For how many more steps they move.
    steps: u8,
}

impl Rope {
    const Y: i32 = FLOOR - (0x10 << 16);

    fn new(brings: bool) -> Self {
        let steps = if brings { 0x1E } else { 0xB };
        Self { x: 0, is_left: false, brings, is_new: true, steps }
    }
}

/// Goes on for a step with the ropes (`0x90E54` and `0x912F4`).
pub(in crate::alpha::fight) fn move_rope(player: &mut Player, other: &Player, view: &View) {
    const MIDDLE: u16 = 0xC0;
    let Some(mut rope) = player.doing.rope else { return };
    let ahead = if rope.is_left { 1 } else { -1 };
    if rope.is_new {
        rope.is_new = false;
        rope.is_left = if rope.brings {
            !player.looks_right
        } else {
            view.place(other.column()) as u16 >= MIDDLE
        };
        rope.x = view.column(if rope.is_left { -0x60 } else { 0x1E0 });
        if rope.brings {
            const COLUMNS: i16 = 0x22;
            const ROWS: i32 = 0x39 << 16;
            let column = rope.x + if rope.is_left { COLUMNS } else { -COLUMNS };
            player.x = i32::from(column) << 16 | player.x & 0xFFFF;
            player.y = (Rope::Y + ROWS) | player.y & 0xFFFF;
        }
    } else if rope.steps != 0 {
        rope.steps -= 1;
        let speed = ahead * if rope.brings { 4 } else { 8 };
        rope.x += speed;
        if rope.brings {
            player.x += i32::from(speed) << 16;
        }
    }
    player.doing.rope = Some(rope);
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        2 => PEACH,
        4 => PROVOKE,
        6 => ANSWER,
        RUN_ID => SUPER_RUN,
        0xA => RUNNING_BLOW,
        0xC => RUNNING_BLOW_2,
        0xE => RUNNING_BLOW_3,
        ROPES_ID => ROPES,
        LIFT_ID => LIFT,
        0x14 => AIR_HOLD,
        CLIMB_ID => CLIMB,
        0x18 => KICK_JUMP,
        0x1A => SHOULDER_HOLD,
        0x1C => SUPER_PEACH,
        0x1E => SUPER_HOLD,
        0x20 => HEADLOCK,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The ropes come from the side away from the other one, stop at the edge of the view and stay there.
    #[test]
    fn ropes_come_from_the_side_away_from_the_other_one() {
        let view = View::default();
        for (column, stays_at, is_left) in [(0x20, 0x188, false), (0x150, -8, true)] {
            let [mut player, mut other] = [Player::default(), Player::default()];
            other.x = i32::from(view.x + column) << 16;
            player.doing.rope = Some(Rope::new(false));
            for _ in 0..40 {
                move_rope(&mut player, &other, &view);
            }
            let rope = player.doing.rope.unwrap();
            assert_eq!((rope.x - view.x, rope.is_left), (stays_at, is_left));
        }
    }

    /// The ropes that she calls while she holds somebody take her with them.
    #[test]
    fn ropes_bring_her() {
        let view = View::default();
        let [mut player, other] = [Player::default(), Player::default()];
        player.looks_right = false;
        player.doing.rope = Some(Rope::new(true));
        move_rope(&mut player, &other, &view);
        assert_eq!(player.column(), view.x - 0x60 + 0x22);
        for _ in 0..40 {
            move_rope(&mut player, &other, &view);
        }
        assert_eq!(player.column(), view.x - 0x60 + 0x22 + 0x1E * 4);
    }
}
