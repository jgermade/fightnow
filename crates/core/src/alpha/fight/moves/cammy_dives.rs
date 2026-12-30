//! What *Cammy* does with all of her meter: she goes through the view many times, from one edge to another, and the
//! last time she takes the other one with her (`0x5CC48`).

use super::{
    super::{
        FLOOR,
        hold::Reach,
        player::Player,
        script::{Do::*, If::*, Part, Place, Scene, Script},
    },
    is_down,
};
use crate::{
    DataError,
    alpha::character::{byte, word},
};

pub(super) const DIVES: Script = &[
    &[Next, NotLow, Call(start), Show(0x44)],
    &[Step, When(Marked, &[]), Next, Fly, Call(jump)],
    &[Step, When(NoMark, &[]), Next, Raise(0x28)],
    &[Move, When(Is(is_high), &[Step]), Next, Call(come_back), Spend, Threaten, Show(0x45)],
    &[Step, When(LowMark, &[]), Next, Freeze, Wait(0x38), Show(0x5B)],
    &[
        Step,
        Tick,
        When(Is(goes_on), &[]),
        Part(0x12),
        Unfreeze,
        Call(leave_view),
        Safe([0; 3]),
        Face,
        Call(rise),
        Show(0x4F),
    ],
    &[Step, Also(HasStride, &[Call(rise_by_stride), ClearStride]), When(NoMark, &[]), Next],
    &[Step, Call(dive)],
    AIMS,
    AIMS,
    AIMS,
    &[Move, When(Is(does_not_land), &[Step]), Next, LandAsIs, Wait(0x10), ShowUsual(0x11)],
    &[When(Playing, &[Step]), Tick, When(Is(goes_on), &[Step]), Stand],
    &[Step, When(Marked, &[]), Next, Fly, Speed([4 << 16, 0x8_8000, -0x800, -0x5800])],
    &[Move, When(Is(rises), &[Step]), Next, Show(0x4E)],
    &[Move, When(Is(is_under), &[Next, LandQuietly, ClearMark, Step]), Also(NoMark, &[Step])],
    &[Next, Shake(0x16), Wait(0x10), Hurt(0x8E)],
    &[
        When(Waits, &[]),
        Next,
        Call(free_other),
        Throw(0x8D),
        Speed([-2 << 16, 5 << 16, 0, -0x3C00]),
    ],
    &[Also(Marked, &[Hurry, Step]), Move, When(Is(does_not_land), &[Step]), Stand],
];
const AIMS: Part = &[When(Playing, &[Step]), Part(0xC), Call(aim)];

// What is kept in `Doing::more`: to where she goes, one of 64 ways, the steps until she turns a bit, whether she has
// touched them, how many times she can miss, and how many blows are left.
const WAY: usize = 0;
const UNTIL_TURN: usize = 1;
const TOUCHED: usize = 2;
const CHANCES: usize = 3;
const BLOWS: usize = 4;

/// What there is for each of the ways: which animation, and the speeds to the side and up.
const SHOWS: u32 = 0x5_DB74;
const SPEEDS: u32 = 0x5_DBB4;

/// How wide the view is for her, and how far from the floor its top is.
const WIDTH: i16 = 0x180;
const TOP: i16 = (FLOOR >> 16) as i16 + 0xC8;

fn start(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more = [0, 0, 0, 0, i16::from(player.last_strength / 2) + 1, 0];
    player.has_hit = false;
    Ok(false)
}
/// To the corner that they ask for with the stick.
fn jump(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const RIGHT: u16 = 1;
    let x = match player.raw & 3 {
        0 => 0,
        way => {
            let corner = scene.view.x + if way & RIGHT != 0 { WIDTH } else { 0 };
            ((i32::from(corner) << 16) - player.x) >> 5
        }
    };
    player.motion.x = x;
    [player.motion.more_x, player.motion.y, player.motion.more_y] = [0, 0xB << 16, -0x5800];
    Ok(false)
}
fn is_high(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() <= (FLOOR >> 16) as i16 + 0xB8
}
fn put_at_row(player: &mut Player, row: i16) {
    player.y = i32::from(row) << 16 | player.y & 0xFFFF;
}
fn come_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.safe_from_holds = 2;
    put_at_row(player, (FLOOR >> 16) as i16 + 0x84);
    Ok(false)
}
fn goes_on(player: &mut Player, _: &mut Scene<'_>) -> bool {
    (player.hold.count as i8) >= 0
}
fn leave_view(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.leaves_view = true;
    Ok(false)
}
fn rise(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.y += 0x20 << 16;
    Ok(false)
}
fn rise_by_stride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.y += i32::from(player.animation.frame.stride) << 16;
    Ok(false)
}
fn rises(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.y >= 0
}
fn is_under(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    is_down(player, scene)
}
fn does_not_land(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    rises(player, scene) || !is_down(player, scene)
}
fn free_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.harm.has_fallen = true;
    scene.other.stop = 0;
    Ok(false)
}

