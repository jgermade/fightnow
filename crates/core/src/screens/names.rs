//! The names of who made *Champion Edition* and *Super Street Fighter II*, which go up the screen (`0x101CE` in the
//! first one and `0x13F66` in the second one).

use super::{
    ending::{LOGO_COLUMNS, SIGN_CODES, filled},
    word,
};
use crate::{
    DataError,
    palette::Rgb,
    rom::{Program, Table},
    video::{SCREEN_ORIGIN, Tile, TileLayer},
};

/// The names. Each line ends with `/`, and in it `*` changes the palette with the next byte, `$` makes the
/// letters large and `;` is the name of who presents it. The last one has `@`.
const NAMES: Table = Table::champion(0x1_0378);
const SUPER_NAMES: Table = Table::only_super(0x1_4130);
const LOGO: Table = Table::champion(0x1_082E);
/// The name of the game and that of who presents it, which are pictures.
const SUPER_TITLE: Table = Table::only_super(0x1_4732);
const SUPER_LOGO: Table = Table::only_super(0x1_46D2);
const TITLE_LETTERS: usize = 22;
/// Where the logo is in its line, and its columns, of three tiles.
const SUPER_LOGO_COLUMN: usize = 4;
const SUPER_LOGO_COLUMNS: usize = 16;

/// Where they are written, below the screen, and how many columns can have something.
const LEFT: usize = 14;
const SUPER_LEFT: usize = 13;
const WIDTH: usize = 22;
const ROWS: usize = 64;
const LINE: u32 = 8;
/// Height of the first line when nothing has moved.
const BOTTOM: i32 = 0x100;
/// They have already gone up a little when they start in *Super Street Fighter II*.
const HIGHER: u32 = 2;
const EMPTY: u16 = 0x20;
/// The codes of the large letters, which have two tiles.
const LARGE: u16 = 0xC00;

pub(super) struct Names {
    is_super: bool,
    /// Frames in which they go up a pixel, those that have gone by, and the pixels.
    slowness: u32,
    frames: u32,
    height: u32,
    /// The next line, if they go on, and its palette.
    line: Option<u32>,
    palette: u16,
    signs: TileLayer,
}

impl Names {
    pub fn new(program: &Program, slowness: u32) -> Self {
        let is_super = program.is_super();
        Self {
            is_super,
            slowness,
            frames: 0,
            height: if is_super { HIGHER } else { 0 },
            line: Some(program.at(if is_super { SUPER_NAMES } else { NAMES })),
            palette: 0,
            signs: filled(ROWS, if is_super { EMPTY } else { SIGN_CODES + EMPTY }),
        }
    }

    pub fn is_over(&self) -> bool {
        self.line.is_none()
    }

