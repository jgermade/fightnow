//! What is drawn over a fight: scores, health bars, clock and names, the messages that start
//! and end each round, and the points that the winner gets.
//!
//! It is all sprites. Most of them have a fixed place in the object list, where the original
//! writes them only when they change.

pub(crate) mod bonus;
mod praise;

use self::{bonus::Bonus, praise::Praise};
use crate::{
    DataError,
    animation::Pose,
    fight::{Fight, Fighter, Outcome, effects::STAGE_END, score},
    rom::{Program, Table},
    sound::orders::{self, Asked},
    sprite::{Drawn, Placement, Sprite},
    stage,
    video::Object,
};
use alloc::{vec, vec::Vec};
use core::ops::Range;

/// Places of the object list, and the ones where each thing starts.
const PLACES: usize = 72;
const SUPER_PLACES: usize = 84;
const SCORES: [usize; 2] = [0, 7];
const CLOCK: usize = 14;
const RECORD_NAME: usize = 16;
const RECORD: usize = 19;
const NAMES: [usize; 2] = [28, 37];
/// First and second round won by each player.
const MARKS: [[usize; 2]; 2] = [[33, 34], [42, 43]];
const SUPER_MARKS: [[usize; 2]; 2] = [[80, 81], [82, 83]];
const BAR_ENDS: [usize; 2] = [44, 54];
const BARS: [usize; 2] = [45, 55];
const MESSAGE: usize = 64;
const MESSAGE_END: usize = 80;

/// Horizontal positions of all that.
const SCORES_X: [u16; 2] = [0x20, 0x128];
const CLOCK_X: u16 = 0xB0;
const RECORD_NAME_X: u16 = 0x7C;
const RECORD_X: u16 = 0xA4;
const MARKS_X: [[u16; 2]; 2] = [[0, 0x10], [0x170, 0x160]];
const BAR_ENDS_X: [u16; 2] = [0x10, 0x160];
const BARS_X: [u16; 2] = [0xA0, 0xD0];
/// Heights.
const SCORES_Y: u16 = 0xF0;
const MARKS_Y: u16 = 0xE0;
const BARS_Y: u16 = 0xDC;
const CLOCK_Y: u16 = 0xD0;

/// Palettes: of the texts, of those that blink and of the bars. The bar of the first player is flipped.
const TEXT: u16 = 0xD;
const BLINK: u16 = 0xE;
const LOSE_BLINK: u16 = 0xF;
const BAR: u16 = 0xC;
const FLIPPED: u16 = 0x20;

/// First code of each font.
const SMALL_FONT: u16 = 0x8000;
const MEDIUM_FONT: u16 = 0x8080;
const SCORE_DIGITS: u16 = 0x80B0;
const LARGE_DIGITS: u16 = 0x8100;
const BAR_END: u16 = 0x81FF;
const FULL: u16 = 0x81DE;
const EMPTY: u16 = 0x81EE;
const MARK: u16 = 0x815F;
/// Pieces of 16 pixels of a health bar, and the codes of the one that is partly full.
const PIECES: usize = 9;
const PARTLY_FULL: Table = Table(0x969E);

/// Texts of each font.
pub(crate) const SMALL_TEXTS: Table = Table(0x8_D6BA);
const MEDIUM_TEXTS: Table = Table(0x8_DFD4);
const QUOTES: Table = Table::only_super(0x1_B400);
const LARGE_TEXTS: Table = Table(0x8_E37C);
/// Those of the endings, in the medium font too.
const ENDING_TEXTS: Table = Table(0x9_0770);
const SUPER_ENDING_TEXTS_LOWER: u16 = 2;
/// Numbers of the texts: `1P` and `2P`, and `BATTLE`.
const PLAYERS: [u32; 2] = [0, 2];
const BATTLE: u32 = 0x14;
const SUPER_BATTLE: u32 = 0x1E;
const BATTLE_AT: (usize, u16, u16) = (70, 0xD8, 0x78);
const DRAW: u32 = 0xA;
const DOUBLE_KNOCKOUT: u32 = 0xB;
const TIME_OVER: u32 = 0x12;
/// What scores after a round: time, health and the sum.
const TALLIES: [u32; 3] = [14, 15, 16];

/// Horizontal position of the name of the second player, and the names, by character
/// (`0x96BE`).
const SECOND_NAME_X: Table = Table(0x9742);
const NAME_TEXTS: Table = Table(0x975A);
/// Those of who has the other colors, by their usual numbers.
const OTHER_NAME_TEXTS: Table = Table::champion(0x9B4E);
/// The best score and who made it, before anybody plays.
const RECORDS: Table = Table(0xDC8);

/// Poses of the sign between the bars (`0x11612`). It blinks from this health down.
const SIGN: Table = Table(0x1_187E);
const SIGN_AT: (i16, i16) = (0xC0, 0xCF);
const LOW_HEALTH: i16 = 0x30;
/// Poses of `ROUND` with each number, and of `FIGHT` (`0x1ACEA`).
const ROUNDS: Table = Table(0x1_AEEE);
/// What is said instead of counting the points of the last round of *Champion Edition*: its poses, where it is, and how
/// long the first one lasts (`0x2DD5C` there).
const NO_BONUS: Table = Table::champion(0x2_DDD2);
const NO_BONUS_AT: (i16, i16) = (0xC0, 0xA0);
const NO_BONUS_TIME: u8 = 45;
const FIGHT: Table = Table(0x1_B036);
const BANNER_AT: (i16, i16) = (0xC0, 0x90);
const CLOSED: i16 = -16;
/// Poses of `BONUS STAGE` and of `START!` (`0x1AE88`).
const BONUS_STAGE: Table = Table(0x1_B01A);
const START: Table = Table(0x1_B052);
/// The letters of the first one start this far.
const APART: i16 = 0x40;
/// Poses of the winners, by character, and of what is said to who plays alone (`0x227D8`).
const WINNERS: Table = Table(0x2_28AE);
const CHAMPION_WINNERS: Table = Table::champion(0x2_D932);
/// The text that blinks with other colors, `YOU LOSE` in the first variant.
const LOSE_TEXT: u32 = 9;
/// After the names.
/// Steps until a voice has said each name (`0x4AADA` in *Super Street Fighter II*).
const NAME_LENGTHS: [u8; 16] = [22, 42, 32, 24, 22, 36, 36, 36, 36, 36, 36, 28, 36, 40, 40, 36];
/// Rounds to win a fight.
const ROUNDS_TO_WIN: u8 = 2;
const YOU_WIN: u32 = 0;
const YOU_LOSE: u32 = 1;
const WINNER_AT: (i16, i16) = (0xC0, 0xA0);
/// What the tallies are made of (`0x204DC`).
const TALLY_X: i16 = 0xD8;
const TALLIES_Y: [i16; 3] = [0xB0, 0xA0, 0x88];
/// The same in *Super Street Fighter II* (`0x47076` there).
const SUPER_TALLY_X: i16 = 0xE8;
const SUPER_TALLIES_Y: [i16; 3] = [0xA8, 0x90, 0x70];
const TALLY_LAYOUT: u16 = 0x2D;
/// Points of each unit, as an entry of the table of points, and what all the health is worth.
const TALLY_POINTS: u32 = 2;
const PERFECT: u16 = 300;

