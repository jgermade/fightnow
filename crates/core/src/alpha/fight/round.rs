//! A round: its clock, who wins it, and what happens until it is over (`0x9BBE` and `0xA04E`).

use super::{
    super::{hud::Marks, signs::Cue},
    Players,
};

/// Who has won a round.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Winner {
    /// One of the players, 0 or 1.
    Player(u8),
    /// Both have lost, or have the same when the time is over.
    Nobody,
}

/// How far a round is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    /// It has not started. The clock waits, and nobody has to do anything.
    Opening,
    /// They fight.
    Fight,
    /// It has a winner, but something still hides the stage.
    Decided,
    /// They can still hit each other, for as many steps more.
    Falls(u8),
    /// Nobody can hit any more. It lasts until both of them have done what they do at the end.
    Poses,
    /// The signs say who has won, if somebody has.
    Tells,
    /// There is nothing else to see.
    Over,
}

/// The clock of a round, and its end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Round {
    /// How far it is (`$C` and `$10`).
    pub phase: Phase,
    /// What the clock says (`$109`).
    pub time: u8,
    /// Steps left of this second (`$10A`).
    pub ticks: u8,
    /// Steps in each second.
    pub second: u8,
    /// Who has won it (`$10C`).
    pub winner: Option<Winner>,
    /// It ended because of the clock (`$10D`).
    pub is_time_over: bool,
    /// How many rounds each one has won, this one included (`$126`).
    pub wins: [u8; 2],
    /// How many of them the players had when they started.
    pub(in crate::alpha) given: u8,
    /// How many there have been before it, also those that nobody won (`$102`).
    pub number: u8,
    /// How they won each of them (`$12A`).
    pub marks: [Marks; 2],
    /// How many matches in a row (`$130`).
    pub streaks: [u8; 2],
    /// How many of those that the person has won against the computer have been without losing a round, one after another (`$137`).
    pub clean: u8,
    /// What is seen instead of the stage after some of the last blows.
    pub finish: Option<Finish>,
    /// After the last blow the players only move in some of the steps: how many times they still move, how many steps are
    /// left for the next one, and how many there are between them (`$11C`).
    pub slow: [u8; 3],
    /// They do not move in this step (`$15C`).
    pub is_still: bool,
    /// The only one with who is now, after having beaten so many in a row (`$15D` and `$114`).
    pub survived: Option<u8>,
    /// Who has done what they do at the end (`$10B`).
    pub are_done: [bool; 2],
}

/// What the players have to know of the round.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Ending {
    /// It has a winner, or nobody can win it any more (`$10E`).
    pub(super) is_decided: bool,
    pub(super) is_time_over: bool,
    pub(super) is_draw: bool,
    pub(super) has_won: bool,
    pub(super) is_last: bool,
    pub(super) is_final: bool,
    /// They still move slowly, or something hides the stage.
    pub(super) is_slow: bool,
    pub(super) is_covered: bool,
}

impl Ending {
    /// They cannot do most things any more.
    pub(super) fn is_near(&self) -> bool {
        self.is_decided || self.is_time_over
    }
}

impl Default for Round {
    fn default() -> Self {
        const TIME: u8 = 99;
        /// With the usual speed (`0xA8E2`).
        const SECOND: u8 = 0x3B;
        Self {
            phase: Phase::Fight,
            time: TIME,
            ticks: SECOND,
            second: SECOND,
            winner: None,
            is_time_over: false,
            wins: [0; 2],
            given: 0,
            number: 0,
            marks: [Marks::default(); 2],
            streaks: [0; 2],
            clean: 0,
            finish: None,
            slow: [0; 3],
            is_still: false,
            survived: None,
            are_done: [false; 2],
        }
    }
}

/// A picture that covers the stage after the last blow (`$12B` and `$124`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Finish {
    /// Which one.
    pub kind: u8,
    /// For how many more steps.
    pub left: u8,
}

impl Finish {
    /// One that has just started.
    pub(super) fn new(kind: u8) -> Self {
        const STEPS: u8 = 0x90;
        Self { kind, left: STEPS }
    }

    fn step(self) -> Option<Self> {
        (self.left > 1).then_some(Self { left: self.left.saturating_sub(1), ..self })
    }
}

/// The number of the one that decides, if there has been some draw.
pub(in crate::alpha) const LAST: u8 = 3;

impl Round {
    /// Nobody can hit any more (`$107`).
    pub fn is_safe(&self) -> bool {
        matches!(self.phase, Phase::Poses | Phase::Tells | Phase::Over)
    }

