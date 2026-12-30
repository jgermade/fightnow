//! The computer as a player: it follows small scripts of the ROM, which say when to walk, to wait, to hit...
//!
//! There are four lists of scripts for each character: for when nothing happens, to attack, to answer what the other one
//! does, and for when the other one is about to do something very near. Each script is a list of orders, and each order may
//! take some steps. What the original does with the stick and the buttons does not go through here: who plays is not a
//! person, so each order starts at once what it asks for.

mod acts;
mod needs;
mod reach;

use super::{
    Player, Random,
    blows::{Blow, Side},
    hold::From,
    hurt::{End, Hurt},
    player::{Action, Jump, SAFE_FROM_HOLDS, animations},
    script::{Do, Scene},
    shot::{Feared, Shot, Shots},
    view::View,
};
use crate::{
    DataError,
    alpha::character::{Frame, Style, Way, byte, long, word},
    rom::Memory,
};

/// How many levels there are.
pub const LEVELS: u8 = 32;

/// Where the lists of scripts of each character are, one for each [`Mood`].
const SCRIPTS: [u32; 4] = [0xD_F492, 0xD_F512, 0xD_F592, 0xD_F612];

/// Why it follows the script that it follows (`$204`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Mood {
    #[default]
    Waits = 0,
    Attacks = 1,
    /// To what the other one has started.
    Answers = 2,
    /// To something that the other one does near.
    Defends = 3,
}

/// What it waits for before the next order (`$202` and `$203`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Goal {
    /// Some steps.
    #[default]
    Steps,
    /// The same, whatever the other one does.
    StepsOnly,
    /// The next one can already come.
    Nothing,
    /// To be crouched or not.
    Down,
    Up,
    /// The other one to be on the floor, or so low while they fall.
    Landing,
    Low,
    /// Some steps, or a blow that can be stopped with another one.
    Blow,
    /// The projectile of the other one to be so near.
    Shot,
    /// The projectile of this one to end.
    OwnShot,
    /// The other one to be able to be hit.
    Open,
    /// The other one to be so near, or so far, for some steps at the most.
    Near,
    Far,
    /// The other one to be able to be held.
    Holdable,
    /// To have walked: until they are so far, forward or back or to where that is, or for some steps, or both things.
    WalkForward,
    WalkBack,
    WalkTo,
    WalkForwardFor,
    WalkBackFor,
    WalkForwardUntil,
    WalkBackUntil,
    WalkToUntil,
    /// To have finished what they do.
    Act,
    /// The same, or to follow the blow with something else.
    Hit,
    /// The same, for a weak blow that is done again and again.
    HitAgain,
    /// To have finished what they do, or that something else than an action does.
    Special,
    /// To have finished a special move, or with style V active that something else can follow it.
    Move,
}

/// What it has to start in this step.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Start {
    Walk,
    Jump,
    Guard,
}

/// The computer, with the names of what the original remembers from `$200`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Computer {
    /// How well it plays, from 0 to 31 (`$127`).
    pub level: u8,
    /// 0, 2, 4 or 6: the less time or health there is, the higher (`$205`).
    pub(super) hurry: u8,
    /// Which of the three rows of its lists it chooses from: 0, 0x20 or 0x40 (`$213`).
    pub row: u8,
    mood: Mood,
    /// It has a script for its mood (`$200`), and is following an order (`$201`).
    is_chosen: bool,
    is_busy: bool,
    goal: Goal,
    /// Steps left of what it does (`$21A`).
    wait: u16,
    /// Numbers of the order (from `$20A`).
    numbers: [u16; 3],
    /// Where it goes on in the script of each mood (from `$220`).
    scripts: [u32; 4],
    /// The next order (`$230`).
    next: u32,
    /// What it does after the script (`$206`), and after the one that this one has stopped (`$218`).
    after: u16,
    after_before: u16,
    /// How many conditions it is inside of, of each of the two kinds (`$215` and `$255`).
    inside: [u8; 2],
    /// It does not look at what the other one does (`$246`).
    is_blind: u8,
    /// What it defends itself from, as bits (`$240`), and which one of them it was (`$21E`).
    watches: u16,
    danger: u8,
    /// To where it walks or jumps: forward, back or to no side (`$211`).
    way: i8,
    /// When it hits in the air (`$20D`), and whether it jumps from the edges (`$210`).
    when: u8,
    climbs: bool,
    /// It tries to hold the other one in the air (`$2C0`), or to start style V there (`$2C5`).
    holds: bool,
    frees: bool,
    /// The weak blow is done again if it hits (`$212`).
    repeats: bool,
    /// It has stopped falling, so the script ends when it comes to the floor (`$2C1`).
    pub(super) has_recovered: bool,
    /// It has already thought about guarding in this jump (`$217`).
    has_doubted: bool,
    pub(super) start: Option<Start>,
    /// What it is going to do in the middle of some moves.
    pub(super) plan: Plan,
    /// The blow that starts (`$80` to `$82`), and where the stick would be (`$83`).
    pub(super) blow: Asks,
}

/// What the computer does in the middle of a move of *Rolento* (`$1E8` to `$1EB`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// Steps until then.
    pub(super) wait: i16,
    /// Which button it would press, as twice how strong it is.
    pub(super) button: u8,
    pub(super) is_kick: bool,
}

/// What an order says of a blow or of a special move.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Asks {
    pub(super) is_low: bool,
    /// With kicks, or in the other way that a special move has.
    pub(super) is_kick: bool,
    /// 0, 2 or 4.
    pub(super) strength: u8,
    pub(super) stick: u8,
    pub(super) special: u8,
    /// Backward, for the moves that can go both ways.
    pub(super) goes_back: bool,
}

impl Asks {
    fn new([low, kick, strength, stick]: [u8; 4]) -> Self {
        Self { is_low: low != 0, is_kick: kick != 0, strength, stick, ..Self::default() }
    }

    pub(super) fn blow(self) -> Blow {
        Blow { is_low: self.is_low, is_kick: self.is_kick, strength: self.strength / 2 }
    }

    pub(super) fn side(self) -> Side {
        Side { is_back: self.stick & 1 != 0, is_forward: self.stick & 2 != 0, is_ignored: true }
    }
}

/// What it sees.
struct Sight<'a> {
    program: &'a Memory,
    other: &'a Player,
    shots: &'a Shots,
}

impl Sight<'_> {
    /// How far from the box of its projectile, if there is one.
    fn shot(&self) -> Option<&Shot> {
        (self.other.shots != 0).then(|| self.shots.last_of(self.other.side)).flatten()
    }

    fn rows_up(&self) -> i16 {
        self.other.row() - (super::FLOOR >> 16) as i16
    }

    /// Whether the other one is not higher than so many rows. They can be under the floor for a step.
    fn is_below(&self, rows: u16) -> bool {
        rows.wrapping_add((super::FLOOR >> 16) as u16) >= self.other.row() as u16
    }

    /// `$31` of the other one.
    fn is_flying(&self) -> bool {
        self.other.is_in_air && !self.other.harm.is_thrown
    }
}

/// How an order leaves things.
enum Read {
    /// It has to be done.
    Goes,
    /// The next one comes at once.
    Next,
}

const FORWARD: i8 = 1;
/// For all of the walks: how near is enough.
const ENOUGH: u16 = 3;

