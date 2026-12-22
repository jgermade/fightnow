//! The simulation of a fight, one step at a time.
//!
//! It follows the order of the original routine (`0x283F2`), because the order changes the
//! results. So far the fighters walk, crouch, jump, turn around and push each other. Buttons
//! are ignored: attacks, and everything they cause, are not there yet.

mod fighter;
mod motion;
mod push;

pub use fighter::{Character, Fighter, JumpPhase, KEN, RYU, State, Wall};
pub use motion::Motion;

use crate::{DataError, rng::Rng, rom::Program};

/// Input words of a player, as the original keeps them.
pub mod input {
    /// Right.
    pub const RIGHT: u16 = 1;
    /// Left.
    pub const LEFT: u16 = 2;
    /// Down.
    pub const DOWN: u16 = 4;
    /// Up.
    pub const UP: u16 = 8;
}

/// Width of the part of the stage that is seen.
const SCREEN_WIDTH: i16 = 384;

/// The part of the stage that is seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Camera {
    /// Left edge.
    pub x: i16,
    /// How much it has gone up.
    pub y: i16,
    /// Lowest and highest `x`.
    pub x_range: (i16, i16),
    /// Lowest and highest `y`.
    pub y_range: (i16, i16),
}

/// Everything that changes during a fight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fight {
    /// Both players.
    pub fighters: [Fighter; 2],
    /// The camera, which also sets how far the players can go.
    pub camera: Camera,
    /// The random numbers.
    pub rng: Rng,
}

impl Fight {
    /// The start of a round. The numbers are those of the stages of Ryu and Ken.
    pub fn new(characters: [Character; 2], rng: Rng) -> Self {
        let camera = Camera { x: 448, y: 0, x_range: (256, 640), y_range: (0, 16) };
        let [one, two] = characters;
        let fighters =
            [Fighter::ready(one, camera.x + 104, true), Fighter::ready(two, camera.x + 280, false)];
        Self { fighters, camera, rng }
    }

    /// Advances one step with the input words of both players.
    pub fn step(&mut self, program: &Program, inputs: [u16; 2]) -> Result<(), DataError> {
        let before = [self.fighters[0].x, self.fighters[1].x];
        for (fighter, input) in self.fighters.iter_mut().zip(inputs) {
            fighter.count_standing_still(program, input, &mut self.rng)?;
        }
        // Who goes first is drawn on every step (`0x28446`).
        let order = if self.rng.next().is_multiple_of(2) { [1, 0] } else { [0, 1] };
        for i in order {
            let fighter = &mut self.fighters[i];
            fighter.step(program, inputs[i], &mut self.rng)?;
            fighter.keep_on_screen(self.camera.x, SCREEN_WIDTH);
        }
        self.update_sides();
        let moved = [0, 1].map(|i| ((self.fighters[i].x - before[i]) >> 16) as i16);
        push::separate(program, &mut self.fighters, moved)?;
        self.camera.follow(&self.fighters);
        Ok(())
    }

    /// Decides which way each player should face (`0x285C0`). Too close, nothing changes.
    fn update_sides(&mut self) {
        let [one, two] = &mut self.fighters;
        let distance = two.pixel_x() - one.pixel_x();
        if !(-0x18..=0x18).contains(&distance) {
            one.opponent_at_right = distance > 0;
            two.opponent_at_right = distance < 0;
        }
    }
}

