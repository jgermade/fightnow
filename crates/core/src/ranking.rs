//! The best scores, and how their names are written (`0x72BA`).

use crate::{
    DataError,
    fight::input,
    hud::Board,
    rom::{Program, Table},
};

/// The scores when the machine is turned on: eight digits, the letters of the name and a space.
const RECORDS: Table = Table(0xDC8);
const RECORD_BYTES: u32 = 8;
/// How many there are.
pub(crate) const PLACES: usize = 5;

/// The letters that can be chosen, and the two marks that follow them (`0x7586`): one takes the last letter back, and
/// the other one ends.
const LETTERS: &[u8; 28] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ. ";
const BACK: u8 = 28;
const END: u8 = 29;
const MARKS: [u8; 2] = [0xD8, 0xD9];
const NAME: usize = 3;
/// The name of who writes nothing.
const NOBODY: [u8; NAME] = *b"CPS";
const EMPTY: [u8; NAME] = [b' '; NAME];

/// Frames to write the name, and those without touching anything: before the first time, and after it.
const TIME: u16 = 0xE10;
const PATIENCE: u16 = 0x2D0;
const LATER_PATIENCE: u16 = 0x12C;
/// While a direction is held, the letter changes again after some frames, and then faster.
const REPEAT: u8 = 0x14;
const REPEAT_AGAIN: u8 = 0xE;
/// What makes the chosen letter stay lit.
const LIGHTS: u16 = input::ATTACKS | input::LEFT | input::RIGHT;
const BLINK: u16 = 0x10;

/// The texts of the places, two by two as there are two players, and where the letters are.
const PLACE_TEXTS: u32 = 3;
const LETTERS_FROM: [(usize, u16); 2] = [(3, 0x30), (10, 0x138)];
const LETTERS_Y: u16 = 0xF0;
const LETTER_WIDTH: u16 = 12;
const FONT: u16 = 0x8080;

/// Somebody in the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Entry {
    pub score: u32,
    pub name: [u8; NAME],
}

/// The table of the best ones, from the first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Ranking([Entry; PLACES]);

impl Ranking {
    pub fn new(program: &Program) -> Result<Self, DataError> {
        let mut table = [Entry { score: 0, name: EMPTY }; PLACES];
        for (entry, address) in
            table.iter_mut().zip((program.at(RECORDS)..).step_by(RECORD_BYTES as usize))
        {
            let raw = program.bytes::<8>(address).ok_or(DataError { address })?;
            let digits =
                |sum, pair: &u8| 100 * sum + 10 * u32::from(pair >> 4) + u32::from(pair & 15);
            *entry =
                Entry { score: raw[..4].iter().fold(0, digits), name: [raw[4], raw[5], raw[6]] };
        }
        Ok(Self(table))
    }

    pub fn entries(&self) -> &[Entry; PLACES] {
        &self.0
    }

    /// The place of a score, from zero (`0x75C6`). It counts the other player, who may still be playing.
    fn place(&self, score: u32, other: u32) -> usize {
        let better = self.0.iter().rposition(|entry| score < entry.score);
        better.map_or(0, |last| last + 1) + usize::from(score < other)
    }

    /// Somebody can write their name.
    pub fn is_open(&self, score: u32, other: u32) -> bool {
        self.place(score, other) < PLACES
    }

    /// `0x75FA`.
    fn add(&mut self, entry: Entry) {
        let place = self.place(entry.score, 0);
        if place < PLACES {
            self.0[place..].rotate_right(1);
            self.0[place] = entry;
        }
    }
}

/// Somebody that writes their name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Naming {
    name: [u8; NAME],
    /// The letter that is being written, which can be after the last one, and what is chosen for it.
    at: u8,
    chosen: u8,
    /// Frames that a direction has been held.
    repeat: u8,
    left: u16,
    patience: u16,
    held: u16,
    place: usize,
}

impl Naming {
    pub const START: Self = Self {
        name: EMPTY,
        at: 0,
        chosen: 0,
        repeat: 0,
        left: TIME,
        patience: PATIENCE,
        held: !0,
        place: 0,
    };

