//! The floor in perspective: in most of the stages, each line of the second layer goes at its own pace (`0x19B22`).

use crate::{DataError, rom::Memory};

/// The lines are counted upwards from this one, where the view is. There are others under it.
const UNDER: i32 = 39;

/// How the lines of a stage go: how far the middle of the view has to be from the start for the last one of them to move twice as
/// much, and how many of them there are over the first one. The rest go as the last of them.
fn shape(number: u8) -> Option<(i32, i32)> {
    Some(match number {
        0 => (0x58, 16),
        1 => (0x50, 14),
        2 | 26 => (0x28, 8),
        3 => (0x28, 13),
        4 | 18 => (0x28, 12),
        8 => (0xA0, 16),
        9 | 12 => (0x58, 8),
        10 | 21 | 30 | 31 => (0xA8, 8),
        11 => (0x48, 16),
        13 | 29 => (0x88, 8),
        15 => (0x28, 10),
        16 => (0x70, 20),
        17 | 19 => (0xD8, 16),
        24 => (0xD0, 8),
        25 => (0xC0, 8),
        27 => (0xC8, 8),
        28 => (0x30, 8),
        _ => return None,
    })
}

/// The stages with water in the second layer.
const WAVES: [u8; 4] = [10, 21, 30, 31];

/// How the lines of the second layer are at a moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Floor {
    number: u8,
    /// What each line moves more than the one over it, with 16 bits of fraction.
    slope: i32,
    /// How far the view is from the start.
    distance: i32,
    /// How far the waves are, with 16 bits of fraction, and how far they will be in the next step.
    wave: i32,
    next_wave: i32,
    /// The wall that a stage without a floor like that has, which is the one of the last stage that had it.
    old_wall: i32,
}

impl Floor {
    /// Another stage has been there before.
    pub(super) fn keep(&mut self, last: &Self) {
        self.old_wall = last.wall();
    }

    /// Goes on for a step, with the view in this column.
    pub(super) fn step(&mut self, number: u8, distance: i16, is_still: bool) {
        self.number = number;
        self.wave = self.next_wave;
        self.distance = i32::from(distance) << 16;
        self.slope = shape(number).map_or(0, |(depth, _)| self.distance / depth);
        if WAVES.contains(&number) && !is_still {
            self.next_wave = (self.wave + 0x8000) & 0x1FF_FFFF;
        }
    }

    /// How much the last line moves more than the view (`$398`). The other layers and the things take it as the wall.
    pub fn wall(&self) -> i32 {
        let Some((_, lines)) = shape(self.number) else { return self.old_wall };
        -self.slope
            * match self.number {
                11 | 28 => 2 * lines,
                _ => lines,
            }
    }

    /// How much a line moves more than the view, counted upwards from the one where the players are at first.
    pub fn shift(&self, program: &Memory, line: i32) -> Result<i16, DataError> {
        let Some((_, lines)) = shape(self.number) else { return Ok(0) };
        let over = line - lines;
        let shift = match self.number {
            _ if line < -UNDER => 0,
            _ if over <= 0 => -line * self.slope,
            // The sky of this one does not go as the wall.
            0 if over > 0x88 => -8 * self.slope,
            3 if over > 0x4B + 0x30 => 0,
            3 if over > 0x4B => {
                let more = self.distance / -0xB0;
                -lines * self.slope - (over - 0x4B) * more
            }
            4 | 18 if over > 0x5C => -(lines + 2) * self.slope,
            _ if WAVES.contains(&self.number) && over > 0x30 => {
                return self.wave_shift(program, line);
            }
            _ => self.wall(),
        };
        Ok((shift >> 16) as i16)
    }

    /// The same for the waves, which are over the line 57.
    fn wave_shift(&self, program: &Memory, line: i32) -> Result<i16, DataError> {
        const SINES: u32 = Memory::encrypted(0x1_9F8E);
        const FIRST: i32 = 0xD8;
        let phase = ((self.wave >> 16) / 2 + FIRST - line) & 0xFF;
        let address = SINES + 2 * phase as u32;
        let sine = program.i16(address).ok_or(DataError { address })?;
        // Here the view goes the other way.
        let half = (-(self.distance >> 16) as i16) >> 1;
        Ok((sine >> 7) + half)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    #[test]
    fn the_lines_nearer_to_the_view_move_more() {
        let program = Memory::plain(Vec::new());
        let mut floor = Floor::default();
        // The first stage: 0x58 to the side, and with that the last line moves one pixel for each one of them.
        floor.step(0, 0x58, false);
        let shift = |floor: &Floor, line| floor.shift(&program, line).unwrap();
        assert_eq!(
            [-UNDER, -1, 0, 1, 16].map(|line| shift(&floor, line)),
            [UNDER as i16, 1, 0, -1, -16]
        );
        // Over the floor, all of them go as the wall.
        assert_eq!((shift(&floor, 17), floor.wall()), (-16, -16 << 16));
        assert_eq!(shift(&floor, -UNDER - 1), 0);
        // One without a floor like that.
        floor.step(5, 0x58, false);
        assert_eq!((shift(&floor, 1), floor.wall()), (0, 0));
    }
}
