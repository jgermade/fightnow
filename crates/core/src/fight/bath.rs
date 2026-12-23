//! The baths of E. Honda's stage: the water of the big one, which comes and goes (`0xCFC6`), and the drops
//! that fall from the ceiling (`0xD470`).

use super::{
    Fighter,
    effects::{Effect, Effects, SPLASHES},
};
use crate::{
    DataError,
    animation::Pose,
    rng::Rng,
    rom::{Program, Table},
    stage::{self, DropPlace},
};
use alloc::vec::Vec;

/// Its poses, how long it waits, one of 8 at random, and how long it moves.
const WATER_POSES: Table = Table(0xD166);
const WATER_WAITS: Table = Table(0xD092);
const WATER_MOVES: u8 = 50;
/// The flags of the pose in which it splashes, and the random numbers that do it.
const SPLASHING: u16 = 6;
const SPLASH: u16 = 0xAAAA;

/// The poses of a drop: some while it grows, others while it lets go, and the ones where it breaks. Then,
/// how long it waits, one of 8 at random.
const DROP_POSES: Table = Table(0xD58C);
const DROP_BREAKS: Table = Table(0xD590);
const DROP_WAITS: Table = Table(0xD508);
const DROP_GRAVITY: i16 = 0x18;
const DROP_SPEED: i16 = -0x400;

/// See the [module](self).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bath {
    pub water: Water,
    pub drops: Vec<Droplet>,
}

/// The water that comes out of the bath.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Water {
    position: (i16, i16),
    pose: Option<Pose>,
    timer: u16,
    phase: WaterPhase,
    splashes: bool,
    /// The flags of the last pose, whose drawing is still to be done if it is new.
    last: u16,
    changed: bool,
    /// The drawing that has to be done in this step.
    drawn: Option<u16>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum WaterPhase {
    #[default]
    Idle,
    Waiting(u8),
    Moving(u8),
}

/// A drop, which falls again and again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Droplet {
    index: u8,
    start: i16,
    /// Where it breaks.
    floor: i16,
    /// Height, with 16 fractional bits.
    y: i32,
    velocity: i16,
    pose: Pose,
    timer: u16,
    phase: DropPhase,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DropPhase {
    New,
    Start,
    Growing,
    /// Steps left.
    Waiting(u8),
    Leaving,
    Falling,
    Breaking,
}

fn draw(program: &Program, rng: &mut Rng, list: u32) -> Result<u8, DataError> {
    let address = list + u32::from(rng.next() % 8);
    program.u8(address).ok_or(DataError { address })
}

fn animate(program: &Program, pose: &mut Pose, timer: &mut u16) -> Result<(), DataError> {
    *timer = timer.wrapping_sub(1);
    if *timer == 0 {
        *pose = Pose::read(program, pose.next(program)?)?;
        *timer = pose.duration;
    }
    Ok(())
}

impl Bath {
    pub fn new(program: &Program, number: u32) -> Result<Self, DataError> {
        let (water, drops) = stage::bath(program, number)?;
        let water = Water { position: water, ..Water::default() };
        Ok(Self { water, drops: drops.into_iter().map(Droplet::new).collect() })
    }

    /// Advances one step. The last ones of the list go first.
    pub fn step(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        self.water.step(program, rng, effects)?;
        self.drops.iter_mut().rev().try_for_each(|drop| drop.step(program, rng))
    }
}

impl Water {
    /// One that is showing this, which only can be seen.
    pub fn showing(pose: Pose, drawn: Option<u16>) -> Self {
        Self { pose: Some(pose), drawn, ..Self::default() }
    }

    /// The foam.
    pub fn pose(&self) -> Option<&Pose> {
        self.pose.as_ref()
    }

    /// Which of its drawings in the second layer has to be done now, if any.
    pub fn drawn(&self) -> Option<u16> {
        self.drawn
    }

    fn step(
        &mut self,
        program: &Program,
        rng: &mut Rng,
        effects: &mut Effects,
    ) -> Result<(), DataError> {
        self.drawn = None;
        let Some(pose) = &mut self.pose else {
            let pose = Pose::read(program, program.at(WATER_POSES))?;
            (self.pose, self.timer) = (Some(pose), pose.duration);
            return Ok(());
        };
        self.phase = match self.phase {
            WaterPhase::Idle => WaterPhase::Waiting(draw(program, rng, program.at(WATER_WAITS))?),
            WaterPhase::Waiting(1) => WaterPhase::Moving(WATER_MOVES),
            WaterPhase::Waiting(left) => WaterPhase::Waiting(left - 1),
            WaterPhase::Moving(1) => {
                *pose = Pose::read(program, program.at(WATER_POSES))?;
                self.timer = pose.duration;
                WaterPhase::Idle
            }
            WaterPhase::Moving(left) => {
                animate(program, pose, &mut self.timer)?;
                WaterPhase::Moving(left - 1)
            }
        };
        let flags = pose.flags & 0xF;
        if !self.splashes && flags == SPLASHING {
            for number in (0..SPLASHES).rev() {
                if SPLASH >> (rng.next() % 16) & 1 == 0 {
                    continue;
                }
                let Some(place) = effects.take_place() else { break };
                effects.put(place, Effect::splash(program, number, self.position)?);
            }
        }
        self.splashes = flags == SPLASHING;
        if flags != self.last {
            (self.last, self.changed) = (flags, true);
        } else if core::mem::take(&mut self.changed) {
            self.drawn = Some(flags);
        }
        Ok(())
    }
}

