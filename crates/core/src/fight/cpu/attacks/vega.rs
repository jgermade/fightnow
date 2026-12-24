//! The attacks of Vega (`0x37848`), which have numbers in the original.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{Attack, State, attack::Area, effects::HIT_STRONG, hurt::Toss, word},
    rom::{Program, Table},
    sound::orders,
};

/// The animation of each number.
const MOVES: Table = Table(0x3_A3CE);
/// Numbers of the attacks, and of the parts of the special ones.
const SLIDE: u16 = 0x0A;
const JUMPING: u16 = 0x0C;
const THROW: u16 = 0x10;
const DIVE: u16 = 0x12;
const SLAM: u16 = 0x14;
const ROLL: u16 = 0x16;
const TO_WALL: u16 = 0x18;
const ON_WALL: u16 = 0x1A;
const CLAW_DIVE: u16 = 0x1E;
/// Other animations.
const JUMP_FROM_WALL: u16 = 0x20;
const LAND_WITH_THROW: u16 = 0x50;
const DROP: u16 = 0x52;
const LOOK_FOR_THROW: u16 = 0x4E;

/// The normal attacks standing, crouching, jumping straight up and to a side: the sound and the number
/// of each strength of the punches and of the kicks.
const NORMAL: [[(u16, u16); 6]; 4] = [
    [(0, 2), (1, 4), (2, 4), (2, 4), (2, 4), (2, 4)],
    [(0, 6), (0, 6), (0, 6), (0, 8), (1, SLIDE), (1, SLIDE)],
    [(0, JUMPING); 6],
    [(0, JUMPING + 2); 6],
];

const THROW_AREA: Area = [-38, 53, 34, 27];
const DIVE_AREA: Area = [0, 53, 60, 16];
const SLAM_AREA: Area = [-31, 53, 30, 16];
/// Higher than this over the ground he can throw in the air.
const THROW_HEIGHT: u16 = 0x40;
const THROW_DAMAGE: u8 = 0x0C;
const DIVE_DAMAGE: u8 = 0x0D;
const SLAM_PLACE: (i16, i16) = (-0x40, 0);

const SHOUT: u16 = 0x75;
const SLAM_SHOUT: u16 = 0x46;
const ROLL_SOUND: u16 = 0x27;

/// Where he goes from the wall, from the opponent: which ones he chooses among for each dive, and
/// the places.
const WALL_CHOICES: [Table; 2] = [Table(0x3_7B60), Table(0x3_7B70)];
const WALL_PLACES: Table = Table(0x3_7B80);
/// Steps that he takes from each distance, and how much of it he goes in each one.
const WALL_PATHS: [(u16, u8, u32); 3] = [(0x80, 0x80, 1), (0x40, 0x40, 2), (0, 0x20, 3)];
/// How far the claw reaches in the dive.
const CLAW_REACH: (u16, u16) = (0x40, 0x80);
/// Size of a pose, to go to the next one.
const POSE_SIZE: u32 = 0x18;

