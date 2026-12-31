//! The sound board of *Super Street Fighter II*: a faster Z80 with another program, and the
//! [QSound chip](super::qsound). The game leaves its orders in a memory that both share.

use super::{
    Write,
    qsound::{self, Qsound, Tables},
    track::{Player, Track},
    z80::{Bus, Z80},
};
use alloc::{collections::VecDeque, sync::Arc, vec, vec::Vec};

/// Clocks per second of the processor.
pub const CLOCK: u32 = 8_000_000;
/// Samples per second, almost: there is a fraction.
pub const SAMPLE_RATE: u32 = 10 * CLOCK / qsound::SAMPLE_CLOCKS;
/// Clocks of a frame of the game: 16.768 milliseconds.
const FRAME_CLOCKS: u64 = 134_144;
/// Clocks between interrupts.
const INTERRUPT_CLOCKS: u64 = 32_000;

const SHARED: u16 = 0xC000;
const RAM: u16 = 0xF000;
const BANK_BYTES: usize = 0x4000;

/// Where the game leaves each byte of an [`Order`], from the first one on.
const PLACES: [usize; 12] = [3, 4, 0, 1, 2, 6, 7, 8, 0xB, 0xC, 9, 0xA];
/// The board leaves here that it has taken the last order, and the game that there is another one.
const TAKEN: (usize, u8) = (0xF, 0xFF);
/// The board leaves this when it is ready...
const READY: (usize, u8) = (0xFFF, 0x77);
/// ...and then the game leaves here that it is there too, and that there are two speakers.
const ANSWER: [(usize, u8); 3] = [(0xFFF, 0xFF), (0xFFE, 0xFF), (0xFFD, 0x88)];

/// All starts again, in silence.
pub(super) const SILENCE: u16 = 0xFF00;
/// The music fades. The first sound is how fast.
pub(super) const FADE: u16 = 0xFF07;
/// Only in *Super Street Fighter II*: there is no more music.
pub(super) const NO_MUSIC: u16 = 0xFF0B;
/// It stops at once, in any of the games.
pub(super) const STOP_MUSIC: Order =
    Order { sounds: [0xFFFF, FADE], more: 0, group: 0, pan: 0, kind: 0, detail: [0; 2] };
/// The music is before this sound, with those of the points and little more.
pub(super) const MUSIC_END: u16 = 0x44;

/// What the game asks for. For almost everything it can ask, the sound is also in another place of the
/// recordings, and the second player has that one, so that both can sound at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Order {
    /// Two sounds, or only the second one.
    pub sounds: [u16; 2],
    /// What this means depends on the first sound.
    pub more: u8,
    /// Which voices it can take.
    pub group: u8,
    /// From the left, zero, to the right, 32.
    pub pan: u8,
    /// How the rest is taken.
    pub kind: u8,
    /// What this means depends on the sound.
    pub detail: [u16; 2],
}

impl Order {
    /// As the game leaves them.
    pub fn bytes(self) -> [u8; 12] {
        let ([a, b], [c, d]) = (self.sounds[0].to_be_bytes(), self.sounds[1].to_be_bytes());
        let ([e, f], [g, h]) = (self.detail[0].to_be_bytes(), self.detail[1].to_be_bytes());
        [a, b, c, d, self.more, self.group, self.pan, self.kind, e, f, g, h]
    }
}

fn mix(sample: i16, track: i32) -> i16 {
    (i32::from(sample) + track).clamp(i16::MIN.into(), i16::MAX.into()) as i16
}

/// All but the processor.
#[derive(Debug, Clone)]
struct Machine {
    program: Vec<u8>,
    recordings: Vec<u8>,
    /// What it shares with the game, and what it does not.
    shared: Vec<u8>,
    ram: Vec<u8>,
    bank: usize,
    chip: Qsound,
    time: u64,
    writes: Option<Vec<Write>>,
}

impl Bus for Machine {
    fn read(&mut self, address: u16) -> u8 {
        let program = |at: usize| self.program.get(at).copied().unwrap_or(0xFF);
        match address {
            0..0x8000 => program(address.into()),
            // The rest of the program is in the banks from the third one on.
            0x8000..0xC000 => program(usize::from(address) + self.bank * BANK_BYTES),
            0xC000..0xD000 => self.shared[usize::from(address - SHARED)],
            // The chip is always ready.
            0xD007 => 0x80,
            RAM.. => self.ram[usize::from(address - RAM)],
            _ => 0xFF,
        }
    }

    fn write(&mut self, address: u16, value: u8) {
        match address {
            0xC000..0xD000 => self.shared[usize::from(address - SHARED)] = value,
            0xD000..0xD003 => self.chip.write(address - 0xD000, value),
            0xD003 => self.bank = usize::from(value & 0xF),
            RAM.. => self.ram[usize::from(address - RAM)] = value,
            _ => {}
        }
        if let Some(writes) = &mut self.writes
            && (0xD000..0xD004).contains(&address)
        {
            writes.push(Write { time: self.time, address, value });
        }
    }
}

/// The board, from power-on.
#[derive(Debug, Clone)]
pub struct SecondBoard {
    processor: Z80,
    machine: Machine,
    interrupt: bool,
    next_interrupt: u64,
    /// In 1/10 of clock.
    next_sample: u64,
    end: u64,
    orders: VecDeque<Order>,
    /// What plays the music that is not that of the board.
    player: Player,
    samples: Vec<i16>,
}