/// The numbers that the original has for each goal (`$202`), where they are not the same for different things.
const GOALS: [(u16, Goal); 33] = [
    (0, Goal::Steps),
    (2, Goal::Down),
    (4, Goal::Up),
    (6, Goal::Landing),
    (8, Goal::Low),
    (0xA, Goal::Nothing),
    (0xC, Goal::Blow),
    (0xE, Goal::Shot),
    (0x10, Goal::StepsOnly),
    (0x12, Goal::OwnShot),
    (0x14, Goal::Open),
    (0x16, Goal::Near),
    (0x18, Goal::Far),
    (0x1A, Goal::Holdable),
    (0x200, Goal::WalkForward),
    (0x202, Goal::WalkBack),
    (0x204, Goal::WalkTo),
    (0x206, Goal::WalkForwardFor),
    (0x208, Goal::WalkBackFor),
    (0x20A, Goal::WalkForwardUntil),
    (0x20C, Goal::WalkBackUntil),
    (0x20E, Goal::WalkToUntil),
    (0x400, Goal::Act),
    (0x402, Goal::Act),
    (0x404, Goal::Act),
    (0x406, Goal::Act),
    (0x600, Goal::Hit),
    (0x602, Goal::HitAgain),
    (0x800, Goal::Move),
    (0xA00, Goal::Act),
    (0xA02, Goal::Act),
    (0xC00, Goal::Special),
    (0xE00, Goal::Special),
];

impl Computer {
    /// The one that the game had, from what it remembers of a player. It is for comparisons.
    pub fn read(byte: impl Fn(usize) -> u8) -> Self {
        let word = |at: usize| u16::from_be_bytes([byte(at), byte(at + 1)]);
        let long = |at: usize| u32::from(word(at)) << 16 | u32::from(word(at + 2));
        let goal = word(0x202);
        Self {
            level: byte(0x127),
            hurry: byte(0x205),
            row: byte(0x213),
            mood: match byte(0x204) {
                0 => Mood::Waits,
                2 => Mood::Attacks,
                4 => Mood::Answers,
                _ => Mood::Defends,
            },
            is_chosen: byte(0x200) != 0,
            is_busy: byte(0x201) != 0,
            goal: GOALS.iter().find(|one| one.0 == goal).map_or(Goal::Steps, |one| one.1),
            wait: word(0x21A),
            numbers: [0x20A, 0x20C, 0x20E].map(word),
            scripts: [0x220, 0x224, 0x228, 0x22C].map(long),
            next: long(0x230),
            after: word(0x206),
            after_before: word(0x218),
            inside: [byte(0x215), byte(0x255)],
            is_blind: byte(0x246),
            watches: word(0x240),
            danger: byte(0x21E),
            way: byte(0x211) as i8,
            when: byte(0x20D) & 0xFE,
            climbs: byte(0x210) & 1 != 0,
            holds: byte(0x2C0) != 0,
            frees: byte(0x2C5) != 0,
            repeats: byte(0x212) != 0,
            has_recovered: byte(0x2C1) != 0,
            has_doubted: byte(0x217) != 0,
            start: None,
            plan: Plan::default(),
            blow: Asks {
                is_low: byte(0x80) != 0,
                is_kick: byte(0x81) != 0,
                strength: byte(0x82),
                stick: byte(0x83),
                special: byte(0xAA),
                goes_back: false,
            },
        }
    }

