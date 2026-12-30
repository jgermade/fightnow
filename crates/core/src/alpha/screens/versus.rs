//! Who fights now (`0x1F0EA`): the two portraits come from both sides, the letters fall between them, and then the names.

use super::{
    backdrop::put_fight_colors,
    body::Body,
    piece::{self, COMMON, ONE, PORTRAITS, Path, Piece, Trip, put_colors},
    wipe::{Tint, Wipe, tiles},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Style, word},
        scene::Paint,
        sound::orders,
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::vec::Vec;

/// Somebody who is going to fight.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contender {
    /// Who they are.
    pub character: Character,
    /// They have the colors of the kicks (`$128`).
    pub has_kick_colors: bool,
    /// They are one of the last ones that the computer moves, who do not say their style.
    pub hides_style: bool,
}

impl Contender {
    /// The colors of their portrait (`0x1F75C`).
    pub(super) fn paint(
        &self,
        program: &Memory,
        colors: &mut [u16],
        to: usize,
    ) -> Result<(), DataError> {
        const PORTRAITS: u32 = 0x34_CDD4;
        const PORTRAIT_BYTES: u32 = COLORS as u32 * 32;
        let Character { index, style, .. } = self.character;
        let look = 2 * style.colors() + u32::from(self.has_kick_colors);
        let own = u32::from(word(program, PORTRAITS + 2 * u32::from(index))?);
        put_colors(program, colors, to, PORTRAITS + own + PORTRAIT_BYTES * look, COLORS)
    }
}

/// The lists with the letters, the names, and what is behind them.
const LETTERS: u32 = 0x2F_3B20;
const NAMES: u32 = 0x8_7352;
const FRAMES: u32 = 0x8_4B20;
/// The portraits.
const LISTS: u32 = 0x30_1FA2;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Portrait,
    Letters,
    /// What is behind each name.
    Band,
    /// The band opens, and then the name is over it.
    Name,
    Style,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waits,
    Moves,
    Stays,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Thing {
    kind: Kind,
    side: u8,
    /// Whose it is, among all of them.
    who: u8,
    state: State,
    piece: Piece,
    trip: Option<Trip>,
    /// Some of them are not a portrait, but the character as in the fights.
    body: Option<Body>,
    is_seen: bool,
}

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versus {
    /// Those who fight, and at which side. With a friend, who plays is the first one, and the friend the last one.
    people: Vec<(Contender, u8)>,
    champion: usize,
    look: u8,
    things: Vec<Thing>,
    /// What has already come (`$13`).
    come: u8,
    /// How long it is still seen, when everything has come.
    left: Option<u8>,
    is_hurried: bool,
    wipe: Option<Wipe>,
    says: Option<Order>,
    /// They are going to talk before the fight, which has other music (`$178`).
    comes_talk: bool,
}

/// Those that have to come before others.
const ALL_PORTRAITS: u8 = 3;
const ALL_BANDS: u8 = 0x1F;
const ALL: u8 = 0x7F;

/// Palettes of each portrait.
const COLORS: usize = 4;

