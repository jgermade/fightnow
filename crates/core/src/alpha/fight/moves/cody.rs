//! *Cody*.

use super::{
    super::{
        FLOOR, Player,
        effects::{self, LOW_DUST},
        hold::Reach,
        knife::Hand,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{Cast, Class, STONE, TORNADO},
    },
    CROUCH, FALLS, FINISH, SLIDE, forget_hit,
};
use crate::{
    DataError,
    alpha::character::{List, Motion},
};

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x1A)], FINISH];

/// They stand when it ends, and blows can stop it before.
const RECOVER: Part = &[When(Over, &[Stand]), AllowBlows, Step];

/// While he throws a tornado, he steps as far as his frames say.
const THROW_TORNADO: Script = &[
    &[Next, Bind, NotLow, GainBy(3), ShowBy(0xB)],
    &[Also(Marked, &[Next, Wait(3), Cast(&WIND)]), Step, DashByStride, ClearStride],
    &[
        When(Over, &[Next, Show(0x1B), AllowBlows, Step]),
        When(IsWaiting, &[Also(HasWaited, &[Unbind, AllowBlows]), Step]),
        AllowBlows,
        Step,
    ],
    RECOVER,
];
const WIND: Cast = Cast {
    hits: [2, 3, 4],
    class: Class::HeavyWeak,
    damage: [2, 3, 3],
    ..Cast::new(TORNADO, 0, 0)
};

/// He recovers when he comes down after a blow.
const GET_UP: Script = &[
    &[When(Flies, &[Step]), Next, NotInAir, Lower, Shake(0xA), Call(stop_falling)],
    &[Next, Bind, GainBy(4), ShowBy(0xE)],
    CROUCH,
];
fn stop_falling(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.is_thrown = false;
    player.combo = 0;
    Ok(false)
}

/// He steps ahead with a kick.
const RUFFIAN_KICK: Script = &[
    &[Next, Bind, NotLow, Also(WasWeak, &[ThreatenLow]), GainBy(4), GoBy(0x6_603C), ShowBy(0x12)],
    &[
        When(Over, &[Stand]),
        Step,
        Call(dash_by_stride),
        Also(HighMark, &[Call(clear_high_mark), Unbind]),
        Also(Marked, &[GoAcross, Call(raise_dust)]),
        AllowBlows,
    ],
];
fn dash_by_stride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let columns = core::mem::take(&mut player.animation.frame.stride);
    player.dash(columns.into());
    Ok(false)
}
/// Some of the times, it takes random numbers.
fn raise_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if scene.asked.view.pictures & 3 == 0 {
        player.raise_dust(scene.program, LOW_DUST, 0, scene.random)?;
    }
    Ok(false)
}
fn clear_high_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.frame.mark &= 0x7F;
    Ok(false)
}

/// He throws a stone, farther the longer he holds the button, or his knife.
const THROW_STONE: Script = &[
    &[
        GainBy(3),
        When(Is(has_knife), &[Part(8), Bind, NotLow, Show(0x1C)]),
        Next,
        Bind,
        NotLow,
        Wait(4),
        ShowBy(0x15),
    ],
    &[Step, When(NoMark, &[]), ClearMark, When(Is(holds_punch), &[]), Next, ShowBy(0x2D)],
    &[Also(Marked, &[Next, Unbind, Call(throw_stone)]), Step],
    RECOVER,
    &[Step, When(NoMark, &[]), Part(6), Unbind, Call(throw_knife)],
];
const ROCK: Cast = Cast { class: Class::Heavy, ..Cast::new(STONE, 0, 0xD) };
const KNIFE: Cast = Cast { variant: 6, ..ROCK };
fn has_knife(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hand == Hand::Holds
}
/// He still holds the button that he did it with, for some time at most.
fn holds_punch(player: &mut Player, _: &mut Scene<'_>) -> bool {
    waits_for(player, 1 << (player.last_strength / 2))
}
fn waits_for(player: &mut Player, button: u16) -> bool {
    player.held >> 8 & button != 0 && {
        player.hold.count -= 1;
        player.hold.count != 0
    }
}
fn throw_stone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.shots.add_numbered(player, &ROCK, player.hold.count);
    player.made.extend(effects::pebbles(player));
    Ok(false)
}
fn throw_knife(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FORCE: u8 = 4;
    scene.shots.add_numbered(player, &KNIFE, FORCE);
    player.hand = Hand::Throws;
    Ok(false)
}

