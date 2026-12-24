//! Who made *Champion Edition* (`0xB110` there): their names go up in front of four fights in which the computer
//! plays with both. Only who lost some round sees them.

use super::{
    ending::{LOGO_COLUMNS, SIGN_CODES, SIGN_STAGE, signs_of},
    word,
};
use crate::{
    DataError,
    fight::{BLANKA, CHUN_LI, Character, DHALSIM, Fight, GUILE, HONDA, KEN, RYU, ZANGIEF},
    palette::{self, Rgb, SPRITE_PALETTES},
    rom::{Program, Table},
    stage::{self, Stage},
    video::{SCREEN_ORIGIN, Tile, TileLayer},
};
use alloc::vec::Vec;

/// What is heard.
pub(super) const MUSIC: u16 = 0x8D;

/// Who fights, and in which stage (`0xB222` there).
const FIGHTS: [([Character; 2], u32); 4] = [
    ([BLANKA, CHUN_LI], stage::CHUN_LI),
    ([DHALSIM, HONDA], stage::DHALSIM),
    ([ZANGIEF, GUILE], stage::ZANGIEF),
    ([RYU, KEN], stage::KEN),
];
/// Steps of each fight.
const STEPS: u32 = 0x438;
/// Frames until the first step, which only shows them, and then until the next one. The rest have one step each.
const START: u32 = 3;
const PAUSE: u32 = 2;
/// Frames from the last step until another fight is there. The first one takes less.
const LEAVE: u32 = 45;
/// The same after the last one.
const LAST_LEAVE: u32 = 47;
/// The light goes before what it shows.
const AHEAD: u32 = 2;
/// The highest level of the light, which is not that of the rest of the game, and the frames that each one lasts when it comes and when it goes away.
const FULL_LIGHT: u32 = 12;
const COME_STEP: u32 = 4;
const LEAVE_STEP: u32 = 3;

/// The names. Each line ends with `/`, and in it `*` changes the palette with the next byte, `$` makes the
/// letters large and `;` is the name of who presents it.
const NAMES: Table = Table::champion(0x1_0378);
const LOGO: Table = Table::champion(0x1_082E);
/// Where they are written, below the screen, and how many columns can have something.
const LEFT: usize = 14;
const WIDTH: usize = 19;
const ROWS: usize = 64;
const LINE: u32 = 8;
/// Frames that they stop before each fight, and those in which they go up a pixel.
const NAMES_WAIT: u32 = 2;
const RISE: u32 = 3;
/// Height of the first line when nothing has moved.
const BOTTOM: i32 = 0x100;
const EMPTY: u16 = 0x20;
/// The codes of the large letters, which have two tiles.
const LARGE: u16 = 0xC00;

pub(super) struct Staff {
    fight: usize,
    /// Frames of the fight, and those since its last step.
    time: u32,
    steps: u32,
    after: u32,
    /// Frames of the names, and pixels that they have gone up.
    frames: u32,
    height: u32,
    /// The next line, if they go on, and its palette.
    line: Option<u32>,
    palette: u16,
    signs: TileLayer,
    colors: Vec<[Rgb; 16]>,
}

impl Staff {
    pub fn new(program: &Program) -> Result<Self, DataError> {
        Ok(Self {
            fight: 0,
            time: 0,
            steps: 0,
            after: 0,
            frames: 0,
            height: 0,
            line: Some(program.at(NAMES)),
            palette: 0,
            signs: signs_of(ROWS),
            colors: palette::stage_layer(program, SIGN_STAGE, 0)?,
        })
    }

    /// The last fight has just ended.
    pub fn is_leaving(&self) -> bool {
        self.is_last() && self.after == 1
    }

    fn is_last(&self) -> bool {
        self.fight + 1 == FIGHTS.len()
    }

    pub fn light(&self) -> Option<u32> {
        self.time.checked_sub(START)?;
        let gone = (self.steps + self.after + AHEAD).saturating_sub(STEPS);
        (self.time / COME_STEP).min(FULL_LIGHT).checked_sub(gone.div_ceil(LEAVE_STEP))
    }

