//! The sound board: a Z80 with its own program, a YM2151 for the music and an OKI MSM6295 for
//! recorded sounds. The game only sends it numbers.

pub mod oki;
pub mod orders;
pub mod qsound;
pub mod second;
pub mod track;
pub mod voices;
pub mod ym2151;
pub mod z80;

use crate::rom::RomSet;
use alloc::{boxed::Box, sync::Arc, vec::Vec};
use oki::Oki;
use orders::{Asking, Queue};
use second::SecondBoard;
use track::{Player, Track};
use ym2151::{SAMPLE_CLOCKS, Ym2151};
use z80::{Bus, Z80};

/// Clocks per second of the processor and of the YM2151.
pub const CLOCK: u32 = 3_579_545;
/// Samples per second of what the board gives, almost: there is a fraction.
pub const SAMPLE_RATE: u32 = CLOCK / SAMPLE_CLOCKS;
/// Clocks of a frame of the game, in 1/1000: 167,680 clocks at 10 MHz.
const FRAME_CLOCKS: u64 = CLOCK as u64 * 16_768 / 1000;

/// The OKI has another clock, and gives a sample every 132 of its clocks.
const OKI_CLOCK: u32 = 1_000_000;
const OKI_SAMPLE_CLOCKS: u32 = 132;

/// How loud the chips are in the mix, in 1/100, as MAME has them. The board has one speaker.
const YM_VOLUME: i32 = 35;
const OKI_VOLUME: i32 = 30;

const RAM: u16 = 0xD000;
const BANK_BYTES: usize = 0x4000;

/// A write of the program of the board to its chips, to compare it with MAME.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Write {
    /// Clocks since power-on.
    pub time: u64,
    /// Address, as the Z80 sees it.
    pub address: u16,
    /// The byte.
    pub value: u8,
}

/// All but the processor.
#[derive(Debug, Clone)]
struct Machine {
    program: Vec<u8>,
    recordings: Vec<u8>,
    ram: [u8; 0x800],
    bank: usize,
    /// What the game sent: the order, and the volume of all.
    latches: [u8; 2],
    ym: Ym2151,
    oki: Oki,
    time: u64,
    writes: Option<Vec<Write>>,
}

impl Bus for Machine {
    fn read(&mut self, address: u16) -> u8 {
        let at = usize::from(address);
        let program = |at: usize| self.program.get(at).copied().unwrap_or(0xFF);
        match address {
            0..0x8000 => program(at),
            0x8000..0xC000 => program(at + self.bank * BANK_BYTES),
            0xD000..0xD800 => self.ram[usize::from(address - RAM)],
            0xF001 => self.ym.status(),
            0xF002 => self.oki.status(),
            0xF008 => self.latches[0],
            0xF00A => self.latches[1],
            _ => 0xFF,
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        match address {
            0xD000..0xD800 => self.ram[usize::from(address - RAM)] = value,
            0xF000 => self.ym.choose(value),
            0xF001 => self.ym.write(value),
            0xF002 => self.oki.write(&self.recordings, value),
            0xF004 => self.bank = usize::from(value & 1),
            // The speed of the OKI, which this program never changes.
            _ => {}
        }
        if let Some(writes) = &mut self.writes
            && address >= 0xF000
        {
            writes.push(Write { time: self.time, address, value });
        }
    }
}

/// The board, from power-on.
#[derive(Debug, Clone)]
pub struct Board {
    processor: Z80,
    machine: Machine,
    interrupt: bool,
    /// Clocks that the last instruction took from the next frame, in 1/1000.
    ahead: u64,
    /// Part of the next sample of the OKI, in clocks of both.
    oki_time: u64,
    /// The last two samples of the OKI.
    oki_samples: [i32; 2],
    /// What plays the music that is not that of the board.
    player: Player,
    samples: Vec<i16>,
}

impl Board {
    /// `program` and `recordings` are those of [`RomSet`](crate::rom::RomSet).
    pub fn new(program: &[u8], recordings: &[u8]) -> Self {
        Self {
            processor: Z80::default(),
            machine: Machine {
                program: program.into(),
                recordings: recordings.into(),
                ram: [0; 0x800],
                bank: 0,
                latches: [0; 2],
                ym: Ym2151::default(),
                oki: Oki::default(),
                time: 0,
                writes: None,
            },
            interrupt: false,
            ahead: 0,
            oki_time: 0,
            oki_samples: [0; 2],
            player: Player::new(Vec::new(), SAMPLE_RATE),
            samples: Vec::new(),
        }
    }

    /// Plays these tracks instead of the music of their orders.
    pub fn set_tracks(&mut self, tracks: Vec<(u8, Arc<Track>)>) {
        self.player = Player::new(tracks, SAMPLE_RATE);
    }

    /// Keeps the writes to the chips from now on, for [`take_writes`](Self::take_writes).
    pub fn keep_writes(&mut self) {
        self.machine.writes = Some(Vec::new());
    }

    /// The writes to the chips since the last call.
    pub fn take_writes(&mut self) -> Vec<Write> {
        self.machine.writes.as_mut().map(core::mem::take).unwrap_or_default()
    }

    /// Leaves an order for the board, as the game does. It stays until the next one. The board
    /// follows it when it changes.
    pub fn send(&mut self, order: u8, fade: u8) {
        self.machine.latches = [self.player.follow(order, fade), fade];
    }

    /// Goes on for a frame of the game.
    pub fn frame(&mut self) {
        self.player.frame();
        let start = 1000 * self.machine.time - self.ahead;
        let end = start + FRAME_CLOCKS;
        self.run_until(end.div_ceil(1000));
        self.ahead = 1000 * self.machine.time - end;
    }

