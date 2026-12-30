//! What only Chun-Li does. Her attacks are chosen when the button is pressed, like those of Guile.

use super::{
    Attack, Fighter, JumpPhase, Special, SpecialPhase, State, Wall, World,
    attack::Area,
    fighter::{Action, AirThrowPhase, ThrowPhase},
    guile::{self, Charge},
    hit,
    hurt::Toss,
    input,
    motion::Readiness,
    numbered::PRESS_WAITS,
    revised::by_game,
};
use crate::rom::{Program, Table};
use crate::{DataError, sound::orders};

/// Steps that down has to be held.
pub(super) const CHARGE: u8 = 60;
/// How many steps can pass from there to up, one of 32.
const RELEASE_WAITS: Table = Table(0x2_F0B0);
/// Steps from the start of an attack in which a special move can replace it.
const CANCEL_STEPS: u8 = 5;

/// How many presses the lightning kick needs.
const PRESSES: u8 = 10;
/// Steps that it goes on without pressing, and with how many left the button of each strength makes
/// it start again.
const LIGHTNING_STEPS: u8 = 15;
const LIGHTNING_LEFT: [u8; 3] = [0, 5, 10];
/// All that, in *Champion Edition*: the presses, how long each one counts, and the steps left.
const CHAMPION_PRESSES: (u8, [u8; 3], [u8; 3]) = (5, [15, 12, 9], [0, 3, 6]);
/// Which of 32 random numbers make a lightning kick out of any kick. The others, a spinning one.
const LUCKY_LIGHTNING: u32 = 0x5BB1_654A;

/// Distances up to which each attack is the close one, by strength.
pub(super) const CLOSE_PUNCH: [u16; 3] = [0x15, 0x24, 0x29];
pub(super) const CLOSE_KICK: [u16; 3] = [0x24, 0x29, 0x29];
pub(super) const THROW_DISTANCE: u16 = 0x23;
pub(super) const THROW_AREA: Area = [-32, 53, 32, 16];
/// Variants of her kicks that jump, and their horizontal speed and the loss of the vertical one. Only
/// in *Champion Edition*.
pub(super) const FLIP_BACK: u8 = 3;
pub(super) const FLIP_OVER: u8 = 6;
const FLIP_BACK_SPEED: (i16, i16) = (0x180, 0x68);
const FLIP_OVER_SPEED: (i16, i16) = (-0x180, 0x50);
/// By strength.
pub(super) const AIR_THROW_AREAS: [Area; 2] = [[-30, 56, 53, 46], [-30, 56, 37, 36]];
pub(super) const CHAMPION_AIR_THROW_AREA: Area = [-30, 56, 34, 32];
/// How far from the floor those can be.
pub(super) const AIR_THROW_HEIGHT: u16 = 0x30;
/// Entries of the table of damage.
const THROW_DAMAGE: u8 = 13;
/// In *Super*, the other one of her two throws, and letting go before the floor.
const SECOND_THROW_DAMAGE: u8 = 11;
const REVISED_AIR_THROW_DAMAGE: u8 = 12;
pub(super) const AIR_THROW_DAMAGE: u8 = 14;
pub(super) const THROW_SOUND: u16 = 0x48;
/// Steps that she stays still after a throw.
const THROW_WAIT: u8 = 10;
pub(super) const AIR_THROW_PAUSE: u8 = 12;

/// Speed and its loss after jumping on somebody or on the edge of the screen.
pub(super) const REBOUND: ((i16, i16), (i16, i16)) = ((0x400, 0x600), (5, 0x48));
/// Near the edges she goes to the other side.
pub(super) const EDGES: (i16, i16) = (0x60, 0x120);
/// For jumping on the edge: height, steps there, and steps until the next time.
const WALL_HEIGHT: i16 = 0x68;
const WALL_STEPS: u8 = 6;
const WALL_WAIT: u8 = 9;

const SPIN_SPEED: ((i16, i16), i16) = ((0x380, 0x400), 0x60);
/// By strength: 256 times the steps of each pose at the beginning, how much each one takes from it,
/// and for how many steps it goes at full speed.
const SPIN_POSES: [(u16, u16, u8); 3] =
    [(0x400, 0x46, 0x08), (0x480, 0x50, 0x10), (0x500, 0x5C, 0x28)];
const REVISED_SPIN_POSES: [(u16, u16, u8); 3] =
    [(0x400, 0xA0, 0x04), (0x480, 0x70, 0x08), (0x500, 0x6C, 0x14)];
const COMPUTER_SPIN_POSES: [(u16, u16, u8); 3] =
    [(0x400, 0x46, 0x08), (0x480, 0x50, 0x10), (0x500, 0x5C, 0x28)];
