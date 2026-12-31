//! Who hits whom, and what it does to them.

use super::glow::glows;
use super::{
    Fight, Player, Random, View,
    effects::{self, Effect, Outcome, Seen},
    hold::Link,
    hurt::Hurt,
    player::Action,
    special::Special,
};
use crate::training::Need;
use crate::{
    DataError,
    alpha::{
        character::{Area, Style, byte, word},
        hud::won,
        score,
        secret::Secret,
        sound::common,
    },
    rom::Memory,
};

/// The health that everybody starts with.
pub const HEALTH: i16 = 0x90;
/// How many blows are counted.
pub(super) const LARGEST_COMBO: u8 = 99;
/// With it, somebody who is hit has guarded.
pub const GUARDED: u8 = 0xFF;

/// Damage for each strength, and how much is added to it at random (`0x240EA`).
const DAMAGE: u32 = 0xC_3B3A;
const DAMAGE_LUCK: u32 = 0xC_4B3A;

/// Defense of each character (`0x2424A`): the usual one, two more that depend on the luck, and the health below which each
/// of these counts.
const DEFENSE: u32 = 0xC_4F3A;
const DEFENSE_LUCK: [u32; 2] = [0xC_573A, 0xC_5B3A];
const DEFENSE_HEALTH: [u32; 2] = [0xC_5F3A, 0xC_5F5A];
/// What is left of each damage with each defense. With a negative one, it is what is added.
const LESS: u32 = 0xC_605A;
const MORE: u32 = 0xC_70DA;
/// How much better the defense is after each blow of a combo.
const COMBO: u32 = 0x2_53B8;
/// What a blow takes from the guard (`0x239A8`).
const GUARD_IN_AIR_OR_LOW: u32 = 0xC_7BDA;
const GUARD_STANDING: u32 = 0xC_7CDA;
const GUARD_SPECIAL: u32 = 0xC_77DA;
const GUARD_ATTACK: u32 = 0xC_5F9A;
const GUARD_LUCK_GROUP: u32 = 0xC_5FBA;
const GUARD_LUCK: u32 = 0xC_5FDA;
const GUARD_DEFENSE: u32 = 0xC_5F7A;
const GUARD_HEIGHT: u32 = Memory::encrypted(0x2_3B02);
/// For the style that adds or takes some damage (`0x241B8`).
const STYLE_DAMAGE: u32 = Memory::encrypted(0x2_41B8);
/// For how many steps another blow can follow one that hits (`0x25204`).
const LINKS: u32 = Memory::encrypted(0x2_5204);
/// Which of two blows wins when both touch.
const PRIORITY: u32 = 0x2_53A8;

fn signed(program: &Memory, address: u32) -> Result<i8, DataError> {
    Ok(byte(program, address)? as i8)
}

/// What an attack does when it hits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Strike {
    /// Where it hits.
    pub area: Area,
    /// With the top bit, it cannot be the last one.
    damage: u8,
    push: u8,
    /// How it throws who falls.
    throw: u8,
    /// To which side.
    side: u8,
    stun: u8,
    reaction: u8,
    /// To tell it from the others of the same move.
    number: u8,
    /// How long both of them stop.
    stop: u8,
    meter: u8,
    /// It also hurts who guards.
    pub(super) hurts_guard: bool,
    strength: u8,
    /// One bit is for those that cannot be guarded standing, the next one crouched, and the next one in the air.
    height: u8,
    luck: u8,
    priority: u8,
    guard_damage: u8,
    /// How many times who falls can bounce.
    bounces: u8,
    combo: u8,
    /// What is seen instead of the stage for a while if it is the last one, and to which side.
    finish: u8,
    /// Which kind of victory it is.
    victory: u8,
    pub(super) seen: Seen,
}

impl Strike {
    /// Bytes of one of them.
    pub const BYTES: u32 = 0x20;

    /// What it gives to the score.
    pub(super) fn points(&self, program: &Memory, is_classic: bool) -> Result<u32, DataError> {
        score::of_blow(program, self.damage, is_classic)
    }

    /// Reads the one that is at an address.
    /// How it has to be guarded.
    pub(super) fn need(&self) -> Need {
        if self.height & 1 != 0 {
            Need::Crouching
        } else if self.height & 2 != 0 {
            Need::Standing
        } else {
            Need::Any
        }
    }

    pub(in crate::alpha) fn read(program: &Memory, address: u32) -> Result<Self, DataError> {
        let bytes: [u8; Self::BYTES as usize] =
            program.bytes(address).ok_or(DataError { address })?;
        Ok(Self {
            area: Area::read(program, address)?,
            damage: bytes[8],
            push: bytes[9],
            throw: bytes[0xA],
            side: bytes[0xB],
            stun: bytes[0xC],
            reaction: bytes[0xD],
            number: bytes[0xE],
            stop: bytes[0x10],
            meter: bytes[0x11],
            hurts_guard: bytes[0x12] != 0,
            strength: bytes[0x13],
            height: bytes[0x15],
            luck: bytes[0x18],
            priority: bytes[0x19],
            guard_damage: bytes[0x1A],
            bounces: bytes[0x1C],
            combo: bytes[0x1D],
            finish: bytes[0x17],
            victory: bytes[0x16],
            seen: Seen::new(&bytes),
        })
    }

