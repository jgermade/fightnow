//! *Rolento*.

use super::{
    super::{
        FLOOR, Player,
        computer::Computer,
        effects::{self, LOW_DUST},
        motion::{Eye, P236},
        player::{Action, Animation, Jump},
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{Cast, Class, GRENADE, STAFF, WHISTLE},
        special::weakest,
    },
    FINISH, is_at_edge, rises,
};
use crate::{
    DataError,
    alpha::{
        character::{Frame, List, Motion, Way},
        sound::common,
    },
};

// What he remembers: that he has pressed a button, and which one.
const HAS_ASKED: usize = 0;
const WHICH: usize = 1;

const PUNCHES: u16 = 7;
const ALL: u16 = 0x77;

/// They stand when it ends, and blows can stop it before.
const RECOVER: Part = &[When(Over, &[Stand]), AllowBlows, Step];

fn has_asked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_ASKED] != 0
}
fn has_not_asked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[HAS_ASKED] == 0
}
fn forget_ask(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_ASKED] = 0;
    Ok(false)
}
/// The number of the first button that he has just pressed.
fn button(player: &Player) -> i16 {
    let pressed = player.pressed >> 8;
    let pressed = if pressed & PUNCHES != 0 { pressed } else { pressed >> 4 };
    if pressed & PUNCHES == 0 { 0 } else { weakest(pressed & PUNCHES).into() }
}
/// The computer does something else in this step, by what the order says.
fn ask_alone(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    let has_asked = player.doing.more[HAS_ASKED] != 0;
    let stick = player.asked_stick();
    let sinks = player.motion.y < 0;
    let distance = player.distance as u16;
    let Some(computer) = &mut player.computer else { return false };
    let plan = &mut computer.plan;
    match stick {
        1 => false,
        2 => true,
        3 => sinks,
        4 => {
            plan.wait -= 1;
            plan.wait < 0 && {
                let button = match distance {
                    ..0x58 => return false,
                    0x58..0x90 => 0,
                    0x90..0xC0 => 2,
                    _ => 4,
                };
                plan.button = button;
                true
            }
        }
        5 if has_asked => true,
        5 => {
            plan.wait -= 1;
            plan.wait < 0 && {
                plan.button = plan.button.wrapping_sub(1);
                (plan.button as i8) >= 0 && {
                    wait_alone(computer, scene);
                    true
                }
            }
        }
        _ => {
            plan.wait -= 1;
            plan.wait < 0
        }
    }
}
/// What it is going to do, and when.
fn plan(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BUTTONS: [(u8, bool); 16] = [
        (0, false),
        (2, false),
        (4, false),
        (0, true),
        (2, true),
        (4, true),
        (0, false),
        (2, false),
        (4, false),
        (0, true),
        (2, true),
        (4, true),
        (0, false),
        (0, true),
        (2, false),
        (2, true),
    ];
    let [stick, strength] = [player.asked_stick(), player.last_strength];
    let Some(computer) = &mut player.computer else { return Ok(false) };
    match stick {
        1 => {}
        2 | 3 => (computer.plan.button, computer.plan.is_kick) = (strength, false),
        4 => wait_alone(computer, scene),
        5 => {
            (computer.plan.button, computer.plan.is_kick) = (strength / 2, false);
            wait_alone(computer, scene);
            computer.plan.wait += computer.plan.wait >> 1;
        }
        _ => {
            wait_alone(computer, scene);
            let index = scene.random.roll() & 0xF;
            (computer.plan.button, computer.plan.is_kick) = BUTTONS[usize::from(index)];
        }
    }
    Ok(false)
}
const PLAN: Do = Call(plan);
/// The better it plays, the sooner.
fn wait_alone(computer: &mut Computer, scene: &mut Scene<'_>) {
    const MORE: [i16; 32] = [
        0x1E, 0x1A, 0x18, 0x16, 0x14, 0x12, 0x10, 0xF, 0xE, 0xD, 0xC, 0xB, 0xA, 0xA, 9, 9, 8, 7, 6,
        5, 4, 4, 3, 3, 2, 2, 2, 2, 1, 1, 1, 1,
    ];
    let random = i16::from(scene.random.roll() & 0x1F);
    computer.plan.wait = random + MORE[usize::from(computer.level & 0x1F)];
}
/// The button that the computer has asked for, and whether it is a kick.
fn button_alone(player: &Player) -> (i16, bool) {
    player.computer.as_ref().map_or((0, false), |one| (one.plan.button.into(), one.plan.is_kick))
}
/// The same animation, or the next ones for the other buttons.
fn show_by_button<const SHOW: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    let which = player.doing.more[WHICH] as u8 / 2;
    player.follow_one(scene, Show(SHOW + which))
}

