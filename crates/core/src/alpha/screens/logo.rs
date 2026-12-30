//! The two logos that are seen before the title (`0x413A` and `0x4298`).

use super::{BRIGHT, Backdrop, backdrop::put_plain_colors};
use crate::{DataError, alpha::sound::orders, rom::Memory, sound::second::Order};
use alloc::vec::Vec;

/// Which one is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Whose {
    /// That of the sound.
    Sound,
    /// That of the makers.
    Makers,
}

/// The screen.
#[derive(Clone)]
pub struct Logo {
    whose: Whose,
    backdrop: Backdrop,
    steps: u16,
    says: Vec<Order>,
}

/// Steps that it takes to be seen, and to be hidden again.
const FADES: u16 = 0xF;
/// Those that go by until it starts to wait.
const COMES: u16 = FADES + 2;

impl Logo {
    /// One of them.
    pub fn new(program: &Memory, whose: Whose) -> Result<Self, DataError> {
        let backdrop = Backdrop::logo(program, whose)?;
        Ok(Self { whose, backdrop, steps: 0, says: Vec::new() })
    }

    /// When it starts to be hidden.
    fn end(&self) -> u16 {
        COMES
            + match self.whose {
                Whose::Sound => 0xC0,
                Whose::Makers => 0x80,
            }
    }

    /// Which one it is.
    pub fn whose(&self) -> Whose {
        self.whose
    }

    /// Whether it is not seen any more.
    pub fn is_over(&self) -> bool {
        self.steps > self.end() + FADES
    }

    /// What is seen.
    pub fn backdrop(&self) -> &Backdrop {
        &self.backdrop
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step.
    pub fn step(&mut self) {
        const SOUND: u16 = 0x2F;
        self.steps += 1;
        if self.steps == COMES && self.whose == Whose::Sound {
            self.says.push(orders::track(SOUND));
        }
    }

    /// Puts all its colors.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const BEHIND: usize = 16 * 96;
        let light = self.steps.min((self.end() + FADES).saturating_sub(self.steps)).min(FADES);
        put_plain_colors(program, colors)?;
        colors[BEHIND] = 0;
        for color in colors {
            *color = *color & !BRIGHT | light << 12;
        }
        Ok(())
    }
}
