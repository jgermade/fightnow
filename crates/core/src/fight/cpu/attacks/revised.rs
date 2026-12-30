//! The attacks of the computer in *Super Street Fighter II* (`0x8228C` and on). The original has a
//! copy of the code of each character for it, so here the moves are those of a person, asked for
//! in another way. What is here is what those copies do not say as the first ones.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, KEN, Special, SpecialPhase, State,
        fighter::{Action, Style},
        honda::SLAP_SOUND,
        input,
        motion::Buttons,
        revised::FAR_AGAIN,
        reworked::{
            ELECTRICITY_SOUND, ELECTRICITY_SOUND_STEPS, HEADBUTT_SOUND, RUSH_SPEEDS,
            ReworkedAction, SLAPS,
        },
    },
    rom::Program,
    sound::orders,
};

/// Steps left when the round ends.
const LAST_ELECTRICITY: u8 = 20;

/// And from which Dhalsim falls with an attack.
const FALL_HEIGHT: i16 = 0x68;
/// Steps of the headbutt of E. Honda.
const HEADBUTT_STEPS: u8 = 40;

/// Height from which Ryu can turn in the air. Ken can always do it.
const SPIN_HEIGHT: i16 = 0x38;
/// The same for Chun-Li.
const AIR_SPIN_HEIGHT: i16 = 0x7C;

/// The special move that each number asks for, by character.
fn special(style: Style, kind: u8, red: bool) -> Option<Special> {
    use Special::*;
    let moves: &[Special] = match style {
        Style::Ryu if red => &[RedFireball, HurricaneKick, DragonPunch, HurricaneKick],
        Style::Ryu => &[Fireball, HurricaneKick, DragonPunch, HurricaneKick],
        Style::Honda => &[Rapid, Rush, SumoSmash],
        Style::Blanka => &[Rapid, Rush, BackRoll, VerticalRoll],
        Style::Guile => &[SonicBoom, FlashKick],
        Style::ChunLi => &[SpinningKick, LightningKick, Kikoken, SpinningKick],
        Style::Zangief => &[Lariat, Piledriver, QuickLariat, Suplex],
        // The one between them does nothing.
        Style::Dhalsim => &[YogaFire, YogaFlame, YogaFlame, Teleport],
        Style::Bison => &[PsychoCrusher, HeadStomp, ScissorKick, ScissorKick, DevilReverse],
        Style::Sagat => &[HighTiger, LowTiger, TigerUppercut, TigerKnee],
        Style::Balrog => &[TurnPunch, DashPunch, DashUppercut, DashUppercut, BuffaloHeadbutt],
        Style::Vega => &[RollingClaw, WallDive, WallDive, BackFlip, WallDive, SkyClaw, ShortFlip],
        Style::Cammy => &[CannonDrill, CannonSpike, SpinKnuckle],
        Style::Hawk => &[CondorSpire, StormHammer, CondorDive],
        Style::FeiLong => &[RekkaKen, FlameKick, FlameKick, FlameKick, FlameKick],
        Style::DeeJay => &[MaxOut, DreadKicks, MachineGun, DreadKicks, MaxOut, MaxOut],
    };
    moves.get(usize::from(kind / 2)).copied()
}

/// Where who throws looks: whether it is where the opponent will go, and not the other way.
fn looks_there(style: Style, kick: bool, variant: u8) -> Option<bool> {
    match style {
        Style::Ryu | Style::Bison | Style::Sagat | Style::Vega | Style::FeiLong => Some(false),
        Style::Honda if !kick && variant == 3 => Some(false),
        Style::Cammy => Some(kick),
        Style::DeeJay => Some(!kick),
        _ => None,
    }
}

fn side(to_right: bool) -> u16 {
    if to_right { input::RIGHT } else { input::LEFT }
}

impl Fighter {
    /// The stick, as a person would hold it to do what the orders ask for.
    pub(in crate::fight::cpu) fn hold_stick(&self, world: &mut World) {
        if !world.program.is_super() {
            return;
        }
        let asked = self.cpu.plan.attack;
        let style = self.character.style;
        let mut held = 0;
        match self.state {
            State::Attack { kind: Attack::Throw(_) | Attack::AirThrow(_), .. } => {
                let inverted = self.airborne && matches!(style, Style::Cammy | Style::Zangief);
                held = side(asked.to_right != inverted);
            }
            State::Special { kind: Special::Lariat | Special::QuickLariat, .. }
                if asked.steps != 0 =>
            {
                held = side(((asked.steps as i8) > 0) == self.faces_right);
            }
            State::Special { kind: Special::Piledriver, .. } => held = side(asked.to_right),
            _ => {}
        }
        // Turned like this, nobody changes the side of the opponent.
        let turned = matches!(style, Style::FeiLong | Style::Hawk);
        let mirrored = if turned { input::LEFT } else { input::RIGHT };
        world.buttons = Buttons { held, mirrored, ..Buttons::default() };
    }