/// He jumps, and throws a blade if he presses another button. With style V active there are two of them.
const THROWS_IN_AIR: Script = &[
    &[Next, Bind, Call(forget_ask), StopUp, Pull(0), Gain(3), PLAN, ShowBy(0xC)],
    &[
        Call(ask_blade),
        Also(
            Mark(1),
            &[Next, ClearMark, Fly, StopAcross, RiseBy(0x4_FE9E), Call(fall_by_strength)],
        ),
        Step,
    ],
    &[
        Call(ask_blade),
        When(Sinks, COMES_DOWN),
        When(Is(is_low), &[Step]),
        When(Is(has_not_asked), &[Step]),
        Next,
        ShowBy(0xF),
    ],
    &[Also(Mark(1), &[Call(throw_blade), Next, ClearMark, Wait(2)]), Step],
    &[When(TimeIsOut, &[Next, StopUp, Pull(-0x8000), Hurry, Step])],
    &[When(Floats, &[Step]), All(COMES_DOWN)],
    RECOVER,
];
const COMES_DOWN: &[Do] = &[Part(0xC), Land, Unbind, Show(0x12)];
fn fall_by_strength(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.more_y = [-0x6800, -0x7800, -0x8800][usize::from(player.last_strength / 2)];
    Ok(false)
}
fn is_low(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const NEAR: i32 = 0x18 << 16;
    player.row() <= ((FLOOR + NEAR) >> 16) as i16
}
fn ask_blade(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() {
        if player.doing.more[HAS_ASKED] == 0 && ask_alone(player, scene) {
            player.doing.more[HAS_ASKED] = 1;
            player.doing.more[WHICH] = button_alone(player).0;
        }
        return Ok(false);
    }
    if player.doing.more[HAS_ASKED] == 0 && player.pressed >> 8 & ALL != 0 {
        player.doing.more[HAS_ASKED] = 1;
        player.doing.more[WHICH] = button(player);
    }
    Ok(false)
}
fn throw_blade(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let which = player.doing.more[WHICH] as u8;
    let number = which.wrapping_sub(player.last_strength);
    if scene.shots.add_numbered(player, &Cast::new(STAFF, number, 0xC), 0) {
        player.follow(scene, &[StopAcross, StopUp])?;
    }
    Ok(false)
}

