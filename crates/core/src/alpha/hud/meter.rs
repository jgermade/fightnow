//! The meters for the super combos, which are not the same with each style (`0xB4DF2`).

use super::{Around, Colors, EMPTY, Memory, Place, Row, Shown, Style, by_style, byte, word};
use crate::DataError;
use alloc::vec::Vec;

const COLUMNS: [u16; 2] = [0x20, 0x150];
const LINE: u16 = 0xE0;
/// How many levels there are in each value of the meter (`0xB6924`), and with all of them.
const LEVELS: u32 = 0xB_6924;
const FULL: u8 = 3;
/// All of the meter.
const MOST: u8 = 0x90;
/// With this, style V can be active.
const HALF: u8 = 0x48;
/// The tiles for each value with styles X, A and V, and those of style A while a super combo starts.
const BARS: [u32; 3] = [0xB_6C8C, 0xB_6C8C + 0xA32, 0xB_6C8C + 2 * 0xA32];
const STARTING: u32 = 0xB_654A;

/// The colors: with style V, with half of its meter, with style X, and with each of the levels of style A.
const V: u32 = 0xB_63BA;
const V_HALF: u32 = 0xB_63DA;
const X: u32 = 0xB_63FA;
const A: [u32; 3] = [0xB_641A, 0xB_643A, 0xB_645A];

/// Numbers that go round at some paces, for the colors.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Paces {
    /// Steps left and number.
    slow: [i8; 2],
    usual: [i8; 2],
    fast: [i8; 2],
    blink: [i8; 2],
}

impl Paces {
    /// `0xB4EBA`. Most times, one that changes leaves the next ones waiting.
    fn step(&mut self) {
        fn goes_on([left, number]: &mut [i8; 2], every: i8) -> Option<bool> {
            const COUNT: i8 = 8;
            *left -= 1;
            (*left < 0).then(|| {
                *left = every;
                *number = (*number + 1) % COUNT;
                *number == 0
            })
        }
        goes_on(&mut self.slow, 3);
        if goes_on(&mut self.usual, 2) == Some(false) || goes_on(&mut self.fast, 1) == Some(false) {
            return;
        }
        self.blink[0] -= 1;
        if self.blink[0] < 0 {
            self.blink = [1, self.blink[1] ^ 1];
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Side {
    names: Row<2>,
    frame: Row<2>,
    bar: Row<9>,
    extras: Row<4>,
    pointer: Place,
    /// It is not as usual because of what they were doing (`$40`), and it was full (`$42`).
    is_busy: bool,
    is_full: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Meters {
    sides: [Side; 2],
    paces: Paces,
}

impl Meters {
    pub(super) fn new(
        program: &Memory,
        players: &[Shown; 2],
        colors: &mut Colors,
    ) -> Result<Self, DataError> {
        let mut side = |side: usize| {
            const NAMES: [u32; 2] = [0xB_67E4 + 0x50, 0xB_6884 + 0x50];
            const FRAMES: [u32; 2] = [0xB_6784, 0xB_67B4];
            const EXTRAS: [[u32; 3]; 2] =
                [[0xB_66C4, 0xB_669C, 0xB_6674], [0xB_673C, 0xB_6714, 0xB_66EC]];
            const POINTERS: [Place; 2] = [[EMPTY, 0, 0xA0, 0xD8], [EMPTY, 0, 0xD0, 0xD8]];
            const PALETTES: [u16; 2] = [0x1B, 0x3C];
            const COLORS: [u32; 3] = [0x35_F714, 0x35_F854, 0x35_F7B4];
            let style = players[side].meter_style();
            // The last one has another name for it.
            const WHOLE: u32 = 0x20;
            let names = if players[side].has_whole_meter {
                NAMES[side] - WHOLE
            } else {
                NAMES[side] + by_style(style, [0, 0x10, 0x20])
            };
            colors.put(program, side, 0..16, by_style(style, COLORS))?;
            let mut bar = Row::line(side, COLUMNS, PALETTES[side], LINE);
            bar.fill(program, by_style(style, BARS), players[side].meter.into())?;
            Ok(Side {
                names: Row::read(program, names)?,
                frame: Row::read(program, FRAMES[side] + by_style(style, [0, 0x10, 0x20]))?,
                bar,
                extras: Row::read(program, by_style(style, EXTRAS[side]) + 8)?,
                pointer: POINTERS[side],
                is_busy: false,
                is_full: false,
            })
        };
        Ok(Self { sides: [side(0)?, side(1)?], paces: Paces::default() })
    }

    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
        colors: &mut Colors,
    ) -> Result<(), DataError> {
        self.paces.step();
        for (side, player) in players.iter().enumerate() {
            let step = Step { program, side, player, around, paces: self.paces };
            let one = &mut self.sides[side];
            let level = byte(program, LEVELS + u32::from(player.meter))?;
            match player.meter_style() {
                Style::X => one.step_x(step, level, colors)?,
                Style::A => one.step_a(step, level, colors)?,
                Style::V => one.step_v(step, level, colors)?,
            }
        }
        Ok(())
    }

    pub(super) fn list(&self) -> Vec<Place> {
        /// Two more that are not used.
        const REST: [Place; 2] = [[EMPTY, 0x16, 0xB0, LINE], [EMPTY, 0x16, 0xC0, LINE]];
        let [first, second] = &self.sides;
        let mut list = Vec::with_capacity(38);
        list.extend(first.names.0.iter().chain(&second.names.0));
        list.extend(first.frame.0.iter().chain(&second.frame.0));
        list.extend(first.bar.0.iter().chain(&second.bar.0));
        list.extend(first.extras.0.iter().chain(&second.extras.0));
        list.extend([first.pointer, second.pointer]);
        list.extend(REST);
        list
    }
}

/// What a side has to know in a step.
#[derive(Clone, Copy)]
struct Step<'a> {
    program: &'a Memory,
    side: usize,
    player: &'a Shown,
    around: Around,
    paces: Paces,
}

impl Step<'_> {
    /// All the colors of its palette, from a list.
    fn paint(self, colors: &mut Colors, list: u32, index: i8) -> Result<(), DataError> {
        colors.put_one(self.program, self.side, 0..16, (list, index as u8))
    }

    /// One of the two palettes of the hardware, which go after `0x1B`.
    fn palette(self) -> u16 {
        [0x1B, 0x1C][self.side]
    }

    /// For the sign that appears over a full meter, which changes: whether it is time to change, and to the second one.
    fn sign(self) -> Option<bool> {
        let pictures = self.around.pictures;
        (pictures & 0x3F == 0).then_some(pictures & 0x40 != 0)
    }
}

impl Side {
    fn show(&mut self, step: Step, list: u32, value: u8, is_other: bool) -> Result<(), DataError> {
        const PALETTES: [u16; 2] = [0x3B, 0x1C];
        const OTHER: [u16; 2] = [0x3B, 0x3C];
        self.bar.set_attributes(if is_other { OTHER } else { PALETTES }[step.side]);
        self.bar.fill(step.program, list, value.into())
    }

