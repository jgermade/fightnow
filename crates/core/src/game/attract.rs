//! What *The World Warrior* shows when nobody plays (`0x6550`): the story before the title, the title, a fight of the
//! computer against itself and the best scores, again and again. The characters are chosen with buttons that are
//! recorded in the game.

use super::{
    FADE_DELAY, FADE_STEP, Game, SCRIPT_SETS,
    arcade::{Arcade, Next, Screen},
    seats::Seat,
};
use crate::{
    DataError,
    fight::{KEN, RYU, Skill, input},
    hud::Board,
    palette::FULL_LIGHT,
    ranking::Ranking,
    rom::{Program, Table},
    screens::Shown,
};

/// Where the buttons of each player start, for each one of the fights: which ones, and for how many frames.
const RECORDINGS: [Table; 2] = [Table(0x6888), Table(0x6898)];
const DEMOS: u8 = 4;
/// The stage of each one (`0x3CCA`).
const STAGES: [u8; DEMOS as usize] = [3, 7, 1, 0];
/// How well both play: as well as the computer can.
const DIFFICULTY: u8 = 31;
/// Frames of the fight at most.
const FIGHT: u16 = 0x708;
/// Frames that the title is seen.
const TITLE: u32 = 0x2EE;
/// What asks to start, and the frames that it is seen and that it is not.
const PUSH_START: u32 = 0xC;
const BLINK: u32 = 24;
const PLACES: usize = 64;
/// Here the screens take longer to come and to go away.
const SLOW_FADE_STEP: u32 = 3;

/// The buttons of a player, as they were recorded.
#[derive(Debug, Clone, Copy)]
struct Recording {
    at: u32,
    left: u16,
    held: u16,
}

impl Recording {
    fn new(program: &Program, player: usize, number: u8) -> Result<Self, DataError> {
        let address = program.at(RECORDINGS[player]) + 4 * u32::from(number);
        let at = program.u32(address).ok_or(DataError { address })?;
        Ok(Self { at, left: 1, held: 0 })
    }

    /// `0x25DE`.
    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        let word = |address| program.u16(address).ok_or(DataError { address });
        self.left = self.left.wrapping_sub(1);
        if self.left == 0 {
            if word(self.at + 2)? == 0 {
                self.at += 4;
            }
            (self.held, self.left) = (word(self.at)?, word(self.at + 2)?);
            self.at += 4;
        }
        Ok(())
    }
}

/// A fight that nobody plays.
pub(super) struct Demo {
    /// Whose stage it is.
    pub stage: u8,
    recordings: [Recording; 2],
    /// Frames of the fight that are left.
    left: u16,
}

impl Demo {
    fn step(&mut self, program: &Program) -> Result<(), DataError> {
        self.recordings.iter_mut().try_for_each(|recording| recording.step(program))
    }
}

/// What is seen while nobody plays, and what is kept from one game to the next one.
pub(super) struct Tour {
    pub ranking: Ranking,
    next_demo: u8,
    pub demo: Option<Demo>,
    /// Frames since the machine asks to start.
    frames: u32,
    /// Who has just lost, who may write their name.
    pub leaver: Option<Seat>,
}

impl Tour {
    /// Only *The World Warrior* has it.
    pub fn new(program: &Program) -> Result<Option<Self>, DataError> {
        if program.is_champion() {
            return Ok(None);
        }
        let ranking = Ranking::new(program)?;
        Ok(Some(Self { ranking, next_demo: 0, demo: None, frames: 0, leaver: None }))
    }

    /// The next one of the fights.
    fn start_demo(&mut self, program: &Program) -> Result<(), DataError> {
        let number = self.next_demo;
        self.next_demo = (number + 1) % DEMOS;
        let recordings = [Recording::new(program, 0, number)?, Recording::new(program, 1, number)?];
        self.demo = Some(Demo { stage: STAGES[usize::from(number)], recordings, left: FIGHT });
        Ok(())
    }

