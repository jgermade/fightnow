//! What who plays alone and an opponent with whom they have something to settle say to each other, before the fight or after it
//! (`0xD39E`). It is seen over the stage, with the two of them behind.

use super::{
    around::BANDS,
    piece::{ONE, PORTRAITS, Piece},
    text::Text,
    versus::Contender,
};
use crate::{
    DataError,
    alpha::{
        character::{byte, long, word},
        ladder::{Ladder, Way},
        scene::{Paint, moved},
        stage::Animation,
    },
    rom::Memory,
    video::Object,
};
use alloc::vec::Vec;

/// When something is said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moment {
    /// Before the fight with the fifth opponent.
    Fifth,
    /// After it.
    AfterFifth,
    /// Before the one with the ninth one.
    Ninth,
    /// After it.
    AfterNinth,
    /// Before the fight with who works for the last one.
    Guard,
    /// Before the last one of all.
    Last,
}

impl Moment {
    /// Which of the texts it is for a character, if there is one.
    fn talk(self, program: &Memory, who: u8) -> Result<Option<u8>, DataError> {
        const NONE: u8 = 0xFF;
        let list = match self {
            Self::Fifth => 0xD62A,
            Self::Ninth => 0xD64A,
            Self::Last => 0xD66A,
            Self::AfterFifth => 0xD68A,
            Self::AfterNinth => 0xD6AA,
            Self::Guard => 0xD6CA,
        };
        Ok(Some(byte(program, list + u32::from(who))?).filter(|number| *number != NONE))
    }

    /// There is something to say to this character.
    pub(crate) fn is_told_to(self, program: &Memory, who: u8) -> Result<bool, DataError> {
        Ok(self.talk(program, who)?.is_some())
    }

    /// That of the fight with the current opponent of who plays alone, before it.
    pub fn before(ladder: &Ladder) -> Option<Self> {
        if ladder.way() != Way::Story {
            return None;
        }
        match ladder.beaten() {
            4 => Some(Self::Fifth),
            8 => Some(Self::Ninth),
            9 if ladder.is_guarded() => Some(Self::Guard),
            9 => Some(Self::Last),
            _ => None,
        }
    }

    /// That of the same fight, once it is over.
    pub fn after(self) -> Option<Self> {
        match self {
            Self::Fifth => Some(Self::AfterFifth),
            Self::Ninth => Some(Self::AfterNinth),
            _ => None,
        }
    }

    /// Whether who wins that fight says nothing to the one who has lost (`$163`).
    pub fn is_silent(self, who: u8) -> bool {
        let silent: u32 = match self {
            Self::Fifth | Self::AfterFifth => 0xE76B_FFFB,
            Self::Ninth | Self::AfterNinth => 0x3F4A_FB9B,
            Self::Guard => 0x2640_F310,
            Self::Last => 0,
        };
        silent >> who & 1 != 0
    }

    /// As a bit, to know which ones have already been seen (`$149`).
    pub fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// Who says each thing, and what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line(u16);

impl Line {
    fn is_of_computer(self) -> bool {
        self.0 >> 15 != 0
    }

    /// Their portrait is that of the character that they usually are.
    fn is_as_usual(self) -> bool {
        self.0 >> 14 & 1 != 0
    }
}

/// One of the two who talk: their portrait and what is behind the words.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Speaker {
    contender: Contender,
    /// Whose portrait it is.
    shown: Contender,
    side: u8,
    is_computer: bool,
    portrait: Piece,
    band: Piece,
    /// The last line that they have looked at.
    heard: Option<Line>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Waits,
    Takes,
    Tells,
    Stays,
    Leaves,
    Over,
}

/// The steps in which the portraits come and go.
const COMES: u8 = 0x10;
const GOES: u8 = 0xC;

/// What they say, line by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    /// Where the next line is.
    next: u32,
    speakers: [Speaker; 2],
    text: Option<Text>,
    /// The words are of the one at the right.
    is_at_right: bool,
    state: State,
    wait: u8,
    /// The steps that the portraits have done of those in which they come, or of those in which they go once it ends.
    moved: u8,
    is_leaving: bool,
}

