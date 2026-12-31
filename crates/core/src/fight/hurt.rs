//! What happens to a player after a hit: recoil, falls and dizziness.

use super::{
    DefeatPhase, Effect, Fighter, HurtPhase, Outcome, State, World, barrel,
    cpu::Chance,
    effects,
    feats::Feat,
    fighter::{Action, Impact, Style, Wall},
    hit::reaction,
    input, word,
};
use crate::{
    DataError,
    rom::{Program, Table},
    sound::orders,
};

/// How long nothing of a bonus stage hurts who gets up.
const DOWN_SHELTER: u8 = 0x3C;
/// Action of each reaction, 2 bytes each.
const REACTION_ACTIONS: Table = Table(0x2_B53A);
/// Displacements of a recoil on the ground: offsets for each strength.
const RECOILS: Table = Table(0x2_B6E2);
/// Steps of an electric shock.
const SHOCK: u8 = 60;
/// How the player shakes meanwhile, and what marks the end.
const SHAKES: Table = Table(0x2_B6CA);
const SHAKES_END: u8 = 0x11;
/// Displacements in the air, given to the opponent against the edge of the screen.
const AIR_RECOIL: Table = Table(0x2_B6F4);
/// The stars are not the same from this time on.
const LONG_DIZZINESS: i16 = 0x8C;
/// Whether a hit to the body of the strongest attacks makes something jump, and in which pose.
const BODY_EFFECTS: Table = Table(0x1_E700);
/// Steps without being thrown after getting up.
const UNTHROWABLE: Table = Table(0x2_B878);
/// Steps of dizziness.
const DIZZY_TIMES: Table = Table(0x2_C502);
/// How much each strength dizzies, and for how long it is remembered.
const STUN: Table = Table(0x2_CBAA);
/// The same for special moves.
const SPECIAL_STUN: Table = Table(0x2_CC2E);
/// Random changes of the dizziness by hits and by throws.
const STUN_SPREAD: Table = Table(0x2_CCCE);
const THROW_STUN_SPREAD: Table = Table(0x3358);
/// The low sweeps of *Champion Edition*, and what each character changes when hitting and being hit,
/// which is nothing at all (`0x3CF5A` there).
const LOW_STUN: Table = Table::champion(0x3_D008);
const CHARACTER_STUN: [Table; 2] = [Table::champion(0x3_D1A6), Table::champion(0x3_D326)];
/// Steps after getting out of the dizziness by a hit when nothing dizzies, there.
const STUN_REST: u8 = 60;
/// Animations of Dhalsim when he is thrown up and to the other side, and how he flies.
const THROWN_BACK: u16 = 0x52;
const HIGH_BACK: Flight = Flight { speed: (-0x200, 0x760), gravity: 0x58 };
/// What everybody looks like in flames.
const FLAMES: Table = Table(0x3642);
const BLUE_FLAMES: Table = Table(0x3766);
/// The flames of *Super Street Fighter II* are variants of being hit in the air.
const FLAME: u8 = 3;
const BLUE_FLAME: u8 = 4;
/// What its attacks in the air dizzy, by strength, and for how long it is remembered.
const LOW_SWEEPS: [(u16, u16); 3] = [(4, 40), (8, 50), (14, 60)];
/// Which of the times of being dizzy each of 32 random numbers takes: the first time in a round, and
/// after it.
const DIZZY_LISTS: [[u8; 32]; 2] = [
    [
        1, 0, 1, 2, 1, 2, 1, 1, 2, 1, 2, 1, 1, 1, 2, 1, 2, 1, 0, 1, 1, 1, 2, 1, 1, 3, 1, 2, 1, 2,
        1, 1,
    ],
    [
        1, 3, 2, 2, 2, 2, 1, 2, 2, 1, 2, 0, 2, 1, 2, 1, 2, 2, 1, 2, 1, 2, 1, 2, 2, 2, 2, 1, 2, 3,
        2, 2,
    ],
];
/// From here on, the player gets dizzy.
const STUN_LIMIT: u16 = 30;

/// Vertical speed and gravity, and horizontal speed.
struct Flight {
    speed: (i16, i16),
    gravity: i16,
}

const KNOCKED: Flight = Flight { speed: (0x200, 0x5C0), gravity: 0x48 };
const LAUNCHED: Flight = Flight { speed: (0x200, 0x600), gravity: 0x48 };
const TUMBLE: Flight = Flight { speed: (0x200, 0x500), gravity: 0x48 };
const THROWN: Flight = Flight { speed: (0x380, 0x380), gravity: 0x48 };
const BOUNCE: Flight = Flight { speed: (0x280, 0x280), gravity: 0x48 };
const DEFEAT: Flight = Flight { speed: (0x300, 0x700), gravity: 0x48 };
const DEFEAT_BOUNCE: Flight = Flight { speed: (0x280, 0x300), gravity: 0x48 };
/// Speed on the floor after the bounce, and how much it loses on each step.
const SLIDE: (i16, i16) = (0x100, 0x14);
const FAR_SLIDE: i16 = 0x180;

