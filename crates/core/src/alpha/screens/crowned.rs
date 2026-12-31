//! What comes after the last fight of a secret mode (`0xAD1F8`): who has won over some rays, who made the game, and the last
//! words.

use super::{
    BRIGHT, Contender,
    backdrop::{Backdrop, put_colors_of},
    body::Body,
    ending::Credits,
    piece::{self, BEHIND, COMMON, Piece, put_colors},
    title::address,
};
use crate::{
    DataError,
    alpha::{
        AlphaSet,
        character::byte,
        fight::{Cover, effects::Rays},
        picture::{Frame, Picture},
        scene::{self, PALETTES, Paint},
        sound::orders,
        stage::{Animation, Stage},
    },
    rom::Memory,
    smooth::Canvas,
    sound::second::Order,
    video::Object,
};
use alloc::{vec, vec::Vec};

/// Somebody who has won, and to where they look.
pub type Winner = (Contender, bool);

/// The screen.
#[derive(Clone)]
pub struct Crowned {
    phase: Phase,
    left: i16,
    /// How bright all of it is.
    light: u8,
    /// Which colors of what is behind the names it has.
    look: u8,
    /// Where the last fight was.
    stage: Stage,
    colors: Vec<u16>,
    rays: Rays,
    winners: Vec<(Body, Piece)>,
    words: Vec<Piece>,
    /// How many steps later than the rest the people and the words are seen.
    waits: u8,
    credits: Credits,
    backdrop: Backdrop,
    says: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// Who has won is seen.
    Wins,
    /// Nothing is seen, before something else is.
    Dark,
    Changes,
    Credits,
    Ends,
    Thanks,
    Fades,
    Over,
}

/// The words.
const WORDS: u32 = 0x9_622E;
const DARKNESS: i16 = 0x1E;
/// As bright as it can be.
const FULL: u8 = 0xF;

impl Crowned {
    /// For who has won the last fight of the mode of one against all, or those who have won together, with the colors that there
    /// were in it.
    pub fn new(
        program: &Memory,
        winners: &[Winner],
        stage: Stage,
        colors: Vec<u16>,
        look: u8,
    ) -> Result<Self, DataError> {
        /// One of them has other rays.
        const AKUMA: u8 = 2;
        const OPTIONS: [u8; 3] = [6, 4, 8];
        const POSES: u32 = Memory::encrypted(0x9_5B2E);
        const LASTS: i16 = 0x168;
        const FLOOR: i16 = 0x28;
        /// Which one, and where it is.
        const ALONE: [(u8, [i16; 2]); 2] = [(4, [0xC0, 0x80]), (5, [0x58, 0x50])];
        const TOGETHER: [(u8, [i16; 2]); 2] = [(4, [0xC0, 0x80]), (6, [0x48, 0x50])];
        let is_alone = winners.len() < 2;
        let style = winners.first().map_or(0, |one| one.0.character.style.colors() as usize);
        let way = winners.first().is_some_and(|one| one.1);
        let rays = if winners.iter().any(|(one, _)| one.character.index == AKUMA) {
            Rays::new(program, Rays::CROWNS, way, 4)?
        } else {
            Rays::new(program, 0, way, OPTIONS[style])?
        };
        let body = |(side, (one, _)): (usize, &Winner)| {
            let pose = byte(program, POSES + u32::from(one.character.index))?;
            let x = if is_alone { 0xC0 } else { [0x80, 0x100][side % 2] };
            let mut piece = Piece::new(Animation::default(), [x, FLOOR], 0);
            piece.row = BEHIND;
            piece.looks_right = !is_alone && side == 0;
            piece.paint = Paint::Further(PALETTES * side as u8);
            Ok((Body::new(program, one.character, pose)?, piece))
        };
        Ok(Self {
            phase: Phase::Wins,
            left: LASTS,
            light: FULL,
            look,
            stage,
            colors,
            says: vec![orders::STOP_MUSIC, rays.sound()],
            rays,
            winners: winners.iter().enumerate().map(body).collect::<Result<_, DataError>>()?,
            words: words(program, if is_alone { &ALONE } else { &TOGETHER })?,
            waits: 2,
            credits: Credits::upright(),
            backdrop: Backdrop::credits(program)?,
        })
    }

