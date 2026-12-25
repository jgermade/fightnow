//! Looks for the motions of the stick and buttons that the special moves need (`0x2D5EA` to `0x2E0FC`).
//!
//! Each one goes on a bit with every step, and has some time for that, which is partly random. The names are those that
//! players use: the numbers are the directions as in the keypad of somebody who looks to the right, and `P` and `K` are
//! punches and kicks.

use super::Random;
use crate::{DataError, alpha::character::Style, rom::Memory};

/// What a player does with the controls in a step, with a bit for each thing. In the low byte there is the stick:
/// back, forward, down and up. In the high one, the buttons.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Input {
    /// What is held, where back is away from the other one.
    pub held: u16,
    /// The same, but back is where they do not look.
    pub held_by_look: u16,
    /// What has just been pressed, also by where they look.
    pub pressed: u16,
    /// What is not held any more.
    pub released: u16,
    /// The stick as it is: right, left, down and up.
    pub raw: u16,
}

impl Input {
    /// What has just been pressed, or not held any more. Both can do a special move.
    pub fn moved(self) -> u16 {
        self.pressed | self.released
    }

    fn stick(self) -> u16 {
        self.held & STICK
    }
}

const STICK: u16 = 0xF;
const BUTTONS: u16 = 0x7700;
const PUNCHES: u16 = 0x700;
const KICKS: u16 = 0x7000;
/// The last direction of a motion has it.
const LAST: u16 = 0x10;

/// A motion. Most of them have a list in the program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Motion {
    /// Some directions, and a button.
    Way(u32),
    /// Some things that have to be pressed one after the other, each one in its own step.
    Presses(u32),
    /// The same, but nothing else can be pressed at the same time.
    Exact(u32),
    /// Some directions and the start button.
    Start(u32),
    /// All the directions, to any side and from any one, a few times.
    Circle(u32),
    /// A direction for a while, and then others.
    Charge(u32),
    /// Some buttons for a while, until they are not held.
    Keep(u32),
    /// The same direction twice.
    Twice(u16),
    /// The same button many times.
    Fast(u32),
    /// These buttons.
    All(u16),
    /// This button while crouched.
    Low(u16),
}

macro_rules! motions {
    ($($name:ident = $kind:ident($at:expr);)*) => {
        $(pub(super) const $name: Motion = Motion::$kind($at);)*
    };
}

motions! {
    P236 = Way(0x2_E104);
    K236 = Way(0x2_E10C);
    P214 = Way(0x2_E114);
    K214 = Way(0x2_E11C);
    P623 = Way(0x2_E124);
    K623 = Way(0x2_E12C);
    P421 = Way(0x2_E134);
    K421 = Way(0x2_E13C);
    P632 = Way(0x2_E144);
    P412 = Way(0x2_E14C);
    K412 = Way(0x2_E154);
    P1236 = Way(0x2_E164);
    P1239 = Way(0x2_E16E);
    P2369 = Way(0x2_E178);
    K2369 = Way(0x2_E182);
    P41236 = Way(0x2_E18C);
    K41236 = Way(0x2_E198);
    P63214 = Way(0x2_E1A4);
    K63214 = Way(0x2_E1B0);
    ALL_623 = Way(0x2_E1BC);
    ALL_421 = Way(0x2_E1C4);
    P23623 = Way(0x2_E1CC);
    K23623 = Way(0x2_E1D8);
    ANY_23623 = Way(0x2_E1E4);
    P21421 = Way(0x2_E1F0);
    K21421 = Way(0x2_E1FC);
    P236236 = Way(0x2_E208);
    P214214 = Way(0x2_E216);
    P632143214 = Way(0x2_E224);
    P412361236 = Way(0x2_E238);
    DOWN_UP = Presses(0x2_E24C);
    PUNCHES_AND_KICK = Exact(0x2_E250);
    START_236 = Start(0x2_E25A);
    START_214 = Start(0x2_E260);
    START_236236 = Start(0x2_E266);
    START_214214 = Start(0x2_E272);
    P_CIRCLE = Circle(0x2_E27E);
    P_CIRCLES = Circle(0x2_E282);
    K_CIRCLE = Circle(0x2_E286);
    ANY_CIRCLE = Circle(0x2_E28A);
    P28 = Charge(0x2_E28E);
    K28 = Charge(0x2_E296);
    P46 = Charge(0x2_E29E);
    K46 = Charge(0x2_E2A6);
    P43 = Charge(0x2_E2AE);
    K43 = Charge(0x2_E2B6);
    K16 = Charge(0x2_E2BE);
    P4646 = Charge(0x2_E2C6);
    K4646 = Charge(0x2_E2D2);
    ANY_4646 = Charge(0x2_E2DE);
    K1319 = Charge(0x2_E2F6);
    KEEP_WEAK_AND_MEDIUM_PUNCH = Keep(0x2_E302);
    KEEP_WEAK_AND_STRONG_PUNCH = Keep(0x2_E304);
    KEEP_MEDIUM_AND_STRONG_PUNCH = Keep(0x2_E306);
    KEEP_PUNCHES = Keep(0x2_E308);
    KEEP_WEAK_AND_MEDIUM_KICK = Keep(0x2_E30A);
    KEEP_WEAK_AND_STRONG_KICK = Keep(0x2_E30C);
    KEEP_MEDIUM_AND_STRONG_KICK = Keep(0x2_E30E);
    KEEP_KICKS = Keep(0x2_E310);
    FORWARD_TWICE = Twice(2);
    P_FAST = Fast(0x2_E312);
    K_FAST = Fast(0x2_E31A);
    ALL_PUNCHES = All(PUNCHES);
    ALL_KICKS = All(KICKS);
    LOW_MEDIUM_KICK = Low(0x2000);
}

