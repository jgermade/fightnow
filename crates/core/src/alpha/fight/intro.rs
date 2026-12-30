//! How the players come in before the first round (`0x2A070`). Each character has one or more ways, and some of them depend on
//! who the other one is, or on whether one of them is the computer.
//!
//! The parts have the numbers of the original.

use super::{
    Action, FLOOR, Player, effects,
    hold::Link,
    player::animations,
    script::{
        Do::{self, *},
        If::*,
        Part, Place, Scene, Script,
    },
};
use crate::{DataError, alpha::character::Style};

/// Things that come in with them.
macro_rules! brings {
    ($what:expr) => {
        Call(|player, _| {
            player.made.extend(($what)(player));
            Ok(false)
        })
    };
}

/// They show this until their intro says something else.
const COMES: u8 = 0x22;
/// The part of who has not started.
const NOT_YET: u8 = 0xFF;

const RYU: u8 = 0;
const KEN: u8 = 1;
const AKUMA: u8 = 2;
const CHARLIE: u8 = 3;
const CHUN_LI: u8 = 4;
const ADON: u8 = 5;
const SODOM: u8 = 6;
const GUY: u8 = 7;
const BIRDIE: u8 = 8;
const ROSE: u8 = 9;
const BISON: u8 = 10;
const SAGAT: u8 = 11;
const DAN: u8 = 12;
const SAKURA: u8 = 13;
const ROLENTO: u8 = 14;
const DHALSIM: u8 = 15;
const ZANGIEF: u8 = 16;
const GEN: u8 = 17;
const OTHER_GEN: u8 = 19;
const BALROG: u8 = 21;
const CAMMY: u8 = 22;
const HONDA: u8 = 24;
const BLANKA: u8 = 25;
pub(super) const MIKA: u8 = 26;
const CODY: u8 = 27;
const VEGA: u8 = 28;
const KARIN: u8 = 29;

/// What the colors are for some of them.
const SAGAT_GLOWS: u8 = 0x2A;
const BLANKA_GLOWS: u8 = 0x3C;
/// The sound of who goes up at once.
const LEAPS: u16 = 0x258;

/// What they remember while they come in, in [`more`](super::player::Doing::more): a second counter, the last mark and a place.
const COUNT: usize = 0;
const MARK: usize = 1;
const COLUMN: usize = 2;
const ROW: usize = 3;
/// How many marks there have been (`$A`), or what the things around them say.
pub(super) const TOLD: usize = 4;

impl Player {
    /// Makes them ready to come in.
    pub(super) fn wait_to_come(&mut self, program: &crate::rom::Memory) -> Result<(), DataError> {
        self.show(program, COMES)?;
        self.action = Action::Intro { part: NOT_YET };
        Ok(())
    }

    /// They are still coming in.
    pub(super) fn is_coming(&self) -> bool {
        matches!(self.action, Action::Intro { .. })
    }

    /// What brings them says how far it is.
    pub(super) fn hear(&mut self, told: i16) {
        if told != 0 && (self.is_coming() || matches!(self.action, Action::End(_))) {
            self.doing.more[TOLD] = told;
        }
    }

    /// What they leave behind while they run goes on.
    pub(super) fn is_running_in(&self) -> bool {
        self.is_coming() && self.doing.more[TOLD] >= 0
    }

    /// *Mika* has jumped from the ring.
    pub(super) fn has_left_ring(&self) -> bool {
        self.doing.more[TOLD] != 0
    }

    /// How many blows they have given, for what waits for them.
    pub(super) fn marks_told(&self) -> u8 {
        self.doing.more[TOLD] as u8
    }

    /// The rope that *Mika* comes on takes her, after both of them have moved.
    pub(super) fn swing_in(&mut self) {
        const COLUMNS: i32 = 10 << 16;
        let is_on_rope = self.character.index == MIKA && self.action == Action::Intro { part: 2 };
        if is_on_rope && (2..0x12).contains(&self.hold.count) {
            self.x += if self.looks_right { COLUMNS } else { -COLUMNS };
        }
    }

    /// The first step puts them in their places, and they do not look for motions in it.
    pub(super) fn waits_to_come(&self) -> bool {
        matches!(self.action, Action::Intro { part: NOT_YET })
    }

    pub(super) fn come_in(&mut self, mut scene: Scene<'_>, part: u8) -> Result<(), DataError> {
        let mut part = part;
        if part == NOT_YET {
            // The game chooses something else about them, which is for the end of the round.
            scene.random.roll();
            self.inputs = [0; 4];
            part = 0;
            self.action = Action::Intro { part };
        }
        if self.meet(&mut scene, part)? {
            return Ok(());
        }
        let script = script(self.character.index);
        if let Some(list) = script.get(usize::from(part / 2)) {
            self.follow(&mut scene, list)?;
        }
        Ok(())
    }
}

/// Which of its two numbers counts the parts in the original.
pub(super) fn numbers(who: u8, part: u8) -> [u8; 2] {
    let is_first =
        matches!(who, RYU | KEN | CHARLIE | ROSE | BISON | ROLENTO | DHALSIM | ZANGIEF | 30 | 31);
    match who {
        CAMMY => [part - 6, 2],
        // What he does alone is the second of his intros.
        BALROG if part < 0xA => [2, part],
        BALROG => [4, part - 8],
        _ if is_first => [part, 0],
        _ => [0, part],
    }
}

fn script(who: u8) -> Script {
    match who {
        RYU => RYU_COMES,
        KEN => KEN_COMES,
        AKUMA => AKUMA_COMES,
        CHARLIE => CHARLIE_COMES,
        CHUN_LI => CHUN_LI_COMES,
        ADON => ADON_COMES,
        SODOM => SODOM_COMES,
        GUY => GUY_COMES,
        BIRDIE => BIRDIE_COMES,
        ROSE => ROSE_COMES,
        BISON => BISON_COMES,
        SAGAT => SAGAT_COMES,
        DAN => DAN_COMES,
        SAKURA => SAKURA_COMES,
        ROLENTO => ROLENTO_COMES,
        DHALSIM => DHALSIM_COMES,
        ZANGIEF => ZANGIEF_COMES,
        GEN | OTHER_GEN => GEN_COMES,
        BALROG => BALROG_COMES,
        CAMMY => CAMMY_COMES,
        HONDA => HONDA_COMES,
        BLANKA => BLANKA_COMES,
        MIKA => MIKA_COMES,
        CODY => CODY_COMES,
        VEGA => VEGA_COMES,
        KARIN => KARIN_COMES,
        30 | 31 => PARTNERS_COME,
        _ => &[ENDS],
    }
}

/// They stand from the next step on.
fn stand(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Start;
    player.meet_at_once();
    player.is_in_air = false;
    player.show(scene.program, animations::STAND)?;
    Ok(false)
}
pub(super) const READY: Do = Call(stand);
/// When the animation ends.
const ENDS: Part = &[When(Over, &[READY]), Step];

