//! What Zangief does in *Super Street Fighter II*: his throws, and special moves that look for the
//! opponent even when there is nobody to hold.

use crate::fight::{
    AirThrowPhase, Attack, Effect, Fighter, Special, SpecialPhase, State, ThrowPhase, World,
    fighter::Action,
    hurt::Toss,
    input,
    motion::Readiness,
    revised::blows::throw_area,
    zangief::{SHOUT, SIDE_SHOUT},
};
use crate::{DataError, sound::orders};

/// Entries of the table of damage.
const THROW_DAMAGE: u8 = 11;
const FALL_DAMAGE: u8 = 14;
const LET_GO_DAMAGE: u8 = 12;
/// The first time, and the others.
const CLAW_DAMAGE: [u8; 2] = [7, 10];

/// One of the ways to squeeze the head of the opponent.
struct Claw {
    steps: u16,
    action: Action,
    /// With its place and its sound.
    spark: (u8, (i16, i16), u16),
}

/// With a kick, with a punch, and with a crouching punch.
const CLAWS: [Claw; 3] = [
    Claw { steps: 150, action: Action::Kick, spark: (2, (-42, 82), 0x2C) },
    Claw { steps: 180, action: Action::Punch, spark: (1, (-85, 85), 0x46) },
    Claw { steps: 180, action: Action::CrouchPunch, spark: (1, (-79, 72), 0x47) },
];
const CLAW_REST: u8 = 16;
/// Part of the claw of the computer.
const STARTS_HOLD: u8 = 3;

/// Speed and gravity.
type Leap = ((i16, i16), i16);
const SUPLEX: Leap = ((0x200, 0x600), 0x48);
const SUPLEX_REBOUND: Leap = ((0x280, 0x280), 0x48);
const KICK_SUPLEX: Leap = ((0xA0, 0x600), 0x80);
const KICK_SUPLEX_REST: u8 = 20;

/// The spinning piledriver, by strength: areas for holding, damage, and steps after missing.
const PILEDRIVERS: [Leap; 3] =
    [((0xE0, 0x580), 0x28), ((0xF0, 0x640), 0x28), ((0x100, 0x700), 0x28)];
const PILEDRIVER_AREAS: [u8; 3] = [11, 12, 13];
const PILEDRIVER_DAMAGE: [u8; 3] = [14, 15, 16];
const PILEDRIVER_FALL: i16 = 0x90;
const PILEDRIVER_REBOUND: Leap = ((0x300, 0x800), 0x60);
const MISS_STEPS: [u8; 3] = [16, 18, 20];
/// The spread of the damage, with enough health and with little.
const PILEDRIVER_SPREAD: [u8; 2] = [1, 1];
/// That of the strongest one of the computer (`0x86292`).
const COMPUTER_SPREAD: [u8; 2] = [1, 2];
const NEAR_SPREAD: [u8; 2] = [0, 17];
const FAR_SPREAD: [u8; 2] = [0, 1];

/// Steps after the turn of the stick in which each button counts, and all of them.
const TURN_LEFT: [u8; 3] = [u8::MAX, 10, 8];
const TURN_STEPS: u8 = 14;

/// The throw with the kicks. From near he falls back twice.
const NEAR_AREAS: [u8; 3] = [5, 4, 2];
const RUN_AREA: u8 = 5;
const NEAR_DAMAGE: [u8; 3] = [9, 11, 12];
const NEAR_LEAPS: [Leap; 3] = [((0xE0, 0x500), 0x48), ((0xE0, 0x700), 0x5C), ((0xE0, 0x840), 0x5C)];
/// The speeds of the computer, and what they lose (`0x86448`).
const COMPUTER_NEAR_SPEEDS: [(i16, i16); 3] = [(0x3E0, 0x12), (0x1A0, 0), (0xE0, 0)];
const NEAR_REBOUND: Leap = ((0x300, 0x600), 0x50);
const FIRST_FALL_DAMAGE: u8 = 4;
/// From far he runs first: speed, and the one with which he gives up.
const RUNS: [(i16, i16); 3] = [(0x680, 0x280), (0x700, 0x300), (0x780, 0x380)];
const RUN_DRAG: i16 = 0x40;
const FAR_DAMAGE: u8 = 12;
const FAR_LEAP: Leap = ((0x360, 0x640), 0x3C);
const FAR_DRAG: i16 = 14;
const FAR_FALL: i16 = 0xA0;
const FAR_REBOUND: Leap = ((0x200, 0x500), 0x42);

