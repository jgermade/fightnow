//! What jumps from the drums of the bonus stage: the blue pieces (`0x22398`) and the embers (`0x226D8`).

use super::{Effect, Kind, Phase, draw, word};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
};

/// The poses of the pieces: the first two are for the small ones, and the others for the large ones.
const PIECES: Table = Table(0x2_258C);
/// How far the small ones start from the hit, and their speeds, to the side and upwards, at random.
const STARTS: [Table; 2] = [Table(0x2_23EE), Table(0x2_23FE)];
const SPEEDS: [Table; 2] = [Table(0x2_246E), Table(0x2_247E)];
const GRAVITY: i16 = 0x20;
/// Steps that they are whole, and that they blink.
const STEPS: u8 = 10;
const BLINKS: i8 = 0xF;
/// The same for the large ones. The second one starts to blink when it falls, and jumps again.
const LARGE_SPEEDS: [(i16, i16); 2] = [(0x300, 0x600), (0x280, 0x380)];
const LARGE_GRAVITY: i16 = 0x40;
const LARGE_STEPS: u8 = 20;
const LARGE_BLINKS: i8 = 0x19;
const BOUNCE: i16 = 0x300;
const GROUND: i16 = 0x28;
/// How many small ones come out of each hit.
pub(in crate::fight) const SPLINTERS: usize = 4;

const EMBER_POSE: Table = Table(0x2_278C);
const EMBER_STEPS: u8 = 0x30;
const EMBER_SPEEDS: [(i32, i32); 2] = [(0x3_0000, 0x3_0000), (0x2_0000, 0x4_0000)];
const EMBER_GRAVITY: i32 = 0x4000;

/// A piece. The number is 0 for the small ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct DrumPiece {
    number: u8,
    velocity: (i16, i16),
    steps: u8,
    blinks: i8,
    blinking: bool,
    started: bool,
}

/// Two embers, but only one is drawn in each step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Embers {
    steps: u8,
    /// The places of both, and their speed, which is the opposite for one of them.
    x: [i32; 2],
    velocity: (i32, i32),
}

impl Effect {
    pub(in crate::fight) fn blue_splinter(number: u8, at: (i16, i16), faces_right: bool) -> Self {
        let velocity = (0, 0);
        let one =
            DrumPiece { number, velocity, steps: 0, blinks: 0, blinking: false, started: false };
        Self::new(Kind::DrumPiece(one), 0, at, faces_right)
    }

    pub(in crate::fight) fn embers(second: bool, at: (i16, i16)) -> Self {
        let velocity = EMBER_SPEEDS[usize::from(second)];
        let embers = Embers { steps: EMBER_STEPS, x: [0; 2], velocity };
        Self::new(Kind::Embers(embers), 0, at, false)
    }

    pub(super) fn step_drum_piece(
        &mut self,
        mut one: DrumPiece,
        program: &Program,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            self.phase = Phase::Moving;
            if one.number == 0 {
                let number = u32::from(rng.next() & 0xE);
                let away = |list| word(program, list + number).map(|away| away as i16);
                self.move_pixels((away(program.at(STARTS[0]))?, away(program.at(STARTS[1]))?));
                self.show(program, program.at(PIECES), rng.next() % 2)?;
            } else {
                let (x, y) = LARGE_SPEEDS[usize::from(one.number) - 1];
                one.velocity = (if self.faces_right { -x } else { x }, y);
                (one.steps, one.started) = (LARGE_STEPS, true);
                self.show(program, program.at(PIECES), one.number + 1)?;
            }
        } else {
            self.move_drum_piece(&mut one, program, rng)?;
            self.animate(program)?;
            self.visible = one.blinks & 1 == 0;
        }
        self.kind = Kind::DrumPiece(one);
        Ok(())
    }

    fn move_drum_piece(
        &mut self,
        one: &mut DrumPiece,
        program: &Program,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        if !one.started {
            let [x, y] = SPEEDS.map(|table| program.at(table));
            let speed = draw(program, rng, x)?;
            one.velocity = (if self.faces_right { speed } else { -speed }, draw(program, rng, y)?);
            (one.steps, one.started) = (STEPS, true);
            return Ok(());
        }
        if one.blinking {
            one.blinks -= 1;
            if one.blinks < 0 {
                self.phase = Phase::Ending;
            }
        } else if one.number == 2 {
            if one.velocity.1 < 0 && self.pixel_y() < GROUND {
                self.y = i32::from(GROUND) << 16 | self.y & 0xFFFF;
                (one.blinking, one.blinks) = (true, LARGE_BLINKS);
                one.velocity.1 = BOUNCE;
            }
        } else {
            one.steps -= 1;
            if one.steps == 0 {
                one.blinking = true;
                one.blinks = if one.number == 0 { BLINKS } else { LARGE_BLINKS };
            }
        }
        let gravity = if one.number == 0 { GRAVITY } else { LARGE_GRAVITY };
        self.fall(&mut one.velocity, (0, gravity));
        Ok(())
    }

    pub(super) fn step_embers(
        &mut self,
        mut one: Embers,
        program: &Program,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            self.phase = Phase::Moving;
            one.x = [self.x; 2];
            self.pose = crate::animation::Pose::read(program, program.at(EMBER_POSE))?;
            self.timer = self.pose.duration;
        } else {
            one.steps -= 1;
            if one.steps == 0 {
                self.phase = Phase::Ending;
            } else {
                let which = usize::from(one.steps % 2);
                one.x[which] += if which == 0 { -one.velocity.0 } else { one.velocity.0 };
                self.x = one.x[which];
                self.y += one.velocity.1;
                one.velocity.1 -= EMBER_GRAVITY;
                self.animate(program)?;
                self.visible = true;
            }
        }
        self.kind = Kind::Embers(one);
        Ok(())
    }
}
