//! What happens to somebody who has been hit: they stop, slide, fall, and get up.

use super::glow::glows;
use super::{
    FLOOR, Player, Random,
    effects::{self, DUST, LOW_DUST},
    hits::{GUARDED, Stun},
    motion::{Eye, P632},
    player::{Action, Asked, Doing, Jump, SAFE_FROM_HOLDS},
    special::weakest,
};
use crate::{
    DataError,
    alpha::{
        character::{List, Motion, Style, Way, byte, word},
        secret::Secret,
        signs::Call,
        sound::{common, voices},
    },
    rom::Memory,
};

/// How far they slide in each step, for each strength and kind of blow (`0x2B5AE`). The second list is for who was stopped
/// while they were hitting.
const SLIDES: u32 = 0x2_D0CC;
const SLIDE_LISTS: [u32; 2] = [0x2_D102, 0x2_D402];
/// How they are thrown (`0x2AECA`): two tables of places for the speeds.
const THROWS: u32 = 0x2_C39C;
const THROW_PLACES: u32 = 0x2_C4DC;
const THROW_SPEEDS: u32 = 0x2_C57C;
/// The animation of each reaction, in the second list.
const REACTIONS: u32 = 0x2_D5B2;
const FALLS: u32 = Memory::encrypted(0x2_8D2A);
/// For how long somebody can be dizzy.
const DIZZY: u32 = Memory::encrypted(0x2_9864);
/// How fast the guard of each character comes back (`0x29092`).
const GUARD_KIND: u32 = 0xD_F972;
const GUARD_SPEED: u32 = Memory::encrypted(0x2_906E);
const GUARD_SPEED_RECENT: u32 = Memory::encrypted(0x2_9072);
const GUARD_SPEED_LUCK: u32 = Memory::encrypted(0x2_90D6);
/// What happens to it when it breaks (`0x28F78`).
const BREAK_KIND: u32 = 0xD_F952;
const BREAK_TIME: u32 = Memory::encrypted(0x2_8F62);
const BREAK_TIME_LAST: u32 = Memory::encrypted(0x2_8F68);
const BREAK_TIME_LUCK: u32 = Memory::encrypted(0x2_904E);

/// Those who do not roll as fast as the others.
const SODOM: u8 = 6;
const BIRDIE: u8 = 8;
const ZANGIEF: u8 = 16;
const BALROG: u8 = 21;

/// The animations of the second list that are used here.
mod animations {
    /// This one is of the first list.
    pub const ROLL: u8 = 0x1E;
    /// With 1 more for who was hitting when they were hit, in some of the reactions.
    pub const DIE_IN_AIR: u8 = 6;
    pub const GUARD: u8 = 0xC;
    pub const GUARD_LOW: u8 = 0xF;
    pub const GUARD_IN_AIR: u8 = 0x12;
    pub const LAND: u8 = 0x14;
    pub const BOUNCE: u8 = 0x15;
    pub const LIE: u8 = 0x16;
    pub const RECOVER_IN_AIR: u8 = 0x18;
    pub const GET_UP: u8 = 0x19;
    pub const DIZZY: u8 = 0x1A;
    pub const DEAD: u8 = 0x1B;
    pub const AFTER_WALL: u8 = 0x1F;
    pub const BROKEN: u8 = 0x2B;
    pub const BROKEN_LOW: u8 = 0x2C;
    pub const BROKEN_IN_AIR: u8 = 0x2D;
}

/// The parts of being hit (`$6` and `$7`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hurt {
    /// It starts in the next step.
    Start,
    /// Still, as the one who hits.
    Stop,
    /// Still, after guarding.
    StopGuarding,
    /// What comes then, and its part.
    End(End, u8),
    /// They can do things again in the next step.
    Recover,
    /// They have lost.
    Dead,
    /// Falling to roll on the floor, and its other parts.
    Roll(Roll),
}

/// The parts of rolling on the floor to get up in another place (`0x2A518`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Roll {
    /// Still in the air.
    Falling = 0,
    /// On the floor.
    Start = 4,
    /// Going forward.
    Going = 2,
}

/// How it ends (`$54`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum End {
    /// Sliding back.
    #[default]
    Slide = 0,
    /// The same, after guarding.
    Guarding = 2,
    /// Down to the floor, after guarding in the air.
    GuardingInAir = 4,
    /// Thrown up, and standing when they come down.
    Thrown = 6,
    /// Thrown up, and lying then.
    Down = 8,
    /// Against the edge.
    Wall = 0xA,
    /// They cannot do anything for a while.
    Dizzy = 0xC,
    /// Hit while they are lying.
    OnFloor = 0xE,
}

/// The last blow, for the one who took it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Harm {
    /// Which part of the body, and how strongly (`$55`), or [`GUARDED`].
    pub reaction: u8,
    /// How far they slide (`$57`), and for how many steps they have (`$268`).
    pub(super) push: u8,
    pub(super) slid: u16,
    /// How they are thrown (`$29F`), which also depends on how they were (`$25F`).
    pub(super) throw: u8,
    pub(super) case: u8,
    /// `$66`.
    pub(super) to_right: bool,
    /// It stopped a blow of theirs (`$26C`).
    pub is_counter: bool,
    /// The same, until they do what they want again (`$273`).
    was_counter: bool,
    /// They push the other one away while they guard (`$2C3`).
    pushes_away: bool,
    /// What they do when they stop being still.
    pub(super) end: End,
    /// Steps left of something (`$3A`), and on the floor (`$DF`).
    pub(super) timer: u16,
    /// The other one, while they roll (`$3A`, which is then not the same as the timer).
    pub(super) more_roll: u8,
    pub(super) bounces: u8,
    /// There are flames around them, or sparks (`$250` to `$252`).
    pub(super) is_burning: bool,
    /// They fly without control: `$31` is `0xFF`.
    pub is_thrown: bool,
    /// They will come to the floor lying, or have done it (`$2CA`).
    pub(super) has_fallen: bool,
    /// The other one held them (`$23A`), and for how many steps nobody can (`$23F`).
    pub(super) was_held: bool,
    pub(super) safe_from_holds: u8,
    /// They are lying (`$279`).
    pub(super) is_lying: bool,
    /// They cannot recover in the air yet (`$26A`), and they have asked for it (`$27A`).
    pub(super) cannot_recover: bool,
    /// Steps left for the moves that can only be done when they get up (`$256`).
    pub(super) just_up: u8,
    /// They cannot roll when they fall (`$258`).
    pub(super) cannot_roll: bool,
    /// They go away from the other one (`$253`).
    pub(super) rolls_back: bool,
    pub(super) asks_recovery: bool,
    /// They have touched the edge while they flew (`$270`), and recovered there (`$32D`).
    pub(super) wall: u8,
    pub(super) is_from_wall: bool,
    /// They slide in this step (`$23D`), or after an edge (`$AD`).
    pub(super) is_sliding: bool,
    pub(super) is_after_wall: bool,
    /// Somebody with style V active hit them (`$28D`).
    pub(super) is_caught: bool,
    /// It was a projectile (`$239`).
    pub(super) is_by_shot: bool,
    /// Nothing can hit them (`$D6`), or for some steps (`$25D`).
    pub(super) is_out: bool,
    /// Nothing else can hit them once the other one can do things again (`$32A`).
    pub(super) falls_once: bool,
    pub(super) safe: u8,
    /// The edges of the view do not stop them (`$2AF`).
    pub(super) leaves_view: bool,
    /// The view stays where it is (`$26F`).
    pub(super) holds_view: bool,
}

