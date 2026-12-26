//! What is said of the blows of each player: how many of them are a combo, and how special the last ones were (`0x7E506`). Each
//! one has a sign for that during all of the fight, and it makes others: how good a combo was, and how somebody won.

use super::{Around, Block, Cue, Kind, ONE, Sign, byte, long, word};
use crate::{
    DataError,
    alpha::{
        hud::won,
        score,
        sprite::{ADDED_PART, ADDED_TILES, Sprite},
    },
    rom::Memory,
};
use alloc::vec::Vec;

/// What the fight says of a player (`$114`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// They have started a special move while getting up.
    Reversal = 2,
    /// They were thrown, but not to the floor.
    Escape = 6,
    /// The first blow of the round was theirs.
    First = 8,
    /// They have answered to a blow that they had guarded.
    Answer = 0xA,
    /// They have stopped a blow with theirs.
    Counter = 0xC,
}

/// What the signs have to know of the fight.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct News {
    /// What they have not said yet of each player.
    pub calls: [Option<Call>; 2],
    /// How each one has just won, as in [`won`](crate::alpha::hud::won).
    pub victories: [Option<u8>; 2],
    /// How many blows of each one are now a combo (`$329`).
    pub counts: [u8; 2],
    /// The points that each one gets in this step with what is said.
    pub points: [u32; 2],
    /// The players are posing already (`$107`).
    pub is_safe: bool,
    /// Something hides the stage (`$124`).
    pub is_covered: bool,
}

impl Call {
    /// The number of the original.
    pub fn number(self) -> u8 {
        self as u8
    }
}

/// What a sign of the blows is saying (`$6`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Now {
    #[default]
    Nothing,
    Call(Call),
    /// A combo, and how many blows it takes for each way of saying it.
    Few,
    Many,
    /// With two digits.
    Most,
}

/// The rest of what a sign of the blows has.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Blows {
    now: Now,
    /// The last count that it has seen (`$44`), and the one that it says (`$45`).
    seen: u8,
    said: u8,
    /// Steps left for its other color (`$3B`).
    blink: u8,
    /// The tiles of the digits, their attributes, and the list of their places.
    digits: [u16; 2],
    attributes: [u16; 2],
    places: u32,
}

/// The animations of the signs of the blows, of how good a combo was, and of how somebody won.
const CALLS: u32 = 0x7_EB98;
const PRAISES: u32 = 0x7_F14E;
const VICTORIES: u32 = 0x7_F558;

/// The places of a digit and of two of them.
const ONE_DIGIT: u32 = 0x7_ED54;
const TWO_DIGITS: u32 = 0x7_ED90;
const DIGITS: u32 = 0x7_ECD8;
/// The usual color.
const PLAIN: u16 = 0x15;
const BLINKS: u8 = 3;
/// How long a combo that has ended is still seen.
const STAYS: i16 = 0x3C;

/// Which part of it they are doing.
const START: u8 = 0;
const GOES: u8 = 2;
const STAYS_ON: u8 = 4;
const ENDS: u8 = 6;
const OVER: u8 = 8;

/// The one of each player at its side.
fn at_side(side: usize, [left, right]: [i32; 2]) -> i32 {
    ONE * if side == 0 { left } else { right }
}

/// Another sign that one of them makes, and how much its row is over that one.
pub(super) const OVER_IT: u8 = 4;

