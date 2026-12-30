//! *Vega*.

use super::{
    super::{
        Action, FLOOR, Player, View,
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        special::Special,
    },
    ACROSS, CROUCH, forget_hit, has_hit, is_at_edge, touches,
};
use crate::{
    DataError,
    alpha::{
        character::{Motion, word},
        fight::effects,
    },
    rom::Memory,
};

/// They end like this, unless a blow stops them.
const STANDS: Part = &[When(Over, &[Stand]), AllowBlows, Step];
const CROUCHES: Part = &[When(Over, &[Crouch]), AllowBlows, Step];

/// He goes back jumping, on his hands or not.
const FLIP_BACK: Script = &[
    &[
        Next,
        Bind,
        NotLow,
        StopAttack,
        Voice(0xD),
        Speed([-3 << 16, 0xA << 16, 0, -0xA000]),
        Show(0xB),
    ],
    &[Step, When(Marked, &[]), Next, Fly],
    &[Step, Also(Marked, &[Next]), When(Stays, &[]), Part(6), Land],
    &[When(Stays, &[]), Next, Land],
    &[Step, When(NotMark(2), &[]), Next, Rise(5 << 16), ClearMark],
    &[When(Stays, &[When(Marked, &[]), Step]), Next, Unbind, Hurry, Step],
    STANDS,
];
const HOP_BACK: Script = &[
    &[
        Next,
        Bind,
        NotLow,
        StopAttack,
        Voice(0xE),
        Speed([-0x1_C000, 0x8_C000, 0, -0xA000]),
        Show(0xC),
    ],
    &[Also(NoMark, &[Next, Fly]), Step],
    &[Also(NoMark, &[Step]), When(Stays, &[]), Next, Unbind, LandQuietly, Hurry, Step],
    STANDS,
];

/// He rolls forward with the claw, some times.
const ROLL: Script = &[
    &[Next, Bind, NotLow, Gain(7), TimesBy(1), ShowBy(0xE)],
    &[Also(NoMark, &[Next, Fly, Speed([5 << 16, 8 << 16, 0, -1 << 16])]), Step],
    &[When(Is(still_flies), &[Step]), Part(2), Also(IsLastTime, &[Part(6), Unbind]), Land, Step],
    CROUCHES,
];
fn still_flies(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark == 0 && {
        player.move_freely();
        player.row() > (FLOOR >> 16) as i16
    }
}

/// He jumps to one of the sides of the view, and from there.
const RUNS: Part = &[Next, Voice(0xF), Show(0x11)];
const GOES_TO_EDGE: Part =
    &[Also(NoMark, &[Next, Fly, Rise(0x4_E666), Pull(-0x3000), Call(choose_edge)]), Step];
/// To the side of the stick, or to the nearest one.
fn choose_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let edge = scene.asked.view.x + if chooses_left(player, scene) { 0 } else { View::WIDTH };
    let away = (i32::from(edge) << 16).wrapping_sub(player.x);
    player.motion.x = away.wrapping_mul(12) >> 8;
    player.motion.more_x = 0;
    player.looks_right = player.motion.x >= 0;
    Ok(false)
}
fn chooses_left(player: &Player, scene: &Scene<'_>) -> bool {
    match player.raw & (LEFT | RIGHT) {
        0 => (player.column() as u16) <= (scene.asked.view.x + View::WIDTH / 2) as u16,
        sides => sides & LEFT != 0,
    }
}
const RIGHT: u16 = 1;
const LEFT: u16 = 2;

/// Until he touches it, if he is not on the floor before.
const COMES_TO_EDGE: Part = &[
    Move,
    When(HasFallenDown, &[LandQuietly, Crouch]),
    When(Is(is_low), &[Step]),
    When(Is(is_not_at_edges), &[Step]),
    Next,
    Show(0x14),
];
const HOLDS_EDGE: Part = &[Step, When(Playing, &[]), Next, Attack];
/// He cannot hold from so low.
fn is_low(player: &mut Player, _: &mut Scene<'_>) -> bool {
    (player.row() as u16) < 0x40
}
fn is_not_at_edges(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.edge.is_none()
}

