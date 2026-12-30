//! *Gen*, who is two characters: each of his stances has moves of its own.

use super::{
    super::{
        Action, Edge, FLOOR, Player, View,
        effects::{self, DUST},
        hits::LARGEST_COMBO,
        hold::{Link, Reach},
        player::{Curse, animations},
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
    },
    ACROSS, SLIDE, forget_hit, has_hit, is_at_edge, is_down, strike_again,
};
use crate::{
    DataError,
    alpha::{
        character::{List, Motion, long},
        hud::won,
    },
    rom::Memory,
};

/// The number of the first of his stances. The other one is 19.
const MANTIS: u8 = 17;

const RECOVER: Part = &[When(Playing, &[AllowBlows, Step]), SaveOther, StandOrCrouch];
/// The same, but blows cannot stop it.
const END: Part = &[When(Playing, &[Step]), SaveOther, StandOrCrouch];

/// He slides if it was that, and goes up or down.
const GLIDES: &[Do] = &[All(SLIDE), MoveStraight];

// What he remembers.
const HITS: usize = 0;
const MOST: usize = 1;
const WHICH: usize = 2;
const ASKED: usize = 3;
const FROM: usize = 4;

fn level(player: &Player) -> usize {
    usize::from(player.last_strength / 2).min(2)
}

/// Many hits with the hand, for as long as he presses buttons for them.
const HANDS: Script = &[
    &[Next, Bind, GainBy(3), ShowByLevel(0x10)],
    &[When(NoMark, &[Step]), Next, Wait(0xF), Call(hit_again)],
    &[Call(hit_again)],
    RECOVER,
];
fn hit_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let buttons = player.input().pressed >> 8;
    strike_again(player, scene, buttons, 0x10)
}

/// He goes up with kicks. Each one that hits can be followed by another one.
const RISING_KICKS: Script = &[
    &[
        Next,
        Bind,
        GainBy(7),
        Call(forget_hit),
        Call(count_kicks),
        LaunchPairsBy(0x5_7A00),
        Dash(0x10),
        Call(show_kick),
    ],
    &[Also(NoMark, &[Next, Fly]), Step],
    &[
        Also(Is(has_hit), &[Next, KICK_UP, Steady, Pull(-0x1000), Wait(0x30), Times(1)]),
        All(GLIDES),
        When(Falling, COMES_DOWN),
        Step,
    ],
    &[All(GLIDES), When(Is(has_ended), COMES_DOWN), Tick, Call(kick_more)],
    &[All(GLIDES), Also(Falling, &[Next, Pull(-0x7000)]), Step],
    &[All(GLIDES), When(Is(is_down), &[Next, Land, Unbind, ShowBy(0x2B)]), Step],
    RECOVER,
];
const COMES_DOWN: &[Do] = &[Part(0xA), Pull(-0x6000), Show(0x2E)];
const KICK_UP: Do = Jump([0xC000, 0x1_9000]);
fn count_kicks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HITS] = 0;
    player.doing.more[MOST] = [5, 6, 7][level(player)];
    Ok(false)
}
fn show_kick(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = [0x16, 0x1C, 0x23][level(player)] + player.doing.more[HITS] as u8;
    player.follow_one(scene, Show(index))
}
fn has_ended(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count == 0
}
/// The next kick is with the same button. The time that he has for it is what the last one took.
fn kick_more(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.times = player.doing.times.wrapping_add(1);
    let is_asked = if player.is_alone() {
        const SOON: u8 = 5;
        const HIGHER: i16 = 0x10;
        player.has_hit
            && player.hold.count <= SOON
            && scene.other.row().wrapping_sub(player.row()) < HIGHER
            && player.dares(scene, 0x5_9610)?
    } else {
        player.pressed >> 12 >> level(player) & 1 != 0
    };
    if !player.has_hit || !is_asked {
        return player.follow_one(scene, Step);
    }
    player.doing.more[HITS] += 1;
    player.hold.count = player.doing.times.saturating_sub(1);
    player.doing.times = 0;
    player.has_hit = false;
    let [more_x, more_y] = [player.motion.more_x, player.motion.more_y];
    player.follow(scene, &[Voice(0xB), KICK_UP])?;
    [player.motion.more_x, player.motion.more_y] = [more_x, more_y];
    if player.doing.more[HITS] == player.doing.more[MOST] {
        player.follow(scene, &[Next, Slow(-0x2000), Pull(-0x5000)])?;
    }
    show_kick(player, scene)
}

