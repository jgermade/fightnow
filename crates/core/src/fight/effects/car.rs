//! What jumps from the car of the bonus stage, and how it shakes.

use super::{Effect, Effects, Kind, Phase, draw, word};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
};

/// The small pieces (`0x1A37C`): how many steps each one is there, without blinking and blinking, how far from its
/// place it starts, and its speeds, 8 for each way of flying.
const SCRAP_STEPS: Table = Table(0x1_A408);
const SCRAP_PLACES: Table = Table(0x1_A428);
const SCRAP_SPEEDS: Table = Table(0x1_A448);
/// The poses of the two lists.
const SCRAP_POSES: [Table; 2] = [Table(0x1_A596), Table(0x1_A59C)];

/// The large ones (`0x211A0`).
const PART_POSES: Table = Table(0x2_167E);
const PART_GRAVITY: i16 = 0x40;
/// Steps before one blinks, and those that it blinks.
const PART_STEPS: u8 = 0x14;
/// Where they start and how fast.
type Start = ((i16, i16), (i16, i16));
const FIRST: Start = ((0xB0, 0x84), (0, 0x480));
const SIDE: Start = ((0xCF, 0x5A), (0x300, 0x600));
const DOORS: [Start; 2] = [((0xA9, 0x4F), (-0x200, 0x200)), ((0x100, 0x4F), (0x200, 0x180))];
const ROOF: Start = ((0xDC, 0x3C), (0, 0x180));
const HOOD: Start = ((0xCC, 0x40), (0, 0x280));
const WHEELS: [Start; 3] = [
    ((0x80, 0x40), (-0x200, 0x400)),
    ((0x60, 0x4A), (-0x200, 0x400)),
    ((0x110, 0x3E), (0x280, 0x380)),
];
const WINDOWS: [Start; 2] = [((0x8C, 0x7E), (-0x300, 0x200)), ((0xE0, 0x83), (0x300, 0x200))];
/// The oil jumps some times from each place, without being seen between them.
const OIL: [Start; 4] = [
    ((0xA5, 0x63), (0, 0x380)),
    ((0xBB, 0x59), (0, 0x200)),
    ((0xCD, 0x61), (0, 0x300)),
    ((0xE0, 0x5A), (0, 0x480)),
];
const OIL_GRAVITY: i16 = 0x30;
const OIL_JUMPS: u8 = 3;
const OIL_REST: u8 = 0x1E;
/// The smoke goes on. Between its two animations it waits, at random.
const SMOKE: [(i16, i16); 2] = [(0xE2, 0x48), (0xA8, 0x5B)];
const SMOKE_PALETTE: u16 = 0xF;
const SMOKE_REST: Table = Table(0x2_181A);
const SMOKE_WAITS: Table = Table(0x2_1650);

