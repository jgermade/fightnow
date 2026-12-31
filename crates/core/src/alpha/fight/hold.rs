//! Holding the other one, to throw them.
//!
//! Each character has a program for this, which is in [`scripts`].

mod scripts;

use super::glow::glows;
use super::{
    Action, Animation, Edge, End, FLOOR, Hurt, Player, Random, View, effects,
    hits::{LARGEST_COMBO, Strike},
    player::Asked,
};
use super::{
    script::{Do, Place, Scene},
    shot::Shots,
};
use crate::{
    DataError,
    alpha::{
        character::{Frame, List, Style, byte, long, word},
        secret::Secret,
        signs::Call,
        sound::common,
    },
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
    /// Who is held is seen in front of the other one (`$CD` is zero).
    pub(super) is_front: bool,
    /// Steps left of something, or how many times they have hurt the other one (`$3A`).
    pub(super) count: u8,
    /// The view does not follow them (`$263`).
    pub(super) is_left_out: bool,
    /// How long the other one still has to resist (`$AE`).
    pub(super) left: i16,
    /// They have already hurt them.
    pub(super) has_hurt: bool,
    /// They do another thing.
    pub(super) is_other: bool,
    /// Steps left of the orb of *Rose* until it hits again.
    pub(super) orb: u8,
    /// Times that the orb has shaken who is held.
    pub(super) shakes: u8,
    /// Steps since it made them shine (`$1E2`).
    pub(super) shines: u8,
    /// How much *Guy* has done with the stick (`$1C0`), and for how long it counts.
    pub(super) secret: [u8; 2],
    /// Who is held leaves images behind (`$25C`).
    pub(super) leaves_trail: bool,
}

const DHALSIM: u8 = 15;
const HONDA: u8 = 24;

