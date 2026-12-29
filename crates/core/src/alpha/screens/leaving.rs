//! Who does not play any more (`0x80C4`): the seconds that they still have to go on while the other one plays, and their initials, which
//! are asked over whatever is seen (`0x8440`).

use super::asks::{self, words};
use crate::{
    DataError,
    alpha::{
        character::{Character, long, word},
        records::{FIRST_NAME, NO_LETTER, Records, Which},
        scene::OVER_ALL,
        sprite::ADDED_TILES,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// What somebody has done.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Score {
    /// Who they had.
    pub player: Character,
    /// Whether they were chosen with a kick.
    pub has_kick_colors: bool,
    /// Their points.
    pub score: u32,
    /// How many people they have beaten, one after the other.
    pub beaten: u8,
}

/// Somebody who leaves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Leaving {
    side: usize,
    result: Score,
    state: State,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum State {
    /// Seconds, their parts, and one step of each two.
    Counts {
        seconds: u8,
        parts: u8,
        is_odd: bool,
    },
    Starts,
    Writes(Initials),
    /// The name is written, and it blinks.
    Blinks(Initials, u8),
    /// It says that it is over for some steps.
    Ends(u8),
    Gone,
}

/// The name that is being written.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Initials {
    /// Of each table, from one.
    places: [u8; 2],
    name: [u8; 4],
    /// Which letter is being chosen (`$16F`).
    at: usize,
    /// Steps that there are for all of it, and without doing anything (`$10E` and `$10A`).
    left: u16,
    waits: u16,
    /// It is done again when it overflows (`$10C`).
    again: u8,
}

/// Parts of each second.
const PARTS: u8 = 0x7F;
/// The last choices, which are not letters.
const BACK: u8 = 0x2E;
const END: u8 = 0x2F;
/// Where the last letter goes: only an end, or going back.
const LAST: usize = 3;
/// What starts again to be done.
const FIRST_AGAIN: u8 = 0xF0;
const WAITS: u16 = 0x258;
const BUTTONS: u16 = 0x7700;

impl Leaving {
    /// They still can go on for some seconds.
    pub fn counting(side: usize, result: Score) -> Self {
        const SECONDS: u8 = 9;
        Self { side, result, state: State::Counts { seconds: SECONDS, parts: PARTS, is_odd: true } }
    }

    /// They write their name, if they are among the best.
    pub fn writing(side: usize, result: Score) -> Self {
        Self { side, result, state: State::Starts }
    }

    /// Whether they can still go on.
    pub fn is_counting(&self) -> bool {
        matches!(self.state, State::Counts { .. })
    }

    /// Who they had.
    pub fn player(&self) -> Character {
        self.result.player
    }

    /// Whether there is nothing else to see.
    pub fn is_over(&self) -> bool {
        self.state == State::Gone
    }

    /// Goes on for a step, with the buttons that are held and those that are new. During an ending nobody is told that it is over.
    pub fn step(
        &mut self,
        program: &Memory,
        records: &mut Records,
        [held, new]: [u16; 2],
        is_ending: bool,
    ) -> Result<Option<[u8; 2]>, DataError> {
        const BLINKS: u8 = 0x3C;
        const ENDS: u8 = 0x5A;
        const LAST_STEPS: u8 = 0x1E;
        let is_pressed = new & BUTTONS != 0;
        let mut added = None;
        match &mut self.state {
            State::Counts { seconds, parts, is_odd } => {
                if is_pressed {
                    if *seconds == 0 {
                        (*parts, *is_odd) = (1, false);
                    } else {
                        *seconds -= 1;
                        (*parts, *is_odd) = (PARTS, true);
                    }
                }
                if *is_odd {
                    *is_odd = false;
                } else {
                    *is_odd = true;
                    *parts -= 1;
                    if *parts == 0 {
                        *parts = PARTS;
                        match seconds.checked_sub(1) {
                            Some(left) => *seconds = left,
                            None => self.state = State::Starts,
                        }
                    }
                }
            }
            State::Starts => {
                let Score { player, has_kick_colors, score, beaten } = self.result;
                let places = records.add(player, has_kick_colors, score, beaten);
                added = Some(places);
                self.state = if places.iter().all(|one| usize::from(*one) > Records::SEEN) {
                    State::Ends(ENDS)
                } else {
                    State::Writes(Initials::new(places))
                };
            }
            State::Writes(initials) => {
                initials.step(held);
                if initials.is_over() {
                    initials.name = checked(program, initials.name)?;
                    for (is_beaten, place) in [false, true].into_iter().zip(initials.places) {
                        let which = Which { is_beaten, style: self.result.player.style };
                        records.write(which, place, initials.name);
                    }
                    self.state = State::Blinks(initials.clone(), BLINKS);
                }
            }
            State::Blinks(_, 0) => self.state = State::Ends(ENDS),
            State::Blinks(_, left) => *left -= 1,
            State::Ends(_) if is_ending => {}
            State::Ends(0) => self.state = State::Gone,
            State::Ends(left) => {
                *left -= 1;
                if is_pressed {
                    *left = (*left).min(LAST_STEPS);
                }
            }
            State::Gone => {}
        }
        Ok(added)
    }