    /// What is seen for a while when somebody loses with it (`0x23F74`).
    pub(super) fn covers(&self, is_free: bool, looks_right: bool) -> Option<u8> {
        const FREE: u8 = 10;
        /// With this bit, it depends on where they look.
        const TURNS: u8 = 0x80;
        match self.finish {
            _ if is_free => Some(FREE - 1),
            0 => None,
            kind if kind & TURNS != 0 => {
                Some(((kind & !TURNS) ^ u8::from(!looks_right)).wrapping_sub(1))
            }
            kind => Some(kind - 1),
        }
    }

    /// How somebody has won with it, for the bars (`0x23FB6`).
    pub(super) fn wins(&self, by: &Player, is_free: bool) -> u8 {
        /// A super combo, and what is more than all of them.
        const SUPER: u8 = 7;
        const MOST: u8 = 9;
        let kind = match (self.victory, by.character.style) {
            _ if is_free => won::FREE,
            (SUPER | MOST.., Style::X) => won::SUPER_X,
            (SUPER, _) => won::SUPER + by.last_strength / 2,
            (kind, _) => kind,
        };
        if by.health == HEALTH { kind | won::PERFECT } else { kind }
    }

    /// With it nobody loses.
    pub(super) fn cannot_win(&self) -> bool {
        self.damage & 0x80 != 0
    }

    /// Whether somebody whose frame guards in this way can stop it (`0x23E26`).
    fn is_stopped_by(&self, guard: u8) -> bool {
        match guard {
            1..=3 => self.height >> (guard - 1) & 1 == 0,
            5 => self.height & 1 == 0,
            6 => self.height & 2 == 0,
            4 | 7..=9 => false,
            _ => (guard as i8) > 0,
        }
    }
}

impl Strike {
    /// How they take the last one (`0x236D0`).
    pub(super) fn finish(self, to: &mut Player, is_guarded: bool) {
        let harm = &mut to.harm;
        to.action = Action::Hurt(Hurt::Start);
        if is_guarded && !to.is_in_air {
            // Without going slowly (`0x23768`).
            to.was_beaten = true;
            harm.is_counter = false;
            harm.reaction = if to.is_low { 0xB } else { 5 };
            return;
        }
        match self.reaction {
            0..=0x11 => harm.fall(0xD),
            0x13..=0x15 => harm.fall(0x15),
            0x16..=0x18 => harm.fall(0x18),
            kind @ (0x1E | 0x20) => to.fall_on_floor(kind),
            kind => harm.fall(kind),
        }
    }

    /// How it throws somebody who was held (`0x2E7F2`).
    pub(super) fn throw(self, by: &Player, to: &mut Player, view: &View) {
        to.harm.throw = self.throw;
        to.harm.push = self.push;
        to.harm.reaction = self.reaction;
        to.harm.bounces = self.bounces;
        to.harm.has_fallen |= self.hurts_guard;
        to.harm.to_right = self.goes_right(by.source(), to, view);
        to.is_upside_down = false;
    }

    /// To which side they go (`0x23C8E`).
    fn goes_right(&self, by: Source, to: &Player, view: &View) -> bool {
        const NEAR: i16 = 0xC0;
        match self.side {
            side if side & 0x80 != 0 => by.column < to.column(),
            2 => view.place(to.column()) <= NEAR,
            side => by.looks_right != (side != 0),
        }
    }

    /// `0x240EA`.
    pub(super) fn damage_before_defense(
        self,
        program: &Memory,
        [by, to]: [&Player; 2],
        (fixed, is_shot, is_shadow): (u8, bool, bool),
        random: &mut Random,
    ) -> Result<u8, DataError> {
        const LARGEST: u8 = 0x7F;
        /// Of what the frame does: it cannot hit any more.
        const IS_DONE: u8 = 0x80;
        let mut damage = if fixed == 0 { self.damage } else { fixed };
        if damage == 0 && !by.is(Secret::Classic) {
            return Ok(0);
        }
        if damage & 0x80 == 0 {
            let change = byte(program, STYLE_DAMAGE + u32::from(damage))?;
            damage = match by.character.style {
                Style::A => damage,
                Style::V => damage.saturating_sub(change).max(1),
                Style::X if self.strength == 2 => damage,
                Style::X => (damage + change).min(LARGEST),
            };
        }
        if by.is(Secret::Classic) {
            damage = (damage.wrapping_sub(1) as i8).max(1) as u8;
        }
        // The images of style V hit half as much (`0x24238`).
        if is_shadow {
            damage >>= 1;
        }
        damage &= LARGEST;
        if damage != 0 {
            damage = byte(program, DAMAGE + 0x20 * u32::from(damage) + by.level())?;
            if self.strength == 2 {
                damage = damage / 2 + damage / 4;
            }
            let luck = random.pick(program, DAMAGE_LUCK + 0x20 * u32::from(self.luck))?;
            damage = damage.wrapping_add_signed(luck);
            damage = if (damage as i8) < 0 { 1 } else { damage.max(1) };
            if by.is(Secret::Mazi) {
                damage += damage / 2;
            }
        }
        // Some moves are weak against others, whoever does them.
        let frame = &to.animation.frame;
        let is_done = to.character.action(program, frame)?[3] & IS_DONE != 0;
        let how = if is_shot {
            0
        } else if to.is_attacking && by.doing.weakness != 0 && !is_done {
            by.doing.weakness
        } else {
            to.doing.weakness
        };
        Ok(match how {
            1 => damage.wrapping_mul(2),
            2 => damage + damage / 4,
            3 => damage + damage / 2,
            _ => damage,
        })
    }

