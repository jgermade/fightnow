//! The attacks of Zangief when the computer plays with him (`0x335D8`).

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, Special, SpecialPhase, State, ThrowPhase,
        fighter::Action,
        zangief::{
            AREA, CLAW_DISTANCE, KICK_THROW_DISTANCE, LARIAT_STEPS, PILEDRIVER_AREA, SHOUT,
            SIDE_SHOUT, THROW_DISTANCE,
        },
    },
    sound::orders,
};

/// Distances from which each kick is the far one, by strength, and the weak punch.
const FAR_KICK: [u16; 3] = [0x20, 0x38, 0x26];
const FAR_PUNCH: u16 = 0x28;
const LARIAT: u8 = 8;

impl Fighter {
    pub(super) fn zangief_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if !started && !matches!(kind, Attack::Throw(_)) {
            return self.start_zangief_cpu(world, opponent, kind);
        }
        self.advance_zangief_attack(world, opponent, kind, started)
    }

    fn start_zangief_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let crouching = kind == Attack::Crouching;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        (self.zangief.crouching, self.zangief.phase) = (crouching, 0);
        self.state = State::Attack { kind, started: true };
        if asked.is_special {
            if !self.kick {
                self.state = State::Attack { kind: Attack::Standing, started: true };
                self.zangief.crouching = false;
                self.zangief.timer = LARIAT_STEPS;
                self.variant = LARIAT;
                world.sounds.push(SHOUT);
                self.tally.special();
                return self.show(world.program, Action::Punch, LARIAT);
            }
            let area = if world.program.is_champion() { PILEDRIVER_AREA } else { AREA };
            if !self.grab(opponent, world.program, area, false)? {
                return self.end_zangief_attack(world, opponent);
            }
            let kind = Special::Piledriver;
            self.state = State::Special { kind, phase: SpecialPhase::Start };
            self.zangief.strength = self.strength;
            // The original looks at a place that nobody writes.
            self.zangief.to_right = true;
            return self.advance_piledriver(world, opponent);
        }
        if asked.near && self.strength > 0 && self.hold_cpu(world, opponent)? {
            return Ok(());
        }
        self.zangief.repeats = self.strength == 0 && (!self.kick || crouching);
        self.show_zangief_cpu(world)
    }

    /// Tries to hold the opponent. Returns whether it does.
    fn hold_cpu(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<bool, DataError> {
        let program = world.program;
        let distance = world.distance as u16;
        let crouching = self.zangief.crouching;
        let reach = match (self.kick, crouching, self.strength) {
            (true, true, _) => return Ok(false),
            (true, false, _) => KICK_THROW_DISTANCE,
            (false, true, 2) => u16::MAX,
            _ => CLAW_DISTANCE,
        };
        if distance > reach || !self.grab(opponent, program, AREA, false)? {
            return Ok(false);
        }
        let claws = !self.kick && distance > THROW_DISTANCE;
        let to_right = self.cpu.plan.attack.to_right;
        let (action, variant) = match (self.kick, crouching) {
            (true, _) => (Action::Kick, 5 + self.strength),
            (_, false) => (Action::Punch, 2 * self.strength + 2 + u8::from(claws)),
            (_, true) => (Action::CrouchPunch, 2 + self.strength + if claws { 2 } else { 0 }),
        };
        self.variant = variant;
        if !claws {
            if self.kick {
                self.faces_right = to_right;
            } else if crouching || self.strength == 2 {
                self.faces_right = !to_right;
            }
            let from_side = crouching || !self.kick && self.strength == 1;
            world.sounds.push(if from_side { SIDE_SHOUT } else { SHOUT });
        }
        // The claws need another step to start.
        self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: !claws };
        self.show(program, action, variant)?;
        Ok(true)
    }

    fn show_zangief_cpu(&mut self, world: &mut World) -> Result<(), DataError> {
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let (action, variant) = match (self.zangief.crouching, self.kick) {
            (true, false) => (Action::CrouchPunch, self.strength),
            (true, true) => (Action::CrouchKick, self.strength),
            (false, false) if strength == 0 => (Action::Punch, u8::from(distance >= FAR_PUNCH)),
            (false, false) => (Action::Punch, 1 + self.strength),
            (false, true) => {
                let far = distance >= FAR_KICK[strength];
                (Action::Kick, [[0, 1], [2, 3], [5, 4]][strength][usize::from(far)])
            }
        };
        self.variant = variant;
        self.swing_as(world, self.strength);
        self.show(world.program, action, variant)
    }

    /// Goes on with the attack of a button (`0x33F5A`).
    pub(in crate::fight) fn advance_zangief_button_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.animation_ended() {
            return self.end_zangief_attack(world, opponent);
        } else if self.zangief.repeats && self.pose_mark() != 0 && self.repeats(world, opponent)? {
            if self.leave_repeated(world, opponent)? {
                return Ok(());
            }
            return self.show_zangief_cpu(world);
        }
        self.advance_pose(world.program)
    }

    /// `0x334EE`
    pub(super) fn zangief_cpu_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let straight = self.velocity.0 == 0;
        let (action, variant) = match (self.kick, self.strength) {
            (true, strength) => (Action::JumpKick, strength + if straight { 0 } else { 3 }),
            (_, 0) => (Action::JumpPunch, if straight { 0 } else { 7 }),
            (_, 1) if !straight => (Action::JumpPunch, 1),
            (_, 1) => (Action::JumpPunch, if asked.variant { 2 } else { 8 }),
            (..) => {
                let side = if straight { 3 } else { 5 };
                (Action::JumpPunch, side + u8::from(asked.variant))
            }
        };
        // The strong kick sounds like a weak one.
        let sound = if self.kick && self.strength == 2 { 0 } else { self.strength };
        world.sounds.push(orders::SWING + u16::from(sound));
        self.show(world.program, action, variant)
    }
}
