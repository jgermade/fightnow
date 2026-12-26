//! What goes after a player while their style V is active: it does what they did some steps before (`0x7BAA8`).

use super::{Flight, SHADOW, Shot, Shots};
use crate::{
    DataError,
    alpha::{
        character::{Frame, byte},
        fight::{
            Action, Player,
            shot::{Cast, Class},
        },
    },
    rom::Memory,
};

/// How a player was in a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::alpha::fight) struct Seen {
    pub(in crate::alpha::fight) frame: u32,
    pub(in crate::alpha::fight) looks_right: bool,
    pub(in crate::alpha::fight) x: i16,
    pub(in crate::alpha::fight) y: i16,
}

/// How they were in the last steps (`0xB220`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::alpha::fight) struct Trail {
    all: [Seen; Trail::LONG],
    /// The last one.
    at: u8,
}

impl Default for Trail {
    fn default() -> Self {
        Self { all: [Seen::default(); Self::LONG], at: 0 }
    }
}

impl Trail {
    const LONG: usize = 128;

    pub(super) fn add(&mut self, player: &Player) {
        self.at = Self::after(self.at);
        self.all[usize::from(self.at)] = Seen {
            frame: player.animation.frame.address,
            looks_right: player.looks_right,
            x: player.column(),
            y: player.row(),
        };
    }

    /// The one after that, or the last one but one if it is none.
    pub(in crate::alpha::fight) fn next(&self, at: Option<u8>) -> u8 {
        at.map_or(self.at, Self::after)
    }

    pub(in crate::alpha::fight) fn get(&self, at: u8) -> Seen {
        self.all[usize::from(at)]
    }

    fn after(at: u8) -> u8 {
        (at + 1) % Self::LONG as u8
    }
}

impl Shots {
    /// The shadow of a player, if there is a place for it.
    pub(in crate::alpha::fight) fn add_shadow(
        &mut self,
        by: &mut Player,
        program: &Memory,
    ) -> Result<(), DataError> {
        const HITS: i16 = 0xFFF;
        let cast = Cast { hits: [HITS; 3], class: Class::Heavy, ..Cast::new(SHADOW, 0, 0) };
        if !self.add_later(by, &cast, 0, 0) {
            return Ok(());
        }
        let side = usize::from(by.side);
        let at = self.trails[side].at;
        if let Some(shot) = self.of(by.side).find(|one| one.kind[0] == SHADOW) {
            shot.is_unseen = true;
            shot.is_free = true;
            shot.goes = at;
            shot.wait = by.shadow_wait;
            shot.boxes = by.character.box_lists(program)?;
        }
        Ok(())
    }
}

impl Shot {
    /// Goes on for a step.
    pub(super) fn go_as_shadow(
        &mut self,
        program: &Memory,
        owner: &Player,
        trail: &Trail,
    ) -> Result<(), DataError> {
        match self.flight {
            Flight::Start => {
                self.flight = Flight::Fly;
                self.follow(program, trail)
            }
            Flight::End(_) => {
                self.is_unseen = false;
                // It goes on only during a super combo that starts then.
                if matches!(owner.action, Action::Special { special, .. } if special.is_super) {
                    return self.follow(program, trail);
                }
                self.flight = Flight::Gone;
                Ok(())
            }
            _ => {
                self.is_unseen = false;
                self.look_for_blow(program)?;
                if owner.shadows.is_none() {
                    self.is_ready = false;
                    self.is_unseen = true;
                    self.flight = Flight::End(false);
                    return Ok(());
                }
                if self.wait != 0 {
                    self.wait -= 1;
                    return Ok(());
                }
                self.follow(program, trail)
            }
        }
    }

    /// Does the next thing that its owner did.
    fn follow(&mut self, program: &Memory, trail: &Trail) -> Result<(), DataError> {
        self.goes = Trail::after(self.goes);
        let Seen { frame, looks_right, x, y } = trail.all[usize::from(self.goes)];
        self.animation.frame = Frame::read(program, frame)?;
        self.looks_right = looks_right;
        self.x = i32::from(x) << 16 | self.x & 0xFFFF;
        self.y = i32::from(y) << 16 | self.y & 0xFFFF;
        Ok(())
    }

    /// Each blow can hit once (`0x7BB90`).
    fn look_for_blow(&mut self, program: &Memory) -> Result<(), DataError> {
        const NUMBER: u32 = 0xE;
        self.is_ready = false;
        if self.animation.frame.attack == 0 {
            self.last_blow = 0;
            return Ok(());
        }
        // It wants to tell them by their number, but it always reads that of the first one of the list.
        let number = byte(program, self.list(program, 8)? + NUMBER)?;
        if number == self.last_blow {
            return Ok(());
        }
        self.is_ready = !core::mem::take(&mut self.has_touched);
        if !self.is_ready {
            self.last_blow = number;
        }
        Ok(())
    }
}
