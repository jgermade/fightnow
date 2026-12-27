//! *E. Honda*.

use super::{
    super::{
        FLOOR, Player, effects,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{Cast, Class, HEAD},
    },
    CROUCH, FINISH, SLIDE, forget_hit, has_hit, is_at_edge, is_down, touches,
};
use crate::{
    DataError,
    alpha::character::{Motion, Style},
};

fn level(player: &Player) -> usize {
    usize::from(player.last_strength / 2).min(2)
}

fn fan(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.extend(effects::fan(player));
    Ok(false)
}
const PROVOKE: Script =
    &[&[Next, Bind, Taunt, NotLow, Show(0xE)], &[Also(Marked, &[Next, Call(fan)]), Step], FINISH];

/// After guarding, which is another one with style V.
const ANSWER: Script = &[
    &[
        When(Playing, &[Also(Marked, &[ClearMark, Shine]), Step]),
        Next,
        When(IsStyle(Style::V), &[Show(0xD)]),
        Show(0xC),
    ],
    FINISH,
];

/// He flies with his head ahead, and goes back when he touches the other one.
const HEADBUTT: Script = &[
    &[Next, Bind, Gain(6), Call(start_to_fly), ShowBy(8), All(LEAVE_FLOOR)],
    LEAVE_FLOOR,
    &[When(Is(has_hit), &[Next]), Also(IsLastTime, &[Next, Call(fly_on)]), Move],
    &[
        When(Is(has_hit), BOUNCE),
        When(Is(is_at_edge), FLY_ENDS),
        When(Is(touches), BOUNCE),
        When(IsLastTime, FLY_ENDS),
        Move,
    ],
    &[Move, When(NotMark(2), &[Step]), Next, NotInAir, Unbind, ClearMark],
    FINISH,
];
const LEAVE_FLOOR: Part =
    &[When(Is(has_hit), BOUNCE), Also(Marked, &[Next, Times(0xA), StopUp, Fly]), Step];
const BOUNCE: &[Do] = &[Part(8), Speed([-4 << 16, 0, 0x2000, 0])];
const FLY_ENDS: &[Do] = &[Part(0xA), Move];
fn start_to_fly(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SPEEDS: [i32; 3] = [6 << 16, 8 << 16, 0xA << 16];
    player.has_hit = false;
    let speed = SPEEDS[level(player)];
    player.follow(scene, &[WholeRow, Speed([speed, 0, 0, 0])])
}
/// For how many more steps he flies.
fn fly_on(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = [9, 0xC, 0x28][level(player)];
    player.has_hit = false;
    Ok(false)
}

/// He jumps and falls on the other one.
const SUMO_DROP: Script = &[
    &[Next, Bind, Gain(6), LaunchPairsBy(0x5_EC90), ShowBy(0x29)],
    JUMPS,
    &[Move, When(GoesBack, &[Next, Speed([0, -4 << 16, 0, -0x4C00]), Step]), All(TO_MARK)],
    FALLS,
    &[Move, Also(Is(is_down), &[Next, LandQuietly, Unbind]), All(TO_MARK)],
    CROUCH,
];
const JUMPS: Part = &[Also(NoMark, &[Next, Fly]), Step];
const FALLS: Part = &[Also(LowMark, &[Next]), Step];
const TO_MARK: &[Do] = &[When(NoMark, &[Step])];

/// Many slaps. With more presses of the buttons there are more of them, up to three times.
const SLAPS: Script = &[
    &[Next, Bind, Gain(6), ShowBy(0x10)],
    &[When(NoMark, &[Step]), Next, Call(start_slaps), SlideBy(0x5_EDFA)],
    &[Call(slide_fast), Call(slap)],
    CROUCH,
];
/// How often he has pressed, whether it is enough, how many times he has gone on, and how many are left of this one.
const PRESSED: usize = 0;
const IS_ENOUGH: usize = 1;
const TURNS: usize = 2;
const LEFT: usize = 3;
/// For how many steps each press counts.
const TIME: u8 = 4;
fn start_slaps(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more = [0, 0, 0, 2, 0, 0];
    player.hold.count = TIME;
    [player.motion.y, player.motion.more_y] = [0; 2];
    Ok(false)
}
/// The speed changes twice in each step.
fn slide_fast(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.motion.x == 0 {
        return Ok(false);
    }
    let speed = player.motion.x + player.motion.more_x;
    if player.ahead(speed) < 0 {
        [player.motion.x, player.motion.more_x] = [0; 2];
    } else {
        player.motion.x = speed;
        player.move_freely();
    }
    Ok(false)
}
fn slap(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const PUNCHES: u16 = 7;
    const ENOUGH: i16 = 5;
    const MOST: i16 = 3;
    const ENDS: &[Do] = &[Next, Unbind, ShowBy(0x16)];
    if player.is_beaten() || scene.other.is_beaten() {
        return player.follow(scene, ENDS);
    }
    if player.hold.count != 0 {
        player.hold.count -= 1;
        if player.pressed >> 8 & PUNCHES != 0 {
            player.doing.more[PRESSED] += 1;
            if player.doing.more[PRESSED] == ENOUGH {
                player.doing.more[IS_ENOUGH] = 1;
            }
            player.hold.count = TIME;
        }
    }
    if !player.animation.is_over() || player.animation.steps != 1 {
        return player.follow_one(scene, Step);
    }
    player.doing.more[LEFT] -= 1;
    if player.doing.more[LEFT] != 0 {
        return player.follow_one(scene, Step);
    }
    player.doing.more[TURNS] += 1;
    let more = player.doing.more;
    if more[TURNS] >= MOST || more[IS_ENOUGH] == 0 || player.hold.count == 0 {
        return player.follow(scene, ENDS);
    }
    player.doing.more = [0, 0, more[TURNS], 1, 0, 0];
    player.doing.weakness = 0;
    player.hold.count = TIME;
    player.follow_one(scene, ShowBy(0x13))
}

