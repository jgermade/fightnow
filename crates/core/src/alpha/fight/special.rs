//! When the special moves start (`0x2B148`), and what they need for that.

use super::{
    FLOOR, GUARDED, Hurt, Jump, Random,
    looks::{Answer, Else, Look, Place, Shots, Strength, looks},
    motion::{self, Eye, Input, Motion, Progress},
    moves,
    player::{Action, Doing, Player},
    script::Scene,
};
use crate::{
    DataError,
    alpha::{
        character::{List, Style, Way},
        signs::Call,
    },
    rom::Memory,
};

/// What else a special move needs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum When {
    /// Nothing.
    Always,
    /// It needs something that is not done yet, such as somebody else at their side.
    Never,
    /// *Vega* has his claw.
    HasClaw,
    /// In the air, these rows from the floor at least.
    AirHigh(i16),
    /// In the air, not with style X.
    AirNotX,
    /// In the air, only once until they land, and not with style X.
    OnceInAir,
    /// Coming down, and at most these rows from the floor.
    FallsLow(i16),
    /// In the air, if they are not coming down yet.
    Rises,
    /// In the air, in a jump forward, and high enough.
    JumpsForward,
    /// It is another one with the stick back, which cannot stop a blow.
    OrBack(u8),
    /// Thrown up by a blow.
    Falling,
    /// When they have just been able to do things again, after a blow.
    GettingUp,
    /// The same, but only with style X.
    GettingUpIfX,
    /// It can stop any blow, and does not mind the level of the meter that the others need.
    Demon,
    /// It is another one with a kick.
    OrKick(u8),
    /// It is another one with the three kicks, in the stage of *Vega*.
    OrInCage(u8),
    /// *Gen* changes from this character to the other one. If it cannot be now, it is after what they are doing.
    OtherStance(u8),
    /// With style X it starts in another part.
    LaterIfX,
}

/// The number of what starts, and where.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Special {
    /// Its number, which is another thing for each character (`$AA`).
    pub id: u8,
    /// Whether it is one of those that need the meter.
    pub is_super: bool,
}

/// What the moves of each style need from the meter. The style A has three levels.
const LEVEL: u8 = 0x30;
/// With style V, half of it.
const HALF: u8 = 0x48;
/// With style X, all of it.
pub(super) const WHOLE: u8 = 0x90;

/// How many motions can be in progress.
pub(super) const SLOTS: usize = 15;

/// Which buttons *Birdie* kept, in [`super::player::Doing::more`].
pub(super) const KEPT: usize = 0;

impl Special {
    /// Whether we have all of it, for a character. It is for comparisons.
    pub fn is_done(self, who: u8) -> bool {
        moves::script(who, self).is_some()
    }
}

impl Player {
    /// What they do with the controls, for the motions.
    pub(super) fn input(&self) -> Input {
        let [now, before, ..] = self.inputs;
        Input {
            held: self.held,
            held_by_look: now,
            pressed: self.pressed,
            released: before & !now,
            raw: self.raw,
        }
    }

    /// The progress of the motions that they look for, with the place of each one. It is for comparisons.
    pub fn motions(&self) -> impl Iterator<Item = (u8, Progress)> {
        let roll = (SLOTS as u8, self.roll_motion);
        let all = looks(self.character.index).iter().filter(|one| one.motion.has_progress());
        all.map(|one| (one.slot, self.motions[usize::from(one.slot)])).chain([roll])
    }

    /// Puts the progress of a motion. The last one is that of the roll of *Sodom*. It is for comparisons.
    pub fn resume_motion(&mut self, slot: u8, progress: Progress) {
        if usize::from(slot) == SLOTS {
            self.roll_motion = progress;
            return;
        }
        self.motions[usize::from(slot)] = progress;
    }

