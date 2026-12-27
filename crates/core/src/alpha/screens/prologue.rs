//! What who plays says before their first fight (`0x1F428`): their portrait, the character as in the fights, and some texts.

use super::{
    Contender,
    around::{Kind, Thing},
    backdrop::put_fight_colors,
    body::Body,
    piece::{self, ONE, PORTRAITS, Path, Piece, Trip, put_colors, put_look},
    text::Text,
};
use crate::{
    DataError,
    alpha::{
        character::{Character, byte, word},
        fight::Random,
        scene::Paint,
        sound::orders,
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::vec::Vec;

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Prologue {
    player: Contender,
    side: u8,
    /// Its background.
    look: u8,
    portrait: Piece,
    trip: Option<Trip>,
    around: Vec<Thing>,
    body: Body,
    stands: Piece,
    /// Which text comes now, where the last one of them is known.
    next: u32,
    is_last: bool,
    text: Option<Text>,
    state: State,
    left: i16,
    says: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waits,
    Starts,
    /// It is written, and then it is seen.
    Writes,
    Reads,
    Over,
}

/// The palettes of the character.
const BODY: usize = 8;
/// Those of the portrait of each side.
const PORTRAIT: u8 = 4;
/// Which texts each one says.
const NUMBERS: u32 = 0x1_F6A8;

impl Prologue {
    /// The one of who plays, at a side.
    pub fn new(
        program: &Memory,
        player: Contender,
        side: u8,
        look: u8,
        random: &mut Random,
    ) -> Result<Self, DataError> {
        const HEIGHT: i16 = 0x88;
        const ACROSS: [[Path; 2]; 2] = [
            [[-0x40, 0x70, 0x1515, -0x150], [0x1C0, 0x110, -0x1515, 0x150]],
            [[0x1C0, 0x70, -0x2B2B, 0x2B2], [-0x40, 0x110, 0x2B2B, -0x2B2]],
        ];
        // The fourth way should have been the opposite one, but its table is never read (`0x8436A`).
        const UPRIGHT: [Path; 2] = [[0x70, 0x188, -0x1E1E, 0x1E1], [0x110, -0x78, 0x1E1E, -0x1E1]];
        const STANDS: [[i16; 2]; 2] = [[0x100, 0x50], [0x80, 0x50]];
        const WAITS: i16 = 0x17;
        const LISTS: u32 = 0x30_1FA2;
        const FIRST: u32 = 0x19;
        let side = side & 1;
        let own = usize::from(side);
        let Character { index, style, .. } = player.character;
        let animation = Animation::row(program, LISTS, FIRST + 2 * style.colors(), index.into())?;
        let way = random.roll() & 3;
        let (place, trip) = if way & 2 == 0 {
            Trip::across(ACROSS[usize::from(way)][own], HEIGHT)
        } else {
            Trip::upright(UPRIGHT[own], HEIGHT)
        };
        let mut portrait = Piece::new(animation, place, PORTRAITS);
        portrait.looks_right = side == 0;
        portrait.paint = Paint::Further(PORTRAIT * side);
        let mut stands = Piece::new(Animation::default(), STANDS[own], 0);
        stands.looks_right = side != 0;
        stands.paint = Paint::Further(BODY as u8);
        const CROSSES: u8 = 0x10;
        const FALLS: Kind = Kind::Falling { floor: -0x10, has_others: true };
        let mut left = Thing::band(program, 0x27, FALLS, 0, -ONE)?;
        left.across = Some((2 * ONE, CROSSES));
        let mut right = Thing::band(program, 0x25, Kind::Rising, 0x180, ONE)?;
        right.across = Some((-2 * ONE, CROSSES));
        let mut around = alloc::vec![Thing::line(program)?, left, right];
        around.extend(Thing::edges(program)?);
        Ok(Self {
            player,
            side,
            look,
            portrait,
            trip: Some(trip),
            around,
            body: Body::new(program, player.character, 0)?,
            stands,
            next: NUMBERS + u32::from(word(program, NUMBERS + 2 * u32::from(index))?),
            is_last: false,
            text: None,
            state: State::Waits,
            left: WAITS,
            says: alloc::vec![orders::STOP_MUSIC],
        })
    }

    /// Whether nothing else is said.
    pub fn is_over(&self) -> bool {
        self.state == State::Over
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// Goes on for a step. A start button takes it all away.
    pub fn step(
        &mut self,
        program: &Memory,
        is_pressed: bool,
        is_skipped: bool,
    ) -> Result<(), DataError> {
        /// Another pose while they say the last text.
        const POSES: u32 = 0x9_48AE;
        const MUSIC: u16 = 0x18;
        let mut is_hurried = false;
        let mut has_started = false;
        match self.state {
            State::Waits => {
                self.left -= 1;
                if self.left < 0 {
                    self.state = State::Starts;
                    self.says.push(orders::track(MUSIC));
                }
            }
            State::Starts => {
                self.start(program)?;
                has_started = true;
            }
            State::Writes | State::Reads => {
                if !is_pressed {
                    self.left -= 1;
                }
                if is_skipped {
                    self.state = State::Over;
                } else if is_pressed || self.left < 0 {
                    is_hurried = true;
                    if self.state == State::Writes {
                        self.state = State::Reads;
                    } else {
                        self.state = State::Starts;
                        self.text = None;
                    }
                }
            }
            State::Over => {}
        }
        if let Some(trip) = &mut self.trip
            && trip.step(&mut self.portrait)
        {
            trip.end(&mut self.portrait);
            self.trip = None;
        }
        for thing in &mut self.around {
            thing.step(program)?;
        }
        if has_started && self.is_last {
            let pose = byte(program, POSES + u32::from(self.player.character.index))?;
            self.body = Body::new(program, self.player.character, pose)?;
        } else {
            self.body.step(program)?;
        }
        if let Some(text) = self.text.as_mut().filter(|_| !has_started) {
            text.step(is_hurried);
        }
        Ok(())
    }

    /// The next text, if there is one.
    fn start(&mut self, program: &Memory) -> Result<(), DataError> {
        const TEXTS: u32 = 0xC_C7E0;
        const PLACE: [i16; 2] = [0x39, 0x38];
        const PACES: [i8; 2] = [0, 1];
        const LASTS: i16 = 0xE0;
        const LAST: u8 = 0x80;
        let number = byte(program, self.next)?;
        if number == 0 {
            self.state = State::Over;
            return Ok(());
        }
        self.next += 1;
        self.is_last = number & LAST != 0;
        let own = u32::from(number & !LAST) - 1;
        let from = TEXTS + u32::from(word(program, TEXTS + 2 * own)?);
        self.text = Some(Text::new(program, from, PLACE, PACES)?);
        self.left = LASTS;
        self.state = State::Writes;
        Ok(())
    }

    /// The objects that draw it.
    pub fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        self.sides(program, 0)
    }

    /// The same with what each side has so many columns farther from the middle.
    pub fn sides(&self, program: &Memory, columns: i16) -> Result<Vec<Object>, DataError> {
        let is_right = self.side == 1;
        let mut objects = self.body.list(program, &self.stands.away(columns, !is_right), true)?;
        let around = self.around.iter().map(|one| match one.kind {
            Kind::Falling { .. } => one.piece.away(columns, false),
            Kind::Rising => one.piece.away(columns, true),
            _ => one.piece.clone(),
        });
        let all: Vec<_> = around.chain([self.portrait.away(columns, is_right)]).collect();
        objects.extend(piece::list(program, all.iter())?);
        objects.extend(self.text.iter().flat_map(Text::list));
        Ok(objects)
    }

    /// Puts its colors over the ones that there are.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        put_fight_colors(program, colors, self.look)?;
        self.player.paint(program, colors, usize::from(PORTRAIT * self.side))?;
        let Contender { character, has_kick_colors, .. } = self.player;
        let from = character.colors_at(program, has_kick_colors)?;
        put_colors(program, colors, BODY, from, 5)?;
        put_look(program, colors, self.look)
    }
}
