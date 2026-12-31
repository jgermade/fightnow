//! *M. Bison*.

use super::{
    super::{
        FLOOR, Player, View,
        script::{
            Do::{self, *},
            If::*,
            Part, Scene, Script,
        },
        shot::{Cast, Class, PSYCHO, WHOLE_CRUSHER},
    },
    forget_hit, is_at_edge,
};
use crate::{
    DataError,
    alpha::character::{Style, word},
};

/// How many hits it still has, in what he remembers.
const HITS: usize = 0;

const BACK: u16 = 1;
const FORWARD: u16 = 2;
const PUNCHES: u16 = 7;

fn level(player: &Player) -> usize {
    usize::from(player.last_strength / 2).min(2)
}
fn stick(player: &Player) -> u16 {
    player.input().held_by_look & (BACK | FORWARD)
}

const ENDS: Part = &[When(Over, &[Stand]), Step];
/// The same, and blows can stop it before.
const RECOVER: Part = &[When(Over, &[Stand]), AllowBlows, Step];

/// Two kicks forward, turning.
const TWO_KICKS: Script = &[
    &[Next, Gain(5), Fly, Bind, LaunchAllBy(0x4_7A3A), ShowBy(5)],
    &[When(Marked, &[Step]), Also(Touches, &[Next, LandQuietly, Unbind]), Step],
    RECOVER,
];

/// He jumps on the head of the other one. After that he goes away, and can hit once more.
const HEAD_PRESS: Script = &[
    &[Next, Call(forget_hit), Bind, Gain(6), Call(jump_to_head::<0xC, 8, -0x9000>), Show(0xA)],
    LEAVES_FLOOR,
    &[COMES_DOWN, When(Rises, &[Step]), Next, ShowBy(0xE)],
    &[COMES_DOWN, When(Is(has_not_hit), &[Step]), Next, Call(stop_other), Show(0xC)],
    &[When(Playing, &[Step]), Next, Call(leave_head), Show(0xD)],
    &[Call(steer::<3>), COMES_DOWN, When(Rises, &[Step]), Call(hit_again)],
    &[
        When(Marked, &[Step]),
        Call(steer::<3>),
        When(Is(is_not_under), &[Step]),
        Next,
        Land,
        Unbind,
        Show(0x30),
    ],
    RECOVER,
];
const LEAVES_FLOOR: Part = &[When(Playing, &[Step]), Next, Fly, Call(forget_hit), Show(0xB)];
const COMES_DOWN: Do = When(Is(goes_under), &[Part(0xE), SayLand, LowerTo(0), Show(0x30)]);
/// It is under the floor after moving, not only on it.
fn goes_under(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.move_freely();
    player.motion.y < 0 && player.row() < (FLOOR >> 16) as i16
}
/// With style X he has to be lower.
fn is_not_under(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const LOWER: i16 = 0x18;
    player.move_freely();
    let more = if player.character.style == Style::X { LOWER } else { 0 };
    player.motion.y >= 0 || player.row() + more >= (FLOOR >> 16) as i16
}
fn has_not_hit(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.has_hit
}
/// It depends on who the other one is, and on what they do. He goes some columns beyond them.
fn jump_to_head<const BEYOND: i32, const RISES: i32, const FALLS: i32>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    const HEADS: u32 = 0x4_8DC0;
    /// How many bytes there are for each thing that they do.
    const EACH: u32 = 0x40;
    const HIGHEST: i32 = 0x90 << 16;
    const STEPS: i32 = 5;
    let other = &*scene.other;
    let what = match other {
        _ if other.is_in_air => 0,
        _ if other.is_low => 1,
        _ => 2,
    };
    let at = HEADS + EACH * what + 2 * u32::from(other.character.index);
    let head = i32::from(word(scene.program, at)?) << 16;
    let away = other.x.wrapping_sub(player.x);
    let beyond = if away >= 0 { BEYOND << 16 } else { -BEYOND << 16 };
    let mut up = head.wrapping_add(other.y).wrapping_sub(player.y);
    if up as u32 > HIGHEST as u32 {
        up = HIGHEST;
    }
    player.motion.x = (away + beyond) >> STEPS;
    player.motion.more_x = 0;
    player.motion.y = (RISES << 16) + (up >> STEPS);
    player.motion.more_y = FALLS;
    Ok(false)
}
fn stop_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const STEPS: u8 = 0x10;
    scene.other.stop = STEPS;
    Ok(false)
}
fn leave_head(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let stick = if player.is_alone() { player.asked_stick().into() } else { stick(player) };
    if stick & FORWARD != 0 {
        player.follow(scene, &[Turn, Speed([-8 << 16, 6 << 16, 0x5000, -0x5000])])
    } else {
        player.follow_one(scene, Speed([-6 << 16, 6 << 16, 0x4000, -0x5000]))
    }
}
/// The stick moves him a bit.
fn steer<const COLUMNS: i16>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    match stick(player) {
        0 => {}
        stick if stick & FORWARD != 0 => player.dash(COLUMNS),
        _ => player.dash(-COLUMNS),
    }
    Ok(false)
}
/// The punch of the computer, in few of the steps.
fn press_alone(scene: &mut Scene<'_>) -> Option<u8> {
    if scene.random.roll() & 0xF != 0 {
        return None;
    }
    Some(scene.random.roll() & 3).filter(|which| *which != 3)
}
/// With a punch that he is holding.
fn hit_again(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SHOW: u8 = 0x11;
    /// With style X they are others.
    const MORE: u8 = 0x26;
    let held = player.held >> 8 & PUNCHES;
    let which = if player.is_alone() {
        press_alone(scene)
    } else {
        (held != 0).then(|| held.trailing_zeros() as u8)
    };
    let Some(which) = which else { return player.follow_one(scene, Step) };
    let more = if player.character.style == Style::X { MORE } else { 0 };
    let show = SHOW + more + which;
    player.follow(scene, &[Next, Show(show), Rise(-0x2_8000), Pull(-0x2000), Gain(2)])
}

