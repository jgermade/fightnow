//! What the ROM says of each character: animations, boxes and colors.

use super::fight::Strike;
use crate::{
    DataError,
    palette::{Rgb, decode_color},
    rom::Memory,
};
use alloc::vec::Vec;

/// The characters have these numbers (`$102` of a player). A few of them are only another way of playing
/// with one of the others.
pub const CHARACTERS: u8 = 32;

/// Tables with an address for each character: the lists of boxes of each style (`0x2AD26`), which boxes each frame has,
/// what else it does, and the lists of animations (`0x2FC4A`).
const BOXES: u32 = 0xD_D012;
const FRAME_BOXES: u32 = 0xD_D092;
const FRAME_ACTIONS: u32 = 0xD_D112;
const ANIMATIONS: u32 = 0xD_D412;
/// The part of the graphics that each one has (`0x2FC84`), which is among the code.
const PARTS: u32 = Memory::encrypted(0x2_FC94);
/// Their colors, from this same address (`0x1F95C`): five palettes for each set, and two sets for each style.
const COLORS: u32 = 0x32_C094;
const COLORS_BYTES: u32 = 5 * 32;
/// See [`Character::half_width`], [`Character::walk`] and [`Character::jump`].
const HALF_WIDTHS: u32 = 0xD_CAD2;
const WALKS: u32 = 0xD_D492;
const JUMPS_START: u32 = 0xD_D792;
/// See [`Character::stun_limit`] and [`Character::guard_size`].
const STUN_LIMITS: u32 = 0xD_F912;
const GUARD_SIZES: u32 = 0xD_F932;

/// The part of the graphics of a character, or of some other things that come after them (`0x2FC88`).
pub(super) fn part(program: &Memory, number: u8) -> Result<u16, DataError> {
    word(program, PARTS + 2 * u32::from(number))
}

pub(super) fn byte(program: &Memory, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

pub(super) fn word(program: &Memory, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

pub(super) fn long(program: &Memory, address: u32) -> Result<u32, DataError> {
    program.u32(address).ok_or(DataError { address })
}

/// The way of playing that is chosen with the character (`$132`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// The usual one, with three levels.
    A,
    /// Simple and strong.
    X,
    /// With shadows that repeat the moves.
    V,
}

impl Style {
    /// All of them, in the order that the tables of animations and boxes have.
    pub const ALL: [Self; 3] = [Self::A, Self::X, Self::V];

    /// The place of its colors, whose order is another one.
    pub(super) fn colors(self) -> u32 {
        match self {
            Self::X => 0,
            Self::A => 1,
            Self::V => 2,
        }
    }
}

/// The side that the player asks for, from where the character looks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Way {
    /// None.
    #[default]
    None,
    /// To where they look.
    Forward,
    /// Away from it.
    Back,
    /// None of them, as before they walk or jump for the first time.
    Unknown,
}

/// A speed and what is added to it in every step, with 16 bits of fraction.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Motion {
    /// To the side.
    pub x: i32,
    /// Upwards.
    pub y: i32,
    /// What is added to `x`.
    pub more_x: i32,
    /// What is added to `y`.
    pub more_y: i32,
}

/// The lists of animations of a character.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum List {
    /// Moving, being hit and everything else (`$2B0`).
    Common,
    /// What is only of this character (`$2B8`).
    Own,
    /// `$2B4`.
    Third,
    /// `$2BC`.
    Fourth,
}

impl List {
    /// All of them, in the order of the ROM.
    pub const ALL: [Self; 4] = [Self::Common, Self::Own, Self::Third, Self::Fourth];
}

/// Those of all the styles of a character.
const LISTS: usize = Style::ALL.len() * List::ALL.len();

/// One frame of an animation, which has 20 bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frame {
    /// Where it is.
    pub address: u32,
    /// How many steps it is seen.
    pub steps: u8,
    /// How far they step, with some of the blows (`$34`).
    pub stride: i8,
    /// Something that depends on the animation, such as which one comes after it (`$35`).
    pub mark: u8,
    /// The top bit: it goes to another address after it. The next one: the animation ends.
    pub flags: u8,
    /// Address of its [sprite](super::sprite::Sprite).
    pub sprite: u32,
    /// Its boxes, as a place in the list that the character has.
    pub boxes: u8,
    /// Its attack, or zero.
    pub attack: u8,
    /// What else it does, as a place in another list of the character.
    pub action: u8,
    /// How far over its feet it touches the floor, when it comes down.
    pub rise: u8,
    /// Whether somebody can guard with it, and how: see [`Strike`].
    pub guard: u8,
}

