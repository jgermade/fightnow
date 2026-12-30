//! *Dhalsim*.

use super::{
    super::{
        FLOOR, Player,
        glow::glows,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{Cast, Class, FIRE, FIRE_X, FLAME, INFERNO, SUPER_FLAME},
    },
    FINISH, is_down,
};
use crate::{
    DataError,
    alpha::{
        character::Style,
        fight::{Action, Hurt as State, Jump},
    },
};

const JUMP: u8 = 0x21;
const LANDING: u8 = 0x11;

/// He disappears, and appears at one side of the other one.
const TELEPORT: Script = &[
    &[Next, Call(remember_other), Call(forget_fade), Bind, Show(7), Step, Call(fade)],
    &[Step, Call(fade), When(Playing, &[]), Next, Wait(0x10), Call(go_beside)],
    &[When(HasWaited, &[Next, Face, Show(8)]), GoAcross],
    &[
        Step,
        Call(fade),
        When(Playing, &[]),
        Next,
        Wait(1),
        When(Is(is_in_air), &[]),
        Wait(6),
        Unbind,
        ShowUsual(0),
    ],
    &[
        Step,
        When(
            HasWaited,
            &[When(Is(is_in_air), &[Unbind, Speed([0, 0, 0, -0x3000]), All(GO_ON_JUMPING)]), Stand],
        ),
    ],
];
/// Which of his faded colors he had (`$1FB`).
const FADED: usize = 5;
fn forget_fade(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[FADED] = 0xFF;
    Ok(false)
}
/// The mark of the frame says how much of him is seen (`0x52D7A`).
fn fade(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const FIRST: u8 = 0x30;
    let mark = player.animation.frame.mark;
    if player.doing.more[FADED] != mark.into() {
        player.doing.more[FADED] = mark.into();
        player.glow.kind = if mark < 0x80 { FIRST + 2 * mark } else { glows::NONE };
    }
    Ok(false)
}
fn is_in_air(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_in_air
}
fn remember_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.goes_to = scene.other.x;
    player.has_teleported = true;
    Ok(false)
}
/// He is there in sixteen steps.
fn go_beside(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const BEHIND: [i16; 2] = [-0x70, -0xF0];
    const IN_FRONT: [i16; 2] = [0x70, 0xE0];
    let is_behind = player.doing.to_right == player.looks_right;
    let away = if is_behind { BEHIND } else { IN_FRONT }[usize::from(player.doing.is_kick)];
    let away = if player.looks_right { -away } else { away };
    let column = away + (player.goes_to >> 16) as i16;
    player.motion.x = i32::from(column.wrapping_sub(player.column())) << 16 >> 4;
    player.x &= !0xFFFF;
    Ok(false)
}
const GO_ON_JUMPING: &[Do] = &[Call(jump), ShowUsual(JUMP)];
fn jump(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Jump(Jump::Air);
    Ok(false)
}

/// Thrown up by a blow, he disappears and appears where he was going to fall.
const FALL_ELSEWHERE: Script = &[
    &[When(Is(rises), &[]), Next, Glow(0), Show(2)],
    &[
        Step,
        Call(fade),
        When(HasStride, &[Next, Call(find_fall)]),
        When(Is(is_down), &[]),
        Also(Falls, &[Glow(0)]),
    ],
    &[Step, Call(fade), When(HasStride, &[]), Next, Call(appear), Face],
    &[Step, Call(fade), When(Playing, &[]), NotInAir, Call(recover)],
];
/// He is still in the air, and going up. If so, he goes on.
fn rises(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    if player.motion.y < 0 {
        return false;
    }
    player.move_straight();
    if is_down(player, scene) {
        return false;
    }
    player.x += player.motion.x;
    player.motion.x += player.motion.more_x;
    true
}
/// Goes on with the fall without him. The original looks at the fraction of his row and not at the row, so it hardly ever
/// gets to the floor (`0x532D6`).
fn find_fall(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let [mut x, mut y] = [player.x, player.y];
    let mut speed = player.motion;
    loop {
        x += speed.x;
        speed.x += speed.more_x;
        y += speed.y;
        speed.y += speed.more_y;
        if i32::from(y as i16) < FLOOR >> 16 {
            break;
        }
    }
    player.goes_to = x;
    Ok(false)
}
fn appear(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = player.goes_to;
    player.y = FLOOR | player.y & 0xFFFF;
    player.harm.has_fallen = false;
    player.combo = 0;
    Ok(false)
}
fn recover(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Hurt(State::Recover);
    Ok(false)
}