/// Holds them, jumps, and sits down on them.
const HOLD: Script = &[
    &[Next, Bind, Gain(3), Show(3)],
    &[
        When(Playing, &[Step]),
        GrabWith(Reach::Floor, 0x55, &[Part(6), Gain(6), Show(7)]),
        Next,
        Show(4),
    ],
    FINISH,
    &[
        When(
            Is(has_low_mark),
            &[Put(Place::Nothing), Next, ClearMark, Call(leave_other), Call(jump)],
        ),
        Also(Marked, &[ClearMark, Shake(0x18), Hurt(0x58)]),
        Step,
    ],
    &[
        Put(Place::Nothing),
        Call(move_other),
        Move,
        When(Is(is_high), &[Step]),
        HurtWith(0x61),
        Shake(0x30),
        All(SITS),
    ],
    &[
        Put(Place::Nothing),
        Step,
        Also(Marked, &[Next, ClearMark, Dash(0x50), Call(jump), ThrowWith(0x55)]),
        StepOther,
    ],
    COMES_BACK,
];
const SITS: &[Do] = &[ShowOther(0x2E), Next, Call(sit), Show(0x2D), Step];
/// It keeps the fraction of his row.
fn sit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ROWS: i32 = 0x10 << 16;
    const UNDER: i32 = 0x30 << 16;
    player.y = (FLOOR + ROWS - UNDER) | player.y & 0xFFFF;
    player.follow(scene, &[Light(0x58), Voice(0x20)])?;
    player.y += UNDER;
    Ok(false)
}
const COMES_BACK: Part = &[Put(Place::Nothing), Move, When(IsUp, &[Step]), LandQuietly, Stand];
/// Under the floor, while he comes down on the other one.
fn is_high(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const UNDER: i16 = -8;
    player.row() > UNDER
}
fn has_low_mark(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark as i8 > 0
}
fn jump(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Speed([2 << 16, 8 << 16, 0, -0x8000]))
}
/// The other one goes up too.
fn leave_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let other = &mut *scene.other;
    let [x, more_x] = [other.ahead(4 << 16), other.ahead(-0x6000)];
    other.motion = Motion { x, y: 2 << 16, more_x, more_y: -0xC000 };
    Ok(false)
}
fn move_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let other = &mut *scene.other;
    other.move_freely();
    if other.row() < (FLOOR >> 16) as i16 {
        other.motion = Motion::default();
    }
    Ok(false)
}

const FREEZE: Part = &[Also(Marked, &[Next, Freeze]), Step];
const START: &[Do] = &[Next, SafeFromHolds(2), Spend, Threaten];
const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// Two headbutts, and with the whole meter another one.
const SUPER_HEADBUTT: Script = &[
    &[All(START), Call(start_to_dash), ShowBy(0x21), All(LEAVE_FLOOR)],
    FREEZE,
    &[Step, When(Marked, &[]), Next, All(GO), Safe([4, 8, 0xC])],
    &[Also(Marked, &[Next, Cast(&AROUND_HEAD), Call(dash_on)]), Step],
    &[Also(Is(has_to_stop), &[Next, Call(forget_hit)]), Move],
    &[
        Step,
        When(Mark(1), &[Move]),
        Also(Mark(2), &[ClearMark, Dash(0x10)]),
        When(Playing, &[Step]),
        Next,
        Call(dash_again),
        ShowBy(0x24),
    ],
    &[Also(Marked, &[Next, Times(0x28)]), Step],
    &[Also(Is(has_to_stop), &[Next]), Move],
    &[
        Step,
        Also(Mark(2), &[ClearMark, Dash(0x10)]),
        When(Playing, &[]),
        When(
            IsStrength(4),
            &[Next, Call(forget_hit), SpeedAcross([0xA << 16, -0xB000]), Show(0x27)],
        ),
        Crouch,
    ],
    &[All(SLIDE), All(CROUCH)],
];
const AROUND_HEAD: Cast = Cast { class: Class::Heavy, ..Cast::new(HEAD, 0, 0) };
const DASHES: [i32; 3] = [8 << 16, 0xA << 16, 0xA << 16];
fn start_to_dash(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    let speed = DASHES[level(player)];
    player.follow(scene, &[WholeRow, Speed([speed, 0, 0, 0])])
}
fn dash_on(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = [0x14, 0x1E, 0x28][level(player)];
    Ok(false)
}
fn dash_again(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    player.motion.x = player.ahead(DASHES[level(player)]);
    Ok(false)
}
fn has_to_stop(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    if player.has_hit || is_at_edge(player, scene) || player.touches {
        return true;
    }
    player.doing.times = player.doing.times.wrapping_sub(1);
    player.doing.times == 0
}