fn word(program: &Program, address: u32) -> Result<u16, DataError> {
    program.u16(address).ok_or(DataError { address })
}

fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

/// Entry of a table of offsets from its own start.
fn entry(program: &Program, table: u32, index: u32) -> Result<u32, DataError> {
    Ok(table + u32::from(word(program, table + 2 * index)?))
}

/// Turns a height upside down, like the game does: only the low byte is negated.
fn down(y: u16) -> u16 {
    (y & 0xFF00 | !y & 0x00FF).wrapping_add(1)
}

/// The part with a fixed place in the object list.
#[derive(Clone)]
pub(crate) struct Board {
    places: Vec<Object>,
    is_backwards: bool,
    /// Something in front of it.
    over: Vec<Object>,
}

const NOTHING: Object = Object { x: 0, y: 0, code: 0, attributes: 0 };

impl Board {
    /// The other sprites go after these places, and the list has an end.
    pub fn new(places: usize) -> Self {
        Self { places: vec![NOTHING; places], is_backwards: false, over: Vec::new() }
    }

    /// That of *Super Street Fighter II*, whose board shows the last ones in front.
    pub fn backwards(places: usize) -> Self {
        Self { places: vec![NOTHING; places], is_backwards: true, over: Vec::new() }
    }

    /// What there is, from front to back.
    pub fn objects(&self) -> impl Iterator<Item = Object> {
        let last = self.places.len().saturating_sub(1);
        let places = 0..self.places.len();
        let in_order =
            places.map(move |i| self.places[if self.is_backwards { last - i } else { i }]);
        self.over.iter().copied().chain(in_order.filter(|object| *object != NOTHING))
    }

    /// Puts another one in front of this one, in the place of the last that was there.
    pub fn cover(&mut self, other: &Self) {
        self.over = other.objects().collect();
    }

    /// Something that is already where it goes.
    pub fn set(&mut self, place: usize, object: Object) {
        self.places[place] = object;
    }

    pub fn put(&mut self, place: usize, (x, y): (u16, u16), code: u16, attributes: u16) {
        self.places[place] = Object { x: x + 0x40, y: down(y), code, attributes };
    }

    /// Writes a number, without the zeros on the left unless `zeros`. The last digit is always there.
    fn number(
        &mut self,
        mut place: usize,
        (mut x, y): (u16, u16),
        number: u32,
        digits: u32,
        (font, width): (u16, u16),
        zeros: bool,
    ) {
        for digit in (0..digits).rev() {
            let rest = number / 10_u32.pow(digit);
            if rest > 0 || zeros || digit == 0 {
                self.put(place, (x, y), font + (rest % 10) as u16, TEXT);
                place += 1;
            }
            x += width;
        }
    }

    /// Leaves some places without anything.
    pub fn clear(&mut self, places: Range<usize>) {
        self.places[places].fill(NOTHING);
    }

    /// Writes a text of the small font (`0x4AF8`).
    pub fn small_text(&mut self, program: &Program, text: u32) -> Result<(), DataError> {
        self.bytes(program, (program.at(SMALL_TEXTS), text, usize::MAX), SMALL_FONT, 8, |at| {
            let [x, y, palette] =
                program.bytes::<3>(at).ok_or(DataError { address: at })?.map(u16::from);
            // Its lines are counted from the top.
            Ok((3, (8 * x, down(2 * y)), palette))
        })
        .map(|_| ())
    }

    /// Writes a text of the medium font (`0x4BB6`).
    pub fn medium_text(&mut self, program: &Program, text: u32) -> Result<(), DataError> {
        self.medium_letters(program, text, usize::MAX).map(|_| ())
    }

    /// The same, but only the first letters, as if it was being written. Returns whether that is all.
    pub fn medium_letters(
        &mut self,
        program: &Program,
        text: u32,
        most: usize,
    ) -> Result<bool, DataError> {
        self.medium_letters_of(program, (program.at(MEDIUM_TEXTS), text, most), 0)
    }

    /// The same with what the winners say in *Super Street Fighter II* (`0x6E18` there).
    pub fn quote_letters(
        &mut self,
        program: &Program,
        text: u32,
        most: usize,
    ) -> Result<bool, DataError> {
        self.medium_letters_of(program, (program.at(QUOTES), text, most), 0)
    }

    /// The first letters of a text of the endings (`0x5280`). Returns whether that is all.
    pub fn ending_letters(
        &mut self,
        program: &Program,
        text: u32,
        most: usize,
    ) -> Result<bool, DataError> {
        // They are a little lower in *Super Street Fighter II*.
        let lower = if program.is_super() { SUPER_ENDING_TEXTS_LOWER } else { 0 };
        self.medium_letters_of(program, (program.at(ENDING_TEXTS), text, most), lower)
    }

    fn medium_letters_of(
        &mut self,
        program: &Program,
        text: (u32, u32, usize),
        lower: u16,
    ) -> Result<bool, DataError> {
        self.bytes(program, text, MEDIUM_FONT, 12, |at| {
            let position = (byte(program, at)?, byte(program, at + 1)?);
            let height = (byte(program, at + 2)?, byte(program, at + 3)?);
            let [x, y] = [position, height].map(|(high, low)| u16::from_be_bytes([high, low]));
            Ok((5, (x, y - lower), (byte(program, at + 4)? & 0x1F).into()))
        })
    }

    fn bytes(
        &mut self,
        program: &Program,
        (table, text, mut left): (u32, u32, usize),
        font: u16,
        width: u16,
        header: impl Fn(u32) -> Result<(u32, (u16, u16), u16), DataError>,
    ) -> Result<bool, DataError> {
        let mut at = entry(program, table, text)?;
        let mut place = usize::from(word(program, at)? / 8);
        at += 2;
        loop {
            let (size, (mut x, y), palette) = header(at)?;
            at += size;
            loop {
                let letter = byte(program, at)?;
                at += 1;
                match letter {
                    0 => return Ok(true),
                    b'/' => break,
                    _ if left == 0 => return Ok(false),
                    b' ' => {}
                    _ => {
                        self.put(place, (x, y), font + u16::from(letter), palette);
                        place += 1;
                    }
                }
                left -= 1;
                x += width;
            }
        }
    }

    /// Writes a text of the large font (`0x4C82`).
    pub fn large_text(&mut self, program: &Program, text: u32) -> Result<(), DataError> {
        const NEW_LINE: u16 = 0xFFFF;
        let mut at = entry(program, program.at(LARGE_TEXTS), text)?;
        let mut place = usize::from(word(program, at)? / 8);
        at += 2;
        loop {
            let position = (word(program, at)?, word(program, at + 2)?);
            let palette = word(program, at + 4)?;
            let (next, ended) = self.codes(program, &mut place, at + 6, position, palette)?;
            at = next;
            if ended != NEW_LINE {
                return Ok(());
            }
        }
    }

    /// Writes large codes up to a mark. Returns what follows and the mark.
    pub fn codes(
        &mut self,
        program: &Program,
        place: &mut usize,
        mut at: u32,
        (mut x, y): (u16, u16),
        palette: u16,
    ) -> Result<(u32, u16), DataError> {
        loop {
            let code = word(program, at)?;
            at += 2;
            if matches!(code, 0 | 0xFFFF) {
                return Ok((at, code));
            }
            self.put(*place, (x, y), code, palette);
            *place += 1;
            x += 0x10;
        }
    }

