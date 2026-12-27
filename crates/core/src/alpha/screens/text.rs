//! Texts that are written letter by letter (`0xB382E`).

use crate::{
    DataError,
    alpha::{character::byte, scene::OVER_ALL},
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// A text of one or two lines.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Text {
    /// Where each letter is, from the start of the text, and its tile.
    letters: Vec<([i16; 2], u16)>,
    x: i16,
    y: i16,
    /// Steps that are left until something happens, and those between two letters.
    wait: i8,
    pace: i8,
    /// Letters that are seen.
    seen: usize,
    state: State,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waits,
    Writes,
    Done,
}

impl Text {
    /// The one that is at an address. It waits for some steps, and then writes a letter every `pace` steps and one more.
    pub fn new(
        program: &Memory,
        from: u32,
        [x, y]: [i16; 2],
        [wait, pace]: [i8; 2],
    ) -> Result<Self, DataError> {
        const WIDTH: i16 = 8;
        const LINE: i16 = 0x10;
        const FIRST: u16 = 0x280;
        const NOTHING_ELSE: u8 = 0x70;
        let mut letters = Vec::new();
        let mut at = from;
        let mut take = || {
            at += 1;
            byte(program, at - 1)
        };
        for row in [0, LINE] {
            let start = take()?;
            if row != 0 && start == NOTHING_ELSE {
                break;
            }
            let mut x = i16::from(start as i8);
            loop {
                let letter = take()?;
                if letter == 0 {
                    break;
                }
                x += WIDTH;
                letters.push(([x, row], u16::from(letter) + FIRST));
            }
        }
        Ok(Self { letters, x, y, wait, pace, seen: 0, state: State::Waits })
    }

    /// Goes on for a step. It can be asked to be all there at once. It says whether it is already.
    pub fn step(&mut self, is_hurried: bool) -> bool {
        match self.state {
            State::Waits => {
                self.wait -= 1;
                if self.wait < 0 {
                    self.state = State::Writes;
                    self.wait = self.pace;
                    self.seen = 1;
                }
            }
            State::Writes => {
                if !is_hurried {
                    self.wait -= 1;
                    if self.wait >= 0 {
                        return false;
                    }
                    self.wait = self.pace;
                    self.seen += 1;
                }
                if is_hurried || self.seen >= self.letters.len() {
                    self.seen = self.letters.len();
                    self.state = State::Done;
                }
            }
            State::Done => {}
        }
        self.state == State::Done
    }

    pub fn list(&self) -> Vec<Object> {
        const FIRST: u16 = 0x6C00;
        const PALETTE: u16 = 0x1F;
        const PART: u16 = 0x2000;
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        const POSITION: u16 = 0x3FF;
        let compose = |([x, y], code): &([i16; 2], u16)| Object {
            x: (self.x + LEFT + x) as u16 & POSITION | OVER_ALL,
            y: (BOTTOM - self.y + y) as u16 & POSITION | PART,
            code: code + FIRST,
            attributes: PALETTE,
        };
        self.letters.iter().take(self.seen).map(compose).collect()
    }
}
