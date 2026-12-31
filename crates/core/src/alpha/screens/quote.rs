//! What the one who has won a match says (`0xA5D4`): their portrait over the stage, which is darker, and a text.

use super::{
    around::{Kind, Thing},
    darken,
    piece::{BEHIND, ONE, PORTRAITS, put_colors, put_look},
    text::Text,
    wipe::{Tint, Wipe, tiles},
};
use crate::{
    DataError,
    alpha::{
        character::{Character, Style, byte, long, word},
        fight::Random,
        sound::orders::{self, announcer},
        sprite::{ADDED_PART, ADDED_TILES, Block, Sprite},
        stage::Animation,
    },
    rom::Memory,
    sound::second::Order,
    video::Object,
};
use alloc::{vec, vec::Vec};

/// Who has won.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Won {
    /// Who talks.
    pub character: Character,
    /// They have the colors of the kicks (`$128`).
    pub has_kick_colors: bool,
    /// The computer moves them.
    pub is_computer: bool,
    /// Matches that they have won, one after the other.
    pub streak: u8,
    /// Who has lost is asked afterwards whether they go on (`$B8`).
    pub asks: bool,
    /// Who has lost is also a player.
    pub has_beaten_player: bool,
    /// They say nothing, because they have already talked (`$163`).
    pub is_silent: bool,
    /// How who covers it at the end fights, if it is not who talks: the next one who comes against two (`0x337B6`).
    pub next: Option<Style>,
}

/// The screen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quote {
    won: Won,
    /// Which background they have behind the portrait (`$176`).
    look: u8,
    /// Where the text is in the program.
    from: u32,
    text: Option<Text>,
    things: Vec<Thing>,
    state: State,
    left: i16,
    /// The text has to be all there.
    is_hurried: bool,
    wipe: Option<Wipe>,
    says: Vec<Order>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Comes,
    Starts,
    /// They talk, and then what they have said is seen.
    Talks,
    Reads,
    Leaves,
    Covers,
}

/// A remark of the announcer (`0x3CC8`). The last one is not said again.
pub fn announce(last: &mut u8, random: &mut Random) -> Order {
    const REMARKS: u16 = 0x120;
    const REMARK: u8 = 0xF;
    let next = random.roll() & REMARK;
    *last = if next == *last { (next + 8) & REMARK } else { next };
    announcer(REMARKS + u16::from(*last))
}

impl Quote {
    /// The one of somebody. The last remark of the announcer is not said twice.
    pub fn new(
        program: &Memory,
        won: Won,
        remark: &mut u8,
        random: &mut Random,
    ) -> Result<Self, DataError> {
        /// The look of each character.
        const LOOKS: u32 = Memory::encrypted(0xB632);
        const MUSIC: u16 = 4;
        let mut look = byte(program, LOOKS + u32::from(won.character.index & 0x1F))?;
        // With so many matches it can be any of them.
        if !won.is_computer && won.streak & 3 == 3 {
            look = random.roll() & 3;
        }
        let mut says = vec![orders::STOP_MUSIC, orders::track(MUSIC)];
        if !won.asks {
            says.push(announce(remark, random));
        }
        Ok(Self {
            won,
            look,
            from: 0,
            text: None,
            things: Vec::new(),
            state: State::Comes,
            left: 0,
            is_hurried: false,
            wipe: None,
            says,
        })
    }

    /// What the sound board has to do, once.
    pub fn take_orders(&mut self) -> Vec<Order> {
        core::mem::take(&mut self.says)
    }

    /// The background that goes with who talks, which the next screens also have.
    pub fn look(&self) -> u8 {
        self.look
    }

    /// Everything has been said, and nothing else is seen: something covers it, or they are asked whether they go on.
    pub fn is_over(&self) -> bool {
        if self.won.asks {
            self.state == State::Leaves
        } else {
            self.wipe.as_ref().is_some_and(Wipe::is_covered)
        }
    }

    /// What covers it at the end.
    pub fn wipe(&self) -> Option<&Wipe> {
        self.wipe.as_ref()
    }

