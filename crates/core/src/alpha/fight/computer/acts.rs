//! What the computer does in another way than a person, while it walks, jumps, guards...

use super::{
    Computer, Goal, Mood, Player, Random, SAFE_FROM_HOLDS, Start, Style, Way, animations, word,
};
use crate::{
    DataError,
    alpha::{
        character::byte,
        fight::{
            Edge,
            blows::{Blow, Side},
            hold::From,
            player::{Action, Asked, Jump},
        },
        sound::common,
    },
    rom::Memory,
};

/// How often it gets free, or stops falling, for each level.
const GETS_FREE: u32 = 0xC_95DA;

impl Player {
    /// Something that happens more or less often with each level. Never for a person.
    pub(in crate::alpha::fight) fn has_luck(
        &self,
        program: &Memory,
        random: &mut Random,
        table: u32,
    ) -> Result<bool, DataError> {
        self.computer.as_ref().map_or(Ok(false), |one| one.chance(program, random, table))
    }

    pub(in crate::alpha::fight) fn gets_free(
        &self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        self.has_luck(program, random, GETS_FREE)
    }

    /// Where the stick would be for the blow that it does.
    pub(in crate::alpha::fight) fn stick_side(&self, asked: Asked<'_>) -> Side {
        match &self.computer {
            Some(computer) => computer.blow.side(),
            None => Side { is_forward: asked.forward, is_back: asked.back, is_ignored: false },
        }
    }

    /// Whether it does this in its own way. If so, it is done.
    pub(in crate::alpha::fight) fn act_alone(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        let Some(mut computer) = self.computer.take() else { return Ok(false) };
        let start = computer.start.take();
        let had_reset = core::mem::take(&mut self.has_reset);
        let done = self.act_with(&mut computer, program, asked, random, start);
        if self.has_reset {
            computer.reset();
        }
        self.has_reset |= had_reset;
        self.computer = Some(computer);
        let done = done?;
        if matches!(done, Done::Leaves) {
            self.leave_script(program, random)?;
        }
        // One that starts in the air goes on in the same step.
        let has_to_go_on = matches!(self.action, Action::Special { .. }) && self.is_in_air;
        Ok(!matches!(done, Done::No) && !has_to_go_on)
    }

    fn act_with(
        &mut self,
        computer: &mut Computer,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        start: Option<Start>,
    ) -> Result<Done, DataError> {
        match self.action {
            Action::Start if self.is_low => {
                self.is_low = false;
                self.show(program, animations::CROUCH)?;
                self.action = Action::Crouch;
                self.stand_as_computer(program)?;
            }
            Action::Start => {
                self.show(program, animations::STAND)?;
                self.action = Action::Stand;
                self.stand_as_computer(program)?;
            }
            Action::Walk => self.walk_alone(computer, program, start.is_some())?,
            Action::Turn { is_low } => {
                if !self.animation.is_over() {
                    self.animation.step(program)?;
                } else if is_low {
                    self.start_crouch(program)?;
                } else {
                    self.start_standing(program)?;
                }
            }
            Action::Guard { is_low, is_over: false } => {
                if start.is_some() {
                    self.show(program, guard_animation(is_low))?;
                } else {
                    self.guard_alone(program, asked, is_low)?;
                }
            }
            Action::Jump(jump) => {
                return self.jump_alone(computer, program, asked, random, jump, start.is_some());
            }
            _ => return Ok(Done::No),
        }
        Ok(Done::Yes)
    }

    fn stand_as_computer(&mut self, program: &Memory) -> Result<(), DataError> {
        if self.looks_right != self.wants_right {
            self.start_turn(program, false)
        } else {
            self.animation.step(program)
        }
    }

