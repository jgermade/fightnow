//! Who fights now (`0x1F0EA`): the two portraits come from both sides, the letters fall between them, and then the names.

use super::{
    piece::{self, COMMON, ONE, PORTRAITS, Piece, put_colors},
    wipe::{Tint, Wipe, tiles},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Frame, List, word},
        scene::Paint,
        sprite::Sprite,
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::{FLIP_X, Object},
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

/// The lists with the letters, the names, and what is behind them.
const LETTERS: u32 = 0x2F_3B20;
const NAMES: u32 = 0x8_7352;
const FRAMES: u32 = 0x8_4B20;
/// The portraits.
const LISTS: u32 = 0x30_1FA2;

/// How something gets to its place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Trip {
    is_across: bool,
    /// Of 256 parts.
    speed: i16,
    /// What it loses.
    more: i16,
    stops: i16,
}

/// One that goes across (where it starts, where it stops, the speed and what is added to it), or up and down (where it is across, where
/// it starts, and the same).
type Path = [i16; 4];

impl Trip {
    fn across([from, stops, speed, more]: Path, y: i16) -> ([i16; 2], Self) {
        ([from, y], Self { is_across: true, speed, more, stops })
    }

    fn upright([x, from, speed, more]: Path, stops: i16) -> ([i16; 2], Self) {
        ([x, from], Self { is_across: false, speed, more, stops })
    }

    /// It says whether it has got there (`0x84BD2` and `0x84C00`).
    fn step(&mut self, piece: &mut Piece) -> bool {
        let at = if self.is_across { &mut piece.x } else { &mut piece.y };
        *at += i32::from(self.speed) << 8;
        self.speed = self.speed.wrapping_add(self.more);
        let left = ((*at >> 16) as i16).wrapping_sub(self.stops);
        left == 0 || left ^ self.speed >= 0
    }

    fn end(&self, piece: &mut Piece) {
        let at = if self.is_across { &mut piece.x } else { &mut piece.y };
        *at = i32::from(self.stops) * ONE;
    }
}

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
    state: State,
    piece: Piece,
    trip: Option<Trip>,
    /// Some of them are not a portrait, but the character as in the fights.
    body: Option<Body>,
    is_seen: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Body {
    frame: Frame,
    left: u8,
    part: u16,
}

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Versus {
    contenders: [Contender; 2],
    champion: usize,
    things: Vec<Thing>,
    /// What has already come (`$13`).
    come: u8,
    /// How long it is still seen, when everything has come.
    left: Option<u8>,
    is_hurried: bool,
    wipe: Option<Wipe>,
    says: Option<Order>,
}

/// Those that have to come before others.
const ALL_PORTRAITS: u8 = 3;
const ALL_BANDS: u8 = 0x1F;
const ALL: u8 = 0x7F;

/// Palettes of each portrait.
const COLORS: usize = 4;