/// He slides with a blow of his hand.
const SLIDING_HAND: Script = &[
    &[Next, Bind, Weaken(2), GainBy(5), Face, ShowBy(0x30)],
    &[Also(Marked, &[Next, Call(go_ahead)]), Step],
    &[ACROSS, Also(NoMark, &[Next, Slow(-0xC000), Wait(3), Weaken(0)]), Step],
    &[
        Also(WaitEnds, &[Wait(3), Call(leave_dust)]),
        When(Over, &[SaveOther, Unbind, StandOrCrouch]),
        Also(HasSlowed, &[StopAcross, Wait(0)]),
        Also(Marked, &[ClearMark, Unbind]),
        AllowBlows,
        Step,
    ],
];
fn go_ahead(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead(0x5_8000);
    Ok(false)
}
fn leave_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.raise_dust(scene.program, DUST, 0, scene.random)?;
    Ok(false)
}

/// He jumps to one of the walls. From there he goes to the ceiling, down, or ahead, and from the ceiling he falls.
const FROM_WALL: Script = &[
    &[Next, Bind, GainBy(5), Show(0x33)],
    &[
        Step,
        When(Marked, &[]),
        Next,
        Fly,
        Call(forget_hit),
        Call(forget_way),
        Call(choose_wall),
        Rise(0xA_5000),
        Pull(-0x8000),
    ],
    &[
        When(Lands, TO_FLOOR),
        When(Is(is_at_wall), &[Next, StopUp, Pull(0), SayLand, Show(0x34)]),
        Step,
    ],
    &[Move, When(Playing, &[Step]), Call(leave_wall)],
    &[Move, When(Is(is_at_ceiling), &[Next, SayLand, Show(0x3C)]), Step],
    &[When(Playing, &[Step]), Call(leave_ceiling)],
    &[When(Lands, &[Part(0x10), Land, Unbind, Call(show_landing)]), Call(show_hit)],
    &[When(Lands, &[Next, Land, Unbind, Show(0x46)]), Step],
    RECOVER,
];
const TO_FLOOR: &[Do] = &[Part(0x10), Land, Unbind, Show(0x46)];
const DROPS: &[Do] = &[Part(0xE), Rise(1 << 16), Pull(-0x6000), Show(0x43)];
const BACK: u16 = 1;
const FORWARD: u16 = 2;
const UP: u16 = 8;
/// How far the ceiling is from the floor.
const CEILING: i32 = 0x8A << 16;
fn stick(player: &Player) -> u16 {
    player.input().held_by_look & 0xF
}
fn forget_way(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WHICH] = 0;
    Ok(false)
}
/// The one behind him, unless the stick is forward.
fn choose_wall(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.looks_right ^=
        if player.is_alone() { scene.random.roll() & 2 != 0 } else { stick(player) & FORWARD != 0 };
    let edge = scene.asked.view.x + if player.looks_right { 0 } else { View::WIDTH };
    let away = (i32::from(edge) << 16).wrapping_sub(player.x);
    player.motion.x = away / [0x18, 0x14, 0x10][level(player)];
    player.motion.more_x = 0;
    Ok(false)
}
/// It is behind him, and he is high enough.
fn is_at_wall(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const HIGH: i16 = 0x48;
    let behind = if player.looks_right { Edge::Left } else { Edge::Right };
    player.row() > (FLOOR >> 16) as i16 + HIGH && player.edge == Some(behind)
}
fn is_at_ceiling(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() >= ((FLOOR + CEILING) >> 16) as i16
}
fn leave_wall(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const AHEAD: u32 = 0x5_7F92;
    const FAR_AHEAD: u32 = 0x5_7FC2;
    const STEPS: i32 = 4;
    let stick = if player.is_alone() { stick_at_wall(player, scene)? } else { stick(player) };
    if stick & UP != 0 {
        player.motion = Motion {
            x: scene.other.x.wrapping_sub(player.x) >> STEPS,
            y: ((FLOOR + CEILING).wrapping_sub(player.y) >> STEPS) + 0x4000,
            more_x: 0,
            more_y: 0,
        };
        return player.follow(scene, &[Next, Show(0x3B)]);
    }
    if stick & BACK != 0 {
        return player.follow(scene, &[SpeedAcross([0x1_8000, 0]), All(DROPS)]);
    }
    player.follow(scene, &[Part(0xC), Call(forget_way)])?;
    if stick & FORWARD != 0 {
        player.follow(scene, &[LaunchPairsBy(FAR_AHEAD), ShowByLevel(0x36)])
    } else {
        player.follow(scene, &[LaunchPairsBy(AHEAD), ShowByLevel(0x35)])
    }
}
/// To where the computer wants to go from each of them.
const DARES_TO_GO: u32 = 0x5_9690;
fn stick_at_wall(player: &Player, scene: &mut Scene<'_>) -> Result<u16, DataError> {
    if !player.dares(scene, DARES_TO_GO)? {
        return Ok(BACK);
    }
    if scene.random.roll() & 1 == 0 {
        return Ok(UP);
    }
    let is_past = scene.other.is_past_or_in_middle(scene.view);
    Ok(if is_past == player.looks_right { FORWARD } else { 0 })
}
fn stick_at_ceiling(player: &Player, scene: &mut Scene<'_>) -> Result<u16, DataError> {
    const NEAR: i16 = 0x10;
    if !player.dares(scene, DARES_TO_GO)? {
        return Ok(UP);
    }
    let away = scene.other.column().wrapping_sub(player.column());
    if away.wrapping_add(NEAR) as u16 <= 2 * NEAR as u16 {
        return Ok(0);
    }
    Ok(if (away >= 0) == player.looks_right { FORWARD } else { BACK })
}
fn leave_ceiling(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let stick = if player.is_alone() { stick_at_ceiling(player, scene)? } else { stick(player) };
    if stick & UP != 0 {
        player.motion.x >>= 2;
        player.motion.more_x = 0;
        return player.follow(scene, DROPS);
    }
    let goes = stick & (BACK | FORWARD) != 0;
    player.doing.more[WHICH] = (!goes).into();
    if goes {
        player.looks_right ^= stick & BACK != 0;
        player.follow(scene, &[Next, Speed([0x2_8000, -0x8000, 0, -0x6000]), ShowByLevel(0x3D)])
    } else {
        player.follow(scene, &[Next, Speed([0, -0x8000, 0, -0x8000]), ShowByLevel(0x3E)])
    }
}
/// It depends on whether he has touched the other one, and on how he was falling.
const HAS_TOUCHED: i16 = 0x80;
fn show_landing(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let way = player.doing.more[WHICH];
    let index = if way & HAS_TOUCHED != 0 { 0x46 } else { 0x47 + way as u8 };
    player.follow_one(scene, Show(index))
}
fn show_hit(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !core::mem::take(&mut player.has_hit) {
        return player.follow_one(scene, Step);
    }
    let index = 0x44_u8.wrapping_add(player.doing.more[WHICH] as u8);
    player.doing.more[WHICH] |= HAS_TOUCHED;
    player.follow_one(scene, Show(index))
}

