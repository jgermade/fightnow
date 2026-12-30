//! What is seen while nobody plays (`0x40A2`): the logos, the title, a fight between two that the computer moves, and the best players.

use super::{Bout, Game, HARDEST, HARDEST_ROW, arcade::Next, input};
use crate::{
    DataError,
    alpha::{
        character::{Character, Style, byte},
        fight::{Computer, Fight, Random},
        rank::Rank,
        records::{Records, Which},
        screens::{Leaving, Score, Tale, Whose},
        sound::orders,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// What goes on through all of the screens, and from one game to the next one.
pub(super) struct Tour {
    pub(super) records: Records,
    /// Which table is the next one, by its number, and how many times all of it has been seen.
    table: usize,
    loops: u8,
    /// All of it starts again after a game.
    pub(super) is_new: bool,
    /// Steps that the fight of two computers still has.
    demo: Option<u16>,
    /// Who was in the last one of them, so that they are not the same again.
    last: [(u8, Style); 2],
    /// Those who have played and still have something to see.
    pub(super) leaving: [Option<Leaving>; 2],
}

impl Tour {
    /// The one of a new machine.
    pub(super) fn new(program: &Memory) -> Result<Self, DataError> {
        Ok(Self {
            records: Records::new(program)?,
            table: 0,
            loops: 0,
            is_new: true,
            demo: None,
            last: [(0, Style::X); 2],
            leaving: [None, None],
        })
    }

    /// The ranking has been seen, and all of it starts again, but one of the logos is only seen the first time (`0x43EC`).
    pub(super) fn go_round(&mut self) -> Whose {
        if core::mem::take(&mut self.is_new) {
            self.loops = 0;
            return Whose::Sound;
        }
        self.table = (self.table + 1) % 6;
        self.loops = self.loops.wrapping_add(1);
        Whose::Makers
    }

    /// What is seen before the title: all of it only every other time (`0x4CE8`).
    pub(super) fn tale(&self) -> Tale {
        match self.loops % 4 {
            1 => Tale::Paths,
            3 => Tale::Columns,
            _ => Tale::Whole,
        }
    }

    /// Nobody plays any more, so all of it is going to start again, from the first table.
    pub(super) fn start_again(&mut self) {
        (self.is_new, self.table) = (true, 0);
    }

    pub(super) fn is_demo(&self) -> bool {
        self.demo.is_some()
    }

    pub(super) fn stop_demo(&mut self) {
        self.demo = None;
    }

    /// Somebody does not play any more. If nobody else does, they already have been asked whether they go on.
    pub(super) fn leave(&mut self, side: usize, score: Score, can_go_on: bool) {
        self.leaving[side] = Some(if can_go_on {
            Leaving::counting(side, score)
        } else {
            Leaving::writing(side, score)
        });
    }

    /// Goes on for a step with those who leave. Their time to go on only runs while the others fight.
    pub(super) fn step_leaving(
        &mut self,
        program: &Memory,
        buttons: [[u16; 2]; 2],
        is_fight: bool,
        is_ending: bool,
    ) -> Result<(), DataError> {
        for (side, buttons) in buttons.into_iter().enumerate() {
            let Some(leaving) = &mut self.leaving[side] else { continue };
            if leaving.is_counting() && !is_fight {
                continue;
            }
            let added = leaving.step(program, &mut self.records, buttons, is_ending)?;
            let player = leaving.player();
            if leaving.is_over() {
                self.leaving[side] = None;
            }
            if let (Some(places), Some(other)) = (added, &mut self.leaving[1 - side]) {
                other.make_room(places, player);
            }
        }
        Ok(())
    }

    /// The table that is seen now: that of somebody new, if there is one.
    pub(super) fn choose_table(&mut self) -> Which {
        if let Some(new) = self.records.new_one() {
            self.table = new.number();
        }
        Which::of(self.table)
    }

    /// What is seen of those who leave.
    pub(super) fn list(
        &self,
        program: &Memory,
        is_ending: bool,
        is_fight: bool,
    ) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for one in self.leaving.iter().flatten().filter(|one| is_fight || !one.is_counting()) {
            objects.extend(one.list(program, is_ending)?);
        }
        Ok(objects)
    }
}

/// Somebody for the fight of the computers, who is not the same as in the last one if it can be avoided (`0x4B72`).
fn pick(
    program: &Memory,
    random: &mut Random,
    (who, style): (u8, Style),
) -> Result<(u8, Style), DataError> {
    const WHO: u32 = Memory::encrypted(0x4BB4);
    const STYLES: u32 = Memory::encrypted(0x4BE4);
    let mut styles = || {
        Ok(match byte(program, STYLES + u32::from(random.roll() & 7))? {
            0 => Style::A,
            1 => Style::V,
            _ => Style::X,
        })
    };
    let mut new_style = styles()?;
    if new_style == style {
        new_style = styles()?;
    }
    let mut persons = || byte(program, WHO + u32::from(random.roll() & 0x1F));
    let mut new_who = persons()?;
    if new_who == who {
        new_who = persons()?;
    }
    Ok((new_who, new_style))
}

impl Game {
    /// Two that the computer moves fight for a while (`0x4980`).
    pub(super) fn start_demo(&mut self) -> Result<(), DataError> {
        const LASTS: u16 = 0x4B0;
        const ROUND: u8 = 3;
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        // Some of the states never change.
        const MORE: u16 = 0x1235;
        let mut random = self.fight.random;
        random.0 = random.0.wrapping_add(MORE).wrapping_add(arcade.clock().into());
        for side in [1, 0] {
            arcade.tour.last[side] = pick(program, &mut random, arcade.tour.last[side])?;
        }
        arcade.tour.demo = Some(LASTS);
        let players =
            arcade.tour.last.map(|(index, style)| Character { index, style, is_bare: false });
        self.current = Bout {
            players,
            partner: None,
            kicks: [players[0].index == players[1].index, false],
            secrets: [None; 2],
            stage: players[0].index,
            computer: None,
            is_special: false,
            survived: None,
        };
        let rank = Rank::new(program, HARDEST)?;
        let mut fight = Fight::new(program, players)?;
        fight.come_to(self.current.stage, false);
        fight.random = random;
        fight.hides_signs = true;
        for (player, has_kick_colors) in fight.players.iter_mut().zip(self.current.kicks) {
            let mut computer = Computer::new(0);
            computer.row = rank.row(program, 0, ROUND, &mut fight.random)?.min(HARDEST_ROW);
            player.play_alone(Some(computer));
            player.has_kick_colors = has_kick_colors;
        }
        self.rank = Some(rank);
        self.stage = super::new_stage(program, self.current, &mut fight, ROUND)?;
        self.fight = fight;
        (self.round, self.pictures, self.ended) = (0, 0, 0);
        if let Some(music) = self.arcade_music()? {
            self.sound.send(music);
        }
        Ok(())
    }

    /// Before each step of that fight. It never ends because of somebody without health.
    pub(super) fn step_demo(&mut self) -> Result<(), DataError> {
        const FULL: i16 = 0x90;
        let Some(arcade) = &mut self.arcade else { return Ok(()) };
        let Some(left) = &mut arcade.tour.demo else { return Ok(()) };
        if *left == 0 {
            arcade.tour.demo = None;
            self.sound.send(orders::STOP_ALL);
            return self.open(Next::Best);
        }
        *left -= 1;
        self.fight.players.iter_mut().for_each(|one| one.health = FULL);
        Ok(())
    }

    /// Somebody starts while nobody plays. It says whether they have.
    pub(super) fn start_from_tour(&mut self, starts: [bool; 2]) -> Result<bool, DataError> {
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
        if starts == [false; 2] || !arcade.is_touring() {
            return Ok(false);
        }
        arcade.tour.stop_demo();
        arcade.tour.records.forget_new();
        for player in (0..2).filter(|side| starts[*side]) {
            arcade.sit(player);
        }
        self.rank = self.playing.rank(&self.set.program)?;
        self.sound.send(orders::STOP_ALL);
        self.open(Next::Choose)?;
        Ok(true)
    }

    /// Whether the players do nothing now, because nobody plays.
    pub(super) fn is_demo(&self) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| arcade.tour.is_demo())
    }
}

/// What is held is what the machine has: the start too.
pub(super) fn all_buttons(inputs: u16) -> u16 {
    const START: u16 = 0x8000;
    const PAD: u16 = 0x770F;
    inputs & PAD | if inputs & input::START != 0 { START } else { 0 }
}