/// He jumps back to the edge of the view, and from there to the other side. Then he can hit with any button.
const JUMPS_FROM_WALL: Script = &[
    &[Next, Call(forget_ask), Bind, Gain(2), PLAN, Show(0x27)],
    &[
        When(Playing, &[Step]),
        Next,
        Fly,
        Rise(0x6_8000),
        Pull(-0x4800),
        Call(go_far_back),
        Show(0x28),
    ],
    &[
        When(Sinks, FROM_WALL_TO_FLOOR),
        When(Is(is_not_high), &[Step]),
        When(Is(is_not_at_wall), &[Step]),
        Next,
        StopUp,
        Pull(0),
        Say(common::LAND),
        Show(0x29),
    ],
    &[
        Call(ask_blow),
        When(Playing, &[Step]),
        Next,
        Speed([6 << 16, 9 << 16, 0, -0x8000]),
        Show(0x2A),
    ],
    &[
        Call(ask_blow),
        Move,
        Call(steer::<3>),
        When(Is(has_asked), &[Next, Call(hit_in_air)]),
        When(Is(is_under), FROM_WALL_TO_FLOOR),
        Step,
    ],
    &[Move, Call(steer::<5>), When(Is(is_under), FROM_WALL_TO_FLOOR), Step],
    &[When(Playing, &[AllowBlows, Step]), Stand],
];
const FROM_WALL_TO_FLOOR: &[Do] = &[Part(0xC), Land, Unbind, Show(0x2B)];
fn is_under(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() < (FLOOR >> 16) as i16
}
fn is_not_high(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const NEAR: i32 = 0x30 << 16;
    player.row() < ((FLOOR + NEAR) >> 16) as i16
}
/// It is behind him.
fn is_not_at_wall(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.edge.is_none() || is_at_edge(player, scene)
}
/// He gets as far from the other one as he can.
fn go_far_back(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const FAR: i32 = 0x180 << 16;
    const STEPS: i32 = 5;
    let away = scene.other.x.wrapping_sub(player.x).wrapping_abs();
    player.motion.x = player.ahead(-(FAR - away)) >> STEPS;
    player.motion.more_x = 0;
    Ok(false)
}
fn ask_blow(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() {
        if player.doing.more[HAS_ASKED] == 0 && ask_alone(player, scene) {
            player.doing.more[HAS_ASKED] = 1;
            let (button, is_kick) = button_alone(player);
            (player.last_strength, player.last_is_kick) = (button as u8, is_kick);
        }
        return Ok(false);
    }
    let pressed = player.pressed >> 8 & ALL;
    if player.doing.more[HAS_ASKED] == 0 && pressed != 0 {
        player.doing.more[HAS_ASKED] = 1;
        player.last_strength = button(player) as u8;
        player.last_is_kick = pressed & PUNCHES == 0;
    }
    Ok(false)
}
/// The stick moves him a bit.
fn steer<const COLUMNS: i32>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const RIGHT: u16 = 1;
    const LEFT: u16 = 2;
    player.x += match player.raw & (RIGHT | LEFT) {
        0 => 0,
        RIGHT => COLUMNS << 16,
        _ => -COLUMNS << 16,
    };
    Ok(false)
}
fn hit_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const PUNCH: u8 = 0x18;
    const KICK: u8 = 0x1B;
    let strength = player.last_strength / 2;
    player.gain(strength);
    let first = if player.last_is_kick { KICK } else { PUNCH };
    player.show_from(scene.program, List::Fourth, first + strength)?;
    Ok(false)
}

/// He comes down on his staff, and jumps once more.
const JUMPS_AGAIN: Script = &[
    &[Next, Bind, Gain(2), Call(fall_faster), All(COMES_ON_STAFF)],
    COMES_ON_STAFF,
    &[When(Playing, &[Step]), Next, Fly, Call(bounce)],
    &[When(Flies, &[Step]), Next, Land, StopAttack, Unbind, Show(5)],
    FINISH,
];
const COMES_ON_STAFF: Part =
    &[When(Falls, &[Next, LandQuietly, StopAttack, Show(2)]), Call(come_near)];
fn fall_faster(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.more_y -= 0x6000;
    Ok(false)
}
fn come_near(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let up = player.row().wrapping_sub((FLOOR >> 16) as i16) as u16;
    let what = match up {
        0..=0x10 => Show(7),
        0x11..=0x20 => Show(6),
        _ => Step,
    };
    player.follow_one(scene, what)
}
fn bounce(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.way == Way::Back {
        player.follow(scene, &[Speed([-4 << 16, 5 << 16, 0x500, -0x5000]), Show(4)])
    } else {
        player.follow(scene, &[Speed([0x3_8000, 5 << 16, -0x500, -0x5000]), Show(3)])
    }
}

const HIGH_JUMP: Script = &[
    &[Next, Bind, Show(8)],
    &[When(Playing, &[Step]), Call(go_on_jumping), NotLow, Unbind, Fly, Call(jump_high)],
];
fn go_on_jumping(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Jump(Jump::Air);
    Ok(false)
}
fn jump_high(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() {
        // It only asks for one of two ways, and goes forward with both.
        player.way = Way::Forward;
    }
    if player.way == Way::Back {
        player.follow(scene, &[Speed([-0x7_8000, 0x7_4000, 0x500, -0x5A00]), Show(0xB)])
    } else {
        player.follow(scene, &[Speed([0x7_8000, 7 << 16, -0x500, -0x5A00]), Show(0xA)])
    }
}