/// The way from her to a bit over the feet of the other one, clockwise from up (`0x5DAEE`).
fn way_to(player: &Player, other: &Player) -> u8 {
    const QUARTER: u8 = 0x40;
    const HALF: u8 = 0x80;
    let x = other.column().wrapping_sub(player.column());
    let y = other.row().wrapping_add(0x16).wrapping_sub(player.row());
    let [far, high] = [x, y].map(|one| u32::from(one.unsigned_abs()));
    let [is_left, is_below] = [x < 0, y < 0];
    let way = if y == 0 {
        if is_left { QUARTER + HALF } else { QUARTER }
    } else if x == 0 {
        if is_below { HALF } else { 0 }
    } else if far == high {
        [0x20, 0x60, 0xE0, 0xA0][2 * usize::from(is_left) + usize::from(is_below)]
    } else {
        let is_flat = high < far;
        let more = (((high.min(far) << 16) / high.max(far) * 0x20) >> 16) as u8;
        // From the nearest of the four straight ways.
        let (from, is_after) = match (is_flat, is_left, is_below) {
            (false, false, false) => (0, true),
            (false, false, true) => (HALF, false),
            (false, true, false) => (0, false),
            (false, true, true) => (HALF, true),
            (true, false, false) => (QUARTER, false),
            (true, false, true) => (QUARTER, true),
            (true, true, false) => (QUARTER + HALF, true),
            (true, true, true) => (QUARTER + HALF, false),
        };
        if is_after { more.wrapping_add(from) } else { u8::wrapping_sub(from, more) }
    };
    way.wrapping_add(2) >> 2
}

/// Goes in her way from now on (`0x5D266`).
fn go_that_way(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let way = u32::from(player.doing.more[WAY] as u8);
    let speed =
        |more| word(scene.program, SPEEDS + 4 * way + more).map(|one| i32::from(one as i16) << 8);
    [player.motion.x, player.motion.y] = [speed(0)?, speed(2)?];
    let show = byte(scene.program, SHOWS + way)?.wrapping_add(0x52);
    player.follow_one(scene, Show(show))
}

/// Once she has come to an edge she looks for them again, but never goes back by the same way (`0x5D218`).
fn aim(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const DELAY: i16 = 7;
    const OPPOSITE: u8 = 0x20;
    [player.doing.more[UNTIL_TURN], player.doing.more[TOUCHED]] = [DELAY, 0];
    let mut way = way_to(player, scene.other);
    let back = player.doing.more[WAY] as u8 ^ OPPOSITE;
    if way == back {
        way = way.wrapping_add_signed(if back & OPPOSITE != 0 { -2 } else { 2 });
    }
    player.doing.more[WAY] = way.into();
    go_that_way(player, scene)?;
    player.looks_right = player.motion.x >= 0;
    Ok(false)
}

fn dive(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.was_guarded {
        return bounce(player, scene);
    }
    if player.has_hit {
        player.harm.holds_view = true;
        [player.doing.more[TOUCHED], player.doing.more[CHANCES]] = [1, 2];
        player.has_hit = false;
        let high = scene.other.row() - (FLOOR >> 16) as i16;
        scene.other.stop = scene.other.stop.wrapping_add((high >> 4) as u8).wrapping_add(0x10);
        player.doing.more[BLOWS] -= 1;
        if player.doing.more[BLOWS] < 0 {
            return take_them(player, scene);
        }
    }
    if player.doing.more[TOUCHED] == 0 {
        player.doing.more[UNTIL_TURN] -= 1;
        let [way, goal] = [player.doing.more[WAY] as u8, way_to(player, scene.other)];
        if player.doing.more[UNTIL_TURN] == 0 && way != goal {
            let more = if (goal.wrapping_sub(way) as i8) < 0 { -1 } else { 1 };
            player.doing.more[WAY] = way.wrapping_add_signed(more).into();
            go_that_way(player, scene)?;
        }
    }
    player.x = player.x.wrapping_add(player.motion.x);
    player.y = player.y.wrapping_add(player.motion.y);
    look_for_edge(player, scene)
}

/// She leaves the view, and comes back through the same place if they are in the air (`0x5D0F0`).
fn look_for_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let quarter = player.doing.more[WAY] as u8 >> 4 & 3;
    let [goes_up, goes_right] = [matches!(quarter, 0 | 3), quarter < 2];
    let row = player.row();
    let column = player.column().wrapping_sub(scene.view.x);
    let floor = (FLOOR >> 16) as i16;
    let is_over = if goes_up { row > TOP } else { row < floor };
    let is_out = if goes_right { column > WIDTH } else { column < 0 };
    if !is_over && !is_out {
        return Ok(false);
    }
    if !scene.other.is_in_air || {
        player.doing.more[CHANCES] -= 1;
        player.doing.more[CHANCES] < 0
    } {
        return if is_over && goes_up { fall(player, scene) } else { bounce(player, scene) };
    }
    if is_over {
        let (row, part, show) = if goes_up { (TOP, 0x12, 0x4F) } else { (floor, 0x10, 0x51) };
        put_at_row(player, row);
        return player.follow(scene, &[Part(part), Show(show)]);
    }
    player.looks_right = !goes_right;
    let column = scene.view.x + if goes_right { WIDTH } else { 0 };
    player.x = i32::from(column) << 16 | player.x & 0xFFFF;
    player.follow(scene, &[Part(0x14), Show(0x50)])
}

fn bounce(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.holds_view = false;
    let show = (0x12 + player.last_strength) / 2;
    player.follow(scene, &[Part(0x16), Speed([-0xC000, 8 << 16, 0, -0x6000]), Show(show)])
}
fn fall(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.harm.holds_view = false;
    player.follow(scene, &[Part(0x16), Speed([0, 0, 0, -0x5800]), ShowUsual(0x21)])
}
fn take_them(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const MIDDLE: i16 = 0xC0;
    const HOLDS: &[super::super::script::Do] =
        &[Part(0x1A), Call(look_inside), Show(0x4D), Put(Place::Holder)];
    fn look_inside(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
        player.harm.holds_view = false;
        player.looks_right = player.column().wrapping_sub(scene.view.x) <= MIDDLE;
        Ok(false)
    }
    if player.follow_one(scene, GrabAs(Reach::SurelyInAir, 0x8D, HOLDS))? {
        return Ok(true);
    }
    fall(player, scene)
}
