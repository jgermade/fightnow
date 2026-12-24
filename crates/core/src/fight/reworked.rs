//! Blanka and Honda in *Champion Edition*, which wrote them again to work like the others: with
//! actions and special moves instead of the numbers of [`numbered`](super::numbered).

use super::{
    Attack, Fighter, Special, State, ThrowPhase, Wall, World,
    attack::Area,
    chun_li::{CHARGE, ChargedMove},
    fighter::{Action, Style},
    honda::{HUG_SPARK, KNEE_SPARK, OICHO_STEP, SLAP_SOUND},
    hurt::Toss,
    input,
    revised::{self, by_game},
};
use crate::rom::Table;
use crate::{DataError, sound::orders};

/// The same for everything that both hold with.
pub(super) const AREA: Area = [-32, 53, 32, 16];
/// How many steps can pass from the end of the charge to the opposite direction, one of 32.
const RELEASE_WAITS: Table = Table(0x3_1596);
/// The first hit of a hug in *Super Street Fighter II* (`0x7328A`).
const SUPER_HUG_DAMAGE: u8 = 6;
/// How many presses the slaps need. The electricity needs one more.
const PRESSES: u8 = 4;
/// Steps that each press of the punches counts.
const PRESS_WAITS: [u8; 3] = [15, 12, 9];
/// Steps that the move goes on without pressing, and with how many left the button of each
/// strength makes it start again.
const RAPID_STEPS: u8 = 15;
const RAPID_LEFT: [u8; 3] = [0, 3, 6];
pub(super) const CHARGE_AWAY: ChargedMove = ChargedMove {
    slot: 0,
    steps: CHARGE,
    buttons: input::PUNCHES,
    waits: RELEASE_WAITS,
    kind: Special::Rush,
};
pub(super) const RUSH_SPEEDS: [i16; 3] = [0x600, 0x800, 0xA00];
/// By strength.
pub(super) const ROLL_STEPS: [u8; 3] = [25, 25, 60];
const HEADBUTT_STEPS: [u8; 2] = [10, 40];
/// The second part of the weakest one, in *Super Street Fighter II*.
const WEAK_HEADBUTT: u8 = 9;
pub(super) const ROLL_SOUND: u16 = 0x6D;
pub(super) const HEADBUTT_SOUND: u16 = 0x6C;
pub(super) const ELECTRICITY_SOUND: u16 = 0x87;
pub(super) const ELECTRICITY_SOUND_STEPS: u8 = 8;
/// How much Honda can move while he slaps, ahead and back.
const SLAP_SPEEDS: (i32, i32) = (0x1_2000, 0xC000);

pub(super) const OICHO: u8 = 3;
pub(super) const OICHO_DAMAGE: u8 = 13;
/// Variants of the attacks that hold: Blanka's bite, and the hug and the knees of Honda.
pub(super) const BITE: u8 = 7;
/// How Blanka jumps back after biting.
const BITE_LEAP: ((i16, i16), i16) = ((0x180, 0x600), 0xA0);

/// Poses after winning one and two rounds, and in a bonus stage: which of 16 random numbers choose
/// the second one.
const SECOND_POSE: [u16; 3] = [0x1044, 0xEFBB, 0xAAAA];

/// Actions that are not at the same place as those of Ryu.
#[derive(Clone, Copy)]
pub(super) enum ReworkedAction {
    /// Two variants.
    Victory = 38,
    /// Of Blanka: the bite, and how it ends. Of Honda: the slaps by strength, and how each ends.
    Bite = 39,
    Rush = 40,
    Electricity = 41,
}

/// Honda has the slaps where Blanka has the bite.
pub(super) const SLAPS: ReworkedAction = ReworkedAction::Bite;

/// The pose of the slaps that sounds in *Super Street Fighter II*, at its end.
const SUPER_SLAP_MARK: u16 = 0x7048;

impl Fighter {
    pub(super) fn is_blanka(&self) -> bool {
        self.character.style == Style::Blanka
    }

    pub(super) fn show_reworked(
        &mut self,
        world: &World,
        action: ReworkedAction,
        variant: u8,
    ) -> Result<(), DataError> {
        self.show_entry(world.program, 2 * action as u16, variant).map(drop)
    }