    /// Goes on for a step.
    pub fn step(
        &mut self,
        program: &Memory,
        is_pressed: bool,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const LASTS: i16 = 0x168;
        if let Some(wipe) = &mut self.wipe {
            wipe.step(program, is_pressed)?;
            self.says.extend(wipe.take_order());
        }
        match self.state {
            State::Comes => {
                self.from = self.choose(program, random)?;
                self.start(program, random)?;
                self.state = if self.won.is_silent { State::Leaves } else { State::Starts };
                return Ok(());
            }
            State::Starts => {
                self.left = LASTS;
                self.state = State::Talks;
            }
            State::Talks | State::Reads => {
                if !is_pressed {
                    self.left -= 1;
                }
                if is_pressed || self.left < 0 {
                    self.is_hurried = true;
                    self.state = match self.state {
                        State::Talks => State::Reads,
                        _ => State::Leaves,
                    };
                }
            }
            State::Leaves => {
                self.wipe =
                    Some(Wipe::new(program, self.won.next.unwrap_or(self.won.character.style))?);
                self.text = None;
                self.things.retain(|one| matches!(one.kind, Kind::Portrait | Kind::Edge { .. }));
                self.state = State::Covers;
            }
            State::Covers => {}
        }
        for thing in &mut self.things {
            thing.step(program)?;
        }
        if let Some(text) = &mut self.text {
            text.step(self.is_hurried);
        }
        Ok(())
    }

    /// The address of one of the eight things that they say (`0xD0B2`).
    fn choose(&self, program: &Memory, random: &mut Random) -> Result<u32, DataError> {
        const TEXTS: u32 = 0xC_985A;
        let number = random.roll() & 0xE;
        let own = TEXTS + 2 * u32::from(self.won.character.index);
        let own = TEXTS + u32::from(word(program, own)?);
        Ok(own + u32::from(word(program, own + u32::from(number))?))
    }

    /// All that there is (`0x8BBB0`), from what is in front to what is behind.
    fn start(&mut self, program: &Memory, random: &mut Random) -> Result<(), DataError> {
        const TEXT: [i16; 2] = [0x39, 0x38];
        const PACES: [i8; 2] = [0x10, 1];
        self.text = Some(Text::new(program, self.from, TEXT, PACES)?);
        const LISTS: u32 = 0x30_1FA2;
        const FIRST: u32 = 0xE;
        const FRAME: u32 = 8;
        let Character { index, style, .. } = self.won.character;
        let list = LISTS + 2 * (FIRST + 2 * style.colors() - 2);
        let at = LISTS + u32::from(word(program, list)?) + FRAME * u32::from(index);
        let animation = Animation::at(program, at)?;
        // Some of them come from the right.
        let (x, speed) = if animation.mark[1] == 0 { (-0x198, 0x32) } else { (0x318, -0x32) };
        let portrait = Thing::new(Kind::Portrait, animation, [x, 0x88], PORTRAITS, speed);
        self.things.extend([portrait, Thing::line(program)?]);

        const LEFT: i16 = 0x12;
        const RIGHT: i16 = 0x178;
        const FALLS: Kind = Kind::Falling { floor: 0, has_others: false };
        // The name of who has won, in a band of its own.
        const NAMES: u32 = Memory::encrypted(0x8_B832);
        const NAME: i16 = 0x168;
        let name = byte(program, NAMES + u32::from(index))?;
        self.things.push(Thing::band(program, name, FALLS, NAME, -ONE)?);
        let is_counted = self.won.has_beaten_player && !self.won.asks;
        if !self.won.asks {
            let other = 0x20 + (random.roll() & 1);
            self.things.push(Thing::band(program, other, FALLS, RIGHT, -0x1_8000)?);
        }
        let index = match (is_counted, self.won.streak) {
            (false, _) => 0x25,
            (_, 0 | 1) => 0x22,
            _ => 0x23,
        };
        let mut left = Thing::band(program, index, Kind::Rising, LEFT, ONE)?;
        left.picture = (index == 0x23).then(|| wins(program, self.won.streak)).transpose()?;
        self.things.push(left);
        self.things.extend(Thing::edges(program)?);
        self.things[0].piece.row = BEHIND;
        Ok(())
    }

