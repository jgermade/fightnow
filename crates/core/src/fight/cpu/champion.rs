//! How the computer of *Champion Edition* reads its scripts and follows them.
//!
//! It has the same orders, but it looks for chances too: when the opponent is dizzy, too near, or
//! after a hit, it can follow a script for that. When it changes its mind, it does something else
//! in the same step.

use super::{
    Fighter, World, byte, draw, follow, long,
    revised::{LONG_GUARD_STEPS, has_steps},
    script::{MAX_ORDERS, Mode, Order, Progress, Read, Reader, control, table},
    sight::Attention,
};
use crate::{
    DataError,
    fight::{State, fighter::Style, revised::by_game, word},
    rom::{Program, Table},
};

/// Scripts by character: for waiting and for attacking, and then by tier.
const SCRIPTS: Table = table::SCRIPTS;
/// Scripts of the reactions, by character and then by kind of attack.
const REACTIONS: Table = table::REACTIONS;
/// Scripts for the chances, by character and then by chance.
const CHANCES: Table = Table::champion(0xC_6728);
/// When each character takes each chance, by level.
const CHANCE_LUCK: Table = Table::champion(0xC_0000);
/// The reach of each character for [`Chance::NEAR`].
const CHANCE_AREAS: Table = Table::champion(0x3_CE96);
/// Kinds of attacks with other scripts for when there is little health left, and how little.
const SAVING: u64 = 0xE000_FF07;
/// Those that come from a projectile.
const FROM_PROJECTILES: u64 = 0xE000_2007;
/// The same in *Super Street Fighter II*.
const SUPER_SAVING: u64 = 0xCC5E_FFFF_FE00_FF07;
const SUPER_FROM_PROJECTILES: u64 = 0x001E_2004_E000_2007;
/// Steps to wait after leaving something.
const REST: u8 = 0x1E;
/// The room between somebody and the height at which they are waited for.
const WAIT_HEIGHT: u16 = 0x28;
/// The kind of attack that needs the threat to go on.
const LASTING_THREAT: u8 = 0x10;
/// Another one in *Super Street Fighter II*.
const STRIDE_THREAT: u8 = 4;

/// Which chances there are. Scripts turn them on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::fight) struct Chance(u8);

impl Chance {
    /// After getting up or landing.
    pub const RISEN: Self = Self(0);
    pub const HIT: Self = Self(1);
    pub const GUARDED: Self = Self(2);
    const NEAR: Self = Self(3);
    const DIZZY: Self = Self(4);
}

/// The chances that it looks for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Chances {
    pub(super) enabled: [bool; 16],
    /// Those of its scripts for waiting, while it follows others. Only in *Super Street Fighter II*.
    pub(super) saved: [bool; 16],
    /// Steps left before looking for each one again.
    pub(super) rests: [u8; 16],
    /// The one that there is now.
    seen: Option<u8>,
    /// The one that it follows, and whether it does it although the chance is gone.
    current: u8,
    pub(super) lasts: bool,
    /// It has already taken one in this step.
    taken: bool,
    /// One of its scripts ended in this step, so it does not take another one.
    blocked: bool,
}

/// How a script comes to an end or gives way to another one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Turn {
    React,
    Chance,
    /// The reason for its script is gone.
    Back,
}

fn is_one_of(threat: u8, kinds: u64) -> bool {
    kinds.checked_shr(threat.into()).unwrap_or(0) & 1 != 0
}

/// How many values each order has.
fn order(byte: u8) -> Option<(Order, usize)> {
    let (order, count) = Order::read(byte)?;
    Some(match order {
        Order::Wait => (order, 3),
        Order::Attack => (order, 4),
        _ => (order, count),
    })
}

/// Goes to after the next byte like this one, without looking at the values of the others.
fn skip_to(reader: &mut Reader, program: &Program, end: u8) -> Result<(), DataError> {
    loop {
        let read = reader.read(program)?;
        if read == end {
            return Ok(());
        }
        let values = match (order(read), read) {
            (Some((Order::Guard, _)), _) => {
                let first = reader.read(program)?;
                usize::from(program.is_super() && has_steps(Order::Guard, first))
            }
            (Some((_, values)), _) => values,
            (_, control::IF) => 1 + usize::from(reader.read(program)? == 8),
            (_, control::IF_FAR_OR_LOW) => 2,
            (
                _,
                control::QUICK
                | control::BLIND
                | control::SLOW
                | control::IF_FAR
                | control::IF_HIGH
                | control::IF_NEAR
                | control::IF_LOW
                | control::IGNORE_HITS,
            ) => 1,

            (_, control::ENABLE) if program.is_super() => 2,
            (_, control::ENABLE_ALL | control::LAST_LONGER | control::IF_HOLDS)
                if program.is_super() =>
            {
                1
            }
            (_, control::START..=control::CHAIN) if program.is_super() => 0,
            (_, control::UNTOUCHABLE..control::ENABLE) => 0,
            _ => return Err(reader.error()),
        };
        for _ in 0..values {
            reader.read(program)?;
        }
    }
}