impl Sign {
    /// The first step of any of these.
    pub(super) fn start_call(&mut self, program: &Memory) -> Result<(), DataError> {
        const SPEED: i32 = 0x10;
        match self.kind {
            Kind::Blows { side } => {
                (self.x, self.y) = (at_side(side, [0x40, 0x140]), 0xB7 * ONE);
                self.speed[0] = at_side(side, [SPEED, -SPEED]);
                self.show(program, CALLS, 0)?;
            }
            Kind::Praise { side, number } => {
                const COLUMNS: u32 = Memory::encrypted(0x7_EEC6);
                let row = 0x20 * side as u32 + 2 * u32::from(number);
                (self.x, self.y) =
                    (i32::from(word(program, COLUMNS + row)? as i16) * ONE, 0xB6 * ONE);
                self.speed[0] = at_side(side, [SPEED, -SPEED]);
                self.wait = 0x12;
                self.show(program, PRAISES, number)?;
            }
            Kind::Victory { side, kind } => {
                /// The ones of the version for America and Europe.
                const WEST: u8 = 0x20;
                let from = WEST + if kind & won::COVERED == 0 { 0 } else { 0x40 };
                (self.x, self.y) = (at_side(side, [-0xA0, 0x180]), 0xA8 * ONE);
                self.speed[0] = at_side(side, [SPEED, -SPEED]);
                self.wait = 9;
                self.show(program, VICTORIES, from + 0x10 * side as u8 + (kind & 0xF))?;
            }
            _ => {}
        }
        Ok(())
    }

    /// `0x7E586`. It says what other sign it makes, if any.
    pub(super) fn blows(
        &mut self,
        side: usize,
        around: &mut Around,
    ) -> Result<Vec<Kind>, DataError> {
        let mut made = Vec::new();
        let news = &mut around.news;
        if news.is_covered {
            return Ok(made);
        }
        let count = news.counts[side];
        if let Some(call) = news.calls[side].take() {
            (self.blows.now, self.part) = (Now::Call(call), START);
        } else if count != self.blows.seen {
            self.blows.seen = count;
            let now = match count {
                0 | 1 => None,
                2..=7 => Some(Now::Few),
                8 | 9 => Some(Now::Many),
                _ => Some(Now::Most),
            };
            if let Some(now) = now {
                (self.blows.now, self.part) = (now, START);
            }
        }
        if let Some(kind) = news.victories[side].take() {
            // It is not seen at the same time as some of the calls.
            if matches!(kind & 0xF, 7 | 9..=0xC) && matches!(self.blows.now, Now::Call(_)) {
                self.blows.now = Now::Nothing;
            }
            news.points[side] += score::of_victory(around.program, kind)?;
            made.push(Kind::Victory { side, kind });
        }
        match self.blows.now {
            Now::Nothing => {}
            Now::Call(call) => self.call(side, call, around)?,
            now => {
                let praise = self.count(side, now, around)?;
                made.extend(praise.map(|number| Kind::Praise { side, number }));
            }
        }
        Ok(made)
    }

    /// It comes from the side, and changes into what it says (`0x7E630`).
    fn call(&mut self, side: usize, call: Call, around: &mut Around) -> Result<(), DataError> {
        const COMES: u8 = 0x10;
        match self.part {
            START => {
                (self.part, self.wait) = (GOES, 7);
                around.news.points[side] += score::of_call(around.program, call.number())?;
                self.x = at_side(side, [-0x40, 0x1C0]);
                self.show(around.program, CALLS, COMES + side as u8)?;
            }
            GOES => {
                self.x += self.speed[0];
                if self.waited() {
                    self.part = STAYS_ON;
                }
            }
            STAYS_ON => {
                self.animation.step(around.program)?;
                if self.animation.is_over() {
                    (self.part, self.wait) = (ENDS, STAYS);
                    self.show(around.program, CALLS, call as u8 / 2)?;
                }
            }
            ENDS => {
                if self.waited() {
                    self.part = OVER;
                }
            }
            _ => return Ok(()),
        }
        self.is_seen = true;
        Ok(())
    }