const THROW: Script = &[
    &[Next, Bind, Gain(4), ShowBy(0xB)],
    &[
        Step,
        When(NoMark, &[]),
        Next,
        Wait(5),
        When(IsStyle(Style::X), &[Cast(&WAVE_X)]),
        Cast(&WAVE),
    ],
    &[
        When(Over, &[Stand]),
        When(IsWaiting, &[Also(HasWaited, &[Unbind, AllowBlows]), Step]),
        AllowBlows,
        Step,
    ],
];
const WAVE: Cast = Cast::new(FIRE, 0, 0xC);
const WAVE_X: Cast = Cast::new(FIRE_X, 0, 0xC);

/// Fire from his mouth, ahead or up. It is there while he goes on.
const BREATHE: Script = &[
    &[Next, Bind, Gain(6), ShowBy(0xE)],
    &[Step, When(NoMark, &[]), Next, Cast(&AHEAD)],
    &[When(Is(has_shot), &[Step]), Next, Unbind, Show(0x11)],
    &[When(Over, &[Stand]), AllowBlows, Step],
];
const AHEAD: Cast = Cast { class: Class::Heavy, ..Cast::new(FLAME, 0, 0) };
const UP: Cast = Cast { variant: 2, number: 6, ..AHEAD };
fn has_shot(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.shots != 0
}
const BREATHE_UP: Script = &[
    &[Next, Bind, Gain(6), ShowBy(0x12)],
    &[Step, When(NoMark, &[]), Next, Cast(&UP), Wait(3)],
    &[When(Is(has_shot), &[Step]), Next, Show(0x15)],
    &[
        When(Over, &[Stand]),
        When(IsWaiting, &[When(HasWaited, &[Step]), Unbind, AllowBlows, Step]),
        AllowBlows,
        Step,
    ],
];

const ANSWER: Script =
    &[&[Also(Marked, &[Next, Shine]), Step], &[When(Playing, &[Step]), Next, Show(0x17)], FINISH];
const ANSWER_SLIDING: Script = &[
    &[Also(Marked, &[Next, Shine]), Step],
    &[When(Playing, &[Step]), Next, Speed([0xC_0000, 0, -0x1_0000, 0]), Show(0x18)],
    &[Also(Marked, &[Next]), Step],
    &[Also(HasSlowed, &[]), When(Is(has_stopped), &[Next, ShowUsual(0x36)]), Step],
    &[When(Playing, &[Step]), Crouch],
];

fn has_stopped(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.x == 0
}

const START: &[Do] = &[Next, Wait(0x33), Spend, Threaten];
const FREEZE: Part = &[Tick, Also(Marked, &[Next, Freeze]), Step];
const GO: &[Do] = &[Next, Unfreeze, StopOther([0, 2, 5])];

const SUPER_INFERNO: Script = &[
    &[All(START), Show(0x19)],
    FREEZE,
    &[When(HasWaited, &[All(GO), Safe([4, 8, 0xC]), ShowBy(0x1A)]), Step],
    &[Step, When(NoMark, &[]), Next, Cast(&AROUND_HIM)],
    &[Step, When(Playing, &[]), Next, ShowBy(0x27)],
    FINISH,
];
const AROUND_HIM: Cast = Cast { hits: [0xFF; 3], class: Class::Heavy, ..Cast::new(INFERNO, 0, 0) };

