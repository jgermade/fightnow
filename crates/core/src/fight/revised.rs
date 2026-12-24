//! Attacks and special moves in *Super Street Fighter II*, where every character says when an
//! attack can be repeated and how near it has to be. This is what Ryu and Ken do (`0x71792`).

mod blows;
mod bosses;
mod challengers;
mod dhalsim;
mod moves;
mod zangief;

pub(super) use {blows::throw_area, dhalsim::Teleport, zangief::Grapple};

use super::{
    Attack, Effect, Fighter, KEN, Special, State, ThrowPhase, World,
    chun_li::{FLIP_BACK, FLIP_OVER},
    fighter::{Action, Style},
    guile::HOP_KICK,
    hurt::Toss,
    input,
    motion::{Readiness, Shape},
    projectile::Shot,
    special::SpecialPhase,
};
use crate::rom::{Program, Table};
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
/// Ken's voice when he throws with a kick, that comes from where he is.
const KICK_THROW: u16 = orders::OWN | orders::ASIDE | orders::SHARED | 0x68;
/// Steps of a hurricane kick in the air until its shout has ended.
const SHOUT_STEPS: u8 = 0x1A;
const WAITS: Table = Table(0x3_2C58);

/// Where each character holds the opponent: a list of areas for each one.
const THROW_LISTS: Table = Table::encrypted(0x8_C4FE);
/// Variant of the attacks that hold.
const THROW: u8 = 6;
/// The only low kick of Dhalsim that does not slide.
const NEAR_LOW_KICK: u8 = 2;
/// Variant of the weak kick of Cammy when she repeats it from far.
pub(super) const FAR_AGAIN: u8 = 7;
/// The usual one, as an entry of the table of damage.
pub(super) const THROW_DAMAGE: u8 = 11;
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

/// What a character has in the games before this one, or in this one.
pub(super) fn by_game<T>(program: &Program, before: T, now: T) -> T {
    if program.is_super() { now } else { before }
}

/// How an attack can be repeated.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Repeat {
    /// The same button starts it again before it ends.
    allowed: bool,
    /// From this distance on it becomes the far one.
    limit: u16,
    near: u8,
    far: u8,
}

/// Which list of attacks it is.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Place {
    Standing,
    Crouching,
    Air,
}

/// What only this game needs to know of a player.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Revised {
    repeat: Repeat,
    /// Strength of the last fireball, which chooses the pose of the red one.
    fireball: u8,
    /// The hurricane kick started in the air.
    pub in_air: bool,
    /// Where the slaps of the computer go, in parts of a pixel.
    pub drift: i32,
    /// It does not turn any more.
    spent: bool,
    /// Steps of the hurricane kick in the air, without those where it turns.
    pub(super) air_steps: u8,
    /// Blanka is landing from a roll, and which number of steps he takes.
    pub lands: bool,
    landing: u8,
    /// Held by the hammer of T. Hawk, so the edges of the screen do not stop this player.
    pub loose: bool,
    /// Fei Long gets up in another way after falling on his back.
    pub rises_late: bool,
    /// Of the four new ones.
    own: challengers::Own,
}

impl Fighter {
    pub(super) fn is_ken(&self) -> bool {
        self.character.index == KEN.index
    }

    /// Follows the movements of the stick.
    pub(super) fn follow_revised(&mut self, world: &mut World) -> Result<(), DataError> {
        // The red fireball goes first: both end in the same step.
        let skipped = if self.is_ken() { Some(Special::RedFireball) } else { None };
        self.follow_motions(world, &REVISED_SHAPES, skipped)
    }

    /// A special move that had to wait starts, so its movement of the stick has to be done again.
    pub(super) fn forget_motion(&mut self, special: Special) {
        let shapes = challengers::motions(self.character.style).unwrap_or(&REVISED_SHAPES);
        let found = shapes.iter().position(|shape| shape.special == special);
        if let Some(slot) = found {
            self.motions[slot] = super::Motion::default();
        }
    }

    /// Whether a hurricane kick can start in the air (`0x7192A`).
    pub(super) fn spins_in_air(&self, world: &World) -> Readiness {
        let high = self.is_ken() || self.pixel_y() >= AIR_HEIGHT;
        if high { self.is_free_in_air(world) } else { Readiness::Busy }
    }