    /// Follows the stick and the punches (`0x3EB7E`, `0x3E02E`).
    pub(super) fn follow_reworked(&mut self, world: &mut World) -> Result<(), DataError> {
        if world.program.is_super() {
            return if self.is_blanka() {
                self.follow_revised_blanka(world)
            } else {
                self.follow_revised_honda(world)
            };
        }
        let stick = world.buttons.mirrored;
        let stick = (stick & input::RIGHT != 0, stick & input::LEFT != 0);
        self.follow_champion_charge(world, stick, &CHARGE_AWAY)?;
        self.follow_rapid(world)
    }

    /// Counts the presses of the punches.
    pub(super) fn follow_rapid(&mut self, world: &World) -> Result<(), DataError> {
        let pressed = world.buttons.pressed;
        let presses = PRESSES + u8::from(self.is_blanka());
        self.start_by_presses(world, pressed, (presses, PRESS_WAITS), Special::Rapid)
    }

    pub(super) fn start_reworked_special(&mut self, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: super::SpecialPhase::Start };
        self.attacking = true;
        (self.numbered.phase, self.numbered.strength) = (0, strength);
        self.numbered.pause = 0;
        self.revised.lands = false;
        if self.is_blanka() {
            self.numbered.pause = core::mem::take(&mut self.hitstop);
        }
        if !matches!(kind, Special::Rapid) {
            self.numbered.has_hit = false;
            if kind == Special::Rush {
                self.charges[0] = Default::default();
            } else {
                (self.numbered.pause, self.hitstop) =
                    (0, self.hitstop * u8::from(!self.is_blanka()));
            }
            self.count_attack();
        }
    }

    /// Reads the button of an attack. Returns false if there is none.
    fn read_reworked_button(&mut self, world: &World) -> bool {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed != 0 {
            self.read_button(pressed);
            self.count_attack();
        }
        pressed != 0
    }

    /// Chooses an attack standing (`0x3EEDE`, `0x3E380`).
    pub(super) fn reworked_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_reworked_button(world) {
            return Ok(false);
        }
        let distance = world.distance as u16;
        let aims = world.sideways() || world.up();
        // The variant, and whether it first tries to hold the opponent with another one.
        let (variant, holds) = if self.is_blanka() {
            match (self.kick, self.strength) {
                (false, 0) => (if distance < 0x28 { 0 } else { 3 }, None),
                (false, 1) if distance < 0x28 => (if aims { 6 } else { 1 }, None),
                (false, 1) => (4, None),
                (false, _) => (5, aims.then_some(BITE)),
                (true, 0) => (if distance < 0x2B { 0 } else { 3 }, None),
                (true, 1) => (if distance < 0x2E { 1 } else { 4 }, None),
                (true, _) => (5, None),
            }
        } else {
            match (self.kick, self.strength) {
                (false, 0) => (0, None),
                (false, strength) => (strength, aims.then_some(OICHO - 1 + strength)),
                (true, 0) => (if distance < 0x39 { 0 } else { 3 }, None),
                (true, 1) if distance < 0x46 => (if aims { 6 } else { 1 }, None),
                (true, _) if distance < 0x46 => (2, aims.then_some(7)),
                (true, strength) => (3 + strength, None),
            }
        };
        if let Some(variant) = holds
            && self.grab(opponent, world.program, AREA, false)?
        {
            self.variant = variant;
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.variant = variant;
        // One of Blanka sounds like the weakest one.
        let quiet = self.is_blanka() && !self.kick && self.strength == 1;
        self.say(world, orders::SWING + if quiet { 0 } else { self.strength.into() });
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    pub(super) fn reworked_crouching(&mut self, world: &mut World) -> bool {
        let starts = self.read_reworked_button(world);
        if starts {
            self.variant = self.strength;
            self.say(world, orders::SWING + u16::from(self.strength));
            self.start_attack(Attack::Crouching);
        }
        starts
    }

    pub(super) fn reworked_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        let starts = self.read_reworked_button(world);
        if starts {
            let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
            self.variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
            self.say(world, orders::SWING + u16::from(self.strength));
            self.show(world.program, action, self.variant)?;
        }
        Ok(starts)
    }

    /// Whether Honda throws with him over the opponent, and does not hold them.
    pub(super) fn is_oicho(&self) -> bool {
        self.variant == OICHO && !self.kick
    }

    /// Advances an attack (`0x3F126`, `0x3E5D0`).
    pub(super) fn advance_reworked_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind, started: true };
        let action = match (kind, self.kick) {
            (Attack::Throw(phase), _) if self.is_blanka() => {
                return self.advance_new_bite(world, opponent, phase, started);
            }
            (Attack::Throw(phase), false) if self.is_oicho() => {
                return self.advance_new_oicho(world, opponent, phase, started);
            }
            (Attack::Throw(_), _) => return self.advance_new_hug(world, opponent, started),
            (Attack::Crouching, false) => Action::CrouchPunch,
            (Attack::Crouching, true) => Action::CrouchKick,
            (_, false) => Action::Punch,
            (_, true) => Action::Kick,
        };
        if !started {
            return self.show(world.program, action, self.variant);
        } else if !self.animation_ended() {
            return self.advance_pose(world.program);
        } else if self.pose.crouched {
            return self.stay_down(world, opponent);
        }
        self.start_standing(world, opponent)
    }

    /// Blanka's bite (`0x3F200`). After it he jumps back.
    pub(super) fn advance_new_bite(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if !started {
            self.start_hold(world)?;
            self.show_reworked(world, ReworkedAction::Bite, 0)?;
            return self.go_to_bitten(program, opponent);
        } else if phase == ThrowPhase::End {
            self.advance_pose(program)?;
            self.move_in_air();
            if self.velocity.1 < 0 && self.touches_ground() {
                if self.cpu.plays {
                    // It does not forget what it was asked for, so it may attack again.
                    self.prepare_landing(world, opponent)?;
                    return self.move_cpu(world, opponent);
                }
                return self.finish_on_feet(world, opponent);
            }
            return Ok(());
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
        } else if self.pose_mark() == 0 || !self.bite(world, opponent)? {
            self.advance_pose(program)?;
            return self.go_to_bitten(program, opponent);
        }
        self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
        let (speed, gravity) = BITE_LEAP;
        self.velocity = (self.mirrored(speed.0), speed.1);
        self.deceleration = (0, gravity);
        self.show_reworked(world, ReworkedAction::Bite, 1)
    }

    /// Honda's throw that ends with him over the opponent (`0x3E6A4`).
    fn advance_new_oicho(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            // Holding away, the opponent goes to the other side.
            if world.buttons.mirrored & input::RIGHT == 0 {
                self.opponent_at_right = !self.opponent_at_right;
                self.faces_right = !self.faces_right;
            }
            return self.show(world.program, Action::Punch, self.variant);
        }
        if phase == ThrowPhase::Hold && self.reaches_mark(world) {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
            let damage = by_game(world.program, OICHO_DAMAGE, revised::THROW_DAMAGE);
            self.release(world, opponent, !self.faces_right, damage, Toss::Normal)?;
            self.say(world, SLAP_SOUND);
        } else if phase != ThrowPhase::Hold && self.pose.flags == 0x8000 {
            self.faces_right = !self.faces_right;
            self.move_pixels(self.mirrored(-OICHO_STEP));
            return self.start_standing(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Honda's hug and knees (`0x3E72A`), which go on until the opponent gets away.
    pub(super) fn advance_new_hug(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            let action = if self.kick { Action::Kick } else { Action::Punch };
            self.show(world.program, action, self.variant)?;
            self.start_hold(world)?;
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
        } else {
            let (x, y) = if self.pose_mark() == 2 { HUG_SPARK } else { KNEE_SPARK };
            let sound = if world.program.is_super() { orders::HELD } else { SLAP_SOUND };
            let spark = (2, (self.mirrored(x), y), sound);
            let mut damage = self.kit().hold_damage;
            if world.program.is_super() {
                damage[0] = SUPER_HUG_DAMAGE;
            }
            if self.pose_mark() == 0 || !self.hurt_held(world, opponent, spark, damage)? {
                return self.advance_pose(world.program);
            }
        }
        self.finish_attack(world, opponent)
    }

    /// Advances the special moves of both (`0x3F38A`, `0x3E820`).
    pub(super) fn advance_reworked_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            if self.hitstop > 0 {
                self.numbered.has_hit = true;
                return Ok(());
            }
        }
        if self.numbered.pause > 0 {
            self.numbered.pause -= 1;
            return Ok(());
        }
        match (kind, self.is_blanka()) {
            (Special::Rush, true) => self.advance_new_roll(world, opponent),
            (Special::Rush, false) if self.cpu.plays && world.program.is_super() => {
                self.revised_headbutt_cpu(world, opponent)
            }
            (Special::Rush, false) => self.advance_new_headbutt(world, opponent),
            _ if self.cpu.plays && world.program.is_super() => self.rapid_cpu(world, opponent),
            _ => self.advance_rapid(world, opponent),
        }
    }

    fn start_rushing(&mut self, world: &World) -> Result<(), DataError> {
        let strength = self.numbered.strength;
        self.velocity.0 = self.mirrored(-RUSH_SPEEDS[usize::from(strength)]);
        self.show_reworked(world, ReworkedAction::Rush, strength)
    }

    pub(super) fn is_at_edge(&self) -> bool {
        self.edge() == Some(if self.faces_right { Wall::Right } else { Wall::Left })
    }

    /// Blanka's roll (`0x3F3AE`). It goes back only if it hits.
    fn advance_new_roll(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        const FLIES: u8 = 8;
        if self.numbered.phase == 0 {
            let strength = self.numbered.strength;
            // The original draws a number for a check against copies.
            world.rng.next();
            self.start_rushing(world)?;
            if strength == 2 {
                self.say(world, ROLL_SOUND);
            }
            (self.airborne, self.velocity.1) = (true, 0);
            self.y &= !0xFFFF;
            self.numbered.phase = 4;
            self.count_special();
            self.numbered.timer = ROLL_STEPS[usize::from(strength)];
        } else if self.numbered.phase == FLIES {
            self.move_in_air();
            if self.touches_ground() {
                return self.end_new_roll(world, opponent);
            }
        } else if !self.numbered.has_hit {
            self.numbered.timer = self.numbered.timer.wrapping_sub(1);
            if self.is_at_edge() || world.contact.touching || self.numbered.timer == 0 {
                return self.end_new_roll(world, opponent);
            }
        }
        let flies = self.numbered.phase == FLIES;
        if !flies && self.numbered.has_hit {
            // The rest of a pixel is lost.
            (self.x, self.y) = (self.x & !0xFFFF, self.y & !0xFFFF);
            self.rebound();
            return Ok(());
        }
        if self.pose_mark() != 0 && self.timer == 1 {
            self.say(world, orders::SWING + 1);
        }
        self.advance_pose(world.program)?;
        if !flies {
            self.keep_moving();
        }
        Ok(())
    }

    fn end_new_roll(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.say(world, orders::LAND);
        self.velocity.0 = 0;
        self.numbered.has_hit = false;
        self.finish_on_feet(world, opponent)
    }

    /// Honda's headbutt (`0x3E854`).
    fn advance_new_headbutt(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let has_hit = self.numbered.has_hit;
        match self.numbered.phase {
            phase @ (0 | 2) => {
                if phase == 0 {
                    self.numbered.phase = 2;
                    self.numbered.has_hit = false;
                    self.start_rushing(world)?;
                } else if has_hit {
                    self.rebound_from_headbutt();
                    self.numbered.phase = 8;
                    return Ok(());
                }
                if self.pose_mark() == 1 {
                    (self.numbered.phase, self.numbered.timer) = (4, HEADBUTT_STEPS[0]);
                    self.count_special();
                    self.charges[0] = Default::default();
                    self.velocity.1 = 0;
                    self.numbered.has_hit = false;
                    self.airborne = true;
                    self.say(world, HEADBUTT_SOUND);
                }
                return self.advance_pose(program);
            }
            4 if has_hit => self.numbered.phase = 6,
            4 => {
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    let weak = program.is_super() && self.numbered.strength == 0;
                    self.numbered.phase = 6;
                    self.numbered.timer = if weak { WEAK_HEADBUTT } else { HEADBUTT_STEPS[1] };
                }
                self.keep_moving();
            }
            6 if has_hit || (!self.is_at_edge() && world.contact.touching) => {
                self.rebound_from_headbutt();
                self.numbered.phase = 8;
            }
            6 => {
                let ends = self.is_at_edge() || {
                    self.numbered.timer = self.numbered.timer.wrapping_sub(1);
                    self.numbered.timer == 0
                };
                if ends {
                    self.numbered.phase = 10;
                }
                self.keep_moving();
            }
            8 => {
                self.move_in_air();
                if self.pose_mark() == 2 {
                    self.numbered.phase = 10;
                    self.say(world, orders::LAND);
                    if program.is_super() {
                        return Ok(());
                    }
                }
                return self.advance_pose(program);
            }
            _ => {
                self.airborne = false;
                if !self.animation_ended() {
                    return self.advance_pose(program);
                }
                self.velocity.0 = 0;
                self.numbered.has_hit = false;
                return self.finish_attack(world, opponent);
            }
        }
        Ok(())
    }

    /// Blanka's electricity and Honda's slaps (`0x3F54E`, `0x3E996`).
    fn advance_rapid(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let blanka = self.is_blanka();
        let action = if blanka { ReworkedAction::Electricity } else { SLAPS };
        let marked = self.pose.flags >> 8 != 0;
        match self.numbered.phase {
            phase @ (0 | 2) => {
                if phase == 0 {
                    self.numbered.phase = 2;
                    self.show_reworked(world, action, self.numbered.strength)?;
                }
                if self.pose.flags >> 8 == 0 {
                    return self.go_on_rapid(world);
                }
                (self.numbered.phase, self.numbered.timer) = (4, RAPID_STEPS);
                if blanka {
                    self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
                }
                self.count_special();
            }
            4 => {}
            _ if blanka => {
                self.numbered.timer -= 1;
                if self.numbered.timer == 0 {
                    self.say(world, ELECTRICITY_SOUND);
                    return self.finish_rapid(world, opponent);
                }
                return self.go_on_rapid(world);
            }
            _ if marked => return self.finish_rapid(world, opponent),
            _ => return self.advance_pose(world.program),
        }
        let slaps = if world.program.is_super() {
            self.pose.flags == SUPER_SLAP_MARK && self.timer == 1
        } else {
            self.pose.flags & 0x8000 != 0
        };
        if !blanka && slaps {
            self.say(world, SLAP_SOUND);
        }
        let mut ends = world.time_over || world.outcome.is_some();
        if !ends {
            if self.loses_floor() {
                if blanka {
                    self.say(world, ELECTRICITY_SOUND);
                }
                return self.drop_down(world);
            }
            if blanka {
                self.faces_right = self.opponent_at_right;
            }
            let pressed =
                |&strength: &u8| world.buttons.pressed & input::attack(false, strength) != 0;
            let strength = (0..3)
                .find(pressed)
                .filter(|&strength| RAPID_LEFT[usize::from(strength)] < self.numbered.timer);
            if let Some(strength) = strength {
                self.numbered.timer = RAPID_STEPS;
                if strength != self.numbered.strength {
                    // It goes on from the matching pose of the other one.
                    self.numbered.strength = strength;
                    let offset = u32::from(self.pose.flags & 0x1FF);
                    return self.show_entry_from(
                        world.program,
                        2 * action as u16,
                        strength,
                        offset,
                    );
                }
            } else {
                self.numbered.timer -= 1;
                ends = self.numbered.timer == 0;
            }
        }
        if ends {
            (self.numbered.phase, self.numbered.timer) = (6, 1);
            if !blanka {
                return self.show_reworked(world, action, 3 + self.numbered.strength);
            }
        }
        self.go_on_rapid(world)
    }

    fn finish_rapid(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.end_revised(world, opponent);
        }
        self.finish_attack(world, opponent)
    }

    fn go_on_rapid(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.is_blanka() {
            self.numbered.sound_timer = self.numbered.sound_timer.wrapping_sub(1);
            if self.numbered.sound_timer == 0 {
                self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
                self.say(world, ELECTRICITY_SOUND);
            }
        } else if self.numbered.phase == 4 {
            let to_right = match world.buttons.held & input::DIRECTIONS {
                input::LEFT => Some(false),
                input::RIGHT => Some(true),
                _ => None,
            };
            self.numbered.slides = to_right;
            if let Some(to_right) = to_right {
                let (ahead, back) = SLAP_SPEEDS;
                let speed = if to_right == self.faces_right { ahead } else { back };
                self.x += if to_right { speed } else { -speed };
            }
        }
        self.advance_pose(world.program)
    }

    pub(super) fn show_reworked_victory(
        &mut self,
        world: &mut World,
        wins: usize,
    ) -> Result<(), DataError> {
        let second = SECOND_POSE[wins] >> (world.rng.next() % 16) & 1;
        self.show_reworked(world, ReworkedAction::Victory, second as u8)
    }
}
