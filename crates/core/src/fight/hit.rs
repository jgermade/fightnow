//! Hits: which boxes touch, the damage and what they cause (`0x7D29A`).

use super::{
    BISON, Effect, Fighter, Projectile, State,
    bosses::Stomp,
    effects,
    effects::Hit,
    fighter::{Impact, Style},
    score, verdict, word,
};
use crate::{
    DataError,
    animation::Pose,
    boxes::{AttackEffect, BoxKind, BoxTable, CollisionBox},
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
    training::Need,
};

/// Damage of each attack, 32 bytes per attack: one per level.
const DAMAGE: Table = Table(0x9_9E2A);
/// Damage that depends on the health of the opponent: 16 bytes per attack.
const RELATIVE_DAMAGE: Table = Table(0x9_A06C);
/// First attack with it.
const RELATIVE: u8 = 0x20;
/// Defense of each player, or of each character, 32 bytes each: one per level.
const DEFENSE: Table = Table(0x9_9CAA);
/// Random changes of the damage, in groups of 32.
const SPREAD: Table = Table(0x9_37EC);
/// Damage of a throw (`0x3158`): nothing in it is random.
pub(super) fn throw_damage(
    program: &Program,
    attack: u8,
    level: u8,
    health: i16,
) -> Result<i16, DataError> {
    let damage = if attack < RELATIVE {
        i16::from(
            byte(program, program.at(DAMAGE) + 32 * u32::from(attack) + u32::from(level))? as i8
        )
    } else {
        relative_damage(program, attack, health as u16, health)?
    };
    spare(program, damage, health)
}

/// Mark of the pose of M. Bison that pulls the opponent.
const PULLS: u8 = 0x17;
/// Mark of the poses of the hurricane kick of Ryu that send away, in *Champion Edition*.
const HURRICANE_RISES: u8 = 0x4F;

/// Steps after an electric shock, or a hit like it, without another one.
const SHOCK_WAIT: u8 = 18;
/// Reaction to many kicks of *Super Street Fighter II*, and the same for it.
const MANY: u8 = 0x2C;
const MANY_WAIT: u8 = 10;
/// Pause of a hit for both players.
pub(super) const HITSTOP: u8 = 14;
/// Reduces the damage when there is little health left.
const LAST_HEALTH: Table = Table(0x9_390C);
/// Which guards stop each attack.
const GUARDS: Table = Table(0x7_D95A);
/// Bits that say when the game favors a player.
const LUCK: Table = Table(0x9_9886);

/// Reactions that this module chooses.
pub(super) mod reaction {
    /// Blocked, standing.
    pub const GUARD: u8 = 6;
    /// Blocked, crouching.
    pub const GUARD_LOW: u8 = 8;
    pub const CROUCHED: u8 = 0x0A;
    pub const LOW: u8 = 0x0C;
    pub const KNOCKDOWN: u8 = 0x0E;
    pub const AIR: u8 = 0x10;
    /// Falls and gets up dizzy, or falls after a strong hit in the air.
    pub const TUMBLE: u8 = 0x12;
    /// While Zangief turns.
    pub const LARIAT: u8 = 0x14;
    /// By one of many slaps.
    pub const SLAPPED: u8 = 0x16;
    /// Falls in flames.
    pub const BURNED: u8 = 0x18;
    /// Electrocuted.
    pub const SHOCKED: u8 = 0x1A;
    /// Falls after a flash kick.
    pub const LAUNCHED: u8 = 0x1C;
    /// The same, but towards who hits. Only in *Champion Edition*.
    pub const DRAWN: u8 = 0x1E;
    pub const HURRICANE: u8 = 0x20;
    /// Falls in blue flames, by the psycho crusher.
    pub const CRUSHED: u8 = 0x22;
    /// They only say what the attack was. By the stomp of M. Bison.
    pub const STOMPED: u8 = 0x24;
    /// By a kick that slides.
    pub const SWEPT: u8 = 0x26;
}

fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