const GO: &[Do] = &[ClearMark, Unfreeze, StopOther([0, 2, 5]), Safe([1, 2, 3])];
/// Some of the frames say that it is not yet.
const FREEZES: &[Do] = &[Also(NotMark(2), &[Freeze, Call(freeze_once)])];
fn freeze_once(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.frame.mark = 2;
    Ok(false)
}
const STARTS: Part = &[Step, When(Marked, FREEZES), Next, All(GO)];

/// Others throw many blades from above for him.
const SUPER_BLADES: Script = &[
    &[Next, Spend, Threaten, Show(0x3E)],
    &[Step, When(Playing, FREEZES), Next, All(GO), Show(0x3F)],
    &[Step, When(Over, &[Stand]), When(NoMark, &[]), ClearMark, Call(throw_blades)],
];
fn throw_blades(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// The three of them, one after another.
    const FIRST: u8 = 6;
    for index in 0..3 * (player.last_strength / 2 + 1) {
        let blades = Cast {
            variant: FIRST + 2 * (index % 3),
            class: Class::Heavy,
            fades: [0; 2],
            ..Cast::new(STAFF, 0, 0)
        };
        scene.shots.add_numbered(player, &blades, index);
    }
    Ok(false)
}

/// He slides back while he throws grenades.
const SUPER_GRENADES: Script = &[
    &[Next, Spend, Threaten, Show(0x2F)],
    &[
        All(STARTS),
        StopUp,
        Pull(0),
        SpeedAcross([-5 << 16, 0]),
        Call(count_grenades),
        Times(0),
        THROW_GRENADE,
        Show(0x30),
    ],
    &[
        Move,
        Also(Is(throws_third), &[Voice(0xD)]),
        When(Is(throws_last), &[Next, Show(0x31)]),
        Also(Mark(1), &[ClearMark, THROW_GRENADE]),
        Step,
    ],
    FINISH,
];
fn count_grenades(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.last_strength / 2 + 1;
    Ok(false)
}
fn throws_third(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark == 1 && player.doing.times == 2
}
fn throws_last(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark == 1 && {
        player.hold.count = player.hold.count.wrapping_sub(1);
        player.hold.count > 0x7F
    }
}
const THROW_GRENADE: Do = Call(throw_grenade);
fn throw_grenade(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let grenade = Cast {
        variant: player.doing.times,
        hits: [0xFFF; 3],
        class: Class::Heavy,
        fades: [0; 2],
        ..Cast::new(GRENADE, 0, 0)
    };
    if scene.shots.add_numbered(player, &grenade, 0) {
        player.doing.times += 1;
    }
    Ok(false)
}