impl Fighter {
    /// What it sees before it decides (`0x3A606`).
    pub(super) fn look_around(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        self.cpu.untouchable = false;
        (self.cpu.chances.taken, self.cpu.chances.blocked) = (false, false);
        self.watch_or_rest(world, opponent)?;
        self.look_for_chances(world, opponent)?;
        self.look(world, opponent)
    }

    /// (`0x3C392`)
    fn watch_or_rest(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        let script = &self.cpu.script;
        if script.has_detour() || script.mode != Mode::Waiting {
            self.cpu.sight.stop_waiting();
            return Ok(());
        }
        self.watch(world, opponent)
    }

    /// (`0x3BE88`)
    fn look_for_chances(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        for rest in &mut self.cpu.chances.rests {
            *rest = rest.saturating_sub(1);
        }
        self.cpu.chances.seen = None;
        for (chance, there_is) in [
            (Chance::DIZZY, opponent.dizzy || opponent.stunned),
            (Chance::NEAR, self.is_within_reach(world.program, opponent)?),
        ] {
            let index = usize::from(chance.0);
            let chances = &self.cpu.chances;
            if there_is && chances.enabled[index] && chances.rests[index] == 0 {
                if self.takes(world, chance)? {
                    self.cpu.chances.seen = Some(chance.0);
                    return Ok(());
                }
                self.rest_from(world, chance);
            }
        }
        Ok(())
    }

    fn is_within_reach(&self, program: &Program, opponent: &Fighter) -> Result<bool, DataError> {
        let area = program.at(CHANCE_AREAS) + 4 * u32::from(self.character.index);
        let number = |i| byte(program, area + i).map(|number| i16::from(number as i8));
        let (x, y, width, height) = (number(0)?, number(1)?, number(2)?, number(3)?);
        let room = opponent.half_width();
        let front = opponent.pixel_x() + if opponent.faces_right { room } else { -room };
        let is_in =
            |distance: i16, room: i16| (distance + room) as u16 <= (room as u16).wrapping_mul(2);
        Ok(is_in(self.pixel_x() + x - front, width)
            && is_in(self.pixel_y() + y - opponent.pixel_y(), height))
    }

    /// Whether a random number says so (`0x3BDB8`).
    fn takes(&self, world: &mut World, chance: Chance) -> Result<bool, DataError> {
        let list = world.program.at(CHANCE_LUCK)
            + 0x800 * u32::from(self.character.index)
            + 0x80 * u32::from(chance.0);
        super::draw_luck(world.program, world.rng, list, self.level)
    }

    /// The original draws the steps from a list in which all are the same.
    fn rest_from(&mut self, world: &mut World, chance: Chance) {
        world.rng.next();
        self.cpu.chances.rests[usize::from(chance.0)] = REST;
    }

    /// Whether it changes its mind because of what it sees (`0x3BFA4`, `0x3C256`).
    pub(super) fn choose_turn(&mut self, is_super: bool) -> Option<Turn> {
        let cpu = &mut self.cpu;
        let blocked = if is_super { cpu.chances.blocked } else { cpu.has_reacted };
        if !blocked && !cpu.chances.taken {
            if let Some(seen) = cpu.chances.seen {
                if !cpu.script.takes_chance || seen != cpu.chances.current {
                    (cpu.chances.taken, cpu.chances.current) = (true, seen);
                    return Some(Turn::Chance);
                }
            } else if cpu.script.takes_chance && !cpu.chances.lasts {
                return Some(Turn::Back);
            }
        }
        if cpu.has_reacted || cpu.chances.taken || cpu.plan.is_busy {
            return None;
        }
        let (seen, sight) = (cpu.sight.is_threatened, cpu.sight.threat);
        if !cpu.script.is_reacting {
            cpu.has_reacted = seen;
            seen.then_some(Turn::React)
        } else if !cpu.script.lasts && !seen {
            Some(Turn::Back)
        } else if sight != cpu.script.threat && (seen || !is_super) {
            cpu.has_reacted = true;
            Some(Turn::React)
        } else {
            None
        }
    }