    /// What can be compared of two of them, with names.
    pub fn told(&self) -> [(&'static str, u32); 5] {
        [
            ("mood", self.mood as u32),
            ("order", self.goal as u32),
            ("is following it", self.is_busy.into()),
            ("wait", self.wait.into()),
            ("script", if self.is_busy { self.scripts[self.mood as usize] } else { 0 }),
        ]
    }

    /// One that plays this well.
    pub fn new(level: u8) -> Self {
        Self { level: level.min(LEVELS - 1), ..Self::default() }
    }

    fn word(&mut self, program: &Memory) -> Result<u16, DataError> {
        let value = word(program, self.next)?;
        self.next += 2;
        Ok(value)
    }

    fn byte(&mut self, program: &Memory) -> Result<u8, DataError> {
        let value = byte(program, self.next)?;
        self.next += 1;
        Ok(value)
    }

    /// What it wanted to do in the air, once something hits it (`0x2BD1A`).
    pub(super) fn stop_jump(&mut self) {
        self.holds = false;
        self.has_recovered = false;
    }

    /// What is of the jump or the blow that has ended (`0x2BB5A`).
    pub(super) fn reset(&mut self) {
        self.has_recovered = false;
        self.has_doubted = false;
        self.climbs = false;
    }

    /// Something that happens more or less often with each level (`0x30A66`).
    pub(super) fn chance(
        &self,
        program: &Memory,
        random: &mut Random,
        table: u32,
    ) -> Result<bool, DataError> {
        let bit = random.roll() & 0x1F;
        Ok(long(program, table + 4 * u32::from(self.level))? >> bit & 1 != 0)
    }

    /// The first address of the script that comes after a word with what to do after it.
    fn take_script(&mut self, program: &Memory, start: u32) -> Result<(), DataError> {
        self.after = word(program, start)?;
        self.scripts[self.mood as usize] = start + 2;
        self.inside = [0; 2];
        self.is_blind = 0;
        Ok(())
    }

    /// The script for when nothing happens (`0x3271A`).
    fn choose_waiting(&mut self, program: &Memory, who: u8) -> Result<(), DataError> {
        let mood = core::mem::replace(&mut self.mood, Mood::Waits);
        let list = long(program, SCRIPTS[0] + 4 * u32::from(who))?;
        let offset = word(program, list + u32::from(self.hurry))? as i16;
        self.take_script(program, list.wrapping_add_signed(offset.into()))?;
        self.mood = mood;
        Ok(())
    }

    /// One of those of a list, by chance (`0x32756` and `0x327B0`).
    fn choose_from(
        &mut self,
        program: &Memory,
        random: &mut Random,
        who: u8,
        entry: i32,
    ) -> Result<(), DataError> {
        const CHANCES: u32 = 0x60;
        let list = long(program, SCRIPTS[self.mood as usize] + 4 * u32::from(who))?;
        let offset = word(program, list.wrapping_add_signed(entry))? as i16;
        let set = list.wrapping_add_signed(offset.into());
        let index = byte(program, set + u32::from((random.roll() & 0x1F) + self.row))? as i8;
        let place = set.wrapping_add_signed(2 * i32::from(index)) + CHANCES;
        let offset = word(program, place)? as i16;
        self.take_script(program, set.wrapping_add_signed(offset.into()))
    }

    fn choose_attack(
        &mut self,
        program: &Memory,
        random: &mut Random,
        who: u8,
    ) -> Result<(), DataError> {
        self.mood = Mood::Attacks;
        self.choose_from(program, random, who, self.hurry.into())
    }

    /// Those that defend (`0x32812`).
    fn choose_defense(&mut self, program: &Memory, who: u8) -> Result<(), DataError> {
        let list = long(program, SCRIPTS[3] + 4 * u32::from(who))?;
        let offset = word(program, list + 2 * u32::from(self.danger))? as i16;
        self.take_script(program, list.wrapping_add_signed(offset.into()))
    }

    /// The script has ended (`0x321C8`).
    fn end_script(
        &mut self,
        program: &Memory,
        random: &mut Random,
        who: u8,
        how: u8,
    ) -> Result<(), DataError> {
        const ATTACKS_AGAIN: u32 = 0xC_835A;
        match how {
            0 => self.attack_next(program, random, who),
            2 => self.wait_next(program, who),
            4 if self.chance(program, random, ATTACKS_AGAIN)? => self.wait_next(program, who),
            4 => self.attack_next(program, random, who),
            _ => self.leave_script(program, random, who),
        }
    }

    /// What the script says to do after it (`0x32258`).
    fn leave_script(
        &mut self,
        program: &Memory,
        random: &mut Random,
        who: u8,
    ) -> Result<(), DataError> {
        const OFTEN: u32 = 0xC_83DA;
        // It can go on with the same one (`0x32710`).
        let goes_on = match self.after {
            0 => true,
            2 => false,
            _ => self.chance(program, random, OFTEN)?,
        };
        if goes_on {
            return Ok(());
        }
        self.inside = [0; 2];
        self.go_back_to_waiting(program, who)?;
        let [group, how] = word(program, self.next)?.to_be_bytes();
        if u16::from(group) == END {
            self.end_script(program, random, who, how)?;
        }
        Ok(())
    }

    /// `0x321DA`.
    fn attack_next(
        &mut self,
        program: &Memory,
        random: &mut Random,
        who: u8,
    ) -> Result<(), DataError> {
        if self.mood == Mood::Waits {
            self.choose_waiting(program, who)?;
        }
        self.choose_attack(program, random, who)?;
        self.next = self.scripts[Mood::Attacks as usize];
        Ok(())
    }

    /// `0x321FC`.
    fn wait_next(&mut self, program: &Memory, who: u8) -> Result<(), DataError> {
        if self.mood != Mood::Waits {
            return self.go_back_to_waiting(program, who);
        }
        self.choose_waiting(program, who)?;
        self.next = self.scripts[0];
        Ok(())
    }

    /// Goes on with the script that another one had stopped (`0x32220`).
    fn go_back_to_waiting(&mut self, program: &Memory, who: u8) -> Result<(), DataError> {
        self.mood = Mood::Waits;
        self.after = self.after_before;
        // The original has always been waiting before.
        if self.scripts[0] == 0 {
            self.choose_waiting(program, who)?;
        }
        self.next = self.scripts[0];
        // The end that was left to read still counts.
        if word(program, self.next)? >> 8 == END {
            self.choose_waiting(program, who)?;
        }
        Ok(())
    }

    /// The other one that the computer moves makes it do something (`0x6F040`).
    pub(super) fn be_led(&mut self) {
        [self.is_chosen, self.is_busy] = [true; 2];
        self.goal = Goal::Move;
    }

    /// How long it doubts (`0x3284E`).
    fn doubt(&mut self, program: &Memory, random: &mut Random, who: u8) -> Result<(), DataError> {
        const BY_LEVEL: u32 = 0x3_2D9C;
        const BY_CHARACTER: u32 = 0x3_2DDC;
        const BY_CHANCE: u32 = 0x3_2D5C;
        let steps = word(program, BY_LEVEL + 2 * u32::from(self.level))?
            .wrapping_add(word(program, BY_CHARACTER + 2 * u32::from(who))?)
            .wrapping_add(word(program, BY_CHANCE + u32::from(random.roll() & 0x3E))?);
        self.wait = (steps as i16).max(0) as u16;
        Ok(())
    }

    /// One step less. Says whether there are none left (`0x322DE`).
    fn count(&mut self) -> bool {
        self.wait = self.wait.saturating_sub(1);
        self.wait == 0
    }

    /// The blow that a word asks for (`0x328B0`), with its strength for who is going to do it.
    fn ask(&mut self, order: u16) -> u8 {
        const IS_SPECIAL: u16 = 0x800;
        self.numbers[0] = order;
        self.way = (order & 1) as i8;
        self.blow.stick = (order & 0xF) as u8;
        if order & IS_SPECIAL == 0 {
            self.holds = order & 0xF0 != 0;
            self.blow.is_low = order >> 7 & 6 != 0;
            self.blow.is_kick = order >> 9 & 2 != 0;
            self.blow.strength = (order >> 12 & 0xE) as u8;
        } else {
            self.blow.special = (order >> 3 & 0x7E) as u8;
            self.blow.is_kick = order >> 9 & 2 != 0;
            self.blow.strength = (order >> 12 & 0xE) as u8;
        }
        self.blow.strength
    }

    /// Whether it still wants to press again in what it does, which has a number of times (`$83`).
    pub(super) fn asks_again(&mut self) -> bool {
        let left = self.blow.stick.checked_sub(1);
        self.blow.stick = left.unwrap_or(0);
        left.is_some()
    }

    /// Where it jumps, and when it does something in the air.
    fn aim_jump(&mut self) {
        let [way, when] = self.numbers[1].to_be_bytes();
        self.way = way as i8;
        self.when = when & 0xFE;
        self.climbs = when & 1 != 0;
        if self.when == 4 {
            self.wait = self.numbers[2];
        }
    }

    /// Goes over orders until the end of the branch where it is, or its other part (`0x32AEE`, `0x31EB2` and `0x32040`).
    fn skip(&mut self, program: &Memory, until: Until) -> Result<(), DataError> {
        let level = self.inside;
        loop {
            let group = self.byte(program)?;
            if group & 0x80 != 0 {
                // The original stops working here.
                return Err(DataError { address: self.next });
            }
            let which = self.byte(program)?;
            let conditions = match (group, which) {
                (0x0C, 0) | (0x14, 0 | 2) => {
                    let condition = self.word(program)?;
                    2 * u32::from(HAS_NUMBER >> (condition / 2) & 1 != 0)
                }
                _ => 0,
            };
            self.next += conditions + size(group, which);
            let [short, long] = &mut self.inside;
            match (until, group, which) {
                (Until::ShortElse, 0x0C, 0) => *short += 1,
                (Until::ShortElse, 0x0C, 2) if *short == level[0] => return Ok(()),
                (Until::ShortElse, 0x0C, 4) => {
                    *short = short.wrapping_sub(1);
                    if level[0].wrapping_sub(*short) == 1 {
                        return Ok(());
                    }
                }
                (Until::LongElse | Until::LongEnd, 0x14, 0) => *long += 1,
                (Until::LongElse, 0x14, 2) if *long == level[1] => {
                    // It has to be read again.
                    self.next -= conditions + 4;
                    return Ok(());
                }
                (Until::LongElse, 0x14, 4) if *long == level[1] => {
                    self.next -= 2;
                    return Ok(());
                }
                (Until::LongElse | Until::LongEnd, 0x14, 8) => {
                    *long = long.wrapping_sub(1);
                    if level[1].wrapping_sub(*long) == 1 {
                        return Ok(());
                    }
                }
                _ => {}
            }
        }
    }
}

/// Of a word that is the end of a script.
const END: u16 = 0xFF;

/// Where [`Computer::skip`] stops.
#[derive(Clone, Copy)]
enum Until {
    ShortElse,
    LongElse,
    LongEnd,
}

/// The conditions that come with a number, as bits.
const HAS_NUMBER: u64 = 0x34C5_830B;

/// How many bytes each order has after its own ones, without those of the conditions.
fn size(group: u8, which: u8) -> u32 {
    match (group, which) {
        (0, 0x1C | 0x1E) => 4,
        (0, 0 | 8 | 0xC | 0xE | 0x1A) => 2,
        (2, 0..=8) => 2,
        (2, _) => 4,
        (4, _) => 6,
        (6 | 8 | 0xA | 0x16, _) => 2,
        (0x12, 0 | 2) => 4,
        _ => 0,
    }
}

/// Who of the computer has a meter that has to be full, whatever their style is (`$123`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Whole {
    /// The last ones of a story.
    #[default]
    Last,
    /// Those of a secret way in which there are more of them (`0xBC96`).
    More,
    /// Nobody: it is a friend.
    Nobody,
}