impl Versus {
    /// The one of two characters. There are four ways of coming, and what covers it at the end has the style of who won the last
    /// match, or of the first one. The background has a look. One of them can have a friend, with the side where they are.
    pub fn new(
        program: &Memory,
        contenders: [Contender; 2],
        friend: Option<(usize, Contender)>,
        champion: usize,
        way: u8,
        look: u8,
    ) -> Result<Self, DataError> {
        const PORTRAIT_HEIGHT: i16 = 0x88;
        // Of each side, and then the ones of two friends: both of the first side, and both of the other one.
        const ACROSS: [[Path; 6]; 2] = [
            [
                [-0x40, 0x40, 0xF0F, -0xF0],
                [0x1C0, 0x140, -0xF0F, 0xF0],
                [-0x40, 0x30, 0xD0D, -0xD0],
                [-0x40, 0x60, 0x1313, -0x130],
                [0x1C0, 0x150, -0xD0D, 0xD0],
                [0x1C0, 0x120, -0x1313, 0x130],
            ],
            [
                [0x1C0, 0x40, -0x2D2D, 0x2D2],
                [-0x40, 0x140, 0x2D2D, -0x2D2],
                [0x1C0, 0x30, -0x2F2F, 0x2F2],
                [0x1C0, 0x60, -0x2A2A, 0x2A2],
                [-0x40, 0x150, 0x2F2F, -0x2F2],
                [-0x40, 0x120, 0x2A2A, -0x2A2],
            ],
        ];
        // The fourth way should have been the opposite one, but its table is never read (`0x8436A`).
        const DOWN: Path = [0, 0x188, -0x1E1E, 0x1E1];
        const UP: Path = [0, -0x78, 0x1E1E, -0x1E1];
        const BAND_HEIGHT: i16 = 0x1C;
        /// By number, when there are three.
        const BAND_HEIGHTS: [i16; 3] = [0x24, 0x14, 0x1C];
        const BANDS_FROM: [[i16; 2]; 3] = [[0xFC, 0x24], [0xE8, 0x12], [0xF4, 0x1C]];
        const NAME_HEIGHTS: [i16; 3] = [0x27, 0x17, 0x1F];
        const LOWER_STYLE: i16 = 0x35;
        const BANDS_ACROSS: [Path; 2] =
            [[-0x50, 0x50, 0x12D2, -0x12D], [0x1D0, 0x130, -0x12D2, 0x12D]];
        const BANDS_UPRIGHT: [Path; 2] =
            [[0x50, 0xF4, -0x1969, 0x196], [0x130, 0xF4, -0x1969, 0x196]];
        const STYLE_HEIGHT: i16 = 0x2D;
        const STYLES: [Path; 2] = [[-0x38, 0x58, 0x12D2, -0x12D], [0x1C8, 0x128, -0x12D2, 0x12D]];
        const NAME: [[i16; 2]; 2] = [[0x58, 0x1F], [0x128, 0x1F]];
        const FALL: Path = [0xC0, 0x180, -0x1E1E, 0x1E1];
        const LANDS: i16 = 0x80;
        /// Palettes that the bands use before the name comes.
        const OPENING: u8 = 0x1B;

        let mut people: Vec<_> = contenders.into_iter().zip(0..).collect();
        // Which one of the three each one is for the game: the friends are the first two.
        let mut numbers = [0, 1, 2];
        if let Some((side, friend)) = friend {
            if side == 1 {
                people.swap(0, 1);
            }
            people.push((friend, side as u8));
            numbers = [side, 2, 1 - side];
        }
        let is_of_three = friend.is_some();
        let is_upright = way & 2 != 0;
        let mut things = Vec::new();
        let mut add = |kind,
                       (who, side): (usize, u8),
                       animation,
                       (place, trip): ([i16; 2], Option<Trip>),
                       part| {
            let mut piece = Piece::new(animation, place, part);
            piece.paint = Paint::Further(match kind {
                Kind::Portrait => (COLORS * numbers[who]) as u8,
                Kind::Band | Kind::Style => side,
                _ => 0,
            });
            let state = if kind == Kind::Portrait { State::Moves } else { State::Waits };
            let who = who as u8;
            things.push(Thing { kind, side, who, state, piece, trip, body: None, is_seen: false });
        };
        let with = |(place, trip)| (place, Some(trip));
        // The first ones are in front of the rest.
        for (who, &(_, side)) in people.iter().enumerate() {
            let animation = Animation::of(program, LETTERS, 0x1C)?;
            let [x, usual] = NAME[usize::from(side)];
            let y = if is_of_three { NAME_HEIGHTS[numbers[who]] } else { usual };
            add(Kind::Name, (who, side), animation, ([x, y], None), COMMON);
        }
        for (who, &(one, side)) in people.iter().enumerate().take(2) {
            if one.hides_style {
                continue;
            }
            let animation = FRAME_OF_STYLE + one.character.style.colors() * Animation::FRAME;
            let animation = Animation::at(program, FRAMES + animation)?;
            let height = if is_of_three { LOWER_STYLE } else { STYLE_HEIGHT };
            let trip = with(Trip::across(STYLES[usize::from(side)], height));
            add(Kind::Style, (who, side), animation, trip, PORTRAITS);
        }
        let animation = Animation::of(program, LETTERS, 0x1D)?;
        add(Kind::Letters, (0, 0), animation, with(Trip::upright(FALL, LANDS)), COMMON);
        for (who, &(_, side)) in people.iter().enumerate() {
            let at = usize::from(side);
            let number = numbers[who];
            let trip = if is_upright {
                let height = if is_of_three { BAND_HEIGHTS[number] } else { BAND_HEIGHT };
                Trip::across(BANDS_ACROSS[at], height)
            } else if is_of_three {
                let [x, _, speed, more] = BANDS_UPRIGHT[at];
                let [from, stops] = BANDS_FROM[number];
                Trip::upright([x, from, speed, more], stops)
            } else {
                Trip::upright(BANDS_UPRIGHT[at], BAND_HEIGHT)
            };
            add(Kind::Band, (who, side), Animation::of(program, FRAMES, 0)?, with(trip), PORTRAITS);
        }
        for (who, &(one, side)) in people.iter().enumerate() {
            let at = match (is_of_three && who != 1, side) {
                (true, 0) => 2 + numbers[who],
                (true, _) => 5 - numbers[who],
                (false, _) => usize::from(side),
            };
            let trip = if is_upright {
                let [_, from, speed, more] = if side == 0 { DOWN } else { UP };
                // It is where it stops with the first way.
                Trip::upright([ACROSS[0][at][1], from, speed, more], PORTRAIT_HEIGHT)
            } else {
                Trip::across(ACROSS[usize::from(way & 1)][at], PORTRAIT_HEIGHT)
            };
            let list = LISTS + 2 * (FIRST_PORTRAITS + 2 * one.character.style.colors());
            let own = Animation::FRAME * u32::from(one.character.index);
            let animation = Animation::at(program, LISTS + u32::from(word(program, list)?) + own)?;
            add(Kind::Portrait, (who, side), animation, with(trip), PORTRAITS);
        }
        for thing in &mut things {
            thing.piece.looks_right = match thing.kind {
                Kind::Portrait => thing.side == 0,
                Kind::Band => thing.side != 0,
                _ => false,
            };
            if thing.kind == Kind::Name {
                thing.piece.paint = Paint::Only(OPENING + thing.side);
            }
            if thing.kind == Kind::Portrait && thing.piece.animation.mark[1] != 0 {
                const ANIMATION: u8 = 0x2A;
                let character = people[usize::from(thing.who)].0.character;
                thing.body = Some(Body::new(program, character, ANIMATION)?);
            }
        }
        // Who comes alone against two also covers the screen (`0x337B6`).
        let champion = friend.map_or(champion & 1, |(side, _)| 1 - side);
        Ok(Self {
            people,
            champion,
            look,
            things,
            come: 0,
            left: None,
            is_hurried: false,
            wipe: None,
            says: None,
            comes_talk: false,
        })
    }