/// Where the other one has to be, to hold them.
#[allow(dead_code, reason = "for the characters that are left")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// On the floor, and nothing has hit them.
    Floor,
    Air,
    /// The next ones do not mind whether something has hit them.
    NotInAir,
    NotLow,
    Anywhere,
    /// On the floor, whatever they do, unless their frame can guard.
    Unguarded,
    /// In the air, whatever they do. The second one, also when nothing could hit them.
    SurelyInAir,
    EverInAir,
    /// Anywhere, whatever they do.
    Surely,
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
        if self.ending.is_near()
            || self.is_beaten()
            || asked.threat.other.is_beaten()
            || asked.forward == asked.back
        {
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
        shots: &mut Shots,
        view: View,
    ) -> Result<(), DataError> {
        let Action::Throw { is_kick, from, part } = self.action else { return Ok(()) };
        let (parts, place) = script(self.character.index, from, is_kick);
        let Some(list) = parts.get(usize::from(part / 2)) else { return Ok(()) };
        let mut scene = Scene { program, asked, other, random, shots, place, view };
        self.follow(&mut scene, list)?;
        let place = scene.place;
        self.place(program, other, place)
    }

    /// Holds the other one, if they are near and nothing saves them (`0x2E3FE` and `0x2E636`).
    pub(super) fn grab(
        &mut self,
        scene: &mut Scene<'_>,
        index: u8,
        reach: Reach,
    ) -> Result<bool, DataError> {
        let (program, other) = (scene.program, &mut *scene.other);
        let is_flying = other.is_in_air || other.harm.is_thrown;
        let is_there = match reach {
            Reach::Floor | Reach::NotInAir => !is_flying,
            Reach::Air | Reach::SurelyInAir | Reach::EverInAir => other.is_in_air,
            Reach::NotLow => !other.is_low,
            Reach::Anywhere | Reach::Surely => true,
            Reach::Unguarded => !other.is_in_air && other.animation.frame.guard == 0,
        };
        let is_usual = reach == Reach::Floor;
        // A special move that started with style V active can hold them almost always.
        let is_free = self.doing.is_free
            && matches!(
                reach,
                Reach::Floor | Reach::NotInAir | Reach::NotLow | Reach::Anywhere | Reach::Air
            )
            && (is_usual || other.guard.broken == 0);
        if is_free {
            let is_special =
                matches!(self.action, Action::Special { special, .. } if !special.is_super);
            if !is_special
                || self.shadows.is_none()
                || !is_there
                || is_flying
                || other.is_beaten()
                || other.harm.safe != 0
                || other.hold.link != Link::None
                || other.boxes(program)?.weak == [None; 3]
            {
                return Ok(false);
            }
            return self.grab_body(program, index, other);
        }
        let is_sure = matches!(
            reach,
            Reach::Unguarded | Reach::SurelyInAir | Reach::EverInAir | Reach::Surely
        );
        if !is_there
            || other.harm.safe_from_holds != 0 && !is_sure
            || other.harm.safe != 0
            || other.hold.link != Link::None
            || other.boxes(program)?.weak == [None; 3] && reach != Reach::EverInAir
            || other.stun.is_dizzy
                && matches!(reach, Reach::SurelyInAir | Reach::EverInAir | Reach::Surely)
        {
            return Ok(false);
        }
        let can = match other.action {
            _ if is_sure => true,
            Action::Hurt(Hurt::Roll(_)) => false,
            Action::Hurt(_) => !is_usual || other.guard.broken != 0 || other.harm.end == End::Dizzy,
            _ => true,
        };
        if !can || !is_usual && !is_sure && (other.harm.is_out || other.stun.is_dizzy) {
            return Ok(false);
        }
        self.grab_body(program, index, other)
    }

    /// Whether they reach the other one, and holds them then (`0x24936`).
    fn grab_body(
        &mut self,
        program: &Memory,
        index: u8,
        other: &mut Self,
    ) -> Result<bool, DataError> {
        /// Those of the style X are easier to hold, but only for who looks right. For who looks left, all are harder.
        const EASIER: u16 = 4;
        const HARDER: u16 = 2;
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
        if strike.seen.is_heard() {
            self.say(common::HOLD);
        }
        self.start_holding(other);
        Ok(true)
    }

    /// The same as from the floor, with something that is in another column (`0x2E534`). It says nothing if it does not
    /// touch them, and otherwise whether they do not guard it.
    pub(super) fn grab_from(
        &mut self,
        scene: &mut Scene<'_>,
        index: u8,
        column: i16,
    ) -> Result<Option<bool>, DataError> {
        const GUARDS: core::ops::RangeInclusive<u8> = 1..=3;
        let other = &mut *scene.other;
        let boxes = other.boxes(scene.program)?;
        let can = match other.action {
            Action::Hurt(Hurt::Roll(_)) => false,
            Action::Hurt(_) => other.guard.broken != 0 || other.harm.end == End::Dizzy,
            _ => true,
        };
        if !can
            || other.is_in_air
            || other.harm.is_thrown
            || other.harm.safe_from_holds != 0
            || other.harm.safe != 0
            || other.hold.link != Link::None
            || other.is_beaten()
            || boxes.weak == [None; 3]
        {
            return Ok(None);
        }
        let Some(body) = boxes.push else { return Ok(None) };
        let strike = self.character.strike_at(scene.program, index)?;
        let x = core::mem::replace(&mut self.x, i32::from(column) << 16);
        let is_there = self.reach(&strike.area, other, &body).is_some();
        self.x = x;
        if !is_there {
            return Ok(None);
        }
        if other.is_low && GUARDS.contains(&other.animation.frame.guard) {
            return Ok(Some(false));
        }
        self.start_holding(other);
        Ok(Some(true))
    }

    /// (`0x2E4C2`)
    pub(super) fn start_holding(&mut self, other: &mut Self) {
        const ASKS: u8 = 4;
        other.action = Action::Held { is_ready: false };
        other.hold = Hold { link: Link::IsHeld, count: ASKS, is_left_out: true, ..Hold::default() };
        other.harm.has_fallen = true;
        other.is_attacking = false;
        self.is_attacking = false;
        self.credit += 1;
        /// Who has super combos that hold the other one, and which ones: the other one leaves images behind.
        const SUPERS: [(u8, u8); 10] = [
            (6, 0),
            (8, 6),
            (0xF, 0x10),
            (0x10, 0x14),
            (0x10, 0x16),
            (0x11, 0xC),
            (0x13, 0xC),
            (0x16, 0x14),
            (0x18, 0x12),
            (0x1C, 0x14),
        ];
        if let Action::Special { special, .. } = self.action
            && special.is_super
            && SUPERS.contains(&(self.character.index, special.id))
        {
            self.made.extend(effects::trail(other, true, false));
            other.glow.kind = glows::LEAVES_TRAIL;
            other.hold.leaves_trail = true;
        }
        [self.doing.is_threat, other.doing.is_threat] = [false; 2];
        self.hold = Hold { link: Link::Holds, ..Hold::default() };
        self.doing.is_free |= self.shadows.is_some();
        self.curse = None;
    }

    /// Goes on for a step, held by the other one (`0x29C48`).
    pub(super) fn be_held(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        is_ready: bool,
    ) -> Result<(), DataError> {
        /// For how many steps they can ask to get free.
        const ASKS: u8 = 8;
        if !is_ready {
            self.action = Action::Held { is_ready: true };
            self.lose_shadows();
            if !self.hold.leaves_trail {
                self.glow.kind = glows::NONE;
            }
            self.can_be_first = true;
            self.harm.is_out = false;
            self.harm.safe = 0;
            self.hold.count = ASKS;
        }
        if self.is_beaten() || self.hold.count == 0 {
            return Ok(());
        }
        self.hold.count -= 1;
        if self.computer().is_some() {
            // It only tries once.
            if self.hold.count == 0 && self.gets_free(program, random)? {
                self.harm.has_fallen = false;
            }
            return Ok(());
        }
        if asked.forward != asked.back
            && matches!(asked.buttons.0 & 0x77, 3 | 5 | 6 | 7 | 0x30 | 0x50 | 0x60 | 0x70)
        {
            self.harm.has_fallen = false;
        }
        Ok(())
    }

    /// Takes health from the other one, who is still held (`0x2E970`). There is no defense for it.
    pub(super) fn hurt_held(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<(), DataError> {
        let other = &mut *scene.other;
        other.combo = (other.combo + 1).min(LARGEST_COMBO);
        self.made.push(effects::light(scene.program, self, other, index, scene.random)?);
        self.hurt_held_more(scene, index)
    }

    /// The same, but it is not counted (`0x2E96C`).
    pub(super) fn hurt_held_more(
        &mut self,
        scene: &mut Scene<'_>,
        index: u8,
    ) -> Result<(), DataError> {
        let other = &mut *scene.other;
        let strike = self.character.strike_at(scene.program, index)?;
        if self.ending.is_near() || other.is_beaten() || self.is_beaten() {
            return Ok(());
        }
        let damage = strike.damage_before_defense(
            scene.program,
            [self, other],
            (self.doing.damage, false, false),
            scene.random,
        )?;
        other.lose(strike, damage.into());
        self.earn(strike.points(scene.program, self.is(Secret::Classic))?);
        if other.is_beaten() {
            self.decide(scene.program, strike, other)?;
            other.harm.has_fallen = true;
        }
        Ok(())
    }

    /// Wins the round, unless there is somebody else with who has just been beaten (`0x23F5C`).
    fn decide(
        &mut self,
        program: &Memory,
        strike: Strike,
        other: &Player,
    ) -> Result<(), DataError> {
        if !other.has_company {
            self.finish = strike.covers(self.doing.is_free, self.looks_right);
            self.has_decided = true;
            self.victory = strike.wins(self, self.doing.is_free);
            let burst = self.covers_stage(program)?;
            self.made.extend(burst);
        }
        Ok(())
    }

    /// Lets the other one go, as if a blow had hit them (`0x2E7F2`).
    pub(super) fn throw(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<(), DataError> {
        const GUARD_WAIT: u8 = 0x5A;
        let (program, other) = (scene.program, &mut *scene.other);
        let strike = self.character.strike_at(program, index)?;
        other.action = Action::Hurt(Hurt::Start);
        strike.throw(self, other, &scene.asked.view);
        other.harm.was_held = true;
        if !self.ending.is_near() && !other.is_beaten() && !self.is_beaten() {
            let mut damage = strike.damage_before_defense(
                program,
                [self, other],
                (self.doing.damage, false, false),
                scene.random,
            )?;
            if other.hold.link == Link::IsHeld && !other.harm.has_fallen {
                damage /= 2;
            }
            let damage = strike.after_defense(program, self, other, scene.random, damage)?;
            other.lose(strike, damage);
            self.earn(strike.points(program, self.is(Secret::Classic))?);
            if other.is_beaten() {
                self.decide(program, strike, other)?;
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
        if !other.harm.has_fallen {
            other.calls[0] = Some(Call::Escape);
        }
        self.hold.link = Link::None;
        other.hold = Hold::default();
        Ok(())
    }

    /// Lets the other one go, lying on the floor (`0x2E720`).
    pub(super) fn drop_other(&mut self, scene: &mut Scene<'_>, index: u8) -> Result<(), DataError> {
        const REACTION: u8 = 0x20;
        const LYING: u16 = 0x40;
        const FRAME: u8 = 0x1B;
        // It does not change how others are thrown.
        let before = scene.other.harm;
        self.throw(scene, index)?;
        let other = &mut *scene.other;
        other.harm.bounces = before.bounces;
        other.harm.push = before.push;
        other.harm.throw = before.throw;
        other.action = Action::Hurt(Hurt::End(End::OnFloor, 2));
        other.is_in_air = false;
        other.harm.end = End::OnFloor;
        other.harm.reaction = REACTION;
        other.harm.is_thrown = false;
        other.harm.is_lying = true;
        other.harm.timer = LYING;
        other.harm.to_right = self.looks_right;
        other.show_from(scene.program, List::Own, FRAME)
    }

    /// Hurts the other one each time that the frame has a mark. Says whether it goes on.
    pub(super) fn squeeze(
        &mut self,
        scene: &mut Scene<'_>,
        first: u8,
        next: u8,
        lost: Option<&[Do]>,
    ) -> Result<bool, DataError> {
        if self.animation.frame.mark != 0 {
            self.animation.frame.mark = 0;
            // Some of them do it in another way with style V active.
            let is_next = self.hold.has_hurt
                || self.doing.is_free && matches!(self.character.index, DHALSIM | HONDA);
            self.hurt_held(scene, if is_next { next } else { first })?;
            self.hold.has_hurt = true;
            if scene.other.is_beaten() {
                return match lost {
                    None => Ok(false),
                    Some(lost) => self.follow(scene, lost).map(|_| true),
                };
            }
        }
        self.press(scene.program, scene.random)?;
        if !self.hold.has_hurt
            || scene.other.harm.has_fallen
                && !scene.other.resist(scene.program, scene.random, &mut self.hold.left)?
        {
            self.animation.step(scene.program)?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(super) fn squeeze_weakly(
        &mut self,
        scene: &mut Scene<'_>,
        index: u8,
    ) -> Result<bool, DataError> {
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
        self.press(scene.program, scene.random)?;
        if scene.other.resist(scene.program, scene.random, &mut self.hold.left)? {
            return Ok(false);
        }
        self.animation.step(scene.program)?;
        Ok(true)
    }

    pub(super) fn squeeze_fast(
        &mut self,
        scene: &mut Scene<'_>,
        first: u8,
        next: u8,
        lost: &[Do],
    ) -> Result<bool, DataError> {
        self.press(scene.program, scene.random)?;
        self.animation.step(scene.program)?;
        if self.animation.frame.mark != 0 {
            self.animation.frame.mark = 0;
            self.is_in_air = true;
            self.hurt_held(scene, if self.hold.has_hurt { next } else { first })?;
            self.hold.has_hurt = true;
        }
        if !self.hold.has_hurt {
            return Ok(true);
        }
        // They also let go of those who had already got up.
        if scene.other.is_beaten() || !scene.other.harm.has_fallen {
            self.follow(scene, lost)?;
            return Ok(true);
        }
        Ok(!scene.other.resist(scene.program, scene.random, &mut self.hold.left)?)
    }

    /// With style V active, some of them throw the other one as if they were free.
    pub(super) fn let_recover(&mut self, scene: &mut Scene<'_>) -> Result<bool, DataError> {
        if self.shadows.is_some() && !scene.other.is_beaten() {
            scene.other.harm.has_fallen = false;
        }
        Ok(false)
    }

    /// What they have just pressed: whether there are buttons, and directions.
    fn has_pressed(&self, program: &Memory, random: &mut Random) -> Result<[bool; 2], DataError> {
        /// How often the computer does each of them.
        const OFTEN: u32 = 0xC_94DA;
        if self.computer().is_some() {
            let first = self.has_luck(program, random, OFTEN)?;
            return Ok([first, self.has_luck(program, random, OFTEN)?]);
        }
        Ok([self.pressed >> 8 != 0, self.pressed & 0xF != 0])
    }

    /// The animation goes faster with the buttons and with the stick (`0x2EA06`).
    pub(super) fn press(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        let pressed = self.has_pressed(program, random)?;
        if pressed.contains(&true) {
            self.glow.flash(glows::MASHES, 1);
        }
        for _ in pressed.into_iter().filter(|&is| is) {
            self.animation.step(program)?;
        }
        Ok(())
    }

    /// The same for the held one, who takes steps from what is left. Says whether they are free (`0x2EA7A`).
    pub(super) fn resist(
        &mut self,
        program: &Memory,
        random: &mut Random,
        left: &mut i16,
    ) -> Result<bool, DataError> {
        /// How often the computer does it.
        const OFTEN: u32 = 0xC_945A;
        if self.ending.is_time_over {
            *left = 0;
            return Ok(true);
        }
        let is_lucky = self.has_luck(program, random, OFTEN)?;
        if self.pressed != 0 || is_lucky {
            self.glow.flash(glows::MASHES, 2);
            self.glow.trembles = 2;
        }
        let stick = self.pressed & 0xF != 0;
        // That of provoking does not help.
        let buttons = self.pressed >> 8 & 0x77 != 0 || is_lucky;
        *left -= 1 + 3 * i16::from(stick) + i16::from(buttons);
        if *left < 0 {
            *left = 0;
            return Ok(true);
        }
        Ok(false)
    }

    /// The orb hits again and again, and shakes who is held.
    pub(super) fn hurt_with_orb(
        &mut self,
        scene: &mut Scene<'_>,
        blow: u8,
        is_down: bool,
    ) -> Result<bool, DataError> {
        const EVERY: u8 = 0xF;
        /// Only if the other one cannot get free.
        const SURE: u8 = 0x1B;
        self.hold.orb += 1;
        if self.hold.orb == EVERY {
            self.hold.orb = 0;
            if !self.hold.has_hurt && scene.other.harm.has_fallen {
                self.say_voice(scene.program, SURE)?;
            }
            self.hurt_held(scene, blow)?;
            self.hold.has_hurt = true;
            if scene.other.is_beaten() {
                scene.other.glow.kind = glows::NONE;
                return Ok(false);
            }
        }
        self.press(scene.program, scene.random)?;
        if self.hold.has_hurt
            && (!scene.other.harm.has_fallen
                || scene.other.resist(scene.program, scene.random, &mut self.hold.left)?)
        {
            scene.other.glow.kind = glows::NONE;
            return Ok(false);
        }
        // They shine from time to time.
        const EVERY_FEW: u8 = 3;
        self.hold.shines = (self.hold.shines + 1) % EVERY_FEW;
        scene.other.glow.kind =
            if self.hold.shines == 0 { glows::GUARDS_WELL } else { glows::NONE };
        scene.other.y += if is_down { -1 << 16 } else { 1 << 16 };
        self.hold.shakes = self.hold.shakes.wrapping_add(1);
        self.animation.step(scene.program)?;
        Ok(true)
    }

    /// Forward, up and back, and then a button that is not weak (`0x42CDC`).
    pub(super) fn finds_secret(&mut self, asked: Asked<'_>) -> bool {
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
    pub(super) fn place(
        &mut self,
        program: &Memory,
        other: &mut Self,
        place: Place,
    ) -> Result<(), DataError> {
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
        other.hold.is_front = byte(program, at + 4)? & 0x80 == 0;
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
    pub(super) fn keep_both_inside(&mut self, other: &mut Self, view: &View) {
        if self.harm.leaves_view {
            return;
        }
        let (left, right) =
            if other.column() >= self.column() { (&*self, &*other) } else { (&*other, &*self) };
        let edges = view.edges();
        let before = left.column().wrapping_sub(left.half_width).wrapping_sub(edges.left);
        let after = right.column().wrapping_add(right.half_width).wrapping_sub(edges.right);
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