    /// Goes on with the motions, and starts the first special move that is complete.
    pub(super) fn look_for_specials(
        &mut self,
        program: &Memory,
        other: &mut Self,
        random: &mut Random,
    ) -> Result<(), DataError> {
        let input = self.input();
        let style = self.character.style;
        if style == Style::V && self.asks_for_shadows(input) && self.can_start_shadows() {
            self.call_reversal();
            self.start_shadows(input);
            return Ok(());
        }
        let mut eye = Eye { program, random, input, style, has_shadows: self.shadows.is_some() };
        let mut left = 0;
        let answer_at = super::looks::answer_place(self.character.index);
        let all = looks(self.character.index);
        for index in 0..all.len() {
            let one = &all[self.place_of_look(index)];
            if index == answer_at && self.start_answer(program, other, input)? {
                return Ok(());
            }
            if left > 0 {
                left -= 1;
                continue;
            }
            if !one.is_looked_for(style) {
                continue;
            }
            let mut progress = self.motions[usize::from(one.slot)];
            if one.is_by_look {
                progress.by_look();
            }
            let kept = progress.kept();
            let is_done = if one.motion.has_progress() {
                let is_done = progress.look(one.motion, &mut eye)?;
                self.motions[usize::from(one.slot)] = progress;
                is_done
            } else {
                Progress::default().look(one.motion, &mut eye)?
            };
            if !is_done {
                continue;
            }
            if let When::OtherStance(who) = one.when {
                // With a change that waits, the other buttons ask for another one.
                if (self.character.index == who) != (self.stances & 1 == 0) {
                    continue;
                }
                if self.can_do(one, input).is_none() {
                    self.stances = self.stances.wrapping_add(1);
                    continue;
                }
            }
            if let Some(id) = self.can_do(one, input) {
                let part =
                    if one.when == When::LaterIfX && style == Style::X { 4 } else { one.part };
                self.strength(one, input);
                if matches!(one.when, When::OrInCage(climbs) if climbs == id) && !one.is_super {
                    self.last_strength = 4;
                }
                self.call_reversal();
                self.start_special(id, part, one.is_super);
                self.doing.to_right = self.looks_right ^ (one.motion == motion::ALL_421);
                self.doing.is_other_way = input.moved() >> 8 & 7 != 7;
                self.doing.is_kick = input.moved() >> 8 & 7 == 0;
                if self.character.index == ROLENTO {
                    self.choose_jump(id, input);
                }
                if matches!(one.motion, Motion::Keep(_)) {
                    /// The first ones are with punches, and then the same with kicks.
                    const FIRST: u8 = 1;
                    self.last_strength = kept;
                    self.doing.more[KEPT] = ((one.slot - FIRST) % 4).into();
                }
                return Ok(());
            }
            self.try_from_floor(one);
            match one.or_else {
                Else::Skip(next) if !one.has(style) => left = next,
                Else::SkipInAir(next) if self.is_in_air => left = next,
                Else::Forget if style == Style::V => self.motions[usize::from(one.slot)].forget(),
                Else::GoOn | Else::Skip(_) | Else::Forget | Else::SkipInAir(_) => {}
            }
        }
        if answer_at >= looks(self.character.index).len()
            && self.start_answer(program, other, input)?
        {
            return Ok(());
        }
        if input.pressed & TAUNT != 0
            && (self.taunts != 0 || self.character.index == DAN || self.shadows.is_some())
        {
            // *Dan* can do it as much as he wants, and the others with style V active. Some can while they go up too.
            let in_air = match self.character.index {
                DAN => Some(0x12),
                DHALSIM => Some(0x16),
                _ => None,
            };
            if !self.is_in_air {
                if self.can_start(false, false) {
                    self.call_reversal();
                    self.start_special(super::looks::taunt(self.character.index), 0, false);
                }
            } else if let Some(id) = in_air
                && self.motion.y >= 0
                && self.can_start_in_air()
            {
                self.start_special(id, 0, false);
            }
        }
        Ok(())
    }