    fn set_extra(&mut self, index: usize, tile: u16, attributes: u16) {
        self.extras.0[index][..2].copy_from_slice(&[tile, attributes]);
    }

    /// `0xB4F90`.
    fn step_x(&mut self, step: Step, level: u8, colors: &mut Colors) -> Result<(), DataError> {
        /// The color that shines while a super combo starts.
        const STARTS: u32 = 0xB_649A;
        const COLOR: usize = 13;
        let palette = step.palette();
        let mut value = step.player.meter;
        if level != FULL && self.is_full {
            self.is_full = false;
            step.paint(colors, X, 0)?;
            (0..2).for_each(|index| self.set_extra(index, EMPTY, palette));
        } else if step.player.is_freezing {
            self.is_busy = true;
            let from = (STARTS, step.around.steps & 3);
            colors.put_one(step.program, step.side, COLOR..COLOR + 1, from)?;
            value = MOST;
            (0..2).for_each(|index| self.set_extra(index, EMPTY, palette));
        } else {
            if core::mem::take(&mut self.is_busy) {
                step.paint(colors, X, 0)?;
            }
            if level == FULL {
                self.is_full = true;
                step.paint(colors, X, step.paces.slow[1])?;
                self.set_extra(0, 0x265E, 0x100 | palette);
                self.set_extra(1, 0x2659, 0x400 | palette);
            }
        }
        self.show(step, BARS[0], value, false)
    }

    /// `0xB50E4`.
    fn step_a(&mut self, step: Step, level: u8, colors: &mut Colors) -> Result<(), DataError> {
        /// Colors for each level and strength, some of which do not change.
        const STARTS: u32 = 0xB_64BA;
        const FIRST: usize = 9;
        const COUNT: usize = 6;
        const NONE: u16 = 0x1D;
        const POINTERS: [u16; 3] = [0x2694, 0x2695, 0x2696];
        const POINTED: u16 = 0x2692;
        const SIGNS: [[u16; 2]; 2] = [[0x2698, 0x215], [0x269D, 0x215]];
        const POINTER_COLUMNS: [u16; 2] = [0x10, 0x170];
        step.paint(colors, A[0], 0)?;
        let clear = |one: &mut Self| {
            (one.pointer[0], one.extras.0[0][0]) = (EMPTY, EMPTY);
            (1..3).for_each(|index| one.set_extra(index, EMPTY, NONE));
        };
        if level != FULL {
            clear(self);
        }
        let of_level = usize::from(level).checked_sub(1);
        if let Some(level) = of_level {
            step.paint(colors, A[level], step.paces.usual[1])?;
        }
        if !step.player.is_freezing {
            self.is_busy = false;
            if let Some(level) = of_level {
                let x = POINTER_COLUMNS[step.side];
                self.pointer = [POINTERS[level], step.palette(), x, LINE];
                self.extras.0[0][0] = POINTED;
            }
            if let Some(is_second) = step.sign().filter(|_| level == FULL) {
                let [tile, attributes] = SIGNS[usize::from(is_second)];
                self.set_extra(1, tile, attributes);
            }
            return self.show(step, BARS[1], step.player.meter, false);
        }
        self.is_busy = true;
        clear(self);
        let which = 2 * step.player.strength + level;
        if step.paces.blink[1] != 0 {
            let from = STARTS + 0x10 * u32::from(which);
            for (index, at) in (FIRST..FIRST + COUNT).zip((from..).step_by(2)) {
                let color = word(step.program, at)?;
                if color != 0 {
                    colors.0[step.side][index] = color;
                }
            }
        }
        self.show(step, STARTING, which, true)
    }