/// The other one is this character.
fn faces<const WHO: u8>(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.character.index == WHO
}
/// The same, and one of the two is the computer.
fn faces_alone<const WHO: u8>(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.character.index == WHO && player.is_alone() != scene.other.is_alone()
}
/// The same, and it is the other one.
fn faces_computer<const WHO: u8>(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.character.index == WHO && scene.other.is_alone()
}
fn is_computer(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_alone()
}
fn is_odd(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.random.roll() & 1 != 0
}
/// Counts, and says when it has gone under zero.
fn has_counted(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let count = &mut player.doing.more[COUNT];
    *count -= 1;
    *count < 0
}
fn count<const STEPS: i16>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COUNT] = STEPS;
    Ok(false)
}

fn put_column(player: &mut Player, column: i16) {
    player.x = i32::from(column) << 16 | player.x & 0xFFFF;
}
/// Puts them so far from the left of the view, for the first player and for the second one.
fn at<const FIRST: i16, const SECOND: i16>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    let more = if player.team == 0 { FIRST } else { SECOND };
    put_column(player, scene.view.x.wrapping_add(more));
    Ok(false)
}
/// The usual place to fight.
const AT_PLACE: Do = Call(at::<0x60, 0x120>);
fn at_whole(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x &= !0xFFFF;
    at::<0x60, 0x120>(player, scene)
}
/// So far from the middle, more than now.
fn farther<const COLUMNS: i16>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let more = i32::from(COLUMNS) << 16;
    player.x += if player.team == 0 { -more } else { more };
    Ok(false)
}
/// The other way round.
fn nearer<const COLUMNS: i16>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    let more = i32::from(COLUMNS) << 16;
    player.x += if player.team == 0 { more } else { -more };
    Ok(false)
}

fn remember(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.goes_to = player.x;
    Ok(false)
}
/// Remembers the view.
fn remember_view(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COLUMN] = scene.view.x;
    Ok(false)
}
fn go_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = player.goes_to;
    Ok(false)
}
/// Only the column.
fn go_back_whole(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, (player.goes_to >> 16) as i16);
    Ok(false)
}

fn go_across(player: &mut Player) {
    player.x = player.x.wrapping_add(player.motion.x);
    player.motion.x = player.motion.x.wrapping_add(player.motion.more_x);
}
fn run(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    go_across(player);
    Ok(false)
}
/// Goes to the side, and says when they are past the place that they remember.
fn has_come_back(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let speed = player.motion.x;
    go_across(player);
    is_past(player, (player.goes_to >> 16) as i16, speed >= 0)
}
fn is_past(player: &Player, column: i16, to_right: bool) -> bool {
    let left = column.wrapping_sub(player.column());
    if to_right { left < 0 } else { left >= 0 }
}
/// The same, with where they look and not with their speed.
fn has_come_ahead(player: &mut Player, _: &mut Scene<'_>) -> bool {
    go_across(player);
    let left = ((player.goes_to >> 16) as i16).wrapping_sub(player.column());
    // The original compares it with the direction with all its bits.
    (left ^ if player.looks_right { 0 } else { -1 }) < 0
}
fn is_seen(player: &Player, from: i16, width: u16, start: i16) -> bool {
    player.column().wrapping_sub(from).wrapping_sub(start) as u16 <= width
}
/// Goes to the side, and says when they are in some columns of the view.
fn has_come_to<const START: i16, const WIDTH: u16>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> bool {
    go_across(player);
    is_seen(player, scene.view.x, WIDTH, START)
}
/// The same, with the view that they remember.
fn has_come_to_old<const START: i16, const WIDTH: u16>(
    player: &mut Player,
    _: &mut Scene<'_>,
) -> bool {
    go_across(player);
    is_seen(player, player.doing.more[COLUMN], WIDTH, START)
}

/// They shake for some steps, with a table of how much, and then they are where they were.
const SHAKES: [i16; 4] = [0, 2, 0, -2];
fn shake(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.hold.count = player.hold.count.wrapping_sub(2);
    let count = player.hold.count;
    let column = player.doing.more[COLUMN];
    put_column(player, column + SHAKES[usize::from(count & 6) / 2]);
    count == 0
}
fn remember_column(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[COLUMN] = player.column();
    player.doing.more[ROW] = player.row();
    Ok(false)
}
/// The same in two ways, for a number of steps that does not need to be in a byte.
fn shake_all(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const PLACES: [[i16; 2]; 8] =
        [[0, 0], [2, 2], [0, 0], [-2, -2], [0, 0], [2, -2], [0, 0], [-2, 2]];
    player.doing.more[COUNT] -= 4;
    let count = player.doing.more[COUNT];
    let [across, up] = PLACES[usize::from(count as u16 & 0x1F) / 4];
    let [column, row] = [COLUMN, ROW].map(|one| player.doing.more[one]);
    let is_over = count == 0;
    let [across, up] = if is_over { [0; 2] } else { [across, up] };
    put_column(player, column + across);
    player.y = i32::from(row + up) << 16 | player.y & 0xFFFF;
    is_over
}

/// The light of the number of the frame, on themselves.
fn light_by_mark(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let number = player.animation.frame.attack;
    add_light(player, scene, number)?;
    Ok(false)
}
fn add_light(player: &mut Player, scene: &mut Scene<'_>, number: u8) -> Result<(), DataError> {
    let on = player.clone();
    let light = effects::light(scene.program, player, &on, number, scene.random)?;
    player.made.push(light);
    Ok(())
}
/// The same for each mark that is not the last one, and how many there have been.
fn light_marks(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let mark = player.animation.frame.attack;
    if i16::from(mark) != player.doing.more[MARK] {
        player.doing.more[MARK] = mark.into();
        if mark != 0 {
            player.doing.more[TOLD] += 1;
            add_light(player, scene, mark)?;
        }
    }
    Ok(false)
}

// ---- Ryu and Ken, who gives him a hand if they are together.

const RYU_COMES: Script = &[
    &[
        Next,
        When(Is(faces::<KEN>), &[Part(4), Times(2), Call(face_partner), ShowUsual(0x30)]),
        When(Is(faces_computer::<SAGAT>), &[ShowUsual(0)]),
        ShowUsual(COMES),
    ],
    ENDS,
    &[
        Call(bring_partner),
        When(HasRunOut, &[Next, Turn, Call(hold_partner), Show(0), PutNow]),
        Step,
        StepOther,
    ],
    &[
        When(
            Marked,
            &[
                Next,
                Wait(7),
                TurnOther,
                Call(let_partner_go),
                Speed([-2 << 16, 4 << 16, 0, -0x4000]),
                ShowOther(0x18),
            ],
        ),
        Step,
        PutNow,
    ],
    &[
        When(Is(partner_lands), &[Part(2), Turn, ShowUsual(COMES)]),
        Also(TimeIsOut, &[StepOther]),
        Step,
    ],
];
/// Both of them stand in the middle.
fn face_partner(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    at::<0x60, 0x120>(player, scene)?;
    player.looks_right = player.team == 0;
    Ok(false)
}
fn bring_partner(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(scene.other, player.column());
    scene.other.looks_right = player.looks_right;
    Ok(false)
}
fn hold_partner(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    // Each of them goes for both, so it is faster.
    [player.hold.link, scene.other.hold.link] = [Link::Holds; 2];
    scene.place = Place::Held;
    Ok(false)
}
fn let_partner_go(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    [player.hold.link, scene.other.hold.link] = [Link::None; 2];
    Ok(false)
}
fn partner_lands(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    let other = &mut scene.other;
    let motion = &mut player.motion;
    other.x = other.x.wrapping_add(motion.x);
    motion.x = motion.x.wrapping_add(motion.more_x);
    other.y = other.y.wrapping_add(motion.y);
    motion.y = motion.y.wrapping_add(motion.more_y);
    let has_landed = other.y >> 16 <= FLOOR >> 16;
    if has_landed {
        other.y = FLOOR;
        put_column(other, (other.goes_to >> 16) as i16);
        other.hold.is_other = false;
    }
    has_landed
}