/// How somebody flies after a throw (`0x2BE1E`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Toss {
    /// The most usual one.
    Normal,
    /// Up, after hitting the floor.
    Slam,
    /// Down, from the air.
    Down,
    /// Up and to the other side.
    Back,
    /// Almost straight, and farther.
    Far,
    /// Lower than the usual one.
    Low,
    /// Like a slam, but farther.
    High,
    /// Like a slam, but higher. By the piledriver of *Champion Edition*.
    Highest,
}

impl Toss {
    /// The flight until the floor, and the one that follows. A negative speed goes back.
    fn flights(self) -> (&'static Flight, &'static Flight) {
        const SLAM: Flight = Flight { speed: (0x200, 0x600), gravity: 0x58 };
        const DOWN: Flight = Flight { speed: (0x380, -0x600), gravity: 0x80 };
        const DOWN_BOUNCE: Flight = Flight { speed: (0x280, 0x400), gravity: 0x48 };
        const BACK: Flight = Flight { speed: (-0x200, 0x600), gravity: 0x58 };
        const FAR: Flight = Flight { speed: (0x700, 0x100), gravity: 0x58 };
        const FAR_BOUNCE: Flight = Flight { speed: (0x580, 0x180), gravity: 0x48 };
        const BACK_BOUNCE: Flight = Flight { speed: (-0x280, 0x280), gravity: 0x48 };
        const LOW: Flight = Flight { speed: (0x400, 0x400), gravity: 0x58 };
        const LOW_BOUNCE: Flight = Flight { speed: (0x180, 0x180), gravity: 0x48 };
        const HIGH: Flight = Flight { speed: (0x300, 0x600), gravity: 0x58 };
        const HIGHEST: Flight = Flight { speed: (0x280, 0x880), gravity: 0x58 };
        match self {
            Self::Normal => (&THROWN, &BOUNCE),
            Self::Slam => (&SLAM, &BOUNCE),
            Self::Down => (&DOWN, &DOWN_BOUNCE),
            Self::Back => (&BACK, &BACK_BOUNCE),
            Self::Far => (&FAR, &FAR_BOUNCE),
            Self::Low => (&LOW, &LOW_BOUNCE),
            Self::High => (&HIGH, &BOUNCE),
            Self::Highest => (&HIGHEST, &BOUNCE),
        }
    }

    /// The opponent stops too when it starts.
    fn waits(self) -> bool {
        !matches!(self, Self::Normal | Self::Down)
    }
}

/// Why a player tumbles.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Fall {
    Hit,
    /// A flash kick.
    Launch,
    Throw,
    /// The hit that ends the round.
    LastHit,
}

fn byte(program: &Program, address: u32) -> Result<u8, DataError> {
    program.u8(address).ok_or(DataError { address })
}

impl Fighter {
    /// Dizziness is forgotten some time after the last hit.
    pub(super) fn forget_stun(&mut self) {
        self.stun_rest = self.stun_rest.saturating_sub(1);
        self.stun_timer = (self.stun_timer - 1).max(0);
        if self.stun_timer == 0 {
            self.stun = 0;
        }
    }

    /// Starts to react to a hit, at the end of the step (`0x2C9B8`).
    pub(super) fn settle(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.health < 0 {
            if matches!(self.state, State::Thrown(_) | State::Defeated(_)) {
                return Ok(());
            } else if world.outcome != Some(Outcome::Winner(self.player)) {
                self.state = State::Defeated(DefeatPhase::Start);
                self.impact = self.next_impact;
                self.tumble_phase = 0;
                self.dizzy = false;
                self.attacking = false;
                return Ok(());
            }
            // Whoever has already won cannot lose.
            self.health = 0;
            self.settled_health = -1;
        }
        if !self.blocked && self.health == self.settled_health {
            return Ok(());
        }
        if !self.blocked
            && self.health != self.settled_health
            && !core::mem::replace(&mut world.contact.attacked, true)
        {
            opponent.feat = Some(Feat::FirstAttack);
        }
        self.settled_health = self.health;
        (self.attacking, self.cpu.jump_threatens) = (false, false);
        self.impact = self.next_impact;
        // Those that are blocked do not count.
        self.odd_hit ^= !self.blocked;
        let dizzy = core::mem::take(&mut self.dizzy);
        if !dizzy && !self.blocked {
            if self.stun_rest == 0 {
                self.add_stun(world, opponent.character.index)?;
            }
        } else if !self.blocked && world.program.is_champion() {
            // All the numbers of its table are the same.
            world.rng.next();
            self.stun_rest = STUN_REST;
        }
        self.state = State::Hurt(HurtPhase::Start);
        self.blocked = false;
        self.risk_claw(world)?;
        self.untouchable = !self.stunned && matches!(self.impact.reaction, 0x16 | 0x20);
        Ok(())
    }

