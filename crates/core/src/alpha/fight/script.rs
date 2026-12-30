//! What somebody does step by step, as lists of [things to do](Do): how they hold others, and their special moves.

use super::{
    Action, Animation, FLOOR, Player, Random, View, effects,
    hold::{Hold, Reach},
    player::{Asked, SAFE_FROM_HOLDS},
    shot::{Cast, Shots},
};
use crate::{
    DataError,
    alpha::{
        character::{Frame, List, Motion, Style, Way, long},
        secret::Secret,
        sound::common,
    },
    rom::Memory,
};

/// All that is done in one of the parts of a move.
pub(super) type Part = &'static [Do];
/// A move, by the number of the part.
pub(super) type Script = &'static [Part];

/// How the two of them are placed after a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    /// The held one goes to where the other one is.
    Held,
    /// The same, but they are seen as they were.
    SameFrame,
    /// Who holds goes to where the held one is.
    Holder,
    /// Neither moves.
    Still,
    /// Who holds goes to the other one if the frame says it with its stride, or with its mark.
    ByStride,
    ByMark,
    /// Nothing changes.
    Nothing,
}

/// A thing to do. Those that are numbers are of an animation, or of a blow in the list of the character.
#[derive(Debug, Clone, Copy)]
pub(super) enum Do {
    /// Goes on with the animation.
    Step,
    /// Starts one that is only for this, or one of the usual ones.
    Show(u8),
    ShowUsual(u8),
    /// The other one goes on with theirs, or starts another one.
    StepOther,
    ShowOther(u8),
    /// Goes to another part, or to the next one.
    Part(u8),
    Next,
    Gain(u8),
    /// If they can hold the other one, does this and nothing else.
    Grab(u8, &'static [Do]),
    GrabInAir(u8, &'static [Do]),
    /// The same as the first one, if they are where it says. It also says whether nothing else has to be done.
    GrabAs(Reach, u8, &'static [Do]),
    /// If it is so, does this and nothing else.
    When(If, &'static [Do]),
    /// The same, but it goes on after it.
    Also(If, &'static [Do]),
    /// Looks to where the stick is, or to the other side.
    Toward,
    Away,
    /// The same, but to the left without the stick.
    AwayOrLeft,
    /// And these to the right.
    TowardOrRight,
    TurnRight,
    TurnUnlessBack,
    Turn,
    /// Looks at the other one.
    Face,
    /// Looks to where they move, or from where they come.
    FaceAlong,
    FaceAgainst,
    /// Hurts the other one, who is still held.
    Hurt(u8),
    /// The same together with another one, which is the one that is counted.
    HurtMore(u8),
    /// The same, with the mark of the frame.
    HurtByMark(u8),
    /// Hurts them many times, one for each mark, until they get free or lose. The first one can be another blow.
    Squeeze(u8, u8),
    /// The same, but it ends if they had already asked to get free.
    SqueezeWeakly(u8),
    /// The same as the first one, but it does this when they lose.
    SqueezeOr(u8, u8, &'static [Do]),
    /// How *Sakura* does it.
    SqueezeFast(u8, u8, &'static [Do]),
    /// Each one presses buttons.
    Struggle,
    /// The view follows the other one too.
    LookAtBoth,
    /// Throws them, with another blow if they did not ask to get free.
    Throw(u8),
    ThrowBy(u8, u8),
    /// The light of one of their attacks.
    Light(u8),
    /// Dust, of a kind and so far ahead.
    Dust(u8, i16),
    /// They shine, as when something special starts.
    Shine,
    /// The colors that they have from now on, as in [`glow`](super::glow).
    Glow(u8),
    /// The same, with the stride of the frame.
    GlowByStride,
    /// And those of the other one.
    GlowOther(u8),
    /// The whole picture shakes, for so many steps.
    Shake(u8),
    /// The same, and longer for each strength: one of three, two steps more for each one, or eight.
    Shakes([u8; 3]),
    ShakeByLevel(u8),
    ShakeByStrength(u8),
    /// What is seen when they fall on the other one.
    Slam,
    /// Something that is only seen once, with its number and how far ahead and up.
    Puff(u8, [i16; 2]),
    /// A sound.
    Say(u16),
    /// One of the sounds of their own list.
    Voice(u8),
    /// Smoke, so far ahead.
    Smoke(i16),
    /// Moves forward and up from now on, with this speed and how it changes, in columns with 16 bits of fraction.
    Speed([i32; 4]),
    /// Only the first two, and it does not change forward.
    Jump([i32; 2]),
    SpeedAcross([i32; 2]),
    /// How fast they go up.
    Rise(i32),
    /// The speed to the side does not change any more.
    Steady,
    StopAcross,
    /// They do not go up or down any more, or only up.
    StopUp,
    StopRise,
    /// They do not go back.
    StopBack,
    Halve,
    /// What pulls them down.
    Pull(i32),
    /// They leave the floor.
    Fly,
    /// It is as if they jumped that way (`$3C`).
    Goes(Way),
    NotInAir,
    /// They are not crouched.
    NotLow,
    /// They go up or down this much.
    Sink(i32),
    Move,
    /// The same, only to the side.
    GoAcross,
    /// They are on the floor.
    Land,
    /// Only its sound.
    SayLand,
    /// Also without a fraction of their column.
    LandWhole,
    /// Keeps the fraction of the row.
    LandAsIs,
    /// The same, without any sound.
    LandQuietly,
    LandQuietlyWhole,
    LandQuietlyAsIs,
    /// Only the row, with its fraction, or this much over it and without it.
    Lower,
    LowerTo(i16),
    Raise(i16),
    /// They do what they want again.
    Stand,
    Crouch,
    StandOrCrouch,
    LandReady,
    /// They come down as from a jump.
    LandAsUsual,
    JumpIfAlive,
    /// For how many steps they wait.
    Wait(u8),
    /// For how long the other one can resist.
    Resist(i16),
    /// The animation changes in the next step, or its mark does not count any more.
    Hurry,
    ClearMark,
    ClearStride,
    /// They do another thing after this.
    Other,
    /// How they are placed, when it is not as usual, and to do it right now.
    Put(Place),
    PutNow,
    /// The other one turns, or loses the fraction of the column, or does not fall as somebody who was held.
    TurnOther,
    WholeOther,
    /// The other one does not push them until they are on the floor again.
    GoThrough,
    Forget,
    /// The orb of *Rose*.
    Orb,
    OrbInAir,
    /// *Guy* does this if they ask for it with the stick.
    Secret(&'static [Do]),
    /// How *Zangief* leaves the floor.
    Leap,
    /// Nothing can stop this with another move, or it can again (`$CE`).
    Bind,
    Unbind,
    /// The strength is added to these.
    GainBy(u8),
    ShowBy(u8),
    /// The same, with two or three for each strength.
    ShowByLevel(u8),
    ShowByThree(u8),
    GrabWith(Reach, u8, &'static [Do]),
    HurtWith(u8),
    ThrowWith(u8),
    /// Speeds from a table of the program, for each strength: forward and up, or only forward.
    LaunchBy(u32),
    GoBy(u32),
    /// Forward, and how much it changes.
    SlideBy(u32),
    /// The same with four numbers: forward, up, and how much each one changes. Or both of each way together.
    LaunchAllBy(u32),
    LaunchPairsBy(u32),
    /// How much their speed forward changes, or from a table.
    Slow(i32),
    SlowBy(u32),
    /// Adds speed to what they had in the air, less if they jumped back. The table also has how fast they fall.
    SpinInAir(u32),
    /// How many times something is left to do, with the strength or without it.
    Times(u8),
    TimesBy(u8),
    /// The same, with twice the strength.
    TimesByLevel(u8),
    /// They do not attack any more, or do it again.
    StopAttack,
    Attack,
    /// They are crouched.
    Low,
    /// A step less to wait.
    Tick,
    /// Lets the other one go, lying on the floor.
    Drop(u8),
    /// Something that only one move does. It says whether nothing else has to be done.
    Call(fn(&mut Player, &mut Scene<'_>) -> Result<bool, DataError>),
    /// Another list.
    All(&'static [Do]),
    /// Goes up or down, first of all, or after its speed changes.
    MoveStraight,
    PullFirst,
    /// Their row has no fraction any more.
    WholeRow,
    /// They appear these columns ahead, or as many as the stride of the frame.
    Dash(i16),
    DashByStride,
    /// Goes up as fast as a table says for the strength.
    RiseBy(u32),
    /// How long nobody can hold them.
    SafeFromHolds(u8),
    /// Nobody can hold the other one for some steps.
    SaveOther,
    /// With style V active, any button stops this with a blow.
    AllowBlows,
    /// Throws a projectile.
    Cast(&'static Cast),
    /// Who presses back guards.
    Threaten,
    /// The computer has to guard it crouched.
    ThreatenLow,
    /// Takes what a super combo needs from the meter.
    Spend,
    /// Nothing else moves, or everything does again.
    Freeze,
    /// The same, without the sound and the lights of a super combo.
    FreezeQuietly,
    /// Only that sound and those lights, for those that have them later.
    Flash,
    Unfreeze,
    /// Hides the stage behind a color (`0xB69A`), and the other one, and also this one (`0xB652`).
    Cover(u16),
    /// The next picture is all white.
    White,
    CoverAll(u16),
    /// Everything is seen again (`0xB674`).
    Uncover,
    /// For how many steps nothing can hit them, for each strength.
    Safe([u8; 3]),
    /// For how many steps the other one stops.
    StopOther([u8; 3]),
    /// What their blow takes, or how much more others take from them.
    #[allow(dead_code, reason = "for the characters that are left")]
    Damage(u8),
    Weaken(u8),
    /// They have provoked the other one.
    Taunt,
}

/// When to do it.
#[derive(Debug, Clone, Copy)]
pub(super) enum If {
    /// The animation goes on, or has ended.
    Playing,
    Over,
    /// About the mark of the frame.
    NoMark,
    Marked,
    NotMark(u8),
    Mark(u8),
    /// The top bit of it.
    LowMark,
    HighMark,
    /// Something of the mark or of the stride.
    HasSomething,
    /// About the stride of it.
    NoStride,
    NegativeStride,
    /// Has something from 1 to 0x7F.
    HasPositiveMark,
    /// Falls, and has not come to the floor, or has.
    Flies,
    Falls,
    /// Moves and comes to the floor. The next one does not look at whether they are going up.
    Lands,
    Touches,
    /// The other way round.
    Stays,
    /// It goes through the floor.
    Sinks,
    /// The other way round.
    Floats,
    /// The same, only up and down.
    LandsStraight,
    TouchesStraight,
    /// Falls and is this near of the floor.
    IsNear(i16),
    /// The same, but only once and without moving.
    ComesNear(i16),
    Rises,
    /// Steps left, after taking one.
    Waits,
    HasWaited,
    /// See [`Do::Other`].
    IsOther,
    /// They hold the stick forward, or not.
    Forward,
    NotForward,
    /// The other one cannot get free, or has.
    HasFallen,
    IsFree,
    /// The other one has lost, or not.
    IsBeaten,
    IsAlive,
    OtherIsHigh,
    /// The last blow of this one was weak, or not.
    WasWeak,
    WasStrong,
    /// There is no time left to resist.
    NoTime,
    /// The frame has a stride, or some flag.
    HasStride,
    HasFlags,
    /// Goes only to the side and slows down, and has stopped.
    HasSlowed,
    /// The same as [`If::HasWaited`], unless there was nothing to wait for.
    WaitEnds,
    /// With the animation, when there is one more time: whether it was not needed, or was the last one.
    HasRunOut,
    IsLast,
    /// There are more times left after this one.
    IsLeft,
    /// They go up, and not to the sides.
    RisesStraight,
    /// Style V was active when this started.
    IsFreely,
    IsOnFloor,
    /// They came forward, with the stick.
    GoesForward,
    /// Something that only one move looks at.
    Is(fn(&mut Player, &mut Scene<'_>) -> bool),
    IsFreezing,
    /// How they are going, without moving them.
    Falling,
    HasFallenDown,
    GoesBack,
    IsUp,
    IsStyle(Style),
    /// They did it with this strength: 0, 2 or 4.
    IsStrength(u8),
    /// They jumped forward.
    JumpedForward,
    /// After taking a step, there were none left. The next one does not take any.
    TimeIsOut,
    IsWaiting,
    /// This was the last time, whatever the animation does.
    IsLastTime,
}

/// What is needed for all of it.
pub(super) struct Scene<'a> {
    pub(super) shots: &'a mut Shots,
    pub(super) program: &'a Memory,
    pub(super) asked: Asked<'a>,
    pub(super) other: &'a mut Player,
    pub(super) random: &'a mut Random,
    pub(super) place: Place,
    pub(super) view: View,
}

impl Player {
    /// Does all of a list. Says whether nothing else has to be done.
    pub(super) fn follow(&mut self, scene: &mut Scene<'_>, list: &[Do]) -> Result<bool, DataError> {
        for one in list {
            if self.follow_one(scene, *one)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    pub(super) fn follow_one(&mut self, scene: &mut Scene<'_>, one: Do) -> Result<bool, DataError> {
        let program = scene.program;
        match one {
            Do::Step => {
                self.say_frame(program)?;
                self.animation.step(program)?;
                self.say_frame(program)?;
            }
            Do::Show(index) => self.show_from(program, List::Third, index)?,
            Do::ShowUsual(index) => self.show(program, index)?,
            Do::StepOther => scene.other.animation.step(program)?,
            Do::ShowOther(index) => scene.other.show_from(program, List::Own, index)?,
            Do::Part(to) => self.set_part(|_| to),
            Do::Next => self.set_part(|part| part + 2),
            // With her doubles she does not get anything for her moves, but who presses back guards.
            Do::Gain(_) if self.doubles != 0 => {
                if matches!(self.action, Action::Special { .. }) {
                    self.doing.is_threat = true;
                }
            }
            Do::Gain(points) => {
                self.credit += 1;
                self.gain(points);
            }
            Do::Grab(index, then) | Do::GrabInAir(index, then) => {
                let in_air = matches!(one, Do::GrabInAir(..));
                return self.follow_one(
                    scene,
                    Do::GrabAs(if in_air { Reach::Air } else { Reach::Floor }, index, then),
                );
            }
            Do::GrabWith(reach, index, then) => {
                return self
                    .follow_one(scene, Do::GrabAs(reach, index + self.last_strength / 2, then));
            }
            Do::HurtWith(index) => self.hurt_held(scene, index + self.last_strength / 2)?,
            Do::ThrowWith(index) => self.throw(scene, index + self.last_strength / 2)?,
            Do::GrabAs(reach, index, then) => {
                if self.grab(scene, index, reach)? {
                    self.follow(scene, then)?;
                    return Ok(true);
                }
            }
            Do::When(when, then) => {
                if self.is_so(scene, when)? {
                    self.follow(scene, then)?;
                    return Ok(true);
                }
            }
            Do::Also(when, then) => {
                if self.is_so(scene, when)? && self.follow(scene, then)? {
                    return Ok(true);
                }
            }
            Do::Toward
            | Do::Away
            | Do::AwayOrLeft
            | Do::TowardOrRight
            | Do::TurnRight
            | Do::TurnUnlessBack
                if self.is_alone =>
            {
                self.looks_right = self.throws_alone_to_right(one, scene.view);
            }
            Do::Toward | Do::Away if scene.asked.forward == scene.asked.back => {}
            Do::Toward => self.looks_right = scene.asked.stick.right,
            Do::Away => self.looks_right = scene.asked.stick.left,
            Do::AwayOrLeft => self.looks_right = scene.asked.stick.left,
            Do::TowardOrRight => self.looks_right = !scene.asked.stick.left,
            Do::TurnRight => self.looks_right |= scene.asked.stick.right,
            Do::TurnUnlessBack => self.looks_right ^= !scene.asked.back,
            Do::Turn => self.looks_right ^= true,
            Do::Face => self.looks_right = self.wants_right,
            Do::FaceAlong | Do::FaceAgainst => {
                let speed = self.motion.x >> 16;
                if speed != 0 {
                    self.looks_right = (speed > 0) == matches!(one, Do::FaceAlong);
                }
            }
            Do::Hurt(index) => self.hurt_held(scene, index)?,
            Do::HurtMore(index) => self.hurt_held_more(scene, index)?,
            Do::HurtByMark(first) => {
                self.hurt_held(scene, first.wrapping_add(self.animation.frame.mark))?;
            }
            Do::Squeeze(first, next) => return self.squeeze(scene, first, next, None),
            Do::SqueezeWeakly(index) => return self.squeeze_weakly(scene, index),
            Do::SqueezeOr(first, next, lost) => {
                return self.squeeze(scene, first, next, Some(lost));
            }
            Do::SqueezeFast(first, next, lost) => {
                return self.squeeze_fast(scene, first, next, lost);
            }
            Do::Struggle => {
                self.press(program, scene.random)?;
                scene.other.resist(program, scene.random, &mut self.hold.left)?;
            }
            Do::Throw(index) => self.throw(scene, index)?,
            Do::ThrowBy(index, free) => {
                self.throw(scene, if scene.other.harm.has_fallen { index } else { free })?;
            }
            Do::Dust(show, ahead) => self.raise_dust(program, show, ahead, scene.random)?,
            Do::Shine => self.shine(program)?,
            Do::Shake(steps) => self.shakes = steps,
            Do::Shakes(steps) => self.shakes = steps[usize::from(self.last_strength / 2)],
            Do::ShakeByLevel(steps) => self.shakes = steps + self.last_strength,
            Do::ShakeByStrength(steps) => self.shakes = steps + 4 * self.last_strength,
            Do::Glow(kind) => self.glow.kind = kind,
            Do::GlowByStride => self.glow.kind = self.animation.frame.stride as u8,
            Do::GlowOther(kind) => scene.other.glow.kind = kind,
            Do::Slam => self.made.extend(effects::slam(self, scene.other)),
            Do::Puff(show, at) => self.made.push(effects::puff_at(self, show, at)),
            Do::Say(sound) => self.say(sound),
            Do::Voice(number) => self.say_voice(program, number)?,
            Do::Smoke(ahead) => {
                const SMOKE: u8 = 0xF;
                self.made.push(effects::loose(program, self, SMOKE, 2, ahead, scene.random)?);
            }
            Do::Light(number) => {
                self.made.push(effects::light(program, self, scene.other, number, scene.random)?);
            }
            Do::Speed([x, y, more_x, more_y]) => {
                self.motion = Motion { x: self.ahead(x), y, more_x: self.ahead(more_x), more_y };
            }
            Do::Jump([x, y]) => {
                self.motion = Motion { x: self.ahead(x), y, more_x: 0, ..self.motion };
            }
            Do::SpeedAcross([x, more_x]) => {
                [self.motion.x, self.motion.more_x] = [self.ahead(x), self.ahead(more_x)];
            }
            Do::Steady => self.motion.more_x = 0,
            Do::Rise(speed) => self.motion.y = speed,
            Do::StopAcross => [self.motion.x, self.motion.more_x] = [0; 2],
            Do::StopUp => self.motion.y = 0,
            Do::StopRise => self.motion.y = self.motion.y.min(0),
            Do::StopBack => {
                if (self.motion.x >= 0) != self.looks_right {
                    [self.motion.x, self.motion.more_x] = [0; 2];
                }
            }
            Do::Halve => {
                let Motion { x, y, more_x, more_y } = &mut self.motion;
                for speed in [x, y, more_x, more_y] {
                    *speed >>= 1;
                }
            }
            Do::Pull(speed) => self.motion.more_y = speed,
            Do::LookAtBoth => scene.other.hold.is_left_out = false,
            Do::Fly => self.is_in_air = true,
            Do::Goes(way) => self.way = way,
            Do::NotInAir => [self.is_in_air, self.harm.is_thrown] = [false; 2],
            Do::GoAcross => self.x = self.x.wrapping_add(self.motion.x),
            Do::Move => self.move_freely(),
            Do::SayLand => self.say_on_floor(common::LAND),
            Do::Land
            | Do::LandWhole
            | Do::LandAsIs
            | Do::LandQuietly
            | Do::LandQuietlyWhole
            | Do::LandQuietlyAsIs => {
                self.y = FLOOR
                    | if matches!(one, Do::LandAsIs | Do::LandQuietlyAsIs) {
                        self.y & 0xFFFF
                    } else {
                        0
                    };
                self.is_in_air = false;
                self.goes_through = false;
                if matches!(one, Do::Land | Do::LandWhole | Do::LandAsIs) {
                    self.say_on_floor(common::LAND);
                }
                if matches!(one, Do::LandWhole | Do::LandQuietlyWhole) {
                    self.x &= !0xFFFF;
                }
            }
            Do::Lower => self.y = FLOOR | self.y & 0xFFFF,
            Do::LowerTo(rows) => self.y = FLOOR + (i32::from(rows) << 16),
            Do::Raise(rows) => self.y += i32::from(rows) << 16,
            Do::Stand => {
                self.goes_through = false;
                self.start_standing(program)?;
            }
            Do::Crouch => self.start_crouch(program)?,
            Do::StandOrCrouch if self.is_low => self.start_crouch(program)?,
            Do::StandOrCrouch => self.start_standing(program)?,
            Do::LandReady => self.land_facing(program, scene.asked)?,
            Do::LandAsUsual => self.start_landing(program)?,
            Do::JumpIfAlive => {
                if !scene.other.is_beaten() && scene.asked.up {
                    self.start_jump(program, scene.asked)?;
                }
            }
            Do::Wait(steps) => self.hold.count = steps,
            Do::Resist(steps) => {
                self.hold = Hold { left: steps, link: self.hold.link, ..Hold::default() };
            }
            Do::Hurry => self.animation.steps = 1,
            Do::ClearMark => self.animation.frame.mark = 0,
            Do::ClearStride => self.animation.frame.stride = 0,
            Do::Other => self.hold.is_other = true,
            Do::Put(place) => scene.place = place,
            Do::PutNow => self.place(program, scene.other, scene.place)?,
            Do::TurnOther => scene.other.looks_right ^= true,
            Do::WholeOther => scene.other.x &= !0xFFFF,
            Do::Forget => scene.other.harm.was_held = false,
            Do::Orb => {
                let is_down = self.hold.shakes & 1 == 0;
                return self.hurt_with_orb(scene, 0x36, is_down);
            }
            Do::OrbInAir => {
                let is_down = scene.asked.view.pictures & 1 != 0;
                return self.hurt_with_orb(scene, 0x41, is_down);
            }
            Do::GoThrough => self.goes_through = true,
            Do::Secret(then) => {
                if self.finds_secret(scene.asked) {
                    self.follow(scene, then)?;
                    return Ok(true);
                }
            }
            Do::Leap => {
                const SPEED: i32 = 0x2_8000;
                let stick = scene.asked;
                // It only goes to one of the sides.
                let goes = if self.looks_right { stick.forward } else { stick.back };
                self.motion = Motion {
                    x: self.ahead(if goes { -SPEED } else { 0 }),
                    y: 2 << 16,
                    more_x: 0,
                    more_y: -0x4000,
                };
            }
            Do::Bind => self.doing.is_bound = true,
            Do::Unbind => self.doing.is_bound = false,
            Do::GainBy(points) => {
                self.credit += 1;
                self.gain(points + self.last_strength / 2);
            }
            Do::ShowBy(index) => {
                self.show_from(program, List::Third, index + self.last_strength / 2)?;
            }
            Do::ShowByLevel(index) => {
                self.show_from(program, List::Third, index + self.last_strength)?;
            }
            Do::ShowByThree(index) => {
                self.show_from(program, List::Third, index + self.last_strength / 2 * 3)?;
            }
            Do::LaunchBy(table) => {
                let at = Memory::encrypted(table) + 4 * u32::from(self.last_strength);
                self.motion.x = self.ahead(long(program, at)? as i32);
                self.motion.y = long(program, at + 4)? as i32;
            }
            Do::SlideBy(table) => {
                let at = Memory::encrypted(table) + 4 * u32::from(self.last_strength);
                self.motion.x = self.ahead(long(program, at)? as i32);
                self.motion.more_x = self.ahead(long(program, at + 4)? as i32);
            }
            Do::GoBy(table) => {
                let at = Memory::encrypted(table) + 2 * u32::from(self.last_strength);
                self.motion.x = self.ahead(long(program, at)? as i32);
            }
            Do::LaunchAllBy(table) | Do::LaunchPairsBy(table) => {
                let at = Memory::encrypted(table) + 8 * u32::from(self.last_strength);
                let read = |index: u32| long(program, at + 4 * index).map(|speed| speed as i32);
                let [x, mut y, mut more_x, more_y] = [read(0)?, read(1)?, read(2)?, read(3)?];
                if matches!(one, Do::LaunchPairsBy(_)) {
                    [y, more_x] = [more_x, y];
                }
                self.motion = Motion { x: self.ahead(x), y, more_x: self.ahead(more_x), more_y };
            }
            Do::Slow(speed) => self.motion.more_x = self.ahead(speed),
            Do::SlowBy(table) => {
                let at = Memory::encrypted(table) + 2 * u32::from(self.last_strength);
                self.motion.more_x = self.ahead(long(program, at)? as i32);
            }
            Do::SpinInAir(table) => {
                let at = Memory::encrypted(table) + 4 * u32::from(self.last_strength);
                let more = long(program, at)? as i32;
                self.motion.more_y = long(program, at + 4)? as i32;
                if self.way == Way::Back {
                    self.motion.x >>= 1;
                }
                self.motion.x += match self.motion.x {
                    0 => self.ahead(more),
                    1.. => more,
                    _ => -more,
                };
            }
            Do::Times(times) => self.doing.times = times,
            Do::TimesBy(times) => self.doing.times = times + self.last_strength / 2,
            Do::TimesByLevel(times) => self.doing.times = times + self.last_strength,
            Do::NotLow => self.is_low = false,
            Do::Sink(speed) => self.y += speed,
            Do::StopOther(steps) => {
                scene.other.stop = if self.is(Secret::Classic) {
                    0
                } else {
                    steps[usize::from(self.last_strength / 2)]
                };
            }
            Do::StopAttack => self.is_attacking = false,
            Do::Attack => self.is_attacking = true,
            Do::Low => self.is_low = true,
            Do::Tick => self.hold.count = self.hold.count.wrapping_sub(1),
            Do::Drop(index) => self.drop_other(scene, index)?,
            Do::Call(does) => return does(self, scene),
            Do::All(list) => return self.follow(scene, list),
            Do::MoveStraight => self.move_straight(),
            Do::PullFirst => {
                self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
                self.y = self.y.wrapping_add(self.motion.y);
            }
            Do::WholeRow => self.y &= !0xFFFF,
            Do::Dash(columns) => self.dash(columns),
            Do::DashByStride => self.dash(i16::from(self.animation.frame.stride as u8)),
            Do::RiseBy(table) => {
                let at = Memory::encrypted(table) + 2 * u32::from(self.last_strength);
                self.motion.y = long(program, at)? as i32;
            }
            Do::SafeFromHolds(steps) => self.harm.safe_from_holds = steps,
            Do::SaveOther => scene.other.harm.safe_from_holds = SAFE_FROM_HOLDS,
            Do::AllowBlows => {
                if self.doing.is_free
                    && !self.doing.is_bound
                    && !scene.other.is_beaten()
                    && self.pressed >> 8 & 0x77 != 0
                {
                    // What comes after this goes on with the blow.
                    self.start_blow_now(program, scene.asked)?;
                }
            }
            Do::Cast(cast) => scene.shots.add(self, cast),
            Do::ThreatenLow => self.doing.is_low_blow = true,
            Do::Threaten => {
                self.credit += 2 + self.last_strength;
                self.doing.is_threat = true;
                self.leave_trail();
            }
            Do::Spend => {
                self.meter = self.meter.saturating_sub(0x30 * (self.last_strength / 2 + 1));
            }
            Do::Freeze => return self.follow(scene, &[Do::FreezeQuietly, Do::Flash]),
            Do::Flash => {
                self.say_freeze();
                self.flash(program)?;
            }
            Do::FreezeQuietly => self.doing.is_freezing = true,
            Do::Unfreeze => self.doing.is_freezing = false,
            Do::White => self.whitens = true,
            Do::Cover(color) => {
                self.covers = Some(color);
                scene.other.is_unseen = true;
            }
            Do::CoverAll(color) => {
                self.covers = Some(color);
                [self.is_unseen, scene.other.is_unseen] = [true; 2];
            }
            Do::Uncover => {
                self.covers = None;
                [self.is_unseen, scene.other.is_unseen] = [false; 2];
            }
            Do::Safe(steps) => self.harm.safe = steps[usize::from(self.last_strength / 2)],
            Do::Damage(damage) => self.doing.damage = damage,
            Do::Weaken(how) => self.doing.weakness = how,
            Do::Taunt => {
                if !self.doing.is_free {
                    self.taunts = self.taunts.saturating_sub(1);
                }
            }
        }
        Ok(false)
    }

    pub(super) fn is_so(&mut self, scene: &mut Scene<'_>, when: If) -> Result<bool, DataError> {
        const HIGH: u8 = 0x80;
        const FLOOR_ROW: i16 = (FLOOR >> 16) as i16;
        let mark = self.animation.frame.mark;
        Ok(match when {
            If::Playing => !self.animation.is_over(),
            If::Over => self.animation.is_over(),
            If::NoMark => mark == 0,
            If::Marked => mark != 0,
            If::NotMark(number) => mark != number,
            If::Mark(number) => mark == number,
            If::LowMark => mark & HIGH == 0,
            If::HighMark => mark & HIGH != 0,
            If::HasSomething => mark != 0 || self.animation.frame.stride != 0,
            If::NoStride => self.animation.frame.stride == 0,
            If::NegativeStride => self.animation.frame.stride < 0,
            If::HasPositiveMark => mark != 0 && mark & HIGH == 0,
            If::Flies => !self.fall(),
            If::Falls => self.fall(),
            If::Stays | If::Sinks | If::Floats => {
                self.move_freely();
                match when {
                    If::Sinks => self.row() < FLOOR_ROW,
                    If::Floats => self.row() >= FLOOR_ROW,
                    _ => self.row() > FLOOR_ROW,
                }
            }
            If::Lands => {
                self.move_freely();
                self.motion.y < 0 && self.row() <= FLOOR_ROW
            }
            If::Touches => {
                self.move_freely();
                self.row() <= FLOOR_ROW
            }
            If::LandsStraight => {
                self.move_straight();
                self.motion.y < 0 && self.row() <= FLOOR_ROW
            }
            If::TouchesStraight => {
                self.move_straight();
                self.row() <= FLOOR_ROW
            }
            If::IsNear(rows) => {
                self.move_freely();
                self.motion.y < 0 && self.row() <= FLOOR_ROW + rows
            }
            If::ComesNear(rows) => {
                let is_first = !self.has_come_near
                    && self.motion.y >> 16 < 0
                    && self.row() <= FLOOR_ROW + rows;
                self.has_come_near |= is_first;
                is_first
            }
            If::Rises => self.motion.y >= 0,
            If::Waits => {
                self.hold.count = self.hold.count.wrapping_sub(1);
                self.hold.count != 0
            }
            If::HasWaited => {
                self.hold.count = self.hold.count.wrapping_sub(1);
                self.hold.count == 0
            }
            If::IsOther => self.hold.is_other,
            If::Forward if self.is_alone => self.is_past_middle(scene.view),
            If::NotForward if self.is_alone => !self.is_past_middle(scene.view),
            If::Forward => scene.asked.forward && !scene.asked.back,
            If::NotForward => !scene.asked.forward || scene.asked.back,
            If::HasFallen => scene.other.harm.has_fallen,
            If::IsFree => !scene.other.harm.has_fallen,
            If::IsBeaten => scene.other.is_beaten(),
            If::IsAlive => !scene.other.is_beaten(),
            If::OtherIsHigh => scene.other.row() > FLOOR_ROW,
            If::IsStrength(strength) => self.last_strength == strength,
            If::WasWeak => self.last_strength == 0,
            If::WasStrong => self.last_strength != 0,
            If::NoTime => self.hold.left == 0,
            If::HasStride => self.animation.frame.stride != 0,
            If::HasFlags => self.animation.frame.flags != 0,
            If::HasSlowed => {
                self.x = self.x.wrapping_add(self.motion.x);
                self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
                self.motion.x != 0 && (self.motion.x > 0) != self.looks_right
            }
            If::WaitEnds => {
                self.hold.count != 0 && {
                    self.hold.count -= 1;
                    self.hold.count == 0
                }
            }
            If::TimeIsOut => {
                self.hold.count = self.hold.count.wrapping_sub(1);
                self.hold.count > 0x7F
            }
            If::IsWaiting => self.hold.count != 0,
            If::JumpedForward => self.way == Way::Forward,
            If::IsLastTime => {
                self.doing.times = self.doing.times.wrapping_sub(1);
                self.doing.times == 0
            }
            If::IsLeft => {
                self.doing.times = self.doing.times.wrapping_sub(1);
                self.doing.times != 0
            }
            If::HasRunOut | If::IsLast if !self.animation.is_over() => false,
            If::HasRunOut | If::IsLast => {
                self.doing.times = self.doing.times.wrapping_sub(1);
                self.doing.times == if matches!(when, If::IsLast) { 0 } else { 0xFF }
            }
            If::RisesStraight => {
                self.move_straight();
                self.motion.y >= 0
            }
            If::IsFreely => self.doing.is_free,
            If::IsOnFloor => !self.is_in_air,
            If::Is(is) => is(self, scene),
            If::Falling => self.motion.y < 0,
            If::HasFallenDown => self.motion.y < 0 && self.row() <= FLOOR_ROW,
            If::GoesBack => self.motion.x != 0 && (self.motion.x > 0) != self.looks_right,
            If::IsUp => self.row() > FLOOR_ROW,
            If::IsFreezing => self.doing.is_freezing,
            If::IsStyle(style) => self.character.style == style,
            If::GoesForward => self.inputs[0] & 2 != 0,
        })
    }

    pub(super) fn set_part(&mut self, change: impl FnOnce(u8) -> u8) {
        if let Action::Throw { part, .. } | Action::Special { part, .. } | Action::Intro { part } =
            &mut self.action
        {
            *part = change(*part);
        }
    }

    pub(super) fn dash(&mut self, columns: i16) {
        self.x = self.x.wrapping_add(self.ahead(i32::from(columns) << 16));
    }

    pub(super) fn ahead(&self, speed: i32) -> i32 {
        if self.looks_right { speed } else { -speed }
    }

    /// The frames do not matter here.
    /// Changes to another frame of the same animation, this far in the program.
    pub(super) fn show_frame_at(&mut self, program: &Memory, more: u32) -> Result<bool, DataError> {
        self.animation = Animation::new(Frame::read(program, self.animation.frame.address + more)?);
        Ok(true)
    }

    pub(super) fn move_freely(&mut self) {
        self.x = self.x.wrapping_add(self.motion.x);
        self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
        self.move_straight();
    }

    pub(super) fn move_straight(&mut self) {
        self.y = self.y.wrapping_add(self.motion.y);
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
    }
}