impl Harm {
    /// They fall with this reaction.
    pub(super) fn fall(&mut self, reaction: u8) {
        self.has_fallen = true;
        self.reaction = reaction;
    }
}

/// The part of the guard in which they end to push the other one away.
const PUSHES: u8 = 8;

/// Who has guarded.
fn guard_animation(is_low: bool) -> u8 {
    if is_low { animations::GUARD_LOW } else { animations::GUARD }
}

impl Player {
    /// Nobody holds them any more, and they do what they want again, or are dizzy for a while (`0x2E7A4` and `0x2E7CC`).
    pub(super) fn free_from_hold(&mut self, is_dizzy: bool) {
        const DIZZY: u16 = 0x64;
        self.hold = super::hold::Hold::default();
        self.action = if is_dizzy {
            self.harm.end = End::Dizzy;
            self.harm.timer = DIZZY;
            Action::Hurt(Hurt::End(End::Dizzy, 0))
        } else if self.is_low {
            Action::Crouch
        } else {
            Action::Start
        };
    }

    /// The stars that go around their head (`0x83628`).
    pub(super) fn see_stars(&mut self, random: &mut Random) {
        const RARE: u8 = 0x25;
        const SOUND: u16 = 0x240;
        if self.is_beaten() {
            return;
        }
        let number = random.roll();
        let which = if number == RARE { 2 } else { number & 1 };
        self.made.extend(effects::stars(self, false, which));
        self.say(SOUND);
    }

    /// Whether they go on there.
    pub(super) fn is_seeing_stars(&self) -> bool {
        let is_dizzy = matches!(self.action, Action::Hurt(_)) && self.harm.end == End::Dizzy;
        !self.is_beaten() && (self.is_coming() || self.stun.is_dizzy || is_dizzy)
    }

    /// Whether they have lost.
    pub fn is_beaten(&self) -> bool {
        self.health < 0
    }

    /// Hit while lying, or as somebody who is standing if they were not.
    pub(super) fn fall_on_floor(&mut self, reaction: u8) {
        const LYING: u8 = 0x1E;
        if reaction == LYING && !self.harm.is_lying {
            return self.harm.fall(0xD);
        }
        self.harm.fall(reaction);
        self.is_in_air = false;
        self.harm.is_thrown = false;
        self.y = FLOOR;
    }

    /// Nothing of what happened to them counts any more (`0x2BB5A`).
    pub(super) fn reset(&mut self) {
        self.stop_burning();
        self.trembles = 0;
        self.has_teleported = false;
        self.has_reset = true;
        self.goes_through = false;
        self.jabs = 0;
        self.stops_for[0] = 0;
        let is_threat = self.doing.is_threat && self.faces_shadows;
        self.doing = Doing { is_threat, ..Doing::default() };
        self.dodges = 0;
        self.end_combo();
        if let Some(computer) = &mut self.computer {
            computer.reset();
        }
        self.guard.blows = 0;
        self.guard.recent = 0;
        self.harm = Harm {
            reaction: self.harm.reaction,
            push: self.harm.push,
            slid: self.harm.slid,
            throw: self.harm.throw,
            to_right: self.harm.to_right,
            end: self.harm.end,
            timer: self.harm.timer,
            more_roll: self.harm.more_roll,
            bounces: self.harm.bounces,
            is_lying: self.harm.is_lying,
            safe: self.harm.safe,
            safe_from_holds: self.harm.safe_from_holds,
            just_up: self.harm.just_up,
            rolls_back: self.harm.rolls_back,
            ..Harm::default()
        };
    }

    /// The other one has started again to do what they want, so nothing else can hit this one until they come down after the
    /// edge.
    pub(super) fn escape(&mut self) {
        let harm = &mut self.harm;
        if core::mem::take(&mut harm.falls_once) {
            (harm.is_out, harm.wall) = (true, 0);
        }
        if harm.wall == 0 {
            return;
        }
        if harm.is_from_wall || harm.wall == 3 {
            harm.is_out = true;
            if !harm.is_from_wall {
                harm.wall = 0;
            }
        }
        if harm.wall == 1 {
            harm.wall = 2;
        }
    }

    pub(super) fn show_own(&mut self, program: &Memory, index: u8) -> Result<(), DataError> {
        self.show_from(program, List::Own, index)
    }

    fn end(&mut self, part: u8) {
        self.action = Action::Hurt(Hurt::End(self.harm.end, part));
    }

    /// Goes on for a step (`0x28AFE`).
    pub(super) fn suffer(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        hurt: Hurt,
    ) -> Result<(), DataError> {
        match hurt {
            Hurt::Start => self.start_hurt(program, asked, random),
            Hurt::Stop | Hurt::StopGuarding => {
                self.stop = self.stop.wrapping_sub(1);
                let is_left = (self.stop as i8) >= 0;
                if hurt == Hurt::StopGuarding && (is_left || self.harm.pushes_away) {
                    if !is_left {
                        self.stop = 0;
                        self.harm.pushes_away = false;
                        self.end(PUSHES);
                        return Ok(());
                    }
                    self.push_away(program, asked)?;
                    if self.harm.pushes_away {
                        if self.faces_shadows {
                            self.shake(program, asked, random)?;
                        }
                        return self.animation.step(program);
                    }
                }
                if is_left {
                    if self.faces_shadows {
                        self.shake(program, asked, random)?;
                    }
                    self.tremble();
                    return self.move_while_still(program);
                }
                self.stop = 0;
                self.end(0);
                if hurt == Hurt::Stop && self.harm.reaction == 0x21 {
                    return self.show_reaction(program, 0);
                }
                self.finish_hurt(program, asked, random)
            }
            Hurt::End(..) if self.stop != 0 => {
                self.stop -= 1;
                self.move_while_still(program)
            }
            Hurt::End(..) => self.finish_hurt(program, asked, random),
            Hurt::Recover => self.recover(program, asked, random),
            Hurt::Dead => {
                self.is_done = true;
                self.animation.step(program)
            }
            Hurt::Roll(part) => self.roll(program, asked, part),
        }
    }

