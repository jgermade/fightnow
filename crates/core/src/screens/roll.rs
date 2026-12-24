//! Who made *Super Street Fighter II* (`0x12C36` there), for who has not lost any round: their names go up while
//! everybody comes to one of the sides, and at the end they are all together.

use super::{Moving, names::Names};
use crate::{
    DataError,
    fight::Character,
    game::Match,
    palette::{self, Rgb, SPRITE_PALETTES},
    rom::{Program, Table},
    sound::orders,
    sprite::{Placement, Sprite},
    video::Object,
};
use alloc::vec::Vec;

/// What is heard.
pub(super) const MUSIC: u16 = orders::OWN | 0x3C;

/// The number of the screen that has the colors of the names.
pub(super) const NAMES_COLORS: u32 = 0x14;

/// Frames in which the names go up a pixel.
const RISE: u32 = 2;
/// Frames that they are all together, and those until everything is black.
const TOGETHER: u32 = 0xF0;
const LEAVE: u32 = 64;
/// Frames until they start to be seen.
const DARK: u32 = 2;
/// Frames of each level of the light, when they come and when they leave.
const LEAVE_STEP: u32 = 4;
const FULL_LIGHT: u32 = 15;

/// Those that come: 16 bytes for each one, until a negative position.
const PEOPLE: Table = Table::only_super(0x6_1970);
const PERSON_BYTES: u32 = 16;
/// Their colors.
const COLORS: Table = Table::only_super(0x1_2D5E);
const FIRST_PALETTE: usize = 16;
/// The one of who has the usual palette in the last picture.
const COMMON_COLORS: Table = Table::only_super(0x1_2DFE);
const COMMON_PALETTE: usize = 6;
/// Frames until each one starts to be seen, which depend on their place in the list of objects: every other one goes
/// before who brings it.
const WAITS: [u8; 2] = [1, 2];
/// Frames until the names start to go up.
const NAMES_WAIT: u8 = 5;
/// The highest level of their light, which comes and goes one in each frame.
const BRIGHT: u16 = 12;

/// Those of the last picture, from front to back, and where each one looks, their palettes, their poses and their
/// positions.
const TOGETHER_ORDER: [u8; 16] = [0, 13, 12, 1, 14, 3, 4, 5, 7, 8, 9, 10, 11, 15, 2, 6];
const TOGETHER_FLIPS: Table = Table::encrypted(0x6_179A);
const TOGETHER_PALETTES: Table = Table::encrypted(0x6_17AA);
const TOGETHER_POSES: Table = Table::encrypted(0x6_17CA);
const TOGETHER_AT: Table = Table::encrypted(0x6_184A);

/// Where something is in the list of poses of a character: action, entry and pose.
fn look(program: &Program, who: u8, pose: (u16, u16, u16)) -> Result<Moving, DataError> {
    let character = Match::character(who).unwrap_or(crate::fight::RYU);
    Moving::new(program, Character::pose_at(&character, program, pose)?)
}

struct Person {
    number: u32,
    at: (i16, i16),
    flip: u8,
    /// Whose colors they have.
    palette: u16,
    look: Moving,
    /// How many poses they change, if they do not go on.
    poses: u8,
    changed: u8,
    /// Frames that each one of the animation takes.
    slowness: u8,
    slow: u8,
    /// Frames until the next one comes, and until this one goes away.
    next: u8,
    stays: u8,
    bright: u16,
    /// Frames until they start.
    waits: u8,
}

impl Person {
    fn new(program: &Program, number: u32) -> Result<Option<Self>, DataError> {
        let address = program.at(PEOPLE) + PERSON_BYTES * number;
        let raw = program.bytes::<16>(address).ok_or(DataError { address })?;
        let word = |at: usize| u16::from_be_bytes([raw[at], raw[at + 1]]);
        if raw[0] >= 0x80 {
            return Ok(None);
        }
        Ok(Some(Self {
            number,
            at: (word(0) as i16, word(2) as i16),
            flip: raw[5],
            palette: raw[4].into(),
            look: look(program, raw[4], (word(8), word(6), word(10)))?,
            poses: raw[12],
            changed: 0,
            slowness: raw[13],
            slow: raw[13],
            next: raw[14],
            stays: raw[15],
            bright: 0,
            waits: WAITS[number as usize % 2],
        }))
    }

