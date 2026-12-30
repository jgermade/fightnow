//! *Dan*.

use super::{
    super::{
        Player,
        glow::glows,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, SMALL_WAVE},
    },
    ACROSS, FALLS, FINISH, SLIDE, is_down,
};
use crate::{
    DataError,
    alpha::character::{Style, Way},
};

/// What he counts: whether his next punch is the good one, his moves since the last one, and whether there has been
/// one.
const IS_READY: usize = 0;
const MOVES: usize = 1;
const HAS_BEEN: usize = 2;
fn count(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    count_move(player);
    Ok(false)
}
/// Each so many moves and blows, his next punch that goes up cannot be hit (`0x4B760`).
pub(super) fn count_move(player: &mut Player) {
    const FIRST: u8 = 0x17;
    const OTHERS: u8 = 0xF;
    let counts = &mut player.counts;
    counts[MOVES] = counts[MOVES].wrapping_add(1);
    counts[IS_READY] = 0;
    if counts[MOVES] == if counts[HAS_BEEN] == 0 { FIRST } else { OTHERS } {
        *counts = [1, 0, 1];
    }
}
const START: &[Do] = &[Next, Call(count), Bind];
const START_SUPER: &[Do] = &[Next, Call(count), Spend, Threaten];
const FREEZE: Part = &[Also(Marked, &[Next, Freeze]), Step];

const RISING_PUNCH: Script = &[
    &[All(START), Gain(9), Call(be_safe), LaunchAllBy(0x4_B682), ShowBy(4)],
    &[Also(NoMark, &[Next, Fly, Safe([0; 3]), Glow(glows::NONE)]), Step],
    &[MoveStraight, Also(HasSlowed, &[Next]), Step],
    &[When(TouchesStraight, LANDS), When(Marked, &[]), Step],
    &[When(Over, &[Stand]), SafeFromHolds(5), AllowBlows, Step],
];
const LANDS: Part = &[Next, LandAsIs, StopAttack, Unbind, Step];
fn be_safe(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if core::mem::take(&mut player.counts[IS_READY]) != 0 {
        player.harm.safe = 0xFF;
        player.glow.kind = glows::RECOVERS;
    }
    Ok(false)
}

const THROW: Script = &[
    &[All(START), Gain(5), ShowBy(7)],
    &[Step, When(NoMark, &[]), Next, Wait(5), Cast(&WAVE)],
    &[
        When(Over, &[Stand]),
        When(IsWaiting, &[Also(HasWaited, &[Unbind, AllowBlows]), Step]),
        AllowBlows,
        Step,
    ],
];
const WAVE: Cast = Cast::new(SMALL_WAVE, 0, 0xA);
const SUPER_WAVE: Cast = Cast {
    variant: 2,
    hits: [2, 3, 4],
    damage: [0xB, 0xD, 0xF],
    fades: [8, 0],
    ..Cast::new(SMALL_WAVE, 6, 0)
};

const COUNTED: Script =
    &[&[When(Over, &[Stand]), Also(Marked, &[ClearMark, Shine, Call(count)]), Step]];

/// The kick that jumps.
const JUMPING_KICK: Script = &[
    &[All(START), Gain(6), ShowBy(0xA)],
    &[Also(NoMark, &[Next, Fly, WholeRow, LaunchPairsBy(0x4_B978)]), Step],
    &[Move, When(Is(is_down), LANDS_FROM_KICK), Step],
    &[When(Over, &[Crouch]), AllowBlows, Step],
];
const LANDS_FROM_KICK: &[Do] = &[Part(6), LandAsIs, Unbind, Low, Show(0x10)];
const KICK_IN_AIR: Script = &[
    &[All(START), Gain(6), Call(kick_in_air), ShowBy(0x27)],
    &[Move, When(Is(is_down), LANDS_FROM_KICK), Step],
    JUMPING_KICK[2],
    JUMPING_KICK[3],
];
/// It adds to how he was going, or takes from it if he jumped back.
fn kick_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let mut before = player.motion;
    player.follow_one(scene, LaunchPairsBy(0x4_C436))?;
    if player.way == Way::Back {
        before.x >>= 1;
        player.motion.x = -player.motion.x;
        player.motion.more_x = -player.motion.more_x;
    }
    player.motion.x += before.x;
    player.motion.more_x += before.more_x;
    Ok(false)
}

