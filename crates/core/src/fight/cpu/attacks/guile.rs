//! The attacks of Guile when the computer plays with him (`0x34CFE`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, Special, SpecialPhase, State, ThrowPhase,
        fighter::{Action, GuileAction},
        guile::{CLOSE_KICK, CLOSE_PUNCH, HOP_KICK, SIDE_KICK, THROW_AREA},
    },
    sound::orders,
};

impl Fighter {
    pub(super) fn guile_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        match kind {
            Attack::Throw(phase) => {
                return self.advance_guile_throw(world, opponent, phase, true);
            }
            Attack::AirThrow(phase) if self.kick => {
                return self.advance_air_slam(world, opponent, phase, started);
            }
            Attack::AirThrow(phase) => {
                return self.advance_air_throw(world, opponent, phase, started);
            }
            _ if !started => return self.start_guile_cpu(world, opponent, kind),
            _ => {}
        }
        let crouching = kind == Attack::Crouching;
        if !crouching && self.kick && self.variant == HOP_KICK && world.program.is_champion() {
            return self.advance_hop(world, opponent);
        }
        let mark = self.pose_mark();
        if crouching && self.kick && self.variant > 0 && mark > 0 {
            world.sounds.push(orders::SWING + if mark == 1 { 1 } else { 2 });
        }
        let can_repeat = self.variant == 0 || (!crouching && !self.kick && self.variant == 1);
        if self.animation_ended() {
            return self.end_cpu_attack(world, opponent);
        } else if can_repeat && mark != 0 && self.repeats(world, opponent)? {
            if self.leave_repeated(world, opponent)? {
                return Ok(());
            }
            self.state = State::Attack { kind, started: false };
        }
        self.advance_pose(world.program)
    }

    fn start_guile_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        if asked.is_special && (self.kick || world.projectiles.of(self.player).is_none()) {
            self.special_strength = self.strength;
            return self.start_guile_special(world, opponent);
        }
        let mut kind = kind;
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let near = |limits: [u16; 3]| distance < limits[strength];
        let aims = asked.near && strength > 0;
        let action = match (kind, self.kick) {
            (Attack::Crouching, kick) => {
                self.variant = self.strength;
                if kick { Action::CrouchKick } else { Action::CrouchPunch }
            }
            (_, true) => {
                self.variant = match self.strength {
                    0 => 0,
                    1 if aims && program.is_champion() => HOP_KICK,
                    _ if aims && near(SIDE_KICK) => 4 + self.strength,
                    _ => 2 * self.strength - u8::from(near(CLOSE_KICK)),
                };
                Action::Kick
            }
            _ => {
                self.variant = if aims && self.grab(opponent, program, THROW_AREA, false)? {
                    kind = Attack::Throw(ThrowPhase::Hold);
                    // Only one of the throws is over the shoulder.
                    self.faces_right = (self.strength == 1) != asked.to_right;
                    5 + self.strength
                } else {
                    let only = strength == 0 && program.is_champion();
                    2 * self.strength + u8::from(!only && !near(CLOSE_PUNCH))
                };
                Action::Punch
            }
        };
        // The strongest kick crouching sounds later.
        let sounds_later = kind == Attack::Crouching && self.kick && strength == 2;
        if !sounds_later && !matches!(kind, Attack::Throw(_)) {
            world.sounds.push(orders::SWING + u16::from(self.strength));
        }
        self.state = State::Attack { kind, started: true };
        if kind == Attack::Standing
            && self.kick
            && self.variant == HOP_KICK
            && program.is_champion()
        {
            self.start_hop();
        }
        self.show(program, action, self.variant)?;
        self.advance_pose(program)
    }

    fn start_guile_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.kick && world.program.is_champion() {
            return self.advance_flash_kick(world, opponent, SpecialPhase::Start);
        }
        if self.kick {
            let (kind, phase) = (Special::FlashKick, SpecialPhase::Prepare);
            self.state = State::Special { kind, phase };
            return self.swing_with(world, 2 * GuileAction::FlashKick as u16, self.strength, 2);
        }
        let (kind, phase) = (Special::SonicBoom, SpecialPhase::Aim);
        self.state = State::Special { kind, phase };
        world.sounds.push(orders::SONIC_BOOM);
        self.show_guile(world.program, GuileAction::SonicBoom, self.strength)
    }

    pub(super) fn guile_cpu_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.start_guile_in_air(world, opponent, asked.near)
    }
}