    /// *Juli*, and *Dan* with style V, can push the other one away while they guard, with the stick forward and the three punches
    /// (`0x2920C`).
    fn push_away(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        const JULI: u8 = 31;
        const DAN: u8 = 12;
        const FORWARD: u16 = 2;
        const PUNCHES: u16 = 0x700;
        const PUFF: u8 = 0x4F;
        let is_able = match self.character.index {
            JULI => true,
            DAN => self.character.style == Style::V,
            _ => false,
        };
        let input = self.input();
        if !is_able
            || self.guard.broken != 0
            || asked.threat.other.pushed != 0
            || self.computer().is_some()
            || input.held_by_look & FORWARD == 0
            || input.pressed & PUNCHES != PUNCHES
        {
            return Ok(());
        }
        self.harm.pushes_away = true;
        self.pushes = true;
        let (index, up) = match (self.is_in_air, self.is_low) {
            (true, _) => (0x32, 0x43),
            (_, true) => (0x31, 0x2F),
            _ => (0x30, 0x2F),
        };
        self.show(program, index)?;
        self.made.push(effects::puff_at(self, PUFF, [0x3A, up]));
        Ok(())
    }

    /// They are seen at one side of where they are, in one of each two steps.
    fn tremble(&mut self) {
        /// The last steps, in which it is less.
        const LESS: u8 = 8;
        if !self.stop.is_multiple_of(2) {
            let far = if self.stop < LESS { 1 } else { 2 };
            self.trembles = if self.harm.to_right { far } else { -far };
        }
    }

    /// They go to both sides while the blow of somebody with style V active stops them (`0x2B626`).
    fn shake(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        // They can already change how they guard (`0x2B684`).
        if self.harm.end == End::Guarding && self.stop != 0 && self.animation.frame.guard != 0 {
            self.go_on_guarding(program, asked)?;
        }
        if self.harm.timer & 1 != 0 && self.edge.is_none() && !self.is_in_air {
            self.raise_dust(program, DUST, 0, random)?;
        }
        let away = if self.is_beaten() { 2 } else { 1 } << 16;
        let side = self.ahead(3 << 16);
        self.harm.is_sliding = true;
        self.x += if self.harm.to_right { away } else { -away };
        self.x += if self.stop & 1 != 0 { -side } else { side };
        Ok(())
    }

    /// Style V is not active any more, because of the other one. It takes from the meter.
    pub(super) fn lose_shadows(&mut self) {
        const PRICE: u8 = 0x48;
        if self.shadows.take().is_some() {
            self.meter = self.meter.saturating_sub(PRICE);
        }
    }

    /// Some frames go on also then (`0x2A7E2`).
    pub(super) fn move_while_still(&mut self, program: &Memory) -> Result<(), DataError> {
        if self.character.action(program, &self.animation.frame)?[1] == 0 {
            return Ok(());
        }
        self.animation.step(program)
    }

    fn show_reaction(&mut self, program: &Memory, more: u8) -> Result<(), DataError> {
        let index = byte(program, REACTIONS + u32::from(self.harm.reaction))?;
        self.show_own(program, index + more)
    }

