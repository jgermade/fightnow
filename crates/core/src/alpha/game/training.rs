//! The training. See [`crate::training`].

use super::{Fight, Game, Phase, scene};
use crate::{
    DataError,
    training::{Art, Options, Order, Session},
    video::SCREEN,
};
use crate::{alpha::stage::Stage, game::View};
use alloc::vec::Vec;

/// The training that goes on, and how the round started.
pub(super) struct Training {
    session: Session,
    start: Option<Start>,
}

struct Start {
    fight: Fight,
    stage: Stage,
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
        if !self.can_train() {
            return;
        }
        let Some(training) = &mut self.training else { return };
        training.session.order(order);
        if order == Order::Reset {
            self.go_back(false);
        }
    }

    /// Only a fight between two is a training.
    fn can_train(&self) -> bool {
        !(self.playing.everyone || self.playing.arcade)
    }

    fn session(&self) -> Option<&Session> {
        self.training.as_ref().filter(|_| self.can_train()).map(|one| &one.session)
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
        let can_train = self.can_train();
        match &mut self.training {
            Some(training) if can_train && training.start.is_some() => {
                training.session.inputs(inputs)
            }
            _ => inputs,
        }
    }

    /// Both players go back to where they started. If the round `has_ended`, so do the texts.
    fn go_back(&mut self, has_ended: bool) {
        let Some(training) = &mut self.training else { return };
        let Some(start) = &training.start else { return };
        let mut fight = start.fight.clone();
        core::mem::swap(&mut fight.sounds, &mut self.fight.sounds);
        fight.random = self.fight.random;
        // The view goes on counting.
        fight.view =
            super::super::fight::View { x: fight.view.x, y: fight.view.y, ..self.fight.view };
        if !has_ended {
            core::mem::swap(&mut fight.signs, &mut self.fight.signs);
        }
        self.fight = fight;
        self.stage = start.stage.clone();
        training.session.start_again();
        self.show_room();
    }

    /// After a step.
    pub(super) fn follow_training(&mut self) -> Result<(), DataError> {
        if let Some(training) = &mut self.training {
            training.session.tick();
        }
        if !self.can_train() || self.fight.round.phase == Phase::Opening {
            return Ok(());
        }
        let Some(training) = &mut self.training else { return Ok(()) };
        if self.fight.round.phase == Phase::Over {
            self.go_back(true);
            return Ok(());
        }
        if training.start.is_none() {
            training.start = Some(Start { fight: self.fight.clone(), stage: self.stage.clone() });
        }
        training.session.watch(self.fight.seen(&self.set.program)?);
        for side in [0, 1] {
            let session = &training.session;
            self.fight.heal(side, session.health(side), session.is_free(side));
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
        let left = if width > SCREEN.0 { scene::wide_left(&self.fight) } else { 0 };
        let mut marks =
            if session.shows_boxes() { self.fight.marks(&self.set.program)? } else { Vec::new() };
        marks.iter_mut().for_each(|mark| mark.columns = mark.columns.map(|one| one - left));
        session.draw(&marks, picture, width, scale);
        Ok(())
    }
}