const SUPER_THROW: Script = &[
    &[All(START_SUPER), Show(0x11)],
    &[Also(HasStride, &[Next, Freeze]), Step],
    &[Step, When(HasStride, &[]), Next, Unfreeze, Safe([2, 4, 6])],
    &[
        Step,
        When(Over, &[Stand]),
        When(HasStride, &[]),
        When(NoMark, &[]),
        ClearStride,
        ClearMark,
        Cast(&SUPER_WAVE),
    ],
];

const LONG_WAIT: Script = &[
    &[Also(Marked, &[Next, ClearMark, Shine, Call(count), Wait(0x40)]), Step],
    &[When(HasWaited, &[Stand]), Step],
];

const SUPER_PUNCH: Script = &[
    &[All(START_SUPER), GoBy(0x4_BC42), Slow(-0x8000), ShowBy(0xD)],
    FREEZE,
    &[
        Step,
        When(Marked, &[]),
        Also(IsFreezing, &[Unfreeze, StopOther([0, 2, 5]), Safe([5, 7, 9])]),
        Also(HasSlowed, &[Next, StopAcross]),
    ],
    &[Step, When(HighMark, &[Next, Rise(9 << 16), Pull(FALLS)]), All(SLIDE)],
    &[When(Marked, &[Step]), Fly, When(RisesStraight, &[Step]), Next, Step],
    &[When(TouchesStraight, &[Next, LandAsIs, StopAttack, Step]), When(Marked, &[]), Step],
    FINISH,
];

const PROVOKE: Script = &[
    &[All(START), Wait(0x48), Attack, NotLow, Call(show_provoke)],
    &[When(HasWaited, &[StandOrCrouch]), Step],
];
fn is_x(player: &Player) -> bool {
    player.character.style == Style::X
}
fn show_provoke(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_x = is_x(player);
    player.is_attacking = is_x;
    player.is_low = if player.is_alone() { player.doing.is_other_way } else { scene.asked.down };
    player.gain(if player.is_low { 3 } else { 4 });
    let first = if is_x { 0x23 } else { 0x1B };
    player.follow_one(scene, Show(first + u8::from(player.is_low)))
}
const PROVOKE_IN_AIR: Script =
    &[&[All(START), Attack, Call(show_provoke_in_air), COMES_DOWN], &[Step, COMES_DOWN]];
const COMES_DOWN: Do = When(Sinks, &[Land, Face, StopAttack, LandAsUsual]);
fn show_provoke_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_x = is_x(player);
    player.is_attacking = is_x;
    player.follow_one(scene, Show(if is_x { 0x25 } else { 0x1D }))
}

/// He rolls, forward or back, and provokes them.
const ROLL: Script = &[
    &[All(START), Fly, NotLow, SpeedAcross([4 << 16, 0]), Show(0x12)],
    &[
        When(Playing, &[Step, When(NoMark, &[]), GoAcross]),
        Next,
        NotInAir,
        Wait(0x48),
        Face,
        Gain(5),
        When(IsStyle(Style::X), &[Show(0x30)]),
        Show(0x14),
    ],
    &[When(HasWaited, &[Stand]), Step],
    &[Part(2), Call(count), Bind, Fly, NotLow, SpeedAcross([-3 << 16, 0]), Show(0x13)],
];