/// How far a motion is, with the bytes that the original has for it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Progress(pub [u8; 8]);

/// Where each number is.
const PART: usize = 0;
const PLACE: usize = 1;
const COUNT: usize = 2;
const SIDE: usize = 3;
const TIME: usize = 4;
/// The directions are by where they look, and not by where the other one is.
const BY_LOOK: usize = 7;

/// What the looks need to know.
pub(super) struct Eye<'a> {
    pub program: &'a Memory,
    pub random: &'a mut Random,
    pub input: Input,
    pub style: Style,
    /// Style V is active.
    pub has_shadows: bool,
}

impl Eye<'_> {
    /// The time for the next direction, which depends on the style.
    fn time(&mut self) -> Result<u8, DataError> {
        const TIMES: u32 = Memory::encrypted(0x2_DE9C);
        let row = match self.style {
            Style::X => 0,
            Style::A => 1,
            Style::V => 2,
        };
        self.byte(TIMES + 32 * row + u32::from(self.random.0 as u8 & 0x1F))
    }

    /// The time for the next button.
    fn time_to_press(&mut self) -> Result<u8, DataError> {
        const TIMES: u32 = Memory::encrypted(0x2_DF14);
        self.byte(TIMES + u32::from(self.random.0 as u8 & 0x1F))
    }

    fn byte(&self, address: u32) -> Result<u8, DataError> {
        self.program.u8(address).ok_or(DataError { address })
    }

    fn word(&self, address: u32) -> Result<u16, DataError> {
        self.program.u16(address).ok_or(DataError { address })
    }
}

impl Motion {
    /// Whether it needs to know what they did before.
    pub(super) fn has_progress(self) -> bool {
        !matches!(self, Self::All(_) | Self::Low(_))
    }
}

impl Progress {
    /// Counts the directions by where they look (`$7`).
    pub(super) fn by_look(&mut self) {
        self.0[BY_LOOK] = 1;
    }

    /// It is as if they looked for it again and again, until there is no time.
    pub(super) fn forget(&mut self) {
        self.0[PART] = 0;
        self.0[TIME] = 0;
    }

    /// Goes on for a step. Says whether it is complete.
    pub(super) fn look(&mut self, motion: Motion, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        let is_done = match motion {
            Motion::Way(list) => self.way(list, eye)?,
            Motion::Presses(list) => self.presses(list, eye)?,
            Motion::Exact(list) => self.exact(list, eye)?,
            Motion::Start(list) => self.start(list, eye)?,
            Motion::Circle(list) => self.circle(list, eye)?,
            Motion::Charge(list) => self.charge(list, eye)?,
            Motion::Keep(list) => self.keep(list, eye)?,
            Motion::Twice(way) => self.twice(way, eye)?,
            // The rest do not have a progress of their own.
            Motion::Fast(list) => return self.fast(list, eye),
            Motion::All(buttons) => return Ok(eye.input.moved() & buttons == buttons),
            Motion::Low(button) => {
                const DOWN: u16 = 4;
                return Ok(eye.input.held_by_look & DOWN != 0 && eye.input.pressed & button != 0);
            }
        };
        self.0[BY_LOOK] = 0;
        Ok(is_done)
    }