const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

const FLASH_BY_MARK: Do = Also(Is(has_bit::<2>), &[Call(clear_bit::<2>), Flash]);
fn has_bit<const BIT: u8>(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & BIT != 0
}
fn has_not_bit<const BIT: u8>(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & BIT == 0
}
fn clear_bit<const BIT: u8>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.animation.frame.mark &= !BIT;
    Ok(false)
}

/// A touch after which the other one loses health little by little.
const SUPER_TOUCH: Script = &[
    &[Next, Spend, Threaten, ShowBy(0x49)],
    &[Step, When(Is(has_not_bit::<1>), &[]), Next, Call(forget_hit), FreezeQuietly],
    &[Step, FLASH_BY_MARK, When(Is(has_bit::<1>), &[]), Next, All(GO), Safe([4, 8, 0xC])],
    &[Also(NoMark, &[Call(forget_hit)]), Call(curse), All(END)],
];
fn curse(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if core::mem::take(&mut player.has_hit) && !player.was_guarded && !scene.other.is_beaten() {
        player.follow_one(scene, Voice(0xF))?;
        const KINDS: [[u8; 2]; 3] = [[3, won::SUPER], [5, won::SUPER + 1], [7, won::SUPER + 2]];
        if scene.other.curse.is_none() {
            player.made.push(effects::count(player));
        }
        scene.other.curse = Some(Curse::new(scene.other.curse, KINDS[level(player)]));
    }
    Ok(false)
}

