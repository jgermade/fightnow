//! The scripts of the computer, and how it follows their orders (`0x28874`).

use super::{Fighter, World, byte, draw, follow, long};
use crate::{
    DataError,
    fight::{Wall, word},
    rom::{Program, Table},
};

/// Scripts by character. Two offsets lead to those for waiting and for attacking, and each of them
/// to a list by set and then by tier. Those for attacking are drawn.
const SCRIPTS: Table = Table(0x9_A144);
/// Scripts of the reactions, by character and then by kind of attack.
const REACTIONS: Table = Table(0x9_A114);
/// The kinds of attacks with other scripts for when there is little health left.
const SAVING: u32 = 0xFF07;
const SAVING_HEALTH: Table = Table(0x2_9490);
/// Those that come from a projectile.
const FROM_PROJECTILES: u32 = 0x2007;
/// When some controls of the scripts do what they say.
const LUCKY_CHANGES: Table = Table(0x9_7A0E);
/// When the script goes on from the same order after something cut it.
pub(super) const START_AGAIN: Table = Table(0x9_926E);

/// Steps of the random waits, and of those for the opponent to go away.
const RANDOM_WAITS: Table = Table(0x2_8A94);
const DISTANCE_WAITS: Table = Table(0x2_8A74);
/// Distances to walk, and random ones in rows of 32.
const WALKS: Table = Table(0x2_8C28);
const RANDOM_WALKS: Table = Table(0x2_8C2E);
/// Distances to the opponent, and which ones to draw from in rows of 32.
const GAPS: Table = Table(0x2_8E22);
const RANDOM_GAPS: Table = Table(0x2_8E42);
/// When the computer does an attack from a jump that could have it.
const AIR_ATTACKS: Table = Table(0x9_8026);
/// Steps of the guards that end on their own.
const GUARD_STEPS: Table = Table(0x2_9230);

/// The tables that both variants have.
pub(super) mod table {
    use super::Table;
    pub const SCRIPTS: Table = super::SCRIPTS;
    pub const REACTIONS: Table = super::REACTIONS;
    pub const SAVING_HEALTH: Table = super::SAVING_HEALTH;
    pub const LUCKY_CHANGES: Table = super::LUCKY_CHANGES;
    pub const START_AGAIN: Table = super::START_AGAIN;
    pub const DISTANCE_WAITS: Table = super::DISTANCE_WAITS;
    pub const GAPS: Table = super::GAPS;
    pub const RANDOM_GAPS: Table = super::RANDOM_GAPS;
    pub const GUARD_STEPS: Table = super::GUARD_STEPS;
}

/// Attacks to the left of this point throw to the right.
const LEFT_SIDE: i16 = 0x280;
const GROUND: u16 = Fighter::GROUND as u16;
/// More orders than this in a step without any time would never end.
pub(super) const MAX_ORDERS: u32 = 1000;

/// The controls of a script, by their byte. The others are the ends of the parts that some of them
/// skip.
pub(super) mod control {
    pub const START: u8 = 0x80;
    pub const ATTACK: u8 = 0x82;
    pub const WAIT: u8 = 0x84;
    pub const ATTACK_OR_WAIT: u8 = 0x86;
    pub const UNTOUCHABLE: u8 = 0x88;
    pub const QUICK: u8 = 0x8A;
    pub const BLIND: u8 = 0x8C;
    pub const SLOW: u8 = 0x8E;
    pub const JUMP_ON_WALL: u8 = 0x90;
    pub const IF_DIZZY: u8 = 0x92;
    pub const COPY_CROUCH: u8 = 0x96;
    pub const MAYBE_ATTACK: u8 = 0x98;
    pub const ATTACK_AND_BACK: u8 = 0x9A;
    pub const MAYBE_ATTACK_AND_BACK: u8 = 0x9C;
    pub const IF_NEAR: u8 = 0x9E;
    pub const IF_HIGH: u8 = 0xA2;
    pub const IF_FAR: u8 = 0xA6;
    pub const IF_LOW: u8 = 0xAA;
    pub const IF: u8 = 0xAE;
    pub const ELSE: u8 = 0xB0;
    pub const IGNORE_HITS: u8 = 0xB4;
    pub const IF_STILL: u8 = 0xB6;
    pub const LAST: u8 = 0xB8;
    /// Only in *Champion Edition*, as the next one, which turns a chance on or off.
    pub const IF_FAR_OR_LOW: u8 = 0xBA;
    pub const ENABLE: u8 = 0xBE;
    /// These are only in *Super Street Fighter II*.
    pub const ENABLE_ALL: u8 = 0xC0;
    pub const LAST_LONGER: u8 = 0xC2;
    pub const IF_HOLDS: u8 = 0xC4;
    pub const IF_ATTACK_HOLDS: u8 = 0xC6;
    pub const CHAIN: u8 = 0xC8;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Order {
    #[default]
    Wait,
    /// A distance.
    Walk,
    /// To a distance from the opponent.
    Approach,
    Crouch,
    Jump,
    Attack,
    /// The same with a kick.
    Kick,
    Guard,
}

impl Order {
    /// The order of a byte, and how many follow it. Some waits have one more.
    pub fn read(byte: u8) -> Option<(Self, usize)> {
        Some(match byte {
            0 => (Self::Wait, 1),
            2 => (Self::Walk, 1),
            4 => (Self::Approach, 2),
            6 => (Self::Crouch, 1),
            8 => (Self::Jump, 4),
            0xA => (Self::Attack, 3),
            0xC => (Self::Kick, 2),
            0xE => (Self::Guard, 1),
            _ => return None,
        })
    }