    fn damage(
        self,
        program: &Memory,
        by: &Player,
        to: &mut Player,
        source: Source,
        random: &mut Random,
        is_guarded: bool,
    ) -> Result<i16, DataError> {
        if to.is_beaten() {
            return Ok(0);
        }
        let by_what = (source.damage, source.is_shot, source.is_shadow && !source.is_double);
        let mut damage = self.damage_before_defense(program, [by, to], by_what, random)?;
        if self.damage == 0 {
            return Ok(0);
        }
        if is_guarded {
            if !self.hurts_guard {
                return Ok(0);
            }
            // Less if both are of the styles that hit more.
            let style = |one: &Player| match one.character.style {
                Style::A => 0,
                Style::V => 1,
                Style::X => -1,
            };
            damage = match style(by) + style(to) {
                ..0 => damage.div_ceil(4),
                0 => damage.div_ceil(8),
                _ => damage.wrapping_add(0xF) / 16,
            }
            .max(1);
        }
        self.after_defense(program, by, to, random, damage)
    }

    /// `0x2424A`.
    pub(super) fn after_defense(
        self,
        program: &Memory,
        by: &Player,
        to: &mut Player,
        random: &mut Random,
        damage: u8,
    ) -> Result<i16, DataError> {
        const MUCH: i16 = 0x11;
        if damage == 0 {
            return Ok(0);
        }
        const LONGEST: u8 = 0x1F;
        const LARGEST: u8 = 0x7F;
        const STYLE_X: i8 = 4;
        const MAZI: i8 = 0x18;
        let index = u32::from(to.character.index);
        let mut defense = signed(program, DEFENSE + 0x20 * index + to.level())?;
        if to.character.style == Style::X {
            defense = defense.wrapping_sub(STYLE_X);
        }
        if to.is(Secret::Mazi) {
            defense = defense.wrapping_sub(MAZI);
        }
        // It is worse for who has much more health than the other.
        let ahead = to.health - by.health;
        if ahead >= MUCH {
            defense = defense.wrapping_sub((ahead >> 4 & 0x1F) as i8);
        }
        let combo = COMBO + 0x20 * u32::from(if to.harm.is_caught { 1 } else { self.combo });
        defense = defense.wrapping_add(signed(program, combo + u32::from(to.combo.min(LONGEST)))?);
        for (table, limit) in DEFENSE_LUCK.into_iter().zip(DEFENSE_HEALTH) {
            if i16::from(byte(program, limit + index)?) < to.health {
                break;
            }
            defense = defense.wrapping_add(random.pick(program, table + 0x20 * index)?);
        }
        let mut damage = less(program, damage, defense)?;
        // Who presses something in this very step takes less, unless the other one does it too. The last blow of
        // the fight also counts for who is thrown.
        if !to.last_was_counter && to.pressed != 0 && by.pressed == 0 {
            if to.glow.flash[0] != glows::GUARDS_WELL {
                to.glow.flash(glows::RESISTS, 4);
            }
            damage = take_part(
                damage,
                match to.combo {
                    0..=3 => 1,
                    4..=7 => 2,
                    8..=0xF => 3,
                    _ => 4,
                },
            );
        }
        Ok(damage.min(LARGEST).into())
    }
}

/// Where an attack comes from: a player, or a projectile of theirs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Source {
    pub(super) looks_right: bool,
    pub(super) column: i16,
    pub(super) is_shot: bool,
    /// If it is not zero, it is used and not that of the attack.
    pub(super) damage: u8,
    /// It hits frames that nothing else can hit.
    pub(super) hits_all: bool,
    /// It started with style V active, or is the shadow that goes after them then.
    pub(super) is_free: bool,
    pub(super) is_shadow: bool,
    /// It is a double of *Rose*, which pushes them, and its blows take as much as those of a projectile.
    pub(super) is_double: bool,
    /// Whose it is plays as in the first games.
    pub(super) is_classic: bool,
}

/// An attack that touches somebody, and how far the middle of it is from their head, body and legs.
#[derive(Clone, Copy)]
pub(super) struct Contact {
    strike: Strike,
    source: Source,
    distances: [u16; 3],
    /// The middle of those that touch most.
    at: [i16; 2],
}

/// The guard of a player, which breaks when it stops too much.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guard {
    /// How much it can take (`$24C`). It is less after breaking.
    pub size: u8,
    /// How much it has taken (`$24D`).
    pub used: u8,
    /// How much in a row (`$24F`), and with how many blows (`$297`).
    pub recent: u8,
    pub(super) blows: u8,
    /// The last one (`$29A`).
    pub(super) last: u8,
    /// How fast it comes back (`$26D`), and what is left for it (`$24B`).
    pub speed: u8,
    pub(super) wait: u8,
    /// The longest that it waits (`$278`).
    pub(super) longest_wait: u8,
    /// While it is broken they cannot do anything (`$24E`).
    pub broken: u8,
    /// How many times it has broken (`$299`).
    pub(super) breaks: u8,
}

impl Guard {
    /// Before the fight.
    pub(super) fn new(size: u8) -> Self {
        const SPEED: u8 = 8;
        const WAIT: u8 = 0x1E;
        Self {
            size,
            used: 0,
            recent: 0,
            blows: 0,
            last: 0,
            speed: SPEED,
            wait: 0,
            longest_wait: WAIT,
            broken: 0,
            breaks: 0,
        }
    }

    /// Comes back with the time (`0x27E10`).
    pub(super) fn recover(&mut self, program: &Memory) -> Result<(), DataError> {
        const WAITS: u32 = 0xC_815A;
        const LARGEST: u8 = 0x20;
        if self.wait == 0 {
            return Ok(());
        }
        self.wait -= 1;
        if self.wait != 0 || self.used == 0 {
            return Ok(());
        }
        self.used -= 1;
        let left = self.size.wrapping_sub(self.used);
        self.wait = self.longest_wait;
        if left < LARGEST {
            let wait = byte(program, WAITS + 0x20 * u32::from(self.speed) + u32::from(left))?;
            self.wait = self.wait.min(wait);
        }
        Ok(())
    }
}