/// Draws two numbers that, very rarely, favor a player (`0x2BB8`): a button gives a special
/// move, or a hit is blocked on its own. *Champion Edition* favors nobody (`0x30D0` there).
pub(super) fn lucky(program: &Program, rng: &mut Rng) -> Result<bool, DataError> {
    if program.is_champion() {
        return Ok(false);
    }
    let bits = byte(program, program.at(LUCK) + u32::from(rng.next() % 64))?;
    Ok(bits >> (rng.next() % 8) & 1 != 0)
}

/// Where the boxes of something are.
#[derive(Debug, Clone, Copy)]
pub(super) struct Anchor {
    pub x: i16,
    pub y: i16,
    pub faces_right: bool,
}

fn center((at, own): (Anchor, CollisionBox)) -> (i16, i16) {
    (at.x + if at.faces_right { -own.x } else { own.x }, at.y + own.y)
}

/// How much two boxes overlap in each direction, if they touch.
pub(super) fn overlap(
    one: (Anchor, CollisionBox),
    two: (Anchor, CollisionBox),
) -> Option<(i16, i16)> {
    let (a, b) = (center(one), center(two));
    let (dx, dy) = (a.0 - b.0, a.1 - b.1);
    let width = one.1.half_width + two.1.half_width;
    let height = one.1.half_height + two.1.half_height;
    if dx.abs() > width || dy.abs() > height {
        return None;
    }
    let depth = |d: i16, size| if d < 0 { d + size } else { d - size };
    Some((depth(dx, width), depth(dy, height)))
}

/// The point between the centers of two boxes.
pub(super) fn between(one: (Anchor, CollisionBox), two: (Anchor, CollisionBox)) -> (i16, i16) {
    let (one, two) = (center(one), center(two));
    (two.0 + ((one.0 - two.0) >> 1), two.1 + ((one.1 - two.1) >> 1))
}

/// Some attacks push away from who does them, wherever they look (`0x7D3E0`). In *Champion
/// Edition* (`0x9506E`), only one part of the hurricane kick of Ryu does.
fn pushes_away(program: &Program, attacker: &Fighter, reaction: u8) -> bool {
    if program.is_super() {
        return match attacker.character.index {
            0 => attacker.pose_mark() == HURRICANE_RISES && reaction == reaction::LAUNCHED,
            4 => attacker.pose_mark() == HURRICANE_RISES && reaction == 0x14,
            1 => matches!(reaction, reaction::SLAPPED | 0x34),
            2 => reaction == reaction::SHOCKED,
            5 => matches!(reaction, reaction::SLAPPED | reaction::HURRICANE),
            6 => reaction == reaction::LAUNCHED,
            _ => false,
        };
    }
    match attacker.character.index {
        0 if program.is_champion() => {
            attacker.pose_mark() == HURRICANE_RISES && reaction == reaction::LAUNCHED
        }
        0 | 4 => reaction == reaction::HURRICANE,
        1 => reaction == reaction::SLAPPED,
        2 => reaction == reaction::SHOCKED,
        5 => matches!(reaction, reaction::SLAPPED | reaction::HURRICANE),
        6 => reaction == reaction::LARIAT,
        _ => false,
    }
}

