//! What the guard of each one can still take (`0xBB31C`).

use super::{Around, Colors, EMPTY, Memory, Place, Row, Shown, by_style, word};
use crate::DataError;
use alloc::vec::Vec;

const COLUMNS: [u16; 2] = [0x4E, 0x122];
const LINE: u16 = 0x28;

/// Tiles of the bar for each size, of what is left, and of what is lost when it breaks.
const SIZES: u32 = 0xB_C748;
const LEFT: u32 = 0xB_BF56;
const LOST: u32 = 0xB_CF3A;
/// Where the end of each one is for each size.
const ENDS: [u32; 2] = [0xB_D72C, 0xB_D84E];

/// What there is in their place when there are three players (`0xBBADA`).
pub(super) const NONE: [Place; 3] =
    [[0x267D, 0x23B, 0x90, LINE], [0x267D, 0x21C, 0xC0, LINE], [0; 4]];

/// A guard with less than this shines.
const LITTLE: i8 = 0x11;
/// The lists of colors of a guard with little left, and of who is lying, for styles X, A and V. The first ones are also
/// for who is not in danger.
const SHINING: [u32; 3] = [0xB_BDFA, 0xB_BDEA, 0xB_BDDA];
const QUIET: [u32; 3] = [0xB_BE32, 0xB_BE2E, 0xB_BE2A];
const LYING: [u32; 3] = [0xB_BE76, 0xB_BE56, 0xB_BE36];

#[derive(Debug, Clone, PartialEq, Eq)]
struct Side {
    end: Place,
    sign: Place,
    size: Row<7>,
    left: Row<7>,
    lost: Row<7>,
    /// What shines while there is little left.
    alarms: [Place; 3],
    was_lying: bool,
    /// Steps that the colors of who has just fallen still last.
    flashes: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Guards {
    sides: [Side; 2],
    /// Which ones were breaking in the last step.
    breaking: u8,
    /// For the colors while they break: steps left, and which ones.
    shines: (i8, u8),
}

impl Guards {
    pub(super) fn new(program: &Memory, players: &[Shown; 2]) -> Result<Self, DataError> {
        const PALETTES: [u16; 2] = [0x3B, 0x1C];
        const LOST_PALETTES: [u16; 2] = [0x3D, 0x1D];
        let side = |side: usize| {
            let [size, _] = players[side].guard;
            let line = |attributes| Row::line(side, COLUMNS, attributes, LINE);
            let mut one = Side {
                end: [0x2760, PALETTES[side] & 0x1F, 0, LINE],
                sign: [0, 0x117, 0, LINE],
                size: line(PALETTES[side]),
                left: line(PALETTES[side]),
                lost: line(LOST_PALETTES[side]),
                alarms: [[0; 4]; 3],
                was_lying: false,
                flashes: 0,
            };
            one.left.fill(program, LEFT, (size as i8).max(0).into())?;
            one.lost.fill(program, LOST, 0)?;
            one.set_end(program, side, size)?;
            Ok(one)
        };
        Ok(Self { sides: [side(0)?, side(1)?], breaking: 0, shines: (0, 0) })
    }

    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
        colors: &mut Colors,
    ) -> Result<(), DataError> {
        for (side, player) in players.iter().enumerate() {
            self.sides[side].set_end(program, side, player.guard[0])?;
        }
        if players.iter().all(|one| one.health >= 0) {
            self.show_lost(program, players, around, colors)?;
            self.breaking = around.breaking;
        }
        for (side, player) in players.iter().enumerate() {
            self.sides[side].step(program, side, player, around.steps, colors)?;
        }
        Ok(())
    }

