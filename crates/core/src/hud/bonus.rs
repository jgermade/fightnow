//! What is different in the bonus stages: there are no health bars, what is broken scores in a counter of
//! its own, and at the end the counter goes to the score.

use super::{Board, LARGE_DIGITS, TIME_OVER};
use crate::{
    DataError,
    animation::Pose,
    fight::{Fight, effects::STAGE_END, score},
    rom::{Program, Table},
    sound::orders,
    sprite::{Drawn, Placement, Sprite},
    stage,
};

/// The counter of the first player.
const COUNTER: usize = 44;
const COUNTERS_AT: [(u16, u16); 2] = [(0x30, 0xE0), (0x100, 0xE0)];
/// The text for who breaks everything.
const PERFECT: u32 = 0x1D;

/// The points for who breaks everything (`0x20E48`): how they look, what they are as an entry of the table
/// of points, where they appear, where they go, and the velocities in each direction.
const PRIZE: Table = Table(0x2_116C);
const PRIZE_POINTS: u32 = 0x16;
const PRIZE_AT: (i16, i16) = (0xC0, 0x90);
const PRIZES_TO: [(i16, i16); 2] = [(0x4A, 0xE0), (0x138, 0xE0)];
/// They end at this height.
const PRIZE_END: i16 = 0xD0;
pub(crate) const VELOCITIES: Table = Table(0xC_FE74);
/// Steps until they move.
const PRIZE_WAIT: u8 = 0x29;

/// Steps between the seconds that score, and the points of each one.
const SECOND: u8 = 10;
const SECOND_POINTS: u32 = 8;
/// What is heard in *Super Street Fighter II* while the points are counted.
const SUPER_NOISE: u16 = orders::OWN | orders::AT_CENTER | 0x45;
/// What goes from the counter to the score, twice in each step.
const PART: u32 = 100;

/// What happens after the player celebrates (`0x8ACE`). Its times are frames.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// The player still plays, or has just celebrated.
    None,
    Start,
    TimeOver(u8),
    Perfect,
    PerfectSeen(u8),
    Prize,
    PrizeSeen(u8),
    Before,
    /// Creates what counts the seconds left.
    Count,
    Seconds,
    Points,
    After(u8),
    Done,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Task {
    Prize { steps: u8 },
    Seconds { steps: u8 },
    Points,
    Done,
}

/// The prize, or what counts. They take a place among the effects.
#[derive(Clone)]
struct Counting {
    /// It is the prize, which is still seen in its last step.
    is_prize: bool,
    /// See [`Fight::effects`].
    place: u8,
    task: Task,
    /// Steps since it appeared. It is not drawn in the first one.
    age: u8,
    /// Where the prize is.
    at: (i16, i16),
}

#[derive(Clone)]
pub(super) struct Bonus {
    ending: Ending,
    counting: Option<Counting>,
    /// It is known that everything was broken.
    perfect: bool,
}

/// Which way to go, in 256ths of a turn from upwards to the right (`0x2854`).
pub(crate) fn direction(from: (i16, i16), to: (i16, i16)) -> u8 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let (x, y) = (u32::from(dx.unsigned_abs()), u32::from(dy.unsigned_abs()));
    if x == 0 && y == 0 {
        return 0;
    }
    let part = |small: u32, large: u32| ((small << 5) / large) as u8 & 0x1F;
    match (x > y, dx < 0, dy < 0) {
        _ if x == y => match (dx < 0, dy < 0) {
            (false, false) => 0x20,
            (false, true) => 0x60,
            (true, true) => 0xA0,
            (true, false) => 0xE0,
        },
        (false, false, false) => part(x, y),
        (false, false, true) => 0x80 - part(x, y),
        (false, true, false) => 0_u8.wrapping_sub(part(x, y)),
        (false, true, true) => 0x80 + part(x, y),
        (true, false, false) => 0x40 - part(y, x),
        (true, false, true) => 0x40 + part(y, x),
        (true, true, false) => 0xC0 + part(y, x),
        (true, true, true) => 0xC0 - part(y, x),
    }
}

impl Bonus {
    pub fn new() -> Self {
        Self { ending: Ending::None, counting: None, perfect: false }
    }

    pub fn has_ended(&self) -> bool {
        self.ending == Ending::Done
    }

    /// See [`Hud::is_counting`](super::Hud::is_counting).
    pub fn is_counting(&self) -> bool {
        matches!(self.ending, Ending::Points | Ending::After(_))
    }

    /// See [`Hud::can_hurry`](super::Hud::can_hurry).
    pub fn can_hurry(&self) -> bool {
        matches!(self.ending, Ending::Count | Ending::Seconds) || self.is_counting()
    }

    /// Draws the counter, and the text for who breaks everything.
    pub fn update(
        &mut self,
        program: &Program,
        board: &mut Board,
        fight: &Fight,
    ) -> Result<(), DataError> {
        // Once it goes to the score it does not change.
        if !self.has_counted() {
            let player = fight.lone_player();
            let (at, points) = (COUNTERS_AT[player], fight.bonus_points(player));
            board.number(COUNTER, at, points, 5, (LARGE_DIGITS, 16), true);
        }
        if fight.is_perfect() && !self.perfect {
            self.perfect = true;
            board.large_text(program, PERFECT)?;
        }
        Ok(())
    }

    fn has_counted(&self) -> bool {
        matches!(self.ending, Ending::Points | Ending::After(_) | Ending::Done)
    }

