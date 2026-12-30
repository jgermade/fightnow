//! Compares our sound board with MAME's, from what goes in and out of it.
//!
//! The list has microseconds since power-on, `main` or `board`, an address and a value.

use fightnow_core::{
    rom::RomSet,
    sound::{Board, CLOCK, Format, Write},
};
use std::collections::VecDeque;

/// How far a write can be from that of MAME. MAME runs the processors by turns, and what one
/// does reaches the others a bit later.
const TOLERANCE: u64 = CLOCK as u64 / 3_000;

/// What the board gave.
pub struct Report {
    /// A line about the comparison.
    pub summary: String,
    /// Its sound.
    pub samples: Vec<i16>,
}

struct Line {
    main: bool,
    write: Write,
}

fn parse(line: &str) -> Option<Line> {
    let fields: Vec<_> = line.split(',').collect();
    let &[time, kind, address, value] = fields.as_slice() else { return None };
    let time = time.parse::<f64>().ok()? * f64::from(CLOCK) / 1e6;
    Some(Line {
        main: kind == "main",
        write: Write {
            time: time as u64,
            address: (u32::from_str_radix(address, 16).ok()? & 0xFFFF) as u16,
            value: u8::from_str_radix(value, 16).ok()?,
        },
    })
}

/// Sends the board what the game sent in MAME, and compares all it does with its chips.
pub fn check(rom: &RomSet, list: &str) -> Result<Report, String> {
    let lines = list.lines().skip(1).enumerate();
    let lines: Vec<_> = lines
        .map(|(i, line)| parse(line).ok_or(format!("line {}: bad line", i + 2)))
        .collect::<Result<_, _>>()?;
    let mut board = Board::new(&rom.sound_program, &rom.samples);
    board.keep_writes();
    let (mut order, mut fade) = (0, 0);
    let mut ours = Vec::new();
    for Line { write, .. } in lines.iter().filter(|line| line.main) {
        board.run_until(write.time);
        ours.append(&mut board.take_writes());
        match write.address {
            0x180 => order = write.value,
            0x188 => fade = write.value,
            _ => {}
        }
        board.send(order, fade);
    }
    let end = lines.last().map_or(0, |line| line.write.time);
    board.run_until(end + TOLERANCE);
    ours.append(&mut board.take_writes());

    let theirs: Vec<_> = lines.iter().filter(|line| !line.main).map(|line| line.write).collect();
    // The timer can interrupt the program an instruction before or after, so a few writes
    // change their order.
    let (mut farthest, mut swapped) = (0, 0);
    let mut waiting: VecDeque<Write> = VecDeque::new();
    let mut rest = ours.into_iter().peekable();
    for (i, their) in theirs.iter().enumerate() {
        while let Some(our) = rest.next_if(|our| our.time <= their.time + TOLERANCE) {
            waiting.push_back(our);
        }
        let same = |our: &Write| (our.address, our.value) == (their.address, their.value);
        let found = waiting.iter().position(same);
        let our = found.and_then(|at| waiting.remove(at));
        let away = our.map(|our| our.time.abs_diff(their.time)).filter(|&away| away <= TOLERANCE);
        let late = waiting.front().is_some_and(|our| our.time + TOLERANCE < their.time);
        let Some(away) = away.filter(|_| !late) else {
            let next = our.as_ref().or(waiting.front());
            return Err(format!("after {i} equal writes, ours is {next:x?}, expected {their:x?}"));
        };
        farthest = farthest.max(away);
        swapped += usize::from(found != Some(0));
    }
    let summary = format!(
        "{} equal writes to the chips in {} seconds, {} of them in another order, {} microseconds \
         away at most",
        theirs.len(),
        end / u64::from(CLOCK),
        swapped,
        farthest * 1_000_000 / u64::from(CLOCK)
    );
    Ok(Report { summary, samples: board.take_samples() })
}

/// A sound file.
pub fn wav(samples: &[i16], format: Format) -> Vec<u8> {
    let Format { rate, channels } = format;
    let bytes = 2 * samples.len() as u32;
    let mut file = Vec::with_capacity(44 + bytes as usize);
    let mut number = |value: u32| file.extend(value.to_le_bytes());
    number(u32::from_le_bytes(*b"RIFF"));
    number(36 + bytes);
    number(u32::from_le_bytes(*b"WAVE"));
    number(u32::from_le_bytes(*b"fmt "));
    number(16);
    number((channels << 16) | 1); // PCM
    number(rate);
    number(2 * channels * rate);
    number(0x10_0000 | (2 * channels)); // 16 bits
    number(u32::from_le_bytes(*b"data"));
    number(bytes);
    file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    file
}

#[cfg(test)]
mod tests {
    use super::*;
    use fightnow_core::sound::SAMPLE_RATE;

    #[test]
    fn reads_the_lines_of_the_list() {
        let Line { main, write } = parse("1000000.5,main,800180,f7").unwrap();
        assert_eq!((main, write.time), (true, u64::from(CLOCK) + 1));
        assert_eq!((write.address, write.value), (0x180, 0xF7));
        assert!(!parse("0,board,f001,00").unwrap().main);
        assert!(parse("0,board,f001").is_none() && parse("0,board,f001,zz").is_none());
    }

    #[test]
    fn a_sound_file_says_its_length() {
        let file = wav(&[1, -2], Format { rate: SAMPLE_RATE, channels: 1 });
        assert_eq!((file.len(), &file[..4], &file[8..16]), (48, &b"RIFF"[..], &b"WAVEfmt "[..]));
        assert_eq!(file[40..], [4, 0, 0, 0, 1, 0, 0xFE, 0xFF]);
    }
}
