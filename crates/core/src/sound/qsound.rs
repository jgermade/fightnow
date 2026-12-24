//! The QSound chip of the second board: sixteen voices that play recordings, each one with its volume, its
//! place from left to right and its part of an echo.
//!
//! The chip is a processor with a program of its own, and here is what that program does. It keeps each voice
//! apart in two sums: one goes out as it is, and the other through a filter for each ear, which makes a sound
//! seem to come from farther than the speakers. The numbers of both things are inside the chip and not in the
//! ROM sets. [`Tables::new`] calculates others that sound alike, and [`Tables::read`] takes the original ones
//! from a copy of the memory of the chip.

use alloc::{boxed::Box, vec, vec::Vec};
use core::array;

/// Clocks of the second board, 8 MHz, in 1/10 of clock, for a sample.
pub const SAMPLE_CLOCKS: u32 = 3328;

const VOICES: usize = 16;
/// Places from left to right, and the first number of them.
const PLACES: usize = 33;
const FIRST_PLACE: u16 = 0x110;
const TAPS: usize = 95;
/// Samples that what does not go through the filters waits for what does.
const DRY_DELAYS: [usize; 2] = [46, 48];
const LONGEST_ECHO: usize = 1024;
/// Number that means that the echo has no length.
const ECHO_START: u16 = 0x554;

/// How loud the filters leave each frequency, in Hz: near the ears high sounds get lost. Between two of them
/// it goes in a straight line.
const HEARING: [(i32, f64); 9] = [
    (0, 0.8),
    (800, 0.8),
    (1000, 0.93),
    (1250, 0.8),
    (1600, 0.5),
    (4000, 0.4),
    (5000, 0.3),
    (6000, 0.16),
    (12_100, 0.16),
];
/// Samples that each filter takes, and those around them where it has something.
const WET_DELAYS: [i32; 2] = [51, 50];
const WET_REACH: i32 = 43;

/// How much of what is at a place goes through the filter of the left ear: nothing at the left, and all at the right.
const FAR: [(i32, f64); 4] = [(0, 0.0), (16, 0.63), (31, 0.84), (32, 1.0)];

/// The value at a place of a line with corners.
fn along(line: &[(i32, f64)], at: i32) -> f64 {
    let next = line.iter().position(|(place, _)| *place > at).unwrap_or(line.len() - 1);
    let ((from, first), (to, last)) = (line[next - 1], line[next]);
    first + (last - first) * f64::from(at - from) / f64::from(to - from)
}

/// The cosine of a part of a turn.
fn cosine(part: i32, whole: i32) -> f64 {
    let part = part.rem_euclid(whole);
    let angle = f64::from(part.min(whole - part)) / f64::from(whole) * core::f64::consts::TAU;
    // Its series, up to half a turn.
    let (mut sum, mut term) = (0.0, 1.0);
    for i in 1..14 {
        sum += term;
        term *= -angle * angle / f64::from((2 * i - 1) * 2 * i);
    }
    sum
}

fn fixed(value: f64) -> i16 {
    (value * 16384.0) as i16
}

/// How much of each voice goes to each ear, by its place, and the filters. All in 1/16384.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tables {
    dry: [[i16; PLACES]; 2],
    wet: [[i16; PLACES]; 2],
    filters: [[i16; TAPS]; 2],
}

impl Default for Tables {
    fn default() -> Self {
        Self::new()
    }
}

impl Tables {
    /// Size of the memory of the chip.
    pub const SIZE: u32 = 0x6000;
    /// Its CRC-32.
    pub const CRC: u32 = 0xD6CF_5EF5;

    /// Some that sound like those of the chip.
    pub fn new() -> Self {
        // What is at the other side gets one decibel lower at each place.
        let mut loud = 1.0;
        let mut dry: [i16; PLACES] = array::from_fn(|i| {
            loud *= if i > PLACES / 2 { 0.88 } else { 1.0 };
            fixed(loud)
        });
        dry[PLACES - 1] = 0;
        let wet: [i16; PLACES] = array::from_fn(|i| fixed(along(&FAR, i as i32)));
        let filters = WET_DELAYS.map(|delay| {
            array::from_fn(|i| {
                let (length, at) = (TAPS as i32, TAPS as i32 - 1 - i as i32 - delay);
                if at.abs() > WET_REACH {
                    return 0;
                }
                let part = |wave: i32| {
                    let loud = along(&HEARING, wave * 24_038 / length);
                    loud * cosine(wave * at, length) * if wave == 0 { 1.0 } else { 2.0 }
                };
                fixed((0..=length / 2).map(part).sum::<f64>() / f64::from(length))
            })
        });
        let both = |table: [i16; PLACES]| [table, array::from_fn(|i| table[PLACES - 1 - i])];
        Self { dry: both(dry), wet: both(wet), filters }
    }