    /// `0x28B24`.
    fn start_hurt(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.is_struck = true;
        self.motion = Default::default();
        self.lose_shadows();
        self.is_attacking = false;
        self.doing = Doing {
            is_threat: false,
            weakness: 0,
            damage: 0,
            hits_all: false,
            is_bouncing: false,
            rope: None,
            ..self.doing
        };
        if let Some(computer) = &mut self.computer {
            computer.stop_jump();
        }
        self.harm.is_sliding = false;
        self.harm.slid = 0;
        self.harm.leaves_view = false;
        self.harm.holds_view = false;
        self.goes_through = false;
        self.harm.is_out = false;
        self.harm.safe = 0;
        self.guard.broken = 0;
        self.harm.pushes_away = false;
        if self.harm.is_counter && !self.harm.was_counter {
            self.calls[1] = Some(Call::Counter);
        }
        self.harm.was_counter |= self.harm.is_counter;
        self.can_be_first |= self.harm.reaction != GUARDED;
        self.glow.start_hurt();
        let is_still = match self.harm.reaction {
            GUARDED => return self.start_guarded(program, asked, random),
            0xC => {
                self.harm.end = End::Thrown;
                self.start_flight();
                self.show_reaction(program, 0)?;
                false
            }
            0xF | 0x1C | 0x1D if !self.is_beaten() && !self.harm.has_fallen => {
                self.harm.throw = 0x16;
                self.harm.reaction = 0xC;
                self.harm.end = End::Thrown;
                self.start_flight();
                self.show_reaction(program, 0)?;
                false
            }
            0xD if self.harm.was_held && !self.harm.has_fallen && !self.is_beaten() => {
                self.harm.throw = 0x16;
                self.harm.reaction = 0xC;
                self.harm.end = End::Thrown;
                self.start_flight();
                self.show_reaction(program, 0)?;
                false
            }
            0xD if self.harm.throw < 0x10 => {
                self.harm.end = End::Down;
                self.start_flight();
                let index = byte(program, FALLS + u32::from(self.harm.throw))?;
                self.show_own(program, index)?;
                false
            }
            0x21 => {
                self.harm.end = End::Down;
                self.start_flight();
                self.show_own(program, animations::DIE_IN_AIR)?;
                false
            }
            reaction @ (0xD..=0x12 | 0x15 | 0x18..=0x1D | 0x1F) => {
                self.harm.end = if reaction == 0x19 { End::Wall } else { End::Down };
                match reaction {
                    0x1B => {
                        self.harm.is_out = true;
                        self.stop = 0x30;
                    }
                    0xE => {
                        self.harm.is_out = true;
                        self.harm.cannot_recover = true;
                        self.harm.cannot_roll = true;
                    }
                    0x1A | 0x1F => self.harm.is_out = true,
                    _ => {}
                }
                self.start_flight();
                self.show_reaction(program, 0)?;
                false
            }
            0x1E | 0x20 => {
                self.harm.end = End::OnFloor;
                self.is_in_air = false;
                self.harm.is_thrown = false;
                self.harm.is_lying = true;
                self.show_reaction(program, 0)?;
                false
            }
            0x13 | 0x14 | 0x16 | 0x17 => {
                self.harm.end = End::Slide;
                self.cry(program, random)?;
                self.show_reaction(program, 0)?;
                true
            }
            _ => {
                self.harm.end = End::Slide;
                self.looks_right = self.wants_right;
                self.cry(program, random)?;
                self.show_reaction(program, self.harm.is_counter.into())?;
                if self.harm.reaction == 5 {
                    // One of two things jumps from them.
                    const DROPS: [u8; 2] = [0x10, 0x11];
                    let show = DROPS[usize::from(random.roll() & 1)];
                    /// How far behind and up their head is.
                    const HEADS: u32 = Memory::encrypted(0x2_C186);
                    let place = HEADS + 4 * u32::from(self.character.index);
                    let [behind, up] = [word(program, place)?, word(program, place + 2)?];
                    let mut drop =
                        effects::loose(program, self, show, 0, -(behind as i16), random)?;
                    drop.y += i32::from(up) << 16;
                    self.made.push(drop);
                }
                true
            }
        };
        if let 0x13..=0x18 = self.harm.reaction {
            self.say(common::BURN);
        }
        let cause = match self.harm.reaction {
            0x13..=0x15 => Some(effects::Cause::Fire),
            0x16..=0x18 => Some(effects::Cause::Shock),
            0x1A => Some(effects::Cause::Launch),
            _ => None,
        };
        if let Some(cause) = cause {
            // The same fire goes on, except when they are thrown up again.
            if !self.harm.is_burning || cause == effects::Cause::Launch {
                let flames = effects::flames(self, cause);
                self.made.extend(flames);
            }
            self.harm.is_burning = true;
        }
        match self.harm.reaction {
            0x13..=0x15 => self.glow.kind = glows::BURNS,
            0x16..=0x18 => self.glow.kind = glows::SHOCKED,
            0x1B => self.glow.kind = glows::THROWN_FAR,
            _ => {}
        }
        self.action = Action::Hurt(Hurt::Stop);
        if is_still && self.stop == 0 {
            return self.suffer(program, asked, random, Hurt::Stop);
        }
        Ok(())
    }

    /// The voice is one of two.
    fn cry(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        if self.is_beaten() {
            return self.cry_beaten(program);
        }
        self.say_own(program, voices::HURT + u16::from(random.roll() & 1))
    }

    fn cry_thrown(&mut self, program: &Memory) -> Result<(), DataError> {
        if self.is_beaten() {
            self.cry_beaten(program)
        } else {
            self.say_own(program, voices::THROWN)
        }
    }

    /// Only once in a round (`$32E`).
    fn cry_beaten(&mut self, program: &Memory) -> Result<(), DataError> {
        if core::mem::replace(&mut self.has_cried, true) {
            return Ok(());
        }
        let is_decided = self.ending.is_decided;
        self.say_own(program, if is_decided { voices::BEATEN } else { voices::BEATEN_BEFORE })
    }

    fn start_flight(&mut self) {
        self.is_in_air = true;
        self.harm.is_thrown = true;
        // Who is under the floor, because somebody held them there, stays.
        if (0..FLOOR).contains(&self.y) {
            self.y = FLOOR | self.y & 0xFFFF;
        }
    }

    /// `0x28EAC`.
    fn start_guarded(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.action = Action::Hurt(Hurt::StopGuarding);
        self.looks_right = self.wants_right;
        self.guard.blows += 1;
        let is_broken = self.guard.size < self.guard.used;
        let index = if self.is_in_air {
            self.harm.end = End::GuardingInAir;
            self.harm.is_thrown = true;
            self.harm.safe_from_holds = 0xA;
            animations::GUARD_IN_AIR
        } else {
            self.harm.end = End::Guarding;
            self.harm.timer = 0;
            guard_animation(self.is_low)
        };
        if is_broken {
            self.break_guard(program, asked.threat.other, random)?;
            return self.show_own(program, index);
        }
        // `0x28ED8`.
        const FEW: u8 = 0x10;
        if self.guard.size - self.guard.used <= FEW {
            self.glow.kind = glows::WEAK_GUARD;
            self.made.push(effects::weak_guard(self));
        }
        if !self.is_in_air {
            self.change_guard_speed(program, random)?;
        }
        let index = if self.computer().is_some() && !self.is_in_air {
            self.is_low = asked.threat.other.is_met_low();
            guard_animation(self.is_low)
        } else {
            index
        };
        self.show_own(program, index)?;
        if (self.is_in_air || self.is_alone()) && self.stop == 0 {
            return self.suffer(program, asked, random, Hurt::StopGuarding);
        }
        Ok(())
    }

    /// `0x29092`.
    fn change_guard_speed(
        &mut self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const MUCH: u8 = 0x20;
        const LIMIT: i8 = 8;
        const FASTEST: i8 = 0xF;
        let signed = |address| byte(program, address).map(|one| one as i8);
        let kind = byte(program, GUARD_KIND + u32::from(self.character.index))?;
        let recent = match self.guard.recent {
            MUCH.. => -LIMIT,
            recent => signed(GUARD_SPEED_RECENT + u32::from(recent))?,
        };
        let more = signed(GUARD_SPEED + u32::from(kind))?
            + recent
            + random.pick(program, GUARD_SPEED_LUCK)?;
        let speed = self.guard.speed as i8 + more.clamp(-LIMIT, LIMIT);
        self.guard.speed = speed.clamp(0, FASTEST) as u8;
        Ok(())
    }

