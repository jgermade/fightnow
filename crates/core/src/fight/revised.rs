//! Attacks and special moves in *Super Street Fighter II*, where every character says when an
//! attack can be repeated and how near it has to be. This is what Ryu and Ken do (`0x71792`).

use super::{
    Attack, Effect, Fighter, KEN, Special, State, ThrowPhase, World,
    attack::Area,
    fighter::Action,
    hurt::Toss,
    input,
    motion::{Readiness, Shape},
    projectile::Shot,
    special::SpecialPhase,
};
use crate::rom::Table;
use crate::{DataError, sound::orders};

/// The stick movements, with those of Ken first (`0x717B6`).
pub(super) const REVISED_SHAPES: [Shape; 4] = [
    Shape {
        special: Special::HurricaneKick,
        directions: &[4, 5, 1],
        buttons: input::KICKS,
        waits: WAITS,
        fixed_end: true,
    },
    Shape {
        special: Special::DragonPunch,
        directions: &[2, 4, 6],
        buttons: input::PUNCHES,
        waits: WAITS,
        fixed_end: true,
    },
    Shape {
        special: Special::RedFireball,
        directions: &[1, 5, 4, 6, 2],
        buttons: input::PUNCHES,
        waits: WAITS,
        fixed_end: true,
    },
    Shape {
        special: Special::Fireball,
        directions: &[4, 6, 2],
        buttons: input::PUNCHES,
        waits: WAITS,
        fixed_end: true,
    },
];
const WAITS: Table = Table(0x3_2C58);

/// How near the opponent has to be for the near version, by strength.
const NEAR_PUNCH: [u16; 3] = [0x19, 0x1F, 0x29];
const NEAR_KICK: [u16; 3] = [0, 0, 0x28];
/// Where a punch and a kick hold the opponent (`0x8C51E`).
const THROW_AREAS: Table = Table(0x3_25AE);
/// Variant of the attacks that hold.
const THROW: u8 = 6;
const THROW_DAMAGE: u8 = 11;
/// The throw of Ken with a kick is a roll: how it moves.
const ROLL: ((i16, i16), i16) = ((-0x480, 0x200), 0x20);

/// Steps still after a fireball: of Ken, and of Ryu, by strength.
const FIREBALL_STEPS: [[u8; 3]; 2] = [[0x28; 3], [0x28, 0x29, 0x2A]];
const RED_STEPS: [u8; 3] = [0x29, 0x2A, 0x2B];
/// Of the dragon punch: speed ahead, what it loses, and the same upwards.
const DRAGONS: [[[i16; 4]; 3]; 2] = [
    [[0x400, 0x80, 0x500, 0x60], [0x600, 0x80, 0x700, 0x60], [0x800, 0x80, 0x900, 0x60]],
    [[0x400, 0x80, 0x500, 0x60], [0x800, 0x80, 0x800, 0x60], [0xB00, 0x80, 0xA00, 0x60]],
];
/// Of the hurricane kick on the ground.
const SPINS: [i16; 3] = [0x280, 0x320, 0x3C0];
/// What starting it in the air adds to the speed of a jump.
const AIR_SPINS: [i16; 3] = [0x100, 0x180, 0x200];
/// Height from which Ryu can start it.
const AIR_HEIGHT: i16 = 0x38;
/// From this height it falls more slowly.
const HIGH: i16 = 0x50;
/// Steps without throwing after it. The table has 16 times the same number.
const THROW_WAIT: u8 = 2;
/// Variants of the action: rising, falling, spinning, spinning in the air, and the end of this one.
const RISE: u8 = 0;
const FALL: u8 = 1;
const SPIN: u8 = 2;
const AIR_SPIN: u8 = 5;
const AIR_FALL: u8 = 8;
const AIR_LAND: u8 = 9;

/// How an attack can be repeated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Repeat {
    /// The same button starts it again before it ends.
    allowed: bool,
    /// From this distance on it becomes the far one.
    limit: u16,
    far: u8,
}

/// What only this game needs to know of a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Revised {
    repeat: Repeat,
    /// Strength of the last fireball, which chooses the pose of the red one.
    fireball: u8,
    /// The hurricane kick started in the air.
    in_air: bool,
    /// It does not turn any more.
    spent: bool,
}

impl Fighter {
    fn is_ken(&self) -> bool {
        self.character.index == KEN.index
    }

    /// Follows the movements of the stick.
    pub(super) fn follow_revised(&mut self, world: &mut World) -> Result<(), DataError> {
        // The red fireball goes first: both end in the same step.
        let skipped = if self.is_ken() { Some(Special::RedFireball) } else { None };
        self.follow_motions(world, &REVISED_SHAPES, skipped)
    }

