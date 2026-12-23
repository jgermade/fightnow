//! The attacks of Ryu and Ken when the computer plays with them (`0x361FC`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, Special, SpecialPhase, State, ThrowPhase, attack::Area},
    sound::orders,
};

const THROW_AREA: Area = [-24, 53, 24, 16];

impl Fighter {
    pub(super) fn ryu_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if let Attack::Throw(phase) = kind {
            return self.advance_throw(world, opponent, phase, true);
        } else if !started {
            return self.start_ryu_cpu(world, opponent, kind);
        } else if self.animation_ended() {
            self.end_cpu_attack(world, opponent)?;
        } else if self.pose_mark() != 0 && self.repeats(world, opponent)? {
            self.state = State::Attack { kind, started: false };
            self.leave_repeated(world, opponent)?;
        }
        self.advance_pose(world.program)
    }

    fn start_ryu_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        if asked.is_special && (self.kick || world.projectiles.of(self.player).is_none()) {
            let special = match asked.kind {
                0 => Special::Fireball,
                2 => Special::HurricaneKick,
                _ => Special::DragonPunch,
            };
            self.start_special(special);
            return self.advance_special(world, opponent, special, SpecialPhase::Start);
        } else if kind == Attack::Standing
            && asked.near
            && asked.strength > 0
            && self.grab(opponent, program, THROW_AREA, false)?
        {
            // It turns its back to where it throws.
            self.faces_right = !asked.to_right;
            self.direction = self.faces_right.into();
            return self.advance_throw(world, opponent, ThrowPhase::Hold, false);
        }
        self.state = State::Attack { kind, started: true };
        world.sounds.push(orders::SWING + u16::from(self.strength));
        self.close = self.is_close(world)?;
        self.show_attack(world, kind)?;
        self.advance_pose(program)
    }

    pub(super) fn ryu_cpu_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.show_jump_attack(world)
    }
}
