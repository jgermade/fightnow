//! Decompressor for raw DEFLATE streams (RFC 1951), as found inside zip files.

use alloc::vec::Vec;
use core::fmt;

/// Why a stream could not be decompressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InflateError {
    /// The input ended before the final block did.
    UnexpectedEnd,
    /// The stream breaks the format rules.
    Invalid(&'static str),
    /// The output does not have the announced length.
    WrongLength,
}

impl fmt::Display for InflateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnexpectedEnd => write!(f, "compressed data is truncated"),
            Self::Invalid(what) => write!(f, "compressed data is invalid: {what}"),
            Self::WrongLength => write!(f, "decompressed data does not have the announced size"),
        }
    }
}

impl core::error::Error for InflateError {}

const MAX_BITS: usize = 15;
const LENGTH_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LENGTH_EXTRA: [u8; 29] =
    [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DISTANCE_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const CODE_LENGTH_ORDER: [usize; 19] =
    [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

struct Bits<'a> {
    data: &'a [u8],
    next: usize,
    buffer: u32,
    count: u32,
}

impl Bits<'_> {
    fn take(&mut self, n: u32) -> Result<u32, InflateError> {
        while self.count < n {
            let byte = *self.data.get(self.next).ok_or(InflateError::UnexpectedEnd)?;
            self.next += 1;
            self.buffer |= u32::from(byte) << self.count;
            self.count += 8;
        }
        let value = self.buffer & ((1 << n) - 1);
        self.buffer >>= n;
        self.count -= n;
        Ok(value)
    }

    /// Drops the rest of the current byte.
    fn align(&mut self) {
        self.buffer = 0;
        self.count = 0;
    }
}

/// A canonical Huffman code: how many symbols have each length, and the symbols in order.
struct Huffman {
    counts: [u16; MAX_BITS + 1],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Result<Self, InflateError> {
        let mut counts = [0u16; MAX_BITS + 1];
        for &length in lengths {
            counts[usize::from(length)] += 1;
        }
        counts[0] = 0;
        let mut free = 1i32;
        for &count in &counts[1..] {
            free = 2 * free - i32::from(count);
            if free < 0 {
                return Err(InflateError::Invalid("oversubscribed Huffman code"));
            }
        }
        let mut symbols = Vec::with_capacity(lengths.len());
        for bits in 1..=MAX_BITS {
            let with_length = lengths.iter().enumerate().filter(|(_, l)| usize::from(**l) == bits);
            symbols.extend(with_length.map(|(symbol, _)| symbol as u16));
        }
        Ok(Self { counts, symbols })
    }