/// A wire goes along the floor. If it reaches the other one, he goes behind them and pulls.
const SUPER_WIRE: Script = &[
    &[Next, Call(start_wire), Spend, Threaten, Show(0x32)],
    &[Step, When(Marked, FREEZES), Next, All(GO), GoBy(0x5_08A4), ShowBy(0x35)],
    &[
        When(Mark(0x80), &[Step]),
        Call(send_wire),
        When(Is(wire_ends), WIRE_ENDS),
        Call(take_with_wire),
    ],
    &[Call(pull), Put(Place::Still)],
    FINISH,
];
const WIRE_ENDS: &[Do] = &[Part(8), Call(show_wire_end), Show(0x38)];
fn show_wire_end(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::wire_ends(player, wire_column(player)));
    Ok(false)
}
fn start_wire(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.reaches = 0;
    Ok(false)
}
fn send_wire(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.reaches += player.motion.x;
    let wire = effects::wire(player, wire_column(player), scene.asked.view.pictures);
    player.made.extend(wire);
    Ok(false)
}
fn wire_column(player: &Player) -> i16 {
    ((player.doing.reaches >> 16) as i16).wrapping_add(player.column())
}
fn wire_ends(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    const FAR: u16 = 0x180;
    player.animation.is_over() || wire_column(player).wrapping_sub(scene.asked.view.x) as u16 > FAR
}
// The first blow of the wire, and the lists of what is seen while he has somebody, by how far they are.
const WIRE: u8 = 0x3E;
const PULLS: u32 = 0x20_40D8;
fn take_with_wire(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const NEAREST: i16 = 0x10;
    const LAST: u16 = 0x2C;
    let blow = WIRE + player.last_strength / 2;
    match player.grab_from(scene, blow, wire_column(player))? {
        None => player.follow_one(scene, Step),
        Some(false) => {
            player.follow_one(scene, Light(0x41))?;
            player.follow(scene, WIRE_ENDS)
        }
        Some(true) => {
            player.set_part(|part| part + 2);
            player.doing.more[WHICH] = 0;
            player.harm.safe = 0xFF;
            scene.other.hold.is_left_out = false;
            let away = scene.other.column().wrapping_sub(player.column()).wrapping_abs();
            let index = (away.wrapping_sub(NEAREST) as u16 >> 3).min(LAST);
            let frame = Frame::read(scene.program, PULLS + 0x14 * u32::from(index))?;
            player.animation = Animation::new(frame);
            player.made.push(effects::pole(player));
            player.follow_one(scene, Put(Place::Still))
        }
    }
}
/// What he does while he has them in the wire has many parts of its own.
const PULL: Script = &[
    &[MORE, Wait(0x20), Light(0x42)],
    &[When(TimeIsOut, &[MORE, Safe([0; 3]), Show(0x33)])],
    &[Also(NoMark, &[MORE, Fly, Call(jump_over)]), Step],
    &[
        SLOWS,
        When(Is(rises), &[Step]),
        MORE,
        Voice(0x1B),
        Wait(6),
        StopAcross,
        StopUp,
        Pull(-0xC000),
    ],
    &[When(Is(waits), &[Step]), SLOWS, MORE, Call(start_to_pull), Step],
    &[PULLED, SLOWS, Also(Is(is_under), &[MORE, Hurry, LandQuietly]), Step],
    &[
        PULLED,
        Step,
        When(Playing, &[]),
        MORE,
        ClearMark,
        Call(let_fall),
        Call(hurt_twice),
        Show(0x34),
    ],
    &[
        Step,
        When(Marked, &[]),
        PULLED,
        When(Is(other_is_up), &[]),
        Next,
        Call(end_pull),
        Shake(0x18),
        Light(0x43),
        Throw(0x43),
    ],
];
fn pull(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let part = player.doing.more[WHICH] as usize;
    if let Some(list) = PULL.get(part) {
        player.follow(scene, list)?;
    }
    Ok(false)
}
const MORE: Do = Call(go_on);
fn go_on(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WHICH] += 1;
    Ok(false)
}
fn waits(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count = player.hold.count.wrapping_sub(1);
    player.hold.count <= 0x7F
}
/// His speed is always ahead here.
fn jump_over(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion = Motion { x: 9 << 16, y: 5 << 16, more_x: -0xC000, more_y: -0x8000 };
    Ok(false)
}
const SLOWS: Do = Call(go_slower);
fn go_slower(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.motion.x != 0 {
        player.x = player.x.wrapping_add(player.ahead(player.motion.x));
        player.motion.x = (player.motion.x + player.motion.more_x).max(0);
    }
    player.move_straight();
    Ok(false)
}
fn start_to_pull(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const STEPS: i32 = 4;
    let x = player.x.wrapping_sub(scene.other.x) >> STEPS;
    player.doing.pulls = Motion { x, y: 0, more_x: 0, more_y: 0x8000 };
    Ok(false)
}
const PULLED: Do = Call(pull_other);
fn pull_other(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let pulls = &mut player.doing.pulls;
    scene.other.x = scene.other.x.wrapping_add(pulls.x);
    pulls.x += pulls.more_x;
    scene.other.y = scene.other.y.wrapping_add(pulls.y);
    pulls.y += pulls.more_y;
    Ok(false)
}
fn let_fall(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.pulls = Motion { x: 0, y: -8 << 16, more_x: 0, more_y: -0x8000 };
    Ok(false)
}
fn hurt_twice(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let blow = WIRE + player.last_strength / 2;
    player.follow(scene, &[Shake(0x18), HurtMore(blow), Hurt(blow)])
}
fn other_is_up(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.row() >= (FLOOR >> 16) as i16
}
fn end_pull(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WHICH] = 0;
    scene.other.y = FLOOR;
    scene.other.x &= !0xFFFF;
    scene.other.harm.has_fallen = true;
    Ok(false)
}

