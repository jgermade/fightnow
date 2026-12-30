//! The colors of the endings: there are some copies of all of them, and what is seen is one of those, or how it changes to
//! another one.

use super::super::BRIGHT;
use crate::{
    DataError,
    alpha::character::{long, word},
    rom::Memory,
};
use alloc::vec::Vec;

/// The colors of a palette, and the palettes of the objects or of a layer.
pub(super) const PALETTE: usize = 16;
pub(super) const GROUP: usize = 32;
/// All of them, one group after another: the objects, and the three layers.
const COLORS: usize = 4 * GROUP * PALETTE;
/// The first palette of the objects that is always the same.
const FIXED: usize = 29;

/// One of the copies.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Bank {
    /// The only one that changes little by little (`$90C000`).
    Live,
    /// Two others, where the colors of what comes next are put.
    Spare(usize),
    White,
    Black,
}

/// How the live ones change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Change {
    /// Until nothing is seen (`0x16FA0`). The palettes that have already got there, a bit for each one.
    Darker([u32; 4]),
    /// Until they are as bright as they can be (`0x16E5A`). Nothing else goes on.
    Brighter,
    /// Until everything is white (`0x17092`).
    Whiter(u8),
    /// From white to those of the spare ones that are not seen (`0x17140`).
    FromWhite(u8),
    /// There is nothing left to do, but it is not known until some steps later.
    Done(u8),
}

/// Which list of colors goes to each group.
pub(super) type Lists = [u16; 4];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Colors {
    live: Vec<u16>,
    /// Those of the players of the last fight, which come back with each stage.
    players: Vec<u16>,
    spare: [Vec<u16>; 2],
    /// Which of the spare ones is seen, or has been the last to be seen (`$-5162`).
    front: usize,
    /// What is seen (`$20`), and what was seen before (`$-513E`).
    seen: Bank,
    before: Bank,
    change: Option<Change>,
    /// How long it takes to know that all is white, or that it is not any longer: the machine is so busy then that it is not
    /// always the same.
    pub lag: u8,
    /// A change is half done.
    is_half: bool,
    /// The lists of this ending.
    lists: u32,
}

impl Colors {
    /// How long it takes most of the times.
    pub const LAG: u8 = 1;

    /// `live` is what is seen when the ending starts.
    pub fn new(program: &Memory, live: Vec<u16>, ending: u8) -> Result<Self, DataError> {
        const LISTS: u32 = 0x2_6C40;
        const PLAYERS: usize = 10 * PALETTE;
        let mut colors = Self {
            players: live[..PLAYERS].to_vec(),
            live,
            spare: [0; 2].map(|_| alloc::vec![0; COLORS]),
            front: 0,
            seen: Bank::Live,
            before: Bank::Live,
            change: None,
            is_half: false,
            lag: Self::LAG,
            lists: long(program, LISTS + 4 * u32::from(ending))?,
        };
        put_fixed(program, &mut colors.live, true)?;
        Ok(colors)
    }

    pub fn is_changing(&self) -> bool {
        self.change.is_some()
    }

    /// Whether it takes as long as the machine has that day.
    pub fn is_uncertain(&self) -> bool {
        matches!(self.change, Some(Change::Whiter(_) | Change::FromWhite(_)))
    }

    /// Whether the rest has to wait.
    pub fn stops_all(&self) -> bool {
        self.change == Some(Change::Brighter)
    }

    /// Those that are seen, if they can be changed.
    pub fn current(&mut self) -> Option<&mut Vec<u16>> {
        match self.seen {
            Bank::Live => Some(&mut self.live),
            Bank::Spare(one) => Some(&mut self.spare[one]),
            Bank::White | Bank::Black => None,
        }
    }

    pub fn live(&mut self) -> &mut Vec<u16> {
        &mut self.live
    }

    /// A copy of what is seen.
    pub fn all(&self, program: &Memory) -> Result<Vec<u16>, DataError> {
        let color = match self.seen {
            Bank::Live => return Ok(self.live.clone()),
            Bank::Spare(one) => return Ok(self.spare[one].clone()),
            Bank::White => 0xFFFF,
            Bank::Black => BRIGHT,
        };
        plain(program, color)
    }

    /// The spare ones that are or have been seen are white from now on.
    pub fn fill_front(&mut self, program: &Memory) -> Result<(), DataError> {
        self.spare[self.front] = plain(program, 0xFFFF)?;
        Ok(())
    }