    /// `0x2828C`.
    fn walk_alone(
        &mut self,
        computer: &Computer,
        program: &Memory,
        mut starts: bool,
    ) -> Result<(), DataError> {
        starts |= self.looks_right != self.wants_right;
        let is_forward = computer.walks_forward();
        if starts || is_forward != self.walks_forward() {
            self.is_low = false;
            self.looks_right = self.wants_right;
            self.start_walking_to(is_forward);
            let way = if is_forward { Way::Forward } else { Way::Back };
            self.motion.x = self.character.walk(program, way)?;
            if self.looks_right {
                self.motion.x = -self.motion.x;
            }
            let index = if is_forward { animations::FORWARD } else { animations::BACK };
            self.show(program, index)?;
        }
        self.x = self.x.wrapping_add(self.motion.x);
        self.animation.step(program)
    }

    /// `0x28868` and `0x28950`.
    fn guard_alone(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        is_low: bool,
    ) -> Result<(), DataError> {
        self.looks_right = self.wants_right;
        if !self.fears_from(program, asked.threat.other, asked.threat.feared)? {
            return if is_low { self.start_crouch(program) } else { self.start_standing(program) };
        }
        let other = asked.threat.other;
        let goes_low = other.doing.is_low_blow || !other.is_in_air && other.is_low;
        if goes_low == is_low {
            self.animation.step(program)
        } else {
            self.change_guard(program, goes_low)
        }
    }

    fn jump_alone(
        &mut self,
        computer: &mut Computer,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
        jump: Jump,
        starts: bool,
    ) -> Result<Done, DataError> {
        match jump {
            Jump::Ready if starts => {
                // `0x28692`.
                self.looks_right = self.wants_right;
                computer.has_doubted = false;
                self.way = computer.way();
                self.take_off(program)?;
                self.show(program, animations::READY)?;
            }
            Jump::Ready if self.animation.is_over() => {
                self.is_low = false;
                return Ok(Done::No);
            }
            Jump::Air if self.fall() => {
                self.land();
                self.say_on_floor(common::LAND);
                self.start_landing(program)?;
            }
            Jump::Air => {
                if computer.presses_in_air(self, asked) {
                    self.hit_in_air(computer, program, asked)?;
                } else if self.climbs_alone(computer) {
                    self.looks_right = self.edge_before != Some(Edge::Left);
                    self.say_on_floor(common::LAND);
                    self.start(program, Action::Jump(Jump::Wall), animations::WALL)?;
                } else if self.guards_in_air(computer, program, asked, random)? {
                    self.start(program, Action::Jump(Jump::Guard), animations::GUARD_IN_AIR)?;
                } else {
                    self.animation.step(program)?;
                }
            }
            Jump::Guard if self.fall() => {
                self.land();
                self.say_on_floor(common::LAND);
                self.start_landing(program)?;
            }
            Jump::Guard => {
                if computer.presses_in_air(self, asked) {
                    self.hit_in_air(computer, program, asked)?;
                    return Ok(Done::Yes);
                }
                if !self.fears_from(program, asked.threat.other, asked.threat.feared)? {
                    self.action = Action::Jump(Jump::Air);
                }
                self.animation.step(program)?;
            }
            Jump::Land if self.animation.is_over() => {
                let leaves = core::mem::take(&mut computer.has_recovered);
                self.start_standing(program)?;
                if leaves {
                    return Ok(Done::Leaves);
                }
            }
            Jump::Land => self.animation.step(program)?,
            _ => return Ok(Done::No),
        }
        Ok(Done::Yes)
    }

    /// `0x2A9D0`.
    fn hit_in_air(
        &mut self,
        computer: &mut Computer,
        program: &Memory,
        asked: Asked<'_>,
    ) -> Result<(), DataError> {
        if !computer.frees && !computer.holds && self.starts_special_in_air(computer) {
            return Ok(());
        }
        if computer.frees {
            self.free_as(computer.numbers[0]);
        } else if computer.holds {
            self.start_hold(Action::Throw {
                is_kick: computer.blow.is_kick,
                from: From::Air,
                part: 0,
            });
        } else {
            let stick = computer.blow.stick;
            let asked = Asked { up: stick & 8 != 0, ..asked };
            let blow = Blow { is_low: stick & 4 != 0, ..computer.blow.blow() };
            self.start_attack_in_air_from(program, asked, blow, computer.blow.side())?;
        }
        Ok(())
    }