    fn create(&mut self, fight: &mut Fight, task: Task) {
        let place = fight.take_place().unwrap_or_default();
        let is_prize = matches!(task, Task::Prize { .. });
        let at = if is_prize {
            fight.move_text(place, (i32::from(PRIZE_AT.0) << 16, i32::from(PRIZE_AT.1) << 16))
        } else {
            (0, 0)
        };
        self.counting = Some(Counting { is_prize, place, task, age: 0, at });
    }

    /// What was being counted is ready.
    fn is_ready(&mut self, fight: &mut Fight) -> bool {
        let done = self.counting.take_if(|counting| counting.task == Task::Done);
        if let Some(done) = &done {
            fight.leave_place(done.place);
        }
        done.is_some()
    }

    pub fn advance_ending(
        &mut self,
        program: &Program,
        board: &mut Board,
        fight: &mut Fight,
    ) -> Result<(), DataError> {
        let ready = self.is_ready(fight);
        self.ending = match self.ending {
            Ending::None => Ending::Start,
            Ending::Start => {
                fight.sounds.push(orders::FADE);
                if fight.is_time_over() && fight.stage != stage::BARRELS {
                    board.large_text(program, TIME_OVER)?;
                    Ending::TimeOver(180)
                } else if fight.is_perfect() {
                    Ending::Perfect
                } else {
                    Ending::Before
                }
            }
            Ending::TimeOver(1) => {
                board.clear_message();
                Ending::Before
            }
            Ending::TimeOver(frames) => Ending::TimeOver(frames - 1),
            Ending::Perfect => {
                fight.praise(program)?;
                Ending::PerfectSeen(64)
            }
            Ending::PerfectSeen(1) => {
                board.clear_message();
                self.create(fight, Task::Prize { steps: PRIZE_WAIT });
                Ending::Prize
            }
            Ending::PerfectSeen(frames) => Ending::PerfectSeen(frames - 1),
            Ending::Prize if ready => Ending::PrizeSeen(60),
            Ending::PrizeSeen(1) => Ending::Before,
            Ending::PrizeSeen(frames) => Ending::PrizeSeen(frames - 1),
            Ending::Before => Ending::Count,
            Ending::Count => {
                self.create(fight, Task::Seconds { steps: SECOND });
                Ending::Seconds
            }
            Ending::Seconds if ready => {
                self.create(fight, Task::Points);
                Ending::Points
            }
            Ending::Points if ready => Ending::After(60),
            Ending::After(1) => Ending::Done,
            Ending::After(frames) => Ending::After(frames - 1),
            Ending::Prize | Ending::Seconds | Ending::Points | Ending::Done => self.ending,
        };
        Ok(())
    }

    /// Advances one step what counts.
    pub fn step(&mut self, program: &Program, fight: &mut Fight) -> Result<(), DataError> {
        // Here the noise follows the frames, which are ahead of the steps. How much depends on the variant.
        let clock = fight.clock.wrapping_add(if program.is_champion() { 0 } else { 2 });
        let Some(counting) = &mut self.counting else { return Ok(()) };
        counting.age = counting.age.saturating_add(1);
        if counting.age == 1 {
            if fight.stage == stage::BARRELS && matches!(counting.task, Task::Seconds { .. }) {
                counting.task = Task::Done;
            }
            return Ok(());
        }
        let early = counting.place < STAGE_END;
        let player = fight.lone_player();
        counting.task = match counting.task {
            Task::Prize { steps: 0 } => {
                if counting.at.1 >= PRIZE_END {
                    fight.add_bonus_points(player, score::points(program, PRIZE_POINTS)?);
                    Task::Done
                } else {
                    let way = (u32::from(direction(counting.at, PRIZES_TO[player])) + 2) >> 2;
                    let velocity = |axis| {
                        let raw = super::word(program, program.at(VELOCITIES) + 4 * way + axis)?;
                        Ok::<_, DataError>(i32::from(raw as i16) << 8)
                    };
                    counting.at = fight.move_text(counting.place, (velocity(0)?, velocity(2)?));
                    counting.task
                }
            }
            Task::Prize { steps } => Task::Prize { steps: steps - 1 },
            Task::Seconds { steps: 1 } => {
                if fight.take_second() {
                    fight.add_bonus_points(player, score::points(program, SECOND_POINTS)?);
                    fight.sounds.insert(orders::POINTS, early);
                    Task::Seconds { steps: SECOND }
                } else {
                    Task::Done
                }
            }
            Task::Seconds { steps } => Task::Seconds { steps: steps - 1 },
            Task::Points => {
                let mut task = Task::Points;
                for _ in 0..2 {
                    if !fight.score_bonus_points(player, PART) {
                        task = Task::Done;
                        break;
                    }
                }
                if clock.is_multiple_of(4) {
                    let sound = if program.is_super() { SUPER_NOISE } else { orders::POINTS };
                    fight.sounds.insert(sound, early);
                }
                task
            }
            Task::Done => Task::Done,
        };
        Ok(())
    }

    /// The prize that moves to the counter, with its place among the effects.
    pub fn prize(&self, program: &Program) -> Result<Option<(u8, Drawn)>, DataError> {
        let prize = |counting: &&Counting| counting.is_prize && counting.age > 1;
        let Some(counting) = self.counting.as_ref().filter(prize) else { return Ok(None) };
        let pose = Pose::read(program, program.at(PRIZE))?;
        let sprite = Sprite::read(program, pose.sprite)?;
        let placement = Placement::screen(counting.at, (0, 0));
        Ok(Some((counting.place, sprite.draw(&pose, &placement))))
    }
}
