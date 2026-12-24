//! What flies in two of the stages of *Super Street Fighter II*: the fireflies of that of Ryu (`0x26F54`) and the
//! birds of that of T. Hawk (`0x5379E`).

use super::{Effect, Kind, Layer, Phase, Seen, Surroundings};
use crate::{
    DataError,
    fight::scenes::{move_slower, wait},
    rng::Rng,
    rom::Table,
};

/// The poses of the fireflies: when it is not seen, when it lights up, and when it goes up and out.
const FIREFLY_POSES: Table = Table::only_super(0x2_7146);
const FIREFLY_STARTS: [(i16, i16); 8] = [
    (744, 176),
    (632, 176),
    (608, 144),
    (760, 144),
    (584, 168),
    (784, 208),
    (768, 168),
    (552, 200),
];
const FIREFLY_HEIGHTS: [u16; 8] = [0, 0, 16, 16, 32, 32, 0, 0];
const FIREFLY_WAITS: [u8; 4] = [0, 0x80, 0, 0x90];
const FIREFLY_LIGHTS: [u8; 8] = [0x78, 0x3C, 0xB4, 0x3C, 0x78, 0xA0, 0xB4, 0x3C];
/// It may jump a bit to a side of its place every so many steps, with these random numbers.
const FIREFLY_TURN: u8 = 30;
const FIREFLY_TURNS: u8 = 0x24;
/// Where to: 16 places around it.
const AROUND: [(i16, i16); 16] = [
    (0, 336),
    (146, 310),
    (271, 237),
    (354, 128),
    (384, 0),
    (354, -128),
    (271, -237),
    (146, -310),
    (0, -336),
    (-146, -310),
    (-271, -237),
    (-354, -128),
    (-384, 0),
    (-354, 128),
    (-271, 237),
    (-146, 310),
];

const BIRD_POSES: Table = Table::only_super(0x5_3AA6);
/// Steps until it leaves, and between its poses.
const BIRD_STAYS: [u16; 8] = [10, 30, 60, 80, 120, 140, 50, 130];
const BIRD_WAITS: [[u16; 8]; 2] = [[4, 5, 6, 7, 8, 9, 10, 5], [2, 3, 3, 2, 2, 3, 2, 2]];
/// How fast it flies, how high it leaves, and between which places it turns, above some height.
const BIRD_SPEED: (i16, i16) = (0x200, 0x100);
const BIRD_LEAVES: i16 = 0x100;
const BIRD_HIGH: i16 = 0xC0;
const BIRD_ENDS: [(i16, i16); 2] = [(0x1F8, 0x1E0), (0x1F8, 0x2E0)];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::fight) struct Firefly {
    phase: u8,
    steps: u8,
    turn: u8,
    /// Its place.
    at: (i16, i16),
    pub(super) seen: Seen,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::fight) struct Bird {
    phase: BirdPhase,
    /// Steps until it leaves, and until its next pose.
    stays: u16,
    steps: u16,
    speed: (i16, i16),
    slowing: (i16, i16),
}