    /// The damage of a throw of the computer, when it is not that of a person.
    pub(in crate::fight) fn damage_as_computer(&self) -> Option<u8> {
        let flies = matches!(self.state, State::Attack { kind: Attack::AirThrow(_), .. });
        let ken = self.character.index == KEN.index;
        match self.character.style {
            Style::ChunLi | Style::Cammy if flies => Some(0x0E),
            Style::ChunLi | Style::Bison => Some(0x0D),
            Style::Honda if self.variant == 3 && !self.kick => Some(0x0D),
            Style::Ryu if ken && self.kick => Some(0x0D),
            _ => None,
        }
    }

    /// Advances an attack from the ground.
    pub(super) fn revised_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.feel_hit();
            return Ok(());
        }
        let asked = self.cpu.plan.attack;
        if started || matches!(kind, Attack::Throw(_) | Attack::AirThrow(_) | Attack::Stomp) {
            return self.advance_revised_attack(world, opponent, kind, started);
        }
        self.strength = asked.strength / 2;
        if asked.is_special {
            return self.start_asked_special(world, opponent);
        }
        self.kick = asked.kind != 0;
        self.choose_button(world, opponent, kind == Attack::Crouching)
    }

    /// Chooses the attack of a button and shows it.
    fn choose_button(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        crouching: bool,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let style = self.character.style;
        self.hold_stick(world);
        world.buttons.pressed = input::attack(self.kick, self.strength);
        // She forgets that her kicks have others.
        let aims = asked.near && !(style == Style::ChunLi && self.kick);
        world.buttons.held = if aims { side(asked.to_right) } else { 0 };
        if crouching {
            self.revised_crouching(world, opponent)?;
        } else {
            self.revised_standing(world, opponent)?;
        }
        world.buttons.pressed = 0;
        let State::Attack { kind, .. } = self.state else { return Ok(()) };
        if matches!(kind, Attack::Throw(_)) {
            if let Some(there) = looks_there(style, self.kick, self.variant) {
                self.faces_right = asked.to_right == there;
            }
        } else if style == Style::Ryu && !crouching && self.strength == 2 {
            // The original shows the punch for the kick too.
            self.kick = false;
        }
        if matches!(kind, Attack::Throw(_))
            && (style == Style::Blanka || style == Style::Honda && !self.is_oicho())
        {
            // What goes on for some time only starts in the next turn (`0x74100`).
            return Ok(());
        }
        // Crouching, Balrog shows a punch for a kick, and the other way.
        let is_swapped = style == Style::Balrog && crouching;
        self.kick ^= is_swapped;
        self.advance_revised_attack(world, opponent, kind, false)?;
        self.kick ^= is_swapped;
        if style == Style::Vega && matches!(kind, Attack::Throw(_)) {
            // He shows it again in the next step.
            self.state = State::Attack { kind, started: false };
        }
        let slides = style == Style::DeeJay && self.kick && self.strength == 2;
        let in_step = match style {
            Style::Guile | Style::Balrog => true,
            Style::Dhalsim => {
                !matches!(self.state, State::Attack { kind: Attack::Throw(_), .. })
                    && !self.slides()
            }
            Style::Ryu | Style::Hawk | Style::FeiLong | Style::DeeJay => crouching && !slides,
            _ => false,
        };
        if in_step {
            self.advance_pose(world.program)?;
        } else if style == Style::FeiLong && self.kick && self.variant == 7 {
            // His kick with a hop goes on in the same step (`0x8B5CC`).
            self.advance_revised_attack(world, opponent, kind, true)?;
        }
        Ok(())
    }

    /// Starts an attack again before it ends, or does something else. Returns false if it goes
    /// on.
    pub(in crate::fight) fn repeat_as_computer(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<bool, DataError> {
        let style = self.character.style;
        let crouching = kind == Attack::Crouching;
        let weak = self.strength == 0;
        let can = match style {
            Style::Honda | Style::Blanka | Style::Dhalsim => false,
            Style::Guile | Style::Balrog => weak,
            Style::ChunLi => weak && (!crouching || self.kick),
            Style::Zangief => weak && (!self.kick || crouching),
            _ => true,
        };
        if !can || self.pose_mark() == 0 || !self.repeats(world, opponent)? {
            return Ok(false);
        }
        if self.leave_repeated(world, opponent)? {
            return Ok(true);
        }
        self.kick = self.cpu.plan.attack.kind != 0;
        if style == Style::Guile && crouching {
            if !self.kick {
                self.state = State::Attack { kind, started: false };
                return Ok(false);
            }
            // It becomes the punch, by mistake.
            self.kick = world.program.fixes();
        }
        let before = self.variant;
        self.choose_button(world, opponent, crouching)?;
        if style == Style::Cammy && !crouching {
            if self.kick && self.variant == 1 {
                self.variant = FAR_AGAIN;
                self.show_entry(world.program, 2 * Action::Kick as u16, self.variant)?;
            } else if !self.kick || self.variant == before {
                self.timer = 1;
                self.advance_pose(world.program)?;
            }
        }
        Ok(true)
    }

    fn start_asked_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let style = self.character.style;
        let strength = self.strength;
        let red = asked.steps != 0 && self.character.index != KEN.index;
        let Some(kind) = special(style, asked.kind, red) else {
            return self.end_cpu_attack(world, opponent);
        };
        (self.airborne, self.revised.in_air) = (false, false);
        match style {
            Style::Ryu => self.start_revised_special(kind, strength),
            Style::Honda | Style::Blanka => self.start_reworked_special(kind, strength),
            Style::Guile => self.start_charged(world, kind, strength),
            Style::ChunLi => {
                let flies = asked.kind == 6;
                self.start_kicks(world.program, kind, if flies { 2 } else { strength })?;
                if kind == Special::LightningKick {
                    world.rng.next();
                    self.chun_li.timer = asked.steps as i8;
                    return Ok(());
                }
            }
            Style::Zangief => {
                self.start_grapple(world, opponent, kind, strength)?;
                if self.zangief.grapple.misses && kind == Special::Piledriver && asked.steps == 0 {
                    return self.end_cpu_attack(world, opponent);
                }
            }
            Style::Dhalsim => {
                self.start_dhalsim_special(kind);
                self.attacking = true;
                self.dhalsim.teleport.place = strength;
            }
            Style::Bison | Style::Sagat | Style::Balrog | Style::Vega => {
                self.start_boss_special(kind, strength);
                self.chosen.level = asked.steps & 7;
            }
            Style::Hawk if kind == Special::StormHammer => {
                if !self.start_hammer(world, opponent, strength)? {
                    return self.end_cpu_attack(world, opponent);
                }
            }
            _ => self.start_challenger_special(kind, strength),
        }
        self.hold_stick(world);
        self.advance_special(world, opponent, kind, SpecialPhase::Start)
    }

    /// The slaps of E. Honda and the electricity of Blanka, which last what the orders say
    /// (`0x832C4` and `0x83CF4`).
    pub(in crate::fight) fn rapid_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        const LAST: u8 = 0xFF;
        let program = world.program;
        let asked = self.cpu.plan.attack;
        let strength = self.numbered.strength;
        let slaps = self.character.style == Style::Honda;
        let action = 2 * if slaps { SLAPS } else { ReworkedAction::Electricity } as u16;
        if self.numbered.phase == 0 {
            (self.numbered.phase, self.numbered.timer) = (2, asked.steps);
            if slaps {
                let drift = match asked.combination as i8 {
                    0 => 0,
                    1.. => 0x1_2000,
                    _ => -0xA000,
                };
                self.revised.drift = if self.faces_right { drift } else { -drift };
            } else {
                self.numbered.sound_timer = 1;
            }
            self.show_entry(program, action, strength)?;
            if !slaps {
                return Ok(());
            }
        }
        if slaps && self.numbered.phase == LAST {
            if self.pose.flags >> 8 == 0x80 {
                return self.end_as_computer(world, opponent);
            }
            return self.advance_pose(program);
        } else if slaps {
            let drift = self.revised.drift;
            // The original forgets the side: his legs always go to the right.
            self.numbered.slides = (drift != 0).then_some(drift > 0 || !program.fixes());
            self.x += drift;
            self.numbered.timer = self.numbered.timer.wrapping_sub(1);
            if world.outcome.is_some() || self.numbered.timer == 0 {
                self.numbered.phase = LAST;
                return self.show_entry(program, action, 3 + strength).map(drop);
            }
            if self.pose.flags == 0x7048 && self.timer == 1 {
                self.say(world, SLAP_SOUND);
            }
            return self.advance_pose(program);
        }
        self.faces_right = self.opponent_at_right;
        self.numbered.timer = self.numbered.timer.wrapping_sub(1);
        if self.numbered.timer == 0 {
            // It stands even if it was crouching.
            self.forget_attack();
            return self.stand_again(world, opponent);
        }
        if self.numbered.phase == 2 && world.outcome.is_some() {
            (self.numbered.phase, self.numbered.timer) = (LAST, LAST_ELECTRICITY);
        }
        self.numbered.sound_timer -= 1;
        if self.numbered.sound_timer == 0 {
            self.numbered.sound_timer = ELECTRICITY_SOUND_STEPS;
            self.say(world, ELECTRICITY_SOUND);
        }
        self.advance_pose(program)
    }

    /// The headbutt of E. Honda (`0x8338E`).
    pub(in crate::fight) fn revised_headbutt_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let has_hit = core::mem::take(&mut self.numbered.has_hit);
        match self.numbered.phase {
            0 => {
                self.numbered.phase = 2;
                let strength = self.numbered.strength;
                self.velocity = (self.towards(RUSH_SPEEDS[usize::from(strength)]), 0);
                let action = 2 * ReworkedAction::Rush as u16;
                self.show_entry(program, action, strength)?;
                // The next part comes in this same step.
                return self.revised_headbutt_cpu(world, opponent);
            }
            2 if has_hit => {
                self.numbered.phase = 10;
                return Ok(());
            }
            2 => {
                if self.pose_mark() != 0 {
                    (self.numbered.phase, self.numbered.timer) = (4, HEADBUTT_STEPS);
                    self.velocity.1 = 0;
                    self.airborne = true;
                    self.say(world, HEADBUTT_SOUND);
                }
            }
            4 if has_hit || world.contact.touching => {
                self.numbered.phase = 8;
                self.velocity = (-self.towards(0x400), 0);
                self.deceleration = (-0x20, 0);
                return Ok(());
            }
            4 => {
                self.numbered.timer -= 1;
                if self.is_at_edge() || self.numbered.timer == 0 {
                    self.numbered.phase = 10;
                    self.velocity.0 = 0;
                }
                self.keep_moving();
                return Ok(());
            }
            8 => {
                self.move_in_air();
                if self.pose_mark() == 2 {
                    self.numbered.phase = 10;
                    self.say(world, orders::LAND);
                }
            }
            _ => {
                self.airborne = false;
                if self.pose.flags & 0x8000 != 0 {
                    self.velocity.0 = 0;
                    return self.end_as_computer(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// Attacks in the air.
    pub(super) fn revised_cpu_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let strongest = self.strength == 2;
        let height = self.pixel_y();
        if asked.variant && self.kick {
            let ken = self.character.index == KEN.index;
            match self.character.style {
                Style::Ryu if ken || height >= SPIN_HEIGHT => {
                    self.start_revised_special(Special::HurricaneKick, self.strength);
                    return Ok(());
                }
                Style::ChunLi if strongest && height >= AIR_SPIN_HEIGHT => {
                    self.revised.in_air = true;
                    return self.start_kicks(world.program, Special::SpinningKick, self.strength);
                }
                _ => {}
            }
        }
        self.hold_stick(world);
        world.buttons.pressed = input::attack(self.kick, self.strength);
        if asked.near {
            world.buttons.held = side(asked.to_right);
        }
        if self.character.style == Style::Dhalsim {
            // He falls with the strongest ones, if he is high enough.
            let falls = strongest && height >= FALL_HEIGHT;
            world.buttons.held = if falls { input::DOWN } else { 0 };
        } else if asked.variant || self.character.style == Style::Hawk && !asked.near {
            world.buttons.held |= input::UP | input::DOWN;
        }
        self.revised_in_air(world, opponent)?;
        world.buttons = Buttons::default();
        if self.character.style == Style::Dhalsim
            && let State::Attack { kind: Attack::Stomp, .. } = self.state
        {
            // He starts to fall in this step.
            self.hop = 0;
            self.state = State::Attack { kind: Attack::Stomp, started: true };
            let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
            self.show(world.program, action, self.variant)?;
        }
        Ok(())
    }

    /// Whether what ends is an attack of its own. After the others it thinks again.
    pub(in crate::fight) fn ends_as_computer(&self, program: &Program) -> bool {
        program.is_super() && matches!(self.state, State::Attack { .. } | State::Special { .. })
    }

    /// The end of an attack: it goes on with the next order.
    pub(in crate::fight) fn end_as_computer(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.forget_attack();
        let is_special = matches!(self.state, State::Special { .. });
        let threw_in_air = matches!(self.state, State::Attack { kind: Attack::AirThrow(_), .. });
        if is_special || threw_in_air {
            // It may have started in a jump.
            self.cpu.stop_jumping();
        }
        // Blanka always stands after his (`0x83AA8`).
        let stands = is_special && self.character.style == Style::Blanka;
        // And Bison crouches after a scissor kick (`0x87CAE`).
        let crouches = matches!(self.state, State::Special { kind: Special::ScissorKick, .. });
        if self.pose.crouched && !stands || crouches {
            self.crouch_again(world, opponent)
        } else {
            self.stand_again(world, opponent)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::{BLANKA, CAMMY, CHUN_LI, DEE_JAY, RYU, ThrowPhase, VEGA};

    /// Who plays as the computer, in the middle of a throw.
    fn holder(who: crate::fight::Character, kick: bool) -> Fighter {
        let mut fighter = Fighter::ready(who, 100, true);
        fighter.cpu.plays = true;
        fighter.kick = kick;
        fighter.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
        fighter
    }

    #[test]
    fn the_numbers_of_the_orders_choose_the_special_moves() {
        assert_eq!(special(Style::Ryu, 0, false), Some(Special::Fireball));
        assert_eq!(special(Style::Ryu, 0, true), Some(Special::RedFireball));
        assert_eq!(special(Style::Zangief, 6, false), Some(Special::Suplex));
        assert_eq!(special(Style::DeeJay, 10, false), Some(Special::MaxOut));
        // After the last one there is nothing.
        assert_eq!(special(Style::Guile, 4, false), None);
    }

    #[test]
    fn some_look_where_they_throw_and_others_the_other_way() {
        let looks = [
            looks_there(Style::Vega, false, 0),
            looks_there(Style::Cammy, true, 0),
            looks_there(Style::DeeJay, true, 0),
            looks_there(Style::Honda, false, 3),
            looks_there(Style::Honda, true, 3),
        ];
        assert_eq!(looks, [Some(false), Some(true), Some(false), Some(false), None]);
    }

    #[test]
    fn some_throws_of_the_computer_hurt_in_another_way() {
        let damage = |who, kick| holder(who, kick).damage_as_computer();
        assert_eq!((damage(CHUN_LI, false), damage(RYU, true)), (Some(0x0D), None));
        assert_eq!((damage(KEN, true), damage(KEN, false)), (Some(0x0D), None));
        let mut cammy = holder(CAMMY, false);
        assert_eq!(cammy.damage_as_computer(), None);
        let kind = Attack::AirThrow(crate::fight::AirThrowPhase::Hold);
        cammy.state = State::Attack { kind, started: true };
        assert_eq!(cammy.damage_as_computer(), Some(0x0E));
    }

    #[test]
    fn only_the_attacks_of_super_end_like_those_of_the_computer() {
        let revised = Program::super_game(alloc::vec![]);
        let mut vega = holder(VEGA, false);
        assert!(vega.ends_as_computer(&revised));
        assert!(!vega.ends_as_computer(&Program::new(alloc::vec![])));
        vega.state = State::Stand;
        assert!(!vega.ends_as_computer(&revised));
    }

    #[test]
    fn who_needs_their_projectile_waits_for_it() {
        let needs = |who, kind| holder(who, false).needs_projectile(kind);
        assert_eq!([needs(RYU, 0), needs(RYU, 2)], [true, false]);
        assert_eq!([needs(CHUN_LI, 0), needs(CHUN_LI, 4)], [false, true]);
        assert_eq!([needs(DEE_JAY, 0), needs(BLANKA, 0)], [true, false]);
    }
}