    /// `0xB53AA`.
    fn step_v(&mut self, step: Step, level: u8, colors: &mut Colors) -> Result<(), DataError> {
        /// Where the sign goes for each value of the meter, and its tiles while it is active, from the first one.
        const COLUMNS: [u32; 2] = [0xB_6A48, 0xB_6B6A];
        const TURNS: u32 = 0xB_6634;
        const SIGN: u16 = 0x293A;
        const SIGN_PALETTES: [u16; 2] = [0x103B, 0x101C];
        /// The time that is left, with three digits, for each value, and what the bar has then.
        const DIGITS: u32 = 0xB_8B22;
        const DIGIT_COLUMNS: [[u16; 3]; 2] = [[0xFFFE, 8, 0x17], [0x15E, 0x168, 0x178]];
        const VALUES: u32 = 0xB_69B6;
        const PALETTE: u16 = 0x1B;
        /// Colors that shine while they stop the other one.
        const STARTS: u32 = 0xB_64AA;
        let Step { program, side, player, around, .. } = step;
        let palette = step.palette();
        let column = word(program, COLUMNS[side] + 2 * u32::from(player.meter))?;
        let turn = if player.is_free {
            word(program, TURNS + 2 * u32::from(around.steps & 0x1F))?
        } else {
            0
        };
        self.pointer = [SIGN.wrapping_add(turn), SIGN_PALETTES[side], column, self.pointer[3]];
        if player.is_free {
            self.is_busy = true;
            step.paint(colors, V, step.paces.slow[1])?;
            for (index, x) in DIGIT_COLUMNS[side].into_iter().enumerate() {
                let at = DIGITS + 6 * u32::from(player.meter) + 2 * index as u32;
                self.set_extra(index, word(program, at)?, palette);
                self.extras.0[index][2] = x;
            }
            self.set_extra(3, EMPTY, PALETTE);
            let value = byte(program, VALUES + u32::from(player.meter))?;
            return self.show(step, BARS[2], value, false);
        }
        if player.is_freezing {
            colors.put_one(program, side, 12..14, (STARTS, around.steps & 3))?;
            self.set_extra(1, EMPTY, 0x15);
        } else {
            self.wait(step, level, colors)?;
        }
        self.show(step, BARS[2], player.meter, false)
    }

    /// Style V while it is not active (`0xB550E`).
    fn wait(&mut self, step: Step, level: u8, colors: &mut Colors) -> Result<(), DataError> {
        const PALETTE: u16 = 0x1B;
        const HALF_COLUMNS: [u16; 2] = [0xFFFF, 0x160];
        const FULL_COLUMNS: [u16; 2] = [0xFFFF, 0x162];
        /// Each of the signs, and where it goes.
        const SIGNS: [([u16; 2], [u16; 2]); 2] =
            [([0x26DD, 0x217], [0x50, 0x100]), ([0x28F2, 0x417], [0x40, 0xF0])];
        let palette = step.palette();
        let side = step.side;
        if level != FULL || core::mem::take(&mut self.is_busy) {
            self.is_full &= level == FULL;
            self.set_extra(0, EMPTY, PALETTE);
            self.set_extra(1, EMPTY, 0x17);
            self.extras.0[2][0] = EMPTY;
            self.set_extra(3, EMPTY, PALETTE);
            step.paint(colors, V, 0)?;
        }
        self.set_extra(0, EMPTY, palette);
        if step.player.meter >= HALF {
            self.set_extra(0, 0x293D, 0x1100 | palette);
            self.extras.0[0][2] = HALF_COLUMNS[side];
            self.set_extra(3, 0x29CB, 0x100 | palette);
            step.paint(colors, V_HALF, step.paces.fast[1])?;
        }
        if level == FULL {
            self.is_full = true;
            self.set_extra(0, 0x29AE, 0x1100 | palette);
            self.extras.0[0][2] = FULL_COLUMNS[side];
            self.set_extra(3, EMPTY, palette);
            if let Some(is_second) = step.sign() {
                let ([tile, attributes], columns) = SIGNS[usize::from(is_second)];
                self.set_extra(1, tile, attributes);
                self.extras.0[1][2] = columns[side];
            }
            step.paint(colors, V, step.paces.slow[1])?;
        }
        Ok(())
    }
}