/// He turns with his staff, up to three times if he does the motion again.
const CIRCLES: Script = &[
    &[Next, Wait(0x3C), Times(0x3C), Bind, FORGETS, Gain(4), PLAN, RUNS, Show(0x13)],
    &[
        When(TimeIsOut, &[Call(end_circles::<0>)]),
        When(Is(goes_again), &[Next, Wait(0x3C), Times(0x3C), FORGETS, RUNS, Show(0x14)]),
        Call(look_again),
        Step,
        GOES,
    ],
    &[
        When(TimeIsOut, &[Call(end_circles::<1>)]),
        When(Is(goes_again), &[Next, Wait(0x28), RUNS, Show(0x15), GOES]),
        Call(look_again),
        Step,
        GOES,
    ],
    &[When(TimeIsOut, &[Call(end_circles::<2>)]), Step, GOES],
    &[When(Over, &[Stand]), AllowBlows, Step, GOES],
];
const RUNS: Do = SlideBy(0x5_0E94);
/// Where the motion that he does again is.
const AGAIN: usize = 8;
const FORGETS: Do = Call(forget_motion);
fn forget_motion(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HAS_ASKED] = 0;
    player.motions[AGAIN] = Default::default();
    player.motions[AGAIN].by_look();
    Ok(false)
}
fn goes_again(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.animation.frame.stride & 1 != 0 && has_asked(player, scene)
}
fn look_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = player.doing.times.wrapping_sub(1);
    if player.doing.times > 0x7F {
        return Ok(false);
    }
    if player.is_alone() {
        if ask_alone(player, scene) {
            forget_motion(player, scene)?;
            player.doing.more[HAS_ASKED] = 1;
        }
        return Ok(false);
    }
    let input = player.input();
    let style = player.character.style;
    let has_shadows = player.shadows.is_some();
    let mut eye = Eye { program: scene.program, random: scene.random, input, style, has_shadows };
    let motion = &mut player.motions[AGAIN];
    motion.by_look();
    if motion.look(P236, &mut eye)? && input.moved() >> 8 & PUNCHES != 0 {
        forget_motion(player, scene)?;
        player.doing.more[HAS_ASKED] = 1;
    }
    Ok(false)
}
fn end_circles<const TIMES: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.follow(scene, &[Part(8), Unbind, Show(0x16 + TIMES), GOES])
}
/// He goes as far as the frame says, or slides until he stops.
const GOES: Do = Call(goes);
fn goes(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SLIDES: u8 = 0x80;
    const EVERY: u8 = 3;
    let mark = player.animation.frame.mark;
    if mark == 0 {
        return Ok(false);
    }
    if mark & SLIDES == 0 {
        player.dash(mark.into());
        player.animation.frame.mark = 0;
        player.raise_dust(scene.program, LOW_DUST, 0, scene.random)?;
        return Ok(false);
    }
    if player.motion.x != 0 {
        player.x = player.x.wrapping_add(player.motion.x);
        player.motion.x += player.motion.more_x;
        if player.motion.x ^ player.motion.more_x >= 0 {
            [player.motion.x, player.motion.more_x] = [0; 2];
        }
    }
    if scene.asked.view.pictures & EVERY == 0 {
        player.raise_dust(scene.program, LOW_DUST, 0, scene.random)?;
    }
    Ok(false)
}