    /// Goes on for a step. The clock waits while the stage is hidden or somebody does a super combo, and the round also waits
    /// for the signs.
    pub(super) fn step(&mut self, players: &mut Players, cue: Cue, is_covered: bool, waits: bool) {
        const FALLS: u8 = 0x97;
        const SLOW: [u8; 3] = [0x3C, 3, 3];
        self.phase = match self.phase {
            Phase::Opening if cue == Cue::Last => Phase::Fight,
            Phase::Opening => Phase::Opening,
            Phase::Fight => {
                self.winner = match players.beaten() {
                    [false, false] => None,
                    [false, true] => Some(Winner::Player(0)),
                    [true, false] => Some(Winner::Player(1)),
                    [true, true] => Some(Winner::Nobody),
                };
                if self.winner.is_none() && !waits {
                    self.run_clock(players);
                }
                if self.winner.is_none() {
                    Phase::Fight
                } else {
                    if !self.is_time_over {
                        self.slow = SLOW;
                    }
                    for player in players.all_mut() {
                        player.stop_freezing();
                    }
                    if let Some(Winner::Player(side)) = self.winner {
                        self.wins[usize::from(side)] += 1;
                        self.count_match(side.into());
                    }
                    Phase::Decided
                }
            }
            Phase::Decided if self.finish.is_some() => {
                self.finish = self.finish.and_then(|finish| finish.step());
                Phase::Decided
            }
            Phase::Decided if is_covered => Phase::Decided,
            Phase::Decided => Phase::Falls(FALLS),
            Phase::Falls(0) => Phase::Poses,
            Phase::Falls(left) => Phase::Falls(left - 1),
            Phase::Poses if self.are_done == [true; 2] && cue == Cue::Told => Phase::Tells,
            Phase::Poses => Phase::Poses,
            Phase::Tells if cue == Cue::Done => Phase::Over,
            Phase::Tells => Phase::Tells,
            Phase::Over => Phase::Over,
        };
        let [times, left, every] = &mut self.slow;
        self.is_still = *times != 0;
        if *times != 0 {
            *left -= 1;
            if *left == 0 {
                *times -= 1;
                *left = *every;
                self.is_still = false;
            }
        }
    }

    /// The first time that a blow leaves somebody without health all goes slowly for a while (`0x25058`). It can only be seen
    /// when there is another one with them, as the end of the round is slower.
    pub(super) fn follow_beaten(&mut self, players: &mut Players) {
        const SLOW: [u8; 3] = [0xF, 8, 2];
        for player in players.all_mut() {
            if player.is_beaten() && !core::mem::replace(&mut player.was_beaten, true) {
                self.slow = SLOW;
            }
        }
    }

    fn run_clock(&mut self, players: &Players) {
        self.ticks = self.ticks.wrapping_sub(1);
        if self.ticks != 0 {
            return;
        }
        self.ticks = self.second;
        if self.time != 0 {
            self.time -= 1;
            return;
        }
        self.is_time_over = true;
        // Who is alone counts as much as the others together.
        let mut health = [0, 1].map(|side| {
            players.all().filter(|one| one.team == side).map(|one| one.health).sum::<i16>()
        });
        health[players.alone()] *= players.count() as i16 - 1;
        let [first, second] = health;
        self.winner = Some(match first.cmp(&second) {
            core::cmp::Ordering::Equal => Winner::Nobody,
            core::cmp::Ordering::Greater => Winner::Player(0),
            core::cmp::Ordering::Less => Winner::Player(1),
        });
    }

    /// The match is over, and it has not needed more than two rounds (`$120`).
    pub(in crate::alpha) fn is_clean(&self) -> bool {
        const SHORTEST: u8 = 1;
        self.is_last() && self.number == SHORTEST && self.survived.is_none()
    }

    /// The winner of a match has one more, and the other one starts again (`0x9D12`).
    fn count_match(&mut self, side: usize) {
        const MOST: u8 = 99;
        if self.is_last() {
            self.streaks[side] = (self.streaks[side] + 1).min(MOST);
            self.streaks[1 - side] = 0;
            self.clean = if self.is_clean() { self.clean.saturating_add(1) } else { 0 };
        }
    }

    /// Who wins starts what they do then, and the bars say how it was (`0x2B08E`).
    pub(super) fn mark(&mut self, side: usize, victory: u8) {
        let place = usize::from(self.wins[side]).checked_sub(1);
        if let Some(mark) = place.and_then(|place| self.marks[side].get_mut(place)) {
            *mark = victory;
        }
    }

    /// Somebody has won the fight (`$105`).
    pub fn is_last(&self) -> bool {
        const TO_WIN: u8 = 2;
        if self.survived.is_some() {
            return self.winner.is_some();
        }
        self.is_final() && self.winner == Some(Winner::Nobody)
            || self.wins.iter().any(|wins| *wins >= TO_WIN)
    }

    /// There are no more after it (`$143`).
    pub(in crate::alpha) fn is_final(&self) -> bool {
        self.number + self.given == LAST
    }

    /// Who is against this one starts with a round, as they lose with only one (`0x969A`).
    pub(super) fn give(&mut self, side: usize) {
        self.given += 1;
        if self.number == 0 {
            self.wins[1 - side] = 1;
        }
    }

    /// Both of them have won all but one, whatever they did before (`0xA9A0`).
    pub(in crate::alpha) fn take_as_final(&mut self) {
        const GIVEN: u8 = 4;
        self.wins = [1; 2];
        for marks in &mut self.marks {
            if marks[0] == 0 {
                marks[0] = GIVEN;
            }
        }
    }

    /// What one of the players has to know.
    pub(super) fn ending(&self, side: u8, is_covered: bool) -> Ending {
        Ending {
            is_decided: !matches!(self.phase, Phase::Opening | Phase::Fight),
            is_time_over: self.is_time_over,
            is_draw: self.winner == Some(Winner::Nobody),
            has_won: self.winner == Some(Winner::Player(side)),
            is_last: self.is_last(),
            is_final: self.is_final(),
            is_slow: self.slow[0] != 0,
            is_covered,
        }
    }
}