impl Fighter {
    pub(super) fn vega_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            return self.start_vega(world, opponent, kind);
        } else if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        match self.boss.number {
            SLIDE => self.slide_vega(world, opponent),
            THROW => self.throw_vega(world, opponent),
            DIVE => self.dive_vega(world, opponent),
            SLAM => self.slam_vega(world, opponent),
            ROLL => self.roll_vega(world, opponent),
            TO_WALL => self.jump_to_wall(world),
            ON_WALL => self.leave_wall_vega(world, opponent),
            CLAW_DIVE => self.dive_with_claw(world, opponent),
            _ if self.animation_ended() => self.end_cpu_attack(world, opponent),
            _ => self.advance_pose(world.program),
        }
    }

    /// Shows a move by its number (`0x3813E`).
    fn show_vega(&mut self, program: &Program, number: u16) -> Result<(), DataError> {
        let offset = word(program, program.at(MOVES) + u32::from(number))? as i16;
        self.show_at(program, program.at(MOVES).wrapping_add_signed(offset.into()))
    }

    /// Starts to do it.
    fn start_vega_move(&mut self, program: &Program, number: u16) -> Result<(), DataError> {
        self.boss.number = number;
        self.show_vega(program, number)
    }

    /// Holds the opponent if the order is to try it. Returns the number of the throw (`0x37FC2`).
    fn hold_vega(
        &mut self,
        program: &Program,
        opponent: &mut Fighter,
    ) -> Result<Option<u16>, DataError> {
        let asked = self.cpu.plan.attack;
        let crouching = matches!(self.state, State::Attack { kind: Attack::Crouching, .. });
        if crouching || !asked.near {
            return Ok(None);
        }
        let (area, in_air, number) = if asked.is_special {
            (DIVE_AREA, true, DIVE)
        } else if self.airborne {
            (THROW_AREA, true, THROW)
        } else {
            (SLAM_AREA, false, SLAM)
        };
        Ok(self.grab(opponent, program, area, in_air)?.then_some(number))
    }

    fn start_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        self.boss.step = 0;
        if let Some(number) = self.hold_vega(program, opponent)? {
            return self.start_vega_move(program, number);
        } else if asked.is_special {
            let (speed, brake, number) = if asked.kind == 0 {
                (0x500, (0, 0x100), ROLL)
            } else {
                self.attacking = false;
                (0x380, (self.towards(5), 0x58), TO_WALL)
            };
            (self.velocity, self.deceleration) = ((self.towards(speed), 0x800), brake);
            return self.start_vega_move(program, number);
        }
        self.start_normal_vega(world, usize::from(kind == Attack::Crouching))
    }

    fn start_normal_vega(&mut self, world: &mut World, group: usize) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let button = usize::from(asked.strength / 2 + if asked.kind != 0 { 3 } else { 0 });
        let (sound, number) = NORMAL[group][button];
        world.sounds.push(orders::SWING + sound);
        self.start_vega_move(world.program, number)
    }

    /// `0x37836`
    pub(super) fn vega_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let high = (self.pixel_y() - Self::GROUND) as u16 >= THROW_HEIGHT;
        if self.cpu.plan.attack.near
            && high
            && let Some(number) = self.hold_vega(world.program, opponent)?
        {
            self.boss.step = 0;
            self.state = State::Attack { kind: Attack::Standing, started: true };
            return self.start_vega_move(world.program, number);
        }
        self.start_normal_vega(world, 2 + usize::from(self.velocity.0 != 0))
    }

    /// `0x37958`
    fn slide_vega(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.boss.step == 0 {
            self.boss.step = 2;
            self.velocity = (self.towards(0xA00), 0);
            self.deceleration = (self.towards(0x80), 0);
        } else if self.pose_mark() != 0 && self.velocity.0 != 0 {
            self.move_in_air();
            return Ok(());
        } else if self.has_stopped() {
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// The pose is the last one, for these moves.
    pub(in crate::fight) fn has_stopped(&self) -> bool {
        self.pose.flags >> 8 != 0
    }

    /// Rolls with the claw, and hits once more (`0x379F8`).
    fn roll_vega(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        match self.boss.step {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 2;
                    self.airborne = true;
                    world.sounds.push(ROLL_SOUND);
                }
            }
            2 => {
                if self.pose_mark() != 0 {
                    self.boss.step = 4;
                    self.set_pixel_y(Self::GROUND);
                    self.airborne = false;
                }
                self.move_in_air();
                self.touches_ground();
            }
            _ if self.has_stopped() => {
                return self.end_special(world, opponent);
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// `0x37D5E`
    fn throw_vega(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 {
            self.boss.step = 2;
            self.faces_right = self.cpu.plan.attack.to_right;
            self.opponent_at_right = self.faces_right;
        }
        match self.boss.step {
            2 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 4;
                }
                self.advance_pose(program)
            }
            4 => {
                if self.pose_mark() == 0 {
                    self.move_in_air();
                    if !self.touches_ground() {
                        return self.advance_pose(program);
                    }
                    self.cpu.plan.jumps = false;
                    self.show_vega(program, LAND_WITH_THROW)?;
                }
                self.boss.step = 6;
                self.release(world, opponent, self.faces_right, THROW_DAMAGE, Toss::Normal)
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    self.cpu.plan.jumps = false;
                    return self.land_from_attack(world, opponent);
                }
                self.advance_pose(program)
            }
        }
    }

    /// From the wall, he holds the opponent and falls on his back with them (`0x37DDA`).
    fn dive_vega(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 {
            self.boss.step = 2;
            let attack = &mut self.cpu.plan.attack;
            (attack.near, attack.strength, attack.kind) = (true, 2, 0);
            self.show_vega(program, LOOK_FOR_THROW)?;
            self.faces_right = self.velocity.0 >= 0;
            world.sounds.push(SHOUT);
        }
        if self.boss.step == 4 {
            self.boss.timer -= 1;
            if self.boss.timer > 0 {
                return Ok(());
            }
            self.boss.step = 6;
        }
        match self.boss.step {
            2 => {
                self.cpu.untouchable = self.velocity.1 >= 0;
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                } else if self.pose_mark() == 0 && self.hold_vega(program, opponent)?.is_some() {
                    self.boss.step = 8;
                    self.faces_right = !self.cpu.plan.attack.to_right;
                    self.opponent_at_right = self.faces_right;
                    if self.pixel_y() < 0x40 {
                        self.set_pixel_y(Self::GROUND);
                        self.boss.step = 4;
                        (self.velocity, self.deceleration) = ((-0x10, 0x600), (0, 0x80));
                        self.boss.timer = 8;
                    }
                    return self.show_vega(program, DIVE);
                }
            }
            6 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.boss.step = 8;
                }
            }
            8 => {
                (self.velocity, self.deceleration.0) = ((0, 0), 0);
                if self.pose_mark() != 0 {
                    self.boss.step = 0xA;
                    return Ok(());
                }
            }
            0xA => {
                if self.touches_ground() {
                    self.boss.step = 0xC;
                    return self.drop_opponent(world, opponent, DIVE_DAMAGE);
                }
                self.move_in_air();
                return Ok(());
            }
            _ if self.has_stopped() => {
                self.opponent_at_right = self.faces_right;
                return self.end_special(world, opponent);
            }
            _ => {}
        }
        self.advance_pose(program)
    }

    /// `0x37F3E`
    fn slam_vega(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.boss.step == 0 {
            self.boss.step = 2;
            self.faces_right = self.cpu.plan.attack.to_right;
            self.opponent_at_right = !self.faces_right;
            world.sounds.push(SLAM_SHOUT);
        }
        if self.boss.step == 2 {
            if self.pose_mark() != 0 {
                self.boss.step = 4;
                return self.drop_opponent(world, opponent, THROW_DAMAGE);
            }
        } else if self.has_stopped() {
            self.opponent_at_right = self.faces_right;
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// Unlike the others who slam, neither of them stops.
    fn drop_opponent(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        damage: u8,
    ) -> Result<(), DataError> {
        self.slam(world, opponent, damage, Toss::Slam, (HIT_STRONG, SLAM_PLACE))?;
        (self.hitstop, opponent.hitstop) = (0, 0);
        Ok(())
    }

    /// `0x37A5C`
    fn jump_to_wall(&mut self, world: &mut World) -> Result<(), DataError> {
        match self.boss.step {
            0 => {
                if self.pose_mark() != 0 {
                    self.boss.step = 2;
                    self.airborne = true;
                }
            }
            2 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 4;
                }
                self.move_in_air();
            }
            4 => {
                if self.has_stopped() {
                    self.boss.on_wall = true;
                    self.boss.step = 6;
                }
            }
            _ if self.has_stopped() => {
                self.boss.step = 0;
                return self.start_vega_move(world.program, ON_WALL);
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// Goes to a side of the opponent, and dives (`0x37ACE`).
    fn leave_wall_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let throws = self.cpu.plan.attack.kind != 2;
        match self.boss.step {
            0 => {
                self.boss.step = 2;
                let choices = program.at(WALL_CHOICES[usize::from(throws)]);
                let place =
                    super::super::byte(program, choices + u32::from(world.rng.next() % 16))?;
                let place = program.at(WALL_PLACES) + u32::from(place);
                let dx = opponent.pixel_x() + word(program, place)? as i16 - self.pixel_x();
                let dy = Self::GROUND + word(program, place + 2)? as i16 - self.pixel_y();
                let far = dx.unsigned_abs();
                let path = WALL_PATHS.iter().find(|path| far >= path.0);
                let &(_, steps, shift) = path.unwrap_or(&WALL_PATHS[2]);
                self.boss.timer = steps;
                self.velocity = (dx << shift, dy << shift);
                return Ok(());
            }
            2 | 4 if world.outcome.is_some() => {
                self.boss.step += 2;
                (self.velocity, self.deceleration) = ((0, 0), (0, 0xB0));
                return self.show_vega(program, DROP);
            }
            2 => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 {
                    self.boss.step = 4;
                    return self.show_vega(program, JUMP_FROM_WALL);
                }
                self.keep_moving();
            }
            4 => {
                if self.has_stopped() {
                    self.aim_dive(opponent);
                    self.boss.on_wall = false;
                    self.boss.step = 0;
                    self.boss.number = if throws { DIVE } else { CLAW_DIVE };
                }
                self.cpu.untouchable = true;
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                }
                return Ok(());
            }
        }
        self.advance_pose(program)
    }

    fn aim_dive(&mut self, opponent: &Fighter) {
        self.attacking = true;
        self.velocity = (
            (opponent.pixel_x() - self.pixel_x()) << 3,
            ((opponent.pixel_y() - self.pixel_y()) << 3).wrapping_add(0x1400),
        );
        self.deceleration = (0, 0x140);
    }

    /// `0x37C72`
    fn dive_with_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 {
            self.boss.step = 2;
            self.aim_dive(opponent);
            self.faces_right = self.velocity.0 >= 0;
            world.sounds.push(SHOUT);
            self.cpu.untouchable = true;
            return self.show_vega(program, CLAW_DIVE);
        }
        self.cpu.untouchable = self.velocity.1 >= 0;
        if self.boss.step == 2 && self.has_stopped() && self.velocity.1 < 0 {
            let dx = (self.pixel_x() - opponent.pixel_x()).unsigned_abs();
            let dy = (self.pixel_y() - opponent.pixel_y()).unsigned_abs();
            if dx < CLAW_REACH.0 && dy < CLAW_REACH.1 {
                self.boss.step = 4;
                return self.show_at(program, self.pose.address + POSE_SIZE);
            }
        }
        if self.velocity.1 < 0 && self.touches_ground() {
            return self.land_from_attack(world, opponent);
        } else if self.pose_mark() == 0 {
            self.move_in_air();
        }
        self.advance_pose(program)
    }
}