    /// Some kinds of waits have another byte.
    fn has_more(self, first: u8) -> bool {
        self == Self::Wait && matches!(first, 0x81 | 0xC0)
    }
}

/// Which of the two scripts it follows when it does not react to an attack.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Waiting,
    Attacking,
}

/// What the original keeps apart while the computer reacts to an attack.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Saved {
    order: Order,
    values: [u8; 4],
    mode: Mode,
    is_loaded: bool,
}

/// A script and the next byte of it. The first one says how to go on after a cut.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Reader {
    start: u32,
    pub next: u16,
    after_a_cut: u8,
}

impl Reader {
    pub fn new(program: &Program, start: u32) -> Result<Self, DataError> {
        Ok(Self { start, next: 1, after_a_cut: byte(program, start)? })
    }

    /// The detours of *Champion Edition* start with another byte if they go on without a reason.
    pub fn with_mark(program: &Program, start: u32) -> Result<(Self, bool), DataError> {
        let marked = byte(program, start + 1)? & 1 != 0;
        let mut reader = Self::new(program, start)?;
        reader.next += u16::from(marked);
        Ok((reader, marked))
    }

    pub fn error(&self) -> DataError {
        DataError { address: self.start + u32::from(self.next) }
    }

    pub fn read(&mut self, program: &Program) -> Result<u8, DataError> {
        let read = byte(program, self.start + u32::from(self.next))?;
        self.next += 1;
        Ok(read)
    }

    /// Goes to after the next byte like this one, without looking at the values of the others.
    fn skip_to(&mut self, program: &Program, end: u8) -> Result<(), DataError> {
        loop {
            let read = self.read(program)?;
            if read == end {
                return Ok(());
            }
            let values = match Order::read(read) {
                Some((order, values)) => {
                    let first = self.read(program)?;
                    values - 1 + usize::from(order.has_more(first))
                }
                None => match read {
                    control::IF => 2,
                    control::QUICK
                    | control::BLIND
                    | control::SLOW
                    | control::IF_FAR
                    | control::IF_HIGH
                    | control::IF_NEAR
                    | control::IF_LOW
                    | control::IGNORE_HITS => 1,
                    control::UNTOUCHABLE..=control::LAST => 0,
                    _ => {
                        return Err(DataError { address: self.start + u32::from(self.next) - 1 });
                    }
                },
            };
            for _ in 0..values {
                self.read(program)?;
            }
        }
    }
}

/// Where the computer is in its scripts.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Script {
    pub mode: Mode,
    /// For waiting and for attacking, of a tier.
    pub readers: [Reader; 2],
    pub tier: u8,
    pub reaction: Reader,
    /// It follows the script of a reaction.
    pub is_reacting: bool,
    /// The same for a chance, and whether a reaction goes on after the threat. Only in *Champion
    /// Edition*.
    pub takes_chance: bool,
    pub lasts: bool,
    /// The kind of attack to which it reacts.
    pub threat: u8,
    saved: Saved,
    pub order: Order,
    pub values: [u8; 4],
    pub is_loaded: bool,
    /// Part of the order.
    pub phase: u8,
    /// The script for waiting goes on from the same place.
    keeps_place: bool,
}

/// What came of reading a script.
pub(super) enum Read {
    Order,
    /// An order of the other script.
    OtherMode,
    /// The end of a reaction.
    End,
}

impl Script {
    pub fn reader(&mut self) -> &mut Reader {
        match self.mode {
            _ if self.has_detour() => &mut self.reaction,
            Mode::Waiting => &mut self.readers[0],
            Mode::Attacking => &mut self.readers[1],
        }
    }

    /// It follows a script that is not one of its own.
    pub fn has_detour(&self) -> bool {
        self.is_reacting || self.takes_chance
    }

    /// The next order has to be read.
    pub fn reload(&mut self) {
        (self.is_loaded, self.phase) = (false, 0);
    }

    /// Starts its own script again.
    pub fn restart(&mut self) {
        self.readers[usize::from(self.mode == Mode::Attacking)].next = 1;
    }

    /// See [`Reader`].
    pub fn after_a_cut(&mut self) -> u8 {
        self.reader().after_a_cut
    }