    /// Goes on for a step.
    pub fn step(&mut self) {
        let Some(change) = &mut self.change else { return };
        // There is so much to do that each one takes two steps.
        if matches!(change, Change::Whiter(_) | Change::FromWhite(_)) {
            self.is_half = !self.is_half;
            if self.is_half {
                return;
            }
        }
        match change {
            Change::Done(0) => self.change = None,
            Change::Done(left) => *left -= 1,
            Change::Darker(done) => {
                let palettes = self.live.chunks_exact_mut(PALETTE).enumerate();
                for (at, palette) in palettes {
                    let (group, bit) = (at / GROUP, 1 << (at % GROUP));
                    if done[group] & bit != 0 {
                        continue;
                    }
                    if palette[0] & BRIGHT == 0 {
                        done[group] |= bit;
                    } else {
                        palette.iter_mut().for_each(|color| *color = color.wrapping_sub(0x1000));
                    }
                }
                if done.iter().all(|group| *group == !0) {
                    self.change = Some(Change::Done(0));
                    self.seen = Bank::Black;
                }
            }
            Change::Brighter => {
                let mut is_over = true;
                for group in self.live.chunks_exact_mut(GROUP * PALETTE) {
                    if group[0] & BRIGHT != BRIGHT {
                        is_over = false;
                        group.iter_mut().for_each(|color| *color = color.wrapping_add(0x1000));
                    }
                }
                if is_over {
                    self.change = Some(Change::Done(1));
                }
            }
            Change::Whiter(left) => {
                if *left == 0 {
                    self.change = self.lag.checked_sub(1).map(Change::Done);
                    self.seen = Bank::White;
                    return;
                }
                *left -= 1;
                for (at, color) in self.live.iter_mut().enumerate() {
                    if !(FIXED * PALETTE..GROUP * PALETTE).contains(&at) {
                        *color = nearer(*color, 0xFFF);
                    }
                }
            }
            Change::FromWhite(left) => {
                if *left == 0 {
                    self.change = self.lag.checked_sub(1).map(Change::Done);
                    return;
                }
                *left -= 1;
                let to = &self.spare[1 - self.front];
                for (color, to) in self.live.iter_mut().zip(to) {
                    *color = nearer(*color, *to);
                }
            }
        }
    }

    /// Starts one of the changes, or shows something else at once (`0x26206`).
    pub fn change(&mut self, program: &Memory, way: u8, lists: Lists) -> Result<(), DataError> {
        const STEPS: u8 = 15;
        self.is_half = true;
        match way {
            0 | 2 => {
                if self.seen != Bank::Live {
                    self.live = self.all(program)?;
                }
                self.seen = Bank::Live;
                self.change = Some(if way == 0 {
                    // The texts go on as they are.
                    Change::Darker([1 << 31 | 1 << 29, 0, 0, 0])
                } else {
                    Change::Whiter(STEPS)
                });
            }
            1 => {
                read(program, self.lists, &mut self.live, lists, FIXED, false)?;
                self.seen = Bank::Live;
                self.change = Some(Change::Brighter);
            }
            3 => {
                let back = &mut self.spare[1 - self.front];
                read(program, self.lists, back, lists, FIXED, true)?;
                self.live = plain(program, 0xFFFF)?;
                self.seen = Bank::Live;
                self.change = Some(Change::FromWhite(STEPS));
            }
            4 | 5 => {
                self.before = self.seen;
                self.seen = if way == 4 { Bank::White } else { Bank::Black };
            }
            _ => self.seen = self.before,
        }
        Ok(())
    }

    /// Puts some lists in the spare ones that are not seen, and shows them (`0x26710`).
    pub fn show(
        &mut self,
        program: &Memory,
        lists: Lists,
        is_bright: bool,
    ) -> Result<(), DataError> {
        self.front = 1 - self.front;
        let front = &mut self.spare[self.front];
        read(program, self.lists, front, lists, FIXED + 1, is_bright)?;
        self.seen = Bank::Spare(self.front);
        Ok(())
    }

    /// Puts a part of a list somewhere (`0x266BC`): the ones that are seen or not, and which palettes.
    pub fn put(
        &mut self,
        program: &Memory,
        [to, list, first, count]: [u16; 4],
        is_bright: bool,
    ) -> Result<(), DataError> {
        let list = long(program, self.lists + 4 * u32::from(list))?;
        let bank = match to {
            0 => Some(&mut self.spare[self.front]),
            2 => Some(&mut self.spare[1 - self.front]),
            4 => self.current(),
            _ => Some(&mut self.live),
        };
        let Some(bank) = bank else { return Ok(()) };
        copy(program, list, &mut bank[usize::from(first / 2)..], count.into(), is_bright)
    }