    /// Goes on until some time since power-on, in clocks. It can go a bit further, to end the
    /// last instruction.
    pub fn run_until(&mut self, time: u64) {
        while self.machine.time < time {
            let clocks = self.processor.step(&mut self.machine, self.interrupt);
            // Here the chips see each instruction when it starts, but it reaches them near its
            // end. So their interrupt also has to come an instruction later.
            self.interrupt = self.machine.ym.interrupts();
            self.machine.time += u64::from(clocks);
            self.oki_time += u64::from(clocks) * u64::from(OKI_CLOCK);
            let oki_step = u64::from(OKI_SAMPLE_CLOCKS) * u64::from(CLOCK);
            if self.oki_time >= oki_step {
                self.oki_time -= oki_step;
                let next = self.machine.oki.sample(&self.machine.recordings);
                self.oki_samples = [self.oki_samples[1], next];
            }
            if let Some([left, right]) = self.machine.ym.advance(clocks) {
                // The samples of the OKI last longer. This goes from one to the next.
                let part = (self.oki_time * 256 / oki_step) as i32;
                let [before, now] = self.oki_samples;
                let oki = before + (((now - before) * part) >> 8);
                let mix = ((left + right) * YM_VOLUME + oki * OKI_VOLUME) / 100;
                let mix = mix + self.player.sample();
                self.samples.push(mix.clamp(-32768, 32767) as i16);
            }
        }
    }

    /// The samples since the last call, [`SAMPLE_RATE`] per second.
    pub fn take_samples(&mut self) -> Vec<i16> {
        core::mem::take(&mut self.samples)
    }
}

/// How the samples of a game are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Format {
    /// How many there are per second and channel, almost.
    pub rate: u32,
    /// With two of them, there is one sample for the left and one for the right by turns.
    pub channels: u32,
}

/// The sound of a game: its board, and what waits to be asked for.
#[derive(Debug, Clone)]
pub(crate) enum Sound {
    First(Box<Board>, Queue),
    /// That of *Super Street Fighter II*.
    Second(Box<SecondBoard>),
}

impl Sound {
    pub fn new(rom: &RomSet) -> Self {
        if rom.program.is_super() {
            let tables = qsound::Tables::new();
            let mut board = SecondBoard::new(&rom.sound_program, &rom.samples, tables);
            board.set_tracks(rom.tracks.clone());
            return Self::Second(board.into());
        }
        let mut board = Board::new(&rom.sound_program, &rom.samples);
        board.set_tracks(rom.tracks.clone());
        Self::First(board.into(), Queue::default())
    }

    pub fn format(&self) -> Format {
        match self {
            Self::First(..) => Format { rate: SAMPLE_RATE, channels: 1 },
            Self::Second(_) => Format { rate: second::SAMPLE_RATE, channels: 2 },
        }
    }

    /// Asks for something, that sounds when what was asked for before is done.
    pub fn ask(&mut self, asked: impl Into<Asking>) {
        let asked = asked.into();
        match self {
            Self::First(_, queue) => queue.push(asked.order),
            Self::Second(board) => {
                if let Some(order) = voices::orders(asked) {
                    board.send(order);
                }
            }
        }
    }

    /// The board gets something of what was asked for.
    pub fn send(&mut self) {
        if let Self::First(board, queue) = self
            && let Some((order, fade)) = queue.pop()
        {
            board.send(order, fade);
        }
    }

    /// Goes on for a frame of the game.
    pub fn frame(&mut self) {
        match self {
            Self::First(board, _) => board.frame(),
            Self::Second(board) => board.frame(),
        }
    }

    pub fn take_samples(&mut self) -> Vec<i16> {
        match self {
            Self::First(board, _) => board.take_samples(),
            Self::Second(board) => board.take_samples(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Its program starts the recording 1 when the game sends a one.
    fn board() -> Board {
        // Again: LD A,(F008); CP 1; JR NZ,Again; LD HL,F002; LD (HL),81; LD (HL),10; HALT.
        let program =
            [0x3A, 0x08, 0xF0, 0xFE, 1, 0x20, 0xF9, 0x21, 0x02, 0xF0, 0x36, 0x81, 0x36, 0x10, 0x76];
        let mut recordings = vec![0x77; 0x200];
        recordings[8..14].copy_from_slice(&[0, 1, 0, 0, 1, 0xFF]);
        Board::new(&program, &recordings)
    }

    #[test]
    fn a_frame_has_its_samples() {
        let mut board = board();
        (0..1000).for_each(|_| board.frame());
        // 16.768 seconds.
        let samples = board.take_samples();
        assert!(samples.len().abs_diff(937_840) < 3, "{}", samples.len());
        assert!(samples.iter().all(|sample| *sample == 0));
        assert_eq!(board.take_samples(), []);
    }

    #[test]
    fn an_order_makes_a_sound() {
        let mut board = board();
        board.keep_writes();
        board.frame();
        assert_eq!(board.take_writes(), []);
        board.send(1, 0);
        board.frame();
        let writes = board.take_writes();
        let bytes: Vec<_> = writes.iter().map(|write| (write.address, write.value)).collect();
        assert_eq!(bytes, [(0xF002, 0x81), (0xF002, 0x10)]);
        assert_eq!(writes[1].time - writes[0].time, 10);
        let samples = board.take_samples();
        assert!(samples.iter().all(|sample| *sample >= 0) && samples[1800] > 1000);
    }
}
