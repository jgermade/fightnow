//! The big texts over a fight, which also say how it goes on: a round starts when they have said so, and the next one waits until
//! they have gone (`0x7C4C0` and `0x7CF44`). The announcer reads them aloud.

mod calls;

use super::{
    character::{byte, long, word},
    fight::{LAST_ROUND, Random},
    score::{Rest, Tally},
    sound::orders::announcer,
    sprite::{Block, Sprite},
    stage::Animation,
};
use crate::{DataError, rom::Memory, sound::second::Order, video::Object};
use alloc::{vec, vec::Vec};
pub use calls::{Call, News};

/// Where the animations of the signs are. Most of them are in the first list.
const MOST: u32 = 0x2F_3B20;
const SOME: u32 = 0x7_CDD2;
/// The colors of those of the start and the end of a round.
const ROUND_COLORS: u32 = 0x35_F114;
const END_COLORS: u32 = 0x35_F414;
const REST: u32 = 0x7_E0E6;

/// How far the signs are (`$12C`). The round looks at it, and they look at it too, as each one goes away with the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Cue {
    /// They are coming.
    #[default]
    Nothing,
    /// The one of the round has come.
    Come,
    /// They can go away.
    Leave,
    /// Those of the round are gone.
    Gone,
    /// They have told how it ended, or that it starts.
    Told,
    /// Somebody does not want to wait more.
    Hurry,
    /// The last ones go away.
    Last,
    /// There is nothing else to wait for.
    Done,
}

/// What a group of signs says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Says {
    /// Which round is going to start, from 0 on.
    Round(u8),
    /// That they can fight.
    Fight,
    /// How it ended.
    End(End),
    /// Who has won.
    Winner {
        /// The match too.
        is_last: bool,
        /// What there is under their name.
        count: Count,
    },
}

/// How a round has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum End {
    /// One of them has lost all of their health, and whether the other one had all of it.
    Beaten {
        /// The other one had not lost anything.
        is_perfect: bool,
    },
    /// Both of them have.
    Both,
    /// Because of the clock.
    Time {
        /// Nobody has won it.
        is_draw: bool,
        /// The winner had not lost anything.
        is_perfect: bool,
    },
}

impl End {
    fn is_perfect(self) -> bool {
        matches!(self, Self::Beaten { is_perfect: true } | Self::Time { is_perfect: true, .. })
    }

    fn is_draw(self) -> bool {
        matches!(self, Self::Both | Self::Time { is_draw: true, .. })
    }
}

/// Which sign, in the order of the original.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// The name of the round, and what goes with it.
    Round,
    Number(u8),
    Line,
    Under,
    Clock,
    /// The one that says that they fight, and its two sides.
    Fight,
    Side {
        is_second: bool,
    },
    /// How it ended, with both letters.
    End(End),
    FirstLetter,
    SecondLetter,
    Perfect,
    /// Who has won, and what is under it.
    Winner,
    Count(Under),
    Numbers(Count),
    /// What is said of the blows of a player, and what that one makes.
    Blows {
        side: usize,
    },
    Praise {
        side: usize,
        number: u8,
    },
    Victory {
        side: usize,
        kind: u8,
    },
}

/// What counts for who has won.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    /// Against the computer.
    Points(Tally),
    /// Against one of those who come one after another, the health that they recover.
    Rest(Rest),
    /// Against another one, their longest combo and how many matches in a row they have won.
    Matches {
        /// How many blows the combo had.
        combo: u8,
        /// The matches.
        streak: u8,
    },
}

/// What there is under the name of the winner, in the order of the original (`0x7D580`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Under {
    /// Only the match counts, or only the round.
    Match,
    Round,
    /// It counts for the points, with a round lost or without any.
    Points,
    Clean,
    /// What they recover (`0x7D43A`).
    Rest(Rest),
}

impl Under {
    fn new(count: Count) -> Self {
        match count {
            Count::Matches { .. } => Self::Match,
            Count::Rest(rest) => Self::Rest(rest),
            Count::Points(Tally { is_last: false, .. }) => Self::Round,
            Count::Points(Tally { bonus: None, .. }) => Self::Points,
            Count::Points(_) => Self::Clean,
        }
    }

    /// Which letters it has, and how many.
    fn codes(self) -> (u32, u32) {
        match self {
            Self::Match => (0, 2),
            Self::Round => (4, 3),
            Self::Points => (0xC, 4),
            Self::Clean => (0xA, 5),
            Self::Rest(_) => (0, 0),
        }
    }

    /// How it goes away.
    fn leaves(self) -> u8 {
        match self {
            Self::Match => 4,
            Self::Round => 8,
            Self::Points | Self::Rest(_) => 9,
            Self::Clean => 0xA,
        }
    }
}

/// What the announcer says after some steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    left: u8,
    /// The first sound of those that can be, and how many there are.
    sound: u16,
    count: u8,
}

impl Line {
    const ROUND: Self = Self { left: 0x1E, sound: 0x104, count: 8 };
    const FINAL: Self = Self { left: 0x1E, sound: 0x110, count: 1 };
    const FIGHT: Self = Self { left: 0xE, sound: 0x10C, count: 4 };
    const BEATEN: Self = Self { left: 0xF, sound: 0x111, count: 1 };
    const WINNER: Self = Self { left: 0xF, sound: 0x112, count: 1 };
    const PERFECT: Self = Self { left: 0xF, sound: 0x114, count: 1 };
    const BOTH: Self = Self { left: 0x1E, sound: 0x116, count: 1 };
    const TIME: Self = Self { left: 0x1E, sound: 0x117, count: 1 };
}