const KEN_COMES: Script = &[
    &[
        Next,
        When(
            Is(faces::<RYU>),
            &[Part(4), Call(remember), Other, Call(face_other_way), ShowUsual(0x30)],
        ),
        ShowUsual(COMES),
    ],
    &[When(Over, &[READY]), Also(Marked, &[ClearMark, Shake(0x18)]), Step],
    &[When(IsOther, &[]), Part(2), ShowUsual(COMES)],
];
fn face_other_way(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    at::<0x120, 0x60>(player, scene)?;
    player.looks_right = player.team != 0;
    Ok(false)
}

// ---- Akuma and Gen, who fight for a moment if one of them is the computer.

const AKUMA_COMES: Script = &[
    &[
        When(Is(faces_alone::<GEN>), AKUMA_RUNS),
        When(Is(faces_alone::<OTHER_GEN>), AKUMA_RUNS),
        Part(0xE),
        All(ENDS),
    ],
    &[When(Is(has_come_back), &[Next, Call(go_back_whole), Call(count::<0xF>), Show(0x2A)])],
    &[When(
        Is(has_counted),
        &[
            Next,
            CoverAll(0xFFFF),
            Call(show_other),
            Call(stop_running),
            Call(count::<0x3E>),
            Wait(0),
        ],
    )],
    &[
        Call(light_often::<3, 0x68, false>),
        When(Is(has_counted), &[Next, Uncover, Call(count::<0x40>), ShowUsual(0)]),
    ],
    &[
        When(Is(has_counted), &[Next, Call(count::<0xF0>), Call(remember_column), ShowUsual(0x15)]),
        Step,
    ],
    &[When(Is(shake_all), &[Next, Turn, ShowUsual(0xA)]), Step],
    ENDS,
    ENDS,
];
const AKUMA_RUNS: &[Do] = &[
    Next,
    Call(remember),
    Call(run_through::<-0x30, 0x1B0, 7>),
    brings!(effects::run),
    Voice(0xF),
    Show(0x29),
];
/// They come running from out of the view, to the other side.
fn run_through<const SECOND: i16, const FIRST: i16, const SPEED: i32>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.looks_right = player.team != 0;
    let speed = SPEED << 16;
    player.motion.x = if player.team != 0 { speed } else { -speed };
    player.motion.more_x = 0;
    player.doing.more[TOLD] = 0;
    at::<FIRST, SECOND>(player, scene)
}
fn stop_running(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TOLD] = -1;
    Ok(false)
}
fn show_other(_: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    scene.other.is_unseen = false;
    Ok(false)
}
/// A light every some steps.
fn light_often<const EVERY: u8, const NUMBER: u8, const WHITENS: bool>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.hold.count = player.hold.count.wrapping_add(1) & EVERY;
    if player.hold.count == 0 {
        player.follow_one(scene, Light(NUMBER))?;
        player.whitens |= WHITENS;
    }
    Ok(false)
}

const GEN_COMES: Script = &[
    &[Next, When(Is(faces_alone::<AKUMA>), GEN_WAITS), All(ENDS)],
    ENDS,
    GEN_WAITS,
    &[
        When(
            Is(meets_other),
            &[Next, Call(become_gen::<OTHER_GEN>), Call(count::<0x1C>), ShowUsual(0x15)],
        ),
        Step,
    ],
    &[Also(Is(has_counted), &[Next, Call(count::<0x100>), Call(remember_column)]), Step],
    &[
        When(
            Is(shake_all),
            &[
                Next,
                Call(become_gen::<GEN>),
                Call(expect_marks),
                brings!(effects::run),
                ShowUsual(0x31),
            ],
        ),
        Step,
    ],
    &[
        When(Over, &[Next, SpeedAcross([0x20 << 16, -0x2_4000]), Light(0x54), White, Show(0x4D)]),
        Step,
    ],
    &[When(Is(has_come_ahead), &[Next, Call(go_back), Call(count::<0x28>), Wait(0)])],
    &[Also(LowMark, &[Step]), Call(light_often::<7, 0xDD, true>), When(Is(has_counted), &[Next])],
    &[When(Over, &[Next, Call(stop_running), Turn, ShowUsual(0xA)]), Step],
    &[When(Is(is_marked_to_end), &[READY]), Step],
];
/// Before the last frame has ended.
fn is_marked_to_end(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.flags != 0
}
const GEN_WAITS: &[Do] =
    &[Part(6), Call(remember), Call(run_through::<0x30, 0x150, 0>), ShowUsual(0x29)];
fn meets_other(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    is_seen(scene.other, player.column(), 0xC0, -0x60)
}
fn become_gen<const WHO: u8>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.character.index = WHO;
    Ok(false)
}

// ---- Charlie, who comes down if the other one is the M. Bison of the computer.

const CHARLIE_COMES: Script = &[
    &[
        Next,
        When(
            Is(faces_computer::<BISON>),
            &[
                Part(4),
                Wait(0x50),
                Turn,
                Speed([0, 0, 0, -0x2400]),
                LowerTo(0xF0 - FLOOR_ROW),
                Glow(CHARLIE_IS_DARK),
                brings!(effects::plane),
                ShowUsual(0x32),
            ],
        ),
        ShowUsual(COMES),
    ],
    ENDS,
    &[When(TimeIsOut, &[Next, All(CHARLIE_FALLS)])],
    CHARLIE_FALLS,
    &[When(Over, &[Part(2), Turn, ShowUsual(0x31)]), Step],
];
/// Until he gets down from what brings him.
const CHARLIE_IS_DARK: u8 = 0x52;
const FLOOR_ROW: i16 = (FLOOR >> 16) as i16;
const CHARLIE_FALLS: Part = &[When(Touches, &[Next, LandAsIs, ShowUsual(0x30)]), Step];

const CHUN_LI_COMES: Script = &[&[Part(4), All(ENDS)], &[], ENDS];
const BIRDIE_COMES: Script = &[&[Next, ShowUsual(COMES)], ENDS];

