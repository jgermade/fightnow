//! The messages of *Super Street Fighter II* for what a player has done, with their points (`0x5F9CE`).

use super::word;
use crate::{
    DataError,
    animation::Pose,
    fight::feats::Feat,
    rom::{Program, Table},
    sprite::{Drawn, Placement, Sprite},
};
use alloc::vec::Vec;

/// For each player and feat, its pose and its points in decimal digits.
const MESSAGES: [Table; 2] = [Table::only_super(0x5_FBC8), Table::only_super(0x5_FC08)];
/// Those of the combos are made from these sprites. The other ones have a number of two digits.
const COMBOS: [[Table; 2]; 2] = [
    [Table::only_super(0x5_FC64), Table::only_super(0x5_FCAA)],
    [Table::only_super(0x5_FCF2), Table::only_super(0x5_FD3A)],
];
/// Where the number of hits is.
const NUMBERS: [usize; 2] = [5, 6];
const DIGITS: u16 = 0x80B0;
/// The digits of that number.
const HITS: u16 = 0x8080;
const BLANK: u16 = 0x8020;
/// Where they come from, with their fraction, and where they stay.
const FROM: [i16; 2] = [-0xC0, 0x240];
const TO: [i16; 2] = [0x20, 0x160];
const Y: i16 = 0xA8;
const TIME: u8 = 120;

/// The message of a player.
#[derive(Clone)]
pub(super) struct Praise {
    sprite: Sprite,
    player: usize,
    /// With 16 fractional bits.
    x: i32,
    left: u8,
    moved: bool,
}

impl Praise {
    /// The message and its points. Those of a combo are given.
    pub fn new(
        program: &Program,
        player: usize,
        (feat, points): (Feat, u32),
    ) -> Result<(Self, u32), DataError> {
        let (sprite, points) = match feat {
            Feat::Combo(number) => (combo(program, player, (number, points))?, points),
            _ => {
                let number = match feat {
                    Feat::FirstAttack => 1,
                    Feat::Recovery => 2,
                    _ => 3,
                };
                let address = program.at(MESSAGES[player]) + 8 * number;
                let long = |address| program.u32(address).ok_or(DataError { address });
                let pose = Pose::read(program, long(address)?)?;
                let points = crate::fight::score::decimal(long(address + 4)?);
                (Sprite::read(program, pose.sprite)?, points)
            }
        };
        Ok((
            Self { sprite, player, x: i32::from(FROM[player]) << 16, left: TIME, moved: false },
            points,
        ))
    }

    /// Returns false when it ends.
    pub fn step(&mut self) -> bool {
        self.left -= 1;
        self.slide();
        self.left > 0
    }

    /// One that takes the place of another also does it in the step in which it comes.
    pub fn slide(&mut self) {
        self.moved = true;
        self.x += ((i32::from(TO[self.player]) << 16) - self.x) >> 3;
    }

    pub fn has_moved(&self) -> bool {
        self.moved
    }

    pub fn draw(&self) -> Drawn {
        let at = Placement::screen(((self.x >> 16) as i16, Y), (0, 0));
        self.sprite.draw(&Pose::default(), &at)
    }
}

/// `HIT COMBO` with its points and its number.
fn combo(
    program: &Program,
    player: usize,
    (number, points): (u8, u32),
) -> Result<Sprite, DataError> {
    let hits = u16::from(number) + 2;
    let template = program.at(COMBOS[usize::from(hits >= 10)][player]);
    let (count, attributes) = (word(program, template)?, word(program, template + 2)?);
    let mut codes = Vec::new();
    for address in (template + 10..).step_by(2) {
        match word(program, address)? {
            0xFFFF => break,
            code => codes.push(code),
        }
    }
    let digits: Vec<_> = (0..5).map(|place| (points / 10_u32.pow(place) % 10) as u16).collect();
    let used = digits.iter().rposition(|digit| *digit != 0).map_or(0, |last| last + 1);
    codes[..5].fill(BLANK);
    for (place, digit) in digits[..used].iter().enumerate() {
        // The positions of the second player go from right to left.
        codes[if player == 0 { used - 1 - place } else { place }] = DIGITS + digit;
    }
    if hits >= 10 {
        codes[5] = HITS + hits / 10;
        codes[6] = HITS + hits % 10;
    } else {
        codes[NUMBERS[player]] = HITS + hits;
    }
    let sprite = Sprite::from_codes(program, attributes, word(program, template + 4)?, &codes)?;
    Ok(Sprite { count, ..sprite })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::{vec, vec::Vec};

    /// Every message has the same nine places.
    fn program() -> Program {
        const LAYOUTS: usize = 0x9_727C;
        const LAYOUT: usize = 0x200;
        let mut data = vec![0; LAYOUTS + 0x700];
        let mut put = |address: usize, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[address + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        put(LAYOUTS, &[0, LAYOUT as u16]);
        put(LAYOUT + 2, &[8]);
        for place in 0..9 {
            put(LAYOUT + 8 + 4 * place, &[16 * place as u16, 0]);
        }
        for table in COMBOS.as_flattened() {
            let codes = [9, 0xC, 1, 0, 0, 1, 1, 1, 1, 1, 1, 1, 0x77, 0x78, 0xFFFF];
            put(table.0 as usize & 0xF_FFFF, &codes);
        }
        Program::super_game(data)
    }

    fn codes(player: usize, hits: u8, points: u32) -> Vec<u16> {
        let sprite = combo(&program(), player, (hits - 2, points)).unwrap();
        sprite.parts.iter().map(|part| part.code).collect()
    }

    #[test]
    fn a_combo_says_its_points_and_its_hits() {
        let blank = BLANK;
        let first = [0x80B1, 0x80B5, 0x80B0, 0x80B0, blank, 0x8083, 1, 0x77, 0x78];
        assert_eq!(codes(0, 3, 1500), first);
        // The places of the second player are the other way around.
        let second = [0x80B0, 0x80B0, 0x80B5, 0x80B1, blank, 1, 0x8083, 0x77, 0x78];
        assert_eq!(codes(1, 3, 1500), second);
        let many = [0x80B7, 0x80B0, 0x80B0, blank, blank, 0x8081, 0x8082, 0x77, 0x78];
        assert_eq!(codes(0, 12, 700), many);
    }

    #[test]
    fn a_message_comes_from_its_side_and_ends() {
        for (player, end) in TO.into_iter().enumerate() {
            let (mut one, points) = Praise::new(&program(), player, (Feat::Combo(0), 300)).unwrap();
            assert_eq!((points, one.has_moved()), (300, false));
            assert!(one.step() && one.has_moved());
            assert_eq!((one.x >> 16) as i16, FROM[player] + (end - FROM[player]) / 8);
            assert_eq!((0..200).take_while(|_| one.step()).count(), usize::from(TIME) - 2);
            assert!(((one.x >> 16) as i16 - end).abs() <= 1);
        }
    }
}