    fn name(
        &mut self,
        program: &Program,
        player: usize,
        fighter: &Fighter,
    ) -> Result<(), DataError> {
        let character = fighter.character.index;
        // Outside of Japan, three of the bosses have the names of each other.
        let character = match character {
            8 => 10,
            10 => 11,
            11 => 8,
            other => other.into(),
        };
        let x = [0x20, word(program, program.at(SECOND_NAME_X) + 2 * character)?][player];
        let at = if fighter.outfit != 0 && program.is_champion() {
            entry(program, program.at(OTHER_NAME_TEXTS), fighter.character.index.into())?
        } else {
            entry(program, program.at(NAME_TEXTS), character)?
        };
        let mut place = NAMES[player];
        self.codes(program, &mut place, at + 2, (x, CLOCK_Y), word(program, at)?).map(|_| ())
    }

    fn marks(&mut self, program: &Program, wins: [u8; 2]) {
        let places = if program.is_super() { SUPER_MARKS } else { MARKS };
        for (player, wins) in wins.into_iter().enumerate() {
            for i in 0..usize::from(wins).min(2) {
                self.put(places[player][i], (MARKS_X[player][i], MARKS_Y), MARK, TEXT);
            }
        }
    }

    /// Draws a health bar, from the center (`0x94D0`).
    fn bar(&mut self, program: &Program, player: usize, health: i16) -> Result<(), DataError> {
        for piece in 0..PIECES {
            let left = health - 16 * piece as i16;
            let (code, attributes) = match left {
                16.. => (FULL, BAR),
                // In the bar of the second player the pieces are not flipped.
                0.. => {
                    let code = word(program, program.at(PARTLY_FULL) + 2 * left as u32)?;
                    (code, if player == 0 { BAR | FLIPPED } else { BAR })
                }
                _ => (EMPTY, BAR),
            };
            let x = 0x10 * piece as u16;
            let x = if player == 0 { BARS_X[0] - x } else { BARS_X[1] + x };
            self.put(BARS[player] + piece, (x, BARS_Y), code, attributes);
            if program.is_super() && !program.fixes() && player == 0 && (0..16).contains(&left) {
                // There, the original writes the rest of the bar of the first player in the wrong place.
                break;
            }
        }
        Ok(())
    }

    fn clear_message(&mut self) {
        let end = self.places.len().min(MESSAGE_END);
        self.places[MESSAGE..end].fill(NOTHING);
    }
}

/// `ROUND` with its number and then `FIGHT`. They open from the center and close.
#[derive(Clone)]
struct Banner {
    phase: BannerPhase,
    pose: Option<Pose>,
    /// How open it is, from [`CLOSED`] to zero.
    spread: i16,
    /// The number of the round has gone.
    announced: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BannerPhase {
    New,
    Round,
    Opening {
        fight: bool,
    },
    Waiting {
        fight: bool,
        steps: u8,
    },
    Closing,
    /// `BONUS STAGE`, and then `START!`.
    Bonus {
        steps: u8,
    },
    BonusClosing,
    Start {
        steps: u8,
    },
    Ending,
}

impl Banner {
    /// Advances one step. Returns false when it has ended, which is when the players can move.
    fn step(
        &mut self,
        program: &Program,
        board: &mut Board,
        (battle, round, bonus): (u32, u8, bool),
        sounds: &mut Asked,
    ) -> Result<bool, DataError> {
        let last = round >= Fight::last_round(program);
        self.phase = match self.phase {
            BannerPhase::New if bonus => BannerPhase::Round,
            BannerPhase::Round if bonus => {
                self.pose = Some(Pose::read(program, program.at(BONUS_STAGE))?);
                self.spread = APART;
                BannerPhase::Bonus { steps: 120 }
            }
            BannerPhase::Bonus { steps } => {
                self.spread = (self.spread - 1).max(0);
                match steps {
                    1 => BannerPhase::BonusClosing,
                    _ => BannerPhase::Bonus { steps: steps - 1 },
                }
            }
            BannerPhase::BonusClosing => {
                self.spread -= 1;
                if self.spread == CLOSED {
                    self.pose = Some(Pose::read(program, program.at(START))?);
                    BannerPhase::Start { steps: 110 }
                } else {
                    self.phase
                }
            }
            BannerPhase::Start { steps } => {
                self.spread = (self.spread + 1).min(0);
                match steps {
                    1 => BannerPhase::Ending,
                    _ => BannerPhase::Start { steps: steps - 1 },
                }
            }
            BannerPhase::New => {
                let text = if program.is_super() { SUPER_BATTLE } else { BATTLE };
                board.small_text(program, text)?;
                let (place, x, y) = BATTLE_AT;
                board.number(place, (x, y), battle.min(99), 2, (SMALL_FONT, 8), true);
                BannerPhase::Round
            }
            BannerPhase::Round => {
                let round = u32::from(round.min(Fight::last_round(program)));
                self.pose = Some(Pose::read(program, entry(program, program.at(ROUNDS), round)?)?);
                self.spread = CLOSED;
                BannerPhase::Opening { fight: false }
            }
            BannerPhase::Opening { fight } if self.spread == 0 => {
                sounds.insert(
                    match (fight, last) {
                        (true, _) => orders::FIGHT,
                        (_, true) => orders::FINAL,
                        (_, false) => orders::ROUND,
                    },
                    false,
                );
                let fight_steps = if program.is_super() { 49 } else { 50 };
                BannerPhase::Waiting { fight, steps: if fight { fight_steps } else { 40 + 30 } }
            }
            BannerPhase::Opening { .. } => {
                self.spread += 2;
                self.phase
            }
            BannerPhase::Waiting { fight, steps: 1 } => {
                if fight {
                    BannerPhase::Ending
                } else {
                    BannerPhase::Closing
                }
            }
            BannerPhase::Waiting { fight, steps } => {
                if !fight && steps == 31 {
                    let number = orders::FIRST_ROUND + u16::from(round);
                    sounds.insert(if last { orders::ROUND } else { number }, false);
                }
                BannerPhase::Waiting { fight, steps: steps - 1 }
            }
            BannerPhase::Closing => {
                self.spread -= 1;
                if self.spread == CLOSED {
                    self.announced = true;
                    self.pose = Some(Pose::read(program, program.at(FIGHT))?);
                    BannerPhase::Opening { fight: true }
                } else {
                    self.phase
                }
            }
            BannerPhase::Ending if self.pose.is_some() => {
                self.pose = None;
                board.clear_message();
                BannerPhase::Ending
            }
            BannerPhase::Ending => return Ok(false),
        };
        Ok(true)
    }
}

/// The sign between the health bars.
#[derive(Clone)]
struct Sign {
    pose: Pose,
    timer: u16,
    phase: SignPhase,
}

#[derive(Clone, PartialEq, Eq)]
enum SignPhase {
    Still,
    Blinking,
    /// Somebody has lost.
    Done,
}

impl Sign {
    fn step(
        &mut self,
        program: &Program,
        stage: u32,
        health: [i16; 2],
        (heard, sounds): (bool, &mut Asked),
    ) -> Result<bool, DataError> {
        match self.phase {
            // They are not compared in the same way.
            SignPhase::Still if health[0] < LOW_HEALTH || health[1] <= LOW_HEALTH => {
                self.phase = SignPhase::Blinking;
                if heard {
                    sounds.insert(orders::crowd(program, stage)?, false);
                }
                return Ok(heard);
            }
            SignPhase::Blinking => {
                self.timer -= 1;
                if self.timer == 0 {
                    self.pose = Pose::read(program, self.pose.next(program)?)?;
                    self.timer = self.pose.duration;
                }
                if health.iter().any(|health| *health < 0) {
                    self.phase = SignPhase::Done;
                    self.pose = Pose::read(program, program.at(SIGN))?;
                }
            }
            _ => {}
        }
        Ok(false)
    }
}

/// The clock blinks near the end (`0x916A`).
#[derive(Clone, Default)]
struct Blink {
    /// The time in the last frame.
    time: Option<u8>,
    changed: bool,
    frames: u8,
}

impl Blink {
    /// It starts below this time, or this one in a bonus stage.
    const TIME: u8 = 15;
    const BONUS_TIME: u8 = 10;
    /// The barrels left, where they are counted.
    const BARRELS: u8 = 6;