const PROVOKE: Script = &[
    &[Next, NotLow, Bind, Taunt, Show(0x2E)],
    &[Also(Mark(1), &[Next, ClearMark, Call(show_bomb), Cast(&BOMB)]), Step],
    &[When(Playing, &[Step]), Unbind, Stand],
];
fn show_bomb(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.made.push(effects::bomb(player, effects::Falls::Bounces));
    Ok(false)
}
const BOMB: Cast = Cast { hits: [0xFFF; 3], fades: [0; 2], ..Cast::new(WHISTLE, 0, 0) };

const ANSWER: Script =
    &[&[Next, NotLow, Shine, Show(0x2C)], &[When(Playing, &[Step, GOES]), Crouch]];
const ANSWER_IN_AIR: Script = &[
    &[Next, NotLow, Shine, Show(0x2D)],
    &[
        Step,
        When(Playing, &[]),
        Next,
        Fly,
        ClearMark,
        Speed([0xD << 16, 4 << 16, -0x2000, -0x8000]),
    ],
    &[When(Floats, &[]), Next, LandWhole, Face, Crouch],
];

/// He rolls back, and jumps ahead if he presses a punch.
const ROLLS: Script = &[
    &[Next, Bind, StopUp, Pull(0), Wait(8), SpeedAcross([-5 << 16, 0]), PLAN, ShowBy(0x19)],
    &[
        When(Is(jumps_ahead), &[Next, Gain(4), Call(show_by_button::<0x1C>)]),
        Move,
        When(Playing, &[Step]),
        SaveOther,
        Unbind,
        Crouch,
    ],
    &[Also(NoMark, &[Next, Fly, SayLand, Call(jump_ahead)]), Step],
    &[When(Floats, &[Step]), Next, Land, Unbind, Show(0x1F)],
    RECOVER,
];
fn jumps_ahead(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    if player.is_alone() {
        // Without a button, it is the strongest one.
        player.doing.more[WHICH] = 4;
        return player.animation.frame.mark == 0 && ask_alone(player, scene);
    }
    let asks = player.animation.frame.mark == 0 && player.pressed >> 8 & PUNCHES != 0;
    if asks {
        player.doing.more[WHICH] = button(player);
    }
    asks
}
fn jump_ahead(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let speed = [0x3_0000, 0x4_8000, 0x6_0000][player.doing.more[WHICH] as usize / 2];
    player.motion = Motion {
        x: player.ahead(speed),
        y: 0x9_8000,
        more_x: player.ahead(0x1000),
        more_y: -0xA000,
    };
    Ok(false)
}

/// He jumps back, and then goes ahead with his staff or jumps again.
const SPRINGS: Script = &[
    &[Next, Call(forget_ask), Bind, PLAN, Show(0x20)],
    &[Also(Marked, &[Next, Fly, Speed([-5 << 16, 0x4_8000, 0x1800, -0x5000])]), Step],
    &[Call(ask_spring), When(Floats, &[Step]), Next, Land, Call(super::forget_hit), Show(0x21)],
    &[Call(ask_spring), When(Playing, &[Step]), Call(spring)],
    &[
        Move,
        When(Is(has_touched), LEAVES),
        When(TimeIsOut, SPRING_ENDS),
        When(Is(is_at_edge), LEAVES),
        Call(leave_dust),
        Step,
    ],
    &[When(Playing, &[Step]), Next, Fly, Show(0x25), All(SPRINGS_AWAY)],
    SPRINGS_AWAY,
    RECOVER,
];
const SPRINGS_AWAY: Part = &[When(Floats, &[Step]), Part(0xE), LandWhole, Unbind, Show(0x26)];
/// He is on the floor already, and nothing is heard (`0x51530`).
const SPRING_ENDS: &[Do] = &[Part(0xE), LandQuietlyWhole, Unbind, Show(0x26)];
const LEAVES: &[Do] = &[
    When(Is(is_free), SPRING_ENDS),
    Next,
    Fly,
    Speed([-2 << 16, 8 << 16, -0x1000, -0x8000]),
    Step,
];
fn is_free(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.is_free
}
fn has_touched(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.has_hit || player.was_guarded
}
/// The three punches at once do it all again.
fn ask_spring(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const AGAIN: i16 = -1;
    if player.is_alone() {
        if player.animation.frame.mark == 0
            && player.doing.more[HAS_ASKED] == 0
            && ask_alone(player, scene)
        {
            player.doing.more[HAS_ASKED] = 1;
            player.doing.more[WHICH] = button_alone(player).0;
        }
        return Ok(false);
    }
    let pressed = player.pressed >> 8;
    if player.animation.frame.mark == 0
        && player.doing.more[HAS_ASKED] == 0
        && pressed & PUNCHES != 0
    {
        player.doing.more[HAS_ASKED] = if pressed & 0xFF == PUNCHES { AGAIN } else { 1 };
        player.doing.more[WHICH] = button(player);
    }
    Ok(false)
}
fn spring(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let asked = player.doing.more[HAS_ASKED];
    if asked == 0 || asked < 0 && (player.is_beaten() || scene.other.is_beaten()) {
        return player.follow(scene, &[Unbind, Crouch]);
    }
    if asked < 0 {
        return player.follow(scene, &[Part(2), Call(forget_ask), Bind, Gain(6), Show(0x20)]);
    }
    player.hold.count = [0x10, 0x14, 0x18][player.doing.more[WHICH] as usize / 2];
    player.follow(
        scene,
        &[
            Next,
            Gain(4),
            Voice(0xC),
            Voice(7),
            Speed([3 << 16, 0, 0x8000, 0]),
            Times(7),
            Call(show_by_button::<0x22>),
        ],
    )
}
fn leave_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const EVERY: u8 = 7;
    player.doing.times = player.doing.times.wrapping_add(1) & EVERY;
    if player.doing.times == 0 {
        player.follow_one(scene, Smoke(0))?;
    }
    Ok(false)
}