    fn add_stun(&mut self, world: &mut World, opponent: u8) -> Result<(), DataError> {
        if self.stunned {
            self.make_stunned();
            return Ok(());
        }
        let program = world.program;
        if program.is_super() {
            let (amount, time) = self.revised_stun(program)?;
            let who = (!self.bumped).then_some(opponent);
            let amount = self.change_stun(world, amount as i16, who)?;
            self.stun = self.stun.wrapping_add(amount);
            self.stun_timer = self.stun_timer.wrapping_add(time as i16);
            if self.stun as u16 > STUN_LIMIT {
                self.make_stunned();
            }
            return Ok(());
        }
        let moves = if program.is_champion() { 0x10..0x20 } else { 0x20..0x80 };
        let (amount, time) = if moves.contains(&self.hit_by) {
            let list = program.at(SPECIAL_STUN) + 4 * u32::from(self.hit_by & 0xF);
            let list = if program.is_champion() {
                list
            } else {
                program.at(SPECIAL_STUN) + u32::from(word(program, list)?)
            };
            (word(program, list)?, word(program, list + 2)?)
        } else if self.impact.special {
            (if self.impact.reaction == 0x16 { 8 } else { 15 }, 120)
        } else {
            match self.impact.reaction {
                reaction::LOW if program.is_champion() => {
                    // It looks at the strength of the one before.
                    let list = program.at(LOW_STUN) + 4 * u32::from(self.low_strength);
                    (word(program, list)?, word(program, list + 2)?)
                }
                reaction::LOW => (15, 50),
                reaction::KNOCKDOWN => (8, 130),
                _ => {
                    let list = program.at(STUN) + 4 * u32::from(self.impact.strength);
                    (word(program, list)?, word(program, list + 2)?)
                }
            }
        };
        if !program.is_champion() {
            return self.stun_by(world, amount, time, program.at(STUN_SPREAD));
        }
        let amount = self.change_stun(world, amount as i16, (!self.bumped).then_some(opponent))?;
        self.stun = self.stun.wrapping_add(amount);
        self.stun_timer = self.stun_timer.wrapping_add(time as i16);
        if self.stun as u16 > STUN_LIMIT {
            self.make_stunned();
        }
        Ok(())
    }

    /// The random changes of what dizzies, with those of who hits and of who is hit.
    fn change_stun(
        &self,
        world: &mut World,
        amount: i16,
        opponent: Option<u8>,
    ) -> Result<i16, DataError> {
        let program = world.program;
        let mut change = |list: u32| {
            byte(program, list + u32::from(world.rng.next() % 32))
                .map(|change| i16::from(change as i8))
        };
        let mut amount = amount + change(program.at(STUN_SPREAD))?;
        let Some(opponent) = opponent else { return Ok(amount) };
        for (table, who) in CHARACTER_STUN.iter().zip([opponent, self.character.index]) {
            amount += change(program.at(*table) + 32 * u32::from(who))?;
            if amount < 0 {
                amount = 1;
            }
        }
        Ok(amount)
    }

    /// How much an attack of *Super Street Fighter II* dizzies, and for how long it is remembered
    /// (`0x71078`).
    fn revised_stun(&self, program: &Program) -> Result<(u16, u16), DataError> {
        let Impact { reaction, strength, special, stun } = self.impact;
        let entry = |list: u32| Ok((word(program, list)?, word(program, list + 2)?));
        if stun != 0 {
            return entry(program.at(SPECIAL_STUN) + 4 * u32::from(stun) - 4);
        }
        Ok(match reaction {
            0x16 | 0x2C if special => (8, 100),
            _ if special => (16, 100),
            reaction::LOW => {
                let (amount, time) = LOW_SWEEPS[usize::from(strength.min(2))];
                (amount, time)
            }
            reaction::KNOCKDOWN => (8, 130),
            _ => entry(program.at(STUN) + 4 * u32::from(strength))?,
        })
    }

    pub(super) fn add_throw_stun(
        &mut self,
        world: &mut World,
        opponent: u8,
    ) -> Result<(), DataError> {
        if self.stunned {
            (self.stun, self.stun_timer) = (0, 0);
            self.dizzy_times = self.dizzy_times.saturating_add(1);
            return Ok(());
        }
        if world.program.is_super() {
            let amount = self.change_stun(world, 10, Some(opponent))?;
            self.stun_timer = self.stun_timer.wrapping_add(100);
            self.stun = self.stun.wrapping_add(amount);
            if self.stun as u16 > STUN_LIMIT {
                (self.stunned, self.stun, self.stun_timer) = (true, 0, 0);
                self.dizzy_times = self.dizzy_times.saturating_add(1);
            }
            return Ok(());
        }
        self.stun_by(world, 10, 100, world.program.at(THROW_STUN_SPREAD))
    }

    fn stun_by(
        &mut self,
        world: &mut World,
        amount: u16,
        time: u16,
        spread: u32,
    ) -> Result<(), DataError> {
        let change = byte(world.program, spread + u32::from(world.rng.next() % 32))? as i8;
        self.stun = self.stun.wrapping_add(amount as i16).wrapping_add(change.into());
        self.stun_timer = self.stun_timer.wrapping_add(time as i16);
        if self.stun as u16 >= STUN_LIMIT {
            if spread == world.program.at(STUN_SPREAD) {
                self.make_stunned();
            } else {
                (self.stunned, self.stun, self.stun_timer) = (true, 0, 0);
            }
        }
        Ok(())
    }