/// A ball of fire.
const THROW_FIRE: Script = &[
    &[Next, Bind, Gain(5), ShowBy(2)],
    &[Also(Marked, &[Next, ClearMark, Cast(&BALL)]), Step],
    &[Also(Mark(1), &[ClearMark, Unbind]), All(RECOVER)],
];
const BALL: Cast = Cast { damage: [0xA, 0xB, 0xC], ..Cast::new(PSYCHO, 0, 0) };

/// He is not seen so well while he goes.
const VANISHES: Do = Also(Marked, &[ClearMark, Glow(0x3E)]);
const IS_BACK: Do = Also(Marked, &[ClearMark, Glow(0)]);

/// He disappears, and appears in another place.
const WARP: Script = &[
    &[Next, Show(8)],
    &[Step, VANISHES, When(Playing, &[]), Next, Wait(0xC)],
    &[When(TimeIsOut, &[Next, Call(appear), Show(9)])],
    APPEARS,
];
const APPEARS: Part =
    &[Step, Also(Is(has_to_look), &[ClearStride, Face]), IS_BACK, When(Over, &[Stand])];
fn has_to_look(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.stride == 1
}
/// It is somewhere in the view, from the side that he does not look at.
fn appear(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const PLACES: [i16; 4] = [0x100, 0x160, 0x80, 0x20];
    let is_back = player.doing.to_right != player.looks_right;
    let place = PLACES[2 * usize::from(is_back) + usize::from(player.doing.is_other_way)];
    let x = scene.asked.view.column(if player.looks_right { place } else { View::WIDTH - place });
    player.x = i32::from(x) << 16 | player.x & 0xFFFF;
    let other = &mut *scene.other;
    if other.edge.take().is_some() {
        other.x += other.ahead(1 << 16);
    }
    Ok(false)
}

const GO: &[Do] = &[Unfreeze, StopOther([0, 2, 5])];

/// He goes forward in flames, until he has hit some times or gets far.
const SUPER_CRUSHER: Script = &[
    &[When(Is(is_last), LEAVES), Next, Spend, Threaten, Weaken(2), Call(count_super), ShowBy(0x26)],
    &[
        When(Is(is_last), GOES_AWAY),
        Step,
        When(
            HighMark,
            &[
                Next,
                Fly,
                Call(forget_hit),
                StopUp,
                Pull(0),
                SpeedAcross([9 << 16, 0]),
                ShowBy(0x29),
            ],
        ),
        When(Mark(2), &[All(GO), Safe([4, 6, 8])]),
        When(Mark(1), &[Freeze, ClearMark]),
    ],
    &[
        When(Is(is_last), COMES_BACK),
        Call(crush::<0x2C>),
        Call(stop_flicker),
        Next,
        LowerTo(0),
        NotInAir,
        ShowBy(0x2D),
    ],
    &[When(Is(is_last), APPEARS), All(ENDS)],
];