    /// One more frame. Returns whether the name is in the table.
    pub fn step(&mut self, ranking: &mut Ranking, input: u16, [score, other]: [u32; 2]) -> bool {
        let pressed = input & !core::mem::replace(&mut self.held, input);
        self.choose(input);
        if pressed & input::ATTACKS != 0 {
            self.take();
        }
        self.place = ranking.place(score, other);
        self.patience = if input == 0 { self.patience - 1 } else { LATER_PATIENCE };
        if self.patience == 0 {
            self.left = 1;
        }
        self.left -= 1;
        if self.left > 0 {
            return false;
        }
        let name = match LETTERS.get(usize::from(self.chosen)) {
            _ if self.name == EMPTY => NOBODY,
            Some(&letter) => {
                let mut name = self.name;
                name[usize::from(self.at)] = letter;
                name
            }
            None => self.name,
        };
        ranking.add(Entry { score, name });
        true
    }

    /// `0x73B6`.
    fn choose(&mut self, input: u16) {
        const CHOICES: u8 = END + 1;
        if input & (input::LEFT | input::RIGHT) == 0 {
            self.repeat = 0;
            return;
        }
        self.repeat += 1;
        if self.repeat == REPEAT {
            self.repeat = REPEAT_AGAIN;
        } else if self.repeat != 1 {
            return;
        }
        self.chosen = if usize::from(self.at) == NAME {
            // There is no room for more letters.
            self.chosen ^ 1
        } else if input & input::LEFT != 0 {
            (self.chosen + CHOICES - 1) % CHOICES
        } else {
            (self.chosen + 1) % CHOICES
        };
    }

    /// A button takes what is chosen (`0x744E`).
    fn take(&mut self) {
        match self.chosen {
            BACK => {
                self.at = self.at.saturating_sub(1);
                self.name[usize::from(self.at)] = b' ';
            }
            END => self.left = 1,
            letter => {
                self.name[usize::from(self.at)] = LETTERS[usize::from(letter)];
                self.at += 1;
                if usize::from(self.at) == NAME {
                    self.chosen = END;
                }
            }
        }
    }

    /// Writes the place and the letters where the points of the player go.
    pub fn write(
        &self,
        program: &Program,
        player: usize,
        board: &mut Board,
    ) -> Result<(), DataError> {
        board.medium_text(
            program,
            PLACE_TEXTS + 2 * self.place.min(PLACES) as u32 + player as u32,
        )?;
        let (first, left) = LETTERS_FROM[player];
        let mut put = |at: usize, letter: u8| {
            let x = left + LETTER_WIDTH * at as u16;
            board.put(first + at, (x, LETTERS_Y), FONT + u16::from(letter), 0);
        };
        let at = usize::from(self.at);
        for (i, letter) in self.name.into_iter().enumerate().take(at) {
            put(i, letter);
        }
        if self.held & LIGHTS != 0 || self.left & BLINK != 0 {
            let chosen = usize::from(self.chosen);
            put(at, LETTERS.get(chosen).copied().unwrap_or_else(|| MARKS[chosen - LETTERS.len()]));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ranking() -> Ranking {
        let entry = |score| Entry { score, name: *b"ONE" };
        Ranking([50, 40, 30, 20, 10].map(entry))
    }

    /// Holds each input for a frame, and then lets it go.
    fn write(inputs: &[u16], score: u32) -> (Ranking, usize) {
        let (mut ranking, mut naming) = (ranking(), Naming::START);
        let mut frames = 1;
        naming.step(&mut ranking, 0, [score, 0]);
        for input in inputs.iter().flat_map(|input| [*input, 0]).chain(core::iter::repeat(0)) {
            frames += 1;
            if naming.step(&mut ranking, input, [score, 0]) {
                break;
            }
        }
        (ranking, frames)
    }

    #[test]
    fn a_name_goes_to_its_place() {
        const TAKE: u16 = input::LOW_PUNCH;
        let (table, _) = write(&[TAKE, input::RIGHT, TAKE, input::RIGHT, TAKE, TAKE], 30);
        let scores = table.0.map(|entry| entry.score);
        // Of two equal ones, the new one goes before.
        assert_eq!(scores, [50, 40, 30, 30, 20]);
        assert_eq!((table.0[2].name, table.0[3].name), (*b"ABC", *b"ONE"));
        // The mark to go back is before the one to end.
        let (table, _) =
            write(&[TAKE, TAKE, TAKE, input::LEFT, TAKE, TAKE, input::RIGHT, TAKE], 60);
        assert_eq!(&table.0[0].name[..1], b"A");
    }

    #[test]
    fn who_does_not_write_has_a_name_too() {
        let (table, frames) = write(&[], 45);
        assert_eq!((table.0[1].name, frames), (NOBODY, usize::from(PATIENCE)));
        assert!(!ranking().is_open(9, 0));
        assert!(ranking().is_open(10, 0) && !ranking().is_open(10, 11));
    }
}