    /// Advances a frame, with the last colors before. Returns whether they have ended.
    pub fn step(
        &mut self,
        program: &Program,
        fight: &mut Fight,
        stage: &mut Stage,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
        last: &[[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<bool, DataError> {
        self.time += 1;
        // They wait while the next fight is made ready, and stop with the last one.
        let is_ready = self.fight > 0 || self.time > START;
        let end = if self.is_last() { 1 } else { LEAVE - NAMES_WAIT };
        if is_ready && self.after < end {
            self.rise(program)?;
        }
        if self.steps == STEPS {
            self.after += 1;
            if self.is_last() || self.after < LEAVE - u32::from(self.fight == 0) {
                return Ok(self.is_last() && self.after >= LAST_LEAVE);
            }
            (self.fight, self.time, self.steps, self.after) = (self.fight + 1, 0, 0, 0);
            return Ok(false);
        }
        if self.time < START || (START + 1..START + PAUSE).contains(&self.time) {
            return Ok(false);
        }
        if self.steps == 0 {
            let (characters, number) = FIGHTS[self.fight];
            let Some(rank) = fight.rank() else { return Ok(true) };
            *fight = Fight::show(characters, number, rank, fight);
            *stage = Stage::still(program, number)?;
            // Those of the stage stay as before.
            colors.clone_from(last);
            fight.dress(program, colors)?;
        }
        self.steps += 1;
        fight.advance(program, [0; 2], colors)?;
        Ok(false)
    }

    /// The names go up (`0x101CE` there).
    fn rise(&mut self, program: &Program) -> Result<(), DataError> {
        self.frames += 1;
        if self.line.is_none() || !self.frames.is_multiple_of(RISE) {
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
        for column in LEFT..LEFT + WIDTH {
            self.put(column, row + ROWS / 2, EMPTY);
        }
        let mut column = LEFT;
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
                b'$' => is_large = true,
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
        if let Some(tile) = self.signs.tile_mut(column, row % ROWS) {
            *tile = Tile { code: SIGN_CODES + code, attributes: self.palette };
        }
    }

    /// What the names have in a pixel of the screen.
    pub fn pixel(&self, graphics: &[u8], x: usize, y: usize) -> Option<Rgb> {
        let line = (y + SCREEN_ORIGIN.1) as i32 - BOTTOM + self.height as i32;
        let (palette, pen) =
            self.signs.get(graphics, x as i32, line.rem_euclid(8 * ROWS as i32))?;
        Some(self.colors[usize::from(palette)][usize::from(pen)])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    fn staff(names: &[u8]) -> (Program, Staff) {
        let mut data = vec![0; 0x12_0000];
        data[0x1_0378..][..names.len()].copy_from_slice(names);
        for (place, half) in data[0x1_082E..][..4 * LOGO_COLUMNS].chunks_exact_mut(2).enumerate() {
            half.copy_from_slice(&(0x500 + place as u16).to_be_bytes());
        }
        let program = Program::champion(data);
        let staff = Staff::new(&program).unwrap();
        (program, staff)
    }

    fn row(staff: &mut Staff, row: usize) -> Vec<(u16, u16)> {
        let tiles = (LEFT..LEFT + 3).map(|column| *staff.signs.tile_mut(column, row).unwrap());
        tiles.map(|tile| (tile.code - SIGN_CODES, tile.attributes)).collect()
    }

    #[test]
    fn a_line_of_names_comes_every_eight_pixels() {
        let (program, mut staff) = staff(b"*\x05AB/$1/;@");
        for _ in 0..RISE * LINE - 1 {
            staff.rise(&program).unwrap();
        }
        assert_eq!((staff.height, row(&mut staff, 2)[0]), (LINE - 1, (EMPTY, 0)));
        staff.rise(&program).unwrap();
        assert_eq!(row(&mut staff, 2), [(0x41, 5), (0x42, 5), (EMPTY, 0)]);
        for _ in 0..RISE * LINE {
            staff.rise(&program).unwrap();
        }
        // The large letters have two tiles.
        assert_eq!(row(&mut staff, 3)[0], (LARGE + 0x61, 5));
        assert_eq!(row(&mut staff, 4)[0], (LARGE + 0x71, 5));
        for _ in 0..RISE * LINE {
            staff.rise(&program).unwrap();
        }
        assert_eq!(row(&mut staff, 4)[1], (0x502, 5));
        assert_eq!(row(&mut staff, 5)[1], (0x503, 5));
        // After the last one nothing moves.
        for _ in 0..10 * RISE * LINE {
            staff.rise(&program).unwrap();
        }
        assert_eq!((staff.line, staff.height), (None, 4 * LINE));
    }

    #[test]
    fn the_light_goes_before_the_fight_ends() {
        let (_, mut staff) = staff(b"@");
        assert_eq!(staff.light(), None);
        staff.time = START;
        assert_eq!(staff.light(), Some(0));
        (staff.time, staff.steps) = (500, STEPS - AHEAD);
        assert_eq!(staff.light(), Some(FULL_LIGHT));
        staff.steps += 1;
        assert_eq!(staff.light(), Some(FULL_LIGHT - 1));
        (staff.steps, staff.after) = (STEPS, 40);
        assert_eq!(staff.light(), None);
    }
}