    /// Advances a frame. Returns whether the next one comes.
    fn step(&mut self, program: &Program) -> Result<bool, DataError> {
        if self.waits > 0 {
            self.waits -= 1;
            return Ok(false);
        }
        let mut comes = false;
        if self.stays > 0 {
            if self.next > 0 {
                self.next -= 1;
                comes = self.next == 0;
            }
            self.stays -= 1;
            self.bright = (self.bright + 1).min(BRIGHT);
        } else {
            self.bright = self.bright.saturating_sub(1);
        }
        if self.poses >= 0x80 || self.poses != self.changed {
            self.slow -= 1;
            if self.slow == 0 {
                self.slow = self.slowness;
                let before = self.look.timer;
                self.look.step(program)?;
                self.changed = self.changed.wrapping_add(u8::from(before == 1));
            }
        }
        Ok(comes)
    }

    fn is_gone(&self) -> bool {
        self.stays == 0 && self.bright == 0
    }
}

pub(super) struct Roll {
    wait: u8,
    names: Names,
    people: Vec<Person>,
    /// They have all come.
    is_empty: bool,
    /// Frames since they are together.
    together: Option<u32>,
}

impl Roll {
    pub fn new(program: &Program) -> Result<Self, DataError> {
        Ok(Self {
            wait: NAMES_WAIT,
            names: Names::new(program, RISE),
            people: Person::new(program, 0)?.into_iter().collect(),
            is_empty: false,
            together: None,
        })
    }

    /// Everybody is there.
    pub fn starts_last(&self) -> bool {
        self.together == Some(0)
    }

    pub fn light(&self) -> Option<u32> {
        let gone = self.together.unwrap_or(0).saturating_sub(TOGETHER);
        FULL_LIGHT.checked_sub(gone.div_ceil(LEAVE_STEP))
    }

    /// Advances a frame. Returns whether it has ended.
    pub fn step(&mut self, program: &Program) -> Result<bool, DataError> {
        if let Some(time) = &mut self.together {
            *time += 1;
            return Ok(*time >= TOGETHER + LEAVE);
        }
        if self.is_empty && self.names.is_over() {
            self.together = Some(0);
            return Ok(false);
        }
        if self.wait > 0 {
            self.wait -= 1;
        } else {
            self.names.step(program)?;
        }
        let mut next = None;
        for person in &mut self.people {
            if person.step(program)? {
                next = Some(person.number + 1);
            }
        }
        self.people.retain(|person| !person.is_gone());
        if let Some(number) = next {
            match Person::new(program, number)? {
                Some(person) => self.people.push(person),
                None => self.is_empty = true,
            }
        }
        Ok(false)
    }

    /// The colors of the sprites, which change with those that come.
    pub fn colors(
        &self,
        program: &Program,
        colors: &mut [[Rgb; 16]; SPRITE_PALETTES],
    ) -> Result<(), DataError> {
        let first = program.at(COLORS);
        if let Some(time) = self.together {
            let brightness = (1 + time / LEAVE_STEP).min(FULL_LIGHT) << 12;
            for (place, address) in (FIRST_PALETTE..SPRITE_PALETTES).zip((first..).step_by(32)) {
                colors[place] = palette::read_with(program, address, brightness as u16)?;
            }
            let address = program.at(COMMON_COLORS);
            colors[COMMON_PALETTE] = palette::read_with(program, address, brightness as u16)?;
            return Ok(());
        }
        for person in &self.people {
            let place = usize::from(person.palette);
            let address = first + 32 * u32::from(person.palette);
            colors[FIRST_PALETTE + place] =
                palette::read_with(program, address, person.bright << 12)?;
        }
        Ok(())
    }

