//! What only Guile does: moves that charge, throws in the air, and attacks chosen when the button
//! is pressed.

use super::{
    Attack, Effect, Fighter, Special, SpecialPhase, State, World,
    attack::Area,
    effects::HIT_STRONG,
    fighter::{Action, AirThrowPhase, GuileAction, ThrowPhase},
    hit,
    hurt::Toss,
    input,
    motion::Readiness,
    revised::{self, by_game},
    score,
};
use crate::rom::Table;
use crate::{DataError, sound::orders};

/// Steps that a direction has to be held.
const CHARGE: u8 = 60;
/// How many steps can pass from there to the opposite direction, one of 32.
const RELEASE_WAITS: [Table; 2] = [Table(0x2_FF34), Table(0x3_00A2)];

/// Areas for throwing: center and half size.
pub(super) const THROW_AREA: Area = [-24, 53, 24, 16];
const AIR_THROW_AREA: Area = [-30, 56, 37, 36];
/// In *Champion Edition*, with a punch and with a kick.
const AIR_THROW_AREAS: [Area; 2] = [[-30, 72, 32, 16], [-30, 40, 32, 16]];
/// Entries of the table of damage, for throws.
const THROW_DAMAGE: u8 = 13;
const AIR_THROW_DAMAGE: u8 = 15;
/// In *Super Street Fighter II*, with a punch.
const SUPER_AIR_DAMAGE: u8 = 12;
/// For reaching the floor before letting the opponent go. It depends on their health.
const CRASH_DAMAGE: u8 = 0x20;
/// Pause of both players in the throws that crash.
const THROW_PAUSE: u8 = 12;
/// With the damage of a throw: it has other points if it is the last hit.
pub(super) const SCORES_MORE: u8 = 0x80;
/// The kick that jumps forward, in *Champion Edition*, and the steps on the ground after it.
pub(super) const HOP_KICK: u8 = 5;
const HOP_REST: u8 = 7;

/// Steps from the start of an attack in which a special move can replace it.
const CANCEL_STEPS: u8 = 5;
/// Marks of the poses in which that cannot be.
const NO_SPECIAL: u8 = 0x42;
const NO_FLASH_KICK: u8 = 0x24;
/// Steps that he stays still at the end of a sonic boom.
const RECOVERY: u8 = 15;
/// In *Super*, from the throw.
const REVISED_RECOVERY: u8 = 20;

/// Distances up to which each attack is the close one, by strength.
pub(super) const CLOSE_PUNCH: [u16; 3] = [0x14, 0x28, 0x3D];
pub(super) const CLOSE_KICK: [u16; 3] = [0, 0x26, 0x28];
/// The same for the two kicks that need a direction.
pub(super) const SIDE_KICK: [u16; 3] = [0, 0x33, 0x47];

/// Poses after winning one and two rounds, and in a bonus stage: which of 16 random numbers choose the second one.
pub(super) const SECOND_POSE: [u16; 3] = [0x1110, 0xEEEF, 0xAAAA];

/// How far a player is in a move that charges.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Charge {
    pub(super) phase: ChargePhase,
    /// Steps left to hold the direction.
    pub(super) hold: u8,
    /// Steps left for the opposite direction.
    pub(super) wait: u8,
    /// Steps left with this `reach`.
    pub(super) left: u8,
    /// Less with time: how strong the button can still be.
    pub(super) reach: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum ChargePhase {
    #[default]
    Idle,
    Holding,
    /// Held for long enough.
    Charged,
    /// The direction is no longer held.
    Released,
    /// The opposite one came. Only the button is missing.
    Button,
}

impl Charge {
    /// A step more without the move.
    pub(super) fn count(&mut self) {
        self.left = self.left.wrapping_sub(1);
        if self.left == 0 {
            self.reach = self.reach.wrapping_sub(2);
            if self.reach == 0 {
                self.phase = ChargePhase::Idle;
            } else {
                self.left = 2;
            }
        }
    }
}

impl Fighter {
    /// Follows both charges (`0x2FEB2` and `0x3001E`), and starts the move of one that ends.
    pub(super) fn follow_charges(&mut self, world: &mut World) -> Result<(), DataError> {
        self.follow_charge(world, Special::SonicBoom)?;
        self.follow_charge(world, Special::FlashKick)
    }

