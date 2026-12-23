//! The attacks of the characters whose moves have numbers, Blanka and E. Honda, when the computer
//! plays with them.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, State, fighter::Style, numbered::JUMPING},
};

const ELECTRICITY_START: u16 = 0x37;

impl Fighter {
    pub(super) fn start_numbered_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let blanka = self.character.style == Style::Blanka;
        self.state = State::Attack { kind, started: true };
        self.numbered.phase = 0;
        let asked = self.cpu.plan.attack;
        if kind == Attack::Standing && asked.near {
            let button = self.asked_button();
            let near = if blanka {
                self.start_blanka_near_cpu(world, opponent, button)?
            } else {
                self.start_honda_near(world, opponent, Some(button))?
            };
            if let Some(kind) = near {
                self.state = State::Attack { kind, started: true };
                return Ok(());
            }
        }
        let strength = usize::from(asked.strength / 2);
        if !asked.is_special {
            let button = self.asked_button();
            self.start_button(world, (kind == Attack::Crouching).into(), button)
        } else if asked.kind == 0 {
            if blanka {
                world.sounds.push(ELECTRICITY_START);
            }
            self.numbered.timer = asked.steps;
            self.start_move(world.program, self.kit().rapid[strength])
        } else {
            self.start_rush(world.program, strength)
        }
    }

    /// An attack that is only an animation (`0x35790`).
    pub(super) fn advance_button_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        can_repeat: bool,
    ) -> Result<(), DataError> {
        if can_repeat
            && self.pose_mark() != 0
            && self.repeats(world, opponent)?
            && self.leave_repeated(world, opponent)?
        {
            return Ok(());
        } else if self.animation_ended() {
            return self.end_cpu_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    pub(super) fn start_button_in_air(
        &mut self,
        world: &mut World,
        button: u32,
    ) -> Result<(), DataError> {
        self.start_button(world, JUMPING + u32::from(self.velocity.0 != 0), button)
    }
}