/// Offsets of his actions.
const PILEDRIVER: u16 = 0x4C;
const KICK_THROW: u16 = 0x50;
const LARIAT: u16 = 0x52;

/// How much he moves while he turns.
const LARIAT_SPEED: i32 = 0x1_4000;
const LARIAT_STEPS: u8 = 60;
/// Between the clouds of that of the computer.
const LARIAT_DUST: u8 = 28;
const LARIAT_SOUND: u16 = 0x3C;

/// What the original keeps for these moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(in crate::fight) struct Grapple {
    /// Nobody was near enough when the move started.
    pub(in crate::fight) misses: bool,
    /// Somebody was, but later.
    catches: bool,
    /// It is late for trying again.
    gives_up: bool,
    /// Steps since the turn of the stick.
    since: u8,
}

impl Fighter {
    /// Follows the stick and the buttons (`0x76DB0`).
    pub(in crate::fight) fn follow_revised_zangief(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        for (buttons, kind) in
            [(input::PUNCHES, Special::Lariat), (input::KICKS, Special::QuickLariat)]
        {
            if world.buttons.pressed & buttons != buttons {
                continue;
            }
            match self.readiness(world) {
                Readiness::Free => self.start_grapple(world, opponent, kind, 0)?,
                Readiness::Hurt => {
                    self.waiting_special = self.waiting_special.or(Some((kind, buttons)));
                }
                Readiness::Busy => {}
            }
        }
        for (kick, kind) in [(false, Special::Piledriver), (true, Special::Suplex)] {
            let turn = self.zangief.turn_of(kick);
            if !turn.follow(world.program, world.buttons.held, world.rng)? {
                continue;
            }
            let mask = if kick { input::KICKS } else { input::PUNCHES };
            let button = world.pressed_or_released(mask);
            let since = turn.wait;
            if button != 0 {
                let counts = |&strength: &u8| {
                    since <= TURN_LEFT[usize::from(strength)]
                        && button & input::attack(kick, strength) != 0
                };
                let Some(strength) = (0..3).find(counts) else { continue };
                match self.readiness(world) {
                    Readiness::Free => {
                        self.zangief.grapple.since = since;
                        self.start_grapple(world, opponent, kind, strength)?;
                    }
                    Readiness::Hurt if self.waiting_special.is_none() => {
                        self.waiting_special = Some((kind, input::attack(kick, strength)));
                        self.zangief.grapple.since = since;
                    }
                    _ => {}
                }
                continue;
            }
            turn.wait += 1;
            if turn.wait >= TURN_STEPS {
                turn.forget();
            }
        }
        Ok(())
    }

    /// Starts a special move. Without anybody near enough, the holds start too, but they miss.
    pub(in crate::fight) fn start_grapple(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        strength: u8,
    ) -> Result<(), DataError> {
        let area = match kind {
            Special::Piledriver => Some(PILEDRIVER_AREAS[usize::from(strength)]),
            Special::Suplex => Some(NEAR_AREAS[usize::from(strength)]),
            _ => None,
        };
        let mut misses = false;
        if let Some(area) = area {
            misses = !self.grab_with(world, opponent, area)?;
            self.zangief.turn_of(kind == Special::Suplex).forget();
            // The computer never says where to, and always leaps to the right.
            self.zangief.to_right = self.cpu.plays || world.buttons.held & input::RIGHT != 0;
        } else {
            world.sounds.push(SHOUT);
        }
        let since = self.zangief.grapple.since;
        self.zangief.grapple = Grapple { misses, since, ..Default::default() };
        self.zangief.strength = strength;
        self.zangief.phase = 0;
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        if !misses {
            self.attacking = true;
            self.count_special();
        }
        Ok(())
    }