// ---- Adon and Sagat, his master.

const HITS_GROUND: &[Do] = &[Next, Call(remember_column), Call(light_by_mark), White];
const ADON_SHAKES: Part =
    &[When(Is(shake), &[Next, Call(go_to_column), SpeedAcross([-2 << 16, 0x5C00])])];
fn go_to_column(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, player.doing.more[COLUMN]);
    Ok(false)
}
const SLIDES: Part = &[Call(run), Also(Is(goes_ahead), &[Next, ClearMark]), When(LowMark, &[Step])];
fn goes_ahead(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.motion.x == 0 || (player.motion.x > 0) == player.looks_right
}

const ADON_COMES: Script = &[
    &[When(Is(faces_alone::<SAGAT>), ADON_MEETS), Part(4), ShowUsual(COMES)],
    &[Part(4), ShowUsual(COMES)],
    ENDS,
    ADON_MEETS,
    &[Also(HasPositiveMark, &[Wait(0x10), All(HITS_GROUND)]), Step],
    ADON_SHAKES,
    SLIDES,
    &[Also(HasPositiveMark, &[Wait(0x20), All(HITS_GROUND)]), Step],
    ADON_SHAKES,
    SLIDES,
    &[
        Also(
            HasPositiveMark,
            &[Next, Wait(0x30), Call(remember_column), brings!(effects::last_shake), Say(0x23C)],
        ),
        Step,
    ],
    ADON_SHAKES,
    SLIDES,
    &[When(Over, &[Next, ShowUsual(0x39)]), Step],
    &[Also(Marked, &[Next, brings!(effects::glint::<-0x11, 0x67>)]), Step],
    &[When(Over, &[READY, Call(at_whole)]), Step],
];
const ADON_MEETS: &[Do] = &[Part(8), Call(nearer::<0x14>), ShowUsual(0x38)];

const SAGAT_COMES: Script = &[
    &[
        When(Is(faces_ryu_alone), SAGAT_AND_RYU),
        When(Is(faces_alone::<ADON>), SAGAT_MEETS),
        All(SAGAT_COMES_IN),
    ],
    SAGAT_COMES_IN,
    ENDS,
    SAGAT_AND_RYU,
    &[When(Over, &[Next, Speed([0x2_8000, 8 << 16, 0, -0x8000]), Fly, ShowUsual(0x14)]), Step],
    &[When(Touches, &[Next, LandAsIs, AT_PLACE, ShowUsual(0x11)]), Step],
    &[When(Over, &[READY, Glow(0)]), Step],
    SAGAT_MEETS,
    &[Also(HasPositiveMark, &[Next, Wait(0x10), Call(remember_column)]), Step],
    ADON_SHAKES,
    SLIDES,
    &[Also(HasPositiveMark, &[Next, Wait(0x20), Call(remember_column)]), Step],
    ADON_SHAKES,
    SLIDES,
    &[Also(HasPositiveMark, &[Wait(0x30), Next, Call(remember_column)]), Step],
    ADON_SHAKES,
    SLIDES,
    &[When(Over, &[Next, Wait(0x45), ShowUsual(0x23)]), Step],
    &[When(TimeIsOut, &[READY, Call(at_whole)]), Step],
    SAGAT_WAITS,
    &[Also(Marked, &[Next, ClearMark, brings!(effects::glint::<3, 0x7B>)]), Step],
    &[Also(HighMark, &[Next, Cover(0xF000)]), Step],
    &[
        Also(
            LowMark,
            &[
                Next,
                Uncover,
                Call(light_himself::<0x14>),
                White,
                Speed([9 << 16, 7 << 16, -0x8000, -0x6000]),
                Fly,
            ],
        ),
        Step,
    ],
    &[When(Is(has_fallen), &[Next, LandQuietlyWhole, ShowUsual(0x11)]), Step],
    &[When(Over, &[Part(8), ShowUsual(0x32)]), Step],
    &[Part(0xC), ShowUsual(0x32)],
];
const SAGAT_COMES_IN: &[Do] =
    &[Part(4), When(Is(faces::<RYU>), &[ShowUsual(0x32)]), ShowUsual(COMES)];
const SAGAT_MEETS: &[Do] = &[Part(0x10), Call(nearer::<0x14>), ShowUsual(0x40)];
const SAGAT_AND_RYU: &[Do] = &[
    When(IsStyle(Style::X), SAGAT_WAITS),
    When(IsStyle(Style::A), &[Part(0xC), ShowUsual(0x32)]),
    Part(8),
    Call(nearer::<0x50>),
    Glow(SAGAT_GLOWS),
    brings!(effects::cape),
    ShowUsual(0x30),
];
const SAGAT_WAITS: &[Do] = &[Part(0x28), Glow(SAGAT_GLOWS), ShowUsual(0x41)];
fn faces_ryu_alone(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.is_alone() && scene.other.character.index == RYU
}
fn light_himself<const NUMBER: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    add_light(player, scene, NUMBER)?;
    Ok(false)
}
/// Goes on until it would go back, and falls.
fn has_fallen(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    go_across(player);
    if !goes_ahead(player, scene) {
        [player.motion.x, player.motion.more_x] = [0; 2];
    }
    player.move_straight();
    player.motion.y < 0 && player.row() <= FLOOR_ROW
}

// ---- Guy, who comes from above or running, and meets Cody.