/// His colors change in each step (`0x481C4`).
fn flicker(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.flickers = !player.flickers;
    Ok(false)
}
fn stop_flicker(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.flickers = false;
    Ok(false)
}
fn is_last(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_last_bison()
}
/// The last one leaves the view, and comes back as something as high as it (`0x4821C`).
const LEAVES: Part = &[
    Next,
    Spend,
    Threaten,
    Weaken(2),
    Call(forget_hit),
    StopUp,
    Pull(0),
    Call(aim_behind),
    Show(0x31),
];
fn aim_behind(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const BEHIND: i16 = 0x1C0;
    const STEPS: i32 = 4;
    let to = if player.looks_right { 0 } else { BEHIND };
    let away = scene.view.column(to).wrapping_sub(player.column());
    player.motion.x = i32::from(away) << 16 >> STEPS;
    player.motion.more_x = 0;
    player.harm.leaves_view = true;
    Ok(false)
}
const GOES_AWAY: Part = &[
    Step,
    Call(go_away),
    When(
        Over,
        &[Next, Call(hide), Fly, SpeedAcross([9 << 16, 0]), Wait(0x60), Cast(&CRUSHER_BALL)],
    ),
    When(Mark(2), &[All(GO), Safe([6, 8, 0xA])]),
    When(Mark(1), &[Freeze, ClearMark]),
];
const CRUSHER_BALL: Cast =
    Cast { hits: [4, 6, 8], class: Class::Heavy, ..Cast::new(WHOLE_CRUSHER, 0, 0) };
fn go_away(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x += player.motion.x;
    Ok(false)
}
fn hide(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.leaves_view = false;
    player.is_unseen = true;
    Ok(false)
}
fn come_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.is_unseen = false;
    player.doing.is_threat = false;
    Ok(false)
}
const COMES_BACK: Part = &[
    Call(go_away),
    When(TimeIsOut, &[Next, Face, Call(come_back), LandQuietly, Glow(0x3E), Show(9)]),
];

/// How many times it hits, and for how many steps.
fn count_super(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HITS] = [2, 3, 5][level(player)];
    player.hold.count = [0x10, 0x20, 0x60][level(player)];
    Ok(false)
}
fn count(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[HITS] = 2;
    player.hold.count = [0x30, 0x48, 0x60][level(player)];
    Ok(false)
}
/// Goes on for a step, if there is any left.
fn crush<const LAST: u8>(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if core::mem::take(&mut player.has_hit) && player.doing.more[HITS] >= 0 {
        player.doing.more[HITS] -= 1;
        if player.doing.more[HITS] < 0 {
            player.follow_one(scene, Show(LAST))?;
        }
    }
    player.hold.count = player.hold.count.wrapping_sub(1);
    if player.hold.count > 0x7F || is_at_edge(player, scene) {
        return Ok(false);
    }
    player.follow(scene, &[GoAcross, Call(flicker), Step])?;
    Ok(true)
}

/// The same with style X, without the meter.
const CRUSHER: Script = &[
    &[Next, Gain(5), Weaken(2), Call(count), Threaten, Show(0x3A)],
    &[Step, When(LowMark, &[]), Next, Fly, Call(forget_hit), StopUp, Pull(0), Call(start_crusher)],
    &[Call(crush::<0x3B>), Call(stop_flicker), Next, LowerTo(0), NotInAir, Show(0x3C)],
    ENDS,
];
fn start_crusher(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = player.ahead([3 << 16, 6 << 16, 9 << 16][level(player)]);
    player.motion.more_x = 0;
    Ok(false)
}

/// Some kicks forward, and with more strength he slides at the end.
const SUPER_KICKS: Script = &[
    &[
        Next,
        Spend,
        // Only here the lights take their places before the images that he leaves (`0x48450`).
        Flash,
        Threaten,
        Fly,
        Speed([8 << 16, 0x2_8000, -0x4000, -0x4000]),
        ShowBy(0x1D),
    ],
    &[
        Step,
        When(Mark(2), &[All(GO), Safe([4, 8, 0x11])]),
        FreezeQuietly,
        When(Marked, &[]),
        Unfreeze,
        When(Is(has_to_look), &[]),
        When(Stays, &[]),
        Next,
        SayLand,
        Speed([0xA << 16, 0x2_8000, -0x1000, -0x3000]),
        ShowBy(0x20),
    ],
    &[
        When(Stays, &[Step]),
        Land,
        When(WasWeak, &[Part(0xA), Show(0x24)]),
        When(IsStrength(2), &[Part(0xA), Show(0x25)]),
        Part(6),
        Show(0x23),
    ],
    &[Also(Marked, &[Next, SpeedAcross([0xE << 16, -0x8000])]), Step],
    &[Call(slide), Step],
    ENDS,
];
/// When he stops, the next frame comes at once.
fn slide(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = player.x.wrapping_add(player.motion.x);
    player.motion.x += player.motion.more_x;
    if player.motion.x == 0 {
        player.x &= !0xFFFF;
        player.follow(scene, &[Next, Hurry, Step])?;
    }
    Ok(false)
}

