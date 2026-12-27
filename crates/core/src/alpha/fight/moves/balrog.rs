//! *Balrog*.

use super::{
    super::{
        Edge, Player, effects,
        hurt::{End, Hurt as Suffers},
        player::Action,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, GLOVE},
    },
    CROUCH, FINISH, is_down,
};
use crate::DataError;

/// It takes dust off the floor while he runs, every four steps.
fn run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.hold.count != 0 {
        player.hold.count -= 1;
        if player.hold.count & 3 == 0 {
            let raised = effects::raised(player);
            player.made.extend(raised);
        }
    }
    Ok(false)
}

/// He runs until they are near, and hits. There are four, with punches or kicks, and high or low.
const START: &[Do] = &[Next, Gain(9), Bind, Call(start_to_run), SpeedAcross([8 << 16, 0])];
/// Where he keeps how far he can still go.
const COLUMNS: usize = 0;
fn start_to_run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COLUMNS] = [0x40, 0x80, 0xC0][usize::from(player.last_strength / 2).min(2)];
    player.is_low = false;
    player.hold.count = 0xFF;
    Ok(false)
}
const RUN: Part = &[
    When(Is(is_near), &[Next, Hurry, Slow(-0xA000), Step]),
    Call(run),
    Also(HasSlowed, &[]),
    When(Marked, &[]),
    Step,
];
fn is_near(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    const NEAR: u16 = 0x40;
    let step = (player.ahead(player.motion.x) >> 16) as i16;
    let more = &mut player.doing.more[COLUMNS];
    *more -= step;
    if *more < 0 || player.touches {
        return true;
    }
    let distance = scene.other.column().wrapping_sub(player.column());
    let distance = if player.looks_right { distance } else { distance.wrapping_neg() };
    let ahead = if player.looks_right { Edge::Right } else { Edge::Left };
    (distance as u16) < NEAR || player.edge == Some(ahead)
}
const HIT: Part = &[Also(HasSlowed, &[Next]), Step];
const PUNCH: Script = &[&[All(START), ShowBy(0xB)], RUN, HIT, FINISH];
const KICK: Script = &[&[All(START), ShowBy(0xE)], RUN, HIT, FINISH];
const LOW_PUNCH: Script = &[&[All(START), Low, ShowBy(0x11)], RUN, HIT, CROUCH];
const LOW_KICK: Script = &[&[All(START), Low, ShowBy(0x14)], RUN, HIT, CROUCH];

/// He goes with his head up. After guarding he starts in the last part.
const HEAD: Script = &[
    &[Next, Bind, LaunchAllBy(0x5_A306), ShowBy(0x22)],
    &[Step, When(Marked, &[]), Next, Fly],
    &[Move, Also(Falling, &[Next, Speed([0, 0, 0, -0x7000])]), When(NoMark, &[Step])],
    &[Move, Also(Is(is_down), &[Next, Land, Unbind]), When(NoMark, &[Step])],
    CROUCH,
    &[When(Playing, &[Step]), Part(2), Speed([0xA_8000, 0xC << 16, 0, -0x1_2000]), Show(6)],
];
const ANSWER: Script = &[&[Next, Shine, When(Over, &[Stand]), Step], &[When(Over, &[Stand]), Step]];

/// He turns, and hits more strongly the longer the buttons were kept.
const TURN: Script = &[
    &[Next, Call(start_to_turn), Gain(2), Bind, Wait(0x18), ShowBy(0x17)],
    &[When(Marked, &[Step]), Next, SlideBy(0x5_A476), Step],
    &[
        Call(stagger),
        Call(run),
        Also(HasSlowed, &[Next, Damage(0), Unbind]),
        When(Marked, &[]),
        Step,
    ],
    FINISH,
];
fn start_to_turn(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const DAMAGE: [u8; 10] = [0xF, 0x12, 0x15, 0x1B, 0x22, 0x2A, 0x34, 0x40, 0x4E, 0x60];
    player.has_hit = false;
    player.doing.damage = DAMAGE[usize::from(player.last_strength / 2).min(DAMAGE.len() - 1)];
    player.follow_one(scene, Voice(7 + player.last_strength / 2))
}
/// Who has been hit stays with the same frame for longer (`0x2FCF8`).
fn stagger(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FRESH: u8 = 0xA;
    const LONGER: u8 = 0x1E;
    let other = &mut *scene.other;
    if player.has_hit
        && other.action == Action::Hurt(Suffers::End(End::Slide, 2))
        && !other.is_beaten()
        && !other.is_in_air
        && other.animation.steps >= FRESH
    {
        other.has_hit = false;
        other.animation.steps = LONGER;
    }
    Ok(false)
}