    /// It has taken too much (`0x28F78`).
    fn break_guard(
        &mut self,
        program: &Memory,
        other: &Self,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const STRONG: u8 = 0x10;
        const SMALLEST: u8 = 0x10;
        self.guard_before = self.guard.size;
        let guard = &mut self.guard;
        guard.used = 0;
        guard.wait = 0;
        self.stun = Stun { amount: 0, wait: 0, ..self.stun };
        guard.breaks += 1;
        let kind = byte(program, BREAK_KIND + u32::from(self.character.index))?;
        let last = match guard.last {
            STRONG.. => 8,
            last => byte(program, BREAK_TIME_LAST + u32::from(last))?,
        };
        let time = byte(program, BREAK_TIME + u32::from(kind))? + last;
        // Less if it has broken more times than that of the other one.
        let less = match guard.breaks as i8 - other.guard.breaks as i8 {
            ..=0 => 0,
            1 | 2 => 1,
            _ => 4,
        };
        let time =
            time.wrapping_sub(less).wrapping_add_signed(random.pick(program, BREAK_TIME_LUCK)?);
        let (smaller, broken) = match time {
            0x80.. | 8..0x80 => (0x14, 0x54),
            7 => (0x10, 0x4E),
            4..7 => (0xC, 0x48),
            3 => (8, 0x42),
            _ => (4, 0x3C),
        };
        guard.broken = broken;
        guard.size = guard.size.saturating_sub(smaller).max(SMALLEST);
        Ok(())
    }

    /// `0x29284`.
    fn finish_hurt(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let Action::Hurt(Hurt::End(end, part)) = self.action else { return Ok(()) };
        match end {
            End::Slide => self.slide_back(program, random, part),
            End::Guarding => self.slide_guarding(program, asked, random, part),
            End::GuardingInAir => self.come_down_guarding(program, random, part),
            End::Thrown => self.fly(program, asked, random, part),
            End::Down => self.go_to_floor(program, asked, random, part),
            End::Wall if part != 0 => self.leave_wall(program, part),
            End::Wall => self.go_to_floor(program, asked, random, part),
            End::Dizzy => self.be_dizzy(program, asked, random),
            End::OnFloor => self.lie(program, part, random),
        }
    }

    /// Slides for a step, and says whether there is nothing left (`0x2B5AE`).
    fn slide(
        &mut self,
        program: &Memory,
        random: &mut Random,
        is_guard: bool,
    ) -> Result<bool, DataError> {
        self.harm.is_sliding = false;
        if self.harm.slid & 1 != 0 && self.edge_before.is_none() && !self.is_in_air {
            self.raise_dust(program, DUST, 0, random)?;
        }
        let harm = &mut self.harm;
        let place = byte(program, SLIDES + 2 * u32::from(harm.push) + u32::from(is_guard))?;
        let lists = SLIDE_LISTS[usize::from(harm.is_counter)];
        // Some of the second ones are among the first ones, which are before them.
        let from = word(program, lists + 2 * u32::from(place))? as i16;
        let list = lists.wrapping_add_signed(from.into());
        let columns = byte(program, list + u32::from(harm.slid))? as i8;
        if columns < 0 {
            return Ok(true);
        }
        harm.slid += 1;
        harm.is_sliding = true;
        let columns = i32::from(columns) * if self.health < 0 { 2 } else { 1 };
        self.x += if harm.to_right { columns } else { -columns } << 16;
        Ok(false)
    }

    /// Neither the fire nor its colors go on.
    pub(super) fn stop_burning(&mut self) {
        self.glow.kind = glows::NONE;
        self.harm.is_burning = false;
    }

    /// They will come to the floor lying, or have done it.
    pub fn has_fallen(&self) -> bool {
        self.harm.has_fallen
    }

    fn start_recover(&mut self) {
        self.action = Action::Hurt(Hurt::Recover);
        self.stop_burning();
        self.harm.has_fallen = false;
        self.harm.is_sliding = false;
    }

    fn die(&mut self, program: &Memory) -> Result<(), DataError> {
        self.action = Action::Hurt(Hurt::Dead);
        self.harm.is_lying = true;
        // The other two go on without them.
        if self.is_of_three && !self.ending.is_near() {
            self.end_combo();
            self.hold.is_left_out = true;
            self.harm.leaves_view = true;
            self.harm.holds_view = false;
        }
        self.show_own(program, animations::DEAD)
    }

    fn slide_back(
        &mut self,
        program: &Memory,
        random: &mut Random,
        part: u8,
    ) -> Result<(), DataError> {
        const DYING: u16 = 8;
        match part {
            0 | 2 => {
                let is_over = self.slide(program, random, false)?;
                if is_over {
                    // The flames start to end now, before they stand again (`0x292D4`).
                    self.harm.is_burning = false;
                }
                self.end(if is_over { 4 } else { 2 });
                if self.is_beaten() && self.harm.slid >= DYING {
                    self.end(6);
                    return self.show_own(program, animations::DEAD);
                }
                self.animation.step(program)
            }
            4 if self.is_beaten() => self.die(program),
            4 => {
                self.start_recover();
                Ok(())
            }
            _ => {
                if self.slide(program, random, false)? {
                    self.end(4);
                }
                Ok(())
            }
        }
    }

    fn slide_guarding(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        part: u8,
    ) -> Result<(), DataError> {
        match part {
            0 if self.guard.broken != 0 => {
                let index = if self.is_low { animations::BROKEN_LOW } else { animations::BROKEN };
                self.end(6);
                self.say_own(program, voices::GUARD_BREAKS)?;
                self.show_own(program, index)?;
                self.animation.step(program)
            }
            0 | 2 => {
                self.end(2);
                if self.slide(program, random, true)? {
                    self.end(4);
                    self.looks_right = !self.harm.to_right;
                    return self.slide_guarding(program, asked, random, 4);
                }
                self.go_on_guarding(program, asked)
            }
            4 if self.is_beaten() => self.die(program),
            4 => {
                // What is seen of a weak guard stays until the next step.
                let glow = self.glow.kind;
                self.start_recover();
                self.glow.kind = glow;
                Ok(())
            }
            PUSHES if self.animation.is_over() => self.slide_guarding(program, asked, random, 4),
            PUSHES => self.animation.step(program),
            _ if self.guard.broken != 0 => self.animation.step(program),
            _ => {
                self.end(4);
                Ok(())
            }
        }
    }

    fn go_on_guarding(&mut self, program: &Memory, asked: Asked<'_>) -> Result<(), DataError> {
        let is_alone = self.computer().is_some();
        if self.is_beaten() || self.guard.broken != 0 || !asked.back && !is_alone {
            return self.animation.step(program);
        }
        self.is_low = if is_alone { asked.threat.other.is_met_low() } else { asked.down };
        self.show_own(program, guard_animation(self.is_low))
    }

