//! The special moves that Honda, Blanka and Chun-Li did not have before *Super Street Fighter II*.

use crate::{
    DataError,
    fight::{
        Fighter, Special, SpecialPhase, State, World,
        chun_li::{self, ChargedMove, SUPER_SPIN_SHOUT},
        guile::{Charge, ChargePhase},
        input,
        motion::Readiness,
        projectile::Shot,
        reworked::{CHARGE_AWAY, HEADBUTT_SOUND, ROLL_SOUND, ROLL_STEPS, RUSH_SPEEDS},
    },
    rom::Table,
    sound::orders,
};

/// Speed and what it loses, as the original writes them: ahead, its loss, up, and its loss.
pub(super) type Leap = [i16; 4];

/// A move that needs down for a while, or away, and then the opposite direction. From there on the
/// button has some steps to come, fewer for the strong ones.
pub(super) struct WindowedMove {
    pub slot: usize,
    /// Steps that the direction has to be held.
    pub steps: u8,
    pub buttons: u16,
    pub waits: Table,
    pub kind: Special,
    /// It does not start to charge until the direction is held.
    pub waits_for_it: bool,
    /// It charges again at once when it is too late, instead of in the next step.
    pub restarts: bool,
}

const SMASH: WindowedMove = WindowedMove {
    slot: 1,
    steps: chun_li::CHARGE,
    buttons: input::KICKS,
    waits: Table::encrypted(0x7_2AFE),
    kind: Special::SumoSmash,
    waits_for_it: false,
    restarts: true,
};
const VERTICAL_ROLL: WindowedMove = WindowedMove {
    slot: 1,
    steps: chun_li::CHARGE,
    buttons: input::KICKS,
    waits: Table::encrypted(0x7_38AE),
    kind: Special::VerticalRoll,
    waits_for_it: false,
    restarts: false,
};
const BACK_ROLL: ChargedMove = ChargedMove {
    slot: 2,
    steps: chun_li::CHARGE,
    buttons: input::KICKS,
    waits: Table::encrypted(0x7_3A0C),
    kind: Special::BackRoll,
};
const KIKOKEN: WindowedMove = WindowedMove {
    slot: 1,
    steps: chun_li::CHARGE,
    buttons: input::PUNCHES,
    waits: Table::encrypted(0x7_5C82),
    kind: Special::Kikoken,
    waits_for_it: true,
    restarts: false,
};
/// Steps for the button, and how many have to be left for each strength.
const WINDOW: u8 = 12;
const WINDOW_LEFT: [u8; 3] = [0, 2, 4];

/// Actions, by the number of the original.
const SMASH_ACTION: u16 = 0x52;
const ROLL: u16 = 0x50;
const VERTICAL: u16 = 0x56;
const BACK: u16 = 0x58;
const KIKOKEN_ACTION: u16 = 0x5E;
const AIR_SPIN: u16 = 0x60;

const SMASH_LEAPS: [Leap; 3] =
    [[0xA00, 0xA0, 0x400, -0x10], [0xC00, 0xC0, 0x500, -0x10], [0x1280, 0x110, 0x5C0, -0x10]];
const SMASH_FALL: Leap = [0, 0, -0x400, 0x4C];

const VERTICAL_LEAPS: [Leap; 3] =
    [[0x900, 0x70, 0x880, 0x60], [0xA00, 0x70, 0x980, 0x60], [0x1600, 0x1E0, 0xE00, 0x60]];
/// Coming back down.
const VERTICAL_FALL: Leap = [-0x380, -0x18, 0, 0x70];
const BACK_LEAP: Leap = [-0x500, -0x30, 0x300, 0x70];
const BACK_LEAPS: [Leap; 3] =
    [[0x580, 0x1C, 0x600, 0x68], [0x800, 0x2C, 0x900, 0x90], [0x900, 0x30, 0xA00, 0x94]];
/// After hitting.
const REBOUND: Leap = [-0x200, 0, 0xA00, 0x80];
const BACK_REBOUND: Leap = [-0x200, -4, 0x480, 0x50];
/// How the rolls land, and the steps that takes. The first one is for the usual roll, and one more
/// if it hit.
const ROLL_LANDING: u8 = 6;
const LANDING_STEPS: [u8; 24] =
    [1, 1, 2, 2, 3, 3, 0, 0, 3, 3, 4, 4, 5, 5, 0, 0, 1, 1, 2, 2, 3, 3, 0, 0];