    fn follow_charge(&mut self, world: &mut World, special: Special) -> Result<(), DataError> {
        let kick = special == Special::FlashKick;
        let buttons = world.buttons;
        let direction = buttons.mirrored;
        // Away and forward, or down and up.
        let (holds, opposite, attacks) = if kick {
            (direction & input::DOWN != 0, direction & input::UP != 0, input::KICKS)
        } else {
            (direction & input::RIGHT != 0, direction == input::LEFT, input::PUNCHES)
        };
        let button = match buttons.pressed & attacks {
            0 => buttons.released & attacks,
            pressed => pressed,
        };
        let mut charge = self.charges[usize::from(kick)];
        let new = world.program.is_champion();
        let mut strength = self.strength;
        let mut tries = false;
        match charge.phase {
            ChargePhase::Idle => {
                charge = Charge { phase: ChargePhase::Holding, hold: CHARGE, ..Charge::default() };
            }
            ChargePhase::Holding if holds => {
                charge.hold -= 1;
                if charge.hold == 0 {
                    charge.phase = ChargePhase::Charged;
                }
            }
            ChargePhase::Holding => charge.hold = CHARGE,
            ChargePhase::Charged if holds => {}
            ChargePhase::Charged => {
                let address = world.program.at(RELEASE_WAITS[usize::from(kick)])
                    + u32::from(world.rng.next() % 32);
                charge.wait = world.program.u8(address).ok_or(DataError { address })?;
                charge.phase = ChargePhase::Released;
            }
            ChargePhase::Released => {
                charge.wait -= 1;
                if charge.wait == 0 {
                    charge.phase = ChargePhase::Idle;
                } else if opposite && (button == 0 || new) {
                    (charge.phase, charge.left, charge.reach) = (ChargePhase::Button, 8, 6);
                    strength = input::strength(button);
                    tries = button != 0;
                } else if opposite {
                    // A sonic boom keeps the strength of the last attack here.
                    if kick {
                        self.read_button(button);
                        strength = self.strength;
                    }
                    tries = true;
                }
            }
            ChargePhase::Button if button == 0 => charge.count(),
            ChargePhase::Button => {
                strength = input::strength(button);
                if !new {
                    self.read_button(button);
                }
                tries = 2 * strength + 2 <= charge.reach;
                if !tries {
                    charge.count();
                }
            }
        }
        if tries {
            if self.can_do(world, special) {
                charge.phase = ChargePhase::Idle;
                self.start_charged(world, special, strength);
            } else {
                if self.readiness(world) == Readiness::Hurt && self.has_way(world, special) {
                    self.waiting_special = self.waiting_special.or(Some((special, button)));
                }
                charge.count();
            }
        }
        self.charges[usize::from(kick)] = charge;
        Ok(())
    }

    /// Whether a special move can start (`0x2FE4A` and `0x2FE6E`).
    fn can_do(&self, world: &World, special: Special) -> bool {
        if world.program.is_champion() {
            return self.readiness(world) == Readiness::Free && self.has_way(world, special);
        }
        let mark = self.pose_mark();
        let ready = match special {
            Special::FlashKick => mark != NO_FLASH_KICK,
            _ => world.projectiles.of(self.player).is_none(),
        };
        ready && self.is_free(world) && mark != NO_SPECIAL && self.attack_steps <= CANCEL_STEPS
    }

    /// There is only one sonic boom of each player at a time.
    fn has_way(&self, world: &World, special: Special) -> bool {
        special == Special::FlashKick || world.projectiles.of(self.player).is_none()
    }

    pub(super) fn start_charged(&mut self, world: &World, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.charges[usize::from(kind == Special::FlashKick)].phase = ChargePhase::Idle;
        self.special_strength = strength;
        self.count_attack();
        self.count_special();
        // The opponent guards against a sonic boom only when it is in the air.
        self.attacking |= kind == Special::FlashKick || world.program.is_champion();
    }

    /// Reads the button of an attack (`0x2FE0A`). Returns false if there is none.
    fn choose_attack(&mut self, world: &mut World) -> Result<bool, DataError> {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed == 0 {
            return Ok(false);
        }
        self.read_button(pressed);
        if hit::lucky(world.program, world.rng)? {
            let special = if self.kick { Special::FlashKick } else { Special::SonicBoom };
            if self.can_do(world, special) {
                self.start_charged(world, special, self.strength);
            }
        }
        Ok(true)
    }

    fn swing(&self, world: &mut World) {
        world.sounds.push(orders::SWING + u16::from(self.strength));
    }

