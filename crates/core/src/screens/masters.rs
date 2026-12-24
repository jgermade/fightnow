//! The end of the bosses in *Champion Edition* (`0x9E8C` there): the four of them over a crowd, and a text that rises
//! between.

use super::{Moving, ending::patch, entry, word};
use crate::{
    DataError,
    palette::{self, Rgb},
    rom::{Program, Table},
    sprite::{Part, Placement, Sprite},
    video::{Object, ObjectLayer, SCREEN_ORIGIN, Tile, TileLayer},
};
use alloc::vec::Vec;
use core::convert::Infallible;

/// The palettes that everything has, and what is heard.
pub(super) const PALETTES: u32 = 0x13;
pub(super) const MUSIC: u16 = 0x8C;
/// The first boss.
pub(super) const FIRST: u8 = 8;

/// The faces, which depend on who has won: 3 bytes for each small tile, by columns.
const FACES: Table = Table::champion(0xB69E);
const FACES_SIZE: (usize, usize) = (48, 32);

/// The crowd: the palettes of its columns, its pictures and the frames of each one (`0x2DE46` there).
const CROWD_PALETTES: Table = Table::champion(0x2_DEAA);
const CROWD: Table = Table::champion(0x2_DEDE);
const CROWD_PICTURES: u32 = 4;
const CROWD_WAIT: u32 = 15;
/// Frames since it is there until the first one that is seen.
const CROWD_START: u32 = 3;
/// Its tiles: the first row, and how many there are. It is made of three equal parts.
const CROWD_TOP: i16 = 0x48;
const CROWD_SIZE: (usize, usize) = (24, 4);
const CROWD_PART: usize = 8;

/// The lines of each text, for the versions that are not Japanese (`0x2E95A` there).
const TEXTS: Table = Table::champion(0x2_EA4C);
const LETTER_CODES: u16 = 0x8080;
const LETTER_WIDTH: i16 = 12;
const LETTER_HEIGHT: i16 = 16;
/// Where each line starts, when the next one comes and when it goes away, in quarters of a pixel.
const LINE_X: i16 = 0xC0;
const LINE_START: u32 = 4 * 0x30;
const LINE_NEXT: u32 = 4 * 0x54;
const LINE_END: u32 = 4 * 0xE0;
/// The palettes of the text, and of a line that goes away.
pub(super) const TEXT_COLORS: usize = 13;
pub(super) const FADING_COLORS: usize = 14;
/// Frames that a line takes to go away.
const FADE: u16 = 15;
/// Frames since the last line comes.
const WAIT: u32 = 300;

struct Line {
    look: Moving,
    /// In quarters of a pixel.
    height: u32,
    /// Its light, once it goes away.
    light: Option<u16>,
    /// The next one has come.
    is_followed: bool,
}

pub(super) struct Masters {
    character: u8,
    faces: TileLayer,
    crowd: TileLayer,
    face_colors: Vec<[Rgb; 16]>,
    frames: u32,
    lines: Vec<Line>,
    /// The number of the next line, if there are more.
    next: Option<u8>,
    /// It comes in the next frame.
    comes: bool,
    /// Frames since the last one came.
    after: u32,
    /// The palettes of the text.
    letters: [Rgb; 16],
    fading: [Rgb; 16],
}

impl Masters {
    pub fn new(program: &Program, character: u8) -> Result<Self, DataError> {
        let which = character.saturating_sub(FIRST).into();
        let first = entry(program, program.at(FACES), which)?;
        let faces = TileLayer::new(8, FACES_SIZE, 0, |column, row| {
            let at = first + 3 * (column * FACES_SIZE.1 + row) as u32;
            let [high, low, attributes]: [u8; 3] =
                program.bytes(at).ok_or(DataError { address: at })?;
            let code = u16::from_be_bytes([high, low]);
            Ok(Tile { code, attributes: attributes.into() })
        })?;
        let empty = |_, _| Ok::<_, Infallible>(Tile { code: 0x2800, attributes: 0 });
        let crowd = match TileLayer::new(16, (32, 128), 0, empty) {
            Ok(layer) => layer,
            Err(never) => match never {},
        };
        let letters = palette::screen(program, PALETTES)?[TEXT_COLORS];
        let mut masters = Self {
            character,
            faces,
            crowd,
            face_colors: palette::stage_layer(program, PALETTES, 0)?,
            frames: 0,
            lines: Vec::new(),
            next: Some(0),
            comes: true,
            after: 0,
            letters,
            fading: letters,
        };
        masters.move_crowd(program)?;
        Ok(masters)
    }

    /// Everything has been said, and some time has passed.
    pub fn is_over(&self) -> bool {
        self.after >= WAIT
    }