/// Bytes of a [`Frame`].
const FRAME_BYTES: u32 = 0x14;
const JUMPS: u8 = 0x80;
const ENDS: u8 = 0x40;

impl Frame {
    /// Reads the one that is at an address.
    pub fn read(program: &Memory, address: u32) -> Result<Self, DataError> {
        let bytes: [u8; 14] = program.bytes(address).ok_or(DataError { address })?;
        let [steps, flags, stride, mark, a, b, c, d, boxes, attack, action, rise, _, guard] = bytes;
        let sprite = u32::from_be_bytes([a, b, c, d]);
        Ok(Self {
            address,
            steps,
            stride: stride as i8,
            mark,
            flags,
            sprite,
            boxes,
            attack,
            action,
            rise,
            guard,
        })
    }

    /// The address of the next one, unless this is the last one (`0x2A7E2`).
    pub fn next(&self, program: &Memory) -> Result<Option<u32>, DataError> {
        let after = self.address + FRAME_BYTES;
        Ok(match self.flags {
            0 => Some(after),
            flags if flags & JUMPS != 0 => Some(long(program, after)?),
            flags if flags & ENDS != 0 => None,
            _ => Some(after),
        })
    }
}

/// A box: its center from the feet, the vertical one upwards, and half of its size.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Area {
    /// In front, where the character looks.
    pub x: i16,
    /// Upwards.
    pub y: i16,
    /// Half of the width.
    pub width: u16,
    /// Half of the height.
    pub height: u16,
}

impl Area {
    pub(super) fn read(program: &Memory, address: u32) -> Result<Self, DataError> {
        let [x, y] = [address, address + 2].map(|at| word(program, at));
        let [width, height] = [address + 4, address + 6].map(|at| word(program, at));
        Ok(Self { x: x? as i16, y: y? as i16, width: width?, height: height? })
    }
}

/// The boxes of a frame.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Boxes {
    /// Where the character can be hit: head, body and legs.
    pub weak: [Option<Area>; 3],
    /// It pushes the other one.
    pub push: Option<Area>,
    /// It hits.
    pub attack: Option<Area>,
}

/// Where one of the lists of boxes starts. It can be before the place that says it.
fn list_at(program: &Memory, lists: u32, index: u32) -> Result<u32, DataError> {
    Ok(lists.wrapping_add_signed(i32::from(word(program, lists + 2 * index)? as i16)))
}

/// A character with a style.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Character {
    /// Their number.
    pub index: u8,
    /// Their style.
    pub style: Style,
    /// *Vega* has lost his claw, so his boxes are others.
    pub is_bare: bool,
}

impl Character {
    fn entry(self, program: &Memory, table: u32) -> Result<u32, DataError> {
        long(program, table + 4 * u32::from(self.index))
    }

    /// Where the animations of a list start, in their places. Some places do not have any.
    pub fn animations(self, program: &Memory, list: List) -> Result<Vec<Option<u32>>, DataError> {
        let read_all = |index| {
            let table = Self { index, ..self }.entry(program, ANIMATIONS)?;
            (0..LISTS as u32).map(|i| long(program, table + 4 * i)).collect::<Result<Vec<_>, _>>()
        };
        let mut lists = read_all(self.index)?;
        // Those of two characters can be together.
        let all = (0..CHARACTERS).map(read_all).collect::<Result<Vec<_>, _>>()?.concat();
        let wanted = lists[List::ALL.len() * self.style as usize + list as usize];
        lists.sort_unstable();
        // Nothing says how many there are: a list ends where the next one of anybody starts, or the first animation
        // of any of them.
        let mut known = Vec::new();
        let mut animations = Vec::new();
        for start in lists {
            let ends = all.iter().chain(&known).copied();
            let mut end = ends.filter(|end| *end > start).min().unwrap_or(u32::MAX);
            animations.clear();
            for at in (start..).step_by(2) {
                if at >= end {
                    break;
                }
                // It can also be before the list.
                let offset = i32::from(word(program, at)? as i16);
                let animation = (offset != 0).then_some(start.wrapping_add_signed(offset));
                animations.push(animation);
                end = animation.filter(|one| (start..end).contains(one)).unwrap_or(end);
            }
            if start == wanted {
                break;
            }
            known.extend(animations.iter().flatten());
        }
        Ok(animations)
    }

    /// The first frame of one of the animations of a list.
    pub fn first_frame(self, program: &Memory, list: List, index: u8) -> Result<Frame, DataError> {
        let start = self.list(program, list)?;
        let offset = i32::from(word(program, start + 2 * u32::from(index))? as i16);
        Frame::read(program, start.wrapping_add_signed(offset))
    }