const GUY_COMES: Script = &[
    &[When(Is(faces_alone::<CODY>), GUY_MEETS), When(Is(is_odd), GUY_RUNS), All(GUY_JUMPS)],
    GUY_JUMPS,
    &[Also(Lands, &[Next, LandQuietlyWhole, AT_PLACE]), Also(NoMark, &[Step])],
    ENDS,
    GUY_RUNS,
    &[
        When(
            Is(has_come_to_old::<0x60, 0xC0>),
            &[Next, Call(appear), Call(at_old_place), Voice(8), ShowUsual(0x3A)],
        ),
        Step,
    ],
    ENDS,
    GUY_MEETS,
    &[When(TimeIsOut, &[Next, Show(0x13)])],
    &[Step, When(Is(is_lit), &[Next, Fly, Rise(2 << 16), Pull(-0x1000), Call(forget_marks)])],
    &[
        Call(suffer),
        MoveStraight,
        Also(Falling, &[Next, Call(lose_armour), Call(count::<0x18>), Say(LEAPS)]),
        Call(step_slowly),
    ],
    &[When(Is(has_counted_and_marked), &[Next, StopUp, Pull(-0x4800), Show(0x16)]), Step],
    &[When(TouchesStraight, &[Next, LandQuietly, Wait(0x18), Show(0x19)]), Step],
    &[When(Is(has_waited_over), &[Next, Call(walk_back), ShowUsual(2)]), Step],
    &[When(Is(has_come_back), &[READY, Call(heal)]), Step],
];
const GUY_JUMPS: &[Do] = &[
    Part(4),
    Fly,
    Call(farther::<0x90>),
    Raise(0x38),
    Speed([4 << 16, 1 << 16, 0, -0x2A00]),
    brings!(effects::leaves),
    Say(LEAPS),
    ShowUsual(0x38),
];
const GUY_RUNS: &[Do] = &[
    Part(0xA),
    Call(hide),
    Call(farther::<0x90>),
    SpeedAcross([8 << 16, 0]),
    Call(remember_view),
    brings!(effects::images),
    ShowUsual(0x39),
];
const GUY_MEETS: &[Do] = &[
    Part(0x10),
    Call(remember),
    Call(farther::<0x20>),
    Call(expect_marks),
    brings!(effects::armour_of_guy),
    StopUp,
    Wait(0x78),
    ShowUsual(0x24),
    Call(skip_frames::<2>),
];
fn expect_marks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TOLD] = 0;
    Ok(false)
}
/// What was around them has nothing else to wait for.
fn lose_armour(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TOLD] = -1;
    Ok(false)
}
/// They start with another frame, which is seen for as long as the first one.
fn skip_frames<const FRAMES: u32>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    const FRAME: u32 = 0x14;
    let steps = player.animation.steps;
    player.show_frame_at(scene.program, FRAMES * FRAME)?;
    player.animation.steps = steps;
    Ok(false)
}
fn hide(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.is_unseen = true;
    Ok(false)
}
fn appear(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.is_unseen = false;
    Ok(false)
}
fn at_old_place(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, player.doing.more[COLUMN] + if player.team == 0 { 0x60 } else { 0x120 });
    Ok(false)
}
/// The frame has a light.
fn is_lit(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.frame.attack != 0
}
fn forget_marks(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[MARK] = 0;
    Ok(false)
}
/// *Cody* hits him as in their game, and it is seen in his health.
fn suffer(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const HURTS: i16 = 0x10;
    if player.animation.frame.attack != 0 {
        let before = player.doing.more[TOLD];
        light_marks(player, scene)?;
        player.health -= HURTS * (player.doing.more[TOLD] - before);
    }
    Ok(false)
}
fn heal(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.health = super::hits::HEALTH;
    Ok(false)
}
fn step_slowly(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.hold.count = player.hold.count.wrapping_add(1) & 1;
    if player.hold.count != 0 { player.follow_one(scene, Step) } else { Ok(false) }
}
fn has_counted_and_marked(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    has_counted(player, scene) && player.animation.frame.mark != 0
}
/// Counts only once the animation has ended.
fn has_waited_over(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.animation.is_over() && {
        player.hold.count = player.hold.count.wrapping_sub(1);
        player.hold.count > 0x7F
    }
}
/// It would be two and a half, but the game only looks at the whole part.
fn walk_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = if player.team == 0 { 2 << 16 } else { -3 << 16 };
    player.motion.more_x = 0;
    Ok(false)
}
fn go_nearer<const SPEED: i32>(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = if player.team == 0 { SPEED } else { -SPEED };
    player.motion.more_x = 0;
    Ok(false)
}

// ---- Rose and M. Bison.

const ROSE_COMES: Script = &[
    &[
        When(
            Is(faces_computer::<BISON>),
            &[Part(4), Wait(0x3F), Dash(0x40), SpeedAcross([-1 << 16, 0]), ShowUsual(0x34)],
        ),
        Next,
        Fly,
        brings!(effects::waves),
        ShowUsual(COMES),
    ],
    &[When(Over, &[READY, LandQuietly]), Step],
    &[GoAcross, When(TimeIsOut, &[Next, ShowUsual(0x35)]), Step],
    &[Also(Marked, &[ClearMark, brings!(effects::thrown), Light(0x44)]), All(ENDS)],
];

/// The one of the computer is the last one of the game, and he comes in in another way.
const BISON_COMES: Script = &[
    &[
        When(Is(is_last), LAST_BISON_COMES),
        When(Is(faces::<CAMMY>), &[Part(8), ShowUsual(0x33)]),
        Call(float),
        All(BISON_FALLS),
    ],
    BISON_FALLS,
    &[Call(sink), Also(Is(is_under::<0x20>), &[Next, brings!(effects::landing_bison)]), Step],
    &[
        Call(sink),
        When(
            Is(is_under::<0x10>),
            &[
                Next,
                Land,
                When(
                    Is(is_last),
                    &[
                        When(Is(faces::<ROSE>), &[Part(0xA), Show(0x19)]),
                        Voice(0x17),
                        ShowUsual(0x31),
                    ],
                ),
                ShowUsual(0x31),
            ],
        ),
        Step,
    ],
    ENDS,
    &[When(Over, &[Next, ShowUsual(0x35)]), Step],
    &[When(Over, &[Next, ShowUsual(0x36)]), Step],
    &[
        Also(Marked, &[ClearMark, Glow(ABSORBS)]),
        When(Over, &[Next, Call(go_back_whole), Show(0x1C)]),
        Step,
    ],
    &[Also(Marked, &[ClearMark, Glow(0)]), All(ENDS)],
];
const LAST_BISON_COMES: &[Do] = &[
    Call(float),
    Also(Is(faces::<ROSE>), &[Call(remember), Dash(-0x30)]),
    LowerTo(0x60),
    ShowUsual(0x32),
    brings!(effects::falling_bison),
    All(BISON_FALLS),
];
const ABSORBS: u8 = 0x3E;
const BISON_FALLS: Part = &[
    Call(sink),
    Call(flicker),
    When(
        Is(is_under::<0x28>),
        &[
            Next,
            Call(stop_flicker),
            When(Is(is_last), &[brings!(effects::glowing_bison), ShowUsual(0x34)]),
            Step,
        ],
    ),
    Step,
];
fn flicker(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.flickers = !player.flickers && player.is_last_bison();
    Ok(false)
}
fn stop_flicker(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.flickers = false;
    Ok(false)
}
fn is_last(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.is_last_bison()
}
fn float(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const HEIGHT: i32 = 0x30 << 16;
    player.is_in_air = true;
    player.motion.y = -0xC000;
    player.y = FLOOR + HEIGHT;
    player.action = Action::Intro { part: 2 };
    Ok(false)
}
fn sink(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.y = player.y.wrapping_add(player.motion.y);
    Ok(false)
}
fn is_under<const ROWS: i16>(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.row() - ROWS < FLOOR_ROW
}

// ---- Dan, who falls from the hands of Blanka.