    /// The player falls, unless the reaction already is a fall, and will get up dizzy.
    fn make_stunned(&mut self) {
        (self.stunned, self.stun, self.stun_timer) = (true, 0, 0);
        self.dizzy_times = self.dizzy_times.saturating_add(1);
        if matches!(self.impact.reaction, 0x2A | 0x30 | 0x32 | 0x36) {
            // The new ones in flames.
            self.impact.reaction = reaction::BURNED;
        } else if !matches!(
            self.impact.reaction,
            0x0E | 0x18 | 0x1A | 0x1C | reaction::DRAWN | reaction::CRUSHED
        ) {
            self.impact.reaction = reaction::TUMBLE;
        }
    }

    pub(super) fn advance_hurt(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: HurtPhase,
    ) -> Result<(), DataError> {
        let (reaction, is_super) = (self.impact.reaction, world.program.is_super());
        // Not those that only push.
        let falls = matches!(
            reaction,
            reaction::KNOCKDOWN | reaction::AIR | reaction::SHOCKED | reaction::TUMBLE
        ) || matches!(
            reaction,
            reaction::BURNED | reaction::CRUSHED | reaction::LAUNCHED | reaction::DRAWN
        ) || matches!(reaction, 0x26 | 0x2E | 0x34) && is_super;
        if falls && phase == HurtPhase::Start {
            self.end_streak(opponent);
        }
        match (reaction, phase) {
            (_, HurtPhase::Down) => self.lie_down(world, State::Hurt),
            (_, HurtPhase::GetUp) => self.get_up(world, opponent, State::Hurt),
            (_, HurtPhase::Dizzy) => self.advance_dizzy(world, opponent),
            (reaction::KNOCKDOWN | reaction::AIR, _) => {
                self.advance_knocked(world, opponent, phase)
            }
            (0x26 | 0x2E | 0x34, _) if world.program.is_super() => {
                self.advance_tumble(world, opponent, phase)
            }
            (reaction::TUMBLE | reaction::BURNED | reaction::CRUSHED | reaction::LAUNCHED, _) => {
                self.advance_tumble(world, opponent, phase)
            }
            (reaction::DRAWN, _) if world.program.is_champion() => {
                self.advance_tumble(world, opponent, phase)
            }
            (reaction::SHOCKED, _) => self.advance_shock(world, opponent, phase),
            (_, HurtPhase::Start) => self.start_recoil(world),
            _ => self.advance_recoil(world, opponent),
        }
    }

    /// Falls after a throw (`0x2BE12`).
    pub(super) fn advance_thrown(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: HurtPhase,
    ) -> Result<(), DataError> {
        match phase {
            HurtPhase::Down => self.lie_down(world, State::Thrown),
            HurtPhase::GetUp => self.get_up(world, opponent, State::Thrown),
            HurtPhase::Dizzy => self.advance_dizzy(world, opponent),
            _ => {
                if phase == HurtPhase::Start {
                    if self.toss.waits() && self.hitstop > 0 {
                        self.hitstop -= 1;
                        return Ok(());
                    }
                    self.state = State::Thrown(HurtPhase::Recoil);
                    self.tumble_phase = 0;
                    if self.stunned && world.program.is_super() {
                        // The fall starts in the next step.
                        return self.draw_dizziness(world);
                    }
                }
                if self.tumble(world, Fall::Throw)? {
                    if self.health < 0 {
                        self.state = State::Defeated(DefeatPhase::Rest);
                    } else {
                        self.state = State::Thrown(HurtPhase::Down);
                        self.down_timer = 10;
                        self.decide_dizzy(world)?;
                    }
                }
                Ok(())
            }
        }
    }

    /// Shakes for a while, and then falls (`0x2BAB6`).
    fn advance_shock(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: HurtPhase,
    ) -> Result<(), DataError> {
        match phase {
            HurtPhase::Start => {
                self.state = State::Hurt(HurtPhase::Freeze);
                self.start_shock(world.program)
            }
            HurtPhase::Freeze => {
                if self.shake_with_shock(world, Fall::Launch)? {
                    self.state = State::Hurt(HurtPhase::Recoil);
                    self.recoil = world.program.at(AIR_RECOIL);
                    self.draw_dizziness(world)?;
                }
                Ok(())
            }
            _ => {
                if self.tumble(world, Fall::Launch)? {
                    self.state = State::Hurt(HurtPhase::Down);
                    self.down_timer = 10;
                    return self.decide_dizzy(world);
                }
                if self.tumble_phase >= 2 {
                    self.push_from_wall(world.program, opponent)
                } else {
                    Ok(())
                }
            }
        }
    }