    /// They go up.
    pub fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.frames += 1;
        if self.line.is_none() || !self.frames.is_multiple_of(self.slowness) {
            return Ok(());
        }
        self.height += 1;
        if self.height.is_multiple_of(LINE) {
            self.write((self.height / LINE) as usize, program)?;
        }
        Ok(())
    }

    /// Writes the next line under the last one. What was in its place is not seen since long ago.
    fn write(&mut self, number: usize, program: &Program) -> Result<(), DataError> {
        let byte = |address| program.u8(address).ok_or(DataError { address });
        let Some(mut at) = self.line else { return Ok(()) };
        let row = number + 1;
        let left = if self.is_super { SUPER_LEFT } else { LEFT };
        for column in left..left + WIDTH {
            self.put(column, row + ROWS / 2, EMPTY);
        }
        let mut column = left;
        let mut is_large = false;
        loop {
            let letter = byte(at)?;
            at += 1;
            match letter {
                b'/' => break,
                b'@' => {
                    self.line = None;
                    return Ok(());
                }
                b'*' => {
                    self.palette = byte(at)?.into();
                    at += 1;
                }
                b'$' if self.is_super => {
                    for place in 0..TITLE_LETTERS {
                        let code = word(program, program.at(SUPER_TITLE) + 2 * place as u32)?;
                        self.put(left + place, row, code);
                        self.put(left + place, row + 1, code + 0x10);
                    }
                    break;
                }
                b'$' => is_large = true,
                b';' if self.is_super => {
                    let column = column + SUPER_LOGO_COLUMN;
                    for place in 0..3 * SUPER_LOGO_COLUMNS {
                        let code = word(program, program.at(SUPER_LOGO) + 2 * place as u32)?;
                        self.put(column + place / 3, row + place % 3, code);
                    }
                    break;
                }
                b';' => {
                    for place in 0..LOGO_COLUMNS {
                        for half in 0..2 {
                            let address = program.at(LOGO) + 4 * place as u32 + 2 * half as u32;
                            self.put(column + place, row + half, word(program, address)?);
                        }
                    }
                    break;
                }
                _ if is_large => {
                    let letter = u16::from(letter);
                    let code = LARGE + (letter & 0xF0) * 2 + (letter & 0xF);
                    self.put(column, row, code);
                    self.put(column, row + 1, code + 0x10);
                    column += 1;
                }
                _ => {
                    self.put(column, row, letter.into());
                    column += 1;
                }
            }
        }
        self.line = Some(at);
        Ok(())
    }

    fn put(&mut self, column: usize, row: usize, code: u16) {
        let first = if self.is_super { 0 } else { SIGN_CODES };
        if let Some(tile) = self.signs.tile_mut(column, row % ROWS) {
            *tile = Tile { code: first + code, attributes: self.palette };
        }
    }

    /// What they have in a pixel of the screen.
    pub fn pixel(&self, graphics: &[u8], colors: &[[Rgb; 16]], x: usize, y: usize) -> Option<Rgb> {
        let line = (y + SCREEN_ORIGIN.1) as i32 - BOTTOM + self.height as i32;
        let (palette, pen) =
            self.signs.get(graphics, x as i32, line.rem_euclid(8 * ROWS as i32))?;
        Some(colors[usize::from(palette)][usize::from(pen)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    const RISE: u32 = 3;

    fn names(names: &[u8]) -> (Program, Names) {
        let mut data = vec![0; 0x12_0000];
        data[0x1_0378..][..names.len()].copy_from_slice(names);
        for (place, half) in data[0x1_082E..][..4 * LOGO_COLUMNS].chunks_exact_mut(2).enumerate() {
            half.copy_from_slice(&(0x500 + place as u16).to_be_bytes());
        }
        let program = Program::champion(data);
        let names = Names::new(&program, RISE);
        (program, names)
    }

    fn row(names: &mut Names, row: usize) -> Vec<(u16, u16)> {
        let tiles = (LEFT..LEFT + 3).map(|column| *names.signs.tile_mut(column, row).unwrap());
        tiles.map(|tile| (tile.code - SIGN_CODES, tile.attributes)).collect()
    }

    #[test]
    fn a_line_of_names_comes_every_eight_pixels() {
        let (program, mut names) = names(b"*\x05AB/$1/;@");
        for _ in 0..RISE * LINE - 1 {
            names.step(&program).unwrap();
        }
        assert_eq!((names.height, row(&mut names, 2)[0]), (LINE - 1, (EMPTY, 0)));
        names.step(&program).unwrap();
        assert_eq!(row(&mut names, 2), [(0x41, 5), (0x42, 5), (EMPTY, 0)]);
        for _ in 0..RISE * LINE {
            names.step(&program).unwrap();
        }
        // The large letters have two tiles.
        assert_eq!(row(&mut names, 3)[0], (LARGE + 0x61, 5));
        assert_eq!(row(&mut names, 4)[0], (LARGE + 0x71, 5));
        for _ in 0..RISE * LINE {
            names.step(&program).unwrap();
        }
        assert_eq!(row(&mut names, 4)[1], (0x502, 5));
        assert_eq!(row(&mut names, 5)[1], (0x503, 5));
        // After the last one nothing moves.
        for _ in 0..10 * RISE * LINE {
            names.step(&program).unwrap();
        }
        assert_eq!((names.line, names.height), (None, 4 * LINE));
    }
}
