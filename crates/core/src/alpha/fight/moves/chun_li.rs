//! *Chun-Li*.

use super::{
    super::{
        Action, FLOOR, Player,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class},
    },
    END, FINISH, RECOVER, SLIDE,
};
use crate::{
    DataError,
    alpha::character::{List, Style},
    rom::Memory,
};

const BALL: Cast = Cast { fades: [2, 2], ..Cast::new(4, 0, 0xA) };
/// It is as big as what is seen around her, and stays there.
const BIG_BALL: Cast = Cast { hits: [0xFF; 3], class: Class::HeavyWeak, ..Cast::new(0x15, 0, 0) };

const FRAME_BYTES: u32 = 0x14;

/// Many kicks, for as long as she presses buttons for them.
const KICKS: Script = &[
    &[Next, Bind, GainBy(3), ShowByLevel(9)],
    &[When(NoMark, &[Step]), Next, Wait(0xF), Call(kick_again)],
    &[Call(kick_again)],
    RECOVER,
];
fn kick_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The kicks have to be faster to change to a stronger one: how many steps are left at most.
    const SOONER: [u8; 3] = [0, 3, 6];
    const TIME: u8 = 0xF;
    const END: &[Do] = &[Next, Unbind, ShowByLevel(0xA)];
    if player.is_beaten() || scene.other.is_beaten() {
        return player.follow(scene, END);
    }
    if scene.other.harm.wall != 0 {
        scene.other.harm.wall = 0;
        scene.other.harm.is_out = true;
    }
    if player.animation.steps == 1 && player.animation.frame.stride != 0 {
        player.animation.frame.stride = 0;
        player.doing.weakness = 0;
    }
    let pressed = player.input().pressed >> 12 & 7;
    let strength = pressed.trailing_zeros() as usize;
    if strength < SOONER.len() && SOONER[strength] < player.hold.count {
        player.hold.count = TIME;
        let strength = 2 * strength as u8;
        if strength != player.last_strength {
            player.last_strength = strength;
            let same = u32::from(player.animation.frame.mark);
            player.follow_one(scene, ShowByLevel(9))?;
            return player.show_frame_at(scene.program, same);
        }
        return player.follow_one(scene, Step);
    }
    player.follow(scene, &[Tick, When(IsWaiting, &[Step]), All(END)])
}

/// Two kicks forward.
const TWO_KICKS_FORWARD: Part = &[
    When(Marked, &[Next, NotInAir, Step]),
    Also(GoesBack, &[StopAcross]),
    Also(HasSlowed, &[]),
    Step,
];
const TWO_KICKS: Script = &[
    &[Next, Bind, GainBy(5), LaunchPairsBy(0x3_CA16), Fly, ShowByLevel(0x29)],
    TWO_KICKS_FORWARD,
    &[When(Marked, &[Step]), Next, Fly, Call(go_as_fast_as_up), Step],
    TWO_KICKS_FORWARD,
    END,
];
/// The second kick is another one after it touches (`0x3D96E`).
pub(super) fn go_on_after_hit(player: &mut Player, program: &Memory) -> Result<(), DataError> {
    let Action::Special { special, part } = player.action else { return Ok(()) };
    if (special.is_super, special.id, part) == (true, 0x10, 8) {
        // The light around her does not stop.
        player.hold.count = player.hold.count.saturating_sub(1);
        return Ok(());
    }
    let is_this = special.id == 2 && !special.is_super;
    if !is_this || player.character.style == Style::X || !core::mem::take(&mut player.has_hit) {
        return Ok(());
    }
    let index = if player.was_guarded { 0x2A + player.last_strength } else { 0x2F };
    player.show_from(program, List::Third, index)
}
/// The speed that was for going up is now for going forward.
fn go_as_fast_as_up(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead(player.motion.y);
    player.motion.more_x = player.ahead(player.motion.more_y);
    Ok(false)
}

// How she turns: what is left for the next frame and how much less it is each time, in steps with eight bits of
// fraction, the slowest, how many steps it goes on as fast as it can, the frame, and the steps that it has left.
const LEFT: usize = 0;
const LESS: usize = 1;
const SLOWEST: usize = 2;
const FAST: usize = 3;
const FRAME: usize = 4;
const STEPS: usize = 5;