    /// Style V starts, and their shadow will go after them. The weaker the buttons, the nearer (`0x2F980`).
    fn start_shadows(&mut self, input: Input) {
        self.start_special(super::looks::shadows(self.character.index), 0, true);
        [self.shadow_wait, self.images_wait] = match weakest(input.moved() >> 8) {
            0 => [0xF, 5],
            2 => [0x30, 0x10],
            _ => [0x51, 0x1B],
        };
        self.harm.is_out = true;
    }

    /// To where *Rolento* jumps with his staff (`0x4F9FC`, `0x4FA6C` and `0x4FAD4`). Only one of the ways needs the
    /// stick forward.
    fn choose_jump(&mut self, id: u8, input: Input) {
        const FORWARD: u16 = 2;
        let is_back = match id {
            4 => input.held_by_look & FORWARD == 0,
            6 | 0x1C => input.held_by_look & BACK != 0,
            _ => return,
        };
        self.way = if is_back { Way::Back } else { Way::Forward };
    }

    /// A blow right after guarding, if they ask for it. Says whether it starts.
    fn start_answer(
        &mut self,
        program: &Memory,
        other: &mut Self,
        input: Input,
    ) -> Result<bool, DataError> {
        if self.ending.is_near() {
            return Ok(false);
        }
        let Some(answer) = self.answers_guard(input) else { return Ok(false) };
        self.pay_for_answer();
        self.calls[0] = Some(Call::Answer);
        self.credit += 3;
        /// For how many more steps than the other one stops.
        const SAFE: u8 = 4;
        /// The same, when *M. Bison* goes behind them.
        const SAFER: u8 = 8;
        const GOES_BEHIND: (u8, u8) = (10, 0x12);
        let is_safer = (self.character.index, answer.id) == GOES_BEHIND;
        self.start_special(answer.id, answer.part, false);
        self.is_low = false;
        self.stop = 0;
        other.stop = answer.stop;
        self.harm.safe = answer.stop + if is_safer { SAFER } else { SAFE };
        self.last_strength = answer.strength.unwrap_or(self.last_strength);
        if let Some(show) = answer.show {
            self.show_from(program, List::Third, show)?;
        }
        // The others do it later.
        let is_at_once = match self.character.index {
            CHUN_LI | SAGAT | GEN | OTHER_GEN => true,
            BALROG => answer.id != 0xE,
            _ => false,
        };
        if is_at_once {
            self.shine(program)?;
        }
        Ok(true)
    }

    pub(super) fn start_special(&mut self, id: u8, part: u8, is_super: bool) {
        let start = super::looks::start(self.character.index, id, is_super, self.is_in_air);
        for slot in super::looks::forgets(self.character.index, id, is_super) {
            self.motions[usize::from(*slot)] = Progress::default();
        }
        if start.turns {
            self.looks_right = self.wants_right;
        }
        self.last_strength = start.strength.unwrap_or(self.last_strength);
        if !self.is_in_air {
            self.motion.more_x = 0;
        }
        // Those that they do while they fall do not end the combo of the other one.
        if !matches!(self.action, Action::Hurt(Hurt::End(..))) {
            self.combo = 0;
        }
        self.harm.is_out = false;
        self.is_attacking = start.attacks.unwrap_or(self.is_attacking);
        self.doing = Doing { is_free: self.shadows.is_some(), ..self.doing.kept() };
        self.is_low = false;
        self.action = Action::Special { special: Special { id, is_super }, part };
    }

    /// The same for the computer, which does not see whether style V is active (`0x2F770`).
    pub(super) fn start_special_alone(&mut self, id: u8, is_super: bool) {
        let is_free = self.doing.is_free;
        self.start_special(id, 0, is_super);
        self.doing.is_free = is_free;
    }

    /// Goes on for a step.
    pub(super) fn do_special(
        &mut self,
        mut scene: Scene<'_>,
        special: Special,
        part: u8,
    ) -> Result<(), DataError> {
        // Only the step that sets it says it (`0x28AD8`).
        self.doing.is_chained = false;
        let script = moves::script(self.character.index, special);
        match script.and_then(|script| script.get(usize::from(part / 2))) {
            Some(list) => {
                self.follow(&mut scene, list)?;
                let place = scene.place;
                self.place(scene.program, scene.other, place)
            }
            None => Ok(()),
        }
    }