    /// Whether a hurricane kick can start in the air (`0x7192A`).
    pub(super) fn spins_in_air(&self, world: &World) -> Readiness {
        let high = self.is_ken() || self.pixel_y() >= AIR_HEIGHT;
        let free = !self.cpu.plays
            && world.outcome.is_none()
            && !world.waiting
            && !world.throwing
            && !matches!(self.state, State::Special { .. } | State::Hurt(_) | State::Thrown(_))
            && !(self.is_attacking_with_button() && self.cancel_timer == 0)
            && self.health == self.settled_health
            && !self.blocked;
        if high && free { Readiness::Free } else { Readiness::Busy }
    }

    fn is_attacking_with_button(&self) -> bool {
        matches!(self.state, State::Attack { .. } | State::Jump(super::fighter::JumpPhase::Attack))
    }

    fn read_revised_button(&mut self, world: &World) -> bool {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed != 0 {
            self.read_button(pressed);
            self.count_attack();
            self.revised.repeat = Repeat::default();
        }
        pressed != 0
    }

    /// Chooses an attack standing (`0x71DD6`).
    pub(super) fn revised_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_revised_button(world) {
            return Ok(false);
        }
        let limit = (if self.kick { NEAR_KICK } else { NEAR_PUNCH })[usize::from(self.strength)];
        let (near, far) = (2 * self.strength, 2 * self.strength + 1);
        if self.strength > 0 && world.sideways() && self.holds_near(world, opponent, THROW_AREAS)? {
            self.variant = THROW;
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        // These two kicks are the near ones only when both touch.
        let distance = world.distance as u16;
        let is_near = distance < limit || self.kick && self.strength < 2 && distance == 0;
        self.variant = if is_near { near } else { far };
        self.revised.repeat = Repeat {
            allowed: self.strength == 0 && (self.kick || !is_near),
            limit: if self.strength == 0 && self.kick { 0 } else { limit },
            far,
        };
        world.sounds.push(orders::SWING + u16::from(self.strength));
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    /// Tries to hold the opponent, with the areas of a punch and of a kick at `areas`.
    fn holds_near(
        &mut self,
        world: &World,
        opponent: &mut Fighter,
        areas: Table,
    ) -> Result<bool, DataError> {
        let address = world.program.at(areas) + 8 * u32::from(self.kick);
        let mut area: Area = [0; 4];
        for (value, at) in area.iter_mut().zip([0, 2, 4, 6]) {
            *value = world.program.i16(address + at).ok_or(DataError { address })?;
        }
        self.grab(opponent, world.program, area, false)
    }

    /// Chooses an attack crouching (`0x71F9C`).
    pub(super) fn revised_crouching(&mut self, world: &mut World) -> bool {
        let starts = self.read_revised_button(world);
        if starts {
            self.variant = self.strength;
            self.revised.repeat =
                Repeat { allowed: self.strength == 0, limit: 0, far: self.strength };
            world.sounds.push(orders::SWING + u16::from(self.strength));
            self.start_attack(Attack::Crouching);
        }
        starts
    }

    /// Attacks in the air (`0x71FE4`).
    pub(super) fn revised_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        let starts = self.read_revised_button(world);
        if starts {
            self.show_jump_attack(world)?;
        }
        Ok(starts)
    }

    fn revised_action(&self, kind: Attack) -> Action {
        match (kind, self.kick) {
            (Attack::Crouching, false) => Action::CrouchPunch,
            (Attack::Crouching, true) => Action::CrouchKick,
            (_, false) => Action::Punch,
            (_, true) => Action::Kick,
        }
    }