    /// Whether a special move can start even in the air (`0x41F0`).
    fn is_free_in_air(&self, world: &World) -> Readiness {
        let calm = !self.cpu.plays && world.outcome.is_none() && !world.waiting && !world.throwing;
        if calm && matches!(self.state, State::Hurt(_) | State::Thrown(_)) {
            return Readiness::Hurt;
        }
        let free = calm
            && !matches!(self.state, State::Special { .. })
            && !(self.is_attacking_with_button() && self.cancel_timer == 0)
            && self.health == self.settled_health
            && !self.blocked;
        if free { Readiness::Free } else { Readiness::Busy }
    }

    /// Chun-Li turns in the air.
    pub(super) fn spins_above_ground(&self) -> bool {
        self.revised.in_air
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

    /// The animations of the attacks with a button.
    fn revised_action(&self, program: &Program, place: Place) -> u16 {
        if self.character.style.is_boss() {
            return self.boss_action(program, place);
        }
        // Those of the new ones are one place later.
        let next = if self.character.style.is_challenger() { 2 } else { 0 };
        let actions = match place {
            Place::Standing => [Action::Punch, Action::Kick],
            Place::Crouching => [Action::CrouchPunch, Action::CrouchKick],
            Place::Air => [Action::JumpPunch, Action::JumpKick],
        };
        2 * actions[usize::from(self.kick)] as u16 + next
    }

    /// Advances an attack from the ground, or a throw. Those of each character that are not like
    /// the others are nearly the same as in *Champion Edition*.
    pub(super) fn advance_revised_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let style = self.character.style;
        let place = if kind == Attack::Crouching { Place::Crouching } else { Place::Standing };
        let strongest = self.strength == 2;
        match (kind, style) {
            _ if style.is_challenger() && self.has_own_routine(kind) => {
                return self.advance_challenger_attack(world, opponent, kind, started);
            }
            (Attack::Throw(phase), Style::Ryu) => {
                return self.advance_revised_throw(world, opponent, phase, started);
            }
            (Attack::Throw(_) | Attack::AirThrow(_) | Attack::Stomp, _) => {
                return self.advance_own_attack(world, opponent, kind, started);
            }
            (Attack::Standing, Style::Guile) if self.kick && self.variant == HOP_KICK => {
                if started {
                    return self.advance_hop(world, opponent);
                }
                self.start_hop();
            }
            (Attack::Standing, Style::ChunLi)
                if self.kick && [FLIP_BACK, FLIP_OVER].contains(&self.variant) =>
            {
                return self.advance_flip(world, opponent, started);
            }
            (Attack::Crouching, Style::Dhalsim) if self.kick && self.variant != NEAR_LOW_KICK => {
                self.state = State::Attack { kind, started: true };
                return self.advance_slide(world, opponent, started);
            }
            (Attack::Crouching, Style::Bison | Style::Vega) if self.kick && strongest => {
                return self.advance_own_attack(world, opponent, kind, started);
            }
            _ => {}
        }
        let action = self.revised_action(world.program, place);
        self.state = State::Attack { kind, started: true };
        if !started {
            return self.show_entry(world.program, action, self.variant).map(drop);
        }
        let mark = self.pose_mark();
        if style == Style::Guile
            && place == Place::Crouching
            && self.kick
            && self.strength > 0
            && mark > 0
        {
            self.say(world, orders::SWING + if mark == 1 { 1 } else { 2 });
        }
        if self.animation_ended() {
            return self.end_revised(world, opponent);
        }
        if self.cpu.plays {
            if self.repeat_as_computer(world, opponent, kind)? {
                return Ok(());
            }
            return self.advance_pose(world.program);
        }
        let button = input::attack(self.kick, self.strength);
        let repeat = self.revised.repeat;
        if mark == 0 || !repeat.allowed || world.buttons.pressed & button == 0 {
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
        self.say(world, orders::SWING + u16::from(self.strength));
        let is_far = world.distance as u16 >= repeat.limit;
        let before = self.variant;
        self.variant = if is_far { repeat.far } else { repeat.near };
        if style.is_challenger() && style != Style::Cammy {
            self.revised.repeat.near = self.variant;
        }
        let again = style == Style::Cammy && kind == Attack::Standing && self.variant == before;
        if again && self.kick && is_far {
            return self.show_entry(world.program, action, FAR_AGAIN).map(drop);
        }
        self.show_entry(world.program, action, self.variant)?;
        match (style, kind, self.kick) {
            // It starts from the beginning in the next step.
            (Style::Guile, Attack::Crouching, true) => {
                self.state = State::Attack { kind, started: false };
            }
            (Style::Ryu, ..) => self.timer += 1,
            _ if again => {
                self.timer = 1;
                return self.advance_pose(world.program);
            }
            _ => {}
        }
        Ok(())
    }

    fn advance_own_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        match self.character.style {
            Style::Guile => self.advance_guile_attack(world, opponent, kind, started),
            Style::ChunLi => self.advance_chun_li_attack(world, opponent, kind, started),
            Style::Zangief if matches!(kind, Attack::AirThrow(_)) => {
                self.advance_zangief_air_throw(world, opponent, started)
            }
            Style::Zangief => self.advance_zangief_throw(world, opponent, started),
            Style::Dhalsim => self.advance_dhalsim_attack(world, opponent, kind, started),
            Style::Honda | Style::Blanka => {
                self.advance_reworked_attack(world, opponent, kind, started)
            }
            _ => self.advance_revised_boss_attack(world, opponent, kind, started),
        }
    }