/// Parts of the flips backwards that he does instead of guarding, and their speeds.
const FLIP: u16 = 0x42;
const FLIP_SPEEDS: [i16; 2] = [0xA00, 0x500];
const FLIP_PAUSE: u8 = 10;

impl Fighter {
    /// Flips away from the opponent instead of guarding (`0x2AA1E`).
    pub(in crate::fight) fn start_flips(&mut self, world: &World) -> Result<(), DataError> {
        self.state = State::Flips;
        self.boss.step = 0;
        self.show_entry(world.program, FLIP, 0).map(drop)
    }

    /// `0x381E6`
    pub(in crate::fight) fn advance_flips(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 {
            self.boss.step = 2;
            self.velocity = (-self.towards(0x300), FLIP_SPEEDS[0]);
            self.deceleration = (0, 0xA0);
        }
        if self.boss.step == 2 {
            self.advance_pose(program)?;
            if self.pose_mark() != 0 {
                return Ok(());
            }
            self.boss.step = 4;
            world.sounds.push(ROLL_SOUND);
        }
        match self.boss.step {
            4 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.boss.step = 6;
                }
                self.move_in_air();
            }
            6 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.boss.step = 8;
                    self.velocity.1 = 0;
                    world.sounds.push(orders::LAND);
                }
            }
            8 => {
                self.advance_pose(program)?;
                if self.pose_mark() == 2 {
                    self.boss.step = 0xA;
                    self.velocity.1 = FLIP_SPEEDS[1];
                    self.boss.timer = FLIP_PAUSE;
                }
            }
            _ => {
                self.boss.timer = self.boss.timer.wrapping_sub(1);
                if self.boss.timer == 0 {
                    world.sounds.push(ROLL_SOUND);
                }
                self.move_in_air();
                if self.touches_ground() {
                    self.cpu.plan.guards = false;
                    self.cpu.plan.flips = false;
                    self.prepare_landing(world, opponent)?;
                    return self.move_cpu(world, opponent);
                }
                self.advance_pose(program)?;
            }
        }
        Ok(())
    }
}