impl Droplet {
    fn new(DropPlace { index, falls, height }: DropPlace) -> Self {
        Self {
            index,
            start: height,
            floor: height - falls,
            y: i32::from(height) << 16,
            velocity: 0,
            pose: Pose::default(),
            timer: 0,
            phase: DropPhase::New,
        }
    }

    /// One that is showing this so high, which only can be seen.
    pub fn showing(pose: Pose, height: i16) -> Self {
        let place = DropPlace { index: 0, falls: 0, height };
        Self { pose, ..Self::new(place) }
    }

    /// What is seen, and how high.
    pub fn shown(&self) -> Option<(&Pose, i16)> {
        (self.pose.duration != 0).then_some((&self.pose, (self.y >> 16) as i16))
    }

    /// Whether it falls in front of the players.
    pub fn is_in_front(&self) -> bool {
        self.floor < Fighter::GROUND
    }

    fn set_height(&mut self, height: i16) {
        self.y = i32::from(height) << 16 | self.y & 0xFFFF;
    }

    fn show(&mut self, program: &Program, table: u32) -> Result<(), DataError> {
        let address = table + 2 * u32::from(self.index);
        let offset = program.u16(address).ok_or(DataError { address })?;
        self.pose = Pose::read(program, table + u32::from(offset))?;
        self.timer = self.pose.duration;
        Ok(())
    }

    fn step(&mut self, program: &Program, rng: &mut Rng) -> Result<(), DataError> {
        let flags = self.pose.flags & 0xFF;
        self.phase = match self.phase {
            DropPhase::New => DropPhase::Start,
            DropPhase::Start => {
                self.set_height(self.start);
                self.show(program, program.at(DROP_POSES))?;
                DropPhase::Growing
            }
            DropPhase::Growing if flags == 1 => {
                DropPhase::Waiting(draw(program, rng, program.at(DROP_WAITS))?)
            }
            DropPhase::Waiting(1) => {
                self.velocity = 0;
                DropPhase::Leaving
            }
            DropPhase::Waiting(left) => DropPhase::Waiting(left.wrapping_sub(1)),
            DropPhase::Leaving if flags == 2 => DropPhase::Falling,
            phase @ (DropPhase::Growing | DropPhase::Leaving) => {
                animate(program, &mut self.pose, &mut self.timer)?;
                phase
            }
            DropPhase::Falling => {
                self.velocity = (self.velocity - DROP_GRAVITY).max(DROP_SPEED);
                self.y += i32::from(self.velocity) << 8;
                if (self.y >> 16) as i16 > self.floor {
                    DropPhase::Falling
                } else {
                    self.show(program, program.at(DROP_BREAKS))?;
                    DropPhase::Breaking
                }
            }
            DropPhase::Breaking => {
                animate(program, &mut self.pose, &mut self.timer)?;
                if flags != 0 { DropPhase::Start } else { DropPhase::Breaking }
            }
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// The water goes on to its splash at once. A drop has two poses of two steps, and one more to break.
    fn program() -> Program {
        let mut data = vec![0; 0x2_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(WATER_WAITS.0, &[0x0303; 4]);
        put(WATER_POSES.0, &[1, 0]);
        put(WATER_POSES.0 + 24, &[1000, SPLASHING]);
        put(DROP_WAITS.0, &[0x0404; 4]);
        put(DROP_POSES.0, &[8, 0, 0x100]);
        put(DROP_POSES.0 + 8, &[2, 0]);
        put(DROP_POSES.0 + 8 + 24, &[2, 1]);
        put(DROP_POSES.0 + 8 + 48, &[1000, 2]);
        put(DROP_BREAKS.0 + 0x100, &[3, 0]);
        put(DROP_BREAKS.0 + 0x100 + 24, &[3, 1]);
        Program::new(data)
    }

    #[test]
    fn the_water_comes_out_and_splashes() {
        let (program, mut rng) = (program(), Rng::POWER_ON);
        let (mut water, mut effects) = (Water::default(), Effects::new(11, true));
        let free = effects.free().len();
        let mut drawn = Vec::new();
        for step in 0..60 {
            water.step(&program, &mut rng, &mut effects).unwrap();
            drawn.extend(water.drawn().map(|drawing| (step, drawing)));
        }
        // It starts and waits, and it moves for a while. Each drawing is done a step after its pose.
        assert_eq!(drawn, [(6, SPLASHING), (55, 0)]);
        let splashes = free - effects.free().len();
        assert!((1..usize::from(SPLASHES)).contains(&splashes), "{splashes}");
    }

    #[test]
    fn a_drop_grows_falls_and_breaks() {
        let (program, mut rng) = (program(), Rng::POWER_ON);
        let mut one = Droplet::new(DropPlace { index: 0, falls: 10, height: 100 });
        assert!(!one.is_in_front() && one.shown().is_none());
        let mut phases = Vec::new();
        for _ in 0..40 {
            one.step(&program, &mut rng).unwrap();
            let kind = match one.phase {
                DropPhase::Waiting(_) => DropPhase::Waiting(0),
                phase => phase,
            };
            if phases.last() != Some(&kind) {
                phases.push(kind);
            }
            if one.phase == DropPhase::Breaking && one.timer == 3 {
                let height = one.shown().unwrap().1;
                assert!((86..=90).contains(&height), "{height}");
            }
        }
        let cycle = [
            DropPhase::Start,
            DropPhase::Growing,
            DropPhase::Waiting(0),
            DropPhase::Leaving,
            DropPhase::Falling,
            DropPhase::Breaking,
            DropPhase::Start,
            DropPhase::Growing,
        ];
        assert_eq!(phases[..8], cycle);
    }
}