/// He jumps over the other one, and goes back with a blow.
const SKULL_DIVER: Script = &[
    &[Next, Call(forget_hit), Call(jump_to_head::<0, 6, -0x5000>), Show(0xA)],
    LEAVES_FLOOR,
    &[DIVES, When(Is(is_fast), &[Step]), Call(dive)],
    &[DIVES, Also(NoMark, &[Call(steer::<4>)]), Step],
    ENDS,
];
const DIVES: Do = When(Is(goes_under), &[Part(8), SayLand, LowerTo(0), Show(0x30)]);
fn is_fast(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let fast = if player.is_alone() { 4 } else { 5 };
    (player.motion.y >> 16).abs() > fast
}
fn dive(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const SHOW: u8 = 0x14;
    let pressed = player.pressed >> 8 & PUNCHES;
    let which = if player.is_alone() {
        press_alone(scene)
    } else {
        (pressed != 0).then(|| pressed.trailing_zeros() as u8)
    };
    let Some(which) = which else { return player.follow_one(scene, Step) };
    player.looks_right = scene.other.column() >= player.column();
    player.follow(
        scene,
        &[Next, Show(SHOW + which), Speed([-7 << 16, 0x3_8000, 0x4000, -0x4000]), Gain(6)],
    )
}

const PROVOKE: Script = &[&[Next, Bind, Taunt, StopAttack, NotLow, Call(show_taunt)], ENDS];
fn show_taunt(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let index = if stick(player) & FORWARD != 0 { 0x18 } else { 0x17 };
    player.follow_one(scene, Show(index))
}

/// After guarding, he disappears first. With style V it is a blow.
const ANSWER: Script = &[
    LEAVES_DUST,
    &[When(Playing, &[Step]), Next, Show(0x1A)],
    &[When(Playing, &[Step]), StopAttack, Stand],
];
const LEAVES_DUST: Part = &[Next, Shine, Call(leave_dust)];
fn leave_dust(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.random.skip(2);
    Ok(false)
}
/// With style A he goes behind the other one, if they are near.
const ANSWER_BEHIND: Script = &[
    LEAVES_DUST,
    &[
        When(Playing, &[Step]),
        When(Is(is_near), &[Next, Show(0x1B)]),
        Part(6),
        Glow(0x3E),
        Safe([8; 3]),
        Show(0x1C),
    ],
    &[VANISHES, When(Playing, &[Step]), Next, Call(go_behind), Show(0x1C)],
    &[IS_BACK, When(Over, &[Stand]), Step],
];
fn is_near(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    const COLUMNS: i16 = 0xA0;
    const ROWS: i16 = 0x60;
    let other = &*scene.other;
    !player.harm.is_by_shot
        && player.column().wrapping_sub(other.column()).wrapping_abs() <= COLUMNS
        && player.row().wrapping_sub(other.row()).wrapping_abs() <= ROWS
}
fn go_behind(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const AWAY: i32 = 0x70 << 16;
    let other = &*scene.other;
    player.looks_right = other.looks_right;
    let x = other.x.wrapping_sub(player.ahead(AWAY));
    player.x = x & !0xFFFF | player.x & 0xFFFF;
    Ok(false)
}

pub(super) fn script(id: u8) -> Option<Script> {
    Some(match id {
        0 => TWO_KICKS,
        2 => HEAD_PRESS,
        4 => THROW_FIRE,
        6 => WARP,
        8 => SUPER_CRUSHER,
        0xA => SUPER_KICKS,
        0xC => SKULL_DIVER,
        0xE => ANSWER,
        0x10 => PROVOKE,
        0x12 => ANSWER_BEHIND,
        0x16 => CRUSHER,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lights_of_his_kicks_come_before_his_images() {
        let place = |wanted: fn(&Do) -> bool| SUPER_KICKS[0].iter().position(wanted).unwrap();
        assert!(place(|one| matches!(one, Flash)) < place(|one| matches!(one, Threaten)));
    }
}