    /// Somebody else has taken a place of the same tables: who was not better goes after them.
    pub fn make_room(&mut self, places: [u8; 2], player: Character) {
        let (State::Writes(initials) | State::Blinks(initials, _)) = &mut self.state else {
            return;
        };
        if player.style == self.result.player.style {
            for (own, new) in initials.places.iter_mut().zip(places) {
                *own += u8::from(*own >= new);
            }
        }
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory, is_ending: bool) -> Result<Vec<Object>, DataError> {
        const DIGITS: u16 = 0x76F5;
        const DIGITS_AT: [u16; 2] = [0xBC, 0x194];
        match &self.state {
            State::Counts { seconds, .. } => {
                let mut objects = words(program, self.side, asks::GOES_ON)?;
                objects.push(letter(DIGITS_AT[self.side], DIGITS + u16::from(*seconds)));
                Ok(objects)
            }
            State::Writes(initials) => initials.list(program, self.side),
            State::Blinks(initials, left) if left & 1 == 0 => initials.list(program, self.side),
            State::Ends(_) if !is_ending => words(program, self.side, asks::OVER),
            _ => Ok(Vec::new()),
        }
    }
}

fn letter(x: u16, code: u16) -> Object {
    const TOP: u16 = 0x2010;
    const PALETTE: u16 = 0x1F;
    Object { x: x | OVER_ALL, y: TOP, code, attributes: PALETTE }
}

/// Some names are changed (`0x88A6`).
fn checked(program: &Memory, mut name: [u8; 4]) -> Result<[u8; 4], DataError> {
    const NAMES: u32 = 0x8A3C;
    const COUNT: u32 = 0x20;
    for one in &mut name {
        if *one >= BACK {
            *one = NO_LETTER;
        }
    }
    let own = u32::from_be_bytes(name);
    for at in (NAMES..).step_by(8).take(COUNT as usize) {
        if long(program, at)? == own {
            return Ok(long(program, at + 4)?.to_be_bytes());
        }
    }
    Ok(name)
}

impl Initials {
    fn new(places: [u8; 2]) -> Self {
        const LASTS: u16 = 0x960;
        Self { places, name: FIRST_NAME, at: 0, left: LASTS, waits: WAITS, again: FIRST_AGAIN }
    }

    fn is_over(&self) -> bool {
        self.at > LAST || self.left == 0 || self.waits == 0
    }

    fn step(&mut self, held: u16) {
        self.act(held);
        if self.at <= LAST {
            self.left -= 1;
            self.waits -= 1;
        }
    }

