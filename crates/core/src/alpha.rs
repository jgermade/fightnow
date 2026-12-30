//! *Street Fighter Alpha 3*, which has its own engine. For now, only what its ROM set holds.
//!
//! ROM addresses here are those of MAME's set `sfa3`. The tables of `sfa3u` are in the same places.

pub mod character;
pub mod fight;
pub mod game;
pub mod hud;
pub mod ladder;
pub mod picture;
pub mod rank;
pub mod records;

pub mod scene;
pub mod score;
pub mod screens;
pub mod secret;
pub mod signs;
mod sound;
pub mod sprite;
pub mod stage;

use crate::{
    DataError,
    rom::{Contents, Kind, Memory, RomError},
    sound::track::Track,
};
use alloc::{string::String, sync::Arc, vec::Vec};
use core::fmt;

/// The versions of the game that can be read. Both of them have the same characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Version {
    /// `sfa3` in MAME.
    World,
    /// `sfa3u` in MAME.
    Usa,
}

impl Version {
    /// Both of them.
    pub const ALL: [Self; 2] = [Self::World, Self::Usa];
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::World => "`sfa3` set (Street Fighter Alpha 3, Euro 980904)",
            Self::Usa => "`sfa3u` set (Street Fighter Alpha 3, USA 980904)",
        })
    }
}

/// The number of the music of the stage of a character.
pub(crate) fn music(program: &Memory, index: u8) -> Result<u16, DataError> {
    let owner = character::Character { index, style: character::Style::A, is_bare: false };
    Ok(sound::orders::music(program, owner)?.sounds[1])
}

/// A complete ROM set.
#[derive(Clone, PartialEq, Eq)]
pub struct AlphaSet {
    /// Which one it is.
    pub version: Version,
    /// Program and data of the 68000, 4 MiB.
    pub program: Memory,
    /// Graphics, 32 MiB, in the byte order that the video hardware reads.
    pub graphics: Vec<u8>,
    /// Z80 sound program, 256 KiB.
    pub sound_program: Vec<u8>,
    /// Samples of the QSound chip, 8 MiB.
    pub samples: Vec<u8>,
    /// Music that a [mod](crate::mods) brings, and the orders whose place it takes.
    pub tracks: Vec<(u8, Arc<Track>)>,
}

impl AlphaSet {
    /// Reads a set from the bytes of a zip file.
    pub fn from_zip(data: &[u8]) -> Result<Self, RomError> {
        Self::from_zip_with(data, &[])
    }

    /// The same, with the keys that could be missing in the file.
    pub fn from_zip_with(data: &[u8], keys: &[Vec<u8>]) -> Result<Self, RomError> {
        Self::new(Contents::from_zip(data, keys)?)
    }

    /// Reads a set from loose files, given as name and contents.
    pub fn from_files(files: &[(String, Vec<u8>)]) -> Result<Self, RomError> {
        Self::new(Contents::from_files(files)?)
    }

    fn new(contents: Contents) -> Result<Self, RomError> {
        let Contents { kind, memory: program, graphics, sound_program, samples } = contents;
        let Kind::Alpha(version) = kind else { return Err(RomError::Another(kind)) };
        Ok(Self { version, program, graphics, sound_program, samples, tracks: Vec::new() })
    }
}
