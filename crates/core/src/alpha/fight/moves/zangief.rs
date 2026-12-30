//! *Zangief*.

use super::{
    super::{
        Player,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, PALM},
    },
    END, FINISH, SLIDE,
};
use crate::DataError;

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x2D)], FINISH];

const ANSWER: Script = &[
    &[Also(Marked, &[Next, ClearMark, Shine]), Step],
    &[Step, When(Over, &[SaveOther, Stand]), Also(Mark(3), &[ClearMark, Dash(0x30)])],
];
const ANSWER_WITH_KICK: Script = &[&[Also(Marked, &[Next, ClearMark, Shine]), Step], END];

/// He turns with his arms open, and goes to where the stick is.
const TURN_FAST: Script =
    &[&[Next, Bind, Gain(6), Show(0x2F), Call(plan::<0x68>)], WAIT, TURNS_FAST, STOPS];
const TURN_SLOWLY: Script =
    &[&[Next, Bind, Gain(6), Show(0x30), Call(plan::<0x98>)], WAIT, TURNS_SLOWLY, STOPS];
const WAIT: Part = &[When(NoMark, &[Step]), Next, ClearMark, Call(go_on_turning)];
const TURNS_FAST: Part = &[When(Marked, STOP), Call(go_fast), Step];
const TURNS_SLOWLY: Part = &[When(Marked, STOP), Call(go_slowly), Step];
const STOP: &[Do] = &[Next, Unbind, All(STOPS)];
const STOPS: Part = &[When(Over, &[Stand]), AllowBlows, Step];
fn go_on_turning(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FAST: u8 = 8;
    let is_fast = matches!(player.action, super::super::Action::Special { special, .. } if special.id == FAST);
    player.follow(scene, if is_fast { TURNS_FAST } else { TURNS_SLOWLY })
}
/// To where the computer goes. After it, in how many steps, and for how many.
const WAY: usize = 0;
/// It goes to the other one if they are near or have thrown something, and if not, to anywhere.
fn plan<const NEAR: u16>(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !player.is_alone() {
        return Ok(false);
    }
    let mut any = || usize::from(scene.random.roll() & 3);
    let plan = if any() == 0 {
        [0; 3]
    } else if scene.other.shots != 0 || player.distance as u16 <= NEAR {
        [1, 0, 0x46]
    } else {
        [[1, 1, 0, -1][any()], [0, 4, 8, 0x10][any()], [8, 0xC, 0x10, 0x20][any()]]
    };
    player.doing.more[..3].copy_from_slice(&plan);
    Ok(false)
}
fn go_alone(player: &mut Player, speed: i32) {
    let [way, after, steps, ..] = &mut player.doing.more;
    if *way == 0 {
        return;
    }
    if *after != 0 {
        *after -= 1;
    } else if *steps != 0 {
        *steps -= 1;
        player.x += player.ahead(i32::from(player.doing.more[WAY]) * speed);
    }
}
fn go_fast(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    go_to_stick(player, scene, 0x1_8000)
}
fn go_slowly(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    go_to_stick(player, scene, 1 << 16)
}
fn go_to_stick(player: &mut Player, scene: &mut Scene<'_>, speed: i32) -> Result<bool, DataError> {
    if core::mem::take(&mut scene.other.harm.wall) != 0 {
        scene.other.harm.is_out = true;
    }
    if player.is_alone() {
        go_alone(player, speed);
        return Ok(false);
    }
    let stick = scene.asked.stick;
    if stick.left {
        player.x -= speed;
    } else if stick.right {
        player.x += speed;
    }
    Ok(false)
}