impl Speaker {
    fn new(
        program: &Memory,
        contender: Contender,
        side: u8,
        is_computer: bool,
    ) -> Result<Self, DataError> {
        const BAND: u8 = 0x28;
        /// For the players and for the computer.
        const BAND_ROWS: [i16; 2] = [0xC0, 0x40];
        const ROWS: [i16; 2] = [0xC8, 0x48];
        const FROM: [i16; 2] = [-0x140, 0x2C0];
        const BANDS_FROM: [i16; 2] = [-0xC0, 0x240];
        const COLORS: [u8; 2] = [7, 0xB];
        let [own, row]: [usize; 2] = [side.into(), is_computer.into()];
        let animation = Animation::of(program, BANDS, BAND)?;
        let mut portrait = Piece::new(face(program, contender)?, [FROM[own], ROWS[row]], PORTRAITS);
        portrait.looks_right = side == 0;
        portrait.paint = Paint::Further(COLORS[own]);
        let band = Piece::new(animation, [BANDS_FROM[own], BAND_ROWS[row]], PORTRAITS);
        Ok(Self { contender, shown: contender, side, is_computer, portrait, band, heard: None })
    }

    fn come(&mut self) {
        const SPEED: i32 = 0x18 * ONE;
        let speed = if self.side == 0 { SPEED } else { -SPEED };
        self.portrait.x += speed;
        self.band.x += speed;
    }

    fn go(&mut self) {
        const SPEED: i32 = 8 * ONE;
        let speed = if self.is_computer { -SPEED } else { SPEED };
        self.portrait.y += speed;
        self.band.y += speed;
    }

    /// Their portrait can be another one in each line.
    fn hear(&mut self, program: &Memory, line: Line) -> Result<(), DataError> {
        const USUAL: u32 = Memory::encrypted(0x8_4AD2);
        if self.heard.replace(line) != Some(line) && line.is_of_computer() == self.is_computer {
            let mut seen = self.contender;
            if line.is_as_usual() {
                seen.character.index = byte(program, USUAL + u32::from(seen.character.index))?;
            }
            self.portrait.animation = face(program, seen)?;
            self.shown = seen;
        }
        Ok(())
    }
}

/// The picture of somebody.
fn face(program: &Memory, who: Contender) -> Result<Animation, DataError> {
    const LISTS: u32 = 0x30_1FA2;
    const FIRST: u32 = 0x13;
    let character = who.character;
    Animation::row(program, LISTS, FIRST + 2 * character.style.colors(), character.index.into())
}

impl Talk {
    /// What they say in a moment, if they say something. The computer moves the one of a side.
    pub fn new(
        program: &Memory,
        moment: Moment,
        contenders: [Contender; 2],
        computer: usize,
    ) -> Result<Option<Self>, DataError> {
        const LISTS: u32 = 0xD6EA;
        const WAIT: u8 = 0x18;
        let who = contenders[1 - computer].character.index;
        let Some(number) = moment.talk(program, who)? else { return Ok(None) };
        let next = LISTS + u32::from(word(program, LISTS + 2 * u32::from(number))?);
        let [first, second] = contenders;
        Ok(Some(Self {
            next,
            speakers: [
                Speaker::new(program, first, 0, computer == 0)?,
                Speaker::new(program, second, 1, computer == 1)?,
            ],
            text: None,
            is_at_right: false,
            state: State::Waits,
            wait: WAIT,
            moved: 0,
            is_leaving: false,
        }))
    }

    /// They have already gone.
    pub fn is_over(&self) -> bool {
        self.state == State::Over
    }

    /// The portraits are in their places.
    pub fn is_all_seen(&self) -> bool {
        !self.is_leaving && self.moved >= COMES
    }