/// It seems that he throws a stone, but he does not. He holds the start button for that.
const FEINT: Script = &[
    &[
        When(Is(has_knife), &[Part(4), Bind, NotLow, Show(0x31)]),
        Next,
        Bind,
        NotLow,
        Wait(4),
        Show(0x15),
    ],
    &[Step, When(NoMark, &[]), ClearMark, When(Is(holds_start), &[]), Next, Show(0x30)],
    RECOVER,
];
fn holds_start(player: &mut Player, _: &mut Scene<'_>) -> bool {
    waits_for(player, 0x80)
}

/// After guarding, he goes ahead and holds the other one.
const ANSWER: Script = &[
    &[Also(Marked, &[Next, ClearMark, Shine, SpeedAcross([8 << 16, 0])]), Step],
    &[
        Step,
        Also(NoStride, &[GoAcross]),
        When(NoMark, &[]),
        Next,
        ClearMark,
        Grab(0x24, &[Voice(0xF), Light(0x28), Put(Place::Holder)]),
    ],
    &[Also(Marked, &[Next, Call(throw_if_held)]), Step],
    FINISH,
];
fn throw_if_held(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.hold.link == super::super::Link::Holds {
        player.throw(scene, 0x24)?;
    }
    Ok(false)
}
const ANSWER_WITH_BLOW: Part = &[When(Over, &[Stand]), Also(Marked, &[ClearMark, Shine]), Step];

const START: &[Do] = &[Next, Call(keep_way), Call(forget_hit), Spend, Threaten];
const FREEZE: Part = &[Also(HasStride, &[Next, Freeze]), Step];
const GO: &[Do] = &[Next, Unfreeze, StopOther([0, 2, 5])];
fn keep_way(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.to_right = player.looks_right;
    Ok(false)
}

/// Many punches, if the first one hits.
const DEAD_END: Script = &[
    &[All(START), ShowBy(0x1F)],
    FREEZE,
    &[Step, When(HasStride, &[]), All(GO), Safe([0xB, 0xC, 0xD]), SlideBy(0x6_6578)],
    &[
        Call(slide_by_mark),
        When(Over, &[Stand]),
        When(Is(can_follow), &[Next, Call(count_punches), ShowBy(0x22)]),
        Step,
    ],
    &[
        Step,
        Call(turn_by_stride),
        When(NoMark, &[]),
        ClearMark,
        When(Is(is_not_last), &[]),
        Next,
        ShowBy(0x25),
    ],
    FINISH,
];
fn slide_by_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let mark = player.animation.frame.mark;
    if player.motion.x == 0 {
        return Ok(false);
    }
    if mark & 1 != 0 {
        player.x += player.motion.x;
    }
    if mark & 2 != 0 {
        let speed = player.motion.x + player.motion.more_x;
        let is_over = (speed < 0) == (player.motion.more_x < 0);
        player.motion.x = if is_over { 0 } else { speed };
    }
    Ok(false)
}
fn can_follow(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.has_hit && !player.was_guarded && {
        player.has_hit = false;
        !scene.other.is_in_air && !scene.other.harm.is_thrown && !scene.other.is_beaten()
    }
}
fn count_punches(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = 1 + player.last_strength / 2;
    player.follow_one(scene, Voice(0xF))
}
fn turn_by_stride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = player.doing.to_right ^ (player.animation.frame.stride & 1 != 0);
    Ok(false)
}
fn is_not_last(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.hold.count as i8 >= 0
}