const SPIN_FASTEST: u16 = 0x100;
const SPIN_END: u8 = 12;
const SPIN_FALL: (i16, i16) = (-0x400, -0x60);
pub(super) const SPIN_SHOUT: u16 = 0x73;
pub(super) const SUPER_SPIN_SHOUT: u16 = 0x6A;

/// Poses after winning one and two rounds, and in a bonus stage: which of 16 random numbers choose the second one.
const SECOND_POSE: [u16; 3] = [0x1044, 0xEFBB, 0xAAAA];

/// Actions that are not at the same place as those of Ryu.
#[derive(Clone, Copy)]
pub(super) enum ChunLiAction {
    WallJump = 38,
    LeaveWall = 39,
    /// Two variants.
    Victory = 40,
    SpinStart = 41,
    /// The spinning kick by strength, with 8 variants.
    LowSpin = 42,
    SpinEnd = 43,
    /// One variant per strength, and how it ends.
    Lightning = 44,
    MediumSpin = 45,
    HighSpin = 46,
}

/// What the original keeps for her moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct ChunLi {
    charge: ChargePhase,
    /// Steps left of it.
    wait: u8,
    /// Steps left in which a special move can start.
    window: u8,
    /// Part of the special move, or of a throw.
    pub(super) phase: u8,
    pub(super) timer: i8,
    /// Which lightning kick.
    pub(super) strength: u8,
    /// The spinning kick: variant, steps left of it, and 256 times the steps of each one.
    turn: u8,
    turn_left: u8,
    turn_steps: u16,
    fastest_left: u8,
    wall_wait: u8,
    /// The weakest punch hits again when it is pressed. Only in *Champion Edition*.
    repeats: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum ChargePhase {
    #[default]
    Idle,
    Holding,
    /// Held for long enough.
    Charged,
    /// Down is no longer held.
    Released,
}

/// A special move that needs to hold a direction, and then the opposite one with a button.
pub(super) struct ChargedMove {
    /// Which of the [charges](Fighter::charges) of the player it is.
    pub slot: usize,
    /// Steps that the direction has to be held.
    pub steps: u8,
    pub buttons: u16,
    /// How many steps can pass from there to the opposite one, one of 32.
    pub waits: Table,
    pub kind: Special,
}

const SPIN_CHARGE: ChargedMove = ChargedMove {
    slot: 0,
    steps: CHARGE,
    buttons: input::KICKS,
    waits: RELEASE_WAITS,
    kind: Special::SpinningKick,
};

impl Fighter {
    /// Follows the stick and the kicks (`0x2EFCA`), and starts the moves that end.
    pub(super) fn follow_chun_li(&mut self, world: &mut World) -> Result<(), DataError> {
        let pressed = world.buttons.pressed;
        if !world.program.is_champion() {
            self.follow_spin(world)?;
            // Many presses (`0x2F188`).
            self.numbered.count_presses(pressed, true, PRESS_WAITS);
            self.start_lightning(world, pressed, false)?;
            return Ok(());
        }
        let stick = (world.down(), world.buttons.held & input::UP != 0);
        self.follow_champion_charge(world, stick, &SPIN_CHARGE)?;
        if world.program.is_super() {
            self.follow_kikoken(world)?;
        }
        let (presses, waits, _) = CHAMPION_PRESSES;
        self.start_by_presses(world, pressed, (presses, waits), Special::LightningKick)
    }

    /// Counts the presses of each button, and starts the special move that needs many.
    pub(super) fn start_by_presses(
        &mut self,
        world: &World,
        pressed: u16,
        (presses, waits): (u8, [u8; 3]),
        kind: Special,
    ) -> Result<(), DataError> {
        let kick = kind == Special::LightningKick;
        self.numbered.count_presses(pressed, kick, waits);
        let strength = (0..3).find(|&strength| {
            pressed & input::attack(kick, strength) != 0
                && self.numbered.presses[usize::from(strength)].1 >= presses
        });
        if let Some(strength) = strength {
            self.start_or_wait(world, kind, strength)?;
        }
        Ok(())
    }