/// Kicks upside down, turning around.
const TURNING_KICKS: Script = &[
    &[
        When(IsUp, &[Part(0xC), Bind, GainBy(5), Call(rise_more), ShowByLevel(0x25)]),
        Next,
        Bind,
        GainBy(5),
        Call(forget_hit),
        ShowByThree(0x1C),
    ],
    &[
        When(Playing, &[Step]),
        Next,
        Fly,
        Call(start_turning),
        Speed([0x3_8000, 4 << 16, 0, -0x6000]),
        Call(show_turn),
    ],
    &[Call(space_hits), Move, Also(Falling, &[StopUp, Pull(0)]), Call(turn_faster)],
    &[Call(space_hits), Move, Call(turn_fast)],
    &[Call(space_hits), Move, Call(end_turning), Call(turn_slower)],
    &[Also(Marked, &[NotInAir, ClearMark]), All(END)],
    &[
        When(Playing, &[When(Lands, LAND_TURNING), Step]),
        Next,
        Call(start_turning_in_air),
        ShowByLevel(0x26),
    ],
    &[When(Lands, LAND_TURNING), When(Playing, &[Step]), Call(turn_in_air)],
    &[When(Lands, &[Next, Turn, Land, Show(0x2D)]), Step],
    END,
];
const LAND_TURNING: &[Do] = &[Part(0x12), Turn, Land, Show(0x2C)];

fn rise_more(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.y += if player.motion.y > 6 << 16 { 0x8000 } else { 2 << 16 };
    Ok(false)
}
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
/// It cannot hit for a while after each hit.
fn space_hits(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const AFTER: [u8; 3] = [0xA, 0xE, 0xC];
    player.doing.misses = player.doing.misses.saturating_sub(1);
    if player.has_hit && !player.was_guarded {
        player.has_hit = false;
        player.doing.misses = AFTER[usize::from(player.last_strength / 2)];
    }
    Ok(false)
}
fn start_turning(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const TIMES: u32 = Memory::encrypted(0x3_CBCC);
    let at = TIMES + 4 * u32::from(player.last_strength);
    let read = |index: u32| {
        let address = at + 2 * index;
        scene.program.i16(address).ok_or(DataError { address })
    };
    let first = read(0)?;
    player.doing.more = [first, read(1)?, first, read(2)?, 0, 0];
    Ok(false)
}
/// Shows the frame of the turn, for as many steps as it says.
fn show_turn(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[STEPS] = player.doing.more[LEFT] >> 8;
    let frame = player.doing.more[FRAME] as u32;
    player.follow_one(scene, ShowByThree(0x1D))?;
    player.show_frame_at(scene.program, frame * FRAME_BYTES)
}
/// Whether another frame has to be seen.
fn turns(player: &mut Player) -> bool {
    let more = &mut player.doing.more;
    more[STEPS] -= 1;
    if more[STEPS] != 0 {
        return false;
    }
    more[FRAME] = (more[FRAME] + 1) & 7;
    true
}
fn turn_faster(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The least that a frame is seen.
    const LEAST: i16 = 0x100;
    if !turns(player) {
        return Ok(true);
    }
    let more = &mut player.doing.more;
    more[LEFT] -= more[LESS];
    if more[LEFT] as u16 <= LEAST as u16 {
        more[LEFT] = LEAST;
        player.follow_one(scene, Next)?;
    }
    show_turn(player, scene)
}
fn turn_fast(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[FAST] -= 1;
    if player.doing.more[FAST] == 0 {
        player.follow(scene, &[Next, Wait(0xC)])?;
    }
    if turns(player) { show_turn(player, scene) } else { Ok(true) }
}
fn turn_slower(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !turns(player) {
        return Ok(true);
    }
    let more = &mut player.doing.more;
    more[LEFT] = (more[LEFT] + more[LESS]).min(more[SLOWEST]);
    show_turn(player, scene)
}
fn end_turning(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.hold.count.wrapping_sub(1);
    if player.hold.count <= 0x7F {
        return Ok(false);
    }
    if player.row() <= (FLOOR >> 16) as i16 {
        player.follow(scene, &[Next, Lower, WholeRow, ShowByThree(0x1E)])?;
        return Ok(true);
    }
    player.follow(scene, &[Rise(-4 << 16), Pull(-0x6000)])
}
fn start_turning_in_air(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const TIMES: [u8; 3] = [1, 1, 2];
    player.doing.times = TIMES[usize::from(player.last_strength / 2)];
    player.motion.more_x = 0;
    player.motion.x = match player.motion.x >> 16 {
        0 => player.ahead(0x1_8000),
        speed => 0x3_8000 * speed.signum(),
    };
    Ok(false)
}
fn turn_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow(scene, &[When(IsLastTime, &[Next, Show(0x2B)]), ShowByLevel(0x26)])
}

