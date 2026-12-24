//! What the game can ask the sound board, and how it does it. The names are ours, given by the
//! code that asks for each one.
use crate::{
    DataError,
    rom::{Program, Table},
    stage::number_in,
};

/// By stage: the music, and the people when somebody has little health (`0x116BA`).
const MUSIC: Table = Table(0x6378);
const CROWDS: Table = Table(0x1_16BA);

fn of_stage(program: &Program, table: u32, stage: u32) -> Result<u16, DataError> {
    let address = table + 2 * number_in(program, stage);
    program.u16(address).ok_or(DataError { address })
}

/// Music of a stage.
pub fn music(program: &Program, stage: u32) -> Result<u16, DataError> {
    of_stage(program, program.at(MUSIC), stage)
}

/// The people of a stage.
pub(crate) fn crowd(program: &Program, stage: u32) -> Result<u16, DataError> {
    of_stage(program, program.at(CROWDS), stage)
}

/// The points are added to the score.
pub const POINTS: u16 = 0x24;
/// A punch or a kick in the air, by strength. The hits have their own number in the ROM.
pub(crate) const SWING: u16 = 0x25;
/// Falling to the floor, or flying into the edge of the screen.
pub(crate) const FALL: u16 = 0x2E;
/// Landing on the feet.
pub(crate) const LAND: u16 = 0x2F;
/// Each turn of a hurricane kick.
pub(crate) const SPIN: u16 = 0x3C;
/// Shout of who loses, and the one of Chun-Li.
pub(crate) const DEFEAT: u16 = 0x43;
pub(crate) const HIGH_DEFEAT: u16 = 0x45;
/// Holding the opponent.
pub(crate) const THROW: u16 = 0x47;
/// A voice says the name of the winner...
pub(crate) const WINNER_NAME: u16 = 0x52;
/// ...and that they win.
pub(crate) const WINS: u16 = 0x53;
pub(crate) const LOSES: u16 = 0x54;
/// A voice, for who wins a round without losing health (`0x2059C`).
pub(crate) const PERFECT: u16 = 0x55;
/// `FIGHT`.
pub(crate) const FIGHT: u16 = 0x56;
/// `ROUND`, and then its number.
pub(crate) const ROUND: u16 = 0x5F;
/// Number of the first round.
pub(crate) const FIRST_ROUND: u16 = 0x60;
/// The last round has another name, and after it comes [`ROUND`].
pub(crate) const FINAL: u16 = 0x69;
/// Shout of a sonic boom.
pub(crate) const SONIC_BOOM: u16 = 0x70;
/// Shout of a dragon punch.
pub(crate) const DRAGON_PUNCH: u16 = 0x6A;
/// Shout of a hurricane kick.
pub(crate) const HURRICANE_KICK: u16 = 0x6B;
/// A hit that is blocked.
pub(crate) const BLOCKED: u16 = 0x72;
/// A hit on something that breaks.
pub(crate) const BREAK: u16 = 0x33;
/// Something hits a drum, or it falls.
pub(crate) const DRUM: u16 = 0x3B;
/// A drum that rolls hits somebody.
pub(crate) const BURNS: u16 = 0x2D;
/// A barrel hits somebody.
pub(crate) const RUN_OVER: u16 = 0x2C;
/// One that breaks.
pub(crate) const BROKEN: u16 = 0x32;
/// What is left of the car falls.
pub(crate) const HEAVY_FALL: u16 = 0x2A;
/// Shout of a fireball.
pub(crate) const FIREBALL: u16 = 0x74;
/// What stops everything, before another round (`0x62CC`).
pub const SILENCE: [u16; 2] = [0xF0, NO_MUSIC];
/// The music stops, and the rest goes on.
pub(crate) const NO_MUSIC: u16 = 0xF7;
/// The music fades. The first byte is how fast, and it is asked for in every frame.
pub(crate) const FADE: u16 = 0x30F9;

/// After each order goes this one, so that the board sees a change even if the next is equal.
const NOTHING: u16 = 0xFF;
const PLACES: usize = 64;

/// The orders that wait to be sent, one per frame (`0x6264` and `0x62A4`). If too many come, they
/// go over the ones that wait, as in the original. It happens while the music fades.
#[derive(Debug, Clone)]
pub struct Queue {
    orders: [u16; PLACES],
    first: usize,
    end: usize,
}

impl Default for Queue {
    fn default() -> Self {
        Self { orders: [NOTHING; PLACES], first: 0, end: 0 }
    }
}

impl Queue {
    /// Asks for a sound.
    pub fn push(&mut self, order: u16) {
        for order in [order, NOTHING] {
            self.orders[self.end] = order;
            self.end = (self.end + 1) % PLACES;
        }
    }

    /// What has to be sent in this frame: the order, and how fast the music fades.
    pub fn pop(&mut self) -> Option<(u8, u8)> {
        if self.first == self.end {
            return None;
        }
        let [fade, order] = self.orders[self.first].to_be_bytes();
        self.first = (self.first + 1) % PLACES;
        Some((order, fade))
    }
}

/// The orders of a step. The texts ask for theirs later than others that go behind them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    orders: alloc::vec::Vec<u16>,
    /// How many there are before those of the stage, and before those of the hits.
    before: (usize, usize),
}

impl Asked {
    pub fn push(&mut self, order: u16) {
        self.orders.push(order);
    }

    /// Those of the stage go from here on.
    pub fn start_stage(&mut self) {
        self.before = (self.orders.len(), self.orders.len());
    }

    /// Those of the hits go from here on.
    pub fn end_stage(&mut self) {
        self.before.1 = self.orders.len();
    }

    /// Adds one before those of the hits, and also of the stage or not.
    pub fn insert(&mut self, order: u16, before_stage: bool) {
        let (stage, hits) = &mut self.before;
        self.orders.insert(if before_stage { *stage } else { *hits }, order);
        *stage += usize::from(before_stage);
        *hits += 1;
    }

    pub fn take(&mut self) -> alloc::vec::Vec<u16> {
        self.before = (0, 0);
        core::mem::take(&mut self.orders)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sends_one_order_per_frame_with_nothing_between_them() {
        let mut queue = Queue::default();
        assert_eq!(queue.pop(), None);
        queue.push(POINTS);
        queue.push(FADE);
        let sent: [_; 5] = core::array::from_fn(|_| queue.pop());
        let expected = [Some((0x24, 0)), Some((0xFF, 0)), Some((0xF9, 0x30)), Some((0xFF, 0))];
        assert_eq!((&sent[..4], sent[4]), (&expected[..], None));
    }

    #[test]
    fn a_full_queue_loses_what_was_waiting() {
        let mut queue = Queue::default();
        (0..32).for_each(|order| queue.push(order));
        assert_eq!(queue.pop(), None);
        queue.push(0x40);
        assert_eq!((queue.pop(), queue.pop()), (Some((0x40, 0)), Some((0xFF, 0))));
        assert_eq!(queue.pop(), None);
    }

    #[test]
    fn the_texts_go_before_the_hits() {
        let mut asked = Asked::default();
        asked.push(1);
        asked.start_stage();
        asked.push(4);
        asked.end_stage();
        asked.push(7);
        asked.insert(5, false);
        asked.insert(2, true);
        asked.insert(6, false);
        asked.insert(3, true);
        assert_eq!(asked.take(), [1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(asked.take(), []);
    }
}