impl Whole {
    /// `0xBC76`.
    fn has(self, who: u8) -> bool {
        const LAST_ONES: &[u8] = &[10, 21, 30, 31];
        const MORE: &[u8] = &[10, 11, 21, 28, 30, 31];
        match self {
            Self::Last => LAST_ONES,
            Self::More => MORE,
            Self::Nobody => &[],
        }
        .contains(&who)
    }
}

/// Why the computer can fear somebody.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Threat {
    is_in_air: bool,
    is_sure: bool,
    can_be: bool,
}

impl Player {
    pub(in crate::alpha) fn is_alone(&self) -> bool {
        self.is_alone
    }

    /// The *M. Bison* of the computer is always the last one of the game, who is stronger (`$15D`). But not the one who
    /// goes with somebody (`0x91CA`).
    pub(super) fn is_last_bison(&self) -> bool {
        const BISON: u8 = 10;
        let is_last = self.has_last_bison && self.whole != Whole::Nobody;
        self.is_alone() && is_last && self.character.index == BISON
    }

    /// The computer has some of the last ones with a meter that has to be full, whatever their style is (`$123`).
    pub(in crate::alpha) fn has_whole_meter(&self) -> bool {
        self.is_alone() && self.whole.has(self.character.index)
    }

    /// Whether nobody plays with them, for the lists of what a move does.
    pub(super) fn is_alone_in(&mut self, _: &mut Scene<'_>) -> bool {
        self.is_alone()
    }

    /// Where the stick would be for what the computer does, by where they look: back, forward, down and up (`$83`).
    pub(super) fn asked_stick(&self) -> u8 {
        self.computer.as_ref().map_or(0, |computer| computer.blow.stick)
    }

    /// Something that the computer does more often the better it plays. A person does not do it.
    pub(super) fn dares(&self, scene: &mut Scene<'_>, table: u32) -> Result<bool, DataError> {
        match &self.computer {
            Some(computer) => computer.chance(scene.program, scene.random, table),
            None => Ok(false),
        }
    }

    /// Whether they are in the right half of what is seen.
    pub(super) fn is_past_middle(&self, view: View) -> bool {
        self.column() > view.x.wrapping_add(0xC0)
    }

    pub(super) fn is_past_or_in_middle(&self, view: View) -> bool {
        self.column() >= view.x.wrapping_add(0xC0)
    }

    /// Whom the computer holds goes to where there is more room. Says whether the player has to look to the right, as
    /// not everybody throws to where they look.
    pub(super) fn throws_alone_to_right(&self, one: Do, view: View) -> bool {
        const KEN: u8 = 1;
        const CHUN_LI: u8 = 4;
        const ADON: u8 = 5;
        const GEN: u8 = 17;
        const CAMMY: u8 = 22;
        const CODY: u8 = 27;
        const JUNI: u8 = 30;
        const JULI: u8 = 31;
        let is_past = self.is_past_middle(view);
        match (self.character.index, one) {
            (GEN, Do::Away) => self.looks_right,
            (KEN | CHUN_LI | GEN | CAMMY | JUNI | JULI, Do::Toward)
            | (ADON, Do::TurnUnlessBack) => !is_past,
            (ADON, _) if !self.is_in_air => !is_past,
            (CODY, Do::Toward) if !self.is_in_air => !is_past,
            _ => is_past,
        }
    }

    /// The less time or health there is, the more it hurries (`0x2072E`).
    pub(super) fn see_time(&mut self, time: u8) {
        let step = |value: u16, limits: [u16; 3]| {
            2 * limits.into_iter().filter(|limit| value < *limit).count() as u8
        };
        let health = self.health as u16;
        // The foes of three never do, but a friend does.
        let never = self.is_of_three && self.whole != Whole::Nobody;
        if let Some(computer) = self.computer.as_mut().filter(|_| !never) {
            computer.hurry =
                step(time.into(), [0x50, 0x3C, 0x28]).max(step(health, [0x70, 0x48, 0x20]));
        }
    }

    /// How well the computer plays, or what counts for a person (`$127`).
    pub(in crate::alpha) fn level(&self) -> u32 {
        self.computer.as_ref().map_or(self.level, |one| one.level).into()
    }

    /// How well the computer plays from now on. For a person, how much help they have.
    pub fn set_level(&mut self, level: u8) {
        *self.computer.as_mut().map_or(&mut self.level, |one| &mut one.level) =
            level.min(LEVELS - 1);
    }

    /// From now on it is the computer who plays, or not.
    pub fn play_alone(&mut self, computer: Option<Computer>) {
        self.is_alone = computer.is_some();
        self.computer = computer;
    }

    /// The computer that plays with this one, if it is not a person.
    pub fn computer(&self) -> Option<&Computer> {
        self.computer.as_ref()
    }

    /// The computer does what a person would do with the stick and the buttons (`0x30A80`).
    pub(super) fn think(
        &mut self,
        program: &Memory,
        other: &Self,
        shots: &Shots,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let Some(mut computer) = self.computer.take() else { return Ok(()) };
        let sight = Sight { program, other, shots };
        let done = self.think_with(&mut computer, &sight, random);
        self.computer = Some(computer);
        done
    }

    fn think_with(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        computer.wait = computer.wait.min(0xFF);
        let who = self.character.index;
        /// It can change its mind some times in a step.
        const MOST: u32 = 64;
        for _ in 0..MOST {
            if !computer.is_chosen {
                computer.is_chosen = true;
                match computer.mood {
                    Mood::Waits => computer.choose_waiting(sight.program, who)?,
                    Mood::Attacks => computer.choose_attack(sight.program, random, who)?,
                    Mood::Answers => {
                        let level = sight.other.action_of_frame(sight.program)?[3] as i8;
                        computer.choose_from(sight.program, random, who, 2 * i32::from(level))?;
                    }
                    Mood::Defends => computer.choose_defense(sight.program, who)?,
                }
            }
            if !computer.is_busy {
                computer.is_busy = true;
                computer.next = computer.scripts[computer.mood as usize];
                self.read_orders(computer, sight, random)?;
                computer.scripts[computer.mood as usize] = computer.next;
            }
            if computer.goal.can_change() && self.wants_to_answer(computer, sight, random)? {
                computer.answer(Mood::Answers);
                continue;
            }
            if self.has_done(computer, sight)? {
                computer.is_busy = false;
                computer.goal = Goal::Steps;
            }
            return Ok(());
        }
        Ok(())
    }