/// He jumps on the other one, and again if they are thrown up.
const SUPER_DROP: Script = &[
    &[All(START), WholeRow, Call(forget_hit), NotInAir, ShowBy(0x19)],
    FREEZE,
    &[Also(NoMark, &[Next, All(GO), LaunchPairsBy(0x5_E8F2), Safe([5, 0xA, 0x11])]), Step],
    &[When(Stays, &[Step]), Next, LandQuietly, Speed([0; 4]), Dash(0x18), Show(0x1C)],
    &[When(Playing, &[Step]), Next, ShowBy(0x2F)],
    &[
        When(Playing, &[Step]),
        When(Is(can_follow), &[Next, Speed([0xC << 16, 6 << 16, -0xC000, 0x1000]), ShowBy(0x32)]),
        Part(0x16),
        Wait(0x1E),
    ],
    JUMPS,
    &[Move, When(GoesBack, &[Next, Speed([0, -4 << 16, 0, -0x4000]), Step]), All(TO_MARK)],
    FALLS,
    &[Move, Also(Is(is_down), &[Next, LandQuietly]), All(TO_MARK)],
    CROUCH,
    &[When(HasWaited, &[Stand])],
];
fn can_follow(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    !scene.other.is_beaten() && scene.other.harm.is_thrown
}

/// He holds them and sits down on them again and again.
const SUPER_HOLD: Script = &[
    &[All(START), Show(0x1D)],
    FREEZE,
    &[When(Marked, &[Step]), Next, All(GO), Safe([0; 3]), Show(3)],
    &[When(Playing, &[Step]), GrabAs(Reach::Floor, 0x46, &[Part(0xA), Show(0x1E)]), Next, Show(4)],
    FINISH,
    &[
        Step,
        When(NoStride, &[]),
        When(NegativeStride, &[ClearStride, Shake(0x18), Hurt(0x47)]),
        Next,
        ClearStride,
        Fly,
        Call(hop),
    ],
    &[
        Move,
        When(Is(is_down), &[Next, LandQuietly, Step]),
        Also(NoStride, &[Step]),
        Call(dash_by_mark),
    ],
    &[
        When(
            Is(has_low_mark),
            &[Put(Place::Nothing), Next, ClearMark, Call(leave_other), Call(leap)],
        ),
        Also(Marked, &[ClearMark, Shake(0x18), Hurt(0x47)]),
        Step,
    ],
    &[
        Put(Place::Nothing),
        Call(move_other_to_floor),
        Move,
        When(Is(is_high), &[Step]),
        Shake(0x30),
        Hurt(0x48),
        All(SITS),
    ],
    &[
        Put(Place::Nothing),
        Step,
        Also(Marked, &[Next, ClearMark, Dash(0x50), Call(jump), Throw(0x46)]),
        StepOther,
    ],
    COMES_BACK,
];
fn hop(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let up = [6 << 16, 7 << 16, 8 << 16][level(player)];
    player.follow_one(scene, Speed([1 << 16, up, 0, -0x8000]))
}
fn dash_by_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let columns = core::mem::take(&mut player.animation.frame.mark);
    player.dash(columns.into());
    Ok(false)
}
fn leap(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Speed([2 << 16, 0xC << 16, 0, -0xC000]))
}
fn move_other_to_floor(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    move_other(player, scene)?;
    if scene.other.row() < (FLOOR >> 16) as i16 {
        scene.other.y = FLOOR;
    }
    Ok(false)
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        2 => SUPER_HEADBUTT,
        4 => SUPER_DROP,
        6 => ANSWER,
        8 => HEADBUTT,
        0xA => SUMO_DROP,
        0xC => SLAPS,
        0xE => PROVOKE,
        0x10 => HOLD,
        0x12 => SUPER_HOLD,
        _ => return None,
    })
}