    /// After a cut, starts the same order again, or goes to the next one.
    pub fn go_on(&mut self, again: bool, tier: u8) {
        self.phase = 0;
        if !again {
            self.is_loaded = false;
        } else if !self.is_reacting && self.tier != tier {
            (self.keeps_place, self.is_loaded) = (false, false);
        }
    }

    fn change(&mut self, mode: Mode) {
        self.mode = mode;
        (self.is_loaded, self.phase) = (false, 0);
    }

    pub fn reacts_to_projectile(&self) -> bool {
        self.is_reacting && is_one_of(self.threat, FROM_PROJECTILES)
    }
}

fn is_one_of(threat: u8, kinds: u32) -> bool {
    kinds >> (threat % 32) & 1 != 0
}

/// What the orders ask for. The states look at it as they would at the buttons.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Plan {
    /// The direction to walk, as that of [`Fighter`], or with 2 more for none.
    pub walk: u8,
    pub crouches: bool,
    /// It crouches to attack as the opponent does.
    pub copies_crouch: bool,
    pub guards: bool,
    pub guards_low: bool,
    /// From the first moment. In *Champion Edition* it can go down later.
    pub starts_low: bool,
    /// Only while the attack goes on, and not for some steps.
    pub guards_long: bool,
    /// Vega flips away instead.
    pub flips: bool,
    pub guard_steps: u8,
    pub jumps: bool,
    /// Relative to where it looks: forward, back or straight up.
    pub jump: u8,
    pub jumps_on_wall: bool,
    /// It attacks in the air when it can.
    pub air_attack: bool,
    /// Steps left before that, after having jumped on somebody.
    pub air_wait: u8,
    /// From how far, to somebody who jumps and to somebody who does not.
    pub air_distances: (u16, u16),
    /// The most height between both, and the least of its own. Always the same for each character.
    pub air_reach: (u16, u16),
    pub attack: Asked,
    /// It attacks, or is going to.
    pub attacks: bool,
    /// An attack goes on, so it does not react to others.
    pub is_busy: bool,
    pub steps: u8,
    pub distance: u16,
    pub height: u16,
    pub target: i16,
    pub gap: i16,
}

/// An attack.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Asked {
    /// 0, 2 or 4.
    pub strength: u8,
    /// 2 for a kick. For a special move, its number.
    pub kind: u8,
    /// One that needs to be near, like a throw.
    pub near: bool,
    pub is_special: bool,
    /// How long a special move lasts.
    pub steps: u8,
    /// The number of a combination.
    pub combination: u8,
    /// How many times it can start again.
    pub repeats: bool,
    pub times: u8,
    /// In the air it is another one, and where it throws the opponent.
    pub variant: bool,
    pub to_right: bool,
}

impl Plan {
    /// Nothing else is asked for.
    pub fn stop(&mut self) {
        self.attacks = false;
        self.jumps = false;
        self.guards = false;
        self.walk |= 2;
    }

