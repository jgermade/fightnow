//! What the attacks of the computer have in common. Each character has its own ones in the
//! original too.

mod balrog;
mod bison;
mod blanka;
pub(in crate::fight) mod bosses;
pub(super) mod chun_li;
pub(super) mod combination;
mod dhalsim;
mod guile;
mod honda;
mod numbered;
mod revised;
mod reworked;
mod ryu;
mod sagat;
pub(in crate::fight) mod tyrants;
mod vega;
mod zangief;

use super::{Fighter, World, draw_luck};
use crate::rom::Table;
use crate::{
    DataError,
    fight::{Attack, State, fighter::Style},
};

/// When an attack that can start again does it, by level.
const REPEATS: Table = Table(0x2_9FBE);

impl Fighter {
    /// Advances an attack from the ground (`0x2A8AC`).
    pub(super) fn advance_cpu_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.revised_cpu(world, opponent, kind, started);
        }
        if world.program.is_champion() && !started && self.hitstop > 0 {
            // Something hit it in the step in which it chose to attack. Bison looks at it in each special move, and two
            // others start theirs in the last step of the pause.
            let style = self.character.style;
            let special = self.cpu.plan.attack.is_special;
            if !(special && style == Style::Bison) {
                self.hitstop -= 1;
                self.feel_hit();
                if !(special && style.is_numbered() && self.hitstop == 0) {
                    return Ok(());
                }
            }
        }
        let started = if self.advance_combination(world, opponent, kind, started)? {
            return Ok(());
        } else {
            matches!(self.state, State::Attack { started: true, .. })
        };
        // Vega and M. Bison look at the pause of a hit on their own.
        let style = self.character.style;
        let is_reworked = style.is_numbered() && world.program.is_champion();
        let waits = started && style.is_numbered()
            || !matches!(style, Style::Blanka | Style::Honda | Style::Vega | Style::Bison);
        if waits && self.hitstop > 0 {
            self.hitstop -= 1;
            // The special moves of two of them in *Champion Edition* go on right then.
            let resumes = is_reworked && self.cpu.plan.attack.is_special && self.hitstop == 0;
            if !resumes {
                self.feel_hit();
                return Ok(());
            }
        }
        if is_reworked {
            return self.reworked_cpu(world, opponent, kind, started);
        }
        if world.program.is_champion() {
            match style {
                Style::Balrog => return self.new_balrog_cpu(world, opponent, kind, started),
                Style::Bison => return self.new_bison_cpu(world, opponent, kind, started),
                Style::Sagat => return self.new_sagat_cpu(world, opponent, kind, started),
                Style::Vega => return self.new_vega_cpu(world, opponent, kind, started),
                _ => {}
            }
        }
        match style {
            Style::Balrog => self.balrog_cpu(world, opponent, kind, started),
            Style::Bison => self.bison_cpu(world, opponent, kind, started),
            Style::Sagat => self.sagat_cpu(world, opponent, kind, started),
            Style::Vega => self.vega_cpu(world, opponent, kind, started),
            Style::Blanka => self.blanka_cpu(world, opponent, kind, started),
            Style::ChunLi => self.chun_li_cpu(world, opponent, kind, started),
            Style::Guile => self.guile_cpu(world, opponent, kind, started),
            Style::Honda => self.honda_cpu(world, opponent, kind, started),
            // The computer does not play with the last four yet.
            Style::Ryu | Style::Cammy | Style::Hawk | Style::FeiLong | Style::DeeJay => {
                self.ryu_cpu(world, opponent, kind, started)
            }
            Style::Dhalsim => self.dhalsim_cpu(world, opponent, kind, started),
            Style::Zangief => self.zangief_cpu(world, opponent, kind, started),
        }
    }

    /// Starts an attack in the air (`0x2A612`). A throw takes the place of the jump.
    pub(super) fn start_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.revised_cpu_in_air(world, opponent);
        }
        let is_new = world.program.is_champion();
        match self.character.style {
            Style::Balrog if is_new => self.new_balrog_in_air(world),
            Style::Bison if is_new => self.new_bison_in_air(world),
            Style::Sagat if is_new => self.new_sagat_in_air(world),
            Style::Vega if is_new => self.new_vega_in_air(world, opponent),
            Style::Blanka | Style::Honda if world.program.is_champion() => {
                self.reworked_cpu_in_air(world)
            }
            Style::Blanka | Style::Honda => {
                let button = self.asked_button();
                self.start_button_in_air(world, button)
            }
            Style::Balrog => self.balrog_in_air(world),
            Style::Bison => self.bison_in_air(world),
            Style::Sagat => self.sagat_in_air(world),
            Style::Vega => self.vega_in_air(world, opponent),
            Style::Ryu | Style::Cammy | Style::Hawk | Style::FeiLong | Style::DeeJay => {
                self.ryu_cpu_in_air(world)
            }
            Style::Guile => self.guile_cpu_in_air(world, opponent),
            Style::ChunLi => self.chun_li_cpu_in_air(world, opponent),
            Style::Dhalsim => self.dhalsim_cpu_in_air(world),
            Style::Zangief => self.zangief_cpu_in_air(world),
        }
    }

    /// The button of the attack that its orders ask for.
    fn asked_button(&self) -> u32 {
        let attack = self.cpu.plan.attack;
        u32::from(attack.strength / 2) + if attack.kind != 0 { 3 } else { 0 }
    }

    /// The attack ended, so it goes on with the next order.
    pub(in crate::fight) fn end_cpu_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.forget_attack();
        let crouching = matches!(self.state, State::Attack { kind: Attack::Crouching, .. });
        if !self.cpu.plays {
            return if crouching {
                self.stay_down(world, opponent)
            } else {
                self.start_standing(world, opponent)
            };
        }
        if crouching {
            self.crouch_again(world, opponent)
        } else {
            self.stand_again(world, opponent)
        }
    }

    /// The same, always standing.
    fn end_special(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.forget_attack();
        if !self.cpu.plays {
            return self.start_standing(world, opponent);
        }
        self.stand_again(world, opponent)
    }

    /// The same, falling on its feet.
    pub(in crate::fight) fn land_from_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.forget_attack();
        if !self.cpu.plays {
            return self.land_on_feet(world, opponent);
        }
        if self.ends_as_computer(world.program) {
            self.cpu.stop_jumping();
        }
        self.prepare_landing(world, opponent)?;
        self.move_cpu(world, opponent)
    }

    pub(in crate::fight) fn forget_attack(&mut self) {
        self.cpu.plan.attacks = false;
        self.cpu.plan.attack.repeats = false;
        self.numbered.has_hit = false;
    }

    /// Whether the attack can hit again (`0x29F80`).
    fn repeats(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<bool, DataError> {
        let attack = &mut self.cpu.plan.attack;
        if !attack.repeats || attack.times == 0 {
            attack.repeats = false;
            return Ok(false);
        }
        if !draw_luck(world.program, world.rng, world.program.at(REPEATS), self.level)? {
            return Ok(false);
        }
        self.cpu.plan.attack.times -= 1;
        opponent.hit_by = 0;
        Ok(true)
    }

    /// Leaves an attack that can start again to do something else, if there is anything
    /// (`0x2A224`).
    fn leave_repeated(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if self.celebrate(world)? {
            return Ok(true);
        }
        let turns = self.opponent_at_right != self.faces_right;
        let copies = self.cpu.plan.copies_crouch();
        if self.pose.crouched {
            // The original forgets here that it wanted to turn.
            if self.cpu.plan.jumps {
                self.start_jump(world)?;
            } else if !self.cpu.plan.crouches {
                self.rise_cpu(world, opponent)?;
            } else {
                return Ok(false);
            }
        } else if turns {
            self.start_turn(world, opponent)?;
        } else if self.cpu.plan.crouches {
            self.start_crouch(world, opponent)?;
        } else if copies && opponent.pose.crouched {
            self.cpu.plan.crouches = true;
            self.start_crouch(world, opponent)?;
        } else if self.cpu.plan.jumps {
            self.start_jump(world)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}