/// Tests the attack of one fighter against the other. Returns what it shows if it hits, even if it
/// is blocked.
pub(super) fn test(
    program: &Program,
    attacker: &mut Fighter,
    victim: &mut Fighter,
    rng: &mut Rng,
) -> Result<Option<Hit>, DataError> {
    let own = attacker.boxes(program)?;
    let index = attacker.pose.boxes[BoxKind::Attack as usize];
    let (Some(attack), Some(effect)) =
        (own.get(program, BoxKind::Attack, index)?, own.attack(program, index)?)
    else {
        victim.hit_by = 0;
        return Ok(None);
    };
    let shocks = matches!(effect.reaction, 0x16 | reaction::SHOCKED | MANY);
    let untouchable = victim.untouchable || victim.cpu.untouchable || victim.cpu.unhittable > 0;
    if untouchable || effect.id == victim.hit_by || shocks && victim.shock_wait > 0 {
        return Ok(None);
    }
    let striker = Striker { level: attacker.level, health: attacker.health as u16 };
    let attack = (attacker.anchor(), attack);
    let Some(strike) = strike(program, attack, &effect, striker, victim, rng)? else {
        return Ok(None);
    };
    victim.hit_by = effect.id;
    if program.is_super() {
        victim.count_hit(program, &effect)?;
        victim.cpu.has_guarded = false;
        attacker.remember_hit();
    }
    if victim.cpu.plays {
        victim.tally.hit();
    }
    if shocks {
        victim.shock_wait = if effect.reaction == MANY { MANY_WAIT } else { SHOCK_WAIT };
    }
    attacker.hitstop = HITSTOP;
    let away = pushes_away(program, attacker, effect.reaction);
    victim.hit_to_right =
        if away { attacker.pixel_x() < victim.pixel_x() } else { attacker.faces_right };
    if program.is_champion() && attacker.character.style == Style::Vega {
        victim.hit_to_right = attacker.opponent_at_right;
    }
    // One of the kicks of M. Bison pulls.
    let pulls = program.is_super() && effect.reaction == 0x2E || attacker.pose_mark() == PULLS;
    if attacker.character.index == BISON.index && pulls {
        victim.hit_to_right = !victim.hit_to_right;
    }
    if effect.reaction == reaction::STOMPED {
        // Only that of a person goes on like that after being blocked.
        let stopped = victim.blocked && attacker.cpu.plays;
        let clean = !victim.airborne && !stopped && victim.health >= 0;
        attacker.boss.stomp = if clean { Stomp::Clean } else { Stomp::Other };
    }
    (victim.hit_from_far, victim.bumped) = (false, false);
    if victim.health < 0 {
        (victim.slows_down, victim.grip_ended) = (true, false);
    }
    let blocked = victim.blocked && strike.guard.is_seen();
    let kind = if blocked { effects::BLOCKED } else { effect.strength };
    let spark = Effect::spark(kind, attacker.player.into(), strike.at, attacker.faces_right);
    let scratched = attacker.character.style == Style::Vega && effect.claw && !blocked;
    let scratch =
        scratched.then(|| Effect::scratch(strike.at, attacker.player.into(), attacker.faces_right));
    Ok(Some(Hit {
        spark,
        scratch,
        sound: strike.sound,
        victim: victim.player.into(),
        slows_down: victim.health < 0,
    }))
}

/// Tests a projectile against a player (`0x7D472`). It returns the same as [`test`].
pub(super) fn test_projectile(
    program: &Program,
    boxes: BoxTable,
    projectile: &Projectile,
    victim: &mut Fighter,
    rng: &mut Rng,
) -> Result<Option<Hit>, DataError> {
    let index = projectile.pose.boxes[BoxKind::Attack as usize];
    let (Some(attack), Some(effect)) =
        (boxes.get(program, BoxKind::Attack, index)?, boxes.attack(program, index)?)
    else {
        return Ok(None);
    };
    // It does not look at who threw it.
    let striker = Striker { level: 0, health: 0x100 };
    if victim.untouchable || victim.cpu.untouchable || victim.cpu.unhittable > 0 {
        return Ok(None);
    }
    let attack = (projectile.anchor(), attack);
    let Some(strike) = strike(program, attack, &effect, striker, victim, rng)? else {
        return Ok(None);
    };
    victim.slows_down = strike.guard != Guard::Chip || victim.health < 0;
    victim.grip_ended = false;
    victim.hit_to_right = projectile.faces_right;
    (victim.hit_from_far, victim.bumped) = (true, false);
    let (owner, to_right) = (projectile.owner.into(), projectile.faces_right);
    let spark = Effect::spark(projectile.hit_spark(), owner, strike.at, to_right);
    Ok(Some(Hit {
        spark,
        scratch: None,
        sound: strike.sound,
        victim: victim.player.into(),
        slows_down: victim.slows_down,
    }))
}

/// The attack of a pose, if it has one.
pub(super) fn attack_of(
    program: &Program,
    boxes: BoxTable,
    pose: &Pose,
) -> Result<Option<(CollisionBox, AttackEffect)>, DataError> {
    let index = pose.boxes[BoxKind::Attack as usize];
    Ok(boxes.get(program, BoxKind::Attack, index)?.zip(boxes.attack(program, index)?))
}