const SUPER_KICKS: Script = &[
    &[All(START_SUPER), ShowBy(0x15)],
    FREEZE,
    &[Step, When(Marked, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([4, 6, 8])],
    &[Step, When(NoMark, &[]), Next],
    &[
        Step,
        When(Mark(2), &[]),
        When(Marked, &[]),
        Next,
        Fly,
        LaunchBy(0x4_C0DC),
        Rise(9 << 16),
        Slow(-0x8000),
        Pull(FALLS),
    ],
    &[When(GoesBack, &[Next, Step]), MoveStraight, ACROSS, Step],
    &[When(TouchesStraight, &[Next, LandAsIs, StopAttack, Step]), When(Marked, &[]), Step],
    FINISH,
];

/// He rolls and provokes them many times. It takes a level.
const PROVOKE_A_LOT: Script = &[
    &[All(START), Call(pay), Threaten, StopAttack, Low, Show(3)],
    &[Also(Marked, &[Next, Freeze, Wait(0x32)]), Step],
    &[Step, When(HasWaited, &[Next, Call(start_provoking), Unfreeze])],
    JUMP_AGAIN,
    PROVOKE_AGAIN,
    JUMP_AGAIN,
    PROVOKE_AGAIN,
    JUMP_AGAIN,
    PROVOKE_AGAIN,
    JUMP_AGAIN,
    PROVOKE_AGAIN,
    JUMP_AGAIN,
    PROVOKE_AGAIN,
    JUMP_AGAIN,
    &[When(Playing, GO_BY_MARK), Next, NotInAir, Wait(0x30), Low, Show(0x1F)],
    &[Step, When(NoMark, &[]), Next, Fly, NotLow, Speed([0x1_C000, 8 << 16, 0, -0x5000])],
    &[
        Move,
        When(Is(is_down), &[Next, LandAsIs, Wait(0x70), Face, Weaken(2), Show(0x20)]),
        When(Marked, &[]),
        Step,
    ],
    &[When(HasWaited, &[Stand]), Step],
];
const JUMP_AGAIN: Part =
    &[When(HasWaited, &[Next, Fly, NotLow, SpeedAcross([3 << 16, 0]), Show(0x21), Step]), Step];
const PROVOKE_AGAIN: Part = &[
    When(Playing, GO_BY_MARK),
    When(Is(has_ended), &[Crouch]),
    Next,
    NotInAir,
    NotLow,
    Face,
    Call(wait_again),
    Show(0x1E),
];
const GO_BY_MARK: &[Do] = &[Also(Marked, &[GoAcross]), Step];
/// How many times he has provoked them.
const TIMES: usize = 0;
fn pay(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const LEVEL: u8 = 0x30;
    player.meter = player.meter.saturating_sub(LEVEL);
    player.last_strength = 0;
    Ok(false)
}
fn start_provoking(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TIMES] = 0;
    player.hold.count = 1;
    Ok(false)
}
fn wait_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How long he waits, and what he says (`0x4C2AE`).
    const TAUNTS: [(u8, u8); 5] =
        [(0x30, 0x11), (0x30, 0xF), (0x30, 0x14), (0x30, 0x12), (0x60, 0xB)];
    let (steps, voice) = TAUNTS[player.doing.more[TIMES] as usize];
    player.hold.count = steps;
    player.doing.more[TIMES] += 1;
    player.follow_one(scene, Voice(voice))?;
    Ok(false)
}
fn has_ended(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.is_beaten() || scene.other.is_beaten()
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_PUNCH,
        2 => THROW,
        4 => COUNTED,
        6 => JUMPING_KICK,
        8 => SUPER_THROW,
        0xA => LONG_WAIT,
        0xC => SUPER_PUNCH,
        0xE => PROVOKE,
        0x12 => PROVOKE_IN_AIR,
        0x14 => ROLL,
        0x16 => SUPER_KICKS,
        0x18 => PROVOKE_A_LOT,
        0x1A => KICK_IN_AIR,
        0x1C => super::dan_alone::PROVOKE_WITH_ALL,
        _ => return None,
    })
}