    /// Whether all of it has been seen.
    pub fn is_over(&self) -> bool {
        self.phase == Phase::Over
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        const CREDITS: i16 = 0xD5C;
        const THANKS: i16 = 0xB4;
        const FADES: i16 = 0x12C;
        const MUSIC: u16 = 0x2D;
        const LAST: [(u8, [i16; 2]); 2] = [(2, [0x20, 0xC0]), (3, [0x60, 0x80])];
        self.light = (self.light + 1).min(FULL);
        self.left -= 1;
        let is_there = self.waits <= 1;
        self.waits = self.waits.saturating_sub(1);
        if self.left >= 0 {
            match self.phase {
                Phase::Wins => {
                    self.rays.step(program)?;
                    if is_there {
                        for (body, _) in &mut self.winners {
                            body.step(program)?;
                        }
                    }
                }
                Phase::Credits => self.credits.step_upright(program)?,
                _ => {}
            }
            return Ok(());
        }
        (self.phase, self.left) = match self.phase {
            Phase::Wins => {
                self.says.extend([orders::STOP_MUSIC, orders::track(MUSIC)]);
                (Phase::Dark, DARKNESS)
            }
            Phase::Dark => (Phase::Changes, DARKNESS),
            Phase::Changes => {
                self.light = 1;
                (Phase::Credits, CREDITS)
            }
            Phase::Credits => (Phase::Ends, DARKNESS),
            Phase::Ends => {
                self.light = 1;
                self.backdrop = Backdrop::thanks(program)?;
                self.words = words(program, &LAST)?;
                self.waits = 3;
                (Phase::Thanks, THANKS)
            }
            Phase::Thanks => {
                self.says.push(orders::FADE_MUSIC);
                (Phase::Fades, FADES)
            }
            Phase::Fades | Phase::Over => (Phase::Over, 0),
        };
        Ok(())
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        match self.phase {
            Phase::Wins => {
                let mut objects = Vec::new();
                if let Some((animation, place)) = self.rays.picture() {
                    const PALETTE: u8 = 0x1E;
                    let paint = Paint::Only(PALETTE);
                    let piece = Piece { paint, ..Piece::new(animation, place, COMMON) };
                    objects = piece.list(program)?;
                }
                if self.waits > 0 {
                    return Ok(objects);
                }
                for (body, piece) in self.winners.iter().rev() {
                    objects.extend(body.list(program, piece, true)?);
                }
                objects.extend(piece::list(program, self.words.iter())?);
                Ok(objects)
            }
            Phase::Credits => self.credits.list_upright(program),
            Phase::Thanks | Phase::Fades => {
                let mut objects = address(program)?;
                if self.waits == 0 {
                    objects.extend(piece::list(program, self.words.iter())?);
                }
                Ok(objects)
            }
            _ => Ok(Vec::new()),
        }
    }

    /// Whether nothing is seen.
    fn is_dark(&self) -> bool {
        self.light < 2
            || matches!(self.phase, Phase::Dark | Phase::Changes | Phase::Ends | Phase::Over)
    }

    /// Draws all of it.
    pub(in crate::alpha) fn paint(
        &self,
        set: &AlphaSet,
        frame: Frame,
        canvas: &mut impl Canvas,
    ) -> Result<(), DataError> {
        const WORDS: (usize, u32) = (29, 0x33_BFF4);
        const NAME: (usize, u32) = (33, 0x34_0174);
        let program = &set.program;
        let mut colors = self.colors.clone();
        if self.is_dark() {
            colors.fill(0);
            let layers = self.backdrop.seen(0x100, false);
            Picture {
                layers,
                order: self.backdrop.order,
                objects: &[],
                colors: &colors,
                room: None,
                beside: None,
            }
            .paint(&set.graphics, frame, &[], canvas);
            return Ok(());
        }
        let list = self.list(program)?;
        let objects = scene::moved(list, frame.columns().unwrap_or(0));
        if self.phase == Phase::Wins {
            scene::paint_burst(
                program,
                &mut colors,
                self.rays.colors(program)?,
                self.stage.number,
            )?;
            let cover = Some(Cover::Burst(self.rays.number()));
            return scene::paint(
                set,
                (&self.stage, cover, None),
                [&objects, &[]],
                colors,
                frame,
                canvas,
            );
        }
        put_colors_of(program, &mut colors, self.look)?;
        for (to, from) in [WORDS, NAME] {
            put_colors(program, &mut colors, to, from, 1)?;
        }
        for color in &mut colors {
            *color = *color & !BRIGHT | u16::from(self.light) << 12;
        }
        let layers = self.backdrop.seen(0x100, false);
        Picture {
            layers,
            order: self.backdrop.order,
            objects: &objects,
            colors: &colors,
            room: None,
            beside: None,
        }
        .paint(&set.graphics, frame, &[], canvas);
        Ok(())
    }
}

fn words(program: &Memory, all: &[(u8, [i16; 2])]) -> Result<Vec<Piece>, DataError> {
    const PALETTE: u8 = 0x15;
    let word = |(number, place): &(u8, _)| {
        let animation = Animation::of(program, WORDS, *number)?;
        let paint = Paint::Only(PALETTE);
        Ok(Piece { paint, ..Piece::new(animation, *place, COMMON) })
    };
    all.iter().map(word).collect()
}