impl Bird {
    /// It flies away, or it is about to.
    pub fn is_leaving(self) -> bool {
        !matches!(self.phase, BirdPhase::Pecks | BirdPhase::Waits)
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum BirdPhase {
    #[default]
    Pecks,
    Waits,
    /// Each one of these has a step to start.
    Leaves(bool),
    Flies(bool),
    Turns(bool),
}

impl Effect {
    /// A firefly.
    pub(in crate::fight) fn firefly() -> Self {
        let kind = Kind::Firefly(Firefly::default());
        Self { layer: Layer::Stage, ..Self::hidden(kind, 0) }
    }

    /// A bird that is on the floor.
    pub(in crate::fight) fn bird(at: (i16, i16)) -> Self {
        Self { layer: Layer::Stage, ..Self::new(Kind::Bird(Bird::default()), 0, at, false) }
    }

    pub(super) fn step_firefly(
        &mut self,
        mut one: Firefly,
        around: &Surroundings,
        rng: &mut Rng,
    ) -> Result<bool, DataError> {
        let poses = around.program.at(FIREFLY_POSES);
        if self.phase == Phase::New {
            let mut at = FIREFLY_STARTS[usize::from(rng.next() / 4 % 8)];
            at.0 += i16::from(rng.next() % 16) - 8;
            at.1 += wait(rng, &FIREFLY_HEIGHTS) as i16;
            self.place_at(at);
            let steps = FIREFLY_WAITS[usize::from(rng.next() % 4)];
            one = Firefly { at, steps, turn: FIREFLY_TURN, ..Firefly::default() };
            self.show(around.program, poses, 0)?;
            (self.kind, self.phase) = (Kind::Firefly(one), Phase::Moving);
            return Ok(true);
        }
        match one.phase {
            0 | 1 => {
                one.steps = one.steps.wrapping_sub(1);
                if one.steps == 0 {
                    one.phase += 1;
                    if one.phase == 1 {
                        one.steps = FIREFLY_LIGHTS[usize::from(rng.next() % 8)];
                    }
                    self.show(around.program, poses, one.phase)?;
                }
            }
            _ => {
                if self.pose.flags & 0x8000 != 0 {
                    self.phase = Phase::Ending;
                }
                self.y += 0x20 << 8;
                one.at.1 = self.pixel_y();
            }
        }
        one.turn -= 1;
        if one.turn == 0 {
            one.turn = FIREFLY_TURN;
            if FIREFLY_TURNS >> (rng.next() % 8) & 1 != 0 {
                self.place_at(one.at);
                let (x, y) = AROUND[usize::from(rng.next() % 16)];
                self.x += i32::from(x) << 8;
                self.y += i32::from(y) << 8;
            }
        }
        self.animate(around.program)?;
        one.seen = Seen { x: self.pixel_x(), camera: around.camera.x };
        self.kind = Kind::Firefly(one);
        self.visible = true;
        Ok(true)
    }

    pub(super) fn step_bird(
        &mut self,
        mut one: Bird,
        around: &Surroundings,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let (program, poses) = (around.program, around.program.at(BIRD_POSES));
        if self.phase == Phase::New {
            one.stays = wait(rng, &BIRD_STAYS);
            self.faces_right = !rng.next().is_multiple_of(2);
            self.show(program, poses, 0)?;
            (self.kind, self.phase) = (Kind::Bird(one), Phase::Moving);
            return Ok(());
        }
        match one.phase {
            BirdPhase::Pecks | BirdPhase::Waits => {
                self.animate(program)?;
                let ends = self.pose.flags as u8 != 0;
                match one.phase {
                    BirdPhase::Waits if ends => {
                        one.steps = one.steps.wrapping_sub(1);
                        if one.steps == 0 {
                            one.phase = BirdPhase::Pecks;
                            self.show(program, poses, 0)?;
                        }
                    }
                    BirdPhase::Pecks if ends => {
                        one.phase = BirdPhase::Waits;
                        if !around.cheering {
                            one.stays = one.stays.wrapping_sub(1);
                        }
                        if around.cheering || one.stays == 0 {
                            one.phase = BirdPhase::Leaves(false);
                        } else {
                            self.faces_right ^= true;
                            rng.next();
                            let short = rng.next() & 2 != 0;
                            one.steps = wait(rng, &BIRD_WAITS[usize::from(short)]);
                            self.show(program, poses, if short { 1 } else { 2 })?;
                        }
                    }
                    _ => {}
                }
            }
            BirdPhase::Leaves(false) => {
                one.phase = BirdPhase::Leaves(true);
                self.show(program, poses, 4)?;
            }
            BirdPhase::Leaves(true) => {
                self.animate(program)?;
                if self.pose.flags as u8 != 0 {
                    one.phase = BirdPhase::Flies(false);
                    (one.speed, one.slowing) = ((0, 0), (-0x20, -0x20));
                }
            }
            BirdPhase::Flies(false) => {
                one.phase = BirdPhase::Flies(true);
                self.show(program, poses, 4)?;
            }
            BirdPhase::Turns(false) => {
                one.phase = BirdPhase::Turns(true);
                one.slowing.0 = 0x20;
                self.show(program, poses, 5)?;
            }
            BirdPhase::Flies(true) | BirdPhase::Turns(true) => {
                self.animate(program)?;
                let flies = one.phase == BirdPhase::Flies(true);
                if flies && self.pose.flags as u8 != 0 {
                    self.fly_on(&mut one, rng);
                }
                let to_right = self.faces_right;
                move_slower((&mut self.x, &mut self.y), &mut one.speed, one.slowing, to_right);
                if flies && one.speed.0 > BIRD_SPEED.0 {
                    (one.speed.0, one.slowing.0) = (BIRD_SPEED.0, 0);
                }
                if !flies && one.speed.0 <= 0 {
                    (one.phase, one.slowing.0) = (BirdPhase::Flies(false), -0x20);
                    self.faces_right ^= true;
                }
                if one.speed.1 > BIRD_SPEED.1 {
                    (one.speed.1, one.slowing.1) = (BIRD_SPEED.1, 0);
                }
            }
        }
        self.kind = Kind::Bird(one);
        self.visible = true;
        Ok(())
    }

    /// It may turn, and it leaves when it is high.
    fn fly_on(&mut self, one: &mut Bird, rng: &mut Rng) {
        let (left, right) = BIRD_ENDS[usize::from(self.pixel_y() >= BIRD_HIGH)];
        let x = self.pixel_x();
        let ends = if self.faces_right { x > right } else { x < left };
        if ends || rng.next().is_multiple_of(128) {
            one.phase = BirdPhase::Turns(false);
        }
        if self.pixel_y() >= BIRD_LEAVES {
            self.phase = Phase::Ending;
        }
    }
}