    /// The change of *Gen* that was waiting (`0x2B828`).
    pub(super) fn change_stance(&mut self) {
        if self.stances & 1 != 0 {
            self.character.index ^= STANCES;
        }
        self.stances = 0;
    }

    /// A punch and a kick of the same strength (`0x2E096`).
    fn asks_for_shadows(&self, input: Input) -> bool {
        self.meter >= HALF && matches!(input.moved() >> 8 & 0x77, 0x11 | 0x22 | 0x44)
    }

    fn can_start_shadows(&self) -> bool {
        // They cannot stop a blow.
        self.shadows.is_none()
            && !matches!(self.action, Action::Attack { .. })
            && (self.is_in_air && self.can_start_in_air() || self.can_start(true, false))
    }

    /// Whether a special move can start on the floor (`0x2ED00` and `0x2ECD8`).
    fn can_start(&self, is_super: bool, is_demon: bool) -> bool {
        if is_super && (self.shadows.is_some() || !is_demon && !self.has_level()) {
            return false;
        }
        if !self.can_still_start() || matches!(self.action, Action::End(_)) {
            return false;
        }
        if self.action == Action::Hurt(Hurt::Recover) {
            return true;
        }
        if self.is_in_air || self.stun.is_dizzy || self.is_beaten() {
            return false;
        }
        match self.action {
            Action::Attack { .. } => {
                is_demon
                    || self.doing.is_free
                    || self.stops_for[0] != 0
                    || is_super && self.stops_for[1] != 0
            }
            Action::Special { special, .. } if self.shadows.is_some() => {
                !special.is_super && !self.doing.is_bound
            }
            Action::Special { .. }
            | Action::Hurt(_)
            | Action::Throw { .. }
            | Action::Held { .. } => false,
            _ => true,
        }
    }

    /// Not when the round has been decided, but with style V active they can until the time is over (`0x2EDBC`).
    fn can_still_start(&self) -> bool {
        if self.shadows.is_some() { !self.ending.is_time_over } else { !self.ending.is_near() }
    }

    /// The same, in the air (`0x2ED28`). Some usual blows go up a bit.
    fn can_start_in_air(&self) -> bool {
        !self.stun.is_dizzy
            && self.can_still_start()
            && match self.action {
                Action::Jump(jump) => jump != Jump::Attack,
                Action::Attack { .. } => self.doing.is_free || self.stops_for[0] != 0,
                Action::Special { special, .. } => {
                    self.shadows.is_some() && !special.is_super && !self.doing.is_bound
                }
                _ => false,
            }
    }

    /// Whether they have what the style needs from the meter.
    fn has_level(&self) -> bool {
        let level = match self.character.style {
            Style::A => LEVEL,
            Style::X => WHOLE,
            Style::V => HALF,
        };
        self.meter >= level
    }

    /// With style V active *Ryu* looks for the rising punch after the waves (`0x34700`).
    fn place_of_look(&self, index: usize) -> usize {
        const RYU: u8 = 0;
        match index {
            3 | 4 if self.character.index == RYU && self.shadows.is_some() => index + 1,
            5 if self.character.index == RYU && self.shadows.is_some() => 3,
            _ => index,
        }
    }

    /// What the game does before it sees that they are not in the air, for a move that can only start there
    /// (`0x2EDC2`).
    fn try_from_floor(&mut self, one: &Look) {
        if one.place == Place::Air
            && one.has(self.character.style)
            && !one.is_super
            && !self.is_in_air
            && self.can_start(false, false)
        {
            self.combo = 0;
            self.is_low = false;
            self.harm.is_out = false;
            self.call_reversal();
        }
    }