    fn asks(&self, program: &Program, board: &mut Board) -> Result<(), DataError> {
        // The original writes it with tiles, so it does not need any place of the list.
        let mut over = Board::new(PLACES);
        if self.frames % (2 * BLINK) < BLINK {
            over.small_text(program, PUSH_START)?;
        }
        board.cover(&over);
        Ok(())
    }
}

impl Arcade {
    fn demo(&mut self) -> Option<&mut Demo> {
        self.tour.as_mut()?.demo.as_mut()
    }

    pub fn is_demo(&self) -> bool {
        self.tour.as_ref().is_some_and(|tour| tour.demo.is_some())
    }

    /// One of the parts that only the tour has.
    fn is_touring(&self) -> bool {
        self.is_demo() || matches!(self.screen, Some(Screen::Story(_) | Screen::Best(_)))
    }

    /// Asks to start over what is seen. Returns whether nobody plays.
    pub fn write_tour(&self, program: &Program, board: &mut Board) -> Result<bool, DataError> {
        let tour = self.tour.as_ref().filter(|_| self.is_touring());
        tour.map(|tour| tour.asks(program, board)).transpose().map(|it| it.is_some())
    }
}

impl Game {
    /// It is a fight that nobody plays, or the choice of its characters.
    pub(super) fn is_demo(&self) -> bool {
        self.arcade.as_ref().is_some_and(Arcade::is_demo)
    }

    /// Frames of each level of the light while a screen comes or goes away.
    pub(super) fn fade_step(&self) -> u32 {
        let is_slow = self.arcade.as_ref().is_some_and(Arcade::is_touring);
        if is_slow { SLOW_FADE_STEP } else { FADE_STEP }
    }

    /// Frames from the end of a screen that is not a fight to the next one.
    pub(super) fn screen_pause(&self) -> u32 {
        FADE_DELAY + self.fade_step() * FULL_LIGHT + 4
    }

    /// The title has been seen for a while and nobody plays.
    pub(super) fn is_title_over(&self) -> bool {
        self.frames >= TITLE && self.arcade.as_ref().is_some_and(|arcade| arcade.tour.is_some())
    }

    /// Who fights when nobody plays.
    pub(super) fn start_demo(&mut self) -> Result<[Option<Shown>; 2], DataError> {
        if let Some(tour) = self.arcade.as_mut().and_then(|arcade| arcade.tour.as_mut()) {
            tour.start_demo(&self.rom.program)?;
        }
        self.ladder = None;
        Ok([RYU, KEN].map(|one| Some(Shown { character: one.index, outfit: 0 })))
    }

    /// The computer moves both players.
    pub(super) fn give_demo(&mut self) {
        let set = self.fight.rng.clone().next() % SCRIPT_SETS;
        for fighter in &mut self.fight.fighters {
            fighter.give_to_computer(Skill { difficulty: DIFFICULTY, set });
        }
    }

    /// Changes the buttons for those that are recorded, if nobody plays. Returns nothing if the frame is over.
    pub(super) fn step_demo(&mut self, inputs: [u16; 2]) -> Result<Option<[u16; 2]>, DataError> {
        let program = &self.rom.program;
        let Some(arcade) = &mut self.arcade else { return Ok(Some(inputs)) };
        if let Some(tour) = &mut arcade.tour {
            tour.frames = tour.frames.wrapping_add(1);
        }
        let is_fight = arcade.screen.is_none();
        let starts = arcade.pressed.iter().any(|pressed| pressed & input::START != 0);
        let Some(demo) = arcade.demo() else { return Ok(Some(inputs)) };
        if starts {
            let next = self.begin(inputs);
            self.open(next)?;
            return Ok(None);
        }
        if !is_fight {
            demo.step(program)?;
            return Ok(Some(demo.recordings.map(|one| one.held)));
        }
        if !self.hud.is_waiting() {
            demo.left = demo.left.saturating_sub(1);
        }
        if demo.left > 0 && !self.fight.has_ended() {
            return Ok(Some([0; 2]));
        }
        self.ended += 1;
        if self.ended >= self.screen_pause() {
            self.open(Next::Best)?;
        }
        Ok(None)
    }
}
