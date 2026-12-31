//! Vega, when a person plays with him.

use super::super::{
    Attack, Fighter, State, ThrowPhase, World,
    cpu::attacks::tyrants::{
        AIR_AREAS, CLAW_STEPS, DIVE, FLIP, ROLL, THROW, THROW_HEIGHT, UNHITTABLE,
    },
    input, word,
};
use crate::{DataError, rom::Table, stage};

/// Where he goes from the fence, from the opponent, and which one for each of 32 random numbers.
const PLACE_CHOICES: Table = Table::champion(0x4_6032);
const PLACES: Table = Table::champion(0x4_6052);
const FENCE_PATHS: [(u16, u8, u32); 3] = [(0x80, 0x80, 1), (0x40, 0x40, 2), (0, 0x20, 3)];
/// Parts of the dive: the jump to the fence of his stage or to the edge of the screen, leaving the fence,
/// the dive, and what he does with who he holds in it.
const TO_FENCE: u8 = 0;
const TO_EDGE: u8 = 1;
const ON_FENCE: u8 = 2;
const DIVES: u8 = 4;
const HOLDS: u8 = 6;
/// The jump to the edge: how high it aims, and the steps until nobody can hit him.
const EDGE_HEIGHT: i16 = 0x90;
const EDGE_PULL: i16 = 0x400;
const EDGE_SAFE: u8 = 30;
const EDGE_STEPS: u8 = 4;
const EDGE_LOWEST: i16 = 0x40;
const EDGE_ACTION: u16 = 0x4C;
const SCREEN: i16 = 0x180;
/// How much he can move in the dive.
const DRIFT: i16 = 4;
const SHOUT: u16 = 0x75;