/// He runs, and if he touches them he goes by and hits them from behind.
const SUPER_RUN: Script = &[
    &[Next, Spend, Threaten, ShowByLevel(0x4C)],
    &[
        Step,
        When(Is(has_not_bit::<1>), &[]),
        Next,
        Face,
        Call(whole_column),
        Call(forget_hit),
        FreezeQuietly,
    ],
    &[
        Step,
        Also(Is(goes_now), &[All(GO), Safe([4, 6, 8])]),
        FLASH_BY_MARK,
        Also(Is(has_bit::<4>), &[Call(clear_bit::<4>), DashByStride]),
        When(Is(has_not_bit::<8>), &[]),
        Next,
        Call(start_run),
        Call(run),
    ],
    &[Call(run)],
    &[
        All(SLIDE),
        When(NoMark, &[Step, Put(Place::Still)]),
        When(LowMark, &[Call(hurt_by_mark::<0xC5>), Step, Put(Place::Still)]),
        Next,
        Call(let_go::<0xC6>),
        Step,
        Put(Place::Still),
    ],
    &[All(SLIDE), All(END)],
];
fn whole_column(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x &= !0xFFFF;
    Ok(false)
}
fn goes_now(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.mark & 1 == 0 && player.doing.is_freezing
}
fn start_run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead([0x10 << 16, 0x14 << 16, 0x15 << 16][level(player)]);
    player.doing.more[FROM] = player.column();
    Ok(false)
}
fn run(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    /// How far he goes at most.
    const FAR: [u16; 3] = [0x50, 0xC0, 0x120];
    player.x = player.x.wrapping_add(player.motion.x);
    if player.has_hit && !player.was_guarded && can_take(scene.other) {
        player.start_holding(scene.other);
        scene.other.y = i32::from(player.row()) << 16 | scene.other.y & 0xFFFF;
        scene.other.is_in_air = false;
        return player.follow(
            scene,
            &[
                Next,
                SpeedAcross([0xC << 16, -0x8000]),
                LookAtBoth,
                ShowByLevel(0x4D),
                Put(Place::Still),
            ],
        );
    }
    let gone = player.column().wrapping_sub(player.doing.more[FROM]);
    let far = FAR[level(player)];
    if gone.wrapping_add(far as i16) as u16 <= 2 * far && !is_at_edge(player, scene) {
        return player.follow_one(scene, Step);
    }
    // He does not stop at the other side of somebody who is against the wall.
    let has_passed = if player.looks_right {
        player.column() >= scene.other.column()
    } else {
        player.column() <= scene.other.column()
    };
    let ahead = if player.looks_right { Edge::Right } else { Edge::Left };
    if has_passed && scene.other.edge == Some(ahead) {
        scene.other.x -= player.ahead(1 << 16);
        scene.other.edge = None;
    }
    player.follow(scene, &[Part(0xA), SpeedAcross([8 << 16, -1 << 16]), Show(0x52)])
}
/// The blow has just hit them, and they are not too high.
fn can_take(other: &Player) -> bool {
    const HIGH: i32 = 0x20 << 16;
    !other.stun.is_dizzy
        && other.hold.link == Link::None
        && matches!(other.action, Action::Hurt(_))
        && other.row() <= ((FLOOR + HIGH) >> 16) as i16
}
fn hurt_by_mark<const FIRST: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    let mark = core::mem::take(&mut player.animation.frame.mark);
    player.follow_one(scene, Hurt(FIRST + mark))
}
/// It counts as one more hit.
fn let_go<const BLOW: u8>(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    player.follow(scene, &[Light(0xC5), ThrowWith(BLOW)])?;
    scene.other.combo = (scene.other.combo + 1).min(LARGEST_COMBO);
    Ok(false)
}

