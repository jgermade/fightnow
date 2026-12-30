//! What M. Bison (`0x49CB8`) and Vega (`0x4B2FA`) do in another way when the computer of
//! *Champion Edition* plays with them.

use super::{Fighter, World};
use crate::{
    DataError,
    fight::{
        Attack, State, ThrowPhase, Wall,
        attack::Area,
        bosses::{Leap, Stomp},
        effects::HIT_STRONG,
        fighter::Action,
        guile::SCORES_MORE,
        hurt::Toss,
        word,
    },
    rom::{Program, Table},
    sound::orders,
};

/// Bison has another area, but the game reads it from a table and he does not say which one of his. It takes what comes
/// after it by the strength, which are those of Sagat and Balrog (`0x4BFA6`).
const BISON_AREAS: [Area; 2] = [[-24, 53, 24, 16], [-32, 53, 32, 16]];
const BISON_THROW: u8 = 3;
pub(in crate::fight) const CRUSHERS: [u16; 3] = [0x50, 0x52, 0x54];
pub(in crate::fight) const STOMP: u16 = 0x56;
pub(in crate::fight) const SCISSORS: u16 = 0x58;
pub(in crate::fight) const CRUSHER_SHOUT: u16 = 0x3D;
/// Speeds of the psycho crushers, and in how many steps they end at most. The original reads two of the numbers of the
/// steps from the wrong place, and the last one is not even in its list.
const CRUSHER_SPEEDS: [(i16, u8); 3] = [(0x500, 0x20), (0x700, 0x24), (0x900, 0x3E)];
/// Those that are in the list for each strength.
pub(in crate::fight) const FIXED_CRUSHER_STEPS: [u8; 3] = [32, 34, 36];
const CRUSHER_FALL: i16 = 0xC0;
const SLIDE: (i16, i16) = (0xE00, 0x80);
const SCISSOR_SPEEDS: ((i16, i16), (i16, i16)) = ((0x800, 0x200), (-0x10, 0x30));
/// By strength, when a person plays.
const PLAYED_SCISSORS: [i16; 3] = [0x600, 0x800, 0xA00];
/// See `bison.rs`.
const HEADS: [Table; 3] = [Table(0x3_6BC2), Table(0x3_6BD2), Table(0x3_6BE2)];
const HIGHEST_HEAD: u16 = 0x90;
const STOMP_POSES: [u8; 3] = [0, 5, 6];
const LOWEST_LEAP: u16 = 0x40;
const EDGES: (i16, i16) = (0x60, 0x120);
pub(in crate::fight) const TO_RIGHT: u16 = 0x5555;

/// Actions of Vega.
const PUNCH: u16 = 0x44;
const LOW_PUNCH: u16 = 0x46;
const LOW_KICK: u16 = 0x48;
const JUMP: u16 = 0x4A;
pub(in crate::fight) const THROW: u16 = 0x50;
pub(in crate::fight) const ROLL: u16 = 0x52;
pub(in crate::fight) const DIVE: u16 = 0x54;
pub(in crate::fight) const FLIP: u16 = 0x42;
/// Kinds of his special moves. The others go to the wall.
const ROLL_KIND: u8 = 0;
const CLAW_KIND: u8 = 2;
const FLIP_KIND: u8 = 6;
const VEGA_AREA: Area = [-24, 53, 24, 16];
pub(in crate::fight) const AIR_AREAS: [Area; 2] = [[-30, 91, 32, 16], [0, 49, 53, 48]];
pub(in crate::fight) const THROW_HEIGHT: u16 = 0x30;
const THROW_DAMAGE: u8 = 0x0E;
const REVISED_THROW_DAMAGE: u8 = 0x0B;
const SLAM_PLACE: (i16, i16) = (-0x40, 0);
const SLAM_SHOUT: u16 = 0x46;
const SHOUT: u16 = 0x75;
const ROLL_SOUND: u16 = 0x27;
/// Places from the opponent where he goes from the wall: which ones he chooses among for each
/// dive.
const WALL_CHOICES: [Table; 2] = [Table::champion(0x4_B766), Table::champion(0x4_B776)];
const WALL_PLACES: Table = Table::champion(0x4_B786);
const WALL_PATHS: [(u16, u8, u32); 3] = [(0x80, 0x80, 1), (0x40, 0x40, 2), (0, 0x20, 3)];
const CLAW_POSES: [u8; 3] = [3, 7, 8];
/// How far the claw reaches in the dive, and the size of a pose, to go to the next one.
const CLAW_REACH: (u16, u16) = (0x40, 0x80);
const POSE_SIZE: u32 = 0x18;
/// How long the dive with the claw should take.
pub(in crate::fight) const CLAW_STEPS: i32 = 0x28;
/// Nobody can hit him.
pub(in crate::fight) const UNHITTABLE: u8 = 2;

