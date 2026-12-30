//! *Karin*.

use super::{
    super::{
        Action, Player,
        effects::LOW_DUST,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        special::{Special, weakest},
    },
    FINISH,
};
use crate::{DataError, alpha::character::word, rom::Memory};

// What she remembers: that this follows another move, and what she does after it.
const FOLLOWS: usize = 0;
const NEXT: usize = 1;

/// Whether another punch can be at once, which she still remembers in her next moves.
const IS_READY: usize = 0;

/// What can follow her rush, by the stick and the button (`$1FF`).
const NOTHING: i16 = 0;
const SECOND: i16 = 2;
const LOW_PUNCH: i16 = 4;
const KICK: i16 = 6;
const HIGH_COUNTER: i16 = 8;
const LOW_COUNTER: i16 = 0xA;
const LONG_PUNCH: i16 = 0xC;
const RISING_KICK: i16 = 0xE;
const SWEEP: i16 = 0x10;

const PUNCHES: u16 = 7;
const KICKS: u16 = 0x70;

/// How fast she goes, for each strength, and how she slows down.
const RUNS: Do = SlideBy(0x6_B136);
const RUNS_IN_AIR: Do = SlideBy(0x6_B1AE);
const RUNS_FARTHER: Do = SlideBy(0x6_B1EA);
const RUNS_LOW: Do = SlideBy(0x6_B226);

/// Goes to where she was going, slower each time until she stops, with some dust.
fn slide(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.motion.x != 0 {
        player.x = player.x.wrapping_add(player.motion.x);
        player.motion.x = player.motion.x.wrapping_add(player.motion.more_x);
        if (player.motion.x ^ player.motion.more_x) >= 0 {
            [player.motion.x, player.motion.more_x] = [0; 2];
        }
    }
    if player.motion.x != 0 && scene.asked.view.pictures & 7 == 0 {
        player.raise_dust(scene.program, LOW_DUST, 0, scene.random)?;
    }
    Ok(false)
}
/// The same, only after another move.
fn slide_after(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[FOLLOWS] != 0 { slide(player, scene) } else { Ok(false) }
}
/// It is worth less after another move.
fn gain(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.gain(if player.doing.more[FOLLOWS] != 0 { 1 } else { 3 });
    Ok(false)
}

/// She runs forward with a blow, and other moves can follow it.
const RUSH: Script = &[
    &[Next, Bind, Call(run), Gain(3), ROLL, RUNS, ShowBy(0x12)],
    GOES_ON,
    GOES_ON,
    &[When(Over, &[Stand]), Step, Call(slide_after)],
];
fn run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[FOLLOWS] = 1;
    Ok(false)
}
const GOES_ON: Part = &[
    Call(choose),
    Step,
    When(Over, &[Stand]),
    Also(Marked, &[Call(follow_with_another)]),
    Call(slide_after),
];
/// The first button says what follows.
fn choose(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() {
        return choose_alone(player, scene);
    }
    const BACK: u16 = 1;
    const FORWARD: u16 = 2;
    const DOWN: u16 = 4;
    const UP: u16 = 8;
    let buttons = player.pressed >> 8 & (PUNCHES | KICKS);
    if player.doing.more[NEXT] != NOTHING || buttons == 0 {
        return Ok(false);
    }
    let stick = player.input().held_by_look & 0xF;
    let moved = player.input().moved() >> 8;
    if buttons & PUNCHES != 0 {
        player.doing.more[NEXT] = match stick {
            BACK => HIGH_COUNTER,
            LOW_AND_FORWARD => LONG_PUNCH,
            FORWARD => LOW_PUNCH,
            _ => SECOND,
        };
        player.counts[IS_READY] = (player.animation.frame.stride != 0).into();
        player.last_strength = weakest(moved & PUNCHES);
    } else {
        player.doing.more[NEXT] = match stick {
            BACK => LOW_COUNTER,
            stick if stick & UP != 0 => RISING_KICK,
            stick if stick & DOWN != 0 => SWEEP,
            _ => KICK,
        };
        player.last_strength = weakest(moved >> 4 & PUNCHES);
    }
    Ok(false)
}
const LOW_AND_FORWARD: u16 = 6;