/// Kicks, which are others with the strong one.
const SUPER_KICKS: Script = &[
    &[All(START), ShowBy(0x28)],
    FREEZE,
    &[
        Step,
        When(HasStride, &[]),
        Next,
        ClearStride,
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 0x14, 0x1B]),
        Call(start_kicks),
    ],
    &[Step, Call(kick)],
];
/// The part of the kicks.
const KICKS: usize = 0;
fn start_kicks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[KICKS] = 0;
    Ok(false)
}
fn kick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let list = if player.last_strength == 4 { STRONG_KICKS } else { WEAK_KICKS };
    player.follow(scene, list[usize::from(player.doing.more[KICKS] as u8)])
}
fn glow(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::glow_of_cody(player));
    Ok(false)
}
const WEAK_KICKS: Script = &[
    &[Call(glow), Call(next_kick), Speed([0; 4])],
    &[
        Also(Marked, &[Call(next_kick), ClearMark, Fly, Rise(4 << 16), Pull(FALLS)]),
        Call(go_by_stride),
        All(SLIDE),
    ],
    &[When(Falls, &[Call(next_kick), Hurry, LandWhole, Speed([0; 4])])],
    &[When(Over, &[Stand])],
];
const STRONG_KICKS: Script = &[
    &[Call(next_kick), Wait(2), Fly, Speed([4 << 16, 0x2_6000, 0x800, FALLS])],
    WEAK_KICKS[2],
    &[
        Also(Marked, &[Call(next_kick), ClearMark, Fly, Rise(9 << 16), Pull(FALLS)]),
        Call(go_by_stride),
        All(SLIDE),
    ],
    &[
        When(Falls, KICKS_END),
        When(NoMark, &[]),
        When(HighMark, &[ClearMark, When(IsWaiting, &[]), Voice(0x17)]),
        ClearMark,
        When(Is(is_not_last), &[]),
        Call(next_kick),
        Show(0x2B),
    ],
    &[When(Falls, KICKS_END)],
    &[When(Over, &[Stand])],
];
const KICKS_END: &[Do] = &[Call(end_kicks), LandWhole, Speed([0; 4]), Show(0x2C)];
fn next_kick(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[KICKS] += 1;
    Ok(false)
}
fn end_kicks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[KICKS] = 5;
    Ok(false)
}
/// The frame says how fast he goes.
fn go_by_stride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let speeds = match player.animation.frame.stride {
        0 => return Ok(false),
        1 => [2 << 16, 0],
        2 => [4 << 16, -0x8000],
        _ => [0, 0],
    };
    [player.motion.x, player.motion.more_x] = speeds.map(|speed| player.ahead(speed));
    Ok(false)
}

/// For some time, he moves in another way and all his blows are fast.
const FINAL_DESTRUCTION: Script =
    &[&[Call(move_loose)], &[Call(throw_loose)], &[Call(start_loose)]];
/// What he needs for it, in [`super::super::player::Doing::more`]: how long it still goes on, whether his next blow is low,
/// what he does, and which part of it, which punch it is and how soon the next one is the first one again.
const TIME: usize = 0;
const IS_LOW: usize = 1;
const NOW: usize = 2;
const STEP: usize = 3;
const PUNCH: usize = 4;
const AGAIN: usize = 5;

const STANDS: i16 = 0;
const BENDS: i16 = 2;
const WALKS: i16 = 4;
const JUMPS: i16 = 6;
const HITS: i16 = 0xA;

const RIGHT: u16 = 1;
const LEFT: u16 = 2;
const DOWN: u16 = 4;
const UP: u16 = 8;

fn start_loose(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How long, for each strength.
    const TIMES: [i16; 3] = [0x12C, 0x1A4, 0x258];
    match player.doing.more[NOW] {
        0 => {
            let time = TIMES[usize::from(player.last_strength / 2)];
            player.doing.more = [time, 0, 1, 0, 0, 0];
            player.has_hit = false;
            player.follow(scene, &[Spend, Threaten, ShowBy(0x1F)])
        }
        1 => {
            if player.animation.frame.stride != 0 {
                player.doing.more[NOW] = 2;
                player.doing.is_freezing = true;
                player.follow_one(scene, Flash)?;
            }
            player.follow(scene, &[Step])
        }
        _ => {
            player.follow(scene, &[Step])?;
            if player.animation.frame.stride == 0 {
                player.doing.more[NOW] = STANDS;
                player.doing.is_threat = false;
                player.follow(
                    scene,
                    &[Part(0), Unfreeze, StopOther([0, 2, 5]), Safe([0xA, 0xB, 0x10])],
                )?;
            }
            Ok(false)
        }
    }
}

