//! Attacks from the ground and in the air, and throws.

use super::{
    Attack, Effect, Fighter, HurtPhase, Special, State, ThrowPhase, World,
    effects::Kind,
    fighter::{Action, Grip, Style},
    hit,
    hurt::Toss,
    input,
    motion::Buttons,
    score, word,
};
use crate::{
    DataError,
    boxes::BoxKind,
    rom::{Program, Table},
    sound::orders,
};

/// Distances up to which each punch and each kick is a close one, one word per strength.
const CLOSE_PUNCH: Table = Table(0x3_2556);
const CLOSE_KICK: Table = Table(0x3_255C);
/// Area for throwing: center and half size, for punches and then for kicks.
const THROW_AREA: Table = Table(0x3_25AE);
/// Size of each character for being thrown: 8 bytes per character.
const BODY_SIZE: Table = Table(0x3486);
const SUPER_BODY_SIZE: Table = Table::only_super(0x7_1752);
/// Displacements and poses of somebody held, by who holds and who is held.
const HOLDS: Table = Table(0x9_392C);
const SUPER_HOLDS: Table = Table::only_super(0x10_0140);
/// Damage of the throws of Ryu and Ken, as an entry of the table of damage.
const THROW_DAMAGE: u8 = 13;
/// Which of 32 random numbers turn a punch into a fireball and not into a dragon punch.
const LUCKY_FIREBALL: u32 = 0xBBBB_BBBB;

/// Where somebody can be held, from the player: center and half size.
pub(super) type Area = [i16; 4];

impl Fighter {
    /// Keeps which button was pressed. Returns false if there is none.
    fn read_attack(&mut self, buttons: Buttons) -> bool {
        self.cancel_timer = 5;
        let pressed = buttons.pressed & input::ATTACKS;
        if pressed != 0 {
            self.read_button(pressed);
            self.count_attack();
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
        if world.program.is_super() {
            return self.revised_standing(world, opponent);
        } else if self.character.style == Style::Guile {
            return self.guile_standing(world, opponent);
        } else if self.character.style == Style::ChunLi {
            return self.chun_li_standing(world, opponent);
        } else if self.character.style == Style::Zangief {
            return self.zangief_standing(world, opponent);
        } else if self.character.style == Style::Dhalsim {
            return self.dhalsim_standing(world, opponent);
        } else if self.character.style.is_numbered() {
            if world.program.is_champion() {
                return self.reworked_standing(world, opponent);
            }
            return self.numbered_standing(world, opponent);
        } else if self.character.style.is_boss() {
            return self.boss_standing(world, opponent);
        }
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        let kind = if self.lucky_special(world)? {
            return Ok(true);
        } else if self.throws(world, opponent)? {
            Attack::Throw(ThrowPhase::Hold)
        } else {
            Attack::Standing
        };
        self.start_attack(kind);
        Ok(true)
    }

    pub(super) fn attack_crouching(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if world.program.is_super() {
            return self.revised_crouching(world, opponent);
        } else if self.character.style == Style::Guile {
            return self.guile_crouching(world);
        } else if self.character.style == Style::ChunLi {
            return self.chun_li_crouching(world);
        } else if self.character.style == Style::Zangief {
            return self.zangief_crouching(world, opponent);
        } else if self.character.style == Style::Dhalsim {
            return self.dhalsim_crouching(world);
        } else if self.character.style.is_numbered() {
            if world.program.is_champion() {
                return Ok(self.reworked_crouching(world));
            }
            return self.numbered_crouching(world);
        } else if self.character.style.is_boss() {
            return Ok(self.boss_crouching(world));
        }
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        if !self.lucky_special(world)? {
            self.start_attack(Attack::Crouching);
        }
        Ok(true)
    }

    pub(super) fn attack_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if world.program.is_super() {
            return self.revised_in_air(world, opponent);
        } else if self.character.style == Style::Guile {
            return self.guile_in_air(world, opponent);
        } else if self.character.style == Style::ChunLi {
            return self.chun_li_in_air(world, opponent);
        } else if self.character.style == Style::Zangief {
            return self.zangief_in_air(world);
        } else if self.character.style == Style::Dhalsim {
            return self.dhalsim_in_air(world);
        } else if self.character.style.is_numbered() {
            if world.program.is_champion() {
                return self.reworked_in_air(world);
            }
            return self.numbered_in_air(world);
        } else if self.character.style.is_boss() {
            return self.boss_in_air(world, opponent);
        }
        if !self.read_attack(world.buttons) {
            return Ok(false);
        }
        // No special move can start until another button is looked for, on the ground.
        self.cancel_timer = 0;
        self.show_jump_attack(world)?;
        Ok(true)
    }

