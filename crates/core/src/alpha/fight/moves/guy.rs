//! *Guy*.

use super::{
    super::{
        Player,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        special::Special,
    },
    ACROSS, FINISH, RECOVER, SLIDE, is_down, rises,
};
use crate::{DataError, alpha::character::Style};

const LEAP: Script = &[
    &[Next, Bind, Gain(5), Also(IsFreely, &[Threaten]), LaunchPairsBy(0x4_1F4C), Show(7)],
    &[Also(NoMark, &[Next, Fly, Wait(0xA)]), Step],
    &[
        ACROSS,
        MoveStraight,
        When(Is(rises), &[Step]),
        When(Is(is_down), &[Part(0xE), Land, Unbind, Show(0xB)]),
        When(Is(Player::is_alone_in), &[Call(hold_alone)]),
        When(Is(wants_to_hold), &[When(Is(cannot_take), MISS), HOLD, All(MISS)]),
        Step,
    ],
    &[
        When(Marked, &[Step]),
        ACROSS,
        MoveStraight,
        When(HasFallenDown, &[Next, Land, Shake(0x40), Hurt(0x64), Show(9)]),
        Step,
    ],
    &[Also(Marked, &[Next, Throw(0x62), Unbind]), Step],
    &[When(Over, &[Stand]), AllowBlows, Step],
    &[MoveStraight, When(Is(is_down), &[Next, Land, Unbind, Show(0xB)]), Step],
    &[When(Over, &[Crouch]), AllowBlows, Step],
];
const HOLD: Do =
    GrabAs(Reach::NotLow, 0x62, &[Next, Speed([2 << 16, 4 << 16, 0, -0x5800]), Gain(7), Show(8)]);
/// The computer tries it for some steps.
fn hold_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !cannot_take(player, scene) && player.follow_one(scene, HOLD)? {
        return Ok(true);
    }
    player.follow(scene, &[When(HasWaited, MISS), Step])
}
const MISS: &[Do] = &[Part(0xC), Speed([0, 0, 0, -0x5800]), Attack, Show(0xA)];
fn wants_to_hold(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.input().moved() & 0x700 != 0
}
/// The other one is at an edge.
fn cannot_take(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.edge.is_some()
}

/// Runs, until he presses a kick or is near.
const RUN: Script = &[
    &[Next, Bind, Gain(5), Speed([8 << 16, 0, 0, 0]), Wait(0x1E), Call(show_run)],
    &[
        When(Is(asks_with_kick), RUN_ENDS),
        All(SLIDE),
        When(HasWaited, RUN_STOPS),
        When(Is(is_near), RUN_STOPS),
        Step,
    ],
    &[When(IsWaiting, &[Tick, When(Is(asks_with_kick), RUN_ENDS), All(STOPPING)]), All(STOPPING)],
    STOPPING,
    &[Also(NoMark, &[Next, Fly, Speed([7 << 16, 5 << 16, -0x1000, -0x8000])]), Step],
    &[
        All(SLIDE),
        MoveStraight,
        When(HasFallenDown, &[Next, Land, Dash(0x18), Call(show_landing)]),
        Step,
    ],
    &[When(Playing, &[Step]), SaveOther, Crouch],
];
const RUN_STOPS: &[Do] = &[
    Part(4),
    When(Is(Player::is_alone_in), &[Part(6), Slow(-0x8000), Wait(8), Call(show_stop)]),
    Slow(-0x8000),
    Wait(8),
    Call(show_stop),
];
const RUN_ENDS: &[Do] = &[
    When(IsStrength(0), &[Part(6), Slow(-0x8000), Wait(8), Call(show_stop)]),
    When(IsStrength(2), &[Part(6), Low, Call(show_sweep)]),
    Part(8),
    Call(show_kick),
];
const STOPPING: Part = &[When(Over, &[SaveOther, Stand]), Also(NoMark, SLIDE), Step];
fn asks_with_kick(player: &mut Player, _: &mut Scene<'_>) -> bool {
    if player.is_alone() {
        // It is as near as each kick needs.
        return player.distance as u16 <= if player.last_strength == 0 { 0x30 } else { 0x60 };
    }
    player.input().pressed & 0x7000 != 0
}
fn is_near(player: &mut Player, _: &mut Scene<'_>) -> bool {
    (player.distance as u16) < 0x20
}
/// With style X he looks like another one.
fn show_as(
    player: &mut Player,
    scene: &mut Scene<'_>,
    usual: u8,
    old: u8,
) -> Result<bool, DataError> {
    let is_x = player.character.style == Style::X;
    player.follow_one(scene, Show(if is_x { old } else { usual }))
}
fn show_run(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    show_as(player, scene, 0xC, 0x32)
}
fn show_stop(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    show_as(player, scene, 0xD, 0x33)
}
fn show_sweep(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    show_as(player, scene, 0xE, 0x34)
}
fn show_kick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    show_as(player, scene, 0xF, 0x35)
}
fn show_landing(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    show_as(player, scene, 0x10, 0x36)
}

