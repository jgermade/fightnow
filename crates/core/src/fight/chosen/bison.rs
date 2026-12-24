//! M. Bison, when a person plays with him.

use super::super::{
    Fighter, World,
    bosses::Leap,
    cpu::attacks::tyrants::{CRUSHER_SHOUT, CRUSHERS, SCISSORS, STOMP, TO_RIGHT},
    input,
};
use crate::DataError;

/// How fast he moves in the air after the stomp, and what he does with each punch there.
const DRIFT: i16 = 5;
const AIR_PUNCH: u8 = 6;

impl Fighter {
    /// The psycho crusher (`0x43CDE`). He shouts one step after starting.
    pub(super) fn crush(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.boss.step = 1;
            let action = CRUSHERS[usize::from(self.strength)];
            return self.show_entry(world.program, action, 0).map(drop);
        } else if self.boss.step == 1 {
            self.boss.step = 0;
            world.sounds.push(CRUSHER_SHOUT);
            return Ok(());
        }
        self.advance_new_crusher(world, opponent)
    }

    /// The jump with both legs ahead (`0x43E28`).
    pub(super) fn kick_with_both(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.show_entry(world.program, SCISSORS, self.strength)?;
        }
        self.advance_scissors(world, opponent)
    }

    /// The jump on the head (`0x43EF6`).
    pub(super) fn stomp(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.show_entry(world.program, STOMP, self.strength)?;
            return self.aim_new_stomp(world, opponent);
        }
        self.advance_new_stomp(world, opponent)
    }

    /// The side to which he looks after touching somebody: with the stick, or away from an
    /// edge that he is near (`0x4405E`).
    pub(in crate::fight) fn aim_leap(
        &self,
        world: &mut World,
        edge: Option<bool>,
        leap: Leap,
    ) -> bool {
        let held = world.buttons.held;
        if world.sideways() {
            return (held & input::LEFT != 0) == (leap == Leap::Back);
        }
        match edge {
            Some(edge) if leap == Leap::Back => edge,
            _ if leap == Leap::Back => TO_RIGHT >> (world.rng.next() % 16) & 1 != 0,
            _ => u32::from(TO_RIGHT) >> (world.rng.next() % 32) & 1 != 0,
        }
    }

    /// Goes over the opponent. He can move, and punch once (`0x441F2`).
    pub(in crate::fight) fn control_leap(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let held = world.buttons.held;
        if self.boss.step == 2 {
            if held & input::LEFT != 0 {
                self.move_pixels(-DRIFT);
            } else if held & input::RIGHT != 0 {
                self.move_pixels(DRIFT);
            }
        }
        self.advance_pose(world.program)?;
        if self.boss.step == 2 && held & input::PUNCHES != 0 {
            self.boss.step = 4;
            self.count_attack();
            self.show_entry(world.program, STOMP, AIR_PUNCH + input::strength(held))?;
        }
        self.move_in_air();
        self.stop_at_wall();
        if self.touches_ground() { self.land_on_feet(world, opponent) } else { Ok(()) }
    }
}
