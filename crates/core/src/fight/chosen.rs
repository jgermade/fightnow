//! The four bosses when a person plays with them, which is only possible in *Champion Edition*.
//!
//! What they do in the same way as the computer is with [its attacks](super::cpu).

mod bison;
mod vega;

use super::{
    Attack, Fighter, Special, SpecialPhase, State, ThrowPhase, World,
    attack::Area,
    chun_li::ChargedMove,
    cpu::attacks::bosses::{KNEE, SHOUT, TIGER, UPPERCUT, UPPERCUT_SPEEDS},
    fighter::Style,
    hurt::Toss,
    input,
    motion::{Readiness, Shape},
    revised::Place,
};
use crate::rom::{Program, Table};
use crate::{DataError, sound::orders};

/// How far each one reaches to hold the opponent.
const BISON_AREA: Area = [-26, 53, 26, 16];
const AREA: Area = [-24, 53, 24, 16];
const BALROG_AREA: Area = [-32, 53, 32, 16];
const THROW_DAMAGE: u8 = 0x0D;
/// Distances from which the attacks of Balrog of each strength are the far ones.
const FAR: [u16; 2] = [0x1F, 0x29];
/// Variants of his punches that hold.
const HEADBUTTS: u8 = 5;
/// Where Bison (`+ 2`), Sagat and Vega have those that throw, by strength.
const THROWS: u8 = 2;
const SLAM_SHOUT: u16 = 0x46;
/// How long three buttons have to be held for the turn punch.
const TURN_CHARGE: u8 = 30;
/// Steps for pressing away twice.
const TAP_STEPS: u8 = 20;

/// Steps that the direction has to be held.
const CHARGE: u8 = 60;
const BALROG_CHARGE: u8 = 40;
const SCISSORS_CHARGE: u8 = 93;

/// By strength.
const KNEE_SPEEDS: [(i16, i16); 3] = [(0x900, 0xB00), (0x880, 0xC00), (0x800, 0xD00)];
const KNEE_GRAVITY: i16 = 0x1A0;

/// The movements of Sagat, in the order in which they are checked.
const TIGER_SHAPES: [Shape; 4] = [
    Shape {
        special: Special::TigerUppercut,
        directions: &[2, 4, 6],
        buttons: input::PUNCHES,
        waits: Table::champion(0x4_450C),
        fixed_end: false,
    },
    Shape {
        special: Special::TigerKnee,
        directions: &[4, 2, 0xA],
        buttons: input::KICKS,
        waits: Table::champion(0x4_454C),
        fixed_end: false,
    },
    Shape {
        special: Special::LowTiger,
        directions: &[4, 6, 2],
        buttons: input::KICKS,
        waits: Table::champion(0x4_452C),
        fixed_end: false,
    },
    Shape {
        special: Special::HighTiger,
        directions: &[4, 6, 2],
        buttons: input::PUNCHES,
        waits: Table::champion(0x4_44EC),
        fixed_end: false,
    },
];

pub(super) const fn charged(
    slot: usize,
    steps: u8,
    waits: Table,
    kick: bool,
    kind: Special,
) -> ChargedMove {
    let buttons = if kick { input::KICKS } else { input::PUNCHES };
    ChargedMove { slot, steps, buttons, waits, kind }
}

const BALROG_CHARGES: [ChargedMove; 2] = [
    charged(0, BALROG_CHARGE, Table::champion(0x4_4C7E), false, Special::DashPunch),
    charged(1, BALROG_CHARGE, Table::champion(0x4_4DD2), true, Special::DashUppercut),
];
const BISON_CHARGES: [ChargedMove; 3] = [
    charged(0, CHARGE, Table::champion(0x4_3514), false, Special::PsychoCrusher),
    charged(1, SCISSORS_CHARGE, Table::champion(0x4_3668), true, Special::ScissorKick),
    charged(2, CHARGE, Table::champion(0x4_37C8), true, Special::HeadStomp),
];
const VEGA_CHARGES: [ChargedMove; 2] = [
    charged(0, CHARGE, Table::champion(0x4_5688), false, Special::RollingClaw),
    charged(1, CHARGE, Table::champion(0x4_5884), true, Special::WallDive),
];