/// Where an attack touches something.
#[derive(Debug, Clone, Copy)]
pub(super) struct Blow {
    /// The box: head, body or legs.
    pub part: u8,
    /// The point between both boxes.
    pub at: (i16, i16),
    /// Whether it also touches the weak box.
    pub weak: bool,
}

/// Tests an attack against somebody or something (`0x7E23A`).
pub(super) fn blow(
    program: &Program,
    attack: (Anchor, CollisionBox),
    (at, boxes, pose): (Anchor, BoxTable, &Pose),
) -> Result<Option<Blow>, DataError> {
    let own = |kind: BoxKind| boxes.get(program, kind, pose.boxes[kind as usize]);
    let places = [own(BoxKind::Head)?, own(BoxKind::Body)?, own(BoxKind::Legs)?];
    let touch = |own: Option<CollisionBox>| {
        own.and_then(|own| overlap(attack, (at, own))).map(|(_, y)| y.abs())
    };
    let Some(part) = place(places.map(touch)) else { return Ok(None) };
    let one = center(attack);
    let middle = |own: CollisionBox| between(attack, (at, own));
    let mut point = places[usize::from(part)].map_or(one, middle);
    // Looking for the weak box changes the point, even if the attack does not touch it.
    let weak_box = own(BoxKind::Weak)?;
    if let Some(own) = weak_box {
        let (x, y) = middle(own);
        let beside = (one.0 - center((at, own)).0).abs() > attack.1.half_width + own.half_width;
        point = (x, if beside { point.1 } else { y });
    }
    Ok(Some(Blow { part, at: point, weak: touch(weak_box).is_some() }))
}

/// The same, but only the first time that each attack touches it. `last` is its number.
pub(super) fn first_blow(
    program: &Program,
    last: &mut u8,
    (at, attack): (Anchor, Option<(CollisionBox, AttackEffect)>),
    target: (Anchor, BoxTable, &Pose),
) -> Result<Option<(Blow, AttackEffect)>, DataError> {
    let Some((area, effect)) = attack else {
        *last = 0;
        return Ok(None);
    };
    if effect.id == *last {
        return Ok(None);
    }
    let blow = blow(program, (at, area), target)?;
    *last = if blow.is_some() { effect.id } else { 0 };
    Ok(blow.map(|blow| (blow, effect)))
}

/// Tests something that is not a player against one, without guards or random numbers (`0x7D6BE`).
/// Returns where it touches.
pub(super) fn bump(
    program: &Program,
    (at, (area, effect)): (Anchor, (CollisionBox, AttackEffect)),
    victim: &mut Fighter,
    always: Option<u8>,
) -> Result<Option<Blow>, DataError> {
    let boxes = victim.boxes(program)?;
    let blow = blow(program, (at, area), (victim.anchor(), boxes, &victim.pose))?;
    if let Some(Blow { part, .. }) = blow {
        victim.hitstop = HITSTOP;
        victim.hit_to_right = at.faces_right;
        (victim.hit_from_far, victim.bumped) = (true, true);
        victim.health -= 1;
        victim.blocked = false;
        victim.next_impact = Impact {
            reaction: always.unwrap_or_else(|| reaction(&effect, part, victim)),
            strength: effect.strength,
            special: is_special(&effect, victim),
            stun: 0,
        };
    }
    Ok(blow)
}

/// What the damage depends on, of who hits.
#[derive(Clone, Copy)]
struct Striker {
    level: u8,
    /// Without a sign: whoever has just lost counts as having a lot.
    health: u16,
}

/// A hit that touches the victim.
struct Strike {
    guard: Guard,
    /// See [`Hit::sound`].
    sound: u16,
    /// The point between both boxes.
    at: (i16, i16),
}

