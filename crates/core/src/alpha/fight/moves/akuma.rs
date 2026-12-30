//! *Akuma*.

use super::{
    super::{
        Edge, FLOOR, Player,
        effects::{DUST, flash_in_air, slides},
        hold::Reach,
        script::{
            Do::{self, *},
            If::*,
            Part, Place, Scene, Script,
        },
        shot::{Cast, Class},
    },
    CROUCH, END, FALLS, RECOVER, SLIDE, ryu,
};
use crate::DataError;

const WAVE: Cast = Cast::new(2, 0, 0xB);
const WAVE_IN_AIR: Cast = Cast { variant: 2, ..Cast::new(2, 6, 8) };
const RED_WAVE: Cast = Cast {
    variant: 4,
    hits: [0, 1, 2],
    class: Class::Weak,
    damage: [0xB, 6, 4],
    ..Cast::new(2, 0xC, 0)
};
const SUPER_WAVE: Cast = Cast {
    variant: 6,
    hits: [3, 5, 7],
    class: Class::Strong,
    damage: [0xA, 0xC, 0xD],
    ..Cast::new(2, 0x12, 0)
};
const SUPER_WAVE_IN_AIR: Cast =
    Cast { variant: 8, number: 0x18, damage: [9, 0xA, 0xC], ..SUPER_WAVE };

const LAND: Part = &[Next, LandAsIs, StopAttack, Unbind, Step];

/// The punch that goes up.
const RISING_PUNCH: Script = &[
    &[Next, Bind, Gain(9), LaunchAllBy(0x3_8374), ShowBy(7)],
    &[Also(NoMark, &[Next, Fly]), Step],
    &[When(TouchesStraight, LAND), Also(HasSlowed, &[Next]), Step],
    &[When(TouchesStraight, LAND), When(Marked, &[]), Step],
    RECOVER,
    &[
        When(Over, &[Part(2), Speed([8 << 16, 9 << 16, -0x8000, FALLS]), Show(0x45)]),
        Also(Marked, &[ClearMark, Shine]),
        Step,
    ],
];

const THROW_WAVE: Script = &[
    &[Next, Bind, Gain(4), ShowBy(0x15)],
    &[Step, When(NoMark, &[]), Next, Wait(4), Cast(&WAVE)],
    ryu::THROW,
];

/// The kick that turns.
const TURNING_KICK: Script = &[
    &[Next, Bind, Gain(6), WholeRow, Rise(4 << 16), Fly, Pull(FALLS), GoBy(0x3_8696), ShowBy(0xA)],
    &[
        GoAcross,
        When(RisesStraight, &[Step]),
        Next,
        TimesByLevel(0),
        Also(WasWeak, &[Times(1)]),
        ShowBy(0xE),
    ],
    &[When(IsLast, &[Next, Show(0xD)]), GoAcross, Step],
    &[When(Stays, &[Step]), Next, Land, ShowUsual(0x11)],
    END,
];
const LAND_FROM_KICK: Part = &[Next, Land, StopAttack, ShowUsual(0x11)];
const TURNING_KICK_IN_AIR: Script = &[
    &[Next, Bind, Gain(6), SpinInAir(0x3_87A6), Attack, Times(3), Show(0x12)],
    &[
        GoAcross,
        When(TouchesStraight, LAND_FROM_KICK),
        When(Playing, &[Step]),
        When(IsLeft, &[Step]),
        Next,
        Show(0xD),
    ],
    &[
        GoAcross,
        When(TouchesStraight, LAND_FROM_KICK),
        When(Playing, &[Step]),
        Next,
        ShowUsual(0x21),
    ],
    &[GoAcross, When(TouchesStraight, LAND_FROM_KICK), Step],
    END,
];

const LAND_FROM_WAVE: Part = &[
    Part(8),
    Lower,
    NotInAir,
    SayLand,
    StopAttack,
    When(JumpedForward, &[Show(0x1D)]),
    Show(0x1E),
];
const THROW_WAVE_IN_AIR: Script = &[
    &[Next, Bind, Gain(3), Weaken(2), Show(0x1C)],
    &[
        When(Falls, &[LandAsIs, StopAttack, LandAsUsual]),
        Step,
        When(NotMark(1), &[]),
        Next,
        ClearMark,
        Cast(&WAVE_IN_AIR),
        Pull(-0x2800),
    ],
    &[When(Falls, LAND_FROM_WAVE), When(Playing, &[Step]), Next, StopAttack, ShowUsual(0x21)],
    &[When(Falls, LAND_FROM_WAVE), Step],
    CROUCH,
];