    /// `0x30B94`.
    fn read_orders(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        /// Nobody has scripts with so many conditions.
        const MOST: u32 = 1000;
        let program = sight.program;
        // Whatever it was going to start in this same step, before it changed its mind, is forgotten.
        computer.start = None;
        for _ in 0..MOST {
            let [group, which] = word(program, computer.next)?.to_be_bytes();
            if u16::from(group) == END {
                computer.end_script(program, random, self.character.index, which)?;
                continue;
            }
            computer.next += 2;
            match self.read_order(computer, sight, random, group, which)? {
                Read::Goes => return Ok(()),
                Read::Next => {}
            }
        }
        Err(DataError { address: computer.next })
    }

    /// One order. What is after its number comes too (`0x30BC8`).
    fn read_order(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        random: &mut Random,
        group: u8,
        which: u8,
    ) -> Result<Read, DataError> {
        match group {
            0 => self.read_wait(computer, sight, random, which),
            2 => self.read_walk(computer, sight.program, which),
            4 => self.read_jump(computer, sight, which),
            6 => {
                computer.goal = if which == 0 { Goal::Hit } else { Goal::HitAgain };
                // *Gen* has one of his two ways to fight where weak blows do not follow each other.
                let is_x = self.character.style == Style::X;
                computer.repeats = which != 0 && (!is_x || self.character.index == OTHER_GEN);
                let order = computer.word(sight.program)?;
                computer.numbers[0] = order;
                self.last_strength = computer.ask(order);
                self.start_blow(computer);
                Ok(Read::Goes)
            }
            8 => {
                let order = computer.word(sight.program)?;
                computer.numbers[0] = order;
                self.last_strength = computer.ask(order);
                if !self.prepare(sight.program, computer)? {
                    return Ok(Read::Next);
                }
                self.call_reversal();
                self.start_asked(computer.blow, false);
                self.is_attacking = true;
                self.doing.is_bound = true;
                self.has_hit = false;
                computer.goal = Goal::Move;
                Ok(Read::Goes)
            }
            0xA => self.read_super(computer, sight, which),
            0xC => {
                match which {
                    0 => {
                        computer.inside[0] += 1;
                        if !self.meets(computer, sight, random)? {
                            computer.skip(sight.program, Until::ShortElse)?;
                        }
                    }
                    2 => computer.skip(sight.program, Until::ShortElse)?,
                    _ => computer.inside[0] = computer.inside[0].wrapping_sub(1),
                }
                Ok(Read::Next)
            }
            0xE => {
                const OFTEN: u32 = 0xC_965A;
                if which == 0 || computer.chance(sight.program, random, OFTEN)? {
                    computer.after_before = computer.after;
                    computer.scripts[0] = computer.next;
                    computer.choose_attack(sight.program, random, self.character.index)?;
                    computer.next = computer.scripts[Mood::Attacks as usize];
                }
                Ok(Read::Next)
            }
            0x10 => {
                if !self.fears(sight)? {
                    return Ok(Read::Next);
                }
                self.start_waiting_blow(sight);
                computer.start = Some(Start::Guard);
                computer.goal = Goal::Special;
                Ok(Read::Goes)
            }
            0x12 => {
                match which {
                    0 | 2 => {
                        let level = computer.word(sight.program)? as u8;
                        let bits = computer.word(sight.program)?;
                        if level < computer.level {
                            if which == 0 {
                                computer.watches |= bits;
                            } else {
                                computer.watches &= !bits;
                            }
                        }
                    }
                    4 => computer.is_blind = 0,
                    _ => computer.is_blind = computer.is_blind.wrapping_add(1),
                }
                Ok(Read::Next)
            }
            0x14 => {
                match which {
                    0 | 2 => {
                        computer.inside[1] += u8::from(which == 0);
                        if !self.meets(computer, sight, random)? {
                            computer.skip(sight.program, Until::LongElse)?;
                        }
                    }
                    4 => {}
                    6 => computer.skip(sight.program, Until::LongEnd)?,
                    _ => computer.inside[1] = computer.inside[1].wrapping_sub(1),
                }
                Ok(Read::Next)
            }
            0x16 => {
                let order = computer.word(sight.program)?;
                computer.numbers[0] = order;
                let [kick, low] = order.to_be_bytes();
                let from = if low != 0 { From::Low } else { From::Floor };
                [self.is_low, self.has_hit] = [false; 2];
                self.start_hold(Action::Throw { is_kick: kick != 0, from, part: 0 });
                computer.goal = Goal::Special;
                Ok(Read::Goes)
            }
            _ => Err(DataError { address: computer.next }),
        }
    }

    /// Orders to wait (`0x30BEC`).
    fn read_wait(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        random: &mut Random,
        which: u8,
    ) -> Result<Read, DataError> {
        let Sight { program, other, .. } = *sight;
        let goal = match which {
            0 => {
                computer.wait = computer.word(program)?;
                self.stand_still();
                computer.goal = Goal::Steps;
                return Ok(Read::Goes);
            }
            2 if self.is_low => return Ok(Read::Next),
            2 => {
                computer.goal = Goal::Down;
                self.start(program, Action::StartGoDown, animations::GO_DOWN)?;
                return Ok(Read::Goes);
            }
            4 if !self.is_low => return Ok(Read::Next),
            4 => {
                computer.goal = Goal::Up;
                self.start(program, Action::StartGoUp, animations::GO_UP)?;
                return Ok(Read::Goes);
            }
            6 if !sight.is_flying() => return Ok(Read::Next),
            6 => Goal::Landing,
            8 => {
                let rows = computer.word(program)?;
                computer.numbers[0] = rows;
                if !sight.is_flying() || sight.is_below(rows) && other.motion.y < 0 {
                    return Ok(Read::Next);
                }
                Goal::Low
            }
            0xA | 0xC => {
                if which == 0xC {
                    computer.wait = computer.word(program)?;
                    self.stand_still();
                }
                if let Some(blow) = self.stops_blow(sight)? {
                    computer.blow = Asks { special: computer.blow.special, ..Asks::new(blow) };
                    self.start_blow(computer);
                    computer.goal = Goal::Hit;
                    return Ok(Read::Goes);
                }
                if which == 0xA {
                    return Ok(Read::Next);
                }
                computer.goal = Goal::Blow;
                return Ok(Read::Goes);
            }
            0xE => {
                let far = computer.word(program)?;
                computer.numbers[0] = far;
                match sight.shot() {
                    Some(shot) if shot.numbers()[0] == 2 => {
                        if self.far_from(program, shot)? <= far {
                            return Ok(Read::Next);
                        }
                    }
                    _ => return Ok(Read::Next),
                }
                computer.goal = Goal::Shot;
                self.stand_still();
                return Ok(Read::Goes);
            }
            0x10 | 0x16 => {
                let is_calm = computer.mood == Mood::Waits && computer.hurry == 0;
                if self.is_of_three {
                    computer.wait = 0;
                } else {
                    computer.doubt(program, random, self.character.index)?;
                }
                if computer.wait == 0 {
                    return Ok(Read::Next);
                }
                if which == 0x16 || is_calm { Goal::Steps } else { Goal::StepsOnly }
            }
            0x12 if self.has_no_shot(sight) => return Ok(Read::Next),
            0x12 => Goal::OwnShot,
            0x14 if other.is_open(program)? => return Ok(Read::Next),
            0x14 => Goal::Open,
            0x18 => {
                computer.wait = 1;
                Goal::StepsOnly
            }
            0x1A => {
                computer.wait = computer.word(program)?;
                Goal::StepsOnly
            }
            0x1C | 0x1E => {
                let far = computer.word(program)?;
                computer.numbers[0] = far;
                computer.wait = computer.word(program)?;
                let is_far = (far.wrapping_sub(self.distance as u16) as i16) < 0;
                if is_far != (which == 0x1C) {
                    return Ok(Read::Next);
                }
                computer.goal = if which == 0x1C { Goal::Near } else { Goal::Far };
                self.stand_still();
                return Ok(Read::Goes);
            }
            0x20 if other.can_be_held_now(program)? => return Ok(Read::Next),
            0x20 => Goal::Holdable,
            0x22 => {
                let Some(blow) = self.stops_jump(sight)? else { return Ok(Read::Next) };
                computer.blow = Asks { special: computer.blow.special, ..Asks::new(blow) };
                self.start_blow(computer);
                computer.goal = Goal::Hit;
                return Ok(Read::Goes);
            }
            _ => {
                self.has_hit = false;
                Goal::Nothing
            }
        };
        computer.goal = goal;
        if matches!(which, 6 | 8)
            || !matches!(self.action, Action::Start | Action::Stand | Action::Crouch)
        {
            self.stand_still();
        }
        Ok(Read::Goes)
    }