impl SecondBoard {
    /// `program` and `recordings` are those of [`RomSet`](crate::rom::RomSet).
    pub fn new(program: &[u8], recordings: &[u8], tables: Tables) -> Self {
        Self {
            processor: Z80::default(),
            machine: Machine {
                program: program.into(),
                recordings: recordings.into(),
                shared: vec![0; 0x1000],
                ram: vec![0; 0x1000],
                bank: 0,
                chip: Qsound::new(tables),
                time: 0,
                writes: None,
            },
            interrupt: false,
            next_interrupt: INTERRUPT_CLOCKS,
            next_sample: 0,
            end: 0,
            orders: VecDeque::new(),
            player: Player::new(Vec::new(), SAMPLE_RATE),
            samples: Vec::new(),
        }
    }

    /// Plays these tracks instead of the music of their orders.
    pub fn set_tracks(&mut self, tracks: Vec<(u8, Arc<Track>)>) {
        self.player = Player::new(tracks, SAMPLE_RATE);
    }

    /// Asks for something, that the board gets when it has taken what was asked for before.
    pub fn send(&mut self, order: Order) {
        self.orders.push_back(order);
    }

    /// Keeps the writes to the chip from now on, for [`take_writes`](Self::take_writes).
    pub fn keep_writes(&mut self) {
        self.machine.writes = Some(Vec::new());
    }

    /// The writes to the chip since the last call.
    pub fn take_writes(&mut self) -> Vec<Write> {
        self.machine.writes.as_mut().map(core::mem::take).unwrap_or_default()
    }

    /// The game writes in the memory that they share.
    pub fn share(&mut self, at: u16, value: u8) {
        self.machine.shared[usize::from(at & 0xFFF)] = value;
    }

    /// What there is in it.
    pub fn read_shared(&self, at: u16) -> u8 {
        self.machine.shared[usize::from(at & 0xFFF)]
    }

    /// Goes on for a frame of the game.
    pub fn frame(&mut self) {
        self.player.frame();
        let shared = &mut self.machine.shared;
        if shared[READY.0] == READY.1 {
            ANSWER.into_iter().for_each(|(at, value)| shared[at] = value);
        }
        if shared[TAKEN.0] == TAKEN.1
            && let Some(order) = self.orders.pop_front()
        {
            let order = self.player.follow_second(order);
            for (at, value) in PLACES.into_iter().zip(order.bytes()) {
                shared[at] = value;
            }
            shared[TAKEN.0] = 0;
        }
        self.end += FRAME_CLOCKS;
        self.run_until(self.end);
    }

    /// Goes on until some time since power-on, in clocks. It can go a bit further, to end the last instruction.
    pub fn run_until(&mut self, time: u64) {
        while self.machine.time < time {
            if self.machine.time >= self.next_interrupt {
                self.next_interrupt += INTERRUPT_CLOCKS;
                self.interrupt = true;
            }
            let accepted = self.interrupt && self.processor.accepts_interrupts();
            let clocks = self.processor.step(&mut self.machine, self.interrupt);
            self.interrupt &= !accepted;
            self.machine.time += u64::from(clocks);
            while 10 * self.machine.time >= self.next_sample {
                self.next_sample += u64::from(qsound::SAMPLE_CLOCKS);
                let track = self.player.sample();
                let samples = self.machine.chip.sample(&self.machine.recordings);
                self.samples.extend(samples.map(|sample| mix(sample, track)));
            }
        }
    }

    /// The samples since the last call, [`SAMPLE_RATE`] per second, of the left and the right by turns.
    pub fn take_samples(&mut self) -> Vec<i16> {
        core::mem::take(&mut self.samples)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program that says that it is ready, and then changes the volume of a voice with the last byte of
    /// the second sound of each order.
    const PROGRAM: [u8; 37] = [
        0x3E, 0x77, 0x32, 0xFF, 0xCF, // It is ready.
        0x3E, 0xFF, 0x32, 0x0F, 0xC0, // It can take an order.
        0x3A, 0x0F, 0xC0, 0xB7, 0x20, 0xFA, // Until there is one.
        0x3A, 0x01, 0xC0, 0x32, 0x01, 0xD0, // The number...
        0x3A, 0x06, 0xC0, 0x32, 0x00, 0xD0, // ...and the group.
        0x3E, 0x06, 0x32, 0x02, 0xD0, // What it is for.
        0x18, 0xE2, 0x00, 0x00,
    ];

    fn board() -> SecondBoard {
        let mut board = SecondBoard::new(&PROGRAM, &[], Tables::new());
        board.keep_writes();
        board
    }

    #[test]
    fn it_takes_an_order_in_each_frame() {
        let mut board = board();
        for sound in [0x11, 0x22, 0x33] {
            board.send(Order { sounds: [0, sound], group: 7, ..Order::default() });
        }
        let mut heard = Vec::new();
        for _ in 0..6 {
            board.frame();
            let writes = board.take_writes();
            let numbers: Vec<u8> =
                writes.iter().filter(|it| it.address == 0xD001).map(|it| it.value).collect();
            assert!(numbers.len() < 2, "{numbers:?}");
            assert!(writes.iter().all(|it| it.address != 0xD000 || it.value == 7));
            heard.extend(numbers);
        }
        assert_eq!(heard, [0x11, 0x22, 0x33]);
    }

    #[test]
    fn the_game_answers_when_it_is_ready() {
        let mut board = board();
        board.frame();
        assert_eq!(board.machine.shared[READY.0], READY.1);
        board.frame();
        for (at, value) in ANSWER {
            assert_eq!(board.machine.shared[at], value);
        }
    }

    #[test]
    fn it_gives_two_samples_each_time() {
        let mut board = board();
        (0..60).for_each(|_| board.frame());
        let samples = board.take_samples();
        let expected = 2 * u64::from(SAMPLE_RATE) * 60 * FRAME_CLOCKS / u64::from(CLOCK);
        assert!((samples.len() as u64).abs_diff(expected) < 8, "{} {expected}", samples.len());
        assert!(board.take_samples().is_empty());
    }
}
