//! What there is around the fights: what comes before them, and what who wins says.
//!
//! They are made of a few things that move over a stage or over nothing, some texts that are written letter by letter, and
//! what covers one screen before the next one.

mod around;
mod asks;
mod backdrop;
mod body;
mod choose;
mod crowned;
mod ending;
mod going_on;
mod leaving;
mod logo;
mod map;
mod opening;
mod piece;
mod prologue;
mod quote;
mod ranking;
mod talk;
mod text;
mod title;
mod versus;
mod wipe;

pub use asks::{STARTS, SURVIVES, words};
pub use backdrop::Backdrop;
pub use choose::{Choose, Enters};
pub use crowned::Crowned;
pub use ending::{Beaten, Ending, Person, Stand};
pub use going_on::{GoingOn, Over};
pub use leaving::{Leaving, Score};
pub use logo::{Logo, Whose};
pub use map::{Map, Route};
pub use opening::{Opening, Tale};
pub use prologue::Prologue;
pub use quote::{Quote, Won, announce};
pub use ranking::Ranking;
pub use talk::{Moment, Talk};
pub use title::{Title, starts};
pub use versus::{Contender, Versus};
pub use wipe::{Tint, Wipe};
pub(super) use {backdrop::put_plain_colors, wipe::tiles};

use super::character::word;
use crate::{DataError, rom::Memory};

/// The brightness of a color that is seen as it is, and of one that is behind something else.
const BRIGHT: u16 = 0xF000;
const DARK: u16 = 0xA000;

/// Makes some palettes darker (`0xB592`).
fn darken(colors: &mut [u16], palettes: core::ops::Range<usize>) {
    colors[16 * palettes.start..16 * palettes.end]
        .iter_mut()
        .for_each(|color| *color = *color & !BRIGHT | DARK);
}

/// Copies some palettes from the program (`0x1FD9E`).
fn paint(
    program: &Memory,
    colors: &mut [u16],
    to: usize,
    from: u32,
    count: usize,
) -> Result<(), DataError> {
    for (color, at) in colors[16 * to..][..16 * count].iter_mut().zip((from..).step_by(2)) {
        *color = word(program, at)? | BRIGHT;
    }
    Ok(())
}