    /// Something covers all of it.
    pub fn is_over(&self) -> bool {
        self.wipe.as_ref().is_some_and(Wipe::is_covered)
    }

    /// What covers it at the end.
    pub fn wipe(&self) -> Option<&Wipe> {
        self.wipe.as_ref()
    }

    /// What the sound board has to do, once.
    pub fn take_order(&mut self) -> Option<Order> {
        self.says.take()
    }

    /// The music fades when it is over, as there is a talk after it.
    pub fn expect_talk(&mut self) {
        self.comes_talk = true;
    }

    /// Goes on for a step.
    pub fn step(&mut self, program: &Memory, is_pressed: bool) -> Result<(), DataError> {
        const STAYS: u8 = 0xC0;
        let mut leaves = false;
        match (&mut self.wipe, &mut self.left) {
            (Some(wipe), _) => {
                wipe.step(program, is_pressed)?;
                self.says = wipe.take_order();
            }
            (None, None) if is_pressed || self.come == ALL => {
                self.is_hurried |= is_pressed;
                self.left = Some(STAYS);
            }
            (None, None) => {}
            (None, Some(left)) => {
                if !is_pressed {
                    *left -= 1;
                }
                leaves = is_pressed || *left == 0;
            }
        }
        if leaves {
            self.says = self.comes_talk.then_some(orders::TALK_ENDS);
            let champion = self.people.iter().find(|one| usize::from(one.1) == self.champion);
            let style = champion.map_or(Style::A, |one| one.0.character.style);
            self.wipe = Some(Wipe::new(program, style)?);
        }
        // The bodies do not move behind what covers them.
        let moves = self.wipe.is_none() || leaves;
        // What is behind goes first.
        for thing in self.things.iter_mut().rev() {
            let name = self.people[usize::from(thing.who)].0.character.index;
            thing.step(program, &mut self.come, self.is_hurried, name)?;
            if let (true, Some(body)) = (moves, &mut thing.body) {
                body.step(program)?;
            }
        }
        Ok(())
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = self.sides(program, 0)?;
        if let Some(wipe) = &self.wipe {
            objects.extend(wipe.list(program, tiles(&objects))?);
        }
        Ok(objects)
    }