    pub(super) fn show_jump_attack(&mut self, world: &mut World) -> Result<(), DataError> {
        let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
        let variant = 2 * self.strength + u8::from(self.velocity.0 != 0);
        self.say(world, orders::SWING + u16::from(self.strength));
        self.show(world.program, action, variant)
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

    pub(super) fn start_attack(&mut self, kind: Attack) {
        self.state = State::Attack { kind, started: false };
        self.attacking = true;
        self.cancel_timer = 5;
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
            self.feel_hit();
            return Ok(());
        }
        if world.program.is_champion() || self.character.style == Style::Ryu {
            self.cancel_timer = self.cancel_timer.saturating_sub(1);
        }
        if world.program.is_super() {
            return self.advance_revised_attack(world, opponent, kind, started);
        } else if self.character.style == Style::Guile {
            return self.advance_guile_attack(world, opponent, kind, started);
        } else if self.character.style == Style::ChunLi {
            return self.advance_chun_li_attack(world, opponent, kind, started);
        } else if self.character.style == Style::Zangief {
            return self.advance_zangief_attack(world, opponent, kind, started);
        } else if self.character.style == Style::Dhalsim {
            return self.advance_dhalsim_attack(world, opponent, kind, started);
        } else if self.character.style.is_numbered() {
            if world.program.is_champion() {
                return self.advance_reworked_attack(world, opponent, kind, started);
            }
            return self.advance_numbered_attack(world, opponent, kind, started);
        } else if self.character.style.is_boss() {
            return self.advance_boss_attack(world, opponent, kind, started);
        }
        if let Attack::Throw(phase) = kind {
            return self.advance_throw(world, opponent, phase, started);
        }
        if !started {
            self.state = State::Attack { kind, started: true };
            self.say(world, orders::SWING + u16::from(self.strength));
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
            self.count_attack();
            let left = self.cancel_timer;
            self.start_attack(kind);
            self.cancel_timer = left;
            self.close = self.is_close(world)?;
        }
        // It runs even if the attack ended, so the next animation starts one step ahead.
        self.advance_pose(world.program)
    }

    pub(super) fn is_close(&self, world: &World) -> Result<bool, DataError> {
        let table =
            if self.kick { world.program.at(CLOSE_KICK) } else { world.program.at(CLOSE_PUNCH) };
        let limit = word(world.program, table + 2 * u32::from(self.strength))?;
        Ok(world.distance <= limit as i16)
    }

