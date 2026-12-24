//! What only Zangief does: many ways to hold the opponent, and turning with his arms open. His
//! attacks are chosen when the button is pressed, like those of Guile.

use super::{
    Attack, Effect, Fighter, Special, SpecialPhase, State, World,
    attack::Area,
    effects::HIT_STRONG,
    fighter::{Action, ThrowPhase},
    guile::SCORES_MORE,
    hit,
    hurt::Toss,
    input,
    motion::Readiness,
    revised::Grapple,
};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
};

/// How many steps can pass between two directions of the turn of the stick, one of 32.
const TURN_WAITS: Table = Table(0x2_EBEA);
/// Steps after the turn in which each punch can start the piledriver, less one, and all of them.
const TURN_LEFT: [u8; 3] = [u8::MAX, 10, 8];
const TURN_STEPS: u8 = 14;
/// Steps from the start of an attack in which the piledriver can replace it.
const CANCEL_STEPS: u8 = 5;
/// Which of 32 random numbers make a lariat out of any punch. The others, a piledriver.
const LUCKY_LARIAT: u32 = 0x2284_4224;

pub(super) const PILEDRIVER_AREA: Area = [-47, 56, 64, 63];
/// The same for all the other holds.
pub(super) const AREA: Area = [-37, 53, 37, 16];
/// Distances up to which he throws, and up to which he claws. Those of the kicks, and the ones up to
/// which the punches and the kicks are close.
pub(super) const THROW_DISTANCE: u16 = 0x28;
pub(super) const CLAW_DISTANCE: u16 = 0x38;
pub(super) const KICK_THROW_DISTANCE: u16 = 0x30;
const CLOSE_PUNCH: u16 = 0x28;
const CLOSE_KICK: [u16; 3] = [0x20, 0x38, 0x38];

/// Entries of the table of damage.
const THROW_DAMAGE: u8 = 13;
const CROUCHED_DAMAGE: u8 = 12;
const PILEDRIVER_DAMAGE: u8 = 16;
/// The first time, and the others.
const CLAW_DAMAGE: [u8; 2] = [5, 10];
/// The most steps of each claw: with a medium and a strong punch, and the same crouching.
const CLAW_STEPS: [u16; 4] = [180, 150, 180, 180];
/// Its spark, where, from his feet, and its sound.
const CLAW_SPARKS: [(u8, (i16, i16), u16); 4] =
    [(1, (-85, 85), 0x46), (2, (-42, 82), 0x2C), (1, (-79, 72), 0x47), (2, (-79, 72), 0x47)];

pub(super) const LARIAT_STEPS: u8 = 60;
/// In *Champion Edition*: how much he moves while he turns, and steps between two clouds of dust.
const LARIAT_SPEED: i32 = 0x1_4000;
const LARIAT_DUST: u8 = 28;
const LARIAT_SOUND: u16 = 0x3C;
/// Steps with the opponent already thrown.
const THROW_STEPS: u8 = 20;

/// Speed and gravity of his jumps with somebody and of what follows.
const GRAVITY: i16 = 0x48;
const SUPLEX: (i16, i16) = (0x200, 0x600);
const SUPLEX_REBOUND: (i16, i16) = (0x280, 0x280);
const PILEDRIVER: (i16, i16) = (0x100, 0x800);
const PILEDRIVER_REBOUND: (i16, i16) = (0x280, 0x300);
/// The same in *Champion Edition*, with the gravities: while he goes up, down, and after it.
const CHAMPION_PILEDRIVER: (i16, i16) = (0x100, 0x700);
const CHAMPION_REBOUND: (i16, i16) = (0x300, 0x800);
const CHAMPION_GRAVITIES: [i16; 3] = [0x28, 0x90, 0x60];
const HIGHEST_SOUND: u16 = 0x27;

/// His voice, for the throws from the side and from the front, and the rest.
pub(super) const SIDE_SHOUT: u16 = 0x46;
pub(super) const SHOUT: u16 = 0x47;

/// Poses after winning one and two rounds, and in a bonus stage: which of 16 random numbers choose the first one.
const FIRST_POSE: [u16; 3] = [0x1044, 0xEFBB, 0x5555];

