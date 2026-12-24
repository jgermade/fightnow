//! The attacks of Chun-Li when the computer plays with her (`0x34384`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        AirThrowPhase, Attack, JumpPhase, Special, SpecialPhase, State, ThrowPhase,
        chun_li::{
            AIR_THROW_AREAS, AIR_THROW_DAMAGE, AIR_THROW_HEIGHT, AIR_THROW_PAUSE,
            CHAMPION_AIR_THROW_AREA, CLOSE_KICK, CLOSE_PUNCH, ChunLiAction, EDGES, REBOUND,
            SPIN_SHOUT, THROW_AREA, THROW_DISTANCE, THROW_SOUND,
        },
        fighter::Action,
        hurt::Toss,
    },
    sound::orders,
};

/// Steps before she attacks again after jumping on somebody.
pub(in crate::fight::cpu) const STOMP_WAIT: u8 = 0x23;

impl Fighter {
    pub(super) fn chun_li_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        match kind {
            Attack::Throw(_) if !started => {
                // It shows the same again.
                self.state = State::Attack { kind, started: true };
                self.show(world.program, Action::Punch, self.variant)
            }
            Attack::Throw(phase) => self.advance_chun_li_throw(world, opponent, phase, true),
            Attack::AirThrow(phase) => self.air_throw_cpu(world, opponent, phase, started),
            Attack::Stomp => self.stomp_cpu(world, opponent),
            _ if !started => self.start_chun_li_cpu(world, opponent, kind),
            _ if self.animation_ended() => {
                self.forget_attack();
                if self.pose.crouched {
                    self.crouch_again(world, opponent)
                } else {
                    self.stand_again(world, opponent)
                }
            }
            _ => {
                // One of them does not start again in *Champion Edition*.
                let is_new = world.program.is_champion();
                let can_repeat =
                    self.strength == 0 && !(is_new && kind == Attack::Crouching && !self.kick);
                if can_repeat && self.pose_mark() != 0 && self.repeats(world, opponent)? {
                    if self.leave_repeated(world, opponent)? {
                        return Ok(());
                    }
                    return self.show_chun_li_cpu(world, kind);
                }
                self.advance_pose(world.program)
            }
        }
    }

    fn start_chun_li_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        if asked.is_special {
            let (kind, action, variant) = if self.kick {
                (Special::LightningKick, ChunLiAction::Lightning, self.strength)
            } else {
                (Special::SpinningKick, ChunLiAction::SpinStart, 0)
            };
            self.state = State::Special { kind, phase: SpecialPhase::Start };
            (self.chun_li.phase, self.chun_li.strength) = (0, self.strength);
            self.chun_li.timer = asked.steps as i8;
            self.show_entry(program, 2 * action as u16, variant)?;
            if self.kick {
                if program.is_champion() {
                    // It checks that nobody has changed the program, but only sometimes (`0x4892E` there).
                    world.rng.next();
                }
                return Ok(());
            }
            world.sounds.push(SPIN_SHOUT);
            world.sounds.push(SPIN_SHOUT);
            return self.advance_spinning_kick(world, opponent);
        }
        if kind == Attack::Standing
            && !self.kick
            && self.strength > 0
            && asked.near
            && world.distance as u16 <= THROW_DISTANCE
            && self.grab(opponent, program, THROW_AREA, false)?
        {
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: false };
            self.faces_right = asked.to_right;
            self.variant = 5 + self.strength;
            world.sounds.push(THROW_SOUND);
            return self.show(program, Action::Punch, self.variant);
        }
        self.state = State::Attack { kind, started: true };
        self.show_chun_li_cpu(world, kind)
    }

    fn show_chun_li_cpu(&mut self, world: &mut World, kind: Attack) -> Result<(), DataError> {
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let (action, variant) = match (kind, self.kick) {
            (Attack::Crouching, false) => (Action::CrouchPunch, self.strength),
            (Attack::Crouching, true) => (Action::CrouchKick, self.strength),
            (_, false) => {
                let far = distance >= CLOSE_PUNCH[strength];
                (Action::Punch, 2 * self.strength + u8::from(far))
            }
            (_, true) => {
                let far = distance >= CLOSE_KICK[strength];
                (Action::Kick, [[0, 1], [2, 4], [5, 7]][strength][usize::from(far)])
            }
        };
        self.variant = variant;
        world.sounds.push(orders::SWING + u16::from(self.strength));
        self.show(world.program, action, variant)
    }

    /// The lightning kick (`0x34CB2`), which lasts what the order says.
    pub(in crate::fight) fn lightning_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.chun_li.phase != 0 {
            // Only in *Champion Edition* there is something after it.
            return if self.pose.flags >> 8 == 0x80 {
                self.finish_attack(world, opponent)
            } else {
                self.advance_pose(world.program)
            };
        }
        if self.animation_ended() {
            world.sounds.push(THROW_SOUND);
        }
        if world.outcome.is_none() {
            self.chun_li.timer = self.chun_li.timer.wrapping_sub(1);
        }
        if world.outcome.is_some() || self.chun_li.timer == 0 {
            if world.program.is_champion() {
                return self.end_lightning(world);
            }
            return self.finish_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// In the air it can be a throw, or going down on the opponent (`0x3425C`).
    pub(super) fn chun_li_cpu_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let high = (self.pixel_y() - Self::GROUND) as u16 >= AIR_THROW_HEIGHT;
        let area = if program.is_champion() { CHAMPION_AIR_THROW_AREA } else { AIR_THROW_AREAS[1] };
        if !self.kick
            && asked.near
            && self.strength > 0
            && high
            && self.grab(opponent, program, area, true)?
        {
            self.start_attack(Attack::AirThrow(AirThrowPhase::Hold));
            return Ok(());
        }
        let moves = usize::from(self.velocity.0 != 0);
        let stomps = self.kick && self.strength == 1 && asked.variant;
        let (action, variants) = if self.kick {
            (Action::JumpKick, [[0, 5], if stomps { [1, 8] } else { [3, 6] }, [4, 7]])
        } else {
            (Action::JumpPunch, [[0, 3], [1, 4], [2, 5]])
        };
        if stomps {
            self.numbered.has_hit = false;
            self.start_attack(Attack::Stomp);
        }
        world.sounds.push(orders::SWING + u16::from(self.strength));
        self.show(program, action, variants[usize::from(self.strength)][moves])
    }

    /// The throw in the air (`0x3496E`).
    fn air_throw_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: AirThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::AirThrow(phase), started: true };
        if !started {
            self.state = state(phase);
            self.hitstop = AIR_THROW_PAUSE;
            self.faces_right = self.cpu.plan.attack.to_right;
            world.sounds.push(THROW_SOUND);
            return self.show(program, Action::JumpPunch, 6);
        } else if phase == AirThrowPhase::Hold {
            self.move_in_air();
            let lands = self.velocity.1 < 0 && self.touches_ground();
            if !lands && self.pose_mark() & 0x80 == 0 {
                return self.advance_pose(program);
            }
            let to_right = self.faces_right;
            self.opponent_at_right = to_right;
            if lands {
                self.state = state(AirThrowPhase::Crash);
                self.show(program, Action::JumpPunch, 8)?;
                return self.release(world, opponent, to_right, AIR_THROW_DAMAGE, Toss::Far);
            }
            self.state = State::Jump(JumpPhase::Attack);
            self.attacking = false;
            self.cpu.plan.attacks = false;
            self.cpu.plan.air_attack = false;
            return self.release(world, opponent, to_right, AIR_THROW_DAMAGE, Toss::Down);
        } else if self.animation_ended() {
            self.cpu.plan.air_attack = false;
            self.cpu.plan.jumps = false;
            return self.land_from_attack(world, opponent);
        }
        self.advance_pose(program)
    }

    /// Goes down on the opponent, and jumps again when she hits (`0x348BE`).
    fn stomp_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        if self.numbered.has_hit {
            self.state = State::Jump(JumpPhase::Air);
            self.attacking = false;
            if !world.program.is_champion() {
                self.timer = 1;
            }
            self.cpu.plan.air_attack = false;
            self.cpu.plan.air_wait = STOMP_WAIT;
            let speed = self.velocity.0;
            (self.velocity, self.deceleration) = REBOUND;
            let place = self.pixel_x() - world.camera_x;
            let goes_left = place >= EDGES.0
                && (place > EDGES.1 || speed < 0 || speed == 0 && !self.faces_right);
            if goes_left {
                self.turn_back();
            }
            return Ok(());
        }
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            self.cpu.plan.jumps = false;
            return self.land_from_attack(world, opponent);
        } else if self.animation_ended() && !world.program.is_champion() {
            return Ok(());
        }
        self.advance_pose(world.program)
    }
}
