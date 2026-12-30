//! The title (`0x6B98`).

use super::{Canvas, Colors, Moving, word};
use crate::{
    DataError, palette,
    rng::Rng,
    rom::{Program, Table},
    stage,
    video::{Tile, TileLayer},
};

/// Number of its palettes.
pub(super) const COLORS: u32 = 0x10;
/// The three sprites, and where they are: the large letters, the small ones and who made it.
pub(super) const LETTERS: (Table, (i16, i16)) = (Table(0x1_16D6), (0xC0, 0x98));
pub(super) const SUBTITLE: (Table, (i16, i16)) = (Table(0x2_1098), (0xC0, 0x50));
pub(super) const AUTHOR: (Table, (i16, i16)) = (Table(0x2_10FA), (0xC0, 0x20));
/// Which one of the texts asks to start.
const PUSH_START: u32 = 0xC;

/// Those of *Super Street Fighter II* (`0x9A56` there): its palettes and layers, its two sprites, and who made it.
const SUPER_COLORS: u32 = 0x14;
const SUPER_LETTERS: (Table, (i16, i16)) = (Table(0x1_16D6), (0xC0, 0xA0));
const SUPER_SUBTITLE: (Table, (i16, i16)) = (Table(0x2_1098), (0xC0, 0x52));
const SUPER_LINE: (Table, (i16, i16)) = (Table::only_super(0x4_82FA), (0xC0, 0x44));
const SUPER_AUTHOR: Table = Table::only_super(0x4_7E48);
const AUTHOR_LENGTH: usize = 22;
const AUTHOR_AT: (usize, usize) = (13, 27);
const AUTHOR_PALETTE: u16 = 2;
const SPACE: u16 = 0x20;
const SUPER_PUSH_START: u32 = 0x18;

/// The large word is a part of the third layer. There are two ways for it to burn: with several pictures, whose places in
/// that layer are these, and with several colors for the last one (`0x53644` there).
const FLAMES: [(i32, i32); 7] = [
    (0x400, 0x700),
    (0x400, 0x600),
    (0x400, 0x500),
    (0x400, 0x400),
    (0x600, 0x700),
    (0x600, 0x600),
    (0x600, 0x500),
];
const COVER_AT: (i32, i32) = (0x400, 0x700 - 0x400);
const FIRST_FLAME: usize = 3;
const FLAME: u16 = 6;
const COLORED_AT: (i32, i32) = (0x600, 0x400);
const FLAME_PALETTE: usize = 19;
const FLAME_COLORS: Table = Table::only_super(0x21_5000);
/// Which of those colors go one after another, and the frames of each one. The first ones are seen for this long.
const FLAME_STEPS: Table = Table::encrypted(0x5_3776);
const COLOR_STEPS: usize = 17;
const COLOR_STEP: u16 = 2;
const COLOR_WAIT: u16 = 60;

enum Fire {
    Pictures,
    Colors,
}

/// What *Super Street Fighter II* has besides the sprites.
struct Burning {
    fire: Fire,
    step: usize,
    left: u16,
    /// What burns, and what covers it but for the letters.
    word: TileLayer,
    cover: TileLayer,
    author: TileLayer,
}

impl Burning {
    fn new(program: &Program, rng: &Rng) -> Result<Self, DataError> {
        let author = program.at(SUPER_AUTHOR);
        let (left, top) = AUTHOR_AT;
        let author = TileLayer::new(8, (64, 32), 0, |column, row| {
            let is_there = row == top && (left..left + AUTHOR_LENGTH).contains(&column);
            let code = match column.checked_sub(left).filter(|_| is_there) {
                Some(letter) => word(program, author + 2 * letter as u32)?,
                None => SPACE,
            };
            Ok(Tile { code, attributes: AUTHOR_PALETTE })
        })?;
        let (fire, step, left) = if rng.clone().next() & 2 == 0 {
            (Fire::Pictures, FIRST_FLAME, FLAME)
        } else {
            (Fire::Colors, 0, COLOR_WAIT)
        };
        Ok(Self {
            fire,
            step,
            left,
            word: stage::whole(program, SUPER_COLORS, 2)?,
            cover: stage::whole(program, SUPER_COLORS, 1)?,
            author,
        })
    }

    fn step(&mut self, program: &Program, colors: &mut Colors) -> Result<(), DataError> {
        self.left -= 1;
        if self.left > 0 {
            return Ok(());
        }
        match self.fire {
            Fire::Pictures => {
                self.left = FLAME;
                self.step = (self.step + 1) % FLAMES.len();
            }
            Fire::Colors => {
                self.step = (self.step + 1) % COLOR_STEPS;
                self.left = if self.step == 0 { COLOR_WAIT } else { COLOR_STEP };
                let number = word(program, program.at(FLAME_STEPS) + 2 * self.step as u32)?;
                let address = program.at(FLAME_COLORS) + 32 * u32::from(number);
                colors.back[FLAME_PALETTE] = palette::read(program, address)?;
            }
        }
        Ok(())
    }

    fn at(&self) -> (i32, i32) {
        let (x, y) = match self.fire {
            Fire::Pictures => FLAMES[self.step],
            Fire::Colors => COLORED_AT,
        };
        (x, 0x700 - y)
    }
}

/// Waits for somebody to start.
pub(crate) struct Title {
    colors: Colors,
    sprites: [(Moving, (i16, i16)); 3],
    burning: Option<Burning>,
}

impl Title {
    /// The numbers only choose how it looks.
    pub fn new(program: &Program, rng: &Rng) -> Result<Self, DataError> {
        if program.is_super() {
            let one = |(table, at): (Table, _)| {
                Ok::<_, DataError>((Moving::new(program, program.at(table))?, at))
            };
            let (letters, at) = SUPER_LETTERS;
            let letters = (Moving::of(program, program.at(letters), 0)?, at);
            return Ok(Self {
                colors: Colors::new(program, SUPER_COLORS)?,
                sprites: [letters, one(SUPER_SUBTITLE)?, one(SUPER_LINE)?],
                burning: Some(Burning::new(program, rng)?),
            });
        }
        let sprites = [
            (Moving::of(program, program.at(LETTERS.0), 1)?, LETTERS.1),
            (Moving::new(program, program.at(SUBTITLE.0))?, SUBTITLE.1),
            (Moving::of(program, program.at(AUTHOR.0), 0)?, AUTHOR.1),
        ];
        Ok(Self { colors: Colors::new(program, COLORS)?, sprites, burning: None })
    }

    pub fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.burning.as_mut().map_or(Ok(()), |burning| burning.step(program, &mut self.colors))
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        if let Some(burning) = &self.burning {
            canvas.back = Some((&burning.word, burning.at()));
            canvas.middle = Some((&burning.cover, COVER_AT));
            canvas.front = Some((&burning.author, 0));
            canvas.board.small_text(program, SUPER_PUSH_START)?;
        } else {
            canvas.board.small_text(program, PUSH_START)?;
        }
        for (sprite, at) in &self.sprites {
            canvas.sprite(program, sprite, *at)?;
        }
        Ok(canvas)
    }
}
