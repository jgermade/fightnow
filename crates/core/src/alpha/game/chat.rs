//! What is said before some of the fights of the arcade, and after some of them, while the players are seen behind (`0x9862`
//! and `0xA380`).

use super::Game;
use crate::{
    DataError,
    alpha::{
        fight::Phase,
        screens::{Contender, Moment, Talk},
        sound::orders,
    },
};
use alloc::boxed::Box;

#[derive(Clone)]
pub(super) struct Chat {
    moment: Moment,
    state: State,
}

#[derive(Clone)]
enum State {
    /// They are coming in.
    Waits,
    Opens,
    Tells(Box<Talk>),
    Ends,
}

impl Chat {
    #[cfg(test)]
    pub fn moment(&self) -> Moment {
        self.moment
    }

    pub fn talk(&self) -> Option<&Talk> {
        match &self.state {
            State::Tells(talk) => Some(talk),
            _ => None,
        }
    }
}

impl Game {
    /// Starts one if there is something to say that they have not seen yet. It says whether it has.
    fn start_chat(&mut self, moment: Moment) -> Result<bool, DataError> {
        const MUSIC: u16 = 0x2B;
        const LAST_MUSIC: u16 = 0x2C;
        let program = &self.set.program;
        let Some((arcade, computer)) = self.arcade.as_mut().zip(self.current.computer) else {
            return Ok(false);
        };
        let seat = &mut arcade.seats[1 - computer];
        let is_new = seat.talks & moment.bit() == 0;
        seat.talks |= moment.bit();
        let who = self.current.players[1 - computer].index;
        if !is_new || !moment.is_told_to(program, who)? {
            return Ok(false);
        }
        // *Juni* and *Juli* come in after it (`0x97D0`), so nobody waits for them.
        let comes_later = self.current.partner.is_some();
        let state = if comes_later { State::Opens } else { State::Waits };
        arcade.chat = Some(Chat { moment, state });
        self.sound.send(orders::STOP_MUSIC);
        let is_last = moment == Moment::Last;
        self.sound.send(orders::track(if is_last { LAST_MUSIC } else { MUSIC }));
        Ok(true)
    }

    /// Whether there is going to be one before the fight that comes.
    pub(super) fn will_chat(&self) -> Result<bool, DataError> {
        let moment = self.ladder().as_ref().and_then(Moment::before);
        let (Some(moment), Some(player)) = (moment, self.current.computer.map(|side| 1 - side))
        else {
            return Ok(false);
        };
        let is_seen = self
            .arcade
            .as_ref()
            .is_none_or(|arcade| arcade.seats[player].talks & moment.bit() != 0);
        let who = self.current.players[player].index;
        Ok(!is_seen && moment.is_told_to(&self.set.program, who)?)
    }

    /// The fight that has just been prepared can have one before it.
    pub(super) fn chat_before(&mut self) -> Result<bool, DataError> {
        if let Some(arcade) = &mut self.arcade {
            arcade.chat = None;
        }
        let Some(moment) = self.ladder().as_ref().and_then(Moment::before) else {
            return Ok(false);
        };
        let has_started = self.start_chat(moment)?;
        if has_started {
            self.fight.wait_to_talk(&self.set.program)?;
        }
        Ok(has_started)
    }

    /// The last round has ended, and there can be one before what who has won says.
    pub(super) fn chat_after(&mut self) -> Result<bool, DataError> {
        let Some(computer) = self.current.computer else { return Ok(false) };
        let wins = self.fight.round.wins;
        let moment = self.ladder().as_ref().and_then(Moment::before).and_then(Moment::after);
        match moment.filter(|_| wins[1 - computer] > wins[computer]) {
            Some(moment) => self.start_chat(moment),
            None => Ok(false),
        }
    }

    pub(super) fn is_chatting(&self) -> bool {
        self.arcade.as_ref().is_some_and(|arcade| arcade.chat.is_some())
    }

    /// Goes on for a step, before the fight does. It says whether there is one.
    pub(super) fn step_chat(&mut self) -> Result<bool, DataError> {
        let program = &self.set.program;
        let Some(arcade) = &mut self.arcade else { return Ok(false) };
        let [is_pressed, is_skipped] = core::mem::take(&mut arcade.pressed);
        let Some(chat) = &mut arcade.chat else { return Ok(false) };
        let is_before = self.fight.round.phase == Phase::Opening;
        match &mut chat.state {
            State::Waits if self.fight.can_talk() || !is_before => chat.state = State::Opens,
            State::Waits => {}
            State::Opens => {
                let contenders = [0, 1].map(|side| Contender {
                    character: self.current.players[side],
                    has_kick_colors: self.current.kicks[side],
                    hides_style: false,
                });
                let computer = self.current.computer.unwrap_or(1);
                chat.state = match Talk::new(program, chat.moment, contenders, computer)? {
                    Some(talk) => State::Tells(talk.into()),
                    None => State::Ends,
                };
            }
            State::Tells(talk) => {
                talk.step(program, is_pressed, is_skipped)?;
                if talk.is_over() {
                    chat.state = State::Ends;
                }
            }
            State::Ends => {
                arcade.chat = None;
                self.fight.end_talk();
                let order = if is_before { orders::TALK_ENDS } else { orders::LAST_TALK_ENDS };
                self.sound.send(order);
                return Ok(false);
            }
        }
        Ok(true)
    }
}
