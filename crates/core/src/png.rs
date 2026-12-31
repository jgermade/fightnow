//! Reader for pictures with a list of colors, in PNG. A mod brings its graphics in them, with up to 16 colors, and the
//! training rooms are others with more.

use crate::inflate::inflate;
use alloc::{vec, vec::Vec};

/// No side of a picture is longer.
const LONGEST_SIDE: u32 = 4096;
const SIGNATURE: &[u8] = b"\x89PNG\r\n\x1A\n";

/// A picture. Its points are places in its list of colors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    /// In pixels.
    pub width: usize,
    /// In pixels.
    pub height: usize,
    /// Row by row, from 0 to 15.
    pub pens: Vec<u8>,
    /// Its list of colors.
    pub colors: Vec<[u8; 3]>,
}

/// The number that a filter adds to a byte, from those at the left, above, and above that one.
fn guess(filter: u8, left: u8, up: u8, corner: u8) -> Option<u8> {
    Some(match filter {
        0 => 0,
        1 => left,
        2 => up,
        3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
        4 => {
            let [a, b, c] = [left, up, corner].map(i16::from);
            let far = |one: i16| (a + b - c - one).abs();
            if far(a) <= far(b) && far(a) <= far(c) {
                left
            } else if far(b) <= far(c) {
                up
            } else {
                corner
            }
        }
        _ => return None,
    })
}

impl Picture {
    /// Reads a PNG file.
    pub fn read(data: &[u8]) -> Result<Self, &'static str> {
        let picture = Self::read_any(data)?;
        if picture.pens.iter().any(|pen| *pen > 15) {
            return Err("the picture has more than 16 colors");
        }
        Ok(picture)
    }

    /// The same with up to 256 colors.
    pub(crate) fn read_any(data: &[u8]) -> Result<Self, &'static str> {
        const DAMAGED: &str = "the picture is damaged";
        let mut rest = data.strip_prefix(SIGNATURE).ok_or("it is not a PNG file")?;
        let (mut header, mut packed, mut list) = (None, Vec::new(), Vec::new());
        while let Some((length, after)) = rest.split_first_chunk() {
            let (kind, after) = after.split_first_chunk::<4>().ok_or(DAMAGED)?;
            let length = u32::from_be_bytes(*length) as usize;
            let contents = after.get(..length).ok_or(DAMAGED)?;
            match kind {
                b"IHDR" => header = contents.first_chunk::<13>(),
                b"PLTE" => list = contents.as_chunks().0.to_vec(),
                b"IDAT" => packed.extend(contents),
                b"IEND" => break,
                _ => {}
            }
            // After the contents there is a checksum.
            rest = after.get(length + 4..).ok_or(DAMAGED)?;
        }
        let [w0, w1, w2, w3, h0, h1, h2, h3, depth, colors, _, _, interlaced] =
            *header.ok_or(DAMAGED)?;
        let sides = [[w0, w1, w2, w3], [h0, h1, h2, h3]].map(u32::from_be_bytes);
        if colors != 3 {
            return Err("the picture has to be saved with a list of 16 colors (indexed)");
        }
        if interlaced != 0 {
            return Err("the picture cannot be interlaced");
        }
        if sides.iter().any(|side| !(1..=LONGEST_SIDE).contains(side)) {
            return Err("the picture is too large");
        }
        if !matches!(depth, 1 | 2 | 4 | 8) {
            return Err(DAMAGED);
        }
        let [width, height] = sides.map(|side| side as usize);
        let depth = usize::from(depth);
        let stride = (width * depth).div_ceil(8);
        // It is a zlib stream: two bytes before the data, and a checksum after it.
        let packed = packed.get(2..).ok_or(DAMAGED)?;
        let mut rows = inflate(packed, height * (stride + 1)).map_err(|_| DAMAGED)?;
        let mut above = vec![0; stride];
        let mut pens = Vec::with_capacity(width * height);
        for row in rows.chunks_exact_mut(stride + 1) {
            let (filter, row) = row.split_first_mut().ok_or(DAMAGED)?;
            for i in 0..stride {
                let (left, corner) = if i > 0 { (row[i - 1], above[i - 1]) } else { (0, 0) };
                let guess = guess(*filter, left, above[i], corner).ok_or(DAMAGED)?;
                row[i] = row[i].wrapping_add(guess);
            }
            above.copy_from_slice(row);
            pens.extend((0..width).map(|x| {
                let shift = 8 - depth - x * depth % 8;
                row[x * depth / 8] >> shift & (0xFF >> (8 - depth))
            }));
        }
        Ok(Self { width, height, pens, colors: list })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// A PNG without compression, from its rows with their filters.
    pub(crate) fn png(width: u32, depth: u8, colors: u8, rows: &[u8], height: u32) -> Vec<u8> {
        let mut header = [width, height].map(u32::to_be_bytes).concat();
        header.extend([depth, colors, 0, 0, 0]);
        let length = rows.len() as u16;
        let mut stream = vec![0x78, 1, 1];
        stream.extend(length.to_le_bytes());
        stream.extend((!length).to_le_bytes());
        stream.extend(rows);
        stream.extend([0; 4]);
        let mut file = SIGNATURE.to_vec();
        for (kind, contents) in [(b"IHDR", &header[..]), (b"IDAT", &stream), (b"IEND", &[])] {
            file.extend((contents.len() as u32).to_be_bytes());
            file.extend(kind);
            file.extend(contents);
            file.extend([0; 4]);
        }
        file
    }

    #[test]
    fn every_filter_is_undone() {
        // The same row, 10 20 15, with each filter in turn.
        let rows =
            [[0, 1, 2, 5], [1, 1, 1, 3], [2, 0, 0, 0], [3, 1, 1, 2], [4, 0, 0, 0], [0, 1, 2, 5]];
        let picture = Picture::read(&png(3, 8, 3, rows.as_flattened(), 6)).unwrap();
        assert_eq!((picture.width, picture.height), (3, 6));
        for row in picture.pens.chunks(3) {
            assert_eq!(row, [1, 2, 5]);
        }
    }

    #[test]
    fn reads_small_points() {
        let picture = |depth, rows: &[u8]| Picture::read(&png(3, depth, 3, rows, 1)).unwrap().pens;
        assert_eq!(picture(4, &[0, 0x1F, 0x20]), [1, 15, 2]);
        assert_eq!(picture(2, &[0, 0b01_11_10_00]), [1, 3, 2]);
        assert_eq!(picture(1, &[0, 0b1010_0000]), [1, 0, 1]);
    }

    #[test]
    fn says_what_is_wrong() {
        let error = |file: &[u8]| Picture::read(file).unwrap_err();
        assert_eq!(error(b"GIF89a"), "it is not a PNG file");
        assert!(error(&png(1, 8, 2, &[0, 1, 2, 3], 1)).contains("indexed"));
        assert!(error(&png(1, 8, 3, &[0, 16], 1)).contains("more than 16"));
        assert!(error(&png(1, 8, 3, &[9, 1], 1)).contains("damaged"));
        assert!(error(&png(1, 8, 3, &[0], 1)).contains("damaged"));
        assert!(error(&png(5000, 8, 3, &[0], 1)).contains("too large"));
        let file = png(1, 8, 3, &[0, 1], 1);
        for length in 0..file.len() - 12 {
            assert!(Picture::read(&file[..length]).is_err(), "{length}");
        }
    }
}