const VERTICAL_LANDINGS: u8 = 8;
const BACK_LANDINGS: u8 = 16;

/// Steps after throwing it, by the last button.
const KIKOKEN_STEPS: [u8; 3] = [44, 42, 40];
/// Height from which Chun-Li can turn in the air.
const AIR_SPIN_HEIGHT: i16 = 0x58;
/// What turning there adds to the speed upwards, unless it is already high.
const AIR_SPIN_LIFT: [i16; 2] = [0x200, 0x80];
const FAST_RISE: i16 = 0x600;
const AIR_SPIN_SPEED: i16 = 0x380;
const STRAIGHT_SPIN_SPEED: i16 = 0x180;
const AIR_SPIN_TURNS: [u8; 3] = [1, 1, 2];

impl Fighter {
    /// Follows the moves of Honda (`0x72A8E`).
    pub(in crate::fight) fn follow_revised_honda(
        &mut self,
        world: &mut World,
    ) -> Result<(), DataError> {
        self.follow_champion_charge(world, away(world), &CHARGE_AWAY)?;
        self.follow_window(world, vertical(world), &SMASH)?;
        self.follow_rapid(world)
    }

    /// Follows the moves of Blanka (`0x73836`).
    pub(in crate::fight) fn follow_revised_blanka(
        &mut self,
        world: &mut World,
    ) -> Result<(), DataError> {
        self.follow_champion_charge(world, away(world), &CHARGE_AWAY)?;
        self.follow_rapid(world)?;
        self.follow_window(world, vertical(world), &VERTICAL_ROLL)?;
        self.follow_champion_charge(world, away(world), &BACK_ROLL)
    }

    /// `0x75C14`
    pub(in crate::fight) fn follow_kikoken(&mut self, world: &mut World) -> Result<(), DataError> {
        self.follow_window(world, away(world), &KIKOKEN)
    }

    /// Follows a move with a window (`0x72A9E`, `0x7384A` and `0x75C14`).
    pub(super) fn follow_window(
        &mut self,
        world: &mut World,
        (holds, opposite): (bool, bool),
        a_move: &WindowedMove,
    ) -> Result<(), DataError> {
        let holding =
            Charge { phase: ChargePhase::Holding, hold: a_move.steps, ..Charge::default() };
        let too_late = if a_move.restarts { holding } else { Charge::default() };
        let waits_for_it = a_move.waits_for_it;
        let mut charge = self.charges[a_move.slot];
        let button = match world.buttons.pressed & a_move.buttons {
            0 => world.buttons.released & a_move.buttons,
            pressed => pressed,
        };
        match charge.phase {
            ChargePhase::Idle if waits_for_it && !holds => {}
            ChargePhase::Idle => charge = holding,
            ChargePhase::Holding if holds => {
                charge.hold -= 1;
                if charge.hold == 0 {
                    charge.phase = ChargePhase::Charged;
                }
            }
            ChargePhase::Holding => {
                charge = if waits_for_it { Charge::default() } else { holding };
            }
            ChargePhase::Charged if holds => {}
            ChargePhase::Charged => {
                let address = world.program.at(a_move.waits) + u32::from(world.rng.next() % 32);
                charge.wait = world.program.u8(address).ok_or(DataError { address })?;
                charge.phase = ChargePhase::Released;
            }
            ChargePhase::Released | ChargePhase::Button => {
                charge.wait -= 1;
                if charge.wait == 0 {
                    charge = too_late;
                } else if charge.phase == ChargePhase::Button || opposite {
                    let was_open = charge.phase == ChargePhase::Button;
                    if !was_open {
                        (charge.phase, charge.wait) = (ChargePhase::Button, WINDOW);
                    }
                    // By mistake, Vega can only dive releasing it, unless it comes with the stick.
                    let ignored = a_move.kind == Special::WallDive
                        && was_open
                        && !world.program.fixes()
                        && world.buttons.pressed & a_move.buttons != 0;
                    if button != 0 && !ignored {
                        let strength = input::strength(button);
                        let free =
                            !a_move.kind.shoots() || world.projectiles.of(self.player).is_none();
                        let late = charge.wait < WINDOW_LEFT[usize::from(strength)];
                        let ends = if late {
                            a_move.kind == Special::VerticalRoll
                        } else {
                            free && self.start_or_wait(world, a_move.kind, strength)?
                        };
                        if ends {
                            charge = Charge::default();
                        }
                    }
                }
            }
        }
        self.charges[a_move.slot] = charge;
        Ok(())
    }