const SUPER_WAVES: Script = &[
    &[Next, Wait(0x36), Spend, Threaten, Show(0x1F)],
    &[Tick, Also(Marked, &[Next, Freeze]), Step],
    &[When(TimeIsOut, &[Next, Unfreeze, Safe([2, 4, 6]), ShowBy(0x46)]), Step],
    &[Step, When(Over, &[Stand]), When(NoMark, &[]), ClearMark, Cast(&SUPER_WAVE)],
];

/// After guarding.
const ANSWER: Script = &[&[When(Over, &[Stand]), Also(Marked, &[ClearMark, Shine]), Step]];

const SUPER_PUNCH: Script = &[
    &[Next, SafeFromHolds(2), Speed([8 << 16, 0, -0x8000, 0]), Spend, Threaten, ShowBy(0x26)],
    &[SafeFromHolds(2), Also(Marked, &[Next, Freeze]), Step],
    &[
        SafeFromHolds(2),
        Step,
        When(HighMark, &[Next, Slow(-0x8000), Pull(FALLS), LaunchBy(0x3_8CCA)]),
        Also(Mark(2), &[ClearMark, SpeedAcross([8 << 16, -0x8000])]),
        When(Marked, &[]),
        When(IsFreezing, &[Unfreeze, StopOther([0, 2, 5]), Safe([5, 8, 0x1D])]),
        All(SLIDE),
    ],
    &[
        SafeFromHolds(2),
        When(GoesBack, &[Next, Step]),
        Also(NoMark, &[Fly, MoveStraight]),
        Also(HasSlowed, &[]),
        Step,
    ],
    &[MoveStraight, Also(Falling, &[Next]), Step],
    &[When(TouchesStraight, &[Next, LandAsIs, StopAttack, Step]), When(Marked, &[]), Step],
    END,
];

/// Slides very fast to one of the sides.
fn slide(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let to_right = player.doing.to_right;
    player.x += if to_right { player.motion.x } else { -player.motion.x };
    player.motion.x += player.motion.more_x;
    player.looks_right = player.wants_right;
    Ok(false)
}
/// Goes fast, until they are slow or at an edge of the view.
fn has_arrived(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let edge = if player.doing.to_right { Edge::Right } else { Edge::Left };
    let slowest = if player.doing.is_other_way { 0x2_4000 } else { 3 << 16 };
    player.stays |= player.edge == Some(edge);
    player.edge == Some(edge) || player.motion.x <= slowest
}
/// He is hardly seen, unless style V is active (`0x38F90`).
fn fade(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if !player.doing.is_free {
        player.glow.kind = 0x22;
        player.made.extend(slides(player));
    }
    Ok(false)
}
fn start_sliding(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = if player.doing.is_other_way { 8 << 16 } else { 0xB_8000 };
    player.motion.more_x = -0x3000;
    Ok(false)
}
/// The computer does not attack since then, and blows hurt it as always.
fn slide_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.is_alone() { player.follow(scene, &[Weaken(0), StopAttack]) } else { Ok(false) }
}
fn go_by_mark(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += i32::from(player.animation.frame.mark as i8) << 16;
    Ok(false)
}
const SLIDES: Part =
    &[Call(slide), When(Is(has_arrived), &[Part(6), Wait(0xA), Unbind, ShowUsual(0)]), Step];
const DISAPPEAR: Script = &[
    &[Next, Bind, Weaken(2), Call(start_sliding), Call(slide_alone), Show(0x14), Call(fade)],
    &[When(Playing, &[Call(go_by_mark), Step]), Next, All(SLIDES)],
    SLIDES,
    &[When(HasWaited, &[Face, SaveOther, Stand]), AllowBlows, Step],
];

const LAND_FROM_SUPER: Part =
    &[Part(0xA), Lower, NotInAir, When(JumpedForward, &[Show(0x24)]), Show(0x25)];
/// The lights come more than once, in one of two places by the mark, and it sounds only the first time (`0x39014`).
fn freeze_in_air(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if !player.doing.is_freezing {
        return player.follow(scene, &[Freeze]);
    }
    const FURTHER: u8 = 2;
    let is_further = player.animation.frame.mark == FURTHER;
    player.made.extend(flash_in_air(scene.program, player, is_further)?);
    Ok(false)
}
const SUPER_WAVES_IN_AIR: Script = &[
    &[Next, Attack, Spend, Threaten, ShowBy(0x21)],
    &[
        Step,
        When(NoMark, &[]),
        When(HighMark, &[Next, Unfreeze, Safe([2, 4, 6])]),
        Call(freeze_in_air),
        ClearMark,
    ],
    &[Step, When(NotMark(1), &[]), Next, Wait(8), Cast(&SUPER_WAVE_IN_AIR)],
    &[
        When(WaitEnds, &[Speed([-0x1_0000, 0x7_4000, 0x280, -0x5000]), Step]),
        When(IsWaiting, &[Step]),
        When(Falls, LAND_FROM_SUPER),
        When(Playing, &[Step]),
        Next,
        StopAttack,
        ShowUsual(0x21),
    ],
    &[When(Flies, &[Step]), Next, Lower, NotInAir, When(JumpedForward, &[Show(0x24)]), Show(0x25)],
    CROUCH,
];