/// How dizzy a player is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stun {
    /// `$2CC`.
    pub amount: u8,
    /// With this much they cannot stand (`$2CD`).
    pub limit: u8,
    /// They are, or will be when they stand up (`$2CE`).
    pub is_dizzy: bool,
    /// What is left for it to go away (`$2CB`).
    pub(super) wait: u8,
}

impl Stun {
    pub(super) const WAIT: u8 = 0xB4;
    pub(super) const MORE: u8 = 5;

    /// What a blow makes (`0x23C30`).
    pub(super) fn take(&mut self, strike: Strike, is_counter: bool) {
        self.amount = self.amount.wrapping_add(if is_counter {
            strike.stun + strike.stun / 4
        } else {
            strike.stun
        });
        if self.amount >= self.limit {
            *self = Self { amount: 0, limit: self.limit + Self::MORE, is_dizzy: true, wait: 0 };
        }
    }
}

impl Fight {
    /// Looks for the attacks that touch the other one, and applies them (`0x22DAE`).
    pub(super) fn hit(&mut self, program: &Memory) -> Result<(), DataError> {
        // Those of each player go first against those of the other one.
        self.shots.meet(program, &mut self.players, &self.view)?;
        // If both of the others touch the first one, only the last one counts.
        let (mut by_first, mut by_others, mut last) = ([None; 2], None, 0);
        for (foe, by_first) in self.players.foes().zip(&mut by_first) {
            self.players.swap_for(foe);
            let [first, second] = self.players.lone_first();
            *by_first = first.touches(program, second)?;
            if let Some(contact) = second.touches(program, first)? {
                (by_others, last) = (Some(contact), foe);
            }
            self.players.swap_for(foe);
        }
        for (foe, by_first) in self.players.foes().zip(by_first) {
            self.players.tell_company();
            self.players.swap_for(foe);
            self.settle(program, by_first, by_others, foe == last)?;
            self.players.swap_for(foe);
            self.players.share_meter();
        }
        // Then the projectiles, those of the first player first. Nobody is touched twice in a step.
        let alone = self.players.alone();
        let mut is_free = [by_others.is_none(); 3];
        for (foe, by_first) in self.players.foes().zip(by_first) {
            is_free[foe] = by_first.is_none();
        }
        let Self { players, random, view, shots, .. } = self;
        for team in 0..2 {
            for shot in shots.of(team) {
                // It can touch both of those who are together.
                let Some((strike, source)) = shot.attack(program, view)? else { continue };
                for who in 0..players.count() {
                    if players.side_of(who) == team || !is_free[who] {
                        continue;
                    }
                    let center = shot.center(&strike.area);
                    let to = &players[who];
                    let Some(contact) = to.is_touched(program, strike, source, center)? else {
                        continue;
                    };
                    is_free[who] = false;
                    players.tell_company();
                    let foe = if who == alone { shot.owner.into() } else { who };
                    players.swap_hits_for(foe);
                    let [first, second] = players.with(foe);
                    let [by, to] = if team == alone { [first, second] } else { [second, first] };
                    let is_avoided = contact.apply(program, by, to, random, view)?;
                    players.swap_hits_for(foe);
                    shot.has_touched(is_avoided);
                    players.share_meter();
                }
            }
        }
        Ok(())
    }

    /// What comes of the blows of two players that touch each other.
    fn settle(
        &mut self,
        program: &Memory,
        by_first: Option<Contact>,
        by_second: Option<Contact>,
        is_by_second: bool,
    ) -> Result<(), DataError> {
        let are_classic = self.players.lone_first().map(|one| one.is(Secret::Classic));
        let (goes_first, goes_second) = match (by_first, by_second) {
            // Who plays that way always loses against who does not.
            (Some(_), Some(_)) if are_classic[0] != are_classic[1] => {
                (are_classic[1], are_classic[0])
            }
            (Some(a), Some(b)) => match self.random.winner(program, a.strike, b.strike)? {
                None => (true, true),
                Some(is_first) => (is_first, !is_first),
            },
            _ => (true, true),
        };
        // When it does not matter which one is better, the original does not look at who touches.
        let is_draw = by_first.is_some() && goes_first && goes_second;
        if goes_first != goes_second {
            let [first, second] = self.players.lone_first();
            let glow = &mut if goes_second { second } else { first }.glow;
            glow.flash(glows::WINS, 6);
            glow.trembles = 0xC;
        }
        let Self { players, random, view, effects, .. } = self;
        // The blows of friends go first.
        let are_friends = players.are_friends;
        let [first, second] = players.lone_first();
        for is_first in [!are_friends, are_friends] {
            if is_first {
                if let Some(contact) = by_first.filter(|_| goes_first) {
                    contact.apply(program, first, second, random, view)?;
                    // What each blow makes comes before that of the next one.
                    effects.extend(&mut second.made);
                    effects.extend(&mut first.made);
                }
            } else if let Some(contact) =
                by_second.filter(|_| goes_second && (is_by_second || is_draw))
            {
                contact.apply(program, second, first, random, view)?;
                effects.extend(&mut first.made);
                effects.extend(&mut second.made);
            }
        }
        Ok(())
    }
}