/// He jumps, and holds them with his feet if they are in the air.
const SUPER_HOLD: Script = &[
    &[Next, Spend, Threaten, Show(0x53)],
    &[Step, When(NoMark, &[]), Next, Face, Call(whole_column), Freeze],
    &[
        Step,
        When(Marked, &[]),
        Next,
        All(GO),
        Safe([0; 3]),
        LaunchPairsBy(0x5_86D8),
        Fly,
        Call(forget_way),
    ],
    &[
        All(GLIDES),
        When(Falling, &[Part(0xC), Call(does_not_hold), Show(0x54)]),
        GrabWith(Reach::SurelyInAir, 0xD2, &[Next, ShowByLevel(0x56), Put(Place::Holder)]),
        Step,
    ],
    &[
        When(HasStride, &[Step]),
        All(GLIDES),
        When(Falling, &[Pull(-0x3800), When(Is(is_near_floor), ON_FLOOR), Step]),
        Step,
    ],
    &[
        Also(Marked, &[Call(hurt_by_mark::<0xD2>), Shake(0x20)]),
        When(NoStride, &[Step, Put(Place::Holder)]),
        Next,
        Call(have_fallen),
        ThrowWith(0xD2),
        Call(forget_way),
        Speed([-4 << 16, 6 << 16, 0, -0x6000]),
        Put(Place::Nothing),
    ],
    &[
        Also(Is(did_not_hold), SLIDE),
        Also(Is(held), &[ACROSS]),
        MoveStraight,
        When(HasFallenDown, &[Next, Land, Show(0x55)]),
        Step,
    ],
    END,
];
const ON_FLOOR: &[Do] = &[Next, LowerTo(8), Turn, ShowByLevel(0x57)];
fn does_not_hold(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[WHICH] = 1;
    Ok(false)
}
fn did_not_hold(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[WHICH] != 0
}
fn held(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[WHICH] == 0
}
fn have_fallen(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    Ok(false)
}
fn is_near_floor(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const NEAR: i16 = 8;
    player.row() <= (FLOOR >> 16) as i16 + NEAR
}