    fn give_up(&mut self) -> bool {
        self.0[PART] = 0;
        false
    }

    /// The time goes on. Says whether there is none left.
    fn is_late(&mut self) -> bool {
        self.0[TIME] = self.0[TIME].wrapping_sub(1);
        self.0[TIME] == 0
    }

    fn next_part(&mut self) {
        self.0[PART] += 2;
    }

    /// What the list has now.
    fn wanted(&self, list: u32, eye: &Eye<'_>) -> Result<u16, DataError> {
        eye.word(list + u32::from(self.0[PLACE]))
    }

    fn go_on(&mut self, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        self.0[PLACE] = self.0[PLACE].wrapping_add(2);
        self.wait(eye)
    }

    fn wait(&mut self, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        eye.random.roll();
        self.0[TIME] = eye.time()?;
        Ok(false)
    }

    fn go_on_to_press(&mut self, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        self.0[PLACE] = self.0[PLACE].wrapping_add(2);
        eye.random.roll();
        self.0[TIME] = eye.time_to_press()?;
        Ok(false)
    }

    /// `0x2D7E6`.
    fn way(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        match self.0[PART] {
            0 => {
                self.0[PLACE] = 0;
                let wanted = self.wanted(list, eye)?;
                if eye.input.stick() != wanted & STICK {
                    return Ok(self.give_up());
                }
                self.next_part();
                if wanted & LAST == 0 {
                    return self.go_on(eye);
                }
                self.next_part();
                self.go_on(eye)?;
            }
            2 => {
                if self.is_late() {
                    return Ok(self.give_up());
                }
                let wanted = self.wanted(list, eye)?;
                let input = eye.input;
                let held = if self.0[BY_LOOK] != 0 { input.held_by_look } else { input.held };
                if held & STICK != wanted & STICK {
                    return Ok(false);
                }
                if wanted & LAST == 0 {
                    return self.go_on(eye);
                }
                self.next_part();
                self.go_on(eye)?;
            }
            _ => {}
        }
        if self.is_late() {
            return Ok(self.give_up());
        }
        Ok(is_asked(self.wanted(list, eye)?, eye.input.moved()))
    }

    /// `0x2D900`.
    fn presses(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        const ANY: u16 = 0x80;
        const ALL: u16 = BUTTONS | STICK;
        let is_first = self.0[PART] == 0;
        if is_first {
            self.0[PLACE] = 0;
        } else if self.is_late() {
            return Ok(self.give_up());
        }
        let wanted = self.wanted(list, eye)?;
        let input = eye.input;
        if !is_first && (input.pressed & ALL == 0 || wanted & ANY != 0) {
            if input.pressed & wanted & ALL == 0 {
                return Ok(false);
            }
        } else if input.pressed & wanted & ALL == 0
            || wanted & ANY == 0 && input.held_by_look & ALL != wanted & ALL
        {
            return Ok(self.give_up());
        }
        if is_first {
            self.next_part();
        }
        if wanted & LAST != 0 { Ok(true) } else { self.go_on_to_press(eye) }
    }

    /// `0x2D998`.
    fn exact(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        const ALL: u16 = BUTTONS | STICK;
        let is_first = self.0[PART] == 0;
        if is_first {
            self.0[PLACE] = 0;
        } else if self.is_late() {
            return Ok(self.give_up());
        }
        let wanted = self.wanted(list, eye)?;
        if is_first {
            if eye.input.pressed & wanted & ALL == 0 {
                return Ok(self.give_up());
            }
            self.next_part();
        } else if eye.input.pressed != wanted & ALL {
            return Ok(false);
        }
        if wanted & LAST != 0 { Ok(true) } else { self.go_on_to_press(eye) }
    }

    /// `0x2D9F8`.
    fn start(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        const START: u16 = 0x8000;
        if self.0[PART] < 4 {
            let is_first = self.0[PART] == 0;
            if is_first {
                self.0[PLACE] = 0;
            } else if self.is_late() {
                return Ok(self.give_up());
            }
            let wanted = self.wanted(list, eye)?;
            if eye.input.stick() != wanted & STICK {
                return Ok(if is_first { self.give_up() } else { false });
            }
            if is_first {
                self.next_part();
            }
            if wanted & LAST == 0 {
                return self.go_on(eye);
            }
            self.next_part();
            self.go_on(eye)?;
        }
        if self.is_late() {
            return Ok(self.give_up());
        }
        Ok(eye.input.moved() & START != 0)
    }