    /// The objects that go before what is in front in the stage, and those that go after it. Those of the stage have so many tiles.
    pub fn lists(&self, program: &Memory, others: usize) -> Result<[Vec<Object>; 2], DataError> {
        let [behind, mut front] = self.words(program)?;
        if let Some(wipe) = &self.wipe
            && !matches!(self.state, State::Comes | State::Starts)
        {
            front.extend(wipe.list(program, others + tiles(&behind) + tiles(&front))?);
        }
        Ok([behind, front])
    }

    /// The same before something covers it.
    pub fn words(&self, program: &Memory) -> Result<[Vec<Object>; 2], DataError> {
        if matches!(self.state, State::Comes | State::Starts) {
            return Ok([Vec::new(), Vec::new()]);
        }
        let list = |is_behind| {
            let mut objects = Vec::new();
            for Thing { piece, picture, .. } in self.things.iter().rev() {
                match picture {
                    _ if (piece.row == BEHIND) != is_behind => {}
                    Some(picture) => objects.extend(piece.draw(picture)),
                    None => objects.extend(piece.list(program)?),
                }
            }
            Ok(objects)
        };
        let behind = list(true)?;
        let mut front = list(false)?;
        front.extend(self.text.iter().flat_map(Text::list));
        Ok([behind, front])
    }

    /// Changes the colors of the fight.
    pub fn paint(&self, program: &Memory, colors: &mut [u16]) -> Result<(), DataError> {
        const THINGS: core::ops::Range<usize> = 15..25;
        const LAYERS: core::ops::Range<usize> = 32..128;
        darken(colors, THINGS);
        darken(colors, LAYERS);
        if self.state == State::Comes {
            return Ok(());
        }
        const PORTRAIT: usize = 8;
        const COLORS: u32 = 0x35_1F14;
        let Character { index, style, .. } = self.won.character;
        let look = 2 * style.colors() + u32::from(self.won.has_kick_colors);
        let own = long(program, COLORS + 4 * u32::from(index))? + (look << 8);
        put_colors(program, colors, 0, own, PORTRAIT)?;
        put_look(program, colors, self.look)?;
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

/// The band that tells how many players somebody has beaten without losing, which has no picture of its own (`0x8B5E4`).
fn wins(program: &Memory, count: u8) -> Result<Sprite, DataError> {
    const PLACES: u32 = 0x8_D67E;
    const DIGITS: u16 = 0x1B;
    const FIRST: [u16; 2] = [0x906, 0x11B];
    const WORDS: [[u16; 2]; 3] = [[0x8D0, 0x711B], [0x950, 0x111B], [0x8D6, 0x311B]];
    const MOST: u8 = 99;
    let [tens, ones] = [count.min(MOST) / 10, count.min(MOST) % 10].map(u16::from);
    // The two halves of a single digit, or two of them.
    let digits = if tens == 0 {
        [0x8C2 + 0x10 * ones, 0x8C3 + 0x10 * ones]
    } else {
        [0x8C4 + 0x10 * tens, 0x962 + ones]
    };
    let words = [FIRST].into_iter().chain(WORDS).chain(WORDS);
    let digits = digits.into_iter().cycle().take(4).map(|code| [code, DIGITS]);
    let block = |(at, [code, attributes]): (u32, [u16; 2])| {
        let [x, y] = [word(program, PLACES + 4 * at)?, word(program, PLACES + 4 * at + 2)?];
        Ok(Block { x: x as i16, y: y as i16, code: code.wrapping_add(ADDED_TILES), attributes })
    };
    let blocks = (0..).zip(words.chain(digits)).map(block).collect::<Result<_, _>>()?;
    Ok(Sprite { x: 0, y: 0, part: Some(ADDED_PART), blocks })
}