const SUPER_BLOWS: Script = &[
    &[Next, Spend, Threaten, Wait(4), ShowByLevel(0x1B)],
    &[When(Waits, &[]), Next, Wait(0x38), Freeze],
    &[
        When(Waits, &[]),
        Next,
        SpeedAcross([0; 2]),
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 8, 0xF]),
    ],
    &[
        Step,
        When(Over, LAST_BLOW),
        When(Is(jumps), &[Next, Speed([-0x3_8000, 9 << 16, 0, -0x1_0000]), Fly]),
        Also(Marked, &[ClearMark, SpeedAcross([8 << 16, -0x8000])]),
        All(SLIDE),
    ],
    &[ACROSS, MoveStraight, When(HasFallenDown, &[Land, All(LAST_BLOW)]), Step],
    &[Also(Marked, &[Next, Fly, SpeedAcross([0xE_0000, -0x6000])]), Step],
    &[All(SLIDE), When(Playing, &[Step]), NotInAir, SaveOther, Stand],
];
const LAST_BLOW: &[Do] = &[Part(0xA), ShowByLevel(0x1C)];
/// The frame has both numbers.
fn jumps(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let frame = &player.animation.frame;
    (frame.stride, frame.mark) == (3, 0xFF)
}

const TURNING_KICKS: Script = &[
    &[Next, Bind, Gain(9), ShowBy(0x11)],
    &[Step, When(HighMark, &[]), Next, Fly, LaunchPairsBy(0x4_258A)],
    &[
        ACROSS,
        MoveStraight,
        When(Is(rises), &[Step]),
        When(NoMark, &[Step]),
        Next,
        StopAcross,
        ShowBy(0x14),
    ],
    &[MoveStraight, When(Is(is_down), &[Next, Land, Unbind, ShowBy(0x17)]), Step],
    RECOVER,
];

const SUPER_KICKS: Script = &[
    &[Next, Spend, Threaten, Show(0x24)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[
        Step,
        When(Marked, &[]),
        Next,
        Fly,
        Speed([0xA_0000, 9 << 16, -0x6000, -0xA000]),
        Call(forget_hit),
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 6, 8]),
        ShowBy(0x25),
    ],
    &[
        All(SLIDE),
        MoveStraight,
        When(NoMark, &[Step]),
        When(Is(has_missed), FALL),
        Next,
        Speed([1 << 16, 1 << 16, 0, 0]),
        Call(forget_hit),
        Step,
    ],
    &[
        When(Over, FALL),
        When(Marked, &[When(Is(has_missed), FALL), Call(forget_hit), Step]),
        All(SLIDE),
        MoveStraight,
        Step,
    ],
    &[MoveStraight, When(Is(is_down), &[Next, Land, ShowBy(0x37)]), Step],
    &[When(Playing, &[Step]), SaveOther, Crouch],
];
const FALL: &[Do] = &[Part(0xA), Speed([0, 0, 0, -0x5600]), ShowUsual(0x21)];
fn forget_hit(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.has_hit = false;
    Ok(false)
}
fn has_missed(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.has_hit
}