fn has_run_out(player: &Player) -> bool {
    player.doing.more[TIME] <= 0
}

fn is_ended(player: &Player, scene: &Scene<'_>) -> bool {
    has_run_out(player) || scene.other.is_beaten()
}

fn presses(player: &Player) -> bool {
    player.pressed >> 8 & 0x77 != 0
}

/// He starts to do something, with one of the usual animations.
fn turn_to(
    player: &mut Player,
    scene: &mut Scene<'_>,
    now: [i16; 2],
    show: u8,
) -> Result<bool, DataError> {
    [player.doing.more[NOW], player.doing.more[STEP]] = now;
    player.show(scene.program, show)?;
    Ok(true)
}

fn move_loose(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TIME] -= 1;
    if player.doing.more[PUNCH] != 0 {
        player.doing.more[AGAIN] -= 1;
        if player.doing.more[AGAIN] == 0 {
            player.doing.more[PUNCH] = 0;
            player.has_hit = false;
        }
    }
    match player.doing.more[NOW] {
        STANDS => stay(player, scene),
        BENDS => bend(player, scene),
        WALKS => walk(player, scene),
        JUMPS => jump(player, scene),
        _ => hit(player, scene),
    }
}

fn stand(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if has_run_out(player) {
        return player.follow(scene, &[Stand]);
    }
    player.is_low = false;
    player.is_attacking = false;
    turn_to(player, scene, [STANDS, 0], 0)
}

fn crouch(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if has_run_out(player) {
        return player.follow(scene, &[Crouch]);
    }
    player.is_low = true;
    player.is_attacking = false;
    turn_to(player, scene, [STANDS, 4], 1)
}

/// What he can start while he stands, walks or goes down. Says whether he has.
fn starts(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if is_ended(player, scene) {
        player.follow(scene, &[Stand])?;
        return Ok(true);
    }
    if presses(player) {
        start_hit(player, scene)?;
        return Ok(true);
    }
    Ok(false)
}

fn starts_to_jump(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.raw & UP == 0 {
        return Ok(false);
    }
    player.is_low = false;
    player.harm.safe = 0;
    player.harm.safe_from_holds = 5;
    turn_to(player, scene, [JUMPS, 0], 0x10)
}

fn starts_to_bend(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.raw & DOWN == 0 {
        return Ok(false);
    }
    player.is_low = false;
    turn_to(player, scene, [BENDS, 0], 7)
}

fn starts_to_walk(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !matches!(player.raw & 0xF, RIGHT | LEFT) {
        return Ok(false);
    }
    start_walk(player, scene)
}

fn start_walk(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = player.raw & LEFT == 0;
    player.motion = Motion { x: 0x2_C000, more_x: 0, ..player.motion };
    let step = player.doing.more[STEP];
    turn_to(player, scene, [WALKS, step], 2)
}

fn holds_back(player: &Player) -> bool {
    player.raw & if player.looks_right { LEFT } else { RIGHT } != 0
}

fn stay(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[STEP] == 0 {
        let is_low = player.is_low;
        player.doing.more[STEP] = if is_low { 4 } else { 2 };
        player.show(scene.program, is_low.into())?;
        return Ok(true);
    }
    if player.doing.more[STEP] == 2 {
        player.is_low = false;
        if starts(player, scene)?
            || starts_to_bend(player, scene)?
            || starts_to_jump(player, scene)?
            || starts_to_walk(player, scene)?
        {
            return Ok(true);
        }
        return player.follow(scene, &[Step]);
    }
    player.is_low = true;
    if is_ended(player, scene) {
        return player.follow(scene, &[Stand]);
    }
    if holds_back(player) {
        player.looks_right ^= true;
        return Ok(true);
    }
    if starts(player, scene)? {
        return Ok(true);
    }
    if player.raw & DOWN == 0 {
        player.is_low = false;
        return turn_to(player, scene, [BENDS, 4], 4);
    }
    player.follow(scene, &[Step])
}