    /// Some blows in the air of *Ryu* (`0x346B4`), *Ken* (`0x35F60`), *Akuma* (`0x37B48`) and *Chun-Li* (`0x3C2F4`) are special moves.
    fn starts_special_in_air(&mut self, computer: &mut Computer) -> bool {
        const IS_SPECIAL: u16 = 0x800;
        const HIGH: i16 = (super::super::FLOOR >> 16) as i16 + 0x30;
        const LEVEL: u8 = 0x30;
        const FORWARD: u8 = 2;
        if computer.numbers[0] & IS_SPECIAL == 0 {
            return false;
        }
        let blow = computer.blow;
        let chosen = match (self.character.index, self.character.style) {
            (0 | 1, _) => Some((6, false)),
            (4, Style::X) => Some((4, false)),
            (2, Style::A) if blow.stick & FORWARD != 0 => {
                (self.meter >= LEVEL && self.shots == 0).then_some((0x12, true))
            }
            (2, Style::A) if blow.is_kick => Some((6, false)),
            (2, Style::A) => (self.shots == 0 && self.row() > HIGH).then_some((8, false)),
            _ => return false,
        };
        let Some((id, is_super)) = chosen else {
            computer.numbers[0] = computer.numbers[0] & !8 | 2;
            return false;
        };
        self.start_special_alone(id, is_super);
        self.last_strength = blow.strength;
        self.doing.is_other_way = blow.is_kick;
        self.doing.is_kick = blow.is_kick;
        self.is_attacking = true;
        true
    }

    /// `0x309D0`.
    fn climbs_alone(&self, computer: &Computer) -> bool {
        const HIGH: i16 = 0x20;
        // The game also asks *Guy* to be *Vega*, so neither of them does it.
        const CHUN_LI: u8 = 4;
        let up = self.row().wrapping_sub((super::super::FLOOR >> 16) as i16);
        computer.climbs
            && self.character.index == CHUN_LI
            && up > HIGH
            && self.way != Way::None
            && match self.edge_before {
                Some(Edge::Left) => self.motion.x < 0,
                Some(Edge::Right) => self.motion.x >> 16 > 0,
                None => false,
            }
    }

    /// `0x30A2A`.
    fn guards_in_air(
        &self,
        computer: &mut Computer,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const OFTEN: u32 = 0xC_955A;
        if self.character.style == Style::X || computer.has_doubted || self.shadows.is_some() {
            return Ok(false);
        }
        random.roll();
        if !computer.chance(program, random, OFTEN)?
            || !self.fears_from(program, asked.threat.other, asked.threat.feared)?
        {
            return Ok(false);
        }
        computer.has_doubted = true;
        Ok(true)
    }

    /// It stops what it was following, and goes on as the script says (`0x32258`).
    pub(in crate::alpha::fight) fn leave_script(
        &mut self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let who = self.character.index;
        let Some(computer) = &mut self.computer else { return Ok(()) };
        computer.is_busy = false;
        computer.goal = Goal::Steps;
        computer.leave_script(program, random, who)
    }

    /// It is free again after being hurt (`0x29B50`).
    pub(in crate::alpha::fight) fn recover_alone(
        &mut self,
        program: &Memory,
        asked: Asked<'_>,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let Some(computer) = &mut self.computer else { return Ok(()) };
        computer.is_busy = false;
        computer.goal = Goal::Steps;
        if computer.after != 0 {
            self.leave_script(program, random)?;
        }
        if !self.fears_from(program, asked.threat.other, asked.threat.feared)? {
            return if self.is_low {
                self.start_crouch(program)
            } else {
                self.start_standing(program)
            };
        }
        let is_low = asked.threat.other.has_to_be_guarded_low();
        self.is_low = is_low;
        if let Some(computer) = &mut self.computer {
            (computer.is_chosen, computer.is_busy) = (true, true);
            computer.goal = Goal::Special;
        }
        self.start(program, Action::Guard { is_low, is_over: false }, guard_animation(is_low))
    }