    /// `0x2DA84`.
    fn circle(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        /// Up, left, down and right.
        const WAYS: [u16; 4] = [8, 2, 4, 1];
        let way = |place: u8| WAYS[usize::from(place & 3)];
        let raw = eye.input.raw & STICK;
        if self.0[PART] == 0 {
            let Some(place) = WAYS.iter().position(|one| *one == raw) else {
                return Ok(self.give_up());
            };
            self.next_part();
            self.0[COUNT] = eye.byte(list + 1)?;
            self.0[PLACE] = place as u8;
            return self.wait(eye);
        }
        if self.is_late() {
            return Ok(self.give_up());
        }
        let place = self.0[PLACE];
        match self.0[PART] {
            2 => {
                let side = if raw == way(place.wrapping_add(1)) {
                    1
                } else if raw == way(place.wrapping_sub(1)) {
                    0xFF
                } else {
                    return Ok(false);
                };
                self.next_part();
                self.0[COUNT] = self.0[COUNT].wrapping_sub(1);
                self.0[SIDE] = side;
                self.0[PLACE] = place.wrapping_add(side) & 3;
                self.wait(eye)
            }
            part @ (4 | 6) => {
                let place = place.wrapping_add(self.0[SIDE]) & 3;
                if raw != way(place) {
                    return Ok(false);
                }
                if part == 4 {
                    self.0[COUNT] = self.0[COUNT].wrapping_sub(1);
                    if self.0[COUNT] == 0 {
                        self.next_part();
                    }
                    self.0[PLACE] = place;
                    return self.wait(eye);
                }
                self.next_part();
                self.wait(eye)?;
                self.end_circle(list, eye, true)
            }
            _ => self.end_circle(list, eye, false),
        }
    }

    fn end_circle(&mut self, list: u32, eye: &Eye<'_>, goes_on: bool) -> Result<bool, DataError> {
        if goes_on && self.is_late() {
            return Ok(self.give_up());
        }
        Ok(eye.input.moved() & eye.word(list + 2)? & BUTTONS != 0)
    }

    /// `0x2DBBA`.
    fn charge(&mut self, list: u32, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        /// Any direction that has it.
        const ANY: u16 = 0x80;
        /// For how long they keep it with style V active.
        const SOON: u8 = 6;
        let stick = eye.input.stick();
        let is_there = |wanted: u16| {
            let way = wanted & STICK;
            if wanted & ANY != 0 { stick & way != 0 } else { stick == way }
        };
        if self.0[PART] == 0 {
            self.next_part();
            self.0[TIME] = if eye.has_shadows { SOON } else { eye.word(list)? as u8 };
        }
        if self.0[PART] == 6 && self.is_late() {
            return Ok(self.give_up());
        }
        match self.0[PART] {
            2 => {
                if !is_there(eye.word(list + 2)?) {
                    return Ok(self.give_up());
                }
                if self.is_late() {
                    self.next_part();
                    self.0[PLACE] = 2;
                }
                return Ok(false);
            }
            4 => {
                if is_there(eye.word(list + 2)?) {
                    return Ok(false);
                }
                self.next_part();
                self.go_on(eye)?;
            }
            _ => {}
        }
        if self.0[PART] == 6 {
            let wanted = self.wanted(list, eye)?;
            if !is_there(wanted) {
                return Ok(false);
            }
            if wanted & LAST == 0 {
                return self.go_on(eye);
            }
            self.next_part();
            self.0[PLACE] += 2;
            self.0[TIME] = 0xA;
            self.0[COUNT] = 6;
        }
        // The later the button, the weaker it has to be.
        if self.is_late() {
            self.0[COUNT] = self.0[COUNT].wrapping_sub(2);
            if self.0[COUNT] == 0 {
                return Ok(self.give_up());
            }
            self.0[TIME] = 2;
        }
        let moved = eye.input.moved() & self.wanted(list, eye)? & BUTTONS;
        let strength = match moved {
            0 => return Ok(false),
            moved if moved & 0x1100 != 0 => 2,
            moved if moved & 0x2200 != 0 => 4,
            _ => 6,
        };
        Ok(strength <= self.0[COUNT])
    }

    /// How strong a blow is after keeping the buttons until now. It is more than for others (`0x2DF62`).
    pub(super) fn kept(&self) -> u8 {
        const LEAST: [u16; 4] = [0x79, 0xF1, 0x1E1, 0x3C1];
        let count = u16::from_be_bytes([self.0[COUNT], self.0[COUNT + 1]]);
        2 * LEAST.iter().filter(|least| count >= **least).count() as u8
    }

