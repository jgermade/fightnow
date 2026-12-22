//! One player: what they are doing and how they move.

use super::{
    input,
    motion::{self, Motion},
};
use crate::{DataError, animation::Pose, rng::Rng, rom::Program};

/// Walking speeds: 16 bytes per character.
const WALK_TABLE: u32 = 0x2_D1E6;
/// Jumps: 4 per character, 8 bytes each.
const JUMP_TABLE: u32 = 0x2_D066;
/// Times between random numbers when standing still.
const STILL_TABLE: u32 = 0x2_87A0;

/// What sets a character apart, as places in the program ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Character {
    /// Position in the tables ordered by character.
    pub index: u8,
    /// Address of the table of animations.
    actions: u32,
}

/// Ryu.
pub const RYU: Character = Character { index: 0, actions: 0x7_6BF6 };
/// Ken.
pub const KEN: Character = Character { index: 4, actions: 0x5_D136 };

/// Made-up character of the tests.
#[cfg(test)]
pub(super) const TEST: Character = Character { index: 0, actions: 0x100 };

/// Actions of the table of animations.
#[derive(Clone, Copy)]
enum Action {
    /// Variants: walk forward, walk back and, twice, stand.
    Stand = 0,
    Crouch = 2,
    Rise = 3,
    /// Variants: forward, back and, twice, straight up.
    Jump = 4,
    Land = 5,
    Turn = 6,
    TurnCrouching = 7,
}

/// What a player is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Waiting for the fight to start. The first step starts to stand.
    Ready,
    /// Standing or walking.
    Stand,
    /// Crouching, or standing up again if `rising`.
    Crouch {
        /// Down is no longer held.
        rising: bool,
    },
    /// Jumping.
    Jump(JumpPhase),
    /// Turning around.
    Turn {
        /// Without standing up.
        crouching: bool,
    },
}

/// Parts of a jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JumpPhase {
    /// Still on the ground.
    Start,
    /// In the air.
    Air,
    /// Back on the ground, with the steps left until the player can walk.
    Landing(u8),
}

/// An edge of the screen that stops a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Wall {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
}

/// A player in a fight. Positions have 16 fractional bits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fighter {
    /// Who they are.
    pub character: Character,
    /// Horizontal position in the stage.
    pub x: i32,
    /// Height. The ground is at [`GROUND`](Self::GROUND).
    pub y: i32,
    /// Horizontal and vertical velocity, with 8 fractional bits.
    pub velocity: (i16, i16),
    /// Taken from the velocity on every step in the air.
    pub deceleration: (i16, i16),
    /// Facing right.
    pub faces_right: bool,
    /// The opponent is at the right, so the player should face there.
    pub opponent_at_right: bool,
    /// What they are doing.
    pub state: State,
    /// In the air.
    pub airborne: bool,
    /// The edge of the screen they are against.
    pub wall: Option<Wall>,
    /// What is shown.
    pub pose: Pose,
    /// Steps left of the pose.
    pub timer: u16,
    /// Stick, as [`read_direction`](Self::read_direction) leaves it.
    direction: u8,
    /// The direction that the animation shows.
    shown_direction: u8,
    motions: [Motion; 3],
    still_timer: u8,
}

impl Fighter {
    /// Height of the ground.
    pub const GROUND: i16 = 40;
    /// Room that a player takes at the edges of the screen.
    pub const HALF_WIDTH: i16 = 40;

    /// A player at the start of a fight. The first step gives them a pose.
    pub fn ready(character: Character, x: i16, faces_right: bool) -> Self {
        Self {
            character,
            x: i32::from(x) << 16,
            y: i32::from(Self::GROUND) << 16,
            velocity: (0, 0),
            deceleration: (0, 0),
            faces_right,
            opponent_at_right: faces_right,
            state: State::Ready,
            airborne: false,
            wall: None,
            pose: Pose {
                address: 0,
                duration: 0,
                flags: 0,
                sprite: 0,
                boxes: [0; 6],
                flip: 0,
                flip_offset: 0,
            },
            timer: 0,
            direction: 2,
            shown_direction: 2,
            motions: [Motion::default(); 3],
            still_timer: 0,
        }
    }

    /// Starts the animation of standing or walking.
    fn show_standing(&mut self, program: &Program) -> Result<(), DataError> {
        self.show(program, Action::Stand, self.relative_direction())
    }

    /// Continues from a pose taken from a dump of the original.
    pub fn resume(
        &mut self,
        program: &Program,
        pose: u32,
        timer: u16,
        still_timer: u8,
    ) -> Result<(), DataError> {
        self.pose = Pose::read(program, pose)?;
        (self.timer, self.still_timer) = (timer, still_timer);
        Ok(())
    }