/// One of the signs.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Sign {
    kind: Kind,
    /// What it is doing, and which part of it.
    stage: u8,
    part: u8,
    x: i32,
    y: i32,
    /// By step, and what they change in each one.
    speed: [i32; 2],
    faster: [i32; 2],
    wait: i16,
    animation: Animation,
    /// Letters that it puts together.
    text: Option<Sprite>,
    line: Option<Line>,
    /// What only those that count the blows have.
    blows: calls::Blows,
    /// Those in front have a higher one, and the last one goes over the players (`$9`).
    row: u8,
    /// It is one of those of the last round, which come from the other side (`$143`).
    is_final: bool,
    /// It has already come to its place in a hurry.
    is_hurried: bool,
    is_seen: bool,
    is_over: bool,
}

const ONE: i32 = 1 << 16;
/// The middle of the picture.
const MIDDLE: i32 = 0xC0;
const MIDDLE_ROW: i32 = 0x80;
/// Before or after which layers they go, and their part of the graphics.
const PRIORITY: u16 = 0xE000;
const PART: u16 = 0x6000;
/// The row of the signs that go behind the players.
const BEHIND: u8 = 0xE;

/// What the signs share when they move.
struct Around<'a> {
    program: &'a Memory,
    cue: &'a mut Cue,
    clock: &'a mut [u8; 2],
    is_still: bool,
    news: &'a mut News,
    /// How far some of them send the ones that count the blows.
    sends: &'a mut [i32; 2],
}

/// How many there can be.
const PLACES: usize = 8;

/// The signs that there are now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Signs {
    /// The first ones move first, and see later what the others say.
    places: [Option<Sign>; PLACES],
    /// The places that are free. The last one is taken first.
    free: Vec<u8>,
    /// How far they are.
    pub cue: Cue,
    /// The seconds and steps that one of them counts back (`$12` and `$13`).
    clock: [u8; 2],
    /// Where the colors of the ones that there are now start, with 16 for each group of stages.
    colors: u32,
    /// What the fight says of the players.
    pub news: News,
}

impl Default for Signs {
    fn default() -> Self {
        Self {
            places: Default::default(),
            free: (0..PLACES as u8).collect(),
            cue: Cue::Nothing,
            clock: [0; 2],
            colors: 0,
            news: News::default(),
        }
    }
}

impl Signs {
    /// There are none, so all of the places are free.
    pub fn is_empty(&self) -> bool {
        self.places.iter().all(Option::is_none)
    }

    /// Puts some of them (`0x7CC1A`).
    pub fn say(&mut self, program: &Memory, says: Says) -> Result<(), DataError> {
        let mut put = |kind, row| {
            if let Some(place) = self.free.pop() {
                self.places[usize::from(place)] = Some(Sign::new(program, kind, row)?);
            }
            Ok(())
        };
        match says {
            Says::Round(number) => {
                self.colors = ROUND_COLORS;
                self.cue = Cue::Nothing;
                self.clock = [1, 0];
                put(Kind::Round, 2)?;
                put(Kind::Number(number), 0)?;
                put(Kind::Line, 4)?;
                put(Kind::Under, 6)?;
                put(Kind::Clock, 0xA)?;
                if number == LAST_ROUND {
                    self.places.iter_mut().flatten().for_each(|one| one.is_final = true);
                }
            }
            Says::Fight => {
                put(Kind::Fight, 0)?;
                put(Kind::Side { is_second: false }, 2)?;
                put(Kind::Side { is_second: true }, 4)?;
            }
            Says::End(end) => {
                self.colors = END_COLORS;
                self.cue = Cue::Nothing;
                put(Kind::End(end), if matches!(end, End::Beaten { .. }) { BEHIND } else { 8 })?;
                if matches!(end, End::Beaten { .. }) {
                    put(Kind::FirstLetter, 8)?;
                    put(Kind::SecondLetter, 0xA)?;
                }
                if end.is_perfect() {
                    put(Kind::Perfect, 0xC)?;
                }
            }
            Says::Winner { is_last, count } => {
                put(Kind::Winner, 6)?;
                if is_last || !matches!(count, Count::Matches { .. }) {
                    put(Kind::Count(Under::new(count)), 0xA)?;
                    put(Kind::Numbers(count), 8)?;
                }
            }
        }
        Ok(())
    }

    /// From now on they count the blows, if they did not (`0x7E506`).
    pub fn follow_blows(&mut self, program: &Memory) -> Result<(), DataError> {
        /// Their places are always these.
        const PLACES: [u8; 2] = [4, 3];
        if self.places.iter().flatten().any(|one| matches!(one.kind, Kind::Blows { .. })) {
            return Ok(());
        }
        for (side, place) in PLACES.into_iter().enumerate() {
            self.free.retain(|one| *one != place);
            self.places[usize::from(place)] =
                Some(Sign::new(program, Kind::Blows { side }, 2 * side as u8)?);
        }
        Ok(())
    }

