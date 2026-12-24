//! What only Dhalsim does: long arms and legs, sliding, going down like a drill, and fire. His
//! attacks are chosen when the button is pressed, like those of Guile.

use super::{
    Attack, Fighter, Special, SpecialPhase, State, World,
    attack::Area,
    fighter::{Action, Style, ThrowPhase},
    hit,
    hurt::Toss,
    input,
    motion::{Motion, Readiness},
    projectile::Shot,
    revised::Teleport,
};
use crate::{
    DataError,
    rng::Rng,
    rom::{Program, Table},
    sound::orders,
};

/// The stick movement of a special move.
pub(super) struct Shape {
    pub(super) special: Special,
    /// Low bits of the input words, for a fighter that faces left.
    pub(super) directions: &'static [u16],
    /// Address of 32 waiting times.
    waits: Table,
}

/// In the order in which they are checked.
const SHAPES: [Shape; 2] = [
    Shape { special: Special::YogaFlame, directions: &[1, 5, 4, 6, 2], waits: Table(0x2_DAAE) },
    Shape { special: Special::YogaFire, directions: &[4, 6, 2], waits: Table(0x2_DA8E) },
];
/// Which of 32 random numbers make a flame out of any punch. The others, a fire.
const LUCKY_FLAME: u32 = 0x5555;

/// Distances up to which each attack is the close one, by strength.
pub(super) const CLOSE_PUNCH: [u16; 3] = [0x33, 0x30, 0x3C];
pub(super) const CLOSE_KICK: [u16; 3] = [0x33, 0x38, 0x42];
pub(super) const CLOSE_LOW_PUNCH: [u16; 3] = [0x2F, 0x2F, 0x29];
pub(super) const CLOSE_LOW_KICK: [u16; 3] = [0x32, 0x3C, 0x33];

/// Horizontal speed of a slide, by strength, and what it loses in each step.
const SLIDE_SPEED: [i32; 3] = [0xA_0000, 0xC_0000, 0xE_0000];
/// In *Super Street Fighter II* the computer shows the slide twice (`0x86CD0`).
const SHOWS_AGAIN: u8 = 0xFF;
const SLIDE_BRAKE: i32 = 0x1_0000;
/// How high he has to be for a drill, in *Champion Edition*. There it needs the stick down.
const DRILL_HEIGHT: i16 = 0x48;
/// The strong attacks in the air go down when the vertical speed is less than this one.
pub(super) const DRILL_LIMIT: i16 = 0x100;
/// Speed of the drill with a punch and with a kick, with 8 fractional bits.
const DRILLS: [(i16, i16); 2] = [(0x49D, -0x1AB), (0x427, -0x26D)];
const CHAMPION_DRILLS: [(i16, i16); 2] = [(0x5FF, -0x22B), (0x566, -0x327)];
/// Steps on the ground after it, there.
const DRILL_REST: u8 = 7;

pub(super) const HOLD_AREA: Area = [-32, 53, 32, 16];
const HOLD_STEPS: u16 = 180;
/// How much longer than usual the opponent needs to get away.
const HOLD_EFFORT: i16 = 2;
/// Entries of the table of damage: for the first time and the others, and for the throw.
const HOLD_DAMAGE: [u8; 2] = [9, 10];
const CHAMPION_HOLD_DAMAGE: [u8; 2] = [7, 10];
const THROW_DAMAGE: u8 = 12;
/// Spark of each time, where, from his feet, and its sound.
const HOLD_SPARK: (u8, (i16, i16), u16) = (2, (-0x20, 0x56), 0x29);

const SHOUT: u16 = 0x85;
const FIRE_SOUND: u16 = 0x6E;
const FLAME_SOUND: u16 = 0x6F;
/// Steps from the fire to that sound.
const SOUND_WAIT: u16 = 10;
/// Steps that he stays still after a fire.
const RECOVERY: u8 = 0x28;

/// Poses after winning one and two rounds, and in a bonus stage: which of 32 random numbers choose the first one.
const FIRST_POSE: [u32; 3] = [0x1088, 0xEF77, u32::MAX];
/// Steps until the pose.
const VICTORY_WAIT: u8 = 60;
/// How he goes up and down in the second one: 32 speeds, 4 bytes each.
const FLOATING: Table = Table(0xC_F6F4);

