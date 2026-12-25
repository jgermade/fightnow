//! The fights: for now, how two players move in the stage.
//!
//! In each step the players go first, one after the other, then the view follows them, and in the end they
//! push each other.

mod blows;
mod player;
mod view;

pub use blows::{Blow, Buttons};
pub use player::{Action, Animation, Controls, Jump, Player};
pub use view::View;

use super::character::Character;
use crate::{DataError, rom::Memory};

/// Where the characters stand, and the lowest place where they can be.
pub const FLOOR: i32 = 0x28 << 16;
/// The middle of the stage, and how far from it they start. They come from farther (`0x2BFE0`), and some of them do not
/// stop exactly there.
const MIDDLE: i32 = 0x280 << 16;
const START: i32 = 0x60 << 16;

/// What the stick of a player says.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stick {
    /// To the right of the screen.
    pub right: bool,
    /// To the left.
    pub left: bool,
    /// Downwards.
    pub down: bool,
    /// Upwards.
    pub up: bool,
}

/// A fight between two players.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// The first one starts at the left.
    pub players: [Player; 2],
    /// What is seen of the stage.
    pub view: View,
    /// Who goes first is decided at random in each step.
    pub random: Random,
}

impl Fight {
    /// Two characters that are ready.
    pub fn new(program: &Memory, characters: [Character; 2]) -> Result<Self, DataError> {
        let [first, second] = characters;
        Ok(Self {
            players: [
                Player::new(program, first, MIDDLE - START, true)?,
                Player::new(program, second, MIDDLE + START, false)?,
            ],
            view: View::default(),
            random: Random::default(),
        })
    }

    /// Goes on for a step (`0x276E2`). The game has more than one of them in some of the pictures.
    pub fn step(&mut self, program: &Memory, controls: [Controls; 2]) -> Result<(), DataError> {
        self.face();
        for index in self.random.order(program)? {
            let [first, second] = &mut self.players;
            let (player, other) = if index == 0 { (first, second) } else { (second, first) };
            player.step(program, controls[index], other, &self.view)?;
        }
        self.measure(program)?;
        self.view.follow(&self.players);
        self.push(program)
    }

    /// Each one wants to look at the other, unless they are too near (`0x279CA`).
    fn face(&mut self) {
        const NEAR: i16 = 0x18;
        let [first, second] = &mut self.players;
        let distance = first.column().wrapping_sub(second.column());
        // It is not the same at both sides.
        if !(-NEAR..=NEAR).contains(&distance) {
            first.wants_right = distance < 0;
        }
        let distance = distance.wrapping_neg();
        if !(-NEAR..=NEAR).contains(&distance) {
            second.wants_right = distance < 0;
        }
    }

    /// How far each one is from the box of the other that pushes (`0x278FA`).
    fn measure(&mut self, program: &Memory) -> Result<(), DataError> {
        for index in 0..2 {
            let boxes = self.players[1 - index].boxes(program)?;
            let other = self.players[1 - index].column();
            let player = &mut self.players[index];
            player.distance = boxes.push.map_or(0, |area| {
                let start = area.x.wrapping_sub(area.width as i16);
                let start = if player.wants_right { start } else { start.wrapping_neg() };
                player.column().wrapping_sub(start.wrapping_add(other)).wrapping_abs()
            });
        }
        Ok(())
    }

    /// Who is over the other's place pushes them (`0x249CC`).
    fn push(&mut self, program: &Memory) -> Result<(), DataError> {
        let [first, second] = &mut self.players;
        let (Some(a), Some(b)) = (first.boxes(program)?.push, second.boxes(program)?.push) else {
            return Ok(());
        };
        let [[ax, ay], [bx, by]] = [first.center(&a), second.center(&b)];
        if by.wrapping_sub(ay).wrapping_abs() >= (a.height + b.height) as i16 {
            return Ok(());
        }
        let is_after = bx < ax;
        let over = (a.width + b.width) as i16 - bx.wrapping_sub(ax).wrapping_abs();
        if over < 0 {
            return Ok(());
        }
        let over = i32::from(over) << 16;
        // Who is at an edge, or in the air, stays there, and the other one goes away.
        let moves_first = match (first.edge, second.edge) {
            (None, None) => match (first.counts_as_in_air(), second.counts_as_in_air()) {
                (true, false) => Some(true),
                (false, true) => Some(false),
                _ => None,
            },
            (Some(_), None) => Some(false),
            (Some(_), Some(_)) if !first.counts_as_in_air() && second.counts_as_in_air() => {
                Some(false)
            }
            _ => Some(true),
        };
        match moves_first {
            None => {
                let mut away = over / 2;
                if is_after && first.column() >= second.column() {
                    away = -away;
                }
                first.x -= away;
                second.x += away;
            }
            Some(is_first) => {
                let [moved, other] = if is_first { [first, second] } else { [second, first] };
                let is_right = match other.edge {
                    Some(edge) => edge == Edge::Left,
                    None => is_after == is_first,
                };
                moved.x += if is_right { over } else { -over };
            }
        }
        Ok(())
    }
}