    /// Horizontal position without the fraction.
    pub fn pixel_x(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// Height without the fraction.
    pub fn pixel_y(&self) -> i16 {
        (self.y >> 16) as i16
    }

    /// Moves to the right.
    pub(super) fn move_pixels(&mut self, pixels: i16) {
        self.x += i32::from(pixels) << 16;
    }

    /// The data of the characters is written for facing left.
    pub(super) fn mirrored(&self, value: i16) -> i16 {
        if self.faces_right { -value } else { value }
    }

    /// Draws a random number from time to time while the player does not walk (`0x28750`). Its
    /// result is only for the computer player.
    pub(super) fn count_standing_still(
        &mut self,
        program: &Program,
        held: u16,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let down = held & input::DOWN != 0;
        let up = held & input::UP != 0;
        let sideways = held & (input::LEFT | input::RIGHT) != 0;
        if self.pixel_y() != Self::GROUND || (!down && (up || (sideways && self.wall.is_none()))) {
            self.still_timer = 0;
            return Ok(());
        }
        self.still_timer = self.still_timer.saturating_sub(1);
        if self.still_timer == 0 {
            let address = STILL_TABLE + u32::from(rng.next() % 16);
            self.still_timer = program.u8(address).ok_or(DataError { address })?;
        }
        Ok(())
    }

    /// Advances one step (`0x2AB98`).
    pub(super) fn step(
        &mut self,
        program: &Program,
        held: u16,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let direction = self.toward_left(held);
        motion::follow(program, &mut self.motions, direction, rng)?;
        let down = held & input::DOWN != 0;
        let up = held & input::UP != 0;
        let turned = self.opponent_at_right != self.faces_right;
        match self.state {
            State::Ready => {
                self.state = State::Stand;
                self.show_standing(program)?;
                self.stand(program, held)
            }
            State::Stand => self.stand(program, held),
            State::Crouch { rising } => {
                self.advance_pose(program)?;
                if turned {
                    self.turn(program, held)
                } else if down && rising {
                    self.state = State::Crouch { rising: false };
                    self.continue_as(program, Action::Crouch)
                } else if down {
                    Ok(())
                } else if up {
                    self.jump(program, held)
                } else if rising {
                    if self.animation_ended() { self.start_standing(program, held) } else { Ok(()) }
                } else if self.pose_mark() == 2 {
                    // Too late to go back: first the pose has to end.
                    Ok(())
                } else {
                    self.state = State::Crouch { rising: true };
                    self.continue_as(program, Action::Rise)
                }
            }
            State::Jump(JumpPhase::Start) => {
                self.advance_pose(program)?;
                if self.pose_mark() == 0 {
                    self.state = State::Jump(JumpPhase::Air);
                    self.airborne = true;
                }
                Ok(())
            }
            State::Jump(JumpPhase::Air) => self.fly(program),
            State::Jump(JumpPhase::Landing(left)) => {
                if turned {
                    self.turn(program, held)
                } else if down {
                    self.crouch(program)
                } else if up {
                    self.jump(program, held)
                } else if left == 1 {
                    self.start_standing(program, held)
                } else {
                    self.state = State::Jump(JumpPhase::Landing(left - 1));
                    Ok(())
                }
            }
            State::Turn { crouching } => {
                self.advance_pose(program)?;
                if !down && !crouching && held & (input::LEFT | input::RIGHT) != 0 {
                    self.start_standing(program, held)
                } else if !down && up {
                    self.jump(program, held)
                } else if self.animation_ended() {
                    if down {
                        self.end_turn_crouching(program, held)
                    } else {
                        self.start_standing(program, held)
                    }
                } else if down != crouching {
                    self.state = State::Turn { crouching: down };
                    let action = if down { Action::TurnCrouching } else { Action::Turn };
                    self.continue_as(program, action)
                } else {
                    Ok(())
                }
            }
        }
    }

    /// Stops at the edges of the screen (`0x2D98`). Only whole pixels change.
    pub(super) fn keep_on_screen(&mut self, left: i16, width: i16) {
        self.wall = None;
        let (first, last) = (left + Self::HALF_WIDTH, left + width - Self::HALF_WIDTH);
        if self.pixel_x() <= first {
            self.wall = Some(Wall::Left);
            self.move_pixels(first - self.pixel_x());
        }
        if self.pixel_x() >= last {
            self.wall = Some(Wall::Right);
            self.move_pixels(last - self.pixel_x());
        }
    }

    fn start_standing(&mut self, program: &Program, held: u16) -> Result<(), DataError> {
        self.state = State::Stand;
        self.read_direction(held);
        self.direction |= 2;
        self.shown_direction = self.direction;
        self.show_standing(program)?;
        self.stand(program, held)
    }

    fn stand(&mut self, program: &Program, held: u16) -> Result<(), DataError> {
        self.read_direction(held);
        if self.opponent_at_right != self.faces_right {
            return self.turn(program, held);
        } else if held & input::DOWN != 0 {
            return self.crouch(program);
        } else if held & input::UP != 0 {
            return self.jump(program, held);
        }
        if self.direction != self.shown_direction {
            self.shown_direction = self.direction;
            self.show_standing(program)?;
        }
        self.advance_pose(program)?;
        let speed = match self.relative_direction() {
            variant @ 0..=1 => {
                let entry = 16 * u32::from(self.character.index) + 4 * u32::from(variant);
                let address = WALK_TABLE + entry;
                program.i16(address).ok_or(DataError { address })?
            }
            _ => 0,
        };
        self.x += i32::from(self.mirrored(speed)) << 8;
        Ok(())
    }

    fn crouch(&mut self, program: &Program) -> Result<(), DataError> {
        self.state = State::Crouch { rising: false };
        self.show(program, Action::Crouch, 0)
    }

    /// Starts to turn around (`0x2CF60`).
    fn turn(&mut self, program: &Program, held: u16) -> Result<(), DataError> {
        self.faces_right = self.opponent_at_right;
        if held & input::DOWN != 0 {
            self.state = State::Turn { crouching: true };
            self.show(program, Action::TurnCrouching, 0)
        } else if held & input::UP != 0 {
            self.jump(program, held)
        } else if held & (input::LEFT | input::RIGHT) != 0 {
            self.start_standing(program, held)
        } else {
            self.state = State::Turn { crouching: false };
            self.show(program, Action::Turn, 0)
        }
    }

    /// Goes on crouching, already down, in the same step (`0x2AD4E`).
    fn end_turn_crouching(&mut self, program: &Program, held: u16) -> Result<(), DataError> {
        self.state = State::Crouch { rising: false };
        self.show(program, Action::Crouch, 2)?;
        self.advance_pose(program)?;
        if self.opponent_at_right != self.faces_right { self.turn(program, held) } else { Ok(()) }
    }

    /// Prepares a jump (`0x2D008`).
    fn jump(&mut self, program: &Program, held: u16) -> Result<(), DataError> {
        self.state = State::Jump(JumpPhase::Start);
        self.read_direction(held);
        let variant = self.relative_direction();
        let entry = 32 * u32::from(self.character.index) + 8 * u32::from(variant);
        let address = JUMP_TABLE + entry;
        let word = |at| program.i16(address + at).ok_or(DataError { address });
        self.velocity = (self.mirrored(word(0)?), word(4)?);
        self.deceleration = (self.mirrored(word(2)?), word(6)?);
        self.show(program, Action::Jump, variant)
    }

    fn fly(&mut self, program: &Program) -> Result<(), DataError> {
        self.velocity.0 -= self.deceleration.0;
        self.velocity.1 -= self.deceleration.1;
        self.x += i32::from(self.velocity.0) << 8;
        self.y += i32::from(self.velocity.1) << 8;
        if self.velocity.1 < 0 && self.pixel_y() < Self::GROUND {
            // Only the whole part is corrected.
            self.y = i32::from(Self::GROUND) << 16 | (self.y & 0xFFFF);
            self.state = State::Jump(JumpPhase::Landing(7));
            self.airborne = false;
            return self.show(program, Action::Land, 0);
        }
        self.advance_pose(program)
    }

    /// Bit 0 is right. Bit 1 means that the stick is centered, and then bit 0 stays as it was.
    fn read_direction(&mut self, held: u16) {
        self.direction = if held & input::RIGHT != 0 {
            1
        } else if held & input::LEFT != 0 {
            0
        } else {
            self.direction | 2
        };
    }

    /// The direction as variant of an animation: 0 forward, 1 back, 2 and 3 none.
    fn relative_direction(&self) -> u8 {
        self.direction ^ u8::from(self.faces_right)
    }

    /// The input as if the player faced left.
    fn toward_left(&self, held: u16) -> u16 {
        let sides = if self.faces_right { (held & 1) << 1 | (held >> 1) & 1 } else { held & 3 };
        held & (input::UP | input::DOWN) | sides
    }

    fn show(&mut self, program: &Program, action: Action, variant: u8) -> Result<(), DataError> {
        let word = |address| program.u16(address).map(u32::from).ok_or(DataError { address });
        let list = self.character.actions + word(self.character.actions + 2 * action as u32)?;
        let first = list + word(list + 2 * u32::from(variant))?;
        self.pose = Pose::read(program, first)?;
        self.timer = self.pose.duration;
        Ok(())
    }

    /// Changes to the matching pose of another animation, without starting its time again.
    fn continue_as(&mut self, program: &Program, action: Action) -> Result<(), DataError> {
        let timer = self.timer;
        self.show(program, action, self.pose_mark())?;
        self.timer = timer;
        Ok(())
    }

    fn advance_pose(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = self.timer.wrapping_sub(1);
        if self.timer == 0 {
            self.pose = Pose::read(program, self.pose.next(program)?)?;
            self.timer = self.pose.duration;
        }
        Ok(())
    }

    /// The low byte of the flags, whose meaning depends on the animation.
    fn pose_mark(&self) -> u8 {
        self.pose.flags as u8
    }

    fn animation_ended(&self) -> bool {
        self.pose.flags & 0x8000 != 0
    }
}