/// Actions that are not at the same place as those of Ryu.
#[derive(Clone, Copy)]
enum DhalsimAction {
    /// One variant for each strength of the fire, and then the same for the flame.
    Fire = 38,
    /// Two variants.
    Victory = 39,
    /// With a medium and with a strong punch.
    Hold = 40,
}

/// In *Super Street Fighter II* the hold and the throw are among the punches.
const REVISED_HOLD: u8 = 6;

fn hold_action(program: &Program) -> u16 {
    2 * if program.is_super() { Action::Punch as u16 } else { DhalsimAction::Hold as u16 }
}

/// What the original keeps for his moves.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Dhalsim {
    motions: [Motion; 2],
    pub(super) teleport: Teleport,
    /// Steps left in which a special move can start.
    window: u8,
    /// Part of a slide or a throw.
    phase: u8,
    /// Speed of the slide, with 16 fractional bits.
    speed: i32,
    /// Steps left for the sound of the fire.
    sound_wait: u16,
    /// Place in the list of speeds of the last pose.
    floating: u8,
    /// Celebrating. The camera does not follow him up.
    celebrates: bool,
}

impl Dhalsim {
    pub(super) fn motion_of(&mut self, index: usize) -> &mut Motion {
        &mut self.motions[index]
    }
}

/// Draws how many steps there are for the next direction.
pub(super) fn fire_wait(program: &Program, shape: &Shape, rng: &mut Rng) -> Result<u8, DataError> {
    let address = program.at(shape.waits) + u32::from(rng.next() % 32);
    program.u8(address).ok_or(DataError { address })
}

/// Follows a movement (`0x2D97E`). Returns the button that ends it. `used` tells whether a
/// button, by its strength, is accepted and not too late.
fn follow(
    program: &Program,
    motion: &mut Motion,
    shape: &Shape,
    (mirrored, button): (u16, u16),
    free: bool,
    rng: &mut Rng,
) -> Result<Option<u16>, DataError> {
    if motion.done > 0 {
        motion.wait = motion.wait.wrapping_sub(1);
        if motion.wait == 0 {
            motion.done = 0;
            return Ok(None);
        }
    }
    let next = shape.directions.get(usize::from(motion.done));
    if next.is_some_and(|&next| next != mirrored) {
        return Ok(None);
    }
    let last = usize::from(motion.done) + 1 >= shape.directions.len();
    if last && button != 0 {
        if program.is_champion() {
            // There it only ends if it was in time, and it does not matter whether he can start.
            if !free {
                return Ok(None);
            } else if input::strength(button) * 2 >= motion.wait {
                motion.done = 0;
                return Ok(None);
            }
            return Ok(Some(button));
        } else if !free {
            return Ok(None);
        }
        // Stronger buttons have to come sooner.
        if input::strength(button) * 2 >= motion.wait {
            motion.done = 0;
        }
        return Ok(Some(button));
    }
    if next.is_some() {
        motion.done += 1;
        motion.wait = fire_wait(program, shape, rng)?;
    }
    Ok(None)
}

impl Fighter {
    /// Follows the stick and the punches (`0x2D938`), and starts the move of one that ends.
    pub(super) fn follow_dhalsim(
        &mut self,
        world: &mut World,
        opponent: &Fighter,
    ) -> Result<(), DataError> {
        if world.program.is_super() {
            return self.follow_revised_dhalsim(world, opponent, &SHAPES);
        } else if self.scene_ended {
            return Ok(());
        }
        let buttons = world.buttons;
        let button = match buttons.pressed & input::PUNCHES {
            0 => buttons.released & input::PUNCHES,
            pressed => pressed,
        };
        let new = world.program.is_champion();
        let ready = self.readiness(world);
        let free = world.projectiles.of(self.player).is_none()
            && (new || self.is_free(world) && self.dhalsim.window > 0);
        for (index, shape) in SHAPES.iter().enumerate() {
            let input = (buttons.mirrored, button);
            let motion = &mut self.dhalsim.motions[index];
            if let Some(button) = follow(world.program, motion, shape, input, free, world.rng)? {
                let in_time = motion.done > 0;
                if new && ready != Readiness::Free {
                    if ready == Readiness::Hurt {
                        self.waiting_special =
                            self.waiting_special.or(Some((shape.special, button)));
                    }
                    continue;
                }
                self.read_button(button);
                if in_time {
                    self.start_dhalsim_special(shape.special);
                    self.attacking = true;
                    break;
                }
            }
        }
        Ok(())
    }