    fn grab_with(
        &mut self,
        world: &World,
        opponent: &mut Fighter,
        area: u8,
    ) -> Result<bool, DataError> {
        let area = throw_area(world.program, self.character.index, area)?;
        self.grab(opponent, world.program, area, false)
    }

    fn next_grapple_pose(&mut self, world: &World) -> Result<(), DataError> {
        self.timer = 1;
        self.advance_pose(world.program)
    }

    fn take_off(&mut self, (speed, gravity): Leap, to_right: bool) {
        self.velocity = if to_right { speed } else { (-speed.0, speed.1) };
        self.deceleration = (0, gravity);
    }

    fn falls_on_ground(&mut self) -> bool {
        self.velocity.1 < 0 && self.touches_ground()
    }

    /// Advances a special move (`0x77EDE`).
    pub(in crate::fight) fn advance_grapple(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
    ) -> Result<(), DataError> {
        let grapple = self.zangief.grapple;
        match kind {
            Special::Lariat | Special::QuickLariat => {
                self.advance_revised_lariat(world, opponent, kind == Special::QuickLariat)
            }
            Special::Piledriver if grapple.misses => {
                self.advance_missed_piledriver(world, opponent)
            }
            Special::Piledriver => self.advance_revised_piledriver(world, opponent),
            _ if grapple.catches => self.advance_far_suplex(world, opponent),
            _ if grapple.misses => self.advance_run(world, opponent),
            _ => self.advance_near_suplex(world, opponent),
        }
    }

    /// `0x77EFE` and `0x77F94`
    fn advance_revised_lariat(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        quick: bool,
    ) -> Result<(), DataError> {
        if self.zangief.phase == 0 {
            (self.zangief.phase, self.zangief.timer) = (1, LARIAT_STEPS);
            // The computer raises it later, but again and again.
            self.zangief.dust_wait = LARIAT_DUST;
            if !self.cpu.plays {
                world.effects.push(Effect::turn_dust(world.program, self));
            }
            return self.show_entry(world.program, LARIAT, quick.into()).map(drop);
        }
        if self.cpu.plays {
            if self.zangief.dust_wait == 0 {
                self.zangief.dust_wait = LARIAT_DUST;
                world.effects.push(Effect::turn_dust(world.program, self));
            }
            self.zangief.dust_wait -= 1;
        }
        let held = world.buttons.held;
        self.x += LARIAT_SPEED
            * (i32::from(held & input::RIGHT != 0) - i32::from(held & input::LEFT != 0));
        if !self.cpu.plays && self.loses_floor() {
            return self.drop_down(world);
        }
        let ends = if quick {
            self.animation_ended()
        } else {
            self.zangief.timer -= 1;
            self.zangief.timer == 0
        };
        if ends {
            return self.end_revised(world, opponent);
        }
        if world.clock.is_multiple_of(16) {
            let is_swing = quick || self.cpu.plays;
            world.sounds.push(if is_swing { orders::SWING + 2 } else { LARIAT_SOUND });
        }
        self.advance_pose(world.program)
    }

    /// The same button can still hold somebody who comes near (`0x781A8`).
    fn tries_again(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        let strength = self.zangief.strength;
        let button = world.buttons.pressed | world.buttons.released;
        let pressed = world.pressed_or_released(input::PUNCHES);
        if button & input::PUNCHES != 0 {
            if self.zangief.grapple.since > TURN_LEFT[usize::from(strength)] {
                self.zangief.grapple.gives_up = true;
                return Ok(false);
            }
            if pressed & input::attack(false, strength) != 0
                && !self.airborne
                && self.health == self.settled_health
                && world.outcome.is_none()
                && !world.throwing
                && self.grab_with(world, opponent, PILEDRIVER_AREAS[usize::from(strength)])?
            {
                self.zangief.grapple = Grapple::default();
                self.zangief.phase = 0;
                self.attacking = true;
                self.count_special();
                return Ok(true);
            }
        }
        self.zangief.grapple.since += 1;
        if self.zangief.grapple.since >= TURN_STEPS {
            self.zangief.grapple.gives_up = true;
        }
        Ok(false)
    }