    pub(super) fn start_shock(&mut self, program: &Program) -> Result<(), DataError> {
        self.down_timer = SHOCK;
        self.show(program, Action::Shocked, 0)
    }

    /// Returns true when the fall starts.
    pub(super) fn shake_with_shock(
        &mut self,
        world: &mut World,
        fall: Fall,
    ) -> Result<bool, DataError> {
        self.down_timer -= 1;
        if self.down_timer > 0 {
            return self.advance_pose(world.program).map(|()| false);
        }
        (self.tumble_phase, self.hitstop, self.velocity) = (0, 0, (0, 0));
        self.tumble(world, fall)?;
        self.show(world.program, Action::Shocked, 0).map(|()| true)
    }

    fn start_recoil(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let code = self.impact.reaction;
        self.state = State::Hurt(HurtPhase::Recoil);
        // It is not a fall, not even at the start of a jump.
        self.tumble_phase = 3;
        if code == reaction::LOW {
            self.low_strength = self.impact.strength;
        }
        self.impact.strength = match code {
            reaction::LOW | 0x16 | 0x2C => 0,
            0x14 => 2,
            0x28 | 0x2A | 0x30 | 0x32 | 0x36 if program.is_super() => 2,
            _ => self.impact.strength,
        };
        let strength = self.impact.strength;
        let recoil = word(program, program.at(RECOILS) + 2 * u32::from(strength))?;
        self.recoil = program.at(RECOILS) + u32::from(recoil);
        (self.shake, self.shaking) = (program.at(SHAKES), 0);
        self.faces_right = !self.hit_to_right;
        // The flames that do not throw are also variants of being hit in the air.
        let burns = match code {
            0x2A | 0x32 => Some(1),
            0x30 => Some(2),
            0x36 => Some(5),
            _ => None,
        };
        if let Some(variant) = burns.filter(|_| program.is_super()) {
            self.show(program, Action::KnockedInAir, variant)?;
        } else {
            let turned = if matches!(code, 0x16 | 0x2C) && self.odd_hit { 2 } else { 0 };
            let action = word(program, program.at(REACTION_ACTIONS) + u32::from(code + turned))?;
            self.show_entry(program, action, strength)?;
        }
        world.effects.push(Effect::slide_dust(program, strength, self));
        // The strongest hits to the head or the body make something jump.
        if strength == 2
            && code <= 2
            && let Some(place) = world.effects.take_place()
        {
            let number = world.rng.next();
            // One of two poses. From the body it can also be nothing: then the original forgets
            // to leave the place, which is lost until the end of the round (`0x1E6B2`).
            // *Champion Edition* does not take it.
            let variant = if code == 0 {
                Some(number % 2)
            } else {
                byte(program, program.at(BODY_EFFECTS) + u32::from(number % 32))?.checked_sub(1)
            };
            if let Some(variant) = variant {
                world.effects.put(place, Effect::piece(code + variant, self));
            } else if program.is_champion() || program.fixes() {
                world.effects.leave_place(place);
            }
        }
        Ok(())
    }

    fn advance_recoil(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let shake = byte(program, self.shake)?;
        if shake != SHAKES_END {
            self.shaking += i16::from(shake as i8);
            self.shake += 1;
        }
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        let push = byte(program, self.recoil)? as i8;
        if push < 0 {
            self.untouchable = false;
            self.shaking = 0;
            self.recovers = true;
            self.end_streak(opponent);
            let guards = self.pose.guard != 0;
            self.cpu.last_chance = if guards { Chance::GUARDED } else { Chance::HIT };
            return if self.pose.guard != 0 && self.cpu.plays {
                self.resume_guard(world, opponent)
            } else if self.pose.guard != 0 {
                self.state = State::Guard { crouching: self.pose.crouched, ending: false };
                let starts = self.start_waited(world, opponent)?;
                if !starts && world.program.is_super() && world.rng.next().is_multiple_of(2) {
                    // Half of the times an attack comes one step sooner (`0x6B182`).
                    if self.pose.crouched {
                        self.attack_crouching(world, opponent)?;
                    } else {
                        self.attack_standing(world, opponent)?;
                    }
                }
                Ok(())
            } else if self.pose.crouched {
                self.stay_down(world, opponent)
            } else {
                self.start_standing(world, opponent)
            };
        }
        self.recoil += 1;
        let push = i16::from(push);
        let (push, edge) =
            if self.hit_to_right { (push, Wall::Right) } else { (-push, Wall::Left) };
        if self.edge() == Some(edge) && !self.hit_from_far {
            opponent.move_pixels(-push);
        } else {
            self.move_pixels(push);
            // Hit just when they touched the ground, and lifted by it.
            if self.loses_floor() {
                return self.drop_down(world);
            }
        }
        if matches!(self.impact.reaction, reaction::GUARD | reaction::GUARD_LOW) {
            // The stick can change how the player guards.
            let action = if self.cpu.plays {
                self.choose_guard(program, opponent)
            } else if world.down() {
                Some(Action::GuardLowHit)
            } else {
                Some(Action::GuardHit)
            };
            if let Some(action) = action {
                self.show(program, action, 0)?;
            }
        }
        self.advance_pose(program)
    }