    pub fn list(&self, program: &Program) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        let mut draw = |look: &Moving, at, flip, palette| -> Result<(), DataError> {
            let placement = Placement { flip, palette, ..Placement::screen(at, (0, 0)) };
            let sprite = Sprite::read(program, look.pose.sprite)?;
            objects.extend(sprite.compose(&look.pose, &placement));
            Ok(())
        };
        if self.together.is_none() {
            for person in self.people.iter().filter(|person| person.bright > 0) {
                let palette = FIRST_PALETTE as u16 + person.palette;
                draw(&person.look, person.at, person.flip, Some(palette))?;
            }
            return Ok(objects);
        }
        if self.together.is_some_and(|time| time < DARK) {
            return Ok(objects);
        }
        for who in TOGETHER_ORDER {
            let index = u32::from(who);
            let value = |table: Table, at: u32| {
                let address = program.at(table) + at;
                program.u16(address).ok_or(DataError { address })
            };
            let pose = |at| value(TOGETHER_POSES, 8 * index + at);
            let look = look(program, who, (pose(0)?, pose(2)?, pose(4)?))?;
            let at = [0, 2].map(|at| value(TOGETHER_AT, 4 * index + at));
            let [x, y] = at;
            let palette = value(TOGETHER_PALETTES, 2 * index)?;
            let address = program.at(TOGETHER_FLIPS) + index;
            let flip = program.u8(address).ok_or(DataError { address })?;
            draw(&look, (x? as i16, y? as i16), flip, Some(palette).filter(|one| *one != 0))?;
        }
        Ok(objects)
    }

    /// What the names have in a pixel of the screen.
    pub fn pixel(&self, graphics: &[u8], colors: &[[Rgb; 16]], x: usize, y: usize) -> Option<Rgb> {
        self.names.pixel(graphics, colors, x, y)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// Somebody who calls the next one after 4 frames and stays 20, and nobody else.
    fn program() -> Program {
        let mut data = vec![0; 0x20_0000];
        let person = [0, 0x40, 0, 0x30, 0, 1, 0, 0, 0, 0, 0, 0, 0xFF, 1, 4, 20];
        data[0x6_1970..][..16].copy_from_slice(&person);
        data[0x6_1980] = 0x80;
        Program::super_game(data)
    }

    #[test]
    fn people_come_and_go_with_their_light() {
        let program = program();
        let mut one = Person::new(&program, 0).unwrap().unwrap();
        assert_eq!((one.at, one.flip, one.bright), ((0x40, 0x30), 1, 0));
        assert!(Person::new(&program, 1).unwrap().is_none());
        // It waits a frame, and the next one comes four later.
        let came = (0..20).position(|_| one.step(&program).unwrap());
        assert_eq!((came, one.bright), (Some(4), 4));
        (0..16).for_each(|_| assert!(!one.step(&program).unwrap()));
        assert_eq!((one.stays, one.bright), (0, BRIGHT));
        for left in (0..BRIGHT).rev() {
            assert!(!one.is_gone());
            one.step(&program).unwrap();
            assert_eq!(one.bright, left);
        }
        assert!(one.is_gone());
    }

    #[test]
    fn everybody_is_together_after_the_names() {
        let program = program();
        let mut roll = Roll::new(&program).unwrap();
        // There are no names here.
        let came = (0..60).position(|_| {
            roll.step(&program).unwrap();
            roll.starts_last()
        });
        assert!(came.is_some() && roll.is_empty);
        assert_eq!(roll.light(), Some(FULL_LIGHT));
        // Nobody is seen at once.
        assert!(roll.list(&program).unwrap().is_empty());
        let frames = (1..).find(|_| roll.step(&program).unwrap());
        assert_eq!(frames, Some(TOGETHER + LEAVE));
        assert_eq!(roll.light(), None);
    }
}