    fn frame(&mut self, fight: &Fight) {
        let limit = match fight.stage {
            stage::BARRELS => Self::BARRELS,
            _ if fight.is_bonus() => Self::BONUS_TIME,
            _ => Self::TIME,
        };
        if fight.is_time_over() || fight.outcome().is_some() {
            self.changed = false;
        } else {
            let mut last = self.time.replace(fight.time_left());
            if fight.stage == stage::BARRELS {
                // They are counted after the clock would have been.
                last = self.time;
            }
            if last.is_none_or(|time| time >= limit) {
                return;
            }
            if self.frames > 1 {
                self.frames -= 1;
                return;
            }
            // The first time it only starts to count.
            self.changed = self.frames == 1 && !self.changed;
            self.frames = if self.changed { 2 } else { 4 };
        }
    }
}

/// The name of the winner, blinking.
#[derive(Clone)]
struct Winner {
    /// See [`Fight::effects`].
    place: u8,
    pose: Pose,
    /// The computer won.
    lost: bool,
    /// Whose name is said.
    name: Option<u8>,
    /// It has the other colors when it blinks.
    other_colors: bool,
    blink: bool,
    timer: u8,
    /// It is not drawn in its first step.
    steps: u8,
}

/// One of the numbers of the tally.
#[derive(Clone)]
struct Tally {
    /// See [`Fight::effects`].
    place: u8,
    /// Entry of [`TALLIES`].
    kind: usize,
    /// What is left to score.
    left: u16,
    /// What is seen.
    shown: u16,
    /// It has not seen yet that there is nothing left.
    busy: bool,
    /// Steps since it appeared. It is not drawn in the first one.
    steps: u8,
}

/// What happens after a round, once the winner celebrates. Its times are frames.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The round has not ended.
    None,
    Start,
    TimeOver(u8),
    Result,
    Announced(u8),
    /// Waits before each number, and creates it.
    Before {
        tally: usize,
        frames: u8,
    },
    Tally(usize),
    Counting,
    After(u8),
    Done,
}

/// What passes from one round to the next one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Record {
    /// The best score.
    pub best: u32,
    /// Letters of who made it.
    name: [u8; 3],
    /// Number of the fight.
    pub battle: u32,
    /// Number of the round, from zero.
    pub round: u8,
}

impl Record {
    /// The same in the next round.
    pub fn next_round(self) -> Self {
        Self { round: self.round + 1, ..self }
    }

    /// The same in the first round of the next fight.
    pub fn next_fight(self) -> Self {
        Self { battle: self.battle + 1, round: 0, ..self }
    }

    /// The same at the start of the current fight.
    pub(crate) fn again(self) -> Self {
        Self { round: 0, ..self }
    }

    /// The same with somebody else as the best one.
    pub(crate) fn named(self, name: [u8; 3]) -> Self {
        Self { name, ..self }
    }

    /// The same when another game starts.
    pub fn next_game(self) -> Self {
        Self { battle: 1, round: 0, ..self }
    }

    /// When the machine is turned on.
    pub fn new(program: &Program) -> Result<Self, DataError> {
        let address = program.at(RECORDS);
        let raw = program.bytes::<8>(address).ok_or(DataError { address })?;
        let best = raw[..4]
            .iter()
            .fold(0, |sum, pair| 100 * sum + 10 * u32::from(pair >> 4) + u32::from(pair & 0xF));
        Ok(Self { best, name: [raw[4], raw[5], raw[6]], battle: 1, round: 0 })
    }
}

/// Everything over the fight in a round.
#[derive(Clone)]
pub struct Hud {
    board: Board,
    record: Record,
    /// The health that the bars show. It goes down one by one.
    health: [i16; 2],
    /// The health when the time ended. The hits that follow are not shown.
    last_health: Option<[i16; 2]>,
    blink: Blink,
    sign: Option<Sign>,
    /// The music has changed because of it.
    is_fast: bool,
    /// It fades when somebody wins.
    fades: bool,
    banner: Option<Banner>,
    winner: Option<Winner>,
    praises: [Option<Praise>; 2],
    /// Steps since [`NO_BONUS`] is there.
    no_bonus: Option<u8>,
    tallies: Vec<Tally>,
    /// Hundreds of points scored by the tally.
    total: u16,
    /// What it was when the last noise was asked for.
    heard: u16,
    /// The points are going to the score.
    counting: bool,
    ending: Ending,
    /// In a bonus stage.
    bonus: Option<Bonus>,
}

impl Hud {
    /// The start of a round.
    pub fn new(program: &Program, record: Record, fight: &Fight) -> Result<Self, DataError> {
        let mut hud = Self {
            board: if program.is_super() {
                Board::backwards(SUPER_PLACES)
            } else {
                Board::new(PLACES)
            },
            record,
            health: [Fighter::HEALTH; 2],
            last_health: None,
            blink: Blink::default(),
            sign: None,
            is_fast: false,
            fades: !program.is_super(),
            banner: Some(Banner {
                phase: BannerPhase::New,
                pose: None,
                spread: CLOSED,
                announced: false,
            }),
            winner: None,
            praises: [const { None }; 2],
            no_bonus: None,
            tallies: Vec::new(),
            total: 0,
            heard: 0,
            counting: false,
            ending: Ending::None,
            bonus: fight.is_bonus().then(Bonus::new),
        };
        for player in 0..2 {
            if fight.is_bonus() && player != fight.lone_player() {
                continue;
            }
            // The computer has no score.
            if fight.fighters[player].computer().is_none() {
                hud.board.medium_text(program, PLAYERS[player])?;
            }
            hud.board.name(program, player, &fight.fighters[player])?;
            if fight.is_bonus() {
                continue;
            }
            let flip = if player == 0 { FLIPPED } else { 0 };
            let end = (BAR_ENDS_X[player], BARS_Y);
            hud.board.put(BAR_ENDS[player], end, BAR_END, BAR | flip);
        }
        hud.board.marks(program, fight.wins);
        hud.update(program, fight)?;
        Ok(hud)
    }