    /// The colors of a stage come (`0x1FAE2` and `0x1F892`). Those of the characters stay as they were.
    pub fn enter(
        &mut self,
        program: &Memory,
        stage: &[u16],
        is_bright: bool,
    ) -> Result<(), DataError> {
        const OWN: [core::ops::Range<usize>; 2] =
            [15 * PALETTE..21 * PALETTE, GROUP * PALETTE..COLORS];
        /// Those of the bars, with two that are others.
        const BARS: (usize, u32, usize) = (21, 0x33_BB14, 9);
        const OTHERS: (usize, [u16; 2]) = (25 * PALETTE + 13, [0xFFF, 0xCCC]);
        let light = if is_bright { BRIGHT } else { 0 };
        for range in OWN {
            for (to, color) in self.live[range.clone()].iter_mut().zip(&stage[range]) {
                *to = color & !BRIGHT | light;
            }
        }
        self.live[..self.players.len()].copy_from_slice(&self.players);
        let (first, from, count) = BARS;
        for (at, from) in (first..first + count).zip((from..).step_by(2 * PALETTE)) {
            copy_palette(program, &mut self.live[PALETTE * at..], from, is_bright)?;
        }
        let (first, others) = OTHERS;
        self.live[first..first + others.len()].copy_from_slice(&others.map(|one| one | light));
        for color in &mut self.live[..self.players.len()] {
            *color = *color & !BRIGHT | light;
        }
        put_fixed(program, &mut self.live, true)?;
        // Nothing is seen until its tiles are ready.
        self.seen = Bank::Black;
        Ok(())
    }

    /// Those that are not spare are seen.
    pub fn see_live(&mut self) {
        self.seen = Bank::Live;
    }
}

/// All of them the same, but those of the texts.
fn plain(program: &Memory, color: u16) -> Result<Vec<u16>, DataError> {
    let mut colors = alloc::vec![color; COLORS];
    put_fixed(program, &mut colors, true)?;
    Ok(colors)
}

/// Those of the texts (`0x2689A`): the last three of the objects.
fn put_fixed(program: &Memory, colors: &mut [u16], is_bright: bool) -> Result<(), DataError> {
    const FROM: [u32; 3] = [0x33_BFF4, 0x33_C034, 0x33_C054];
    for (at, from) in (FIXED..).zip(FROM) {
        copy_palette(program, &mut colors[PALETTE * at..], from, is_bright)?;
    }
    Ok(())
}

/// Puts one list in each group. The first group has fewer.
fn read(
    program: &Memory,
    lists: u32,
    colors: &mut [u16],
    numbers: Lists,
    first: usize,
    is_bright: bool,
) -> Result<(), DataError> {
    let groups = colors.chunks_exact_mut(GROUP * PALETTE);
    for (at, (group, number)) in groups.zip(numbers).enumerate() {
        let list = long(program, lists + 4 * u32::from(number))?;
        copy(program, list, group, if at == 0 { first } else { GROUP }, is_bright)?;
    }
    put_fixed(program, colors, is_bright)
}

fn copy_palette(
    program: &Memory,
    colors: &mut [u16],
    from: u32,
    is_bright: bool,
) -> Result<(), DataError> {
    let light = if is_bright { BRIGHT } else { 0 };
    for (color, at) in colors[..PALETTE].iter_mut().zip((from..).step_by(2)) {
        *color = word(program, at)? | light;
    }
    Ok(())
}

/// Copies the palettes that a list says (`0x267B6`): each entry has a table, one of its rows, where they start in it, and how
/// many there are.
fn copy(
    program: &Memory,
    list: u32,
    colors: &mut [u16],
    count: usize,
    is_bright: bool,
) -> Result<(), DataError> {
    const TABLES: u32 = 0x2_6B70;
    /// Those of the first tables have the addresses of others.
    const OF_TABLES: u16 = 8;
    let mut palettes = colors.chunks_exact_mut(PALETTE).take(count);
    let mut at = list;
    loop {
        let [table, row, first, many] = [0, 2, 4, 6].map(|more| word(program, at + more));
        let (table, row, first, many) = (table?, u32::from(row?), first? as i16, many?);
        at += 8;
        let start = long(program, TABLES + u32::from(table))?;
        let start = if table <= OF_TABLES {
            long(program, start + row)?
        } else {
            start.wrapping_add_signed(i32::from(word(program, start + row)? as i16))
        };
        let start = start.wrapping_add_signed(first.into());
        for number in 0..u32::from(many) {
            let Some(palette) = palettes.next() else { return Ok(()) };
            copy_palette(program, palette, start + 0x20 * number, is_bright)?;
        }
        if palettes.len() == 0 {
            return Ok(());
        }
    }
}

/// Each component one step nearer to that of another color. The brightness stays.
fn nearer(color: u16, to: u16) -> u16 {
    [0, 4, 8].into_iter().fold(color, |color, shift| {
        let part = |one: u16| one >> shift & 0xF;
        match part(color).cmp(&part(to)) {
            core::cmp::Ordering::Less => color + (1 << shift),
            core::cmp::Ordering::Equal => color,
            core::cmp::Ordering::Greater => color - (1 << shift),
        }
    })
}
