//! The training: a fight that never ends, against somebody who does what is asked, with the numbers of each blow and the
//! boxes over the picture. It is the same in every game. Each one says what the players do, in [`Seen`], and draws what
//! this module gives.

mod crowd;
mod meter;
mod overlay;
mod room;

pub(crate) use overlay::{Kind, Mark};
pub(crate) use room::Art;
pub use room::{Room, Scene};

use crate::fight::input::{DIRECTIONS, DOWN, LEFT, RIGHT, UP};
use alloc::{format, string::String, vec::Vec};
use meter::Meter;

/// The health of anybody in every game.
const FULL: i16 = 0x90;
/// The health does not go under this one while a combo goes on, so nobody loses.
const LOWEST: i16 = FULL / 2;
/// How long what is recorded can be, in pictures.
const LONGEST: usize = 600;
/// For how many steps the partner goes on guarding after a blow, when that is what it does.
const KEEPS_GUARD: u8 = 60;

/// What the partner does when there is nothing else to do.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Stance {
    /// Stands still.
    #[default]
    Stand,
    /// Crouches.
    Crouch,
    /// Jumps again and again.
    Jump,
    /// What the second player does, or the computer.
    Free,
}

impl Stance {
    /// All of them.
    pub const ALL: [Self; 4] = [Self::Stand, Self::Crouch, Self::Jump, Self::Free];
}

/// When the partner guards. It knows whether it has to do it crouched.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Guarding {
    /// Never.
    #[default]
    Never,
    /// Only after the first blow, so what is not a combo is seen.
    AfterHit,
    /// Always.
    Always,
}

impl Guarding {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Never, Self::AfterHit, Self::Always];
}

/// What can be chosen. It can change at any time.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// What the partner does.
    pub stance: Stance,
    /// When it guards. It does not count with [`Stance::Free`].
    pub guarding: Guarding,
    /// Instead of the stage.
    pub room: Option<Room>,
    /// The boxes are seen.
    pub shows_boxes: bool,
    /// The numbers of the last blow are seen.
    pub shows_data: bool,
}

/// What can be asked for while the training goes on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The first player moves the partner, and what they do is kept. Asked again, it ends.
    Record,
    /// The partner does what was recorded, again and again. Asked again, it ends.
    Play,
    /// Both go back to where they started.
    Reset,
}

impl Order {
    /// All of them.
    pub const ALL: [Self; 3] = [Self::Record, Self::Play, Self::Reset];
}

/// How a blow has to be guarded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Need {
    Standing,
    Crouching,
    Any,
}

/// What a player does after a step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Seen {
    pub opponent_at_right: bool,
    /// They cannot do anything because of a blow, or because somebody holds them.
    pub is_hurt: bool,
    /// The same, after having guarded it.
    pub is_guarding: bool,
    pub is_in_air: bool,
    /// From the start of a blow until they can do something else.
    pub is_attacking: bool,
    /// They can hit now, by themselves or with something that they have thrown.
    pub has_blow: bool,
    pub has_shot: bool,
    /// Nobody moves for a moment, because of a blow.
    pub is_stopped: bool,
    pub health: i16,
    /// It is about to hit the other one, who can guard.
    pub threat: Option<Need>,
}

