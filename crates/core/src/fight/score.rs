//! Points of the hits.

use super::word;
use crate::{
    DataError,
    rom::{Program, Table},
};

/// What each attack scores, in the two parts of the table of damage (`0x7D722`). The low byte
/// is an entry of the next table.
const ATTACKS: [Table; 2] = [Table(0x9_A04A), Table(0x9_A0AC)];
/// The same for some attacks of *Champion Edition*, when they are the last hit.
const LAST_ATTACKS: [Table; 2] = [Table::champion(0xC_6626), Table::champion(0xC_6690)];
/// First attack of the second part.
const RELATIVE: u8 = 0x20;
/// Offsets from here to the end of each number of points, in decimal digits (`0x6080`).
const POINTS: Table = Table(0x600E);

/// The highest score.
const MAXIMUM: u32 = 9_999_999;

/// Points of an entry of the table of points.
pub(crate) fn points(program: &Program, entry: u32) -> Result<u32, DataError> {
    let address = program.at(POINTS) + u32::from(word(program, program.at(POINTS) + entry)?) - 4;
    let digits = program.u32(address).ok_or(DataError { address })?;
    Ok(decimal(digits))
}

/// A number written in decimal digits.
pub(crate) fn decimal(digits: u32) -> u32 {
    (0..8).rev().fold(0, |number, digit| 10 * number + (digits >> (4 * digit) & 0xF))
}

/// Points of an attack, by its entry of the table of damage, and if it has other ones as the last hit.
pub(super) fn attack_points(program: &Program, damage: u8, last: bool) -> Result<u32, DataError> {
    let tables = if last { LAST_ATTACKS } else { ATTACKS };
    let (table, entry) = if damage < RELATIVE {
        (program.at(tables[0]), damage)
    } else {
        (program.at(tables[1]), damage - RELATIVE)
    };
    points(program, (word(program, table + 2 * u32::from(entry))? & 0xFF).into())
}

/// Adds points to a score.
pub(crate) fn add(score: &mut u32, points: u32) {
    *score = (*score + points).min(MAXIMUM);
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn reads_the_points_of_both_parts() {
        let mut data = vec![0; 0x9_A100];
        data[0x9_A04A + 6..][..2].copy_from_slice(&[0x20, 4]);
        data[0x9_A0AC + 2..][..2].copy_from_slice(&[0x20, 6]);
        data[0x600E + 4..][..4].copy_from_slice(&[0, 0x20, 0, 0x24]);
        data[0x600E + 0x1C..][..8].copy_from_slice(&[0, 1, 0x20, 0x30, 0, 0, 0x03, 0]);
        let program = Program::new(data);
        assert_eq!(attack_points(&program, 3, false), Ok(12030));
        assert_eq!(attack_points(&program, 0x21, false), Ok(300));
        let mut score = 9_999_900;
        add(&mut score, 300);
        assert_eq!(score, MAXIMUM);
    }
}