    /// It does not wait for one that has already ended (`0x30D7E`).
    fn has_no_shot(&self, sight: &Sight<'_>) -> bool {
        self.shots == 0 || !sight.shots.is_known(self.side.into())
    }

    fn stand_still(&mut self) {
        self.action = Action::Start;
    }

    /// Orders to walk (`0x30E84`).
    fn read_walk(
        &mut self,
        computer: &mut Computer,
        program: &Memory,
        which: u8,
    ) -> Result<Read, DataError> {
        let number = computer.word(program)?;
        if matches!(which, 6 | 8) {
            computer.wait = number;
        } else {
            computer.numbers[0] = number;
            if which >= 0xA {
                computer.wait = computer.word(program)?;
            }
        }
        let apart = number.wrapping_sub(self.distance as u16);
        let is_near = apart as i16 >= 0;
        let goes_to = i8::from(number >= self.distance as u16);
        let (goal, way, is_there) = match which {
            0 => (Goal::WalkForward, 0, is_near),
            2 => (Goal::WalkBack, 1, !is_near),
            4 => (Goal::WalkTo, goes_to, apart.wrapping_add(ENOUGH) < 2 * ENOUGH),
            6 => (Goal::WalkForwardFor, 0, false),
            8 => (Goal::WalkBackFor, 1, false),
            0xA => (Goal::WalkForwardUntil, 0, is_near),
            0xC => (Goal::WalkBackUntil, 1, !is_near),
            _ => (Goal::WalkToUntil, goes_to, apart.wrapping_add(ENOUGH) < 2 * ENOUGH),
        };
        if is_there {
            return Ok(Read::Next);
        }
        computer.goal = goal;
        computer.way = way;
        computer.start = Some(Start::Walk);
        self.action = Action::Walk;
        Ok(Read::Goes)
    }

    /// Orders to jump (`0x31018`).
    fn read_jump(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        which: u8,
    ) -> Result<Read, DataError> {
        for index in 0..3 {
            computer.numbers[index] = computer.word(sight.program)?;
        }
        let order = computer.numbers[0];
        computer.goal = Goal::Act;
        match which {
            0 => {
                self.last_strength = computer.ask(order);
                computer.aim_jump();
            }
            2 => {
                /// The jump with a move of its own.
                const JUMP: u8 = 6;
                self.last_strength = computer.ask(order);
                computer.blow.special = JUMP;
                if !self.prepare(sight.program, computer)? {
                    return Ok(Read::Next);
                }
                self.start_asked(computer.blow, false);
                self.has_hit = false;
                computer.aim_jump();
                return Ok(Read::Goes);
            }
            4 => {
                computer.frees = self.shadows.is_none()
                    && self.meter >= HALF
                    && self.character.style == Style::V;
                if computer.frees {
                    computer.aim_jump();
                } else {
                    computer.when = 0;
                }
            }
            _ => {
                computer.holds = true;
                let [kick, low] = order.to_be_bytes();
                computer.blow.is_kick = kick != 0;
                computer.blow.is_low = low != 0;
                computer.aim_jump();
            }
        }
        computer.start = Some(Start::Jump);
        self.action = Action::Jump(Jump::Ready);
        Ok(Read::Goes)
    }

    /// Orders with the meter (`0x312CE`).
    fn read_super(
        &mut self,
        computer: &mut Computer,
        sight: &Sight<'_>,
        which: u8,
    ) -> Result<Read, DataError> {
        const LEVEL: u8 = 0x30;
        const WHOLE: u8 = 0x90;
        let order = computer.word(sight.program)?;
        computer.numbers[0] = order;
        if which != 0 {
            if self.character.style != Style::V || self.meter < HALF || self.shadows.is_some() {
                return Ok(Read::Next);
            }
            computer.frees = false;
            computer.when = 0;
            self.free_as(order);
            computer.goal = Goal::Act;
            return Ok(Read::Goes);
        }
        self.last_strength = computer.ask(order);
        match self.character.style {
            Style::V => {
                computer.wait = 1;
                computer.goal = Goal::StepsOnly;
                if !matches!(self.action, Action::Start | Action::Stand | Action::Crouch) {
                    self.stand_still();
                }
                return Ok(Read::Goes);
            }
            Style::A if self.whole.has(self.character.index) => {
                if self.meter != WHOLE {
                    return Ok(Read::Next);
                }
                computer.blow.strength = 4;
            }
            Style::A if self.meter < LEVEL => return Ok(Read::Next),
            Style::X if self.meter != WHOLE => return Ok(Read::Next),
            Style::X => computer.blow.strength = 4,
            Style::A => {}
        }
        if !self.prepare(sight.program, computer)? {
            return Ok(Read::Next);
        }
        self.start_asked(computer.blow, true);
        self.is_attacking = true;
        self.has_hit = false;
        computer.goal = Goal::Act;
        Ok(Read::Goes)
    }

    /// Style V starts, and how far the shadow goes after them (`0x31372`).
    pub(super) fn free_as(&mut self, order: u16) {
        let [far, special] = order.to_be_bytes();
        self.start_asked(Asks { special, ..Asks::default() }, true);
        self.is_attacking = true;
        self.has_hit = false;
        [self.shadow_wait, self.images_wait] = match far {
            0 => [0xF, 5],
            2 => [0x30, 0x10],
            _ => [0x51, 0x1B],
        };
        self.harm.is_out = true;
    }

    /// A blow on the floor, which starts in this step.
    fn start_blow(&mut self, computer: &Computer) {
        self.action = Action::start_attack(computer.blow.blow());
        self.is_attacking = true;
        self.looks_right = self.wants_right;
        self.has_hit = false;
    }