    /// Half of the width that they take at the edges of the view (`$A6`).
    pub fn half_width(self, program: &Memory) -> Result<i16, DataError> {
        Ok(word(program, HALF_WIDTHS + 2 * u32::from(self.index))? as i16)
    }

    /// How fast they walk to a side, in the direction that they look.
    pub fn walk(self, program: &Memory, way: Way) -> Result<i32, DataError> {
        let table = WALKS + 0x100 * self.motion();
        let at = table + 8 * u32::from(self.index) + if way == Way::Back { 4 } else { 0 };
        Ok(long(program, at)? as i32)
    }

    /// How they start a jump. The table also has a fourth one, which is equal to the first one in Ryu and not used yet.
    pub fn jump(self, program: &Memory, way: Way) -> Result<Motion, DataError> {
        let place = match way {
            Way::None | Way::Unknown => 0,
            Way::Forward => 0x20,
            Way::Back => 0x30,
        };
        let at = JUMPS_START + 0x800 * self.motion() + 0x40 * u32::from(self.index) + place;
        let [x, y, more_x, more_y] = [at, at + 4, at + 8, at + 12].map(|at| long(program, at));
        Ok(Motion { x: x? as i32, y: y? as i32, more_x: more_x? as i32, more_y: more_y? as i32 })
    }

    /// The place of the style in the tables of speeds (`0x2BE6A`), which is not that of the others.
    fn motion(self) -> u32 {
        match self.style {
            Style::A => 0,
            Style::V => 1,
            Style::X => 2,
        }
    }

    /// The boxes of a frame.
    pub fn boxes(self, program: &Memory, frame: &Frame) -> Result<Boxes, DataError> {
        let lists = self.box_lists(program)?;
        // Zero means that there is none.
        let area = |list: u32, index: u8, bytes: u32| {
            let start = list_at(program, lists, list)?;
            let at = start + bytes * u32::from(index);
            (index != 0).then(|| Area::read(program, at)).transpose()
        };
        let which = self.entry(program, FRAME_BOXES)? + 4 * u32::from(frame.boxes);
        let [head, body, legs, push] = long(program, which)?.to_be_bytes();
        Ok(Boxes {
            weak: [area(0, head, 8)?, area(1, body, 8)?, area(2, legs, 8)?],
            push: area(3, push, 8)?,
            attack: area(4, frame.attack, Strike::BYTES)?,
        })
    }

    /// The box of the attack of a frame, for who may have to guard. The game takes the number of the box with a sign
    /// here, so that some of them are read from before the list.
    pub(super) fn feared(self, program: &Memory, frame: &Frame) -> Result<Option<Area>, DataError> {
        let lists = self.box_lists(program)?;
        let start = list_at(program, lists, 4)?;
        let offset = Strike::BYTES as i32 * i32::from(frame.attack as i8);
        (offset != 0).then(|| Area::read(program, start.wrapping_add_signed(offset))).transpose()
    }

    /// Where the lists of the boxes are.
    pub(super) fn box_lists(self, program: &Memory) -> Result<u32, DataError> {
        const BARE: u32 = 0x13_E498;
        if self.is_bare {
            return Ok(BARE);
        }
        long(program, self.entry(program, BOXES)? + 4 * self.style as u32)
    }

    /// The attack of a frame.
    pub fn strike(self, program: &Memory, frame: &Frame) -> Result<Option<Strike>, DataError> {
        (frame.attack != 0).then(|| self.strike_at(program, frame.attack)).transpose()
    }

    /// One of the attacks that they have, which can also be a way to hold or to throw.
    pub(super) fn strike_at(self, program: &Memory, index: u8) -> Result<Strike, DataError> {
        let lists = self.box_lists(program)?;
        let start = list_at(program, lists, 4)?;
        Strike::read(program, start + Strike::BYTES * u32::from(index))
    }

    /// For how many steps one of the usual blows can be stopped by a special move, and by one that needs the meter
    /// (`0x2A718`).
    pub(super) fn stops_for(self, program: &Memory, index: u8) -> Result<[u8; 2], DataError> {
        const LISTS: u32 = 0xD_CB12;
        let lists = self.entry(program, LISTS)?;
        let row = match self.style {
            Style::X => 0,
            Style::A => 1,
            Style::V => 2,
        };
        let at = lists + u32::from(word(program, lists + 2 * row)?) + 2 * u32::from(index);
        Ok([byte(program, at)?, byte(program, at + 1)?])
    }

    /// Where one of the lists of animations is.
    pub(super) fn list(self, program: &Memory, list: List) -> Result<u32, DataError> {
        let lists = self.entry(program, ANIMATIONS)? + 16 * self.style as u32;
        long(program, lists + 4 * list as u32)
    }