impl Random {
    /// Which of two blows that touch at the same time wins, or none (`0x23130`).
    fn winner(
        &mut self,
        program: &Memory,
        first: Strike,
        second: Strike,
    ) -> Result<Option<bool>, DataError> {
        let [a, b] = [first.priority, second.priority];
        if a == b || a >> 4 != b >> 4 {
            return Ok(None);
        }
        let both = word(program, PRIORITY + 2 * u32::from(a.abs_diff(b)))?;
        let is_draw = both >> (self.roll() & 0xF) & 1 != 0;
        Ok((!is_draw).then_some(a & 0xF > b & 0xF))
    }

    /// One of the 32 bytes of a table.
    pub(super) fn pick(&mut self, program: &Memory, table: u32) -> Result<i8, DataError> {
        signed(program, table + u32::from(self.roll() & 0x1F))
    }
}

impl Player {
    /// What covers the stage because of how they have won (`0x810A8`), if it does. It comes before the light of the blow.
    pub(super) fn covers_stage(&self, program: &Memory) -> Result<Option<Effect>, DataError> {
        let Some(kind) = self.finish else { return Ok(None) };
        let option = effects::option_of(program, self.victory)?;
        Ok(Some(effects::burst(kind, self.looks_right, option)))
    }

    /// Whether their attack touches the other one (`0x22F54`).
    fn touches(&self, program: &Memory, other: &Self) -> Result<Option<Contact>, DataError> {
        let Some(strike) = self.character.strike(program, &self.animation.frame)? else {
            return Ok(None);
        };
        if strike.number == other.last_hit || self.doing.misses != 0 {
            return Ok(None);
        }
        let center = self.center(&strike.area);
        other.is_touched(program, strike, self.source(), center)
    }

    /// Where their own attacks come from.
    fn source(&self) -> Source {
        Source {
            looks_right: self.looks_right,
            column: self.column(),
            is_shot: false,
            damage: self.doing.damage,
            hits_all: self.doing.hits_all,
            is_free: self.doing.is_free,
            is_shadow: false,
            is_double: false,
            is_classic: self.is(Secret::Classic),
        }
    }

    /// Whether an attack touches them (`0x22F86`).
    pub(super) fn is_touched(
        &self,
        program: &Memory,
        strike: Strike,
        source: Source,
        center: [i16; 2],
    ) -> Result<Option<Contact>, DataError> {
        /// A frame that nothing can hit.
        const NEVER: u8 = 0xFF;
        let other = self;
        let frame = &other.animation.frame;
        if other.hold.link != Link::None
            || other.harm.safe != 0
            || other.harm.is_out
            || other.stun.is_dizzy
            || frame.boxes == 0
            || frame.guard == NEVER && !source.hits_all
        {
            return Ok(None);
        }
        let weak = other.boxes(program)?.weak;
        let distances = weak.map(|area| {
            area.and_then(|area| {
                let ways = Reaches {
                    is_shot: source.is_shot,
                    are_classic: [source.is_classic, other.is(Secret::Classic)],
                };
                reach((center, ways), &strike.area, other, &area)
            })
            .unwrap_or(u16::MAX)
        });
        let is_far = distances == [u16::MAX; 3];
        // Their head, their body or their legs.
        let [head, body, legs] = distances;
        let nearest = match (head < body, head < legs, body < legs) {
            (true, true, _) => 0,
            (false, _, true) => 1,
            _ => 2,
        };
        let theirs = weak[nearest].map_or(center, |area| other.center(&area));
        let middle = |a: i16, b: i16| (a.wrapping_sub(b) >> 1).wrapping_add(b);
        let at = [middle(center[0], theirs[0]), middle(center[1], theirs[1])];
        Ok((!is_far).then_some(Contact { strike, source, distances, at }))
    }

    /// Whether they come down with a blow, high enough and near of the other one.
    fn comes_down_on(&self, other: &Self) -> bool {
        const HIGH: i16 = 0x40;
        const NEAR: u16 = 0x50;
        !matches!(self.action, Action::Special { .. })
            && self.motion.y < 0
            && self.row().wrapping_sub(other.row()) >= HIGH
            && self.column().wrapping_sub(other.column()).unsigned_abs() < NEAR
    }

    /// How far an area of the other one is, if it touches one of this player.
    pub(super) fn reach(&self, area: &Area, other: &Self, theirs: &Area) -> Option<u16> {
        reach((self.center(area), Reaches::default()), area, other, theirs)
    }

    /// Adds to the meter of who hits or is hit (`0x2EF6C`).
    pub(super) fn earn(&mut self, points: u32) {
        if !self.is_alone() && !self.is_unscored {
            score::add(&mut self.score, points);
        }
    }

    /// The one that they were taking is over (`0x2F490`).
    pub(super) fn end_combo(&mut self) {
        self.ended_combo = self.ended_combo.max(core::mem::take(&mut self.combo));
    }

    pub(super) fn gain(&mut self, points: u8) {
        const LARGEST: u8 = 0x90;
        if points == 0 || self.ending.is_decided || self.is(Secret::Saikyo) {
            return;
        }
        let is_usual = self.character.style == Style::A && !self.has_whole_meter();
        let half = if is_usual { points } else { points + points / 2 } / 2;
        let before = self.meter;
        self.meter = (before + (half + half / 2).max(1)).min(LARGEST);
        if self.meter == LARGEST && before != LARGEST {
            self.say(common::FULL);
        }
    }

    /// Whether they have just pressed something, or how many steps ago if it was one or two.
    fn mashed(&self) -> Option<u8> {
        self.inputs.windows(2).position(|pair| pair[0] & !pair[1] != 0).map(|at| at as u8)
    }
}

