//! Who made *Champion Edition* (`0xFEA6` there), for who has not lost any round: each page has one of the characters,
//! who breaks something, and from there come the faces of some of them.

use super::{Colors, Moving, PORTRAITS, SIDE, TILES, entry, no_portraits, put_portrait, word};
use crate::{
    DataError,
    fight::Act,
    palette,
    rng::Rng,
    rom::{Program, Table},
    sound::orders::Asked,
    sprite::{Placement, Sprite},
    video::{Object, TileLayer},
};
use alloc::vec::Vec;

/// Who is in each page.
const PAGES: [u8; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 10, 11, 9, 8];

const PORTRAITS_TABLE: Table = Table(0x1_55A0);
const PORTRAIT_AT: (i16, i16) = (0x10, 0xE0);
/// Its shadow.
const SHADOW: Table = Table::champion(0x3_11C2);
const SHADOW_AT: (i16, i16) = (0x10, 0x90);
/// The names of the characters, by page, and where they are.
const NAMES: Table = Table::champion(0x2_B030);
const NAME_NUMBERS: Table = Table::champion(0x1_01B2);
const NAME_COLUMNS: Table = Table::champion(0x1_019A);
const NAME_HEIGHT: i16 = 0x6B;

/// The faces: how each page brings them, their palettes and where these go.
const FACES: Table = Table::champion(0x3_1366);
const FACES_KINDS: Table = Table::champion(0x3_122E);
const FACE_COLORS: Table = Table::champion(0x1E86);
const FACE_PALETTES: core::ops::Range<usize> = 24..29;
const FACES_AT: (i16, i16) = (0x110, 0x40);
/// Frames until they are seen, and those in which they come, 6 pixels in each one.
const FACES_START: u32 = 12;
const FACES_STEPS: u32 = 16;
const FACES_SPEED: i16 = 6;
/// When what is written comes, and the first of those texts.
const TEXT_START: u32 = FACES_START + FACES_STEPS + 1;
const FIRST_TEXT: u32 = 0x1A;
/// How long all of it stays, at least.
const READING: u32 = TEXT_START + 227;

pub(super) struct Cast {
    page: usize,
    act: Act,
    /// Frames since the names can come.
    open: u32,
    name: (Moving, (i16, i16)),
    shadow: Moving,
    pub portrait: TileLayer,
    frames: u32,
}

impl Cast {
    /// Opens a page, if there is one more.
    pub fn new(
        program: &Program,
        page: usize,
        colors: &mut Colors,
    ) -> Result<Option<Self>, DataError> {
        let Some(&character) = PAGES.get(page) else { return Ok(None) };
        if page == 0 {
            *colors = Colors::new(program, PORTRAITS)?;
        }
        let first = program.at(FACE_COLORS);
        for (index, address) in FACE_PALETTES.zip((first..).step_by(32)) {
            colors.sprites[index] = palette::read(program, address)?;
        }
        let act = Act::new(program, character)?;
        act.dress(program, &mut colors.sprites)?;
        let mut portrait = no_portraits(program);
        let face = entry(program, program.at(PORTRAITS_TABLE), character.into())?;
        put_portrait(program, &mut portrait, face, PORTRAIT_AT, true)?;
        let number = word(program, program.at(NAME_NUMBERS) + 2 * page as u32)?;
        let x = word(program, program.at(NAME_COLUMNS) + 2 * u32::from(number))?;
        let name = Moving::of(program, program.at(NAMES), number as u8)?;
        Ok(Some(Self {
            page,
            act,
            open: 0,
            name: (name, (x as i16, NAME_HEIGHT)),
            shadow: Moving::new(program, program.at(SHADOW))?,
            portrait,
            frames: 0,
        }))
    }

    pub fn page(&self) -> usize {
        self.page
    }

    /// The text of this page, when it has to be written.
    pub fn text(&self) -> Option<u32> {
        (self.open == TEXT_START).then_some(FIRST_TEXT + self.page as u32)
    }

    /// Advances a frame. Returns whether the page has ended.
    pub fn step(
        &mut self,
        program: &Program,
        clock: u8,
        rng: &mut Rng,
        sounds: &mut Vec<u16>,
    ) -> Result<bool, DataError> {
        if self.open >= READING && self.act.is_over() {
            return Ok(true);
        }
        self.frames += 1;
        self.open += u32::from(self.act.is_open());
        let mut asked = Asked::default();
        self.act.step(program, clock, rng, &mut asked)?;
        sounds.extend(asked.take().into_iter().map(|one| one.order));
        Ok(false)
    }

    pub fn list(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        // They are black in the first level of the light.
        if self.frames < 5 {
            return Ok(Vec::new());
        }
        let mut objects = Vec::new();
        let faces = self.faces(program)?;
        let is_there = self.open >= TEXT_START;
        if is_there {
            objects.extend(faces.iter().copied());
        }
        objects.extend(self.act.draw(program)?.into_iter().flat_map(|drawn| drawn.objects));
        objects.extend(self.shadow.draw(program, SHADOW_AT)?);
        objects.extend(self.name.0.draw(program, self.name.1)?);
        if !is_there {
            objects.extend(faces);
        }
        Ok(objects)
    }

    /// They rise from what has broken, opening, turning or both.
    fn faces(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        let Some(time) = self.open.checked_sub(FACES_START) else { return Ok(Vec::new()) };
        let time = time.min(FACES_STEPS) as i16;
        let left = FACES_STEPS as i16 - time;
        let address = program.at(FACES_KINDS) + self.page as u32;
        let (spread, angle) = match program.u8(address).ok_or(DataError { address })? {
            0 => (-left, 0),
            1 => (0, left),
            _ => (-left, left),
        };
        let faces = Moving::of(program, program.at(FACES), self.page as u8)?;
        let sprite = Sprite::read(program, faces.pose.sprite)?;
        let placement = Placement::screen((FACES_AT.0, FACES_AT.1 + FACES_SPEED * time), (0, 0));
        sprite.compose_turned(program, &placement, (angle as u8, spread))
    }
}

/// The part of the layer where the portrait is.
pub(super) const PORTRAIT_LINE: i32 = 0x300;
const _: () = assert!(PORTRAIT_LINE as usize + 256 <= SIDE * TILES);