    /// What was lost shines while the stage is hidden, and then goes away (`0xBB476`).
    fn show_lost(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
        colors: &mut Colors,
    ) -> Result<(), DataError> {
        /// The colors of a palette, and those that change.
        const COLORS: u32 = 0x35_F8F4;
        const LISTS: u32 = 0xB_BDCA;
        let has_some = |side: usize| players[side].guard[0] >= LITTLE as u8;
        let first = players.iter().position(|one| one.has_broken);
        let starts = match first {
            Some(side) => side,
            None if around.breaking != 0 => {
                for side in (0..2).filter(|side| around.breaking >> side & 1 != 0) {
                    if !has_some(side) {
                        continue;
                    }
                    self.shines.0 -= 1;
                    if self.shines.0 < 0 {
                        self.shines = (2, (self.shines.1 + 1) % 2);
                        let from = (LISTS, self.shines.1);
                        colors.put_one(program, Colors::BOTH, 0..16, from)?;
                    }
                    let before = players[side].guard_before;
                    let one = &mut self.sides[side];
                    one.lost.fill(program, LOST, (before as i8).into())?;
                    one.set_end(program, side, before)?;
                    if side == 1 {
                        one.end[0] = 0x2711;
                    }
                }
                return Ok(());
            }
            None if self.breaking != 0 => 0,
            None => return Ok(()),
        };
        for (side, player) in players.iter().enumerate().skip(starts) {
            if has_some(side) {
                colors.put(program, Colors::BOTH, 0..16, COLORS)?;
                if !player.has_broken && self.breaking >> side & 1 == 0 {
                    continue;
                }
            }
            self.sides[side].lost.fill(program, LOST, 0)?;
        }
        Ok(())
    }

    pub(super) fn list(&self) -> Vec<Place> {
        let [first, second] = &self.sides;
        let mut list = Vec::with_capacity(52);
        list.extend([first.end, second.end]);
        for row in [&first.lost, &second.lost, &first.size, &first.left, &second.size, &second.left]
        {
            list.extend(row.0);
        }
        list.extend([first.sign, second.sign]);
        for (one, other) in first.alarms.iter().zip(&second.alarms) {
            list.extend([one, other]);
        }
        list
    }
}

impl Side {
    /// Where it ends.
    fn set_end(&mut self, program: &Memory, side: usize, size: u8) -> Result<(), DataError> {
        const END: u16 = 0x2760;
        const SIGNS: [u16; 2] = [0x2771, 0x2712];
        const AWAY: [u16; 2] = [0u16.wrapping_sub(0x22), 3];
        let x = word(program, ENDS[side] + 2 * u32::from(size))?;
        let x = if side == 0 { x.wrapping_sub(1) } else { x };
        (self.end[0], self.end[2]) = (END, x);
        (self.sign[0], self.sign[2]) = (SIGNS[side], x.wrapping_add(AWAY[side]));
        Ok(())
    }

    fn step(
        &mut self,
        program: &Memory,
        side: usize,
        player: &Shown,
        steps: u8,
        colors: &mut Colors,
    ) -> Result<(), DataError> {
        const FLASHES: u8 = 8;
        let [size, used] = player.guard;
        let left = size.wrapping_sub(used) as i8;
        self.size.fill(program, SIZES, (size as i8).into())?;
        self.left.fill(program, LEFT, left.into())?;
        let mut paint = |lists, index| {
            colors.put_one(program, side, 0..1, (by_style(player.character.style, lists), index))
        };
        if self.flashes != 0 {
            self.flashes -= 1;
            return paint(LYING, self.flashes & 7);
        }
        if player.is_lying && !self.was_lying {
            self.flashes = FLASHES;
        }
        self.was_lying = player.is_lying;
        self.alarms = if player.health >= 0 && left < LITTLE {
            paint(SHINING, steps & 3)?;
            alarms(program, side, steps)?
        } else {
            paint(QUIET, 0)?;
            self.alarms.map(|[_, _, x, y]| [EMPTY, 0x17, x, y])
        };
        Ok(())
    }
}

/// `0xBB7A6`.
fn alarms(program: &Memory, side: usize, steps: u8) -> Result<[Place; 3], DataError> {
    const TILES: [u32; 3] = [0xB_BED6, 0xB_BF16, 0xB_BE96];
    const PLACES: [[[u16; 3]; 3]; 2] = [
        [[0x117, 0x98, 0x2E], [0x117, 0x9F, 0x28], [0x417, 0x60, 0x31]],
        [[0x137, 0xC8, 0x2E], [0x137, 0xC1, 0x28], [0x417, 0xCC, 0x31]],
    ];
    let mut all = [[0; 4]; 3];
    for ((one, tiles), [attributes, x, y]) in all.iter_mut().zip(TILES).zip(PLACES[side]) {
        *one = [word(program, tiles + 2 * u32::from(steps & 0x1F))?, attributes, x, y];
    }
    Ok(all)
}