    pub(super) fn show_attack(&mut self, world: &World, kind: Attack) -> Result<(), DataError> {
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
    pub(super) fn leave_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<bool, DataError> {
        if self.celebrate(world)? {
        } else if self.loses_floor() {
            self.drop_down(world)?;
        } else if self.opponent_at_right != self.faces_right {
            self.turn(world, opponent)?;
        } else if kind == Attack::Standing && world.down() {
            self.crouch(world, opponent)?;
        } else if world.up() && !self.covered {
            self.jump(world)?;
        } else if kind == Attack::Crouching && !world.down() {
            self.rise(world, opponent)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    /// Tries to hold the opponent: pressing to a side and a button that is not the weakest,
    /// near enough (`0x32562`).
    fn throws(&mut self, world: &World, opponent: &mut Fighter) -> Result<bool, DataError> {
        // This one is decided when the button is pressed, not when the attack starts.
        self.close = self.is_close(world)?;
        if self.strength == 0 || !world.sideways() {
            return Ok(false);
        }
        let area = world.program.at(THROW_AREA) + if self.kick { 8 } else { 0 };
        let area = |at: u32| word(world.program, area + 2 * at).map(|word| word as i16);
        let area = [area(0)?, area(1)?, area(2)?, area(3)?];
        let holds = self.grab(opponent, world.program, area, false)?;
        if holds {
            self.faces_right = world.buttons.held & input::LEFT != 0;
        }
        Ok(holds)
    }

    /// Holds the opponent if they are in an area and can be held (`0x2E9E`), even in the air with
    /// `in_air` (`0x2E98`).
    pub(super) fn grab(
        &mut self,
        opponent: &mut Fighter,
        program: &Program,
        area: Area,
        in_air: bool,
    ) -> Result<bool, DataError> {
        if !self.can_hold(opponent, program, area, in_air)? {
            return Ok(false);
        }
        (self.grip, opponent.grip) = (Grip::Holding, Grip::Held);
        self.tally.throw();
        opponent.attacking = false;
        opponent.hushed = program.is_super();
        // The original keeps the dizziness for later, only to add no more to it.
        opponent.held_dizzy = core::mem::take(&mut opponent.dizzy);
        Ok(true)
    }

    /// Whether [`Self::grab`] would hold them.
    pub(super) fn can_hold(
        &self,
        opponent: &Fighter,
        program: &Program,
        area: Area,
        in_air: bool,
    ) -> Result<bool, DataError> {
        let ready = |fighter: &Fighter| {
            !fighter.blocked && fighter.health >= 0 && fighter.health == fighter.settled_health
        };
        let last = if program.is_super() { BoxKind::Legs } else { BoxKind::Weak };
        let boxes = &opponent.pose.boxes[..=last as usize];
        Ok(!(self.throw_wait > 0
            || opponent.absent
            || !ready(self)
            || !ready(opponent)
            || matches!(opponent.state, State::Thrown(_))
            || (matches!(opponent.state, State::Hurt(_)) && !opponent.dizzy)
            || (opponent.airborne && !in_air)
            || opponent.unthrowable > 0
            || opponent.untouchable
            || opponent.cpu.untouchable
            || boxes.iter().all(|&index| index == 0))
            && self.reaches(program, opponent, area)?)
    }

    fn reaches(
        &self,
        program: &Program,
        opponent: &Fighter,
        [x, y, width, height]: Area,
    ) -> Result<bool, DataError> {
        let index = u32::from(opponent.character.index);
        let body = if program.is_super() {
            program.at(SUPER_BODY_SIZE) + 4 * index
        } else {
            program.at(BODY_SIZE) + 4 + 8 * index
        };
        let body = |at: u32| word(program, body + 2 * at).map(|word| word as i16);
        let dx = self.mirrored(x) + self.pixel_x() - opponent.pixel_x();
        let dy = self.pixel_y() + y - opponent.pixel_y() - body(1)?;
        // Upwards only the area counts, not the body.
        Ok(dx.abs() <= width + body(0)? && dy.abs() <= height)
    }

    pub(super) fn advance_throw(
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
            self.say(world, orders::THROW);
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
                    self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)?;
                }
                self.advance_pose(program)
            }
            ThrowPhase::Fall => {
                if self.advance_roll() && self.touches_ground() {
                    self.state = state(ThrowPhase::End);
                    world.shake_ground();
                }
                Ok(())
            }
            ThrowPhase::Hold => {
                if self.pose_mark() != 0 {
                    self.state = state(ThrowPhase::End);
                    self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)?;
                }
                self.advance_pose(program)
            }
            ThrowPhase::End if self.animation_ended() => {
                self.faces_right = !self.faces_right;
                self.opponent_at_right = self.faces_right;
                self.finish_attack(world, opponent)
            }
            ThrowPhase::End => self.advance_pose(program),
        }
    }

    /// Stands after an attack.
    pub(super) fn finish_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            self.end_cpu_attack(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// Lands after an attack in the air.
    pub(super) fn finish_on_feet(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            self.land_from_attack(world, opponent)
        } else {
            self.land_on_feet(world, opponent)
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
    pub(super) fn release(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        to_right: bool,
        damage: u8,
        toss: Toss,
    ) -> Result<(), DataError> {
        let damage = match self.damage_as_computer() {
            Some(other) if self.cpu.plays && world.program.is_super() => other,
            _ => damage,
        };
        opponent.hit_to_right = to_right;
        (opponent.throw_damage, opponent.throw_points) = if world.outcome.is_some() || world.is_show
        {
            (0, 0)
        } else {
            self.throw_damage(world.program, opponent, damage)?
        };
        if !world.is_show && opponent.health < opponent.throw_damage {
            (opponent.health, opponent.throw_damage) = (-1, 0);
            opponent.given_points += core::mem::take(&mut opponent.throw_points);
            opponent.lose_by_throw(world);
            self.say(world, opponent.shout());
        }
        self.let_go(world, opponent, toss)
    }

    /// Damage and points of a throw, by its entry of the table of damage.
    pub(super) fn throw_damage(
        &self,
        program: &Program,
        opponent: &Fighter,
        attack: u8,
    ) -> Result<(i16, u32), DataError> {
        let damage = hit::throw_damage(program, attack, self.level, opponent.health)?;
        Ok((damage, score::attack_points(program, attack, false)?))
    }

    /// What is heard when they lose.
    pub(super) fn shout(&self) -> u16 {
        if self.character.style == Style::ChunLi { orders::HIGH_DEFEAT } else { orders::DEFEAT }
    }

    pub(super) fn lose_by_throw(&mut self, world: &mut World) {
        (self.slows_down, self.grip_ended) = (true, true);
        world.effects.push(Effect::hidden(Kind::SlowMotion, self.player.into()));
    }

    /// Ends a throw. The opponent flies away.
    pub(super) fn let_go(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        toss: Toss,
    ) -> Result<(), DataError> {
        opponent.toss = toss;
        opponent.state = State::Thrown(HurtPhase::Start);
        let is_beaten = world.program.is_super() && opponent.health < 0;
        if !core::mem::take(&mut opponent.held_dizzy) && !is_beaten {
            opponent.add_throw_stun(world, self.character.index)?;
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
        let table = holds(program, holder, self)?;
        let address = table + 4 * u32::from(holder.pose.hold);
        let [x, y, flags, variant] = program.bytes::<4>(address).ok_or(DataError { address })?;
        self.set_pixel_x(holder.pixel_x() + holder.mirrored((x as i8).into()));
        self.set_pixel_y(holder.pixel_y() + i16::from(y as i8));
        self.held_in_front = flags & 1 != 0;
        self.faces_right = (flags & 0x20 != 0) != holder.faces_right;
        self.show(program, Action::Held, variant)
    }
}

/// Where the list of places of who is held is, which depends on both characters.
pub(in crate::fight) fn holds(
    program: &Program,
    holder: &Fighter,
    held: &Fighter,
) -> Result<u32, DataError> {
    let table = if program.is_super() {
        let address = program.at(SUPER_HOLDS) + 4 * holder_index(holder);
        program.u32(address).ok_or(DataError { address })?
    } else {
        program.at(HOLDS) + u32::from(word(program, program.at(HOLDS) + 2 * holder_index(holder))?)
    };
    Ok(table + u32::from(word(program, table + 2 * holder_index(held))?))
}

fn holder_index(fighter: &Fighter) -> u32 {
    fighter.character.index.into()
}