/// A blow with his palm, which stops projectiles.
const PALM_BLOW: Script = &[
    &[Next, Bind, Threaten, Gain(7), ShowBy(0x31), Call(go_by_mark)],
    &[
        Step,
        When(NoMark, &[]),
        When(NotMark(3), &[Call(go_by_mark)]),
        Next,
        Call(go_by_mark),
        Cast(&SHIELD),
    ],
    &[Step, When(NotMark(4), &[]), Next, Unbind, Call(go_by_mark)],
    STOPS,
];
const SHIELD: Cast = Cast { class: Class::Heavy, ..Cast::new(PALM, 0, 0) };
fn go_by_mark(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// For each mark, and for each strength.
    const COLUMNS: [[i16; 3]; 5] =
        [[0xE, 0x10, 0x14], [1, 3, 7], [3, 5, 9], [0x16, 0x18, 0x1C], [8, 0x10, 0x18]];
    let mark = usize::from(player.animation.frame.mark).min(COLUMNS.len() - 1);
    player.animation.frame.mark = 0;
    player.follow_one(scene, Dash(COLUMNS[mark][level(player)]))
}
fn level(player: &Player) -> usize {
    usize::from(player.last_strength / 2).min(2)
}

/// Something for each strength.
fn pull(player: &mut Player, speeds: [i32; 3]) -> Result<bool, DataError> {
    player.motion.more_y = speeds[level(player)];
    Ok(false)
}
/// Forward, up, and what pulls him down.
fn launch(player: &mut Player, speeds: [[i32; 3]; 3]) -> Result<bool, DataError> {
    let [x, y, more_y] = speeds[level(player)];
    player.motion = crate::alpha::character::Motion { x: player.ahead(x), y, more_x: 0, more_y };
    Ok(false)
}
fn is_slippery(player: &mut Player) -> bool {
    player.harm.safe_from_holds != 0
}
fn free_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    Ok(false)
}
/// They cannot roll either.
fn free_other_well(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.cannot_roll = true;
    free_other(player, scene)
}
const RECOVERS: &[Do] = &[Unbind, SaveOther];

const SPIN: Script = &[
    &[Next, Bind, Gain(5), ShowBy(0x28), Also(IsFreely, &[Threaten]), Call(hold_to_spin)],
    &[Call(hold_to_spin)],
    &[When(NotMark(1), &[Step]), Next, Fly, ClearMark, LaunchAllBy(0x5_4F26), Call(go_to_middle)],
    &[Move, Also(Falling, &[Next, Call(fall_from_spin), Steady]), Step],
    &[When(Floats, &[Step]), Next, LandQuietly, Show(6)],
    &[
        When(NoMark, &[Step]),
        When(Mark(0xF), &[ClearMark, ShakeByStrength(0x3C), Slam, Step, HurtWith(0x4A)]),
        Next,
        Fly,
        ClearMark,
        Call(free_other),
        Throw(0x39),
        Call(jump_after_spin),
    ],
    &[When(Floats, &[Step]), Next, Land, Show(7)],
    &[When(Over, &[All(RECOVERS), Stand]), AllowBlows, Step],
];
fn hold_to_spin(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = 0x4A + if is_slippery(player) { 3 } else { 0 };
    let hold = GrabWith(Reach::Floor, index, &[Next, Gain(0x14), Show(5)]);
    Ok(player.follow_one(scene, hold)? || player.follow(scene, &[Part(0xE), Step])?)
}
/// Only if he looks away from the middle of the view.
fn go_to_middle(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const MIDDLE: i16 = 0xC0;
    let is_right = scene.view.place(player.column()) > MIDDLE;
    let motion = &mut player.motion;
    if is_right == player.looks_right {
        [motion.x, motion.more_x] = [-motion.x, -motion.more_x];
    } else {
        [motion.x, motion.more_x] = [0; 2];
    }
    Ok(false)
}
fn fall_from_spin(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    pull(player, [-0x9000, -0xC000, -0xC000])
}
const AFTER_SPIN: [[i32; 3]; 3] =
    [[-0x3_8000, 6 << 16, -0x8000], [-0x3_0000, 7 << 16, -0x8400], [-0x4_8000, 8 << 16, -0x8800]];
fn jump_after_spin(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    launch(player, AFTER_SPIN)
}