    pub(super) fn start_dhalsim_special(&mut self, kind: Special) {
        self.state = State::Special { kind, phase: SpecialPhase::Start };
        self.dhalsim.window = 1;
        self.count_attack();
        self.count_special();
    }

    /// Reads the button of an attack (`0x2D54E`). Returns false if there is none.
    fn read_dhalsim_button(&mut self, world: &World) -> bool {
        self.dhalsim.window = 1;
        let pressed = world.buttons.pressed & input::ATTACKS;
        if pressed == 0 {
            return false;
        }
        self.read_button(pressed);
        self.count_attack();
        true
    }

    /// Any punch from the ground can turn into fire (`0x2D4E6`).
    fn lucky_fire(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !hit::lucky(world.program, world.rng)?
            || self.kick
            || world.projectiles.of(self.player).is_some()
        {
            return Ok(false);
        }
        let flame = LUCKY_FLAME >> (world.rng.next() % 32) & 1 != 0;
        self.start_dhalsim_special(if flame { Special::YogaFlame } else { Special::YogaFire });
        Ok(true)
    }

    /// Chooses an attack standing (`0x2D2D6`).
    pub(super) fn dhalsim_standing(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<bool, DataError> {
        if !self.read_dhalsim_button(world) {
            return Ok(false);
        } else if self.lucky_fire(world)? {
            return Ok(true);
        }
        let strength = self.strength;
        if !self.kick
            && strength > 0
            && world.sideways()
            && self.grab(opponent, world.program, HOLD_AREA, false)?
        {
            self.dhalsim.window = 0;
            self.variant = strength - 1;
            self.start_attack(Attack::Throw(ThrowPhase::Hold));
            return Ok(true);
        }
        let far =
            |limits: [u16; 3]| u8::from(world.distance as u16 > limits[usize::from(strength)]);
        self.variant = if self.kick {
            let aims = world.sideways() || world.up();
            4 * strength + 2 * far(CLOSE_KICK) + u8::from(aims)
        } else {
            2 * strength + far(CLOSE_PUNCH)
        };
        self.start_attack(Attack::Standing);
        Ok(true)
    }

    /// Chooses an attack crouching (`0x2D3C2`).
    pub(super) fn dhalsim_crouching(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.read_dhalsim_button(world) {
            return Ok(false);
        } else if self.lucky_fire(world)? {
            return Ok(true);
        }
        let limits = if self.kick { CLOSE_LOW_KICK } else { CLOSE_LOW_PUNCH };
        let far = world.distance as u16 > limits[usize::from(self.strength)]
            || self.kick && self.strength == 0 && world.program.is_champion();
        self.variant = 2 * self.strength + u8::from(far);
        self.start_attack(Attack::Crouching);
        Ok(true)
    }

    /// Chooses an attack in the air (`0x2D42E`). The strong ones, at the highest part of the jump,
    /// go down in a line.
    pub(super) fn dhalsim_in_air(&mut self, world: &mut World) -> Result<bool, DataError> {
        if !self.read_dhalsim_button(world) {
            return Ok(false);
        }
        let action = if self.kick { Action::JumpKick } else { Action::JumpPunch };
        let new = world.program.is_champion();
        let drills = self.strength == 2
            && if new {
                self.pixel_y() >= DRILL_HEIGHT && world.buttons.held & input::DOWN != 0
            } else {
                (-DRILL_LIMIT..DRILL_LIMIT).contains(&self.velocity.1)
            };
        self.variant = match self.strength {
            2 if drills && new => 6,
            strength if new => 2 * strength + u8::from(self.velocity.0 != 0),
            2 if drills => 5,
            2 => 4,
            strength => 2 * strength + 1,
        };
        if drills {
            self.hop = 0;
            self.start_attack(Attack::Stomp);
        }
        self.show(world.program, action, self.variant)?;
        Ok(true)
    }

    /// Advances an attack (`0x2D562`).
    pub(super) fn advance_dhalsim_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
        started: bool,
    ) -> Result<(), DataError> {
        self.dhalsim.window = self.dhalsim.window.saturating_sub(1);
        self.state = State::Attack { kind, started: true };
        let action = match (kind, self.kick) {
            (Attack::Throw(_) | Attack::AirThrow(_), _) => {
                let hold = if world.program.is_super() { REVISED_HOLD } else { 0 };
                return if self.variant == hold {
                    self.advance_dhalsim_hold(world, opponent, started)
                } else {
                    self.advance_dhalsim_throw(world, opponent, started)
                };
            }
            (Attack::Stomp, kick) => {
                if !started && world.program.is_super() {
                    self.hop = 0;
                    let action = if kick { Action::JumpKick } else { Action::JumpPunch };
                    self.show(world.program, action, self.variant)?;
                }
                return self.advance_drill(world, opponent);
            }
            (Attack::Standing, false) => Action::Punch,
            (Attack::Standing, true) => Action::Kick,
            (Attack::Crouching, false) => Action::CrouchPunch,
            (Attack::Crouching, true) if matches!(self.variant, 0 | 2) => Action::CrouchKick,
            (Attack::Crouching, true) => return self.advance_slide(world, opponent, started),
        };
        if !started {
            self.say(world, orders::SWING + u16::from(self.strength));
            self.show(world.program, action, self.variant)?;
        } else if self.animation_ended() {
            self.end_dhalsim_attack(world, opponent, kind)?;
        }
        // It runs even if the attack ended, so the next animation starts one step ahead.
        self.advance_pose(world.program)
    }

