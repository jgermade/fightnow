//! A player: what they are doing, and how they move.

use super::{Edge, FLOOR, Stick, View};
use crate::{
    DataError,
    alpha::character::{Area, Boxes, Character, Frame, List, Motion, Style, Way},
    rom::Memory,
};

/// What a player is doing (`$6` and `$7`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Action {
    /// Standing still. It starts in the next step.
    #[default]
    Start,
    /// Standing still.
    Stand,
    /// Crouched and still.
    Crouch,
    /// Going down. It starts in the next step.
    StartGoDown,
    /// Going down.
    GoDown,
    /// Going up. It starts in the next step.
    StartGoUp,
    /// Going up.
    GoUp,
    /// Walking.
    Walk,
    /// Jumping.
    Jump(Jump),
    /// Turning around, crouched or not.
    Turn {
        /// Whether they are crouched.
        is_low: bool,
    },
}

/// The parts of a jump.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Jump {
    /// Still on the floor.
    Ready,
    /// In the air.
    Air,
    /// On the floor again.
    Land,
    /// Against the edge of the view, to jump from it.
    Wall,
}

impl Action {
    /// The numbers that the original has for it.
    pub fn numbers(self) -> [u8; 2] {
        match self {
            Self::Start => [0, 0],
            Self::Stand => [0, 2],
            Self::Crouch => [0, 4],
            Self::StartGoDown => [2, 0],
            Self::GoDown => [2, 2],
            Self::StartGoUp => [2, 4],
            Self::GoUp => [2, 6],
            Self::Walk => [4, 2],
            Self::Jump(Jump::Ready) => [6, 0],
            Self::Jump(Jump::Air) => [6, 2],
            Self::Jump(Jump::Land) => [6, 4],
            Self::Jump(Jump::Wall) => [6, 0xA],
            Self::Turn { is_low: false } => [8, 0],
            Self::Turn { is_low: true } => [8, 2],
        }
    }
}

/// The animations of the first list that are used here.
mod animations {
    pub const STAND: u8 = 0;
    pub const CROUCH: u8 = 1;
    pub const FORWARD: u8 = 2;
    pub const BACK: u8 = 3;
    /// Each of these comes with others after it, and the mark of the last frame says which one to use.
    pub const GO_UP: u8 = 4;
    pub const GO_DOWN: u8 = 7;
    pub const TURN: u8 = 0xA;
    pub const TURN_LOW: u8 = 0xD;
    pub const READY: u8 = 0x10;
    pub const LAND: u8 = 0x11;
    pub const JUMP: u8 = 0x12;
    pub const JUMP_FORWARD: u8 = 0x13;
    pub const JUMP_BACK: u8 = 0x14;
    /// Against the edge of the view. *M. Bison* has something else there: how he starts to stand.
    pub const WALL: u8 = 0x30;
}

/// *M. Bison*, who floats.
const BISON: u8 = 10;
/// Who can jump from the edges: *Chun-Li*, *Guy* and *Vega* (`0x2B6AC`).
const CLIMBERS: [u8; 3] = [4, 7, 28];

/// Where a player is in an animation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Animation {
    /// What is seen.
    pub frame: Frame,
    /// Steps left of it.
    pub steps: u8,
    /// `$33`: the flags of the frame, or all of them when the animation has ended.
    flags: u8,
}

impl Animation {
    fn new(frame: Frame) -> Self {
        Self { frame, steps: frame.steps, flags: frame.flags }
    }

    /// Whether it ends, or starts again, with this frame.
    pub fn is_over(&self) -> bool {
        self.flags & 0x80 != 0
    }

    /// Goes on for a step (`0x2A7EA`).
    fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.steps = self.steps.wrapping_sub(1);
        if self.steps == 0 {
            match self.frame.next(program)? {
                Some(address) => *self = Self::new(Frame::read(program, address)?),
                None => self.flags = 0xFF,
            }
        } else if self.steps == 1 && self.frame.flags & 0x40 != 0 {
            self.flags = 0xFF;
        }
        Ok(())
    }
}