/// Hits the victim if the attack touches them.
fn strike(
    program: &Program,
    attack: (Anchor, CollisionBox),
    effect: &AttackEffect,
    striker: Striker,
    victim: &mut Fighter,
    rng: &mut Rng,
) -> Result<Option<Strike>, DataError> {
    let other = victim.boxes(program)?;
    let blow = blow(program, attack, (victim.anchor(), other, &victim.pose))?;
    let Some(Blow { part: place, at, weak }) = blow else { return Ok(None) };

    victim.hitstop = HITSTOP;
    let base = base_damage(program, effect, striker, victim)?;
    let guard = if program.is_super() {
        let guard = verdict::guard(effect, place, victim);
        if guard == Guard::Closed {
            victim.tally.block();
        }
        guard
    } else {
        guard(program, effect, place, victim, rng)?
    };
    victim.blocked = guard != Guard::Open;
    if guard != Guard::Closed {
        if weak {
            victim.tally.weak_hit();
        }
        let base = if weak { weaken(base, victim.pose.weakness) } else { base };
        let mut damage = final_damage(program, base, effect, striker, victim, rng)?;
        if guard == Guard::Chip {
            damage = (damage / 4).max(1);
        }
        victim.health = (victim.health - damage).max(-1);
        if victim.health < 0 {
            victim.blocked = false;
        }
    }
    if !victim.blocked {
        let last = victim.health < 0 && effect.scores_more;
        victim.given_points += score::attack_points(program, effect.damage, last)?;
    }
    if program.is_super() {
        let (reaction, special) = verdict::react(effect, place, victim);
        victim.next_impact =
            Impact { reaction, strength: effect.strength, special, stun: effect.stun };
        let sound = if victim.blocked { orders::BLOCKED } else { effect.sound.into() };
        return Ok(Some(Strike { guard, sound, at }));
    }
    victim.next_impact = Impact {
        stun: 0,
        reaction: reaction(effect, place, victim),
        strength: effect.strength,
        // In *Champion Edition* this one is like the rest (`0x95758` there).
        special: is_special(effect, victim)
            || program.is_champion()
                && (effect.height, effect.reaction) == (3, reaction::SWEPT)
                && !victim.airborne,
    };
    let sound = if victim.blocked { orders::BLOCKED } else { effect.sound.into() };
    Ok(Some(Strike { guard, sound, at }))
}

/// Chooses where the hit is: where the boxes overlap the most. The order of the comparisons
/// matters when it is the same.
fn place(depths: [Option<i16>; 3]) -> Option<u8> {
    let [head, body, legs] = depths;
    match (head, body, legs) {
        (None, None, None) => None,
        (Some(head), Some(body), Some(legs)) if body < head => {
            Some(if head >= legs { 0 } else { 2 })
        }
        (Some(_), Some(body), Some(legs)) => Some(if body >= legs { 1 } else { 2 }),
        (head, body, Some(legs)) => {
            let (other, place) = if head.is_some() { (head, 0) } else { (body, 1) };
            Some(if other.is_none_or(|other| legs > other) { 2 } else { place })
        }
        (head, Some(body), None) => Some(u8::from(head.is_none_or(|head| body > head))),
        (Some(_), None, None) => Some(0),
    }
}

/// How much of a hit gets through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Guard {
    Open,
    /// Blocked, but it takes some health.
    Chip,
    Closed,
}

impl Guard {
    /// What takes some health shows the same as if it was not blocked, also the scratches
    /// (`0x7DB2C`).
    pub(super) fn is_seen(self) -> bool {
        self == Self::Closed
    }
}