/// Actions that are not at the same place as those of Ryu.
#[derive(Clone, Copy)]
enum ZangiefAction {
    /// Up and down.
    Piledriver = 38,
    /// Two variants.
    Victory = 39,
}

/// What the original keeps for his moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Zangief {
    turn: Turn,
    /// The same for the kicks, in *Super Street Fighter II*.
    kick_turn: Turn,
    pub(super) grapple: Grapple,
    /// Steps left in which the piledriver can start.
    window: u8,
    /// Its strength, and to which side.
    pub(super) strength: u8,
    pub(super) to_right: bool,
    pub(super) crouching: bool,
    /// The attack can start again with the same button.
    pub(super) repeats: bool,
    /// Part of a throw.
    pub(super) phase: u8,
    pub(super) timer: u8,
    /// The pose of the suplex waits for the floor.
    pub(super) waits: bool,
    pub(in crate::fight) dust_wait: u8,
}

/// The turn of the stick for the piledriver. It does not need the diagonals.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Turn {
    first: u16,
    second: u16,
    phase: TurnPhase,
    /// Steps left for the next direction, and then steps since the last one.
    pub(super) wait: u8,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum TurnPhase {
    #[default]
    None,
    One,
    Two,
    Three,
    Done,
}

/// What happens after trying the piledriver.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Attempt {
    Starts,
    Fails,
    /// The original goes on with whatever attack was the last one.
    Repeats,
}

fn opposite(direction: u16) -> u16 {
    const X: u16 = input::LEFT | input::RIGHT;
    const Y: u16 = input::UP | input::DOWN;
    direction ^ if direction & X != 0 { X } else { Y }
}

impl Zangief {
    pub(super) fn turn_of(&mut self, kick: bool) -> &mut Turn {
        if kick { &mut self.kick_turn } else { &mut self.turn }
    }
}

impl Turn {
    pub(super) fn forget(&mut self) {
        self.phase = TurnPhase::None;
    }

    /// Follows the stick (`0x2E902`). Returns true once the turn is done.
    pub(super) fn follow(
        &mut self,
        program: &Program,
        held: u16,
        rng: &mut Rng,
    ) -> Result<bool, DataError> {
        if self.phase == TurnPhase::Done {
            return Ok(true);
        }
        if self.phase != TurnPhase::None {
            self.wait -= 1;
            if self.wait == 0 {
                self.phase = TurnPhase::None;
                return Ok(false);
            }
        }
        let direction = held & input::DIRECTIONS;
        let across = |one: u16, two: u16| {
            let sides = input::LEFT | input::RIGHT;
            two.is_power_of_two() && (one & sides == 0) != (two & sides == 0)
        };
        self.phase = match self.phase {
            TurnPhase::None if direction.is_power_of_two() => {
                self.first = direction;
                TurnPhase::One
            }
            TurnPhase::One if across(self.first, direction) => {
                self.second = direction;
                TurnPhase::Two
            }
            TurnPhase::Two if direction == opposite(self.first) => TurnPhase::Three,
            TurnPhase::Three if direction == opposite(self.second) => {
                (self.phase, self.wait) = (TurnPhase::Done, 0);
                return Ok(true);
            }
            _ => return Ok(false),
        };
        let address = program.at(TURN_WAITS) + u32::from(rng.next() % 32);
        self.wait = program.u8(address).ok_or(DataError { address })?;
        Ok(false)
    }
}