    pub(super) fn end_dhalsim_attack(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Attack,
    ) -> Result<(), DataError> {
        self.dhalsim.window = 0;
        if self.cpu.plays {
            self.forget_attack();
            return if kind == Attack::Crouching {
                self.crouch_again(world, opponent)
            } else {
                self.stand_again(world, opponent)
            };
        }
        if kind == Attack::Crouching {
            self.stay_down(world, opponent)
        } else {
            self.start_standing(world, opponent)
        }
    }

    /// Slides on the floor (`0x2D684`).
    pub(super) fn advance_slide(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        if !started {
            self.dhalsim.phase = 0;
            self.dhalsim.speed = SLIDE_SPEED[usize::from(self.strength)];
            if !self.cpu.plays {
                self.say(world, orders::SWING + u16::from(self.strength));
            }
            self.show(world.program, Action::CrouchKick, self.variant)?;
            if !self.cpu.plays || !world.program.is_super() {
                return Ok(());
            }
            self.dhalsim.phase = SHOWS_AGAIN;
            return self.advance_pose(world.program);
        }
        match self.dhalsim.phase {
            SHOWS_AGAIN => {
                self.dhalsim.phase = 0;
                return self.show(world.program, Action::CrouchKick, self.variant);
            }
            0 => {
                if self.pose_mark() != 0 {
                    self.dhalsim.phase = 1;
                    if world.program.is_super() {
                        self.say(world, orders::SLIDE);
                    }
                    if self.cpu.plays && world.program.is_super() {
                        return Ok(());
                    }
                }
            }
            1 => {
                let brakes_first = world.program.is_super();
                self.dhalsim.speed -= if brakes_first { SLIDE_BRAKE } else { 0 };
                let speed = self.dhalsim.speed;
                self.x += if self.faces_right { speed } else { -speed };
                self.dhalsim.speed -= if brakes_first { 0 } else { SLIDE_BRAKE };
                let stops_before = brakes_first && !self.faces_right;
                if self.dhalsim.speed < i32::from(stops_before) {
                    self.dhalsim.phase = 2;
                }
                return Ok(());
            }
            _ if self.animation_ended() => {
                return self.end_dhalsim_attack(world, opponent, Attack::Crouching);
            }
            _ => {}
        }
        self.advance_pose(world.program)
    }

    /// Goes down in a line (`0x2D744`).
    fn advance_drill(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
    ) -> Result<(), DataError> {
        if self.hop > 0 {
            self.hop -= 1;
            return if self.hop == 0 {
                self.end_dhalsim_attack(world, opponent, Attack::Standing)
            } else {
                Ok(())
            };
        }
        let new = world.program.is_champion();
        let faster = new && !world.program.is_super();
        let (x, y) = if faster { CHAMPION_DRILLS } else { DRILLS }[usize::from(self.kick)];
        self.x += i32::from(if self.faces_right { x } else { -x }) << 8;
        self.y += i32::from(y) << 8;
        if self.touches_ground() {
            self.say(world, orders::LAND);
            if new {
                self.cpu.stop_jumping();
                (self.airborne, self.attacking, self.hop) = (false, false, DRILL_REST);
                return self.show(world.program, Action::Land, 0);
            }
            // It sounds twice.
            self.cpu.stop_jumping();
            return self.finish_on_feet(world, opponent);
        }
        self.advance_pose(world.program)
    }