    /// Those that draw it before something covers it, with what each side has so many columns farther from the middle.
    pub fn sides(&self, program: &Memory, columns: i16) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for thing in self.things.iter().rev().filter(|one| one.is_seen) {
            let is_apart = matches!(thing.kind, Kind::Portrait | Kind::Name | Kind::Style);
            let away = thing.piece.away(if is_apart { columns } else { 0 }, thing.side == 1);
            objects.extend(piece::list(program, core::iter::once(&away))?);
            if let Some(body) = &thing.body {
                const BEHIND: u16 = 0x2000;
                const DOWN: i32 = 0x60;
                let mut piece = Piece { priority: BEHIND, ..away };
                piece.y -= DOWN * ONE;
                objects.extend(body.list(program, &piece, true)?);
            }
        }
        Ok(objects)
    }

    /// Puts its colors over the ones that there are.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const STYLES: u32 = 0x35_CC34 + 0x125 * 32;
        const STYLE: usize = 12;
        put_fight_colors(program, colors, self.look)?;
        for thing in self.things.iter().filter(|one| one.kind == Kind::Portrait) {
            let Paint::Further(palette) = thing.piece.paint else { continue };
            self.people[usize::from(thing.who)].0.paint(program, colors, palette.into())?;
        }
        for (one, side) in self.people.iter().take(2) {
            let from = STYLES + 32 * one.character.style.colors() - 32;
            put_colors(program, colors, STYLE + usize::from(*side), from, 1)?;
        }
        if let Some(wipe) = &self.wipe {
            wipe.paint(program, colors)?;
        }
        Ok(())
    }

    /// Whether the picture is all white.
    pub fn is_white(&self) -> bool {
        self.wipe.as_ref().is_some_and(|wipe| wipe.tint() == Tint::White)
    }
}

/// Where the portraits with style X are in their list.
const FIRST_PORTRAITS: u32 = 0x19;
/// From the list of the bands, where the letters of the first style are.
const FRAME_OF_STYLE: u32 = 0x28;

impl Thing {
    fn step(
        &mut self,
        program: &Memory,
        come: &mut u8,
        is_hurried: bool,
        character: u8,
    ) -> Result<(), DataError> {
        let (needs, bit) = match self.kind {
            Kind::Portrait => (0, Some(self.side)),
            Kind::Letters => (ALL_PORTRAITS, Some(2)),
            Kind::Band => (ALL_PORTRAITS, Some(3 + self.side)),
            Kind::Name => (ALL_BANDS, Some(5 + self.side)),
            Kind::Style => (ALL_BANDS, None),
        };
        let was_waiting = self.state == State::Waits;
        let arrives = match self.state {
            State::Waits if is_hurried => true,
            State::Waits => {
                if *come == needs {
                    self.state = State::Moves;
                }
                return Ok(());
            }
            State::Moves if is_hurried => true,
            State::Moves => match &mut self.trip {
                Some(trip) => trip.step(&mut self.piece),
                None => {
                    self.piece.animation.step(program)?;
                    self.piece.animation.is_over()
                }
            },
            State::Stays => false,
        };
        if arrives {
            self.state = State::Stays;
            if let Some(trip) = &self.trip {
                trip.end(&mut self.piece);
            } else {
                // The third list is the one in English.
                let list = NAMES + u32::from(word(program, NAMES + 4)?);
                let at = list + Animation::FRAME * u32::from(character);
                self.piece.animation = Animation::at(program, at)?;
                self.piece.paint = Paint::Further(self.side);
                self.piece.part = PORTRAITS;
                self.piece.y -= 3 * ONE;
            }
            *come |= bit.map_or(0, |bit| 1 << bit);
        }
        self.is_seen = !was_waiting;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trip_goes_slower_until_its_place() {
        let animation = Animation::default();
        let (place, mut trip) = Trip::across([-0x40, 0x40, 0xF0F, -0xF0], 0x88);
        let mut piece = Piece::new(animation, place, 0);
        let mut last = piece.x;
        let mut steps = 1;
        while !trip.step(&mut piece) {
            assert!(piece.x > last, "it goes on to the right");
            (last, steps) = (piece.x, steps + 1);
            assert!(steps < 60, "it gets there");
        }
        trip.end(&mut piece);
        assert_eq!((piece.x >> 16, piece.y >> 16), (0x40, 0x88));
    }
}