    /// They go on for a step. The number of the picture is only for the announcer to choose, and some of them do not move while
    /// the fight is slow.
    pub fn step(
        &mut self,
        program: &Memory,
        random: &mut Random,
        picture: u8,
        is_still: bool,
        orders: &mut Vec<Order>,
    ) -> Result<(), DataError> {
        let mut sends = [0; 2];
        for index in 0..PLACES {
            let place = &mut self.places[index];
            let Some(sign) = place else { continue };
            if sign.is_over {
                *place = None;
                self.free.push(index as u8);
                continue;
            }
            let mut around = Around {
                program,
                cue: &mut self.cue,
                clock: &mut self.clock,
                is_still,
                news: &mut self.news,
                sends: &mut sends,
            };
            sign.is_seen = false;
            if !sign.is_ready(program, random, around.clock)? {
                continue;
            }
            let made = sign.step(&mut around)?;
            if let Some(line) = &mut sign.line {
                line.left -= 1;
                if line.left == 0 {
                    let one = u16::from(picture % line.count);
                    orders.push(announcer(line.sound + one));
                    sign.line = None;
                }
            }
            let row = sign.row + calls::OVER_IT;
            for kind in made {
                if let Some(place) = self.free.pop() {
                    self.places[usize::from(place)] = Some(Sign::new(program, kind, row)?);
                }
            }
        }
        for sign in self.places.iter_mut().flatten() {
            if let Kind::Blows { side } = sign.kind {
                sign.x += sends[side];
            }
        }
        Ok(())
    }

    /// Where the colors of their palette are in a stage, if there has been any (`0x7CB72`).
    pub fn colors(&self, program: &Memory, stage: u8) -> Result<Option<u32>, DataError> {
        const PLACES: u32 = Memory::encrypted(0x7_CBAC);
        if self.colors == 0 {
            return Ok(None);
        }
        Ok(Some(self.colors + u32::from(word(program, PLACES + 2 * u32::from(stage))?)))
    }

    /// Those who fight press a button to go on.
    pub fn hurry(&mut self) {
        if self.cue < Cue::Hurry {
            self.cue = Cue::Hurry;
        }
    }

    /// The objects of those that are behind the players or over everything, from back to front.
    pub fn list(&self, program: &Memory, are_behind: bool) -> Result<Vec<Object>, DataError> {
        let mut objects = Vec::new();
        for row in (0..=BEHIND).rev() {
            // Each row only has the last one that was put in it.
            let seen = |sign: &&Sign| sign.is_seen && sign.row == row;
            let one = self.places.iter().flatten().rev().find(seen);
            if let Some(sign) = one.filter(|_| (row == BEHIND) == are_behind) {
                objects.extend(sign.list(program)?);
            }
        }
        Ok(objects)
    }

    /// What can be compared of them: what each one is, where, and its animation.
    pub fn told(&self) -> impl Iterator<Item = (u8, [i16; 2], u32)> + '_ {
        self.places.iter().flatten().filter(|sign| sign.stage != FRESH && !sign.is_over).map(
            |sign| {
                let place = [sign.x, sign.y].map(|at| (at >> 16) as i16);
                (sign.kind.number(), place, sign.animation.frame)
            },
        )
    }
}

impl Kind {
    /// What the original calls it (`$2` and `$3`).
    fn number(self) -> u8 {
        match self {
            Self::Round => 0,
            Self::Fight => 2,
            Self::Winner => 4,
            Self::End(_) => 6,
            Self::Number(_) => 0x80,
            Self::Line => 0x82,
            Self::Under => 0x84,
            Self::Side { .. } => 0x88,
            Self::Count(Under::Rest(_)) => 0x90,
            Self::Count(_) => 0x92,
            Self::Numbers(Count::Rest(_)) => 0x8E,
            Self::Numbers(_) => 0x9E,
            Self::FirstLetter => 0x94,
            Self::SecondLetter => 0x96,
            Self::Perfect => 0x98,
            Self::Clock => 0x9A,
            Self::Blows { side } => 0xA0 | side as u8,
            Self::Praise { side, .. } => 0xB0 | side as u8,
            Self::Victory { side, .. } => 0xC0 | side as u8,
        }
    }
}

/// It still has to get ready.
const FRESH: u8 = 0xFF;
/// How long things of the end of a round are seen.
const LONG: i16 = 0xB4;
const SECOND: i16 = 0x3C;

/// Whether something that goes at some speed has gone through a place.
fn has_reached(at: i32, place: i32, speed: i32) -> bool {
    (at - place * ONE) ^ speed >= 0
}

/// Whether it is no more than so far from a place, to the right.
fn is_within(at: i32, from: i32, wide: i32) -> bool {
    (from * ONE..(from + wide) * ONE).contains(&(at & !0xFFFF))
}

/// The row of something that trembles, from a list in the program (`0x7C724` and others).
fn trembling(program: &Memory, list: u32, wait: i16) -> Result<i32, DataError> {
    Ok(i32::from(word(program, Memory::encrypted(list + wait as u32))? as i16) * ONE)
}

impl Sign {
    fn new(program: &Memory, kind: Kind, row: u8) -> Result<Self, DataError> {
        Ok(Self {
            kind,
            stage: FRESH,
            part: 0,
            x: MIDDLE * ONE,
            y: MIDDLE_ROW * ONE,
            speed: [0; 2],
            faster: [0; 2],
            wait: 0,
            animation: Animation::of(program, MOST, 0)?,
            text: None,
            line: None,
            blows: Default::default(),
            row,
            is_final: false,
            is_hurried: false,
            is_seen: false,
            is_over: false,
        })
    }

    fn show(&mut self, program: &Memory, list: u32, index: u8) -> Result<(), DataError> {
        self.text = None;
        self.animation = Animation::of(program, list, index)?;
        Ok(())
    }

