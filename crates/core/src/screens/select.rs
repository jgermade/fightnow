//! The choice of the characters (`0x76B8`), and the travel to the first fight. The map before each one of
//! the others is the same (`0x7C60`).

use super::{
    Beaten, Canvas, Colors, Map, Moving, PORTRAITS, SHADOW_PLACES, Shown,
    map::{Pointer, Travel},
};
use crate::{
    DataError,
    fight::input,
    palette,
    rom::{Program, Table},
};
use alloc::vec::Vec;

/// The portraits (`0x1552A`), where they are and their shadows.
const FACES: [Table; 2] = [Table(0x1_552A), Table::champion(0x1_DE2A)];
const FACES_AT: [(i16, i16); 2] = [(-0x10, 0x68), (0x128, 0x68)];
const SHADOWS_AT: [(u16, u16); 2] = [(0, 0x20), (0x120, 0x20)];
const SHADOWS_WIDTH: u16 = 0x50;
const SHADOW_TILE: u16 = 0x7FD4;
/// The names: their place in the list and in the screen, by character.
const NAME_PLACES: [usize; 2] = [56, 72];
const NAMES_X: [Table; 2] = [Table(0x1_5506), Table(0x1_54B0)];
const NAMES_Y: u16 = 0x80;
/// The texts: `PLAYER SELECT`, and the number of each player.
const TITLE: u32 = 0x16;
const NUMBERS: [u32; 2] = [0x17, 0x18];
/// The marks on the small faces (`0x13A46`), and where these are.
const MARKS: Table = Table(0x1_4CD4);
const SMALL_FACES: Table = Table(0x1_3A80);
/// The colors of the palette 18, instead of those that it had (`0x77B2`).
const FLAG_COLORS: (usize, Table) = (18, Table(0x77B2));

/// Frames until somebody can choose, and those that each player has to do it.
const LOCKED: u8 = 30;
const TIME: u16 = 20 * 60;
/// Frames after choosing until it counts.
const CHOICE_WAIT: u8 = 45;
/// Frames since the plane arrives.
const ARRIVED_WAIT: u8 = 60;
/// Characters in each row.
const COLUMNS: u8 = 4;
const CHARACTERS: u8 = 8;
/// Those of each row of *Champion Edition*, and who is in each place of both (`0x884C` there).
const CHAMPIONS: u8 = 6;
const CHAMPION_PLACES: [u8; 12] = [0, 1, 2, 3, 10, 11, 4, 5, 6, 7, 9, 8];

const MUSIC: u16 = 0xE;
const MOVE_SOUND: u16 = 0x21;
const CHOOSE_SOUND: u16 = 0x22;

#[derive(Clone, Copy)]
struct Player {
    character: u8,
    other_colors: bool,
    /// Frames until the choice counts.
    chosen: Option<u8>,
    held: u16,
}

impl Player {
    fn shown(self) -> Shown {
        Shown { character: self.character, other_colors: self.other_colors }
    }

    fn pointer(&self) -> Pointer {
        Pointer { character: self.character, chosen: self.chosen == Some(0) }
    }
}

enum Phase {
    /// Frames that are left.
    Choosing(u16),
    Traveling,
    Arrived(u8),
}

/// What the screen asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Event {
    /// The first player that chooses has this character. The list of the opponents depends on it.
    First(u8),
    Done,
}

pub(crate) struct Select {
    colors: Colors,
    map: Map,
    players: [Option<Player>; 2],
    marks: [Moving; 2],
    can_choose: bool,
    locked: u8,
    phase: Phase,
    /// From where the plane leaves.
    from: Option<u8>,
}

impl Select {
    /// With who each player has at the beginning, if they play.
    pub fn new(
        program: &Program,
        players: [Option<u8>; 2],
        beaten: Beaten,
    ) -> Result<Self, DataError> {
        let mut screen = Self::with(program, 1, players, beaten, Phase::Choosing(TIME))?;
        screen.can_choose = true;
        Ok(screen)
    }

    /// The travel from the last fight to the next one.
    pub fn travel(
        program: &Program,
        player: u8,
        from: u8,
        beaten: Beaten,
    ) -> Result<Self, DataError> {
        let players = [Some(player), None];
        let mut screen = Self::with(program, 17, players, beaten, Phase::Traveling)?;
        screen.from = Some(from);
        screen.players.iter_mut().flatten().for_each(|player| player.chosen = Some(0));
        Ok(screen)
    }

