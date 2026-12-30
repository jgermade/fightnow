//! The title (`0x4650`), that waits until somebody starts.

use super::{
    BRIGHT,
    backdrop::{Backdrop, put_plain_colors},
    piece::{self, COMMON, FRONT, Piece, put_colors},
};
use crate::{
    DataError,
    alpha::{
        character::{byte, word},
        scene::OVER_ALL,
        sound::orders::{self},
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::{vec, vec::Vec};

/// The screen.
#[derive(Clone)]
pub struct Title {
    backdrop: Backdrop,
    pieces: Vec<Piece>,
    asks: Vec<Object>,
    /// How bright it still is, once it goes away.
    light: u8,
    is_leaving: bool,
    /// It counts until its colors are again as at first.
    clock: u8,
    /// Steps until something else is seen, if nobody starts.
    left: u16,
    says: Vec<Order>,
}

/// How long it is seen.
const LASTS: u16 = 0x160;
/// As bright as it can be.
const FULL: u8 = 0xF;

impl Title {
    /// The one of this game.
    pub fn new(program: &Memory) -> Result<Self, DataError> {
        const VOICE: u16 = 0x101;
        const LETTERS: u32 = 0x2F_2DE8;
        const FAR: u8 = 6;
        /// Which one of the list, where it is, and how far.
        const PIECES: [(u8, [i16; 2], u8); 8] = [
            (0x7, [0x78, 0x8F], FRONT),
            (0x8, [0xA0, 0x8F], FRONT),
            (0x9, [0xC8, 0x8F], FRONT),
            (0xA, [0xF0, 0x8F], FRONT),
            (0x1, [0xA5, 0xAB], FAR),
            (0x6, [0x40, 0x9F], FAR),
            (0xE, [0xB0, 0x88], FAR),
            (0xB, [0xF0, 0x90], FAR),
        ];
        let piece = |(number, place, row)| {
            let animation = Animation::of(program, LETTERS, number)?;
            Ok(Piece { row, ..Piece::new(animation, place, COMMON) })
        };
        Ok(Self {
            backdrop: Backdrop::title(program)?,
            pieces: PIECES.into_iter().map(piece).collect::<Result<_, _>>()?,
            asks: starts(program)?,
            light: FULL,
            is_leaving: false,
            clock: 0,
            left: LASTS,
            says: vec![orders::announcer(VOICE)],
        })
    }

    /// What is behind.
    pub fn backdrop(&self) -> &Backdrop {
        &self.backdrop
    }

    /// Whether somebody has started, and nothing is seen.
    pub fn is_over(&self) -> bool {
        self.light == 0
    }

    /// Whether somebody has started.
    pub fn is_leaving(&self) -> bool {
        self.is_leaving
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step.
    pub fn step(&mut self, starts: bool) {
        const ALL: u8 = 14 * 4;
        self.clock = (self.clock + 1) % ALL;
        if self.is_leaving {
            self.light = self.light.saturating_sub(1);
        }
        self.is_leaving |= starts;
        self.left = self.left.saturating_sub(1);
    }

    /// Whether nobody has started.
    pub fn is_ignored(&self) -> bool {
        self.left == 0 && !self.is_leaving
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = piece::list(program, self.pieces.iter())?;
        objects.extend(&self.asks);
        Ok(objects)
    }

    /// Puts all its colors.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const OWN: [(usize, u32); 7] = [
            (1, 0x35_BBF4),
            (2, 0x35_BC74),
            (3, 0x35_BCF4),
            (4, 0x35_BD74),
            (8, 0x35_BDF4),
            (32, 0x36_28B4),
            (96, 0x36_48F4),
        ];
        put_plain_colors(program, colors)?;
        for (to, from) in OWN {
            put_colors(program, colors, to, from, 1)?;
        }
        // The sea goes on and on.
        const WAVES: [(usize, u32); 2] = [(64, 0x36_35F4), (65, 0x36_37B4)];
        const LASTS: u8 = 4;
        for (to, from) in WAVES {
            put_colors(program, colors, to, from + 0x20 * u32::from(self.clock / LASTS), 1)?;
        }
        for color in colors {
            *color = *color & !BRIGHT | u16::from(self.light) << 12;
        }
        Ok(())
    }
}

/// What asks somebody to start.
pub fn starts(program: &Memory) -> Result<Vec<Object>, DataError> {
    const STARTS: u32 = 0x33;
    text(program, STARTS)
}

/// One of the texts of the machine (`0xB4D38`): where it is, its palette, and its letters.
pub(super) fn text(program: &Memory, number: u32) -> Result<Vec<Object>, DataError> {
    const LIST: u32 = 0x1_CDD2;
    const LETTERS: u16 = 0x6E00;
    text_of(program, LIST, number, (LETTERS, None))
}

/// Where the makers of the game are (`0xBB210`).
pub(super) fn address(program: &Memory) -> Result<Vec<Object>, DataError> {
    const LIST: u32 = 0x1_DEDA;
    const LETTERS: u16 = 0x6E80;
    const PALETTE: u16 = 0x1F;
    text_of(program, LIST, 0, (LETTERS, Some(PALETTE)))
}

/// The same from a list, with some letters, and always of a palette if there is one.
fn text_of(
    program: &Memory,
    list: u32,
    number: u32,
    (letters, own): (u16, Option<u16>),
) -> Result<Vec<Object>, DataError> {
    const PART: u16 = 0x2000;
    const LEFT: u16 = 0x40;
    const WIDTH: u16 = 8;
    let from = list + u32::from(word(program, list + 2 * number)?);
    let [column, row, palette] = [0, 1, 2].map(|at| byte(program, from + at).map(u16::from));
    let (mut x, y, attributes) = (WIDTH * column?, 2 * row?, palette?);
    let mut objects = Vec::new();
    for at in from + 3.. {
        match byte(program, at)? {
            0 => break,
            b' ' => {}
            letter => objects.push(Object {
                x: (LEFT + x) | OVER_ALL,
                y: y | PART,
                code: letters + u16::from(letter),
                attributes: own.unwrap_or(attributes),
            }),
        }
        x += WIDTH;
    }
    Ok(objects)
}
