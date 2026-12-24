//! The choice of the characters (`0x76B8`), and the travel to the first fight. The map before each one of
//! the others is the same (`0x7C60`).

use super::{
    Beaten, CORNER_PLACES, Canvas, Colors, Map, Moving, SHADOW_PLACES, SMALL_CORNERS, Shown, entry,
    map::{Pointer, Travel},
};
use crate::{
    DataError,
    fight::input,
    ladder::Ladder,
    palette,
    rom::{Program, Table},
    sound::orders,
};
use alloc::vec::Vec;

/// The portraits (`0x1552A`), where they are and their shadows.
const FACES: [Table; 2] = [Table(0x1_552A), Table::champion(0x1_DE2A)];
const SUPER_FACES: [Table; 2] = [Table::only_super(0x3_8DBE), Table::only_super(0x3_8DDE)];
const SUPER_SHADE: u16 = 0xF008;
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
/// Those of *Super Street Fighter II*, in three rows: the first place of each one, and that of what comes after the last
/// (`0xD242` and `0xD252` there).
const SUPER_PLACES: [u8; 16] = [0, 1, 2, 3, 10, 4, 5, 6, 7, 9, 11, 13, 14, 15, 12, 8];
const SUPER_ROWS: [u8; 4] = [0, 4, 10, 16];
/// The set of colors that each button chooses there, and those of the start button and of who holds a button for this long
/// (`0xCF44` and `0xCF78`).
const SETS: [u16; 6] = [
    input::LOW_PUNCH,
    input::MIDDLE_PUNCH,
    input::HIGH_PUNCH,
    input::LOW_KICK,
    input::MIDDLE_KICK,
    input::HIGH_KICK,
];
const START_SET: u8 = 6;
const HELD_SET: u8 = 7;
const HOLD: u8 = 68;
const SUPER_TIME: u16 = 26 * 60;
const SUPER_CHOICE_WAIT: u8 = 70;

const MUSIC: u16 = 0xE;
const SUPER_MUSIC: u16 = orders::OWN | 0x34;
const MOVE_SOUND: u16 = 0x21;
const CHOOSE_SOUND: u16 = 0x22;
/// Moving and choosing in *Super Street Fighter II*, where each player has a side.
const SUPER_SOUNDS: [u16; 2] = [orders::OWN | 0x42, orders::OWN | 0x43];

#[derive(Clone, Copy)]
struct Player {
    character: u8,
    outfit: u8,
    /// Frames until the choice counts.
    chosen: Option<u8>,
    held: u16,
    /// The button that they chose with, while it is held, and the frames until it gives them other colors.
    holding: Option<(u16, u8)>,
}

impl Player {
    fn new(Shown { character, outfit }: Shown) -> Self {
        Self { character, outfit, chosen: None, held: !0, holding: None }
    }

    fn shown(self) -> Shown {
        Shown { character: self.character, outfit: self.outfit }
    }

    /// Takes the next colors in *Super Street Fighter II* if they are those of who the other player has already chosen
    /// (`0xD02E` there). It never gives those of who holds a button.
    fn avoid(&mut self, other: Option<Player>) {
        let is_taken = |other: Player| {
            other.chosen.is_some()
                && (other.character, other.outfit) == (self.character, self.outfit)
        };
        if other.is_some_and(is_taken) {
            self.outfit = if self.outfit + 1 < HELD_SET { self.outfit + 1 } else { 0 };
        }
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
    music: u16,
}

impl Select {
    /// With who each player has at the beginning, if they play.
    pub fn new(
        program: &Program,
        players: [Option<Shown>; 2],
        beaten: Beaten,
    ) -> Result<Self, DataError> {
        let time = if program.is_super() { SUPER_TIME } else { TIME };
        let mut screen = Self::with(program, 1, players, beaten, Phase::Choosing(time), None)?;
        screen.can_choose = true;
        Ok(screen)
    }

    /// The travel from the last fight to the next one.
    pub fn travel(
        program: &Program,
        players: [Option<Shown>; 2],
        from: u8,
        beaten: Beaten,
        ladder: Option<&Ladder>,
    ) -> Result<Self, DataError> {
        let mut screen = Self::with(program, 17, players, beaten, Phase::Traveling, ladder)?;
        screen.from = Some(from);
        screen.players.iter_mut().flatten().for_each(|player| player.chosen = Some(0));
        Ok(screen)
    }

    fn with(
        program: &Program,
        screen: u32,
        players: [Option<Shown>; 2],
        beaten: Beaten,
        phase: Phase,
        ladder: Option<&Ladder>,
    ) -> Result<Self, DataError> {
        let mut colors = Colors::of_portraits(program)?;
        if program.is_super() {
            colors.shade(SUPER_SHADE);
        } else if screen == 1 {
            colors.sprites[FLAG_COLORS.0] = palette::read(program, program.at(FLAG_COLORS.1))?;
        }
        let mut screen = Self {
            colors,
            map: Map::new(program, screen, beaten, ladder)?,
            players: players.map(|one| one.map(Player::new)),
            marks: [
                Moving::of(program, program.at(MARKS), 0)?,
                Moving::of(program, program.at(MARKS), 1)?,
            ],
            can_choose: false,
            locked: LOCKED,
            phase,
            from: None,
            music: if program.is_super() { SUPER_MUSIC } else { MUSIC },
        };
        screen.dress(program)?;
        Ok(screen)
    }