    fn with(
        program: &Program,
        screen: u32,
        players: [Option<u8>; 2],
        beaten: Beaten,
        phase: Phase,
    ) -> Result<Self, DataError> {
        let mut colors = Colors::new(program, PORTRAITS)?;
        if screen == 1 {
            colors.sprites[FLAG_COLORS.0] = palette::read(program, program.at(FLAG_COLORS.1))?;
        }
        Ok(Self {
            colors,
            map: Map::new(program, screen, beaten)?,
            players: players.map(|one| {
                one.map(|character| Player {
                    character,
                    other_colors: false,
                    chosen: None,
                    held: !0,
                })
            }),
            marks: [
                Moving::of(program, program.at(MARKS), 0)?,
                Moving::of(program, program.at(MARKS), 1)?,
            ],
            can_choose: false,
            locked: LOCKED,
            phase,
            from: None,
        })
    }

    pub fn music(&self) -> u16 {
        MUSIC
    }

    /// Who each player has.
    pub fn chosen(&self) -> [Option<Shown>; 2] {
        self.players.map(|player| player.map(Player::shown))
    }

    /// The stage of the first fight, once the list of the opponents is known.
    pub fn set_next(&mut self, next: u8) {
        self.map.set_next(next);
    }

    pub fn step(
        &mut self,
        program: &Program,
        inputs: [u16; 2],
        sounds: &mut Vec<u16>,
    ) -> Result<Option<Event>, DataError> {
        let mut event = None;
        match &mut self.phase {
            Phase::Choosing(left) => {
                self.locked = self.locked.saturating_sub(1);
                *left = left.saturating_sub(1);
                let is_over = *left == 0;
                for (player, input) in inputs.into_iter().enumerate() {
                    if self.choose(program, player, input, is_over, sounds) && self.from.is_none() {
                        self.from = self.players[player].map(|player| player.character);
                        event = self.from.map(Event::First);
                    }
                }
                let has_chosen = |player: &Player| player.chosen == Some(0);
                if self.players.iter().flatten().all(has_chosen) {
                    self.phase = Phase::Traveling;
                    self.map.travel = Travel::Ready;
                }
            }
            Phase::Traveling => match (self.map.travel, self.from) {
                (Travel::Ready, Some(from)) => {
                    self.map.leave(program, from)?;
                    self.from = None;
                }
                (Travel::Arrived, _) => self.phase = Phase::Arrived(ARRIVED_WAIT),
                _ => {}
            },
            Phase::Arrived(left) => {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    return Ok(Some(Event::Done));
                }
            }
        }
        self.map.step(program, self.pointers(), sounds)?;
        for ((number, player), mark) in (0..).zip(&self.players).zip(&mut self.marks) {
            match player.map(|player| player.chosen) {
                Some(None) => mark.step(program)?,
                // It stops when somebody is chosen.
                Some(Some(_)) => *mark = Moving::of(program, program.at(MARKS), number)?,
                None => {}
            }
        }
        Ok(event)
    }

    fn pointers(&self) -> [Option<Pointer>; 2] {
        self.players.map(|player| player.map(|player| player.pointer()))
    }

    /// Moves a player (`0x7992`). Returns whether they have just chosen.
    fn choose(
        &mut self,
        program: &Program,
        number: usize,
        input: u16,
        is_over: bool,
        sounds: &mut Vec<u16>,
    ) -> bool {
        let other = self.players[1 - number];
        let Some(player) = &mut self.players[number] else { return false };
        let pressed = input & !core::mem::replace(&mut player.held, input);
        if self.locked > 0 {
            return false;
        }
        if let Some(left) = &mut player.chosen {
            *left = left.saturating_sub(1);
            return false;
        }
        let before = player.character;
        player.character = if program.is_champion() {
            moved_champion(before, pressed)
        } else {
            moved(before, pressed, other.map(|other| other.character))
        };
        if player.character != before {
            sounds.push(MOVE_SOUND);
        }
        if !is_over && pressed & !input::DIRECTIONS == 0 {
            return false;
        }
        if program.is_champion() {
            let same = other.filter(|other| other.character == player.character);
            player.other_colors = if !is_over && pressed & input::START != 0 {
                same.is_none_or(|other| !other.other_colors)
            } else {
                same.is_some_and(|other| other.chosen.is_some() && !other.other_colors)
            };
        }
        sounds.push(CHOOSE_SOUND);
        player.chosen = Some(CHOICE_WAIT);
        true
    }

    pub fn canvas(&self, program: &Program) -> Result<Canvas<'_>, DataError> {
        let mut canvas = Canvas::new(&self.colors);
        if self.can_choose {
            canvas.board.large_text(program, TITLE)?;
        }
        self.map.draw(program, self.pointers(), &mut canvas)?;
        for (number, player) in self.players.iter().enumerate() {
            let Some(player) = *player else { continue };
            let character = player.character;
            let index = u32::from(character);
            if self.can_choose {
                canvas.board.large_text(program, NUMBERS[number])?;
            }
            let at = program.at(SMALL_FACES) + 4 * index;
            let at = (super::word(program, at)? as i16, super::word(program, at + 2)? as i16);
            canvas.sprite(program, &self.marks[number], at)?;
            let x = super::word(program, program.at(NAMES_X[number]) + 2 * index)?;
            canvas.name(program, character, NAME_PLACES[number], (x, NAMES_Y))?;
            canvas.shadows(SHADOW_PLACES[number], SHADOWS_AT[number], SHADOWS_WIDTH, SHADOW_TILE);
            let face = player.shown().portrait(program, FACES, index)?;
            canvas.portrait(program, face, FACES_AT[number], number == 0)?;
        }
        Ok(canvas)
    }
}