    /// What goes on after a fight, for the next one.
    pub(crate) fn set_record(&mut self, record: Record) {
        self.record = record;
    }

    /// The players have their numbers although nobody plays, and there are no points.
    pub(crate) fn name_players(&mut self, program: &Program) -> Result<(), DataError> {
        PLAYERS.into_iter().try_for_each(|text| self.board.medium_text(program, text))
    }

    /// Starts a frame, which can have a step or not. It goes after that of the fight.
    pub fn frame(&mut self, program: &Program, fight: &mut Fight) -> Result<(), DataError> {
        if self.is_waiting() {
            return Ok(());
        }
        let mut health = [0, 1].map(|player: usize| fight.fighters[player].health);
        if fight.is_time_over() {
            health = *self.last_health.get_or_insert(health);
        }
        for (shown, health) in self.health.iter_mut().zip(health) {
            *shown -= i16::from(*shown != health);
        }
        self.blink.frame(fight);
        self.update(program, fight)?;
        if !fight.has_ended() {
            return Ok(());
        }
        if let Some(bonus) = &mut self.bonus {
            bonus.advance_ending(program, &mut self.board, fight)
        } else {
            self.advance_ending(program, fight)
        }
    }

    fn update(&mut self, program: &Program, fight: &Fight) -> Result<(), DataError> {
        let mut leads = false;
        for (player, fighter) in fight.fighters.iter().enumerate() {
            if self.bonus.is_some() && player != fight.lone_player() {
                continue;
            }
            let position = (SCORES_X[player], SCORES_Y);
            let font = (SCORE_DIGITS, 12);
            if fighter.computer().is_none() {
                self.board.number(SCORES[player], position, fighter.score, 7, font, false);
            }
            if self.bonus.is_none() {
                self.board.bar(program, player, self.health[player])?;
            }
            self.record.best = self.record.best.max(fighter.score);
            leads |= fighter.score == self.record.best;
        }
        let best = self.record.best;
        self.board.number(RECORD, (RECORD_X, SCORES_Y), best, 7, (SCORE_DIGITS, 12), false);
        let (name, x) = if leads { (*b" HI", 0x78) } else { (self.record.name, RECORD_NAME_X) };
        for ((letter, place), x) in name.into_iter().zip(RECORD_NAME..).zip((x..).step_by(12)) {
            self.board.put(place, (x, SCORES_Y), MEDIUM_FONT + u16::from(letter), TEXT);
        }
        let time = fight.time_left().into();
        // In *Super Street Fighter II* it is one pixel lower, unless no barrels are left (`0xE1C4` there).
        let no_barrels = fight.stage == stage::BARRELS && fight.is_time_over();
        let clock = (CLOCK_X, CLOCK_Y - u16::from(program.is_super() && !no_barrels));
        self.board.number(CLOCK, clock, time, 2, (LARGE_DIGITS, 16), true);
        if let Some(bonus) = &mut self.bonus {
            bonus.update(program, &mut self.board, fight)?;
        }
        if self.blink.changed {
            self.board.places[CLOCK..RECORD_NAME].iter_mut().for_each(|it| it.attributes = BLINK);
        }
        Ok(())
    }

    /// What the original does at `0x88B0`.
    fn advance_ending(&mut self, program: &Program, fight: &mut Fight) -> Result<(), DataError> {
        let outcome = fight.outcome();
        self.ending = match self.ending {
            Ending::None => {
                self.board.marks(program, fight.wins);
                Ending::Start
            }
            Ending::Start if fight.is_time_over() => {
                self.board.large_text(program, TIME_OVER)?;
                Ending::TimeOver(240)
            }
            Ending::Start => Ending::Result,
            Ending::TimeOver(1) => {
                self.board.clear_message();
                Ending::Result
            }
            Ending::TimeOver(frames) => Ending::TimeOver(frames - 1),
            Ending::Result => match outcome {
                Some(Outcome::Winner(winner)) => {
                    let lost = fight.fighters[usize::from(winner)].computer().is_some();
                    // In *Champion Edition* there are more names before those texts.
                    let (names, list) = match program {
                        _ if program.is_super() => (16, CHAMPION_WINNERS),
                        _ if program.is_champion() => (12, CHAMPION_WINNERS),
                        _ => (8, WINNERS),
                    };
                    let text = if lost {
                        names + YOU_LOSE
                    } else if fight.fighters.iter().any(|fighter| fighter.computer().is_some()) {
                        names + YOU_WIN
                    } else {
                        fight.fighters[usize::from(winner)].character.index.into()
                    };
                    let pose = Pose::read(program, entry(program, program.at(list), text)?)?;
                    let place = fight.take_place().unwrap_or_default();
                    let name = (program.is_super() && text < names).then_some(text as u8);
                    self.fades =
                        !program.is_super() || self.is_fast || fight.wins.contains(&ROUNDS_TO_WIN);
                    if self.fades {
                        fight.sounds.push(orders::FADE);
                    }
                    self.winner = Some(Winner {
                        place,
                        pose,
                        lost,
                        name,
                        // In *Champion Edition* the original does not take the new names
                        // into account.
                        other_colors: text == LOSE_TEXT && !program.is_super(),
                        blink: false,
                        timer: 4,
                        steps: 0,
                    });
                    Ending::Announced(60)
                }
                _ => {
                    let lost = fight.fighters[0].health < 0;
                    let text = if lost { DOUBLE_KNOCKOUT } else { DRAW };
                    self.board.large_text(program, text)?;
                    Ending::Announced(180)
                }
            },
            Ending::Announced(1) if outcome == Some(Outcome::Draw) => {
                self.board.clear_message();
                Ending::Done
            }
            Ending::Announced(1) => {
                if let Some(winner) = self.winner.take() {
                    fight.leave_place(winner.place);
                    if winner.lost {
                        // The computer does not count its points.
                        self.ending = Ending::After(181);
                        return Ok(());
                    }
                }
                if program.is_champion() && self.record.round >= Fight::last_round(program) {
                    self.no_bonus = Some(0);
                    self.ending = Ending::After(120);
                    return Ok(());
                }
                Ending::Before { tally: 0, frames: 4 }
            }
            Ending::Announced(frames) => {
                if self.fades {
                    fight.sounds.push(orders::FADE);
                }
                Ending::Announced(frames - 1)
            }
            Ending::Before { tally, frames: 1 } => Ending::Tally(tally),
            Ending::Before { tally, frames } => Ending::Before { tally, frames: frames - 1 },
            Ending::Tally(kind) => {
                self.board.large_text(program, TALLIES[kind])?;
                let place = fight.take_place().unwrap_or_default();
                let tally = Tally { place, kind, left: 0, shown: 0, busy: kind < 2, steps: 0 };
                // They count in the order of their places.
                let at = self.tallies.partition_point(|other| other.place < place);
                self.tallies.insert(at, tally);
                match kind {
                    0 => Ending::Before { tally: 1, frames: 30 },
                    1 => Ending::Before { tally: 2, frames: 50 },
                    _ => Ending::Counting,
                }
            }
            Ending::Counting if self.tallies.iter().all(|tally| !tally.busy) => Ending::After(120),
            Ending::Counting => Ending::Counting,
            Ending::After(1) => Ending::Done,
            Ending::After(frames) => Ending::After(frames - 1),
            Ending::Done => Ending::Done,
        };
        Ok(())
    }