    fn decode(&self, bits: &mut Bits) -> Result<usize, InflateError> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for &count in &self.counts[1..] {
            let count = i32::from(count);
            code |= bits.take(1)? as i32;
            if code - first < count {
                return Ok(usize::from(self.symbols[(index + code - first) as usize]));
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err(InflateError::Invalid("unknown Huffman code"))
    }
}

fn fixed_codes() -> Result<(Huffman, Huffman), InflateError> {
    let mut lengths = [8u8; 288];
    lengths[144..256].fill(9);
    lengths[256..280].fill(7);
    Ok((Huffman::new(&lengths)?, Huffman::new(&[5; 30])?))
}

fn dynamic_codes(bits: &mut Bits) -> Result<(Huffman, Huffman), InflateError> {
    let literals = bits.take(5)? as usize + 257;
    let distances = bits.take(5)? as usize + 1;
    let code_lengths = bits.take(4)? as usize + 4;
    let mut lengths = [0u8; 19];
    for &position in &CODE_LENGTH_ORDER[..code_lengths] {
        lengths[position] = bits.take(3)? as u8;
    }
    let code = Huffman::new(&lengths)?;

    let total = literals + distances;
    let mut lengths = Vec::with_capacity(total);
    while lengths.len() < total {
        let symbol = code.decode(bits)?;
        let (value, repeat) = match symbol {
            0..=15 => (symbol as u8, 1),
            16 => {
                let last =
                    lengths.last().ok_or(InflateError::Invalid("repeat without a length"))?;
                (*last, 3 + bits.take(2)?)
            }
            17 => (0, 3 + bits.take(3)?),
            _ => (0, 11 + bits.take(7)?),
        };
        lengths.extend((0..repeat).map(|_| value));
    }
    if lengths.len() != total || literals > 286 {
        return Err(InflateError::Invalid("bad code lengths"));
    }
    Ok((Huffman::new(&lengths[..literals])?, Huffman::new(&lengths[literals..])?))
}

/// Decompresses `data`, which must produce exactly `size` bytes.
///
/// Decompression stops as soon as the output exceeds `size`, so a hostile file cannot
/// exhaust the memory.
pub fn inflate(data: &[u8], size: usize) -> Result<Vec<u8>, InflateError> {
    let mut bits = Bits { data, next: 0, buffer: 0, count: 0 };
    let mut out = Vec::new();
    loop {
        let last = bits.take(1)? == 1;
        let kind = bits.take(2)?;
        if kind == 0 {
            bits.align();
            let length = bits.take(16)?;
            if bits.take(16)? != length ^ 0xFFFF {
                return Err(InflateError::Invalid("bad stored block length"));
            }
            let end = bits.next + length as usize;
            let block = data.get(bits.next..end).ok_or(InflateError::UnexpectedEnd)?;
            if out.len() + block.len() > size {
                return Err(InflateError::WrongLength);
            }
            out.extend_from_slice(block);
            bits.next = end;
        } else {
            let (literals, distances) = match kind {
                1 => fixed_codes()?,
                2 => dynamic_codes(&mut bits)?,
                _ => return Err(InflateError::Invalid("unknown block type")),
            };
            inflate_block(&mut bits, &literals, &distances, &mut out, size)?;
        }
        if last {
            break;
        }
    }
    if out.len() == size { Ok(out) } else { Err(InflateError::WrongLength) }
}

fn inflate_block(
    bits: &mut Bits,
    literals: &Huffman,
    distances: &Huffman,
    out: &mut Vec<u8>,
    size: usize,
) -> Result<(), InflateError> {
    loop {
        let symbol = literals.decode(bits)?;
        match symbol {
            0..=255 => {
                if out.len() == size {
                    return Err(InflateError::WrongLength);
                }
                out.push(symbol as u8);
            }
            256 => return Ok(()),
            257..=285 => {
                let i = symbol - 257;
                let length =
                    usize::from(LENGTH_BASE[i]) + bits.take(LENGTH_EXTRA[i].into())? as usize;
                let i = distances.decode(bits)?;
                let base = *DISTANCE_BASE.get(i).ok_or(InflateError::Invalid("bad distance"))?;
                let extra = (i as u32 / 2).saturating_sub(1);
                let distance = usize::from(base) + bits.take(extra)? as usize;
                let start = out
                    .len()
                    .checked_sub(distance)
                    .ok_or(InflateError::Invalid("distance before the start"))?;
                if out.len() + length > size {
                    return Err(InflateError::WrongLength);
                }
                // The source may overlap the bytes being written.
                for position in start..start + length {
                    out.push(out[position]);
                }
            }
            _ => return Err(InflateError::Invalid("bad length symbol")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // Streams below were produced with zlib from the text given in each test.

    #[test]
    fn stored_block() {
        assert_eq!(inflate(&[1, 3, 0, 0xFC, 0xFF, b'a', b'b', b'c'], 3).unwrap(), b"abc");
    }

    #[test]
    fn fixed_codes_with_an_overlapping_match() {
        // "a" * 20
        assert_eq!(inflate(&FIXED, 20).unwrap(), [b'a'; 20]);
    }

    #[test]
    fn dynamic_codes_block() {
        // i * i % 251 % 16 for i in 0..2000
        let expected: Vec<u8> = (0..2000u32).map(|i| (i * i % 251 % 16) as u8).collect();
        assert_eq!(inflate(&DYNAMIC, 2000).unwrap(), expected);
    }

    #[test]
    fn rejects_bad_streams() {
        assert_eq!(inflate(&[], 0), Err(InflateError::UnexpectedEnd));
        assert_eq!(inflate(&FIXED[..2], 20), Err(InflateError::UnexpectedEnd));
        assert_eq!(inflate(&FIXED, 19), Err(InflateError::WrongLength));
        assert_eq!(inflate(&FIXED, 21), Err(InflateError::WrongLength));
        assert_eq!(inflate(&[7], 0), Err(InflateError::Invalid("unknown block type")));
        assert!(inflate(&[1, 3, 0, 0, 0, 1, 2, 3], 3).is_err());
        for end in 0..DYNAMIC.len() {
            assert!(inflate(&DYNAMIC[..end], 2000).is_err());
        }
    }

    #[rustfmt::skip]
    const FIXED: [u8; 5] = [
        75, 76, 196, 4, 0,
    ];

    #[rustfmt::skip]
    const DYNAMIC: [u8; 157] = [
        237, 207, 75, 110, 5, 32, 8, 5, 80, 144, 159, 32, 200, 254, 119, 91, 94, 211,
        65, 211, 37, 52, 142, 140, 225, 94, 194, 1, 100, 7, 103, 132, 159, 87, 212, 175,
        92, 63, 113, 46, 245, 38, 96, 217, 229, 171, 250, 182, 37, 97, 122, 93, 60, 11,
        78, 101, 73, 104, 119, 2, 250, 13, 34, 225, 40, 163, 156, 57, 41, 164, 136, 105,
        178, 11, 77, 63, 214, 244, 144, 108, 67, 40, 179, 202, 161, 114, 179, 201, 29, 193,
        110, 252, 253, 255, 204, 3, 182, 125, 242, 185, 130, 97, 246, 58, 167, 154, 72, 130,
        78, 46, 147, 172, 130, 103, 111, 92, 71, 200, 110, 13, 153, 83, 14, 172, 131, 119,
        230, 211, 179, 57, 181, 150, 215, 150, 233, 239, 166, 59, 148, 111, 146, 202, 31, 42,
        60, 250, 163, 63, 250, 163, 63, 250, 163, 255, 23, 250, 23,
    ];
}