    /// How many blows there are (`0x7E6FA`, `0x7E85C` and `0x7E8C0`). It says how good it was when it ends, if it is told.
    fn count(
        &mut self,
        side: usize,
        now: Now,
        around: &mut Around,
    ) -> Result<Option<u8>, DataError> {
        let program = around.program;
        let count = around.news.counts[side];
        let is_safe = around.news.is_safe;
        let blows = &mut self.blows;
        let mut praise = None;
        match self.part {
            START => {
                let tens = if now == Now::Most { u32::from(count / 10) } else { 0 };
                self.part = GOES;
                (self.wait, blows.blink, blows.said) = (0x40, BLINKS, count);
                let columns = if is_safe { [0x20, 0x120] } else { [0x40, 0x150] };
                self.x = at_side(side, columns);
                blows.attributes = [PLAIN; 2];
                blows.digits[0] = word(program, DIGITS + 2 * u32::from(count % 10))?;
                (blows.digits[1], blows.places) = if now == Now::Most {
                    (word(program, DIGITS + 2 * tens)?, TWO_DIGITS)
                } else {
                    (EMPTY, ONE_DIGIT)
                };
            }
            GOES => {
                if now == Now::Few {
                    // The digit jumps.
                    const JUMPS: u32 = Memory::encrypted(0x7_E7C8);
                    if self.wait != 0 {
                        self.wait -= 4;
                        blows.places = long(program, JUMPS + self.wait as u32)?;
                    }
                } else {
                    blows.blink = blows.blink.wrapping_sub(1);
                    if (blows.blink as i8) < 0 {
                        blows.blink = BLINKS;
                        blows.attributes[0] ^= 3;
                        if now == Now::Most {
                            blows.attributes[1] ^= 3;
                        }
                    }
                }
                if is_safe {
                    (self.part, blows.attributes) = (ENDS, [PLAIN; 2]);
                } else if count == 0 {
                    praise = praise_of(program, blows.said)?;
                    around.news.points[side] += score::of_told_combo(program, blows.said)?;
                    (self.part, self.wait, blows.attributes) = (STAYS_ON, STAYS, [PLAIN; 2]);
                    if now == Now::Few {
                        blows.places = ONE_DIGIT;
                    }
                }
            }
            STAYS_ON => {
                self.wait -= 1;
                if count != 0 || self.wait < 0 {
                    self.part = OVER;
                }
            }
            ENDS => {
                self.x = at_side(side, [0x20, 0x120]);
                if *around.cue >= Cue::Told {
                    self.part = OVER;
                }
            }
            _ => return Ok(None),
        }
        self.is_seen = true;
        self.text = Some(self.blows.text(program)?);
        Ok(praise)
    }

    /// `0x7EF06`. It sends the one that made it a bit to the side.
    pub(super) fn praise(&mut self, side: usize, around: &mut Around) -> Result<(), DataError> {
        const STEPS: u32 = Memory::encrypted(0x7_EF72);
        let Kind::Praise { number, .. } = self.kind else { return Ok(()) };
        if around.news.counts[side] != 0 {
            self.is_over = true;
            return Ok(());
        }
        if self.part == START {
            self.x += self.speed[0];
            let row = if side == 0 { 0 } else { 0x20 * (1 + u32::from(number)) };
            let away = word(around.program, STEPS + row + self.wait as u32)? as i16;
            around.sends[side] += i32::from(away) * ONE;
            self.wait -= 2;
            if self.wait < 0 {
                (self.part, self.wait) = (GOES, 0x33);
                self.animation.step(around.program)?;
            }
        } else {
            self.animation.step(around.program)?;
            if self.waited() {
                self.is_over = true;
                return Ok(());
            }
        }
        self.is_seen = true;
        Ok(())
    }

    /// `0x7F4FC`
    pub(super) fn victory(&mut self, around: &mut Around) -> Result<(), DataError> {
        if self.part == START {
            self.x += self.speed[0];
            if self.waited() {
                self.part = GOES;
                self.animation.step(around.program)?;
            }
        } else {
            if *around.cue >= Cue::Told {
                self.is_over = true;
                return Ok(());
            }
            self.animation.step(around.program)?;
        }
        self.is_seen = true;
        Ok(())
    }
}

/// A tile with nothing.
const EMPTY: u16 = 0x20;