/// The computer thinks about it after some steps, again and again.
fn choose_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ANY: [i16; 32] = [
        SECOND,
        SECOND,
        SECOND,
        SECOND,
        SECOND,
        SECOND,
        SECOND,
        SECOND,
        LOW_PUNCH,
        LOW_PUNCH,
        LOW_PUNCH,
        KICK,
        KICK,
        KICK,
        SECOND,
        SWEEP,
        HIGH_COUNTER,
        HIGH_COUNTER,
        HIGH_COUNTER,
        LOW_COUNTER,
        LOW_COUNTER,
        LOW_COUNTER,
        SECOND,
        SWEEP,
        LONG_PUNCH,
        LONG_PUNCH,
        LONG_PUNCH,
        RISING_KICK,
        RISING_KICK,
        RISING_KICK,
        SECOND,
        SWEEP,
    ];
    if player.doing.more[NEXT] == NOTHING && goes_on_alone(player, scene)? {
        player.doing.more[NEXT] = ANY[usize::from(scene.random.roll() & 0x1F)];
        press_alone(player, scene);
    }
    Ok(false)
}
/// Whether it has waited, and dares to.
fn goes_on_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const DARES: u32 = 0x6_B65E;
    player.hold.count = player.hold.count.wrapping_sub(1);
    if player.hold.count != 0 {
        return Ok(false);
    }
    roll(player, scene)?;
    player.dares(scene, DARES)
}
fn press_alone(player: &mut Player, scene: &mut Scene<'_>) {
    player.last_strength = [0, 2, 4, 4][usize::from(scene.random.roll() & 3)];
    player.counts[IS_READY] = (player.animation.frame.stride != 0).into();
}

fn follow_with_another(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const LAST: u8 = 4;
    const LATE: u8 = 0x80;
    if player.counts[IS_READY] == 0 && player.animation.frame.mark & LATE != 0 {
        return Ok(false);
    }
    let next = core::mem::replace(&mut player.doing.more[NEXT], NOTHING);
    let is_last = matches!(player.action, Action::Special { part: LAST, .. });
    match next {
        NOTHING => Ok(false),
        SECOND if !is_last => {
            player.doing.more[FOLLOWS] = 1;
            player.follow(scene, &[Next, Gain(1), RUNS, ShowBy(0x15)])
        }
        SECOND | LOW_PUNCH => {
            player.doing.more[FOLLOWS] = 1;
            change(player, 6);
            player.follow_one(scene, RUNS)
        }
        HIGH_COUNTER | LOW_COUNTER => {
            player.doing.more[FOLLOWS] = 1;
            player.follow_one(scene, RUNS)?;
            change(player, 0xA);
            player.is_attacking = false;
            player.motion.x >>= 2;
            player.motion.more_x >>= 2;
            if next == HIGH_COUNTER {
                return player.follow_one(scene, Show(0xF));
            }
            player.follow(scene, &[Part(2), Show(0x10)])
        }
        _ => {
            change(
                player,
                match next {
                    KICK => 8,
                    LONG_PUNCH => 0x14,
                    RISING_KICK => 4,
                    _ => 0x16,
                },
            );
            Ok(false)
        }
    }
}
fn change(player: &mut Player, id: u8) {
    player.action = Action::Special { special: Special { id, is_super: false }, part: 0 };
    player.is_attacking = true;
}

/// A kick that goes up.
const RISES_KICKING: Script = &[
    &[Next, Bind, Call(gain), ShowBy(0x1E)],
    &[Step, When(NoMark, &[]), Next, Fly, LaunchPairsBy(0x6_A8B4)],
    &[Move, When(Rises, &[Step]), Next, ShowBy(0x21)],
    &[When(Stays, &[Step]), Next, Land, Unbind, ShowBy(0x24)],
    FINISH,
];

