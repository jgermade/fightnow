//! What the computer does from each state (`0x29EC4`). It is as [`Fighter::step`], but instead of
//! at the buttons it looks at what its orders ask for.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, JumpPhase, Special, State,
        fighter::{Action, Style, WALK_TABLE},
        word,
    },
    sound::orders,
};

/// Under this height, the opponent does not count as jumping.
const LOW: i16 = 0x38;
/// Height from which Hawk can dive on somebody near.
const DIVE_HEIGHT: i16 = 0x38;
/// Steps after a jump before it can walk.
const LANDING: u8 = 7;
/// Pose of the crouch from which nobody gets up yet.
const ALREADY_DOWN: u8 = 2;

impl Fighter {
    /// Advances one step of the states that are not an attack or its consequences.
    pub(in crate::fight) fn move_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.state {
            State::Ready => {
                self.state = State::Stand;
                self.airborne = false;
                self.show_standing(world)?;
                self.stand_cpu(world, opponent)
            }
            State::Stand => self.stand_cpu(world, opponent),
            State::Crouch { rising } => self.crouch_cpu(world, opponent, rising),
            State::Jump(phase) => self.jump_cpu(world, opponent, phase),
            State::Turn { crouching } => self.turn_cpu(world, opponent, crouching),
            State::Guard { crouching, ending } => {
                self.guard_cpu(world, opponent, crouching, ending)
            }
            State::Flips => self.advance_flips(world, opponent),
            _ => Ok(()),
        }
    }

    /// What it does is not dangerous now.
    fn stop_attack(&mut self) {
        (self.attacking, self.cpu.jump_threatens) = (false, false);
    }

    /// Stops what it was doing and stands, without moving yet (`0x2A03E`).
    pub(super) fn prepare_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        world.contact.face(world.program, self, opponent);
        self.direction |= 2;
        self.shown_direction = self.direction;
        self.stop_attack();
        self.state = State::Ready;
        world.contact.separate_from(world.program, self, opponent)
    }

    /// The same, crouching (`0x2A09E`).
    pub(super) fn prepare_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        world.contact.face(world.program, self, opponent);
        self.stop_attack();
        self.state = State::Crouch { rising: false };
        self.show(world.program, Action::Crouch, 2)?;
        world.contact.separate_from(world.program, self, opponent)
    }

    /// The same, after falling on its feet (`0x2A176`).
    pub(in crate::fight) fn prepare_landing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        world.contact.face(world.program, self, opponent);
        self.stop_attack();
        self.airborne = false;
        self.state = State::Jump(JumpPhase::Landing(LANDING));
        world.sounds.push(orders::LAND);
        self.show(world.program, Action::Land, 0)?;
        world.contact.separate_from(world.program, self, opponent)
    }

    pub(in crate::fight) fn stand_again(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.prepare_standing(world, opponent)?;
        self.move_cpu(world, opponent)
    }

    pub(in crate::fight) fn crouch_again(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.prepare_crouching(world, opponent)?;
        self.move_cpu(world, opponent)
    }

    fn stand_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.direction = self.cpu.plan.walk;
        if self.celebrate(world)? {
            return Ok(());
        } else if self.opponent_at_right != self.faces_right {
            return self.start_turn(world, opponent);
        } else if self.cpu.plan.crouches {
            return self.start_crouch(world, opponent);
        } else if self.has_to_react(world) {
            return self.react(world, opponent);
        } else if self.cpu.plan.attacks {
            self.start_asked(world, false);
            return Ok(());
        } else if self.cpu.plan.jumps {
            return self.start_jump(world);
        } else if self.cpu.plan.guards {
            return self.start_guard(world);
        }
        if self.direction != self.shown_direction {
            self.shown_direction = self.direction;
            self.show_standing(world)?;
        }
        self.advance_pose(world.program)?;
        if self.direction < 2 {
            let variant = u32::from(self.relative_direction());
            let entry = 16 * u32::from(self.character.index) + 4 * variant;
            let speed = word(world.program, world.program.at(WALK_TABLE) + entry)? as i16;
            self.x += i32::from(self.mirrored(speed)) << 8;
        }
        Ok(())
    }

    /// Attacks in the next step, if nothing else happens (`0x2AA3C`).
    fn start_asked(&mut self, world: &World, crouching: bool) {
        self.start_attack(if crouching { Attack::Crouching } else { Attack::Standing });
        self.cpu.plan.is_busy = true;
        // Or in this one.
        self.cpu.thinks_again = world.program.is_champion();
    }

    /// What it can do from any pose standing, if it does not react to an attack. Returns true if
    /// it does something.
    fn act_standing_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if self.has_to_react(world) {
            self.react(world, opponent)?;
        } else if self.cpu.plan.attacks {
            self.start_asked(world, false);
        } else if self.cpu.plan.jumps {
            self.start_jump(world)?;
        } else if self.cpu.plan.guards {
            self.start_guard(world)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// The same from any pose crouching.
    fn act_crouching_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if self.has_to_react(world) {
            self.react(world, opponent)?;
        } else if self.cpu.plan.attacks {
            self.start_asked(world, true);
        } else if self.cpu.plan.guards {
            self.start_guard(world)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    fn crouch_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        rising: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.advance_pose(program)?;
        if self.celebrate(world)? {
            return Ok(());
        } else if self.opponent_at_right != self.faces_right {
            return self.start_turn(world, opponent);
        }
        if self.cpu.plan.crouches {
            if !self.act_crouching_cpu(world, opponent)? && rising {
                self.state = State::Crouch { rising: false };
                self.continue_as(program, Action::Crouch)?;
            }
        } else if self.act_standing_cpu(world, opponent)? {
        } else if rising {
            if self.animation_ended() {
                self.stand_again(world, opponent)?;
            }
        } else if self.pose_mark() != ALREADY_DOWN {
            self.state = State::Crouch { rising: true };
            self.continue_as(program, Action::Rise)?;
        }
        Ok(())
    }

    /// Gets up from an attack (`0x2A106`).
    pub(super) fn rise_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        world.contact.face(world.program, self, opponent);
        self.stop_attack();
        self.state = State::Crouch { rising: true };
        self.show(world.program, Action::Rise, 0)?;
        world.contact.separate_from(world.program, self, opponent)?;
        self.move_cpu(world, opponent)
    }

    /// (`0x2AB06`)
    pub(super) fn start_crouch(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.has_to_react(world) {
            return self.react(world, opponent);
        } else if self.cpu.plan.attacks && world.program.is_champion() {
            self.start_asked(world, true);
            return Ok(());
        } else if self.cpu.plan.guards {
            return self.start_guard(world);
        }
        self.state = State::Crouch { rising: false };
        self.show(world.program, Action::Crouch, 0)
    }

    /// (`0x2AA94`)
    pub(super) fn start_turn(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.faces_right = self.opponent_at_right;
        let crouching = self.cpu.plan.crouches;
        if self.has_to_react(world) {
            return self.react(world, opponent);
        } else if self.cpu.plan.attacks && world.program.is_champion() {
            self.start_asked(world, crouching);
            return Ok(());
        } else if !crouching && self.cpu.plan.jumps {
            return self.start_jump(world);
        } else if self.cpu.plan.guards {
            return self.start_guard(world);
        } else if !crouching && self.cpu.plan.walk < 2 {
            return self.stand_again(world, opponent);
        }
        self.state = State::Turn { crouching };
        self.show(world.program, if crouching { Action::TurnCrouching } else { Action::Turn }, 0)
    }

    fn turn_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        crouching: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        self.advance_pose(program)?;
        if self.celebrate(world)? {
            return Ok(());
        }
        if self.cpu.plan.crouches {
            self.state = State::Turn { crouching: true };
            if self.act_crouching_cpu(world, opponent)? {
            } else if self.animation_ended() {
                self.crouch_again(world, opponent)?;
            } else if !crouching {
                self.continue_as(program, Action::TurnCrouching)?;
            }
        } else if !crouching && self.cpu.plan.walk < 2 {
            self.stand_again(world, opponent)?;
        } else if self.act_standing_cpu(world, opponent)? {
        } else if self.animation_ended() {
            self.stand_again(world, opponent)?;
        } else if crouching {
            self.state = State::Turn { crouching: false };
            self.continue_as(program, Action::Turn)?;
        }
        Ok(())
    }

    /// (`0x2A9E2`)
    fn start_guard(&mut self, world: &World) -> Result<(), DataError> {
        // Starting a low one, the original takes the state in which another one ends.
        if self.cpu.plan.flips {
            return self.start_flips(world);
        }
        let low = self.cpu.plan.starts_low;
        self.state = State::Guard { crouching: false, ending: low };
        self.show(world.program, if low { Action::GuardLow } else { Action::Guard }, 0)
    }

    fn guard_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        crouching: bool,
        ending: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        // Crouching, only in *Champion Edition* (`0x3B116` there).
        if !ending && (!crouching || program.is_champion()) {
            if self.celebrate(world)? {
                return Ok(());
            } else if self.opponent_at_right != self.faces_right {
                return self.start_turn(world, opponent);
            }
        }
        self.advance_pose(program)?;
        if ending && self.animation_ended() {
            return if crouching {
                self.crouch_again(world, opponent)
            } else {
                self.stand_again(world, opponent)
            };
        } else if self.has_to_react(world) {
            return self.react(world, opponent);
        }
        let guards = self.cpu.plan.guards;
        let low = self.cpu.plan.guards_low;
        if (guards, low) != (!ending, crouching) {
            self.state = State::Guard { crouching: low, ending: !guards };
            let action = match (low, guards) {
                (false, true) => Action::Guard,
                (false, false) => Action::GuardEnd,
                (true, true) => Action::GuardLow,
                (true, false) => Action::GuardLowEnd,
            };
            self.continue_as(program, action)?;
        }
        if self.cpu.plan.attacks {
            let low = if world.program.is_champion() { self.cpu.plan.crouches } else { low };
            self.start_asked(world, low);
        } else if self.cpu.plan.jumps {
            return self.start_jump(world);
        }
        Ok(())
    }

    /// (`0x2AB2E`)
    pub(super) fn start_jump(&mut self, world: &World) -> Result<(), DataError> {
        self.direction = self.cpu.plan.jump ^ u8::from(self.faces_right);
        self.jump_to(world)
    }

    fn jump_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: JumpPhase,
    ) -> Result<(), DataError> {
        match phase {
            JumpPhase::Start => {
                self.cpu.jump_threatens = false;
                self.advance_pose(world.program)?;
                if self.pose_mark() == 0 {
                    self.state = State::Jump(JumpPhase::Air);
                    self.airborne = true;
                }
                Ok(())
            }
            JumpPhase::Air if self.wants_to_dive(world) => {
                if self.can_dive(world) {
                    self.start_challenger_special(Special::CondorDive, 0);
                    if self.hitstop > 0 {
                        return Ok(());
                    }
                }
                self.fly_cpu(world)
            }
            JumpPhase::Air => {
                if self.attacks_in_air(opponent, world) {
                    self.start_in_air(world, opponent)?;
                    (self.attacking, self.cpu.jump_threatens) = (true, true);
                    if self.state == State::Jump(JumpPhase::Air) {
                        self.state = State::Jump(JumpPhase::Attack);
                    }
                } else if self.cpu.plan.air_attack
                    && self.cpu.plan.attack.near
                    && self.character.style == Style::Dhalsim
                {
                    let falls = self.drill_cpu(world)?;
                    if falls && world.program.is_super() {
                        // This is already the first step of the attack.
                        self.state = State::Attack { kind: Attack::Stomp, started: true };
                    }
                }
                if matches!(self.state, State::Attack { .. }) {
                    // A throw, which starts now, or Chun-Li going down on the opponent.
                    let throws = !matches!(self.state, State::Attack { kind: Attack::Stomp, .. });
                    if self.hitstop > 0 && (throws || !world.program.is_champion()) {
                        return Ok(());
                    }
                    self.move_in_air();
                    return self.advance_pose(world.program);
                }
                self.fly_cpu(world)
            }
            JumpPhase::Attack if self.hitstop > 0 => {
                self.hitstop -= 1;
                Ok(())
            }
            JumpPhase::Attack => self.fly_cpu(world),
            JumpPhase::Wall(left) => self.leave_wall(world, left),
            JumpPhase::Landing(left) => self.land_cpu(world, opponent, left),
        }
    }

    /// Whether Hawk waits for the moment of his dive (`0x6E4E0` in *Super Street Fighter II*).
    fn wants_to_dive(&self, world: &World) -> bool {
        let plan = &self.cpu.plan;
        world.program.is_super()
            && self.character.style == Style::Hawk
            && plan.air_attack
            && plan.attack.variant
    }

    /// The farther the opponent is, the higher he has to be (`0x8A7C4`).
    fn can_dive(&self, world: &World) -> bool {
        let height = match world.distance {
            ..0x40 => DIVE_HEIGHT,
            0x40..0x80 => 0x48,
            0x80..0xC0 => 0x58,
            _ => 0x68,
        };
        self.airborne
            && self.velocity.1 >= 0
            && self.faces_right == self.opponent_at_right
            && self.pixel_y() > height
    }

    /// Whether the opponent is near enough to attack in the air (`0x2A3FE`).
    fn attacks_in_air(&self, opponent: &Fighter, world: &World) -> bool {
        let plan = &self.cpu.plan;
        let distance = world.distance as u16;
        if !plan.air_attack {
            false
        } else if opponent.pixel_y() >= LOW {
            distance <= plan.air_distances.0
        } else {
            let (most, least) = plan.air_reach;
            (self.velocity.1 < 0 || self.pixel_y() as u16 >= least)
                && distance <= plan.air_distances.1
                && world.height as u16 <= most
        }
    }

    fn fly_cpu(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.cpu.plan.air_wait > 0 {
            self.cpu.plan.air_wait -= 1;
            self.cpu.plan.air_attack |= self.cpu.plan.air_wait == 0;
        }
        self.move_in_air();
        let falls = self.velocity.1 < 0;
        if falls && self.touches_ground() {
            self.state = State::Jump(JumpPhase::Landing(LANDING));
            self.airborne = false;
            self.stop_attack();
            self.cpu.plan.jumps = false;
            world.sounds.push(orders::LAND);
            return self.show(world.program, Action::Land, 0);
        } else if falls
            && self.cpu.plan.jumps_on_wall
            && matches!(self.character.style, Style::ChunLi | Style::Vega)
        {
            self.jump_on_wall(world)?;
            if matches!(self.state, State::Jump(JumpPhase::Wall(_))) {
                return Ok(());
            }
        }
        self.advance_pose(world.program)
    }

    fn land_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        left: u8,
    ) -> Result<(), DataError> {
        if self.celebrate(world)? {
            Ok(())
        } else if self.opponent_at_right != self.faces_right {
            self.start_turn(world, opponent)
        } else if self.cpu.plan.crouches {
            if world.program.is_champion() {
                // If it changes its mind now, the time that was left is forgotten.
                self.state = State::Jump(JumpPhase::Landing(0));
            }
            if self.act_crouching_cpu(world, opponent)? {
                return Ok(());
            }
            self.start_crouch(world, opponent)
        } else if self.act_standing_cpu(world, opponent)? {
            Ok(())
        } else if left == 1 {
            self.stand_again(world, opponent)
        } else {
            self.state = State::Jump(JumpPhase::Landing(after_landing(left)));
            Ok(())
        }
    }
}

/// What is left of a landing on the next step. When it was forgotten, the count goes below zero, and then it starts
/// again.
fn after_landing(left: u8) -> u8 {
    if left > LANDING { LANDING - 1 } else { left.wrapping_sub(1) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn a_forgotten_landing_starts_again() {
        let mut left = 0;
        let steps: Vec<u8> = core::iter::repeat_with(|| {
            left = after_landing(left);
            left
        })
        .take(3)
        .collect();
        assert_eq!(steps, [u8::MAX, LANDING - 1, LANDING - 2]);
    }
}