    /// What is held is done at once, and then again each so many steps (`0x87CE`).
    fn act(&mut self, held: u16) {
        const AGAIN: u8 = 0x10;
        const NEXT: u16 = 1;
        const PREVIOUS: u16 = 2;
        const NOT_YET: u8 = 0x30;
        if held == 0 {
            self.again = FIRST_AGAIN;
            return;
        }
        self.waits = WAITS;
        let is_done;
        (self.again, is_done) = self.again.overflowing_add(AGAIN);
        if !is_done {
            return;
        }
        let at = self.at;
        let own = &mut self.name[at];
        if held & BUTTONS != 0 {
            match *own {
                END => {
                    self.name[at..].fill(NO_LETTER);
                    self.at = LAST + 1;
                }
                BACK => {
                    *own = if at == LAST { NO_LETTER } else { NOT_YET };
                    self.at = at.saturating_sub(1);
                    if at == 0 {
                        *own = BACK;
                    }
                }
                letter => {
                    self.name[at + 1] = if at + 1 == LAST { END } else { letter };
                    self.at += 1;
                }
            }
        } else if held & PREVIOUS != 0 {
            *own = own.checked_sub(1).unwrap_or(END);
            if at == LAST && *own < BACK {
                *own = END;
            }
        } else if held & NEXT != 0 {
            *own += 1;
            if *own > END {
                *own = if at == LAST { BACK } else { 0 };
            }
        }
    }

    fn list(&self, program: &Memory, side: usize) -> Result<Vec<Object>, DataError> {
        const PLACES: u32 = 0x88F4;
        const LETTERS: u32 = 0x896C;
        const PLACE_AT: [u16; 2] = [0x60, 0x150];
        const NAME_AT: [u16; 2] = [0x80, 0x170];
        const NARROW: u16 = 0xD;
        const WIDE: u16 = 0x10;
        const NEVER: u8 = 0xA;
        /// What comes after a number with only one digit.
        const AFTER: u16 = 0x33F;
        let place = self.places[0].min(self.places[1]);
        let code = |at| Ok::<_, DataError>(ADDED_TILES + word(program, at)?);
        let digits = PLACES + 4 * u32::from(place);
        let mut codes = alloc::vec![code(digits)?, code(digits + 2)?];
        let has_two = place >= NEVER;
        if has_two {
            codes.push(ADDED_TILES + AFTER);
        }
        let mut x = PLACE_AT[side];
        let mut objects = Vec::new();
        for code in codes {
            objects.push(letter(x, code));
            x += NARROW;
        }
        let mut x = NAME_AT[side] + if has_two { NARROW } else { 0 };
        for own in self.name {
            objects.push(letter(x, code(LETTERS + 4 * u32::from(own))?));
            x += WIDE;
        }
        Ok(objects)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BUTTON: u16 = 0x100;
    const LEFT: u16 = 2;
    const RIGHT: u16 = 1;

    fn press(initials: &mut Initials, held: u16, times: usize) {
        for _ in 0..times {
            initials.step(held);
            initials.step(0);
        }
    }

    #[test]
    fn a_name_has_three_letters_and_an_end() {
        let mut initials = Initials::new([1, 29]);
        press(&mut initials, RIGHT, 9);
        press(&mut initials, BUTTON, 1);
        press(&mut initials, LEFT, 9);
        press(&mut initials, BUTTON, 2);
        assert_eq!((initials.name, initials.at), ([9, 0, 0, END], 3));
        // There it can only go back or end.
        press(&mut initials, LEFT, 1);
        assert_eq!(initials.name[3], BACK);
        press(&mut initials, LEFT, 1);
        assert!(!initials.is_over());
        press(&mut initials, BUTTON, 1);
        assert_eq!((initials.name, initials.is_over()), ([9, 0, 0, NO_LETTER], true));
    }

    #[test]
    fn it_goes_back() {
        let mut initials = Initials::new([1, 1]);
        press(&mut initials, BUTTON, 3);
        press(&mut initials, LEFT, 1);
        press(&mut initials, BUTTON, 1);
        assert_eq!((initials.name[3], initials.at), (NO_LETTER, 2));
    }

    #[test]
    fn it_does_not_wait_for_ever() {
        let mut initials = Initials::new([1, 1]);
        for _ in 0..WAITS {
            assert!(!initials.is_over());
            initials.step(0);
        }
        assert!(initials.is_over());
        // What is held is done again.
        let mut initials = Initials::new([1, 1]);
        for _ in 0..33 {
            initials.step(RIGHT);
        }
        assert_eq!(initials.name[0], 3);
    }
}