/// He jumps from it to where the other one is.
fn jump_to_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ROWS: i32 = 0x13 << 16;
    const COLUMNS: i32 = 0x39 << 16;
    const UP: i32 = 0x8_C000;
    let [x, y] = [scene.other.x.wrapping_sub(player.x), scene.other.y.wrapping_sub(player.y)]
        .map(|away| away.wrapping_mul(6) >> 8);
    player.motion.x = x;
    player.motion.more_x = 0;
    player.motion.y = y + UP;
    player.motion.more_y = -0x7000;
    player.y = player.y.wrapping_add(ROWS);
    player.looks_right = x >= 0;
    player.x = player.x.wrapping_add(player.ahead(COLUMNS));
    Ok(false)
}
/// He flies to where they say with the stick. It is the same for him wherever he looks.
const DRIFTS: &[Do] = &[Call(drift), Move];
fn drift(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const COLUMNS: i32 = 4 << 16;
    if player.is_alone() {
        let is_left = scene.other.column() < player.column();
        player.x = player.x.wrapping_add(if is_left { -COLUMNS } else { COLUMNS });
        return Ok(false);
    }
    player.x = player.x.wrapping_add(match player.raw & (LEFT | RIGHT) {
        0 => 0,
        sides if sides & LEFT != 0 => -COLUMNS,
        _ => COLUMNS,
    });
    Ok(false)
}
/// He is not so near of the floor yet.
fn is_high(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const NEAR: i16 = 0x20;
    player.row() > (FLOOR >> 16) as i16 - NEAR
}
fn presses_punch(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.pressed >> 8 & 7 != 0
}
fn holds_stick(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.input().held_by_look & 0xF != 0
}
fn holds_stick_not_up(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.input().held_by_look & 7 != 0
}
/// Without anything, or after the blow, he jumps back from the other one.
const COMES_DOWN: Part =
    &[All(DRIFTS), When(Is(is_high), &[Step]), Next, LandQuietly, All(JUMPS_BACK)];
const COMES_DOWN_AFTER_BLOW: Part = &[All(DRIFTS), When(Is(is_high), &[Step]), All(JUMPS_BACK)];
const JUMPS_BACK: &[Do] = &[
    Next,
    Unbind,
    LandQuietly,
    Call(face_other),
    Speed([-3 << 16, 8 << 16, 0, -2 << 16]),
    Fly,
    Show(0x18),
];
fn face_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = scene.other.column() >= player.column();
    Ok(false)
}
const LEAVES: Part = &[Also(NoMark, &[Next]), Step];
const LANDS: Part = &[Move, When(Rises, &[Step]), When(Is(is_high), &[Step]), LandReady];

/// He dives with the claw, or holds the other one if he presses the stick too.
const DIVE: Script = &[
    &[Next, Voice(0xF), Show(0x13)],
    GOES_TO_EDGE,
    COMES_TO_EDGE,
    HOLDS_EDGE,
    &[Next, Call(jump_to_other), Show(0x12)],
    &[
        When(
            Is(falls_alone),
            &[
                When(Is(is_very_high), &[HOLD_FALLING, All(COMES_DOWN)]),
                Next,
                HOLD_FALLING,
                All(CLAWS),
            ],
        ),
        When(
            Is(attacks_falling),
            &[Next, When(Is(holds_stick_not_up), &[HOLD_FALLING, All(CLAWS)]), All(CLAWS)],
        ),
        All(COMES_DOWN),
    ],
    COMES_DOWN_AFTER_BLOW,
    LEAVES,
    LANDS,
];
const HOLD_FALLING: Do = GrabAs(Reach::Anywhere, 0x2E, HOLDS);
/// The computer tries to hold the other one all the time, and does not use the claw until it is low.
fn falls_alone(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_alone() && player.motion.y < 0
}
fn is_very_high(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const LOW: i16 = 0x28;
    player.row() > (FLOOR >> 16) as i16 + LOW
}
fn attacks_falling(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && presses_punch(player, scene)
}
const CLAWS: &[Do] = &[ShowBy(0x15), Gain(7)];
const HOLDS: &[Do] = &[Put(Place::Nothing), Face, StopAttack, Call(throw_down)];
fn throw_down(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Special { special: Special { id: 8, is_super: false }, part: 0 };
    Ok(false)
}

