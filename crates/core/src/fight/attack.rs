//! Attacks from the ground and in the air, and throws.

use super::{
    Attack, Effect, Fighter, HurtPhase, Quake, Special, State, ThrowPhase, World,
    effects::Kind,
    fighter::{Action, Grip},
    hit, input,
    motion::Buttons,
    score, word,
};
use crate::{DataError, boxes::BoxKind, rom::Program, sound::orders};

/// Distances up to which each punch and each kick is a close one, one word per strength.
const CLOSE_PUNCH: u32 = 0x3_2556;
const CLOSE_KICK: u32 = 0x3_255C;
/// Area for throwing: center and half size, for punches and then for kicks.
const THROW_AREA: u32 = 0x3_25AE;
/// Size of each character for being thrown: 8 bytes per character.
const BODY_SIZE: u32 = 0x3486 + 4;
/// Displacements and poses of somebody held, by who holds and who is held.
const HOLDS: u32 = 0x9_392C;
/// Damage of the throws of Ryu and Ken, as an entry of the table of damage.
const THROW_DAMAGE: u8 = 13;
/// Which of 32 random numbers turn a punch into a fireball and not into a dragon punch.
const LUCKY_FIREBALL: u32 = 0xBBBB_BBBB;

impl Fighter {
    /// Keeps which button was pressed. Returns false if there is none.
    fn read_attack(&mut self, buttons: Buttons) -> bool {
        self.cancel_timer = 5;
        let pressed = buttons.pressed & input::ATTACKS;
        if pressed != 0 {
            self.read_button(pressed);
        }
        pressed != 0
    }

    pub(super) fn read_button(&mut self, button: u16) {
        self.kick = button & input::PUNCHES == 0;
        self.strength = input::strength(button);
    }