impl Fighter {
    fn start_move_as_boss(&mut self, kind: Attack) {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.state = State::Attack { kind, started: true };
        (self.boss.phase, self.boss.step, self.boss.special) = (0, 0, false);
        self.variant = self.strength;
    }

    fn swing_loudly(&self, world: &mut World) {
        self.say(world, orders::SWING + u16::from(self.strength));
    }

    /// In the air (`0x49C88`).
    pub(super) fn new_bison_in_air(&mut self, world: &mut World) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        self.swing_loudly(world);
        let variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
        const JUMP_PUNCH: u16 = 0x4C;
        const JUMP_KICK: u16 = 0x4E;
        let action = if self.kick { JUMP_KICK } else { JUMP_PUNCH };
        self.show_entry(world.program, action, variant).map(drop)
    }

    pub(super) fn new_bison_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        let stomps = asked.is_special && asked.kind == 2;
        if !stomps && self.hitstop > 0 {
            self.hitstop -= 1;
            // His jump with both legs goes on right then.
            if !asked.is_special || asked.kind != 4 || self.hitstop > 0 {
                self.feel_hit();
                return Ok(());
            }
        }
        if let Attack::Throw(phase) = kind {
            return self.advance_bison_throw(world, opponent, phase);
        } else if !started {
            return self.start_new_bison(world, opponent, kind);
        } else if asked.is_special {
            return match asked.kind {
                0 => self.advance_new_crusher(world, opponent),
                2 => self.advance_new_stomp(world, opponent),
                _ => self.advance_scissors(world, opponent),
            };
        } else if self.boss.special {
            return self.advance_new_slide(world, opponent);
        }
        let crouching = kind == Attack::Crouching;
        let can_repeat = !self.kick && self.variant == 0;
        if self.animation_ended() {
            return if can_repeat {
                self.end_special(world, opponent)
            } else {
                self.end_as_posed(world, opponent)
            };
        } else if can_repeat && self.pose_mark() != 0 && self.repeats(world, opponent)? {
            if self.leave_repeated(world, opponent)? {
                return Ok(());
            }
            self.swing_loudly(world);
            let action = if crouching { BISON_LOW_PUNCH } else { BISON_PUNCH };
            return self.show_entry(world.program, action, self.variant).map(drop);
        }
        self.advance_pose(world.program)
    }

    fn start_new_bison(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        self.start_move_as_boss(kind);
        let strength = usize::from(self.strength);
        let (action, variant) = match (asked.is_special, asked.kind, kind) {
            (true, 0, _) => {
                self.say(world, CRUSHER_SHOUT);
                (CRUSHERS[strength], 0)
            }
            (true, 2, _) => {
                self.aim_new_stomp(world, opponent)?;
                (STOMP, STOMP_POSES[strength])
            }
            (true, ..) => (SCISSORS, self.strength),
            (_, _, Attack::Crouching) => {
                self.boss.special = self.kick && strength == 2;
                self.swing_loudly(world);
                (if self.kick { BISON_LOW_KICK } else { BISON_LOW_PUNCH }, self.strength)
            }
            _ if self.kick => {
                self.swing_loudly(world);
                (BISON_KICK, self.strength)
            }
            _ => {
                if strength > 0
                    && asked.near
                    && self.grab(opponent, program, BISON_AREAS[strength - 1], false)?
                {
                    self.state =
                        State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
                    self.faces_right = !asked.to_right;
                    (BISON_PUNCH, BISON_THROW)
                } else {
                    self.swing_loudly(world);
                    (BISON_PUNCH, self.strength)
                }
            }
        };
        self.show_entry(program, action, variant).map(drop)
    }

    /// The sliding kick (`0x49EEA`).
    pub(in crate::fight) fn advance_new_slide(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.boss.phase {
            0 => {
                if self.pose_mark() != 0 {
                    self.boss.phase = 2;
                    self.velocity.0 = self.towards(SLIDE.0);
                    self.deceleration.0 = self.towards(SLIDE.1);
                }
            }
            2 => {
                // Until it would go back (`0x3200`).
                let slower = self.velocity.0.wrapping_sub(self.deceleration.0);
                self.velocity.0 = if (slower < 0) == (self.velocity.0 < 0) { slower } else { 0 };
                self.x += i32::from(self.velocity.0) << 8;
                if self.velocity.0 == 0 {
                    self.boss.phase = 4;
                    return self.show_at(world.program, self.pose.address + POSE_SIZE);
                }
                return Ok(());
            }
            _ if self.animation_ended() => return self.end_crouching(world, opponent),
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// The psycho crusher (`0x49FD4`).
    pub(in crate::fight) fn advance_new_crusher(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let (speed, mut steps) = CRUSHER_SPEEDS[usize::from(self.strength)];
        if program.fixes() {
            steps = FIXED_CRUSHER_STEPS[usize::from(self.strength)];
        }
        let action = CRUSHERS[usize::from(self.strength)];
        match self.boss.phase {
            0 if !self.animation_ended() => return self.advance_pose(program),
            0 => {
                self.boss.phase = 2;
                self.velocity = (self.towards(speed), 0x400);
                self.deceleration = (0, CRUSHER_FALL);
                self.airborne = true;
                self.boss.timer = steps;
                return self.show_entry(program, action, 1).map(drop);
            }
            2 => {
                if self.velocity.1 < 0 {
                    self.boss.phase = 4;
                    (self.velocity.1, self.deceleration.1) = (0, 0);
                    self.show_entry(program, action, 2)?;
                    if !self.cpu.plays {
                        return Ok(());
                    }
                }
            }
            4 => {
                self.boss.timer -= 1;
                let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                if self.boss.timer == 0 || self.edge() == Some(edge) {
                    self.boss.phase = 6;
                    self.deceleration.1 = CRUSHER_FALL;
                    self.show_entry(program, action, 1)?;
                } else {
                    self.advance_pose(program)?;
                }
            }
            6 => {
                if self.touches_ground() {
                    self.boss.phase = 8;
                    return self.advance_pose(program);
                }
            }
            _ if self.animation_ended() => return self.end_special(world, opponent),
            _ => return self.advance_pose(program),
        }
        self.move_in_air();
        Ok(())
    }

    /// The kick with both legs, in the air (`0x4A43E`).
    pub(in crate::fight) fn advance_scissors(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                    let ((mut ahead, up), (brake, gravity)) = SCISSOR_SPEEDS;
                    if !self.cpu.plays {
                        ahead = PLAYED_SCISSORS[usize::from(self.strength)];
                    }
                    self.velocity = (self.towards(ahead), up);
                    self.deceleration = (self.towards(brake), gravity);
                    if !self.cpu.plays && self.faces_right {
                        // The original goes to the next part at once, only to this side.
                        self.advance_pose(world.program)?;
                        self.move_in_air();
                        return Ok(());
                    }
                }
                self.airborne = true;
                self.advance_pose(world.program)?;
                self.say(world, orders::SWING + 2);
            }
            2 => {
                if self.velocity.1 < 0 && self.touches_ground() {
                    self.boss.phase = 4;
                    self.airborne = false;
                    self.timer = 1;
                    return self.advance_pose(world.program);
                }
                if self.pose_mark() == 0 {
                    self.advance_pose(world.program)?;
                }
                self.move_in_air();
            }
            _ if self.animation_ended() => return self.end_crouching(world, opponent),
            _ => return self.advance_pose(world.program),
        }
        Ok(())
    }

    /// Jumps on the head of the opponent (`0x4A110`).
    pub(in crate::fight) fn aim_new_stomp(
        &mut self,
        world: &World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let heads = if opponent.airborne {
            HEADS[2]
        } else if opponent.pose.crouched {
            HEADS[1]
        } else {
            HEADS[0]
        };
        let index = u32::from(opponent.character.index);
        let head = word(program, program.at(heads) + 2 * index)? as i16;
        let up = (opponent.pixel_y() + head - self.pixel_y()) as u16;
        self.velocity =
            ((opponent.pixel_x() - self.pixel_x()) << 3, (up.min(HIGHEST_HEAD) << 3) as i16);
        (self.boss.pull, self.boss.falls) = (0x400, false);
        (self.boss.stomp, self.boss.leap) = (Stomp::Missed, Leap::Away);
        Ok(())
    }

    pub(in crate::fight) fn advance_new_stomp(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                    self.airborne = true;
                }
            }
            phase @ (2 | 4) => {
                self.fly_to_stomp();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                } else if phase == 2 {
                    let edge = if self.faces_right { Wall::Right } else { Wall::Left };
                    if self.edge() == Some(edge) {
                        self.velocity.0 = 0;
                    }
                    if self.pose_mark() != 0 {
                        self.boss.phase = 4;
                        return Ok(());
                    }
                } else {
                    self.stop_at_wall();
                    if self.boss.stomp == Stomp::Missed {
                        return Ok(());
                    }
                    self.boss.phase = 6;
                    self.boss.stomped_right = opponent.faces_right;
                    (self.timer, self.hitstop) = (1, 0);
                }
            }
            6 => {
                if self.animation_ended() {
                    (self.boss.phase, self.boss.step) = (8, 0);
                    return self.leave_new_stomp(world, opponent);
                }
            }
            _ => return self.advance_new_leap(world, opponent),
        }
        self.advance_pose(world.program)
    }

    /// Decides what to do after touching somebody (`0x4A256`).
    fn leave_new_stomp(&mut self, world: &mut World, opponent: &Fighter) -> Result<(), DataError> {
        // The edge of the screen that he is near.
        let place = world.camera.place(self.pixel_x());
        let edge = if place < EDGES.0 {
            Some(false)
        } else if place > EDGES.1 {
            Some(true)
        } else {
            None
        };
        let high = self.pixel_y() as u16;
        if self.boss.stomp == Stomp::Other || high < LOWEST_LEAP || opponent.stunned {
            self.boss.leap = Leap::Away;
            self.faces_right = if self.cpu.plays {
                edge.map_or(self.faces_right, |edge| !edge)
            } else {
                self.aim_leap(world, edge, Leap::Away)
            };
            // A person goes to the other side.
            let ahead = if self.cpu.plays { 0x380 } else { -0x380 };
            self.velocity = (self.towards(ahead), 0x500);
            self.deceleration = (5, 0x48);
            return self.show_entry(world.program, STOMP, 12).map(drop);
        }
        self.faces_right = match edge {
            _ if !self.cpu.plays => self.aim_leap(world, edge, Leap::Back),
            Some(edge) => edge,
            None => TO_RIGHT >> (world.rng.next() % 16) & 1 != 0,
        };
        self.boss.leap = Leap::Back;
        let (speed, brake) =
            if self.boss.stomped_right == self.faces_right { (0x900, 0x50) } else { (0x680, 0x4E) };
        self.velocity = (-self.towards(speed), 0x800);
        self.deceleration = (-self.towards(brake), 0x80);
        let first = if self.cpu.plays { 9 } else { 3 };
        self.show_entry(world.program, STOMP, first + self.strength).map(drop)
    }

    /// `0x4A37A`
    fn advance_new_leap(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let away = self.boss.leap == Leap::Away;
        if !away && self.hitstop > 0 {
            self.hitstop -= 1;
            return Ok(());
        } else if !away && self.boss.step == 0 {
            // For a person it is the other way round.
            if (self.pose_mark() != 0) == self.cpu.plays {
                self.boss.step = 2;
            }
            return self.advance_pose(world.program);
        } else if !away && !self.cpu.plays {
            return self.control_leap(world, opponent);
        }
        self.move_in_air();
        self.stop_at_wall();
        if (!away || self.velocity.1 < 0) && self.touches_ground() {
            return self.land_from_attack(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// `0x4B2CE`
    pub(super) fn new_vega_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let asked = self.cpu.plan.attack;
        (self.kick, self.strength) = (asked.kind != 0, asked.strength / 2);
        let high = (self.pixel_y() - Self::GROUND) as u16 >= THROW_HEIGHT;
        if !self.kick
            && asked.near
            && self.strength > 0
            && high
            && self.grab(opponent, world.program, AIR_AREAS[0], true)?
        {
            (self.boss.phase, self.boss.step) = (0, 0);
            self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Fall), started: true };
            self.faces_right = asked.to_right;
            self.opponent_at_right = asked.to_right;
            return self.show_entry(world.program, THROW, 0).map(drop);
        }
        self.variant = self.strength + if self.velocity.0 != 0 { 3 } else { 0 };
        self.swing_with(world, JUMP, self.variant, self.strength.into())
    }

    pub(super) fn new_vega_cpu(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        if self.hitstop > 0 {
            self.hitstop -= 1;
            self.feel_hit();
            return Ok(());
        }
        let asked = self.cpu.plan.attack;
        if kind == Attack::Throw(ThrowPhase::Fall) {
            return self.new_throw_vega(world, opponent);
        } else if matches!(kind, Attack::Throw(_)) {
            return self.new_slam_vega(world, opponent);
        } else if !started {
            self.start_move_as_boss(kind);
            if asked.is_special {
                return self.start_new_vega_special(world, opponent);
            }
            return self.start_normal_new_vega(world, opponent, kind);
        } else if asked.is_special {
            return match asked.kind {
                ROLL_KIND => self.new_roll_vega(world, opponent),
                FLIP_KIND => self.flip_attack(world, opponent),
                _ => self.wall_dive(world, opponent),
            };
        } else if self.boss.special && self.pose_mark() != 0 && self.velocity.0 != 0 {
            self.move_in_air();
            return Ok(());
        }
        // The slide ends with any mark of its pose.
        let ends = if self.boss.special { self.has_stopped() } else { self.animation_ended() };
        if ends { self.end_cpu_attack(world, opponent) } else { self.advance_pose(world.program) }
    }

    fn start_normal_new_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        let program = world.program;
        let asked = self.cpu.plan.attack;
        let crouching = kind == Attack::Crouching;
        let action = if !crouching {
            let holds = self.strength > 0
                && !self.kick
                && asked.near
                && self.grab(opponent, program, VEGA_AREA, false)?;
            if holds {
                self.state = State::Attack { kind: Attack::Throw(ThrowPhase::Hold), started: true };
                self.faces_right = asked.to_right;
                self.opponent_at_right = !asked.to_right;
                self.variant += 2;
                self.say(world, SLAM_SHOUT);
                return self.show_entry(program, PUNCH, self.variant).map(drop);
            }
            PUNCH
        } else if self.kick {
            if self.strength == 2 {
                self.boss.special = true;
                self.velocity = (self.towards(0xA00), 0);
                self.deceleration = (self.towards(0x80), 0);
            }
            LOW_KICK
        } else {
            LOW_PUNCH
        };
        if crouching {
            return self.swing_with(world, action, self.variant, self.strength.into());
        }
        self.swing_loudly(world);
        self.show_entry(program, action, self.variant).map(drop)
    }

    /// `0x4B3B4`
    pub(in crate::fight) fn new_slam_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.boss.phase == 0 {
            if self.pose_mark() != 0 {
                self.boss.phase = 2;
                if world.program.is_super() {
                    return self.drop_from_claw(world, opponent, REVISED_THROW_DAMAGE);
                }
                return self.drop_from_claw(world, opponent, THROW_DAMAGE);
            }
        } else if self.has_stopped() {
            self.opponent_at_right = self.faces_right;
            return self.end_special(world, opponent);
        }
        self.advance_pose(world.program)
    }

    pub(in crate::fight) fn drop_from_claw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        damage: u8,
    ) -> Result<(), DataError> {
        self.slam(world, opponent, damage, Toss::Slam, (HIT_STRONG, SLAM_PLACE))?;
        (self.hitstop, opponent.hitstop) = (0, 0);
        Ok(())
    }

    /// In the air (`0x4B4A4`).
    pub(in crate::fight) fn new_throw_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                }
            }
            2 => {
                if self.pose_mark() == 0 {
                    self.move_in_air();
                    if !self.touches_ground() {
                        return self.advance_pose(program);
                    }
                    self.cpu.plan.jumps = false;
                    self.show_entry(program, THROW, 1)?;
                }
                self.boss.phase = 4;
                return self.release(world, opponent, self.faces_right, THROW_DAMAGE, Toss::Normal);
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    self.cpu.plan.jumps = false;
                    return self.land_from_attack(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// His special moves go on in the same step that they start.
    fn start_new_vega_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.cpu.plan.attack.kind {
            ROLL_KIND => {
                self.velocity = (self.towards(0x500), 0x800);
                self.deceleration = (0, 0x100);
                self.show_entry(program, ROLL, self.strength)?;
                self.new_roll_vega(world, opponent)
            }
            FLIP_KIND => {
                self.velocity = (-self.towards(0x300), 0xA00);
                self.deceleration = (0, 0xA0);
                self.show_entry(program, FLIP, 0)?;
                self.flip_attack(world, opponent)
            }
            _ => {
                self.attacking = false;
                self.show_entry(program, DIVE, 0)?;
                self.wall_dive(world, opponent)
            }
        }
    }

    /// Rolls with the claw, and hits once more (`0x4B580`).
    pub(in crate::fight) fn new_roll_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        match self.boss.phase {
            0 => {
                if self.pose_mark() == 0 {
                    self.boss.phase = 2;
                    self.airborne = true;
                    self.say(world, ROLL_SOUND);
                }
            }
            2 => {
                if self.pose_mark() != 0 {
                    self.boss.phase = 4;
                    self.set_pixel_y(Self::GROUND);
                    self.airborne = false;
                }
                self.move_in_air();
                if self.touches_ground() {
                    self.set_pixel_y(Self::GROUND);
                }
            }
            _ if self.has_stopped() => return self.end_special(world, opponent),
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// Flips backwards (`0x4BBBC`).
    pub(in crate::fight) fn flip_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.phase == 0 {
            self.advance_pose(program)?;
            if self.pose_mark() != 0 {
                return Ok(());
            }
            self.boss.phase = 2;
            self.say(world, ROLL_SOUND);
        }
        match self.boss.phase {
            2 => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.boss.phase = 4;
                }
                self.move_in_air();
            }
            4 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.boss.phase = 6;
                    self.set_pixel_y(Self::GROUND);
                    self.velocity.1 = 0;
                    self.say(world, orders::LAND);
                }
            }
            6 => {
                self.advance_pose(program)?;
                if self.pose_mark() == 2 {
                    (self.boss.phase, self.boss.timer) = (8, 10);
                    self.velocity.1 = 0x500;
                    self.pose.flags &= 0xFF00;
                }
            }
            8 => {
                self.boss.timer = self.boss.timer.wrapping_sub(1);
                if self.boss.timer == 0 {
                    self.say(world, ROLL_SOUND);
                }
                self.move_in_air();
                if self.touches_ground() {
                    (self.boss.phase, self.timer) = (10, 1);
                    self.advance_pose(program)?;
                    self.say(world, orders::LAND);
                } else if self.pose_mark() == 0 {
                    self.advance_pose(program)?;
                }
            }
            // In *Champion Edition* it does not forget that it wanted to attack.
            _ if self.animation_ended() => {
                if program.is_super() {
                    self.forget_attack();
                }
                return if self.cpu.plays {
                    self.stand_again(world, opponent)
                } else {
                    self.start_standing(world, opponent)
                };
            }
            _ => self.advance_pose(program)?,
        }
        Ok(())
    }

    /// Goes to the wall, and from there to the opponent (`0x4B61E`).
    fn wall_dive(&mut self, world: &mut World, opponent: &mut Fighter) -> Result<(), DataError> {
        match self.boss.phase {
            0 => self.go_to_wall(world),
            2 => self.leave_wall_as_new(world, opponent),
            _ if self.cpu.plan.attack.kind == CLAW_KIND => self.new_claw_dive(world, opponent),
            _ => self.new_dive_vega(world, opponent),
        }
    }

    /// `0x4B630`
    pub(in crate::fight) fn go_to_wall(&mut self, world: &mut World) -> Result<(), DataError> {
        match self.boss.step {
            0 => {
                if self.pose_mark() != 0 {
                    self.boss.step = 2;
                    self.airborne = true;
                    self.velocity = (self.towards(0x380), 0x800);
                    self.deceleration = (self.towards(5), 0x58);
                }
            }
            2 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 4;
                }
                self.move_in_air();
            }
            4 => {
                if self.has_stopped() {
                    self.boss.step = 6;
                    self.boss.on_wall = true;
                }
            }
            _ if self.has_stopped() => {
                (self.boss.phase, self.boss.step) = (2, 0);
                return self.show_entry(world.program, DIVE, 1).map(drop);
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// `0x4B6DC`
    fn leave_wall_as_new(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let throws = self.cpu.plan.attack.kind != CLAW_KIND;
        match self.boss.step {
            0 => {
                self.boss.step = 2;
                let choices = program.at(WALL_CHOICES[usize::from(throws)]);
                let place =
                    super::super::byte(program, choices + u32::from(world.rng.next() % 16))?;
                let place = program.at(WALL_PLACES) + u32::from(place);
                let dx = opponent.pixel_x() + word(program, place)? as i16 - self.pixel_x();
                let dy = Self::GROUND + word(program, place + 2)? as i16 - self.pixel_y();
                let far = dx.unsigned_abs();
                let path = WALL_PATHS.iter().find(|path| far >= path.0);
                let &(_, steps, shift) = path.unwrap_or(&WALL_PATHS[2]);
                self.boss.timer = steps;
                self.velocity = (dx << shift, dy << shift);
                return Ok(());
            }
            2 | 4 if world.outcome.is_some() => {
                self.boss.step = 6;
                (self.velocity, self.deceleration) = ((0, 0), (0, 0xB0));
                return self.show_entry(program, DIVE, 6).map(drop);
            }
            2 => {
                self.boss.timer -= 1;
                if self.boss.timer == 0 {
                    self.boss.step = 4;
                    return self.show_entry(program, DIVE, 2).map(drop);
                }
                self.keep_moving();
            }
            4 => {
                if self.has_stopped() {
                    (self.boss.phase, self.boss.step) = (4, 0);
                    self.attacking = true;
                    self.boss.on_wall = false;
                }
                self.cpu.unhittable = UNHITTABLE;
            }
            _ => {
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                }
                return Ok(());
            }
        }
        self.advance_pose(program)
    }

    /// Nobody can hit him until he goes down.
    fn is_safe_going_up(&mut self) {
        self.cpu.unhittable = if self.velocity.1 < 0 { 0 } else { UNHITTABLE };
    }

    /// `0x4B860`
    pub(in crate::fight) fn new_claw_dive(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.boss.step {
            0 => {
                self.boss.step = 2;
                self.attacking = true;
                let speed = |to: i16, from: i16| ((i32::from(to - from) << 8) / CLAW_STEPS) as i16;
                self.velocity = (
                    speed(opponent.pixel_x(), self.pixel_x()),
                    speed(opponent.pixel_y(), self.pixel_y()).wrapping_add(0x8C0),
                );
                self.deceleration = (0, 0x70);
                // The original looks at the opponent, and then at the other side.
                self.faces_right = self.velocity.0 < 0;
                self.say(world, SHOUT);
                self.cpu.unhittable = UNHITTABLE;
                let pose = CLAW_POSES[usize::from(self.strength)];
                return self.show_entry(program, DIVE, pose).map(drop);
            }
            2 => {
                self.cpu.unhittable = UNHITTABLE;
                if self.has_stopped() && self.velocity.1 < 0 {
                    self.cpu.unhittable = 0;
                    let dx = (self.pixel_x() - opponent.pixel_x()).unsigned_abs();
                    let dy = (self.pixel_y() - opponent.pixel_y()).unsigned_abs();
                    if dx < CLAW_REACH.0 && dy < CLAW_REACH.1 {
                        self.boss.step = 4;
                        return self.show_at(program, self.pose.address + POSE_SIZE);
                    }
                }
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_from_claw(world, opponent);
                }
            }
            4 => {
                self.is_safe_going_up();
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.land_from_claw(world, opponent);
                } else if self.pose_mark() == 0 {
                    self.move_in_air();
                }
            }
            6 => {
                self.boss.timer -= 1;
                if self.boss.timer > 0 {
                    return Ok(());
                }
                self.boss.step = 8;
                return self.show(program, Action::Jump, 1);
            }
            8 => {
                if self.pose_mark() == 0 {
                    self.boss.step = 10;
                }
            }
            _ => {
                self.move_in_air();
                if self.velocity.1 < 0 && self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                }
            }
        }
        self.advance_pose(program)
    }

    /// He jumps back at once (`0x4B996`).
    pub(in crate::fight) fn land_from_claw(
        &mut self,
        world: &World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        (self.boss.step, self.boss.timer) = (6, 1);
        self.faces_right = opponent.pixel_x() >= self.pixel_x();
        self.velocity = (-self.towards(0x300), 0x800);
        self.deceleration = (0, 0x200);
        self.show(world.program, Action::Land, 0)
    }

    /// Near the ground he goes up a bit before.
    fn fall_with_held(&mut self, program: &Program) -> Result<(), DataError> {
        if self.pixel_y() < 0x40 {
            self.set_pixel_y(Self::GROUND);
            self.boss.step = 4;
            (self.velocity, self.deceleration) = ((-0x10, 0x600), (0, 0x80));
            self.boss.timer = 8;
        }
        self.show_entry(program, DIVE, 5).map(drop)
    }

    /// Holds the opponent and falls on his back with them (`0x4BA1E`).
    pub(in crate::fight) fn new_dive_vega(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        if self.boss.step == 0 && !self.cpu.plays {
            self.boss.step = 8;
            self.aim_dive_throw(world);
            return self.fall_with_held(program);
        } else if self.boss.step == 0 {
            self.boss.step = 2;
            let attack = &mut self.cpu.plan.attack;
            (attack.near, attack.strength) = (true, 2);
            self.strength = 1;
            self.attacking = true;
            self.velocity = (
                (opponent.pixel_x() - self.pixel_x()) << 3,
                ((opponent.pixel_y() - self.pixel_y()) << 3).wrapping_add(0x1400),
            );
            self.deceleration = (0, 0x140);
            self.faces_right = self.velocity.0 >= 0;
            self.say(world, SHOUT);
            self.show_entry(program, DIVE, 4)?;
        }
        if self.boss.step == 4 {
            self.boss.timer -= 1;
            if self.boss.timer > 0 {
                return Ok(());
            }
            self.boss.step = 6;
        }
        match self.boss.step {
            2 => {
                self.is_safe_going_up();
                self.move_in_air();
                if self.touches_ground() {
                    return self.land_from_attack(world, opponent);
                } else if self.pose_mark() == 0
                    && self.grab(opponent, program, AIR_AREAS[1], true)?
                {
                    self.boss.step = 8;
                    self.faces_right = !self.cpu.plan.attack.to_right;
                    self.opponent_at_right = self.faces_right;
                    return self.fall_with_held(program);
                }
            }
            6 => {
                self.move_in_air();
                if self.velocity.1 < 0 {
                    self.boss.step = 8;
                }
            }
            8 => {
                (self.velocity, self.deceleration.0) = ((0, 0), 0);
                if !self.cpu.plays {
                    self.deceleration.1 = 0x80;
                }
                if self.pose_mark() != 0 {
                    self.boss.step = 10;
                    return Ok(());
                }
            }
            10 => {
                if self.touches_ground() {
                    self.boss.step = 12;
                    self.set_pixel_y(Self::GROUND);
                    return self.drop_from_claw(world, opponent, THROW_DAMAGE | SCORES_MORE);
                }
                self.move_in_air();
                return Ok(());
            }
            _ if self.has_stopped() => {
                self.opponent_at_right = self.faces_right;
                return self.end_special(world, opponent);
            }
            _ => {}
        }
        self.advance_pose(program)
    }
}

/// Actions of M. Bison.
const BISON_PUNCH: u16 = 0x44;
const BISON_KICK: u16 = 0x46;
const BISON_LOW_PUNCH: u16 = 0x48;
const BISON_LOW_KICK: u16 = 0x4A;