    /// Flies back and falls to the floor, or on their feet if they were in the air.
    fn advance_knocked(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: HurtPhase,
    ) -> Result<(), DataError> {
        let program = world.program;
        let in_air = self.impact.reaction == reaction::AIR;
        match phase {
            HurtPhase::Start => {
                self.state = State::Hurt(HurtPhase::Freeze);
                self.tumble_phase = 0;
                self.faces_right = !self.hit_to_right;
                self.revised.rises_late = self.character.style == Style::FeiLong && !in_air;
                let action = if in_air { Action::KnockedInAir } else { Action::KnockedDown };
                return self.show(program, action, 0);
            }
            HurtPhase::Freeze => {
                if self.hitstop > 0 {
                    self.hitstop -= 1;
                    return Ok(());
                }
                self.state = State::Hurt(HurtPhase::Recoil);
                self.start_flight(&KNOCKED, !self.faces_right);
                (self.wall_hit, self.wall_pause) = (false, 0);
                self.recoil = program.at(AIR_RECOIL);
                if in_air {
                    self.set_pixel_y(self.pixel_y() + 16);
                    return Ok(());
                }
                return self.draw_dizziness(world);
            }
            _ => {}
        }
        if self.pause_at_wall() {
            return Ok(());
        }
        self.move_in_air();
        if self.bounce_on_wall() && !in_air {
            self.say(world, orders::FALL);
        }
        if !self.touches_ground() {
            self.push_from_wall(program, opponent)?;
            return self.advance_pose(program);
        }
        if in_air {
            self.draw_unthrowable(world)?;
            self.shelter = barrel::SHELTER;
            self.untouchable = false;
            self.cpu.last_chance = Chance::RISEN;
            self.recovers = true;
            self.end_streak(opponent);
            return self.land_on_feet(world, opponent);
        }
        self.state = State::Hurt(HurtPhase::Down);
        self.down_timer = 10;
        self.airborne = false;
        // `0x6BDCC` there.
        self.say(world, if program.is_super() { orders::LAND } else { orders::FALL });
        self.show(program, Action::KnockedDown, 1)?;
        self.decide_dizzy(world)
    }

    fn advance_tumble(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: HurtPhase,
    ) -> Result<(), DataError> {
        let launched = matches!(self.impact.reaction, reaction::LAUNCHED | reaction::DRAWN)
            || world.program.is_super() && matches!(self.impact.reaction, 0x26 | 0x2E | 0x34);
        if phase == HurtPhase::Start {
            self.state = State::Hurt(HurtPhase::Recoil);
            self.tumble_phase = 0;
            self.recoil = world.program.at(AIR_RECOIL);
            if launched {
                self.velocity.0 = 0;
            }
            self.draw_dizziness(world)?;
        }
        if self.tumble(world, if launched { Fall::Launch } else { Fall::Hit })? {
            self.state = State::Hurt(HurtPhase::Down);
            self.down_timer = 10;
            return self.decide_dizzy(world);
        }
        if self.tumble_phase >= 2 { self.push_from_wall(world.program, opponent) } else { Ok(()) }
    }