impl Blows {
    /// Both digits, and what they count.
    fn text(&self, program: &Memory) -> Result<Sprite, DataError> {
        const HITS: [u16; 2] = [0xACD, 0x117];
        let [first, second] = self.digits;
        let tiles = [[first, self.attributes[0]], [second, self.attributes[1]], HITS];
        let block = |([code, attributes], at): ([u16; 2], u32)| {
            let [x, y] = [word(program, at)?, word(program, at + 2)?].map(|one| one as i16);
            Ok(Block { x, y, code: code + ADDED_TILES, attributes })
        };
        let blocks = tiles.into_iter().zip((self.places..).step_by(4)).map(block);
        let blocks = blocks.collect::<Result<_, _>>()?;
        Ok(Sprite { x: 0, y: 0, part: Some(ADDED_PART), blocks })
    }
}

/// How good a combo was, if it is told (`0x7EA4C`).
fn praise_of(program: &Memory, count: u8) -> Result<Option<u8>, DataError> {
    const LIST: u32 = Memory::encrypted(0x7_EA94);
    const MOST: u8 = 0xE;
    let number = byte(program, LIST + u32::from(count.min(MOST)))?;
    Ok((number < 0x80).then_some(number))
}

impl super::Signs {
    /// Of the signs of the blows, for comparisons: the side, what it says and its part, and the column.
    pub fn blows(&self) -> impl Iterator<Item = (usize, u8, u8, i16)> + '_ {
        self.places.iter().flatten().filter_map(|sign| {
            let Kind::Blows { side } = sign.kind else { return None };
            let says = match sign.blows.now {
                Now::Nothing => 0,
                Now::Call(call) => call as u8,
                Now::Few => 0x1A,
                Now::Many => 0x1C,
                Now::Most => 0x1E,
            };
            Some((side, says, sign.part, (sign.x >> 16) as i16))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::signs::{Random, Signs};
    use alloc::vec;

    /// The lists of digits and places, and animations that stay as they are.
    fn program() -> Memory {
        let mut data = vec![0; 0x36_0000];
        for list in [CALLS, PRAISES, VICTORIES] {
            for index in 0..0x40 {
                data[list as usize + 2 * index + 1] = 0x80;
            }
            data[list as usize + 0x80] = 1;
            data[list as usize + 0x81] = 0x40;
        }
        for (place, number) in [0xFF, 0xFF, 0, 1, 2].into_iter().enumerate() {
            data[0x7_EA94 + place] = number;
        }
        Memory::plain(data)
    }

    fn step(signs: &mut Signs, program: &Memory) {
        signs.step(program, &mut Random(0), 0, false, &mut Vec::new()).unwrap();
    }

    #[test]
    fn a_combo_is_counted_until_it_ends_and_then_it_is_told_how_good_it_was() {
        let program = program();
        let mut signs = Signs::default();
        signs.follow_blows(&program).unwrap();
        for count in [0, 1, 2, 3] {
            signs.news.counts[0] = count;
            step(&mut signs, &program);
            step(&mut signs, &program);
            let first = signs.blows().find(|one| one.0 == 0).unwrap();
            assert_eq!(first.1, if count < 2 { 0 } else { 0x1A }, "{count}");
        }
        signs.news.counts[0] = 0;
        step(&mut signs, &program);
        let praise = Kind::Praise { side: 0, number: 1 };
        assert!(signs.places.iter().flatten().any(|one| one.kind == praise));
        for _ in 0..0x60 {
            step(&mut signs, &program);
        }
        assert_eq!(signs.places.iter().flatten().count(), 2);
        assert!(signs.places.iter().flatten().all(|one| !one.is_seen));
    }

    #[test]
    fn a_call_comes_from_the_side_and_goes_away() {
        let program = program();
        let mut signs = Signs::default();
        signs.follow_blows(&program).unwrap();
        step(&mut signs, &program);
        signs.news.calls[1] = Some(Call::First);
        step(&mut signs, &program);
        let second = |signs: &Signs| signs.blows().find(|one| one.0 == 1).unwrap();
        assert_eq!(second(&signs), (1, 8, GOES, 0x1C0));
        for _ in 0..0x60 {
            step(&mut signs, &program);
        }
        assert_eq!(second(&signs), (1, 8, OVER, 0x140));
        assert_eq!(signs.news.calls, [None; 2]);
    }
}