    /// *Gen* changes between his two ways of fighting when the order of the blow says so (`0x56D90` and `0x570BE`). In the air
    /// it can say other things too, and then there may be no blow.
    pub(super) fn choose_hands(&mut self, blow: Blow) -> Option<Blow> {
        const IS_OTHER: u16 = 0x1000;
        const IS_KICK: u16 = 0x800;
        /// What the second one does with the meter while he falls.
        const SUPER: u8 = 0xE;
        const PRICE: u8 = 0x30;
        const HIGH: i16 = (super::FLOOR >> 16) as i16 + 0x18;
        let Some(computer) = &self.computer else { return Some(blow) };
        let is_x = self.character.style == Style::X;
        if !matches!(self.character.index, GEN | OTHER_GEN) || is_x {
            return Some(blow);
        }
        let order = computer.numbers[0];
        self.character.index = if order & IS_OTHER != 0 { OTHER_GEN } else { GEN };
        if !self.is_in_air || order & IS_KICK == 0 {
            return Some(blow);
        }
        let is_second = self.character.index == OTHER_GEN;
        if is_second
            && self.character.style == Style::A
            && self.meter >= PRICE
            && self.row() >= HIGH
        {
            self.start_special_alone(SUPER, true);
            self.looks_right = self.wants_right;
            return None;
        }
        Some(Blow { is_kick: true, ..blow })
    }

    /// A special move that starts in this step.
    fn start_asked(&mut self, asks: Asks, is_super: bool) {
        self.start_special_alone(asks.special, is_super);
        self.last_strength = asks.strength;
        self.looks_right = self.wants_right;
        self.doing.to_right = self.looks_right ^ asks.goes_back;
        self.doing.is_other_way = asks.is_kick;
        self.doing.is_kick = asks.is_kick;
        self.is_low = false;
    }

    /// Waits for a blow, crouched if it has to be (`0x289C4`).
    fn start_waiting_blow(&mut self, sight: &Sight<'_>) {
        let is_low = sight.other.has_to_be_guarded_low();
        self.looks_right = self.wants_right;
        self.action = Action::Guard { is_low, is_over: false };
    }

    /// What they do is over (`$6` is zero).
    fn is_idle(&self) -> bool {
        self.numbers()[0] == 0
    }

    fn numbers(&self) -> [u8; 2] {
        self.action.numbers(self.character.index)
    }

    /// Whether the order has been done (`0x32292`).
    fn has_done(&mut self, computer: &mut Computer, sight: &Sight<'_>) -> Result<bool, DataError> {
        let program = sight.program;
        let distance = self.distance as u16;
        let far = computer.numbers[0];
        let is_idle = self.is_idle() && computer.start.is_none();
        let apart = far.wrapping_sub(distance);
        Ok(match computer.goal {
            Goal::Steps | Goal::StepsOnly => computer.count(),
            Goal::Nothing => true,
            Goal::Down => is_idle || self.is_low,
            Goal::Up => is_idle || !self.is_low,
            Goal::Landing => !sight.is_flying(),
            Goal::Low => !sight.is_flying() || sight.is_below(far) && sight.other.motion.y < 0,
            Goal::Blow => {
                if computer.count() {
                    return Ok(true);
                }
                if let Some(blow) = self.stops_blow(sight)? {
                    computer.blow = Asks { special: computer.blow.special, ..Asks::new(blow) };
                    self.start_blow(computer);
                    computer.goal = Goal::Hit;
                }
                false
            }
            Goal::Shot => match sight.shot() {
                Some(shot) if shot.numbers()[0] != 0 => self.far_from(program, shot)? <= far,
                _ => true,
            },
            Goal::OwnShot => self.has_no_shot(sight),
            Goal::Open => sight.other.is_open(program)?,
            Goal::Near => computer.count() || far >= distance,
            Goal::Far => computer.count() || far < distance,
            Goal::Holdable => sight.other.can_be_held_now(program)?,
            Goal::WalkForward => is_idle || far >= distance,
            Goal::WalkBack => is_idle || far < distance || self.edge.is_some(),
            Goal::WalkTo | Goal::WalkToUntil => {
                if is_idle {
                    return Ok(true);
                }
                if computer.goal == Goal::WalkToUntil {
                    if computer.wait == 0 {
                        return Ok(true);
                    }
                    computer.wait -= 1;
                }
                if self.edge.is_some() || apart.wrapping_add(ENOUGH) < 2 * ENOUGH {
                    return Ok(true);
                }
                computer.way = i8::from(far >= distance);
                false
            }
            Goal::WalkForwardFor
            | Goal::WalkBackFor
            | Goal::WalkForwardUntil
            | Goal::WalkBackUntil => {
                if is_idle || computer.wait == 0 {
                    return Ok(true);
                }
                computer.wait -= 1;
                match computer.goal {
                    Goal::WalkForwardUntil if far >= distance => true,
                    Goal::WalkBackUntil if far < distance => true,
                    Goal::WalkForwardFor | Goal::WalkForwardUntil => false,
                    // Against an edge.
                    _ => self.edge.is_some(),
                }
            }
            Goal::Act | Goal::Special => is_idle,
            Goal::Move => is_idle || self.can_follow(computer, sight)?,
            Goal::Hit => is_idle || self.has_hit && self.can_follow(computer, sight)?,
            Goal::HitAgain => {
                if is_idle {
                    return Ok(true);
                }
                if !self.has_hit {
                    return Ok(false);
                }
                if self.can_follow(computer, sight)? {
                    return Ok(true);
                }
                if self.stops_for[0] != 0 && computer.repeats {
                    computer.repeats = false;
                    return self.can_stop(computer, sight);
                }
                false
            }
        })
    }

    /// Whether another blow can come before this one ends (`0x32CD6`).
    fn can_follow(&self, computer: &Computer, sight: &Sight<'_>) -> Result<bool, DataError> {
        if self.shadows.is_none() || self.doing.is_bound || sight.other.is_beaten() {
            return Ok(false);
        }
        Ok(matches!(byte(sight.program, computer.next)?, 6 | 8))
    }

    /// Whether the order that comes can stop a blow (`0x32D08`).
    fn can_stop(&self, computer: &Computer, sight: &Sight<'_>) -> Result<bool, DataError> {
        if sight.other.is_beaten() {
            return Ok(false);
        }
        Ok(match byte(sight.program, computer.next)? {
            6 => true,
            8 => self.shots == 0,
            // The game compares it the wrong way.
            0xA => match self.character.style {
                Style::V => false,
                Style::A => self.meter <= 0x30,
                Style::X => true,
            },
            _ => false,
        })
    }

    /// How far a projectile is, from its front (`0x31A04`).
    fn far_from(&self, program: &Memory, shot: &Shot) -> Result<u16, DataError> {
        Ok(shot.front(program)?.wrapping_sub(self.column()).unsigned_abs())
    }

