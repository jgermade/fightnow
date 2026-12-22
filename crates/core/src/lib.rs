//! Platform-independent core of the engine.
//!
//! This crate does no I/O: callers hand it the bytes of the user's ROM set. It is `no_std`
//! so that the compiler enforces that.
#![no_std]

extern crate alloc;

pub mod checksum;
pub mod inflate;
pub mod rom;
pub mod zip;
