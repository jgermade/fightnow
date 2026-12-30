//! The rounds that each one has won, and what is around them (`0xB3B38`).

use super::{EMPTY, Marks, Memory, Place, Row, Shown, won};
use crate::DataError;
use alloc::vec::Vec;

/// Tiles for a round that nobody has won, and what is next to one that has been won without losing health, or while the other one covered.
const NONE: [u16; 2] = [0x2634, 0x1D];
const PERFECT: u16 = 0x2636;
const COVERED: u16 = 0x2635;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Rounds {
    /// Those that are seen as they are. A new one has another look for some steps, and how many are left.
    known: [Marks; 2],
    fresh: u8,
    marks: [[Row<3>; 3]; 2],
    streak: Row<3>,
    points: [Row<7>; 2],
    /// There is a sign for the guard of each one, but not when there are three.
    has_guards: bool,
}

impl Rounds {
    pub(super) fn new(
        program: &Memory,
        players: &[Shown; 2],
        pictures: u8,
    ) -> Result<Self, DataError> {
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
            streak: Row([NO_STREAK; 3]),
            points: [0, 1].map(no_points),
            has_guards: players.iter().all(|one| one.partner.is_none()),
        };
        rounds.step(program, players, pictures)?;
        Ok(rounds)
    }

    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        pictures: u8,
    ) -> Result<(), DataError> {
        /// What there is for each kind of victory, and only for some steps.
        const FRESH: u8 = 3;
        const KINDS: u32 = 0xB_43C0;
        const NEW: u32 = 0xB_4400;
        const KIND: u8 = 0xF;
        self.count(players, pictures);
        let marks = players.each_ref().map(|one| one.marks);
        self.fresh = match self.fresh {
            0 if marks != self.known => FRESH,
            left => left.saturating_sub(1),
        };
        if self.fresh == 0 {
            self.known = marks;
        }
        // There can be only one round.
        let is_only = players.iter().any(|one| one.survived.is_some());
        for ((rows, marks), known) in self.marks.iter_mut().zip(marks).zip(self.known) {
            for (round, ((row, mark), known)) in rows.iter_mut().zip(marks).zip(known).enumerate() {
                let is_known = mark == known;
                let list = if is_known { KINDS } else { NEW };
                let kind = if mark == 0 && round != 0 && is_only {
                    [EMPTY, NONE[1]]
                } else if mark == 0 {
                    NONE
                } else {
                    let from = list + 4 * u32::from(mark & KIND);
                    Row::<1>::read(program, from)?.0[0][..2].try_into().unwrap_or(NONE)
                };
                row.0[0][..2].copy_from_slice(&kind);
                if is_known && mark & won::PERFECT != 0 {
                    row.0[1][0] = PERFECT;
                }
                if is_known && mark & won::COVERED != 0 {
                    row.0[2][0] = COVERED;
                }
            }
        }
        Ok(())
    }

    /// The matches in a row, or the points against the computer. Then both of them are seen by turns, if there is any match
    /// (`0xB3C10`).
    fn count(&mut self, players: &[Shown; 2], pictures: u8) {
        const TURN: u8 = 0x40;
        let one = players.iter().enumerate().find_map(|(side, one)| Some((side, one.score?)));
        let Some((side, score)) = one else {
            self.streak = streak(players);
            return;
        };
        if players[side].streak != 0 || players[side].survived.is_some() {
            if !pictures.is_multiple_of(TURN) {
                return;
            }
            if pictures & TURN == 0 {
                self.streak = streak(players);
                self.points[side] = no_points(side);
                return;
            }
            self.streak = Row([NO_STREAK; 3]);
        }
        self.points[side] = points(side, score);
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
        let points = self.points.iter().flat_map(|row| row.0);
        let marks = self.marks.iter().flatten().flat_map(|row| &row.0);
        let start = START.iter().chain(marks).copied();
        let end = END
            .map(|[tile, colors, x, y]| [if self.has_guards { tile } else { EMPTY }, colors, x, y]);
        start.chain(self.streak.0).chain(points).chain(end).collect()
    }
}

/// Where the points of a side go, which are not seen in a match of two players.
fn no_points(side: usize) -> Row<7> {
    const COLUMNS: [u16; 2] = [0x3B, 0x100];
    const WIDE: u16 = 9;
    let mut x = COLUMNS[side];
    Row([(); 7].map(|()| {
        x += WIDE;
        [EMPTY, 0x16, x - WIDE, 0xF]
    }))
}

/// Their digits, without the zeros before them (`0xB4380`).
fn points(side: usize, score: u32) -> Row<7> {
    const ZERO: u16 = 0x28E8;
    let mut row = no_points(side);
    let mut left = score;
    for (index, place) in row.0.iter_mut().rev().enumerate() {
        if index == 0 || left != 0 {
            place[0] = ZERO + (left % 10) as u16;
        }
        left /= 10;
    }
    row
}

/// What there is instead of the matches in a row.
const NO_STREAK: Place = [EMPTY, 0x16, 0x20, 0x10];

/// How many matches somebody has won, and nothing if it is none (`0xB3D04`).
fn streak(players: &[Shown; 2]) -> Row<3> {
    const LINE: u16 = 0x10;
    /// What is said of one, and of more.
    const WIN: [u16; 2] = [0xA28, 0x116];
    const WINS: [u16; 2] = [0xA80, 0x216];
    const DIGITS: u16 = 0xAF5;
    /// The columns of the text and of both digits, and how much less they are if it is more than one.
    const COLUMNS: [[u16; 3]; 2] = [[0x63, 0x4D, 0x55], [0x128, 0x111, 0x119]];
    const LESS: [[u16; 3]; 2] = [[8, 8, 8], [8, 7, 7]];
    /// After the number of the opponent, when they come one after another (`0xB3DBC`).
    const NUMBERS: [[u16; 2]; 4] = [[0x334, 0x116], [0x336, 0x116], [0x338, 0x116], [0x33A, 0x116]];
    let is_one = |one: &Shown| one.streak != 0 || one.survived.is_some();
    let Some(side) = players.iter().position(is_one) else {
        return Row([NO_STREAK; 3]);
    };
    let streak = players[side].streak;
    let count = players[side].survived.map_or(streak, |beaten| beaten + 1);
    let [tile, attributes] = match players[side].survived {
        Some(beaten) => NUMBERS[usize::from(beaten).min(NUMBERS.len() - 1)],
        None if count == 1 => WIN,
        None => WINS,
    };
    let mut columns = COLUMNS[side];
    if streak != 1 {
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