impl Versus {
    /// The one of two characters. There are four ways of coming, and what covers it at the end has the style of who won the last
    /// match, or of the first one.
    pub fn new(
        program: &Memory,
        contenders: [Contender; 2],
        champion: usize,
        way: u8,
    ) -> Result<Self, DataError> {
        const PORTRAIT_HEIGHT: i16 = 0x88;
        // Of each side.
        const ACROSS: [[Path; 2]; 2] = [
            [[-0x40, 0x40, 0xF0F, -0xF0], [0x1C0, 0x140, -0xF0F, 0xF0]],
            [[0x1C0, 0x40, -0x2D2D, 0x2D2], [-0x40, 0x140, 0x2D2D, -0x2D2]],
        ];
        const UPRIGHT: [[Path; 2]; 2] = [
            [[0x40, 0x188, -0x1E1E, 0x1E1], [0x140, -0x78, 0x1E1E, -0x1E1]],
            [[0x40, -0x78, 0x1E1E, -0x1E1], [0x140, 0x188, -0x1E1E, 0x1E1]],
        ];
        const BAND_HEIGHT: i16 = 0x1C;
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

        let is_upright = way & 2 != 0;
        let mut things = Vec::new();
        let mut add = |kind, side: u8, animation, (place, trip): ([i16; 2], Option<Trip>), part| {
            let mut piece = Piece::new(animation, place, part);
            piece.paint = Paint::Further(match kind {
                Kind::Portrait => COLORS as u8 * side,
                Kind::Band | Kind::Style => side,
                _ => 0,
            });
            let state = if kind == Kind::Portrait { State::Moves } else { State::Waits };
            things.push(Thing { kind, side, state, piece, trip, body: None, is_seen: false });
        };
        let with = |(place, trip)| (place, Some(trip));
        // The first ones are in front of the rest.
        for side in 0..2 {
            let animation = Animation::of(program, LETTERS, 0x1C)?;
            add(Kind::Name, side, animation, (NAME[usize::from(side)], None), COMMON);
        }
        for (side, one) in (0..).zip(contenders) {
            if one.hides_style {
                continue;
            }
            let animation = FRAME_OF_STYLE + one.character.style.colors() * Animation::FRAME;
            let animation = Animation::at(program, FRAMES + animation)?;
            let trip = with(Trip::across(STYLES[usize::from(side)], STYLE_HEIGHT));
            add(Kind::Style, side, animation, trip, PORTRAITS);
        }
        let animation = Animation::of(program, LETTERS, 0x1D)?;
        add(Kind::Letters, 0, animation, with(Trip::upright(FALL, LANDS)), COMMON);
        for side in 0..2 {
            let at = usize::from(side);
            let trip = if is_upright {
                Trip::across(BANDS_ACROSS[at], BAND_HEIGHT)
            } else {
                Trip::upright(BANDS_UPRIGHT[at], BAND_HEIGHT)
            };
            add(Kind::Band, side, Animation::of(program, FRAMES, 0)?, with(trip), PORTRAITS);
        }
        for (side, one) in (0..).zip(contenders) {
            let at = usize::from(side);
            let trip = if is_upright {
                Trip::upright(UPRIGHT[usize::from(way & 1)][at], PORTRAIT_HEIGHT)
            } else {
                Trip::across(ACROSS[usize::from(way & 1)][at], PORTRAIT_HEIGHT)
            };
            let list = LISTS + 2 * (FIRST_PORTRAITS + 2 * one.character.style.colors());
            let own = Animation::FRAME * u32::from(one.character.index);
            let animation = Animation::at(program, LISTS + u32::from(word(program, list)?) + own)?;
            add(Kind::Portrait, side, animation, with(trip), PORTRAITS);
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
                let character = contenders[usize::from(thing.side)].character;
                let frame = character.first_frame(program, List::Common, ANIMATION)?;
                let part = character.part(program)?;
                thing.body = Some(Body { frame, left: frame.steps, part });
            }
        }
        Ok(Self {
            contenders,
            champion: champion & 1,
            things,
            come: 0,
            left: None,
            is_hurried: false,
            wipe: None,
            says: None,
        })
    }

    /// What covers it at the end.
    pub fn wipe(&self) -> Option<&Wipe> {
        self.wipe.as_ref()
    }

    /// What the sound board has to do, once.
    pub fn take_order(&mut self) -> Option<Order> {
        self.says.take()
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
            self.wipe = Some(Wipe::new(program, self.contenders[self.champion].character.style)?);
        }
        // The bodies do not move behind what covers them.
        let moves = self.wipe.is_none() || leaves;
        // What is behind goes first.
        for thing in self.things.iter_mut().rev() {
            let name = self.contenders[usize::from(thing.side)].character.index;
            thing.step(program, &mut self.come, self.is_hurried, name)?;
            if let (true, Some(body)) = (moves, &mut thing.body) {
                body.step(program)?;
            }
        }
        Ok(())
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for thing in self.things.iter().rev().filter(|one| one.is_seen) {
            objects.extend(piece::list(program, core::iter::once(&thing.piece))?);
            if let Some(body) = &thing.body {
                objects.extend(body.list(program, thing)?);
            }
        }
        if let Some(wipe) = &self.wipe {
            objects.extend(wipe.list(program, tiles(&objects))?);
        }
        Ok(objects)
    }

    /// Puts its colors over the ones that there are.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const PORTRAITS: u32 = 0x34_CDD4;
        const PORTRAIT_BYTES: u32 = COLORS as u32 * 32;
        const STYLES: u32 = 0x35_CC34 + 0x125 * 32;
        const STYLE: usize = 12;
        for (side, one) in self.contenders.iter().enumerate() {
            let Character { index, style, .. } = one.character;
            let look = 2 * style.colors() + u32::from(one.has_kick_colors);
            let own = u32::from(word(program, PORTRAITS + 2 * u32::from(index))?);
            let from = PORTRAITS + own + PORTRAIT_BYTES * look;
            put_colors(program, colors, COLORS * side, from, COLORS)?;
            let from = STYLES + 32 * style.colors() - 32;
            put_colors(program, colors, STYLE + side, from, 1)?;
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

impl Body {
    fn step(&mut self, program: &Memory) -> Result<(), DataError> {
        self.left = self.left.wrapping_sub(1);
        if self.left == 0
            && let Some(next) = self.frame.next(program)?
        {
            self.frame = Frame::read(program, next)?;
            self.left = self.frame.steps;
        }
        Ok(())
    }

    fn list(&self, program: &Memory, portrait: &Thing) -> Result<Vec<Object>, DataError> {
        const BEHIND: u16 = 0x2000;
        const DOWN: i32 = 0x60;
        let mut piece = portrait.piece.clone();
        piece.y -= DOWN * ONE;
        let picture = Sprite::read(program, self.frame.sprite)?;
        let flip = if piece.looks_right { FLIP_X } else { 0 };
        let mut objects = picture.compose(piece.place(), flip, self.part);
        for one in &mut objects {
            one.x |= BEHIND;
            one.attributes = piece.paint.apply(one.attributes);
        }
        Ok(objects)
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