    /// He has just landed from it. Only in *Champion Edition* he stops then. In *Super Street Fighter II* there
    /// are others who do not end when they land: the dive of Hawk, and the throws in the air of some.
    pub(super) fn rests_after_drill(&self, program: &Program) -> bool {
        let style = self.character.style;
        let still = match self.state {
            State::Special { kind: Special::CondorDive, .. } => true,
            State::Attack { kind: Attack::AirThrow(_), .. } => {
                matches!(style, Style::Zangief | Style::Cammy)
            }
            _ => false,
        };
        program.is_champion() && style == Style::Dhalsim && self.hop > 0
            || program.is_super() && still
    }

    /// Hits the head of the opponent until they get away (`0x2D788`).
    fn advance_dhalsim_hold(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let action = hold_action(world.program);
        if !started {
            self.start_hold(world)?;
            self.numbered.efforts.0 += HOLD_EFFORT;
            self.numbered.hold = HOLD_STEPS;
            self.show_entry(world.program, action, self.variant)?;
            if !self.cpu.plays || !world.program.is_super() {
                return Ok(());
            }
        }
        if !self.keeps_holding(world, opponent)? {
            self.drop_held(world, opponent);
            return self.end_dhalsim_attack(world, opponent, Attack::Standing);
        }
        let is_super = world.program.is_super();
        if self.pose_mark() == SHOUT as u8 {
            if !is_super {
                self.say(world, SHOUT);
            }
        } else if self.pose_mark() != 0 {
            let (spark, (x, y), mut sound) = HOLD_SPARK;
            if is_super {
                self.say(world, SHOUT);
                sound = orders::HELD;
            }
            let spark = (spark, (self.mirrored(x), y), sound);
            let damage =
                if world.program.is_champion() { CHAMPION_HOLD_DAMAGE } else { HOLD_DAMAGE };
            if self.hurt_held(world, opponent, spark, damage)? {
                return self.end_dhalsim_attack(world, opponent, Attack::Standing);
            }
        }
        self.advance_pose(world.program)
    }

    /// Throws to the side of the stick (`0x2D7FE`).
    fn advance_dhalsim_throw(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        started: bool,
    ) -> Result<(), DataError> {
        let program = world.program;
        if !started {
            self.dhalsim.phase = 0;
            let to_right = if self.cpu.plays {
                self.cpu.throws_to_right()
            } else {
                world.buttons.held & input::RIGHT != 0
            };
            self.faces_right = !to_right;
            opponent.faces_right = !self.faces_right;
            let action = hold_action(program);
            self.show_entry(program, action, self.variant)?;
            if !self.cpu.plays || !program.is_super() {
                return Ok(());
            }
        }
        if self.dhalsim.phase == 0 {
            if self.pose_mark() != 0 {
                self.dhalsim.phase = 1;
                self.release(world, opponent, !self.faces_right, THROW_DAMAGE, Toss::Normal)?;
            }
        } else if self.animation_ended() {
            self.faces_right = !self.faces_right;
            self.opponent_at_right = self.faces_right;
            return self.end_dhalsim_attack(world, opponent, Attack::Standing);
        }
        self.advance_pose(program)
    }

    /// Breathes fire, which flies or stays at his mouth (`0x2DAEE`).
    pub(super) fn advance_fire(
        &mut self,
        world: &mut World,
        opponent: &mut Fighter,
        kind: Special,
        phase: SpecialPhase,
    ) -> Result<(), DataError> {
        let flame = kind == Special::YogaFlame;
        let state = |phase| State::Special { kind, phase };
        let program = world.program;
        match phase {
            SpecialPhase::Start => {
                self.state = state(SpecialPhase::Prepare);
                self.say(world, SHOUT);
                self.dhalsim.sound_wait = SOUND_WAIT;
                let variant = self.strength + if flame { 3 } else { 0 };
                let action = 2 * DhalsimAction::Fire as u16;
                return self.show_entry(program, action, variant).map(drop);
            }
            SpecialPhase::Prepare => {
                if self.pose_mark() == 1 {
                    self.state = state(SpecialPhase::End);
                    self.special_timer = RECOVERY;
                    let shot = if flame { Shot::Flame } else { Shot::Fire };
                    world.projectiles.shoot(self, shot, self.strength);
                    if flame {
                        self.say(world, FLAME_SOUND);
                    }
                }
                return self.advance_pose(program);
            }
            _ => {}
        }
        let ends = if flame {
            world.projectiles.of(self.player).is_none()
        } else {
            self.special_timer -= 1;
            self.special_timer == 0
        };
        if ends {
            return self.end_dhalsim_attack(world, opponent, Attack::Standing);
        }
        self.dhalsim.sound_wait = self.dhalsim.sound_wait.wrapping_sub(1);
        if self.dhalsim.sound_wait == 0 {
            self.say(world, if flame { FLAME_SOUND } else { FIRE_SOUND });
        }
        let changes = self.timer == 1;
        self.advance_pose(program)?;
        // The original looks at whatever the change of pose leaves in the flags of the processor.
        if !program.is_super() && !flame && changes && self.pose.flags == 0 {
            return self.end_dhalsim_attack(world, opponent, Attack::Standing);
        }
        Ok(())
    }

