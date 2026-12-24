//! The attacks of Dhalsim when the computer plays with him (`0x32FBE`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, Special, SpecialPhase, State, ThrowPhase,
        dhalsim::{
            CLOSE_KICK, CLOSE_LOW_KICK, CLOSE_LOW_PUNCH, CLOSE_PUNCH, DRILL_LIMIT, HOLD_AREA,
        },
        fighter::Action,
    },
    sound::orders,
};

const DRILL: u8 = 5;

/// In *Champion Edition*, the variant and the height that it needs.
const NEW_DRILL: u8 = 6;
const NEW_DRILL_HEIGHT: i16 = 0x68;

impl Fighter {
    pub(super) fn dhalsim_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started && kind != Attack::Stomp {
            return self.start_dhalsim_cpu(world, opponent, kind);
        } else if kind == Attack::Crouching && self.animation_ended() && !self.slides() {
            return self.end_dhalsim_attack(world, opponent, kind);
        }
        self.advance_dhalsim_attack(world, opponent, kind, started)
    }

    fn start_dhalsim_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let program = world.program;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let strength = self.strength;
        self.state = State::Attack { kind, started: true };
        if asked.is_special && world.projectiles.of(self.player).is_none() {
            let kind = if self.kick { Special::YogaFlame } else { Special::YogaFire };
            self.start_dhalsim_special(kind);
            return self.advance_fire(world, opponent, kind, SpecialPhase::Start);
        } else if asked.near
            // In *Champion Edition* it looks for the reach where there is none, and nobody is so far (`0x49AD2` there).
            && !program.is_champion()
            && kind == Attack::Standing
            && !self.kick
            && strength > 0
            && self.grab(opponent, program, HOLD_AREA, false)?
        {
            self.variant = strength - 1;
            let kind = Attack::Throw(ThrowPhase::Hold);
            return self.advance_dhalsim_attack(world, opponent, kind, false);
        }
        let (action, close) = match (kind, self.kick) {
            (Attack::Crouching, false) => (Action::CrouchPunch, CLOSE_LOW_PUNCH),
            (Attack::Crouching, true) => (Action::CrouchKick, CLOSE_LOW_KICK),
            (_, false) => (Action::Punch, CLOSE_PUNCH),
            (_, true) => (Action::Kick, CLOSE_KICK),
        };
        let far = u8::from(world.distance as u16 > close[usize::from(strength)]);
        self.variant = 2 * strength + far;
        if self.slides() {
            return self.advance_slide(world, opponent, false);
        }
        if self.kick && kind == Attack::Standing {
            self.variant *= 2;
        }
        world.sounds.push(orders::SWING + u16::from(strength));
        self.show(program, action, self.variant)?;
        if kind == Attack::Standing { self.advance_pose(program) } else { Ok(()) }
    }

    /// Whether the attack is one of the crouched kicks that slide.
    pub(super) fn slides(&self) -> bool {
        let crouching = matches!(self.state, State::Attack { kind: Attack::Crouching, .. });
        crouching && self.kick && !matches!(self.variant, 0 | 2)
    }

    /// `0x331F0`
    pub(super) fn dhalsim_cpu_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        if world.program.is_champion() {
            if self.strength == 2 && self.drill_cpu(world)? {
                return Ok(());
            }
            self.variant = 2 * self.strength + u8::from(self.velocity.0 != 0);
        } else if self.strength == 2 {
            if self.drill_cpu(world)? {
                return Ok(());
            }
            self.variant = 4;
        } else {
            self.variant = 2 * self.strength + 1;
        }
        self.show(world.program, self.jump_action(), self.variant)
    }

    fn jump_action(&self) -> Action {
        if self.kick { Action::JumpKick } else { Action::JumpPunch }
    }

    /// Goes down like a drill, if he is at the highest part of the jump (`0x33290`). Returns
    /// whether he does.
    pub(in crate::fight::cpu) fn drill_cpu(&mut self, world: &World) -> Result<bool, DataError> {
        let new = world.program.is_champion();
        let can_drill = if new {
            self.pixel_y() >= NEW_DRILL_HEIGHT
        } else {
            (-DRILL_LIMIT..DRILL_LIMIT).contains(&self.velocity.1)
        };
        if !can_drill {
            return Ok(false);
        }
        self.kick = self.cpu.plan.attack.kind != 0;
        self.variant = if new { NEW_DRILL } else { DRILL };
        self.hop = 0;
        self.start_attack(Attack::Stomp);
        self.show(world.program, self.jump_action(), self.variant)?;
        Ok(true)
    }
}