fn guard(
    program: &Program,
    effect: &AttackEffect,
    place: u8,
    victim: &mut Fighter,
    rng: &mut Rng,
) -> Result<Guard, DataError> {
    let ready = !victim.cpu.plays
        && !victim.airborne
        && !matches!(victim.state, State::Hurt(_) | State::Thrown(_))
        && !victim.blocked
        && victim.health >= 0
        && victim.health == victim.settled_health
        && !victim.dizzy;
    if ready && lucky(program, rng)? {
        return Ok(if effect.height == 3 { Guard::Chip } else { Guard::Closed });
    }
    let height = match (effect.height, effect.reaction) {
        // It has to be blocked standing.
        (3, reaction::SWEPT) if victim.pose.guard == 1 => return Ok(Guard::Chip),
        (3, reaction::SWEPT) => return Ok(Guard::Open),
        (4, reaction::STOMPED) => 2,
        (height, _) => height,
    };
    let row = program.at(GUARDS) + 2 * u32::from(victim.pose.guard);
    let row = program.at(GUARDS) + u32::from(word(program, row)?);
    let entry = row + 4 * u32::from(height & 3) + u32::from(place);
    Ok(match byte(program, entry)? as i8 {
        0 => Guard::Open,
        1.. => {
            victim.tally.block();
            Guard::Closed
        }
        _ => Guard::Chip,
    })
}

/// How an attack has to be guarded. Only the legs are open to who guards standing, so it depends on whether it is `low`.
pub(super) fn need(program: &Program, effect: &AttackEffect, low: bool) -> Result<Need, DataError> {
    let usual = if low { Need::Crouching } else { Need::Any };
    if program.is_super() {
        return Ok(match verdict::needs(effect.reaction) {
            verdict::Needs::Usual => usual,
            verdict::Needs::Standing => Need::Standing,
            verdict::Needs::Crouching => Need::Crouching,
            verdict::Needs::Any => Need::Any,
        });
    }
    if effect.height == 3 && effect.reaction == reaction::SWEPT {
        return Ok(Need::Standing);
    }
    // Who guards crouched is open to those that come from above.
    let row = program.at(GUARDS) + 2 * 2;
    let row = program.at(GUARDS) + u32::from(word(program, row)?);
    let height = if effect.reaction == reaction::STOMPED { 2 } else { effect.height & 3 };
    let places: [u8; 3] =
        program.bytes(row + 4 * u32::from(height)).ok_or(DataError { address: row })?;
    Ok(if places.contains(&0) { Need::Standing } else { usual })
}

/// Entry of the damage tables of an attack, before anything random.
fn base_damage(
    program: &Program,
    effect: &AttackEffect,
    striker: Striker,
    victim: &Fighter,
) -> Result<i16, DataError> {
    if effect.damage < RELATIVE {
        let entry = program.at(DAMAGE) + 32 * u32::from(effect.damage) + u32::from(striker.level);
        return byte(program, entry).map(|damage| i16::from(damage as i8));
    }
    // The original looks at the health of the attacker, probably by mistake.
    relative_damage(program, effect.damage, striker.health, victim.health)
}

/// Damage that depends on the health left. `limits` is the health that is compared with those of
/// the table.
fn relative_damage(
    program: &Program,
    attack: u8,
    limits: u16,
    health: i16,
) -> Result<i16, DataError> {
    let entry = program.at(RELATIVE_DAMAGE) + 16 * u32::from(attack - RELATIVE);
    let value = |index: u32| word(program, entry + 2 * index);
    Ok(if limits <= value(1)? {
        value(2)? as i16
    } else if limits >= value(3)? {
        value(4)? as i16
    } else {
        health - (health >> value(0)?)
    })
}

/// Extra damage for hits on the fourth box (`0x7D7F0`).
fn weaken(damage: i16, weakness: u8) -> i16 {
    match weakness {
        1 => damage + damage / 2,
        2 => damage * 2,
        3 => damage * 3,
        4 => damage + damage / 4,
        _ => damage,
    }
}

fn final_damage(
    program: &Program,
    base: i16,
    effect: &AttackEffect,
    striker: Striker,
    victim: &Fighter,
    rng: &mut Rng,
) -> Result<i16, DataError> {
    let spread = if striker.health >= 60 { effect.spread } else { effect.spread_hurt };
    spread_damage(program, base, spread, victim, rng)
}

/// Damage of the throws that have a random part (`0x4706` of *Super Street Fighter II*).
pub(super) fn spread_throw(
    program: &Program,
    (attack, level): (u8, u8),
    spread: u8,
    victim: &Fighter,
    rng: &mut Rng,
) -> Result<i16, DataError> {
    // With this health, nothing is spared yet.
    let base = throw_damage(program, attack, level, i16::MAX)?;
    spread_damage(program, base, spread, victim, rng)
}