    /// Does it, in this same step (`0x3C07C`, `0x3C2AE`).
    pub(super) fn change_mind(&mut self, world: &mut World, turn: Turn) -> Result<(), DataError> {
        self.cpu.thinks_again = true;
        if turn != Turn::Back {
            self.leave_own_scripts(world.program);
        }
        match turn {
            Turn::Back => return self.end_detour(world),
            Turn::Chance => self.choose_for_chance(world)?,
            Turn::React => {
                self.cpu.script.threat = self.cpu.sight.threat;
                self.choose_for_threat(world)?;
            }
        }
        let is_reaction = turn == Turn::React;
        (self.cpu.script.is_reacting, self.cpu.script.takes_chance) = (is_reaction, !is_reaction);
        self.cpu.sight.stop_waiting();
        self.cpu.plan.stop();
        (self.cpu.plan.crouches, self.cpu.plan.air_attack) = (false, false);
        self.cpu.script.reload();
        Ok(())
    }

    /// The chances of the scripts for waiting are for them only (`0x6FBA2`).
    fn leave_own_scripts(&mut self, program: &Program) {
        if !program.is_super() {
        } else if self.cpu.script.has_detour() || self.cpu.script.mode == Mode::Attacking {
            self.cpu.chances.restore();
        } else {
            self.cpu.chances.save();
        }
    }

    /// (`0x3C7C8`)
    fn choose_for_chance(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        self.cpu.plan.copies_crouch = false;
        let table = long(program, program.at(CHANCES) + 4 * u32::from(self.character.index))?;
        let list = follow(program, table, self.cpu.chances.current.into())?;
        let which = u32::from(draw(program, world.rng, list)?);
        let start = follow(program, list + 32, which)?;
        (self.cpu.script.reaction, self.cpu.chances.lasts) = Reader::with_mark(program, start)?;
        Ok(())
    }

    /// (`0x3C838`)
    fn choose_for_threat(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        self.cpu.plan.copies_crouch = false;
        let threat = self.cpu.script.threat;
        let table = long(program, program.at(REACTIONS) + 4 * u32::from(self.character.index))?;
        let list = long(program, table + 4 * u32::from(threat))?;
        let mut rows = list;
        if is_one_of(threat, by_game(program, SAVING, SUPER_SAVING)) {
            let which = u32::from(world.rng.next() % 16);
            let limit = byte(program, program.at(table::SAVING_HEALTH) + which)?;
            if self.health <= limit.into() {
                rows += 32;
            }
        }
        let which = u32::from(draw(program, world.rng, rows)?);
        let start = follow(program, list + 64, which)?;
        (self.cpu.script.reaction, self.cpu.script.lasts) = Reader::with_mark(program, start)?;
        Ok(())
    }

    /// Goes back to its own scripts, from their start.
    fn end_detour(&mut self, world: &mut World) -> Result<(), DataError> {
        let script = &mut self.cpu.script;
        (script.is_reacting, script.takes_chance) = (false, false);
        script.reload();
        if world.program.is_super() {
            self.cpu.chances.restore();
        }
        self.cpu.plan.is_busy = false;
        self.cpu.plan.stop();
        self.read_own_scripts(world)
    }

    /// Gets its scripts ready for the current tier (`0x3C714`).
    pub(super) fn read_own_scripts(&mut self, world: &mut World) -> Result<(), DataError> {
        self.cpu.script.tier = self.cpu.tier;
        self.start_own_scripts(world)
    }

    /// (`0x3C71E`)
    fn start_own_scripts(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        self.cpu.plan.copies_crouch = false;
        let table = long(program, program.at(SCRIPTS) + 4 * u32::from(self.character.index))?;
        let tier = self.cpu.tier.into();
        let start = follow(program, follow(program, table, 0)?, tier)?;
        self.cpu.script.readers[0] = Reader::new(program, start)?;
        let list = follow(program, follow(program, table, 1)?, tier)?;
        let row = if self.cpu.insists { 32 } else { 0 };
        let which = u32::from(draw(program, world.rng, list + row)?);
        let offset = word(program, list + 64 + 2 * which)? as i16;
        let start = list.wrapping_add_signed(offset.into());
        self.cpu.script.readers[1] = Reader::new(program, start)?;
        Ok(())
    }