/// Once more to the side that he chooses.
fn look_to_side(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = match player.raw & (LEFT | RIGHT) {
        0 => player.column() as u16 <= (scene.asked.view.x + View::WIDTH / 2) as u16,
        sides => sides & LEFT != 0,
    };
    Ok(false)
}
/// The other one cannot get free any more.
fn keep(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    Ok(false)
}
const BY_STRIDE: Do = Put(Place::ByStride);
const THROW_DOWN: Script = &[
    &[
        BY_STRIDE,
        Part(6),
        Call(look_to_side),
        Also(Is(is_low), &[LandQuietly, Part(2), Speed([-0x1000, 6 << 16, 0, -0x8000]), Times(8)]),
        Show(0x19),
    ],
    &[BY_STRIDE, When(IsLeft, &[]), Next, All(RISES)],
    &[BY_STRIDE, All(RISES)],
    &[BY_STRIDE, Step, Speed([0, 0, 0, -0x8000]), When(NoMark, &[]), Next, Raise(0x48)],
    &[
        BY_STRIDE,
        When(IsUp, &[Move]),
        Next,
        LandQuietly,
        Call(keep),
        Shake(0x1E),
        HurtWith(0x5C),
        Move,
    ],
    &[BY_STRIDE, Also(NoMark, &[Next, Call(keep), Throw(0x2E)]), Step],
    &[BY_STRIDE, When(Over, &[Crouch]), Step],
];
const RISES: &[Do] = &[Move, Also(Falling, &[Next]), Step];

/// From the side of the view he goes straight ahead, very fast.
const RUSH: Script = &[
    &[Next, Voice(0x10), Show(0x11)],
    GOES_TO_EDGE,
    COMES_TO_EDGE,
    HOLDS_EDGE,
    &[
        Next,
        Turn,
        Dash(0x50),
        Call(forget_hit),
        Call(can_attack_again),
        LaunchAllBy(0x6_880E),
        Gain(7),
        Voice(0x14),
        Show(0x1D),
    ],
    &[
        Call(stop_falling),
        Call(attack_again),
        Move,
        When(Is(has_hit), &[Next, Speed([-1 << 16, 6 << 16, 0, -0x4800]), Show(0x1F)]),
        When(Is(touches), RUSH_STOPS),
        When(Is(is_at_edge), RUSH_STOPS),
        When(Is(is_slow), &[Next, Speed([3 << 16, 0, 0, -0x4800]), Show(0x1F)]),
    ],
    &[Move, When(Rises, &[Step]), When(IsUp, &[Step]), Next, LandQuietly, Unbind, LandReady],
    CROUCH,
];
const RUSH_STOPS: &[Do] = &[Next, Speed([0, 0, 0, -0x4800]), Show(0x20)];
const HAS_ATTACKED: usize = 0;
fn can_attack_again(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_ATTACKED] = 0;
    Ok(false)
}
/// He goes lower with the strongest ones.
fn stop_falling(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const ROWS: u32 = Memory::encrypted(0x6_883E);
    let lowest = word(scene.program, ROWS + u32::from(player.last_strength))? as i16;
    if lowest >= player.row() {
        [player.motion.y, player.motion.more_y] = [0; 2];
    }
    Ok(false)
}
/// He attacks if they press a punch, only once. Until then his animation goes on after that.
fn attack_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[HAS_ATTACKED] != 0 {
        player.follow_one(scene, Step)?;
    } else if player.is_alone() || player.input().moved() >> 8 & 7 != 0 {
        player.doing.more[HAS_ATTACKED] = 1;
        player.follow_one(scene, ShowBy(0x1A))?;
    }
    Ok(false)
}
fn is_slow(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.ahead(player.motion.x) < 5 << 16
}

/// After guarding.
const FIRST: &[Do] = &[Also(Marked, &[ClearMark, Shine]), Step];
const ANSWER: Script = &[&[When(Playing, FIRST), Next, Show(8)], &[When(Playing, &[Step]), Stand]];
const ANSWER_V: Script = &[
    &[When(Playing, FIRST), Next, Speed([0xE << 16, 0, -1 << 16, 0]), Show(0xA)],
    &[Also(Marked, &[Next]), When(Over, &[StandOrCrouch]), Step],
    &[Move, Also(GoesBack, &[Next]), When(Over, &[StandOrCrouch]), Step],
    &[When(Over, &[Crouch]), Step],
];

/// He provokes the other one, with the mask or without it.
const PROVOKE: Script =
    &[&[Next, Bind, Taunt, Attack, NotLow, Call(show_face)], &[When(Over, &[Stand]), Step]];
fn show_face(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let show = if player.has_mask {
        0x29
    } else {
        player.made.push(effects::unmasks(player));
        0x2A
    };
    player.follow_one(scene, Show(show))
}