    pub(super) fn attack_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        let kind = if self.lucky_special(world)? {
            return Ok(true);
        } else if self.grab(world, opponent)? {
            Attack::Throw(ThrowPhase::Hold)
        } else {
            Attack::Standing
        };
        self.start_attack(kind);
        Ok(true)
    }

    pub(super) fn attack_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        if !self.lucky_special(world)? {
            self.start_attack(Attack::Crouching);
        }
        Ok(true)
    }

    pub(super) fn attack_in_air(&mut self, world: &World) -> Result<bool, DataError> {
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        // No special move can start until another button is looked for, on the ground.
        self.cancel_timer = 0;
        let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
        let variant = 2 * self.strength + u8::from(self.velocity.0 != 0);
        self.show(world.program, action, variant)?;
        Ok(true)
    }

    /// Any attack from the ground can turn into a special move (`0x32698`).
    fn lucky_special(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !hit::lucky(world.program, world.rng)? {
            return Ok(false);
        }
        let special = if self.kick {
            Special::HurricaneKick
        } else if LUCKY_FIREBALL >> (world.rng.next() % 32) & 1 == 0 {
            Special::DragonPunch
        } else if world.projectiles.of(self.player).is_none() {
            Special::Fireball
        } else {
            return Ok(false);
        };
        self.start_special(special);
        Ok(true)
    }

    fn start_attack(&mut self, kind: Attack) {
        self.state = State::Attack { kind, started: false };
        self.attacking = true;
    }

    pub(super) fn advance_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.attacking = true;
        if self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        }
        self.cancel_timer = self.cancel_timer.saturating_sub(1);
        if let Attack::Throw(phase) = kind {
            return self.advance_throw(world, opponent, phase, started);
        }
        if !started {
            self.state = State::Attack { kind, started: true };
            world.sounds.push(orders::SWING + u16::from(self.strength));
            self.show_attack(world, kind)?;
        } else if self.animation_ended() {
            match kind {
                Attack::Crouching => self.stay_down(world, opponent)?,
                _ => self.start_standing(world, opponent)?,
            }
        } else if self.pose_mark() != 0
            && world.buttons.pressed & input::attack(self.kick, self.strength) != 0
            && !self.leave_attack(world, opponent, kind)?
        {
            // The same button again starts the same attack before it ends.
            self.start_attack(kind);
            self.close = self.is_close(world)?;
        }
        // It runs even if the attack ended, so the next animation starts one step ahead.
        self.advance_pose(world.program)
    }

    fn is_close(&self, world: &World) -> Result<bool, DataError> {
        let table = if self.kick { CLOSE_KICK } else { CLOSE_PUNCH };
        let limit = word(world.program, table + 2 * u32::from(self.strength))?;
        Ok(world.distance <= limit as i16)
    }

    fn show_attack(&mut self, world: &World, kind: Attack) -> Result<(), DataError> {
        let (action, variant) = match (kind, self.kick) {
            (Attack::Crouching, false) => (Action::CrouchPunch, self.strength),
            (Attack::Crouching, true) => (Action::CrouchKick, self.strength),
            (_, kick) => (
                if kick { Action::Kick } else { Action::Punch },
                2 * self.strength + u8::from(!self.close),
            ),
        };
        self.show(world.program, action, variant)
    }

    /// While an attack can be repeated, the stick can also end it (`0x2AE64`).
    fn leave_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<bool, DataError> {
        if self.celebrate(world)? {
        } else if self.opponent_at_right != self.faces_right {
            self.turn(world, opponent)?;
        } else if kind == Attack::Standing && world.down() {
            self.crouch(world, opponent)?;
        } else if world.up() {
            self.jump(world)?;
        } else if kind == Attack::Crouching && !world.down() {
            self.rise(world, opponent)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// Tries to hold the opponent: pressing to a side and a button that is not the weakest,
    /// near enough (`0x32562` and `0x2E9E`).
    fn grab(&mut self, world: &World, opponent: &mut Fighter) -> Result<bool, DataError> {
        // This one is decided when the button is pressed, not when the attack starts.
        self.close = self.is_close(world)?;
        if self.strength == 0 || !world.sideways() || self.throw_wait > 0 {
            return Ok(false);
        }
        let ready = |fighter: &Fighter| {
            !fighter.blocked && fighter.health >= 0 && fighter.health == fighter.settled_health
        };
        let boxes = &opponent.pose.boxes[..=BoxKind::Weak as usize];
        if !ready(self)
            || !ready(opponent)
            || matches!(opponent.state, State::Thrown(_))
            || (matches!(opponent.state, State::Hurt(_)) && !opponent.dizzy)
            || opponent.airborne
            || opponent.unthrowable > 0
            || opponent.untouchable
            || boxes.iter().all(|&index| index == 0)
            || !self.reaches(world.program, opponent)?
        {
            return Ok(false);
        }
        (self.grip, opponent.grip) = (Grip::Holding, Grip::Held);
        opponent.attacking = false;
        // The original keeps the dizziness for later, only to add no more to it.
        opponent.held_dizzy = core::mem::take(&mut opponent.dizzy);
        self.faces_right = world.buttons.held & input::LEFT != 0;
        Ok(true)
    }

    fn reaches(&self, program: &Program, opponent: &Fighter) -> Result<bool, DataError> {
        let area = THROW_AREA + if self.kick { 8 } else { 0 };
        let area = |at: u32| word(program, area + 2 * at).map(|word| word as i16);
        let body = BODY_SIZE + 8 * u32::from(opponent.character.index);
        let body = |at: u32| word(program, body + 2 * at).map(|word| word as i16);
        let dx = self.mirrored(area(0)?) + self.pixel_x() - opponent.pixel_x();
        let dy = self.pixel_y() + area(1)? - opponent.pixel_y() - body(1)?;
        // Upwards only the area counts, not the body.
        Ok(dx.abs() <= area(2)? + body(0)? && dy.abs() <= area(3)?)
    }

    fn advance_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        // Ken's throw with a kick rolls through the air. All the others are the same one.
        let rolls = self.kick && self.character == super::KEN;
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        if !started {
            self.state = state(phase);
            if self.character == super::KEN {
                self.special_velocity =
                    (if self.faces_right { -0x4_8000 } else { 0x4_8000 }, 0x2_0000);
            }
            world.sounds.push(orders::THROW);
            return self.show(program, Action::Throw, self.kick.into());
        }
        match phase {
            ThrowPhase::Hold if rolls => {
                if self.pose_mark() == 0 {
                    self.state = state(ThrowPhase::Leap);
                }
                self.advance_pose(program)
            }
            ThrowPhase::Leap => {
                if self.advance_roll() {
                    self.touches_ground();
                }
                if self.pose_mark() != 0 {
                    self.state = state(ThrowPhase::Fall);
                    self.release(world, opponent)?;
                }
                self.advance_pose(program)
            }
            ThrowPhase::Fall => {
                if self.advance_roll() && self.touches_ground() {
                    self.state = state(ThrowPhase::End);
                    if world.quake.is_none()
                        && let Some(place) = world.effects.take_place()
                    {
                        *world.quake = Some(Quake::default());
                        world.effects.put(place, Effect::hidden(Kind::Quake, 0));
                    }
                }
                Ok(())
            }
            ThrowPhase::Hold => {
                if self.pose_mark() != 0 {
                    self.state = state(ThrowPhase::End);
                    self.release(world, opponent)?;
                }
                self.advance_pose(program)
            }
            ThrowPhase::End if self.animation_ended() => {
                self.faces_right = !self.faces_right;
                self.opponent_at_right = self.faces_right;
                self.start_standing(world, opponent)
            }
            ThrowPhase::End => self.advance_pose(program),
        }
    }

    /// Moves in Ken's roll. Returns true while it goes down.
    fn advance_roll(&mut self) -> bool {
        self.x += self.special_velocity.0;
        self.y += self.special_velocity.1;
        self.special_velocity.1 -= 0x2000;
        self.special_velocity.1 < 0
    }

    /// Lets the opponent go (`0x3200`). The damage comes when they touch the ground.
    fn release(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        opponent.hit_to_right = !self.faces_right;
        (opponent.throw_damage, opponent.throw_points) = if world.outcome.is_some() {
            (0, 0)
        } else {
            (
                hit::throw_damage(program, THROW_DAMAGE, self.level, opponent.health)?,
                score::attack_points(program, THROW_DAMAGE)?,
            )
        };
        if opponent.health < opponent.throw_damage {
            (opponent.health, opponent.throw_damage) = (-1, 0);
            opponent.given_points += core::mem::take(&mut opponent.throw_points);
            (opponent.slows_down, opponent.grip_ended) = (true, true);
            world.effects.push(Effect::hidden(Kind::SlowMotion, opponent.player.into()));
            world.sounds.push(orders::DEFEAT);
        }
        opponent.state = State::Thrown(HurtPhase::Start);
        if !core::mem::take(&mut opponent.held_dizzy) {
            opponent.add_throw_stun(world)?;
        }
        *world.hold = 28;
        (self.grip, opponent.grip) = (Grip::None, Grip::None);
        opponent.attacking = false;
        Ok(())
    }

    /// Goes where the opponent takes them during a throw (`0x34E6`).
    pub(super) fn follow_holder(
        &mut self,
        world: &World,
        holder: &Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let table = HOLDS + u32::from(word(program, HOLDS + 2 * holder_index(holder))?);
        let table = table + u32::from(word(program, table + 2 * holder_index(self))?);
        let address = table + 4 * u32::from(holder.pose.hold);
        let [x, y, flags, variant] = program.bytes::<4>(address).ok_or(DataError { address })?;
        self.set_pixel_x(holder.pixel_x() + holder.mirrored((x as i8).into()));
        self.set_pixel_y(holder.pixel_y() + i16::from(y as i8));
        self.held_in_front = flags & 1 != 0;
        self.faces_right = (flags & 0x20 != 0) != holder.faces_right;
        self.show(program, Action::Held, variant)
    }
}

fn holder_index(fighter: &Fighter) -> u32 {
    fighter.character.index.into()
}