    /// The music is not the one that the round had when it started.
    pub(crate) fn has_other_music(&self) -> bool {
        self.is_fast
    }

    /// Goes on, after a step of the fight.
    pub fn step(&mut self, program: &Program, fight: &mut Fight) -> Result<(), DataError> {
        match &mut self.sign {
            _ if fight.is_bonus() => {}
            None => {
                let pose = Pose::read(program, program.at(SIGN))?;
                self.sign = Some(Sign { timer: pose.duration, pose, phase: SignPhase::Still });
            }
            Some(sign) => {
                // In *Super Street Fighter II* the music is faster only when somebody can win.
                let heard = !program.is_super() || fight.wins.iter().any(|wins| *wins > 0);
                let health = fight.health_before_hits();
                let sounds = (heard, &mut fight.sounds);
                self.is_fast |= sign.step(program, fight.stage, health, sounds)?;
            }
        }
        let waiting = self.is_waiting();
        if let Some(banner) = &mut self.banner {
            let Record { battle, round, .. } = self.record;
            if !banner.step(
                program,
                &mut self.board,
                (battle, round, fight.is_bonus()),
                &mut fight.sounds,
            )? {
                self.banner = None;
            } else if banner.announced {
                fight.announce();
            }
        }
        if waiting && !self.is_waiting() {
            fight.leave_first_place();
        }
        if let Some(bonus) = &mut self.bonus {
            return bonus.step(program, fight);
        }
        for (player, praise) in self.praises.iter_mut().enumerate() {
            if praise.as_mut().is_some_and(|praise| !praise.step()) {
                *praise = None;
                // Another one waits for the next step.
                continue;
            }
            let feat = fight.take_feat(player).filter(|_| program.is_super());
            let Some(feat) = feat else { continue };
            let fighter = &mut fight.fighters[player];
            if fighter.computer().is_none() {
                let (mut new, points) = Praise::new(program, player, feat)?;
                if praise.is_some() {
                    new.slide();
                }
                *praise = Some(new);
                score::add(&mut fighter.score, points);
            }
        }
        if let Some(winner) = &mut self.winner {
            // The rest, when the first word ends (`0x4AADA` in *Super Street Fighter II*).
            let rest = match winner.name {
                _ if !program.is_super() => 10,
                None => 24,
                Some(name) => NAME_LENGTHS[usize::from(name) % NAME_LENGTHS.len()],
            };
            if winner.steps == 0 || winner.steps == rest {
                fight.sounds.insert(
                    match (winner.steps, winner.name) {
                        (0, Some(name)) => orders::NAME + u16::from(name),
                        (0, None) => orders::WINNER_NAME,
                        (_, Some(_)) => orders::NAMED_WINS,
                        _ if winner.lost => orders::LOSES,
                        _ => orders::WINS,
                    },
                    winner.place < STAGE_END,
                );
            }
            if winner.steps > 0 {
                winner.timer -= 1;
                if winner.timer == 0 {
                    winner.blink = !winner.blink;
                    winner.timer = if winner.blink { 1 } else { 4 };
                }
            }
            winner.steps = winner.steps.saturating_add(1);
        }
        if let Some(steps) = &mut self.no_bonus {
            *steps = steps.saturating_add(1);
        }
        self.count(program, fight)
    }

    /// Moves the points of the time and the health to the score, a hundred of each one per step.
    fn count(&mut self, program: &Program, fight: &mut Fight) -> Result<(), DataError> {
        let Some(Outcome::Winner(winner)) = fight.outcome() else { return Ok(()) };
        let (time, clock) = (fight.time_left(), fight.clock.wrapping_sub(1));
        let fighter = &mut fight.fighters[usize::from(winner)];
        for tally in &mut self.tallies {
            tally.steps = tally.steps.saturating_add(1);
            if tally.steps == 1 {
                tally.left = match tally.kind {
                    0 => time.into(),
                    1 if fighter.health >= Fighter::HEALTH => {
                        fight.sounds.insert(orders::PERFECT, tally.place < STAGE_END);
                        PERFECT
                    }
                    1 => fighter.health.max(0) as u16,
                    _ => 0,
                };
                tally.shown = tally.left;
            } else if tally.kind == 2 {
                // They wait for the sum to be seen.
                self.counting = true;
                tally.shown = self.total;
                // The noise does not keep up with them.
                if clock.is_multiple_of(4) && self.heard != self.total {
                    self.heard = self.total;
                    fight.sounds.insert(orders::POINTS, tally.place < STAGE_END);
                }
            } else if self.counting && tally.left > 0 {
                tally.left -= 1;
                self.total += 1;
                score::add(&mut fighter.score, score::points(program, TALLY_POINTS)?);
            } else if self.counting {
                tally.busy = false;
            }
        }
        Ok(())
    }

    /// The players still wait for the round to start.
    pub fn is_waiting(&self) -> bool {
        self.banner.is_some()
    }

    /// Fills the bar of a player who has more health than it shows.
    pub(crate) fn heal(&mut self, side: usize, health: i16) {
        self.health[side] = self.health[side].max(health);
    }

    /// The winner has got all the points: the next round can start.
    pub fn has_ended(&self) -> bool {
        self.bonus.as_ref().map_or(self.ending == Ending::Done, Bonus::has_ended)
    }

    /// The points are being counted. The original does not wait for the screen while somebody
    /// holds a button.
    pub fn can_hurry(&self) -> bool {
        if let Some(bonus) = &self.bonus {
            return bonus.can_hurry();
        }
        matches!(
            self.ending,
            Ending::Before { .. } | Ending::Tally(_) | Ending::Counting | Ending::After(_)
        )
    }

    /// The points are going to the score. The original can take some steps to add them.
    pub fn is_counting(&self) -> bool {
        self.bonus.as_ref().map_or(self.ending == Ending::Counting, Bonus::is_counting)
    }

    /// What has changed in this round.
    pub fn record(&self) -> Record {
        self.record
    }

    pub(crate) fn board_mut(&mut self) -> &mut Board {
        &mut self.board
    }

    /// The objects with a fixed place. Those with a code of zero are not seen.
    pub fn board(&self) -> &[Object] {
        &self.board.places
    }

    /// `ROUND` and `FIGHT`, and the sign unless it goes [behind](Self::sign). They go behind the board.
    pub fn messages(&self, program: &Program) -> Result<Vec<Drawn>, DataError> {
        let mut messages = Vec::new();
        let screen = |position| Placement::screen(position, (0, 0));
        // Not in the step in which they come.
        let praises = self.praises.iter().flatten();
        messages.extend(praises.filter(|praise| praise.has_moved()).map(Praise::draw));
        if !program.is_super() {
            messages.extend(self.sign(program)?);
        }
        if let Some(Banner { pose: Some(pose), spread, .. }) = &self.banner {
            let sprite = Sprite::read(program, pose.sprite)?;
            messages.push(sprite.draw_spread(&screen(BANNER_AT), *spread));
        }
        // It is not drawn in its first step.
        if let Some(steps @ 2..) = self.no_bonus {
            let number = (steps > NO_BONUS_TIME + 1).into();
            let pose = Pose::read(program, entry(program, program.at(NO_BONUS), number)?)?;
            let sprite = Sprite::read(program, pose.sprite)?;
            messages.push(sprite.draw(&pose, &screen(NO_BONUS_AT)));
        }
        Ok(messages)
    }