    /// It stops falling, and jumps with one of the orders that it has for that (`0x32C9A`).
    pub(in crate::alpha::fight) fn plan_after_recovery(
        &mut self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<(), DataError> {
        const ORDERS: u32 = 0x3_2E1C;
        const CHANCES: u32 = 0x20;
        let who = u32::from(self.character.index);
        let Some(computer) = &mut self.computer else { return Ok(()) };
        let list = ORDERS + u32::from(word(program, ORDERS + 2 * who)?);
        let index = byte(program, list + u32::from(random.roll() & 0x1F))?;
        let order = list + CHANCES + 8 * u32::from(index);
        for (number, at) in computer.numbers.iter_mut().zip([2, 4, 6]) {
            *number = word(program, order + at)?;
        }
        (computer.is_chosen, computer.is_busy) = (true, true);
        computer.goal = Goal::Act;
        computer.has_recovered = true;
        self.last_strength = computer.ask(computer.numbers[0]);
        computer.aim_jump();
        Ok(())
    }

    /// The special move that some do when they fall (`0x29B86`). Says whether it does.
    pub(in crate::alpha::fight) fn gets_up_with_move(
        &mut self,
        program: &Memory,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const OFTEN: u32 = 0xC_97DA;
        const SODOM: u8 = 6;
        const DHALSIM: u8 = 15;
        const MOVE: u8 = 0xC;
        let who = self.character.index;
        if self.computer.is_none()
            || !matches!(who, SODOM | DHALSIM)
            || self.stun.is_dizzy
            || self.harm.cannot_roll
            || self.is_beaten()
            || self.character.style == Style::X
            || self.ending.is_near()
            || !self.has_luck(program, random, OFTEN)?
        {
            return Ok(false);
        }
        self.start_special_alone(MOVE, false);
        self.is_attacking = who != DHALSIM;
        self.last_strength = 2;
        Ok(true)
    }

    /// Whether the weak blow is done again now (`0x3071C`).
    pub(in crate::alpha::fight) fn repeats_alone(&mut self) -> bool {
        if self.ending.is_near() || !self.has_hit || self.animation.frame.attack == 0 {
            return false;
        }
        self.computer.as_mut().is_some_and(|one| core::mem::take(&mut one.repeats))
    }

    /// Nobody can hold it for a while after it starts to defend.
    pub(super) fn get_up_now(&mut self) {
        self.combo = 0;
        self.guard.blows = 0;
        self.harm.is_out = false;
        self.harm.safe_from_holds = SAFE_FROM_HOLDS;
        self.looks_right = self.wants_right;
    }
}

/// What has been done of an action.
enum Done {
    /// It is as that of the others.
    No,
    Yes,
    /// It has ended, and the script too.
    Leaves,
}

fn guard_animation(is_low: bool) -> u8 {
    if is_low { animations::GUARD_LOW } else { animations::GUARD }
}

impl Computer {
    /// Whether it hits now, in the air (`0x30758`).
    fn presses_in_air(&mut self, player: &Player, asked: Asked<'_>) -> bool {
        const HIGH: i16 = 0x20;
        let up = player.row().wrapping_sub((super::super::FLOOR >> 16) as i16);
        if self.holds && (up as u16) < HIGH as u16 {
            return false;
        }
        let distance = player.distance as u16;
        match self.when {
            2 => self.numbers[2] >= distance,
            4 if self.wait == 0 => true,
            4 => {
                self.wait -= 1;
                false
            }
            6 => {
                let [far, high] = self.numbers[2].to_be_bytes();
                let high = i16::from(high as i8);
                let apart = player.row().wrapping_sub(asked.threat.other.row()).wrapping_add(high);
                u16::from(far) >= distance && apart as u16 <= (2 * high) as u16
            }
            _ => false,
        }
    }

    /// It follows an order, so nothing else says what it does.
    pub(super) fn answer(&mut self, mood: Mood) {
        self.mood = mood;
        (self.is_chosen, self.is_busy) = (false, false);
        self.goal = Goal::Steps;
    }
}