    /// Whether the pose has the mark for letting the opponent go. *Super Street Fighter II* has
    /// another one before it, for a sound.
    pub(super) fn reaches_mark(&mut self, world: &mut World) -> bool {
        let mark = self.pose_mark();
        let sounds = world.program.is_super() && mark >= 0x80;
        if sounds {
            self.say(world, orders::THROW);
            // It is heard once for each pose.
            self.pose.flags &= 0xFF00;
        }
        mark != 0 && !sounds
    }

    /// Stands or goes on crouching, as the last pose (`0x41B2`).
    pub(super) fn end_revised(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            return self.end_as_computer(world, opponent);
        }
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
                        self.say(
                            world,
                            if self.is_ken() && phase == ThrowPhase::Leap {
                                KICK_THROW
                            } else {
                                orders::THROW
                            },
                        );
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
                    self.say(world, orders::FIREBALL);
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
                self.say(world, orders::DRAGON_PUNCH);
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
                    self.say(world, orders::LAND);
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
        // The computer burns also once on the ground.
        if burns && (phase != SpecialPhase::Land || self.cpu.plays) && turn {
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
                self.say(world, orders::HURRICANE_KICK);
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
                    self.say(world, orders::SPIN);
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
                    if self.cpu.plays && self.ends_as_computer(program) {
                        self.airborne = false;
                        return self.start_standing(world, opponent);
                    }
                    return self.finish_on_feet(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// How many times it turns.
    fn turns(&self) -> u8 {
        let strength = self.special_strength;
        match (self.is_ken(), self.cpu.plays && !self.revised.in_air) {
            (false, _) => strength,
            (true, false) => 2 + strength,
            // The kicks of the computer from the ground turn more.
            (true, true) => 2 + 2 * strength,
        }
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
                (self.revised.spent, self.revised.air_steps) = (false, 0);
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
                self.say(world, orders::HURRICANE_KICK);
                show(self, AIR_SPIN + self.special_strength)
            }
            SpecialPhase::Spin => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.state = state(SpecialPhase::Land);
                    self.airborne = false;
                    world.rng.next();
                    self.throw_wait = THROW_WAIT;
                    self.say(world, orders::LAND);
                    return show(self, AIR_LAND);
                }
                self.advance_pose(program)?;
                if !self.revised.spent && self.animation_ended() {
                    self.say(world, orders::SPIN);
                    if self.special_timer == 0 {
                        self.deceleration.1 = 0x50;
                        self.revised.spent = true;
                        return show(self, AIR_FALL);
                    }
                    self.special_timer -= 1;
                } else {
                    self.revised.air_steps = self.revised.air_steps.saturating_add(1);
                }
                Ok(())
            }
            _ => {
                // The shout stops, unless it has had time to end (`0x727B2`).
                if self.revised.air_steps < SHOUT_STEPS {
                    self.say(world, orders::HUSH);
                }
                if self.animation_ended() {
                    self.end_revised(world, opponent)
                } else {
                    self.advance_pose(program)
                }
            }
        }
    }
}