const BACK_THROW: Script = &[
    &[Next, Bind, ShowBy(0x21), Gain(5), Also(IsFreely, &[Threaten]), Call(hold_by_back)],
    &[Call(hold_by_back)],
    &[
        Step,
        When(NoMark, &[]),
        When(Mark(1), &[HurtWith(0x52), ClearMark, Shake(0x3C), Slam]),
        When(NotMark(2), &[]),
        Next,
        ClearMark,
        Dash(0x60),
    ],
    &[Step, When(NotMark(3), &[]), Next, Fly, ClearMark, Call(jump_with_other)],
    &[Move, When(Falling, &[Next, Call(fall_with_other), Show(0xB)])],
    &[
        When(Floats, &[Step]),
        Next,
        LandQuietly,
        ShakeByStrength(0x3C),
        Slam,
        Show(0xC),
        HurtWith(0x55),
    ],
    &[
        Step,
        When(NotMark(1), &[]),
        Next,
        Fly,
        ClearMark,
        Call(free_other),
        Throw(0x50),
        Call(jump_after_throw),
    ],
    &[When(Floats, &[Step]), Next, Land, Show(0xD)],
    &[When(Over, &[All(RECOVERS), Turn, Stand]), AllowBlows, Step],
];
/// If he cannot, he goes on to the next one.
const RUN_ID: u8 = 0x12;
fn hold_by_back(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = 0x50 + u8::from(is_slippery(player));
    let hold = GrabAs(Reach::Floor, index, &[Next, Gain(0x14), Show(0xA)]);
    if player.follow_one(scene, hold)? {
        return Ok(true);
    }
    if let super::super::Action::Special { special, part } = &mut player.action {
        special.id = RUN_ID;
        *part = 2;
    }
    Ok(true)
}
fn jump_with_other(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const SPEEDS: [[i32; 3]; 3] = [
        [0x2_4000, 9 << 16, -0x8000],
        [0x2_4000, 0xA << 16, -0x8400],
        [0x2_4000, 0xB << 16, -0x8800],
    ];
    launch(player, SPEEDS)
}
fn fall_with_other(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    pull(player, [-0x9000, -0x1_8000, -0x1_8000])
}
/// To the right he goes as fast as before.
fn jump_after_throw(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const SPEEDS: [[i32; 3]; 3] =
        [[4 << 16, 7 << 16, -0x8000], [0x4_4000, 8 << 16, -0x8400], [0x4_8000, 9 << 16, -0x8800]];
    let before = player.motion.x;
    launch(player, SPEEDS)?;
    if player.looks_right {
        player.motion.x = before;
    }
    Ok(false)
}

const RUN_AND_HOLD: Script = &[
    &[Next],
    &[Step, When(NoMark, &[]), Next, ClearMark, Call(run)],
    &[
        All(SLIDE),
        Also(Is(is_slow), &[Call(hold_after_run)]),
        When(HasWaited, &[Part(0x12), ShowBy(0x24)]),
        Step,
    ],
    &[When(NotMark(1), &[Step]), Next, Fly, ClearMark, LaunchAllBy(0x5_54D2)],
    &[Move, Also(Falling, &[Next, Call(fall_after_run)]), Step],
    &[
        When(Floats, &[Step]),
        Next,
        LandQuietly,
        ShakeByStrength(0x3C),
        Slam,
        Voice(0xD),
        Show(0xF),
        HurtWith(0x59),
    ],
    &[
        When(NoMark, &[Step]),
        Next,
        Fly,
        ClearMark,
        Call(free_other),
        Throw(0x58),
        Call(jump_after_spin),
    ],
    &[When(Floats, &[Step]), Next, Land, Show(0x10), AllowBlows, Step],
    &[When(Over, &[All(RECOVERS), Stand]), AllowBlows, Step],
    &[All(SLIDE), Also(Marked, &[Part(0x10)]), Step],
];
fn run(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let (slows, steps) = [(-0x4000, 0x18), (-0x3800, 0x1B), (-0x3000, 0x20)][level(player)];
    player.follow_one(scene, SpeedAcross([6 << 16, slows]))?;
    player.hold.count = steps;
    Ok(false)
}
fn is_slow(player: &mut Player, _: &mut Scene<'_>) -> bool {
    ((player.ahead(player.motion.x) >> 16) as u16) < 2
}
/// While he holds them the time is not looked at.
fn hold_after_run(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player
        .follow_one(scene, GrabAs(Reach::Floor, 0x58, &[Part(6), Gain(0xC), Voice(0xB), Show(0xE)]))
}
fn fall_after_run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    pull(player, [-0x1_2000, -0x1_8000, -0x1_8000])
}