    /// It could be hit soon (`0x307D0`).
    pub(super) fn fears_from(
        &self,
        program: &Memory,
        other: &Self,
        feared: Feared,
    ) -> Result<bool, DataError> {
        /// From the middle of the box of a blow, and from who is about to have one.
        const NEAR_BLOW: i16 = 0x60;
        const NEAR: i16 = 0x80;
        /// What a frame says when no blow comes after it.
        const IS_OVER: u8 = 0xC0;
        const FRAME_BYTES: u32 = 0x14;
        if self.shadows.is_some() || self.stun.is_dizzy {
            return Ok(false);
        }
        if feared.are_near(self.column()) {
            return Ok(true);
        }
        // When there are three, what the original looks at is always the second player, if they are there (`0x308E2`).
        let second = match self.second {
            Some(second) => second,
            None if self.is_of_three => self.threat(program)?,
            None => other.threat(program)?,
        };
        if self.is_in_air && !second.is_in_air {
            return Ok(false);
        }
        if second.is_sure {
            return Ok(true);
        }
        if !second.can_be {
            return Ok(false);
        }
        let is_within = |far: i16, column: i16| {
            (column.wrapping_sub(self.column()).wrapping_add(far) as u16) <= 2 * far as u16
        };
        let mut frame = other.animation.frame;
        loop {
            if let Some(area) = other.character.feared(program, &frame)? {
                let [x, _] = other.center(&area);
                return Ok((is_within(NEAR_BLOW, x) || is_within(NEAR, other.column()))
                    && !other.doing.is_chained);
            }
            if frame.flags & IS_OVER != 0 {
                return Ok(is_within(NEAR, other.column()) && !other.doing.is_chained);
            }
            frame = Frame::read(program, frame.address + FRAME_BYTES)?;
        }
    }

    /// How dangerous they are now.
    pub(super) fn threat(&self, program: &Memory) -> Result<Threat, DataError> {
        Ok(Threat {
            is_in_air: self.is_in_air,
            is_sure: self.doing.is_threat,
            can_be: self.is_attacking && self.action_of_frame(program)?[3] & 0x80 == 0,
        })
    }

    fn fears(&self, sight: &Sight<'_>) -> Result<bool, DataError> {
        self.fears_from(sight.program, sight.other, sight.shots.feared(self.team))
    }

    /// What the frame of what they do says.
    pub(super) fn action_of_frame(&self, program: &Memory) -> Result<[u8; 4], DataError> {
        self.character.action(program, &self.animation.frame)
    }

    /// Who guards has to be crouched.
    pub(super) fn has_to_be_guarded_low(&self) -> bool {
        !self.is_in_air && (self.doing.is_low_blow || self.is_low)
    }

    /// The same for who is already guarding (`0x28F30`).
    pub(super) fn is_met_low(&self) -> bool {
        self.doing.is_low_blow || !self.is_in_air && self.is_low
    }

    /// They can be hit: dizzy, or doing something on the floor (`0x32C5C`).
    fn is_open(&self, program: &Memory) -> Result<bool, DataError> {
        Ok(match self.action {
            Action::Hurt(_) => self.harm.end == End::Dizzy,
            _ if self.action.state() == 0 => {
                !self.is_in_air
                    && self.harm.safe == 0
                    && long(program, self.animation.frame.address + 8)? != 0
            }
            _ => false,
        })
    }

    /// The same, and nothing keeps them from being held (`0x32C50`).
    fn can_be_held_now(&self, program: &Memory) -> Result<bool, DataError> {
        Ok(self.harm.safe_from_holds == 0 && self.is_open(program)?)
    }

    /// Whether what the other one starts is worth an answer (`0x32926`).
    fn wants_to_answer(
        &self,
        computer: &Computer,
        sight: &Sight<'_>,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const OFTEN: u32 = 0xC_845A;
        const BYTES: u32 = 0x80;
        let other = sight.other;
        if computer.is_blind != 0
            || other.shots == 0 && !other.is_attacking
            || other.action_of_frame(sight.program)?[3] & 0x80 != 0
            || self.action.state() != 0
            || matches!(self.numbers()[0], 0xA | 0xE | 0x10 | 0x12)
        {
            return Ok(false);
        }
        computer.chance(sight.program, random, OFTEN + BYTES * u32::from(self.character.index))
    }

    /// Before anything else: defends from something that is near (`0x329AA`). Says whether it does.
    pub(super) fn defend(
        &mut self,
        program: &Memory,
        other: &Self,
        shots: &Shots,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let Some(danger) = self.danger(program, other)? else { return Ok(()) };
        if danger == 1 {
            self.get_up_now();
        }
        if let Some(computer) = &mut self.computer {
            computer.danger = danger;
            computer.answer(Mood::Defends);
        }
        if !self.can_think() {
            return Ok(());
        }
        self.think(program, other, shots, random)
    }

    fn danger(&self, program: &Memory, other: &Self) -> Result<Option<u8>, DataError> {
        let Some(computer) = &self.computer else { return Ok(None) };
        if computer.watches == 0 || computer.mood == Mood::Defends {
            return Ok(None);
        }
        let watches = |bit: u8| computer.watches >> bit & 1 != 0;
        let distance = self.distance as u16;
        let is_free =
            self.action.state() == 0 && !matches!(self.numbers()[0], 6 | 0xA | 0xE | 0x10);
        let has_boxes = long(program, other.animation.frame.address + 8)? != 0;
        if watches(0)
            && is_free
            && !other.is_in_air
            && distance < 0x30
            && other.is_attacking
            && other.action.state() == 0
            && has_boxes
        {
            return Ok(Some(0));
        }
        if watches(1) && self.action == Action::Hurt(Hurt::Recover) && distance < 0x40 && has_boxes
        {
            return Ok(Some(1));
        }
        if watches(2)
            && distance < 0x60
            && is_free
            && other.action == Action::Hurt(Hurt::End(other.harm.end, 2))
            && other.harm.end == End::GuardingInAir
            && other.harm.has_fallen
        {
            return Ok(Some(2));
        }
        let is_dizzy = matches!(other.action, Action::Hurt(_)) && other.harm.end == End::Dizzy;
        Ok((watches(3) && is_free && is_dizzy).then_some(3))
    }
}

const HALF: u8 = 0x48;
const GEN: u8 = 17;
const OTHER_GEN: u8 = 19;

impl Goal {
    /// Whether it looks at what the other one does meanwhile.
    fn can_change(self) -> bool {
        !matches!(
            self,
            Self::StepsOnly
                | Self::Nothing
                | Self::Act
                | Self::Hit
                | Self::HitAgain
                | Self::Special
                | Self::Move
        )
    }
}

/// What the computer does in the air, and when it is free again.
impl Computer {
    pub(super) fn way(&self) -> Way {
        match self.way {
            0 => Way::None,
            FORWARD => Way::Forward,
            _ => Way::Back,
        }
    }

    /// When it walks there are only two ways, and it goes back with zero.
    pub(super) fn walks_forward(&self) -> bool {
        self.way == 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_it_wanted_in_the_air_ends_with_the_jump() {
        let jumps = Computer {
            has_recovered: true,
            has_doubted: true,
            climbs: true,
            holds: true,
            ..Computer::new(0)
        };
        // A blow leaves what it had thought about guarding.
        let mut computer = jumps.clone();
        computer.stop_jump();
        assert!(!computer.has_recovered && !computer.holds && computer.has_doubted);
        let mut computer = jumps;
        computer.reset();
        assert!(!computer.has_recovered && !computer.has_doubted && !computer.climbs);
    }
}