impl Contact {
    /// Whether they avoid it, and if they are crouched then. Some frames say that they can (`0x2343C`).
    fn is_avoided(&self, by: &Player, to: &Player) -> Option<bool> {
        const STANDING: u8 = 5;
        const CROUCHED: u8 = 6;
        const MOST: u8 = 3;
        let (is_low, stopped) = match to.animation.frame.guard {
            STANDING => (false, 0b01),
            CROUCHED => (true, 0b11),
            _ => return None,
        };
        let can = to.character.style == Style::V
            && self.strike.height & stopped == 0
            && self.strike.number == 1
            && (self.source.is_shot || !by.is_in_air)
            && to.dodges < MOST;
        can.then_some(is_low)
    }

    /// The move that answers it, with its part, if they were waiting for it. Their frame says for which blows they
    /// wait (`0x2339C`).
    fn answer(&self, by: &Player, to: &Player) -> Option<(u8, u8)> {
        const SODOM: (u8, u8) = (0x16, 0);
        const KARIN: (u8, u8) = (0xA, 6);
        const CAMMY: (u8, u8) = (0x18, 6);
        const HARD: u8 = 2;
        const NOT_LOW: u8 = 0b10;
        if self.source.is_shot || by.looks_right == to.looks_right {
            return None;
        }
        let Strike { height, strength, .. } = self.strike;
        let [is_at_head, is_at_body, _] = self.distances.map(|one| one != u16::MAX);
        let (can, answer) = match to.animation.frame.guard {
            4 if by.is_in_air => (is_at_head && by.comes_down_on(to), SODOM),
            4 => (is_at_body && height & NOT_LOW != 0, SODOM),
            7 => (strength != HARD && !by.is_low, KARIN),
            8 => (strength != HARD && by.is_low, KARIN),
            9 => (is_at_head && strength == 0 && height & NOT_LOW != 0, CAMMY),
            _ => return None,
        };
        can.then_some(answer)
    }

    /// `0x23254`. Says whether they avoid it.
    pub(super) fn apply(
        self,
        program: &Memory,
        by: &mut Player,
        to: &mut Player,
        random: &mut Random,
        view: &View,
    ) -> Result<bool, DataError> {
        const LINK_WAIT: u8 = 0x5A;
        /// The last blow with style V active takes this from the meter (`0x23FA2`).
        const PRICE: u8 = 0x48;
        const GUARDED_WAITS: [u8; 2] = [0x78, 0x1E];
        /// Of what the frame does: it cannot hit any more.
        const IS_DONE: u8 = 0x80;
        const METER_OF_WHO_IS_HIT: u8 = 3;
        const CAUGHT: u8 = 3;
        let strike = self.strike;
        to.last_hit = strike.number & 0x7F;
        if let Some(is_low) = self.is_avoided(by, to) {
            // The original says it of the wrong one (`0x234CE`).
            if !self.source.is_shot {
                by.is_low = is_low;
            }
            to.harm.push = strike.push;
            to.action = Action::Dodge { is_low, is_going: false };
            return Ok(true);
        }
        if let Some((id, part)) = self.answer(by, to) {
            const KARIN: u8 = 0xA;
            to.action = Action::Special { special: Special { id, is_super: false }, part };
            to.is_attacking |= id == KARIN;
            if part == 0 {
                /// How long each one stops when it is a hold.
                const STOPS: [u8; 2] = [0x10, 0xC];
                [by.stop, to.stop] = STOPS;
                by.is_attacking = false;
                [by.doing.is_threat, to.doing.is_threat] = [false; 2];
            }
            return Ok(true);
        }
        if !self.source.is_shot {
            by.has_hit = true;
            by.links = byte(program, LINKS + u32::from(by.character.index))?;
        }
        to.stun.wait = Stun::WAIT;
        to.stun.is_dizzy = false;
        to.guard.wait = LINK_WAIT;
        let is_done = to.character.action(program, &to.animation.frame)?[3] & IS_DONE != 0;
        to.goes_through = false;
        let harm = &mut to.harm;
        harm.was_held = false;
        harm.is_by_shot = self.source.is_shot && !self.source.is_shadow;
        // It is also for who threw it (`0x23E96`).
        by.harm.is_by_shot |= harm.is_by_shot;
        harm.is_caught |= self.source.is_free;
        harm.bounces = strike.bounces;
        harm.throw = strike.throw;
        harm.push = if self.source.is_shadow && !self.source.is_double { 0 } else { strike.push };
        harm.is_counter = !harm.is_caught && !harm.is_thrown && to.is_attacking && !is_done;
        harm.case = match (harm.is_caught, harm.is_thrown) {
            (true, _) => CAUGHT,
            (false, true) => 2,
            (false, false) => harm.is_counter.into(),
        };
        by.last_was_counter = harm.is_counter;
        to.last_was_counter = harm.is_counter;
        to.action = Action::Hurt(Hurt::Start);

        let guard = to.animation.frame.guard;
        let is_guarded = to.guard.broken == 0 && strike.is_stopped_by(guard);
        let mut is_strong_counter = false;
        let mut breaks = false;
        if is_guarded {
            to.harm.reaction = GUARDED;
            [to.guard.wait, to.guard.longest_wait] = GUARDED_WAITS;
            breaks = self.wear(program, by, to, random)?;
        } else {
            is_strong_counter = self.react(by, to);
        }
        to.harm.to_right = strike.goes_right(self.source, to, view);
        by.gain(strike.meter >> u8::from(is_guarded));
        if !is_guarded {
            to.gain(METER_OF_WHO_IS_HIT);
        }

        let damage = strike.damage(program, by, to, self.source, random, is_guarded)?;
        if !is_guarded {
            by.earn(strike.points(program, by.is(Secret::Classic))?);
        }
        let was_beaten = to.is_beaten();
        if !by.ending.is_near() {
            to.lose(strike, damage);
        }
        if to.is_beaten() && !was_beaten {
            breaks = false;
            strike.finish(to, is_guarded);
            if is_guarded {
                // It counts as any other one (`0x23588`).
                to.combo = (to.combo + 1).min(LARGEST_COMBO);
            }
            if !to.has_company {
                by.finish = strike.covers(self.source.is_free, self.source.looks_right);
                by.has_decided = true;
                by.victory = strike.wins(by, self.source.is_free);
                if is_guarded {
                    by.victory |= won::COVERED;
                }
                to.made.extend(by.covers_stage(program)?);
                if self.source.is_free {
                    by.meter = by.meter.saturating_sub(PRICE);
                }
            }
        }
        const LONGER: u8 = 0x10;
        const LONGEST: u8 = 0x1E;
        // With style V active both stop for half of it, but projectiles do not stop anybody.
        let is_caught = to.harm.is_caught && !breaks;
        let stop = match strike.stop {
            stop if stop & 0x80 != 0 => 0,
            stop if breaks => stop.max(LONGER),
            stop if is_caught => stop / 2,
            stop => stop,
        };
        let longer = if is_strong_counter && !breaks { LONGER } else { 0 };
        let last = |stop: u8| if longer == 0 { stop } else { (stop + longer).min(LONGEST) };
        to.stop = match strike.stop & 0x80 {
            0 if self.source.is_shadow => to.stop,
            0 if is_caught && self.source.is_shot => last(to.stop),
            0 => last(stop),
            _ => 0,
        };
        let stop = if stop == 0 && strike.stop & 0x80 != 0 { 0 } else { last(stop) };
        if !self.source.is_shot {
            by.was_guarded = is_guarded;
            by.stop = stop;
        }
        let outcome = Outcome {
            // The last one is seen as if nothing had stopped it.
            is_guarded: is_guarded && !to.is_beaten(),
            breaks,
            is_counter: to.harm.is_counter,
            is_strong: is_strong_counter || to.is_beaten(),
        };
        to.made.push(effects::hit(&strike, by, to, self.at, outcome));
        Ok(false)
    }