    /// Something cut what it was doing (`0x3A726`).
    pub(super) fn drop_own_order(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        self.cpu.sight.stop_waiting();
        self.cpu.plan.stop();
        self.cpu.plan.air_attack = false;
        self.cpu.plan.is_busy = false;
        let after = self.cpu.script.after_a_cut();
        let again = match after & 0xF {
            0 => true,
            2 => false,
            _ => self.is_lucky(world, world.program.at(table::START_AGAIN))?,
        };
        self.cpu.script.reload();
        if again {
            return Ok(());
        } else if self.cpu.script.has_detour() {
            let goes_on = world.program.is_super()
                && self.cpu.script.is_reacting
                && self.cpu.has_guarded
                && self.cpu.script.lasts;
            return if goes_on { Ok(()) } else { self.end_detour(world) };
        }
        let is_attacking = self.cpu.script.mode == Mode::Attacking;
        let attacks = match after >> 4 {
            0 => {
                if world.program.is_super() && is_attacking {
                    self.cpu.chances.restore();
                }
                self.cpu.script.restart();
                return Ok(());
            }
            2 => true,
            4 => false,
            _ => self.is_lucky(world, world.program.at(table::LUCKY_CHANGES))?,
        };
        if attacks {
            if !is_attacking {
                self.leave_own_scripts(world.program);
            }
            self.cpu.script.mode = Mode::Attacking;
            return self.start_own_scripts(world);
        }
        if is_attacking {
            self.cpu.sight.stop_waiting();
            self.leave_own_scripts(world.program);
            self.cpu.script.mode = Mode::Waiting;
            self.cpu.script.restart();
            return self.watch_or_rest(world, opponent);
        }
        self.cpu.script.restart();
        Ok(())
    }

    /// Whether it takes the chance that there is after a hit (`0x3BFF0`).
    pub(super) fn takes_last_chance(&mut self, world: &mut World) -> Result<bool, DataError> {
        let chance = self.cpu.last_chance;
        let index = usize::from(chance.0);
        if !self.cpu.chances.enabled[index] || self.cpu.chances.rests[index] > 0 {
            return Ok(false);
        } else if !self.takes(world, chance)? {
            self.rest_from(world, chance);
            return Ok(false);
        }
        let cpu = &mut self.cpu;
        let blocked = if world.program.is_super() { cpu.chances.blocked } else { cpu.has_reacted };
        if blocked
            || cpu.chances.taken
            || cpu.script.takes_chance && cpu.chances.current == chance.0
        {
            return Ok(false);
        }
        (cpu.chances.taken, cpu.chances.current) = (true, chance.0);
        self.change_mind(world, Turn::Chance)?;
        Ok(true)
    }

    /// Follows its orders until one of them takes time (`0x3B466`).
    pub(super) fn think_as_champion(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        for _ in 0..MAX_ORDERS {
            if !self.load_own(world, opponent)? {
                self.end_detour(world)?;
                continue;
            }
            if self.follow_own(world, opponent)? == Progress::Going {
                return Ok(());
            }
            self.cpu.script.reload();
            self.cpu.plan.stop();
        }
        Err(self.cpu.script.reader().error())
    }

    /// Reads the next order if there is not any. Returns false at the end of a detour.
    fn load_own(&mut self, world: &mut World, opponent: &Fighter) -> Result<bool, DataError> {
        if self.cpu.script.is_loaded {
            return Ok(true);
        }
        self.cpu.script.is_loaded = true;
        if !self.cpu.script.has_detour() {
            self.cpu.plan.is_busy = false;
        }
        let ended = self.cpu.script.is_reacting
            && (self.cpu.script.threat == LASTING_THREAT
                || world.program.is_super() && self.cpu.script.threat == STRIDE_THREAT)
            && !self.cpu.sight.is_threatened;
        Ok(!ended && !matches!(self.read_own(world, opponent)?, Read::End))
    }