    /// Goes on for a step, with whether some button has just been pressed, or the one of the start.
    pub fn step(
        &mut self,
        program: &Memory,
        is_pressed: bool,
        is_skipped: bool,
    ) -> Result<(), DataError> {
        const LASTS: u8 = 0xE1;
        self.wait = self.wait.saturating_sub(1);
        let mut line = None;
        let mut is_hurried = false;
        let ends = match self.state {
            State::Waits => {
                if self.wait == 0 {
                    self.state = State::Takes;
                }
                false
            }
            State::Takes => {
                line = Some(Line(word(program, self.next)?)).filter(|line| line.0 != 0);
                if let Some(line) = line.filter(|_| !is_skipped) {
                    self.next += 2;
                    self.text = Some(self.write(program, line)?);
                    self.is_at_right = self.speakers[1].is_computer == line.is_of_computer();
                    (self.state, self.wait) = (State::Tells, LASTS);
                }
                line.is_none()
            }
            State::Tells => {
                if is_pressed || self.wait == 0 {
                    self.state = State::Stays;
                    is_hurried = true;
                }
                false
            }
            State::Stays => {
                if is_pressed || self.wait == 0 {
                    self.state = State::Takes;
                    self.text = None;
                }
                false
            }
            State::Leaves => {
                if self.wait == 0 {
                    self.state = State::Over;
                }
                return self.move_all(program);
            }
            State::Over => return Ok(()),
        };
        let can_end = matches!(self.state, State::Takes | State::Tells | State::Stays);
        if ends || is_skipped && can_end {
            self.text = None;
            (self.state, self.wait) = (State::Leaves, COMES);
            line = None;
        }
        if let Some(text) = self.text.as_mut().filter(|_| line.is_none()) {
            text.step(is_hurried);
        }
        if let Some(line) = line {
            for one in &mut self.speakers {
                one.hear(program, line)?;
            }
        }
        self.move_all(program)
    }

    fn write(&self, program: &Memory, line: Line) -> Result<Text, DataError> {
        /// The English ones.
        const TEXTS: u32 = 0xD61A + 4;
        const PACE: [i8; 2] = [0, 1];
        const NUMBER: u16 = 0x3FF;
        const ROWS: [i16; 2] = [0xD8, 0x58];
        // Beside their portrait.
        const COLUMNS: [i16; 2] = [0x70, 0x10];
        let texts = long(program, TEXTS)?;
        let number = u32::from((line.0 & NUMBER) - 1);
        let from = texts + u32::from(word(program, texts + 2 * number)?);
        let is_computer = line.is_of_computer();
        let own = usize::from(self.speakers[1].is_computer == is_computer);
        Text::new(program, from, [COLUMNS[own], ROWS[usize::from(is_computer)]], PACE)
    }

    fn move_all(&mut self, program: &Memory) -> Result<(), DataError> {
        for one in &mut self.speakers {
            if self.is_leaving && self.moved < GOES {
                one.go();
            } else if !self.is_leaving && self.moved < COMES {
                one.come();
            }
            one.band.animation.step(program)?;
        }
        self.moved = self.moved.saturating_add(1);
        if self.state == State::Leaves && !self.is_leaving {
            (self.is_leaving, self.moved) = (true, 0);
        }
        Ok(())
    }

    /// What is behind the front of the stage, and what is over all of it. In a wide view the portraits and their words are so
    /// many columns farther from the middle, and what is behind them gets to both sides.
    pub fn lists(&self, program: &Memory, columns: i16) -> Result<[Vec<Object>; 2], DataError> {
        const MIDDLE: i32 = 0xC0 * ONE;
        const WIDTH: i32 = 0x180 * ONE;
        let [mut behind, mut front] = [Vec::new(), Vec::new()];
        if self.is_leaving && self.moved > GOES || self.state == State::Over {
            return Ok([behind, front]);
        }
        for one in self.speakers.iter().rev() {
            if columns == 0 {
                behind.extend(one.band.list(program)?);
            } else {
                // Three together, which come from farther.
                let x = MIDDLE + 3 * (one.band.x - MIDDLE);
                for x in [x - WIDTH, x, x + WIDTH] {
                    behind.extend(Piece { x, ..one.band.clone() }.list(program)?);
                }
            }
        }
        for one in self.speakers.iter().rev() {
            front.extend(one.portrait.away(columns, one.side == 1).list(program)?);
        }
        if let Some(text) = &self.text {
            let away = if self.is_at_right { columns } else { -columns };
            front.extend(moved(text.list(), away));
        }
        Ok([behind, front])
    }

    /// Puts the colors of the portraits over the ones that there are.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const FIRST: [usize; 2] = [7, 0xB];
        for (one, to) in self.speakers.iter().zip(FIRST) {
            one.shown.paint(program, colors, to)?;
        }
        Ok(())
    }
}
