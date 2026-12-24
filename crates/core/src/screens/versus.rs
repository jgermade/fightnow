//! Who is going to fight (`0x8766`).

use super::{Canvas, Colors, Moving, PORTRAITS, SHADOW_PLACES, Shown};
use crate::{
    DataError,
    palette::decode_color,
    rom::{Program, Table},
    stage,
    video::TileLayer,
};

/// The portraits (`0x155A0`).
const FACES: [Table; 2] = [Table(0x1_55A0), Table::champion(0x1_DED6)];
/// Where the portraits are, and their shadows.
const FACES_AT: [(i16, i16); 2] = [(0x10, 0xC0), (0xF0, 0xC0)];
const SHADOWS_AT: [(u16, u16); 2] = [(0x10, 0x70), (0xF0, 0x70)];
const SHADOWS_WIDTH: u16 = 0x70;
const SHADOW_TILE: u16 = 0x7FD5;
/// The names, and how much they move from their place, by character and player (`0x1FFE4`). They are those
/// of the versions that are not Japanese.
const NAMES: Table = Table(0x2_0092);
const NAME_SHIFTS: Table = Table(0x2_005A);
const NAMES_AT: (i16, i16) = (0xC0, 0x48);
/// The layers, and the column of the third one.
const LAYERS: u32 = 0x11;
const BACK_LEFT: i32 = 0x200;
/// In *Champion Edition* the corners of the portraits have the color of what is behind: palette, pens and color
/// (`0x8AB0` there).
const CORNERS: (usize, [usize; 2], u16) = (31, [6, 7], 0xF00A);
/// Frames that it is seen.
const TIME: u8 = 180;
/// See [`crate::sound::orders`].
pub(super) const MUSIC: u16 = 0xF;

pub(crate) struct Versus {
    colors: Colors,
    back: TileLayer,
    players: [Shown; 2],
    names: [(Moving, (i16, i16)); 2],
    left: u8,
}

impl Versus {
    pub fn new(program: &Program, players: [Shown; 2]) -> Result<Self, DataError> {
        let name = |player: usize| {
            let character = players[player].character;
            let shift = program.at(NAME_SHIFTS) + 2 * u32::from(character) + player as u32;
            let shift = program.u8(shift).ok_or(DataError { address: shift })? as i8;
            let at = (NAMES_AT.0 + i16::from(shift), NAMES_AT.1);
            Ok((Moving::of(program, program.at(NAMES), character)?, at))
        };
        let mut colors = Colors::new(program, PORTRAITS)?;
        if program.is_champion() {
            let (palette, pens, color) = CORNERS;
            pens.into_iter().for_each(|pen| colors.sprites[palette][pen] = decode_color(color));
        }
        Ok(Self {
            colors,
            back: stage::far(program, LAYERS, 0)?,
            players,
            names: [name(0)?, name(1)?],
            left: TIME,
        })
    }

    pub fn music(&self) -> u16 {
        MUSIC
    }

    /// Returns whether it is over.
    pub fn step(&mut self) -> bool {
        self.left = self.left.saturating_sub(1);
        self.left == 0
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.back = Some((&self.back, BACK_LEFT));
        for (player, shown) in self.players.into_iter().enumerate() {
            let face = shown.portrait(program, FACES, shown.character.into())?;
            canvas.portrait(program, face, FACES_AT[player], player == 0)?;
            canvas.shadows(SHADOW_PLACES[player], SHADOWS_AT[player], SHADOWS_WIDTH, SHADOW_TILE);
        }
        for (name, at) in &self.names {
            canvas.sprite(program, name, *at)?;
        }
        Ok(canvas)
    }
}