    /// The sign between the bars. In *Super Street Fighter II* it goes behind what the stage has in front.
    pub fn sign(&self, program: &Program) -> Result<Option<Drawn>, DataError> {
        let Some(sign) = &self.sign else { return Ok(None) };
        // There it is one pixel lower, with the clock.
        let at = (SIGN_AT.0, SIGN_AT.1 - i16::from(program.is_super()));
        let sprite = Sprite::read(program, sign.pose.sprite)?;
        Ok(Some(sprite.draw(&sign.pose, &Placement::screen(at, (0, 0)))))
    }

    /// The name of the winner, with its place among the [effects](Fight::effects).
    pub fn winner(&self, program: &Program) -> Result<Option<(u8, Drawn)>, DataError> {
        let Some(winner) = self.winner.as_ref().filter(|winner| winner.steps > 1) else {
            return Ok(None);
        };
        let palette = winner.blink.then_some(if winner.other_colors { LOSE_BLINK } else { BLINK });
        let placement = Placement { palette, ..Placement::screen(WINNER_AT, (0, 0)) };
        let sprite = Sprite::read(program, winner.pose.sprite)?;
        Ok(Some((winner.place, sprite.draw(&winner.pose, &placement))))
    }

    /// The points of the winner, with the same kind of places. The last ones go in front.
    pub fn tallies(&self, program: &Program) -> Result<Vec<(u8, Drawn)>, DataError> {
        let mut tallies = Vec::new();
        if let Some(bonus) = &self.bonus {
            tallies.extend(bonus.prize(program)?);
        }
        let (x, heights) = if program.is_super() {
            (SUPER_TALLY_X, SUPER_TALLIES_Y)
        } else {
            (TALLY_X, TALLIES_Y)
        };
        for tally in self.tallies.iter().rev().filter(|tally| tally.steps > 1) {
            let shown = tally.shown;
            let mut codes = vec![LARGE_DIGITS; if shown == 0 { 1 } else { 2 }];
            let mut left = shown;
            while left > 0 {
                codes.insert(0, LARGE_DIGITS + left % 10);
                left /= 10;
            }
            codes.splice(0..0, vec![0; 5 - codes.len()]);
            let sprite = Sprite::from_codes(program, TEXT, TALLY_LAYOUT, &codes)?;
            let placement = Placement::screen((x, heights[tally.kind]), (0, 0));
            tallies.push((tally.place, sprite.draw(&Pose::default(), &placement)));
        }
        Ok(tallies)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        fight::{KEN, RYU, Skill},
        rng::Rng,
    };

    const SPRITE: u32 = 0xA_0000;
    const LAYOUTS: u32 = 0xA_1000;

    /// Every text is short, and every pose is the same sprite of one tile.
    fn program() -> Program {
        let mut data = vec![0; 0x10_0000];
        let mut put = |at: u32, words: &[u16]| {
            for (i, word) in words.iter().enumerate() {
                data[at as usize + 2 * i..][..2].copy_from_slice(&word.to_be_bytes());
            }
        };
        // A hundred points for each unit.
        put(0x6010, &[0x24]);
        put(0x600E + 0x20, &[0, 0x0100]);
        put(RECORDS.0, &[5, 0, 0x4142, 0x4300]);
        put(SMALL_TEXTS.0 + 2 * BATTLE, &[0x100]);
        // At line 4 and column 2, with palette 13: "A B" and, in the next line, "C".
        put(SMALL_TEXTS.0 + 0x100, &[64 * 8, 0x0204, 0x0D41, 0x2042, 0x2F02, 0x050D, 0x4300]);
        put(MEDIUM_TEXTS.0, &[0x100, 0, 0x100]);
        put(MEDIUM_TEXTS.0 + 0x100, &[26 * 8, 0x10, 0xF0, 0x0D31, 0x5000]);
        for text in [DRAW, DOUBLE_KNOCKOUT, TIME_OVER, 14, 15, 16] {
            put(LARGE_TEXTS.0 + 2 * text, &[0x100]);
        }
        put(LARGE_TEXTS.0 + 0x100, &[64 * 8, 0x60, 0x90, 0xD, 0x8141, 0]);
        put(SECOND_NAME_X.0, &[0x130; 12]);
        put(NAME_TEXTS.0, &[0x40; 12]);
        put(NAME_TEXTS.0 + 0x40, &[0xD, 0x8152, 0]);
        put(PARTLY_FULL.0, &[0x8200, 0x8201, 0x8202, 0x8203, 0x8204, 0x8205, 0x8206, 0x8207]);
        let pose = |at: u32| {
            [1, 0x8000, (SPRITE >> 16) as u16, 0, 0, 0, 0, 0, 0, 0, 0, 0]
                .into_iter()
                .chain([(at >> 16) as u16, at as u16])
                .collect::<Vec<_>>()
        };
        put(SIGN.0, &pose(SIGN.0));
        put(ROUNDS.0, &[0x100; 10]);
        put(ROUNDS.0 + 0x100, &pose(ROUNDS.0 + 0x100));
        put(FIGHT.0, &pose(FIGHT.0));
        put(WINNERS.0, &[0x40; 12]);
        put(WINNERS.0 + 0x40, &pose(WINNERS.0 + 0x40));
        put(SPRITE, &[1, 0xD, 1, 0, 0, 0x10]);
        put(0x7_F622, &[(LAYOUTS >> 16) as u16, LAYOUTS as u16]);
        put(LAYOUTS + 2, &[8]);
        put(LAYOUTS + 2 * u32::from(TALLY_LAYOUT), &[0x100]);
        put(LAYOUTS + 0x100, &[0, 0, 16, 0, 32, 0, 48, 0, 64, 0]);
        Program::new(data)
    }

    fn start(program: &Program) -> (Fight, Hud) {
        let fight = Fight::new([RYU, KEN], crate::stage::BLANKA, Rng::POWER_ON);
        let hud = Hud::new(program, Record::new(program).unwrap(), &fight).unwrap();
        (fight, hud)
    }

    fn codes(objects: &[Object]) -> Vec<u16> {
        objects.iter().map(|object| object.code).collect()
    }

    #[test]
    fn a_round_starts_with_its_number() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        // The scores, the best one with its name, and who the players are.
        assert_eq!(codes(&hud.board()[0..1]), [SCORE_DIGITS + 1]);
        assert_eq!(codes(&hud.board()[14..16]), [LARGE_DIGITS + 9; 2]);
        assert_eq!(codes(&hud.board()[16..19]), [0x80C1, 0x80C2, 0x80C3]);
        assert_eq!(codes(&hud.board()[19..24]), [0x80B5, 0x80B0, 0x80B0, 0x80B0, 0x80B0]);
        assert_eq!(hud.board()[37], Object { x: 0x170, y: 0x30, code: 0x8152, attributes: 0xD });