/// He laughs for as long as the button is kept, faster when others are pressed.
const PROVOKE: Script = &[
    &[Next, StopAttack, NotLow, Bind, Wait(0x20), Taunt, Call(laugh_first), Show(0x32)],
    &[When(Playing, &[Step]), When(Is(is_not_kept), CALM_DOWN), Next, Call(laugh_more)],
    &[
        When(Playing, &[Call(press), Step]),
        Call(press),
        When(Is(is_not_kept), CALM_DOWN),
        When(Is(has_to_laugh), &[Step]),
        Call(laugh_more),
    ],
    FINISH,
];
const CALM_DOWN: &[Do] = &[Part(6), Show(0x37)];
const LAUGHS: usize = 1;
const LAUGH: u8 = 0x1F;
fn laugh_first(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[LAUGHS] = 0;
    player.hold.count = LAUGH;
    Ok(false)
}
fn is_not_kept(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const PROVOKE: u16 = 0x80;
    player.held >> 8 & PROVOKE == 0
}
fn press(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.pressed != 0 {
        player.hold.count = player.hold.count.wrapping_sub(1);
    }
    Ok(false)
}
fn has_to_laugh(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count as i8 >= 0
}
fn laugh_more(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const LAST: i16 = 4;
    let laughs = &mut player.doing.more[LAUGHS];
    *laughs = (*laughs + 1).min(LAST);
    player.hold.count = LAUGH;
    let index = 0x32 + *laughs as u8;
    player.follow_one(scene, Show(index))
}

const FREEZE: Part = &[SafeFromHolds(2), When(LowMark, &[Step]), Next, Freeze, Step];
const RUN_FAST: Do = SpeedAcross([8 << 16, -0xA000]);
/// Several blows, with a punch or a kick each, as he asks for them.
const SUPER_RUN: Script = &[
    &[Next, NotLow, SafeFromHolds(2), Spend, Threaten, Call(count_blows), ShowBy(0x25)],
    FREEZE,
    &[
        SafeFromHolds(2),
        Step,
        When(HighMark, &[]),
        Next,
        Unfreeze,
        StopOther([0, 2, 5]),
        Safe([4, 6, 8]),
        RUN_FAST,
        Call(start_blow),
    ],
    &[
        When(Marked, &[Step]),
        When(
            Is(is_running),
            &[Call(run), Also(HasSlowed, &[StopAcross]), When(Playing, &[Step]), All(HIT_AGAIN)],
        ),
        When(Playing, &[Step]),
        All(HIT_AGAIN),
    ],
    &[Step, When(Marked, &[]), Next],
    &[Call(run), When(HasSlowed, &[Next, Step]), When(NoMark, &[Step])],
    FINISH,
];
const HIT_AGAIN: &[Do] = &[RUN_FAST, Call(next_blow)];
const BLOWS: usize = 0;
fn count_blows(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[BLOWS] = i16::from(player.last_strength / 2) + 1;
    player.hold.count = 0xC;
    Ok(false)
}
fn is_running(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.x >> 16 != 0
}
/// Only with a kick kept and no punch.
fn wants_kick(player: &Player, scene: &Scene<'_>) -> bool {
    if player.is_alone() {
        return scene.other.is_in_air;
    }
    let buttons = player.held >> 8;
    buttons & 7 == 0 && buttons & 0x70 != 0
}
fn hit(player: &mut Player, scene: &mut Scene<'_>, is_kick: bool) -> Result<bool, DataError> {
    player.hold.count = 0xC;
    player.follow_one(scene, ShowBy(if is_kick { 0x2B } else { 0x28 }))
}
fn start_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let is_kick = if player.character.style == crate::alpha::character::Style::X {
        matches!(player.action, Action::Special { special, .. } if special.id == SUPER_KICKS)
    } else {
        wants_kick(player, scene)
    };
    hit(player, scene, is_kick)
}
fn next_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blows = &mut player.doing.more[BLOWS];
    *blows -= 1;
    if *blows >= 0 {
        let is_kick = wants_kick(player, scene);
        return hit(player, scene, is_kick);
    }
    player.hold.count = 0xC;
    player.follow(scene, &[Next, ShowBy(0x2E)])
}

/// Only one blow, which also stops projectiles.
const SUPER_PUNCH: Script = &[
    &[Next, NotLow, SafeFromHolds(2), Call(pay), Threaten, Call(show_fists), Show(0x31)],
    FREEZE,
    &[SafeFromHolds(2), Step, When(HighMark, &[]), Next, Unfreeze, Safe([0, 0, 9])],
    &[When(Marked, &[Step]), Next, Call(show_wave), Cast(&FIST), SlideBy(0x5_A9F8), Step],
    &[Also(HasSlowed, &[Next]), When(Marked, &[]), Step],
    FINISH,
];
const FIST: Cast = Cast { class: Class::Heavy, ..Cast::new(GLOVE, 0, 0) };
fn show_fists(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let fists = effects::fists(player);
    player.made.extend(fists);
    Ok(false)
}
fn show_wave(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::wave(player));
    Ok(false)
}
fn pay(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const PRICE: u16 = 0x90;
    player.hold.count = 0xFF;
    player.meter = player.meter.saturating_sub(PRICE as _);
    Ok(false)
}

const SUPER_KICKS: u8 = 0x16;
pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => PUNCH,
        2 => KICK,
        4 => LOW_PUNCH,
        6 => LOW_KICK,
        8 => HEAD,
        0xA => TURN,
        0xC => PROVOKE,
        0xE => ANSWER,
        0x12 | SUPER_KICKS => SUPER_RUN,
        0x14 => SUPER_PUNCH,
        _ => return None,
    })
}