const START: &[Do] = &[Next, Spend, Threaten];
const FREEZE: Part = &[Also(HasStride, &[Next, Freeze]), Step];
const GO: &[Do] = &[Step, When(HasStride, &[]), Next, Unfreeze, StopOther([0, 2, 5])];
const FLIES: &[Do] = &[MoveStraight, All(SLIDE)];
const FLY_ON: Part = &[When(Playing, &[Also(Is(super::rises), FLIES), Step])];
const MISSES: Part = &[When(Floats, &[Step]), Next, Land, StopAttack, Show(0x1B)];

/// He jumps and holds the other one in the air. What he does with them depends on the strength.
const SUPER_IN_AIR: Script = &[
    &[All(START), Call(jump_to_hold), Show(0x18)],
    FREEZE,
    &[All(GO), Safe([4; 3])],
    &[
        When(Playing, &[Step]),
        Fly,
        All(FLIES),
        When(Falling, &[Next, StopAcross, Show(0x1A)]),
        When(IsStrength(0), &[GrabInAir(0x5C, &[Part(0xC), Voice(0xA), Show(0x19)])]),
        When(IsStrength(2), &[GrabInAir(0x5C, &[Part(0x12), Voice(0xA), Show(0x1C)])]),
        GrabInAir(0x5C, &[Part(0x1C), Voice(0xA), Show(0x1F)]),
    ],
    MISSES,
    END,
    &[
        All(FLY_ON),
        Next,
        Call(free_other_well),
        Throw(0x5D),
        Call(go_right),
        Turn,
        StopRise,
        Show(0x1A),
    ],
    MISSES,
    END,
    &[All(FLY_ON), Next, Pull(-0xA000), StopAcross],
    &[When(Floats, &[Step]), Next, Land, Show(0x1D)],
    &[
        When(NoMark, &[Step]),
        When(
            Mark(0xF),
            &[ClearMark, ShakeByStrength(0x3C), Slam, Step, HurtMore(0x5C), Hurt(0x5E)],
        ),
        Next,
        Fly,
        ClearMark,
        Call(free_other_well),
        Throw(0x5F),
        Speed([0x4_8000, 9 << 16, 0, -0x8800]),
    ],
    &[When(Floats, &[Step]), Next, Land, Show(0x1E)],
    &[When(Playing, &[Step]), SaveOther, Turn, Crouch],
    &[All(FLIES), When(Is(super::rises), &[Step]), Next, Pull(-0x8000), StopAcross, Step],
    &[
        When(Floats, &[Step]),
        Next,
        LandQuietly,
        ShakeByStrength(0x3C),
        Slam,
        Show(0x20),
        HurtMore(0x5C),
        Hurt(0x60),
    ],
    &[
        When(NoMark, &[Step]),
        Next,
        Fly,
        ClearMark,
        Speed([-0x4_8000, 8 << 16, 0, -0x8800]),
        Call(free_other_well),
        Throw(0x61),
    ],
    &[When(Floats, &[Step]), Part(0x10), LandQuietly, Show(0x1B)],
];
fn jump_to_hold(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let [x, y] = [[8 << 16, 0x7_8000], [0xC << 16, 0x7_4000], [0xE << 16, 0x7_8000]][level(player)];
    player.follow_one(scene, Speed([x, y, -0x8000, -0x5000]))
}
/// To whatever side he looks.
fn go_right(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = 1 << 16;
    Ok(false)
}

