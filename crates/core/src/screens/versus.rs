//! Who is going to fight (`0x8766`).

use super::{
    BACK_TOP, CORNER_PLACES, Canvas, Colors, Moving, PORTRAIT_CORNERS, Painted, SHADOW_PLACES,
    SUPER_PORTRAITS, Shown, entry,
};
use crate::{
    DataError,
    palette::decode_color,
    rom::{Program, Table},
    sound::orders,
    stage,
    video::TileLayer,
};

/// The portraits (`0x155A0`).
const FACES: [Table; 2] = [Table(0x1_55A0), Table::champion(0x1_DED6)];
/// In *Super Street Fighter II* those of each player have other palettes (`0x3687E` there).
pub(super) const SUPER_FACES: [Table; 2] =
    [Table::only_super(0x3_70BE), Table::only_super(0x3_70DE)];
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
/// What burns behind the letters there, which is a part of the third layer (`0x4D836`).
const FIRE: (Table, u32, (i16, i16)) = (Table::only_super(0x4_D8E8), 9, (0x290, 0x750));
/// Frames that it is seen.
const TIME: u8 = 180;
/// See [`crate::sound::orders`].
pub(super) const MUSIC: u16 = 0xF;
const SUPER_MUSIC: u16 = orders::OWN | 0x35;

pub(crate) struct Versus {
    colors: Colors,
    back: TileLayer,
    players: [Shown; 2],
    names: [(Moving, (i16, i16)); 2],
    left: u8,
    fire: Option<Painted>,
    music: u16,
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
        let mut colors = Colors::of_portraits(program)?;
        let is_super = program.is_super();
        if program.is_champion() {
            let (palette, pens, color) = CORNERS;
            pens.into_iter().for_each(|pen| colors.sprites[palette][pen] = decode_color(color));
            if is_super {
                colors.shade(color);
            }
        }
        for (player, shown) in players.into_iter().enumerate() {
            colors.dress(program, player, shown)?;
        }
        let layers = if is_super { SUPER_PORTRAITS } else { LAYERS };
        let mut back = stage::far(program, layers, 0)?;
        let fire = if is_super {
            let (table, number, at) = FIRE;
            let first = entry(program, program.at(table), number)?;
            Some(Painted::new(program, first, at, &mut back)?)
        } else {
            None
        };
        Ok(Self {
            colors,
            back,
            players,
            names: [name(0)?, name(1)?],
            left: TIME,
            fire,
            music: if is_super { SUPER_MUSIC } else { MUSIC },
        })
    }

    pub fn music(&self) -> u16 {
        self.music
    }

    /// Returns whether it is over.
    pub fn step(&mut self, program: &Program) -> Result<bool, DataError> {
        if let Some(fire) = &mut self.fire {
            fire.step(program, FIRE.2, &mut self.back)?;
        }
        self.left = self.left.saturating_sub(1);
        Ok(self.left == 0)
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        canvas.back = Some((&self.back, (BACK_LEFT, BACK_TOP)));
        for (player, shown) in self.players.into_iter().enumerate() {
            let character = shown.character.into();
            let at = SHADOWS_AT[player];
            let face = if program.is_super() {
                let place = CORNER_PLACES[player];
                canvas.corners(
                    program,
                    PORTRAIT_CORNERS,
                    place,
                    at,
                    shown.character,
                    player == 1,
                )?;
                entry(program, program.at(SUPER_FACES[player]), character)?
            } else {
                canvas.shadows(SHADOW_PLACES[player], at, SHADOWS_WIDTH, SHADOW_TILE);
                shown.portrait(program, FACES, character)?
            };
            canvas.portrait(program, face, FACES_AT[player], player == 0)?;
        }
        for (name, at) in &self.names {
            canvas.sprite(program, name, *at)?;
        }
        Ok(canvas)
    }
}
