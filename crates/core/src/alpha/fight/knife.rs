//! The knife that lies on the floor when *Cody* fights (`0x931C4`). Only he can take it, and then he hits with it until
//! something hits him or he throws it.

use super::{Action, FLOOR, MIDDLE, Player, Players, View};
use crate::{
    DataError,
    alpha::character::{Motion, byte},
    rom::Memory,
};

pub(super) const CODY: u8 = 27;
/// What he says when he loses it.
const LOSES: u8 = 0x22;

/// What somebody has in their hand (`$1E4`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Hand {
    /// Nothing.
    #[default]
    Empty,
    /// The knife.
    Holds,
    /// They have thrown it, and it has not fallen yet.
    Throws,
}

/// Where the knife is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Lies,
    /// One of the players has it.
    IsHeld(usize),
    Falls,
    /// Who threw it.
    Flies(usize),
}

/// The knife.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Knife {
    state: State,
    /// Place in the stage, with 16 bits of fraction, unless somebody has it.
    pub x: i32,
    /// Upwards, in the same way.
    pub y: i32,
    motion: Motion,
    pub(super) looks_right: bool,
}

impl Knife {
    /// The one that there is at the start, if one of them can use it.
    pub(super) fn new(players: &Players) -> Option<Self> {
        let is_there = players.all().any(|one| one.character.index == CODY);
        is_there.then_some(Self {
            state: State::Lies,
            x: MIDDLE,
            y: FLOOR,
            motion: Motion::default(),
            looks_right: false,
        })
    }

    /// Puts it where it was. It is for comparisons.
    pub fn resume(&mut self, before: Option<Self>, hands: &[Hand]) {
        if let Some(player) = hands.iter().position(|hand| *hand == Hand::Holds) {
            self.state = State::IsHeld(player);
        } else if let Some(before) = before
            && before.state == State::Lies
        {
            *self = before;
        }
    }

    /// It is on the floor.
    pub(super) fn lies(&self) -> bool {
        self.state == State::Lies
    }

    /// Whether it can be seen by itself: nobody has it.
    pub fn is_loose(&self) -> bool {
        matches!(self.state, State::Lies | State::Falls)
    }

    /// Goes on for a step.
    pub(super) fn step(
        &mut self,
        program: &Memory,
        players: &mut Players,
        view: &View,
    ) -> Result<(), DataError> {
        match self.state {
            State::Lies => {
                for index in 0..players.count() {
                    if self.is_taken(program, &mut players[index])? {
                        for one in players.all_mut() {
                            one.is_near_knife = false;
                        }
                        players[index].hand = Hand::Holds;
                        self.state = State::IsHeld(index);
                        break;
                    }
                }
            }
            State::IsHeld(index) => {
                /// From where he loses it.
                const ROWS: i32 = 0x40 << 16;
                let player = &mut players[index];
                if player.hand == Hand::Throws {
                    self.state = State::Flies(index);
                } else if loses(program, player)? {
                    player.hand = Hand::Empty;
                    if matches!(player.action, Action::Hurt(_) | Action::Held { .. }) {
                        player.say_voice(program, LOSES)?;
                    }
                    self.looks_right = player.looks_right;
                    self.fall_from([player.x, player.y.wrapping_add(ROWS)], view);
                }
            }
            State::Flies(index) => {
                let player = &players[index];
                if player.hand == Hand::Empty {
                    self.fall_from(player.knife_at, view);
                }
            }
            State::Falls => {
                let Motion { x, y, more_x, more_y } = self.motion;
                self.x = self.x.wrapping_add(x);
                self.y = self.y.wrapping_add(y);
                self.motion = Motion { x: x + more_x, y: y + more_y, ..self.motion };
                if self.y >> 16 <= FLOOR >> 16 {
                    self.y = FLOOR;
                    self.state = State::Lies;
                }
            }
        }
        Ok(())
    }

    /// He is near of it, and his frame takes it.
    fn is_taken(&self, program: &Memory, player: &mut Player) -> Result<bool, DataError> {
        const NEAR: i16 = 0x28;
        const TAKES: u32 = 0x13;
        if player.character.index != CODY {
            return Ok(false);
        }
        let away = ((self.x >> 16) as i16).wrapping_sub(player.column());
        player.is_near_knife = (-NEAR..=NEAR).contains(&away);
        Ok(player.is_near_knife && byte(program, player.animation.frame.address + TAKES)? != 0)
    }

    /// It goes up, to where there is more of the stage to see.
    fn fall_from(&mut self, [x, y]: [i32; 2], view: &View) {
        const SPEED: Motion =
            Motion { x: -0x4_0000, y: 0xA_0000, more_x: 0x500, more_y: -0x1_0000 };
        self.x = x & !0xFFFF | self.x & 0xFFFF;
        self.y = y & !0xFFFF | self.y & 0xFFFF;
        self.motion = SPEED;
        if ((x >> 16) as i16).wrapping_sub(view.x) < View::WIDTH / 2 {
            self.motion.x = -SPEED.x;
            self.motion.more_x = -SPEED.more_x;
        }
        self.state = State::Falls;
    }
}

/// He does something for which he needs his hands, or that he does not want to do.
fn loses(program: &Memory, player: &Player) -> Result<bool, DataError> {
    /// In some frames he always keeps it.
    const KEEPS: u32 = 0xD;
    if byte(program, player.animation.frame.address + KEEPS)? != 0 {
        return Ok(false);
    }
    Ok(match player.action {
        Action::Special { special, .. } if special.is_super => matches!(special.id, 0x18 | 0x1E),
        Action::Special { special, .. } => matches!(special.id, 0x10 | 0x14),
        action => action.state() != 0,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        super::tests::{program, start},
        *,
    };

    #[test]
    fn it_is_only_there_for_him() {
        let mut fight = start(&program());
        assert!(Knife::new(&fight.players).is_none());
        fight.players[1].character.index = CODY;
        assert!(Knife::new(&fight.players).unwrap().is_loose());
    }

    #[test]
    fn it_falls_after_he_has_thrown_it() {
        let program = program();
        let mut fight = start(&program);
        fight.players[0].character.index = CODY;
        let mut knife = Knife::new(&fight.players).unwrap();
        knife.state = State::Flies(0);
        fight.players[0].hand = Hand::Throws;
        knife.step(&program, &mut fight.players, &fight.view).unwrap();
        assert_eq!(knife.state, State::Flies(0));
        // What he threw has ended.
        fight.players[0].hand = Hand::Empty;
        fight.players[0].knife_at = [MIDDLE, FLOOR + (0x50 << 16)];
        knife.step(&program, &mut fight.players, &fight.view).unwrap();
        assert_eq!(knife.state, State::Falls);
        for _ in 0..60 {
            knife.step(&program, &mut fight.players, &fight.view).unwrap();
        }
        assert_eq!((knife.state, knife.y), (State::Lies, FLOOR));
    }
}