    pub fn music(&self) -> u16 {
        self.music
    }

    /// Somebody is still choosing.
    pub fn can_join(&self) -> bool {
        matches!(self.phase, Phase::Choosing(_))
    }

    /// Somebody else comes while the other one is still choosing.
    pub fn join(&mut self, number: usize, shown: Shown) {
        self.players[number] = Some(Player::new(shown));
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
                    if !program.is_super() {
                        return Ok(Some(Event::Done));
                    }
                    // There everything moves once more.
                    event = Some(Event::Done);
                }
            }
        }
        self.dress(program)?;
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

    fn dress(&mut self, program: &Program) -> Result<(), DataError> {
        for (number, shown) in self.chosen().into_iter().enumerate() {
            let Some(shown) = shown else { continue };
            self.colors.dress(program, number, shown)?;
        }
        Ok(())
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
        let side = if number == 0 { 0 } else { orders::AT_RIGHT };
        let Some(player) = &mut self.players[number] else { return false };
        let pressed = input & !core::mem::replace(&mut player.held, input);
        if self.locked > 0 {
            return false;
        }
        if let Some(left) = player.chosen {
            if left > 0
                && let Some((button, wait)) = &mut player.holding
            {
                *wait -= 1;
                if input & *button == 0 {
                    player.holding = None;
                } else if *wait == 0 {
                    player.holding = None;
                    player.outfit = HELD_SET;
                    player.avoid(other);
                }
            }
            player.chosen = Some(left.saturating_sub(1));
            return false;
        }
        let before = player.character;
        player.character = if program.is_super() {
            moved_super(before, pressed)
        } else if program.is_champion() {
            moved_champion(before, pressed)
        } else {
            moved(before, pressed, other.map(|other| other.character))
        };
        if player.character != before {
            sounds.push(if program.is_super() { SUPER_SOUNDS[0] | side } else { MOVE_SOUND });
            player.outfit = 0;
        }
        if !is_over && pressed & !input::DIRECTIONS == 0 {
            return false;
        }
        if program.is_super() {
            let mut buttons = (0..).zip(SETS).chain([(START_SET, input::START)]);
            let button = buttons.find(|(_, button)| pressed & button != 0).filter(|_| !is_over);
            if let Some((set, button)) = button {
                (player.outfit, player.holding) = (set, Some((button, HOLD)));
            }
            player.avoid(other);
        } else if program.is_champion() {
            let same = other.filter(|other| other.character == player.character);
            let is_other = if !is_over && pressed & input::START != 0 {
                same.is_none_or(|other| other.outfit == 0)
            } else {
                same.is_some_and(|other| other.chosen.is_some() && other.outfit == 0)
            };
            player.outfit = is_other.into();
        }
        sounds.push(if program.is_super() { SUPER_SOUNDS[1] | side } else { CHOOSE_SOUND });
        player.chosen = Some(if program.is_super() { SUPER_CHOICE_WAIT } else { CHOICE_WAIT });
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
            if self.can_choose || !program.is_super() {
                canvas.sprite(program, &self.marks[number], at)?;
            }
            let x = super::word(program, program.at(NAMES_X[number]) + 2 * index)?;
            canvas.name(program, character, NAME_PLACES[number], (x, NAMES_Y))?;
            let at = SHADOWS_AT[number];
            let face = if program.is_super() {
                let place = CORNER_PLACES[number];
                canvas.corners(program, SMALL_CORNERS, place, at, character, number == 1)?;
                entry(program, program.at(SUPER_FACES[number]), index)?
            } else {
                canvas.shadows(SHADOW_PLACES[number], at, SHADOWS_WIDTH, SHADOW_TILE);
                player.shown().portrait(program, FACES, index)?
            };
            canvas.portrait(program, face, FACES_AT[number], number == 0)?;
        }
        Ok(canvas)
    }
}

/// The same in *Super Street Fighter II*, where the rows do not have the same length (`0xD252` there).
fn moved_super(from: u8, pressed: u16) -> u8 {
    let is = |direction| pressed & direction != 0;
    let place = (0..).zip(SUPER_PLACES).find(|(_, character)| *character == from);
    let mut place: u8 = place.map_or(0, |(place, _)| place);
    let row = SUPER_ROWS.windows(2).find(|row| place < row[1]).unwrap_or(&[0, 4]);
    if is(input::RIGHT) {
        place = if place + 1 == row[1] { row[0] } else { place + 1 };
    } else if is(input::LEFT) {
        place = if place == row[0] { row[1] - 1 } else { place - 1 };
    }
    // There is nobody over the ends of the second row.
    place = match place {
        5..=8 if is(input::UP) => place - 5,
        10.. if is(input::UP) => place - 6,
        ..4 if !is(input::UP) && is(input::DOWN) => place + 5,
        4..10 if !is(input::UP) && is(input::DOWN) => place + 6,
        _ => place,
    };
    SUPER_PLACES[usize::from(place)]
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