    /// A special move while getting up is told (`0x2EDD0`).
    pub(super) fn call_reversal(&mut self) {
        if self.action == Action::Hurt(Hurt::Recover) {
            self.calls[0] = Some(Call::Reversal);
        }
    }

    /// The number of a special move, if it can start.
    fn can_do(&self, one: &Look, input: Input) -> Option<u8> {
        const ALL_KICKS: u16 = 0x7000;
        /// What *Rose* cannot start again while she has them.
        const DOUBLES: u8 = 0xC;
        let style = self.character.style;
        if !one.has(style) || one.who.is_some_and(|who| who != self.character.index) {
            return None;
        }
        let other = one.other.filter(|(with, _)| *with == style).map(|(_, id)| id);
        let mut id = other.unwrap_or(one.id);
        let is_active = self.shadows.is_some();
        let most = match one.shots {
            Shots::Few if is_active => 2,
            Shots::None if is_active => u8::MAX,
            Shots::Few | Shots::None if other.is_none() => 1,
            Shots::Few | Shots::None | Shots::Any => u8::MAX,
        };
        if one.is_whole && self.meter < WHOLE
            || one.is_super && is_active
            || one.is_alone && self.stops_for[0] != 0 && !is_active
            || self.shots >= most
            || self.doubles != 0 && one.is_super && one.id == DOUBLES
        {
            return None;
        }
        if one.when == When::Falling {
            return (!self.ending.is_near()
                && self.action == Action::Hurt(Hurt::End(self.harm.end, 2))
                && !self.harm.cannot_roll
                && self.is_in_air
                && !self.stun.is_dizzy
                && !self.is_beaten())
            .then_some(id);
        }
        let up = self.row().wrapping_sub((FLOOR >> 16) as i16);
        let falls = self.motion.y < 0;
        let is_x = style == Style::X;
        let can = match one.when {
            When::Always | When::LaterIfX | When::Demon | When::OrKick(_) | When::OrInCage(_) => {
                true
            }
            When::OrBack(_) => {
                input.held_by_look & BACK == 0 || self.stops_for[0] == 0 || is_active
            }
            When::Never | When::Falling => false,
            When::HasClaw => !self.character.is_bare,
            When::AirHigh(rows) => !self.is_in_air || up >= rows,
            When::AirNotX => !self.is_in_air || !is_x,
            When::OnceInAir => !self.is_in_air || !is_x && !self.has_teleported,
            When::FallsLow(rows) => falls && up <= rows,
            When::Rises => !self.is_in_air || !falls,
            When::JumpsForward => {
                let high = if falls { 0x58 } else { 0x40 };
                !self.is_in_air || self.way == Way::Forward && up > high
            }
            When::OtherStance(_) => !matches!(self.action, Action::Attack { .. }),
            When::GettingUp => self.harm.just_up != 0,
            When::GettingUpIfX => !is_x || self.harm.just_up != 0,
        };
        if !can {
            return None;
        }
        if let (When::OrKick(kick), true) = (one.when, input.moved() & 0x700 == 0) {
            id = kick;
        }
        if let (When::OrInCage(climbs), true) = (one.when, self.has_cage)
            && input.moved() & ALL_KICKS == ALL_KICKS
        {
            id = climbs;
        }
        if let (When::OrBack(back), true) = (one.when, input.held_by_look & BACK != 0) {
            id = back;
        }
        if self.is_in_air && one.is_super && one.place != Place::Floor && !self.has_level() {
            return None;
        }
        match one.place {
            Place::Both(in_air) if self.is_in_air => self.can_start_in_air().then_some(in_air),
            Place::Air => (self.is_in_air && self.can_start_in_air()).then_some(id),
            _ => self.can_start(one.is_super, one.when == When::Demon).then_some(id),
        }
    }

