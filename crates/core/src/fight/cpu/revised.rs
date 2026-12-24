//! What the computer of *Super Street Fighter II* does and that of *Champion Edition* does not.
//!
//! Its scripts can say which chances it looks for only until they end, look at whether it can hold
//! the opponent, and ask for a special move that follows an attack once it hits.

use super::{
    Fighter, Progress, World, byte,
    champion::Chances,
    script::{Order, control},
};
use crate::{
    DataError,
    fight::{Attack, State, fighter::Style, revised::throw_area},
    rom::Table,
};

/// Which of the areas of each character for holding somebody the scripts ask about: for each
/// punch, and 4 later for each kick.
const HOLD_AREAS: Table = Table::only_super(0x7_02C4);
/// Steps of the guards that go on after the attack.
pub(super) const LONG_GUARD_STEPS: Table = Table::only_super(0x6_F6EC);
/// How many chances one of the controls changes.
const COMMON_CHANCES: usize = 5;
/// The bytes of an attack.
const ATTACK: u8 = 0xA;
const KICK: u8 = 0xC;

/// A special move that follows an attack that hits.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct FollowUp {
    values: Option<[u8; 4]>,
    /// The attack hit.
    pub has_hit: bool,
}

impl FollowUp {
    pub fn is_ready(&self) -> bool {
        self.values.is_some()
    }
}

/// Some guards say how many steps they last.
pub(super) fn has_steps(order: Order, first: u8) -> bool {
    order == Order::Guard && first & 0xF0 == 0xC0
}

impl Chances {
    /// Keeps what its scripts for waiting look for, before it leaves them.
    pub fn save(&mut self) {
        self.saved = self.enabled;
    }

    pub fn restore(&mut self) {
        self.enabled = self.saved;
        for (rest, enabled) in self.rests.iter_mut().zip(self.enabled) {
            if !enabled {
                *rest = 0;
            }
        }
    }

    /// The control that says it for the first ones all at once.
    fn change_all(&mut self, mask: u8) {
        for i in 0..COMMON_CHANCES {
            self.enabled[i] = mask & 0xF & 1 << i != 0;
            if !self.enabled[i] {
                self.rests[i] = 0;
            }
        }
    }
}

impl Fighter {
    /// The original has these controls after those of *Champion Edition* (`0x70B62`). Returns true
    /// if there is an order.
    pub(super) fn obey_revised(
        &mut self,
        world: &World,
        opponent: &Fighter,
        control: u8,
    ) -> Result<bool, DataError> {
        let program = world.program;
        let mut read = || self.cpu.script.reader().read(program);
        match control {
            control::ENABLE_ALL => {
                let mask = read()?;
                self.cpu.chances.change_all(mask);
            }
            control::LAST_LONGER => {
                let lasts = read()? != 0;
                let script = &mut self.cpu.script;
                if script.is_reacting {
                    script.lasts = lasts;
                } else if script.takes_chance {
                    self.cpu.chances.lasts = lasts;
                }
            }
            control::IF_HOLDS => {
                let area = read()?;
                if !self.could_hold(world, opponent, area)? {
                    self.cpu.script.reader().next += 5;
                }
            }
            control::IF_ATTACK_HOLDS => {
                let (order, value) = (read()?, read()?);
                let program = world.program;
                let row = 8 * u32::from(self.character.index) + if order == KICK { 4 } else { 0 };
                let area = byte(program, program.at(HOLD_AREAS) + row + u32::from(value % 16 / 2))?;
                let holds = area < 0x80 && self.could_hold(world, opponent, area)?;
                // The original reads both again.
                self.cpu.script.reader().next -= 2;
                if !holds {
                    self.cpu.script.reader().next += if order == KICK { 3 } else { 5 };
                }
            }
            control::CHAIN => return self.read_chain(world),
            _ => return Err(self.cpu.script.reader().error()),
        }
        Ok(false)
    }

    fn could_hold(&self, world: &World, opponent: &Fighter, area: u8) -> Result<bool, DataError> {
        let area = throw_area(world.program, self.character.index, area)?;
        self.can_hold(opponent, world.program, area, false)
    }