/// He goes down or up.
fn bend(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_going_up = player.doing.more[STEP] >= 4;
    if starts(player, scene)? || starts_to_jump(player, scene)? {
        return Ok(true);
    }
    let mark = player.animation.frame.mark;
    let is_down = player.raw & DOWN != 0;
    if is_going_up {
        player.doing.more[STEP] = 6;
        if is_down {
            return turn_to(player, scene, [BENDS, 0], mark + 7);
        }
        return if player.animation.is_over() {
            stand(player, scene)
        } else {
            player.follow(scene, &[Step])
        };
    }
    player.doing.more[STEP] = 2;
    if !is_down {
        if starts_to_walk(player, scene)? {
            return Ok(true);
        }
        return turn_to(player, scene, [BENDS, 4], mark + 4);
    }
    if player.animation.is_over() { crouch(player, scene) } else { player.follow(scene, &[Step]) }
}

fn go(player: &mut Player) {
    player.x += player.ahead(player.motion.x);
    player.motion.x += player.motion.more_x;
}

fn walk(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if starts(player, scene)? || starts_to_jump(player, scene)? || starts_to_bend(player, scene)? {
        return Ok(true);
    }
    if player.raw & (LEFT | RIGHT) == 0 {
        return stand(player, scene);
    }
    if holds_back(player) {
        start_walk(player, scene)?;
    }
    go(player);
    player.follow(scene, &[Step])
}

fn jump(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FALLS: i32 = -0x6400;
    let falls = |player: &mut Player| {
        go(player);
        player.move_straight();
        player.motion.y < 0 && player.row() <= (FLOOR >> 16) as i16
    };
    let step = player.doing.more[STEP];
    match step {
        0 => {
            if !player.animation.is_over() {
                return player.follow(scene, &[Step]);
            }
            player.is_low = false;
            player.is_in_air = true;
            player.harm.safe_from_holds = 0;
            let stick = player.raw & (LEFT | RIGHT);
            let (motion, show) = if stick == 0 {
                (Motion { x: 0, y: 0x6_E000, more_x: 0, more_y: FALLS }, 0x12)
            } else if holds_back(player) {
                (Motion { x: -0x4_8000, y: 0x7_2000, more_x: -0x500, more_y: FALLS }, 0x14)
            } else {
                (Motion { x: 0x3_8000, y: 0x7_0000, more_x: 0x500, more_y: FALLS }, 0x13)
            };
            player.motion = motion;
            turn_to(player, scene, [JUMPS, 2], show)
        }
        2 => {
            if falls(player) {
                player.follow(scene, &[Land, StopAttack])?;
                if presses(player) {
                    return start_hit(player, scene);
                }
                return turn_to(player, scene, [JUMPS, 4], 0x11);
            }
            if !presses(player) {
                return player.follow(scene, &[Step]);
            }
            player.doing.more[STEP] = 6;
            player.is_low = false;
            player.has_hit = false;
            player.last_strength = 0;
            player.follow(scene, &[Attack, Show(0x3A)])
        }
        4 => {
            if starts(player, scene)? {
                return Ok(true);
            }
            if !player.animation.is_over() {
                return player.follow(scene, &[Step]);
            }
            player.has_hit = false;
            if starts_to_bend(player, scene)? { Ok(true) } else { stand(player, scene) }
        }
        _ => {
            if !falls(player) {
                return player.follow(scene, &[Step]);
            }
            player.follow(scene, &[Land, StopAttack])?;
            turn_to(player, scene, [JUMPS, 4], 0x11)
        }
    }
}