/// The one that needs the three levels has all of this.
const SUPER_SPIN: Script = &[
    &[All(START), Times(0), Show(0x11)],
    FREEZE,
    &[All(GO), Show(0x27), Call(hold_for_all)],
    &[Call(hold_for_all)],
    &[
        Step,
        When(
            Over,
            &[
                When(Is(is_first_time), &[Times(1), Show(0x13)]),
                Next,
                Fly,
                Show(0x14),
                Call(jump_up),
            ],
        ),
        Call(say_turning),
        When(NoMark, &[]),
        When(Mark(1), &[Call(hurt_before_jump), ClearMark]),
        When(Mark(2), &[ClearMark, Dash(0x58)]),
        When(Mark(3), &[ClearMark, When(IsStrength(0), &[Show(0x13)])]),
    ],
    &[Move, Also(Falling, &[Next, Call(fall_down)]), Step],
    &[
        When(Floats, &[Step]),
        When(Is(jumps_again), &[Part(0x16), LandQuietly, Show(0x15)]),
        Next,
        LandQuietly,
        Show(0x16),
    ],
    &[
        When(NoMark, &[Step]),
        When(Mark(0xF), &[ClearMark, ShakeByStrength(0x3C), Slam, Step, Voice(9), HurtWith(0x68)]),
        Next,
        Fly,
        ClearMark,
        Call(free_other_well),
        Throw(0x62),
        Speed([0x3_8000, 6 << 16, 0, -0x8000]),
    ],
    &[When(Floats, &[Step]), Next, Land, Show(0x17)],
    &[When(Playing, &[Step]), SaveOther, Turn, Crouch],
    FINISH,
    &[
        When(Over, &[Part(0xA), Fly, Times(2), Call(launch_up), Show(0x14)]),
        Also(Mark(0xF), &[Hurt(0x6B), ClearMark, ShakeByStrength(0x3C), Slam]),
        Step,
    ],
];
fn hold_for_all(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_x = player.character.style == crate::alpha::character::Style::X;
    let hold =
        GrabAs(Reach::Floor, if is_x { 0x44 } else { 0x62 }, &[Next, Call(say_hold), Show(0x12)]);
    Ok(player.follow_one(scene, hold)? || player.follow(scene, &[Part(0x14), Step])?)
}
/// What he says when he holds them, and while he turns, which is not the same for each strength.
fn say_hold(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let voice = if player.last_strength == 0 { 7 } else { 0xB };
    player.follow(scene, &[Voice(voice), Shine])
}
fn say_turning(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let voice = match (core::mem::take(&mut player.animation.frame.stride), player.last_strength) {
        (1, 0) => 8,
        (2.., 2) => 7,
        _ => return Ok(false),
    };
    player.follow_one(scene, Voice(voice))
}
fn say_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let voice = match (player.last_strength, player.doing.times) {
        (0, _) => return Ok(false),
        (4, 0) => 7,
        (_, 0) => return Ok(false),
        _ => 8,
    };
    player.follow_one(scene, Voice(voice))
}
fn is_first_time(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.last_strength != 0 && player.doing.times == 0
}
fn hurt_before_jump(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BLOWS: [[u8; 2]; 3] = [[0x63, 0], [0x64, 0x66], [0x65, 0x67]];
    let which = BLOWS[level(player)][usize::from(player.doing.times.min(1))];
    player.follow(scene, &[Shake(0x3C), Slam, Hurt(which), Call(say_blow)])
}
fn jump_up(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = (player.last_strength == 4).into();
    launch_up(player, scene)
}
fn launch_up(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_middle = player.doing.times == 1;
    let [y, more_y] = if is_middle { [0x9_8000, -0x8000] } else { [0xA_C000, -0x6000] };
    player.follow_one(scene, Speed([0, y, 0, more_y]))
}
fn fall_down(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.more_y = if player.doing.times == 1 { -0x9000 } else { -0xC000 };
    Ok(false)
}
fn jumps_again(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.last_strength == 4 && player.doing.times != 2
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        2 => PROVOKE,
        4 => ANSWER,
        6 => ANSWER_WITH_KICK,
        8 => TURN_FAST,
        0xA => TURN_SLOWLY,
        0xC => PALM_BLOW,
        0xE => SPIN,
        0x10 => BACK_THROW,
        0x12 => RUN_AND_HOLD,
        0x14 => SUPER_IN_AIR,
        0x16 => SUPER_SPIN,
        _ => return None,
    })
}