const START: &[Do] = &[Next, Spend, Threaten];
const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// The same as the dive, but nothing stops him until he is there, and he throws them more than once.
const SUPER_DIVE: Script = &[
    RUNS,
    GOES_TO_EDGE,
    &[
        Move,
        When(Is(has_passed), &[LandQuietly, Crouch]),
        When(Is(is_low), &[Step]),
        When(Is(is_not_at_edges), &[Step]),
        Call(hold_view),
        All(START),
        Show(0x21),
    ],
    &[Also(Marked, &[Next, Freeze]), Step],
    &[Step, When(Marked, &[]), Next, Unfreeze, Call(leave_view)],
    HOLDS_EDGE,
    &[Next, Call(jump_to_other), Show(0x12)],
    &[
        When(
            Is(presses_punch),
            &[
                Next,
                When(Is(holds_stick), &[GrabAs(Reach::Anywhere, 0x3F, HOLDS_MORE), ShowBy(0x25)]),
                ShowBy(0x25),
            ],
        ),
        All(COMES_DOWN),
    ],
    COMES_DOWN_AFTER_BLOW,
    LEAVES,
    LANDS,
];
/// He goes under the floor for a while.
fn has_passed(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && !is_high(player, scene)
}
fn hold_view(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.holds_view = true;
    Ok(false)
}
fn leave_view(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.holds_view = false;
    Ok(false)
}
const HOLDS_MORE: &[Do] = &[Put(Place::Nothing), Face, StopAttack, Call(throw_down_more)];
fn throw_down_more(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Special { special: Special { id: 0x14, is_super: true }, part: 0x16 };
    Ok(false)
}

/// He climbs the cage of his own stage, and falls on the other one from there, with the usual dive or with the super one.
const CLIMB: Script = &[
    &[Next, StopAttack, Bind, Show(0x39)],
    &[Also(Marked, &[Next, Fly, Speed([0x3_8000, 8 << 16, -0x800, -0x5800])]), Step],
    &[When(Playing, &[Move, Step]), Next, Wait(0x3C), Show(0xD)],
    &[LETS_GO, When(Is(waits), &[]), Next, Call(choose_place)],
    &[LETS_GO, When(Is(waits), &[Move, Step]), Next, Wait(0x14)],
    &[
        LETS_GO,
        When(Is(waits), &[]),
        When(Is(is_usual), &[Voice(0xF), Call(dive_from_cage), Gain(3)]),
        Call(hold_view),
        All(START),
        Freeze,
        Wait(0x32),
        Show(0x21),
    ],
    &[When(Is(waits), &[]), Unfreeze, Call(leave_view), Voice(0xF), Call(dive_more_from_cage)],
    &[Move, When(Is(is_high), &[Step]), Stand],
];
const CLIMBS: u8 = 0x1E;
/// When the round has ended, he falls.
const LETS_GO: Do = When(Is(has_ended), &[Part(0xE), Speed([0, 0, 0, -0xB000]), ShowUsual(0x21)]);
fn has_ended(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.ending.is_near()
}
fn waits(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.hold.count != 0
}
fn is_usual(player: &mut Player, _: &mut Scene<'_>) -> bool {
    matches!(player.action, Action::Special { special, .. } if !special.is_super)
}
/// Where he goes along the cage, near of the other one: at one of the sides or over them.
fn choose_place(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const COLUMNS: [i16; 3] = [-0x50, 0x50, 0];
    const ROWS: [i16; 4] = [0x70, 0x58, 0x40, 0x28];
    const PLACES: u8 = 12;
    let index = usize::from(scene.random.roll() & 0x1F) % usize::from(PLACES);
    let x = scene.other.column() + COLUMNS[index / ROWS.len()] - player.column();
    let y = (FLOOR >> 16) as i16 + ROWS[index % ROWS.len()] - player.row();
    let (steps, faster) = match x.unsigned_abs() {
        0x80.. => (0x80, 1),
        0x40.. => (0x40, 2),
        _ => (0x20, 3),
    };
    player.hold.count = steps;
    let [x, y] = [x, y].map(|away| i32::from(away) << (faster + 8));
    player.motion = Motion { x, y, more_x: 0, more_y: 0 };
    Ok(false)
}
fn dive_from_cage(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = player.wants_right;
    player.action = Action::Special { special: Special { id: 6, is_super: false }, part: 8 };
    Ok(false)
}
fn dive_more_from_cage(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right = player.wants_right;
    player.action = Action::Special { special: Special { id: 0x12, is_super: true }, part: 0xC };
    Ok(false)
}
/// Which line of the stage he moves with, while he is in the cage (`$26`).
pub(in crate::alpha) fn line(player: &Player) -> i16 {
    const CAGE: i16 = 7;
    match player.action {
        Action::Special { special: Special { id: CLIMBS, .. }, part: 6..0xE }
            if player.character.index == 28 =>
        {
            CAGE
        }
        _ => 0,
    }
}