    fn come_down_guarding(
        &mut self,
        program: &Memory,
        random: &mut Random,
        part: u8,
    ) -> Result<(), DataError> {
        const SPEED: i32 = 6 << 16;
        const UP: i32 = 1 << 16;
        const FALL: i32 = -0x6800;
        const FALL_BROKEN: i32 = -0x5800;
        const SAFE: u8 = 1;
        match part {
            PUSHES if self.animation.is_over() => self.come_down_guarding(program, random, 0),
            PUSHES => self.animation.step(program),
            0 => {
                let is_broken = self.guard.broken != 0;
                self.motion = Motion {
                    x: if self.harm.to_right { SPEED } else { -SPEED },
                    y: UP,
                    more_x: 0,
                    more_y: if is_broken { FALL_BROKEN } else { FALL },
                };
                self.is_in_air = true;
                self.harm.is_thrown = true;
                if is_broken {
                    self.end(6);
                    self.harm.timer = 0x10;
                    self.say_own(program, voices::GUARD_BREAKS)?;
                    return self.show_own(program, animations::BROKEN_IN_AIR);
                }
                self.way = Way::Back;
                self.end(2);
                Ok(())
            }
            2 | 4 => {
                self.harm.is_sliding = part != 2 && self.harm.is_sliding;
                if part == 2 && self.edge_before.is_some() && self.slide(program, random, true)? {
                    self.end(4);
                }
                if self.fall() {
                    self.land();
                    self.say_on_floor(common::LAND);
                    self.harm.safe = SAFE;
                    return self.start_landing(program);
                }
                if self.animation.is_over() {
                    self.action = Action::Jump(Jump::Air);
                    self.is_attacking = false;
                }
                self.animation.step(program)
            }
            _ => {
                if self.go_through_air() {
                    self.harm.end = End::Guarding;
                    self.land();
                    self.say_on_floor(common::LAND);
                    self.end(6);
                    return self.show_own(program, animations::BROKEN_LOW);
                }
                if self.guard.broken != 0 {
                    return self.animation.step(program);
                }
                self.end(2);
                Ok(())
            }
        }
    }

    /// The speeds of who is thrown, or bounces after it (`0x2AECA`).
    fn launch(&mut self, program: &Memory, is_bounce: bool) -> Result<(), DataError> {
        let harm = &self.harm;
        let first = THROWS + 4 * u32::from(harm.throw) + u32::from(harm.case);
        let second = 2 * u32::from(byte(program, first)?) + u32::from(is_bounce);
        let at = THROW_SPEEDS + 16 * u32::from(byte(program, THROW_PLACES + second)?);
        let read = |at| program.u32(at).map(|one| one as i32).ok_or(DataError { address: at });
        let side = if harm.to_right { 1 } else { -1 };
        self.motion = Motion {
            x: side * read(at)?,
            more_x: side * read(at + 4)?,
            y: read(at + 8)?,
            more_y: read(at + 12)?,
        };
        Ok(())
    }

    fn start_fall(&mut self, program: &Memory) -> Result<(), DataError> {
        self.end(2);
        self.is_attacking = false;
        self.is_low = false;
        self.harm.is_sliding = false;
        self.harm.asks_recovery = false;
        self.launch(program, false)?;
        self.is_in_air = true;
        self.harm.is_thrown = true;
        Ok(())
    }

    fn fly(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        part: u8,
    ) -> Result<(), DataError> {
        if part == 0 {
            self.start_fall(program)?;
            self.cry_thrown(program)?;
            self.animation.steps = 1;
        }
        if self.motion.y >= 0 && self.recovers_in_air(program, asked, random)? {
            return self.start_recovery(program, asked, random);
        }
        let is_on_floor = self.go_through_air();
        if self.motion.y >= 0 {
            return Ok(());
        }
        if is_on_floor {
            self.start_recover();
            self.land();
            self.say_on_floor(common::LAND);
            return Ok(());
        }
        self.harm.is_out = true;
        self.harm.safe_from_holds = 2;
        self.harm.cannot_recover = false;
        self.animation.step(program)
    }

    fn go_to_floor(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        part: u8,
    ) -> Result<(), DataError> {
        const ON_FLOOR: u16 = 4;
        const MORE_LYING: u8 = 8;
        const GUARD_WAIT: u8 = 0x18;
        const LESS_STUN_WAIT: u8 = 0x32;
        match part {
            0 | 2 => {
                if part == 0 {
                    self.start_fall(program)?;
                    self.cry_thrown(program)?;
                    if self.stun.is_dizzy {
                        self.see_stars(random);
                    }
                }
                if self.recovers_in_air(program, asked, random)? {
                    return self.start_recovery(program, asked, random);
                }
                if !self.go_through_air() {
                    if self.faces_shadows && self.motion.y >= 0 {
                        return Ok(());
                    }
                    return self.animation.step(program);
                }
                if self.motion.y >= 0 {
                    return Ok(());
                }
                self.end(4);
                self.land();
                self.stop_burning();
                self.harm.timer = ON_FLOOR;
                self.harm.cannot_recover = false;
                if !self.is_beaten() {
                    self.harm.is_lying = true;
                    self.guard.longest_wait = GUARD_WAIT;
                    self.stun.wait = self.stun.wait.saturating_sub(LESS_STUN_WAIT);
                }
                self.say_on_floor(common::FALL);
                for ahead in [-0x20, -0x10, 0, 0x10] {
                    self.raise_dust(program, LOW_DUST, ahead, random)?;
                }
                if self.gets_up_with_move(program, random)? {
                    return Ok(());
                }
                self.show_own(program, animations::LAND)
            }
            4 => {
                self.harm.timer = self.harm.timer.wrapping_sub(1);
                if self.harm.timer != 0 {
                    return Ok(());
                }
                self.end(6);
                self.is_in_air = true;
                self.harm.is_thrown = true;
                self.launch(program, true)?;
                self.show_own(program, animations::BOUNCE)
            }
            6 => {
                if !self.fall() {
                    return self.animation.step(program);
                }
                self.end(8);
                self.say_on_floor(common::LIE);
                for ahead in [-0x18, -0xC, 0, 0xC] {
                    self.raise_dust(program, DUST, ahead, random)?;
                }
                self.land();
                self.harm.bounces = self.harm.bounces.wrapping_add(MORE_LYING);
                self.show_own(program, animations::LIE)
            }
            8 => {
                self.harm.bounces = self.harm.bounces.wrapping_sub(1);
                if self.harm.bounces != 0 {
                    return self.animation.step(program);
                }
                if self.is_beaten() {
                    return self.die(program);
                }
                self.end(0xA);
                self.harm.is_lying = false;
                self.show_own(program, animations::GET_UP)
            }
            _ if !self.animation.is_over() => self.animation.step(program),
            _ => {
                self.is_low = false;
                self.harm.is_out = false;
                self.harm.wall = 0;
                if !self.stun.is_dizzy {
                    self.start_recover();
                    return Ok(());
                }
                self.harm.end = End::Dizzy;
                self.end(0);
                self.harm.is_counter = false;
                self.harm.was_counter = false;
                let more = Stun::MORE + if self.is(Secret::Classic) { 0x10 } else { 0 };
                self.stun = Stun {
                    amount: 0,
                    limit: self.stun.limit.wrapping_add(more),
                    is_dizzy: false,
                    wait: 0,
                };
                self.harm.timer = word(program, DIZZY + u32::from(random.roll() & 0x1E))?;
                self.show_own(program, animations::DIZZY)
            }
        }
    }