    /// Starts a special move, or remembers it until the player recovers. Returns whether it starts. Only in
    /// *Champion Edition*.
    pub(super) fn start_or_wait(
        &mut self,
        world: &World,
        kind: Special,
        strength: u8,
    ) -> Result<bool, DataError> {
        let spins_in_air =
            world.program.is_super() && self.airborne && kind == Special::SpinningKick;
        if spins_in_air && !self.can_spin_in_air(world) {
            return Ok(false);
        }
        let ready = if spins_in_air { Readiness::Free } else { self.readiness(world) };
        match ready {
            Readiness::Free => {
                self.revised.in_air = spins_in_air;
                if self.character.style.is_numbered() {
                    self.start_reworked_special(kind, strength);
                } else if self.character.style.is_boss() {
                    self.start_boss_special(kind, strength);
                } else if self.character.style.is_challenger() {
                    self.start_challenger_special(kind, strength);
                } else {
                    self.start_kicks(world.program, kind, strength)?;
                }
                return Ok(true);
            }
            // By mistake, the original does not remember this one (`0x44D2C`).
            Readiness::Hurt
                if kind == Special::DashPunch
                    && !world.program.is_super()
                    && !world.program.fixes() => {}
            Readiness::Hurt => {
                let kick = !matches!(kind, Special::Rush | Special::Rapid | Special::Kikoken);
                let button = input::attack(kick, strength);
                self.waiting_special = self.waiting_special.or(Some((kind, button)));
            }
            Readiness::Busy => {}
        }
        Ok(false)
    }

    /// Follows a move as Guile does with his charges (`0x409A0`, `0x3EC06` and `0x3E0B6` of
    /// *Champion Edition*). The stick is whether it is in the direction to hold, and in the
    /// opposite one.
    pub(super) fn follow_champion_charge(
        &mut self,
        world: &mut World,
        (holds, opposite): (bool, bool),
        &ChargedMove { slot, steps, buttons: attacks, waits, kind }: &ChargedMove,
    ) -> Result<(), DataError> {
        use guile::ChargePhase;
        let buttons = world.buttons;
        let mut charge = self.charges[slot];
        match charge.phase {
            // This one does not start until the stick is there.
            ChargePhase::Idle if kind == Special::BuffaloHeadbutt && !holds => {}
            ChargePhase::Holding if kind == Special::BuffaloHeadbutt && !holds => {
                charge.phase = ChargePhase::Idle;
            }
            ChargePhase::Idle => {
                charge = Charge { phase: ChargePhase::Holding, hold: steps, ..Charge::default() };
            }
            ChargePhase::Holding if holds => {
                charge.hold -= 1;
                if charge.hold == 0 {
                    charge.phase = ChargePhase::Charged;
                }
            }
            ChargePhase::Holding => charge.hold = steps,
            ChargePhase::Charged if holds => {}
            ChargePhase::Charged => {
                let address = world.program.at(waits) + u32::from(world.rng.next() % 32);
                charge.wait = world.program.u8(address).ok_or(DataError { address })?;
                charge.phase = ChargePhase::Released;
            }
            ChargePhase::Released | ChargePhase::Button => {
                let released = charge.phase == ChargePhase::Released;
                if released {
                    charge.wait -= 1;
                    if charge.wait == 0 {
                        charge.phase = ChargePhase::Idle;
                    } else if opposite {
                        (charge.phase, charge.left, charge.reach) = (ChargePhase::Button, 8, 6);
                    }
                }
                let button = match buttons.pressed & attacks {
                    0 => buttons.released & attacks,
                    pressed => pressed,
                };
                // Blanka and Honda never get there, because the original adds two to the wrong
                // number: they need the button while the stick is still in that direction.
                let stuck = kind == Special::Rush
                    && !world.program.is_super()
                    && charge.phase == ChargePhase::Button;
                if charge.phase == ChargePhase::Button {
                    let strength = input::strength(button);
                    let tries = button != 0 && 2 * strength + 2 <= charge.reach;
                    if tries && self.start_or_wait(world, kind, strength)? {
                        charge.phase = ChargePhase::Idle;
                    } else if stuck {
                        charge.phase = ChargePhase::Released;
                    } else if tries && kind == Special::SpinningKick && self.airborne {
                        // In the air it does not count the step.
                    } else if button != 0 || !released {
                        charge.count();
                    }
                }
            }
        }
        self.charges[slot] = charge;
        Ok(())
    }

    /// Starts one of her special moves.
    pub(super) fn start_kicks(
        &mut self,
        program: &Program,
        kind: Special,
        strength: u8,
    ) -> Result<(), DataError> {
        self.start_own_special(kind, strength);
        let (action, variant) = match kind {
            // Its pose comes later.
            Special::Kikoken => return Ok(()),
            Special::SpinningKick if self.spins_above_ground() => return Ok(()),
            Special::SpinningKick => (ChunLiAction::SpinStart, by_game(program, 0, strength)),
            _ => (ChunLiAction::Lightning, strength),
        };
        self.show_entry(program, 2 * action as u16, variant).map(drop)
    }

