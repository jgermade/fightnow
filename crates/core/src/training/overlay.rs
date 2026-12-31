//! What is drawn over the picture: the boxes, and the numbers with letters of our own.

/// What a box is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// It can be hit there.
    Weak,
    /// The same, with more damage.
    Weaker,
    /// It hits.
    Attack,
    /// It pushes the other one.
    Push,
}

impl Kind {
    fn color(self) -> [u8; 3] {
        match self {
            Self::Weak => [0x40, 0x90, 0xFF],
            Self::Weaker => [0xFF, 0xD0, 0x30],
            Self::Attack => [0xFF, 0x30, 0x30],
            Self::Push => [0xD0, 0xD0, 0xD0],
        }
    }
}

/// A box in the picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Mark {
    pub kind: Kind,
    /// The first and the last column, and the first and the last row. They can be out of the picture.
    pub columns: [i32; 2],
    pub rows: [i32; 2],
}

impl Mark {
    /// From its middle and half of its size.
    pub fn around(kind: Kind, [x, y]: [i32; 2], [width, height]: [i32; 2]) -> Self {
        Self { kind, columns: [x - width, x + width], rows: [y - height, y + height] }
    }
}

/// Where the first line of the text starts, under the bars, and how far the next letter and the next line are.
const START: [i32; 2] = [8, 60];
const LETTER: [i32; 2] = [6, 9];
const INK: [u8; 3] = [0xFF, 0xF0, 0xC0];
const SHADE: [u8; 3] = [0x10, 0x10, 0x18];
/// How much of a box is seen inside of it, and at its edge, of 8.
const INSIDE: u16 = 2;
const EDGE: u16 = 7;