const UP: &[Do] = &[Step, Move, Also(Is(falls_marked), &[Next, Raise(0x48)])];
fn falls_marked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && player.animation.frame.mark != 0
}
const AGAIN: &[Do] = &[Rise(0x4_9800), Pull(-0x8200)];
const SUPER_THROW: Script = &[
    &[
        BY_STRIDE,
        Call(count_throws),
        SpeedAcross([-2 << 16, 0x800]),
        Part(6),
        Also(Is(is_low), &[Part(2), LandQuietly, All(AGAIN)]),
        Show(0x23),
    ],
    &[BY_STRIDE, Next, All(UP)],
    &[BY_STRIDE, All(UP)],
    &[BY_STRIDE, Step, When(NoMark, &[]), Next],
    &[BY_STRIDE, When(Stays, &[]), Next, LandQuietly, Call(keep), Call(hurt_more)],
    &[
        BY_STRIDE,
        When(Playing, &[Step]),
        Next,
        SpeedAcross([-2 << 16, 0x800]),
        Pull(-0x7E00),
        When(IsLastTime, &[Rise(0x9_3000), Pull(-0x4100), Show(0x24)]),
        Part(4),
        Rise(0x4_9800),
        Show(0x23),
    ],
    &[BY_STRIDE, All(UP)],
    &[BY_STRIDE, Move, When(NoMark, &[Step]), Next, Pull(-0x1_0400)],
    &[BY_STRIDE, When(Stays, &[]), Next, LandQuietly, Call(keep), Call(hurt_most)],
    &[BY_STRIDE, Also(NoMark, &[Next, Call(keep), Throw(0x3F)]), Step],
    &[BY_STRIDE, When(Over, &[Crouch]), Step],
    &[BY_STRIDE, Next, Call(look_to_side), Freeze, Show(0x22)],
    &[BY_STRIDE, When(Playing, &[Step]), Part(0), Unfreeze],
];
/// One more with each level.
fn count_throws(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = player.last_strength / 2 + 1;
    Ok(false)
}
fn hurt_more(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow(scene, &[Shake(0x1E), Hurt(0x3A + player.last_strength)])
}
fn hurt_most(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.follow(scene, &[Shake(0x3C), Hurt(0x39 + player.last_strength)])
}

/// He turns up in the air, with style V.
const FLIP_KICK: Script = &[
    &[Next, Bind, NotLow, ShowBy(0x2B)],
    &[Step, Also(NoMark, &[Next, Fly, LaunchPairsBy(0x6_9082)]), Step],
    &[When(Lands, &[Next, Land, Unbind, ShowBy(0x2E)]), Step],
    CROUCHES,
];

const SAFE: Do = SafeFromHolds(8);
const SUPER_KICK: Script = &[
    &[Next, SAFE, Spend, Threaten, ShowBy(0x31)],
    &[SAFE, Also(Marked, &[Next, Freeze]), Step],
    &[Also(NoMark, &[Next, All(GO), Safe([4, 0xD, 0x1B]), Fly, SlideBy(0x6_91D8)]), Step],
    &[ACROSS, Also(Marked, &[Next, LaunchPairsBy(0x6_9224)]), Step],
    &[When(Lands, &[Next, Land, Unbind, ShowBy(0x34)]), Step],
    &[When(Over, &[Crouch]), Step],
];

/// The claw goes through the other one.
const SUPER_CLAW: Script = &[
    &[Next, SAFE, Spend, Threaten, Show(0x37)],
    &[SAFE, Also(Marked, &[Next, Freeze]), Step],
    &[Also(NoMark, &[Next, Unfreeze, Safe([0; 3]), Call(forget_hit)]), Step],
    &[
        Put(Place::Nothing),
        When(Over, &[Stand]),
        When(Is(has_hit), &[GrabAs(Reach::Surely, 0x61, &[Next, Show(0x38)]), Step]),
        Step,
    ],
    &[Step, When(Marked, &[ClearMark, Next, Throw(0x61)])],
    &[Step, When(Over, &[Crouch]), Also(Marked, &[ClearMark, Dash(-0x14)])],
];

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => FLIP_BACK,
        2 => HOP_BACK,
        4 => ROLL,
        6 => DIVE,
        8 => THROW_DOWN,
        0xA => RUSH,
        0xC => ANSWER,
        0xE => ANSWER_V,
        0x12 => SUPER_DIVE,
        0x14 => SUPER_THROW,
        0x16 => PROVOKE,
        0x18 => FLIP_KICK,
        0x1A => SUPER_KICK,
        0x1C => SUPER_CLAW,
        CLIMBS => CLIMB,
        _ => return None,
    })
}