    /// Which strength it has, from the buttons (`0x2F728`, `0x2F74C`, `0x2F4BC` and `0x2F4DC`).
    fn strength(&mut self, one: &Look, input: Input) {
        let buttons = input.moved() >> 8;
        let buttons = match one.strength {
            // Those that go to another place forget it (`0x37F14`).
            Strength::Same if [motion::ALL_623, motion::ALL_421].contains(&one.motion) => {
                return self.last_strength = 0;
            }
            Strength::Same => return,
            Strength::Punch if buttons & 7 != 0 => buttons & 7,
            Strength::Punch => buttons >> 4 & 7,
            Strength::Kick => buttons >> 4 & 7,
        };
        self.last_strength = if one.is_super {
            match buttons {
                _ if self.character.style == Style::X => 4,
                buttons if buttons & 4 != 0 && self.meter == WHOLE => 4,
                buttons if buttons & 6 != 0 && self.meter >= 2 * LEVEL => 2,
                _ => 0,
            }
        } else {
            weakest(buttons)
        };
    }

    /// It takes from the meter, and they can guard less from then on.
    fn pay_for_answer(&mut self) {
        const SMALLER: u8 = 0x10;
        const SMALLEST: u8 = 0x10;
        let price = if self.character.style == Style::A { LEVEL } else { HALF };
        self.meter = self.meter.saturating_sub(price);
        (self.guard_before, self.has_paid) = (self.guard.size, true);
        let guard = &mut self.guard;
        guard.size = guard.size.wrapping_sub(SMALLER).max(SMALLEST);
        guard.used = guard.used.min(guard.size);
    }

    /// A blow right after guarding, with a level of the meter (`0x2EDF8`).
    fn answers_guard(&self, input: Input) -> Option<Answer> {
        const FORWARD: u16 = 2;
        /// It has to be soon.
        const MOST: u16 = 8;
        let level = match self.character.style {
            Style::A => LEVEL,
            Style::V => HALF,
            Style::X => return None,
        };
        let moved = input.moved();
        let is_asked = moved >> 12 & moved >> 8 & 7 != 0 && input.held & FORWARD != 0;
        (is_asked
            && self.meter >= level
            && self.guard.broken == 0
            && matches!(self.action, Action::Hurt(_))
            && self.harm.reaction == GUARDED
            && !self.is_in_air
            && self.harm.slid < MOST)
            .then(|| super::looks::answer(self.character.index, self.character.style))
    }
}

/// The strength of some punches or kicks, which is that of the weakest one.
pub(super) fn weakest(buttons: u16) -> u8 {
    match buttons {
        buttons if buttons & 1 != 0 => 0,
        buttons if buttons & 2 != 0 => 2,
        _ => 4,
    }
}

/// What changes in the number of *Gen*, who is 17 or 19.
const STANCES: u8 = 2;
const BACK: u16 = 1;
const CHUN_LI: u8 = 4;
const SAGAT: u8 = 11;
const DAN: u8 = 12;
const GEN: u8 = 17;
const OTHER_GEN: u8 = GEN + STANCES;
const BALROG: u8 = 21;
const DHALSIM: u8 = 15;
const ROLENTO: u8 = 14;
/// The button that only provokes the other one.
const TAUNT: u16 = 0x8000;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::alpha::character::Character;

    /// The dive of *Vega* is another one with the three kicks, in the stage that has a cage.
    #[test]
    fn only_three_kicks_in_the_cage_climb_it() {
        const DIVE: u8 = 6;
        const CLIMB: u8 = 0x1E;
        let look = looks(28).iter().find(|one| one.id == DIVE).unwrap();
        for (has_cage, kicks, id) in
            [(true, 0x7000, CLIMB), (true, 0x3000, DIVE), (false, 0x7000, DIVE)]
        {
            let character = Character { index: 28, style: Style::A, is_bare: false };
            let player = Player { character, has_cage, action: Action::Stand, ..Player::default() };
            let input = Input { pressed: kicks, ..Input::default() };
            assert_eq!(player.can_do(look, input), Some(id), "{has_cage} {kicks:x}");
        }
    }
}