/// Goes back or forward turning around.
const ELBOW: Script = &[
    &[Next, Bind, Gain(2), SlideBy(0x4_2934), Turn, ShowBy(0x21)],
    &[Step, Call(slide_turned), When(Marked, &[]), Next, Turn, SlideBy(0x4_297C)],
    &[All(SLIDE), When(Over, &[SaveOther, Stand]), AllowBlows, Step, Also(Marked, &[Unbind])],
];
/// He goes to where he does not look.
fn slide_turned(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right ^= true;
    player.follow(scene, SLIDE)?;
    player.looks_right ^= true;
    Ok(false)
}

const SUPER_HOLD: Script = &[
    &[Next, StopAttack, Spend, Threaten, Show(0x29)],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Also(NoMark, &[Next, Unfreeze]), Step],
    &[When(NoMark, &[Step]), Grab(0x63, &[Next, Show(0x2A)]), Part(0xE)],
    &[Step, When(NoMark, &[]), Next, Glow(0x18), GlowOther(0x18), Cover(BLACK), All(BEAT)],
    &[Step, All(BEAT)],
    &[
        ACROSS,
        MoveStraight,
        When(HasFallenDown, &[Next, Land, When(IsBeaten, &[Stand]), Show(0x2C)]),
        Step,
    ],
    FINISH,
];
/// The colors that the stage has behind him.
const BLACK: u16 = 0xF000;
const RED: u16 = 0xFF00;
const WHITE: u16 = 0xFFFF;
const BEAT: &[Do] = &[
    When(
        HighMark,
        &[
            Next,
            Uncover,
            Glow(0),
            GlowOther(0),
            Hurt(0x69),
            Throw(0x63),
            Speed([-0x2_8000, 0x5_8000, 0, -0x5000]),
            Fly,
        ],
    ),
    Also(Marked, &[Also(HasStride, &[Call(hurt_by_stride)])]),
    Call(flash),
];
/// He is only seen in some of the frames, and the color behind him changes after each blow (`0x42BAA`).
fn flash(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.is_unseen = player.animation.frame.mark == 0;
    player.flashes = player.flashes.saturating_sub(1);
    player.covers = Some(match player.flashes {
        0 => BLACK,
        1 => RED,
        _ => WHITE,
    });
    Ok(false)
}
/// The stride of these frames is the number of a blow.
fn hurt_by_stride(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FLASHES: u8 = 5;
    let index = player.animation.frame.stride as u8;
    player.flashes = FLASHES;
    player.follow(scene, &[Hurt(index), ClearStride])
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(0x1A)], FINISH];
const AFTER_GUARD: Script = &[&[Next, Shine, All(FINISH)], FINISH];

/// In style X the chain of punches can end with a hold (`0x417B4`). It is not one of the special moves of the game.
pub(in crate::alpha::fight) const CHAIN_HOLD: Special = Special { id: 0x40, is_super: false };
const HOLDS_AFTER_CHAIN: Script = &[
    &[
        Put(Place::Nothing),
        GrabAs(Reach::Unguarded, 0x67, &[Next, Show(0x31)]),
        Call(kick_after_chain),
    ],
    &[Put(Place::ByStride), Also(Marked, &[Next, Throw(0x67)]), Step],
    &[Put(Place::Nothing), When(Over, &[Turn, Stand]), Step],
];
fn kick_after_chain(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.kick_after_chain(scene.program)?;
    Ok(false)
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => LEAP,
        2 => RUN,
        4 => SUPER_BLOWS,
        6 => TURNING_KICKS,
        8 | 0xC => AFTER_GUARD,
        0xA => SUPER_KICKS,
        0xE => PROVOKE,
        0x12 => ELBOW,
        0x14 => SUPER_HOLD,
        0x40 => HOLDS_AFTER_CHAIN,
        _ => return None,
    })
}