    /// `0x2DCFE`.
    fn keep(&mut self, list: u32, eye: &Eye<'_>) -> Result<bool, DataError> {
        const SHORTEST: u8 = 0x20;
        let wanted = eye.word(list)? & BUTTONS;
        let is_held = eye.input.held & wanted == wanted;
        let part = self.0[PART];
        let count = u16::from_be_bytes([self.0[COUNT], self.0[COUNT + 1]]);
        let mut set = |count: u16| {
            [self.0[COUNT], self.0[COUNT + 1]] = count.to_be_bytes();
        };
        match part {
            0 | 2 if !is_held => return Ok(self.give_up()),
            0 => {
                set(0);
                self.0[TIME] = SHORTEST;
                self.next_part();
            }
            2 => {
                set(count + 1);
                if self.is_late() {
                    self.next_part();
                }
            }
            _ if is_held => set(count.wrapping_add(1)),
            _ => {
                set(0);
                self.0[PART] = 0;
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// `0x2DD80`.
    fn twice(&mut self, way: u16, eye: &mut Eye<'_>) -> Result<bool, DataError> {
        let pressed = eye.input.pressed & STICK;
        if self.0[PART] == 0 {
            if pressed & way == 0 {
                return Ok(self.give_up());
            }
            self.next_part();
            return self.wait(eye);
        }
        if self.is_late() {
            return Ok(self.give_up());
        }
        let now = if self.0[PART] == 2 { eye.input.held_by_look & STICK } else { pressed };
        if self.0[PART] == 2 {
            return if now == 0 {
                self.next_part();
                self.wait(eye)
            } else if now & way != 0 {
                Ok(false)
            } else {
                Ok(self.give_up())
            };
        }
        Ok(if now == 0 {
            false
        } else if now & way != 0 {
            true
        } else {
            self.give_up()
        })
    }

    /// `0x2DDDC`. It counts the times that each button has been pressed, from the strong ones to the weak ones.
    fn fast(&mut self, list: u32, eye: &Eye<'_>) -> Result<bool, DataError> {
        if self.0[PART] == 0 {
            self.next_part();
            for at in [2, 4, 6] {
                [self.0[at], self.0[at + 1]] = [1, 0];
            }
        }
        let wanted = eye.word(list)?;
        for (at, buttons) in [(6, 0x4400), (4, 0x2200), (2, 0x1100)] {
            let [time, times] = [0, 1].map(|one| eye.byte(list + at as u32 + one));
            let (time, times) = (time?, times?);
            if eye.input.pressed & wanted & buttons == 0 {
                self.0[at] = self.0[at].wrapping_sub(1);
                if self.0[at] == 0 {
                    [self.0[at], self.0[at + 1]] = [time, 0];
                }
                continue;
            }
            self.0[at] = time;
            self.0[at + 1] = self.0[at + 1].wrapping_add(1);
            if times <= self.0[at + 1] {
                self.0[at + 1] = times;
                return Ok(true);
            }
        }
        Ok(false)
    }
}

/// Whether the buttons are those at the end of a list.
fn is_asked(wanted: u16, moved: u16) -> bool {
    /// A punch and a kick of the same strength.
    const BOTH: u16 = 0x60;
    /// All of them.
    const ALL: u16 = 0x40;
    if wanted & BOTH == BOTH {
        return (moved & KICKS) >> 4 & moved & PUNCHES != 0;
    }
    let moved = moved & wanted & BUTTONS;
    if wanted & ALL == 0 {
        return moved != 0;
    }
    wanted & 0x800 != 0 && moved & PUNCHES == PUNCHES
        || wanted & 0x8000 != 0 && moved & KICKS == KICKS
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    const LIST: u32 = 0x100;
    const PUNCH: u16 = 0x100;
    const KICK: u16 = 0x1000;

    /// A program with a list, where there are always ten steps for the next thing.
    fn program(list: &[u16]) -> Memory {
        let mut data: Vec<u8> = vec![0; 0x3_0000];
        data[0x2_DE9C..0x2_DE9C + 96].fill(10);
        data[0x2_DF14..0x2_DF14 + 32].fill(10);
        for (at, word) in list.iter().enumerate() {
            let at = LIST as usize + 2 * at;
            data[at..at + 2].copy_from_slice(&word.to_be_bytes());
        }
        Memory::plain(data)
    }

    /// Whether a motion is complete at the end of some steps, each one with what is held.
    fn plays(program: &Memory, motion: Motion, held: &[u16]) -> bool {
        let mut progress = Progress::default();
        let mut random = Random(1);
        let mut before = 0;
        let mut is_done = false;
        for &held in held {
            assert!(!is_done, "it is complete before the end");
            let input = Input {
                held,
                held_by_look: held,
                pressed: held & !before,
                released: before & !held,
                raw: held & STICK,
            };
            let mut eye =
                Eye { program, random: &mut random, input, style: Style::A, has_shadows: false };
            is_done = progress.look(motion, &mut eye).unwrap();
            before = held;
        }
        is_done
    }

    const DOWN: u16 = 4;
    const FORWARD: u16 = 2;
    const BACK: u16 = 1;

    #[test]
    fn a_way_needs_its_directions_in_order_and_a_button() {
        let program = program(&[DOWN, DOWN | FORWARD, FORWARD | LAST, PUNCHES]);
        let ways = [DOWN, DOWN | FORWARD, FORWARD];
        assert!(plays(&program, Motion::Way(LIST), &[ways[0], ways[1], ways[2], PUNCH]));
        assert!(plays(&program, Motion::Way(LIST), &[ways[0], ways[1], ways[2] | PUNCH]));
        assert!(!plays(&program, Motion::Way(LIST), &[ways[0], ways[1], ways[2], KICK]));
        assert!(!plays(&program, Motion::Way(LIST), &[ways[0], ways[2], PUNCH]));
        let late: Vec<u16> = ways.into_iter().chain([0; 12]).chain([PUNCH]).collect();
        assert!(!plays(&program, Motion::Way(LIST), &late));
    }

    #[test]
    fn a_button_that_is_not_held_any_more_also_counts() {
        let program = program(&[FORWARD | LAST, PUNCHES]);
        // It was pressed before.
        assert!(plays(&program, Motion::Way(LIST), &[PUNCH, FORWARD]));
    }

    #[test]
    fn a_charge_needs_time() {
        let program = program(&[5, BACK | 0x80, FORWARD | LAST, PUNCHES]);
        let play = |steps: usize| {
            let held: Vec<u16> =
                core::iter::repeat_n(BACK, steps).chain([FORWARD, PUNCH]).collect();
            plays(&program, Motion::Charge(LIST), &held)
        };
        assert!(!play(3));
        assert!(play(6));
        assert!(play(40));
    }

    #[test]
    fn a_circle_goes_to_any_side() {
        let program = program(&[2, PUNCHES]);
        let [up, down, left, right] = [8, 4, 2, 1];
        for ways in [[up, left, down, right], [down, right, up, left], [left, up, right, down]] {
            let held = [ways[0], ways[1], ways[2], ways[3] | PUNCH];
            assert!(plays(&program, Motion::Circle(LIST), &held));
        }
        assert!(!plays(&program, Motion::Circle(LIST), &[up, left, up, right | PUNCH]));
    }

    #[test]
    fn some_buttons_have_to_be_held() {
        let program = program(&[0x300]);
        let play = |steps: usize| {
            let held: Vec<u16> = core::iter::repeat_n(0x300, steps).chain([0]).collect();
            plays(&program, Motion::Keep(LIST), &held)
        };
        assert!(!play(10));
        assert!(play(0x22));
    }

    #[test]
    fn a_direction_twice_has_to_be_left_between() {
        let program = program(&[]);
        assert!(plays(&program, Motion::Twice(FORWARD), &[FORWARD, 0, FORWARD]));
        assert!(!plays(&program, Motion::Twice(FORWARD), &[FORWARD, FORWARD, FORWARD]));
        assert!(!plays(&program, Motion::Twice(FORWARD), &[FORWARD, 0, 0, BACK]));
    }

    #[test]
    fn a_button_can_be_pressed_many_times() {
        let program = program(&[0xF00, 0xF05, 0xC05, 0x905]);
        let held = [PUNCH, 0, PUNCH, 0, PUNCH, 0, PUNCH, 0, PUNCH];
        assert!(plays(&program, Motion::Fast(LIST), &held));
        assert!(!plays(&program, Motion::Fast(LIST), &held[2..]));
    }

    #[test]
    fn what_is_asked_can_be_all_the_buttons_or_a_pair() {
        assert!(is_asked(0xFF40, PUNCHES) && is_asked(0xFF40, KICKS));
        assert!(!is_asked(0xFF40, 0x300) && !is_asked(0xF40, KICKS));
        assert!(is_asked(0x60, 0x1100) && !is_asked(0x60, 0x2100));
    }
}
