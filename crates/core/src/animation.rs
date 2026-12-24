//! Animations: chains of poses, and the table that says which one each action uses.

use crate::{
    DataError,
    rom::{Program, Table},
};
use alloc::vec::Vec;

/// Set in [`Pose::flags`] when the pose is the last one of its chain. A pointer to the pose
/// that follows comes right after it in the ROM.
const LAST: u16 = 0x8000;
pub(crate) const POSE_SIZE: u32 = 0x18;
/// Offsets from here to the pose of each shadow.
const SHADOWS: Table = Table(0x7_C020);

/// One step of an animation, 24 bytes in the ROM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pose {
    /// Where the pose is.
    pub address: u32,
    /// Frames it is shown for.
    pub duration: u16,
    /// Bit 15 marks the end of the chain. The rest are read by the game rules.
    pub flags: u16,
    /// Address of the [sprite](crate::sprite::Sprite).
    pub sprite: u32,
    /// Index of each kind of box, in the order of [`BoxKind`](crate::boxes::BoxKind).
    /// Zero means that there is no box.
    pub boxes: [u8; 6],
    /// Extra flips: bit 0 horizontal, bit 1 vertical.
    pub flip: u8,
    /// Added to the vertical offset of the sprite when `flip` is not zero.
    pub flip_offset: u8,
    /// Number of its [shadow](Self::shadow). Zero means that there is none.
    pub shadow_index: u8,
    /// How somebody is held during a throw: entry of the table at `0x9392C`.
    pub hold: u8,
    /// The player with the highest number is drawn over the other one.
    pub front: u8,
    /// How the pose guards: 0 not at all, 1 standing and 2 crouching.
    pub guard: u8,
    /// Hits and falls treat the pose as crouching.
    pub crouched: bool,
    /// Entry of the table of extra damage for hits on the fourth box. *Champion Edition* has none.
    pub weakness: u8,
    /// The computer stops guarding.
    pub ends_guard: bool,
    /// How the computer sees it as an attack. Above 0x7F it is not one.
    pub threat: u8,
}

impl Pose {
    /// Reads the pose at an address.
    pub fn read(program: &Program, address: u32) -> Result<Self, DataError> {
        let raw = program.bytes::<{ POSE_SIZE as usize }>(address).ok_or(DataError { address })?;
        let word = |at: usize| u16::from_be_bytes([raw[at], raw[at + 1]]);
        Ok(Self {
            address,
            duration: word(0),
            flags: word(2),
            sprite: u32::from(word(4)) << 16 | u32::from(word(6)),
            boxes: [raw[8], raw[9], raw[10], raw[11], raw[12], raw[13]],
            flip: raw[0x13] & 3,
            flip_offset: raw[0x14],
            shadow_index: if program.is_super() { raw[0x0E] } else { raw[0x0E] & 0x7F },
            hold: raw[0x10],
            front: raw[0x0F],
            guard: raw[0x11],
            crouched: raw[0x12] != 0,
            weakness: if program.is_champion() { 0 } else { raw[0x15] },
            ends_guard: raw[0x16] != 0,
            threat: raw[0x17],
        })
    }

    /// The shadow on the floor, which is another sprite (`0x7BFCE`).
    pub fn shadow(&self, program: &Program) -> Result<Option<Self>, DataError> {
        if self.shadow_index == 0 {
            return Ok(None);
        }
        let address = program.at(SHADOWS) + 2 * u32::from(self.shadow_index);
        let offset = program.u16(address).ok_or(DataError { address })?;
        Self::read(program, program.at(SHADOWS) + u32::from(offset)).map(Some)
    }

    /// Address of the pose shown after this one.
    pub fn next(&self, program: &Program) -> Result<u32, DataError> {
        let following = self.address + POSE_SIZE;
        if self.flags & LAST == 0 {
            return Ok(following);
        }
        program.u32(following).ok_or(DataError { address: following })
    }
}

/// A chain of poses that ends in a loop, possibly of a single pose.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Animation {
    /// The poses in order.
    pub poses: Vec<Pose>,
    /// Index of the pose shown after the last one.
    pub loop_start: usize,
}