/// Nothing hits the other one after it: it changes how both are placed.
const STEP_FORWARD: Script = &[
    &[Next, Bind, GoBy(0x3_CEBA), GainBy(5), ShowBy(0x30)],
    &[When(Over, &[Stand]), Also(Marked, &[GoAcross]), Step],
];

const THROW_BALL: Script = &[
    &[Next, Bind, GainBy(3), ShowBy(0x10)],
    &[Step, When(NoMark, &[]), Next, Wait(5), Cast(&BALL)],
    &[Also(WaitEnds, &[Unbind]), All(RECOVER)],
];

/// Turns over, and hits with the heel.
const HEEL: Script = &[
    &[
        Next,
        Bind,
        GainBy(7),
        Dash(0x18),
        Call(forget_hit),
        LaunchPairsBy(0x3_D0EA),
        Call(count_hits),
        ShowByLevel(0x13),
    ],
    &[When(Marked, &[Call(hits_enough), Step]), Next, Fly, Call(hits_enough), Step],
    &[
        All(SLIDE),
        MoveStraight,
        Also(Falling, &[Pull(-0x4800)]),
        When(HasFallenDown, &[Next, Land, StopAttack, Unbind, ShowByLevel(0x14)]),
        Call(hits_enough),
        Step,
    ],
    RECOVER,
];
fn count_hits(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.last_strength / 2 + 1;
    Ok(false)
}
/// It cannot hit more than some times.
fn hits_enough(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if core::mem::take(&mut player.has_hit) {
        player.hold.count = player.hold.count.wrapping_sub(1);
        if player.hold.count == 0 {
            player.doing.misses = 1;
        }
    }
    Ok(false)
}

const SUPER_KICKS: Script = &[
    &[Next, Wait(4), Spend, Threaten, LaunchPairsBy(0x3_D210), ShowBy(0x19)],
    &[When(Waits, &[]), Next, Wait(0x35), Freeze],
    &[When(Waits, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([9, 0xD, 0x16])],
    &[Call(slow_down), Also(Marked, &[ClearMark, Call(go_as_fast_as_up)]), All(END)],
];
fn slow_down(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.motion.x != 0 {
        player.x = player.x.wrapping_add(player.motion.x);
        player.motion.x -= player.motion.more_x;
        if (player.motion.x > 0) != player.looks_right {
            player.motion.x = 0;
        }
    }
    Ok(false)
}

const SUPER_HEEL: Script = &[
    &[Next, Spend, Threaten, Dash(0x18), ShowByLevel(0x1C)],
    &[Step, When(NoStride, &[]), Next, Freeze],
    &[Step, When(HasStride, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([5, 9, 0xE])],
    &[When(Marked, &[Step]), Next, Fly, LaunchPairsBy(0x3_D3BC), Step],
    &[
        All(SLIDE),
        MoveStraight,
        When(Playing, &[Step]),
        Also(Falling, &[Pull(-0x6000)]),
        When(HasFallenDown, &[Next, Land, StopAttack, ShowByLevel(0x1D)]),
        Step,
    ],
    END,
];

const SUPER_BALL: Script = &[
    &[Next, Spend, Threaten, Show(0x22)],
    &[Step, When(NoMark, &[]), Next, Freeze],
    &[Step, When(Marked, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([8, 0xC, 0x10])],
    &[When(Playing, &[Step]), Next, Cast(&BIG_BALL), ShowByLevel(0x23), Call(wait_for_light)],
    &[When(Waits, &[]), When(Over, &[Next, ShowByLevel(0x24)]), Hurry, Step, Call(wait_for_light)],
    END,
];
/// Each frame is seen for as long as the light around her.
fn wait_for_light(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The place of the number of the light in the frame.
    const LIGHT: u32 = 0x13;
    let address = player.animation.frame.address + LIGHT;
    let light = scene.program.u8(address).ok_or(DataError { address })?;
    player.hold.count = if light <= 3 { 5 } else { 6 };
    Ok(false)
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, Show(8)], FINISH];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => KICKS,
        2 => TWO_KICKS,
        4 => TURNING_KICKS,
        6 => STEP_FORWARD,
        8 => THROW_BALL,
        0xA => HEEL,
        0xC => SUPER_KICKS,
        0xE => SUPER_HEEL,
        0x10 => SUPER_BALL,
        0x12 => PROVOKE,
        // After guarding.
        0x14 | 0x16 => &[END],
        _ => return None,
    })
}
