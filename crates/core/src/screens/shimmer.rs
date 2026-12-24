//! Colors that change in the pictures of *Super Street Fighter II* (`0x98B84` there).

use super::{Colors, long, word};
use crate::{
    DataError,
    palette::{self, Rgb},
    rom::{Program, Table},
};

/// Which list of colors something has.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// Whole palettes for some places at the same time, by the number of the list.
    Lists(u8),
    /// One of the third layer that takes those of the next ones in turn.
    Turns,
    /// The sky of Dee Jay, once.
    Flash,
}

const LISTS: Table = Table::encrypted(0x9_8F4A);
/// An entry has the frames that it takes and where its colors are. Without frames, it says where the list goes on.
const LIST_ENTRY: u32 = 6;
const LAST: u16 = 0x8000;
/// The numbers of the palettes, until a negative one, the frames that each one takes and where it goes.
const TURNS: Table = Table::only_super(0x9_8D55);
const TURNS_FRAMES: u16 = 8;
const TURNS_PLACE: usize = 0x14;
/// Frames and numbers of the palettes of the sky, and where they go.
const FLASH: Table = Table::only_super(0x5_0C7C);
const FLASH_ENTRY: u32 = 4;
const FLASH_COLORS: Table = Table::only_super(0x5_0CBC);
const FLASH_PLACE: usize = 16;

pub(super) struct Shimmer {
    kind: Kind,
    at: u32,
    timer: u16,
    is_over: bool,
}

impl Shimmer {
    pub fn new(program: &Program, kind: Kind) -> Result<Self, DataError> {
        let (at, timer) = match kind {
            Kind::Lists(number) => {
                let table = program.at(LISTS);
                let at = program
                    .list(LISTS, 2 * u32::from(number))
                    .ok_or(DataError { address: table })?;
                (at, word(program, at)?)
            }
            Kind::Turns => (program.at(TURNS), 1),
            Kind::Flash => (program.at(FLASH), word(program, program.at(FLASH))?),
        };
        Ok(Self { kind, at, timer, is_over: false })
    }

    /// Advances a frame. Some have to wait until something else says it. `number` is that of the picture, for its
    /// usual colors.
    pub fn step(
        &mut self,
        program: &Program,
        colors: &mut Colors,
        number: u32,
        is_awake: bool,
    ) -> Result<(), DataError> {
        if self.is_over || self.kind == Kind::Flash && !is_awake {
            return Ok(());
        }
        self.timer = self.timer.wrapping_sub(1);
        if self.timer > 0 {
            return Ok(());
        }
        match self.kind {
            Kind::Lists(_) => {
                self.at += LIST_ENTRY;
                self.timer = word(program, self.at)?;
                if self.timer == 0 {
                    self.at = long(program, self.at + 2)?;
                    self.timer = word(program, self.at)?;
                }
                if self.timer >= LAST {
                    self.is_over = true;
                    return Ok(());
                }
                put_list(program, colors, long(program, self.at + 2)?)
            }
            Kind::Turns => {
                let byte = |address| program.u8(address).ok_or(DataError { address });
                if byte(self.at)? >= 0x80 {
                    self.at = program.at(TURNS);
                }
                let own = palette::stage_layer_one(program, number, 2, byte(self.at)?)?;
                put(colors, 3, TURNS_PLACE, own);
                (self.at, self.timer) = (self.at + 1, TURNS_FRAMES);
                Ok(())
            }
            Kind::Flash => {
                self.at += FLASH_ENTRY;
                self.timer = word(program, self.at)?;
                if self.timer >= LAST {
                    self.is_over = true;
                    return Ok(());
                }
                let address =
                    program.at(FLASH_COLORS) + 32 * u32::from(word(program, self.at + 2)?);
                put(colors, 3, FLASH_PLACE, palette::read(program, address)?);
                Ok(())
            }
        }
    }
}

/// Each palette has before the group and its place there.
fn put_list(program: &Program, colors: &mut Colors, mut at: u32) -> Result<(), DataError> {
    loop {
        let byte = |address| program.u8(address).ok_or(DataError { address });
        let group = byte(at)?;
        if group >= 0x80 {
            return Ok(());
        }
        let place = byte(at + 1)?.into();
        put(colors, group, place, palette::read(program, at + 2)?);
        at += 34;
    }
}

fn put(colors: &mut Colors, group: u8, place: usize, own: [Rgb; 16]) {
    let palettes = match group {
        0 => &mut colors.sprites[..],
        1 => &mut colors.front[..],
        2 => &mut colors.portraits[..],
        _ => &mut colors.back[..],
    };
    if let Some(palette) = palettes.get_mut(place) {
        *palette = own;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::palette::SPRITE_PALETTES;
    use alloc::{vec, vec::Vec};

    fn colors() -> Colors {
        let some = || vec![[[0; 3]; 16]; 32];
        let sprites = [[[0; 3]; 16]; SPRITE_PALETTES];
        Colors { sprites, portraits: some(), back: some(), front: some() }
    }

    fn put(data: &mut [u8], address: usize, words: &[u16]) {
        let bytes: Vec<_> = words.iter().flat_map(|word| word.to_be_bytes()).collect();
        data[address..][..bytes.len()].copy_from_slice(&bytes);
    }

    #[test]
    fn a_list_of_colors_goes_round() {
        let mut data = vec![0; 0xA_0000];
        put(&mut data, 0x9_8F4A, &[0x10]);
        // Two entries, of 3 and 2 frames, and back to the first one.
        put(&mut data, 0x9_8F5A, &[3, 1, 0, 2, 1, 0x40, 0, 0x9, 0x8F5A]);
        for (at, color) in [(0x1_0000, 0xF00F), (0x1_0040, 0xFF00)] {
            // The palette 5 of the sprites.
            put(&mut data, at, &[5, color]);
            data[at + 34] = 0xFF;
        }
        let program = Program::super_game(data);
        let mut shimmer = Shimmer::new(&program, Kind::Lists(0)).unwrap();
        let mut colors = colors();
        let mut blue = Vec::new();
        for _ in 0..10 {
            shimmer.step(&program, &mut colors, 0, false).unwrap();
            let [red, _, one] = colors.sprites[5][0];
            blue.push((red > 0, one > 0));
        }
        let (none, first, second) = ((false, false), (false, true), (true, false));
        let expected = [none, none, second, second, first, first, first, second, second, first];
        assert_eq!(blue, expected);
    }

    #[test]
    fn the_sky_flashes_once_when_it_is_told() {
        let mut data = vec![0; 0x6_0000];
        put(&mut data, 0x5_0C7C, &[2, 0, 2, 1, 0x8000]);
        put(&mut data, 0x5_0CBC + 32, &[0xFFFF]);
        let program = Program::super_game(data);
        let mut shimmer = Shimmer::new(&program, Kind::Flash).unwrap();
        let mut colors = colors();
        let mut step = |is_awake| {
            shimmer.step(&program, &mut colors, 0, is_awake).unwrap();
            (colors.back[FLASH_PLACE][0] != [0; 3], shimmer.is_over)
        };
        (0..9).for_each(|_| assert_eq!(step(false), (false, false)));
        assert_eq!(
            [step(true), step(true), step(true)],
            [(false, false), (true, false), (true, false)]
        );
        assert_eq!(step(true), (true, true));
        assert_eq!(step(true), (true, true));
    }
}