/// The letters that the texts have, by rows of 5 points.
const FONT: [(char, [u8; 7]); 31] = [
    ('0', [0x0E, 0x11, 0x13, 0x15, 0x19, 0x11, 0x0E]),
    ('1', [4, 0x0C, 4, 4, 4, 4, 0x0E]),
    ('2', [0x0E, 0x11, 1, 6, 8, 0x10, 0x1F]),
    ('3', [0x0E, 0x11, 1, 6, 1, 0x11, 0x0E]),
    ('4', [2, 6, 0x0A, 0x12, 0x1F, 2, 2]),
    ('5', [0x1F, 0x10, 0x1E, 1, 1, 0x11, 0x0E]),
    ('6', [6, 8, 0x10, 0x1E, 0x11, 0x11, 0x0E]),
    ('7', [0x1F, 1, 2, 4, 8, 8, 8]),
    ('8', [0x0E, 0x11, 0x11, 0x0E, 0x11, 0x11, 0x0E]),
    ('9', [0x0E, 0x11, 0x11, 0x0F, 1, 2, 0x0C]),
    ('A', [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('B', [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E]),
    ('C', [0x0E, 0x11, 0x10, 0x10, 0x10, 0x11, 0x0E]),
    ('D', [0x1E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x1E]),
    ('E', [0x1F, 0x10, 0x10, 0x1E, 0x10, 0x10, 0x1F]),
    ('G', [0x0E, 0x11, 0x10, 0x17, 0x11, 0x11, 0x0E]),
    ('H', [0x11, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11]),
    ('I', [0x0E, 4, 4, 4, 4, 4, 0x0E]),
    ('L', [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F]),
    ('M', [0x11, 0x1B, 0x15, 0x15, 0x11, 0x11, 0x11]),
    ('N', [0x11, 0x19, 0x15, 0x13, 0x11, 0x11, 0x11]),
    ('O', [0x0E, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('P', [0x1E, 0x11, 0x11, 0x1E, 0x10, 0x10, 0x10]),
    ('R', [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11]),
    ('S', [0x0F, 0x10, 0x10, 0x0E, 1, 1, 0x1E]),
    ('T', [0x1F, 4, 4, 4, 4, 4, 4]),
    ('U', [0x11, 0x11, 0x11, 0x11, 0x11, 0x11, 0x0E]),
    ('V', [0x11, 0x11, 0x11, 0x11, 0x11, 0x0A, 4]),
    ('Y', [0x11, 0x11, 0x0A, 4, 4, 4, 4]),
    ('+', [0, 4, 4, 0x1F, 4, 4, 0]),
    ('-', [0, 0, 0, 0x1F, 0, 0, 0]),
];

/// A picture to draw over.
pub(super) struct Paper<'a> {
    /// RGBA.
    picture: &'a mut [u8],
    /// Points of the game in each row, and how many points of the picture each one takes to each side.
    columns: usize,
    scale: usize,
}

impl<'a> Paper<'a> {
    pub fn new(picture: &'a mut [u8], columns: usize, scale: usize) -> Self {
        Self { picture, columns, scale }
    }

    fn rows(&self) -> usize {
        self.picture.len() / (4 * self.columns * self.scale * self.scale)
    }

    /// Paints a point of the game, `much` of 8.
    fn put(&mut self, [x, y]: [i32; 2], color: [u8; 3], much: u16) {
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return };
        if x >= self.columns || y >= self.rows() {
            return;
        }
        let width = self.columns * self.scale;
        for row in y * self.scale..(y + 1) * self.scale {
            let first = 4 * (row * width + x * self.scale);
            for dot in self.picture[first..][..4 * self.scale].chunks_exact_mut(4) {
                for (channel, new) in dot.iter_mut().zip(color) {
                    let mixed = u16::from(*channel) * (8 - much) + u16::from(new) * much;
                    *channel = (mixed / 8) as u8;
                }
            }
        }
    }

    pub fn mark(&mut self, mark: &Mark) {
        let Mark { columns: [left, right], rows: [top, bottom], .. } = *mark;
        let (last_column, last_row) = (self.columns as i32 - 1, self.rows() as i32 - 1);
        for y in top.max(0)..=bottom.min(last_row) {
            for x in left.max(0)..=right.min(last_column) {
                let is_edge = [left, right].contains(&x) || [top, bottom].contains(&y);
                self.put([x, y], mark.kind.color(), if is_edge { EDGE } else { INSIDE });
            }
        }
    }

    /// Something dark behind the text, which has so many lines and letters in the longest one.
    pub fn shade(&mut self, lines: usize, letters: usize) {
        const MARGIN: i32 = 3;
        let right = START[0] + LETTER[0] * letters as i32 + MARGIN - 1;
        let bottom = START[1] + LETTER[1] * lines as i32 + MARGIN - 2;
        for y in START[1] - MARGIN..bottom {
            for x in START[0] - MARGIN..right {
                self.put([x, y], SHADE, 5);
            }
        }
    }

    /// Writes a line of the text.
    pub fn write(&mut self, text: &str, line: usize) {
        for (shift, color) in [(1, SHADE), (0, INK)] {
            for (place, letter) in text.chars().enumerate() {
                let Some((_, rows)) = FONT.iter().find(|(one, _)| *one == letter) else { continue };
                let x = START[0] + LETTER[0] * place as i32 + shift;
                let y = START[1] + LETTER[1] * line as i32 + shift;
                for (row, bits) in (0..).zip(rows) {
                    for column in (0..5).filter(|column| bits >> (4 - column) & 1 != 0) {
                        self.put([x + column, y + row], color, 8);
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    #[test]
    fn a_box_goes_over_the_picture_and_not_out_of_it() {
        // 8 columns and 4 rows, twice as large.
        let mut picture = vec![0; 16 * 8 * 4];
        let mark = Mark::around(Kind::Attack, [7, 1], [2, 1]);
        Paper::new(&mut picture, 8, 2).mark(&mark);
        let red = |x: usize, y: usize| picture[4 * (16 * y + x)];
        assert_eq!([red(9, 0), red(10, 0), red(15, 5), red(10, 6)], [0, 223, 223, 0]);
        // The inside.
        assert_eq!(red(12, 2), 63);
    }

    #[test]
    fn every_letter_is_there() {
        let texts = "PLAYER STARTUP ACTIVE RECOVERY ADVANTAGE DAMAGE COMBO HITS RECORDING PLAYING";
        for letter in texts.chars().chain("0123456789+-".chars()).filter(|one| *one != ' ') {
            assert!(FONT.iter().any(|(one, _)| *one == letter), "{letter}");
        }
        let mut picture = vec![0; 384 * 224 * 4];
        Paper::new(&mut picture, 384, 1).write("1", 0);
        let ink = picture.chunks(4).filter(|dot| dot[0] == INK[0]).count();
        assert_eq!(ink, 10);
    }
}