/// What the original keeps of the buttons and the stick for them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Chosen {
    /// The attack starts again with its button.
    repeats: bool,
    /// Which button. The original forgets to change it for one of the kicks.
    again: u16,
    /// For three punches and three kicks held: steps left, and what is next.
    pub(super) turns: [(TurnPhase, u8); 2],
    /// In *Super Street Fighter II*, steps that they have been held, and how strong the punch is.
    pub(super) held: [u16; 2],
    pub(super) level: u8,
    /// Steps left for the second press.
    tap: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum TurnPhase {
    #[default]
    Idle,
    Holding,
    Charged,
}

impl Fighter {
    /// Follows the stick and the buttons (`0x44B88`, `0x43412` and `0x45586`).
    pub(super) fn follow_boss(&mut self, world: &mut World) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.follow_revised_boss(world);
        }
        let stick = world.buttons.mirrored & input::DIRECTIONS;
        let away = (stick & input::RIGHT != 0, stick == input::LEFT);
        let down = (world.down(), world.up());
        match self.character.style {
            Style::Balrog => {
                for charged in &BALROG_CHARGES {
                    self.follow_champion_charge(world, away, charged)?;
                }
                self.follow_turn_punch(world, input::PUNCHES)?;
                self.follow_turn_punch(world, input::KICKS)?;
            }
            Style::Bison => {
                for charged in &BISON_CHARGES[..2] {
                    self.follow_champion_charge(world, away, charged)?;
                }
                if world.perfect.is_none() {
                    self.follow_champion_charge(world, down, &BISON_CHARGES[2])?;
                }
            }
            Style::Vega => {
                self.follow_champion_charge(world, away, &VEGA_CHARGES[0])?;
                self.follow_taps(world)?;
                if world.perfect.is_none() {
                    self.follow_champion_charge(world, down, &VEGA_CHARGES[1])?;
                }
            }
            _ => {
                if !self.scene_ended {
                    self.follow_motions(world, &TIGER_SHAPES, None)?;
                }
            }
        }
        Ok(())
    }

    /// Three buttons held for a while, and released (`0x44ED0`, `0x44F62`).
    fn follow_turn_punch(&mut self, world: &World, buttons: u16) -> Result<(), DataError> {
        let place = usize::from(buttons == input::KICKS);
        let holds = world.buttons.held & buttons == buttons;
        let (phase, wait) = &mut self.chosen.turns[place];
        match *phase {
            TurnPhase::Idle if holds => (*phase, *wait) = (TurnPhase::Holding, TURN_CHARGE),
            TurnPhase::Holding if holds => {
                *wait -= 1;
                if *wait == 0 {
                    *phase = TurnPhase::Charged;
                }
            }
            TurnPhase::Charged if holds => {}
            TurnPhase::Charged => {
                // After the one of the kicks the original forgets that of the punches.
                let starts = self.start_or_wait(world, Special::TurnPunch, 0)?;
                let place = if starts && !world.program.fixes() { 0 } else { place };
                self.chosen.turns[place].0 = TurnPhase::Idle;
            }
            _ => *phase = TurnPhase::Idle,
        }
        Ok(())
    }

    /// Away twice (`0x4577A`).
    fn follow_taps(&mut self, world: &World) -> Result<(), DataError> {
        let pressed = world.buttons.mirrored & !world.buttons.mirrored_last;
        if self.chosen.tap == 0 {
            if pressed & input::RIGHT != 0 {
                self.chosen.tap = TAP_STEPS;
            }
            return Ok(());
        }
        self.chosen.tap -= 1;
        if self.chosen.tap == 0 || pressed & input::LEFT != 0 {
            self.chosen.tap = 0;
        } else if pressed & input::RIGHT != 0 {
            self.chosen.tap = 0;
            self.start_or_wait(world, Special::BackFlip, 0)?;
        }
        Ok(())
    }

    pub(super) fn start_boss_special(&mut self, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.attacking = true;
        self.count_attack();
        self.count_special();
        self.kick = kind == Special::LowTiger;
        self.strength = strength;
        (self.boss.phase, self.boss.step, self.boss.special) = (0, 0, false);
        let charges = BALROG_CHARGES.iter().chain(&BISON_CHARGES).chain(&VEGA_CHARGES);
        if let Some(charged) = charges.into_iter().find(|charged| charged.kind == kind) {
            self.charges[charged.slot] = Default::default();
        } else if let Some(slot) = Self::revised_charge(kind) {
            self.charges[slot] = Default::default();
        }
    }

    /// Chooses an attack, standing, crouching or in the air. Returns false if there is none.
    pub(super) fn boss_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_boss_button(world) {
            return Ok(false);
        }
        if self.character.style == Style::Balrog {
            return self.balrog_standing(world, opponent);
        }
        if self.character.style == Style::Sagat {
            // For a check against copies.
            world.rng.next();
        }
        self.variant = self.strength;
        let aims = world.sideways() || world.up();
        let area = if self.character.style == Style::Bison { BISON_AREA } else { AREA };
        if self.strength > 0
            && !self.kick
            && aims
            && self.grab(opponent, world.program, area, false)?
        {
            self.variant += THROWS;
            let left = world.buttons.held & input::LEFT != 0;
            self.faces_right = left != (self.character.style == Style::Vega);
            match self.character.style {
                Style::Sagat | Style::Vega => self.say(world, SLAM_SHOUT),
                _ => {}
            }
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.say(world, orders::SWING + u16::from(self.strength));
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    /// `0x4505A`
    fn balrog_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        // Standing, his weak kick cannot be repeated.
        self.chosen.repeats = self.strength == 0 && !self.kick;
        self.chosen.again = input::LOW_PUNCH;
        if self.strength == 0 {
            self.variant = 0;
            self.say(world, orders::SWING);
            self.start_attack(Attack::Standing);
            return Ok(true);
        }
        let near = |far: u16| (world.distance as u16) < far;
        let strong = self.strength == 2;
        // His strong punch reaches less, and sounds like the other one.
        let far = strong != self.kick;
        let is_near = near(FAR[usize::from(!far)]);
        self.variant = match (far, is_near) {
            (true, true) => 1,
            (true, false) => 3,
            (false, true) => 2,
            (false, false) => 4,
        };
        let aims = world.sideways() || !strong && world.up();
        if !self.kick
            && is_near
            && aims
            && self.grab(opponent, world.program, BALROG_AREA, false)?
        {
            self.variant = HEADBUTTS + u8::from(strong);
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.say(world, orders::SWING + if far { 1 } else { 2 });
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    pub(super) fn boss_crouching(&mut self, world: &mut World) -> bool {
        if !self.read_boss_button(world) {
            return false;
        }
        self.variant = self.strength;
        self.say(world, orders::SWING + u16::from(self.strength));
        if self.character.style == Style::Balrog {
            self.chosen.repeats = self.strength == 0;
            if self.strength == 0 {
                self.chosen.again = input::attack(self.kick, 0);
            } else if self.kick && self.strength == 2 {
                // The kicks have the same list as the punches.
                self.variant = 3;
            }
        }
        self.start_attack(Attack::Crouching);
        true
    }

    pub(super) fn boss_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_boss_button(world) {
            return Ok(false);
        }
        if self.character.style == Style::Vega && self.throw_in_air(world, opponent)? {
            return Ok(true);
        }
        self.variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
        let action = self.boss_action(world.program, Place::Air);
        if self.character.style == Style::Vega {
            self.swing_with(world, action, self.variant, self.strength.into())?;
        } else {
            self.say(world, orders::SWING + u16::from(self.strength));
            self.show_entry(world.program, action, self.variant)?;
        }
        Ok(true)
    }

    fn read_boss_button(&mut self, world: &World) -> bool {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed != 0 {
            self.read_button(pressed);
            self.count_attack();
            (self.boss.phase, self.boss.step, self.boss.special) = (0, 0, false);
            self.chosen.repeats = false;
        }
        pressed != 0
    }

    /// The animation of the attacks of a kind.
    pub(super) fn boss_action(&self, program: &Program, place: Place) -> u16 {
        let actions = match self.character.style {
            Style::Balrog if program.is_super() => [[0x40, 0x42], [0x44, 0x46], [0x48, 0x4A]],
            Style::Sagat if program.is_super() => [[0x42, 0x44], [0x46, 0x4E], [0x52, 0x48]],
            Style::Vega if program.is_super() => [[0x44, 0x46], [0x48, 0x4A], [0x4C, 0x4E]],
            Style::Balrog => [[0x40, 0x42], [0x44, 0x44], [0x46, 0x46]],
            Style::Bison => [[0x44, 0x46], [0x48, 0x4A], [0x4C, 0x4E]],
            Style::Sagat => [[0x42, 0x44], [0x46, 0x4E], [0x48, 0x48]],
            _ => [[0x44, 0x44], [0x46, 0x48], [0x4A, 0x4A]],
        };
        // The computer jumps with the fist even when it asks for a kick (`0x887AE`).
        let fist = program.is_super()
            && self.cpu.plays
            && self.character.style == Style::Balrog
            && matches!(place, Place::Air);
        actions[place as usize][usize::from(self.kick && !fist)]
    }

    /// Advances an attack from the ground, or a throw (`0x45216`, `0x43A0C`, `0x447B2` and `0x45B06`).
    pub(super) fn advance_boss_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind, started: true };
        let crouching = kind == Attack::Crouching;
        let action = self
            .boss_action(world.program, if crouching { Place::Crouching } else { Place::Standing });
        let style = self.character.style;
        if !started {
            self.show_entry(world.program, action, self.variant)?;
            let strong = crouching && self.kick && self.strength == 2;
            match (kind, style) {
                (Attack::Throw(_), Style::Balrog) => {
                    return self.hold_with_headbutts(world, opponent, false);
                }
                (_, Style::Bison) if strong => self.boss.special = true,
                (_, Style::Vega) if strong => self.slide_with_kick(),
                _ => {}
            }
            return Ok(());
        }
        match (kind, style) {
            (Attack::Throw(_), Style::Balrog) => {
                return self.hold_with_headbutts(world, opponent, true);
            }
            (Attack::Throw(phase), Style::Bison) => {
                return self.advance_bison_throw(world, opponent, phase);
            }
            (Attack::Throw(phase), Style::Sagat) => {
                return self.throw_as_sagat(world, opponent, phase);
            }
            (Attack::Throw(ThrowPhase::Fall), _) => return self.new_throw_vega(world, opponent),
            (Attack::Throw(_), _) => return self.new_slam_vega(world, opponent),
            (_, Style::Bison) if self.boss.special => {
                return self.advance_new_slide(world, opponent);
            }
            (_, Style::Vega) if self.boss.special => {
                return self.advance_vega_slide(world, opponent);
            }
            _ => {}
        }
        // The weak punch of Bison does not look at how he ends.
        let repeats = if style == Style::Bison && !self.kick && self.variant == 0 {
            if self.animation_ended() {
                return self.end_cpu_attack(world, opponent);
            }
            input::LOW_PUNCH
        } else if self.chosen.repeats {
            self.chosen.again
        } else {
            0
        };
        if self.animation_ended() {
            return self.end_as_posed(world, opponent);
        }
        if self.pose_mark() != 0 && world.buttons.pressed & repeats != 0 {
            if self.leave_attack(world, opponent, kind)? {
                return Ok(());
            }
            self.count_attack();
            opponent.hit_by = 0;
            self.say(world, orders::SWING + u16::from(self.strength));
            let place = if crouching { Place::Crouching } else { Place::Standing };
            let action = self.boss_action(world.program, place);
            return self.show_entry(world.program, action, self.variant).map(drop);
        }
        self.advance_pose(world.program)
    }

    /// `0x44822`
    fn throw_as_sagat(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
    ) -> Result<(), DataError> {
        if phase == ThrowPhase::Hold {
            if self.pose_mark() != 0 {
                self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)?;
                self.state = State::Attack { kind: Attack::Throw(ThrowPhase::End), started: true };
            }
        } else if self.animation_ended() {
            self.faces_right = !self.faces_right;
            self.opponent_at_right = self.faces_right;
            return self.start_standing(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Advances a special move (`0x4536A`, `0x43CCC`, `0x44882` and `0x45CD0`).
    pub(super) fn advance_boss_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let starts = phase == SpecialPhase::Start;
        if world.program.is_super() {
            return self.advance_revised_boss_special(world, opponent, kind, starts);
        }
        if self.hitstop > 0 && kind != Special::HeadStomp {
            self.hitstop -= 1;
            // Two moves of Bison go on right then.
            let goes_on = matches!(kind, Special::PsychoCrusher | Special::ScissorKick);
            if !goes_on || self.hitstop > 0 {
                return Ok(());
            }
        }
        self.state = State::Special { kind, phase: SpecialPhase::Prepare };
        match kind {
            Special::DashPunch | Special::DashUppercut if starts => {
                self.start_new_rush(world, kind == Special::DashUppercut)
            }
            Special::DashPunch | Special::DashUppercut => self.advance_new_rush(world, opponent),
            Special::TurnPunch if starts => self.start_new_turn_punch(world),
            Special::TurnPunch => self.advance_new_turn_punch(world, opponent),
            Special::HighTiger | Special::LowTiger if starts => {
                self.show_entry(world.program, TIGER, self.kick.into()).map(drop)
            }
            Special::HighTiger | Special::LowTiger => self.advance_new_tiger(world, opponent),
            Special::TigerUppercut if starts => {
                self.say(world, SHOUT);
                self.boss.timer = 1;
                self.boss.speed = UPPERCUT_SPEEDS[usize::from(self.strength)];
                self.show_entry(world.program, UPPERCUT, self.strength).map(drop)
            }
            Special::TigerUppercut => self.advance_uppercut(world, opponent),
            Special::TigerKnee if starts => {
                let (ahead, up) = KNEE_SPEEDS[usize::from(self.strength)];
                self.velocity = (self.towards(ahead), up);
                self.deceleration = (0, KNEE_GRAVITY);
                self.say(world, SHOUT);
                self.show_entry(world.program, KNEE, self.strength).map(drop)
            }
            Special::TigerKnee => self.advance_knee(world, opponent),
            Special::PsychoCrusher => self.crush(world, opponent, starts),
            Special::ScissorKick => self.kick_with_both(world, opponent, starts),
            Special::HeadStomp => self.stomp(world, opponent, starts),
            Special::RollingClaw => self.roll_with_claw(world, opponent, starts),
            Special::WallDive => self.dive_from_wall(world, opponent, starts),
            _ if starts => self.start_flip(world, opponent),
            _ => self.flip_attack(world, opponent),
        }
    }

    /// Whether the special move that was waiting can start (`0x37FD2`).
    pub(super) fn can_start_waited(&self, world: &World, kind: Special) -> bool {
        // Sagat does not look at anything else for two of them.
        !world.program.is_super() && matches!(kind, Special::TigerUppercut | Special::TigerKnee)
            || self.readiness(world) == Readiness::Free
    }
}
