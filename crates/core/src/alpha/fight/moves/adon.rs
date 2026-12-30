//! *Adon*.

use super::{
    super::{
        Action, Player, View,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        special::Special,
    },
    ACROSS, END, RECOVER, is_down,
};
use crate::{DataError, alpha::character::Way};

/// The mark of the frames that stay until he is on the floor.
const STAYS: u8 = 2;

const RISING_KICK: Script = &[
    &[Next, Bind, LaunchPairsBy(0x3_E37E), Gain(9), ShowBy(2)],
    &[Step, When(NoMark, &[]), Next, Fly],
    &[ACROSS, MoveStraight, Also(Falling, &[Next]), Step],
    &[
        Call(fall_faster),
        ACROSS,
        Also(TouchesStraight, &[Next, Land, Unbind]),
        When(HighMark, &[]),
        Step,
    ],
    RECOVER,
];
fn fall_faster(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.more_y -= 0x2000;
    Ok(false)
}

const TURNING_KICK: Script = &[
    &[Next, Bind, LaunchPairsBy(0x3_E48C), Gain(7), ShowBy(0xC)],
    &[Step, When(Marked, &[]), Next, Fly],
    &[MoveStraight, Also(HasSlowed, &[Next]), Step],
    &[Also(TouchesStraight, &[Next, Land, Unbind]), When(Marked, &[]), Step],
    RECOVER,
    // After one of his super combos.
    &[Also(HighMark, &[Shine, Part(2), Speed([0xA_0000, 8 << 16, -0x8000, -0x6000])]), Step],
];

/// How far the edges of the view are.
const WIDTH: i32 = (View::WIDTH as i32) << 16;

/// Goes to the edge that he does not look at, and from there to the other one.
const WALL_KICK: Script = &[
    &[Next, Bind, Gain(2), Call(go_to_edge), ShowByLevel(5)],
    &[Step, When(Marked, &[]), Next, Fly, Goes(Way::Back), Call(look_at_view)],
    &[
        Call(go_with_view),
        When(Falls, WALL_KICK_LANDS),
        When(Is(is_at_edge), &[Next, ShowByLevel(6)]),
        When(Marked, &[]),
        Step,
    ],
    &[
        Call(stay_at_edge),
        When(Marked, &[Step]),
        Next,
        Goes(Way::Forward),
        Speed([0; 4]),
        LaunchBy(0x3_E6B0),
        Step,
    ],
    &[ACROSS, When(TouchesStraight, WALL_KICK_LANDS), Step],
    &[When(HasFlags, &[SaveOther, Crouch]), AllowBlows, Step],
];
const WALL_KICK_LANDS: &[Do] = &[Part(0xA), Lower, WholeRow, NotInAir, Unbind, SayLand, Show(0xB)];

fn go_to_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let far = edge(player, scene).wrapping_sub(player.x);
    player.follow(scene, &[Rise(9 << 16), Pull(-0x6000)])?;
    player.motion.x = far >> 5;
    player.motion.more_x = 0;
    Ok(false)
}
fn edge(player: &Player, scene: &Scene<'_>) -> i32 {
    (i32::from(scene.view.x) << 16) + if player.looks_right { 0 } else { WIDTH }
}
fn look_at_view(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[0] = scene.view.x;
    Ok(false)
}
fn go_with_view(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let more = scene.view.x - player.doing.more[0];
    player.x += i32::from(more) << 16;
    look_at_view(player, scene)
}
fn is_at_edge(player: &mut Player, _: &mut Scene<'_>) -> bool {
    /// He has to be this high, unless he goes down.
    const HIGH: i16 = 0x90;
    let is_ready = player.motion.y < 0 || player.row() > HIGH;
    is_ready && player.edge.is_some()
}
fn stay_at_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = edge(player, scene);
    Ok(false)
}

/// Some jumps with kicks, one more with all the meter.
const SUPER_KICKS: Script = &[
    &[Next, Spend, Threaten, Speed([5 << 16, 0x8_8000, 0, -0x9000]), Call(pull_more), ShowBy(0xF)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Step, When(Marked, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([0xE, 0x15, 0x1C])],
    LEAVES,
    COMES_DOWN,
    LEAVES,
    COMES_DOWN,
    &[When(IsStrength(4), LEAVES), All(END)],
    COMES_DOWN,
    END,
];
const LEAVES: Part = &[When(NotMark(1), &[Step]), Next, Fly, Step];
const COMES_DOWN: Part = &[
    ACROSS,
    MoveStraight,
    Also(Falling, &[Call(fall_as_much)]),
    When(Is(is_down), &[Next, Land, Speed([7 << 16, 3 << 16, 0, -0x6000]), Call(pull_a_bit_more)]),
    When(Mark(STAYS), &[]),
    Step,
];
/// How much faster he falls each time.
fn pull_more(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[0] = -0x2000;
    Ok(false)
}
fn pull_a_bit_more(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[0] = -0x3000;
    Ok(false)
}
fn fall_as_much(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.more_y += i32::from(player.doing.more[0]);
    Ok(false)
}
/// Goes forward with many blows. With all the meter, buttons choose how it ends.
const SUPER_BLOWS: Script = &[
    &[Next, Threaten, Spend, SlideBy(0x3_E93A), ShowByLevel(0x12)],
    &[When(NoMark, &[Step]), Next, Freeze, Step],
    &[Step, When(Marked, &[]), Next, Unfreeze, StopOther([0, 2, 5]), Safe([4, 0xF, 0x14])],
    &[
        When(Over, &[Next, Fly, Speed([4 << 16, 9 << 16, 0, -0x7000]), ShowByLevel(0x13)]),
        When(NegativeStride, &[Call(end_with_button), All(BLOWS_GO_ON)]),
        All(BLOWS_GO_ON),
    ],
    &[ACROSS, When(TouchesStraight, &[Next, Land]), When(Mark(STAYS), &[]), Step],
    END,
    &[When(NoMark, &[Step]), Next, Wait(0x1E), Step],
    &[Also(Is(presses_fist), &[Step]), When(Waits, &[Step]), Next, Show(0x19)],
    &[When(Playing, &[Step]), Stand],
];
const BLOWS_GO_ON: &[Do] = &[
    When(NoMark, &[Step]),
    Also(Mark(3), &[SlideBy(0x3_E93A)]),
    Also(HasSlowed, &[StopAcross, Steady]),
    Step,
];
fn presses_fist(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.input().pressed & 0x700 != 0
}
fn end_with_button(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const KICK: Special = Special { id: 2, is_super: true };
    let is_kick =
        player.input().pressed & 0x7000 != 0 || player.is_alone() && player.doing.is_other_way;
    if presses_fist(player, scene) {
        player.follow(scene, &[Part(0xC), Show(0x18)])?;
    } else if is_kick {
        player.action = Action::Special { special: KICK, part: 2 };
        player.follow(scene, &[Fly, Speed([0xC_0000, 8 << 16, -0x8000, -0x6000]), Show(0x1A)])?;
    } else {
        return Ok(false);
    }
    Ok(true)
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x1B)], END];
const AFTER_GUARD: Script = &[&[When(NoMark, &[Step]), Next, ClearMark, Shine, Step], END];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_KICK,
        2 | 6 => TURNING_KICK,
        4 => WALL_KICK,
        8 => SUPER_KICKS,
        0xA | 0xC => SUPER_BLOWS,
        0xE => PROVOKE,
        0x10 => AFTER_GUARD,
        _ => return None,
    })
}