const DAN_COMES: Script = &[
    &[When(Is(faces_alone::<BLANKA>), DAN_HANGS), All(DAN_RUNS)],
    DAN_RUNS,
    &[
        When(
            Is(has_come_ahead),
            &[
                Next,
                Call(count::<0x48>),
                Call(go_back),
                When(Is(faces::<SAGAT>), &[ShowUsual(0x36)]),
                ShowUsual(0x23),
            ],
        ),
        Step,
    ],
    &[Step, When(Is(has_counted_to_zero), &[READY])],
    DAN_HANGS,
    &[When(
        Is(other_is_told),
        &[Next, Call(at::<0, 0x180>), Speed([3 << 16, -0x2000, 0, -0x2000])],
    )],
    &[When(Touches, &[LAND_WHOLE_AT, Show(3)]), Step],
    &[Also(Is(other_goes_up), &[Next]), Step],
    &[Next, Call(see_stars), Call(count::<0x78>), Call(show_own::<0x1A>)],
    &[When(Is(has_counted), &[READY, Say(0x241)]), Step],
];
const DAN_RUNS: &[Do] = &[
    Part(4),
    Call(remember),
    Call(at::<-0xB0, 0x230>),
    SpeedAcross([8 << 16, 0]),
    ShowUsual(COMES),
];
const DAN_HANGS: &[Do] = &[Part(0xA), Fly, Call(at::<-0x40, 0x1C0>), Raise(0x40), ShowUsual(COMES)];
const LAND_WHOLE_AT: Do = All(&[Next, LandQuietlyWhole, AT_PLACE]);
fn has_counted_to_zero(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[COUNT] -= 1;
    player.doing.more[COUNT] == 0
}
fn see_stars(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.see_stars(scene.random);
    Ok(false)
}
fn other_is_told(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.doing.more[TOLD] != 0
}
fn other_goes_up(_: &mut Player, scene: &mut Scene<'_>) -> bool {
    scene.other.motion.y >> 16 > 0
}
fn show_own<const INDEX: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.show_from(scene.program, crate::alpha::character::List::Own, INDEX)?;
    Ok(false)
}

// ---- Sakura, on her bicycle or sleeping.

const SAKURA_COMES: Script = &[
    &[
        When(Is(faces::<DAN>), SAKURA_SLEEPS),
        When(Is(faces::<KARIN>), SAKURA_SLEEPS),
        Call(start_to_ride),
        Next,
        ShowUsual(COMES),
    ],
    &[GoAcross, When(Is(is_at_middle), &[Next, ShowUsual(0x30)]), Step],
    &[
        Call(run),
        When(Is(goes_back), &[Next, Call(stop_riding), ShowUsual(0x31)]),
        Step,
        Call(slides),
    ],
    ENDS,
    SAKURA_SLEEPS,
    &[When(TimeIsOut, &[Part(6), ShowUsual(0x36)]), Step],
];
const SAKURA_SLEEPS: &[Do] = &[Part(0xA), Wait(0x78), ShowUsual(0x35)];
fn start_to_ride(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, if player.team == 0 { 0x390 } else { 0x170 });
    [player.motion.x, player.motion.more_x] =
        [8 << 16, -0x6000].map(|speed| if player.team == 0 { -speed } else { speed });
    Ok(false)
}
fn is_at_middle(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.column() == 0x280
}
fn goes_back(player: &mut Player, _: &mut Scene<'_>) -> bool {
    if player.team == 0 { player.motion.x > 0 } else { player.motion.x < 0 }
}
fn slides(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    player.raise_as_slides(scene)?;
    Ok(false)
}
fn stop_riding(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.x = (if player.team == 0 { 0x220 } else { 0x2E0 }) << 16;
    [player.motion.x, player.motion.more_x] = [0; 2];
    Ok(false)
}

const ROLENTO_COMES: Script = &[
    &[Next, LowerTo(0xF0), ShowUsual(COMES)],
    &[Also(NoMark, &[Next, Fly, StopUp, Pull(-0x2000)]), Step],
    &[When(TouchesStraight, &[Next, LandWhole, StopUp, Pull(0), ShowUsual(0x11)]), Step],
    ENDS,
];
const DHALSIM_COMES: Script = &[&[Next, brings!(effects::seat), All(ENDS)], ENDS];

// ---- Zangief, who comes with his ring against Mika.

const ZANGIEF_COMES: Script = &[
    &[
        When(
            Is(faces::<MIKA>),
            &[
                Part(4),
                brings!(effects::friends),
                Call(remember),
                Call(farther::<0xC0>),
                Call(go_nearer::<0x7_0000>),
                Show(0x21),
            ],
        ),
        Next,
        ShowUsual(COMES),
    ],
    STANDS_STILL,
    &[GoAcross, When(Is(is_in_view::<0x60, 0xC0>), &[Next, Call(go_back), ShowUsual(0x23)]), Step],
    &[When(Over, &[Next, ShowUsual(0x30)]), Step],
    STANDS_STILL,
];
/// The animation goes on while they stand.
const STANDS_STILL: Part = &[Also(Over, &[Call(ready)]), Step];
fn ready(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.action = Action::Start;
    Ok(false)
}
fn is_in_view<const START: i16, const WIDTH: u16>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> bool {
    is_seen(player, scene.view.x, WIDTH, START)
}

// ---- Balrog, who runs through his gym if he is the computer.

/// Once in every four steps, until it has counted them all.
fn raises_dust(player: &mut Player, _: &mut Scene<'_>) -> bool {
    let count = &mut player.hold.count;
    let goes_on = *count != 0;
    *count = count.saturating_sub(1);
    goes_on && *count & 3 == 0
}
const BALROG_COMES: Script = &[
    &[
        When(
            Is(is_computer),
            &[
                Next,
                Call(farther::<0xA0>),
                brings!(effects::bag),
                Call(count::<0x20>),
                Call(remember_view),
                Voice(0x11),
                ShowUsual(0x40),
            ],
        ),
        Part(0xA),
        Show(0x32),
    ],
    &[When(Is(has_counted), &[Next, Wait(0xFF), SpeedAcross([0xA << 16, 0])])],
    &[
        Also(Is(raises_dust), &[brings!(effects::raised)]),
        When(Is(has_come_to_old::<0x30, 0x120>), &[Next, Slow(-0xA000)]),
    ],
    &[
        Step,
        Also(NegativeStride, &[ClearStride, Light(0x40), Light(0x41), White]),
        When(Is(has_come_to_old::<0x60, 0xC0>), &[Next]),
    ],
    ENDS,
    ENDS,
];

const CAMMY_ARRIVES: &[Do] = &[Part(8), brings!(effects::cape_of_cammy), ShowUsual(COMES)];
const CAMMY_COMES: Script = &[
    &[
        When(
            Is(faces::<BISON>),
            &[When(Is(faces_computer::<BISON>), CAMMY_ARRIVES), Part(0xC), ShowUsual(0x32)],
        ),
        When(Is(is_odd), CAMMY_ARRIVES),
        Part(0xA),
        Show(0),
    ],
    &[],
    &[],
    &[],
    ENDS,
    ENDS,
    ENDS,
];

const HONDA_COMES: Script =
    &[&[Next, NotLow, Show(0xE)], &[Also(Marked, &[Next, brings!(effects::fan)]), Step], ENDS];

// ---- Blanka, who can come in four ways.