    /// Advances an attack from the ground (`0x7202A`).
    pub(super) fn advance_revised_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if let Attack::Throw(phase) = kind {
            return self.advance_revised_throw(world, opponent, phase, started);
        }
        let action = self.revised_action(kind);
        if !started {
            self.state = State::Attack { kind, started: true };
            return self.show(world.program, action, self.variant);
        } else if self.animation_ended() {
            return self.end_revised(world, opponent);
        }
        let button = input::attack(self.kick, self.strength);
        let repeat = self.revised.repeat;
        if self.pose_mark() == 0 || !repeat.allowed || world.buttons.pressed & button == 0 {
            return self.advance_pose(world.program);
        }
        // The kick forgets the punches of this step for whatever comes next.
        let left = world.buttons;
        if self.kick {
            world.buttons.held &= !input::PUNCHES;
            world.buttons.pressed &= !input::PUNCHES;
        }
        if self.leave_attack(world, opponent, kind)? {
            return Ok(());
        }
        world.buttons = left;
        self.count_attack();
        opponent.hit_by = 0;
        world.sounds.push(orders::SWING + u16::from(self.strength));
        if world.distance as u16 >= repeat.limit {
            self.variant = repeat.far;
        }
        self.show(world.program, action, self.variant)?;
        self.timer += 1;
        Ok(())
    }

    /// Stands or goes on crouching, as the last pose (`0x41B2`).
    fn end_revised(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.pose.crouched {
            return self.stay_down(world, opponent);
        }
        self.finish_attack(world, opponent)
    }

    fn advance_revised_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let rolls = self.kick && self.is_ken();
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        if !started {
            self.state = state(phase);
            if world.buttons.mirrored & input::RIGHT == 0 {
                self.opponent_at_right = !self.opponent_at_right;
                self.faces_right = !self.faces_right;
            }
            if rolls {
                let (speed, gravity) = ROLL;
                self.velocity = (self.towards(speed.0), speed.1);
                self.deceleration = (0, gravity);
            }
            let action = if self.kick { Action::Kick } else { Action::Punch };
            return self.show(program, action, THROW);
        }
        match phase {
            ThrowPhase::Hold if rolls => {
                if self.pose_mark() == 0 {
                    self.state = state(ThrowPhase::Leap);
                }
            }
            ThrowPhase::Hold | ThrowPhase::Leap => {
                if phase == ThrowPhase::Leap {
                    self.move_and_slow();
                    if self.velocity.1 < 0 {
                        self.touches_ground();
                    }
                }
                match self.pose_mark() {
                    0 => {}
                    0x80.. => {
                        world.sounds.push(orders::THROW);
                        // It is heard once for each pose.
                        self.pose.flags &= 0xFF00;
                    }
                    _ => {
                        let next = if rolls { ThrowPhase::Fall } else { ThrowPhase::End };
                        self.state = state(next);
                        self.release(
                            world,
                            opponent,
                            !self.faces_right,
                            THROW_DAMAGE,
                            Toss::Normal,
                        )?;
                    }
                }
            }
            ThrowPhase::Fall => {
                self.move_and_slow();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.state = state(ThrowPhase::End);
                    world.shake_ground();
                }
                return Ok(());
            }
            ThrowPhase::End if self.animation_ended() => {
                self.faces_right = !self.faces_right;
                self.opponent_at_right = self.faces_right;
                return self.end_revised(world, opponent);
            }
            ThrowPhase::End => {}
        }
        self.advance_pose(program)
    }

    pub(super) fn start_revised_special(&mut self, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.attacking = true;
        self.revised.in_air = self.airborne;
        if kind == Special::Fireball {
            self.revised.fireball = strength;
        }
        self.special_strength = strength;
        self.count_attack();
        self.count_special();
    }

    /// Advances a special move (`0x722FC`).
    pub(super) fn advance_revised_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        match kind {
            Special::HurricaneKick if self.revised.in_air => {
                self.advance_air_hurricane(world, opponent, phase)
            }
            Special::HurricaneKick => self.advance_revised_hurricane(world, opponent, phase),
            Special::DragonPunch => self.advance_revised_dragon(world, opponent, phase),
            _ => self.advance_revised_fireball(world, opponent, kind, phase),
        }
    }

    fn advance_revised_fireball(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let state = |phase| State::Special { kind, phase };
        let red = kind == Special::RedFireball;
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Prepare);
                let variant = self.revised.fireball + if red { 3 } else { 0 };
                return self.show(world.program, Action::Fireball, variant);
            }
            SpecialPhase::Prepare => {
                if self.animation_ended() {
                    self.state = state(SpecialPhase::End);
                    // The original looks at the last attack with a button instead of this one.
                    let last = usize::from(self.strength);
                    self.special_timer = if self.is_ken() {
                        FIREBALL_STEPS[0][last]
                    } else if red {
                        RED_STEPS[last]
                    } else {
                        FIREBALL_STEPS[1][last]
                    };
                    let shot = match (self.is_ken(), red) {
                        (true, _) => Shot::Fireball,
                        (false, red) => Shot::Changing { red },
                    };
                    world.projectiles.shoot(self, shot, self.special_strength);
                    world.sounds.push(orders::FIREBALL);
                }
            }
            _ => {
                self.special_timer -= 1;
                if self.special_timer == 0 {
                    return self.end_revised(world, opponent);
                }
            }
        }
        self.advance_pose(world.program)
    }

    fn advance_revised_dragon(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let state = |phase| State::Special { kind: Special::DragonPunch, phase };
        let program = world.program;
        let burns = self.is_ken() && self.special_strength == 2;
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Prepare);
                world.sounds.push(orders::DRAGON_PUNCH);
                let [ahead, drag, up, gravity] =
                    DRAGONS[usize::from(self.is_ken())][usize::from(self.special_strength)];
                self.velocity = (self.towards(ahead), up);
                self.deceleration = (self.towards(drag), gravity);
                return self.show(program, Action::DragonPunch, self.special_strength);
            }
            SpecialPhase::Prepare => {
                if self.pose_mark() == 0 {
                    self.state = state(SpecialPhase::Rise);
                    self.airborne = true;
                }
            }
            SpecialPhase::Rise if self.towards(self.velocity.0) < 0 => {
                self.state = state(SpecialPhase::Fall);
                (self.velocity.0, self.deceleration.0) = (0, 0);
            }
            SpecialPhase::Rise => self.move_and_slow(),
            SpecialPhase::Fall => {
                self.move_and_slow();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.state = state(SpecialPhase::Land);
                    self.airborne = false;
                    world.sounds.push(orders::LAND);
                    if self.is_ken() {
                        return self.show(program, Action::DragonPunch, 3 + self.special_strength);
                    }
                } else if !self.is_ken() && self.pose_mark() != 0 {
                    // The pose for the ground waits until the player gets there.
                    return Ok(());
                }
            }
            SpecialPhase::Land => {
                if self.animation_ended() {
                    self.state = state(SpecialPhase::End);
                    return Ok(());
                }
            }
            _ => return self.end_revised(world, opponent),
        }
        self.advance_pose(program)?;
        let turn = world.clock.wrapping_add(self.player).is_multiple_of(4);
        if burns && phase != SpecialPhase::Land && turn {
            world.effects.push(Effect::flame(self));
        }
        Ok(())
    }

    /// From the ground (`0x727CC`).
    fn advance_revised_hurricane(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Special { kind: Special::HurricaneKick, phase };
        let show =
            |fighter: &mut Self, variant| fighter.show(program, Action::HurricaneKick, variant);
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Rise);
                self.special_timer = self.turns();
                self.velocity = (self.towards(SPINS[usize::from(self.special_strength)]), 0x400);
                self.deceleration = (0, 0x60);
                self.y &= !0xFFFF;
                self.airborne = true;
                return show(self, RISE);
            }
            SpecialPhase::Rise => {
                self.move_and_slow();
                if self.velocity.1 < 0 {
                    self.state = state(SpecialPhase::Spin);
                    return show(self, SPIN + self.special_strength);
                }
            }
            SpecialPhase::Spin => {
                if self.animation_ended() {
                    world.sounds.push(orders::SPIN);
                    if self.special_timer == 0 {
                        self.state = state(SpecialPhase::Fall);
                        return show(self, FALL);
                    }
                    self.special_timer -= 1;
                }
                self.x += i32::from(self.velocity.0) << 8;
            }
            _ => {
                self.move_and_slow();
                if self.touches_ground() {
                    world.rng.next();
                    self.throw_wait = THROW_WAIT;
                    return self.finish_on_feet(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// How many times it turns.
    fn turns(&self) -> u8 {
        self.special_strength + if self.is_ken() { 2 } else { 0 }
    }

    /// Moves and then changes the speed (`0x72A2E`). A jump does the opposite.
    fn move_and_slow(&mut self) {
        self.keep_moving();
        self.velocity.0 -= self.deceleration.0;
        self.velocity.1 -= self.deceleration.1;
    }

    /// In the air (`0x726A6`).
    fn advance_air_hurricane(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Special { kind: Special::HurricaneKick, phase };
        let show =
            |fighter: &mut Self, variant| fighter.show(program, Action::HurricaneKick, variant);
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Spin);
                self.revised.spent = false;
                if self.velocity.1 >= 0 {
                    if self.pixel_y() >= HIGH {
                        self.deceleration.1 = 0x20;
                    }
                    // Forward, unless the jump goes back.
                    let extra = AIR_SPINS[usize::from(self.special_strength)];
                    let back = self.towards(self.velocity.0) < 0;
                    self.velocity.0 += self.towards(if back { -extra } else { extra });
                }
                self.special_timer = self.turns();
                self.move_in_air();
                world.sounds.push(orders::HURRICANE_KICK);
                show(self, AIR_SPIN + self.special_strength)
            }
            SpecialPhase::Spin => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.state = state(SpecialPhase::Land);
                    self.airborne = false;
                    world.rng.next();
                    self.throw_wait = THROW_WAIT;
                    world.sounds.push(orders::LAND);
                    return show(self, AIR_LAND);
                }
                self.advance_pose(program)?;
                if !self.revised.spent && self.animation_ended() {
                    world.sounds.push(orders::SPIN);
                    if self.special_timer == 0 {
                        self.deceleration.1 = 0x50;
                        self.revised.spent = true;
                        return show(self, AIR_FALL);
                    }
                    self.special_timer -= 1;
                }
                Ok(())
            }
            _ if self.animation_ended() => self.end_revised(world, opponent),
            _ => self.advance_pose(program),
        }
    }
}