    /// Flies, bounces and slides. Returns true when it ends (`0x2C5FA`, and `0x2C7C2` after a
    /// throw).
    pub(super) fn tumble(&mut self, world: &mut World, fall: Fall) -> Result<bool, DataError> {
        let program = world.program;
        let thrown = fall == Fall::Throw;
        let drawn = self.impact.reaction == reaction::DRAWN
            && (fall == Fall::Launch || fall == Fall::LastHit && program.is_champion());
        let to_right = self.hit_to_right != drawn;
        // The flames, and the palette of the dust.
        let burns = match self.impact.reaction {
            _ if thrown => None,
            reaction::BURNED if program.is_super() => Some((0, effects::FIRE_PALETTE)),
            reaction::CRUSHED if program.is_super() => Some((0, effects::BLUE_FIRE_PALETTE)),
            reaction::BURNED => Some((program.at(FLAMES), effects::FIRE_PALETTE)),
            reaction::CRUSHED => Some((program.at(BLUE_FLAMES), effects::BLUE_FIRE_PALETTE)),
            _ => None,
        };
        // Only Dhalsim falls his own way.
        let backwards = thrown && self.toss == Toss::Back && self.character.style == Style::Dhalsim;
        let action = match fall {
            Fall::Throw if matches!(self.toss, Toss::Slam | Toss::High | Toss::Highest) => {
                Action::Slammed
            }
            Fall::Throw => Action::Thrown,
            _ if drawn => Action::Drawn,
            _ if self.impact.reaction == reaction::LAUNCHED => Action::Launched,
            _ if program.is_super() && matches!(self.impact.reaction, 0x26 | 0x2E | 0x34) => {
                Action::Launched
            }
            _ => Action::Tumble,
        };
        let action = if backwards { THROWN_BACK } else { 2 * action as u16 };
        let (flight, bounce) = match fall {
            Fall::Hit => (&TUMBLE, &BOUNCE),
            Fall::Launch => (&LAUNCHED, &BOUNCE),
            Fall::Throw if backwards => (&HIGH_BACK, Toss::Back.flights().1),
            Fall::Throw => self.toss.flights(),
            Fall::LastHit => (&DEFEAT, &DEFEAT_BOUNCE),
        };
        match self.tumble_phase {
            0 => {
                self.tumble_phase = 1;
                (self.wall_hit, self.wall_pause) = (false, 0);
                self.airborne = true;
                if !thrown {
                    self.set_pixel_y(self.pixel_y() + 16);
                }
                if program.is_super() && burns.is_some() {
                    let blue = self.impact.reaction == reaction::CRUSHED;
                    let variant = if blue { BLUE_FLAME } else { FLAME };
                    self.show(program, Action::KnockedInAir, variant)?;
                } else if let Some((flames, _)) = burns {
                    self.show_at(program, flames)?;
                } else {
                    self.show_entry(program, action, 0)?;
                }
            }
            1 => {
                self.hitstop = self.hitstop.saturating_sub(1);
                if self.hitstop == 0 {
                    self.tumble_phase = 2;
                    self.start_flight(flight, to_right);
                }
                self.thrown_left = self.velocity.0 < 0;
            }
            2 => {
                let ends = self.wall_pause == 1;
                if self.pause_at_wall() {
                    if !thrown {
                        self.advance_pose(program)?;
                    }
                    return Ok(false);
                } else if ends && thrown {
                    // After a throw, the pause takes one more step.
                    return Ok(false);
                }
                self.move_in_air();
                if self.bounce_on_wall() {
                    self.say(world, orders::FALL);
                    if thrown {
                        self.take_throw_damage();
                    }
                }
                if self.velocity.1 < 0 && self.touches_ground() {
                    if thrown {
                        self.take_throw_damage();
                    }
                    if program.is_only_champion() {
                        // It checks something of the machine from time to time (`0x2AA1A` there).
                        world.rng.next();
                    }
                    world.effects.push(Effect::fall_dust(
                        program,
                        self,
                        burns.map(|(_, palette)| palette),
                    ));
                    self.say(world, orders::FALL);
                    if thrown && self.toss == Toss::Down {
                        world.shake_ground();
                    }
                    self.tumble_phase = 3;
                    self.down_timer = 4;
                    self.airborne = false;
                    self.show_entry(program, action, 1)?;
                } else {
                    self.advance_pose(program)?;
                }
            }
            3 => {
                self.down_timer -= 1;
                if self.down_timer > 0 {
                    self.advance_pose(program)?;
                } else {
                    self.tumble_phase = 4;
                    self.start_flight(bounce, to_right);
                    self.show_entry(program, action, 2)?;
                }
            }
            4 => {
                self.move_in_air();
                if self.edge().is_some() {
                    self.velocity.0 = 0;
                }
                if self.touches_ground() {
                    self.tumble_phase = 5;
                    let back = thrown && self.toss == Toss::Back;
                    let direction = if to_right != back { 1 } else { -1 };
                    let far = thrown && self.toss == Toss::Far;
                    let speed = if far { FAR_SLIDE } else { SLIDE.0 };
                    self.velocity = (speed * direction, 0);
                    self.deceleration = (SLIDE.1 * direction, 0);
                    self.airborne = false;
                    self.show_entry(program, action, 3)?;
                } else {
                    self.advance_pose(program)?;
                }
            }
            _ => {
                let speed = self.velocity.0 - self.deceleration.0;
                self.velocity.0 = if (speed < 0) == (self.velocity.0 < 0) { speed } else { 0 };
                self.x += i32::from(self.velocity.0) << 8;
                self.advance_pose(program)?;
                return Ok(self.velocity.0 == 0 || self.edge().is_some());
            }
        }
        Ok(false)
    }

    fn take_throw_damage(&mut self) {
        let damage = core::mem::take(&mut self.throw_damage);
        self.health -= damage;
        self.settled_health -= damage;
        self.given_points += core::mem::take(&mut self.throw_points);
    }

    fn start_flight(&mut self, flight: &Flight, to_right: bool) {
        self.airborne = true;
        self.velocity = flight.speed;
        self.deceleration = (0, flight.gravity);
        if !to_right {
            self.velocity.0 = -self.velocity.0;
        }
        self.thrown_left = !to_right;
    }

    /// Waits after flying into the edge of the screen. Returns true until it ends.
    fn pause_at_wall(&mut self) -> bool {
        if self.wall_pause == 0 {
            return false;
        }
        self.wall_hit = true;
        self.wall_pause -= 1;
        self.wall_pause > 0
    }

    /// Stops at the edge of the screen, only once. Returns true when it does.
    fn bounce_on_wall(&mut self) -> bool {
        let stops = self.edge().is_some() && !self.wall_hit;
        if stops {
            self.wall_pause = 12;
            self.velocity = (0, self.velocity.1.min(0));
        }
        stops
    }