const BLANKA_COMES: Script = &[
    &[When(Is(faces_alone::<DAN>), BLANKA_AND_DAN), Call(choose_way)],
    BLANKA_HANGS,
    &[
        When(
            Is(is_told),
            &[
                Next,
                Call(at_edge),
                Speed([3 << 16, -0x2000, 0, -0x2000]),
                Voice(0x18),
                ShowUsual(COMES),
            ],
        ),
        When(WaitEnds, &[Voice(0x17)]),
    ],
    &[When(Touches, &[LAND_WHOLE_AT, ShowUsual(0x37)]), Step],
    &[When(Over, &[Next, Call(count::<2>), Call(show_by_style)]), Step],
    &[When(Is(has_turned_enough), BLANKA_IS_READY), Step],
    BLANKA_FALLS,
    &[When(TimeIsOut, &[Next, StopUp, Pull(-0x5800), Voice(0x18)])],
    &[
        Also(
            TouchesStraight,
            &[Next, Call(roll_back), Rise(4 << 16), brings!(effects::dusts), Voice(0x1F)],
        ),
        Step,
    ],
    &[Also(LandsStraight, &[Next, LandQuietly]), Step],
    &[When(Is(has_come_back), &[Call(go_back), WholeRow, All(BLANKA_IS_READY)]), Step],
    BLANKA_ROLLS,
    &[
        When(
            Touches,
            &[
                Next,
                Lower,
                Shake(0x20),
                brings!(effects::falls),
                brings!(effects::dusts),
                Speed([-0x1_2BB5, 0xA << 16, 0, -0x8000]),
                Voice(0x1E),
                ShowUsual(0x1F),
            ],
        ),
        Step,
    ],
    &[When(Lands, &[Next, LandQuietly, Call(at_whole), ShowUsual(4)]), Step],
    &[When(Over, &[Next, ShowUsual(0x23)]), Step],
    &[When(Over, BLANKA_IS_READY), Step],
    BLANKA_WAKES,
    ENDS,
    BLANKA_AND_DAN,
    &[
        When(Is(is_not_told), &[]),
        When(
            TimeIsOut,
            &[Next, Call(at_edge), Speed([6 << 16, 0, 0, -0x2800]), Voice(0x18), ShowUsual(COMES)],
        ),
    ],
    &[
        Move,
        Also(
            Is(has_passed_other),
            &[Next, Light(0x39), White, Speed([0x2_A000, 6 << 16, 0, -0x3000])],
        ),
        Step,
    ],
    &[When(Touches, &[Part(8), LandQuietlyWhole, Turn, AT_PLACE, ShowUsual(0x37)]), Step],
];
const BLANKA_IS_READY: &[Do] = &[READY, Glow(0)];
const BLANKA_HANGS: &[Do] = &[
    Part(4),
    Fly,
    Call(at_far_edge),
    Raise(0x40),
    Glow(BLANKA_GLOWS),
    Voice(0x17),
    Wait(0x18),
    brings!(effects::rope),
];
const BLANKA_FALLS: &[Do] = &[
    Part(0xE),
    Fly,
    Glow(BLANKA_GLOWS),
    Call(remember),
    Call(fall_near),
    LowerTo(0xD8),
    Wait(0x28),
    brings!(effects::falls),
    Shake(0x20),
];
const BLANKA_ROLLS: &[Do] = &[
    Part(0x18),
    Fly,
    Call(farther::<0x78>),
    Raise(0xA8),
    Speed([0xA_8000, -0xA_8000, 0, 0]),
    ShowUsual(0x40),
];
const BLANKA_WAKES: &[Do] = &[Part(0x22), Show(0x32)];
const BLANKA_AND_DAN: &[Do] = &[
    Part(0x26),
    Turn,
    Fly,
    Dash(-0x160),
    Raise(0x40),
    Wait(0x48),
    Glow(BLANKA_GLOWS),
    Voice(0x17),
    brings!(effects::rope),
];
fn choose_way(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const WAYS: [&[Do]; 4] = [BLANKA_HANGS, BLANKA_FALLS, BLANKA_ROLLS, BLANKA_WAKES];
    let way = usize::from((scene.random.roll() / 2) & 3);
    player.follow(scene, WAYS[way])
}
fn is_told(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[TOLD] != 0
}
fn is_not_told(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    !is_told(player, scene)
}
fn at_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, scene.view.x + if player.looks_right { 0 } else { 0x180 });
    Ok(false)
}
fn at_far_edge(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    put_column(player, scene.view.x + if player.looks_right { -0x40 } else { 0x1C0 });
    Ok(false)
}
/// An animation for each style and each of its colors.
fn show_by_style(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    let style = match player.character.style {
        Style::X => 0,
        Style::A => 2,
        Style::V => 4,
    };
    player.follow_one(scene, ShowUsual(0x38 + style + u8::from(player.has_kick_colors)))
}
fn has_turned_enough(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.animation.is_over() && has_counted(player, scene)
}
/// He falls somewhere near his place.
fn fall_near(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    const PLACES: [i16; 16] = [
        -0x48, -0x38, -0x28, -0x18, -8, 8, 0x18, 0x28, 0x38, 0x48, -0x48, -0x28, -8, 0x18, 0x38,
        0x48,
    ];
    let more = PLACES[usize::from((scene.random.roll() / 2) & 0xF)];
    player.x += i32::from(more) << 16;
    let is_behind = if player.looks_right { more > 0 } else { more < 0 };
    player.follow_one(scene, ShowUsual(0x41 + u8::from(is_behind)))
}
fn roll_back(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.motion.x = (player.goes_to - player.x) >> 4;
    player.motion.more_x = 0;
    Ok(false)
}
fn has_passed_other(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    let left = scene.other.column().wrapping_sub(player.column());
    (left ^ if player.looks_right { 0 } else { -1 }) < 0
}

fn leave_ring(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    player.doing.more[TOLD] = 1;
    Ok(false)
}
const MIKA_COMES: Script = &[
    &[Next, brings!(effects::ring), Wait(0x12), Call(at::<-0x60, 0x1E0>), Raise(0x26), Step],
    &[When(HasWaited, &[Next])],
    &[
        Also(Marked, &[ClearMark, Call(leave_ring)]),
        When(
            Over,
            &[
                Next,
                Fly,
                Raise(0x30),
                Speed([0x8000, 4 << 16, 0, -0x6000]),
                Dash(0x16),
                ShowUsual(0x13),
            ],
        ),
        Step,
    ],
    &[When(Falls, &[READY, Land]), Step],
];

// ---- Cody, who meets Guy.