    /// `0x78276`
    fn advance_missed_piledriver(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if !self.zangief.grapple.gives_up && self.tries_again(world, opponent)? {
            return Ok(());
        }
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                self.zangief.timer = MISS_STEPS[usize::from(self.zangief.strength)];
                self.show_entry(world.program, PILEDRIVER, 2).map(drop)
            }
            _ => self.recover_from_miss(world, opponent),
        }
    }

    /// Waits in the pose with a mark, and then the rest.
    fn recover_from_miss(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        const LAST: u8 = 0xFF;
        if self.zangief.phase == LAST {
            if self.animation_ended() {
                return self.end_revised(world, opponent);
            }
        } else if self.pose_mark() != 0 {
            self.zangief.timer -= 1;
            if self.zangief.timer > 0 {
                return Ok(());
            }
            self.zangief.phase = LAST;
            self.timer = 1;
        }
        self.advance_pose(world.program)
    }

    /// `0x78022`
    fn advance_revised_piledriver(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.zangief.strength);
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                world.sounds.push(SHOUT);
                return self.show_entry(program, PILEDRIVER, 0).map(drop);
            }
            1 => {
                if self.pose_mark() != 0 {
                    self.zangief.phase = 2;
                    self.airborne = true;
                    self.take_off(PILEDRIVERS[strength], self.zangief.to_right);
                }
            }
            2 | 3 => {
                self.move_in_air();
                if self.zangief.phase == 2 {
                    if self.velocity.1 < 0 {
                        self.zangief.phase = 3;
                        (self.velocity.1, self.deceleration.1) = (0, PILEDRIVER_FALL);
                    }
                } else if self.touches_ground() {
                    self.zangief.phase = 4;
                    return self.show_entry(program, PILEDRIVER, 1).map(drop);
                }
                if self.pose_mark() != 0 {
                    self.pose.flags &= 0xFF00;
                    world.sounds.push(orders::SWING + 2);
                }
            }
            4 => {
                self.zangief.phase = 5;
                let spark = (self.zangief.strength, (0, 0));
                let spread = match strength {
                    2 if self.cpu.plays => COMPUTER_SPREAD,
                    _ => PILEDRIVER_SPREAD,
                };
                let damage = (PILEDRIVER_DAMAGE[strength], spread);
                self.slam_with_spread(world, opponent, damage, Toss::Highest, spark)?;
                self.take_off(PILEDRIVER_REBOUND, !self.faces_right);
                return Ok(());
            }
            5 => {
                self.zangief.phase = 6;
                self.timer = 1;
            }
            _ => return self.come_back_from_throw(world, opponent),
        }
        self.advance_pose(program)
    }

    /// Falls after throwing somebody.
    fn come_back_from_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.move_in_air();
        if self.falls_on_ground() {
            return self.finish_on_feet(world, opponent);
        }
        Ok(())
    }

    /// Runs to look for the opponent (`0x7848A`).
    fn advance_run(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.zangief.strength);
        let (speed, slowest) = RUNS[strength];
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                self.zangief.timer = MISS_STEPS[strength];
                self.velocity = (self.towards(speed), 0);
                self.deceleration = (self.towards(RUN_DRAG), 0);
                return self.show_entry(program, KICK_THROW, 2 + strength as u8).map(drop);
            }
            1 if self.pose_mark() == 0 => {
                self.move_in_air();
                if self.loses_floor() {
                    return self.drop_down(world);
                }
                if self.grab_with(world, opponent, RUN_AREA)? {
                    self.zangief.grapple.catches = true;
                    self.zangief.phase = 0;
                    self.attacking = true;
                    self.count_special();
                    return self.advance_far_suplex(world, opponent);
                }
                if (self.towards(self.velocity.0) as u16) < slowest as u16 {
                    self.zangief.phase = 2;
                    return self.show_entry(program, PILEDRIVER, 2).map(drop);
                }
            }
            1 => {}
            2 => {
                self.move_in_air();
                if self.towards(self.velocity.0) < 0 {
                    (self.velocity.0, self.deceleration.0) = (0, 0);
                }
                return self.recover_from_miss(world, opponent);
            }
            _ => return self.recover_from_miss(world, opponent),
        }
        self.advance_pose(program)
    }

    /// The throw after running (`0x782F2`).
    fn advance_far_suplex(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                world.sounds.push(SHOUT);
                self.show_entry(program, KICK_THROW, 5).map(drop)
            }
            1 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.zangief.phase = 2;
                    self.move_pixels(self.towards(7));
                    self.y += 9 << 16;
                    self.take_off(FAR_LEAP, self.faces_right);
                    self.deceleration.0 = self.towards(FAR_DRAG);
                }
                Ok(())
            }
            2 => {
                self.move_in_air();
                if self.velocity.1 > 0x280 {
                    return Ok(());
                }
                self.zangief.phase = 3;
                self.deceleration.1 = FAR_FALL;
                self.next_grapple_pose(world)
            }
            3 => {
                self.move_in_air();
                if self.velocity.1 >= 0 {
                    return Ok(());
                }
                self.zangief.phase = 4;
                self.next_grapple_pose(world)
            }
            4 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.zangief.phase = 5;
                }
                Ok(())
            }
            5 => {
                self.zangief.phase = 6;
                self.opponent_at_right = self.faces_right;
                let damage = (FAR_DAMAGE, FAR_SPREAD);
                self.slam_with_spread(world, opponent, damage, Toss::Slam, (2, (-0x60, 0)))
            }
            6 => {
                self.zangief.phase = 7;
                self.take_off(FAR_REBOUND, !self.faces_right);
                self.next_grapple_pose(world)?;
                self.fall_after_suplex(world)
            }
            7 => self.fall_after_suplex(world),
            _ => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    return self.end_revised(world, opponent);
                }
                Ok(())
            }
        }
    }

    fn fall_after_suplex(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.pose_mark() == 0 {
            self.advance_pose(world.program)?;
        }
        self.move_in_air();
        if self.falls_on_ground() {
            self.zangief.phase += 1;
            self.next_grapple_pose(world)?;
            world.sounds.push(orders::LAND);
        }
        Ok(())
    }

    /// The throw with a kick from near (`0x785B4`).
    fn advance_near_suplex(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = usize::from(self.zangief.strength);
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                self.show_entry(program, KICK_THROW, 0).map(drop)
            }
            1 if self.pose_mark() == 0 => self.advance_pose(program),
            1 => {
                self.zangief.phase = 2;
                self.pose.flags &= 0xFF00;
                self.hurt_against_floor(world, opponent)
            }
            2 => {
                self.advance_pose(program)?;
                let mark = self.pose_mark();
                if mark != 0 {
                    self.go_to_bitten(program, opponent)?;
                }
                if mark == 2 {
                    self.zangief.phase = 3;
                    self.set_pixel_y(Self::GROUND);
                    world.sounds.push(orders::FALL);
                }
                self.pose.flags &= 0xFF00;
                Ok(())
            }
            3 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.zangief.phase = 4;
                    self.airborne = true;
                    self.take_off(NEAR_LEAPS[strength], self.faces_right);
                    if self.cpu.plays {
                        let (speed, drag) = COMPUTER_NEAR_SPEEDS[strength];
                        (self.velocity.0, self.deceleration.0) =
                            (self.towards(speed), self.towards(drag));
                    }
                }
                Ok(())
            }
            phase @ (4 | 5) => {
                self.move_in_air();
                if self.velocity.1 > if phase == 4 { 0x4C0 } else { -0x80 } {
                    return Ok(());
                }
                self.zangief.phase += 1;
                self.next_grapple_pose(world)?;
                // The computer goes on in the same step (`0x86460`).
                if self.cpu.plays { self.advance_near_suplex(world, opponent) } else { Ok(()) }
            }
            6 => {
                self.move_in_air();
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.go_to_bitten(program, opponent)?;
                    self.pose.flags &= 0xFF00;
                }
                if self.touches_ground() {
                    self.zangief.phase = 7;
                    self.airborne = false;
                }
                Ok(())
            }
            7 => {
                self.zangief.phase = 8;
                self.opponent_at_right = self.faces_right;
                let damage = (NEAR_DAMAGE[strength], NEAR_SPREAD);
                self.slam_with_spread(world, opponent, damage, Toss::Slam, (2, (-0x28, 0)))?;
                self.take_off(NEAR_REBOUND, !self.faces_right);
                Ok(())
            }
            8 => {
                self.zangief.phase = 9;
                self.show_entry(program, KICK_THROW, 1)?;
                self.fall_after_suplex(world)
            }
            9 => self.fall_after_suplex(world),
            _ if self.animation_ended() => self.end_revised(world, opponent),
            _ => self.advance_pose(program),
        }
    }

    /// The first fall. Nobody loses by it (`0x4400`).
    fn hurt_against_floor(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.hitstop = 2;
        let at = (self.pixel_x() + self.mirrored(-0x64), self.pixel_y());
        world.effects.push(Effect::spark(2, self.player.into(), at, opponent.faces_right));
        world.sounds.push(orders::FALL);
        if world.outcome.is_none() && !world.is_show {
            let (damage, points) = self.throw_damage(world.program, opponent, FIRST_FALL_DAMAGE)?;
            opponent.health = (opponent.health - damage).max(0);
            opponent.settled_health = opponent.health;
            opponent.given_points += points;
        }
        Ok(())
    }

    /// Advances a throw with a single button (`0x7787E`).
    pub(in crate::fight) fn advance_zangief_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.zangief.phase = 0;
            let kind = Attack::Throw(ThrowPhase::Hold);
            self.state = State::Attack { kind, started: true };
        }
        match (self.zangief.crouching, self.kick, self.variant) {
            (true, ..) => self.advance_revised_claw(world, opponent, 2),
            (false, false, 4) => self.advance_revised_suplex(world, opponent),
            (false, false, _) => self.advance_revised_claw(world, opponent, 1),
            (false, true, 7 | 9) => self.advance_kick_suplex(world, opponent),
            _ => self.advance_revised_claw(world, opponent, 0),
        }
    }

    /// `0x77976`
    fn advance_revised_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        number: usize,
    ) -> Result<(), DataError> {
        let claw = &CLAWS[number];
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                if self.cpu.plays {
                    // The hold of the computer starts one step later.
                    self.zangief.phase = STARTS_HOLD;
                } else {
                    self.start_hold(world)?;
                    self.numbered.hold = claw.steps;
                }
                return self.show(world.program, claw.action, self.variant);
            }
            STARTS_HOLD => {
                self.zangief.phase = 1;
                self.start_hold(world)?;
                self.numbered.hold = claw.steps;
                return Ok(());
            }
            1 => {}
            _ => {
                self.zangief.timer -= 1;
                if self.zangief.timer == 0 {
                    return self.end_revised(world, opponent);
                }
                return Ok(());
            }
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
        } else {
            if self.pose_mark() == 0 {
                return self.advance_pose(world.program);
            }
            self.pose.flags &= 0xFF00;
            if number == 0 {
                world.effects.push(Effect::bite(self));
            }
            let (spark, (x, y), sound) = claw.spark;
            let spark = (spark, (self.mirrored(x), y), sound);
            if !self.hurt_held(world, opponent, spark, CLAW_DAMAGE)? {
                return self.advance_pose(world.program);
            }
        }
        (self.zangief.phase, self.zangief.timer) = (2, CLAW_REST);
        Ok(())
    }

    /// `0x77A9A`
    fn advance_revised_suplex(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                world.sounds.push(SIDE_SHOUT);
                self.show(program, Action::Punch, self.variant)
            }
            1 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    (self.zangief.phase, self.zangief.waits) = (2, false);
                    self.take_off(SUPLEX, world.buttons.held & input::RIGHT != 0);
                }
                Ok(())
            }
            2 => {
                if !self.zangief.waits {
                    self.advance_pose(program)?;
                    self.zangief.waits = self.pose_mark() == 2;
                }
                self.move_in_air();
                if !self.falls_on_ground() {
                    return Ok(());
                }
                self.zangief.phase = 3;
                if !self.zangief.waits {
                    self.next_grapple_pose(world)?;
                }
                self.opponent_at_right = self.faces_right;
                self.slam(world, opponent, THROW_DAMAGE, Toss::Slam, (2, (-0x10, 0)))
            }
            3 => {
                self.zangief.phase = 4;
                self.next_grapple_pose(world)?;
                self.take_off(SUPLEX_REBOUND, !self.faces_right);
                Ok(())
            }
            _ => self.come_back_from_throw(world, opponent),
        }
    }

    /// `0x77BEC`
    fn advance_kick_suplex(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.zangief.phase {
            0 => {
                self.zangief.phase = 1;
                world.sounds.push(SHOUT);
                self.show(program, Action::Kick, 9)
            }
            1 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.zangief.phase = 2;
                    self.take_off(KICK_SUPLEX, !self.faces_right);
                    self.move_pixels(self.mirrored(12));
                    self.y += 0x27 << 16;
                }
                Ok(())
            }
            2 => {
                self.move_in_air();
                if self.falls_on_ground() {
                    self.zangief.phase = 3;
                    return self.next_grapple_pose(world);
                }
                if self.pose_mark() == 0 { Ok(()) } else { self.advance_pose(program) }
            }
            3 => {
                (self.zangief.phase, self.zangief.timer) = (4, KICK_SUPLEX_REST);
                self.opponent_at_right = self.faces_right;
                self.slam(world, opponent, THROW_DAMAGE, Toss::Normal, (2, (0x77, 0)))?;
                opponent.hit_to_right = !self.faces_right;
                Ok(())
            }
            4 => {
                self.zangief.timer -= 1;
                if self.zangief.timer > 0 {
                    return Ok(());
                }
                self.zangief.phase = 5;
                self.next_grapple_pose(world)
            }
            _ if self.animation_ended() => self.end_revised(world, opponent),
            _ => self.advance_pose(program),
        }
    }

    /// Throws in the air (`0x77D48` and `0x77E1A`).
    pub(in crate::fight) fn advance_zangief_air_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.zangief.phase = 1;
            let kind = Attack::AirThrow(AirThrowPhase::Hold);
            self.state = State::Attack { kind, started: true };
            self.faces_right = if self.cpu.plays {
                self.cpu.throws_to_right()
            } else {
                world.buttons.held & input::LEFT != 0
            };
            self.hitstop = 12;
            if self.kick {
                world.sounds.push(SHOUT);
            }
            return Ok(());
        }
        let program = world.program;
        let back = !self.faces_right;
        match self.zangief.phase {
            1 => {
                self.move_in_air();
                let lands = self.falls_on_ground();
                if lands && core::mem::take(&mut self.airborne) {
                    world.sounds.push(orders::LAND);
                }
                if self.pose_mark() == 0 {
                    return self.advance_pose(program);
                }
                self.zangief.phase = if lands { 3 } else { 2 };
                self.opponent_at_right = self.faces_right != self.kick;
                let (damage, toss) = match (self.kick, lands) {
                    (true, _) => (LET_GO_DAMAGE, Toss::High),
                    (false, true) => (LET_GO_DAMAGE, Toss::Low),
                    (false, false) => (FALL_DAMAGE, Toss::Down),
                };
                self.release(world, opponent, back, damage, toss)?;
                if lands && !self.kick {
                    world.shake_ground();
                }
                Ok(())
            }
            2 => {
                self.move_in_air();
                if self.falls_on_ground() {
                    self.zangief.phase = 3;
                    world.sounds.push(orders::LAND);
                }
                self.advance_pose(program)
            }
            _ => {
                if !self.kick {
                    (self.faces_right, self.opponent_at_right) = (back, back);
                }
                self.start_standing(world, opponent)
            }
        }
    }
}
