//! Compares the pictures of *Street Fighter Alpha 3* that we draw with those of MAME, pixel by pixel, from what its hardware has.

use fightnow_core::{
    alpha::{
        AlphaSet,
        picture::{Picture, Seen},
    },
    video::{Object, SCREEN, Tile, TileLayer},
};

/// What `tools/mame/alpha_picture.lua` writes for each picture: its number, the registers, the memory from [`MEMORY_START`], the two lists
/// of objects, those that there were one and two pictures before and the pixels.
const FIRST: usize = 4;
const SECOND: usize = FIRST + 0x40;
const OBJECT_REGISTERS: usize = SECOND + 0x40;
const MEMORY: usize = OBJECT_REGISTERS + 0x10;
const LISTS: usize = MEMORY + 0x3_0000;
const LIST: usize = 0x2000;
const PIXELS: usize = LISTS + COUNT * LIST;
const COUNT: usize = 6;
const RECORD: usize = PIXELS + 4 * SCREEN.0 * SCREEN.1;
const MEMORY_START: usize = 0x90_0000;
/// Where the graphics of the layers start.
const GRAPHICS: usize = 0x80_0000;

struct Dump<'a>(&'a [u8]);

impl Dump<'_> {
    fn word(&self, at: usize) -> u16 {
        u16::from_be_bytes([self.0[at], self.0[at + 1]])
    }

    /// The word of the memory that is at an address that a register says, without its last two digits.
    fn of(&self, register: u16, at: usize) -> u16 {
        let start = (usize::from(register) << 8).saturating_sub(MEMORY_START);
        if start + at < LISTS - MEMORY { self.word(MEMORY + start + at) } else { 0 }
    }

    fn layer(&self, index: usize) -> TileLayer {
        let register = self.word(FIRST + 2 + 2 * index);
        let side = [8, 16, 32][index];
        // The pages of the hardware go row by row, and the tiles of each one column by column.
        let tile = |column: usize, row: usize| {
            let rows = 256 / side;
            let place = row % rows + column * rows + row / rows * rows * 64;
            let [code, attributes] = [0, 2].map(|word| self.of(register, 4 * place + word));
            Ok::<_, ()>(Tile { code, attributes })
        };
        TileLayer::new(side, (64, 64), 0, tile).expect("it cannot fail").with_graphics(GRAPHICS)
    }

    fn objects(&self, list: usize) -> Vec<Object> {
        const END: u16 = 0x8000;
        (LISTS + LIST * list..)
            .step_by(8)
            .take(LIST / 8)
            .map(|at| [0, 2, 4, 6].map(|word| self.word(at + word)))
            .take_while(|[_, y, _, attributes]| y & END == 0 && attributes >> 8 != 0xFF)
            .map(|[x, y, code, attributes]| Object { x, y, code, attributes })
            .collect()
    }

    /// How many pixels are not the same with one of the lists of objects, and the first one of them.
    fn compare(&self, set: &AlphaSet, list: usize) -> (usize, Option<[usize; 2]>) {
        /// Of the registers: whether each line of the second layer goes on its own.
        const HAS_LINES: u16 = 1;
        let maps = [0, 1, 2].map(|index| self.layer(index));
        let register = |index: usize| self.word(FIRST + 2 * index);
        let lines = (0..SCREEN.1).map(|line| {
            let at = register(16).wrapping_add(line as u16 + 16) & 0x3FF;
            self.of(register(4), 2 * usize::from(at)) as i16
        });
        let shifts = if register(17) & HAS_LINES != 0 { lines.collect() } else { Vec::new() };
        let seen = |index: usize, shifts| Seen {
            map: &maps[index],
            x: i32::from(register(6 + 2 * index)) + 64,
            y: i32::from(register(7 + 2 * index)) + 16,
            shifts,
            ends: None,
        };
        let colors: Vec<_> = (0..0x800).map(|color| self.of(register(5), 2 * color)).collect();
        let picture = Picture {
            layers: [seen(0, Vec::new()), seen(1, shifts), seen(2, Vec::new())],
            order: [self.word(SECOND + 0x26), self.word(OBJECT_REGISTERS + 4)],
            objects: &self.objects(list),
            colors: &colors,
            room: None,
            beside: None,
        };
        let drawn = picture.draw(&set.graphics);
        let pixels = self.0[PIXELS..].chunks_exact(4).map(|pixel| [pixel[2], pixel[1], pixel[0]]);
        let mut wrong =
            drawn.into_iter().zip(pixels).enumerate().filter(|(_, (own, seen))| own != seen);
        let first = wrong.next().map(|(at, _)| [at % SCREEN.0, at / SCREEN.0]);
        (wrong.count() + usize::from(first.is_some()), first)
    }
}

/// Draws every picture of a dump.
pub fn check(set: &AlphaSet, dump: &[u8]) -> Result<String, String> {
    if dump.is_empty() || !dump.len().is_multiple_of(RECORD) {
        return Err("not a dump made with tools/mame/alpha_picture.lua".into());
    }
    let mut wrong = Vec::new();
    for record in dump.chunks_exact(RECORD).map(Dump) {
        // One is seen while the game writes the other one, and the hardware takes it some pictures before.
        let nearest =
            (0..COUNT).map(|list| record.compare(set, list)).min_by_key(|(count, _)| *count);
        if let Some((count, Some([x, y]))) = nearest {
            let number = u32::from(record.word(0)) << 16 | u32::from(record.word(2));
            wrong.push(format!("picture {number}: {count} pixels, the first one in {x}, {y}"));
        }
    }
    let count = dump.len() / RECORD;
    if wrong.is_empty() {
        return Ok(format!("OK: {count} pictures"));
    }
    Err(format!("{} of {count} pictures:\n  {}", wrong.len(), wrong.join("\n  ")))
}