    pub fn copies_crouch(&self) -> bool {
        self.copies_crouch
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Progress {
    /// The order goes on in the next step.
    Going,
    Done,
}

impl Fighter {
    /// Gets both scripts ready for the current tier (`0x2936C`).
    pub(super) fn read_scripts(&mut self, world: &mut World) -> Result<(), DataError> {
        self.cpu.script.tier = self.cpu.tier;
        let start = self.script(world.program, 0)?;
        self.cpu.script.readers[0] = Reader::new(world.program, start)?;
        self.draw_attack_script(world)
    }

    /// The list of scripts for each mode.
    fn script(&self, program: &Program, mode: u32) -> Result<u32, DataError> {
        let set = u32::from(self.cpu.set);
        let tier = u32::from(self.cpu.tier);
        let table = long(program, program.at(SCRIPTS) + 4 * u32::from(self.character.index))?;
        let list = follow(program, table, mode)?;
        let list = follow(program, list, set)?;
        follow(program, list, tier)
    }

    fn draw_attack_script(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let list = self.script(program, 1)?;
        let which = u32::from(draw(program, world.rng, list)?);
        let offset = word(program, list + 32 + 2 * which)? as i16;
        let start = list.wrapping_add_signed(offset.into());
        self.cpu.script.readers[1] = Reader::new(program, start)?;
        Ok(())
    }

    /// Follows its orders until one of them takes time (`0x28874`).
    pub(super) fn think(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        for _ in 0..MAX_ORDERS {
            let progress = if self.cpu.script.is_reacting {
                self.follow_reaction(world, opponent)?
            } else {
                self.follow_script(world, opponent)?
            };
            if progress == Progress::Going {
                return Ok(());
            }
            self.cpu.script.phase = 0;
            self.cpu.plan.stop();
        }
        Err(DataError { address: self.cpu.script.reader().start })
    }

    fn follow_reaction(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        if !self.cpu.script.is_loaded {
            self.cpu.script.is_loaded = true;
            let ended = self.cpu.script.threat == 0x10 && !self.cpu.sight.is_threatened;
            if ended || matches!(self.read_order(world, opponent)?, Read::End) {
                self.end_reaction();
                return Ok(Progress::Done);
            }
        }
        let progress = self.follow_order(world, opponent)?;
        self.cpu.script.is_loaded &= progress == Progress::Going;
        Ok(progress)
    }

    /// Goes back to what it was doing, from the start of the same order.
    fn end_reaction(&mut self) {
        let script = &mut self.cpu.script;
        let Saved { order, values, mode, is_loaded } = script.saved;
        (script.order, script.values, script.mode) = (order, values, mode);
        script.is_loaded = is_loaded;
        script.is_reacting = false;
        script.threat = 0xFF;
        self.cpu.plan.is_busy = false;
    }

    fn follow_script(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        let mut waits = self.cpu.script.mode == Mode::Waiting;
        if !self.cpu.script.is_loaded {
            self.cpu.script.is_loaded = true;
            self.cpu.plan.is_busy = false;
            if matches!(self.read_order(world, opponent)?, Read::OtherMode) {
                self.cpu.script.is_loaded = true;
                waits = !waits;
            }
        }
        if waits {
            self.watch(world, opponent)?;
        }
        let progress = self.follow_order(world, opponent)?;
        self.cpu.script.is_loaded &= progress == Progress::Going;
        Ok(progress)
    }

    /// Reads up to the next order, and does what the controls before it say (`0x294A0`).
    fn read_order(&mut self, world: &mut World, opponent: &Fighter) -> Result<Read, DataError> {
        self.cpu.untouchable = false;
        if !self.cpu.script.is_reacting && self.cpu.script.tier != self.cpu.tier {
            self.cpu.script.keeps_place = false;
            self.cpu.plan.copies_crouch = false;
            self.read_scripts(world)?;
        }
        let program = world.program;
        let mut result = Read::Order;
        loop {
            let read = self.cpu.script.reader().read(program)?;
            if let Some((order, count)) = Order::read(read) {
                self.load(program, order, count)?;
                return Ok(result);
            }
            let read = if read != control::JUMP_ON_WALL {
                read
            } else {
                match self.cpu.script.reader().read(program)? {
                    8 => {
                        self.cpu.plan.jumps_on_wall = true;
                        self.load(program, Order::Jump, 4)?;
                        return Ok(result);
                    }
                    // An order there is taken for the control with the same number.
                    other if other.wrapping_sub(8) > 0x7F => other | control::START,
                    _ => control::IF_DIZZY,
                }
            };
            if self.cpu.script.is_reacting && is_only_for_scripts(read) {
                return Ok(Read::End);
            }
            if self.follow_control(world, opponent, read)? {
                result = Read::OtherMode;
            }
        }
    }

    pub(super) fn load(
        &mut self,
        program: &Program,
        order: Order,
        count: usize,
    ) -> Result<(), DataError> {
        self.cpu.script.order = order;
        let first = self.cpu.script.reader().read(program)?;
        self.cpu.script.values[0] = first;
        for i in 1..count + usize::from(order.has_more(first)) {
            self.cpu.script.values[i] = self.cpu.script.reader().read(program)?;
        }
        Ok(())
    }

    /// Returns true if the script changes.
    fn follow_control(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
        control: u8,
    ) -> Result<bool, DataError> {
        use super::sight::Attention;
        let program = world.program;
        let waits = self.cpu.script.mode == Mode::Waiting;
        match control {
            control::START => self.cpu.script.reader().next = 1,
            control::ATTACK => return self.start_attacking(world),
            control::WAIT => return self.start_waiting(),
            control::ATTACK_OR_WAIT => {
                return if self.is_lucky(world, program.at(LUCKY_CHANGES))? {
                    self.start_attacking(world)
                } else {
                    self.start_waiting()
                };
            }
            control::UNTOUCHABLE => self.cpu.untouchable = true,
            control::QUICK | control::BLIND | control::SLOW => {
                self.cpu.sight.attention = match control {
                    control::QUICK => Attention::Quick,
                    control::BLIND => Attention::None,
                    _ => Attention::Slow,
                };
                self.cpu.sight.reaction_wait = 0;
                self.cpu.script.reader().read(program)?;
            }
            control::COPY_CROUCH => self.cpu.plan.copies_crouch = true,
            control::MAYBE_ATTACK | control::ATTACK_AND_BACK | control::MAYBE_ATTACK_AND_BACK
                if waits =>
            {
                if control == control::ATTACK_AND_BACK
                    || self.is_lucky(world, program.at(LUCKY_CHANGES))?
                {
                    self.cpu.script.keeps_place |= control != control::MAYBE_ATTACK;
                    self.cpu.sight.stop_waiting();
                    self.cpu.script.change(Mode::Attacking);
                    self.draw_attack_script(world)?;
                    return Ok(true);
                }
            }
            control::ELSE => {
                self.cpu.script.reader().skip_to(program, control::ELSE + 2)?;
            }
            control::IGNORE_HITS => {
                self.cpu.unhittable = self.cpu.script.reader().read(program)?;
            }
            control::IF_DIZZY
            | control::IF_FAR
            | control::IF_HIGH
            | control::IF_NEAR
            | control::IF_LOW
            | control::IF
            | control::IF_STILL => {
                if !self.is_true(world, opponent, control)? {
                    self.cpu.script.reader().skip_to(program, control + 2)?;
                }
            }
            _ if control > control::LAST => {
                return Err(DataError { address: self.cpu.script.reader().start });
            }
            _ => {}
        }
        Ok(false)
    }

    fn start_attacking(&mut self, world: &mut World) -> Result<bool, DataError> {
        if self.cpu.script.mode == Mode::Attacking {
            self.cpu.plan.copies_crouch = false;
            self.read_scripts(world)?;
            return Ok(false);
        }
        self.cpu.sight.stop_waiting();
        self.cpu.script.change(Mode::Attacking);
        self.cpu.script.readers[1].next = 1;
        Ok(true)
    }

    fn start_waiting(&mut self) -> Result<bool, DataError> {
        let script = &mut self.cpu.script;
        if script.mode == Mode::Waiting {
            script.readers[0].next = 1;
            return Ok(false);
        }
        self.cpu.sight.stop_waiting();
        script.change(Mode::Waiting);
        if !core::mem::take(&mut script.keeps_place) {
            script.readers[0].next = 1;
        }
        Ok(true)
    }

    /// Reads a condition and looks at whether it holds.
    fn is_true(
        &mut self,
        world: &World,
        opponent: &Fighter,
        control: u8,
    ) -> Result<bool, DataError> {
        let program = world.program;
        let mut read = || self.cpu.script.reader().read(program);
        let falls = opponent.airborne && opponent.last_y > opponent.y;
        let distance = world.distance as u16;
        let height = world.height as u16;
        // By mistake, it compares the height with a fraction of a pixel.
        let is_low = !falls && opponent.airborne && (opponent.last_y as u16) < height;
        Ok(match control {
            control::IF_DIZZY => opponent.dizzy || opponent.stunned,
            control::IF_STILL => opponent.stands_still,
            control::IF_NEAR => u16::from(read()?) > distance,
            // Another mistake: it looks for the opponent where there is nothing.
            control::IF_HIGH => {
                read()?;
                false
            }
            control::IF_FAR => u16::from(read()?) < distance,
            control::IF_LOW => {
                read()?;
                is_low
            }
            _ => {
                let kind = read()?;
                let value = u16::from(read()?);
                match kind {
                    0 => value > self.distance_to_danger(world, opponent) as u16,
                    2 => value < distance,
                    4 => falls && value > height,
                    6 => is_low,
                    _ => {
                        return Err(DataError { address: self.cpu.script.reader().start });
                    }
                }
            }
        })
    }

    /// Chooses how to react to the attack that it sees (`0x29DE6`).
    pub(super) fn react(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if let Some(turn) = self.cpu.turn.take() {
            return self.change_mind(world, turn);
        }
        let script = &mut self.cpu.script;
        script.threat = self.cpu.sight.threat;
        if !script.is_reacting {
            script.saved = Saved {
                order: script.order,
                values: script.values,
                mode: script.mode,
                is_loaded: script.is_loaded,
            };
            script.is_reacting = true;
        }
        self.choose_reaction(world)?;
        self.cpu.sight.stop_waiting();
        self.cpu.plan.stop();
        self.cpu.plan.air_attack = false;
        (self.cpu.script.is_loaded, self.cpu.script.phase) = (false, 0);
        self.think_and_act(world, opponent)
    }

    /// Draws the script of a reaction (`0x29416`).
    fn choose_reaction(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let threat = self.cpu.script.threat;
        let table = long(program, program.at(REACTIONS) + 4 * u32::from(self.character.index))?;
        let list = follow(program, table, threat.into())?;
        let mut rows = list;
        if is_one_of(threat, SAVING) {
            let limit =
                byte(program, program.at(SAVING_HEALTH) + u32::from(world.rng.next() % 16))?;
            if self.health <= limit.into() {
                rows += 32;
            }
        }
        let which = u32::from(draw(program, world.rng, rows)?);
        let start = follow(program, list + 64, which)?;
        self.cpu.script.reaction = Reader::new(program, start)?;
        Ok(())
    }

    pub(super) fn follow_order(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        match self.cpu.script.order {
            Order::Wait => self.order_wait(world, opponent),
            Order::Walk => self.order_walk(world),
            Order::Approach => self.order_approach(world, opponent),
            Order::Crouch => {
                self.cpu.plan.crouches = self.cpu.script.values[0] == 0;
                Ok(Progress::Done)
            }
            Order::Jump => self.order_jump(world),
            Order::Attack | Order::Kick => self.order_attack(opponent),
            Order::Guard => self.order_guard(world, opponent),
        }
    }

    /// Somebody waits for too long near it, so it leaves the order to attack (`0x29B94`).
    pub(super) fn pounce_or(&mut self, progress: Progress) -> Progress {
        let script = &mut self.cpu.script;
        let pounces =
            !script.has_detour() && script.mode == Mode::Waiting && self.cpu.sight.pounces;
        if progress == Progress::Done || !pounces {
            return progress;
        }
        script.mode = Mode::Attacking;
        script.readers[1].next = 1;
        self.cpu.chances.save();
        self.cpu.sight.stop_waiting();
        Progress::Done
    }

    /// Waits for something (`0x289B0`).
    fn order_wait(&mut self, world: &mut World, opponent: &Fighter) -> Result<Progress, DataError> {
        const STEPS: u8 = 2;
        const PROJECTILE: u8 = 4;
        const HEIGHT: u8 = 6;
        const DISTANCE: u8 = 8;
        const RECOVERY: u8 = 10;
        let program = world.program;
        let [kind, value, ..] = self.cpu.script.values;
        let falls = opponent.last_y > opponent.y;
        let mut checks_height = true;
        if self.cpu.script.phase == 0 {
            self.cpu.plan.stop();
            self.cpu.script.phase = if kind < 0x80 {
                self.cpu.plan.steps = self.cpu.waits[usize::from(kind % 8)];
                STEPS
            } else if kind & 1 != 0 {
                self.cpu.plan.distance = value.into();
                self.cpu.plan.steps = draw(program, world.rng, program.at(DISTANCE_WAITS))?;
                DISTANCE
            } else if kind & 0x40 != 0 {
                self.cpu.plan.height = u16::from(value) + GROUND;
                // The first time, the original looks for the opponent where there is nothing.
                checks_height = false;
                HEIGHT
            } else if kind & 2 != 0 {
                RECOVERY
            } else if kind & 4 != 0 {
                self.cpu.plan.steps = draw(program, world.rng, program.at(RANDOM_WAITS))?;
                STEPS
            } else {
                PROJECTILE
            };
        }
        let steps = &mut self.cpu.plan.steps;
        let mut count = || {
            *steps = steps.wrapping_sub(1);
            *steps == 0
        };
        let ended = match self.cpu.script.phase {
            STEPS => count(),
            PROJECTILE => world.projectiles.of(self.player).is_none(),
            HEIGHT => {
                checks_height
                    && (!opponent.airborne
                        || falls && self.cpu.plan.height >= opponent.pixel_y() as u16)
            }
            DISTANCE => (world.distance as u16) < self.cpu.plan.distance || count(),
            _ => opponent.pose.boxes[..4] != [0; 4],
        };
        Ok(self.pounce_or(if ended { Progress::Done } else { Progress::Going }))
    }

    /// Walks a distance (`0x28B4A`).
    fn order_walk(&mut self, world: &mut World) -> Result<Progress, DataError> {
        let program = world.program;
        if self.cpu.script.phase == 0 {
            self.cpu.script.phase = 2;
            (self.cpu.plan.crouches, self.cpu.plan.jumps) = (false, false);
            let value = self.cpu.script.values[0];
            let to_right = (value & 0x80 != 0) != self.faces_right;
            let row = u32::from(value & 0xF);
            let distance = if value & 0x40 != 0 {
                draw(program, world.rng, program.at(RANDOM_WALKS) + 32 * row)?
            } else {
                byte(program, program.at(WALKS) + row)?
            };
            let distance = i16::from(distance as i8);
            self.cpu.plan.walk = to_right.into();
            self.cpu.plan.target = self.pixel_x() + if to_right { distance } else { -distance };
        }
        Ok(self.pounce_or(self.walk_on(world)))
    }

    /// Whether it cannot or does not have to walk any more.
    pub(super) fn walk_on(&self, world: &World) -> Progress {
        let plan = &self.cpu.plan;
        let arrives = (self.pixel_x() - plan.target + 4) as u16 <= 8;
        if arrives { Progress::Done } else { self.walk_until_stopped(world) }
    }

    pub(super) fn walk_until_stopped(&self, world: &World) -> Progress {
        let plan = &self.cpu.plan;
        let stops = match self.wall {
            Some(Wall::Left) => plan.walk == 0,
            Some(Wall::Right) => plan.walk == 1,
            None => false,
        };
        if world.contact.touching || stops { Progress::Done } else { Progress::Going }
    }

    /// Walks up to a distance from the opponent (`0x28D2E`).
    fn order_approach(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<Progress, DataError> {
        let program = world.program;
        if self.cpu.script.phase == 0 {
            self.cpu.script.phase = 2;
            (self.cpu.plan.crouches, self.cpu.plan.jumps) = (false, false);
            let [value, exact, ..] = self.cpu.script.values;
            let gap = if exact != 0 {
                exact.into()
            } else {
                let which = if value & 0x40 != 0 {
                    draw(
                        program,
                        world.rng,
                        program.at(RANDOM_GAPS) + 32 * u32::from(value & 0x3F),
                    )?
                } else {
                    value & 0x7F
                };
                word(program, program.at(GAPS) + 2 * u32::from(which & 0x7F))? as i16
            };
            self.cpu.plan.gap = if value & 0x80 != 0 { -gap } else { gap };
        }
        if *world.hold > 0 {
            world.contact.face(world.program, self, opponent);
        }
        let gap = opponent.character.half_width + self.cpu.plan.gap;
        self.cpu.plan.target =
            opponent.pixel_x() + if opponent.opponent_at_right { gap } else { -gap };
        self.cpu.plan.walk = (self.cpu.plan.target as u16 >= self.pixel_x() as u16).into();
        Ok(self.pounce_or(self.walk_on(world)))
    }

    /// Jumps, and maybe attacks in the air (`0x28F42`).
    fn order_jump(&mut self, world: &mut World) -> Result<Progress, DataError> {
        match self.cpu.script.phase {
            0 => self.cpu.script.phase = 2,
            2 => {
                if self.airborne {
                    self.cpu.script.phase = 4;
                }
                return Ok(Progress::Going);
            }
            _ if self.airborne || self.rests_after_drill(world.program) => {
                return Ok(Progress::Going);
            }
            _ => {
                self.cpu.plan.jumps = false;
                return Ok(Progress::Done);
            }
        }
        let [jump, attack, to_jumper, to_other] = self.cpu.script.values;
        let to_right = self.is_at_left_side();
        let plan = &mut self.cpu.plan;
        (plan.jumps, plan.crouches, plan.air_attack) = (true, false, false);
        plan.jump = jump & 0xF;
        plan.air_distances = (to_jumper.into(), to_other.into());
        plan.attack =
            Asked { to_right, near: false, variant: false, is_special: false, ..plan.attack };
        if jump & 0xF0 == 0
            || attack & 0x10 != 0 && !self.is_lucky(world, world.program.at(AIR_ATTACKS))?
        {
            return Ok(Progress::Going);
        }
        let plan = &mut self.cpu.plan;
        plan.air_attack = true;
        plan.attack.near = attack & 0x80 != 0;
        plan.attack.strength = attack & 0xF;
        plan.attack.variant = jump & 0x80 != 0;
        plan.attack.kind = if jump & 0x20 != 0 { 2 } else { 0 };
        Ok(Progress::Going)
    }

    fn is_at_left_side(&self) -> bool {
        self.pixel_x() <= LEFT_SIDE
    }

    /// Attacks (`0x2904C`, `0x2911A`).
    pub(super) fn order_attack(&mut self, opponent: &Fighter) -> Result<Progress, DataError> {
        if self.cpu.script.phase != 0 {
            let attacks = self.cpu.plan.attacks;
            return Ok(if attacks { Progress::Going } else { Progress::Done });
        }
        self.cpu.script.phase = 2;
        let to_right = self.is_at_left_side();
        let is_reacting = self.cpu.script.is_reacting;
        let [first, second, third, fourth] = self.cpu.script.values;
        let plan = &mut self.cpu.plan;
        plan.attacks = true;
        if !is_reacting && !self.cpu.follow_up.is_ready() && plan.copies_crouch {
            plan.crouches = opponent.pose.crouched;
        }
        let kick = self.cpu.script.order == Order::Kick;
        let mut attack = Asked {
            to_right,
            kind: if kick { 2 } else { 0 },
            near: first & 0x80 != 0,
            repeats: false,
            is_special: false,
            ..plan.attack
        };
        let value = first & 0x7F;
        if attack.near && !kick || value < 0x40 {
            attack.strength = value;
        } else if kick || value < 0x50 {
            attack.strength = value & 0xF;
            attack.repeats = true;
            attack.times = if kick { second } else { second.wrapping_sub(1) };
        } else {
            attack.is_special = true;
            attack.kind = value & 0xF;
            (attack.strength, attack.steps) = (second, third);
            attack.combination = fourth;
        }
        plan.attack = attack;
        Ok(Progress::Going)
    }

    /// Guards while there is something to guard against (`0x291BE`).
    fn order_guard(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<Progress, DataError> {
        const LOW: u8 = 1;
        let phase = self.cpu.script.phase;
        match phase {
            0 => {
                let value = self.cpu.script.values[0];
                self.cpu.plan.guards = true;
                self.cpu.plan.guards_long = value & 0x80 != 0;
                self.cpu.plan.guards_low = value & 0x7F != LOW;
                self.cpu.plan.starts_low = self.cpu.plan.guards_low;
                self.cpu.plan.flips = value & 0x7F == LOW
                    && self.character.style == crate::fight::fighter::Style::Vega;
                self.cpu.plan.guard_steps =
                    draw(world.program, world.rng, world.program.at(GUARD_STEPS))?;
                self.cpu.script.phase = 2;
                if !self.keeps_guarding(world, opponent) {
                    self.cpu.plan.guards = false;
                    self.cpu.script.phase = 4;
                }
                return Ok(Progress::Going);
            }
            2 if self.keeps_guarding(world, opponent) => return Ok(Progress::Going),
            _ => {}
        }
        (self.cpu.plan.guards, self.cpu.plan.flips) = (false, false);
        Ok(Progress::Done)
    }

    pub(super) fn keeps_guarding(&mut self, world: &World, opponent: &Fighter) -> bool {
        if !self.cpu.plan.guards_long {
            let from_projectile = if world.program.is_champion() {
                self.reacts_to_projectile(world.program)
            } else {
                is_one_of(self.cpu.script.threat, FROM_PROJECTILES)
            };
            let projectile = world.projectiles.of(opponent.player).filter(|_| from_projectile);
            if projectile.map_or(opponent.pose.ends_guard, |one| one.pose.ends_guard) {
                return false;
            }
        }
        if !self.cpu.plan.guards || !self.cpu.sight.is_threatened {
            return false;
        }
        if self.cpu.plan.flips {
            return true;
        }
        self.cpu.plan.guard_steps = self.cpu.plan.guard_steps.wrapping_sub(1);
        self.cpu.plan.guard_steps != 0
    }
}

/// The controls that only end the script of a reaction.
pub(super) fn is_only_for_scripts(control: u8) -> bool {
    matches!(
        control,
        control::START..=control::ATTACK_OR_WAIT
            | control::QUICK..=control::SLOW
            | control::MAYBE_ATTACK..=control::MAYBE_ATTACK_AND_BACK
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec::Vec;

    fn reader(script: &[u8]) -> (Program, Reader) {
        let program = Program::new(script.to_vec());
        let reader = Reader::new(&program, 0).unwrap();
        (program, reader)
    }

    #[test]
    fn a_skipped_part_ends_at_its_control_and_not_at_a_value_like_it() {
        const END: u8 = control::IF_NEAR + 2;
        let mut script: Vec<u8> = [0, control::IF_NEAR, 0x20].into();
        // A jump, two waits, one of them with another byte, and a control, all with that value.
        script.extend([8, END, END, END, END, 0, END, 0, 0x81, END, control::QUICK, END]);
        script.extend([control::IF, END, END, control::COPY_CROUCH, END, 6, 0]);
        let (program, mut reader) = reader(&script);
        assert_eq!(
            (reader.read(&program), reader.read(&program)),
            (Ok(control::IF_NEAR), Ok(0x20))
        );
        reader.skip_to(&program, END).unwrap();
        assert_eq!(Order::read(reader.read(&program).unwrap()), Some((Order::Crouch, 1)));
    }

    #[test]
    fn a_part_without_an_end_is_an_error() {
        let (program, mut reader) = reader(&[0, 6, 0, control::LAST + 1]);
        assert_eq!(reader.skip_to(&program, control::IF + 2), Err(DataError { address: 3 }));
        let (program, mut reader) = self::reader(&[0, 6, 0]);
        assert_eq!(reader.skip_to(&program, control::IF + 2), Err(DataError { address: 3 }));
    }

    #[test]
    fn a_cut_starts_the_order_again_unless_the_tier_changes() {
        let loaded = Script { is_loaded: true, phase: 4, keeps_place: true, ..Script::default() };
        let after = |again, tier| {
            let mut script = loaded.clone();
            script.go_on(again, tier);
            (script.is_loaded, script.phase, script.keeps_place)
        };
        assert_eq!(after(true, 0), (true, 0, true));
        assert_eq!(after(true, 1), (false, 0, false));
        assert_eq!(after(false, 0), (false, 0, true));
    }

    #[test]
    fn a_reaction_goes_back_to_the_same_order() {
        let mut fighter = Fighter::ready(crate::fight::RYU, 100, true);
        let saved = Saved {
            order: Order::Approach,
            values: [1, 2, 3, 4],
            mode: Mode::Attacking,
            is_loaded: true,
        };
        let reaction =
            Script { saved, is_reacting: true, order: Order::Guard, ..Script::default() };
        fighter.cpu.script = reaction;
        fighter.cpu.plan.is_busy = true;
        fighter.end_reaction();
        let script = &fighter.cpu.script;
        assert_eq!((script.order, script.values), (Order::Approach, [1, 2, 3, 4]));
        assert_eq!((script.mode, script.is_loaded), (Mode::Attacking, true));
        assert!(!script.is_reacting && !fighter.cpu.plan.is_busy);
    }
}