    /// Those of a copy of the memory of the chip, if it is one.
    pub fn read(memory: &[u8]) -> Option<Self> {
        if (memory.len() as u32, crate::checksum::crc32(memory)) != (Self::SIZE, Self::CRC) {
            return None;
        }
        let word = |at: usize| i16::from_le_bytes([memory[2 * at], memory[2 * at + 1]]);
        let place = |table: usize| array::from_fn(|i| -word(0x110 + 98 * table + i));
        Some(Self {
            dry: [place(0), place(2)],
            wet: [place(1), place(3)],
            filters: [0xDB2, 0xE11].map(|table| array::from_fn(|i| word(table + i))),
        })
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Voice {
    bank: u16,
    address: u16,
    /// Part of the next sample of the recording.
    phase: u16,
    rate: u16,
    loops: u16,
    end: u16,
    volume: u16,
    echo: u16,
    place: u16,
}

impl Voice {
    fn sample(&mut self, recordings: &[u8]) -> i16 {
        let at = usize::from(self.bank & 0x7F) << 16 | usize::from(self.address);
        let value = i32::from(recordings.get(at).map_or(0, |value| *value as i8)) << 8;
        let output = (i32::from(self.volume as i16) * value) >> 14;
        // The address and the phase go together, with 12 bits for the part of a sample.
        let place = i32::from(self.address as i16) << 12 | i32::from(self.phase >> 4);
        let mut next = place + i32::from(self.rate);
        if next >> 12 >= i32::from(self.end as i16) {
            next -= i32::from(self.loops as i16) << 12;
        }
        let next = next.clamp(-0x800_0000, 0x7FF_FFFF);
        (self.address, self.phase) = ((next >> 12) as u16, (next << 4) as u16);
        output as i16
    }
}

#[derive(Debug, Clone)]
struct Echo {
    line: Vec<i16>,
    at: usize,
    end: u16,
    feedback: i16,
    last: i16,
}

impl Echo {
    fn sample(&mut self, input: i32) -> i16 {
        let old = self.line[self.at];
        let output = (i32::from(old) + i32::from(self.last)) >> 1;
        self.last = old;
        let back = (output * i32::from(self.feedback)) << 2;
        self.line[self.at] = (input.wrapping_add(back) >> 16) as i16;
        let length = usize::from(self.end.wrapping_sub(ECHO_START)).clamp(1, LONGEST_ECHO);
        self.at = if self.at + 1 >= length { 0 } else { self.at + 1 };
        output as i16
    }
}

/// The last samples of something, from the newest one back.
#[derive(Debug, Clone)]
struct Line {
    samples: [i16; 128],
    at: usize,
}

impl Line {
    fn push(&mut self, sample: i16) {
        self.at = (self.at + 1) % self.samples.len();
        self.samples[self.at] = sample;
    }

    fn back(&self, distance: usize) -> i32 {
        self.samples[(self.at + self.samples.len() - distance) % self.samples.len()].into()
    }
}

/// The chip.
#[derive(Debug, Clone)]
pub struct Qsound {
    tables: Box<Tables>,
    voices: [Voice; VOICES],
    echo: Echo,
    dry: [Line; 2],
    wet: [Line; 2],
    data: u16,
}

impl Qsound {
    /// From power-on.
    pub fn new(tables: Tables) -> Self {
        let line = || Line { samples: [0; 128], at: 0 };
        Self {
            tables: tables.into(),
            voices: [Voice { place: 0x120, ..Voice::default() }; VOICES],
            echo: Echo {
                line: vec![0; LONGEST_ECHO],
                at: 0,
                end: ECHO_START,
                feedback: 0,
                last: 0,
            },
            dry: [line(), line()],
            wet: [line(), line()],
            data: 0,
        }
    }

    /// Writes to one of its three addresses: the two halves of a number, and what it is for.
    pub fn write(&mut self, address: u16, value: u8) {
        match address {
            0 => self.data = self.data & 0xFF | u16::from(value) << 8,
            1 => self.data = self.data & 0xFF00 | u16::from(value),
            _ => self.set(value.into()),
        }
    }

    fn set(&mut self, register: usize) {
        let data = self.data;
        let voice = &mut self.voices[register >> 3 & 0xF];
        match (register, register & 7) {
            // This one is of the next voice.
            (..0x80, 0) => self.voices[(register / 8 + 1) % VOICES].bank = data,
            (..0x80, 1) => voice.address = data,
            (..0x80, 2) => voice.rate = data,
            (..0x80, 3) => voice.phase = data,
            (..0x80, 4) => voice.loops = data,
            (..0x80, 5) => voice.end = data,
            (..0x80, 6) => voice.volume = data,
            (0x80..0x90, _) => self.voices[register - 0x80].place = data,
            (0x93, _) => self.echo.feedback = data as i16,
            (0xBA..0xCA, _) => self.voices[register - 0xBA].echo = data,
            (0xD9, _) => self.echo.end = data,
            // Three more voices of another kind, which the game does not use, and changes to the filters, that it
            // leaves as they are.
            _ => {}
        }
    }

    /// The next sample, left and right.
    pub fn sample(&mut self, recordings: &[u8]) -> [i16; 2] {
        let mut to_echo = 0_i32;
        let outputs = self.voices.each_mut().map(|voice| {
            let output = voice.sample(recordings);
            let part = i32::from(output) * i32::from(voice.echo as i16);
            to_echo = to_echo.saturating_add(part << 2);
            (output, usize::from(voice.place.wrapping_sub(FIRST_PLACE)).min(PLACES - 1))
        });
        // The echo is heard dry on the left, and through the filter on the right.
        let echo = i32::from(self.echo.sample(to_echo)) << 14;
        array::from_fn(|ear| {
            let sum = |table: &[i16; PLACES], first: i32| {
                let add = |sum: i64, (output, place): &(i16, usize)| {
                    sum + i64::from(*output) * i64::from(table[*place])
                };
                let sum = outputs.iter().fold(first.into(), add);
                (sum.clamp(-0x1FFF_FFFF, 0x1FFF_FFFF) >> 14) as i16
            };
            let [dry, wet] = if ear == 0 { [echo, 0] } else { [0, echo] };
            self.dry[ear].push(sum(&self.tables.dry[ear], dry));
            self.wet[ear].push(sum(&self.tables.wet[ear], wet));
            let filter = self.tables.filters[ear].iter().enumerate();
            // What comes out of the filter is upside down.
            let wet: i32 =
                filter.map(|(i, one)| self.wet[ear].back(TAPS - 1 - i) * -i32::from(*one)).sum();
            let dry = self.dry[ear].back(DRY_DELAYS[ear]) << 14;
            let both = wet.saturating_add(dry).saturating_add(0x2000) >> 14;
            both.clamp(-0x7FFF, 0x7FFF) as i16
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(chip: &mut Qsound, register: u8, value: u16) {
        let [high, low] = value.to_be_bytes();
        chip.write(0, high);
        chip.write(1, low);
        chip.write(2, register);
    }

    /// The first voice plays a recording that is all the same, from the place of a number.
    fn playing(place: u16) -> Qsound {
        let mut chip = Qsound::new(Tables::new());
        // The bank of the first one is with the last one.
        for (register, value) in [(0x78, 0), (1, 0), (2, 0x1000), (4, 8), (5, 0x10), (6, 0x2000)] {
            set(&mut chip, register, value);
        }
        set(&mut chip, 0x80, FIRST_PLACE + place);
        chip
    }

    fn loudness(chip: &mut Qsound, recordings: &[u8]) -> [i64; 2] {
        // Without the start, where the filter is still filling.
        for _ in 0..400 {
            chip.sample(recordings);
        }
        let mut all = [0; 2];
        for _ in 0..400 {
            let sample = chip.sample(recordings);
            (0..2).for_each(|ear| all[ear] += i64::from(sample[ear]).abs());
        }
        all
    }

    /// Up and down, so that it is a sound.
    fn wave() -> Vec<u8> {
        (0..0x20).map(|i| if i / 4 % 2 == 0 { 0x60 } else { 0xA0 }).collect()
    }

    #[test]
    fn it_is_silent_at_first() {
        let mut chip = Qsound::new(Tables::new());
        assert_eq!(loudness(&mut chip, &wave()), [0, 0]);
    }

    #[test]
    fn each_place_is_nearer_to_one_ear() {
        let [left, right] = loudness(&mut playing(0), &wave());
        assert!(left > 2 * right, "{left} {right}");
        let [left, right] = loudness(&mut playing(32), &wave());
        assert!(right > 2 * left, "{left} {right}");
        let [left, right] = loudness(&mut playing(16), &wave());
        assert!(left.abs_diff(right) < left.unsigned_abs() / 4, "{left} {right}");
    }

    #[test]
    fn a_voice_goes_back_at_its_end() {
        let mut voice =
            Voice { rate: 0x1000, loops: 2, end: 4, volume: 0x4000, ..Voice::default() };
        let heard: Vec<i16> = (0..8).map(|_| voice.sample(&[1, 2, 3, 4, 5]) >> 8).collect();
        assert_eq!(heard, [1, 2, 3, 4, 3, 4, 3, 4]);
    }

    #[test]
    fn a_voice_without_a_recording_is_silent() {
        let mut voice = Voice { bank: 0x7F, volume: 0x7FFF, ..Voice::default() };
        assert_eq!(voice.sample(&[0x55; 16]), 0);
    }

    #[test]
    fn what_has_echo_is_heard_later_too() {
        let mut chip = playing(16);
        set(&mut chip, 0xBA, 0x1000);
        set(&mut chip, 0x93, 0x1000);
        set(&mut chip, 0xD9, ECHO_START + 600);
        loudness(&mut chip, &wave());
        set(&mut chip, 6, 0);
        // More than what the filters keep.
        for _ in 0..200 {
            chip.sample(&wave());
        }
        let later = (0..600).any(|_| chip.sample(&wave()) != [0, 0]);
        assert!(later);
    }

    #[test]
    fn only_a_copy_of_the_memory_of_the_chip_has_tables() {
        assert_eq!(Tables::read(&vec![0; Tables::SIZE as usize]), None);
        assert_eq!(Tables::read(&[]), None);
    }
}
