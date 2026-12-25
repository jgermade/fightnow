//! Holding the other one, to throw them.
//!
//! Each character has a program for this. They all have the same pieces, so here they are lists of [things to do](Do), which
//! are in [`scripts`].

mod scripts;

use super::{
    Action, Animation, Edge, End, FLOOR, Hurt, Player, Random, View,
    hits::{LARGEST_COMBO, Strike},
    player::Asked,
};
use crate::{
    DataError,
    alpha::character::{Frame, List, Motion, Style, byte, long, word},
    rom::Memory,
};
use scripts::script;

/// Where the held one is seen, for each frame of the other one.
const PLACES: u32 = 0xD_D212;

/// From where they hold.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum From {
    /// Standing.
    Floor,
    /// Crouched.
    Low,
    /// In the air.
    Air,
}

/// What two players that are together do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Link {
    #[default]
    None,
    Holds,
    IsHeld,
}

/// What somebody needs to remember while they hold.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Hold {
    pub(super) link: Link,
    /// Steps left of something, or how many times they have hurt the other one (`$3A`).
    pub(super) count: u8,
    /// The view does not follow them (`$263`).
    pub(super) is_left_out: bool,
    /// How long the other one still has to resist (`$AE`).
    left: i16,
    /// They have already hurt them.
    has_hurt: bool,
    /// They do another thing.
    is_other: bool,
    /// Steps left of the orb of *Rose* until it hits again.
    orb: u8,
    /// Times that the orb has shaken who is held.
    shakes: u8,
    /// How much *Guy* has done with the stick (`$1C0`), and for how long it counts.
    secret: [u8; 2],
}

/// How the two of them are placed after a step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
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
enum Do {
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
    /// A light that is seen, which takes random numbers.
    Spark,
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
    NotInAir,
    Move,
    /// The same, only to the side.
    GoAcross,
    /// They are on the floor.
    Land,
    /// Also without a fraction of their column.
    LandWhole,
    /// Keeps the fraction of the row.
    LandAsIs,
    /// Only the row, with its fraction, or this much over it and without it.
    Lower,
    LowerTo(i16),
    Raise(i16),
    /// They do what they want again.
    Stand,
    Crouch,
    StandOrCrouch,
    LandReady,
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
}

/// When to do it.
#[derive(Debug, Clone, Copy)]
enum If {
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
    /// About the stride of it.
    NoStride,
    NegativeStride,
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
}

/// What is needed for all of it.
struct Scene<'a> {
    program: &'a Memory,
    asked: Asked<'a>,
    other: &'a mut Player,
    random: &'a mut Random,
    place: Place,
}

impl Player {
    /// Whether they press what they have to, so as to hold the other one (`0x2B24A`). It is two buttons and a side.
    pub(super) fn asks_to_hold(&self, asked: Asked<'_>) -> Option<Action> {
        /// How high they have to be.
        const HIGH: i16 = 0x20;
        // Who can do it, one bit each.
        const KICK: u32 = 0xED4B_E9EF;
        const LOW: [u32; 2] = [0x0501_0000, 0x0001_0000];
        const AIR: [u32; 2] = [0xF761_9FFB, 0xFE4A_602C];
        if self.is_beaten() || asked.threat.other.is_beaten() || asked.forward == asked.back {
            return None;
        }
        let is_kick = match asked.buttons.0 & 0x77 {
            3 | 5 | 6 | 7 => false,
            0x30 | 0x50 | 0x60 | 0x70 => true,
            _ => return None,
        };
        let has = |who: u32| who >> self.character.index & 1 != 0;
        let (from, can) = if self.is_in_air {
            let is_high = self.row() - (FLOOR >> 16) as i16 >= HIGH;
            (From::Air, is_high && has(AIR[usize::from(is_kick)]))
        } else if asked.down {
            (From::Low, has(LOW[usize::from(is_kick)]))
        } else {
            (From::Floor, !is_kick || has(KICK))
        };
        can.then_some(Action::Throw { is_kick, from, part: 0 })
    }

    pub(super) fn start_hold(&mut self, action: Action) {
        self.action = action;
        self.looks_right = self.wants_right;
    }