    /// Reads up to the next order, and does what the controls before it say (`0x3C912`).
    fn read_own(&mut self, world: &mut World, opponent: &Fighter) -> Result<Read, DataError> {
        let program = world.program;
        self.cpu.untouchable = false;
        if program.is_super() {
            self.cpu.plan.jumps_on_wall = false;
        }
        if self.cpu.script.tier != self.cpu.tier {
            self.read_own_scripts(world)?;
        }
        loop {
            let mut read = self.cpu.script.reader().read(program)?;
            if read == control::JUMP_ON_WALL {
                read = self.cpu.script.reader().read(program)?;
                self.cpu.plan.jumps_on_wall |= read == 8;
            }
            if let Some((order, count)) = order(read) {
                self.load(program, order, count)?;
                if program.is_super() && has_steps(order, self.cpu.script.values[0]) {
                    self.cpu.script.values[1] = self.cpu.script.reader().read(program)?;
                }
                return Ok(Read::Order);
            } else if program.is_super() && read > control::ENABLE {
                if self.obey_revised(world, opponent, read)? {
                    return Ok(Read::Order);
                }
                continue;
            } else if !(control::START..=control::ENABLE).contains(&read) {
                return Err(self.cpu.script.reader().error());
            } else if self.cpu.script.has_detour() && super::script::is_only_for_scripts(read) {
                if program.is_super() && self.cpu.script.takes_chance {
                    (self.cpu.chances.taken, self.cpu.chances.blocked) = (false, true);
                }
                return Ok(Read::End);
            }
            self.obey(world, opponent, read)?;
        }
    }