    /// When the edge of the screen stops a player, the recoil is for the opponent.
    fn push_from_wall(
        &mut self,
        program: &Program,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let push = byte(program, self.recoil)? as i8;
        if push < 0 {
            return Ok(());
        }
        self.recoil += 1;
        let push = i16::from(push);
        match self.edge() {
            _ if self.hit_from_far => {}
            Some(Wall::Left) if self.thrown_left => opponent.move_pixels(push),
            Some(Wall::Right) if !self.thrown_left => opponent.move_pixels(-push),
            _ => {}
        }
        Ok(())
    }

    /// The same for *Super Street Fighter II*, when the fall starts (`0x6CD2A`).
    fn draw_dizziness(&mut self, world: &mut World) -> Result<(), DataError> {
        if !self.stunned || !world.program.is_super() {
            return Ok(());
        }
        let list = &DIZZY_LISTS[usize::from(self.dizzy_times != 1)];
        let list = list[usize::from(world.rng.next() % 32)];
        let number = u32::from(world.rng.next() & 0x3E);
        let entry = world.program.at(DIZZY_TIMES) + 64 * u32::from(list) + number;
        self.dizzy_timer = word(world.program, entry)? as i16;
        for order in 0..3 {
            world.effects.push(Effect::small_star(list, order, self));
        }
        Ok(())
    }

    /// On reaching the floor, decides for how long the player will be dizzy.
    fn decide_dizzy(&mut self, world: &mut World) -> Result<(), DataError> {
        if core::mem::take(&mut self.stunned) {
            self.dizzy = true;
            if world.program.is_super() {
                // It was decided when the fall started.
                return Ok(());
            }
            let entry = world.program.at(DIZZY_TIMES) + u32::from(world.rng.next() & 0x3E);
            self.dizzy_timer = word(world.program, entry)? as i16;
            let long = self.dizzy_timer >= LONG_DIZZINESS;
            for number in 0..3 {
                world.effects.push(Effect::star(number, long, self));
            }
        }
        Ok(())
    }

    fn lie_down(&mut self, world: &World, state: fn(HurtPhase) -> State) -> Result<(), DataError> {
        self.down_timer -= 1;
        if self.down_timer > 0 {
            if world.program.is_super() {
                return self.advance_pose(world.program);
            }
            return Ok(());
        }
        self.state = state(HurtPhase::GetUp);
        self.shelter = DOWN_SHELTER;
        let late = core::mem::take(&mut self.revised.rises_late);
        self.show(world.program, Action::GetUp, late.into())
    }

    fn get_up(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        state: fn(HurtPhase) -> State,
    ) -> Result<(), DataError> {
        self.advance_pose(world.program)?;
        if self.pose_mark() == 0 {
            return Ok(());
        }
        self.draw_unthrowable(world)?;
        self.untouchable = false;
        if self.dizzy {
            self.state = state(HurtPhase::Dizzy);
            self.shown_dizzy = false;
            self.unthrowable = 0;
            return Ok(());
        }
        self.recovers = true;
        self.end_streak(opponent);
        self.cpu.last_chance = Chance::RISEN;
        self.start_standing(world, opponent)
    }

    fn draw_unthrowable(&mut self, world: &mut World) -> Result<(), DataError> {
        let entry = world.program.at(UNTHROWABLE) + u32::from(world.rng.next() % 32);
        self.unthrowable = byte(world.program, entry)?;
        Ok(())
    }

    /// Dizzy: moving the stick and pressing buttons makes it shorter (`0x2C4DC`).
    fn advance_dizzy(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        if self.celebrate(world)? {
            return Ok(());
        }
        if !self.shown_dizzy {
            self.shown_dizzy = true;
            self.shaken = 0;
            return self.show(program, Action::Dizzy, 0);
        }
        self.dizzy_timer -= 1;
        self.advance_pose(program)?;
        if self.dizzy_timer != 0 {
            let buttons = world.buttons;
            if self.cpu.plays {
                self.shaken += self.shake_off(world)?;
            } else if self.last_input & input::DIRECTIONS == 0
                && buttons.pressed & input::DIRECTIONS != 0
            {
                self.shaken += 2;
            }
            if buttons.pressed & input::ATTACKS != 0 {
                self.shaken += 1;
            }
            if self.shaken < 3 {
                return Ok(());
            }
            self.shaken = 0;
            self.dizzy_timer -= self.timer as i16;
            self.timer = 1;
            self.advance_pose(program)?;
            if self.dizzy_timer > 0 {
                return Ok(());
            }
        }
        self.dizzy = false;
        if program.is_super() {
            // Here too all the numbers of the table are the same.
            world.rng.next();
            self.stun_rest = STUN_REST;
            self.feat = Some(Feat::Recovery);
        }
        self.recovers = true;
        self.end_streak(opponent);
        self.cpu.last_chance = Chance::RISEN;
        self.start_standing(world, opponent)
    }
}