const THROW_RED_WAVE: Script = &[
    &[Next, Bind, Gain(4), Show(0x18)],
    &[Also(Over, &[Next, ShowBy(0x19)]), Step],
    &[Step, When(NoMark, &[]), Next, Wait(6), Cast(&RED_WAVE)],
    ryu::THROW,
];

/// Whether they are at the edge of the view that they go to.
fn is_at_edge(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.edge == Some(if player.doing.to_right { Edge::Right } else { Edge::Left })
}
const MISSES: Part = &[Part(0x10), Wait(8), ShowUsual(0)];
/// One of two blows, every four steps.
fn hurt_sometimes(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.hold.count.wrapping_add(1) & 3;
    if player.hold.count == 0 {
        let index = if scene.random.roll() & 1 == 0 { 0x6A } else { 0x69 };
        player.hurt_held(scene, index)?;
    }
    Ok(false)
}
const WHITE: u16 = 0xFFFF;
/// Holds the other one, and nothing is seen until they fall.
const DEMON: Script = &[
    &[Next, Wait(0x32), StopAttack, Spend, Threaten, Show(0x29)],
    &[Tick, Also(Marked, &[Next, Freeze, Times(0x30), SpeedAcross([0x4_8000, 0])]), Step],
    &[Also(TimeIsOut, &[Part(8), Unfreeze]), Step],
    &[],
    &[
        When(IsLastTime, MISSES),
        GoAcross,
        When(Is(is_at_edge), MISSES),
        Grab(0x5D, &[Next, Times(0x10), Wait(4), Show(0x2A)]),
        Step,
    ],
    &[When(IsLeft, &[]), Next, Times(0x3C), CoverAll(WHITE), Step],
    &[When(IsLeft, &[Call(hurt_sometimes)]), Next, Hurt(0x66), Uncover, Step, Drop(0x5D)],
    &[When(Playing, &[Step]), Stand],
    &[When(HasWaited, &[Stand]), Step],
];

const PROVOKE: Script = &[
    &[Next, Bind, Taunt, Attack, NotLow, Show(2)],
    &[When(Over, &[Stand]), Also(Marked, &[ClearMark, Shake(0x18)]), Step],
];

const ROLL: Script = &[
    &[Next, Bind, Weaken(2), StopAttack, Fly, SpeedAcross([4 << 16, 0]), ShowBy(0x2B)],
    &[When(Over, &[SaveOther, Crouch]), Also(NoMark, &[GoAcross]), Step],
];

/// It is seen every four pictures.
fn raise_dust(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if scene.asked.view.steps & 3 == 0 {
        let list: &[Do] = if player.animation.frame.mark != 0 {
            &[Dust(DUST, -0x18), Dust(DUST, 0x21), Dust(DUST, 0x50)]
        } else {
            &[Dust(DUST, 8), Dust(DUST, 0x40)]
        };
        player.follow(scene, list)?;
    }
    Ok(false)
}
/// Jumps on the other one: it depends on what is pressed while they fall.
fn chooses(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const PUNCHES: u16 = 7;
    const KICKS: u16 = 0x70;
    if player.motion.y >= 0 {
        return Ok(false);
    }
    if player.is_alone() {
        return choose_alone(player, scene);
    }
    let is_held = player.inputs[0] & 3 != 0 && scene.other.edge.is_none();
    let pressed = player.input().moved() >> 8;
    if pressed & PUNCHES != 0
        && !(is_held && player.follow_one(scene, GrabAs(Reach::NotLow, 0x5E, HOLD_NECK))?)
    {
        player.follow(scene, &[Part(0x22), Attack, ShowBy(0x3F)])?;
    }
    if pressed & KICKS != 0
        && !(is_held && player.follow_one(scene, GrabAs(Reach::NotLow, 0x5F, HOLD_HEAD))?)
    {
        player.follow(scene, &[Part(0x12), Attack, ShowBy(0x37)])?;
    }
    Ok(false)
}
/// The computer holds them when it falls on them, and hits after some steps (`0x39838`).
fn choose_alone(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const NEAR: i16 = 0x18;
    let is_kick = player.doing.is_other_way;
    if scene.other.edge.is_none() {
        let away = player.column().wrapping_sub(scene.other.column()).wrapping_abs();
        if away > NEAR {
            return Ok(false);
        }
        let grab = if is_kick {
            GrabAs(Reach::NotLow, 0x5F, HOLD_HEAD)
        } else {
            GrabAs(Reach::NotLow, 0x5E, HOLD_NECK)
        };
        if player.follow_one(scene, grab)? {
            return Ok(false);
        }
    }
    player.hold.count = player.hold.count.wrapping_sub(1);
    if player.hold.count == 0 {
        let blow: &[Do] = if is_kick {
            &[Part(0x12), Attack, ShowBy(0x37)]
        } else {
            &[Part(0x22), Attack, ShowBy(0x3F)]
        };
        player.follow(scene, blow)?;
    }
    Ok(false)
}
const HOLD_NECK: Part =
    &[Part(0xC), Speed([2 << 16, 4 << 16, 0, -0x5800]), Gain(8), Show(0x2F), Put(Place::Holder)];