fn spread_damage(
    program: &Program,
    base: i16,
    spread: u8,
    victim: &Fighter,
    rng: &mut Rng,
) -> Result<i16, DataError> {
    let entry = program.at(SPREAD) + 32 * u32::from(spread) + u32::from(rng.next() % 32);
    let damage = (base + i16::from(byte(program, entry)? as i8)).max(1);
    // In *Champion Edition* it depends on the character (`0xC6202` there).
    let who = if program.is_champion() { victim.character.index } else { victim.player };
    let entry = program.at(DEFENSE) + 32 * u32::from(who) + u32::from(victim.level);
    let defense = i16::from(byte(program, entry)?);
    let damage = (damage - damage * defense / 32).max(1);
    spare(program, damage, victim.health)
}

/// Reduces the damage when there is little health left (`0x7D860`).
pub(super) fn spare(program: &Program, damage: i16, health: i16) -> Result<i16, DataError> {
    if !(0..31).contains(&health) {
        return Ok(damage);
    }
    let less = i16::from(byte(program, program.at(LAST_HEALTH) + health as u32)?);
    Ok((damage - damage * less / 32).max(1))
}

/// Attacks above the third height carry their own reaction.
fn is_special(effect: &AttackEffect, victim: &Fighter) -> bool {
    effect.height == 3
        && effect.reaction != reaction::SWEPT
        && !(victim.airborne && matches!(effect.reaction, 0x14 | 0x16 | 0x20))
}

