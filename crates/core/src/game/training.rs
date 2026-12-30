//! The training. See [`crate::training`].

use super::{Game, View};
use crate::{
    DataError,
    training::{Art, Options, Order, Session},
    video::SCREEN,
};
use crate::{fight::Fight, hud::Hud, stage::Stage};
use alloc::vec::Vec;

/// The training that goes on, and how the round started.
pub(super) struct Training {
    session: Session,
    start: Option<Start>,
}

struct Start {
    fight: Fight,
    stage: Stage,
    hud: Hud,
}

impl Game {
    /// See [`AnyGame::set_training`](crate::any::AnyGame::set_training).
    pub fn set_training(&mut self, options: Option<Options>) {
        self.training = options.map(|options| match self.training.take() {
            Some(mut training) => {
                training.session.set_options(options);
                training
            }
            None => Training { session: Session::new(options), start: None },
        });
        self.show_room();
    }

    /// See [`AnyGame::train`](crate::any::AnyGame::train).
    pub fn train(&mut self, order: Order) {
        let Some(training) = self.training.as_mut().filter(|_| !self.playing.everyone) else {
            return;
        };
        training.session.order(order);
        if order == Order::Reset {
            self.go_back(false);
        }
    }

    fn session(&self) -> Option<&Session> {
        self.training.as_ref().filter(|_| !self.playing.everyone).map(|one| &one.session)
    }

    pub(super) fn art(&self) -> Option<&Art> {
        self.session().and_then(Session::art)
    }

    /// For what moves in the room.
    pub(super) fn room_time(&self) -> u32 {
        self.session().map_or(0, Session::time)
    }

    pub(super) fn show_room(&mut self) {
        self.stage.is_bare = self.art().is_some();
        if self.stage.is_bare {
            self.fight.clear_stage();
        }
    }

    /// Another match has started.
    pub(super) fn forget_start(&mut self) {
        if let Some(training) = &mut self.training {
            training.start = None;
            training.session.start_again();
        }
    }

    pub(super) fn ask_partner(&mut self, inputs: [u16; 2]) -> [u16; 2] {
        // Nothing is done before they can move.
        match &mut self.training {
            Some(training) if !self.playing.everyone && training.start.is_some() => {
                training.session.inputs(inputs)
            }
            _ => inputs,
        }
    }

    /// Both players go back to where they started. If the round `has_ended`, so does what is over the fight.
    fn go_back(&mut self, has_ended: bool) {
        let Some(training) = &mut self.training else { return };
        let Some(start) = &training.start else { return };
        let mut fight = start.fight.clone();
        // What comes next is not the same again.
        (fight.rng, fight.clock) = (self.fight.rng, self.fight.clock);
        self.fight = fight;
        self.stage = start.stage.clone();
        if has_ended {
            self.hud = start.hud.clone();
        }
        training.session.start_again();
        self.show_room();
    }

    /// After a step.
    pub(super) fn follow_training(&mut self) -> Result<(), DataError> {
        if let Some(training) = &mut self.training {
            training.session.tick();
        }
        if self.playing.everyone || self.hud.is_waiting() {
            return Ok(());
        }
        let Some(training) = &mut self.training else { return Ok(()) };
        if self.fight.outcome().is_some() {
            self.go_back(true);
            return Ok(());
        }
        if training.start.is_none() {
            let (fight, stage, hud) = (self.fight.clone(), self.stage.clone(), self.hud.clone());
            training.start = Some(Start { fight, stage, hud });
        }
        training.session.watch(self.fight.seen(&self.rom.program)?);
        for side in [0, 1] {
            let health = training.session.health(side);
            self.fight.heal(side, health);
            self.hud.heal(side, health);
        }
        self.fight.stop_clock();
        Ok(())
    }

    pub(super) fn draw_training(
        &self,
        view: View,
        scale: usize,
        picture: &mut [u8],
    ) -> Result<(), DataError> {
        let Some(session) = self.session() else { return Ok(()) };
        let width = view.size().0;
        let left = if width > SCREEN.0 { self.stage.wide_left() } else { 0 };
        let mut marks =
            if session.shows_boxes() { self.fight.marks(&self.rom.program)? } else { Vec::new() };
        marks.iter_mut().for_each(|mark| mark.columns = mark.columns.map(|one| one - left));
        session.draw(&marks, picture, width, scale);
        Ok(())
    }
}