    fn go(&mut self) {
        self.x += self.speed[0];
        self.y += self.speed[1];
    }

    fn speed_up(&mut self) {
        self.speed[0] += self.faster[0];
        self.speed[1] += self.faster[1];
    }

    /// It is seen if it is in the picture, or almost (`0x1B4D0`).
    fn see_near(&mut self) {
        self.is_seen = (-0x40..=0x1C0).contains(&(self.x >> 16));
    }

    /// A step less to wait. It says whether it was the last one.
    fn waited(&mut self) -> bool {
        self.wait -= 1;
        self.wait < 0
    }

    /// The first step only gets it ready. It says whether that was done before.
    fn is_ready(
        &mut self,
        program: &Memory,
        random: &mut Random,
        clock: &[u8; 2],
    ) -> Result<bool, DataError> {
        if self.stage != FRESH {
            return Ok(true);
        }
        self.stage = 0;
        let at = |x: i32, y: i32| [x * ONE, y * ONE];
        let mut index = None;
        match self.kind {
            Kind::Round => {
                [self.x, self.y] = at(MIDDLE, -0x3E);
                (self.line, index) = if self.is_final {
                    (Some(Line::FINAL), Some(0x1A))
                } else {
                    (Some(Line::ROUND), Some(2))
                };
                self.see_near();
            }
            Kind::Number(_) if self.is_final => {
                self.x = 0x1B3 * ONE;
                (self.speed[0], self.faster[0]) = (-0x28 * ONE, 2 * ONE);
                index = Some(9);
            }
            Kind::Number(number) => {
                self.x = -0x33 * ONE;
                (self.speed[0], self.faster[0]) = (0x28 * ONE, -2 * ONE);
                index = Some(number + 4);
            }
            Kind::Line => {
                [self.x, self.y] = at(-0xF0, 0x98);
                self.speed[0] = 0x20 * ONE;
                if self.is_final {
                    (self.x, self.speed[0]) = (0x260 * ONE, -0x20 * ONE);
                }
                index = Some(if random.0 & 1 == 0 { 0 } else { 0xE });
                random.roll();
            }
            Kind::Under => {
                [self.x, self.y] = at(0x1D8, 0x69);
                self.speed[0] = -0x20 * ONE;
                if self.is_final {
                    (self.x, self.speed[0]) = (-0xD8 * ONE, 0x20 * ONE);
                }
                index = Some(1);
            }
            Kind::Clock => {
                [self.x, self.y] = at(0x1B8, 0x66);
                self.speed[0] = -0x20 * ONE;
                if self.is_final {
                    (self.x, self.speed[0]) = (-0xF8 * ONE, 0x20 * ONE);
                }
                self.text = Some(clock_text(program, *clock)?);
            }
            Kind::Fight => {
                self.y = 0x110 * ONE;
                (self.speed[1], self.faster[1], self.wait) = (-0x20 * ONE, 2 * ONE, 3);
                (self.line, index) = (Some(Line::FIGHT), Some(0xA));
                self.see_near();
            }
            Kind::Side { is_second } => {
                let (x, y, speed) =
                    if is_second { (0x180, 0x67, -0x28) } else { (-0x180, 0x9A, 0x28) };
                [self.x, self.y] = at(x, y);
                self.speed[0] = speed * ONE;
                self.show(program, REST, 0)?;
            }
            Kind::End(end) => {
                let (stage, wait, line, which) = match end {
                    End::Beaten { .. } => (0, 0x78, Line::BEATEN, 0xD),
                    End::Both => (1, LONG, Line::BOTH, 0x12),
                    End::Time { .. } => (2, LONG, Line::TIME, 0x13),
                };
                (self.stage, self.wait, self.line, index) = (stage, wait, Some(line), Some(which));
                self.see_near();
            }
            Kind::FirstLetter => {
                [self.x, self.y] = at(0x9A, 0x160);
                (self.speed, self.wait, index) = ([0, -0x10 * ONE], 0x10, Some(0xF));
            }
            Kind::SecondLetter => {
                [self.x, self.y] = at(0xE6, -0x60);
                (self.speed, self.wait, index) = ([0, 0x10 * ONE], 0x10, Some(0x10));
            }
            Kind::Perfect => index = Some(0xC),
            Kind::Blows { .. } => self.start_call(program)?,
            // These already move.
            Kind::Praise { .. } | Kind::Victory { .. } => {
                self.start_call(program)?;
                return Ok(true);
            }
            Kind::Winner => {
                [self.x, self.y] = at(0x1E4, 0x98);
                (self.speed[0], self.wait) = (-0x10 * ONE, 0x12C);
                (self.line, index) = (Some(Line::WINNER), Some(0x17));
                self.see_near();
            }
            Kind::Count(under) => {
                [self.x, self.y] = at(-0x90, 0x78);
                self.speed[0] = 0x10 * ONE;
                self.text = Some(match under {
                    Under::Rest(rest) => rest_text(program, rest)?,
                    _ => wins_text(program, under)?,
                });
            }
            Kind::Numbers(count) => {
                [self.x, self.y] = at(0xF0, 0x78);
                self.wait = 0x17;
                self.text = Some(numbers_text(program, count)?);
            }
        }
        if let Some(index) = index {
            self.show(program, MOST, index)?;
        }
        Ok(false)
    }

