//! What goes around a portrait: a line that comes down, what there is above and below, and bands that never stop.

use super::piece::{COMMON, ONE, PORTRAITS, Piece};
use crate::{
    DataError,
    alpha::{sprite::Sprite, stage::Animation},
    rom::Memory,
};

/// The list with what goes around.
const FRAMES: u32 = 0x2F_407C;
/// And the one with the bands and the names.
pub(super) const BANDS: u32 = 0x8_BD92;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Thing {
    pub kind: Kind,
    pub piece: Piece,
    /// Across, or upwards, in each step.
    pub speed: i32,
    /// It also goes to a side: how far in each step, and for how many.
    pub across: Option<(i32, u8)>,
    /// What is drawn, if it is made here.
    pub picture: Option<Sprite>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Who has won, slower and slower.
    Portrait,
    /// A line that comes down.
    Line,
    /// What is above and below. It stops there.
    Edge { stops: i16 },
    /// Bands that go up or down for ever. Each one starts again after a while, and some of them with another picture.
    Rising,
    Falling {
        /// Where it starts again.
        floor: i16,
        has_others: bool,
    },
}

impl Thing {
    pub fn new(kind: Kind, animation: Animation, place: [i16; 2], part: u16, speed: i32) -> Self {
        Self { kind, piece: Piece::new(animation, place, part), speed, across: None, picture: None }
    }

    /// One of the bands. They go up or down.
    pub fn band(
        program: &Memory,
        index: u8,
        kind: Kind,
        x: i16,
        speed: i32,
    ) -> Result<Self, DataError> {
        let animation = Animation::of(program, BANDS, index)?;
        let height = i16::from_be_bytes(animation.mark);
        let y = match kind {
            Kind::Falling { floor, .. } => floor + height,
            _ => -height,
        };
        Ok(Self::new(kind, animation, [x, y], PORTRAITS, speed))
    }

    pub fn line(program: &Memory) -> Result<Self, DataError> {
        const SPEED: i32 = 0x3_8000;
        Ok(Self::new(Kind::Line, Animation::of(program, FRAMES, 1)?, [0xC0, -0x28], COMMON, SPEED))
    }

    /// Those that are above and below.
    pub fn edges(program: &Memory) -> Result<[Self; 2], DataError> {
        const EDGES: [(i16, i16, i32); 2] = [(0xF0, 0x110, -3 * ONE), (0x20, 0, 3 * ONE)];
        let animation = Animation::of(program, FRAMES, 0)?;
        Ok(EDGES.map(|(stops, from, speed)| {
            Self::new(Kind::Edge { stops }, animation, [0xC0, from], COMMON, speed)
        }))
    }

    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        let piece = &mut self.piece;
        let height = i32::from(i16::from_be_bytes(piece.animation.mark)) * ONE;
        if let Some((far, left)) = &mut self.across {
            piece.x += *far;
            *left -= 1;
            if *left == 0 {
                self.across = None;
            }
        }
        match self.kind {
            Kind::Portrait => {
                const STOPS: i32 = 0xC0 * ONE;
                const SLOWER: i32 = 2;
                if self.speed != 0 {
                    self.speed -= SLOWER * self.speed.signum();
                    piece.x += self.speed * ONE;
                    if (piece.x - STOPS) ^ self.speed >= 0 {
                        self.speed = 0;
                        piece.x = STOPS;
                    }
                }
            }
            Kind::Line => {
                const STOPS: i32 = 0x30 * ONE;
                piece.looks_right = !piece.looks_right;
                piece.y += self.speed;
                if self.speed != 0 && piece.y >= STOPS {
                    piece.y = STOPS;
                    self.speed = 0;
                }
            }
            Kind::Edge { stops } => {
                const SEEN: core::ops::RangeInclusive<i32> = 0x20 * ONE..=0xF0 * ONE;
                piece.y += self.speed;
                if self.speed != 0 && SEEN.contains(&piece.y) {
                    piece.y = i32::from(stops) * ONE;
                    self.speed = 0;
                }
            }
            Kind::Rising => {
                piece.y += self.speed;
                if piece.y >= 0 {
                    piece.y -= height;
                    // Its next picture comes then.
                    piece.animation.left = 1;
                    piece.animation.step(program)?;
                }
            }
            Kind::Falling { floor, has_others } => {
                piece.y += self.speed;
                if piece.y <= i32::from(floor) * ONE {
                    piece.y += height;
                    if has_others {
                        piece.animation.left = 1;
                        piece.animation.step(program)?;
                    }
                }
            }
        }
        Ok(())
    }
}