/// With a low kick in the air he comes down on his staff and jumps again.
const LANDS_ON_STAFF: Script = &[
    &[Next, Bind, Call(halve_across), Gain(1), Show(0x39), All(FALLS_ON_STAFF)],
    FALLS_ON_STAFF,
    &[When(Playing, &[Step]), Next, Fly, NotLow, Call(bounce)],
    &[
        Also(Falls, &[]),
        When(Is(rises), &[Step]),
        Unbind,
        When(Is(is_not_a), &[Call(go_on_jumping)]),
        Next,
        Step,
    ],
    &[
        Also(Falls, &[]),
        When(Is(does_it_again), &[]),
        When(Is(is_not_under), &[Step]),
        LandWhole,
        Crouch,
    ],
];
const FALLS_ON_STAFF: Part = &[When(Flies, &[Step]), Next, LandQuietly, StopAttack, Show(2)];
fn halve_across(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x >>= 1;
    Ok(false)
}
fn is_not_a(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.character.style != crate::alpha::character::Style::A
}
fn is_not_under(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    !is_under(player, scene)
}
fn does_it_again(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    const BACK: u16 = 1;
    const DOWN: u16 = 4;
    const MEDIUM_KICK: u16 = 0x20;
    const NEAR: i32 = 0x10 << 16;
    let stick = player.input().held_by_look;
    if stick & DOWN == 0 || player.pressed >> 8 & MEDIUM_KICK == 0 {
        return false;
    }
    if !player.is_beaten()
        && !scene.other.is_beaten()
        && player.row() > ((FLOOR + NEAR) >> 16) as i16
    {
        player.way = if stick & BACK != 0 { Way::Back } else { Way::Forward };
        player.set_part(|_| 0);
        player.looks_right = player.wants_right;
        player.is_attacking = true;
    }
    true
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => THROWS_IN_AIR,
        2 => JUMPS_FROM_WALL,
        4 => JUMPS_AGAIN,
        6 => HIGH_JUMP,
        8 => SUPER_BLADES,
        0xA => SUPER_GRENADES,
        0xC => SUPER_WIRE,
        0xE => CIRCLES,
        0x10 => PROVOKE,
        0x12 => ANSWER,
        0x14 => ANSWER_IN_AIR,
        0x18 => ROLLS,
        0x1A => SPRINGS,
        0x1C => LANDS_ON_STAFF,
        _ => return None,
    })
}