    fn obey(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
        control: u8,
    ) -> Result<(), DataError> {
        let program = world.program;
        let waits = self.cpu.script.mode == Mode::Waiting;
        match control {
            control::START => self.cpu.script.readers[0].next = 1,
            control::ATTACK => self.start_own_attack(world)?,
            control::WAIT => self.start_own_wait(world, opponent)?,
            control::ATTACK_OR_WAIT => {
                if self.is_lucky(world, program.at(table::LUCKY_CHANGES))? {
                    self.start_own_attack(world)?;
                } else {
                    self.start_own_wait(world, opponent)?;
                }
            }
            control::UNTOUCHABLE => self.cpu.untouchable = true,
            control::QUICK | control::BLIND | control::SLOW => {
                self.cpu.sight.attention = match control {
                    control::QUICK => Attention::Quick,
                    control::BLIND => Attention::None,
                    _ => Attention::Slow,
                };
                self.cpu.script.reader().read(program)?;
            }
            control::COPY_CROUCH => self.cpu.plan.copies_crouch = true,
            control::MAYBE_ATTACK | control::ATTACK_AND_BACK | control::MAYBE_ATTACK_AND_BACK => {
                if waits
                    && (control == control::ATTACK_AND_BACK
                        || self.is_lucky(world, program.at(table::LUCKY_CHANGES))?)
                {
                    self.start_own_attack(world)?;
                }
            }
            control::ELSE => skip_to(self.cpu.script.reader(), program, control::ELSE + 2)?,
            control::IGNORE_HITS => {
                self.cpu.unhittable = self.cpu.script.reader().read(program)?;
            }
            control::ENABLE => {
                let chance = usize::from(self.cpu.script.reader().read(program)? % 16);
                self.cpu.chances.enabled[chance] = self.cpu.script.reader().read(program)? != 0;
                if program.is_super() && !self.cpu.chances.enabled[chance] {
                    self.cpu.chances.rests[chance] = 0;
                }
            }
            control::IF_DIZZY
            | control::IF_FAR
            | control::IF_HIGH
            | control::IF_NEAR
            | control::IF_LOW
            | control::IF
            | control::IF_STILL
            | control::IF_FAR_OR_LOW => {
                let holds = self.holds(world, opponent, control)?;
                if !holds {
                    skip_to(self.cpu.script.reader(), program, control + 2)?;
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// (`0x3CA66`)
    fn start_own_attack(&mut self, world: &mut World) -> Result<(), DataError> {
        self.leave_own_scripts(world.program);
        self.cpu.script.mode = Mode::Attacking;
        self.start_own_scripts(world)
    }

    /// (`0x3CA86`)
    fn start_own_wait(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        self.cpu.script.readers[0].next = 1;
        if self.cpu.script.mode == Mode::Attacking {
            self.cpu.sight.stop_waiting();
            self.leave_own_scripts(world.program);
            self.cpu.script.mode = Mode::Waiting;
            self.watch_or_rest(world, opponent)?;
        }
        Ok(())
    }

    /// Reads a condition and looks at whether it holds.
    fn holds(&mut self, world: &World, opponent: &Fighter, control: u8) -> Result<bool, DataError> {
        let program = world.program;
        let danger = self.distance_to_danger(world, opponent) as u16;
        let falls = opponent.airborne && opponent.last_y > opponent.first_y;
        let rises = opponent.airborne && opponent.last_y <= opponent.first_y;
        let (distance, height) = (world.distance as u16, world.height as u16);
        let mut read = || self.cpu.script.reader().read(program).map(u16::from);
        Ok(match control {
            control::IF_DIZZY => opponent.dizzy || opponent.stunned,
            control::IF_STILL => opponent.stands_still,
            control::IF_NEAR => read()? > distance,
            control::IF_HIGH => read()? > height && falls,
            control::IF_FAR => read()? < distance,
            control::IF_LOW => read()? < height && rises,
            control::IF_FAR_OR_LOW => {
                let is_near = read()? > distance;
                read()? > height && falls || is_near
            }
            _ => {
                let kind = read()?;
                let value = read()?;
                match kind {
                    0 => value > danger,
                    2 => value < distance,
                    4 => falls && value > height,
                    6 => rises && value < height,
                    8 => read()? > height && falls || value > danger,
                    0xA => {
                        self.aim(opponent);
                        !self.is_at_target()
                    }
                    _ => return Err(self.cpu.script.reader().error()),
                }
            }
        })
    }

    fn follow_own(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        match self.cpu.script.order {
            Order::Wait => self.wait_for(world, opponent),
            Order::Approach => self.come_near(world, opponent),
            Order::Attack if self.cpu.script.phase == 0 && self.lacks_projectile(world) => {
                let script = &mut self.cpu.script;
                script.values = [script.values[1], script.values[1], 0, script.values[3]];
                self.order_attack(opponent)
            }
            Order::Attack | Order::Kick
                if self.cpu.script.phase != 0 && world.program.is_super() =>
            {
                self.follow_attack(world, opponent)
            }
            Order::Guard => self.guard_for(world, opponent),
            _ => self.follow_order(world, opponent),
        }
    }

    /// It asks for a special move that needs that its projectile is gone (`0x2FB0`).
    fn lacks_projectile(&self, world: &World) -> bool {
        let first = self.cpu.script.values[0];
        let needs = match self.character.style {
            _ if world.program.is_super() => first >= 0x50 && self.needs_projectile(first & 0xF),
            Style::Ryu | Style::Guile => first == 0x50,
            Style::Dhalsim => first >= 0x50,
            Style::Sagat => (0x50..0x54).contains(&first),
            _ => false,
        };
        first < 0x80 && needs && world.projectiles.of(self.player).is_some()
    }

    /// Waits for something (`0x3B5BE`).
    fn wait_for(&mut self, world: &mut World, opponent: &Fighter) -> Result<Progress, DataError> {
        const STEPS: u8 = 0;
        const PROJECTILE: u8 = 2;
        const HEIGHT: u8 = 4;
        const DISTANCE: u8 = 6;
        const RECOVERY: u8 = 8;
        const EXACT: u8 = 0xC;
        const NEAR_PROJECTILE: u8 = 0xE;
        let program = world.program;
        let [kind, first, second, _] = self.cpu.script.values;
        if self.cpu.script.phase == 0 {
            self.cpu.script.phase = 2;
            self.cpu.plan.stop();
            match kind {
                STEPS => self.cpu.plan.steps = self.cpu.waits[usize::from(first % 8)],
                HEIGHT => {
                    self.cpu.plan.height = u16::from(first) + WAIT_HEIGHT;
                    if !opponent.airborne {
                        return Ok(Progress::Done);
                    }
                }
                DISTANCE => {
                    self.cpu.plan.distance = first.into();
                    self.cpu.plan.steps =
                        draw(program, world.rng, program.at(table::DISTANCE_WAITS))?;
                }
                PROJECTILE | RECOVERY => {}
                EXACT if program.is_super() => self.cpu.plan.steps = first,
                _ => {
                    if program.is_super() && kind != NEAR_PROJECTILE {
                        self.cpu.plan.steps =
                            draw(program, world.rng, program.at(table::DISTANCE_WAITS))?;
                    }
                    (self.cpu.plan.distance, self.cpu.plan.height) = (first.into(), second.into());
                }
            }
        }
        let falls = opponent.last_y > opponent.first_y;
        let distance = world.distance as u16;
        let (limit, height) = (self.cpu.plan.distance, self.cpu.plan.height);
        let low = falls && height >= opponent.pixel_y() as u16;
        let steps = &mut self.cpu.plan.steps;
        let mut count = || {
            *steps = steps.wrapping_sub(1);
            *steps == 0
        };
        let ended = match kind {
            STEPS => count(),
            EXACT if program.is_super() => count(),
            NEAR_PROJECTILE if program.is_super() => {
                world.projectiles.of(opponent.player).is_none_or(|projectile| {
                    (projectile.pixel_x() - self.pixel_x()).unsigned_abs() < limit
                })
            }
            PROJECTILE => world.projectiles.of(self.player).is_none(),
            HEIGHT => !opponent.airborne || low,
            DISTANCE => distance < limit || count(),
            RECOVERY => {
                let last = if program.is_super() { 3 } else { 4 };
                opponent.pose.boxes[..last].iter().any(|&index| index != 0)
            }
            _ => count() || distance < limit && low,
        };
        Ok(self.pounce_or(if ended { Progress::Done } else { Progress::Going }))
    }

    /// Where it has to go, and to which side (`0x3B950`).
    fn aim(&mut self, opponent: &Fighter) {
        let gap = opponent.half_width() + self.cpu.plan.gap;
        self.cpu.plan.target =
            opponent.pixel_x() + if opponent.opponent_at_right { gap } else { -gap };
    }

    /// The side at which the target is.
    fn target_at_right(&self) -> bool {
        self.cpu.plan.target as u16 >= self.pixel_x() as u16
    }

    fn is_at_target(&self) -> bool {
        (self.pixel_x() - self.cpu.plan.target + 4) as u16 <= 8
    }

    /// Walks up to a distance from the opponent (`0x3B83E`).
    fn come_near(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        const TO: u8 = 2;
        const PAST: u8 = 4;
        let program = world.program;
        if self.cpu.script.phase == 0 {
            self.cpu.script.phase = TO;
            (self.cpu.plan.crouches, self.cpu.plan.jumps) = (false, false);
            let [value, exact, ..] = self.cpu.script.values;
            let gap = if exact != 0 {
                if value & 1 != 0 {
                    self.cpu.script.phase = PAST;
                }
                exact.into()
            } else {
                let which = if value & 0x40 != 0 {
                    let row = 32 * u32::from(value & 0x3F);
                    draw(program, world.rng, program.at(table::RANDOM_GAPS) + row)?
                } else {
                    value
                };
                word(program, program.at(table::GAPS) + 2 * u32::from(which & 0x7F))? as i16
            };
            self.cpu.plan.gap = if value & 0x80 != 0 { -gap } else { gap };
        }
        if *world.hold > 0 {
            world.contact.face(world.program, self, opponent);
        }
        self.aim(opponent);
        let to_right = self.target_at_right();
        self.cpu.plan.walk = to_right.into();
        if self.cpu.script.phase == PAST {
            // It only goes forward, up to when it is there.
            let is_there = to_right != self.faces_right;
            let progress = if is_there { Progress::Done } else { self.walk_until_stopped(world) };
            return Ok(self.pounce_or(progress));
        }
        Ok(self.pounce_or(self.walk_on(world)))
    }

    /// Guards while there is something to guard against (`0x3BC64`).
    fn guard_for(&mut self, world: &mut World, opponent: &Fighter) -> Result<Progress, DataError> {
        const HIGH: u8 = 1;
        const LOW: u8 = 2;
        const SHORT: u8 = 3;
        if self.cpu.script.phase == 0 {
            self.cpu.script.phase = 2;
            let value = self.cpu.script.values[0];
            let kind = match value {
                SHORT => 0,
                0x83 => LOW,
                _ => value & 0x7F,
            };
            let short = value & 0x7F == SHORT;
            let plan = &mut self.cpu.plan;
            plan.guards = true;
            plan.guards_long = value & 0x80 != 0 && !short;
            (plan.guards_low, plan.starts_low) = (kind != HIGH, kind == LOW);
            let says_steps = world.program.is_super() && matches!(value, 0xC1 | 0xC2);
            plan.guards_long &= !says_steps;
            plan.guard_steps = if short {
                2
            } else if says_steps {
                self.cpu.script.values[1]
            } else {
                let list = if world.program.is_super() && plan.guards_long {
                    LONG_GUARD_STEPS
                } else {
                    table::GUARD_STEPS
                };
                draw(world.program, world.rng, world.program.at(list))?
            };
            if !self.keeps_guarding(world, opponent) {
                self.cpu.plan.guards = false;
                self.cpu.script.phase = 4;
            }
            return Ok(Progress::Going);
        }
        if self.cpu.script.phase == 2 && self.keeps_guarding(world, opponent) {
            return Ok(Progress::Going);
        }
        self.cpu.plan.guards = false;
        Ok(Progress::Done)
    }

    /// Whether the kind of attack to which it reacts is a projectile.
    pub(super) fn reacts_to_projectile(&self, program: &Program) -> bool {
        let kinds = by_game(program, FROM_PROJECTILES, SUPER_FROM_PROJECTILES);
        self.cpu.script.is_reacting && is_one_of(self.cpu.script.threat, kinds)
    }

    /// Advances one step, as many times as it changes its mind (`0x3A622`).
    pub(super) fn think_and_act_as_champion(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if !matches!(self.state, State::Hurt(_) | State::Thrown(_)) {
            self.think_as_champion(world, opponent)?;
        }
        for _ in 0..MAX_ORDERS {
            self.cpu.thinks_again = false;
            self.act_once(world, opponent)?;
            if !self.cpu.thinks_again {
                return self.finish_act(world, opponent);
            }
            self.think_as_champion(world, opponent)?;
        }
        Err(self.cpu.script.reader().error())
    }
}

/// What makes it take the row of scripts for when the last round was lost.
pub(super) fn insists(round: u8, won: bool) -> bool {
    match round {
        0 => false,
        1 => !won,
        _ => true,
    }
}

impl Default for Chance {
    fn default() -> Self {
        Self::RISEN
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::RYU;
    use alloc::vec::Vec;

    fn threatened() -> Fighter {
        let mut fighter = Fighter::ready(RYU, 100, true);
        fighter.cpu.sight.is_threatened = true;
        fighter.cpu.sight.threat = 5;
        fighter
    }

    #[test]
    fn a_reaction_ends_when_the_threat_does() {
        let mut fighter = threatened();
        assert_eq!(fighter.choose_turn(false), Some(Turn::React));
        // Only once in each step.
        assert_eq!(fighter.choose_turn(false), None);
        fighter.cpu.has_reacted = false;
        (fighter.cpu.script.is_reacting, fighter.cpu.script.threat) = (true, 5);
        assert_eq!(fighter.choose_turn(false), None);
        fighter.cpu.sight.is_threatened = false;
        assert_eq!(fighter.choose_turn(false), Some(Turn::Back));
        fighter.cpu.script.lasts = true;
        assert_eq!(fighter.choose_turn(false), None);
    }

    #[test]
    fn a_chance_comes_before_a_threat() {
        let mut fighter = threatened();
        fighter.cpu.chances.seen = Some(Chance::NEAR.0);
        assert_eq!(fighter.choose_turn(false), Some(Turn::Chance));
        fighter.cpu.script.takes_chance = true;
        fighter.cpu.chances.taken = false;
        // The same one does not start again, so the threat is what matters.
        assert_eq!(fighter.choose_turn(false), Some(Turn::React));
        (fighter.cpu.has_reacted, fighter.cpu.chances.seen) = (false, None);
        assert_eq!(fighter.choose_turn(false), Some(Turn::Back));
    }

    #[test]
    fn a_skipped_part_knows_the_values_of_each_order() {
        const END: u8 = control::IF_NEAR + 2;
        let mut script: Vec<u8> = [0].into();
        script.extend([0, END, END, END, 0xA, END, END, END, END, control::IF_FAR_OR_LOW, END]);
        script.extend([END, control::IF, 8, END, END, control::IF, 2, END, END, 6, 0]);
        let program = Program::champion(script);
        let mut reader = Reader::new(&program, 0).unwrap();
        skip_to(&mut reader, &program, END).unwrap();
        assert_eq!(reader.read(&program), Ok(6));
    }

    #[test]
    fn it_insists_after_losing_a_round() {
        let rounds = [(0, false), (1, true), (1, false), (2, true)];
        assert_eq!(rounds.map(|(round, won)| insists(round, won)), [false, false, true, true]);
    }
}
