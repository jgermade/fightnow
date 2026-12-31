//! Platform-independent core of the engine.
//!
//! This crate does no I/O: callers hand it the bytes of the user's ROM set. It is `no_std`
//! so that the compiler enforces that.
//!
//! ROM addresses in the documentation are those of MAME's set `sf2`, as the 68000 sees them.
#![no_std]

extern crate alloc;

pub mod alpha;
pub mod animation;
pub mod any;
mod between;
pub mod boxes;
pub mod checksum;
mod edges;
pub mod fight;
pub mod game;
pub mod hud;
pub mod inflate;
pub mod ladder;
mod mesh;
pub mod mods;
pub mod palette;
pub mod png;
mod ranking;
pub mod rng;
pub mod rom;
pub mod scene;
pub mod screens;
pub mod smooth;
pub mod sound;
pub mod sprite;
pub mod stage;
pub mod training;
pub mod video;
pub mod zip;

use core::fmt;

/// The ROM does not hold what the engine expects at this address.
///
/// It cannot happen with a set accepted by [`rom::RomSet`] and addresses taken from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DataError {
    /// Where the unexpected data is.
    pub address: u32,
}

impl fmt::Display for DataError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "unexpected game data at {:#08x}", self.address)
    }
}

impl core::error::Error for DataError {}