    /// It says what other ones it makes.
    fn step(&mut self, around: &mut Around) -> Result<Vec<Kind>, DataError> {
        match self.kind {
            Kind::Blows { side } => return self.blows(side, around),
            Kind::Praise { side, .. } => self.praise(side, around),
            Kind::Victory { .. } => self.victory(around),
            Kind::Round => self.round(around),
            Kind::Number(_) => self.number(around),
            Kind::Line => {
                self.line(*around.cue);
                Ok(())
            }
            Kind::Under | Kind::Clock => self.under(around),
            Kind::Fight => self.fight(around),
            Kind::Side { .. } => {
                self.side(*around.cue);
                Ok(())
            }
            Kind::End(end) => self.end(end, around),
            Kind::FirstLetter => self.letter(around, 0x8C, 0x7_D790),
            Kind::SecondLetter => self.letter(around, 0x74, 0x7_D882),
            Kind::Perfect => self.perfect(around),
            Kind::Winner => self.winner(around),
            Kind::Count(under) => self.count_back(under, around),
            Kind::Numbers(_) => {
                self.wait_to_tell(*around.cue);
                Ok(())
            }
        }?;
        Ok(Vec::new())
    }

    /// `0x7C552`
    fn round(&mut self, around: &mut Around) -> Result<(), DataError> {
        if self.stage == 0 {
            (self.speed[1], self.faster[1], self.stage) = (0x14 * ONE, -ONE, 1);
        }
        match self.stage {
            1 => {
                self.speed_up();
                self.go();
                if self.y >= MIDDLE_ROW * ONE {
                    (self.y, self.stage, self.wait) = (MIDDLE_ROW * ONE, 2, 0x20);
                    *around.cue = Cue::Come;
                }
            }
            2 => {
                if self.waited() {
                    self.stage = 3;
                    *around.clock = [0, SECOND as u8 - 1];
                }
            }
            3 => {
                let [seconds, steps] = around.clock;
                *steps = steps.wrapping_sub(1);
                if *steps as i8 >= 0 {
                    // It still counts.
                } else {
                    *steps = SECOND as u8 - 1;
                    *seconds = seconds.wrapping_sub(1);
                    if (*seconds as i8) < 0 {
                        *around.clock = [0; 2];
                        *around.cue = Cue::Leave;
                        self.stage = 4;
                        (self.speed[1], self.faster[1]) = (0x18 * ONE, 0);
                    }
                }
            }
            _ => {
                self.go();
                if self.y >= 0x120 * ONE {
                    *around.cue = Cue::Gone;
                    self.is_over = true;
                }
            }
        }
        self.animation.step(around.program)?;
        self.see_near();
        Ok(())
    }

    /// `0x7CFFA`
    fn number(&mut self, around: &mut Around) -> Result<(), DataError> {
        match self.stage {
            0 | 1 => {
                self.speed_up();
                self.go();
                if self.stage == 0 {
                    self.stage += u8::from(has_reached(self.x, MIDDLE, self.speed[0]));
                } else if !is_within(self.x, 0x38, 0x110) {
                    let stop = if self.is_final { 0x38 } else { 0x148 };
                    (self.x, self.stage) = (stop * ONE, 2);
                }
            }
            2 => {
                if *around.cue == Cue::Leave {
                    let speed = if self.is_final { -0x30 } else { 0x30 };
                    (self.speed[0], self.faster[0], self.stage) = (speed * ONE, 0, 3);
                }
            }
            _ => {
                self.go();
                self.is_over = !is_within(self.x, -0x28, 0x1E1);
            }
        }
        self.animation.step(around.program)?;
        self.see_near();
        Ok(())
    }

    /// `0x7D128`
    fn line(&mut self, cue: Cue) {
        match self.stage {
            0 => self.stage += u8::from(cue == Cue::Come),
            1 => {
                self.go();
                if is_within(self.x, 0x90, 0x51) {
                    let stop = if self.is_final { 0xE0 } else { 0x90 };
                    (self.x, self.stage) = (stop * ONE, 2);
                }
                self.is_seen = true;
            }
            _ => {
                self.is_over = cue >= Cue::Leave;
                self.is_seen = !self.is_over;
            }
        }
    }

    /// `0x7D1FC` and `0x7DC36`
    fn under(&mut self, around: &mut Around) -> Result<(), DataError> {
        let cue = *around.cue;
        let is_clock = self.kind == Kind::Clock;
        let [middle, left, mut stop] =
            if is_clock { [0x60, 0x38, 0x38] } else { [0x80, 0x58, 0x58] };
        if self.is_final {
            // At the other edge.
            stop += 0x50;
        }
        match self.stage {
            0 => self.stage += u8::from(cue == Cue::Come),
            1 => {
                self.go();
                self.stage += u8::from(has_reached(self.x, middle, self.speed[0]));
                self.is_seen = true;
                if is_clock {
                    self.see_near();
                }
            }
            2 => {
                self.go();
                if !is_within(self.x, left, 0x50) {
                    (self.x, self.stage) = (stop * ONE, 3);
                }
                self.is_seen = true;
            }
            _ => {
                self.is_over = cue >= Cue::Leave;
                self.is_seen = !self.is_over;
                if is_clock {
                    self.text = Some(clock_text(around.program, *around.clock)?);
                }
            }
        }
        Ok(())
    }