/// A player.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// Who they are, and with which style.
    pub character: Character,
    /// Place in the stage, with 16 bits of fraction.
    pub x: i32,
    /// Upwards, in the same way.
    pub y: i32,
    /// How they move in the air, or walk.
    pub motion: Motion,
    /// Where they look (`$B`).
    pub looks_right: bool,
    /// Where the other one is, so where they want to look (`$2C9`).
    pub wants_right: bool,
    /// What they are doing.
    pub action: Action,
    /// What is seen of it.
    pub animation: Animation,
    /// To where they walk or jump (`$3C`).
    pub way: Way,
    /// They are in the air (`$31`).
    pub is_in_air: bool,
    /// They were in the air when the step began (`$2D8`).
    pub was_in_air: bool,
    /// The edge of the view that stopped them in this step (`$AC`).
    pub edge: Option<Edge>,
    /// See [`Character::half_width`].
    pub half_width: i16,
}

impl Default for Player {
    /// Nobody in particular, at the start of the stage.
    fn default() -> Self {
        let frame = Frame {
            address: 0,
            steps: 1,
            mark: 0,
            flags: 0,
            sprite: 0,
            boxes: 0,
            attack: 0,
            action: 0,
            rise: 0,
        };
        Self {
            character: Character { index: 0, style: Style::A },
            x: 0,
            y: FLOOR,
            motion: Motion::default(),
            looks_right: true,
            wants_right: true,
            action: Action::Start,
            animation: Animation::new(frame),
            way: Way::None,
            is_in_air: false,
            was_in_air: false,
            edge: None,
            half_width: 0,
        }
    }
}

impl Player {
    pub(super) fn new(
        program: &Memory,
        character: Character,
        x: i32,
        looks_right: bool,
    ) -> Result<Self, DataError> {
        let frame = character.first_frame(program, List::Common, animations::STAND)?;
        Ok(Self {
            character,
            x,
            looks_right,
            wants_right: looks_right,
            animation: Animation::new(frame),
            half_width: character.half_width(program)?,
            ..Self::default()
        })
    }

    /// Makes them stand still, or about to, with a frame that is already seen. It is for comparisons.
    pub fn resume(&mut self, is_standing: bool, frame: Frame, steps: u8) {
        self.action = if is_standing { Action::Stand } else { Action::Start };
        self.animation = Animation { steps, ..Animation::new(frame) };
    }

    /// The column where they are, without the fraction.
    pub fn column(&self) -> i16 {
        (self.x >> 16) as i16
    }

    /// How far up they are, without the fraction.
    pub fn row(&self) -> i16 {
        (self.y >> 16) as i16
    }

    /// The boxes of what they are doing.
    pub fn boxes(&self, program: &Memory) -> Result<Boxes, DataError> {
        self.character.boxes(program, &self.animation.frame)
    }

    /// Whether others push them as somebody in the air, which is also so in the step in which they land.
    pub(super) fn counts_as_in_air(&self) -> bool {
        self.is_in_air || self.was_in_air
    }

    /// Where the middle of a box is in the stage.
    pub fn center(&self, area: &Area) -> [i16; 2] {
        // The boxes are those of who looks to the left.
        let x = if self.looks_right { area.x.wrapping_neg() } else { area.x };
        [self.column().wrapping_add(x), self.row().wrapping_add(area.y)]
    }

    /// Goes on for a step (`0x27B3E`).
    pub(super) fn step(
        &mut self,
        program: &Memory,
        stick: Stick,
        view: &View,
    ) -> Result<(), DataError> {
        let forward = if self.looks_right { stick.right } else { stick.left };
        let back = if self.looks_right { stick.left } else { stick.right };
        let asked = Asked { forward, back, down: stick.down, up: stick.up };
        let edge = self.edge.take();
        self.was_in_air = self.is_in_air;
        match self.action {
            Action::Start => {
                // *M. Bison* comes down from floating.
                let is_bison = self.character.index == BISON;
                self.show(program, if is_bison { animations::WALL } else { animations::STAND })?;
                self.action = Action::Stand;
                self.stand(program, asked)?;
            }
            Action::Stand => self.stand(program, asked)?,
            Action::Crouch => self.crouch(program, asked)?,
            Action::StartGoDown => {
                self.action = Action::GoDown;
                self.go_down(program, asked)?;
            }
            Action::GoDown => self.go_down(program, asked)?,
            Action::StartGoUp => {
                self.action = Action::GoUp;
                self.go_up(program, asked)?;
            }
            Action::GoUp => self.go_up(program, asked)?,
            Action::Walk => self.walk(program, asked)?,
            Action::Jump(jump) => self.jump(program, asked, jump, edge, stick)?,
            Action::Turn { is_low } => self.turn(program, asked, is_low)?,
        }
        self.stay_inside(view);
        Ok(())
    }