    /// How who does not guard takes it (`0x23588`). Says whether it stopped another blow so hard that they fall.
    fn react(self, by: &Player, to: &mut Player) -> bool {
        let strike = self.strike;
        to.combo = (to.combo + 1).min(LARGEST_COMBO);
        to.harm.cannot_recover = true;
        if !to.harm.is_caught && !to.is_beaten() {
            to.stun.take(strike, to.harm.is_counter);
        }
        if to.harm.wall == 2 {
            to.harm.wall = 3;
        }
        let is_in_air = to.is_in_air || to.stun.is_dizzy;
        let kind = strike.reaction;
        let is_from_air = by.is_in_air && !self.source.is_shot;
        let is_soft_from_air = is_from_air && to.harm.is_counter;
        let harm = &mut to.harm;
        let mut is_strong_counter = false;
        // The strength, from 0 to 2, and whether it goes to the body.
        let mut take = |strength: u8, is_body: bool| {
            let strength = match strength {
                2 if is_soft_from_air => 1,
                2 if harm.is_counter => {
                    is_strong_counter = true;
                    harm.has_fallen = true;
                    harm.reaction = 0xD;
                    return;
                }
                strength => strength,
            };
            harm.reaction = strength
                + if to.is_low {
                    9
                } else if is_body {
                    6
                } else {
                    3
                };
            if is_from_air && harm.push < 3 {
                harm.push = 0;
            }
        };
        match kind {
            0..=2 if !is_in_air => take(kind, self.distances[0] >= self.distances[1]),
            3..=5 if !is_in_air => take(kind - 3, false),
            6..=8 if !is_in_air => take(kind - 6, true),
            0x1F if !is_in_air => take(2, false),
            9..=0xB if !is_in_air => harm.reaction = kind,
            0..=0xC if is_in_air => {
                let is_light = !harm.has_fallen
                    && !to.stun.is_dizzy
                    && strike.strength == 0
                    && !harm.is_counter;
                harm.reaction = if is_light { 0xC } else { 0xD };
                harm.has_fallen |= !is_light;
            }
            0x10 | 0x11 if !is_in_air => {
                to.is_low = false;
                harm.reaction = if kind == 0x10 { 5 } else { 8 } - u8::from(harm.is_counter);
            }
            0x13 | 0x14 | 0x16 | 0x17 if !is_in_air => harm.reaction = kind,
            0xD..=0x11 => harm.fall(if is_in_air || kind == 0xD { 0xD } else { kind }),
            0xC | 0x1D if is_in_air || kind == 0xC => harm.fall(0xD),
            0x13..=0x15 => harm.fall(0x15),
            0x16..=0x18 => harm.fall(0x18),
            0x1E | 0x20 => to.fall_on_floor(kind),
            _ => harm.fall(kind),
        }
        is_strong_counter
    }