    /// `0x7C690`
    fn fight(&mut self, around: &mut Around) -> Result<(), DataError> {
        const SHAKES: u32 = 0x7_C724;
        let program = around.program;
        if self.stage == 4 {
            *around.cue = Cue::Last;
        }
        match self.stage {
            0 => {
                self.stage += u8::from(self.waited());
                return Ok(());
            }
            1 => {
                self.go();
                self.speed_up();
                if self.y <= MIDDLE_ROW * ONE {
                    (self.y, self.stage, self.wait) = (MIDDLE_ROW * ONE, 2, 0x20);
                    *around.cue = Cue::Told;
                }
            }
            2 => {
                self.wait -= 2;
                self.y = trembling(program, SHAKES, self.wait)?;
                if self.wait == 0 {
                    (self.y, self.stage, self.wait) = (MIDDLE_ROW * ONE, 3, 0x10);
                }
            }
            3 => {
                if self.waited() {
                    self.stage = 4;
                    *around.cue = Cue::Hurry;
                    self.show(program, SOME, 0)?;
                    self.is_seen = true;
                    return Ok(());
                }
            }
            4 | 5 => {
                self.stage = 5;
                if self.animation.flags != 0 {
                    self.stage = 6;
                    self.show(program, MOST, 0xB)?;
                    self.is_seen = true;
                    return Ok(());
                }
            }
            6 => {
                if self.animation.is_over() {
                    self.stage = 7;
                    return Ok(());
                }
            }
            _ => {
                self.is_over = true;
                return Ok(());
            }
        }
        self.animation.step(program)?;
        self.is_seen = true;
        Ok(())
    }

    /// `0x7D2BE`
    fn side(&mut self, cue: Cue) {
        self.is_seen = true;
        match self.stage {
            0 => {
                self.go();
                if self.x ^ self.speed[0] >= 0 {
                    (self.x, self.stage) = (0, 1);
                }
            }
            1 => {
                if cue == Cue::Hurry {
                    (self.stage, self.wait) = (2, 1);
                }
            }
            _ => self.is_over = self.waited(),
        }
    }

    /// `0x7C9E8`
    fn end(&mut self, end: End, around: &mut Around) -> Result<(), DataError> {
        let program = around.program;
        match (self.stage, self.part) {
            (0, 0) => {
                if self.animation.is_over() {
                    (self.part, self.wait) = (1, 0x78);
                    (self.x, self.speed[0]) = (-0x60 * ONE, 0x1_8000);
                    self.show(program, SOME, 1)?;
                } else {
                    self.animation.step(program)?;
                }
            }
            (0, 1) => {
                if self.waited() {
                    (self.part, self.wait) = (2, SECOND);
                    *around.cue = Cue::Leave;
                    if end.is_perfect() {
                        self.line = Some(Line::PERFECT);
                        self.wait += SECOND;
                    }
                }
            }
            (0, 2) => {
                if self.waited() {
                    self.part = 3;
                    *around.cue = Cue::Told;
                }
                self.pass(around.is_still);
            }
            (0, 3) => {
                if *around.cue == Cue::Last {
                    (self.part, self.x) = (4, MIDDLE * ONE);
                    self.show(program, MOST, 0x1E)?;
                } else {
                    self.pass(around.is_still);
                }
            }
            (0, _) => {
                if self.animation.is_over() {
                    self.is_over = true;
                } else {
                    self.animation.step(program)?;
                }
            }
            (1, _) => {
                if self.waited() {
                    *around.cue = Cue::Told;
                    self.is_over = true;
                    return Ok(());
                }
                self.animation.step(program)?;
            }
            (_, 0) => {
                if self.waited() {
                    if end.is_perfect() && !end.is_draw() {
                        (self.part, self.wait, self.line) = (1, SECOND, Some(Line::PERFECT));
                        *around.cue = Cue::Leave;
                    } else {
                        *around.cue = Cue::Told;
                        self.is_over = true;
                    }
                    return Ok(());
                }
                self.animation.step(program)?;
            }
            _ => {
                if self.waited() {
                    *around.cue = Cue::Told;
                    self.is_over = true;
                } else {
                    self.animation.step(program)?;
                }
                return Ok(());
            }
        }
        self.is_seen = true;
        Ok(())
    }

    /// It goes through the picture, again and again (`0x7CABE`).
    fn pass(&mut self, is_still: bool) {
        if !is_still {
            self.go();
            if self.x >= 0 {
                self.x -= i32::from(i16::from_be_bytes(self.animation.mark)) * ONE;
            }
        }
    }

    /// `0x7D71C` and `0x7D842`
    fn letter(&mut self, around: &mut Around, stop: i32, list: u32) -> Result<(), DataError> {
        match self.stage {
            0 => self.stage += u8::from(self.waited()),
            1 => {
                self.go();
                if is_within(self.y, 0x74, 0x19) {
                    (self.y, self.stage, self.wait) = (stop * ONE, 2, 0x20);
                }
            }
            2 => {
                self.wait -= 2;
                self.y = trembling(around.program, list, self.wait)?;
                if self.wait == 0 {
                    (self.y, self.stage) = (stop * ONE, 3);
                }
            }
            3 => {
                if *around.cue >= Cue::Leave {
                    self.stage = 4;
                    let speed = if self.kind == Kind::FirstLetter { -0x10 } else { 0x10 };
                    self.speed = [speed * ONE, 0];
                }
            }
            _ => {
                self.go();
                self.is_over = !is_within(self.x, -0x20, 0x1C1);
            }
        }
        self.animation.step(around.program)?;
        self.see_near();
        Ok(())
    }