impl Fighter {
    /// Follows the stick and the punches for the piledriver.
    pub(super) fn follow_zangief(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.follow_revised_zangief(world, opponent);
        }
        let buttons = world.buttons;
        let new = world.program.is_champion();
        if new && buttons.pressed & input::PUNCHES == input::PUNCHES {
            match self.readiness(world) {
                Readiness::Free => {
                    self.start_zangief_special(world, opponent, Special::Lariat, 0)?;
                }
                Readiness::Hurt => {
                    self.waiting_special = Some((Special::Lariat, input::PUNCHES));
                }
                Readiness::Busy => {}
            }
        }
        if !self.zangief.turn.follow(world.program, buttons.held, world.rng)? {
            return Ok(());
        }
        let pressed = buttons.pressed & input::PUNCHES;
        let punches = if pressed != 0 { pressed } else { buttons.released & input::PUNCHES };
        if punches != 0 {
            let attempt = self.start_piledriver(world, opponent, punches)?;
            if !new || attempt == Attempt::Repeats {
                return Ok(());
            } else if attempt == Attempt::Starts {
                self.zangief.turn.phase = TurnPhase::None;
                return Ok(());
            }
        }
        self.zangief.turn.wait += 1;
        if self.zangief.turn.wait >= TURN_STEPS {
            self.zangief.turn.phase = TurnPhase::None;
        }
        Ok(())
    }

    /// Starts the piledriver, if he can (`0x2EA18`).
    fn start_piledriver(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        punches: u16,
    ) -> Result<Attempt, DataError> {
        let wait = self.zangief.turn.wait;
        let strength = (0..3).find(|&strength| {
            wait <= TURN_LEFT[usize::from(strength)]
                && punches & input::attack(false, strength) != 0
        });
        let Some(strength) = strength else { return Ok(Attempt::Repeats) };
        self.zangief.strength = strength;
        if world.program.is_champion() {
            let ready = self.readiness(world);
            if ready == Readiness::Free
                && self.start_zangief_special(world, opponent, Special::Piledriver, strength)?
            {
                return Ok(Attempt::Starts);
            } else if ready == Readiness::Hurt {
                let button = input::attack(false, strength);
                self.waiting_special = self.waiting_special.or(Some((Special::Piledriver, button)));
            }
            return Ok(Attempt::Fails);
        } else if !self.is_free(world) {
            return Ok(Attempt::Repeats);
        } else if self.zangief.window == 0
            || !self.grab(opponent, world.program, PILEDRIVER_AREA, false)?
        {
            return Ok(Attempt::Fails);
        }
        self.start_turning(world, Special::Piledriver);
        Ok(Attempt::Starts)
    }

    fn start_turning(&mut self, world: &World, kind: Special) {
        self.zangief.to_right = world.buttons.held & input::RIGHT != 0;
        (self.zangief.phase, self.zangief.dust_wait) = (0, 0);
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.attacking = true;
    }

    /// Starts a special move of *Champion Edition*. The piledriver needs the opponent near.
    pub(super) fn start_zangief_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        strength: u8,
    ) -> Result<bool, DataError> {
        if world.program.is_super() {
            return self.start_grapple(world, opponent, kind, strength).map(|()| true);
        }
        if kind == Special::Lariat {
            world.sounds.push(SHOUT);
        } else if !self.grab(opponent, world.program, PILEDRIVER_AREA, false)? {
            return Ok(false);
        }
        self.start_turning(world, kind);
        Ok(true)
    }

    /// Reads the button of an attack (`0x2DC60`). Returns false if there is none.
    fn read_zangief_button(&mut self, world: &World, crouching: bool) -> bool {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed == 0 {
            self.zangief.window = CANCEL_STEPS;
            return false;
        }
        self.read_button(pressed);
        (self.zangief.crouching, self.zangief.repeats) = (crouching, false);
        true
    }

    /// Chooses an attack standing (`0x2DCAA`).
    pub(super) fn zangief_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_zangief_button(world, false) {
            return Ok(false);
        }
        self.count_attack();
        let program = world.program;
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let aims = world.sideways() || world.up();
        if self.kick {
            if strength > 0
                && aims
                && distance <= KICK_THROW_DISTANCE
                && self.grab(opponent, program, AREA, false)?
            {
                self.variant = 5 + self.strength;
                self.start_attack(Attack::Throw(ThrowPhase::Hold));
                return Ok(true);
            }
            let near = distance <= CLOSE_KICK[strength];
            self.variant = [[0, 1], [3, 2], [4, 5]][strength][usize::from(near)];
            self.swing_as(world, self.strength);
            self.start_attack(Attack::Standing);
            return Ok(true);
        }
        let punches = world.buttons.pressed & input::PUNCHES;
        let mut turns = punches == input::PUNCHES && !program.is_champion();
        if hit::lucky(program, world.rng)? {
            turns = LUCKY_LARIAT >> (world.rng.next() % 32) & 1 == 0;
            if !turns {
                return match self.start_piledriver(world, opponent, punches)? {
                    Attempt::Starts => Ok(true),
                    Attempt::Fails => Ok(false),
                    Attempt::Repeats => {
                        self.start_attack(Attack::Standing);
                        Ok(true)
                    }
                };
            }
        }
        if turns {
            self.variant = 8;
            world.sounds.push(SHOUT);
            self.start_attack(Attack::Standing);
            return Ok(true);
        } else if strength > 0
            && aims
            && distance <= CLAW_DISTANCE
            && self.grab(opponent, program, AREA, false)?
        {
            let claws = distance > THROW_DISTANCE;
            self.variant = 2 * self.strength + 2 + u8::from(claws);
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.swing_as(world, self.strength);
        self.variant = if strength == 0 {
            self.zangief.repeats = true;
            u8::from(distance > CLOSE_PUNCH)
        } else {
            1 + self.strength
        };
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x2DF4A`). He holds from near even without the stick.
    pub(super) fn zangief_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_zangief_button(world, true) {
            return Ok(false);
        }
        let distance = world.distance as u16;
        if !self.kick
            && self.strength > 0
            && distance <= CLAW_DISTANCE
            && self.grab(opponent, world.program, AREA, false)?
        {
            let claws = distance > THROW_DISTANCE;
            self.variant = 2 + self.strength + if claws { 2 } else { 0 };
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        self.variant = self.strength;
        self.zangief.repeats = self.strength == 0 && !(self.kick && world.program.is_champion());
        self.swing_as(world, self.strength);
        self.start_attack(Attack::Crouching);
        Ok(true)
    }

    /// Chooses an attack in the air (`0x2E0DA`).
    pub(super) fn zangief_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.read_zangief_button(world, false) {
            return Ok(false);
        }
        let straight = self.velocity.0 == 0;
        let strength = self.strength;
        // The stick changes some of the punches, which then make no sound.
        let (variant, sounds) = match (self.kick, strength, straight) {
            (true, ..) => (strength + if straight { 0 } else { 3 }, true),
            (false, 0, _) => (if straight { 0 } else { 7 }, true),
            (false, 1, false) => (1, true),
            (false, 1, true) if world.up() => (2, false),
            (false, 1, true) => (8, true),
            (false, _, true) if world.up() => (4, false),
            (false, _, true) => (3, true),
            (false, _, false) if world.down() => (6, false),
            (false, _, false) => (5, true),
        };
        self.variant = variant;
        if sounds {
            self.swing_as(world, strength);
        }
        let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
        self.show(world.program, action, variant)?;
        Ok(true)
    }

    pub(super) fn swing_as(&self, world: &mut World, strength: u8) {
        world.sounds.push(orders::SWING + u16::from(strength));
    }

    /// Advances an attack (`0x2E210`).
    pub(super) fn advance_zangief_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.zangief.window = self.zangief.window.saturating_sub(1);
        let kind = if self.cpu.plays && self.zangief.crouching { Attack::Crouching } else { kind };
        self.state = State::Attack { kind, started: true };
        let action = match (self.zangief.crouching, self.kick) {
            (false, false) => Action::Punch,
            (false, true) => Action::Kick,
            (true, false) => Action::CrouchPunch,
            (true, true) => Action::CrouchKick,
        };
        if !started {
            self.zangief.phase = 0;
        }
        match (self.zangief.crouching, self.kick, self.variant) {
            (false, false, 4) => self.advance_suplex(world, opponent, started),
            (false, false, 5) => self.advance_claw(world, opponent, action, 0, started),
            (false, false, 7) => self.advance_claw(world, opponent, action, 1, started),
            (true, false, 5) => self.advance_claw(world, opponent, action, 2, started),
            (true, false, 6) => self.advance_claw(world, opponent, action, 3, started),
            (false, false, 8) => self.advance_lariat(world, opponent, started),
            (false, false, 6) | (false, true, 6 | 7) => {
                self.advance_side_throw(world, opponent, action, started)
            }
            (true, false, 3 | 4) => self.advance_low_throw(world, opponent, started),
            _ if self.cpu.plays => self.advance_zangief_button_cpu(world, opponent),
            _ if started => self.advance_zangief_button(world, opponent, kind, action),
            _ => self.show(world.program, action, self.variant),
        }
    }

    fn advance_zangief_button(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        action: Action,
    ) -> Result<(), DataError> {
        if self.animation_ended() {
            return self.end_zangief_attack(world, opponent);
        }
        let again = world.buttons.pressed & input::LOW_PUNCH != 0;
        if !self.zangief.repeats || self.pose_mark() == 0 || !again {
            return self.advance_pose(world.program);
        }
        if self.leave_attack(world, opponent, kind)? {
            return Ok(());
        }
        self.swing_as(world, self.kick.into());
        self.count_attack();
        opponent.hit_by = 0;
        self.variant = u8::from(!self.zangief.crouching && world.distance as u16 >= CLOSE_PUNCH);
        self.show(world.program, action, self.variant)
    }

    pub(super) fn end_zangief_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            self.forget_attack();
            if self.pose.crouched {
                self.crouch_again(world, opponent)
            } else {
                self.stand_again(world, opponent)
            }
        } else if self.pose.crouched {
            self.stay_down(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// Goes to the next pose, however long this one is.
    fn skip_pose(&mut self, program: &Program) -> Result<(), DataError> {
        self.timer = 1;
        self.advance_pose(program)
    }

    /// Turns with his arms open (`0x2E316`).
    fn advance_lariat(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.zangief.timer = LARIAT_STEPS;
            self.count_special();
            return self.show(world.program, Action::Punch, self.variant);
        }
        self.zangief.timer -= 1;
        if self.zangief.timer == 0 {
            return self.finish_attack(world, opponent);
        }
        if world.clock.is_multiple_of(16) {
            world.sounds.push(LARIAT_SOUND);
        }
        self.advance_pose(world.program)
    }

    /// The same as a special move, in *Champion Edition* (`0x424EC` there). He can move meanwhile.
    pub(super) fn advance_new_lariat(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.zangief.dust_wait == 0 {
            self.zangief.dust_wait = LARIAT_DUST;
            world.effects.push(Effect::turn_dust(world.program, self));
        }
        self.zangief.dust_wait -= 1;
        if self.zangief.phase == 0 {
            (self.zangief.phase, self.zangief.timer) = (1, LARIAT_STEPS);
            self.variant = 8;
            self.count_attack();
            self.count_special();
            return self.show(world.program, Action::Punch, self.variant);
        }
        let held = world.buttons.held;
        self.x += LARIAT_SPEED
            * (i32::from(held & input::RIGHT != 0) - i32::from(held & input::LEFT != 0));
        self.zangief.timer -= 1;
        if self.zangief.timer == 0 {
            return self.finish_attack(world, opponent);
        }
        if world.clock.is_multiple_of(16) {
            world.sounds.push(LARIAT_SOUND);
        }
        self.advance_pose(world.program)
    }

    /// Squeezes the head of the opponent until they get away (`0x2E358`).
    fn advance_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        action: Action,
        number: usize,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.start_hold(world)?;
            self.numbered.hold = CLAW_STEPS[number];
            return self.show(world.program, action, self.variant);
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
            return self.end_zangief_attack(world, opponent);
        }
        if self.pose_mark() != 0 {
            self.pose.flags &= 0xFF00;
            if number == 1 {
                world.effects.push(Effect::bite(self));
            }
            let (spark, (x, y), sound) = CLAW_SPARKS[number];
            let spark = (spark, (self.mirrored(x), y), sound);
            if self.hurt_held(world, opponent, spark, CLAW_DAMAGE)? {
                return self.end_zangief_attack(world, opponent);
            }
        }
        self.advance_pose(world.program)
    }

    /// Jumps with the opponent (`0x2E442`).
    fn advance_suplex(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if !started {
            world.sounds.push(SIDE_SHOUT);
            return self.show(program, Action::Punch, self.variant);
        }
        match self.zangief.phase {
            0 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    (self.zangief.phase, self.zangief.waits) = (1, false);
                    let to_right = if self.cpu.plays {
                        self.cpu.throws_to_right()
                    } else {
                        world.buttons.held & input::RIGHT != 0
                    };
                    self.leap(SUPLEX, to_right);
                }
            }
            1 => {
                if !self.zangief.waits {
                    self.advance_pose(program)?;
                    self.zangief.waits = self.pose_mark() == 2;
                }
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.zangief.phase = 2;
                    if !self.zangief.waits {
                        self.skip_pose(program)?;
                    }
                    self.opponent_at_right = self.faces_right;
                    let spark = (HIT_STRONG, (-0x10, 0));
                    self.slam(world, opponent, THROW_DAMAGE, Toss::Slam, spark)?;
                }
            }
            2 => {
                self.zangief.phase = 3;
                self.skip_pose(program)?;
                self.leap(SUPLEX_REBOUND, !self.faces_right);
            }
            _ => return self.come_back(world, opponent),
        }
        Ok(())
    }

    fn leap(&mut self, speed: (i16, i16), to_right: bool) {
        self.velocity = if to_right { speed } else { (-speed.0, speed.1) };
        self.deceleration = (0, GRAVITY);
    }

    /// Falls after throwing somebody.
    fn come_back(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            return self.finish_on_feet(world, opponent);
        }
        Ok(())
    }

    /// Throws to the side of the stick (`0x2E572`, `0x2E64E` and `0x2E708`).
    fn advance_side_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        action: Action,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if !started {
            // The kicks throw to the other side.
            let side = if self.kick { input::LEFT } else { input::RIGHT };
            self.faces_right = world.buttons.held & side == 0;
            world.sounds.push(SHOUT);
            return self.show(program, action, self.variant);
        }
        match self.zangief.phase {
            0 if self.pose_mark() == 0 => self.advance_pose(program),
            0 => {
                (self.zangief.phase, self.zangief.timer) = (1, THROW_STEPS);
                self.opponent_at_right = self.faces_right;
                let (toss, x) = match (self.kick, self.variant) {
                    (false, _) => (Toss::Normal, 0x77),
                    (true, 6) => (Toss::Slam, -0x64),
                    _ => (Toss::Slam, -0x60),
                };
                self.slam(world, opponent, THROW_DAMAGE, toss, (HIT_STRONG, (x, 0)))?;
                opponent.hit_to_right ^= !self.kick;
                Ok(())
            }
            1 => {
                self.zangief.timer -= 1;
                if self.zangief.timer > 0 {
                    return Ok(());
                }
                self.zangief.phase = 2;
                self.skip_pose(program)
            }
            _ if self.animation_ended() => self.finish_attack(world, opponent),
            _ => self.advance_pose(program),
        }
    }

    /// Throws from below (`0x2E7EE` and `0x2E87E`).
    fn advance_low_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let turns = self.variant == 3;
        if !started {
            if turns {
                self.faces_right = world.buttons.held & input::LEFT != 0;
            }
            world.sounds.push(SIDE_SHOUT);
            return self.show(program, Action::CrouchPunch, self.variant);
        }
        match self.zangief.phase {
            0 if turns => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.zangief.phase = 1;
                }
            }
            0 => {
                if self.animation_ended() {
                    self.zangief.phase = 1;
                }
                self.advance_pose(program)?;
            }
            1 => {
                (self.zangief.phase, self.zangief.timer) = (2, THROW_STEPS);
                let toss = if turns { Toss::Low } else { Toss::High };
                self.release(world, opponent, !self.faces_right, CROUCHED_DAMAGE, toss)?;
                if turns {
                    world.shake_ground();
                }
            }
            _ => {
                self.zangief.timer -= 1;
                if self.zangief.timer > 0 {
                    return Ok(());
                }
                self.opponent_at_right = !self.faces_right;
                if !turns {
                    if self.cpu.plays {
                        self.forget_attack();
                        return self.crouch_again(world, opponent);
                    }
                    return self.stay_down(world, opponent);
                }
                self.faces_right = !self.faces_right;
                if self.cpu.plays {
                    self.forget_attack();
                    return self.stand_again(world, opponent);
                }
                return self.start_standing(world, opponent);
            }
        }
        Ok(())
    }

    /// Jumps with the opponent upside down (`0x2EAAE`).
    pub(super) fn advance_piledriver(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let action = 2 * ZangiefAction::Piledriver as u16;
        let new = program.is_champion();
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                self.count_attack();
                self.count_special();
                world.sounds.push(SHOUT);
                self.show_entry(program, action, 0)?;
            }
            1 => {
                let leaps = self.pose_mark() != 0;
                if leaps {
                    self.zangief.phase = 2;
                    self.airborne = true;
                    self.leap(PILEDRIVER, self.zangief.to_right);
                    if new {
                        self.leap(CHAMPION_PILEDRIVER, self.zangief.to_right);
                        self.deceleration.1 = CHAMPION_GRAVITIES[0];
                        if !self.cpu.plays {
                            return self.advance_pose(program);
                        }
                    }
                }
                if leaps && self.cpu.plays {
                    self.pose.flags = 0;
                    world.sounds.push(HIGHEST_SOUND);
                } else {
                    self.advance_pose(program)?;
                }
            }
            2 if new && self.deceleration.1 != CHAMPION_GRAVITIES[1] => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    (self.velocity.1, self.deceleration.1) = (0, CHAMPION_GRAVITIES[1]);
                }
                self.advance_pose(program)?;
            }
            2 => {
                self.move_in_air();
                if self.velocity.1 < 0 || self.cpu.plays {
                    if self.velocity.1 < 0 && self.touches_ground() {
                        self.zangief.phase = 3;
                        self.show_entry(program, action, 1)?;
                        return Ok(());
                    } else if self.pose_mark() != 0 {
                        self.pose.flags &= 0xFF00;
                        world.sounds.push(HIGHEST_SOUND);
                        if self.cpu.plays {
                            self.pose.flags = 0;
                            return Ok(());
                        }
                    }
                }
                self.advance_pose(program)?;
            }
            3 => {
                self.zangief.phase = 4;
                let spark = (self.zangief.strength, (0, 0));
                if new {
                    let more = if self.cpu.plays { 0 } else { SCORES_MORE };
                    let damage = PILEDRIVER_DAMAGE | more;
                    self.slam(world, opponent, damage, Toss::Highest, spark)?;
                    self.leap(CHAMPION_REBOUND, !self.faces_right);
                    self.deceleration.1 = CHAMPION_GRAVITIES[2];
                    return Ok(());
                }
                self.slam(world, opponent, PILEDRIVER_DAMAGE, Toss::Slam, spark)?;
                self.leap(PILEDRIVER_REBOUND, !self.faces_right);
            }
            4 => {
                self.zangief.phase = 5;
                self.skip_pose(program)?;
            }
            _ => return self.come_back(world, opponent),
        }
        Ok(())
    }

    /// Celebrates (`0x2EC0A`).
    pub(super) fn show_zangief_victory(
        &mut self,
        world: &mut World,
        wins: usize,
    ) -> Result<(), DataError> {
        let first = FIRST_POSE[wins] >> (world.rng.next() % 16) & 1 != 0;
        let action = 2 * ZangiefAction::Victory as u16;
        self.show_entry(world.program, action, u8::from(!first)).map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fight::input::{DOWN, LEFT, RIGHT, UP};
    use alloc::vec;

    /// Whether a turn is done after these directions, some steps each.
    fn turns(directions: &[u16], steps: usize) -> bool {
        let program = Program::new(vec![6; 0x3_0000]);
        let (mut turn, mut rng) = (Turn::default(), Rng::POWER_ON);
        let mut held = directions.iter().flat_map(|&one| core::iter::repeat_n(one, steps));
        held.any(|held| turn.follow(&program, held, &mut rng).unwrap())
    }

    #[test]
    fn the_turn_starts_anywhere_and_goes_either_way() {
        assert!(turns(&[RIGHT, DOWN, LEFT, UP], 1));
        assert!(turns(&[UP, RIGHT, DOWN, LEFT], 5));
        assert!(turns(&[DOWN, DOWN | LEFT, LEFT, LEFT | UP, UP, UP | RIGHT, RIGHT], 2));
        // The order of the first two is not the one of the last two.
        assert!(!turns(&[RIGHT, DOWN, UP, LEFT], 1));
        assert!(!turns(&[RIGHT, LEFT, UP, DOWN], 1));
        // Too slow.
        assert!(!turns(&[RIGHT, DOWN, LEFT, UP], 6));
    }
}