/// He jumps, holds the other one with his legs, and hits them on the floor.
const SUPER_HOLD: Script = &[
    &[All(START), Show(0x1E)],
    &[Tick, Also(Marked, &[Next, ClearMark, Freeze]), Step],
    &[Also(HasWaited, &[All(GO), Safe([6; 3])]), Step],
    &[Step, When(NoMark, &[]), Next, ClearMark, Fly, Speed([0x2_4000, 6 << 16, -0x500, -0x3000])],
    &[
        Step,
        When(Falling, &[Next, Speed([0x1_9B00, -0x3000, -0x500, -0x3000]), Show(0x1F)]),
        Move,
        When(HighMark, &[GrabInAir(5, &[Part(0xE), Show(0x20), Put(Place::Holder)])]),
    ],
    &[Step, Move, When(Is(is_down), LANDS)],
    FINISH,
    &[Also(Over, &[Next, Speed([0, -0x1_0000, 0, -0x6000])]), Step],
    &[
        Move,
        When(Is(is_down), &[Next, Land, Call(count_blows), Show(0x21), Put(Place::Nothing)]),
        Step,
    ],
    &[Step, When(NoMark, &[]), ClearMark, Call(hit_held)],
    &[Next, Call(let_go), Fly, Speed([-0x2_4000, 6 << 16, 0x500, -0x3000])],
    &[Move, When(Is(is_down), LANDS), Step],
    FINISH,
];
const LANDS: &[Do] = &[Next, Land, ShowUsual(LANDING)];
fn count_blows(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.left = i16::from(player.last_strength / 2);
    Ok(false)
}
fn hit_held(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BLOWS: [u8; 4] = [0, 6, 8, 9];
    player.hold.left -= 1;
    if player.hold.left < 0 {
        player.follow(scene, &[Next, Show(0x22)])?;
        return Ok(false);
    }
    let which = usize::from(player.last_strength / 2) + player.hold.left as usize;
    player.follow_one(scene, Hurt(BLOWS[which.min(3)]))
}
fn let_go(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BLOWS: [u8; 3] = [5, 7, 0xA];
    scene.other.harm.has_fallen = true;
    let which = BLOWS[usize::from(player.last_strength / 2).min(2)];
    player.follow_one(scene, Drop(which))
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Show(9)], FINISH];
/// He floats.
const PROVOKE_IN_AIR: Script = &[
    &[
        Next,
        Bind,
        Speed([0, 0, 0, -0x200]),
        All(FLOAT),
        Taunt,
        StopAttack,
        NotLow,
        Wait(0x78),
        Show(0xA),
    ],
    &[All(FLOAT), When(HasWaited, &[Pull(-0x3000), All(GO_ON_JUMPING)]), Step],
];
const FLOAT: &[Do] = &[Also(TouchesStraight, &[Lower, WholeRow])];

const SUPER_BREATHE: Script = &[
    &[All(START), Show(0x23)],
    FREEZE,
    &[Also(HasWaited, &[All(GO), Safe([0xA; 3])]), Step],
    &[Step, When(NotMark(2), &[]), Next, Cast(&SUPER_AHEAD)],
    &[When(Is(has_shot), &[Step]), Next, Show(0x24)],
    FINISH,
];
const SUPER_AHEAD: Cast =
    Cast { hits: [2, 3, 4], class: Class::Heavy, ..Cast::new(SUPER_FLAME, 0, 0) };
const SUPER_LOW: Cast = Cast { variant: 1, ..SUPER_AHEAD };
const SUPER_BREATHE_LOW: Script = &[
    &[All(START), ThreatenLow, Show(0x25)],
    FREEZE,
    &[Also(HasWaited, &[Next, Unfreeze, Safe([3, 5, 7])]), Step],
    &[Step, When(NotMark(2), &[]), Next, Cast(&SUPER_LOW)],
    &[When(Is(has_shot), &[Step]), Next, Show(0x26)],
    FINISH,
];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => TELEPORT,
        2 => THROW,
        4 => BREATHE,
        6 => BREATHE_UP,
        0xA => ANSWER,
        0xC => FALL_ELSEWHERE,
        0xE => SUPER_INFERNO,
        0x10 => SUPER_HOLD,
        0x12 => ANSWER_SLIDING,
        0x14 => PROVOKE,
        0x16 => PROVOKE_IN_AIR,
        0x18 => SUPER_BREATHE,
        0x1A => SUPER_BREATHE_LOW,
        _ => return None,
    })
}