/// Chooses the reaction (`0x7D990`).
fn reaction(effect: &AttackEffect, place: u8, victim: &Fighter) -> u8 {
    let crouched = victim.pose.crouched;
    let guard = if crouched { reaction::GUARD_LOW } else { reaction::GUARD };
    match effect.height {
        3 if victim.airborne && !is_special(effect, victim) => reaction::TUMBLE,
        0..=2 | 4 if victim.airborne => reaction::AIR,
        _ if victim.blocked => guard,
        3 | 4 if matches!(effect.reaction, reaction::SWEPT | reaction::STOMPED) => {
            if crouched {
                reaction::CROUCHED
            } else {
                reaction::LOW
            }
        }
        3.. => effect.reaction,
        0 if !crouched => 2 * place,
        1 => reaction::KNOCKDOWN,
        2 if !crouched => reaction::LOW,
        _ => reaction::CROUCHED,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::fighter::TEST;
    use alloc::vec;

    #[test]
    fn hits_where_the_boxes_overlap_the_most() {
        assert_eq!(place([None, None, None]), None);
        assert_eq!(place([Some(5), None, None]), Some(0));
        assert_eq!(place([Some(5), Some(5), None]), Some(0));
        assert_eq!(place([Some(5), Some(6), None]), Some(1));
        assert_eq!(place([None, Some(5), Some(5)]), Some(1));
        assert_eq!(place([None, None, Some(0)]), Some(2));
        assert_eq!(place([Some(5), Some(5), Some(5)]), Some(1));
        assert_eq!(place([Some(5), Some(4), Some(6)]), Some(2));
        assert_eq!(place([Some(6), Some(4), Some(6)]), Some(0));
    }

    #[test]
    fn the_weak_box_moves_the_point_of_a_blow() {
        const TABLE: u32 = 0x100;
        let mut data = alloc::vec![0; 0x400];
        let mut put = |kind: BoxKind, entries: u16, own: [u8; 4]| {
            data[TABLE as usize + 2 * kind as usize..][..2].copy_from_slice(&entries.to_be_bytes());
            // The first entry of each kind is the one of index 1.
            data[(TABLE + u32::from(entries)) as usize + 4..][..4].copy_from_slice(&own);
        };
        put(BoxKind::Body, 0x40, [0, 40, 20, 20]);
        put(BoxKind::Weak, 0x80, [0, 80, 10, 10]);
        let program = Program::new(data);
        let boxes = BoxTable::at(TABLE);
        let at = |x| Anchor { x, y: 0, faces_right: false };
        let area = |y| CollisionBox { x: 0, y, half_width: 10, half_height: 10 };
        let mut pose = Pose::default();
        pose.boxes[BoxKind::Body as usize] = 1;
        let hit = |pose: &Pose, x, y| {
            let blow = blow(&program, (at(x), area(y)), (at(0), boxes, pose)).unwrap();
            blow.map(|blow| (blow.at, blow.weak))
        };
        assert_eq!(hit(&pose, 10, 50), Some(((5, 45), false)));
        pose.boxes[BoxKind::Weak as usize] = 1;
        // Not touched, but over or under the attack.
        assert_eq!(hit(&pose, 10, 50), Some(((5, 65), false)));
        // Beside it, the height is still the one of the body.
        assert_eq!(hit(&pose, 26, 50), Some(((13, 45), false)));
        // Without touching any other, there is no blow.
        assert_eq!(hit(&pose, 0, 80), None);
    }

    #[test]
    fn some_attacks_of_m_bison_are_blocked_in_their_own_way() {
        const EFFECT: AttackEffect = AttackEffect {
            claw: false,
            damage: 0,
            scores_more: false,
            id: 1,
            sound: 0,
            height: 0,
            stun: 0,
            strength: 0,
            spread: 0,
            spread_hurt: 0,
            reaction: 0,
        };
        // Nobody blocks by the table but in its third row.
        let mut data = alloc::vec![0; 0x8_0000];
        data[GUARDS.0 as usize..][..2].copy_from_slice(&0x100_u16.to_be_bytes());
        data[GUARDS.0 as usize + 2..][..2].copy_from_slice(&0x100_u16.to_be_bytes());
        data[GUARDS.0 as usize + 0x108..][..4].copy_from_slice(&[0xFF; 4]);
        let program = Program::new(data);
        let guards = |height, kind, guard| {
            let mut victim = Fighter::ready(BISON, 600, true);
            victim.cpu.plays = true;
            victim.pose.guard = guard;
            let effect = AttackEffect { height, reaction: kind, ..EFFECT };
            super::guard(&program, &effect, 0, &mut victim, &mut Rng::POWER_ON.clone()).unwrap()
        };
        assert_eq!(guards(3, reaction::SWEPT, 1), Guard::Chip);
        assert_eq!(guards(3, reaction::SWEPT, 0), Guard::Open);
        assert_eq!(guards(4, reaction::STOMPED, 1), guards(2, reaction::SLAPPED, 1));
        assert_ne!(guards(4, reaction::STOMPED, 1), guards(4, reaction::SLAPPED, 1));
    }

    #[test]
    fn only_some_attacks_push_to_the_side_of_the_victim() {
        let world_warrior = Program::new(vec![0; 16]);
        let away = |index, reaction| {
            let mut attacker = Fighter::ready(TEST, 0, true);
            attacker.character.index = index;
            pushes_away(&world_warrior, &attacker, reaction)
        };
        assert!(away(5, reaction::HURRICANE) && away(5, reaction::SLAPPED));
        assert!(away(2, reaction::SHOCKED) && !away(2, reaction::SLAPPED));
        assert!(!away(3, reaction::HURRICANE));
        // In *Champion Edition*, that of Ryu depends on its pose, and Ken goes on as before.
        let champion = Program::champion(vec![0; 16]);
        let mut attacker = Fighter::ready(TEST, 0, true);
        for (index, mark, reaction, sends) in [
            (0, HURRICANE_RISES, reaction::LAUNCHED, true),
            (0, 0, reaction::LAUNCHED, false),
            (0, HURRICANE_RISES, reaction::HURRICANE, false),
            (4, 0, reaction::HURRICANE, true),
        ] {
            attacker.character.index = index;
            attacker.pose.flags = mark.into();
            assert_eq!(pushes_away(&champion, &attacker, reaction), sends);
        }
    }

    #[test]
    fn a_guard_that_loses_health_shows_a_hit() {
        assert!(Guard::Closed.is_seen());
        assert!(!Guard::Chip.is_seen());
    }
}