    /// `0x7D8FC`
    fn perfect(&mut self, around: &mut Around) -> Result<(), DataError> {
        const ASIDE: [i32; 2] = [0x70 * ONE, 0xB1 * ONE];
        let (program, cue) = (around.program, *around.cue);
        if cue == Cue::Hurry && !self.is_hurried {
            (self.stage, self.is_hurried) = (7, true);
            [self.x, self.y] = ASIDE;
            self.show(program, MOST, 0x11)?;
        }
        let is_over = self.animation.is_over();
        match self.stage {
            0 => {
                self.stage += u8::from(cue == Cue::Leave);
                return Ok(());
            }
            1 | 5 if is_over => {
                self.stage += 1;
                self.show(program, REST, 1)?;
            }
            2 | 6 if is_over => {
                self.stage += 1;
                self.show(program, MOST, 0x11)?;
            }
            3 if cue >= Cue::Told => {
                (self.stage, self.wait) = (4, 0xC);
                self.show(program, MOST, 0xB)?;
            }
            4 if is_over => {
                if !self.waited() {
                    return Ok(());
                }
                self.stage = 5;
                [self.x, self.y] = ASIDE;
                self.show(program, MOST, 0xC)?;
            }
            7 if cue == Cue::Last => {
                (self.stage, self.speed[0], self.faster[0]) = (8, -0x10 * ONE, -ONE);
                self.show(program, REST, 5)?;
            }
            8 | 9 if cue >= Cue::Done => {
                self.is_over = true;
                return Ok(());
            }
            8 => {
                self.animation.step(program)?;
                self.stage += u8::from(self.animation.is_over());
            }
            9 => {
                self.go();
                self.speed_up();
                if self.x <= -0x70 * ONE {
                    self.is_over = true;
                    return Ok(());
                }
            }
            _ => {
                self.animation.step(program)?;
            }
        }
        self.is_seen = true;
        Ok(())
    }

    /// `0x7C838`
    fn winner(&mut self, around: &mut Around) -> Result<(), DataError> {
        const PLACE: i32 = 0x70 * ONE;
        if *around.cue == Cue::Hurry && !self.is_hurried {
            (self.is_hurried, self.x, self.wait, self.stage) = (true, PLACE, 0x10, 1);
        }
        match self.stage {
            0 => {
                self.go();
                if self.x < PLACE {
                    (self.x, self.wait, self.stage) = (PLACE, 0x12C, 1);
                }
                self.see_near();
                return Ok(());
            }
            1 => {
                if self.waited() {
                    self.stage = 2;
                    *around.cue = Cue::Last;
                    self.show(around.program, SOME, 2)?;
                } else {
                    self.animation.step(around.program)?;
                }
            }
            2 => {
                if self.animation.is_over() {
                    (self.stage, self.faster[0]) = (3, -ONE);
                }
                self.animation.step(around.program)?;
            }
            3 => {
                self.go();
                self.speed_up();
                if self.x <= -0x68 * ONE {
                    (self.stage, self.wait) = (4, 0xA);
                }
            }
            _ => {
                if self.waited() {
                    *around.cue = Cue::Done;
                    self.is_over = true;
                }
                return Ok(());
            }
        }
        self.is_seen = true;
        Ok(())
    }

    /// `0x7DEE4`
    fn wait_to_tell(&mut self, cue: Cue) {
        if self.stage == 0 {
            if cue == Cue::Hurry || self.waited() {
                self.stage = 1;
            }
            if cue != Cue::Hurry {
                return;
            }
        }
        self.is_over = cue == Cue::Last;
        self.is_seen = !self.is_over;
    }

    /// `0x7D5EE`
    fn count_back(&mut self, under: Under, around: &mut Around) -> Result<(), DataError> {
        const PLACE: i32 = 0xF0 * ONE;
        if *around.cue == Cue::Hurry {
            (self.stage, self.x) = (3, PLACE);
        }
        self.is_seen = true;
        if self.stage == 0 {
            if !self.waited() {
                self.is_seen = false;
                return Ok(());
            }
            self.stage = 1;
        }
        match self.stage {
            1 => {
                self.go();
                if self.x >= PLACE {
                    (self.stage, self.wait) = (2, 3);
                }
            }
            2 => self.stage += u8::from(self.waited()),
            3 => {
                if *around.cue == Cue::Last {
                    (self.stage, self.faster[0]) = (4, ONE);
                    self.show(around.program, REST, under.leaves())?;
                }
            }
            _ => {
                self.is_over = *around.cue >= Cue::Done;
                self.go();
                self.speed_up();
                self.is_over |= self.x >= 0x180 * ONE;
                self.is_seen = !self.is_over;
            }
        }
        Ok(())
    }

    /// Its objects, with its place from the corner of the picture.
    fn list(&self, program: &Memory) -> Result<Vec<Object>, DataError> {
        const LEFT: i16 = 0x40;
        const BOTTOM: i16 = 0x100;
        let read;
        let sprite = match &self.text {
            Some(text) => text,
            None => {
                read = Sprite::read(program, self.animation.content(program)?)?;
                &read
            }
        };
        let [x, y] = [self.x, self.y].map(|at| (at >> 16) as i16);
        let mut objects = sprite.compose((x + LEFT, BOTTOM - y), 0, PART);
        objects.iter_mut().for_each(|object| object.x |= PRIORITY);
        Ok(objects)
    }
}

/// Where the graphics of the letters start, in their part.
const LETTERS: u16 = 0x6C00;
const LETTERS_PART: u16 = 0x2000;