    /// How much they can take before they are dizzy (`0x24596`).
    pub fn stun_limit(self, program: &Memory) -> Result<u8, DataError> {
        byte(program, STUN_LIMITS + u32::from(self.index))
    }

    /// How much their guard can stop at first.
    pub fn guard_size(self, program: &Memory) -> Result<u8, DataError> {
        const CODY: u8 = 27;
        let more = match self.style {
            Style::X => 8,
            Style::V if self.index == CODY => -0x18,
            Style::A | Style::V => -8,
        };
        Ok(byte(program, GUARD_SIZES + u32::from(self.index))?.wrapping_add_signed(more))
    }

    /// What a frame does besides being seen: four bytes, of which the third one is the number of a sound.
    pub fn action(self, program: &Memory, frame: &Frame) -> Result<[u8; 4], DataError> {
        let address = self.entry(program, FRAME_ACTIONS)? + 4 * u32::from(frame.action);
        Ok(long(program, address)?.to_be_bytes())
    }

    /// The part of the graphics that their sprites use, as [`Sprite::compose`](super::sprite::Sprite::compose) takes it.
    pub fn part(self, program: &Memory) -> Result<u16, DataError> {
        part(program, self.index)
    }

    /// Where their [palettes](Self::colors) are.
    pub(crate) fn colors_at(self, program: &Memory, with_kick: bool) -> Result<u32, DataError> {
        let set = 2 * self.style.colors() + u32::from(with_kick);
        let offset = word(program, COLORS + 2 * u32::from(self.index))?;
        Ok(COLORS + u32::from(offset) + COLORS_BYTES * set)
    }

    /// Their five palettes. There are two sets of them for each style: with a punch and with a kick.
    pub fn colors(self, program: &Memory, with_kick: bool) -> Result<[[Rgb; 16]; 5], DataError> {
        let start = self.colors_at(program, with_kick)?;
        let mut palettes = [[[0; 3]; 16]; 5];
        let addresses = (start..).step_by(2);
        for (color, address) in palettes.as_flattened_mut().iter_mut().zip(addresses) {
            // They are stored without brightness.
            *color = decode_color(word(program, address)? | 0xF000);
        }
        Ok(palettes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rom::Memory;
    use alloc::vec;

    #[test]
    fn a_list_ends_where_something_else_starts() {
        let mut data = vec![0; ANIMATIONS as usize + 4 * usize::from(CHARACTERS)];
        // The lists of the styles, and then two of them. The second one ends where an animation of the first one is.
        for table in data[ANIMATIONS as usize..].chunks_exact_mut(4) {
            table[3] = 0x10;
        }
        for (i, start) in [0x40_u32, 0x46, 0x46, 0x46].repeat(3).into_iter().enumerate() {
            data[0x10 + 4 * i..][..4].copy_from_slice(&start.to_be_bytes());
        }
        data[0x40..0x4C].copy_from_slice(&[0, 0x0C, 0, 0, 0, 0x20, 0, 0x30, 0, 0, 0, 1]);
        let program = Memory::plain(data);
        let character = Character { index: 0, style: Style::A, is_bare: false };
        let list = |list| character.animations(&program, list).unwrap();
        assert_eq!(list(List::Common), [Some(0x4C), None, Some(0x60)]);
        assert_eq!(list(List::Own), [Some(0x76), None, Some(0x47)]);
    }

    #[test]
    fn a_frame_says_what_comes_after_it() {
        let mut data = vec![0; 0x30];
        data[0..12].copy_from_slice(&[5, 0, 0, 0, 0, 0x14, 0xCB, 0xD0, 1, 2, 3, 0]);
        data[0x14 + 1] = JUMPS;
        data[0x28..0x2C].copy_from_slice(&[0, 0, 0, 0x14]);
        let mut program = Memory::plain(data.clone());
        let first = Frame::read(&program, 0).unwrap();
        assert_eq!((first.steps, first.sprite), (5, 0x14_CBD0));
        assert_eq!((first.boxes, first.attack, first.action), (1, 2, 3));
        assert_eq!(first.next(&program), Ok(Some(0x14)));
        assert_eq!(Frame::read(&program, 0x14).unwrap().next(&program), Ok(Some(0x14)));
        data[0x15] = ENDS;
        program = Memory::plain(data);
        assert_eq!(Frame::read(&program, 0x14).unwrap().next(&program), Ok(None));
        assert_eq!(Frame::read(&program, 0x2F), Err(DataError { address: 0x2F }));
    }
}