    pub fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.frames += 1;
        self.move_crowd(program)?;
        self.after += u32::from(self.next.is_none());
        let comes = core::mem::take(&mut self.comes);
        self.lines.retain(|line| line.light != Some(0));
        for line in &mut self.lines {
            if line.height >= LINE_NEXT && !line.is_followed {
                line.is_followed = true;
                self.comes = true;
            }
            if let Some(light) = &mut line.light {
                *light -= 1;
            } else if line.height >= LINE_END {
                line.light = Some(FADE);
            }
            line.height += 1;
        }
        if let Some(light) = self.lines.iter().find_map(|line| line.light) {
            let raw = palette::common_sprite_palette(program, TEXT_COLORS as u8)?;
            // The colors are seen a frame before the letters.
            let light = light.saturating_sub(1);
            self.fading = raw.map(|color| palette::decode_color(color & 0xFFF | light << 12));
        }
        if let Some(number) = self.next.filter(|_| comes) {
            let list = entry(program, program.at(TEXTS), (self.character - FIRST).into())?;
            let mut look = Moving::of(program, list, number)?;
            // It has no more than its flags and its text.
            (look.pose.flip, look.pose.flip_offset) = (0, 0);
            // The last one has a mark.
            self.next = (look.pose.flags & 0xFF == 0).then_some(number + 1);
            self.lines.push(Line { look, height: LINE_START, light: None, is_followed: false });
        }
        Ok(())
    }

    fn move_crowd(&mut self, program: &Program) -> Result<(), DataError> {
        let picture = (self.frames + CROWD_START) / CROWD_WAIT % CROWD_PICTURES;
        let (columns, rows) = CROWD_SIZE;
        for part in 0..columns / CROWD_PART {
            let at = ((part * CROWD_PART * 16) as i16, CROWD_TOP);
            patch(program, &mut self.crowd, program.at(CROWD) + 8 * picture, at)?;
        }
        let top = (0x7FF - CROWD_TOP as usize) / 16;
        for column in 0..columns {
            let attributes = word(program, program.at(CROWD_PALETTES) + 2 * column as u32)?;
            for row in top..top + rows {
                if let Some(tile) = self.crowd.tile_mut(column, row) {
                    tile.attributes = attributes;
                }
            }
        }
        Ok(())
    }

    pub fn list(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for line in &self.lines {
            let placement = Placement {
                palette: line.light.map(|_| FADING_COLORS as u16),
                ..Placement::screen((LINE_X, (line.height / 4) as i16), (0, 0))
            };
            let sprite = sentence(program, line.look.pose.sprite)?;
            objects.extend(sprite.compose(&line.look.pose, &placement));
        }
        Ok(objects)
    }

    /// A pixel, with the palettes of the crowd. The text is behind it, and before the faces.
    pub fn pixel(
        &self,
        graphics: &[u8],
        sprites: &ObjectLayer,
        crowd: &[[Rgb; 16]],
        (x, y): (i32, i32),
    ) -> Option<Rgb> {
        let color = |colors: &[[Rgb; 16]], (palette, pen): (u8, u8)| {
            colors[usize::from(palette)][usize::from(pen)]
        };
        let line = y + SCREEN_ORIGIN.1 as i32;
        if let Some(pixel) = self.crowd.get(graphics, x, 0x700 + line) {
            return Some(color(crowd, pixel));
        }
        let at = (x as usize + SCREEN_ORIGIN.0, y as usize + SCREEN_ORIGIN.1);
        if let Some((palette, pen)) = sprites.get(at.0, at.1) {
            let colors =
                if usize::from(palette) == FADING_COLORS { &self.fading } else { &self.letters };
            return Some(colors[usize::from(pen)]);
        }
        self.faces.get(graphics, x, line).map(|pixel| color(&self.face_colors, pixel))
    }
}

/// A line, which is stored as a sprite with letters instead of tiles, until a zero (`0x97C0C` there).
fn sentence(program: &Program, address: u32) -> Result<Sprite, DataError> {
    let mut parts = Vec::new();
    for at in address + 10.. {
        let letter = program.u8(at).ok_or(DataError { address: at })?;
        if letter == 0 {
            break;
        }
        // This one goes a little lower than the rest.
        let height = LETTER_HEIGHT + i16::from(letter == b'o');
        let offset = (LETTER_WIDTH * parts.len() as i16, height);
        parts.push(Part {
            offset,
            code: LETTER_CODES + u16::from(letter),
            attributes: 0,
            block: 0,
        });
    }
    let offset = (word(program, address + 6)? as i16, word(program, address + 8)? as i16);
    let count = parts.len() as u16;
    Ok(Sprite { offset, attributes: word(program, address + 2)?, parts, count, is_super: false })
}