/// From the air he falls, and goes from one wall to another one, or to the ceiling. The buttons say to where.
const SUPER_WALLS: Script = &[
    &[Next, Threaten, Spend, ShowBy(0x5C)],
    &[Step, When(NoMark, &[]), Next, Freeze],
    &[
        Step,
        When(Marked, &[]),
        Next,
        Call(count_walls),
        All(GO),
        Safe([4, 6, 8]),
        LaunchPairsBy(0x5_896E),
        Call(forget_wall),
    ],
    &[ASK, When(Touches, &[Land, Next, When(Is(is_over), &[Show(0x82)]), Show(0x5F)]), Step],
    &[ASK, When(Playing, &[Step]), Fly, Turn, Call(leave_floor)],
    &[
        ASK,
        When(Lands, &[Part(0x14), Land, Show(0x82)]),
        When(Is(is_at_wall), &[Next, StopUp, Pull(0), Show(0x61)]),
        Step,
    ],
    &[ASK, When(Playing, &[Step]), Part(0x12), Call(jump_from_wall)],
    &[
        ASK,
        When(Touches, &[Part(8), Land, Show(0x5F)]),
        When(Is(is_at_ceiling), &[Next, Show(0x63)]),
        Step,
    ],
    &[ASK, When(Playing, &[Step]), Next, Call(jump_from_ceiling)],
    &[
        ASK,
        When(Touches, &[Land, When(Is(goes_on), &[Part(8), Show(0x5F)]), Next, Show(0x82)]),
        Step,
    ],
    END,
];
const ASK: Do = Call(ask_wall);
const WEAK: i16 = 0x10;
const MEDIUM: i16 = 0x20;
const STRONG: i16 = 0x40;
fn ask_wall(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.doing.more[ASKED] == 0 {
        player.doing.more[ASKED] = (player.pressed >> 8 & 0x70) as i16;
    }
    Ok(false)
}
fn forget_wall(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[ASKED] = 0;
    Ok(false)
}
fn count_walls(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HITS] = 0;
    player.doing.more[MOST] = [1, 2, 3][level(player)];
    Ok(false)
}
fn is_over(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.is_beaten() || scene.other.is_beaten()
}
fn goes_on(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.doing.more[MOST] > player.doing.more[HITS] && !is_over(player, scene)
}
fn leave_floor(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const STEPS: i32 = 0x1A;
    let mut asked = core::mem::take(&mut player.doing.more[ASKED]);
    if player.is_alone() {
        asked = any_button(scene);
    }
    if asked != 0 {
        player.looks_right = asked & WEAK != 0;
        if asked & (WEAK | STRONG) == 0 {
            let x = scene.other.x.wrapping_sub(player.x) / STEPS;
            player.motion = Motion { x, y: 0xA_0000, more_x: 0, more_y: -0x6000 };
            player.looks_right = x >= 0;
            return player.follow(scene, &[Part(0xE), Show(0x62)]);
        }
    }
    player.follow(scene, &[Next, Speed([-9 << 16, 0xA_0000, 0, -0x6000]), Show(0x60)])
}
/// The speeds are in a table, and then what is seen, for each time that he does it.
fn jump_by(
    player: &mut Player,
    scene: &mut Scene<'_>,
    at: u32,
    [index, count]: [u32; 2],
) -> Result<bool, DataError> {
    const BYTES: u32 = 0x10;
    let program = scene.program;
    let block = Memory::encrypted(at) + level(player) as u32 * (count + 1) * BYTES;
    let read = |more: u32| long(program, block + BYTES * index + more).map(|one| one as i32);
    let speeds = [read(0)?, read(8)?, read(4)?, read(0xC)?];
    let times = player.doing.more[HITS] as u32;
    player.doing.more[HITS] += 1;
    let show = long(program, block + BYTES * count + 4 * times)?.wrapping_add(index);
    player.follow_one(scene, Speed(speeds))?;
    player.show_from(program, List::Third, show as u8)?;
    Ok(false)
}
fn any_button(scene: &mut Scene<'_>) -> i16 {
    const ANY: [i16; 16] = [
        WEAK, WEAK, WEAK, WEAK, MEDIUM, MEDIUM, MEDIUM, MEDIUM, STRONG, STRONG, STRONG, STRONG,
        WEAK, MEDIUM, MEDIUM, STRONG,
    ];
    ANY[usize::from(scene.random.roll() & 0xF)]
}
/// The computer goes to where the other one is, if it dares to.
const DARES_TO_AIM: u32 = 0x5_9710;
fn aim_from_wall(player: &Player, scene: &mut Scene<'_>) -> Result<i16, DataError> {
    if !player.dares(scene, DARES_TO_AIM)? {
        return Ok(any_button(scene));
    }
    Ok(match scene.other.column().wrapping_sub(scene.view.x) as u16 {
        0x100.. => STRONG,
        0x80..0x100 => MEDIUM,
        _ => WEAK,
    })
}
fn aim_from_ceiling(player: &Player, scene: &mut Scene<'_>) -> Result<i16, DataError> {
    const NEAR: i16 = 0x10;
    if !player.dares(scene, DARES_TO_AIM)? {
        return Ok(any_button(scene));
    }
    let away = scene.other.column().wrapping_sub(player.column());
    Ok(if away.wrapping_add(NEAR) as u16 <= 2 * NEAR as u16 {
        MEDIUM
    } else if away >= 0 {
        STRONG
    } else {
        WEAK
    })
}
fn jump_from_wall(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let mut asked = core::mem::take(&mut player.doing.more[ASKED]);
    if player.is_alone() {
        asked = aim_from_wall(player, scene)?;
    }
    // The weak kick is to one side, and the strong one to the other.
    let [far, near] = if player.looks_right { [WEAK, STRONG] } else { [STRONG, WEAK] };
    let index = if asked & far != 0 {
        0
    } else if asked & near != 0 {
        2
    } else {
        1
    };
    jump_by(player, scene, 0x5_8C0E, [index, 3])
}
fn jump_from_ceiling(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let mut asked = core::mem::take(&mut player.doing.more[ASKED]);
    if player.is_alone() {
        asked = aim_from_ceiling(player, scene)?;
    }
    let goes = asked != 0 && asked & MEDIUM == 0;
    if goes {
        player.looks_right = asked & WEAK == 0;
    }
    jump_by(player, scene, 0x5_8DEE, [(!goes).into(), 2])
}