    /// Whether Chun-Li can turn in the air (`0x75EA0`).
    pub(in crate::fight) fn can_spin_in_air(&self, world: &World) -> bool {
        self.pixel_y() >= AIR_SPIN_HEIGHT && self.is_free_in_air(world) == Readiness::Free
    }

    pub(super) fn take_leap(&mut self, [ahead, drag, up, gravity]: Leap) {
        self.velocity = (self.towards(ahead), up);
        self.deceleration = (self.towards(drag), gravity);
    }

    fn stop(&mut self) {
        (self.velocity, self.deceleration) = ((0, 0), (0, 0));
        self.airborne = false;
    }

    fn lands(&mut self) -> bool {
        self.velocity.1 < 0 && self.touches_ground()
    }

    /// Advances one of the moves of this file.
    pub(in crate::fight) fn advance_added_special(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
    ) -> Result<(), DataError> {
        self.state = State::Special { kind, phase: SpecialPhase::Prepare };
        if self.hitstop > 0 {
            self.hitstop -= 1;
            if kind == Special::Kikoken || kind == Special::SpinningKick {
                return Ok(());
            } else if self.hitstop > 0 {
                self.numbered.has_hit = true;
                return Ok(());
            }
        }
        match kind {
            Special::SumoSmash => self.advance_smash(world, opponent),
            Special::Rush => self.advance_revised_roll(world, opponent),
            Special::VerticalRoll => self.advance_vertical_roll(world, opponent),
            Special::BackRoll => self.advance_back_roll(world, opponent),
            Special::Kikoken => self.advance_kikoken(world, opponent),
            _ => self.advance_air_spin(world, opponent),
        }
    }