impl Animation {
    /// Follows the chain that starts at an address.
    pub fn read(program: &Program, address: u32) -> Result<Self, DataError> {
        let mut poses: Vec<Pose> = Vec::new();
        let mut next = address;
        loop {
            if let Some(loop_start) = poses.iter().position(|pose| pose.address == next) {
                return Ok(Self { poses, loop_start });
            }
            let pose = Pose::read(program, next)?;
            next = pose.next(program)?;
            poses.push(pose);
        }
    }
}

/// Two-level table with the animations of a character: action, then variant.
///
/// The first level holds word offsets from the table to the list of each action. A list
/// holds word offsets from itself to the first pose of each variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionTable {
    address: Table,
    actions: u32,
    end: Table,
}

/// Ryu's animations. The table is used by the code at `0x76BE6`.
pub const RYU: ActionTable =
    ActionTable { address: Table(0x7_6BF6), actions: 43, end: Table(0x7_6D80) };

impl ActionTable {
    /// Address of the first pose of every variant of every action.
    pub fn read(&self, program: &Program) -> Result<Vec<Vec<u32>>, DataError> {
        let word = |address| program.u16(address).ok_or(DataError { address });
        let start = program.at(self.address);
        let lists: Vec<u32> = (0..self.actions)
            .map(|i| Ok(start + u32::from(word(start + 2 * i)?)))
            .collect::<Result<_, DataError>>()?;
        lists
            .iter()
            .map(|&list| {
                // Lists have no length: each one reaches up to the next, and one of them is
                // padded with a zero.
                let end = lists
                    .iter()
                    .copied()
                    .filter(|&l| l > list)
                    .min()
                    .unwrap_or_else(|| program.at(self.end));
                let mut variants = Vec::new();
                for address in (list..end).step_by(2) {
                    match word(address)? {
                        0 => break,
                        offset => variants.push(list + u32::from(offset)),
                    }
                }
                Ok(variants)
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn pose_bytes(duration: u16, last: bool) -> Vec<u8> {
        let mut raw = vec![0; POSE_SIZE as usize];
        raw[..2].copy_from_slice(&duration.to_be_bytes());
        raw[2] = if last { 0x80 } else { 0 };
        raw
    }

    #[test]
    fn reads_the_fields_of_a_pose() {
        let program = Program::new((0..32).collect());
        let pose = Pose::read(&program, 1).unwrap();
        assert_eq!((pose.duration, pose.flags, pose.sprite), (0x0102, 0x0304, 0x0506_0708));
        assert_eq!(pose.boxes, [9, 10, 11, 12, 13, 14]);
        assert_eq!((pose.flip, pose.flip_offset), (0x14 & 3, 0x15));
        assert_eq!(Pose::read(&program, 9), Err(DataError { address: 9 }));
    }

    #[test]
    fn follows_the_chain_until_it_repeats() {
        let mut data = pose_bytes(3, false);
        data.extend(pose_bytes(4, false));
        data.extend(pose_bytes(5, true));
        data.extend(24u32.to_be_bytes());
        let program = Program::new(data);
        let animation = Animation::read(&program, 0).unwrap();
        assert_eq!(animation.poses.iter().map(|p| p.duration).collect::<Vec<_>>(), [3, 4, 5]);
        assert_eq!(animation.loop_start, 1);
    }

    #[test]
    fn a_chain_that_leaves_the_rom_is_an_error() {
        assert_eq!(
            Animation::read(&Program::new(pose_bytes(1, false)), 0),
            Err(DataError { address: 24 })
        );
    }

    #[test]
    fn lists_end_at_the_next_one_or_at_the_padding() {
        let words = [6u16, 12, 6, 100, 200, 0, 50];
        let program = Program::new(words.iter().flat_map(|w| w.to_be_bytes()).collect());
        let table = ActionTable { address: Table(0), actions: 3, end: Table(14) };
        assert_eq!(table.read(&program).unwrap(), [vec![106, 206], vec![62], vec![106, 206]]);
    }
}