        let (mut steps, mut widths) = (0, Vec::new());
        while hud.is_waiting() {
            hud.step(&program, &mut fight).unwrap();
            steps += 1;
            if steps == 1 {
                let object = |x: u16, y, code| Object { x: x + 0x40, y, code, attributes: 0xD };
                // The name of the text in two lines, and the number of the fight after them.
                assert_eq!(hud.board()[64], object(0x10, 8, 0x8041));
                assert_eq!(hud.board()[65], object(0x20, 8, 0x8042));
                assert_eq!(hud.board()[66], object(0x10, 10, 0x8043));
                assert_eq!(codes(&hud.board()[70..]), [SMALL_FONT, SMALL_FONT + 1]);
            }
            // The first one is the sign.
            widths.push(hud.messages(&program).unwrap().get(1).map(|sprite| sprite.objects[0].x));
        }
        assert_eq!(steps, 1 + 1 + 9 + 70 + 16 + 9 + 50 + 2);
        assert_eq!(fight.take_sounds(), [orders::ROUND, orders::FIRST_ROUND, orders::FIGHT]);
        // It opens from its center.
        let start = 0xC0 + 0x40;
        assert_eq!(widths[..4], [None, Some(start - 8), Some(start - 7), Some(start - 6)]);
        assert_eq!((widths[40], widths[steps - 1]), (Some(start), None));
        assert!(codes(&hud.board()[64..]).iter().all(|code| *code == 0));
    }

    #[test]
    fn the_bars_go_down_one_by_one() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        fight.fighters[0].health = 100;
        for _ in 0..10 {
            hud.frame(&program, &mut fight).unwrap();
        }
        // 134 = 8 pieces and 6 pixels, from the center to the left.
        let last = Object { x: 0x60, y: down(BARS_Y), code: 0x8206, attributes: BAR | FLIPPED };
        assert_eq!((hud.board()[52].code, hud.board()[53]), (FULL, last));
        assert_eq!(codes(&hud.board()[55..64]), [FULL; 9]);
        for _ in 0..100 {
            hud.frame(&program, &mut fight).unwrap();
        }
        assert_eq!(codes(&hud.board()[50..54]), [FULL, 0x8204, EMPTY, EMPTY]);
    }

    #[test]
    fn the_clock_blinks_near_the_end() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        let mut last = Vec::new();
        while !fight.is_time_over() {
            fight.starts_step(&program);
            hud.frame(&program, &mut fight).unwrap();
            let blinks = hud.board()[14].attributes == BLINK;
            assert!(!blinks || fight.time_left() < Blink::TIME);
            if fight.time_left() == 10 {
                last.push(blinks);
            }
        }
        let changes =
            last.windows(7).filter(|it| **it == [false, true, true, false, false, false, false]);
        assert!(changes.count() > 2);
        assert_eq!(hud.board()[14].attributes, TEXT);
    }

    #[test]
    fn the_clock_stops_blinking_with_a_knockout() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        while hud.board()[14].attributes != BLINK {
            fight.starts_step(&program);
            hud.frame(&program, &mut fight).unwrap();
        }
        fight.end_now(Outcome::Winner(0));
        hud.frame(&program, &mut fight).unwrap();
        assert_eq!(hud.board()[14].attributes, TEXT);
    }

    #[test]
    fn hits_after_the_time_do_not_change_the_bars() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        while !fight.is_time_over() {
            fight.starts_step(&program);
            hud.frame(&program, &mut fight).unwrap();
        }
        fight.fighters[1].health = 100;
        (0..50).for_each(|_| hud.frame(&program, &mut fight).unwrap());
        assert_eq!(codes(&hud.board()[55..64]), [FULL; 9]);
    }

    #[test]
    fn the_winner_gets_the_time_and_the_health() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        fight.wins = [1, 0];
        fight.end_now(Outcome::Winner(0));
        let (mut frames, mut announced, mut hurry) = (0, 0, 0);
        while !hud.has_ended() {
            hud.frame(&program, &mut fight).unwrap();
            hud.step(&program, &mut fight).unwrap();
            frames += 1;
            announced += u32::from(hud.winner(&program).unwrap().is_some());
            hurry += u32::from(hud.can_hurry());
        }
        let sounds = fight.take_sounds();
        let count = |order| sounds.iter().filter(|other| **other == order).count();
        assert_eq!([orders::WINNER_NAME, orders::WINS, orders::FADE].map(count), [1, 1, 60]);
        // The clock of the fight does not go on here.
        assert_eq!(count(orders::POINTS), 0);
        assert_eq!(hud.board()[33].code, MARK);
        assert_eq!((announced, fight.fighters[0].score), (59, 1 + 100 * (99 + 300)));
        assert_eq!(hud.record().best, 50_000);
        assert_eq!((hurry, frames), (4 + 1 + 30 + 1 + 50 + 1 + 302 + 120, 63 + 509));
        // They go in the order of their places: the sum is the last one.
        let tallies = hud.tallies(&program).unwrap();
        assert_eq!(tallies.iter().map(|(place, _)| *place).collect::<Vec<_>>(), [39, 38, 37]);
        let zero = LARGE_DIGITS;
        assert_eq!(codes(&tallies[0].1.objects), [zero + 9, zero + 9, zero, zero]);
        assert_eq!(codes(&tallies[2].1.objects), [zero + 3, zero + 9, zero + 9, zero, zero]);
    }

    #[test]
    fn nothing_is_counted_when_the_computer_wins() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        fight.fighters[1].give_to_computer(Skill { difficulty: 5, set: 0 });
        hud.banner = None;
        fight.wins = [0, 1];
        fight.end_now(Outcome::Winner(1));
        let mut frames = 0;
        while !hud.has_ended() {
            hud.frame(&program, &mut fight).unwrap();
            hud.step(&program, &mut fight).unwrap();
            frames += 1;
            assert_eq!(hud.tallies(&program).unwrap().len(), 0);
        }
        let sounds = fight.take_sounds();
        let count = |order| sounds.iter().filter(|other| **other == order).count();
        assert_eq!([orders::WINNER_NAME, orders::WINS, orders::LOSES].map(count), [1, 0, 1]);
        assert_eq!(frames, 63 + 181);
    }

    #[test]
    fn the_last_places_can_go_in_front() {
        let codes = |mut board: Board| {
            board.put(0, (0, 0), 1, 0);
            board.put(2, (0, 0), 3, 0);
            board.objects().map(|object| object.code).collect::<Vec<_>>()
        };
        assert_eq!(codes(Board::new(4)), [1, 3]);
        assert_eq!(codes(Board::backwards(4)), [3, 1]);
    }

    #[test]
    fn nothing_is_counted_after_a_draw() {
        let program = program();
        let (mut fight, mut hud) = start(&program);
        hud.banner = None;
        fight.end_now(Outcome::Draw);
        let mut frames = 0;
        while !hud.has_ended() {
            hud.frame(&program, &mut fight).unwrap();
            hud.step(&program, &mut fight).unwrap();
            frames += 1;
            assert_eq!(hud.board()[64].code != 0, (3..183).contains(&frames), "{frames}");
        }
        assert_eq!(fight.fighters[0].score, Fighter::FIRST_SCORE);
        let next = hud.record().next_round();
        assert_eq!((next.round, next.battle), (1, 1));
        assert_eq!((next.next_fight().round, next.next_fight().battle), (0, 2));
        assert_eq!(next.next_fight().next_game(), Record { round: 0, ..next });
    }
}