    /// `0x29910`.
    fn leave_wall(&mut self, program: &Memory, part: u8) -> Result<(), DataError> {
        const SPEED: i32 = 6 << 16;
        if part == 2 {
            let is_on_floor = self.go_through_air();
            if !is_on_floor || self.motion.y >= 0 {
                return if self.motion.y < 0 { self.animation.step(program) } else { Ok(()) };
            }
            self.end(4);
            self.land();
            self.stop_burning();
            self.harm.timer = 4;
            self.harm.is_after_wall = true;
            self.harm.is_out = true;
            self.looks_right = self.motion.x < 0;
            self.motion.x = if self.motion.x < 0 { -SPEED } else { SPEED };
            return self.show_own(program, animations::AFTER_WALL);
        }
        self.x += self.motion.x;
        if !self.animation.is_over() {
            return self.animation.step(program);
        }
        self.harm.timer = self.harm.timer.wrapping_sub(1);
        if self.harm.timer != 0 {
            return self.animation.step(program);
        }
        if self.is_beaten() {
            return self.die(program);
        }
        self.harm.is_after_wall = false;
        if self.stun.is_dizzy {
            self.harm.end = End::Down;
            self.end(0xA);
            return self.show_own(program, animations::GET_UP);
        }
        self.start_recover();
        self.looks_right = self.wants_right;
        self.is_low = true;
        Ok(())
    }

    /// `0x299E0`. It takes less with the stick and the buttons.
    fn be_dizzy(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let mashed = self.mashes(program, random)?;
        let left = self.harm.timer.wrapping_sub(mashed.into());
        self.harm.timer = left;
        if asked.threat.other.is_beaten() || (left as i16) < 0 {
            self.harm.timer = 0;
            self.start_recover();
            self.say(common::DIZZY);
            return Ok(());
        }
        if mashed != 0 {
            self.glow.flash(glows::MASHES, 1);
        }
        for _ in 0..mashed {
            self.animation.step(program)?;
        }
        self.harm.timer = left.wrapping_sub(1);
        if self.harm.timer == 0 {
            self.start_recover();
            self.say(common::DIZZY);
            return Ok(());
        }
        self.animation.step(program)
    }

    /// `0x29A52`.
    fn lie(&mut self, program: &Memory, part: u8, random: &mut Random) -> Result<(), DataError> {
        const LYING: u16 = 0x1E;
        const MORE_LYING: u8 = 8;
        if part == 0 {
            self.end(2);
            self.harm.timer = LYING;
            if self.stun.is_dizzy {
                self.see_stars(random);
            }
            return Ok(());
        }
        self.harm.timer = self.harm.timer.wrapping_sub(1);
        if self.harm.timer != 0 {
            return self.animation.step(program);
        }
        if self.is_beaten() {
            return self.die(program);
        }
        self.harm.end = End::Down;
        if self.stun.is_dizzy {
            self.end(0xA);
            return self.show_own(program, animations::GET_UP);
        }
        self.end(8);
        self.harm.bounces = self.harm.bounces.wrapping_add(MORE_LYING);
        self.y = FLOOR;
        self.show_own(program, animations::DEAD)
    }

    /// Whether they press two punches to stop falling (`0x2B330`).
    fn recovers_in_air(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        /// How high they have to be, and with the stick at a side.
        const HIGH: [i16; 2] = [0x30, 0x10];
        if self.is_beaten() || self.ending.is_near() || self.is(Secret::Saikyo) {
            return Ok(false);
        }
        if self.computer().is_some() {
            let harm = &self.harm;
            return Ok(!self.stun.is_dizzy
                && !harm.cannot_recover
                && !harm.is_from_wall
                && harm.wall == 0
                && self.gets_free(program, random)?
                && (self.row() - (FLOOR >> 16) as i16) as u16 >= HIGH[0] as u16);
        }
        if !self.harm.asks_recovery {
            if self.changed_buttons(0) < 2 {
                return Ok(false);
            }
            self.harm.asks_recovery = true;
        }
        let harm = &self.harm;
        if self.stun.is_dizzy || harm.cannot_recover || harm.wall != 0 && harm.is_from_wall {
            return Ok(false);
        }
        let high = HIGH[usize::from(asked.forward || asked.back)];
        Ok((self.row() - (FLOOR >> 16) as i16) as u16 > high as u16)
    }

    /// `0x2B412`.
    fn start_recovery(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.stop_burning();
        self.glow.flash(glows::RECOVERS, 4);
        self.looks_right = self.wants_right;
        self.way = Way::Back;
        self.end_combo();
        self.motion.more_x = 0;
        self.harm.is_thrown = false;
        self.harm.wall = 0;
        self.harm.is_out = false;
        self.harm.asks_recovery = false;
        self.harm.cannot_recover = false;
        self.harm.is_counter = false;
        let mut time = 0xC;
        let is_to_the_other = if self.wants_right { asked.stick.right } else { asked.stick.left };
        let is_away = asked.threat.is_away && !is_to_the_other;
        let mut side = (asked.forward || asked.back).then_some(if is_away {
            (3, 6, 0xE)
        } else {
            (1, 4, 0xA)
        });
        if self.computer().is_some() {
            self.plan_after_recovery(program, random)?;
            time = 8;
            side = match random.roll() & 3 {
                1 => Some((1, 4, 6)),
                3 => Some((3, 6, 6)),
                _ => None,
            };
        }
        if let Some((x, y, steps)) = side {
            time = steps;
            self.motion = Motion {
                x: if self.motion.x >> 16 < 0 { -x } else { x } << 16,
                y: y << 16,
                more_x: 0,
                more_y: -0x6000,
            };
        }
        self.harm.safe = time;
        self.harm.safe_from_holds = time;
        self.harm.was_held = false;
        self.harm.timer = time.into();
        self.action = Action::Jump(Jump::Recover);
        self.say_own(program, voices::RECOVERS)?;
        self.show_own(program, animations::RECOVER_IN_AIR)
    }