    /// `0x7338E`
    fn advance_smash(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        match self.numbered.phase {
            0 => {
                self.numbered.phase = 2;
                self.show_entry(program, SMASH_ACTION, self.numbered.strength)?;
                self.take_leap(SMASH_LEAPS[usize::from(self.numbered.strength)]);
                return Ok(());
            }
            2 if self.pose_mark() == 0 => {
                self.numbered.phase = 4;
                self.airborne = true;
                self.say(world, HEADBUTT_SOUND);
            }
            4 => {
                self.move_in_air();
                if self.pose_mark() == 0 {
                    self.advance_pose(program)?;
                }
                let speed = self.velocity.0;
                if if self.faces_right { speed >= 0 } else { speed < 0 } {
                    return Ok(());
                }
                self.numbered.phase = 6;
                self.take_leap(SMASH_FALL);
            }
            6 if self.pose_mark() < 0x80 => self.numbered.phase = 8,
            8 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.numbered.phase = 10;
                    self.airborne = false;
                    self.say(world, orders::LAND);
                } else if self.pose_mark() != 0 {
                    return Ok(());
                }
            }
            10 if self.animation_ended() => return self.end_revised(world, opponent),
            _ => {}
        }
        self.advance_pose(program)
    }

    fn roll_pose(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.pose.flags & 0x100 != 0 && self.timer == 1 {
            self.say(world, orders::SWING + 1);
        }
        self.advance_pose(world.program)
    }

    /// Lands from a roll (`0x74484`), until the player can move.
    fn land_from_roll(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if !self.revised.lands {
            self.revised.lands = true;
            self.say(world, orders::LAND);
            self.stop();
            self.numbered.has_hit = false;
            self.numbered.timer = LANDING_STEPS[usize::from(self.revised.landing)];
            self.show_entry(world.program, VERTICAL, ROLL_LANDING)?;
        }
        if self.pose.flags == 0 {
            return self.advance_pose(world.program);
        }
        self.numbered.timer -= 1;
        if self.numbered.timer > 0 {
            return Ok(());
        }
        self.revised.lands = false;
        self.end_revised(world, opponent)
    }

    /// Goes back after hitting. The rest of a pixel is lost.
    fn rebound_from_roll(&mut self, leap: Leap) {
        self.take_leap(leap);
        // The computer lands as if it had not hit, except after the first of them.
        self.revised.landing +=
            u8::from(!self.cpu.plays || self.revised.landing < VERTICAL_LANDINGS);
        (self.x, self.y) = (self.x & !0xFFFF, self.y & !0xFFFF);
    }

    /// The roll that Blanka already had (`0x74696`).
    fn advance_revised_roll(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.numbered.pause > 0 {
            self.numbered.pause -= 1;
            return Ok(());
        }
        let strength = self.numbered.strength;
        match self.numbered.phase {
            0 => {
                self.show_entry(world.program, ROLL, strength)?;
                self.revised.landing = 2 * strength;
                if strength == 2 {
                    self.say(world, ROLL_SOUND);
                }
                self.numbered.phase = 4;
                self.count_special();
                self.take_leap([RUSH_SPEEDS[usize::from(strength)], 0, 0, 0]);
                self.y &= !0xFFFF;
                self.airborne = true;
                self.numbered.timer = ROLL_STEPS[usize::from(strength)];
            }
            4 if !self.numbered.has_hit => {
                let stops = self.is_at_edge() || world.contact.touching || {
                    self.numbered.timer -= 1;
                    self.numbered.timer == 0
                };
                if stops {
                    self.numbered.phase = 8;
                    return self.land_from_roll(world, opponent);
                }
            }
            4 => {}
            6 => {
                self.move_in_air();
                if self.touches_ground() {
                    self.numbered.phase = 8;
                    return Ok(());
                }
                return self.roll_pose(world);
            }
            _ => return self.land_from_roll(world, opponent),
        }
        if self.numbered.has_hit {
            self.numbered.phase = 6;
            self.rebound_from_roll(REBOUND);
            return Ok(());
        }
        self.roll_pose(world)?;
        self.keep_moving();
        Ok(())
    }

    /// `0x742B4`
    fn advance_vertical_roll(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.numbered.strength;
        match self.numbered.phase {
            0 => {
                self.numbered.phase = 2;
                self.numbered.has_hit = false;
                self.revised.landing = VERTICAL_LANDINGS + 2 * strength;
                self.show_entry(program, VERTICAL, strength)?;
                self.take_leap(VERTICAL_LEAPS[usize::from(strength)]);
                self.airborne = true;
                if strength == 2 {
                    self.say(world, ROLL_SOUND);
                }
                Ok(())
            }
            2 if self.numbered.has_hit => {
                self.numbered.phase = 8;
                self.rebound_from_roll(REBOUND);
                Ok(())
            }
            2 => {
                self.move_in_air();
                let (speed, loss) = (self.velocity.0, self.deceleration.0);
                if if loss < 0 { speed < 0 } else { speed >= 0 } {
                    return self.roll_pose(world);
                }
                self.numbered.phase = 4;
                self.take_leap(VERTICAL_FALL);
                let variant = if self.cpu.plays { strength } else { strength / 2 };
                self.show_entry(program, VERTICAL, 3 + variant).map(drop)
            }
            4 => {
                if self.pose_mark() == 0 {
                    self.move_in_air();
                    if self.towards(self.velocity.0) >= 0 {
                        (self.velocity.0, self.deceleration.0) = (0, 0);
                    }
                    if self.lands() {
                        self.numbered.phase = 6;
                        return Ok(());
                    }
                }
                self.advance_pose(program)
            }
            8 => {
                self.move_in_air();
                if !self.touches_ground() {
                    return self.roll_pose(world);
                }
                self.numbered.phase = 6;
                self.land_from_roll(world, opponent)
            }
            _ => self.land_from_roll(world, opponent),
        }
    }

    /// `0x744F8`
    fn advance_back_roll(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.numbered.strength;
        match self.numbered.phase {
            0 => {
                self.numbered.phase = 2;
                self.numbered.has_hit = false;
                self.revised.landing = BACK_LANDINGS + 2 * strength;
                self.take_leap(BACK_LEAP);
                self.show_entry(program, BACK, strength).map(drop)
            }
            phase @ (2 | 6) => {
                self.advance_pose(program)?;
                if self.pose_mark() != 0 {
                    self.numbered.phase += 2;
                    if phase == 6 {
                        self.take_leap(BACK_LEAPS[usize::from(strength)]);
                    }
                    self.airborne = true;
                    self.pose.flags &= 0xFF00;
                }
                Ok(())
            }
            4 => {
                if self.pose_mark() == 0 {
                    self.advance_pose(program)?;
                }
                self.move_in_air();
                if self.lands() {
                    self.numbered.phase = 6;
                    self.airborne = false;
                    self.timer = 1;
                    return self.advance_pose(program);
                }
                Ok(())
            }
            8 => {
                if core::mem::take(&mut self.numbered.has_hit) && self.pose.flags & 0x1000 != 0 {
                    self.rebound_from_roll(BACK_REBOUND);
                    return Ok(());
                }
                self.move_in_air();
                if self.lands() {
                    self.numbered.phase = 10;
                    return self.land_from_roll(world, opponent);
                }
                self.roll_pose(world)
            }
            _ => self.land_from_roll(world, opponent),
        }
    }

    /// `0x76808`
    fn advance_kikoken(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        // The original looks at the last attack with a button.
        let last = self.strength;
        match self.chun_li.phase {
            0 => {
                self.chun_li.phase = 2;
                // The computer always shows the weakest one.
                let variant = if self.cpu.plays { 0 } else { last };
                return self.show_entry(program, KIKOKEN_ACTION, variant).map(drop);
            }
            2 => {
                self.advance_pose(program)?;
                if self.pose_mark() == 0 {
                    return Ok(());
                }
                self.chun_li.phase = 4;
                world.projectiles.shoot(self, Shot::Kikoken, self.chun_li.strength);
                self.say(world, orders::FIREBALL);
                self.special_timer = KIKOKEN_STEPS[usize::from(last)];
            }
            _ => {
                self.special_timer -= 1;
                if self.special_timer == 0 {
                    self.end_revised(world, opponent)?;
                    if !self.cpu.plays {
                        return Ok(());
                    }
                }
            }
        }
        self.advance_pose(program)
    }

    /// `0x76A82`
    fn advance_air_spin(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let strength = self.chun_li.strength;
        match self.chun_li.phase {
            0 => {
                self.chun_li.phase = 2;
                self.velocity.1 += AIR_SPIN_LIFT[usize::from(self.velocity.1 > FAST_RISE)];
                self.say(world, orders::OWN | orders::ASIDE | SUPER_SPIN_SHOUT);
                self.show_entry(program, AIR_SPIN, strength).map(drop)
            }
            2 if self.animation_ended() => {
                self.chun_li.phase = 4;
                self.chun_li.timer = AIR_SPIN_TURNS[usize::from(strength)] as i8;
                self.count_special();
                self.velocity.0 = match self.velocity.0 {
                    0 => self.towards(STRAIGHT_SPIN_SPEED),
                    speed => AIR_SPIN_SPEED * speed.signum(),
                };
                self.deceleration.0 = 0;
                self.show_entry(program, AIR_SPIN, 3 + strength).map(drop)
            }
            2 => {
                self.move_in_air();
                if self.velocity.0 != 0 && self.touches_ground() {
                    return self.land_from_spin(world, 7);
                }
                self.advance_pose(program)
            }
            4 => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    self.say(world, orders::SWING + 2);
                    self.chun_li.timer -= 1;
                    if self.chun_li.timer == 0 {
                        self.chun_li.phase = 6;
                        return self.show_entry(program, AIR_SPIN, 6).map(drop);
                    }
                }
                self.move_in_air();
                if self.lands() { self.land_from_spin(world, 7) } else { Ok(()) }
            }
            6 => {
                self.advance_pose(program)?;
                self.move_in_air();
                if self.lands() { self.land_from_spin(world, 8) } else { Ok(()) }
            }
            _ if self.animation_ended() => {
                self.revised.in_air = false;
                self.end_revised(world, opponent)
            }
            _ => self.advance_pose(program),
        }
    }

    fn land_from_spin(&mut self, world: &mut World, variant: u8) -> Result<(), DataError> {
        self.chun_li.phase = 8;
        self.faces_right = !self.faces_right;
        self.say(world, orders::LAND);
        self.stop();
        self.show_entry(world.program, AIR_SPIN, variant).map(drop)
    }
}

/// Whether the stick is away from the opponent, and exactly towards them.
pub(super) fn away(world: &World) -> (bool, bool) {
    let stick = world.buttons.mirrored & input::DIRECTIONS;
    (stick & input::RIGHT != 0, stick == input::LEFT)
}

/// Whether the stick is down, and up.
pub(super) fn vertical(world: &World) -> (bool, bool) {
    (world.buttons.held & input::DOWN != 0, world.buttons.held & input::UP != 0)
}