impl Fighter {
    /// Holds somebody in the air (`0x45A56`).
    pub(super) fn throw_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        let high = (self.pixel_y() - Self::GROUND) as u16 >= THROW_HEIGHT;
        if self.kick
            || self.strength == 0
            || !high
            || !self.grab(opponent, world.program, AIR_AREAS[0], true)?
        {
            return Ok(false);
        }
        self.boss.phase = 2;
        self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Fall), started: true };
        if world.sideways() {
            self.faces_right = world.buttons.held & input::RIGHT != 0;
        }
        self.show_entry(world.program, THROW, 0)?;
        Ok(true)
    }

    /// The strong kick crouching (`0x45C08`).
    pub(super) fn slide_with_kick(&mut self) {
        self.boss.special = true;
        self.velocity = (self.towards(0xA00), 0);
        self.deceleration = (self.towards(0x80), 0);
    }

    pub(super) fn advance_vega_slide(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.pose_mark() != 0 && self.velocity.0 != 0 {
            self.move_in_air();
            Ok(())
        } else if self.has_stopped() {
            self.stay_down(world, opponent)
        } else {
            self.advance_pose(world.program)
        }
    }

    pub(super) fn roll_with_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.velocity = (self.towards(0x500), 0x800);
            self.deceleration = (0, 0x100);
            self.show_entry(world.program, ROLL, self.strength)?;
        }
        self.new_roll_vega(world, opponent)
    }

    pub(in crate::fight) fn start_flip(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.velocity = (-self.towards(0x300), 0xA00);
        self.deceleration = (0, 0xA0);
        self.show_entry(world.program, FLIP, 0)?;
        self.flip_attack(world, opponent)
    }

    /// `0x45D8A`
    pub(super) fn dive_from_wall(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        starts: bool,
    ) -> Result<(), DataError> {
        if starts {
            self.attacking = false;
            let to_fence = world.stage == stage::VEGA;
            self.boss.phase = if to_fence { TO_FENCE } else { TO_EDGE };
            self.show_entry(world.program, DIVE, if to_fence { 0 } else { 12 })?;
        }
        match self.boss.phase {
            TO_FENCE => self.go_to_wall(world),
            TO_EDGE => self.go_to_edge(world, opponent),
            ON_FENCE => self.leave_fence(world, opponent),
            DIVES => self.dive_with_stick(world, opponent),
            _ => self.new_dive_vega(world, opponent),
        }
    }

    /// Jumps to an edge of the screen (`0x45DB6`).
    fn go_to_edge(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        match self.boss.step {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 2;
                    self.airborne = true;
                    let right = if world.sideways() {
                        world.buttons.held & input::LEFT == 0
                    } else {
                        world.camera.place(self.pixel_x()) as u16 >= SCREEN as u16 / 2
                    };
                    let edge = world.camera.edges().column(if right { SCREEN } else { 0 });
                    self.velocity =
                        ((edge - self.pixel_x()) << 3, (EDGE_HEIGHT - self.pixel_y()) << 3);
                    self.deceleration.0 = 0;
                    (self.boss.pull, self.boss.falls) = (EDGE_PULL, false);
                    self.faces_right = self.velocity.0 >= 0;
                }
                self.boss.timer = EDGE_SAFE;
            }
            2 => {
                if self.boss.timer > 0 {
                    self.boss.timer -= 1;
                    if self.boss.timer == 0 {
                        self.cpu.unhittable = UNHITTABLE;
                    }
                }
                self.fly_to_stomp();
                if self.boss.falls && self.touches_ground() {
                    return self.land_on_feet(world, opponent);
                } else if self.pixel_y() >= EDGE_LOWEST && self.wall.is_some() {
                    (self.boss.step, self.boss.timer) = (4, EDGE_STEPS);
                    return self.show_entry(world.program, EDGE_ACTION, 0).map(drop);
                }
            }
            _ => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 {
                    (self.boss.phase, self.boss.step) = (DIVES, 0);
                    self.attacking = true;
                }
                return Ok(());
            }
        }
        self.advance_pose(world.program)
    }

    /// From the fence to a side of the opponent (`0x45FB2`).
    fn leave_fence(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        match self.boss.step {
            0 => {
                self.boss.step = 2;
                let address = program.at(PLACE_CHOICES) + u32::from(world.rng.next() % 32);
                let place = program.u8(address).ok_or(DataError { address })?;
                let place = program.at(PLACES) + 4 * u32::from(place);
                let dx = opponent.pixel_x() + word(program, place)? as i16 - self.pixel_x();
                let dy = Self::GROUND + word(program, place + 2)? as i16 - self.pixel_y();
                let far = dx.unsigned_abs();
                let path = FENCE_PATHS.iter().find(|path| far >= path.0);
                let &(_, steps, shift) = path.unwrap_or(&FENCE_PATHS[2]);
                self.boss.timer = steps;
                self.velocity = (dx << shift, dy << shift);
                return Ok(());
            }
            2 | 4 if world.outcome.is_some() => {
                self.boss.step = 6;
                (self.velocity, self.deceleration) = ((0, 0), (0, 0xB0));
                return self.show_entry(program, DIVE, 6).map(drop);
            }
            2 => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 {
                    self.boss.step = 4;
                    return self.show_entry(program, DIVE, 2).map(drop);
                }
                self.keep_moving();
            }
            4 => {
                if self.has_stopped() {
                    (self.boss.phase, self.boss.step) = (DIVES, 0);
                    self.attacking = true;
                    self.boss.on_wall = false;
                    self.cpu.unhittable = UNHITTABLE;
                }
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_on_feet(world, opponent);
                }
                return Ok(());
            }
        }
        self.advance_pose(program)
    }

    /// Dives on the opponent. A punch hits with the claw, or holds them (`0x46108`).
    fn dive_with_stick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let pressed = world.buttons.pressed & input::PUNCHES;
        match self.boss.step {
            0 => {
                self.boss.step = 2;
                let speed = |to: i16, from: i16| ((i32::from(to - from) << 8) / CLAW_STEPS) as i16;
                self.velocity = (
                    speed(opponent.pixel_x(), self.pixel_x()),
                    speed(opponent.pixel_y(), self.pixel_y()).wrapping_add(0x8C0),
                );
                self.deceleration = (0, 0x70);
                self.faces_right = self.velocity.0 >= 0;
                self.say(world, SHOUT);
                self.cpu.unhittable = UNHITTABLE;
                return self.show_entry(program, DIVE, 4).map(drop);
            }
            2 => {
                self.cpu.unhittable = if self.velocity.1 < 0 { 0 } else { UNHITTABLE };
                if self.velocity.1 < 0 && pressed != 0 {
                    self.count_attack();
                    if world.buttons.held & input::DIRECTIONS != 0
                        && self.grab(opponent, program, AIR_AREAS[1], true)?
                    {
                        self.boss.phase = HOLDS;
                        // The rest is in the next step.
                        self.boss.step = 0;
                        return Ok(());
                    }
                    self.boss.step = 4;
                    // He looks to the other side.
                    self.faces_right = self.velocity.0 < 0;
                    return self.show_entry(program, DIVE, 9 + self.strength).map(drop);
                }
                self.drift_in_dive(world);
                if self.touches_ground() {
                    return self.land_from_claw(world, opponent);
                }
            }
            4 => {
                self.drift_in_dive(world);
                if self.touches_ground() {
                    return self.land_from_claw(world, opponent);
                }
            }
            _ => return self.new_claw_dive(world, opponent),
        }
        self.advance_pose(program)
    }

    fn drift_in_dive(&mut self, world: &World) {
        if world.buttons.held & input::LEFT != 0 {
            self.move_pixels(-DRIFT);
        } else if world.buttons.held & input::RIGHT != 0 {
            self.move_pixels(DRIFT);
        }
        self.move_in_air();
    }

    /// Chooses the side to which he throws who he has held in the dive (`0x462FE`).
    pub(in crate::fight) fn aim_dive_throw(&mut self, world: &World) {
        self.faces_right = if self.cpu.plays && world.program.is_super() {
            !self.cpu.throws_to_right()
        } else if world.sideways() {
            world.buttons.held & input::LEFT == 0
        } else {
            world.camera.place(self.pixel_x()) as u16 >= SCREEN as u16 / 2
        };
        self.opponent_at_right = self.faces_right;
    }
}