impl Seen {
    /// They can do what they want.
    pub fn is_free(&self) -> bool {
        !(self.is_hurt || self.is_guarding || self.is_attacking)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tape {
    Still,
    Recording,
    Playing(usize),
}

/// A training that goes on.
pub(crate) struct Session {
    options: Options,
    art: Option<Art>,
    tape: Tape,
    /// What the partner is asked in each picture, as if the other one were at the right.
    recorded: Vec<u16>,
    seen: [Seen; 2],
    meter: Meter,
    /// Steps left for which the partner guards.
    guards_for: u8,
    /// Steps since it was started, for what moves in the room.
    time: u32,
}

/// Changes the side of the stick, if the other one is not at the right.
fn towards(inputs: u16, opponent_at_right: bool) -> u16 {
    if opponent_at_right {
        return inputs;
    }
    let side = |from, to| if inputs & from != 0 { to } else { 0 };
    inputs & !(LEFT | RIGHT) | side(LEFT, RIGHT) | side(RIGHT, LEFT)
}

impl Session {
    pub fn new(options: Options) -> Self {
        Self {
            options,
            art: options.room.map(Art::new),
            tape: Tape::Still,
            recorded: Vec::new(),
            seen: [Seen::default(); 2],
            meter: Meter::default(),
            guards_for: 0,
            time: 0,
        }
    }

    pub fn set_options(&mut self, options: Options) {
        if options.room != self.options.room {
            self.art = options.room.map(Art::new);
        }
        self.options = options;
    }

    /// After each step, also when nobody can move yet.
    pub fn tick(&mut self) {
        self.time = self.time.wrapping_add(1);
    }

    pub fn time(&self) -> u32 {
        self.time
    }

    /// What is seen instead of the stage.
    pub fn art(&self) -> Option<&Art> {
        self.art.as_ref()
    }

    /// [`Order::Reset`] is for the game.
    pub fn order(&mut self, order: Order) {
        self.tape = match (order, self.tape) {
            (Order::Record, Tape::Recording) | (Order::Play, Tape::Playing(_)) => Tape::Still,
            (Order::Record, _) => {
                self.recorded.clear();
                Tape::Recording
            }
            (Order::Play, _) if !self.recorded.is_empty() => Tape::Playing(0),
            (Order::Play, _) => Tape::Still,
            // It starts again with both of them in their places.
            (Order::Reset, Tape::Playing(_)) => Tape::Playing(0),
            (Order::Reset, tape) => tape,
        };
    }

    /// Another match, or both of them are again where they started.
    pub fn start_again(&mut self) {
        self.seen = [Seen::default(); 2];
        self.meter = Meter::default();
        self.guards_for = 0;
    }

    /// What each one does in a picture, with what they hold.
    pub fn inputs(&mut self, [first, second]: [u16; 2]) -> [u16; 2] {
        let at_right = self.seen[1].opponent_at_right;
        match self.tape {
            Tape::Recording => {
                // It starts with the first thing that they do.
                if first != 0 || !self.recorded.is_empty() {
                    self.recorded.push(towards(first, at_right));
                }
                if self.recorded.len() >= LONGEST {
                    self.tape = Tape::Still;
                }
                [0, first]
            }
            Tape::Playing(at) => {
                let asked = self.recorded.get(at).copied().unwrap_or_default();
                self.tape = Tape::Playing((at + 1) % self.recorded.len().max(1));
                [first, towards(asked, at_right)]
            }
            Tape::Still if self.options.stance == Stance::Free => [first, second],
            Tape::Still => [first, self.partner()],
        }
    }

    fn partner(&self) -> u16 {
        let [by, own] = &self.seen;
        let stance = match self.options.stance {
            Stance::Crouch => DOWN,
            Stance::Jump if !own.is_in_air => UP,
            _ => 0,
        };
        let guards = match self.options.guarding {
            Guarding::Never => false,
            Guarding::AfterHit => self.guards_for > 0,
            Guarding::Always => true,
        };
        let need = by.threat.or(own.is_guarding.then_some(Need::Any));
        let Some(need) = need.filter(|_| guards) else { return stance };
        let away = towards(LEFT, own.opponent_at_right);
        away | match need {
            Need::Standing => 0,
            Need::Crouching => DOWN,
            Need::Any => stance & DOWN,
        }
    }

    /// Looks at what a step has done. Then each game heals the players as [`health`](Self::health) says.
    pub fn watch(&mut self, seen: [Seen; 2]) {
        self.guards_for = if seen[1].is_hurt || seen[1].is_guarding {
            KEEPS_GUARD
        } else {
            self.guards_for.saturating_sub(1)
        };
        self.meter.watch(&seen);
        self.seen = seen;
        for side in [0, 1] {
            self.seen[side].health = self.health(side);
            self.meter.settle(side, self.seen[side].health);
        }
    }

    /// The health that a player has to have.
    pub fn health(&self, side: usize) -> i16 {
        let seen = &self.seen[side];
        if seen.is_free() { FULL } else { seen.health.max(LOWEST) }
    }

    /// Whether the player can do what they want, as was seen in the last step.
    pub fn is_free(&self, side: usize) -> bool {
        self.seen[side].is_free()
    }

    pub fn shows_boxes(&self) -> bool {
        self.options.shows_boxes
    }

    /// Draws the boxes and the numbers over a picture with these columns, `scale` times larger to each side.
    pub fn draw(&self, marks: &[Mark], picture: &mut [u8], columns: usize, scale: usize) {
        let mut paper = overlay::Paper::new(picture, columns, scale);
        marks.iter().for_each(|mark| paper.mark(mark));
        let mut lines: Vec<String> = Vec::new();
        match self.tape {
            Tape::Recording => lines.push(format!("RECORDING {}", self.recorded.len())),
            Tape::Playing(at) => lines.push(format!("PLAYING {at}")),
            Tape::Still => {}
        }
        if self.options.shows_data {
            lines.extend(self.meter.lines());
        }
        if let Some(longest) = lines.iter().map(String::len).max() {
            paper.shade(lines.len(), longest);
        }
        for (row, line) in lines.iter().enumerate() {
            paper.write(line, row);
        }
    }
}

const _: () = assert!(DIRECTIONS == LEFT | RIGHT | UP | DOWN);

#[cfg(test)]
mod tests {
    use super::*;

    const PUNCH: u16 = 0x10;

    fn session(stance: Stance, guarding: Guarding) -> Session {
        let mut session = Session::new(Options { stance, guarding, ..Options::default() });
        session.watch(sides(None));
        session
    }

    /// The first one at the left, with a threat.
    fn sides(threat: Option<Need>) -> [Seen; 2] {
        let one = Seen { opponent_at_right: true, health: FULL, threat, ..Seen::default() };
        [one, Seen { opponent_at_right: false, threat: None, ..one }]
    }

    #[test]
    fn the_partner_keeps_its_stance() {
        let asked = |stance| session(stance, Guarding::Never).inputs([PUNCH, RIGHT]);
        assert_eq!(asked(Stance::Stand), [PUNCH, 0]);
        assert_eq!(asked(Stance::Crouch), [PUNCH, DOWN]);
        assert_eq!(asked(Stance::Jump), [PUNCH, UP]);
        assert_eq!(asked(Stance::Free), [PUNCH, RIGHT]);
    }

    #[test]
    fn it_guards_as_each_blow_needs() {
        let mut one = session(Stance::Crouch, Guarding::Always);
        assert_eq!(one.inputs([0; 2])[1], DOWN);
        // The first player is at its left.
        for (need, expected) in
            [(Need::Any, RIGHT | DOWN), (Need::Standing, RIGHT), (Need::Crouching, RIGHT | DOWN)]
        {
            one.watch(sides(Some(need)));
            assert_eq!(one.inputs([0; 2])[1], expected);
        }
    }

    #[test]
    fn it_can_guard_only_after_a_blow() {
        let mut one = session(Stance::Stand, Guarding::AfterHit);
        one.watch(sides(Some(Need::Any)));
        assert_eq!(one.inputs([0; 2])[1], 0);
        let mut hurt = sides(Some(Need::Any));
        hurt[1].is_hurt = true;
        one.watch(hurt);
        one.watch(sides(Some(Need::Any)));
        assert_eq!(one.inputs([0; 2])[1], RIGHT);
        for _ in 0..KEEPS_GUARD {
            one.watch(sides(Some(Need::Any)));
        }
        assert_eq!(one.inputs([0; 2])[1], 0);
    }

    #[test]
    fn what_is_recorded_is_done_towards_the_other_side_too() {
        let mut one = session(Stance::Stand, Guarding::Never);
        one.order(Order::Record);
        // Nothing yet.
        assert_eq!(one.inputs([0; 2]), [0; 2]);
        for held in [LEFT, LEFT | PUNCH] {
            assert_eq!(one.inputs([held, 0]), [0, held]);
        }
        one.order(Order::Record);
        one.order(Order::Play);
        for expected in [LEFT, LEFT | PUNCH, LEFT] {
            assert_eq!(one.inputs([DOWN, 0]), [DOWN, expected]);
        }
        let [first, second] = sides(None);
        one.watch([second, first]);
        assert_eq!(one.inputs([0; 2])[1], RIGHT | PUNCH);
        one.order(Order::Play);
        assert_eq!(one.inputs([0; 2])[1], 0);
    }

    #[test]
    fn nothing_is_played_before_it_is_recorded_and_it_has_an_end() {
        let mut one = session(Stance::Crouch, Guarding::Never);
        one.order(Order::Play);
        assert_eq!(one.inputs([0; 2])[1], DOWN);
        one.order(Order::Record);
        for _ in 0..LONGEST {
            assert_eq!(one.inputs([UP, 0]), [0, UP]);
        }
        assert_eq!(one.inputs([UP, 0]), [UP, DOWN]);
    }

    #[test]
    fn nobody_loses() {
        let mut one = session(Stance::Stand, Guarding::Never);
        let mut hurt = sides(None);
        (hurt[1].is_hurt, hurt[1].health) = (true, 100);
        one.watch(hurt);
        assert_eq!([one.health(0), one.health(1)], [FULL, 100]);
        hurt[1].health = -1;
        one.watch(hurt);
        assert_eq!(one.health(1), LOWEST);
        one.watch(sides(None));
        assert_eq!(one.health(1), FULL);
    }
}