    /// Goes on for a step (`0x29C20`).
    pub(super) fn go_on_holding_other(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        other: &mut Self,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let Action::Throw { is_kick, from, part } = self.action else { return Ok(()) };
        let (parts, place) = script(self.character.index, from, is_kick);
        let Some(list) = parts.get(usize::from(part / 2)) else { return Ok(()) };
        let mut scene = Scene { program, asked, other, random, place };
        self.follow(&mut scene, list)?;
        let place = scene.place;
        self.place(program, other, place)
    }

    /// Does all of a list. Says whether nothing else has to be done.
    fn follow(&mut self, scene: &mut Scene<'_>, list: &[Do]) -> Result<bool, DataError> {
        for one in list {
            if self.follow_one(scene, *one)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn follow_one(&mut self, scene: &mut Scene<'_>, one: Do) -> Result<bool, DataError> {
        let program = scene.program;
        match one {
            Do::Step => self.animation.step(program)?,
            Do::Show(index) => self.show_from(program, List::Third, index)?,
            Do::ShowUsual(index) => self.show(program, index)?,
            Do::StepOther => scene.other.animation.step(program)?,
            Do::ShowOther(index) => scene.other.show_from(program, List::Own, index)?,
            Do::Part(to) => self.set_part(|_| to),
            Do::Next => self.set_part(|part| part + 2),
            Do::Gain(points) => self.gain(points),
            Do::Grab(index, then) | Do::GrabInAir(index, then) => {
                let in_air = matches!(one, Do::GrabInAir(..));
                if self.grab(scene, index, in_air)? {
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
                self.press(program)?;
                scene.other.resist(&mut self.hold.left);
            }
            Do::Throw(index) => self.throw(scene, index)?,
            Do::ThrowBy(index, free) => {
                self.throw(scene, if scene.other.harm.has_fallen { index } else { free })?;
            }
            Do::Spark => scene.random.skip(2),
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
            Do::NotInAir => self.is_in_air = false,
            Do::GoAcross => self.x = self.x.wrapping_add(self.motion.x),
            Do::Move => self.move_freely(),
            Do::Land | Do::LandWhole | Do::LandAsIs => {
                self.y = FLOOR | if matches!(one, Do::LandAsIs) { self.y & 0xFFFF } else { 0 };
                self.is_in_air = false;
                self.goes_through = false;
                if matches!(one, Do::LandWhole) {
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
            Do::LandReady => self.land_from_hold(program, scene.asked)?,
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
        }
        Ok(false)
    }

    fn is_so(&mut self, scene: &mut Scene<'_>, when: If) -> Result<bool, DataError> {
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
            If::NoStride => self.animation.frame.stride == 0,
            If::NegativeStride => self.animation.frame.stride < 0,
            If::Flies => !self.fall(),
            If::Falls => self.fall(),
            If::Stays | If::Sinks => {
                self.move_freely();
                if matches!(when, If::Sinks) {
                    self.row() < FLOOR_ROW
                } else {
                    self.row() > FLOOR_ROW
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
            If::Forward => scene.asked.forward && !scene.asked.back,
            If::NotForward => !scene.asked.forward || scene.asked.back,
            If::HasFallen => scene.other.harm.has_fallen,
            If::IsFree => !scene.other.harm.has_fallen,
            If::IsBeaten => scene.other.is_beaten(),
            If::IsAlive => !scene.other.is_beaten(),
            If::OtherIsHigh => scene.other.row() > FLOOR_ROW,
            If::WasWeak => self.last_strength == 0,
            If::WasStrong => self.last_strength != 0,
            If::NoTime => self.hold.left == 0,
        })
    }

    fn set_part(&mut self, change: impl FnOnce(u8) -> u8) {
        if let Action::Throw { part, .. } = &mut self.action {
            *part = change(*part);
        }
    }

    fn ahead(&self, speed: i32) -> i32 {
        if self.looks_right { speed } else { -speed }
    }

    /// The frames do not matter here.
    fn move_freely(&mut self) {
        self.x = self.x.wrapping_add(self.motion.x);
        self.motion.x = self.motion.x.wrapping_add(self.motion.more_x);
        self.move_straight();
    }

    fn move_straight(&mut self) {
        self.y = self.y.wrapping_add(self.motion.y);
        self.motion.y = self.motion.y.wrapping_add(self.motion.more_y);
    }

    /// Holds the other one, if they are near and nothing saves them (`0x2E3FE` and `0x2E636`).
    fn grab(&mut self, scene: &mut Scene<'_>, index: u8, in_air: bool) -> Result<bool, DataError> {
        const ASKS: u8 = 4;
        /// Those of the style X are easier to hold, but only for who looks right. For who looks left, all are harder.
        const EASIER: u16 = 4;
        const HARDER: u16 = 2;
        let (program, other) = (scene.program, &mut *scene.other);
        if other.is_in_air != in_air
            || other.harm.is_thrown && !in_air
            || other.harm.safe_from_holds != 0
            || other.harm.safe != 0
            || other.hold.link != Link::None
            || other.boxes(program)?.weak == [None; 3]
        {
            return Ok(false);
        }
        let can = match other.action {
            Action::Hurt(Hurt::Roll(_)) => false,
            Action::Hurt(_) => in_air || other.guard.broken != 0 || other.harm.end == End::Dizzy,
            _ => true,
        };
        if !can || in_air && (other.harm.is_out || other.stun.is_dizzy) {
            return Ok(false);
        }
        let Some(mut body) = other.boxes(program)?.push else {
            return Ok(false);
        };
        if !self.looks_right {
            body.width = body.width.saturating_sub(HARDER);
        } else if other.character.style == Style::X {
            body.width += EASIER;
            body.height += EASIER;
        }
        let strike = self.character.strike_at(program, index)?;
        if self.reach(&strike.area, other, &body).is_none() {
            return Ok(false);
        }
        other.action = Action::Held { is_ready: false };
        other.hold = Hold { link: Link::IsHeld, count: ASKS, is_left_out: true, ..Hold::default() };
        other.harm.has_fallen = true;
        other.is_attacking = false;
        self.is_attacking = false;
        self.hold = Hold { link: Link::Holds, ..Hold::default() };
        Ok(true)
    }

    /// Goes on for a step, held by the other one (`0x29C48`).
    pub(super) fn be_held(&mut self, asked: Asked<'_>, is_ready: bool) {
        /// For how many steps they can ask to get free.
        const ASKS: u8 = 8;
        if !is_ready {
            self.action = Action::Held { is_ready: true };
            self.harm.is_out = false;
            self.harm.safe = 0;
            self.hold.count = ASKS;
        }
        if self.is_beaten() || self.hold.count == 0 {
            return;
        }
        self.hold.count -= 1;
        if asked.forward != asked.back
            && matches!(asked.buttons.0 & 0x77, 3 | 5 | 6 | 7 | 0x30 | 0x50 | 0x60 | 0x70)
        {
            self.harm.has_fallen = false;
        }
    }

    /// Takes health from the other one, who is still held (`0x2E970`). There is no defense for it.
    fn hurt_held(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<(), DataError> {
        let other = &mut *scene.other;
        let strike = self.character.strike_at(scene.program, index)?;
        other.combo = (other.combo + 1).min(LARGEST_COMBO);
        scene.random.skip(2);
        if other.is_beaten() || self.is_beaten() {
            return Ok(());
        }
        let damage = strike.damage_before_defense(scene.program, self, scene.random)?;
        other.lose(strike, damage.into());
        if other.is_beaten() {
            other.harm.has_fallen = true;
        }
        Ok(())
    }

    /// Lets the other one go, as if a blow had hit them (`0x2E7F2`).
    fn throw(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<(), DataError> {
        const GUARD_WAIT: u8 = 0x5A;
        let (program, other) = (scene.program, &mut *scene.other);
        let strike = self.character.strike_at(program, index)?;
        other.action = Action::Hurt(Hurt::Start);
        strike.throw(self, other, scene.asked.view.x);
        other.harm.was_held = true;
        if !other.is_beaten() && !self.is_beaten() {
            let mut damage = strike.damage_before_defense(program, self, scene.random)?;
            if other.hold.link == Link::IsHeld && !other.harm.has_fallen {
                damage /= 2;
            }
            let damage = strike.after_defense(program, self, other, scene.random, damage)?;
            other.lose(strike, damage);
            if other.is_beaten() {
                strike.finish(other, false);
            }
        }
        if !other.is_beaten() {
            other.stun.take(strike, other.harm.is_counter);
        }
        other.guard.wait = GUARD_WAIT;
        other.harm.cannot_recover = true;
        other.harm.cannot_roll = true;
        other.harm.has_fallen |= other.is_beaten();
        self.hold.link = Link::None;
        other.hold = Hold::default();
        Ok(())
    }

    /// Hurts the other one each time that the frame has a mark. Says whether it goes on.
    fn squeeze(
        &mut self,
        scene: &mut Scene<'_>,
        first: u8,
        next: u8,
        lost: Option<&[Do]>,
    ) -> Result<bool, DataError> {
        if self.animation.frame.mark != 0 {
            self.animation.frame.mark = 0;
            self.hurt_held(scene, if self.hold.has_hurt { next } else { first })?;
            self.hold.has_hurt = true;
            if scene.other.is_beaten() {
                return match lost {
                    None => Ok(false),
                    Some(lost) => self.follow(scene, lost).map(|_| true),
                };
            }
        }
        self.press(scene.program)?;
        if !self.hold.has_hurt
            || scene.other.harm.has_fallen && !scene.other.resist(&mut self.hold.left)
        {
            self.animation.step(scene.program)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn squeeze_weakly(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<bool, DataError> {
        if self.animation.frame.mark != 0 {
            self.animation.frame.mark = 0;
            self.hurt_held(scene, index)?;
            if scene.other.is_beaten() {
                return Ok(false);
            }
        }
        if !scene.other.harm.has_fallen {
            return Ok(false);
        }
        self.press(scene.program)?;
        if scene.other.resist(&mut self.hold.left) {
            return Ok(false);
        }
        self.animation.step(scene.program)?;
        Ok(true)
    }

    fn squeeze_fast(
        &mut self,
        scene: &mut Scene<'_>,
        first: u8,
        next: u8,
        lost: &[Do],
    ) -> Result<bool, DataError> {
        self.press(scene.program)?;
        self.animation.step(scene.program)?;
        if self.animation.frame.mark != 0 {
            self.animation.frame.mark = 0;
            self.is_in_air = true;
            self.hurt_held(scene, if self.hold.has_hurt { next } else { first })?;
            self.hold.has_hurt = true;
            if scene.other.is_beaten() {
                self.follow(scene, lost)?;
                return Ok(true);
            }
        }
        Ok(!self.hold.has_hurt
            || scene.other.harm.has_fallen && !scene.other.resist(&mut self.hold.left))
    }

    /// What they have just pressed: whether there are buttons, and directions.
    fn has_pressed(&self) -> [bool; 2] {
        [self.pressed >> 8 != 0, self.pressed & 0xF != 0]
    }

    /// The animation goes faster with the buttons and with the stick (`0x2EA06`).
    fn press(&mut self, program: &Memory) -> Result<(), DataError> {
        for _ in self.has_pressed().into_iter().filter(|&is| is) {
            self.animation.step(program)?;
        }
        Ok(())
    }

    /// The same for the held one, who takes steps from what is left. Says whether they are free (`0x2EA7A`).
    fn resist(&self, left: &mut i16) -> bool {
        let [buttons, stick] = self.has_pressed();
        *left -= 1 + 3 * i16::from(stick) + i16::from(buttons);
        if *left < 0 {
            *left = 0;
            return true;
        }
        false
    }

    /// The orb hits again and again, and shakes who is held.
    fn hurt_with_orb(
        &mut self,
        scene: &mut Scene<'_>,
        blow: u8,
        is_down: bool,
    ) -> Result<bool, DataError> {
        const EVERY: u8 = 0xF;
        self.hold.orb += 1;
        if self.hold.orb == EVERY {
            self.hold.orb = 0;
            self.hurt_held(scene, blow)?;
            self.hold.has_hurt = true;
            if scene.other.is_beaten() {
                return Ok(false);
            }
        }
        self.press(scene.program)?;
        if self.hold.has_hurt
            && (!scene.other.harm.has_fallen || scene.other.resist(&mut self.hold.left))
        {
            return Ok(false);
        }
        scene.other.y += if is_down { -1 << 16 } else { 1 << 16 };
        self.hold.shakes = self.hold.shakes.wrapping_add(1);
        self.animation.step(scene.program)?;
        Ok(true)
    }

    /// Forward, up and back, and then a button that is not weak (`0x42CDC`).
    fn finds_secret(&mut self, asked: Asked<'_>) -> bool {
        const TIME: u8 = 4;
        const FORWARD: u16 = 2;
        const UP: u16 = 8;
        const BACK: u16 = 1;
        let stick = self.inputs[0] & 0xFF;
        let [done, left] = self.hold.secret;
        let goes_on = match done {
            0 => stick == FORWARD,
            1 => stick == UP,
            2 => stick == BACK,
            _ if asked.buttons.0 & 6 != 0 => return true,
            _ => false,
        };
        self.hold.secret = if goes_on {
            [done + 1, TIME]
        } else if done == 0 {
            [0, left]
        } else if left == 0 {
            [0, left.wrapping_sub(1)]
        } else {
            [done, left - 1]
        };
        false
    }

    /// Puts the two of them together, as the frame of who holds says (`0x2F9BE`, `0x2FA36`, `0x2FAAE` and `0x2FB96`).
    fn place(&mut self, program: &Memory, other: &mut Self, place: Place) -> Result<(), DataError> {
        if self.hold.link != Link::Holds || place == Place::Nothing {
            return Ok(());
        }
        let frame = &self.animation.frame;
        let is_moved = match place {
            Place::ByStride => frame.stride != 0,
            Place::ByMark => frame.mark == 1,
            place => place == Place::Holder,
        };
        const NUMBER: u32 = 0x10;
        let list = long(program, PLACES + 4 * u32::from(self.character.index))?;
        let start = word(program, list + 2 * u32::from(other.character.index))?;
        let number = byte(program, frame.address + NUMBER)?;
        let at = list + u32::from(start) + 8 * u32::from(number);
        let [across, up] = [word(program, at)? as i16, word(program, at + 2)? as i16];
        let across = i32::from(if self.looks_right { -across } else { across }) << 16;
        let up = i32::from(up) << 16;
        if is_moved {
            self.x = other.x & !0xFFFF | self.x & 0xFFFF;
            self.y = other.y & !0xFFFF | self.y & 0xFFFF;
            self.x -= across;
            self.y -= up;
        } else if place != Place::Still {
            other.x = ((self.x & !0xFFFF) + across) | other.x & 0xFFFF;
            other.y = ((self.y & !0xFFFF) + up) | other.y & 0xFFFF;
        }
        let turns = byte(program, at + 5)?;
        other.looks_right = self.looks_right ^ (turns & 1 != 0);
        other.is_upside_down = turns & 2 != 0;
        if place != Place::SameFrame {
            let list = other.character.list(program, List::Own)?;
            let first = word(program, list)?;
            let frame = word(program, at + 6)?;
            let address = list + u32::from(first) + u32::from(frame);
            other.animation = Animation::new(Frame::read(program, address)?);
        }
        Ok(())
    }

    /// Who is held stops the other one at the edges of the view (`0x2AE4C`).
    pub(super) fn keep_both_inside(&mut self, other: &mut Self, view: i16) {
        let (left, right) =
            if other.column() >= self.column() { (&*self, &*other) } else { (&*other, &*self) };
        let before = left.column().wrapping_sub(left.half_width).wrapping_sub(view);
        let after = right.column().wrapping_add(right.half_width).wrapping_sub(view) - View::WIDTH;
        let (edge, out) = if before < 0 {
            (Edge::Left, before)
        } else if after >= 0 {
            (Edge::Right, after)
        } else {
            other.edge = None;
            return;
        };
        self.x -= i32::from(out) << 16;
        other.x -= i32::from(out) << 16;
        other.edge = Some(edge);
    }

    /// Takes health from them.
    pub(super) fn lose(&mut self, strike: Strike, damage: i16) {
        self.health -= if self.harm.is_counter { damage + damage / 8 } else { damage };
        if strike.cannot_win() {
            self.health = self.health.max(0);
        }
        if self.health < 0 {
            self.health = -1;
        }
    }
}