const CODY_COMES: Script = &[
    &[When(Is(faces_alone::<GUY>), CODY_MEETS), Next, All(ENDS)],
    ENDS,
    CODY_MEETS,
    &[Call(light_marks), Call(hurry_loop), When(Over, &[Next, ShowUsual(2)]), Step],
    &[When(Is(has_come_to::<0x10, 0x160>), &[Next, ShowUsual(0x40)]), Step],
    &[Call(light_marks), When(Over, &[Next, Call(forget_marks), ShowUsual(2)]), Step],
    &[When(Is(has_come_to::<0x40, 0x100>), &[Next, ShowUsual(0x40)]), Step],
    &[Call(light_marks), Step, When(HasPositiveMark, &[Next, ShowUsual(0x41)])],
    &[Step, Also(HasPositiveMark, &[ClearMark, Turn]), When(Over, &[Next, Turn, ShowUsual(0xA)])],
    &[When(Over, &[Next, ShowUsual(2)]), Step],
    &[When(Is(has_come_to::<0x60, 0xC0>), &[READY, Call(go_back_whole)]), Step],
];
const CODY_MEETS: &[Do] = &[
    Part(6),
    Call(remember),
    Call(at::<-0x30, 0x1B0>),
    SpeedAcross([2 << 16, 0]),
    Call(expect_marks),
    brings!(effects::armour_of_cody),
    Call(show_fourth::<0x1F>),
];
fn show_fourth<const INDEX: u8>(
    player: &mut Player,
    scene: &mut Scene<'_>,
) -> Result<bool, DataError> {
    player.show_from(scene.program, crate::alpha::character::List::Fourth, INDEX)?;
    Ok(false)
}
/// The frames that are for ever are seen for a step.
fn hurry_loop(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    if player.animation.steps > 0x7F {
        player.animation.steps = 1;
    }
    Ok(false)
}

// ---- Karin, who comes with her butler or from the sky.

const KARIN_COMES: Script = &[
    &[When(Is(is_followed), KARIN_IS_BROUGHT), When(Is(is_odd), KARIN_LAUGHS), All(KARIN_JUMPS)],
    KARIN_IS_BROUGHT,
    &[When(
        Is(is_told),
        &[
            Next,
            Call(appear),
            Call(at::<0x24, 0x15C>),
            LowerTo(0x58),
            Speed([0x1_8000, 3 << 16, 0, -0x4445]),
            Fly,
            Step,
        ],
    )],
    &[When(Touches, &[Next, Land, ShowUsual(0x41)]), Step],
    &[When(Is(is_told_all), &[Next, ShowUsual(0x42)]), Step],
    ENDS,
    KARIN_LAUGHS,
    &[Also(Marked, &[ClearMark, When(Is(has_counted), &[Next, Show(0x29)])]), Step],
    ENDS,
    KARIN_JUMPS,
    &[When(
        TimeIsOut,
        &[
            Next,
            Call(appear),
            Call(at::<-0x18, 0x198>),
            LowerTo(0x58),
            Speed([3 << 16, 3 << 16, 0, -0x4445]),
            Fly,
        ],
    )],
    &[When(Touches, &[Next, Land, ShowUsual(0x11)]), Step],
    ENDS,
];
const KARIN_IS_BROUGHT: &[Do] = &[brings!(effects::carrier), Part(4), Call(hide), ShowUsual(0x40)];
const KARIN_LAUGHS: &[Do] = &[Part(0xE), LowerTo(0), Call(count::<6>), ShowUsual(COMES)];
const KARIN_JUMPS: &[Do] =
    &[Part(0x14), brings!(effects::servants), Call(hide), Wait(0x80), ShowUsual(0x13)];
/// The rest of the time she comes alone.
fn is_followed(player: &mut Player, scene: &mut Scene<'_>) -> bool {
    player.is_alone()
        && !scene.other.is_alone()
        && matches!(scene.other.character.index, SAKURA | GUY)
}
fn is_told_all(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.doing.more[TOLD] < 0
}

/// *Vega* has the mask above him when he starts.
const VEGA_COMES: Script = &[&[Also(Is(is_first_step), &[brings!(effects::mask)]), All(ENDS)]];
fn is_first_step(player: &mut Player, _: &mut Scene<'_>) -> bool {
    core::mem::replace(&mut player.doing.more[TOLD], 1) == 0
}
const SODOM_COMES: Script =
    &[&[Also(Marked, &[ClearMark, brings!(effects::cape_of_sodom)]), All(ENDS)]];

/// *Juni* and *Juli*. When both are there, *Juli* falls from above and *Juni* appears behind her.
const PARTNERS_COME: Script = &[
    &[
        When(Is(comes_with_partner), &[Next, Call(hide), ShowUsual(TOGETHER), Call(come_together)]),
        Part(6),
        ShowUsual(COMES),
    ],
    &[When(Is(has_talked), &[Next, Call(appear), Call(shine_together)])],
    &[
        When(Is(is_juli), &[When(TimeIsOut, &[When(Falls, &[Next, LandQuietly])])]),
        When(Is(partner_has_landed), &[Next, Call(come_behind_partner)]),
    ],
    ENDS,
];
/// How they come together.
const TOGETHER: u8 = 0x33;
fn comes_with_partner(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.partner.is_some()
}
fn is_juli(player: &mut Player, _: &mut Scene<'_>) -> bool {
    const JULI: u8 = 31;
    player.character.index == JULI
}
fn has_talked(player: &mut Player, _: &mut Scene<'_>) -> bool {
    !player.will_talk
}
fn come_together(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if is_juli(player, scene) {
        const UP: i32 = 0xE0 << 16;
        player.hold.count = 0x18;
        player.y = (super::FLOOR + UP) | (player.y & 0xFFFF);
        (player.motion.x, player.motion.y) = (0, -0x2_0000);
        (player.motion.more_x, player.motion.more_y) = (0, -0x6000);
    }
    Ok(false)
}
fn shine_together(player: &mut Player, scene: &mut Scene<'_>) -> Result<bool, DataError> {
    if is_juli(player, scene) {
        player.glow.kind = 0x4E;
        for number in (0..8).rev() {
            let part = effects::falls_with(player, number);
            player.made.push(part);
        }
    } else {
        player.glow.kind = 0xC;
    }
    Ok(false)
}
fn partner_has_landed(player: &mut Player, _: &mut Scene<'_>) -> bool {
    player.partner.as_ref().is_some_and(|one| one.animation.frame.mark == 2)
}
fn come_behind_partner(player: &mut Player, _: &mut Scene<'_>) -> Result<bool, DataError> {
    const BEHIND: i32 = 0x20 << 16;
    let Some(partner) = &player.partner else { return Ok(false) };
    let away = if player.looks_right { BEHIND } else { -BEHIND };
    player.x = partner.x & !0xFFFF | player.x & 0xFFFF;
    player.x += away;
    player.y = partner.y & !0xFFFF | player.y & 0xFFFF;
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    /// The parts that a list goes to.
    fn parts(list: &[Do]) -> Vec<u8> {
        list.iter()
            .flat_map(|one| match one {
                Part(part) => vec![*part],
                When(_, list) | Also(_, list) | All(list) => parts(list),
                _ => Vec::new(),
            })
            .collect()
    }

    #[test]
    fn everyone_has_the_parts_that_they_go_to() {
        for who in 0..32 {
            let script = script(who);
            assert!(!script.is_empty(), "{who}");
            for part in script.iter().flat_map(|list| parts(list)) {
                assert!(part % 2 == 0 && usize::from(part / 2) < script.len(), "{who}: {part:#x}");
            }
        }
    }
}