fn start_hit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.doing.more[NOW], player.doing.more[STEP]] = [HITS, 0];
    player.last_strength = 0;
    player.doing.more[IS_LOW] = i16::from(player.raw & DOWN != 0);
    hit(player, scene)
}

/// One punch after another, or one while he is crouched.
fn hit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How long he has for the next punch.
    const SOON: i16 = 0x20;
    let is_low = player.doing.more[IS_LOW] != 0;
    if is_ended(player, scene) {
        return player.follow(scene, if is_low { &[Crouch] } else { &[Stand] });
    }
    player.is_low = is_low;
    if player.doing.more[STEP] == 0 {
        player.doing.more[STEP] = 2;
        player.is_attacking = true;
        player.is_low = false;
        if is_low {
            player.has_hit = false;
            return player.follow(scene, &[Show(0x36)]);
        }
        if core::mem::take(&mut player.has_hit) {
            player.doing.more[PUNCH] = (player.doing.more[PUNCH] + 1) & 3;
            player.doing.more[AGAIN] = SOON;
        } else {
            player.doing.more[PUNCH] = 0;
        }
        if player.raw & (LEFT | RIGHT) != 0 {
            player.looks_right = player.raw & LEFT == 0;
        }
        let punch = player.doing.more[PUNCH] as u8;
        player.show_from(scene.program, List::Third, 0x32 + punch)?;
        return Ok(true);
    }
    if player.animation.is_over() {
        return if is_low { crouch(player, scene) } else { stand(player, scene) };
    }
    if player.animation.frame.mark & 0x80 != 0 {
        follow_with_another(player, scene)?;
    }
    player.follow(scene, &[Step])
}

/// He goes on with another punch, or holds the other one after some of them with the stick down.
fn follow_with_another(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const HOLDS_AFTER: i16 = 2;
    if scene.other.is_beaten() || !presses(player) {
        return Ok(false);
    }
    let is_down = player.raw & DOWN != 0;
    player.doing.more[IS_LOW] = 0;
    if is_down {
        if player.doing.more[PUNCH] == HOLDS_AFTER && player.grab(scene, 0x61, Reach::Unguarded)? {
            [player.doing.more[NOW], player.doing.more[STEP]] = [0, 0];
            return player.follow(scene, &[Next]);
        }
        player.doing.more[IS_LOW] = 1;
    }
    scene.other.escape();
    player.doing.more[STEP] = 0;
    Ok(false)
}

/// He throws who he holds, and goes on.
fn throw_loose(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TIME] -= 1;
    match player.doing.more[NOW] {
        0 => {
            player.doing.more[NOW] = 1;
            player.follow(scene, &[Show(0x1D)])
        }
        1 => {
            if player.animation.frame.mark == 0 {
                return player.follow(scene, &[Step]);
            }
            player.doing.more[NOW] = 2;
            player.follow(scene, &[ClearMark, Throw(0x61)])
        }
        2 => {
            player.follow(scene, &[Step])?;
            if player.animation.frame.mark != 0 {
                player.doing.more[NOW] = 3;
                player.follow(scene, &[ClearMark, Turn])?;
            }
            Ok(false)
        }
        _ => {
            if player.animation.is_over() {
                if has_run_out(player) {
                    return player.follow(scene, &[Stand]);
                }
                [player.doing.more[NOW], player.doing.more[STEP]] = [STANDS, 0];
                player.has_hit = false;
                player.follow(scene, &[Part(0), StopAttack])?;
            }
            player.follow(scene, &[Step])
        }
    }
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        8 => THROW_TORNADO,
        0xA => GET_UP,
        0xC => RUFFIAN_KICK,
        0xE => THROW_STONE,
        0x10 => PROVOKE,
        0x14 => ANSWER,
        0x16 => &[ANSWER_WITH_BLOW, ANSWER_WITH_BLOW],
        0x18 => DEAD_END,
        0x1A => SUPER_KICKS,
        0x1C => FEINT,
        0x1E => FINAL_DESTRUCTION,
        _ => return None,
    })
}