    fn follow_spin(&mut self, world: &mut World) -> Result<(), DataError> {
        let program = world.program;
        let down = world.down();
        let charge = &mut self.chun_li;
        match charge.charge {
            ChargePhase::Idle if down => {
                (charge.charge, charge.wait) = (ChargePhase::Holding, CHARGE);
            }
            ChargePhase::Idle => {}
            ChargePhase::Holding | ChargePhase::Charged if down => {
                if charge.charge == ChargePhase::Holding {
                    charge.wait -= 1;
                    if charge.wait == 0 {
                        charge.charge = ChargePhase::Charged;
                    }
                }
            }
            ChargePhase::Holding => charge.charge = ChargePhase::Idle,
            ChargePhase::Charged => {
                let address = program.at(RELEASE_WAITS) + u32::from(world.rng.next() % 32);
                charge.wait = program.u8(address).ok_or(DataError { address })?;
                charge.charge = ChargePhase::Released;
            }
            ChargePhase::Released => {
                charge.wait -= 1;
                if charge.wait == 0 {
                    charge.charge = ChargePhase::Idle;
                } else if world.up() {
                    // The weak ones should have longer, but the original adds one to the wrong
                    // number, and every step with up is like the first one.
                    let buttons = world.buttons.pressed | world.buttons.released;
                    let strength =
                        (0..3).rev().find(|&kick| buttons & input::attack(true, kick) != 0);
                    if let Some(strength) = strength {
                        self.start_spin(world, strength)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn can_do_special(&self, world: &World) -> bool {
        self.is_free(world) && self.chun_li.window > 0
    }

    /// Starts a spinning kick, if she can (`0x2F12A`).
    fn start_spin(&mut self, world: &World, strength: u8) -> Result<bool, DataError> {
        if !self.can_do_special(world) {
            return Ok(false);
        }
        self.start_kicks(world.program, Special::SpinningKick, strength)?;
        Ok(true)
    }

    fn start_own_special(&mut self, kind: Special, strength: u8) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.attacking = true;
        self.chun_li.phase = 0;
        self.chun_li.strength = strength;
    }

    /// Starts a lightning kick, if she can (`0x2F1FC`).
    fn start_lightning(
        &mut self,
        world: &World,
        pressed: u16,
        lucky: bool,
    ) -> Result<bool, DataError> {
        if !self.can_do_special(world) {
            return Ok(false);
        }
        let strength = (0..3).find(|&strength| {
            pressed & input::attack(true, strength) != 0
                && (lucky || self.numbered.presses[usize::from(strength)].1 >= PRESSES)
        });
        let Some(strength) = strength else { return Ok(false) };
        self.start_kicks(world.program, Special::LightningKick, strength)?;
        Ok(true)
    }

    /// Reads the button of an attack (`0x2EFD2`). Returns false if there is none.
    fn read_chun_li_button(&mut self, world: &World) -> bool {
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed == 0 {
            self.chun_li.window = CANCEL_STEPS;
            return false;
        }
        self.read_button(pressed);
        true
    }

    /// Any kick can turn into a special move (`0x2F2A2`). Returns whether it does. If then she
    /// cannot do it, nothing happens.
    fn try_luck(&mut self, world: &mut World) -> Result<Option<bool>, DataError> {
        let kicks = world.buttons.pressed & input::KICKS;
        if kicks == 0 || !hit::lucky(world.program, world.rng)? {
            return Ok(None);
        }
        if LUCKY_LIGHTNING >> (world.rng.next() % 32) & 1 != 0 {
            self.start_lightning(world, kicks, true).map(Some)
        } else {
            // It would depend on the button, but the original looks for it in the wrong place.
            let strength = if world.program.fixes() { input::strength(kicks) } else { 0 };
            self.start_spin(world, strength).map(Some)
        }
    }

    fn swing_by_strength(&self, world: &mut World) {
        self.say(world, orders::SWING + u16::from(self.strength));
    }

    /// Chooses an attack standing (`0x2F2EC`).
    pub(super) fn chun_li_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_chun_li_button(world) {
            return Ok(false);
        } else if let Some(special) = self.try_luck(world)? {
            return Ok(special);
        }
        self.count_attack();
        let strength = usize::from(self.strength);
        let distance = world.distance as u16;
        let mut kind = Attack::Standing;
        let new = world.program.is_champion();
        self.chun_li.repeats = new && !self.kick && strength == 0;
        if self.kick {
            let near = distance < CLOSE_KICK[strength];
            self.variant = [[1, 0], [4, 2], [7, 5]][strength][usize::from(near)];
            let aims = new && near && strength > 0 && (world.sideways() || world.up());
            self.variant += u8::from(aims);
            // The strong ones do not sound from near.
            if !near || strength == 0 || new && !aims {
                self.swing_by_strength(world);
            }
        } else if strength > 0
            && (world.sideways() || world.up())
            && distance < THROW_DISTANCE
            && self.grab(opponent, world.program, THROW_AREA, false)?
        {
            kind = Attack::Throw(ThrowPhase::Hold);
            self.variant = 5 + self.strength;
        } else {
            self.variant = 2 * self.strength + u8::from(distance >= CLOSE_PUNCH[strength]);
            self.swing_by_strength(world);
        }
        self.start_attack(kind);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x2F48A`).
    pub(super) fn chun_li_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.read_chun_li_button(world) {
            return Ok(false);
        } else if let Some(special) = self.try_luck(world)? {
            return Ok(special);
        }
        self.count_attack();
        self.variant = self.strength;
        self.chun_li.repeats &= self.strength > 0;
        self.swing_by_strength(world);
        self.start_attack(Attack::Crouching);
        Ok(true)
    }

    /// Chooses an attack in the air (`0x2F4F2`): it can be a throw, or going down on the opponent.
    pub(super) fn chun_li_in_air(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_chun_li_button(world) {
            return Ok(false);
        }
        let program = world.program;
        let straight = self.velocity.0 == 0;
        if self.kick {
            let stomps = self.strength == 1 && world.down();
            self.variant = match self.strength {
                1 if stomps => {
                    self.numbered.has_hit = false;
                    self.start_attack(Attack::Stomp);
                    if straight { 1 } else { 8 }
                }
                strength => [[5, 0], [6, 3], [7, 4]][usize::from(strength)][usize::from(straight)],
            };
            self.swing_by_strength(world);
            self.show(program, Action::JumpKick, self.variant)?;
            return Ok(true);
        }
        let area = if program.is_champion() {
            CHAMPION_AIR_THROW_AREA
        } else {
            AIR_THROW_AREAS[usize::from(self.strength.max(1)) - 1]
        };
        let high = (self.pixel_y() - Self::GROUND) as u16 >= AIR_THROW_HEIGHT;
        if self.strength > 0
            && high
            && (world.sideways() || world.down())
            && self.grab(opponent, program, area, true)?
        {
            self.variant = 5 + self.strength;
            self.start_attack(Attack::AirThrow(AirThrowPhase::Hold));
        } else {
            self.variant = self.strength + if straight { 0 } else { 3 };
            self.swing_by_strength(world);
        }
        self.show(program, Action::JumpPunch, self.variant)?;
        Ok(true)
    }

    /// Advances an attack (`0x2F6CA`).
    pub(super) fn advance_chun_li_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.chun_li.window = self.chun_li.window.saturating_sub(1);
        let action = match kind {
            Attack::Throw(phase) => {
                return self.advance_chun_li_throw(world, opponent, phase, started);
            }
            Attack::AirThrow(phase) => {
                return self.advance_chun_li_air_throw(world, opponent, phase, started);
            }
            Attack::Stomp => return self.advance_stomp(world, opponent),
            Attack::Standing if self.kick => Action::Kick,
            Attack::Standing => Action::Punch,
            Attack::Crouching if self.kick => Action::CrouchKick,
            Attack::Crouching => Action::CrouchPunch,
        };
        if kind == Attack::Standing && self.kick && [FLIP_BACK, FLIP_OVER].contains(&self.variant) {
            return self.advance_flip(world, opponent, started);
        } else if !started {
            self.state = State::Attack { kind, started: true };
            return self.show(world.program, action, self.variant);
        }
        let punch = world.buttons.pressed & input::LOW_PUNCH != 0;
        if self.chun_li.repeats && punch && self.pose_mark() != 0 && !self.animation_ended() {
            if self.leave_attack(world, opponent, kind)? {
                return Ok(());
            }
            self.count_attack();
            opponent.hit_by = 0;
            self.variant = u8::from(world.distance as u16 >= CLOSE_PUNCH[0]);
            let sound = orders::SWING + u16::from(self.strength);
            // The high byte is what the original had there, and nobody looks at it.
            let left = if world.program.is_champion() { world.distance as u16 & 0xFF00 } else { 0 };
            self.say(world, left | sound);
            return self.show(world.program, action, self.variant);
        }
        // In *The World Warrior* the weak ones should start again with the same button, but it
        // compares the buttons with themselves.
        if !self.animation_ended() {
            self.advance_pose(world.program)
        } else if self.pose.crouched {
            self.stay_down(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// The kicks of *Champion Edition* that jump: one goes back, and the other to the other side of
    /// the opponent (`0x41192` and `0x4120E` there).
    pub(super) fn advance_flip(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let over = self.variant == FLIP_OVER;
        if !started {
            self.state = State::Attack { kind: Attack::Standing, started: true };
            if over {
                self.leave_ground_flipping(FLIP_OVER_SPEED);
            }
            return self.show(world.program, Action::Kick, self.variant);
        } else if !self.airborne {
            self.advance_pose(world.program)?;
            if self.pose_mark() == 0 {
                self.leave_ground_flipping(FLIP_BACK_SPEED);
            }
            return Ok(());
        }
        self.move_in_air();
        if !self.touches_ground() {
            return self.advance_pose(world.program);
        }
        self.say(world, orders::LAND);
        self.airborne = false;
        if over {
            self.faces_right = !self.faces_right;
        }
        self.start_standing(world, opponent)
    }

    fn leave_ground_flipping(&mut self, (x, loss): (i16, i16)) {
        self.velocity = (self.mirrored(x), 0x780);
        self.deceleration = (0, loss);
        self.airborne = true;
        self.y += 0x10 << 16;
    }

    /// The throws on the ground (`0x2F7B8`).
    pub(super) fn advance_chun_li_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: ThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::Throw(phase), started: true };
        if !started {
            self.state = state(ThrowPhase::Hold);
            self.chun_li.timer = 0;
            self.faces_right = world.buttons.held & input::RIGHT != 0;
            self.say(world, THROW_SOUND);
            return self.show(program, Action::Punch, self.variant);
        }
        match phase {
            // The computer of *Super Street Fighter II* shows it twice.
            ThrowPhase::Hold if program.is_super() && self.cpu.plays && self.chun_li.timer == 0 => {
                self.chun_li.timer = 1;
                self.show(program, Action::Punch, self.variant)
            }
            ThrowPhase::Hold => {
                self.advance_pose(program)?;
                if self.pose_mark() & 0x80 != 0 {
                    self.state = state(ThrowPhase::Fall);
                    self.chun_li.timer = THROW_WAIT as i8;
                    self.opponent_at_right = self.faces_right;
                    let to_right = self.faces_right;
                    let revised =
                        if self.variant == 6 { THROW_DAMAGE } else { SECOND_THROW_DAMAGE };
                    let damage = by_game(program, THROW_DAMAGE, revised);
                    self.release(world, opponent, to_right, damage, Toss::Far)?;
                }
                Ok(())
            }
            ThrowPhase::End => {
                self.advance_pose(program)?;
                if self.animation_ended() {
                    return self.finish_attack(world, opponent);
                }
                Ok(())
            }
            _ => {
                self.chun_li.timer -= 1;
                if self.chun_li.timer == 0 {
                    self.state = state(ThrowPhase::End);
                }
                Ok(())
            }
        }
    }

    /// The throws in the air (`0x2F984`).
    fn advance_chun_li_air_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        phase: AirThrowPhase,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        let state = |phase| State::Attack { kind: Attack::AirThrow(phase), started: true };
        match phase {
            AirThrowPhase::Hold if !started => {
                self.state = state(phase);
                self.faces_right = world.buttons.held & input::RIGHT != 0;
                self.hitstop = AIR_THROW_PAUSE;
                self.say(world, THROW_SOUND);
                Ok(())
            }
            AirThrowPhase::Hold => {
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
                self.release(
                    world,
                    opponent,
                    to_right,
                    by_game(program, AIR_THROW_DAMAGE, REVISED_AIR_THROW_DAMAGE),
                    Toss::Down,
                )
            }
            AirThrowPhase::Crash => {
                self.state = state(AirThrowPhase::End);
                Ok(())
            }
            _ if self.animation_ended() => self.start_standing(world, opponent),
            _ => self.advance_pose(program),
        }
    }

    /// Goes down on the opponent, and jumps again when she hits (`0x2FA38`).
    fn advance_stomp(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        self.state = State::Attack { kind: Attack::Stomp, started: true };
        if self.numbered.has_hit {
            self.state = State::Jump(JumpPhase::Air);
            self.attacking = false;
            if world.program.is_super() {
                self.cpu.wait_for_stomp();
            }
            if !world.program.is_champion() {
                self.timer = 1;
            }
            let speed = self.velocity.0;
            (self.velocity, self.deceleration) = REBOUND;
            let place = world.camera.place(self.pixel_x());
            if place < EDGES.0 {
                return Ok(());
            } else if place > EDGES.1 || speed < 0 {
                self.turn_back();
            } else if speed == 0 && !self.faces_right {
                self.velocity.0 = -self.velocity.0;
            }
            return Ok(());
        }
        self.move_in_air();
        if self.velocity.1 < 0 && self.touches_ground() {
            return if self.cpu.plays && world.program.is_super() {
                self.cpu.stop_jumping();
                self.land_from_attack(world, opponent)
            } else {
                self.land_on_feet(world, opponent)
            };
        } else if self.animation_ended() && !world.program.is_champion() {
            return Ok(());
        }
        self.advance_pose(world.program)
    }

    pub(super) fn turn_back(&mut self) {
        self.velocity.0 = -self.velocity.0;
        self.deceleration.0 = -self.deceleration.0;
    }

    fn wall_action(&self, program: &Program, action: ChunLiAction) -> u16 {
        // Vega has others in *Super Street Fighter II*.
        let moved = program.is_super() && self.character.style == super::fighter::Style::Vega;
        2 * action as u16 + if moved { 4 } else { 0 }
    }

    /// Jumps on the edge of the screen, holding to the other side (`0x2B058`).
    pub(super) fn jump_on_wall(&mut self, world: &mut World) -> Result<(), DataError> {
        if self.chun_li.wall_wait > 0 {
            self.chun_li.wall_wait -= 1;
            return Ok(());
        }
        let (Some(wall), true) = (self.edge(), self.pixel_y() >= WALL_HEIGHT) else {
            return Ok(());
        };
        let away = if wall == Wall::Right { input::LEFT } else { input::RIGHT };
        let asks = self.cpu.plays || world.buttons.held & away != 0;
        let revised = world.program.is_super();
        // Once the round is over, it is too late (`0x6B4DA`).
        let is_late = revised && !self.cpu.plays && world.outcome.is_some();
        if self.velocity.0 == 0 || !asks || is_late {
            return Ok(());
        }
        // The attack of the jump does not go on.
        self.attacking &= !revised;
        self.faces_right = wall == Wall::Right;
        self.state = State::Jump(JumpPhase::Wall(WALL_STEPS));
        self.say(world, orders::LAND);
        self.show_entry(world.program, self.wall_action(world.program, ChunLiAction::WallJump), 0)
            .map(|_| ())
    }

    /// `0x2B166`
    pub(super) fn leave_wall(&mut self, world: &World, left: u8) -> Result<(), DataError> {
        if left > 1 {
            self.state = State::Jump(JumpPhase::Wall(left - 1));
            return Ok(());
        }
        self.state = State::Jump(JumpPhase::Air);
        (self.velocity, self.deceleration) = REBOUND;
        self.chun_li.wall_wait = WALL_WAIT;
        self.faces_right = !self.faces_right;
        if !self.faces_right {
            self.turn_back();
        }
        self.show_entry(world.program, self.wall_action(world.program, ChunLiAction::LeaveWall), 0)
            .map(|_| ())
    }

    /// The spinning kick (`0x2FB00`).
    pub(super) fn advance_spinning_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        let program = world.program;
        let poses = match program.is_super() {
            true if self.cpu.plays => &COMPUTER_SPIN_POSES,
            _ => by_game(program, &SPIN_POSES, &REVISED_SPIN_POSES),
        };
        let (slowest, change, fastest_steps) = poses[usize::from(self.chun_li.strength)];
        match self.chun_li.phase {
            0 if self.cpu.plays && program.is_super() => {
                // The computer only shows it at first.
                self.chun_li.phase = 1;
                Ok(())
            }
            0 | 1 => {
                if program.is_super() && !self.cpu.plays && self.chun_li.phase == 0 {
                    self.chun_li.phase = 1;
                    self.say(world, orders::OWN | orders::ASIDE | SUPER_SPIN_SHOUT);
                }
                if self.pose.flags >> 8 != 0 {
                    self.chun_li.phase = 2;
                    self.tally.special();
                    self.chun_li.turn = 0;
                    self.chun_li.turn_steps = slowest;
                    self.chun_li.fastest_left = fastest_steps;
                    (self.velocity, self.deceleration) = (SPIN_SPEED.0, (0, SPIN_SPEED.1));
                    self.velocity.0 = self.mirrored(-self.velocity.0);
                    self.airborne = true;
                    // The computer shouts before.
                    if !self.cpu.plays && !program.is_super() {
                        self.say(world, SPIN_SHOUT);
                    }
                }
                self.advance_pose(program)
            }
            2 => {
                self.chun_li.phase = 4;
                self.show_turn(world)
            }
            4 => {
                if self.velocity.1 < 0 {
                    (self.velocity.1, self.deceleration.1) = (0, 0);
                }
                self.turn_faster(world, change).map(|ends| {
                    if ends {
                        self.chun_li.phase = 6;
                    }
                })
            }
            6 => {
                self.chun_li.fastest_left -= 1;
                if self.chun_li.fastest_left == 0 {
                    (self.chun_li.phase, self.chun_li.timer) = (8, SPIN_END as i8);
                    self.move_in_air();
                    return Ok(());
                }
                self.turn_faster(world, change).map(|_| ())
            }
            8 => {
                self.chun_li.timer = self.chun_li.timer.wrapping_sub(1);
                if self.chun_li.timer < 0 {
                    if self.touches_ground() {
                        self.chun_li.phase = 10;
                        let variant = by_game(program, 0, self.chun_li.strength);
                        self.show_entry(program, 2 * ChunLiAction::SpinEnd as u16, variant)?;
                        return self.advance_pose(program);
                    }
                    (self.velocity.1, self.deceleration.1) = SPIN_FALL;
                }
                self.chun_li.turn_left -= 1;
                if self.chun_li.turn_left > 0 {
                    self.move_in_air();
                    return Ok(());
                }
                self.chun_li.turn = (self.chun_li.turn + 1) % 8;
                self.chun_li.turn_steps = (self.chun_li.turn_steps + change).min(slowest);
                self.show_turn(world)
            }
            10 if program.is_super() => {
                if self.pose_mark() == 0 {
                    return self.advance_pose(program);
                }
                self.chun_li.phase = 12;
                self.say(world, orders::LAND);
                self.airborne = false;
                Ok(())
            }
            12 if self.animation_ended() => self.end_revised(world, opponent),
            10 if self.animation_ended() => {
                self.say(world, orders::LAND);
                self.airborne = false;
                self.finish_attack(world, opponent)
            }
            _ => self.advance_pose(program),
        }
    }

    /// Returns true when it reaches the full speed (`0x2FBD2`).
    fn turn_faster(&mut self, world: &mut World, change: u16) -> Result<bool, DataError> {
        self.chun_li.turn_left -= 1;
        if self.chun_li.turn_left > 0 {
            self.move_in_air();
            return Ok(false);
        }
        self.chun_li.turn = (self.chun_li.turn + 1) % 8;
        let steps = self.chun_li.turn_steps.wrapping_sub(change);
        self.chun_li.turn_steps = steps.max(SPIN_FASTEST);
        self.show_turn(world)?;
        Ok(steps < SPIN_FASTEST)
    }

    /// Shows a pose of the spinning kick (`0x2FB92`).
    fn show_turn(&mut self, world: &mut World) -> Result<(), DataError> {
        self.chun_li.turn_left = (self.chun_li.turn_steps >> 8) as u8;
        let action = match self.chun_li.strength {
            0 => ChunLiAction::LowSpin,
            1 => ChunLiAction::MediumSpin,
            _ => ChunLiAction::HighSpin,
        };
        self.show_entry(world.program, 2 * action as u16, self.chun_li.turn)?;
        if self.animation_ended() {
            self.say(
                world,
                if world.program.is_super() { orders::SWING + 2 } else { orders::SWING },
            );
        }
        self.move_in_air();
        Ok(())
    }

    /// The lightning kick (`0x2FC96`).
    pub(super) fn advance_lightning_kick(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.cpu.plays {
            return self.lightning_cpu(world, opponent);
        }
        let program = world.program;
        let ends = self.pose.flags >> 8 != 0;
        match self.chun_li.phase {
            0 if !ends => return self.advance_pose(program),
            0 => {
                (self.chun_li.phase, self.chun_li.timer) = (2, LIGHTNING_STEPS as i8);
                self.count_special();
            }
            2 => {}
            _ if ends => return self.start_standing(world, opponent),
            _ => return self.advance_pose(program),
        }
        if self.animation_ended() {
            self.say(world, THROW_SOUND);
        }
        if world.time_over || world.outcome.is_some() {
            return self.end_lightning(world);
        } else if self.loses_floor() {
            return self.drop_down(world);
        }
        let kicks = world.buttons.pressed & input::KICKS;
        if kicks != 0 {
            self.read_button(kicks);
            let strength = self.strength;
            let left = if program.is_champion() { CHAMPION_PRESSES.2 } else { LIGHTNING_LEFT };
            if left[usize::from(strength)] < self.chun_li.timer as u8 {
                self.chun_li.timer = LIGHTNING_STEPS as i8;
                if strength == self.chun_li.strength {
                    return self.advance_pose(program);
                }
                // It goes on from the matching pose of the other one.
                self.chun_li.strength = strength;
                let offset = self.pose.flags & 0x1FF;
                self.show_entry(program, 2 * ChunLiAction::Lightning as u16, strength)?;
                return self.show_at(program, self.pose.address + u32::from(offset));
            }
        }
        self.chun_li.timer -= 1;
        if self.chun_li.timer == 0 {
            return self.end_lightning(world);
        }
        self.advance_pose(program)
    }

    pub(super) fn end_lightning(&mut self, world: &World) -> Result<(), DataError> {
        self.chun_li.phase = 4;
        let own = if world.program.is_champion() { self.chun_li.strength } else { 0 };
        self.show_entry(world.program, 2 * ChunLiAction::Lightning as u16, 3 + own).map(drop)
    }

    /// Celebrates (`0x2FD78`).
    pub(super) fn show_chun_li_victory(
        &mut self,
        world: &mut World,
        wins: usize,
    ) -> Result<(), DataError> {
        self.faces_right = !self.opponent_at_right;
        let second = SECOND_POSE[wins] >> (world.rng.next() % 16) & 1;
        self.show_entry(world.program, 2 * ChunLiAction::Victory as u16, second as u8).map(|_| ())
    }
}