/// The time that one of the signs counts back (`0x7DB14`).
fn clock_text(program: &Memory, [seconds, steps]: [u8; 2]) -> Result<Sprite, DataError> {
    const PLACES: u32 = 0x7_DC22;
    /// Two letters for each step.
    const PARTS: u32 = Memory::encrypted(0x7_DB32);
    const ATTRIBUTES: u16 = 0x1E;
    let parts = long(program, PARTS + 4 * u32::from(steps))?;
    let codes = [0x60A, 0x600, 0x600 + u16::from(seconds), (parts >> 16) as u16, parts as u16];
    let block = |(code, at): (u16, u32)| {
        let [x, y] = [word(program, at)?, word(program, at + 2)?].map(|one| one as i16);
        Ok(Block { x, y, code: code + LETTERS, attributes: ATTRIBUTES })
    };
    let blocks =
        codes.into_iter().zip((PLACES..).step_by(4)).map(block).collect::<Result<_, _>>()?;
    Ok(Sprite { x: 0, y: 0, part: Some(LETTERS_PART), blocks })
}

/// How many matches in a row somebody has won, or the points of a round: the ones for winning without losing any, the longest combo, the health, how many times it counts, and
/// all of them (`0x7DD54`).
fn numbers_text(program: &Memory, count: Count) -> Result<Sprite, DataError> {
    const ATTRIBUTES: u16 = 0x1E;
    const ZERO: u16 = 0x340;
    const NOTHING: u16 = 0x20;
    let from = match Under::new(count) {
        Under::Clean => 0x7_E38C,
        Under::Points => 0x7_E3E4,
        Under::Round => 0x7_E354,
        Under::Match => 0x7_E344,
        Under::Rest(_) => 0x7_E424,
    };
    let mut codes = Vec::new();
    // The digits of a number, without the zeros before them. It has some more after it.
    let mut put = |number: u32, digits: u32, zeros: usize| {
        for place in (0..digits).rev() {
            let left = number / 10_u32.pow(place);
            let is_seen = left != 0 || place == 0;
            codes.push(if is_seen { ZERO + (left % 10) as u16 } else { NOTHING });
        }
        codes.extend((0..zeros).map(|_| ZERO));
    };
    match count {
        Count::Matches { combo, streak } => {
            put(combo.into(), 2, 0);
            put(streak.into(), 2, 0);
        }
        Count::Rest(rest) => {
            for one in [rest.time, rest.victory, rest.combo] {
                let tens = one >> 4;
                codes.push(if tens == 0 { NOTHING } else { ZERO + u16::from(tens) });
                codes.push(ZERO + u16::from(one & 0xF));
            }
            let mut is_seen = false;
            for place in (0..4).rev() {
                let digit = rest.total >> (4 * place) & 0xF;
                is_seen |= digit != 0 || place == 0;
                codes.push(if is_seen { ZERO + digit } else { NOTHING });
            }
        }
        Count::Points(tally) => {
            if let Some(bonus) = tally.bonus {
                put((bonus / 100).into(), 2, 4);
            }
            if tally.is_last {
                put(tally.combo.into(), 2, 0);
            }
            put(tally.health.into(), 3, 2);
            put(tally.times.into(), 2, 0);
            put(tally.total, 7, 0);
        }
    }
    let blocks = codes.into_iter().zip((from..).step_by(4)).map(|(code, at)| {
        let [x, y] = [word(program, at)?, word(program, at + 2)?].map(|one| one as i16);
        Ok(Block { x, y, code: code.wrapping_add(LETTERS), attributes: ATTRIBUTES })
    });
    let blocks = blocks.collect::<Result<_, _>>()?;
    Ok(Sprite { x: 0, y: 0, part: Some(LETTERS_PART), blocks })
}

/// What is said of what they recover, with a sign for how they won (`0x7D43A`).
fn rest_text(program: &Memory, rest: Rest) -> Result<Sprite, DataError> {
    const CODES: u32 = 0x7_E46A;
    const PLACES: u32 = 0x7_E48A;
    const COUNT: u32 = 8;
    const VICTORIES: u32 = Memory::encrypted(0x7_D4DA);
    /// The one that is that sign.
    const VICTORY: u32 = 5;
    let blocks = (0..COUNT).map(|number| {
        let from = if number == VICTORY {
            VICTORIES + 4 * u32::from(rest.kind)
        } else {
            CODES + 4 * number
        };
        let place = PLACES + 4 * number;
        let [x, y] = [word(program, place)?, word(program, place + 2)?].map(|one| one as i16);
        let code = word(program, from)?.wrapping_add(LETTERS);
        Ok(Block { x, y, code, attributes: word(program, from + 2)? })
    });
    let blocks = blocks.collect::<Result<_, _>>()?;
    Ok(Sprite { x: 0, y: 0, part: Some(LETTERS_PART), blocks })
}

/// What is under the name of the winner (`0x7D580`).
fn wins_text(program: &Memory, under: Under) -> Result<Sprite, DataError> {
    const CODES: u32 = 0x7_E44C;
    const ATTRIBUTES: u16 = 0x81E;
    let (from, lines) = under.codes();
    let mut blocks = vec![];
    for line in 0..lines {
        let code = word(program, CODES + from + 2 * line)?.wrapping_add(LETTERS);
        blocks.push(Block { x: 0, y: 16 * line as i16, code, attributes: ATTRIBUTES });
    }
    Ok(Sprite { x: 0, y: 0, part: Some(LETTERS_PART), blocks })
}