const HOLD_HEAD: Part =
    &[Part(0x18), Speed([2 << 16, 0x5_8000, 0, -0x1800]), Gain(8), Show(0x3C), Put(Place::Holder)];
const LEAP: Script = &[
    &[Next, Bind, NotLow, Gain(1), Show(0x2E)],
    &[Step, When(NoMark, &[]), Next, ClearMark, Fly, LaunchPairsBy(0x3_96C6)],
    &[Step, Also(Marked, &[Next, Raise(0x28), ClearMark, Wait(0xA)]), Move],
    // Without anything pressed, it is a kick on the floor.
    &[
        Step,
        When(Stays, &[Call(chooses)]),
        Next,
        LandQuietlyAsIs,
        Low,
        SlowBy(0x3_97B6),
        Attack,
        ShowBy(0x32),
    ],
    &[When(HasSlowed, &[Next, Unbind, Show(0x35)]), Also(NoMark, &[Step]), Call(raise_dust)],
    &[When(Over, &[Crouch]), AllowBlows, Step],
    // The neck.
    &[Step, Also(NoMark, &[Also(Touches, &[Next, LandQuietlyAsIs, Show(0x30)])])],
    &[
        Step,
        Also(Over, &[Next, Unbind, Throw(0x5E), Show(0x36)]),
        Also(Marked, &[ClearMark, ShakeByLevel(0x14)]),
    ],
    &[When(Over, &[Crouch]), AllowBlows, Step],
    // The kick.
    &[
        Step,
        When(Stays, &[]),
        Next,
        Also(Is(|player, _| player.doing.is_free), &[NotInAir, Unbind]),
        Lower,
        SpeedAcross([2 << 16, 0]),
        SlowBy(0x3_9BEA),
        Show(0x3A),
    ],
    &[When(HasSlowed, &[Next, Show(0x3B), AllowBlows]), AllowBlows, Step, Call(raise_dust)],
    &[When(Over, &[NotInAir, NotLow, Stand]), AllowBlows, Step],
    // The head.
    &[Step, Also(Marked, &[Next, ClearMark, Turn, Raise(-0x27), Dash(-0x11)])],
    &[Move, When(Falling, &[Next, StopAcross, StopUp, Pull(-0x9000), Show(0x3D)]), Step],
    &[
        Move,
        When(
            Is(is_on_floor),
            &[Next, LandQuietlyAsIs, Slam, ShakeByLevel(0x14), Hurt(0x62), Show(0x3E)],
        ),
        Step,
    ],
    &[Step, Also(Marked, &[Next, Throw(0x5F), Speed([0x2_8000, 7 << 16, 0, -0x5400])])],
    &[When(Marked, &[Step]), When(Stays, &[Step]), LandAsIs, Stand],
    // The punch.
    &[Step, ClearMark, When(Stays, &[]), Next, Unbind, LandQuietlyAsIs, Show(0x42)],
    &[When(Over, &[Crouch]), AllowBlows, Step],
];
fn is_on_floor(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y < 0 && player.y >> 16 <= FLOOR >> 16
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => RISING_PUNCH,
        2 => THROW_WAVE,
        4 => TURNING_KICK,
        6 => TURNING_KICK_IN_AIR,
        8 => THROW_WAVE_IN_AIR,
        0xA => SUPER_WAVES,
        0xC => ANSWER,
        0xE => SUPER_PUNCH,
        0x10 => DISAPPEAR,
        0x12 => SUPER_WAVES_IN_AIR,
        0x14 => THROW_RED_WAVE,
        0x16 => DEMON,
        0x18 => PROVOKE,
        0x1A => ROLL,
        0x1C => LEAP,
        _ => return None,
    })
}