impl Camera {
    /// Moves after the players (`0x83620`).
    fn follow(&mut self, fighters: &[Fighter; 2]) {
        let [one, two] = fighters;
        let (left, right) = if two.pixel_x() > one.pixel_x() { (one, two) } else { (two, one) };
        let left = left.pixel_x() - Fighter::HALF_WIDTH;
        let right = right.pixel_x() + Fighter::HALF_WIDTH;
        let center = SCREEN_WIDTH / 2;
        let wanted = match right - left {
            // Far apart: look at the point between them.
            0x100..0x180 => (left + right) / 2 - self.x - center,
            0x180.. => 0,
            // Otherwise keep both away from the edges.
            _ if right - self.x >= SCREEN_WIDTH - 0x40 => right - self.x - (SCREEN_WIDTH - 0x40),
            _ => (left - self.x - 0x40).min(0),
        };
        self.x = (self.x + wanted.clamp(-6, 6)).clamp(self.x_range.0, self.x_range.1);

        let highest = one.pixel_y().max(two.pixel_y()).min(0xA8);
        let wanted = match (highest - Fighter::GROUND) / 8 - self.y {
            3.. => 2,
            ..=-3 => -2,
            near => near,
        };
        self.y = (self.y + wanted).clamp(self.y_range.0, self.y_range.1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn fight(one: i16, two: i16) -> Fight {
        let mut fight = Fight::new([RYU, KEN], Rng::POWER_ON);
        fight.fighters = [Fighter::ready(RYU, one, true), Fighter::ready(KEN, two, false)];
        fight
    }

    fn follow(one: i16, two: i16) -> i16 {
        let mut fight = fight(one, two);
        fight.camera.follow(&fight.fighters);
        fight.camera.x - 448
    }

    #[test]
    fn the_camera_keeps_the_players_away_from_the_edges() {
        assert_eq!(follow(552, 728), 0);
        assert_eq!(follow(448 + 0x40 + 40 - 3, 600), -3);
        assert_eq!(follow(448, 600), -6);
        assert_eq!(follow(650, 448 + 320 - 40 + 5), 5);
        // Far apart, their center: (500 + 740) / 2 is 20 to the left of the middle.
        assert_eq!(follow(500, 740), -6);
        assert_eq!(follow(518, 760), -1);
        // As far as the screen allows.
        assert_eq!(follow(488, 792), 0);
    }

    #[test]
    fn the_camera_stops_at_the_ends_of_the_stage() {
        let mut fight = fight(300, 400);
        fight.camera.x = 258;
        fight.camera.follow(&fight.fighters);
        assert_eq!(fight.camera.x, 256);
    }

    #[test]
    fn the_players_turn_only_when_far_enough() {
        for (two, sides) in
            [(625, [true, false]), (624, [true, false]), (576, [true, false]), (575, [false, true])]
        {
            let mut fight = fight(600, two);
            fight.update_sides();
            assert_eq!(fight.fighters.map(|f| f.opponent_at_right), sides, "{two}");
        }
    }

    #[test]
    fn holding_a_direction_walks_and_holding_up_jumps() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], Rng::POWER_ON);
        let mut play = |inputs, steps| {
            (0..steps).for_each(|_| fight.step(&program, inputs).unwrap());
            fight.fighters.clone().map(|f| (f.pixel_x(), f.pixel_y(), f.state))
        };
        assert_eq!(play([0, 0], 5), [(552, 40, State::Stand), (728, 40, State::Stand)]);
        // Forward 2 pixels, back 3.
        let walked = play([input::RIGHT, input::RIGHT], 10);
        assert_eq!(walked, [(572, 40, State::Stand), (758, 40, State::Stand)]);
        let crouched = State::Crouch { rising: false };
        let [one, two] = play([input::DOWN, input::UP], 1);
        assert_eq!((one.2, two.2), (crouched, State::Jump(JumpPhase::Start)));
        // One step to leave the ground and 15 in the air, with a velocity of 8 - n pixels.
        assert_eq!(play([0, 0], 8)[1].1, 40 + 7 + 6 + 5 + 4 + 3 + 2 + 1);
        assert_eq!(play([0, 0], 8)[1].1, 41 - 1);
        assert_eq!(play([0, 0], 1)[1].2, State::Jump(JumpPhase::Landing(7)));
        assert_eq!(play([0, 0], 7)[1], (758, 40, State::Stand));
    }

    #[test]
    fn the_edge_of_the_screen_stops_the_players() {
        let program = test_program();
        let mut fight = Fight::new([fighter::TEST, fighter::TEST], Rng::POWER_ON);
        for _ in 0..200 {
            fight.step(&program, [input::LEFT, input::RIGHT]).unwrap();
        }
        let [one, two] = &fight.fighters;
        assert_eq!((one.wall, two.wall), (Some(Wall::Left), Some(Wall::Right)));
        assert_eq!(two.pixel_x() - one.pixel_x(), SCREEN_WIDTH - 80);
    }

    /// Made-up data: every animation is one pose of 4 steps.
    fn test_program() -> Program {
        let mut data = vec![0; 0x10_0000];
        let mut put = |address: u32, words: &[i16]| {
            for (i, word) in words.iter().enumerate() {
                data[address as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        // Actions 0-7, all of them with the same 4 variants.
        put(0x100, &[0x20; 8]);
        put(0x120, &[0x20; 4]);
        put(0x140, &[4, i16::MIN]);
        put(0x140 + 24, &[0, 0x140]);
        // Character 0: speed forward and back, and jumps, facing left.
        put(0x2_D1E6, &[-0x200, 0, 0x300, 0]);
        put(0x2_D066 + 16, &[0, 0, 0x800, 0x100, 0, 0, 0x800, 0x100]);
        put(0x2_87A0, &[0x0808; 8]);
        put(0x3_2C38, &[0x0808; 49]);
        Program::new(data)
    }
}