/// He is the other one from now on. He can do anything before it ends.
const CHANGES: Script = &[
    &[Next, Call(change), ShowUsual(0x30)],
    &[When(Over, &[Stand]), Call(does_other_thing), Step],
];
fn change(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.stances = 1;
    player.change_stance();
    Ok(false)
}
fn does_other_thing(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.leave_change(scene.program, scene.asked)
}

const PROVOKE: Script =
    &[&[Next, Bind, Taunt, Call(show_taunt)], &[When(Playing, &[Step]), StandOrCrouch]];
fn is_mantis(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.character.index == MANTIS
}
fn show_taunt(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = if is_mantis(player, scene) { 0xD } else { 0xE };
    player.follow_one(scene, Show(index))
}

/// After guarding. One of the two goes ahead.
const ANSWER: Script = &[
    &[When(Is(is_mantis), END), Next, Speed([5 << 16, 0, -0x3000, 0]), All(ANSWER_GOES)],
    &[When(Is(is_mantis), END), All(ANSWER_GOES)],
];
const ANSWER_GOES: Part =
    &[When(Over, &[SaveOther, StandOrCrouch]), Step, Also(LowMark, GLIDES), Call(dash_by_mark)];
fn dash_by_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const COLUMNS: u8 = 0x7F;
    let columns = player.animation.frame.mark & COLUMNS;
    if columns != 0 {
        player.animation.frame.mark &= !COLUMNS;
        player.dash(columns.into());
    }
    Ok(false)
}
const ANSWER_WITH_JUMP: Script = &[
    &[Next, Call(start_answer), Fly, Step],
    &[
        When(Marked, &[Step]),
        All(GLIDES),
        When(HasFallenDown, &[Next, Land, ShowUsual(animations::LAND)]),
        Step,
    ],
    END,
];
fn start_answer(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let speed = if is_mantis(player, scene) {
        [4 << 16, 6 << 16, -0x8000, -0x4000]
    } else {
        [4 << 16, 3 << 16, 0, -0x4000]
    };
    player.follow_one(scene, Speed(speed))
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => HANDS,
        2 => RISING_KICKS,
        4 => SLIDING_HAND,
        6 => FROM_WALL,
        8 => SUPER_TOUCH,
        0xA => SUPER_RUN,
        0xC => SUPER_HOLD,
        0xE => SUPER_WALLS,
        0x10 => CHANGES,
        0x12 => PROVOKE,
        0x14 => ANSWER,
        0x16 => ANSWER_WITH_JUMP,
        _ => return None,
    })
}