    fn show(&mut self, program: &Memory, index: u8) -> Result<(), DataError> {
        let frame = self.character.first_frame(program, List::Common, index)?;
        self.animation = Animation::new(frame);
        Ok(())
    }

    /// Shows the one of a few animations that the frame says.
    fn show_marked(&mut self, program: &Memory, first: u8) -> Result<(), DataError> {
        self.show(program, first.wrapping_add(self.animation.frame.mark))
    }

    fn start(&mut self, program: &Memory, action: Action, index: u8) -> Result<(), DataError> {
        self.action = action;
        self.show(program, index)
    }

    fn start_standing(&mut self, program: &Memory) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        self.is_in_air = false;
        self.y = FLOOR;
        self.start(program, Action::Start, animations::STAND)
    }

    fn start_crouch(&mut self, program: &Memory) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        self.is_in_air = false;
        self.y = FLOOR;
        self.start(program, Action::Crouch, animations::CROUCH)
    }

    fn has_to_turn(&self) -> bool {
        self.looks_right != self.wants_right
    }

    fn start_turn(&mut self, program: &Memory, is_low: bool) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        let index = if is_low { animations::TURN_LOW } else { animations::TURN };
        self.start(program, Action::Turn { is_low }, index)
    }

    fn start_walk(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        self.way = if asked.forward { Way::Forward } else { Way::Back };
        let speed = self.character.walk(program, self.way)?;
        self.motion.x = if self.looks_right { -speed } else { speed };
        let index = if asked.forward { animations::FORWARD } else { animations::BACK };
        self.start(program, Action::Walk, index)
    }

    fn start_jump(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        self.way = asked.way();
        self.take_off(program)?;
        self.start(program, Action::Jump(Jump::Ready), animations::READY)
    }

    /// The speeds of a jump to the side that was asked for (`0x2AA76`).
    fn take_off(&mut self, program: &Memory) -> Result<(), DataError> {
        self.motion = self.character.jump(program, self.way)?;
        if self.looks_right {
            self.motion.x = -self.motion.x;
            self.motion.more_x = -self.motion.more_x;
        }
        Ok(())
    }

    fn stand(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if self.has_to_turn() {
            self.start_turn(program, false)
        } else if asked.down {
            self.start(program, Action::StartGoDown, animations::GO_DOWN)
        } else if asked.up {
            self.start_jump(program, asked)
        } else if asked.is_to_a_side() {
            self.start_walk(program, asked)
        } else {
            self.animation.step(program)
        }
    }

    fn crouch(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if self.has_to_turn() {
            self.start_turn(program, true)
        } else if !asked.down {
            self.start(program, Action::StartGoUp, animations::GO_UP)
        } else {
            self.animation.step(program)
        }
    }

    fn go_down(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if asked.up {
            return self.start_jump(program, asked);
        }
        if !asked.down {
            if asked.is_to_a_side() {
                return self.start_walk(program, asked);
            }
            self.action = Action::StartGoUp;
            return self.show_marked(program, animations::GO_UP);
        }
        if self.has_to_turn() {
            self.start_turn(program, false)
        } else if self.animation.is_over() {
            self.start_crouch(program)
        } else {
            self.animation.step(program)
        }
    }

    fn go_up(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if asked.up {
            self.start_jump(program, asked)
        } else if asked.down {
            self.action = Action::StartGoDown;
            self.show_marked(program, animations::GO_DOWN)
        } else if self.has_to_turn() {
            self.start_turn(program, false)
        } else if self.animation.is_over() {
            self.start_standing(program)
        } else {
            self.animation.step(program)
        }
    }

    fn walk(&mut self, program: &Memory, asked: Asked) -> Result<(), DataError> {
        if asked.up {
            return self.start_jump(program, asked);
        }
        if asked.down {
            return self.start(program, Action::StartGoDown, animations::GO_DOWN);
        }
        if !asked.forward && !asked.back {
            self.start_standing(program)?;
            return if self.character.index == BISON {
                self.show(program, animations::WALL)
            } else {
                Ok(())
            };
        }
        if self.has_to_turn() {
            return self.start_turn(program, false);
        }
        // The other side was asked for.
        if (self.way == Way::Forward && asked.back) || (self.way == Way::Back && asked.forward) {
            self.start_walk(program, asked)?;
        }
        self.x = self.x.wrapping_add(self.motion.x);
        self.animation.step(program)
    }

    fn turn(&mut self, program: &Memory, asked: Asked, is_low: bool) -> Result<(), DataError> {
        if asked.up {
            return self.start_jump(program, asked);
        }
        if !is_low && asked.is_to_a_side() {
            return self.start_walk(program, asked);
        }
        if is_low != asked.down {
            self.action = Action::Turn { is_low: asked.down };
            let first = if asked.down { animations::TURN_LOW } else { animations::TURN };
            return self.show_marked(program, first);
        }
        if self.animation.is_over() {
            return if is_low { self.start_crouch(program) } else { self.start_standing(program) };
        }
        self.looks_right = self.wants_right;
        self.animation.step(program)
    }

    fn jump(
        &mut self,
        program: &Memory,
        asked: Asked,
        jump: Jump,
        edge: Option<Edge>,
        stick: Stick,
    ) -> Result<(), DataError> {
        let index = match self.way {
            Way::None => animations::JUMP,
            Way::Forward => animations::JUMP_FORWARD,
            Way::Back => animations::JUMP_BACK,
        };
        match jump {
            Jump::Ready if self.animation.is_over() => {
                self.is_in_air = true;
                self.start(program, Action::Jump(Jump::Air), index)
            }
            Jump::Air => {
                if self.fall() {
                    self.y = FLOOR;
                    self.is_in_air = false;
                    return if self.has_to_turn() {
                        self.start_turn(program, false)
                    } else {
                        self.start(program, Action::Jump(Jump::Land), animations::LAND)
                    };
                }
                if self.can_climb(edge, stick) {
                    self.looks_right = edge != Some(Edge::Left);
                    return self.start(program, Action::Jump(Jump::Wall), animations::WALL);
                }
                self.animation.step(program)
            }
            Jump::Land if self.has_to_turn() => self.start_turn(program, false),
            Jump::Land if self.animation.is_over() => {
                if asked.down {
                    self.start(program, Action::StartGoDown, animations::GO_DOWN)
                } else {
                    self.start_standing(program)
                }
            }
            Jump::Wall if self.animation.is_over() => {
                self.way = Way::Forward;
                self.looks_right = !self.looks_right;
                self.take_off(program)?;
                self.start(program, Action::Jump(Jump::Air), animations::JUMP_FORWARD)
            }
            _ => self.animation.step(program),
        }
    }

    /// Moves in the air, and says whether they come to the floor (`0x2AA08`).
    fn fall(&mut self) -> bool {
        let motion = &mut self.motion;
        self.x = self.x.wrapping_add(motion.x);
        motion.x = motion.x.wrapping_add(motion.more_x);
        self.y = self.y.wrapping_add(motion.y);
        motion.y = motion.y.wrapping_add(motion.more_y);
        let feet = self.row() + i16::from(self.animation.frame.rise);
        feet < (FLOOR >> 16) as i16 && self.motion.y < 0
    }

    /// Some of them can jump from an edge of the view (`0x2B6AC`).
    fn can_climb(&self, edge: Option<Edge>, stick: Stick) -> bool {
        const HIGH: i16 = 0x20;
        if !CLIMBERS.contains(&self.character.index)
            || self.row() <= (FLOOR >> 16) as i16 + HIGH
            || self.way == Way::None
            || stick.down
        {
            return false;
        }
        // They come to it, and the stick already goes away from it.
        match edge {
            Some(Edge::Left) => self.motion.x < 0 && stick.right,
            Some(Edge::Right) => self.motion.x >> 16 > 0 && stick.left,
            None => false,
        }
    }

    /// Nobody goes out of the view (`0x2ADA2`).
    fn stay_inside(&mut self, view: &View) {
        let out = self.column().wrapping_sub(self.half_width).wrapping_sub(view.x);
        if out <= 0 {
            self.x -= i32::from(out) << 16;
            self.edge = Some(Edge::Left);
            return;
        }
        let out = out + 2 * self.half_width - View::WIDTH;
        if out >= 0 {
            self.x -= i32::from(out) << 16;
            self.edge = Some(Edge::Right);
        }
    }
}

/// What the stick says, from where the character looks.
#[derive(Clone, Copy)]
struct Asked {
    forward: bool,
    back: bool,
    down: bool,
    up: bool,
}

impl Asked {
    /// Only to a side, and to nowhere else.
    fn is_to_a_side(self) -> bool {
        self.forward != self.back && !self.down && !self.up
    }

    fn way(self) -> Way {
        if self.forward {
            Way::Forward
        } else if self.back {
            Way::Back
        } else {
            Way::None
        }
    }
}