    /// Waits for the last pose (`0x2D87C`). Returns true once it is shown.
    pub(super) fn show_dhalsim_victory(
        &mut self,
        world: &mut World,
        wins: usize,
    ) -> Result<bool, DataError> {
        if world.slow_motion.frames > 0 {
            return Ok(false);
        } else if self.special_timer == 0 {
            self.special_timer = VICTORY_WAIT;
            return Ok(false);
        }
        self.special_timer -= 1;
        if self.special_timer > 0 {
            return Ok(false);
        }
        // *Super Street Fighter II* has them the other way round, except in a bonus stage, and
        // looks at a smaller number.
        let new = world.program.is_super();
        let number = world.rng.next() % if new { 16 } else { 32 };
        let first = FIRST_POSE[wins] >> number & 1 != 0;
        self.variant = u8::from(first == (new && wins < 2));
        self.dhalsim.floating = 0;
        self.dhalsim.celebrates = true;
        if world.program.is_champion() && !new {
            self.faces_right = self.opponent_at_right;
        }
        self.show_entry(world.program, 2 * DhalsimAction::Victory as u16, self.variant)?;
        Ok(true)
    }

    /// How high the camera sees somebody.
    pub(super) fn height(&self) -> i16 {
        if self.dhalsim.celebrates { Self::GROUND } else { self.pixel_y() }
    }

    /// Celebrates, turning around or in the air.
    pub(super) fn advance_dhalsim_pose(&mut self, program: &Program) -> Result<(), DataError> {
        if self.variant == 0 {
            self.faces_right ^= self.pose_mark() != 0;
        } else if self.pose.flags != 0 {
            let address = program.at(FLOATING) + 4 * u32::from(self.dhalsim.floating);
            let speed = program.i16(address).ok_or(DataError { address })?;
            self.dhalsim.floating = (self.dhalsim.floating + 1) % 32;
            self.y += i32::from(speed) << 8;
            return Ok(());
        }
        self.advance_pose(program)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    /// The button that ends a movement, with one step for each direction.
    fn ends(shape: &Shape, directions: &[u16], button: u16) -> Option<u16> {
        let program = Program::new(vec![4; 0x2_DB00]);
        let (mut motion, mut rng) = (Motion::default(), Rng::POWER_ON);
        let mut step = |input| follow(&program, &mut motion, shape, input, true, &mut rng);
        for &direction in directions {
            assert_eq!(step((direction, 0)), Ok(None));
        }
        let button = step((0, button)).unwrap();
        button.filter(|_| motion.done > 0)
    }

    #[test]
    fn the_flame_needs_half_a_turn_and_the_fire_a_quarter() {
        let [flame, fire] = &SHAPES;
        let (low, high) = (input::LOW_PUNCH, input::HIGH_PUNCH);
        assert_eq!(ends(flame, &[1, 5, 4, 6, 2], low), Some(low));
        assert_eq!(ends(flame, &[4, 6, 2], low), None);
        assert_eq!(ends(flame, &[1, 4, 6, 2], low), None);
        assert_eq!(ends(fire, &[4, 6, 2], low), Some(low));
        // The strong button has less time.
        assert_eq!(ends(fire, &[4, 6, 2], high), None);
        assert_eq!(ends(fire, &[4, 4, 6, 6, 2], low), Some(low));
        assert_eq!(ends(fire, &[4, 4, 4, 4, 4, 6, 2], low), None);
    }
}