    /// Two attacks in a row, if the second one is a special move. Otherwise it reads them again,
    /// one by one (`0x70C1A`).
    fn read_chain(&mut self, world: &World) -> Result<bool, DataError> {
        let program = world.program;
        let start = *self.cpu.script.reader();
        let mut read = || self.cpu.script.reader().read(program);
        let first = read()?;
        let (order, count) = match first {
            ATTACK => (Order::Attack, 4),
            KICK => (Order::Kick, 2),
            _ => {
                *self.cpu.script.reader() = start;
                return Ok(false);
            }
        };
        let mut values = [0; 4];
        for value in &mut values[..count] {
            *value = read()?;
        }
        let special = |value: u8| value & 0xF0 == 0x50;
        let kind = values[0];
        let is_plain = kind < 0x80 && kind & 0xF0 != 0x40 && !(first == ATTACK && special(kind));
        let mut next = [0; 4];
        if !is_plain || read()? != ATTACK || {
            next[0] = read()?;
            !special(next[0])
        } {
            *self.cpu.script.reader() = start;
            return Ok(false);
        }
        for value in &mut next[1..] {
            *value = read()?;
        }
        self.cpu.follow_up.values = Some(next);
        (self.cpu.script.order, self.cpu.script.values) = (order, values);
        Ok(true)
    }

    /// Whether a special move of the computer needs that its last projectile is gone (`0x3E06`).
    pub(super) fn needs_projectile(&self, kind: u8) -> bool {
        match self.character.style {
            Style::Ryu | Style::Guile | Style::DeeJay => kind == 0,
            Style::ChunLi => kind == 4,
            Style::Dhalsim | Style::Sagat => kind < 4,
            _ => false,
        }
    }

    /// Goes on with an attack, or with the special move that follows it (`0x6F4E2`).
    pub(super) fn follow_attack(
        &mut self,
        world: &World,
        opponent: &Fighter,
    ) -> Result<Progress, DataError> {
        if !self.cpu.plan.attacks {
            self.cpu.follow_up = FollowUp::default();
            return Ok(Progress::Done);
        }
        let FollowUp { values: Some(values), has_hit: true } = self.cpu.follow_up else {
            return Ok(Progress::Going);
        };
        if self.hitstop > 0 {
            return Ok(Progress::Going);
        }
        self.cpu.follow_up.values = None;
        if self.needs_projectile(values[0] & 0xF) && world.projectiles.of(self.player).is_some() {
            return Ok(Progress::Going);
        }
        let script = &mut self.cpu.script;
        (script.order, script.values, script.phase) = (Order::Attack, values, 0);
        if let State::Attack { kind, .. } = self.state {
            self.state = State::Attack { kind, started: false };
        }
        self.order_attack(opponent)
    }

    /// It hits somebody with an attack from the ground (`0x9224E`).
    pub(in crate::fight) fn remember_hit(&mut self) {
        let from_ground =
            matches!(self.state, State::Attack { kind: Attack::Standing | Attack::Crouching, .. });
        self.cpu.follow_up.has_hit |=
            self.cpu.plays && from_ground && !self.cpu.plan.attack.is_special;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_chances_of_the_scripts_for_waiting_come_back() {
        let mut chances = Chances::default();
        chances.change_all(0b0_1001);
        chances.save();
        chances.change_all(0b0_0110);
        chances.rests = [7; 16];
        chances.restore();
        assert_eq!(chances.enabled[..5], [true, false, false, true, false]);
        // Those that it does not look for do not have to wait.
        assert_eq!(chances.rests[..5], [7, 0, 0, 7, 0]);
    }

    #[test]
    fn some_guards_say_how_long_they_last() {
        assert!(has_steps(Order::Guard, 0xC5));
        assert!(!has_steps(Order::Guard, 0x85));
        assert!(!has_steps(Order::Wait, 0xC5));
    }

    #[test]
    fn only_normal_attacks_from_the_ground_can_go_on() {
        let hits = |kind, is_special| {
            let mut fighter = Fighter::ready(crate::fight::RYU, 100, true);
            fighter.cpu.plays = true;
            fighter.cpu.plan.attack.is_special = is_special;
            fighter.state = State::Attack { kind, started: true };
            fighter.remember_hit();
            fighter.cpu.follow_up.has_hit
        };
        assert!(hits(Attack::Standing, false));
        assert!(!hits(Attack::Standing, true));
        assert!(!hits(Attack::Stomp, false));
    }
}