const FORGETS: Do = Call(forget_next);
fn forget_next(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[NEXT] = NOTHING;
    Ok(false)
}

const PUNCH: Script = &[
    &[Call(slide_after), Next, Bind, Call(gain), FORGETS, Call(show_punch)],
    &[Also(Marked, &[Unbind]), Call(slide_after), When(Playing, &[Step]), Stand],
];
fn show_punch(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let show = if player.doing.more[FOLLOWS] != 0 { 0x48 } else { 0x18 };
    player.follow_one(scene, ShowBy(show))
}

const KICKS_AHEAD: Script = &[
    &[Next, Bind, Fly, RUNS_IN_AIR, Call(gain), FORGETS, ShowBy(0x1B)],
    &[
        Call(slide),
        Also(GoesBack, &[StopAcross, Unbind]),
        Also(HasStride, &[NotInAir]),
        Also(Marked, &[Unbind]),
        When(Playing, &[Step]),
        Stand,
    ],
];

const WAITS_LOW: Part = &[Part(4), Bind, Call(gain), Call(remember::<true>), Show(0x10)];
/// The computer says it with its order.
fn starts_low(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_alone() && player.doing.is_other_way
}
/// She waits for a blow, high or low, and answers it.
const WAITS_FOR_BLOW: Script = &[
    &[
        When(Is(starts_low), WAITS_LOW),
        Part(4),
        Bind,
        Call(gain),
        Call(remember::<false>),
        Show(0xF),
    ],
    WAITS_LOW,
    &[Call(slide_after), When(Playing, &[Step]), Stand],
    &[Next, Call(stop_both), Light(0x68), Call(show_answer)],
    &[
        Also(Marked, &[Unbind]),
        Also(HasStride, &[ClearStride, Call(say_something)]),
        When(Playing, &[Step]),
        Stand,
    ],
];
/// She started it with a kick, or with a punch, if it follows nothing.
fn remember<const IS_KICK: bool>(
    player: &mut Player,
    _: &mut Scene<'_>,
) -> Result<bool, DataError> {
    if player.doing.more[FOLLOWS] == 0 {
        player.last_is_kick = IS_KICK;
    }
    Ok(false)
}
fn stop_both(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.stop = 0xE;
    scene.other.stop = 0x1A;
    Ok(false)
}
fn show_answer(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Show(if player.last_is_kick { 0x40 } else { 0x3F }))
}
/// It takes a number at random, which only the computer uses.
const ROLL: Do = Call(roll);
fn roll(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    // Until the computer thinks of what follows.
    player.hold.count = scene.random.roll() & 0xF;
    Ok(false)
}
fn say_something(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    // One of four things that she says.
    const VOICES: u32 = Memory::encrypted(0x6_AB5A);
    let voice = word(scene.program, VOICES + u32::from(scene.random.roll() & 6))?;
    player.follow_one(scene, Voice(voice as u8))
}

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, Attack, NotLow, Times(9), Show(0xB)],
    &[When(NoMark, &[Step]), ClearMark, When(IsLeft, &[Step]), Next, Show(0x29)],
    &[When(Over, &[Stand]), Step],
];

/// After guarding.
const ANSWER: Script = &[
    &[When(NoMark, &[Step]), Next, ClearMark, Shine, Dust(LOW_DUST, 0), STRIDES],
    &[When(Playing, &[Step, STRIDES]), Next, Call(show_after_guard), STRIDES],
    &[When(Playing, &[Step, STRIDES]), Stand],
];
fn show_after_guard(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow_one(scene, Show(if player.last_is_kick { 0xE } else { 0xD }))
}
/// She appears ahead when the frame says it.
const STRIDES: Do = Call(go_by_stride);
fn go_by_stride(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.dash(player.animation.frame.stride.into());
    player.follow_one(scene, ClearStride)
}

/// She runs with a blow low.
const SWEEPS: Script = &[
    &[RUNS_LOW, Next, Low, Bind, Gain(1), FORGETS, ShowBy(0x3C)],
    &[Also(Marked, &[Unbind]), Call(slide_after), When(Playing, &[Step]), Crouch],
];