/// The same in *Champion Edition*, where both players can be in the same place, and the rows have no ends (`0x8828`
/// there).
fn moved_champion(from: u8, pressed: u16) -> u8 {
    let is = |direction| pressed & direction != 0;
    let place = (0..).zip(CHAMPION_PLACES).find(|(_, character)| *character == from);
    let place = place.map_or(0, |(place, _)| place);
    let (mut row, mut column) = (place / CHAMPIONS, place % CHAMPIONS);
    if is(input::LEFT) {
        column = (column + CHAMPIONS - 1) % CHAMPIONS;
    } else if is(input::RIGHT) {
        column = (column + 1) % CHAMPIONS;
    }
    if row > 0 && is(input::UP) {
        row = 0;
    } else if row == 0 && is(input::DOWN) {
        row = 1;
    }
    CHAMPION_PLACES[usize::from(CHAMPIONS * row + column)]
}

/// Where somebody goes with these directions, over who the other player has (`0x7BBA`).
fn moved(from: u8, pressed: u16, other: Option<u8>) -> u8 {
    let is = |direction| pressed & direction != 0;
    let mut across = if is(input::LEFT) { -1 } else { i8::from(is(input::RIGHT)) };
    let down = if is(input::DOWN) {
        COLUMNS as i8
    } else if is(input::UP) {
        -(COLUMNS as i8)
    } else {
        0
    };
    let same_row = |one: i8, other: i8| (one ^ other) & COLUMNS as i8 == 0;
    let is_row = |to: i8| (0..CHARACTERS as i8).contains(&to);
    let start = from as i8;
    let mut to = start + across;
    if !same_row(start, to) {
        (to, across) = (start, 0);
    }
    if is_row(to + down) {
        to += down;
    }
    if other == Some(to as u8) {
        let there = to;
        to += across;
        if !same_row(there, to) {
            to -= 2 * across;
        }
        to += down;
        if !is_row(to) {
            to -= 2 * down;
        }
    }
    to as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pointer_stays_in_the_two_rows() {
        let go = |from, input| moved(from, input, None);
        assert_eq!((go(0, input::RIGHT), go(3, input::RIGHT)), (1, 3));
        assert_eq!((go(4, input::LEFT), go(7, input::LEFT)), (4, 6));
        assert_eq!((go(2, input::DOWN), go(6, input::DOWN)), (6, 6));
        assert_eq!((go(6, input::UP), go(2, input::UP)), (2, 2));
        assert_eq!(go(0, input::RIGHT | input::DOWN), 5);
    }

    #[test]
    fn the_rows_of_the_other_version_have_no_ends() {
        let go = moved_champion;
        assert_eq!((go(0, input::LEFT), go(11, input::RIGHT)), (11, 0));
        assert_eq!((go(4, input::LEFT), go(8, input::RIGHT)), (8, 4));
        assert_eq!((go(3, input::DOWN), go(10, input::DOWN)), (7, 9));
        assert_eq!((go(8, input::UP), go(8, input::DOWN)), (11, 8));
        assert_eq!(go(3, input::RIGHT | input::DOWN), 9);
    }

    #[test]
    fn nobody_can_have_the_character_of_the_other_player() {
        assert_eq!(moved(0, input::RIGHT, Some(1)), 2);
        assert_eq!(moved(2, input::RIGHT, Some(3)), 2);
        assert_eq!(moved(0, input::DOWN, Some(4)), 0);
        assert_eq!(moved(0, input::DOWN, Some(5)), 4);
    }
}