    /// `0x286B4`, while they do not come to the floor.
    pub(super) fn keep_recovering(&mut self, program: &Memory) -> Result<(), DataError> {
        self.harm.timer = self.harm.timer.wrapping_sub(1);
        if self.harm.timer != 0 {
            return self.animation.step(program);
        }
        self.action = Action::Jump(Jump::Air);
        if self.edge_before.is_some() {
            self.harm.is_from_wall = true;
            self.harm.wall = 0;
        }
        Ok(())
    }

    /// Whether they press two kicks to roll when they are about to fall (`0x29884`).
    pub(super) fn asks_to_roll(
        &mut self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const HIGH: i16 = 0x50;
        let height = self.row() - (FLOOR >> 16) as i16;
        let falls = matches!(self.action, Action::Hurt(Hurt::End(_, 2)))
            && self.is_in_air
            && !self.stun.is_dizzy
            && !self.is_beaten()
            && !self.ending.is_near();
        if self.character.style != Style::X
            && !self.harm.cannot_roll
            && (0..HIGH).contains(&height)
            && self.changed_buttons(4) >= 2
        {
            self.harm.rolls_back = false;
            return Ok(falls);
        }
        if self.character.index != SODOM {
            return Ok(false);
        }
        // Another one, backwards.
        let input = self.input();
        let mut eye =
            Eye { program, random, input, style: self.character.style, has_shadows: false };
        if !self.roll_motion.look(P632, &mut eye)? || !falls {
            return Ok(false);
        }
        self.harm.rolls_back = true;
        self.last_strength = weakest(input.moved() >> 8);
        Ok(true)
    }

    /// How many of the three punches, or of the three kicks, have been pressed or released in this step.
    fn changed_buttons(&self, first: u8) -> u32 {
        let [now, before, ..] = self.inputs;
        ((now ^ before) >> (8 + first) & 7).count_ones()
    }

    fn roll(&mut self, program: &Memory, asked: Asked<'_>, part: Roll) -> Result<(), DataError> {
        /// Steps before they go, and the least and the most that they go on at the end.
        const WAIT: u16 = 0xC;
        const MORE: u8 = 4;
        let go = |part| Action::Hurt(Hurt::Roll(part));
        match part {
            Roll::Falling => {
                if !self.fall() {
                    return self.animation.step(program);
                }
                let has_fallen = self.harm.has_fallen;
                self.reset();
                self.harm.has_fallen = has_fallen;
                self.stop = 0;
                self.land();
                self.say_on_floor(common::LAND);
                self.looks_right = self.wants_right;
                self.harm.timer = WAIT;
                self.harm.more_roll = MORE;
                self.stop_burning();
                let speed = match self.character.index {
                    SODOM => 5,
                    BIRDIE | ZANGIEF => 4,
                    BALROG => 3,
                    _ => 6,
                } << 16;
                let back = self.harm.rolls_back;
                self.motion.x = if self.looks_right != back { speed } else { -speed };
                self.start(program, go(Roll::Start), animations::ROLL + u8::from(back))
            }
            Roll::Start => {
                self.harm.timer -= 1;
                if self.harm.timer == 0 {
                    self.action = go(Roll::Going);
                    self.harm.timer = 1;
                }
                self.animation.step(program)
            }
            Roll::Going => {
                if self.animation.is_over() && self.animation.steps == 1 {
                    self.harm.timer = self.harm.timer.saturating_sub(1);
                    self.harm.more_roll -= 1;
                    if self.harm.more_roll == 0 {
                        return self.start_crouch(program);
                    }
                }
                // It is shorter without the stick.
                let goes_on = asked.forward && asked.is_to_a_side();
                if !goes_on && self.harm.timer == 0 {
                    self.harm.more_roll = 1;
                }
                self.x += self.motion.x;
                self.animation.step(program)
            }
        }
    }

    /// They can do things again (`0x29AC4`).
    fn recover(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        self.end_combo();
        self.stop = 0;
        self.harm.case = 0;
        self.harm.wall = 0;
        self.harm.is_out = false;
        self.harm.is_counter = false;
        self.harm.was_held = false;
        self.harm.safe_from_holds = if self.harm.was_counter { 2 } else { SAFE_FROM_HOLDS };
        self.harm.was_counter = false;
        self.harm.just_up = 2;
        self.stop_burning();
        self.looks_right = self.wants_right;
        if self.computer().is_some() {
            self.recover_alone(program, asked, random)
        } else if let Some(blow) = asked.blow() {
            self.start_attack(program, asked, blow)
        } else if self.has_to_guard(program, asked)? {
            self.start_guard(program, asked)
        } else if asked.down {
            self.start_crouch(program)
        } else {
            self.start_standing(program)
        }
    }

    /// How many of the stick and the buttons have changed in this step (`0x2B56A`).
    pub(super) fn mashes(&self, program: &Memory, random: &mut Random) -> Result<u8, DataError> {
        const STICK: u16 = 0xFF;
        /// How often the computer does each of the two things.
        const OFTEN: u32 = 0xC_96DA;
        if self.computer().is_some() {
            let first = self.has_luck(program, random, OFTEN)?;
            return Ok(u8::from(first) + u8::from(self.has_luck(program, random, OFTEN)?));
        }
        let [now, before, ..] = self.inputs;
        Ok(u8::from((now ^ before) & STICK != 0) + u8::from((now & !before) >> 8 != 0))
    }

    /// Whether an edge that stops them sends the other one back instead (`0x2ADF4`).
    pub(super) fn sends_other_back(&self) -> bool {
        matches!(self.action, Action::Hurt(hurt) if !matches!(hurt, Hurt::Roll(_) | Hurt::Dead))
            && (!self.is_in_air || self.harm.is_sliding)
            && !self.harm.is_after_wall
            && !self.harm.is_by_shot
    }
}