/// An edge of what is seen, which nobody can go through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// The left one.
    Left,
    /// The right one.
    Right,
}

/// The random numbers of the game (`0x1BDA6`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Random(pub u16);

impl Random {
    /// The next one.
    pub fn roll(&mut self) -> u8 {
        let [_, low] = self.0.to_be_bytes();
        let [more, _] = self.0.wrapping_mul(3).to_be_bytes();
        let sum = low.wrapping_add(more);
        self.0 = u16::from_be_bytes([more, sum]);
        sum
    }

    /// In which order the players go (`0x277EE`).
    fn order(&mut self, program: &Memory) -> Result<[usize; 2], DataError> {
        // Each entry has an order for the four players that a fight can have in other modes.
        const ORDERS: u32 = Memory::encrypted(0x2_7804);
        let address = ORDERS + u32::from(self.roll() & 0x3C);
        let all: [u8; 4] = program.bytes(address).ok_or(DataError { address })?;
        let first = all.iter().position(|one| *one == 0);
        Ok(if first < all.iter().position(|one| *one == 1) { [0, 1] } else { [1, 0] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::character::Style;
    use alloc::{vec, vec::Vec};

    /// A program with one character, whose animations are all a picture of three steps, with a box to push.
    fn program() -> Memory {
        const LISTS: usize = 0x100;
        const LIST: usize = 0x200;
        const FRAME: usize = 0x300;
        const FRAME_BOXES: usize = 0x400;
        const BOXES: usize = 0x500;
        let mut data: Vec<u8> = vec![0; 0xE_0000];
        let mut put = |at: usize, bytes: &[u8]| data[at..at + bytes.len()].copy_from_slice(bytes);
        put(0xD_D412, &(LISTS as u32).to_be_bytes());
        for i in 0..12 {
            put(LISTS + 4 * i, &(LIST as u32).to_be_bytes());
        }
        for i in 0..0x40 {
            put(LIST + 2 * i, &((FRAME - LIST) as u16).to_be_bytes());
        }
        put(FRAME, &[3, 0x40]);
        put(0xD_D092, &(FRAME_BOXES as u32).to_be_bytes());
        put(FRAME_BOXES + 3, &[1]);
        put(0xD_D012, &(BOXES as u32).to_be_bytes());
        put(BOXES, &(BOXES as u32 + 0x10).to_be_bytes());
        // The first one of a list is never used. Center, and half of the size.
        put(BOXES + 0x10 + 0x10, &[0, 0, 0, 0x28, 0, 0x14, 0, 0x28]);
        put(BOXES + 0x10 + 6, &[0, 8]);
        put(0xD_CAD2, &[0, 24]);
        put(0xD_D492, &(-0x3_0000_i32).to_be_bytes());
        put(0xD_D496, &0x2_0000_i32.to_be_bytes());
        for (at, x) in [(0xD_D792, 0), (0xD_D7B2, -0x3_8000_i32), (0xD_D7C2, 0x4_0000)] {
            put(at, &x.to_be_bytes());
            put(at + 4, &0x7_2000_i32.to_be_bytes());
            put(at + 12, &(-0x5000_i32).to_be_bytes());
        }
        // Only the players 0 and 1 matter in the orders.
        for i in 0..16 {
            put(0x2_7804 + 4 * i, &[2, (i % 2) as u8, 3, 1 - (i % 2) as u8]);
        }
        Memory::plain(data)
    }

    fn start(program: &Memory) -> Fight {
        Fight::new(program, [Character { index: 0, style: Style::A }; 2]).unwrap()
    }

    const RIGHT: Stick = Stick { right: true, left: false, down: false, up: false };
    const LEFT: Stick = Stick { right: false, left: true, ..RIGHT };
    const NONE: Stick = Stick { right: false, ..RIGHT };

    fn sticks(all: [Stick; 2]) -> [Controls; 2] {
        all.map(|stick| Controls { stick, ..Controls::default() })
    }

    fn columns(fight: &Fight) -> [i16; 2] {
        [fight.players[0].column(), fight.players[1].column()]
    }

    #[test]
    fn who_walks_pushes_the_other() {
        let program = program();
        let mut fight = start(&program);
        assert_eq!(columns(&fight), [0x220, 0x2E0]);
        fight.step(&program, sticks([RIGHT, NONE])).unwrap();
        assert_eq!(columns(&fight), [0x220, 0x2E0], "it takes a step to start");
        for _ in 0..70 {
            fight.step(&program, sticks([RIGHT, NONE])).unwrap();
        }
        let [first, second] = columns(&fight);
        assert_eq!(second - first, 0x28);
        assert_eq!(first, 0x220 + 70 * 3 - (second - 0x2E0), "each one gives half of the way");
        // They push the other way with the same strength.
        fight.step(&program, sticks([RIGHT, LEFT])).unwrap();
        let before = columns(&fight);
        for _ in 0..5 {
            fight.step(&program, sticks([RIGHT, LEFT])).unwrap();
        }
        assert_eq!(columns(&fight), before);
    }

    #[test]
    fn nobody_leaves_the_view() {
        let program = program();
        let mut fight = start(&program);
        for _ in 0..200 {
            fight.step(&program, sticks([LEFT, RIGHT])).unwrap();
        }
        let left = fight.view.x;
        assert_eq!(columns(&fight), [left + 24, left + View::WIDTH - 24]);
        assert_eq!(
            fight.players.each_ref().map(|one| one.edge),
            [Some(Edge::Left), Some(Edge::Right)]
        );
    }

    #[test]
    fn a_jump_forward_goes_over_the_other_and_turns() {
        let program = program();
        let mut fight = start(&program);
        fight.players[0].x = fight.players[1].x - (0x40 << 16);
        let jump = Stick { up: true, ..RIGHT };
        let mut highest = 0;
        for i in 0..60 {
            fight.step(&program, sticks([if i < 5 { jump } else { NONE }, NONE])).unwrap();
            highest = highest.max(fight.players[0].row());
        }
        let [first, second] = &fight.players;
        assert_eq!((first.y, first.is_in_air), (FLOOR, false));
        assert!(highest > 0x60, "{highest}");
        assert!(first.x > second.x);
        assert_eq!((first.looks_right, second.looks_right), (false, true));
    }

    #[test]
    fn who_is_about_to_be_hit_can_wait_for_it() {
        let program = program();
        let mut fight = start(&program);
        fight.players[1].x = fight.players[0].x + (0x40 << 16);
        let punch = Controls { buttons: Buttons(1), ..Controls::default() };
        let away = Controls { stick: RIGHT, ..Controls::default() };
        fight.step(&program, [punch, Controls::default()]).unwrap();
        let blow = Blow { is_low: false, is_kick: false, strength: 0 };
        assert_eq!(fight.players[0].action, Action::Attack { blow, is_going: true });
        assert_eq!(fight.players[1].action, Action::Stand);
        fight.step(&program, [punch, away]).unwrap();
        assert_eq!(fight.players[1].action, Action::Guard { is_low: false, is_over: false });
        // The button is still held, so there is not another one.
        for _ in 0..4 {
            fight.step(&program, [punch, away]).unwrap();
        }
        assert_eq!(fight.players.map(|one| one.action), [Action::Stand, Action::Walk]);
    }

    #[test]
    fn the_random_numbers_are_those_of_the_game() {
        let mut random = Random(0x1234);
        let rolled: Vec<u8> = (0..3).map(|_| random.roll()).collect();
        assert_eq!(rolled, [0x6A, 0x0D, 0xF6]);
    }
}