/// Numbers of the pieces (`0x211AE`).
const OIL_NUMBER: u8 = 5;
const WHEEL_NUMBER: u8 = 6;
const SMOKE_NUMBER: u8 = 7;
const WINDOW_NUMBER: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Scrap {
    /// The list of poses, or `None` for a random one, and which one.
    long: Option<bool>,
    shape: u8,
    way: u8,
    /// Steps left, and those that it does not blink.
    steps: u8,
    whole: u8,
    velocity: (i16, i16),
    pull: (i16, i16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Part {
    number: u8,
    which: u8,
    velocity: (i16, i16),
    steps: u8,
    /// It blinks. The oil rests, and the smoke waits.
    second: bool,
    jumps: u8,
}

/// The car moves for a while. Where the next move is, and the steps left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Shake {
    number: u8,
    next: u32,
    wait: u16,
}

/// Its moves (`0x1E5D0`): how far to the right and down, and for how long, or a negative number for the last one.
const SHAKES: Table = Table(0x1_E5D0);

impl Effect {
    pub(in crate::fight) fn car_shake(number: u8) -> Self {
        Self::hidden(Kind::CarShake(Shake { number, next: 0, wait: 0 }), 0)
    }

    pub(in crate::fight) fn scrap(
        (long, shape, way): (Option<bool>, u8, u8),
        at: (i16, i16),
    ) -> Self {
        let (velocity, pull) = ((0, 0), (0, 0));
        let scrap = Scrap { long, shape, way, steps: 0, whole: 0, velocity, pull };
        Self::new(Kind::Scrap(scrap), 0, at, false)
    }

    /// A large piece, by its number, and which one of them it is.
    pub(in crate::fight) fn car_part(number: u8, which: u8) -> Self {
        let turned = number == 2 && which == 1;
        let jumps = OIL_JUMPS;
        let part = Part { number, which, velocity: (0, 0), steps: 0, second: false, jumps };
        Self::new(Kind::CarPart(part), 0, (0, 0), turned)
    }

    pub(super) fn step_scrap(
        &mut self,
        mut one: Scrap,
        program: &Program,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        if self.phase == Phase::New {
            // The original reads up to twice what the table has. *Champion Edition* does not.
            let mask = if program.is_champion() || program.fixes() { 0x1E } else { 0x3E };
            let steps = word(program, program.at(SCRAP_STEPS) + u32::from(rng.next() & mask))?;
            [one.steps, one.whole] = steps.to_be_bytes();
            let mut place =
                || word(program, program.at(SCRAP_PLACES) + u32::from(rng.next() & 0x1E));
            let away = (place()? as i16, place()? as i16);
            self.move_pixels(away);
            let list =
                program.at(SCRAP_SPEEDS) + 64 * u32::from(one.way) + 8 * u32::from(rng.next() % 8);
            let number = |at: u32| word(program, list + 2 * at).map(|number| number as i16);
            one.velocity = (number(0)?, number(2)?);
            one.pull = (number(1)?, number(3)?);
            let long = one.long.unwrap_or_else(|| !rng.next().is_multiple_of(2));
            self.show(program, program.at(SCRAP_POSES[usize::from(long)]), one.shape)?;
            self.phase = Phase::Moving;
        } else {
            self.fall(&mut one.velocity, one.pull);
            one.steps = one.steps.wrapping_sub(1);
            if one.steps == 0 {
                self.phase = Phase::Ending;
            }
            self.animate(program)?;
            self.visible = one.whole > 0 || one.steps.is_multiple_of(2);
            one.whole = one.whole.saturating_sub(1);
        }
        self.kind = Kind::Scrap(one);
        Ok(())
    }

    pub(super) fn fall(&mut self, velocity: &mut (i16, i16), pull: (i16, i16)) {
        velocity.0 -= pull.0;
        velocity.1 -= pull.1;
        self.x += i32::from(velocity.0) << 8;
        self.y += i32::from(velocity.1) << 8;
    }

    pub(super) fn step_car_part(
        &mut self,
        mut one: Part,
        program: &Program,
        clock: u8,
        rng: &mut Rng,
    ) -> Result<(), DataError> {
        let which = usize::from(one.which);
        if self.phase == Phase::New {
            let (at, velocity) = match one.number {
                1 => (SIDE.0, (if one.which == 0 { -SIDE.1.0 } else { SIDE.1.0 }, SIDE.1.1)),
                2 => DOORS[which],
                3 => ROOF,
                4 => HOOD,
                OIL_NUMBER => OIL[which],
                WHEEL_NUMBER => WHEELS[which],
                SMOKE_NUMBER => (SMOKE[which], (0, 0)),
                WINDOW_NUMBER => WINDOWS[which],
                _ => FIRST,
            };
            self.place_at(at);
            (one.velocity, one.steps, one.second) = (velocity, PART_STEPS, false);
            if one.number == SMOKE_NUMBER && which == 1 {
                self.palette = Some(SMOKE_PALETTE);
            }
            let pose =
                if one.number == WINDOW_NUMBER { one.number + one.which } else { one.number };
            self.show(program, program.at(PART_POSES), pose)?;
            self.phase = Phase::Moving;
            self.kind = Kind::CarPart(one);
            return Ok(());
        }
        match one.number {
            OIL_NUMBER if one.second => {
                if one.steps == 0 {
                    one.jumps -= 1;
                    self.phase = if one.jumps == 0 { Phase::Ending } else { Phase::New };
                }
                one.steps = one.steps.wrapping_sub(1);
                self.animate(program)?;
            }
            OIL_NUMBER => {
                self.fall(&mut one.velocity, (0, OIL_GRAVITY));
                if one.velocity.1 < 0 {
                    (one.second, one.steps) = (true, OIL_REST);
                }
                self.animate(program)?;
                self.visible = !clock.is_multiple_of(2) && !one.second;
            }
            SMOKE_NUMBER => {
                if self.pose.flags & 0x8000 != 0 {
                    one.second = !one.second;
                    if one.second {
                        self.pose = crate::animation::Pose::read(program, program.at(SMOKE_REST))?;
                        self.timer = draw(program, rng, program.at(SMOKE_WAITS))? as u16;
                    } else {
                        self.show(program, program.at(PART_POSES), SMOKE_NUMBER)?;
                    }
                }
                self.animate(program)?;
                self.visible = !clock.is_multiple_of(2);
            }
            _ => {
                one.steps -= 1;
                if one.steps == 0 {
                    if one.second {
                        self.phase = Phase::Ending;
                    } else {
                        (one.second, one.steps) = (true, PART_STEPS);
                    }
                }
                self.fall(&mut one.velocity, (0, PART_GRAVITY));
                self.visible = !one.second || one.steps.is_multiple_of(2);
            }
        }
        self.kind = Kind::CarPart(one);
        Ok(())
    }

    /// Returns how far the car moves now.
    pub(super) fn step_car_shake(
        &mut self,
        mut one: Shake,
        program: &Program,
    ) -> Result<(i16, i16), DataError> {
        if self.phase == Phase::New {
            let first = word(program, program.at(SHAKES) + 2 * u32::from(one.number))?;
            (one.next, one.wait) = (program.at(SHAKES) + u32::from(first), 1);
            self.phase = Phase::Moving;
        }
        one.wait -= 1;
        let mut push = (0, 0);
        if one.wait == 0 {
            push = (word(program, one.next)? as i16, word(program, one.next + 2)? as i16);
            let wait = word(program, one.next + 4)?;
            if wait & 0x8000 != 0 {
                self.phase = Phase::Ending;
            }
            (one.next, one.wait) = (one.next + 6, wait);
        }
        self.kind = Kind::CarShake(one);
        Ok(push)
    }
}

impl Effects {
    /// How far the car has to move, since the last time.
    pub fn take_push(&mut self) -> (i16, i16) {
        core::mem::take(&mut self.push)
    }

    /// The car does not shake again.
    pub fn stop_car(&mut self) {
        self.car_is_still = true;
    }
}
