//! The rounds that each one has won, and what is around them (`0xB3B38`).

use super::{EMPTY, Marks, Memory, Place, Row, Shown, won};
use crate::DataError;
use alloc::vec::Vec;

/// Tiles for a round that nobody has won, or that has been won without losing health.
const NONE: [u16; 2] = [0x2634, 0x1D];
const PERFECT: u16 = 0x2636;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rounds {
    /// Those that are seen as they are. A new one has another look for some steps, and how many are left.
    known: [Marks; 2],
    fresh: u8,
    marks: [[Row<3>; 3]; 2],
    streak: Row<3>,
}

impl Rounds {
    pub(super) fn new(program: &Memory, players: &[Shown; 2]) -> Result<Self, DataError> {
        const LINE: u16 = 0x10;
        const PALETTE: u16 = 0x1D;
        const COLUMNS: [[u16; 3]; 2] = [[0xA0, 0x90, 0x80], [0xD0, 0xE0, 0xF0]];
        /// How far its marks are from each one.
        const AWAY: u16 = 8;
        let marks = COLUMNS.map(|columns| {
            columns.map(|x| {
                let place = |x| [EMPTY, PALETTE, x, LINE];
                Row([place(x), place(x - AWAY), place(x - AWAY)])
            })
        });
        let mut rounds = Self {
            known: players.each_ref().map(|one| one.marks),
            fresh: 0,
            marks,
            streak: streak(players),
        };
        rounds.step(program, players)?;
        Ok(rounds)
    }

    pub(super) fn step(&mut self, program: &Memory, players: &[Shown; 2]) -> Result<(), DataError> {
        /// What there is for each kind of victory, and only for some steps.
        const FRESH: u8 = 3;
        const KINDS: u32 = 0xB_43C0;
        const NEW: u32 = 0xB_4400;
        const KIND: u8 = 0xF;
        self.streak = streak(players);
        let marks = players.each_ref().map(|one| one.marks);
        self.fresh = match self.fresh {
            0 if marks != self.known => FRESH,
            left => left.saturating_sub(1),
        };
        if self.fresh == 0 {
            self.known = marks;
        }
        for ((rows, marks), known) in self.marks.iter_mut().zip(marks).zip(self.known) {
            for ((row, mark), known) in rows.iter_mut().zip(marks).zip(known) {
                let is_known = mark == known;
                let list = if is_known { KINDS } else { NEW };
                let kind = if mark == 0 {
                    NONE
                } else {
                    let from = list + 4 * u32::from(mark & KIND);
                    Row::<1>::read(program, from)?.0[0][..2].try_into().unwrap_or(NONE)
                };
                row.0[0][..2].copy_from_slice(&kind);
                if is_known && mark & won::PERFECT != 0 {
                    row.0[1][0] = PERFECT;
                }
            }
        }
        Ok(())
    }

    pub(super) fn list(&self) -> Vec<Place> {
        /// What is between them, and in the corners.
        const START: [Place; 7] = [
            [0x2637, 0x53B, 0, 0x10],
            [0x263D, 0x13B, 0, 0x20],
            [0x2637, 0x51C, 0x120, 0x10],
            [0x263D, 0x11C, 0x160, 0x20],
            [0x27D0, 0x111D, 0xB0, 0x18],
            [0x2631, 0x23B, 0x90, 0x10],
            [0x2631, 0x21C, 0xC0, 0x10],
        ];
        const END: [Place; 2] = [[0x2940, 0x1D, 0xB0, 0x28], [0x2941, 0x1D, 0xC0, 0x28]];
        /// Where the points go, which are not seen in a match of two players.
        const POINTS: [u16; 3] = [EMPTY, 0x16, 0xF];
        const DIGITS: core::ops::Range<u16> = 0..7;
        const WIDE: u16 = 9;
        let points =
            [0x3B, 0x100].into_iter().flat_map(|from| DIGITS.map(move |digit| from + WIDE * digit));
        let [tile, attributes, line] = POINTS;
        let points = points.map(|x| [tile, attributes, x, line]);
        let marks = self.marks.iter().flatten().flat_map(|row| &row.0);
        let start = START.iter().chain(marks).copied();
        start.chain(self.streak.0).chain(points).chain(END).collect()
    }
}

/// How many matches somebody has won, and nothing if it is none (`0xB3D04`).
fn streak(players: &[Shown; 2]) -> Row<3> {
    const NOTHING: Place = [EMPTY, 0x16, 0x20, LINE];
    const LINE: u16 = 0x10;
    /// What is said of one, and of more.
    const WIN: [u16; 2] = [0xA28, 0x116];
    const WINS: [u16; 2] = [0xA80, 0x216];
    const DIGITS: u16 = 0xAF5;
    /// The columns of the text and of both digits, and how much less they are if it is more than one.
    const COLUMNS: [[u16; 3]; 2] = [[0x63, 0x4D, 0x55], [0x128, 0x111, 0x119]];
    const LESS: [[u16; 3]; 2] = [[8, 8, 8], [8, 7, 7]];
    let Some(side) = players.iter().position(|one| one.streak != 0) else {
        return Row([NOTHING; 3]);
    };
    let count = players[side].streak;
    let [tile, attributes] = if count == 1 { WIN } else { WINS };
    let mut columns = COLUMNS[side];
    if count > 1 {
        columns.iter_mut().zip(LESS[side]).for_each(|(x, less)| *x -= less);
    }
    let digit = |digit: u8| DIGITS + u16::from(digit);
    let tens = if count < 10 { EMPTY } else { digit(count / 10 % 10) };
    let [text, first, second] = columns;
    Row([
        [tile, attributes, text, LINE],
        [tens, 0x16, first, LINE],
        [digit(count % 10), 0x16, second, LINE],
    ])
}