/// A longer punch, and another one if she presses again.
const AGAIN: usize = 1;
const LONG_PUNCHES: Script = &[
    &[Next, Bind, ROLL, RUNS_FARTHER, Call(gain), FORGETS, ShowBy(0x2A)],
    &[
        Call(ask_again),
        Call(slide),
        When(Is(goes_again), &[Next, Bind, RUNS_FARTHER, FORGETS, ShowBy(0x2D)]),
        When(Playing, &[Step]),
        Stand,
    ],
    &[Also(Marked, &[Unbind]), Call(slide), When(Playing, &[Step]), Stand],
];
fn ask_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() {
        if player.doing.more[AGAIN] == 0 && goes_on_alone(player, scene)? {
            player.doing.more[AGAIN] = 1;
            press_alone(player, scene);
        }
        return Ok(false);
    }
    if player.doing.more[AGAIN] == 0 && player.pressed >> 8 & PUNCHES != 0 {
        player.doing.more[AGAIN] = 1;
        player.counts[IS_READY] = (player.animation.frame.stride != 0).into();
        player.last_strength = weakest(player.input().moved() >> 8 & PUNCHES);
    }
    Ok(false)
}
fn goes_again(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let mark = player.animation.frame.mark as i8;
    player.doing.more[AGAIN] != 0 && (mark > 0 || mark < 0 && player.counts[IS_READY] != 0)
}

/// She holds the other one, hurts them twice and throws them.
const HOLDS: Script = &[
    &[BY_STRIDE, Next, Bind, Gain(1), Show(0)],
    &[
        BY_STRIDE,
        When(Playing, &[Step]),
        GrabWith(Reach::Floor, 0x65, &[Part(6), Wait(2), Show(0x27)]),
        Next,
        Show(1),
    ],
    FINISH,
    &[
        BY_STRIDE,
        When(NoMark, &[Step]),
        When(LowMark, &[ClearMark, Tick, Hurt(0x64), Step]),
        When(IsWaiting, &[Step]),
        Next,
        Show(0x28),
    ],
    &[BY_STRIDE, When(NoMark, &[Step]), Part(4), ThrowWith(0x65), Unbind],
];
const BY_STRIDE: Do = Put(Place::ByStride);

const SAFE: Do = SafeFromHolds(8);
const FREEZES: Part = &[SAFE, Also(Marked, &[Next, Freeze]), Step];
const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// The same punch, many times.
const SUPER_PUNCHES: Script = &[
    &[Next, SAFE, Spend, Threaten, RUNS_SLOWLY, ShowBy(0x30)],
    FREEZES,
    &[Also(NoMark, &[Next, All(GO), Safe([5, 0x10, 0x1C])]), Step],
    &[Step, Also(Marked, &[RUNS_SLOWLY]), When(Over, &[Stand]), Call(slide)],
];
const RUNS_SLOWLY: Do = SpeedAcross([0x3_8000, -0x1800]);

const SUPER_KICK: Script = &[
    &[Next, SAFE, Spend, Threaten, ShowBy(0x36)],
    FREEZES,
    &[Also(NoMark, &[Next, All(GO), Safe([4, 8, 0xC]), Fly, LaunchPairsBy(0x6_ADDC)]), Step],
    &[Move, When(Rises, &[Step]), Next, StopAcross],
    &[When(Stays, &[Step]), Next, LandQuietly, Unbind, ShowBy(0x39)],
    &[When(Over, &[Stand]), Step],
];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        2 => RUSH,
        4 => RISES_KICKING,
        6 => PUNCH,
        8 => KICKS_AHEAD,
        0xA => WAITS_FOR_BLOW,
        0xC => PROVOKE,
        0xE => ANSWER,
        0x10 => SUPER_PUNCHES,
        0x12 => SUPER_KICK,
        0x14 => LONG_PUNCHES,
        0x16 => SWEEPS,
        0x18 => HOLDS,
        _ => return None,
    })
}