    /// Shows an action and asks for its sound. The original leaves part of the address of the
    /// animation in the high byte of the order.
    pub(super) fn swing_with(
        &mut self,
        world: &mut World,
        action: u16,
        variant: u8,
        strength: u16,
    ) -> Result<(), DataError> {
        let offset = self.show_entry(world.program, action, variant)?;
        world.sounds.push(offset & 0xFF00 | (orders::SWING + strength));
        Ok(())
    }

    /// Chooses an attack standing (`0x301BA`).
    pub(super) fn guile_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.choose_attack(world)? {
            return Ok(false);
        } else if matches!(self.state, State::Special { .. }) {
            return Ok(true);
        }
        self.count_attack();
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let near = |limits: [u16; 3]| distance < limits[strength];
        let aims = strength > 0 && (world.sideways() || world.up());
        let mut kind = Attack::Standing;
        self.variant = if self.kick {
            match self.strength {
                0 => 0,
                1 if aims && world.program.is_champion() => HOP_KICK,
                _ if aims && near(SIDE_KICK) => 4 + self.strength,
                _ => 2 * self.strength - u8::from(near(CLOSE_KICK)),
            }
        } else if aims && self.grab(opponent, world.program, THROW_AREA, false)? {
            kind = Attack::Throw(ThrowPhase::Hold);
            5 + self.strength
        } else {
            // In *Champion Edition* the weakest one is always the same.
            let only = self.strength == 0 && world.program.is_champion();
            2 * self.strength + u8::from(!only && !near(CLOSE_PUNCH))
        };
        if kind == Attack::Standing {
            self.swing(world);
        }
        self.start_attack(kind);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x30346`).
    pub(super) fn guile_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.choose_attack(world)? {
            return Ok(false);
        } else if matches!(self.state, State::Special { .. }) {
            return Ok(true);
        }
        self.count_attack();
        self.variant = self.strength;
        // The strongest kick sounds later.
        if !self.kick || self.strength < 2 {
            self.swing(world);
        }
        self.start_attack(Attack::Crouching);
        Ok(true)
    }

    /// Chooses an attack in the air (`0x303EA`), which can be a throw.
    pub(super) fn guile_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.choose_attack(world)? {
            return Ok(false);
        }
        self.count_attack();
        let aims = world.sideways() || world.down();
        self.start_guile_in_air(world, opponent, aims)?;
        Ok(true)
    }

    pub(super) fn start_guile_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        aims: bool,
    ) -> Result<(), DataError> {
        let height = self.pixel_y() - Self::GROUND;
        let high = !(0..if self.velocity.1 < 0 { 0x30 } else { 0x20 }).contains(&height);
        let area = if world.program.is_champion() {
            AIR_THROW_AREAS[usize::from(self.kick)]
        } else {
            AIR_THROW_AREA
        };
        if self.strength > 0 && high && aims && self.grab(opponent, world.program, area, true)? {
            self.variant = self.kick.into();
            self.start_attack(Attack::AirThrow(AirThrowPhase::Hold));
            return Ok(());
        }
        let straight = self.velocity.0 == 0;
        let (action, variants) = if self.kick {
            (Action::JumpKick, [[2, 0], [3, 1], [5, 4]])
        } else {
            (Action::JumpPunch, [[0, 3], [1, 4], [2, 5]])
        };
        self.variant = variants[usize::from(self.strength)][usize::from(straight)];
        self.show(world.program, action, self.variant)?;
        self.swing(world);
        Ok(())
    }

    /// Advances an attack (`0x30626`).
    pub(super) fn advance_guile_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.attack_steps = self.attack_steps.wrapping_add(1);
        let crouching = match kind {
            Attack::Throw(phase) => {
                return self.advance_guile_throw(world, opponent, phase, started);
            }
            Attack::AirThrow(phase) if self.kick => {
                return self.advance_air_slam(world, opponent, phase, started);
            }
            Attack::AirThrow(phase) => {
                return self.advance_air_throw(world, opponent, phase, started);
            }
            Attack::Standing | Attack::Stomp => false,
            Attack::Crouching => true,
        };
        let program = world.program;
        let action = match (crouching, self.kick) {
            (false, false) => Action::Punch,
            (false, true) => Action::Kick,
            (true, false) => Action::CrouchPunch,
            (true, true) => Action::CrouchKick,
        };
        let hops = program.is_champion() && !crouching && self.kick && self.variant == HOP_KICK;
        if !started {
            self.state = State::Attack { kind, started: true };
            if hops {
                self.start_hop();
            }
            return self.show(program, action, self.variant);
        } else if hops {
            return self.advance_hop(world, opponent);
        }
        let mark = self.pose_mark();
        if crouching && self.kick && self.variant > 0 && mark > 0 {
            world.sounds.push(orders::SWING + if mark == 1 { 1 } else { 2 });
        }
        if self.animation_ended() {
            self.attack_steps = 0;
            return if crouching {
                self.stay_down(world, opponent)
            } else {
                self.start_standing(world, opponent)
            };
        }
        let repeats =
            self.variant == 0 || (action as u8 == Action::Punch as u8 && self.variant == 1);
        let again = world.buttons.pressed & input::attack(self.kick, 0) != 0;
        if !repeats || mark == 0 || !again {
            return self.advance_pose(program);
        }
        if self.leave_attack(world, opponent, kind)? {
            return Ok(());
        }
        // It can hit again.
        self.count_attack();
        opponent.hit_by = 0;
        if action as u8 == Action::Punch as u8 {
            let far = world.distance as u16 >= CLOSE_PUNCH[0];
            self.variant = u8::from(far && !program.is_champion());
        }
        if crouching && self.kick {
            self.state = State::Attack { kind, started: false };
        }
        self.swing_with(world, 2 * action as u16, self.variant, 0)
    }

    /// The kick that jumps, in *Champion Edition* (`0x4013C` there).
    pub(super) fn start_hop(&mut self) {
        self.velocity = (self.mirrored(-0x400), 0x600);
        self.deceleration = (0, 0x80);
        (self.airborne, self.hop) = (true, 0);
    }

    pub(super) fn advance_hop(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.hop > 0 {
            self.hop -= 1;
            return match self.hop {
                0 if self.cpu.plays => self.end_cpu_attack(world, opponent),
                0 => self.start_standing(world, opponent),
                _ => Ok(()),
            };
        }
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            (self.airborne, self.attacking, self.hop) = (false, false, HOP_REST);
            world.sounds.push(orders::LAND);
            return self.show(world.program, Action::Land, 0);
        }
        self.advance_pose(world.program)
    }

    /// Throws on the ground (`0x3072A` and `0x3079E`): over the shoulder, or against the floor.
    pub(super) fn advance_guile_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        let slams = self.variant == 7;
        if !started {
            self.state = state(ThrowPhase::Hold);
            let side = if slams { input::LEFT } else { input::RIGHT };
            self.faces_right = world.buttons.held & side == 0;
            return self.show(world.program, Action::Punch, self.variant);
        }
        let lets_go = if slams { self.pose_mark() != 0 } else { self.reaches_mark(world) };
        if phase == ThrowPhase::Hold && lets_go {
            self.state = state(ThrowPhase::End);
            let damage = by_game(world.program, THROW_DAMAGE, revised::THROW_DAMAGE);
            if slams {
                let place = (HIT_STRONG, (-0x80, 0));
                return self.slam(world, opponent, damage, Toss::Slam, place);
            }
            return self.release(world, opponent, !self.faces_right, damage, Toss::Normal);
        }
        if phase == ThrowPhase::End && self.animation_ended() {
            self.faces_right ^= !slams;
            self.opponent_at_right = self.faces_right;
            self.attack_steps = 0;
            return self.finish_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    fn end_air_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.attack_steps = 0;
        self.cpu.stop_jumping();
        self.finish_on_feet(world, opponent)
    }

    /// Holds somebody in the air, turning to the side of the stick.
    fn hold_in_air(&mut self, world: &World) -> Result<(), DataError> {
        self.state = State::Attack { kind: Attack::AirThrow(AirThrowPhase::Hold), started: true };
        let stick = world.buttons.mirrored;
        if self.cpu.plays {
            self.faces_right = self.cpu.throws_to_right() != self.kick;
        } else if stick & (input::LEFT | input::RIGHT | input::UP) != 0 && stick & input::LEFT == 0
        {
            self.faces_right = !self.faces_right;
        }
        self.opponent_at_right = self.faces_right;
        self.hitstop = THROW_PAUSE;
        self.show_guile(world.program, GuileAction::AirThrow, self.variant)
    }

    /// The throw in the air with a punch (`0x30A9A`).
    pub(super) fn advance_air_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: AirThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::AirThrow(phase), started: true };
        match phase {
            AirThrowPhase::Hold => {
                if !started {
                    self.hold_in_air(world)?;
                } else {
                    self.advance_pose(program)?;
                    if self.animation_ended() {
                        self.state = state(AirThrowPhase::Fall);
                        let to_right = self.faces_right;
                        // Only that of a person is worth less.
                        let damage = if self.cpu.plays {
                            AIR_THROW_DAMAGE
                        } else {
                            by_game(program, AIR_THROW_DAMAGE, SUPER_AIR_DAMAGE)
                        };
                        self.release(world, opponent, to_right, damage, Toss::Down)?;
                    }
                }
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.state = state(AirThrowPhase::Crash);
                    self.show_guile(program, GuileAction::Crash, 0)?;
                }
                Ok(())
            }
            AirThrowPhase::Fall => {
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.end_air_throw(world, opponent);
                }
                self.move_in_air();
                Ok(())
            }
            _ => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    let to_right = self.faces_right;
                    let damage = if program.is_super() && self.cpu.plays {
                        CRASH_DAMAGE
                    } else if program.is_super() {
                        SUPER_AIR_DAMAGE
                    } else if program.is_champion() {
                        AIR_THROW_DAMAGE
                    } else {
                        CRASH_DAMAGE
                    };
                    self.release(world, opponent, to_right, damage, Toss::Normal)?;
                    return self.end_air_throw(world, opponent);
                }
                Ok(())
            }
        }
    }

    /// The throw in the air with a kick (`0x30B66`), which goes down with the opponent.
    pub(super) fn advance_air_slam(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: AirThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::AirThrow(phase), started: true };
        match phase {
            AirThrowPhase::Hold if !started => {
                self.hold_in_air(world)?;
                self.velocity = (0, self.velocity.1.min(0));
                self.move_in_air();
            }
            AirThrowPhase::Hold => {
                self.advance_pose(program)?;
                self.move_in_air();
                if self.touches_ground() {
                    self.state = state(AirThrowPhase::Crash);
                    self.show_guile(program, GuileAction::Slam, 0)?;
                }
            }
            AirThrowPhase::Crash => {
                self.state = state(AirThrowPhase::End);
                let place = (HIT_STRONG, (-0x10, 0x3C));
                self.slam(world, opponent, AIR_THROW_DAMAGE, Toss::Back, place)?;
            }
            _ => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    self.attack_steps = 0;
                    self.cpu.stop_jumping();
                    self.finish_attack(world, opponent)?;
                }
            }
        }
        Ok(())
    }

    /// Throws the opponent against the floor (`0x326E`), which takes the health at once.
    pub(super) fn slam(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        damage: u8,
        toss: Toss,
        spark: (u8, (i16, i16)),
    ) -> Result<(), DataError> {
        self.slam_with(world, opponent, (damage, None), toss, spark)
    }

    /// The same, with the best score for winning with it and random damage. *Super Street Fighter
    /// II* does it with some of the holds (`0x48EE`).
    pub(super) fn slam_with_spread(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        (damage, spread): (u8, [u8; 2]),
        toss: Toss,
        spark: (u8, (i16, i16)),
    ) -> Result<(), DataError> {
        self.slam_with(world, opponent, (damage | SCORES_MORE, Some(spread)), toss, spark)
    }

    fn slam_with(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        (damage, spread): (u8, Option<[u8; 2]>),
        toss: Toss,
        (spark, (x, y)): (u8, (i16, i16)),
    ) -> Result<(), DataError> {
        (self.hitstop, opponent.hitstop) = (THROW_PAUSE, THROW_PAUSE);
        opponent.hit_to_right = self.faces_right;
        let at = (self.pixel_x() + self.mirrored(x), self.pixel_y() + y);
        let owner = self.player.into();
        world.effects.push(Effect::spark(spark, owner, at, opponent.faces_right));
        world.sounds.push(orders::FALL);
        if world.outcome.is_none() && !world.is_show {
            let entry = damage & !SCORES_MORE;
            let (mut taken, mut points) = self.throw_damage(world.program, opponent, entry)?;
            if let Some([healthy, hurt]) = spread {
                let spread = if self.health >= 60 { healthy } else { hurt };
                taken = hit::spread_throw(
                    world.program,
                    (entry, self.level),
                    spread,
                    opponent,
                    world.rng,
                )?;
            }
            if damage & SCORES_MORE != 0 && opponent.health < taken {
                points = score::attack_points(world.program, entry, true)?;
            }
            opponent.health -= taken;
            opponent.settled_health -= taken;
            opponent.given_points += points;
            if opponent.health < 0 {
                opponent.lose_by_throw(world);
            }
        }
        self.let_go(world, opponent, toss)?;
        world.shake_ground();
        Ok(())
    }

    /// The sonic boom (`0x30C4A`).
    pub(super) fn advance_sonic_boom(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let state = |phase| State::Special { kind: Special::SonicBoom, phase };
        match phase {
            SpecialPhase::Start | SpecialPhase::Aim => {
                if phase == SpecialPhase::Start {
                    self.state = state(SpecialPhase::Aim);
                    self.show_guile(world.program, GuileAction::SonicBoom, self.special_strength)?;
                    world.sounds.push(orders::SONIC_BOOM);
                    if self.cpu.plays && world.program.is_super() {
                        return Ok(());
                    }
                }
                let throws = if world.program.is_champion() {
                    self.pose_mark() != 0
                } else {
                    self.pose.flags >> 8 == 1
                };
                if throws {
                    let new = world.program.is_champion();
                    let strength = if new { self.special_strength } else { self.strength };
                    world.projectiles.throw(self, strength);
                    self.state = state(SpecialPhase::Prepare);
                    if world.program.is_super() {
                        self.state = state(SpecialPhase::End);
                        self.special_timer = REVISED_RECOVERY;
                    }
                }
            }
            SpecialPhase::Prepare => {
                if self.animation_ended() {
                    self.state = state(SpecialPhase::End);
                    self.special_timer = RECOVERY;
                }
            }
            _ if self.special_timer == 0 => {
                self.attack_steps = 0;
                return self.finish_attack(world, opponent);
            }
            _ => self.special_timer -= 1,
        }
        self.advance_pose(world.program)
    }

    fn leave_ground_with_kick(&mut self) {
        let speed = 0x800 + 0x100 * i16::from(self.special_strength);
        self.velocity = (self.mirrored(-0x180), speed);
        self.deceleration = (0, 0x60);
        self.airborne = true;
    }

    /// The flash kick (`0x30CE6`).
    pub(super) fn advance_flash_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let new = world.program.is_champion();
        let state = |phase| State::Special { kind: Special::FlashKick, phase };
        if phase == SpecialPhase::Start {
            self.state = state(if new { SpecialPhase::Aim } else { SpecialPhase::Rise });
            self.leave_ground_with_kick();
            let strength = self.special_strength;
            self.swing_with(world, 2 * GuileAction::FlashKick as u16, strength, 2)?;
        } else if new && phase == SpecialPhase::Aim {
            // He waits on the ground for his pose (`0x406D8` there).
            if self.pose_mark() != 0 {
                self.state = state(SpecialPhase::Rise);
            }
        } else if new && phase == SpecialPhase::Rise {
            self.move_in_air();
            if self.velocity.1 < 0 && self.touches_ground() {
                self.state = state(SpecialPhase::Land);
                self.airborne = false;
                world.sounds.push(orders::LAND);
            } else if self.velocity.1 < 0 && self.pose_mark() != 0 {
                // The pose for the ground waits until he gets there.
                return Ok(());
            }
        } else if new && phase == SpecialPhase::Land {
            if self.animation_ended() {
                self.state = state(SpecialPhase::End);
                return Ok(());
            }
        } else if new {
            return self.finish_attack(world, opponent);
        } else if phase == SpecialPhase::Prepare {
            // Only the computer has this part.
            self.state = State::Special { kind: Special::FlashKick, phase: SpecialPhase::Rise };
            self.leave_ground_with_kick();
        } else if self.pose.flags >> 8 != 1 {
            self.move_in_air();
            if self.velocity.1 < 0 && self.touches_ground() {
                self.attack_steps = 0;
                return self.finish_on_feet(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_charge_waits_for_the_button_and_the_weak_ones_have_longer() {
        let mut charge =
            Charge { phase: ChargePhase::Button, left: 8, reach: 6, ..Charge::default() };
        let mut reaches = [0; 7];
        while charge.phase == ChargePhase::Button {
            reaches[usize::from(charge.reach)] += 1;
            charge.count();
        }
        assert_eq!(reaches, [0, 0, 2, 0, 2, 0, 8]);
        assert_eq!(charge.phase, ChargePhase::Idle);
    }
}
