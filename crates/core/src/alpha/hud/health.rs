//! The health of each one, with their face and name, and the clock (`0xB8E88`).

use super::{Around, Character, HEALTH, Memory, Place, Row, Shown, Style, word};
use crate::DataError;
use alloc::vec::Vec;

/// Where the bars are, from each side.
const COLUMNS: [u16; 2] = [0x20, 0x150];
const LINE: u16 = 0x20;

/// The tiles of the bar for each value, and those of what has just been lost.
const BAR: u32 = 0xB_9DAC;
const LOST: u32 = 0xB_A7DE;

/// A bar.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Bar {
    now: Row<9>,
    lost: Row<9>,
    /// What the second one still has.
    shown: i16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Bars {
    faces: [Place; 2],
    names: [Place; 2],
    clock: Row<2>,
    frame: Row<4>,
    bars: [Bar; 2],
}

impl Bars {
    pub(super) fn new(
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
    ) -> Result<Self, DataError> {
        const FRAME: u32 = 0xB_97CC;
        const CLOCK: [Place; 2] = [[0, 0x1D, 0xB2, 0x1C], [0, 0x1D, 0xBD, 0x1C]];
        let bar = |side: usize| {
            const ATTRIBUTES: [u16; 2] = [0x1D, 0x3D];
            let mut now = Row::line(side, COLUMNS, ATTRIBUTES[side], LINE);
            now.fill(program, BAR, players[side].health)?;
            let mut lost = Row::line(side, COLUMNS, 0, LINE);
            lost.0.iter_mut().for_each(|place| place[0] = 0);
            Ok(Bar { now, lost, shown: players[side].health })
        };
        let mut bars = Self {
            faces: [
                face(program, players[0].character, 0)?,
                face(program, players[1].character, 1)?,
            ],
            names: [
                name(program, players[0].character, 0)?,
                name(program, players[1].character, 1)?,
            ],
            clock: Row(CLOCK),
            frame: Row::read(program, FRAME)?,
            bars: [bar(0)?, bar(1)?],
        };
        bars.set_clock(around.time);
        Ok(bars)
    }

    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &[Shown; 2],
        around: Around,
    ) -> Result<(), DataError> {
        // What has been lost shines.
        let is_bright = around.steps & 2 != 0;
        for ((side, bar), player) in self.bars.iter_mut().enumerate().zip(players) {
            const USUAL: [u16; 2] = [0x1B, 0x3C];
            let (more, line) = if is_bright { (0x40, 0x1A) } else { (0, LINE) };
            for place in &mut bar.lost.0 {
                (place[1], place[3]) = (USUAL[side] + more, line);
            }
            if bar.shown == player.health {
                continue;
            }
            bar.shown = bar.shown.max(0);
            if bar.shown > player.health && around.steps & 3 == 0 {
                bar.shown -= 1;
            }
            bar.shown = bar.shown.max(player.health);
            bar.lost.fill(program, LOST, bar.shown)?;
            bar.now.fill(program, BAR, player.health)?;
        }
        self.set_clock(around.time);
        Ok(())
    }

    fn set_clock(&mut self, time: u8) {
        const DIGITS: u16 = 0x2615;
        for (place, digit) in self.clock.0.iter_mut().zip([time / 10, time % 10]) {
            place[0] = DIGITS + u16::from(digit);
        }
    }

    pub(super) fn list(&self) -> Vec<Place> {
        const NOTHING: [Place; 2] = [[0, 0x20, 0, 0]; 2];
        let bars = self.bars.iter().flat_map(|bar| bar.lost.0.iter().chain(&bar.now.0));
        let start = self.faces.iter().chain(&self.names).chain(&self.clock.0).chain(&self.frame.0);
        start.chain(bars).chain(&NOTHING).copied().collect()
    }
}

/// `0xB95E2`.
fn face(program: &Memory, of: Character, side: usize) -> Result<Place, DataError> {
    const LISTS: [u32; 2] = [0xB_996C, 0xB_9A7C];
    const PALETTES: [u16; 2] = [0, 5];
    /// *Chun-Li* has another one with style X.
    const CHUN_LI: u8 = 4;
    const OTHER: u8 = 0x20;
    let index = if of.index == CHUN_LI && of.style == Style::X { OTHER } else { of.index };
    let mut place = Row::<1>::read(program, LISTS[side] + 8 * u32::from(index))?.0[0];
    place[1] |= PALETTES[side];
    Ok(place)
}

/// `0xB9442`.
fn name(program: &Memory, of: Character, side: usize) -> Result<Place, DataError> {
    // Before each of these lists there is the one for Japan.
    const TILES: u32 = 0xB_982C;
    const COLUMNS: [u32; 2] = [0xB_98AC, 0xB_992C];
    const ATTRIBUTES: u16 = 0x316;
    const LINE: u16 = 0x23;
    let of = 2 * u32::from(of.index);
    Ok([word(program, TILES + of)?, ATTRIBUTES, word(program, COLUMNS[side] + of)?, LINE])
}

const _: () = assert!(HEALTH == 0x90, "the lists of the bars are for this health");