    /// What the guard loses. Says whether it breaks (`0x239A8`).
    fn wear(
        self,
        program: &Memory,
        by: &Player,
        to: &mut Player,
        random: &mut Random,
    ) -> Result<bool, DataError> {
        const SAFE: u8 = 1;
        let strike = self.strike;
        if by.is_of_three || to.is(Secret::Saikyo) {
            return Ok(false);
        }
        let mut worn = match strike.guard_damage {
            0 => strike.damage,
            other => other,
        } & 0x7F;
        if self.source.is_shot {
            worn /= 2;
        }
        let from = |table: u32, worn: u8| byte(program, table + u32::from(worn));
        worn = match strike.strength {
            0 if by.is_in_air => worn / 2,
            0 if by.is_low => from(GUARD_IN_AIR_OR_LOW, worn)?,
            0 => from(GUARD_STANDING, worn)?,
            2 => from(GUARD_SPECIAL, worn - worn / 4)?,
            _ => from(GUARD_SPECIAL, worn)?,
        };
        // Some characters are stronger, and there is some luck.
        let attack = u32::from(by.character.index);
        let strong = signed(program, GUARD_ATTACK + attack)?;
        let change =
            byte(program, MORE + 0x80 * u32::from(strong.unsigned_abs()) + u32::from(worn))?;
        worn = if strong < 0 { worn.wrapping_sub(change) } else { worn.wrapping_add(change) };
        let group = u32::from(byte(program, GUARD_LUCK_GROUP + attack)?);
        worn = worn.wrapping_add_signed(random.pick(program, GUARD_LUCK + 0x20 * group)?);
        if worn as i8 <= 0 {
            worn = 1;
        }
        let height = 4 * u32::from(strike.height) + u32::from(to.animation.frame.guard);
        worn = worn.wrapping_add(match byte(program, GUARD_HEIGHT + height)? {
            0 => 0,
            2 => worn / 4,
            _ => worn / 2,
        });
        // The more they guard, the better they do it.
        let mut defense = signed(program, GUARD_DEFENSE + u32::from(to.character.index))?;
        const CODY: u8 = 27;
        if to.character.index == CODY && to.character.style == Style::V {
            defense = defense.wrapping_sub(0x10);
        }
        defense = defense.wrapping_add((to.guard.blows << 2) as i8);
        let change = byte(
            program,
            MORE + 0x80 * u32::from(defense.unsigned_abs().min(0x20)) + u32::from(worn),
        )?;
        worn = if defense < 0 { worn.wrapping_add(change) } else { worn.wrapping_sub(change) };
        if by.mashed() != Some(0)
            && let Some(ago) = to.mashed()
        {
            to.glow.flash(glows::GUARDS_WELL, 4);
            let last = to.guard.blows.saturating_add(ago);
            worn = take_part(
                worn,
                match last {
                    _ if to.guard.blows >= 0x10 => 5,
                    0..=3 => 1,
                    4..=7 => 2,
                    8..=0xF => 3,
                    _ => 4,
                },
            );
        }
        let worn = worn.max(1);
        let guard = &mut to.guard;
        guard.last = worn;
        guard.used = guard.used.wrapping_add(worn);
        guard.recent = guard.recent.wrapping_add(worn);
        let breaks = guard.size < guard.used;
        if breaks {
            to.breaks_guard = true;
            to.harm.safe = SAFE;
        }
        Ok(breaks)
    }
}

/// How the areas of a blow are measured.
#[derive(Debug, Clone, Copy, Default)]
struct Reaches {
    is_shot: bool,
    /// Who hits, and who is hit.
    are_classic: [bool; 2],
}

/// How far an area is from one of a player, if it touches it. That of a projectile has to go in a bit more (`0x246FA`).
fn reach(
    (center, ways): ([i16; 2], Reaches),
    area: &Area,
    other: &Player,
    theirs: &Area,
) -> Option<u16> {
    /// How much less those of a projectile reach.
    const NARROWER: u16 = 2;
    let [x, y] = center;
    const CLASSIC: u16 = 4;
    let shorter = |size: u16| (size as i16).wrapping_sub(CLASSIC as i16).max(1) as u16;
    let ([width, height], more) = match ways {
        Reaches { are_classic: [true, is_classic], .. } => {
            let more = if is_classic { CLASSIC } else { 0 };
            ([shorter(area.width), shorter(area.height)], [more; 2])
        }
        Reaches { is_shot: false, are_classic: [_, true] } => {
            ([area.width, area.height], [0, CLASSIC])
        }
        _ => ([area.width, area.height], [0; 2]),
    };
    let width = width.wrapping_add(theirs.width).wrapping_add(more[0]);
    let height = height.wrapping_add(theirs.height).wrapping_add(more[1]);
    let is_narrower = ways.is_shot && !ways.are_classic[0];
    let [other_x, other_y] = other.center(theirs);
    let across = other_x.wrapping_sub(x).unsigned_abs();
    let up = other_y.wrapping_sub(y).unsigned_abs();
    (across <= if is_narrower { width.saturating_sub(NARROWER) } else { width } && up <= height)
        .then(|| across.wrapping_add(up))
}

/// Takes a half of something, or less: `0x24424`.
fn take_part(from: u8, shift: u8) -> u8 {
    from - (from >> shift)
}

/// What is left of a damage with a defense, or what is with a negative one.
fn less(program: &Memory, damage: u8, defense: i8) -> Result<u8, DataError> {
    let at = |table: u32, row: u8| table + 0x80 * u32::from(row) + u32::from(damage);
    if defense < 0 {
        let more = byte(program, at(MORE, defense.unsigned_abs() & 0x7F))?;
        Ok(more.wrapping_add(damage))
    } else {
        byte(program, at(LESS, (defense as u8).min(0x20)))
    }
}
